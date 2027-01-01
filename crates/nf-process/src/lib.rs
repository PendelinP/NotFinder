//! Starting other programs, one at a time.
//!
//! macOS can't create a pipe that programs don't inherit in one step: for a
//! moment it is open to all of them. A program that another thread starts in
//! that moment gets the pipe as well and keeps it open until it ends. Then
//! whoever reads the pipe waits for a stranger: `sftp` for the end of its
//! input, NotFinder for the end of a tool's output.
//!
//! So start every program with the functions here instead of
//! [`Command::spawn`], [`Command::output`] and [`Command::status`], also one
//! without pipes, since it can inherit those of others.

use std::io;
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::time::Duration;

use parking_lot::Mutex;

/// Held while a program starts, which takes about a millisecond.
static STARTING: Mutex<()> = Mutex::new(());

/// How long a start waits for another one. A start can hang, such as in a
/// folder of a server that is gone. That must not hold up all the others, so
/// they go ahead then, at the small risk described above.
const PATIENCE: Duration = Duration::from_secs(1);

/// [`Command::spawn`].
pub fn spawn(command: &mut Command) -> io::Result<Child> {
    start(&STARTING, PATIENCE, command)
}

fn start(starting: &Mutex<()>, patience: Duration, command: &mut Command) -> io::Result<Child> {
    let _starting = starting.try_lock_for(patience);
    command.spawn()
}

/// Runs `command` without any input and collects what it prints, both
/// stdout and stderr.
pub fn output(command: &mut Command) -> io::Result<Output> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    spawn(command)?.wait_with_output()
}

/// [`Command::status`]: runs `command` and waits for its end.
pub fn status(command: &mut Command) -> io::Result<ExitStatus> {
    spawn(command)?.wait()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prints the pipes the shell has besides its own three.
    const FOREIGN_PIPES: &str = r#"
        for fd in /dev/fd/*; do
            case ${fd##*/} in
                0|1|2) ;;
                *) [ -p "$fd" ] && echo "$fd" ;;
            esac
        done
        exit 0"#;

    /// The tests can have inherited pipes themselves, as on GitHub's
    /// machines. Keeps those from the programs they start.
    fn keep_inherited_pipes() {
        for fd in std::fs::read_dir("/dev/fd").unwrap().flatten() {
            let fd: i32 = fd.file_name().to_str().unwrap().parse().unwrap();
            if fd > 2 {
                // SAFETY: a plain syscall. It fails for the folder that was
                // just read and is closed again.
                unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
            }
        }
    }

    #[test]
    fn programs_started_together_get_only_their_own_pipes() {
        keep_inherited_pipes();
        let inherits = |_: &i32| {
            let out = output(Command::new("/bin/sh").args(["-c", FOREIGN_PIPES])).unwrap();
            assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
            !out.stdout.is_empty()
        };
        let foreign: usize = std::thread::scope(|scope| {
            let count = || (0..40).filter(inherits).count();
            let threads: Vec<_> = (0..16).map(|_| scope.spawn(count)).collect();
            threads.into_iter().map(|t| t.join().unwrap()).sum()
        });
        assert_eq!(foreign, 0, "of 640 programs got the pipes of others");
    }

    /// With a lock of its own, so the other tests keep theirs, and without
    /// pipes they could inherit.
    #[test]
    fn a_start_that_hangs_does_not_hold_up_the_others() {
        let starting = Mutex::new(());
        let _hangs = starting.lock();
        let mut command = Command::new("/usr/bin/true");
        let child = start(&starting, Duration::from_millis(50), &mut command);
        assert!(child.unwrap().wait().unwrap().success());
    }

    #[test]
    fn output_has_both_streams_and_no_input() {
        let mut sh = Command::new("/bin/sh");
        sh.args(["-c", "cat; echo out; echo oops >&2; exit 3"]);
        let out = output(&mut sh).unwrap();
        assert_eq!(out.status.code(), Some(3));
        assert_eq!(
            (&out.stdout[..], &out.stderr[..]),
            (&b"out\n"[..], &b"oops\n"[..])
        );
        assert!(output(&mut Command::new("/nonexistent/tool")).is_err());
    }
}

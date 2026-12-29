//! Ejecting volumes (docs/specs/25-volumes.md "Eject").
//!
//! Like Finder, an eject takes the whole physical disk offline (all its
//! partitions) through `diskutil eject`. Network shares and some disk
//! images only support unmounting, so a failed eject falls back to
//! `diskutil unmount` while the mount still exists. A mount that is
//! already gone counts as ejected. Blocks for seconds: call it off the UI
//! thread.

use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Command, Stdio};

use nf_i18n::tf;

const DISKUTIL: &str = "/usr/sbin/diskutil";

/// Eject the volume mounted at `mount`. The error is the system's last
/// error line (typically which process keeps the volume busy).
pub fn eject_volume(mount: &Path) -> Result<(), String> {
    if !is_mount_point(mount) {
        return Ok(());
    }
    let eject_error = match diskutil("eject", mount) {
        Ok(()) => return Ok(()),
        Err(e) => e,
    };
    if !is_mount_point(mount) {
        return Ok(());
    }
    log::info!(
        "eject of {} failed ({eject_error}); trying unmount",
        mount.display()
    );
    match diskutil("unmount", mount) {
        Ok(()) => Ok(()),
        Err(_) if !is_mount_point(mount) => Ok(()),
        Err(e) => Err(e),
    }
}

fn diskutil(verb: &str, mount: &Path) -> Result<(), String> {
    let output = Command::new(DISKUTIL)
        .arg(verb)
        .arg(mount)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| tf!("can't run diskutil: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    Err(last_error_line(&stderr, &stdout)
        .unwrap_or_else(|| tf!("diskutil {verb} failed ({})", output.status)))
}

/// The last non-empty line of a tool's error output, or of its normal
/// output when it printed no errors. diskutil ends a "volume in use" error
/// with the blocking process's parent; the line naming the process itself
/// is the useful one, so "Dissenter parent" lines are skipped.
pub fn last_error_line(stderr: &str, stdout: &str) -> Option<String> {
    let last = |text: &str| {
        let lines: Vec<&str> = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect();
        lines
            .iter()
            .rev()
            .find(|line| !line.starts_with("Dissenter parent"))
            .or(lines.last())
            .map(|line| line.to_string())
    };
    last(stderr).or_else(|| last(stdout))
}

/// True while a file system is mounted exactly at `path`.
pub fn is_mount_point(path: &Path) -> bool {
    let Ok(cpath) = CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: `cpath` is NUL-terminated and `buf` is a valid out-parameter.
    let mut buf: libc::statfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statfs(cpath.as_ptr(), &mut buf) } != 0 {
        return false;
    }
    // SAFETY: statfs fills `f_mntonname` with a NUL-terminated string.
    let on = unsafe { std::ffi::CStr::from_ptr(buf.f_mntonname.as_ptr()) };
    on.to_bytes() == path.as_os_str().as_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_line_prefers_stderr() {
        assert_eq!(
            last_error_line(
                "Unmount of disk4 failed: at least one volume could not be unmounted\n\
                 Unmount was dissented by PID 123 (Preview)\n\
                 Dissenter parent PPID 1 (/sbin/launchd)\n\n",
                "Started\n"
            )
            .as_deref(),
            Some("Unmount was dissented by PID 123 (Preview)")
        );
        assert_eq!(
            last_error_line("Dissenter parent PPID 1 (/sbin/launchd)\n", "").as_deref(),
            Some("Dissenter parent PPID 1 (/sbin/launchd)")
        );
        assert_eq!(
            last_error_line("", "Volume X on disk2 failed to eject\n").as_deref(),
            Some("Volume X on disk2 failed to eject")
        );
        assert_eq!(last_error_line(" \n", ""), None);
    }

    /// Manual check with a throwaway disk image:
    /// `hdiutil attach x.dmg` then
    /// `NF_EJECT_TEST=/Volumes/X cargo test -p nf-macos -- --ignored eject_a_volume`.
    #[test]
    #[ignore]
    fn eject_a_volume() {
        let mount = std::env::var("NF_EJECT_TEST").expect("set NF_EJECT_TEST");
        let mount = Path::new(&mount);
        assert!(is_mount_point(mount));
        let result = eject_volume(mount);
        eprintln!("eject result: {result:?}");
        // With NF_EJECT_BUSY set, something keeps the volume busy.
        if std::env::var_os("NF_EJECT_BUSY").is_some() {
            assert!(result.is_err());
            assert!(is_mount_point(mount));
        } else {
            assert_eq!(result, Ok(()));
            assert!(!is_mount_point(mount));
        }
    }

    #[test]
    fn mount_points() {
        assert!(is_mount_point(Path::new("/")));
        assert!(!is_mount_point(Path::new("/usr")));
        assert!(!is_mount_point(Path::new("/Volumes/nf-does-not-exist")));
        // Nothing mounted there: already "ejected".
        assert!(eject_volume(Path::new("/Volumes/nf-does-not-exist")).is_ok());
    }
}

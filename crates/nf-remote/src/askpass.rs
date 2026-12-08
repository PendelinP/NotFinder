//! The askpass helper: how a password reaches ssh without a terminal,
//! a command line or a file.
//!
//! To log in to a password server, NotFinder runs `sftp` with `SSH_ASKPASS`
//! pointing at its own executable, `SSH_ASKPASS_REQUIRE=force`, and
//! [`ASKPASS_IDENTITY_ENV`](crate::command::ASKPASS_IDENTITY_ENV) naming the
//! server. ssh starts that executable with its prompt as the argument and
//! reads the answer from its standard output. [`run_if_requested`], called
//! first thing in `main`, notices this, prints the server's password from
//! the Keychain, and tells `main` to exit.

use std::io::Write;

use crate::command::ASKPASS_IDENTITY_ENV;

/// When this process was started by ssh as its askpass helper: answer and
/// return the exit code. Otherwise `None` (start normally).
pub fn run_if_requested() -> Option<i32> {
    let identity = std::env::var(ASKPASS_IDENTITY_ENV).ok()?;
    let prompt = std::env::args().nth(1).unwrap_or_default();
    if !answers(&prompt) {
        // A host-key question, a one-time code, …: not ours to answer.
        return Some(1);
    }
    let password = match crate::keychain::password(&identity) {
        Ok(Some(password)) => password,
        _ => return Some(1),
    };
    let mut out = std::io::stdout().lock();
    let written = out
        .write_all(password.as_bytes())
        .and_then(|_| out.write_all(b"\n"))
        .and_then(|_| out.flush());
    Some(if written.is_ok() { 0 } else { 1 })
}

/// Whether ssh's prompt asks for the password (password or
/// keyboard-interactive authentication).
pub fn answers(prompt: &str) -> bool {
    let prompt = prompt.to_lowercase();
    prompt.contains("password") && !prompt.contains("new password") && !prompt.contains("yes/no")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_only_password_prompts() {
        assert!(answers("me@host's password: "));
        assert!(answers("(me@host) Password:"));
        assert!(answers("Password for me@host: "));
        assert!(!answers("Verification code: "));
        assert!(!answers(
            "Are you sure you want to continue connecting (yes/no/[fingerprint])?"
        ));
        assert!(!answers(
            "Enter passphrase for key '/Users/me/.ssh/id_ed25519': "
        ));
        assert!(!answers("(current) UNIX password expired. New password: "));
    }
}

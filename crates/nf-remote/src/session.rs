//! One server's connection: the shared master and running sftp batches
//! through it.
//!
//! Key/agent servers start their master on demand (`ControlMaster=auto`)
//! and keep it about two minutes after the last use. Password servers log
//! in explicitly through the askpass helper before the first command and
//! whenever their master has expired; every other command reuses the master
//! and never prompts.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use nf_i18n::tr;
use parking_lot::Mutex;

use crate::command::{self, Options, Stage};
use crate::config::ServerConfig;
use crate::error::{classify_connect, classify_sftp, RemoteError};
use crate::process::{self, Output};

/// The whole first connection (resolving, TCP, login) gives up after this.
pub const CONNECT_DEADLINE: Duration = Duration::from_secs(25);
/// Listings, renames, deletes, … give up after this.
pub const COMMAND_DEADLINE: Duration = Duration::from_secs(90);
/// A master seen alive this recently isn't checked again.
const ALIVE_CACHE: Duration = Duration::from_secs(10);

pub struct Session {
    server: ServerConfig,
    options: Options,
    control: PathBuf,
    /// Serializes logins, so parallel calls don't each start one.
    login: Mutex<()>,
    /// When a password server's master was last seen alive.
    alive_at: Mutex<Option<Instant>>,
}

impl Session {
    pub fn new(server: ServerConfig, options: Options) -> Self {
        let control = command::control_path(&options.socket_dir, &server.identity());
        Session {
            server,
            options,
            control,
            login: Mutex::new(()),
            alive_at: Mutex::new(None),
        }
    }

    pub fn server(&self) -> &ServerConfig {
        &self.server
    }

    /// Run an sftp batch (lines from [`crate::quote::batch_line`]) and
    /// return what it printed. `path` names the item for error messages.
    pub fn sftp(
        &self,
        batch: &str,
        path: &str,
        timeout: Option<Duration>,
        tick: Option<&dyn Fn()>,
    ) -> Result<String, RemoteError> {
        self.ensure_logged_in()?;
        let out = self.run(batch, Stage::Batch, timeout, tick)?;
        if out.status.success() {
            return Ok(out.stdout);
        }
        let err = self.classify(&out, path);
        if self.server.password_auth && is_login_failure(&err) {
            // The master expired between the check and the command; the
            // command never reached the server, so running it again is safe.
            *self.alive_at.lock() = None;
            self.ensure_logged_in()?;
            let out = self.run(batch, Stage::Batch, timeout, tick)?;
            if out.status.success() {
                return Ok(out.stdout);
            }
            return Err(self.classify(&out, path));
        }
        Err(err)
    }

    /// Connect (if needed) and return the login folder.
    pub fn home(&self) -> Result<String, RemoteError> {
        let out = self.sftp("@pwd\n", "/", Some(CONNECT_DEADLINE), None)?;
        parse_pwd(&out).ok_or_else(|| RemoteError::Other {
            message: tr("The server didn\u{2019}t say which folder to start in.").into(),
        })
    }

    /// Close the master connection now.
    pub fn close(&self) {
        let args = command::control_args(&self.server, &self.options, &self.control, "exit");
        let cmd = command::command("ssh", &args, &self.server, &self.options, Stage::Batch);
        let _ = process::run(cmd, "", Some(Duration::from_secs(5)), None);
        *self.alive_at.lock() = None;
    }

    fn classify(&self, out: &Output, path: &str) -> RemoteError {
        classify_sftp(
            &out.stderr,
            path,
            &self.server.host,
            self.server.password_auth,
        )
    }

    /// For password servers: make sure a master is alive, logging in with
    /// the Keychain password if not. Key servers need nothing.
    fn ensure_logged_in(&self) -> Result<(), RemoteError> {
        if !self.server.password_auth {
            return Ok(());
        }
        let _guard = self.login.lock();
        if self.master_alive() {
            return Ok(());
        }
        let identity = self.server.identity();
        if !crate::keychain::has_password(&identity) {
            return Err(RemoteError::NoPassword);
        }
        if self.options.askpass.is_none() {
            return Err(RemoteError::Other {
                message: tr("NotFinder can\u{2019}t hand passwords to ssh here.").into(),
            });
        }
        log::info!("logging in to {identity} with its Keychain password");
        let out = self.run("@pwd\n", Stage::PasswordLogin, Some(CONNECT_DEADLINE), None)?;
        if !out.status.success() {
            return Err(classify_connect(&out.stderr, &self.server.host, true));
        }
        *self.alive_at.lock() = Some(Instant::now());
        Ok(())
    }

    fn master_alive(&self) -> bool {
        if let Some(at) = *self.alive_at.lock() {
            if at.elapsed() < ALIVE_CACHE {
                return true;
            }
        }
        let args = command::control_args(&self.server, &self.options, &self.control, "check");
        let cmd = command::command("ssh", &args, &self.server, &self.options, Stage::Batch);
        let alive = process::run(cmd, "", Some(Duration::from_secs(5)), None)
            .is_ok_and(|out| out.status.success());
        *self.alive_at.lock() = alive.then(Instant::now);
        alive
    }

    fn run(
        &self,
        batch: &str,
        stage: Stage,
        timeout: Option<Duration>,
        tick: Option<&dyn Fn()>,
    ) -> Result<Output, RemoteError> {
        // A local sftp-server (tests) involves no ssh and no socket.
        if self.options.sftp_server.is_none() {
            if let Err(e) = command::prepare_socket_dir(&self.control) {
                log::warn!("can't prepare {}: {e}", self.control.display());
            }
        }
        let args = command::sftp_args(&self.server, &self.options, &self.control, stage);
        log::debug!("{}", command::describe("sftp", &args).to_string_lossy());
        let cmd = command::command("sftp", &args, &self.server, &self.options, stage);
        process::run(cmd, batch, timeout, tick).map_err(|e| match e.kind() {
            std::io::ErrorKind::TimedOut => RemoteError::TimedOut,
            _ => RemoteError::ToolsMissing {
                detail: e.to_string(),
            },
        })
    }
}

/// Whether `err` means the command didn't get past logging in.
fn is_login_failure(err: &RemoteError) -> bool {
    matches!(
        err,
        RemoteError::PasswordRefused
            | RemoteError::KeyRefused
            | RemoteError::ConnectionLost
            | RemoteError::ConnectFailed { .. }
    )
}

/// The folder in sftp's "Remote working directory: /home/me".
pub fn parse_pwd(output: &str) -> Option<String> {
    output
        .lines()
        .find_map(|l| l.trim_end().strip_prefix("Remote working directory: "))
        .filter(|p| p.starts_with('/'))
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn working_directory() {
        assert_eq!(
            parse_pwd("Remote working directory: /home/me\n").as_deref(),
            Some("/home/me")
        );
        assert_eq!(
            parse_pwd("noise\nRemote working directory: /srv/a b\n").as_deref(),
            Some("/srv/a b")
        );
        assert_eq!(parse_pwd("Remote working directory: relative"), None);
        assert_eq!(parse_pwd(""), None);
    }
}

//! Developer tools (debug builds only), for smoke tests with
//! `NF_SMOKE_KEYS` without a server or a phone:
//!
//! * `NF_DEV_REMOTE=<folder>` opens that Mac folder at launch in a tab that
//!   behaves like a server tab, through a [`Vfs`] over the folder (listing,
//!   New Folder, Rename, Delete, leaving for a Mac folder).
//!   `NF_DEV_REMOTE=sftp:<folder>` opens it through the real `sftp`
//!   instead, talking to macOS's local `sftp-server` over pipes (no ssh).
//! * `NF_DEV_CONNECT=1` opens Connect to Server at launch (`quick` or
//!   `credentials` pick its page and skip the first-run question).

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::App;
use nf_core::vfs::{Progress, Vfs, VfsEntry, VfsKind};

use crate::pane::location::RemoteLocation;
use crate::pane::TabLocation;
use crate::workspace::Workspace;

/// Act on `NF_DEV_REMOTE` and `NF_DEV_CONNECT` once the main window is
/// open.
pub fn open_if_requested(cx: &mut App) {
    let root = std::env::var("NF_DEV_REMOTE").ok();
    let connect = std::env::var("NF_DEV_CONNECT").ok();
    if root.is_none() && connect.is_none() {
        return;
    }
    let Some(window) = cx
        .windows()
        .into_iter()
        .find_map(|w| w.downcast::<Workspace>())
    else {
        return;
    };
    window
        .update(cx, |ws, window, cx| {
            if let Some(root) = root {
                log::info!("dev remote: {root}");
                let location = match root.strip_prefix("sftp:") {
                    Some(folder) => TabLocation::Remote(RemoteLocation {
                        vfs: Arc::new(local_sftp(cx)),
                        path: folder.to_string(),
                    }),
                    None => TabLocation::Remote(RemoteLocation {
                        vfs: Arc::new(FolderVfs { root: root.into() }),
                        path: "/".into(),
                    }),
                };
                ws.open_in_new_tab(location, None, window, cx);
            }
            use crate::dialogs::connect_server::{show, show_page, Page};
            match connect.as_deref() {
                Some("quick") => show_page(ws, None, Page::QuickConnect, window, cx),
                Some("credentials") => show_page(ws, None, Page::Credentials, window, cx),
                Some(_) => show(ws, None, window, cx),
                None => {}
            }
        })
        .ok();
}

/// An SFTP "server" that is this Mac through `sftp -D sftp-server`.
fn local_sftp(cx: &App) -> nf_remote::SftpVfs {
    let mut server = nf_remote::ServerConfig::new("localhost", "", None);
    server.name = "Local SFTP".into();
    let mut options = super::connect::options(cx);
    options.sftp_server = Some(PathBuf::from("/usr/libexec/sftp-server"));
    nf_remote::SftpVfs::new(server, options)
}

/// A Mac folder seen through the `Vfs` contract.
struct FolderVfs {
    root: PathBuf,
}

impl FolderVfs {
    fn local(&self, path: &str) -> PathBuf {
        self.root.join(path.trim_start_matches('/'))
    }
}

fn entry(name: String, meta: &std::fs::Metadata) -> VfsEntry {
    VfsEntry {
        name,
        is_dir: meta.is_dir(),
        size: (!meta.is_dir()).then_some(meta.len()),
        modified: meta.modified().ok(),
    }
}

fn copy_tree(from: &Path, to: &Path) -> io::Result<u64> {
    if to.symlink_metadata().is_ok() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    if from.is_dir() {
        std::fs::create_dir(to)?;
        let mut total = 0;
        for child in std::fs::read_dir(from)? {
            let child = child?;
            total += copy_tree(&child.path(), &to.join(child.file_name()))?;
        }
        Ok(total)
    } else {
        std::fs::copy(from, to)
    }
}

impl Vfs for FolderVfs {
    fn kind(&self) -> VfsKind {
        VfsKind::Sftp
    }

    fn display_name(&self) -> String {
        "Dev Remote".into()
    }

    fn display_url(&self, path: &str) -> String {
        format!("sftp://dev-remote{path}")
    }

    fn list(&self, path: &str) -> io::Result<Vec<VfsEntry>> {
        std::fs::read_dir(self.local(path))?
            .map(|child| {
                let child = child?;
                let meta = child.metadata()?;
                Ok(entry(
                    child.file_name().to_string_lossy().into_owned(),
                    &meta,
                ))
            })
            .collect()
    }

    fn stat(&self, path: &str) -> io::Result<VfsEntry> {
        let meta = std::fs::metadata(self.local(path))?;
        Ok(entry(nf_core::vfs::file_name(path).to_string(), &meta))
    }

    fn download(
        &self,
        path: &str,
        local_dir: &Path,
        progress: Progress<'_>,
    ) -> io::Result<PathBuf> {
        let to = local_dir.join(nf_core::vfs::file_name(path));
        progress(copy_tree(&self.local(path), &to)?);
        Ok(to)
    }

    fn upload(&self, local: &Path, remote_dir: &str, progress: Progress<'_>) -> io::Result<String> {
        let name = local
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let dest = nf_core::vfs::join(remote_dir, &name);
        progress(copy_tree(local, &self.local(&dest))?);
        Ok(dest)
    }

    fn create_dir(&self, parent: &str, name: &str) -> io::Result<String> {
        let path = nf_core::vfs::join(parent, name);
        std::fs::create_dir(self.local(&path))?;
        Ok(path)
    }

    fn create_file(&self, parent: &str, name: &str) -> io::Result<String> {
        let path = nf_core::vfs::join(parent, name);
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.local(&path))?;
        Ok(path)
    }

    fn rename(&self, path: &str, new_name: &str) -> io::Result<String> {
        let new_path = nf_core::vfs::join(nf_core::vfs::parent(path), new_name);
        if self.local(&new_path).symlink_metadata().is_ok() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        std::fs::rename(self.local(path), self.local(&new_path))?;
        Ok(new_path)
    }

    fn delete(&self, path: &str) -> io::Result<()> {
        let local = self.local(path);
        if local.symlink_metadata()?.is_dir() {
            std::fs::remove_dir_all(local)
        } else {
            std::fs::remove_file(local)
        }
    }
}

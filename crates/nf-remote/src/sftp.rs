//! [`SftpVfs`]: one SSH server as a [`Vfs`] of kind [`VfsKind::Sftp`],
//! spoken through the system's `sftp` (so keys, agent, `~/.ssh/config`
//! aliases and `known_hosts` just work).

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use chrono::Local;
use nf_core::vfs::{self, Progress, Vfs, VfsEntry, VfsKind};
use nf_i18n::tr;

use crate::command::Options;
use crate::config::ServerConfig;
use crate::error::RemoteError;
use crate::local;
use crate::ls::{parse_listing, FileType};
use crate::names::name_problem;
use crate::quote::batch_line;
use crate::session::{Session, COMMAND_DEADLINE};
use crate::walk::{self, TreeItem, FOLDERS_PER_BATCH};

/// Files of up to this many bytes are uploaded together in one batch.
const UPLOAD_BATCH_BYTES: u64 = 8 * 1024 * 1024;
/// … and at most this many of them.
const UPLOAD_BATCH_FILES: usize = 200;

/// An SFTP server. Creating one does no I/O; the connection is made by the
/// first call ([`SftpVfs::home`] when a tab opens). Every method blocks.
pub struct SftpVfs {
    session: Session,
}

impl SftpVfs {
    pub fn new(server: ServerConfig, options: Options) -> Self {
        SftpVfs {
            session: Session::new(server, options),
        }
    }

    pub fn server(&self) -> &ServerConfig {
        self.session.server()
    }

    /// Connect (logging in if needed) and return the login folder, where a
    /// new tab starts. Gives up after about 25 seconds.
    pub fn home(&self) -> io::Result<String> {
        Ok(self.session.home()?)
    }

    /// Close the shared connection now (it would expire by itself).
    pub fn disconnect(&self) {
        self.session.close();
    }

    fn sftp(&self, batch: &str, path: &str) -> io::Result<String> {
        Ok(self
            .session
            .sftp(batch, path, Some(COMMAND_DEADLINE), None)?)
    }

    fn list_raw(&self, path: &str) -> io::Result<Vec<crate::ls::LongEntry>> {
        let batch = format!("{}@ls -lna\n", batch_line("cd", &[path])?);
        let out = self.sftp(&batch, path)?;
        Ok(parse_listing(&out, Local::now()))
    }

    /// The listing entry of `path` (its parent's listing line).
    fn lookup(&self, path: &str) -> io::Result<crate::ls::LongEntry> {
        let name = vfs::file_name(path);
        if name.is_empty() {
            return Ok(crate::ls::LongEntry {
                name: "/".into(),
                file_type: FileType::Dir,
                permissions: 0o755,
                size: 0,
                modified: None,
            });
        }
        self.list_raw(vfs::parent(path))?
            .into_iter()
            .find(|e| e.name == name)
            .ok_or_else(|| {
                RemoteError::NotFound {
                    name: name.to_string(),
                }
                .into()
            })
    }

    /// Fail with `AlreadyExists` if `parent` holds `name`.
    fn ensure_free(&self, parent: &str, name: &str) -> io::Result<()> {
        if self.list_raw(parent)?.iter().any(|e| e.name == name) {
            return Err(RemoteError::AlreadyExists { name: name.into() }.into());
        }
        Ok(())
    }

    /// Every item below `root`, listed level by level.
    fn tree(&self, root: &str) -> io::Result<Vec<TreeItem>> {
        let mut items = Vec::new();
        let mut level = vec![root.to_string()];
        while !level.is_empty() {
            let mut next = Vec::new();
            for chunk in level.chunks(FOLDERS_PER_BATCH) {
                let out = self.sftp(&walk::level_batch(chunk)?, root)?;
                for (_, children) in walk::parse_level(&out, Local::now()) {
                    for child in children {
                        if child.file_type == FileType::Dir {
                            next.push(child.path.clone());
                        }
                        items.push(child);
                    }
                }
            }
            level = next;
        }
        Ok(items)
    }

    fn upload_file(&self, local: &Path, dest: &str, progress: &dyn Fn(u64)) -> io::Result<()> {
        let local_text = local.to_string_lossy();
        let batch = batch_line("put", &[&local_text, dest])?;
        self.session
            .sftp(&batch, dest, None, None)
            .map_err(io::Error::from)?;
        progress(std::fs::metadata(local).map(|m| m.len()).unwrap_or(0));
        Ok(())
    }

    fn upload_folder(&self, local: &Path, dest: &str, progress: Progress<'_>) -> io::Result<()> {
        let local::LocalTree { files, dirs } = local::local_tree(local)?;
        let remote = |rel: &Path| -> String {
            rel.components().fold(dest.to_string(), |acc, c| {
                vfs::join(&acc, &c.as_os_str().to_string_lossy())
            })
        };
        let mut batch = batch_line("mkdir", &[dest])?;
        for dir in &dirs {
            batch.push_str(&batch_line("mkdir", &[&remote(dir)])?);
        }
        self.sftp(&batch, dest)?;
        // Files in batches, so progress moves and a large tree isn't one
        // giant command.
        let mut done = 0u64;
        let mut pending = String::new();
        let (mut pending_bytes, mut pending_files) = (0u64, 0usize);
        let mut flush =
            |pending: &mut String, bytes: &mut u64, count: &mut usize| -> io::Result<()> {
                if pending.is_empty() {
                    return Ok(());
                }
                self.session
                    .sftp(pending, dest, None, None)
                    .map_err(io::Error::from)?;
                done += *bytes;
                progress(done);
                pending.clear();
                (*bytes, *count) = (0, 0);
                Ok(())
            };
        for (rel, size) in &files {
            let local_path = local.join(rel);
            pending.push_str(&batch_line(
                "put",
                &[&local_path.to_string_lossy(), &remote(rel)],
            )?);
            pending_bytes += size;
            pending_files += 1;
            if pending_bytes >= UPLOAD_BATCH_BYTES || pending_files >= UPLOAD_BATCH_FILES {
                flush(&mut pending, &mut pending_bytes, &mut pending_files)?;
            }
        }
        flush(&mut pending, &mut pending_bytes, &mut pending_files)
    }
}

impl Vfs for SftpVfs {
    fn kind(&self) -> VfsKind {
        VfsKind::Sftp
    }

    fn display_name(&self) -> String {
        self.server().display_name().to_string()
    }

    fn display_url(&self, path: &str) -> String {
        let path = if path.is_empty() { "/" } else { path };
        format!("{}{path}", self.server().url())
    }

    fn list(&self, path: &str) -> io::Result<Vec<VfsEntry>> {
        Ok(self
            .list_raw(path)?
            .into_iter()
            .map(|e| VfsEntry {
                is_dir: e.file_type == FileType::Dir,
                size: (e.file_type != FileType::Dir).then_some(e.size),
                modified: e.modified,
                name: e.name,
            })
            .collect())
    }

    fn stat(&self, path: &str) -> io::Result<VfsEntry> {
        let e = self.lookup(path)?;
        Ok(VfsEntry {
            is_dir: e.file_type == FileType::Dir,
            size: (e.file_type != FileType::Dir).then_some(e.size),
            modified: e.modified,
            name: e.name,
        })
    }

    fn download(
        &self,
        path: &str,
        local_dir: &Path,
        progress: Progress<'_>,
    ) -> io::Result<PathBuf> {
        let entry = self.lookup(path)?;
        let dest = local_dir.join(&entry.name);
        if dest.symlink_metadata().is_ok() {
            return Err(RemoteError::AlreadyExists { name: entry.name }.into());
        }
        let temp = local::temp_path(local_dir);
        let temp_text = temp.to_string_lossy().into_owned();
        let command = if entry.file_type == FileType::Dir {
            "get -R"
        } else {
            "get"
        };
        let batch = batch_line(command, &[path, &temp_text])?;
        let tick = || progress(local::measure(&temp));
        let result = self
            .session
            .sftp(&batch, path, None, Some(&tick))
            .map_err(io::Error::from)
            .and_then(|_| {
                progress(local::measure(&temp));
                local::rename_exclusive(&temp, &dest)
            });
        match result {
            Ok(()) => Ok(dest),
            Err(e) => {
                local::remove_partial(&temp);
                if e.kind() == io::ErrorKind::AlreadyExists {
                    return Err(RemoteError::AlreadyExists { name: entry.name }.into());
                }
                Err(e)
            }
        }
    }

    fn upload(&self, local: &Path, remote_dir: &str, progress: Progress<'_>) -> io::Result<String> {
        let name = local
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, tr("nothing to upload")))?;
        let meta = std::fs::metadata(local)?;
        self.ensure_free(remote_dir, &name)?;
        let dest = vfs::join(remote_dir, &name);
        if meta.is_dir() {
            self.upload_folder(local, &dest, progress)?;
        } else {
            self.upload_file(local, &dest, progress)?;
        }
        Ok(dest)
    }

    fn create_dir(&self, parent: &str, name: &str) -> io::Result<String> {
        check_name(name)?;
        self.ensure_free(parent, name)?;
        let path = vfs::join(parent, name);
        self.sftp(&batch_line("mkdir", &[&path])?, &path)?;
        Ok(path)
    }

    fn create_file(&self, parent: &str, name: &str) -> io::Result<String> {
        check_name(name)?;
        self.ensure_free(parent, name)?;
        let path = vfs::join(parent, name);
        let empty = EmptyFile::new()?;
        let empty_text = empty.0.to_string_lossy().into_owned();
        self.sftp(&batch_line("put", &[&empty_text, &path])?, &path)?;
        Ok(path)
    }

    fn rename(&self, path: &str, new_name: &str) -> io::Result<String> {
        check_name(new_name)?;
        let parent = vfs::parent(path);
        let new_path = vfs::join(parent, new_name);
        if new_path == path {
            return Ok(new_path);
        }
        // sftp's rename may replace an existing item; never let it.
        let listing = self.list_raw(parent)?;
        let old = vfs::file_name(path);
        if !listing.iter().any(|e| e.name == old) {
            return Err(RemoteError::NotFound { name: old.into() }.into());
        }
        // Another item with this name, also ignoring case: on a
        // case-insensitive server (a Mac) the rename would replace it.
        let wanted = new_name.to_lowercase();
        if listing
            .iter()
            .any(|e| e.name != old && e.name.to_lowercase() == wanted)
        {
            return Err(RemoteError::AlreadyExists {
                name: new_name.into(),
            }
            .into());
        }
        self.sftp(&batch_line("rename", &[path, &new_path])?, path)?;
        Ok(new_path)
    }

    fn delete(&self, path: &str) -> io::Result<()> {
        if vfs::file_name(path).is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                tr("The server\u{2019}s root folder can\u{2019}t be deleted."),
            ));
        }
        let entry = self.lookup(path)?;
        if entry.file_type != FileType::Dir {
            self.sftp(&batch_line("rm", &[path])?, path)?;
            return Ok(());
        }
        let items = self.tree(path)?;
        self.sftp(&walk::delete_batch(path, &items)?, path)?;
        Ok(())
    }
}

fn check_name(name: &str) -> io::Result<()> {
    match name_problem(name) {
        Some(reason) => Err(RemoteError::InvalidName {
            name: name.into(),
            reason: reason.into(),
        }
        .into()),
        None => Ok(()),
    }
}

/// A zero-byte local file for "New File" (sftp can only create a file by
/// uploading one); removed when dropped.
struct EmptyFile(PathBuf);

impl EmptyFile {
    fn new() -> io::Result<Self> {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path =
            std::env::temp_dir().join(format!("nf-empty-{}-{n}-{stamp}", std::process::id()));
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        Ok(EmptyFile(path))
    }
}

impl Drop for EmptyFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

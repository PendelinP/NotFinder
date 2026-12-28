//! Copying files and folders between the Mac and the phone.
//!
//! Nothing is ever overwritten: local files are created with `create_new`,
//! and names on the phone are checked first (ignoring letter case, as
//! Android does). If a transfer fails halfway, the half-written file is
//! removed; files and folders already completed stay.

use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::time::Duration;

use bytes::Bytes;
use futures::executor::block_on;
use mtp_rs::{ByteRange, NewObjectInfo, ObjectHandle};
use nf_core::vfs::{self, Progress};
use nf_i18n::{tf, tr};

use crate::cache::Node;
use crate::connection::{Connection, StorageSlot, Target};
use crate::error::{Failure, PhoneError};
use crate::{dates, names, ops};

/// Size of the pieces a local file is read in for an upload.
const UPLOAD_CHUNK: usize = 1 << 20;
/// How long to wait for the phone to settle when a download is abandoned.
const CANCEL_TIMEOUT: Duration = Duration::from_secs(5);

/// Running total of bytes moved in one call, reported to the UI.
struct Counter<'a> {
    done: u64,
    progress: Progress<'a>,
}

impl Counter<'_> {
    fn add(&mut self, bytes: u64) {
        self.done += bytes;
        (self.progress)(self.done);
    }
}

pub(crate) fn download(
    conn: &Connection,
    path: &str,
    local_dir: &Path,
    progress: Progress<'_>,
) -> Result<PathBuf, Failure> {
    let resolved = conn.resolve(path)?;
    let name = vfs::file_name(&resolved.path).to_owned();
    let dest = local_dir.join(&name);
    let mut counter = Counter { done: 0, progress };
    match resolved.target {
        Target::Root => Err(PhoneError::NotAllowedHere {
            message: tr("Choose a storage or folder on the phone to copy.").to_owned(),
        }
        .into()),
        Target::Storage(slot) => {
            download_folder(conn, &slot, &resolved.path, None, &dest, &mut counter)?;
            Ok(dest)
        }
        Target::Object { slot, node } if node.is_dir => {
            download_folder(
                conn,
                &slot,
                &resolved.path,
                Some(node.handle),
                &dest,
                &mut counter,
            )?;
            Ok(dest)
        }
        Target::Object { slot, node } => {
            download_file(&slot, node.handle, &dest, &mut counter)?;
            Ok(dest)
        }
    }
}

fn already_exists(dest: &Path) -> Failure {
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Failure::Phone(PhoneError::AlreadyExists { name })
}

fn download_folder(
    conn: &Connection,
    slot: &StorageSlot,
    folder_path: &str,
    folder: Option<ObjectHandle>,
    dest: &Path,
    counter: &mut Counter<'_>,
) -> Result<(), Failure> {
    fs::create_dir(dest).map_err(|e| match e.kind() {
        io::ErrorKind::AlreadyExists => already_exists(dest),
        _ => Failure::Local(e),
    })?;
    for child in conn.list_folder(slot, folder_path, folder)? {
        let child_dest = dest.join(&child.filename);
        if child.is_folder() {
            let child_path = vfs::join(folder_path, &child.filename);
            download_folder(
                conn,
                slot,
                &child_path,
                Some(child.handle),
                &child_dest,
                counter,
            )?;
        } else {
            download_file(slot, child.handle, &child_dest, counter)?;
        }
    }
    Ok(())
}

fn download_file(
    slot: &StorageSlot,
    handle: ObjectHandle,
    dest: &Path,
    counter: &mut Counter<'_>,
) -> Result<(), Failure> {
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dest)
        .map_err(|e| match e.kind() {
            io::ErrorKind::AlreadyExists => already_exists(dest),
            _ => Failure::Local(e),
        })?;
    let result = block_on(write_download(slot, handle, &file, counter));
    match result {
        Ok(modified) => {
            if let Some(time) = modified {
                // Keep the phone's date, as a Finder copy keeps dates.
                let _ = file.set_modified(time);
            }
            Ok(())
        }
        Err(e) => {
            drop(file);
            let _ = fs::remove_file(dest);
            Err(e)
        }
    }
}

/// Stream one file from the phone into `file`. Returns its modification date.
async fn write_download(
    slot: &StorageSlot,
    handle: ObjectHandle,
    mut file: &File,
    counter: &mut Counter<'_>,
) -> Result<Option<std::time::SystemTime>, Failure> {
    let mut download = slot.storage.download(handle, ByteRange::Full).await?;
    let modified = download.modified().as_ref().and_then(dates::to_system_time);
    while let Some(chunk) = download.next_chunk().await {
        let chunk = chunk?;
        if let Err(e) = file.write_all(&chunk) {
            // Stop the phone cleanly before giving up, so the session stays
            // usable.
            let _ = download.cancel(CANCEL_TIMEOUT).await;
            return Err(Failure::Local(e));
        }
        counter.add(chunk.len() as u64);
    }
    file.flush()?;
    Ok(modified)
}

pub(crate) fn upload(
    conn: &Connection,
    local: &Path,
    remote_dir: &str,
    progress: Progress<'_>,
) -> Result<String, Failure> {
    let name = local_name(local)?;
    names::validate_name(&name)?;
    let meta = fs::metadata(local)?;
    let resolved = conn.resolve(remote_dir)?;
    let (slot, folder) = resolved.folder()?;
    ops::ensure_free(conn, &slot, &resolved.path, folder, &name, None)?;
    let mut counter = Counter { done: 0, progress };
    if meta.is_dir() {
        let (path, node) = ops::make_folder(conn, &slot, &resolved.path, folder, &name)?;
        upload_folder_contents(conn, &slot, &path, node, local, &mut counter)?;
        Ok(path)
    } else if meta.is_file() {
        let handle = upload_file(&slot, folder, &name, local, &meta, &mut counter)?;
        let path = vfs::join(&resolved.path, &name);
        let node = Node {
            storage: slot.id(),
            handle,
            is_dir: false,
        };
        conn.remember(path.clone(), node);
        Ok(path)
    } else {
        Err(PhoneError::NotAllowedHere {
            message: tf!("\u{201c}{name}\u{201d} is not a regular file or folder."),
        }
        .into())
    }
}

/// The local item's name, which must be valid Unicode to go to the phone.
fn local_name(local: &Path) -> Result<String, Failure> {
    let name = local.file_name().ok_or_else(|| {
        Failure::Local(io::Error::new(
            io::ErrorKind::InvalidInput,
            tf!("{} has no name", local.display()),
        ))
    })?;
    name.to_str().map(str::to_owned).ok_or_else(|| {
        PhoneError::InvalidName {
            name: name.to_string_lossy().into_owned(),
            reason: tr("it is not valid Unicode").to_owned(),
        }
        .into()
    })
}

/// Upload what is inside the local folder `local` into the new, empty phone
/// folder at `path`. Symbolic links to files are followed; links to folders
/// and special files are skipped, as are `.DS_Store` files.
fn upload_folder_contents(
    conn: &Connection,
    slot: &StorageSlot,
    path: &str,
    node: Node,
    local: &Path,
    counter: &mut Counter<'_>,
) -> Result<(), Failure> {
    let mut entries: Vec<_> = fs::read_dir(local)?.collect::<io::Result<_>>()?;
    entries.sort_by_key(|e| e.file_name());
    // The phone folder is new, so only names within this upload can collide
    // (two local names differing only in case, on a case-sensitive volume).
    let mut taken: HashSet<String> = HashSet::new();
    for entry in entries {
        let child = entry.path();
        let name = local_name(&child)?;
        if names::skip_on_upload(&name) {
            continue;
        }
        names::validate_name(&name)?;
        let link = entry.file_type()?.is_symlink();
        let Ok(meta) = fs::metadata(&child) else {
            log::warn!("skipping {}: broken link", child.display());
            continue;
        };
        if !(meta.is_file() || meta.is_dir()) || (link && meta.is_dir()) {
            log::info!("skipping {}: not a regular file or folder", child.display());
            continue;
        }
        if !taken.insert(name.to_lowercase()) {
            return Err(PhoneError::AlreadyExists { name }.into());
        }
        if meta.is_dir() {
            let (child_path, child_node) =
                ops::make_folder(conn, slot, path, Some(node.handle), &name)?;
            upload_folder_contents(conn, slot, &child_path, child_node, &child, counter)?;
        } else {
            let handle = upload_file(slot, Some(node.handle), &name, &child, &meta, counter)?;
            conn.remember(
                vfs::join(path, &name),
                Node {
                    storage: slot.id(),
                    handle,
                    is_dir: false,
                },
            );
        }
    }
    Ok(())
}

/// Upload one local file. A partially written object is deleted again.
fn upload_file(
    slot: &StorageSlot,
    parent: Option<ObjectHandle>,
    name: &str,
    local: &Path,
    meta: &fs::Metadata,
    counter: &mut Counter<'_>,
) -> Result<ObjectHandle, Failure> {
    let mut info = NewObjectInfo::file(name, meta.len());
    if let Some(date) = meta.modified().ok().and_then(dates::from_system_time) {
        info = info.with_modified(date);
    }
    let file = File::open(local)?;
    let base = counter.done;
    let progress = counter.progress;
    let result = block_on(slot.storage.upload_with_progress(
        parent,
        info,
        Box::pin(read_chunks(file)),
        |p| {
            progress(base + p.bytes_transferred);
            ControlFlow::Continue(())
        },
    ));
    match result {
        Ok(handle) => {
            counter.done = base + meta.len();
            Ok(handle)
        }
        Err(err) => {
            if let Some(partial) = err.partial {
                if let Err(e) = block_on(slot.storage.delete(partial)) {
                    log::warn!("could not remove the partial upload of {name}: {e}");
                }
            }
            Err(err.source.into())
        }
    }
}

/// A local file as a stream of chunks for mtp-rs.
fn read_chunks(file: File) -> impl futures::Stream<Item = io::Result<Bytes>> + Send {
    futures::stream::unfold(Some(file), |file| async move {
        let mut file = file?;
        let mut buf = vec![0u8; UPLOAD_CHUNK];
        match file.read(&mut buf) {
            Ok(0) => None,
            Ok(n) => {
                buf.truncate(n);
                Some((Ok(Bytes::from(buf)), Some(file)))
            }
            Err(e) => Some((Err(e), None)),
        }
    })
}

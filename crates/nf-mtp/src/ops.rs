//! Listing and changing items on the phone (everything but transfers).

use futures::executor::block_on;
use mtp_rs::{NewObjectInfo, ObjectHandle, ObjectInfo};
use nf_core::vfs::{self, VfsEntry};
use nf_i18n::tr;

use crate::cache::Node;
use crate::connection::{Connection, StorageSlot, Target};
use crate::error::{Failure, PhoneError};
use crate::{dates, names};

/// An object listing entry as a [`VfsEntry`].
pub(crate) fn entry(info: &ObjectInfo) -> VfsEntry {
    let is_dir = info.is_folder();
    VfsEntry {
        name: info.filename.clone(),
        is_dir,
        size: (!is_dir).then_some(info.size),
        modified: info.modified.as_ref().and_then(dates::to_system_time),
    }
}

fn folder_entry(name: &str) -> VfsEntry {
    VfsEntry {
        name: name.to_owned(),
        is_dir: true,
        size: None,
        modified: None,
    }
}

fn not_allowed(message: &str) -> Failure {
    PhoneError::NotAllowedHere {
        message: message.to_owned(),
    }
    .into()
}

pub(crate) fn list(conn: &Connection, path: &str) -> Result<Vec<VfsEntry>, Failure> {
    let resolved = conn.resolve(path)?;
    if let Target::Root = resolved.target {
        let slots = conn.storages(true)?;
        return Ok(slots.iter().map(|s| folder_entry(&s.name)).collect());
    }
    let (slot, folder) = resolved.folder()?;
    let children = conn.list_folder(&slot, &resolved.path, folder)?;
    Ok(children.iter().map(entry).collect())
}

pub(crate) fn stat(conn: &Connection, path: &str) -> Result<VfsEntry, Failure> {
    let resolved = conn.resolve(path)?;
    match resolved.target {
        Target::Root => Ok(folder_entry("")),
        Target::Storage(slot) => Ok(folder_entry(&slot.name)),
        Target::Object { slot, node } => {
            let info = block_on(slot.storage.get_object_info(node.handle))?;
            Ok(entry(&info))
        }
    }
}

/// Fail with `AlreadyExists` if `name` is taken in the folder (letter case
/// ignored, as on Android). `except` is an object allowed to hold the name
/// (the item being renamed).
pub(crate) fn ensure_free(
    conn: &Connection,
    slot: &StorageSlot,
    folder_path: &str,
    folder: Option<ObjectHandle>,
    name: &str,
    except: Option<ObjectHandle>,
) -> Result<(), Failure> {
    let children = conn.list_folder(slot, folder_path, folder)?;
    let taken = children
        .iter()
        .any(|c| Some(c.handle) != except && names::same_name(&c.filename, name));
    if taken {
        return Err(PhoneError::AlreadyExists {
            name: name.to_owned(),
        }
        .into());
    }
    Ok(())
}

/// Create a folder and remember it. The name must already be checked.
pub(crate) fn make_folder(
    conn: &Connection,
    slot: &StorageSlot,
    parent_path: &str,
    parent: Option<ObjectHandle>,
    name: &str,
) -> Result<(String, Node), Failure> {
    let handle = block_on(slot.storage.create_folder(parent, name))?;
    let path = vfs::join(parent_path, name);
    let node = Node {
        storage: slot.id(),
        handle,
        is_dir: true,
    };
    conn.remember(path.clone(), node);
    Ok((path, node))
}

pub(crate) fn create_dir(conn: &Connection, parent: &str, name: &str) -> Result<String, Failure> {
    names::validate_name(name)?;
    let resolved = conn.resolve(parent)?;
    let (slot, folder) = resolved.folder()?;
    ensure_free(conn, &slot, &resolved.path, folder, name, None)?;
    let (path, _) = make_folder(conn, &slot, &resolved.path, folder, name)?;
    Ok(path)
}

pub(crate) fn create_file(conn: &Connection, parent: &str, name: &str) -> Result<String, Failure> {
    names::validate_name(name)?;
    let resolved = conn.resolve(parent)?;
    let (slot, folder) = resolved.folder()?;
    ensure_free(conn, &slot, &resolved.path, folder, name, None)?;
    let mut info = NewObjectInfo::file(name, 0);
    if let Some(now) = dates::from_system_time(std::time::SystemTime::now()) {
        info = info.with_modified(now);
    }
    let empty = futures::stream::empty::<Result<bytes::Bytes, std::io::Error>>();
    let handle = block_on(slot.storage.upload(folder, info, empty)).map_err(|e| e.source)?;
    let path = vfs::join(&resolved.path, name);
    conn.remember(
        path.clone(),
        Node {
            storage: slot.id(),
            handle,
            is_dir: false,
        },
    );
    Ok(path)
}

pub(crate) fn rename(conn: &Connection, path: &str, new_name: &str) -> Result<String, Failure> {
    names::validate_name(new_name)?;
    let resolved = conn.resolve(path)?;
    let Target::Object { slot, node } = resolved.target else {
        return Err(not_allowed(tr("The phone's storages can't be renamed.")));
    };
    let old_name = vfs::file_name(&resolved.path);
    let parent_path = vfs::parent(&resolved.path).to_owned();
    if old_name == new_name {
        return Ok(resolved.path);
    }
    if !conn.device.supports_rename() {
        return Err(PhoneError::Unsupported {
            device: conn.device_name.clone(),
            action: "renaming".to_owned(),
        }
        .into());
    }
    let parent = conn.resolve(&parent_path)?;
    let (_, folder) = parent.folder()?;
    ensure_free(
        conn,
        &slot,
        &parent.path,
        folder,
        new_name,
        Some(node.handle),
    )?;
    block_on(slot.storage.rename(node.handle, new_name))?;
    conn.forget(&resolved.path);
    let new_path = vfs::join(&parent.path, new_name);
    conn.remember(new_path.clone(), node);
    Ok(new_path)
}

pub(crate) fn delete(conn: &Connection, path: &str) -> Result<(), Failure> {
    let resolved = conn.resolve(path)?;
    let Target::Object { slot, node } = resolved.target else {
        return Err(not_allowed(tr(
            "A whole storage can't be deleted. Open it and delete the items inside instead.",
        )));
    };
    let result = delete_tree(&slot, node.handle, node.is_dir);
    conn.forget(&resolved.path);
    result
}

/// Delete an object. Android deletes a folder with everything in it in one
/// request; for devices that refuse that, the folder is emptied first.
fn delete_tree(slot: &StorageSlot, handle: ObjectHandle, is_dir: bool) -> Result<(), Failure> {
    if is_dir {
        match block_on(slot.storage.delete(handle)) {
            Ok(()) => return Ok(()),
            Err(e) if is_refusal(&e) => {
                log::debug!("folder delete refused ({e}); deleting its contents first");
            }
            Err(e) => return Err(e.into()),
        }
        for child in block_on(slot.storage.list_objects(Some(handle)))? {
            delete_tree(slot, child.handle, child.is_folder())?;
        }
    }
    block_on(slot.storage.delete(handle))?;
    Ok(())
}

/// Whether the device answered "no" (and is fine), as opposed to the session
/// failing or the handle going stale.
fn is_refusal(e: &mtp_rs::Error) -> bool {
    use mtp_rs::Error as E;
    !matches!(
        e,
        E::Disconnected | E::NoDevice | E::DeviceReset | E::Timeout | E::StaleHandle | E::Cancelled
    )
}

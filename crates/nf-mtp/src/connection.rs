//! One open MTP session: the device, its storages, and the handle cache.
//!
//! Every method blocks the calling thread (the [`Vfs`](nf_core::vfs::Vfs)
//! contract is blocking); mtp-rs futures are driven with
//! `futures::executor::block_on`, which needs no async runtime.

use std::sync::Arc;

use futures::executor::block_on;
use mtp_rs::{MtpDevice, ObjectHandle, ObjectInfo, Storage, StorageId};
use nf_i18n::tr;
use parking_lot::Mutex;

use crate::cache::{HandleCache, Node};
use crate::error::{Failure, PhoneError};
use crate::names;

/// A storage and the folder name it has under `/`.
#[derive(Clone)]
pub(crate) struct StorageSlot {
    pub name: String,
    pub storage: Arc<Storage>,
}

impl StorageSlot {
    pub fn id(&self) -> StorageId {
        self.storage.id()
    }

    /// Canonical path of the storage's root folder.
    pub fn path(&self) -> String {
        names::join_all(&[&self.name])
    }
}

/// What a path names.
#[derive(Clone)]
pub(crate) enum Target {
    /// `/`, the list of storages.
    Root,
    /// The root folder of a storage.
    Storage(StorageSlot),
    /// A file or folder inside a storage.
    Object { slot: StorageSlot, node: Node },
}

/// A resolved path: what it names and its canonical spelling (the names as
/// the phone spells them).
#[derive(Clone)]
pub(crate) struct Resolved {
    pub target: Target,
    pub path: String,
}

impl Resolved {
    /// The storage and the handle to list for a folder (`None` = storage
    /// root), or `NotAFolder`.
    pub fn folder(&self) -> Result<(StorageSlot, Option<ObjectHandle>), Failure> {
        match &self.target {
            Target::Storage(slot) => Ok((slot.clone(), None)),
            Target::Object { slot, node } if node.is_dir => Ok((slot.clone(), Some(node.handle))),
            Target::Object { .. } => Err(PhoneError::NotAFolder {
                name: nf_core::vfs::file_name(&self.path).to_owned(),
            }
            .into()),
            Target::Root => Err(PhoneError::NotAllowedHere {
                message: tr("Files and folders go inside one of the phone's storages, such as \u{201c}Internal shared storage\u{201d}.").to_owned(),
            }
            .into()),
        }
    }
}

/// A phone that reports no storage at all is locked: Android hides its
/// storage until the phone is unlocked (and adds it then).
fn unless_locked<T>(storages: Vec<T>, device: &str) -> Result<Vec<T>, PhoneError> {
    if storages.is_empty() {
        return Err(PhoneError::Locked {
            device: device.to_owned(),
        });
    }
    Ok(storages)
}

pub(crate) struct Connection {
    pub device: MtpDevice,
    pub device_name: String,
    storages: Mutex<Vec<StorageSlot>>,
    cache: Mutex<HandleCache>,
}

impl Connection {
    pub fn new(device: MtpDevice, device_name: String) -> Self {
        Self {
            device,
            device_name,
            storages: Mutex::new(Vec::new()),
            cache: Mutex::new(HandleCache::default()),
        }
    }

    /// The phone's storages. With `refresh`, or when none are known yet, they
    /// are fetched again. No storage at all means the phone is locked.
    pub fn storages(&self, refresh: bool) -> Result<Vec<StorageSlot>, Failure> {
        if !refresh {
            let known = self.storages.lock().clone();
            if !known.is_empty() {
                return Ok(known);
            }
        }
        let fetched = block_on(self.device.storages())?;
        let descriptions: Vec<_> = fetched
            .iter()
            .map(|s| (s.info().description.clone(), s.info().storage_type))
            .collect();
        let slots: Vec<StorageSlot> = names::storage_names(&descriptions)
            .into_iter()
            .zip(fetched)
            .map(|(name, storage)| StorageSlot {
                name,
                storage: Arc::new(storage),
            })
            .collect();
        {
            let mut known = self.storages.lock();
            let same = known.len() == slots.len()
                && known
                    .iter()
                    .zip(&slots)
                    .all(|(a, b)| a.id() == b.id() && a.name == b.name);
            if !same {
                self.cache.lock().clear();
            }
            *known = slots.clone();
        }
        Ok(unless_locked(slots, &self.device_name)?)
    }

    fn storage_named(&self, name: &str) -> Result<StorageSlot, Failure> {
        let find = |slots: &[StorageSlot]| names::find_by_name(slots, name, |s| &s.name).cloned();
        if let Some(slot) = find(&self.storages(false)?) {
            return Ok(slot);
        }
        find(&self.storages(true)?).ok_or_else(|| {
            PhoneError::NotFound {
                path: names::join_all(&[name]),
            }
            .into()
        })
    }

    /// List a folder on the device (never from the cache) and remember the
    /// children's handles.
    pub fn list_folder(
        &self,
        slot: &StorageSlot,
        folder_path: &str,
        folder: Option<ObjectHandle>,
    ) -> Result<Vec<ObjectInfo>, Failure> {
        let children = block_on(slot.storage.list_objects(folder))?;
        let storage = slot.id();
        self.cache.lock().replace_children(
            folder_path,
            children.iter().map(|o| {
                (
                    o.filename.as_str(),
                    Node {
                        storage,
                        handle: o.handle,
                        is_dir: o.is_folder(),
                    },
                )
            }),
        );
        Ok(children)
    }

    /// Resolve a phone path name by name, using cached handles where possible.
    pub fn resolve(&self, path: &str) -> Result<Resolved, Failure> {
        let parts = names::components(path);
        let Some((storage_name, rest)) = parts.split_first() else {
            return Ok(Resolved {
                target: Target::Root,
                path: "/".to_owned(),
            });
        };
        let slot = self.storage_named(storage_name)?;
        let mut current = slot.path();
        let mut parent: Option<Node> = None;
        for (i, name) in rest.iter().enumerate() {
            if let Some(p) = parent {
                if !p.is_dir {
                    return Err(PhoneError::NotFound {
                        path: names::join_all(&parts[..=i + 1]),
                    }
                    .into());
                }
            }
            let wanted = nf_core::vfs::join(&current, name);
            let cached = self.cache.lock().get(&wanted);
            let (node, actual) = match cached {
                Some(node) => (node, wanted),
                None => {
                    let children = self.list_folder(&slot, &current, parent.map(|p| p.handle))?;
                    let found = names::find_by_name(&children, name, |o| &o.filename);
                    let Some(info) = found else {
                        return Err(PhoneError::NotFound {
                            path: names::join_all(&parts[..=i + 1]),
                        }
                        .into());
                    };
                    let node = Node {
                        storage: slot.id(),
                        handle: info.handle,
                        is_dir: info.is_folder(),
                    };
                    (node, nf_core::vfs::join(&current, &info.filename))
                }
            };
            parent = Some(node);
            current = actual;
        }
        let target = match parent {
            None => Target::Storage(slot),
            Some(node) => Target::Object { slot, node },
        };
        Ok(Resolved {
            target,
            path: current,
        })
    }

    /// Remember a newly created or renamed object.
    pub fn remember(&self, path: String, node: Node) {
        self.cache.lock().insert(path, node);
    }

    /// Forget `path` and everything below it.
    pub fn forget(&self, path: &str) {
        self.cache.lock().remove_subtree(path);
    }

    /// Forget every cached handle (after the phone re-keyed objects).
    pub fn forget_all(&self) {
        self.cache.lock().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_storage_means_locked() {
        let err = unless_locked(Vec::<u32>::new(), "Pixel 8").unwrap_err();
        assert_eq!(
            err,
            PhoneError::Locked {
                device: "Pixel 8".into()
            }
        );
        assert!(err.to_string().contains("Unlock"), "{err}");
        assert_eq!(unless_locked(vec![1, 2], "Pixel 8"), Ok(vec![1, 2]));
    }
}

//! A stand-in for an app that puts empty files on the pasteboard and fills
//! them only once somebody asks for their contents, as remote desktop apps
//! do (issue #123). For tests only.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, AllocAnyThread, DefinedClass};
use objc2_foundation::{
    NSError, NSFileCoordinator, NSFilePresenter, NSOperationQueue, NSString, NSURL,
};

use crate::files::file_url;

/// What the app does when it is asked for a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Fills it.
    Fills,
    /// Fills it, and empties it again once it has been read.
    FillsForNow,
    /// Never answers.
    Hangs,
    /// Says that it can't.
    Fails,
}

struct Ivars {
    path: PathBuf,
    contents: Vec<u8>,
    answer: Answer,
    asked: Arc<AtomicUsize>,
    queue: Retained<NSOperationQueue>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements; no Drop impl.
    #[unsafe(super = NSObject)]
    #[ivars = Ivars]
    struct Presenter;

    unsafe impl NSObjectProtocol for Presenter {}

    unsafe impl NSFilePresenter for Presenter {
        #[unsafe(method_id(presentedItemURL))]
        fn url(&self) -> Option<Retained<NSURL>> {
            Some(file_url(&self.ivars().path))
        }

        #[unsafe(method_id(presentedItemOperationQueue))]
        fn queue(&self) -> Retained<NSOperationQueue> {
            self.ivars().queue.clone()
        }

        #[unsafe(method(relinquishPresentedItemToReader:))]
        fn relinquish(&self, reader: &DynBlock<dyn Fn(*mut DynBlock<dyn Fn()>)>) {
            let ivars = self.ivars();
            ivars.asked.fetch_add(1, Ordering::SeqCst);
            if ivars.answer == Answer::Hangs {
                return;
            }
            std::fs::write(&ivars.path, &ivars.contents).unwrap();
            let (path, answer) = (ivars.path.clone(), ivars.answer);
            let done_reading = RcBlock::new(move || {
                if answer == Answer::FillsForNow {
                    std::fs::write(&path, "").ok();
                }
            });
            reader.call((RcBlock::as_ptr(&done_reading),));
        }

        #[unsafe(method(savePresentedItemChangesWithCompletionHandler:))]
        fn save(&self, done: &DynBlock<dyn Fn(*mut NSError)>) {
            if self.ivars().answer != Answer::Fails {
                return done.call((std::ptr::null_mut(),));
            }
            let domain = NSString::from_str("NFProvider");
            // SAFETY: no user info.
            let error = unsafe { NSError::errorWithDomain_code_userInfo(&domain, 1, None) };
            done.call((Retained::as_ptr(&error).cast_mut(),));
        }
    }
);

/// The app; it is gone when dropped.
pub struct Provider {
    presenters: Vec<Retained<Presenter>>,
    asked: Arc<AtomicUsize>,
}

impl Provider {
    /// Put an empty file at each path, to be filled with its contents.
    pub fn new(files: &[(&Path, &str)], answer: Answer) -> Provider {
        let asked = Arc::new(AtomicUsize::new(0));
        let presenters = files
            .iter()
            .map(|(path, contents)| {
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, "").unwrap();
                let presenter = Presenter::alloc().set_ivars(Ivars {
                    path: path.to_path_buf(),
                    contents: contents.as_bytes().to_vec(),
                    answer,
                    asked: asked.clone(),
                    queue: NSOperationQueue::new(),
                });
                // SAFETY: NSObject's init.
                let presenter: Retained<Presenter> = unsafe { msg_send![super(presenter), init] };
                NSFileCoordinator::addFilePresenter(ProtocolObject::from_ref(&*presenter));
                presenter
            })
            .collect();
        Provider { presenters, asked }
    }

    /// How often it was asked for a file.
    pub fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }
}

impl Drop for Provider {
    fn drop(&mut self) {
        for presenter in &self.presenters {
            NSFileCoordinator::removeFilePresenter(ProtocolObject::from_ref(&**presenter));
        }
    }
}

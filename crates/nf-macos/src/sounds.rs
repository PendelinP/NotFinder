//! Finder's sounds (spec 20 "Sounds"): the files macOS itself ships,
//! played as interface sounds. macOS plays those at the alert volume, on
//! the device chosen for sound effects, and not at all when "Play user
//! interface sound effects" is off in System Settings › Sound.

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::OnceLock;

use objc2::rc::{autoreleasepool, Retained};
use objc2_foundation::{NSString, NSURL};

#[link(name = "AudioToolbox", kind = "framework")]
extern "C" {
    fn AudioServicesCreateSystemSoundID(url: *const c_void, id: *mut u32) -> i32;
    fn AudioServicesPlaySystemSoundWithCompletion(id: u32, completion: *const c_void);
}

/// Where macOS keeps the sounds of Finder and the Dock.
const FOLDER: &str =
    "/System/Library/Components/CoreAudio.component/Contents/SharedSupport/SystemSounds";

/// What a sound says, with the file Finder plays for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    /// Items landed in the Trash.
    Trashed,
    /// Items were deleted for good (Empty Trash, Delete Immediately).
    Deleted,
    /// A copy or move is done.
    Transferred,
}

impl Sound {
    #[cfg(test)]
    const ALL: [Sound; 3] = [Sound::Trashed, Sound::Deleted, Sound::Transferred];

    fn file(self) -> PathBuf {
        // "finder/move to trash.aif" exists too, but Finder doesn't play it.
        Path::new(FOLDER).join(match self {
            Sound::Trashed => "dock/drag to trash.aif",
            Sound::Deleted => "finder/empty trash.aif",
            Sound::Transferred => "system/Volume Mount.aif",
        })
    }

    /// The sound registered with macOS, once per run; `None` if this
    /// macOS doesn't have the file.
    fn id(self) -> Option<u32> {
        static IDS: [OnceLock<Option<u32>>; 3] = [const { OnceLock::new() }; 3];
        *IDS[self as usize].get_or_init(|| {
            let file = self.file();
            register(&file)
                .map_err(|status| log::warn!("can't load the sound {file:?}: error {status}"))
                .ok()
        })
    }
}

fn register(file: &Path) -> Result<u32, i32> {
    autoreleasepool(|_| {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
        let mut id = 0;
        // SAFETY: an NSURL is toll-free bridged to the CFURL this expects,
        // and `id` is valid for the call.
        let status =
            unsafe { AudioServicesCreateSystemSoundID(Retained::as_ptr(&url).cast(), &mut id) };
        if status == 0 {
            Ok(id)
        } else {
            Err(status)
        }
    })
}

/// Start playing `sound` and return. The first call for a sound talks to
/// macOS's sound server: call it off the main thread.
pub fn play(sound: Sound) {
    if let Some(id) = sound.id() {
        log::debug!("playing the sound {sound:?}");
        // SAFETY: a registered sound; the completion block may be NULL.
        unsafe { AudioServicesPlaySystemSoundWithCompletion(id, ptr::null()) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_has_every_sound() {
        for sound in Sound::ALL {
            assert!(sound.file().is_file(), "{:?}", sound.file());
        }
    }
}

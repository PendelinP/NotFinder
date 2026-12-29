//! What Finder knows about tags (spec 40 F38), and settings of macOS that
//! it follows.

use std::fs::{self, File};
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use objc2::rc::{autoreleasepool, Retained};
use objc2::AllocAnyThread;
use objc2_foundation::{
    NSArray, NSNumber, NSString, NSURLLabelNumberKey, NSURLTagNamesKey, NSUserDefaults, NSURL,
};

/// The names in Finder's tag list (Settings › Tags, the ones its menu
/// shows), in its order and as they are stored on files: a German Finder
/// has "Rot". Empty if Finder never saved one.
pub fn favorite_tags() -> Vec<String> {
    autoreleasepool(|_| {
        let finder = NSUserDefaults::initWithSuiteName(
            NSUserDefaults::alloc(),
            Some(&NSString::from_str("com.apple.finder")),
        );
        finder
            .map(|defaults| strings(&defaults, "FavoriteTagNames"))
            .unwrap_or_default()
    })
}

/// The colour Finder shows for the tag `name`, 1 to 7; 0 if it has none or
/// Finder doesn't know it. Takes about a millisecond.
///
/// No API tells it, but macOS looks it up when an app sets tags by name.
/// So an empty file in the temporary folder gets the tag, and its colour
/// label is the answer.
pub fn tag_color(name: &str) -> u8 {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let file = std::env::temp_dir().join(format!(
        "notfinder-tag-{}-{}",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    let color = File::create_new(&file).and_then(|_| color_when_tagged(&file, name));
    let _ = fs::remove_file(&file);
    color.unwrap_or_else(|e| {
        log::warn!("can't ask macOS for the colour of a tag: {e}");
        0
    })
}

/// Give `file` the tag `name` and read which colour that made it.
fn color_when_tagged(file: &Path, name: &str) -> io::Result<u8> {
    autoreleasepool(|_| {
        // One URL per step: a URL remembers the values it has seen.
        let url = || NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
        let names = NSArray::from_retained_slice(&[NSString::from_str(name)]);
        // SAFETY: tag names are an array of strings.
        unsafe { url().setResourceValue_forKey_error(Some(&names), NSURLTagNamesKey) }
            .map_err(|e| io::Error::other(e.localizedDescription().to_string()))?;
        let mut label = None;
        // SAFETY: the value's type is checked below.
        unsafe { url().getResourceValue_forKey_error(&mut label, NSURLLabelNumberKey) }
            .map_err(|e| io::Error::other(e.localizedDescription().to_string()))?;
        let label = label.and_then(|l| l.downcast::<NSNumber>().ok());
        Ok(label.map_or(0, |l| l.as_u8()))
    })
}

/// The user's languages, the preferred one first (`de-AT`).
pub fn preferred_languages() -> Vec<String> {
    autoreleasepool(|_| strings(&NSUserDefaults::standardUserDefaults(), "AppleLanguages"))
}

/// How long dragged files rest on a folder before it opens ("Spring-loading"
/// in System Settings › Accessibility › Pointer Control), `None` if that is
/// off. Quick enough for the main thread.
pub fn spring_loading() -> Option<Duration> {
    autoreleasepool(|_| {
        let defaults = NSUserDefaults::standardUserDefaults();
        let set = |key: &str| {
            let key = NSString::from_str(key);
            defaults.objectForKey(&key).map(|_| key)
        };
        spring_delay(
            set("com.apple.springing.enabled").map(|key| defaults.boolForKey(&key)),
            set("com.apple.springing.delay").map(|key| defaults.doubleForKey(&key)),
        )
    })
}

/// The delay for what the settings say; `None` for one that was never
/// changed, which macOS leaves out.
fn spring_delay(enabled: Option<bool>, seconds: Option<f64>) -> Option<Duration> {
    let seconds = seconds.filter(|s| s.is_finite()).unwrap_or(0.5);
    enabled
        .unwrap_or(true)
        .then(|| Duration::from_secs_f64(seconds.clamp(0.1, 5.0)))
}

/// The non-empty strings of an array in `defaults`.
fn strings(defaults: &Retained<NSUserDefaults>, key: &str) -> Vec<String> {
    defaults
        .stringArrayForKey(&NSString::from_str(key))
        .map(|array| array.iter().map(|s| s.to_string()).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .filter(|s| !s.trim().is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::spring_delay;
    use std::time::Duration;

    #[test]
    fn folders_open_after_the_delay_macos_is_set_to() {
        let ms = |ms| Some(Duration::from_millis(ms));
        assert_eq!(spring_delay(None, None), ms(500));
        assert_eq!(spring_delay(Some(true), Some(1.25)), ms(1250));
        assert_eq!(spring_delay(Some(false), Some(0.5)), None);
        // A setting nobody could have picked neither flickers nor hangs.
        assert_eq!(spring_delay(Some(true), Some(0.0)), ms(100));
        assert_eq!(spring_delay(Some(true), Some(f64::NAN)), ms(500));
    }

    #[test]
    fn reading_the_settings_gives_no_empty_names() {
        // What is in them depends on the Mac.
        assert!(super::favorite_tags().iter().all(|n| !n.is_empty()));
        assert!(super::preferred_languages().iter().all(|n| !n.is_empty()));
    }

    #[test]
    fn colours_come_from_finders_list() {
        // Finder can't know this one.
        assert_eq!(super::tag_color("NotFinder test: no such tag"), 0);
        // What it calls red depends on the Mac, but no tag has another
        // number than these.
        let favorites = super::favorite_tags();
        assert!(favorites.iter().all(|n| super::tag_color(n) <= 7));
        let mine = format!("notfinder-tag-{}-", std::process::id());
        let left = std::fs::read_dir(std::env::temp_dir()).unwrap();
        let left = left.flatten().map(|e| e.file_name());
        assert!(!left
            .into_iter()
            .any(|n| n.to_string_lossy().starts_with(&mine)));
    }
}

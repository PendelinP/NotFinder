//! What Finder's settings say about tags (spec 40 F38).

use objc2::rc::{autoreleasepool, Retained};
use objc2::AllocAnyThread;
use objc2_foundation::{NSString, NSUserDefaults};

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

/// The user's languages, the preferred one first (`de-AT`).
pub fn preferred_languages() -> Vec<String> {
    autoreleasepool(|_| strings(&NSUserDefaults::standardUserDefaults(), "AppleLanguages"))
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
    #[test]
    fn reading_the_settings_gives_no_empty_names() {
        // What is in them depends on the Mac.
        assert!(super::favorite_tags().iter().all(|n| !n.is_empty()));
        assert!(super::preferred_languages().iter().all(|n| !n.is_empty()));
    }
}

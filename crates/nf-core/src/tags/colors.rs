//! What colour a gray tag really has (spec 40 F38).
//!
//! In iCloud Drive macOS overwrites the colour stored with a tag: moments
//! after it was set, every colour is gray, on the file and in its label
//! (Apple's FB21946632, <https://developer.apple.com/forums/thread/815556>).
//! A copy outside iCloud keeps the gray. Finder still shows the right
//! colour, because it goes by its own list of tags.
//!
//! So gray on a file only means "some colour" and is looked up here. The
//! other colours, and none, are never overwritten and count as they are.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError, RwLock};
use std::time::{Duration, Instant};

use super::{color_of, name_key, Tag};

/// Gray's number, and what iCloud Drive makes of every colour.
pub const GRAY: u8 = 1;

/// Finder's answer is good for this long: the user may change a tag's
/// colour there.
const ASK_AGAIN_AFTER: Duration = Duration::from_secs(60);

/// Asks Finder for a tag's colour; the app sets it ([`set_finder_colors`]).
static FINDER: OnceLock<fn(&str) -> u8> = OnceLock::new();
/// Finder's answers by [`name_key`].
static ANSWERS: Mutex<Option<HashMap<String, (u8, Instant)>>> = Mutex::new(None);
/// Colours the app knows from elsewhere, by [`name_key`].
static KNOWN: RwLock<Option<HashMap<String, u8>>> = RwLock::new(None);

/// Say how to ask Finder for a tag's colour, 0 if it knows none. Call it
/// once at launch, before the first listing.
pub fn set_finder_colors(ask: fn(&str) -> u8) {
    let _ = FINDER.set(ask);
}

/// The coloured ones of `tags` tell the colour of gray tags Finder doesn't
/// know; of two with the same name the last counts. Replaces what was
/// known before and returns whether that changed anything.
pub fn set_known_colors<'a>(tags: impl IntoIterator<Item = &'a Tag>) -> bool {
    let colors: HashMap<String, u8> = tags
        .into_iter()
        .filter(|t| t.color > GRAY)
        .map(|t| (name_key(&t.name), t.color))
        .collect();
    let mut known = KNOWN.write().unwrap_or_else(PoisonError::into_inner);
    let changed = known.as_ref().map_or(!colors.is_empty(), |k| *k != colors);
    *known = Some(colors);
    changed
}

/// The colour to show for the tag `name` that has `stored` on the file.
/// Blocks briefly when it has to ask Finder.
pub(super) fn real_color(name: &str, stored: u8) -> u8 {
    if stored != GRAY {
        return stored;
    }
    let key = name_key(name);
    let known = KNOWN.read().unwrap_or_else(PoisonError::into_inner);
    let known = known.as_ref().and_then(|k| k.get(&key).copied());
    pick(name, ask_finder(name, key), known.unwrap_or(0))
}

/// A colour tag has the colour Finder gives it, else the one it is named
/// after. For the user's own, Finder's gray may come from a file in iCloud
/// Drive, so any other colour counts more.
fn pick(name: &str, finder: u8, known: u8) -> u8 {
    match color_of(name) {
        Some(_) if finder != 0 => finder,
        Some(named) => named,
        None => [finder, known]
            .into_iter()
            .find(|&c| c > GRAY)
            .unwrap_or(GRAY),
    }
}

/// Finder's colour for the tag. Files share an answer: a folder may have
/// thousands of gray tags, but only a few different ones.
fn ask_finder(name: &str, key: String) -> u8 {
    let Some(ask) = FINDER.get() else {
        return 0;
    };
    let mut answers = ANSWERS.lock().unwrap_or_else(PoisonError::into_inner);
    let answers = answers.get_or_insert_with(HashMap::new);
    match answers.get(&key) {
        Some((color, asked)) if asked.elapsed() < ASK_AGAIN_AFTER => *color,
        _ => {
            let color = ask(name);
            answers.insert(key, (color, Instant::now()));
            color
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_gray_is_looked_up() {
        // "Red" is red, whatever iCloud Drive made of it.
        assert_eq!(real_color("Red", GRAY), 6);
        assert_eq!(real_color("rot", GRAY), 6);
        assert_eq!(real_color("Gray", GRAY), GRAY);
        // Any other colour is the file's own, and so is none.
        assert_eq!(real_color("Red", 4), 4);
        assert_eq!(real_color("Red", 0), 0);
    }

    #[test]
    fn finder_decides_then_the_name_then_what_is_known() {
        assert_eq!(pick("Red", 6, 0), 6);
        assert_eq!(pick("Red", 0, 4), 6);
        // The user gave Finder's "Red" another colour.
        assert_eq!(pick("Red", 4, 0), 4);
        assert_eq!(pick("Red", GRAY, 0), GRAY);
        assert_eq!(pick("Client A", 3, 5), 3);
        assert_eq!(pick("Client A", 0, 5), 5);
        // Finder may have the gray from a file in iCloud Drive.
        assert_eq!(pick("Client A", GRAY, 5), 5);
        assert_eq!(pick("Client A", GRAY, 0), GRAY);
        assert_eq!(pick("Client A", 0, 0), GRAY);
    }

    // The only test that sets the known colours: all tests share them.
    #[test]
    fn known_colors_tell_an_own_tags() {
        let name = "Known Größe";
        assert_eq!(real_color(name, GRAY), GRAY);
        let tags = [Tag::new(name, 3), Tag::new("Known Gray", GRAY)];
        assert!(set_known_colors(&tags));
        assert!(!set_known_colors(&tags));
        assert_eq!(real_color("known gro\u{308}ße", GRAY), 3);
        assert_eq!(real_color(name, 0), 0);
        assert_eq!(real_color("Known Gray", GRAY), GRAY);
        // The last one counts.
        assert!(set_known_colors([&tags[0], &Tag::new(name, 5)]));
        assert_eq!(real_color(name, GRAY), 5);
        assert!(set_known_colors([]));
        assert_eq!(real_color(name, GRAY), GRAY);
    }
}

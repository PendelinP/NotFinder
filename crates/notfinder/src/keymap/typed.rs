//! Shortcuts as people type them into a search field: "cmd shift n",
//! "cmd+shift+n", "⇧⌘N" or, in German, "befehl umschalt n"
//! (docs/specs/35-keybindings.md §1, "Typed keys").

use nf_i18n::tr_in;

use super::keystroke::display;

/// A modifier: its canonical name, its symbol and the words for it.
struct Modifier {
    name: &'static str,
    symbol: &'static str,
    words: &'static str,
}

const MODIFIERS: [Modifier; 5] = [
    Modifier {
        name: "cmd",
        symbol: "⌘",
        words: "cmd command",
    },
    Modifier {
        name: "ctrl",
        symbol: "⌃",
        words: "ctrl control",
    },
    Modifier {
        name: "alt",
        symbol: "⌥",
        words: "alt opt option",
    },
    Modifier {
        name: "shift",
        symbol: "⇧",
        words: "shift",
    },
    Modifier {
        name: "fn",
        symbol: "fn",
        words: "fn",
    },
];

/// Keys that are typed as a word, by their canonical name. "delete" is what
/// Apple calls ⌫ and others call ⌦, so it finds both.
const KEYS: [(&str, &str); 14] = [
    ("enter", "enter return"),
    ("escape", "esc escape"),
    ("backspace", "backspace delete"),
    ("delete", "del delete"),
    ("space", "space spacebar"),
    ("tab", "tab"),
    ("up", "up"),
    ("down", "down"),
    ("left", "left"),
    ("right", "right"),
    ("home", "home"),
    ("end", "end"),
    ("pageup", "pageup pgup"),
    ("pagedown", "pagedown pgdn"),
];

/// Whether `word` is one of `words`, in English or the interface's language.
fn is_one_of(word: &str, words: &'static str) -> bool {
    [words, tr_in("key", words)]
        .iter()
        .any(|words| words.split(' ').any(|w| w == word))
}

/// The keys somebody typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypedKeys {
    /// The symbols of the modifiers.
    modifiers: Vec<&'static str>,
    /// The whole combination as [`display`] shows it; more than one when the
    /// word for the key has two meanings, none while only modifiers are
    /// typed.
    combinations: Vec<String>,
}

impl TypedKeys {
    /// `None` if `text` isn't a shortcut. A letter or digit alone isn't one:
    /// it is the start of a word.
    pub fn parse(text: &str) -> Option<TypedKeys> {
        let text = text.trim().to_lowercase();
        let mut rest = text.as_str();
        let mut modifiers: Vec<&Modifier> = Vec::new();
        while let Some((modifier, tail)) = split_modifier(rest) {
            modifiers.push(modifier);
            rest = tail;
        }
        if modifiers.is_empty() && is_letter_or_digit(rest) {
            return None;
        }
        let keys = if rest.is_empty() {
            Vec::new()
        } else {
            keys_named(rest)?
        };
        if modifiers.is_empty() && keys.is_empty() {
            return None;
        }
        let prefix: String = modifiers.iter().map(|m| format!("{}-", m.name)).collect();
        Some(TypedKeys {
            modifiers: modifiers.iter().map(|m| m.symbol).collect(),
            combinations: keys
                .iter()
                .map(|key| display(&format!("{prefix}{key}")))
                .collect(),
        })
    }

    /// Modifiers and a key, so it can't be meant as a word.
    pub fn is_whole_shortcut(&self) -> bool {
        !self.modifiers.is_empty() && !self.combinations.is_empty()
    }

    /// Whether a shortcut, as [`display`] shows it, is the typed one. While
    /// only modifiers are typed, every shortcut with them is.
    pub fn matches(&self, shown: &str) -> bool {
        if self.combinations.is_empty() {
            self.modifiers.iter().all(|symbol| shown.contains(symbol))
        } else {
            self.combinations.iter().any(|keys| keys == shown)
        }
    }
}

fn is_letter_or_digit(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(char::is_alphanumeric) && chars.next().is_none()
}

/// The modifier `text` starts with, and what comes after it.
fn split_modifier(text: &str) -> Option<(&'static Modifier, &str)> {
    let end = text
        .find(|c: char| !c.is_alphanumeric())
        .unwrap_or(text.len());
    let (word, after_word) = text.split_at(end);
    MODIFIERS.iter().find_map(|modifier| {
        let tail = if !word.is_empty() && is_one_of(word, modifier.words) {
            after_word
        } else if modifier.symbol.is_ascii() {
            return None;
        } else {
            text.strip_prefix(modifier.symbol)?
        };
        Some((modifier, skip_separator(tail)))
    })
}

/// Skips the "+" or "-" of "cmd+n" and "cmd-n". At the end it is the key:
/// "cmd +", "cmd--".
fn skip_separator(text: &str) -> &str {
    let text = text.trim_start();
    match text.strip_prefix(['+', '-']).map(str::trim_start) {
        Some(rest) if !rest.is_empty() => rest,
        _ => text,
    }
}

/// The keys `text` stands for, or `None` if it isn't a key.
fn keys_named(text: &str) -> Option<Vec<String>> {
    let named: Vec<String> = KEYS
        .iter()
        .filter(|(key, words)| is_one_of(text, words) || display(key).to_lowercase() == text)
        .map(|(key, _)| key.to_string())
        .collect();
    if !named.is_empty() {
        return Some(named);
    }
    let function_key = text
        .strip_prefix('f')
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    (function_key || text.chars().count() == 1).then(|| vec![text.to_string()])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether typing `text` finds the shortcut `keystroke`.
    fn finds(text: &str, keystroke: &str) -> bool {
        TypedKeys::parse(text).is_some_and(|typed| typed.matches(&display(keystroke)))
    }

    #[test]
    fn a_shortcut_can_be_typed_in_many_ways() {
        for text in [
            "cmd shift n",
            "shift cmd n",
            "Command Shift N",
            "cmd+shift+n",
            "cmd-shift-n",
            "cmd + shift + n",
            "⌘⇧N",
            "⇧⌘N",
            "⌘ ⇧ n",
            "  cmd shift n ",
        ] {
            assert!(finds(text, "cmd-shift-n"), "{text:?}");
            assert!(TypedKeys::parse(text).unwrap().is_whole_shortcut());
        }
        assert!(finds("opt cmd l", "cmd-alt-l"));
        assert!(finds("option cmd l", "cmd-alt-l"));
        assert!(finds("control 1", "ctrl-1"));
    }

    #[test]
    fn a_whole_shortcut_finds_only_itself() {
        assert!(finds("cmd n", "cmd-n"));
        assert!(!finds("cmd n", "cmd-shift-n"));
        assert!(!finds("cmd shift n", "cmd-n"));
        assert!(!finds("cmd n", "cmd-t"));
    }

    #[test]
    fn modifiers_alone_find_every_shortcut_with_them() {
        assert!(finds("cmd", "cmd-n"));
        assert!(finds("cmd", "cmd-shift-n"));
        assert!(finds("cmd shift", "cmd-shift-n"));
        assert!(finds("⌘⇧", "cmd->"));
        assert!(!finds("cmd shift", "cmd-n"));
        assert!(!finds("cmd", "f2"));
        assert!(!TypedKeys::parse("cmd shift").unwrap().is_whole_shortcut());
    }

    #[test]
    fn plus_and_minus_can_be_the_key() {
        assert!(finds("cmd -", "cmd--"));
        assert!(finds("cmd--", "cmd--"));
        assert!(finds("cmd + -", "cmd--"));
        assert!(finds("⌘-", "cmd--"));
        assert!(finds("cmd +", "cmd-+"));
        assert!(finds("cmd++", "cmd-+"));
        assert!(finds("cmd =", "cmd-="));
    }

    #[test]
    fn shifted_punctuation_is_typed_either_way() {
        // Stored as ⌘ and the shifted character, shown as ⌘⇧.
        assert!(finds("cmd shift .", "cmd->"));
        assert!(finds("cmd >", "cmd->"));
        assert!(!finds("cmd .", "cmd->"));
    }

    #[test]
    fn keys_have_names() {
        assert!(finds("cmd up", "cmd-up"));
        assert!(finds("⌘↑", "cmd-up"));
        assert!(finds("cmd enter", "cmd-enter"));
        assert!(finds("cmd return", "cmd-enter"));
        assert!(finds("ctrl tab", "ctrl-tab"));
        assert!(finds("f2", "f2"));
        assert!(finds("shift f10", "shift-f10"));
        assert!(finds("space", "space"));
        assert!(finds("/", "/"));
        // ⌫ is "delete" on a Mac's keyboard, ⌦ on others.
        assert!(finds("cmd delete", "cmd-backspace"));
        assert!(finds("cmd delete", "cmd-delete"));
        assert!(finds("cmd backspace", "cmd-backspace"));
        assert!(!finds("cmd backspace", "cmd-delete"));
        assert!(finds("fn delete", "fn-backspace"));
    }

    #[test]
    fn words_are_not_shortcuts() {
        for text in [
            "",
            " ",
            "n",
            "1",
            "terminal",
            "command palette",
            "shift the view",
            "f",
            "folder",
            "alternate",
            "option key",
        ] {
            assert_eq!(TypedKeys::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn german_words_and_english_ones() {
        nf_i18n::with_language(nf_i18n::Language::GERMAN, || {
            assert!(finds("befehl umschalt n", "cmd-shift-n"));
            assert!(finds("strg tab", "ctrl-tab"));
            assert!(finds("wahltaste befehl l", "cmd-alt-l"));
            assert!(finds("leertaste", "space"));
            assert!(finds("befehl eingabe", "cmd-enter"));
            assert!(finds("cmd shift n", "cmd-shift-n"));
            assert!(finds("space", "space"));
            // "Bild ↑" is how German shows Page Up.
            assert!(finds("cmd bild ↑", "cmd-pageup"));
        });
    }

    #[test]
    fn the_words_can_be_translated() {
        let words = MODIFIERS.iter().map(|m| m.words);
        crate::language::tests::assert_listed(words.chain(KEYS.iter().map(|(_, words)| *words)));
    }
}

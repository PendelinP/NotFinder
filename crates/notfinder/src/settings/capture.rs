//! Keyboard capture in Settings: typing a hex colour and recording a
//! shortcut. While a capture is active, every key press in the Settings
//! view's window goes to it (through a keystroke interceptor, before any
//! key binding), so keys never reach the file browser (spec 33 §3, 35 §5).
//! The rules here are pure and tested.

use gpui::Keystroke;
use nf_theme::Rgba;

use crate::keymap::keystroke;

/// Which colour a hex field edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HexTarget {
    Background,
    /// The sidebar and what shares its colour (spec 33 §3).
    Sidebar,
    Text,
    Hover,
    /// The plain and the alternate rows of the List view (spec 40 F39).
    Row,
    AlternateRow,
    MenuBackground,
    MenuText,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Capture {
    /// A hex field is being edited.
    Hex {
        target: HexTarget,
        typed: String,
        /// The last Enter was rejected (flashes the error colour).
        error: bool,
    },
    /// A shortcut is being recorded for this action id.
    Record { id: &'static str },
}

/// What a key press does in a hex field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HexKey {
    Digit(char),
    Backspace,
    Apply,
    Cancel,
    Ignore,
}

/// At most six digits are kept.
pub const HEX_MAX: usize = 6;

pub fn hex_key(ks: &Keystroke) -> HexKey {
    let m = ks.modifiers;
    if m.platform || m.control || m.alt || m.function {
        return HexKey::Ignore;
    }
    match ks.key.as_str() {
        "enter" => HexKey::Apply,
        "escape" => HexKey::Cancel,
        "backspace" => HexKey::Backspace,
        key => {
            let mut chars = key.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if c.is_ascii_hexdigit() => HexKey::Digit(c.to_ascii_lowercase()),
                _ => HexKey::Ignore,
            }
        }
    }
}

/// The colour for typed hex digits: six digits, or three expanded CSS
/// style (`fa3` → `#ffaa33`); other lengths are rejected.
pub fn parse_hex_input(typed: &str) -> Option<Rgba> {
    match typed.len() {
        3 | 6 => Rgba::parse(typed).ok().map(Rgba::opaque),
        _ => None,
    }
}

/// What a key press does while recording a shortcut (spec 35 §5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordOutcome {
    /// Esc alone: keep the binding.
    Cancel,
    /// ⌫ alone: unbind.
    Clear,
    /// A lone modifier: keep waiting.
    Ignore,
    /// Anything else: the new binding (canonical form).
    Record(String),
}

const MODIFIER_KEYS: &[&str] = &[
    "shift", "control", "ctrl", "alt", "option", "platform", "cmd", "command", "function", "fn",
    "capslock",
];

/// A GPUI keystroke in canonical form (`cmd-shift-n`, `cmd->`).
pub fn canonical(ks: &Keystroke) -> Option<String> {
    let m = ks.modifiers;
    let mut text = String::new();
    for (on, name) in [
        (m.platform, "cmd-"),
        (m.control, "ctrl-"),
        (m.alt, "alt-"),
        (m.shift, "shift-"),
        (m.function, "fn-"),
    ] {
        if on {
            text.push_str(name);
        }
    }
    text.push_str(&ks.key);
    keystroke::normalize(&text)
}

pub fn record_outcome(ks: &Keystroke) -> RecordOutcome {
    let m = ks.modifiers;
    let bare = !(m.platform || m.control || m.alt || m.shift || m.function);
    match ks.key.as_str() {
        "escape" if bare => RecordOutcome::Cancel,
        "backspace" if bare => RecordOutcome::Clear,
        key if MODIFIER_KEYS.contains(&key) || key.is_empty() => RecordOutcome::Ignore,
        _ => match canonical(ks) {
            Some(k) => RecordOutcome::Record(k),
            None => RecordOutcome::Ignore,
        },
    }
}

/// F05: a bare Esc closes the Settings *window* unless a field is being
/// edited or a shortcut recorded. In a Settings tab, Esc belongs to the
/// file browser.
pub fn esc_closes_window(ks: &Keystroke, editing: bool, recording: bool, in_window: bool) -> bool {
    let m = ks.modifiers;
    let bare = !(m.platform || m.control || m.alt || m.shift || m.function);
    ks.key == "escape" && bare && !editing && !recording && in_window
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ks(s: &str) -> Keystroke {
        Keystroke::parse(s).unwrap()
    }

    #[test]
    fn hex_keys() {
        assert_eq!(hex_key(&ks("a")), HexKey::Digit('a'));
        assert_eq!(hex_key(&ks("shift-f")), HexKey::Digit('f'));
        assert_eq!(hex_key(&ks("7")), HexKey::Digit('7'));
        assert_eq!(hex_key(&ks("g")), HexKey::Ignore);
        assert_eq!(hex_key(&ks("cmd-a")), HexKey::Ignore);
        assert_eq!(hex_key(&ks("enter")), HexKey::Apply);
        assert_eq!(hex_key(&ks("escape")), HexKey::Cancel);
        assert_eq!(hex_key(&ks("backspace")), HexKey::Backspace);
        assert_eq!(hex_key(&ks("space")), HexKey::Ignore);
    }

    #[test]
    fn hex_input_lengths() {
        assert_eq!(parse_hex_input("fa3"), Some(Rgba::hex(0xffaa33)));
        assert_eq!(parse_hex_input("1e1e22"), Some(Rgba::hex(0x1e1e22)));
        assert_eq!(parse_hex_input(""), None);
        assert_eq!(parse_hex_input("12"), None);
        assert_eq!(parse_hex_input("1234"), None);
        assert_eq!(parse_hex_input("12345"), None);
    }

    #[test]
    fn recording() {
        assert_eq!(record_outcome(&ks("escape")), RecordOutcome::Cancel);
        assert_eq!(record_outcome(&ks("backspace")), RecordOutcome::Clear);
        assert_eq!(
            record_outcome(&ks("shift-backspace")),
            RecordOutcome::Record("shift-backspace".into())
        );
        assert_eq!(
            record_outcome(&ks("alt-cmd-backspace")),
            RecordOutcome::Record("cmd-alt-backspace".into())
        );
        assert_eq!(
            record_outcome(&ks("shift-escape")),
            RecordOutcome::Record("shift-escape".into())
        );
        assert_eq!(
            record_outcome(&ks("f5")),
            RecordOutcome::Record("f5".into())
        );
        assert_eq!(record_outcome(&ks("x")), RecordOutcome::Record("x".into()));
        assert_eq!(
            record_outcome(&ks("cmd->")),
            RecordOutcome::Record("cmd->".into())
        );
        assert_eq!(
            record_outcome(&ks("cmd-shift-n")),
            RecordOutcome::Record("cmd-shift-n".into())
        );
        let lone_shift = Keystroke {
            key: "shift".into(),
            ..Default::default()
        };
        assert_eq!(record_outcome(&lone_shift), RecordOutcome::Ignore);
    }

    #[test]
    fn esc_rule() {
        let esc = ks("escape");
        assert!(esc_closes_window(&esc, false, false, true));
        assert!(!esc_closes_window(&esc, true, false, true));
        assert!(!esc_closes_window(&esc, false, true, true));
        assert!(!esc_closes_window(&esc, false, false, false));
        assert!(!esc_closes_window(&ks("shift-escape"), false, false, true));
        assert!(!esc_closes_window(&ks("cmd-w"), false, false, true));
    }
}

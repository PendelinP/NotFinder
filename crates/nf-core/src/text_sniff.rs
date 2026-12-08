//! "Does this file look like text?" (spec 40 F07): the first 4 KiB are
//! valid UTF-8 (a character cut off at the boundary still counts) and
//! contain no NUL byte. An empty file is text; an unreadable one isn't.

use std::io::Read;
use std::path::Path;

const SNIFF_BYTES: usize = 4096;

pub fn looks_like_text(path: &Path) -> bool {
    let Ok(file) = std::fs::File::open(path) else {
        return false;
    };
    let mut buf = Vec::with_capacity(SNIFF_BYTES);
    if file.take(SNIFF_BYTES as u64).read_to_end(&mut buf).is_err() {
        return false;
    }
    bytes_look_like_text(&buf, buf.len() == SNIFF_BYTES)
}

/// The pure check. `truncated` says the bytes were cut at the sniff limit,
/// so an incomplete character at the end is fine.
pub fn bytes_look_like_text(bytes: &[u8], truncated: bool) -> bool {
    if bytes.contains(&0) {
        return false;
    }
    match std::str::from_utf8(bytes) {
        Ok(_) => true,
        // `error_len() == None`: the input ended in the middle of a character.
        Err(e) => truncated && e.error_len().is_none(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_checks() {
        assert!(bytes_look_like_text(b"fn main() {}\n", false));
        assert!(bytes_look_like_text(b"", false));
        assert!(!bytes_look_like_text(b"a\0b", false));
        assert!(!bytes_look_like_text(&[0xff, 0xfe, 0x41], false));
        // "é" is 0xC3 0xA9; cut after the first byte at the limit.
        let mut cut = vec![b'a'; SNIFF_BYTES - 1];
        cut.push(0xC3);
        assert!(bytes_look_like_text(&cut, true));
        assert!(!bytes_look_like_text(&cut, false));
    }

    #[test]
    fn files() {
        let dir = tempfile::tempdir().unwrap();
        let rs = dir.path().join("main.rs");
        std::fs::write(&rs, "fn main() {}\n").unwrap();
        assert!(looks_like_text(&rs));
        let empty = dir.path().join("empty");
        std::fs::write(&empty, "").unwrap();
        assert!(looks_like_text(&empty));
        assert!(!looks_like_text(&dir.path().join("missing")));
        let bin = dir.path().join("bin");
        std::fs::write(&bin, [0u8, 1, 2]).unwrap();
        assert!(!looks_like_text(&bin));
    }
}

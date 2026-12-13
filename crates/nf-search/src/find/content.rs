//! "Contained text": reading a file to see whether it contains a text
//! (spec 40 F32), case-insensitive, in chunks.

use std::fs::File;
use std::io::Read;
use std::path::Path;

/// Files larger than this are not read.
pub const MAX_TEXT_FILE: u64 = 100 * 1024 * 1024;
/// A NUL byte in this many first bytes marks a binary file (not read).
const BINARY_PROBE: usize = 8 * 1024;
const CHUNK: usize = 1024 * 1024;

/// A lowercased text to look for.
pub struct Needle {
    lower: String,
}

impl Needle {
    pub fn new(text: &str) -> Needle {
        Needle {
            lower: text.to_lowercase(),
        }
    }

    /// Whether the file at `path` (`size` bytes) contains the text. Binary
    /// files, files over [`MAX_TEXT_FILE`] and unreadable files don't.
    pub fn in_file(&self, path: &Path, size: u64) -> bool {
        if size > MAX_TEXT_FILE {
            return false;
        }
        File::open(path).is_ok_and(|file| self.in_reader(file))
    }

    /// Chunks overlap by the needle's length, so a match across a chunk
    /// boundary is found.
    fn in_reader(&self, mut reader: impl Read) -> bool {
        if self.lower.is_empty() {
            return false;
        }
        let overlap = self.lower.len();
        let mut buf = vec![0u8; CHUNK + overlap];
        let mut kept = 0;
        let mut first = true;
        loop {
            let read = match reader.read(&mut buf[kept..]) {
                Ok(0) | Err(_) => return false,
                Ok(n) => n,
            };
            let filled = kept + read;
            if first {
                first = false;
                if buf[..filled.min(BINARY_PROBE)].contains(&0) {
                    return false;
                }
            }
            if String::from_utf8_lossy(&buf[..filled])
                .to_lowercase()
                .contains(&self.lower)
            {
                return true;
            }
            kept = overlap.min(filled);
            buf.copy_within(filled - kept..filled, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(needle: &str, content: &[u8]) -> bool {
        Needle::new(needle).in_reader(content)
    }

    #[test]
    fn finds_text_ignoring_case() {
        assert!(found("invoice", b"Your INVOICE for May"));
        assert!(found("Größe", "die GRÖSSE und die größe".as_bytes()));
        assert!(!found("invoice", b"receipt"));
        assert!(!found("", b"anything"));
    }

    #[test]
    fn binary_files_are_skipped() {
        assert!(!found("abc", b"\0\x01abc"));
    }

    /// A reader that hands out a few bytes at a time, as files may.
    struct Trickle<'a>(&'a [u8]);

    impl Read for Trickle<'_> {
        fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
            let n = self.0.len().min(out.len()).min(3);
            out[..n].copy_from_slice(&self.0[..n]);
            self.0 = &self.0[n..];
            Ok(n)
        }
    }

    #[test]
    fn matches_across_reads_are_found() {
        assert!(Needle::new("needle").in_reader(Trickle(b"hay hay needle hay")));
    }

    #[test]
    fn matches_across_chunks_are_found() {
        let mut big = vec![b'x'; CHUNK - 3];
        big.extend_from_slice(b"needle");
        assert!(found("needle", &big));
    }
}

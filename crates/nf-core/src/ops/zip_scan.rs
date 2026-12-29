//! Whether a zip is encrypted, read from its central directory without
//! touching the contents, so the password is asked for before anything is
//! extracted. Blocking.

use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use nf_i18n::tr;

const END: &[u8] = b"PK\x05\x06";
const END64: &[u8] = b"PK\x06\x06";
const END64_LOCATOR: &[u8] = b"PK\x06\x07";
const ENTRY: &[u8] = b"PK\x01\x02";
const END_LEN: usize = 22;
const END64_LEN: usize = 56;
const LOCATOR_LEN: usize = 20;
const ENTRY_LEN: usize = 46;
/// The compression method that stands for WinZip's AES.
const METHOD_AES: u16 = 99;

/// How a zip is encrypted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Encryption {
    /// At least one item needs the password.
    pub encrypted: bool,
    /// Symlinks in the old encryption (ZipCrypto), as `zip -ey` writes
    /// them. The system's `tar` takes their encrypted bytes for the target.
    pub old_links: bool,
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn u64_at(b: &[u8], at: usize) -> u64 {
    u64::from(u32_at(b, at)) | u64::from(u32_at(b, at + 4)) << 32
}

fn broken() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, tr("not a complete zip archive"))
}

/// Read how `archive` is encrypted.
pub(super) fn scan(archive: &Path) -> io::Result<Encryption> {
    let mut file = File::open(archive)?;
    let (start, count) = central_directory(&mut file)?;
    file.seek(SeekFrom::Start(start))?;
    let mut reader = BufReader::new(file);
    let mut found = Encryption::default();
    let mut entry = [0u8; ENTRY_LEN];
    for _ in 0..count {
        reader.read_exact(&mut entry)?;
        if !entry.starts_with(ENTRY) {
            return Err(broken());
        }
        if u16_at(&entry, 8) & 1 != 0 {
            found.encrypted = true;
            // The upper half of the external attributes is the Unix mode.
            let mode = u32_at(&entry, 38) >> 16;
            let link = mode & u32::from(libc::S_IFMT) == u32::from(libc::S_IFLNK);
            found.old_links |= link && u16_at(&entry, 10) != METHOD_AES;
        }
        let rest = [28, 30, 32].map(|at| i64::from(u16_at(&entry, at)));
        reader.seek_relative(rest.iter().sum())?;
    }
    Ok(found)
}

/// Where the central directory starts and how many entries it has. The
/// start is counted back from its end, which also fits an archive with
/// something in front of it (self-extracting).
fn central_directory(file: &mut File) -> io::Result<(u64, u64)> {
    let len = file.seek(SeekFrom::End(0))?;
    let tail_len = len.min((END_LEN + LOCATOR_LEN + usize::from(u16::MAX)) as u64);
    let tail_start = len - tail_len;
    file.seek(SeekFrom::Start(tail_start))?;
    let mut tail = Vec::new();
    file.read_to_end(&mut tail)?;
    // The last one whose comment ends where the file does.
    let end = (0..=tail.len().checked_sub(END_LEN).ok_or_else(broken)?)
        .rev()
        .find(|&at| {
            tail[at..].starts_with(END)
                && at + END_LEN + usize::from(u16_at(&tail, at + 20)) == tail.len()
        })
        .ok_or_else(broken)?;
    let (count, size) = (u16_at(&tail, end + 10), u32_at(&tail, end + 12));
    let offset = u32_at(&tail, end + 16);
    if count != u16::MAX && size != u32::MAX && offset != u32::MAX {
        let start = (tail_start + end as u64).checked_sub(u64::from(size));
        return Ok((start.ok_or_else(broken)?, u64::from(count)));
    }
    // Zip64: the real numbers are in a record of their own, right before
    // the locator that points to it.
    let locator = end.checked_sub(LOCATOR_LEN).ok_or_else(broken)?;
    if !tail[locator..].starts_with(END64_LOCATOR) {
        return Err(broken());
    }
    let at = (tail_start + locator as u64)
        .checked_sub(END64_LEN as u64)
        .ok_or_else(broken)?;
    file.seek(SeekFrom::Start(at))?;
    let mut record = [0u8; END64_LEN];
    file.read_exact(&mut record)?;
    if !record.starts_with(END64) {
        return Err(broken());
    }
    let start = at.checked_sub(u64_at(&record, 40)).ok_or_else(broken)?;
    Ok((start, u64_at(&record, 32)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINK: u32 = 0o120777;
    const FILE: u32 = 0o100644;

    /// A central directory entry: flags, method, Unix mode.
    fn entry(flags: u16, method: u16, mode: u32) -> Vec<u8> {
        let mut e = vec![0u8; ENTRY_LEN];
        e[..4].copy_from_slice(ENTRY);
        e[8..10].copy_from_slice(&flags.to_le_bytes());
        e[10..12].copy_from_slice(&method.to_le_bytes());
        e[28..30].copy_from_slice(&3u16.to_le_bytes());
        e[30..32].copy_from_slice(&2u16.to_le_bytes());
        e[38..42].copy_from_slice(&(mode << 16).to_le_bytes());
        e.extend(b"abc\0\0");
        e
    }

    fn zip(front: &[u8], entries: &[Vec<u8>], zip64: bool, comment: &[u8]) -> Vec<u8> {
        let dir = entries.concat();
        let mut out = [front, &dir[..]].concat();
        let mut end = vec![0u8; END_LEN];
        end[..4].copy_from_slice(END);
        end[20..22].copy_from_slice(&(comment.len() as u16).to_le_bytes());
        if zip64 {
            let mut record = vec![0u8; END64_LEN];
            record[..4].copy_from_slice(END64);
            record[32..40].copy_from_slice(&(entries.len() as u64).to_le_bytes());
            record[40..48].copy_from_slice(&(dir.len() as u64).to_le_bytes());
            out.extend(record);
            let mut locator = vec![0u8; LOCATOR_LEN];
            locator[..4].copy_from_slice(END64_LOCATOR);
            out.extend(locator);
            end[10..12].copy_from_slice(&u16::MAX.to_le_bytes());
            end[12..20].fill(0xff);
        } else {
            end[10..12].copy_from_slice(&(entries.len() as u16).to_le_bytes());
            end[12..16].copy_from_slice(&(dir.len() as u32).to_le_bytes());
        }
        out.extend(end);
        out.extend(comment);
        out
    }

    fn scan_bytes(bytes: &[u8]) -> io::Result<Encryption> {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), bytes).unwrap();
        scan(file.path())
    }

    #[test]
    fn finds_encrypted_items_and_old_links() {
        let plain = entry(0, 8, FILE);
        let cases = [
            (vec![], (false, false)),
            (vec![plain.clone(), entry(0, 0, LINK)], (false, false)),
            (vec![plain.clone(), entry(1, 8, FILE)], (true, false)),
            (vec![entry(9, METHOD_AES, LINK)], (true, false)),
            (vec![entry(9, 0, LINK), plain], (true, true)),
        ];
        for (entries, (encrypted, old_links)) in cases {
            let expected = Encryption {
                encrypted,
                old_links,
            };
            for zip64 in [false, true] {
                for comment in [&b""[..], b"PK\x05\x06 a comment"] {
                    let bytes = zip(b"in front", &entries, zip64, comment);
                    assert_eq!(scan_bytes(&bytes).unwrap(), expected);
                }
            }
        }
    }

    #[test]
    fn broken_archives_are_errors() {
        let good = zip(b"", &[entry(1, 8, FILE)], false, b"");
        assert!(scan_bytes(b"").is_err());
        assert!(scan_bytes(b"not a zip, but longer than the end record").is_err());
        assert!(scan_bytes(&good[..good.len() - 1]).is_err());
        assert!(scan_bytes(&good[10..]).is_err());
    }
}

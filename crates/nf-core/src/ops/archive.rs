//! Compress and Extract Here (spec 20) with the system `ditto`, `zip` and
//! `tar`. The archive or folder is built under a hidden staging name and
//! published exclusively, so nothing is ever overwritten. Blocking; run
//! in the background.

use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use nf_i18n::{tf, tr};

use super::remove::remove_tree;
use super::zip_scan::{self, Encryption};
use super::{naming, quarantine, sys};

/// What `tar` writes each time it wants the password.
const TAR_PROMPT: &str = "Enter passphrase:";

/// Archive formats Extract Here understands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArchiveKind {
    Zip,
    Tar,
}

/// Recognise an archive by suffix (longest first); returns its kind and
/// the name without the suffix (`proj.tar.gz` → `proj`).
pub fn archive_kind(name: &str) -> Option<(ArchiveKind, &str)> {
    const SUFFIXES: [(&str, ArchiveKind); 8] = [
        (".tar.gz", ArchiveKind::Tar),
        (".tar.bz2", ArchiveKind::Tar),
        (".tar.xz", ArchiveKind::Tar),
        (".tgz", ArchiveKind::Tar),
        (".tbz", ArchiveKind::Tar),
        (".txz", ArchiveKind::Tar),
        (".tar", ArchiveKind::Tar),
        (".zip", ArchiveKind::Zip),
    ];
    let lower = name.to_lowercase();
    SUFFIXES.iter().find_map(|(suffix, kind)| {
        (lower.ends_with(suffix) && lower.len() > suffix.len())
            .then(|| (*kind, &name[..name.len() - suffix.len()]))
    })
}

/// The arguments for archiving several items with `zip`, relative to
/// `base`: recursive, quiet, symlinks stored as links, and the names after
/// an end-of-options marker so `-m` or `--` are archived literally.
pub fn zip_args(archive: &Path, base: &Path, items: &[PathBuf]) -> Vec<std::ffi::OsString> {
    let mut args: Vec<std::ffi::OsString> = vec!["-r".into(), "-q".into(), "-y".into()];
    args.push(archive.as_os_str().to_owned());
    args.push("--".into());
    for item in items {
        let rel = item.strip_prefix(base).unwrap_or(item);
        args.push(rel.as_os_str().to_owned());
    }
    args
}

/// Why an archive wasn't extracted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExtractError {
    /// It is encrypted: ask for the password and try again with it.
    NeedsPassword,
    /// The password doesn't open it: ask again.
    WrongPassword,
    /// The reason, for the error toast.
    Failed(String),
}

impl From<String> for ExtractError {
    fn from(reason: String) -> Self {
        ExtractError::Failed(reason)
    }
}

fn not_started(command: &Command, e: std::io::Error) -> String {
    tf!("couldn't start {:?}: {e}", command.get_program())
}

fn run(command: &mut Command) -> Result<(), String> {
    let output = nf_process::output(command).map_err(|e| not_started(command, e))?;
    if output.status.success() {
        return Ok(());
    }
    Err(last_line(&String::from_utf8_lossy(&output.stderr)))
}

/// The last line a tool wrote, as the reason why it failed.
fn last_line(stderr: &str) -> String {
    stderr
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or(tr("it failed"))
        .trim()
        .to_string()
}

/// Extract an encrypted zip into `into` with `tar`, which knows both kinds
/// of encryption (`ditto` takes passwords only from a terminal). The
/// password goes through its standard input, never its arguments, which
/// every user of the Mac can read.
fn run_with_password(archive: &Path, into: &Path, password: &str) -> Result<(), ExtractError> {
    let mut command = Command::new("/usr/bin/tar");
    command
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(into)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    // Without a terminal of its own (NotFinder started from one), `tar`
    // would ask there instead of reading its standard input.
    // SAFETY: setsid is async-signal-safe and touches no memory.
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let mut child = nf_process::spawn(&mut command).map_err(|e| not_started(&command, e))?;
    // Kept open until the end: `tar` then waits when it asks again.
    let mut stdin = child.stdin.take().expect("stdin is piped");
    let mut stderr = child.stderr.take().expect("stderr is piped");
    // A `tar` that has already given up says why on stderr.
    let _ = stdin.write_all(format!("{password}\n").as_bytes());
    let mut said = Vec::new();
    let mut buf = [0u8; 4096];
    let mut asked_again = false;
    while let Ok(n @ 1..) = stderr.read(&mut buf) {
        said.extend_from_slice(&buf[..n]);
        // It asks again after a wrong password, ten thousand times.
        if String::from_utf8_lossy(&said).matches(TAR_PROMPT).count() > 1 {
            asked_again = true;
            let _ = child.kill();
            break;
        }
    }
    let status = child.wait().map_err(|e| sys::reason(&e))?;
    if asked_again {
        return Err(ExtractError::WrongPassword);
    }
    if status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&said).replace(TAR_PROMPT, "");
    // The old encryption has a check of one byte, so one wrong password in
    // 256 gets past it and what comes out is garbage.
    if said.contains("ZIP bad CRC") || said.contains("ZIP decompression failed") {
        return Err(ExtractError::WrongPassword);
    }
    Err(ExtractError::Failed(last_line(&said)))
}

fn publish(
    staging: &Path,
    dir: &Path,
    names: impl Iterator<Item = String>,
) -> Result<PathBuf, String> {
    for candidate in names {
        let to = dir.join(&candidate);
        match sys::rename_excl_any(staging, &to) {
            Ok(()) => return Ok(to),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                let _ = remove_tree(staging);
                return Err(sys::reason(&e));
            }
        }
    }
    let _ = remove_tree(staging);
    Err(tr("no free name").into())
}

/// Compress `items` (spec 20): one item → "<stem>.zip" beside it with
/// `ditto` (Finder-compatible); several → "Archive.zip" in the folder of
/// the first one with `zip`. Returns the archive's path.
pub fn compress(items: &[PathBuf]) -> Result<PathBuf, String> {
    let first = items.first().ok_or(tr("nothing to compress"))?;
    let dir = first.parent().ok_or(tr("no parent folder"))?;
    let (base_name, staging) = if let [item] = items {
        let name = crate::entry::display_name(item);
        let (stem, _) = naming::split_name(&name, item.is_dir());
        let staging = dir.join(naming::staging_name(&format!("{stem}.zip")));
        run(Command::new("/usr/bin/ditto")
            .args(["-c", "-k", "--sequesterRsrc", "--keepParent"])
            .arg(item)
            .arg(&staging))?;
        (format!("{stem}.zip"), staging)
    } else {
        let staging = dir.join(naming::staging_name(tr("Archive.zip")));
        run(Command::new("/usr/bin/zip")
            .current_dir(dir)
            .args(zip_args(&staging, dir, items)))?;
        (tr("Archive.zip").to_string(), staging)
    };
    publish(&staging, dir, naming::candidates(&base_name, false))
}

/// Extract `archive` into a new folder named after it, beside it.
/// Returns the new folder's path. An encrypted zip needs its `password`.
pub fn extract(archive: &Path, password: Option<&str>) -> Result<PathBuf, ExtractError> {
    let failed = |reason: &str| ExtractError::Failed(reason.to_string());
    let name = crate::entry::display_name(archive);
    let (kind, stem) = archive_kind(&name).ok_or_else(|| failed(tr("not a supported archive")))?;
    let dir = archive
        .parent()
        .ok_or_else(|| failed(tr("no parent folder")))?;
    let encryption = match kind {
        // What can't be read here is for `ditto` to report.
        ArchiveKind::Zip => zip_scan::scan(archive).unwrap_or_default(),
        ArchiveKind::Tar => Encryption::default(),
    };
    if encryption.old_links {
        return Err(failed(tr(
            "it has encrypted symlinks. Open it with Archive Utility instead",
        )));
    }
    let password = match (encryption.encrypted, password) {
        (true, None) => return Err(ExtractError::NeedsPassword),
        (true, password) => password,
        (false, _) => None,
    };
    let staging = dir.join(naming::staging_name(stem));
    std::fs::create_dir(&staging).map_err(|e| sys::reason(&e))?;
    let result = extract_into(archive, kind, &staging, password);
    if let Err(e) = result {
        let _ = remove_tree(&staging);
        return Err(e);
    }
    Ok(publish(&staging, dir, naming::whole_candidates(stem))?)
}

fn extract_into(
    archive: &Path,
    kind: ArchiveKind,
    staging: &Path,
    password: Option<&str>,
) -> Result<(), ExtractError> {
    match (kind, password) {
        (ArchiveKind::Zip, None) => run(Command::new("/usr/bin/ditto")
            .args(["-x", "-k"])
            .arg(archive)
            .arg(staging))?,
        (ArchiveKind::Zip, Some(password)) => run_with_password(archive, staging, password)?,
        (ArchiveKind::Tar, _) => run(Command::new("/usr/bin/tar")
            .arg("-xf")
            .arg(archive)
            .arg("-C")
            .arg(staging))?,
    }
    // For `ditto` too: it does this itself, but changes the value.
    quarantine::pass_on(archive, staging).map_err(|e| {
        ExtractError::Failed(tf!(
            "its download protection couldn't be passed on: {}",
            sys::reason(&e)
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn recognises_archives() {
        assert_eq!(
            archive_kind("proj.tar.gz"),
            Some((ArchiveKind::Tar, "proj"))
        );
        assert_eq!(archive_kind("a.TGZ"), Some((ArchiveKind::Tar, "a")));
        assert_eq!(archive_kind("x.zip"), Some((ArchiveKind::Zip, "x")));
        assert_eq!(archive_kind(".zip"), None);
        assert_eq!(archive_kind("notes.txt"), None);
    }

    #[test]
    fn zip_names_come_after_the_marker() {
        let args = zip_args(
            Path::new("/d/.stage"),
            Path::new("/d"),
            &[PathBuf::from("/d/-m"), PathBuf::from("/d/b")],
        );
        let args: Vec<_> = args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args, ["-r", "-q", "-y", "/d/.stage", "--", "-m", "b"]);
    }

    #[test]
    fn compress_and_extract_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("proj");
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("a.txt"), "alpha").unwrap();
        fs::write(dir.path().join("-m"), "not an option").unwrap();
        let zip = compress(std::slice::from_ref(&folder)).unwrap();
        assert_eq!(zip.file_name().unwrap(), "proj.zip");
        let again = compress(std::slice::from_ref(&folder)).unwrap();
        assert_eq!(again.file_name().unwrap(), "proj 2.zip");
        let out = extract(&zip, None).unwrap();
        assert_eq!(out.file_name().unwrap(), "proj 2");
        assert_eq!(fs::read_to_string(out.join("proj/a.txt")).unwrap(), "alpha");
        let many = compress(&[folder.clone(), dir.path().join("-m")]).unwrap();
        assert_eq!(many.file_name().unwrap(), "Archive.zip");
        assert!(dir.path().join("-m").exists());
    }

    fn tool(program: &str, dir: &Path, args: &[&str]) {
        let status = nf_process::status(Command::new(program).current_dir(dir).args(args));
        assert!(status.unwrap().success(), "{program} {args:?}");
    }

    /// A folder with "proj" in it: a file and a folder with a file.
    fn sample() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("proj/sub")).unwrap();
        fs::write(dir.path().join("proj/a.txt"), "alpha ".repeat(50)).unwrap();
        fs::write(dir.path().join("proj/sub/größe.txt"), "beta").unwrap();
        dir
    }

    fn left_over(dir: &Path) -> Vec<String> {
        let entries = fs::read_dir(dir).unwrap().flatten();
        entries
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with('.'))
            .collect()
    }

    #[test]
    fn what_comes_out_of_a_download_is_quarantined() {
        use crate::xattr::{get, set, Links};
        let name = c"com.apple.quarantine";
        let mark = b"0081;65000000;Safari;";
        let dir = sample();
        tool("/usr/bin/tar", dir.path(), &["-czf", "t.tar.gz", "proj"]);
        tool("/usr/bin/zip", dir.path(), &["-qr", "z.zip", "proj"]);
        let args = ["-qr", "-P", "secret", "p.zip", "proj"];
        tool("/usr/bin/zip", dir.path(), &args);
        for archive in ["t.tar.gz", "z.zip", "p.zip"] {
            let archive = dir.path().join(archive);
            let password = archive.ends_with("p.zip").then_some("secret");
            let plain = extract(&archive, password).unwrap();
            let file = plain.join("proj/sub/größe.txt");
            assert_eq!(get(&file, name, Links::Keep).unwrap(), None);
            set(&archive, name, mark).unwrap();
            let marked = extract(&archive, password).unwrap();
            for inner in ["proj", "proj/a.txt", "proj/sub/größe.txt"] {
                let value = get(&marked.join(inner), name, Links::Keep).unwrap();
                let value = value.map(|v| String::from_utf8_lossy(&v).into_owned());
                let expected = std::str::from_utf8(mark).unwrap();
                assert_eq!(value.as_deref(), Some(expected), "{archive:?}: {inner}");
            }
        }
    }

    #[test]
    fn encrypted_zips_need_the_right_password() {
        let dir = sample();
        // The old encryption, and WinZip's AES.
        let args = ["-qr", "-P", "secret ü", "old.zip", "proj"];
        tool("/usr/bin/zip", dir.path(), &args);
        let aes = "zip:encryption=aes256";
        let args = ["--format", "zip", "--options", aes, "--passphrase"];
        let args = [&args[..], &["secret ü", "-cf", "aes.zip", "proj"]].concat();
        tool("/usr/bin/tar", dir.path(), &args);
        for archive in ["old.zip", "aes.zip"] {
            let archive = dir.path().join(archive);
            let needs = extract(&archive, None);
            assert_eq!(needs, Err(ExtractError::NeedsPassword));
            for wrong in ["Secret ü", ""] {
                let result = extract(&archive, Some(wrong));
                assert_eq!(result, Err(ExtractError::WrongPassword), "{archive:?}");
            }
            assert_eq!(left_over(dir.path()), Vec::<String>::new());
            let out = extract(&archive, Some("secret ü")).unwrap();
            let text = fs::read_to_string(out.join("proj/a.txt")).unwrap();
            assert_eq!(text, "alpha ".repeat(50));
            let text = fs::read_to_string(out.join("proj/sub/größe.txt")).unwrap();
            assert_eq!(text, "beta");
        }
    }

    #[test]
    fn a_wrong_password_past_the_check_is_wrong_too() {
        let dir = sample();
        let args = ["-q", "-P", "secret", "old.zip", "proj/a.txt"];
        tool("/usr/bin/zip", dir.path(), &args);
        let archive = dir.path().join("old.zip");
        // About one in 256 gets past the check.
        for i in 0..400 {
            let result = extract(&archive, Some(&format!("x{i}")));
            assert_eq!(result, Err(ExtractError::WrongPassword), "x{i}");
        }
    }

    #[test]
    fn encrypted_links_are_refused_not_broken() {
        let dir = sample();
        std::os::unix::fs::symlink("a.txt", dir.path().join("proj/link")).unwrap();
        let args = ["-qry", "-P", "secret", "old.zip", "proj"];
        tool("/usr/bin/zip", dir.path(), &args);
        let result = extract(&dir.path().join("old.zip"), Some("secret"));
        assert!(matches!(result, Err(ExtractError::Failed(e)) if e.contains("symlinks")));
    }
}

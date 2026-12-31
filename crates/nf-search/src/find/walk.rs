//! Walking the searched folder (spec 40 F32): subfolders in parallel, down
//! to the chosen depth, not into excluded folders, packages, hidden
//! folders (unless asked) or other volumes, without following symlinks.
//! Hits are collected in a [`FindJob`] that the tab reads while the walk
//! runs.

use std::fs::Metadata;
use std::os::macos::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::SystemTime;

use nf_core::cloud::SF_DATALESS;
use nf_core::package::is_package_dir;
use rayon::prelude::*;

use super::content::Needle;
use super::spec::{Candidate, FindSpec};
use crate::operators::MediaReader;
use crate::query::{Facts, MediaMatcher};

/// `UF_HIDDEN` (`chflags hidden`).
const UF_HIDDEN: u32 = 0x8000;

/// A running or finished search.
#[derive(Default)]
pub struct FindJob {
    hits: Mutex<Vec<PathBuf>>,
    scanned: AtomicUsize,
    cloud_skipped: AtomicUsize,
    stop: AtomicBool,
    done: AtomicBool,
}

impl FindJob {
    /// The hits so far, in the order they were found.
    pub fn hits(&self) -> Vec<PathBuf> {
        self.hits_from(0)
    }

    /// The hits found after the first `start`.
    pub fn hits_from(&self, start: usize) -> Vec<PathBuf> {
        self.hits
            .lock()
            .map(|h| h.get(start..).map(<[PathBuf]>::to_vec).unwrap_or_default())
            .unwrap_or_default()
    }

    pub fn hit_count(&self) -> usize {
        self.hits.lock().map(|h| h.len()).unwrap_or(0)
    }

    /// Items looked at so far.
    pub fn scanned(&self) -> usize {
        self.scanned.load(Ordering::Relaxed)
    }

    /// Cloud-only files whose contained text wasn't searched (reading them
    /// would download them; [`FindSpec::read_cloud`]).
    pub fn cloud_skipped(&self) -> usize {
        self.cloud_skipped.load(Ordering::Relaxed)
    }

    /// Ask the walk to stop; it keeps the hits it has.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn is_stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    pub fn is_done(&self) -> bool {
        self.done.load(Ordering::Acquire)
    }

    fn add(&self, path: PathBuf) {
        if let Ok(mut hits) = self.hits.lock() {
            hits.push(path);
        }
    }
}

/// What every folder of one walk shares.
struct Walk<'a> {
    spec: &'a FindSpec,
    needles: Vec<Needle>,
    media: MediaMatcher,
    read_media: &'a MediaReader,
    job: &'a FindJob,
}

/// Run `spec`, collecting into `job`; `read_media` reads a file's
/// metadata for Date Taken and the metadata criteria. Blocks; run it off
/// the main thread.
pub fn run(spec: &FindSpec, job: &FindJob, read_media: &MediaReader) {
    let walk = Walk {
        spec,
        needles: spec.texts.iter().map(|text| Needle::new(text)).collect(),
        media: spec.media_matcher(),
        read_media,
        job,
    };
    if let Ok(root) = std::fs::metadata(&spec.root) {
        walk.folder(&spec.root, root.st_dev(), 0);
    }
    job.done.store(true, Ordering::Release);
}

impl Walk<'_> {
    fn folder(&self, dir: &Path, device: u64, level: usize) {
        if self.job.is_stopped() {
            return;
        }
        let Ok(read) = std::fs::read_dir(dir) else {
            return;
        };
        let subfolders: Vec<(PathBuf, u64)> = read
            .flatten()
            .filter_map(|entry| {
                self.job.scanned.fetch_add(1, Ordering::Relaxed);
                let name = entry.file_name();
                let name = name.to_string_lossy();
                // `DirEntry::metadata` doesn't follow symlinks.
                let meta = entry.metadata().ok()?;
                let hidden = name.starts_with('.') || meta.st_flags() & UF_HIDDEN != 0;
                if (hidden && !self.spec.include_hidden) || self.spec.excludes_name(&name) {
                    return None;
                }
                let path = entry.path();
                self.test(&path, &name, &meta);
                let deeper = self.spec.depth.is_none_or(|depth| level < depth);
                let query = self.spec.query.as_ref();
                (meta.is_dir()
                    && deeper
                    && !query.is_some_and(|q| q.excludes_folder(&path))
                    && enters(&path, &name, &meta, device))
                .then(|| (path, meta.st_dev()))
            })
            .collect();
        subfolders
            .par_iter()
            .for_each(|(sub, device)| self.folder(sub, *device, level + 1));
    }

    /// Add the item to the hits if it matches. The cheap filters first,
    /// then the metadata, then the contained text.
    fn test(&self, path: &Path, name: &str, meta: &Metadata) {
        let is_dir = meta.is_dir();
        let item = Candidate {
            name,
            is_dir,
            size: meta.len(),
            modified: meta.modified().ok(),
            created: meta.created().ok(),
            opened: meta.accessed().ok().filter(|t| *t > SystemTime::UNIX_EPOCH),
        };
        if !self.spec.accepts(&item) || !self.passes_query(path, name, meta) {
            return;
        }
        if self.spec.needs_media() || self.spec.query_needs_media() {
            let facts = facts(path, name, meta);
            if is_dir && !facts.is_package {
                return;
            }
            let media = (self.read_media)(path, name, is_dir, facts.is_package);
            let facts = Facts {
                media: media.as_ref(),
                ..facts
            };
            let query = self.spec.query.as_ref();
            if !self.spec.accepts_media(&self.media, media.as_ref())
                || !query.is_none_or(|q| q.matches_media(&facts))
            {
                return;
            }
        }
        if !self.needles.is_empty() {
            if skips_text(meta.st_flags(), self.spec.read_cloud) {
                self.job.cloud_skipped.fetch_add(1, Ordering::Relaxed);
                return;
            }
            let has = |needle: &Needle| needle.in_file(path, meta.len());
            if !self.needles.iter().all(has) {
                return;
            }
        }
        self.job.add(path.to_path_buf());
    }

    /// The operators typed, but for the metadata ones. A symlink is what it
    /// points to, as the lists show it.
    fn passes_query(&self, path: &Path, name: &str, meta: &Metadata) -> bool {
        if self.spec.query.is_none() {
            return true;
        }
        let is_symlink = meta.is_symlink();
        let original = is_symlink.then(|| std::fs::metadata(path).ok()).flatten();
        let facts = facts(path, name, original.as_ref().unwrap_or(meta));
        self.spec
            .query_accepts(&facts, || nf_core::tags::shown(path, is_symlink).tags)
    }
}

/// What the operators look at, but for the tags and the metadata.
fn facts<'a>(path: &'a Path, name: &'a str, meta: &Metadata) -> Facts<'a> {
    let is_dir = meta.is_dir();
    Facts {
        name,
        is_dir,
        is_package: is_dir && is_package_dir(path, name),
        size: (!is_dir).then_some(meta.len()),
        modified: meta.modified().ok(),
        media: None,
        path: Some(path),
        tags: &[],
    }
}

/// Whether a file's contained text is left unsearched: a cloud-only file
/// (`SF_DATALESS`, its contents in the cloud), unless reading it, which
/// downloads it, was asked for.
fn skips_text(flags: u32, read_cloud: bool) -> bool {
    flags & SF_DATALESS != 0 && !read_cloud
}

/// Whether the walk goes into a subfolder: not into packages (an app, a
/// library: the package itself can be a hit) and not onto another volume
/// mounted there. Firmlinks (`/Users` on the boot volume) are entered.
fn enters(path: &Path, name: &str, meta: &Metadata, parent_device: u64) -> bool {
    if meta.is_dir() && is_package_dir(path, name) {
        return false;
    }
    meta.st_dev() == parent_device
        || nf_core::space::space_info(path).is_ok_and(|info| info.mount_point != path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::find::pattern_list;
    use nf_core::media::MediaMeta;

    fn no_media(_: &Path, _: &str, _: bool, _: bool) -> Option<MediaMeta> {
        None
    }

    /// a.txt, sub/b.txt (contains "Needle"), sub/deep/c.txt, skip/d.txt
    fn tree() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("sub/deep")).unwrap();
        std::fs::create_dir_all(root.join("skip")).unwrap();
        std::fs::write(root.join("a.txt"), "hello").unwrap();
        std::fs::write(root.join("sub/b.txt"), "a Needle here").unwrap();
        std::fs::write(root.join("sub/deep/c.txt"), "deep").unwrap();
        std::fs::write(root.join("skip/d.txt"), "needle").unwrap();
        dir
    }

    fn found(spec: FindSpec) -> Vec<String> {
        let job = FindJob::default();
        run(&spec, &job, &no_media);
        assert!(job.is_done());
        let root = spec.root.clone();
        let mut names: Vec<String> = job
            .hits()
            .iter()
            .map(|p| p.strip_prefix(&root).unwrap().display().to_string())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn doesnt_look_into_a_package_only_macos_knows() {
        nf_core::package::set_probe(|path| {
            nf_core::entry::extension_of(&nf_core::entry::display_name(path))
                .is_some_and(|ext| ext == "newdoc" || nf_core::kind::is_package_extension(&ext))
        });
        let dir = tempfile::tempdir().unwrap();
        for folder in ["Poster.newdoc", "release.v2"] {
            std::fs::create_dir(dir.path().join(folder)).unwrap();
            std::fs::write(dir.path().join(folder).join("layer.png"), "x").unwrap();
        }
        let names = found(FindSpec {
            root: dir.path().to_path_buf(),
            ..FindSpec::default()
        });
        assert_eq!(
            names,
            vec!["Poster.newdoc", "release.v2", "release.v2/layer.png"]
        );
    }

    #[test]
    fn finds_by_name_down_to_the_depth() {
        let dir = tree();
        let spec = |depth| FindSpec {
            root: dir.path().to_path_buf(),
            names: pattern_list("*.txt"),
            depth,
            ..Default::default()
        };
        assert_eq!(found(spec(Some(0))), vec!["a.txt"]);
        assert_eq!(
            found(spec(Some(1))),
            vec!["a.txt", "skip/d.txt", "sub/b.txt"]
        );
        assert_eq!(found(spec(None)).len(), 4);
    }

    #[test]
    fn excluded_folders_are_not_searched() {
        let dir = tree();
        let spec = FindSpec {
            root: dir.path().to_path_buf(),
            names: pattern_list("*.txt"),
            excludes: pattern_list("skip;deep"),
            ..Default::default()
        };
        assert_eq!(found(spec), vec!["a.txt", "sub/b.txt"]);
    }

    #[test]
    fn text_is_searched_in_files() {
        let dir = tree();
        let spec = FindSpec {
            root: dir.path().to_path_buf(),
            texts: vec!["needle".into()],
            ..Default::default()
        };
        assert_eq!(found(spec.clone()), vec!["skip/d.txt", "sub/b.txt"]);
        // Both the form's text and `content:` have to be there.
        let both = FindSpec {
            texts: vec!["needle".into(), "here".into()],
            ..spec
        };
        assert_eq!(found(both), vec!["sub/b.txt"]);
    }

    /// The operators of `query` over the tree, with a folder, an app, a
    /// link and a tagged file added.
    fn found_by(dir: &tempfile::TempDir, query: &str) -> Vec<String> {
        let today = chrono::Local::now().date_naive();
        let parsed = crate::ParsedQuery::parse(query, today);
        assert!(parsed.has_operator() && parsed.free_text.is_empty());
        found(FindSpec {
            root: dir.path().to_path_buf(),
            query: Some(parsed.matcher(&chrono::Local)),
            ..Default::default()
        })
    }

    #[test]
    fn operators_mean_what_they_do_in_the_filter() {
        let dir = tree();
        let root = dir.path();
        std::fs::create_dir(root.join("Tool.app")).unwrap();
        std::fs::write(root.join("sub/photo.png"), vec![0u8; 5_000]).unwrap();
        std::os::unix::fs::symlink(root.join("sub"), root.join("link")).unwrap();
        let old = SystemTime::now() - std::time::Duration::from_secs(70 * 86_400);
        let file = std::fs::File::options()
            .append(true)
            .open(root.join("a.txt"))
            .unwrap();
        file.set_modified(old).unwrap();
        let found = |query| found_by(&dir, query);
        assert_eq!(found("kind:image"), ["sub/photo.png"]);
        assert_eq!(found("ext:txt size:>1k"), [""; 0]);
        assert_eq!(found("size:>1k"), ["sub/photo.png"]);
        // An app is no folder, and a link to a folder is one.
        assert_eq!(found("kind:folder"), ["link", "skip", "sub", "sub/deep"]);
        assert_eq!(found("kind:app"), ["Tool.app"]);
        assert_eq!(found("name:?.txt in:sub"), ["sub/b.txt", "sub/deep/c.txt"]);
        assert_eq!(found("ext:txt !in:sub"), ["a.txt", "skip/d.txt"]);
        assert_eq!(found("ext:txt !in:sub date:60d"), ["skip/d.txt"]);
        assert_eq!(found("ext:txt !in:sub date:80d"), ["a.txt", "skip/d.txt"]);
    }

    #[test]
    fn tags_are_read_from_the_items() {
        let dir = tree();
        let tags = nf_core::tags::Stored::from_tags(&[nf_core::tags::Tag::new("Client A", 0)]);
        if nf_core::tags::save(&dir.path().join("sub/b.txt"), &tags).is_err() {
            return;
        }
        assert_eq!(found_by(&dir, "tag:client*"), ["sub/b.txt"]);
        assert_eq!(found_by(&dir, "ext:txt !tag:*").len(), 3);
    }

    #[test]
    fn folders_are_found_by_name() {
        let dir = tree();
        let spec = FindSpec {
            root: dir.path().to_path_buf(),
            names: pattern_list("deep"),
            ..Default::default()
        };
        assert_eq!(found(spec), vec!["sub/deep"]);
    }

    #[test]
    fn a_stopped_job_ends_early_and_keeps_its_hits() {
        let dir = tree();
        let job = FindJob::default();
        job.stop();
        run(
            &FindSpec {
                root: dir.path().to_path_buf(),
                ..Default::default()
            },
            &job,
            &no_media,
        );
        assert!(job.is_done());
        assert_eq!(job.hit_count(), 0);
    }

    #[test]
    fn hidden_items_and_packages_are_not_entered() {
        let dir = tree();
        let root = dir.path();
        std::fs::create_dir_all(root.join(".git/objects")).unwrap();
        std::fs::write(root.join(".git/objects/x.txt"), "x").unwrap();
        std::fs::write(root.join(".env.txt"), "x").unwrap();
        std::fs::create_dir_all(root.join("Tool.app/Contents")).unwrap();
        std::fs::write(root.join("Tool.app/Contents/info.txt"), "x").unwrap();
        let spec = |include_hidden| FindSpec {
            root: root.to_path_buf(),
            names: pattern_list("*.txt;*.app"),
            include_hidden,
            ..Default::default()
        };
        let found_hidden = found(spec(true));
        assert!(found_hidden.contains(&".git/objects/x.txt".to_string()));
        assert!(found_hidden.contains(&".env.txt".to_string()));
        let plain = found(spec(false));
        assert!(!plain
            .iter()
            .any(|p| p.contains(".git") || p.contains(".env")));
        // The package is a hit; what's inside isn't searched.
        assert!(plain.contains(&"Tool.app".to_string()));
        assert!(!plain.iter().any(|p| p.starts_with("Tool.app/")));
    }

    #[test]
    fn hidden_flag_hides_too() {
        let dir = tree();
        let secret = dir.path().join("secret.txt");
        std::fs::write(&secret, "x").unwrap();
        let ok = std::process::Command::new("chflags")
            .arg("hidden")
            .arg(&secret)
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            return;
        }
        let spec = FindSpec {
            root: dir.path().to_path_buf(),
            names: pattern_list("secret"),
            ..Default::default()
        };
        assert!(found(spec).is_empty());
    }

    #[test]
    fn metadata_is_read_for_files_that_pass_the_rest() {
        let dir = tree();
        let spec = FindSpec {
            root: dir.path().to_path_buf(),
            names: pattern_list("*.txt"),
            media: crate::query::MediaQuery {
                pages: Some(crate::query::IntRange {
                    min: Some(2),
                    max: None,
                }),
                ..Default::default()
            },
            ..Default::default()
        };
        // A reader must be 'static (MediaReader): the count is shared.
        let read = std::sync::Arc::new(AtomicUsize::new(0));
        let counter = read.clone();
        let pages = move |path: &Path, _: &str, is_dir: bool, _: bool| {
            assert!(!is_dir);
            counter.fetch_add(1, Ordering::Relaxed);
            let pages = if path.ends_with("b.txt") { 3 } else { 1 };
            Some(MediaMeta {
                pages: Some(pages),
                ..Default::default()
            })
        };
        let job = FindJob::default();
        run(&spec, &job, &pages);
        assert_eq!(job.hits(), vec![dir.path().join("sub/b.txt")]);
        // a, b, c and d: only the four .txt files were read.
        assert_eq!(read.load(Ordering::Relaxed), 4);
    }

    #[test]
    fn metadata_operators_read_files_that_pass_the_rest() {
        let dir = tree();
        let parsed = crate::ParsedQuery::parse("pages:>2 ext:txt", chrono::NaiveDate::MIN);
        let spec = FindSpec {
            root: dir.path().to_path_buf(),
            query: Some(parsed.matcher(&chrono::Local)),
            ..Default::default()
        };
        let pages = |path: &Path, _: &str, is_dir: bool, _: bool| {
            assert!(!is_dir);
            Some(MediaMeta {
                pages: Some(if path.ends_with("b.txt") { 3 } else { 1 }),
                ..Default::default()
            })
        };
        let job = FindJob::default();
        run(&spec, &job, &pages);
        assert_eq!(job.hits(), vec![dir.path().join("sub/b.txt")]);
    }

    #[test]
    fn cloud_only_files_are_read_only_when_asked() {
        assert!(skips_text(SF_DATALESS, false));
        assert!(!skips_text(SF_DATALESS, true));
        assert!(!skips_text(UF_HIDDEN, false));
    }

    #[test]
    fn hits_are_handed_out_from_a_start() {
        let job = FindJob::default();
        job.add("a".into());
        job.add("b".into());
        assert_eq!(job.hits_from(1), vec![PathBuf::from("b")]);
        assert!(job.hits_from(2).is_empty());
        assert!(job.hits_from(9).is_empty());
    }
}

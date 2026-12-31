//! Item details: one data model for the Get Info card and the inspector's
//! Information section (docs/specs/29-get-info.md, 32 §6; decision 8).
//!
//! [`ItemInfo::basic`] reads what a `stat` gives (cheap). Image properties
//! and the code signature come from macOS (`nf-macos`) and are filled in by
//! the app on a background thread. The formatting rules live in
//! [`format`], media details (Spotlight) in [`media`], `codesign` output
//! in [`signature`].
//!
//! The Finder tags aren't part of [`ItemInfo`]: it is kept while size and
//! modification time stay the same, and a change of tags touches neither.
//! Whoever asks for the rows brings them.

pub mod format;
pub mod media;
pub mod signature;

use std::fs::Metadata;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use nf_i18n::tr;

use crate::tags::Tag;

pub use signature::Signature;

/// A cheap change detector: size and modification time. A file whose
/// fingerprint changed is read again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Fingerprint {
    pub size: u64,
    pub modified: Option<SystemTime>,
}

impl Fingerprint {
    pub fn new(size: Option<u64>, modified: Option<SystemTime>) -> Self {
        Fingerprint {
            size: size.unwrap_or(0),
            modified,
        }
    }

    /// The fingerprint of `path` (following symlinks), if it exists.
    pub fn of(path: &Path) -> Option<Fingerprint> {
        let meta = std::fs::metadata(path).ok()?;
        Some(Fingerprint {
            size: if meta.is_dir() { 0 } else { meta.len() },
            modified: meta.modified().ok(),
        })
    }
}

/// The colour model of an image (Information "Color" row).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorModel {
    Grayscale,
    GrayscaleAlpha,
    Rgb,
    RgbAlpha,
    Other,
}

impl ColorModel {
    /// From ImageIO's `ColorModel` property ("Gray", "RGB", "CMYK", "Lab")
    /// and whether the image has alpha.
    pub fn from_image_io(model: &str, has_alpha: bool) -> ColorModel {
        match (model, has_alpha) {
            ("Gray", false) => ColorModel::Grayscale,
            ("Gray", true) => ColorModel::GrayscaleAlpha,
            ("RGB", false) => ColorModel::Rgb,
            ("RGB", true) => ColorModel::RgbAlpha,
            _ => ColorModel::Other,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ColorModel::Grayscale => tr("Grayscale"),
            ColorModel::GrayscaleAlpha => tr("Grayscale + Alpha"),
            ColorModel::Rgb => tr("RGB"),
            ColorModel::RgbAlpha => tr("RGB + Alpha"),
            ColorModel::Other => tr("Other"),
        }
    }
}

/// Image size and colour model, read from the image header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageProps {
    pub width: u32,
    pub height: u32,
    pub color: ColorModel,
}

/// What a row shows beside its label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Text(String),
    /// The path of a folder. It is shown whole, over several lines if needed:
    /// its end is what tells similar folders apart.
    Path(String),
    /// All of the item's tags; `None` while they are read.
    Tags(Option<Vec<Tag>>),
}

impl From<String> for Value {
    fn from(text: String) -> Self {
        Value::Text(text)
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Value::Text(text.to_string())
    }
}

/// A label and its value.
pub type Row = (&'static str, Value);

/// Everything Get Info and the Information section show about one item.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemInfo {
    pub path: PathBuf,
    pub name: String,
    /// False if the item couldn't be read (deleted meanwhile, no access).
    pub exists: bool,
    pub kind: String,
    pub is_dir: bool,
    /// A folder that behaves like a file (`.app`, `.rtfd`, ...).
    pub is_package: bool,
    pub is_symlink: bool,
    /// Byte size of files; `None` for folders.
    pub size: Option<u64>,
    pub created: Option<SystemTime>,
    pub modified: Option<SystemTime>,
    /// Last opened (access time).
    pub accessed: Option<SystemTime>,
    /// `st_mode` of the item itself (a symlink is not followed).
    pub mode: u32,
    pub uid: u32,
    pub gid: u32,
    /// Images only.
    pub image: Option<ImageProps>,
    /// `None` when no signature row applies (see [`Signature`]).
    pub signature: Option<Signature>,
    pub fingerprint: Option<Fingerprint>,
}

impl ItemInfo {
    /// The details a `stat` gives: kind, size, dates, mode, owner ids.
    /// Blocking (one or two `stat` calls).
    pub fn basic(path: &Path) -> ItemInfo {
        let name = crate::entry::display_name(path);
        let link = std::fs::symlink_metadata(path).ok();
        let is_symlink = link.as_ref().is_some_and(|m| m.file_type().is_symlink());
        // Kind, size and dates describe what the item shows (the target of
        // a symlink); mode and owner describe the item itself.
        let target = if is_symlink {
            std::fs::metadata(path).ok().or_else(|| link.clone())
        } else {
            link.clone()
        };
        let Some(meta) = target else {
            return ItemInfo::missing(path, name);
        };
        let link = link.unwrap_or_else(|| meta.clone());
        let is_dir = meta.is_dir();
        let is_package = is_dir && crate::package::is_package_dir(path, &name);
        ItemInfo {
            path: path.to_path_buf(),
            kind: crate::kind::describe(&name, is_dir, is_package),
            name,
            exists: true,
            is_dir,
            is_package,
            is_symlink,
            size: (!is_dir).then_some(meta.len()),
            created: meta.created().ok(),
            modified: meta.modified().ok(),
            accessed: meta.accessed().ok(),
            mode: link.mode(),
            uid: link.uid(),
            gid: link.gid(),
            image: None,
            signature: None,
            fingerprint: Some(fingerprint_of(&meta)),
        }
    }

    fn missing(path: &Path, name: String) -> ItemInfo {
        ItemInfo {
            path: path.to_path_buf(),
            kind: crate::kind::describe(&name, false, false),
            name,
            exists: false,
            is_dir: false,
            is_package: false,
            is_symlink: false,
            size: None,
            created: None,
            modified: None,
            accessed: None,
            mode: 0,
            uid: 0,
            gid: 0,
            image: None,
            signature: None,
            fingerprint: None,
        }
    }

    /// True for application bundles.
    pub fn is_app(&self) -> bool {
        self.is_dir && crate::entry::extension_of(&self.name).as_deref() == Some("app")
    }

    /// Whether the signature check applies: apps and non-folder items.
    pub fn wants_signature(&self) -> bool {
        self.exists && (self.is_app() || !self.is_dir)
    }

    /// Whether image properties apply (by extension; ImageIO decides).
    pub fn wants_image_props(&self) -> bool {
        self.exists && !self.is_dir && is_image_name(&self.name)
    }

    /// The Information section's rows (spec 32 §6). The tags come last, also
    /// without any: the row is where the first one is added.
    pub fn inspector_rows(&self, tags: Option<&[Tag]>) -> Vec<Row> {
        let mut rows = vec![
            (tr("Kind"), self.kind.clone().into()),
            (
                tr("Size"),
                match self.size {
                    Some(bytes) if !self.is_dir => crate::format::format_size(bytes).into(),
                    _ => "--".into(),
                },
            ),
        ];
        self.push_dates(&mut rows);
        self.push_optional_rows(&mut rows, tr("Signature"));
        rows.push(tags_row(tags));
        rows
    }

    /// The Get Info card's rows (spec 29). `folder_total` is the result of
    /// the background walk (`None` while it runs), `owner` the looked-up
    /// "user (group)" (`None` while it is looked up). The tags come last.
    pub fn get_info_rows(
        &self,
        folder_total: Option<Option<(u64, usize)>>,
        owner: Option<&str>,
        tags: Option<&[Tag]>,
    ) -> Vec<Row> {
        let size = if !self.exists {
            "--".to_string()
        } else if self.is_dir {
            match folder_total {
                None => tr("Calculating…").to_string(),
                Some(Some((bytes, items))) => format::folder_total(bytes, items),
                Some(None) => "--".to_string(),
            }
        } else {
            self.size
                .map(format::size_with_bytes)
                .unwrap_or_else(|| "--".into())
        };
        let where_ = self
            .path
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "--".into());
        let mut rows = vec![
            (tr("Kind"), self.kind.clone().into()),
            (tr("Size"), size.into()),
            (tr("Where"), Value::Path(where_)),
        ];
        self.push_dates(&mut rows);
        self.push_optional_rows(&mut rows, tr("Signed"));
        rows.push((tr("Owner"), owner.unwrap_or("…").into()));
        rows.push((
            tr("Permissions"),
            if self.exists {
                format::permissions(self.mode, self.is_dir).into()
            } else {
                "--".into()
            },
        ));
        rows.push(tags_row(tags));
        rows
    }

    fn push_dates(&self, rows: &mut Vec<Row>) {
        let date = |time| format::date_or_dash(time).into();
        rows.push((tr("Created"), date(self.created)));
        rows.push((tr("Modified"), date(self.modified)));
        rows.push((tr("Last opened"), date(self.accessed)));
    }

    fn push_optional_rows(&self, rows: &mut Vec<Row>, signed_label: &'static str) {
        if let Some(image) = self.image {
            rows.push((
                tr("Dimensions"),
                format::dimensions(image.width, image.height).into(),
            ));
            rows.push((tr("Color"), image.color.label().into()));
        }
        if let Some(signature) = &self.signature {
            rows.push((signed_label, signature.label().into()));
        }
    }
}

fn tags_row(tags: Option<&[Tag]>) -> Row {
    (tr("Tags"), Value::Tags(tags.map(<[Tag]>::to_vec)))
}

fn fingerprint_of(meta: &Metadata) -> Fingerprint {
    Fingerprint {
        size: if meta.is_dir() { 0 } else { meta.len() },
        modified: meta.modified().ok(),
    }
}

/// Image file extensions whose header ImageIO can read.
const IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "bmp", "tif", "tiff", "heic", "heif", "webp", "ico", "icns",
    "jp2", "tga", "psd", "dng", "cr2", "cr3", "nef", "arw", "raf", "orf", "rw2", "avif", "exr",
];

/// True if `name` looks like an image by its extension.
pub fn is_image_name(name: &str) -> bool {
    crate::entry::extension_of(name).is_some_and(|ext| IMAGE_EXTENSIONS.contains(&ext.as_str()))
}

/// "user (group)" for numeric ids; unknown ids show as numbers.
pub fn owner_label(uid: u32, gid: u32) -> String {
    let user = user_name(uid).unwrap_or_else(|| uid.to_string());
    let group = group_name(gid).unwrap_or_else(|| gid.to_string());
    format::owner(&user, &group)
}

fn user_name(uid: u32) -> Option<String> {
    let mut buf = vec![0 as libc::c_char; 4096];
    let mut pwd: libc::passwd = unsafe { std::mem::zeroed() };
    let mut result: *mut libc::passwd = std::ptr::null_mut();
    // SAFETY: getpwuid_r writes into `pwd` and `buf`, which outlive the call.
    let rc = unsafe { libc::getpwuid_r(uid, &mut pwd, buf.as_mut_ptr(), buf.len(), &mut result) };
    if rc != 0 || result.is_null() || pwd.pw_name.is_null() {
        return None;
    }
    // SAFETY: pw_name points into `buf` and is NUL-terminated.
    let name = unsafe { std::ffi::CStr::from_ptr(pwd.pw_name) };
    Some(name.to_string_lossy().into_owned())
}

fn group_name(gid: u32) -> Option<String> {
    let mut buf = vec![0 as libc::c_char; 4096];
    let mut grp: libc::group = unsafe { std::mem::zeroed() };
    let mut result: *mut libc::group = std::ptr::null_mut();
    // SAFETY: getgrgid_r writes into `grp` and `buf`, which outlive the call.
    let rc = unsafe { libc::getgrgid_r(gid, &mut grp, buf.as_mut_ptr(), buf.len(), &mut result) };
    if rc != 0 || result.is_null() || grp.gr_name.is_null() {
        return None;
    }
    // SAFETY: gr_name points into `buf` and is NUL-terminated.
    let name = unsafe { std::ffi::CStr::from_ptr(grp.gr_name) };
    Some(name.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the row `label` says.
    fn text<'a>(rows: &'a [Row], label: &str) -> &'a str {
        match rows.iter().find(|(l, _)| *l == label) {
            Some((_, Value::Text(text) | Value::Path(text))) => text,
            other => panic!("{label}: {other:?}"),
        }
    }

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nf-info-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn basic_file_info() {
        let dir = tmp("file");
        let file = dir.join("notes.txt");
        std::fs::write(&file, b"hello").unwrap();
        let info = ItemInfo::basic(&file);
        assert!(info.exists);
        assert!(!info.is_dir);
        assert_eq!(info.kind, "Text Document");
        assert_eq!(info.size, Some(5));
        assert!(info.modified.is_some());
        assert!(info.wants_signature());
        assert!(!info.wants_image_props());
        let rows = info.inspector_rows(None);
        assert_eq!(rows[0], ("Kind", "Text Document".into()));
        assert_eq!(rows[1], ("Size", "5 B".into()));
        let get_info = info.get_info_rows(None, None, None);
        assert_eq!(get_info[1], ("Size", "5 bytes".into()));
        let folder = Value::Path(dir.to_string_lossy().into_owned());
        assert_eq!(get_info[2], ("Where", folder));
        assert!(text(&get_info, "Permissions").starts_with("-rw"));
        assert!(get_info.iter().any(|r| r == &("Owner", "…".into())));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn folder_info() {
        let dir = tmp("folder");
        let info = ItemInfo::basic(&dir);
        assert!(info.is_dir);
        assert_eq!(info.kind, "Directory");
        assert_eq!(info.size, None);
        assert!(!info.wants_signature());
        assert_eq!(info.inspector_rows(None)[1], ("Size", "--".into()));
        let rows = info.get_info_rows(None, Some("me (staff)"), None);
        assert_eq!(rows[1], ("Size", "Calculating…".into()));
        let rows = info.get_info_rows(Some(Some((1_200_000, 3456))), None, None);
        assert_eq!(rows[1], ("Size", "1.2 MB on disk · 3,456 items".into()));
        assert!(text(&rows, "Permissions").starts_with('d'));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_package_only_macos_knows_is_no_folder() {
        crate::package::probe_for_tests();
        let dir = tmp("package");
        let poster = dir.join("Poster.newdoc");
        std::fs::create_dir_all(&poster).unwrap();
        let info = ItemInfo::basic(&poster);
        assert!(info.is_package);
        assert_eq!(info.kind, "NEWDOC Package");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn missing_item() {
        let info = ItemInfo::basic(Path::new("/does/not/exist/nf-info.png"));
        assert!(!info.exists);
        assert_eq!(info.kind, "PNG Image");
        let rows = info.get_info_rows(None, None, None);
        assert_eq!(text(&rows, "Size"), "--");
        assert_eq!(text(&rows, "Permissions"), "--");
    }

    #[test]
    fn optional_rows() {
        let mut info = ItemInfo::basic(Path::new("/does/not/exist/a.png"));
        info.image = Some(ImageProps {
            width: 640,
            height: 480,
            color: ColorModel::RgbAlpha,
        });
        info.signature = Some(Signature::NotSigned);
        let rows = info.inspector_rows(None);
        assert!(rows.contains(&("Dimensions", "640 × 480".into())));
        assert!(rows.contains(&("Color", "RGB + Alpha".into())));
        assert!(rows.contains(&("Signature", "Not signed".into())));
        let rows = info.get_info_rows(None, None, None);
        assert!(rows.contains(&("Signed", "Not signed".into())));
    }

    #[test]
    fn the_tags_are_the_last_row_and_always_there() {
        let mut info = ItemInfo::basic(Path::new("/does/not/exist/a.png"));
        info.signature = Some(Signature::NotSigned);
        let both = |tags: Option<&[Tag]>| {
            let get_info = info.get_info_rows(None, None, tags);
            [info.inspector_rows(tags), get_info].map(|mut rows| rows.pop().unwrap())
        };
        let tags = vec![Tag::new("Client A", 4), Tag::new("Later", 0)];
        for (given, shown) in [
            (Some(&tags[..]), Some(tags.clone())),
            (Some(&[][..]), Some(Vec::new())),
            // Not read yet.
            (None, None),
        ] {
            assert_eq!(
                both(given),
                [(); 2].map(|_| ("Tags", Value::Tags(shown.clone())))
            );
        }
    }

    #[test]
    fn color_models() {
        assert_eq!(
            ColorModel::from_image_io("Gray", false),
            ColorModel::Grayscale
        );
        assert_eq!(
            ColorModel::from_image_io("Gray", true),
            ColorModel::GrayscaleAlpha
        );
        assert_eq!(ColorModel::from_image_io("RGB", true), ColorModel::RgbAlpha);
        assert_eq!(ColorModel::from_image_io("CMYK", false), ColorModel::Other);
    }

    #[test]
    fn image_names() {
        assert!(is_image_name("a.PNG"));
        assert!(is_image_name("photo.heic"));
        assert!(!is_image_name("notes.txt"));
        assert!(!is_image_name("png"));
    }

    #[test]
    fn owner_of_root() {
        assert_eq!(owner_label(0, 0), "root (wheel)");
    }

    #[test]
    fn app_detection() {
        let mut info = ItemInfo::basic(Path::new("/does/not/exist/Safari.app"));
        info.is_dir = true;
        info.exists = true;
        assert!(info.is_app());
        assert!(info.wants_signature());
    }
}

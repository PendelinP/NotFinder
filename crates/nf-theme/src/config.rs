//! Reading and writing `theme.json` (see [`Customization`]).

use std::fs;
use std::io;
use std::path::Path;

use crate::customization::Customization;

/// What loading found.
pub struct Loaded {
    pub customization: Customization,
    /// Set when (part of) the file was unreadable and defaults were used;
    /// the caller logs it.
    pub problem: Option<String>,
}

/// Load `theme.json`. A missing file gives the defaults without a problem;
/// a broken or partly broken file falls back per part.
pub fn load(path: &Path) -> Loaded {
    match fs::read_to_string(path) {
        Ok(text) => {
            let (customization, problem) = Customization::from_json(&text);
            Loaded {
                customization,
                problem,
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Loaded {
            customization: Customization::default(),
            problem: None,
        },
        Err(e) => Loaded {
            customization: Customization::default(),
            problem: Some(format!("can't read the theme file: {e}")),
        },
    }
}

/// Write `theme.json` atomically (temp file + rename). Blocks.
pub fn save(path: &Path, customization: &Customization) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, customization.to_json())?;
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets;

    #[test]
    fn save_and_load() {
        let dir = std::env::temp_dir().join(format!("nf-theme-test-{}", std::process::id()));
        let path = dir.join("theme.json");
        let mut custom = Customization::default();
        custom.set_theme(presets::by_name("Catppuccin Latte").unwrap());
        save(&path, &custom).unwrap();
        let loaded = load(&path);
        assert!(loaded.problem.is_none());
        assert_eq!(loaded.customization, custom);

        fs::write(&path, "{ not json").unwrap();
        let loaded = load(&path);
        assert!(loaded.problem.is_some());
        assert_eq!(loaded.customization, Customization::default());

        let missing = load(&dir.join("missing.json"));
        assert!(missing.problem.is_none());
        let _ = fs::remove_dir_all(dir);
    }
}

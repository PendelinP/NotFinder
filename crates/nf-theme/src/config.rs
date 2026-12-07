//! Persisting the current theme as `theme.json`.

use std::fs;
use std::io;
use std::path::Path;

use crate::theme::Theme;

/// Load the theme. A missing file gives `Ok(None)`; an unreadable or
/// incomplete file is an error so the caller can log it and fall back to
/// the default theme.
pub fn load(path: &Path) -> Result<Option<Theme>, LoadError> {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(LoadError::Parse),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(LoadError::Io(e)),
    }
}

/// Write the theme atomically (temp file + rename).
pub fn save(path: &Path, theme: &Theme) -> io::Result<()> {
    let json = serde_json::to_string_pretty(theme).map_err(io::Error::other)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json)?;
    fs::rename(&tmp, path)
}

#[derive(Debug)]
pub enum LoadError {
    Io(io::Error),
    Parse(serde_json::Error),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Io(e) => write!(f, "can't read theme file: {e}"),
            LoadError::Parse(e) => write!(f, "broken theme file: {e}"),
        }
    }
}

impl std::error::Error for LoadError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets;

    #[test]
    fn save_and_load() {
        let dir = std::env::temp_dir().join(format!("nf-theme-test-{}", std::process::id()));
        let path = dir.join("theme.json");
        let theme = presets::by_name(presets::notfinder_light::NAME).unwrap();
        save(&path, &theme).unwrap();
        assert_eq!(load(&path).unwrap(), Some(theme));
        fs::write(&path, "{ not json").unwrap();
        assert!(load(&path).is_err());
        assert_eq!(load(&dir.join("missing.json")).unwrap(), None);
        let _ = fs::remove_dir_all(dir);
    }
}

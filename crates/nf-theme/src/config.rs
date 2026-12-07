//! Which theme is selected, and user-made themes. Persisted as `theme.json`.

use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::presets;
use crate::theme::Theme;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeConfig {
    /// Name of the theme in use when not following the system appearance.
    pub selected: String,
    /// Switch between `light` and `dark` with the system appearance.
    pub follow_system: bool,
    pub light: String,
    pub dark: String,
    /// User-made themes. They shadow built-in themes of the same name.
    pub custom: Vec<Theme>,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        ThemeConfig {
            selected: presets::DEFAULT.to_string(),
            follow_system: false,
            light: presets::notfinder_light::NAME.to_string(),
            dark: presets::notfinder_dark::NAME.to_string(),
            custom: Vec::new(),
        }
    }
}

impl ThemeConfig {
    /// The name of the theme to use right now.
    pub fn active_name(&self, system_is_dark: bool) -> &str {
        if self.follow_system {
            if system_is_dark { &self.dark } else { &self.light }
        } else {
            &self.selected
        }
    }

    /// A theme by name: custom themes first, then built-in ones.
    pub fn find(&self, name: &str) -> Option<Theme> {
        self.custom
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(name))
            .cloned()
            .or_else(|| presets::by_name(name))
    }

    /// The theme to use right now, falling back to the default theme when
    /// the configured name doesn't exist.
    pub fn resolve(&self, system_is_dark: bool) -> Theme {
        self.find(self.active_name(system_is_dark)).unwrap_or_default()
    }

    /// Every theme the user can pick: built-in themes, then custom ones.
    pub fn all_themes(&self) -> Vec<Theme> {
        let mut all = presets::builtin();
        all.retain(|b| !self.custom.iter().any(|c| c.name.eq_ignore_ascii_case(&b.name)));
        all.extend(self.custom.iter().cloned());
        all
    }
}

/// Load `theme.json`. A missing file gives the defaults; a broken file is an
/// error so the caller can log it (and then use the defaults).
pub fn load_config(path: &Path) -> Result<ThemeConfig, LoadError> {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map_err(LoadError::Parse),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(ThemeConfig::default()),
        Err(e) => Err(LoadError::Io(e)),
    }
}

/// Write `theme.json` atomically (temp file + rename).
pub fn save_config(path: &Path, config: &ThemeConfig) -> io::Result<()> {
    let json = serde_json::to_string_pretty(config).map_err(io::Error::other)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json)?;
    fs::rename(&tmp, path)
}

/// Read a single theme from a JSON file (for importing themes).
pub fn load_theme_file(path: &Path) -> Result<Theme, LoadError> {
    let text = fs::read_to_string(path).map_err(LoadError::Io)?;
    serde_json::from_str(&text).map_err(LoadError::Parse)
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
    use crate::color::Rgba;

    #[test]
    fn resolve_by_name_and_system() {
        let mut config = ThemeConfig::default();
        assert_eq!(config.resolve(false).name, presets::DEFAULT);
        config.follow_system = true;
        assert_eq!(config.resolve(false).name, presets::notfinder_light::NAME);
        assert_eq!(config.resolve(true).name, presets::notfinder_dark::NAME);
    }

    #[test]
    fn unknown_name_falls_back() {
        let config = ThemeConfig { selected: "Gone".into(), ..Default::default() };
        assert_eq!(config.resolve(true).name, presets::DEFAULT);
    }

    #[test]
    fn custom_themes_shadow_builtin() {
        let mut custom = presets::by_name(presets::DEFAULT).unwrap();
        custom.colors.accent = Rgba::hex(0xff00ff);
        let config = ThemeConfig { custom: vec![custom], ..Default::default() };
        assert_eq!(config.resolve(true).colors.accent, Rgba::hex(0xff00ff));
        assert_eq!(config.all_themes().len(), presets::builtin().len());
    }

    #[test]
    fn save_and_load() {
        let dir = std::env::temp_dir().join(format!("nf-theme-test-{}", std::process::id()));
        let path = dir.join("theme.json");
        let config = ThemeConfig { selected: presets::notfinder_light::NAME.into(), ..Default::default() };
        save_config(&path, &config).unwrap();
        assert_eq!(load_config(&path).unwrap(), config);
        fs::write(&path, "{ not json").unwrap();
        assert!(load_config(&path).is_err());
        assert_eq!(load_config(&dir.join("missing.json")).unwrap(), ThemeConfig::default());
        let _ = fs::remove_dir_all(dir);
    }
}

//! Bridge from `nf_theme` (plain RGBA) to GPUI colors, and the theme global.
//!
//! Views read colors with `cx.theme()` (see [`ActiveTheme`]). To add a role:
//! add it to `nf_theme::roles::ThemeColors` and to the list in [`colors!`].
//!
//! The global also holds the rest of Settings › Customization
//! ([`nf_theme::Customization`]): the picked sidebar colour (part of
//! [`Colors`]), the List view's row colours ([`row_shades`]), pop-up menu style ([`menu_style`]), the Dock icon
//! (`theme/dock_icon.rs`), the icon pack and "Match macOS appearance"
//! (`theme/appearance.rs`), and what is painted while "Increase contrast" is
//! on in macOS (`theme/contrast.rs`). Change the theme with [`set_theme`] and
//! the rest with [`update`]; both apply live and persist `theme.json`.

mod appearance;
mod contrast;
mod dock_icon;
pub mod icon_pack;

use gpui::{px, App, Global, Hsla, Pixels, Rgba};
use nf_theme::{Customization, Theme, ThemeColors};

pub use appearance::{
    apply_system_appearance, choose_preset, reset_customization, set_match_appearance,
    system_is_dark,
};
pub use contrast::pretend as pretend_increase_contrast;
pub use dock_icon::{preview as dock_icon_preview, store_icon_image};

fn hsla(c: nf_theme::Rgba) -> Hsla {
    let [r, g, b, a] = c.to_f32();
    Rgba { r, g, b, a }.into()
}

macro_rules! colors {
    ($($field:ident),* $(,)?) => {
        /// Every UI color role as a GPUI color.
        #[derive(Clone, Debug)]
        #[allow(dead_code)] // not every role is used by every build of the UI
        pub struct Colors {
            $(pub $field: Hsla,)*
            /// Text on selected rows; `None` keeps the normal colors.
            pub row_selected_text: Option<Hsla>,
            pub is_dark: bool,
        }

        impl Colors {
            pub fn from_roles(roles: &ThemeColors) -> Self {
                Colors {
                    $($field: hsla(roles.$field),)*
                    row_selected_text: roles.row_selected_text.map(hsla),
                    is_dark: roles.appearance == nf_theme::Appearance::Dark,
                }
            }
        }
    };
}

colors!(
    background,
    title_strip,
    surface,
    hover,
    pressed,
    border,
    border_strong,
    shadow,
    modal_backdrop,
    palette_backdrop,
    text,
    text_muted,
    text_dim,
    accent,
    on_accent,
    error,
    destructive_hover,
    accent_tint,
    text_selection,
    sidebar,
    sidebar_text,
    sidebar_heading,
    sidebar_hover,
    sidebar_current,
    sidebar_current_text,
    panel,
    panel_hover,
    panel_current,
    tab_bar,
    tab_active,
    tab_text,
    tab_text_active,
    tab_hover,
    header_text,
    header_text_active,
    row_hover,
    row_selected,
    folder_name,
    file_name,
    status_bar,
    status_text,
    scrollbar_thumb,
    scrollbar_thumb_hover,
    scrollbar_thumb_active,
);

pub struct ThemeGlobal {
    /// The current theme (the same as `custom.theme`).
    #[allow(dead_code)] // for views that want the plain theme (is_dark, …)
    pub theme: Theme,
    /// What to paint with, stronger than `custom` with "Increase contrast".
    pub colors: Colors,
    rows: nf_theme::RowShades,
    menu: nf_theme::MenuStyle,
    /// "Increase contrast" is on in macOS.
    increase_contrast: bool,
    /// Everything on Settings › Customization, as persisted in `theme.json`.
    pub custom: Customization,
}

impl Global for ThemeGlobal {}

impl ThemeGlobal {
    fn new(custom: Customization, increase_contrast: bool) -> Self {
        let look = custom.look(increase_contrast);
        ThemeGlobal {
            theme: custom.theme.clone(),
            colors: Colors::from_roles(&look.colors),
            rows: look.rows,
            menu: look.menu,
            increase_contrast,
            custom,
        }
    }
}

/// `cx.theme()` for any context that derefs to [`App`].
pub trait ActiveTheme {
    fn theme(&self) -> &Colors;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Colors {
        &self.global::<ThemeGlobal>().colors
    }
}

/// Load `theme.json` (falling back to the defaults per part) into the
/// global, set the Dock icon and start following the macOS appearance and
/// contrast.
pub fn init(cx: &mut App) {
    let path = crate::paths::theme_file();
    let loaded = nf_theme::config::load(&path);
    if let Some(problem) = &loaded.problem {
        log::warn!("{problem} ({})", path.display());
    }
    let mut custom = loaded.customization;
    // Non-custom menu colours follow the loaded theme (spec 33 §4).
    custom.menu.follow(&custom.theme.clone());
    cx.set_global(ThemeGlobal::new(custom, false));
    contrast::init(cx);
    dock_icon::apply_dock_icon(cx);
    appearance::init(cx);
}

/// The current customisation (theme, menu style, Dock icon, icon pack,
/// appearance matching).
pub fn customization(cx: &App) -> &Customization {
    &cx.global::<ThemeGlobal>().custom
}

/// Switch the theme live in every window and persist it. A menu style that
/// follows the theme follows it.
pub fn set_theme(theme: Theme, cx: &mut App) {
    update(cx, |c| c.set_theme(theme));
}

/// Change the customisation: updates the global, refreshes every window and
/// saves `theme.json` in the background. Observers of [`ThemeGlobal`] are
/// notified.
pub fn update(cx: &mut App, change: impl FnOnce(&mut Customization)) {
    if update_unsaved(cx, change) {
        save(cx);
    }
}

/// [`update`] without saving, to try something out: [`save`] keeps it.
/// Returns whether anything changed.
pub fn update_unsaved(cx: &mut App, change: impl FnOnce(&mut Customization)) -> bool {
    let before = customization(cx).clone();
    let mut custom = before.clone();
    change(&mut custom);
    if custom == before {
        return false;
    }
    let icon_changed = custom.app_icon != before.app_icon;
    let increase_contrast = cx.global::<ThemeGlobal>().increase_contrast;
    cx.set_global(ThemeGlobal::new(custom, increase_contrast));
    if icon_changed {
        dock_icon::apply_dock_icon(cx);
    }
    cx.refresh_windows();
    true
}

/// Save `theme.json` in the background.
pub fn save(cx: &App) {
    let custom = customization(cx).clone();
    cx.background_executor()
        .spawn(async move {
            let path = crate::paths::theme_file();
            if let Err(e) = nf_theme::config::save(&path, &custom) {
                log::error!("can't save {}: {e}", path.display());
            }
        })
        .detach();
}

/// How a row of the List view is painted (spec 40 F39).
#[derive(Clone, Copy, Debug)]
pub struct RowShade {
    /// `None` leaves the list's own background.
    pub background: Option<Hsla>,
    pub hover: Hsla,
}

/// The plain and the alternate rows of the List view: the user's colours,
/// or shades of the theme's.
pub fn row_shades(cx: &App) -> (RowShade, RowShade) {
    let shades = cx.global::<ThemeGlobal>().rows;
    let shade = |s: nf_theme::RowShade| RowShade {
        background: Some(hsla(s.background)),
        hover: hsla(s.hover),
    };
    (shade(shades.plain), shade(shades.alternate))
}

/// How NotFinder's own pop-up menus look (spec 33 §4). The shared menu
/// widget reads this; outline and separators use the theme's strong border.
#[derive(Clone, Copy, Debug)]
pub struct MenuStyle {
    /// Menu background with the user's opacity applied.
    pub background: Hsla,
    pub text: Hsla,
    /// Headings and the fixed keys next to an entry.
    pub secondary_text: Hsla,
    /// Outline and separators.
    pub border: Hsla,
    pub font_size: Pixels,
}

/// The current pop-up menu style.
pub fn menu_style(cx: &App) -> MenuStyle {
    let global = cx.global::<ThemeGlobal>();
    let menu = &global.menu;
    MenuStyle {
        background: hsla(menu.background_with_opacity()),
        text: hsla(menu.text),
        secondary_text: hsla(menu.secondary_text()),
        border: global.colors.border_strong,
        font_size: px(menu.font_size as f32),
    }
}

/// How opaque a panel is that the user made see-through, in percent, as
/// 0–1. macOS turns transparency off together with "Increase contrast".
pub fn panel_opacity(percent: u8, cx: &App) -> f32 {
    if cx.global::<ThemeGlobal>().increase_contrast {
        1.
    } else {
        percent as f32 / 100.
    }
}

/// An `nf_theme` colour as a GPUI colour.
pub fn to_hsla(c: nf_theme::Rgba) -> Hsla {
    hsla(c)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    /// Where the faintest text colour may be used, how often, and for what:
    /// placeholders, what can't be used right now, symbols, and the folders
    /// after the current one. Text to read takes `text_muted` (spec 33 §1).
    const DIM: [(&str, usize, &str); 16] = [
        (
            "compare/colors.rs",
            1,
            "the dashed border of an open result",
        ),
        ("dialogs/common.rs", 1, "the circle of a choice"),
        ("dialogs/date_picker/mod.rs", 1, "days of the other months"),
        ("dialogs/folder_picker/render.rs", 1, "triangle"),
        ("drop_stack/rows.rs", 1, "triangle"),
        ("listing/column_view.rs", 1, "› of a folder"),
        ("listing/states.rs", 1, "the large symbol of an error"),
        ("pane/path_bar.rs", 2, "/ and the folders after this one"),
        ("pane/tab_bar.rs", 1, "✕ of a tab"),
        ("pane/toolbar.rs", 1, "chevron"),
        ("settings/mod.rs", 1, "the symbols of the pages"),
        ("sidebar/header.rs", 1, "+ of a section"),
        ("sidebar/item.rs", 2, "triangle and ⏏"),
        ("sidebar/mod.rs", 1, "« and »"),
        ("ui/mod.rs", 1, "disabled buttons"),
        ("ui/text_input.rs", 1, "placeholder"),
    ];

    /// The path in the title bar and many hints were in it, 3.1:1 and less
    /// in the default themes (#108).
    #[test]
    fn dim_text_is_not_for_reading() {
        let found = uses_of(&["text_dim"]);
        let allowed: Vec<_> = DIM
            .iter()
            .map(|(file, uses, _)| (file.to_string(), *uses))
            .collect();
        assert_eq!(found, allowed, "text to read takes text_muted");
    }

    /// The inspector, the Settings rail and the other panels were painted in
    /// the sidebar's role, and a colour for the sidebar alone would have
    /// shown there as well (#107).
    #[test]
    fn only_the_sidebar_is_painted_in_its_colour() {
        for (file, _) in uses_of(&["sidebar", "sidebar_hover", "sidebar_current"]) {
            let in_sidebar = file.starts_with("sidebar/") || file.starts_with("drop_stack/");
            // The small pictures of the window on "What are you used to?".
            let picture = file == "dialogs/welcome.rs";
            assert!(in_sidebar || picture, "{file} takes the panel colours");
        }
    }

    /// The files that paint with one of `roles`, and how often.
    fn uses_of(roles: &[&str]) -> Vec<(String, usize)> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = Vec::new();
        count_uses(roles, &root, &root, &mut found);
        found.sort();
        found
    }

    fn count_uses(roles: &[&str], folder: &Path, root: &Path, found: &mut Vec<(String, usize)>) {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                count_uses(roles, &path, root, found);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let file = path.strip_prefix(root).unwrap().display().to_string();
                let source = std::fs::read_to_string(&path).unwrap();
                let uses: usize = roles.iter().map(|role| count_role(&source, role)).sum();
                if uses > 0 && file != "theme.rs" {
                    found.push((file, uses));
                }
            }
        }
    }

    /// How often `source` has `theme.role`, but not a longer name such as
    /// `theme.sidebar_text` for `sidebar`.
    fn count_role(source: &str, role: &str) -> usize {
        let longer = |rest: &&str| rest.starts_with(|c: char| c == '_' || c.is_alphanumeric());
        ["theme", "theme()"]
            .map(|theme| format!("{theme}.{role}"))
            .iter()
            .flat_map(|name| source.split(name.as_str()).skip(1))
            .filter(|rest| !longer(rest))
            .count()
    }
}

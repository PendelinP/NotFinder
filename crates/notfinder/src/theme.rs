//! Bridge from `nf_theme` (plain RGBA) to GPUI colors, and the theme global.
//!
//! Views read colors with `cx.theme()` (see [`ActiveTheme`]). To add a role:
//! add it to `nf_theme::roles::ThemeColors` and to the list in [`colors!`].
//!
//! The global also holds the rest of Settings › Customization
//! ([`nf_theme::Customization`]): the picked sidebar colour (part of
//! [`Colors`]), the List view's row colours ([`row_shades`]), pop-up menu style ([`menu_style`]), the Dock icon
//! (`theme/dock_icon.rs`), the icon pack and "Match macOS appearance"
//! (`theme/appearance.rs`). Change the theme with [`set_theme`] and the rest
//! with [`update`]; both apply live and persist `theme.json`.

mod appearance;
mod dock_icon;
pub mod icon_pack;

use gpui::{px, App, Global, Hsla, Pixels, Rgba};
use nf_theme::{Customization, Theme, ThemeColors};

pub use appearance::{choose_preset, reset_customization, set_match_appearance};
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
    pub colors: Colors,
    /// Everything on Settings › Customization, as persisted in `theme.json`.
    pub custom: Customization,
}

impl Global for ThemeGlobal {}

impl ThemeGlobal {
    fn new(custom: Customization) -> Self {
        let colors = Colors::from_roles(&custom.colors());
        ThemeGlobal {
            theme: custom.theme.clone(),
            colors,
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
/// global, set the Dock icon and start following the macOS appearance.
pub fn init(cx: &mut App) {
    let path = crate::paths::theme_file();
    let loaded = nf_theme::config::load(&path);
    if let Some(problem) = &loaded.problem {
        log::warn!("{problem} ({})", path.display());
    }
    let mut custom = loaded.customization;
    // Non-custom menu colours follow the loaded theme (spec 33 §4).
    custom.menu.follow(&custom.theme.clone());
    cx.set_global(ThemeGlobal::new(custom));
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
    let before = customization(cx).clone();
    let mut custom = before.clone();
    change(&mut custom);
    if custom == before {
        return;
    }
    let icon_changed = custom.app_icon != before.app_icon;
    cx.set_global(ThemeGlobal::new(custom.clone()));
    cx.background_executor()
        .spawn(async move {
            let path = crate::paths::theme_file();
            if let Err(e) = nf_theme::config::save(&path, &custom) {
                log::error!("can't save {}: {e}", path.display());
            }
        })
        .detach();
    if icon_changed {
        dock_icon::apply_dock_icon(cx);
    }
    cx.refresh_windows();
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
    let custom = customization(cx);
    let shades = nf_theme::RowShades::new(&custom.theme, &custom.row_colors);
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
    /// Outline and separators.
    pub border: Hsla,
    pub font_size: Pixels,
}

/// The current pop-up menu style.
pub fn menu_style(cx: &App) -> MenuStyle {
    let global = cx.global::<ThemeGlobal>();
    let menu = &global.custom.menu;
    MenuStyle {
        background: hsla(menu.background_with_opacity()),
        text: hsla(menu.text),
        border: global.colors.border_strong,
        font_size: px(menu.font_size as f32),
    }
}

/// An `nf_theme` colour as a GPUI colour.
pub fn to_hsla(c: nf_theme::Rgba) -> Hsla {
    hsla(c)
}

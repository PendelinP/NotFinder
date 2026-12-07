//! Bridge from `nf_theme` (plain RGBA) to GPUI colors, and the theme global.
//!
//! Views read colors with `cx.theme()` (see [`ActiveTheme`]). To add a role:
//! add it to `nf_theme::roles::ThemeColors` and to the list in [`colors!`].

use gpui::{App, Global, Hsla, Rgba};
use nf_theme::{Theme, ThemeColors};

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
    notice_banner,
    error_banner,
    scrollbar_thumb,
    scrollbar_thumb_hover,
    scrollbar_thumb_active,
);

pub struct ThemeGlobal {
    #[allow(dead_code)] // Settings › Customization reads the current theme
    pub theme: Theme,
    pub colors: Colors,
}

impl Global for ThemeGlobal {}

impl ThemeGlobal {
    fn new(theme: Theme) -> Self {
        let colors = Colors::from_roles(&theme.colors());
        ThemeGlobal { theme, colors }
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

/// Load `theme.json` (falling back to the default theme) into the global.
pub fn init(cx: &mut App) {
    let path = crate::paths::theme_file();
    let theme = match nf_theme::config::load(&path) {
        Ok(Some(theme)) => theme,
        Ok(None) => Theme::default(),
        Err(e) => {
            log::warn!("{e} ({}); using the default theme", path.display());
            Theme::default()
        }
    };
    cx.set_global(ThemeGlobal::new(theme));
}

/// Switch the theme live in every window and persist it.
#[allow(dead_code)] // the Settings › Customization page calls this
pub fn set_theme(theme: Theme, cx: &mut App) {
    cx.set_global(ThemeGlobal::new(theme.clone()));
    cx.background_executor()
        .spawn(async move {
            let path = crate::paths::theme_file();
            if let Err(e) = nf_theme::config::save(&path, &theme) {
                log::error!("can't save {}: {e}", path.display());
            }
        })
        .detach();
    cx.refresh_windows();
}

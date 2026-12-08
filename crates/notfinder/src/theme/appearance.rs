//! "Match macOS appearance" (docs/specs/40-extended-features.md F24): apply
//! the light or dark preset at launch, once the main window exists, and
//! whenever the window's appearance changes.

use gpui::{App, WindowAppearance};
use nf_theme::presets;

use crate::workspace::Workspace;

pub(super) fn init(cx: &mut App) {
    cx.observe_new::<Workspace>(|_, window, cx| {
        let Some(window) = window else {
            return;
        };
        let dark = is_dark(window.appearance());
        cx.defer(move |cx| apply_system_appearance(dark, cx));
        window
            .observe_window_appearance(|window, cx| {
                apply_system_appearance(is_dark(window.appearance()), cx)
            })
            .detach();
    })
    .detach();
}

/// Dark and vibrant dark both count as dark.
pub fn is_dark(appearance: WindowAppearance) -> bool {
    matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

/// Whether macOS is in dark mode right now.
pub fn system_is_dark(cx: &App) -> bool {
    is_dark(cx.window_appearance())
}

/// With matching on, switch to the preset assigned to this appearance. An
/// assigned preset that no longer exists switches nothing.
pub fn apply_system_appearance(dark: bool, cx: &mut App) {
    let custom = super::customization(cx);
    if !custom.match_appearance.enabled {
        return;
    }
    let Some(preset) = custom.match_appearance.preset_for(dark) else {
        return;
    };
    if !preset.same_colors(&custom.theme) || preset.name != custom.theme.name {
        super::set_theme(preset, cx);
    }
}

/// Turn matching on or off. Turning it on keeps the preset in use for its
/// own mode (if the colours are an unmodified preset), then applies the
/// preset for the current appearance.
pub fn set_match_appearance(enabled: bool, cx: &mut App) {
    super::update(cx, |c| {
        c.match_appearance.enabled = enabled;
        if enabled {
            if let Some(name) = presets::matching(&c.theme) {
                c.match_appearance.assign(name);
            }
        }
    });
    if enabled {
        apply_system_appearance(system_is_dark(cx), cx);
    }
}

/// "Reset Customization to Default": matching is on by default, so the
/// preset for the current appearance applies right away.
pub fn reset_customization(cx: &mut App) {
    super::update(cx, |c| c.reset());
    apply_system_appearance(system_is_dark(cx), cx);
}

/// A click on a preset card: with matching on, assign it to light or dark
/// mode by its brightness and apply whichever preset fits the current
/// appearance; otherwise just use it.
pub fn choose_preset(name: &str, cx: &mut App) {
    let Some(theme) = presets::by_name(name) else {
        return;
    };
    if super::customization(cx).match_appearance.enabled {
        super::update(cx, |c| {
            c.match_appearance.assign(name);
        });
        apply_system_appearance(system_is_dark(cx), cx);
    } else {
        super::set_theme(theme, cx);
    }
}

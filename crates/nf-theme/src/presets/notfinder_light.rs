//! "NotFinder Light".

use crate::color::Rgba;
use crate::theme::{Appearance, Theme, ThemeColors};

pub const NAME: &str = "NotFinder Light";

pub fn theme() -> Theme {
    let accent = Rgba::hex(0x007aff);
    Theme {
        name: NAME.to_string(),
        appearance: Appearance::Light,
        colors: ThemeColors {
            background: Rgba::hex(0xffffff),
            surface: Rgba::hex(0xf7f7f8),
            surface_hover: Rgba::hexa(0x0000000f),
            border: Rgba::hex(0xe2e2e4),
            border_strong: Rgba::hex(0xc7c7cc),
            focus_ring: accent.alpha(0.5),
            overlay_backdrop: Rgba::hexa(0x00000033),
            shadow: Rgba::hexa(0x00000040),

            text: Rgba::hex(0x1d1d1f),
            text_muted: Rgba::hex(0x6e6e73),
            text_faint: Rgba::hex(0xaeaeb2),
            accent,
            text_on_accent: Rgba::hex(0xffffff),

            toolbar: Rgba::hex(0xf6f6f7),
            toolbar_text: Rgba::hex(0x3a3a3c),

            sidebar: Rgba::hex(0xefeff1),
            sidebar_text: Rgba::hex(0x1d1d1f),
            sidebar_heading: Rgba::hex(0x8e8e93),
            sidebar_hover: Rgba::hexa(0x0000000a),
            sidebar_selected: Rgba::hexa(0x00000017),
            sidebar_selected_text: None,

            tab_bar: Rgba::hex(0xe4e4e6),
            tab_active: Rgba::hex(0xf6f6f7),
            tab_inactive: Rgba::hex(0xdcdcde),
            tab_hover: Rgba::hex(0xe9e9eb),
            tab_text: Rgba::hex(0x6e6e73),
            tab_text_active: Rgba::hex(0x1d1d1f),
            tab_border: Rgba::hex(0xc7c7cc),

            header: Rgba::hex(0xffffff),
            header_text: Rgba::hex(0x6e6e73),
            row_alt: Some(Rgba::hex(0xf4f5f5)),
            row_hover: Rgba::hexa(0x0000000a),
            row_selected: Rgba::hex(0x0064e1),
            row_selected_inactive: Rgba::hex(0xdcdcdc),
            row_selected_text: Some(Rgba::hex(0xffffff)),

            status_bar: Rgba::hex(0xf7f7f8),
            status_text: Rgba::hex(0x6e6e73),

            error: Rgba::hex(0xff3b30),
            warning: Rgba::hex(0xff9500),
            success: Rgba::hex(0x28cd41),
            info: Rgba::hex(0x007aff),

            scrollbar_thumb: Rgba::hexa(0x00000033),
            scrollbar_thumb_hover: Rgba::hexa(0x00000059),
        },
    }
}

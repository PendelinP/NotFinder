//! "NotFinder Dark", the default theme.

use crate::color::Rgba;
use crate::theme::{Appearance, Theme, ThemeColors};

pub const NAME: &str = "NotFinder Dark";

pub fn theme() -> Theme {
    let accent = Rgba::hex(0x0a84ff);
    Theme {
        name: NAME.to_string(),
        appearance: Appearance::Dark,
        colors: ThemeColors {
            background: Rgba::hex(0x1e1e20),
            surface: Rgba::hex(0x2a2a2d),
            surface_hover: Rgba::hexa(0xffffff17),
            border: Rgba::hex(0x303033),
            border_strong: Rgba::hex(0x4a4a4e),
            focus_ring: accent.alpha(0.6),
            overlay_backdrop: Rgba::hexa(0x00000080),
            shadow: Rgba::hexa(0x00000099),

            text: Rgba::hex(0xe8e8ea),
            text_muted: Rgba::hex(0xa1a1a6),
            text_faint: Rgba::hex(0x6e6e73),
            accent,
            text_on_accent: Rgba::hex(0xffffff),

            toolbar: Rgba::hex(0x262628),
            toolbar_text: Rgba::hex(0xdcdce0),

            sidebar: Rgba::hex(0x232325),
            sidebar_text: Rgba::hex(0xd6d6da),
            sidebar_heading: Rgba::hex(0x8e8e93),
            sidebar_hover: Rgba::hexa(0xffffff0f),
            sidebar_selected: Rgba::hexa(0xffffff21),
            sidebar_selected_text: None,

            tab_bar: Rgba::hex(0x1b1b1d),
            tab_active: Rgba::hex(0x2c2c2f),
            tab_inactive: Rgba::hex(0x1b1b1d),
            tab_hover: Rgba::hex(0x252528),
            tab_text: Rgba::hex(0x98989d),
            tab_text_active: Rgba::hex(0xf2f2f7),
            tab_border: Rgba::hex(0x0e0e10),

            header: Rgba::hex(0x1e1e20),
            header_text: Rgba::hex(0xa1a1a6),
            row_alt: Some(Rgba::hexa(0xffffff07)),
            row_hover: Rgba::hexa(0xffffff0d),
            row_selected: Rgba::hex(0x0b5ed7),
            row_selected_inactive: Rgba::hex(0x464649),
            row_selected_text: Some(Rgba::hex(0xffffff)),

            status_bar: Rgba::hex(0x1e1e20),
            status_text: Rgba::hex(0x8e8e93),

            error: Rgba::hex(0xff453a),
            warning: Rgba::hex(0xffd60a),
            success: Rgba::hex(0x32d74b),
            info: Rgba::hex(0x64d2ff),

            scrollbar_thumb: Rgba::hexa(0xffffff33),
            scrollbar_thumb_hover: Rgba::hexa(0xffffff59),
        },
    }
}

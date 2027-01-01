//! "Increase contrast" of macOS (docs/specs/33-themes.md §9).
//!
//! [`Customization::look`] turns what the user chose into the colours to
//! paint with. With more contrast it moves them only as far as it takes for
//! text to be readable on everything it can stand on: text towards white in
//! dark themes and towards black in light ones, and a background only if
//! even white or black would be too faint on it, such as a picked sidebar in
//! a medium colour. What the user chose stays as it is and is what gets
//! saved.

use crate::color::Rgba;
use crate::customization::Customization;
use crate::list_rows::RowShades;
use crate::menu::{MenuStyle, OPACITY_MAX};
use crate::palette::Palette;
use crate::roles::ThemeColors;
use crate::theme::Theme;

/// The least contrast of normal text to its background (WCAG AA).
pub(crate) const READABLE: f64 = 4.5;
/// The text levels with more contrast. Dim text just gets readable; the
/// others stay as far above it as they are without.
const DIM: f64 = READABLE;
/// WCAG AAA.
const MUTED: f64 = 7.0;
const TEXT: f64 = 10.0;
/// What white or black has to reach on a background, so that there is room
/// for the levels.
const ROOM: f64 = 8.0;
/// The outlines of fields, buttons and dialogs (WCAG AA), and hairlines.
const OUTLINE: f64 = 3.0;
const HAIRLINE: f64 = 2.0;
/// How much of the border colour is in the band of a group in List view.
pub const GROUP_BAND: f32 = 0.33;

const WHITE: Rgba = Rgba::hex(0xffffff);
const BLACK: Rgba = Rgba::hex(0x000000);

/// The colours to paint with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub colors: ThemeColors,
    /// The rows of the List view.
    pub rows: RowShades,
    pub menu: MenuStyle,
}

impl Customization {
    /// The colours to paint with, stronger if "Increase contrast" is on in
    /// macOS.
    pub fn look(&self, increase_contrast: bool) -> Look {
        if increase_contrast {
            return self.stronger_look();
        }
        Look {
            colors: self.colors(),
            rows: RowShades::new(&self.theme, &self.row_colors),
            menu: self.menu.clone(),
        }
    }

    fn stronger_look(&self) -> Look {
        let mut shown = self.clone();
        let (ink, paper) = ink_and_paper(self.theme.is_dark());

        // Backgrounds first, so that white or black is readable on them.
        let make_room = |c: &mut Rgba| *c = c.toward(paper, &[ink], ROOM);
        let picked_sidebar = shown.sidebar_color.picked_mut(&self.theme);
        picked_sidebar.iter_mut().for_each(make_room);
        let picked_rows = shown.row_colors.picked_mut(&self.theme);
        picked_rows.plain.iter_mut().for_each(make_room);
        picked_rows.alternate.iter_mut().for_each(make_room);
        let p = &mut shown.theme.palette;
        for c in [
            &mut p.background,
            &mut p.sidebar,
            &mut p.surface,
            &mut p.hover,
        ] {
            make_room(c);
        }

        // Then the lines, which don't have to stand out as much as text.
        // They start at the background: a picked one can be so far from the
        // theme's own lines that those would be brighter than text.
        // `p.sidebar` is the colour of the panels then, which is the theme's
        // if the picked one is for the sidebar alone.
        let sidebar = shown.sidebar_color.shown(&shown.theme);
        let p = &mut shown.theme.palette;
        if !shown.sidebar_color.only_sidebar {
            p.sidebar = sidebar;
        }
        let areas = [p.background, p.sidebar, p.surface, sidebar];
        p.border = p.background.toward(ink, &areas, HAIRLINE);
        p.strong_border = p.background.toward(ink, &areas, OUTLINE);

        // Then the text, readable on all of them. White or black gives the
        // shades of the rows their strongest form.
        let p = shown.theme.palette;
        shown.theme.palette.text = ink;
        let rows = RowShades::new(&shown.theme, &shown.row_colors);
        let grounds = [
            p.background,
            p.sidebar,
            sidebar,
            p.surface,
            p.hover,
            p.background.mix(p.border, GROUP_BAND),
            rows.plain.background,
            rows.plain.hover,
            rows.alternate.background,
            rows.alternate.hover,
        ];
        let stronger = |c: Rgba, contrast| c.toward(ink, &grounds, contrast);
        let muted_text = stronger(p.muted_text, MUTED);
        shown.theme.palette = Palette {
            text: stronger(p.text, TEXT),
            muted_text,
            dim_text: stronger(p.dim_text, DIM),
            accent: stronger(p.accent, READABLE),
            selected: p.selected.toward(paper, &[muted_text], READABLE),
            ..p
        };
        if self.theme.row_selected_text.is_none() {
            let selected = self.theme.effective_row_selected();
            let selected = selected.toward(paper, &[muted_text], READABLE);
            shown.theme.row_selected = Some(selected);
        }

        let mut colors = shown.colors();
        // Text on the accent and on red, which are as far from the
        // backgrounds now as text is.
        colors.on_accent = paper;
        colors.error = stronger(colors.error, READABLE);
        colors.destructive_hover = stronger(colors.destructive_hover, READABLE);
        Look {
            colors,
            rows: RowShades::new(&shown.theme, &shown.row_colors),
            menu: stronger_menu(&self.menu, &shown.theme),
        }
    }
}

/// The menu for `theme`, which already has more contrast. macOS turns
/// transparency off together with "Increase contrast", and so do menus.
fn stronger_menu(menu: &MenuStyle, theme: &Theme) -> MenuStyle {
    let mut menu = menu.clone();
    menu.follow(theme);
    let (ink, paper) = ink_and_paper(menu.background.is_dark());
    menu.background = menu.background.toward(paper, &[ink], ROOM);
    menu.text = menu.text.toward(ink, &[menu.background], TEXT);
    menu.opacity = OPACITY_MAX;
    menu
}

/// The colours text and backgrounds move towards to get further apart.
fn ink_and_paper(dark: bool) -> (Rgba, Rgba) {
    if dark {
        (WHITE, BLACK)
    } else {
        (BLACK, WHITE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets;
    use crate::roles::lowest_contrast;
    use crate::swatches::swatches;

    fn with(theme: Theme) -> Customization {
        let mut custom = Customization::default();
        custom.set_theme(theme);
        custom
    }

    /// Everything text is on.
    fn grounds(look: &Look) -> Vec<Rgba> {
        let c = &look.colors;
        vec![
            c.background,
            c.title_strip,
            c.status_bar,
            c.sidebar,
            c.panel,
            c.tab_bar,
            c.surface,
            c.hover,
            look.rows.plain.background,
            look.rows.plain.hover,
            look.rows.alternate.background,
            look.rows.alternate.hover,
        ]
    }

    /// Panics if something people read is too faint in `custom` with more
    /// contrast.
    fn assert_readable(custom: &Customization, what: &str) {
        let look = custom.look(true);
        let c = &look.colors;
        let check = |name: &str, texts: &[Rgba], grounds: &[Rgba]| {
            let contrast = lowest_contrast(texts, grounds);
            assert!(contrast >= READABLE, "{what}, {name}: {contrast:.3}");
        };
        let texts = [
            c.text,
            c.text_muted,
            c.text_dim,
            c.sidebar_text,
            c.sidebar_heading,
            c.tab_text,
            c.header_text,
            c.status_text,
            c.accent,
            c.error,
            c.destructive_hover,
        ];
        check("text", &texts, &grounds(&look));
        let muted = [c.text, c.text_muted];
        let highlights = [
            c.pressed,
            c.sidebar_hover,
            c.sidebar_current,
            c.panel_hover,
            c.panel_current,
            c.tab_hover,
            c.tab_active,
            // The band of a group in List view.
            c.background.mix(c.border, GROUP_BAND),
        ];
        check("highlights", &muted, &highlights);
        match c.row_selected_text {
            Some(text) => check("selected", &[text], &[c.row_selected]),
            None => check("selected", &muted, &[c.row_selected]),
        }
        check("buttons", &[c.on_accent], &[c.accent, c.error]);
        let menu = [look.menu.text, look.menu.secondary_text()];
        check("menu", &menu, &[look.menu.background]);
        assert_eq!(look.menu.opacity, 100, "{what}");
    }

    #[test]
    fn all_text_is_readable_in_every_theme() {
        for theme in presets::builtin() {
            let name = theme.name.clone();
            assert_readable(&with(theme), &name);
        }
    }

    #[test]
    fn all_text_is_readable_with_every_picked_colour() {
        for name in ["NotFinder Dark", "GitHub Light", "Solarized Dark", "Nord"] {
            let theme = presets::by_name(name).unwrap();
            for color in swatches() {
                let hex = color.to_hex();
                let mut custom = with(theme.clone());
                *custom.sidebar_color.picked_mut(&theme) = Some(color);
                assert_readable(&custom, &format!("{name}, sidebar {hex}"));
                custom.sidebar_color.only_sidebar = true;
                assert_readable(&custom, &format!("{name}, only the sidebar {hex}"));

                let mut custom = with(theme.clone());
                custom.row_colors.picked_mut(&theme).plain = Some(color);
                assert_readable(&custom, &format!("{name}, rows {hex}"));
                custom.row_colors.picked_mut(&theme).alternate = Some(color);
                assert_readable(&custom, &format!("{name}, all rows {hex}"));

                let mut custom = with(theme.clone());
                custom.menu.set_background(color);
                custom.menu.step_opacity(-5);
                assert_readable(&custom, &format!("{name}, menu {hex}"));

                // Settings › Customization › Colors.
                for role in ["background", "text", "mouseover"] {
                    let mut changed = theme.clone();
                    match role {
                        "background" => changed.palette.background = color,
                        "text" => changed.palette.text = color,
                        _ => changed.palette.hover = color,
                    }
                    assert_readable(&with(changed), &format!("{name}, {role} {hex}"));
                }
            }
        }
    }

    /// The folders after the current one in the path bar stay dim (spec 14).
    #[test]
    fn the_text_levels_stay_apart() {
        for theme in presets::builtin() {
            let c = with(theme.clone()).look(true).colors;
            let to_dim = c.text_muted.contrast(c.text_dim);
            assert!(to_dim >= 1.5, "{}: dim {to_dim:.3}", theme.name);
            let to_text = c.text.contrast(c.text_muted);
            assert!(to_text >= 1.15, "{}: muted {to_text:.3}", theme.name);
        }
    }

    #[test]
    fn nothing_gets_fainter_and_lines_get_stronger() {
        for theme in presets::builtin() {
            let custom = with(theme.clone());
            let (plain, more) = (custom.look(false).colors, custom.look(true).colors);
            // The backgrounds of the presets leave enough room.
            assert_eq!(more.background, plain.background, "{}", theme.name);
            assert_eq!(more.sidebar, plain.sidebar, "{}", theme.name);
            assert_eq!(more.surface, plain.surface, "{}", theme.name);
            let ground = plain.background;
            for (before, after) in [
                (plain.text, more.text),
                (plain.text_muted, more.text_muted),
                (plain.text_dim, more.text_dim),
                (plain.border, more.border),
                (plain.border_strong, more.border_strong),
            ] {
                assert!(
                    after.contrast(ground) >= before.contrast(ground),
                    "{}: {before:?} became {after:?}",
                    theme.name
                );
            }
            assert!(more.border_strong.contrast(ground) >= 3.0, "{}", theme.name);
            assert_ne!(more.text_dim, plain.text_dim, "{}", theme.name);
        }
    }

    #[test]
    fn highlights_still_show() {
        for theme in presets::builtin() {
            let c = with(theme.clone()).look(true).colors;
            for highlight in [c.hover, c.pressed, c.row_selected] {
                let step = highlight.distance(c.background);
                assert!(step >= crate::color::VISIBLE_STEP, "{}", theme.name);
            }
        }
    }

    #[test]
    fn the_panels_keep_their_colour_when_only_the_sidebar_is_picked() {
        let theme = presets::by_name("GitHub Light").unwrap();
        let mut custom = with(theme.clone());
        custom.sidebar_color.light = Some(WHITE);
        custom.sidebar_color.only_sidebar = true;
        let c = custom.look(true).colors;
        assert_eq!(c.sidebar, WHITE);
        // The backgrounds of the presets leave enough room.
        assert_eq!([c.panel, c.tab_bar], [theme.palette.sidebar; 2]);
    }

    #[test]
    fn what_the_user_chose_stays() {
        let mut custom = with(presets::by_name("Solarized Light").unwrap());
        custom.sidebar_color.light = Some(Rgba::hex(0x336699));
        let before = custom.clone();
        let more = custom.look(true);
        assert_ne!(more, custom.look(false));
        assert_eq!(custom, before);
        assert_eq!(presets::matching(&custom.theme), Some("Solarized Light"));
        // Without it, everything is painted as chosen.
        let plain = custom.look(false);
        assert_eq!(plain.colors, custom.colors());
        assert_eq!(plain.menu, custom.menu);
    }
}

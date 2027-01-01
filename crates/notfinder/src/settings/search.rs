//! Settings search (docs/specs/34-settings.md §3, "Search"): the field at the top
//! of the rail finds settings by title, section or related words and lists
//! them in place of the page; clicking a result opens its page at its
//! section. The shortcuts that match follow in a card of their own
//! (keybind_search.rs).
//!
//! The index below names every row of the General and Customization pages
//! (and the Keybinds page). A test checks that each title still appears in
//! the settings code, so a renamed row fails it instead of drifting.

use gpui::{div, prelude::*, px, AnyElement, Context};
use nf_i18n::tr;

use super::widgets::{card, page_header};
use super::{keybind_search, Page, SettingsView};
use crate::theme::ActiveTheme;

/// One searchable setting: its page, the section index on that page (as in
/// `Page::sections`), its title, and extra words it is found by.
pub struct Entry {
    pub page: Page,
    pub section: usize,
    pub title: &'static str,
    pub keywords: &'static str,
}

const fn general(section: usize, title: &'static str, keywords: &'static str) -> Entry {
    Entry {
        page: Page::General,
        section,
        title,
        keywords,
    }
}

const fn custom(section: usize, title: &'static str, keywords: &'static str) -> Entry {
    Entry {
        page: Page::Customization,
        section,
        title,
        keywords,
    }
}

pub const ENTRIES: &[Entry] = &[
    // General › Explorer
    general(
        0,
        "Set up like Explorer or Finder",
        "welcome first start windows switch setup assistant wizard habits",
    ),
    general(0, "Language", "english german deutsch sprache translation"),
    general(0, "Open Settings in a tab", "window preferences"),
    general(
        0,
        "Show \"..\" (up one level)",
        "parent row dot dot list view",
    ),
    general(
        0,
        "Remember the view of every folder",
        "automatic view per folder sort order gallery icons list columns",
    ),
    general(
        0,
        "Default view",
        "new tab start icons list columns gallery",
    ),
    general(
        0,
        "Default sort order",
        "new tab start sort by name kind date size descending",
    ),
    general(
        0,
        "Keep folders on top",
        "first before files directories sort by name finder",
    ),
    general(
        0,
        "Remembered views",
        "forget reset folder own view sort order",
    ),
    general(
        0,
        "Text size",
        "font bigger larger smaller names list column sidebar tabs",
    ),
    general(
        0,
        "Alternate row colors",
        "zebra stripes striped shading list view background colours",
    ),
    general(
        0,
        "Resize columns to fit filenames",
        "column view width wide long names auto fit",
    ),
    general(0, "Double-click to open folders", "single click finder"),
    general(0, "Return opens items", "enter rename f2 keyboard"),
    general(
        0,
        "Open folders in NotFinder",
        "default app folder handler finder open .",
    ),
    general(0, "Filter button", "pill search slash"),
    general(
        0,
        "Ask before moving to Trash",
        "confirm confirmation delete dialog",
    ),
    general(
        0,
        "Sounds",
        "audio sound effects mute quiet silent volume trash copy finder",
    ),
    general(0, "Terminal mode", "command bar shell"),
    general(0, "Terminal history", "scrollback output commands"),
    // General › Inspector
    general(1, "Preview", "space quick look inspector panel"),
    general(
        1,
        "Keep open without a selection",
        "pin auto hide close automatically stay preview panel",
    ),
    general(1, "Preview folders", "directory directories contents list"),
    general(
        1,
        "Preview in Column view",
        "last column photo image finder",
    ),
    general(1, "Preview page controls", "pdf pages zoom"),
    general(
        1,
        "Information",
        "details kind size dates dimensions signature tags",
    ),
    // General › Command Palette
    general(2, "Search window opacity", "palette transparency"),
    general(2, "Command palette history", "recent searches"),
    // General › Sidebar
    general(
        3,
        "Explorer folder tree",
        "windows navigation tree this mac",
    ),
    general(3, "Sidebar groups", "custom groups collections"),
    general(
        3,
        "Show computers on the network",
        "network nas windows pc smb bonjour shares discover servers",
    ),
    general(3, "Waterfall folder tree", "subfolders tree"),
    general(3, "Recent folders", "recents history"),
    general(
        3,
        "Show Recents in Favorites",
        "recent files opened spotlight",
    ),
    general(
        3,
        "Show Trash in Favorites",
        "deleted files bin empty recycle",
    ),
    // One switch per default Favorite. Their titles are built at run time
    // ("Show <Name> in Favorites"), so they are listed by the folder's
    // standard name; a test checks them against `DEFAULT_FAVORITES`.
    general(3, "Show Home in Favorites", "home folder user"),
    general(3, "Show Applications in Favorites", "apps"),
    general(3, "Show Desktop in Favorites", ""),
    general(3, "Show Documents in Favorites", ""),
    general(3, "Show Downloads in Favorites", ""),
    general(3, "Show Pictures in Favorites", "photos images"),
    general(3, "Show Music in Favorites", "songs audio"),
    general(3, "Show Movies in Favorites", "videos films"),
    // General › Connections
    general(
        4,
        "Use my ~/.ssh configuration",
        "sftp ssh keys agent server remote",
    ),
    // General › Script Actions
    general(5, "Run script actions", "scripts shell right-click menu"),
    general(5, "Scripts folder", "scripts location"),
    // General › Software Update
    general(
        6,
        "Software Update",
        "updates version check install relaunch github",
    ),
    // General › Developer
    general(7, "Frame rate meter", "fps performance"),
    // Customization › Theme
    custom(0, "Theme", "presets palette dark light"),
    custom(
        0,
        "Match macOS appearance",
        "dark mode light mode system follow",
    ),
    // Customization › Colors
    custom(1, "Background", "color colour window file list"),
    custom(
        1,
        "Sidebar",
        "color colour background white only tabs path bar inspector folder tree",
    ),
    custom(1, "Text", "color colour letters"),
    custom(1, "Mouseover", "color colour hover highlight"),
    // Customization › List Rows
    custom(2, "Row color", "colour list view background"),
    custom(
        2,
        "Alternate row color",
        "colour zebra stripes striped shading list view background",
    ),
    // Customization › Menu
    custom(3, "Menu color", "colour background pop-up menu"),
    custom(3, "Letter color", "colour menu text"),
    custom(3, "Opacity", "menu transparency"),
    custom(3, "Text size", "menu font size"),
    // Customization › App Icon, Icon Pack
    custom(4, "App Icon", "dock icon"),
    custom(5, "Icon Pack", "file icons images folder"),
    // Keybinds (no sections)
    Entry {
        page: Page::Keybinds,
        section: 0,
        title: "Keybinds",
        keywords: "shortcuts keys keyboard rebind preset macos windows explorer",
    },
];

/// The entries matching `query`: every word of it must occur (ignoring
/// case) in the title, the section or page name, or the keywords. Matches
/// in the title come first; otherwise the index order (rail order) holds.
pub fn search(query: &str) -> Vec<&'static Entry> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<(bool, &Entry)> = ENTRIES
        .iter()
        .filter(|e| {
            // In the interface's language, and in English for people who
            // know a setting by its English name.
            let haystack = [e.title, section_name(e), e.keywords]
                .map(|text| format!("{text} {}", tr(text)))
                .join(" ")
                + " "
                + e.page.title()
                + " "
                + e.page.name();
            let haystack = haystack.to_lowercase();
            words.iter().all(|w| haystack.contains(w.as_str()))
        })
        .map(|e| {
            let title = format!("{} {}", tr(e.title), e.title).to_lowercase();
            (words.iter().all(|w| title.contains(w.as_str())), e)
        })
        .collect();
    hits.sort_by_key(|(in_title, _)| !in_title);
    hits.into_iter().map(|(_, e)| e).collect()
}

fn section_name(entry: &Entry) -> &'static str {
    entry
        .page
        .sections()
        .get(entry.section)
        .copied()
        .unwrap_or("")
}

/// Where a result lives: "General › Explorer", or just "Keybinds".
fn location(entry: &Entry) -> String {
    match section_name(entry) {
        "" => entry.page.title().to_string(),
        section => format!("{} › {}", entry.page.title(), tr(section)),
    }
}

/// The content blocks while a query is typed: a header, one card with the
/// settings and one with the shortcuts (or a note that nothing matched).
pub fn render(view: &SettingsView, cx: &mut Context<SettingsView>) -> Vec<AnyElement> {
    let theme = cx.theme().clone();
    let hits = search(&view.query);
    let shortcuts = keybind_search::render(view, cx);
    let settings = !hits.is_empty() || shortcuts.is_none();
    let rows: Vec<AnyElement> = if hits.is_empty() {
        vec![div()
            .px(px(16.))
            .py(px(12.))
            .text_color(theme.text_muted)
            .child(tr("No settings match."))
            .into_any_element()]
    } else {
        hits.into_iter()
            .enumerate()
            .map(|(i, entry)| {
                let hover = theme.hover;
                div()
                    .id(("settings-search-result", i))
                    .px(px(16.))
                    .py(px(10.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .child(div().text_color(theme.text).child(tr(entry.title)))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.text_muted)
                            .child(location(entry)),
                    )
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.open_result(entry, window, cx)),
                    )
                    .into_any_element()
            })
            .collect()
    };
    let header = page_header(tr("Search"), tr("Click a setting to go to it."), &theme);
    let results = settings.then(|| card(tr("Results"), None, rows, &theme).into_any_element());
    std::iter::once(header.into_any_element())
        .chain(results)
        .chain(shortcuts)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(query: &str) -> Vec<&'static str> {
        search(query).into_iter().map(|e| e.title).collect()
    }

    #[test]
    fn finds_a_setting_by_its_title() {
        assert_eq!(titles("double-click"), ["Double-click to open folders"]);
    }

    #[test]
    fn ignores_case_and_needs_every_word() {
        assert_eq!(titles("TERMINAL hist"), ["Terminal history"]);
    }

    #[test]
    fn finds_by_related_words() {
        assert_eq!(titles("dark mode"), ["Match macOS appearance"]);
        assert!(titles("fps").contains(&"Frame rate meter"));
        assert_eq!(titles("confirm delete"), ["Ask before moving to Trash"]);
        assert_eq!(titles("mute"), ["Sounds"]);
    }

    #[test]
    fn finds_every_setting_of_a_section_by_its_name() {
        let inspector = titles("inspector");
        for title in [
            "Preview",
            "Keep open without a selection",
            "Preview folders",
            "Preview in Column view",
            "Preview page controls",
            "Information",
        ] {
            assert!(inspector.contains(&title), "{title} missing");
        }
    }

    #[test]
    fn title_matches_come_first() {
        // "Menu color" has "menu" in its title; "Opacity" only in its
        // keywords.
        let hits = titles("menu");
        assert_eq!(hits[0], "Menu color");
        assert!(hits.contains(&"Opacity"));
    }

    #[test]
    fn empty_query_finds_nothing() {
        assert!(search("").is_empty());
        assert!(search("   ").is_empty());
    }

    #[test]
    fn unknown_words_find_nothing() {
        assert!(search("zzz-not-a-setting").is_empty());
    }

    #[test]
    fn location_names_page_and_section() {
        let entry = search("frame rate")[0];
        assert_eq!(location(entry), "General › Developer");
        let keybinds = search("shortcuts")[0];
        assert_eq!(location(keybinds), "Keybinds");
    }

    #[test]
    fn every_entry_points_at_an_existing_section() {
        for e in ENTRIES {
            let sections = e.page.sections();
            assert!(
                sections.is_empty() && e.section == 0 || e.section < sections.len(),
                "{} points at section {}",
                e.title,
                e.section
            );
        }
    }

    /// The titles of the "Show <Name> in Favorites" switches, one per
    /// default Favorite, by the folder's standard name.
    fn favorite_titles() -> Vec<String> {
        crate::sidebar::DEFAULT_FAVORITES
            .iter()
            .map(|(_, place)| format!("Show {} in Favorites", place.label()))
            .collect()
    }

    #[test]
    fn finds_the_favorites_switches() {
        assert!(titles("desktop").contains(&"Show Desktop in Favorites"));
        assert_eq!(titles("recents")[0], "Show Recents in Favorites");
        assert!(titles("trash").contains(&"Show Trash in Favorites"));
        // Recents, the Trash and one per default Favorite.
        let favorites = titles("favorites");
        assert_eq!(favorites.len(), 2 + crate::sidebar::DEFAULT_FAVORITES.len());
    }

    #[test]
    fn every_default_favorite_has_an_entry() {
        assert!(
            include_str!("general.rs").contains("\"Show {label} in Favorites\""),
            "the Favorites switches are no longer titled \"Show <Name> in Favorites\""
        );
        for title in favorite_titles() {
            assert!(
                ENTRIES.iter().any(|e| e.title == title),
                "{title} is not in the index"
            );
        }
    }

    #[test]
    fn every_title_still_exists_in_the_settings_code() {
        let code = [
            include_str!("general.rs"),
            include_str!("folder_views.rs"),
            include_str!("keybinds.rs"),
            include_str!("language.rs"),
            include_str!("customization/mod.rs"),
            include_str!("customization/themes.rs"),
            include_str!("customization/colors.rs"),
            include_str!("customization/rows.rs"),
            include_str!("customization/menu.rs"),
            include_str!("customization/icons.rs"),
            include_str!("../remote/settings.rs"),
        ]
        .concat();
        let favorites = favorite_titles();
        for e in ENTRIES
            .iter()
            .filter(|e| !favorites.contains(&e.title.to_string()))
        {
            let literal = format!("{:?}", e.title);
            assert!(
                code.contains(&literal),
                "{literal} is not in the settings code"
            );
        }
    }

    #[test]
    fn the_settings_can_be_translated() {
        let sections = Page::ALL.into_iter().flat_map(|page| page.sections());
        let texts = ENTRIES.iter().flat_map(|e| [&e.title, &e.keywords]);
        crate::language::tests::assert_listed(sections.chain(texts).copied());
    }

    #[test]
    fn german_finds_settings_by_german_and_english_words() {
        nf_i18n::with_language(nf_i18n::Language::GERMAN, || {
            assert_eq!(titles("sprache"), ["Language"]);
            assert_eq!(titles("doppelklick"), ["Double-click to open folders"]);
            assert_eq!(titles("double-click"), ["Double-click to open folders"]);
        });
    }
}

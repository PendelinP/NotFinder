//! Settings › Keybinds (docs/specs/35-keybindings.md §1–8): the preset
//! switch, a conflict banner, every rebindable action by category with its
//! binding chip, recording, and "Reset Shortcuts to Default".

use std::collections::BTreeMap;

use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, Keystroke, SharedString, Window};
use nf_i18n::{tf, tr};

use super::capture::{self, Capture, RecordOutcome};
use super::widgets::{self, card};
use super::SettingsView;
use crate::keymap::conflicts::ConflictWith;
use crate::keymap::store::KeymapFile;
use crate::keymap::{self, keystroke, Category, KeyAction, KeymapGlobal, Preset};
use crate::theme::ActiveTheme;

const CATEGORIES: [Category; 9] = [
    Category::PaletteAndSearch,
    Category::TabsAndPanes,
    Category::Navigation,
    Category::SelectionAndClipboard,
    Category::FileOperations,
    Category::View,
    Category::Preview,
    Category::Help,
    Category::PaletteEditing,
];

/// A key press while recording a shortcut for `id`.
pub fn on_record_key(
    view: &mut SettingsView,
    id: &'static str,
    keystroke: &Keystroke,
    cx: &mut Context<SettingsView>,
) {
    match capture::record_outcome(keystroke) {
        RecordOutcome::Ignore => return,
        RecordOutcome::Cancel => {}
        RecordOutcome::Clear => {
            keymap::set_override(id, None, cx);
            view.recorded = Some(id);
        }
        RecordOutcome::Record(key) => {
            keymap::set_override(id, Some(key), cx);
            view.recorded = Some(id);
        }
    }
    view.capture = None;
    cx.notify();
}

/// "Also used by Copy files, built-in ↩ (rename / open) — only one will run".
fn conflict_note(conflicts: &[ConflictWith]) -> String {
    let mut names: Vec<String> = Vec::new();
    for c in conflicts {
        let name = match c {
            ConflictWith::Action { label, .. } => label.to_string(),
            ConflictWith::Fixed { description, .. } => tf!("built-in {description}"),
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    tf!("Also used by {} — only one will run", names.join(", "))
}

fn preset_switch(current: Preset, cx: &mut Context<SettingsView>) -> AnyElement {
    let theme = cx.theme().clone();
    let segments = Preset::ALL.map(|preset| {
        let id = SharedString::from(format!("keymap-preset-{}", preset.label()));
        widgets::segment(id, preset.label(), preset == current, &theme).on_click(cx.listener(
            move |this, _, _, cx| {
                this.capture = None;
                keymap::set_preset(preset, cx);
            },
        ))
    });
    widgets::row(
        tr("Preset"),
        tr("Start from macOS or Windows Explorer shortcuts; your own changes are kept on top."),
        widgets::segments(segments, &theme),
        &theme,
    )
    .into_any_element()
}

/// What the rows of the shortcuts show, on the page and in the search
/// results (keybind_search.rs).
pub(super) struct Shortcuts {
    pub registry: Vec<KeyAction>,
    pub file: KeymapFile,
    conflicts: BTreeMap<String, Vec<ConflictWith>>,
    /// The action whose shortcut is being recorded.
    recording: Option<&'static str>,
}

impl Shortcuts {
    pub fn new(view: &SettingsView, cx: &Context<SettingsView>) -> Self {
        let global = cx.global::<KeymapGlobal>();
        Shortcuts {
            registry: global.registry.clone(),
            file: global.file.clone(),
            conflicts: keymap::current_conflicts(cx),
            recording: match &view.capture {
                Some(Capture::Record { id }) => Some(*id),
                _ => None,
            },
        }
    }

    /// The row of `action`. `place`: where it is found, in the results.
    pub fn row(
        &self,
        action: &KeyAction,
        place: Option<String>,
        cx: &mut Context<SettingsView>,
    ) -> AnyElement {
        action_row(
            action,
            place,
            &keymap::effective(action, &self.file),
            keymap::hint(action, &self.registry, &self.file),
            self.conflicts.get(action.id),
            self.recording == Some(action.id),
            cx,
        )
    }
}

/// How to change a shortcut.
pub(super) fn instructions() -> &'static str {
    tr("Click a shortcut, then press the keys. ⌫ clears it, Esc cancels.")
}

fn action_row(
    action: &KeyAction,
    place: Option<String>,
    keys: &[String],
    hint: Option<String>,
    conflicts: Option<&Vec<ConflictWith>>,
    recording: bool,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    let theme = cx.theme().clone();
    let conflicts = conflicts.filter(|_| !recording);
    let id = action.id;
    let (chip_text, chip_color): (SharedString, _) = if recording {
        (tr("Press keys… (⌫ clear, esc cancel)").into(), theme.text)
    } else if keys.is_empty() {
        (tr("Unbound").into(), theme.text_muted)
    } else {
        (
            keys.iter()
                .map(|k| keystroke::display(k))
                .collect::<Vec<_>>()
                .join("  /  ")
                .into(),
            theme.text,
        )
    };
    let border = if recording {
        theme.accent
    } else if conflicts.is_some() {
        theme.error
    } else {
        theme.border_strong
    };
    let hover_border = theme.accent;
    let chip = div()
        .id(SharedString::from(format!("keymap-chip-{id}")))
        .min_w(px(150.))
        .px(px(10.))
        .py(px(4.))
        .rounded(px(6.))
        .bg(theme.surface)
        .border_1()
        .border_color(border)
        .text_size(px(12.))
        .text_color(chip_color)
        .text_center()
        .cursor_pointer()
        .hover(move |s| s.border_color(hover_border))
        .child(chip_text)
        .on_click(cx.listener(move |this, _, window, cx| {
            this.start_capture(Capture::Record { id }, window, cx);
        }));
    div()
        .px(px(16.))
        .py(px(8.))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(16.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    div()
                        .text_color(theme.text)
                        .child(nf_i18n::tr(action.label)),
                )
                .children(place.map(|place| {
                    div()
                        .text_size(px(12.))
                        .text_color(theme.text_muted)
                        .child(place)
                }))
                .children(hint.map(|hint| {
                    div()
                        .text_size(px(11.))
                        .text_color(theme.text_muted)
                        .child(hint)
                }))
                .children(conflicts.map(|c| {
                    div()
                        .text_size(px(11.))
                        .text_color(theme.error)
                        .child(conflict_note(c))
                })),
        )
        .child(chip)
        .into_any_element()
}

pub fn render(
    view: &mut SettingsView,
    _window: &mut Window,
    cx: &mut Context<SettingsView>,
) -> Vec<AnyElement> {
    let theme = cx.theme().clone();
    let shortcuts = Shortcuts::new(view, cx);
    let conflicting = shortcuts
        .conflicts
        .keys()
        .filter(|id| Some(id.as_str()) != shortcuts.recording)
        .count();

    let mut blocks = vec![
        widgets::page_header(tr("Keybinds"), instructions(), &theme).into_any_element(),
        div()
            .rounded(px(10.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.surface.opacity(0.2))
            .child(preset_switch(shortcuts.file.preset, cx))
            .into_any_element(),
    ];
    if conflicting > 0 {
        let noun = if conflicting == 1 {
            tr("shortcut conflicts")
        } else {
            tr("shortcuts conflict")
        };
        blocks.push(
            div()
                .px(px(14.))
                .py(px(10.))
                .rounded(px(8.))
                .border_1()
                .border_color(theme.error)
                .bg(theme.error.opacity(0.08))
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.error)
                        .child(format!("{conflicting} {noun}")),
                )
                .child(div().text_size(px(12.)).text_color(theme.text_muted).child(
                    tr("Rebind or clear one shortcut of each pair; otherwise only one of them runs."),
                ))
                .into_any_element(),
        );
    }
    for category in CATEGORIES {
        let rows: Vec<AnyElement> = shortcuts
            .registry
            .iter()
            .filter(|action| action.category == category)
            .map(|action| shortcuts.row(action, None, cx))
            .collect();
        if rows.is_empty() {
            continue;
        }
        blocks.push(card(category.label(), None, rows, &theme).into_any_element());
    }
    blocks.push(
        div()
            .flex()
            .child(
                widgets::destructive_button(
                    "settings-reset-keys",
                    tr("Reset Shortcuts to Default"),
                    &theme,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.capture = None;
                    keymap::reset_overrides(cx);
                })),
            )
            .into_any_element(),
    );
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conflict_notes() {
        let note = conflict_note(&[
            ConflictWith::Action {
                id: "clip.copy_files".into(),
                label: "Copy files".into(),
                keystroke: "enter".into(),
            },
            ConflictWith::Fixed {
                keystroke: "enter".into(),
                description: "↩ (rename / open)".into(),
            },
        ]);
        assert_eq!(
            note,
            "Also used by Copy files, built-in ↩ (rename / open) — only one will run"
        );
    }
}

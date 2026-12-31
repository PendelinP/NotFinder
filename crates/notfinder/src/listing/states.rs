//! Empty, loading and error states of a listing (spec 12, 00-decisions #14).

use std::path::{Path, PathBuf};

use gpui::{
    div, prelude::*, px, Action, AnyElement, App, Div, FontWeight, IntoElement, ParentElement,
    SharedString, Stateful, Styled, Window,
};
use nf_core::privacy::{privacy_area, PrivacyArea};
use nf_core::smart_folder::SmartFolderProblem;
use nf_core::ListError;
use nf_i18n::{tf, tr};

use crate::actions::navigation::Refresh;
use crate::actions::smart_folders::{EditSmartFolder, FindFilesIn, RevealSmartFolder};
use crate::theme::Colors;

const SPOTLIGHT_SETTINGS: &str = "x-apple.systempreferences:com.apple.Spotlight-Settings.extension";

/// Centered state shown instead of rows when a folder can't be read.
/// `path` is the folder's local path, if it has one (a Smart Folder's file):
/// a folder blocked by a macOS privacy protection gets precise instructions
/// and a button that opens the right pane of System Settings.
pub(super) fn error_view(
    error: &ListError,
    folder: &str,
    path: Option<&Path>,
    theme: &Colors,
) -> AnyElement {
    let glyph = match error {
        ListError::PermissionDenied
        | ListError::BlockedByPrivacy
        | ListError::SmartFolder(SmartFolderProblem::Unreadable) => "🔒",
        _ => "⚠",
    };
    let privacy = match (error, path) {
        (ListError::BlockedByPrivacy, Some(path)) => {
            std::env::home_dir().map(|home| privacy_area(path, &home))
        }
        _ => None,
    };
    let message: SharedString = match privacy {
        Some(area) => privacy_message(folder, area, running_from_bundle()).into(),
        None => error.message(folder).into(),
    };
    let buttons: Vec<_> = match (error, privacy) {
        (ListError::SmartFolder(problem), _) => smart_folder_helps(problem, path),
        (_, Some(area)) => vec![Help::PrivacySettings(area), Help::TryAgain],
        _ => Vec::new(),
    }
    .into_iter()
    .enumerate()
    .map(|(ix, help)| help.button(ix, theme))
    .collect();
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .px(px(32.))
        .child(
            div()
                .text_size(px(28.))
                .text_color(theme.text_dim)
                .child(glyph),
        )
        .child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(error.title()),
        )
        .child(
            div()
                .max_w(px(460.))
                .text_size(px(13.))
                .text_center()
                .text_color(theme.text_muted)
                .child(message),
        )
        .when(!buttons.is_empty(), |d| {
            d.child(
                div()
                    .mt(px(8.))
                    .flex()
                    .flex_row()
                    .gap(px(8.))
                    .children(buttons),
            )
        })
        .into_any_element()
}

/// What a button of an error state does.
#[derive(Clone, Debug, PartialEq)]
enum Help {
    PrivacySettings(PrivacyArea),
    SpotlightSettings,
    EditInFinder(PathBuf),
    RevealInFinder(PathBuf),
    /// Find Files looks in this folder without Spotlight.
    FindFiles(PathBuf),
    TryAgain,
}

impl Help {
    /// The `ix`-th button of a state; the first one is the main one.
    fn button(self, ix: usize, theme: &Colors) -> Stateful<Div> {
        let label = match &self {
            Help::PrivacySettings(_) => tr("Open Privacy Settings"),
            Help::SpotlightSettings => tr("Open Spotlight Settings"),
            Help::EditInFinder(_) => tr("Edit in Finder…"),
            Help::RevealInFinder(_) => tr("Reveal in Finder"),
            Help::FindFiles(_) => tr("Open Find Files"),
            Help::TryAgain => tr("Try Again"),
        };
        button(("error-help", ix), label, ix == 0, theme)
            .on_click(move |_, window, cx| self.clone().run(window, cx))
    }

    fn run(self, window: &mut Window, cx: &mut App) {
        let action: Box<dyn Action> = match self {
            Help::PrivacySettings(area) => return cx.open_url(area.settings_url()),
            Help::SpotlightSettings => return cx.open_url(SPOTLIGHT_SETTINGS),
            Help::EditInFinder(path) => Box::new(EditSmartFolder { path }),
            Help::RevealInFinder(path) => Box::new(RevealSmartFolder { path }),
            Help::FindFiles(folder) => Box::new(FindFilesIn { folder }),
            Help::TryAgain => Box::new(Refresh),
        };
        window.dispatch_action(action, cx);
    }
}

/// What helps with the Smart Folder at `path`, the best first.
fn smart_folder_helps(problem: &SmartFolderProblem, path: Option<&Path>) -> Vec<Help> {
    use SmartFolderProblem as P;
    let path = path.unwrap_or(Path::new("")).to_path_buf();
    match problem {
        P::Gone | P::NoAnswer => vec![Help::TryAgain],
        P::Unreadable => vec![Help::RevealInFinder(path), Help::TryAgain],
        P::NoSearch | P::NotUnderstood => vec![Help::EditInFinder(path), Help::TryAgain],
        P::SpotlightOff { .. } => vec![Help::SpotlightSettings, Help::TryAgain],
        P::NotIndexed { folder, .. } => {
            vec![Help::FindFiles(folder.clone()), Help::SpotlightSettings]
        }
    }
}

/// The explanation for a folder that a privacy protection blocks.
fn privacy_message(folder: &str, area: PrivacyArea, bundled: bool) -> String {
    let mut text = tf!(
        "macOS keeps NotFinder out of “{folder}” until you allow it. To see it, {}, \
         then try again.",
        area.instruction("NotFinder")
    );
    if area == PrivacyArea::FullDiskAccess {
        text.push_str(tr(
            " macOS may ask you to reopen NotFinder after the change.",
        ));
    }
    if !bundled {
        text.push_str(tr(
            " This copy runs outside NotFinder.app, so macOS asks on behalf of the app \
             that started it (for example your terminal): allow that app instead, or \
             run the bundled NotFinder.app.",
        ));
    }
    text
}

/// Whether this process runs from inside an app bundle. Development builds
/// started from a terminal don't, and macOS then applies the terminal's
/// privacy permissions.
fn running_from_bundle() -> bool {
    std::env::current_exe()
        .map(|exe| exe.to_string_lossy().contains(".app/Contents/MacOS/"))
        .unwrap_or(true)
}

fn button(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
    primary: bool,
    theme: &Colors,
) -> Stateful<Div> {
    let hover = theme.hover;
    div()
        .id(id)
        .px(px(12.))
        .py(px(5.))
        .rounded(px(6.))
        .text_size(px(13.))
        .cursor_pointer()
        .when(primary, |d| d.bg(theme.accent).text_color(theme.on_accent))
        .when(!primary, |d| {
            d.border_1()
                .border_color(theme.border_strong)
                .text_color(theme.text)
                .hover(move |s| s.bg(hover))
        })
        .child(label)
}

/// A hint centered over the list ("Folder is empty", "Loading…").
pub(super) fn hint(text: &'static str, theme: &Colors) -> AnyElement {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(13.))
        .text_color(theme.text_muted)
        .child(text)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_problem_of_a_smart_folder_has_a_way_out() {
        let path = Path::new("/Work/Camera archive.savedSearch");
        let helps = |problem| smart_folder_helps(&problem, Some(path));
        let folder = PathBuf::from("/Volumes/Photo Drive/2026");
        let drive = SmartFolderProblem::NotIndexed {
            volume: "Photo Drive".into(),
            folder: folder.clone(),
        };
        // Trying again finds nothing there, either.
        assert_eq!(
            helps(drive),
            [Help::FindFiles(folder), Help::SpotlightSettings]
        );
        let broken = [Help::EditInFinder(path.into()), Help::TryAgain];
        assert_eq!(helps(SmartFolderProblem::NotUnderstood), broken);
        assert_eq!(helps(SmartFolderProblem::NoAnswer), [Help::TryAgain]);
    }

    #[test]
    fn privacy_messages_name_the_switch() {
        let desktop = PrivacyArea::FilesAndFolders("Desktop Folder");
        let text = privacy_message("Desktop", desktop, true);
        assert!(text.contains("out of “Desktop”"), "{text}");
        assert!(text.contains("“Desktop Folder” for NotFinder"), "{text}");
        assert!(!text.contains("terminal"), "{text}");
        assert!(privacy_message("Desktop", desktop, false).contains("terminal"));
        assert!(privacy_message("Mail", PrivacyArea::FullDiskAccess, true).contains("reopen"));
    }
}

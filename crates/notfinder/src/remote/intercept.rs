//! The routing layer of the guard (`guard.rs`): every file command is
//! caught in the capture phase, before the Mac handlers see it. In a server
//! or phone tab it runs as a remote operation or is refused; in a Mac tab
//! only Copy (forget remembered remote items) and Paste (download them)
//! are looked at, and everything else goes on to the Mac code.

use gpui::{prelude::*, Action, Context, Div, Stateful, Window};
use nf_i18n::tr;

use super::guard::{self, FileAction, Route};
use super::{clipboard, ops, paste};
use crate::actions::file_ops::{self as fa, Command, DropFiles, FileCommand, TrashFiles};
use crate::actions::{cloud, drop_stack, image_tools, listing, preview, scripts};
use crate::workspace::Workspace;

/// Catch every file command (see the module docs).
pub fn register(element: Stateful<Div>, cx: &mut Context<Workspace>) -> Stateful<Div> {
    use FileAction as A;
    let mut element = element;
    macro_rules! catch {
        ($($action:ty => $kind:expr),* $(,)?) => {
            $(element = catch::<$action>(element, $kind, cx);)*
        };
    }
    catch!(
        fa::CopyFiles => A::Copy,
        fa::CutFiles => A::Cut,
        fa::PasteFiles => A::Paste,
        fa::MovePastedFilesHere => A::PasteMove,
        fa::CopyPath => A::CopyPath,
        fa::Rename => A::Rename,
        fa::BatchRename => A::BatchRename,
        fa::Duplicate => A::Duplicate,
        fa::NewFolder => A::NewFolder,
        fa::NewFile => A::NewFile,
        fa::MakeAlias => A::MakeAlias,
        fa::MakeSymlink => A::MakeSymlink,
        fa::Compress => A::Compress,
        fa::EditTags => A::Tag,
        fa::MoveToTrash => A::MoveToTrash,
        fa::DeleteImmediately => A::DeleteImmediately,
        fa::RevealInFinder => A::RevealInFinder,
        fa::Share => A::Share,
        fa::ShowContextMenu => A::ShowContextMenu,
        preview::QuickLook => A::QuickLook,
        preview::GetInfo => A::GetInfo,
        listing::ShowPackageContents => A::ShowPackageContents,
        scripts::RunScript => A::RunScript,
        image_tools::RotateImage => A::ImageTool,
        image_tools::ConvertImage => A::ImageTool,
        image_tools::CreatePdf => A::ImageTool,
        image_tools::RemoveBackground => A::ImageTool,
        image_tools::OpenInPreview => A::ImageTool,
        image_tools::SetDesktopPicture => A::ImageTool,
        image_tools::OpenInTerminal => A::ImageTool,
        cloud::DownloadNow => A::CloudAction,
        cloud::SyncNow => A::CloudAction,
        cloud::FreeUpSpace => A::CloudAction,
        drop_stack::AddToDropStack => A::AddToDropStack,
        drop_stack::MoveDropStackHere => A::DeliverDropStack,
        drop_stack::CopyDropStackHere => A::DeliverDropStack,
        drop_stack::MoveNextGroupHere => A::DeliverDropStack,
        drop_stack::CopyNextGroupHere => A::DeliverDropStack,
    );
    element
        .capture_action(cx.listener(|ws, action: &FileCommand, window, cx| {
            if menu_command(ws, action, window, cx) {
                cx.stop_propagation();
            }
        }))
        .capture_action(cx.listener(|_, action: &DropFiles, _, cx| {
            // Remote items never travel as Mac file drops.
            let remote = std::iter::once(&action.dest)
                .chain(&action.paths)
                .any(|p| guard::is_remote_entry(p));
            if remote {
                cx.stop_propagation();
                super::transfer::refuse_remote_to_remote(cx);
            }
        }))
        .capture_action(cx.listener(|_, action: &TrashFiles, _, cx| {
            // Nor do they go to the Mac's Trash.
            if action.paths.iter().any(|p| guard::is_remote_entry(p)) {
                cx.stop_propagation();
                crate::notices::show(cx, tr("Only files on this Mac can go to the Trash"));
            }
        }))
}

fn catch<A: Action>(
    element: Stateful<Div>,
    kind: FileAction,
    cx: &mut Context<Workspace>,
) -> Stateful<Div> {
    element.capture_action(cx.listener(move |ws, _: &A, window, cx| {
        if handle(ws, kind, None, window, cx) {
            cx.stop_propagation();
        }
    }))
}

/// Run `kind` if it concerns a remote tab (or remote items); returns
/// whether it was handled here.
fn handle(
    ws: &mut Workspace,
    kind: FileAction,
    names: Option<Vec<String>>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> bool {
    if let Some((_, remote)) = ops::active_remote(ws, cx) {
        let phone = remote.vfs.kind() == nf_core::vfs::VfsKind::Phone;
        match guard::route(kind, phone) {
            Route::Remote(op) => ops::run_op(ws, op, names, window, cx),
            Route::Refuse(text) => crate::notices::show(cx, text),
        }
        return true;
    }
    match kind {
        FileAction::Copy => {
            clipboard::forget(cx);
            false
        }
        FileAction::Paste | FileAction::PasteMove => paste::paste_here(ws, cx),
        _ => false,
    }
}

/// The guard's view of a context-menu command.
pub fn command_kind(command: &Command) -> FileAction {
    match command {
        Command::Open => FileAction::Open,
        Command::OpenWith(_) => FileAction::OpenWith,
        Command::Copy => FileAction::Copy,
        Command::Cut => FileAction::Cut,
        Command::CopyPath => FileAction::CopyPath,
        Command::PasteInto(_) => FileAction::Paste,
        Command::Rename => FileAction::Rename,
        Command::Duplicate => FileAction::Duplicate,
        Command::MakeAlias => FileAction::MakeAlias,
        Command::MakeSymlinks => FileAction::MakeSymlink,
        Command::Compress => FileAction::Compress,
        Command::ExtractHere => FileAction::Extract,
        Command::Share => FileAction::Share,
        Command::BatchRename => FileAction::BatchRename,
        Command::CopyToOtherPane => FileAction::CopyToOtherPane,
        Command::MoveToOtherPane => FileAction::MoveToOtherPane,
        Command::RevealInFinder => FileAction::RevealInFinder,
        Command::Tag(_) | Command::NewTag | Command::EditTags(_) => FileAction::Tag,
        Command::MoveToTrash => FileAction::MoveToTrash,
        Command::DeleteImmediately => FileAction::DeleteImmediately,
        Command::NewFolder => FileAction::NewFolder,
        Command::NewFile => FileAction::NewFile,
        Command::QuickLook => FileAction::QuickLook,
        Command::GetInfo => FileAction::GetInfo,
        Command::AddToDropStack => FileAction::AddToDropStack,
    }
}

/// A context-menu command with its own targets.
fn menu_command(
    ws: &mut Workspace,
    action: &FileCommand,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> bool {
    let kind = command_kind(&action.command);
    let remote_targets: Vec<String> = action
        .targets
        .iter()
        .filter_map(|p| guard::remote_path(p))
        .map(|p| nf_core::vfs::file_name(&p).to_string())
        .collect();
    let remote_tab = ops::active_remote(ws, cx).is_some();
    if remote_tab || !remote_targets.is_empty() {
        if !remote_tab {
            // Remote items outside their tab: never run the Mac code.
            crate::notices::show(cx, tr("These items are no longer shown."));
            return true;
        }
        return handle(ws, kind, Some(remote_targets), window, cx);
    }
    match &action.command {
        Command::Copy => {
            clipboard::forget(cx);
            false
        }
        Command::PasteInto(folder) => paste::paste_into_mac(folder.clone(), cx),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::file_ops::TagPlace;

    #[test]
    fn every_menu_command_has_a_guard_kind() {
        let commands = [
            Command::Open,
            Command::OpenWith("/Applications/TextEdit.app".into()),
            Command::Copy,
            Command::Cut,
            Command::CopyPath,
            Command::PasteInto("/tmp".into()),
            Command::Rename,
            Command::Duplicate,
            Command::MakeAlias,
            Command::MakeSymlinks,
            Command::Compress,
            Command::ExtractHere,
            Command::Share,
            Command::BatchRename,
            Command::CopyToOtherPane,
            Command::MoveToOtherPane,
            Command::RevealInFinder,
            Command::Tag(nf_core::tags::TagChange::RemoveAll),
            Command::NewTag,
            Command::EditTags(TagPlace::Item("/a".into())),
            Command::MoveToTrash,
            Command::DeleteImmediately,
            Command::NewFolder,
            Command::NewFile,
            Command::AddToDropStack,
        ];
        for command in commands {
            let kind = command_kind(&command);
            // In a remote tab each one is a remote operation or a refusal.
            for phone in [false, true] {
                match guard::route(kind, phone) {
                    Route::Remote(_) => {}
                    Route::Refuse(text) => assert!(!text.is_empty(), "{command:?}"),
                }
            }
        }
        assert_eq!(command_kind(&Command::MoveToTrash), FileAction::MoveToTrash);
        assert_eq!(
            command_kind(&Command::PasteInto("/x".into())),
            FileAction::Paste
        );
    }
}

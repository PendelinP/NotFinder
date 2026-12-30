//! "Search in": the places a search can look in, as the Save Search and
//! Edit Search dialogs list them (spec 40 F14).

use std::path::Path;

use gpui::{App, SharedString, Stateful};
use nf_core::entry::display_name;
use nf_i18n::{tf, tr};

use super::saved::Scope;
use crate::dialogs::common::choice;

/// What `scope` is called for a search typed in `folder`.
fn label(scope: Scope, folder: Option<&Path>) -> SharedString {
    let folder = folder.map(display_name).unwrap_or_default();
    match scope {
        Scope::Folder => tf!("Only “{folder}”").into(),
        Scope::Subfolders => tf!("“{folder}” and its subfolders").into(),
        Scope::Home => tr("The whole home folder").into(),
    }
}

/// The places below each other; add `.on_click(…)` to each.
pub fn place_choices<'a>(
    scopes: &'a [Scope],
    chosen: Scope,
    folder: Option<&'a Path>,
    cx: &'a App,
) -> impl Iterator<Item = (Scope, Stateful<gpui::Div>)> + 'a {
    scopes.iter().enumerate().map(move |(ix, &scope)| {
        let id = ("search-scope", ix);
        (scope, choice(id, label(scope, folder), scope == chosen, cx))
    })
}

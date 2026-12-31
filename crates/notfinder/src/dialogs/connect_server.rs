//! The Connect to Server dialog (spec 24): Quick Connect (an address,
//! plus the Recent list) and Credentials (a password server). Return
//! submits the active tab, Esc or a click on the backdrop cancels, Tab
//! moves between the Credentials fields.
//!
//! `sftp://` / `ssh://` addresses are saved as key/agent servers and opened
//! in a tab; any other address is handed to macOS to mount. Credentials
//! are saved as a password server whose password goes to the Keychain.

use gpui::{
    div, prelude::*, px, App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, IntoElement, KeyDownEvent, Render, SharedString, Subscription, WeakEntity, Window,
};
use nf_i18n::tr;
use nf_remote::{parse_address, Address, ServerConfig};

use crate::remote;
use crate::theme::ActiveTheme;
use crate::ui::{TextInput, TextInputEvent};
use crate::workspace::overlays::Placement;
use crate::workspace::Workspace;

/// Open the dialog: empty, or for editing `server`. The first time, the
/// "Connect over SSH" question comes first.
pub fn show(
    ws: &mut Workspace,
    server: Option<ServerConfig>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if server.is_none() && !crate::prefs::prefs(cx).connections.ssh_choice_made {
        super::connect_server_choice::show(ws, window, cx);
        return;
    }
    let use_config = crate::prefs::prefs(cx).connections.use_ssh_config;
    let page = match &server {
        Some(s) if s.password_auth => Page::Credentials,
        Some(_) => Page::QuickConnect,
        None if use_config => Page::QuickConnect,
        None => Page::Credentials,
    };
    show_page(ws, server, page, window, cx);
}

/// Open the dialog on `page`.
pub fn show_page(
    ws: &mut Workspace,
    server: Option<ServerConfig>,
    page: Page,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let workspace = cx.entity().downgrade();
    let dialog = cx.new(|cx| ConnectServerDialog::new(workspace, server, page, window, cx));
    ws.show_overlay(dialog, Placement::Modal, window, cx);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    QuickConnect,
    Credentials,
}

/// The Credentials fields in Tab order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Name,
    Host,
    User,
    Port,
    Password,
    Key,
}

const FIELDS: [Field; 6] = [
    Field::Name,
    Field::Host,
    Field::User,
    Field::Port,
    Field::Password,
    Field::Key,
];

pub struct ConnectServerDialog {
    workspace: WeakEntity<Workspace>,
    page: Page,
    address: Entity<TextInput>,
    fields: Vec<(Field, Entity<TextInput>)>,
    reconnect: bool,
    /// The identity of the server being edited (replaced on submit).
    editing: Option<String>,
    /// Why the last submit didn't go through.
    problem: Option<SharedString>,
    use_ssh_config: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<DismissEvent> for ConnectServerDialog {}

impl Focusable for ConnectServerDialog {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self.page {
            Page::QuickConnect => self.address.focus_handle(cx),
            Page::Credentials => self.field(Field::Host).focus_handle(cx),
        }
    }
}

impl ConnectServerDialog {
    fn new(
        workspace: WeakEntity<Workspace>,
        server: Option<ServerConfig>,
        page: Page,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let s = server.clone().unwrap_or_default();
        let quick = server
            .as_ref()
            .filter(|s| !s.password_auth)
            .map(|s| s.url())
            .unwrap_or_default();
        let address = cx.new(|cx| {
            TextInput::new(cx)
                .with_text(quick)
                .with_placeholder(tr("smb://host/share  or  sftp://user@host"))
        });
        let initial = |field: Field| match field {
            Field::Name => s.name.clone(),
            Field::Host => s.host.clone(),
            Field::User => s.user.clone(),
            Field::Port => s.port.map(|p| p.to_string()).unwrap_or_default(),
            Field::Password => String::new(),
            Field::Key => s
                .key_path
                .as_ref()
                .map(|k| k.display().to_string())
                .unwrap_or_default(),
        };
        let fields: Vec<(Field, Entity<TextInput>)> = FIELDS
            .iter()
            .map(|&f| {
                let text = initial(f);
                let input = cx.new(|cx| {
                    let input = TextInput::new(cx)
                        .with_text(text)
                        .with_placeholder(placeholder(f));
                    if f == Field::Password {
                        input.masked()
                    } else {
                        input
                    }
                });
                (f, input)
            })
            .collect();
        let mut subscriptions = Vec::new();
        for input in fields.iter().map(|(_, i)| i).chain([&address]) {
            subscriptions.push(cx.subscribe_in(
                input,
                window,
                |this, _, event: &TextInputEvent, window, cx| match event {
                    TextInputEvent::Submit => this.submit(window, cx),
                    TextInputEvent::Cancel => cx.emit(DismissEvent),
                    TextInputEvent::Changed => {
                        if this.problem.take().is_some() {
                            cx.notify();
                        }
                    }
                },
            ));
        }
        ConnectServerDialog {
            workspace,
            page,
            address,
            fields,
            reconnect: s.reconnect_on_launch,
            editing: server.map(|s| s.identity()),
            problem: None,
            use_ssh_config: crate::prefs::prefs(cx).connections.use_ssh_config,
            _subscriptions: subscriptions,
        }
    }

    fn field(&self, field: Field) -> &Entity<TextInput> {
        &self
            .fields
            .iter()
            .find(|(f, _)| *f == field)
            .expect("every field exists")
            .1
    }

    fn text(&self, field: Field, cx: &App) -> String {
        self.field(field).read(cx).text().trim().to_string()
    }

    fn set_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.page = page;
        self.problem = None;
        window.focus(&self.focus_handle(cx));
        cx.notify();
    }

    /// Tab / ⇧Tab between the Credentials fields.
    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key != "tab" || self.page != Page::Credentials {
            return;
        }
        let order: Vec<&Entity<TextInput>> = self
            .fields
            .iter()
            .filter(|(f, _)| *f != Field::Key || !self.use_ssh_config)
            .map(|(_, i)| i)
            .collect();
        let current = order
            .iter()
            .position(|i| i.focus_handle(cx).is_focused(window))
            .unwrap_or(0);
        let step = if event.keystroke.modifiers.shift {
            order.len() - 1
        } else {
            1
        };
        window.focus(&order[(current + step) % order.len()].focus_handle(cx));
        cx.stop_propagation();
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.page {
            Page::QuickConnect => {
                let address = self.address.read(cx).text().to_string();
                self.submit_address(&address, window, cx);
            }
            Page::Credentials => self.submit_credentials(window, cx),
        }
    }

    fn submit_address(&mut self, address: &str, window: &mut Window, cx: &mut Context<Self>) {
        match parse_address(address) {
            None => {}
            Some(Address::System(url)) => {
                // Mounted with macOS's dialogs, then opened here (F34).
                let mount = crate::actions::network::MountAddress { url: url.clone() };
                window.dispatch_action(Box::new(mount), cx);
                remote::remember_address(cx, &url);
                self.close(window, cx);
            }
            Some(Address::Sftp { user, host, port }) => {
                let mut server = ServerConfig::new(host, user, port);
                if let Some(existing) = remote::find_server(cx, &server.identity()) {
                    // Same identity: keep it, only the launch flag changes.
                    server = existing;
                } else if let Some(edited) = self
                    .editing
                    .as_deref()
                    .and_then(|id| remote::find_server(cx, id))
                {
                    server.name = edited.name;
                    server.key_path = edited.key_path;
                }
                server.reconnect_on_launch = self.reconnect;
                self.finish(server, None, window, cx);
            }
        }
    }

    fn submit_credentials(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let host = self.text(Field::Host, cx);
        if host.is_empty() {
            return;
        }
        let port = self
            .text(Field::Port, cx)
            .parse::<u16>()
            .ok()
            .filter(|&p| p != 0);
        let mut server = credentials_server(&host, &self.text(Field::User, cx), port);
        server.name = self.text(Field::Name, cx);
        let key = self.text(Field::Key, cx);
        if !self.use_ssh_config && !key.is_empty() {
            server.key_path = Some(match key.strip_prefix("~/") {
                Some(rest) => nf_core::places::home_dir().join(rest),
                None => key.into(),
            });
        }
        let password = self.field(Field::Password).read(cx).text().to_string();
        let edited = self
            .editing
            .as_deref()
            .and_then(|id| remote::find_server(cx, id));
        let had_password = edited.as_ref().is_some_and(|s| s.password_auth);
        // A key and no password makes a key server; anything else logs in
        // with a password.
        server.password_auth = !password.is_empty() || server.key_path.is_none() || had_password;
        server.reconnect_on_launch = self.reconnect;
        let password = (!password.is_empty()).then_some(password);
        self.finish(server, password, window, cx);
    }

    /// Save the server and connect to it in a new tab.
    fn finish(
        &mut self,
        server: ServerConfig,
        password: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(problem) = server.problem() {
            self.problem = Some(problem.into());
            cx.notify();
            return;
        }
        let replacing = self.editing.clone();
        let identity_changed = replacing
            .as_deref()
            .is_some_and(|old| old != server.identity());
        let workspace = self.workspace.clone();
        let connect = move |password: Option<String>, window: &mut Window, cx: &mut App| {
            remote::save_server(cx, server.clone(), replacing.as_deref());
            workspace
                .update(cx, |ws, cx| {
                    ws.dismiss_overlay(window, cx);
                    remote::connect(ws, server, password, true, window, cx);
                })
                .ok();
        };
        if password.is_none() && identity_changed {
            // The edit renamed the Keychain entry: carry the stored password
            // over before the old entry goes.
            let old = self.editing.clone().unwrap_or_default();
            let read = cx
                .background_executor()
                .spawn(async move { nf_remote::keychain::password(&old).ok().flatten() });
            cx.spawn_in(window, async move |_, cx| {
                let carried = read.await;
                cx.update(|window, cx| connect(carried, window, cx)).ok();
            })
            .detach();
            return;
        }
        connect(password, window, cx);
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = self.workspace.clone();
        workspace
            .update(cx, |ws, cx| ws.dismiss_overlay(window, cx))
            .ok();
    }
}

/// The server the Credentials fields describe. "user@host:port" or an
/// `sftp://` address typed into Host is understood; the User and Port
/// fields win when they are filled in.
fn credentials_server(host: &str, user: &str, port: Option<u16>) -> ServerConfig {
    let url = if host.contains("://") {
        host.to_string()
    } else {
        format!("sftp://{host}")
    };
    match parse_address(&url) {
        Some(Address::Sftp {
            user: typed_user,
            host,
            port: typed_port,
        }) => {
            let user = if user.is_empty() {
                typed_user
            } else {
                user.into()
            };
            ServerConfig::new(host, user, port.or(typed_port))
        }
        _ => ServerConfig::new(host, user, port),
    }
}

fn placeholder(field: Field) -> &'static str {
    match field {
        Field::Name => tr("Shown in the sidebar"),
        Field::Host => "example.com",
        Field::User => tr("user name"),
        Field::Port => "22",
        Field::Password => tr("Stored in the Keychain"),
        Field::Key => "~/.ssh/id_ed25519",
    }
}

fn label(field: Field) -> &'static str {
    match field {
        Field::Name => tr("Name (optional)"),
        Field::Host => tr("Host"),
        Field::User => tr("Username"),
        Field::Port => tr("Port (optional)"),
        Field::Password => tr("Password"),
        Field::Key => tr("Private key (optional)"),
    }
}

impl Render for ConnectServerDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let page = match self.page {
            Page::QuickConnect => self.quick_connect(cx).into_any_element(),
            Page::Credentials => self.credentials(cx).into_any_element(),
        };
        let reconnect = self.reconnect;
        let checkbox = div()
            .id("connect-reconnect")
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.))
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.reconnect = !this.reconnect;
                cx.notify();
            }))
            .child(
                div()
                    .size(px(14.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(3.))
                    .border_1()
                    .border_color(theme.border_strong)
                    .when(reconnect, |d| {
                        d.bg(theme.accent).text_color(theme.on_accent)
                    })
                    .text_size(px(10.))
                    .child(if reconnect { "✓" } else { "" }),
            )
            .child(
                div()
                    .text_color(theme.text)
                    .child(tr("Reconnect on launch")),
            );
        let buttons = div()
            .flex()
            .flex_row()
            .gap(px(8.))
            .child(
                remote_button("connect-cancel", tr("Cancel"), false, cx)
                    .on_click(cx.listener(|this, _, window, cx| this.close(window, cx))),
            )
            .child(
                remote_button("connect-ok", tr("Connect"), true, cx)
                    .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx))),
            );
        div()
            .id("connect-server-dialog")
            .w(px(460.))
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .rounded(px(10.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border_strong)
            .shadow_lg()
            .text_size(px(13.))
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .capture_key_down(cx.listener(Self::on_key_down))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(tr("Connect to Server")),
            )
            .child(self.page_switch(cx))
            .child(page)
            .when_some(self.problem.clone(), |d, problem| {
                d.child(div().text_color(theme.error).child(problem))
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(checkbox)
                    .child(buttons),
            )
    }
}

impl ConnectServerDialog {
    fn page_switch(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let tab = |id: &'static str, label: &'static str, page: Page, cx: &mut Context<Self>| {
            let selected = self.page == page;
            div()
                .id(id)
                .flex_1()
                .py(px(3.))
                .flex()
                .justify_center()
                .rounded(px(5.))
                .cursor_pointer()
                .when(selected, |d| d.bg(theme.background).text_color(theme.text))
                .when(!selected, |d| d.text_color(theme.text_muted))
                .child(label)
                .on_click(cx.listener(move |this, _, window, cx| this.set_page(page, window, cx)))
        };
        div()
            .flex()
            .flex_row()
            .p(px(2.))
            .gap(px(2.))
            .rounded(px(7.))
            .bg(theme.hover)
            .child(tab(
                "connect-page-quick",
                tr("Quick Connect"),
                Page::QuickConnect,
                cx,
            ))
            .child(tab(
                "connect-page-credentials",
                tr("Credentials"),
                Page::Credentials,
                cx,
            ))
    }

    fn quick_connect(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let recent = remote::recent_addresses(cx);
        let rows =
            recent.into_iter().enumerate().map(|(i, address)| {
                let shown = address.clone();
                div()
                    .id(("connect-recent", i))
                    .px(px(8.))
                    .py(px(3.))
                    .rounded(px(5.))
                    .cursor_pointer()
                    .text_color(theme.text)
                    .hover(|s| s.bg(theme.hover))
                    .child(shown)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.submit_address(&address, window, cx)
                    }))
            });
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(field_box(self.address.clone(), cx))
            .child(caption(
                tr(
                    "Accepted: smb://, afp:// and ftp:// (mounted by macOS), and sftp://user@host \
                 or an SSH alias to browse a server over SSH.",
                ),
                cx,
            ))
            .child(
                div()
                    .mt(px(4.))
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text_muted)
                    .child(tr("RECENT")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .children(rows)
                    .when(remote::recent_addresses(cx).is_empty(), |d| {
                        d.child(caption(tr("Addresses you connect to appear here."), cx))
                    }),
            )
    }

    fn credentials(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let rows = self.fields.iter().map(|(field, input)| {
            let disabled = *field == Field::Key && self.use_ssh_config;
            let control = if disabled {
                div()
                    .flex_1()
                    .text_color(theme.text_muted)
                    .text_size(px(12.))
                    .child(tr("Uses your ~/.ssh configuration"))
                    .into_any_element()
            } else {
                field_box(input.clone(), cx).flex_1().into_any_element()
            };
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .w(px(140.))
                        .flex_none()
                        .text_color(theme.text_muted)
                        .child(label(*field)),
                )
                .child(control)
        });
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .children(rows)
            .child(caption(
                tr(
                    "The password is stored in the macOS Keychain; leave it empty to keep the \
                 saved one. Tab moves between fields.",
                ),
                cx,
            ))
    }
}

fn field_box(input: Entity<TextInput>, cx: &App) -> gpui::Div {
    let theme = cx.theme();
    div()
        .flex()
        .items_center()
        .px(px(8.))
        .rounded(px(6.))
        .bg(theme.background)
        .border_1()
        .border_color(theme.border_strong)
        .child(input)
}

fn caption(text: &'static str, cx: &App) -> impl IntoElement {
    div()
        .text_size(px(11.))
        .text_color(cx.theme().text_muted)
        .child(text)
}

fn remote_button(
    id: &'static str,
    text: &'static str,
    primary: bool,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    let (bg, fg) = if primary {
        (theme.accent, theme.on_accent)
    } else {
        (theme.surface, theme.text)
    };
    let hover = theme.hover;
    div()
        .id(id)
        .px(px(14.))
        .py(px(4.))
        .rounded(px(6.))
        .bg(bg)
        .text_color(fg)
        .border_1()
        .border_color(theme.border_strong)
        .cursor_pointer()
        .hover(move |s| if primary { s.opacity(0.9) } else { s.bg(hover) })
        .child(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_field_understands_addresses() {
        let s = credentials_server("example.com", "me", None);
        assert_eq!(s.identity(), "me@example.com");
        let s = credentials_server("deploy@example.com:2200", "", None);
        assert_eq!(s.identity(), "deploy@example.com:2200");
        let s = credentials_server("sftp://deploy@example.com:2200/srv", "me", Some(22));
        assert_eq!(s.identity(), "me@example.com");
        // Other schemes stay as typed, so the dialog can say what's wrong.
        let s = credentials_server("smb://nas", "", None);
        assert!(s.problem().is_some());
    }
}

# 24 · Servers: Connect to Server and SFTP

NotFinder can mount network shares (SMB, AFP, FTP, …) through macOS and can
browse SSH servers directly over SFTP inside a normal tab. SFTP uses the
system's OpenSSH tools (`ssh`, `sftp`) so the user's existing keys, agent,
`~/.ssh/config` aliases and `known_hosts` just work. The implementation lives
in `nf-remote` behind the `nf_core::vfs::Vfs` trait.

---

## First-run choice: how to authenticate [important]

**Behaviour**
- The first time the user opens Connect to Server, NotFinder first shows a
  small modal "Connect over SSH" asking how it should authenticate to SFTP
  servers, mentioning that this can be changed later in Settings ›
  Connections. Two cards:
  - **Use my ~/.ssh configuration** (highlighted as recommended): connect with
    existing SSH keys, agent, config aliases and known_hosts; nothing is stored
    in the app.
  - **Enter credentials per server**: type a username and password per server;
    passwords are kept in the macOS Keychain.
- Choosing a card saves the choice and opens the Connect to Server dialog on
  the matching tab (Quick Connect for the first, Credentials for the second).
- Escape or a click outside closes the prompt without choosing (it will ask
  again next time).

**Settings/persistence**
- "Use my ~/.ssh configuration" — default **on**.
- "SSH choice made" flag — default off; set by the prompt or by touching the
  toggle in Settings.

---

## Connect to Server dialog [important]

**Behaviour**
- Opened from the sidebar's **Connect to Server…** row (and Edit… on a saved
  server). A modal card titled "Connect to Server" with two tabs:
  **Quick Connect** and **Credentials**. The tab shown first follows the
  authentication choice above.
- **Quick Connect** tab:
  - One address field with a placeholder showing examples
    (`smb://host/share` or `sftp://user@host`) and a caption listing the
    accepted schemes (smb, afp, ftp, and sftp to browse over SSH).
  - Below it, **Recent**: the last 5 addresses that were handed to macOS;
    clicking one connects to it immediately.
- **Credentials** tab (password-based SFTP): fields **Name (optional)**,
  **Host**, **Username**, **Port (optional)**, **Password** (masked with
  bullets), and **Private key (optional)** used only when "Use my ~/.ssh
  configuration" is off. A caption says the password is stored in the macOS
  Keychain and that Tab moves between fields.
- A **Reconnect on launch** checkbox (both tabs) for the server being added.
- Buttons **Cancel** and **Connect**. Return submits the active tab, Escape or
  a click on the backdrop cancels, Tab cycles the Credentials fields, ⌘V pastes
  (trimmed) into the active field. Text entry goes through the macOS text
  input system (IME/dead keys), with the usual caret editing.

**Submitting Quick Connect**
- Empty address → nothing happens.
- `sftp://` or `ssh://` followed by `[user@]host[:port]` (anything after the
  first "/" is ignored; a port is only taken if it is all digits): creates a
  saved SFTP server (display name = host) using key/agent authentication, or
  updates the "reconnect on launch" flag of an existing server with the same
  identity, saves the list, closes the dialog and connects.
- Any other address is mounted by macOS (NetFS). An address without a
  scheme gets `smb://` prepended. macOS shows its own sign-in dialog (and,
  when the address names no share, its list of shares) and mounts the share
  under `/Volumes`, where it then appears in the sidebar like any volume
  (spec 25). The first mounted share opens in the active tab of NotFinder,
  not in Finder. A share the address names that is mounted already opens
  the same way (the notice "“<name>” is connected already." only when it
  can't be found among the mounted volumes). An error shows the error toast
  "Couldn’t connect to “<name>”: <reason>"; cancelling does nothing. While it runs, a sticky
  notice reads "Connecting to “<name>”…" (spec 40 F34). The address is added
  to the Recent history (most recent first, no duplicates, at most 10 kept).
  The dialog closes right away.

**Submitting Credentials**
- Host is required (empty → nothing happens). Name defaults to the host.
  Port blank or invalid → default (22 / from ssh config).
- The server is saved as a password server. The password is written to the
  Keychain only if one was typed — editing a server and leaving Password empty
  keeps the stored one.
- When editing changed the server's identity (user, host or port), the old
  entry and its Keychain password are removed. A server with the same identity
  as an existing one replaces it.
- The dialog closes and NotFinder connects.

**Server identity**: `[user@]host[:port]` (port only when non-default). It is
the key for de-duplication, the Keychain entry and the connection socket.

---

## Saved servers and the sidebar [important]

**Behaviour**
- Saved SFTP servers appear in the sidebar's **SERVERS** section, after the
  mounted volumes and before the **Connect to Server…** row. Each row shows a
  network glyph and the server's name; the tooltip shows the name and
  `sftp://<identity>`. In the collapsed (icon-only) sidebar only the glyph
  shows.
- Click: connect (opens a new tab, see below).
- Right-click: **Connect**, **Edit…**, **Remove** (spec 21). Remove deletes
  the server and its Keychain password.
- **Editing** a password server opens the Credentials tab pre-filled (password
  left blank); editing a key/agent server opens Quick Connect pre-filled with
  `sftp://<identity>`. Submitting replaces the edited entry rather than adding
  a duplicate.
- Settings › General › **Connections** shows the "Use my ~/.ssh
  configuration" toggle (description: on = existing keys, config aliases and
  known_hosts, nothing stored; off = use the private-key path set per server),
  then every saved server (name and `sftp://identity`) with a **Remove**
  button, or a hint that servers are added from the sidebar's Connect to
  Server… with `sftp://user@host` or an ssh alias.
- Servers marked **Reconnect on launch** are connected automatically when the
  main window opens (each in its own new tab).

**Settings/persistence**
- Saved servers: JSON file in the app's support folder (name, host, user,
  port, key path, password-auth flag, reconnect-on-launch flag). Never
  contains passwords.
- Connect to Server history: JSON list in the support folder, max 10.
- Passwords: login Keychain, one generic-password item per server (service
  name identifying NotFinder SFTP, account = server identity). Written, read and
  deleted with the Security framework — never passed on a command line or
  written to disk.

---

## Authentication and connection management [important]

**Behaviour**
- Every remote operation runs the system `ssh`/`sftp` in non-interactive batch
  mode (it must fail fast instead of ever waiting on a terminal prompt) with:
  - a connect timeout of about 12 s;
  - host keys trusted on first use, but a *changed* host key is refused
    (OpenSSH "accept-new");
  - connection multiplexing through a per-server control socket, so repeated
    listings and transfers reuse one authenticated connection. Unix socket
    paths are limited to about 104 bytes, so the socket lives under a short
    path in `/tmp` named after a hash of the server identity.
- **Key / agent servers**: the multiplexed master is created on demand and
  kept alive about 2 minutes after the last use. If "Use my ~/.ssh
  configuration" is off and the server has a private-key path, only that key
  is offered.
- **Password servers**: before any operation NotFinder checks whether the
  server's master connection is alive. If not, it establishes one by running
  `sftp` with the password delivered non-interactively (an askpass helper
  forced on via the OpenSSH askpass environment variables, which reads the
  password from the Keychain or from an inherited pipe/environment of that one
  process only), with public-key auth disabled and a single password attempt,
  and keeps that master alive about 3 minutes. All other operations then reuse
  it without prompting. Password and keyboard-interactive servers both work
  this way.
- **Errors while connecting** map to clear messages:
  - no password stored → "No saved password — edit the server to set it."
  - authentication refused → check the username and password
  - host can't be resolved → host not found
  - no answer in time (about 25 s overall) → connection timed out
  - anything else → couldn't connect to the server
  - for other ssh/sftp failures: the last non-empty line of the tool's error
    output.

---

## Connecting and browsing [important]

**Behaviour**
- Connecting opens a **new tab** in the active pane immediately (labelled with
  the server's name, empty while loading), then asks the server for the login
  directory (the remote working directory) and starts there. If that can't be
  determined, it starts at `/`.
- If connecting fails, the placeholder tab is closed, the error toast shows
  "<server name>: <reason>", and the Connect to Server dialog reopens
  pre-filled for that server so the user can fix it and retry.
- Remote tabs behave like local ones for navigation: history (back/forward),
  path bar, breadcrumb, sorting, view modes, filter. The breadcrumb's root
  segment shows the server name instead of the boot disk name; the tab label is
  the server name at `/`, else the current folder's name.
- Listings are fetched in the background with sftp's long listing (including
  hidden entries); the list is empty while loading. Each line gives type, size
  and name (names may contain spaces; symlinks are shown under their own name
  without the "-> target" part, as files); `.` and `..` are skipped. Results
  are sorted like local folders. Hidden files follow NotFinder's "show hidden
  files" toggle. The listing's date is parsed when present (both the
  "month day time" and "month day year" forms); otherwise dates show as "--".
- A listing that arrives after the user navigated elsewhere is discarded.
- Listing errors clear the list and show the error toast.
- Remote tabs are not restored by session restore (only servers marked
  Reconnect on launch come back, starting at their home).
- The folder watcher and periodic re-polling don't apply to remote tabs;
  ⌘R reloads.

**Not available on remote tabs** (hidden or ignored): Copy/Cut/Paste files,
Duplicate, aliases, symlinks, Compress/Extract, Tags, Quick Actions, Services,
Quick Look, Share, Get Info, batch rename, the sidebar folder tree, the
toolbar's New Folder / Share / Trash buttons, folder size calculation, the
Information panel.

---

## Operations on a server [important]

**Behaviour**
- **Open a folder**: navigate into it.
- **Open a file**: download it to `~/Downloads` (free name, Finder-style
  numbering) in the background, then open the local copy with its default app.
  **Download to Downloads** does the same without opening. Failures:
  "Download failed: <reason>".
- **Rename** (inline, Return/F2/menu): renamed on the server; the listing
  reloads. Not undoable. Errors in the error toast.
- **Copy Path**: the remote absolute path as text.
- **Delete from Server** (context menu, ⌘⌫, forward delete): a confirmation
  that clearly says the item(s) will be deleted from the server permanently and
  can't be recovered (there is no Trash on the server). Deletes recursively
  through ssh. Not undoable.
- **New Folder / New File**: creates "untitled folder" / "untitled file" on the
  server (numbered " 2", " 3"… against the current listing, up to 999), then
  reloads and selects the new item (press Return to rename it).
- **Upload**: drop local files or folders onto the remote pane (into its
  current folder) or onto a remote folder row (into that folder). Each is
  uploaded with sftp, folders recursively, keeping its name. The listing
  reloads afterwards.
- **The Drop Stack** (spec 43) neither takes files from a server nor delivers to
  one; both are refused with a notice.
- All operations run in the background; a success clears any previous error
  toast and reloads the pane; a failure shows the error toast.
- Paths sent to `sftp`/`ssh` are quoted/escaped correctly so names with
  spaces, quotes, backslashes or leading dashes work (remote shell commands use
  single-quote escaping).

---

## Previews of remote files [nice]

**Behaviour**
- When the preview pane is on and a remote **image or PDF** is focused,
  NotFinder downloads a copy to a temporary cache folder (one file per remote
  path, named from a hash of the path plus the original name) and builds the
  preview from it with the normal preview pipeline (first PDF page for PDFs).
  The result is cached in memory under the remote path.
- Files larger than **40 MiB** are not downloaded; the preview shows the file
  icon instead. Download or render failures also fall back to the icon and are
  not retried until the cache is cleared.
- Other file types, and file information, are not available for remote files.

---

## Errors (summary) [important]

- One dismissible error toast (spec 14) shows the latest
  remote failure (connection, listing, transfer, rename, delete). It is cleared
  by the next successful remote operation or by its ✕.

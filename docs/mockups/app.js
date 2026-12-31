// The NotFinder window for mockups: every function returns HTML.
// See README.md for how to use it and drop-stack.html for an example.

const KINDS = {
  folder: "Directory", pdf: "PDF Document", jpg: "JPEG Image", png: "PNG Image", zip: "ZIP Archive",
  dmg: "DMG Archive", txt: "Text Document", md: "Text Document", csv: "CSV File", mov: "MOV Video", savedSearch: "Smart Folder",
};

const each = (list, html) => list.map(html).join("");
const classes = (...names) => names.filter(Boolean).join(" ");

/** One of the app's SVG icons (crates/notfinder/icons), in the text color. */
const glyph = (name, size = 16) =>
  `<span class="glyph">${GLYPHS[name].replace("<svg", `<svg width="${size}" height="${size}"`)}</span>`;

/** A macOS file icon: a KINDS key or a place from icons.swift. */
const icon = (name) => `<img src="build/icons/${name}.png">`;

/** Finder's tag colors (crates/notfinder/src/tags.rs). */
const TAG_COLORS = {
  red: "#ff3b30", orange: "#ff9500", yellow: "#ffcc00", green: "#34c759", blue: "#007aff", purple: "#af52de", gray: "#8e8e93",
};

/** A tag's dot in menus: its color, or an outline without one. */
const tagDot = (color) =>
  `<i class="${classes("tag-dot", !color && "hollow")}"${color ? ` style="background:${TAG_COLORS[color]}"` : ""}></i>`;

/** The dots beside a name: at most three, the newest tag's on the left and on top. */
function nameDots(tags) {
  const colors = tags.map((t) => t.color).filter(Boolean).reverse().slice(0, 3);
  return colors.length === 0 ? "" : `
    <div class="${classes("name-dots", colors.length > 1 && "several")}" style="width:${10 + 5 * (colors.length - 1)}px">
      ${each(colors, (c, i) => `<i style="left:${5 * i}px;z-index:${3 - i};background:${TAG_COLORS[c]}"></i>`)}
    </div>`;
}

/** A file or folder for `pane({ files })`. `tags`: [{ name, color }], the newest last. */
const file = (name, kind, date, size, tags = []) => ({ name, kind, date, size, tags });

/**
 * A pane in List view. `path`: the breadcrumb's folders. `selected`: file
 * names. Optional: `active` (accent line, only while split), `narrow` (no
 * Kind column, for split panes), `dropRow` (a folder's name) or `dropBody`
 * while files are dragged over it, `filter: false` hides the Filter pill,
 * `hovered` (a file name), `tagsColumn`: shows the Tags column after Name;
 * a function gets the file and returns the cell's HTML (nothing: as today).
 * Another view: `view` (its toolbar button) and `body` (HTML for the list's
 * place). `tools`: HTML at the end of the toolbar, `toolbar`: HTML instead of
 * all its buttons. `disabled`: greyed out toolbar buttons. `rows`: HTML for the
 * rows below the header, `strip`: HTML between the path bar and the header.
 * `parentRow: false` hides "..", as in Recents.
 */
function pane({
  tabs, tab = 0, path, files, selected = [], active, narrow, dropRow, dropBody, filter = true, hovered, tagsColumn,
  view = "view-list", body, tools = "", toolbar, disabled = [], rows, strip = "", parentRow = true,
}) {
  const tool = (name, state) => `<span class="${classes("tool", state, disabled.includes(name) && "disabled")}">${glyph(name)}</span>`;
  const tagNames = (f) => (f.name === ".." ? "" : f.tags.map((t) => t.name).join(", ") || "--");
  const tagsCell = (f) => (typeof tagsColumn === "function" && tagsColumn(f)) || `<div>${tagNames(f)}</div>`;
  const row = (f) => `
    <div class="${classes("row", selected.includes(f.name) && "selected", hovered === f.name && "hovered", dropRow === f.name && "drop-target")}">
      <div class="name">${icon(f.kind)}<span>${f.name}</span>${nameDots(f.tags)}</div>
      ${tagsColumn ? tagsCell(f) : ""}${narrow ? "" : `<div>${KINDS[f.kind]}</div>`}<div>${f.date}</div><div>${f.size}</div>
    </div>`;
  return `
    <div class="${classes("pane", active && "active", narrow && "narrow", tagsColumn && "with-tags")}">
      <div class="tabs">
        ${each(tabs, (t, i) => `<div class="${classes("tab", i === tab && "current")}">${t}<span class="close">✕</span></div>`)}
        <span class="new-tab">+</span>
      </div>
      <div class="path-bar">
        ${tool("chevron-left")}${tool("chevron-right")}${tool("arrow-up", "bright")}
        <div class="breadcrumb">${path.slice(0, -1).map((p) => `${p}<i>/</i>`).join("")}<b>${path.at(-1)}</b></div>
        ${toolbar ?? `${each(["new-folder", "share", "trash", "search"], (n) => tool(n))}
        ${each(narrow ? [view] : ["view-icons", "view-list", "view-columns", "view-gallery"], (n) => tool(n, n === view && "on"))}${tool("sort")}${tools}`}
      </div>
      ${strip}
      ${body ? "" : `<div class="columns"><span>Name</span>${tagsColumn ? "<span>Tags</span>" : ""}${narrow ? "" : "<span>Kind</span>"}<span>Date Modified</span><span>Size</span></div>`}
      <div class="${classes("listing", dropBody && "drop-target")}">
        ${body || (rows ?? each([...(parentRow ? [file("..", "folder", "", "")] : []), ...files], row))}
        ${filter ? `<div class="filter">${glyph("search", 11)}Filter</div>` : ""}
      </div>
    </div>`;
}

/** Two `narrow` panes side by side. */
const split = (left, right) => `${left}<div class="split-divider"></div>${right}`;

const sectionHeader = (title, { arrow = "▾", accessory = "" } = {}) =>
  `<div class="section-header"><span class="arrow">${arrow}</span>${title}${accessory}</div>`;

const GLYPH_PLACES = [["disk-usage", "Disk Usage"], ["clock", "Recents"], ["trash", "Trash"]];
const FOLDER_PLACES = ["Applications", "Desktop", "Documents", "Downloads", "Pictures"];

/**
 * The sidebar. `current`: the highlighted row. `drives`: below Macintosh HD. `servers`: network
 * drives and servers. `footer`: HTML pinned below the sections.
 */
function sidebar({ current, drives = [], servers = [], bookmarks = [], footer = "" } = {}) {
  const item = (image, label) =>
    `<div class="${classes("sidebar-item", label === current && "current")}">${image}${label}</div>`;
  return `
    <div class="sidebar">
      <div class="sections">
        <div class="collapse">«</div>
        ${sectionHeader("FAVORITES")}
        ${each(GLYPH_PLACES, ([g, label]) => item(glyph(g), label))}
        ${each(FOLDER_PLACES, (label) => item(icon(label.toLowerCase()), label))}
        ${sectionHeader("DEVICES")}${each(["Macintosh HD", ...drives], (label) => item(icon("hd"), label))}
        ${sectionHeader("BOOKMARKS", { accessory: '<span class="accessory">+</span>' })}
        ${each(bookmarks, (label) => item(icon("folder"), label))}
        ${sectionHeader("SERVERS")}${each(servers, (label) => item(glyph("network"), label))}${item('<span class="emoji">🌐</span>', "Connect to Server…")}
      </div>
      ${footer}
    </div>`;
}

/** The collapsed sidebar, with the same arguments. */
function rail({ current, bookmarks = [], footer = "" } = {}) {
  const item = (image, label) =>
    `<div class="${classes("rail-item", label === current && "current", label === "+" && "dim")}">${image}</div>`;
  return `
    <div class="rail">
      <span class="expand">»</span>
      ${each(GLYPH_PLACES, ([g, label]) => item(glyph(g), label))}
      ${each(FOLDER_PLACES, (label) => item(icon(label.toLowerCase()), label))}
      <hr>${item(icon("hd"), "Macintosh HD")}
      <hr>${item("+", "+")}${each(bookmarks, (label) => item(icon("folder"), label))}
      <hr>${item("🌐", "Connect to Server…")}
      ${footer}
    </div>`;
}

/**
 * The window. `side`: sidebar() or rail(). `below`: HTML between the panes
 * and the status bar. `statusExtra`: left of the status text. `toast`:
 * toast(). `over`: anything placed in window coordinates (menus, pointer).
 */
function appWindow({ title, side, panes, below = "", toast = "", status, statusExtra = "", over = "" }) {
  return `
    <div class="title-strip">
      <div class="traffic-lights">${each(["#ff5f57", "#febc2e", "#28c840"], (c) => `<i style="background:${c}"></i>`)}</div>
      ${title}
    </div>
    <div class="main">${side}<div class="canvas"><div class="panes">${panes}</div>${below}${toast}</div></div>
    <div class="status-bar"><span>F1 · Shortcuts</span><div class="right">${statusExtra}<span>${status}</span></div></div>
    ${over}`;
}

/** `primary` and `hovered` are the only states: button("Move here", "primary", "hovered"). */
const button = (label, ...states) => `<div class="${classes("button", ...states)}">${label}</div>`;

/** Entries: "-" (separator) or [label, hint, state]; state: "hovered", "disabled" or "destructive". `label` may be tagLabel(). */
const contextMenu = (x, y, entries) => `
  <div class="context-menu" style="left:${x}px;top:${y}px">
    ${each(entries, (e) => (e === "-" ? "<hr>" : `<div class="${e[2] || ""}">${e[0]}<span>${e[1] || ""}</span></div>`))}
  </div>`;

/** A row of the Tags menu: its mark ("✓"), dot and name. */
const tagLabel = (tag, mark = "") => `<b class="tag-label"><i class="mark">${mark}</i>${tagDot(tag.color)}${tag.name}</b>`;

const toast = (text, { error } = {}) => `
  <div class="${classes("toast", error && "error")}">
    <span class="mark">${error ? "⚠" : "↻"}</span><span>${text}</span><span class="close">✕</span>
  </div>`;

/** The mouse pointer, with its tip at x, y. */
const pointer = (x, y) => `
  <svg class="pointer" style="left:${x}px;top:${y}px" viewBox="0 0 17 24">
    <path d="M1 1v18.2l4.3-4.1 2.7 6.5 3-1.3-2.7-6.3h6z" fill="#000" stroke="#fff" stroke-width="1.3" stroke-linejoin="round"/>
  </svg>`;

/** The pointer dragging `count` files of one kind. */
const draggedFiles = (x, y, kind, count) => `
  <div class="dragged" style="left:${x - 24}px;top:${y - 24}px">
    ${each([...Array(count).keys()], (i) => `<img src="build/icons/${kind}.png" style="left:${i * 6}px;top:${i * 6}px">`)}
    <span class="count" style="left:${38 + count * 6}px">${count}</span>
  </div>${pointer(x, y)}`;

/** Shows the frame named by ?frame=, or all of them. `frames`: { name: () => appWindow(…) }. */
function show(frames) {
  const name = new URLSearchParams(location.search).get("frame");
  const html = (n) => `<div class="window" data-frame="${n}">${frames[n]()}</div>`;
  if (name === null) {
    document.body.className = "overview";
    document.body.innerHTML = each(Object.keys(frames), (n) => `<h2>${n}</h2>${html(n)}`);
  } else {
    document.body.innerHTML = frames[name] ? html(name) : `No frame “${name}”`;
  }
}

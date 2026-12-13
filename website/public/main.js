// NotFinder website: theme preview, filter demo, keymap toggle, copy
// buttons and the latest release. Everything degrades to static content.
(() => {
  "use strict";

  const $ = (sel, root = document) => root.querySelector(sel);
  const $$ = (sel, root = document) => [...root.querySelectorAll(sel)];
  const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

  /* Sticky nav border */
  const nav = $(".nav");
  const onScroll = () => nav.classList.toggle("scrolled", scrollY > 8);
  addEventListener("scroll", onScroll, { passive: true });
  onScroll();

  /* Themes: the app's 30 presets (crates/nf-theme/src/presets). Colors in
     order: background, sidebar, surface, hover, selected, border, strong
     border, text, muted text, dim text, accent. Kind h = hand-tuned
     selection, g = Explorer-blue selection, f = Finder blue with white text. */
  const THEMES = [
    ["NotFinder Dark", "h", "1e1e22 17171a 2f2f3a 2a2a30 33334a 303036 3a3a44 f0f0f4 8a8a92 6b6b73 7aa2f7"],
    ["Catppuccin Mocha", "h", "1e1e2e 181825 313244 2a2b3c 45475a 313244 45475a cdd6f4 a6adc8 6c7086 89b4fa"],
    ["Catppuccin Macchiato", "h", "24273a 1e2030 363a4f 2e3148 494d64 363a4f 494d64 cad3f5 a5adcb 6e738d 8aadf4"],
    ["Catppuccin Frappé", "h", "303446 292c3c 414559 3a3e52 51576d 414559 51576d c6d0f5 a5adce 737994 8caaee"],
    ["Catppuccin Latte", "h", "eff1f5 e6e9ef ccd0da dce0e8 bcc0cc ccd0da bcc0cc 4c4f69 6c6f85 9ca0b0 1e66f5"],
    ["Dracula", "g", "282a36 20212b 3c3f51 343646 4c4f66 383a4b 50546c f8f8f2 adada9 7c7c79 bd93f9"],
    ["Nord", "g", "2e3440 242933 454e60 3b4353 576279 404859 5c6880 e5e9f0 a0a3a8 727478 88c0d0"],
    ["Tokyo Night", "g", "1a1b26 14151e 272839 212331 313348 242535 34364c c0caf5 868dab 60657a 7aa2f7"],
    ["Gruvbox Dark", "g", "282828 202020 3c3c3c 343434 4c4c4c 383838 505050 ebdbb2 a4997c 756d59 fe8019"],
    ["One Dark", "g", "282c34 202329 3c424e 343943 4c5362 383d48 505868 abb2bf 777c85 55595f 61afef"],
    ["Solarized Dark", "g", "002b36 00222b 004051 003746 005166 003c4b 00566c 93a1a1 667070 495050 268bd2"],
    ["Monokai", "g", "272822 1f201b 3a3c33 32342c 4a4c40 36382f 4e5044 f8f8f2 adada9 7c7c79 a6e22e"],
    ["Everforest", "g", "2d353b 242a2f 434f58 3a444c 556470 3f4a52 5a6a76 d3c6aa 938a77 696355 a7c080"],
    ["Rosé Pine", "g", "191724 14121c 252236 201d2e 2f2b44 232032 322e48 e0def4 9c9baa 706f7a eb6f92"],
    ["Finder Dark", "f:0a5fd0", "1e1e1e 262626 333333 2f2f2f 3d3d3d 2c2c2c 404040 dfdfdf 9b9b9b 6f6f6f 3b9cf5"],
    ["Forest", "g", "10211a 0c1a14 183127 142a21 1e3e31 162e24 204234 d6f5e3 95ab9e 6b7a71 4ade80"],
    ["Crimson", "g", "211315 1a0f10 311c1f 2a181b 3e2427 2e1a1d 42262a f8dcdc ad9a9a 7c6e6e f87171"],
    ["Ocean", "g", "0e1a26 0b141e 152739 122131 1a3148 132435 1c344c d6ecff 95a5b2 6b767f 38bdf8"],
    ["Grape", "g", "1a1326 140f1e 271c39 211831 312448 241a35 34264c ece0f8 a59cad 76707c c084fc"],
    ["Amber", "g", "221a10 1b140c 332718 2c2114 40311e 2f2416 443420 f8ecd6 ada595 7c766b fbbf24"],
    ["Rose", "g", "241620 1c1119 362130 2e1c29 44293c 321e2c 482c40 f8dcee ad9aa6 7c6e77 f472b6"],
    ["Teal", "g", "0e201e 0b1918 15302d 122927 1a3c39 132c2a 1c403c d6f5f0 95aba8 6b7a78 2dd4bf"],
    ["Sunset", "g", "241712 1c120e 36221b 2e1d17 442b22 322019 482e24 fae5d8 afa097 7d726c fb7185"],
    ["Finder Light", "f:0064e1", "ffffff f0f0f0 e6e6e6 e8e8e8 dcdcdc e5e5e5 d1d1d1 1d1d1f 6e6e73 98989d 1f8ff0"],
    ["Solarized Light", "g", "fdf6e3 f0e9d7 e3ddcc ebe4d3 d4cebe ded8c7 cac4b5 586e75 819297 a3afb3 268bd2"],
    ["GitHub Light", "g", "ffffff f2f2f2 e5e5e5 ededed d6d6d6 e0e0e0 cccccc 24292f 5a5e63 86898c 0969da"],
    ["Rosé Pine Dawn", "g", "faf4ed ede7e1 e1dbd5 e8e2dc d2ccc7 dcd6d0 c8c3bd 575279 817d9a a29fb5 d7827e"],
    ["Mint", "g", "f0faf4 e4ede7 d8e1db dfe8e2 c9d2cc d3dcd6 c0c8c3 14532d 4e7e61 7da08b 16a34a"],
    ["Sky", "g", "eff6ff e3e9f2 d7dde5 dee4ed c8ced6 d2d8e0 bfc4cc 1e3a5f 566b87 8392a7 2563eb"],
    ["Lavender", "g", "f6f2fe e9e5f1 ddd9e4 e4e1ec cecbd5 d8d4df c4c1cb 4c3a66 786b8c 9c92aa 8b5cf6"],
  ];
  const VARS = ["bg", "side", "surface", "hover", "selected", "border", "strong", "text", "muted", "dim", "accent"];

  const isDark = (hex) => {
    const n = parseInt(hex, 16);
    const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255];
    return (0.299 * r + 0.587 * g + 0.114 * b) / 255 < 0.5;
  };

  const mock = $("[data-mock]");
  const swatchBox = $("[data-swatches]");
  const themeName = $("[data-theme-name]");
  if (mock && swatchBox) {
    const apply = (theme, button) => {
      const [name, kind, colorStr] = theme;
      const c = colorStr.split(" ");
      VARS.forEach((v, i) => mock.style.setProperty(`--m-${v}`, `#${c[i]}`));
      let row = `#${c[4]}`;
      let rowText = `#${c[7]}`;
      if (kind === "g") row = isDark(c[0]) ? "#264f78" : "#cce8ff";
      if (kind.startsWith("f:")) { row = `#${kind.slice(2)}`; rowText = "#ffffff"; }
      mock.style.setProperty("--m-row", row);
      mock.style.setProperty("--m-row-text", rowText);
      mock.setAttribute("aria-label", `Preview of NotFinder in the ${name} theme`);
      themeName.textContent = name;
      for (const b of swatchBox.children) b.setAttribute("aria-pressed", String(b === button));
    };
    for (const theme of THEMES) {
      const [name, , colorStr] = theme;
      const c = colorStr.split(" ");
      const b = document.createElement("button");
      b.type = "button";
      b.className = "swatch";
      b.title = name;
      b.setAttribute("aria-label", name);
      b.setAttribute("aria-pressed", "false");
      b.style.setProperty("--sw-bg", `linear-gradient(135deg, #${c[0]} 55%, #${c[1]} 55%)`);
      b.style.setProperty("--sw-accent", `#${c[10]}`);
      b.addEventListener("click", () => apply(theme, b));
      swatchBox.append(b);
    }
    // Start where the app starts with "Match macOS appearance" on: GitHub
    // Light on a light Mac, NotFinder Dark on a dark one.
    const startName = matchMedia("(prefers-color-scheme: dark)").matches ? "NotFinder Dark" : "GitHub Light";
    const start = Math.max(0, THEMES.findIndex(([name]) => name === startName));
    apply(THEMES[start], swatchBox.children[start]);
    // Flush the first palette without a transition, then animate later picks.
    void mock.offsetWidth;
    mock.classList.add("ready");
  }

  /* Filter demo */
  const demo = $("[data-filter-demo]");
  if (demo) {
    const queryEl = $("[data-query]", demo);
    const countEl = $("[data-count]", demo);
    const rows = $$("[data-list] li", demo);
    const chips = $$(".chips button", demo);
    const UNITS = { b: 1, kb: 1e3, mb: 1e6, gb: 1e9 };

    const matches = (li, q) => {
      const d = li.dataset;
      const m = q.match(/^(\w+):(.*)$/);
      if (!m) {
        // Plain text: fuzzy subsequence match on the name.
        const name = li.textContent.toLowerCase();
        let i = 0;
        for (const ch of q.toLowerCase()) {
          i = name.indexOf(ch, i);
          if (i < 0) return false;
          i++;
        }
        return true;
      }
      const [, key, val] = m;
      switch (key) {
        case "kind": return d.kind === val;
        case "ext": return d.ext === val;
        case "content": return (d.content || "").includes(val);
        case "date": return Number(d.age) <= parseInt(val, 10);
        case "size": {
          const s = val.match(/^([<>])(\d+(?:\.\d+)?)(b|kb|mb|gb)$/i);
          if (!s) return true;
          const bytes = parseFloat(s[2]) * UNITS[s[3].toLowerCase()];
          return s[1] === ">" ? Number(d.bytes) > bytes : Number(d.bytes) < bytes;
        }
        default: return true;
      }
    };

    const input = queryEl;
    const clearBtn = $("[data-clear]", demo);

    const filter = (q) => {
      let hits = 0;
      for (const li of rows) {
        const hit = q ? matches(li, q) : true;
        li.classList.toggle("miss", !hit);
        li.classList.toggle("hit", Boolean(q) && hit);
        if (hit) hits++;
      }
      countEl.textContent = q ? `${hits} of ${rows.length}` : `${rows.length} items`;
      for (const c of chips) c.setAttribute("aria-pressed", String(c.dataset.q === q));
    };

    // The demo types by itself once, then hands over. Anything the visitor
    // does stops it, and only their own changes are announced.
    let auto = !reducedMotion;
    let visible = false;
    const show = (q) => {
      input.value = q;
      clearBtn.hidden = !q;
      filter(q);
    };
    const takeOver = () => {
      auto = false;
      countEl.setAttribute("aria-live", "polite");
    };

    input.addEventListener("input", () => { takeOver(); clearBtn.hidden = !input.value; filter(input.value.trim()); });
    input.addEventListener("focus", takeOver);
    demo.addEventListener("pointerdown", takeOver);
    clearBtn.addEventListener("click", () => { takeOver(); show(""); input.focus(); });
    chips.forEach((c) => c.addEventListener("click", () => {
      takeOver();
      // A second click on the pressed chip lets go of it.
      show(c.getAttribute("aria-pressed") === "true" ? "" : c.dataset.q);
    }));

    const cycle = [...chips.map((c) => c.dataset.q), "report"];
    const run = async () => {
      for (const q of cycle) {
        while (auto && !visible) await sleep(400);
        if (!auto) return;
        filter("");
        for (let n = 1; n <= q.length && auto; n++) {
          input.value = q.slice(0, n);
          await sleep(65 + Math.random() * 50);
        }
        if (!auto) return;
        filter(q);
        await sleep(2400);
        for (let n = q.length; n >= 0 && auto; n--) {
          input.value = q.slice(0, n);
          await sleep(28);
        }
        await sleep(250);
      }
      if (auto) show("kind:image");
    };

    show("kind:image");
    if (auto && "IntersectionObserver" in window) {
      new IntersectionObserver(([e]) => { visible = e.isIntersecting; }).observe(demo);
      show("");
      run();
    }
  }

  /* Terminal bar demo: a pretend shell over a pretend home folder that
     behaves like the app's bar (spec 16): the prompt names the open folder,
     cd moves the list, opening a folder moves the prompt, Tab completes,
     ↑ / ↓ recall. It plays a short session once, then hands over. */
  const term = $("[data-term]");
  if (term) {
    const HOME = "/Users/you";
    const REPO = `${HOME}/Code/notfinder`;
    // Folders are objects, files are their kind.
    const tree = { Users: { you: {
      Code: {
        notfinder: {
          crates: { "nf-core": {}, "nf-theme": {}, notfinder: {} },
          docs: { "ARCHITECTURE.md": "Markdown", specs: {} },
          website: { public: { "index.html": "HTML", "main.js": "JavaScript", "styles.css": "CSS" }, "README.md": "Markdown", "wrangler.jsonc": "JSON" },
          "Cargo.toml": "TOML",
          "README.md": "Markdown",
        },
        playground: { "main.rs": "Rust" },
      },
      Documents: { "Roadmap.md": "Markdown", "budget-2026.csv": "CSV" },
      Downloads: { "NotFinder.dmg": "Disk Image", "screenshot.png": "PNG Image" },
    } } };
    const KINDS = { md: "Markdown", rs: "Rust", js: "JavaScript", ts: "TypeScript", json: "JSON", toml: "TOML", txt: "Text", html: "HTML", css: "CSS", py: "Python", sh: "Shell Script" };
    // The names the app's Tab completion offers for the first word.
    const COMMANDS = ["cd", "ls", "clear", "mkdir", "rm", "cp", "mv", "open", "cat", "grep", "git"];

    const pathEl = $("[data-term-path]", term);
    const nameEl = $("[data-term-name]", term);
    const listEl = $("[data-term-list]", term);
    const countEl = $("[data-term-count]", term);
    const selEl = $("[data-term-sel]", term);
    const bar = $("[data-term-bar]", term);
    const scrollEl = $("[data-term-scroll]", term);
    const input = $("[data-term-input]", term);
    const runEl = $("[data-term-run]", term);
    const hint = $("[data-term-hint]");
    const sideButtons = $$("[data-go]", term);

    const isDir = (n) => typeof n === "object";
    const has = (dir, name) => Object.prototype.hasOwnProperty.call(dir, name);
    const lookup = (path) => {
      let n = tree;
      for (const part of path.split("/").filter(Boolean)) {
        if (!isDir(n) || !has(n, part)) return undefined;
        n = n[part];
      }
      return n;
    };
    // Like the app's cd: ~ and ~/x, absolute or relative, . and .. textually.
    const resolve = (base, arg) => {
      const p = arg === "~" ? HOME : arg.startsWith("~/") ? HOME + arg.slice(1) : arg.startsWith("/") ? arg : `${base}/${arg}`;
      const out = [];
      for (const part of p.split("/")) {
        if (!part || part === ".") continue;
        if (part === "..") out.pop(); else out.push(part);
      }
      return `/${out.join("/")}`;
    };
    const parentOf = (path) => path.slice(0, path.lastIndexOf("/")) || "/";
    const baseOf = (path) => path.slice(path.lastIndexOf("/") + 1);
    const titleOf = (path) => (path === "/" ? "Macintosh HD" : baseOf(path));
    const relative = (from, to) => {
      const a = from.split("/").filter(Boolean), b = to.split("/").filter(Boolean);
      let i = 0;
      while (i < a.length && i < b.length && a[i] === b[i]) i++;
      return [...a.slice(i).map(() => ".."), ...b.slice(i)].join("/");
    };

    let cwd = `${REPO}/website`;
    let lines = $$("div", scrollEl).map((d) => d.textContent);
    let selected = null;
    let fresh = null;
    let running = null;
    const history = [];
    let historyPos = null;
    const untracked = [];

    const render = () => {
      pathEl.textContent = cwd;
      nameEl.textContent = `${titleOf(cwd)} ❯`;
      for (const b of sideButtons) b.classList.toggle("on", b.dataset.go === cwd);
      const dir = lookup(cwd);
      const names = Object.keys(dir).sort((a, b) =>
        isDir(dir[b]) - isDir(dir[a]) || a.localeCompare(b, "en", { sensitivity: "base" }));
      listEl.replaceChildren(...names.map((name) => {
        const li = document.createElement("li");
        li.className = "mock-row";
        li.classList.toggle("sel", name === selected);
        li.classList.toggle("fresh", name === fresh);
        li.dataset.name = name;
        const label = document.createElement("span");
        const icon = document.createElement("i");
        if (isDir(dir[name])) icon.className = "d";
        label.append(icon, name);
        const kind = document.createElement("span");
        kind.textContent = isDir(dir[name]) ? "Folder" : dir[name];
        li.append(label, kind);
        return li;
      }));
      countEl.textContent = `${names.length} ${names.length === 1 ? "item" : "items"}`;
      selEl.textContent = selected ? `1 of ${names.length} selected` : "";
      fresh = null;
    };
    const drawLines = () => {
      scrollEl.replaceChildren(...lines.map((text) => {
        const d = document.createElement("div");
        d.textContent = text;
        return d;
      }));
      scrollEl.scrollTop = scrollEl.scrollHeight;
    };
    const print = (...more) => {
      lines.push(...more);
      if (lines.length > 400) lines = lines.slice(-400);
      drawLines();
    };
    const go = (path) => {
      cwd = path;
      selected = null;
      listEl.scrollTop = 0;
      render();
    };

    // Everything but cd and clear: what a real shell would print here.
    const exec = (text) => {
      const [cmd, ...args] = text.split(/\s+/);
      const operands = args.filter((a) => !a.startsWith("-"));
      switch (cmd) {
        case "pwd": return [cwd];
        case "echo": return [args.join(" ")];
        case "ls": {
          const arg = operands[0];
          const n = lookup(arg ? resolve(cwd, arg) : cwd);
          if (n === undefined) return [`ls: ${arg}: No such file or directory`];
          return isDir(n) ? Object.keys(n).sort() : [arg];
        }
        case "mkdir":
        case "touch": {
          if (!operands.length) return [`usage: ${cmd} ${cmd === "mkdir" ? "directory" : "file"} ...`];
          const out = [];
          for (const arg of operands) {
            const path = resolve(cwd, arg);
            const parent = lookup(parentOf(path));
            const name = baseOf(path);
            if (!name || !isDir(parent)) { out.push(`${cmd}: ${arg}: No such file or directory`); continue; }
            if (has(parent, name)) { if (cmd === "mkdir") out.push(`mkdir: ${arg}: File exists`); continue; }
            const ext = name.includes(".") ? name.split(".").pop().toLowerCase() : "";
            parent[name] = cmd === "mkdir" ? {} : (has(KINDS, ext) && KINDS[ext]) || "Document";
            if (cmd === "touch" && path.startsWith(`${REPO}/`)) untracked.push(path);
            if (parentOf(path) === cwd) fresh = name;
          }
          return out;
        }
        case "git":
          if (args[0] === "status") {
            if (cwd !== REPO && !cwd.startsWith(`${REPO}/`)) return ["fatal: not a git repository (or any of the parent directories): .git"];
            if (!untracked.length) return ["On branch main", "nothing to commit, working tree clean"];
            return ["On branch main", "Untracked files:", ...untracked.map((p) => `\t${relative(cwd, p)}`), "",
              "nothing added to commit but untracked files present"];
          }
          break;
        default:
      }
      return ["The demo knows cd, ls, pwd, mkdir, touch, echo, git status and clear.",
        `In NotFinder, “${text}” runs in your login shell.`];
    };

    const finish = () => {
      runEl.hidden = true;
      running = null;
    };
    const submit = () => {
      if (running) return;
      const text = input.value.trim();
      if (!text) return;
      input.value = "";
      const i = history.indexOf(text);
      if (i >= 0) history.splice(i, 1);
      history.push(text);
      historyPos = null;
      print(`${titleOf(cwd)} ❯ ${text}`);
      if (text === "clear") { lines = []; drawLines(); return; }
      const cd = text.match(/^cd(?:\s+(.*))?$/);
      if (cd) {
        const arg = (cd[1] || "").trim();
        if (!arg) return;
        const path = resolve(cwd, arg);
        if (isDir(lookup(path))) go(path);
        else print(`cd: no such directory: ${arg}`);
        return;
      }
      // Commands run in the background; the list re-reads when they finish.
      runEl.hidden = false;
      running = setTimeout(() => {
        finish();
        const out = exec(text);
        if (out.length) print(...out);
        render();
      }, 380);
    };
    const cancel = () => {
      clearTimeout(running);
      finish();
    };

    // Tab: complete the last word against the folder it names, and the
    // command names for the first word; several hits are listed.
    const complete = () => {
      const value = input.value;
      const cut = value.lastIndexOf(" ") + 1;
      const word = value.slice(cut);
      const slash = word.lastIndexOf("/");
      const folderPart = word.slice(0, slash + 1);
      const partial = word.slice(slash + 1).toLowerCase();
      const dir = lookup(folderPart ? resolve(cwd, folderPart) : cwd);
      if (!isDir(dir)) return;
      const hits = Object.keys(dir).filter((n) => n.toLowerCase().startsWith(partial))
        .map((n) => ({ name: n, dir: isDir(dir[n]) }));
      if (!value.slice(0, cut).trim() && slash < 0) {
        for (const c of COMMANDS) if (c.startsWith(partial) && !hits.some((h) => h.name === c)) hits.push({ name: c, dir: false });
      }
      if (!hits.length) return;
      const head = value.slice(0, cut) + folderPart;
      if (hits.length === 1) {
        input.value = head + hits[0].name + (hits[0].dir ? "/" : "");
        return;
      }
      let prefix = hits[0].name;
      for (const { name } of hits) {
        let n = 0;
        while (n < prefix.length && n < name.length && prefix[n].toLowerCase() === name[n].toLowerCase()) n++;
        prefix = prefix.slice(0, n);
      }
      if (prefix.length > partial.length) input.value = head + prefix;
      print(hits.slice(0, 40).map((h) => h.name).join("    "));
    };
    const recall = (older) => {
      if (!history.length) return;
      const last = history.length - 1;
      if (historyPos === null) historyPos = older ? last : null;
      else if (older) historyPos = Math.max(0, historyPos - 1);
      else historyPos = historyPos >= last ? null : historyPos + 1;
      input.value = historyPos === null ? "" : history[historyPos];
    };

    // The demo plays by itself once; anything the visitor does stops it.
    let auto = !reducedMotion && "IntersectionObserver" in window;
    let visible = false;
    const takeOver = () => {
      if (auto) {
        auto = false;
        if (!running) input.value = "";
        bar.classList.remove("active");
      }
      scrollEl.setAttribute("aria-live", "polite");
    };

    input.addEventListener("keydown", (e) => {
      const plain = !e.metaKey && !e.ctrlKey && !e.altKey && !e.shiftKey;
      if (e.key === "Enter") submit();
      // Tab on an empty prompt moves on, so the keyboard can leave the demo.
      else if (e.key === "Tab" && plain && input.value) complete();
      else if (e.key === "ArrowUp" && plain) recall(true);
      else if (e.key === "ArrowDown" && plain) recall(false);
      else if (e.key === "c" && e.ctrlKey && !e.metaKey && running) cancel();
      else if (e.key === "Escape") { if (running) cancel(); else input.blur(); }
      else return;
      e.preventDefault();
    });
    input.addEventListener("input", () => { historyPos = null; });
    input.addEventListener("focus", takeOver);
    term.addEventListener("pointerdown", takeOver);
    // Clicking anywhere on the bar gives it the keyboard, as in the app.
    bar.addEventListener("click", () => { if (!getSelection().toString()) input.focus(); });
    for (const b of sideButtons) b.addEventListener("click", () => go(b.dataset.go));
    listEl.addEventListener("click", (e) => {
      const row = e.target.closest("li");
      selected = row ? row.dataset.name : null;
      for (const li of listEl.children) li.classList.toggle("sel", li === row);
      selEl.textContent = row ? `1 of ${listEl.children.length} selected` : "";
    });
    listEl.addEventListener("dblclick", (e) => {
      const row = e.target.closest("li");
      const path = row && resolve(cwd, row.dataset.name);
      if (path && isDir(lookup(path))) go(path);
    });

    const typeOut = async (text) => {
      for (let n = 1; n <= text.length; n++) {
        if (!auto) return false;
        input.value = text.slice(0, n);
        await sleep(70 + Math.random() * 55);
      }
      return auto;
    };
    // Wait, and keep waiting while the demo is scrolled out of view.
    const pause = async (ms) => {
      await sleep(ms);
      while (auto && !visible) await sleep(300);
      return auto;
    };
    const play = async () => {
      if (!(await pause(700))) return;
      bar.classList.add("active");
      if (!(await typeOut("git status")) || !(await pause(420))) return;
      submit();
      if (!(await pause(1700)) || !(await typeOut("cd web")) || !(await pause(650))) return;
      complete();
      if (!(await pause(800))) return;
      submit();
      if (!(await pause(1500)) || !(await typeOut("mkdir drafts")) || !(await pause(420))) return;
      submit();
      await sleep(900);
      if (auto) {
        auto = false;
        bar.classList.remove("active");
        scrollEl.setAttribute("aria-live", "polite");
      }
    };

    hint.hidden = false;
    if (auto) {
      cwd = REPO;
      lines = [];
      drawLines();
      new IntersectionObserver(([e]) => { visible = e.isIntersecting; }, { threshold: 0.5 }).observe(term);
      play();
    }
    render();
  }

  /* Keymap preset toggle: mark the rows that differ between the presets. */
  const keys = $("[data-keys]");
  const presets = $$("[data-preset]");
  const diffNote = $("[data-diff-note]");
  if (keys) {
    const rows = $$(".key-row", keys);
    for (const row of rows) {
      const mac = $("[data-mac]", row), win = $("[data-win]", row);
      if (mac && win && mac.innerHTML.trim() !== win.innerHTML.trim()) row.classList.add("differs");
    }
    const differ = $$(".key-row.differs", keys).length;
    presets.forEach((btn) => btn.addEventListener("click", () => {
      const win = btn.dataset.preset === "win";
      keys.classList.toggle("win", win);
      presets.forEach((b) => b.setAttribute("aria-pressed", String(b === btn)));
      if (diffNote) diffNote.textContent = win ? `${differ} of ${rows.length} shortcuts differ from macOS (marked).` : "";
    }));
  }

  /* After a download starts, say what comes next. */
  for (const link of $$('a[href$="/NotFinder.dmg"]')) {
    link.addEventListener("click", () => {
      const note = link.closest("[data-dl]")?.querySelector("[data-dl-note]");
      if (note) note.hidden = false;
    });
  }

  /* Copy buttons */
  for (const btn of $$("[data-copy]")) {
    btn.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(btn.dataset.copy);
        const use = $("use", btn);
        btn.classList.add("done");
        use.setAttribute("href", "#i-check");
        setTimeout(() => { btn.classList.remove("done"); use.setAttribute("href", "#i-copy"); }, 1600);
      } catch { /* clipboard blocked: nothing to do */ }
    });
  }

  /* Latest release: version and download size */
  fetch("https://api.github.com/repos/PendelinP/NotFinder/releases/latest", { headers: { Accept: "application/vnd.github+json" } })
    .then((r) => (r.ok ? r.json() : Promise.reject()))
    .then((rel) => {
      if (rel.tag_name) $$("[data-version]").forEach((el) => { el.textContent = rel.tag_name; });
      const dmg = (rel.assets || []).find((a) => a.name === "NotFinder.dmg");
      if (dmg) $$("[data-size]").forEach((el) => { el.textContent = `${Math.round(dmg.size / 1e6)} MB`; });
    })
    .catch(() => { /* keep the built-in fallback */ });
})();

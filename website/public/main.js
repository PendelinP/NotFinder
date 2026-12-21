// NotFinder website: theme preview, filter demo, keymap toggle, copy
// buttons and the latest release. Everything degrades to static content.
(() => {
  "use strict";

  const $ = (sel, root = document) => root.querySelector(sel);
  const $$ = (sel, root = document) => [...root.querySelectorAll(sel)];
  const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const de = document.documentElement.lang === "de"; // /de/ is generated from index.html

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
      mock.setAttribute("aria-label", de ? `Vorschau von NotFinder im Theme ${name}` : `Preview of NotFinder in the ${name} theme`);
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
      countEl.textContent = q ? `${hits} ${de ? "von" : "of"} ${rows.length}` : `${rows.length} ${de ? "Dateien" : "items"}`;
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
      if (diffNote) diffNote.textContent = !win ? "" : de ? `${differ} von ${rows.length} Kürzeln weichen von macOS ab (markiert).` : `${differ} of ${rows.length} shortcuts differ from macOS (marked).`;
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

#!/usr/bin/env python3
"""Build the NotFinder blog, in English and German.

Turns the Markdown posts in website/blog/posts/ (English) and
website/blog/posts/de/ (German) into static pages under website/public/blog/
and website/public/de/blog/, and writes each language's blog index and RSS
feed, the German homepage website/public/de/index.html (from index.html and
website/i18n/de.py) and website/public/sitemap.xml. The website itself stays plain HTML:
this script only runs when a post is published (by .github/workflows/blog.yml,
or by hand).

A post is published once its date has come (Europe/Vienna) and it has no open
`<!-- ASK: ... -->` marker. A German post names its English original with
`en: <slug>`; the two pages then link to each other (hreflang and the language
switch). See website/README.md for the post format.

    python3 website/blog/build.py                    # publish what is due today
    python3 website/blog/build.py --today 2027-01-05 # pretend it's that day
    python3 website/blog/build.py --preview DIR      # every post, drafts and
                                                     # open questions shown, into
                                                     # a copy of the site in DIR

Needs the `markdown` package: pip install markdown==3.9
Exit status 2 means a post is due but still has an open ASK marker.
"""

from __future__ import annotations

import argparse
import datetime as dt
import email.utils
import html
import json
import re
import shutil
import struct
import sys
from dataclasses import dataclass, field
from pathlib import Path
from string import Template
from zoneinfo import ZoneInfo

try:
    import markdown
except ImportError:  # pragma: no cover
    sys.exit("build.py needs the markdown package: pip install markdown==3.9")

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "i18n"))
import de as home_de  # noqa: E402  (website/i18n/de.py: the German homepage)

SITE = "https://notfinder.app"
TZ = ZoneInfo("Europe/Vienna")
HERE = Path(__file__).resolve().parent
TEMPLATES = HERE / "templates"
PUBLIC = HERE.parent / "public"

AUTHOR = {
    "name": "Philipp Pendelin",
    "url": "https://github.com/PendelinP",
    "image": "/img/philipp-pendelin.jpg",
}
DEFAULT_IMAGE = ("/img/og-image.png", 1200, 630)
WORDS_PER_MINUTE = 220
REQUIRED = ("title", "description", "date")
OPTIONAL = ("updated", "image", "related", "en")
ASK = re.compile(r"<!--\s*ASK:(.*?)-->", re.S)
FILENAME = re.compile(r"^(\d{4}-\d{2}-\d{2})-([a-z0-9]+(?:-[a-z0-9]+)*)\.md$")


@dataclass(frozen=True, eq=False)
class Lang:
    code: str
    prefix: str  # "" or "/de": where the language lives on the site
    posts: Path
    locale: str
    months: tuple[str, ...]
    s: dict  # interface strings

    def human(self, date: dt.date) -> str:
        if self.code == "de":
            return f"{date.day}. {self.months[date.month - 1]} {date.year}"
        return f"{self.months[date.month - 1]} {date.day}, {date.year}"

    @property
    def blog_url(self) -> str:
        return f"{self.prefix}/blog/"


EN = Lang(
    code="en",
    prefix="",
    posts=HERE / "posts",
    locale="en_US",
    months=("January", "February", "March", "April", "May", "June", "July",
            "August", "September", "October", "November", "December"),
    s={
        "blog_title": "NotFinder Blog",
        "blog_description": (
            "Moving from Windows to the Mac, getting more out of your files, and "
            "what's new in NotFinder. Written by Philipp Pendelin, who builds it."
        ),
        "bio": (
            "Software architect, and a developer for more than 20 years, almost "
            "all of them on Windows. Builds NotFinder because he never got along "
            "with Finder."
        ),
        "skip": "Skip to content",
        "nav_aria": "Main",
        "footer_aria": "Footer",
        "home_label": "NotFinder home",
        "nav_windows": "Windows switchers",
        "nav_terminal": "Terminal",
        "nav_disk": "Disk Usage",
        "nav_features": "Features",
        "nav_themes": "Themes",
        "nav_community": "Community",
        "github_label": "Star NotFinder on GitHub",
        "star": "Star",
        "download": "Download",
        "footer_releases": "Releases",
        "footer_contributing": "Contributing",
        "footer_license": "MIT License",
        "legal": "NotFinder is an independent project and isn't affiliated with or "
                 "endorsed by Apple Inc. Finder and macOS are trademarks of Apple Inc.",
        "media_owner": "Media owner under § 25 MedienG (Austrian Media Act): "
                       "Philipp Pendelin, Enns, Austria",
        "switch_short": "DE",
        "switch_label": "Deutsch",
        "back": "← Blog",
        "min_read": "{n} min read",
        "updated": "Updated",
        "more": "More from the blog",
        "cta_aria": "Download NotFinder",
        "cta_title": "NotFinder is free and open source",
        "cta_text": "A file manager for macOS with tabs, split panes, a folder tree and "
                    "real cut and paste. For macOS 12 or later, on Apple silicon and Intel.",
        "cta_button": "Download for macOS",
        "index_title": "Blog · NotFinder",
        "index_h1": "Blog",
        "rss": "RSS feed",
    },
)

DE = Lang(
    code="de",
    prefix="/de",
    posts=HERE / "posts" / "de",
    locale="de_DE",
    months=("Januar", "Februar", "März", "April", "Mai", "Juni", "Juli",
            "August", "September", "Oktober", "November", "Dezember"),
    s={
        "blog_title": "NotFinder-Blog",
        "blog_description": (
            "Vom Windows-PC auf den Mac umsteigen, mehr aus deinen Dateien "
            "herausholen, und was es Neues in NotFinder gibt. Geschrieben von "
            "Philipp Pendelin, der NotFinder baut."
        ),
        "bio": (
            "Softwarearchitekt und seit über 20 Jahren Entwickler, fast immer unter "
            "Windows. Baut NotFinder, weil er mit dem Finder nie warm geworden ist."
        ),
        "skip": "Zum Inhalt springen",
        "nav_aria": "Hauptnavigation",
        "footer_aria": "Fußzeile",
        "home_label": "NotFinder-Startseite",
        "nav_windows": "Windows-Umsteiger",
        "nav_terminal": "Terminal",
        "nav_disk": "Disk Usage",
        "nav_features": "Funktionen",
        "nav_themes": "Themes",
        "nav_community": "Community",
        "github_label": "NotFinder auf GitHub einen Star geben",
        "star": "Star",
        "download": "Download",
        "footer_releases": "Releases",
        "footer_contributing": "Mitmachen",
        "footer_license": "MIT-Lizenz",
        "legal": "NotFinder ist ein unabhängiges Projekt und steht in keiner Verbindung "
                 "zu Apple Inc. Finder und macOS sind Marken von Apple Inc.",
        "media_owner": "Medieninhaber nach § 25 MedienG: Philipp Pendelin, Enns, Österreich",
        "switch_short": "EN",
        "switch_label": "English",
        "back": "← Blog",
        "min_read": "{n} Min. Lesezeit",
        "updated": "Aktualisiert",
        "more": "Mehr aus dem Blog",
        "cta_aria": "NotFinder herunterladen",
        "cta_title": "NotFinder ist kostenlos und Open Source",
        "cta_text": "Ein Dateimanager für macOS mit Tabs, geteilter Ansicht, Ordnerbaum und "
                    "echtem Ausschneiden und Einfügen. Für macOS 12 oder neuer, auf Apple "
                    "Silicon und Intel. Die App spricht Deutsch und Englisch.",
        "cta_button": "Für macOS herunterladen",
        "index_title": "Blog · NotFinder",
        "index_h1": "Blog",
        "rss": "RSS-Feed",
    },
)

LANGS = (EN, DE)


@dataclass
class Post:
    lang: Lang
    path: Path
    slug: str
    title: str
    description: str
    date: dt.date
    updated: dt.date | None
    image: str | None
    related: list[str]
    en: str | None
    source: str
    questions: list[str]
    body: str = ""
    minutes: int = 1
    translation: Post | None = None
    warnings: list[str] = field(default_factory=list)

    @property
    def url(self) -> str:
        return f"{self.lang.prefix}/blog/{self.slug}/"

    @property
    def modified(self) -> dt.date:
        return self.updated or self.date

    @property
    def name(self) -> str:
        return str(self.path.relative_to(HERE / "posts"))


class BuildError(Exception):
    pass


# --- Reading posts ---------------------------------------------------------


def read_post(path: Path, lang: Lang) -> Post:
    name = path.relative_to(HERE / "posts")
    m = FILENAME.match(path.name)
    if not m:
        raise BuildError(f"{name}: name it YYYY-MM-DD-slug.md (lowercase, dashes)")
    text = path.read_text(encoding="utf-8")
    if not text.startswith("---\n"):
        raise BuildError(f"{name}: starts without a --- front matter block")
    head, sep, source = text[4:].partition("\n---\n")
    if not sep:
        raise BuildError(f"{name}: front matter is not closed with ---")
    meta: dict[str, str] = {}
    for line in head.splitlines():
        if not line.strip():
            continue
        key, colon, value = line.partition(":")
        key = key.strip()
        if not colon or key not in REQUIRED + OPTIONAL:
            raise BuildError(f"{name}: unknown front matter line {line!r}")
        meta[key] = value.strip()
    for key in REQUIRED:
        if not meta.get(key):
            raise BuildError(f"{name}: front matter needs {key}:")
    if (lang is DE) != bool(meta.get("en")):
        raise BuildError(f"{name}: German posts need en: <english slug>; English posts can't have it")
    date = parse_date(meta["date"], name)
    if m.group(1) != meta["date"]:
        raise BuildError(f"{name}: the file name's date differs from date: {meta['date']}")
    post = Post(
        lang=lang,
        path=path,
        slug=m.group(2),
        title=meta["title"],
        description=meta["description"],
        date=date,
        updated=parse_date(meta["updated"], name) if meta.get("updated") else None,
        image=meta.get("image") or None,
        related=[s.strip() for s in meta.get("related", "").split(",") if s.strip()],
        en=meta.get("en") or None,
        source=source,
        questions=[q.strip() for q in ASK.findall(source)],
    )
    if len(post.title) > 70:
        post.warnings.append(f"title is {len(post.title)} characters; search results show about 60")
    if not 70 <= len(post.description) <= 165:
        post.warnings.append(
            f"description is {len(post.description)} characters; aim for 70 to 160"
        )
    return post


def parse_date(value: str, where: object) -> dt.date:
    try:
        return dt.date.fromisoformat(value)
    except ValueError:
        raise BuildError(f"{where}: {value!r} is not a YYYY-MM-DD date") from None


# --- Markdown to HTML ------------------------------------------------------

FENCE = re.compile(r"(^```.*?^```[ \t]*$)", re.S | re.M)
KBD = re.compile(r"\[\[([^\[\]\n]{1,24})\]\]")
IMG_P = re.compile(r'<p><img alt="([^"]*)" src="([^"]+)"(?: title="([^"]*)")? ?/?></p>')


def render_markdown(post: Post, preview: bool) -> str:
    parts = FENCE.split(post.source)
    for i in range(0, len(parts), 2):  # even parts are outside code fences
        parts[i] = KBD.sub(r"<kbd>\1</kbd>", parts[i])
        if preview:
            parts[i] = ASK.sub(
                lambda m: f'\n\n<aside class="ask">Open question: {html.escape(m.group(1).strip())}</aside>\n\n',
                parts[i],
            )
    source = "".join(parts)
    md = markdown.Markdown(
        extensions=["tables", "fenced_code", "smarty", "toc"],
        extension_configs={"toc": {"toc_depth": "2-3"}, "smarty": {"smart_dashes": False}},
        output_format="html",
    )
    body = md.convert(source)
    body = IMG_P.sub(lambda m: figure(m.group(1), m.group(2), m.group(3), post), body)
    body = body.replace("<table>", '<div class="table-wrap"><table>').replace(
        "</table>", "</table></div>"
    )
    if re.search(r"\sstyle=", body):
        raise BuildError(
            f"{post.name}: the HTML has a style attribute, which the site's CSP blocks "
            "(table column alignment with :-- does this)"
        )
    return body


def figure(alt: str, src: str, caption: str | None, post: Post) -> str:
    """A screenshot as <figure>, with its WebP and dark-mode siblings."""
    if not src.startswith("/img/"):
        raise BuildError(f"{post.name}: images live in /img/ ({src})")
    file = PUBLIC / src.lstrip("/")
    if not file.exists():
        raise BuildError(f"{post.name}: {src} does not exist")
    width, height = image_size(file)
    stem = file.with_suffix("")
    sources = []
    if stem.name.endswith("-light"):
        dark = stem.with_name(stem.name[: -len("-light")] + "-dark").with_suffix(".webp")
        if dark.exists():
            sources.append(
                f'<source srcset="/{dark.relative_to(PUBLIC)}" type="image/webp" '
                'media="(prefers-color-scheme: dark)">'
            )
    webp = stem.with_suffix(".webp")
    if webp.exists() and file.suffix != ".webp":
        sources.append(f'<source srcset="/{webp.relative_to(PUBLIC)}" type="image/webp">')
    img = (
        f'<img src="{src}" width="{width}" height="{height}" alt="{alt}" '
        'loading="lazy" decoding="async">'
    )
    cap = f"<figcaption>{caption}</figcaption>" if caption else ""
    return f'<figure class="post-fig"><picture>{"".join(sources)}{img}</picture>{cap}</figure>'


def image_size(path: Path) -> tuple[int, int]:
    data = path.read_bytes()
    if data[:8] == b"\x89PNG\r\n\x1a\n":
        return struct.unpack(">II", data[16:24])
    if data[:2] == b"\xff\xd8":
        i = 2
        while i < len(data):
            if data[i] != 0xFF:
                i += 1
                continue
            marker = data[i + 1]
            length = struct.unpack(">H", data[i + 2 : i + 4])[0]
            if marker in (0xC0, 0xC1, 0xC2):
                h, w = struct.unpack(">HH", data[i + 5 : i + 9])
                return w, h
            i += 2 + length
    raise BuildError(f"{path.name}: can't read the size (use PNG or JPEG)")


def reading_minutes(body: str) -> int:
    words = len(re.sub(r"<[^>]+>", " ", body).split())
    return max(1, round(words / WORDS_PER_MINUTE))


# --- Pages -----------------------------------------------------------------


def esc(text: str) -> str:
    return html.escape(text, quote=True)


def template(name: str) -> Template:
    return Template((TEMPLATES / name).read_text(encoding="utf-8"))


def jsonld(data: object) -> str:
    return json.dumps(data, ensure_ascii=False, indent=2).replace("</", "<\\/")


def image_meta(post: Post | None) -> tuple[str, str]:
    src, w, h = DEFAULT_IMAGE
    if post and post.image:
        file = PUBLIC / post.image.lstrip("/")
        if not file.exists():
            raise BuildError(f"{post.name}: image {post.image} does not exist")
        src, (w, h) = post.image, image_size(file)
    return src, (f'<meta property="og:image:width" content="{w}">\n'
                 f'  <meta property="og:image:height" content="{h}">')


def alternates(urls: dict[str, str] | None) -> str:
    """hreflang links between a page and its translation (English is x-default)."""
    if not urls:
        return ""
    links = [f'<link rel="alternate" hreflang="{code}" href="{SITE}{url}">'
             for code, url in urls.items()]
    links.append(f'<link rel="alternate" hreflang="x-default" href="{SITE}{urls["en"]}">')
    return "\n  ".join(links)


def page(lang: Lang, *, title: str, description: str, url: str, og_type: str,
         extra_meta: str, ld: object, main: str, image: tuple[str, str],
         switch: str, pair: dict[str, str] | None, banner: str = "") -> str:
    other = DE if lang is EN else EN
    s = lang.s
    vals = {k: esc(v) for k, v in s.items() if isinstance(v, str)}
    vals.update(
        lang=lang.code,
        home=f"{lang.prefix}/",
        page_title=esc(title),
        description=esc(description),
        canonical=SITE + url,
        alternates=alternates(pair),
        feed=f"{lang.blog_url}feed.xml",
        feed_title=esc(s["blog_title"]),
        og_type=og_type,
        og_locale=lang.locale,
        og_title=esc(title),
        og_image=SITE + image[0],
        og_image_size=image[1],
        extra_meta=extra_meta,
        jsonld=jsonld(ld),
        banner=banner,
        main=main,
        switch_href=switch,
        switch_lang=other.code,
    )
    return template("layout.html").substitute(vals)


def person() -> dict:
    return {"@type": "Person", "name": AUTHOR["name"], "url": AUTHOR["url"],
            "image": SITE + AUTHOR["image"]}


def pair_urls(post: Post) -> dict[str, str] | None:
    t = post.translation
    if not t:
        return None
    en, de = (post, t) if post.lang is EN else (t, post)
    return {"en": en.url, "de": de.url}


def render_post(post: Post, published: list[Post], today: dt.date) -> str:
    lang, s = post.lang, post.lang.s
    updated = (
        f' · {s["updated"]} <time datetime="{post.updated.isoformat()}">{lang.human(post.updated)}</time>'
        if post.updated else ""
    )
    others = [p for p in published if p.slug != post.slug]
    by_slug = {p.slug: p for p in others}
    more = [by_slug[x] for x in post.related if x in by_slug]
    for p in others:
        if len(more) >= 2:
            break
        if p not in more:
            more.append(p)
    more_html = ""
    if more:
        items = "".join(f'<li><a href="{p.url}">{esc(p.title)}</a></li>' for p in more)
        more_html = (f'<nav class="more-posts" aria-label="{esc(s["more"])}">'
                     f'<h2>{esc(s["more"])}</h2><ul>{items}</ul></nav>')
    vals = {k: esc(v) for k, v in s.items() if isinstance(v, str)}
    vals.update(
        title=esc(post.title),
        description=esc(post.description),
        date_iso=post.date.isoformat(),
        date_human=lang.human(post.date),
        updated=updated,
        min_read=esc(s["min_read"].format(n=post.minutes)),
        author_name=AUTHOR["name"],
        author_url=AUTHOR["url"],
        author_image=AUTHOR["image"],
        body=post.body,
        more=more_html,
        home_blog=lang.blog_url,
    )
    main = template("post.html").substitute(vals)
    image = image_meta(post)
    home = SITE + lang.prefix + "/"
    ld = [
        {
            "@context": "https://schema.org",
            "@type": "BlogPosting",
            "headline": post.title,
            "description": post.description,
            "url": SITE + post.url,
            "mainEntityOfPage": SITE + post.url,
            "datePublished": post.date.isoformat(),
            "dateModified": post.modified.isoformat(),
            "inLanguage": lang.code,
            "image": SITE + image[0],
            "author": person(),
            "publisher": {"@type": "Organization", "name": "NotFinder", "url": home,
                          "logo": {"@type": "ImageObject", "url": SITE + "/img/icon-512.png"}},
            "isPartOf": {"@type": "Blog", "name": s["blog_title"], "url": SITE + lang.blog_url},
            **({"translationOfWork": {"@id": SITE + post.translation.url}}
               if post.translation and lang is DE else {}),
        },
        {
            "@context": "https://schema.org",
            "@type": "BreadcrumbList",
            "itemListElement": [
                {"@type": "ListItem", "position": 1, "name": "NotFinder", "item": home},
                {"@type": "ListItem", "position": 2, "name": "Blog", "item": SITE + lang.blog_url},
                {"@type": "ListItem", "position": 3, "name": post.title, "item": SITE + post.url},
            ],
        },
    ]
    extra = (
        f'<meta property="article:published_time" content="{post.date.isoformat()}">\n'
        f'  <meta property="article:modified_time" content="{post.modified.isoformat()}">\n'
        f'  <meta property="article:author" content="{AUTHOR["url"]}">'
    )
    banner = ""
    if post.date > today or post.questions:
        why = []
        if post.date > today:
            why.append(f"publishes on {EN.human(post.date)}")
        if post.questions:
            why.append(f"{len(post.questions)} open question(s) block publishing")
        banner = f'<p class="draft-banner">Preview: {", ".join(why)}</p>'
    other = DE if lang is EN else EN
    switch = post.translation.url if post.translation else other.blog_url
    return page(lang, title=f"{post.title} · NotFinder", description=post.description,
                url=post.url, og_type="article", extra_meta=extra, ld=ld, main=main,
                image=image, switch=switch, pair=pair_urls(post), banner=banner)


def render_index(lang: Lang, published: list[Post]) -> str:
    s = lang.s
    items = []
    for p in published:
        items.append(
            "<li>"
            f'<p class="post-meta"><time datetime="{p.date.isoformat()}">{lang.human(p.date)}</time>'
            f' · {esc(s["min_read"].format(n=p.minutes))}</p>'
            f'<h2><a href="{p.url}">{esc(p.title)}</a></h2>'
            f"<p>{esc(p.description)}</p>"
            "</li>"
        )
    vals = {k: esc(v) for k, v in s.items() if isinstance(v, str)}
    vals.update(posts="\n      ".join(items), feed=f"{lang.blog_url}feed.xml")
    main = template("index.html").substitute(vals)
    ld = {
        "@context": "https://schema.org",
        "@type": "Blog",
        "name": s["blog_title"],
        "url": SITE + lang.blog_url,
        "description": s["blog_description"],
        "inLanguage": lang.code,
        "author": person(),
        "blogPost": [
            {"@type": "BlogPosting", "headline": p.title, "url": SITE + p.url,
             "datePublished": p.date.isoformat(), "dateModified": p.modified.isoformat()}
            for p in published
        ],
    }
    other = DE if lang is EN else EN
    return page(lang, title=s["index_title"], description=s["blog_description"],
                url=lang.blog_url, og_type="website", extra_meta="", ld=ld, main=main,
                image=image_meta(None), switch=other.blog_url,
                pair={"en": EN.blog_url, "de": DE.blog_url})


def absolute(body: str) -> str:
    return re.sub(r'(src|href|srcset)="/', rf'\1="{SITE}/', body)


def rfc822(date: dt.date) -> str:
    return email.utils.format_datetime(dt.datetime.combine(date, dt.time(7, 0), TZ))


def render_feed(lang: Lang, published: list[Post]) -> str:
    s = lang.s
    items = []
    for p in published:
        content = absolute(p.body).replace("]]>", "]]]]><![CDATA[>")
        items.append(
            "  <item>\n"
            f"    <title>{esc(p.title)}</title>\n"
            f"    <link>{SITE}{p.url}</link>\n"
            f'    <guid isPermaLink="true">{SITE}{p.url}</guid>\n'
            f"    <pubDate>{rfc822(p.date)}</pubDate>\n"
            f"    <dc:creator>{esc(AUTHOR['name'])}</dc:creator>\n"
            f"    <description>{esc(p.description)}</description>\n"
            f"    <content:encoded><![CDATA[{content}]]></content:encoded>\n"
            "  </item>"
        )
    newest = rfc822(published[0].modified) if published else rfc822(dt.date(2026, 12, 8))
    return (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<rss version="2.0" xmlns:atom="http://www.w3.org/2005/Atom" '
        'xmlns:content="http://purl.org/rss/1.0/modules/content/" '
        'xmlns:dc="http://purl.org/dc/elements/1.1/">\n'
        "<channel>\n"
        f"  <title>{esc(s['blog_title'])}</title>\n"
        f"  <link>{SITE}{lang.blog_url}</link>\n"
        f"  <description>{esc(s['blog_description'])}</description>\n"
        f"  <language>{lang.code}</language>\n"
        f"  <lastBuildDate>{newest}</lastBuildDate>\n"
        f'  <atom:link href="{SITE}{lang.blog_url}feed.xml" rel="self" type="application/rss+xml"/>\n'
        + "\n".join(items)
        + "\n</channel>\n</rss>\n"
    )


def render_sitemap(root: Path, published: dict[Lang, list[Post]]) -> str:
    def url(loc: str, lastmod: dt.date | None = None) -> str:
        mod = f"\n    <lastmod>{lastmod.isoformat()}</lastmod>" if lastmod else ""
        return f"  <url>\n    <loc>{SITE}{loc}</loc>{mod}\n  </url>"

    urls = [url("/")]
    if (root / "de" / "index.html").exists():
        urls.append(url("/de/"))
    for lang in LANGS:
        posts = published[lang]
        if posts:
            urls.append(url(lang.blog_url, max(p.modified for p in posts)))
        urls += [url(p.url, p.modified) for p in posts]
    return (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
        + "\n".join(urls)
        + "\n</urlset>\n"
    )


# --- Writing ---------------------------------------------------------------


def write(path: Path, text: str) -> bool:
    """Write only when the content changed, so reruns leave git clean."""
    if path.exists() and path.read_text(encoding="utf-8") == text:
        return False
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")
    return True


@dataclass
class Result:
    posts: list[Post]
    published: dict[Lang, list[Post]]
    blocked: list[Post]
    new: list[Post]
    warnings: list[str]


def build(today: dt.date, preview_dir: Path | None) -> Result:
    preview = preview_dir is not None
    every: dict[Lang, list[Post]] = {}
    for lang in LANGS:
        posts = sorted((read_post(p, lang) for p in lang.posts.glob("*.md")),
                       key=lambda p: (p.date, p.slug), reverse=True)
        slugs = [p.slug for p in posts]
        if len(set(slugs)) != len(slugs):
            raise BuildError(f"two {lang.code} posts share a slug")
        every[lang] = posts

    warnings: list[str] = []
    english = {p.slug: p for p in every[EN]}
    translated = set()
    for p in every[DE]:
        original = english.get(p.en)
        if not original:
            raise BuildError(f"{p.name}: en: {p.en} names no English post")
        if p.en in translated:
            raise BuildError(f"{p.name}: another German post already translates {p.en}")
        translated.add(p.en)
        if original.date != p.date:
            p.warnings.append(f"date {p.date} differs from the English post's {original.date}")
    for p in every[EN]:
        if p.slug not in translated:
            warnings.append(f"{p.name}: no German version yet")

    published: dict[Lang, list[Post]] = {}
    blocked: list[Post] = []
    for lang in LANGS:
        if preview:
            published[lang] = every[lang]
        else:
            published[lang] = [p for p in every[lang] if p.date <= today and not p.questions]
            blocked += [p for p in every[lang] if p.date <= today and p.questions]

    live_en = {p.slug: p for p in published[EN]}
    for p in published[DE]:
        original = live_en.get(p.en)
        if original:
            p.translation, original.translation = original, p

    for lang in LANGS:
        live = {p.slug for p in published[lang]}
        for p in published[lang]:
            p.body = render_markdown(p, preview)
            p.minutes = reading_minutes(p.body)
            for target in sorted(set(re.findall(rf'href="{lang.prefix}/blog/([a-z0-9-]+)/"', p.body)) - live):
                p.warnings.append(f"links to {lang.prefix}/blog/{target}/, which isn't published (yet)")
            other = DE if lang is EN else EN
            if re.search(rf'href="{other.prefix}/blog/' if other.prefix else r'href="/blog/', p.body):
                p.warnings.append(f"links to a post in the other language ({other.code})")

    root = PUBLIC
    if preview:
        if preview_dir.exists():
            shutil.rmtree(preview_dir)
        shutil.copytree(PUBLIC, preview_dir)
        root = preview_dir

    new: list[Post] = []
    for lang in LANGS:
        out = root / lang.prefix.lstrip("/") / "blog"
        posts = published[lang]
        existing = {d.name for d in out.iterdir() if d.is_dir()} if out.exists() else set()
        new += [p for p in posts if p.slug not in existing]
        for p in posts:
            write(out / p.slug / "index.html", render_post(p, posts, today))
        for stale in existing - {p.slug for p in posts}:
            shutil.rmtree(out / stale)
        write(out / "index.html", render_index(lang, posts))
        write(out / "feed.xml", render_feed(lang, posts))
    german, stale, untranslated = home_de.translate((PUBLIC / "index.html").read_text(encoding="utf-8"))
    write(root / "de" / "index.html", german)
    warnings += [f"website/i18n/de.py: no longer matches index.html: {x[:90]}" for x in stale]
    warnings += [f"de/index.html: still English: {x[:90]}" for x in untranslated]
    write(root / "sitemap.xml", render_sitemap(root, published))
    return Result([p for lang in LANGS for p in every[lang]], published, blocked, new, warnings)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--today", type=dt.date.fromisoformat,
                    help="publish as if it were this day (YYYY-MM-DD)")
    ap.add_argument("--preview", type=Path, metavar="DIR",
                    help="copy the site into DIR and render every post there")
    ap.add_argument("--summary", type=Path, metavar="FILE",
                    help="write the titles of newly published posts to FILE")
    args = ap.parse_args()
    today = args.today or dt.datetime.now(TZ).date()
    try:
        r = build(today, args.preview)
    except BuildError as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    for w in r.warnings:
        print(f"warning: {w}", file=sys.stderr)
    for lang in LANGS:
        for p in r.published[lang]:
            for w in p.warnings:
                print(f"warning: {p.name}: {w}", file=sys.stderr)
    where = args.preview or PUBLIC
    counts = ", ".join(f"{len(r.published[lang])} {lang.code}" for lang in LANGS)
    print(f"posts in {where}: {counts}" + (f"; new: {', '.join(p.url for p in r.new)}" if r.new else ""))
    if args.summary:
        args.summary.write_text("".join(f"{p.title}\n" for p in r.new if p.lang is EN)
                                or "".join(f"{p.title}\n" for p in r.new), encoding="utf-8")
    for p in r.blocked:
        print(f"::error file=website/blog/posts/{p.name}::Due on {p.date} but not "
              f"published: {len(p.questions)} open ASK marker(s): {'; '.join(p.questions)}")
    upcoming = [p for p in r.posts if p.date > today and p.lang is EN]
    if upcoming and not args.preview:
        nxt = min(upcoming, key=lambda p: p.date)
        print(f"next: {nxt.date} {nxt.slug}" + (" (has open ASK markers)" if nxt.questions else ""))
    return 2 if r.blocked else 0


if __name__ == "__main__":
    sys.exit(main())

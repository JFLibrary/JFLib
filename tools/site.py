#!/usr/bin/env python3
"""site.py -- the docs of the JFLib website: guides, API reference, changelog and roadmap

    python build_rs.py site [--out DIR]     write the docs (default build/site/; open index.html)
    python build_rs.py site --check         build them into a temporary folder below build/ and check them
    python tools/site.py [--out DIR] [--check] [--summary]
                                            the same without build_rs.py (--summary: one line,
                                            as `build_rs.py test` prints it)

The website around the docs, jflib.org, is a repository of its own (JFLibrary/jflibWebsite) with
its start page, features and apps made by hand; its build puts this output into its folder docs/.
Top bar, footer, colours and type follow that website (src/layout.html, src/site.css there).

What the output holds (the table DOCS below sets the pages, their titles, groups and languages):
  * index.html: the docs' start page, made from DOCS; de/index.html: the same in German.
  * one page per Markdown file of DOCS at its path with .html, without a leading docs/ (site_path:
    docs/STYLES.md -> STYLES.html; README.md -> README.html).  Pages that exist in German only say
    so above their text.  While CHANGELOG.md has entries under [Unreleased], the start pages and the
    pages of STATE_GROUPS say above their text that they may be ahead of the last release (last_release).
  * docs/GUIDE.md: GUIDE.html, the guide's introduction and contents; docs/guide/NN-name.md, its
    chapters: guide/NN-name.html.  A chapter above GUIDE_PAGE_LIMIT gets one page per ## section
    (guide/NN-section.html), the chapter's page keeps its introduction and lists them.  The
    addresses of the pages before the chapters had files of their own lead on to them (MOVED).
  * docs/GUIDE.de.md and docs/guide/de/NN-name.md, the German guide: the same pages below de/, with
    the same file names, the navigation, top bar and footer in German (UI).  The language menu of the top bar
    leads from a page to the same page in the other language; on a page that has none it says so.
    The choice is stored under the website's key (jflib-lang); nobody is redirected, a line above
    the text offers the German page to German browsers, as on the website.
  * docs/API.md (tools/gendoc.py): API.html (its contents) and one page per crate, api/CRATE.html;
    a crate with more than API_PAGE_LIMIT bytes of Markdown gets one page per ### section
    (api/CRATE--SECTION.html), such a section above the limit one per #### file.  Every item gets
    an anchor: #fn.run, #struct.Ui, #Ui.text (a method of `impl Ui`).
  * assets/: site.css, site.js, favicon.svg and search-index.js (page titles, headings and API
    items as JSON, loaded when the search field is first used; a script, so that the search also
    works from file://).  The images the pages show are copied along (site_path of their path).
Every page has the website's top bar with the search and the light / dark toggle (stored in
localStorage under the website's key, else the system's prefers-color-scheme) and its footer.  The
pages other than index.html have the navigation at the side (a drawer at phone width), "on this
page" headings on wide screens, previous / next links, a <title> and a description.  No external
fonts, scripts or styles.

One folder above the output is the website: top bar and footer link to its pages, the style sheet
loads its fonts (WEBSITE_FILES).  Built on its own the docs fall back to the system's fonts, and
those links lead nowhere.

Links: the GitHub heading anchors (the slug rule of gendoc and GitHub) keep working on the split
pages; a link to a .md file of the output goes to its page and anchor; any other file or folder of
the repository goes to GitHub (REPO/blob/main/PATH, folders /tree/main/; #L12 line anchors as
?plain=1#L12); external links stay.  A link that leaves the repository is shown as text.

Markdown: what the repository's docs use -- ATX headings, paragraphs, **strong**, *emphasis*,
`code` (also across lines), inline links and images, bare https:// URLs, backslash escapes,
entities, GFM tables (alignment, \\| in cells), fenced code (also inside list items), nested
ordered and unordered lists (tight and loose, lazy continuation lines), block quotes, rules,
and the inline HTML <br>, <img src alt width height> and <a id="..."></a>.  Any other HTML is
shown as text.  Code blocks get colours for rust, sh / powershell, json, js, uis (test scripts) and
syntax (a command's syntax: CAPITALS are placeholders).  A quote that starts with **Note:**, **Tip:**
or **Warning:** (German **Hinweis:**, **Tipp:**, **Achtung:**) becomes a coloured box.

--check (`build_rs.py test` runs it): the converter's own cases; then a build into a temporary
folder (or --out) and: every page of DOCS, every guide section and every crate has its page;
every internal link and anchor resolves, also every entry of the search index; every image,
script and stylesheet exists, none comes from another host; links to repository files point at
files that exist (with the exact case), their #anchors at headings there; what leaves the output
folder is one of WEBSITE_FILES from the right depth, and every page links to all WEBSITE_PAGES
of its language (the website itself is not there: its files are not looked at); a translation has
the same headings, tables, code blocks and `code` words as its original, section by section, so a
change to one of the two that misses the other fails (translation_problems); the HTML nests correctly
(html.parser); every page has a <title>, a description and a language; no absolute local path
(the checkout, the home folder, the output folder) is in the output; a second build gives the
same bytes.  Exit code 1 on any failure.

The output folder is emptied first, but only when it is empty or holds a site of this tool (the
marker file .jflib-site); nothing is written outside it.  Python standard library only.
"""
import argparse
import hashlib
import html
import json
import os
import posixpath
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import time
from html.entities import html5 as ENTITIES
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import quote, unquote

if str(Path(__file__).resolve().parent) not in sys.path:
    sys.path.insert(0, str(Path(__file__).resolve().parent))
import changelog  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
REPO = "https://github.com/JFLibrary/JFLib"
BRANCH = "main"
MARKER = ".jflib-site"
API_PAGE_LIMIT = 64 * 1024              # bytes of Markdown per API page before it is split
GUIDE_PAGE_LIMIT = 14 * 1024            # characters of a guide chapter before its ## sections get pages
GUIDE = "docs/GUIDE.md"
GUIDE_DIRS = {"en": ("docs/GUIDE.md", "docs/guide"), "de": ("docs/GUIDE.de.md", "docs/guide/de")}
# where the chapters were until December 2026 (site paths without .html) -> the chapter's file name
MOVED = {
    "guide/01-rules-of-the-code-base": "01-rules",
    "guide/03-the-model-immediate-mode": "03-model",
    "guide/06-commands-menus-accelerators-popups": "06-commands-and-menus",
    "guide/07-dialogs-windows-title-bar-files": "07-dialogs-and-windows",
    "guide/08-files-settings-images": "08-files-and-settings",
    "guide/11-styles-theme-fonts": "11-styles-and-fonts",
    "guide/12-testing-always-verify": "12-testing",
    "guide/15-data-views-and-app-shells": "15-data-views",
    "guide/16-several-programs-per-app-app-local-crates": "16-several-programs",
    "guide/17-network-programs": "17-network",
    "guide/19-accessibility-screen-readers": "19-accessibility",
    "guide/20-secrets-passwords-tokens-keys": "20-secrets",
    "guide/21-desktop-integration-keeping-awake-autostart-taskbar-file-typ": "21-desktop-integration",
    "guide/22-diagrams-nodes-ports-and-edges": "22-diagrams",
    "guide/23-consoles-ui-terminal": "23-consoles",
    "guide/24-multi-colour-vector-symbols": "24-symbols",
    "guide/25-event-timeline-and-hex-view": "25-timeline-and-hex-view",
    "guide/26-command-trees-base-cmdtree": "26-command-trees",
    "guide/27-keyboard-operation": "27-keyboard",
    "guide/28-rich-text-and-code-editors-ui-richtext-ui-code-editor": "28-text-editors",
    "guide/29-scripts-script-compiler-and-vm": "29-scripts",
    "guide/30-live-inspector": "30-inspector",
    "guide/31-svg-images-and-the-image-viewer": "31-images",
    "guide/32-markdown-html-viewer-and-lists-with-rows-of-different-height": "32-documents-and-lists",
    "guide/33-sound-streams-short-sounds-the-system-s-sounds-the-microphon": "33-sound",
    "guide/33-sound-streams-short-sounds-the-system-s-sounds": "33-sound",        # in the docs of 0.2.2
    "guide/34-app-themes-and-the-style-at-run-time": "34-app-themes",
    "guide/35-windows-inside-an-area-a-taskbar-and-full-screen": "35-inner-windows",
    "guide/36-sensors-and-location-plat-sensors": "36-sensors",
    "guide/37-the-finger": "37-touch",
    "guide/39-games-pointer-lock-raw-mouse-motion-key-positions-game-pads": "39-games",
    "guide/40-pdf-tables-drawings-and-other-files": "40-documents-and-data",
}
IMAGE_TYPES = (".png", ".jpg", ".jpeg", ".gif", ".svg", ".webp")
NOT_IN_REPO = ("build",)                # git-ignored: a link there is broken on GitHub

# ---------------------------------------------------------------- configuration
# (source, title in the navigation, group, language of the text, its line on the start page);
# GUIDE.md has its chapters in docs/guide/, API.md is split
DOCS = [
    ("README.md", "README", "Start", "en", "Prerequisites, quick starts, and how the repository is laid out"),
    ("docs/GUIDE.md", "Developer guide", "Guide", "en",
     "App model, layout, widgets, menus, dialogs, files, and scripted tests"),
    ("docs/API.md", "API reference", "Reference", "en", "Every public function and type of the library, crate by crate"),
    ("docs/STYLES.md", "Styles", "Reference", "en", "Appearance, style interfaces, and assets"),
    ("docs/VFS.md", "Virtual files and assets", "Reference", "en",
     "app://, config://, data://, cache://, mem://, mounts, and bundled assets"),
    ("docs/PERMISSIONS.md", "Permissions", "Reference", "en", "The manifest of files, programs, URLs and devices an app may use"),
    ("docs/SECRETS.md", "Secrets", "Reference", "en", "Passwords, tokens, and keys in the system's secret store"),
    ("docs/PACKAGING.md", "Packaging", "Reference", "en", "Windows installers, Debian packages, AppImage, Flatpak, MSIX, RPM, and icons"),
    ("docs/VERSIONING.md", "Versions", "Reference", "en", "The library's version, its public API and SemVer rules, deprecations and releases"),
    ("docs/UPGRADING.md", "Upgrading", "Reference", "en", "What an app has to change for a release that breaks the API"),
    ("docs/UPDATES.md", "Updates", "Reference", "en", "Signed updates, applied at the next start and rolled back when they fail"),
    ("docs/AGENT_WEB.md", "Web and agent control", "Reference", "de", "The browser host and the explicit CLI, JSON and MCP interfaces"),
    ("docs/WASM_COMPUTE.md", "WASM compute", "Reference", "de", "SIMD and parallel jobs in the browser"),
    ("lib/netio/README.md", "Network", "Reference", "en", "HTTP, TLS, certificates, WebSocket, DNS, SSH and mail"),
    ("lib/pdf/README.md", "PDF", "Reference", "en", "Writing, reading, showing and changing PDF files"),
    ("lib/sheet_io/README.md", "Tables", "Reference", "en", "Excel workbooks and CSV files"),
    ("lib/formats/README.md", "JSON, XML, encodings", "Reference", "en", "Data formats as text, with limits"),
    ("lib/dxf/README.md", "DXF", "Reference", "en", "Drawings from AutoCAD's exchange format"),
    ("lib/diagram_io/README.md", "Visio files", "Reference", "en", "The VSDX family, read and written"),
    ("docs/GPU.md", "GPU layer", "Reference", "de", "Direct access to the graphics card: compute, rendering, swapchains"),
    ("docs/RENDER3D.md", "3D engine", "Reference", "de", "Meshes, textured materials, scenes of instances, visibility on the GPU"),
    ("docs/RENDER2D.md", "2D renderer", "Reference", "de", "Lines and polylines for CAD: layers, styles, analytic strokes, f64 coordinates, visibility on the GPU"),
    ("docs/GLTF.md", "glTF import", "Reference", "de", "glTF 2.0 scenes (.gltf, .glb) read without a GPU, checked as untrusted input"),
    ("docs/PHYSICS.md", "Physics", "Reference", "de", "Collision shapes, broad phase and queries for games, the same bits on every target"),
    ("docs/GAMECORE.md", "Game core", "Reference", "de", "Entities and components, a fixed tick, input actions, cameras and the bridge to the 3D engine"),
    ("docs/GEOM.md", "Modelling", "Reference", "de", "Models described in JFScript: meshes from primitives and profiles, checks, pictures, glTF"),
    ("docs/TRANSPORT.md", "Transport for games", "Reference", "de", "WebSocket, the browser's network and a message channel over UDP and WebSocket with sequence numbers and acks"),
    ("docs/NETCODE.md", "Netcode", "Reference", "de", "Multiplayer for games: a server that decides, prediction, delta snapshots, lag compensation, rooms"),
    ("docs/VOICECHAT.md", "Voice chat", "Reference", "de", "Several people talking: the codec, the client and the server's relay, rooms and channels, limits and privacy"),
    ("docs/GAME1.md", "Game 1", "Reference", "de", "The first game on the engine: a cartoon multiplayer shooter, its crates, map, rules, tests and measurements"),
    ("docs/SHADER.md", "Shaders (SPIR-V)", "Reference", "de", "Writing, reading and validating SPIR-V"),
    ("docs/WGSL.md", "WGSL compiler", "Reference", "de", "From WGSL text to a checked, typed module and on to SPIR-V"),
    ("apps/jfWord/README.md", "jfWord", "Apps", "de", "Document editing and current feature coverage"),
    ("apps/buildManager/README.md", "Build Manager", "Apps", "en", "Profiles, queue, tests, launching, and releases"),
    ("apps/BackupCraft/README.md", "BackupCraft", "Apps", "en", "Server, agents, console and bcctl: setup, architecture, security model, tests"),
    ("apps/androidGallery/README.md", "Android Gallery", "Apps", "de", "APKs, Android prerequisites, input, and port status"),
    ("styles/jfoffice/README.md", "jfOffice style", "Apps", "de", "The style of the office apps"),
    ("CHANGELOG.md", "Changelog", "Project", "en", "What changed in each release of the library"),
    ("docs/ROADMAP.md", "Roadmap", "Project", "de", "Where the library is going: goals, stages up to 1.0, the work list with its measures"),
    ("THIRD_PARTY_NOTICES.md", "Third-party notices", "Project", "en",
     "Ported code, Unicode data, fonts, and artwork with their copyright holders and licenses"),
]
GROUPS = ["Start", "Guide", "Reference", "Apps", "Project"]
STATE_GROUPS = ("Start", "Guide", "Reference")     # their pages say that they may be ahead of the last release
# the title and the line of every document of DOCS on the German pages
GERMAN = {
    "README.md": ("README", "Voraussetzungen, erste Schritte und wie das Repository aufgebaut ist"),
    "docs/GUIDE.md": ("Entwicklerhandbuch", "App-Modell, Layout, Bedienelemente, Menüs, Dialoge, Dateien und Testskripte"),
    "docs/API.md": ("API-Referenz", "Jede öffentliche Funktion und jeder Typ der Bibliothek, Crate für Crate"),
    "docs/STYLES.md": ("Styles", "Aussehen, Schnittstellen der Styles und ihre Dateien"),
    "docs/VFS.md": ("Virtuelle Dateien und Assets", "app://, config://, data://, cache://, mem://, eigene Laufwerke und mitgelieferte Dateien"),
    "docs/PERMISSIONS.md": ("Berechtigungen", "Welche Dateien, Programme, URLs und Geräte eine App benutzen darf"),
    "docs/SECRETS.md": ("Geheimnisse", "Passwörter, Tokens und Schlüssel im Schlüsselspeicher des Systems"),
    "docs/PACKAGING.md": ("Pakete", "Windows-Installer, Debian-Pakete, AppImage, Flatpak, MSIX, RPM und Icons"),
    "docs/VERSIONING.md": ("Versionen", "Die Version der Bibliothek, öffentliche API, SemVer-Regeln, Abkündigungen und Releases"),
    "docs/UPGRADING.md": ("Umsteigen", "Was eine App bei einer Version mit Brüchen ändern muss"),
    "docs/UPDATES.md": ("Updates", "Signierte Updates, die beim nächsten Start eingespielt und bei Fehlern zurückgenommen werden"),
    "docs/AGENT_WEB.md": ("Web und Agentensteuerung", "Der Browser-Host und die Schnittstellen für CLI, JSON und MCP"),
    "docs/WASM_COMPUTE.md": ("Rechnen in WASM", "SIMD und parallele Aufgaben im Browser"),
    "lib/netio/README.md": ("Netzwerk", "HTTP, TLS, Zertifikate, WebSocket, DNS, SSH und E-Mail"),
    "lib/pdf/README.md": ("PDF", "PDF-Dateien schreiben, lesen, anzeigen und ändern"),
    "lib/sheet_io/README.md": ("Tabellen", "Excel-Arbeitsmappen und CSV-Dateien"),
    "lib/formats/README.md": ("JSON, XML, Kodierungen", "Datenformate als Text, mit Grenzen"),
    "lib/dxf/README.md": ("DXF", "Zeichnungen im Austauschformat von AutoCAD"),
    "lib/diagram_io/README.md": ("Visio-Dateien", "Die VSDX-Familie lesen und schreiben"),
    "docs/GPU.md": ("GPU-Schicht", "Direkter Zugriff auf die Grafikkarte: Rechnen, Zeichnen, Swapchains"),
    "docs/RENDER3D.md": ("3D-Engine", "Meshes, Materialien mit Texturen, Szenen aus Instanzen, Sichtbarkeit auf der GPU"),
    "docs/RENDER2D.md": ("2D-Renderer", "Linien und Polylinien für CAD: Ebenen, Stile, f64-Koordinaten, Sichtbarkeit auf der GPU"),
    "docs/GLTF.md": ("glTF-Import", "glTF-2.0-Szenen (.gltf, .glb) ohne GPU lesen, als nicht vertrauenswürdige Eingabe geprüft"),
    "docs/PHYSICS.md": ("Physik", "Kollisionsformen und Abfragen für Spiele, auf jedem Ziel bitgleich"),
    "docs/GAMECORE.md": ("Spielkern", "Entities und Komponenten, fester Takt, Eingaben, Kameras und die Brücke zur 3D-Engine"),
    "docs/GEOM.md": ("Modellieren", "Modelle in JFScript beschrieben: Meshes aus Grundkörpern und Profilen, Prüfungen, Bilder, glTF"),
    "docs/TRANSPORT.md": ("Transport für Spiele", "WebSocket, das Netzwerk im Browser und ein Nachrichtenkanal über UDP und WebSocket"),
    "docs/NETCODE.md": ("Netcode", "Mehrspieler: ein Server, der entscheidet, Vorhersage, Delta-Snapshots, Lag-Ausgleich, Räume"),
    "docs/VOICECHAT.md": ("Sprachchat", "Mehrere Menschen im Gespräch: Codec, Client, Server-Relay, Räume und Kanäle"),
    "docs/GAME1.md": ("Spiel 1", "Das erste Spiel auf der Engine: ein Mehrspieler-Shooter im Comic-Stil"),
    "docs/SHADER.md": ("Shader (SPIR-V)", "SPIR-V schreiben, lesen und prüfen"),
    "docs/WGSL.md": ("WGSL-Compiler", "Vom WGSL-Text zum geprüften, typisierten Modul und weiter zu SPIR-V"),
    "apps/jfWord/README.md": ("jfWord", "Textverarbeitung und Stand der Funktionen"),
    "apps/buildManager/README.md": ("Build Manager", "Profile, Warteschlange, Tests, Starten und Releases"),
    "apps/BackupCraft/README.md": ("BackupCraft", "Server, Agenten, Konsole und bcctl: Einrichtung, Aufbau, Sicherheitsmodell, Tests"),
    "apps/androidGallery/README.md": ("Android Gallery", "APKs, Voraussetzungen für Android, Eingabe und Stand der Portierung"),
    "styles/jfoffice/README.md": ("jfOffice-Style", "Der Style der Office-Apps"),
    "CHANGELOG.md": ("Änderungsprotokoll", "Was sich mit jeder Version der Bibliothek geändert hat"),
    "docs/ROADMAP.md": ("Roadmap", "Wohin die Bibliothek will: Ziele, Etappen bis 1.0, die Arbeitsliste mit ihren Messwerten"),
    "THIRD_PARTY_NOTICES.md": ("Lizenzen Dritter", "Portierter Code, Unicode-Daten, Schriften und Grafiken mit ihren Rechteinhabern und Lizenzen"),
}
# the texts around the pages, per language; the names of the website's pages are its own
# (src/i18n/strings.json of jflibWebsite)
UI = {
    "en": {
        "name": "English", "badge": {"de": "German"}, "docs": "Docs", "home-title": "JFLib Docs",
        "home-desc": "The documentation of JFLib: developer guide, API reference, changelog and roadmap.",
        "home-h1": "The JFLib <em>docs.</em>",
        "home-lede": 'How to build apps with JFLib, and every function and type of the library. For what it can do, without '
                     'code, go to the <a href="{site}features.html">features</a>.',
        "state": 'Development version: release {version} may not have all of this yet. <a href="{log}">What is new{badge}</a>',
        "home-guides": "Guides and references", "home-apps": "Apps",
        "groups": {}, "overview": "Overview", "sections": "Sections", "chapter": "In this chapter",
        "anchor": "Link to this section", "crumbs": "Breadcrumb", "nav": "Documentation", "drawer": "Navigation",
        "toc": "On this page", "pager": "Previous and next page", "prev": "Previous", "next": "Next",
        "source": "Source: {link} in the JFLib repository.",
        "foreign": "This page is in German, like its source {src}.",
        "language": "Language", "missing": "not for this page",
        "skip": "Skip to the content", "brand": "JFLib home", "main": "Main",
        "menu": ("Features", "Examples", "Apps", "Compare", "News", "Docs"),
        "search": "Search the docs", "search-label": "Search titles, headings and API items",
        "theme": "Switch between light and dark",
        "license": "JFLib is dual-licensed under the {mit} or the {apache}.",
        "licenses": ("MIT License", "Apache License 2.0"),
        "foot": ("Third-party notices", "Legal notice", "Privacy"),
    },
    "de": {
        "name": "Deutsch", "badge": {"en": "Englisch"}, "docs": "Doku", "home-title": "JFLib-Doku",
        "home-desc": "Die Dokumentation von JFLib: Entwicklerhandbuch, API-Referenz, Änderungsprotokoll und Roadmap.",
        "home-h1": "Die JFLib-<em>Doku.</em>",
        "home-lede": 'Wie du Apps mit JFLib schreibst, und jede Funktion und jeder Typ der Bibliothek. Was sie kann, ohne '
                     'Code, steht unter <a href="{site}features.html">Funktionen</a>. Seiten mit der Marke „en“ gibt es '
                     'nur auf Englisch.',
        "state": 'Entwicklungsstand: Manches davon kann Version {version} noch nicht. <a href="{log}">Was neu ist{badge}</a>',
        "home-guides": "Handbuch und Referenzen", "home-apps": "Apps",
        "groups": {"Start": "Start", "Guide": "Handbuch", "Reference": "Referenz", "Apps": "Apps", "Project": "Projekt"},
        "overview": "Übersicht", "sections": "Abschnitte", "chapter": "In diesem Kapitel",
        "anchor": "Link zu diesem Abschnitt", "crumbs": "Brotkrumen", "nav": "Dokumentation", "drawer": "Navigation",
        "toc": "Auf dieser Seite", "pager": "Vorherige und nächste Seite", "prev": "Zurück", "next": "Weiter",
        "source": "Quelle: {link} im JFLib-Repository.",
        "foreign": "",
        "language": "Sprache", "missing": "nicht für diese Seite",
        "skip": "Zum Inhalt springen", "brand": "JFLib-Startseite", "main": "Hauptmenü",
        "menu": ("Funktionen", "Beispiele", "Apps", "Vergleich", "News", "Doku"),
        "search": "Doku durchsuchen", "search-label": "Titel, Überschriften und API durchsuchen",
        "theme": "Zwischen hell und dunkel wechseln",
        "license": "JFLib steht wahlweise unter der {mit} oder der {apache}.",
        "licenses": ("MIT-Lizenz", "Apache-Lizenz 2.0"),
        "foot": ("Lizenzen Dritter", "Impressum", "Datenschutz"),
    },
}
# the coloured tiles of the start page, the way in for most readers
TILES = [("docs/GUIDE.md", "b-indigo"), ("docs/API.md", "b-blue"), ("CHANGELOG.md", "b-orange"), ("docs/ROADMAP.md", "b-green")]
# the website, one folder above the output: the only files that pages and style sheet reach there
WEBSITE_PAGES = ("index.html", "features.html", "examples.html", "apps.html", "compare.html", "news.html", "legal.html",
                 "privacy.html")
FONTS = (("Atkinson Hyperlegible Next", "400 700", "atkinson"), ("Bricolage Grotesque", "700 800", "bricolage"),
         ("JetBrains Mono", "400 600", "jetbrains"))
FONT_PARTS = (("latin", "U+0000-00FF, U+0131, U+0152-0153, U+02BB-02BC, U+02C6, U+02DA, U+02DC, U+0304, U+0308, U+0329, "
                        "U+2000-206F, U+20AC, U+2122, U+2191, U+2193, U+2212, U+2215, U+FEFF, U+FFFD"),
              ("latin-ext", "U+0100-02BA, U+02BD-02C5, U+02C7-02CC, U+02CE-02D7, U+02DD-02FF, U+0304, U+0308, U+0329, "
                            "U+1D00-1DBF, U+1E00-1E9F, U+1EF2-1EFF, U+2020, U+20A0-20AB, U+20AD-20C4, U+2113, "
                            "U+2C60-2C7F, U+A720-A7FF"))
SITE_URL = "https://jflib.org/docs/"        # where the website shows the output (the language versions of a page)
WEBSITE_FILES = frozenset(WEBSITE_PAGES + tuple("de/" + p for p in WEBSITE_PAGES) + tuple("fonts/%s-%s.woff2" % (f[2], p[0]) for f in FONTS for p in FONT_PARTS))


class SiteError(Exception):
    pass


def esc(s):
    return html.escape(s, quote=False)


def attr(s):
    return html.escape(s, quote=True)


# ---------------------------------------------------------------- Markdown: blocks
FENCE = re.compile(r"^( {0,3})(`{3,}|~{3,})(.*)$")
ATX = re.compile(r"^ {0,3}(#{1,6})(?:[ \t]+(.*?))?(?:[ \t]+#+)?[ \t]*$")
HR = re.compile(r"^ {0,3}([-*_])(?:[ \t]*\1){2,}[ \t]*$")
ITEM = re.compile(r"^( {0,3})([-*+]|\d{1,9}[.)])(?:( +)(.*))?$")
DELIM = re.compile(r"^ {0,3}\|?[ \t]*:?-+:?[ \t]*(?:\|[ \t]*:?-+:?[ \t]*)*\|?[ \t]*$")
QUOTE = re.compile(r"^ {0,3}> ?(.*)$")
BLOCK_START = frozenset("`~#-*_+>0123456789")      # the first characters of the blocks above


def indent(s):
    return len(s) - len(s.lstrip(" "))


def table_start(lines, i):
    return ("|" in lines[i] and i + 1 < len(lines) and "|" in lines[i + 1] and DELIM.match(lines[i + 1])
            and len(cells(lines[i])) == len(cells(lines[i + 1])))


def cells(row):
    """a table row -> its cells ("\\|" is a | inside a cell, also inside `code`)"""
    s = row.strip()
    if s.startswith("|"):
        s = s[1:]
    if s.endswith("|") and not s.endswith("\\|"):
        s = s[:-1]
    return [c.strip().replace("\\|", "|") for c in re.split(r"(?<!\\)\|", s)]


def interrupts(lines, i):
    """does lines[i] end a paragraph (a block that may interrupt one starts there)?"""
    ln = lines[i]
    s = ln.lstrip(" ")
    if not s or (s[0] not in BLOCK_START and "|" not in ln):
        return False
    if FENCE.match(ln) or ATX.match(ln) or HR.match(ln) or QUOTE.match(ln) or table_start(lines, i):
        return True
    m = ITEM.match(ln)
    return bool(m and (m.group(4) or "").strip() and (m.group(2) in "-*+" or m.group(2)[:-1] == "1"))


def parse_blocks(lines):
    """Markdown lines -> (blocks, gap); gap: a blank line stands between two of the blocks.
    A block is a dict: t = h (level, text), p (text), code (lang, text), list (ordered, start,
    items [{blocks, blank_before}], loose), table (aligns, head, rows), hr, quote (blocks)."""
    blocks, gap, blank = [], False, False
    i, n = 0, len(lines)
    while i < n:
        ln = lines[i]
        if not ln.strip():
            blank = True
            i += 1
            continue
        if blank and blocks:
            gap = True
        blank = False
        m = FENCE.match(ln)
        if m and not (m.group(2)[0] == "`" and "`" in m.group(3)):
            ind, fence, body = len(m.group(1)), m.group(2), []
            i += 1
            while i < n:
                c = lines[i]
                s = c.lstrip(" ")
                if indent(c) <= 3 and s.startswith(fence) and not s.rstrip().strip(fence[0]):
                    i += 1
                    break
                body.append(c[min(ind, indent(c)):])
                i += 1
            info = m.group(3).strip()
            blocks.append({"t": "code", "lang": info.split()[0].lower() if info else "", "text": "\n".join(body)})
            continue
        m = ATX.match(ln)
        if m:
            blocks.append({"t": "h", "level": len(m.group(1)), "text": (m.group(2) or "").strip()})
            i += 1
            continue
        if HR.match(ln):
            blocks.append({"t": "hr"})
            i += 1
            continue
        if table_start(lines, i):
            aligns = []
            for c in cells(lines[i + 1]):
                aligns.append("center" if c.startswith(":") and c.endswith(":") else
                              "right" if c.endswith(":") else "left" if c.startswith(":") else "")
            head, rows = cells(ln), []
            i += 2
            while i < n and lines[i].strip() and "|" in lines[i] and not interrupts(lines, i):
                r = cells(lines[i])
                rows.append((r + [""] * len(head))[:len(head)])
                i += 1
            blocks.append({"t": "table", "aligns": aligns, "head": head, "rows": rows})
            continue
        if QUOTE.match(ln):
            q = []
            while i < n and lines[i].strip():
                m = QUOTE.match(lines[i])
                q.append(m.group(1) if m else lines[i].strip())
                i += 1
            blocks.append({"t": "quote", "blocks": parse_blocks(q)[0]})
            continue
        if ITEM.match(ln):
            i = parse_list(lines, i, blocks)
            continue
        para = [ln.strip()]
        i += 1
        while i < n and lines[i].strip() and not interrupts(lines, i):
            para.append(lines[i].strip())
            i += 1
        blocks.append({"t": "p", "text": "\n".join(para)})
    return blocks, gap


def parse_list(lines, i, blocks):
    """the list starting at lines[i] -> blocks; returns the index after it"""
    n = len(lines)
    first = ITEM.match(lines[i]).group(2)
    ordered = first[-1] in ".)"
    key = first[-1] if ordered else first

    def sibling(ln):
        m = ITEM.match(ln)
        return m and (m.group(2)[-1] if m.group(2)[-1] in ".)" else m.group(2)) == key

    items, loose, blank_before = [], False, False
    while i < n and sibling(lines[i]):
        m = ITEM.match(lines[i])
        ind, mk, sp, rest = len(m.group(1)), m.group(2), m.group(3) or "", m.group(4) or ""
        if not rest.strip():
            w, body = ind + len(mk) + 1, [""]
        elif len(sp) > 4:
            w, body = ind + len(mk) + 1, [" " * (len(sp) - 1) + rest]
        else:
            w, body = ind + len(mk) + len(sp), [rest]
        fenced = bool(FENCE.match(body[0]))
        i += 1
        while i < n:
            c = lines[i]
            if not c.strip():
                body.append("")
            elif indent(c) >= w:
                body.append(c[w:])
                if FENCE.match(c[w:].lstrip()):
                    fenced = not fenced
            elif body[-1] == "" or fenced or ITEM.match(c) or interrupts(lines, i):
                break
            else:
                body.append(c.strip())            # a lazy continuation line
            i += 1
        trailing = 0
        while body and not body[-1]:
            body.pop()
            trailing += 1
        i -= trailing
        sub, gap = parse_blocks(body)
        items.append({"blocks": sub, "blank_before": blank_before})
        loose = loose or gap or (blank_before and len(items) > 1)
        j = i
        while j < n and not lines[j].strip():
            j += 1
        if j < n and sibling(lines[j]):
            blank_before = j > i
            i = j
        else:
            break
    start = int(first[:-1]) if ordered else 1
    blocks.append({"t": "list", "ordered": ordered, "start": start, "items": items, "loose": loose})
    return i


def walk(blocks):
    for b in blocks:
        yield b
        if b["t"] == "list":
            for it in b["items"]:
                yield from walk(it["blocks"])
        elif b["t"] == "quote":
            yield from walk(b["blocks"])


def texts(b):
    """the inline Markdown of one block (not of its children)"""
    if b["t"] in ("p", "h"):
        return [b["text"]]
    if b["t"] == "table":
        return b["head"] + [c for r in b["rows"] for c in r]
    return []


def size(blocks):
    return sum(len(t) for b in walk(blocks) for t in texts(b) + [b.get("text", "") if b["t"] == "code" else ""])


def split_at(blocks, level):
    """blocks -> (the blocks before the first heading of `level`, [the sections from each one])"""
    head, secs = [], []
    for b in blocks:
        if b["t"] == "h" and b["level"] == level:
            secs.append([b])
        elif secs:
            secs[-1].append(b)
        else:
            head.append(b)
    return head, secs


# ---------------------------------------------------------------- Markdown: inline
PUNCT = frozenset("!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~")
ENTITY = re.compile(r"&(?:#[0-9]{1,7}|#[xX][0-9a-fA-F]{1,6}|[A-Za-z][A-Za-z0-9]{1,31});")
TAG = re.compile(r"<(/?)([A-Za-z][A-Za-z0-9]*)((?:\s+[A-Za-z_:][-\w:.]*(?:\s*=\s*(?:\"[^\"]*\"|'[^']*'|[^\s\"'=<>`]+))?)*)\s*/?>")
ATTR = re.compile(r"([A-Za-z_:][-\w:.]*)(?:\s*=\s*(?:\"([^\"]*)\"|'([^']*)'|([^\s\"'=<>`]+)))?")
ANCHOR_TAG = re.compile(r"<a\s+(?:id|name)\s*=\s*[\"']([^\"']+)[\"']\s*>\s*</a>")
BARE_URL = re.compile(r"(?<![\w/])https?://[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+(?::\d+)?(?:[/?#][^\s<>\ue000\ue001]*)?")
STRONG = re.compile(r"\*\*(?=[^\s*])(.+?)(?<=[^\s*])\*\*", re.S)
EM = re.compile(r"(?<![*\w\\])\*(?=[^\s*])(.+?)(?<=[^\s*])\*(?![*\w])", re.S)
SLOT = re.compile("\ue000(\\d+)\ue001")
CLOSERS = {}


def closer(n):
    if n not in CLOSERS:
        CLOSERS[n] = re.compile("(?<!`)" + "`" * n + "(?!`)")
    return CLOSERS[n]


class NoTargets:
    """link targets for plain text: links become their text, images their alt text"""
    def href(self, url):
        return None

    def image(self, url):
        return None


class Inline:
    """inline Markdown -> HTML.  ctx.href(url) -> href or None (text only), ctx.image(url) ->
    (src, width, height) or None.  Code spans, escapes, entities, allowed tags, links and images
    become slots (private-use characters) first, so that escaping and emphasis never touch them."""

    def __init__(self, ctx):
        self.ctx = ctx

    def __call__(self, text, links=True):
        self.slots = []
        s = self.finish(self.spans(self.scan(text), links), links)
        while "\ue000" in s:
            s = SLOT.sub(lambda m: self.slots[int(m.group(1))][0], s)
        return s

    def keep(self, h, raw=""):
        self.slots.append((h, raw))
        return "\ue000%d\ue001" % (len(self.slots) - 1)

    def raw(self, s):
        """s with its slots back as source text (link targets, alt texts)"""
        return SLOT.sub(lambda m: self.raw(self.slots[int(m.group(1))][1]), s)

    def scan(self, t):
        out, i, n = [], 0, len(t)
        while i < n:
            c = t[i]
            if c == "\\" and i + 1 < n and t[i + 1] in PUNCT:
                out.append(self.keep(esc(t[i + 1]), t[i + 1]))
                i += 2
            elif c == "`":
                j = i
                while j < n and t[j] == "`":
                    j += 1
                m = closer(j - i).search(t, j)
                if m:
                    code = t[j:m.start()].replace("\n", " ")
                    if len(code) > 1 and code[0] == code[-1] == " " and code.strip():
                        code = code[1:-1]
                    out.append(self.keep("<code>" + esc(code) + "</code>", code))
                    i = m.end()
                else:
                    out.append(self.keep(t[i:j], t[i:j]))
                    i = j
            elif c == "&":
                m = ENTITY.match(t, i)
                if m and (m.group()[1] == "#" or m.group()[1:] in ENTITIES):
                    out.append(self.keep(m.group(), html.unescape(m.group())))
                    i = m.end()
                else:
                    out.append(c)
                    i += 1
            elif c == "<":
                m = TAG.match(t, i)
                h = self.tag(m, t) if m else None
                if h is not None:
                    out.append(self.keep(h[0]))
                    i = h[1]
                else:
                    out.append(c)
                    i += 1
            else:
                j = i + 1
                while j < n and t[j] not in "\\`&<":
                    j += 1
                out.append(t[i:j])
                i = j
        return "".join(out)

    def tag(self, m, t):
        """an allowed HTML tag -> (html, end), else None (shown as text)"""
        name = m.group(2).lower()
        if m.group(1):
            return None
        if name == "br":
            return "<br>", m.end()
        a = {k.lower(): v1 or v2 or v3 for k, v1, v2, v3 in ATTR.findall(m.group(3))}
        if name == "a" and "href" not in a and (a.get("id") or a.get("name")) and t.startswith("</a>", m.end()):
            ident = a.get("id") or a.get("name")
            if ident in getattr(self.ctx, "heading_ids", ()):
                return "", m.end() + 4                  # the heading next to it has that anchor already
            return '<a id="%s"></a>' % attr(ident), m.end() + 4
        if name == "img" and a.get("src"):
            return self.img(a["src"], a.get("alt", ""), a.get("title"), a.get("width"), a.get("height")), m.end()
        return None

    def img(self, url, alt, title=None, width=None, height=None):
        r = self.ctx.image(url)
        if r is None:
            return esc(alt)
        src, iw, ih = r
        if width and not height and width.isdigit() and iw:
            height = str(round(ih * int(width) / iw))
        elif not width and iw:
            width, height = str(iw), str(ih)
        h = '<img src="%s" alt="%s"' % (attr(src), attr(alt))
        h += (' width="%s"' % attr(width) if width else "") + (' height="%s"' % attr(height) if height else "")
        h += (' title="%s"' % attr(title) if title else "")
        return h + ' loading="lazy" decoding="async">'

    def spans(self, s, links):
        """links and images"""
        out, i = [], 0
        while True:
            j = s.find("[", i)
            if j < 0:
                out.append(s[i:])
                return "".join(out)
            end = self.bracket(s, j)
            d = self.dest(s, end + 2) if end > 0 and s.startswith("(", end + 1) else None
            if d is None:
                out.append(s[i:j + 1])
                i = j + 1
                continue
            url, title, after = d
            label = s[j + 1:end]
            if j - 1 >= i and s[j - 1] == "!":
                out.append(s[i:j - 1])
                out.append(self.keep(self.img(self.raw(url), self.text(label), title and self.raw(title))))
            else:
                out.append(s[i:j])
                inner = self.finish(self.spans(label, False), False)
                href = self.ctx.href(self.raw(url)) if links else None
                if href is None:
                    out.append(self.keep(inner))
                else:
                    t = ' title="%s"' % attr(self.raw(title)) if title else ""
                    out.append(self.keep('<a href="%s"%s>%s</a>' % (attr(href), t, inner)))
            i = after

    @staticmethod
    def bracket(s, j):
        depth = 0
        for k in range(j, len(s)):
            if s[k] == "[":
                depth += 1
            elif s[k] == "]":
                depth -= 1
                if not depth:
                    return k
        return -1

    @staticmethod
    def dest(s, k):
        """the (url "title") of a link from s[k] -> (url, title, index after ")") or None"""
        n = len(s)
        while k < n and s[k] in " \n":
            k += 1
        if k < n and s[k] == "<":
            e = s.find(">", k)
            if e < 0:
                return None
            url, k = s[k + 1:e], e + 1
        else:
            st, depth = k, 0
            while k < n and not s[k].isspace():
                if s[k] == "(":
                    depth += 1
                elif s[k] == ")":
                    if not depth:
                        break
                    depth -= 1
                k += 1
            url = s[st:k]
        while k < n and s[k] in " \n":
            k += 1
        title = None
        if k < n and s[k] in "\"'":
            e = s.find(s[k], k + 1)
            if e < 0:
                return None
            title, k = s[k + 1:e], e + 1
            while k < n and s[k] in " \n":
                k += 1
        return (url, title, k + 1) if k < n and s[k] == ")" else None

    def text(self, s):
        """plain text of inline Markdown with slots (alt texts)"""
        h = self.finish(s, False)
        while "\ue000" in h:
            h = SLOT.sub(lambda m: self.slots[int(m.group(1))][0], h)
        return html.unescape(re.sub(r"<[^>]+>", "", h))

    def finish(self, s, links):
        if links:
            s = BARE_URL.sub(self.autolink, s)
        s = esc(s)
        s = STRONG.sub(r"<strong>\1</strong>", s)
        return EM.sub(r"<em>\1</em>", s)

    def autolink(self, m):
        url = m.group()
        cut = len(url)
        while cut and url[cut - 1] in ".,;:!?*_'\")":
            if url[cut - 1] == ")" and url[:cut].count("(") >= url[:cut].count(")"):
                break
            cut -= 1
        return self.keep('<a href="%s">%s</a>' % (attr(url[:cut]), esc(url[:cut]))) + url[cut:]


def plain(md):
    """inline Markdown -> plain text (heading slugs, descriptions, the search index)"""
    return html.unescape(re.sub(r"<[^>]+>", "", Inline(NoTargets())(md)))


def slug(text):
    """GitHub's heading anchor (gendoc.py's rule; repeated ones get -1, -2 ...)"""
    return re.sub(r"[^\w\- ]", "", text.strip().lower()).replace(" ", "-")


def fslug(text):
    return re.sub(r"[^a-z0-9]+", "-", text.lower()).strip("-")[:60] or "page"


# ---------------------------------------------------------------- code colours
RUST_KW = frozenset("as async await break const continue crate dyn else enum extern false fn for if impl in let "
                    "loop match mod move mut pub ref return self Self static struct super trait true type union "
                    "unsafe use where while".split())
JS_KW = frozenset("async await break case catch class const continue default delete do else export extends false "
                  "finally for function if import in instanceof let new null of return switch this throw true try "
                  "typeof undefined var void while yield".split())
HIGHLIGHT = {
    "rust": (re.compile("|".join([
        r"(?P<c>//[^\n]*|/\*[\s\S]*?\*/)",
        r"(?P<s>(?<!\w)b?r(?P<h>#*)\"[\s\S]*?\"(?P=h)|(?<!\w)b?\"(?:\\[\s\S]|[^\"\\])*\""
        r"|(?<!\w)b?'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]{1,6}\}|[^\n])|[^'\\\n])')",
        r"(?P<l>'[A-Za-z_]\w*)",
        r"(?P<a>#!?\[[^\]\n]*\])",
        r"(?P<n>\b(?:0x[0-9A-Fa-f_]+|0b[01_]+|0o[0-7_]+|\d[\d_]*(?:\.\d[\d_]*)?(?:[eE][+-]?\d+)?)"
        r"(?:[iu](?:8|16|32|64|128|size)|f32|f64)?\b)",
        r"(?P<m>\b[A-Za-z_]\w*!(?=\s*[(\[{]))",
        r"(?P<i>\b[A-Za-z_]\w*\b)"])), RUST_KW),
    "sh": (re.compile(r"(?P<c>(?<!\S)#[^\n]*)|(?P<s>\"(?:\\.|[^\"\\\n])*\"|'[^'\n]*')"), frozenset()),
    "json": (re.compile(r"(?P<t>\"(?:\\.|[^\"\\])*\"(?=\s*:))|(?P<s>\"(?:\\.|[^\"\\])*\")"
                        r"|(?P<n>-?\b\d+(?:\.\d+)?(?:[eE][+-]?\d+)?\b)|(?P<k>\b(?:true|false|null)\b)"), frozenset()),
    "js": (re.compile(r"(?P<c>//[^\n]*|/\*[\s\S]*?\*/)|(?P<s>\"(?:\\.|[^\"\\\n])*\"|'(?:\\.|[^'\\\n])*'|`(?:\\[\s\S]|[^`\\])*`)"
                      r"|(?P<n>\b\d+(?:\.\d+)?\b)|(?P<i>\b[A-Za-z_$][\w$]*\b)"), JS_KW),
}
# test scripts (docs/guide/12-testing.md): "# text" and "#!only" are comments, #120 a widget, #RRGGBB a colour
HIGHLIGHT["uis"] = (re.compile(
    r"(?P<c>^[ \t]*\#(?=[ \t!]|$)[^\n]*)|(?P<s>\"(?:\\.|[^\"\\\n])*\")"
    r"|(?P<a>^[ \t]*only\b[^:\n]*:)|(?P<k>(?:^[ \t]*|(?<=: ))[a-z_][a-z_0-9]*\b(?!:))"
    r"|(?P<n>\#[0-9A-Fa-f]+\b|(?<![\w.])-?\d+\b)", re.M), frozenset())
HIGHLIGHT["syntax"] = (re.compile(r"(?P<k>^[ \t]*[a-z_][a-z_0-9]*)|(?P<s>\"[^\"\n]*\")|(?P<v>\b[A-Z][A-Z0-9_]*\b(?:\.png)?)"
                                  r"|(?P<c>[\[\]|]|\.\.\.)", re.M), frozenset())
HIGHLIGHT.update(rs=HIGHLIGHT["rust"], bash=HIGHLIGHT["sh"], shell=HIGHLIGHT["sh"], powershell=HIGHLIGHT["sh"],
                 ps1=HIGHLIGHT["sh"], javascript=HIGHLIGHT["js"], mjs=HIGHLIGHT["js"])


def highlight(code, lang):
    rx, kw = HIGHLIGHT.get(lang, (None, None))
    if rx is None:
        return esc(code)
    out, pos = [], 0
    for m in rx.finditer(code):
        cls = m.lastgroup
        if cls == "i":
            w = m.group()
            cls = ("k" if w in kw else None) if lang not in ("rust", "rs") else \
                "k" if w in kw else "n" if w.isupper() and len(w) > 1 else "t" if w[0].isupper() else None
        if cls is None:
            continue
        out.append(esc(code[pos:m.start()]))
        out.append('<span class="%s">%s</span>' % (cls, esc(m.group())))
        pos = m.end()
    out.append(esc(code[pos:]))
    return "".join(out)


# ---------------------------------------------------------------- blocks -> HTML
CALLOUT = re.compile(r"\*\*(?:(Note|Hinweis)|(Tip|Tipp)|(Warning|Achtung)):\*\*")
CODE_CELL = re.compile(r"`[^`]{1,36}`")


def render(blocks, inl, demote=0, tight=False, anchor="Link to this section"):
    out = []
    for b in blocks:
        t = b["t"]
        if t == "p":
            h = inl(b["text"])
            if h.strip():
                out.append(h if tight or re.fullmatch(r'<a id="[^"]*"></a>', h) else "<p>" + h + "</p>")
        elif t == "h":
            lv = max(1, min(6, b["level"] - demote))
            out.append('<h%d id="%s">%s<a class="hl" href="#%s" aria-label="%s">#</a></h%d>'
                       % (lv, attr(b["id"]), inl(b["text"]), attr(b["id"]), attr(anchor), lv))
        elif t == "code":
            cls = ' class="lang-%s"' % attr(b["lang"]) if b["lang"] else ""
            out.append('<pre class="code%s"><code%s>%s</code></pre>'
                       % (" syn" if b["lang"] == "syntax" else "", cls, highlight(b["text"], b["lang"])))
        elif t == "list":
            tag = "ol" if b["ordered"] else "ul"
            a = ' start="%d"' % b["start"] if b["ordered"] and b["start"] != 1 else ""
            a += ' class="items"' if b.get("api") else ""
            lis = []
            for it in b["items"]:
                ida = ' id="%s"' % attr(it["id"]) if it.get("id") else ""
                lis.append("<li%s>%s</li>" % (ida, render(it["blocks"], inl, demote, not b["loose"], anchor)))
            out.append("<%s%s>\n%s\n</%s>" % (tag, a, "\n".join(lis), tag))
        elif t == "table":
            def row(cs, cell):
                nw = cell == "td" and CODE_CELL.fullmatch(cs[0])        # one short `name`: not broken
                return "<tr>" + "".join('<%s%s%s>%s</%s>' % (
                    cell, ' class="nw"' if nw and not k else "", ' style="text-align:%s"' % al if al else "", inl(c), cell)
                    for k, (c, al) in enumerate(zip(cs, b["aligns"]))) + "</tr>"
            body = "\n".join(row(r, "td") for r in b["rows"])
            out.append('<div class="table"><table>\n<thead>%s</thead>\n<tbody>\n%s\n</tbody>\n</table></div>'
                       % (row(b["head"], "th"), body))
        elif t == "hr":
            out.append("<hr>")
        elif t == "quote":
            first = b["blocks"][0] if b["blocks"] else {}
            m = CALLOUT.match(first["text"]) if first.get("t") == "p" else None
            cls = ' class="call %s"' % ("info", "tip", "warn")[m.lastindex - 1] if m else ""
            out.append("<blockquote%s>\n%s\n</blockquote>" % (cls, render(b["blocks"], inl, demote, False, anchor)))
    return "\n".join(out)


# ---------------------------------------------------------------- the repository
LISTINGS = {}
LINE_ANCHOR = re.compile(r"L\d+(?:-L\d+)?")
EXTERNAL = re.compile(r"^(?:[A-Za-z][A-Za-z0-9+.-]*:|//)")


def repo_kind(rel):
    """'file' / 'dir' for a path of the repository (exact case, as GitHub sees it), else None"""
    if rel in ("", "."):
        return "dir"
    if rel.split("/")[0] in NOT_IN_REPO:
        return None
    p = ROOT
    for part in rel.split("/"):
        key = str(p)
        if key not in LISTINGS:
            try:
                LISTINGS[key] = frozenset(os.listdir(p))
            except OSError:
                LISTINGS[key] = frozenset()
        if part not in LISTINGS[key]:
            return None
        p = p / part
    return "dir" if p.is_dir() else "file"


def github(rel, kind="file", frag=""):
    if rel in ("", "."):
        return REPO
    url = "%s/%s/%s/%s" % (REPO, "tree" if kind == "dir" else "blob", BRANCH, quote(rel))
    if frag and LINE_ANCHOR.fullmatch(frag) and rel.lower().endswith(".md"):
        url += "?plain=1"
    return url + ("#" + frag if frag else "")


MD_ANCHORS = {}


def md_anchors(rel):
    """the heading anchors of a Markdown file of the repository that is not a page of the site"""
    if rel not in MD_ANCHORS:
        text = (ROOT / rel).read_bytes().decode("utf-8", "replace").replace("\r\n", "\n")
        seen = set(ANCHOR_TAG.findall(text))
        for b in walk(parse_blocks(text.split("\n"))[0]):
            if b["t"] == "h":
                s = base = slug(plain(b["text"]))
                k = 0
                while s in seen:
                    k += 1
                    s = "%s-%d" % (base, k)
                seen.add(s)
        MD_ANCHORS[rel] = seen
    return MD_ANCHORS[rel]


def png_size(path):
    with open(path, "rb") as f:
        head = f.read(24)
    if head[:8] == b"\x89PNG\r\n\x1a\n" and head[12:16] == b"IHDR":
        return struct.unpack(">II", head[16:24])
    return None, None


def relpath(page, target):
    """href from the page at `page` to the file `target` (both normalized, relative to the site root)"""
    a, b = page.split("/")[:-1], target.split("/")
    k = 0
    while k < len(a) and k < len(b) - 1 and a[k] == b[k]:
        k += 1
    return "../" * (len(a) - k) + "/".join(b[k:])


def site_path(rel):
    """where a file of the repository lands in the output: the website has the output in its docs/ folder"""
    return rel[5:] if rel.startswith("docs/") else rel


def lang_badge(lang, ui="en"):
    """the mark of a document in another language than the page around it"""
    name = UI[ui]["badge"].get(lang)
    return '<span class="lang" title="%s">%s</span>' % (name, lang) if name else ""


def doc_text(src, title, line, ui):
    """a document's title and line on the pages of the language `ui`"""
    return GERMAN.get(src, (title, line)) if ui == "de" else (title, line)


# ---------------------------------------------------------------- pages
class Doc:
    """one Markdown file: blocks with GitHub anchors on every heading"""

    def __init__(self, src, title, group, lang, of=None):
        self.src, self.title, self.group, self.lang = src, title, group, lang
        self.of = of or src         # the document of DOCS it belongs to
        text = (ROOT / src).read_bytes().decode("utf-8").replace("\r\n", "\n")
        self.blocks = parse_blocks(text.split("\n"))[0]
        seen = set()
        for b in walk(self.blocks):
            if b["t"] == "h":
                b["plain"] = plain(b["text"])
                s = base = slug(b["plain"])
                k = 0
                while s in seen:
                    k += 1
                    s = "%s-%d" % (base, k)
                seen.add(s)
                b["id"] = s
        self.heading_ids = seen


class Page:
    def __init__(self, path, nav, doc, blocks, demote=0, parent=None):
        self.path, self.nav, self.doc, self.blocks, self.demote = path, nav, doc, blocks, demote
        self.parent, self.kids = parent, []
        if parent:
            parent.kids.append(self)
        self.items = []             # API items: (shown name, kind, anchor)
        self.heads = []             # (level, anchor, text) of the headings on the page
        self.body = self.desc = ""
        self.extra = ""             # HTML after the text: the list of sub pages
        self.prev = self.next = None
        self.ui = "en"              # the language of the page's surroundings (UI)
        self.alt = {}               # {language: the same page in it}, with the page itself; empty: no translation

    def chain(self):
        p, out = self, []
        while p:
            out.append(p)
            p = p.parent
        return out

    def full_title(self):
        return " · ".join(p.nav for p in self.chain())


class Ctx:
    """link and image targets of the Markdown file `src` shown on the page `page`"""

    def __init__(self, site, src, page):
        self.site, self.src, self.page = site, src, page
        self.heading_ids = site.docs[src].heading_ids

    def href(self, url):
        return self.site.href(self.src, self.page, url)

    def image(self, url):
        return self.site.image(self.src, self.page, url)


def item_key(sig):
    """'pub const fn new(..)' -> ('fn', 'new'); 'main!(..)' -> ('macro', 'main'); else None"""
    s = re.sub(r"^pub(?:\([^)]*\))?\s+", "", sig.strip())
    s = re.sub(r"^(?:(?:const|async|unsafe|default|extern(?:\s+\"[^\"]*\")?)\s+)+(?=fn\b)", "", s)
    m = re.match(r"(fn|struct|enum|union|trait|type|static|const|mod)\s+(?:mut\s+)?([A-Za-z_]\w*)", s)
    if m:
        return m.group(1), m.group(2)
    m = re.match(r"([A-Za-z_]\w*)!", s)
    return ("macro", m.group(1)) if m else None


def impl_type(sig):
    """'impl<'a> Sp<'a>' -> 'Sp'; 'impl Style for WinUi' -> 'WinUi'"""
    s = re.sub(r"^(?:unsafe\s+)?impl\s*", "", sig.strip())
    if s.startswith("<"):
        depth = 0
        for k, c in enumerate(s):
            depth += (c == "<") - (c == ">")
            if not depth:
                s = s[k + 1:]
                break
    if " for " in s:
        s = s.rsplit(" for ", 1)[1]
    m = re.match(r"\s*(?:&\s*)?(?:dyn\s+)?([\w:]+)", s)
    return m.group(1).split("::")[-1] if m else None


def describe(blocks, fallback):
    for b in walk(blocks):
        if b["t"] == "p":
            t = " ".join(plain(b["text"]).split())
            if len(t) >= 40:
                return t if len(t) <= 180 else t[:177].rsplit(" ", 1)[0] + " …"
    return fallback


class Site:
    def __init__(self, out):
        self.out = Path(out).resolve()
        self.docs = {}              # src -> Doc
        self.top = []               # the pages of DOCS (with their kids)
        self.split = {}             # chapter file of the guide -> the names of its sections' pages
        self.translated = {}        # language -> {source of DOCS: the first page of its translation}
        self.pages = []             # every page in reading order (not the start pages)
        self.anchors = {}           # src -> {anchor: page path}
        self.main = {}              # src -> its first page
        self.images = {}            # repository path of every image shown -> (width, height)
        self.errors, self.notes = [], []
        self.ahead = last_release((ROOT / "CHANGELOG.md").read_text(encoding="utf-8"))
        self.links = 0
        self.files = []             # what was written (site paths)

    # ---- reading and splitting
    def load(self):
        for src, title, group, lang, _ in DOCS:
            if not (ROOT / src).is_file():
                raise SiteError(f"{src} (in the DOCS table of tools/site.py) does not exist")
            d = self.docs[src] = Doc(src, title, group, lang)
            base = site_path(src[:-3])
            if src == GUIDE:
                self.top.append(self.load_guide(d, "en"))
            elif src == "docs/API.md":
                self.top.append(self.split_api(d, base))
            else:
                self.top.append(Page(base + ".html", title, d, d.blocks))
        order = []

        def visit(p, out):
            out.append(p)
            for k in p.kids:
                visit(k, out)
        for p in self.top:
            visit(p, order)
        chains = [order]
        for lang in UI:
            if lang != "en":
                chains.append([])
                visit(self.load_translation(lang), chains[-1])
        for chain in chains:
            for a, b in zip(chain, chain[1:]):
                a.next, b.prev = b, a
        self.pages = [p for chain in chains for p in chain]
        for p in self.pages:
            amap = self.anchors.setdefault(p.doc.src, {})
            self.main.setdefault(p.doc.src, p.path)
            for b in walk(p.blocks):
                if b["t"] == "h":
                    amap[b["id"]] = p.path
                    lv = b["level"] - p.demote
                    if 2 <= lv <= 4:
                        p.heads.append((lv, b["id"], b["plain"]))
                for t in texts(b):
                    for a in ANCHOR_TAG.findall(t):
                        amap[a] = p.path
            if p.doc.src == "docs/API.md":
                self.api_items(p)

    def load_guide(self, d, lang):
        """the pages of the guide in one language: docs/GUIDE.md and its chapters, large ones split -> its first page"""
        folder = GUIDE_DIRS[lang][1]
        there = "" if lang == "en" else lang + "/"
        index = Page(there + "GUIDE.html", d.title, d, d.blocks)
        names = set()
        for file in guide_chapters(lang):
            src = "%s/%s" % (folder, file)
            c = self.docs[src] = Doc(src, d.title, d.group, lang, GUIDE)
            if not c.blocks or c.blocks[0]["t"] != "h" or c.blocks[0]["level"] != 1:
                raise SiteError(f"{src} does not start with # N. TITLE")
            names.add(file[:-3])
            cp = Page("%sguide/%s.html" % (there, file[:-3]), chapter_nav(c.blocks[0]["plain"]), c, c.blocks, parent=index)
            if any(b["t"] == "h" and b["level"] == 2 for b in c.blocks) and (
                    size(c.blocks) > GUIDE_PAGE_LIMIT if lang == "en" else self.split[file]):
                cp.blocks, subs = split_at(c.blocks, 2)
                if lang != "en" and len(subs) != len(self.split[file]):
                    raise SiteError(f"{src}: {len(subs)} sections, the English chapter has {len(self.split[file])}")
                made = []
                for k, sub in enumerate(subs):              # a translation's page has the original's name
                    name = file[:3] + fslug(sub[0]["plain"]) if lang == "en" else self.split[file][k]
                    while name in names:
                        name += "-x"
                    names.add(name)
                    made.append(name)
                    Page("%sguide/%s.html" % (there, name), sub[0]["plain"], c, sub, demote=1, parent=cp)
                if lang == "en":
                    self.split[file] = made
            elif lang == "en":
                self.split[file] = []
        return index

    def load_translation(self, lang):
        """the guide in another language: the same pages as the English one, below LANG/ -> its first page"""
        orig = next(p for p in self.top if p.doc.src == GUIDE)
        src = GUIDE_DIRS[lang][0]
        if not (ROOT / src).is_file():
            raise SiteError(f"{src} does not exist")
        d = self.docs[src] = Doc(src, doc_text(GUIDE, orig.doc.title, "", lang)[0], orig.doc.group, lang, GUIDE)
        if guide_chapters(lang) != guide_chapters("en"):
            raise SiteError("%s: the chapters are not those of %s: %s" % (GUIDE_DIRS[lang][1], GUIDE_DIRS["en"][1], ", ".join(
                sorted(set(guide_chapters(lang)) ^ set(guide_chapters("en"))))))
        first = self.load_guide(d, lang)

        def twin(p, q):
            q.ui = lang
            p.alt = q.alt = {"en": p, lang: q}
            for a, b in zip(p.kids, q.kids):
                twin(a, b)
        twin(orig, first)
        for p, q in zip([orig] + orig.kids, [first] + first.kids):
            self.errors += translation_problems(p.doc, q.doc)
        self.translated.setdefault(lang, {})[GUIDE] = first
        return first

    def split_api(self, d, base):
        head, crates = split_at(d.blocks, 2)
        while crates and crates[0][0]["plain"] == "Contents":
            head += crates.pop(0)
        index = Page(base + ".html", d.title, d, head)
        folder = base.lower()
        for sec in crates:
            crate = sec[0]["plain"]
            cname = re.sub(r"[^A-Za-z0-9_]+", "-", crate)
            cp = Page("%s/%s.html" % (folder, cname), crate, d, sec, demote=1, parent=index)
            if size(sec) <= API_PAGE_LIMIT:
                continue
            cp.blocks, subs = split_at(sec, 3)
            names = set()

            def name_of(h):
                t = re.sub(r"^%s(?:/|\s+)" % re.escape(crate), "", h).replace(".rs", "")
                n = fslug(t)
                while n in names:
                    n += "-x"
                names.add(n)
                return "%s/%s--%s.html" % (folder, cname, n)
            for sub in subs:
                sp = Page(name_of(sub[0]["plain"]), sub[0]["plain"], d, sub, demote=2, parent=cp)
                if size(sub) > API_PAGE_LIMIT and any(b["t"] == "h" and b["level"] == 4 for b in sub):
                    sp.blocks, files = split_at(sub, 4)
                    for f in files:
                        Page(name_of(f[0]["plain"]), f[0]["plain"], d, f, demote=3, parent=sp)
        return index

    def api_items(self, page):
        """anchors for the items of an API page: #fn.name, #struct.Name, #Type.method"""
        used, impl = set(), None
        for b in page.blocks:
            if b["t"] == "p":
                m = re.fullmatch(r"\*\*`([^`]*)`\*\*", b["text"].strip())
                impl = impl_type(m.group(1)) if m and re.match(r"(?:unsafe\s+)?impl\b", m.group(1)) else None
                continue
            if b["t"] != "list":
                impl = None
                continue
            member = impl
            for it in b["items"]:
                if it["blank_before"]:
                    member = None
                first = it["blocks"][0] if it["blocks"] else None
                m = re.match(r"\*\*`([^`]+)`\*\*", first["text"]) if first and first["t"] == "p" else None
                key = m and item_key(m.group(1))
                if not key:
                    continue
                kind, name = key
                ident = base = "%s.%s" % (member or kind, name)
                k = 1
                while ident in used:
                    k += 1
                    ident = "%s-%d" % (base, k)
                used.add(ident)
                it["id"] = ident
                b["api"] = True
                page.items.append(("%s::%s" % (member, name) if member else name,
                                   "method" if member and kind == "fn" else kind, ident))
            impl = None

    # ---- link targets
    def href(self, src, page, url):
        self.links += 1
        if EXTERNAL.match(url):
            return url
        path, _, frag = url.partition("#")
        if path:
            target = posixpath.normpath(posixpath.join(posixpath.dirname(src), unquote(path)))
            if target == ".." or target.startswith("../") or path.startswith("/"):
                self.notes.append(f"{src}: the link {url} leaves the repository (shown as text)")
                return None
            target = "" if target == "." else target
        else:
            target = src
        if target in self.anchors and not (frag and LINE_ANCHOR.fullmatch(frag)):
            dest = self.main[target]
            if frag:
                dest = self.anchors[target].get(frag)
                if dest is None:
                    self.errors.append(f"{src}: the link {url}: {target} has no anchor #{frag}")
                    dest = self.main[target]
            h = "" if dest == page else relpath(page, dest)
            return h + ("#" + frag if frag else "") or "#"
        kind = repo_kind(target)
        if kind is None:
            self.errors.append(f"{src}: the link {url}: {target} is not in the repository")
            return None
        if kind == "file" and target.lower().endswith(IMAGE_TYPES):
            self.add_image(target)
            return relpath(page, site_path(target))
        if frag and kind == "file" and target.endswith(".md") and not LINE_ANCHOR.fullmatch(frag) \
                and frag not in md_anchors(target):
            self.errors.append(f"{src}: the link {url}: {target} has no heading #{frag}")
        return github(target, kind, frag)

    def image(self, src, page, url):
        if EXTERNAL.match(url):
            return url, None, None
        target = posixpath.normpath(posixpath.join(posixpath.dirname(src), unquote(url)))
        if repo_kind(target) != "file" or not target.lower().endswith(IMAGE_TYPES):
            self.errors.append(f"{src}: the image {url} is missing ({target})")
            return None
        w, h = self.add_image(target)
        return relpath(page, site_path(target)), w, h

    def add_image(self, target):
        if target not in self.images:
            self.images[target] = png_size(ROOT / target) if target.lower().endswith(".png") else (None, None)
        return self.images[target]

    # ---- rendering
    def render_pages(self):
        for p in self.pages:
            inl = Inline(Ctx(self, p.doc.src, p.path))
            p.body = render(p.blocks, inl, p.demote, anchor=UI[p.ui]["anchor"])
            guide = is_guide(p)
            if p.kids and p.parent or p.kids and not guide and p.doc.src != "docs/API.md":     # these two have contents
                lis = "".join('<li><a href="%s">%s</a></li>' % (attr(relpath(p.path, k.path)), inl(k.blocks[0]["text"], False))
                              for k in p.kids)
                p.extra = '<h2 class="sub">%s</h2>\n<ul class="subpages">%s</ul>' % (
                    UI[p.ui]["chapter" if guide else "sections"], lis)
            chain = [q.nav for q in p.chain()[::-1]]          # API reference, crate, section ...
            fallback = "JFLib %s: %s" % (chain[0], " – ".join(chain[1:])) if p.parent else "JFLib: " + p.doc.title
            p.desc = describe(p.blocks, fallback)

    def first(self, src, ui, page):
        """the href from `page` to the document `src`, on German pages to its German version if there is one"""
        q = self.translated.get(ui, {}).get(src)
        return relpath(page, q.path if q else self.main[src])

    def home(self, ui="en"):
        """index.html, de/index.html: the way into the docs, from the table DOCS"""
        words = UI[ui]
        home = Page("index.html" if ui == "en" else ui + "/index.html", words["docs"], None, [])
        home.ui = ui

        def entry(e):
            src, title, _, lang, line = e
            title, line = doc_text(src, title, line, ui)
            own = src in self.translated.get(ui, {})
            return attr(self.first(src, ui, home.path)), esc(title), "" if own else lang_badge(lang, ui), esc(line)
        entries = {e[0]: e for e in DOCS}
        tiles = ['<a class="%s" href="%s"><b>%s%s</b><span>%s</span></a>' % ((cls,) + entry(entries[src])) for src, cls in TILES]
        tiled = {src for src, _ in TILES}

        def caps(rows):
            return '<div class="caps">%s</div>' % "".join(
                '<a class="cap" href="%s"><b>%s%s</b><span>%s</span></a>' % entry(e) for e in rows if e[0] not in tiled)
        home.body = ('<section class="page-hero"><div class="wrap"><h1>%s</h1><p class="lede">%s</p>%s<div class="tiles">%s</div>'
                     '</div></section>\n<section class="hub"><div class="wrap"><h2>%s</h2>%s<h2>%s</h2>%s</div></section>'
                     % (words["home-h1"], words["home-lede"].format(site=attr(website_root(home))), self.state(home), "".join(tiles),
                        words["home-guides"], caps(e for e in DOCS if e[2] != "Apps"),
                        words["home-apps"], caps(e for e in DOCS if e[2] == "Apps")))
        home.desc = words["home-desc"]
        home.title = words["home-title"]
        return home

    def state(self, page):
        """the line that says that the docs may be ahead of the last release, or nothing"""
        if not self.ahead or page.doc and page.doc.group not in STATE_GROUPS:
            return ""
        return '<p class="state">%s</p>' % UI[page.ui]["state"].format(
            version=esc(self.ahead), badge=lang_badge("en", page.ui), log=attr(relpath(page.path, self.main["CHANGELOG.md"]) + "#unreleased"))

    # ---- output
    def write(self):
        prepare(self.out)
        homes = {ui: self.home(ui) for ui in UI}
        for h in homes.values():
            h.alt = homes
            self.put(h.path, self.page_html(h))
        for p in self.pages:
            self.put(p.path, self.page_html(p))
        for old, new in MOVED.items():
            self.put(old + ".html", MOVED_PAGE.format(name=new, url=attr(SITE_URL + "guide/" + new + ".html")))
        self.put("assets/site.css", site_css())
        self.put("assets/site.js", SITE_JS)
        self.put("assets/favicon.svg", FAVICON)
        self.put("assets/search-index.js", self.search_index())
        for img in sorted(self.images):
            self.put(site_path(img), (ROOT / img).read_bytes())
        self.put(MARKER, "The docs written by tools/site.py; the next run replaces this folder.\n")

    def put(self, rel, data):
        p = (self.out / rel).resolve()
        if self.out not in p.parents:
            raise SiteError(f"refusing to write {rel} outside the output folder")
        if rel in self.files:
            raise SiteError(f"two files of the repository land at {rel}")
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(data if isinstance(data, bytes) else data.encode("utf-8"))
        self.files.append(rel)

    def search_index(self):
        """{pages: [[path, title, language]], entries: [[text, kind, page, anchor]]}; an item's anchor is 0
        when it follows from its name (Type::name -> Type.name, else kind.name), as site.js derives it; a
        page's language is there only when it has a translation: site.js shows the one of the reader's"""
        pages, entries = [], []
        for i, ui in enumerate(UI):
            pages.append(["index.html" if ui == "en" else ui + "/index.html", UI[ui]["docs"], ui])
            entries.append([UI[ui]["docs"], "page", i, ""])
        for i, p in enumerate(self.pages, len(UI)):
            pages.append([p.path, p.full_title()] + ([p.ui] if p.alt else []))
            entries.append([p.nav, "page", i, ""])
            entries += [[t, "section", i, a] for lv, a, t in p.heads]
            for n, k, a in p.items:
                derived = n.replace("::", ".") if "::" in n else "%s.%s" % (k, n)
                entries.append([n, k, i, 0 if a == derived else a])
        data = json.dumps({"pages": pages, "entries": entries}, ensure_ascii=False, separators=(",", ":"))
        return "window.JFLIB_SEARCH=%s;\n" % data

    def sidebar(self, page):
        ui, words = page.ui, UI[page.ui]
        cur = set(id(p) for p in page.chain())

        def item(p, label=None):
            a = ' aria-current="page"' if p is page else ""
            if ui == "en" and not page.alt and p.alt:       # a page without German: site.js leads German readers back
                a += ' data-de="%s"' % attr(relpath(page.path, p.alt["de"].path))
            badge = lang_badge(p.doc.lang, ui) if not p.parent else ""
            h = '<li><a href="%s"%s>%s%s</a>' % (attr(relpath(page.path, p.path)), a, esc(label or p.nav), badge)
            if p.kids and id(p) in cur:
                h += "<ul>%s</ul>" % "".join(item(k) for k in p.kids)
            return h + "</li>"
        out = ['<nav id="jf-nav" class="sidebar" aria-label="%s">' % attr(words["nav"])]
        for g in GROUPS:
            lis = []
            for p in self.top:
                if p.doc.group == g:
                    own = self.translated.get(ui, {}).get(p.doc.src)
                    lis.append(item(own or p, None if own else doc_text(p.doc.src, p.nav, "", ui)[0]))
            if g == "Start":
                a = "" if page.alt else ' data-de="%s"' % attr(relpath(page.path, "de/index.html"))
                lis.insert(0, '<li><a href="%s"%s>%s</a></li>' % (attr(relpath(page.path, "index.html" if ui == "en" else ui + "/index.html")),
                                                                  a, esc(words["overview"])))
            out.append('<p class="grp">%s</p><ul>%s</ul>' % (esc(words["groups"].get(g, g)), "".join(lis)))
        out.append("</nav>")
        return "\n".join(out)

    def lang_menu(self, page):
        """the language menu of the top bar (as the website's): the page in the other language, or that there is none"""
        rows = []
        here = page.ui if page.alt or page.doc is None else page.doc.lang
        for lang in UI:
            name = UI[lang]["name"]
            if lang in page.alt:
                rows.append('<li><a href="%s" hreflang="%s" lang="%s" data-lang="%s"%s>%s</a></li>' % (
                    attr(relpath(page.path, page.alt[lang].path)), lang, lang, lang, ' aria-current="true"' if lang == here else "", name))
            elif lang == here:
                rows.append('<li><a href="#jf-main" aria-current="true">%s</a></li>' % name)
            else:
                rows.append('<li><span class="off">%s <small>%s</small></span></li>' % (name, esc(UI[page.ui]["missing"])))
        return ('<details class="langs"><summary aria-label="%s: %s">%s<span>%s</span></summary><ul>%s</ul></details>'
                % (attr(UI[page.ui]["language"]), UI[here]["name"], ICONS["globe"], here.upper(), "".join(rows)))

    def page_html(self, p):
        root = "../" * p.path.count("/")
        words = UI[p.ui]
        home = p.doc is None
        if home:
            title, button, content = p.title, "", '<main id="jf-main">\n%s\n</main>' % p.body
        else:
            title = p.full_title() + " · JFLib"
            button = ('<button class="icon-btn" id="jf-menu" type="button" aria-label="%s" aria-expanded="false" '
                      'aria-controls="jf-nav">%s</button>\n    ' % (attr(words["drawer"]), ICONS["menu"]))
            main = []
            crumbs = p.chain()[1:][::-1]
            if crumbs:
                main.append('<nav class="crumbs" aria-label="%s">%s</nav>' % (attr(words["crumbs"]), " › ".join(
                    '<a href="%s">%s</a>' % (attr(relpath(p.path, c.path)), esc(c.nav)) for c in crumbs)))
            main += filter(None, [self.state(p)])
            lang = p.doc.lang
            if lang != p.ui:
                main.append('<p class="note">%s</p>' % words["foreign"].format(src="<code>%s</code>" % esc(p.doc.src)))
            la = ' lang="%s"' % lang if lang != p.ui else ""
            cls = " api" if p.doc.src == "docs/API.md" else " guide" if is_guide(p) else ""
            if is_guide(p) and p.parent and p.kids:             # anchors that moved to the pages of the sections (site.js)
                moved = {a: relpath(p.path, k.path) for k in p.kids for b in walk(k.blocks) if b["t"] == "h" for a in [b["id"]]}
                main.append('<script type="application/json" id="jf-moved">%s</script>' % json.dumps(
                    moved, ensure_ascii=False, separators=(",", ":")).replace("<", "\\u003c"))
            main.append('<article class="doc%s"%s>\n%s\n%s\n</article>' % (cls, la, p.body, p.extra))
            pager = []
            for cls, q in (("prev", p.prev), ("next", p.next)):
                if q:
                    pager.append('<a class="%s" href="%s"><span>%s</span>%s</a>' % (
                        cls, attr(relpath(p.path, q.path)), esc(words[cls]), esc(q.nav)))
            if pager:
                main.append('<nav class="pager" aria-label="%s">%s</nav>' % (attr(words["pager"]), "".join(pager)))
            main.append('<p class="source">%s</p>' % words["source"].format(
                link='<a href="%s">%s</a>' % (attr(github(p.doc.src)), esc(p.doc.src))))
            toc = ""
            heads = [h for h in p.heads if h[0] <= 3]
            if len(heads) >= 2:
                toc = '<aside class="toc" aria-label="%s"><p>%s</p><ul>%s</ul></aside>' % (
                    attr(words["toc"]), esc(words["toc"]),
                    "".join('<li class="l%d"><a href="#%s">%s</a></li>' % (lv, attr(a), esc(t)) for lv, a, t in heads))
            content = ('<div class="layout%s">\n%s\n<div class="scrim" id="jf-scrim"></div>\n<main id="jf-main" class="main">\n'
                       '%s\n</main>\n%s\n</div>' % (" has-toc" if toc else "", self.sidebar(p), "\n".join(main), toc))
        alternates = "".join('<link rel="alternate" hreflang="%s" href="%s">\n' % (code, attr(SITE_URL + quote(p.alt[lang].path)))
                             for code, lang in [(x, x) for x in p.alt] + [("x-default", "en")]) if p.alt else ""
        site = website_root(p)
        menu = "".join('\n      <a href="%s%s">%s</a>' % (site, f, esc(w)) for f, w in zip(WEBSITE_PAGES[1:6], words["menu"]))
        mit, apache = ('<a href="%s">%s</a>' % (github("LICENSE-" + n), esc(w)) for n, w in zip(("MIT", "APACHE"), words["licenses"]))
        notices, legal, privacy = map(esc, words["foot"])
        return PAGE.format(
            lang=p.ui, title=esc(title), desc=attr(p.desc), alternates=alternates, root=root, site=site, skip=esc(words["skip"]),
            brand=attr(words["brand"]), main=attr(words["main"]), menu=menu, docs=esc(words["menu"][5]),
            home="index.html" if p.ui == "en" else p.ui + "/index.html", current="page" if home else "true", menu_button=button,
            lang_menu=self.lang_menu(p), search=attr(words["search"]), search_label=attr(words["search-label"]),
            theme=attr(words["theme"]), content=content,
            foot='%s <a href="%s">%s</a> · <a href="%slegal.html">%s</a> · <a href="%sprivacy.html">%s</a>' % (
                words["license"].format(mit=mit, apache=apache), attr(relpath(p.path, self.main["THIRD_PARTY_NOTICES.md"])),
                notices, site, legal, site, privacy),
            hint=attr(relpath(p.path, p.alt["de"].path)) if p.ui == "en" and p.alt else "", repo=REPO, icons=ICONS)


def chapter_nav(title):
    """a chapter's name in the navigation: "33. Sound: streams, short sounds" -> "33. Sound\""""
    return title.partition(": ")[0]


def is_guide(p):
    return p.doc is not None and p.doc.of == GUIDE


def guide_chapters(lang="en"):
    """the file names of the guide's chapters, in order"""
    return sorted(p.name for p in (ROOT / GUIDE_DIRS[lang][1]).glob("[0-9][0-9]-*.md"))


def last_release(text):
    """the version a CHANGELOG.md released last when it has entries under [Unreleased], else None: then
    the docs describe that release"""
    return None if changelog.without_entries(text) else next(iter(changelog.releases(text)), None)


def website_root(p):
    """from a page of the output to the website's pages in the page's language (with the last /)"""
    return "../" * (p.path.count("/") + 1) + ("" if p.ui == "en" else p.ui + "/")


# ---------------------------------------------------------------- translations
CODE_WORD = re.compile(r"(?<!`)(`+)(?!`)(.+?)(?<!`)\1(?!`)", re.S)
SHELLS = ("sh", "bash", "shell", "powershell", "ps1")
# the comments of a code block's language: a translation may have its own, the rest is the same
COMMENT = {**dict.fromkeys(("rust", "rs", "js", "javascript", "mjs"), r"//[^\n]*|/\*[\s\S]*?\*/"), "uis": r"^[ \t]*#(?=[ \t]|$)[^\n]*",
           **dict.fromkeys(("sh", "bash", "shell", "powershell", "ps1", "toml", "ini", "text"),
                           r"(?:^|(?<=[ \t]))#(?=[ \t]|$)[^\n]*")}


UIS_COMMENT = re.compile(r'^(?![ \t]*#)(?:[^"#\n]|"(?:\\.|[^"\\\n])*"|#(?![ \t]))*[ \t]#(?=[ \t])[^\n]*', re.M)


def uis_problems(doc):
    """test scripts with a comment after a command: the script language has comments on lines of their own only"""
    return [f"{doc.src}: a comment after a command of a test script (give it a line of its own): {m.group().strip()}"
            for b in walk(doc.blocks) if b["t"] == "code" and b["lang"] == "uis" for m in UIS_COMMENT.finditer(b["text"])]


def outline(doc):
    """a document's blocks by heading -> [(the heading, its level, the tables' sizes, the code blocks without
    their comments, the set of `code` words)]"""
    out = [["(the beginning)", 0, [], [], set()]]
    for b in walk(doc.blocks):
        if b["t"] == "h":
            out.append([b["plain"], b["level"], [], [], set()])
        elif b["t"] == "table":
            out[-1][2].append((len(b["head"]), len(b["rows"])))
        elif b["t"] == "code":
            rx = COMMENT.get(b["lang"])
            strings = r'"(?:\\.|[^"\\\n])*"' + (r"|'[^'\n]*'" if b["lang"] in SHELLS else "")     # no comments in them
            text = re.sub("(" + strings + ")|" + rx, lambda m: m.group(1) or "", b["text"], flags=re.M) if rx else b["text"]
            out[-1][3].append((b["lang"], [ln.rstrip() for ln in text.split("\n") if ln.strip()]))
        for t in texts(b):
            out[-1][4].update(" ".join(m.group(2).split()) for m in CODE_WORD.finditer(t))
    return out


def translation_problems(orig, trans):
    """where the translation does not say what the original says: headings, tables, code blocks, `code` words"""
    a, b = outline(orig), outline(trans)
    la, lb = [x[1] for x in a], [x[1] for x in b]
    if la != lb:
        k = next((i for i, (x, y) in enumerate(zip(la, lb)) if x != y), min(len(la), len(lb)))
        name = lambda o: o[k][0] if k < len(o) else "(the end)"
        return [f"{trans.src}: its headings are not those of {orig.src}: heading {k} is \"{name(b)}\" there, \"{name(a)}\" in the original"]
    out = []
    for (h, _, ta, ca, wa), (g, _, tb, cb, wb) in zip(a, b):
        at = f"{trans.src}: \"{g}\" (\"{h}\" in {orig.src})"
        if ta != tb:
            out.append(f"{at}: tables (columns, rows) {tb}, the original has {ta}")
        if ca != cb:
            k = next((i for i, (x, y) in enumerate(zip(ca, cb)) if x != y), min(len(ca), len(cb)))
            out.append(f"{at}: {len(cb)} code blocks, {len(ca)} in the original; the first that differs is number {k + 1}")
        if wa != wb:
            some = lambda s: ", ".join("`%s`" % x for x in sorted(s)[:6]) or "nothing"
            out.append(f"{at}: `code` missing: {some(wa - wb)}; `code` the original does not have: {some(wb - wa)}")
    return out


def prepare(out):
    """empty the output folder; only one that is empty or that this tool wrote"""
    if out == ROOT or out in ROOT.parents or out.anchor == str(out):
        raise SiteError(f"refusing to use {out} as the output folder")
    if out.exists():
        if not out.is_dir():
            raise SiteError(f"{out} is a file")
        entries = sorted(out.iterdir())
        if entries and not (out / MARKER).is_file():
            raise SiteError(f"{out} is not empty and holds no site of tools/site.py ({MARKER}); pick another --out")
        for e in entries:
            if e.is_dir() and not e.is_symlink():
                shutil.rmtree(e)
            else:
                e.unlink()
    out.mkdir(parents=True, exist_ok=True)


def build(out):
    site = Site(out)
    site.load()
    site.render_pages()
    site.write()
    return site


# ---------------------------------------------------------------- the look
# Top bar, footer, colours and type are the website's (src/layout.html and src/site.css of
# jflibWebsite); what changes there changes here.
THEME_BOOT = ('try{var t=localStorage.getItem("jflib-theme");if(t==="dark"||t==="light")'
              'document.documentElement.setAttribute("data-theme",t)}catch(e){}')
ICONS = {
    "mark": '<svg viewBox="0 0 100 100" style="color:var(--square)"><rect width="100" height="100" rx="20" '
            'fill="currentColor"/></svg><svg viewBox="0 0 100 100" style="color:var(--circle)"><circle cx="50" cy="50" '
            'r="50" fill="currentColor"/></svg><svg viewBox="0 0 100 100" style="color:var(--star)"><polygon points='
            '"50,2 63,36 100,38 71,60 81,97 50,75 19,97 29,60 0,38 37,36" fill="currentColor"/></svg>',
    "search": '<svg viewBox="0 0 16 16" aria-hidden="true"><path fill="currentColor" d="M10.7 11.8a6 6 0 1 1 1.1-1.1'
              'l3 3a.8.8 0 1 1-1.1 1.1zM11.5 7a4.5 4.5 0 1 0-9 0 4.5 4.5 0 0 0 9 0"/></svg>',
    "globe": '<svg viewBox="0 0 24 24" aria-hidden="true"><g fill="none" stroke="currentColor" stroke-width="1.8"><circle '
             'cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c2.6 2.6 3.8 5.6 3.8 9s-1.2 6.4-3.8 9c-2.6-2.6-3.8-5.6-3.8-9S9.4 '
             '5.6 12 3z"/></g></svg>',
    "menu": '<svg viewBox="0 0 16 16" aria-hidden="true"><path fill="currentColor" d="M1 2.8a.8.8 0 0 1 .8-.8h12.4a.8.8'
            ' 0 0 1 0 1.5H1.8A.8.8 0 0 1 1 2.8m0 5a.8.8 0 0 1 .8-.8h12.4a.8.8 0 0 1 0 1.5H1.8A.8.8 0 0 1 1 7.8m.8 4.2'
            'h12.4a.8.8 0 0 1 0 1.5H1.8a.8.8 0 0 1 0-1.5"/></svg>',
}
FAVICON = ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect x="1" y="1" width="20" height="20" rx="4" '
           'fill="#00A2E8"/><circle cx="23" cy="10" r="8" fill="#22B14C"/><polygon points="16,11 19.4,20.2 29,20.6 '
           '21.4,26.4 24.2,31.2 16,27 7.8,31.2 10.6,26.4 3,20.6 12.6,20.2" fill="#FF7F27"/></svg>\n')
PAGE = """<!doctype html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title}</title>
<meta name="description" content="{desc}">
<meta name="color-scheme" content="light dark">
{alternates}<link rel="icon" href="{root}assets/favicon.svg" type="image/svg+xml">
<link rel="stylesheet" href="{root}assets/site.css">
<script>""" + THEME_BOOT.replace("{", "{{").replace("}", "}}") + """</script>
</head>
<body data-root="{root}" data-hint="{hint}">
<a class="skip" href="#jf-main">{skip}</a>
<header class="topbar">
  <div class="wrap">
    <a class="brand" href="{site}index.html" aria-label="{brand}"><span class="mark" aria-hidden="true">{icons[mark]}</span>JFLib</a>
    <nav class="menu" aria-label="{main}">{menu}
      <a href="{root}{home}" aria-current="{current}">{docs}</a>
      <a href="{repo}">GitHub</a>
    </nav>
    {menu_button}<div class="search" role="search">{icons[search]}<input id="jf-q" type="search" placeholder="{search}" aria-label="{search_label}" autocomplete="off" spellcheck="false"><ul id="jf-results" class="results" hidden></ul></div>
    {lang_menu}
    <button class="icon-btn" id="jf-theme" type="button" aria-label="{theme}">◐</button>
  </div>
</header>
{content}
<footer class="foot">
  <div class="wrap">
    <span>{foot}</span>
  </div>
</footer>
<script src="{root}assets/site.js"></script>
</body>
</html>
"""
MOVED_PAGE = """<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Moved · JFLib</title>
<meta name="description" content="This chapter of the JFLib developer guide has a new address.">
<meta name="robots" content="noindex">
<link rel="canonical" href="{url}">
<script>location.replace("{name}.html" + location.hash)</script>
<meta http-equiv="refresh" content="0; url={name}.html">
</head>
<body><p>This chapter moved: <a href="{name}.html">{name}</a></p></body>
</html>
"""
LIGHT = {
    "canvas": "#F3F4F7", "surface": "#FFFFFF", "ink": "#12131A", "muted": "#555968", "line": "#D6D8E1",
    "grid": "rgba(18,19,26,.05)", "grid-major": "rgba(18,19,26,.085)", "link": "#2D36B8",
    "square": "#00A2E8", "circle": "#22B14C", "star": "#FF7F27", "brand": "#3F48CC",
    "band-indigo": "#3F48CC", "on-indigo": "#FFFFFF", "soft-indigo": "rgba(255,255,255,.82)",
    "band-blue": "#00A2E8", "on-blue": "#07121B", "soft-blue": "rgba(7,18,27,.82)",
    "band-orange": "#FF7F27", "on-orange": "#1A0C03", "soft-orange": "rgba(26,12,3,.82)",
    "band-green": "#22B14C", "on-green": "#06140B", "soft-green": "rgba(6,20,11,.84)",
    "band-ink": "#12131A", "on-ink": "#F3F4F7", "soft-ink": "#B4B7C6",
    "code-bg": "#14151D", "code-fg": "#E8E9F0", "code-dim": "#8D90A3", "code-add": "#7BE29A", "code-del": "#FF9C8F",
    "code-str": "#FFB37A", "code-kw": "#8FB4FF", "code-attr": "#C7A6FF",
    "shadow": "0 1px 3px rgba(12,14,34,.24),0 24px 56px rgba(12,14,34,.32)", "scrim": "rgba(8,9,20,.62)",
    "display": '"Bricolage Grotesque","Segoe UI Variable Display","Segoe UI",system-ui,sans-serif',
    "body": '"Atkinson Hyperlegible Next","Segoe UI",system-ui,-apple-system,sans-serif',
    "mono": '"JetBrains Mono","Cascadia Mono",ui-monospace,Consolas,monospace',
    # only the docs have these
    "icode": "rgba(18,19,26,.07)", "zebra": "#F9FAFC", "mark": "#FFF2BF",
}
DARK = {
    "canvas": "#15161C", "surface": "#1E1F27", "ink": "#F1F2F6", "muted": "#A6A9B8", "line": "#34363F",
    "grid": "rgba(255,255,255,.035)", "grid-major": "rgba(255,255,255,.06)", "link": "#A4ABFF", "brand": "#A4ABFF",
    "band-indigo": "#2E34A6", "band-blue": "#0A6E9E", "on-blue": "#FFFFFF", "soft-blue": "rgba(255,255,255,.86)",
    "band-orange": "#B84F0E", "on-orange": "#FFFFFF", "soft-orange": "rgba(255,255,255,.88)",
    "band-green": "#157A35", "on-green": "#FFFFFF", "soft-green": "rgba(255,255,255,.88)",
    "band-ink": "#0A0B10", "scrim": "rgba(0,0,0,.7)",
    "icode": "rgba(255,255,255,.1)", "zebra": "#23242D", "mark": "#3B3315",
}
CSS = r"""*,*::before,*::after{box-sizing:border-box}
html{--bar:53px;-webkit-text-size-adjust:100%;scroll-padding-top:calc(var(--bar) + 16px)}
body{margin:0;background:var(--surface);color:var(--ink);font:400 1.0625rem/1.55 var(--body);-webkit-font-smoothing:antialiased}
a{color:var(--link)}
h1,h2,h3,h4{font-family:var(--display);font-weight:800;letter-spacing:-.018em;text-wrap:balance}
code,pre{font-family:var(--mono);font-variant-ligatures:none}
:focus-visible{outline:3px solid var(--star);outline-offset:2px}
.wrap{max-width:1240px;margin-inline:auto;padding-inline:16px}
.skip{position:absolute;left:-9999px;top:8px;z-index:99;padding:8px 12px;background:var(--surface);border:1px solid var(--line);border-radius:4px}.skip:focus{left:8px}
.topbar{position:sticky;top:0;z-index:50;background:var(--surface);border-bottom:1px solid var(--line)}
.topbar .wrap{display:flex;align-items:center;gap:6px;min-height:52px}
.brand{display:inline-flex;align-items:center;gap:10px;margin-right:14px;color:var(--ink);font:800 1.2rem/1 var(--display);text-decoration:none}
.mark{display:inline-flex;gap:3px}.mark svg{width:13px;height:13px}
.menu{display:flex;flex:1;min-width:0;gap:2px;overflow-x:auto;scrollbar-width:none}
.menu a{padding:6px 11px;border-radius:4px;color:var(--ink);font-size:.9375rem;text-decoration:none;white-space:nowrap}
.menu a:hover{background:var(--canvas)}.menu a[aria-current]{font-weight:700;background:var(--canvas)}
.icon-btn{display:inline-flex;align-items:center;justify-content:center;flex:none;width:36px;height:36px;padding:0;color:var(--ink);background:transparent;border:1px solid var(--line);border-radius:4px;cursor:pointer;font-size:1rem;line-height:1}.icon-btn svg{width:18px;height:18px}
#jf-menu{display:none}
.search{position:relative;flex:0 1 260px;min-width:0}
.search svg{position:absolute;left:10px;top:10px;width:16px;height:16px;color:var(--muted);pointer-events:none}
.search input{width:100%;height:36px;padding:0 12px 0 34px;color:var(--ink);background:var(--canvas);border:1px solid var(--line);border-radius:4px;font:inherit;font-size:.9375rem;-webkit-appearance:none;appearance:none}
.langs{position:relative;flex:none}
.langs summary{display:flex;align-items:center;gap:5px;height:36px;padding:0 9px;border-radius:4px;color:var(--ink);font:600 .8125rem/1 var(--mono);cursor:pointer;list-style:none}
.langs summary::-webkit-details-marker{display:none}.langs summary:hover,.langs[open] summary{background:var(--canvas)}.langs summary svg{width:17px;height:17px}
.langs ul{position:absolute;right:0;top:calc(100% + 6px);z-index:60;min-width:160px;margin:0;padding:6px;list-style:none;background:var(--surface);border:1px solid var(--line);border-radius:8px;box-shadow:var(--shadow)}
.langs li a,.langs .off{display:block;padding:8px 12px;border-radius:4px;color:var(--ink);text-decoration:none}.langs li a:hover{background:var(--canvas)}
.langs li a[aria-current]{font-weight:700;box-shadow:inset 3px 0 0 var(--brand)}.langs .off{color:var(--muted)}.langs .off small{display:block;font-size:.75rem}
.lang-hint{position:relative;z-index:40;padding:10px 0;color:var(--on-indigo);background:var(--band-indigo)}.lang-hint .wrap{display:flex;flex-wrap:wrap;align-items:center;gap:8px 16px}
.lang-hint a{color:inherit;font-weight:700}.lang-hint button{margin-left:auto;padding:4px 10px;color:inherit;background:transparent;border:1px solid currentColor;border-radius:4px;cursor:pointer;font:inherit}
.results{position:absolute;top:44px;right:0;width:min(460px,calc(100vw - 32px));max-height:min(70vh,560px);overflow:auto;margin:0;padding:6px;list-style:none;background:var(--surface);border:1px solid var(--line);border-radius:6px;box-shadow:var(--shadow)}
.results a{display:block;padding:6px 10px;border-radius:4px;color:var(--ink);line-height:1.35;text-decoration:none}.results a:hover,.results .sel a{background:var(--canvas)}
.results small{display:block;color:var(--muted);font-size:.75rem}.results .none{padding:8px 10px;color:var(--muted);font-size:.875rem}
.foot{padding-block:34px;color:var(--soft-ink);background:var(--band-ink);font-size:.9375rem}.foot a{color:var(--on-ink);white-space:nowrap}
.layout{display:grid;grid-template-columns:250px minmax(0,1fr);max-width:1240px;margin-inline:auto}
.sidebar{position:sticky;top:var(--bar);align-self:start;height:calc(100vh - var(--bar));overflow-y:auto;scrollbar-width:thin;padding:12px 12px 40px 8px;border-right:1px solid var(--line);font-size:.9375rem}
.sidebar .grp{margin:18px 8px 6px;color:var(--muted);font:600 .8125rem/1.4 var(--mono)}.sidebar .grp:first-child{margin-top:6px}
.sidebar ul{margin:0;padding:0;list-style:none}.sidebar ul ul{margin:2px 0 6px 10px;padding-left:6px;border-left:1px solid var(--line)}
.sidebar a{display:block;padding:4px 8px;border-radius:4px;color:var(--ink);line-height:1.35;overflow-wrap:anywhere;text-decoration:none}.sidebar a:hover{background:var(--canvas)}
.sidebar a[aria-current]{font-weight:700;background:var(--canvas)}
.lang{display:inline-block;margin-left:6px;padding:0 5px;border:1px solid currentColor;border-radius:3px;font:400 .6875rem/16px var(--mono);letter-spacing:0;vertical-align:1px;opacity:.8}
.scrim{display:none}
.main{min-width:0;padding:34px clamp(16px,4vw,48px) 64px}
.doc,.crumbs,.state,.note,.pager,.source{max-width:800px;margin-inline:auto}
.doc{overflow-wrap:break-word}
.toc{display:none}
.toc p{margin:0 0 8px;color:var(--muted);font:600 .8125rem/1.4 var(--mono)}
.toc ul{margin:0;padding:0;list-style:none}.toc a{display:block;padding:3px 0 3px 10px;border-left:2px solid var(--line);color:var(--muted);line-height:1.35;text-decoration:none}.toc .l3 a{padding-left:22px}.toc a:hover{color:var(--ink);border-color:var(--ink)}
@media (min-width:1180px){.layout.has-toc{grid-template-columns:250px minmax(0,1fr) 220px}.toc{display:block;position:sticky;top:var(--bar);align-self:start;max-height:calc(100vh - var(--bar));overflow-y:auto;scrollbar-width:thin;padding:36px 16px 40px 0;font-size:.8125rem}}
.doc h1{margin:0 0 20px;font-size:clamp(2.1rem,4vw,3rem);line-height:1.05;letter-spacing:-.024em}
.doc h2{margin:44px 0 12px;font-size:clamp(1.6rem,2.6vw,2rem);line-height:1.1}
.doc h3{margin:32px 0 10px;font-size:1.375rem;line-height:1.15}
.doc h4{margin:26px 0 8px;font-size:1.125rem;line-height:1.2}
.doc h5,.doc h6{margin:22px 0 8px;font:700 1rem/1.3 var(--body)}
.doc h2.sub{font-size:1.375rem}
.hl{margin-left:8px;color:var(--muted);font-weight:400;opacity:0;text-decoration:none}:is(h1,h2,h3,h4,h5,h6):hover>.hl,.hl:focus{opacity:1}
.doc p,.doc ul,.doc ol,.doc pre,.doc .table,.doc blockquote{margin:0 0 16px}
.doc ul,.doc ol{padding-left:26px}.doc li{margin:3px 0}.doc li>ul,.doc li>ol{margin:4px 0}.doc li>p{margin:0 0 8px}.doc li>pre{margin:8px 0}
.doc :not(pre)>code{padding:.1em .34em;border-radius:3px;background:var(--icode);font-size:.86em}
pre.code{overflow-x:auto;padding:14px 16px;color:var(--code-fg);background:var(--code-bg);border-radius:8px;font-size:.875rem;line-height:1.6;tab-size:4}
pre.code code{font-size:inherit}
pre.syn{padding:12px 16px;color:var(--muted);background:var(--canvas);border:1px solid var(--line);border-left:4px solid var(--brand);border-radius:4px}
.syn .k{color:var(--ink);font-weight:600}.syn .v{color:var(--link)}.syn .s{color:var(--link)}.syn .c{color:var(--muted)}
.k{color:var(--code-kw)}.s{color:var(--code-str)}.c{color:var(--code-dim)}.n{color:var(--code-del)}.m,.a,.l{color:var(--code-attr)}.t{color:var(--code-add)}
.table{overflow-x:auto}table{border-collapse:collapse;font-size:.9375rem}th,td{padding:7px 12px;border:1px solid var(--line);text-align:left;vertical-align:top}th{background:var(--canvas);font-weight:700}tbody tr:nth-child(2n) td{background:var(--zebra)}
.nw{white-space:nowrap}
.doc img{max-width:100%;height:auto;border-radius:6px}
hr{margin:32px 0;border:0;border-top:1px solid var(--line)}
blockquote{margin-left:0;padding:2px 16px;border-left:4px solid var(--line);color:var(--muted)}
.doc :is(h1,h2,h3,h4,li):target,.api ul.items>li:target{background:var(--mark);border-radius:4px}
.call{padding:12px 16px;border-left:4px solid var(--brand);border-radius:4px;background:var(--canvas);color:var(--ink)}.call p:last-child{margin:0}
.call.tip{border-color:var(--circle)}.call.warn{border-color:var(--star)}
.guide{line-height:1.65}.guide p,.guide ul,.guide ol,.guide pre,.guide .table,.guide blockquote{margin-bottom:20px}.guide li{margin:7px 0}
.guide .table{line-height:1.5}.guide .table table{width:100%}.guide th,.guide td{padding:9px 12px;border-width:0 0 1px}.guide tbody tr:nth-child(2n) td{background:none}
.guide h2{margin-top:52px}.guide h3{margin-top:36px}.guide :is(h1,h2,h3,h4) code{padding:0;background:none;color:var(--link);font-size:.88em;letter-spacing:-.02em}
.guide .subpages li{margin:0 0 7px}
.crumbs{margin-bottom:14px;color:var(--muted);font-size:.875rem}.crumbs a{color:var(--muted)}
.state{margin-bottom:14px;color:var(--muted);font-size:.875rem}.page-hero .state{margin:14px 0 0;font-size:.9375rem}
.note{margin-bottom:22px;padding:10px 14px;border-left:4px solid var(--star);border-radius:4px;background:var(--canvas);font-size:.9375rem}.note code{font-size:.86em}
.subpages{columns:2 220px;column-gap:28px}.subpages li{break-inside:avoid}
.api ul.items{padding-left:0;list-style:none}
.api ul.items>li{margin:0 0 12px;padding:10px 14px;border:1px solid var(--line);border-radius:6px}
.api ul.items>li>strong:first-child,.api ul.items>li>p:first-child>strong:first-child{display:block;margin-bottom:2px}
.api ul.items>li>strong:first-child>code,.api ul.items>li>p:first-child>strong:first-child>code{padding:0;background:none;font-size:.9em;font-weight:600}
.api ul.items ul{margin-top:6px;font-size:.9375rem}
.pager{display:flex;gap:14px;margin-top:48px}.pager a{flex:1;display:block;min-width:0;padding:12px 16px;border:1px solid var(--line);border-radius:6px;color:var(--ink);overflow-wrap:anywhere;text-decoration:none}.pager a:hover{border-color:var(--ink)}.pager span{display:block;color:var(--muted);font-size:.75rem}.pager .next{margin-left:auto;text-align:right}
.source{margin-top:32px;color:var(--muted);font-size:.875rem}.source a{color:inherit}
.page-hero{padding-block:clamp(40px,6vw,84px) clamp(28px,4vw,48px);background-color:var(--canvas);background-image:linear-gradient(var(--grid-major) 1px,transparent 1px),linear-gradient(90deg,var(--grid-major) 1px,transparent 1px),linear-gradient(var(--grid) 1px,transparent 1px),linear-gradient(90deg,var(--grid) 1px,transparent 1px);background-size:100px 100px,100px 100px,20px 20px,20px 20px}
.page-hero h1{margin:0;font-size:clamp(2.7rem,6.2vw,5.4rem);line-height:.98;letter-spacing:-.028em}.page-hero h1 em{font-style:normal;color:var(--brand)}
.page-hero .lede{margin:18px 0 0;max-width:56ch;font-size:clamp(1.0625rem,1.5vw,1.25rem);line-height:1.5}
.tiles{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:6px;margin-top:clamp(28px,4vw,44px)}
.tiles a{display:grid;align-content:start;gap:10px;min-width:0;padding:18px 16px 22px;border-radius:6px;text-decoration:none}.tiles a:hover{filter:brightness(1.08)}
.tiles b{font:800 clamp(1.45rem,2.3vw,2rem)/1.1 var(--display);letter-spacing:-.018em}.tiles a>*{min-width:0;overflow-wrap:break-word}.tiles a>span{font-size:.9688rem;line-height:1.4}
:lang(de) .tiles b{font-size:clamp(1.3rem,1.9vw,1.55rem)}
.b-indigo{color:var(--on-indigo);background:var(--band-indigo)}.b-indigo>span{color:var(--soft-indigo)}
.b-blue{color:var(--on-blue);background:var(--band-blue)}.b-blue>span{color:var(--soft-blue)}
.b-orange{color:var(--on-orange);background:var(--band-orange)}.b-orange>span{color:var(--soft-orange)}
.b-green{color:var(--on-green);background:var(--band-green)}.b-green>span{color:var(--soft-green)}
.hub{padding-block:clamp(30px,4.5vw,60px) clamp(40px,6vw,80px)}
.hub h2{margin:clamp(36px,5vw,60px) 0 18px;font-size:clamp(1.8rem,3.4vw,2.6rem);line-height:1.05}.hub h2:first-child{margin-top:0}
.caps{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:0 clamp(20px,3vw,44px);border-top:2px solid var(--ink)}
.cap{display:block;min-width:0;padding-block:15px 16px;border-bottom:1px solid var(--line);color:var(--ink);text-decoration:none}.cap:hover b{color:var(--link)}
.cap b{display:block;margin-bottom:5px;font:800 1.1875rem/1.2 var(--display);letter-spacing:-.012em}.cap>span{color:var(--muted);font-size:.9688rem;line-height:1.45}
@media (max-width:900px){
html{--bar:97px}
.topbar .wrap{flex-wrap:wrap;gap:4px 6px;padding-block:8px}.topbar .wrap::after{content:"";order:1;flex-basis:100%}
#jf-menu{display:inline-flex;order:2}.search{order:3;flex:1}
.layout{display:block}
.sidebar{position:fixed;z-index:35;top:var(--bar);left:0;bottom:0;width:min(86vw,320px);height:auto;background:var(--surface);transform:translateX(-105%);transition:transform .18s ease;box-shadow:var(--shadow);visibility:hidden}
.nav-open .sidebar{transform:none;visibility:visible}.nav-open .scrim{display:block;position:fixed;inset:var(--bar) 0 0;z-index:30;background:var(--scrim)}
.main{padding-top:22px}
.tiles{grid-template-columns:repeat(2,minmax(0,1fr))}.caps{grid-template-columns:repeat(2,minmax(0,1fr))}
}
@media (max-width:760px){.brand{margin-right:4px}.menu a{padding:6px 7px}}
@media (max-width:560px){.tiles,.caps{grid-template-columns:minmax(0,1fr)}}
@media (max-width:480px){.langs summary span{display:none}.langs summary{padding:0 6px}.brand{gap:6px;font-size:1.05rem}.mark{display:none}.menu{gap:0}.menu a{padding:6px 4px;font-size:.8125rem}}
@media (prefers-reduced-motion:reduce){.sidebar{transition:none}}
"""


def site_css():
    def vars_(pal, scheme):
        return ";".join("--%s:%s" % kv for kv in pal.items()) + ";color-scheme:" + scheme
    faces = "".join('@font-face{font-family:"%s";font-style:normal;font-weight:%s;font-display:swap;src:url(../../fonts/%s-%s'
                    '.woff2) format("woff2");unicode-range:%s}\n' % (name, weight, stem, part, ranges)
                    for name, weight, stem in FONTS for part, ranges in FONT_PARTS)
    return (faces + ":root{%s}\n" % vars_(LIGHT, "light")
            + "@media (prefers-color-scheme:dark){:root:not([data-theme=light]){%s}}\n" % vars_(DARK, "dark")
            + ":root[data-theme=dark]{%s}\n" % vars_(DARK, "dark")
            + CSS)


SITE_JS = r"""(function () {
  "use strict";
  var d = document, html = d.documentElement, root = d.body.getAttribute("data-root") || "", ui = html.lang;
  // the texts of this script on German pages; hint: the line on English pages that offers the German one
  var DE = { "Light theme": "Helles Design", "Dark theme": "Dunkles Design", "Nothing found": "Nichts gefunden", section: "Abschnitt" };
  function t(k) { return ui === "de" && DE[k] || k; }
  function stored(k) { try { return localStorage.getItem(k); } catch (e) { return null; } }
  function store(k, v) { try { localStorage.setItem(k, v); } catch (e) {} }
  // light / dark: the system's setting until the button is used, then the stored choice
  var tb = d.getElementById("jf-theme");
  function dark() {
    var t = html.getAttribute("data-theme");
    return t ? t === "dark" : window.matchMedia("(prefers-color-scheme: dark)").matches;
  }
  function sync() {
    var on = dark();
    tb.setAttribute("aria-pressed", String(on));
    tb.title = t(on ? "Light theme" : "Dark theme");
    tb.setAttribute("aria-label", tb.title);
  }
  tb.addEventListener("click", function () {
    var v = dark() ? "light" : "dark";
    html.setAttribute("data-theme", v);
    store("jflib-theme", v);
    sync();
  });
  sync();
  // a link to a section of a chapter that has a page of its own by now
  var moved = d.getElementById("jf-moved"), frag = "";
  try { frag = decodeURIComponent(location.hash.slice(1)); } catch (e) {}
  if (moved && frag && !d.getElementById(frag)) {
    var to = JSON.parse(moved.textContent)[frag];
    if (to) location.replace(to + location.hash);
  }
  // the language menu; the choice is the website's (jflib-lang)
  var lm = d.querySelector("details.langs"), chosen = stored("jflib-lang");
  d.addEventListener("click", function (e) { if (lm.open && !lm.contains(e.target)) lm.open = false; });
  lm.addEventListener("keydown", function (e) { if (e.key === "Escape") { lm.open = false; lm.querySelector("summary").focus(); } });
  [].forEach.call(lm.querySelectorAll("a[data-lang]"), function (a) {
    a.addEventListener("click", function () { store("jflib-lang", a.getAttribute("data-lang")); a.href = a.href.split("#")[0]; });
  });
  // a page that exists in English only: its navigation leads German readers back to the German pages
  if (chosen === "de") [].forEach.call(d.querySelectorAll("a[data-de]"), function (a) { a.href = a.getAttribute("data-de"); });
  // an English page with a German version tells German readers so
  var hint = d.body.getAttribute("data-hint");
  if (hint && (chosen ? chosen === "de" : /^de/i.test((navigator.languages || [navigator.language || ""])[0]))) {
    var bar = d.createElement("div");
    bar.className = "lang-hint"; bar.lang = "de";
    bar.innerHTML = '<div class="wrap"><span>Diese Seite gibt es auch auf Deutsch.</span><a>Auf Deutsch lesen</a>' +
      '<button type="button" aria-label="Hinweis schließen">&#10005;</button></div>';
    bar.querySelector("a").href = hint;
    bar.querySelector("a").addEventListener("click", function () { store("jflib-lang", "de"); });
    bar.querySelector("button").addEventListener("click", function () { bar.remove(); store("jflib-lang", "en"); });
    var head = d.querySelector(".topbar");
    head.parentNode.insertBefore(bar, head.nextSibling);
  }
  // the navigation as a drawer on narrow screens
  var mb = d.getElementById("jf-menu");
  function nav(open) { d.body.classList.toggle("nav-open", open); if (mb) mb.setAttribute("aria-expanded", String(open)); }
  if (mb) {
    mb.addEventListener("click", function () { nav(!d.body.classList.contains("nav-open")); });
    d.getElementById("jf-scrim").addEventListener("click", function () { nav(false); });
    var side = d.getElementById("jf-nav"), here = side.querySelector("a[aria-current]");
    if (here && here.offsetTop > side.clientHeight * 0.6) side.scrollTop = here.offsetTop - side.clientHeight / 3;
  }
  // search over page titles, headings and API items (assets/search-index.js, loaded on first use)
  var q = d.getElementById("jf-q"), box = d.getElementById("jf-results"), data = null, hits = [], sel = -1;
  function load() {
    if (data !== null) return;
    data = false;
    var s = d.createElement("script");
    s.src = root + "assets/search-index.js";
    s.onload = function () { data = window.JFLIB_SEARCH; find(); };
    d.head.appendChild(s);
  }
  function find() {
    var words = q.value.toLowerCase().split(/\s+/).filter(Boolean);
    box.textContent = ""; hits = []; sel = -1;
    if (!words.length || !data) { box.hidden = true; return; }
    for (var i = 0; i < data.entries.length; i++) {
      var e = data.entries[i], pg = data.pages[e[2]], s = e[0].toLowerCase(), all = s + " " + pg[1].toLowerCase(), ok = true;
      if (pg[2] && pg[2] !== ui) continue;                  // a page in both languages: the reader's only
      for (var w = 0; w < words.length && ok; w++) ok = all.indexOf(words[w]) >= 0;
      if (!ok) continue;
      var at = s.indexOf(words[0]);
      var rank = e[1] === "page" ? 0 : e[1] === "section" ? 1 : 2;
      hits.push([(s === words[0] ? 0 : at === 0 ? 1 : at > 0 ? 2 : 3) * 3 + rank, s.length, i]);
    }
    hits.sort(function (a, b) { return a[0] - b[0] || a[1] - b[1] || a[2] - b[2]; });
    hits = hits.slice(0, 30);
    if (!hits.length) {
      var li = d.createElement("li"); li.className = "none"; li.textContent = t("Nothing found"); box.appendChild(li);
    }
    hits.forEach(function (h) {
      var e = data.entries[h[2]], p = data.pages[e[2]], li = d.createElement("li"), a = d.createElement("a"), s = d.createElement("small");
      var at = e[3] === 0 ? (e[0].indexOf("::") >= 0 ? e[0].replace("::", ".") : e[1] + "." + e[0]) : e[3];
      a.href = root + p[0] + (at ? "#" + at : "");
      a.textContent = e[0];
      s.textContent = (e[1] === "page" ? "" : t(e[1]) + " · ") + p[1];
      a.appendChild(s); li.appendChild(a); box.appendChild(li);
    });
    box.hidden = false;
  }
  function mark(k) {
    var items = box.querySelectorAll("li");
    if (!hits.length) return;
    sel = (k + hits.length) % hits.length;
    for (var i = 0; i < items.length; i++) items[i].classList.toggle("sel", i === sel);
    items[sel].scrollIntoView({ block: "nearest" });
  }
  q.addEventListener("focus", load);
  q.addEventListener("input", function () { load(); find(); });
  q.addEventListener("keydown", function (e) {
    if (e.key === "ArrowDown") { e.preventDefault(); mark(sel + 1); }
    else if (e.key === "ArrowUp") { e.preventDefault(); mark(sel - 1); }
    else if (e.key === "Enter" && hits.length) { e.preventDefault(); box.querySelectorAll("a")[Math.max(sel, 0)].click(); }
    else if (e.key === "Escape") { q.value = ""; find(); q.blur(); }
  });
  q.addEventListener("blur", function () { setTimeout(function () { box.hidden = true; }, 200); });
  d.addEventListener("keydown", function (e) {
    var tag = d.activeElement && d.activeElement.tagName;
    if (e.key === "/" && tag !== "INPUT" && tag !== "TEXTAREA") { e.preventDefault(); q.focus(); }
    else if (e.key === "Escape") nav(false);
  });
})();
"""


# ---------------------------------------------------------------- checks
VOID = frozenset("area base br col embed hr img input link meta source track wbr".split())


class Scan(HTMLParser):
    """one page: nesting errors, ids, links, title, description, language"""

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.stack, self.errors, self.ids, self.refs = [], [], [], []
        self.title, self.desc, self.lang, self.in_title = None, None, None, False

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        line = self.getpos()[0]
        if a.get("id"):
            self.ids.append(a["id"])
        if tag == "a" and "href" in a:
            self.refs.append(("link", a["href"], line))
        elif tag in ("img", "script") and "src" in a:
            self.refs.append((tag, a["src"], line))
        elif tag == "link" and "href" in a:
            self.refs.append(("alternate" if a.get("rel") in ("alternate", "canonical") else "style", a["href"], line))
        if tag == "html":
            self.lang = a.get("lang")
        elif tag == "meta" and a.get("name") == "description":
            self.desc = a.get("content")
        elif tag == "title":
            self.in_title, self.title = True, ""
        if tag not in VOID:
            self.stack.append((tag, line))

    def handle_startendtag(self, tag, attrs):
        self.handle_starttag(tag, attrs)
        if tag not in VOID and self.stack and self.stack[-1][0] == tag:
            self.stack.pop()

    def handle_endtag(self, tag):
        line = self.getpos()[0]
        if tag == "title":
            self.in_title = False
        if tag in VOID:
            self.errors.append(f"line {line}: </{tag}> closes a void element")
        elif not self.stack or self.stack[-1][0] != tag:
            top = self.stack[-1] if self.stack else ("nothing", 0)
            self.errors.append(f"line {line}: </{tag}> closes <{top[0]}> of line {top[1]}")
            if any(t == tag for t, _ in self.stack):
                while self.stack.pop()[0] != tag:
                    pass
        else:
            self.stack.pop()

    def handle_data(self, data):
        if self.in_title:
            self.title += data

    @staticmethod
    def of(text):
        s = Scan()
        s.feed(text)
        return s.done()

    def done(self):
        self.close()
        self.errors += [f"line {line}: <{t}> is never closed" for t, line in self.stack]
        return self


def local_paths(out):
    """the absolute paths of this machine that must not show up in the output"""
    found = set()
    for p in (ROOT, Path.home(), out, Path(tempfile.gettempdir())):
        p = Path(p).resolve()
        if len(p.parts) >= 3:                       # C:\Users\name, /home/name; not / or /root
            found |= {str(p).lower(), p.as_posix().lower()}
    return sorted(found, key=len, reverse=True)


def website_file(page, url):
    """does this link of the page at `page` reach one of WEBSITE_FILES, one folder above the output?"""
    target = posixpath.normpath(posixpath.join(posixpath.dirname(page), unquote(url)))
    return target.startswith("../") and target[3:] in WEBSITE_FILES


def check_site(site):
    out, fails = site.out, []
    files = {p.relative_to(out).as_posix(): p for p in out.rglob("*") if p.is_file()}
    want = ["index.html", "de/index.html"] + [p.path for p in site.pages] + [old + ".html" for old in MOVED]
    want += [site_path(src[:-3]) + ".html" for src, *_ in DOCS]
    n_guide = len(guide_chapters())
    n_api = sum(1 for b in site.docs["docs/API.md"].blocks if b["t"] == "h" and b["level"] == 2 and b["plain"] != "Contents")
    got_guide = sum(1 for p in site.pages if p.path.startswith("guide/") and not p.parent.parent)
    got_api = sum(1 for p in site.pages if p.path.startswith("api/") and p.parent and not p.parent.parent)
    if got_guide != n_guide or n_guide < 10:
        fails.append(f"docs/guide has {n_guide} chapters, the site {got_guide} pages of them")
    for k, file in enumerate(guide_chapters(), 1):
        for lang, (_, folder) in GUIDE_DIRS.items():
            title = site.docs["%s/%s" % (folder, file)].blocks[0]["plain"]
            if not title.startswith("%d. " % k) or not file.startswith("%02d-" % k):
                fails.append(f"{folder}/{file}: \"{title}\" is chapter {k} by its place")
    for p in site.pages:                                        # the guide's first page has its contents in the text
        if is_guide(p) and not p.parent:
            linked = {url for kind, url, _ in Scan.of(p.body).refs if kind == "link"}
            fails += [f"{p.doc.src}: the introduction does not link to \"{k.nav}\"" for k in p.kids if relpath(p.path, k.path) not in
                      {u.partition("#")[0] for u in linked}]
    if got_api != n_api or n_api < 10:
        fails.append(f"docs/API.md has {n_api} crates, the site {got_api} pages of them")
    fails += [f"{w}: the page is missing" for w in sorted(set(want)) if w not in files]
    scans = {}
    for f in sorted(files):
        if f.endswith(".html"):
            scans[f] = Scan.of(files[f].read_bytes().decode("utf-8"))
    ids = {f: set(s.ids) for f, s in scans.items()}
    nref = 0
    for f, s in scans.items():
        fails += [f"{f}: {e}" for e in s.errors]
        if not (s.title or "").strip():
            fails.append(f"{f}: no <title>")
        if not (s.desc or "").strip():
            fails.append(f"{f}: no description")
        if not s.lang:
            fails.append(f"{f}: no lang")
        moved = f[:-5] in MOVED
        dup = sorted({i for i in s.ids if s.ids.count(i) > 1}) if len(s.ids) != len(ids[f]) else []
        fails += [f"{f}: the id {i} is used twice" for i in dup]
        website = set()
        for kind, url, line in s.refs:
            if EXTERNAL.match(url):
                if kind == "alternate":
                    if not url.startswith(SITE_URL) or unquote(url[len(SITE_URL):]) not in files:
                        fails.append(f"{f}:{line}: the language version {url} does not exist")
                elif kind in ("style", "script"):
                    fails.append(f"{f}:{line}: {url} loads from another host")
                continue
            nref += 1
            path, _, frag = url.partition("#")
            target = posixpath.normpath(posixpath.join(posixpath.dirname(f), unquote(path))) if path else f
            if target == ".." or target.startswith("../"):
                if kind == "link" and not frag and website_file(f, path):
                    website.add(target[3:])
                else:
                    fails.append(f"{f}:{line}: {url} leaves the docs and is no file of the website")
            elif target not in files:
                fails.append(f"{f}:{line}: {url}: {target} does not exist")
            elif kind == "img" and not files[target].stat().st_size:
                fails.append(f"{f}:{line}: the image {target} is empty")
            elif frag and target.endswith(".html") and unquote(frag) not in ids[target]:
                fails.append(f"{f}:{line}: {url}: no #{unquote(frag)} in {target}")
        fails += [f"{f}: no link to {w} of the website" for w in
                  ((s.lang + "/" if s.lang != "en" else "") + w for w in WEBSITE_PAGES) if w not in website and not moved]
    css = files.get("assets/site.css")
    for url in re.findall(r"url\(([^)]*)\)", css.read_bytes().decode("utf-8") if css else ""):
        if not website_file("assets/site.css", url) and posixpath.normpath("assets/" + url) not in files:
            fails.append(f"assets/site.css: {url} is neither in the output nor a file of the website")
    idx = files.get("assets/search-index.js")
    if idx:
        t = idx.read_bytes().decode("utf-8")
        data = json.loads(t[t.index("=") + 1:t.rindex(";")])
        for text, kind, pi, anchor in data["entries"]:
            page = data["pages"][pi][0]
            if anchor == 0:                                 # as site.js derives it
                anchor = text.replace("::", ".", 1) if "::" in text else "%s.%s" % (kind, text)
            if page not in ids or (anchor and anchor not in ids[page]):
                fails.append(f"search index: {text} -> {page}#{anchor} does not exist")
    needles = local_paths(out)
    for f, p in sorted(files.items()):
        if f.endswith((".html", ".css", ".js", ".svg")):
            low = p.read_bytes().decode("utf-8", "replace").lower()
            fails += [f"{f}: holds the local path {n}" for n in needles if n in low]
    fails += ["generator: " + e for e in site.errors]
    for d in site.docs.values():
        fails += uis_problems(d)
    return fails, nref


# ---------------------------------------------------------------- the converter's own cases
class TestTargets:
    def href(self, url):
        return url.replace(".md", ".html")

    def image(self, url):
        return url, None, None


CASES = [
    ("a `x\ny` b", "<p>a <code>x y</code> b</p>"),
    ("Vec<usize>, a &lt;&lt; 8, R&D, AF_\\* and <script>x</script>",
     "<p>Vec&lt;usize&gt;, a &lt;&lt; 8, R&amp;D, AF_* and &lt;script&gt;x&lt;/script&gt;</p>"),
    ("**`ui`** is *the* UI, 2 * 3 * 4", "<p><strong><code>ui</code></strong> is <em>the</em> UI, 2 * 3 * 4</p>"),
    ("[the guide](docs/GUIDE.md#2-skeleton) and ![a cat](cat.png)",
     '<p><a href="docs/GUIDE.html#2-skeleton">the guide</a> and <img src="cat.png" alt="a cat" loading="lazy" '
     'decoding="async"></p>'),
    ("see https://example.com/a. and `https://x.y`",
     '<p>see <a href="https://example.com/a">https://example.com/a</a>. and <code>https://x.y</code></p>'),
    ('<a id="here"></a>\n\nx<br>y <img src="p.png" onerror="alert(1)" width="20">',
     '<a id="here"></a>\n<p>x<br>y <img src="p.png" alt="" width="20" loading="lazy" decoding="async"></p>'),
    ("| a | b |\n|---|:-:|\n| `x \\| y` | [l](u.md) |",
     '<div class="table"><table>\n<thead><tr><th>a</th><th style="text-align:center">b</th></tr></thead>\n<tbody>\n'
     '<tr><td class="nw"><code>x | y</code></td><td style="text-align:center"><a href="u.html">l</a></td></tr>\n</tbody>\n'
     '</table></div>'),
    ("text:\n- a\n  more\n  - b\nlazy\n- c", "<p>text:</p>\n<ul>\n<li>a\nmore\n<ul>\n<li>b\nlazy</li>\n</ul></li>\n"
     "<li>c</li>\n</ul>"),
    ("1. one\n\n   ```rust\n   let a = \"s\"; // c\n   ```\n2. two",
     '<ol>\n<li><p>one</p>\n<pre class="code"><code class="lang-rust"><span class="k">let</span> a = '
     '<span class="s">"s"</span>; <span class="c">// c</span></code></pre></li>\n<li><p>two</p></li>\n</ol>'),
    ("## Fuß- und Endnoten (SCN)", '<h2 id="fuß--und-endnoten-scn">Fuß- und Endnoten (SCN)<a class="hl" '
     'href="#fuß--und-endnoten-scn" aria-label="Link to this section">#</a></h2>'),
    ("---\n> quoted *text*", "<hr>\n<blockquote>\n<p>quoted <em>text</em></p>\n</blockquote>"),
]


# (the page, a link on it, does it reach a file of the website?)
WEBSITE_CASES = [
    ("index.html", "../features.html", True),
    ("guide/01-rules.html", "../../features.html", True),
    ("assets/site.css", "../../fonts/atkinson-latin.woff2", True),
    ("guide/01-rules.html", "../features.html", False),         # one level short: inside the output
    ("index.html", "../../features.html", False),               # one level too far
    ("index.html", "../secret.html", False),
    ("index.html", "../fonts/other.woff2", False),
]


# (a text, its translation, does the second say what the first says?)
TRANSLATION_CASES = [
    ("# A\n\n`x`\n\n```rust\nf(); // one\n```", "# B\n\nder `x`\n\n```rust\nf(); // eins\n```", True),
    ("# A\n\n```text\na  # one\n```", "# B\n\n```text\na  # eins\n```", True),
    ("# A\n\n```text\na\n```", "# B\n\n```text\nb\n```", False),
    ('# A\n\n```rust\nf("https://a.b/c"); // one\n```', '# B\n\n```rust\nf("https://a.b/c"); // eins\n```', True),
    ('# A\n\n```rust\nf("https://a.b/c");\n```', '# B\n\n```rust\nf("https://a.b/d");\n```', False),
    ("# A\n\n```sh\necho 'a # old'\n```", "# B\n\n```sh\necho 'a # new'\n```", False),
    ("# A\n\n```sh\necho a # old\n```", "# B\n\n```sh\necho a # alt\n```", True),
    ("# A\n\n```rs\nf();\n```", "# B\n\n```rs\ng();\n```", False),
    ("# A\n\n`x`", "# B\n\n`y`", False),
    ("# A\n\n## C", "# B", False),
    ("# A\n\n|a|b|\n|---|---|\n|1|2|", "# B\n\n|a|b|\n|---|---|\n|1|2|\n|3|4|", False),
]


class Text:
    """a document of the cases above"""
    def __init__(self, src, md):
        self.src, self.blocks = src, parse_blocks(md.split("\n"))[0]
        for b in walk(self.blocks):
            if b["t"] == "h":
                b["plain"] = plain(b["text"])


def selftest():
    fails = [f"website_file: {page} {url}: not {want}" for page, url, want in WEBSITE_CASES
             if website_file(page, url) != want]
    for md, want in (("```uis\n# a\nclick \"A # b\"\n  #!only linux\nclick #12 r\n```", 0), ("```uis\nkey tab # a\nkey a\n```", 1)):
        if len(uis_problems(Text("a.md", md))) != want:
            fails.append(f"uis_problems: {md!r}: not {want}")
    for md, want in (("# C\n\n## [Unreleased]\n\n### Added\n\n- a\n\n## [0.2.0] - 2026-01-01\n\n- b\n", "0.2.0"),
                     ("# C\n\n## [Unreleased]\n\n## [0.2.0] - 2026-01-01\n\n- b\n", None), ("# C\n\n## [Unreleased]\n\n- a\n", None)):
        if last_release(md) != want:
            fails.append(f"last_release: {md!r}: not {want}")
    fails += [f"translation: {a!r} / {b!r}: not {same}" for a, b, same in TRANSLATION_CASES
              if (not translation_problems(Text("a.md", a), Text("b.md", b))) != same]
    for md, want in CASES:
        blocks = parse_blocks(md.split("\n"))[0]
        for b in walk(blocks):
            if b["t"] == "h":
                b["id"] = slug(plain(b["text"]))
        got = render(blocks, Inline(TestTargets()))
        if got != want:
            fails.append(f"converter: {md!r}\n    got  {got!r}\n    want {want!r}")
    return fails


# ---------------------------------------------------------------- main
def digest(folder):
    h = hashlib.sha256()
    for p in sorted(folder.rglob("*")):
        if p.is_file():
            h.update(p.relative_to(folder).as_posix().encode() + b"\0" + p.read_bytes())
    return h.hexdigest()


def shown(p):
    try:
        return p.relative_to(ROOT).as_posix()
    except ValueError:
        return str(p)


def run_check(out, summary):
    t0 = time.perf_counter()
    fails = selftest()
    temps, twin = [], None
    try:
        if out is None:
            (ROOT / "build").mkdir(exist_ok=True)
            temps = [tempfile.TemporaryDirectory(prefix="site-check-", dir=ROOT / "build") for _ in range(2)]
            out = Path(temps[0].name)
            # the second build for the byte comparison runs alongside in its own process
            twin = subprocess.Popen([sys.executable, str(Path(__file__).resolve()), "--out", temps[1].name],
                                    stdout=subprocess.PIPE, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL)
        site = build(out)
        more, nref = check_site(site)
        fails += more
        if twin is not None:
            log = twin.communicate()[0].decode("utf-8", "replace")
            if twin.returncode:
                fails.append("the second build failed: " + log.strip())
            elif digest(site.out) != digest(Path(temps[1].name)):
                fails.append("two builds of the same sources differ")
        dt = time.perf_counter() - t0
        stats = (f"{len(site.pages) + 1} pages, {nref} internal links and {site.links} Markdown links, "
                 f"{len(site.images)} images")
        if fails:
            print(f"FAIL site: {len(fails)} problems ({stats}; python tools/site.py --check)")
            for f in fails[:60]:
                print("   " + f)
            if len(fails) > 60:
                print(f"   ... and {len(fails) - 60} more")
            return 1
        if summary:
            print(f"site: ok ({stats}; {dt:.1f} s)")
        else:
            for n in site.notes:
                print("note: " + n)
            print(f"site --check: ok ({stats}; built twice, byte-identical: {'yes' if temps else 'not checked'}; "
                  f"{dt:.1f} s)")
        return 0
    finally:
        if twin is not None and twin.poll() is None:
            twin.kill()
            twin.wait()
        for t in temps:
            t.cleanup()


def main(argv=None):
    for s in (sys.stdout, sys.stderr):
        try:
            s.reconfigure(encoding="utf-8", errors="replace")
        except (AttributeError, ValueError):
            pass
    ap = argparse.ArgumentParser(description="the docs of the JFLib website: guides, API reference, changelog, roadmap")
    ap.add_argument("--out", help="output folder (default build/site; --check: a temporary folder)")
    ap.add_argument("--check", action="store_true", help="build and check links, anchors, images, HTML, determinism")
    ap.add_argument("--summary", action="store_true", help="--check: one line on success (build_rs.py test)")
    a = ap.parse_args(argv)
    out = Path(a.out).resolve() if a.out else None
    try:
        if a.check:
            return run_check(out, a.summary)
        t0 = time.perf_counter()
        out = out or ROOT / "build" / "site"
        site = build(out)
        for e in site.errors:
            print("warning: " + e)
        total = sum((out / f).stat().st_size for f in site.files)
        print(f"site: {shown(out)}/ ({len(site.pages) + 1} pages, {len(site.images)} images, {total / 1e6:.1f} MB) "
              f"in {time.perf_counter() - t0:.1f} s")
        print(f"open {(out / 'index.html').as_uri()}")
        return 0
    except SiteError as e:
        print(f"site: {e}")
        return 1


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""gendoc.py -- docs/API.md from the doc comments of the Rust library (lib).

    python tools/gendoc.py             # writes docs/API.md and its copy lib/jflib/docs/API.md
                                       # (its relative links rebased for that folder)
    python tools/gendoc.py --check     # writes nothing; exit 1 when docs/API.md is stale
    python tools/gendoc.py --missing   # also list the public items without a comment
    python tools/gendoc.py --check --api   # ... and sum up the API changes since the last
                                            # release (tools/apidiff.py, docs/VERSIONING.md)

What ends up in API.md, per crate (the CRATES table below sets order and grouping):
  * the crate header: the // comment block at the top of lib.rs;
  * per module file: its // header block (verbatim, in a code block), then every public item
    defined in the file, in source order -- functions, the pub methods of public types (each
    `impl` block), traits with all their methods, structs with their pub fields, enums with
    their variants, type aliases, statics, exported macros, inline pub modules, and constants
    (compact code blocks, grouped by the `// ---- title` separators of the source);
  * re-exports of other crates (`pub use rt::os::{exit, ...}`) as one line each.
"Public" means reachable from another crate: pub items of the crate root and of `pub mod`
modules, items re-exported with `pub use` (globs too, through private modules), #[macro_export]
macros (at the root, from any module), pub methods of public types (an impl block belongs to the
type of its own module when that defines one of the name), every method of a public trait.  Left
out, as rustdoc does and as docs/VERSIONING.md says: whatever is marked #[doc(hidden)] -- items,
methods, trait members, fields (a tuple's as `_`, also inside variants), variants, impl blocks; a
module hidden so (or by #![doc(hidden)] inside), a hidden `pub use` and a `pub use` of a hidden
module are no path to what they name, while a `pub use` that is not hidden still reaches an item
of a hidden module (is_hidden: not #[cfg_attr(.., doc(hidden))]).
An item's text is its /// comment; consts, fields and variants also take the // comment that
ends their line, consts the plain // lines right above them.  Files of #[cfg(windows)] / #[cfg(target_os = "linux")] /
#[cfg(target_vendor = "apple")] modules are marked (Windows) / (Linux) / (Apple).  A module
declared once per platform under one name (plat/process.rs: three `mod native`, each with its
own #[cfg] and #[path]) keeps every variant: a path through it (`pub use native::Child`) reaches
the item in each of them, and each variant's file has its own section with its own mark.

ui: the files are grouped by area (UI_AREAS), with an index of the Ui methods per area.
Codec crates (img_png ... img_pdn): the crate root, the items re-exported there, the items
named in CODEC_EXTRA and a table of the other pub modules (their first header line): those
are the codecs' building blocks, used only by the codec test app.

The parser is a small lexer (comments, strings, char literals vs lifetimes, raw strings)
plus bracket matching -- no rustc involved.  The output is deterministic (file order from
the tables below and the `mod` declarations, items in source order, GitHub heading anchors),
so a rerun writes the same bytes; --check compares them.  `build_rs.py test` can run
--check as a lint step.
"""
import re
import sys
from pathlib import Path
from project_sources import entrypoint, project_sources

ROOT = Path(__file__).resolve().parents[1]
LIB = ROOT / "lib"
OUT = ROOT / "docs" / "API.md"
# the copy in the facade's package (lib/jflib/Cargo.toml: `cargo publish` takes it from git), its
# relative links rebased for that folder (crates_accept.facade_doc)
FACADE_COPY = ROOT / "lib" / "jflib" / "docs" / "API.md"

# ---------------------------------------------------------------- configuration
# ui: areas (files of lib/ui); a file not named here lands in "Other modules"
UI_AREAS = [
    ("App, AppDesc, Ui, run, async tasks", ["lib.rs", "runtime.rs", "tasks.rs"]),
    ("Layout", ["layout.rs"]),
    ("Context: input, focus, timers, commands, semantics", ["ctx.rs"]),
    ("Keyboard: Tab order, focus groups, panes and windows (F6), splitters (F8)", ["kbnav.rs"]),
    ("Widgets", ["basic.rs"]),
    ("Popups, menus, command table, tooltips", ["popup.rs"]),
    ("Text boxes and the clipboard", ["edit.rs", "edit_spell.rs"]),
    ("Rich-text and code editors", ["ed_core.rs", "rich_doc.rs", "rich_html.rs", "rich_edit.rs", "code_doc.rs", "highlight.rs",
                                    "code_edit.rs"]),
    ("Lists, scrolling, tabs, expanders", ["list.rs"]),
    ("Data views: grid, tree, badges, meters", ["data.rs"]),
    ("Shell parts: navigation, command bar, splitter, breadcrumb, wizard steps", ["shell.rs"]),
    ("Docking: panels at the sides, tab groups, floating tool windows", ["dock.rs"]),
    ("Charts", ["chart.rs"]),
    ("Toasts, spinners, progress", ["notify.rs"]),
    ("Date and time input", ["datepick.rs"]),
    ("Languages", ["i18n.rs"]),
    ("Vector icons", ["vicon.rs"]),
    ("Values and colours", ["value.rs", "color.rs"]),
    ("Windows", ["win.rs"]),
    ("Chrome: title bar, dialogs, info and status bars", ["chrome.rs"]),
    ("File dialog", ["filedlg.rs"]),
    ("Drawing commands", ["cmd.rs"]),
    ("Scripts and the widget dump", ["auto.rs"]),
    ("Theme", ["theme.rs"]),
    ("Cursors, drag and drop, clipboard images, dirty regions", ["cursor.rs", "drop.rs", "dnd.rs", "clipimg.rs", "dirty.rs"]),
    ("Style contract", ["style.rs"]),
    ("Stock painters of the data and shell parts", ["stock.rs"]),
    ("Constants", ["consts.rs"]),
    ("Key codes", ["keys.rs"]),
]

# (crate, title, kind): "full" = every public item, "codec" = see the docstring
# documented for this repository's own code only, not published: no part of what the crates
# promise (docs/VERSIONING.md), left out of api-diff (none since PaintCraft's plugin ABI went with
# the app to its own repository, JFLibrary/JFPainter, in 2026-11)
REPO_ONLY = set()

CRATES = [
    ("ui", "the immediate-mode UI: runtime, layout, widgets, windows, style contract", "full"),
    ("agent_core", "transport-independent actions, schema validation, JSON-RPC, MCP and tasks", "full"),
    ("agent_io", "explicitly enabled stdio and current-user native agent transports", "full"),
    ("gfx", "surfaces, the draw context, blend kernels, paths, strokes, masks, gradients", "full"),
    ("text", "fonts (SGF1, TrueType, CFF, COLR), glyph cache, text runs", "full"),
    ("spell", "spell checking: Hunspell dictionaries, the system's checker, a personal word list", "full"),
    ("img_core", "image I/O dispatch, records, metadata, colour, resampling, image operations", "full"),
    ("img_all", "registration of every codec", "full"),
    ("img_png", "PNG", "codec"),
    ("img_jpeg", "JPEG", "codec"),
    ("img_bmp", "BMP", "codec"),
    ("img_gif", "GIF", "codec"),
    ("img_tga", "TGA", "codec"),
    ("img_tiff", "TIFF", "codec"),
    ("img_webp", "WebP", "codec"),
    ("img_heif", "HEIF container (HEIC)", "codec"),
    ("img_hevc", "HEVC (H.265) intra coding", "codec"),
    ("img_av1", "AV1 intra coding", "codec"),
    ("img_avif", "AVIF", "codec"),
    ("img_jxl", "JPEG XL", "codec"),
    ("img_jxl_enc", "the new JPEG XL writer (linked into codectest, and the module jxlenc that codectest --jxlenc loads)",
     "codec"),                                                                             # jxl-module
    ("img_jxr", "JPEG XR", "codec"),
    ("img_dds", "DDS and BC1..BC7 block compression", "codec"),
    ("img_pdn", "paint.net documents (.pdn)", "codec"),
    ("img_svg", "SVG images and icons: parsed once, drawn at any size through gfx's paths (the format IMGF_SVG)",
     "full"),                                                                              # svg
    ("fx", "effects and adjustments", "full"),
    ("gpu", "the GPU layer: adapters, devices, buffers, textures, pipelines, command lists, timestamps, "
     "swapchains (Vulkan, Metal, WebGPU)", "full"),
    ("render3d", "the core of the 3D engine: meshes, textured materials, scenes of instances (mirrored ones too), "
     "visibility on the GPU, glTF scenes on the GPU", "full"),
    ("render2d", "the core of the 2D renderer for CAD: a retained scene of lines, polylines, arcs and circles, curves, fills "
     "and hatches with layers and styles, dash patterns, blocks inserted many times, transparency, text from an atlas of "
     "multi-channel distance fields, strokes with analytic coverage, f64 coordinates relative to the camera, visibility on "
     "the GPU", "full"),
    ("gltf", "glTF 2.0 import (.gltf, .glb): meshes, materials, textures, decoded images, nodes in f64, without a GPU",
     "full"),
    ("shader", "SPIR-V: module builder, disassembler, validator, std140 / std430 layouts, the benchmark shaders",
     "full"),
    ("wgsl", "the WGSL compiler: lexer, parser, semantic checker, constant evaluation, the typed IR, the "
     "SPIR-V back end, pipeline constants and checks, the benchmark shaders as WGSL", "full"),
    ("plat", "the platform layer: windows, input, files, threads, network, processes, desktop services", "full"),
    ("base", "UTF-8, command line, settings files, numbers and text", "full"),
    ("formats", "bounded JSON with exact numbers, typed JSON records, an XML subset, the text encodings of the web", "full"),
    ("datetime", "timestamps, civil dates, RFC 3339, IANA time zones with DST, cron schedules", "full"),
    ("crypto", "hashes, MACs, KDFs, Argon2id, AEAD, X25519, Ed25519, sealed boxes (no randomness inside)", "full"),
    ("x509", "X.509 certificates: strict parsing, path validation with name constraints, a private Ed25519 CA's "
     "builder, the DER reader and writer (netio::x509 and netpkt::x509 are this crate)", "full"),
    ("compress", "DEFLATE, zlib, gzip, Brotli, LZ4, Zstandard, CRC-32, Adler-32 and xxHash, codec ids", "full"),
    ("datastore", "an embedded journal database: JSON collections, transactions, snapshots, crash recovery, "
     "secondary indexes, encryption at rest", "full"),
    ("netio", "HTTP/1.1 server and client, TLS 1.3 subset, X.509 of a private CA, SSH-2, DNS", "full"),
    ("netpkt", "network packets byte for byte: addresses, checksums, Ethernet to TCP codecs, DHCP, DNS, NTP, "
     "syslog, SNMP, SSH, TLS 1.3, EAP and IMAP without I/O, X.509, cookies, URI references, a dissector, pcapng", "full"),
    ("eapm", "EAP-MD5 and EAP-PWD as peer and server state machines without I/O", "full"),
    ("netfs", "files on servers: S3 (SigV4), WebDAV and SFTP clients on netio, ranges, checked listings", "full"),
    ("cas", "content-addressed backup repositories: chunking, packs, signed encrypted snapshots, GC",
     "full"),
    ("update", "signed app updates: check, download, apply at the next start, health marker, rollback",
     "full"),
    ("archive", "bounded ZIP32 containers (stored and DEFLATE)", "full"),
    ("doc_core", "structured documents, sources, citations and undo/redo", "full"),
    ("doc_layout", "typographic paragraph flow and page layout", "full"),
    ("doc_view", "shared document fonts, page painting, thumbnails and page coordinates", "full"),
    ("doc_io", "conservative DOCX interchange and bounded file I/O", "full"),
    ("diagram_core", "the diagram model: ShapeSheet cells, formulas, geometry, routing and layout", "full"),
    ("diagram_io", "Visio file formats (the VSDX family) and diagram exports", "full"),
    ("rt", "the runtime parts apps use: SSE / x87 float semantics, CPU features, locks, crash records",
     "full"),
    ("pdf", "PDF writer (vector pages, font subsets, links, outlines) and reader (encryption, text, outlines, forms, attachments, drawing pages)", "full"),
    ("diagram_view", "draws diagram pages (the display list of diagram_core) on render2d and gfx", "full"),
    ("dxf", "DXF import (ASCII): tables, blocks and entities of model space, without a GPU", "full"),
    ("physics", "Collision, deterministic queries and rigid bodies with joints for games", "full"),
    ("anim", "Skeletal animation for games: skeletons, clips, blending, a state machine, root motion, IK", "full"),
    ("game", "The game core: a world of entities and components, a fixed tick, input actions, cameras", "full"),
    ("game_render3d", "The bridge from the game core to render3d: entities with a mesh as scene instances", "full"),
    ("geom", "Deterministic modelling kernel: meshes from primitives, profiles and operations, with checks", "full"),
    ("netchan", "Message channels for games: UDP with sequence numbers and acks, WebSocket, the browser's network", "full"),
    ("sheet_io", "XLSX and CSV import: workbooks and delimited text as typed tables", "full"),
    ("img_jp2", "JPEG 2000 decoder", "full"),
    ("img_jbig2", "JBIG2 decoder", "full"),
    ("cidmap", "a JFLib library crate", "full"),
    ("voice", "Voice chat: the speech codec, the jitter buffer, voice activation, a client and a server's relay", "full"),
]
SKIP_FILES = {"rt": {"os.rs", "mem.rs"}}            # rt::os: the OS calls plat is built on
# codec crates: further items to show, per module ("*" = all public items of the module)
CODEC_EXTRA = {
    # jxl-module: the writer's options and flags are img_jxl::writer's, the writer img_jxl_enc
    "img_jxl": {"writer": ["IOF_JXL_COMPAT", "IOF_JXL_1THREAD", "IOF_JXL_PROGRESSIVE", "IOF_JXL_NOPATCHES",
                           "IOF_JXL_NOISE_SHIFT", "IOF_JXL_NOISE_MASK", "Opts", "Kind", "set_static", "use_module",
                           "kind", "write"],
                "jpeg": ["has_jbrd", "reconstruct"]},
    "img_jxl_enc": {"enew": ["encode", "encode_px", "encode_with_splines"]},
}
CFG_LABEL = [(re.compile(r'cfg\(\s*windows\s*\)'), "Windows"),
             (re.compile(r'cfg\(\s*target_os\s*=\s*"linux"\s*\)'), "Linux"),
             (re.compile(r'cfg\(\s*target_vendor\s*=\s*"apple"\s*\)'), "Apple")]
VALUE_MAX = 60                                      # longer const values are cut


# ---------------------------------------------------------------- lexer
RAW_RE = re.compile(r'[bc]?r(#*)"')


def lex(src):
    """-> (clean, nocom): `clean` has comments and the contents of string / char literals
    blanked, `nocom` only the comments (both keep every position and newline of src)"""
    clean, nocom = list(src), list(src)
    n = len(src)

    def blank(arr, a, b):
        for k in range(a, b):
            if src[k] != "\n":
                arr[k] = " "

    i = 0
    while i < n:
        c = src[i]
        if c == "/" and src.startswith("//", i):
            j = src.find("\n", i)
            j = n if j < 0 else j
            blank(clean, i, j)
            blank(nocom, i, j)
            i = j
        elif c == "/" and src.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if src.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif src.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            blank(clean, i, j)
            blank(nocom, i, j)
            i = j
        elif c in "rbc" and (i == 0 or not (src[i - 1].isalnum() or src[i - 1] == "_")):
            m = RAW_RE.match(src, i)
            if m:                                   # r"..", r#".."#, br"..": no escapes
                close = '"' + m.group(1)
                j = src.find(close, m.end())
                j = n if j < 0 else j
                blank(clean, m.end(), j)
                i = j + len(close)
            elif c in "bc" and i + 1 < n and src[i + 1] in "\"'":
                i += 1                              # b"..", b'.', c"..": the literal follows
            else:
                while i < n and (src[i].isalnum() or src[i] == "_"):
                    i += 1
        elif c.isalpha() or c == "_":
            while i < n and (src[i].isalnum() or src[i] == "_"):
                i += 1
        elif c == '"':
            j = i + 1
            while j < n and src[j] != '"':
                j += 2 if src[j] == "\\" else 1
            blank(clean, i + 1, j)
            i = j + 1
        elif c == "'":
            if i + 1 < n and src[i + 1] == "\\":    # '\n', '\'', '\u{..}'
                j = src.find("'", i + 3)
                j = n if j < 0 else j
                blank(clean, i + 1, j)
                i = j + 1
            elif i + 2 < n and src[i + 2] == "'":   # 'x'
                blank(clean, i + 1, i + 2)
                i += 3
            else:
                i += 1                              # a lifetime 'a
        else:
            i += 1
    return "".join(clean), "".join(nocom)


def match_close(clean, i):
    """index of the bracket closing the one at i"""
    depth = 0
    for j in range(i, len(clean)):
        ch = clean[j]
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
            if depth == 0:
                return j
    return len(clean) - 1


def scan_to(clean, i, end, stops, braces):
    """first index >= i of a char in `stops` at bracket depth 0; braces count as brackets
    only when `braces` (else a '{' is a stop when listed, or its block is skipped)"""
    depth = 0
    j = i
    while j < end:
        ch = clean[j]
        if depth == 0 and ch in stops:
            return j
        if ch in "([" or (braces and ch == "{"):
            depth += 1
        elif ch in ")]" or (braces and ch == "}"):
            depth -= 1
        elif ch == "{":
            j = match_close(clean, j)
        j += 1
    return end


def squash(s):
    return re.sub(r"\s+", " ", s).strip()


def strip_doc(s):
    """'/// text' -> 'text'"""
    s = s.strip()[3:]
    return s[1:] if s[:1] == " " else s


# ---------------------------------------------------------------- items
class Item:
    def __init__(self, **kw):
        self.cfg = ""
        self.members = []                   # impl / trait: items of the block
        self.fields = []                    # struct / enum: (vis, text, doc, trailing)
        self.field_attrs = []               # struct / enum: the attributes of each of fields
        self.__dict__.update(kw)


DOC_ATTR = re.compile(r"#\[\s*doc\s*\((.*)\)\s*\]$")


def is_hidden(attrs):
    """#[doc(hidden)] among the (squashed) attributes: not part of the public API
    (docs/VERSIONING.md), so neither in API.md nor in the API snapshot (apidiff.py).
    #[cfg_attr(COND, doc(hidden))] does not count: no cfg is evaluated here, so an item hidden
    only under a condition stays listed (in the snapshot too, the safe side)"""
    for a in attrs:
        m = DOC_ATTR.match(a)
        if m and any(p.strip() == "hidden" for p in split_top(m.group(1))):
            return True
    return False


def is_non_exhaustive(attrs):
    """#[non_exhaustive] among the (squashed) attributes (the attribute itself, not a doc alias
    or another text holding the word)"""
    return any(re.match(r"#\[\s*non_exhaustive\s*\]$", a) for a in attrs)


def top_commas(c, start, end):
    """the commas of c[start:end] outside brackets; c is lexed (comments and the contents of
    string and char literals blanked, lifetimes kept).  Each bracket kind is tracked on a stack:
    `>` closes only a `<` that is innermost (a comparison inside `[u8; (2 > 1) as usize]` or
    `{ N > 1 }` changes nothing, nor does `->`), a ), ] or } also closes the `<` left open inside
    it (`[u8; 1 << 2]`)"""
    out, stack = [], []
    for j in range(start, end):
        ch = c[j]
        if ch in "([{<":
            stack.append(ch)
        elif ch == ">":
            if stack and stack[-1] == "<" and c[j - 1:j] != "-":
                stack.pop()
        elif ch in ")]}":
            while stack and stack[-1] == "<":
                stack.pop()
            if stack:
                stack.pop()
        elif ch == "," and not stack:
            out.append(j)
    return out


def split_top(s):
    """s split at the commas outside brackets, string and char literals (top_commas)"""
    parts, a = [], 0
    for k in top_commas(lex(s)[0], 0, len(s)):
        parts.append(s[a:k])
        a = k + 1
    parts.append(s[a:])
    return parts


def field_list(text):
    """(k, e, [(a, b, attrs, f)]) of the field list of a tuple struct's signature or an enum
    variant: text[k] is its first ( or { outside brackets, text[e] the one closing it; per field its
    span a..b, its #[..] attributes and where the field itself begins (f); None without one"""
    c = lex(text)[0]
    stack, k = [], 0
    while k < len(c) and not (c[k] in "({" and not stack):
        if c[k] in "([{<":
            stack.append(c[k])
        elif c[k] == ">":
            if stack and stack[-1] == "<" and c[k - 1:k] != "-":
                stack.pop()
        elif c[k] in ")]}":
            while stack and stack[-1] == "<":
                stack.pop()
            if stack:
                stack.pop()
        k += 1
    if k >= len(c):
        return None
    e = match_close(c, k)
    parts, a = [], k + 1
    for b in top_commas(c, k + 1, e) + [e]:
        f, attrs = a, []
        while f < b and c[f].isspace():
            f += 1
        while c.startswith("#[", f):
            q = match_close(c, f + 1)
            attrs.append(squash(text[f:q + 1]))
            f = q + 1
            while f < b and c[f].isspace():
                f += 1
        parts.append((a, b, attrs, f))
        a = b + 1
    return k, e, parts


def hide_fields(text, rest=True, keep_types=False):
    """a tuple struct's signature or an enum variant without the names of its #[doc(hidden)]
    fields: each becomes `_` in a tuple (the positions stay; with keep_types its type stays, the
    attributes go: a constructor called with positional arguments names no field, so the snapshot
    keeps them where code outside can call it), braces end in `..` instead (a pattern without `..`
    must change when the first one comes; not when `rest` is False: a variant that is
    #[non_exhaustive] already needs `..`); unchanged when none is hidden"""
    fl = field_list(text) if "hidden" in text else None
    if fl is None:
        return text
    k, e, parts = fl
    fields, hidden = [], 0
    for a, b, attrs, f in parts:
        if is_hidden(attrs):
            hidden += 1
            if text[k] == "(":
                fields.append(text[f:b].strip() if keep_types else "_")
        elif text[a:b].strip():
            fields.append(text[a:b].strip())
    if not hidden:
        return text
    if text[k] == "(":
        return text[:k] + "(" + ", ".join(fields) + ")" + text[e + 1:]
    inner = ", ".join(fields + ([".."] if rest else []))
    return text[:k] + ("{ " + inner + " }" if inner else "{}") + text[e + 1:]


def classify(h):
    """(vis, kind, name) from the cleaned, squashed start of an item"""
    m = re.match(r"(pub(?:\s*\([^)]*\))?)\s+", h)
    vis = squash(m.group(1)) if m else ""
    rest = h[m.end():] if m else h
    toks = re.findall(r'"[^"]*"|[A-Za-z_][A-Za-z_0-9]*!?|\S', rest)
    k = 0
    while k < len(toks):
        t = toks[k]
        if t in ("async", "unsafe", "default", "safe"):
            k += 1
        elif t == "const" and k + 1 < len(toks) and toks[k + 1] in ("fn", "unsafe", "extern", "async"):
            k += 1
        elif t == "extern":
            if k + 1 < len(toks) and toks[k + 1] == "crate":
                return vis, "extern_crate", ""
            k += 2 if k + 1 < len(toks) and toks[k + 1].startswith('"') else 1
            if k < len(toks) and toks[k] == "{":
                return vis, "extern_block", ""
        else:
            break
    if k >= len(toks):
        return vis, "other", ""
    t = toks[k]
    name = toks[k + 1] if k + 1 < len(toks) else ""
    if t in ("fn", "struct", "enum", "union", "trait", "type", "mod", "const"):
        return vis, t, name
    if t == "static":
        return vis, "static", toks[k + 2] if name == "mut" and k + 2 < len(toks) else name
    if t in ("use", "impl"):
        return vis, t, ""
    if t == "macro_rules!":
        return vis, "macro", name
    return vis, "other", ""


def trailing_comment(src, pos):
    """the // comment after position pos on its line"""
    e = src.find("\n", pos)
    rest = src[pos:e if e >= 0 else len(src)]
    k = rest.find("//")
    if k < 0 or rest.startswith("///", k):
        return ""
    return rest[k + 2:].strip()


def sep_title(line):
    """'// ----- widget events' -> 'widget events'; None when the line is no separator"""
    m = re.match(r"\s*//\s*[-=]{3,}\s*(.*?)\s*[-=]*\s*$", line)
    return m.group(1) if m else None


class Parser:
    """one source file: lexed text, line table, items"""

    def __init__(self, path):
        self.path = path
        self.src = path.read_bytes().decode("utf-8")
        self.clean, self.nocom = lex(self.src)
        self.lines = self.src.split("\n")
        self.line_starts = [0]
        for ln in self.lines:
            self.line_starts.append(self.line_starts[-1] + len(ln) + 1)
        self.header_lines = 0

    def line_of(self, pos):
        lo, hi = 0, len(self.line_starts) - 1
        while lo < hi:
            mid = (lo + hi + 1) // 2
            if self.line_starts[mid] <= pos:
                lo = mid
            else:
                hi = mid - 1
        return lo

    def header(self):
        """the // block at the top of the file (comment prefix removed)"""
        out = []
        for ln in self.lines:
            s = ln.strip()
            if not s.startswith("//") or s.startswith("///") or s.startswith("//!"):
                break
            out.append(s[2:][1:] if s[2:3] == " " else s[2:])
        self.header_lines = len(out)
        while out and not out[-1].strip():
            out.pop()
        return [ln.rstrip() for ln in out]

    def docs(self, first_line, kw_line):
        """/// lines directly above first_line (attribute lines and plain // lines skipped, as
        rustc attaches them) and between the attributes and the keyword line"""
        out = []
        j = first_line - 1
        while j >= 0:
            s = self.lines[j].strip()
            if s.startswith("///"):
                out.append(strip_doc(s))
            elif not (s.startswith("#[") or s.startswith("#![") or (s.startswith("//") and not s.startswith("//!"))):
                break
            j -= 1
        out.reverse()
        for li in range(first_line, kw_line):
            if self.lines[li].strip().startswith("///"):
                out.append(strip_doc(self.lines[li]))
        while out and not out[0].strip():
            out.pop(0)
        while out and not out[-1].strip():
            out.pop()
        return out

    def gap(self, a_line, b_line):
        """(separator title, plain // lines right above b_line) of the lines a_line..b_line-1"""
        title, notes = None, []
        for li in range(max(a_line, self.header_lines), b_line):
            s = self.lines[li].strip()
            t = sep_title(s) if s.startswith("//") else None
            if t is not None:
                title, notes = t, []
            elif s.startswith("//") and not s.startswith("///"):
                notes.append(s[2:].strip())
            elif s.startswith("///") or s.startswith("#["):
                continue
            else:
                notes = []
        return title, notes

    def inner_attrs(self, start, end):
        """the #![..] attributes at the start of a file or block body, written as #[..]"""
        c = self.clean
        out, pos = [], start
        while True:
            while pos < end and c[pos].isspace():
                pos += 1
            if not c.startswith("#![", pos):
                return out
            e = match_close(c, pos + 2)
            out.append("#[" + squash(self.nocom[pos + 3:e + 1]))
            pos = e + 1

    def items(self, start, end):
        """the items between start and end (the file or a block body)"""
        c = self.clean
        out = []
        pos = start
        prev_line = self.line_of(start)
        while True:
            while pos < end and c[pos].isspace():
                pos += 1
            if pos >= end:
                break
            if c[pos] in ";,":
                pos += 1
                continue
            istart = pos
            attrs = []
            while c.startswith("#[", pos) or c.startswith("#![", pos):
                e = match_close(c, c.index("[", pos))
                attrs.append(squash(self.nocom[pos:e + 1]))     # comments out: #[non_exhaustive /* x */]
                pos = e + 1
                while pos < end and c[pos].isspace():
                    pos += 1
            if pos >= end:
                break
            if attrs and all(a.startswith("#!") for a in attrs):    # #![no_std] ...
                prev_line = self.line_of(pos)
                continue
            vis, kind, name = classify(squash(c[pos:pos + 400]))
            body = None
            if kind in ("const", "static", "use", "type", "extern_crate"):
                hend = scan_to(c, pos, end, ";", True)
            else:
                hend = scan_to(c, pos, end, "{;", False)
                if hend < end and c[hend] == "{":
                    body = (hend + 1, match_close(c, hend))
            first = self.line_of(istart)
            title, notes = self.gap(prev_line, first)
            it = Item(kind=kind, name=name, vis=vis, attrs=attrs, sig=squash(self.nocom[pos:hend]), body=body,
                      doc=self.docs(first, self.line_of(pos)), title=title, notes=notes, trailing="")
            if body is None:
                it.trailing = trailing_comment(self.src, min(hend + 1, end))
            if kind in ("impl", "trait") and body:
                it.members = self.items(*body)
            elif kind in ("struct", "enum", "union") and body:
                it.fields, it.field_attrs = self.fields(body[0], body[1], kind)
            out.append(it)
            pos = (body[1] + 1) if body else hend + 1
            prev_line = self.line_of(pos) + 1
        return out

    def fields(self, start, end, kind):
        """struct fields / enum variants: ([(vis, text, doc, trailing)], [their attributes])"""
        c = self.clean
        out, out_attrs = [], []
        a = start
        for j in top_commas(c, start, end) + [end]:     # a field ends at a ',' outside brackets
            pos, a = a, j + 1
            while pos < j and c[pos].isspace():
                pos += 1
            if pos >= j:
                continue
            fstart = pos
            attrs = []
            while c.startswith("#[", pos):
                e = match_close(c, c.index("[", pos))
                attrs.append(squash(self.nocom[pos:e + 1]))
                pos = e + 1
                while pos < j and c[pos].isspace():
                    pos += 1
            text = squash(self.nocom[pos:j])
            m = re.match(r"(pub(?:\s*\([^)]*\))?)\s+", text)
            vis = "pub" if kind == "enum" else (squash(m.group(1)) if m else "")
            if m:
                text = text[m.end():]
            if text:
                out.append((vis, text, self.docs(self.line_of(fstart), self.line_of(pos)),
                            trailing_comment(self.src, min(j + 1, end))))
                out_attrs.append(attrs)
        return out, out_attrs


def parse_use(text):
    """'pub use a::b::{c, d as e, f::*}' -> [(segments, alias, glob)]"""
    t = re.sub(r"^pub(\s*\([^)]*\))?\s+", "", squash(text))
    t = re.sub(r"^use\s+", "", t).rstrip(";").strip()
    out = []

    def walk(prefix, s):
        s = s.strip()
        if not s:
            return
        if s.endswith("}") and "{" in s:
            k = s.index("{")
            head = s[:k].rstrip(":").strip()
            pre = prefix + [p for p in head.split("::") if p]
            depth, cur, parts = 0, "", []
            for ch in s[k + 1:-1]:
                depth += (ch == "{") - (ch == "}")
                if ch == "," and depth == 0:
                    parts.append(cur)
                    cur = ""
                else:
                    cur += ch
            parts.append(cur)
            for p in parts:
                walk(pre, p)
            return
        alias = None
        m = re.match(r"(.*)\s+as\s+(\w+)$", s)
        if m:
            s, alias = m.group(1).strip(), m.group(2)
        segs = prefix + [p for p in s.split("::") if p]
        if segs and segs[-1] == "*":
            out.append((segs[:-1], None, True))
        else:
            out.append((segs, alias, False))

    walk([], t)
    return out


def cfg_of(attrs):
    for a in attrs:
        if re.search(r"cfg\(\s*test\s*\)", a):
            return "test"
        for rx, label in CFG_LABEL:
            if rx.search(a):
                return label
    return ""


# ---------------------------------------------------------------- modules
class Module:
    def __init__(self, path, name, parent, cfg, vis, item=None):
        self.path, self.name, self.parent = path, name, parent
        self.cfg, self.vis, self.item = cfg, vis, item
        self.items = []         # every item but mod / use (source order)
        self.children = {}      # name -> [Module]: one per cfg variant (`mod native` per platform)
        self.inline = []        # inline child modules (mod x { .. }) in source order
        self.uses = []          # (vis, [(segments, alias, glob)], text, #[doc(hidden)])
        self.header = []
        # #[doc(hidden)] pub mod (or #![doc(hidden)] inside): no path into it (an item it holds is
        # public only through a pub use)
        self.hidden = item is not None and is_hidden(item.attrs)

    def concealed(self):
        """hidden, or inside a hidden module"""
        m = self
        while m is not None and not m.hidden:
            m = m.parent
        return m is not None


def load_module(path, name, parent, cfg, vis, files, item=None):
    mod = Module(path, name, parent, cfg, vis, item)
    p = Parser(path)
    mod.hidden = mod.hidden or is_hidden(p.inner_attrs(0, len(p.clean)))
    files.append(mod)
    mod.header = p.header()
    child_dir = path.parent if path.name in ("lib.rs", "mod.rs") else path.parent / path.stem
    fill_module(mod, p, p.items(0, len(p.clean)), child_dir, path.parent, files)
    return mod


def fill_module(mod, p, items, child_dir, file_dir, files):
    for it in items:
        cfg = cfg_of(it.attrs)
        if cfg == "test":
            continue
        it.cfg = cfg or mod.cfg
        if it.kind == "mod":
            if it.body is not None:                             # mod name { .. }
                sub = Module(mod.path, it.name, mod, it.cfg, it.vis, it)
                sub.hidden = sub.hidden or is_hidden(p.inner_attrs(*it.body))
                mod.children.setdefault(it.name, []).append(sub)
                mod.inline.append(sub)
                fill_module(sub, p, p.items(*it.body), child_dir / it.name, file_dir, files)
                continue
            pattr = next((a for a in it.attrs if a.startswith("#[path")), None)
            if pattr:
                f = file_dir / re.search(r'"([^"]+)"', pattr).group(1)
            else:
                f = child_dir / (it.name + ".rs")
                if not f.exists():
                    f = child_dir / it.name / "mod.rs"
            if f.exists():
                mod.children.setdefault(it.name, []).append(load_module(f, it.name, mod, it.cfg, it.vis, files, it))
        elif it.kind == "use":
            mod.uses.append((it.vis, parse_use(it.sig), it.sig, is_hidden(it.attrs)))
        elif it.kind not in ("extern_crate", "extern_block", "other"):
            mod.items.append(it)


def is_exported_macro(it):
    return it.kind == "macro" and any("macro_export" in a for a in it.attrs)


class Crate:
    """a crate's modules and which of their items another crate can reach"""

    def __init__(self, name):
        self.name = name
        self.files = []                         # file modules in mod declaration order
        root = entrypoint(LIB / name, "lib")
        project_sources(root)  # same validation and reference traversal as build/lint/IDE
        self.root = load_module(root, name, None, "", "pub", self.files)
        self.reach = set()                      # id(item): public
        self.rexp = set()                       # id(item): public through a pub use
        self.ns = set()                         # id(module): reachable as a path
        self.done = set()
        self.external = []                      # (module, text): pub use of another crate
        self.visit_ns(self.root)
        for m in self.all_modules():            # #[macro_export]: at the crate root, from any module
            for it in m.items:
                if is_exported_macro(it) and not is_hidden(it.attrs):
                    self.reach.add(id(it))
        self.types = {it.name for m in self.all_modules() for it in m.items
                      if id(it) in self.reach and it.kind in ("struct", "enum", "union", "trait", "type")}

    def all_modules(self):
        out = []

        def walk(m):
            out.append(m)
            for variants in m.children.values():
                for ch in variants:
                    walk(ch)
        walk(self.root)
        return out

    def resolve(self, mod, segs):
        """[(module, rest of the path)] for a use path, one per cfg variant of the modules on
        the way (`native::Child` with three `mod native`: three); [(None, segs)] = another crate"""
        cur, k = mod, 0
        if not segs:
            return [(mod, [])]
        if segs[0] == "crate":
            cur, k = self.root, 1
        elif segs[0] == "self":
            k = 1
        elif segs[0] == "super":
            while k < len(segs) and segs[k] == "super":
                cur = cur.parent or cur
                k += 1
        elif segs[0] not in mod.children:
            return [(None, segs)]
        out = []

        def walk(cur, k):
            if k < len(segs) and segs[k] in cur.children:
                for ch in cur.children[segs[k]]:
                    walk(ch, k + 1)
            else:
                out.append((cur, segs[k:]))
        walk(cur, k)
        return out

    def visit_ns(self, mod):
        if id(mod) not in self.ns:
            self.ns.add(id(mod))
            self.flatten(mod, False)

    def flatten(self, mod, via_use):
        """mod's public names are visible from outside (via_use: through a glob pub use)"""
        key = (id(mod), via_use)
        if key in self.done:
            return
        self.done.add(key)
        for it in mod.items:
            if (it.vis == "pub" or is_exported_macro(it)) and not is_hidden(it.attrs):
                self.reach.add(id(it))
                if via_use:
                    self.rexp.add(id(it))
        for variants in mod.children.values():
            for ch in variants:
                if ch.vis == "pub" and not ch.hidden:
                    self.visit_ns(ch)
        for vis, trees, text, hidden in mod.uses:
            if vis != "pub" or hidden:
                continue
            ext = False
            for segs, alias, glob in trees:
                for target, rest in self.resolve(mod, segs):
                    if target is None:
                        ext = True
                    elif glob and not rest:
                        self.flatten(target, True)
                    elif not glob and len(rest) == 1:
                        self.mark(target, rest[0])
                    elif not glob and not rest and not target.hidden:
                        self.visit_ns(target)
            if ext and not via_use and (mod, text) not in self.external:
                self.external.append((mod, text))

    def mark(self, mod, name, depth=0):
        """the item `name` of mod is re-exported (but one marked #[doc(hidden)])"""
        found = False
        for it in mod.items:
            if it.name == name:
                if not is_hidden(it.attrs):
                    self.reach.add(id(it))
                    self.rexp.add(id(it))
                found = True
        for ch in mod.children.get(name, ()):
            if not ch.hidden:
                self.visit_ns(ch)
            found = True
        if found or depth > 8:
            return
        for _vis, trees, _text, _hidden in mod.uses:
            for segs, alias, glob in trees:
                for target, rest in self.resolve(mod, segs):
                    if target is None:
                        continue
                    if glob and not rest:
                        self.mark(target, name, depth + 1)
                    elif not glob and len(rest) == 1 and (alias or rest[0]) == name:
                        self.mark(target, rest[0], depth + 1)

    def file_list(self):
        skip = SKIP_FILES.get(self.name, set())
        return [f for f in self.files if f.path.name not in skip]


_CRATES = {}


def load_crate(name):
    """Crate(name), parsed once per process (generate() and tools/apidiff.py share it)"""
    if name not in _CRATES:
        _CRATES[name] = Crate(name)
    return _CRATES[name]


def impl_type(sig):
    """'impl<'a> Sp<'a>' -> ('Sp', False); 'impl Style for WinUi' -> ('WinUi', True)"""
    path, trait = impl_path(sig)
    return path[-1], trait


def impl_path(sig):
    """'impl inner::T' -> (['inner', 'T'], False): the path of the type an impl block is for"""
    s = re.sub(r"^(unsafe\s+)?impl\s*", "", sig)
    if s.startswith("<"):
        depth = 0
        for k, ch in enumerate(s):
            depth += (ch == "<") - (ch == ">")
            if depth == 0:
                s = s[k + 1:].strip()
                break
    trait = re.search(r"\bfor\b", s) is not None
    if trait:
        s = re.split(r"\bfor\b", s, maxsplit=1)[1].strip()
    s = re.sub(r"<.*", "", s.split(" where ")[0]).strip()
    path = [x.strip("&* ") for x in s.split("::") if x.strip("&* ")]
    return path or [""], trait


def own_types(crate, mod, sig):
    """[(module, type item)] an impl block of mod names (by its path: `impl inner::T` the T of
    inner, `impl T` the T of mod); [] when the path leads to no type of that name here (another
    crate, an alias the path does not follow: then the name decides)"""
    path, _trait = impl_path(sig)
    if mod is None:
        return []
    homes = [mod] if len(path) == 1 else [t for t, rest in crate.resolve(mod, path[:-1]) if t is not None and not rest]
    return [(m, x) for m in homes for x in m.items if x.name == path[-1] and x.kind in ("struct", "enum", "union", "type")]


def public_methods(crate, it, mod=None):
    """the members of an inherent impl block of a public type that are pub (none of them nor the
    block marked #[doc(hidden)]).  The type is the one the impl's path names from its module
    `mod` when there is one (own_types: a hidden or private type beside a public namesake
    elsewhere), else any public type of that name"""
    ty, trait = impl_type(it.sig)
    if trait or is_hidden(it.attrs):
        return []
    here = own_types(crate, mod, it.sig)
    if not (any(id(x) in crate.reach for _m, x in here) if here else ty in crate.types):
        return []
    return [m for m in it.members if m.vis == "pub" and m.kind in ("fn", "const", "type") and not is_hidden(m.attrs)]


# ---------------------------------------------------------------- markdown
def esc(text):
    """markdown-escape doc text outside `code` spans: * and < (emphasis, HTML), _ at the
    start of a word, backslashes"""
    parts = text.split("`")
    if len(parts) % 2 == 0:                     # an unpaired backtick: escape everything
        parts = [text.replace("`", "\\`")]
    for k in range(0, len(parts), 2):
        s = parts[k].replace("\\", "\\\\").replace("*", "\\*").replace("<", "&lt;")
        parts[k] = re.sub(r"(?<![A-Za-z0-9_\\])_(?=[A-Za-z0-9])", r"\\_", s)
    return "`".join(parts)


def code(s):
    """an inline code span holding s"""
    return f"`` {s} ``" if "`" in s else f"`{s}`"


def doc_md(doc, indent):
    """doc lines as markdown under a list item: prose lines escaped (markdown joins them),
    lines indented by two or more blanks (examples, aligned tables) as a text block"""
    out, block = [], []

    def flush():
        if block:
            cut = min(len(b) - len(b.lstrip(" ")) for b in block)
            out.append(indent + "```text")
            out.extend(indent + b[cut:] for b in block)
            out.append(indent + "```")
            block.clear()

    for d in doc:
        if d.startswith("  ") and d.strip():
            block.append(d.rstrip())
            continue
        flush()
        out.append((indent + esc(d.strip())) if d.strip() else "")
    flush()
    while out and not out[-1]:
        out.pop()
    return out


def rel(p):
    return p.relative_to(ROOT).as_posix()


def link(p):
    """a link from docs/API.md to a source file"""
    return f"[`{rel(p)}`](../{rel(p)})"


def cut_value(sig):
    """'X: T = long value' -> 'X: T = long va ...'"""
    m = re.match(r"(.*?[^=!<>])=(?!=)\s*(.*)$", sig)
    if not m:
        return sig
    val = m.group(2)
    if len(val) > VALUE_MAX:
        val = val[:VALUE_MAX - 3].rstrip() + " ..."
    return f"{m.group(1).rstrip()} = {val}"


def show_sig(it):
    s = re.sub(r"^pub(\s*\([^)]*\))?\s+", "", it.sig)
    if it.kind == "struct" and it.body is None:         # struct S(#[doc(hidden)] pub u32, ..);
        return hide_fields(s)
    if it.kind == "macro":
        return f"{it.name}!(...)"
    if it.kind == "static":
        return re.sub(r"\s*=.*$", "", s)
    if it.kind == "const":
        return cut_value(s)
    return s


def summary_line(f):
    """the first sentence-ish of a module header without 'name -- ' and the [asm source]"""
    if not f.header:
        return ""
    parts = [f.header[0]]
    for ln in f.header[1:]:
        if not ln.strip() or ln.startswith(" "):
            break
        parts.append(ln)
    s = " ".join(p.strip() for p in parts)
    s = re.sub(r"^\w+\s+--\s+", "", s)
    s = re.sub(r"\s*\[[^\]]*\]", "", s)
    s = squash(s)
    if len(s) > 160:
        s = s[:157].rsplit(" ", 1)[0] + " ..."
    return s


class Writer:
    def __init__(self):
        self.md = []
        self.slugs = set()
        self.missing = []
        self.count = 0

    def p(self, *lines):
        self.md.extend(lines)

    def heading(self, level, text):
        """a heading -> its GitHub anchor"""
        s = re.sub(r"[^\w\- ]", "", text.replace("`", "").strip().lower()).replace(" ", "-")
        base, n = s, 0
        while s in self.slugs:
            n += 1
            s = f"{base}-{n}"
        self.slugs.add(s)
        self.p("#" * level + " " + text, "")
        return s

    def note(self, f, what, documented):
        self.count += 1
        if not documented:
            self.missing.append(f"{rel(f.path)}: {what}")

    # ---- items
    def items(self, crate, f, items, show):
        """the items of one module that `show(item)` accepts, in source order"""
        run = []
        for it in items:
            if it.kind == "impl":
                ms = public_methods(crate, it, f)
                if not ms:
                    continue
                self.consts(f, run)
                self.p(f"**{code(re.sub(r'^unsafe ', '', it.sig))}**", "")
                for m in ms:
                    self.item(f, m)
                self.p("")
            elif show(it):
                if it.kind == "const":
                    run.append(it)
                else:
                    self.consts(f, run)
                    self.item(f, it)
                    self.p("")
        self.consts(f, run)

    def consts(self, f, run):
        """a run of consts as rust code blocks, split at separator titles"""
        if not run:
            return
        block, title = [], None
        for it in run:
            if it.title and it.title != title:
                if block:
                    self.p("```rust", *block, "```", "")
                    block = []
                title = it.title
                self.p(f"*{esc(title)}*", "")
            block += ["// " + n if n else "//" for n in it.notes]
            block += ["/// " + d if d else "///" for d in it.doc]
            line = cut_value(re.sub(r"^(pub(\s*\([^)]*\))?\s+)?const\s+", "", it.sig))
            block.append(line + ("  // " + it.trailing if it.trailing else ""))
            self.note(f, it.name, it.doc or it.trailing or it.notes)
        self.p("```rust", *block, "```", "")
        run.clear()

    def item(self, f, it):
        self.note(f, it.name or it.sig, it.doc or it.trailing)
        cfg = f" *({it.cfg})*" if it.cfg and it.cfg != f.cfg else ""
        self.p(f"- **{code(show_sig(it))}**{cfg}")
        self.p(*doc_md(it.doc or ([it.trailing] if it.trailing else []), "  "))
        if it.kind == "trait":
            for m in it.members:
                if m.kind in ("fn", "const", "type") and not is_hidden(m.attrs):
                    self.note(f, f"{it.name}::{m.name}", m.doc)
                    sig = re.sub(r'^pub\s+', '', m.sig)     # outside the f-string: Python 3.11 (README)
                    self.p(f"  - {code(sig)}")
                    self.p(*doc_md(m.doc, "    "))
        elif it.kind in ("struct", "union", "enum"):
            for (vis, text, doc, trailing), attrs in zip(it.fields, it.field_attrs):
                if vis != "pub" or is_hidden(attrs):
                    continue
                if it.kind == "enum":                   # V { #[doc(hidden)] x: u32, .. }, V(_, ..)
                    text = hide_fields(text, rest=not is_non_exhaustive(attrs))
                d = doc + ([trailing] if trailing else [])
                self.p(f"  - {code(text)}" + (f" -- {esc(d[0].strip())}" if d else ""))
                self.p(*doc_md(d[1:], "    "))

    # ---- sections
    def module_body(self, crate, f, show, header=True, macros_only=False):
        """header block, re-exports of other crates, items, inline modules (a hidden one, or one
        inside it, too when a pub use reaches into it; of any other, its #[macro_export] macros:
        macros_only)"""
        if header and f.header:
            self.p("```text", *f.header, "```", "")
        for m, text in crate.external:
            if m is f:
                self.p(f"Re-exports: {code(re.sub(r'^pub use ', '', text))}", "")
        self.items(crate, f, [it for it in f.items if is_exported_macro(it)] if macros_only else f.items, show)
        for sub in f.inline:
            if not macros_only and (id(sub) in crate.ns or sub.concealed() and has_public(crate, sub)):
                only = False
            elif has_macro(crate, sub):
                only = True
            else:
                continue
            self.p(f"**{code('mod ' + sub.name)}**" + (f" *({sub.cfg})*" if sub.cfg and sub.cfg != f.cfg else ""),
                   "")
            if sub.item is not None and sub.item.doc:
                self.p(*doc_md(sub.item.doc, ""), "")
            self.module_body(crate, sub, show, header=False, macros_only=only)

    def file_section(self, crate, f, level, show):
        name = f"`{crate.name}/{f.path.relative_to(LIB / crate.name).as_posix()}`"
        slug = self.heading(level, name + (f" ({f.cfg})" if f.cfg else ""))
        self.p(f"Source: {link(f.path)}", "")
        self.module_body(crate, f, show, header=f is not crate.root)
        return slug


def has_public(crate, f):
    for it in f.items:
        if id(it) in crate.reach or (it.kind == "impl" and public_methods(crate, it, f)):
            return True
    return any(m is f for m, _ in crate.external) or any((id(s) in crate.ns or s.concealed()) and has_public(crate, s)
                                                       or has_macro(crate, s) for s in f.inline)


def inline_tree(m):
    """the inline modules in module m, at any depth"""
    for s in m.inline:
        yield s
        yield from inline_tree(s)


def has_macro(crate, m):
    """whether module m or one inside it defines a public #[macro_export] macro (it is public at
    the crate root, also from a private module)"""
    return any(is_exported_macro(it) and id(it) in crate.reach for it in m.items) or \
        any(has_macro(crate, s) for s in m.inline)


def ui_section(w, crate):
    files = crate.file_list()
    byname = {f.path.name: f for f in files}
    reach = lambda it: id(it) in crate.reach  # noqa: E731
    w.p("**`Ui` methods by area** (signatures and descriptions in the sections below):", "")
    glance_at = len(w.md)
    w.p("")
    entries, glance, done = [], [], set()
    for title, names in UI_AREAS:
        fs = [byname[n] for n in names if n in byname]
        if not fs:
            continue
        done.update(n for n in names)
        slug = w.heading(3, title)
        entries.append((title, slug))
        methods = [m.name for f in fs for it in f.items if it.kind == "impl" and impl_type(it.sig)[0] == "Ui"
                   for m in public_methods(crate, it, f) if m.kind == "fn"]
        if methods:
            glance.append(f"- [{title}](#{slug}): " + ", ".join(f"`{m}`" for m in methods))
        if len(fs) == 1:
            w.p(f"Source: {link(fs[0].path)}", "")
            w.module_body(crate, fs[0], reach, header=fs[0] is not crate.root)
        else:
            for f in fs:
                w.file_section(crate, f, 4, reach)
    rest = [f for f in files if f.path.name not in done and has_public(crate, f)]
    if rest:
        entries.append(("other", w.heading(3, "Other modules")))
        for f in rest:
            w.file_section(crate, f, 4, reach)
    w.md[glance_at:glance_at] = glance
    return entries


def codec_section(w, crate):
    extra = CODEC_EXTRA.get(crate.name, {})
    root = crate.root
    entries = [("API", w.heading(3, f"`{crate.name}` API"))]
    w.module_body(crate, root, lambda it: id(it) in crate.reach, header=False)
    mods = []
    for f in crate.file_list():
        if f is root:
            continue
        want = extra.get(f.name, [])

        def show(it, want=want):                # a #[macro_export] macro is the crate root's
            return id(it) in crate.rexp or (id(it) in crate.reach and (want == "*" or it.name in want
                                                                     or is_exported_macro(it)))
        items = f.items + [it for s in inline_tree(f) for it in s.items if is_exported_macro(it)]
        if any(show(it) for it in items):
            where = f" (`{crate.name}::{f.name}`)" if id(f) in crate.ns else ""
            w.p(f"From {link(f.path)}{where}:", "")
            w.items(crate, f, items, show)
        if id(f) in crate.ns and f.parent is root:
            mods.append(f)
    if mods:
        entries.append(("modules", w.heading(3, f"`{crate.name}` modules")))
        w.p("The codec's building blocks (public for the codec test app `codectest`; see their "
            "source headers):", "")
        w.p("| Module | Content |", "|---|---|")
        for f in mods:
            w.p(f"| [`{crate.name}::{f.name}`](../{rel(f.path)}) | {esc(summary_line(f)).replace('|', '/')} |")
        w.p("")
    return entries


def generate():
    w = Writer()
    w.p("# JFLib API reference", "",
        "Generated by `python tools/gendoc.py` from the doc comments of `lib` -- do not edit by "
        "hand; `python tools/gendoc.py --check` tells whether this file is up to date.", "",
        "Every crate is `#![no_std]`. An app depends on `ui` (which brings `gfx`, `text`, `plat`, "
        "`base`, `img_core` and the codecs), links one style crate as `style` and calls `ui::run` "
        "(docs/GUIDE.md). Colours are `0xAARRGGBB`, straight alpha in the API, premultiplied "
        "(`FMT_PARGB`) in images. UI sizes are DIP (96 dpi = 100 %), drawing works in pixels. "
        "A name in a description such as `ui_box_begin` or `[img_save]` is the assembly routine the "
        "function was ported from; the algorithm specs in `legacy/ASMLIB/docs/modules/*.md` describe "
        "both versions.", "",
        "Not listed here: `simd` (the SSE2 / AVX2 kernel layer, see `lib/simd/README.md`), "
        "the style crates (docs/STYLES.md), plugins (`plugins/README.md`).", "")
    toc_at = len(w.md) + 2
    w.heading(2, "Contents")
    toc = []
    for name, title, kind in CRATES:
        crate = load_crate(name)
        slug = w.heading(2, name)
        w.p(f"*{title}* -- crate root {link(crate.root.path)}", "")
        if crate.root.header:
            w.p("```text", *crate.root.header, "```", "")
        if name == "ui":
            entries = ui_section(w, crate)
        elif kind == "codec":
            entries = codec_section(w, crate)
        else:
            entries = []
            reach = lambda it, c=crate: id(it) in c.reach  # noqa: E731
            for f in crate.file_list():
                if not has_public(crate, f):
                    continue
                if f is crate.root:
                    entries.append(("lib.rs", w.heading(3, f"`{name}` crate root")))
                    w.module_body(crate, f, reach, header=False)
                else:
                    label = f.path.relative_to(LIB / name).as_posix() + (f" ({f.cfg})" if f.cfg else "")
                    entries.append((label, w.file_section(crate, f, 3, reach)))
        toc.append(f"- [{name}](#{slug}) -- {title}")
        if entries:
            toc.append("  <br>" + " · ".join(f"[{label}](#{s})" for label, s in entries))
    w.md[toc_at:toc_at] = toc + [""]
    text = re.sub(r"\n{3,}", "\n\n", "\n".join(w.md).rstrip() + "\n")
    return text, w


def main():
    args = sys.argv[1:]
    if "-h" in args or "--help" in args:
        print(__doc__)
        return 0
    text, w = generate()
    data = text.encode("utf-8")
    if "--check" in args:
        old = OUT.read_bytes().replace(b"\r\n", b"\n") if OUT.exists() else b""
        stale = old != data
        print(f"{rel(OUT)}: {'OUT OF DATE -- run python tools/gendoc.py' if stale else 'up to date'} "
              f"({w.count} items, {len(w.missing)} without a comment)")
        rc = 1 if stale else 0
    else:
        import crates_accept
        copy = crates_accept.facade_doc(FACADE_COPY.name, text).encode("utf-8")
        for out, d in ((OUT, data), (FACADE_COPY, copy)):
            out.parent.mkdir(parents=True, exist_ok=True)
            out.write_bytes(d)
        print(f"wrote {rel(OUT)}: {len(data)} bytes, {w.count} items, {len(w.missing)} without a comment")
        rc = 0
    if "--missing" in args:
        for m in w.missing:
            print("  " + m)
    if "--api" in args:                         # the API since the last release (apidiff.py)
        import apidiff
        base, path = apidiff.baseline()
        if base is None:
            print("API: no release snapshot in docs/api yet (python build_rs.py api-diff --snapshot)")
        else:
            print(apidiff.summary(apidiff.diff(apidiff.read_snapshot(path), apidiff.current_lines()), base))
    return rc


if __name__ == "__main__":
    sys.exit(main())

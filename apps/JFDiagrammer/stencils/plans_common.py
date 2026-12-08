#!/usr/bin/env python3
# plans_common.py -- (JD31) shared helpers of the generators of the plan stencils (make_walls.py,
# make_dimensions.py, make_furniture.py, make_annotations.py, make_title_blocks.py,
# make_install.py, make_signs.py; (JD34) make_smart_home.py, make_escape_plan.py, make_net_docs.py).
# Not a generator itself.  A generator of another stage sets TAG (plans_common.TAG = "JD34") for the
# head lines it writes.
#
# A generator builds Master objects and hands them with the stencil's head to write_stencil(): it
# writes <folder>/stencil.txt and one <folder>/<file>.master per master, deterministic, and removes
# .master files of the folder that it did not write.  The source format is stencils/README.md.
#
# Lengths: metric masters in mm, the US fassung in inches; a cell with a length gets both
# (cell(name, "40 mm", "1.5 in")).  Paper lengths (arrows, symbols, text boxes that print alike on
# every scale) are written as k * User.S, User.S = drawing units per paper unit of the page the
# shape lies on (ThePage!DrawingScale / ThePage!PageScale), see paper().

import os

HERE = os.path.dirname(os.path.abspath(__file__))
TAG = "JD31"
LANGS = ("de", "en", "es", "it", "fr")


def n(x):
    """a number as the source writes it (no trailing zeros)"""
    s = f"{x:.5f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def mm(x):
    return f"{n(x)} mm"


def inch(x):
    return f"{n(x)} in"


def paper(m, us=None):
    """a length on paper: m mm (US: us in, default m / 25) times User.S"""
    if us is None:
        us = m / 25.0
    return (f"{n(m)} mm*User.S", f"{n(us)} in*User.S")


def q(s):
    """a string constant in quotes (quotes doubled)"""
    return '"' + s.replace('"', '""') + '"'


def five(d):
    """a dict lang -> text, checked to have all five"""
    missing = [l for l in LANGS if l not in d]
    if missing:
        raise ValueError(f"missing languages {missing} in {d}")
    return d


class Master:
    """one .master file"""

    def __init__(self, file, name_u, names, prompts, keywords, comment="", text=None, style=None, line_style=None,
                 fill_style=None, text_style=None, scale=None, size=None, include=None, hidden=False, svg=None,
                 layer=None, shape_categories=None):
        self.file = file
        self.name_u = name_u
        self.names = five(names)
        self.prompts = five(prompts)
        self.keywords = five(keywords) if keywords else None
        self.comment = comment
        self.text = five(text) if text else None
        self.style = style
        self.line_style = line_style
        self.fill_style = fill_style
        self.text_style = text_style
        self.scale = scale
        self.size = size
        self.include = include
        self.hidden = hidden
        self.svg = svg
        # (JD52, SH-G02) `layer:` (NameUniv of diagram_io's LAYERS, "-": none) and `shape_categories:`
        # ("-": none) when the master differs from its stencil
        self.layer = layer
        self.shape_categories = shape_categories
        self.shape = []          # (cell, value, us)
        self.sections = []       # rendered section texts, in order
        self.parts = []          # rendered parts (appended after the sections)

    # ---- single cells of [Shape] (a cell set again replaces the earlier one)
    def cell(self, name, value, us=None):
        self.shape = [c for c in self.shape if c[0] != name]
        self.shape.append((name, value, us))
        return self

    def cells(self, **kw):
        for k, v in kw.items():
            if isinstance(v, tuple):
                self.cell(k, v[0], v[1])
            else:
                self.cell(k, v)
        return self

    # ---- sections
    def raw(self, text):
        self.sections.append(text.rstrip("\n") + "\n")
        return self

    def user(self, rows):
        """rows: list of (name, value[, us][, comment])"""
        out = "[User]\n"
        for r in rows:
            name, value = r[0], r[1]
            us = r[2] if len(r) > 2 else None
            com = r[3] if len(r) > 3 else None
            if com:
                out += f"# {com}\n"
            out += f"{name}: Value = {value}\n"
            if us is not None:
                out += f"{' ' * (len(name) + 2)}Value.us = {us}\n"
        return self.raw(out)

    def props(self, rows):
        """rows: dicts with name, label (5), prompt (5), type, value (or value/us), format (str or 5),
        invisible, sortkey"""
        out = "[Property]\n"
        for p in rows:
            name = p["name"]
            pad = " " * (len(name) + 2)
            out += f"{name}: Type = {p.get('type', 0)}\n"
            for l in LANGS:
                out += f"{pad}Label.{l} = {q(p['label'][l])}\n"
            for l in LANGS:
                out += f"{pad}Prompt.{l} = {q(p['prompt'][l])}\n"
            fmt = p.get("format")
            if isinstance(fmt, dict):
                for l in LANGS:
                    out += f"{pad}Format.{l} = {q(fmt[l])}\n"
            elif fmt is not None:
                out += f"{pad}Format = {fmt}\n"
            if "format_us" in p:
                out += f"{pad}Format.us = {p['format_us']}\n"
            if "value" in p:
                out += f"{pad}Value = {p['value']}\n"
            if "value_us" in p:
                out += f"{pad}Value.us = {p['value_us']}\n"
            if p.get("invisible"):
                out += f"{pad}Invisible = TRUE\n"
            if "sortkey" in p:
                out += f"{pad}SortKey = {q(p['sortkey'])}\n"
        return self.raw(out)

    def actions(self, rows):
        """rows: dicts with name, menu (5), action, checked, flyout, disabled, begin_group"""
        out = "[Actions]\n"
        for a in rows:
            name = a["name"]
            pad = " " * (len(name) + 2)
            out += f"{name}: Action = {a.get('action', '0')}\n"
            extra = []
            if "checked" in a:
                extra.append(f"Checked = {a['checked']}")
            if a.get("flyout"):
                extra.append("FlyoutChild = TRUE")
            if "disabled" in a:
                extra.append(f"Disabled = {a['disabled']}")
            if a.get("begin_group"):
                extra.append("BeginGroup = TRUE")
            if extra:
                out += f"{pad}{'; '.join(extra)}\n"
            for l in LANGS:
                out += f"{pad}Menu.{l} = {q(a['menu'][l])}\n"
        return self.raw(out)

    def controls(self, rows):
        """rows: dicts with name, x, y (or (metric, us) tuples), xdyn, ydyn, xcon, ycon, tip (5)"""
        out = "[Controls]\n"
        for c in rows:
            name = c["name"]
            pad = " " * (len(name) + 2)
            x, y = c["x"], c["y"]
            xs, xu = (x if isinstance(x, tuple) else (x, None))
            ys, yu = (y if isinstance(y, tuple) else (y, None))
            out += f"{name}: X = {xs}; Y = {ys}\n"
            if xu is not None:
                out += f"{pad}X.us = {xu}\n"
            if yu is not None:
                out += f"{pad}Y.us = {yu}\n"
            out += f"{pad}XDyn = {c.get('xdyn', 'Controls.' + name)}; YDyn = {c.get('ydyn', 'Controls.' + name + '.Y')}\n"
            out += f"{pad}XCon = {c.get('xcon', 0)}; YCon = {c.get('ycon', 0)}; CanGlue = {c.get('canglue', 'FALSE')}\n"
            for l in LANGS:
                out += f"{pad}Tip.{l} = {q(c['tip'][l])}\n"
        return self.raw(out)

    def connections(self, pts):
        """pts: (x, y[, dirx, diry[, type]])"""
        out = "[Connection]\n"
        for p in pts:
            x, y = p[0], p[1]
            dx = p[2] if len(p) > 2 else 0
            dy = p[3] if len(p) > 3 else 0
            row = f"Row  X = {x}; Y = {y}; DirX = {dx}; DirY = {dy}"
            if len(p) > 4:
                row += f"; Type = {p[4]}"
            out += row + "\n"
        return self.raw(out)

    def fields(self, rows):
        """rows: dicts with value, type, format, format_us, unit, unit_us"""
        out = "[Field]\n"
        for f in rows:
            row = f"Row  Value = {f['value']}"
            if "unit" in f:
                row += f"; Unit = {f['unit']}"
            row += f"; Format = {f.get('format', q('@'))}; Type = {f.get('type', 0)}"
            out += row + "\n"
            if "unit_us" in f:
                out += f"     Unit.us = {f['unit_us']}\n"
            if "format_us" in f:
                out += f"     Format.us = {f['format_us']}\n"
        return self.raw(out)

    def chars(self, rows):
        out = "[Character]\n"
        for r in rows:
            out += "Row  " + "; ".join(f"{k} = {v}" for k, v in r.items()) + "\n"
        return self.raw(out)

    def paras(self, rows):
        out = "[Paragraph]\n"
        for r in rows:
            out += "Row  " + "; ".join(f"{k} = {v}" for k, v in r.items()) + "\n"
        return self.raw(out)

    def geom(self, rows, nofill=False, noline=False, noshow=None, comment=None):
        """rows: geometry row strings (moveto() ...); nofill/noline: TRUE or a formula"""
        out = ""
        if comment:
            out += f"# {comment}\n"
        out += "[Geometry]\n"
        if nofill:
            out += f"NoFill = {'TRUE' if nofill is True else nofill}\n"
        if noline:
            out += f"NoLine = {'TRUE' if noline is True else noline}\n"
        if noshow is not None:
            out += f"NoShow = {'TRUE' if noshow is True else noshow}\n"
        out += "".join(rows)
        return self.raw(out)

    # ---- parts (a group's subshapes, stencils/README.md "Gruppen aus Teilen")
    def part(self, name, text):
        self.parts.append(f"[Part {name}]\n" + text.rstrip("\n") + "\n")
        return self

    # ---- output
    def render(self, gen):
        s = f"# Erzeugt von stencils/{gen} ({TAG}) -- nicht von Hand ändern.\n"
        for line in self.comment.strip("\n").splitlines():
            s += f"# {line}".rstrip() + "\n" if line else "#\n"
        s += f"master: {self.name_u}\n"
        for l in LANGS:
            s += f"name.{l}: {self.names[l]}\n"
        for l in LANGS:
            s += f"prompt.{l}: {self.prompts[l]}\n"
        if self.keywords:
            for l in LANGS:
                s += f"keywords.{l}: {self.keywords[l]}\n"
        if self.text:
            for l in LANGS:
                s += f"text.{l}: {self.text[l]}\n"
        for key in ("style", "line_style", "fill_style", "text_style", "scale", "size", "include", "svg"):
            v = getattr(self, key)
            if isinstance(v, tuple):
                s += f"{key}: {v[0]}\n{key}.us: {v[1]}\n"
            elif v:
                s += f"{key}: {v}\n"
        if self.hidden:
            s += "hidden: true\n"
        if self.layer:
            s += f"layer: {self.layer}\n"
        if self.shape_categories:
            s += f"shape_categories: {self.shape_categories}\n"
        s += "\n[Shape]\n"
        # a line style Connector brings the design's arrowheads (QuickStyleType 3): the plan
        # symbols draw their own ends
        if "Connector" in (self.style, self.line_style):
            for c in ("BeginArrow", "EndArrow"):
                if not any(x[0] == c for x in self.shape):
                    self.shape.append((c, "0", None))
        for name, value, us in self.shape:
            s += f"{name} = {value}\n"
            if us is not None:
                s += f"{name}.us = {us}\n"
        for sec in self.sections:
            s += "\n" + sec
        for p in self.parts:
            s += "\n" + p
        return s


# ------------------------------------------------------------------------------- geometry rows

def moveto(x, y):
    return f"MoveTo  X = {x}; Y = {y}\n"


def lineto(x, y):
    return f"LineTo  X = {x}; Y = {y}\n"


def arcto(x, y, a):
    """a circular arc to (x, y) with bow a (the distance of its middle from the chord, positive to
    the left of the way)"""
    return f"ArcTo  X = {x}; Y = {y}; A = {a}\n"


def earcto(x, y, a, b, c="0 deg", d="1"):
    """an elliptical arc to (x, y) through (a, b); c the major axis' angle, d the ratio"""
    return f"EllipticalArcTo  X = {x}; Y = {y}; A = {a}; B = {b}; C = {c}; D = {d}\n"


def ellipse(cx, cy, rx, ry):
    """a closed ellipse: centre, a point at the end of each axis"""
    return f"Ellipse  X = {cx}; Y = {cy}; A = {cx}+{rx}; B = {cy}; C = {cx}; D = {cy}+{ry}\n"


def circle(cx, cy, r):
    return ellipse(cx, cy, r, r)


def poly(pts, close=True):
    rows = [moveto(*pts[0])] + [lineto(x, y) for x, y in pts[1:]]
    if close:
        rows.append(lineto(*pts[0]))
    return rows


def rect(x0, y0, x1, y1):
    return poly([(x0, y0), (x1, y0), (x1, y1), (x0, y1)])


def seg(x0, y0, x1, y1):
    return [moveto(x0, y0), lineto(x1, y1)]


def W(f):
    """a fraction of the width as a formula"""
    return "0" if f == 0 else ("Width" if f == 1 else f"Width*{n(f)}")


def H(f):
    return "0" if f == 0 else ("Height" if f == 1 else f"Height*{n(f)}")


# ------------------------------------------------------------------------------- colours

def theme(name):
    return f'THEMEGUARD(THEMEVAL("{name}"))'


DARK = 'THEMEGUARD(THEMEVAL("Dark"))'
LIGHT = 'THEMEGUARD(THEMEVAL("Light"))'
SLATE = 'THEMEGUARD(THEMEVAL("VariantColor7"))'


# ------------------------------------------------------------------------------- writing

def write_stencil(folder, gen, head, masters):
    """head: dict with stencil, file, name (5), category, quick, comment; masters: list of Master"""
    d = os.path.join(HERE, folder)
    os.makedirs(d, exist_ok=True)
    seen = set()
    for m in masters:
        if m.file in seen:
            raise ValueError(f"{folder}: two masters in {m.file}")
        seen.add(m.file)
    s = f"# Erzeugt von stencils/{gen} ({TAG}) -- nicht von Hand ändern.\n"
    for line in head.get("comment", "").strip("\n").splitlines():
        s += f"# {line}".rstrip() + "\n" if line else "#\n"
    s += f"stencil: {head['stencil']}\nfile: {head['file']}\n"
    for l in LANGS:
        s += f"name.{l}: {head['name'][l]}\n"
    s += f"category: {head['category']}\n"
    s += "masters: " + ", ".join(m.file for m in masters if not getattr(m, "unlisted", False)) + "\n"
    if head.get("quick"):
        s += f"quick: {head['quick']}\n"
    # (JD52, SH-G02) the layer and the categories of every master
    if head.get("layer"):
        s += f"layer: {head['layer']}\n"
    if head.get("shape_categories"):
        s += f"shape_categories: {head['shape_categories']}\n"
    _write(os.path.join(d, "stencil.txt"), s)
    for m in masters:
        _write(os.path.join(d, m.file + ".master"), m.render(gen))
    for f in os.listdir(d):
        if f.endswith(".master") and f[:-7] not in seen:
            os.remove(os.path.join(d, f))


def _write(path, text):
    with open(path, "w", encoding="utf-8", newline="\n") as fh:
        fh.write(text)


def write_inc(folder, name, gen, text):
    d = os.path.join(HERE, folder)
    os.makedirs(d, exist_ok=True)
    _write(os.path.join(d, name), f"# Erzeugt von stencils/{gen} ({TAG}) -- nicht von Hand ändern.\n" + text)

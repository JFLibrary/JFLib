#!/usr/bin/env python3
# wf_common.py -- (JD39) shared helpers of make_wireframe.py: the wireframe and website stencils
# (FEATURES 4.2, Software und Datenbank › Drahtmodell, › Webdiagramm).  Not a generator itself.
#
# The look (stencils/README.md › "Drahtmodelle und Websites (JD39)"):
#
# - Grey on purpose: a wireframe shows structure, not a visual design.  Every master writes its
#   greys as constants and locks them against designs (LockThemeColors, LockThemeEffects,
#   ShdwPattern 0) -- the one reasoned exception to "keine festen Farben" (SH-G01).  The typeface
#   is the design's (NetLab: the NetLab font); sizes are fixed per kind of text.
# - Lengths in pixels: 1 px = 0.2 mm (US 0.008 in), so the usual screen sizes fit the paper (a
#   phone of 360 x 640 px is 72 x 128 mm, a browser of 1280 x 800 px fits A4 landscape).  Every
#   master and part has User.P = one pixel; geometry is written as fractions of the box and
#   multiples of User.P (a check box stays 16 px when its label grows).
# - SKETCH: boxes are drawn by hand, roughly: the fill is a closed path whose edges bow a little,
#   the outline four strokes along the same bows that overshoot some corners.  With SKETCH False
#   the same tables give clean rectangles.
#
# A master is a WM, its parts WPart (stencils/README.md › "Gruppen aus Teilen"); both collect
# cells and sections and render them once (every section but [Geometry] only once).

import os

import plans_common as pc
from plans_common import LANGS, five, n, q

pc.TAG = "JD39"
GEN = "make_wireframe.py"
HERE = pc.HERE

SKETCH = True

PX_MM = 0.2
PX_IN = 0.008


def px(v):
    """v pixels as a constant length: (metric, US)"""
    return (f"{n(v * PX_MM)} mm", f"{n(v * PX_IN)} in")


def P(k):
    """k pixels as a formula (User.P is one pixel in every master and part)"""
    if k == 0:
        return "0"
    if k < 0:
        return "-" + P(-k)
    if k == 1:
        return "User.P"
    return f"User.P*{n(k)}"


def T(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


# ------------------------------------------------------------------------------- colours

INK = "#404040"     # text
LINE = "#595959"    # outlines and strokes
MID = "#A6A6A6"     # secondary strokes, placeholders, disabled
SOFT = "#D9D9D9"    # placeholder areas
PALE = "#F2F2F2"    # control backgrounds
WHITE = "#FFFFFF"
DARK = "#595959"    # the active or primary fill (white text on it)


def rgb(c):
    """a #RRGGBB constant as a formula term"""
    return f"RGB({int(c[1:3], 16)},{int(c[3:5], 16)},{int(c[5:7], 16)})"


def pick(cond, a, b):
    """IF(cond, colour a, colour b) as a formula"""
    return f"IF({cond},{rgb(a)},{rgb(b)})"


# ------------------------------------------------------------------------------- formula terms

def plus(*terms):
    """terms joined with +; '0' and '' drop out, a term starting with - keeps its sign"""
    out = ""
    for t in terms:
        t = str(t)
        if t in ("0", ""):
            continue
        if not out:
            out = t
        elif t.startswith("-"):
            out += t
        else:
            out += "+" + t
    return out or "0"


def minus(a, b):
    b = str(b)
    if b in ("0", ""):
        return str(a)
    if any(c in b for c in "+-") and not (b.startswith("(") and b.endswith(")")):
        b = f"({b})"
    if str(a) in ("0", ""):
        return "-" + b
    return f"{a}-{b}"


def W(f):
    return "0" if f == 0 else ("Width" if f == 1 else f"Width*{n(f)}")


def H(f):
    return "0" if f == 0 else ("Height" if f == 1 else f"Height*{n(f)}")


# ------------------------------------------------------------------------------- geometry rows

def moveto(x, y):
    return f"MoveTo  X = {x}; Y = {y}\n"


def lineto(x, y):
    return f"LineTo  X = {x}; Y = {y}\n"


def arcto(x, y, a):
    """a circular arc to (x, y) whose middle lies a right of the chord (positive: outward on a
    counter-clockwise outline)"""
    return f"ArcTo  X = {x}; Y = {y}; A = {a}\n"


def ellipse_row(cx, cy, rx, ry):
    return f"Ellipse  X = {cx}; Y = {cy}; A = {plus(cx, rx)}; B = {cy}; C = {cx}; D = {plus(cy, ry)}\n"


def poly(pts, close=True):
    rows = [moveto(*pts[0])] + [lineto(x, y) for x, y in pts[1:]]
    if close:
        rows.append(lineto(*pts[0]))
    return rows


def sec(rows, nofill=False, noline=False, noshow=None, comment=None):
    """one [Geometry] section; nofill/noline/noshow: True or a formula"""
    out = f"# {comment}\n" if comment else ""
    out += "[Geometry]\n"
    if nofill:
        out += f"NoFill = {'TRUE' if nofill is True else nofill}\n"
    if noline:
        out += f"NoLine = {'TRUE' if noline is True else noline}\n"
    if noshow is not None and noshow is not False:
        out += f"NoShow = {'TRUE' if noshow is True else noshow}\n"
    out += "".join(rows)
    return out


def hide_or(a, b):
    """NoShow of two conditions (None: none)"""
    if a is None or a is False:
        return b
    if b is None or b is False:
        return a
    return f"OR({a},{b})"


# the hand: per edge (bottom, right, top, left) the sign of the bow and how far the stroke runs
# past its start and its end (as a part of the overshoot)
_HANDS = [
    [(1, 0.9, 0.3), (-1, 0.2, 1.0), (1, 0.7, 0.1), (-1, 0.1, 0.8)],
    [(-1, 0.3, 1.0), (1, 0.8, 0.1), (-1, 0.1, 0.9), (1, 1.0, 0.2)],
    [(1, 0.2, 0.8), (1, 0.9, 0.2), (-1, 0.8, 0.3), (-1, 0.3, 0.9)],
    [(-1, 1.0, 0.1), (-1, 0.2, 0.7), (1, 0.3, 1.0), (1, 0.9, 0.1)],
]


def signed(term, sign):
    return term if sign > 0 else "-" + term


def box(x0, y0, x1, y1, seed=0, fill=True, line=True, noshow=None, comment=None):
    """a rectangle from (x0, y0) to (x1, y1) (formulas) -> [Geometry] sections.  SKETCH: the fill
    a closed path with bowed edges (no line), the outline four strokes along the same bows (no
    fill) that run past some corners; else one plain rectangle"""
    if not SKETCH or not line:
        rows = poly([(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
        return [sec(rows, nofill=not fill, noline=not line, noshow=noshow, comment=comment)]
    w = minus(x1, x0)
    h = minus(y1, y0)
    bh = f"MIN(User.P*1.3,({w})*0.025)"
    bv = f"MIN(User.P*0.9,({h})*0.05)"
    oh = f"MIN(User.P*2.5,({w})*0.08)"
    ov = f"MIN(User.P*2.5,({h})*0.12)"
    hand = _HANDS[seed % len(_HANDS)]
    edges = [((x0, y0), (x1, y0), bh, oh, (1, 0)), ((x1, y0), (x1, y1), bv, ov, (0, 1)),
             ((x1, y1), (x0, y1), bh, oh, (-1, 0)), ((x0, y1), (x0, y0), bv, ov, (0, -1))]
    out = []
    if fill:
        rows = [moveto(x0, y0)]
        for (a, b, bow, _, _), (sign, _, _) in zip(edges, hand):
            rows.append(arcto(b[0], b[1], signed(bow, sign)))
        out.append(sec(rows, noline=True, noshow=noshow, comment=comment))
    rows = []
    for (a, b, bow, o, d), (sign, s0, s1) in zip(edges, hand):
        ax = a[0] if d[0] == 0 else (minus(a[0], f"{o}*{n(s0)}") if d[0] > 0 else plus(a[0], f"{o}*{n(s0)}"))
        ay = a[1] if d[1] == 0 else (minus(a[1], f"{o}*{n(s0)}") if d[1] > 0 else plus(a[1], f"{o}*{n(s0)}"))
        bx = b[0] if d[0] == 0 else (plus(b[0], f"{o}*{n(s1)}") if d[0] > 0 else minus(b[0], f"{o}*{n(s1)}"))
        by = b[1] if d[1] == 0 else (plus(b[1], f"{o}*{n(s1)}") if d[1] > 0 else minus(b[1], f"{o}*{n(s1)}"))
        rows += [moveto(ax, ay), arcto(bx, by, signed(bow, sign))]
    out.append(sec(rows, nofill=True, noshow=noshow, comment=None if fill else comment))
    return out


def stroke(x0, y0, x1, y1, seed=0, noshow=None, comment=None):
    """a straight line (formulas) -> a [Geometry] section; SKETCH: a slight bow"""
    if SKETCH:
        l = f"SQRT(({minus(x1, x0)})^2+({minus(y1, y0)})^2)"
        rows = [moveto(x0, y0), arcto(x1, y1, signed(f"MIN(User.P*0.8,{l}*0.02)", 1 if seed % 2 == 0 else -1))]
    else:
        rows = [moveto(x0, y0), lineto(x1, y1)]
    return sec(rows, nofill=True, noshow=noshow, comment=comment)


def strokes(lines, noshow=None, comment=None):
    """several straight lines in one section (no fill): [(x0, y0, x1, y1), ...]"""
    rows = []
    for k, (x0, y0, x1, y1) in enumerate(lines):
        rows.append(moveto(x0, y0))
        if SKETCH:
            l = f"SQRT(({minus(x1, x0)})^2+({minus(y1, y0)})^2)"
            rows.append(arcto(x1, y1, signed(f"MIN(User.P*0.6,{l}*0.02)", 1 if k % 2 == 0 else -1)))
        else:
            rows.append(lineto(x1, y1))
    return sec(rows, nofill=True, noshow=noshow, comment=comment)


def circle(cx, cy, r, fill=True, line=True, noshow=None, comment=None):
    """a circle (formulas) -> one [Geometry] section"""
    return sec([ellipse_row(cx, cy, r, r)], nofill=not fill, noline=not line, noshow=noshow, comment=comment)


def pill(x0, y0, x1, y1, r=None, fill=True, line=True, noshow=None, comment=None):
    """a rectangle with round ends (r: the corner radius, default half the height) -> a section"""
    r = r or f"({minus(y1, y0)})*0.5"
    k = f"({r})*0.29289"
    rows = [moveto(plus(x0, r), y0), lineto(minus(x1, r), y0), arcto(x1, plus(y0, r), k), lineto(x1, minus(y1, r)),
            arcto(minus(x1, r), y1, k), lineto(plus(x0, r), y1), arcto(x0, minus(y1, r), k), lineto(x0, plus(y0, r)),
            arcto(plus(x0, r), y0, k)]
    return sec(rows, nofill=not fill, noline=not line, noshow=noshow, comment=comment)


def tri(pts, fill=True, line=False, noshow=None, comment=None):
    """a closed polygon (formulas) -> a section"""
    return sec(poly(pts), nofill=not fill, noline=not line, noshow=noshow, comment=comment)


def chevron(cx, cy, s, direction="down", noshow=None, comment=None):
    """an open chevron of half size s around (cx, cy) -> a section (no fill)"""
    h = f"({s})*0.5"
    if direction == "down":
        pts = [(minus(cx, s), plus(cy, h)), (cx, minus(cy, h)), (plus(cx, s), plus(cy, h))]
    elif direction == "up":
        pts = [(minus(cx, s), minus(cy, h)), (cx, plus(cy, h)), (plus(cx, s), minus(cy, h))]
    elif direction == "right":
        pts = [(minus(cx, h), plus(cy, s)), (plus(cx, h), cy), (minus(cx, h), minus(cy, s))]
    else:
        pts = [(plus(cx, h), plus(cy, s)), (minus(cx, h), cy), (plus(cx, h), minus(cy, s))]
    return sec(poly(pts, close=False), nofill=True, noshow=noshow, comment=comment)


def cross(x0, y0, x1, y1, noshow=None, comment="das Kreuz des Platzhalters"):
    """the two diagonals of a box (an image placeholder) -> a section"""
    return strokes([(x0, y0, x1, y1), (x0, y1, x1, y0)], noshow=noshow, comment=comment)


# ------------------------------------------------------------------------------- sheets

class Sheet:
    """cells and sections of a master shape or a part, rendered once"""

    def __init__(self):
        self.shape = []          # (cell, value, us)
        self.users = []          # (name, value, us, comment)
        self.props = []          # rendered rows
        self.acts = []           # rendered rows
        self.ctls = []           # rendered rows
        self.conns = []          # rendered rows
        self.char_rows = []      # dicts
        self.para_rows = []      # dicts
        self.field_rows = []     # rendered rows
        self.geoms = []          # rendered sections

    # ---- cells of [Shape] (a cell set again replaces the earlier one)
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

    def has(self, name):
        return any(c[0] == name for c in self.shape)

    def user(self, name, value, us=None, comment=None):
        self.users = [u for u in self.users if u[0] != name]
        self.users.append((name, value, us, comment))
        return self

    def geom(self, *sections):
        for s in sections:
            if isinstance(s, list):
                self.geoms.extend(s)
            else:
                self.geoms.append(s)
        return self

    def char(self, **kw):
        self.char_rows.append(kw)
        return self

    def para(self, **kw):
        self.para_rows.append(kw)
        return self

    def conn(self, x, y, dx=0, dy=0):
        self.conns.append(f"Row  X = {x}; Y = {y}; DirX = {dx}; DirY = {dy}\n")
        return self

    def field(self, value, fmt='"@"', typ=0, unit=None):
        row = f"Row  Value = {value}"
        if unit:
            row += f"; Unit = {unit}"
        self.field_rows.append(row + f"; Format = {fmt}; Type = {typ}\n")
        return self

    # ---- look
    def look(self, fill=WHITE, line=LINE, weight=0.75, text=INK, size=8, bold=False, nofill=False, noline=False):
        """the fixed greys (locked against designs) and the lettering"""
        self.cell("LineColor", line)
        self.cell("LineWeight", f"{n(weight)} pt")
        self.cell("LinePattern", "0" if noline is True else (f"IF({noline},0,1)" if noline else "1"))
        self.cell("FillForegnd", fill)
        self.cell("FillBkgnd", fill)
        self.cell("FillPattern", "0" if nofill is True else (f"IF({nofill},0,1)" if nofill else "1"))
        self.cell("ShdwPattern", "0")
        self.cell("Rounding", "0")
        self.cell("LineCap", "0")
        self.cell("LockThemeColors", "1")
        self.cell("LockThemeEffects", "1")
        self.char_rows = [{"Color": text, "Size": f"{n(size)} pt", "Style": "1" if bold else "0"}]
        return self

    def text_box(self, x, y, w, h, locx=None, locy=None, valign=1, halign=1, margin=0):
        """the text block: pin (x, y), size w x h (formulas); halign 0 left, 1 centre, 2 right"""
        self.cell("TxtPinX", x)
        self.cell("TxtPinY", y)
        self.cell("TxtWidth", w)
        self.cell("TxtHeight", h)
        self.cell("TxtLocPinX", locx or "TxtWidth*0.5")
        self.cell("TxtLocPinY", locy or "TxtHeight*0.5")
        self.cell("TxtAngle", "0 deg")
        self.cell("VerticalAlign", str(valign))
        m = P(margin)
        for c in ("LeftMargin", "RightMargin", "TopMargin", "BottomMargin"):
            self.cell(c, m)
        self.para_rows = [{"HorzAlign": str(halign), "SpBefore": "0 pt", "SpAfter": "0 pt"}]
        return self

    # ---- output
    def _sections(self):
        s = "\n[Shape]\n"
        for name, value, us in self.shape:
            s += f"{name} = {value}\n"
            if us is not None:
                s += f"{name}.us = {us}\n"
        if self.users:
            s += "\n[User]\n"
            w = max(len(u[0]) for u in self.users) + 1
            for name, value, us, com in self.users:
                if com:
                    s += f"# {com}\n"
                s += f"{(name + ':').ljust(w)} Value = {value}\n"
                if us is not None:
                    s += f"{' ' * w} Value.us = {us}\n"
        if self.props:
            s += "\n[Property]\n" + "".join(self.props)
        if self.acts:
            s += "\n[Actions]\n" + "".join(self.acts)
        if self.ctls:
            s += "\n[Controls]\n" + "".join(self.ctls)
        if self.conns:
            s += "\n[Connection]\n" + "".join(self.conns)
        if self.char_rows:
            s += "\n[Character]\n" + "".join("Row  " + "; ".join(f"{k} = {v}" for k, v in r.items()) + "\n" for r in self.char_rows)
        if self.para_rows:
            s += "\n[Paragraph]\n" + "".join("Row  " + "; ".join(f"{k} = {v}" for k, v in r.items()) + "\n" for r in self.para_rows)
        if self.field_rows:
            s += "\n[Field]\n" + "".join(self.field_rows)
        for g in self.geoms:
            s += "\n" + g.rstrip("\n") + "\n"
        return s


class WPart(Sheet):
    """a part of a master (a subshape): its own box, look, text and geometry"""

    def __init__(self, name, text=None, comment=None):
        super().__init__()
        self.name = name
        self.text = five(text) if text else None
        self.comment = comment
        self.user("P", "Sheet.1!User.P", comment="ein Pixel (vom Master)")

    def place(self, x, y, w, h, locx=None, locy=None):
        """the part's box in the group: pin (x, y) and size (formulas of the group, Sheet.1!)"""
        self.cell("PinX", f"GUARD({x})")
        self.cell("PinY", f"GUARD({y})")
        self.cell("Width", f"GUARD({w})")
        self.cell("Height", f"GUARD({h})")
        self.cell("LocPinX", f"GUARD({locx or 'Width*0.5'})")
        self.cell("LocPinY", f"GUARD({locy or 'Height*0.5'})")
        return self

    def render(self):
        s = ""
        if self.comment:
            for line in self.comment.strip("\n").splitlines():
                s += f"# {line}".rstrip() + "\n"
        s += f"[Part {self.name}]\n"
        if self.text:
            for l in LANGS:
                s += f"text.{l}: {esc(self.text[l])}\n"
        s += self._sections()
        return s


class WM(Sheet):
    """a wireframe master: w x h pixels"""

    def __init__(self, file, name_u, names, prompts, keywords, comment, w, h, text=None, include=None, svg=None,
                 style=None, line_style=None, fill_style=None, text_style=None, size=None, hidden=False):
        super().__init__()
        self.file = file
        self.name_u = name_u
        self.names = five(names)
        self.prompts = five(prompts)
        self.keywords = five(keywords) if keywords else None
        self.comment = comment
        self.text = five(text) if text else None
        self.include = include
        self.svg = svg
        self.style = style
        self.line_style = line_style
        self.fill_style = fill_style
        self.text_style = text_style
        self.size = size
        self.hidden = hidden
        self.parts = []
        if w is not None:
            self.cell("Width", *px(w))
        if h is not None:
            self.cell("Height", *px(h))
        self.user("P", px(1)[0], px(1)[1], "ein Pixel: alle Maße der Geometrie in Pixeln (1 px = 0,2 mm, US 0,008 in)")

    def part(self, p):
        self.parts.append(p)
        return p

    def prop(self, text):
        self.props.append(text)
        return self

    def action(self, text):
        self.acts.append(text)
        return self

    def control(self, text):
        self.ctls.append(text)
        return self

    def render(self):
        s = f"# Erzeugt von stencils/{GEN} ({pc.TAG}) -- nicht von Hand ändern.\n"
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
                s += f"text.{l}: {esc(self.text[l])}\n"
        for key in ("style", "line_style", "fill_style", "text_style", "size", "include", "svg"):
            v = getattr(self, key)
            if isinstance(v, tuple):
                s += f"{key}: {v[0]}\n{key}.us: {v[1]}\n"
            elif v:
                s += f"{key}: {v}\n"
        if self.hidden:
            s += "hidden: true\n"
        s += self._sections()
        for p in self.parts:
            s += "\n" + p.render()
        return s


# ------------------------------------------------------------------------------- shape data and menus

def cells5(name, table, indent):
    return "".join(f"{indent}{name}.{l} = {q(table[l])}\n" for l in LANGS)


def joinl(items, l):
    return ";".join(it[l] for it in items)


def prop_list(m, row, label, prompt, items, default, invisible=None):
    """a shape data row with a fixed list (Prop.<row>); the value is INDEX(default, Format), so it
    survives a change of language (JD27)"""
    pad = " " * (len(row) + 2)
    s = f"{row}:  Type = 1\n"
    s += cells5("Label", label, pad)
    s += cells5("Prompt", prompt, pad)
    s += cells5("Format", {l: joinl(items, l) for l in LANGS}, pad)
    s += f"{pad}Value = INDEX({default},Prop.{row}.Format)\n"
    if invisible:
        s += f"{pad}Invisible = {invisible}\n"
    m.prop(s)


def prop_bool(m, row, label, prompt, value="FALSE", invisible=None):
    pad = " " * (len(row) + 2)
    s = f"{row}:  Type = 3; Value = {value}\n"
    s += cells5("Label", label, pad)
    s += cells5("Prompt", prompt, pad)
    if invisible:
        s += f"{pad}Invisible = {invisible}\n"
    m.prop(s)


def prop_num(m, row, label, prompt, value, fmt='"0"', invisible=None):
    pad = " " * (len(row) + 2)
    s = f"{row}:  Type = 2; Format = {fmt}; Value = {value}\n"
    s += cells5("Label", label, pad)
    s += cells5("Prompt", prompt, pad)
    if invisible:
        s += f"{pad}Invisible = {invisible}\n"
    m.prop(s)


def prop_text(m, row, label, prompt, value):
    """value: a constant (str) or five texts (dict)"""
    pad = " " * (len(row) + 2)
    s = f"{row}:  Type = 0\n"
    s += cells5("Label", label, pad)
    s += cells5("Prompt", prompt, pad)
    if isinstance(value, dict):
        s += cells5("Value", value, pad)
    else:
        s += f"{pad}Value = {q(value)}\n"
    m.prop(s)


def act_list(m, prefix, prop, menu, items, user, disabled=None, begin_group=False):
    """a parent row named after the list and one FlyoutChild row per item (JD27): the context menu
    sets Prop.<prop> to item k (INDEX(k, Format), language-proof); Checked where user = k"""
    pad = " " * (len(prefix) + 3)
    s = f"{prefix}:  Action = 0\n"
    if begin_group:
        s += f"{pad}BeginGroup = TRUE\n"
    s += cells5("Menu", menu, pad)
    for k, it in enumerate(items):
        r = f"{prefix}{k}"
        p = " " * (len(r) + 3)
        s += f"{r}:  Action = SETF(GETREF(Prop.{prop}),\"INDEX({k},Prop.{prop}.Format)\")\n"
        s += f"{p}Checked = {user}={k}; FlyoutChild = TRUE\n"
        if disabled and disabled[k]:
            s += f"{p}Disabled = {disabled[k]}\n"
        s += cells5("Menu", it, p)
    m.action(s)


def act_numbers(m, prefix, prop, menu, count, user, limit=None, labels=None, begin_group=False, start=1):
    """a parent row and rows start .. count that set the number Prop.<prop> (Checked where user = k,
    Disabled over the limit, a formula)"""
    pad = " " * (len(prefix) + 3)
    s = f"{prefix}:  Action = 0\n"
    if begin_group:
        s += f"{pad}BeginGroup = TRUE\n"
    s += cells5("Menu", menu, pad)
    for k in range(start, count + 1):
        r = f"{prefix}{k}"
        p = " " * (len(r) + 3)
        s += f"{r}:  Action = SETF(GETREF(Prop.{prop}),{k})\n"
        s += f"{p}Checked = {user}={k}; FlyoutChild = TRUE\n"
        if limit:
            s += f"{p}Disabled = {limit}<{k}\n"
        lab = labels[k - start] if labels else {l: str(k) for l in LANGS}
        s += cells5("Menu", lab, p)
    m.action(s)


def act_toggle(m, row, prop, menu, begin_group=False, disabled=None):
    """a row that switches the boolean Prop.<prop> (Checked while it is on)"""
    pad = " " * (len(row) + 3)
    s = f"{row}:  Action = SETF(GETREF(Prop.{prop}),NOT(Prop.{prop}))\n"
    s += f"{pad}Checked = Prop.{prop}\n"
    if begin_group:
        s += f"{pad}BeginGroup = TRUE\n"
    if disabled:
        s += f"{pad}Disabled = {disabled}\n"
    s += cells5("Menu", menu, pad)
    m.action(s)


def control(m, name, x, y, tip, xdyn=None, ydyn=None, xcon=0, ycon=0):
    pad = " " * (len(name) + 3)
    s = f"{name}:  X = {x}; Y = {y}\n"
    s += f"{pad}XDyn = {xdyn or 'Controls.' + name}; YDyn = {ydyn or 'Controls.' + name + '.Y'}\n"
    s += f"{pad}XCon = {xcon}; YCon = {ycon}; CanGlue = FALSE\n"
    s += cells5("Tip", tip, pad)
    m.control(s)


# ------------------------------------------------------------------------------- common pieces

def four_points(m):
    """connection points in the middle of each side (bottom, right, top, left), pointing in"""
    m.conn("Width*0.5", "0", 0, 1).conn("Width", "Height*0.5", -1, 0).conn("Width*0.5", "Height", 0, -1).conn("0", "Height*0.5", 1, 0)


def container(m, heading_edge="Top", heading=None, margin=8, resize=1, categories="Wireframe;Container", required="",
              excluded="DoNotContain"):
    """the cells of a JD10 container: members dropped inside belong to it; heading: its depth (a
    formula) on heading_edge ("None": no heading); resize 0 keeps the size, 1 grows as needed"""
    m.user("msvStructureType", q("Container"))
    m.user("msvShapeCategories", q(categories))
    m.user("msvSDContainerMargin", P(margin))
    m.user("msvSDContainerResize", str(resize))
    for c in ("Locked", "NoHighlight", "NoRibbon"):
        m.user(f"msvSDContainer{c}", "FALSE")
    m.user("msvSDContainerStyle", "1")
    m.user("msvSDContainerStyleCount", "1")
    m.user("msvSDHeadingStyle", "1")
    m.user("msvSDHeadingStyleCount", "1")
    m.user("msvSDContainerRequiredCategories", q(required))
    m.user("msvSDContainerExcludedCategories", q(excluded))
    m.user("JFD_HeadingEdge", q(heading_edge))
    m.user("JFD_HeadingSize", heading or "0")
    m.cell("DisplayMode", "1")
    m.cell("ObjType", "4")


def category(m, cats):
    m.user("msvShapeCategories", q(cats))


# ------------------------------------------------------------------------------- writing

def write_stencil(folder, head, masters, svgs=None):
    """stencil.txt, one .master per master and the SVG files (name -> text) of the folder; removes
    .master and .svg files it did not write"""
    d = os.path.join(HERE, folder)
    os.makedirs(d, exist_ok=True)
    seen = set()
    for m in masters:
        if m.file in seen:
            raise ValueError(f"{folder}: two masters in {m.file}")
        seen.add(m.file)
    s = f"# Erzeugt von stencils/{GEN} ({pc.TAG}) -- nicht von Hand ändern.\n"
    for line in head.get("comment", "").strip("\n").splitlines():
        s += f"# {line}".rstrip() + "\n" if line else "#\n"
    s += f"stencil: {head['stencil']}\nfile: {head['file']}\n"
    for l in LANGS:
        s += f"name.{l}: {head['name'][l]}\n"
    s += f"category: {head['category']}\n"
    s += "masters: " + ", ".join(m.file for m in masters) + "\n"
    if head.get("quick"):
        s += f"quick: {head['quick']}\n"
    pc._write(os.path.join(d, "stencil.txt"), s)
    for m in masters:
        pc._write(os.path.join(d, m.file + ".master"), m.render())
    svgs = svgs or {}
    for name, text in svgs.items():
        pc._write(os.path.join(d, name), text)
    for f in os.listdir(d):
        if f.endswith(".master") and f[:-7] not in seen:
            os.remove(os.path.join(d, f))
        if f.endswith(".svg") and f not in svgs:
            os.remove(os.path.join(d, f))


def write_inc(folder, name, text):
    pc.write_inc(folder, name, GEN, text)


def esc(t):
    """a text as a head line writes it: a line break is a backslash and n"""
    return t.replace("\n", "\\n")

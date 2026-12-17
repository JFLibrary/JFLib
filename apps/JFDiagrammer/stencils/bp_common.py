#!/usr/bin/env python3
# bp_common.py -- (JD36) shared helpers of the generators of the business process stencils (P3):
# make_audit.py (SH-035), make_fault_tree.py (SH-037), make_six_sigma.py (SH-040), make_house_of_quality.py
# (SH-042), make_tqm.py (SH-043), make_value_stream.py (SH-044).  Not a generator itself.  Built on
# plans_common.py (Master, write_stencil, geometry rows); adds what these stencils share:
#
# - BM: a Master that gathers its User, Property and Actions rows and writes each section once (the
#   source format allows every section but [Geometry] only once), with type choices (a shape data list
#   that is also a context menu, as JD27 does for BPMN) and switches (a Yes/No row with a tick);
# - Part: a part of a group (stencils/README.md "Gruppen aus Teilen") with its own cells and sections;
# - the cells of the recipes of stencils/README.md: Ink (marks in the line colour of Body), text below a
#   symbol (connector list), pure lines that stay visible in designs without shape lines (Kontrast).

import math
import os

import plans_common as pc
from plans_common import (DARK, LIGHT, SLATE, H, W, arcto, circle, earcto, ellipse, lineto, moveto, n, poly, q,  # noqa: F401
                          rect, seg)

pc.TAG = "JD36"
LANGS = pc.LANGS
HERE = pc.HERE


def T(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


def same(s):
    """one text in all five languages"""
    return T(s, s, s, s, s)


# ------------------------------------------------------------------------------- recipes (cells)

# Ink: marks, thick bars and dots in the line colour and weight of Body (Sheet.2, the first part); in a
# design without shape lines (Kontrast) in the text colour of Body, the colour that stands out on its
# solid fill there (JD27, BPMN)
INK = [("LineColor", "IF(Sheet.2!LinePattern=0,Sheet.2!Char.Color,Sheet.2!LineColor)"),
       ("LineWeight", "IF(Sheet.2!LinePattern=0,1 pt,Sheet.2!LineWeight)"),
       ("LinePattern", "1"), ("FillForegnd", "LineColor"), ("FillBkgnd", "LineColor"), ("FillPattern", "1"),
       ("FillForegndTrans", "0%")]

# text outside the outline (below a small symbol): the font of the connector list, dark on the page in
# every design; with line style Connector (JFDiagrammer) and QuickStyleType 3 (Visio)
OUTSIDE = [("QuickStyleType", "3"), ("QuickStyleFontMatrix", "100"), ("QuickStyleFillMatrix", "100"),
           ("QuickStyleLineMatrix", "100")]

# pure lines (and their light bodies) from the connector list: 1 pt in variant colour 1, also where the
# design draws shapes without lines (JD30, electrical symbols); with line_style Connector
LINES = [("QuickStyleType", "3"), ("QuickStyleLineMatrix", "2"), ("QuickStyleLineColor", "100"),
         ("QuickStyleFontMatrix", "100"), ("QuickStyleFillMatrix", "100")]
# a light tint of the variant colour for bodies drawn with LINES
TINT = "THEMEGUARD(MSOTINT(THEMEVAL(QuickStyleFillColor),85))"


def tint(k):
    """a tint (k percent towards white) of the shape's variant colour"""
    return f"THEMEGUARD(MSOTINT(THEMEVAL(QuickStyleFillColor),{k}))"


def conn4(x0="0", y0="0", x1="Width", y1="Height"):
    """the four connection points in the middle of the sides of a box: bottom, right, top, left"""
    xm = f"({x0}+{x1})*0.5" if (x0, x1) != ("0", "Width") else "Width*0.5"
    ym = f"({y0}+{y1})*0.5" if (y0, y1) != ("0", "Height") else "Height*0.5"
    return [(xm, y0, 0, 1), (x1, ym, -1, 0), (xm, y1, 0, -1), (x0, ym, 1, 0)]


# ------------------------------------------------------------------------------- masters

class BM(pc.Master):
    """a master whose User, Property and Actions rows are gathered and written once each"""

    def __init__(self, *a, **kw):
        super().__init__(*a, **kw)
        self._user = []
        self._props = []
        self._acts = []
        self._conn = None

    def u(self, name, value, us=None, comment=None):
        self._user.append((name, value, us, comment))
        return self

    def prop(self, **row):
        self._props.append(row)
        return self

    def act(self, **row):
        self._acts.append(row)
        return self

    def conn(self, pts):
        self._conn = pts
        return self

    def choice(self, name, label, prompt, entries, default=0, disabled=None, menu=None, begin_group=False):
        """a type choice: shape data list Prop.<name> (Format in five languages, entries: list of T),
        User.<name> its index (0 ...), and Actions rows: one with the list's name and below it a row per
        entry (FlyoutChild, Checked on the current one; disabled: {index: formula}).  Each row writes
        INDEX(k,Prop.<name>.Format): the choice survives a change of language"""
        fmt = {l: ";".join(e[l] for e in entries) for l in LANGS}
        self.prop(name=name, label=label, prompt=prompt, type=1, format=fmt, value=f"INDEX({default},Prop.{name}.Format)")
        self.u(name, f"MAX(0,LOOKUP(Prop.{name},Prop.{name}.Format))")
        self.act(name=name, menu=menu or label, begin_group=begin_group)
        for k, e in enumerate(entries):
            row = dict(name=f"{name}{k}", menu=e, action=f'SETF(GETREF(Prop.{name}),"INDEX({k},Prop.{name}.Format)")',
                       checked=f"User.{name}={k}", flyout=True)
            if disabled and k in disabled:
                row["disabled"] = disabled[k]
            self.act(**row)
        return self

    def switch(self, name, label, prompt, default=False, menu=None, begin_group=False):
        """a Yes/No shape data row with a context menu row that toggles it (tick when on)"""
        self.prop(name=name, label=label, prompt=prompt, type=3, value="TRUE" if default else "FALSE")
        self.act(name=name, menu=menu or label, action=f"SETF(GETREF(Prop.{name}),NOT(Prop.{name}))",
                 checked=f"Prop.{name}", begin_group=begin_group)
        return self

    def render(self, gen):
        # a line break in a text is written as \n (stencils/README.md, text.<sprache>)
        if self.text:
            self.text = {l: t.replace("\n", "\\n") for l, t in self.text.items()}
        head = []
        if self._user:
            out = "[User]\n"
            for name, value, us, com in self._user:
                if com:
                    out += f"# {com}\n"
                out += f"{name}: Value = {value}\n"
                if us is not None:
                    out += f"{' ' * (len(name) + 2)}Value.us = {us}\n"
            head.append(out)
        saved = self.sections
        self.sections = []
        if self._props:
            self.props(self._props)
        if self._acts:
            self.actions(self._acts)
        if self._conn:
            self.connections(self._conn)
        self.sections = [h.rstrip("\n") + "\n" for h in head] + self.sections + saved
        out = super().render(gen)
        self.sections = saved
        return out

    def add(self, part):
        """a Part of this group"""
        self.part(part.name, part.render())
        return self


class Part:
    """a part of a group: its head lines (text, styles), [Shape] cells and sections"""

    def __init__(self, name, text=None, style=None, line_style=None, fill_style=None, text_style=None):
        self.name = name
        self.text = text
        self.styles = [(k, v) for k, v in (("style", style), ("line_style", line_style), ("fill_style", fill_style),
                                           ("text_style", text_style)) if v]
        self.shape = []
        self.user = []
        self.secs = []

    def cell(self, name, value, us=None):
        self.shape = [c for c in self.shape if c[0] != name]
        self.shape.append((name, value, us))
        return self

    def cells(self, pairs):
        for p in pairs:
            self.cell(*p)
        return self

    def u(self, name, value, us=None):
        self.user.append((name, value, us))
        return self

    def raw(self, text):
        self.secs.append(text.rstrip("\n") + "\n")
        return self

    def geom(self, rows, nofill=False, noline=False, noshow=None, comment=None):
        out = f"# {comment}\n" if comment else ""
        out += "[Geometry]\n"
        if nofill:
            out += f"NoFill = {'TRUE' if nofill is True else nofill}\n"
        if noline:
            out += f"NoLine = {'TRUE' if noline is True else noline}\n"
        if noshow is not None:
            out += f"NoShow = {'TRUE' if noshow is True else noshow}\n"
        return self.raw(out + "".join(rows))

    def fields(self, rows):
        out = "[Field]\n"
        for f in rows:
            out += f"Row  Value = {f['value']}; Format = {f.get('format', q('@'))}; Type = {f.get('type', 0)}"
            if "unit" in f:
                out += f"; Unit = {f['unit']}"
            out += "\n"
        return self.raw(out)

    def render(self):
        s = ""
        if self.text:
            for l in LANGS:
                t = self.text[l].replace("\n", "\\n")
                s += f"text.{l}: {t}\n"
        for k, v in self.styles:
            s += f"{k}: {v}\n"
        if self.shape:
            s += "\n[Shape]\n"
            for name, value, us in self.shape:
                s += f"{name} = {value}\n"
                if us is not None:
                    s += f"{name}.us = {us}\n"
        if self.user:
            s += "\n[User]\n"
            for name, value, us in self.user:
                s += f"{name}: Value = {value}\n"
                if us is not None:
                    s += f"{' ' * (len(name) + 2)}Value.us = {us}\n"
        for sec in self.secs:
            s += "\n" + sec
        return s


def box(m, w, h, wu, hu):
    """Width and Height of a master in mm, US in inches"""
    m.cell("Width", f"{n(w)} mm", f"{n(wu)} in")
    m.cell("Height", f"{n(h)} mm", f"{n(hu)} in")
    return m


def text_block(m, x0=0.0, y0=0.0, x1=1.0, y1=1.0):
    """the text block over the fractions x0..x1, y0..y1 of the shape"""
    m.cell("TxtWidth", W(x1 - x0) if (x0, x1) != (0, 1) else "Width")
    m.cell("TxtHeight", H(y1 - y0) if (y0, y1) != (0, 1) else "Height")
    m.cell("TxtPinX", W((x0 + x1) / 2))
    m.cell("TxtPinY", H((y0 + y1) / 2))
    m.cell("TxtLocPinX", "TxtWidth*0.5")
    m.cell("TxtLocPinY", "TxtHeight*0.5")
    return m


def text_below(m, width_mm=30, width_in=1.25, height_mm=8, height_in=0.32):
    """the text block under the shape (centred, top on the shape's bottom), in the connector list's font"""
    m.cell("TxtWidth", f"{n(width_mm)} mm", f"{n(width_in)} in")
    m.cell("TxtHeight", f"{n(height_mm)} mm", f"{n(height_in)} in")
    m.cell("TxtPinX", "Width*0.5")
    m.cell("TxtPinY", "0 mm", "0 in")
    m.cell("TxtLocPinX", "TxtWidth*0.5")
    m.cell("TxtLocPinY", "TxtHeight")
    m.cell("VerticalAlign", "0")
    for k, v in OUTSIDE:
        m.cell(k, v)
    return m


# ------------------------------------------------------------------------------- polygons (fractions)

def fpoly(pts, close=True):
    """a polygon of fractions of the box"""
    return poly([(W(x), H(y)) for x, y in pts], close)


def check_mark(x, y, s):
    """a tick (✓) as a filled polygon, its box s wide and high with the lower left corner at (x, y);
    formulas: x, y, s are strings of lengths"""
    pts = [(0.0, 0.52), (0.14, 0.66), (0.38, 0.42), (0.86, 0.9), (1.0, 0.76), (0.38, 0.14)]
    return poly([(f"{x}+{s}*{n(a)}", f"{y}+{s}*{n(b)}") for a, b in pts])


def cross_mark(x, y, s, w=0.11):
    """an × as a filled polygon in the box s x s at (x, y)"""
    pts = arms(4, w, 0.5, 45.0)
    return poly([(f"{x}+{s}*{n(a)}", f"{y}+{s}*{n(b)}") for a, b in pts])


def plus_mark(x, y, s, w=0.11):
    pts = arms(4, w, 0.5, 0.0)
    return poly([(f"{x}+{s}*{n(a)}", f"{y}+{s}*{n(b)}") for a, b in pts])


def arms(count, w, r, rot=0.0, cx=0.5, cy=0.5):
    """the outline of `count` bars of half width w from the centre to r (fractions), the first at angle
    rot (degrees): a plus (4, 0), an × (4, 45)"""
    pts = []
    half = math.pi / count
    inner = w / math.sin(half)
    for k in range(count):
        a = math.radians(rot) + 2 * math.pi * k / count
        c, s = math.cos(a), math.sin(a)
        pts.append((cx + r * c + w * s, cy + r * s - w * c))
        pts.append((cx + r * c - w * s, cy + r * s + w * c))
        b = a + half
        pts.append((cx + inner * math.cos(b), cy + inner * math.sin(b)))
    return pts


def link(file, nameu, names, prompts, keywords, comment, begin="0", end="0", pattern=None, weight=None,
         route=None, start=(0, 20, 0, 0.75), stop=(20, 0, 0.75, 0)):
    """a dynamic connector (ObjType 2, GlueType 2) like the reporting line of the org chart (JD28): style
    Connector, QuickStyleType 3 (the design's line list in Visio), ends `begin`/`end` (Visio's numbers or
    0), LinePattern `pattern`; route: ShapeRouteStyle (0: the page's)"""
    m = BM(file, nameu, names, prompts, keywords, comment=comment, style="Connector")
    m.cell("BeginX", f"{n(start[0])} mm", f"{n(start[2])} in")
    m.cell("BeginY", f"{n(start[1])} mm", f"{n(start[3])} in")
    m.cell("EndX", f"{n(stop[0])} mm", f"{n(stop[2])} in")
    m.cell("EndY", f"{n(stop[1])} mm", f"{n(stop[3])} in")
    for k, v in (("Width", "GUARD(EndX-BeginX)"), ("Height", "GUARD(EndY-BeginY)"), ("Angle", "GUARD(0DA)"), ("ObjType", "2"),
                 ("GlueType", "2"), ("ShapeRouteStyle", str(route or 0)), ("ConLineRouteExt", "0"), ("ConFixedCode", "0"),
                 ("NoAlignBox", "TRUE"), ("DynFeedback", "2"), ("QuickStyleType", "3"), ("BeginArrow", begin), ("EndArrow", end)):
        m.cell(k, v)
    if pattern is not None:
        m.cell("LinePattern", str(pattern))
    if weight is not None:
        m.cell("LineWeight", weight)
    m.cell("TxtWidth", "30 mm", "1.25 in").cell("TxtHeight", "8 mm", "0.3 in")
    m.cells(TxtPinX="Controls.TextPosition", TxtPinY="Controls.TextPosition.Y", TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5")
    m.geom(["RelMoveTo  X = 0; Y = 0\n", "RelLineTo  X = 0; Y = 0.5\n", "RelLineTo  X = 1; Y = 0.5\n", "RelLineTo  X = 1; Y = 1\n"],
           nofill=True)
    m.controls([dict(name="TextPosition", x="Width*0.5", y="Height*0.5",
                     xcon='IF(OR(STRSAME(SHAPETEXT(TheText),""),HideText),5,0)', ycon=0,
                     tip=T("Text verschieben", "Move the text", "Mover el texto", "Sposta il testo", "Déplacer le texte"))])
    return m


def write(folder, gen, head, masters):
    pc.write_stencil(folder, gen, head, masters)
    print(f"{folder}: {len(masters)}")


class Copy:
    """a master of another stencil copied with its NameU (a shared master, JD26): write_stencil writes
    it like a Master, with a head line that names the source"""

    def __init__(self, src_folder, file, note="", dest=None):
        self.src = src_folder
        self.src_file = file
        self.file = dest or file
        self.note = note

    def render(self, gen):
        with open(os.path.join(HERE, self.src, self.src_file + ".master"), encoding="utf-8") as f:
            text = f.read()
        lines = [l for l in text.splitlines(keepends=True) if not l.startswith("# Erzeugt von")]
        # a drawing next to the source master: named from here
        lines = [f"svg: ../{self.src}/{l[4:].strip()}\n" if l.startswith("svg: ") and "/" not in l else l for l in lines]
        head = f"# Erzeugt von stencils/{gen} ({pc.TAG}) -- nicht von Hand ändern.\n"
        head += f"# Kopie von stencils/{self.src}/{self.src_file}.master (gleicher NameU)"
        head += (": " + self.note if self.note else "") + ".\n"
        return head + "".join(lines)

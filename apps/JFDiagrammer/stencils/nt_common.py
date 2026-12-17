#!/usr/bin/env python3
# nt_common.py -- (JD43) shared helpers of the notation stencils of make_notations.py: the
# flowchart norms IDEF0 (SH-017), SDL (SH-020), miscellaneous flowchart shapes (SH-022) and the
# older software notations EXPRESS-G (SH-279), Jackson (SH-280), ORM (SH-281), ROOM (SH-282).
# Not a generator itself; built on bp_common.py (BM, Part, the recipes INK, OUTSIDE, LINES).
#
# Two kinds of norm symbols:
# - sym(): one shape, the outline in the design (style Normal) like the flowchart shapes;
# - inked(): a group (SelectMode 0) of Body (the outline in the design) and Ink (inner lines and
#   marks in Body's line colour and weight; in designs without shape lines in Body's text colour,
#   JD27).  Inner lines of a norm form are Ink lines, so the norm look stays in NetLab and the
#   lines stay visible in Kontrast.
# Line notations (EXPRESS-G, ORM) draw their boxes with the line of the connector list (recipe
# LINES): solid and dashed outlines must stay apart in every design.

import bp_common as bp
import plans_common as pc
from bp_common import BM, Part, T, q, n, W, H  # noqa: F401
from plans_common import arcto, earcto, ellipse, lineto, moveto, poly  # noqa: F401

pc.TAG = "JD43"
LANGS = pc.LANGS


def kw(de, en, es, it, fr):
    return T(de, en, es, it, fr)


def same(s):
    return T(s, s, s, s, s)


RECT = bp.rect("0", "0", "Width", "Height")
DIAMOND = bp.fpoly([(0.5, 0), (1, 0.5), (0.5, 1), (0, 0.5)])
DIAMOND_CONN = [("Width*0.5", "0", 0, 1), ("Width", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("0", "Height*0.5", 1, 0)]


# pure lines in the connectors' colour (the Connector style's variant colour 7, slate in NetLab): the
# recipe LINES without its variant colour 1, for line shapes that belong to the arrows (IDEF0 squiggle)
CONN_LINES = [(k, v) for k, v in bp.LINES if k != "QuickStyleLineColor"]


def sec(rows, nofill=False, noline=False, noshow=None, comment=None):
    """a geometry section with its flags (for sym, inked)"""
    return dict(rows=rows, nofill=nofill, noline=noline, noshow=noshow, comment=comment)


def _geom(target, s):
    if isinstance(s, dict):
        target.geom(s["rows"], nofill=s["nofill"], noline=s["noline"], noshow=s["noshow"], comment=s["comment"])
    else:
        target.geom(s)


def sym(file, nameu, names, prompts, keywords, comment, text, body, size=(36, 24, 1.5, 1.0), cats="Flowchart",
        txt=(0, 0, 1, 1), conn=None, user=(), cells=(), obj="1", split=True, style=None):
    """a norm symbol drawn on one shape: body is a list of geometry sections (row lists or sec())"""
    m = BM(file, nameu, names, prompts, keywords, comment=comment, text=text, style=style)
    bp.box(m, *size)
    bp.text_block(m, *txt)
    if split:
        m.cell("ShapeSplit", "1")
    if obj is not None:
        m.cell("ObjType", obj)
    for c in cells:
        m.cell(*c)
    if cats:
        m.u("msvShapeCategories", q(cats))
    for u in user:
        m.u(*u)
    for s in body:
        _geom(m, s)
    m.conn(conn if conn is not None else bp.conn4())
    return m


def inked(file, nameu, names, prompts, keywords, comment, text, body, ink, size=(36, 24, 1.5, 1.0), cats="Flowchart",
          txt=(0, 0, 1, 1), conn=None, user=(), cells=(), obj="1", split=True, body_cells=(), ink_cells=()):
    """a norm symbol as a group: Body draws `body` (sections) in the design, Ink draws `ink` (sections,
    usually NoFill lines; formulas of the part, which is as large as the group, Sheet.1! the group)"""
    m = BM(file, nameu, names, prompts, keywords, comment=comment, text=text)
    bp.box(m, *size)
    bp.text_block(m, *txt)
    m.cell("SelectMode", "0")
    if split:
        m.cell("ShapeSplit", "1")
    if obj is not None:
        m.cell("ObjType", obj)
    for c in cells:
        m.cell(*c)
    if cats:
        m.u("msvShapeCategories", q(cats))
    for u in user:
        m.u(*u)
    b = Part("Body").cells(body_cells)
    for s in body:
        _geom(b, s)
    m.add(b)
    k = Part("Ink").cells(bp.INK).cells(ink_cells)
    for s in ink:
        _geom(k, s)
    m.add(k)
    m.conn(conn if conn is not None else bp.conn4())
    return m


def lined(file, nameu, names, prompts, keywords, comment, text=None):
    """a master of a line notation (EXPRESS-G, ORM, ROOM): the line from the connector list (1 pt in
    variant colour 1, visible in every design, also dashed), the fill a light tint of the variant
    colour, dark text; as the electrical symbols (JD30)"""
    m = BM(file, nameu, names, prompts, keywords, comment=comment, text=text, line_style="Connector", fill_style="Normal",
           text_style="Normal")
    for k, v in (("QuickStyleType", "3"), ("QuickStyleLineMatrix", "2"), ("QuickStyleLineColor", "100"), ("QuickStyleFillMatrix", "1"),
                 ("QuickStyleFillColor", "100"), ("QuickStyleFontMatrix", "1"), ("FillForegnd", bp.TINT), ("FillBkgnd", "FillForegnd"),
                 ("FillPattern", "1")):
        m.cell(k, v)
    return m


def soft_rect(r="User.R"):
    """a rectangle with rounded corners of radius r (geometry, the norm form; ORM 2 object types)"""
    k = 0.2929  # the bow of a quarter circle: r * (1 - cos 45°)
    return [moveto(r, "0"), lineto(f"Width-{r}", "0"), arcto("Width", r, f"{r}*{k}"), lineto("Width", f"Height-{r}"),
            arcto(f"Width-{r}", "Height", f"{r}*{k}"), lineto(r, "Height"), arcto("0", f"Height-{r}", f"{r}*{k}"),
            lineto("0", r), arcto(r, "0", f"{r}*{k}")]


def text_part(name, text, x0, y0, x1, y1, size=None, bold=False, halign=None, valign=None, fields=None, outside=False):
    """a part that only shows a text (fields from the group) in the box x0..x1, y0..y1 (formulas of the
    part, which is as large as the group): an invisible rectangle under its text block (the renderer
    draws the text of a part with geometry)"""
    p = Part(name, text=text, line_style="Connector" if outside else None)
    p.cells([("TxtPinX", f"({x0}+{x1})*0.5"), ("TxtPinY", f"({y0}+{y1})*0.5"), ("TxtWidth", f"{x1}-({x0})"),
             ("TxtHeight", f"{y1}-({y0})"), ("TxtLocPinX", "TxtWidth*0.5"), ("TxtLocPinY", "TxtHeight*0.5"),
             ("LeftMargin", "0.5 mm"), ("RightMargin", "0.5 mm"), ("TopMargin", "0 mm"), ("BottomMargin", "0 mm")])
    if valign is not None:
        p.cell("VerticalAlign", str(valign))
    if outside:
        p.cells(bp.OUTSIDE)
    if size or bold:
        row = "Row  "
        parts = []
        if size:
            parts.append(f"Size = {size}")
        if bold:
            parts.append("Style = 1")
        p.raw("[Character]\n" + row + "; ".join(parts))
    if halign is not None:
        p.raw(f"[Paragraph]\nRow  HorzAlign = {halign}")
    if fields:
        p.fields(fields)
    p.geom(bp.poly([(x0, y0), (x1, y0), (x1, y1), (x0, y1)]), nofill=True, noline=True)
    return p


def write(folder, gen, head, masters, order):
    by = {m.file: m for m in masters}
    missing = [f for f in order if f not in by] + [f for f in by if f not in order]
    if missing:
        raise SystemExit(f"{gen}: ORDER und Master passen nicht in {folder}: {missing}")
    bp.write(folder, gen, head, [by[f] for f in order])

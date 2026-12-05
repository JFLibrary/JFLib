#!/usr/bin/env python3
# sw_parts.py -- (JD42) helpers shared by the diagram stencils of Software und Datenbank › Software
# (sw_struct.py SH-248, sw_com.py SH-242, sw_memory.py SH-247, sw_enterprise.py SH-259).  Not a
# generator itself.
#
# NetLab style: style Normal (fill, line and type from the design), lines on the page from the
# connector list; sizes on the 5 mm grid or, where cells repeat (arrays, stacks, v-tables), in
# JD39's pixels (1 px = 0.2 mm) with JD39's bars of parts (Prop.Count).  Calls, references and
# couples are flows or 1D lines (sw_common.flow, line ends by Visio's numbers: 13 filled arrow, 10
# dot, 20 hollow circle, 22 hollow diamond).  The computers of SH-259 are the shared network symbols
# (symbols/network, JD13): one machine as it is, several as three copies (composite()).

import os
import re

import wf_controls as wfc
from sw_common import (WM, WPart, SM, SPart, T, P, px, mm, q, n, LANGS, five, sec, poly, moveto, lineto, ellipse_row, plus, minus,
                       prop_text, prop_bool, prop_num, prop_list, act_toggle, act_list, control, four_points, category, text_block,
                       rect_rows, flow, line_part, HERE)
from sw_dfd import cloud_rows, cloud_points

SYMBOLS = os.path.join(HERE, "..", "symbols", "network")


def cat(m, kind):
    category(m, kind)


# ------------------------------------------------------------------------------- 1D lines (couples, pointers)

def line1d(file, nu, names, prompts, keywords, comment, length, begin, end, pattern=1, text=None, categories=None):
    """a straight 1D line of the connector list with fixed line ends (not routed, not glued)"""
    m = SM(file, nu, names, prompts, keywords, comment, None, None, style="Connector", text=text)
    m.cells(BeginX=("0 mm", "0 in"), BeginY=("2.5 mm", "0.1 in"), EndX=mm(length, length / 25), EndY=("2.5 mm", "0.1 in"))
    m.cell("Height", "0 mm", "0 in")
    m.cells(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", BeginArrow=str(begin), EndArrow=str(end),
            LinePattern=str(pattern))
    m.geom(sec([moveto("0", "Height*0.5"), lineto("Width", "Height*0.5")], nofill=True))
    m.cells(TxtWidth=("25 mm", "1 in"), TxtHeight=("5 mm", "0.2 in"), TxtPinX="Width*0.5", TxtPinY=("Height*0.5+3 mm", "Height*0.5+0.12 in"),
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", TxtAngle="IF(BITXOR(FlipX,FlipY),1,-1)*Angle")
    if categories:
        cat(m, categories)
    return m



def lollipop(file, nu, names, prompts, keywords, comment, categories):
    """an interface as a 1D lollipop: the stem from the begin, the circle at the end"""
    m = SM(file, nu, names, prompts, keywords, comment, None, None, style="Connector",
           text=T("Schnittstelle", "Interface", "Interfaz", "Interfaccia", "Interface"))
    m.cells(BeginX=("0 mm", "0 in"), BeginY=("2.5 mm", "0.1 in"), EndX=("12 mm", "0.5 in"), EndY=("2.5 mm", "0.1 in"))
    m.cell("Height", "5 mm", "0.2 in")
    m.cells(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", QuickStyleFillMatrix="100", BeginArrow="0", EndArrow="0")
    m.geom(sec([moveto("0", "Height*0.5"), lineto("Width-Height*0.5", "Height*0.5")], nofill=True, comment="der Stiel"))
    m.geom(sec([ellipse_row("Width-Height*0.5", "Height*0.5", "Height*0.5", "Height*0.5")], nofill=True, comment="der Kreis"))
    m.cells(TxtWidth=("25 mm", "1 in"), TxtHeight=("5 mm", "0.2 in"), TxtPinX="Width-Height*0.5", TxtPinY=("Height+2.5 mm", "Height+0.1 in"),
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", TxtAngle="IF(BITXOR(FlipX,FlipY),1,-1)*Angle")
    m.cell("GlueType", "2")
    cat(m, categories)
    return m


IFACE_PROMPT = T("Schnittstelle als Lollipop: kleben Sie den Anfang an ein Objekt; der Text ist ihr Name.",
                 "Interface as a lollipop: glue the begin to an object; the text is its name.",
                 "Interfaz como piruleta: pegue el inicio a un objeto; el texto es su nombre.",
                 "Interfaccia a lecca-lecca: incolla l'inizio a un oggetto; il testo è il suo nome.",
                 "Interface en sucette : collez le début à un objet ; le texte est son nom.")
IFACE_KW = T("Schnittstelle, Interface, Lollipop, COM, Komponente", "interface, lollipop, COM, component", "interfaz, piruleta, COM",
             "interfaccia, lecca-lecca, COM", "interface, sucette, COM")



def cells_bar(m, vertical, nmin, nmax, ndef, size, labels, halign=1):
    """JD39's bar of parts for cells in the design's style: each cell a box with a gap of 2 px (a
    seam that shows in Kontrast too), its own text"""

    def draw(p, k, act, hide):
        if vertical:
            p.geom(sec(rect_rows("0", "User.P", "Width", "Height-User.P"), noshow=hide))
            p.text_box(P(6) if halign == 0 else "Width*0.5", "Height*0.5", minus("Width", P(8)), "Height", locx="0" if halign == 0 else None,
                       halign=halign)
        else:
            p.geom(sec(rect_rows("User.P", "0", "Width-User.P", "Height"), noshow=hide))
            p.text_box("Width*0.5", "Height*0.5", "Width", "Height", halign=halign)
        p.char_rows = []

    wfc.bar(m, vertical=vertical, nmin=nmin, nmax=nmax, ndef=ndef, adef=1, size=size, labels=labels, draw=draw, active=False)
    m.cell("DisplayMode", "1")



def composite(src, copies=3):
    """an SVG with `copies` copies of the shared symbol src (symbols/network), back to front: several
    machines; returns the SVG text"""
    with open(os.path.join(SYMBOLS, src + ".svg"), encoding="utf-8") as fh:
        text = fh.read()
    head = re.search(r"<svg\b([^>]*)>", text)
    attrs = head.group(1)
    attrs = re.sub(r'\s(xmlns|viewBox|width|height)="[^"]*"', "", attrs).strip()
    body = text[head.end():text.rindex("</svg>")]
    s = 0.74
    out = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 48">\n'
    for k in range(copies - 1, -1, -1):
        dx, dy = 1 + 7.5 * k, 48 * (1 - s) - 6 * k
        out += f'<g transform="translate({dx:.2f} {dy:.2f}) scale({s})" {attrs}>{body}</g>\n'
    out += "</svg>\n"
    return out



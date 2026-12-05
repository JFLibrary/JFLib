#!/usr/bin/env python3
# sw_common.py -- (JD42) shared helpers of make_software.py: the stencils of Software und Datenbank ›
# Software (FEATURES 4.2: SH-241 to SH-250, SH-259, SH-260).  Not a generator itself.
#
# What comes from JD39 (wf_common.py, wf_icons*.py, wf_controls*.py): the classes WM/WPart, the shape
# data and context menu helpers, the pixel unit (User.P, 1 px = 0.2 mm) of the Windows-like controls,
# and the drawings of the icons and pointers whose motif is the same (the SVG text is shared, the
# names are our own: NameU and file differ from JD39's, the stencil is the context in search and tip).
#
# Two looks (stencils/README.md › "Software (JD42)"):
#
# - Notations (data flow after Yourdon/DeMarco and Gane-Sarson, structure chart after
#   Yourdon/Constantine) and the generic diagram shapes (COM and OLE, memory, enterprise
#   application) are drawn to the norm in the NetLab style: style Normal, colours, lines and type
#   from the design, sizes in mm on the 5 mm grid.  Process numbers and names are shape data the
#   text shows as fields (number_name()); the app writes typed lines back (User.JFD_TextProps).
# - The Windows-like screens (dialogs, controls, toolbars) take JD39's units and mechanics with
#   clean edges (wf_common.SKETCH False): fixed greys locked against designs like the wireframes,
#   and one accent (title bar, selection, default button, progress) in the design's variant colour.
#   Icons (SH-241, SH-260, the commands of SH-250) are JD39's drawings in the variant colour.

import wf_common as wc
import plans_common as pc
from wf_common import (WM, WPart, T, P, px, q, n, LANGS, five, plus, minus, sec, poly, moveto, lineto, arcto, ellipse_row,
                       prop_list, prop_bool, prop_num, prop_text, act_list, act_toggle, control, four_points, category,
                       write_stencil, write_inc, esc, rgb, INK, LINE, MID, SOFT, PALE, WHITE, DARK)

GEN = "make_software.py"
TAG = "JD42"
HERE = pc.HERE


def setup():
    """the head lines of every file name this generator; boxes with clean edges"""
    wc.GEN = GEN
    pc.TAG = TAG
    wc.SKETCH = False


# ------------------------------------------------------------------------------- units

def mm(v, us):
    """a length: v mm, US us in"""
    return (f"{n(v)} mm", f"{n(us)} in")


# ------------------------------------------------------------------------------- colours

# the variant colour of the shape's quick style (100: variant colour 1); without a design (the master
# page, the picture in the panel) NetLab's blue
ACCENT = "THEMEGUARD(THEMEVAL(QuickStyleFillColor,RGB(31,95,168)))"
# the accent of a part: the group's (Sheet.1), so a fill colour of the group colours the part too
ACCENT_OF_GROUP = "GUARD(Sheet.1!FillForegnd)"

# the greys of the Windows-like screens (fixed, locked like the wireframes)
FACE = "#F0F0F0"      # the face of dialogs, bars, buttons
BUTTON = "#E3E3E3"    # a button's face
EDGE = "#8C8C8C"      # outlines of fields and buttons


def accent_cells(sheet, qsc=100):
    """a sheet whose fill is the accent: the variant colour, the outline in the same colour, white
    text (the title bar, a selected row, the default button)"""
    sheet.cell("QuickStyleFillColor", str(qsc))
    sheet.cell("QuickStyleLineColor", str(qsc))
    sheet.cell("FillForegnd", ACCENT)
    sheet.cell("FillBkgnd", "FillForegnd")
    sheet.cell("FillPattern", "1")
    sheet.cell("LineColor", "FillForegnd")
    sheet.cell("LinePattern", "1")
    sheet.cell("LineWeight", "0.75 pt")
    sheet.cell("ShdwPattern", "0")
    sheet.cell("Rounding", "0")
    sheet.char_rows = [{"Color": WHITE, "Size": "8 pt", "Style": "1"}]
    return sheet


# ------------------------------------------------------------------------------- masters in mm

class SM(WM):
    """a master in mm (notations and diagram shapes): no User.P, the style of the design"""

    def __init__(self, file, name_u, names, prompts, keywords, comment, w, h, **kw):
        super().__init__(file, name_u, names, prompts, keywords, comment, None, None, **kw)
        self.users = []
        if w is not None:
            self.cell("Width", *w)
        if h is not None:
            self.cell("Height", *h)


class SPart(WPart):
    """a part of an SM master (no User.P); its own formatting styles (head lines of the part)"""

    def __init__(self, name, text=None, comment=None, style=None, line_style=None, fill_style=None, text_style=None):
        super().__init__(name, text=text, comment=comment)
        self.users = []
        self.styles = (("style", style), ("line_style", line_style), ("fill_style", fill_style), ("text_style", text_style))

    def render(self):
        s = ""
        if self.comment:
            for line in self.comment.strip("\n").splitlines():
                s += f"# {line}".rstrip() + "\n"
        s += f"[Part {self.name}]\n"
        if self.text:
            for l in LANGS:
                s += f"text.{l}: {esc(self.text[l])}\n"
        for k, v in self.styles:
            if v:
                s += f"{k}: {v}\n"
        s += self._sections()
        return s


def line_part(name, rows, comment=None, noshow=None):
    """a part that draws lines on the face of its group (dividers, bands): the line of the connector
    list (Linie 2, variant colour), white in designs without shape lines (Kontrast) like JD29's list
    headings; rows: the geometry rows in the part's box (the group's box unless placed)"""
    p = SPart(name, comment=comment, line_style="Connector", fill_style="Normal", text_style="Normal")
    p.cells(LockTextEdit="1", QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleFillMatrix="100", QuickStyleFontMatrix="100",
            QuickStyleLineColor='IF(THEMEPROP("Embellishment")=3,1,100)', BeginArrow="0", EndArrow="0")
    p.geom(sec(rows, nofill=True, noshow=noshow))
    return p


def text_block(m, x="Width*0.5", y="Height*0.5", w="Width", h="Height", margin="1 mm", valign=1, halign=1):
    """the text block of a design-styled shape (the text style keeps its lettering)"""
    m.cell("TxtPinX", x)
    m.cell("TxtPinY", y)
    m.cell("TxtWidth", w)
    m.cell("TxtHeight", h)
    m.cell("TxtLocPinX", "TxtWidth*0.5")
    m.cell("TxtLocPinY", "TxtHeight*0.5")
    for c in ("LeftMargin", "RightMargin", "TopMargin", "BottomMargin"):
        m.cell(c, margin)
    m.cell("VerticalAlign", str(valign))
    if halign != 1:
        m.para_rows = [{"HorzAlign": str(halign)}]
    return m


def rect_rows(x0, y0, x1, y1):
    return poly([(x0, y0), (x1, y0), (x1, y1), (x0, y1)])


def round_rect_rows(x0, y0, x1, y1, r):
    """a rectangle with circular corners of radius r (a formula): a norm shape (Gane-Sarson), not the
    design's Rounding"""
    k = f"({r})*0.29289"
    return [moveto(plus(x0, r), y0), lineto(minus(x1, r), y0), arcto(x1, plus(y0, r), k), lineto(x1, minus(y1, r)),
            arcto(minus(x1, r), y1, k), lineto(plus(x0, r), y1), arcto(x0, minus(y1, r), k), lineto(x0, plus(y0, r)),
            arcto(plus(x0, r), y0, k)]


def circle_points(m, eight=True):
    """connection points of a round shape: bottom, right, top, left, then the four diagonals"""
    four_points(m)
    if eight:
        for x, y, dx, dy in (("Width*0.8536", "Height*0.1464", -1, 1), ("Width*0.8536", "Height*0.8536", -1, -1),
                             ("Width*0.1464", "Height*0.8536", 1, -1), ("Width*0.1464", "Height*0.1464", 1, 1)):
            m.conn(x, y, dx, dy)


# ------------------------------------------------------------------------------- number and name

NUMBER_L = T("Nummer", "Number", "Número", "Numero", "Numéro")
NAME_L = T("Name", "Name", "Nombre", "Nome", "Nom")


def number_name(m, number, name, number_prompt, name_prompt, fields=True):
    """shape data Number and Name; the text shows them as fields ({fld 0} over {fld 1}); typed over,
    the app writes the first line into Number, the others into Name (one line: Name alone) and puts
    the fields back (User.JFD_TextProps; app software_ui.rs)"""
    prop_text(m, "Number", NUMBER_L, number_prompt, number)
    prop_text(m, "Name", NAME_L, name_prompt, name)
    if fields:
        m.field("Prop.Number")
        m.field("Prop.Name")
        m.text = five({l: "{fld 0}\n{fld 1}" for l in LANGS})
    m.user("JFD_TextProps", q("Number;Name"), comment="die Shape-Daten, die der Text als Felder zeigt (die App schreibt Getipptes zurück)")


# ------------------------------------------------------------------------------- flows

FLOW_INC = """# Flüsse und Aufrufe (JD42): dynamischer Verbinder (ObjType 2) wie connectors/dynamic_connector, die
# App verlegt ihn.  Die Art steht in den Linienenden, im Linienmuster und im Verlauf (ConLineRouteExt 2:
# gebogen wie Yourdons Datenflüsse); Linie, Farbe und Größe kommen aus "Connector".  Der Text ist der
# Name des Flusses, mitten auf dem Verlauf (gelber Punkt).

[Shape]
BeginX = 0 mm
BeginY = 0 mm
EndX = 40 mm
EndX.us = 1.5 in
EndY = 20 mm
EndY.us = 0.75 in
Width = GUARD(EndX-BeginX)
Height = GUARD(EndY-BeginY)
Angle = GUARD(0DA)
ObjType = 2
ShapeSplittable = 1
GlueType = 2
ShapeRouteStyle = 0
ConLineRouteExt = 0
ConFixedCode = 0
NoAlignBox = TRUE
DynFeedback = 2
TxtWidth = 30 mm
TxtWidth.us = 1.25 in
TxtHeight = 8 mm
TxtHeight.us = 0.3 in
TxtPinX = Controls.TextPosition
TxtPinY = Controls.TextPosition.Y
TxtLocPinX = TxtWidth*0.5
TxtLocPinY = TxtHeight*0.5

[Geometry]
NoFill = TRUE
RelMoveTo  X = 0; Y = 0
RelLineTo  X = 0.5; Y = 0
RelLineTo  X = 0.5; Y = 1
RelLineTo  X = 1; Y = 1

[Controls]
TextPosition:  X = Width*0.5; Y = Height*0.5
        XDyn = Controls.TextPosition; YDyn = Controls.TextPosition.Y
        XCon = IF(OR(STRSAME(SHAPETEXT(TheText),""),HideText),5,0); YCon = 0; CanGlue = FALSE
        Tip.de = "Text verschieben"
        Tip.en = "Move the text"
        Tip.es = "Mover el texto"
        Tip.it = "Sposta il testo"
        Tip.fr = "Déplacer le texte"
"""


def write_common():
    """the files of sw_common/ the masters include"""
    write_inc("sw_common", "flow.inc", FLOW_INC)


def flow(file, name_u, names, prompts, keywords, comment, begin=0, end=13, pattern=1, curved=False, straight=False,
         categories="DFD;Flow", text=None):
    """a flow (a dynamic connector): line ends (Visio's numbers), line pattern, curved or straight"""
    m = SM(file, name_u, names, prompts, keywords, comment, None, None, style="Connector", include="../sw_common/flow.inc",
           text=text)
    m.cell("BeginArrow", str(begin))
    m.cell("EndArrow", str(end))
    m.cell("LinePattern", str(pattern))
    if curved:
        m.cell("ConLineRouteExt", "2")
    if straight:
        m.cell("ShapeRouteStyle", "2")
    category(m, categories)
    return m


# ------------------------------------------------------------------------------- renaming JD39's masters

def retarget(m, file, name_u, names, prompts, keywords, comment):
    """a master of a JD39 table under our own file, NameU, names, prompts and keywords"""
    m.file = file
    m.name_u = name_u
    m.names = five(names)
    m.prompts = five(prompts)
    m.keywords = five(keywords) if keywords else None
    m.comment = comment
    return m

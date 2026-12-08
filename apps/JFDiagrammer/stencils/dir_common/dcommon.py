#!/usr/bin/env python3
# dir_common/dcommon.py -- (JD48) shared helpers of the map stencils (Weitere Shapes › Pläne und Grundrisse › Karte,
# category `directions`; FEATURES.md 4.2 and 4.8: SH-216 to SH-221).  Not a generator itself: make_directions.py
# writes the masters from the tables dir_common/sym_*.py, which use these helpers.  The rules are in
# stencils/README.md, "Karte und Wegbeschreibung (JD48)".
#
# What Visio does (measured on Visio 16, jd48_survey.vbs; only mechanics, nothing of its drawings): roads are bands
# of one colour without an outline, so where roads overlap they flow into each other; their width comes from shape
# data (Visio: the page's data) with narrow / normal / wide in the context menu; junctions, curves and interchanges
# are shapes of their own with connection points at the ends of their arms, where the roads' ends glue; the smart
# roads glue to the next piece of road by a handle.  The masters here do that with the mechanics JFDiagrammer has:
#
# - road(...), metro(...): a road or metro line is a wall of its own kind (JD31, JD44): a 1-D shape on its axis
#   (User.JFD_WallAxis, a Geometry section not shown), its width User.JFD_WallThickness = Prop.Width, User.JFD_DockKind
#   2 (roads) or 3 (metro); the band drawn half its width beyond both ends (corners close) or with round ends, filled
#   without an outline.  diagram_core::plan joins a free end to the end of another road or onto its axis (a junction),
#   in JFDiagrammer when it is dropped or moved, in Visio by the static glue it leaves (PAR(PNT(...))).  Junctions
#   and curves are 2-D shapes with an axis and a connection point at the end of each arm.  The centre line is a line
#   pattern of its own (JD38 `line_pattern: tile`): dashes of paper size along the line, ending half the width
#   before each end of the road (no marks in a junction).
# - opening(...): stations, road breaks and bridges dock into a line or road like a door into a wall (User.JFD_Opening
#   3, the same JFD_DockKind): both ends glued to points on its axis, Height = its width.
# - Widths are paper sizes times User.S (= ThePage!DrawingScale/ThePage!PageScale): a directions map is a sketch,
#   the masters' pages are 1:1; narrow, normal and wide in the context menu set them on any scale.
# - tile(...): the recreation pictograms (SH-216) as square tiles: the field in the design's variant colour, the
#   own pictogram in the light colour (as SH-274 and the pins of SH-189; the user's decision: own pictograms, no
#   tracing of ISO 7001/7010).
# - landmark(...): the landmarks (SH-217) as 3-D symbols in the oblique view of JD37 (symbols/draw3d.py), drawn in
#   the five tone colours; icon3d_common/tones.inc makes them tones of the shape's fill (the variant colour); the
#   name under the symbol, a yellow handle moves it (as Visio's).
# - sign(...): traffic signs after the Vienna Convention (StVO-like): their shapes and colours are their meaning and
#   fixed (a justified exception of the style rules, like the safety signs of ISO 3864-1); the pictograms are own.
# - iso3d(...): the directions map 3-D (SH-221) as isometric tiles from SVG (dir_common/iso.py), tones as above.

import math
import os
import sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
for p in (HERE, os.path.join(HERE, "bld_common"), os.path.join(os.path.dirname(HERE), "symbols")):
    if p not in sys.path:
        sys.path.insert(0, p)

import plans_common as PC  # noqa: E402
from plans_common import (Master, LANGS, q, n, moveto, lineto, arcto, earcto, ellipse, circle, rect, poly, seg, W, H,  # noqa: E402,F401
                          DARK, LIGHT, SLATE)

PC.TAG = "JD48"
GEN = "make_directions.py"

# fixed colours of the traffic signs (Vienna Convention, RAL 3020 / 5017 / 1023 / 6024 of the German signs)
SIGN_RED, SIGN_BLUE, SIGN_YELLOW, SIGN_GREEN = "#C1121C", "#005387", "#F6B600", "#00803D"
WHITE, BLACK = "#FFFFFF", "#1E1E1E"

# the design's colours of the map: roads in variant colour 7 (slate in NetLab), marks in the light colour, the rest
# in the variant colour of the shape's quick style
ROAD = SLATE
MARK = LIGHT
VARIANT = "THEMEGUARD(THEMEVAL(QuickStyleFillColor))"

S_CELL = ("S", "ThePage!DrawingScale/ThePage!PageScale", None, "Zeichnungseinheiten je Papiereinheit (Breiten in Papiergröße)")

DOCK_ROAD, DOCK_METRO = 2, 3


def kw(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


def more(a, b):
    """keywords a with the keywords b behind"""
    return {l: a[l] + ", " + b[l] for l in LANGS}


def PL(mm_, us=None):
    """a paper length: mm (US: us inches, else mm / 25)"""
    return (f"{n(mm_)} mm", f"{n(us if us is not None else mm_ / 25.0)} in")


def pS(mm_, us=None):
    """a paper length times User.S (it keeps its size on paper on every page scale)"""
    return (f"{n(mm_)} mm*User.S", f"{n(us if us is not None else mm_ / 25.0)} in*User.S")


class DMaster(Master):
    """a Master with head lines the plans' Master does not write (line_pattern)"""

    def __init__(self, *a, **k):
        self.extra_head = k.pop("extra_head", [])
        super().__init__(*a, **k)

    def render(self, gen):
        s = super().render(gen)
        if self.extra_head:
            i = s.index("\n[Shape]\n")
            s = s[:i] + "\n" + "\n".join(self.extra_head) + s[i:]
        return s


def master(file, name_u, names, prompts, keywords, comment, **k):
    return DMaster(file, name_u, names, prompts, keywords, comment=comment, **k)


# ------------------------------------------------------------------------------- shape data and the context menu

def prop_row(name, typ, label, prompt, value=None, value_us=None, fmt=None, fmt_us=None, invisible=False):
    """a [Property] row (label, prompt, a list format in five languages or one format)"""
    pad = " " * (len(name) + 2)
    s = f"{name}: Type = {typ}\n"
    for l in LANGS:
        s += f"{pad}Label.{l} = {q(label[l])}\n"
    for l in LANGS:
        s += f"{pad}Prompt.{l} = {q(prompt[l])}\n"
    if isinstance(fmt, dict):
        for l in LANGS:
            s += f"{pad}Format.{l} = {q(fmt[l])}\n"
    elif fmt is not None:
        s += f"{pad}Format = {fmt}\n"
    if fmt_us is not None:
        s += f"{pad}Format.us = {fmt_us}\n"
    if value is not None:
        s += f"{pad}Value = {value}\n"
    if value_us is not None:
        s += f"{pad}Value.us = {value_us}\n"
    if invisible:
        s += f"{pad}Invisible = TRUE\n"
    return s


WIDTH_LABEL = kw("Breite", "Width", "Anchura", "Larghezza", "Largeur")
WIDTH_MENU = kw("Breite", "Width", "Anchura", "Larghezza", "Largeur")
PRESETS = kw("Schmal;Normal;Breit", "Narrow;Normal;Wide", "Estrecha;Normal;Ancha", "Stretta;Normale;Larga", "Étroite;Normale;Large")
CENTRE = kw("Mittellinie", "Centre line", "Línea central", "Linea di mezzeria", "Ligne médiane")


def width_actions(presets, what="Prop.Width"):
    """narrow / normal / wide as a submenu: each sets the width to a paper size times User.S; the one that holds is
    checked (no state of its own)"""
    acts = [{"name": "Width", "menu": WIDTH_MENU}]
    for i, (mm_, us) in enumerate(presets):
        acts.append({"name": f"Width{i}", "flyout": True,
                     "action": f'SETF(GETREF({what}),"{n(mm_)} mm*User.S")',
                     "checked": f"ABS({what}-{n(mm_)} mm*User.S)<0.01 mm*User.S",
                     "menu": {l: PRESETS[l].split(";")[i] for l in LANGS}})
    return acts


# ------------------------------------------------------------------------------- line patterns (JD38)

def pattern_master(file, name_u, names, comment, w, h, rows, us_w=None, us_h=None):
    """a hidden line pattern master (`line_pattern: tile`, PatternFlags 81): a tile of w x h paper mm, x along the
    line, the line itself on half the height; black, Visio puts in the line's colour"""
    prompts = kw("Linienmuster", "Line pattern", "Patrón de línea", "Motivo di linea", "Motif de ligne")
    m = master(file, name_u, names, prompts, None, comment, hidden=True, extra_head=["line_pattern: tile"])
    m.cells(Width=PL(w, us_w), Height=PL(h, us_h), LineColor="RGB(0,0,0)", FillForegnd="RGB(0,0,0)", FillBkgnd="RGB(0,0,0)",
            FillPattern="1", LinePattern="1")
    for sec in rows:
        m.geom(sec[0], nofill=sec[1], noline=not sec[1])
    return m


def centre_line_pattern():
    """the dashes of a road's centre line: 3 mm dash, 2 mm gap on paper"""
    return pattern_master("pattern_centre_line", "Map centre line pattern",
                          kw("Muster Mittellinie", "Centre line pattern", "Patrón de línea central", "Motivo linea di mezzeria",
                             "Motif de ligne médiane"),
                          "Linienmuster der Mittellinie (JD48): je 5 mm ein Strich von 3 mm (Papiergröße).",
                          5, 1, [(seg("0", "Height*0.5", "Width*0.6", "Height*0.5"), True)], us_w=0.2, us_h=0.04)


def railway_pattern():
    """a railway track: the two rails along, a sleeper across every 2 mm (paper); the shape's line weight draws them"""
    return pattern_master("pattern_railway", "Map railway pattern",
                          kw("Muster Gleis", "Railway pattern", "Patrón de vía", "Motivo binario", "Motif de voie ferrée"),
                          "Linienmuster des Gleises (JD48): zwei Schienen im Abstand von 1,2 mm, je 2 mm eine Schwelle von 2 mm\n"
                          "(Papiergröße), alles in der Linienfarbe.",
                          2, 2, [(seg("0", "Height*0.2", "Width", "Height*0.2") + seg("0", "Height*0.8", "Width", "Height*0.8")
                                  + seg("Width*0.5", "0", "Width*0.5", "Height"), True)], us_w=0.08, us_h=0.08)


# ------------------------------------------------------------------------------- roads and metro lines (walls of a kind)

ROAD_KW = kw("Straße, Karte, Wegbeschreibung, Anfahrt", "road, street, map, directions", "carretera, calle, mapa, indicaciones",
             "strada, via, mappa, indicazioni", "route, rue, carte, itinéraire")
METRO_KW = kw("Stadtbahn, U-Bahn, Liniennetz, Linie", "metro, subway, network map, line", "metro, red, plano, línea",
              "metropolitana, rete, mappa, linea", "métro, réseau, plan, ligne")


def wall_cells(m, kind, width_cell="Prop.Width", axis=None):
    """the cells of a road or metro line as a wall of its own kind (diagram_core::plan); axis: the number of the axis
    section (set by the caller with the geometry)"""
    rows = [("JFD_WallThickness", width_cell, None, "die Breite (diagram_core::plan; Haltestellen, Brücken lesen sie)"),
            ("JFD_WallAxis", str(axis), None, f"Geometry{axis} ist die Achse"),
            ("JFD_DockKind", str(kind), None, "2 Straßen, 3 Stadtbahn: nur dieselbe Art klebt und dockt (JD48)"),
            S_CELL]
    return rows


def road_text(m, size="6 pt", above=False):
    """the name on the road: on the axis, upright when the road runs to the left, in the light colour; above=True:
    over the road in the text colour (narrow roads)"""
    if above:
        m.cells(TxtPinX="Width*0.5", TxtPinY="Height+0.5 mm*User.S", TxtWidth="MAX(Width,10 mm*User.S)", TxtHeight=pS(4),
                TxtLocPinX="TxtWidth*0.5", TxtLocPinY="0 mm", TxtAngle="IF(ABS(Angle)>90.5 deg,180 deg,0 deg)", VerticalAlign="2")
        m.chars([{"Size": size}])
        return
    # the text on a ground of the road colour: the centre line does not run through the name
    m.cells(TextBkgnd=ROAD, TextBkgndTrans="0%")
    m.cells(TxtPinX="Width*0.5", TxtPinY="Height*0.5", TxtWidth="MAX(Width-Height*2,Height*2)", TxtHeight="Height",
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", TxtAngle="IF(ABS(Angle)>90.5 deg,180 deg,0 deg)",
            VerticalAlign="1", LeftMargin="0 pt", RightMargin="0 pt", TopMargin="0 pt", BottomMargin="0 pt")
    m.chars([{"Size": size, "Color": MARK}])


def band_rows(ends):
    """the band of a straight 1-D road or line from Begin to End: `square` half the width beyond both ends, `round`
    with semicircles there"""
    if ends == "round":
        return [moveto("0", "0"), lineto("Width", "0"), arcto("Width", "Height", "Height*0.5"), lineto("0", "Height"),
                arcto("0", "0", "Height*0.5")]
    return rect("-Height*0.5", "0", "Width+Height*0.5", "Height")


BEND_USER = [
    ("Sg", "Controls.Bulge.Y-Height*0.5", None, "die Pfeilhöhe der Achse über der Sehne (vorzeichenbehaftet)"),
    ("Sa", "IF(ABS(User.Sg)<0.1 mm,IF(User.Sg<0,-0.1 mm,0.1 mm),User.Sg)", "IF(ABS(User.Sg)<0.004 in,IF(User.Sg<0,-0.004 in,0.004 in),User.Sg)",
     "nie null (Radius endlich)"),
    ("R", "(Width*Width*0.25+User.Sa*User.Sa)/(2*User.Sa)", None, "der Radius, mit dem Vorzeichen der Pfeilhöhe"),
    ("Ko", "(User.R+Height*0.5*SIGN(User.Sa))/User.R", None, "Faktor außen (Seite der Pfeilhöhe)"),
    ("Ki", "(User.R-Height*0.5*SIGN(User.Sa))/User.R", None, "Faktor innen"),
]

BEND_CONTROL = {"name": "Bulge", "x": "Width*0.5", "y": "Height*0.5+Width*0.25", "xcon": 1, "ycon": 0,
                "tip": kw("Biegung ändern", "Change the bend", "Cambiar la curvatura", "Modifica la curvatura", "Modifier la courbure")}


def bend_rows():
    """the band of a bent road or line: a circular arc through Begin, End and the yellow handle (its height over the
    chord), the faces concentric around it (as JD31's curved wall: radius R +- width/2)"""
    cyc = "(Height*0.5+User.Sa-User.R)"

    def at(k, end):
        x = f"Width*0.5+({'-' if end == 0 else ''}Width*0.5)*{k}"
        y = f"{cyc}+(Height*0.5-{cyc})*{k}"
        return x, y
    o0, o1, i0, i1 = at("User.Ko", 0), at("User.Ko", 1), at("User.Ki", 0), at("User.Ki", 1)
    return [moveto(*o0), arcto(*o1, "-User.Sa*User.Ko"), lineto(*i1), arcto(*i0, "User.Sa*User.Ki"), lineto(*o0)]


def axis_rows(shape):
    if shape == "bend":
        return [moveto("0", "Height*0.5"), arcto("Width", "Height*0.5", "-User.Sa")]
    return seg("0", "Height*0.5", "Width", "Height*0.5")


def width_prop(width, what):
    return prop_row("Width", 2, WIDTH_LABEL, what, value=f"{n(width)} mm*User.S", value_us=f"{n(width / 25)} in*User.S",
                    fmt=q("0.0 u"), fmt_us=q("0.00 u"))


def road(file, name_u, names, prompts, keywords, comment, shape="square", width=5.0, length=40.0, centre=True,
         presets=((3, 0.12), (5, 0.2), (8, 0.32)), label_above=False):
    """a road (1-D on its axis; shape square, round or bend): band in the road colour, the dashed centre line, the
    axis; joins other roads"""
    m = master(file, name_u, names, prompts, more(keywords, ROAD_KW), comment, text_style="Normal")
    m.cells(BeginX=PL(0), BeginY=PL(width), EndX=PL(length), EndY=PL(width))
    m.cell("Height", "User.JFD_WallThickness")
    m.cells(FillForegnd=ROAD, FillBkgnd=ROAD, FillPattern="1", ShdwPattern="0", LineColor=MARK, LineWeight="0.75 pt",
            LinePattern='USE("Map centre line pattern")' if centre else "1", BeginArrow="0", EndArrow="0")
    road_text(m, above=label_above)
    if shape == "bend":
        m.cells(TxtPinY="Height*0.5+User.Sa")          # the name on the middle of the arc
    m.user(wall_cells(m, DOCK_ROAD, axis=3) + (BEND_USER if shape == "bend" else []))
    props = width_prop(width, kw("Breite der Straße", "Width of the road", "Anchura de la carretera", "Larghezza della strada",
                                 "Largeur de la route"))
    if centre:
        props += prop_row("CentreLine", 3, CENTRE, kw("Gestrichelte Mittellinie zeigen", "Show the dashed centre line",
                                                       "Mostrar la línea central discontinua", "Mostra la linea di mezzeria tratteggiata",
                                                       "Afficher la ligne médiane pointillée"), value="TRUE")
    m.raw("[Property]\n" + props)
    acts = width_actions(presets)
    if centre:
        acts.append({"name": "Centre", "action": "SETF(GETREF(Prop.CentreLine),NOT(Prop.CentreLine))", "checked": "Prop.CentreLine",
                     "menu": CENTRE, "begin_group": True})
    m.actions(acts)
    if shape == "bend":
        m.controls([BEND_CONTROL])
    m.connections([("0", "Height*0.5"), ("Width", "Height*0.5")])
    m.geom(bend_rows() if shape == "bend" else band_rows(shape), noline=True, comment="das Band in der Straßenfarbe, ohne Umriss")
    if shape == "bend":
        mark = [moveto("0", "Height*0.5"), arcto("Width", "Height*0.5", "-User.Sa")]
    else:
        mark = seg("MIN(Height*0.5,Width*0.5)", "Height*0.5", "MAX(Width-Height*0.5,Width*0.5)", "Height*0.5")
    m.geom(mark, nofill=True, noshow="NOT(Prop.CentreLine)" if centre else True,
           comment="die Mittellinie (Linienmuster), gerade eine halbe Breite vor den Enden")
    m.geom(axis_rows(shape), nofill=True, noshow=True, comment="die Achse")
    return m


def metro(file, name_u, names, prompts, keywords, comment, shape="square", width=2.0, length=40.0,
          presets=((1.2, 0.05), (2, 0.08), (3, 0.12))):
    """a metro line (1-D on its axis; shape square, round or bend): a band in the variant colour (one colour per line:
    the fill), no outline; joins other lines, stations dock into it"""
    m = master(file, name_u, names, prompts, more(keywords, METRO_KW), comment, text_style="Normal")
    m.cells(BeginX=PL(0), BeginY=PL(5), EndX=PL(length), EndY=PL(5))
    m.cell("Height", "User.JFD_WallThickness")
    m.cells(QuickStyleFillColor="100", QuickStyleLineColor="100", FillForegnd=VARIANT, FillBkgnd="FillForegnd", FillPattern="1",
            ShdwPattern="0", LinePattern="0", BeginArrow="0", EndArrow="0")
    m.cells(TxtPinX="Width*0.5", TxtPinY="Height+1 mm*User.S", TxtWidth="MAX(Width,10 mm*User.S)", TxtHeight=pS(4),
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="0 mm", TxtAngle="IF(ABS(Angle)>90.5 deg,180 deg,0 deg)", VerticalAlign="2")
    m.chars([{"Size": "6 pt"}])
    m.user(wall_cells(m, DOCK_METRO, axis=2) + (BEND_USER if shape == "bend" else []))
    m.raw("[Property]\n" + width_prop(width, kw("Breite der Linie", "Width of the line", "Anchura de la línea", "Larghezza della linea",
                                                 "Largeur de la ligne")))
    m.actions(width_actions(presets))
    if shape == "bend":
        m.controls([BEND_CONTROL])
    m.connections([("0", "Height*0.5"), ("Width", "Height*0.5")])
    m.geom(bend_rows() if shape == "bend" else band_rows(shape), noline=True, comment="die Linie in der Variantenfarbe, ohne Umriss")
    m.geom(axis_rows(shape), nofill=True, noshow=True, comment="die Achse")
    return m


def opening(file, name_u, names, prompts, keywords, comment, kind, length, height):
    """a 1-D shape across a stretch of a road or line that docks into it like a door into a wall (User.JFD_Opening 3,
    JFD_DockKind kind): Height becomes the line's width"""
    m = master(file, name_u, names, prompts, keywords, comment)
    m.cells(BeginX=PL(0), BeginY=PL(height), EndX=PL(length), EndY=PL(height))
    m.cell("Height", PL(height)[0], PL(height)[1])
    m.cells(BeginArrow="0", EndArrow="0", ShdwPattern="0")
    m.user([("JFD_Opening", "3", None, "dockt in eine Straße bzw. Linie (diagram_core::plan)"),
            ("JFD_DockKind", str(kind), None, "2 Straßen, 3 Stadtbahn"), S_CELL])
    return m


# ------------------------------------------------------------------------------- 2-D junctions (an axis, points at the arms)

def junction(file, name_u, names, prompts, keywords, comment, w, h, kind=DOCK_ROAD, width=5.0, presets=((3, 0.12), (5, 0.2), (8, 0.32))):
    """a 2-D junction, curve or interchange: w x h paper mm, the road width in Prop.Width; the caller adds the band
    (filled, NoLine), the axis (the last section, not shown) and the points at the arms"""
    m = master(file, name_u, names, prompts, more(keywords, ROAD_KW if kind == DOCK_ROAD else METRO_KW), comment, text_style="Normal")
    m.cells(Width=PL(w), Height=PL(h))
    if kind == DOCK_ROAD:
        m.cells(FillForegnd=ROAD, FillBkgnd=ROAD)
    else:
        m.cells(QuickStyleFillColor="100", QuickStyleLineColor="100", FillForegnd=VARIANT, FillBkgnd="FillForegnd")
    m.cells(FillPattern="1", ShdwPattern="0", LinePattern="0")
    m.chars([{"Size": "6 pt"}])
    m.kind_ = kind
    m.raw("[Property]\n" + prop_row("Width", 2, WIDTH_LABEL, kw("Breite der Straßen", "Width of the roads", "Anchura de las carreteras",
                                                                 "Larghezza delle strade", "Largeur des routes"),
                                    value=f"{n(width)} mm*User.S", value_us=f"{n(width / 25)} in*User.S", fmt=q("0.0 u"),
                                    fmt_us=q("0.00 u")))
    m.actions(width_actions(presets))
    return m


def junction_user(m, axis):
    m.user(wall_cells(m, m.kind_, axis=axis))


# ------------------------------------------------------------------------------- pictogram tiles (SH-216)

TILE = 10.0      # mm on paper


def tile(file, name_u, names, what, keywords, comment, items):
    """a recreation pictogram: the square field in the variant colour, the pictogram (items of bld_common/sym_poi2:
    poly, disc ... in fractions of the field) in the light colour as the part Pictogram"""
    import sym_poi2 as P2
    from common import pieces_text  # bld_common/common.py
    prompts = {"de": f"{names['de']}: {what['de']}; Piktogramm auf quadratischem Feld, Farben aus dem Design.",
               "en": f"{names['en']}: {what['en']}; pictogram on a square field, colours from the design.",
               "es": f"{names['es']}: {what['es']}; pictograma sobre un campo cuadrado, colores del tema.",
               "it": f"{names['it']}: {what['it']}; pittogramma su un campo quadrato, colori del tema.",
               "fr": f"{names['fr']} : {what['fr']} ; pictogramme sur un champ carré, couleurs du thème."}
    tail = kw("Freizeit, Piktogramm, Karte", "recreation, pictogram, map", "ocio, pictograma, mapa", "tempo libero, pittogramma, mappa",
              "loisirs, pictogramme, carte")
    m = master(file, name_u, names, prompts, more(keywords, tail), comment)
    m.cells(Width=PL(TILE), Height=PL(TILE), QuickStyleFillColor="100", QuickStyleLineColor="100", FillForegnd=VARIANT,
            FillBkgnd="FillForegnd", FillPattern="1", LinePattern="0", ShdwPattern="0", SelectMode="0", DisplayMode="1",
            TxtPinX="Width*0.5", TxtPinY=("-0.5 mm", "-0.02 in"), TxtWidth=PL(24), TxtHeight=PL(4), TxtLocPinX="TxtWidth*0.5",
            TxtLocPinY="TxtHeight", VerticalAlign="0")
    m.chars([{"Size": "6 pt"}])
    m.connections([("Width*0.5", "0", "0", "1"), ("Width", "Height*0.5", "-1", "0"), ("Width*0.5", "Height", "0", "-1"),
                   ("0", "Height*0.5", "1", "0")])
    m.geom(rect("0", "0", "Width", "Height"), noline=True, comment="das Feld in der Variantenfarbe")
    m.part("Pictogram", "\n[Shape]\nFillForegnd = " + LIGHT + "\nFillBkgnd = " + LIGHT + "\nFillPattern = 1\nLinePattern = 0\n"
           + pieces_text(P2.pieces(items)))
    return m


# ------------------------------------------------------------------------------- 3-D symbols from SVG (SH-217, SH-221)

def svg_master(file, name_u, names, prompts, keywords, comment, svg_text, w, h, colour=100, inc=None, text=None):
    """a master drawn from an SVG (written beside it as <file>.svg) in the tone colours of symbols/draw3d.py:
    icon3d_common/tones.inc makes them tones of the fill (THEMEVAL(QuickStyleFillColor), variant colour `colour`)"""
    incs = ["../icon3d_common/tones.inc"] + ([inc] if inc else [])
    m = master(file, name_u, names, prompts, keywords, comment, svg=f"{file}.svg", include=", ".join(incs), text=text,
               line_style="Connector")
    m.svg_text = svg_text
    m.cells(Width=PL(w), Height=PL(h), QuickStyleFillColor=str(colour))
    return m


def text_handle(m):
    """the name under the symbol, moved by a yellow handle (Visio's landmarks have one)"""
    m.cells(TxtWidth="MAX(Width*1.6,20 mm)", TxtHeight=PL(4), TxtPinX="Controls.TextPos", TxtPinY="Controls.TextPos.Y",
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight", VerticalAlign="0")
    m.controls([{"name": "TextPos", "x": "Width*0.5", "y": "-0.5 mm", "xcon": 0, "ycon": 0,
                 "tip": kw("Text verschieben", "Move the text", "Mover el texto", "Sposta il testo", "Déplacer le texte")}])
    m.chars([{"Size": "6 pt"}])


# ------------------------------------------------------------------------------- traffic signs (SH-220)

SIGN_KW = kw("Verkehrszeichen, Schild, Straßenverkehr", "traffic sign, road sign, sign", "señal de tráfico, señal",
             "segnale stradale, cartello", "panneau de signalisation, panneau")


def sign(file, name_u, names, prompts, keywords, comment, w=8.0, h=8.0):
    """a traffic sign in paper size: groups of parts in fixed colours (SelectMode 0); the caller adds them"""
    m = master(file, name_u, names, prompts, more(keywords, SIGN_KW), comment)
    m.cells(Width=PL(w), Height=PL(h), LinePattern="0", FillPattern="0", ShdwPattern="0", SelectMode="0", LockAspect="1",
            TxtPinX="Width*0.5", TxtPinY=("-0.5 mm", "-0.02 in"), TxtWidth=PL(24), TxtHeight=PL(4), TxtLocPinX="TxtWidth*0.5",
            TxtLocPinY="TxtHeight", VerticalAlign="0")
    m.chars([{"Size": "6 pt"}])
    return m


def solid(color, rows_list, name="Face", transform=None):
    """a part of filled figures in one fixed colour, no line; rows_list: lists of geometry rows (one section each)"""
    s = "\n[Shape]\n"
    for k, v in (transform or {}).items():
        s += f"{k} = {v}\n"
    s += f"FillForegnd = {color}\nFillBkgnd = {color}\nFillPattern = 1\nLinePattern = 0\n"
    for rows in rows_list:
        s += "\n[Geometry]\nNoLine = TRUE\n" + "".join(rows)
    return (name, s)


def regular(cx, cy, r, k, rot=90.0):
    """the corners of a regular k-gon about (cx, cy) in fractions of the box, the first at angle rot"""
    return [(cx + r * math.cos(math.radians(rot + 360.0 * i / k)), cy + r * math.sin(math.radians(rot + 360.0 * i / k))) for i in range(k)]


def frac_poly(pts):
    return poly([(W(round(x, 5)), H(round(y, 5))) for x, y in pts])


def frac_disc(cx, cy, r):
    return [ellipse(W(cx), H(cy), W(r), H(r))]

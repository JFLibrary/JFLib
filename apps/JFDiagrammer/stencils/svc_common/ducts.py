# ducts.py -- (JD44) helpers of make_services.py for the air side of the building services stencils:
# ducts, duct fittings, what sits in a duct, and the air terminals.  Not a generator itself.
#
# Two kinds of duct (stencils/README.md, "Haustechnik (JD44)"):
#
# - In a plan (hvac_ducts, hvac_diffusers): real sizes on a master page of 1:50 (plans_common
#   Master with scale), as the walls of JD31.  A straight duct is a 1-D shape on its axis, Height =
#   the duct's width from the shape data (User.JFD_WallThickness), the axis a hidden Geometry
#   section (User.JFD_WallAxis), User.JFD_DockKind 1: a damper or volume flow controller dropped on it
#   docks into it as a door into a wall (diagram_core::plan), takes the duct's width and moves with
#   it.  Fittings (elbow, tee, transition ...) are 2-D shapes in real sizes from their shape data
#   whose connection points sit on the axis at their ends: a duct's end glues there.
# - In a control diagram (hvac_schematic): the same mechanism on paper, the duct 20 mm wide, the
#   components (filter, coils, fan, damper ...) 20 mm long and docking into it.
#
# The kind of air (outdoor, supply, extract, exhaust, recirculation air) is shape data and context
# menu of ducts and air terminals: it tints the shape in the colour that DIN EN 16798-3 gives it
# (outdoor green, supply blue, extract yellow, exhaust brown, recirculation orange; a fixed colour
# is the meaning here, as the safety colours of the escape plans) and puts its code before the
# size (AUL/ZUL/ABL/FOL/UML in German, ODA/SUP/ETA/EHA/RCA otherwise).  Without a kind the shape
# takes the light tint of the design's variant colour like every other symbol.

import os
import sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import plans_common as PC  # noqa: E402
from plans_common import Master, LANGS, q, n, moveto, lineto, earcto, poly, rect, seg  # noqa: E402,F401


def T(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


# ------------------------------------------------------------------------------- the look

LOOK = dict(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", QuickStyleFillMatrix="1",
            QuickStyleFillColor="100", QuickStyleFontMatrix="1", BeginArrow="0", EndArrow="0")
TINT = "MSOTINT(THEMEVAL(QuickStyleFillColor),85)"

# the kinds of air: list texts, codes, fill colour (light tint of the DIN EN 16798-3 colour)
AIR_NAMES = T("Keine;Außenluft;Zuluft;Abluft;Fortluft;Umluft",
              "None;Outdoor air;Supply air;Extract air;Exhaust air;Recirculation air",
              "Ninguno;Aire exterior;Aire de impulsión;Aire de extracción;Aire de expulsión;Aire recirculado",
              "Nessuno;Aria esterna;Aria di mandata;Aria di ripresa;Aria espulsa;Aria di ricircolo",
              "Aucun;Air neuf;Air soufflé;Air repris;Air rejeté;Air recyclé")
AIR_CODES = T(";AUL;ZUL;ABL;FOL;UML", ";ODA;SUP;ETA;EHA;RCA", ";ODA;SUP;ETA;EHA;RCA", ";ODA;SUP;ETA;EHA;RCA", ";ODA;SUP;ETA;EHA;RCA")
AIR_FILL = ["RGB(214,236,206)", "RGB(207,225,246)", "RGB(250,237,178)", "RGB(228,212,195)", "RGB(252,221,190)"]
AIR_LABEL = T("Luftart", "Kind of air", "Tipo de aire", "Tipo di aria", "Type d'air")
AIR_PROMPT = T("Luftart nach DIN EN 16798-3: färbt das Shape (Außenluft grün, Zuluft blau, Abluft gelb, Fortluft braun, Umluft orange) und stellt das Kürzel vor die Größe",
               "Kind of air to EN 16798-3: tints the shape (outdoor air green, supply blue, extract yellow, exhaust brown, recirculation orange) and puts its code before the size",
               "Tipo de aire según EN 16798-3: colorea la forma (exterior verde, impulsión azul, extracción amarillo, expulsión marrón, recirculado naranja) y antepone su código al tamaño",
               "Tipo di aria secondo EN 16798-3: colora la forma (esterna verde, mandata blu, ripresa giallo, espulsa marrone, ricircolo arancione) e premette il codice alla dimensione",
               "Type d'air selon l'EN 16798-3 : colore la forme (air neuf vert, soufflé bleu, repris jaune, rejeté brun, recyclé orange) et place son code devant la taille")


def air_fill(user="User.Air"):
    """FillForegnd: the colour of the kind of air, else the design's tint"""
    f = TINT
    for k in range(len(AIR_FILL), 0, -1):
        f = f"IF({user}={k},{AIR_FILL[k - 1]},{f})"
    return f"THEMEGUARD({f})"


def choice_rows(name, label, prompt, options, default):
    """a list in the shape data and its context menu (as make_pid's Choice): -> (user, prop, actions)"""
    user = f"{name}: Value = MAX(0,LOOKUP(Prop.{name},Prop.{name}.Format))\n"
    pad = " " * (len(name) + 2)
    prop = f"{name}: Type = 1\n"
    for l in LANGS:
        prop += f"{pad}Label.{l} = {q(label[l])}\n"
    for l in LANGS:
        prop += f"{pad}Prompt.{l} = {q(prompt[l])}\n"
    for l in LANGS:
        prop += f"{pad}Format.{l} = {q(options[l])}\n"
    prop += f"{pad}Value = INDEX({default},Prop.{name}.Format)\n"
    act = f"{name}: Action = 0\n"
    for l in LANGS:
        act += f"{pad}Menu.{l} = {q(label[l])}\n"
    count = len(options["de"].split(";"))
    for k in range(count):
        nm = f"{name}{k}"
        p2 = " " * (len(nm) + 2)
        act += f"{nm}: Action = SETF(GETREF(Prop.{name}),\"INDEX({k},Prop.{name}.Format)\")\n"
        act += f"{p2}Checked = User.{name}={k}; FlyoutChild = TRUE\n"
        for l in LANGS:
            act += f"{p2}Menu.{l} = {q(options[l].split(';')[k])}\n"
    return user, prop, act


def toggle_rows(name, label, prompt, default):
    """a yes/no in the shape data and its context menu row with a tick"""
    user = f"{name}: Value = IF(Prop.{name},1,0)\n"
    pad = " " * (len(name) + 2)
    prop = f"{name}: Type = 3\n"
    for l in LANGS:
        prop += f"{pad}Label.{l} = {q(label[l])}\n"
    for l in LANGS:
        prop += f"{pad}Prompt.{l} = {q(prompt[l])}\n"
    prop += f"{pad}Value = {'TRUE' if default else 'FALSE'}\n"
    act = f"{name}: Action = SETF(GETREF(Prop.{name}),NOT(Prop.{name}))\n{pad}Checked = User.{name}=1\n"
    for l in LANGS:
        act += f"{pad}Menu.{l} = {q(label[l])}\n"
    return user, prop, act


def length_prop(name, label, prompt, metric, us, invisible=False):
    pad = " " * (len(name) + 2)
    s = f"{name}: Type = 2\n"
    for l in LANGS:
        s += f"{pad}Label.{l} = {q(label[l])}\n"
    for l in LANGS:
        s += f"{pad}Prompt.{l} = {q(prompt[l])}\n"
    s += f'{pad}Format = "0 u"\n{pad}Format.us = "0.## u"\n{pad}Value = {metric}\n{pad}Value.us = {us}\n'
    if invisible:
        s += f"{pad}Invisible = TRUE\n"
    return s


def number_prop(name, label, prompt, value, fmt='"0"'):
    pad = " " * (len(name) + 2)
    s = f"{name}: Type = 2\n"
    for l in LANGS:
        s += f"{pad}Label.{l} = {q(label[l])}\n"
    for l in LANGS:
        s += f"{pad}Prompt.{l} = {q(prompt[l])}\n"
    s += f"{pad}Format = {fmt}\n{pad}Value = {value}\n"
    return s


def codes_row():
    """User.Codes: the codes of the kinds of air in the language of the drawing"""
    s = "Codes: "
    pad = " " * 8
    first = True
    for l in LANGS:
        s += ("" if first else pad) + f"Value.{l} = {q(AIR_CODES[l])}\n"
        first = False
    return s


WIDTH_L = T("Breite", "Width", "Ancho", "Larghezza", "Largeur")
WIDTH_P = T("Breite des Kanals (beim runden Kanal der Durchmesser)", "Width of the duct (the diameter of a round duct)",
            "Ancho del conducto (el diámetro de un conducto circular)", "Larghezza del canale (il diametro di un canale circolare)",
            "Largeur de la gaine (le diamètre d'une gaine circulaire)")
DEPTH_L = T("Höhe", "Height", "Alto", "Altezza", "Hauteur")
DEPTH_P = T("Höhe des rechteckigen Kanals (steht in der Beschriftung)", "Height of the rectangular duct (shown in the label)",
            "Alto del conducto rectangular (aparece en la etiqueta)", "Altezza del canale rettangolare (compare nell'etichetta)",
            "Hauteur de la gaine rectangulaire (figure dans l'étiquette)")
SECTION_L = T("Querschnitt", "Cross-section", "Sección", "Sezione", "Section")
SECTION_P = T("Rechteckiger oder runder Kanal", "Rectangular or round duct", "Conducto rectangular o circular", "Canale rettangolare o circolare",
              "Gaine rectangulaire ou circulaire")
SECTION_O = T("Rechteckig;Rund", "Rectangular;Round", "Rectangular;Circular", "Rettangolare;Circolare", "Rectangulaire;Circulaire")
SIZE_L = T("Größe anzeigen", "Show size", "Mostrar tamaño", "Mostra dimensione", "Afficher la taille")
SIZE_P = T("Luftart und Querschnitt als Text im Kanal", "Kind of air and cross-section as text in the duct",
           "Tipo de aire y sección como texto en el conducto", "Tipo di aria e sezione come testo nel canale",
           "Type d'air et section en texte dans la gaine")


# a duct's label: the code of its air, then 400×200 (or Ø250 for a round duct), as four fields: the
# code (and Ø), the width and the depth as lengths in the measure's unit (as the dimensions of JD31,
# FORMAT of a length is not computed when building), the × only for a rectangular duct, the depth
# shown as 0 by "#" (nothing) for a round one
SIZE_TEXT = "{fld 0}{fld 1}{fld 2}{fld 3}"
SIZE_FIELDS = ("[Field]\n"
               'Row  Value = IF(User.Air=0,"",INDEX(User.Air,User.Codes)&" ")&IF(User.Section=1,"Ø",""); Type = 0; Format = "@"\n'
               'Row  Value = Prop.Width; Unit = mm; Format = "0"; Type = 2\n     Unit.us = in\n     Format.us = "0.#"\n'
               'Row  Value = IF(User.Section=1,"","×"); Type = 0; Format = "@"\n'
               'Row  Value = IF(User.Section=1,0 mm,Prop.Depth); Unit = mm; Format = "#"; Type = 2\n     Unit.us = in\n     Format.us = "#.#"\n')


# ------------------------------------------------------------------------------- straight duct

FLEX_WAVES = 160  # half waves of a flexible duct's sides (at 1.5 mm on paper: 240 mm, 12 m at 1:50)


def duct(file, name_u, names, prompts, keywords, comment, plan=True, air=0, width=(400, 16), depth=(200, 8), length=(2000, 80),
         show_size=True, extra_draw=None, extra_user="", flexible=False, section=0, extra_props="", extra_actions=""):
    """a straight duct: a 1-D shape on its axis, its width the shape data (in a plan real sizes on a
    page of 1:50, in a control diagram paper sizes).  flexible: the sides as a zigzag at a fixed pitch
    on paper (1.5 mm per half wave, User.S), however long the duct is; section: 1 = round by default;
    extra_props / extra_actions: rows of a variant of its own (the damper of a duct with damper)"""
    m = Master(file, name_u, names, prompts, keywords, comment=comment, text={l: SIZE_TEXT for l in LANGS},
               line_style="Connector", fill_style="Normal", text_style="Normal", scale="1:50" if plan else None)
    lm, lu = length
    y0m, y0u = (width[0] * 0.75, width[1] * 0.75)
    m.cells(BeginX=("0 mm", "0 in"), BeginY=(f"{n(y0m)} mm", f"{n(y0u)} in"), EndX=(f"{n(lm)} mm", f"{n(lu)} in"),
            EndY=(f"{n(y0m)} mm", f"{n(y0u)} in"))
    m.cells(Height="User.JFD_WallThickness", **LOOK)
    m.cells(FillForegnd=air_fill(), FillBkgnd="FillForegnd")
    m.cells(TxtWidth="Width", TxtHeight="Height", TxtPinX="Width*0.5", TxtPinY="Height*0.5", TxtLocPinX="TxtWidth*0.5",
            TxtLocPinY="TxtHeight*0.5", TxtAngle="IF(ABS(Angle)>90.5 deg,180 deg,0 deg)", LeftMargin="0 pt", RightMargin="0 pt",
            TopMargin="0 pt", BottomMargin="0 pt", VerticalAlign="1", HideText="User.ShowSize=0")
    au, ap, aa = choice_rows("Air", AIR_LABEL, AIR_PROMPT, AIR_NAMES, air)
    su, sp, sa = choice_rows("Section", SECTION_L, SECTION_P, SECTION_O, section)
    if not plan:
        # a control diagram has no cross-sections: the duct is always drawn the same
        su, sp, sa = "Section: Value = 0\n", "", ""
    tu, tp, ta = toggle_rows("ShowSize", SIZE_L, SIZE_P, show_size)
    if flexible:
        # the zigzag of the sides: half a wave 1.5 mm on paper, its depth at most 0.6 mm on paper
        extra_user += ("# Papiermaß je Zeichnungseinheit der Seite; Welle der Seiten (Papiermaß)\n"
                       "S: Value = ThePage!DrawingScale/ThePage!PageScale\n"
                       "P: Value = 1.5 mm*User.S\n   Value.us = 0.06 in*User.S\n"
                       "A: Value = MIN(Height*0.12,0.6 mm*User.S)\n   Value.us = MIN(Height*0.12,0.024 in*User.S)\n")
    m.raw("[User]\n# die Breite (diagram_core::plan: was andockt, nimmt sie an)\nJFD_WallThickness: Value = Prop.Width\n"
          "# Geometry2 ist die Achse; Art 1 = Luftkanal (Klappen docken hier an, keine Türen)\nJFD_WallAxis: Value = 2\n"
          "JFD_DockKind: Value = 1\n" + au + su + tu + codes_row() + extra_user)
    m.raw("[Property]\n" + length_prop("Width", WIDTH_L, WIDTH_P, f"{width[0]} mm", f"{width[1]} in")
          + length_prop("Depth", DEPTH_L, DEPTH_P, f"{depth[0]} mm", f"{depth[1]} in") + sp + ap + tp + extra_props)
    m.raw("[Actions]\n" + aa + sa + ta + extra_actions)
    m.raw(SIZE_FIELDS)
    m.chars([{"Size": "7 pt"}])
    m.connections([("0", "Height*0.5"), ("Width", "Height*0.5")])
    if flexible:
        # one area whose long sides are a zigzag at a fixed pitch: the points past the end fall onto
        # the end line (MIN), so the duct may be as long as it likes
        k = FLEX_WAVES
        low = [(f"MIN(Width,User.P*{i})" if i else "0", "User.A" if i % 2 else "0") for i in range(k + 1)]
        high = [(f"MIN(Width,User.P*{i})" if i else "0", "Height-User.A" if i % 2 else "Height") for i in range(k, -1, -1)]
        pts = low + [("Width", "0"), ("Width", "Height")] + high
        m.geom([moveto(*pts[0])] + [lineto(x, y) for x, y in pts[1:]] + [lineto(*pts[0])], comment="der Schlauch: Seiten als Zickzack")
    else:
        m.geom(rect("0", "0", "Width", "Height"), comment="der Kanal")
    m.geom([moveto("0", "Height*0.5"), lineto("Width", "Height*0.5")], nofill=True, noshow=True, comment="die Achse")
    if extra_draw:
        for rows, kw in extra_draw:
            m.geom(rows, **kw)
    return m


# ------------------------------------------------------------------------------- in a duct

def in_duct(file, name_u, names, prompts, keywords, comment, plan=True, length=(300, 12), width=(400, 16), draw=(), user="", props="",
            actions="", points=()):
    """a part that docks into a duct (User.JFD_Opening 3, User.JFD_DockKind 1): a 1-D shape along the
    duct, its length its own, its Height the duct's width once docked (diagram_core::plan::dock).
    draw: (rows, geom keywords) in the box x 0..Width along, y 0..Height across; points: connection
    points after the three of every part (inlet, outlet, top)"""
    m = Master(file, name_u, names, prompts, keywords, comment=comment, line_style="Connector", fill_style="Normal",
               text_style="Normal", scale="1:50" if plan else None)
    lm, lu = length
    y0m, y0u = (width[0] * 0.75, width[1] * 0.75)
    m.cells(BeginX=("0 mm", "0 in"), BeginY=(f"{n(y0m)} mm", f"{n(y0u)} in"), EndX=(f"{n(lm)} mm", f"{n(lu)} in"),
            EndY=(f"{n(y0m)} mm", f"{n(y0u)} in"))
    m.cells(Height=(f"{width[0]} mm", f"{width[1]} in"), **LOOK)
    m.cells(FillForegnd=f"THEMEGUARD({TINT})", FillBkgnd="FillForegnd")
    m.raw("[User]\n# sitzt im Luftkanal, auf den es fällt (diagram_core::plan; Art 1 = Luftkanal)\nJFD_Opening: Value = 3\n"
          "JFD_DockKind: Value = 1\n" + user)
    if props:
        m.raw("[Property]\n" + props)
    if actions:
        m.raw("[Actions]\n" + actions)
    m.connections([("0", "Height*0.5"), ("Width", "Height*0.5"), ("Width*0.5", "Height", "0", "-1")] + list(points))
    for rows, kw in draw:
        m.geom(rows, **kw)
    return m


def head(tx, ty, dx, dy, h, w=0.4):
    """a closed arrowhead at (tx, ty) pointing along (dx, dy) (formulas, any length), `h` long and
    2*w*h wide: the rows of one polygon, written with the direction normalised in the formulas so the
    head keeps its shape in a stretched box"""
    ln = f"SQRT(({dx})^2+({dy})^2)"
    ux, uy = f"({dx})/{ln}", f"({dy})/{ln}"
    bx, by = f"{tx}-{ux}*{h}", f"{ty}-{uy}*{h}"
    return poly([(tx, ty), (f"{bx}-{uy}*{h}*{w}", f"{by}+{ux}*{h}*{w}"), (f"{bx}+{uy}*{h}*{w}", f"{by}-{ux}*{h}*{w}")])


def arrow_rows(x0, y0, x1, y1, h, w=0.4):
    """an arrow from (x0, y0) to its tip (x1, y1) (formulas): (the shaft's rows up to the head's
    base, the head's rows).  The head is meant as an outline (NoFill): a filled head inside a filled
    part would be a hole (Visio fills the sections of a shape together, even-odd)"""
    dx, dy = f"({x1})-({x0})", f"({y1})-({y0})"
    ln = f"SQRT(({dx})^2+({dy})^2)"
    bx, by = f"{x1}-({dx})/{ln}*{h}", f"{y1}-({dy})/{ln}*{h}"
    return seg(x0, y0, bx, by), head(x1, y1, dx, dy, h, w)


# ------------------------------------------------------------------------------- fittings

FIT_WIDTH = WIDTH_P


def fitting(file, name_u, names, prompts, keywords, comment, w_formula, h_formula, props, user, draw, points, text=None, actions=""):
    """a 2-D fitting in real sizes: Width and Height from its shape data (GUARD, locked), its ends on
    the axis as connection points (Direction into the fitting)"""
    m = Master(file, name_u, names, prompts, keywords, comment=comment, line_style="Connector", fill_style="Normal",
               text_style="Normal", scale="1:50", text=text)
    m.cells(Width=f"GUARD({w_formula})", Height=f"GUARD({h_formula})", LockWidth="1", LockHeight="1", **LOOK)
    m.cells(FillForegnd=air_fill(), FillBkgnd="FillForegnd")
    au, ap, aa = choice_rows("Air", AIR_LABEL, AIR_PROMPT, AIR_NAMES, 0)
    m.raw("[User]\n" + user + au)
    m.raw("[Property]\n" + props + ap)
    m.raw("[Actions]\n" + aa + actions)
    m.connections(points)
    for rows, kw in draw:
        m.geom(rows, **kw)
    return m

#!/usr/bin/env python3
# make_dimensions.py -- (JD31) writes the stencil stencils/dimensions (SH-268 Bemaßung - Technik; ISO 129-1,
# DIN 406-10/-11).  Deterministic; run it after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_dimensions.py
#
# Every dimension is a 1-D shape whose ends lie on what it measures (glue them to connection points:
# the value follows every move).  The value is a text field (Field 0) in the unit, with the decimals
# and with or without the unit name the shape data choose (Prop.Unit, Prop.Precision, Prop.ShowUnit;
# Field 1 is the unit's name); the terminator (filled or open arrow, oblique stroke, dot) is a choice
# in the shape data and the context menu.  Values are in drawing units: on a page of 1:50 a wall of
# 3.65 m shows 3650 mm.  Arrows, overhangs and the text box are lengths on paper (User.S, drawing
# units per paper unit), so they print alike on every scale.
#
# Kinds:
# - horizontal / vertical: the box upright (Width = EndX-BeginX, Height = EndY-BeginY, Angle 0); the
#   dimension line at the yellow handle; the value |Width| or |Height|.
# - aligned: the box on the line Begin-End (Visio's 1-D formulas); the dimension line parallel at the
#   handle's distance; the value Width.
# - radius / diameter: the line from the centre (Begin) to the circle (End), resp. across it.
# - angle: Begin is the vertex, End lies on the first leg, the handle "Leg" on the second; the arc at
#   the handle "Radius".
# Inside: arrows inside the extension lines pointing out; outside: arrows outside pointing in.
#
# The cells the app reads for its own dimension lines (Ansicht › Add-Ons › Maßlinien) belong to
# rack_equipment/dim_* and callouts/auto_dimension; these masters are independent of them.

from plans_common import Master, write_stencil, LANGS, q, n, moveto, lineto, earcto, ellipse, seg, poly

GEN = "make_dimensions.py"
FOLDER = "dimensions"

TERMS = {"de": ["Pfeil gefüllt", "Pfeil offen", "Schrägstrich", "Punkt"],
         "en": ["Filled arrow", "Open arrow", "Oblique stroke", "Dot"],
         "es": ["Flecha rellena", "Flecha abierta", "Trazo oblicuo", "Punto"],
         "it": ["Freccia piena", "Freccia aperta", "Tratto obliquo", "Punto"],
         "fr": ["Flèche pleine", "Flèche ouverte", "Trait oblique", "Point"]}
UNITS = "mm;cm;m;in;ft"

LABELS = {
    "Terminator": ({"de": "Begrenzung", "en": "Terminator", "es": "Terminación", "it": "Terminazione", "fr": "Extrémité"},
                   {"de": "Wie die Maßlinie endet (ISO 129-1)", "en": "How the dimension line ends (ISO 129-1)",
                    "es": "Cómo termina la línea de cota (ISO 129-1)", "it": "Come termina la linea di quota (ISO 129-1)",
                    "fr": "Comment se termine la ligne de cote (ISO 129-1)"}),
    "Unit": ({"de": "Einheit", "en": "Unit", "es": "Unidad", "it": "Unità", "fr": "Unité"},
             {"de": "Einheit, in der das Maß steht", "en": "Unit the value is shown in", "es": "Unidad en la que se muestra la cota",
              "it": "Unità in cui è mostrata la quota", "fr": "Unité dans laquelle la cote est affichée"}),
    "Precision": ({"de": "Nachkommastellen", "en": "Decimal places", "es": "Decimales", "it": "Decimali", "fr": "Décimales"},
                  {"de": "Stellen nach dem Komma", "en": "Digits after the decimal sign", "es": "Dígitos tras el separador decimal",
                   "it": "Cifre dopo il separatore decimale", "fr": "Chiffres après le séparateur décimal"}),
    "ShowUnit": ({"de": "Einheit anzeigen", "en": "Show unit", "es": "Mostrar unidad", "it": "Mostra unità", "fr": "Afficher l'unité"},
                 {"de": "Ja: hinter dem Maß steht seine Einheit", "en": "Yes: the unit follows the value",
                  "es": "Sí: la unidad sigue a la cota", "it": "Sì: l'unità segue la quota", "fr": "Oui : l'unité suit la cote"}),
}
TERM_MENU = {"de": "Begrenzung", "en": "Terminator", "es": "Terminación", "it": "Terminazione", "fr": "Extrémité"}

MOVE_LINE = {"de": "Maßlinie verschieben", "en": "Move the dimension line", "es": "Mover la línea de cota",
             "it": "Sposta la linea di quota", "fr": "Déplacer la ligne de cote"}


def common(m, angle=False, fields=True):
    """User cells, shape data, actions and the fields every dimension has"""
    m.cells(BeginArrow="0", EndArrow="0", FillForegnd="LineColor", FillPattern="1", ShdwPattern="0",
            VerticalAlign="2", TopMargin="0 pt", BottomMargin=("0.8 mm", "0.03 in"),
            LeftMargin="0 pt", RightMargin="0 pt", QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100",
            QuickStyleFontMatrix="1", QuickStyleFontColor="100")
    users = [
        ("S", "ThePage!DrawingScale/ThePage!PageScale", None, "Zeichnungs- zu Papiermaß (1 auf einer Seite 1:1, 50 bei 1:50)"),
        ("L", "3 mm*User.S", "0.12 in*User.S", "Länge und halbe Breite der Pfeilspitzen (30°), Überstand der Hilfslinien"),
        ("Aw", "0.8 mm*User.S", "0.032 in*User.S"),
        ("Ov", "2 mm*User.S", "0.08 in*User.S"),
        ("St", "1.5 mm*User.S", "0.06 in*User.S", "halbe Länge des Schrägstrichs, Radius des Punkts"),
        ("Dt", "0.5 mm*User.S", "0.02 in*User.S"),
        ("Term", "MAX(0,LOOKUP(Prop.Terminator,Prop.Terminator.Format))", None, "0 Pfeil gefüllt, 1 offen, 2 Schrägstrich, 3 Punkt"),
        ("P", "MAX(0,LOOKUP(Prop.Precision,Prop.Precision.Format))"),
    ]
    if not angle:
        users += [
            ("U", "MAX(0,LOOKUP(Prop.Unit,Prop.Unit.Format))", None, "die Einheit: mm, cm, m, in, ft"),
            ("F", "IF(User.U=1,10,IF(User.U=2,1000,IF(User.U=3,25.4,IF(User.U=4,304.8,1))))", None,
             "mm je Einheit: eine Zahl, keine Länge (Visio liest den gespeicherten Wert einer Zelle ohne Einheit als Zahl)"),
        ]
    m.user(users + m.extra_user)
    props = [{"name": "Terminator", "label": LABELS["Terminator"][0], "prompt": LABELS["Terminator"][1], "type": 1,
              "format": {l: ";".join(TERMS[l]) for l in LANGS}, "value": "INDEX(0,Prop.Terminator.Format)"}]
    if not angle:
        props.append({"name": "Unit", "label": LABELS["Unit"][0], "prompt": LABELS["Unit"][1], "type": 1, "format": q(UNITS),
                      "value": "INDEX(0,Prop.Unit.Format)", "value_us": "INDEX(3,Prop.Unit.Format)"})
    props.append({"name": "Precision", "label": LABELS["Precision"][0], "prompt": LABELS["Precision"][1], "type": 1,
                  "format": q("0;1;2;3"), "value": "INDEX(0,Prop.Precision.Format)", "value_us": "INDEX(2,Prop.Precision.Format)"})
    if not angle:
        props.append({"name": "ShowUnit", "label": LABELS["ShowUnit"][0], "prompt": LABELS["ShowUnit"][1], "type": 3,
                      "value": "FALSE", "value_us": "TRUE"})
    m.props(props + getattr(m, "extra_props", []))
    acts = [{"name": "Terminator", "menu": TERM_MENU, "action": "0"}]
    for k in range(4):
        acts.append({"name": f"Terminator{k}", "action": f'SETF(GETREF(Prop.Terminator),"INDEX({k},Prop.Terminator.Format)")',
                     "checked": f"User.Term={k}", "flyout": True, "menu": {l: TERMS[l][k] for l in LANGS}})
    m.actions(acts)
    if not fields:
        return
    if angle:
        m.fields([{"value": "User.A", "unit": "deg", "type": 2, "format": 'INDEX(User.P,"0;0.0;0.00;0.000")'}])
    else:
        m.fields([{"value": f"{m.measure}/(1 mm)/User.F", "type": 2, "format": 'INDEX(User.P,"0;0.0;0.00;0.000")'},
                  # a no-break space before the unit: a value's leading space does not survive reading
                  {"value": 'IF(Prop.ShowUnit," "&Prop.Unit,"")', "type": 0, "format": q("@")}])


def term_at(m, tips):
    """terminators at points: tips = [(x, y, dx, dy)], the tip and the unit direction the arrow
    points to (formulas); one section per filled figure, one per kind of line"""
    def pt(x, y, dx, dy, a, b):
        # a along the arrow back from the tip, b across
        return (f"{x}-({dx})*{a}-({dy})*{b}", f"{y}-({dy})*{a}+({dx})*{b}")
    for (x, y, dx, dy) in tips:
        l, w = "User.L", "User.Aw"
        p1, p2 = pt(x, y, dx, dy, l, w), pt(x, y, dx, dy, l, f"-{w}")
        m.geom(poly([(x, y), p1, p2]), noline=True, noshow="User.Term<>0")
    rows = []
    for (x, y, dx, dy) in tips:
        p1, p2 = pt(x, y, dx, dy, "User.L", "User.Aw"), pt(x, y, dx, dy, "User.L", "-User.Aw")
        rows += [moveto(*p1), lineto(x, y), lineto(*p2)]
    m.geom(rows, nofill=True, noshow="User.Term<>1")
    rows = []
    for (x, y, dx, dy) in tips:
        # 45° to the line, turned the same way for both ends
        a = f"(({dx})-({dy}))*0.70711*User.St"
        b = f"(({dy})+({dx}))*0.70711*User.St"
        sx = f"IF(({dx})+({dy})<0,-1,1)"
        rows += [moveto(f"{x}-{sx}*{a}", f"{y}-{sx}*{b}"), lineto(f"{x}+{sx}*{a}", f"{y}+{sx}*{b}")]
    m.geom(rows, nofill=True, noshow="User.Term<>2")
    for (x, y, dx, dy) in tips:
        m.geom([ellipse(x, y, "User.Dt", "User.Dt")], noline=True, noshow="User.Term<>3")


def text_cells(m, x, y, angle="0 deg", width=None):
    m.cells(TxtPinX=x, TxtPinY=y, TxtWidth=width or ("MAX(20 mm*User.S,TEXTWIDTH(TheText)+2 mm*User.S)", "MAX(0.8 in*User.S,TEXTWIDTH(TheText)+0.08 in*User.S)"),
            TxtHeight=("5 mm*User.S", "0.2 in*User.S"), TxtLocPinX="TxtWidth*0.5", TxtLocPinY="0 mm", TxtAngle=angle)


def base(file, name_u, names, prompts, keywords, comment, prefix=""):
    text = {l: f"{prefix}{{fld 0}}{{fld 1}}" for l in LANGS}
    m = Master(file, name_u, names, prompts, keywords, comment=comment, text=text, style="Connector")
    m.extra_user = []
    return m


KW = {"de": "Bemaßung, Maß, Maßlinie, Maßzahl, ISO 129, DIN 406",
      "en": "dimension, measure, dimension line, ISO 129",
      "es": "cota, acotación, medida, línea de cota, ISO 129",
      "it": "quota, quotatura, misura, linea di quota, ISO 129",
      "fr": "cote, cotation, mesure, ligne de cote, ISO 129"}


def kw(extra):
    return {l: KW[l] + ", " + extra[l] for l in LANGS}


# ------------------------------------------------------------------------------- straight


def straight(file, name_u, names, prompts, keywords, vertical, outside, comment):
    m = base(file, name_u, names, prompts, keywords, comment)
    m.measure = "ABS(Height)" if vertical else "ABS(Width)"
    if vertical:
        m.cells(BeginX=("250 mm", "10 in"), BeginY=("100 mm", "4 in"), EndX=("250 mm", "10 in"), EndY=("1100 mm", "44 in"))
    else:
        m.cells(BeginX=("100 mm", "4 in"), BeginY=("250 mm", "10 in"), EndX=("1100 mm", "44 in"), EndY=("250 mm", "10 in"))
    m.cells(Width="GUARD(EndX-BeginX)", Height="GUARD(EndY-BeginY)", Angle="GUARD(0DA)")
    m.scale = "1:50"
    if vertical:
        m.extra_user = [("X", "Controls.Line", None, "die Lage der Maßlinie im Kasten (der gelbe Punkt)"),
                        ("D", "IF(Height<0,-1,1)", None, "1, wenn das Ende über dem Anfang liegt")]
        common(m)
        # the text left of the line, readable from the right (ISO 129-1)
        text_cells(m, "User.X", "Height*0.5", "90 deg")
        m.controls([{"name": "Line", "x": ("-300 mm", "-12 in"), "y": "Height*0.5", "xcon": 2, "ycon": 1, "tip": MOVE_LINE}])
        ext = seg("0", "0", f"User.X+User.Ov*IF(User.X<0,-1,1)", "0") + seg("Width", "Height", f"User.X+User.Ov*IF(User.X<Width,-1,1)", "Height")
        if outside:
            line = seg("User.X", "-User.D*User.L*2", "User.X", "Height+User.D*User.L*2")
            tips = [("User.X", "0", "0", "User.D"), ("User.X", "Height", "0", "-User.D")]
        else:
            line = seg("User.X", "0", "User.X", "Height")
            tips = [("User.X", "0", "0", "-User.D"), ("User.X", "Height", "0", "User.D")]
    else:
        m.extra_user = [("Y", "Controls.Line.Y", None, "die Lage der Maßlinie im Kasten (der gelbe Punkt)"),
                        ("D", "IF(Width<0,-1,1)", None, "1, wenn das Ende rechts vom Anfang liegt")]
        common(m)
        text_cells(m, "Width*0.5", "User.Y")
        m.controls([{"name": "Line", "x": "Width*0.5", "y": ("300 mm", "12 in"), "xcon": 1, "ycon": 2, "tip": MOVE_LINE}])
        ext = seg("0", "0", "0", f"User.Y+User.Ov*IF(User.Y<0,-1,1)") + seg("Width", "Height", "Width", f"User.Y+User.Ov*IF(User.Y<Height,-1,1)")
        if outside:
            line = seg("-User.D*User.L*2", "User.Y", "Width+User.D*User.L*2", "User.Y")
            tips = [("0", "User.Y", "User.D", "0"), ("Width", "User.Y", "-User.D", "0")]
        else:
            line = seg("0", "User.Y", "Width", "User.Y")
            tips = [("0", "User.Y", "-User.D", "0"), ("Width", "User.Y", "User.D", "0")]
    m.geom(line + ext, nofill=True, comment="Maßlinie und Hilfslinien")
    term_at(m, tips)
    return m


def aligned(file, name_u, names, prompts, keywords, outside, comment):
    m = base(file, name_u, names, prompts, keywords, comment)
    m.measure = "Width"
    m.cells(BeginX=("100 mm", "4 in"), BeginY=("100 mm", "4 in"), EndX=("1000 mm", "36 in"), EndY=("600 mm", "24 in"), Height="0 mm")
    m.scale = "1:50"
    m.extra_user = [("Y", "Controls.Line.Y", None, "Abstand der Maßlinie von der gemessenen Strecke (der gelbe Punkt)")]
    common(m)
    text_cells(m, "Width*0.5", "User.Y", "IF(ABS(Angle)>90 deg,180 deg,0 deg)")
    m.cell("TxtLocPinY", "IF(ABS(Angle)>90 deg,TxtHeight,0 mm)")
    m.cell("VerticalAlign", "IF(ABS(Angle)>90 deg,0,2)")
    m.controls([{"name": "Line", "x": "Width*0.5", "y": ("300 mm", "12 in"), "xcon": 1, "ycon": 0, "tip": MOVE_LINE}])
    ext = seg("0", "0", "0", "User.Y+User.Ov*IF(User.Y<0,-1,1)") + seg("Width", "0", "Width", "User.Y+User.Ov*IF(User.Y<0,-1,1)")
    if outside:
        line = seg("-User.L*2", "User.Y", "Width+User.L*2", "User.Y")
        tips = [("0", "User.Y", "1", "0"), ("Width", "User.Y", "-1", "0")]
    else:
        line = seg("0", "User.Y", "Width", "User.Y")
        tips = [("0", "User.Y", "-1", "0"), ("Width", "User.Y", "1", "0")]
    m.geom(line + ext, nofill=True, comment="Maßlinie und Hilfslinien")
    term_at(m, tips)
    return m


def radial(file, name_u, names, prompts, keywords, diameter, outside, comment, arc=False):
    prefix = "Ø" if diameter else "R"
    m = base(file, name_u, names, prompts, keywords, comment, prefix=prefix)
    m.measure = "Width"
    m.cells(BeginX=("100 mm", "4 in"), BeginY=("100 mm", "4 in"), EndX=("600 mm", "24 in"), EndY=("400 mm", "16 in"), Height="0 mm")
    m.scale = "1:50"
    common(m)
    text_cells(m, "Width*0.5", "0 mm", "IF(ABS(Angle)>90 deg,180 deg,0 deg)")
    m.cell("TxtLocPinY", "IF(ABS(Angle)>90 deg,TxtHeight,0 mm)")
    m.cell("VerticalAlign", "IF(ABS(Angle)>90 deg,0,2)")
    if outside:
        line = seg("-User.L*2" if diameter else "0", "0", "Width+User.L*2", "0")
        tips = [("Width", "0", "-1", "0")] + ([("0", "0", "1", "0")] if diameter else [])
    else:
        line = seg("0", "0", "Width", "0")
        tips = [("Width", "0", "1", "0")] + ([("0", "0", "-1", "0")] if diameter else [])
    rows = line
    if not diameter:
        # the centre: a small cross at Begin
        rows += seg("-User.St", "0", "User.St", "0") + seg("0", "-User.St", "0", "User.St")
    if arc:
        # the arc whose radius it is: 25 degrees each side of End
        rows += [moveto("Width*COS(-25 deg)", "Width*SIN(-25 deg)"), earcto("Width*COS(25 deg)", "Width*SIN(25 deg)", "Width", "0")]
    m.geom(rows, nofill=True, comment="Maßlinie" + ("" if diameter else " und Mittelpunkt"))
    term_at(m, tips)
    return m


def angular(file, name_u, names, prompts, keywords, equal, outside, comment, center=False):
    m = base(file, name_u, names, prompts, keywords, comment)
    m.text = {l: "{fld 0}°" for l in LANGS}
    m.cells(BeginX=("100 mm", "4 in"), BeginY=("100 mm", "4 in"), EndX=("900 mm", "36 in"), EndY=("100 mm", "4 in"), Height="0 mm")
    m.scale = "1:50"
    m.extra_user = [
        ("A", "ATAN2(Controls.Leg.Y,Controls.Leg)", None, "der Winkel vom ersten Schenkel (Anfang zum Ende) zum zweiten (gelber Punkt)"),
        ("R", "MAX(ABS(Controls.Radius),User.L*2)", None, "der Radius des Maßbogens"),
        ("G", "IF(User.A<0,-1,1)"),
        ("K", "IF(User.G*User.A>0,1,-1)"),
        ("L2", "Width" if equal else "SQRT(Controls.Leg^2+Controls.Leg.Y^2)", None, "die Länge des zweiten Schenkels"),
    ]
    common(m, angle=True)
    m.cells(TxtPinX="User.R*1.15*COS(User.A*0.5)", TxtPinY="User.R*1.15*SIN(User.A*0.5)",
            TxtWidth=("MAX(12 mm*User.S,TEXTWIDTH(TheText)+2 mm*User.S)", "MAX(0.5 in*User.S,TEXTWIDTH(TheText)+0.08 in*User.S)"),
            TxtHeight=("5 mm*User.S", "0.2 in*User.S"), TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", TxtAngle="-Angle",
            VerticalAlign="1")
    m.controls([
        {"name": "Leg", "x": ("400 mm", "16 in"), "y": ("600 mm", "24 in"), "xcon": 0, "ycon": 0,
         "tip": {"de": "Zweiten Schenkel ziehen", "en": "Drag the second leg", "es": "Arrastrar el segundo lado",
                 "it": "Trascina il secondo lato", "fr": "Faire glisser le second côté"}},
        {"name": "Radius", "x": ("500 mm", "20 in"), "y": "0 mm", "xcon": 0, "ycon": 1,
         "tip": {"de": "Radius des Maßbogens", "en": "Radius of the dimension arc", "es": "Radio del arco de cota",
                 "it": "Raggio dell'arco di quota", "fr": "Rayon de l'arc de cote"}},
    ])
    legs = seg("0", "0", "Width", "0") + seg("0", "0", "User.L2*COS(User.A)", "User.L2*SIN(User.A)")
    arc = [moveto("User.R", "0"), earcto("User.R*COS(User.A)", "User.R*SIN(User.A)", "User.R*COS(User.A*0.5)", "User.R*SIN(User.A*0.5)")]
    if outside:
        # the arc runs on beyond both legs, the arrows sit outside pointing in
        arc += [moveto("User.R*COS(-User.G*User.L*2/User.R)", "User.R*SIN(-User.G*User.L*2/User.R)"),
                earcto("User.R", "0", "User.R*COS(-User.G*User.L/User.R)", "User.R*SIN(-User.G*User.L/User.R)"),
                moveto("User.R*COS(User.A)", "User.R*SIN(User.A)"),
                earcto("User.R*COS(User.A+User.G*User.L*2/User.R)", "User.R*SIN(User.A+User.G*User.L*2/User.R)",
                       "User.R*COS(User.A+User.G*User.L/User.R)", "User.R*SIN(User.A+User.G*User.L/User.R)")]
    if center:
        # the vertex as the centre: a cross
        legs += seg("-User.St*2", "0", "User.St*2", "0") + seg("0", "-User.St*2", "0", "User.St*2")
    m.geom(legs + arc, nofill=True, comment="Schenkel (Hilfslinien) und Maßbogen")
    # tangents at the arc's ends, pointing away from the angle (inside) or into it (outside)
    s = "1" if outside else "-1"
    tips = [("User.R", "0", "0", f"{s}*User.G"),
            ("User.R*COS(User.A)", "User.R*SIN(User.A)", f"{s}*User.G*SIN(User.A)", f"{s}*-User.G*COS(User.A)")]
    term_at(m, tips)
    return m


def rotated(file, name_u, names, prompts, keywords, outside, comment):
    """the dimension line in a direction of its own (Prop.Direction, degrees from the page's x axis):
    the value is the distance of the ends along it; the extension lines run across it from each end,
    of unequal length (the box upright, local (0, 0) the begin)"""
    m = base(file, name_u, names, prompts, keywords, comment)
    m.measure = "ABS(User.E)"
    m.cells(BeginX=("100 mm", "4 in"), BeginY=("100 mm", "4 in"), EndX=("1000 mm", "40 in"), EndY=("400 mm", "16 in"),
            Width="GUARD(EndX-BeginX)", Height="GUARD(EndY-BeginY)", Angle="GUARD(0DA)")
    m.scale = "1:50"
    m.extra_user = [
        ("T", "Prop.Direction", None, "die Richtung der Maßlinie"),
        ("E", "Width*COS(User.T)+Height*SIN(User.T)", None, "das Ende entlang der Richtung"),
        ("C", "-Controls.Line*SIN(User.T)+Controls.Line.Y*COS(User.T)", None, "Abstand der Maßlinie quer zur Richtung (der gelbe Punkt)"),
        ("B", "-Width*SIN(User.T)+Height*COS(User.T)", None, "das Ende quer zur Richtung"),
        ("D", "IF(User.E<0,-1,1)"),
    ]
    m.extra_props = [{"name": "Direction", "label": {"de": "Richtung", "en": "Direction", "es": "Dirección", "it": "Direzione", "fr": "Direction"},
              "prompt": {"de": "Richtung der Maßlinie in Grad", "en": "Direction of the dimension line in degrees",
                         "es": "Dirección de la línea de cota en grados", "it": "Direzione della linea di quota in gradi",
                         "fr": "Direction de la ligne de cote en degrés"},
              "type": 2, "format": q("0.# u"), "value": "30 deg"}]
    common(m)
    # the line's points: a = (0, C) and b = (E, C) in the turned frame, back on the box
    ax, ay = "-User.C*SIN(User.T)", "User.C*COS(User.T)"
    bx, by = "User.E*COS(User.T)-User.C*SIN(User.T)", "User.E*SIN(User.T)+User.C*COS(User.T)"
    text_cells(m, f"({ax}+{bx})*0.5", f"({ay}+{by})*0.5", "IF(COS(User.T)<0,User.T+180 deg,User.T)")
    m.controls([{"name": "Line", "x": ("0 mm", "0 in"), "y": ("400 mm", "16 in"), "xcon": 0, "ycon": 0, "tip": MOVE_LINE}])
    # the extension lines: from each end across the direction to the line, a little beyond
    o0 = "User.Ov*IF(User.C<0,-1,1)"
    o1 = "User.Ov*IF(User.C<User.B,-1,1)"
    ext = seg("0", "0", f"{ax}-({o0})*SIN(User.T)", f"{ay}+({o0})*COS(User.T)")
    ext += seg("Width", "Height", f"{bx}-({o1})*SIN(User.T)", f"{by}+({o1})*COS(User.T)")
    ux, uy = "COS(User.T)*User.D", "SIN(User.T)*User.D"
    if outside:
        line = seg(f"{ax}-{ux}*User.L*2", f"{ay}-{uy}*User.L*2", f"{bx}+{ux}*User.L*2", f"{by}+{uy}*User.L*2")
        tips = [(ax, ay, ux, uy), (bx, by, f"-{ux}", f"-{uy}")]
    else:
        line = seg(ax, ay, bx, by)
        tips = [(ax, ay, f"-{ux}", f"-{uy}"), (bx, by, ux, uy)]
    m.geom(line + ext, nofill=True, comment="Maßlinie und Hilfslinien")
    term_at(m, tips)
    return m


def ordinate(file, name_u, names, prompts, keywords, vertical, comment):
    """one ordinate: Begin is the origin, End the point; a leader from the point across the axis to
    the yellow handle, the value |Width| (horizontal) or |Height| (vertical) at its end"""
    m = base(file, name_u, names, prompts, keywords, comment)
    m.measure = "ABS(Height)" if vertical else "ABS(Width)"
    m.cells(BeginX=("100 mm", "4 in"), BeginY=("100 mm", "4 in"), EndX=("1100 mm", "44 in"), EndY=("600 mm", "24 in"),
            Width="GUARD(EndX-BeginX)", Height="GUARD(EndY-BeginY)", Angle="GUARD(0DA)")
    m.scale = "1:50"
    if vertical:
        m.extra_user = [("X", "Controls.Leader", None, "das Ende der Bezugslinie (der gelbe Punkt)")]
        common(m)
        m.cells(TxtPinX="User.X", TxtPinY="Height", TxtWidth=("25 mm*User.S", "1 in*User.S"), TxtHeight=("5 mm*User.S", "0.2 in*User.S"),
                TxtLocPinX="IF(User.X<Width,TxtWidth,0 mm)", TxtLocPinY="TxtHeight*0.5", VerticalAlign="1")
        m.paras([{"HorzAlign": "IF(User.X<Width,2,0)"}])
        m.controls([{"name": "Leader", "x": ("1500 mm", "60 in"), "y": "Height", "xcon": 2, "ycon": 1, "tip": MOVE_LINE}])
        m.geom(seg("Width", "Height", "User.X", "Height") + seg("-User.St*2", "0", "User.St*2", "0"), nofill=True,
               comment="Bezugslinie vom Punkt, Strich am Ursprung")
    else:
        m.extra_user = [("Y", "Controls.Leader.Y", None, "das Ende der Bezugslinie (der gelbe Punkt)")]
        common(m)
        m.cells(TxtPinX="Width", TxtPinY="User.Y", TxtWidth=("25 mm*User.S", "1 in*User.S"), TxtHeight=("5 mm*User.S", "0.2 in*User.S"),
                TxtLocPinX="IF(User.Y<Height,TxtWidth,0 mm)", TxtLocPinY="TxtHeight*0.5", TxtAngle="90 deg", VerticalAlign="1")
        m.paras([{"HorzAlign": "IF(User.Y<Height,2,0)"}])
        m.controls([{"name": "Leader", "x": "Width", "y": ("1100 mm", "44 in"), "xcon": 1, "ycon": 2, "tip": MOVE_LINE}])
        m.geom(seg("Width", "Height", "Width", "User.Y") + seg("0", "-User.St*2", "0", "User.St*2"), nofill=True,
               comment="Bezugslinie vom Punkt, Strich am Ursprung")
    m.cell("VerticalAlign", "1")
    m.geom([ellipse("Width", "Height", "User.Dt", "User.Dt")], noline=True, comment="der gemessene Punkt")
    return m


SERIES = 5


def series(file, name_u, names, prompts, keywords, vertical, baseline, comment):
    """ordinates in a row or a baseline dimension (Bezugsbemaßung): a group; the origin is the left
    (bottom) edge, the points are the yellow handles P1 .. P5 (Prop.Count of them); a part per value.
    Ordinates: a leader from each point; baseline: a dimension line from the origin to each point,
    each one step (6 mm on paper) further out."""
    m = Master(file, name_u, names, prompts, keywords, comment=comment, style="Connector")
    m.extra_user = [("N", "INT(MAX(1,MIN(5,Prop.Count)))", None, "die Zahl der Punkte (1 bis 5)"),
                    ("Step", "6 mm*User.S", "0.24 in*User.S", "Abstand der Maßlinien voneinander")]
    m.measure = "Width"
    m.cells(Width=("4000 mm", "160 in") if not vertical else ("1500 mm", "60 in"),
            Height=("1500 mm", "60 in") if not vertical else ("4000 mm", "160 in"), SelectMode="0", DisplayMode="1")
    m.scale = "1:50"
    m.extra_props = [{"name": "Count", "label": {"de": "Punkte", "en": "Points", "es": "Puntos", "it": "Punti", "fr": "Points"},
              "prompt": {"de": "Anzahl der gemessenen Punkte (1 bis 5)", "en": "Number of measured points (1 to 5)",
                         "es": "Número de puntos medidos (1 a 5)", "it": "Numero di punti misurati (da 1 a 5)",
                         "fr": "Nombre de points mesurés (1 à 5)"},
              "type": 2, "format": q("0"), "value": "3"}]
    common(m, fields=False)
    ctl = []
    for i in range(1, SERIES + 1):
        frac = i / SERIES
        tip = {"de": f"Punkt {i}", "en": f"Point {i}", "es": f"Punto {i}", "it": f"Punto {i}", "fr": f"Point {i}"}
        if vertical:
            ctl.append({"name": f"P{i}", "x": "0 mm", "y": f"Height*{n(frac)}", "xcon": 1, "ycon": 0, "tip": tip})
        else:
            ctl.append({"name": f"P{i}", "x": f"Width*{n(frac)}", "y": "0 mm", "xcon": 0, "ycon": 1, "tip": tip})
    m.controls(ctl)
    # the origin's extension line
    if vertical:
        m.geom(seg("0", "0", "Width", "0"), nofill=True, comment="Bezugslinie am Ursprung")
    else:
        m.geom(seg("0", "0", "0", "Height"), nofill=True, comment="Bezugslinie am Ursprung")
    tips = []
    for i in range(1, SERIES + 1):
        p = f"Controls.P{i}.Y" if vertical else f"Controls.P{i}"
        hide = f"User.N<{i}"
        if baseline:
            lvl = f"User.Step*{i}"
            if vertical:
                rows = seg(lvl, "0", lvl, p) + seg("0", p, f"{lvl}+User.Ov", p)
                tips_i = [(lvl, "0", "0", "-1"), (lvl, p, "0", "1")]
            else:
                rows = seg("0", lvl, p, lvl) + seg(p, "0", p, f"{lvl}+User.Ov")
                tips_i = [("0", lvl, "-1", "0"), (p, lvl, "1", "0")]
            m.geom(rows, nofill=True, noshow=hide, comment=f"Maßlinie {i}")
            for (x, y, dx, dy) in tips_i:
                pt = lambda a, b: (f"{x}-({dx})*{a}-({dy})*{b}", f"{y}-({dy})*{a}+({dx})*{b}")
                m.geom(poly([(x, y), pt("User.L", "User.Aw"), pt("User.L", "-User.Aw")]), noline=True, noshow=f"OR({hide},User.Term<>0)")
                m.geom([moveto(*pt("User.L", "User.Aw")), lineto(x, y), lineto(*pt("User.L", "-User.Aw"))], nofill=True,
                       noshow=f"OR({hide},User.Term<>1)")
        else:
            if vertical:
                rows = seg("0", p, "Width", p)
            else:
                rows = seg(p, "0", p, "Height")
            m.geom(rows, nofill=True, noshow=hide, comment=f"Bezugslinie {i}")
    # the values as parts: the field reads the point's distance from the origin
    for i in range(1, SERIES + 1):
        p = f"Sheet.1!Controls.P{i}.Y" if vertical else f"Sheet.1!Controls.P{i}"
        part = "".join(f"text.{l}: {{fld 0}}{{fld 1}}\n" for l in LANGS)
        part += "\n[Shape]\n"
        if baseline:
            if vertical:
                pin = (f"Sheet.1!User.Step*{i}", f"{p}*0.5")
                ang = "90 deg"
            else:
                pin = (f"{p}*0.5", f"Sheet.1!User.Step*{i}")
                ang = "0 deg"
            locy = "0 mm"
        else:
            if vertical:
                pin = ("Sheet.1!Width", p)
                ang = "0 deg"
            else:
                pin = (p, "Sheet.1!Height")
                ang = "90 deg"
            locy = "GUARD(Height*0.5)"
        part += (f"Width = GUARD(25 mm*Sheet.1!User.S)\nWidth.us = GUARD(1 in*Sheet.1!User.S)\n"
                 f"Height = GUARD(5 mm*Sheet.1!User.S)\nHeight.us = GUARD(0.2 in*Sheet.1!User.S)\n"
                 f"PinX = GUARD({pin[0]})\nPinY = GUARD({pin[1]})\nAngle = GUARD({ang})\n")
        if baseline:
            part += f"LocPinX = GUARD(Width*0.5)\nLocPinY = GUARD({locy})\nVerticalAlign = 2\n"
        else:
            part += f"LocPinX = GUARD(0 mm)\nLocPinY = {locy}\nVerticalAlign = 1\n"
        part += ("LeftMargin = 0.5 mm\nLeftMargin.us = 0.02 in\nRightMargin = 0 pt\nTopMargin = 0 pt\nBottomMargin = 0.8 mm\n"
                 "BottomMargin.us = 0.03 in\nFillPattern = 0\nLinePattern = 0\nHideText = Sheet.1!User.N<" + str(i) + "\n"
                 "QuickStyleFontMatrix = 1\nQuickStyleVariation = 2\n")
        part += f"\n[Paragraph]\nRow  HorzAlign = {1 if baseline else 0}\n"
        part += (f"\n[Field]\nRow  Value = ABS({p})/(1 mm)/Sheet.1!User.F; Format = INDEX(Sheet.1!User.P,\"0;0.0;0.00;0.000\"); Type = 2\n"
                 f"Row  Value = IF(Sheet.1!Prop.ShowUnit,\" \"&Sheet.1!Prop.Unit,\"\"); Format = \"@\"; Type = 0\n")
        m.part(f"Value{i}", part)
    return m


def room_measure(file, name_u, names, prompts, keywords, comment):
    """the inner size of a room: a horizontal and a vertical dimension line across the box, the text
    "width x height" in the middle"""
    m = Master(file, name_u, names, prompts, keywords, comment=comment, style="Connector",
               text={l: "{fld 0} × {fld 1}{fld 2}" for l in LANGS})
    m.cells(Width=("4000 mm", "160 in"), Height=("3000 mm", "120 in"))
    m.scale = "1:50"
    m.extra_user = []
    m.measure = "Width"
    common(m, fields=False)
    m.cells(TxtWidth=("40 mm*User.S", "1.6 in*User.S"), TxtHeight=("6 mm*User.S", "0.24 in*User.S"), TxtPinX="Width*0.5",
            TxtPinY="Height*0.5", TxtLocPinX="TxtWidth*0.5", TxtLocPinY="0 mm", VerticalAlign="2")
    m.fields([{"value": "Width/(1 mm)/User.F", "type": 2, "format": 'INDEX(User.P,"0;0.0;0.00;0.000")'},
              {"value": "Height/(1 mm)/User.F", "type": 2, "format": 'INDEX(User.P,"0;0.0;0.00;0.000")'},
              {"value": 'IF(Prop.ShowUnit," "&Prop.Unit,"")', "type": 0, "format": q("@")}])
    m.geom(seg("0", "Height*0.5", "Width", "Height*0.5") + seg("Width*0.5", "0", "Width*0.5", "Height"), nofill=True,
           comment="die beiden Maßlinien")
    term_at(m, [("0", "Height*0.5", "-1", "0"), ("Width", "Height*0.5", "1", "0"), ("Width*0.5", "0", "0", "-1"), ("Width*0.5", "Height", "0", "1")])
    m.connections([("0", "Height*0.5"), ("Width", "Height*0.5"), ("Width*0.5", "0"), ("Width*0.5", "Height")])
    return m


SPECIALS = "Ø;±;°;R;SR;SØ;□;×"


def special_characters():
    m = Master("special_characters", "Special characters",
               {"de": "Sonderzeichen", "en": "Special characters", "es": "Caracteres especiales", "it": "Caratteri speciali",
                "fr": "Caractères spéciaux"},
               {"de": "Zeichen für Maßzahlen (Durchmesser, plus/minus, Grad, Radius, Quadrat); das Zeichen steht in den Shape-Daten.",
                "en": "Signs for dimension values (diameter, plus/minus, degree, radius, square); the sign is in the shape data.",
                "es": "Signos para cotas (diámetro, más/menos, grado, radio, cuadrado); el signo está en los datos de la forma.",
                "it": "Segni per le quote (diametro, più/meno, grado, raggio, quadrato); il segno è nei dati della forma.",
                "fr": "Signes pour les cotes (diamètre, plus/moins, degré, rayon, carré) ; le signe est dans les données de la forme."},
               kw({"de": "Sonderzeichen, Durchmesser, Plusminus, Grad, Quadrat", "en": "special characters, diameter, plus minus, degree, square",
                   "es": "caracteres especiales, diámetro, más menos, grado", "it": "caratteri speciali, diametro, più meno, grado",
                   "fr": "caractères spéciaux, diamètre, plus moins, degré"}),
               comment="Sonderzeichen (SH-268): ein Textfeld mit dem gewählten Zeichen (Prop.Sign); Ø statt ⌀ (fehlt in den Schriften).",
               text={l: "{fld 0}" for l in LANGS}, style="Text Only")
    m.cells(Width=("6 mm", "0.24 in"), Height=("6 mm", "0.24 in"), VerticalAlign="1", LeftMargin="0 pt", RightMargin="0 pt",
            TopMargin="0 pt", BottomMargin="0 pt", QuickStyleFontMatrix="1")
    m.paras([{"HorzAlign": "1"}])
    m.props([{"name": "Sign", "label": {"de": "Zeichen", "en": "Sign", "es": "Signo", "it": "Segno", "fr": "Signe"},
              "prompt": {"de": "Das Zeichen", "en": "The sign", "es": "El signo", "it": "Il segno", "fr": "Le signe"},
              "type": 1, "format": q(SPECIALS), "value": "INDEX(0,Prop.Sign.Format)"}])
    m.fields([{"value": "Prop.Sign", "type": 0, "format": q("@")}])
    return m


# ------------------------------------------------------------------------------- the list


def L5(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


DRAG = L5("Den gelben Punkt ziehen, um die Maßlinie zu verschieben.", "Drag the yellow handle to move the dimension line.",
          "Arrastre el punto amarillo para mover la línea de cota.", "Trascina il punto giallo per spostare la linea di quota.",
          "Faites glisser la poignée jaune pour déplacer la ligne de cote.")
OUT = L5("Pfeile außen, für kleine Maße.", "Arrows outside, for small distances.", "Flechas exteriores, para cotas pequeñas.",
         "Frecce esterne, per quote piccole.", "Flèches à l'extérieur, pour les petites cotes.")


def P(a, b):
    """a prompt: sentence a, then sentence b"""
    return {l: a[l] + " " + b[l] for l in a}


def masters():
    T = []
    hz = L5("horizontal, waagerecht, Breite", "horizontal, width", "horizontal, anchura", "orizzontale, larghezza", "horizontale, largeur")
    vt = L5("vertikal, senkrecht, Höhe", "vertical, height", "vertical, altura", "verticale, altezza", "verticale, hauteur")
    al = L5("ausgerichtet, schräg, Länge", "aligned, oblique, length", "alineada, oblicua, longitud", "allineata, obliqua, lunghezza",
            "alignée, oblique, longueur")
    T.append(straight("horizontal", "Horizontal", L5("Horizontal", "Horizontal", "Horizontal", "Orizzontale", "Horizontale"),
                      P(L5("Waagerechtes Maß zwischen zwei Punkten.", "Horizontal dimension between two points.",
                           "Cota horizontal entre dos puntos.", "Quota orizzontale tra due punti.", "Cote horizontale entre deux points."), DRAG),
                      kw(hz), False, False, "Horizontal (SH-268): waagerechtes Maß, Pfeile innen nach außen."))
    T.append(straight("vertical", "Vertical", L5("Vertikal", "Vertical", "Vertical", "Verticale", "Verticale"),
                      P(L5("Senkrechtes Maß zwischen zwei Punkten.", "Vertical dimension between two points.",
                           "Cota vertical entre dos puntos.", "Quota verticale tra due punti.", "Cote verticale entre deux points."), DRAG),
                      kw(vt), True, False, "Vertikal (SH-268): senkrechtes Maß, Text links der Linie (von rechts lesbar)."))
    T.append(aligned("aligned", "Aligned", L5("Ausgerichtet", "Aligned", "Alineada", "Allineata", "Alignée"),
                     P(L5("Maß parallel zur Strecke zwischen zwei Punkten.", "Dimension parallel to the line between two points.",
                          "Cota paralela al segmento entre dos puntos.", "Quota parallela al segmento tra due punti.",
                          "Cote parallèle au segment entre deux points."), DRAG),
                     kw(al), False, "Ausgerichtet (SH-268, Visio: Ausgerichtet gleich): Maßlinie parallel zur Strecke, Pfeile innen."))
    T.append(radial("radius", "Radius", L5("Radius", "Radius", "Radio", "Raggio", "Rayon"),
                    L5("Radiusmaß: Anfang auf den Mittelpunkt, Ende auf den Kreis.", "Radius dimension: begin on the centre, end on the circle.",
                       "Cota de radio: inicio en el centro, final en la circunferencia.", "Quota di raggio: inizio sul centro, fine sulla circonferenza.",
                       "Cote de rayon : début au centre, fin sur le cercle."),
                    kw(L5("Radius, Kreis, Bogen", "radius, circle, arc", "radio, círculo, arco", "raggio, cerchio, arco", "rayon, cercle, arc")),
                    False, False, "Radius (SH-268): vom Mittelpunkt (Anfang, Kreuz) zum Kreis (Ende, Pfeil), Text R..."))
    # the rest in the order of FEATURES.md
    for vertical in (False, True):
        T.append(series("baseline_vertical" if vertical else "baseline_horizontal",
                        "Vertical baseline" if vertical else "Horizontal baseline",
                        L5("Vertikale Grundlinie", "Vertical baseline", "Línea base vertical", "Linea di base verticale", "Ligne de base verticale")
                        if vertical else
                        L5("Horizontale Grundlinie", "Horizontal baseline", "Línea base horizontal", "Linea di base orizzontale", "Ligne de base horizontale"),
                        L5("Bezugsbemaßung: Maße von einer gemeinsamen Grundlinie zu bis zu fünf Punkten (gelbe Punkte); die Anzahl steht in den Shape-Daten.",
                           "Baseline dimensioning: dimensions from a common base line to up to five points (yellow handles); the number is in the shape data.",
                           "Acotación desde una línea base común hasta cinco puntos (puntos amarillos); el número está en los datos de la forma.",
                           "Quotatura da una linea di base comune fino a cinque punti (punti gialli); il numero è nei dati della forma.",
                           "Cotation depuis une ligne de base commune jusqu'à cinq points (poignées jaunes) ; le nombre est dans les données de la forme."),
                        kw(L5("Grundlinie, Bezugsbemaßung, Parallelbemaßung", "baseline, datum dimensioning, parallel dimensions",
                              "línea base, acotación en paralelo", "linea di base, quotatura in parallelo", "ligne de base, cotation en parallèle")),
                        vertical, True, "Grundlinie (SH-268, ISO 129-1 Parallelbemaßung): Gruppe, Ursprung am Rand, Punkte P1..P5,\n"
                                        "je Punkt eine Maßlinie eine Stufe weiter außen; die Werte sind Teile mit Feldern."))
    T.append(straight("horizontal_outside", "Horizontal outside",
                      L5("Horizontal außen", "Horizontal outside", "Horizontal exterior", "Orizzontale esterna", "Horizontale extérieure"),
                      P(L5("Waagerechtes Maß, Pfeile außen.", "Horizontal dimension with the arrows outside.", "Cota horizontal con flechas exteriores.",
                           "Quota orizzontale con frecce esterne.", "Cote horizontale avec flèches à l'extérieur."), DRAG),
                      kw(hz), False, True, "Horizontal außen (SH-268): Pfeile außerhalb der Hilfslinien nach innen."))
    T.append(straight("vertical_outside", "Vertical outside",
                      L5("Vertikal außen", "Vertical outside", "Vertical exterior", "Verticale esterna", "Verticale extérieure"),
                      P(L5("Senkrechtes Maß, Pfeile außen.", "Vertical dimension with the arrows outside.", "Cota vertical con flechas exteriores.",
                           "Quota verticale con frecce esterne.", "Cote verticale avec flèches à l'extérieur."), DRAG),
                      kw(vt), True, True, "Vertikal außen (SH-268): Pfeile außerhalb der Hilfslinien nach innen."))
    T.append(rotated("aligned_uneven", "Aligned uneven",
                     L5("Ungleich ausgerichtet", "Aligned uneven", "Alineada desigual", "Allineata disuguale", "Alignée inégale"),
                     P(L5("Maß in einer eigenen Richtung (Shape-Daten); die Hilfslinien sind ungleich lang.",
                          "Dimension in a direction of its own (shape data); the extension lines differ in length.",
                          "Cota en una dirección propia (datos de la forma); las líneas auxiliares tienen longitudes distintas.",
                          "Quota in una direzione propria (dati della forma); le linee di riferimento hanno lunghezze diverse.",
                          "Cote dans une direction propre (données de la forme) ; les lignes d'attache sont de longueurs différentes."), DRAG),
                     kw(al), False, "Ungleich ausgerichtet (SH-268, gedrehtes Maß): Richtung aus Prop.Direction, Wert = Abstand der\n"
                                    "Enden in dieser Richtung, Hilfslinien quer dazu von jedem Ende."))
    T.append(aligned("aligned_outside", "Aligned outside",
                     L5("Außen gleich ausgerichtet", "Aligned outside", "Alineada exterior", "Allineata esterna", "Alignée extérieure"),
                     P(L5("Maß parallel zur Strecke, Pfeile außen.", "Dimension parallel to the line, arrows outside.",
                          "Cota paralela al segmento, flechas exteriores.", "Quota parallela al segmento, frecce esterne.",
                          "Cote parallèle au segment, flèches à l'extérieur."), DRAG),
                     kw(al), True, "Außen gleich ausgerichtet (SH-268): wie Ausgerichtet, Pfeile außen."))
    T.append(rotated("aligned_uneven_outside", "Aligned uneven outside",
                     L5("Außen ungleich ausgerichtet", "Aligned uneven outside", "Alineada desigual exterior", "Allineata disuguale esterna",
                        "Alignée inégale extérieure"),
                     P(L5("Maß in einer eigenen Richtung, Pfeile außen.", "Dimension in a direction of its own, arrows outside.",
                          "Cota en una dirección propia, flechas exteriores.", "Quota in una direzione propria, frecce esterne.",
                          "Cote dans une direction propre, flèches à l'extérieur."), DRAG),
                     kw(al), True, "Außen ungleich ausgerichtet (SH-268): wie Ungleich ausgerichtet, Pfeile außen."))
    rad = kw(L5("Radius, Kreis, Bogen", "radius, circle, arc", "radio, círculo, arco", "raggio, cerchio, arco", "rayon, cercle, arc"))
    T.append(radial("radius_outside", "Radius outside",
                    L5("Radius außen", "Radius outside", "Radio exterior", "Raggio esterno", "Rayon extérieur"),
                    P(L5("Radiusmaß für kleine Bögen.", "Radius dimension for small arcs.", "Cota de radio para arcos pequeños.",
                         "Quota di raggio per archi piccoli.", "Cote de rayon pour petits arcs."), OUT),
                    rad, False, True, "Radius außen (SH-268): die Linie läuft über den Kreis hinaus, der Pfeil zeigt von außen auf ihn."))
    T.append(radial("arc_radius", "Arc radius",
                    L5("Bogenradius", "Arc radius", "Radio de arco", "Raggio dell'arco", "Rayon d'arc"),
                    L5("Radiusmaß mit dem Bogen, dessen Radius es angibt.", "Radius dimension with the arc whose radius it gives.",
                       "Cota de radio con el arco cuyo radio indica.", "Quota di raggio con l'arco di cui indica il raggio.",
                       "Cote de rayon avec l'arc dont elle donne le rayon."),
                    rad, False, False, "Bogenradius (SH-268): Radius mit dem Bogenstück (±25°) um das Ende.", arc=True))
    dia = kw(L5("Durchmesser, Kreis", "diameter, circle", "diámetro, círculo", "diametro, cerchio", "diamètre, cercle"))
    T.append(radial("diameter", "Diameter", L5("Durchmesser", "Diameter", "Diámetro", "Diametro", "Diamètre"),
                    L5("Durchmessermaß quer durch den Kreis.", "Diameter dimension across the circle.", "Cota de diámetro a través del círculo.",
                       "Quota di diametro attraverso il cerchio.", "Cote de diamètre à travers le cercle."),
                    dia, True, False, "Durchmesser (SH-268): quer durch den Kreis, Pfeile an beiden Enden, Text Ø... (⌀ fehlt in den Schriften)."))
    T.append(radial("diameter_outside", "Diameter outside",
                    L5("Durchmesser außen", "Diameter outside", "Diámetro exterior", "Diametro esterno", "Diamètre extérieur"),
                    P(L5("Durchmessermaß für kleine Kreise.", "Diameter dimension for small circles.", "Cota de diámetro para círculos pequeños.",
                         "Quota di diametro per cerchi piccoli.", "Cote de diamètre pour petits cercles."), OUT),
                    dia, True, True, "Durchmesser außen (SH-268): Pfeile außen, die Linie läuft über den Kreis hinaus."))
    ang = kw(L5("Winkel, Grad, Schenkel", "angle, degrees, leg", "ángulo, grados, lado", "angolo, gradi, lato", "angle, degrés, côté"))
    ang_p = L5("Winkelmaß: Anfang auf den Scheitel, Ende auf den ersten Schenkel, den gelben Punkt auf den zweiten.",
               "Angle dimension: begin on the vertex, end on the first leg, the yellow handle on the second.",
               "Cota angular: inicio en el vértice, final en el primer lado, el punto amarillo en el segundo.",
               "Quota angolare: inizio sul vertice, fine sul primo lato, il punto giallo sul secondo.",
               "Cote angulaire : début au sommet, fin sur le premier côté, la poignée jaune sur le second.")
    for file, nu, names, extra, equal, outside, center, com in [
        ("angle_center", "Angle from centre", L5("Winkel von Mitte", "Angle from centre", "Ángulo desde el centro", "Angolo dal centro",
                                                 "Angle depuis le centre"),
         L5("Der Scheitel ist als Mittelpunkt markiert.", "The vertex is marked as a centre.", "El vértice se marca como centro.",
            "Il vertice è segnato come centro.", "Le sommet est marqué comme centre."), True, False, True,
         "Winkel von Mitte (SH-268): gleich lange Schenkel, Mittelkreuz am Scheitel."),
        ("angle_even", "Angle even", L5("Winkel gleich", "Angle even", "Ángulo igual", "Angolo uguale", "Angle égal"),
         L5("Beide Schenkel gleich lang.", "Both legs of the same length.", "Ambos lados de la misma longitud.", "Entrambi i lati della stessa lunghezza.",
            "Les deux côtés de même longueur."), True, False, False, "Winkel gleich (SH-268): zweiter Schenkel so lang wie der erste."),
        ("angle_uneven", "Angle uneven", L5("Winkel ungleich", "Angle uneven", "Ángulo desigual", "Angolo disuguale", "Angle inégal"),
         L5("Der zweite Schenkel endet am gelben Punkt.", "The second leg ends at the yellow handle.", "El segundo lado termina en el punto amarillo.",
            "Il secondo lato termina al punto giallo.", "Le second côté se termine à la poignée jaune."), False, False, False,
         "Winkel ungleich (SH-268): Schenkel ungleich lang, Bogen mit Pfeilen innen."),
        ("angle_outside", "Angle outside", L5("Winkel außen", "Angle outside", "Ángulo exterior", "Angolo esterno", "Angle extérieur"),
         OUT, False, True, False, "Winkel außen (SH-268): der Bogen läuft über die Schenkel hinaus, Pfeile außen."),
    ]:
        T.append(angular(file, nu, names, P(ang_p, extra), ang, equal, outside, com, center=center))
    ordk = kw(L5("Ordinate, Koordinatenbemaßung, Ursprung", "ordinate, coordinate dimensioning, origin", "ordenada, acotación por coordenadas, origen",
                 "ordinata, quotatura per coordinate, origine", "ordonnée, cotation par coordonnées, origine"))
    for vertical in (False, True):
        T.append(ordinate("ordinate_vertical" if vertical else "ordinate_horizontal",
                          "Ordinate vertical" if vertical else "Ordinate horizontal",
                          L5("Ordinate vertikal", "Ordinate vertical", "Ordenada vertical", "Ordinata verticale", "Ordonnée verticale") if vertical else
                          L5("Ordinate horizontal", "Ordinate horizontal", "Ordenada horizontal", "Ordinata orizzontale", "Ordonnée horizontale"),
                          L5("Koordinatenmaß: Anfang auf den Ursprung, Ende auf den Punkt; der gelbe Punkt setzt die Bezugslinie.",
                             "Ordinate dimension: begin on the origin, end on the point; the yellow handle sets the leader.",
                             "Cota por coordenadas: inicio en el origen, final en el punto; el punto amarillo fija la línea de referencia.",
                             "Quota per coordinate: inizio sull'origine, fine sul punto; il punto giallo fissa la linea di riferimento.",
                             "Cote par coordonnées : début sur l'origine, fin sur le point ; la poignée jaune fixe la ligne de rappel."),
                          ordk, vertical, "Ordinate (SH-268, ISO 129-1 Koordinatenbemaßung): Abstand vom Ursprung in einer Achse."))
    for vertical in (False, True):
        T.append(series("ordinates_vertical" if vertical else "ordinates_horizontal",
                        "Ordinates vertical" if vertical else "Ordinates horizontal",
                        L5("Ordinaten vertikal", "Ordinates vertical", "Ordenadas verticales", "Ordinate verticali", "Ordonnées verticales") if vertical else
                        L5("Ordinaten horizontal", "Ordinates horizontal", "Ordenadas horizontales", "Ordinate orizzontali", "Ordonnées horizontales"),
                        L5("Koordinatenmaße in Reihe: bis zu fünf Punkte (gelbe Punkte) vom Ursprung am Rand; die Anzahl steht in den Shape-Daten.",
                           "Ordinate dimensions in a row: up to five points (yellow handles) from the origin at the edge; the number is in the shape data.",
                           "Cotas por coordenadas en serie: hasta cinco puntos (puntos amarillos) desde el origen; el número está en los datos de la forma.",
                           "Quote per coordinate in serie: fino a cinque punti (punti gialli) dall'origine; il numero è nei dati della forma.",
                           "Cotes par coordonnées en série : jusqu'à cinq points (poignées jaunes) depuis l'origine ; le nombre est dans les données."),
                        ordk, vertical, False, "Ordinaten (SH-268): Gruppe, Ursprung am Rand, je Punkt eine Bezugslinie und ein Wert (Teile)."))
    T.append(room_measure("room_measure", "Room measure",
                          L5("Raummaß", "Room measure", "Medida de habitación", "Misura del locale", "Cote de pièce"),
                          L5("Lichte Maße eines Raums: Breite und Tiefe als Maßlinien quer durch das Shape.",
                             "Inner size of a room: width and depth as dimension lines across the shape.",
                             "Medidas interiores de una habitación: anchura y profundidad como líneas de cota.",
                             "Misure interne di un locale: larghezza e profondità come linee di quota.",
                             "Dimensions intérieures d'une pièce : largeur et profondeur en lignes de cote."),
                          kw(L5("Raummaß, lichte Weite, Raumgröße", "room size, inner size", "medida interior, tamaño de habitación",
                                "misura interna, dimensione locale", "dimension intérieure, taille de pièce")),
                          "Raummaß (SH-268): Breite x Tiefe in der Mitte, zwei Maßlinien mit Pfeilen an den Rändern."))
    T.append(special_characters())
    return T


HEAD = {
    "stencil": "Dimensioning - Engineering",
    "file": "dimensions",
    "name": {"de": "Bemaßung - Technik", "en": "Dimensioning - Engineering", "es": "Acotación - Ingeniería",
             "it": "Quotatura - Ingegneria", "fr": "Cotation - Ingénierie"},
    "category": "extras",
    "quick": 4,
    "comment": "Bemaßung - Technik (SH-268, JD31): Maße nach ISO 129-1 und DIN 406, die ihren Wert aus der Lage ihrer\n"
               "Enden im Zeichnungsmaßstab zeigen.  „Gewichtetes Trapping“ (Visio-Name, Bedeutung unklar, FEATURES 4.13)\n"
               "ist nicht gebaut.  Erzeugt von make_dimensions.py.",
}

if __name__ == "__main__":
    write_stencil(FOLDER, GEN, HEAD, masters())

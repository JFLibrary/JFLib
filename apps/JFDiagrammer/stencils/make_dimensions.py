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

from plans_common import Master, write_stencil, LANGS, q, moveto, lineto, earcto, ellipse, seg, poly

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


def common(m, angle=False):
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
    m.props(props)
    acts = [{"name": "Terminator", "menu": TERM_MENU, "action": "0"}]
    for k in range(4):
        acts.append({"name": f"Terminator{k}", "action": f'SETF(GETREF(Prop.Terminator),"INDEX({k},Prop.Terminator.Format)")',
                     "checked": f"User.Term={k}", "flyout": True, "menu": {l: TERMS[l][k] for l in LANGS}})
    m.actions(acts)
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


def radial(file, name_u, names, prompts, keywords, diameter, outside, comment):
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
    m.geom(rows, nofill=True, comment="Maßlinie" + ("" if diameter else " und Mittelpunkt"))
    term_at(m, tips)
    return m


def angular(file, name_u, names, prompts, keywords, equal, outside, comment):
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
    m.geom(legs + arc, nofill=True, comment="Schenkel (Hilfslinien) und Maßbogen")
    # tangents at the arc's ends, pointing away from the angle (inside) or into it (outside)
    s = "1" if outside else "-1"
    tips = [("User.R", "0", "0", f"{s}*User.G"),
            ("User.R*COS(User.A)", "User.R*SIN(User.A)", f"{s}*User.G*SIN(User.A)", f"{s}*-User.G*COS(User.A)")]
    term_at(m, tips)
    return m


# ------------------------------------------------------------------------------- the list


def masters():
    T = []
    T.append(straight("horizontal", "Horizontal",
                      {"de": "Horizontal", "en": "Horizontal", "es": "Horizontal", "it": "Orizzontale", "fr": "Horizontale"},
                      {"de": "Waagerechtes Maß zwischen zwei Punkten. Den gelben Punkt ziehen, um die Maßlinie zu verschieben.",
                       "en": "Horizontal dimension between two points. Drag the yellow handle to move the dimension line.",
                       "es": "Cota horizontal entre dos puntos. Arrastre el punto amarillo para mover la línea de cota.",
                       "it": "Quota orizzontale tra due punti. Trascina il punto giallo per spostare la linea di quota.",
                       "fr": "Cote horizontale entre deux points. Faites glisser la poignée jaune pour déplacer la ligne de cote."},
                      kw({"de": "horizontal, waagerecht, Breite", "en": "horizontal, width", "es": "horizontal, anchura",
                          "it": "orizzontale, larghezza", "fr": "horizontale, largeur"}),
                      False, False, "Horizontal (SH-268): waagerechtes Maß innen, Pfeile innen nach außen."))
    T.append(straight("vertical", "Vertical",
                      {"de": "Vertikal", "en": "Vertical", "es": "Vertical", "it": "Verticale", "fr": "Verticale"},
                      {"de": "Senkrechtes Maß zwischen zwei Punkten. Den gelben Punkt ziehen, um die Maßlinie zu verschieben.",
                       "en": "Vertical dimension between two points. Drag the yellow handle to move the dimension line.",
                       "es": "Cota vertical entre dos puntos. Arrastre el punto amarillo para mover la línea de cota.",
                       "it": "Quota verticale tra due punti. Trascina il punto giallo per spostare la linea di quota.",
                       "fr": "Cote verticale entre deux points. Faites glisser la poignée jaune pour déplacer la ligne de cote."},
                      kw({"de": "vertikal, senkrecht, Höhe", "en": "vertical, height", "es": "vertical, altura",
                          "it": "verticale, altezza", "fr": "verticale, hauteur"}),
                      True, False, "Vertikal (SH-268): senkrechtes Maß innen, Text links der Linie (von rechts lesbar)."))
    T.append(aligned("aligned", "Aligned",
                     {"de": "Ausgerichtet", "en": "Aligned", "es": "Alineada", "it": "Allineata", "fr": "Alignée"},
                     {"de": "Maß parallel zur Strecke zwischen zwei Punkten. Den gelben Punkt ziehen, um die Maßlinie zu verschieben.",
                      "en": "Dimension parallel to the line between two points. Drag the yellow handle to move the dimension line.",
                      "es": "Cota paralela al segmento entre dos puntos. Arrastre el punto amarillo para mover la línea de cota.",
                      "it": "Quota parallela al segmento tra due punti. Trascina il punto giallo per spostare la linea di quota.",
                      "fr": "Cote parallèle au segment entre deux points. Faites glisser la poignée jaune pour déplacer la ligne de cote."},
                     kw({"de": "ausgerichtet, schräg, Länge", "en": "aligned, oblique, length", "es": "alineada, oblicua, longitud",
                         "it": "allineata, obliqua, lunghezza", "fr": "alignée, oblique, longueur"}),
                     False, "Ausgerichtet (SH-268): Maßlinie parallel zur gemessenen Strecke, Pfeile innen."))
    T.append(radial("radius", "Radius",
                    {"de": "Radius", "en": "Radius", "es": "Radio", "it": "Raggio", "fr": "Rayon"},
                    {"de": "Radiusmaß: Anfang auf den Mittelpunkt, Ende auf den Kreis.",
                     "en": "Radius dimension: begin on the centre, end on the circle.",
                     "es": "Cota de radio: inicio en el centro, final en la circunferencia.",
                     "it": "Quota di raggio: inizio sul centro, fine sulla circonferenza.",
                     "fr": "Cote de rayon : début au centre, fin sur le cercle."},
                    kw({"de": "Radius, Kreis, Bogen", "en": "radius, circle, arc", "es": "radio, círculo, arco",
                        "it": "raggio, cerchio, arco", "fr": "rayon, cercle, arc"}),
                    False, False, "Radius (SH-268): vom Mittelpunkt (Anfang, kleines Kreuz) zum Kreis (Ende, Pfeil), Text R..."))
    T.append(radial("diameter", "Diameter",
                    {"de": "Durchmesser", "en": "Diameter", "es": "Diámetro", "it": "Diametro", "fr": "Diamètre"},
                    {"de": "Durchmessermaß quer durch den Kreis.", "en": "Diameter dimension across the circle.",
                     "es": "Cota de diámetro a través del círculo.", "it": "Quota di diametro attraverso il cerchio.",
                     "fr": "Cote de diamètre à travers le cercle."},
                    kw({"de": "Durchmesser, Kreis", "en": "diameter, circle", "es": "diámetro, círculo", "it": "diametro, cerchio",
                        "fr": "diamètre, cercle"}),
                    True, False, "Durchmesser (SH-268): quer durch den Kreis, Pfeile an beiden Enden, Text Ø... (⌀ fehlt in den Schriften)"))
    T.append(angular("angle", "Angle",
                     {"de": "Winkel", "en": "Angle", "es": "Ángulo", "it": "Angolo", "fr": "Angle"},
                     {"de": "Winkelmaß: Anfang auf den Scheitel, Ende auf den ersten Schenkel, den gelben Punkt auf den zweiten.",
                      "en": "Angle dimension: begin on the vertex, end on the first leg, the yellow handle on the second.",
                      "es": "Cota angular: inicio en el vértice, final en el primer lado, el punto amarillo en el segundo.",
                      "it": "Quota angolare: inizio sul vertice, fine sul primo lato, il punto giallo sul secondo.",
                      "fr": "Cote angulaire : début au sommet, fin sur le premier côté, la poignée jaune sur le second."},
                     kw({"de": "Winkel, Grad, Schenkel", "en": "angle, degrees, leg", "es": "ángulo, grados, lado",
                         "it": "angolo, gradi, lato", "fr": "angle, degrés, côté"}),
                     False, False, "Winkel (SH-268): Schenkel ungleich lang, Bogen mit Pfeilen innen."))
    return T


HEAD = {
    "stencil": "Dimensioning - Engineering",
    "file": "dimensions",
    "name": {"de": "Bemaßung - Technik", "en": "Dimensioning - Engineering", "es": "Acotación - Ingeniería",
             "it": "Quotatura - Ingegneria", "fr": "Cotation - Ingénierie"},
    "category": "extras",
    "quick": 3,
    "comment": "Bemaßung - Technik (SH-268, JD31): Maße nach ISO 129-1 und DIN 406, die ihren Wert aus der Lage ihrer\n"
               "Enden im Zeichnungsmaßstab zeigen.  Erzeugt von make_dimensions.py.",
}

if __name__ == "__main__":
    write_stencil(FOLDER, GEN, HEAD, masters())

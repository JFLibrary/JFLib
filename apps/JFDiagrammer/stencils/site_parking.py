# site_parking.py -- (JD47) the masters of "Parkplätze und Straßen" (stencils/site_parking, SH-194) for make_site.py,
# and the road pieces that "Außen" (SH-164) shares.  Not a generator itself.
#
# Asphalt is the design's variant colour 7 (ASPHALT: slate in NetLab) as a tint without an outline, so
# pieces that meet run into each other; markings are white (the design's light colour) in their real width
# (LineWeight = 12 cm / User.S, broken lines 3 m dash, 6 m gap as in town, RMS).  Parking spaces after the
# EAR 05 (2.50 x 5.00 m); a row's number of spaces is shape data and follows dragging (SETATREF of Width:
# number x space width).  Roads are strips on their axis (KIND_WAY): a zebra crossing docks into a road
# and takes its width.

import math

from site_common import (Real, T, n, q, strip, finish_strip, opening, seg, MID_FILL, rect, moveto, lineto, length_row, metres,
                         KIND_WAY, ASPHALT, LIGHT, S_ROW, arcto, ellipse, poly, sized, PLANT, STONE)  # noqa: F401

TRAFFIC_KW = T("Verkehr, Straße, Parkplatz, Lageplan, Verkehrsplanung", "traffic, road, parking, site plan, traffic planning",
               "tráfico, calle, aparcamiento, plano de situación", "traffico, strada, parcheggio, planimetria",
               "circulation, route, parking, plan de masse")


def words(de, en, es, it, fr):
    return {l: w + ", " + TRAFFIC_KW[l] for l, w in zip(("de", "en", "es", "it", "fr"), (de, en, es, it, fr))}


COUNT = {"label": T("Stellplätze", "Spaces", "Plazas", "Posti", "Places"),
         "prompt": T("Anzahl der Stellplätze (1 bis 30); Ziehen an der Breite ändert sie", "Number of parking spaces (1 to 30); dragging the width changes it",
                     "Número de plazas (1 a 30); arrastrar la anchura lo cambia", "Numero di posti (da 1 a 30); trascinare la larghezza lo cambia",
                     "Nombre de places (1 à 30) ; tirer la largeur le modifie")}
SPACE_W = {"label": T("Stellplatzbreite", "Space width", "Anchura de plaza", "Larghezza del posto", "Largeur de place"),
           "prompt": T("Breite eines Stellplatzes", "Width of one parking space", "Anchura de una plaza", "Larghezza di un posto", "Largeur d'une place")}
SPACE_D = {"label": T("Stellplatztiefe", "Space depth", "Profundidad de plaza", "Profondità del posto", "Profondeur de place"),
           "prompt": T("Tiefe eines Stellplatzes", "Depth of one parking space", "Profundidad de una plaza", "Profondità di un posto",
                       "Profondeur d'une place")}
MAX_SPACES = 30


def parking_row(k):
    w, d = 2500, 5000
    count = 4
    m = Real(f"parking_row_{k}", f"Parking row {k}",
             T(f"Parkstreifen {k}", f"Parking row {k}", f"Fila de aparcamiento {k}", f"Fila di parcheggi {k}", f"Rangée de stationnement {k}"),
             T("Reihe von Stellplätzen senkrecht zur Fahrgasse (2,50 x 5,00 m); ziehen Sie die Breite oder setzen Sie die Anzahl in den Shape-Daten.",
               "Row of parking spaces at right angles to the aisle (2.50 x 5.00 m); drag the width or set the number in the shape data.",
               "Fila de plazas en batería (2,50 x 5,00 m); arrastre la anchura o fije el número en los datos de forma.",
               "Fila di posti a pettine (2,50 x 5,00 m); trascinare la larghezza o impostare il numero nei dati della forma.",
               "Rangée de places en bataille (2,50 x 5,00 m) ; tirez la largeur ou réglez le nombre dans les données de forme."),
             words("Parkplatz, Stellplätze, Parkstreifen, Senkrechtparken, Parkierung, EAR", "parking, parking spaces, parking row, perpendicular parking",
                   "aparcamiento, plazas, batería", "parcheggio, posti auto, pettine", "parking, places, stationnement en bataille"),
             f"Parkstreifen {k} (SH-194): Stellplätze senkrecht, Prop.Count 1 bis {MAX_SPACES} zu Prop.SpaceWidth x Prop.SpaceDepth;\n"
             "Width = Anzahl x Breite (Ziehen schickt per SETATREF die gerundete Anzahl in die Shape-Daten), Asphalt in der kräftigeren Füllung des Designs ohne\n"
             "Umriss, die Trennlinien und die hintere Linie weiß in echter Breite (12 cm); Einfahrt unten.", w * count, d, color=ASPHALT,
             paper=True)
    m.cells(Width=(f"SETATREF(Prop.Count,SETATREFEVAL(MAX(1,MIN({MAX_SPACES},ROUND((SETATREFEXPR()+0 m)/Prop.SpaceWidth,0)))))*Prop.SpaceWidth",
                   f"SETATREF(Prop.Count,SETATREFEVAL(MAX(1,MIN({MAX_SPACES},ROUND((SETATREFEXPR()+0 ft)/Prop.SpaceWidth,0)))))*Prop.SpaceWidth"),
            Height=("SETATREF(Prop.SpaceDepth,SETATREFEVAL(SETATREFEXPR()+0 m))", "SETATREF(Prop.SpaceDepth,SETATREFEVAL(SETATREFEXPR()+0 ft))"))
    m.cells(QuickStyleFillMatrix=MID_FILL)
    mark_capped(m)
    m.user_rows.append(("N", f"INT(MAX(1,MIN({MAX_SPACES},Prop.Count)))", None, f"Stellplätze 1 bis {MAX_SPACES}"))
    m.prop_rows += [{"name": "Count", "label": COUNT["label"], "prompt": COUNT["prompt"], "type": 2, "format": q("0"), "value": str(count)},
                    length_row("SpaceWidth", SPACE_W["label"], SPACE_W["prompt"], w),
                    length_row("SpaceDepth", SPACE_D["label"], SPACE_D["prompt"], d)]
    m.geom(rect("0", "0", "Width", "Height"), noline=True, comment="Asphalt")
    rows = seg("0", "Height", "Width", "Height")
    for i in range(MAX_SPACES + 1):
        x = "0" if i == 0 else f"Width*MIN({i},User.N)/User.N"
        rows += seg(x, "0", x, "Height")
    m.geom(rows, nofill=True, comment="Markierung: hintere Linie und die Trennlinien (die über User.N liegen auf der letzten)")
    return m


def parking_space(k):
    w, d = 2500, 5000
    m = Real(f"parking_space_{k}", f"Parking space {k}",
             T(f"Stellplatz {k}", f"Parking space {k}", f"Plaza de aparcamiento {k}", f"Posto auto {k}", f"Place de stationnement {k}"),
             T("Einzelner Stellplatz (2,50 x 5,00 m) mit seiner Markierung; Breite und Tiefe in den Shape-Daten.",
               "Single parking space (2.50 x 5.00 m) with its marking; width and depth in the shape data.",
               "Plaza de aparcamiento (2,50 x 5,00 m) con su marca; anchura y profundidad en los datos de forma.",
               "Posto auto (2,50 x 5,00 m) con la segnaletica; larghezza e profondità nei dati della forma.",
               "Place de stationnement (2,50 x 5,00 m) avec son marquage ; largeur et profondeur dans les données de forme."),
             words("Stellplatz, Parkplatz, Parkfläche, Markierung", "parking space, parking bay, stall, marking", "plaza, aparcamiento, marca",
                   "posto auto, stallo, segnaletica", "place, emplacement, marquage"),
             f"Stellplatz {k} (SH-194): 2,50 x 5,00 m, Asphalt in der kräftigeren Füllung des Designs, Markierung links, hinten und rechts weiß in echter Breite.",
             w, d, size=("Width", "Depth"), color=ASPHALT, paper=True)
    m.cells(QuickStyleFillMatrix=MID_FILL)
    mark_capped(m)
    m.geom(rect("0", "0", "Width", "Height"), noline=True, comment="Asphalt")
    m.geom([moveto("0", "0"), lineto("0", "Height"), lineto("Width", "Height"), lineto("Width", "0")], nofill=True, comment="Markierung")
    return m


def junction_area():
    w = 6500
    m = Real("junction_area", "Junction area",
             T("Schnittpunkt", "Junction area", "Zona de intersección", "Area di incrocio", "Zone de carrefour"),
             T("Asphaltfläche ohne Markierung, wo Straßen zusammentreffen; Länge und Breite in den Shape-Daten.",
               "Asphalt area without markings where roads meet; length and width in the shape data.",
               "Superficie de asfalto sin marcas donde se encuentran las calles; longitud y anchura en los datos de forma.",
               "Superficie d'asfalto senza segnaletica dove le strade si incontrano; lunghezza e larghezza nei dati della forma.",
               "Surface d'enrobé sans marquage où les routes se rejoignent ; longueur et largeur dans les données de forme."),
             words("Kreuzung, Einmündung, Knotenpunkt, Asphalt, Fahrbahn", "intersection, junction, crossing, asphalt, carriageway",
                   "cruce, intersección, asfalto", "incrocio, intersezione, asfalto", "carrefour, intersection, enrobé"),
             "Schnittpunkt (SH-194; SH-164): Asphaltfläche 6,50 x 6,50 m ohne Umriss, so breit wie die Gerade Straße; Straßen, die\n"
             "daran enden, laufen in sie hinein.", w, w, size=("Length", "AreaWidth"), color=ASPHALT)
    m.cells(QuickStyleFillMatrix=MID_FILL)
    m.geom(rect("0", "0", "Width", "Height"), noline=True, comment="Asphalt")
    return m


# ------------------------------------------------------------------------------- roads

DASHES = 60   # broken centre line: dashes drawn at most (540 m of road)


def straight_road():
    m = strip("straight_road", "Straight road", T("Gerade Straße", "Straight road", "Calle recta", "Strada diritta", "Route droite"),
              T("Straße auf ihrer Achse mit unterbrochener Leitlinie: ziehen Sie die Enden, die Breite steht in den Shape-Daten; ein Zebrastreifen rastet ein.",
                "Road on its axis with a broken centre line: drag its ends, the width is in the shape data; a zebra crossing snaps in.",
                "Calle sobre su eje con línea discontinua: arrastre los extremos, la anchura está en los datos de forma; un paso de cebra encaja.",
                "Strada sul suo asse con linea tratteggiata: trascinarne le estremità, la larghezza è nei dati della forma; le strisce pedonali si inseriscono.",
                "Route sur son axe avec ligne discontinue : faites glisser ses extrémités, la largeur est dans les données de forme ; un passage piéton s'insère."),
              words("Straße, Fahrbahn, Leitlinie, Gemeindestraße, Erschließung", "road, street, carriageway, centre line, access road",
                    "calle, carretera, calzada, línea central", "strada, carreggiata, linea di mezzeria", "route, rue, chaussée, ligne médiane"),
              "Gerade Straße (SH-194; SH-164 „Straßen“): Streifen der Wege (KIND_WAY), 6,50 m breit, Asphalt in der kräftigeren Füllung des Designs ohne Umriss,\n"
              f"Leitlinie in der Mitte weiß 12 cm, 3 m Strich, 6 m Lücke (bis {DASHES} Striche, 540 m).", 6500, 30000, KIND_WAY, ASPHALT,
              wprompt=T("Breite der Fahrbahn", "Width of the carriageway", "Anchura de la calzada", "Larghezza della carreggiata",
                        "Largeur de la chaussée"), fill=MID_FILL)
    m.cells(LineColor=LIGHT, LineWeight="User.MW/User.S", LineCap="1", LinePattern="1")
    finish_strip(m, user=[("MW", "MIN(120 mm,Height*0.05)", "MIN(4.72441 in,Height*0.05)",
                           "Breite der Leitlinie: 12 cm, höchstens 5 % der Fahrbahnbreite")])
    m.geom(rect("0", "0", "Width", "Height"), noline=True, comment="Fahrbahn")
    rows = []
    for i in range(DASHES):
        a, b = 3000 + 9000 * i, 6000 + 9000 * i
        rows += [moveto(f"MIN(Width,{a} mm)", "Height*0.5"), lineto(f"MIN(Width,{b} mm)", "Height*0.5")]
    m.geom(rows, nofill=True, comment="Leitlinie: 3 m Strich, 6 m Lücke; was über das Ende reicht, hat die Länge 0")
    return m


STRIPES = 15


def zebra_crossing():
    m = opening("zebra_crossing", "Zebra crossing", T("Zebrastreifen", "Zebra crossing", "Paso de cebra", "Strisce pedonali", "Passage piéton"),
                T("Fußgängerüberweg (4 m breit): rastet in eine Straße ein und nimmt ihre Breite an.",
                  "Pedestrian crossing (4 m wide): snaps into a road and takes its width.",
                  "Paso de peatones (4 m de ancho): encaja en una calle y toma su anchura.",
                  "Attraversamento pedonale (4 m di larghezza): si inserisce in una strada e ne assume la larghezza.",
                  "Passage pour piétons (4 m de large) : s'insère dans une route et en prend la largeur."),
                words("Zebrastreifen, Fußgängerüberweg, Überweg, Querung, Fußgänger", "zebra crossing, pedestrian crossing, crosswalk, crossing",
                      "paso de cebra, paso de peatones", "strisce pedonali, attraversamento", "passage piéton, passage clouté"),
                "Zebrastreifen (SH-194): 1D längs in der Straße (User.JFD_Opening 3, Art der Wege), 4,00 m; Height = Breite der Straße\n"
                f"nach dem Einrasten.  Weiße Streifen 50 cm breit mit 50 cm Lücke quer über die Fahrbahn, mittig (bis {STRIPES}).",
                4000, KIND_WAY, 3, 6500, ASPHALT)
    m.user(m.open_user + [("N", f"MAX(1,MIN({STRIPES},INT((Height+500 mm)/(1000 mm))))", None, "Streifen, die auf die Fahrbahn passen"),
                          ("O", "(Height-User.N*1000 mm+500 mm)*0.5", None, "Abstand des ersten Streifens vom Rand")])
    m.cells(FillForegnd=LIGHT, FillBkgnd=LIGHT, FillPattern="1")
    for k in range(STRIPES):
        y0 = f"User.O+{k * 1000} mm" if k else "User.O"
        m.geom(rect("0", y0, "Width", f"User.O+{k * 1000 + 500} mm"), noline=True, noshow=f"User.N<{k + 1}",
               comment="Streifen" if k == 0 else None)
    return m


# =============================================================================== (JD47) the rest of SH-194
#
# - Markings of these masters are white in real width as above, but at most 5 % of the shape's smaller side
#   (User.MW, LineWeight = User.MW/User.S), curbs 15 cm but at most a share of the shape (User.K): a master
#   dropped on a page of 1:1 (outside Visio's range of eight instance::place keeps its paper size, the
#   lengths in the formulas stay) keeps them inside its box.
# - Islands (median, end, parking and traffic island) are a curb ring (the outline and a hole 15 cm inside)
#   and the surface inside it with a joint, as the ponds' shore; green islands PLANT, paved ones and curbs
#   STONE.  A tree is marked by its tree pit (a hole) with the trunk in it; the crown comes from Pflanzen.

def mark_capped(m, ref="MIN(Width,Height)"):
    """white markings of 12 cm in real width, at most 5 % of ref (User.MW)"""
    m.user_rows.append(("MW", f"MIN(120 mm,{ref}*0.05)", f"MIN(4.72441 in,{ref}*0.05)",
                        "Breite der Markierungen: 12 cm, höchstens 5 % der kleineren Seite"))
    m.cells(LineColor=LIGHT, LineWeight="User.MW/User.S", LineCap="1", LinePattern="1")


def curb_row(share=0.1, ref="MIN(Width,Height)"):
    return ("K", f"MIN(150 mm,{ref}*{n(share)})", f"MIN(5.90551 in,{ref}*{n(share)})",
            f"Bordstein 15 cm breit, höchstens {n(share * 100)} % der kleineren Seite")


def _p(base, t, op="+"):
    """the formula base op t; t "0" leaves base, a compound t is put in brackets after a minus"""
    if t == "0":
        return base
    if op == "-" and any(c in t for c in "+-") and not (t.startswith("(") and t.endswith(")")):
        t = f"({t})"
    if base == "0":
        return t if op == "+" else f"-{t}"
    return f"{base}{op}{t}"


def ring(m, outline, what):
    """an island: the curb as a ring (the outline at 0 and at User.K, a hole) and the surface inside with a joint"""
    m.area(outline("0"), comment="Bordstein außen")
    m.area(outline("User.K"), comment="Bordstein innen (Loch)")
    m.area(outline("(User.K+User.J)"), comment=what)


def tree_rows(ref):
    return [("RB", f"MIN(700 mm,{ref}*0.3)", f"MIN(27.55906 in,{ref}*0.3)", "Baumscheibe Ø 1,40 m, höchstens 60 % der Breite"),
            ("RT", f"MIN(200 mm,{ref}*0.08)", f"MIN(7.87402 in,{ref}*0.08)", "Stamm Ø 40 cm")]


def tree_pit(m, cx, cy, first=True, noshow=None):
    """a tree's place: the tree pit as a hole in the surface, the trunk in it"""
    m.area([ellipse(cx, cy, "User.RB", "User.RB")], comment="Baumscheibe (Loch)" if first else None, noshow=noshow)
    m.area([ellipse(cx, cy, "User.RT", "User.RT")], comment="Stamm" if first else None, noshow=noshow)


def dashes_x(y, x_max, k, start=3000):
    """a broken line along x at y from 0 (3 m dash, 6 m gap), cut at x_max"""
    rows = []
    for i in range(k):
        a, b = start + 9000 * i, start + 3000 + 9000 * i
        rows += [moveto(f"MIN({x_max},{a} mm)", y), lineto(f"MIN({x_max},{b} mm)", y)]
    return rows


def dashes_y(x, y_lim, k, down=False):
    """a broken line along y at x: from 0 upwards cut at y_lim, or (down) from Height downwards cut at y_lim"""
    rows = []
    for i in range(k):
        a, b = 3000 + 9000 * i, 6000 + 9000 * i
        if down:
            rows += [moveto(x, f"MAX({y_lim},Height-{a} mm)"), lineto(x, f"MAX({y_lim},Height-{b} mm)")]
        else:
            rows += [moveto(x, f"MIN({y_lim},{a} mm)"), lineto(x, f"MIN({y_lim},{b} mm)")]
    return rows


# ------------------------------------------------------------------------------- radial parking rows

RADIUS_P = {"label": T("Innenradius", "Inner radius", "Radio interior", "Raggio interno", "Rayon intérieur"),
            "prompt": T("Radius des inneren Bogens; dort ist jeder Stellplatz so breit wie angegeben",
                        "Radius of the inner arc; there every space is as wide as given",
                        "Radio del arco interior; allí cada plaza tiene la anchura indicada",
                        "Raggio dell'arco interno; lì ogni posto ha la larghezza indicata",
                        "Rayon de l'arc intérieur ; là chaque place a la largeur indiquée")}
RADIAL = {1: (8, 15000), 2: (6, 10000)}


def radial_parking_row(k):
    w, d = 2500, 5000
    count, ri = RADIAL[k]
    t = w / ri
    p = count * t / 2
    ro = ri + d
    out = k == 1
    m = Real(f"radial_parking_row_{k}", f"Radial parking row {k}",
             T(f"Parkstreifen radial {k}", f"Radial parking row {k}", f"Fila de aparcamiento radial {k}", f"Fila di parcheggi radiale {k}",
               f"Rangée de stationnement radiale {k}"),
             T("Stellplätze strahlenförmig " + ("außen an einem Bogen, Einfahrt am inneren Bogen" if out else "innen in einem Bogen, Einfahrt am äußeren Bogen")
               + " (2,50 x 5,00 m); Anzahl und Innenradius in den Shape-Daten, Ziehen an der Breite ändert die Anzahl.",
               "Parking spaces radiating " + ("outwards from an arc, entry on the inner arc" if out else "inside an arc, entry on the outer arc")
               + " (2.50 x 5.00 m); number and inner radius in the shape data, dragging the width changes the number.",
               "Plazas en abanico " + ("por fuera de un arco, entrada por el arco interior" if out else "por dentro de un arco, entrada por el arco exterior")
               + " (2,50 x 5,00 m); número y radio interior en los datos de forma, arrastrar la anchura cambia el número.",
               "Posti a raggiera " + ("all'esterno di un arco, ingresso sull'arco interno" if out else "all'interno di un arco, ingresso sull'arco esterno")
               + " (2,50 x 5,00 m); numero e raggio interno nei dati della forma, trascinare la larghezza cambia il numero.",
               "Places en éventail " + ("à l'extérieur d'un arc, entrée sur l'arc intérieur" if out else "à l'intérieur d'un arc, entrée sur l'arc extérieur")
               + " (2,50 x 5,00 m) ; nombre et rayon intérieur dans les données de forme, tirer la largeur modifie le nombre."),
             words("Parkplatz, Stellplätze, Parkstreifen, Bogen, radial, EAR", "parking, parking spaces, radial parking, arc, curved row",
                   "aparcamiento, plazas, abanico, arco", "parcheggio, posti auto, raggiera, arco", "parking, places, éventail, arc"),
             f"Parkstreifen radial {k} (SH-194; Deutung: Stellplätze " + ("außen am Bogen, Einfahrt am inneren" if out else "innen im Bogen, Einfahrt am äußeren")
             + " Bogen): Stellplätze 2,50 x 5,00 m (EAR 05)\n"
             f"strahlenförmig um einen Mittelpunkt {'unter' if out else 'über'} dem Shape, am inneren Bogen (Prop.Radius, {n(ri / 1000).replace('.', ',')} m) je "
             f"Prop.SpaceWidth breit, Prop.Count 1 bis {MAX_SPACES}\n"
             "(höchstens ein Halbkreis); Width schickt per SETATREF die Anzahl, Height die Stellplatztiefe in die Shape-Daten.  Asphalt in der\n"
             "kräftigeren Füllung des Designs ohne Umriss, Trennlinien und hintere Linie weiß in echter Breite; Einfahrt unten.",
             2 * ro * math.sin(p), ro - ri * math.cos(p), color=ASPHALT, paper=True)
    m.cells(QuickStyleFillMatrix=MID_FILL)
    mark_capped(m)
    inv = "MAX(1,MIN(User.M,ROUND(2*ASIN(MIN(1,(SETATREFEXPR()+0 m)/(2*User.Ro)))/User.T,0)))"
    sag = "Prop.Radius*(1-COS(User.P))"
    m.cells(Width=f"2*User.Ro*SIN(MAX(1,MIN(User.M,INT(SETATREF(Prop.Count,SETATREFEVAL({inv})))))*User.T*0.5)",
            Height=(f"SETATREF(Prop.SpaceDepth,SETATREFEVAL(MAX((SETATREFEXPR()+0 m)*0.5,(SETATREFEXPR()+0 m)-{sag})+0 m))+{sag}",
                    f"SETATREF(Prop.SpaceDepth,SETATREFEVAL(MAX((SETATREFEXPR()+0 ft)*0.5,(SETATREFEXPR()+0 ft)-{sag})+0 ft))+{sag}"))
    m.user_rows += [("T", "Prop.SpaceWidth/Prop.Radius", None, "Winkel eines Stellplatzes am inneren Bogen (Bogenmaß)"),
                    ("M", f"MAX(1,MIN({MAX_SPACES},INT(PI()/User.T)))", None, f"höchstens ein Halbkreis und {MAX_SPACES} Stellplätze"),
                    ("N", "MAX(1,MIN(User.M,INT(Prop.Count)))", None, "Stellplätze"),
                    ("P", "User.N*User.T*0.5", None, "halber Öffnungswinkel"),
                    ("Ro", "Prop.Radius+Prop.SpaceDepth", None, "Außenradius"),
                    ("Cy", "-Prop.Radius*COS(User.P)" if out else "Height+Prop.Radius*COS(User.P)", None,
                     f"Mittelpunkt des Bogens ({'unter' if out else 'über'} dem Shape)")]
    m.prop_rows += [{"name": "Count", "label": COUNT["label"], "prompt": COUNT["prompt"], "type": 2, "format": q("0"), "value": str(count)},
                    length_row("SpaceWidth", SPACE_W["label"], SPACE_W["prompt"], w),
                    length_row("SpaceDepth", SPACE_D["label"], SPACE_D["prompt"], d),
                    length_row("Radius", RADIUS_P["label"], RADIUS_P["prompt"], ri)]

    def pt(a, r):
        return f"Width*0.5+{r}*SIN({a})", f"User.Cy{'+' if out else '-'}{r}*COS({a})"
    ri_, ro_ = "Prop.Radius", "User.Ro"
    il, ir, orr, ol = pt("-User.P", ri_), pt("User.P", ri_), pt("User.P", ro_), pt("-User.P", ro_)
    a_in = ("-" if out else "") + "Prop.Radius*(1-COS(User.P))"
    a_out = ("" if out else "-") + "User.Ro*(1-COS(User.P))"
    m.geom([moveto(*il), arcto(*ir, a_in), lineto(*orr), arcto(*ol, a_out), lineto(*il)], noline=True, comment="Asphalt")
    rows = [moveto(*ol), arcto(*orr, "-User.Ro*(1-COS(User.P))")] if out else [moveto(*il), arcto(*ir, "Prop.Radius*(1-COS(User.P))")]
    for i in range(MAX_SPACES + 1):
        a = "-User.P" if i == 0 else f"-User.P+MIN({i},User.N)*User.T"
        rows += [moveto(*pt(a, ri_)), lineto(*pt(a, ro_))]
    m.geom(rows, nofill=True, comment="Markierung: hintere Linie und die Trennlinien (die über User.N liegen auf der letzten)")
    return m


# ------------------------------------------------------------------------------- parking bays

BAY_L = {"label": T("Stellplatzlänge", "Space length", "Longitud de plaza", "Lunghezza del posto", "Longueur de place"),
         "prompt": T("Länge eines Stellplatzes am Bord (ohne die Schrägen)", "Length of one space along the curb (without the tapers)",
                     "Longitud de una plaza junto al bordillo (sin los chaflanes)", "Lunghezza di un posto lungo il cordolo (senza gli smussi)",
                     "Longueur d'une place le long de la bordure (sans les biais)")}
BAY_D = {"label": T("Tiefe", "Depth", "Profundidad", "Profondità", "Profondeur"),
         "prompt": T("Tiefe der Bucht von der Fahrbahn bis zum Bord", "Depth of the bay from the carriageway to the curb",
                     "Profundidad de la bahía desde la calzada hasta el bordillo", "Profondità della piazzola dalla carreggiata al cordolo",
                     "Profondeur de l'encoche de la chaussée à la bordure")}


def parking_bay(k):
    d, l = 2000, 5700
    count = {1: 1, 2: 2}[k]
    one = k == 1
    m = Real(f"parking_bay_{k}", f"Parking bay {k}",
             T(f"Parkbucht {k}", f"Parking bay {k}", f"Bahía de aparcamiento {k}", f"Piazzola di parcheggio {k}", f"Encoche de stationnement {k}"),
             T("Parkbucht am Fahrbahnrand für " + ("ein Fahrzeug" if one else "mehrere Fahrzeuge hintereinander")
               + " (Längsparken 2,00 x 5,70 m), die Enden 45° angeschrägt; " + ("Länge und Tiefe" if one else "Anzahl, Länge und Tiefe")
               + " in den Shape-Daten" + ("." if one else ", Ziehen an der Breite ändert die Anzahl."),
               "Lay-by parking bay at the kerb for " + ("one vehicle" if one else "several vehicles in a line")
               + " (parallel parking 2.00 x 5.70 m), its ends tapered at 45°; " + ("length and depth" if one else "number, length and depth")
               + " in the shape data" + ("." if one else ", dragging the width changes the number."),
               "Bahía de aparcamiento junto a la calzada para " + ("un vehículo" if one else "varios vehículos en fila")
               + " (aparcamiento en línea 2,00 x 5,70 m), extremos en chaflán a 45°; " + ("longitud y profundidad" if one else "número, longitud y profundidad")
               + " en los datos de forma" + ("." if one else ", arrastrar la anchura cambia el número."),
               "Piazzola di parcheggio a bordo carreggiata per " + ("un veicolo" if one else "più veicoli in fila")
               + " (sosta in linea 2,00 x 5,70 m), estremità smussate a 45°; " + ("lunghezza e profondità" if one else "numero, lunghezza e profondità")
               + " nei dati della forma" + ("." if one else ", trascinare la larghezza cambia il numero."),
               "Encoche de stationnement en bord de chaussée pour " + ("un véhicule" if one else "plusieurs véhicules à la file")
               + " (stationnement longitudinal 2,00 x 5,70 m), extrémités biaisées à 45° ; " + ("longueur et profondeur" if one else "nombre, longueur et profondeur")
               + " dans les données de forme" + ("." if one else " ; tirer la largeur modifie le nombre.")),
             words("Parkbucht, Längsparken, Parallelparken, Parkstreifen, Fahrbahnrand", "parking bay, lay-by, parallel parking, kerbside parking",
                   "bahía de aparcamiento, aparcamiento en línea, cordón", "piazzola, sosta in linea, parcheggio parallelo",
                   "encoche, stationnement longitudinal, créneau"),
             f"Parkbucht {k} (SH-194" + ("" if one else "; Deutung: Bucht für mehrere Fahrzeuge, Prop.Count 1 bis 30, zwei voreingestellt")
             + "): Längsparken 2,00 x 5,70 m (EAR 05),\n"
             "die Enden zur Fahrbahn hin unter 45° angeschrägt (Schräge = Tiefe); Width = " + ("Länge" if one else "Anzahl x Länge")
             + " + 2 x Tiefe (SETATREF), Height = Prop.Depth.\n"
             "Asphalt in der kräftigeren Füllung des Designs ohne Umriss, die Stellplatzgrenzen quer weiß in echter Breite; Bord oben, Fahrbahn unten.",
             count * l + 2 * d, d, color=ASPHALT, paper=True)
    m.cells(QuickStyleFillMatrix=MID_FILL)
    mark_capped(m)
    if one:
        m.cells(Width=("SETATREF(Prop.Length,SETATREFEVAL(MAX((SETATREFEXPR()+0 m)*0.2,(SETATREFEXPR()+0 m)-Height*2)+0 m))+Height*2",
                       "SETATREF(Prop.Length,SETATREFEVAL(MAX((SETATREFEXPR()+0 ft)*0.2,(SETATREFEXPR()+0 ft)-Height*2)+0 ft))+Height*2"))
        m.prop_rows.append(length_row("Length", BAY_L["label"], BAY_L["prompt"], l))
        xs = ["Height", "Width-Height"]
    else:
        m.cells(Width=f"SETATREF(Prop.Count,SETATREFEVAL(MAX(1,MIN({MAX_SPACES},ROUND(((SETATREFEXPR()+0 m)-Height*2)/Prop.SpaceLength,0)))))"
                      "*Prop.SpaceLength+Height*2")
        m.user_rows.append(("N", f"INT(MAX(1,MIN({MAX_SPACES},Prop.Count)))", None, f"Stellplätze 1 bis {MAX_SPACES}"))
        m.prop_rows += [{"name": "Count", "label": COUNT["label"], "prompt": COUNT["prompt"], "type": 2, "format": q("0"), "value": str(count)},
                        length_row("SpaceLength", BAY_L["label"], BAY_L["prompt"], l)]
        xs = ["Height" if i == 0 else f"Height+(Width-Height*2)*MIN({i},User.N)/User.N" for i in range(MAX_SPACES + 1)]
    m.cells(Height=sized("Depth"))
    m.prop_rows.append(length_row("Depth", BAY_D["label"], BAY_D["prompt"], d))
    m.geom(poly([("0", "0"), ("Width", "0"), ("Width-Height", "Height"), ("Height", "Height")]), noline=True, comment="Asphalt mit den Schrägen")
    m.geom(sum((seg(x, "0", x, "Height") for x in xs), []), nofill=True,
           comment="Markierung: Stellplatzgrenzen" + ("" if one else " (die über User.N liegen auf der letzten)"))
    return m


# ------------------------------------------------------------------------------- islands

ISLAND_KW = ("Insel, Bordstein, Pflanzfläche, Parkplatz, Grünfläche", "island, curb, planting, car park, green", "isleta, bordillo, zona verde",
             "isola, cordolo, aiuola", "îlot, bordure, espace vert")

SPACING_T = {"label": T("Baumabstand", "Tree spacing", "Distancia entre árboles", "Distanza tra gli alberi", "Espacement des arbres"),
             "prompt": T("Abstand der Bäume (sie verteilen sich gleichmäßig über die Länge)", "Distance between the trees (they spread evenly over the length)",
                         "Distancia entre los árboles (se reparten por igual a lo largo)",
                         "Distanza tra gli alberi (si distribuiscono uniformemente sulla lunghezza)",
                         "Distance entre les arbres (ils se répartissent régulièrement sur la longueur)")}
TREES = 12


def median_island(k):
    w, h = (10000, 2000) if k == 1 else (15000, 2000)
    trees = k == 2
    m = Real(f"median_island_{k}", f"Median island {k}",
             T(f"Grünstreifen {k}", f"Median island {k}", f"Mediana {k}", f"Aiuola spartitraffico {k}", f"Terre-plein {k}"),
             T("Grünstreifen mit Bordstein zwischen zwei Reihen von Stellplätzen" + (", mit Baumscheiben in gleichem Abstand" if trees else "")
               + "; Länge und Breite" + (" und Baumabstand" if trees else "") + " in den Shape-Daten.",
               "Green median with a curb between two rows of parking spaces" + (", with tree pits at even spacing" if trees else "")
               + "; length and width" + (" and tree spacing" if trees else "") + " in the shape data.",
               "Mediana verde con bordillo entre dos filas de plazas" + (", con alcorques a distancias iguales" if trees else "")
               + "; longitud y anchura" + (" y distancia entre árboles" if trees else "") + " en los datos de forma.",
               "Aiuola con cordolo tra due file di posti auto" + (", con formelle per alberi a distanza regolare" if trees else "")
               + "; lunghezza e larghezza" + (" e distanza tra gli alberi" if trees else "") + " nei dati della forma.",
               "Terre-plein vert bordé entre deux rangées de places" + (", avec fosses d'arbres régulièrement espacées" if trees else "")
               + " ; longueur et largeur" + (" et espacement des arbres" if trees else "") + " dans les données de forme."),
             words(*(f"Grünstreifen, Mittelstreifen{', Baumscheibe, Baum' if trees else ''}, " + ISLAND_KW[0],
                     f"median, green strip{', tree pit, tree' if trees else ''}, " + ISLAND_KW[1],
                     f"mediana, franja verde{', alcorque' if trees else ''}, " + ISLAND_KW[2],
                     f"spartitraffico, aiuola{', formella' if trees else ''}, " + ISLAND_KW[3],
                     "terre-plein, bande verte" + (", fosse d'arbre" if trees else "") + ", " + ISLAND_KW[4])),
             f"Grünstreifen {k} (SH-194" + ("; Deutung: mit Baumscheiben" if trees else "") + f"): {n(w / 1000).replace('.', ',')} x 2,00 m, Bordstein 15 cm als "
             "Ring (Umriss und Loch), darin die Grünfläche mit Fuge" + (";\nBäume alle Prop.Spacing (7,50 m, drei Stellplätze), gleichmäßig "
                                                                       f"verteilt, höchstens {TREES}: Baumscheibe Ø 1,40 m als Loch, darin der Stamm Ø 40 cm."
                                                                       if trees else "."),
             w, h, size=("Length", "AreaWidth"), color=PLANT, cap=0.02)
    m.user_rows.append(curb_row())
    if trees:
        m.user_rows += [("NT", f"MAX(1,MIN({TREES},ROUND(Width/Prop.Spacing,0)))", None, f"Bäume 1 bis {TREES}")] + tree_rows("Height")
        m.prop_rows.append(length_row("Spacing", SPACING_T["label"], SPACING_T["prompt"], 7500))
    ring(m, lambda t: rect(t, t, _p("Width", t, "-"), _p("Height", t, "-")), "Grünfläche")
    if trees:
        for i in range(TREES):
            tree_pit(m, f"Width*{n(i + 0.5)}/User.NT", "Height*0.5", first=i == 0, noshow=None if i == 0 else f"User.NT<{i + 1}")
    return m


def end_island(k):
    w, h = 2500, 5000
    rnd = k == 1
    m = Real(f"end_island_{k}", f"End island {k}",
             T(f"Endinsel {k}", f"End island {k}", f"Isleta de cabecera {k}", f"Isola di testata {k}", f"Îlot d'extrémité {k}"),
             T("Grüne Insel mit Bordstein am Ende einer Stellplatzreihe, zur Fahrgasse hin " + ("halbrund" if rnd else "abgeschrägt")
               + " (2,50 x 5,00 m); Breite und Tiefe in den Shape-Daten.",
               "Green island with a curb at the end of a row of spaces, " + ("rounded" if rnd else "chamfered")
               + " towards the aisle (2.50 x 5.00 m); width and depth in the shape data.",
               "Isleta verde con bordillo al final de una fila de plazas, " + ("redondeada" if rnd else "achaflanada")
               + " hacia el pasillo (2,50 x 5,00 m); anchura y profundidad en los datos de forma.",
               "Isola verde con cordolo alla fine di una fila di posti, " + ("arrotondata" if rnd else "smussata")
               + " verso la corsia (2,50 x 5,00 m); larghezza e profondità nei dati della forma.",
               "Îlot vert bordé au bout d'une rangée de places, " + ("arrondi" if rnd else "biseauté")
               + " côté allée (2,50 x 5,00 m) ; largeur et profondeur dans les données de forme."),
             words("Endinsel, Kopfinsel, Inselkopf, " + ISLAND_KW[0], "end island, head island, island end, " + ISLAND_KW[1],
                   "isleta de cabecera, " + ISLAND_KW[2], "isola di testata, " + ISLAND_KW[3], "îlot d'extrémité, " + ISLAND_KW[4]),
             f"Endinsel {k} (SH-194; Deutung: " + ("halbrund" if rnd else "abgeschrägt") + "): so groß wie ein Stellplatz, 2,50 x 5,00 m, vorn (unten, zur "
             "Fahrgasse) " + ("ein Halbkreis über die Breite" if rnd else "beide Ecken unter 45° um 1,00 m abgeschrägt") + ";\nBordstein 15 cm als Ring, darin die "
             "Grünfläche mit Fuge.",
             w, h, size=("Width", "Depth"), color=PLANT, cap=0.02)
    m.user_rows.append(curb_row())
    if rnd:
        m.user_rows.append(("R", "MIN(Width*0.5,Height)", None, "Radius des halbrunden Kopfs"))

        def outline(t):
            x1, y1 = _p("Width", t, "-"), _p("Height", t, "-")
            return [moveto(t, y1), lineto(t, "User.R"), arcto(x1, "User.R", _p("User.R", t, "-")), lineto(x1, y1), lineto(t, y1)]
    else:
        m.user_rows.append(("C", "MIN(1000 mm,Width*0.4,Height*0.4)", "MIN(39.37008 in,Width*0.4,Height*0.4)", "die Schräge an den vorderen Ecken"))

        def outline(t):
            c = _p("User.C", "0" if t == "0" else f"{t}*0.41421")
            x1, y1 = _p("Width", t, "-"), _p("Height", t, "-")
            return poly([(t, y1), (t, c), (c, t), (_p("Width", c, "-"), t), (x1, c), (x1, y1)])
    ring(m, outline, "Grünfläche")
    return m


def parking_island():
    w, h = 2500, 10000
    m = Real("parking_island", "Parking island",
             T("Pflanzinsel", "Parking island", "Isleta de aparcamiento", "Isola del parcheggio", "Îlot de stationnement"),
             T("Grüne Insel mit Baum zwischen zwei Stellplatzreihen (Kopf an Kopf), beide Enden halbrund (2,50 x 10,00 m); Breite und Tiefe in den Shape-Daten.",
               "Green island with a tree between two rows of spaces (head to head), both ends rounded (2.50 x 10.00 m); width and depth in the shape data.",
               "Isleta verde con árbol entre dos filas de plazas enfrentadas, ambos extremos redondeados (2,50 x 10,00 m); anchura y profundidad en los datos de forma.",
               "Isola verde con albero tra due file di posti contrapposte, entrambe le estremità arrotondate (2,50 x 10,00 m); larghezza e profondità nei dati della forma.",
               "Îlot vert avec arbre entre deux rangées de places face à face, extrémités arrondies (2,50 x 10,00 m) ; largeur et profondeur dans les données de forme."),
             words("Pflanzinsel, Parkinsel, Baumstandort, Baum, " + ISLAND_KW[0], "parking island, planting island, tree, " + ISLAND_KW[1],
                   "isleta de aparcamiento, árbol, " + ISLAND_KW[2], "isola del parcheggio, albero, " + ISLAND_KW[3], "îlot de stationnement, arbre, " + ISLAND_KW[4]),
             "Pflanzinsel (SH-194 „Parkinsel“; Deutung: Baumstandort zwischen zwei Stellplatzreihen Kopf an Kopf): 2,50 x 10,00 m, so breit wie\n"
             "ein Stellplatz und so tief wie zwei, beide Enden halbrund; Bordstein 15 cm als Ring, darin die Grünfläche mit Fuge, in der Mitte\n"
             "die Baumscheibe Ø 1,40 m als Loch mit dem Stamm Ø 40 cm.",
             w, h, size=("Width", "Depth"), color=PLANT, cap=0.02)
    m.user_rows += [curb_row(), ("R", "MIN(Width*0.5,Height*0.5)", None, "Radius der halbrunden Enden")] + tree_rows("Width")

    def outline(t):
        x1, r = _p("Width", t, "-"), _p("User.R", t, "-")
        return [moveto(t, "Height-User.R"), lineto(t, "User.R"), arcto(x1, "User.R", r), lineto(x1, "Height-User.R"), arcto(t, "Height-User.R", r)]
    ring(m, outline, "Grünfläche")
    tree_pit(m, "Width*0.5", "Height*0.5")
    return m


def traffic_island():
    w, h = 10000, 2500
    m = Real("traffic_island", "Traffic island",
             T("Fahrbahnteiler", "Traffic island", "Isleta separadora", "Isola spartitraffico", "Îlot séparateur"),
             T("Fahrbahnteiler in Tropfenform mit Bordstein (Kopf 2,50 m, 10,00 m lang), etwa in der Einmündung einer Nebenstraße; Länge und Breite in den Shape-Daten.",
               "Drop-shaped traffic island with a curb (head 2.50 m, 10.00 m long), e.g. in the mouth of a side road; length and width in the shape data.",
               "Isleta separadora en forma de gota con bordillo (cabeza 2,50 m, 10,00 m de largo), p. ej. en la boca de una calle lateral; longitud y anchura en los datos de forma.",
               "Isola spartitraffico a goccia con cordolo (testa 2,50 m, lunga 10,00 m), ad es. all'imbocco di una strada laterale; lunghezza e larghezza nei dati della forma.",
               "Îlot séparateur en goutte d'eau bordé (tête 2,50 m, 10,00 m de long), p. ex. à l'entrée d'une rue latérale ; longueur et largeur dans les données de forme."),
             words("Fahrbahnteiler, Verkehrsinsel, Tropfen, Einmündung, Bordstein", "traffic island, splitter island, teardrop island, junction, curb",
                   "isleta, isleta separadora, gota, bordillo", "isola spartitraffico, goccia, cordolo", "îlot séparateur, goutte d'eau, bordure"),
             "Fahrbahnteiler (SH-194; Deutung: Tropfen): 10,00 x 2,50 m, links der Kopf als Kreis über die Breite, die Seiten als Tangenten zur Spitze\n"
             "rechts; gepflastert (Variantenfarbe Stein), Bordstein 15 cm als Ring, darin das Pflaster mit Fuge.",
             w, h, size=("Length", "AreaWidth"), color=STONE, cap=0.02)
    m.user_rows += [curb_row(), ("R", "MIN(Height*0.5,Width*0.3)", None, "Radius des Kopfs"), ("D", "Width-User.R", None, "Kopfmitte bis Spitze"),
                    ("CB", "User.R/User.D", None, "Kosinus des Winkels der Tangentenpunkte"), ("SB", "SQRT(1-User.CB*User.CB)", None, "sein Sinus")]

    def outline(t):
        r = "User.R" if t == "0" else f"({_p('User.R', t, '-')})"
        tip = ("Width" if t == "0" else f"Width-{t}*User.D/User.R", "Height*0.5")
        up = (f"User.R+{r}*User.CB", f"Height*0.5+{r}*User.SB")
        lo = (f"User.R+{r}*User.CB", f"Height*0.5-{r}*User.SB")
        return [moveto(*tip), lineto(*up), arcto(*lo, f"{r}*(1+User.CB)"), lineto(*tip)]
    ring(m, outline, "Pflaster")
    return m


# ------------------------------------------------------------------------------- curbs

CURB_KW = ("Bordstein, Bord, Hochbord, Randstein, Gehweg", "curb, kerb, kerbstone, edge, sidewalk", "bordillo, encintado, acera",
           "cordolo, cordonata, marciapiede", "bordure, bordure de trottoir, trottoir")
CORNER = {1: ("Bogen", "arc", "en arco", "ad arco", "en arc", 4000),
          2: ("Schräge", "chamfer", "en chaflán", "smussato", "en pan coupé", 3000),
          3: ("rechtwinklig", "right angle", "en ángulo recto", "ad angolo retto", "à angle droit", 2000)}
CORNER_R = {"label": T("Radius", "Radius", "Radio", "Raggio", "Rayon"),
            "prompt": T("Radius der Ausrundung (Fahrbahnseite des Bordsteins)", "Radius of the rounding (road side of the curb)",
                        "Radio del redondeo (lado de la calzada del bordillo)", "Raggio del raccordo (lato carreggiata del cordolo)",
                        "Rayon de l'arrondi (côté chaussée de la bordure)")}
CORNER_C = {"label": T("Schräge", "Chamfer", "Chaflán", "Smusso", "Pan coupé"),
            "prompt": T("Länge der Schräge auf jeder Seite (Fahrbahnseite des Bordsteins)", "Length of the chamfer on each side (road side of the curb)",
                        "Longitud del chaflán a cada lado (lado de la calzada del bordillo)", "Lunghezza dello smusso su ogni lato (lato carreggiata del cordolo)",
                        "Longueur du pan coupé de chaque côté (côté chaussée de la bordure)")}


def corner_curb(k):
    v = CORNER[k]
    s = v[5]
    m = Real(f"corner_curb_{k}", f"Corner curb {k}",
             T(f"Eckbordstein {k}", f"Corner curb {k}", f"Bordillo de esquina {k}", f"Cordolo d'angolo {k}", f"Bordure d'angle {k}"),
             T(f"Bordstein (15 cm) um eine Straßenecke, {v[0]}" + ("; Radius" if k == 1 else "; Schräge" if k == 2 else "")
               + " und Schenkellängen in den Shape-Daten.",
               f"Curb (15 cm) around a street corner, {v[1]}" + ("; radius" if k == 1 else "; chamfer" if k == 2 else "")
               + " and leg lengths in the shape data.",
               f"Bordillo (15 cm) en una esquina, {v[2]}" + ("; radio" if k == 1 else "; chaflán" if k == 2 else "")
               + " y longitudes de los tramos en los datos de forma.",
               f"Cordolo (15 cm) attorno a un angolo di strada, {v[3]}" + ("; raggio" if k == 1 else "; smusso" if k == 2 else "")
               + " e lunghezze dei tratti nei dati della forma.",
               f"Bordure (15 cm) autour d'un angle de rue, {v[4]}" + ("; rayon" if k == 1 else "; pan coupé" if k == 2 else "")
               + " et longueurs des branches dans les données de forme."),
             words("Eckbordstein, Ecke, Ausrundung, " + CURB_KW[0], "corner curb, corner, kerb radius, " + CURB_KW[1],
                   "bordillo de esquina, esquina, " + CURB_KW[2], "cordolo d'angolo, angolo, " + CURB_KW[3], "bordure d'angle, angle, " + CURB_KW[4]),
             f"Eckbordstein {k} (SH-194; Deutung: {v[0]}): Bordstein 15 cm breit um die Ecke unten links, die Fahrbahn links und unten, der Gehweg\n"
             "oben rechts; Schenkel bis an den Rand des Kastens (Länge x Breite in den Shape-Daten, "
             f"{n(s / 1000).replace('.', ',')} x {n(s / 1000).replace('.', ',')} m)"
             + ("; Ausrundung mit Prop.Radius (3,00 m) auf der Fahrbahnseite,\ninnen konzentrisch." if k == 1 else
                "; Schräge Prop.Chamfer (2,00 m) auf der Fahrbahnseite, innen parallel." if k == 2 else "."),
             s, s, size=("Length", "AreaWidth"), color=STONE, cap=0.02)
    m.user_rows.append(curb_row())
    if k == 1:
        m.user_rows.append(("R", "MAX(User.K*2,MIN(Prop.Radius,Width,Height))", None, "Radius der Ausrundung, so groß wie Platz ist"))
        m.prop_rows.append(length_row("Radius", CORNER_R["label"], CORNER_R["prompt"], 3000))
        rows = [moveto("0", "Height"), lineto("0", "User.R"), arcto("User.R", "0", "User.R*0.29289"), lineto("Width", "0"), lineto("Width", "User.K"),
                lineto("User.R", "User.K"), arcto("User.K", "User.R", "-(User.R-User.K)*0.29289"), lineto("User.K", "Height"), lineto("0", "Height")]
    elif k == 2:
        m.user_rows.append(("C", "MAX(User.K*2,MIN(Prop.Chamfer,Width,Height))", None, "Länge der Schräge, so groß wie Platz ist"))
        m.prop_rows.append(length_row("Chamfer", CORNER_C["label"], CORNER_C["prompt"], 2000))
        e = "User.C+User.K*0.41421"
        rows = poly([("0", "Height"), ("0", "User.C"), ("User.C", "0"), ("Width", "0"), ("Width", "User.K"), (e, "User.K"), ("User.K", e),
                     ("User.K", "Height")])
    else:
        rows = poly([("0", "Height"), ("0", "0"), ("Width", "0"), ("Width", "User.K"), ("User.K", "User.K"), ("User.K", "Height")])
    m.area(rows, comment="Bordstein")
    return m


def dropped_curb():
    w, h = 5000, 800
    m = Real("dropped_curb", "Dropped curb",
             T("Bordsteinabsenkung", "Dropped curb", "Bordillo rebajado", "Cordolo ribassato", "Bordure abaissée"),
             T("Abgesenkter Bordstein (Gehwegüberfahrt): Übergangssteine an beiden Enden, dahinter der abgesenkte Gehweg mit seitlicher Anrampung; "
               "Länge und Tiefe in den Shape-Daten.",
               "Dropped curb (driveway crossing): transition stones at both ends, behind it the lowered footway with ramps at the sides; "
               "length and depth in the shape data.",
               "Bordillo rebajado (vado): piezas de transición en ambos extremos, detrás la acera rebajada con rampas laterales; "
               "longitud y profundidad en los datos de forma.",
               "Cordolo ribassato (passo carrabile): elementi di raccordo alle due estremità, dietro il marciapiede ribassato con rampe laterali; "
               "lunghezza e profondità nei dati della forma.",
               "Bordure abaissée (bateau) : bordures de transition aux deux bouts, derrière le trottoir abaissé avec rampes latérales ; "
               "longueur et profondeur dans les données de forme."),
             words("Bordsteinabsenkung, Tiefbord, Übergangsstein, Gehwegüberfahrt, Zufahrt, " + CURB_KW[0],
                   "dropped curb, dropped kerb, transition kerb, driveway crossing, vehicle crossover, " + CURB_KW[1],
                   "bordillo rebajado, vado, " + CURB_KW[2], "cordolo ribassato, passo carrabile, " + CURB_KW[3],
                   "bordure abaissée, bateau, entrée charretière, " + CURB_KW[4]),
             "Bordsteinabsenkung (SH-194): 5,00 x 0,80 m; unten der Bordstein 15 cm in drei Stücken mit Fuge (Übergangssteine je 1,00 m,\n"
             "dazwischen der Tiefbord), dahinter der abgesenkte Gehweg über die Länge des Tiefbords und an den Enden die Anrampung als\n"
             "Dreieck über den Übergangssteinen.",
             w, h, size=("Length", "AreaWidth"), color=STONE, cap=0.02)
    m.user_rows += [curb_row(0.2), ("TL", "MIN(1000 mm,Width*0.25)", "MIN(39.37008 in,Width*0.25)", "Länge der Übergangssteine (1 m)")]
    a, b = "User.TL-User.J*0.5", "User.TL+User.J*0.5"
    c, e = "Width-User.TL-User.J*0.5", "Width-User.TL+User.J*0.5"
    y0 = "User.K+User.J"
    m.area(rect("0", "0", a, "User.K"), comment="Übergangsstein links")
    m.area(rect(b, "0", c, "User.K"), comment="Tiefbord (abgesenkt)")
    m.area(rect(e, "0", "Width", "User.K"), comment="Übergangsstein rechts")
    m.area(poly([("0", y0), (a, y0), (a, "Height")]), comment="Anrampung links")
    m.area(rect(b, y0, c, "Height"), comment="abgesenkter Gehweg")
    m.area(poly([(e, y0), ("Width", y0), (e, "Height")]), comment="Anrampung rechts")
    return m


def curb_ramp():
    w, h = 2700, 1500
    m = Real("curb_ramp", "Curb ramp",
             T("Gehwegrampe", "Curb ramp", "Rampa de acera", "Rampa del marciapiede", "Rampe de trottoir"),
             T("Rampe im Gehweg an einer Querung, mit seitlicher Anrampung und Gefällepfeil zur Fahrbahn (2,70 x 1,50 m); Breite und Tiefe in den Shape-Daten.",
               "Ramp in the footway at a crossing, with flared sides and a slope arrow towards the road (2.70 x 1.50 m); width and depth in the shape data.",
               "Rampa en la acera en un cruce, con alas laterales y flecha de pendiente hacia la calzada (2,70 x 1,50 m); anchura y profundidad en los datos de forma.",
               "Rampa nel marciapiede a un attraversamento, con raccordi laterali e freccia di pendenza verso la strada (2,70 x 1,50 m); larghezza e profondità nei dati della forma.",
               "Rampe dans le trottoir à une traversée, avec ailes latérales et flèche de pente vers la chaussée (2,70 x 1,50 m) ; largeur et profondeur dans les données de forme."),
             words("Gehwegrampe, Bordsteinrampe, Absenkung, barrierefrei, Querungsstelle, Rollstuhl", "curb ramp, kerb ramp, dropped kerb, barrier-free, crossing, wheelchair",
                   "rampa, vado peatonal, accesible", "rampa, scivolo, accessibile", "rampe, abaissement de trottoir, accessible"),
             "Gehwegrampe (SH-194): 2,70 x 1,50 m; unten der Bordstein 15 cm in drei Stücken mit Fuge (in der Mitte auf 0 cm abgesenkt), darüber\n"
             "die Rampe 1,50 m breit und seitlich die Anrampungen als Dreiecke (je 0,60 m); in der Rampe der Gefällepfeil zur Fahrbahn als\n"
             "Loch (Spitze 0,4 x Länge, Schaft halb so breit).",
             w, h, size=("Width", "Depth"), color=STONE, cap=0.02)
    m.user_rows += [curb_row(0.15), ("F", "Width*0.22222", None, "Breite der seitlichen Anrampung"),
                    ("Y0", "User.K+User.J+(Height-User.K-User.J)*0.18", None, "Spitze des Gefällepfeils"),
                    ("Y1", "Height-(Height-User.K-User.J)*0.18", None, "Ende des Gefällepfeils"),
                    ("HL", "(User.Y1-User.Y0)*0.4", None, "Länge der Spitze"), ("HW", "Width*0.09", None, "halbe Breite der Spitze"),
                    ("SW", "User.HW*0.5", None, "halbe Breite des Schafts")]
    a, b = "User.F-User.J*0.5", "User.F+User.J*0.5"
    c, e = "Width-User.F-User.J*0.5", "Width-User.F+User.J*0.5"
    y0 = "User.K+User.J"
    m.area(rect("0", "0", a, "User.K"), comment="Bordstein")
    m.area(rect(b, "0", c, "User.K"))
    m.area(rect(e, "0", "Width", "User.K"))
    m.area(poly([("0", y0), (a, y0), (a, "Height")]), comment="Anrampung links")
    m.area(rect(b, y0, c, "Height"), comment="Rampe")
    m.area(poly([(e, y0), ("Width", y0), (e, "Height")]), comment="Anrampung rechts")
    yh = "User.Y0+User.HL"
    m.area(poly([("Width*0.5", "User.Y0"), ("Width*0.5+User.HW", yh), ("Width*0.5+User.SW", yh), ("Width*0.5+User.SW", "User.Y1"),
                 ("Width*0.5-User.SW", "User.Y1"), ("Width*0.5-User.SW", yh), ("Width*0.5-User.HW", yh)]), comment="Gefällepfeil (Loch)")
    return m


# ------------------------------------------------------------------------------- the curve and junctions

CURVE_DASHES = 30   # dashes on the curve at most (270 m)


def curved_road():
    m = strip("curved_road", "Curved road", T("Kurve", "Curved road", "Calle curva", "Strada in curva", "Route en courbe"),
              T("Straße im Bogen auf ihrer Achse mit Leitlinie: ziehen Sie die Enden, der gelbe Punkt setzt die Krümmung, die Breite steht in den Shape-Daten.",
                "Curved road on its axis with a centre line: drag its ends, the yellow handle sets the bend, the width is in the shape data.",
                "Calle curva sobre su eje con línea central: arrastre los extremos, el punto amarillo fija la curvatura, la anchura está en los datos de forma.",
                "Strada in curva sul suo asse con linea di mezzeria: trascinarne le estremità, il punto giallo fissa la curvatura, la larghezza è nei dati della forma.",
                "Route en courbe sur son axe avec ligne médiane : faites glisser ses extrémités, la poignée jaune fixe la courbure, la largeur est dans les données de forme."),
              words("Kurve, Straße, Bogen, Fahrbahn, Leitlinie", "curve, road, bend, carriageway, centre line", "curva, calle, calzada, línea central",
                    "curva, strada, carreggiata, mezzeria", "courbe, virage, route, chaussée, ligne médiane"),
              "Kurve (SH-194): Streifen der Wege (KIND_WAY) wie die Gerade Straße, 6,50 m breit, auf der Achse ein Kreisbogen durch Anfang, Ende und\n"
              "die Pfeilhöhe am gelben Punkt (wie die Gekrümmte Wand von JD31), die Ränder konzentrisch (Radius ± Breite/2); Asphalt ohne Umriss,\n"
              f"Leitlinie auf dem Bogen weiß 12 cm, 3 m Strich, 6 m Lücke (bis {CURVE_DASHES} Striche, 270 m).  Die Achse ist ein Bogen: Zebrastreifen\n"
              "docken nicht ein, Enden verbinden sich mit anderen Wegen.", 6500, 20000, KIND_WAY, ASPHALT,
              wprompt=T("Breite der Fahrbahn", "Width of the carriageway", "Anchura de la calzada", "Larghezza della carreggiata", "Largeur de la chaussée"),
              fill=MID_FILL)
    m.cells(LineColor=LIGHT, LineWeight="User.MW/User.S", LineCap="1", LinePattern="1")
    m.user(m.strip_user + [
        ("MW", "MIN(120 mm,Height*0.05)", "MIN(4.72441 in,Height*0.05)", "Breite der Leitlinie: 12 cm, höchstens 5 % der Fahrbahnbreite"),
        ("Sg", "Controls.Bulge.Y-Height*0.5", None, "die Pfeilhöhe der Achse (vorzeichenbehaftet)"),
        ("Sa", "IF(ABS(User.Sg)<1 mm,IF(User.Sg<0,-1 mm,1 mm),User.Sg)", "IF(ABS(User.Sg)<0.04 in,IF(User.Sg<0,-0.04 in,0.04 in),User.Sg)",
         "nie null (Radius endlich)"),
        ("R", "(Width*Width*0.25+User.Sa*User.Sa)/(2*User.Sa)", None, "der Radius der Achse, mit dem Vorzeichen der Pfeilhöhe"),
        ("Ko", "(User.R+Height*0.5*SIGN(User.Sa))/User.R", None, "Faktor außen (Seite der Pfeilhöhe)"),
        ("Ki", "(User.R-Height*0.5*SIGN(User.Sa))/User.R", None, "Faktor innen"),
        ("Cy", "Height*0.5+User.Sa-User.R", None, "der Mittelpunkt des Bogens (y)"),
        ("V", "User.R-User.Sa", None, "der Anfang der Achse vom Mittelpunkt aus (y)"),
        ("L", "ABS(User.R)*2*ATAN2(Width*0.5,ABS(User.R)-ABS(User.Sa))", None, "die Länge der Achse (Bogenlänge)")])
    m.props(m.strip_props)
    m.controls([{"name": "Bulge", "x": "Width*0.5", "y": "Height*0.5+Width*0.15", "xcon": 1, "ycon": 0,
                 "tip": T("Krümmung ändern", "Change the bend", "Cambiar la curvatura", "Modifica la curvatura", "Modifier la courbure")}])
    m.connections([("0", "Height*0.5"), ("Width", "Height*0.5")])
    m.geom([moveto("0", "Height*0.5"), arcto("Width", "Height*0.5", "-User.Sa")], nofill=True, noshow=True,
           comment="die Achse (ein Bogen: keine Strecke zum Einrasten)")

    def at(k, end):
        return f"Width*0.5{'-' if end == 0 else '+'}Width*0.5*{k}", f"User.Cy+(Height*0.5-User.Cy)*{k}"
    o0, o1, i0, i1 = at("User.Ko", 0), at("User.Ko", 1), at("User.Ki", 0), at("User.Ki", 1)
    m.geom([moveto(*o0), arcto(*o1, "-User.Sa*User.Ko"), lineto(*i1), arcto(*i0, "User.Sa*User.Ki"), lineto(*o0)], noline=True,
           comment="die Fahrbahn zwischen den beiden Bögen")

    def on(u):
        """the point of the axis at the angle u (arc length / R) from its start"""
        return f"Width*0.5-Width*0.5*COS({u})+User.V*SIN({u})", f"User.Cy+Width*0.5*SIN({u})+User.V*COS({u})"
    rows = []
    for i in range(CURVE_DASHES):
        u0, u1 = f"MIN(User.L,{3000 + 9000 * i} mm)/User.R", f"MIN(User.L,{6000 + 9000 * i} mm)/User.R"
        rows += [moveto(*on(u0)), arcto(*on(u1), f"-User.R*(1-COS(({u1}-{u0})*0.5))")]
    m.geom(rows, nofill=True, comment="Leitlinie auf dem Bogen: 3 m Strich, 6 m Lücke; was über das Ende reicht, hat die Länge 0")
    return m


JUNCTION_B = {"label": T("Fahrbahnbreite", "Carriageway width", "Anchura de calzada", "Larghezza della carreggiata", "Largeur de chaussée"),
              "prompt": T("Breite der Fahrbahnen (aller Arme)", "Width of the carriageways (of all arms)", "Anchura de las calzadas (de todos los brazos)",
                          "Larghezza delle carreggiate (di tutti i rami)", "Largeur des chaussées (de toutes les branches)")}
JUNCTION_R = {"label": T("Eckradius", "Corner radius", "Radio de esquina", "Raggio d'angolo", "Rayon d'angle"),
              "prompt": T("Radius der Ausrundung an den Ecken (Fahrbahnrand)", "Radius of the rounding at the corners (edge of the carriageway)",
                          "Radio del redondeo en las esquinas (borde de la calzada)", "Raggio del raccordo agli angoli (bordo della carreggiata)",
                          "Rayon de l'arrondi aux angles (bord de la chaussée)")}
J_DASHES = 12   # dashes along an arm at most (108 m)


def stop_line(y0, sign, x0, x1):
    """a stop line 0.50 m wide (five lines of the marking's width, overlapping a little) from x0 to x1, its
    near edge 4.5 units User.G from y0 (sign -1 below, +1 above)"""
    rows = []
    for j in range(5):
        y = f"{y0}{'-' if sign < 0 else '+'}User.G*{n(5 + 0.79 * j)}"
        rows += seg(x0, y, x1, y)
    return rows


def road_junction(k):
    b, r = 6500, 6000
    w = 2 * b + 2 * r
    h = 16000 if k == 1 else w
    tee = k == 1
    m = Real(f"road_junction_{k}", f"Road junction {k}",
             T("Einmündung", "T-junction", "Intersección en T", "Incrocio a T", "Carrefour en T") if tee else
             T("Kreuzung", "Crossroads", "Cruce", "Incrocio", "Carrefour"),
             T(("Einmündung einer Straße in eine durchgehende" if tee else "Kreuzung zweier Straßen")
               + " als Asphaltfläche mit Leitlinien und Haltlinie" + ("" if tee else "n") + "; Länge, Breite, Fahrbahnbreite und Eckradius in den Shape-Daten.",
               ("T-junction of a side road with a through road" if tee else "Crossroads of two roads")
               + " as an asphalt area with centre lines and stop line" + ("" if tee else "s") + "; length, width, carriageway width and corner radius in the shape data.",
               ("Intersección en T de una calle lateral con una calle principal" if tee else "Cruce de dos calles")
               + " como superficie de asfalto con líneas centrales y línea" + (" de detención" if tee else "s de detención")
               + "; longitud, anchura, anchura de calzada y radio de esquina en los datos de forma.",
               ("Incrocio a T di una strada laterale con una strada principale" if tee else "Incrocio di due strade")
               + " come superficie d'asfalto con linee di mezzeria e linea" + (" di arresto" if tee else "e di arresto")
               + "; lunghezza, larghezza, larghezza della carreggiata e raggio d'angolo nei dati della forma.",
               ("Carrefour en T d'une rue latérale avec une rue principale" if tee else "Carrefour de deux rues")
               + " en surface d'enrobé avec lignes médianes et ligne" + (" d'arrêt" if tee else "s d'arrêt")
               + " ; longueur, largeur, largeur de chaussée et rayon d'angle dans les données de forme."),
             words(("Einmündung, T-Kreuzung" if tee else "Kreuzung, Straßenkreuzung") + ", Knotenpunkt, Haltlinie, Leitlinie",
                   ("T-junction, side road" if tee else "crossroads, intersection") + ", junction, stop line, centre line",
                   ("intersección en T" if tee else "cruce, intersección") + ", línea de detención", ("incrocio a T" if tee else "incrocio, intersezione")
                   + ", linea di arresto", ("carrefour en T" if tee else "carrefour, intersection") + ", ligne d'arrêt"),
             ("Einmündung" if tee else "Kreuzung") + " (SH-194): " + ("25,00 x 16,00 m; die durchgehende Straße oben, die Nebenstraße von unten"
                                                                       if tee else "25,00 x 25,00 m; die durchgehende Straße waagrecht, die Nebenstraße senkrecht")
             + ",\nFahrbahnen Prop.RoadWidth (6,50 m), die Ecken mit Prop.CornerRadius (6,00 m) ausgerundet (beide so groß, wie der Kasten Platz hat); die Arme\n"
             "reichen bis an den Rand, Straßen laufen ohne Umriss hinein.  Asphalt in der kräftigeren Füllung des Designs; Leitlinien weiß 12 cm,\n"
             "3 m Strich, 6 m Lücke (die durchgehende über die Kreuzung), Haltlinie 0,50 m (fünf Linien, leicht überlappend) vor der durchgehenden Straße\n"
             "über den rechten Fahrstreifen" + (" der Nebenstraße." if tee else " beider Arme der Nebenstraße."),
             w, h, size=("Length", "AreaWidth"), color=ASPHALT, paper=True)
    m.cells(QuickStyleFillMatrix=MID_FILL)
    mark_capped(m)
    m.prop_rows += [length_row("RoadWidth", JUNCTION_B["label"], JUNCTION_B["prompt"], b),
                    length_row("CornerRadius", JUNCTION_R["label"], JUNCTION_R["prompt"], r)]
    f = "-User.R*0.29289"
    if tee:
        m.user_rows += [("B", "MIN(Prop.RoadWidth,Height*0.5,Width*0.4)", None, "Fahrbahnbreite, so groß wie der Kasten Platz hat"),
                        ("R", "MAX(0 mm,MIN(Prop.CornerRadius,Height-User.B,(Width-User.B)*0.5))",
                         "MAX(0 in,MIN(Prop.CornerRadius,Height-User.B,(Width-User.B)*0.5))", "Eckradius, so groß wie der Kasten Platz hat"),
                        ("XL", "Width*0.5-User.B*0.5", None, "linker Rand der Nebenstraße"), ("XR", "Width*0.5+User.B*0.5", None, "rechter Rand"),
                        ("YM", "Height-User.B", None, "Rand der durchgehenden Straße"),
                        ("G", "MIN(User.MW,User.YM*0.04)", None, "Maß der Haltlinie (12 cm)"),
                        ("YS", "User.YM-User.G*9", None, "Ende der Leitlinie vor der Haltlinie")]
        rows = [moveto("0", "User.YM"), lineto("User.XL-User.R", "User.YM"), arcto("User.XL", "User.YM-User.R", f), lineto("User.XL", "0"),
                lineto("User.XR", "0"), lineto("User.XR", "User.YM-User.R"), arcto("User.XR+User.R", "User.YM", f), lineto("Width", "User.YM"),
                lineto("Width", "Height"), lineto("0", "Height"), lineto("0", "User.YM")]
        marks = (dashes_x("Height-User.B*0.5", "Width", J_DASHES) + dashes_y("Width*0.5", "User.YS", J_DASHES)
                 + stop_line("User.YM", -1, "Width*0.5", "User.XR"))
    else:
        m.user_rows += [("B", "MIN(Prop.RoadWidth,Height*0.4,Width*0.4)", None, "Fahrbahnbreite, so groß wie der Kasten Platz hat"),
                        ("R", "MAX(0 mm,MIN(Prop.CornerRadius,(Height-User.B)*0.5,(Width-User.B)*0.5))",
                         "MAX(0 in,MIN(Prop.CornerRadius,(Height-User.B)*0.5,(Width-User.B)*0.5))", "Eckradius, so groß wie der Kasten Platz hat"),
                        ("XL", "Width*0.5-User.B*0.5", None, "linker Rand der Nebenstraße"), ("XR", "Width*0.5+User.B*0.5", None, "rechter Rand"),
                        ("YB", "Height*0.5-User.B*0.5", None, "unterer Rand der durchgehenden Straße"), ("YT", "Height*0.5+User.B*0.5", None, "oberer Rand"),
                        ("G", "MIN(User.MW,User.YB*0.04)", None, "Maß der Haltlinien (12 cm)"),
                        ("YS", "User.YB-User.G*9", None, "Ende der Leitlinie vor der unteren Haltlinie"),
                        ("YU", "User.YT+User.G*9", None, "Ende der Leitlinie vor der oberen Haltlinie")]
        rows = [moveto("0", "User.YB"), lineto("User.XL-User.R", "User.YB"), arcto("User.XL", "User.YB-User.R", f), lineto("User.XL", "0"),
                lineto("User.XR", "0"), lineto("User.XR", "User.YB-User.R"), arcto("User.XR+User.R", "User.YB", f), lineto("Width", "User.YB"),
                lineto("Width", "User.YT"), lineto("User.XR+User.R", "User.YT"), arcto("User.XR", "User.YT+User.R", f), lineto("User.XR", "Height"),
                lineto("User.XL", "Height"), lineto("User.XL", "User.YT+User.R"), arcto("User.XL-User.R", "User.YT", f), lineto("0", "User.YT"),
                lineto("0", "User.YB")]
        marks = (dashes_x("Height*0.5", "Width", J_DASHES) + dashes_y("Width*0.5", "User.YS", J_DASHES)
                 + dashes_y("Width*0.5", "User.YU", J_DASHES, down=True)
                 + stop_line("User.YB", -1, "Width*0.5", "User.XR") + stop_line("User.YT", 1, "User.XL", "Width*0.5"))
    m.geom(rows, noline=True, comment="Asphalt mit ausgerundeten Ecken")
    m.geom(marks, nofill=True, comment="Markierung: Leitlinien (was über das Ende reicht, hat die Länge 0) und Haltlinie" + ("" if tee else "n"))
    return m

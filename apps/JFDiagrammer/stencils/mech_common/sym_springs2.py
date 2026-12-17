# sym_springs2.py -- (JD41) the masters of "Federn und Lager" (stencils/mech_springs, SH-077) for
# make_mech.py, second part (drawing wave): the other rolling bearings (ISO 8826-1, sizes of the DIN
# series as defaults), the tension spring with loops (ISO 2162-1), and the form elements of shafts and
# holes: taper with its indication (ISO 3040), taper key and parallel key (DIN 6886, DIN 6885-1),
# chamfer, undercut (DIN 509), centre hole (ISO 6411 / ISO 866), break lines (ISO 128), thread end of a
# spindle (ISO 2904), counterbore and countersink seen from above, tapped hole in section (ISO 6410),
# keyway (DIN 6885-1) and clearance hole (ISO 273); to scale from the shape data (parts.py).
#
# Bearings as in sym_springs.py: in section, both halves about the horizontal axis, the representation
# in the context menu (section, or simplified after ISO 8826-1: a free-standing upright cross in each
# half).  The section is drawn in shares of the cross-section height H = (D - d) / 2 and the width
# (rings, ribs, rolling elements: an own drawing after the usual forms of the series, not measured
# from a catalogue); rolling elements lie in the part Cover over the rings, contact lines thin.
# Shafts lie along x; a shaft that goes on ends in a thin freehand break line (ISO 128 line 01.1).

from make_pid import T
from parts import Part, table, n, q, KW_FORMS, fill_keywords
from sym_springs import num, VIEW, VIEW_MENU, VIEW_OPTS, view_actions

SYMBOLS = []


def add(p):
    SYMBOLS.append(p)
    return p


MID = "Height*0.5"


def fx(v):
    """an x of a bearing: a share of the width or a formula"""
    if isinstance(v, str):
        return v
    return "0" if v == 0 else ("Width" if v == 1 else f"Width*{n(v)}")


def fr(v):
    """a radial distance from the bore: a share of the cross-section height or a formula"""
    if isinstance(v, str):
        return v
    return "0" if v == 0 else ("User.H" if v == 1 else f"User.H*{n(v)}")


def lower(r):
    """the lower half: the outer ring at y 0, the bore at y H"""
    return {"0": "User.H", "User.H": "0"}.get(r, f"User.H-{r}")


def upper(r):
    """the upper half: the bore at the axis + d/2, the outer ring at the top"""
    return {"0": f"{MID}+User.DI*0.5", "User.H": "Height"}.get(r, f"{MID}+User.DI*0.5+{r}")


HALVES = (lower, upper)


def mp(pts, Y):
    """points (x, r) of a half (arcs (x, r, mx, mr)) as points of the shape"""
    out = []
    for p in pts:
        if len(p) == 4:
            out.append((fx(p[0]), Y(fr(p[1])), fx(p[2]), Y(fr(p[3]))))
        else:
            out.append((fx(p[0]), Y(fr(p[1]))))
    return out


BORE = T("Bohrung d (mm)", "Bore d (mm)", "Agujero d (mm)", "Foro d (mm)", "Alésage d (mm)")
BORE_P = T("Innendurchmesser", "Inside diameter", "Diámetro interior", "Diametro interno", "Diamètre intérieur")
OUTER = T("Außendurchmesser D (mm)", "Outside diameter D (mm)", "Diámetro exterior D (mm)", "Diametro esterno D (mm)",
          "Diamètre extérieur D (mm)")
OUTER_P = T("Außendurchmesser", "Outside diameter", "Diámetro exterior", "Diametro esterno", "Diamètre extérieur")
WIDTH_B = (T("Breite B (mm)", "Width B (mm)", "Anchura B (mm)", "Larghezza B (mm)", "Largeur B (mm)"),
           T("Breite des Lagers", "Width of the bearing", "Anchura del rodamiento", "Larghezza del cuscinetto", "Largeur du roulement"))
WIDTH_T = (T("Breite T (mm)", "Width T (mm)", "Anchura T (mm)", "Larghezza T (mm)", "Largeur T (mm)"),
           T("Gesamtbreite des Lagers", "Overall width of the bearing", "Anchura total del rodamiento",
             "Larghezza totale del cuscinetto", "Largeur totale du roulement"))
HEIGHT_T = (T("Höhe T (mm)", "Height T (mm)", "Altura T (mm)", "Altezza T (mm)", "Hauteur T (mm)"),
            T("Bauhöhe des Axiallagers", "Overall height of the thrust bearing", "Altura total del rodamiento axial",
              "Altezza totale del cuscinetto assiale", "Hauteur totale de la butée"))


def simplified(p, Y, show):
    """ISO 8826-1: the outline of a half with a free-standing upright cross"""
    p.body([(0, Y("0")), ("Width", Y("0")), ("Width", Y("User.H")), (0, Y("User.H"))], show=show)
    p.lines([("Width*0.5", Y("User.H*0.2")), ("Width*0.5", Y("User.H*0.8"))],
            [("Width*0.5-MIN(User.H,Width)*0.3", Y("User.H*0.5")), ("Width*0.5+MIN(User.H,Width)*0.3", Y("User.H*0.5"))], show=show)


def bearing(nameu, file, names, desc, kw, comment, d, D, B, section=None, width=WIDTH_B, user=()):
    """a bearing master: d, D and B in the shape data, the representation in the context menu (none
    for the general bearing, which is always simplified)"""
    views = section is not None
    u = ([("V", "MAX(0,LOOKUP(Prop.View,Prop.View.Format))", None, "0 Schnitt, 1 vereinfacht")] if views else [])
    u += [("DI", "Prop.Bore*1 mm", None, "Bohrung d"), ("DA", "MAX(Prop.Outer*1 mm,User.DI+2 mm)", None, "Außendurchmesser D"),
          ("B", "MAX(Prop.BWidth*1 mm,1 mm)", None, "Breite"), ("H", "(User.DA-User.DI)*0.5", None, "Querschnittshöhe")]
    u += list(user)
    props = [num("Bore", BORE, BORE_P, n(d)), num("Outer", OUTER, OUTER_P, n(D)), num("BWidth", width[0], width[1], n(B))]
    if views:
        props.append(VIEW)
    p = Part(nameu, file, names, desc, kw, "User.B", "User.DA", comment, size=None, user=u, props=props)
    for Y in HALVES:
        if views:
            section(p, Y, "User.V=0")
        simplified(p, Y, "User.V=1" if views else None)
    p.axis([("-2 mm", MID), ("Width+2 mm", MID)])
    if views:
        view_actions(p)
    return add(p)


def ring(p, pts, Y, show):
    p.body(mp(pts, Y), show=show)


def roller(p, pts, Y, show):
    p.cover(mp(pts, Y), show=show)


def ball(p, x, r, rad, Y, show):
    p.cover(circle=(fx(x), Y(fr(r)), rad), show=show)


# ---------------------------------------------------------------- rolling bearing, general
bearing(
    "Rolling bearing", "rolling_bearing",
    T("Wälzlager allgemein", "Rolling bearing", "Rodamiento (general)", "Cuscinetto volvente (generico)", "Roulement (général)"),
    T("Wälzlager in der allgemeinen vereinfachten Darstellung nach ISO 8826-1: je Hälfte Umriss und freistehendes Kreuz, maßstäblich aus d, D und B.",
      "Rolling bearing in the general simplified representation to ISO 8826-1: outline and free-standing cross in each half, to scale from d, D and B.",
      "Rodamiento en la representación simplificada general según ISO 8826-1: contorno y cruz libre en cada mitad, a escala según d, D y B.",
      "Cuscinetto volvente nella rappresentazione semplificata generale secondo ISO 8826-1: contorno e croce libera in ogni metà, in scala da d, D e B.",
      "Roulement en représentation simplifiée générale selon l'ISO 8826-1 : contour et croix libre dans chaque moitié, à l'échelle selon d, D et B."),
    T("Wälzlager, Lager, allgemein, vereinfacht, ISO 8826-1, Kreuz, Allgemein",
      "rolling bearing, bearing, general, simplified, ISO 8826-1, cross",
      "rodamiento, cojinete, general, simplificado, ISO 8826-1, cruz",
      "cuscinetto volvente, cuscinetto, generico, semplificato, ISO 8826-1, croce",
      "roulement, palier, général, simplifié, ISO 8826-1, croix"),
    "Wälzlager allgemein (ISO 8826-1, allgemeine vereinfachte Darstellung): je Hälfte das Rechteck aus Querschnittshöhe\n"
    "(D - d) / 2 und Breite B mit einem freistehenden aufrechten Kreuz, die Achse strichpunktiert.  Voreinstellung\n"
    "25 x 52 x 15 (Reihe 62 nach DIN 625).  Visio: Allgemein.",
    25, 52, 15)

# ---------------------------------------------------------------- angular contact ball bearing


def sec_angular(p, Y, show):
    ring(p, [(0, 1), (1, 1), (1, 0.72), (0.2, 0.72), (0.2, 0.58), (0, 0.58)], Y, show)   # Außenring, hohe Schulter links
    ring(p, [(0, 0), (1, 0), (1, 0.42), (0.8, 0.42), (0.8, 0.28), (0, 0.28)], Y, show)   # Innenring, hohe Schulter rechts
    ball(p, 0.5, 0.5, "MIN(User.H*0.25,Width*0.4)", Y, show)
    # Drucklinie unter 40° durch die Kugelmitte
    p.thin([("Width*0.5-User.H*0.289", Y("User.H*0.845")), ("Width*0.5+User.H*0.289", Y("User.H*0.155"))], show=show)


bearing(
    "Angular contact ball bearing", "angular_ball_bearing",
    T("Schrägkugellager", "Angular contact ball bearing", "Rodamiento de bolas de contacto angular", "Cuscinetto obliquo a sfere",
      "Roulement à billes à contact oblique"),
    T("Einreihiges Schrägkugellager im Schnitt oder vereinfacht nach ISO 8826-1, maßstäblich aus Bohrung d, Außendurchmesser D und Breite B.",
      "Single row angular contact ball bearing in section or simplified to ISO 8826-1, to scale from bore d, outside diameter D and width B.",
      "Rodamiento de una hilera de bolas de contacto angular en sección o simplificado según ISO 8826-1, a escala según d, D y B.",
      "Cuscinetto obliquo a sfere a una corona in sezione o semplificato secondo ISO 8826-1, in scala da d, D e B.",
      "Roulement à une rangée de billes à contact oblique en coupe ou simplifié selon l'ISO 8826-1, à l'échelle selon d, D et B."),
    T("Schrägkugellager, Kugellager, Wälzlager, Lager, DIN 628, 7205, ISO 8826, Schrägkuge…",
      "angular contact ball bearing, ball bearing, rolling bearing, bearing, DIN 628, 7205, ISO 8826",
      "rodamiento de contacto angular, rodamiento de bolas, rodamiento, DIN 628, 7205, ISO 8826",
      "cuscinetto obliquo, cuscinetto a sfere, cuscinetto volvente, DIN 628, 7205, ISO 8826",
      "roulement à contact oblique, roulement à billes, roulement, DIN 628, 7205, ISO 8826"),
    "Schrägkugellager einreihig (ISO 8826-1; Voreinstellung 7205 B nach DIN 628-1: 25 x 52 x 15): Außenring mit hoher\n"
    "Schulter links, Innenring mit hoher Schulter rechts, Kugel im Teil Cover, die Drucklinie unter 40° dünn durch die\n"
    "Kugelmitte (Deutung: Berührungswinkel der Reihe 72 B).  Visio: Schrägkuge…",
    25, 52, 15, sec_angular)

# ---------------------------------------------------------------- double row angular contact ball bearing


def sec_angular2(p, Y, show):
    ring(p, [(0, 0.72), (1, 0.72), (1, 1), (0, 1)], Y, show)
    ring(p, [(0, 0), (1, 0), (1, 0.28), (0, 0.28)], Y, show)
    for xc in (0.27, 0.73):
        ball(p, xc, 0.5, "MIN(User.H*0.25,Width*0.2)", Y, show)
    # Drucklinien unter 30° in O-Anordnung
    p.thin([("Width*0.27+User.H*0.21", Y("User.H*0.864")), ("Width*0.27-User.H*0.21", Y("User.H*0.136"))],
           [("Width*0.73-User.H*0.21", Y("User.H*0.864")), ("Width*0.73+User.H*0.21", Y("User.H*0.136"))], show=show)


bearing(
    "Double row angular contact ball bearing", "angular_ball_bearing_double",
    T("Schrägkugellager zweireihig", "Double row angular contact ball bearing", "Rodamiento de dos hileras de bolas de contacto angular",
      "Cuscinetto obliquo a due corone di sfere", "Roulement à deux rangées de billes à contact oblique"),
    T("Zweireihiges Schrägkugellager im Schnitt oder vereinfacht nach ISO 8826-1, maßstäblich aus Bohrung d, Außendurchmesser D und Breite B.",
      "Double row angular contact ball bearing in section or simplified to ISO 8826-1, to scale from bore d, outside diameter D and width B.",
      "Rodamiento de dos hileras de bolas de contacto angular en sección o simplificado según ISO 8826-1, a escala según d, D y B.",
      "Cuscinetto obliquo a due corone di sfere in sezione o semplificato secondo ISO 8826-1, in scala da d, D e B.",
      "Roulement à deux rangées de billes à contact oblique en coupe ou simplifié selon l'ISO 8826-1, à l'échelle selon d, D et B."),
    T("Schrägkugellager zweireihig, Kugellager, Wälzlager, DIN 628-3, 3205, ISO 8826, Schrägkugell. (dopp.)",
      "double row angular contact ball bearing, ball bearing, rolling bearing, DIN 628-3, 3205, ISO 8826",
      "rodamiento de dos hileras, contacto angular, rodamiento de bolas, DIN 628-3, 3205, ISO 8826",
      "cuscinetto a due corone, obliquo a sfere, cuscinetto volvente, DIN 628-3, 3205, ISO 8826",
      "roulement à deux rangées, contact oblique, roulement à billes, DIN 628-3, 3205, ISO 8826"),
    "Schrägkugellager zweireihig (ISO 8826-1; Voreinstellung 3205 nach DIN 628-3: 25 x 52 x 20,6): zwei Kugeln je Hälfte\n"
    "im Teil Cover, die Drucklinien unter 30° in O-Anordnung dünn.  Visio: Schrägkugell. (dopp.)",
    25, 52, 20.6, sec_angular2)

# ---------------------------------------------------------------- self-aligning ball bearing
SPHERE = [("RS", "User.DI*0.5+User.H*0.72", None, "Radius der Hohlkugel (Laufbahn des Außenrings) um die Lagermitte"),
          ("RE", "MAX(User.H*0.4,SQRT(MAX(0,POW(User.RS,2)-POW(Width*0.5,2)))-User.DI*0.5)", None,
           "Abstand der Laufbahn von der Bohrung an den Stirnseiten"),
          ("RB", "MAX(User.H*0.3,SQRT(MAX(0,POW(User.DI*0.5+User.H*0.5,2)-POW(Width*0.25,2)))-User.DI*0.5)", None,
           "Abstand der Kugelmitten von der Bohrung")]


def sec_self_aligning(p, Y, show):
    ring(p, [(0, 1), (1, 1), (1, "User.RE"), (0, "User.RE", 0.5, 0.72)], Y, show)   # Außenring mit kugeliger Laufbahn
    ring(p, [(0, 0), (1, 0), (1, 0.28), (0, 0.28)], Y, show)
    for xc in (0.25, 0.75):
        ball(p, xc, "User.RB", "MIN(User.H*0.24,Width*0.24)", Y, show)


bearing(
    "Self-aligning ball bearing", "self_aligning_ball_bearing",
    T("Pendelkugellager", "Self-aligning ball bearing", "Rodamiento de bolas a rótula", "Cuscinetto orientabile a sfere",
      "Roulement à rotule sur billes"),
    T("Pendelkugellager mit kugeliger Außenringlaufbahn im Schnitt oder vereinfacht nach ISO 8826-1, maßstäblich aus d, D und B.",
      "Self-aligning ball bearing with a spherical outer raceway in section or simplified to ISO 8826-1, to scale from d, D and B.",
      "Rodamiento de bolas a rótula con camino exterior esférico en sección o simplificado según ISO 8826-1, a escala según d, D y B.",
      "Cuscinetto orientabile a sfere con pista esterna sferica in sezione o semplificato secondo ISO 8826-1, in scala da d, D e B.",
      "Roulement à rotule sur billes, piste extérieure sphérique, en coupe ou simplifié selon l'ISO 8826-1, à l'échelle selon d, D et B."),
    T("Pendelkugellager, Kugellager, Wälzlager, DIN 630, 1205, ISO 8826, Pendelkugell. (dopp.)",
      "self-aligning ball bearing, ball bearing, rolling bearing, DIN 630, 1205, ISO 8826",
      "rodamiento a rótula, rodamiento de bolas, rodamiento, DIN 630, 1205, ISO 8826",
      "cuscinetto orientabile, cuscinetto a sfere, cuscinetto volvente, DIN 630, 1205, ISO 8826",
      "roulement à rotule, roulement à billes, roulement, DIN 630, 1205, ISO 8826"),
    "Pendelkugellager zweireihig (ISO 8826-1; Voreinstellung 1205 nach DIN 630: 25 x 52 x 15): die Laufbahn des\n"
    "Außenrings ein Kreisbogen um die Lagermitte auf der Achse (Hohlkugel), zwei Kugeln je Hälfte auf dem Kreis um\n"
    "dieselbe Mitte im Teil Cover.  Visio: Pendelkugell. (dopp.)",
    25, 52, 15, sec_self_aligning, user=SPHERE)

# ---------------------------------------------------------------- thrust ball bearing


def sec_thrust(p, Y, show):
    ring(p, [(0, 0), (0.34, 0), (0.34, 0.88), (0, 0.88)], Y, show)    # Wellenscheibe
    ring(p, [(0.66, 0.12), (1, 0.12), (1, 1), (0.66, 1)], Y, show)    # Gehäusescheibe
    ball(p, 0.5, 0.5, "MIN(User.H*0.3,Width*0.3)", Y, show)


bearing(
    "Thrust ball bearing", "thrust_ball_bearing",
    T("Axial-Rillenkugellager", "Thrust ball bearing", "Rodamiento axial de bolas", "Cuscinetto assiale a sfere", "Butée à billes"),
    T("Einseitig wirkendes Axial-Rillenkugellager im Schnitt oder vereinfacht nach ISO 8826-1, maßstäblich aus d, D und Bauhöhe T.",
      "Single direction thrust ball bearing in section or simplified to ISO 8826-1, to scale from d, D and height T.",
      "Rodamiento axial de bolas de simple efecto en sección o simplificado según ISO 8826-1, a escala según d, D y altura T.",
      "Cuscinetto assiale a sfere a semplice effetto in sezione o semplificato secondo ISO 8826-1, in scala da d, D e altezza T.",
      "Butée à billes à simple effet en coupe ou simplifiée selon l'ISO 8826-1, à l'échelle selon d, D et hauteur T."),
    T("Axial-Rillenkugellager, Axiallager, Kugelspurlager, Wälzlager, DIN 711, 51105, ISO 8826, Kugelspurla…",
      "thrust ball bearing, thrust bearing, axial bearing, rolling bearing, DIN 711, 51105, ISO 8826",
      "rodamiento axial de bolas, rodamiento axial, rodamiento, DIN 711, 51105, ISO 8826",
      "cuscinetto assiale a sfere, reggispinta, cuscinetto volvente, DIN 711, 51105, ISO 8826",
      "butée à billes, butée, roulement axial, DIN 711, 51105, ISO 8826"),
    "Axial-Rillenkugellager einseitig wirkend (ISO 8826-1; Voreinstellung 51105 nach DIN 711: d 25, D 42, T 11): Breite\n"
    "der Zeichnung = Bauhöhe T, Wellenscheibe links (Bohrung d), Gehäusescheibe rechts (Außendurchmesser D), Kugel im\n"
    "Teil Cover.  Visio: Kugelspurla…",
    25, 42, 11, sec_thrust, width=HEIGHT_T)

# ---------------------------------------------------------------- cylindrical roller bearing


def sec_cylindrical(p, Y, show):
    ring(p, [(0, 1), (1, 1), (1, 0.5), (0.85, 0.5), (0.85, 0.72), (0.15, 0.72), (0.15, 0.5), (0, 0.5)], Y, show)   # Außenring mit Borden
    ring(p, [(0, 0), (1, 0), (1, 0.28), (0, 0.28)], Y, show)                                                       # Innenring ohne Borde (NU)
    roller(p, [(0.18, 0.28), (0.82, 0.28), (0.82, 0.72), (0.18, 0.72)], Y, show)


bearing(
    "Cylindrical roller bearing", "cylindrical_roller_bearing",
    T("Zylinderrollenlager", "Cylindrical roller bearing", "Rodamiento de rodillos cilíndricos", "Cuscinetto a rulli cilindrici",
      "Roulement à rouleaux cylindriques"),
    T("Einreihiges Zylinderrollenlager (Bauform NU) im Schnitt oder vereinfacht nach ISO 8826-1, maßstäblich aus d, D und B.",
      "Single row cylindrical roller bearing (type NU) in section or simplified to ISO 8826-1, to scale from d, D and B.",
      "Rodamiento de una hilera de rodillos cilíndricos (tipo NU) en sección o simplificado según ISO 8826-1, a escala según d, D y B.",
      "Cuscinetto a una corona di rulli cilindrici (tipo NU) in sezione o semplificato secondo ISO 8826-1, in scala da d, D e B.",
      "Roulement à une rangée de rouleaux cylindriques (type NU) en coupe ou simplifié selon l'ISO 8826-1, à l'échelle selon d, D et B."),
    T("Zylinderrollenlager, Rollenlager, Wälzlager, DIN 5412, NU 205, ISO 8826, Zylinderrolle",
      "cylindrical roller bearing, roller bearing, rolling bearing, DIN 5412, NU 205, ISO 8826",
      "rodamiento de rodillos cilíndricos, rodamiento de rodillos, DIN 5412, NU 205, ISO 8826",
      "cuscinetto a rulli cilindrici, cuscinetto a rulli, DIN 5412, NU 205, ISO 8826",
      "roulement à rouleaux cylindriques, roulement à rouleaux, DIN 5412, NU 205, ISO 8826"),
    "Zylinderrollenlager einreihig (ISO 8826-1; Voreinstellung NU 205 nach DIN 5412-1: 25 x 52 x 15): Außenring mit zwei\n"
    "Borden, Innenring ohne Borde, die Rolle als Rechteck im Teil Cover.  Visio: Zylinderrolle.",
    25, 52, 15, sec_cylindrical)

# ---------------------------------------------------------------- double row cylindrical roller bearing


def sec_cylindrical2(p, Y, show):
    ring(p, [(0, 0.72), (1, 0.72), (1, 1), (0, 1)], Y, show)                                       # Außenring ohne Borde (NN)
    ring(p, [(0, 0), (1, 0), (1, 0.5), (0.9, 0.5), (0.9, 0.28), (0.55, 0.28), (0.55, 0.5), (0.45, 0.5),
             (0.45, 0.28), (0.1, 0.28), (0.1, 0.5), (0, 0.5)], Y, show)                             # Innenring mit drei Borden
    for x0, x1 in ((0.12, 0.43), (0.57, 0.88)):
        roller(p, [(x0, 0.28), (x1, 0.28), (x1, 0.72), (x0, 0.72)], Y, show)


bearing(
    "Double row cylindrical roller bearing", "cylindrical_roller_bearing_double",
    T("Zylinderrollenlager zweireihig", "Double row cylindrical roller bearing", "Rodamiento de dos hileras de rodillos cilíndricos",
      "Cuscinetto a due corone di rulli cilindrici", "Roulement à deux rangées de rouleaux cylindriques"),
    T("Zweireihiges Zylinderrollenlager (Bauform NN) im Schnitt oder vereinfacht nach ISO 8826-1, maßstäblich aus d, D und B.",
      "Double row cylindrical roller bearing (type NN) in section or simplified to ISO 8826-1, to scale from d, D and B.",
      "Rodamiento de dos hileras de rodillos cilíndricos (tipo NN) en sección o simplificado según ISO 8826-1, a escala según d, D y B.",
      "Cuscinetto a due corone di rulli cilindrici (tipo NN) in sezione o semplificato secondo ISO 8826-1, in scala da d, D e B.",
      "Roulement à deux rangées de rouleaux cylindriques (type NN) en coupe ou simplifié selon l'ISO 8826-1, à l'échelle selon d, D et B."),
    T("Zylinderrollenlager zweireihig, Rollenlager, Wälzlager, DIN 5412-4, NN 3005, ISO 8826, Zylinderroll… (dop.)",
      "double row cylindrical roller bearing, roller bearing, rolling bearing, DIN 5412-4, NN 3005, ISO 8826",
      "rodamiento de dos hileras de rodillos, rodillos cilíndricos, DIN 5412-4, NN 3005, ISO 8826",
      "cuscinetto a due corone di rulli, rulli cilindrici, DIN 5412-4, NN 3005, ISO 8826",
      "roulement à deux rangées de rouleaux, rouleaux cylindriques, DIN 5412-4, NN 3005, ISO 8826"),
    "Zylinderrollenlager zweireihig (ISO 8826-1; Voreinstellung NN 3005 nach DIN 5412-4: 25 x 47 x 16): Innenring mit drei\n"
    "Borden, Außenring ohne Borde, zwei Rollen je Hälfte im Teil Cover.  Visio: Zylinderroll… (dop.)",
    25, 47, 16, sec_cylindrical2)

# ---------------------------------------------------------------- tapered roller bearing


def sec_tapered(p, Y, show):
    # Innenring (Kegel) 0,92 T breit mit großem Bord links, Außenring (Schale) 0,8 T breit rechts
    ring(p, [(0, 0), (0.92, 0), (0.92, 0.31), (0.84, 0.31), (0.84, 0.26), (0.12, 0.36), (0.12, 0.45), (0, 0.45)], Y, show)
    ring(p, [(0.2, 1), (1, 1), (1, 0.517), (0.2, 0.722)], Y, show)
    # die Rolle zwischen den Laufbahnen, ihre Stirnseiten rechtwinklig zur Rollenachse (etwa 9° geneigt)
    roller(p, [(0.13, 0.3586), (0.82, 0.2628), (0.86, 0.553), (0.18, 0.727)], Y, show)


bearing(
    "Tapered roller bearing", "tapered_roller_bearing",
    T("Kegelrollenlager", "Tapered roller bearing", "Rodamiento de rodillos cónicos", "Cuscinetto a rulli conici", "Roulement à rouleaux coniques"),
    T("Einreihiges Kegelrollenlager im Schnitt oder vereinfacht nach ISO 8826-1, maßstäblich aus Bohrung d, Außendurchmesser D und Gesamtbreite T.",
      "Single row tapered roller bearing in section or simplified to ISO 8826-1, to scale from bore d, outside diameter D and overall width T.",
      "Rodamiento de una hilera de rodillos cónicos en sección o simplificado según ISO 8826-1, a escala según d, D y anchura total T.",
      "Cuscinetto a una corona di rulli conici in sezione o semplificato secondo ISO 8826-1, in scala da d, D e larghezza totale T.",
      "Roulement à une rangée de rouleaux coniques en coupe ou simplifié selon l'ISO 8826-1, à l'échelle selon d, D et largeur totale T."),
    T("Kegelrollenlager, Rollenlager, Wälzlager, DIN 720, ISO 355, 30205, ISO 8826, Kegelrollen",
      "tapered roller bearing, taper roller bearing, roller bearing, DIN 720, ISO 355, 30205, ISO 8826",
      "rodamiento de rodillos cónicos, rodamiento de rodillos, DIN 720, ISO 355, 30205, ISO 8826",
      "cuscinetto a rulli conici, cuscinetto a rulli, DIN 720, ISO 355, 30205, ISO 8826",
      "roulement à rouleaux coniques, roulement à rouleaux, DIN 720, ISO 355, 30205, ISO 8826"),
    "Kegelrollenlager einreihig (ISO 8826-1; Voreinstellung 30205 nach DIN 720 / ISO 355: d 25, D 52, T 16,25): Breite der\n"
    "Zeichnung = Gesamtbreite T, Innenring B = 0,92 T und Außenring C = 0,8 T (Deutung: Verhältnisse der Reihe 302),\n"
    "großer Bord und große Rollenstirn links, die Rolle als Trapez zwischen den geneigten Laufbahnen im Teil Cover.\n"
    "Visio: Kegelrollen.",
    25, 52, 16.25, sec_tapered, width=WIDTH_T)

# ---------------------------------------------------------------- needle roller bearing


def sec_needle(p, Y, show):
    ring(p, [(0, 1), (1, 1), (1, 0.45), (0.92, 0.45), (0.92, 0.62), (0.08, 0.62), (0.08, 0.45), (0, 0.45)], Y, show)
    ring(p, [(0, 0), (1, 0), (1, 0.3), (0, 0.3)], Y, show)
    roller(p, [(0.1, 0.3), (0.9, 0.3), (0.9, 0.62), (0.1, 0.62)], Y, show)


bearing(
    "Needle roller bearing", "needle_roller_bearing",
    T("Nadellager", "Needle roller bearing", "Rodamiento de agujas", "Cuscinetto a rullini", "Roulement à aiguilles"),
    T("Nadellager mit Innenring im Schnitt oder vereinfacht nach ISO 8826-1, maßstäblich aus Bohrung d, Außendurchmesser D und Breite B.",
      "Needle roller bearing with inner ring in section or simplified to ISO 8826-1, to scale from bore d, outside diameter D and width B.",
      "Rodamiento de agujas con aro interior en sección o simplificado según ISO 8826-1, a escala según d, D y B.",
      "Cuscinetto a rullini con anello interno in sezione o semplificato secondo ISO 8826-1, in scala da d, D e B.",
      "Roulement à aiguilles avec bague intérieure en coupe ou simplifié selon l'ISO 8826-1, à l'échelle selon d, D et B."),
    T("Nadellager, Nadelrollenlager, Wälzlager, DIN 617, NA 4905, ISO 8826, Nadellager",
      "needle roller bearing, needle bearing, rolling bearing, DIN 617, NA 4905, ISO 8826",
      "rodamiento de agujas, rodamiento, DIN 617, NA 4905, ISO 8826",
      "cuscinetto a rullini, cuscinetto ad aghi, DIN 617, NA 4905, ISO 8826",
      "roulement à aiguilles, roulement, DIN 617, NA 4905, ISO 8826"),
    "Nadellager mit Innenring (ISO 8826-1; Voreinstellung NA 4905 nach DIN 617: 25 x 42 x 17): Außenring mit Borden,\n"
    "die Nadel als langes flaches Rechteck im Teil Cover.  Visio: Nadellager.",
    25, 42, 17, sec_needle)

# ---------------------------------------------------------------- spherical roller bearing
SPHERE2 = [("RS", "User.DI*0.5+User.H*0.74", None, "Radius der Hohlkugel (Laufbahn des Außenrings) um die Lagermitte"),
           ("RE", "MAX(User.H*0.45,SQRT(MAX(0,POW(User.RS,2)-POW(Width*0.5,2)))-User.DI*0.5)", None,
            "Abstand der Laufbahn von der Bohrung an den Stirnseiten")]


def sec_spherical(p, Y, show):
    ring(p, [(0, 1), (1, 1), (1, "User.RE"), (0, "User.RE", 0.5, 0.74)], Y, show)   # Außenring mit kugeliger Laufbahn
    ring(p, [(0, 0), (1, 0), (1, 0.36), (0.93, 0.36), (0.93, 0.3), (0.07, 0.3), (0.07, 0.36), (0, 0.36)], Y, show)
    # zwei tonnenförmige Rollen, ihre Achsen zur Lagermitte hin geneigt
    roller(p, [(0.08, 0.3), (0.46, 0.36, 0.27, 0.3), (0.46, 0.7), (0.08, 0.64, 0.27, 0.7)], Y, show)
    roller(p, [(0.92, 0.3), (0.54, 0.36, 0.73, 0.3), (0.54, 0.7), (0.92, 0.64, 0.73, 0.7)], Y, show)


bearing(
    "Spherical roller bearing", "spherical_roller_bearing",
    T("Pendelrollenlager", "Spherical roller bearing", "Rodamiento de rodillos a rótula", "Cuscinetto orientabile a rulli",
      "Roulement à rotule sur rouleaux"),
    T("Zweireihiges Pendelrollenlager mit Tonnenrollen im Schnitt oder vereinfacht nach ISO 8826-1, maßstäblich aus d, D und B.",
      "Double row spherical roller bearing with barrel rollers in section or simplified to ISO 8826-1, to scale from d, D and B.",
      "Rodamiento de dos hileras de rodillos a rótula en sección o simplificado según ISO 8826-1, a escala según d, D y B.",
      "Cuscinetto orientabile a due corone di rulli a botte in sezione o semplificato secondo ISO 8826-1, in scala da d, D e B.",
      "Roulement à rotule sur deux rangées de rouleaux en tonneau, en coupe ou simplifié selon l'ISO 8826-1, à l'échelle selon d, D et B."),
    T("Pendelrollenlager, Tonnenlager, Rollenlager, Wälzlager, DIN 635-2, 22205, ISO 8826, Tonnenlager (dop.)",
      "spherical roller bearing, barrel roller bearing, roller bearing, DIN 635-2, 22205, ISO 8826",
      "rodamiento de rodillos a rótula, rodillos a rótula, DIN 635-2, 22205, ISO 8826",
      "cuscinetto orientabile a rulli, rulli a botte, DIN 635-2, 22205, ISO 8826",
      "roulement à rotule sur rouleaux, rouleaux en tonneau, DIN 635-2, 22205, ISO 8826"),
    "Pendelrollenlager zweireihig (ISO 8826-1; Voreinstellung 22205 nach DIN 635-2: 25 x 52 x 18): Außenringlaufbahn als\n"
    "Kreisbogen um die Lagermitte, Innenring mit Seitenborden, je Hälfte zwei Tonnenrollen (gewölbte Mantellinien), ihre\n"
    "Achsen leicht zur Lagermitte geneigt, im Teil Cover.  Visio: Tonnenlager (dop.)",
    25, 52, 18, sec_spherical, user=SPHERE2)

# ================================================================ springs, form elements
VIEW2 = lambda de, en, es, it, fr: dict(VIEW, format=T(de, en, es, it, fr))  # noqa: E731


def menu_rows(p, prop, menu, opts, user):
    """a list's submenu: one row per entry, checked where User.<user> is its index"""
    p.actions.append({"name": prop, "menu": menu})
    for k, opt in enumerate(opts):
        p.actions.append({"name": f"{prop}{k}", "action": f'SETF(GETREF(Prop.{prop}),"INDEX({k},Prop.{prop}.Format)")',
                          "checked": f"User.{user}={k}", "flyout": True, "menu": opt})


def wavy(x, y0, y1, amp):
    """a freehand break line (ISO 128, line 01.1) from (x, y0) to (x, y1): three arcs; the points
    after the first"""
    d = f"({y1}-({y0}))"
    return [(x, f"{y0}+{d}*0.38", f"{x}+{amp}", f"{y0}+{d}*0.18"),
            (x, f"{y0}+{d}*0.75", f"{x}-{amp}*0.8", f"{y0}+{d}*0.57"),
            (x, y1, f"{x}+{amp}*0.6", f"{y0}+{d}*0.88")]


AMP = "MIN(Height*0.06,1.5 mm)"

# ---------------------------------------------------------------- tension spring with loops
NMAX = 30
ts = Part(
    "Tension spring", "tension_spring",
    T("Zugfeder mit Ösen", "Tension spring with loops", "Resorte de tracción con ojales", "Molla di trazione con occhielli",
      "Ressort de traction à anneaux"),
    T("Zylindrische Schraubenzugfeder mit ganzen deutschen Ösen nach ISO 2162-1 in Ansicht oder vereinfacht, maßstäblich aus Außendurchmesser, Draht und Windungen.",
      "Cylindrical helical tension spring with full loops to ISO 2162-1 in view or simplified, to scale from outside diameter, wire and coils.",
      "Resorte helicoidal de tracción con ojales completos según ISO 2162-1 en vista o simplificado, a escala según diámetro, alambre y espiras.",
      "Molla elicoidale di trazione con occhielli interi secondo ISO 2162-1 in vista o semplificata, in scala da diametro, filo e spire.",
      "Ressort hélicoïdal de traction à anneaux entiers selon l'ISO 2162-1 en vue ou simplifié, à l'échelle selon diamètre, fil et spires."),
    T("Zugfeder, Schraubenzugfeder, Feder, Öse, Federhaken, ISO 2162, DIN EN 13906-2",
      "tension spring, extension spring, helical spring, loop, spring hook, ISO 2162",
      "resorte de tracción, muelle de tracción, resorte, ojal, gancho, ISO 2162",
      "molla di trazione, molla elicoidale, occhiello, gancio, ISO 2162",
      "ressort de traction, ressort hélicoïdal, anneau, crochet, ISO 2162"),
    "User.LK+2*User.DM", "User.DA",
    "Zugfeder mit ganzen deutschen Ösen (ISO 2162-1, Ösen nach DIN EN 13906-2): Windungen dicht an dicht (Steigung =\n"
    "Drahtdurchmesser d), Körperlänge (n + 1) d; die Öse je Ende als Kreis des mittleren Durchmessers Dm = De - d auf der\n"
    "Achse, an den Körper anschließend (Deutung: Öse in der Zeichenebene gedreht).  Ansicht: je Windung die Schräge vorn\n"
    "sichtbar, hinten dünn; vereinfacht: Zickzack.  Bis 30 Windungen.  Visio: Federhaken.",
    size=None,
    user=[("V", "MAX(0,LOOKUP(Prop.View,Prop.View.Format))", None, "0 Ansicht, 1 vereinfacht"),
          ("DA", "MAX(Prop.Outer*1 mm,2 mm)", None, "Außendurchmesser De"), ("DW", "MIN(MAX(Prop.Wire*1 mm,0.1 mm),User.DA*0.3)", None, "Drahtdurchmesser d"),
          ("N", f"MAX(1,MIN({NMAX},INT(Prop.Coils)))", None, "Windungen (1 bis 30)"), ("DM", "User.DA-User.DW", None, "mittlerer Durchmesser, Durchmesser der Öse"),
          ("LK", "(User.N+1)*User.DW", None, "Körperlänge")],
    props=[num("Outer", T("Außendurchmesser De (mm)", "Outside diameter De (mm)", "Diámetro exterior De (mm)", "Diametro esterno De (mm)",
                          "Diamètre extérieur De (mm)"),
               T("Außendurchmesser der Feder", "Outside diameter of the spring", "Diámetro exterior del resorte", "Diametro esterno della molla",
                 "Diamètre extérieur du ressort"), "16"),
           num("Wire", T("Drahtdurchmesser d (mm)", "Wire diameter d (mm)", "Diámetro del alambre d (mm)", "Diametro del filo d (mm)",
                         "Diamètre du fil d (mm)"),
               T("Durchmesser des Federdrahts", "Diameter of the spring wire", "Diámetro del alambre", "Diametro del filo", "Diamètre du fil"), "2"),
           num("Coils", T("Windungen n", "Coils n", "Espiras n", "Spire n", "Spires n"),
               T("Zahl der federnden Windungen (1 bis 30)", "Number of active coils (1 to 30)", "Número de espiras activas (1 a 30)",
                 "Numero di spire attive (da 1 a 30)", "Nombre de spires actives (1 à 30)"), "10"),
           VIEW2("Ansicht;Vereinfacht", "View;Simplified", "Vista;Simplificada", "Vista;Semplificata", "Vue;Simplifiée")],
)
X0 = "User.DM+User.DW*0.5"
front, back = [], []
for k in range(NMAX):
    x0 = f"{X0}+MIN({k},User.N)*User.DW"
    x1 = f"{X0}+MIN({k}+0.5,User.N)*User.DW"
    x2 = f"{X0}+MIN({k}+1,User.N)*User.DW"
    front.append([(x0, 0), (x1, "Height")])
    back.append([(x1, "Height"), (x2, 0)])
ts.lines(*front, show="User.V=0")
ts.thin(*back, show="User.V=0")
zz = [("User.DM", MID)]
for k in range(NMAX):
    zz.append((f"User.DM+MIN({k}+0.25,User.N)*User.LK/User.N", f"IF({k}<User.N,Height,{MID})"))
    zz.append((f"User.DM+MIN({k}+0.75,User.N)*User.LK/User.N", f"IF({k}<User.N,0,{MID})"))
zz.append(("Width-User.DM", MID))
ts.lines(zz, show="User.V=1")
ts.circle("User.DM*0.5", MID, "User.DM*0.5", fill=False)
ts.circle("Width-User.DM*0.5", MID, "User.DM*0.5", fill=False)
ts.axis([("-2 mm", MID), ("Width+2 mm", MID)])
menu_rows(ts, "View", VIEW_MENU, [T("Ansicht", "View", "Vista", "Vista", "Vue"),
                                  T("Vereinfacht", "Simplified", "Simplificada", "Semplificata", "Simplifiée")], "V")
add(ts)

# ---------------------------------------------------------------- tapered shaft end with taper indication
tp = Part(
    "Tapered shaft end", "tapered_shaft",
    T("Kegeliges Wellenende", "Tapered shaft end", "Extremo de eje cónico", "Estremità d'albero conica", "Bout d'arbre conique"),
    T("Kegeliges Wellenende mit Kegelangabe nach ISO 3040 (Symbol und Verhältnis 1:x an der Bezugslinie), maßstäblich aus Durchmesser, Kegellänge und Kegelverhältnis.",
      "Tapered shaft end with taper indication to ISO 3040 (symbol and ratio 1:x on the reference line), to scale from diameter, taper length and ratio.",
      "Extremo de eje cónico con indicación de conicidad según ISO 3040 (símbolo y relación 1:x), a escala según diámetro, longitud y conicidad.",
      "Estremità d'albero conica con indicazione di conicità secondo ISO 3040 (simbolo e rapporto 1:x), in scala da diametro, lunghezza e conicità.",
      "Bout d'arbre conique avec indication de conicité selon l'ISO 3040 (symbole et rapport 1:x), à l'échelle selon diamètre, longueur et conicité."),
    T("Kegel, Wellenende, Kegelangabe, Kegelverhältnis, ISO 3040, ISO 775, Kegelwelle",
      "taper, cone, shaft end, taper indication, rate of taper, ISO 3040, ISO 775",
      "cono, extremo de eje, conicidad, indicación de conicidad, ISO 3040, ISO 775",
      "cono, estremità d'albero, conicità, indicazione di conicità, ISO 3040, ISO 775",
      "cône, bout d'arbre, conicité, indication de conicité, ISO 3040, ISO 775"),
    "User.LS+User.LT", "User.DD",
    "Kegeliges Wellenende (ISO 3040 Kegelangabe; Kegel 1:10 wie ISO 775 voreingestellt): Wellenstück d mit Bruchlinie\n"
    "links, Länge d/2, daran der Kegel der Länge l bis d - l/x; die Kegelangabe ist die Beschriftung (Feld aus dem\n"
    "Verhältnis) auf einer dünnen Bezugslinie mit dem Kegelsymbol davor (Dreieck, Spitze zum kleinen Durchmesser, die\n"
    "Bezugslinie durch seine Mitte: Deutung des Bilds in ISO 3040) und einer Hinweislinie mit Pfeil auf die Mantellinie;\n"
    "der gelbe Punkt verschiebt die Angabe.  Visio: Kegelwelle.",
    size=None, label=("Width*0.75", "Height+4 mm+TxtHeight*0.5"),
    text={l: "1:{fld 0}" for l in ("de", "en", "es", "it", "fr")},
    fields=[{"value": "User.X", "format": q("0"), "type": 2}],
    user=[("DD", "MAX(Prop.Diam*1 mm,1 mm)", None, "großer Durchmesser d"), ("LT", "MAX(Prop.TLength*1 mm,1 mm)", None, "Kegellänge l"),
          ("X", "MAX(1,Prop.Ratio)", None, "Kegelverhältnis 1:x"), ("DS", "MAX(User.DD-User.LT/User.X,User.DD*0.1)", None, "kleiner Durchmesser"),
          ("LS", "User.DD*0.5", None, "Länge des zylindrischen Wellenstücks"), ("SW", "TxtHeight*1.3", None, "Platz des Kegelsymbols")],
    props=[num("Diam", T("Durchmesser d (mm)", "Diameter d (mm)", "Diámetro d (mm)", "Diametro d (mm)", "Diamètre d (mm)"),
               T("Durchmesser der Welle am großen Kegelende", "Shaft diameter at the large end of the taper", "Diámetro del eje en el extremo mayor",
                 "Diametro dell'albero all'estremità maggiore", "Diamètre de l'arbre au grand bout du cône"), "20"),
           num("TLength", T("Kegellänge l (mm)", "Taper length l (mm)", "Longitud del cono l (mm)", "Lunghezza del cono l (mm)",
                            "Longueur du cône l (mm)"),
               T("Länge des Kegels", "Length of the taper", "Longitud del cono", "Lunghezza del cono", "Longueur du cône"), "30"),
           num("Ratio", T("Kegelverhältnis 1:x", "Rate of taper 1:x", "Conicidad 1:x", "Conicità 1:x", "Conicité 1:x"),
               T("x in 1:x (Durchmesserabnahme 1 mm auf x mm Länge)", "x in 1:x (diameter falls 1 mm over x mm)", "x en 1:x (el diámetro baja 1 mm en x mm)",
                 "x in 1:x (il diametro cala di 1 mm su x mm)", "x dans 1:x (le diamètre diminue de 1 mm sur x mm)"), "10")],
)
tp.body([(0, 0), ("User.LS", 0), ("Width", f"{MID}-User.DS*0.5"), ("Width", f"{MID}+User.DS*0.5"), ("User.LS", "Height"), (0, "Height")]
        + wavy(0, "Height", 0, AMP), noline=True)
tp.lines([(0, "Height"), ("User.LS", "Height"), ("Width", f"{MID}+User.DS*0.5"), ("Width", f"{MID}-User.DS*0.5"), ("User.LS", 0), (0, 0)],
         [("User.LS", 0), ("User.LS", "Height")])
tp.thin([(0, "Height")] + wavy(0, "Height", 0, AMP))
tp.axis([("-2 mm", MID), ("Width+2 mm", MID)])
tp.designation("User.LS+User.LT*0.5", f"{MID}+(User.DD+User.DS)*0.25", sym="User.SW")
# das Kegelsymbol: Dreieck auf der Bezugslinie, die Spitze zum kleinen Durchmesser (rechts)
tp.thin([("User.RL+User.SW*0.1", "User.RY-TxtHeight*0.25"), ("User.RL+User.SW*0.85", "User.RY"),
         ("User.RL+User.SW*0.1", "User.RY+TxtHeight*0.25"), ("User.RL+User.SW*0.1", "User.RY-TxtHeight*0.25")])
add(tp)

# ---------------------------------------------------------------- keys after DIN 6885-1 / DIN 6886
KEYS = ["4×4", "5×5", "6×6", "8×7", "10×8", "12×8", "14×9", "16×10", "18×11", "20×12", "22×14", "25×14"]
KEY_B = [4, 5, 6, 8, 10, 12, 14, 16, 18, 20, 22, 25]
KEY_H = [4, 5, 6, 7, 8, 8, 9, 10, 11, 12, 14, 14]
KEY_TEXT = (T("Größe b × h", "Size b × h", "Tamaño b × h", "Dimensione b × h", "Taille b × h"),
            T("Breite × Höhe der Feder bzw. des Keils (DIN 6885-1, DIN 6886)", "Width × height of the key (DIN 6885-1, DIN 6886)",
              "Anchura × altura de la chaveta (DIN 6885-1, DIN 6886)", "Larghezza × altezza della chiavetta (DIN 6885-1, DIN 6886)",
              "Largeur × hauteur de la clavette (DIN 6885-1, DIN 6886)"),
            T("Größe b × h", "Size b × h", "Tamaño b × h", "Dimensione b × h", "Taille b × h"))

tk = Part(
    "Taper key", "taper_key",
    T("Treibkeil", "Taper key", "Chaveta de cuña", "Chiavetta a cuneo", "Clavette inclinée"),
    T("Treibkeil nach DIN 6886 in Seitenansicht mit der Neigung 1:100 und ihrer Angabe (Neigungssymbol und Verhältnis), maßstäblich aus Größe b × h und Länge.",
      "Taper key to DIN 6886 in side view with its 1:100 slope and the slope indication (symbol and ratio), to scale from size b × h and length.",
      "Chaveta de cuña según DIN 6886 en vista lateral con la inclinación 1:100 y su indicación, a escala según b × h y longitud.",
      "Chiavetta a cuneo secondo DIN 6886 in vista laterale con l'inclinazione 1:100 e la sua indicazione, in scala da b × h e lunghezza.",
      "Clavette inclinée selon la DIN 6886 en vue de côté avec la pente 1:100 et son indication, à l'échelle selon b × h et longueur."),
    T("Treibkeil, Keil, Neigung, 1:100, DIN 6886, Keilverbindung",
      "taper key, key, slope, 1:100, DIN 6886, keyed joint",
      "chaveta de cuña, chaveta, inclinación, 1:100, DIN 6886",
      "chiavetta a cuneo, chiavetta, inclinazione, 1:100, DIN 6886",
      "clavette inclinée, clavette, pente, 1:100, DIN 6886"),
    "User.L", "User.HK",
    "Treibkeil (DIN 6886, Form B, Größen b x h wie DIN 6885-1): Seitenansicht, Höhe h am dicken Ende links, Rücken mit\n"
    "1:100 fallend; die Neigungsangabe ist die Beschriftung \"1:100\" auf einer dünnen Bezugslinie mit dem Neigungssymbol\n"
    "davor (rechtwinkliges Dreieck, fallend wie der Rücken: Deutung) und einer Hinweislinie mit Pfeil auf den Rücken.\n"
    "Visio: Treibkeil.",
    size=3, sizes=KEYS, size_text=KEY_TEXT, length=45, label=("Width*0.7", "Height+4 mm+TxtHeight*0.5"),
    text={l: "1:100" for l in ("de", "en", "es", "it", "fr")},
    user=[("B", table(KEY_B), None, "Breite b"), ("HK", table(KEY_H), None, "Höhe h (am dicken Ende)"),
          ("SW", "TxtHeight*1.3", None, "Platz des Neigungssymbols")],
)
tk.body([(0, 0), ("Width", 0), ("Width", "Height-User.L/100"), (0, "Height")])
tk.designation("Width*0.5", "Height-User.L/200", sym="User.SW")
tk.thin([("User.RL+User.SW*0.1", "User.RY+TxtHeight*0.4"), ("User.RL+User.SW*0.85", "User.RY"),
         ("User.RL+User.SW*0.1", "User.RY"), ("User.RL+User.SW*0.1", "User.RY+TxtHeight*0.4")])
add(tk)

pk = Part(
    "Parallel key round ends", "parallel_key",
    T("Passfeder rundstirnig", "Parallel key, round ends", "Chaveta paralela de extremos redondos", "Linguetta a estremità arrotondate",
      "Clavette parallèle à bouts ronds"),
    T("Passfeder Form A (rundstirnig) nach DIN 6885-1 in Draufsicht oder Seitenansicht, maßstäblich aus Größe b × h und Länge.",
      "Parallel key form A (round ends) to DIN 6885-1, top or side view, to scale from size b × h and length.",
      "Chaveta paralela forma A (extremos redondos) según DIN 6885-1, vista superior o lateral, a escala según b × h y longitud.",
      "Linguetta forma A (estremità arrotondate) secondo DIN 6885-1, vista dall'alto o laterale, in scala da b × h e lunghezza.",
      "Clavette parallèle forme A (bouts ronds) selon la DIN 6885-1, vue de dessus ou de côté, à l'échelle selon b × h et longueur."),
    T("Passfeder, rundstirnig, Form A, DIN 6885, ISO 2491, Runder Keil",
      "parallel key, feather key, round ends, form A, DIN 6885, key",
      "chaveta paralela, chaveta, extremos redondos, forma A, DIN 6885",
      "linguetta, chiavetta, estremità arrotondate, forma A, DIN 6885",
      "clavette parallèle, clavette, bouts ronds, forme A, DIN 6885"),
    "User.L", "IF(User.V=0,User.B,User.HK)",
    "Passfeder Form A rundstirnig (DIN 6885-1, b x h und Länge l): Draufsicht als Langloch b x l mit Halbkreisen an den\n"
    "Stirnseiten und Mittellinie, Seitenansicht als Rechteck l x h.  Visio: Runder Keil.",
    size=3, sizes=KEYS, size_text=KEY_TEXT, length=32,
    user=[("V", "MAX(0,LOOKUP(Prop.View,Prop.View.Format))", None, "0 Draufsicht, 1 Seitenansicht"),
          ("B", table(KEY_B), None, "Breite b"), ("HK", table(KEY_H), None, "Höhe h"), ("LL", "MAX(User.L,User.B)", None, "Länge, mindestens b")],
    props=[VIEW2("Draufsicht;Seitenansicht", "Top view;Side view", "Vista superior;Vista lateral", "Vista dall'alto;Vista laterale",
                 "Vue de dessus;Vue de côté")],
)
pk.w = "User.LL"
r = "Height*0.5"
pk.body([(r, 0), (f"Width-{r}", 0), (f"Width-{r}", "Height", "Width", MID), (r, "Height"), (r, 0, 0, MID)], show="User.V=0")
pk.body([(0, 0), ("Width", 0), ("Width", "Height"), (0, "Height")], show="User.V=1")
pk.axis([("-2 mm", MID), ("Width+2 mm", MID)], show="User.V=0")
menu_rows(pk, "View", VIEW_MENU, [T("Draufsicht", "Top view", "Vista superior", "Vista dall'alto", "Vue de dessus"),
                                  T("Seitenansicht", "Side view", "Vista lateral", "Vista laterale", "Vue de côté")], "V")
add(pk)

# ---------------------------------------------------------------- chamfer
DIAM = num("Diam", T("Durchmesser d (mm)", "Diameter d (mm)", "Diámetro d (mm)", "Diametro d (mm)", "Diamètre d (mm)"),
           T("Durchmesser der Welle", "Diameter of the shaft", "Diámetro del eje", "Diametro dell'albero", "Diamètre de l'arbre"), "20")
SLEN = num("SLength", T("Länge (mm)", "Length (mm)", "Longitud (mm)", "Lunghezza (mm)", "Longueur (mm)"),
           T("Gezeichnete Länge des Wellenstücks", "Drawn length of the shaft piece", "Longitud dibujada del tramo de eje",
             "Lunghezza disegnata del tratto d'albero", "Longueur dessinée du tronçon d'arbre"), "20")
ch = Part(
    "Chamfer", "chamfer",
    T("Fase", "Chamfer", "Chaflán", "Smusso", "Chanfrein"),
    T("Wellenende mit Fase 45° in Ansicht, maßstäblich aus Durchmesser, Länge und Fasenbreite; das Wellenstück endet links in einer Bruchlinie.",
      "Shaft end with a 45° chamfer, side view, to scale from diameter, length and chamfer width; the shaft piece ends in a break line on the left.",
      "Extremo de eje con chaflán a 45° en vista, a escala según diámetro, longitud y chaflán; a la izquierda una línea de rotura.",
      "Estremità d'albero con smusso a 45° in vista, in scala da diametro, lunghezza e smusso; a sinistra una linea di interruzione.",
      "Bout d'arbre avec chanfrein à 45° en vue, à l'échelle selon diamètre, longueur et chanfrein ; à gauche une ligne de rupture."),
    T("Fase, Kante, Wellenende, 45°, ISO 128, ISO 13715, angefaste Kante",
      "chamfer, bevel, edge, shaft end, 45°, ISO 128, ISO 13715",
      "chaflán, bisel, arista, extremo de eje, 45°, ISO 128",
      "smusso, bisello, spigolo, estremità d'albero, 45°, ISO 128",
      "chanfrein, biseau, arête, bout d'arbre, 45°, ISO 128"),
    "User.LL", "User.DD",
    "Fase (ISO 128; Fase c x 45° am Wellenende): Wellenstück d x Länge mit Bruchlinie links (dünn, Freihand), Fase c\n"
    "(höchstens 0,3 d) mit der sichtbaren Kante bei l - c.  Visio: Fase.",
    size=None,
    user=[("DD", "MAX(Prop.Diam*1 mm,1 mm)", None, "Durchmesser d"), ("LL", "MAX(Prop.SLength*1 mm,2 mm)", None, "Länge"),
          ("C", "MIN(MAX(Prop.Chamfer*1 mm,0.1 mm),User.DD*0.3,User.LL*0.5)", None, "Fasenbreite c")],
    props=[DIAM, SLEN,
           num("Chamfer", T("Fase c (mm)", "Chamfer c (mm)", "Chaflán c (mm)", "Smusso c (mm)", "Chanfrein c (mm)"),
               T("Breite der Fase unter 45°", "Width of the 45° chamfer", "Anchura del chaflán a 45°", "Larghezza dello smusso a 45°",
                 "Largeur du chanfrein à 45°"), "2")],
)
ch.body([(0, 0), ("Width-User.C", 0), ("Width", "User.C"), ("Width", "Height-User.C"), ("Width-User.C", "Height"), (0, "Height")]
        + wavy(0, "Height", 0, AMP), noline=True)
ch.lines([(0, "Height"), ("Width-User.C", "Height"), ("Width", "Height-User.C"), ("Width", "User.C"), ("Width-User.C", 0), (0, 0)],
         [("Width-User.C", 0), ("Width-User.C", "Height")])
ch.thin([(0, "Height")] + wavy(0, "Height", 0, AMP))
ch.axis([("-2 mm", MID), ("Width+2 mm", MID)])
add(ch)

# ---------------------------------------------------------------- undercut DIN 509
UC = [T(a, a.replace(",", "."), a, a, a) for a in ("0,4×0,2", "0,6×0,2", "0,6×0,3", "0,8×0,3", "1×0,2", "1×0,4", "1,2×0,2",
                                                    "1,6×0,3", "2,5×0,4", "4×0,5")]
UC_R = [0.4, 0.6, 0.6, 0.8, 1, 1, 1.2, 1.6, 2.5, 4]
UC_T1 = [0.2, 0.2, 0.3, 0.3, 0.2, 0.4, 0.2, 0.3, 0.4, 0.5]
UC_F = [2, 2, 2.5, 2.5, 2.5, 4, 2.5, 4, 5, 7]
UC_T2 = [0.1, 0.1, 0.2, 0.05, 0.1, 0.3, 0.1, 0.2, 0.3, 0.3]
FORM_OPTS = [T("Form E (Zylinderfläche)", "Form E (cylinder face)", "Forma E (superficie cilíndrica)", "Forma E (superficie cilindrica)",
               "Forme E (surface cylindrique)"),
             T("Form F (Zylinder- und Planfläche)", "Form F (cylinder and plane face)", "Forma F (superficie cilíndrica y plana)",
               "Forma F (superficie cilindrica e piana)", "Forme F (surfaces cylindrique et plane)")]
uc = Part(
    "Undercut", "undercut",
    T("Freistich", "Undercut", "Entalladura", "Gola di scarico", "Dégagement"),
    T("Freistich nach DIN 509 (Form E oder F) am Wellenabsatz, maßstäblich aus den Durchmessern und der Größe r × t1, mit der Bezeichnung an einer Hinweislinie.",
      "Undercut to DIN 509 (form E or F) at a shaft shoulder, to scale from the diameters and the size r × t1, with its designation on a leader.",
      "Entalladura según DIN 509 (forma E o F) en un resalte del eje, a escala según los diámetros y r × t1, con su designación.",
      "Gola di scarico secondo DIN 509 (forma E o F) su uno spallamento, in scala dai diametri e da r × t1, con la sua designazione.",
      "Dégagement selon la DIN 509 (forme E ou F) à un épaulement, à l'échelle selon les diamètres et r × t1, avec sa désignation."),
    T("Freistich, Einstich, Wellenabsatz, DIN 509, Form E, Form F, Aussparung",
      "undercut, relief groove, shaft shoulder, DIN 509, form E, form F",
      "entalladura, ranura de alivio, resalte, DIN 509, forma E, forma F",
      "gola di scarico, scarico, spallamento, DIN 509, forma E, forma F",
      "dégagement, gorge de dégagement, épaulement, DIN 509, forme E, forme F"),
    "User.LS+User.DS", "User.DL",
    "Freistich (DIN 509 Reihe 1 und 2, r x t1 mit f und t2 aus der Normtabelle: Werte nach Tabellenbuch, Handprüfung):\n"
    "Wellenabsatz D links, Welle d rechts; Form E: Einstich nur in die Zylinderfläche, Rundung r am Grund an der\n"
    "Planfläche, Auslauf unter 15°; Form F: zusätzlich t2 in die Planfläche mit 8°-Schräge (Deutung des Normbilds).\n"
    "Maßstäblich ist er auf dem Blatt klein: die Bezeichnung \"DIN 509 - E0,6x0,3\" (Felder aus Form und Größe) steht an\n"
    "einer Hinweislinie mit Pfeil auf den Einstich.  Visio: Aussparung.",
    size=2, sizes=UC,
    size_text=(T("Größe r × t1", "Size r × t1", "Tamaño r × t1", "Dimensione r × t1", "Taille r × t1"),
               T("Radius × Tiefe nach DIN 509", "Radius × depth to DIN 509", "Radio × profundidad según DIN 509", "Raggio × profondità secondo DIN 509",
                 "Rayon × profondeur selon la DIN 509"),
               T("Größe r × t1", "Size r × t1", "Tamaño r × t1", "Dimensione r × t1", "Taille r × t1")),
    label=("Width*0.8", "Height+4 mm+TxtHeight*0.5"),
    text={l: "DIN 509 – {fld 0}{fld 1}" for l in ("de", "en", "es", "it", "fr")},
    fields=[{"value": 'IF(User.FF=0,"E","F")'}, {"value": "Prop.Size"}],
    user=[("FF", "MAX(0,LOOKUP(Prop.Form,Prop.Form.Format))", None, "0 Form E, 1 Form F"),
          ("DS", "MAX(Prop.Small*1 mm,2 mm)", None, "Wellendurchmesser d"), ("DL", "MAX(Prop.Large*1 mm,User.DS+2 mm)", None, "Absatzdurchmesser D"),
          ("LS", "User.DL*0.4", None, "Länge des Absatzes"), ("R", table(UC_R), None, "Radius r"), ("T1", table(UC_T1), None, "Einstichtiefe t1"),
          ("F", table(UC_F), None, "Breite f"), ("T2", table(UC_T2), None, "Tiefe t2 in der Planfläche (Form F)"),
          ("RS", "User.DS*0.5", None, "Wellenradius")],
    props=[num("Small", T("Wellendurchmesser d (mm)", "Shaft diameter d (mm)", "Diámetro del eje d (mm)", "Diametro dell'albero d (mm)",
                          "Diamètre de l'arbre d (mm)"),
               T("Durchmesser der Welle mit dem Freistich", "Diameter of the shaft with the undercut", "Diámetro del eje con la entalladura",
                 "Diametro dell'albero con la gola", "Diamètre de l'arbre avec le dégagement"), "20"),
           num("Large", T("Absatzdurchmesser D (mm)", "Shoulder diameter D (mm)", "Diámetro del resalte D (mm)", "Diametro dello spallamento D (mm)",
                          "Diamètre de l'épaulement D (mm)"),
               T("Durchmesser des Wellenabsatzes", "Diameter of the shoulder", "Diámetro del resalte", "Diametro dello spallamento",
                 "Diamètre de l'épaulement"), "30"),
           {"name": "Form", "type": 1, "label": T("Form", "Form", "Forma", "Forma", "Forme"),
            "prompt": T("Form E oder F nach DIN 509", "Form E or F to DIN 509", "Forma E o F según DIN 509", "Forma E o F secondo DIN 509",
                        "Forme E ou F selon la DIN 509"),
            "format": T(*[";".join(o[l] for o in FORM_OPTS) for l in ("de", "en", "es", "it", "fr")]), "value": "INDEX(0,Prop.Form.Format)"}],
)


def undercut_path(form, sgn):
    """the contour from the shoulder's top corner to the shaft's end (sgn 1 upper, -1 lower half)"""
    def y(r):
        return f"{MID}{'+' if sgn > 0 else '-'}({r})"
    bot = "User.RS-User.T1"
    if form == 0:
        a = "User.LS"
        pts = [("User.LS", y("User.DL*0.5")), (a, y(f"{bot}+User.R"))]
    else:
        a = "User.LS-User.T2"
        pts = [("User.LS", y("User.DL*0.5")), ("User.LS", y(f"{bot}+User.R+User.T2*7.115")), (a, y(f"{bot}+User.R"))]
    pts.append((f"{a}+User.R", y(bot), f"{a}+User.R*0.2929", y(f"{bot}+User.R*0.2929")))
    pts += [("MAX(User.LS+User.F-User.T1*3.732," + f"{a}+User.R)", y(bot)), ("User.LS+User.F", y("User.RS")), ("Width", y("User.RS"))]
    return pts


def reverse(pts):
    """a path backwards (an arc keeps its middle point)"""
    out = [pts[-1][:2]]
    for i in range(len(pts) - 1, 0, -1):
        cur, prev = pts[i], pts[i - 1]
        out.append((prev[0], prev[1], cur[2], cur[3]) if len(cur) == 4 else (prev[0], prev[1]))
    return out


for form in (0, 1):
    up = undercut_path(form, 1)
    lo = reverse(undercut_path(form, -1))
    uc.body([(0, "Height")] + up + lo + [(0, 0)], show=f"User.FF={form}")
uc.axis([("-2 mm", MID), ("Width+2 mm", MID)])
uc.designation("User.LS+User.F*0.5", f"{MID}+User.RS-User.T1")
menu_rows(uc, "Form", T("Form", "Form", "Forma", "Forma", "Forme"), FORM_OPTS, "FF")
add(uc)

# ---------------------------------------------------------------- centre hole ISO 6411 / ISO 866 form A
CH = ["1/2,12", "1,6/3,35", "2/4,25", "2,5/5,3", "3,15/6,7", "4/8,5", "5/10,6", "6,3/13,2", "8/17", "10/21,2"]
CH_D = [1, 1.6, 2, 2.5, 3.15, 4, 5, 6.3, 8, 10]
CH_DD = [2.12, 3.35, 4.25, 5.3, 6.7, 8.5, 10.6, 13.2, 17, 21.2]
CH_OPTS = [T("Schnitt (ISO 866 Form A)", "Section (ISO 866 type A)", "Sección (ISO 866 tipo A)", "Sezione (ISO 866 tipo A)",
             "Coupe (ISO 866 type A)"),
           T("Kennzeichen: muss bleiben", "Symbol: required", "Símbolo: obligatorio", "Simbolo: richiesto", "Symbole : exigé"),
           T("Kennzeichen: darf bleiben", "Symbol: may remain", "Símbolo: puede quedar", "Simbolo: può restare", "Symbole : admis"),
           T("Kennzeichen: darf nicht bleiben", "Symbol: shall not exist", "Símbolo: no debe quedar", "Simbolo: non ammesso",
             "Symbole : interdit")]
cn = Part(
    "Centre hole", "centre_hole",
    T("Zentrierbohrung", "Centre hole", "Agujero de centrado", "Foro da centro", "Trou de centre"),
    T("Zentrierbohrung am Wellenende im Schnitt (ISO 866 Form A) oder vereinfacht nach ISO 6411 mit Kennzeichen und Bezeichnung, maßstäblich aus der Größe d/D.",
      "Centre hole at a shaft end in section (ISO 866 type A) or simplified to ISO 6411 with symbol and designation, to scale from the size d/D.",
      "Agujero de centrado en el extremo del eje en sección (ISO 866 tipo A) o simplificado según ISO 6411 con símbolo y designación, a escala.",
      "Foro da centro all'estremità dell'albero in sezione (ISO 866 tipo A) o semplificato secondo ISO 6411 con simbolo e designazione, in scala.",
      "Trou de centre en bout d'arbre en coupe (ISO 866 type A) ou simplifié selon l'ISO 6411 avec symbole et désignation, à l'échelle."),
    T("Zentrierbohrung, Zentrierung, ISO 6411, ISO 866, DIN 332, Wellenende, Zentrierboh…",
      "centre hole, center hole, centre drill, ISO 6411, ISO 866, shaft end",
      "agujero de centrado, punto de centrado, ISO 6411, ISO 866, extremo de eje",
      "foro da centro, centratura, ISO 6411, ISO 866, estremità d'albero",
      "trou de centre, centrage, ISO 6411, ISO 866, bout d'arbre"),
    "User.LL", "User.DD",
    "Zentrierbohrung (ISO 6411 vereinfachte Darstellung, Form A nach ISO 866: d/D aus der Normreihe): Wellenende rechts,\n"
    "links Bruchlinie.  Schnitt: Senkung 60° von D auf d, Führungsbohrung der Länge d (Deutung), Bohrspitze 118°.  Die\n"
    "drei Kennzeichen nach ISO 6411 Tabelle 1: muss bleiben = Winkel 60° mit der Spitze an der Stirnfläche auf der\n"
    "Achse, darf bleiben = nur Hinweislinie mit Pfeil, darf nicht bleiben = Winkel mit Querstrich an der Spitze, wenig\n"
    "vor der Stirnfläche (\"K\"; Deutung des Normbilds).  Die\n"
    "Bezeichnung \"ISO 6411-A4/8,5\" ist die Beschriftung (Feld aus der Größe) rechts neben der Stirnfläche, beim Schnitt\n"
    "und bei \"darf bleiben\" mit Bezugs- und Hinweislinie.  Visio: Zentrierboh…",
    size=5, sizes=CH,
    size_text=(T("Größe d/D", "Size d/D", "Tamaño d/D", "Dimensione d/D", "Taille d/D"),
               T("Bohrungsdurchmesser / Senkdurchmesser nach ISO 866", "Pilot diameter / countersink diameter to ISO 866",
                 "Diámetro piloto / diámetro del avellanado según ISO 866", "Diametro pilota / diametro della svasatura secondo ISO 866",
                 "Diamètre pilote / diamètre de la fraisure selon l'ISO 866"),
               T("Größe d/D", "Size d/D", "Tamaño d/D", "Dimensione d/D", "Taille d/D")),
    label=("Width+User.A*1.3+TxtWidth*0.5", "Height*0.5"),
    text={l: "ISO 6411-A{fld 0}" for l in ("de", "en", "es", "it", "fr")},
    fields=[{"value": "Prop.Size"}],
    user=[("V", "MAX(0,LOOKUP(Prop.View,Prop.View.Format))", None, "0 Schnitt, 1 muss bleiben, 2 darf bleiben, 3 darf nicht bleiben"),
          ("DD", "MAX(Prop.Diam*1 mm,User.CD+2 mm)", None, "Wellendurchmesser"), ("LL", "MAX(Prop.SLength*1 mm,User.LC+User.CP+User.CT+2 mm)", None, "Länge"),
          ("CS", table(CH_D), None, "Bohrungsdurchmesser d"), ("CD", table(CH_DD), None, "Senkdurchmesser D"),
          ("LC", "(User.CD-User.CS)*0.866", None, "Länge der Senkung 60°"), ("CP", "User.CS", None, "Länge der Führungsbohrung (Deutung)"),
          ("CT", "User.CS*0.3", None, "Bohrspitze 118°"), ("A", "TxtHeight*0.7", None, "Schenkellänge des Kennzeichens")],
    props=[dict(DIAM, value="30"), dict(SLEN, value="30"),
           VIEW2(*[";".join(o[l] for o in CH_OPTS) for l in ("de", "en", "es", "it", "fr")])],
)
W_, h1, h2 = "Width", "User.CD*0.5", "User.CS*0.5"
x1, x2, x3 = "Width-User.LC", "Width-User.LC-User.CP", "Width-User.LC-User.CP-User.CT"
hole = [(W_, f"{MID}+{h1}"), (x1, f"{MID}+{h2}"), (x2, f"{MID}+{h2}"), (x3, MID), (x2, f"{MID}-{h2}"), (x1, f"{MID}-{h2}"), (W_, f"{MID}-{h1}")]
cn.body([(0, 0), (W_, 0)] + list(reversed(hole)) + [(W_, "Height"), (0, "Height")] + wavy(0, "Height", 0, AMP), noline=True, show="User.V=0")
cn.body([(0, 0), (W_, 0), (W_, "Height"), (0, "Height")] + wavy(0, "Height", 0, AMP), noline=True, show="User.V>0")
cn.lines([(0, "Height"), (W_, "Height"), (W_, f"{MID}+{h1}")], [(0, 0), (W_, 0), (W_, f"{MID}-{h1}")], hole,
         [(x1, f"{MID}+{h2}"), (x1, f"{MID}-{h2}")], [(x2, f"{MID}+{h2}"), (x2, f"{MID}-{h2}")], show="User.V=0")
cn.lines([(0, "Height"), (W_, "Height"), (W_, 0), (0, 0)], show="User.V>0")
cn.thin([(0, "Height")] + wavy(0, "Height", 0, AMP))
cn.axis([("-2 mm", MID), ("Width+2 mm", MID)])
# Kennzeichen nach ISO 6411: Winkel 60°, Spitze an der Stirnfläche auf der Achse, offen nach außen
cn.thin([("Width+User.A", f"{MID}+User.A*0.577"), ("Width", MID), ("Width+User.A", f"{MID}-User.A*0.577")], show="User.V=1")
# darf nicht bleiben: der Winkel mit dem Querstrich an seiner Spitze, wenig vor der Stirnfläche ("K")
cn.thin([("Width+User.A*1.2", f"{MID}+User.A*0.577"), ("Width+User.A*0.2", MID), ("Width+User.A*1.2", f"{MID}-User.A*0.577")],
        [("Width+User.A*0.2", f"{MID}+User.A*0.577"), ("Width+User.A*0.2", f"{MID}-User.A*0.577")], show="User.V=3")
cn.designation(f"IF(User.V=0,Width-User.LC*0.5,Width)", f"IF(User.V=0,{MID}+(User.CD+User.CS)*0.25,{MID})", show="OR(User.V=0,User.V=2)")
menu_rows(cn, "View", VIEW_MENU, CH_OPTS, "V")
add(cn)

# ---------------------------------------------------------------- break lines
BR_OPTS = [T("Freihand", "Freehand", "A mano alzada", "A mano libera", "À main levée"),
           T("Zickzack", "Zigzag", "Zigzag", "Zigzag", "Zigzag"),
           T("Welle (S-Bruch)", "Round shaft (S break)", "Eje redondo (rotura en S)", "Albero tondo (rottura a S)", "Arbre rond (rupture en S)")]
br = Part(
    "Break line", "break_line",
    T("Bruchkante", "Break line", "Línea de rotura", "Linea di interruzione", "Ligne de rupture"),
    T("Abgebrochenes Werkstück nach ISO 128 mit Bruchlinie als Freihandlinie, Zickzacklinie oder S-Bruch einer Welle, maßstäblich aus Durchmesser und Länge.",
      "Broken-off part to ISO 128 with the break as a freehand line, a zigzag line or the S break of a shaft, to scale from diameter and length.",
      "Pieza interrumpida según ISO 128 con línea de rotura a mano alzada, en zigzag o rotura en S de un eje, a escala según diámetro y longitud.",
      "Pezzo interrotto secondo ISO 128 con linea a mano libera, a zigzag o rottura a S di un albero, in scala da diametro e lunghezza.",
      "Pièce interrompue selon l'ISO 128 avec ligne de rupture à main levée, en zigzag ou rupture en S d'un arbre, à l'échelle."),
    T("Bruchkante, Bruchlinie, Ausbruch, Freihandlinie, Zickzacklinie, ISO 128, Ausschnitt",
      "break line, break, partial view, freehand line, zigzag line, ISO 128",
      "línea de rotura, rotura, vista parcial, línea a mano alzada, zigzag, ISO 128",
      "linea di interruzione, rottura, vista parziale, linea a mano libera, zigzag, ISO 128",
      "ligne de rupture, rupture, vue partielle, trait à main levée, zigzag, ISO 128"),
    "User.LL", "User.DD",
    "Bruchkante (ISO 128-2 Linie 01.1: dünne Freihandlinie oder dünne Linie mit Zickzack; S-Bruch einer Vollwelle als\n"
    "herkömmliche Darstellung): Stab d x Länge, die Kanten sichtbar, die Bruchlinie dünn; die Zickzacklinie ragt 2 mm\n"
    "über den Umriss.  Der S-Bruch: zwei Bögen und die innere Linse (Deutung, ohne Schraffur).  Visio: Ausschnitt.",
    size=None,
    user=[("V", "MAX(0,LOOKUP(Prop.View,Prop.View.Format))", None, "0 Freihand, 1 Zickzack, 2 S-Bruch"),
          ("DD", "MAX(Prop.Diam*1 mm,1 mm)", None, "Durchmesser oder Höhe"), ("LL", "MAX(Prop.SLength*1 mm,2 mm)", None, "Länge"),
          ("Z", "MIN(Height*0.15,2.5 mm)", None, "Zacke"), ("SB", "Height*0.18", None, "Ausbauchung des S-Bruchs")],
    props=[dict(DIAM, label=T("Durchmesser / Höhe (mm)", "Diameter / height (mm)", "Diámetro / altura (mm)", "Diametro / altezza (mm)",
                              "Diamètre / hauteur (mm)")),
           dict(SLEN, value="40"),
           VIEW2(*[";".join(o[l] for o in BR_OPTS) for l in ("de", "en", "es", "it", "fr")])],
)
br.body([(0, 0), ("Width", 0)] + wavy("Width", "0", "Height", AMP) + [(0, "Height")], noline=True, show="User.V=0")
br.body([(0, 0), ("Width", 0), ("Width", "Height"), (0, "Height")], noline=True, show="User.V=1")
br.body([(0, 0), ("Width", 0), ("Width", MID, "Width-User.SB", "Height*0.25"), ("Width", "Height", "Width+User.SB", "Height*0.75"),
         (0, "Height")], noline=True, show="User.V=2")
br.lines([("Width", "Height"), (0, "Height"), (0, 0), ("Width", 0)])
br.thin([("Width", 0)] + wavy("Width", "0", "Height", AMP), show="User.V=0")
br.thin([("Width", "-2 mm"), ("Width", f"{MID}-User.Z*1.2"), ("Width-User.Z", f"{MID}-User.Z*0.4"), ("Width+User.Z", f"{MID}+User.Z*0.4"),
         ("Width", f"{MID}+User.Z*1.2"), ("Width", "Height+2 mm")], show="User.V=1")
br.thin([("Width", 0), ("Width", MID, "Width-User.SB", "Height*0.25"), ("Width", "Height", "Width+User.SB", "Height*0.75")],
        [("Width", MID), ("Width", "Height", "Width-User.SB*0.45", "Height*0.75")], show="User.V=2")
br.axis([("-2 mm", MID), ("Width+2 mm", MID)])
menu_rows(br, "View", VIEW_MENU, BR_OPTS, "V")
add(br)

# ---------------------------------------------------------------- thread end of a spindle (trapezoidal thread)
TR = ["Tr10×2", "Tr12×3", "Tr16×4", "Tr20×4", "Tr24×5", "Tr28×5", "Tr32×6", "Tr36×6", "Tr40×7"]
TR_D = [10, 12, 16, 20, 24, 28, 32, 36, 40]
TR_D3 = [7.5, 8.5, 11.5, 15.5, 18.5, 22.5, 25, 29, 32]
sp = Part(
    "Spindle thread end", "spindle_end",
    T("Spindelende mit Gewinde", "Spindle thread end", "Extremo de husillo roscado", "Estremità di vite con filettatura",
      "Bout de vis-mère fileté"),
    T("Gewindeende einer Spindel mit Trapezgewinde nach ISO 2904 in der vereinfachten Darstellung nach ISO 6410, maßstäblich aus Gewinde, Länge und Gewindelänge.",
      "Threaded end of a spindle with trapezoidal thread to ISO 2904 in the simplified representation of ISO 6410, to scale from thread, length and thread length.",
      "Extremo roscado de un husillo con rosca trapecial según ISO 2904, representación simplificada según ISO 6410, a escala.",
      "Estremità filettata di una vite con filettatura trapezoidale secondo ISO 2904, rappresentazione semplificata secondo ISO 6410, in scala.",
      "Bout fileté d'une vis-mère à filetage trapézoïdal selon l'ISO 2904, représentation simplifiée selon l'ISO 6410, à l'échelle."),
    T("Spindel, Gewindespindel, Trapezgewinde, Tr, ISO 2904, DIN 103, ISO 6410, Spindelende",
      "spindle, lead screw, trapezoidal thread, Tr, ISO 2904, ISO 6410, thread end",
      "husillo, rosca trapecial, Tr, ISO 2904, ISO 6410, extremo roscado",
      "vite madre, filettatura trapezoidale, Tr, ISO 2904, ISO 6410, estremità filettata",
      "vis-mère, filetage trapézoïdal, Tr, ISO 2904, ISO 6410, bout fileté"),
    "User.L", "User.D",
    "Spindelende (Trapezgewinde ISO 2904 / DIN 103, d3 = d - (P + 2 ac)): Spindel d mit Bruchlinie links, Gewinde über\n"
    "die Gewindelänge b am rechten Ende, vereinfacht nach ISO 6410: Kerndurchmesser d3 dünn, Gewindeende als breite\n"
    "Linie quer über den Nenndurchmesser, Fase 45° bis d3.  Visio: Spindelende.",
    size=3, sizes=TR,
    size_text=(T("Trapezgewinde", "Trapezoidal thread", "Rosca trapecial", "Filettatura trapezoidale", "Filetage trapézoïdal"),
               T("Nenndurchmesser × Steigung nach ISO 2904", "Nominal diameter × pitch to ISO 2904", "Diámetro nominal × paso según ISO 2904",
                 "Diametro nominale × passo secondo ISO 2904", "Diamètre nominal × pas selon l'ISO 2904"),
               T("Trapezgewinde", "Trapezoidal thread", "Rosca trapecial", "Filettatura trapezoidale", "Filetage trapézoïdal")),
    length=60,
    user=[("D", table(TR_D), None, "Nenndurchmesser d"), ("D3", table(TR_D3), None, "Kerndurchmesser d3"),
          ("C", "(User.D-User.D3)*0.5", None, "Fase"), ("B", "MIN(MAX(Prop.Thread*1 mm,User.C),User.L)", None, "Gewindelänge b")],
    props=[num("Thread", T("Gewindelänge b (mm)", "Thread length b (mm)", "Longitud roscada b (mm)", "Lunghezza filettata b (mm)",
                           "Longueur filetée b (mm)"),
               T("Länge des Gewindes am Ende", "Length of the thread at the end", "Longitud de la rosca en el extremo",
                 "Lunghezza della filettatura all'estremità", "Longueur du filetage au bout"), "40")],
)
lo3, hi3 = f"{MID}-User.D3*0.5", f"{MID}+User.D3*0.5"
sp.body([(0, 0), ("Width-User.C", 0), ("Width", lo3), ("Width", hi3), ("Width-User.C", "Height"), (0, "Height")]
        + wavy(0, "Height", 0, AMP), noline=True)
sp.lines([(0, "Height"), ("Width-User.C", "Height"), ("Width", hi3), ("Width", lo3), ("Width-User.C", 0), (0, 0)],
         [("Width-User.B", 0), ("Width-User.B", "Height")])
sp.thin([(0, "Height")] + wavy(0, "Height", 0, AMP), [("Width-User.B", lo3), ("Width-User.C", lo3)], [("Width-User.B", hi3), ("Width-User.C", hi3)])
sp.axis([("-2 mm", MID), ("Width+2 mm", MID)])
add(sp)

# ---------------------------------------------------------------- counterbore / countersink from above
HOLE_M = [3.4, 4.5, 5.5, 6.6, 9, 11, 13.5, 17.5, 22, 26]        # ISO 273 mittel
HOLE_F = [3.2, 4.3, 5.3, 6.4, 8.4, 10.5, 13, 17, 21, 25]        # ISO 273 fein
HOLE_C = [3.6, 4.8, 5.8, 7, 10, 12, 14.5, 18.5, 24, 28]         # ISO 273 grob
CSK_D2 = [6.4, 9.6, 10.4, 12.4, 16.4, 20.4, 24.4, 32.4, 40.4, 48.4]   # DIN 74 Form A
CB_D2 = [6.5, 8, 10, 11, 15, 18, 20, 26, 33, 40]                      # DIN 974-1 Reihe 1 (ISO 4762)
SK_OPTS = [T("Kegelsenkung 90°", "Countersink 90°", "Avellanado cónico 90°", "Svasatura conica 90°", "Fraisure conique 90°"),
           T("Zylindersenkung", "Counterbore", "Avellanado cilíndrico", "Lamatura cilindrica", "Lamage")]
sk = Part(
    "Counterbore top view", "counterbore_top",
    T("Senkung von oben", "Countersink, top view", "Avellanado, vista superior", "Svasatura, vista dall'alto", "Fraisure, vue de dessus"),
    T("Senkung für eine Schraube in der Draufsicht: Kegelsenkung 90° (DIN 74 Form A) oder Zylindersenkung (DIN 974-1), Durchgangsloch nach ISO 273, maßstäblich aus der Gewindegröße.",
      "Countersink or counterbore for a screw seen from above: 90° countersink (DIN 74 form A) or counterbore (DIN 974-1), clearance hole to ISO 273, to scale from the thread size.",
      "Avellanado para un tornillo visto desde arriba: cónico de 90° (DIN 74 forma A) o cilíndrico (DIN 974-1), agujero pasante según ISO 273, a escala.",
      "Svasatura per una vite vista dall'alto: conica a 90° (DIN 74 forma A) o cilindrica (DIN 974-1), foro passante secondo ISO 273, in scala.",
      "Fraisure ou lamage pour une vis vu de dessus : fraisure à 90° (DIN 74 forme A) ou lamage (DIN 974-1), trou de passage selon l'ISO 273, à l'échelle."),
    T("Senkung, Senkloch, Kegelsenkung, Zylindersenkung, DIN 74, DIN 974, ISO 273, Draufsicht",
      "countersink, counterbore, countersunk hole, DIN 74, DIN 974, ISO 273, top view",
      "avellanado, agujero avellanado, DIN 74, DIN 974, ISO 273, vista superior",
      "svasatura, lamatura, foro svasato, DIN 74, DIN 974, ISO 273, vista dall'alto",
      "fraisure, lamage, trou fraisé, DIN 74, DIN 974, ISO 273, vue de dessus"),
    "User.D2", "User.D2",
    "Senkung von oben: Kegelsenkung 90° nach DIN 74 Form A (für Senkschrauben ISO 2009/7046, d2 nach Tabellenbuch,\n"
    "Handprüfung) oder Zylindersenkung nach DIN 974-1 Reihe 1 (für Zylinderschrauben ISO 4762); Durchgangsloch d1\n"
    "nach ISO 273 mittel als Loch (zwei Kreise, gerade-ungerade), Mittellinien.  Visio: Senkloch.",
    size=5, label="right",
    user=[("V", "MAX(0,LOOKUP(Prop.View,Prop.View.Format))", None, "0 Kegelsenkung, 1 Zylindersenkung"),
          ("D1", table(HOLE_M), None, "Durchgangsloch d1 (ISO 273 mittel)"),
          ("D2", f"IF(User.V=0,{table(CSK_D2)},{table(CB_D2)})", None, "Senkdurchmesser d2")],
    props=[VIEW2(*[";".join(o[l] for o in SK_OPTS) for l in ("de", "en", "es", "it", "fr")])],
)
sk.circle("Width*0.5", MID, "User.D2*0.5")
sk.circle("Width*0.5", MID, "User.D1*0.5")
sk.axis([("-2 mm", MID), ("Width+2 mm", MID)], [("Width*0.5", "-2 mm"), ("Width*0.5", "Height+2 mm")])
menu_rows(sk, "View", VIEW_MENU, SK_OPTS, "V")
add(sk)

# ---------------------------------------------------------------- tapped hole in section
TH_OPTS = [T("Sackloch", "Blind hole", "Agujero ciego", "Foro cieco", "Trou borgne"),
           T("Durchgangsgewinde", "Through thread", "Rosca pasante", "Filettatura passante", "Taraudage débouchant")]
tc = Part(
    "Tapped hole section", "tapped_hole_section",
    T("Gewindebohrung im Schnitt", "Tapped hole, section", "Agujero roscado, sección", "Foro filettato, sezione", "Trou taraudé, coupe"),
    T("Gewindebohrung im Schnitt nach ISO 6410 als Sackloch oder durchgehend, maßstäblich aus Gewindegröße und Gewindetiefe.",
      "Tapped hole in section to ISO 6410, blind or through, to scale from the thread size and the thread depth.",
      "Agujero roscado en sección según ISO 6410, ciego o pasante, a escala según la métrica y la profundidad de rosca.",
      "Foro filettato in sezione secondo ISO 6410, cieco o passante, in scala da filettatura e profondità.",
      "Trou taraudé en coupe selon l'ISO 6410, borgne ou débouchant, à l'échelle selon le filetage et la profondeur."),
    T("Gewindebohrung, Innengewinde, Sackloch, Schnitt, ISO 6410, Gewindebo… 2",
      "tapped hole, internal thread, blind hole, section, ISO 6410",
      "agujero roscado, rosca interior, agujero ciego, sección, ISO 6410",
      "foro filettato, filettatura interna, foro cieco, sezione, ISO 6410",
      "trou taraudé, taraudage, trou borgne, coupe, ISO 6410"),
    "IF(User.V=0,User.TD+User.CT+User.D*0.6,User.B)", "User.D*3",
    "Gewindebohrung im Schnitt (ISO 6410): Kernloch d3 als breite Linie, Nenndurchmesser d dünn bis zur Gewindetiefe b,\n"
    "Gewindeende als breite Linie zwischen Kern- und Nenndurchmesser; Sackloch: Bohrtiefe b + 4 P (Deutung: Auslauf),\n"
    "Bohrspitze 118°.  Werkstoff je Seite d breit, getönt ohne Schraffur, nach außen dünn begrenzt.  Visio: Gewindebo… 2.",
    size=5, length=20,
    length_text=(T("Gewindetiefe b (mm)", "Thread depth b (mm)", "Profundidad de rosca b (mm)", "Profondità filettatura b (mm)",
                   "Profondeur taraudée b (mm)"),
                 T("Nutzbare Gewindetiefe", "Usable thread depth", "Profundidad útil de rosca", "Profondità utile della filettatura",
                   "Profondeur utile du taraudage")),
    user=[("V", "MAX(0,LOOKUP(Prop.View,Prop.View.Format))", None, "0 Sackloch, 1 durchgehend"),
          ("B", "MAX(User.L,User.P*2)", None, "Gewindetiefe b"), ("TD", "User.B+User.P*4", None, "Bohrtiefe"), ("CT", "User.D3*0.3", None, "Bohrspitze 118°")],
    props=[VIEW2(*[";".join(o[l] for o in TH_OPTS) for l in ("de", "en", "es", "it", "fr")])],
)
lo3, hi3, loD, hiD = f"{MID}-User.D3*0.5", f"{MID}+User.D3*0.5", f"{MID}-User.D*0.5", f"{MID}+User.D*0.5"
tc.body([(0, 0), ("Width", 0), ("Width", "Height"), (0, "Height"), (0, hi3), ("User.TD", hi3), ("User.TD+User.CT", MID), ("User.TD", lo3), (0, lo3)],
        noline=True, show="User.V=0")
tc.lines([(0, "Height"), (0, hi3), ("User.TD", hi3), ("User.TD+User.CT", MID), ("User.TD", lo3), (0, lo3), (0, 0)],
         [("User.B", hiD), ("User.B", hi3)], [("User.B", loD), ("User.B", lo3)], show="User.V=0")
tc.thin([(0, "Height"), ("Width", "Height"), ("Width", 0), (0, 0)], [(0, hiD), ("User.B", hiD)], [(0, loD), ("User.B", loD)], show="User.V=0")
tc.body([(0, hi3), ("Width", hi3), ("Width", "Height"), (0, "Height")], noline=True, show="User.V=1")
tc.body([(0, 0), ("Width", 0), ("Width", lo3), (0, lo3)], noline=True, show="User.V=1")
tc.lines([(0, "Height"), (0, hi3), ("Width", hi3), ("Width", "Height")], [(0, 0), (0, lo3), ("Width", lo3), ("Width", 0)], show="User.V=1")
tc.thin([(0, "Height"), ("Width", "Height")], [(0, 0), ("Width", 0)], [(0, hiD), ("Width", hiD)], [(0, loD), ("Width", loD)], show="User.V=1")
tc.axis([("-2 mm", MID), ("Width+2 mm", MID)])
menu_rows(tc, "View", VIEW_MENU, TH_OPTS, "V")
add(tc)

# ---------------------------------------------------------------- keyway (shaft and hub)
KW_D = [12, 17, 22, 30, 38, 44, 50, 58, 65, 75, 85]          # obere Grenzen der Wellendurchmesser
KW_T1 = [2.5, 3, 3.5, 4, 5, 5, 5.5, 6, 7, 7.5, 9, 9]
KW_T2 = [1.8, 2.3, 2.8, 3.3, 3.3, 3.3, 3.8, 4.3, 4.4, 4.9, 5.4, 5.4]
idx = str(len(KW_D))
for k in range(len(KW_D) - 1, -1, -1):
    idx = f"IF(User.DS<={KW_D[k]} mm,{k},{idx})"
KN_OPTS = [T("Wellennut", "Shaft keyway", "Chavetero del eje", "Cava sull'albero", "Rainure d'arbre"),
           T("Nabennut", "Hub keyway", "Chavetero del cubo", "Cava sul mozzo", "Rainure de moyeu")]
kn = Part(
    "Keyway", "keyway",
    T("Keilnut", "Keyway", "Chavetero", "Cava per linguetta", "Rainure de clavette"),
    T("Passfedernut nach DIN 6885-1 im Querschnitt als Wellennut oder Nabennut, Breite und Tiefe aus dem Wellendurchmesser, maßstäblich.",
      "Keyway to DIN 6885-1 in cross-section as a shaft or hub keyway, width and depth from the shaft diameter, to scale.",
      "Chavetero según DIN 6885-1 en sección transversal, en el eje o en el cubo, anchura y profundidad según el diámetro, a escala.",
      "Cava per linguetta secondo DIN 6885-1 in sezione trasversale, sull'albero o sul mozzo, larghezza e profondità dal diametro, in scala.",
      "Rainure de clavette selon la DIN 6885-1 en section, sur l'arbre ou dans le moyeu, largeur et profondeur selon le diamètre, à l'échelle."),
    T("Keilnut, Passfedernut, Wellennut, Nabennut, DIN 6885, Querschnitt",
      "keyway, keyseat, shaft keyway, hub keyway, DIN 6885, cross-section",
      "chavetero, ranura de chaveta, eje, cubo, DIN 6885, sección",
      "cava per linguetta, sede linguetta, albero, mozzo, DIN 6885, sezione",
      "rainure de clavette, logement de clavette, arbre, moyeu, DIN 6885, section"),
    "IF(User.V=0,User.DS,User.DN)", "IF(User.V=0,User.DS,User.DN)",
    "Keilnut (DIN 6885-1: Breite b, Wellennuttiefe t1 und Nabennuttiefe t2 nach dem Wellendurchmesser, über 10 bis 95 mm):\n"
    "Querschnitt der Welle mit der Nut oben (Kreis mit Rechteck b x t1), oder der Nabe (Außendurchmesser aus den\n"
    "Shape-Daten) mit Bohrung d und Nut b x t2 als Loch; Mittellinien.  Visio: Keilnut.",
    size=None, label="right",
    user=[("V", "MAX(0,LOOKUP(Prop.View,Prop.View.Format))", None, "0 Wellennut, 1 Nabennut"),
          ("DS", "MAX(Prop.Diam*1 mm,6 mm)", None, "Wellendurchmesser d"), ("I", idx, None, "Zeile der Tabelle DIN 6885-1"),
          ("B", table(KEY_B), None, "Nutbreite b"), ("T1", table(KW_T1), None, "Wellennuttiefe t1"), ("T2", table(KW_T2), None, "Nabennuttiefe t2"),
          ("DN", "MAX(Prop.Hub*1 mm,User.DS+User.T2*2+4 mm)", None, "Außendurchmesser der Nabe"),
          ("Y0", "SQRT(MAX(0,POW(User.DS*0.5,2)-POW(User.B*0.5,2)))", None, "Höhe der Nutkanten über der Mitte")],
    props=[dict(DIAM, value="25"),
           num("Hub", T("Nabendurchmesser (mm)", "Hub diameter (mm)", "Diámetro del cubo (mm)", "Diametro del mozzo (mm)", "Diamètre du moyeu (mm)"),
               T("Außendurchmesser der Nabe (Nabennut)", "Outside diameter of the hub (hub keyway)", "Diámetro exterior del cubo",
                 "Diametro esterno del mozzo", "Diamètre extérieur du moyeu"), "45"),
           VIEW2(*[";".join(o[l] for o in KN_OPTS) for l in ("de", "en", "es", "it", "fr")])],
)
cx = "Width*0.5"
kn.body([(f"{cx}-User.B*0.5", f"{MID}+User.Y0"), (f"{cx}-User.B*0.5", f"{MID}+User.DS*0.5-User.T1"),
         (f"{cx}+User.B*0.5", f"{MID}+User.DS*0.5-User.T1"), (f"{cx}+User.B*0.5", f"{MID}+User.Y0"),
         (f"{cx}-User.B*0.5", f"{MID}+User.Y0", cx, f"{MID}-User.DS*0.5")], show="User.V=0")
kn.circle(cx, MID, "User.DN*0.5", show="User.V=1")
kn.body([(f"{cx}-User.B*0.5", f"{MID}+User.Y0"), (f"{cx}-User.B*0.5", f"{MID}+User.DS*0.5+User.T2"),
         (f"{cx}+User.B*0.5", f"{MID}+User.DS*0.5+User.T2"), (f"{cx}+User.B*0.5", f"{MID}+User.Y0"),
         (f"{cx}-User.B*0.5", f"{MID}+User.Y0", cx, f"{MID}-User.DS*0.5")], show="User.V=1")
kn.axis([("-2 mm", MID), ("Width+2 mm", MID)], [(cx, "-2 mm"), (cx, "Height+2 mm")])
menu_rows(kn, "View", VIEW_MENU, KN_OPTS, "V")
add(kn)

# ---------------------------------------------------------------- clearance hole
CL_OPTS = [T("Schnitt", "Section", "Sección", "Sezione", "Coupe"), T("Draufsicht", "Top view", "Vista superior", "Vista dall'alto", "Vue de dessus")]
SER_OPTS = [T("fein", "fine", "fina", "fine", "fine"), T("mittel", "medium", "media", "media", "moyenne"),
            T("grob", "coarse", "basta", "grossolana", "large")]
dh = Part(
    "Clearance hole", "clearance_hole",
    T("Durchgangsloch", "Clearance hole", "Agujero pasante", "Foro passante", "Trou de passage"),
    T("Durchgangsloch für eine Schraube nach ISO 273 (fein, mittel, grob) im Schnitt durch die Platte oder in der Draufsicht, maßstäblich aus Gewindegröße und Plattendicke.",
      "Clearance hole for a screw to ISO 273 (fine, medium, coarse) in section through the plate or seen from above, to scale from thread size and plate thickness.",
      "Agujero pasante para un tornillo según ISO 273 (fino, medio, basto) en sección o en vista superior, a escala según la métrica y el espesor.",
      "Foro passante per una vite secondo ISO 273 (fine, medio, grossolano) in sezione o vista dall'alto, in scala da filettatura e spessore.",
      "Trou de passage pour une vis selon l'ISO 273 (fin, moyen, large) en coupe ou vue de dessus, à l'échelle selon filetage et épaisseur."),
    T("Durchgangsloch, Bohrung, Schraubenloch, ISO 273, Durchgang…",
      "clearance hole, through hole, bolt hole, ISO 273, hole",
      "agujero pasante, taladro, agujero para tornillo, ISO 273",
      "foro passante, foro, foro per vite, ISO 273",
      "trou de passage, perçage, trou de vis, ISO 273"),
    "IF(User.V=0,User.L,User.DH)", "IF(User.V=0,User.DH*3,User.DH)",
    "Durchgangsloch (ISO 273, Reihen fein / mittel / grob nach der Gewindegröße): Schnitt durch eine Platte der Dicke t\n"
    "(Werkstoff je Seite d1 breit, getönt ohne Schraffur, nach außen dünn begrenzt) oder Draufsicht als Kreis mit\n"
    "Mittellinien.  Visio: Durchgang…",
    size=5, length=10,
    length_text=(T("Plattendicke t (mm)", "Plate thickness t (mm)", "Espesor de la placa t (mm)", "Spessore della piastra t (mm)",
                   "Épaisseur de la plaque t (mm)"),
                 T("Dicke der Platte mit dem Loch", "Thickness of the plate with the hole", "Espesor de la placa con el agujero",
                   "Spessore della piastra con il foro", "Épaisseur de la plaque percée")),
    user=[("V", "MAX(0,LOOKUP(Prop.View,Prop.View.Format))", None, "0 Schnitt, 1 Draufsicht"),
          ("S", "MAX(0,LOOKUP(Prop.Series,Prop.Series.Format))", None, "0 fein, 1 mittel, 2 grob"),
          ("DH", f"IF(User.S=0,{table(HOLE_F)},IF(User.S=1,{table(HOLE_M)},{table(HOLE_C)}))", None, "Lochdurchmesser d1")],
    props=[VIEW2(*[";".join(o[l] for o in CL_OPTS) for l in ("de", "en", "es", "it", "fr")]),
           {"name": "Series", "type": 1, "label": T("Reihe", "Series", "Serie", "Serie", "Série"),
            "prompt": T("Reihe nach ISO 273", "Series to ISO 273", "Serie según ISO 273", "Serie secondo ISO 273", "Série selon l'ISO 273"),
            "format": T(*[";".join(o[l] for o in SER_OPTS) for l in ("de", "en", "es", "it", "fr")]), "value": "INDEX(1,Prop.Series.Format)"}],
)
lo1, hi1 = f"{MID}-User.DH*0.5", f"{MID}+User.DH*0.5"
dh.body([(0, hi1), ("Width", hi1), ("Width", "Height"), (0, "Height")], noline=True, show="User.V=0")
dh.body([(0, 0), ("Width", 0), ("Width", lo1), (0, lo1)], noline=True, show="User.V=0")
dh.lines([(0, "Height"), (0, hi1), ("Width", hi1), ("Width", "Height")], [(0, 0), (0, lo1), ("Width", lo1), ("Width", 0)], show="User.V=0")
dh.thin([(0, "Height"), ("Width", "Height")], [(0, 0), ("Width", 0)], show="User.V=0")
dh.circle("Width*0.5", MID, "User.DH*0.5", fill=False, show="User.V=1")
dh.axis([("-2 mm", MID), ("Width+2 mm", MID)])
dh.axis([("Width*0.5", "-2 mm"), ("Width*0.5", "Height+2 mm")], show="User.V=1")
menu_rows(dh, "View", VIEW_MENU, CL_OPTS, "V")
menu_rows(dh, "Series", T("Reihe", "Series", "Serie", "Serie", "Série"), SER_OPTS, "S")
add(dh)
fill_keywords(SYMBOLS, KW_FORMS)

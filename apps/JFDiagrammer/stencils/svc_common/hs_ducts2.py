# hs_ducts2.py -- (JD44) the masters of "HLK-Kanäle" (stencils/hvac_ducts, SH-185) for make_services.py,
# second part (drawing wave): the fittings of Visio's stencil that the probe sheet did not have (duct
# end, mitred elbow with turning vanes, wye, cross, angled branch, offset transition), what docks into a
# duct (flange, flexible connection, silencer), the flexible duct and the duct with a damper.  All in
# real sizes on a master page of 1:50 (svc_common/ducts.py): fittings are 2-D shapes whose sizes are
# shape data (Width/Height GUARD, locked) with connection points on the axis at their ends (direction
# into the fitting), so a duct's end glues there; parts in a duct are 1-D and dock into it
# (User.JFD_DockKind 1).  Real lengths that are not shape data stand in User cells as constants (the
# range of eight scales them with the rest, diagram_core::instance::rescale).
#
# Duct plans after DIN EN 12792 / DIN 1946 and the fitting names of DIN EN 1505 / DIN 18379; what is not
# taken from a norm's figure is marked "Deutung" in the comment.

from ducts import (T, duct, in_duct, fitting, length_prop, number_prop, choice_rows, toggle_rows, moveto, lineto, earcto, poly, rect, seg,
                   WIDTH_L, FIT_WIDTH)
from hs_ducts import (KW_DUCT, LEN_L, BW_L, BW_P, BL_L, BL_P, ANGLE_L, KIND_L, KIND_P, KIND_O, PIV, transition)

SYMBOLS = []


def kw(de, en, es, it, fr):
    """keywords: the fitting's own words and the common tail"""
    return T(de + ", Formstück, Luftkanal, Lüftung, HLK", en + ", fitting, duct, ventilation, HVAC", es + ", accesorio, conducto, climatización",
             it + ", raccordo, canale, ventilazione", fr + ", raccord, gaine, ventilation")


# ---------------------------------------------------------------- duct end
CL_L = T("Ende", "End", "Extremo", "Estremità", "Extrémité")
CL_P = T("Endkappe (geschlossen) oder offenes Ende mit Schutzgitter", "End cap (closed) or open end with a guard mesh",
         "Tapa final (cerrada) o extremo abierto con rejilla de protección", "Tappo terminale (chiuso) o estremità aperta con rete di protezione",
         "Bouchon (fermé) ou extrémité ouverte avec grillage de protection")
CL_O = T("Endkappe;Offen mit Schutzgitter", "End cap;Open with guard mesh", "Tapa final;Abierto con rejilla", "Tappo;Aperta con rete",
         "Bouchon;Ouverte avec grillage")
cu, cp, ca = choice_rows("Closure", CL_L, CL_P, CL_O, 0)
mesh = seg("Width-User.Tk*2", "0", "Width-User.Tk*2", "Height")
for i in range(6):
    mesh += seg("Width-User.Tk*2", f"Height*{i / 6:.4f}", "Width", f"Height*{(i + 1) / 6:.4f}")
    mesh += seg("Width", f"Height*{i / 6:.4f}", "Width-User.Tk*2", f"Height*{(i + 1) / 6:.4f}")
SYMBOLS.append(fitting(
    "duct_end", "Duct end",
    T("Kanalende", "Duct end", "Final de conducto", "Fine canale", "Fin de gaine"),
    T("Ende eines Luftkanals in echter Größe: Endkappe mit überstehendem Deckel oder offenes Ende mit Schutzgitter (Kontextmenü); der Kanal klebt am Stutzen.",
      "End of a duct in real size: end cap with a protruding lid or open end with a guard mesh (context menu); the duct glues to its collar.",
      "Final de un conducto a tamaño real: tapa con borde saliente o extremo abierto con rejilla de protección (menú contextual); el conducto se pega al cuello.",
      "Fine di un canale in grandezza reale: tappo con bordo sporgente o estremità aperta con rete di protezione (menu contestuale); il canale si incolla al collare.",
      "Fin d'une gaine en taille réelle : bouchon à rebord saillant ou extrémité ouverte avec grillage (menu contextuel) ; la gaine se colle au manchon."),
    kw("Kanalende, Endkappe, Enddeckel, Endboden, Kanalabschluss, Rohrleitungsende, Schutzgitter",
       "duct end, end cap, blank-off, duct cap, open end, guard mesh", "final de conducto, tapa final, tapón, rejilla",
       "fine canale, tappo, fondello, rete di protezione", "fin de gaine, bouchon, fond, grillage"),
    "Kanalende (SH-185, Visio: Rohrleitungsende): Stutzen Prop.Length lang, Breite Prop.Width; Endkappe: Deckel 20 mm\n"
    "dick, 25 mm über den Kanal stehend (User.Tk, User.Lip, echte Maße), die Fuge als Linie; offen: Schutzgitter als\n"
    "Kreuzschraffur am Ende (Deutung).  Der Punkt liegt auf der Achse am offenen Ende des Stutzens.",
    "Prop.Length", "Prop.Width+2*User.Oy",
    length_prop("Width", WIDTH_L, FIT_WIDTH, "400 mm", "16 in")
    + length_prop("Length", LEN_L, T("Länge des Kanalendes (Stutzen mit Deckel)", "Length of the duct end (collar and lid)",
                                     "Longitud del final (cuello y tapa)", "Lunghezza della fine (collare e tappo)",
                                     "Longueur de la fin (manchon et couvercle)"), "100 mm", "4 in") + cp,
    "# Deckel: Dicke und Überstand über den Kanal (echte Maße)\nTk: Value = 20 mm\n    Value.us = 0.8 in\nLip: Value = 25 mm\n"
    "     Value.us = 1 in\nOy: Value = IF(User.Closure=0,User.Lip,0 mm)\n" + cu,
    [(poly([("0", "User.Oy"), ("Width-User.Tk", "User.Oy"), ("Width-User.Tk", "0"), ("Width", "0"), ("Width", "Height"),
            ("Width-User.Tk", "Height"), ("Width-User.Tk", "User.Oy+Prop.Width"), ("0", "User.Oy+Prop.Width")]),
      {"noshow": "User.Closure<>0", "comment": "Endkappe: Stutzen und Deckel als ein Umriss"}),
     (seg("Width-User.Tk", "User.Oy", "Width-User.Tk", "User.Oy+Prop.Width"), {"nofill": True, "noshow": "User.Closure<>0"}),
     (rect("0", "0", "Width", "Height"), {"noshow": "User.Closure<>1", "comment": "offen: der Stutzen"}),
     (mesh, {"nofill": True, "noshow": "User.Closure<>1", "comment": "Schutzgitter"})],
    [("0", "Height*0.5", "1", "0")],
    actions=ca,
))

# ---------------------------------------------------------------- mitred elbow
VA_L = T("Leitbleche", "Turning vanes", "Álabes directores", "Alette deflettrici", "Aubes directrices")
VA_P = T("Leitbleche auf der Gehrung zeigen", "Show the turning vanes on the mitre", "Mostrar los álabes en el inglete",
         "Mostrare le alette sulla giunzione a 45°", "Afficher les aubes sur l'onglet")
vu, vp, va = toggle_rows("Vanes", VA_L, VA_P, True)
vanes = []
for k in range(1, 6):
    t = k / 6
    dx, dy = f"User.L+User.W*{t:.4f}", f"User.W*{1 - t:.4f}"
    r = "User.W*0.09"
    vanes += [moveto(f"{dx}-{r}*0.7071", f"{dy}-{r}*0.2929"), earcto(f"{dx}+{r}*0.2929", f"{dy}+{r}*0.7071", dx, dy)]
SYMBOLS.append(fitting(
    "mitred_elbow", "Mitred elbow",
    T("Gehrungsbogen", "Mitred elbow", "Codo en inglete", "Curva a spigolo", "Coude à onglet"),
    T("Eckiger 90°-Bogen (Winkel) in echter Größe mit Leitblechen auf der Gehrung; Breite und Schenkellänge in den Shape-Daten.",
      "Square 90° elbow in real size with turning vanes on the mitre; width and leg length in the shape data.",
      "Codo recto de 90° a tamaño real con álabes directores en el inglete; ancho y longitud de los tramos en los datos de forma.",
      "Curva a 90° a spigolo vivo in grandezza reale con alette deflettrici; larghezza e lunghezza dei tratti nei dati della forma.",
      "Coude à 90° à angle vif en taille réelle avec aubes directrices sur l'onglet ; largeur et longueur des branches dans les données de forme."),
    kw("Gehrungsbogen, Gehrungskrümmer, Winkel, Kanalwinkel, Leitbleche, Umlenkschaufeln, Eckbogen",
       "mitred elbow, mitered elbow, square elbow, turning vanes, square throat", "codo en inglete, codo recto, álabes directores",
       "curva a spigolo, gomito, alette deflettrici", "coude à onglet, coude à angle vif, aubes directrices"),
    "Gehrungsbogen (SH-185, Visio: Gehrungskrümmer; DIN EN 1505 Winkel): Eintritt links, Austritt oben, Ecken scharf,\n"
    "die Gehrung von der Innen- zur Außenecke; fünf Leitbleche als Viertelkreise über der Gehrung (Radius 0,09 x Breite,\n"
    "Deutung der Darstellung nach DIN 1946), abschaltbar.  Schenkel Prop.Length ab der Innenecke.",
    "User.L+User.W", "User.W+User.L",
    length_prop("Width", WIDTH_L, FIT_WIDTH, "400 mm", "16 in")
    + length_prop("Length", LEN_L, T("Länge der Schenkel ab der Innenecke", "Length of the legs from the inner corner",
                                     "Longitud de los tramos desde la esquina interior", "Lunghezza dei tratti dall'angolo interno",
                                     "Longueur des branches depuis l'angle intérieur"), "200 mm", "8 in") + vp,
    "W: Value = Prop.Width\nL: Value = Prop.Length\n" + vu,
    [(poly([("0", "0"), ("User.L+User.W", "0"), ("User.L+User.W", "User.W+User.L"), ("User.L", "User.W+User.L"), ("User.L", "User.W"),
            ("0", "User.W")]), {}),
     (seg("User.L", "User.W", "User.L+User.W", "0"), {"nofill": True, "comment": "die Gehrung"}),
     (vanes, {"nofill": True, "noshow": "User.Vanes=0", "comment": "Leitbleche"})],
    [("0", "User.W*0.5", "1", "0"), ("User.L+User.W*0.5", "Height", "0", "-1")],
    actions=va,
))

# ---------------------------------------------------------------- wye (trouser piece)
WY_ANGLE_P = T("Winkel jedes Hosenbeins zur Achse (10° bis 75°)", "Angle of each leg to the axis (10° to 75°)",
               "Ángulo de cada rama con el eje (10° a 75°)", "Angolo di ogni gamba rispetto all'asse (da 10° a 75°)",
               "Angle de chaque jambe par rapport à l'axe (10° à 75°)")
WY_USER = ("W: Value = Prop.Width\nB: Value = Prop.BranchWidth\nC: Value = Prop.Length\nLb: Value = Prop.BranchLength\n"
           "a: Value = MIN(75 deg,MAX(10 deg,Prop.Angle))\n"
           "# Mitte des oberen Austritts gegen den Eintritt; Ecken, Zwickel, halbe Höhe des Kastens\n"
           "Ox: Value = User.C+User.Lb*COS(User.a)\nOy: Value = User.Lb*SIN(User.a)\n"
           "Yo: Value = User.Oy+User.B*0.5*COS(User.a)\nIy: Value = MAX(User.Oy-User.B*0.5*COS(User.a),0 mm)\n"
           "Xo: Value = User.Ox-User.B*0.5*SIN(User.a)\nXi: Value = User.Ox+User.B*0.5*SIN(User.a)\n"
           "Xc: Value = User.Xi-User.Iy/TAN(User.a)\nHh: Value = MAX(User.W*0.5,User.Yo)\n")
SYMBOLS.append(fitting(
    "wye", "Duct wye",
    T("Hosenstück", "Wye", "Pantalón", "Braghe", "Culotte"),
    T("Hosenstück (Y-Stück) in echter Größe: der Eintritt teilt sich in zwei Hosenbeine; Breiten, Längen und Winkel in den Shape-Daten.",
      "Wye (trouser piece) in real size: the inlet divides into two legs; widths, lengths and angle in the shape data.",
      "Pantalón (pieza en Y) a tamaño real: la entrada se divide en dos ramas; anchos, longitudes y ángulo en los datos de forma.",
      "Braghe (raccordo a Y) in grandezza reale: l'ingresso si divide in due gambe; larghezze, lunghezze e angolo nei dati della forma.",
      "Culotte (pièce en Y) en taille réelle : l'entrée se divise en deux jambes ; largeurs, longueurs et angle dans les données de forme."),
    kw("Hosenstück, Hosenrohr, Y-Stück, Y-Verbindung, Gabelstück, Verteiler", "wye, Y-branch, trouser piece, Y connection, breeches",
       "pantalón, pieza en Y, bifurcación", "braghe, raccordo a Y, biforcazione", "culotte, pièce en Y, bifurcation"),
    "Hosenstück (SH-185, Visio: Y-Verbindung; DIN EN 1505 Hosenstück): Stutzen Prop.Length x Prop.Width, zwei gerade\n"
    "Hosenbeine Prop.BranchWidth breit unter ±Prop.Angle zur Achse, Prop.BranchLength vom Stutzenende bis zur Mitte des\n"
    "Austritts; die Außenkanten vom Stutzen zum Austritt, die Innenkanten treffen sich im Zwickel auf der Achse.\n"
    "Punkte: Eintritt, Austritt oben, Austritt unten.",
    "User.Xi", "2*User.Hh",
    length_prop("Width", WIDTH_L, FIT_WIDTH, "400 mm", "16 in")
    + length_prop("Length", LEN_L, T("Länge des Stutzens vor der Teilung", "Length of the collar before the split",
                                     "Longitud del cuello antes de la división", "Lunghezza del collare prima della divisione",
                                     "Longueur du manchon avant la séparation"), "200 mm", "8 in")
    + length_prop("BranchWidth", BW_L, BW_P, "250 mm", "10 in") + length_prop("BranchLength", BL_L, BL_P, "600 mm", "24 in")
    + number_prop("Angle", ANGLE_L, WY_ANGLE_P, "30 deg", '"0°"'),
    WY_USER,
    [(poly([("0", "User.Hh-User.W*0.5"), ("User.C", "User.Hh-User.W*0.5"), ("User.Xo", "User.Hh-User.Yo"), ("User.Xi", "User.Hh-User.Iy"),
            ("User.Xc", "User.Hh"), ("User.Xi", "User.Hh+User.Iy"), ("User.Xo", "User.Hh+User.Yo"), ("User.C", "User.Hh+User.W*0.5"),
            ("0", "User.Hh+User.W*0.5")]), {})],
    [("0", "Height*0.5", "1", "0"), ("User.Ox", "User.Hh+User.Oy", "-COS(User.a)", "-SIN(User.a)"),
     ("User.Ox", "User.Hh-User.Oy", "-COS(User.a)", "SIN(User.a)")],
))

# ---------------------------------------------------------------- cross (Visio: 3-way connection)
CR_USER = "W: Value = Prop.Width\nL: Value = MAX(Prop.Length,Prop.BranchWidth)\nB: Value = Prop.BranchWidth\nLB: Value = Prop.BranchLength\n"
SYMBOLS.append(fitting(
    "cross", "Duct cross",
    T("Kreuzstück", "Cross", "Pieza en cruz", "Raccordo a croce", "Croix"),
    T("Kreuzstück (Dreiwegestück) in echter Größe: Durchgang mit zwei gegenüberliegenden Abzweigen; Breiten und Längen in den Shape-Daten.",
      "Cross (three-way fitting) in real size: a straight run with two opposite branches; widths and lengths in the shape data.",
      "Pieza en cruz (de tres vías) a tamaño real: paso recto con dos derivaciones opuestas; anchos y longitudes en los datos de forma.",
      "Raccordo a croce (a tre vie) in grandezza reale: passaggio diritto con due derivazioni opposte; larghezze e lunghezze nei dati della forma.",
      "Croix (raccord trois voies) en taille réelle : passage droit avec deux dérivations opposées ; largeurs et longueurs dans les données de forme."),
    kw("Kreuzstück, Dreiwegestück, 3-Weg-Verbindung, Doppelabzweig, Kreuz", "cross, three-way connection, double branch, 3-way fitting",
       "pieza en cruz, tres vías, doble derivación", "raccordo a croce, tre vie, doppia derivazione", "croix, trois voies, double dérivation"),
    "Kreuzstück (SH-185, Visio: 3-Weg-Verbindung): Deutung als Durchgang mit zwei gegenüberliegenden Abzweigen, also drei\n"
    "Wege vom Eintritt (geradeaus, links, rechts; DIN EN 1505 Kreuzstück); das T-Stück hat einen Abzweig, das\n"
    "Hosenstück zwei schräge.  Punkte: Eintritt, Durchgang, Abzweig oben, Abzweig unten.",
    "User.L", "User.W+2*User.LB",
    length_prop("Width", WIDTH_L, FIT_WIDTH, "400 mm", "16 in")
    + length_prop("Length", LEN_L, T("Länge des Durchgangs", "Length of the straight run", "Longitud del paso recto",
                                     "Lunghezza del passaggio diritto", "Longueur du passage droit"), "800 mm", "32 in")
    + length_prop("BranchWidth", BW_L, T("Breite der beiden Abzweige", "Width of both branches", "Ancho de ambas derivaciones",
                                         "Larghezza di entrambe le derivazioni", "Largeur des deux dérivations"), "300 mm", "12 in")
    + length_prop("BranchLength", BL_L, BL_P, "300 mm", "12 in"),
    CR_USER,
    [(poly([("0", "User.LB"), ("(User.L-User.B)*0.5", "User.LB"), ("(User.L-User.B)*0.5", "0"), ("(User.L+User.B)*0.5", "0"),
            ("(User.L+User.B)*0.5", "User.LB"), ("User.L", "User.LB"), ("User.L", "User.LB+User.W"), ("(User.L+User.B)*0.5", "User.LB+User.W"),
            ("(User.L+User.B)*0.5", "2*User.LB+User.W"), ("(User.L-User.B)*0.5", "2*User.LB+User.W"), ("(User.L-User.B)*0.5", "User.LB+User.W"),
            ("0", "User.LB+User.W")]), {})],
    [("0", "User.LB+User.W*0.5", "1", "0"), ("User.L", "User.LB+User.W*0.5", "-1", "0"), ("User.L*0.5", "Height", "0", "-1"),
     ("User.L*0.5", "0", "0", "1")],
))

# ---------------------------------------------------------------- angled branch
AB_ANGLE_P = T("Winkel des Abzweigs zum Durchgang (15° bis 90°)", "Angle of the branch to the run (15° to 90°)",
               "Ángulo de la derivación respecto al paso (15° a 90°)", "Angolo della derivazione rispetto al passaggio (da 15° a 90°)",
               "Angle de la dérivation par rapport au passage (15° à 90°)")
AB_USER = ("W: Value = Prop.Width\nL: Value = Prop.Length\nB: Value = Prop.BranchWidth\nLB: Value = Prop.BranchLength\n"
           "a: Value = MIN(90 deg,MAX(15 deg,Prop.Angle))\n"
           "# halber Fuß des Abzweigs auf der Kanalwand, seine Mitte, die Mitte des Austritts\n"
           "F: Value = User.B*0.5/SIN(User.a)\nXc: Value = MAX(User.F,(User.L-User.LB*COS(User.a))*0.5)\n"
           "Ox: Value = User.Xc+User.LB*COS(User.a)\nOy: Value = User.W+User.LB*SIN(User.a)\n")
SYMBOLS.append(fitting(
    "angled_branch", "Angled branch",
    T("Schräger Abzweig", "Angled branch", "Derivación oblicua", "Derivazione obliqua", "Dérivation oblique"),
    T("Abzweig unter einem Winkel (45°) in echter Größe: Durchgang mit schräg abgehendem Abzweig; Breiten, Längen und Winkel in den Shape-Daten.",
      "Branch at an angle (45°) in real size: a straight run with a branch leaving at a slant; widths, lengths and angle in the shape data.",
      "Derivación en ángulo (45°) a tamaño real: paso recto con una derivación oblicua; anchos, longitudes y ángulo en los datos de forma.",
      "Derivazione ad angolo (45°) in grandezza reale: passaggio diritto con una derivazione obliqua; larghezze, lunghezze e angolo nei dati della forma.",
      "Dérivation en biais (45°) en taille réelle : passage droit avec une dérivation oblique ; largeurs, longueurs et angle dans les données de forme."),
    kw("schräger Abzweig, Abzweig 45°, abgeschrägte Verbindung, Schrägabzweig, Hosenabzweig", "angled branch, 45° branch, lateral, angled connection",
       "derivación oblicua, derivación a 45°, conexión inclinada", "derivazione obliqua, derivazione a 45°, stacco inclinato",
       "dérivation oblique, piquage à 45°, raccord en biais"),
    "Schräger Abzweig (SH-185, Visio: Abgeschrägte Verbindung): Durchgang Prop.Length x Prop.Width, der Abzweig\n"
    "Prop.BranchWidth breit unter Prop.Angle (Vorgabe 45°, 90° = T-Stück) zur Strömungsrichtung, Prop.BranchLength von der\n"
    "Kanalwand bis zur Mitte des Austritts; der Abzweig steht mittig über dem Durchgang.  Punkte: Eintritt, Durchgang,\n"
    "Abzweig.",
    "MAX(User.L,User.Ox+User.B*0.5*SIN(User.a))", "User.Oy+User.B*0.5*COS(User.a)",
    length_prop("Width", WIDTH_L, FIT_WIDTH, "400 mm", "16 in")
    + length_prop("Length", LEN_L, T("Länge des Durchgangs", "Length of the straight run", "Longitud del paso recto",
                                     "Lunghezza del passaggio diritto", "Longueur du passage droit"), "800 mm", "32 in")
    + length_prop("BranchWidth", BW_L, BW_P, "250 mm", "10 in")
    + length_prop("BranchLength", BL_L, T("Länge des Abzweigs von der Kanalwand bis zum Austritt", "Length of the branch from the duct wall to its outlet",
                                          "Longitud de la derivación desde la pared hasta la salida", "Lunghezza della derivazione dalla parete all'uscita",
                                          "Longueur de la dérivation depuis la paroi jusqu'à la sortie"), "300 mm", "12 in")
    + number_prop("Angle", ANGLE_L, AB_ANGLE_P, "45 deg", '"0°"'),
    AB_USER,
    [(poly([("0", "0"), ("User.L", "0"), ("User.L", "User.W"), ("User.Xc+User.F", "User.W"),
            ("User.Ox+User.B*0.5*SIN(User.a)", "User.Oy-User.B*0.5*COS(User.a)"), ("User.Ox-User.B*0.5*SIN(User.a)", "User.Oy+User.B*0.5*COS(User.a)"),
            ("User.Xc-User.F", "User.W"), ("0", "User.W")]), {})],
    [("0", "User.W*0.5", "1", "0"), ("User.L", "User.W*0.5", "-1", "0"), ("User.Ox", "User.Oy", "-COS(User.a)", "-SIN(User.a)")],
))

# ---------------------------------------------------------------- offset transition (the transition dropped offset)
SYMBOLS.append(transition(
    "offset_transition", "Offset transition",
    T("Versetzter Übergang", "Offset transition", "Transición desplazada", "Riduzione disassata", "Transformation décalée"),
    T("Übergang mit versetzter Achse in echter Größe (Etage): Breiten, Länge und Versatz in den Shape-Daten; symmetrisch oder einseitig bündig im Kontextmenü.",
      "Transition with an offset axis in real size: widths, length and offset in the shape data; centred or flat on one side in the context menu.",
      "Transición con eje desplazado a tamaño real: anchos, longitud y desplazamiento en los datos de forma; simétrica o plana a un lado en el menú contextual.",
      "Riduzione con asse disassato in grandezza reale: larghezze, lunghezza e disassamento nei dati della forma; simmetrica o piana su un lato nel menu contestuale.",
      "Transformation à axe décalé en taille réelle : largeurs, longueur et décalage dans les données de forme ; symétrique ou plate d'un côté dans le menu contextuel."),
    kw("versetzter Übergang, Etage, Versatz, Versprung, exzentrischer Übergang, Übergang", "offset transition, offset, eccentric transition, jog",
       "transición desplazada, desvío, transición excéntrica", "riduzione disassata, salto, riduzione eccentrica",
       "transformation décalée, dévoiement, transformation excentrée"),
    "Versetzter Übergang (SH-185, Visio: Versetzter Übergang; DIN EN 1505 Etage/Übergang): derselbe Master wie der\n"
    "Übergang, abgelegt mit der Lage „Versetzt“ (Prop.Offset 200 mm); mit gleichen Breiten eine Etage.",
    form=2, w2=(250, 10), offset=(200, 8),
))

# ---------------------------------------------------------------- flange (docks into a duct)
SYMBOLS.append(in_duct(
    "flange", "Duct flange",
    T("Kanalverbindung", "Duct connection", "Unión de conducto", "Giunzione del canale", "Jonction de gaine"),
    T("Flanschverbindung zweier Kanalstücke: auf einen Kanal gezogen dockt sie hinein und nimmt seine Breite an; die Flansche stehen über.",
      "Flanged joint of two duct sections: dragged onto a duct it docks into it and takes its width; the flanges stand out.",
      "Unión con bridas de dos tramos de conducto: arrastrada sobre un conducto se acopla y toma su ancho; las bridas sobresalen.",
      "Giunzione a flangia di due tratti di canale: trascinata su un canale vi si aggancia e ne prende la larghezza; le flange sporgono.",
      "Jonction à brides de deux tronçons de gaine : glissée sur une gaine, elle s'y insère et prend sa largeur ; les brides dépassent."),
    kw("Kanalverbindung, Verbindung, Flansch, Flanschverbindung, Profilrahmen, Stoß", "duct connection, connection, flange, flanged joint, joint",
       "unión, brida, unión con bridas", "giunzione, flangia, giunto flangiato", "jonction, bride, raccord à brides"),
    "Kanalverbindung (SH-185, Visio: Verbindung): 1D im Kanal, 40 mm lang; zwei Flanschrahmen (je 16 mm) mit der Fuge\n"
    "dazwischen, 30 mm über die Kanalwände stehend (User.O, echtes Maß; Deutung).",
    length=(40, 1.6),
    user="# Überstand der Flansche über die Kanalwand (echtes Maß)\nO: Value = 30 mm\n   Value.us = 1.2 in\n",
    draw=[(rect("0", "-User.O", "Width*0.4", "Height+User.O"), {"comment": "Flansch am Ende des ersten Kanals"}),
          (rect("Width*0.6", "-User.O", "Width", "Height+User.O"), {"comment": "Flansch am Anfang des zweiten"})],
))

# ---------------------------------------------------------------- flexible connection (docks into a duct)
FX_L = T("Darstellung", "Drawing", "Representación", "Rappresentazione", "Représentation")
FX_P = T("Faltenbalg (Seiten im Zickzack) oder schraffiertes Segeltuch", "Bellows (zigzag sides) or hatched canvas",
         "Fuelle (lados en zigzag) o lona rayada", "Soffietto (lati a zigzag) o tela tratteggiata", "Soufflet (côtés en zigzag) ou toile hachurée")
FX_O = T("Faltenbalg;Schraffiert", "Bellows;Hatched", "Fuelle;Rayado", "Soffietto;Tratteggiato", "Soufflet;Hachuré")
fu, fp, fa = choice_rows("Kind", FX_L, FX_P, FX_O, 0)
A = "MIN(Height*0.1,Width*0.2)"


def wx(i):
    return "0" if i == 0 else ("Width" if i == 8 else f"Width*{i / 8:g}")


zig = [(wx(i), A if i % 2 else "0") for i in range(0, 9)]
zig += [(wx(i), f"Height-{A}" if i % 2 else "Height") for i in range(8, -1, -1)]
hatch = []
for k in range(4):
    hatch += seg(f"Width*{k / 4:.2f}", "0", f"Width*{(k + 1) / 4:.2f}", "Height")
SYMBOLS.append(in_duct(
    "flexible_connection", "Flexible connection",
    T("Segeltuchstutzen", "Flexible connection", "Conexión flexible", "Giunto antivibrante", "Manchette souple"),
    T("Elastischer Stutzen (Segeltuchstutzen) gegen Körperschall, etwa am Ventilator: auf einen Kanal gezogen dockt er hinein und nimmt seine Breite an; Faltenbalg oder schraffiert im Kontextmenü.",
      "Flexible connection (canvas connector) against structure-borne noise, e.g. at a fan: dragged onto a duct it docks into it and takes its width; bellows or hatched in the context menu.",
      "Conexión flexible (manguito de lona) contra vibraciones, p. ej. en el ventilador: arrastrada sobre un conducto se acopla y toma su ancho; fuelle o rayado en el menú contextual.",
      "Giunto antivibrante (in tela) contro le vibrazioni, ad es. al ventilatore: trascinato su un canale vi si aggancia e ne prende la larghezza; soffietto o tratteggiato nel menu contestuale.",
      "Manchette souple (toile) contre les vibrations, p. ex. au ventilateur : glissée sur une gaine, elle s'y insère et prend sa largeur ; soufflet ou hachuré dans le menu contextuel."),
    kw("Segeltuchstutzen, elastischer Stutzen, flexible Verbindung, Kompensator, Schwingungsdämpfer, Faltenbalg",
       "flexible connection, canvas connector, flexible connector, vibration isolator, bellows", "conexión flexible, manguito de lona, antivibratorio, fuelle",
       "giunto antivibrante, giunto in tela, soffietto", "manchette souple, manchette anti-vibratile, soufflet"),
    "Segeltuchstutzen (SH-185, Visio: Flexible Verbindung 1 / 2 als Darstellung im Kontextmenü): 1D im Kanal, 150 mm;\n"
    "Flanschstriche an beiden Enden 20 mm über die Kanalwand (User.O); Faltenbalg: die Seiten als Zickzack mit vier\n"
    "Falten; schraffiert: die Fläche mit vier schrägen Strichen (beides Deutung).",
    length=(150, 6),
    user="# Überstand der Flanschstriche (echtes Maß)\nO: Value = 20 mm\n   Value.us = 0.8 in\n" + fu, props=fp, actions=fa,
    draw=[(poly(zig), {"noshow": "User.Kind<>0", "comment": "Faltenbalg"}),
          (rect("0", "0", "Width", "Height"), {"noshow": "User.Kind<>1", "comment": "Segeltuch"}),
          (hatch, {"nofill": True, "noshow": "User.Kind<>1"}),
          (seg("0", "-User.O", "0", "Height+User.O") + seg("Width", "-User.O", "Width", "Height+User.O"), {"nofill": True, "comment": "Flansche"})],
))

# ---------------------------------------------------------------- flexible duct
SYMBOLS.append(duct(
    "flexible_duct", "Flexible duct",
    T("Flexschlauch", "Flexible duct", "Conducto flexible", "Condotto flessibile", "Gaine flexible"),
    T("Flexibler Luftkanal (Flexschlauch) in echter Größe: die Seiten als Zickzack in festem Abstand, rund mit Durchmesser und Luftart in den Shape-Daten; ziehen Sie die Enden.",
      "Flexible duct in real size: the sides as a zigzag at a fixed pitch, round, with its diameter and kind of air in the shape data; drag its ends.",
      "Conducto flexible a tamaño real: los lados en zigzag a paso fijo, circular, con diámetro y tipo de aire en los datos de forma; arrastre sus extremos.",
      "Condotto flessibile in grandezza reale: i lati a zigzag a passo fisso, circolare, con diametro e tipo di aria nei dati della forma; trascina le estremità.",
      "Gaine flexible en taille réelle : les côtés en zigzag à pas fixe, circulaire, avec diamètre et type d'air dans les données de forme ; faites glisser ses extrémités."),
    T("Flexschlauch, flexibler Kanal, Flexrohr, Wickelfalzschlauch, Luftschlauch, flexible Rohrleitung, Lüftung, HLK",
      "flexible duct, flex duct, flexible hose, ventilation, HVAC", "conducto flexible, tubo flexible, ventilación, climatización",
      "condotto flessibile, tubo flessibile, ventilazione, HVAC", "gaine flexible, flexible, ventilation, CVC"),
    "Flexschlauch (SH-185, Visio: Flexible Rohrleitung): 1D wie der Luftkanal (dockt Teile an), rund Ø200 mm, 1,5 m lang;\n"
    "die Seiten als Zickzack, eine halbe Welle 1,5 mm auf dem Papier (User.S), höchstens 0,6 mm tief; die Punkte\n"
    "hinter dem Ende fallen auf die Endlinie, so dass der Schlauch beliebig lang sein darf (bis 160 halbe Wellen).",
    width=(200, 8), depth=(200, 8), length=(1500, 60), flexible=True, section=1,
))

# ---------------------------------------------------------------- duct with damper
ku, kp, ka = choice_rows("Kind", KIND_L, KIND_P, KIND_O, 0)
DD_USER = ("# die Klappe in der Mitte: echte Länge, höchstens 80 % des Kanals; ihr Anfang\n"
           "Dl: Value = 250 mm\n    Value.us = 10 in\nDd: Value = MIN(User.Dl,Width*0.8)\nX0: Value = Width*0.5-User.Dd*0.5\n" + ku)
dd = duct(
    "duct_damper", "Duct with damper",
    T("Kanal mit Klappe", "Duct with damper", "Conducto con compuerta", "Canale con serranda", "Gaine avec registre"),
    T("Gerader Luftkanal mit einer Klappe in der Mitte, in echter Größe: Breite, Höhe, Luftart und Art der Klappe (Regel-, Absperr-, Brandschutzklappe) in den Shape-Daten.",
      "Straight duct with a damper in the middle, in real size: width, height, kind of air and kind of damper (control, shut-off, fire) in the shape data.",
      "Conducto recto con una compuerta en el centro, a tamaño real: ancho, alto, tipo de aire y tipo de compuerta (regulación, cierre, cortafuegos) en los datos de forma.",
      "Canale diritto con una serranda al centro, in grandezza reale: larghezza, altezza, tipo di aria e tipo di serranda (regolazione, chiusura, tagliafuoco) nei dati della forma.",
      "Gaine droite avec un registre au milieu, en taille réelle : largeur, hauteur, type d'air et type de registre (réglage, arrêt, coupe-feu) dans les données de forme."),
    T("Kanal mit Klappe, Klappe mit Rohrleitung, Regelklappe, Absperrklappe, Brandschutzklappe, BSK, Luftkanal, HLK",
      "duct with damper, damper, control damper, shut-off damper, fire damper, duct, HVAC",
      "conducto con compuerta, compuerta, cortafuegos, climatización", "canale con serranda, serranda, tagliafuoco, HVAC",
      "gaine avec registre, registre, clapet coupe-feu, CVC"),
    "Kanal mit Klappe (SH-185, Visio: Klappe mit Rohrleitung): der Luftkanal (1D, Andocken) mit der Klappe in der Mitte,\n"
    "250 mm lang (User.Dl, echtes Maß; höchstens 80 % des Kanals): Flanschstriche, das Blatt schräg, Drehpunkt;\n"
    "Brandschutzklappe mit dem Blatt als Umriss (eine Fläche über dem Kanal gäbe nach Gerade-Ungerade ein Loch).\n"
    "Die Beschriftung links von der Klappe.",
    extra_user=DD_USER, extra_props=kp, extra_actions=ka,
    extra_draw=[
        (seg("User.X0", "0", "User.X0", "Height") + seg("User.X0+User.Dd", "0", "User.X0+User.Dd", "Height"),
         {"nofill": True, "comment": "die Klappe: Flanschstriche"}),
        (seg("User.X0+User.Dd*0.2", "Height*0.12", "User.X0+User.Dd*0.8", "Height*0.88"), {"nofill": True, "noshow": "User.Kind=2"}),
        (poly([("User.X0+User.Dd*0.2", "Height*0.12"), ("User.X0+User.Dd*0.27", "Height*0.08"), ("User.X0+User.Dd*0.8", "Height*0.88"),
               ("User.X0+User.Dd*0.73", "Height*0.92")]), {"nofill": True, "noshow": "User.Kind<>2", "comment": "Brandschutzklappe: Blatt"}),
        ([f"Ellipse  X = User.X0+User.Dd*0.5; Y = Height*0.5; A = User.X0+User.Dd*0.5+{PIV}; B = Height*0.5; C = User.X0+User.Dd*0.5; "
          f"D = Height*0.5+{PIV}\n"], {"nofill": True, "noshow": "User.Kind=1", "comment": "Drehpunkt"}),
    ],
)
dd.cells(TxtPinX="MAX(User.X0,1 mm)*0.5", TxtWidth="MAX(User.X0,1 mm)")
SYMBOLS.append(dd)

# ---------------------------------------------------------------- silencer (docks into a duct)
baffles = []
for y0, y1 in ((0.2, 0.4), (0.6, 0.8)):
    baffles += rect("Width*0.1", f"Height*{y0}", "Width*0.9", f"Height*{y1}")
    for k in range(8):
        baffles += seg(f"Width*{0.1 + 0.1 * k:.2f}", f"Height*{y0}", f"Width*{0.2 + 0.1 * k:.2f}", f"Height*{y1}")
SYMBOLS.append(in_duct(
    "duct_silencer", "Duct silencer",
    T("Kulissenschalldämpfer", "Duct silencer", "Silenciador de conducto", "Silenziatore da canale", "Silencieux de gaine"),
    T("Kulissenschalldämpfer im Luftkanal in echter Größe: auf einen Kanal gezogen dockt er hinein und nimmt seine Breite an.",
      "Splitter silencer in a duct in real size: dragged onto a duct it docks into it and takes its width.",
      "Silenciador de bafles en el conducto a tamaño real: arrastrado sobre un conducto se acopla y toma su ancho.",
      "Silenziatore a setti nel canale in grandezza reale: trascinato su un canale vi si aggancia e ne prende la larghezza.",
      "Silencieux à baffles dans la gaine en taille réelle : glissé sur une gaine, il s'y insère et prend sa largeur."),
    kw("Schalldämpfer, Kulissenschalldämpfer, Kulissen, Dämpfer, Telefonieschalldämpfer", "silencer, sound attenuator, splitter silencer, baffles",
       "silenciador, atenuador acústico, bafles", "silenziatore, attenuatore acustico, setti", "silencieux, atténuateur acoustique, baffles"),
    "Kulissenschalldämpfer (SH-185, kein eigenes Visio-Shape; Visio: Dämpfer in HKL-Elemente): 1D im Kanal, 1000 mm lang;\n"
    "zwei Kulissen (je 20 % der Breite, 80 % der Länge) mit schräger Schraffur für den Dämmstoff (Deutung).",
    length=(1000, 40),
    draw=[(rect("0", "0", "Width", "Height"), {}), (baffles, {"nofill": True, "comment": "Kulissen mit Schraffur"})],
))

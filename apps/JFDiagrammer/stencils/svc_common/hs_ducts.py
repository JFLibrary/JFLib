# hs_ducts.py -- (JD44) the masters of "HLK-Kanäle" (stencils/hvac_ducts, SH-185) for make_services.py,
# first part (probe sheet): ducts in real sizes on a plan of 1:50 (svc_common/ducts.py).  A straight
# duct is a 1-D shape on its axis whose width is shape data; fittings are 2-D shapes whose sizes are
# shape data (Width/Height GUARD, locked) with connection points on the axis at their ends; dampers
# and volume flow controllers dock into a duct (diagram_core::plan, User.JFD_DockKind 1).
#
# Duct plans after DIN EN 12792 / DIN 1946: the duct in plan view as its outline in real size, the
# cross-section (400×200, Ø250) and the kind of air in it.

from ducts import (T, duct, in_duct, fitting, length_prop, number_prop, choice_rows, q, moveto, lineto, earcto, poly, rect, seg,
                   arrow_rows, WIDTH_L, FIT_WIDTH)

SYMBOLS = []

KW_DUCT = T("Luftkanal, Kanal, Lüftungskanal, Lüftung, HLK, RLT, Grundriss, DIN EN 12792",
            "duct, air duct, ductwork, ventilation, HVAC, floor plan",
            "conducto, conducto de aire, ventilación, climatización, plano",
            "canale, canale d'aria, condotta, ventilazione, HVAC, pianta",
            "gaine, gaine d'air, conduit, ventilation, CVC, plan")

# ---------------------------------------------------------------- straight duct
SYMBOLS.append(duct(
    "duct", "Duct",
    T("Luftkanal", "Duct", "Conducto", "Canale", "Gaine"),
    T("Gerader Luftkanal in echter Größe: Breite, Höhe und Luftart in den Shape-Daten; ziehen Sie die Enden. Klappen docken in den Kanal.",
      "Straight duct in real size: width, height and kind of air in the shape data; drag its ends. Dampers dock into the duct.",
      "Conducto recto a tamaño real: ancho, alto y tipo de aire en los datos de forma; arrastre sus extremos. Las compuertas se acoplan al conducto.",
      "Canale diritto in grandezza reale: larghezza, altezza e tipo di aria nei dati della forma; trascina le estremità. Le serrande si agganciano al canale.",
      "Gaine droite en taille réelle : largeur, hauteur et type d'air dans les données de forme ; faites glisser ses extrémités. Les registres s'insèrent dans la gaine."),
    KW_DUCT,
    "Luftkanal (SH-185, Visio: Gerade Rohrleitung): 1D auf der Achse wie die Wand (JD31), Height = Prop.Width;\n"
    "Umriss in echter Größe, getönt nach der Luftart (DIN EN 16798-3), Text = Kürzel und Querschnitt (Feld).",
))

# ---------------------------------------------------------------- elbow
ELBOW_USER = ("W: Value = Prop.Width\nR: Value = MAX(Prop.Radius,Prop.Width*0.05)\nRo: Value = User.R+User.W\n"
              "A: Value = MIN(180 deg,MAX(5 deg,Prop.Angle))\n")
RADIUS_L = T("Innenradius", "Inner radius", "Radio interior", "Raggio interno", "Rayon intérieur")
RADIUS_P = T("Radius der Innenseite des Bogens", "Radius of the inner side of the bend", "Radio del lado interior del codo",
             "Raggio del lato interno della curva", "Rayon du côté intérieur du coude")
ANGLE_L = T("Winkel", "Angle", "Ángulo", "Angolo", "Angle")
ANGLE_P = T("Umlenkwinkel des Bogens (5° bis 180°)", "Angle of the bend (5° to 180°)", "Ángulo del codo (5° a 180°)",
            "Angolo della curva (da 5° a 180°)", "Angle du coude (5° à 180°)")
ox, oy = "User.Ro*SIN(User.A)", "User.Ro-User.Ro*COS(User.A)"
ix, iy = "User.R*SIN(User.A)", "User.Ro-User.R*COS(User.A)"
mid_o = ("User.Ro*SIN(User.A/2)", "User.Ro-User.Ro*COS(User.A/2)")
mid_i = ("User.R*SIN(User.A/2)", "User.Ro-User.R*COS(User.A/2)")
SYMBOLS.append(fitting(
    "elbow", "Elbow",
    T("Bogen", "Elbow", "Codo", "Curva", "Coude"),
    T("Kanalbogen in echter Größe: Breite, Innenradius und Winkel (5° bis 180°) in den Shape-Daten; die Kanäle kleben an seinen Enden.",
      "Duct elbow in real size: width, inner radius and angle (5° to 180°) in the shape data; the ducts glue to its ends.",
      "Codo de conducto a tamaño real: ancho, radio interior y ángulo (5° a 180°) en los datos de forma; los conductos se pegan a sus extremos.",
      "Curva del canale in grandezza reale: larghezza, raggio interno e angolo (da 5° a 180°) nei dati della forma; i canali si incollano alle estremità.",
      "Coude de gaine en taille réelle : largeur, rayon intérieur et angle (5° à 180°) dans les données de forme ; les gaines se collent à ses extrémités."),
    T("Bogen, Kanalbogen, Krümmer, Formstück, Luftkanal, Lüftung, HLK", "elbow, bend, duct elbow, fitting, duct, ventilation, HVAC",
      "codo, curva, accesorio, conducto, ventilación", "curva, gomito, raccordo, canale, ventilazione", "coude, courbe, raccord, gaine, ventilation"),
    "Bogen (SH-185, Visio: Variable Krümmung): Kreisringstück, Eintritt links nach rechts, dreht gegen den\n"
    "Uhrzeigersinn um Prop.Angle; die Box aus Radius und Winkel (GUARD), Punkte auf der Achse an beiden Enden.",
    f"IF(User.A<=90 deg,{ox},User.Ro)", f"User.Ro-IF(User.A<=90 deg,User.R*COS(User.A),User.Ro*COS(User.A))",
    length_prop("Width", WIDTH_L, FIT_WIDTH, "400 mm", "16 in") + length_prop("Radius", RADIUS_L, RADIUS_P, "200 mm", "8 in")
    + number_prop("Angle", ANGLE_L, ANGLE_P, "90 deg", '"0°"'),
    ELBOW_USER,
    [([moveto("0", "0"), earcto(ox, oy, mid_o[0], mid_o[1]), lineto(ix, iy), earcto("0", "User.W", mid_i[0], mid_i[1]), lineto("0", "0")], {})],
    [("0", "User.W*0.5", "1", "0"),
     ("(User.R+User.W*0.5)*SIN(User.A)", "User.Ro-(User.R+User.W*0.5)*COS(User.A)", "-COS(User.A)", "-SIN(User.A)")],
))

# ---------------------------------------------------------------- tee
LEN_L = T("Länge", "Length", "Longitud", "Lunghezza", "Longueur")
LEN_P = T("Länge des Durchgangs", "Length of the straight run", "Longitud del paso recto", "Lunghezza del passaggio diritto",
          "Longueur du passage droit")
BW_L = T("Breite Abzweig", "Branch width", "Ancho de la derivación", "Larghezza derivazione", "Largeur de la dérivation")
BW_P = T("Breite des Abzweigs", "Width of the branch", "Ancho de la derivación", "Larghezza della derivazione", "Largeur de la dérivation")
BL_L = T("Länge Abzweig", "Branch length", "Longitud de la derivación", "Lunghezza derivazione", "Longueur de la dérivation")
BL_P = T("Länge des Abzweigs ab dem Durchgang", "Length of the branch from the straight run", "Longitud de la derivación desde el paso",
         "Lunghezza della derivazione dal passaggio", "Longueur de la dérivation depuis le passage")
TEE_USER = "W: Value = Prop.Width\nL: Value = MAX(Prop.Length,Prop.BranchWidth)\nB: Value = Prop.BranchWidth\nLB: Value = Prop.BranchLength\n"
SYMBOLS.append(fitting(
    "tee", "Tee",
    T("T-Stück", "Tee", "Pieza en T", "Raccordo a T", "Té"),
    T("T-Stück in echter Größe: Breiten und Längen von Durchgang und Abzweig in den Shape-Daten; drei Enden für die Kanäle.",
      "Tee in real size: widths and lengths of the run and the branch in the shape data; three ends for the ducts.",
      "Pieza en T a tamaño real: anchos y longitudes del paso y la derivación en los datos de forma; tres extremos para los conductos.",
      "Raccordo a T in grandezza reale: larghezze e lunghezze di passaggio e derivazione nei dati della forma; tre estremità per i canali.",
      "Té en taille réelle : largeurs et longueurs du passage et de la dérivation dans les données de forme ; trois extrémités pour les gaines."),
    T("T-Stück, Abzweig, Formstück, Luftkanal, Lüftung, HLK", "tee, branch, fitting, duct, ventilation, HVAC",
      "pieza en T, derivación, accesorio, conducto", "raccordo a T, derivazione, canale", "té, dérivation, raccord, gaine"),
    "T-Stück (SH-185, Visio: T-Verbindung): Durchgang Prop.Length x Prop.Width, Abzweig mittig nach oben.",
    "User.L", "User.W+User.LB",
    length_prop("Width", WIDTH_L, FIT_WIDTH, "400 mm", "16 in") + length_prop("Length", LEN_L, LEN_P, "800 mm", "32 in")
    + length_prop("BranchWidth", BW_L, BW_P, "300 mm", "12 in") + length_prop("BranchLength", BL_L, BL_P, "300 mm", "12 in"),
    TEE_USER,
    [(poly([("0", "0"), ("User.L", "0"), ("User.L", "User.W"), ("(User.L+User.B)*0.5", "User.W"), ("(User.L+User.B)*0.5", "User.W+User.LB"),
            ("(User.L-User.B)*0.5", "User.W+User.LB"), ("(User.L-User.B)*0.5", "User.W"), ("0", "User.W")]), {})],
    [("0", "User.W*0.5", "1", "0"), ("User.L", "User.W*0.5", "-1", "0"), ("User.L*0.5", "User.W+User.LB", "0", "-1")],
))

# ---------------------------------------------------------------- transition
W2_L = T("Breite Austritt", "Outlet width", "Ancho de salida", "Larghezza uscita", "Largeur de sortie")
W2_P = T("Breite am anderen Ende", "Width at the other end", "Ancho en el otro extremo", "Larghezza all'altra estremità", "Largeur à l'autre extrémité")
TL_P = T("Länge des Übergangs", "Length of the transition", "Longitud de la transición", "Lunghezza della riduzione", "Longueur de la transformation")
FORM_L = T("Lage", "Alignment", "Alineación", "Allineamento", "Alignement")
FORM_P = T("Die Achsen fluchten (symmetrisch), eine Seite ist bündig, oder der Austritt ist um den Versatz verschoben",
           "The axes line up (centred), one side is flat, or the outlet is shifted by the offset",
           "Los ejes alineados (simétrica), un lado plano, o la salida desplazada según el desplazamiento",
           "Gli assi allineati (simmetrica), un lato piano, o l'uscita spostata del disassamento",
           "Les axes alignés (symétrique), un côté plat, ou la sortie décalée de la valeur du décalage")
FORM_O = T("Symmetrisch;Einseitig bündig;Versetzt", "Centred;Flat on one side;Offset", "Simétrica;Plana a un lado;Desplazada",
           "Simmetrica;Piana su un lato;Disassata", "Symétrique;Plate d'un côté;Décalée")
OFF_L = T("Versatz", "Offset", "Desplazamiento", "Disassamento", "Décalage")
OFF_P = T("Versatz der Achse am Austritt (Lage „Versetzt“; negativ: nach unten)", "Offset of the axis at the outlet (alignment “Offset”; negative: downwards)",
          "Desplazamiento del eje a la salida (alineación «Desplazada»; negativo: hacia abajo)",
          "Disassamento dell'asse all'uscita (allineamento «Disassata»; negativo: verso il basso)",
          "Décalage de l'axe à la sortie (alignement « Décalée » ; négatif : vers le bas)")


def transition(file, nameu, names, prompts, keywords, comment, form=0, w2=(250, 10), offset=(200, 8)):
    """a transition from Prop.Width to Prop.Width2 over Prop.Length; the outlet's axis User.O from the
    inlet's: 0, one side flat ((W2-W)/2) or Prop.Offset; User.B the lowest edge (the box's bottom)"""
    fu, fp, fa = choice_rows("Form", FORM_L, FORM_P, FORM_O, form)
    user = ("# Achse des Austritts gegen die des Eintritts; die untere Kante des Kastens\n"
            "O: Value = IF(User.Form=0,0 mm,IF(User.Form=1,(Prop.Width2-Prop.Width)*0.5,Prop.Offset))\n"
            "B: Value = MIN(-Prop.Width*0.5,User.O-Prop.Width2*0.5)\n" + fu)
    return fitting(
        file, nameu, names, prompts, keywords, comment,
        "Prop.Length", "MAX(Prop.Width*0.5,User.O+Prop.Width2*0.5)-User.B",
        length_prop("Width", WIDTH_L, FIT_WIDTH, "400 mm", "16 in") + length_prop("Width2", W2_L, W2_P, f"{w2[0]} mm", f"{w2[1]} in")
        + length_prop("Length", LEN_L, TL_P, "400 mm", "16 in") + fp
        + length_prop("Offset", OFF_L, OFF_P, f"{offset[0]} mm", f"{offset[1]} in"),
        user,
        [(poly([("0", "-Prop.Width*0.5-User.B"), ("Width", "User.O-Prop.Width2*0.5-User.B"), ("Width", "User.O+Prop.Width2*0.5-User.B"),
                ("0", "Prop.Width*0.5-User.B")]), {})],
        [("0", "-User.B", "1", "0"), ("Width", "User.O-User.B", "-1", "0")],
        actions=fa)


SYMBOLS.append(transition(
    "transition", "Duct transition",
    T("Übergang", "Transition", "Transición", "Riduzione", "Transformation"),
    T("Übergangsstück zwischen zwei Kanalbreiten in echter Größe; Breiten, Länge und Versatz in den Shape-Daten, symmetrisch, einseitig bündig oder versetzt im Kontextmenü.",
      "Transition between two duct widths in real size; widths, length and offset in the shape data, centred, flat on one side or offset in the context menu.",
      "Transición entre dos anchos de conducto a tamaño real; anchos, longitud y desplazamiento en los datos de forma, simétrica, plana a un lado o desplazada en el menú contextual.",
      "Riduzione tra due larghezze di canale in grandezza reale; larghezze, lunghezza e disassamento nei dati della forma, simmetrica, piana su un lato o disassata nel menu contestuale.",
      "Transformation entre deux largeurs de gaine en taille réelle ; largeurs, longueur et décalage dans les données de forme, symétrique, plate d'un côté ou décalée dans le menu contextuel."),
    T("Übergang, Reduzierung, Erweiterung, Formstück, Übergangsstück, Luftkanal, HLK", "transition, reducer, taper, fitting, duct, HVAC",
      "transición, reducción, accesorio, conducto", "riduzione, raccordo, canale", "transformation, réduction, raccord, gaine"),
    "Übergang (SH-185, Visio: Übergang): Trapez von Prop.Width auf Prop.Width2 über Prop.Length; Lage im Kontextmenü:\n"
    "symmetrisch zur Achse, einseitig bündig (untere Kante durchgehend) oder um Prop.Offset versetzt (auch als eigener\n"
    "Master „Versetzter Übergang“).  Die Punkte liegen auf den Achsen von Ein- und Austritt.",
))

# ---------------------------------------------------------------- damper (docks into a duct)
KIND_L = T("Art", "Kind", "Tipo", "Tipo", "Type")
KIND_P = T("Regelklappe, Absperrklappe oder Brandschutzklappe", "Control damper, shut-off damper or fire damper",
           "Compuerta de regulación, de cierre o cortafuegos", "Serranda di regolazione, di chiusura o tagliafuoco",
           "Registre de réglage, d'arrêt ou coupe-feu")
KIND_O = T("Regelklappe;Absperrklappe;Brandschutzklappe", "Control damper;Shut-off damper;Fire damper",
           "Compuerta de regulación;Compuerta de cierre;Compuerta cortafuegos", "Serranda di regolazione;Serranda di chiusura;Serranda tagliafuoco",
           "Registre de réglage;Registre d'arrêt;Clapet coupe-feu")
ku, kp, ka = choice_rows("Kind", KIND_L, KIND_P, KIND_O, 0)
PIV = "MIN(Width,Height)*0.08"
SYMBOLS.append(in_duct(
    "damper", "Damper",
    T("Klappe", "Damper", "Compuerta", "Serranda", "Registre"),
    T("Klappe im Luftkanal: auf einen Kanal gezogen dockt sie hinein und nimmt seine Breite an. Regel-, Absperr- oder Brandschutzklappe im Kontextmenü.",
      "Damper in a duct: dragged onto a duct it docks into it and takes its width. Control, shut-off or fire damper in the context menu.",
      "Compuerta en el conducto: arrastrada sobre un conducto se acopla y toma su ancho. Regulación, cierre o cortafuegos en el menú contextual.",
      "Serranda nel canale: trascinata su un canale vi si aggancia e ne prende la larghezza. Regolazione, chiusura o tagliafuoco nel menu contestuale.",
      "Registre dans la gaine : glissé sur une gaine, il s'y insère et prend sa largeur. Réglage, arrêt ou coupe-feu dans le menu contextuel."),
    T("Klappe, Regelklappe, Jalousieklappe, Absperrklappe, Brandschutzklappe, BSK, Luftkanal, HLK", "damper, control damper, shut-off damper, fire damper, duct, HVAC",
      "compuerta, regulación, cortafuegos, conducto", "serranda, regolazione, tagliafuoco, canale", "registre, clapet, coupe-feu, gaine"),
    "Klappe (SH-185, Visio: Klappe): 1D längs im Kanal (Deutung nach DIN EN 12792): Flanschstriche an beiden\n"
    "Enden, das Klappenblatt schräg mit dem Drehpunkt; Brandschutzklappe mit vollem Blatt.",
    length=(250, 10),
    draw=[
        (seg("0", "0", "0", "Height") + seg("Width", "0", "Width", "Height"), {"nofill": True}),
        (seg("Width*0.2", "Height*0.12", "Width*0.8", "Height*0.88"), {"nofill": True, "noshow": "User.Kind=2"}),
        (poly([("Width*0.2", "Height*0.12"), ("Width*0.27", "Height*0.08"), ("Width*0.8", "Height*0.88"), ("Width*0.73", "Height*0.92")]),
         {"noshow": "User.Kind<>2", "comment": "Brandschutzklappe: volles Blatt"}),
        ([f"Ellipse  X = Width*0.5; Y = Height*0.5; A = Width*0.5+{PIV}; B = Height*0.5; C = Width*0.5; D = Height*0.5+{PIV}\n"],
         {"noshow": "User.Kind=1", "comment": "Drehpunkt (Regelklappe)"}),
    ],
    user=ku, props=kp, actions=ka,
))

# ---------------------------------------------------------------- volume flow controller (docks into a duct)
VAV_ARROW = arrow_rows("Width*0.12", "Height*0.12", "Width*0.88", "Height*0.88", "MIN(Width,Height)*0.25")
SYMBOLS.append(in_duct(
    "vav_box", "VAV box",
    T("Volumenstromregler", "VAV box", "Regulador de caudal", "Regolatore di portata", "Régulateur de débit"),
    T("Volumenstromregler im Luftkanal: auf einen Kanal gezogen dockt er hinein und nimmt seine Breite an.",
      "Variable air volume controller in a duct: dragged onto a duct it docks into it and takes its width.",
      "Regulador de caudal variable en el conducto: arrastrado sobre un conducto se acopla y toma su ancho.",
      "Regolatore di portata variabile nel canale: trascinato su un canale vi si aggancia e ne prende la larghezza.",
      "Régulateur de débit variable dans la gaine : glissé sur une gaine, il s'y insère et prend sa largeur."),
    T("Volumenstromregler, VVS, VAV, Regler, Luftkanal, HLK", "VAV box, variable air volume, flow controller, duct, HVAC",
      "regulador de caudal, VAV, conducto", "regolatore di portata, VAV, canale", "régulateur de débit, VAV, gaine"),
    "Volumenstromregler (SH-185, Visio: VAV-Box): 1D im Kanal, Rechteck mit dem Pfeil der Verstellbarkeit über die\n"
    "Diagonale (Deutung nach DIN EN 12792: veränderlicher Volumenstrom); die Spitze als Umriss, ihre Form aus der\n"
    "normierten Richtung, so dass sie bei jeder Länge gleich bleibt.",
    length=(500, 20),
    draw=[
        (rect("0", "0", "Width", "Height"), {}),
        (VAV_ARROW[0] + VAV_ARROW[1], {"nofill": True, "comment": "Pfeil mit Spitze (Umriss)"}),
    ],
))

# ---------------------------------------------------------------- vertical duct
DIR_L = T("Richtung", "Direction", "Dirección", "Direzione", "Direction")
DIR_P = T("Kanal steigt (eine Diagonale) oder fällt (zwei Diagonalen)", "Duct rises (one diagonal) or drops (two diagonals)",
          "El conducto sube (una diagonal) o baja (dos diagonales)", "Il canale sale (una diagonale) o scende (due diagonali)",
          "La gaine monte (une diagonale) ou descend (deux diagonales)")
DIR_O = T("Steigend;Fallend", "Rising;Dropping", "Ascendente;Descendente", "Ascendente;Discendente", "Montante;Descendante")
du, dp, da = choice_rows("Direction", DIR_L, DIR_P, DIR_O, 0)
riser = fitting(
    "vertical_duct", "Vertical duct",
    T("Senkrechter Kanal", "Vertical duct", "Conducto vertical", "Canale verticale", "Gaine verticale"),
    T("Senkrechter Kanal im Grundriss (Querschnitt in echter Größe): steigend mit einer, fallend mit zwei Diagonalen; Breite und Höhe in den Shape-Daten.",
      "Vertical duct in plan (cross-section in real size): rising with one, dropping with two diagonals; width and depth in the shape data.",
      "Conducto vertical en planta (sección a tamaño real): ascendente con una, descendente con dos diagonales; ancho y fondo en los datos de forma.",
      "Canale verticale in pianta (sezione in grandezza reale): ascendente con una, discendente con due diagonali; larghezza e profondità nei dati della forma.",
      "Gaine verticale en plan (section en taille réelle) : montante avec une, descendante avec deux diagonales ; largeur et profondeur dans les données de forme."),
    T("senkrechter Kanal, Steigkanal, Schacht, Durchbruch, Luftkanal, HLK", "vertical duct, riser, shaft, duct, HVAC",
      "conducto vertical, montante, conducto", "canale verticale, montante, canale", "gaine verticale, colonne, gaine"),
    "Senkrechter Kanal (SH-185, Visio: Vertikale Rohrleitung): Querschnitt Prop.Width x Prop.Depth mit Diagonale\n"
    "(steigend) oder Kreuz (fallend) -- Deutung.",
    "Prop.Width", "Prop.Depth",
    length_prop("Width", WIDTH_L, FIT_WIDTH, "400 mm", "16 in")
    + length_prop("Depth", T("Tiefe", "Depth", "Fondo", "Profondità", "Profondeur"),
                  T("Zweite Seite des Querschnitts", "Second side of the cross-section", "Segundo lado de la sección", "Secondo lato della sezione",
                    "Second côté de la section"), "250 mm", "10 in") + dp,
    du,
    [(rect("0", "0", "Width", "Height"), {}),
     (seg("0", "0", "Width", "Height"), {"nofill": True}),
     (seg("0", "Height", "Width", "0"), {"nofill": True, "noshow": "User.Direction=0"})],
    [("Width*0.5", "0", "0", "1"), ("Width", "Height*0.5", "-1", "0"), ("Width*0.5", "Height", "0", "-1"), ("0", "Height*0.5", "1", "0")],
    actions=da,
)
SYMBOLS.append(riser)

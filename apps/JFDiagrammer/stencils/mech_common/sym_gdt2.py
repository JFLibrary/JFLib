# sym_gdt2.py -- (JD41) the further masters of "Form- und Lagetoleranzen" (stencils/mech_tolerances, SH-078)
# for make_mech.py, after the probe sheet's sym_gdt.py: the 14 characteristics of ISO 1101 as frames of
# their own, the frames with no, one, two and three datums, the single-cell frame, the datum target
# (ISO 5459), the older datum forms, notes with leaders (ISO 128-22), a text block and the small
# dimensioning signs (ISO 129-1, ISO 3040, ISO 15786) that go in front of or next to a value.  Paper
# size (annot.py).
#
# - Frames: sym_gdt.frame() preset; form tolerances without a datum, orientation, location and run-out
#   tolerances with datum A.
# - Datum target: the frame of ISO 5459 (a circle divided in two: the size of a target area above,
#   letter and number below, fields from the shape data), a leader to the yellow handle where the
#   target is drawn: a point (cross), a line (two crosses, the second at a handle of its own) or an
#   area (hatched, outlined by a double-dashed line).
# - Notes: the shape's own text (typed), the box or the shoulder as wide as the text (TEXTWIDTH), a
#   straight leader from the nearer side to the handle ending in an arrowhead, a dot or nothing.
# - Signs: drawn in a box of text height (10 pt, capitals about 2.5 mm), no text of their own.

import math

from make_pid import T, line, circle, arc, ink, path
from annot import Annot, u, text_part, toggle_action, list_actions, list_prop, bool_prop, text_prop, text_block, low, kw_join, LANGS
from strokes import text as strokes
from sym_gdt import frame, datum_feature, CHARACTERISTICS, L_LEAD, P_LEAD, TIP_LEAD

SYMBOLS = []


def add(a):
    SYMBOLS.append(a)
    return a


# ---------------------------------------------------------------- the 14 characteristics (ISO 1101)
GROUPS = [
    T("Formtoleranz", "form tolerance", "tolerancia de forma", "tolleranza di forma", "tolérance de forme"),
    T("Richtungstoleranz", "orientation tolerance", "tolerancia de orientación", "tolleranza di orientamento", "tolérance d'orientation"),
    T("Ortstoleranz", "location tolerance", "tolerancia de posición", "tolleranza di posizione", "tolérance de position"),
    T("Lauftoleranz", "run-out tolerance", "tolerancia de oscilación", "tolleranza di oscillazione", "tolérance de battement"),
]
# index into CHARACTERISTICS: NameU, file, group, tolerance, Ø, datums, Visio (de, en), note for the comment
CHARS = [
    (0, "Straightness tolerance", "tol_straightness", 0, "0.02", False, [], ("Geradheit", "Straightness"), ""),
    (1, "Flatness tolerance", "tol_flatness", 0, "0.05", False, [], ("Flachheit", "Flatness"), ""),
    (2, "Roundness tolerance", "tol_roundness", 0, "0.01", False, [], ("Kreis", "Circularity"), ""),
    (3, "Cylindricity tolerance", "tol_cylindricity", 0, "0.02", False, [], ("Zylindrisch", "Cylindricity"), ""),
    (4, "Line profile tolerance", "tol_line_profile", 0, "0.1", False, [], ("Linienprofil", "Profile of a line"),
     "Ohne Bezug Formtoleranz; mit Bezug (in den Shape-Daten eintragen) Richtungs- oder Ortstoleranz."),
    (5, "Surface profile tolerance", "tol_surface_profile", 0, "0.2", False, [], ("Flächenprofil", "Profile of a surface"),
     "Ohne Bezug Formtoleranz; mit Bezug (in den Shape-Daten eintragen) Richtungs- oder Ortstoleranz."),
    (6, "Parallelism tolerance", "tol_parallelism", 1, "0.05", False, ["A"], ("Parallelität", "Parallelism"), ""),
    (7, "Perpendicularity tolerance", "tol_perpendicularity", 1, "0.1", False, ["A"], ("Rechter Winkel", "Perpendicularity"), ""),
    (8, "Angularity tolerance", "tol_angularity", 1, "0.1", False, ["A"], ("Winkel", "Angularity"),
     "Der Sollwinkel steht als theoretisch genaues Maß in der Zeichnung (Einfacher Rahmen)."),
    (9, "Position tolerance", "tol_position", 2, "0.2", True, ["A"], ("Position", "Position"),
     "Ø vor dem Wert: zylindrische Toleranzzone (Bohrungen, Achsen)."),
    (10, "Coaxiality tolerance", "tol_coaxiality", 2, "0.03", True, ["A"], ("Konzentrizität", "Concentricity"),
     "Koaxialität (Achse) und Konzentrizität (Mittelpunkt) haben dasselbe Zeichen; Visios Name meint dieses."),
    (11, "Symmetry tolerance", "tol_symmetry", 2, "0.1", False, ["A"], ("Symmetrie", "Symmetry"), ""),
    (12, "Circular run-out tolerance", "tol_runout", 3, "0.03", False, ["A"], ("Kreisförm. Auslauf", "Circular runout"),
     "Lauf = Rund-, Plan- oder Richtungslauf; Visios „Auslauf“ ist eine Fehlübersetzung von run-out."),
    (13, "Total run-out tolerance", "tol_total_runout", 3, "0.05", False, ["A"], ("Vollst. Auslauf", "Total runout"),
     "Gesamtlauf = Gesamtrund- oder Gesamtplanlauf."),
]
EXTRA_KW = {
    0: T("Gerade", "straight", "recta", "retta", "droite"),
    1: T("Ebene", "flat", "plano", "piano", "plan"),
    2: T("Rundheit", "circularity", "círculo", "cerchio", "cercle"),
    7: T("Rechtwinkligkeit", "squareness", "escuadra", "squadratura", "équerrage"),
    9: T("Positionstoleranz", "true position", "posición verdadera", "posizione", "position"),
    10: T("Koaxialität", "concentricity", "concentricidad", "concentricità", "concentricité"),
    12: T("Rundlauf, Planlauf", "radial run-out, axial run-out", "oscilación radial", "oscillazione radiale", "battement radial"),
    13: T("Gesamtrundlauf", "total radial run-out", "oscilación total radial", "oscillazione totale radiale", "battement total radial"),
}
TF = T("Toleranzrahmen", "feature control frame", "marco de tolerancia", "riquadro di tolleranza", "cadre de tolérance")


def char_texts(k, g, datums):
    name = CHARACTERISTICS[k][0]
    grp = GROUPS[g]
    with_d = bool(datums)
    fr_name = name["fr"]
    fr_de = ("d'" if fr_name[:1].lower() in "aeiouéèh" else "de ") + low(fr_name)
    desc = T(
        f"Toleranzrahmen {name['de']} ({grp['de']}) nach ISO 1101 {'mit Bezug A' if with_d else 'ohne Bezug'}; Wert, Bezüge und Zusatzzeichen aus den Shape-Daten.",
        f"Tolerance frame for {low(name['en'])} ({grp['en']}) to ISO 1101, {'with datum A' if with_d else 'without a datum'}; value, datums and modifier from the shape data.",
        f"Marco de tolerancia de {low(name['es'])} ({grp['es']}) según ISO 1101, {'con referencia A' if with_d else 'sin referencia'}; valor, referencias y modificador de los datos de forma.",
        f"Riquadro di tolleranza di {low(name['it'])} ({grp['it']}) secondo ISO 1101, {'con riferimento A' if with_d else 'senza riferimento'}; valore, riferimenti e modificatore dai dati forma.",
        f"Cadre de tolérance {fr_de} ({grp['fr']}) selon l'ISO 1101, {'avec la référence A' if with_d else 'sans référence'} ; valeur, références et modificateur tirés des données.",
    )
    return desc


for k, nameu, file, g, tol, dia, datums, visio, note in CHARS:
    name = CHARACTERISTICS[k][0]
    vis_kw = T(visio[0].replace("Kreisförm.", "Kreisförmiger").replace("Vollst.", "Vollständiger"), low(visio[1]), "", "", "")
    keywords = kw_join(T(name["de"], low(name["en"]), low(name["es"]), low(name["it"]), low(name["fr"])), EXTRA_KW.get(k), vis_kw,
                       GROUPS[g], TF, T("GD&T, ISO 1101", "GD&T, ISO 1101", "GD&T, ISO 1101", "GD&T, ISO 1101", "GD&T, ISO 1101"))
    shown = ("Ø" if dia else "") + tol.replace(".", ",") + (" " + " ".join(datums) if datums else "")
    comment = (f"{name['de']} (ISO 1101, {GROUPS[g]['de']}): Toleranzrahmen über frame() mit vorgewählter Art, "
               f"{'Bezug A' if datums else 'ohne Bezug'};\nvoreingestellt {shown}.  " + (note + "\n" if note else "")
               + f"Visio: {visio[0]}.")
    add(frame(nameu, file, T(name["de"], name["en"], name["es"], name["it"], name["fr"]), char_texts(k, g, datums), keywords, k, datums,
              comment, tol=tol, dia=dia))

# ---------------------------------------------------------------- frames with 0 to 3 datums
FRAMES = [
    ("Tolerance frame no datum", "frame_no_datum", 0, "0.1", False, [],
     T("Toleranzrahmen ohne Bezug", "Tolerance frame, no datum", "Marco de tolerancia sin referencia", "Riquadro di tolleranza senza riferimento",
       "Cadre de tolérance sans référence"),
     T("Basisrahmen", "basic frame", "marco básico", "riquadro base", "cadre de base"), "Basisrahmen"),
    ("Tolerance frame 1 datum", "frame_1_datum", 9, "0.1", True, ["A"],
     T("Toleranzrahmen mit 1 Bezug", "Tolerance frame, 1 datum", "Marco de tolerancia con 1 referencia", "Riquadro di tolleranza con 1 riferimento",
       "Cadre de tolérance à 1 référence"),
     T("1 Bezugsrahmen", "datum frame", "marco de referencia", "riquadro di riferimento", "cadre de référence"), "1 Bezugsrah…"),
    ("Tolerance frame 2 datums", "frame_2_datums", 9, "0.1", True, ["A", "B"],
     T("Toleranzrahmen mit 2 Bezügen", "Tolerance frame, 2 datums", "Marco de tolerancia con 2 referencias", "Riquadro di tolleranza con 2 riferimenti",
       "Cadre de tolérance à 2 références"),
     T("2 Bezugsrahmen, Bezugssystem", "datum system", "sistema de referencia", "sistema di riferimento", "système de références"), "2 Bezugsrah…"),
    ("Tolerance frame 3 datums", "frame_3_datums", 9, "0.1", True, ["A", "B", "C"],
     T("Toleranzrahmen mit 3 Bezügen", "Tolerance frame, 3 datums", "Marco de tolerancia con 3 referencias", "Riquadro di tolleranza con 3 riferimenti",
       "Cadre de tolérance à 3 références"),
     T("3 Bezugsrahmen, Bezugssystem", "datum system, three datums", "sistema de referencia", "sistema di riferimento", "système de références"), "3 Bezugsrah…"),
]
for nameu, file, k, tol, dia, datums, names, extra, visio in FRAMES:
    n = len(datums)
    desc = T(
        f"Toleranzrahmen nach ISO 1101 mit {'keiner' if n == 0 else n} Bezugszelle{'' if n == 1 else 'n'}: Toleranzart, Wert, Zusatzzeichen und Bezüge aus den Shape-Daten.",
        f"Tolerance frame to ISO 1101 with {'no' if n == 0 else n} datum cell{'' if n == 1 else 's'}: characteristic, value, modifier and datums from the shape data.",
        f"Marco de tolerancia según ISO 1101 con {'ninguna' if n == 0 else n} casilla{'' if n == 1 else 's'} de referencia: característica, valor, modificador y referencias de los datos de forma.",
        f"Riquadro di tolleranza secondo ISO 1101 con {'nessuna' if n == 0 else n} casell{'a' if n <= 1 else 'e'} di riferimento: caratteristica, valore, modificatore e riferimenti dai dati forma.",
        f"Cadre de tolérance selon l'ISO 1101 avec {'aucune' if n == 0 else n} case{'' if n <= 1 else 's'} de référence : caractéristique, valeur, modificateur et références tirés des données.",
    )
    keywords = kw_join(T(names["de"], low(names["en"]), low(names["es"]), low(names["it"]), low(names["fr"])), extra, TF,
                       T("Form- und Lagetoleranz, ISO 1101", "geometrical tolerance, GD&T, ISO 1101", "tolerancia geométrica, ISO 1101",
                         "tolleranza geometrica, ISO 1101", "tolérance géométrique, ISO 1101"))
    shown = CHARACTERISTICS[k][0]["de"] + " " + ("Ø" if dia else "") + tol.replace(".", ",") + (" " + " ".join(datums) if datums else "")
    comment = (f"{names['de']} (ISO 1101): frame() mit {n} vorbelegten Bezugszelle{'' if n == 1 else 'n'}, voreingestellt {shown}; ein leerer\n"
               f"Bezug blendet seine Zelle aus, ein eingetragener fügt sie an.  Visio: {visio}.")
    add(frame(nameu, file, names, desc, keywords, k, datums, comment, tol=tol, dia=dia))

# ---------------------------------------------------------------- single-cell frame (theoretically exact dimension)
sf = Annot(
    "Single-cell frame", "frame_single",
    T("Einfacher Rahmen", "Single-cell frame", "Marco simple", "Riquadro semplice", "Cadre simple"),
    T("Rahmen mit einem Feld, etwa für ein theoretisch genaues Maß nach ISO 1101 (ISO 129-1); der Wert aus den Shape-Daten.",
      "Frame with one cell, e.g. for a theoretically exact dimension to ISO 1101 (ISO 129-1); the value from the shape data.",
      "Marco de una casilla, p. ej. para una cota teóricamente exacta según ISO 1101 (ISO 129-1); el valor de los datos de forma.",
      "Riquadro a una casella, ad es. per una quota teoricamente esatta secondo ISO 1101 (ISO 129-1); il valore dai dati forma.",
      "Cadre à une case, par ex. pour une cote théoriquement exacte selon l'ISO 1101 (ISO 129-1) ; la valeur tirée des données."),
    T("Einfacher Rahmen, theoretisch genaues Maß, TED, Rahmenmaß, ISO 1101, ISO 129-1",
      "single-cell frame, theoretically exact dimension, TED, basic dimension, ISO 1101, ISO 129-1",
      "marco simple, cota teóricamente exacta, cota básica, ISO 1101, ISO 129-1",
      "riquadro semplice, quota teoricamente esatta, quota di base, ISO 1101, ISO 129-1",
      "cadre simple, cote théoriquement exacte, cote encadrée, ISO 1101, ISO 129-1"),
    "User.W", 7,
    "Einfacher Rahmen: eine Zelle 7 mm hoch, so breit wie ihr Text (2,1 mm je Zeichen, mindestens 10 mm), der Wert als Feld\n"
    "aus Prop.Value.  Deutung: das theoretisch genaue Maß (TED) nach ISO 1101 / ISO 129-1, das im Rahmen in der Maßlinie\n"
    "steht; darum ohne Hinweislinie voreingestellt (einschaltbar wie beim Toleranzrahmen).  Visio: Einfacher Rahmen.",
)
sf.user = [
    ("W", "MAX(10*User.U,LEN(Prop.Value)*2.1*User.U+3*User.U)", None, "Breite aus dem Text"),
    ("Ax", "Controls.Leader", None, "Spitze der Hinweislinie"),
    ("Ay", "Controls.Leader.Y"),
    ("Sx", "IF(User.Ax<Width*0.5,0,Width)", None, "die Seite, an der die Hinweislinie beginnt"),
    ("Vert", "ABS(User.Ay-Height*0.5)>0.5*User.U", None, "der letzte Teil der Hinweislinie senkrecht"),
    ("Dx", "IF(User.Vert,0,IF(User.Ax<User.Sx,-1,1))"),
    ("Dy", "IF(User.Vert,IF(User.Ay<Height*0.5,-1,1),0)"),
]
sf.props = [text_prop("Value", T("Wert", "Value", "Valor", "Valore", "Valeur"),
                      T("Der Text im Rahmen, etwa das theoretisch genaue Maß", "The text in the frame, e.g. the theoretically exact dimension",
                        "El texto del marco, p. ej. la cota teóricamente exacta", "Il testo nel riquadro, ad es. la quota teoricamente esatta",
                        "Le texte du cadre, par ex. la cote théoriquement exacte"), "25"),
            bool_prop("Leader", L_LEAD, P_LEAD, False)]
sf.actions = [toggle_action("Leader", L_LEAD)]
sf.controls = [{"name": "Leader", "x": "-12*User.U", "y": "-10*User.U", "xcon": 0, "ycon": 0, "tip": TIP_LEAD}]
sf.lines([(0, 0), ("Width", 0), ("Width", "Height"), (0, "Height"), (0, 0)])
sf.lines([("User.Sx", "Height*0.5"), ("User.Ax", "Height*0.5"), ("User.Ax", "User.Ay")], show="Prop.Leader")
sf.arrowhead("User.Ax", "User.Ay", "User.Dx", "User.Dy", show="Prop.Leader")
sf.parts.append(("Value", text_part("Value", "Sheet.1!Width*0.5", "Sheet.1!Height*0.5", "Sheet.1!Width", "Sheet.1!Height",
                                    [{"value": "Sheet.1!Prop.Value"}], comment="der Wert im Rahmen")))
add(sf)

# ---------------------------------------------------------------- datum target (ISO 5459)
TARGETS = [T("Zielpunkt", "Target point", "Punto objetivo", "Punto di riferimento", "Point cible"),
           T("Ziellinie", "Target line", "Línea objetivo", "Linea di riferimento", "Ligne cible"),
           T("Zielfläche", "Target area", "Área objetivo", "Area di riferimento", "Surface cible")]
L_TGT = T("Art der Bezugsstelle", "Target type", "Tipo de objetivo", "Tipo di riferimento parziale", "Type de cible")


def dashed_circle(r):
    """a circle of radius r around (0, 0) as a double-dashed line (ISO 128-2 line 05.1, thin
    double-dashed): per 45 degrees a long dash of 25, two short ones of 4 degrees"""
    out = []
    pieces = [(0, 25), (29, 33), (37, 41)]
    for k in range(8):
        for a0, a1 in pieces:
            b0, b1 = math.radians(45 * k + a0), math.radians(45 * k + a1)
            bm = (b0 + b1) / 2
            p = lambda b: (round(r * math.cos(b), 4), round(r * math.sin(b), 4))  # noqa: E731
            x0, y0 = p(b0)
            x1, y1 = p(b1)
            xm, ym = p(bm)
            out.append(arc(x0, y0, x1, y1, xm, ym))
    return out


def hatch_circle(r, step):
    """hatching of a circle of radius r around (0, 0): lines at 45 degrees, `step` apart"""
    out = []
    s2 = math.sqrt(0.5)
    k = int(r / step)
    for i in range(-k, k + 1):
        t = i * step
        if abs(t) >= r - 0.2:
            continue
        hl = math.sqrt(r * r - t * t)
        cx, cy = t * s2, -t * s2
        out.append(line((round(cx - hl * s2, 4), round(cy - hl * s2, 4)), (round(cx + hl * s2, 4), round(cy + hl * s2, 4))))
    return out


dt = Annot(
    "Datum target", "datum_target",
    T("Bezugsstelle", "Datum target", "Referencia parcial", "Riferimento parziale", "Référence partielle"),
    T("Bezugsstelle nach ISO 5459: geteilter Kreis mit Größe und Bezeichnung, Hinweislinie zum Zielpunkt, zur Ziellinie oder zur Zielfläche.",
      "Datum target to ISO 5459: a divided circle with size and designation, a leader to the target point, line or area.",
      "Referencia parcial según ISO 5459: círculo dividido con tamaño y designación, línea de referencia al punto, la línea o el área objetivo.",
      "Riferimento parziale secondo ISO 5459: cerchio diviso con dimensione e designazione, linea di richiamo al punto, alla linea o all'area.",
      "Référence partielle selon l'ISO 5459 : cercle divisé avec dimension et désignation, ligne de repère vers le point, la ligne ou la surface cible."),
    T("Bezugsstelle, Bezugsziel, Bezugsstellenrahmen, Zielpunkt, Zielfläche, ISO 5459",
      "datum target, datum target frame, target point, target line, target area, ISO 5459",
      "referencia parcial, objetivo de referencia, punto objetivo, área objetivo, ISO 5459",
      "riferimento parziale, punto di riferimento, area di riferimento, ISO 5459, GD&T",
      "référence partielle, cible de référence, point cible, surface cible, ISO 5459"),
    12, 12,
    "Bezugsstelle (ISO 5459): Kreis Ø12 mm, waagrecht geteilt; oben die Größe der Zielfläche (Feld, 8 pt, beim Zielpunkt\n"
    "ausgeblendet), unten Buchstabe und Nummer (Feld, 10 pt).  Hinweislinie vom Kreisrand zum gelben Punkt; dort der Zielpunkt\n"
    "(Kreuz), die Ziellinie (Kreuz an beiden Enden, das zweite am Punkt „Ende der Ziellinie“, dazwischen eine Volllinie)\n"
    "oder die Zielfläche (Ø8 schraffiert, Rand Strich-Zweipunktlinie).  Die Hinweislinie endet nach ISO 5459 am\n"
    "Zielzeichen ohne Pfeil (Deutung); eine Pfeilspitze ist einschaltbar.  Visio: Bezugsziele.",
)
dt.user = [
    ("Tx", "Controls.Target"), ("Ty", "Controls.Target.Y"),
    ("Ex", "Controls.LineEnd"), ("Ey", "Controls.LineEnd.Y"),
    ("V", "MAX(0,LOOKUP(Prop.TargetType,Prop.TargetType.Format))", None, "0 Zielpunkt, 1 Ziellinie, 2 Zielfläche"),
    ("Dx", "User.Tx-6*User.U"), ("Dy", "User.Ty-6*User.U"),
    ("D", "MAX(SQRT(User.Dx^2+User.Dy^2),0.001*User.U)", None, "Abstand des gelben Punkts von der Kreismitte"),
    ("Sx", "6*User.U+6*User.U*User.Dx/User.D", None, "Anfang der Hinweislinie am Kreisrand"),
    ("Sy", "6*User.U+6*User.U*User.Dy/User.D"),
    ("Cut", "IF(User.V=2,4*User.U,0)", None, "an der Zielfläche endet die Hinweislinie an ihrem Rand"),
    ("Lx", "User.Tx-User.Cut*User.Dx/User.D"), ("Ly", "User.Ty-User.Cut*User.Dy/User.D"),
]
dt.props = [
    text_prop("Label", T("Bezeichnung", "Designation", "Designación", "Designazione", "Désignation"),
              T("Bezugsbuchstabe und Nummer der Bezugsstelle, etwa A1", "Datum letter and number of the target, e.g. A1",
                "Letra de referencia y número, p. ej. A1", "Lettera di riferimento e numero, ad es. A1", "Lettre de référence et numéro, par ex. A1"), "A1"),
    text_prop("Size", T("Größe", "Size", "Tamaño", "Dimensione", "Dimension"),
              T("Größe der Zielfläche, etwa Ø8 (beim Zielpunkt ausgeblendet)", "Size of the target area, e.g. Ø8 (hidden for a target point)",
                "Tamaño del área objetivo, p. ej. Ø8 (oculto para un punto)", "Dimensione dell'area, ad es. Ø8 (nascosta per un punto)",
                "Dimension de la surface cible, par ex. Ø8 (masquée pour un point)"), "Ø8"),
    list_prop("TargetType", L_TGT, T("Was an der Spitze der Hinweislinie liegt", "What the leader points to", "A qué apunta la línea",
                                     "Che cosa indica la linea di richiamo", "Ce que désigne la ligne de repère"), TARGETS, 2),
    bool_prop("Arrow", T("Pfeilspitze", "Arrowhead", "Punta de flecha", "Punta di freccia", "Pointe de flèche"),
              T("Ja: die Hinweislinie endet mit einer Pfeilspitze", "Yes: the leader ends with an arrowhead", "Sí: la línea termina en flecha",
                "Sì: la linea termina con una freccia", "Oui : la ligne se termine par une flèche")),
]
dt.actions = list_actions("TargetType", L_TGT, TARGETS, "V") + [
    toggle_action("Arrow", T("Pfeilspitze", "Arrowhead", "Punta de flecha", "Punta di freccia", "Pointe de flèche"))]
dt.controls = [
    {"name": "Target", "x": "22*User.U", "y": "-8*User.U", "xcon": 0, "ycon": 0,
     "tip": T("Bezugsstelle auf das Werkstück ziehen", "Drag the target onto the part", "Arrastre el objetivo a la pieza",
              "Trascina il riferimento sul pezzo", "Faites glisser la cible sur la pièce")},
    {"name": "LineEnd", "x": "40*User.U", "y": "-8*User.U", "xcon": 0, "ycon": 0,
     "tip": T("Ende der Ziellinie (nur bei Ziellinie)", "End of the target line (target line only)", "Fin de la línea objetivo (solo línea)",
              "Fine della linea di riferimento (solo linea)", "Fin de la ligne cible (ligne seulement)")},
]
dt.circle(6, 6, 6)
dt.lines([(0, 6), (12, 6)])
dt.lines([("User.Sx", "User.Sy"), ("User.Lx", "User.Ly")])
dt.arrowhead("User.Lx", "User.Ly", "User.Dx/User.D", "User.Dy/User.D", show="Prop.Arrow")
CROSS = [line((-1.2, -1.2), (1.2, 1.2)), line((-1.2, 1.2), (1.2, -1.2))]
dt.items(CROSS, ox="User.Tx", oy="User.Ty", show="User.V<2")
dt.items(CROSS, ox="User.Ex", oy="User.Ey", show="User.V=1")
dt.lines([("User.Tx", "User.Ty"), ("User.Ex", "User.Ey")], show="User.V=1")
dt.items(hatch_circle(4, 1.2) + dashed_circle(4), ox="User.Tx", oy="User.Ty", show="User.V=2")
dt.parts.append(("Size", text_part("Size", "Sheet.1!Width*0.5", "Sheet.1!User.U*8.7", "Sheet.1!User.U*9", "Sheet.1!User.U*4",
                                   [{"value": "Sheet.1!Prop.Size"}], size="8 pt", hide="Sheet.1!User.V=0",
                                   comment="die Größe der Zielfläche (obere Hälfte), nicht beim Zielpunkt")))
dt.parts.append(("Label", text_part("Label", "Sheet.1!Width*0.5", "Sheet.1!User.U*3.3", "Sheet.1!User.U*9", "Sheet.1!User.U*4.5",
                                    [{"value": "Sheet.1!Prop.Label"}], comment="Buchstabe und Nummer (untere Hälfte)")))
add(dt)

# ---------------------------------------------------------------- older datum forms
add(datum_feature(
    "Datum letter in circle", "datum_circle",
    T("Bezugssymbol (Kreis)", "Datum symbol (circle)", "Símbolo de referencia (círculo)", "Simbolo di riferimento (cerchio)", "Symbole de référence (cercle)"),
    T("Ältere Form des Bezugskennzeichens: Buchstabe im Kreis statt im Quadrat, Linie zum Bezugsdreieck; der Buchstabe aus den Shape-Daten.",
      "Older form of the datum feature indicator: the letter in a circle instead of a square, a line to the datum triangle; the letter from the shape data.",
      "Forma antigua del indicador de referencia: letra en un círculo en lugar de un cuadrado, línea al triángulo; la letra de los datos de forma.",
      "Forma precedente dell'indicatore di riferimento: lettera in un cerchio invece che in un quadrato, linea al triangolo; la lettera dai dati forma.",
      "Forme ancienne de l'indicateur de référence : lettre dans un cercle au lieu d'un carré, ligne vers le triangle ; la lettre tirée des données."),
    T("Bezugssymbol, Bezug, Bezugsbuchstabe, Kreis, alte Zeichnung, ISO 5459",
      "datum symbol, datum, datum letter, circle, legacy drawing, ISO 5459",
      "símbolo de referencia, referencia, letra, círculo, ISO 5459",
      "simbolo di riferimento, riferimento, lettera, cerchio, ISO 5459",
      "symbole de référence, référence, lettre, cercle, ISO 5459"),
    "Bezugssymbol (Visio: Bezugssymbol, „Bezugsbuchstabe im Kreis“): datum_feature() mit Kreis Ø8 statt Quadrat.  Deutung als\n"
    "ältere Form des Bezugskennzeichens (Buchstabe im Kreis, mit Dreieck am Element), nicht als Bezugsstelle: der\n"
    "Bezugsstellenrahmen nach ISO 5459 ist immer waagrecht geteilt (Größe oben, Buchstabe und Nummer unten) und ist der\n"
    "eigene Master Bezugsstelle; ISO 5459:2011 verlangt für Bezüge das Quadrat, der Kreis dient alten Zeichnungen.",
    circle_frame=True,
))
add(datum_feature(
    "Datum feature open triangle", "datum_feature_open",
    T("Bezug (offenes Dreieck)", "Datum feature (open triangle)", "Referencia (triángulo abierto)", "Riferimento (triangolo aperto)",
      "Référence (triangle ouvert)"),
    T("Bezugskennzeichen nach ISO 5459 mit offenem Bezugsdreieck, wie in älteren Zeichnungen; der Buchstabe aus den Shape-Daten.",
      "Datum feature indicator to ISO 5459 with an open datum triangle, as in older drawings; the letter from the shape data.",
      "Indicador de referencia según ISO 5459 con triángulo abierto, como en planos antiguos; la letra de los datos de forma.",
      "Indicatore di riferimento secondo ISO 5459 con triangolo aperto, come nei disegni precedenti; la lettera dai dati forma.",
      "Indicateur de référence selon l'ISO 5459 avec triangle ouvert, comme dans les dessins anciens ; la lettre tirée des données."),
    T("Bezug (alt), Bezug, offenes Dreieck, Bezugsbuchstabe, ISO 5459",
      "datum (old), datum feature, open triangle, datum letter, ISO 5459",
      "referencia antigua, triángulo abierto, letra de referencia, referencia, ISO 5459",
      "riferimento precedente, triangolo aperto, lettera di riferimento, riferimento, ISO 5459",
      "référence ancienne, triangle ouvert, lettre de référence, référence, ISO 5459"),
    "Bezug, offenes Dreieck (ISO 5459): datum_feature() mit voreingestelltem offenem Dreieck (Prop.Triangle = Offen);\n"
    "ISO 5459 lässt gefüllt und offen zu, offen ist die ältere Gewohnheit.  Visio: Bezug (alt).",
    triangle=1,
))

# ---------------------------------------------------------------- notes with leaders (ISO 128-22)
ENDS = [T("Pfeil", "Arrowhead", "Flecha", "Freccia", "Flèche"), T("Punkt", "Dot", "Punto", "Punto", "Point"),
        T("Ohne", "None", "Ninguno", "Nessuno", "Aucun")]
L_END = T("Ende der Hinweislinie", "Leader end", "Final de la línea", "Fine della linea", "Extrémité de la ligne")
P_END = T("ISO 128-22: Pfeil auf einer Kante, Punkt innerhalb einer Fläche, ohne an einer Maßlinie",
          "ISO 128-22: arrowhead on an edge, dot inside a surface, none on a dimension line",
          "ISO 128-22: flecha sobre una arista, punto dentro de una superficie, nada sobre una línea de cota",
          "ISO 128-22: freccia su uno spigolo, punto dentro una superficie, niente su una linea di quota",
          "ISO 128-22 : flèche sur une arête, point à l'intérieur d'une surface, rien sur une ligne de cote")
NOTE_TEXT = T("Hinweis", "Note", "Nota", "Nota", "Note")


def note(nameu, file, names, desc, keywords, comment, boxed):
    """a note: the shape's own text (10 pt) in a frame (`boxed`) or on a shoulder line, both as wide as
    the text; a straight leader from the nearer side to the yellow handle with arrowhead, dot or none"""
    w = "MAX(14*User.U,TEXTWIDTH(TheText)*1.1+4*User.U)" if boxed else "MAX(12*User.U,TEXTWIDTH(TheText)*1.1+2*User.U)"
    h = "MAX(7*User.U,TEXTHEIGHT(TheText,Width)+2*User.U)" if boxed else "MAX(5*User.U,TEXTHEIGHT(TheText,Width)+1*User.U)"
    a = Annot(nameu, file, names, desc, keywords, w, h, comment, text=NOTE_TEXT)
    a.extra = [("VerticalAlign", "1" if boxed else "2"), ("LeftMargin", "0 pt"), ("RightMargin", "0 pt"), ("TopMargin", "0 pt"),
               ("BottomMargin", "0 pt" if boxed else "3 pt")]
    a.chars = [{"Size": "10 pt"}]
    a.paras = [{"HorzAlign": "1"}]
    a.user = [
        ("Ax", "Controls.Leader", None, "Spitze der Hinweislinie"), ("Ay", "Controls.Leader.Y"),
        ("Sx", "IF(User.Ax<Width*0.5,0,Width)", None, "die Seite, an der die Hinweislinie beginnt"),
        ("Sy", "Height*0.5" if boxed else "0"),
        ("L", "MAX(SQRT((User.Ax-User.Sx)^2+(User.Ay-User.Sy)^2),0.001*User.U)"),
        ("E", "MAX(0,LOOKUP(Prop.LeaderEnd,Prop.LeaderEnd.Format))", None, "0 Pfeil, 1 Punkt, 2 ohne"),
    ]
    a.props = [list_prop("LeaderEnd", L_END, P_END, ENDS, 0)]
    a.actions = list_actions("LeaderEnd", L_END, ENDS, "E")
    a.controls = [{"name": "Leader", "x": "-10*User.U", "y": "-8*User.U", "xcon": 0, "ycon": 0,
                   "tip": T("Hinweislinie an das Element ziehen", "Drag the leader to the feature", "Arrastre la línea al elemento",
                            "Trascina la linea sull'elemento", "Faites glisser la ligne sur l'élément")}]
    if boxed:
        a.lines([(0, 0), ("Width", 0), ("Width", "Height"), (0, "Height"), (0, 0)])
    else:
        a.lines([(0, 0), ("Width", 0)])
    a.lines([("User.Sx", "User.Sy"), ("User.Ax", "User.Ay")])
    a.arrowhead("User.Ax", "User.Ay", "(User.Ax-User.Sx)/User.L", "(User.Ay-User.Sy)/User.L", show="User.E=0")
    a.circle("User.Ax", "User.Ay", 0.7, solid=True, show="User.E=1")
    return a


add(note(
    "Boxed note with leader", "note_boxed",
    T("Hinweis im Kasten", "Boxed note", "Nota en recuadro", "Nota in riquadro", "Note encadrée"),
    T("Hinweis im Rahmen mit Hinweislinie nach ISO 128-22; den Text tippen, der Rahmen wächst mit.",
      "Note in a frame with a leader to ISO 128-22; type the text, the frame grows with it.",
      "Nota en un marco con línea de referencia según ISO 128-22; escriba el texto, el marco crece con él.",
      "Nota in un riquadro con linea di richiamo secondo ISO 128-22; digita il testo, il riquadro si allarga.",
      "Note dans un cadre avec ligne de repère selon l'ISO 128-22 ; tapez le texte, le cadre s'agrandit."),
    T("Hinweis, Kasten, Hinweislinie, Rechteckige Beschriftung, Anmerkung, ISO 128-22",
      "note, boxed note, leader, rectangular callout, annotation, ISO 128-22",
      "nota, recuadro, línea de referencia, anotación, ISO 128-22",
      "nota, riquadro, linea di richiamo, annotazione, ISO 128-22",
      "note, cadre, ligne de repère, annotation, ISO 128-22"),
    "Hinweis im Kasten (ISO 128-22): der eigene Text des Shapes (10 pt, getippt) im Rahmen, Breite aus TEXTWIDTH (mindestens\n"
    "14 mm), Höhe aus TEXTHEIGHT (mindestens 7 mm); gerade Hinweislinie von der Seitenmitte, die dem gelben Punkt näher\n"
    "liegt, Ende Pfeil, Punkt oder ohne (Liste).  Visio: Rechteckige Beschriftung.",
    True,
))
add(note(
    "Note on leader", "note_leader",
    T("Hinweislinie mit Text", "Note on a leader", "Línea de referencia con texto", "Linea di richiamo con testo", "Ligne de repère avec texte"),
    T("Text auf einer waagrechten Bezugslinie mit Hinweislinie nach ISO 128-22; den Text tippen, die Linie wächst mit.",
      "Text on a horizontal reference line with a leader to ISO 128-22; type the text, the line grows with it.",
      "Texto sobre una línea horizontal con línea de referencia según ISO 128-22; escriba el texto, la línea crece con él.",
      "Testo su una linea orizzontale con linea di richiamo secondo ISO 128-22; digita il testo, la linea si allunga.",
      "Texte sur une ligne horizontale avec ligne de repère selon l'ISO 128-22 ; tapez le texte, la ligne s'allonge."),
    T("Hinweislinie, Beschriftung, Bezugslinie, Text, Anmerkung, ISO 128-22",
      "leader, callout, note, reference line, annotation, ISO 128-22",
      "línea de referencia, nota, texto, anotación, ISO 128-22",
      "linea di richiamo, nota, testo, annotazione, ISO 128-22",
      "ligne de repère, note, texte, annotation, ISO 128-22"),
    "Hinweislinie mit Text (ISO 128-22): der eigene Text (10 pt, getippt) über einer waagrechten Bezugslinie am unteren Rand,\n"
    "so lang wie der Text; gerade Hinweislinie von ihrem näheren Ende zum gelben Punkt, Ende Pfeil, Punkt oder ohne.\n"
    "Visio: Beschriftung.",
    False,
))
add(text_block(
    "Tolerancing text block", "text_block",
    T("Textblock", "Text block", "Bloque de texto", "Blocco di testo", "Bloc de texte"),
    T("Freier Text in 10 pt ohne Rahmen für Angaben neben Toleranzrahmen und Maßen.",
      "Free text of 10 pt without a frame for notes next to tolerance frames and dimensions.",
      "Texto libre de 10 pt sin marco para indicaciones junto a marcos de tolerancia y cotas.",
      "Testo libero da 10 pt senza riquadro per indicazioni accanto a riquadri di tolleranza e quote.",
      "Texte libre de 10 pt sans cadre pour les indications près des cadres de tolérance et des cotes."),
    T("Textblock, Text, Textfeld, Angabe, Anmerkung", "text block, text, text field, note, annotation",
      "bloque de texto, texto, campo de texto, indicación, anotación", "blocco di testo, testo, campo di testo, indicazione, annotazione",
      "bloc de texte, texte, zone de texte, indication, annotation"),
    "Textblock: der eigene Text des Shapes in 10 pt (ISO 3098, etwa 3,5 mm), links, ohne Ränder, 40 x 8 mm zu Beginn und frei\n"
    "in der Größe.  Visio: Textblock.",
    T("Text", "Text", "Texto", "Testo", "Texte"),
))

# ---------------------------------------------------------------- signs in text height
SIGN_KW = T("Maßzeichen, Symbol", "dimensioning symbol, sign", "símbolo de cota, signo", "simbolo di quotatura, segno", "symbole de cotation, signe")


def sign(nameu, file, names, desc, keywords, w, h, comment):
    return Annot(nameu, file, names, desc, keywords, w, h, comment)


def sign_texts(de, en, es, it, fr, where_de="vor die Maßzahl", where_en="in front of the value", where_es="delante de la cifra",
               where_it="davanti alla quota", where_fr="devant la cote"):
    return T(f"{de}; in Texthöhe (10 pt), zum Setzen {where_de}.", f"{en}; in text height (10 pt), to put {where_en}.",
             f"{es}; a la altura del texto (10 pt), para poner {where_es}.", f"{it}; all'altezza del testo (10 pt), da mettere {where_it}.",
             f"{fr} ; à la hauteur du texte (10 pt), à placer {where_fr}.")


s = sign("Diameter symbol", "sign_diameter",
         T("Durchmesserzeichen", "Diameter symbol", "Símbolo de diámetro", "Simbolo di diametro", "Symbole de diamètre"),
         sign_texts("Durchmesserzeichen Ø nach ISO 129-1", "Diameter symbol Ø to ISO 129-1", "Símbolo de diámetro Ø según ISO 129-1",
                    "Simbolo di diametro Ø secondo ISO 129-1", "Symbole de diamètre Ø selon l'ISO 129-1"),
         kw_join(T("Durchmesser, Durchmesserzeichen, Ø", "diameter, diameter symbol, Ø", "diámetro, Ø", "diametro, Ø", "diamètre, Ø"), SIGN_KW,
                 T("ISO 129-1", "ISO 129-1", "ISO 129-1", "ISO 129-1", "ISO 129-1")),
         3, 3,
         "Durchmesserzeichen (ISO 129-1): Kreis Ø2,1 mm, Schrägstrich unter 62° durch die Mitte, 2,6 mm hoch.  Visio: Durchmesser.")
s.items([circle(1.5, 1.5, 1.05, kind="line"), line((0.82, 0.22), (2.18, 2.78))])
add(s)

s = sign("Arc length symbol", "sign_arc_length",
         T("Bogenzeichen", "Arc length symbol", "Símbolo de longitud de arco", "Simbolo di lunghezza d'arco", "Symbole de longueur d'arc"),
         sign_texts("Zeichen für die Bogenlänge nach ISO 129-1", "Arc length symbol to ISO 129-1", "Símbolo de longitud de arco según ISO 129-1",
                    "Simbolo di lunghezza d'arco secondo ISO 129-1", "Symbole de longueur d'arc selon l'ISO 129-1"),
         kw_join(T("Bogenlänge, Bogenmaß, Bogen", "arc length, arc, curved length", "longitud de arco, arco", "lunghezza d'arco, arco",
                   "longueur d'arc, arc"), SIGN_KW, T("ISO 129-1", "ISO 129-1", "ISO 129-1", "ISO 129-1", "ISO 129-1")),
         3.4, 3,
         "Bogenzeichen (ISO 129-1): Halbkreis 2,8 mm breit, nach ISO 129-1:2018 vor der Maßzahl (ältere Zeichnungen: über ihr).\n"
         "Visio: Bogenlänge.")
s.items([arc(0.3, 1.0, 3.1, 1.0, 1.7, 2.4)])
add(s)

s = sign("Counterbore symbol", "sign_counterbore",
         T("Flachsenkung", "Counterbore symbol", "Símbolo de avellanado plano", "Simbolo di lamatura", "Symbole de lamage"),
         sign_texts("Zeichen für eine Flachsenkung (Zylindersenkung) nach ISO 15786", "Counterbore symbol to ISO 15786",
                    "Símbolo de avellanado plano según ISO 15786", "Simbolo di lamatura secondo ISO 15786", "Symbole de lamage selon l'ISO 15786"),
         kw_join(T("Flachsenkung, Zylindersenkung, Plansenkung, Stirnsenkung, Bohrung", "counterbore, spotface, hole", "avellanado plano, agujero",
                   "lamatura, foro", "lamage, trou"), SIGN_KW, T("ISO 15786", "ISO 15786", "ISO 15786", "ISO 15786", "ISO 15786")),
         3.4, 3,
         "Flachsenkung (ISO 15786, gleich ASME Y14.5): offenes Rechteck 2,8 x 1,6 mm vor dem Durchmesser der Senkung.\n"
         "Visio: Plan-/Stirnsenk.")
s.items([line((0.3, 2.5), (0.3, 0.9), (3.1, 0.9), (3.1, 2.5))])
add(s)

s = sign("Countersink symbol", "sign_countersink",
         T("Kegelsenkung", "Countersink symbol", "Símbolo de avellanado cónico", "Simbolo di svasatura", "Symbole de fraisure"),
         sign_texts("Zeichen für eine Kegelsenkung nach ISO 15786", "Countersink symbol to ISO 15786",
                    "Símbolo de avellanado cónico según ISO 15786", "Simbolo di svasatura secondo ISO 15786", "Symbole de fraisure selon l'ISO 15786"),
         kw_join(T("Kegelsenkung, Senkung, Spitzsenke, Bohrung", "countersink, chamfered hole, hole", "avellanado cónico, agujero",
                   "svasatura, foro", "fraisure, trou"), SIGN_KW, T("ISO 15786", "ISO 15786", "ISO 15786", "ISO 15786", "ISO 15786")),
         3.4, 3,
         "Kegelsenkung (ISO 15786, gleich ASME Y14.5): V mit 90° Öffnung, 2,8 mm breit.  Visio: Spitzsenke.")
s.items([line((0.3, 2.5), (1.7, 1.1), (3.1, 2.5))])
add(s)

s = sign("Depth symbol", "sign_depth",
         T("Tiefenzeichen", "Depth symbol", "Símbolo de profundidad", "Simbolo di profondità", "Symbole de profondeur"),
         sign_texts("Zeichen für die Tiefe einer Bohrung oder Senkung nach ISO 15786", "Depth symbol of a hole or counterbore to ISO 15786",
                    "Símbolo de profundidad de un agujero según ISO 15786", "Simbolo di profondità di un foro secondo ISO 15786",
                    "Symbole de profondeur d'un trou selon l'ISO 15786"),
         kw_join(T("Tiefe, Tiefenzeichen, Bohrtiefe, Bohrung", "depth, deep, hole depth", "profundidad, agujero", "profondità, foro",
                   "profondeur, trou"), SIGN_KW, T("ISO 15786", "ISO 15786", "ISO 15786", "ISO 15786", "ISO 15786")),
         2, 3,
         "Tiefenzeichen (ISO 15786, gleich ASME Y14.5): senkrechter Pfeil nach unten auf einen Querstrich, 2,5 mm hoch, vor\n"
         "dem Tiefenmaß.  Visio: Tiefe.")
s.items([line((1.0, 2.75), (1.0, 0.3)), line((0.55, 1.1), (1.0, 0.3), (1.45, 1.1)), line((0.2, 0.3), (1.8, 0.3))])
add(s)

DIRS = [T("Steigend nach rechts", "Rising to the right", "Ascendente a la derecha", "Crescente verso destra", "Montant vers la droite"),
        T("Fallend nach rechts", "Falling to the right", "Descendente a la derecha", "Decrescente verso destra", "Descendant vers la droite")]
L_DIR = T("Richtung", "Direction", "Dirección", "Direzione", "Direction")
s = sign("Slope symbol", "sign_slope",
         T("Neigungszeichen", "Slope symbol", "Símbolo de pendiente", "Simbolo di pendenza", "Symbole de pente"),
         sign_texts("Zeichen für die Neigung einer Fläche nach ISO 129-1; die Richtung im Kontextmenü", "Slope symbol of a surface to ISO 129-1; the direction in the context menu",
                    "Símbolo de pendiente según ISO 129-1; la dirección en el menú contextual", "Simbolo di pendenza secondo ISO 129-1; la direzione nel menu contestuale",
                    "Symbole de pente selon l'ISO 129-1 ; la direction dans le menu contextuel"),
         kw_join(T("Neigung, Neigungszeichen, Gefälle, Steigung", "slope, inclination, gradient", "pendiente, inclinación", "pendenza, inclinazione",
                   "pente, inclinaison"), SIGN_KW, T("ISO 129-1", "ISO 129-1", "ISO 129-1", "ISO 129-1", "ISO 129-1")),
         3.6, 3,
         "Neigungszeichen (ISO 129-1, DIN 406-11): rechtwinkliges Dreieck 3 x 1,4 mm, die Schräge in Richtung der Neigung\n"
         "(Liste steigend/fallend), vor dem Neigungswert (etwa 1:20).  Visio: Neigung (das Maßzeichen; die Toleranzart\n"
         "Neigung ist der Master Neigung/Angularity tolerance).")
s.user = [("D", "MAX(0,LOOKUP(Prop.Direction,Prop.Direction.Format))")]
s.props = [list_prop("Direction", L_DIR, T("In welche Richtung die Fläche fällt", "Which way the surface falls", "Hacia dónde cae la superficie",
                                           "Verso dove scende la superficie", "Dans quel sens la surface descend"), DIRS, 0)]
s.actions = list_actions("Direction", L_DIR, DIRS, "D")
s.items([line((0.3, 0.8), (3.3, 0.8), (3.3, 2.2), (0.3, 0.8))], show="User.D=0")
s.items([line((0.3, 2.2), (0.3, 0.8), (3.3, 0.8), (0.3, 2.2))], show="User.D=1")
add(s)

TIPS = [T("Spitze rechts", "Apex to the right", "Vértice a la derecha", "Vertice a destra", "Sommet à droite"),
        T("Spitze links", "Apex to the left", "Vértice a la izquierda", "Vertice a sinistra", "Sommet à gauche")]
L_TIP = T("Spitze", "Apex", "Vértice", "Vertice", "Sommet")
s = sign("Taper symbol", "sign_taper",
         T("Kegelverjüngung", "Taper symbol", "Símbolo de conicidad", "Simbolo di conicità", "Symbole de conicité"),
         sign_texts("Zeichen für die Kegelverjüngung nach ISO 3040; die Spitze zeigt zum kleinen Durchmesser", "Taper symbol to ISO 3040; the apex points to the small diameter",
                    "Símbolo de conicidad según ISO 3040; el vértice señala el diámetro menor", "Simbolo di conicità secondo ISO 3040; il vertice indica il diametro minore",
                    "Symbole de conicité selon l'ISO 3040 ; le sommet indique le petit diamètre"),
         kw_join(T("Kegel, Kegelverjüngung, Verjüngung, Konizität, Konischer Kegel", "taper, conical taper, cone, conicity", "cono, conicidad",
                   "cono, conicità", "cône, conicité"), SIGN_KW, T("ISO 3040", "ISO 3040", "ISO 3040", "ISO 3040", "ISO 3040")),
         3.8, 3,
         "Kegelverjüngung (ISO 3040): gleichschenkliges Dreieck 3,2 x 1,8 mm, die Spitze zum kleinen Durchmesser (Liste rechts/\n"
         "links), vor dem Verjüngungsverhältnis (etwa 1:5).  Visio: Konischer Kegel.")
s.user = [("D", "MAX(0,LOOKUP(Prop.Apex,Prop.Apex.Format))")]
s.props = [list_prop("Apex", L_TIP, T("Wohin die Spitze zeigt (zum kleinen Durchmesser)", "Where the apex points (to the small diameter)",
                                      "Hacia dónde apunta el vértice", "Dove punta il vertice", "Où pointe le sommet"), TIPS, 0)]
s.actions = list_actions("Apex", L_TIP, TIPS, "D")
s.items([line((0.3, 0.6), (0.3, 2.4), (3.5, 1.5), (0.3, 0.6))], show="User.D=0")
s.items([line((3.5, 0.6), (3.5, 2.4), (0.3, 1.5), (3.5, 0.6))], show="User.D=1")
add(s)

s = sign("Statistical tolerance symbol", "sign_statistical",
         T("Statistische Toleranz", "Statistical tolerance symbol", "Tolerancia estadística", "Tolleranza statistica", "Tolérance statistique"),
         sign_texts("Zeichen für ein statistisch toleriertes Maß (ST im Sechseck, ASME Y14.5)", "Symbol of a statistically toleranced dimension (ST in a hexagon, ASME Y14.5)",
                    "Símbolo de cota con tolerancia estadística (ST en un hexágono, ASME Y14.5)", "Simbolo di quota con tolleranza statistica (ST in un esagono, ASME Y14.5)",
                    "Symbole de cote à tolérance statistique (ST dans un hexagone, ASME Y14.5)", "hinter die Toleranz", "after the tolerance",
                    "detrás de la tolerancia", "dopo la tolleranza", "après la tolérance"),
         kw_join(T("statistische Toleranz, Statist. Toleranz, ST, Tolerierung", "statistical tolerance, ST, statistical tolerancing",
                   "tolerancia estadística, ST", "tolleranza statistica, ST", "tolérance statistique, ST"), SIGN_KW,
                 T("ASME Y14.5", "ASME Y14.5", "ASME Y14.5", "ASME Y14.5", "ASME Y14.5")),
         6, 3,
         "Statistische Toleranz: ST in einem gestreckten Sechseck 5,4 x 2,6 mm hinter der Toleranz.  Form nach ASME Y14.5 (Deutung:\n"
         "ISO 1101 und ISO 129-1 haben kein eigenes Zeichen dafür).  Visio: Statist. Toleranz.")
s.items([line((0.3, 1.5), (1.1, 0.2), (4.9, 0.2), (5.7, 1.5), (4.9, 2.8), (1.1, 2.8), (0.3, 1.5))] + strokes("ST", 3.0, 1.5, 1.7, "c"))
add(s)

MODS = [("M", T("Maximum-Material (M)", "Maximum material (M)", "Máximo material (M)", "Massimo materiale (M)", "Maximum de matière (M)")),
        ("L", T("Minimum-Material (L)", "Least material (L)", "Mínimo material (L)", "Minimo materiale (L)", "Minimum de matière (L)")),
        ("R", T("Reziprozität (R)", "Reciprocity (R)", "Reciprocidad (R)", "Reciprocità (R)", "Réciprocité (R)")),
        ("E", T("Hüllbedingung (E)", "Envelope (E)", "Envolvente (E)", "Inviluppo (E)", "Enveloppe (E)")),
        ("P", T("Projizierte Toleranzzone (P)", "Projected tolerance zone (P)", "Zona proyectada (P)", "Zona proiettata (P)", "Zone projetée (P)")),
        ("F", T("Freier Zustand (F)", "Free state (F)", "Estado libre (F)", "Stato libero (F)", "État libre (F)"))]
L_MODS = T("Zeichen", "Symbol", "Símbolo", "Simbolo", "Symbole")
s = sign("Material condition symbol", "sign_material_condition",
         T("Maximum-Material-Zeichen", "Material condition symbol", "Símbolo de condición de material", "Simbolo di condizione di materiale",
           "Symbole de condition de matière"),
         sign_texts("Eingekreistes Zusatzzeichen nach ISO 2692 und ISO 1101, voreingestellt M; L, R, E, P, F im Kontextmenü",
                    "Circled modifier to ISO 2692 and ISO 1101, preset M; L, R, E, P, F in the context menu",
                    "Modificador en un círculo según ISO 2692 e ISO 1101, M por defecto; L, R, E, P, F en el menú contextual",
                    "Modificatore cerchiato secondo ISO 2692 e ISO 1101, M predefinito; L, R, E, P, F nel menu contestuale",
                    "Modificateur cerclé selon l'ISO 2692 et l'ISO 1101, M par défaut ; L, R, E, P, F dans le menu contextuel",
                    "hinter den Toleranzwert oder Bezug", "after the tolerance value or datum", "detrás del valor o la referencia",
                    "dopo il valore o il riferimento", "après la valeur ou la référence"),
         kw_join(T("Maximum-Material-Bedingung, Materialzustand, MMR, Zusatzzeichen, ISO 2692", "maximum material condition, MMC, modifier, material condition, ISO 2692",
                   "máximo material, MMC, modificador, ISO 2692", "massimo materiale, MMC, modificatore, ISO 2692",
                   "maximum de matière, MMC, modificateur, ISO 2692"), T("", "", "símbolo", "simbolo", "symbole")),
         4.2, 4.2,
         "Maximum-Material-Zeichen (ISO 2692, ISO 1101): Kreis Ø3,8 mm wie im Toleranzrahmen, Buchstabe 2 mm (Strichschrift),\n"
         "Liste M, L, R (ISO 2692), E (ISO 14405-1), P, F (ISO 1101).  Visio: Materialzus….")
s.user = [("M", "MAX(0,LOOKUP(Prop.Modifier,Prop.Modifier.Format))")]
s.props = [list_prop("Modifier", L_MODS, T("Welches Zusatzzeichen im Kreis steht", "Which modifier stands in the circle", "Qué modificador hay en el círculo",
                                           "Quale modificatore sta nel cerchio", "Quel modificateur figure dans le cercle"), [m[1] for m in MODS], 0)]
s.actions = list_actions("Modifier", L_MODS, [m[1] for m in MODS], "M")
s.items([circle(2.1, 2.1, 1.9, kind="line")])
for k, (letter, _) in enumerate(MODS):
    s.items(strokes(letter, 2.1, 2.1, 2.0, "c"), show=f"User.M={k}")
add(s)

AROUND = [T("Rundum", "All around", "Todo alrededor", "Tutto attorno", "Tout autour"),
          T("Allseitig", "All over", "Toda la superficie", "Su tutte le superfici", "Partout")]
L_AROUND = T("Geltungsbereich", "Extent", "Alcance", "Estensione", "Étendue")
s = sign("All around symbol", "sign_all_around",
         T("Rundum-Kennzeichen", "All around symbol", "Símbolo todo alrededor", "Simbolo tutto attorno", "Symbole tout autour"),
         sign_texts("Kreis „rundum“ nach ISO 1101 (zwei Kreise: allseitig)", "Circle \"all around\" to ISO 1101 (two circles: all over)",
                    "Círculo \"todo alrededor\" según ISO 1101 (dos círculos: toda la superficie)", "Cerchio \"tutto attorno\" secondo ISO 1101 (due cerchi: su tutte le superfici)",
                    "Cercle « tout autour » selon l'ISO 1101 (deux cercles : partout)",
                    "an den Knick der Hinweislinie", "at the bend of the leader", "en el codo de la línea", "nella piega della linea",
                    "au coude de la ligne de repère"),
         kw_join(T("Rundum, Rundumbezeichnung, ringsum, allseitig, Kreis, ISO 1101", "all around, all-around symbol, all over, circle, ISO 1101",
                   "todo alrededor, círculo, ISO 1101", "tutto attorno, cerchio, ISO 1101", "tout autour, partout, cercle, ISO 1101"),
                 T("", "", "símbolo, contorno", "simbolo, contorno", "symbole, contour")),
         4, 4,
         "Rundum-Kennzeichen (ISO 1101): Kreis Ø3 mm, ein zweiter Ø1,8 mm für „allseitig“ (all over, ISO 1101:2017); an den Knick\n"
         "der Hinweislinie zu setzen (Toleranzrahmen und Oberflächenangabe haben ihn auch als Schalter).  Visio: Rundumbe….")
s.user = [("A", "MAX(0,LOOKUP(Prop.Extent,Prop.Extent.Format))")]
s.props = [list_prop("Extent", L_AROUND, T("Rundum (der Umriss in der Ansicht) oder allseitig (das ganze Teil)",
                                           "All around (the outline in the view) or all over (the whole part)",
                                           "Todo alrededor (el contorno) o toda la superficie (la pieza entera)",
                                           "Tutto attorno (il contorno) o su tutte le superfici (il pezzo intero)",
                                           "Tout autour (le contour) ou partout (la pièce entière)"), AROUND, 0)]
s.actions = list_actions("Extent", L_AROUND, AROUND, "A")
s.circle(2, 2, 1.5)
s.circle(2, 2, 0.9, show="User.A=1")
add(s)

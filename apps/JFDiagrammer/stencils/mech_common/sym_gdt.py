# sym_gdt.py -- (JD41) the masters of "Form- und Lagetoleranzen" (stencils/mech_tolerances, SH-078) for
# make_mech.py, first part (probe sheet): the tolerance frame (ISO 1101) with its characteristic,
# value, modifier and up to three datums from the shape data, the datum feature (ISO 5459) and the
# surface texture symbol (ISO 21920-1 / ISO 1302).  Paper size (annot.py).  The builders frame() and
# datum_feature() serve sym_gdt2.py as well (the 14 characteristics, the frames with 0 to 3 datums,
# the older datum forms).
#
# The tolerance frame: cells 7 mm high; the first holds the characteristic's symbol (drawn), the
# second the value (a text field: Ø when chosen and the tolerance, its width from the text), then a
# cell per datum letter that is not empty (fields).  A leader leaves the frame at the side nearer to
# its handle, horizontally, and bends to the feature, a filled arrowhead at its end; the all-around
# circle (ISO 1101) sits at its bend when chosen.

from make_pid import T, line, circle, path, arc
from annot import Annot, u, text_part, toggle_action, list_actions, list_prop, bool_prop, text_prop, LANGS
from strokes import text as strokes

SYMBOLS = []


def add(a):
    SYMBOLS.append(a)
    return a


# ---------------------------------------------------------------- the characteristics (ISO 1101)
# each drawn in a 7 x 7 mm cell, origin bottom left

def _arrow(x0, y0, x1, y1):
    import math
    d = math.hypot(x1 - x0, y1 - y0)
    ux, uy = (x1 - x0) / d, (y1 - y0) / d
    bx, by = x1 - ux * 1.6, y1 - uy * 1.6
    from make_pid import ink
    return [line((x0, y0), (round(bx, 4), round(by, 4))),
            ink((x1, y1), (round(bx - uy * 0.6, 4), round(by + ux * 0.6, 4)), (round(bx + uy * 0.6, 4), round(by - ux * 0.6, 4)))]


CHARACTERISTICS = [
    (T("Geradheit", "Straightness", "Rectitud", "Rettilineità", "Rectitude"), [line((1.5, 3.5), (5.5, 3.5))]),
    (T("Ebenheit", "Flatness", "Planitud", "Planarità", "Planéité"), [line((1.2, 2.4), (4.4, 2.4), (5.8, 4.6), (2.6, 4.6), (1.2, 2.4))]),
    (T("Rundheit", "Roundness", "Redondez", "Circolarità", "Circularité"), [circle(3.5, 3.5, 2.1, kind="line")]),
    (T("Zylinderform", "Cylindricity", "Cilindricidad", "Cilindricità", "Cylindricité"),
     [circle(3.5, 3.5, 1.6, kind="line"), line((0.914, 2.222), (3.314, 6.378)), line((3.686, 0.622), (6.086, 4.778))]),
    (T("Linienform", "Profile of a line", "Forma de una línea", "Forma di una linea", "Forme d'une ligne"),
     [arc(1.3, 2.4, 5.7, 2.4, 3.5, 4.6)]),
    (T("Flächenform", "Profile of a surface", "Forma de una superficie", "Forma di una superficie", "Forme d'une surface"),
     [arc(1.3, 2.4, 5.7, 2.4, 3.5, 4.6), line((1.3, 2.4), (5.7, 2.4))]),
    (T("Parallelität", "Parallelism", "Paralelismo", "Parallelismo", "Parallélisme"), [line((1.6, 1.5), (3.6, 5.5)), line((3.4, 1.5), (5.4, 5.5))]),
    (T("Rechtwinkligkeit", "Perpendicularity", "Perpendicularidad", "Perpendicolarità", "Perpendicularité"),
     [line((3.5, 1.5), (3.5, 5.5)), line((1.3, 1.5), (5.7, 1.5))]),
    (T("Neigung", "Angularity", "Inclinación", "Inclinazione", "Inclinaison"), [line((5.7, 1.5), (1.3, 1.5), (5.4, 4.2))]),
    (T("Position", "Position", "Posición", "Posizione", "Localisation"),
     [circle(3.5, 3.5, 1.6, kind="line"), line((1.0, 3.5), (6.0, 3.5)), line((3.5, 1.0), (3.5, 6.0))]),
    (T("Koaxialität", "Coaxiality", "Coaxialidad", "Coassialità", "Coaxialité"), [circle(3.5, 3.5, 2.2, kind="line"), circle(3.5, 3.5, 1.1, kind="line")]),
    (T("Symmetrie", "Symmetry", "Simetría", "Simmetria", "Symétrie"),
     [line((1.2, 3.5), (5.8, 3.5)), line((2.1, 2.3), (4.9, 2.3)), line((2.1, 4.7), (4.9, 4.7))]),
    (T("Lauf", "Circular run-out", "Oscilación circular", "Oscillazione circolare", "Battement circulaire"), _arrow(2.0, 1.6, 5.0, 5.4)),
    (T("Gesamtlauf", "Total run-out", "Oscilación total", "Oscillazione totale", "Battement total"),
     _arrow(1.4, 1.6, 3.6, 5.4) + _arrow(3.2, 1.6, 5.4, 5.4) + [line((1.4, 1.6), (3.2, 1.6))]),
]

MODIFIERS = [
    (T("Keine", "None", "Ninguno", "Nessuno", "Aucun"), None),
    (T("Maximum-Material (M)", "Maximum material (M)", "Máximo material (M)", "Massimo materiale (M)", "Maximum de matière (M)"), "M"),
    (T("Minimum-Material (L)", "Least material (L)", "Mínimo material (L)", "Minimo materiale (L)", "Minimum de matière (L)"), "L"),
    (T("Projizierte Toleranzzone (P)", "Projected tolerance zone (P)", "Zona proyectada (P)", "Zona proiettata (P)", "Zone projetée (P)"), "P"),
    (T("Freier Zustand (F)", "Free state (F)", "Estado libre (F)", "Stato libero (F)", "État libre (F)"), "F"),
    (T("Hüllbedingung (E)", "Envelope (E)", "Envolvente (E)", "Inviluppo (E)", "Enveloppe (E)"), "E"),
]

L_CHAR = T("Toleranzart", "Characteristic", "Característica", "Caratteristica", "Caractéristique")
P_CHAR = T("Die geometrische Eigenschaft nach ISO 1101 (Form, Richtung, Ort, Lauf)",
           "The geometrical characteristic to ISO 1101 (form, orientation, location, run-out)",
           "La característica geométrica según ISO 1101 (forma, orientación, posición, oscilación)",
           "La caratteristica geometrica secondo ISO 1101 (forma, orientamento, posizione, oscillazione)",
           "La caractéristique géométrique selon l'ISO 1101 (forme, orientation, position, battement)")
L_MOD = T("Zusatzzeichen", "Modifier", "Modificador", "Modificatore", "Modificateur")
P_MOD = T("Zeichen hinter dem Toleranzwert, eingekreist (ISO 1101, ISO 2692)", "Sign after the tolerance value, circled (ISO 1101, ISO 2692)",
          "Signo tras el valor de tolerancia, en un círculo (ISO 1101, ISO 2692)", "Segno dopo il valore di tolleranza, cerchiato (ISO 1101, ISO 2692)",
          "Signe après la valeur de tolérance, cerclé (ISO 1101, ISO 2692)")
L_TOL = T("Toleranzwert", "Tolerance value", "Valor de tolerancia", "Valore di tolleranza", "Valeur de tolérance")
P_TOL = T("Die Weite der Toleranzzone in mm", "The width of the tolerance zone in mm", "La anchura de la zona de tolerancia en mm",
          "L'ampiezza della zona di tolleranza in mm", "La largeur de la zone de tolérance en mm")
L_DIA = T("Durchmesser Ø", "Diameter Ø", "Diámetro Ø", "Diametro Ø", "Diamètre Ø")
P_DIA = T("Ja: die Toleranzzone ist zylindrisch, vor dem Wert steht Ø", "Yes: the tolerance zone is cylindrical, Ø precedes the value",
          "Sí: la zona de tolerancia es cilíndrica, Ø precede al valor", "Sì: la zona di tolleranza è cilindrica, Ø precede il valore",
          "Oui : la zone de tolérance est cylindrique, Ø précède la valeur")
L_LEAD = T("Bezugslinie", "Leader", "Línea de referencia", "Linea di richiamo", "Ligne de repère")
P_LEAD = T("Ja: eine Hinweislinie mit Pfeil führt zum tolerierten Element", "Yes: a leader with an arrow points to the toleranced feature",
           "Sí: una línea de referencia con flecha señala el elemento tolerado", "Sì: una linea di richiamo con freccia indica l'elemento tollerato",
           "Oui : une ligne de repère avec flèche désigne l'élément tolérancé")
DATUM_L = [T(f"Bezug {k}", f"Datum {k}", f"Referencia {k}", f"Riferimento {k}", f"Référence {k}") for k in (1, 2, 3)]
DATUM_P = T("Bezugsbuchstabe (leer: keine Zelle)", "Datum letter (empty: no cell)", "Letra de referencia (vacía: sin casilla)",
            "Lettera di riferimento (vuota: nessuna casella)", "Lettre de référence (vide : pas de case)")
TIP_LEAD = T("Pfeil auf das tolerierte Element ziehen", "Drag the arrow onto the toleranced feature", "Arrastre la flecha al elemento tolerado",
             "Trascina la freccia sull'elemento tollerato", "Faites glisser la flèche sur l'élément tolérancé")
L_ALL = T("Rundum", "All around", "Todo alrededor", "Tutto attorno", "Tout autour")
P_ALL = T("Ja: die Toleranz gilt rundum am Umriss (Kreis am Knick der Hinweislinie, ISO 1101)",
          "Yes: the tolerance applies all around the outline (circle at the bend of the leader, ISO 1101)",
          "Sí: la tolerancia vale en todo el contorno (círculo en el codo de la línea, ISO 1101)",
          "Sì: la tolleranza vale su tutto il contorno (cerchio nella piega della linea, ISO 1101)",
          "Oui : la tolérance s'applique sur tout le contour (cercle au coude de la ligne, ISO 1101)")


def frame(nameu, file, names, desc, keywords, char, datums, comment, tol="0.05", dia=False):
    """a tolerance frame preset to characteristic `char` (index) and `datums` (letters)"""
    a = Annot(nameu, file, names, desc, keywords, "User.W", 7, comment)
    a.user = [
        ("C", "MAX(0,LOOKUP(Prop.Characteristic,Prop.Characteristic.Format))", None, "Toleranzart"),
        ("M", "MAX(0,LOOKUP(Prop.Modifier,Prop.Modifier.Format))", None, "Zusatzzeichen, 0 keins"),
        ("N", "IF(LEN(Prop.Datum3)>0,3,IF(LEN(Prop.Datum2)>0,2,IF(LEN(Prop.Datum1)>0,1,0)))", None, "Zahl der Bezugszellen"),
        ("VW", "MAX(12*User.U,(LEN(Prop.Tolerance)+IF(Prop.Diameter,1,0))*2.1*User.U+3*User.U+IF(User.M>0,5*User.U,0))", None,
         "Breite der Wertzelle aus dem Text"),
        ("X2", "7*User.U+User.VW", None, "Anfang der Bezugszellen"),
        ("W", "User.X2+User.N*7*User.U", None, "Breite des Rahmens"),
        ("Ax", "Controls.Leader", None, "Spitze der Hinweislinie"),
        ("Ay", "Controls.Leader.Y"),
        ("Sx", "IF(User.Ax<Width*0.5,0,Width)", None, "die Seite, an der die Hinweislinie beginnt"),
        ("Vert", "ABS(User.Ay-Height*0.5)>0.5*User.U", None, "der letzte Teil der Hinweislinie senkrecht"),
        ("Dx", "IF(User.Vert,0,IF(User.Ax<User.Sx,-1,1))"),
        ("Dy", "IF(User.Vert,IF(User.Ay<Height*0.5,-1,1),0)"),
    ]
    tol_val = {"de": tol.replace(".", ","), "en": tol, "es": tol.replace(".", ","), "it": tol.replace(".", ","), "fr": tol.replace(".", ",")}
    a.props = [
        list_prop("Characteristic", L_CHAR, P_CHAR, [c[0] for c in CHARACTERISTICS], char),
        text_prop("Tolerance", L_TOL, P_TOL, tol_val),
        bool_prop("Diameter", L_DIA, P_DIA, dia),
        list_prop("Modifier", L_MOD, P_MOD, [m[0] for m in MODIFIERS], 0),
    ] + [text_prop(f"Datum{k + 1}", DATUM_L[k], DATUM_P, datums[k] if k < len(datums) else "") for k in range(3)] + [
        bool_prop("Leader", L_LEAD, P_LEAD, True), bool_prop("AllAround", L_ALL, P_ALL)]
    a.actions = (list_actions("Characteristic", L_CHAR, [c[0] for c in CHARACTERISTICS], "C")
                 + list_actions("Modifier", L_MOD, [m[0] for m in MODIFIERS], "M")
                 + [toggle_action("Diameter", L_DIA), toggle_action("Leader", L_LEAD), toggle_action("AllAround", L_ALL)])
    a.controls = [{"name": "Leader", "x": "-12*User.U", "y": "-10*User.U", "xcon": 0, "ycon": 0, "tip": TIP_LEAD}]
    # the frame and its cells
    a.lines([(0, 0), ("Width", 0), ("Width", "Height"), (0, "Height"), (0, 0)], [(7, 0), (7, 7)], [("User.X2", 0), ("User.X2", "Height")])
    a.lines([("User.X2+7*User.U", 0), ("User.X2+7*User.U", "Height")], show="User.N>1")
    a.lines([("User.X2+14*User.U", 0), ("User.X2+14*User.U", "Height")], show="User.N>2")
    for k, (_, items) in enumerate(CHARACTERISTICS):
        a.items(items, show=f"User.C={k}")
    # the modifier, circled, at the end of the value cell
    for k, (_, letter) in enumerate(MODIFIERS):
        if letter is None:
            continue
        a.items([circle(0, 3.5, 1.9, kind="line")] + strokes(letter, 0, 3.5, 2.0, "c"), ox="User.X2-3*User.U", show=f"User.M={k}")
    # the leader: from the nearer side horizontally to the handle's x, then to the handle
    a.lines([("User.Sx", "Height*0.5"), ("User.Ax", "Height*0.5"), ("User.Ax", "User.Ay")], show="Prop.Leader")
    a.arrowhead("User.Ax", "User.Ay", "User.Dx", "User.Dy", show="Prop.Leader")
    a.circle("User.Ax", "Height*0.5", 1.5, show="AND(Prop.Leader,Prop.AllAround)")
    # the value and the datum letters: text fields in parts
    mod = "IF(Sheet.1!User.M>0,5*Sheet.1!User.U,0)"
    a.parts.append(("Value", text_part("Value", f"7*Sheet.1!User.U+(Sheet.1!User.VW-{mod})*0.5", "Sheet.1!Height*0.5",
                                        f"Sheet.1!User.VW-{mod}", "Sheet.1!Height",
                                        [{"value": 'IF(Sheet.1!Prop.Diameter,"Ø","")'}, {"value": "Sheet.1!Prop.Tolerance"}],
                                        comment="der Toleranzwert, Ø davor")))
    for k in range(3):
        a.parts.append((f"Datum{k + 1}", text_part(f"Datum{k + 1}", f"Sheet.1!User.X2+{7 * k + 3.5}*Sheet.1!User.U", "Sheet.1!Height*0.5",
                                                    "7*Sheet.1!User.U", "Sheet.1!Height", [{"value": f"Sheet.1!Prop.Datum{k + 1}"}],
                                                    hide=f"Sheet.1!User.N<{k + 1}", comment=f"Bezugsbuchstabe {k + 1}")))
    return a


add(frame(
    "Tolerance frame", "tolerance_frame",
    T("Toleranzrahmen", "Tolerance frame", "Marco de tolerancia", "Riquadro di tolleranza", "Cadre de tolérance"),
    T("Toleranzrahmen nach ISO 1101 mit Hinweislinie: Toleranzart, Wert, Zusatzzeichen und bis zu drei Bezüge aus den Shape-Daten.",
      "Tolerance frame to ISO 1101 with a leader: characteristic, value, modifier and up to three datums from the shape data.",
      "Marco de tolerancia según ISO 1101 con línea de referencia: característica, valor, modificador y hasta tres referencias de los datos de forma.",
      "Riquadro di tolleranza secondo ISO 1101 con linea di richiamo: caratteristica, valore, modificatore e fino a tre riferimenti dai dati forma.",
      "Cadre de tolérance selon l'ISO 1101 avec ligne de repère : caractéristique, valeur, modificateur et jusqu'à trois références tirées des données."),
    T("Toleranzrahmen, Form- und Lagetoleranz, GD&T, Bezug, Position, ISO 1101",
      "tolerance frame, feature control frame, geometrical tolerance, GD&T, datum, ISO 1101",
      "marco de tolerancia, tolerancia geométrica, GD&T, referencia, ISO 1101",
      "riquadro di tolleranza, tolleranza geometrica, GD&T, riferimento, ISO 1101",
      "cadre de tolérance, tolérance géométrique, GD&T, référence, ISO 1101"),
    9, ["A", "B"],
    "Toleranzrahmen (ISO 1101): Zellen 7 mm hoch, Wertzelle so breit wie ihr Text (2,1 mm je Zeichen, mindestens 12 mm),\n"
    "eine Zelle je nicht leerem Bezug; die 14 Toleranzarten als Zeichnung, Zusatzzeichen eingekreist, Rundum-Kreis am\n"
    "Knick der Hinweislinie.  Voreingestellt Position Ø0,05 A B.  Der allgemeine Rahmen; Visios Basisrahmen,\n"
    "1 / 2 / 3 Bezugsrah…, Einfacher Rahmen und die 14 Toleranzarten sind eigene Master (sym_gdt2.py).",
    tol="0.05", dia=True,
))

# ---------------------------------------------------------------- datum feature (ISO 5459)
TRIANGLES = [T("Gefüllt", "Filled", "Lleno", "Pieno", "Plein"), T("Offen", "Open", "Abierto", "Aperto", "Ouvert")]
L_TRI = T("Bezugsdreieck", "Datum triangle", "Triángulo de referencia", "Triangolo di riferimento", "Triangle de référence")


def datum_feature(nameu, file, names, desc, keywords, comment, triangle=0, circle_frame=False):
    """a datum feature indicator: the letter (Prop.Letter) in a 7 mm square (ISO 5459) or, with
    `circle_frame`, in a circle of 8 mm (the older form), a line to the datum triangle at the
    yellow handle, filled or open (`triangle` 0 or 1, a list in the shape data)"""
    size = 8 if circle_frame else 7
    filled = list_prop("Triangle", L_TRI,
                       T("Das Dreieck am Bezugselement: gefüllt oder offen (ISO 5459 lässt beides zu)",
                         "The triangle at the datum feature: filled or open (ISO 5459 allows both)",
                         "El triángulo en el elemento de referencia: lleno o abierto (ISO 5459 admite ambos)",
                         "Il triangolo sull'elemento di riferimento: pieno o aperto (ISO 5459 ammette entrambi)",
                         "Le triangle sur l'élément de référence : plein ou ouvert (l'ISO 5459 admet les deux)"),
                       TRIANGLES, triangle)
    d = Annot(nameu, file, names, desc, keywords, size, size, comment)
    d.user = [("Tx", "Controls.Target"), ("Ty", "Controls.Target.Y"), ("V", "MAX(0,LOOKUP(Prop.Triangle,Prop.Triangle.Format))"),
              ("Dir", "IF(User.Ty<Height*0.5,1,-1)", None, "die Spitze des Dreiecks zeigt zum Rahmen"),
              ("Ey", "IF(User.Ty<Height*0.5,0,Height)", None, "die Linie verlässt den Rahmen an der Seite zum Dreieck")]
    d.props = [text_prop("Letter", T("Bezugsbuchstabe", "Datum letter", "Letra de referencia", "Lettera di riferimento", "Lettre de référence"),
                         T("Großbuchstabe des Bezugs", "Capital letter of the datum", "Letra mayúscula", "Lettera maiuscola", "Lettre majuscule"), "A"),
               filled]
    d.actions = list_actions("Triangle", L_TRI, TRIANGLES, "V")
    d.controls = [{"name": "Target", "x": f"{size / 2}*User.U", "y": "-8*User.U", "xcon": 0, "ycon": 0,
                   "tip": T("Dreieck auf das Bezugselement ziehen", "Drag the triangle onto the datum feature", "Arrastre el triángulo al elemento",
                            "Trascina il triangolo sull'elemento", "Faites glisser le triangle sur l'élément")}]
    if circle_frame:
        d.circle(size / 2, size / 2, size / 2)
    else:
        d.lines([(0, 0), ("Width", 0), ("Width", "Height"), (0, "Height"), (0, 0)])
    d.lines([("Width*0.5", "User.Ey"), ("User.Tx", "User.Ty+User.Dir*3.4*User.U")])
    tri = [("User.Tx-2*User.U", "User.Ty"), ("User.Tx+2*User.U", "User.Ty"), ("User.Tx", "User.Ty+User.Dir*3.4*User.U")]
    d.fill(tri, show="User.V=0")
    d.lines(tri + [tri[0]], show="User.V=1")
    d.parts.append(("Letter", text_part("Letter", "Sheet.1!Width*0.5", "Sheet.1!Height*0.5", "Sheet.1!Width", "Sheet.1!Height",
                                        [{"value": "Sheet.1!Prop.Letter"}], comment="der Bezugsbuchstabe")))
    return d


add(datum_feature(
    "Datum feature", "datum_feature",
    T("Bezug", "Datum feature", "Referencia", "Riferimento", "Référence"),
    T("Bezugskennzeichen nach ISO 5459: Buchstabe im Rahmen, Linie zum Bezugsdreieck auf dem Element; der Buchstabe aus den Shape-Daten.",
      "Datum feature indicator to ISO 5459: a letter in a frame, a line to the datum triangle on the feature; the letter from the shape data.",
      "Indicador de referencia según ISO 5459: letra en un marco, línea al triángulo sobre el elemento; la letra de los datos de forma.",
      "Indicatore di riferimento secondo ISO 5459: lettera in un riquadro, linea al triangolo sull'elemento; la lettera dai dati forma.",
      "Indicateur de référence selon l'ISO 5459 : lettre dans un cadre, ligne vers le triangle sur l'élément ; la lettre tirée des données."),
    T("Bezug, Bezugsbuchstabe, Bezugsdreieck, Bezugselement, Bezug (neu), ISO 5459, ISO 1101",
      "datum, datum letter, datum triangle, datum feature, ISO 5459, ISO 1101",
      "referencia, letra de referencia, triángulo, elemento de referencia, ISO 5459",
      "riferimento, lettera, triangolo, elemento di riferimento, ISO 5459",
      "référence, lettre de référence, triangle, élément de référence, ISO 5459"),
    "Bezug (ISO 5459): Rahmen 7 x 7 mm mit dem Buchstaben (Feld aus Prop.Letter), Linie zum Dreieck (gefüllt oder offen)\n"
    "am gelben Punkt, dessen Grundlinie auf dem Element liegt.  Visio: Bezug (neu); Bezug (alt) und Bezugssymbol sind\n"
    "Voreinstellungen desselben Bausteins in sym_gdt2.py.",
))

# ---------------------------------------------------------------- surface texture (ISO 21920-1 / ISO 1302)
REQ = [T("Beliebig", "Any process", "Cualquier proceso", "Qualsiasi processo", "Tout procédé"),
       T("Materialabtrennend", "Material removal", "Con arranque de material", "Con asportazione", "Enlèvement de matière"),
       T("Nicht materialabtrennend", "No material removal", "Sin arranque de material", "Senza asportazione", "Sans enlèvement de matière")]
s = Annot(
    "Surface texture", "surface_texture",
    T("Oberflächenangabe", "Surface texture", "Indicación de superficie", "Indicazione di rugosità", "État de surface"),
    T("Oberflächenangabe nach ISO 21920-1 (ISO 1302): Grundsymbol mit Fertigungsart und Kenngröße aus den Shape-Daten; die Spitze auf die Fläche.",
      "Surface texture symbol to ISO 21920-1 (ISO 1302): basic symbol with the process and the parameter from the shape data; the tip on the surface.",
      "Símbolo de estado superficial según ISO 21920-1 (ISO 1302): símbolo básico con el proceso y el parámetro de los datos de forma; la punta sobre la superficie.",
      "Simbolo di rugosità secondo ISO 21920-1 (ISO 1302): simbolo base con il processo e il parametro dai dati forma; la punta sulla superficie.",
      "Symbole d'état de surface selon l'ISO 21920-1 (ISO 1302) : symbole de base avec le procédé et le paramètre tirés des données ; la pointe sur la surface."),
    T("Oberfläche, Rauheit, Rautiefe, Ra, Rz, Oberflächenzeichen, ISO 1302, ISO 21920",
      "surface texture, roughness, Ra, Rz, surface symbol, ISO 1302, ISO 21920",
      "estado superficial, rugosidad, Ra, Rz, ISO 1302", "rugosità, finitura superficiale, Ra, Rz, ISO 1302",
      "état de surface, rugosité, Ra, Rz, ISO 1302"),
    22, 12,
    "Oberflächenangabe (ISO 21920-1, Maße nach ISO 1302 für h = 3,5 mm): kurzer Schenkel 5 mm, langer 10 mm, beide 60°;\n"
    "materialabtrennend mit Querstrich, nicht materialabtrennend mit Kreis; Kenngröße als Feld über der Querlinie,\n"
    "ringsum mit Kreis.  Visio: Oberfläche…",
)
s.user = [("R", "MAX(0,LOOKUP(Prop.Process,Prop.Process.Format))")]
s.props = [list_prop("Process", T("Fertigungsart", "Process", "Proceso", "Processo", "Procédé"),
                     T("Ob die Fläche materialabtrennend bearbeitet wird", "Whether the surface is made by removing material",
                       "Si la superficie se obtiene con arranque de material", "Se la superficie è ottenuta con asportazione",
                       "Si la surface est obtenue par enlèvement de matière"), REQ, 1),
           text_prop("Requirement", T("Kenngröße", "Parameter", "Parámetro", "Parametro", "Paramètre"),
                     T("Kenngröße mit Wert, etwa Ra 3,2", "Parameter with its value, e.g. Ra 3.2", "Parámetro con su valor, p. ej. Ra 3,2",
                       "Parametro con il valore, ad es. Ra 3,2", "Paramètre avec sa valeur, par ex. Ra 3,2"),
                     {"de": "Ra 3,2", "en": "Ra 3.2", "es": "Ra 3,2", "it": "Ra 3,2", "fr": "Ra 3,2"}),
           bool_prop("AllAround", T("Ringsum", "All around", "Todo alrededor", "Tutto attorno", "Tout autour"),
                     T("Ja: gilt für alle Flächen des Umrisses (Kreis)", "Yes: applies to all surfaces of the outline (circle)",
                       "Sí: vale para todas las superficies del contorno", "Sì: vale per tutte le superfici del contorno",
                       "Oui : vaut pour toutes les surfaces du contour"))]
s.actions = list_actions("Process", T("Fertigungsart", "Process", "Proceso", "Processo", "Procédé"), REQ, "R") + [
    toggle_action("AllAround", T("Ringsum", "All around", "Todo alrededor", "Tutto attorno", "Tout autour"))]
# the tip at (3, 0); short leg to the left up 5 mm (60°), long leg to the right up 10 mm
s.lines([(0.113, 5), (3, 0), (8.774, 10), (22, 10)])
s.lines([(0.113, 5), (5.887, 5)], show="User.R=1")
s.circle(3, 3.33, 1.6, show="User.R=2")
s.circle(8.774, 10, 1.2, show="Prop.AllAround")
s.parts.append(("Requirement", text_part("Requirement", "Sheet.1!User.U*15.5", "Sheet.1!User.U*11.6", "Sheet.1!User.U*13",
                                         "Sheet.1!User.U*4", [{"value": "Sheet.1!Prop.Requirement"}], size="8 pt", halign=0,
                                         comment="die Kenngröße über der Querlinie")))
add(s)

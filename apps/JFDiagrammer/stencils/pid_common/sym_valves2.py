# sym_valves2.py -- (JD38) the masters of "Armaturen und Rohrleitungsteile" (stencils/pid_valves,
# SH-091) for make_pid.py, second part: the other valves of Visio's stencil (diaphragm, needle, angle,
# float, flanged, plug, pressure reducing, four-way valve, valve manifold), drawn anew after ISO
# 10628-2 in the look of the first part (sym_valves.py).  Every one sits in a pipe (kind "inline"):
# connection point 1 the inlet, 2 the outlet on the same line (their middle is the place on the
# pipe), more after them.
#
# Grid as in the first part: the body of a straight-through valve 10 x 5 mm in a 10 x 10 mm box,
# with an actuator or a float 10 x 20 mm with the body in the lower half; a valve with flanges or a
# sensing line is 20 mm wide with the body in the middle and the pipe drawn on to the box edge.

from make_pid import T, Sym, Choice, line, body, ink, circle, rect, path
from sym_valves import bowtie, THROUGH

SYMBOLS = []
CAT = "Process;Valve"


def add(s):
    s.categories = CAT
    s.kind = "inline"
    SYMBOLS.append(s)
    return s


# ---------------------------------------------------------------- diaphragm valve
add(Sym(
    "Diaphragm valve", "diaphragm_valve", 10, 10,
    T("Membranventil", "Diaphragm valve", "Válvula de diafragma", "Valvola a membrana", "Robinet à membrane"),
    T("Membranventil nach ISO 10628: die Durchgangsform mit dem Bogen der Membran über der Mitte; setzt sich in die Leitung.",
      "Diaphragm valve to ISO 10628: the straight-through form with the arc of the diaphragm over the middle; sits in the pipe.",
      "Válvula de diafragma según ISO 10628: la forma de paso recto con el arco del diafragma sobre el centro; se inserta en la tubería.",
      "Valvola a membrana secondo ISO 10628: la forma a passaggio diritto con l'arco della membrana sopra il centro; si inserisce nella tubazione.",
      "Robinet à membrane selon l'ISO 10628 : la forme droite avec l'arc de la membrane au-dessus du milieu ; s'insère dans la tuyauterie."),
    T("Membranventil, Membranarmatur, Membran, Absperrarmatur, Armatur, ISO 10628",
      "diaphragm valve, membrane valve, diaphragm, shut-off valve, valve, ISO 10628",
      "válvula de diafragma, válvula de membrana, diafragma, válvula, ISO 10628",
      "valvola a membrana, membrana, valvola di intercettazione, valvola, ISO 10628",
      "robinet à membrane, vanne à membrane, membrane, robinet, ISO 10628"),
    THROUGH, bowtie() + [path([("M", 2.5, 6.25), ("A", 7.5, 6.25, 5, 8.75)])], text="top",
    comment="Membranventil (ISO 10628-2, ISA 5.1): Durchgangsform mit einem Halbkreis r 2,5 mm über der Mitte, die\n"
            "Enden auf den oberen Kanten der Dreiecke (die Membran; Deutung).  Visio: Membranventil.",
))

# ---------------------------------------------------------------- needle valve
add(Sym(
    "Needle valve", "needle_valve", 10, 10,
    T("Nadelventil", "Needle valve", "Válvula de aguja", "Valvola a spillo", "Robinet à pointeau"),
    T("Nadelventil nach ISO 10628: die Durchgangsform mit der vollen Nadel, die von oben in die Mitte zeigt; setzt sich in die Leitung.",
      "Needle valve to ISO 10628: the straight-through form with the solid needle pointing into the middle from above; sits in the pipe.",
      "Válvula de aguja según ISO 10628: la forma de paso recto con la aguja llena que apunta al centro desde arriba; se inserta en la tubería.",
      "Valvola a spillo secondo ISO 10628: la forma a passaggio diritto con lo spillo pieno che punta al centro dall'alto; si inserisce nella tubazione.",
      "Robinet à pointeau selon l'ISO 10628 : la forme droite avec le pointeau plein qui pointe vers le milieu par le haut ; s'insère dans la tuyauterie."),
    T("Nadelventil, Feinregulierventil, Drosselventil, Nadel, Armatur, ISO 10628",
      "needle valve, fine control valve, throttle valve, needle, valve, ISO 10628",
      "válvula de aguja, regulación fina, válvula de estrangulación, aguja, ISO 10628",
      "valvola a spillo, regolazione fine, valvola di strozzamento, spillo, ISO 10628",
      "robinet à pointeau, pointeau, réglage fin, vanne de laminage, ISO 10628"),
    THROUGH, bowtie() + [ink((5, 5), (4.4, 9.5), (5.6, 9.5))], text="top",
    comment="Nadelventil (ISO 10628-2): Durchgangsform mit der Nadel, einem schlanken vollen Dreieck 1,2 x 4,5 mm\n"
            "(Teil Ink), die Spitze in der Mitte (Deutung).  Visio: Nadelventil.",
))

# ---------------------------------------------------------------- angle valve
ANGLE_BODY = Choice(
    "Body", T("Bauart", "Body", "Tipo", "Tipo", "Type"),
    T("Armatur allgemein oder Ventil (mit Punkt) in Eckform", "Valve in general or globe valve (with dot), angle form",
      "Válvula en general o de globo (con punto), en ángulo", "Valvola generica o a globo (con punto), ad angolo",
      "Robinet en général ou à soupape (avec point), d'équerre"),
    [T("Armatur allgemein", "Valve", "Válvula", "Valvola", "Robinet"),
     T("Ventil", "Globe valve", "Válvula de globo", "Valvola a globo", "Robinet à soupape")],
    0,
)
add(Sym(
    "Angle valve", "angle_valve", 10, 10,
    T("Eckventil", "Angle valve", "Válvula de ángulo", "Valvola ad angolo", "Robinet d'équerre"),
    T("Absperrarmatur in Eckform nach ISO 10628: zwei Dreiecke im rechten Winkel, Eintritt von unten, Austritt zur Seite; setzt sich in die Leitung.",
      "Shut-off valve, angle form, to ISO 10628: two triangles at a right angle, inlet from below, outlet to the side; sits in the pipe.",
      "Válvula de cierre en ángulo según ISO 10628: dos triángulos en ángulo recto, entrada por abajo, salida lateral; se inserta en la tubería.",
      "Valvola di intercettazione ad angolo secondo ISO 10628: due triangoli ad angolo retto, ingresso dal basso, uscita laterale; si inserisce nella tubazione.",
      "Robinet d'arrêt d'équerre selon l'ISO 10628 : deux triangles à angle droit, entrée par le bas, sortie latérale ; s'insère dans la tuyauterie."),
    T("Eckventil, Eckform, Eckarmatur, Absperrventil, Armatur, ISO 10628",
      "angle valve, angle form, angle globe valve, shut-off valve, valve, ISO 10628",
      "válvula de ángulo, en ángulo, válvula de cierre, válvula, ISO 10628",
      "valvola ad angolo, a squadra, valvola di intercettazione, valvola, ISO 10628",
      "robinet d'équerre, vanne d'angle, robinet d'arrêt, robinet, ISO 10628"),
    [(5, 0, "D"), (10, 5, "R")],
    [body((2.5, 0), (7.5, 0), (5, 5)), body((10, 2.5), (5, 5), (10, 7.5)),
     circle(5, 5, 1.1, kind="ink", show="User.Body=1")],
    text="top", choices=[ANGLE_BODY],
    comment="Absperrarmatur, Eckform (ISO 10628-2): zwei Dreiecke 5 x 5 mm im rechten Winkel, Eintritt unten (Punkt 1),\n"
            "Austritt rechts (Punkt 2), wie das Sicherheitsventil in Eckform; Bauart allgemein oder Ventil (voller\n"
            "Punkt).  Visio: Eckventil.",
))

# ---------------------------------------------------------------- float valve
add(Sym(
    "Float valve", "float_valve", 10, 20,
    T("Schwimmerventil", "Float valve", "Válvula de flotador", "Valvola a galleggiante", "Robinet à flotteur"),
    T("Schwimmerventil nach ISO 10628: die Durchgangsform, über ihr der Schwimmer am Hebel; setzt sich in die Leitung.",
      "Float valve to ISO 10628: the straight-through form with the float on its lever above it; sits in the pipe.",
      "Válvula de flotador según ISO 10628: la forma de paso recto con el flotador en su palanca encima; se inserta en la tubería.",
      "Valvola a galleggiante secondo ISO 10628: la forma a passaggio diritto con il galleggiante sulla leva sopra; si inserisce nella tubazione.",
      "Robinet à flotteur selon l'ISO 10628 : la forme droite avec le flotteur sur son levier au-dessus ; s'insère dans la tuyauterie."),
    T("Schwimmerventil, Schwimmer, Niveauregler, Füllventil, Armatur, ISO 10628",
      "float valve, float-operated valve, float, level regulator, ball cock, ISO 10628",
      "válvula de flotador, flotador, regulador de nivel, válvula, ISO 10628",
      "valvola a galleggiante, galleggiante, regolatore di livello, valvola, ISO 10628",
      "robinet à flotteur, flotteur, régulateur de niveau, robinet, ISO 10628"),
    THROUGH, bowtie() + [line((5, 5), (5, 14), (6.5, 15.5)), circle(7.75, 16.75, 1.77)], text="right",
    comment="Schwimmerventil (ISO 10628-2): Durchgangsform unten im Kasten 10 x 20 mm, Spindel bis 14 mm, der\n"
            "Hebel 45 Grad nach rechts oben, an ihm der Schwimmer als Kreis r 1,77 mm (getönt).  Ein selbsttätiges\n"
            "Ventil: kein Verbindungspunkt für eine Wirkungslinie.  Visio: Schwimmerventil.",
))

# ---------------------------------------------------------------- flanged valve
FL = 1.5  # the flange strokes stand out 1 mm over the body
add(Sym(
    "Flanged valve", "flanged_valve", 20, 10,
    T("Flanschventil", "Flanged valve", "Válvula bridada", "Valvola flangiata", "Robinet à brides"),
    T("Armatur mit Flanschen nach ISO 10628: die Durchgangsform zwischen zwei Flanschverbindungen; setzt sich in die Leitung.",
      "Flanged valve to ISO 10628: the straight-through form between two flanged joints; sits in the pipe.",
      "Válvula bridada según ISO 10628: la forma de paso recto entre dos uniones con bridas; se inserta en la tubería.",
      "Valvola flangiata secondo ISO 10628: la forma a passaggio diritto tra due giunzioni flangiate; si inserisce nella tubazione.",
      "Robinet à brides selon l'ISO 10628 : la forme droite entre deux raccords à brides ; s'insère dans la tuyauterie."),
    T("Flanschventil, Flanscharmatur, Flansch, Armatur, Absperrarmatur, ISO 10628",
      "flanged valve, flanged ends, flange, valve, shut-off valve, ISO 10628",
      "válvula bridada, extremos con bridas, brida, válvula, ISO 10628",
      "valvola flangiata, estremità flangiate, flangia, valvola, ISO 10628",
      "robinet à brides, vanne à brides, bride, robinet, ISO 10628"),
    [(0, 5, "L"), (20, 5, "R")],
    [body((5, 2.5), (10, 5), (5, 7.5)), body((15, 2.5), (10, 5), (15, 7.5)),
     line((0, 5), (3, 5)), line((3, FL), (3, 10 - FL)), line((5, FL), (5, 10 - FL)),
     line((15, FL), (15, 10 - FL)), line((17, FL), (17, 10 - FL)), line((17, 5), (20, 5))],
    text="top",
    comment="Armatur mit Flanschen (ISO 10628-2): Durchgangsform 10 x 5 mm in der Mitte eines Kastens 20 x 10 mm,\n"
            "auf jeder Seite ein Flanschpaar (Striche 7 mm, 2 mm Abstand, der innere am Körper), die Leitung bis an\n"
            "den Rand.  Visio: Flanschventil.",
))

# ---------------------------------------------------------------- plug valve (cock)
add(Sym(
    "Plug valve", "plug_valve", 10, 10,
    T("Hahn", "Plug valve", "Válvula de macho", "Valvola a maschio", "Robinet à boisseau"),
    T("Absperrhahn (Küken- oder Zylinderhahn) nach ISO 10628: die Durchgangsform mit dem stehenden Küken in der Mitte; setzt sich in die Leitung.",
      "Plug valve (cock) to ISO 10628: the straight-through form with the upright plug in the middle; sits in the pipe.",
      "Válvula de macho según ISO 10628: la forma de paso recto con el macho vertical en el centro; se inserta en la tubería.",
      "Valvola a maschio (rubinetto) secondo ISO 10628: la forma a passaggio diritto con il maschio verticale al centro; si inserisce nella tubazione.",
      "Robinet à boisseau selon l'ISO 10628 : la forme droite avec le boisseau debout au milieu ; s'insère dans la tuyauterie."),
    T("Hahn, Absperrhahn, Kükenhahn, Kegelventil, Zylinderhahn, Kegelhahn, Armatur, ISO 10628",
      "plug valve, cock, plug cock, taper plug valve, cylinder cock, valve, ISO 10628",
      "válvula de macho, grifo, macho cónico, válvula, ISO 10628",
      "valvola a maschio, rubinetto, maschio conico, valvola, ISO 10628",
      "robinet à boisseau, robinet à tournant, boisseau conique, robinet, ISO 10628"),
    THROUGH, bowtie() + [rect(4, 3, 6, 7, kind="cover")], text="top",
    comment="Absperrhahn (ISO 10628-2): Durchgangsform mit dem Küken als stehendem Rechteck 2 x 4 mm über den Spitzen\n"
            "(Teil Cover, getönt; Deutung, nach der Kükenform in ISA 5.1).  Visio: Kegelventil (Kükenhahn),\n"
            "Keilschieb./Zylinderhahn (der Hahn; den Keilschieber zeichnet der Absperrschieber).",
))

# ---------------------------------------------------------------- pressure reducing valve
add(Sym(
    "Pressure reducing valve", "pressure_reducing_valve", 20, 20,
    T("Druckminderer", "Pressure reducing valve", "Válvula reductora de presión", "Valvola riduttrice di pressione", "Réducteur de pression"),
    T("Druckminderer nach ISO 10628: die Durchgangsform mit Membranantrieb, die Messleitung vom Austritt zur Membran; setzt sich in die Leitung.",
      "Pressure reducing valve to ISO 10628: the straight-through form with a diaphragm actuator, the sensing line from the outlet to the diaphragm; sits in the pipe.",
      "Válvula reductora de presión según ISO 10628: la forma de paso recto con accionamiento de diafragma y la línea de medida desde la salida; se inserta en la tubería.",
      "Valvola riduttrice di pressione secondo ISO 10628: la forma a passaggio diritto con attuatore a membrana e la linea di misura dall'uscita; si inserisce nella tubazione.",
      "Réducteur de pression selon l'ISO 10628 : la forme droite avec actionneur à membrane et la ligne de mesure depuis la sortie ; s'insère dans la tuyauterie."),
    T("Druckminderer, Druckminderventil, Reduzierventil, Druckregler, Regler ohne Hilfsenergie, ISO 10628",
      "pressure reducing valve, pressure regulator, reducing valve, self-acting regulator, PRV, ISO 10628",
      "válvula reductora de presión, regulador de presión, reductora, regulador autónomo, ISO 10628",
      "valvola riduttrice di pressione, riduttore di pressione, regolatore di pressione, autoazionato, ISO 10628",
      "réducteur de pression, détendeur, régulateur de pression, régulateur automoteur, ISO 10628"),
    [(0, 5, "L"), (20, 5, "R")],
    [body((5, 2.5), (10, 5), (5, 7.5)), body((15, 2.5), (10, 5), (15, 7.5)),
     path([("M", 5.5, 15), ("L", 14.5, 15), ("A", 5.5, 15, 10, 20)], kind="body"),
     line((0, 5), (5, 5)), line((15, 5), (20, 5)), line((10, 5), (10, 15)),
     line((14.5, 15), (18, 15), (18, 5)), circle(18, 5, 0.6, kind="ink")],
    text="left",
    comment="Druckminderer (ISO 10628-2, Regler ohne Hilfsenergie): Durchgangsform 10 x 5 mm in der Mitte eines\n"
            "Kastens 20 x 20 mm, darüber der Membranantrieb wie beim Stellventil; die Messleitung von der Membran\n"
            "nach rechts und hinunter auf den Austritt, dort ein Punkt (Deutung).  Visio: Reduzierventil.",
))

# ---------------------------------------------------------------- four-way valve
add(Sym(
    "Four-way valve", "four_way_valve", 10, 10,
    T("Vierwegearmatur", "Four-way valve", "Válvula de cuatro vías", "Valvola a quattro vie", "Robinet quatre voies"),
    T("Vierwegearmatur nach ISO 10628: vier Dreiecke mit den Spitzen in der Mitte; setzt sich in die Leitung, der dritte Weg unten, der vierte oben.",
      "Four-way valve to ISO 10628: four triangles meeting at their tips; sits in the pipe, the third way below, the fourth above.",
      "Válvula de cuatro vías según ISO 10628: cuatro triángulos unidos por las puntas; se inserta en la tubería, la tercera vía abajo, la cuarta arriba.",
      "Valvola a quattro vie secondo ISO 10628: quattro triangoli uniti per le punte; si inserisce nella tubazione, la terza via in basso, la quarta in alto.",
      "Robinet quatre voies selon l'ISO 10628 : quatre triangles joints par leurs pointes ; s'insère dans la tuyauterie, la troisième voie en bas, la quatrième en haut."),
    T("Vierwegearmatur, Vierwegeventil, Vierwegehahn, Wegeventil, Umschaltventil, ISO 10628",
      "four-way valve, four-way cock, directional valve, changeover valve, diverter, ISO 10628",
      "válvula de cuatro vías, válvula direccional, válvula de conmutación, válvula inversora, ISO 10628",
      "valvola a quattro vie, valvola deviatrice, valvola di commutazione, valvola di inversione, ISO 10628",
      "robinet quatre voies, vanne quatre voies, distributeur, inverseur, ISO 10628"),
    THROUGH + [(5, 0, "D"), (5, 10, "U")],
    bowtie() + [body((2.5, 0), (7.5, 0), (5, 5)), body((2.5, 10), (7.5, 10), (5, 5))], text="right",
    comment="Vierwegearmatur (ISO 10628-2): vier Dreiecke 5 x 5 mm, Spitze an Spitze; Punkt 3 unten, Punkt 4 oben.\n"
            "Visio: Wegeventil (Deutung als Mehrwegearmatur; Wegeventile der Fluidtechnik nach ISO 1219 gehören\n"
            "nicht in R&I-Fließbilder).",
))

# ---------------------------------------------------------------- valve manifold
man = [rect(2.5, 3.5, 27.5, 6.5), line((0, 5), (2.5, 5)), line((27.5, 5), (30, 5))]
for x in (5, 15, 25):
    man += [body((x - 2.5, 7.5), (x + 2.5, 7.5), (x, 12.5)), body((x - 2.5, 17.5), (x + 2.5, 17.5), (x, 12.5)),
            line((x, 6.5), (x, 7.5)), line((x, 17.5), (x, 20))]
add(Sym(
    "Valve manifold", "valve_manifold", 30, 20,
    T("Ventilverteiler", "Valve manifold", "Colector de válvulas", "Collettore con valvole", "Collecteur à vannes"),
    T("Ventilverteiler (Ventilblock) nach ISO 10628: ein Verteilerrohr mit drei Abgängen, jeder mit einer Absperrarmatur; das Verteilerrohr setzt sich in die Leitung.",
      "Valve manifold to ISO 10628: a header with three branches, each with a shut-off valve; the header sits in the pipe.",
      "Colector de válvulas según ISO 10628: un colector con tres salidas, cada una con una válvula de cierre; el colector se inserta en la tubería.",
      "Collettore con valvole secondo ISO 10628: un collettore con tre derivazioni, ciascuna con una valvola di intercettazione; il collettore si inserisce nella tubazione.",
      "Collecteur à vannes selon l'ISO 10628 : un collecteur à trois départs, chacun avec un robinet d'arrêt ; le collecteur s'insère dans la tuyauterie."),
    T("Ventilverteiler, Ventilblock, Verteiler, Sammler, Verteilerbalken, Armaturen, ISO 10628",
      "valve manifold, manifold, header, distributor, valve block, valves, ISO 10628",
      "colector de válvulas, colector, distribuidor, bloque de válvulas, ISO 10628",
      "collettore con valvole, collettore, distributore, blocco valvole, ISO 10628",
      "collecteur à vannes, collecteur, nourrice, bloc de vannes, distributeur, ISO 10628"),
    [(0, 5, "L"), (30, 5, "R"), (5, 20, "U"), (15, 20, "U"), (25, 20, "U")], man, text="bottom",
    comment="Ventilverteiler (eigene Darstellung aus Zeichen nach ISO 10628-2): Verteilerrohr als Balken 25 x 3 mm\n"
            "in einem Kasten 30 x 20 mm, Ein- und Austritt links und rechts (Punkte 1, 2; das Verteilerrohr setzt\n"
            "sich in die Leitung), drei Abgänge nach oben mit stehenden Absperrarmaturen 5 x 10 mm (Punkte 3 bis 5\n"
            "oben, 5, 15 und 25 mm vom linken Rand).  Visio: Ventilverteiler.",
))

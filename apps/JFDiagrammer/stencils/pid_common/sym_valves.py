# sym_valves.py -- (JD38) the masters of "Armaturen und Rohrleitungsteile" (stencils/pid_valves,
# SH-091) for make_pid.py, first part (probe sheet): valves after ISO 10628-2 (and ISA 5.1 for the
# actuators), drawn anew.  Every one sits in a pipe (kind "inline": ShapeSplit, User.JFD_InLine):
# dropped on a pipe it splits it and both halves glue to its ends.
#
# Grid: the body of a straight-through valve is 10 x 5 mm in a 10 x 10 mm box, the pipe ends in the
# middle of its left and right edge (on the 5 mm grid); an actuator or a spring makes the box 10 x
# 20 mm with the body in its lower half.  Connection points: 1 inlet (left), 2 outlet (right), 3 the
# actuator or the third way.

from make_pid import T, Sym, Choice, line, body, ink, circle, rect, path, letters, dashed

SYMBOLS = []
CAT = "Process;Valve"


def add(s):
    s.categories = CAT
    s.kind = "inline"
    SYMBOLS.append(s)
    return s


def bowtie(cy=5.0, show=None):
    """the two triangles of a straight-through valve, their tips in the middle of the box"""
    return [body((0, cy - 2.5), (5, cy), (0, cy + 2.5), show=show), body((10, cy - 2.5), (5, cy), (10, cy + 2.5), show=show)]


THROUGH = [(0, 5, "L"), (10, 5, "R")]

# ---------------------------------------------------------------- valve, general
add(Sym(
    "Valve", "valve", 10, 10,
    T("Armatur allgemein", "Valve", "Válvula", "Valvola", "Robinet"),
    T("Absperrarmatur in Durchgangsform nach ISO 10628: zwei Dreiecke mit den Spitzen in der Mitte; auf eine Leitung gezogen setzt sie sich hinein.",
      "Shut-off valve, straight-through, to ISO 10628: two triangles meeting at their tips; dragged onto a pipe it sits in it.",
      "Válvula de cierre de paso recto según ISO 10628: dos triángulos unidos por las puntas; arrastrada sobre una tubería se inserta en ella.",
      "Valvola di intercettazione a passaggio diritto secondo ISO 10628: due triangoli uniti per le punte; trascinata su una tubazione vi si inserisce.",
      "Robinet d'arrêt droit selon l'ISO 10628 : deux triangles joints par leurs pointes ; glissé sur une tuyauterie, il s'y insère."),
    T("Armatur, Absperrarmatur, Ventil, Durchgangsform, Absperrung, ISO 10628",
      "valve, shut-off valve, straight-through, isolation, ISO 10628",
      "válvula, válvula de cierre, paso recto, aislamiento, ISO 10628",
      "valvola, valvola di intercettazione, passaggio diritto, isolamento, ISO 10628",
      "robinet, robinet d'arrêt, vanne, passage droit, isolement, ISO 10628"),
    THROUGH, bowtie(), text="top",
    comment="Absperrarmatur allgemein, Durchgangsform (ISO 10628-2): zwei Dreiecke 5 x 5 mm, Spitze an Spitze.\n"
            "Visio: keine eigene Zeile (die Grundform); Visios Schieberventil ist der Absperrschieber.",
))

# ---------------------------------------------------------------- gate valve
add(Sym(
    "Gate valve", "gate_valve", 10, 10,
    T("Absperrschieber", "Gate valve", "Válvula de compuerta", "Saracinesca", "Robinet-vanne"),
    T("Absperrschieber nach ISO 10628: die Durchgangsform mit dem senkrechten Strich des Keils; setzt sich in die Leitung.",
      "Gate valve to ISO 10628: the straight-through form with the upright stroke of the wedge; sits in the pipe.",
      "Válvula de compuerta según ISO 10628: la forma de paso recto con el trazo vertical de la cuña; se inserta en la tubería.",
      "Saracinesca secondo ISO 10628: la forma a passaggio diritto con il tratto verticale del cuneo; si inserisce nella tubazione.",
      "Robinet-vanne selon l'ISO 10628 : la forme droite avec le trait vertical de l'opercule ; s'insère dans la tuyauterie."),
    T("Schieber, Absperrschieber, Schieberventil, Keilschieber, Plattenschieber, Armatur, ISO 10628",
      "gate valve, slide valve, wedge gate, knife gate, valve, ISO 10628",
      "válvula de compuerta, compuerta, cuña, válvula, ISO 10628",
      "saracinesca, valvola a saracinesca, cuneo, valvola, ISO 10628",
      "robinet-vanne, vanne à opercule, vanne à guillotine, robinet, ISO 10628"),
    THROUGH, bowtie() + [line((5, 2.5), (5, 7.5))], text="top",
    comment="Absperrschieber (ISO 10628-2): Durchgangsform mit senkrechtem Strich durch die Mitte (Deutung).\n"
            "Visio: Schieberventil, der Keilschieber aus Keilschieb./Zylinderhahn (den Hahn zeichnet der Hahn).",
))

# ---------------------------------------------------------------- globe valve
add(Sym(
    "Globe valve", "globe_valve", 10, 10,
    T("Absperrventil", "Globe valve", "Válvula de globo", "Valvola a globo", "Robinet à soupape"),
    T("Absperrventil (Durchgangsventil) nach ISO 10628: die Durchgangsform mit vollem Punkt in der Mitte; setzt sich in die Leitung.",
      "Globe valve to ISO 10628: the straight-through form with a solid dot in the middle; sits in the pipe.",
      "Válvula de globo según ISO 10628: la forma de paso recto con un punto lleno en el centro; se inserta en la tubería.",
      "Valvola a globo secondo ISO 10628: la forma a passaggio diritto con un punto pieno al centro; si inserisce nella tubazione.",
      "Robinet à soupape selon l'ISO 10628 : la forme droite avec un point plein au milieu ; s'insère dans la tuyauterie."),
    T("Ventil, Absperrventil, Durchgangsventil, Niederschraubventil, Kugelventil, Armatur, ISO 10628",
      "globe valve, stop valve, screw-down valve, valve, ISO 10628",
      "válvula de globo, válvula de asiento, válvula de cierre, válvula de husillo, válvula, ISO 10628",
      "valvola a globo, valvola a sede, valvola di arresto, valvola a vite, valvola, ISO 10628",
      "robinet à soupape, robinet d'arrêt, robinet à clapet, robinet à vis, soupape, ISO 10628"),
    THROUGH, bowtie() + [circle(5, 5, 1.1, kind="ink")], text="top",
    comment="Absperrventil, Durchgangsform (ISO 10628-2): Durchgangsform mit vollem Punkt Ø 2,2 mm im Teil Ink.\n"
            "Visio: Kugelventil (Globe valve, Fehlübersetzung), Absperrventil, Niederschraubventil (das\n"
            "Absperrventil mit Spindel; mit Handrad: Stellventil, Antrieb Hand, Bauart Ventil).",
))

# ---------------------------------------------------------------- ball valve
add(Sym(
    "Ball valve", "ball_valve", 10, 10,
    T("Kugelhahn", "Ball valve", "Válvula de bola", "Valvola a sfera", "Robinet à boisseau sphérique"),
    T("Kugelhahn nach ISO 10628: die Durchgangsform mit dem Kreis der Kugel in der Mitte; setzt sich in die Leitung.",
      "Ball valve to ISO 10628: the straight-through form with the circle of the ball in the middle; sits in the pipe.",
      "Válvula de bola según ISO 10628: la forma de paso recto con el círculo de la bola en el centro; se inserta en la tubería.",
      "Valvola a sfera secondo ISO 10628: la forma a passaggio diritto con il cerchio della sfera al centro; si inserisce nella tubazione.",
      "Robinet à boisseau sphérique selon l'ISO 10628 : la forme droite avec le cercle de la sphère au milieu ; s'insère dans la tuyauterie."),
    T("Kugelhahn, Hahn, Kugelventil, Armatur, ISO 10628",
      "ball valve, cock, ball cock, valve, ISO 10628",
      "válvula de bola, válvula esférica, llave de bola, grifo, válvula, ISO 10628",
      "valvola a sfera, rubinetto a sfera, sfera, valvola di intercettazione, valvola, ISO 10628",
      "robinet à boisseau sphérique, robinet à bille, vanne à boule, robinet quart de tour, vanne, ISO 10628"),
    THROUGH, bowtie() + [circle(5, 5, 1.8, kind="cover")], text="top",
    comment="Kugelhahn (ISO 10628-2): Durchgangsform mit Kreis Ø 3,6 mm über den Spitzen (Teil Cover, getönt).",
))

# ---------------------------------------------------------------- check valve
add(Sym(
    "Check valve", "check_valve", 10, 10,
    T("Rückschlagarmatur", "Check valve", "Válvula de retención", "Valvola di ritegno", "Clapet anti-retour"),
    T("Rückschlagarmatur nach ISO 10628: die Durchgangsform, das Dreieck auf der Seite des Abflusses voll; durchströmt von links nach rechts; setzt sich in die Leitung.",
      "Check valve to ISO 10628: the straight-through form, the triangle on the outlet side solid; flow from left to right; sits in the pipe.",
      "Válvula de retención según ISO 10628: la forma de paso recto con el triángulo de salida lleno; flujo de izquierda a derecha; se inserta en la tubería.",
      "Valvola di ritegno secondo ISO 10628: la forma a passaggio diritto con il triangolo di uscita pieno; flusso da sinistra a destra; si inserisce nella tubazione.",
      "Clapet anti-retour selon l'ISO 10628 : la forme droite, le triangle côté sortie plein ; écoulement de gauche à droite ; s'insère dans la tuyauterie."),
    T("Rückschlagventil, Rückschlagklappe, Rückflussverhinderer, Rückschlagarmatur, ISO 10628",
      "check valve, non-return valve, backflow preventer, swing check valve, check flap, ISO 10628",
      "válvula de retención, válvula antirretorno, clapeta, válvula de no retorno, ISO 10628",
      "valvola di ritegno, valvola di non ritorno, valvola unidirezionale, clapet, ISO 10628",
      "clapet anti-retour, clapet de non-retour, clapet de retenue, clapet à battant, ISO 10628"),
    THROUGH, [body((0, 2.5), (5, 5), (0, 7.5)), ink((10, 2.5), (5, 5), (10, 7.5))], text="top",
    comment="Rückschlagarmatur allgemein (ISO 10628-2): Durchgangsform, das Dreieck am Ausgang voll (Teil Ink;\n"
            "Deutung, Fließrichtung links nach rechts).",
))

# ---------------------------------------------------------------- control valve with actuator
ACT = Choice(
    "Actuator", T("Antrieb", "Actuator", "Accionamiento", "Attuatore", "Actionneur"),
    T("Der Antrieb über dem Ventil (ISA 5.1)", "The actuator above the valve (ISA 5.1)", "El accionamiento sobre la válvula (ISA 5.1)",
      "L'attuatore sopra la valvola (ISA 5.1)", "L'actionneur au-dessus de la vanne (ISA 5.1)"),
    [T("Membran", "Diaphragm", "Diafragma", "Membrana", "Membrane"),
     T("Elektromotor", "Electric motor", "Motor eléctrico", "Motore elettrico", "Moteur électrique"),
     T("Magnet", "Solenoid", "Solenoide", "Solenoide", "Solénoïde"),
     T("Kolben", "Piston", "Pistón", "Pistone", "Piston"),
     T("Hand", "Manual", "Manual", "Manuale", "Manuel")],
    0,
)
BODY = Choice(
    "Body", T("Bauart", "Body", "Tipo", "Tipo", "Type"),
    T("Die Bauart des Ventils unter dem Antrieb", "The kind of valve under the actuator", "El tipo de válvula bajo el accionamiento",
      "Il tipo di valvola sotto l'attuatore", "Le type de vanne sous l'actionneur"),
    [T("Ventil", "Globe valve", "Válvula de globo", "Valvola a globo", "Robinet à soupape"),
     T("Armatur allgemein", "Valve", "Válvula", "Valvola", "Robinet"),
     T("Kugelhahn", "Ball valve", "Válvula de bola", "Valvola a sfera", "Robinet à boisseau sphérique"),
     T("Klappe", "Butterfly valve", "Válvula de mariposa", "Valvola a farfalla", "Robinet à papillon")],
    1,
)
act = [
    # the stem from the body to the actuator; every actuator reaches the top of the box, where
    # the signal line glues (connection point 3)
    line((5, 5), (5, 15), show="User.Actuator<>4"),
    line((5, 5), (5, 20), show="User.Actuator=4"),
    # diaphragm: a dome over a flat base
    path([("M", 0.5, 15), ("L", 9.5, 15), ("A", 0.5, 15, 5, 20)], kind="body", show="User.Actuator=0"),
    # electric motor: a circle with M
    circle(5, 17.5, 2.5, show="User.Actuator=1"),
    letters("M", 5, 16.5, 2.0, show="User.Actuator=1"),
    # solenoid: a box with S
    rect(2.5, 15, 7.5, 20, show="User.Actuator=2"),
    letters("S", 5, 16.5, 2.0, show="User.Actuator=2"),
    # piston: a box with the piston rod
    rect(2, 15, 8, 20, show="User.Actuator=3"),
    line((2, 17.5), (8, 17.5), show="User.Actuator=3"),
    # manual: a T handle
    line((1.5, 20), (8.5, 20), show="User.Actuator=4"),
    # the body kinds
    circle(5, 5, 1.1, kind="ink", show="User.Body=0"),
    circle(5, 5, 1.8, kind="cover", show="User.Body=2"),
    line((3.6, 3.2), (6.4, 6.8), show="User.Body=3"),
]
add(Sym(
    "Control valve", "control_valve", 10, 20,
    T("Stellventil", "Control valve", "Válvula de control", "Valvola di regolazione", "Vanne de régulation"),
    T("Stellventil mit Antrieb nach ISO 10628 und ISA 5.1: Armatur und Antrieb (Membran, Motor, Magnet, Kolben, Hand); die Wirkungslinie klebt oben am Antrieb; setzt sich in die Leitung.",
      "Control valve with actuator to ISO 10628 and ISA 5.1: valve and actuator (diaphragm, motor, solenoid, piston, manual); the signal line glues to the top of the actuator; sits in the pipe.",
      "Válvula de control con accionamiento según ISO 10628 e ISA 5.1: válvula y accionamiento (diafragma, motor, solenoide, pistón, manual); la línea de señal se pega arriba; se inserta en la tubería.",
      "Valvola di regolazione con attuatore secondo ISO 10628 e ISA 5.1: valvola e attuatore (membrana, motore, solenoide, pistone, manuale); la linea di segnale si incolla in alto; si inserisce nella tubazione.",
      "Vanne de régulation avec actionneur selon l'ISO 10628 et l'ISA 5.1 : vanne et actionneur (membrane, moteur, solénoïde, piston, manuel) ; la ligne de signal se colle en haut ; s'insère dans la tuyauterie."),
    T("Stellventil, Regelventil, Stellglied, Membranantrieb, Motorventil, Magnetventil, gesteuertes Ventil, ISA 5.1",
      "control valve, actuated valve, final control element, diaphragm actuator, motor valve, solenoid valve, powered valve, ISA 5.1",
      "válvula de control, válvula de regulación, actuador, diafragma, válvula motorizada, electroválvula, ISA 5.1",
      "valvola di regolazione, valvola di controllo, attuatore, membrana, valvola motorizzata, elettrovalvola, ISA 5.1",
      "vanne de régulation, vanne de contrôle, actionneur, membrane, vanne motorisée, électrovanne, ISA 5.1"),
    THROUGH + [(5, 20, "U")], bowtie() + act, text="right", choices=[ACT, BODY],
    comment="Stellventil (ISO 10628-2, Antriebe nach ISA 5.1): Armatur im unteren Teil des Kastens 10 x 20 mm,\n"
            "Spindel bis 15 mm, darüber der Antrieb bis an den oberen Rand: Membran (Kuppel), Elektromotor (Kreis\n"
            "mit M), Magnet (Kasten mit S), Kolben, Hand (T-Griff); Bauart Ventil, allgemein, Kugelhahn, Klappe.\n"
            "Verbindungspunkt 3 oben am Antrieb für die Wirkungslinie.  Visio: Gesteuertes Ventil (Regelventil 1-3, Antrieb F/H/M/P/S).",
))

# ---------------------------------------------------------------- safety valve, angle form
SV_FORM = Choice(
    "Form", T("Form", "Form", "Forma", "Forma", "Forme"),
    T("Eckform (Eintritt von unten) oder Durchgangsform (Eintritt von links)", "Angle form (inlet from below) or straight-through form (inlet from the left)",
      "En ángulo (entrada por abajo) o de paso recto (entrada por la izquierda)", "Ad angolo (ingresso dal basso) o a passaggio diritto (ingresso da sinistra)",
      "D'équerre (entrée par le bas) ou droite (entrée par la gauche)"),
    [T("Eckform", "Angle form", "En ángulo", "Ad angolo", "D'équerre"),
     T("Durchgangsform", "Straight-through", "Paso recto", "Passaggio diritto", "Droite")],
    0,
)
add(Sym(
    "Safety valve", "safety_valve", 10, 20,
    T("Sicherheitsventil", "Safety valve", "Válvula de seguridad", "Valvola di sicurezza", "Soupape de sûreté"),
    T("Sicherheitsventil nach ISO 10628 in Eckform (Eintritt von unten, Austritt zur Seite) oder Durchgangsform, die Feder oben; setzt sich in die Leitung.",
      "Safety valve to ISO 10628, angle form (inlet from below, outlet to the side) or straight-through, the spring on top; sits in the pipe.",
      "Válvula de seguridad según ISO 10628 en ángulo (entrada por abajo, salida lateral) o de paso recto, el muelle arriba; se inserta en la tubería.",
      "Valvola di sicurezza secondo ISO 10628 ad angolo (ingresso dal basso, uscita laterale) o a passaggio diritto, la molla in alto; si inserisce nella tubazione.",
      "Soupape de sûreté selon l'ISO 10628 d'équerre (entrée par le bas, sortie latérale) ou droite, le ressort en haut ; s'insère dans la tuyauterie."),
    T("Sicherheitsventil, Überdruckventil, Druckentlastung, Eckventil, Druck (Eckventil), Feder, ISO 10628",
      "safety valve, relief valve, pressure relief, angle valve, spring, ISO 10628",
      "válvula de seguridad, válvula de alivio, sobrepresión, válvula en ángulo, muelle, ISO 10628",
      "valvola di sicurezza, valvola di sfioro, sovrapressione, valvola ad angolo, molla, ISO 10628",
      "soupape de sûreté, soupape de décharge, surpression, vanne d'équerre, ressort, ISO 10628"),
    # the inlet moves with the form: below (angle) or on the left at the body's height (straight)
    [("raw", "IF(User.Form=1,0,Width*0.5)", "IF(User.Form=1,Height*0.25,0)", "IF(User.Form=1,1,0)", "IF(User.Form=1,0,1)"),
     (10, 5, "R")],
    [body((2.5, 0), (7.5, 0), (5, 5), show="User.Form=0"), body((0, 2.5), (5, 5), (0, 7.5), show="User.Form=1"),
     body((10, 2.5), (5, 5), (10, 7.5)),
     line((5, 5), (5, 8), (7, 8.75), (3, 10.25), (7, 11.75), (3, 13.25), (7, 14.75), (3, 16.25), (5, 17), (5, 18))],
    text="left", choices=[SV_FORM],
    comment="Sicherheitsventil (ISO 10628-2): Eckform mit Eintritt unten (Punkt 1) und Austritt rechts (Punkt 2), oder\n"
            "Durchgangsform mit Eintritt links (Punkt 1 folgt per Formel); darüber die Feder als Zickzack.\n"
            "Visio: Druck (Eckventil) = Eckform, Überdruckventil = Durchgangsform.",
))

# ---------------------------------------------------------------- three-way valve
TW_BODY = Choice(
    "Body", T("Bauart", "Body", "Tipo", "Tipo", "Type"),
    T("Die Bauart der Dreiwegearmatur", "The kind of three-way valve", "El tipo de válvula de tres vías",
      "Il tipo di valvola a tre vie", "Le type de robinet trois voies"),
    [T("Armatur allgemein", "Valve", "Válvula", "Valvola", "Robinet"),
     T("Hahn", "Plug valve", "Válvula de macho", "Valvola a maschio", "Robinet à boisseau"),
     T("Ventil", "Globe valve", "Válvula de globo", "Valvola a globo", "Robinet à soupape"),
     T("Kugelhahn", "Ball valve", "Válvula de bola", "Valvola a sfera", "Robinet à boisseau sphérique")],
    0,
)
add(Sym(
    "Three-way valve", "three_way_valve", 10, 10,
    T("Dreiwegearmatur", "Three-way valve", "Válvula de tres vías", "Valvola a tre vie", "Robinet trois voies"),
    T("Dreiwegearmatur nach ISO 10628: drei Dreiecke mit den Spitzen in der Mitte; setzt sich in die Leitung, der dritte Weg unten.",
      "Three-way valve to ISO 10628: three triangles meeting at their tips; sits in the pipe, the third way below.",
      "Válvula de tres vías según ISO 10628: tres triángulos unidos por las puntas; se inserta en la tubería, la tercera vía abajo.",
      "Valvola a tre vie secondo ISO 10628: tre triangoli uniti per le punte; si inserisce nella tubazione, la terza via in basso.",
      "Robinet trois voies selon l'ISO 10628 : trois triangles joints par leurs pointes ; s'insère dans la tuyauterie, la troisième voie en bas."),
    T("Dreiwegeventil, Dreiwegearmatur, Dreiwegehahn, 3-Wege-Kegelventil, Mischventil, Verteilventil, ISO 10628",
      "three-way valve, three-way cock, three-way plug valve, mixing valve, diverting valve, ISO 10628",
      "válvula de tres vías, macho de tres vías, mezcladora, desviadora, ISO 10628",
      "valvola a tre vie, rubinetto a tre vie, miscelatrice, deviatrice, ISO 10628",
      "robinet trois voies, robinet à boisseau trois voies, vanne mélangeuse, vanne de dérivation, ISO 10628"),
    THROUGH + [(5, 0, "D")],
    bowtie() + [body((2.5, 0), (7.5, 0), (5, 5)),
                rect(4, 3, 6, 7, kind="cover", show="User.Body=1"),
                circle(5, 5, 1.1, kind="ink", show="User.Body=2"),
                circle(5, 5, 1.8, kind="cover", show="User.Body=3")],
    text="top", choices=[TW_BODY],
    comment="Dreiwegearmatur (ISO 10628-2): drei Dreiecke, Punkt 3 unten; Bauart allgemein, Hahn (stehendes Küken wie\n"
            "beim Hahn), Ventil (voller Punkt), Kugelhahn (Kreis).  Visio: 3-Wege-Kegelventil (Bauart Hahn),\n"
            "Mischventil (allgemein; Mischen oder Verteilen zeigen die Fließpfeile der Leitungen).",
))

# ---------------------------------------------------------------- butterfly valve
add(Sym(
    "Butterfly valve", "butterfly_valve", 10, 10,
    T("Absperrklappe", "Butterfly valve", "Válvula de mariposa", "Valvola a farfalla", "Robinet à papillon"),
    T("Absperrklappe nach ISO 10628: die Durchgangsform mit der schrägen Scheibe; setzt sich in die Leitung.",
      "Butterfly valve to ISO 10628: the straight-through form with the slanted disc; sits in the pipe.",
      "Válvula de mariposa según ISO 10628: la forma de paso recto con el disco inclinado; se inserta en la tubería.",
      "Valvola a farfalla secondo ISO 10628: la forma a passaggio diritto con il disco inclinato; si inserisce nella tubazione.",
      "Robinet à papillon selon l'ISO 10628 : la forme droite avec le disque incliné ; s'insère dans la tuyauterie."),
    T("Klappe, Absperrklappe, Drosselklappe, Scheibe, Armatur, ISO 10628",
      "butterfly valve, throttle valve, damper, disc, valve, ISO 10628",
      "válvula de mariposa, válvula de estrangulación, válvula de disco, disco, ISO 10628",
      "valvola a farfalla, valvola di strozzamento, farfalla, disco, ISO 10628",
      "robinet à papillon, vanne papillon, papillon, disque, ISO 10628"),
    THROUGH, bowtie() + [line((3.6, 3.2), (6.4, 6.8))], text="top",
    comment="Absperrklappe (ISO 10628-2): Durchgangsform mit schräger Scheibe durch die Mitte (Deutung).\n"
            "Visio: Drosselklappe.",
))

# ---------------------------------------------------------------- flange, reducer
FJ_EL = Choice(
    "Electrical", T("Elektrisch", "Electrical", "Eléctrico", "Elettrico", "Électrique"),
    T("Ohne Angabe, leitend überbrückt oder elektrisch isolierend", "Not stated, electrically bonded or insulating",
      "Sin indicación, puenteado eléctricamente o aislante", "Non indicato, cavallottato elettricamente o isolante",
      "Non indiqué, ponté électriquement ou isolant"),
    [T("Ohne Angabe", "Not stated", "Sin indicación", "Non indicato", "Non indiqué"),
     T("Leitend überbrückt", "Electrically bonded", "Puenteado eléctricamente", "Cavallottato elettricamente", "Ponté électriquement"),
     T("Isolierend", "Insulating", "Aislante", "Isolante", "Isolant")],
    0,
)
add(Sym(
    "Flanged joint", "flanged_joint", 10, 10,
    T("Flanschverbindung", "Flanged joint", "Unión con bridas", "Giunzione flangiata", "Raccord à brides"),
    T("Flanschverbindung nach ISO 10628: zwei kurze Striche quer zur Leitung; setzt sich in die Leitung.",
      "Flanged joint to ISO 10628: two short strokes across the pipe; sits in the pipe.",
      "Unión con bridas según ISO 10628: dos trazos cortos transversales a la tubería; se inserta en la tubería.",
      "Giunzione flangiata secondo ISO 10628: due brevi tratti trasversali alla tubazione; si inserisce nella tubazione.",
      "Raccord à brides selon l'ISO 10628 : deux traits courts en travers de la tuyauterie ; s'insère dans la tuyauterie."),
    T("Flansch, Flanschverbindung, Geflanscht, Rohrverbindung, leitend verbunden, elektrisch isoliert, Isolierflansch, ISO 10628",
      "flange, flanged joint, flanged/bolted, pipe joint, electrically bonded, electrically insulated, insulating flange, ISO 10628",
      "brida, unión con bridas, unión de tubería, puente eléctrico, brida aislante, ISO 10628",
      "flangia, giunzione flangiata, giunzione di tubi, cavallotto elettrico, flangia isolante, ISO 10628",
      "bride, raccord à brides, raccord de tuyauterie, pontage électrique, bride isolante, ISO 10628"),
    THROUGH, [line((0, 5), (4, 5)), line((4, 2.5), (4, 7.5)), line((6, 2.5), (6, 7.5)), line((6, 5), (10, 5)),
              # bonded: a strap over the flanges, fixed to the pipe on both sides
              path([("M", 1.5, 5), ("A", 8.5, 5, 5, 9.5)], show="User.Electrical=1"),
              circle(1.5, 5, 0.5, kind="ink", show="User.Electrical=1"), circle(8.5, 5, 0.5, kind="ink", show="User.Electrical=1"),
              # insulating: the insulating gasket between the flanges, tinted
              rect(4, 3.5, 6, 6.5, show="User.Electrical=2")],
    text="top", choices=[FJ_EL],
    comment="Flanschverbindung (ISO 10628-2): zwei Striche 5 mm quer zur Leitung, 2 mm Abstand, die Leitung\n"
            "läuft bis zu ihnen.  Elektrisch (Deutung): leitend überbrückt mit einem Bogen über die Flansche, an\n"
            "beiden Seiten mit einem Punkt an der Leitung; isolierend mit der getönten Dichtung zwischen den\n"
            "Flanschen.  Visio: Geflanscht/Verschraubt, Leitend verbunden, Elektrisch isoliert.",
))

add(Sym(
    "Reducer", "reducer", 10, 10,
    T("Reduzierstück", "Reducer", "Reducción", "Riduzione", "Réduction"),
    T("Reduzierstück nach ISO 10628: ein Trapez von der großen zur kleinen Nennweite; setzt sich in die Leitung.",
      "Reducer to ISO 10628: a trapezium from the larger to the smaller size; sits in the pipe.",
      "Reducción según ISO 10628: un trapecio del diámetro mayor al menor; se inserta en la tubería.",
      "Riduzione secondo ISO 10628: un trapezio dal diametro maggiore al minore; si inserisce nella tubazione.",
      "Réduction selon l'ISO 10628 : un trapèze du grand au petit diamètre ; s'insère dans la tuyauterie."),
    T("Reduzierung, Reduzierstück, Übergang, Nennweite, ISO 10628",
      "reducer, reduction, taper, line size, ISO 10628",
      "reducción, reductor, reducción concéntrica, cambio de diámetro, ISO 10628",
      "riduzione, riduttore, riduzione concentrica, cambio di diametro, ISO 10628",
      "réduction, réducteur, cône, diamètre, ISO 10628"),
    THROUGH, [body((2.5, 2.5), (7.5, 3.75), (7.5, 6.25), (2.5, 7.5)), line((0, 5), (2.5, 5)), line((7.5, 5), (10, 5))], text="top",
    comment="Reduzierstück (ISO 10628-2): Trapez 5 mm lang, 5 auf 2,5 mm.  Visio: Reduzierstück.",
))

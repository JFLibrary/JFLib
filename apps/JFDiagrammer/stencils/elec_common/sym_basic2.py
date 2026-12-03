# sym_basic2.py -- (JD30) more symbols of "Grundlegende Elemente (Elektro)" (stencils/elec_basic,
# SH-061) for make_electrical.py: earth and frame, crystal, circuit breaker, generic component,
# batteries, signal qualifiers, controlled sources, generator, attenuator, delay element, half
# winding and cores.  IEC 60617 in its DIN EN form (F14), drawn anew.  Coordinates in mm inside the
# box (x right, y up); boxes multiples of 10 mm, terminals on the 5 mm grid.
#
# Letters that belong to a symbol (G of a generator, dB, Delta t) are drawn as lines here, so that
# the shape's text stays free for the designation (G1, 10 dB ...).

import math

from make_electrical import (T, Sym, Choice, line, rect, circle, body, ink, arrow, plus, humps, path)

SYMBOLS = []


def add(s):
    SYMBOLS.append(s)
    return s


# leads of a two-terminal symbol on the line y of a box w wide, from the edges to x0 and x1
def leads(x0, x1, y=5, w=20, show=None):
    return [line((0, y), (x0, y), show=show), line((x1, y), (w, y), show=show)]


TWO = [(0, 5, "L"), (20, 5, "R")]


def r2(v):
    return round(v, 3)


def sine(x0, x1, y, amp, periods, show=None, steps_per_period=24):
    """a sine line from (x0, y) to (x1, y), `periods` full waves, first half up"""
    n = int(round(periods * steps_per_period))
    pts = [(r2(x0 + (x1 - x0) * k / n), r2(y + amp * math.sin(2 * math.pi * periods * k / n))) for k in range(n + 1)]
    return line(*pts, show=show)


def ac_sign(cx, cy, half=1.8, h=1.3, show=None):
    """the sign of alternating current (two arcs) centred on (cx, cy), as in the AC source"""
    return path([("M", cx - half, cy), ("A", cx, cy, cx - half / 2, cy + h), ("A", cx + half, cy, cx + half / 2, cy - h)], show=show)


# ---------------------------------------------------------------- letters drawn as lines

def glyph_g(cx, cy, r=1.7, show=None):
    """a capital G around (cx, cy)"""
    a = math.radians(40)
    sx, sy = cx + r * math.cos(a), cy + r * math.sin(a)
    ex, ey = cx + r * math.cos(-a), cy + r * math.sin(-a)
    return [path([("M", r2(sx), r2(sy)), ("A", r2(ex), r2(ey), cx - r, cy)], show=show),
            line((r2(ex), r2(ey)), (r2(ex), cy - 0.1), (cx + 0.1, cy - 0.1), show=show)]


def glyph_d(x, y0, y1, r, show=None):
    """a small d: the bowl left of the stem x, the stem from y0 to y1"""
    return [circle(r2(x - r), r2(y0 + r), r, kind="line", show=show), line((x, y0), (x, y1), show=show)]


def glyph_b(x, y0, y1, w, show=None):
    """a capital B: the stem x from y0 to y1, two bowls w wide"""
    ym = (y0 + y1) / 2
    ru, rl = (y1 - ym) / 2, (ym - y0) / 2
    xu, xl = x + w - ru - 0.15, x + w - rl
    return [line((x, y0), (x, y1), show=show),
            path([("M", x, y1), ("L", r2(xu), y1), ("A", r2(xu), r2(ym), r2(xu + ru), r2(ym + ru)), ("L", x, r2(ym))], show=show),
            path([("M", x, r2(ym)), ("L", r2(xl), r2(ym)), ("A", r2(xl), y0, r2(xl + rl), r2(y0 + rl)), ("L", x, y0)], show=show)]


def glyph_delta_t(x, y0, y1, gap=1.4, show=None):
    """Delta t: a triangle from x and a small t `gap` after it, from y0 to y1"""
    w = (y1 - y0) * 0.9
    tx = x + w + gap
    return [line((x, y0), (x + w, y0), (x + w / 2, y1), (x, y0), show=show),
            path([("M", tx, y1), ("L", tx, y0 + 0.6), ("A", tx + 0.6, y0, tx + 0.18, y0 + 0.18)], show=show),
            line((tx - 0.6, y1 - 1.1), (tx + 0.7, y1 - 1.1), show=show)]


# ---------------------------------------------------------------- equipotentiality, frame (IEC 60617-2, earth and frame)
add(Sym(
    "Equipotentiality", "equipotentiality", 10, 10,
    T("Potentialausgleich", "Equipotentiality", "Equipotencialidad", "Equipotenzialità", "Équipotentialité"),
    T("Potentialausgleich (Äquipotentialität) nach IEC 60617: Anschluss oben, darunter ein Dreieck mit der Spitze nach unten.",
      "Equipotentiality (equipotential bonding) to IEC 60617: terminal at the top, below it a triangle pointing down.",
      "Equipotencialidad (conexión equipotencial) según IEC 60617: terminal arriba, debajo un triángulo con la punta hacia abajo.",
      "Equipotenzialità (collegamento equipotenziale) secondo IEC 60617: terminale in alto, sotto un triangolo con la punta in basso.",
      "Équipotentialité (liaison équipotentielle) selon la CEI 60617 : borne en haut, en dessous un triangle pointe en bas."),
    T("Potentialausgleich, Äquipotentialität, Äquipotenz, Potentialausgleichsschiene, PA, Schutzpotentialausgleich, IEC 60617",
      "equipotentiality, equipotential bonding, bonding, bonding bar, potential equalization, IEC 60617",
      "equipotencialidad, conexión equipotencial, unión equipotencial, barra equipotencial, IEC 60617",
      "equipotenzialità, collegamento equipotenziale, nodo equipotenziale, barra equipotenziale, IEC 60617",
      "équipotentialité, liaison équipotentielle, barrette d'équipotentialité, équipotentielle, CEI 60617"),
    [(5, 10, "U")],
    [line((5, 10), (5, 5)), body((1.5, 5), (8.5, 5), (5, 1))],
    text="right",
    comment="Potentialausgleich, Äquipotentialität (IEC 60617-2, Abschnitt Erde und Masse): Anschluss oben, darunter\n"
            "ein Dreieck 7 x 4 mm mit der Spitze nach unten.  Visios Name „Äquipotenz“ als Stichwort.",
))

add(Sym(
    "Chassis", "chassis", 10, 10,
    T("Masse, Gehäuse", "Frame, chassis", "Masa, chasis", "Massa, telaio", "Masse, châssis"),
    T("Masse (Gehäuse, Rahmen) nach IEC 60617: Anschluss oben, ein Strich mit drei schrägen Strichen darunter.",
      "Frame or chassis to IEC 60617: terminal at the top, a bar with three slanted strokes below it.",
      "Masa (chasis, bastidor) según IEC 60617: terminal arriba, una barra con tres trazos oblicuos debajo.",
      "Massa (telaio, carcassa) secondo IEC 60617: terminale in alto, una barra con tre tratti obliqui sotto.",
      "Masse (châssis, bâti) selon la CEI 60617 : borne en haut, une barre avec trois traits obliques en dessous."),
    T("Masse, Gehäuse, Gehäusemasse, Chassis, Rahmen, Bezugspotential, IEC 60617",
      "frame, chassis, chassis ground, frame earth, enclosure, reference potential, IEC 60617",
      "masa, chasis, bastidor, carcasa, potencial de referencia, IEC 60617",
      "massa, telaio, carcassa, chassis, potenziale di riferimento, IEC 60617",
      "masse, châssis, bâti, carcasse, potentiel de référence, CEI 60617"),
    [(5, 10, "U")],
    [line((5, 10), (5, 5)), line((2, 5), (8, 5)),
     line((2, 5), (0.5, 2.5)), line((5, 5), (3.5, 2.5)), line((8, 5), (6.5, 2.5))],
    text="right",
    comment="Masse, Gehäuse (IEC 60617-2, Abschnitt Erde und Masse): Anschluss oben, ein Strich 6 mm, von seinen\n"
            "Enden und seiner Mitte drei schräge Striche nach links unten.  Visios „Alternativsymbol“ entfällt.",
))

# ---------------------------------------------------------------- crystal (IEC 60617-4)
ELECTRODES = Choice(
    "Electrodes", T("Elektroden", "Electrodes", "Electrodos", "Elettrodi", "Électrodes"),
    T("Zwei Elektroden, drei oder vier (zwei Paare)", "Two electrodes, three or four (two pairs)", "Dos electrodos, tres o cuatro (dos pares)",
      "Due elettrodi, tre o quattro (due coppie)", "Deux électrodes, trois ou quatre (deux paires)"),
    [T("2 Elektroden", "2 electrodes", "2 electrodos", "2 elettrodi", "2 électrodes"),
     T("3 Elektroden", "3 electrodes", "3 electrodos", "3 elettrodi", "3 électrodes"),
     T("4 Elektroden (2 Paare)", "4 electrodes (2 pairs)", "4 electrodos (2 pares)", "4 elettrodi (2 coppie)", "4 électrodes (2 paires)")])
add(Sym(
    "Crystal", "crystal", 20, 10,
    T("Schwingquarz", "Crystal", "Cristal piezoeléctrico", "Cristallo piezoelettrico", "Quartz piézoélectrique"),
    T("Piezoelektrischer Kristall (Schwingquarz) nach IEC 60617: ein Rechteck zwischen zwei Elektroden; auch mit drei oder vier Elektroden.",
      "Piezoelectric crystal to IEC 60617: a rectangle between two electrodes; also with three or four electrodes.",
      "Cristal piezoeléctrico según IEC 60617: un rectángulo entre dos electrodos; también con tres o cuatro electrodos.",
      "Cristallo piezoelettrico secondo IEC 60617: un rettangolo tra due elettrodi; anche con tre o quattro elettrodi.",
      "Quartz piézoélectrique selon la CEI 60617 : un rectangle entre deux électrodes ; aussi avec trois ou quatre électrodes."),
    T("Schwingquarz, Quarz, Kristall, piezoelektrisch, Resonator, Quarzoszillator, Takt, IEC 60617",
      "crystal, quartz, piezoelectric crystal, resonator, crystal oscillator, clock, IEC 60617",
      "cristal, cuarzo, cristal piezoeléctrico, resonador, oscilador, reloj, IEC 60617",
      "cristallo, quarzo, cristallo piezoelettrico, risonatore, oscillatore, clock, IEC 60617",
      "quartz, cristal, quartz piézoélectrique, résonateur, oscillateur, horloge, CEI 60617"),
    TWO + [("raw", "IF(User.Electrodes>=1,Width*0.5,0)", "IF(User.Electrodes>=1,0,Height*0.5)", "IF(User.Electrodes>=1,0,1)", "IF(User.Electrodes>=1,1,0)"),
           ("raw", "IF(User.Electrodes=2,Width*0.5,Width)", "IF(User.Electrodes=2,Height,Height*0.5)", "IF(User.Electrodes=2,0,-1)", "IF(User.Electrodes=2,-1,0)")],
    [rect(8.5, 2.5, 11.5, 7.5), leads(7.5, 12.5),
     line((7.5, 1.5), (7.5, 8.5)), line((12.5, 1.5), (12.5, 8.5)),
     line((8.5, 1.5), (11.5, 1.5), show="User.Electrodes>=1"), line((10, 1.5), (10, 0), show="User.Electrodes>=1"),
     line((8.5, 8.5), (11.5, 8.5), show="User.Electrodes=2"), line((10, 8.5), (10, 10), show="User.Electrodes=2")],
    choices=[ELECTRODES],
    comment="Schwingquarz, piezoelektrischer Kristall mit zwei Elektroden (IEC 60617-4): Rechteck 3 x 5 mm zwischen zwei\n"
            "Platten 7 mm.  Elektroden im Kontextmenü: drei (dritte Elektrode unten, Anschluss unten) oder vier, zwei Paare\n"
            "(dazu eine oben, Anschluss oben); die Verbindungspunkte 3 und 4 sitzen sonst auf den Anschlüssen\n"
            "links und rechts.  Unsicher: die Lage der dritten und vierten Elektrode (hier unter und über dem\n"
            "Kristall) nach der Normzeichnung.",
))

# ---------------------------------------------------------------- circuit breaker (IEC 60617-7)
add(Sym(
    "Circuit breaker", "circuit_breaker", 20, 10,
    T("Leistungsschalter", "Circuit breaker", "Interruptor automático", "Interruttore automatico", "Disjoncteur"),
    T("Leistungsschalter (auch Leitungsschutzschalter) nach IEC 60617: ein Schließer mit einem Kreuz am festen Kontakt.",
      "Circuit breaker to IEC 60617: a make contact with a cross at the fixed contact.",
      "Interruptor automático según IEC 60617: un contacto de cierre con una cruz en el contacto fijo.",
      "Interruttore automatico secondo IEC 60617: un contatto di chiusura con una croce sul contatto fisso.",
      "Disjoncteur selon la CEI 60617 : un contact à fermeture avec une croix sur le contact fixe."),
    T("Leistungsschalter, Leitungsschutzschalter, Sicherungsautomat, LS-Schalter, Schutzschalter, Schaltkreisunterbrecher, IEC 60617",
      "circuit breaker, miniature circuit breaker, MCB, breaker, overcurrent protection, IEC 60617",
      "interruptor automático, disyuntor, magnetotérmico, protección contra sobrecorriente, IEC 60617",
      "interruttore automatico, magnetotermico, interruttore di potenza, protezione da sovracorrente, IEC 60617",
      "disjoncteur, disjoncteur divisionnaire, disjoncteur magnétothermique, interrupteur automatique, protection contre les surintensités, CEI 60617"),
    TWO,
    [line((0, 5), (6, 5)), line((6, 5), (14.5, 9)), line((14, 5), (20, 5)),
     line((13, 4), (15, 6)), line((13, 6), (15, 4))],
    comment="Leistungsschalter (IEC 60617-7): Schließer waagrecht, das Schaltstück von links unter 25 Grad, am Ende des\n"
            "festen Kontakts das Kreuz (Leistungsschalterfunktion).  Visios Name „Schaltkreisunterbrecher“ und\n"
            "„Leitungsschutzschalter“ als Stichwort.",
))

# ---------------------------------------------------------------- generic component (IEC 60617-2, object)
FORM = Choice(
    "Form", T("Form", "Shape", "Forma", "Forma", "Forme"),
    T("Rechteck oder Kreis", "Rectangle or circle", "Rectángulo o círculo", "Rettangolo o cerchio", "Rectangle ou cercle"),
    [T("Rechteck", "Rectangle", "Rectángulo", "Rettangolo", "Rectangle"),
     T("Kreis", "Circle", "Círculo", "Cerchio", "Cercle")])
add(Sym(
    "Generic component", "generic_component", 20, 10,
    T("Bauteil, allgemein", "Generic component", "Componente genérico", "Componente generico", "Composant générique"),
    T("Bauteil allgemein (Objekt) nach IEC 60617: ein Rechteck oder ein Kreis, der Text (Kennbuchstabe) steht darin.",
      "Generic component (object) to IEC 60617: a rectangle or a circle with the text (a letter code) inside.",
      "Componente genérico (objeto) según IEC 60617: un rectángulo o un círculo con el texto (letra de código) dentro.",
      "Componente generico (oggetto) secondo IEC 60617: un rettangolo o un cerchio con il testo (lettera di codice) all'interno.",
      "Composant générique (objet) selon la CEI 60617 : un rectangle ou un cercle avec le texte (lettre repère) à l'intérieur."),
    T("Bauteil, Bauelement, allgemein, Objekt, Komponente, Kennbuchstabe, Allgemeine Komponente, IEC 60617",
      "component, generic, general, object, device, letter code, IEC 60617",
      "componente, genérico, general, objeto, dispositivo, letra de código, IEC 60617",
      "componente, generico, generale, oggetto, dispositivo, lettera di codice, IEC 60617",
      "composant, générique, général, objet, appareil, lettre repère, CEI 60617"),
    TWO,
    [rect(5, 1, 15, 9, show="User.Form=0"), leads(5, 15, show="User.Form=0"),
     circle(10, 5, 4, show="User.Form=1"), leads(6, 14, show="User.Form=1")],
    text=(10, 5), choices=[FORM],
    comment="Bauteil allgemein, Objekt (IEC 60617-2, Grundsymbol Objekt): Rechteck 10 x 8 mm oder (Form im\n"
            "Kontextmenü) Kreis 8 mm; der Text steht mittig darin (Kennbuchstabe wie Z, A1), der gelbe\n"
            "Steuerpunkt verschiebt ihn.  Visios Name „Allgem. Komponente“.",
))

# ---------------------------------------------------------------- batteries (IEC 60617-6)
POL = Choice("Polarity", T("Polarität", "Polarity", "Polaridad", "Polarità", "Polarité"),
             T("Pluszeichen am positiven Pol", "Plus sign at the positive pole", "Signo más en el polo positivo",
               "Segno più sul polo positivo", "Signe plus au pôle positif"),
             None, 1, T("Polarität anzeigen", "Show polarity", "Mostrar polaridad", "Mostra polarità", "Afficher la polarité"))


def cell(x, show=None):
    """a cell: the long plate at x (8 mm), the short thick plate 1.6 mm right of it"""
    return [line((x, 1), (x, 9), show=show), ink((x + 1.6, 3), (x + 2.4, 3), (x + 2.4, 7), (x + 1.6, 7), show=show)]


def dashes(x0, x1, y=5, dash=1.2, gap=0.8):
    out = []
    x = x0
    while x < x1 - 1e-9:
        out.append(line((r2(x), y), (r2(min(x + dash, x1)), y)))
        x += dash + gap
    return out


add(Sym(
    "Battery", "battery", 20, 10,
    T("Batterie", "Battery", "Batería", "Batteria", "Batterie"),
    T("Batterie (Zelle) nach IEC 60617: lange Platte positiv mit Pluszeichen, kurze dicke Platte negativ.",
      "Battery (cell) to IEC 60617: long plate positive with the plus sign, short thick plate negative.",
      "Batería (célula) según IEC 60617: placa larga positiva con el signo más, placa corta y gruesa negativa.",
      "Batteria (cella) secondo IEC 60617: armatura lunga positiva con il segno più, corta e spessa negativa.",
      "Batterie (élément) selon la CEI 60617 : plaque longue positive avec le signe plus, plaque courte et épaisse négative."),
    T("Batterie, Akku, Akkumulator, Zelle, Primärzelle, Polarität, Gleichspannung, IEC 60617",
      "battery, accumulator, cell, primary cell, polarity, DC, IEC 60617",
      "batería, pila, acumulador, célula, polaridad, corriente continua, IEC 60617",
      "batteria, pila, accumulatore, cella, polarità, corrente continua, IEC 60617",
      "batterie, pile, accumulateur, élément, polarité, courant continu, CEI 60617"),
    TWO,
    [line((0, 5), (9, 5)), cell(9), line((11.4, 5), (20, 5)), plus(6.5, 8, 0.9, show="User.Polarity=1")],
    choices=[POL],
    comment="Batterie (IEC 60617-6, Zelle wie der Akkumulator): lange dünne Platte (positiv), kurze dicke Platte\n"
            "(negativ, im Teil Ink); das Pluszeichen ist hier von Anfang an da (Polarität im Kontextmenü).",
))

add(Sym(
    "Multicell battery", "multicell_battery", 20, 10,
    T("Batterie aus mehreren Zellen", "Multicell battery", "Batería de varios elementos", "Batteria a più celle", "Batterie de plusieurs éléments"),
    T("Batterie aus mehreren Zellen nach IEC 60617: zwei Zellen, dazwischen eine gestrichelte Linie für die weiteren.",
      "Multicell battery to IEC 60617: two cells with a dashed line between them for the others.",
      "Batería de varios elementos según IEC 60617: dos células con una línea discontinua entre ellas para las demás.",
      "Batteria a più celle secondo IEC 60617: due celle con una linea tratteggiata tra di esse per le altre.",
      "Batterie de plusieurs éléments selon la CEI 60617 : deux éléments reliés par un trait interrompu pour les autres."),
    T("Batterie, mehrzellig, Zellen, Akku, Akkupack, Reihenschaltung, Mehrzellenakku, IEC 60617",
      "battery, multicell, cells, battery pack, series, accumulator, IEC 60617",
      "batería, varios elementos, células, paquete de baterías, serie, acumulador, IEC 60617",
      "batteria, più celle, celle, pacco batteria, serie, accumulatore, IEC 60617",
      "batterie, plusieurs éléments, éléments, pack de batteries, série, accumulateur, CEI 60617"),
    TWO,
    [line((0, 5), (4, 5)), cell(4), dashes(6.4, 13.6), cell(13.6), line((16, 5), (20, 5)),
     plus(1.75, 8, 0.9, show="User.Polarity=1")],
    choices=[POL],
    comment="Batterie aus mehreren Zellen (IEC 60617-6): zwei Zellen, dazwischen gestrichelt (Strich 1,2, Lücke\n"
            "0,8 mm) die weiteren; Pluszeichen am positiven Pol (Polarität im Kontextmenü).  Visios Name\n"
            "„Mehrzellenakku“.",
))

TAPADJ = Choice("TapAdjustable", T("Einstellbarer Abgriff", "Adjustable tap", "Toma ajustable", "Presa regolabile", "Prise réglable"),
                T("Der Abgriff als verschiebbarer Kontakt (Pfeil)", "The tap as a sliding contact (arrow)", "La toma como contacto deslizante (flecha)",
                  "La presa come contatto strisciante (freccia)", "La prise comme contact glissant (flèche)"),
                None, 0, T("Abgriff einstellbar", "Adjustable tap", "Toma ajustable", "Presa regolabile", "Prise réglable"))
add(Sym(
    "Multicell battery with tap", "multicell_battery_tap", 20, 10,
    T("Batterie mit Anzapfung", "Multicell battery with tap", "Batería con toma intermedia", "Batteria con presa intermedia", "Batterie avec prise intermédiaire"),
    T("Batterie aus mehreren Zellen mit Anzapfung nach IEC 60617: der Abgriff zwischen den Zellen als Anschluss oben; auch einstellbar.",
      "Multicell battery with a tap to IEC 60617: the tap between the cells as a terminal at the top; also adjustable.",
      "Batería de varios elementos con toma según IEC 60617: la toma entre las células como terminal arriba; también ajustable.",
      "Batteria a più celle con presa secondo IEC 60617: la presa tra le celle come terminale in alto; anche regolabile.",
      "Batterie de plusieurs éléments avec prise selon la CEI 60617 : la prise entre les éléments comme borne en haut ; aussi réglable."),
    T("Batterie, Anzapfung, Abgriff, Zwischenabgriff, mehrzellig, Zellenschalter, Mehrzellenakku mit Abgriffen, IEC 60617",
      "battery, tap, tapped battery, intermediate tap, multicell, cell switch, IEC 60617",
      "batería, toma, toma intermedia, varios elementos, conmutador de elementos, IEC 60617",
      "batteria, presa, presa intermedia, più celle, commutatore di celle, IEC 60617",
      "batterie, prise, prise intermédiaire, plusieurs éléments, réducteur d'éléments, CEI 60617"),
    TWO + [(10, 10, "U")],
    [line((0, 5), (3, 5)), cell(3), dashes(5.4, 8.2), line((9, 5), (11, 5)), dashes(11.8, 14.6), cell(14.6), line((17, 5), (20, 5)),
     line((10, 10), (10, 5), show="User.TapAdjustable=0"), arrow((10, 10), (10, 5), show="User.TapAdjustable=1"),
     plus(1.25, 8, 0.9, show="User.Polarity=1")],
    choices=[POL, TAPADJ],
    comment="Batterie mit Anzapfung (IEC 60617-6, Batterie; der Abgriff als Leitung zwischen den Zellen): zwei\n"
            "Zellen, gestrichelt die weiteren, in der Mitte der Abgriff nach oben zum dritten Anschluss.  Im\n"
            "Kontextmenü Polarität und „Abgriff einstellbar“ (Pfeil zum Zellenstrang wie der Schleifer des\n"
            "Potentiometers).  Visios Name „Mehrzellenakku mit Abgriffen“.",
))

# ---------------------------------------------------------------- signal qualifiers (IEC 60617-2, kinds of pulses)
# qualifiers: they stand beside or inside other symbols (a generator, a block) and have no terminals;
# 10 x 10 mm, the figure in the middle 8 x 4 mm, small enough to sit in a 10 x 8 mm rectangle
DIRECTION = Choice(
    "Direction", T("Richtung", "Direction", "Sentido", "Verso", "Sens"),
    T("Positiv (nach oben) oder negativ (nach unten)", "Positive-going or negative-going", "Positivo (hacia arriba) o negativo (hacia abajo)",
      "Positivo (verso l'alto) o negativo (verso il basso)", "Positif (vers le haut) ou négatif (vers le bas)"),
    [T("Positiv", "Positive", "Positivo", "Positivo", "Positif"),
     T("Negativ", "Negative", "Negativo", "Negativo", "Négatif")])

add(Sym(
    "Alternating pulse", "alternating_pulse", 10, 10,
    T("Wechselstromimpuls", "Pulse of alternating current", "Impulso de corriente alterna", "Impulso di corrente alternata", "Impulsion de courant alternatif"),
    T("Kennzeichen Wechselstromimpuls nach IEC 60617: ein kurzer Sinuszug zwischen zwei Grundlinien.",
      "Qualifier pulse of alternating current to IEC 60617: a short sine wave between two base lines.",
      "Distintivo impulso de corriente alterna según IEC 60617: una breve onda senoidal entre dos líneas de base.",
      "Segno distintivo impulso di corrente alternata secondo IEC 60617: una breve sinusoide tra due linee di base.",
      "Signe distinctif impulsion de courant alternatif selon la CEI 60617 : une courte sinusoïde entre deux lignes de base."),
    T("Wechselstromimpuls, Wechselimpuls, Impuls, Burst, Sinus, Kennzeichen, Signal, IEC 60617",
      "pulse of alternating current, alternating pulse, burst, pulse, sine, qualifier, signal, IEC 60617",
      "impulso de corriente alterna, impulso alterno, ráfaga, seno, distintivo, señal, IEC 60617",
      "impulso di corrente alternata, impulso alternato, burst, sinusoide, segno distintivo, segnale, IEC 60617",
      "impulsion de courant alternatif, impulsion alternée, salve, sinus, signe distinctif, signal, CEI 60617"),
    [],
    [line((1, 5), (2.5, 5)), sine(2.5, 7.5, 5, 2, 2), line((7.5, 5), (9, 5))],
    comment="Wechselstromimpuls (IEC 60617-2, Impulsarten): Kennzeichen, ein Sinuszug von zwei Perioden zwischen\n"
            "zwei Grundlinien; ohne Anschlüsse (Visio hat zwei), es steht in oder neben einem anderen Symbol.\n"
            "Visios Name „Wechselimpuls“ als Stichwort.  Unsicher: ob die Normzeichnung die Hüllkurve zeigt.",
))

add(Sym(
    "Pulse", "pulse", 10, 10,
    T("Impuls", "Pulse", "Impulso", "Impulso", "Impulsion"),
    T("Kennzeichen Impuls nach IEC 60617: ein Rechteckimpuls, positiv (nach oben) oder negativ.",
      "Qualifier pulse to IEC 60617: a rectangular pulse, positive-going or negative-going.",
      "Distintivo impulso según IEC 60617: un impulso rectangular, positivo o negativo.",
      "Segno distintivo impulso secondo IEC 60617: un impulso rettangolare, positivo o negativo.",
      "Signe distinctif impulsion selon la CEI 60617 : une impulsion rectangulaire, positive ou négative."),
    T("Impuls, Rechteckimpuls, positiv, negativ, Kennzeichen, Signal, IEC 60617",
      "pulse, rectangular pulse, positive-going, negative-going, qualifier, signal, IEC 60617",
      "impulso, impulso rectangular, positivo, negativo, distintivo, señal, IEC 60617",
      "impulso, impulso rettangolare, positivo, negativo, segno distintivo, segnale, IEC 60617",
      "impulsion, impulsion rectangulaire, positive, négative, signe distinctif, signal, CEI 60617"),
    [],
    [line((1, 3), (3.5, 3), (3.5, 7), (6.5, 7), (6.5, 3), (9, 3), show="User.Direction=0"),
     line((1, 7), (3.5, 7), (3.5, 3), (6.5, 3), (6.5, 7), (9, 7), show="User.Direction=1")],
    choices=[DIRECTION],
    comment="Impuls (IEC 60617-2, Impulsarten): Kennzeichen, ein Rechteckimpuls 3 x 4 mm, positiv oder (Richtung im\n"
            "Kontextmenü) negativ; ohne Anschlüsse (Visio hat zwei).",
))

add(Sym(
    "Step function", "step_function", 10, 10,
    T("Sprungfunktion", "Step function", "Función escalón", "Funzione a gradino", "Fonction échelon"),
    T("Kennzeichen Sprungfunktion nach IEC 60617: eine Stufe nach oben (positiv) oder nach unten (negativ).",
      "Qualifier step function to IEC 60617: a step upwards (positive-going) or downwards (negative-going).",
      "Distintivo función escalón según IEC 60617: un escalón hacia arriba (positivo) o hacia abajo (negativo).",
      "Segno distintivo funzione a gradino secondo IEC 60617: un gradino verso l'alto (positivo) o verso il basso (negativo).",
      "Signe distinctif fonction échelon selon la CEI 60617 : une marche vers le haut (positive) ou vers le bas (négative)."),
    T("Sprungfunktion, Sprung, Stufe, Flanke, positiv, negativ, Kennzeichen, IEC 60617",
      "step function, step, edge, positive-going, negative-going, qualifier, IEC 60617",
      "función escalón, escalón, flanco, positivo, negativo, distintivo, IEC 60617",
      "funzione a gradino, gradino, fronte, positivo, negativo, segno distintivo, IEC 60617",
      "fonction échelon, échelon, front, positif, négatif, signe distinctif, CEI 60617"),
    [],
    [line((1, 3), (5, 3), (5, 7), (9, 7), show="User.Direction=0"),
     line((1, 7), (5, 7), (5, 3), (9, 3), show="User.Direction=1")],
    choices=[DIRECTION],
    comment="Sprungfunktion (IEC 60617-2, Impulsarten): Kennzeichen, eine Stufe 4 mm nach oben oder (Richtung im\n"
            "Kontextmenü) nach unten; ohne Anschlüsse (Visio hat drei).",
))

add(Sym(
    "Sawtooth", "sawtooth", 10, 10,
    T("Sägezahn", "Sawtooth", "Diente de sierra", "Dente di sega", "Dent de scie"),
    T("Kennzeichen Sägezahn nach IEC 60617: drei Zähne, langsam steigend, senkrecht fallend.",
      "Qualifier sawtooth to IEC 60617: three teeth, rising slowly and falling vertically.",
      "Distintivo diente de sierra según IEC 60617: tres dientes que suben lentamente y caen en vertical.",
      "Segno distintivo dente di sega secondo IEC 60617: tre denti che salgono lentamente e scendono in verticale.",
      "Signe distinctif dent de scie selon la CEI 60617 : trois dents, montant lentement et retombant verticalement."),
    T("Sägezahn, Sägezahnspannung, Kippschwingung, Rampe, Kennzeichen, Signal, IEC 60617",
      "sawtooth, saw tooth, ramp, sweep, qualifier, signal, IEC 60617",
      "diente de sierra, rampa, barrido, distintivo, señal, IEC 60617",
      "dente di sega, rampa, scansione, segno distintivo, segnale, IEC 60617",
      "dent de scie, rampe, balayage, signe distinctif, signal, CEI 60617"),
    [],
    [line((1.25, 3), (3.75, 7), (3.75, 3), (6.25, 7), (6.25, 3), (8.75, 7), (8.75, 3))],
    comment="Sägezahn (IEC 60617-2, Impulsarten): Kennzeichen, drei Zähne 2,5 x 4 mm; ohne Anschlüsse (Visio hat\n"
            "drei).",
))

# ---------------------------------------------------------------- controlled sources
# IEC 60617 has the ideal sources (02-16-01, -02) but no controlled source; the diamond is the form
# of circuit theory (textbooks, simulators): an arrow for a current source, the plus sign for a
# voltage source as in the DC source; what controls it (beta I1, g U1 ...) is the text


def diamond():
    return [body((5.5, 5), (10, 9.5), (14.5, 5), (10, 0.5)), leads(5.5, 14.5)]


def csrc():
    return diamond() + arrow((7, 5), (13, 5))


def vsrc():
    return diamond() + plus(8, 5, 1.1)


CS_KEYS = T("gesteuerte Quelle, abhängige Quelle, Stromquelle, Ersatzschaltbild, Raute",
            "controlled source, dependent source, current source, equivalent circuit, diamond",
            "fuente controlada, fuente dependiente, fuente de corriente, circuito equivalente, rombo",
            "generatore controllato, generatore dipendente, generatore di corrente, circuito equivalente, rombo",
            "source commandée, source liée, source de courant, schéma équivalent, losange")
VS_KEYS = T("gesteuerte Quelle, abhängige Quelle, Spannungsquelle, Ersatzschaltbild, Raute",
            "controlled source, dependent source, voltage source, equivalent circuit, diamond",
            "fuente controlada, fuente dependiente, fuente de tensión, circuito equivalente, rombo",
            "generatore controllato, generatore dipendente, generatore di tensione, circuito equivalente, rombo",
            "source commandée, source liée, source de tension, schéma équivalent, losange")


def keys(base, extra):
    return {l: extra[l] + ", " + base[l] for l in base}


SRC_NOTE = ("Raute wie in der Schaltungstechnik üblich (IEC 60617 kennt nur die idealen Quellen 02-16-01, -02,\n"
            "keine gesteuerte Quelle): eigene Darstellung im IEC-Stil.  Raute 9 x 9 mm; ")

add(Sym(
    "Current controlled current source", "current_controlled_current_source", 20, 10,
    T("Stromgesteuerte Stromquelle", "Current-controlled current source", "Fuente de corriente controlada por corriente",
      "Generatore di corrente controllato in corrente", "Source de courant commandée en courant"),
    T("Stromgesteuerte Stromquelle: eine Raute mit dem Strompfeil; die Steuergröße (z. B. β·I1) steht im Text.",
      "Current-controlled current source: a diamond with the current arrow; the controlling quantity (such as β·I1) is the text.",
      "Fuente de corriente controlada por corriente: un rombo con la flecha de corriente; la magnitud de control (p. ej. β·I1) va en el texto.",
      "Generatore di corrente controllato in corrente: un rombo con la freccia della corrente; la grandezza di controllo (ad es. β·I1) è nel testo.",
      "Source de courant commandée en courant : un losange avec la flèche du courant ; la grandeur de commande (par ex. β·I1) est le texte."),
    keys(CS_KEYS, T("stromgesteuerte Stromquelle, Stromverstärkung", "current-controlled current source, CCCS, current gain",
                    "fuente de corriente controlada por corriente, ganancia de corriente", "generatore di corrente controllato in corrente, guadagno di corrente",
                    "source de courant commandée en courant, gain en courant")),
    TWO, csrc(),
    comment=SRC_NOTE + "der Pfeil innen zeigt die Stromrichtung.",
))

add(Sym(
    "Voltage controlled current source", "voltage_controlled_current_source", 20, 10,
    T("Spannungsgesteuerte Stromquelle", "Voltage-controlled current source", "Fuente de corriente controlada por tensión",
      "Generatore di corrente controllato in tensione", "Source de courant commandée en tension"),
    T("Spannungsgesteuerte Stromquelle: eine Raute mit dem Strompfeil; die Steuergröße (z. B. g·U1) steht im Text.",
      "Voltage-controlled current source: a diamond with the current arrow; the controlling quantity (such as g·U1) is the text.",
      "Fuente de corriente controlada por tensión: un rombo con la flecha de corriente; la magnitud de control (p. ej. g·U1) va en el texto.",
      "Generatore di corrente controllato in tensione: un rombo con la freccia della corrente; la grandezza di controllo (ad es. g·U1) è nel testo.",
      "Source de courant commandée en tension : un losange avec la flèche du courant ; la grandeur de commande (par ex. g·U1) est le texte."),
    keys(CS_KEYS, T("spannungsgesteuerte Stromquelle, Steilheit", "voltage-controlled current source, VCCS, transconductance",
                    "fuente de corriente controlada por tensión, transconductancia", "generatore di corrente controllato in tensione, transconduttanza",
                    "source de courant commandée en tension, transconductance")),
    TWO, csrc(),
    comment=SRC_NOTE + "der Pfeil innen zeigt die Stromrichtung (gleiche Zeichnung wie die stromgesteuerte\n"
                       "Stromquelle; die Steuergröße steht im Text).",
))

add(Sym(
    "Current controlled voltage source", "current_controlled_voltage_source", 20, 10,
    T("Stromgesteuerte Spannungsquelle", "Current-controlled voltage source", "Fuente de tensión controlada por corriente",
      "Generatore di tensione controllato in corrente", "Source de tension commandée en courant"),
    T("Stromgesteuerte Spannungsquelle: eine Raute, das Pluszeichen am positiven Pol; die Steuergröße (z. B. r·I1) steht im Text.",
      "Current-controlled voltage source: a diamond, the plus sign at the positive pole; the controlling quantity (such as r·I1) is the text.",
      "Fuente de tensión controlada por corriente: un rombo, el signo más en el polo positivo; la magnitud de control (p. ej. r·I1) va en el texto.",
      "Generatore di tensione controllato in corrente: un rombo, il segno più sul polo positivo; la grandezza di controllo (ad es. r·I1) è nel testo.",
      "Source de tension commandée en courant : un losange, le signe plus au pôle positif ; la grandeur de commande (par ex. r·I1) est le texte."),
    keys(VS_KEYS, T("stromgesteuerte Spannungsquelle, Transimpedanz", "current-controlled voltage source, CCVS, transresistance",
                    "fuente de tensión controlada por corriente, transresistencia", "generatore di tensione controllato in corrente, transresistenza",
                    "source de tension commandée en courant, transrésistance")),
    TWO, vsrc(),
    comment=SRC_NOTE + "innen das Pluszeichen am positiven (linken) Pol wie bei der Gleichspannungsquelle.",
))

add(Sym(
    "Voltage controlled voltage source", "voltage_controlled_voltage_source", 20, 10,
    T("Spannungsgesteuerte Spannungsquelle", "Voltage-controlled voltage source", "Fuente de tensión controlada por tensión",
      "Generatore di tensione controllato in tensione", "Source de tension commandée en tension"),
    T("Spannungsgesteuerte Spannungsquelle: eine Raute, das Pluszeichen am positiven Pol; die Steuergröße (z. B. v·U1) steht im Text.",
      "Voltage-controlled voltage source: a diamond, the plus sign at the positive pole; the controlling quantity (such as v·U1) is the text.",
      "Fuente de tensión controlada por tensión: un rombo, el signo más en el polo positivo; la magnitud de control (p. ej. v·U1) va en el texto.",
      "Generatore di tensione controllato in tensione: un rombo, il segno più sul polo positivo; la grandezza di controllo (ad es. v·U1) è nel testo.",
      "Source de tension commandée en tension : un losange, le signe plus au pôle positif ; la grandeur de commande (par ex. v·U1) est le texte."),
    keys(VS_KEYS, T("spannungsgesteuerte Spannungsquelle, Spannungsverstärkung", "voltage-controlled voltage source, VCVS, voltage gain",
                    "fuente de tensión controlada por tensión, ganancia de tensión", "generatore di tensione controllato in tensione, guadagno di tensione",
                    "source de tension commandée en tension, gain en tension")),
    TWO, vsrc(),
    comment=SRC_NOTE + "innen das Pluszeichen am positiven (linken) Pol wie bei der Gleichspannungsquelle (gleiche\n"
                       "Zeichnung wie die stromgesteuerte Spannungsquelle; die Steuergröße steht im Text).",
))

# ---------------------------------------------------------------- generator, attenuator, delay element
VARIABLE = Choice("Variable", T("Einstellbar", "Variable", "Variable", "Variabile", "Variable"),
                  T("Mit dem Pfeil der Einstellbarkeit", "With the arrow of variability", "Con la flecha de variabilidad",
                    "Con la freccia di variabilità", "Avec la flèche de variabilité"),
                  None, 0, T("Einstellbar", "Variable", "Variable", "Variabile", "Variable"))

add(Sym(
    "Oscillator", "oscillator", 20, 10,
    T("Oszillator", "Oscillator", "Oscilador", "Oscillatore", "Oscillateur"),
    T("Oszillator, Sinusgenerator nach IEC 60617: ein Rechteck mit G (Generator) und dem Zeichen für Wechselstrom.",
      "Oscillator, sine-wave generator to IEC 60617: a rectangle with G (generator) and the sign of alternating current.",
      "Oscilador, generador senoidal según IEC 60617: un rectángulo con G (generador) y el signo de corriente alterna.",
      "Oscillatore, generatore sinusoidale secondo IEC 60617: un rettangolo con G (generatore) e il segno della corrente alternata.",
      "Oscillateur, générateur sinusoïdal selon la CEI 60617 : un rectangle avec G (générateur) et le signe du courant alternatif."),
    T("Oszillator, Signalgenerator, Sinusgenerator, Generator, Taktgeber, Funktionsgenerator, IEC 60617",
      "oscillator, signal generator, sine-wave generator, generator, function generator, IEC 60617",
      "oscilador, generador de señales, generador senoidal, generador, generador de funciones, IEC 60617",
      "oscillatore, generatore di segnali, generatore sinusoidale, generatore, generatore di funzioni, IEC 60617",
      "oscillateur, générateur de signaux, générateur sinusoïdal, générateur, générateur de fonctions, CEI 60617"),
    TWO,
    [rect(5, 1, 15, 9), leads(5, 15), glyph_g(7.9, 5), ac_sign(12.3, 5)],
    comment="Oszillator, Sinusgenerator (IEC 60617-2, Signalgenerator: Rechteck mit G und der Signalform): Rechteck\n"
            "10 x 8 mm, darin G (als Linien gezeichnet) und das Wechselstromzeichen; der Text bleibt für die\n"
            "Bezeichnung frei.",
))

add(Sym(
    "Attenuator", "attenuator", 20, 10,
    T("Dämpfungsglied", "Attenuator", "Atenuador", "Attenuatore", "Atténuateur"),
    T("Dämpfungsglied: ein Rechteck mit dB; einstellbar mit dem schrägen Pfeil.",
      "Attenuator: a rectangle with dB; variable with the slanted arrow.",
      "Atenuador: un rectángulo con dB; variable con la flecha oblicua.",
      "Attenuatore: un rettangolo con dB; variabile con la freccia obliqua.",
      "Atténuateur : un rectangle avec dB ; variable avec la flèche oblique."),
    T("Dämpfungsglied, Abschwächer, Dämpfung, Pad, Dezibel, dB, einstellbar",
      "attenuator, pad, attenuation, loss, decibel, dB, variable",
      "atenuador, atenuación, pérdida, decibelio, dB, variable",
      "attenuatore, attenuazione, perdita, decibel, dB, variabile",
      "atténuateur, affaiblisseur, atténuation, décibel, dB, variable"),
    TWO,
    [rect(5, 1, 15, 9), leads(5, 15),
     glyph_d(9.6, 3.25, 6.75, 1.1, show="User.Variable=0"), glyph_b(10.6, 3.25, 6.75, 2.0, show="User.Variable=0"),
     glyph_d(8.6, 3.25, 6.75, 1.1, show="User.Variable=1"), glyph_b(11.4, 3.25, 6.75, 2.0, show="User.Variable=1"),
     arrow((7.6, 0.5), (12.4, 9.5), show="User.Variable=1")],
    choices=[VARIABLE],
    comment="Dämpfungsglied: Rechteck 10 x 8 mm mit dB (als Linien), verbreitete Darstellung; einstellbar (im\n"
            "Kontextmenü) mit dem Pfeil der Einstellbarkeit, steil zwischen d und B hindurch (die Buchstaben\n"
            "rücken dafür auseinander).  Unsicher: die genaue Form in IEC 60617-10; Visios „Alternativsymbol“\n"
            "entfällt.",
))

add(Sym(
    "Delay element", "delay_element", 20, 10,
    T("Verzögerungsglied", "Delay element", "Elemento de retardo", "Elemento di ritardo", "Élément de retard"),
    T("Verzögerungsglied (Laufzeitglied): ein Rechteck mit Δt; einstellbar mit dem schrägen Pfeil.",
      "Delay element (delay line): a rectangle with Δt; variable with the slanted arrow.",
      "Elemento de retardo (línea de retardo): un rectángulo con Δt; variable con la flecha oblicua.",
      "Elemento di ritardo (linea di ritardo): un rettangolo con Δt; variabile con la freccia obliqua.",
      "Élément de retard (ligne à retard) : un rectangle avec Δt ; variable avec la flèche oblique."),
    T("Verzögerungsglied, Verzögerungsleitung, Laufzeitglied, Verzögerung, Totzeit, Verzögerungselement",
      "delay element, delay line, delay, time delay, dead time",
      "elemento de retardo, línea de retardo, retardo, tiempo muerto, tiempo de propagación",
      "elemento di ritardo, linea di ritardo, ritardo, tempo morto, tempo di propagazione",
      "élément de retard, ligne à retard, retard, temps mort, temps de propagation"),
    TWO,
    [rect(5, 1, 15, 9), leads(5, 15),
     glyph_delta_t(7.4, 3.25, 6.75, show="User.Variable=0"), glyph_delta_t(6.3, 3.25, 6.75, 2.85, show="User.Variable=1"),
     arrow((8.75, 0.5), (12.85, 9.5), show="User.Variable=1")],
    choices=[VARIABLE],
    comment="Verzögerungsglied: Rechteck 10 x 8 mm mit Δt (als Linien), verbreitete Darstellung; einstellbar (im\n"
            "Kontextmenü) mit dem Pfeil der Einstellbarkeit, steil zwischen Δ und t hindurch.  Unsicher: die\n"
            "genaue Form in IEC 60617; Visios Arten (koaxial, Quecksilber ...) und Ein-/Ausgangszahl entfallen.",
))

# ---------------------------------------------------------------- half winding, cores, magnet (IEC 60617-4)
add(Sym(
    "Half inductor", "half_inductor", 10, 10,
    T("Halbe Wicklung", "Half winding", "Media bobina", "Mezzo avvolgimento", "Demi-enroulement"),
    T("Halbe Wicklung nach IEC 60617: zwei Bögen, zum Zusammensetzen von Wicklungen mit Anzapfung oder Übertragern.",
      "Half winding to IEC 60617: two arcs, for composing windings with taps or transformers.",
      "Media bobina según IEC 60617: dos arcos, para componer devanados con tomas o transformadores.",
      "Mezzo avvolgimento secondo IEC 60617: due archi, per comporre avvolgimenti con prese o trasformatori.",
      "Demi-enroulement selon la CEI 60617 : deux arcs, pour composer des enroulements à prises ou des transformateurs."),
    T("Wicklung, halbe Wicklung, Spule, Halbspule, Anzapfung, Übertrager, IEC 60617",
      "winding, half winding, half inductor, coil, tap, transformer, IEC 60617",
      "devanado, media bobina, bobina, toma, transformador, IEC 60617",
      "avvolgimento, mezzo avvolgimento, bobina, presa, trasformatore, IEC 60617",
      "enroulement, demi-enroulement, demi-bobine, bobine, prise, transformateur, CEI 60617"),
    [(0, 5, "L"), (10, 5, "R")],
    [leads(2, 8, w=10), humps(2, 8, 5, 2)],
    comment="Halbe Wicklung (IEC 60617-4, Wicklung 04-03-01 mit zwei statt vier Bögen): zwei Halbkreise je 3 mm\n"
            "wie bei der Spule, Kasten 10 x 10 mm; zum Zusammensetzen (Anzapfung, Übertrager).  Visios Name\n"
            "„Halbspule“; Visios dritter Verbindungspunkt entfällt (er läge nicht auf dem Rand).",
))

MIRROR = Choice("Mirror", T("Spiegel", "Mirror", "Espejo", "Specchio", "Miroir"),
                T("Spiegelsymbol: der Wicklungssinn als Schrägstrich am Kern", "Mirror symbol: the winding sense as a slanted stroke at the core",
                  "Símbolo de espejo: el sentido del devanado como trazo oblicuo en el núcleo",
                  "Simbolo a specchio: il senso dell'avvolgimento come tratto obliquo sul nucleo",
                  "Symbole miroir : le sens d'enroulement comme trait oblique sur le tore"),
                None, 0, T("Spiegel anzeigen", "Show mirror", "Mostrar espejo", "Mostra specchio", "Afficher le miroir"))
add(Sym(
    "Ferrite core", "ferrite_core", 10, 10,
    T("Ferritkern", "Ferrite core", "Núcleo de ferrita", "Nucleo di ferrite", "Tore de ferrite"),
    T("Ferritkern nach IEC 60617: ein dicker Strich, den die Leitung kreuzt; mit dem Spiegel für den Wicklungssinn.",
      "Ferrite core to IEC 60617: a thick bar crossed by the wire; with the mirror for the winding sense.",
      "Núcleo de ferrita según IEC 60617: una barra gruesa que cruza el conductor; con el espejo para el sentido del devanado.",
      "Nucleo di ferrite secondo IEC 60617: una barra spessa attraversata dal conduttore; con lo specchio per il senso dell'avvolgimento.",
      "Tore de ferrite selon la CEI 60617 : une barre épaisse traversée par le conducteur ; avec le miroir pour le sens d'enroulement."),
    T("Ferritkern, Ringkern, Kern, Spiegelsymbol, Reflektor, Kernspeicher, IEC 60617",
      "ferrite core, toroidal core, core, mirror symbol, core memory, IEC 60617",
      "núcleo de ferrita, núcleo toroidal, núcleo, símbolo de espejo, memoria de núcleos, IEC 60617",
      "nucleo di ferrite, nucleo toroidale, nucleo, simbolo a specchio, memoria a nuclei, IEC 60617",
      "tore de ferrite, noyau de ferrite, tore, symbole miroir, mémoire à tores, CEI 60617"),
    [(0, 5, "L"), (10, 5, "R")],
    [line((0, 5), (10, 5)), ink((4.6, 1), (5.4, 1), (5.4, 9), (4.6, 9)),
     line((3, 3), (7, 7), show="User.Mirror=1")],
    choices=[MIRROR],
    comment="Ferritkern (IEC 60617-4, Ferritkerne): der Kern als dicker Strich 8 mm (Teil Ink), die Leitung\n"
            "kreuzt ihn; im Kontextmenü der Spiegel (Schrägstrich unter 45 Grad, Wicklungssinn), Visios\n"
            "„Reflektor“.  Unsicher: Strichstärke des Kerns in der Normzeichnung.",
))

AIRGAP = Choice("AirGap", T("Luftspalt", "Air gap", "Entrehierro", "Traferro", "Entrefer"),
                T("Kern mit Luftspalt", "Core with an air gap", "Núcleo con entrehierro", "Nucleo con traferro", "Noyau avec entrefer"),
                None, 0, T("Luftspalt", "Air gap", "Entrehierro", "Traferro", "Entrefer"))
add(Sym(
    "Magnetic core", "magnetic_core", 20, 10,
    T("Magnetkern", "Magnetic core", "Núcleo magnético", "Nucleo magnetico", "Noyau magnétique"),
    T("Magnetkern nach IEC 60617: ein Strich parallel zur Wicklung; auch mit Luftspalt.",
      "Magnetic core to IEC 60617: a line parallel to the winding; also with an air gap.",
      "Núcleo magnético según IEC 60617: una línea paralela al devanado; también con entrehierro.",
      "Nucleo magnetico secondo IEC 60617: una linea parallela all'avvolgimento; anche con traferro.",
      "Noyau magnétique selon la CEI 60617 : un trait parallèle à l'enroulement ; aussi avec entrefer."),
    T("Magnetkern, Eisenkern, Kern, Luftspalt, Transformator, Übertrager, IEC 60617",
      "magnetic core, iron core, core, air gap, transformer, IEC 60617",
      "núcleo magnético, núcleo de hierro, núcleo, entrehierro, transformador, IEC 60617",
      "nucleo magnetico, nucleo di ferro, nucleo, traferro, trasformatore, IEC 60617",
      "noyau magnétique, noyau de fer, noyau, entrefer, transformateur, CEI 60617"),
    [],
    [line((4, 5), (16, 5), show="User.AirGap=0"),
     line((4, 5), (9.25, 5), show="User.AirGap=1"), line((10.75, 5), (16, 5), show="User.AirGap=1")],
    choices=[AIRGAP],
    comment="Magnetkern (IEC 60617-4 04-03-02, mit Luftspalt 04-03-03): ein Strich 12 mm wie über der Spule,\n"
            "ohne Anschlüsse (Visio hat keine); zum Anlegen an Wicklungen.  Luftspalt im Kontextmenü.",
))

add(Sym(
    "Permanent magnet", "permanent_magnet", 20, 10,
    T("Dauermagnet", "Permanent magnet", "Imán permanente", "Magnete permanente", "Aimant permanent"),
    T("Dauermagnet: ein Stab, die eine Hälfte (Nordpol) voll.",
      "Permanent magnet: a bar, one half (the north pole) solid.",
      "Imán permanente: una barra, una mitad (el polo norte) llena.",
      "Magnete permanente: una barra, una metà (il polo nord) piena.",
      "Aimant permanent : une barre, une moitié (le pôle nord) pleine."),
    T("Dauermagnet, Permanentmagnet, Magnet, Stabmagnet, Nordpol, Südpol",
      "permanent magnet, magnet, bar magnet, north pole, south pole",
      "imán permanente, imán, imán de barra, polo norte, polo sur",
      "magnete permanente, magnete, barra magnetica, polo nord, polo sud",
      "aimant permanent, aimant, barreau aimanté, pôle nord, pôle sud"),
    [],
    [rect(4, 3, 16, 7), ink((4, 3), (10, 3), (10, 7), (4, 7))],
    comment="Dauermagnet: Stab 12 x 4 mm, die linke Hälfte (Nordpol) voll in der Linienfarbe; ohne Anschlüsse\n"
            "(Visio hat zwei, ein Magnet liegt in keinem Stromkreis).  Unsicher: die Form nach IEC 60617;\n"
            "verbreitete Darstellung.",
))

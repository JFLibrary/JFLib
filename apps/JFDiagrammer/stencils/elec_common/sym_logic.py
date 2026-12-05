# sym_logic.py -- (JD35) the symbols of "Analoge und digitale Logik" (stencils/elec_logic, SH-057) for
# make_electrical.py, first part (probe sheet): binary elements after IEC 60617-12 and analogue elements
# after IEC 60617-13 in their DIN EN form (F14), drawn anew.  Only the rectangular IEC forms: the curved
# gates of IEEE 91 (Visio's "Logische Schaltung 2") are not drawn, their IEC form is the box.
# Coordinates in mm inside the box (x right, y up); boxes multiples of 10 mm, terminals on the 5 mm grid.
# Qualifiers (&, >=1, =1, the amplifier's triangle) come from the stroke font (strokes.py), so the
# shape's text stays free for the designation (D1, N1).

from make_electrical import T, Sym, Choice, line, rect, circle, body, path, Item, Path
from strokes import text
from blocks import yb, yt, top, neg_circle, dynamic, KIND, INPUTS, INPUTS_PROMPT, LANG_NUM

SYMBOLS = []
CAT = "Electrical;Logic"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


Q = 3.0  # cap height of a qualifier

# ---------------------------------------------------------------- logic gate (IEC 60617-12)
# box 20 mm wide, the rectangle 10 mm wide in the middle; the height follows the inputs:
# 2-3 inputs 20 mm, 4-5 30 mm, 6-7 40 mm, 8 50 mm; inputs 5 mm apart from the top, an even number
# leaves the middle free for the output (so it stays on the grid)
W = 20
GATE_TYPES = [
    (T("UND", "AND", "Y (AND)", "AND", "ET"), "&", False),
    (T("ODER", "OR", "O (OR)", "OR", "OU"), "≥1", False),
    (T("Exklusiv-ODER", "Exclusive OR", "O exclusiva", "OR esclusivo", "OU exclusif"), "=1", False),
    (T("NAND", "NAND", "NAND", "NAND", "NON-ET"), "&", True),
    (T("NOR", "NOR", "NOR", "NOR", "NON-OU"), "≥1", True),
    (T("Äquivalenz (XNOR)", "Equivalence (XNOR)", "Equivalencia (XNOR)", "Equivalenza (XNOR)", "Équivalence (XNOR)"), "=", False),
]


def _types(qual):
    return [k for k, t in enumerate(GATE_TYPES) if t[1] == qual]


def _cond(ks):
    return f"User.Type={ks[0]}" if len(ks) == 1 else "OR(" + ",".join(f"User.Type={k}" for k in ks) + ")"


def input_y(k):
    """the place of input k (from 1) as a formula; inputs over the number sit on the last one"""
    m = f"MIN({k},User.N)"
    return f"Height-Width*0.25*({m}+IF(AND(MODULUS(User.N,2)=0,{m}>User.N/2),1,0))"


NEG = "OR(User.Type=3,User.Type=4)"
gate_draw = [Item("body", Path([("M", 5, yb(W, 2.5)), ("L", 15, yb(W, 2.5)), ("L", 15, yt(W, 2.5)), ("L", 5, yt(W, 2.5))], True))]
for k in range(1, 9):
    gate_draw.append(Item("line", Path([("M", 0, input_y(k)), ("L", 5, input_y(k))]), None if k <= 2 else f"User.N>={k}"))
gate_draw.append(Item("line", Path([("M", 15, "Height*0.5"), ("L", 20, "Height*0.5")]), f"NOT({NEG})"))
gate_draw.append(Item("line", Path([("M", 16.6, "Height*0.5"), ("L", 20, "Height*0.5")]), NEG))
gate_draw.append(Item("line", ("circle", 15.8, "Height*0.5", 0.8), NEG))
for qual in ("&", "≥1", "=1", "="):
    gate_draw += top(text(qual, 10, 14.3, Q, show=_cond(_types(qual))), W, 20)

add(Sym(
    "Logic gate", "logic_gate", W, 20,
    T("Verknüpfungsglied", "Logic gate", "Puerta lógica", "Porta logica", "Porte logique"),
    T("Verknüpfungsglied nach IEC 60617-12: ein Kasten mit dem Kennzeichen der Funktion (&, ≥1, =1); Typ und Zahl der Eingänge wählbar.",
      "Logic gate to IEC 60617-12: a box with the qualifier of its function (&, ≥1, =1); type and number of inputs to choose.",
      "Puerta lógica según IEC 60617-12: un rectángulo con el símbolo de su función (&, ≥1, =1); tipo y número de entradas a elegir.",
      "Porta logica secondo IEC 60617-12: un rettangolo con il simbolo della funzione (&, ≥1, =1); tipo e numero di ingressi a scelta.",
      "Porte logique selon la CEI 60617-12 : un rectangle avec le symbole de sa fonction (&, ≥1, =1) ; type et nombre d'entrées au choix."),
    T("Gatter, Verknüpfungsglied, UND, ODER, NAND, NOR, XOR, Exklusiv-ODER, Äquivalenz, Logik, IEC 60617-12",
      "gate, logic gate, AND, OR, NAND, NOR, XOR, exclusive OR, XNOR, logic, IEC 60617-12",
      "puerta, puerta lógica, AND, OR, NAND, NOR, XOR, O exclusiva, lógica, IEC 60617-12",
      "porta, porta logica, AND, OR, NAND, NOR, XOR, OR esclusivo, logica, IEC 60617-12",
      "porte, porte logique, ET, OU, NON-ET, NON-OU, OU exclusif, logique, CEI 60617-12"),
    [(0, input_y(k), "L") for k in range(1, 9)] + [(20, "Height*0.5", "R")],
    gate_draw,
    choices=[Choice("Type", KIND, T("Funktion des Glieds", "Function of the gate", "Función de la puerta", "Funzione della porta", "Fonction de la porte"),
                    [t[0] for t in GATE_TYPES]),
             Choice("Inputs", INPUTS, INPUTS_PROMPT, [LANG_NUM(str(v)) for v in range(2, 9)])],
    extra_user=["N:  Value = User.Inputs+2"],
    height="Width*0.5*(INT(User.N/2)+1)",
    comment="Verknüpfungsglied (IEC 60617-12): Rechteck 10 mm breit mit dem Kennzeichen oben (& UND, ≥1 ODER, =1\n"
            "Exklusiv-ODER, = Äquivalenz); NAND und NOR mit dem Negationskreis am Ausgang.  Zahl der Eingänge 2-8 im\n"
            "Kontextmenü: die Höhe wächst mit (2-3: 20 mm, 4-5: 30 mm ...), die Eingänge im 5-mm-Raster von oben, bei\n"
            "gerader Zahl bleibt die Mitte frei, damit der Ausgang auf dem Raster liegt; Verbindungspunkte nicht\n"
            "gezeigter Eingänge liegen auf dem letzten.  Visios Kurvenform (IEEE 91) gibt es nicht (F14).",
))

# ---------------------------------------------------------------- inverter and buffer (IEC 60617-12)
BUF_PINS = [(0, 5, "L"), (20, 5, "R")]


def buffer_draw(negated):
    d = [rect(5, 1, 15, 9), line((0, 5), (5, 5))]
    if negated:
        d += [neg_circle(15, 5), line((16.6, 5), (20, 5))]
    else:
        d += [line((15, 5), (20, 5))]
    d += text("1", 10, 5, Q)
    return d


add(Sym(
    "Inverter", "inverter", 20, 10,
    T("Nicht-Glied (Inverter)", "Inverter (NOT)", "Inversor (NOT)", "Invertitore (NOT)", "Inverseur (NON)"),
    T("Nicht-Glied nach IEC 60617-12: ein Kasten mit 1 und dem Negationskreis am Ausgang.",
      "Inverter (NOT gate) to IEC 60617-12: a box with 1 and the negation circle at the output.",
      "Inversor (puerta NOT) según IEC 60617-12: un rectángulo con 1 y el círculo de negación en la salida.",
      "Invertitore (porta NOT) secondo IEC 60617-12: un rettangolo con 1 e il cerchio di negazione all'uscita.",
      "Inverseur (porte NON) selon la CEI 60617-12 : un rectangle avec 1 et le cercle de négation à la sortie."),
    T("Inverter, Nicht-Glied, NICHT, NOT, Negation, Wechselrichter, Logik, IEC 60617-12",
      "inverter, NOT gate, NOT, negation, logic, IEC 60617-12",
      "inversor, puerta NOT, negación, lógica, IEC 60617-12",
      "invertitore, porta NOT, negazione, logica, IEC 60617-12",
      "inverseur, porte NON, négation, logique, CEI 60617-12"),
    BUF_PINS, buffer_draw(True),
    comment="Nicht-Glied (IEC 60617-12): Rechteck 10 x 8 mm mit dem Kennzeichen 1 und dem Negationskreis am\n"
            "Ausgang.  Visios Name „Wechselrichter“ als Stichwort.",
))

add(Sym(
    "Buffer", "buffer", 20, 10,
    T("Puffer (Treiber)", "Buffer (driver)", "Búfer (excitador)", "Buffer (driver)", "Tampon (amplificateur)"),
    T("Puffer ohne Invertierung nach IEC 60617-12: ein Kasten mit 1; als Treiber mit dem Dreieck am Ausgang.",
      "Non-inverting buffer to IEC 60617-12: a box with 1; as a driver with the triangle at the output.",
      "Búfer no inversor según IEC 60617-12: un rectángulo con 1; como excitador con el triángulo en la salida.",
      "Buffer non invertente secondo IEC 60617-12: un rettangolo con 1; come driver con il triangolo all'uscita.",
      "Tampon non inverseur selon la CEI 60617-12 : un rectangle avec 1 ; en amplificateur avec le triangle à la sortie."),
    T("Puffer, Treiber, Verstärker, Buffer, Driver, Logik, IEC 60617-12",
      "buffer, driver, amplifier, logic, IEC 60617-12",
      "búfer, excitador, amplificador, lógica, IEC 60617-12",
      "buffer, driver, amplificatore, logica, IEC 60617-12",
      "tampon, amplificateur, buffer, logique, CEI 60617-12"),
    BUF_PINS, buffer_draw(False) + [line((12.2, 7.6), (14.2, 6.6), (12.2, 5.6), show="User.Driver=1")],
    choices=[Choice("Driver", T("Treiber", "Driver", "Excitador", "Driver", "Amplificateur"),
                    T("Mit dem Kennzeichen für verstärkten Ausgang (Dreieck)", "With the qualifier for an amplified output (triangle)",
                      "Con el símbolo de salida amplificada (triángulo)", "Con il simbolo di uscita amplificata (triangolo)",
                      "Avec le symbole de sortie amplifiée (triangle)"),
                    None, 0, T("Treiberausgang", "Driver output", "Salida de excitador", "Uscita driver", "Sortie amplificateur"))],
    comment="Puffer (IEC 60617-12): Rechteck 10 x 8 mm mit 1; im Kontextmenü das Dreieck des Treiberausgangs\n"
            "(verstärkter Ausgang) rechts oben im Kasten.",
))

# ---------------------------------------------------------------- flip-flop (IEC 60617-12, bistable elements)
FF_TYPES = [T("RS", "RS", "RS", "RS", "RS"), T("D", "D", "D", "D", "D"), T("JK", "JK", "JK", "JK", "JK"), T("T", "T", "T", "T", "T")]
ff = [rect(5, 2.5, 25, 27.5),
      line((0, 25), (5, 25)),
      line((0, 15), (5, 15), show="User.Type<>0"),
      line((0, 5), (5, 5), show="OR(User.Type=0,User.Type=2)"),
      line((25, 25), (30, 25)), neg_circle(25, 5), line((26.6, 5), (30, 5)),
      dynamic(5, 15, show="AND(User.Type<>0,User.Edge=1)")]
H = 2.4
ff += text("S", 7, 25, H, "l", show="User.Type=0") + text("R", 7, 5, H, "l", show="User.Type=0")
ff += text("1D", 7, 25, H, "l", show="User.Type=1")
ff += text("1J", 7, 25, H, "l", show="User.Type=2") + text("1K", 7, 5, H, "l", show="User.Type=2")
ff += text("1T", 7, 25, H, "l", show="User.Type=3")
ff += text("C1", 7.6, 15, H, "l", show="User.Type<>0")
add(Sym(
    "Flip-flop", "flip_flop", 30, 30,
    T("Kippglied (Flipflop)", "Flip-flop", "Biestable (flip-flop)", "Flip-flop", "Bascule"),
    T("Bistabiles Kippglied nach IEC 60617-12: RS, D, JK oder T, taktflanken- oder zustandsgesteuert; der untere Ausgang negiert.",
      "Bistable element (flip-flop) to IEC 60617-12: RS, D, JK or T, edge- or level-triggered; the lower output negated.",
      "Elemento biestable (flip-flop) según IEC 60617-12: RS, D, JK o T, por flanco o por nivel; la salida inferior negada.",
      "Elemento bistabile (flip-flop) secondo IEC 60617-12: RS, D, JK o T, sul fronte o sul livello; l'uscita inferiore negata.",
      "Bascule bistable selon la CEI 60617-12 : RS, D, JK ou T, sur front ou sur niveau ; la sortie inférieure inversée."),
    T("Flipflop, Kippglied, bistabil, RS, D, JK, T, Speicherglied, Latch, Takt, IEC 60617-12",
      "flip-flop, bistable, RS, D, JK, T, latch, memory element, clock, IEC 60617-12",
      "flip-flop, biestable, RS, D, JK, T, cerrojo, memoria, reloj, IEC 60617-12",
      "flip-flop, bistabile, RS, D, JK, T, latch, memoria, clock, IEC 60617-12",
      "bascule, bistable, RS, D, JK, T, verrou, mémoire, horloge, CEI 60617-12"),
    [(0, 25, "L"), (0, 15, "L"), (0, 5, "L"), (30, 25, "R"), (30, 5, "R")],
    ff,
    choices=[Choice("Type", T("Typ", "Type", "Tipo", "Tipo", "Type"),
                    T("RS-, D-, JK- oder T-Kippglied", "RS, D, JK or T flip-flop", "Biestable RS, D, JK o T", "Flip-flop RS, D, JK o T", "Bascule RS, D, JK ou T"),
                    FF_TYPES, 1),
             Choice("Edge", T("Flankengesteuert", "Edge-triggered", "Por flanco", "Sul fronte", "Sur front"),
                    T("Der Takteingang reagiert auf die Flanke (Dreieck am Eingang)", "The clock input responds to the edge (triangle at the input)",
                      "La entrada de reloj reacciona al flanco (triángulo en la entrada)", "L'ingresso di clock reagisce al fronte (triangolo all'ingresso)",
                      "L'entrée d'horloge réagit au front (triangle à l'entrée)"),
                    None, 1, T("Flankengesteuert", "Edge-triggered", "Por flanco", "Sul fronte", "Sur front"))],
    comment="Bistabiles Kippglied (IEC 60617-12): Rechteck 20 x 25 mm, Eingänge links bei 25, 15, 5 mm, Ausgänge\n"
            "rechts bei 25 und 5 mm (unten negiert).  Typ im Kontextmenü: RS (S, R), D (1D, C1), JK (1J, C1, 1K),\n"
            "T (1T, C1); flankengesteuert mit dem Dreieck des dynamischen Eingangs am Takt.  Nicht gebrauchte\n"
            "Eingänge ohne Linie, ihr Verbindungspunkt bleibt.",
))

# ---------------------------------------------------------------- operational amplifier (IEC 60617-13)
OPV_PINS = [(0, 15, "L"), (0, 5, "L"), (30, 10, "R")]
add(Sym(
    "Operational amplifier", "opamp", 30, 20,
    T("Operationsverstärker", "Operational amplifier", "Amplificador operacional", "Amplificatore operazionale", "Amplificateur opérationnel"),
    T("Operationsverstärker nach IEC 60617-13: ein Kasten mit dem Verstärkerdreieck und ∞, invertierender Eingang oben.",
      "Operational amplifier to IEC 60617-13: a box with the amplifier triangle and ∞, the inverting input at the top.",
      "Amplificador operacional según IEC 60617-13: un rectángulo con el triángulo de amplificador y ∞, la entrada inversora arriba.",
      "Amplificatore operazionale secondo IEC 60617-13: un rettangolo con il triangolo dell'amplificatore e ∞, l'ingresso invertente in alto.",
      "Amplificateur opérationnel selon la CEI 60617-13 : un rectangle avec le triangle d'amplificateur et ∞, l'entrée inverseuse en haut."),
    T("Operationsverstärker, OPV, OP, Verstärker, Differenzverstärker, analog, IEC 60617-13",
      "operational amplifier, op-amp, opamp, amplifier, differential amplifier, analogue, IEC 60617-13",
      "amplificador operacional, AO, amplificador, diferencial, analógico, IEC 60617-13",
      "amplificatore operazionale, AO, amplificatore, differenziale, analogico, IEC 60617-13",
      "amplificateur opérationnel, AOP, amplificateur, différentiel, analogique, CEI 60617-13"),
    OPV_PINS,
    [rect(5, 1, 25, 19), line((0, 15), (5, 15)), line((0, 5), (5, 5)), line((25, 10), (30, 10)),
     text("▷∞", 16, 13.5, Q), text("−", 7.3, 15, 2.6), text("+", 7.3, 5, 2.6)],
    comment="Operationsverstärker (IEC 60617-13): Rechteck 20 x 18 mm, oben das Kennzeichen Verstärker (Dreieck) mit ∞\n"
            "(sehr hohe Verstärkung), Eingänge links (− oben, + unten), Ausgang rechts in der Mitte.",
))

add(Sym(
    "Operational amplifier (triangle)", "opamp_triangle", 30, 20,
    T("Operationsverstärker (Dreieck)", "Operational amplifier (triangle)", "Amplificador operacional (triángulo)",
      "Amplificatore operazionale (triangolo)", "Amplificateur opérationnel (triangle)"),
    T("Operationsverstärker als Dreieck in Signalrichtung (Verstärker nach IEC 60617-10) mit den Eingängen − und +.",
      "Operational amplifier as a triangle in the signal direction (amplifier to IEC 60617-10) with the inputs − and +.",
      "Amplificador operacional como triángulo en el sentido de la señal (amplificador según IEC 60617-10) con las entradas − y +.",
      "Amplificatore operazionale come triangolo nel verso del segnale (amplificatore secondo IEC 60617-10) con gli ingressi − e +.",
      "Amplificateur opérationnel en triangle dans le sens du signal (amplificateur selon la CEI 60617-10) avec les entrées − et +."),
    T("Operationsverstärker, OPV, Dreieck, Verstärker, Komparator, analog, IEC 60617",
      "operational amplifier, op-amp, triangle, amplifier, comparator, analogue, IEC 60617",
      "amplificador operacional, triángulo, amplificador, comparador, analógico, IEC 60617",
      "amplificatore operazionale, triangolo, amplificatore, comparatore, analogico, IEC 60617",
      "amplificateur opérationnel, triangle, amplificateur, comparateur, analogique, CEI 60617"),
    OPV_PINS,
    [body((5, 0.5), (25, 10), (5, 19.5)), line((0, 15), (5, 15)), line((0, 5), (5, 5)), line((25, 10), (30, 10)),
     text("−", 7.5, 15, 2.6), text("+", 7.5, 5, 2.6)],
    comment="Operationsverstärker in Dreiecksform: das Verstärkerzeichen der Übertragungstechnik (IEC 60617-10,\n"
            "Dreieck in Signalrichtung) mit den Eingängen − (oben) und +; in Stromlaufplänen verbreitet.",
))

# ---------------------------------------------------------------- converter A/D, D/A (IEC 60617-13)
add(Sym(
    "Converter", "converter", 20, 10,
    T("Umsetzer A/D, D/A", "Converter A/D, D/A", "Convertidor A/D, D/A", "Convertitore A/D, D/A", "Convertisseur A/N, N/A"),
    T("Analog-Digital- oder Digital-Analog-Umsetzer nach IEC 60617-13: ein Kasten mit ∩/# bzw. #/∩.",
      "Analogue-to-digital or digital-to-analogue converter to IEC 60617-13: a box with ∩/# or #/∩.",
      "Convertidor analógico-digital o digital-analógico según IEC 60617-13: un rectángulo con ∩/# o #/∩.",
      "Convertitore analogico-digitale o digitale-analogico secondo IEC 60617-13: un rettangolo con ∩/# o #/∩.",
      "Convertisseur analogique-numérique ou numérique-analogique selon la CEI 60617-13 : un rectangle avec ∩/# ou #/∩."),
    T("Umsetzer, Wandler, A/D, D/A, ADC, DAC, analog, digital, Konverter, IEC 60617-13",
      "converter, A/D, D/A, ADC, DAC, analogue, digital, IEC 60617-13",
      "convertidor, A/D, D/A, ADC, DAC, analógico, digital, IEC 60617-13",
      "convertitore, A/D, D/A, ADC, DAC, analogico, digitale, IEC 60617-13",
      "convertisseur, A/N, N/A, CAN, CNA, analogique, numérique, CEI 60617-13"),
    BUF_PINS,
    [rect(5, 1, 15, 9), line((0, 5), (5, 5)), line((15, 5), (20, 5)),
     text("∩/#", 10, 5, 2.4, show="User.Type=0"), text("#/∩", 10, 5, 2.4, show="User.Type=1")],
    choices=[Choice("Type", T("Richtung", "Direction", "Sentido", "Direzione", "Sens"),
                    T("Analog nach digital oder digital nach analog", "Analogue to digital or digital to analogue",
                      "De analógico a digital o de digital a analógico", "Da analogico a digitale o da digitale ad analogico",
                      "D'analogique en numérique ou de numérique en analogique"),
                    [T("Analog-Digital", "Analogue to digital", "Analógico-digital", "Analogico-digitale", "Analogique-numérique"),
                     T("Digital-Analog", "Digital to analogue", "Digital-analógico", "Digitale-analogico", "Numérique-analogique")])],
    comment="Umsetzer (IEC 60617-13): Rechteck 10 x 8 mm mit den Kennzeichen analog (∩) und digital (#) in\n"
            "Signalrichtung; die Richtung im Kontextmenü.  Visios „Konverter“.",
))

# ---------------------------------------------------------------- clock generator (IEC 60617-12, astable element)
add(Sym(
    "Clock", "clock", 20, 10,
    T("Taktgeber", "Clock generator", "Generador de reloj", "Generatore di clock", "Générateur d'horloge"),
    T("Taktgeber (astabiles Kippglied) nach IEC 60617-12: ein Kasten mit G und dem Rechtecksignal, Ausgang rechts.",
      "Clock generator (astable element) to IEC 60617-12: a box with G and the square wave, output on the right.",
      "Generador de reloj (elemento astable) según IEC 60617-12: un rectángulo con G y la onda cuadrada, salida a la derecha.",
      "Generatore di clock (elemento astabile) secondo IEC 60617-12: un rettangolo con G e l'onda quadra, uscita a destra.",
      "Générateur d'horloge (élément astable) selon la CEI 60617-12 : un rectangle avec G et le signal carré, sortie à droite."),
    T("Takt, Taktgeber, Oszillator, astabil, Kippglied, Rechteck, Clock, IEC 60617-12",
      "clock, clock generator, oscillator, astable, multivibrator, square wave, IEC 60617-12",
      "reloj, generador, oscilador, astable, multivibrador, onda cuadrada, IEC 60617-12",
      "clock, generatore, oscillatore, astabile, multivibratore, onda quadra, IEC 60617-12",
      "horloge, générateur, oscillateur, astable, multivibrateur, signal carré, CEI 60617-12"),
    [(20, 5, "R")],
    [rect(0, 1, 15, 9), line((15, 5), (20, 5)), text("G", 4, 5, Q),
     line((7, 3.2), (8.3, 3.2), (8.3, 6.8), (10.3, 6.8), (10.3, 3.2), (12.3, 3.2), (12.3, 6.8), (13.6, 6.8))],
    comment="Taktgeber, astabiles Kippglied (IEC 60617-12): Rechteck 15 x 8 mm mit G und dem Rechtecksignal,\n"
            "der Ausgang rechts.  Visios „Takt“.",
))

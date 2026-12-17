# sym_maint.py -- (JD35) the symbols of "Wartungssymbole" (stencils/elec_maintenance, SH-074) for
# make_electrical.py.  Visio's maintenance symbols are IEEE 315 shapes; here stand only their IEC 60617
# counterparts (the user's decision of 2026-12-05), DIN EN form (F14), drawn anew: signal generator,
# relay contact (make, break, change-over), relay coil, switch, ganged switch and amplifier, all
# HORIZONTAL in the direction of the signal (input left, output right), because maintenance and
# function diagrams flow from left to right; and the line with the arrow of the direction of flow
# (signal flow) of IEC 60617-2 as a straight 1D line.  The contacts are the upright contacts of
# sym_switch.py turned a quarter to the right (terminals left and right, the blade rising to the right,
# the actuator above).  Coordinates in mm inside the box (x right, y up); boxes multiples of 10 mm,
# terminals on the 5 mm grid.
#
# NOT drawn (no counterpart in IEC 60617, the user's decision of 2026-12-05): Visio's "Lineares Element",
# "Signalcode", "Referenzsignal", "Relaiserregung", "Geberimpuls", "Testsignal" and "Rückkopplung".

from make_electrical import T, Sym, Choice, Item, Path, line, rect, body, ink, flat, n
from strokes import text
from blocks import bottom
from sym_switch import make, brk, changeover, dashed, delay_marks, CONTACT, CONTACT3, DELAY

SYMBOLS = []
CAT = "Electrical;Maintenance"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def r3(v):
    return round(v, 3)


def xform(items, f):
    """the items with every point moved by f(x, y) -> (x, y)"""
    out = []
    for it in flat(items):
        fig = it.fig
        if isinstance(fig, tuple):
            _, cx, cy, r = fig
            out.append(Item(it.kind, ("circle",) + f(cx, cy) + (r,), it.show))
            continue
        segs = []
        for sg in fig.segs:
            if sg[0] in ("M", "L"):
                segs.append((sg[0],) + f(sg[1], sg[2]))
            else:
                segs.append(("A",) + f(sg[1], sg[2]) + f(sg[3], sg[4]))
        out.append(Item(it.kind, Path(segs, fig.closed), it.show))
    return out


def turn(items, w):
    """upright items of a box w wide turned a quarter to the right: (x, y) -> (y, w - x); the bottom
    terminal comes to the left, the top one to the right, the blade (slanted up to the left) rises to
    the right"""
    return xform(items, lambda x, y: (r3(y), r3(w - x)))


def shift(items, dy):
    return xform(items, lambda x, y: (x, r3(y + dy)))


# the blade's middle of a turned contact on the line y 5 (sym_switch: blade_mid(5) = (3.2, 10.1))
BM = (10.1, 6.8)


def actuator(ya, k, show_of):
    """the actuator at the link's top end ya: 0 manual, general (a bar across); 1 pushing (a bracket open
    towards the switch)"""
    a, b = r3(BM[0] - 2), r3(BM[0] + 2)
    return [line((a, ya), (b, ya), show=show_of(0)),
            line((b, ya), (b, r3(ya + 1.4)), (a, r3(ya + 1.4)), (a, ya), show=show_of(1))]


ACTUATOR = Choice("Actuator", T("Betätigung", "Actuator", "Accionamiento", "Azionamento", "Commande"),
                  T("Handbetätigung allgemein oder durch Drücken (IEC 60617-2)", "Manual operation, general, or by pushing (IEC 60617-2)",
                    "Accionamiento manual general o por presión (IEC 60617-2)", "Azionamento manuale generale o a pressione (IEC 60617-2)",
                    "Commande manuelle générale ou par poussée (CEI 60617-2)"),
                  [T("Hand, allgemein", "Manual, general", "Manual, general", "Manuale, generale", "Manuelle, générale"),
                   T("Drücken", "Pushing", "Presión", "Pressione", "Poussée")])
VARIABLE = Choice("Variable", T("Einstellbar", "Variable", "Ajustable", "Regolabile", "Réglable"),
                  T("Verstärkung einstellbar (Pfeil schräg durch)", "Adjustable gain (an arrow across)", "Ganancia ajustable (flecha oblicua)",
                    "Guadagno regolabile (freccia obliqua)", "Gain réglable (flèche oblique)"),
                  None, 0, T("Einstellbar", "Variable", "Ajustable", "Regolabile", "Réglable"))
H2 = [(0, 5, "L"), (20, 5, "R")]

# ---------------------------------------------------------------- signal generator (IEC 60617-2 waveforms)
W0, W1 = 6.2, 13.6   # the waveform from x W0 to W1, between y 3.2 and 6.8


def sine(x0, x1, y, amp, show=None, steps=24):
    import math
    pts = [(r3(x0 + (x1 - x0) * k / steps), r3(y + amp * math.sin(2 * math.pi * k / steps))) for k in range(steps + 1)]
    return line(*pts, show=show)


WAVES = [
    sine(W0, W1, 5, 1.8, show="User.Waveform=0"),
    line((W0, 3.2), (7.5, 3.2), (7.5, 6.8), (9.9, 6.8), (9.9, 3.2), (12.3, 3.2), (12.3, 6.8), (W1, 6.8), show="User.Waveform=1"),
    line((W0, 3.2), (8.05, 6.8), (9.9, 3.2), (11.75, 6.8), (W1, 3.2), show="User.Waveform=2"),
    line((W0, 3.2), (9.9, 6.8), (9.9, 3.2), (W1, 6.8), show="User.Waveform=3"),
    line((W0, 3.2), (8.7, 3.2), (8.7, 6.8), (11.1, 6.8), (11.1, 3.2), (W1, 3.2), show="User.Waveform=4"),
]
add(Sym(
    "Signal generator", "signal_generator", 20, 10,
    T("Signalgenerator", "Signal generator", "Generador de señales", "Generatore di segnali", "Générateur de signaux"),
    T("Signalgenerator nach IEC 60617: ein Kasten mit G und der Signalform, der Ausgang rechts in Signalrichtung.",
      "Signal generator to IEC 60617: a box with G and the waveform, the output on the right in the direction of the signal.",
      "Generador de señales según IEC 60617: un recuadro con G y la forma de onda, la salida a la derecha en el sentido de la señal.",
      "Generatore di segnali secondo IEC 60617: un riquadro con G e la forma d'onda, l'uscita a destra nel verso del segnale.",
      "Générateur de signaux selon la CEI 60617 : un cadre avec G et la forme d'onde, la sortie à droite dans le sens du signal."),
    T("Signalgenerator, Signalquelle, Generator, Funktionsgenerator, Sinus, Rechteck, Prüfsignal, IEC 60617",
      "signal generator, signal source, generator, function generator, sine, square wave, test signal, IEC 60617",
      "generador de señales, fuente de señal, generador de funciones, senoidal, onda cuadrada, señal de prueba, IEC 60617",
      "generatore di segnali, sorgente di segnale, generatore di funzioni, sinusoide, onda quadra, segnale di prova, IEC 60617",
      "générateur de signaux, source de signal, générateur de fonctions, sinus, signal carré, signal de test, CEI 60617"),
    [(20, 5, "R")],
    [rect(0, 1, 15, 9), line((15, 5), (20, 5)), text("G", 3.4, 5, 3.2), WAVES],
    choices=[Choice("Waveform", T("Signalform", "Waveform", "Forma de onda", "Forma d'onda", "Forme d'onde"),
                    T("Sinus, Rechteck, Dreieck, Sägezahn oder Impuls", "Sine, square, triangle, sawtooth or pulse",
                      "Senoidal, cuadrada, triangular, diente de sierra o impulso", "Sinusoidale, quadra, triangolare, a dente di sega o impulso",
                      "Sinusoïdale, carrée, triangulaire, en dents de scie ou impulsion"),
                    [T("Sinus", "Sine", "Senoidal", "Sinusoidale", "Sinusoïdale"),
                     T("Rechteck", "Square", "Cuadrada", "Quadra", "Carrée"),
                     T("Dreieck", "Triangle", "Triangular", "Triangolare", "Triangulaire"),
                     T("Sägezahn", "Sawtooth", "Diente de sierra", "Dente di sega", "Dents de scie"),
                     T("Impuls", "Pulse", "Impulso", "Impulso", "Impulsion")])],
    comment="Signalgenerator (IEC 60617-2/-10, Generator mit der Signalform): Rechteck 15 x 8 mm mit G und der\n"
            "Signalform, der Ausgang rechts in Signalrichtung (wie der Taktgeber der Logik).  Signalform im\n"
            "Kontextmenü: Sinus, Rechteck, Dreieck, Sägezahn, Impuls.  Visios „Signalgenerator“.",
))

# ---------------------------------------------------------------- relay contact, horizontal (IEC 60617-7)
add(Sym(
    "Relay contact", "relay_contact", 20, 10,
    T("Relaiskontakt", "Relay contact", "Contacto de relé", "Contatto di relè", "Contact de relais"),
    T("Relaiskontakt nach IEC 60617-7, waagrecht in Signalrichtung: Schließer, Öffner oder Wechsler; auch verzögert.",
      "Relay contact to IEC 60617-7, horizontal in the direction of the signal: make, break or change-over contact; also delayed.",
      "Contacto de relé según IEC 60617-7, horizontal en el sentido de la señal: cierre, apertura o conmutado; también retardado.",
      "Contatto di relè secondo IEC 60617-7, orizzontale nel verso del segnale: chiusura, apertura o scambio; anche ritardato.",
      "Contact de relais selon la CEI 60617-7, horizontal dans le sens du signal : fermeture, ouverture ou inverseur ; aussi temporisé."),
    T("Relaiskontakt, Kontakt, Schließer, Öffner, Wechsler, waagrecht, Funktionsplan, IEC 60617-7",
      "relay contact, contact, make contact, break contact, change-over, horizontal, function diagram, IEC 60617-7",
      "contacto de relé, contacto, cierre, apertura, conmutado, horizontal, esquema funcional, IEC 60617-7",
      "contatto di relè, contatto, chiusura, apertura, scambio, orizzontale, schema funzionale, IEC 60617-7",
      "contact de relais, contact, fermeture, ouverture, inverseur, horizontal, schéma fonctionnel, CEI 60617-7"),
    # the change-over's break side at the top right, its make side at the bottom right; otherwise both on
    # the right terminal
    [(0, 5, "L"),
     ("raw", "Width", "IF(User.Contact=2,Height,Height*0.5)", "-1", "0"),
     ("raw", "Width", "IF(User.Contact=2,0,Height*0.5)", "-1", "0")],
    turn([make(5, show="User.Contact=0"), brk(5, show="User.Contact=1"), changeover(5, show="User.Contact=2"), delay_marks(5)], 10),
    choices=[CONTACT3, DELAY],
    comment="Relaiskontakt (IEC 60617-7), waagrecht in Signalrichtung: der Kontakt aus Schalter und Relais eine\n"
            "Vierteldrehung nach rechts gedreht, Kasten 20 x 10 mm, Anschlüsse links und rechts auf halber Höhe, das\n"
            "Kontaktstück steigt nach rechts.  Kontakt (Schließer, Öffner, Wechsler) und Verzögerung im Kontextmenü;\n"
            "beim Wechsler liegt der Öffner rechts oben (Punkt 2), der Schließer rechts unten (Punkt 3), sonst liegen\n"
            "beide auf dem rechten Anschluss.  Visios „Relaiskontakt“.",
))

# ---------------------------------------------------------------- relay coil, horizontal (IEC 60617-7)
add(Sym(
    "Relay coil", "relay_coil", 20, 10,
    T("Relaisspule", "Relay coil", "Bobina de relé", "Bobina di relè", "Bobine de relais"),
    T("Relaisspule nach IEC 60617-7, waagrecht in Signalrichtung: das Rechteck quer zur Leitung.",
      "Relay coil to IEC 60617-7, horizontal in the direction of the signal: the rectangle across the line.",
      "Bobina de relé según IEC 60617-7, horizontal en el sentido de la señal: el rectángulo transversal a la línea.",
      "Bobina di relè secondo IEC 60617-7, orizzontale nel verso del segnale: il rettangolo trasversale alla linea.",
      "Bobine de relais selon la CEI 60617-7, horizontale dans le sens du signal : le rectangle en travers de la ligne."),
    T("Relaisspule, Spule, Relais, Schütz, Antrieb, waagrecht, IEC 60617-7",
      "relay coil, coil, relay, contactor, operating device, horizontal, IEC 60617-7",
      "bobina de relé, bobina, relé, contactor, accionamiento, horizontal, IEC 60617-7",
      "bobina di relè, bobina, relè, contattore, azionamento, orizzontale, IEC 60617-7",
      "bobine de relais, bobine, relais, contacteur, organe de commande, horizontal, CEI 60617-7"),
    H2,
    [rect(7.5, 0.5, 12.5, 9.5), line((0, 5), (7.5, 5)), line((12.5, 5), (20, 5))],
    comment="Relaisspule, Antrieb (IEC 60617-7), waagrecht in Signalrichtung: Rechteck 5 x 9 mm quer zur Leitung,\n"
            "Anschlüsse links und rechts auf halber Höhe.  Visios „Relaisspule“.",
))

# ---------------------------------------------------------------- switch, horizontal (IEC 60617-7)
# the upright manual switch of a box 20 x 20 (contact at x 15, link to the left at the blade's middle)
# turned: the line at y 5, the link up from (10.1, 6.8) to y 15.6
YA1 = 15.6
sw = turn([make(15, show="User.Contact=0"), brk(15, show="User.Contact=1"), changeover(15, show="User.Contact=2")], 20)
sw += [dashed(BM, (BM[0], YA1)), actuator(YA1, 0, lambda k: f"User.Actuator={k}")]
add(Sym(
    "Switch", "switch", 20, 20,
    T("Schalter", "Switch", "Interruptor", "Interruttore", "Interrupteur"),
    T("Handbetätigter Schalter nach IEC 60617-7, waagrecht in Signalrichtung: Kontakt mit Wirkverbindung und Betätigung nach oben.",
      "Manually operated switch to IEC 60617-7, horizontal in the direction of the signal: a contact with the mechanical link and the actuator above.",
      "Interruptor manual según IEC 60617-7, horizontal en el sentido de la señal: contacto con enlace mecánico y accionamiento arriba.",
      "Interruttore manuale secondo IEC 60617-7, orizzontale nel verso del segnale: contatto con collegamento meccanico e azionamento in alto.",
      "Interrupteur manuel selon la CEI 60617-7, horizontal dans le sens du signal : contact avec liaison mécanique et commande en haut."),
    T("Schalter, Handschalter, Taster, Schließer, Öffner, Umschalter, waagrecht, IEC 60617-7",
      "switch, manual switch, push-button, make contact, break contact, change-over, horizontal, IEC 60617-7",
      "interruptor, interruptor manual, pulsador, cierre, apertura, conmutador, horizontal, IEC 60617-7",
      "interruttore, interruttore manuale, pulsante, chiusura, apertura, deviatore, orizzontale, IEC 60617-7",
      "interrupteur, interrupteur manuel, bouton-poussoir, fermeture, ouverture, inverseur, horizontal, CEI 60617-7"),
    [(0, 5, "L"),
     ("raw", "Width", "IF(User.Contact=2,Height*0.5,Height*0.25)", "-1", "0"),
     ("raw", "Width", "IF(User.Contact=2,0,Height*0.25)", "-1", "0")],
    sw,
    choices=[CONTACT3, ACTUATOR],
    comment="Schalter, handbetätigt (IEC 60617-7 mit der Betätigung aus IEC 60617-2), waagrecht in Signalrichtung:\n"
            "Kasten 20 x 20 mm, die Leitung auf y 5 (Anschlüsse links und rechts), die gestrichelte Wirkverbindung\n"
            "vom Kontaktstück senkrecht nach oben zur Betätigung (Querstrich = allgemein, Klammer = Drücken).\n"
            "Kontakt (Schließer, Öffner, Wechsler) und Betätigung im Kontextmenü; beim Wechsler liegt der Öffner\n"
            "rechts bei y 10 (Punkt 2), der Schließer rechts unten (Punkt 3).  Visios „Schalter“.",
))

# ---------------------------------------------------------------- ganged switch, horizontal (IEC 60617-7)
# two or three contacts 10 mm apart on the lines y 5, 15 (, 25), the link from the lowest blade up to
# the actuator 10.6 mm above the top line; the box 30 or 40 mm high, the drawing fixed to the bottom
WG = 20
POLES = "User.Poles"
gang = []
for k in range(3):
    show = None if k < 2 else f"{POLES}=1"
    for c, cont in ((0, make), (1, brk)):
        cond = f"User.Contact={c}" if show is None else f"AND(User.Contact={c},{show})"
        gang += shift(turn([cont(5, show=cond)], 10), 10 * k)
for p, ya in ((0, 25.6), (1, 35.6)):
    gang += [dashed(BM, (BM[0], ya), show=f"{POLES}={p}"),
             actuator(ya, 0, lambda k, p=p: f"AND(User.Actuator={k},{POLES}={p})")]
add(Sym(
    "Ganged switch", "ganged_switch", WG, 30,
    T("Verbundschalter", "Ganged switch", "Interruptor múltiple", "Interruttore multipolare", "Interrupteur multipolaire"),
    T("Mehrpoliger Schalter nach IEC 60617-7, waagrecht: zwei oder drei Kontakte übereinander auf einer Wirkverbindung mit Handbetätigung.",
      "Multi-pole switch to IEC 60617-7, horizontal: two or three contacts one above the other on one mechanical link with manual operation.",
      "Interruptor multipolar según IEC 60617-7, horizontal: dos o tres contactos superpuestos en un enlace mecánico con accionamiento manual.",
      "Interruttore multipolare secondo IEC 60617-7, orizzontale: due o tre contatti sovrapposti su un collegamento meccanico con azionamento manuale.",
      "Interrupteur multipolaire selon la CEI 60617-7, horizontal : deux ou trois contacts superposés sur une liaison mécanique à commande manuelle."),
    T("Verbundschalter, mehrpolig, zweipolig, dreipolig, Wirkverbindung, Schalter, IEC 60617-7",
      "ganged switch, multi-pole, two-pole, three-pole, mechanical link, switch, IEC 60617-7",
      "interruptor múltiple, multipolar, bipolar, tripolar, enlace mecánico, interruptor, IEC 60617-7",
      "interruttore multipolare, bipolare, tripolare, collegamento meccanico, comando congiunto, interruttore, IEC 60617-7",
      "interrupteur multipolaire, bipolaire, tripolaire, liaison mécanique, commande jumelée, interrupteur, CEI 60617-7"),
    # pole by pole: left, right; the third pole's points lie on the second while it has two
    [(0, "Width*0.25", "L"), (WG, "Width*0.25", "R"), (0, "Width*0.75", "L"), (WG, "Width*0.75", "R"),
     (0, f"IF({POLES}=1,Width*1.25,Width*0.75)", "L"), (WG, f"IF({POLES}=1,Width*1.25,Width*0.75)", "R")],
    bottom(flat(gang), WG),
    choices=[Choice("Poles", T("Pole", "Poles", "Polos", "Poli", "Pôles"),
                    T("Zwei oder drei Kontakte (der Schalter wächst mit)", "Two or three contacts (the switch grows with them)",
                      "Dos o tres contactos (el interruptor crece con ellos)", "Due o tre contatti (l'interruttore cresce con essi)",
                      "Deux ou trois contacts (l'interrupteur grandit avec eux)"),
                    [T("Zweipolig", "Two-pole", "Bipolar", "Bipolare", "Bipolaire"),
                     T("Dreipolig", "Three-pole", "Tripolar", "Tripolare", "Tripolaire")]),
             CONTACT, ACTUATOR],
    height="Width*1.5+Width*0.5*User.Poles",
    comment="Verbundschalter, mehrpoliger Schalter (IEC 60617-7 mit IEC 60617-2), waagrecht in Signalrichtung: zwei\n"
            "oder drei Kontakte im Abstand 10 mm übereinander (Leitungen auf y 5, 15, 25), die gestrichelte\n"
            "Wirkverbindung durch alle Kontaktstücke nach oben zur Betätigung.  Kasten 20 x 30 mm, dreipolig 20 x 40\n"
            "(die Höhe folgt der Wahl, die Zeichnung hängt am unteren Rand).  Pole, Kontakt (Schließer, Öffner) und\n"
            "Betätigung im Kontextmenü; zweipolig liegen die Punkte 5 und 6 auf 3 und 4.  Visios „Verbundschalter“.",
))

# ---------------------------------------------------------------- amplifier, horizontal (IEC 60617-10)
add(Sym(
    "Amplifier", "amplifier", 20, 10,
    T("Verstärker", "Amplifier", "Amplificador", "Amplificatore", "Amplificateur"),
    T("Verstärker nach IEC 60617-10, waagrecht: ein Dreieck, die Spitze in Signalrichtung; auch einstellbar.",
      "Amplifier to IEC 60617-10, horizontal: a triangle, its point in the direction of the signal; also variable.",
      "Amplificador según IEC 60617-10, horizontal: un triángulo con la punta en el sentido de la señal; también ajustable.",
      "Amplificatore secondo IEC 60617-10, orizzontale: un triangolo con la punta nel verso del segnale; anche regolabile.",
      "Amplificateur selon la CEI 60617-10, horizontal : un triangle, la pointe dans le sens du signal ; aussi réglable."),
    T("Verstärker, Dreieck, Signal, Signalrichtung, einstellbar, Funktionsplan, IEC 60617-10",
      "amplifier, triangle, signal, signal direction, variable gain, function diagram, IEC 60617-10",
      "amplificador, triángulo, señal, sentido de la señal, ganancia ajustable, IEC 60617-10",
      "amplificatore, triangolo, segnale, verso del segnale, guadagno regolabile, IEC 60617-10",
      "amplificateur, triangle, signal, sens du signal, gain réglable, CEI 60617-10"),
    H2,
    [body((5, 0.8), (15, 5), (5, 9.2)), line((0, 5), (5, 5)), line((15, 5), (20, 5)),
     line((4.5, 0.6), (13.6, 9.4), show="User.Variable=1"), line((12.2, 9.6), (13.6, 9.4), (13.4, 8.0), show="User.Variable=1")],
    choices=[VARIABLE],
    comment="Verstärker (IEC 60617-10): Dreieck 10 x 8,4 mm, die Spitze in Signalrichtung nach rechts, wie der\n"
            "Verstärker der Baugruppen; einstellbar (Kontextmenü) mit dem Pfeil schräg durch.  Visios „Verstärker“.",
))

# ---------------------------------------------------------------- signal flow line (IEC 60617-2)
# a straight 1D line (as the conductors of sym_paths.py): 6 mm across, the line on y 3; the arrowheads
# keep their size (lengths in shares of the line's thickness, Height)
HL = 6.0
YL = 3.0
AL, AW = 2.6, 1.9    # arrowhead length and width
_b = f"Height*{n(AL / HL)}"
flow = [Item("line", Path([("M", 0, YL), ("L", "Width", YL)])),
        Item("ink", Path([("M", "Width", YL), ("L", f"Width-{_b}", r3(YL + AW / 2)), ("L", f"Width-{_b}", r3(YL - AW / 2))], True)),
        Item("ink", Path([("M", 0, YL), ("L", _b, r3(YL + AW / 2)), ("L", _b, r3(YL - AW / 2))], True), "User.Direction=1")]
add(Sym(
    "Signal flow", "signal_flow", 20, HL,
    T("Signalflusslinie", "Signal flow line", "Línea de flujo de señal", "Linea di flusso del segnale", "Ligne de flux de signal"),
    T("Gerade Linie mit dem Pfeil der Wirkrichtung (Signalfluss) nach IEC 60617-2: eine Richtung oder beide Richtungen; die Enden kleben an Anschlüssen.",
      "A straight line with the arrow of the direction of flow (signal flow) to IEC 60617-2: one direction or both directions; the ends glue to terminals.",
      "Línea recta con la flecha del sentido de flujo (flujo de señal) según IEC 60617-2: un sentido o ambos sentidos; los extremos se pegan a los terminales.",
      "Linea retta con la freccia del verso di flusso (flusso del segnale) secondo IEC 60617-2: un verso o entrambi i versi; le estremità si incollano ai terminali.",
      "Ligne droite avec la flèche du sens de propagation (flux de signal) selon la CEI 60617-2 : un sens ou les deux sens ; les extrémités se collent aux bornes."),
    T("Signalfluss, Wirkrichtung, Pfeil, Wirkungslinie, Signalrichtung, Energiefluss, IEC 60617-2",
      "signal flow, direction of flow, arrow, flow line, propagation, energy flow, IEC 60617-2",
      "flujo de señal, sentido de flujo, flecha, línea de flujo, propagación, flujo de energía, IEC 60617-2",
      "flusso del segnale, verso di flusso, freccia, linea di flusso, propagazione, flusso di energia, IEC 60617-2",
      "flux de signal, sens de propagation, flèche, ligne de flux, propagation, flux d'énergie, CEI 60617-2"),
    [], flow, kind="line1d", objtype=0,
    choices=[Choice("Direction", T("Richtung", "Direction", "Sentido", "Verso", "Sens"),
                    T("Eine Richtung oder beide Richtungen (nicht gleichzeitig)", "One direction or both directions (not simultaneously)",
                      "Un sentido o ambos sentidos (no simultáneamente)", "Un verso o entrambi i versi (non contemporaneamente)",
                      "Un sens ou les deux sens (non simultanément)"),
                    [T("Eine Richtung", "One direction", "Un sentido", "Un verso", "Un sens"),
                     T("Beide Richtungen", "Both directions", "Ambos sentidos", "Entrambi i versi", "Les deux sens")])],
    comment="Signalflusslinie (IEC 60617-2, Wirkrichtung: Ausbreitung, Energie- oder Signalfluss): eine gerade Linie\n"
            "(1D, die Enden kleben an Anschlüssen) mit einer vollen Pfeilspitze 2,6 mm am Ende; Richtung im\n"
            "Kontextmenü: eine Richtung oder beide Richtungen (nicht gleichzeitig: Spitzen an beiden Enden).  Für\n"
            "Wartungs- und Funktionspläne zwischen den Blöcken.  Unsicher: beide Richtungen gleichzeitig (zwei\n"
            "gegenläufige Pfeile) passt nicht auf eine Linie und fehlt.",
))

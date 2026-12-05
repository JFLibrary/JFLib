# sym_logic2.py -- (JD35) more symbols of "Analoge und digitale Logik" (stencils/elec_logic, SH-057) for
# make_electrical.py: the marks of binary elements after IEC 60617-12 and the analogue computing elements
# after IEC 60617-13 in their DIN EN form (F14), drawn anew.  Port and waveform have no symbol in any
# norm: plain own depictions.  Coordinates in mm inside the box (x right, y up); boxes multiples of 10 mm,
# terminals on the 5 mm grid.  Qualifiers (∫, Σ, Π, ÷, ▷, f(x)) from the stroke font (strokes.py).
#
# Visio's "Positionaler Servo" (a servo with feedback) has no counterpart in IEC 60617-13 and is not drawn.
#
# Masters whose height follows a choice (integrator, summer) count their y in shares of the width
# (30 mm): ft, fb and fmid give the formulas, at_top/at_bottom/at_mid move drawn items there.  The
# helpers and the negation (also in "Integrierte Schaltkreise") are used by sym_ic.py and sym_ic2.py.

import math

from make_electrical import T, Sym, Choice, Item, Path, line, rect, circle, body, arrow, share
from strokes import text
from blocks import LANG_NUM, KIND, INPUTS, INPUTS_PROMPT

SYMBOLS = []
CAT = "Electrical;Logic"


def add(s, cat=CAT):
    s.categories = cat
    SYMBOLS.append(s)
    return s


Q = 3.0    # cap height of a qualifier
QB = 3.6   # a qualifier with several signs (▷−1)
Q1 = 4.6   # a single large qualifier (Σ, Π, ÷, k); the integral sign higher still
L = 2.2    # pin labels


# ---------------------------------------------------------------- formula coordinates
def _w(w, d):
    return f"Width*{share(abs(d), w)}"


def ft(w, d):
    """d mm below the top edge (w the width in mm)"""
    if abs(d) < 1e-9:
        return "Height"
    return f"Height-{_w(w, d)}" if d > 0 else f"Height+{_w(w, d)}"


def fb(w, y):
    """y mm above the bottom edge"""
    if abs(y) < 1e-9:
        return "0"
    return _w(w, y) if y > 0 else f"-{_w(w, y)}"


def fmid(w, d):
    """d mm above the middle"""
    if abs(d) < 1e-9:
        return "Height*0.5"
    return f"Height*0.5+{_w(w, d)}" if d > 0 else f"Height*0.5-{_w(w, d)}"


def ymap(items, f):
    """the items with every numeric y replaced by f(y)"""
    out = []
    for it in items:
        g = it.fig
        if isinstance(g, tuple):
            _, cx, cy, r = g
            out.append(Item(it.kind, ("circle", cx, cy if isinstance(cy, str) else f(cy), r), it.show))
            continue
        segs = []
        for sg in g.segs:
            if sg[0] in ("M", "L"):
                segs.append((sg[0], sg[1], sg[2] if isinstance(sg[2], str) else f(sg[2])))
            else:
                segs.append(("A", sg[1], sg[2] if isinstance(sg[2], str) else f(sg[2]), sg[3],
                             sg[4] if isinstance(sg[4], str) else f(sg[4])))
        out.append(Item(it.kind, Path(segs, g.closed), it.show))
    return out


def at_top(items, w, h0):
    """items drawn for a box h0 mm high, fixed to the top edge"""
    return ymap(items, lambda y: ft(w, h0 - y))


def at_bottom(items, w):
    return ymap(items, lambda y: fb(w, y))


def at_mid(items, w, yc):
    """items drawn around the line yc, fixed to the middle"""
    return ymap(items, lambda y: fmid(w, y - yc))


def both(a, b):
    """two show conditions together"""
    if a is None:
        return b
    if b is None:
        return a
    return f"AND({a},{b})"


def hline(x0, x1, y, show=None):
    return Item("line", Path([("M", x0, y), ("L", x1, y)]), show)


def dashed(p0, p1, dash=1.0, gap=0.7, show=None):
    """a dashed line from p0 to p1 as short strokes"""
    dx, dy = p1[0] - p0[0], p1[1] - p0[1]
    d = math.hypot(dx, dy)
    out, t = [], 0.0
    while t < d - 1e-6:
        e = min(t + dash, d)
        out.append(line((round(p0[0] + dx * t / d, 3), round(p0[1] + dy * t / d, 3)),
                        (round(p0[0] + dx * e / d, 3), round(p0[1] + dy * e / d, 3)), show=show))
        t = e + gap
    return out


# ---------------------------------------------------------------- negation (IEC 60617-12)
NEG_KIND = Choice("Kind", KIND,
                  T("Negationskreis oder Polaritätsindikator (L-aktiv)", "Negation circle or polarity indicator (active low)",
                    "Círculo de negación o indicador de polaridad (activo en bajo)",
                    "Cerchio di negazione o indicatore di polarità (attivo basso)",
                    "Cercle de négation ou indicateur de polarité (actif à l'état bas)"),
                  [T("Negation", "Negation", "Negación", "Negazione", "Négation"),
                   T("Polaritätsindikator", "Polarity indicator", "Indicador de polaridad", "Indicatore di polarità",
                     "Indicateur de polarité")])
NEG_PORT = Choice("Port", T("Anschluss", "Terminal", "Terminal", "Terminale", "Borne"),
                  T("Am Ausgang (das Kennzeichen links am Glied) oder am Eingang (rechts am Glied)",
                    "At an output (the mark on the left, at the element) or at an input (on the right)",
                    "En una salida (la marca a la izquierda, junto al elemento) o en una entrada (a la derecha)",
                    "Su un'uscita (il segno a sinistra, presso l'elemento) o su un ingresso (a destra)",
                    "À une sortie (la marque à gauche, contre l'élément) ou à une entrée (à droite)"),
                  [T("Ausgang", "Output", "Salida", "Uscita", "Sortie"),
                   T("Eingang", "Input", "Entrada", "Ingresso", "Entrée")])


def negation_sym():
    """the negation mark as a master of its own (logic and IC stencils)"""
    n_out, n_in = "AND(User.Kind=0,User.Port=0)", "AND(User.Kind=0,User.Port=1)"
    p_out, p_in = "AND(User.Kind=1,User.Port=0)", "AND(User.Kind=1,User.Port=1)"
    d = [circle(0.8, 5, 0.8, kind="line", show=n_out), line((1.6, 5), (10, 5), show=n_out),
         line((0, 5), (8.4, 5), show=n_in), circle(9.2, 5, 0.8, kind="line", show=n_in),
         line((0, 5), (10, 5), show="User.Kind=1"),
         line((0, 5), (0, 6.6), (3.2, 5), show=p_out),
         line((10, 5), (10, 6.6), (6.8, 5), show=p_in)]
    return Sym(
        "Negation", "negation", 10, 10,
        T("Negation", "Negation indicator", "Indicador de negación", "Indicatore di negazione", "Indicateur de négation"),
        T("Negationskreis nach IEC 60617-12 zum Ansetzen an einen Ein- oder Ausgang; auch als Polaritätsindikator (L-aktiv).",
          "Negation circle to IEC 60617-12 to set at an input or output; also as a polarity indicator (active low).",
          "Círculo de negación según IEC 60617-12 para colocar en una entrada o salida; también como indicador de polaridad (activo en bajo).",
          "Cerchio di negazione secondo IEC 60617-12 da applicare a un ingresso o a un'uscita; anche come indicatore di polarità (attivo basso).",
          "Cercle de négation selon la CEI 60617-12 à placer sur une entrée ou une sortie ; aussi en indicateur de polarité (actif à l'état bas)."),
        T("Negation, Negationskreis, invertiert, negierter Anschluss, Polaritätsindikator, L-aktiv, Negativer Logikpunkt, IEC 60617-12",
          "negation, negation circle, inverted, negated terminal, polarity indicator, active low, bubble, IEC 60617-12",
          "negación, círculo de negación, invertido, terminal negado, indicador de polaridad, activo en bajo, IEC 60617-12",
          "negazione, cerchio di negazione, invertito, terminale negato, indicatore di polarità, attivo basso, IEC 60617-12",
          "négation, cercle de négation, inversé, borne inversée, indicateur de polarité, actif bas, CEI 60617-12"),
        [(0, 5, "L"), (10, 5, "R")], d,
        choices=[NEG_KIND, NEG_PORT],
        comment="Negation (IEC 60617-12, Negation am Eingang/Ausgang): Kreis 1,6 mm am Rand des Kastens 10 x 10 mm,\n"
                "die Leitung weiter zum anderen Anschluss; am Ausgang sitzt der Kreis links (am Glied), am Eingang rechts.\n"
                "Art im Kontextmenü: Negationskreis oder Polaritätsindikator (rechtwinkliges Dreieck auf der Leitung,\n"
                "senkrechte Seite am Umriss, L-aktiv).  Anschlüsse links und rechts auf halber Höhe.  Visios\n"
                "„Negativer Logikpunkt“.",
    )


add(negation_sym())

# ---------------------------------------------------------------- I/O port (own depiction)
PORT_FORMS = [
    [(1, 2.5), (11, 2.5), (14, 5), (11, 7.5), (1, 7.5)],            # input: points into the circuit
    [(4, 2.5), (14, 2.5), (14, 7.5), (4, 7.5), (1, 5)],             # output: points out of it
    [(1, 5), (4, 2.5), (11, 2.5), (14, 5), (11, 7.5), (4, 7.5)],    # both ways
]
add(Sym(
    "I/O port", "io_port", 20, 10,
    T("E/A-Anschluss", "I/O port", "Puerto de E/S", "Porta di I/O", "Port d'E/S"),
    T("Ein- oder Ausgang einer Schaltung als Fahne mit der Signalrichtung; der Anschluss rechts.",
      "Input or output of a circuit as a flag showing the signal direction; the terminal on the right.",
      "Entrada o salida de un circuito como bandera con el sentido de la señal; el terminal a la derecha.",
      "Ingresso o uscita di un circuito come bandierina con il verso del segnale; il terminale a destra.",
      "Entrée ou sortie d'un circuit en drapeau indiquant le sens du signal ; la borne à droite."),
    T("Port, E/A, Eingang, Ausgang, Signal, Anschluss, Schnittstelle, Signalname",
      "port, I/O, input, output, signal, terminal, interface, net label",
      "puerto, E/S, entrada, salida, señal, terminal, interfaz",
      "porta, I/O, ingresso, uscita, segnale, terminale, interfaccia",
      "port, E/S, entrée, sortie, signal, borne, interface"),
    [(20, 5, "R")],
    [body(*pts, show=f"User.Direction={k}") for k, pts in enumerate(PORT_FORMS)] + [line((14, 5), (20, 5))],
    choices=[Choice("Direction", T("Richtung", "Direction", "Sentido", "Direzione", "Sens"),
                    T("Signal in die Schaltung, aus ihr heraus oder in beide Richtungen", "Signal into the circuit, out of it or both ways",
                      "Señal hacia el circuito, desde él o en ambos sentidos", "Segnale verso il circuito, da esso o in entrambi i versi",
                      "Signal vers le circuit, hors de lui ou dans les deux sens"),
                    [T("Eingang", "Input", "Entrada", "Ingresso", "Entrée"),
                     T("Ausgang", "Output", "Salida", "Uscita", "Sortie"),
                     T("Ein-/Ausgang", "Bidirectional", "Bidireccional", "Bidirezionale", "Bidirectionnel")])],
    comment="E/A-Anschluss: eigene Darstellung (keine Norm hat ein Symbol), eine Fahne 13 x 5 mm im Kasten 20 x 10 mm,\n"
            "die Spitze in Signalrichtung, der Anschluss rechts auf halber Höhe.  Richtung im Kontextmenü: Eingang\n"
            "(Spitze zur Schaltung), Ausgang (Spitze nach außen), Ein-/Ausgang (zwei Spitzen).  Visios „E/A-Port“.",
))

# ---------------------------------------------------------------- signal waveform (own depiction)
def _sine():
    return [(round(1 + i * 0.5, 3), round(5 + 3 * math.sin(2 * math.pi * i * 0.5 / 11.2), 3)) for i in range(57)]


WAVES = [
    [(1, 2), (3, 2), (3, 8), (7, 8), (7, 2), (11, 2), (11, 8), (15, 8), (15, 2), (19, 2), (19, 8), (23, 8), (23, 2),
     (27, 2), (27, 8), (29, 8)],
    _sine(),
    [(1, 2), (4, 2), (4, 8), (5.5, 8), (5.5, 2), (11, 2), (11, 8), (12.5, 8), (12.5, 2), (18, 2), (18, 8), (19.5, 8),
     (19.5, 2), (25, 2), (25, 8), (26.5, 8), (26.5, 2), (29, 2)],
    [(1, 2), (8, 8), (15, 2), (22, 8), (29, 2)],
    [(1, 2), (8, 8), (8, 2), (15, 8), (15, 2), (22, 8), (22, 2), (29, 8)],
]
add(Sym(
    "Signal waveform", "signal_waveform", 30, 10,
    T("Signalverlauf", "Signal waveform", "Forma de onda", "Forma d'onda", "Forme d'onde"),
    T("Verlauf eines Signals zum Beschriften von Leitungen: Rechteck, Sinus, Impulse, Dreieck oder Sägezahn.",
      "Waveform of a signal to annotate lines: square, sine, pulses, triangle or sawtooth.",
      "Forma de una señal para anotar líneas: cuadrada, senoidal, impulsos, triangular o diente de sierra.",
      "Forma di un segnale per annotare le linee: quadra, sinusoidale, impulsi, triangolare o a dente di sega.",
      "Forme d'un signal pour annoter les lignes : carré, sinus, impulsions, triangle ou dent de scie."),
    T("Signal, Signalverlauf, Kurvenform, Rechteck, Sinus, Impuls, Dreieck, Sägezahn",
      "signal, waveform, wave, square wave, sine, pulse, triangle, sawtooth",
      "señal, forma de onda, onda cuadrada, senoidal, impulso, triangular, diente de sierra",
      "segnale, forma d'onda, onda quadra, sinusoide, impulso, triangolare, dente di sega",
      "signal, forme d'onde, signal carré, sinus, impulsion, triangle, dent de scie"),
    [], [line(*pts, show=f"User.Form={k}") for k, pts in enumerate(WAVES)],
    choices=[Choice("Form", T("Form", "Shape", "Forma", "Forma", "Forme"),
                    T("Kurvenform des Signals", "Shape of the signal", "Forma de la señal", "Forma del segnale", "Forme du signal"),
                    [T("Rechteck", "Square", "Cuadrada", "Quadra", "Carré"),
                     T("Sinus", "Sine", "Senoidal", "Sinusoidale", "Sinus"),
                     T("Impulse", "Pulses", "Impulsos", "Impulsi", "Impulsions"),
                     T("Dreieck", "Triangle", "Triangular", "Triangolare", "Triangle"),
                     T("Sägezahn", "Sawtooth", "Diente de sierra", "Dente di sega", "Dent de scie")])],
    objtype=0,
    comment="Signalverlauf: eigene Darstellung (keine Norm hat ein Symbol), eine Kurve 28 x 6 mm im Kasten 30 x 10 mm,\n"
            "ohne Anschlüsse, zum Anlegen an eine Leitung.  Form im Kontextmenü: Rechteck, Sinus, Impulse, Dreieck,\n"
            "Sägezahn.  Visios „Signalwelle“.",
))

# ---------------------------------------------------------------- analogue elements, common parts (IEC 60617-13)
# box 30 x 20 mm, the element 20 x 18 mm as the operational amplifier (sym_logic.py), input left in the
# middle, output right in the middle
BOX = [rect(5, 1, 25, 19)]
ONE_IN = [(0, 10, "L"), (30, 10, "R")]
LEADS = [line((0, 10), (5, 10)), line((25, 10), (30, 10))]

add(Sym(
    "Function generator", "function_generator", 30, 20,
    T("Funktionsgeber", "Function generator", "Generador de funciones", "Generatore di funzioni", "Générateur de fonction"),
    T("Funktionsgeber nach IEC 60617-13: das Ausgangssignal ist eine Funktion f(x) des Eingangs, wahlweise f(x,y) zweier Eingänge.",
      "Function generator to IEC 60617-13: the output is a function f(x) of the input, or f(x,y) of two inputs.",
      "Generador de funciones según IEC 60617-13: la salida es una función f(x) de la entrada, o f(x,y) de dos entradas.",
      "Generatore di funzioni secondo IEC 60617-13: l'uscita è una funzione f(x) dell'ingresso, o f(x,y) di due ingressi.",
      "Générateur de fonction selon la CEI 60617-13 : la sortie est une fonction f(x) de l'entrée, ou f(x,y) de deux entrées."),
    T("Funktionsgeber, Funktionsgenerator, Funktion, f(x), Kennlinie, Analogrechner, IEC 60617-13",
      "function generator, function, f(x), characteristic, analogue computer, IEC 60617-13",
      "generador de funciones, función, f(x), característica, calculador analógico, IEC 60617-13",
      "generatore di funzioni, funzione, f(x), caratteristica, calcolatore analogico, IEC 60617-13",
      "générateur de fonction, fonction, f(x), caractéristique, calculateur analogique, CEI 60617-13"),
    [("raw", "0", "IF(User.Inputs=1,Height*0.75,Height*0.5)", "1", "0"),
     ("raw", "0", "IF(User.Inputs=1,Height*0.25,Height*0.5)", "1", "0"), (30, 10, "R")],
    BOX + [line((0, 10), (5, 10), show="User.Inputs=0"), line((0, 15), (5, 15), show="User.Inputs=1"),
           line((0, 5), (5, 5), show="User.Inputs=1"), line((25, 10), (30, 10)),
           text("f(x)", 15, 10, Q, show="User.Inputs=0"), text("f(x,y)", 15, 10, Q, show="User.Inputs=1")],
    choices=[Choice("Inputs", INPUTS, T("Ein Eingang f(x) oder zwei f(x,y)", "One input f(x) or two f(x,y)", "Una entrada f(x) o dos f(x,y)",
                                        "Un ingresso f(x) o due f(x,y)", "Une entrée f(x) ou deux f(x,y)"),
                    [LANG_NUM("1"), LANG_NUM("2")])],
    comment="Funktionsgeber (IEC 60617-13): Rechteck 20 x 18 mm mit dem Kennzeichen f(x); Eingänge im Kontextmenü:\n"
            "einer (links in der Mitte) oder zwei (bei 15 und 5 mm, Kennzeichen f(x,y)); ein nicht gezeigter Eingang\n"
            "hat seinen Punkt auf dem ersten.  Visios „Funktionsgenerator“ und „Funktionsgenerator 2“.",
))

GAINS = [("▷", T("Allgemein", "General", "General", "Generale", "Général")),
         ("▷1", T("Verstärkung 1", "Gain 1", "Ganancia 1", "Guadagno 1", "Gain 1")),
         ("▷−1", T("Umkehrverstärker (−1)", "Inverting (−1)", "Inversor (−1)", "Invertente (−1)", "Inverseur (−1)"))]
add(Sym(
    "Amplifier element", "amplifier_element", 30, 20,
    T("Verstärker (Rechenglied)", "Amplifier (computing element)", "Amplificador (elemento de cálculo)",
      "Amplificatore (elemento di calcolo)", "Amplificateur (élément de calcul)"),
    T("Verstärker als analoges Rechenglied nach IEC 60617-13: ein Kasten mit dem Dreieck, wahlweise mit dem Verstärkungsfaktor.",
      "Amplifier as an analogue computing element to IEC 60617-13: a box with the triangle, optionally with the gain.",
      "Amplificador como elemento de cálculo analógico según IEC 60617-13: un rectángulo con el triángulo, opcionalmente con la ganancia.",
      "Amplificatore come elemento di calcolo analogico secondo IEC 60617-13: un rettangolo con il triangolo, a scelta con il guadagno.",
      "Amplificateur en élément de calcul analogique selon la CEI 60617-13 : un rectangle avec le triangle, au choix avec le gain."),
    T("Verstärker, Rechenverstärker, Umkehrverstärker, Impedanzwandler, Verstärkung, analog, IEC 60617-13",
      "amplifier, computing amplifier, inverter, sign changer, buffer, gain, analogue, IEC 60617-13",
      "amplificador, amplificador inversor, inversor de signo, ganancia, analógico, IEC 60617-13",
      "amplificatore, amplificatore invertente, invertitore di segno, guadagno, analogico, IEC 60617-13",
      "amplificateur, inverseur, changeur de signe, gain, analogique, CEI 60617-13"),
    ONE_IN, BOX + LEADS + [text(q, 15, 10, QB, show=f"User.Gain={k}") for k, (q, _) in enumerate(GAINS)],
    choices=[Choice("Gain", T("Verstärkung", "Gain", "Ganancia", "Guadagno", "Gain"),
                    T("Verstärkungsfaktor im Kennzeichen", "Gain in the qualifier", "Ganancia en el símbolo", "Guadagno nel simbolo",
                      "Gain dans le symbole"), [g for _, g in GAINS])],
    comment="Verstärker als Rechenglied (IEC 60617-13): Rechteck 20 x 18 mm mit dem Kennzeichen Verstärker (Dreieck);\n"
            "im Kontextmenü mit dem Verstärkungsfaktor 1 (Impedanzwandler) oder −1 (Umkehrverstärker).  Visios\n"
            "„Verstärker“ (Verstärker-Dreieck) dieser Schablone.",
))

add(Sym(
    "Analogue/digital qualifier", "ad_qualifier", 10, 10,
    T("Kennzeichen analog/digital", "Analogue/digital qualifier", "Símbolo analógico/digital", "Simbolo analogico/digitale",
      "Symbole analogique/numérique"),
    T("Kennzeichen nach IEC 60617-12/-13 zum Setzen in Bausteine: ∩ für analoge, # für digitale Signale.",
      "Qualifier to IEC 60617-12/-13 to set into blocks: ∩ for analogue, # for digital signals.",
      "Símbolo según IEC 60617-12/-13 para colocar en bloques: ∩ para señales analógicas, # para digitales.",
      "Simbolo secondo IEC 60617-12/-13 da inserire nei blocchi: ∩ per segnali analogici, # per digitali.",
      "Symbole selon la CEI 60617-12/-13 à placer dans les blocs : ∩ pour les signaux analogiques, # pour les numériques."),
    T("Kennzeichen, analog, digital, Analogsymbol, Digitalsymbol, Signalart, IEC 60617-13",
      "qualifier, analogue, digital, analogue symbol, digital symbol, signal kind, IEC 60617-13",
      "símbolo, analógico, digital, tipo de señal, IEC 60617-13",
      "simbolo, analogico, digitale, tipo di segnale, IEC 60617-13",
      "symbole, analogique, numérique, type de signal, CEI 60617-13"),
    [], text("∩", 5, 5.5, 5, show="User.Kind=0") + text("#", 5, 5, 5, show="User.Kind=1"),
    choices=[Choice("Kind", KIND, T("Analoges oder digitales Signal", "Analogue or digital signal", "Señal analógica o digital",
                                    "Segnale analogico o digitale", "Signal analogique ou numérique"),
                    [T("Analog", "Analogue", "Analógico", "Analogico", "Analogique"),
                     T("Digital", "Digital", "Digital", "Digitale", "Numérique")])],
    objtype=0,
    comment="Kennzeichen analog (∩) und digital (#) nach IEC 60617-12/-13, 5 mm hoch in einem Kasten 10 x 10 mm,\n"
            "ohne Anschlüsse, zum Setzen in einen Baustein oder an einen Anschluss.  Art im Kontextmenü.  Visios\n"
            "„Analogsymbol“ und „Digitalsymbol“ in einem Master.",
))

ADJ = "User.Adjustable=1"
add(Sym(
    "Coefficient scaler", "coefficient_scaler", 30, 20,
    T("Koeffizientenglied", "Coefficient scaler", "Multiplicador por coeficiente", "Moltiplicatore per coefficiente",
      "Multiplicateur par coefficient"),
    T("Koeffizientenglied nach IEC 60617-13: multipliziert das Eingangssignal mit dem Faktor k; einstellbar als Koeffizienten-Potentiometer.",
      "Coefficient scaler to IEC 60617-13: multiplies the input by the factor k; adjustable as a coefficient potentiometer.",
      "Multiplicador por coeficiente según IEC 60617-13: multiplica la entrada por el factor k; ajustable como potenciómetro de coeficiente.",
      "Moltiplicatore per coefficiente secondo IEC 60617-13: moltiplica l'ingresso per il fattore k; regolabile come potenziometro di coefficiente.",
      "Multiplicateur par coefficient selon la CEI 60617-13 : multiplie l'entrée par le facteur k ; réglable en potentiomètre de coefficient."),
    T("Koeffizient, Koeffizientenglied, Faktor, Potentiometer, Funktionspotentiometer, Analogrechner, IEC 60617-13",
      "coefficient, coefficient scaler, factor, potentiometer, function potentiometer, analogue computer, IEC 60617-13",
      "coeficiente, factor, potenciómetro, potenciómetro de función, calculador analógico, IEC 60617-13",
      "coefficiente, fattore, potenziometro, potenziometro di funzione, calcolatore analogico, IEC 60617-13",
      "coefficient, facteur, potentiomètre, potentiomètre de fonction, calculateur analogique, CEI 60617-13"),
    ONE_IN,
    BOX + LEADS + text("k", 15, 10, Q1, show=f"NOT({ADJ})") + text("k", 11, 13, Q1, show=ADJ)
    + arrow((13, 3.5), (22.5, 16.5), show=ADJ),
    choices=[Choice("Adjustable", T("Einstellbar", "Adjustable", "Ajustable", "Regolabile", "Réglable"),
                    T("Mit dem Pfeil der Einstellbarkeit (IEC 60617-2)", "With the arrow of adjustability (IEC 60617-2)",
                      "Con la flecha de ajuste (IEC 60617-2)", "Con la freccia di regolazione (IEC 60617-2)",
                      "Avec la flèche de réglage (CEI 60617-2)"),
                    None, 0, T("Einstellbar", "Adjustable", "Ajustable", "Regolabile", "Réglable"))],
    comment="Koeffizientenglied (IEC 60617-13): Rechteck 20 x 18 mm mit dem Faktor k; im Kontextmenü einstellbar mit dem\n"
            "schrägen Pfeil der Einstellbarkeit (IEC 60617-2), das Koeffizienten-Potentiometer des Analogrechners.\n"
            "Visios „Funktionspotentiometer“ (Darstellung unsicher, Handprüfung).",
))

add(Sym(
    "Delay element", "delay_element", 30, 10,
    T("Verzögerungsglied", "Delay element", "Elemento de retardo", "Elemento di ritardo", "Élément de retard"),
    T("Verzögerungsglied nach IEC 60617-12: ein Kasten mit den Verzögerungen t1 (Anstieg) und t2 (Abfall).",
      "Delay element to IEC 60617-12: a box with the delays t1 (rising) and t2 (falling).",
      "Elemento de retardo según IEC 60617-12: un rectángulo con los retardos t1 (subida) y t2 (bajada).",
      "Elemento di ritardo secondo IEC 60617-12: un rettangolo con i ritardi t1 (salita) e t2 (discesa).",
      "Élément de retard selon la CEI 60617-12 : un rectangle avec les retards t1 (montée) et t2 (descente)."),
    T("Verzögerung, Verzögerungsglied, Laufzeit, Zeitglied, Totzeit, Delay, IEC 60617-12",
      "delay, delay element, delay line, timing element, dead time, IEC 60617-12",
      "retardo, elemento de retardo, línea de retardo, temporizador, IEC 60617-12",
      "ritardo, elemento di ritardo, linea di ritardo, temporizzatore, IEC 60617-12",
      "retard, élément de retard, ligne à retard, temporisation, CEI 60617-12"),
    [(0, 5, "L"), (30, 5, "R")],
    [rect(5, 1, 25, 9), line((0, 5), (5, 5)), line((25, 5), (30, 5)), line((12.6, 5), (17.4, 5))]
    + text("t1", 11.8, 5, 2.4, "r") + text("t2", 18.2, 5, 2.4, "l"),
    comment="Verzögerungsglied (IEC 60617-12): Rechteck 20 x 8 mm, innen das Kennzeichen der Verzögerung: ein Strich\n"
            "mit t1 (Verzögerung der ansteigenden Flanke) links und t2 (der abfallenden) rechts.  Eingang links,\n"
            "Ausgang rechts auf halber Höhe.  Visios „Verzögerungsglied“ (Kennzeichen unsicher, Handprüfung).",
))

add(Sym(
    "Three-step element", "three_step_element", 30, 20,
    T("Dreipunktglied", "Three-step element", "Elemento de tres posiciones", "Elemento a tre posizioni", "Élément à trois positions"),
    T("Glied mit dreistufiger Kennlinie (−, 0, +) nach IEC 60617-13, die Kennlinie im Kasten; auch als Zweipunktglied.",
      "Element with a three-step characteristic (−, 0, +) to IEC 60617-13, the characteristic in the box; also as a two-step element.",
      "Elemento con característica de tres escalones (−, 0, +) según IEC 60617-13, la característica en el rectángulo; también de dos posiciones.",
      "Elemento con caratteristica a tre gradini (−, 0, +) secondo IEC 60617-13, la caratteristica nel rettangolo; anche a due posizioni.",
      "Élément à caractéristique à trois paliers (−, 0, +) selon la CEI 60617-13, la caractéristique dans le rectangle ; aussi à deux positions."),
    T("Dreipunktglied, Zweipunktglied, Dreipunktregler, Kennlinie, Schaltglied, Totzone, IEC 60617-13",
      "three-step element, two-step element, three-position controller, characteristic, relay, dead zone, IEC 60617-13",
      "elemento de tres posiciones, dos posiciones, característica, zona muerta, IEC 60617-13",
      "elemento a tre posizioni, due posizioni, caratteristica, zona morta, IEC 60617-13",
      "élément à trois positions, deux positions, caractéristique, zone morte, CEI 60617-13"),
    ONE_IN,
    BOX + LEADS + [line((8, 10), (22, 10)), line((15, 3), (15, 17)),
                   line((8, 5), (12, 5), (12, 10), (18, 10), (18, 15), (22, 15), show="User.Kind=0"),
                   line((8, 5), (17, 5), (17, 15), (22, 15), show="User.Kind=1"),
                   line((13, 5), (13, 15), (17, 15), show="User.Kind=1")],
    choices=[Choice("Kind", KIND, T("Dreistufige oder zweistufige Kennlinie", "Three-step or two-step characteristic",
                                    "Característica de tres o dos escalones", "Caratteristica a tre o due gradini",
                                    "Caractéristique à trois ou deux paliers"),
                    [T("Dreipunkt", "Three-step", "Tres posiciones", "Tre posizioni", "Trois positions"),
                     T("Zweipunkt", "Two-step", "Dos posiciones", "Due posizioni", "Deux positions")])],
    comment="Dreipunktglied (IEC 60617-13, Glied mit Kennlinie): Rechteck 20 x 18 mm, darin Achsenkreuz und die\n"
            "Kennlinie (−, 0 mit Totzone, +); Art im Kontextmenü: Dreipunkt oder Zweipunkt (mit Hystereseschleife).\n"
            "Visios „Dreistellungs…“.",
))

# ---------------------------------------------------------------- integrator and summer: the inputs grow the box
W = 30
F5 = f"Width*{share(5, W)}"


def grow_input_y(k):
    """input k (from 1) of N, centred on the middle; an even number leaves the middle free"""
    m = f"MIN({k},User.N)"
    return (f"Height*0.5+{F5}*(INT(User.N/2)+1-{m}-IF(AND(MODULUS(User.N,2)=0,{m}>INT(User.N/2)),1,0))")


def grow_sym(nameu, file, qual, lo, hi, names, desc, keys, comment):
    d = [Item("body", Path([("M", 5, ft(W, 1)), ("L", 25, ft(W, 1)), ("L", 25, fb(W, 1)), ("L", 5, fb(W, 1))], True))]
    for k in range(1, hi + 1):
        y = grow_input_y(k)
        d.append(Item("line", Path([("M", 0, y), ("L", 5, y)]), None if k <= lo else f"User.N>={k}"))
    d.append(Item("line", Path([("M", 25, "Height*0.5"), ("L", 30, "Height*0.5")])))
    d += at_mid(text(qual, 15, 10, 6.0 if qual == "∫" else Q1), W, 10)
    return Sym(
        nameu, file, W, 20, names, desc, keys,
        [(0, grow_input_y(k), "L") for k in range(1, hi + 1)] + [(30, "Height*0.5", "R")], d,
        choices=[Choice("Inputs", INPUTS, INPUTS_PROMPT, [LANG_NUM(str(v)) for v in range(lo, hi + 1)])],
        extra_user=[f"N:  Value = User.Inputs+{lo}"],
        height=f"Width*{share(10, W)}*MAX(2,INT(User.N/2)+1)",
        comment=comment,
    )


add(grow_sym(
    "Integrator", "integrator", "∫", 1, 6,
    T("Integrierer", "Integrator", "Integrador", "Integratore", "Intégrateur"),
    T("Integrierer nach IEC 60617-13: ein Kasten mit ∫, das Ausgangssignal ist das Integral der Eingänge; Zahl der Eingänge wählbar.",
      "Integrator to IEC 60617-13: a box with ∫, the output is the integral of the inputs; number of inputs to choose.",
      "Integrador según IEC 60617-13: un rectángulo con ∫, la salida es la integral de las entradas; número de entradas a elegir.",
      "Integratore secondo IEC 60617-13: un rettangolo con ∫, l'uscita è l'integrale degli ingressi; numero di ingressi a scelta.",
      "Intégrateur selon la CEI 60617-13 : un rectangle avec ∫, la sortie est l'intégrale des entrées ; nombre d'entrées au choix."),
    T("Integrierer, Integrator, Integrierglied, Integral, I-Glied, Analogrechner, IEC 60617-13",
      "integrator, integrating element, integral, I element, analogue computer, IEC 60617-13",
      "integrador, elemento integrador, integral, calculador analógico, IEC 60617-13",
      "integratore, elemento integratore, integrale, calcolatore analogico, IEC 60617-13",
      "intégrateur, élément intégrateur, intégrale, calculateur analogique, CEI 60617-13"),
    "Integrierer (IEC 60617-13): Rechteck 20 mm breit mit ∫, Ausgang rechts in der Mitte.  Zahl der Eingänge 1-6 im\n"
    "Kontextmenü: die Höhe wächst mit (1-3: 20 mm, 4-5: 30 mm, 6: 40 mm), die Eingänge im 5-mm-Raster um die\n"
    "Mitte, bei gerader Zahl bleibt die Mitte frei; Punkte nicht gezeigter Eingänge liegen auf dem letzten.\n"
    "Visios „Integrator“ und „Generalisierter Integrator“ (mehrere Eingänge) in einem Master.",
))

add(grow_sym(
    "Summer", "summer", "Σ", 2, 6,
    T("Summierer", "Summer", "Sumador", "Sommatore", "Sommateur"),
    T("Summierer nach IEC 60617-13: ein Kasten mit Σ, das Ausgangssignal ist die Summe der Eingänge; Zahl der Eingänge wählbar.",
      "Summer to IEC 60617-13: a box with Σ, the output is the sum of the inputs; number of inputs to choose.",
      "Sumador según IEC 60617-13: un rectángulo con Σ, la salida es la suma de las entradas; número de entradas a elegir.",
      "Sommatore secondo IEC 60617-13: un rettangolo con Σ, l'uscita è la somma degli ingressi; numero di ingressi a scelta.",
      "Sommateur selon la CEI 60617-13 : un rectangle avec Σ, la sortie est la somme des entrées ; nombre d'entrées au choix."),
    T("Summierer, Summierglied, Addierer, Summe, Addition, Analogrechner, IEC 60617-13",
      "summer, summing element, adder, sum, addition, analogue computer, IEC 60617-13",
      "sumador, elemento sumador, suma, adición, calculador analógico, IEC 60617-13",
      "sommatore, elemento sommatore, somma, addizione, calcolatore analogico, IEC 60617-13",
      "sommateur, additionneur, somme, addition, calculateur analogique, CEI 60617-13"),
    "Summierer (IEC 60617-13): Rechteck 20 mm breit mit Σ, Ausgang rechts in der Mitte.  Zahl der Eingänge 2-6 im\n"
    "Kontextmenü: die Höhe wächst mit (2-3: 20 mm, 4-5: 30 mm, 6: 40 mm), die Eingänge im 5-mm-Raster um die\n"
    "Mitte, bei gerader Zahl bleibt die Mitte frei; Punkte nicht gezeigter Eingänge liegen auf dem letzten.\n"
    "Visios „Addierer“.",
))

# ---------------------------------------------------------------- multiplier and divider (IEC 60617-13)
add(Sym(
    "Multiplier", "multiplier", 30, 20,
    T("Multiplizierer / Dividierer", "Multiplier / divider", "Multiplicador / divisor", "Moltiplicatore / divisore",
      "Multiplicateur / diviseur"),
    T("Multiplizierer (Π) oder Dividierer (÷) nach IEC 60617-13 mit zwei Eingängen; die Art im Kontextmenü.",
      "Multiplier (Π) or divider (÷) to IEC 60617-13 with two inputs; the kind in the context menu.",
      "Multiplicador (Π) o divisor (÷) según IEC 60617-13 con dos entradas; el tipo en el menú contextual.",
      "Moltiplicatore (Π) o divisore (÷) secondo IEC 60617-13 con due ingressi; il tipo nel menu contestuale.",
      "Multiplicateur (Π) ou diviseur (÷) selon la CEI 60617-13 à deux entrées ; le type dans le menu contextuel."),
    T("Multiplizierer, Multiplikator, Dividierer, Produkt, Quotient, Analogrechner, IEC 60617-13",
      "multiplier, divider, product, quotient, multiplication, division, analogue computer, IEC 60617-13",
      "multiplicador, divisor, producto, cociente, calculador analógico, IEC 60617-13",
      "moltiplicatore, divisore, prodotto, quoziente, calcolatore analogico, IEC 60617-13",
      "multiplicateur, diviseur, produit, quotient, calculateur analogique, CEI 60617-13"),
    [(0, 15, "L"), (0, 5, "L"), (30, 10, "R")],
    BOX + [line((0, 15), (5, 15)), line((0, 5), (5, 5)), line((25, 10), (30, 10)),
           text("Π", 15, 10, Q1, show="User.Kind=0"), text("÷", 15, 10, Q1, show="User.Kind=1")],
    choices=[Choice("Kind", KIND, T("Multiplizieren oder dividieren", "Multiply or divide", "Multiplicar o dividir",
                                    "Moltiplicare o dividere", "Multiplier ou diviser"),
                    [T("Multiplizierer", "Multiplier", "Multiplicador", "Moltiplicatore", "Multiplicateur"),
                     T("Dividierer", "Divider", "Divisor", "Divisore", "Diviseur")])],
    comment="Multiplizierer und Dividierer (IEC 60617-13): Rechteck 20 x 18 mm mit Π bzw. ÷, Eingänge links bei 15 und\n"
            "5 mm (beim Dividierer oben der Dividend), Ausgang rechts in der Mitte.  Visios „Multiplikator“ und\n"
            "„Divider“ in einem Master.",
))

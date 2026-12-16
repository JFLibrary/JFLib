# sym_semi2.py -- (JD30) more symbols of "Halbleiter" (stencils/elec_semi, SH-063) for
# make_electrical.py: IEC 60617-5 in its DIN EN form (F14), drawn anew.  Coordinates in mm inside
# the box (x right, y up); boxes multiples of 10 mm, terminals on the 5 mm grid.  The helpers have
# the measures of sym_semi.py (triangle 5.2 x 6 mm, the line runs through) but are this module's
# own, so it loads alone.

from make_electrical import (T, Sym, Choice, envelope, line, rect, circle, body, ink, arrow, arrowhead, path)

SYMBOLS = []
CAT = "Electrical;Semiconductor"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


# a diode on the line y: the triangle (base at x0, 5.2 mm long, 6 mm high) and the bar
def diode(y=5, x0=7, show=None):
    tip = x0 + 5.2
    return [body((x0, y - 3), (x0, y + 3), (tip, y), show=show), line((tip, y - 3), (tip, y + 3), show=show)]


def through(y=5, w=20):
    return [line((0, y), (w, y))]


TWO = [(0, 5, "L"), (20, 5, "R")]
TWO10 = [(0, 10, "L"), (20, 10, "R")]
TRI = [(0, 10, "L"), (15, 20, "U"), (15, 0, "D")]
ENV_T = envelope(1)


# two opposed triangles (6 mm high, 5.2 mm long) between two bars, their slanted sides parallel
# 1 mm apart; centred on the line yc, the bars 10 mm long (diac, triac)
def anti_pair(yc):
    x0, x1 = 7.4, 12.6
    lo, hi = yc - 5, yc - 1
    return [body((x0, hi), (x0, hi + 6), (x1, hi + 3)), body((x1, lo), (x1, lo + 6), (x0, lo + 3)),
            line((x0, yc - 5), (x0, yc + 5)), line((x1, yc - 5), (x1, yc + 5)),
            line((0, yc), (x0, yc)), line((x1, yc), (20, yc))]


# two arrows from the top right pointing at the device (incoming radiation, as on the photodiode)
def rays_in():
    out = []
    for frm, tip in [((14.5, 19), (11, 15.5)), ((17.5, 19), (14, 15.5))]:
        out += arrow(frm, tip, 1.8, 1.3)
    return out


TYPE = Choice("Type", T("Typ", "Type", "Tipo", "Tipo", "Type"),
              T("NPN- oder PNP-Transistor", "NPN or PNP transistor", "Transistor NPN o PNP", "Transistor NPN o PNP", "Transistor NPN ou PNP"),
              [T("NPN", "NPN", "NPN", "NPN", "NPN"), T("PNP", "PNP", "PNP", "PNP", "PNP")])

# ---------------------------------------------------------------- the thyristor's gate (as in sym_semi)
GATE = Choice("Gate", T("Gate", "Gate", "Puerta", "Gate", "Gâchette"),
              T("Gate nicht angegeben, an der Kathode (P-Gate) oder an der Anode (N-Gate)",
                "Gate not specified, at the cathode (P gate) or at the anode (N gate)",
                "Puerta no especificada, en el cátodo (puerta P) o en el ánodo (puerta N)",
                "Gate non specificato, sul catodo (gate P) o sull'anodo (gate N)",
                "Gâchette non précisée, côté cathode (gâchette P) ou côté anode (gâchette N)"),
              [T("Nicht angegeben", "Not specified", "No especificada", "Non specificato", "Non précisée"),
               T("P-Gate (Kathode)", "P gate (cathode)", "Puerta P (cátodo)", "Gate P (catodo)", "Gâchette P (cathode)"),
               T("N-Gate (Anode)", "N gate (anode)", "Puerta N (ánodo)", "Gate N (anodo)", "Gâchette N (anode)")], 1)
GATE_PIN = ("raw", "IF(User.Gate=1,Width*0.75,IF(User.Gate=2,Width*0.25,Width*0.5))", "0", "0", "1")


# the gate lead of a thyristor on the line y=10 of a 20 x 20 box, after the choice Gate; with
# turnoff a short stroke across it (turn-off thyristor)
def gates(turnoff=False):
    out = [line((10, 8.73), (10, 0), show="User.Gate=0"),
           line((12.2, 8.5), (15, 5.7), (15, 0), show="User.Gate=1"),
           line((8.2, 7.69), (5, 4.5), (5, 0), show="User.Gate=2")]
    if turnoff:
        out += [line((9, 3), (11, 3), show="User.Gate=0"),
                line((14, 3), (16, 3), show="User.Gate=1"),
                line((4, 3), (6, 3), show="User.Gate=2")]
    return out


# ================================================================ 1  MOSFET P-channel
MODE = Choice("Mode", T("Betriebsart", "Mode", "Modo", "Modo", "Mode"),
              T("Anreicherungs- (selbstsperrend) oder Verarmungstyp (selbstleitend)", "Enhancement (normally off) or depletion type (normally on)",
                "Tipo de acumulación (normalmente apagado) o de deplexión (normalmente encendido)",
                "Tipo ad arricchimento (normalmente spento) o a svuotamento (normalmente acceso)",
                "Type à enrichissement (normalement bloqué) ou à appauvrissement (normalement passant)"),
              [T("Anreicherung", "Enhancement", "Acumulación", "Arricchimento", "Enrichissement"),
               T("Verarmung", "Depletion", "Deplexión", "Svuotamento", "Appauvrissement")])


def mosfet(nch):
    tip = ((8.1, 10), (15, 10)) if nch else ((14.4, 10), (7.5, 10))
    return [circle(10.5, 10, 7.5, show="User.Envelope=1"),
            line((0, 10), (5.5, 10)), line((5.5, 6), (5.5, 14)),
            line((7.5, 5), (7.5, 7.5), show="User.Mode=0"), line((7.5, 8.75), (7.5, 11.25), show="User.Mode=0"), line((7.5, 12.5), (7.5, 15), show="User.Mode=0"),
            line((7.5, 5), (7.5, 15), show="User.Mode=1"),
            line((7.5, 13.75), (15, 13.75), (15, 20)), line((7.5, 6.25), (15, 6.25), (15, 0)),
            line((7.5, 10), (15, 10), (15, 6.25)),
            arrowhead(tip[0], tip[1])]


add(Sym(
    "MOSFET P-channel", "mosfet_p", 20, 20,
    T("MOSFET P-Kanal", "MOSFET P-channel", "MOSFET de canal P", "MOSFET a canale P", "MOSFET canal P"),
    T("Isolierschicht-Feldeffekttransistor (MOSFET) mit P-Kanal nach IEC 60617: Gate links, Drain oben, Source unten, der Pfeil zeigt vom Kanal weg.",
      "Insulated-gate field-effect transistor (MOSFET) with a P channel to IEC 60617: gate on the left, drain at the top, source at the bottom, the arrow pointing away from the channel.",
      "Transistor de efecto de campo de puerta aislada (MOSFET) de canal P según IEC 60617: puerta a la izquierda, drenador arriba, fuente abajo, la flecha apunta hacia fuera del canal.",
      "Transistor a effetto di campo a gate isolato (MOSFET) a canale P secondo IEC 60617: gate a sinistra, drain in alto, source in basso, la freccia punta lontano dal canale.",
      "Transistor à effet de champ à grille isolée (MOSFET) canal P selon la CEI 60617 : grille à gauche, drain en haut, source en bas, la flèche s'éloigne du canal."),
    T("MOSFET, IGFET, Feldeffekttransistor, P-Kanal, Anreicherung, Verarmung, Gate, IEC 60617",
      "MOSFET, IGFET, field-effect transistor, P-channel, enhancement, depletion, gate, IEC 60617",
      "MOSFET, IGFET, transistor de efecto de campo, canal P, acumulación, deplexión, puerta, IEC 60617",
      "MOSFET, IGFET, transistor a effetto di campo, canale P, arricchimento, svuotamento, gate, IEC 60617",
      "MOSFET, IGFET, transistor à effet de champ, canal P, enrichissement, appauvrissement, grille, CEI 60617"),
    TRI, mosfet(False),
    text="right", choices=[MODE, ENV_T],
    comment="MOSFET P-Kanal (IEC 60617-5, Isolierschicht-FET): wie der MOSFET N-Kanal, der Pfeil am Substrat\n"
            "zeigt vom Kanal weg.  Kanal unterbrochen (Anreicherung) oder durchgezogen (Verarmung, Kontextmenü),\n"
            "Drain oben, Source unten, das Substrat innen mit Source verbunden; Gehäuse ausblendbar.",
))

# ================================================================ 2  Diac (05-04-03)
add(Sym(
    "Diac", "diac", 20, 10,
    T("Diac", "Diac", "Diac", "Diac", "Diac"),
    T("Diac (Zweirichtungs-Thyristordiode) nach IEC 60617: zwei gegensinnige Dreiecke zwischen zwei Strichen, ein Querstrich durch beide.",
      "Diac (bidirectional diode thyristor) to IEC 60617: two opposed triangles between two bars, with a line across both.",
      "Diac (tiristor diodo bidireccional) según IEC 60617: dos triángulos opuestos entre dos barras, con una línea que cruza ambos.",
      "Diac (tiristore diodo bidirezionale) secondo IEC 60617: due triangoli contrapposti tra due barre, con una linea che li attraversa.",
      "Diac (thyristor diode bidirectionnel) selon la CEI 60617 : deux triangles opposés entre deux barres, traversés par un trait."),
    T("Diac, Zweirichtungs-Thyristordiode, Thyristordiode, Triggerdiode, Zündung, Wechselstrom, IEC 60617",
      "diac, bidirectional diode thyristor, diode thyristor, trigger diode, triggering, AC, IEC 60617",
      "diac, tiristor diodo bidireccional, tiristor diodo, diodo de disparo, disparo, corriente alterna, IEC 60617",
      "diac, tiristore diodo bidirezionale, tiristore diodo, diodo di innesco, innesco, corrente alternata, IEC 60617",
      "diac, thyristor diode bidirectionnel, thyristor diode, diode de déclenchement, amorçage, courant alternatif, CEI 60617"),
    TWO, [anti_pair(5), line((10, 0), (10, 10))],
    comment="Diac, Zweirichtungs-Thyristordiode (IEC 60617 05-04-03): zwei gegensinnige Dreiecke 5,2 x 6 mm\n"
            "zwischen zwei Strichen 10 mm, ihre Schrägseiten 1 mm auseinander; der Querstrich durch beide Dreiecke\n"
            "kennzeichnet die Thyristordiode (ohne ihn wäre es die Zweirichtungsdiode 05-03-09).",
))

# ================================================================ 3  junction FET
CHANNEL = Choice("Channel", T("Kanal", "Channel", "Canal", "Canale", "Canal"),
                 T("N-Kanal oder P-Kanal", "N channel or P channel", "Canal N o canal P", "Canale N o canale P", "Canal N ou canal P"),
                 [T("N-Kanal", "N-channel", "Canal N", "Canale N", "Canal N"),
                  T("P-Kanal", "P-channel", "Canal P", "Canale P", "Canal P")])
add(Sym(
    "Junction FET", "jfet", 20, 20,
    T("Sperrschicht-FET", "Junction FET", "FET de unión", "FET a giunzione", "FET à jonction"),
    T("Sperrschicht-Feldeffekttransistor (JFET) nach IEC 60617: Gate links mit Pfeil zum Kanal (N-Kanal) oder vom Kanal weg (P-Kanal), Drain oben, Source unten.",
      "Junction field-effect transistor (JFET) to IEC 60617: gate on the left with an arrow towards the channel (N channel) or away from it (P channel), drain at the top, source at the bottom.",
      "Transistor de efecto de campo de unión (JFET) según IEC 60617: puerta a la izquierda con flecha hacia el canal (canal N) o hacia fuera (canal P), drenador arriba, fuente abajo.",
      "Transistor a effetto di campo a giunzione (JFET) secondo IEC 60617: gate a sinistra con freccia verso il canale (canale N) o in senso opposto (canale P), drain in alto, source in basso.",
      "Transistor à effet de champ à jonction (JFET) selon la CEI 60617 : grille à gauche avec une flèche vers le canal (canal N) ou s'en éloignant (canal P), drain en haut, source en bas."),
    T("JFET, Sperrschicht-FET, Feldeffekttransistor, N-Kanal, P-Kanal, Gate, Drain, IEC 60617",
      "JFET, junction FET, field-effect transistor, N-channel, P-channel, gate, drain, IEC 60617",
      "JFET, FET de unión, transistor de efecto de campo, canal N, canal P, puerta, drenador, IEC 60617",
      "JFET, FET a giunzione, transistor a effetto di campo, canale N, canale P, gate, drain, IEC 60617",
      "JFET, FET à jonction, transistor à effet de champ, canal N, canal P, grille, drain, CEI 60617"),
    TRI,
    [circle(10.5, 10, 7.5, show="User.Envelope=1"),
     line((0, 10), (7.5, 10)), line((7.5, 5), (7.5, 15)),
     line((7.5, 13.75), (15, 13.75), (15, 20)), line((7.5, 6.25), (15, 6.25), (15, 0)),
     arrowhead((6.9, 10), (0, 10), show="User.Channel=0"), arrowhead((4.9, 10), (7.5, 10), show="User.Channel=1")],
    text="right", choices=[CHANNEL, ENV_T],
    comment="Sperrschicht-FET (IEC 60617-5): der Kanal als senkrechter Strich, Drain oben und Source unten\n"
            "rechtwinklig angeschlossen, das Gate links mit dem Pfeil zum Kanal (N-Kanal) oder vom Kanal weg\n"
            "(P-Kanal, Kontextmenü); Gehäuse ausblendbar.",
))

# ================================================================ 4  unijunction transistor
BASE = Choice("Base", T("Basis", "Base", "Base", "Base", "Base"),
              T("Basis N-leitend oder P-leitend", "N-type or P-type base", "Base de tipo N o de tipo P", "Base di tipo N o di tipo P", "Base de type N ou de type P"),
              [T("N-Basis", "N-type base", "Base N", "Base N", "Base N"),
               T("P-Basis", "P-type base", "Base P", "Base P", "Base P")])
add(Sym(
    "Unijunction transistor", "unijunction", 20, 20,
    T("Unijunction-Transistor", "Unijunction transistor", "Transistor uniunión", "Transistor unigiunzione", "Transistor unijonction"),
    T("Unijunction-Transistor (Doppelbasisdiode) nach IEC 60617: Emitter links schräg mit Pfeil, die Basen B1 unten und B2 oben am Basisstrich.",
      "Unijunction transistor (double-base diode) to IEC 60617: the emitter slanting in from the left with its arrow, bases B1 at the bottom and B2 at the top of the base bar.",
      "Transistor uniunión (diodo de doble base) según IEC 60617: emisor oblicuo a la izquierda con flecha, bases B1 abajo y B2 arriba en la barra de base.",
      "Transistor unigiunzione (diodo a doppia base) secondo IEC 60617: emettitore obliquo a sinistra con freccia, basi B1 in basso e B2 in alto sulla barra di base.",
      "Transistor unijonction (diode à double base) selon la CEI 60617 : émetteur oblique à gauche avec flèche, bases B1 en bas et B2 en haut de la barre de base."),
    T("UJT, Unijunction-Transistor, UJT-Transistor, Doppelbasisdiode, Emitter, Basis, Kippschwinger, IEC 60617",
      "UJT, unijunction transistor, double-base diode, emitter, base, relaxation oscillator, IEC 60617",
      "UJT, transistor uniunión, diodo de doble base, emisor, base, oscilador de relajación, IEC 60617",
      "UJT, transistor unigiunzione, diodo a doppia base, emettitore, base, oscillatore a rilassamento, IEC 60617",
      "UJT, transistor unijonction, diode à double base, émetteur, base, oscillateur à relaxation, CEI 60617"),
    TRI,
    [circle(10.5, 10, 7.5, show="User.Envelope=1"),
     line((9, 4), (9, 16)),
     line((9, 14.5), (15, 14.5), (15, 20)), line((9, 5.5), (15, 5.5), (15, 0)),
     line((0, 10), (4, 10), (9, 12.5)),
     arrowhead((8.55, 12.275), (4, 10), show="User.Base=0"), arrowhead((5.35, 10.675), (9, 12.5), show="User.Base=1")],
    text="right", choices=[BASE, ENV_T],
    comment="Unijunction-Transistor (IEC 60617-5): der Basisstrich senkrecht, B2 oben und B1 unten rechtwinklig\n"
            "angeschlossen, der Emitter schräg von links (zur B2-Seite hin) mit dem Pfeil zum Basisstrich bei N-Basis,\n"
            "vom Basisstrich weg bei P-Basis (Kontextmenü); Gehäuse ausblendbar.  Anschlüsse E (0, 10), B2 oben,\n"
            "B1 unten wie Basis, Kollektor und Emitter des Bipolartransistors.",
))

# ================================================================ 5  varactor (05-03-04)
add(Sym(
    "Varactor", "varactor", 20, 20,
    T("Kapazitätsdiode", "Varactor", "Diodo varicap", "Diodo varicap", "Diode varicap"),
    T("Kapazitätsdiode (Varaktor) nach IEC 60617: Diode mit einem kleinen Kondensatorzeichen daneben.",
      "Variable capacitance diode (varactor) to IEC 60617: a diode with a small capacitor symbol beside it.",
      "Diodo de capacidad variable (varicap) según IEC 60617: un diodo con un pequeño símbolo de condensador al lado.",
      "Diodo a capacità variabile (varicap) secondo IEC 60617: un diodo con accanto un piccolo simbolo di condensatore.",
      "Diode à capacité variable (varicap) selon la CEI 60617 : une diode avec un petit symbole de condensateur à côté."),
    T("Kapazitätsdiode, Varaktor, Varicap, Abstimmdiode, Sperrschichtkapazität, Abstimmung, IEC 60617",
      "varactor, varicap, variable capacitance diode, tuning diode, junction capacitance, tuning, IEC 60617",
      "varicap, varactor, diodo de capacidad variable, diodo de sintonía, sintonización, IEC 60617",
      "varicap, varactor, diodo a capacità variabile, diodo di sintonia, sintonizzazione, IEC 60617",
      "varicap, varactor, diode à capacité variable, diode d'accord, accord, CEI 60617"),
    TWO10,
    [diode(10), through(10),
     line((7.1, 15.5), (9.1, 15.5)), line((9.1, 14), (9.1, 17)), line((10.1, 14), (10.1, 17)), line((10.1, 15.5), (12.1, 15.5))],
    comment="Kapazitätsdiode, Varaktor (IEC 60617 05-03-04): die Diode, darüber parallel ein kleiner\n"
            "Kondensator (Platten 3 mm, Abstand 1 mm) als Kennzeichen; Kasten 20 x 20 mm wie die Fotodiode.",
))

# ================================================================ 6  four-layer diode (05-04-01)
add(Sym(
    "Four-layer diode", "four_layer_diode", 20, 10,
    T("Vierschichtdiode", "Four-layer diode", "Diodo de cuatro capas", "Diodo a quattro strati", "Diode à quatre couches"),
    T("Vierschichtdiode (rückwärts sperrende Thyristordiode) nach IEC 60617: Diode mit einem Querstrich durch das Dreieck.",
      "Four-layer diode (reverse blocking diode thyristor) to IEC 60617: a diode with a line across its triangle.",
      "Diodo de cuatro capas (tiristor diodo de bloqueo inverso) según IEC 60617: un diodo con una línea que cruza el triángulo.",
      "Diodo a quattro strati (tiristore diodo a blocco inverso) secondo IEC 60617: un diodo con una linea che attraversa il triangolo.",
      "Diode à quatre couches (thyristor diode bloqué en inverse) selon la CEI 60617 : une diode dont le triangle est traversé par un trait."),
    T("Vierschichtdiode, Shockley-Diode, Thyristordiode, rückwärts sperrend, Vierschichtige Diode, PNPN, IEC 60617",
      "four-layer diode, Shockley diode, diode thyristor, reverse blocking, PNPN diode, IEC 60617",
      "diodo de cuatro capas, diodo Shockley, tiristor diodo, bloqueo inverso, diodo PNPN, IEC 60617",
      "diodo a quattro strati, diodo Shockley, tiristore diodo, blocco inverso, diodo PNPN, IEC 60617",
      "diode à quatre couches, diode de Shockley, thyristor diode, bloqué en inverse, diode PNPN, CEI 60617"),
    TWO, [diode(), through(), line((9.6, 2), (9.6, 8))],
    comment="Vierschichtdiode, rückwärts sperrende Thyristordiode (IEC 60617 05-04-01): die Diode mit einem\n"
            "Querstrich 6 mm mitten durch das Dreieck, parallel zum Kathodenstrich.",
))

# ================================================================ 7  transistor with ohmic connection to the intrinsic region
LAYERS = Choice("Type", T("Typ", "Type", "Tipo", "Tipo", "Type"),
                T("Schichtfolge des Transistors", "Layer sequence of the transistor", "Secuencia de capas del transistor",
                  "Sequenza degli strati del transistor", "Séquence des couches du transistor"),
                [T(x, x, x, x, x) for x in ("PNIP", "PNIN", "NPIP", "NPIN")])
add(Sym(
    "Intrinsic-region transistor", "intrinsic_transistor", 20, 20,
    T("Transistor mit Eigenleitungszone", "Intrinsic-region transistor", "Transistor con zona intrínseca", "Transistor con zona intrinseca",
      "Transistor à zone intrinsèque"),
    T("Transistor mit ohmschem Anschluss an der Eigenleitungszone (PNIP, PNIN, NPIP, NPIN) nach IEC 60617: Basis und I-Zone links angeschlossen, Kollektor oben, Emitter unten.",
      "Transistor with an ohmic connection to the intrinsic region (PNIP, PNIN, NPIP, NPIN) to IEC 60617: base and I region connected on the left, collector at the top, emitter at the bottom.",
      "Transistor con conexión óhmica a la zona intrínseca (PNIP, PNIN, NPIP, NPIN) según IEC 60617: base y zona I conectadas a la izquierda, colector arriba, emisor abajo.",
      "Transistor con collegamento ohmico alla zona intrinseca (PNIP, PNIN, NPIP, NPIN) secondo IEC 60617: base e zona I collegate a sinistra, collettore in alto, emettitore in basso.",
      "Transistor avec connexion ohmique à la zone intrinsèque (PNIP, PNIN, NPIP, NPIN) selon la CEI 60617 : base et zone I raccordées à gauche, collecteur en haut, émetteur en bas."),
    T("Transistor, Eigenleitungszone, PNIP, PNIN, NPIP, NPIN, Ohmsch, IEC 60617",
      "transistor, intrinsic region, PNIP, PNIN, NPIP, NPIN, ohmic, IEC 60617",
      "transistor, zona intrínseca, PNIP, PNIN, NPIP, NPIN, óhmico, IEC 60617",
      "transistor, zona intrinseca, PNIP, PNIN, NPIP, NPIN, ohmico, IEC 60617",
      "transistor, zone intrinsèque, PNIP, PNIN, NPIP, NPIN, ohmique, CEI 60617"),
    [(0, 5, "L"), (0, 10, "L"), (15, 20, "U"), (15, 0, "D")],
    [circle(10.5, 10, 7.5, show="User.Envelope=1"), line((6, 4), (6, 12.5)), line((0, 5), (6, 5)), line((0, 10), (6, 10)),
     line((6, 7), (15, 2.5), (15, 0)),
     line((6, 8.5), (8.5, 9.75), (8.5, 12.75)), line((6, 11.5), (15, 16), (15, 20)),
     line((7, 10.5), (10, 12), show="OR(User.Type=1,User.Type=2)"),
     arrowhead((8.7, 5.65), (15, 2.5), show="User.Type<=1"), arrowhead((12.3, 3.85), (6, 7), show="User.Type>=2")],
    text="right", choices=[LAYERS, ENV_T],
    comment="Transistor mit ohmschem Anschluss an der Eigenleitungszone (IEC 60617-5, PNIP- und PNIN-Transistor):\n"
            "Basisstrich senkrecht mit Basisanschluss (0, 5) und dem Anschluss der I-Zone (0, 10), der Emitter\n"
            "schräg nach unten mit Pfeil (zur Basis bei P-Emitter, PNIx; weg bei N-Emitter, NPIx), die I-Zone als\n"
            "Parallelogramm am Basisstrich, aus dem der Kollektor schräg nach oben führt; bei gleichem Leitungstyp\n"
            "von Kollektor und Basis (PNIN, NPIP) ein zusätzlicher Schrägstrich durch die I-Zone.  Typ und\n"
            "Gehäuse im Kontextmenü.  Die Form der I-Zone folgt der Darstellung, die IEEE 315 aus IEC übernommen hat; die\n"
            "Lage der Anschlüsse ist an den Bipolartransistor angepasst (Unsicherheit: Einzelheiten der Normform).",
))

# ================================================================ 8  transistor with a transverse-biased base
add(Sym(
    "Transverse-biased transistor", "transverse_transistor", 20, 20,
    T("Transistor mit Querfeld-Basis", "Transverse-biased transistor", "Transistor de base transversal", "Transistor a base trasversale",
      "Transistor à base transversale"),
    T("Transistor mit Querfeld-Basis nach IEC 60617: zwei Basisanschlüsse links an den Enden des Basisstrichs, Kollektor oben, Emitter unten mit Pfeil (NPN oder PNP).",
      "Transistor with a transverse-biased base to IEC 60617: two base terminals on the left at the ends of the base bar, collector at the top, emitter at the bottom with its arrow (NPN or PNP).",
      "Transistor con base polarizada transversalmente según IEC 60617: dos terminales de base a la izquierda en los extremos de la barra de base, colector arriba, emisor abajo con flecha (NPN o PNP).",
      "Transistor a base polarizzata trasversalmente secondo IEC 60617: due terminali di base a sinistra alle estremità della barra di base, collettore in alto, emettitore in basso con freccia (NPN o PNP).",
      "Transistor à base polarisée transversalement selon la CEI 60617 : deux bornes de base à gauche aux extrémités de la barre de base, collecteur en haut, émetteur en bas avec flèche (NPN ou PNP)."),
    T("Transistor, Querfeld-Basis, quer vorgespannte Basis, zwei Basisanschlüsse, NPN, PNP, Transvers, IEC 60617",
      "transistor, transverse-biased base, two base terminals, NPN, PNP, transverse, IEC 60617",
      "transistor, base polarizada transversalmente, dos bases, NPN, PNP, transversal, IEC 60617",
      "transistor, base polarizzata trasversalmente, due basi, NPN, PNP, trasversale, IEC 60617",
      "transistor, base polarisée transversalement, deux bases, NPN, PNP, transversal, CEI 60617"),
    [(0, 5, "L"), (0, 15, "L"), (15, 20, "U"), (15, 0, "D")],
    [circle(10.5, 10, 7.5, show="User.Envelope=1"), line((7, 4), (7, 16)), line((0, 5), (7, 5)), line((0, 15), (7, 15)),
     line((7, 12), (15, 16), (15, 20)), line((7, 8), (15, 4), (15, 0)),
     arrowhead((12.6, 5.2), (7, 8), show="User.Type=0"), arrowhead((9.4, 6.8), (15, 4), show="User.Type=1")],
    text="right", choices=[TYPE, ENV_T],
    comment="Transistor mit Querfeld-Basis, quer vorgespannter Basis (IEC 60617-5, NPN-Transistor mit quer\n"
            "vorgespannter Basis): wie der Bipolartransistor, der Basisstrich 12 mm mit zwei rechtwinkligen\n"
            "Basisanschlüssen links (0, 5) und (0, 15) nahe seinen Enden; NPN oder PNP und Gehäuse im Kontextmenü.  Die Norm\n"
            "zeichnet die Basisanschlüsse zwischen Emitter und Kollektor; hier liegen sie außen, damit beide auf\n"
            "dem 5-mm-Raster bleiben (Bedeutung unverändert).",
))

# ================================================================ 9  tunnel diode (05-03-05)
add(Sym(
    "Tunnel diode", "tunnel_diode", 20, 10,
    T("Tunneldiode", "Tunnel diode", "Diodo túnel", "Diodo tunnel", "Diode tunnel"),
    T("Tunneldiode (Esaki-Diode) nach IEC 60617: der Kathodenstrich an beiden Enden zur Anode hin abgewinkelt.",
      "Tunnel diode (Esaki diode) to IEC 60617: the cathode bar bent towards the anode at both ends.",
      "Diodo túnel (diodo Esaki) según IEC 60617: la barra del cátodo doblada hacia el ánodo en ambos extremos.",
      "Diodo tunnel (diodo Esaki) secondo IEC 60617: la barra del catodo piegata verso l'anodo a entrambe le estremità.",
      "Diode tunnel (diode Esaki) selon la CEI 60617 : la barre de cathode repliée vers l'anode à ses deux extrémités."),
    T("Tunneldiode, Esaki-Diode, Tunneleffekt, negativer Widerstand, Hochfrequenz, Oszillator, IEC 60617",
      "tunnel diode, Esaki diode, tunnel effect, negative resistance, high frequency, oscillator, IEC 60617",
      "diodo túnel, diodo Esaki, efecto túnel, resistencia negativa, alta frecuencia, oscilador, IEC 60617",
      "diodo tunnel, diodo Esaki, effetto tunnel, resistenza negativa, alta frequenza, oscillatore, IEC 60617",
      "diode tunnel, diode Esaki, effet tunnel, résistance négative, haute fréquence, oscillateur, CEI 60617"),
    TWO, [diode(), through(), line((11.2, 8), (12.2, 8)), line((11.2, 2), (12.2, 2))],
    comment="Tunneldiode (IEC 60617 05-03-05): die Diode, der Kathodenstrich an beiden Enden um 1 mm zur Anode\n"
            "hin abgewinkelt (Tunneleffekt).",
))

# ================================================================ 10  backward diode (05-03-08)
add(Sym(
    "Backward diode", "backward_diode", 20, 10,
    T("Rückwärtsdiode", "Backward diode", "Diodo inverso", "Diodo inverso", "Diode inverse"),
    T("Rückwärtsdiode (Unitunneldiode) nach IEC 60617: der Kathodenstrich an beiden Enden mit einem kurzen Querstrich.",
      "Backward diode (unitunnel diode) to IEC 60617: the cathode bar with a short cross stroke at each end.",
      "Diodo inverso (diodo unitúnel) según IEC 60617: la barra del cátodo con un trazo corto transversal en cada extremo.",
      "Diodo inverso (diodo unitunnel) secondo IEC 60617: la barra del catodo con un breve tratto trasversale a ogni estremità.",
      "Diode inverse (diode unitunnel) selon la CEI 60617 : la barre de cathode avec un court trait transversal à chaque extrémité."),
    T("Rückwärtsdiode, Unitunneldiode, Uni-Tunneldiode, Backward-Diode, Tunneleffekt, Mischer, IEC 60617",
      "backward diode, unitunnel diode, back diode, tunnel effect, detector, mixer, IEC 60617",
      "diodo inverso, diodo unitúnel, efecto túnel, detector, mezclador, IEC 60617",
      "diodo inverso, diodo unitunnel, effetto tunnel, rivelatore, mixer, IEC 60617",
      "diode inverse, diode unitunnel, effet tunnel, détecteur, mélangeur, CEI 60617"),
    TWO, [diode(), through(), line((11.45, 8), (12.95, 8)), line((11.45, 2), (12.95, 2))],
    comment="Rückwärtsdiode, Unitunneldiode (IEC 60617 05-03-08): die Diode, an beiden Enden des Kathodenstrichs\n"
            "ein Querstrich 1,5 mm parallel zur Leitung, mittig auf dem Strich.",
))

# ================================================================ 11  Darlington transistor
add(Sym(
    "Darlington transistor", "darlington", 20, 20,
    T("Darlington-Transistor", "Darlington transistor", "Transistor Darlington", "Transistor Darlington", "Transistor Darlington"),
    T("Darlington-Transistor: zwei Bipolartransistoren in einem Gehäuse, der Emitter des ersten an der Basis des zweiten, die Kollektoren verbunden (Elemente nach IEC 60617).",
      "Darlington transistor: two bipolar transistors in one envelope, the emitter of the first at the base of the second, the collectors joined (elements to IEC 60617).",
      "Transistor Darlington: dos transistores bipolares en una envolvente, el emisor del primero en la base del segundo, los colectores unidos (elementos según IEC 60617).",
      "Transistor Darlington: due transistor bipolari in un involucro, l'emettitore del primo sulla base del secondo, i collettori uniti (elementi secondo IEC 60617).",
      "Transistor Darlington : deux transistors bipolaires dans une enveloppe, l'émetteur du premier sur la base du second, les collecteurs reliés (éléments selon la CEI 60617)."),
    T("Darlington, Darlington-Transistor, Darlington-Schaltung, Bipolartransistor, NPN, PNP, Stromverstärkung, IEC 60617",
      "Darlington, Darlington transistor, Darlington pair, bipolar transistor, NPN, PNP, current gain, IEC 60617",
      "Darlington, transistor Darlington, par Darlington, transistor bipolar, NPN, PNP, ganancia de corriente, IEC 60617",
      "Darlington, transistor Darlington, coppia Darlington, transistor bipolare, NPN, PNP, guadagno di corrente, IEC 60617",
      "Darlington, transistor Darlington, montage Darlington, transistor bipolaire, NPN, PNP, gain en courant, CEI 60617"),
    TRI,
    [circle(10.5, 9.5, 8, show="User.Envelope=1"),
     line((0, 10), (4.5, 10)), line((4.5, 7), (4.5, 13)),
     line((4.5, 12), (7.5, 13.5), (7.5, 16), (15, 16)), line((4.5, 8), (7.5, 6.5), (11, 6.5)),
     line((11, 3.5), (11, 9.5)),
     line((11, 8), (15, 10), (15, 20)), line((11, 5), (15, 3), (15, 0)),
     arrowhead((7.05, 6.725), (4.5, 8), 1.8, 1.3, show="User.Type=0"), arrowhead((13.8, 3.6), (11, 5), show="User.Type=0"),
     arrowhead((4.95, 7.775), (7.5, 6.5), 1.8, 1.3, show="User.Type=1"), arrowhead((12.2, 4.4), (15, 3), show="User.Type=1")],
    text="right", choices=[TYPE, ENV_T],
    comment="Darlington-Transistor (aus Elementen nach IEC 60617 zusammengesetzt; ein eigenes Darlington-Symbol\n"
            "kennt die Norm nicht): zwei Bipolartransistoren (05-05-01) in einem Kreis (16 mm, etwas größer und\n"
            "tiefer als beim Bipolartransistor, damit beide Platz haben), der Emitter des ersten führt zur Basis\n"
            "des zweiten, die Kollektoren sind verbunden.  Anschlüsse wie beim Bipolartransistor\n"
            "(Basis links, Kollektor oben, Emitter unten); NPN oder PNP und das Gehäuse im Kontextmenü.",
))

# ================================================================ 12  reverse conducting diode thyristor (05-04-02)
add(Sym(
    "Reverse-conducting diode thyristor", "reverse_conducting_diode_thyristor", 20, 10,
    T("Rückwärts leitende Thyristordiode", "Reverse-conducting diode thyristor", "Tiristor diodo de conducción inversa",
      "Tiristore diodo a conduzione inversa", "Thyristor diode passant en inverse"),
    T("Rückwärts leitende Thyristordiode nach IEC 60617: Diode mit Querstrich durch das Dreieck und einem Haken am Kathodenstrich.",
      "Reverse conducting diode thyristor to IEC 60617: a diode with a line across its triangle and a hook on the cathode bar.",
      "Tiristor diodo de conducción inversa según IEC 60617: un diodo con una línea que cruza el triángulo y un gancho en la barra del cátodo.",
      "Tiristore diodo a conduzione inversa secondo IEC 60617: un diodo con una linea che attraversa il triangolo e un gancio sulla barra del catodo.",
      "Thyristor diode passant en inverse selon la CEI 60617 : une diode dont le triangle est traversé par un trait, avec un crochet sur la barre de cathode."),
    T("Thyristordiode, rückwärts leitend, Vierschichtdiode, Riegel, Latch, IEC 60617",
      "diode thyristor, reverse conducting, four-layer diode, latch, IEC 60617",
      "tiristor diodo, conducción inversa, diodo de cuatro capas, enclavamiento, latch, IEC 60617",
      "tiristore diodo, conduzione inversa, diodo a quattro strati, aggancio, latch, IEC 60617",
      "thyristor diode, passant en inverse, diode à quatre couches, verrouillage, latch, CEI 60617"),
    TWO, [diode(), through(), line((9.6, 2), (9.6, 8)), line((11.2, 8), (12.2, 8))],
    comment="Rückwärts leitende Thyristordiode (IEC 60617 05-04-02): die Vierschichtdiode (Querstrich durch das\n"
            "Dreieck) mit einem Haken 1 mm am oberen Ende des Kathodenstrichs zur Anode hin.  Visios „Latch“ /\n"
            "„Riegel“ ist nicht eindeutig; die Schablone deutet ihn als diese Thyristordiode (Riegel als Stichwort).\n"
            "Unsicherheit: die Form des Hakens folgt der verbreiteten DIN-EN-Darstellung.",
))

# ================================================================ 13  thyristor tetrode (05-04-10)
add(Sym(
    "Thyristor tetrode", "thyristor_tetrode", 20, 20,
    T("Thyristortetrode", "Thyristor tetrode", "Tiristor tetrodo", "Tiristore tetrodo", "Thyristor tétrode"),
    T("Thyristortetrode (rückwärts sperrend) nach IEC 60617: Thyristor mit zwei Gates unten, links das N-Gate an der Anodenseite, rechts das P-Gate an der Kathode.",
      "Thyristor tetrode (reverse blocking) to IEC 60617: a thyristor with two gates at the bottom, the N gate on the anode side at the left, the P gate at the cathode on the right.",
      "Tiristor tetrodo (bloqueo inverso) según IEC 60617: un tiristor con dos puertas abajo, la puerta N en el lado del ánodo a la izquierda y la puerta P en el cátodo a la derecha.",
      "Tiristore tetrodo (a blocco inverso) secondo IEC 60617: un tiristore con due gate in basso, il gate N sul lato dell'anodo a sinistra e il gate P sul catodo a destra.",
      "Thyristor tétrode (bloqué en inverse) selon la CEI 60617 : un thyristor avec deux gâchettes en bas, la gâchette N côté anode à gauche, la gâchette P à la cathode à droite."),
    T("Thyristortetrode, Thyristor, zwei Gates, SCS, Anodengate, Kathodengate, Gesteuerter Schalter, IEC 60617",
      "thyristor tetrode, thyristor, two gates, SCS, silicon controlled switch, anode gate, cathode gate, IEC 60617",
      "tiristor tetrodo, tiristor, dos puertas, SCS, puerta de ánodo, puerta de cátodo, IEC 60617",
      "tiristore tetrodo, tiristore, due gate, SCS, gate di anodo, gate di catodo, IEC 60617",
      "thyristor tétrode, thyristor, deux gâchettes, SCS, gâchette d'anode, gâchette de cathode, CEI 60617"),
    TWO10 + [(5, 0, "D"), (15, 0, "D")],
    [diode(10), through(10),
     line((8.2, 7.69), (5, 4.5), (5, 0)), line((12.2, 8.5), (15, 5.7), (15, 0))],
    comment="Thyristortetrode, rückwärts sperrend (IEC 60617 05-04-10): der Thyristor mit beiden Gates unten,\n"
            "dem N-Gate an der Anodenseite (5, 0) und dem P-Gate an der Kathode (15, 0), gezeichnet wie die\n"
            "Gates des Thyristors.",
))

# ================================================================ 14  turn-off thyristor (05-04-07, -08, -09)
add(Sym(
    "GTO thyristor", "gto_thyristor", 20, 20,
    T("Abschaltthyristor (GTO)", "GTO thyristor", "Tiristor GTO", "Tiristore GTO", "Thyristor GTO"),
    T("Abschaltthyristor (GTO) nach IEC 60617: Thyristor mit einem Querstrich auf der Gate-Leitung, Gate-Anschluss unten.",
      "Gate turn-off thyristor (GTO) to IEC 60617: a thyristor with a cross stroke on the gate lead, the gate terminal at the bottom.",
      "Tiristor de apagado por puerta (GTO) según IEC 60617: un tiristor con un trazo transversal en la línea de puerta, terminal de puerta abajo.",
      "Tiristore spegnibile dal gate (GTO) secondo IEC 60617: un tiristore con un tratto trasversale sul conduttore di gate, terminale di gate in basso.",
      "Thyristor blocable par la gâchette (GTO) selon la CEI 60617 : un thyristor avec un trait transversal sur la connexion de gâchette, gâchette en bas."),
    T("GTO, Abschaltthyristor, abschaltbarer Thyristor, Thyristor, Gate, Abschalttriode, IEC 60617",
      "GTO, gate turn-off thyristor, turn-off thyristor, thyristor, gate, turn-off triode, IEC 60617",
      "GTO, tiristor de apagado por puerta, tiristor, puerta, apagado, IEC 60617",
      "GTO, tiristore spegnibile, tiristore, gate, spegnimento, IEC 60617",
      "GTO, thyristor blocable, thyristor, gâchette, blocage, CEI 60617"),
    TWO10 + [GATE_PIN],
    [diode(10), through(10), gates(turnoff=True)],
    text="top", choices=[GATE],
    comment="Abschaltthyristor, GTO (IEC 60617 05-04-07 Gate nicht angegeben, -08 N-Gate, -09 P-Gate; im\n"
            "Kontextmenü wie beim Thyristor): der Thyristor mit einem Querstrich 2 mm auf der Gate-Leitung; der\n"
            "Gate-Anschluss unten folgt der Wahl.",
))

# ================================================================ 15  reverse conducting thyristor (05-04-12, -13, -14)
add(Sym(
    "Reverse-conducting thyristor", "reverse_conducting_thyristor", 20, 20,
    T("Rückwärts leitender Thyristor", "Reverse-conducting thyristor", "Tiristor de conducción inversa", "Tiristore a conduzione inversa",
      "Thyristor passant en inverse"),
    T("Rückwärts leitender Thyristor nach IEC 60617: Thyristor mit einem Haken am Kathodenstrich, Gate-Anschluss unten.",
      "Reverse conducting thyristor to IEC 60617: a thyristor with a hook on the cathode bar, the gate terminal at the bottom.",
      "Tiristor de conducción inversa según IEC 60617: un tiristor con un gancho en la barra del cátodo, terminal de puerta abajo.",
      "Tiristore a conduzione inversa secondo IEC 60617: un tiristore con un gancio sulla barra del catodo, terminale di gate in basso.",
      "Thyristor passant en inverse selon la CEI 60617 : un thyristor avec un crochet sur la barre de cathode, gâchette en bas."),
    T("Thyristor, rückwärts leitend, RCT, Thyristortriode, Abschaltgleichrichter, Gate, IEC 60617",
      "thyristor, reverse conducting, RCT, triode thyristor, turn-off rectifier, gate, IEC 60617",
      "tiristor, conducción inversa, RCT, tiristor triodo, puerta, IEC 60617",
      "tiristore, conduzione inversa, RCT, tiristore triodo, gate, IEC 60617",
      "thyristor, passant en inverse, RCT, thyristor triode, gâchette, CEI 60617"),
    TWO10 + [GATE_PIN],
    [diode(10), through(10), line((11.2, 13), (12.2, 13)), gates()],
    text="top", choices=[GATE],
    comment="Rückwärts leitende Thyristortriode (IEC 60617 05-04-12 Gate nicht angegeben, -13 N-Gate, -14 P-Gate;\n"
            "im Kontextmenü wie beim Thyristor): der Thyristor mit einem Haken 1 mm am oberen Ende des\n"
            "Kathodenstrichs.  Visios „Turn off rectifier“ / „Abschaltgleichrichter“ ist unklar und wird wie die\n"
            "rückwärts leitende Thyristordiode gedeutet (Stichwort).  Unsicherheit: Form des Hakens wie dort.",
))

# ================================================================ 16  triac (05-04-11)
add(Sym(
    "Triac", "triac", 20, 20,
    T("Triac", "Triac", "Triac", "Triac", "Triac"),
    T("Triac (Zweirichtungs-Thyristortriode) nach IEC 60617: zwei gegensinnige Dreiecke zwischen zwei Strichen, Gate-Anschluss unten.",
      "Triac (bidirectional triode thyristor) to IEC 60617: two opposed triangles between two bars, the gate terminal at the bottom.",
      "Triac (tiristor triodo bidireccional) según IEC 60617: dos triángulos opuestos entre dos barras, terminal de puerta abajo.",
      "Triac (tiristore triodo bidirezionale) secondo IEC 60617: due triangoli contrapposti tra due barre, terminale di gate in basso.",
      "Triac (thyristor triode bidirectionnel) selon la CEI 60617 : deux triangles opposés entre deux barres, gâchette en bas."),
    T("Triac, Zweirichtungs-Thyristortriode, Wechselstromschalter, Dimmer, Phasenanschnitt, Gate, IEC 60617",
      "triac, bidirectional triode thyristor, AC switch, dimmer, phase control, gate, IEC 60617",
      "triac, tiristor triodo bidireccional, interruptor de CA, regulador, control de fase, puerta, IEC 60617",
      "triac, tiristore triodo bidirezionale, interruttore CA, dimmer, controllo di fase, gate, IEC 60617",
      "triac, thyristor triode bidirectionnel, interrupteur alternatif, gradateur, variateur, gâchette, CEI 60617"),
    TWO10 + [(15, 0, "D")],
    [anti_pair(10), line((12.6, 6), (15, 3.6), (15, 0))],
    comment="Triac, Zweirichtungs-Thyristortriode (IEC 60617 05-04-11): zwei gegensinnige Dreiecke wie beim Diac\n"
            "(ohne Querstrich), das Gate schräg vom rechten Strich (Hauptanschluss 1) nach unten (15, 0).",
))

# ================================================================ 17  constant-current diode (own drawing)
add(Sym(
    "Constant-current diode", "constant_current_diode", 20, 10,
    T("Stromregeldiode", "Constant-current diode", "Diodo de corriente constante", "Diodo a corrente costante", "Diode à courant constant"),
    T("Stromregeldiode (Konstantstromdiode): Diode mit dem Zeichen der idealen Stromquelle in Reihe, aus Elementen nach IEC 60617.",
      "Current regulating diode (constant-current diode): a diode with the ideal current source symbol in series, built from elements of IEC 60617.",
      "Diodo regulador de corriente (diodo de corriente constante): un diodo con el símbolo de la fuente de corriente ideal en serie, con elementos de IEC 60617.",
      "Diodo regolatore di corrente (diodo a corrente costante): un diodo con il simbolo del generatore ideale di corrente in serie, con elementi di IEC 60617.",
      "Diode régulatrice de courant (diode à courant constant) : une diode avec le symbole de la source de courant idéale en série, à partir d'éléments de la CEI 60617."),
    T("Stromregeldiode, Konstantstromdiode, Strombegrenzerdiode, CRD, CLD, Konstantstrom, LED-Treiber",
      "constant-current diode, current regulating diode, current limiting diode, CRD, CLD, constant current, LED driver",
      "diodo de corriente constante, diodo regulador de corriente, diodo limitador de corriente, CRD, CLD, controlador de LED",
      "diodo a corrente costante, diodo regolatore di corrente, diodo limitatore di corrente, CRD, CLD, driver LED",
      "diode à courant constant, diode régulatrice de courant, diode limiteuse de courant, CRD, CLD, pilote de LED"),
    TWO,
    [diode(5, 3.5), circle(14, 5, 3), line((0, 5), (11, 5)), line((14, 2), (14, 8)), line((17, 5), (20, 5))],
    comment="Stromregeldiode, Konstantstromdiode: eigene Darstellung (IEC 60617 kennt kein Symbol): die Diode\n"
            "(Dreieck 5,2 x 6 mm) und in Reihe das Zeichen der idealen Stromquelle (Kreis 6 mm, Strich quer zur\n"
            "Leitung, IEC 60617 02-16-01 wie in „Ideale Quelle“).",
))

# ================================================================ 18  step recovery diode (own drawing)
add(Sym(
    "Step recovery diode", "step_recovery_diode", 20, 20,
    T("Speicherschaltdiode", "Step recovery diode", "Diodo de recuperación abrupta", "Diodo a recupero brusco", "Diode à recouvrement abrupt"),
    T("Speicherschaltdiode (Step-Recovery-Diode): Diode mit einem Sprungzeichen darüber, aus Elementen nach IEC 60617.",
      "Step recovery diode (snap-off diode): a diode with a step function sign above it, built from elements of IEC 60617.",
      "Diodo de recuperación abrupta (snap-off): un diodo con un signo de escalón encima, con elementos de IEC 60617.",
      "Diodo a recupero brusco (snap-off): un diodo con un segno di gradino sopra, con elementi di IEC 60617.",
      "Diode à recouvrement abrupt (snap-off) : une diode surmontée d'un signe d'échelon, à partir d'éléments de la CEI 60617."),
    T("Speicherschaltdiode, Step-Recovery-Diode, SRD, Ladungsspeicherdiode, Snap-off-Diode, Impulsformung, Frequenzvervielfacher",
      "step recovery diode, SRD, snap-off diode, charge storage diode, pulse shaping, frequency multiplier",
      "diodo de recuperación abrupta, SRD, diodo snap-off, diodo de almacenamiento de carga, multiplicador de frecuencia",
      "diodo a recupero brusco, SRD, diodo snap-off, diodo ad accumulo di carica, moltiplicatore di frequenza",
      "diode à recouvrement abrupt, SRD, diode snap-off, diode à stockage de charge, multiplicateur de fréquence"),
    TWO10,
    [diode(10), through(10), line((7.1, 17), (9.6, 17), (9.6, 14.5), (12.1, 14.5))],
    comment="Speicherschaltdiode, Step-Recovery-Diode: eigene Darstellung (IEC 60617 kennt kein Symbol): die Diode,\n"
            "darüber das Zeichen der fallenden Sprungfunktion (IEC 60617 Teil 2, Impulsformen) für das abrupte\n"
            "Abreißen des Sperrstroms; Kasten 20 x 20 mm wie die Kapazitätsdiode.",
))

# ================================================================ 19  Schottky diode
add(Sym(
    "Schottky diode", "schottky_diode", 20, 10,
    T("Schottky-Diode", "Schottky diode", "Diodo Schottky", "Diodo Schottky", "Diode Schottky"),
    T("Schottky-Diode (IEC 60617): der Kathodenstrich an den Enden S-förmig abgewinkelt.",
      "Schottky diode (IEC 60617): the cathode bar bent into an S shape at its ends.",
      "Diodo Schottky (IEC 60617): la barra del cátodo doblada en forma de S en sus extremos.",
      "Diodo Schottky (IEC 60617): la barra del catodo piegata a S alle estremità.",
      "Diode Schottky (CEI 60617) : la barre de cathode repliée en S à ses extrémités."),
    T("Schottky-Diode, Schottkydiode, Schottky-Barriere, Metall-Halbleiter, schnelle Diode, Gleichrichter, IEC 60617",
      "Schottky diode, Schottky barrier, hot-carrier diode, metal-semiconductor, fast diode, rectifier, IEC 60617",
      "diodo Schottky, barrera Schottky, metal-semiconductor, diodo rápido, rectificador, IEC 60617",
      "diodo Schottky, barriera Schottky, metallo-semiconduttore, diodo veloce, raddrizzatore, IEC 60617",
      "diode Schottky, barrière de Schottky, métal-semi-conducteur, diode rapide, redresseur, CEI 60617"),
    TWO, [diode(), through(), line((12.2, 8), (13.2, 8), (13.2, 7.25)), line((12.2, 2), (11.2, 2), (11.2, 2.75))],
    comment="Schottky-Diode: die Diode, der Kathodenstrich oben nach rechts und unten nach links je 1 mm\n"
            "abgewinkelt und 0,75 mm zurückgebogen (S-Form, Schottky-Kennzeichen).  Unsicherheit: ob IEC 60617\n"
            "ein eigenes Schottky-Symbol führt, ist nicht sicher; die Form ist die verbreitete DIN-EN-Darstellung.",
))

# ================================================================ 20  PIN diode (own drawing)
add(Sym(
    "PIN diode", "pin_diode", 20, 10,
    T("PIN-Diode", "PIN diode", "Diodo PIN", "Diodo PIN", "Diode PIN"),
    T("PIN-Diode: Diode mit einer schmalen Eigenleitungszone (I-Zone) zwischen Dreieck und Kathodenstrich, aus Elementen nach IEC 60617.",
      "PIN diode: a diode with a narrow intrinsic (I) region between the triangle and the cathode bar, built from elements of IEC 60617.",
      "Diodo PIN: un diodo con una estrecha zona intrínseca (I) entre el triángulo y la barra del cátodo, con elementos de IEC 60617.",
      "Diodo PIN: un diodo con una stretta zona intrinseca (I) tra il triangolo e la barra del catodo, con elementi di IEC 60617.",
      "Diode PIN : une diode avec une étroite zone intrinsèque (I) entre le triangle et la barre de cathode, à partir d'éléments de la CEI 60617."),
    T("PIN-Diode, Eigenleitungszone, I-Zone, HF-Schalter, Dämpfungsglied, Fotodetektor, Stiftdiode",
      "PIN diode, intrinsic region, I region, RF switch, attenuator, photodetector",
      "diodo PIN, zona intrínseca, zona I, conmutador de RF, atenuador, fotodetector",
      "diodo PIN, zona intrinseca, zona I, commutatore RF, attenuatore, fotorivelatore",
      "diode PIN, zone intrinsèque, zone I, commutateur HF, atténuateur, photodétecteur"),
    TWO,
    [body((7, 2), (7, 8), (12.2, 5)), rect(12.2, 2, 13.45, 8, kind="line"), line((0, 5), (12.2, 5)), line((13.45, 5), (20, 5))],
    comment="PIN-Diode: eigene Darstellung (IEC 60617 kennt kein eigenes Symbol): das Dreieck der Diode, an seiner\n"
            "Spitze statt des Kathodenstrichs ein schmales leeres Rechteck 1,25 x 6 mm für die Eigenleitungszone,\n"
            "dessen rechte Kante der Kathodenstrich ist.  Visios „Stiftdiode“ ist eine Fehlübersetzung (Stichwort).",
))

# ================================================================ 21  IGBT, N-channel, enhancement type
add(Sym(
    "IGBT", "igbt", 20, 20,
    T("IGBT", "IGBT", "IGBT", "IGBT", "IGBT"),
    T("Bipolartransistor mit isoliertem Gate (IGBT), N-Kanal, Anreicherungstyp, nach IEC 60617: Gate links, Kollektor oben, Emitter unten mit Pfeil.",
      "Insulated-gate bipolar transistor (IGBT), N-channel, enhancement type, to IEC 60617: gate on the left, collector at the top, emitter at the bottom with its arrow.",
      "Transistor bipolar de puerta aislada (IGBT), canal N, tipo de acumulación, según IEC 60617: puerta a la izquierda, colector arriba, emisor abajo con flecha.",
      "Transistor bipolare a gate isolato (IGBT), canale N, ad arricchimento, secondo IEC 60617: gate a sinistra, collettore in alto, emettitore in basso con freccia.",
      "Transistor bipolaire à grille isolée (IGBT), canal N, à enrichissement, selon la CEI 60617 : grille à gauche, collecteur en haut, émetteur en bas avec flèche."),
    T("IGBT, Bipolartransistor mit isoliertem Gate, Leistungshalbleiter, N-Kanal, Umrichter, Gate, IEC 60617",
      "IGBT, insulated-gate bipolar transistor, power semiconductor, N-channel, inverter, gate, IEC 60617",
      "IGBT, transistor bipolar de puerta aislada, semiconductor de potencia, canal N, inversor, puerta, IEC 60617",
      "IGBT, transistor bipolare a gate isolato, semiconduttore di potenza, canale N, inverter, gate, IEC 60617",
      "IGBT, transistor bipolaire à grille isolée, semi-conducteur de puissance, canal N, onduleur, grille, CEI 60617"),
    TRI,
    [circle(10.5, 10, 7.5, show="User.Envelope=1"),
     line((0, 10), (5.5, 10)), line((5.5, 6), (5.5, 14)),
     line((7.5, 6), (7.5, 8)), line((7.5, 9), (7.5, 11)), line((7.5, 12), (7.5, 14)),
     line((7.5, 13), (15, 16), (15, 20)), line((7.5, 7), (15, 4), (15, 0)),
     arrowhead((12.75, 4.9), (7.5, 7))],
    text="right", choices=[ENV_T],
    comment="IGBT, N-Kanal, Anreicherungstyp (IEC 60617-5): das isolierte Gate links wie beim MOSFET, der Kanal\n"
            "in drei Stücken (Anreicherung), Kollektor und Emitter schräg wie beim Bipolartransistor, der Pfeil am\n"
            "Emitter nach außen; Gehäuse ausblendbar.  Unsicherheit: die Normnummer wird nicht genannt.",
))

# ================================================================ 22  opto-triac
add(Sym(
    "Opto-triac", "opto_triac", 20, 20,
    T("Opto-Triac", "Opto-triac", "Optotriac", "Optotriac", "Optotriac"),
    T("Opto-Triac (lichtempfindlicher Triac) nach IEC 60617: Triac mit zwei Pfeilen, die auf ihn zeigen.",
      "Opto-triac (light-activated triac) to IEC 60617: a triac with two arrows pointing at it.",
      "Optotriac (triac fotosensible) según IEC 60617: un triac con dos flechas que apuntan hacia él.",
      "Optotriac (triac fotosensibile) secondo IEC 60617: un triac con due frecce rivolte verso di esso.",
      "Optotriac (triac photosensible) selon la CEI 60617 : un triac avec deux flèches pointées vers lui."),
    T("Opto-Triac, Fototriac, lichtempfindlich, Optokoppler, Triac, Licht, Nullspannungsschalter, IEC 60617",
      "opto-triac, phototriac, light-activated, optocoupler, triac, light, zero-cross switch, IEC 60617",
      "optotriac, fototriac, fotosensible, optoacoplador, triac, luz, IEC 60617",
      "optotriac, fototriac, fotosensibile, optoaccoppiatore, triac, luce, IEC 60617",
      "optotriac, phototriac, photosensible, optocoupleur, triac, lumière, CEI 60617"),
    TWO10 + [(15, 0, "D")],
    [anti_pair(10), line((12.6, 6), (15, 3.6), (15, 0)), rays_in()],
    comment="Opto-Triac (aus IEC 60617 zusammengesetzt): der Triac (05-04-11) mit zwei Pfeilen für einfallende\n"
            "Strahlung schräg von oben rechts wie bei der Fotodiode (05-06-02); Gate unten (15, 0).",
))

# ================================================================ 23  photothyristor
add(Sym(
    "Photothyristor", "photothyristor", 20, 20,
    T("Fotothyristor", "Photothyristor", "Fototiristor", "Fototiristore", "Photothyristor"),
    T("Fotothyristor (lichtgezündeter Thyristor) nach IEC 60617: Thyristor mit zwei Pfeilen, die auf ihn zeigen, Gate-Anschluss unten.",
      "Photothyristor (light-activated thyristor) to IEC 60617: a thyristor with two arrows pointing at it, the gate terminal at the bottom.",
      "Fototiristor (tiristor activado por luz) según IEC 60617: un tiristor con dos flechas hacia él, terminal de puerta abajo.",
      "Fototiristore (tiristore attivato dalla luce) secondo IEC 60617: un tiristore con due frecce rivolte verso di esso, terminale di gate in basso.",
      "Photothyristor (thyristor déclenché par la lumière) selon la CEI 60617 : un thyristor avec deux flèches pointées vers lui, gâchette en bas."),
    T("Fotothyristor, Photothyristor, lichtgezündeter Thyristor, LASCR, Licht, Optokoppler, Gate, IEC 60617",
      "photothyristor, light-activated thyristor, LASCR, light-activated SCR, light, optocoupler, gate, IEC 60617",
      "fototiristor, tiristor activado por luz, LASCR, luz, optoacoplador, puerta, IEC 60617",
      "fototiristore, tiristore attivato dalla luce, LASCR, luce, optoaccoppiatore, gate, IEC 60617",
      "photothyristor, thyristor photodéclenché, LASCR, lumière, optocoupleur, gâchette, CEI 60617"),
    TWO10 + [GATE_PIN],
    [diode(10), through(10), gates(), rays_in()],
    text="top", choices=[GATE],
    comment="Fotothyristor (aus IEC 60617 zusammengesetzt): der Thyristor (05-04-04 bis -06, Gate im Kontextmenü\n"
            "wie dort) mit zwei Pfeilen für einfallende Strahlung schräg von oben rechts wie bei der Fotodiode\n"
            "(05-06-02).",
))

# ================================================================ 24  dual-emitter transistor
add(Sym(
    "Dual-emitter transistor", "dual_emitter_transistor", 20, 20,
    T("Transistor mit zwei Emittern", "Dual-emitter transistor", "Transistor de doble emisor", "Transistor a doppio emettitore",
      "Transistor à double émetteur"),
    T("Transistor mit zwei Emittern nach IEC 60617: Basis links, Kollektor oben, zwei parallele Emitter unten mit Pfeilen (NPN oder PNP).",
      "Dual-emitter transistor to IEC 60617: base on the left, collector at the top, two parallel emitters at the bottom with their arrows (NPN or PNP).",
      "Transistor de doble emisor según IEC 60617: base a la izquierda, colector arriba, dos emisores paralelos abajo con flechas (NPN o PNP).",
      "Transistor a doppio emettitore secondo IEC 60617: base a sinistra, collettore in alto, due emettitori paralleli in basso con frecce (NPN o PNP).",
      "Transistor à double émetteur selon la CEI 60617 : base à gauche, collecteur en haut, deux émetteurs parallèles en bas avec flèches (NPN ou PNP)."),
    T("Transistor, zwei Emitter, Doppelemittertransistor, Multiemitter-Transistor, TTL, NPN, PNP, IEC 60617",
      "transistor, dual emitter, two emitters, multi-emitter transistor, TTL, NPN, PNP, IEC 60617",
      "transistor, doble emisor, dos emisores, transistor multiemisor, TTL, NPN, PNP, IEC 60617",
      "transistor, doppio emettitore, due emettitori, transistor multiemettitore, TTL, NPN, PNP, IEC 60617",
      "transistor, double émetteur, deux émetteurs, transistor multiémetteur, TTL, NPN, PNP, CEI 60617"),
    [(0, 10, "L"), (15, 20, "U"), (10, 0, "D"), (15, 0, "D")],
    [circle(10.5, 10, 7.5, show="User.Envelope=1"), line((0, 10), (7, 10)), line((7, 5), (7, 14)),
     line((7, 12), (15, 16), (15, 20)), line((7, 8), (15, 4), (15, 0)), line((7, 6), (10, 4.5), (10, 0)),
     arrowhead((12.6, 5.2), (7, 8), show="User.Type=0"), arrowhead((9.55, 4.725), (7, 6), 1.6, 1.2, show="User.Type=0"),
     arrowhead((9.4, 6.8), (15, 4), show="User.Type=1"), arrowhead((7.45, 5.775), (10, 4.5), 1.6, 1.2, show="User.Type=1")],
    text="right", choices=[TYPE, ENV_T],
    comment="Transistor mit zwei Emittern (IEC 60617-5, mehrere Emitter auf einer Zone): wie der\n"
            "Bipolartransistor, unter dem ersten Emitter ein zweiter parallel mit eigenem Pfeil, Anschlüsse\n"
            "Basis (0, 10), Kollektor (15, 20), Emitter (10, 0) und (15, 0); NPN oder PNP und Gehäuse im Kontextmenü.",
))

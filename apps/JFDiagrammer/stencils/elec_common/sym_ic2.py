# sym_ic2.py -- (JD35) more symbols of "Integrierte Schaltkreise" (stencils/elec_ic, SH-065) for
# make_electrical.py: blocks and digital function elements after IEC 60617-12 (and -13 for the
# converters and the analogue switch) in their DIN EN form (F14), drawn anew; no IEEE 91 shapes.  The
# chip in top view, the voltage regulator and the pulse-width modulator have no symbol of their own in
# IEC 60617: plain own depictions in the block style.  Coordinates in mm inside the box (x right, y up);
# boxes multiples of 10 mm, terminals on the 5 mm grid.  Labels from the stroke font.
#
# Visio's stacked IC parts ("4X/1X Baust. Komplett/Oben/Mitte/Basis", "Horiz./Vert. Erweiterung") are
# one master "Integrated circuit" whose terminals per side are a choice; MUX 2/4/8, the decoders, the
# 4/8-bit registers and converters are one master each with their width as a choice.  Masters that grow
# count their y in shares of the width (sym_logic2.py: ft, fb, at_top ...).

from make_electrical import T, Sym, Choice, Item, Path, line, rect, circle, body, share
from strokes import text
from blocks import dynamic, LANG_NUM, KIND
from sym_logic2 import ft, fb, at_top, at_bottom, both, dashed, negation_sym, Q, L

SYMBOLS = []
CAT = "Electrical;Logic;IC"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


W = 30
F5 = f"Width*{share(5, W)}"
H20 = f"Width*{share(20, W)}"
BITS = Choice("Bits", T("Bits", "Bits", "Bits", "Bit", "Bits"),
              T("Breite in Bit (der Baustein wächst mit)", "Width in bits (the block grows with it)",
                "Anchura en bits (el bloque crece con ella)", "Larghezza in bit (il blocco cresce con essa)",
                "Largeur en bits (le bloc grandit avec elle)"),
              [LANG_NUM("4"), LANG_NUM("8")])


def hl(x0, x1, y, show=None):
    """a horizontal line at a formula height"""
    return Item("line", Path([("M", x0, y), ("L", x1, y)]), show)


def box(w=W):
    """the element's rectangle 2.5 mm inside the box of a growing master"""
    return rect(5, fb(w, 2.5), w - 5, ft(w, 2.5))


# ---------------------------------------------------------------- integrated circuit (IEC 60617-12)
WI = 40
SIDE = 12
ic = [box(WI)]
ic_pins = []
for k in range(1, SIDE + 1):
    y = f"Height-Width*{share(5, WI)}*MIN({k},User.N)"
    show = None if k <= 2 else f"User.N>={k}"
    ic += [hl(0, 5, y, show), hl(35, 40, y, show)]
    ic_pins += [(0, y, "L"), (40, y, "R")]
TB = "User.TopBottom"
for x, show in ((20, f"OR({TB}=1,{TB}=3)"), (15, f"{TB}>=2"), (25, f"{TB}>=2")):
    ic += [Item("line", Path([("M", x, ft(WI, 2.5)), ("L", x, "Height")]), show),
           Item("line", Path([("M", x, "0"), ("L", x, fb(WI, 2.5))]), show)]
# the points above and below: hidden ones on the first (top) or last (bottom) side terminal
P1 = f"Height-Width*{share(5, WI)}"
PN = f"Height-Width*{share(5, WI)}*User.N"
X1 = f"IF({TB}=1,Width*0.5,Width*{share(15, WI)})"
for cond, x in ((f"{TB}>=1", X1), (f"{TB}>=2", f"Width*{share(25, WI)}"), (f"{TB}=3", "Width*0.5")):
    ic_pins.append(("raw", f"IF({cond},{x},0)", f"IF({cond},Height,{P1})", f"IF({cond},0,1)", f"IF({cond},-1,0)"))
    ic_pins.append(("raw", f"IF({cond},{x},0)", f"IF({cond},0,{PN})", f"IF({cond},0,1)", f"IF({cond},1,0)"))
add(Sym(
    "Integrated circuit", "integrated_circuit", WI, 30,
    T("Baustein (IC)", "Integrated circuit", "Circuito integrado", "Circuito integrato", "Circuit intégré"),
    T("Baustein nach IEC 60617-12: ein Rechteck mit Anschlüssen links und rechts, deren Zahl je Seite wählbar ist (das Symbol wächst mit), wahlweise auch oben und unten.",
      "Integrated circuit to IEC 60617-12: a rectangle with terminals on the left and right, their number per side to choose (the symbol grows), optionally also at top and bottom.",
      "Circuito integrado según IEC 60617-12: un rectángulo con terminales a izquierda y derecha, su número por lado a elegir (el símbolo crece), opcionalmente también arriba y abajo.",
      "Circuito integrato secondo IEC 60617-12: un rettangolo con terminali a sinistra e a destra, il loro numero per lato a scelta (il simbolo cresce), a scelta anche sopra e sotto.",
      "Circuit intégré selon la CEI 60617-12 : un rectangle avec des bornes à gauche et à droite, leur nombre par côté au choix (le symbole grandit), au choix aussi en haut et en bas."),
    T("Baustein, IC, integrierter Schaltkreis, Chip, Gehäuse, Anschlüsse, Funktionsblock, IEC 60617-12",
      "integrated circuit, IC, chip, package, pins, function block, IEC 60617-12",
      "circuito integrado, CI, chip, encapsulado, terminales, bloque funcional, IEC 60617-12",
      "circuito integrato, CI, chip, contenitore, terminali, blocco funzionale, IEC 60617-12",
      "circuit intégré, CI, puce, boîtier, broches, bloc fonctionnel, CEI 60617-12"),
    ic_pins, ic,
    choices=[Choice("Pins", T("Anschlüsse je Seite", "Terminals per side", "Terminales por lado", "Terminali per lato", "Bornes par côté"),
                    T("Anzahl der Anschlüsse links und rechts (der Baustein wächst mit)", "Number of terminals on the left and right (the block grows with it)",
                      "Número de terminales a izquierda y derecha (el bloque crece con ellos)",
                      "Numero di terminali a sinistra e a destra (il blocco cresce con essi)",
                      "Nombre de bornes à gauche et à droite (le bloc grandit avec elles)"),
                    [LANG_NUM(str(v)) for v in range(2, SIDE + 1)], 2),
             Choice("TopBottom", T("Oben und unten", "Top and bottom", "Arriba y abajo", "Sopra e sotto", "En haut et en bas"),
                    T("Anschlüsse oben und unten (z. B. Versorgung und Masse)", "Terminals at top and bottom (e.g. supply and ground)",
                      "Terminales arriba y abajo (p. ej. alimentación y masa)", "Terminali sopra e sotto (ad es. alimentazione e massa)",
                      "Bornes en haut et en bas (p. ex. alimentation et masse)"),
                    [T("Keine", "None", "Ninguno", "Nessuno", "Aucune"), LANG_NUM("1"), LANG_NUM("2"), LANG_NUM("3")])],
    extra_user=["N:  Value = User.Pins+2"],
    height=f"Width*{share(10, WI)}*INT((User.N+2)/2)",
    comment="Baustein (IEC 60617-12, Rechteck mit Anschlüssen): Kasten 40 mm breit, das Rechteck 30 mm breit; Anschlüsse\n"
            "links und rechts im 5-mm-Raster ab 5 mm unter der Oberkante.  Anschlüsse je Seite 2-12 im Kontextmenü: die\n"
            "Höhe wächst mit (Vielfache von 10 mm, bei gerader Zahl 5 mm mehr Rand unten); Punkte nicht gezeigter\n"
            "Anschlüsse liegen auf dem letzten.  Oben und unten wahlweise 1-3 Anschlüsse (Leitung 2,5 mm, bei x 15, 20,\n"
            "25 mm); ohne sie liegen ihre Punkte auf dem ersten bzw. letzten linken Anschluss.  Visios „4X Baust.\n"
            "Komplett/Oben/Mitte/Basis“, „1X Baust. …“, „Horiz. Erweiterung“ und „Vert. Erweiterung“ in einem Master.",
))

# ---------------------------------------------------------------- chip in top view (own depiction)
WC = 20
PACKS = [("DIP-8", 4), ("DIP-14", 7), ("DIP-16", 8), ("DIP-20", 10), ("DIP-24", 12), ("DIP-28", 14)]
NPACK = "14"
for k in range(len(PACKS) - 2, -1, -1):
    NPACK = f"IF(User.Package={k},{PACKS[k][1]},{NPACK})"
TOP5 = ft(WC, 5)
BOT = f"Height-Width*{share(5, WC)}*(User.N+2)"
chip = [Item("body", Path([("M", 5, TOP5), ("L", 8.5, TOP5), ("A", 11.5, TOP5, 10, ft(WC, 6.5)), ("L", 15, TOP5),
                           ("L", 15, BOT), ("L", 5, BOT)], True))]
chip_pins = []
for k in range(1, 15):
    d = 5 * (k + 1)
    show = None if k <= 4 else f"User.N>={k}"
    chip += [rect(0, ft(WC, d + 0.8), 5, ft(WC, d - 0.8), show=show), rect(15, ft(WC, d + 0.8), 20, ft(WC, d - 0.8), show=show)]
    y = f"Height-Width*{share(5, WC)}*(1+MIN({k},User.N))"
    chip_pins += [(0, y, "L"), (20, y, "R")]
chip.append(circle(7.6, ft(WC, 10), 0.7, kind="ink"))
add(Sym(
    "Chip (top view)", "chip_top_view", WC, 30,
    T("Chip (Draufsicht)", "Chip (top view)", "Chip (vista superior)", "Chip (vista dall'alto)", "Puce (vue de dessus)"),
    T("Baustein im Dual-in-line-Gehäuse von oben, mit Kerbe und Markierung von Anschluss 1; Gehäuse wählbar.",
      "Integrated circuit in a dual in-line package seen from above, with the notch and the pin 1 mark; package to choose.",
      "Circuito integrado en encapsulado DIP visto desde arriba, con la muesca y la marca del terminal 1; encapsulado a elegir.",
      "Circuito integrato in contenitore DIP visto dall'alto, con la tacca e il segno del piedino 1; contenitore a scelta.",
      "Circuit intégré en boîtier DIP vu de dessus, avec l'encoche et le repère de la broche 1 ; boîtier au choix."),
    T("Chip, Draufsicht, DIP, Gehäuse, Baustein, Tafel, IC, Bestückung",
      "chip, top view, DIP, package, dual in-line, integrated circuit, IC, layout",
      "chip, vista superior, DIP, encapsulado, circuito integrado, CI",
      "chip, vista dall'alto, DIP, contenitore, circuito integrato, CI",
      "puce, vue de dessus, DIP, boîtier, circuit intégré, CI"),
    chip_pins, chip,
    choices=[Choice("Package", T("Gehäuse", "Package", "Encapsulado", "Contenitore", "Boîtier"),
                    T("Dual-in-line-Gehäuse nach der Zahl der Anschlüsse (der Chip wächst mit)", "Dual in-line package by its number of pins (the chip grows with it)",
                      "Encapsulado DIP según su número de terminales (el chip crece con él)",
                      "Contenitore DIP secondo il numero di piedini (il chip cresce con esso)",
                      "Boîtier DIP selon son nombre de broches (la puce grandit avec lui)"),
                    [LANG_NUM(p) for p, _ in PACKS])],
    extra_user=[f"N:  Value = {NPACK}"],
    height=f"Width*{share(10, WC)}*INT((User.N+3)/2)",
    comment="Chip in Draufsicht: eigene Darstellung (IEC 60617 zeichnet Bausteine nur als Rechteck), ein\n"
            "Dual-in-line-Gehäuse 10 mm breit mit der Kerbe oben und dem Punkt an Anschluss 1, die Beinchen 5 x 1,6 mm\n"
            "im 5-mm-Raster (nicht maßstäblich) ab 10 mm unter der Oberkante; ein Verbindungspunkt am Ende jedes\n"
            "Beinchens.  Gehäuse DIP-8 bis DIP-28 im Kontextmenü, die Höhe wächst mit (Vielfache von 10 mm); Punkte\n"
            "nicht gezeigter Anschlüsse liegen auf dem letzten.  Visios „Tafel“.",
))

# ---------------------------------------------------------------- negation, ground
add(negation_sym())

EARTH = "User.Kind=0"
CHASSIS = "User.Kind=1"
add(Sym(
    "Ground", "ground", 10, 10,
    T("Erde, Masse", "Earth, frame", "Tierra, masa", "Terra, massa", "Terre, masse"),
    T("Erde nach IEC 60617 (drei kürzer werdende Striche) oder Masse, Gehäuse (Strich mit Schrägstrichen).",
      "Earth to IEC 60617 (three bars getting shorter) or frame, chassis (a bar with oblique strokes).",
      "Tierra según IEC 60617 (tres barras cada vez más cortas) o masa, chasis (una barra con trazos oblicuos).",
      "Terra secondo IEC 60617 (tre barre sempre più corte) o massa, telaio (una barra con tratti obliqui).",
      "Terre selon la CEI 60617 (trois barres de plus en plus courtes) ou masse, châssis (une barre avec des traits obliques)."),
    T("Erde, Erdung, Masse, Gehäuse, Bezugspotential, GND, IEC 60617",
      "earth, ground, frame, chassis, reference potential, GND, IEC 60617",
      "tierra, masa, chasis, potencial de referencia, GND, IEC 60617",
      "terra, massa, telaio, potenziale di riferimento, GND, IEC 60617",
      "terre, masse, châssis, potentiel de référence, GND, CEI 60617"),
    [(5, 10, "U")],
    [line((5, 10), (5, 5)),
     line((1, 5), (9, 5), show=EARTH), line((2.5, 3.5), (7.5, 3.5), show=EARTH), line((4, 2), (6, 2), show=EARTH),
     line((2, 5), (8, 5), show=CHASSIS), line((2, 5), (0.5, 2.5), show=CHASSIS), line((5, 5), (3.5, 2.5), show=CHASSIS),
     line((8, 5), (6.5, 2.5), show=CHASSIS)],
    text="right",
    choices=[Choice("Kind", KIND, T("Erde oder Masse (Gehäuse)", "Earth or frame (chassis)", "Tierra o masa (chasis)",
                                    "Terra o massa (telaio)", "Terre ou masse (châssis)"),
                    [T("Erde", "Earth", "Tierra", "Terra", "Terre"),
                     T("Masse, Gehäuse", "Frame, chassis", "Masa, chasis", "Massa, telaio", "Masse, châssis")])],
    comment="Erde (IEC 60617 02-15-01): Anschluss oben, drei Striche 8, 5 und 2 mm, wie „Ground“ in elec_basic;\n"
            "im Kontextmenü Masse, Gehäuse (IEC 60617-2, Rahmen/Gehäuse): ein Strich 6 mm mit drei Schrägstrichen\n"
            "darunter.  Visios „Erde“ dieser Schablone.",
))

# ---------------------------------------------------------------- multiplexer (IEC 60617-12)
# select inputs 0 ... with the bracket G0/n-1, then the data inputs 0 ... n-1 one row lower; drawn for
# each width and fixed to the top edge
MUX = [(1, 2, 30), (2, 4, 50), (3, 8, 70)]  # select lines, data inputs, height
mux = [box()] + at_top(text("MUX", 15, 24, 2.8), W, 30)
for v, (s, nd, h0) in enumerate(MUX):
    sh = f"User.Inputs={v}"
    it = []
    for k in range(s):
        it += text(str(k), 6.4, h0 - 10 - 5 * k, L, "l", show=sh)
    y0, y1 = h0 - 10, h0 - 5 - 5 * s
    if s == 1:
        it += text("G0/1", 9.2, y0, L, "l", show=sh)
    else:
        ym = (y0 + y1) / 2
        it += [line((8.4, y0 + 1.2), (9.2, y0 + 1.2), (9.2, y1 - 1.2), (8.4, y1 - 1.2), show=sh), line((9.2, ym), (10, ym), show=sh)]
        it += text(f"G0/{nd - 1}", 10.6, ym, L, "l", show=sh)
    for j in range(nd):
        it += text(str(j), 6.4, h0 - 15 - 5 * s - 5 * j, L, "l", show=sh)
    mux += at_top(it, W, h0)
mux_pins = []
for k in range(3):
    y = f"Height-{F5}*(1+MIN({k + 1},User.S))"
    mux.append(hl(0, 5, y, None if k == 0 else f"User.S>{k}"))
    mux_pins.append((0, y, "L"))
for j in range(8):
    y = f"Height-{F5}*(3+User.S+MIN({j},User.D-1))"
    mux.append(hl(0, 5, y, None if j < 2 else f"User.D>{j}"))
    mux_pins.append((0, y, "L"))
mux.append(hl(25, 30, "Height*0.5"))
add(Sym(
    "Multiplexer", "multiplexer", W, 30,
    T("Multiplexer", "Multiplexer", "Multiplexor", "Multiplexer", "Multiplexeur"),
    T("Multiplexer nach IEC 60617-12: MUX mit den Auswahleingängen (G-Abhängigkeit) und 2, 4 oder 8 Dateneingängen.",
      "Multiplexer to IEC 60617-12: MUX with the select inputs (G dependency) and 2, 4 or 8 data inputs.",
      "Multiplexor según IEC 60617-12: MUX con las entradas de selección (dependencia G) y 2, 4 u 8 entradas de datos.",
      "Multiplexer secondo IEC 60617-12: MUX con gli ingressi di selezione (dipendenza G) e 2, 4 o 8 ingressi dati.",
      "Multiplexeur selon la CEI 60617-12 : MUX avec les entrées de sélection (dépendance G) et 2, 4 ou 8 entrées de données."),
    T("Multiplexer, MUX, Datenselektor, Auswahl, Umschalter, G-Abhängigkeit, IEC 60617-12",
      "multiplexer, MUX, data selector, select, G dependency, IEC 60617-12",
      "multiplexor, MUX, selector de datos, selección, dependencia G, IEC 60617-12",
      "multiplexer, MUX, selettore di dati, selezione, dipendenza G, IEC 60617-12",
      "multiplexeur, MUX, sélecteur de données, sélection, dépendance G, CEI 60617-12"),
    mux_pins + [(30, "Height*0.5", "R")], mux,
    choices=[Choice("Inputs", T("Dateneingänge", "Data inputs", "Entradas de datos", "Ingressi dati", "Entrées de données"),
                    T("Anzahl der Dateneingänge (der Baustein wächst mit)", "Number of data inputs (the block grows with it)",
                      "Número de entradas de datos (el bloque crece con ellas)", "Numero di ingressi dati (il blocco cresce con essi)",
                      "Nombre d'entrées de données (le bloc grandit avec elles)"),
                    [LANG_NUM("2"), LANG_NUM("4"), LANG_NUM("8")])],
    extra_user=["S:  Value = User.Inputs+1", "D:  Value = IF(User.Inputs=0,2,IF(User.Inputs=1,4,8))"],
    height=f"Width+{H20}*User.Inputs",
    comment="Multiplexer (IEC 60617-12): Rechteck 20 mm breit, oben MUX; links die Auswahleingänge mit ihrer\n"
            "Wertigkeit 0, 1, 2 und der Klammer G0/1, G0/3 bzw. G0/7 (G-Abhängigkeit), darunter nach einer freien Zeile\n"
            "die Dateneingänge 0 ... n-1, der Ausgang rechts in der Mitte.  Dateneingänge 2/4/8 im Kontextmenü: 30, 50\n"
            "bzw. 70 mm hoch; Punkte nicht gezeigter Eingänge liegen auf dem letzten ihrer Gruppe.  Visios „MUX 2“,\n"
            "„MUX 4“ und „MUX 8“ in einem Master.",
))

# ---------------------------------------------------------------- decoder (IEC 60617-12, code converter X/Y)
NEG = "User.Negated=1"
dec = [box()] + at_top(text("X/Y", 15, 24, 2.8), W, 30)
dec_pins = []
for i, wgt in enumerate(("1", "2", "4")):
    sh = None if i < 2 else "User.Kind=1"
    dec += at_top([line((0, 20 - 5 * i), (5, 20 - 5 * i), show=sh)] + text(wgt, 6.4, 20 - 5 * i, L, "l", show=sh), W, 30)
dec_pins += [(0, ft(W, 10), "L"), (0, ft(W, 15), "L"), (0, f"IF(User.Kind=1,{ft(W, 20)},{ft(W, 15)})", "L")]
for j in range(8):
    y = 50 - 10 - 5 * j
    sh = None if j < 4 else "User.Kind=1"
    dec += at_top([line((25, y), (30, y), show=both(sh, f"NOT({NEG})")), circle(25.8, y, 0.8, kind="line", show=both(sh, NEG)),
                   line((26.6, y), (30, y), show=both(sh, NEG))] + text(str(j), 23.6, y, L, "r", show=sh), W, 50)
    dec_pins.append((30, f"Height-{F5}*(2+MIN({j},User.M-1))", "R"))
add(Sym(
    "Decoder", "decoder", W, 30,
    T("Decoder", "Decoder", "Decodificador", "Decodificatore", "Décodeur"),
    T("Decoder (Code-Umsetzer) nach IEC 60617-12: X/Y, 2 zu 4 oder 3 zu 8, die Eingänge nach ihrer Wertigkeit; Ausgänge wahlweise negiert.",
      "Decoder (code converter) to IEC 60617-12: X/Y, 2 to 4 or 3 to 8, the inputs by weight; outputs optionally negated.",
      "Decodificador (convertidor de código) según IEC 60617-12: X/Y, 2 a 4 o 3 a 8, las entradas por peso; salidas negadas a elegir.",
      "Decodificatore (convertitore di codice) secondo IEC 60617-12: X/Y, 2 a 4 o 3 a 8, gli ingressi per peso; uscite negate a scelta.",
      "Décodeur (convertisseur de code) selon la CEI 60617-12 : X/Y, 2 vers 4 ou 3 vers 8, les entrées par poids ; sorties inversées au choix."),
    T("Decoder, Dekodierer, Code-Umsetzer, Demultiplexer, 1 aus 4, 1 aus 8, X/Y, IEC 60617-12",
      "decoder, code converter, demultiplexer, 1 of 4, 1 of 8, X/Y, IEC 60617-12",
      "decodificador, convertidor de código, demultiplexor, 1 de 4, 1 de 8, IEC 60617-12",
      "decodificatore, convertitore di codice, demultiplexer, 1 su 4, 1 su 8, IEC 60617-12",
      "décodeur, convertisseur de code, démultiplexeur, 1 parmi 4, 1 parmi 8, CEI 60617-12"),
    dec_pins, dec,
    choices=[Choice("Kind", KIND, T("2 Eingänge zu 4 Ausgängen oder 3 zu 8", "2 inputs to 4 outputs or 3 to 8",
                                    "2 entradas a 4 salidas o 3 a 8", "2 ingressi a 4 uscite o 3 a 8", "2 entrées vers 4 sorties ou 3 vers 8"),
                    [T("2 zu 4", "2 to 4", "2 a 4", "2 a 4", "2 vers 4"), T("3 zu 8", "3 to 8", "3 a 8", "3 a 8", "3 vers 8")]),
             Choice("Negated", T("Ausgänge negiert", "Negated outputs", "Salidas negadas", "Uscite negate", "Sorties inversées"),
                    T("Ausgänge L-aktiv mit dem Negationskreis", "Outputs active low with the negation circle",
                      "Salidas activas en bajo con el círculo de negación", "Uscite attive basse con il cerchio di negazione",
                      "Sorties actives à l'état bas avec le cercle de négation"),
                    None, 0, T("Ausgänge negiert", "Negated outputs", "Salidas negadas", "Uscite negate", "Sorties inversées"))],
    extra_user=["M:  Value = 4+4*User.Kind"],
    height=f"Width+{H20}*User.Kind",
    comment="Decoder (IEC 60617-12, Code-Umsetzer): Rechteck 20 mm breit, oben X/Y; Eingänge links mit der\n"
            "Wertigkeit 1, 2, 4, Ausgänge rechts 0 ... 7, alle ab 10 mm unter der Oberkante.  Art im Kontextmenü: 2 zu 4\n"
            "(30 mm hoch) oder 3 zu 8 (50 mm); Ausgänge negiert mit dem Negationskreis.  Punkte nicht gezeigter\n"
            "Anschlüsse liegen auf dem letzten.  Visios „2-zu-4-Decoder“ und „3-zu-8-Decoder“ in einem Master.",
))

# ---------------------------------------------------------------- register (IEC 60617-12, common control block)
# the control block (R, C1) on top, its lower corners stepped in to the array of D elements below
CB = ft(W, 12.5)
ARR = f"Height-Width*{share(12.5, W)}-{F5}*User.N"
reg = [Item("body", Path([("M", 5, ft(W, 2.5)), ("L", 25, ft(W, 2.5)), ("L", 25, CB), ("L", 23.5, CB), ("L", 23.5, ARR),
                          ("L", 6.5, ARR), ("L", 6.5, CB), ("L", 5, CB)], True)),
       hl(6.5, 23.5, CB)]
reg += at_top([line((0, 35), (5, 35)), line((0, 30), (5, 30)), dynamic(5, 30)]
              + text("R", 6.4, 35, L, "l") + text("C1", 7.6, 30, L, "l") + text("1D", 7.9, 25, L, "l"), W, 40)
reg_pins = [(0, ft(W, 5), "L"), (0, ft(W, 10), "L")]
for k in range(8):
    sh = None if k < 4 else f"User.N>{k}"
    y = ft(W, 15 + 5 * k)
    reg += [hl(0, 6.5, y, sh), hl(23.5, 30, y, sh)]
    if k >= 1:
        reg.append(hl(6.5, 23.5, ft(W, 12.5 + 5 * k), sh))
reg_pins += [(0, f"Height-{F5}*(3+MIN({k},User.N-1))", "L") for k in range(8)]
reg_pins += [(30, f"Height-{F5}*(3+MIN({k},User.N-1))", "R") for k in range(8)]
add(Sym(
    "Register", "register", W, 40,
    T("Register", "Register", "Registro", "Registro", "Registre"),
    T("Register aus D-Kippgliedern nach IEC 60617-12: der gemeinsame Steuerblock mit R und C1, darunter 4 oder 8 Speicherglieder.",
      "Register of D flip-flops to IEC 60617-12: the common control block with R and C1, below it 4 or 8 storage elements.",
      "Registro de biestables D según IEC 60617-12: el bloque de control común con R y C1, debajo 4 u 8 elementos de memoria.",
      "Registro di flip-flop D secondo IEC 60617-12: il blocco di controllo comune con R e C1, sotto 4 o 8 elementi di memoria.",
      "Registre de bascules D selon la CEI 60617-12 : le bloc de commande commun avec R et C1, en dessous 4 ou 8 éléments de mémoire."),
    T("Register, Speicherregister, Latch, D-Kippglied, Steuerblock, 4 Bit, 8 Bit, IEC 60617-12",
      "register, storage register, latch, D flip-flop, control block, 4 bit, 8 bit, IEC 60617-12",
      "registro, registro de almacenamiento, biestable D, bloque de control, 4 bits, 8 bits, IEC 60617-12",
      "registro, registro di memoria, flip-flop D, blocco di controllo, 4 bit, 8 bit, IEC 60617-12",
      "registre, registre de mémoire, bascule D, bloc de commande, 4 bits, 8 bits, CEI 60617-12"),
    reg_pins, reg,
    choices=[BITS], extra_user=["N:  Value = 4+4*User.Bits"],
    height=f"Width*{share(40, W)}+{H20}*User.Bits",
    comment="Register (IEC 60617-12, gemeinsamer Steuerblock): oben der Steuerblock 20 x 10 mm mit R (Rücksetzen) und\n"
            "C1 (Takt, flankengesteuert), seine unteren Ecken um 1,5 mm eingezogen; darunter die Speicherglieder je 5 mm\n"
            "hoch, das erste mit 1D (die weiteren gleich, ohne Beschriftung), Eingänge links, Ausgänge rechts.  Bits im\n"
            "Kontextmenü: 4 (40 mm hoch) oder 8 (60 mm); Punkte nicht gezeigter Glieder liegen auf dem letzten.  Visios\n"
            "„4-Bit-Register“ und „8-Bit-Register“ in einem Master (Form des Steuerblocks: Handprüfung).",
))

# ---------------------------------------------------------------- A/D and D/A converter with bit terminals (IEC 60617-13)
AD, DA = "User.Type=0", "User.Type=1"
conv = [box()] + at_top(text("∩/#", 15, 24, 2.8, show=AD) + text("#/∩", 15, 24, 2.8, show=DA), W, 30)
conv += [hl(0, 5, "Height*0.5", AD), hl(25, 30, "Height*0.5", DA)]
conv_pins = [("raw", f"IF({AD},0,Width)", "Height*0.5", f"IF({AD},1,-1)", "0")]
for k in range(8):
    sh = None if k < 4 else f"User.N>{k}"
    y = 50 - 10 - 5 * k
    conv += at_top([line((25, y), (30, y), show=both(sh, AD)), line((0, y), (5, y), show=both(sh, DA))]
                   + text(str(k), 23.6, y, L, "r", show=both(sh, AD)) + text(str(k), 6.4, y, L, "l", show=both(sh, DA)), W, 50)
    conv_pins.append(("raw", f"IF({AD},Width,0)", f"Height-{F5}*(2+MIN({k},User.N-1))", f"IF({AD},-1,1)", "0"))
add(Sym(
    "Data converter", "data_converter", W, 30,
    T("A/D-, D/A-Umsetzer (Baustein)", "A/D, D/A converter (block)", "Convertidor A/D, D/A (bloque)", "Convertitore A/D, D/A (blocco)",
      "Convertisseur A/N, N/A (bloc)"),
    T("Analog-Digital- oder Digital-Analog-Umsetzer nach IEC 60617-13 mit 4 oder 8 Bit-Anschlüssen nach ihrer Wertigkeit.",
      "Analogue-to-digital or digital-to-analogue converter to IEC 60617-13 with 4 or 8 bit terminals by weight.",
      "Convertidor analógico-digital o digital-analógico según IEC 60617-13 con 4 u 8 terminales de bit por peso.",
      "Convertitore analogico-digitale o digitale-analogico secondo IEC 60617-13 con 4 o 8 terminali di bit per peso.",
      "Convertisseur analogique-numérique ou numérique-analogique selon la CEI 60617-13 avec 4 ou 8 bornes de bit par poids."),
    T("Umsetzer, A/D, D/A, ADC, DAC, Analog-Digital-Umsetzer, Bit, IEC 60617-13",
      "converter, A/D, D/A, ADC, DAC, analogue-to-digital, bits, IEC 60617-13",
      "convertidor, A/D, D/A, ADC, DAC, analógico-digital, bits, IEC 60617-13",
      "convertitore, A/D, D/A, ADC, DAC, analogico-digitale, bit, IEC 60617-13",
      "convertisseur, A/N, N/A, CAN, CNA, analogique-numérique, bits, CEI 60617-13"),
    conv_pins, conv,
    choices=[Choice("Type", T("Richtung", "Direction", "Sentido", "Direzione", "Sens"),
                    T("Analog nach digital oder digital nach analog", "Analogue to digital or digital to analogue",
                      "De analógico a digital o de digital a analógico", "Da analogico a digitale o da digitale ad analogico",
                      "D'analogique en numérique ou de numérique en analogique"),
                    [T("Analog-Digital", "Analogue to digital", "Analógico-digital", "Analogico-digitale", "Analogique-numérique"),
                     T("Digital-Analog", "Digital to analogue", "Digital-analógico", "Digitale-analogico", "Numérique-analogique")]),
             BITS],
    extra_user=["N:  Value = 4+4*User.Bits"],
    height=f"Width+{H20}*User.Bits",
    comment="A/D- und D/A-Umsetzer (IEC 60617-13): Rechteck 20 mm breit, oben ∩/# bzw. #/∩; der analoge Anschluss in\n"
            "der Mitte (A/D links, D/A rechts), die Bit-Anschlüsse auf der anderen Seite mit ihrer Wertigkeit 0 ... 7 ab\n"
            "10 mm unter der Oberkante.  Richtung und Bits (4: 30 mm, 8: 50 mm hoch) im Kontextmenü; die Punkte\n"
            "wechseln mit der Richtung die Seite, nicht gezeigte liegen auf dem letzten.  Visios „4-Bit-A/D-Konverter“,\n"
            "„8-Bit-A/D-Konverter“, „4-Bit-D/A-Konverter“ und „8-Bit-D/A-Konverter“ in einem Master.",
))

# ---------------------------------------------------------------- line driver (IEC 60617-12, amplified output)
TRI = "User.ThreeState=1"
ONE, TWO_ = "User.Outputs=0", "User.Outputs=1"


def tri_mark(y, show):
    """the 3-state qualifier: a triangle pointing down"""
    return line((18.2, y + 0.75), (19.8, y + 0.75), (19, y - 0.75), (18.2, y + 0.75), show=show)


drv = [rect(5, 2.5, 25, 17.5), line((0, 10), (5, 10)), line((0, 15), (5, 15), show=TRI)]
drv += text("1", 11, 10, Q) + text("EN", 6.4, 15, L, "l", show=TRI)
drv += [line((25, 10), (30, 10), show=ONE), line((25, 15), (30, 15), show=TWO_), circle(25.8, 5, 0.8, kind="line", show=TWO_),
        line((26.6, 5), (30, 5), show=TWO_)]
drv += text("▷", 22.2, 10, 2.0, show=ONE) + text("▷", 22.2, 15, 2.0, show=TWO_) + text("▷", 22.2, 5, 2.0, show=TWO_)
drv += [tri_mark(10, both(ONE, TRI)), tri_mark(15, both(TWO_, TRI)), tri_mark(5, both(TWO_, TRI))]
add(Sym(
    "Line driver", "line_driver", 30, 20,
    T("Leitungstreiber", "Line driver", "Excitador de línea", "Driver di linea", "Amplificateur de ligne"),
    T("Leitungstreiber nach IEC 60617-12: Puffer mit verstärktem Ausgang (Dreieck), wahlweise mit Gegentaktausgängen und Tri-State-Ausgang mit EN.",
      "Line driver to IEC 60617-12: buffer with an amplified output (triangle), optionally with complementary outputs and a 3-state output with EN.",
      "Excitador de línea según IEC 60617-12: búfer con salida amplificada (triángulo), opcionalmente con salidas complementarias y salida triestado con EN.",
      "Driver di linea secondo IEC 60617-12: buffer con uscita amplificata (triangolo), a scelta con uscite complementari e uscita tri-state con EN.",
      "Amplificateur de ligne selon la CEI 60617-12 : tampon à sortie amplifiée (triangle), au choix à sorties complémentaires et sortie trois états avec EN."),
    T("Leitungstreiber, Treiber, Bustreiber, Puffer, Tri-State, Gegentakt, RS-422, IEC 60617-12",
      "line driver, driver, bus driver, buffer, 3-state, tri-state, differential, IEC 60617-12",
      "excitador de línea, excitador, búfer, triestado, diferencial, IEC 60617-12",
      "driver di linea, driver, buffer, tri-state, differenziale, IEC 60617-12",
      "amplificateur de ligne, pilote de bus, tampon, trois états, différentiel, CEI 60617-12"),
    [(0, 10, "L"), ("raw", "0", f"IF({TRI},Height*0.75,Height*0.5)", "1", "0"),
     ("raw", "Width", f"IF({TWO_},Height*0.75,Height*0.5)", "-1", "0"),
     ("raw", "Width", f"IF({TWO_},Height*0.25,Height*0.5)", "-1", "0")],
    drv,
    choices=[Choice("Outputs", T("Ausgänge", "Outputs", "Salidas", "Uscite", "Sorties"),
                    T("Ein Ausgang oder zwei Gegentaktausgänge (der untere negiert)", "One output or two complementary outputs (the lower one negated)",
                      "Una salida o dos salidas complementarias (la inferior negada)", "Un'uscita o due uscite complementari (quella inferiore negata)",
                      "Une sortie ou deux sorties complémentaires (l'inférieure inversée)"),
                    [T("Einfach", "Single", "Simple", "Singola", "Simple"),
                     T("Gegentakt", "Complementary", "Complementarias", "Complementari", "Complémentaires")]),
             Choice("ThreeState", T("Tri-State", "3-state", "Triestado", "Tri-state", "Trois états"),
                    T("Tri-State-Ausgang mit Freigabeeingang EN", "3-state output with the enable input EN", "Salida triestado con entrada de habilitación EN",
                      "Uscita tri-state con ingresso di abilitazione EN", "Sortie trois états avec l'entrée de validation EN"),
                    None, 0, T("Tri-State-Ausgang", "3-state output", "Salida triestado", "Uscita tri-state", "Sortie trois états"))],
    comment="Leitungstreiber (IEC 60617-12): Rechteck 20 x 15 mm mit 1 und dem Kennzeichen verstärkter Ausgang (Dreieck)\n"
            "am Ausgang; Eingang links in der Mitte.  Im Kontextmenü: Gegentaktausgänge (bei 15 und 5 mm, der untere\n"
            "negiert) und Tri-State (Dreieck nach unten am Ausgang, Eingang EN bei 15 mm); Punkte nicht gezeigter\n"
            "Anschlüsse liegen in der Mitte.  Visios „Treiber“.",
))

# ---------------------------------------------------------------- analogue switch (IEC 60617-13)
# per channel two rows: the control input, below it the switched line with a make contact in the box,
# linked by a dashed line; drawn for the 4-channel box (50 mm) and fixed to the top edge
sw = [box()]
sw_pins = []
for j in range(4):
    sh = None if j < 2 else f"User.N>{j}"
    yc, ys = 50 - 5 - 10 * j, 50 - 10 - 10 * j
    it = [line((0, yc), (5, yc), show=sh), line((0, ys), (12, ys), show=sh), line((12, ys), (18.4, ys + 2.6), show=sh),
          line((18, ys), (30, ys), show=sh)]
    it += dashed((5.6, yc), (15.2, yc), show=sh) + dashed((15.2, yc - 0.7), (15.2, ys + 1.6), show=sh)
    sw += at_top(it, W, 50)
    yc_f = f"Height-{F5}*(1+2*MIN({j},User.N-1))"
    ys_f = f"Height-{F5}*(2+2*MIN({j},User.N-1))"
    sw_pins += [(0, yc_f, "L"), (0, ys_f, "L"), (30, ys_f, "R")]
add(Sym(
    "Analog switch", "analog_switch", W, 30,
    T("Analogschalter", "Analogue switch", "Interruptor analógico", "Interruttore analogico", "Interrupteur analogique"),
    T("Elektronischer Analogschalter mit 2 oder 4 Kanälen: je Kanal ein Steuereingang und ein Schließer im Kasten.",
      "Electronic analogue switch with 2 or 4 channels: per channel a control input and a make contact in the box.",
      "Interruptor analógico electrónico de 2 o 4 canales: por canal una entrada de control y un contacto de cierre en el rectángulo.",
      "Interruttore analogico elettronico a 2 o 4 canali: per canale un ingresso di comando e un contatto di chiusura nel rettangolo.",
      "Interrupteur analogique électronique à 2 ou 4 canaux : par canal une entrée de commande et un contact à fermeture dans le rectangle."),
    T("Analogschalter, elektronischer Schalter, Transmission-Gate, Kanal, Schließer, IEC 60617-13",
      "analogue switch, analog switch, electronic switch, transmission gate, channel, make contact, IEC 60617-13",
      "interruptor analógico, interruptor electrónico, puerta de transmisión, canal, IEC 60617-13",
      "interruttore analogico, interruttore elettronico, porta di trasmissione, canale, IEC 60617-13",
      "interrupteur analogique, commutateur électronique, porte de transmission, canal, CEI 60617-13"),
    sw_pins, sw,
    choices=[Choice("Channels", T("Kanäle", "Channels", "Canales", "Canali", "Canaux"),
                    T("Anzahl der Kanäle (der Baustein wächst mit)", "Number of channels (the block grows with it)",
                      "Número de canales (el bloque crece con ellos)", "Numero di canali (il blocco cresce con essi)",
                      "Nombre de canaux (le bloc grandit avec eux)"),
                    [LANG_NUM("2"), LANG_NUM("4")])],
    extra_user=["N:  Value = 2+2*User.Channels"],
    height=f"Width+{H20}*User.Channels",
    comment="Analogschalter (IEC 60617-13, elektronischer Schalter): Rechteck 20 mm breit; je Kanal 10 mm: oben der\n"
            "Steuereingang, darunter die geschaltete Leitung von links nach rechts mit einem Schließer (IEC 60617-7) im\n"
            "Kasten und einer gestrichelten Wirkverbindung vom Steuereingang.  Kanäle 2/4 im Kontextmenü (30/50 mm hoch);\n"
            "Punkte nicht gezeigter Kanäle liegen auf dem letzten.  Visios „Analogschalter 2“ und „Analogschalter 4“\n"
            "(Darstellung unsicher, Handprüfung).",
))

# ---------------------------------------------------------------- monostable (IEC 60617-12)
RET = "User.Retriggerable=1"
mono = [rect(5, 2.5, 25, 17.5), line((0, 15), (5, 15)), line((0, 5), (5, 5)), dynamic(5, 15),
        line((25, 15), (30, 15)), circle(25.8, 5, 0.8, kind="line"), line((26.6, 5), (30, 5))]
mono += text("R", 6.4, 5, L, "l") + text("1", 12.2, 10, Q, show=f"NOT({RET})")
mono += [line((13.8, 8.6), (14.8, 8.6), (14.8, 11.4), (17.6, 11.4), (17.6, 8.6), (18.6, 8.6), show=f"NOT({RET})"),
         line((12.6, 8.6), (13.6, 8.6), (13.6, 11.4), (16.4, 11.4), (16.4, 8.6), (17.4, 8.6), show=RET)]
add(Sym(
    "Monostable", "monoflop", 30, 20,
    T("Monoflop", "Monostable", "Monoestable", "Monostabile", "Monostable"),
    T("Monostabiles Kippglied nach IEC 60617-12: ein Kasten mit dem Impuls, nicht nachtriggerbar mit 1 davor; Trigger, R, Q und Q negiert.",
      "Monostable element to IEC 60617-12: a box with the pulse, non-retriggerable with a 1 before it; trigger, R, Q and Q negated.",
      "Elemento monoestable según IEC 60617-12: un rectángulo con el impulso, no redisparable con un 1 delante; disparo, R, Q y Q negada.",
      "Elemento monostabile secondo IEC 60617-12: un rettangolo con l'impulso, non riattivabile con un 1 davanti; trigger, R, Q e Q negata.",
      "Élément monostable selon la CEI 60617-12 : un rectangle avec l'impulsion, non redéclenchable avec un 1 devant ; déclenchement, R, Q et Q inversée."),
    T("Monoflop, monostabil, Kippglied, Univibrator, Zeitglied, Impuls, IEC 60617-12",
      "monostable, monoflop, one-shot, multivibrator, timer, pulse, IEC 60617-12",
      "monoestable, multivibrador, temporizador, impulso, IEC 60617-12",
      "monostabile, multivibratore, temporizzatore, impulso, IEC 60617-12",
      "monostable, multivibrateur, temporisateur, impulsion, CEI 60617-12"),
    [(0, 15, "L"), (0, 5, "L"), (30, 15, "R"), (30, 5, "R")], mono,
    choices=[Choice("Retriggerable", T("Nachtriggerbar", "Retriggerable", "Redisparable", "Riattivabile", "Redéclenchable"),
                    T("Nachtriggerbar (ohne die 1 im Kennzeichen)", "Retriggerable (without the 1 in the qualifier)",
                      "Redisparable (sin el 1 en el símbolo)", "Riattivabile (senza l'1 nel simbolo)", "Redéclenchable (sans le 1 dans le symbole)"),
                    None, 0, T("Nachtriggerbar", "Retriggerable", "Redisparable", "Riattivabile", "Redéclenchable"))],
    comment="Monostabiles Kippglied (IEC 60617-12): Rechteck 20 x 15 mm mit dem Kennzeichen Impuls, nicht\n"
            "nachtriggerbar mit 1 davor; Eingänge links: Trigger (flankengesteuert, Dreieck) bei 15, R bei 5 mm;\n"
            "Ausgänge rechts bei 15 und 5 mm (unten negiert).  Nachtriggerbar im Kontextmenü.  Visios „Monoflop“.",
))

# ---------------------------------------------------------------- voltage regulator (own depiction, block style)
GND, ADJ_ = "User.Kind=0", "User.Kind=1"
add(Sym(
    "Voltage regulator", "voltage_regulator", 30, 20,
    T("Spannungsregler", "Voltage regulator", "Regulador de tensión", "Regolatore di tensione", "Régulateur de tension"),
    T("Integrierter Spannungsregler als Baustein mit IN, OUT und GND (fest) oder ADJ (einstellbar) unten.",
      "Integrated voltage regulator as a block with IN, OUT and GND (fixed) or ADJ (adjustable) at the bottom.",
      "Regulador de tensión integrado como bloque con IN, OUT y GND (fijo) o ADJ (ajustable) abajo.",
      "Regolatore di tensione integrato come blocco con IN, OUT e GND (fisso) o ADJ (regolabile) in basso.",
      "Régulateur de tension intégré en bloc avec IN, OUT et GND (fixe) ou ADJ (réglable) en bas."),
    T("Spannungsregler, Festspannungsregler, Längsregler, Stabilisierung, Netzteil, 7805, LM317",
      "voltage regulator, fixed regulator, linear regulator, stabiliser, power supply, 7805, LM317",
      "regulador de tensión, regulador lineal, estabilizador, fuente de alimentación, 7805, LM317",
      "regolatore di tensione, regolatore lineare, stabilizzatore, alimentatore, 7805, LM317",
      "régulateur de tension, régulateur linéaire, stabilisateur, alimentation, 7805, LM317"),
    [(0, 10, "L"), (30, 10, "R"), (15, 0, "D")],
    [rect(5, 2.5, 25, 17.5), line((0, 10), (5, 10)), line((25, 10), (30, 10)), line((15, 0), (15, 2.5))]
    + text("IN", 6.4, 10, L, "l") + text("OUT", 23.6, 10, L, "r")
    + text("GND", 15, 5.3, L, show=GND) + text("ADJ", 15, 5.3, L, show=ADJ_),
    choices=[Choice("Kind", KIND, T("Festspannungsregler (GND) oder einstellbarer Regler (ADJ)", "Fixed regulator (GND) or adjustable regulator (ADJ)",
                                    "Regulador fijo (GND) o ajustable (ADJ)", "Regolatore fisso (GND) o regolabile (ADJ)",
                                    "Régulateur fixe (GND) ou réglable (ADJ)"),
                    [T("Fest", "Fixed", "Fijo", "Fisso", "Fixe"), T("Einstellbar", "Adjustable", "Ajustable", "Regolabile", "Réglable")])],
    comment="Spannungsregler: eigene Darstellung im Blockstil (IEC 60617 hat kein eigenes Symbol für den integrierten\n"
            "Regler): Rechteck 20 x 15 mm mit den Anschlussnamen IN (links), OUT (rechts) und GND bzw. ADJ (unten,\n"
            "Anschluss in der Mitte der Unterkante).  Art im Kontextmenü.  Visios „Spannungsregler“.",
))

# ---------------------------------------------------------------- pulse-width modulator (own depiction, block style)
add(Sym(
    "Pulse-width modulator", "pwm", 30, 20,
    T("Pulsweitenmodulator", "Pulse-width modulator", "Modulador de ancho de pulso", "Modulatore di larghezza d'impulso",
      "Modulateur de largeur d'impulsion"),
    T("Pulsweitenmodulator als Baustein: das Eingangssignal bestimmt die Breite der Impulse am Ausgang.",
      "Pulse-width modulator as a block: the input sets the width of the pulses at the output.",
      "Modulador de ancho de pulso como bloque: la entrada fija el ancho de los impulsos en la salida.",
      "Modulatore di larghezza d'impulso come blocco: l'ingresso fissa la larghezza degli impulsi in uscita.",
      "Modulateur de largeur d'impulsion en bloc : l'entrée fixe la largeur des impulsions en sortie."),
    T("Pulsweitenmodulator, PWM, Pulsbreite, Tastverhältnis, Modulator, Impuls",
      "pulse-width modulator, PWM, pulse width, duty cycle, modulator, pulse",
      "modulador de ancho de pulso, PWM, ciclo de trabajo, modulador, impulso",
      "modulatore di larghezza d'impulso, PWM, duty cycle, modulatore, impulso",
      "modulateur de largeur d'impulsion, MLI, PWM, rapport cyclique, modulateur, impulsion"),
    [(0, 10, "L"), (30, 10, "R")],
    [rect(5, 2.5, 25, 17.5), line((0, 10), (5, 10)), line((25, 10), (30, 10)),
     line((6.5, 6.5), (7, 6.5), (7, 13.5), (7.8, 13.5), (7.8, 6.5), (11, 6.5), (11, 13.5), (12.6, 13.5), (12.6, 6.5), (15, 6.5),
          (15, 13.5), (17.4, 13.5), (17.4, 6.5), (19, 6.5), (19, 13.5), (22.2, 13.5), (22.2, 6.5), (23.5, 6.5))],
    comment="Pulsweitenmodulator: eigene Darstellung im Blockstil (IEC 60617 hat kein eigenes Symbol): Rechteck\n"
            "20 x 15 mm mit vier Impulsen gleicher Periode und wachsender Breite; Eingang links, Ausgang rechts auf\n"
            "halber Höhe.  Visios „Impulsbreitenmodulator“.",
))

# ---------------------------------------------------------------- output qualifiers (IEC 60617-12)
OQ = [T("Offen, L-Typ (offener Kollektor)", "Open circuit, L-type (open collector)", "Abierta, tipo L (colector abierto)",
        "Aperta, tipo L (collettore aperto)", "Ouverte, type L (collecteur ouvert)"),
      T("Offen, H-Typ (offener Emitter)", "Open circuit, H-type (open emitter)", "Abierta, tipo H (emisor abierto)",
        "Aperta, tipo H (emettitore aperto)", "Ouverte, type H (émetteur ouvert)"),
      T("Tri-State", "3-state", "Triestado", "Tri-state", "Trois états")]
DIA = [(3.6, 5), (5, 6.4), (6.4, 5), (5, 3.6), (3.6, 5)]
add(Sym(
    "Output qualifier", "output_qualifier", 10, 10,
    T("Ausgangskennzeichen", "Output qualifier", "Símbolo de salida", "Simbolo di uscita", "Symbole de sortie"),
    T("Kennzeichen eines Ausgangs nach IEC 60617-12 zum Setzen in den Baustein: offener Ausgang (L- oder H-Typ) oder Tri-State.",
      "Qualifier of an output to IEC 60617-12 to set into the block: open-circuit output (L- or H-type) or 3-state.",
      "Símbolo de una salida según IEC 60617-12 para colocar en el bloque: salida abierta (tipo L o H) o triestado.",
      "Simbolo di un'uscita secondo IEC 60617-12 da inserire nel blocco: uscita aperta (tipo L o H) o tri-state.",
      "Symbole d'une sortie selon la CEI 60617-12 à placer dans le bloc : sortie ouverte (type L ou H) ou trois états."),
    T("Ausgang, offener Kollektor, Open Drain, offener Emitter, Tri-State, Schalterpunkt, IEC 60617-12",
      "output, open collector, open drain, open emitter, 3-state, tri-state, IEC 60617-12",
      "salida, colector abierto, drenador abierto, emisor abierto, triestado, IEC 60617-12",
      "uscita, collettore aperto, drain aperto, emettitore aperto, tri-state, IEC 60617-12",
      "sortie, collecteur ouvert, drain ouvert, émetteur ouvert, trois états, CEI 60617-12"),
    [],
    [line(*DIA, show="User.Kind<>2"), line((3.6, 2.8), (6.4, 2.8), show="User.Kind=0"), line((3.6, 7.2), (6.4, 7.2), show="User.Kind=1"),
     line((3.4, 6.2), (6.6, 6.2), (5, 3.4), (3.4, 6.2), show="User.Kind=2")],
    choices=[Choice("Kind", KIND, T("Art des Ausgangs", "Kind of output", "Tipo de salida", "Tipo di uscita", "Type de sortie"), OQ)],
    objtype=0,
    comment="Ausgangskennzeichen (IEC 60617-12): offener Ausgang L-Typ (Raute mit Strich darunter, z. B. offener\n"
            "Kollektor), H-Typ (Strich darüber, offener Emitter) oder Tri-State (Dreieck nach unten); 2,8 mm groß in einem\n"
            "Kasten 10 x 10 mm ohne Anschlüsse, zum Setzen neben einen Ausgang im Baustein.  Art im Kontextmenü.  Als\n"
            "IEC-Entsprechung für Visios „Schalterpunkt“ (Zuordnung unsicher, Handprüfung).",
))

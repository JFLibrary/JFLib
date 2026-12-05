# sym_ic.py -- (JD35) the symbols of "Integrierte Schaltkreise" (stencils/elec_ic, SH-065) for
# make_electrical.py, first part (probe sheet): a binary counter after IEC 60617-12 in its DIN EN form
# (F14), drawn anew; no IEEE 91 distinctive shapes.  Coordinates in mm inside the box (x right, y up);
# boxes multiples of 10 mm, terminals on the 5 mm grid.  Labels from the stroke font.

from make_electrical import T, Sym, line, rect
from strokes import text
from blocks import dynamic

SYMBOLS = []
CAT = "Electrical;Logic;IC"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


L = 2.2  # cap height of the pin labels

# ---------------------------------------------------------------- 4-bit counter (IEC 60617-12, counters)
ctr = [rect(5, 2.5, 25, 37.5), text("CTR4", 15, 34, 2.8),
       line((0, 30), (5, 30)), line((0, 20), (5, 20)), dynamic(5, 20),
       text("CT=0", 6.4, 30, L, "l"), text("+", 8.2, 20, L, "l")]
for k, y in enumerate((25, 20, 15, 10)):
    ctr += [line((25, y), (30, y))] + text(str(k), 23.6, y, L, "r")
add(Sym(
    "4-bit counter", "counter_4", 30, 40,
    T("4-Bit-Zähler", "4-bit counter", "Contador de 4 bits", "Contatore a 4 bit", "Compteur 4 bits"),
    T("Binärzähler mit 4 Bit nach IEC 60617-12: CTR4, Rücksetzen (CT=0) und Zähleingang (+), Ausgänge 0 bis 3 nach der Wertigkeit.",
      "4-bit binary counter to IEC 60617-12: CTR4, reset (CT=0) and count input (+), outputs 0 to 3 by weight.",
      "Contador binario de 4 bits según IEC 60617-12: CTR4, puesta a cero (CT=0) y entrada de cuenta (+), salidas 0 a 3 por peso.",
      "Contatore binario a 4 bit secondo IEC 60617-12: CTR4, azzeramento (CT=0) e ingresso di conteggio (+), uscite da 0 a 3 per peso.",
      "Compteur binaire 4 bits selon la CEI 60617-12 : CTR4, remise à zéro (CT=0) et entrée de comptage (+), sorties 0 à 3 par poids."),
    T("Zähler, Binärzähler, CTR4, 4 Bit, Zählerbaustein, Counter, IEC 60617-12",
      "counter, binary counter, CTR4, 4 bit, counter chip, IEC 60617-12",
      "contador, contador binario, CTR4, 4 bits, IEC 60617-12",
      "contatore, contatore binario, CTR4, 4 bit, IEC 60617-12",
      "compteur, compteur binaire, CTR4, 4 bits, CEI 60617-12"),
    [(0, 30, "L"), (0, 20, "L"), (30, 25, "R"), (30, 20, "R"), (30, 15, "R"), (30, 10, "R")],
    ctr, text="top",
    comment="Binärzähler 4 Bit (IEC 60617-12, Zähler): Rechteck 20 x 35 mm, oben das Kennzeichen CTR4; Eingänge\n"
            "links: Rücksetzen CT=0 und der Zähleingang + (flankengesteuert, Dreieck); Ausgänge rechts mit ihrer\n"
            "Wertigkeit 0-3.  Visios „4-Bit-Zähler“.",
))

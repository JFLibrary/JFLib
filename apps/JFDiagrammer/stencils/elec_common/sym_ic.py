# sym_ic.py -- (JD35) the symbols of "Integrierte Schaltkreise" (stencils/elec_ic, SH-065) for
# make_electrical.py, first part (probe sheet): a binary counter after IEC 60617-12 in its DIN EN form
# (F14), drawn anew; no IEEE 91 distinctive shapes.  Coordinates in mm inside the box (x right, y up);
# boxes multiples of 10 mm, terminals on the 5 mm grid.  Labels from the stroke font.  The counter grows
# with its bits: its y are formulas (sym_logic2.py: ft, fb, at_top, at_bottom).

from make_electrical import T, Sym, Choice, line, rect, share
from strokes import text
from blocks import dynamic, LANG_NUM
from sym_logic2 import ft, fb, at_top, at_bottom, both

SYMBOLS = []
CAT = "Electrical;Logic;IC"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


L = 2.2  # cap height of the pin labels
W = 30
F5 = f"Width*{share(5, W)}"
BITS = Choice("Bits", T("Bits", "Bits", "Bits", "Bit", "Bits"),
              T("Breite in Bit (der Baustein wächst mit)", "Width in bits (the block grows with it)",
                "Anchura en bits (el bloque crece con ella)", "Larghezza in bit (il blocco cresce con essa)",
                "Largeur en bits (le bloc grandit avec elle)"),
              [LANG_NUM("4"), LANG_NUM("8")])

# ---------------------------------------------------------------- counter (IEC 60617-12, counters)
# drawn for the 4-bit box (40 mm high) and fixed to the top edge: the 8-bit box is 60 mm high, outputs
# 4-7 continue below; the carry output of the divider sits 5 mm above the bottom edge
ctr = [rect(5, fb(W, 2.5), 25, ft(W, 2.5))]
ctr += at_top(text("CTR4", 15, 34, 2.8, show="AND(User.Bits=0,User.Kind=0)")
              + text("CTR8", 15, 34, 2.8, show="AND(User.Bits=1,User.Kind=0)")
              + text("CTRDIV16", 15, 34, 2.4, show="AND(User.Bits=0,User.Kind=1)")
              + text("CTRDIV256", 15, 34, 2.4, show="AND(User.Bits=1,User.Kind=1)")
              + [line((0, 30), (5, 30)), line((0, 20), (5, 20)), dynamic(5, 20)]
              + text("CT=0", 6.4, 30, L, "l") + text("+", 8.2, 20, L, "l"), W, 40)
for k in range(8):
    y = 25 - 5 * k
    show = None if k < 4 else "User.Bits=1"
    ctr += at_top([line((25, y), (30, y), show=show)] + text(str(k), 23.6, y, L, "r", show=show), W, 40)
ctr += at_bottom([line((25, 5), (30, 5), show="User.Kind=1")]
                 + text("CT=15", 23.6, 5, L, "r", show=both("User.Kind=1", "User.Bits=0"))
                 + text("CT=255", 23.6, 5, L, "r", show=both("User.Kind=1", "User.Bits=1")), W)
add(Sym(
    "4-bit counter", "counter_4", W, 40,
    T("Zähler", "Counter", "Contador", "Contatore", "Compteur"),
    T("Binärzähler nach IEC 60617-12: CTR4 oder CTR8, Rücksetzen (CT=0) und Zähleingang (+), Ausgänge nach der Wertigkeit; als Teiler (CTRDIV) mit Übertrag.",
      "Binary counter to IEC 60617-12: CTR4 or CTR8, reset (CT=0) and count input (+), outputs by weight; as a divider (CTRDIV) with carry.",
      "Contador binario según IEC 60617-12: CTR4 o CTR8, puesta a cero (CT=0) y entrada de cuenta (+), salidas por peso; como divisor (CTRDIV) con acarreo.",
      "Contatore binario secondo IEC 60617-12: CTR4 o CTR8, azzeramento (CT=0) e ingresso di conteggio (+), uscite per peso; come divisore (CTRDIV) con riporto.",
      "Compteur binaire selon la CEI 60617-12 : CTR4 ou CTR8, remise à zéro (CT=0) et entrée de comptage (+), sorties par poids ; en diviseur (CTRDIV) avec retenue."),
    T("Zähler, Binärzähler, CTR4, CTR8, Teiler, Frequenzteiler, CTRDIV, IEC 60617-12",
      "counter, binary counter, CTR4, CTR8, divider, frequency divider, CTRDIV, IEC 60617-12",
      "contador, contador binario, CTR4, CTR8, divisor, divisor de frecuencia, IEC 60617-12",
      "contatore, contatore binario, CTR4, CTR8, divisore, divisore di frequenza, IEC 60617-12",
      "compteur, compteur binaire, CTR4, CTR8, diviseur, diviseur de fréquence, CEI 60617-12"),
    [(0, ft(W, 10), "L"), (0, ft(W, 20), "L")]
    + [(30, f"Height-{F5}*(3+MIN({k},User.N-1))", "R") for k in range(8)]
    + [("raw", "Width", f"IF(User.Kind=1,{fb(W, 5)},Height-{F5}*(2+User.N))", "-1", "0")],
    ctr, text="top",
    choices=[BITS,
             Choice("Kind", T("Art", "Kind", "Tipo", "Tipo", "Type"),
                    T("Zähler oder Teiler mit Übertragsausgang", "Counter or divider with a carry output",
                      "Contador o divisor con salida de acarreo", "Contatore o divisore con uscita di riporto",
                      "Compteur ou diviseur avec sortie de retenue"),
                    [T("Zähler", "Counter", "Contador", "Contatore", "Compteur"),
                     T("Teiler (CTRDIV)", "Divider (CTRDIV)", "Divisor (CTRDIV)", "Divisore (CTRDIV)", "Diviseur (CTRDIV)")])],
    extra_user=["N:  Value = 4+4*User.Bits"],
    height=f"Width*{share(40, W)}+Width*{share(20, W)}*User.Bits",
    comment="Binärzähler (IEC 60617-12, Zähler): Rechteck 20 mm breit, oben das Kennzeichen CTR4/CTR8; Eingänge links:\n"
            "Rücksetzen CT=0 und der Zähleingang + (flankengesteuert, Dreieck), 10 und 20 mm unter der Oberkante;\n"
            "Ausgänge rechts mit ihrer Wertigkeit ab 15 mm unter der Oberkante.  Bits im Kontextmenü: 4 (40 mm hoch)\n"
            "oder 8 (60 mm); Art: Zähler oder Teiler CTRDIV16/CTRDIV256 mit dem Übertragsausgang CT=15/CT=255 5 mm\n"
            "über der Unterkante.  Punkte nicht gezeigter Ausgänge liegen auf dem letzten.  Visios „4-Bit Zähler“,\n"
            "„8-Bit Zähler“, „4-Bit-Zähler mit Teiler“ und „8-Bit-Zähler mit Teiler“ in einem Master.",
))

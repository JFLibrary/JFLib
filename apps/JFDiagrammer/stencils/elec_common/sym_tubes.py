# sym_tubes.py -- (JD35) the electron tubes of Visio's older "Halbleiter und Elektronenröhren" (SH-064)
# for the stencil "Halbleiter und Röhren" (stencils/elec_semi) of make_electrical.py: diode, triode,
# tetrode and pentode after IEC 60617-5 (electron tubes) in its DIN EN form (F14), drawn anew.  The
# envelope a circle (tinted), the anode a bar at the top, the grids dashed, the cathode indirectly heated
# (a bar with a hook over the heater) or directly heated (the filament is the cathode), as a variant.
# Terminals: anode at the top, grids on the sides, heater and cathode at the bottom, all on the 5 mm grid;
# the box 20 x 20 mm (diode, triode, tetrode), 30 x 30 mm for the pentode's three grids.  Coordinates in
# mm inside the box (x right, y up).  Visio's "MOSFET" and "IGFET N/P" of that older stencil are the
# MOSFET N- and P-channel of sym_semi.py and sym_semi2.py.

from make_electrical import T, Sym, Choice, line, circle, n

SYMBOLS = []
CAT = "Electrical;Tube"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def r3(v):
    return round(v, 3)


def dashed(x0, x1, y, dash=1.2, gap=0.8):
    """a grid (IEC 60617-5): a dashed line from x0 to x1, starting and ending with a dash"""
    n = max(1, round((x1 - x0 + gap) / (dash + gap)))
    d = (x1 - x0 - (n - 1) * gap) / n
    return [line((r3(x0 + k * (d + gap)), y), (r3(x0 + k * (d + gap) + d), y)) for k in range(n)]


CATHODE = Choice("Cathode", T("Kathode", "Cathode", "Cátodo", "Catodo", "Cathode"),
                 T("Indirekt geheizte Kathode mit Heizfaden oder direkt geheizte Kathode (der Heizfaden ist die Kathode)",
                   "Indirectly heated cathode with its heater, or directly heated cathode (the filament is the cathode)",
                   "Cátodo de caldeo indirecto con su filamento, o de caldeo directo (el filamento es el cátodo)",
                   "Catodo a riscaldamento indiretto con il filamento, o a riscaldamento diretto (il filamento è il catodo)",
                   "Cathode à chauffage indirect avec son filament, ou à chauffage direct (le filament est la cathode)"),
                 [T("Indirekt geheizt", "Indirectly heated", "Caldeo indirecto", "Riscaldamento indiretto", "Chauffage indirect"),
                  T("Direkt geheizt", "Directly heated", "Caldeo directo", "Riscaldamento diretto", "Chauffage direct")])


def bottom(xh0, xh1, xk, yk, y_in):
    """heater and cathode: the heater's leads at xh0 and xh1 (pins at the bottom), bent at y_in, its point
    1.4 mm under the cathode bar yk; the cathode bar from beside the heater to xk, its lead down to the pin
    at xk; directly heated, the filament's point rises to the cathode bar and the bar goes"""
    xm = (xh0 + xh1) / 2
    ind, dire = "User.Cathode=0", "User.Cathode=1"
    hook = r3(xh0 + 1.4)
    return [line((xh0, 0), (xh0, y_in), (xm, r3(yk - 1.4)), (xh1, y_in), (xh1, 0), show=ind),
            line((hook, r3(yk - 1.0)), (hook, yk), (xk, yk), (xk, 0), show=ind),
            line((xh0, 0), (xh0, y_in), (xm, yk), (xh1, y_in), (xh1, 0), show=dire)]


def cathode_pin(xk, xh1, w):
    """the cathode's connection point: at xk, or on the filament's right lead when directly heated"""
    return ("raw", f"IF(User.Cathode=1,Width*{n(xh1)}/{n(w)},Width*{n(xk)}/{n(w)})", "0", "0", "1")


def anode(cx, y, half, top):
    return [line((cx - half, y), (cx + half, y)), line((cx, y), (cx, top))]


TUBE_KW = T("Elektronenröhre, Röhre, Kathode, IEC 60617-5",
            "electron tube, valve, vacuum tube, IEC 60617-5",
            "válvula electrónica, tubo de vacío, cátodo, IEC 60617-5",
            "valvola termoionica, tubo a vuoto, catodo, IEC 60617-5",
            "tube électronique, lampe, cathode, CEI 60617-5")


def kw(*words):
    return {l: ", ".join([w[l] for w in words] + [TUBE_KW[l]]) for l in TUBE_KW}


# ---------------------------------------------------------------- the 20 x 20 tubes: envelope (10, 10) r 8.5
ENV = circle(10, 10, 8.5)
LOW = bottom(5, 10, 15, 6.6, 3.2)          # heater leads at 5 and 10, cathode at 15
PINS_LOW = [(5, 0, "D"), (10, 0, "D"), cathode_pin(15, 10, 20)]
LOW_C = ("Heizfaden mit den Anschlüssen unten bei x 5 und 10 mm, die Kathode darüber (ein Strich mit\n"
         "Haken), ihr Anschluss unten bei x 15 mm; direkt geheizt (Kontextmenü) ist der Heizfaden die\n"
         "Kathode, ihr Verbindungspunkt liegt dann auf dem rechten Heizanschluss.")

add(Sym(
    "Diode tube", "diode_tube", 20, 20,
    T("Röhrendiode", "Diode tube", "Válvula diodo", "Valvola diodo", "Tube diode"),
    T("Röhrendiode nach IEC 60617-5: im Kolben die Anode oben, die Kathode mit Heizfaden unten.",
      "Diode tube to IEC 60617-5: in the envelope the anode at the top, the cathode with its heater at the bottom.",
      "Válvula diodo según IEC 60617-5: en la ampolla el ánodo arriba, el cátodo con su filamento abajo.",
      "Valvola diodo secondo IEC 60617-5: nel bulbo l'anodo in alto, il catodo con il filamento in basso.",
      "Tube diode selon la CEI 60617-5 : dans l'ampoule l'anode en haut, la cathode avec son filament en bas."),
    kw(T("Röhrendiode, Gleichrichterröhre", "diode tube, rectifier valve", "diodo de vacío, rectificadora",
         "diodo a vuoto, raddrizzatrice", "diode à vide, valve redresseuse")),
    [(10, 20, "U")] + PINS_LOW,
    [ENV, anode(10, 13, 3, 20), LOW],
    text="right", choices=[CATHODE],
    comment="Röhrendiode (IEC 60617-5, Elektronenröhren): Kolben als Kreis 17 mm, die Anode ein Strich 6 mm bei\n"
            "y 13 mm, Anschluss oben.  " + LOW_C + "  Visios „Diodenröhre“.",
))

add(Sym(
    "Triode", "triode", 20, 20,
    T("Triode", "Triode", "Tríodo", "Triodo", "Triode"),
    T("Triode nach IEC 60617-5: Anode oben, das Gitter gestrichelt mit Anschluss links, die Kathode mit Heizfaden unten.",
      "Triode to IEC 60617-5: anode at the top, the grid dashed with its terminal on the left, the cathode with its heater at the bottom.",
      "Tríodo según IEC 60617-5: ánodo arriba, la rejilla a trazos con su terminal a la izquierda, el cátodo con su filamento abajo.",
      "Triodo secondo IEC 60617-5: anodo in alto, la griglia tratteggiata con il terminale a sinistra, il catodo con il filamento in basso.",
      "Triode selon la CEI 60617-5 : anode en haut, la grille en tirets avec sa borne à gauche, la cathode avec son filament en bas."),
    kw(T("Triode, Gitter, Steuergitter", "triode, grid, control grid", "tríodo, rejilla, rejilla de control",
         "triodo, griglia, griglia di controllo", "triode, grille, grille de commande")),
    [(10, 20, "U"), (0, 10, "L")] + PINS_LOW,
    [ENV, anode(10, 14.5, 3, 20), line((0, 10), (4.6, 10)), dashed(4.6, 15.4, 10), LOW],
    text="right", choices=[CATHODE],
    comment="Triode (IEC 60617-5): Kolben als Kreis 17 mm, die Anode bei y 14,5 mm (Anschluss oben), das Gitter\n"
            "gestrichelt bei y 10 mm mit Anschluss links.  " + LOW_C + "  Visios „Triodenröhre“.",
))

add(Sym(
    "Tetrode", "tetrode", 20, 20,
    T("Tetrode", "Tetrode", "Tetrodo", "Tetrodo", "Tétrode"),
    T("Tetrode nach IEC 60617-5: Anode oben, Schirmgitter (rechts) und Steuergitter (links) gestrichelt, die Kathode mit Heizfaden unten.",
      "Tetrode to IEC 60617-5: anode at the top, screen grid (right) and control grid (left) dashed, the cathode with its heater at the bottom.",
      "Tetrodo según IEC 60617-5: ánodo arriba, rejilla pantalla (derecha) y de control (izquierda) a trazos, el cátodo con su filamento abajo.",
      "Tetrodo secondo IEC 60617-5: anodo in alto, griglia schermo (destra) e di controllo (sinistra) tratteggiate, il catodo con il filamento in basso.",
      "Tétrode selon la CEI 60617-5 : anode en haut, grille écran (droite) et de commande (gauche) en tirets, la cathode avec son filament en bas."),
    kw(T("Tetrode, Schirmgitter, Steuergitter", "tetrode, screen grid, control grid", "tetrodo, rejilla pantalla, rejilla de control",
         "tetrodo, griglia schermo, griglia di controllo", "tétrode, grille écran, grille de commande")),
    [(10, 20, "U"), (0, 10, "L"), (20, 15, "R")] + PINS_LOW,
    [ENV, anode(10, 17.4, 2.4, 20), line((0, 10), (4.6, 10)), dashed(4.6, 15.4, 10),
     dashed(5.2, 14.8, 15), line((14.8, 15), (20, 15)), LOW],
    text="right", choices=[CATHODE],
    comment="Tetrode (IEC 60617-5): Kolben als Kreis 17 mm, die Anode bei y 17,4 mm (Anschluss oben), das\n"
            "Schirmgitter bei y 15 mm mit Anschluss rechts, das Steuergitter bei y 10 mm mit Anschluss links.\n"
            + LOW_C + "  Visios „Tetrodenröhre“.",
))

# ---------------------------------------------------------------- pentode: 30 x 30, envelope (15, 15) r 12
add(Sym(
    "Pentode", "pentode", 30, 30,
    T("Pentode", "Pentode", "Pentodo", "Pentodo", "Pentode"),
    T("Pentode nach IEC 60617-5: Anode oben, Brems-, Schirm- und Steuergitter gestrichelt mit Anschlüssen links, rechts, links, die Kathode mit Heizfaden unten.",
      "Pentode to IEC 60617-5: anode at the top, suppressor, screen and control grid dashed with terminals left, right, left, the cathode with its heater at the bottom.",
      "Pentodo según IEC 60617-5: ánodo arriba, rejillas supresora, pantalla y de control a trazos con terminales izquierda, derecha, izquierda, el cátodo con su filamento abajo.",
      "Pentodo secondo IEC 60617-5: anodo in alto, griglie di soppressione, schermo e controllo tratteggiate con terminali sinistra, destra, sinistra, il catodo con il filamento in basso.",
      "Pentode selon la CEI 60617-5 : anode en haut, grilles d'arrêt, écran et de commande en tirets avec bornes à gauche, droite, gauche, la cathode avec son filament en bas."),
    kw(T("Pentode, Bremsgitter, Schirmgitter, Steuergitter", "pentode, suppressor grid, screen grid, control grid",
         "pentodo, rejilla supresora, rejilla pantalla", "pentodo, griglia di soppressione, griglia schermo",
         "pentode, grille d'arrêt, grille écran")),
    [(15, 30, "U"), (0, 20, "L"), (30, 15, "R"), (0, 10, "L"), (10, 0, "D"), (15, 0, "D"), cathode_pin(20, 15, 30)],
    [circle(15, 15, 12), anode(15, 24, 3, 30),
     line((0, 20), (9.4, 20)), dashed(9.4, 20.6, 20),
     dashed(9.4, 20.6, 15), line((20.6, 15), (30, 15)),
     line((0, 10), (9.4, 10)), dashed(9.4, 20.6, 10),
     bottom(10, 15, 20, 7.0, 3.0)],
    text="right_up", choices=[CATHODE],
    comment="Pentode (IEC 60617-5): Kolben als Kreis 24 mm im Kasten 30 x 30 mm, die Anode bei y 24 mm (Anschluss\n"
            "oben bei x 15), das Bremsgitter bei y 20 mm (links), das Schirmgitter bei y 15 mm (rechts), das\n"
            "Steuergitter bei y 10 mm (links); Heizfaden unten bei x 10 und 15 mm, die Kathode bei y 7 mm mit\n"
            "Anschluss unten bei x 20 mm; direkt geheizt (Kontextmenü) liegt ihr Verbindungspunkt auf dem rechten\n"
            "Heizanschluss.  Visios „Pentodenröhre“.",
))

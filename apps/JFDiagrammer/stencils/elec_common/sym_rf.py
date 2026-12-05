# sym_rf.py -- (JD35) the symbols of "Hochfrequenz und Wellenleiter" (stencils/elec_rf, SH-073) for
# make_electrical.py, first part (probe sheet): the circulator after IEC 60617-10 in its DIN EN form
# (F14), drawn anew; no IEEE 315 forms.  Coordinates in mm inside the box (x right, y up); boxes
# multiples of 10 mm, terminals on the 5 mm grid.

import math

from make_electrical import T, Sym, Choice, line, circle, path, arrowhead

SYMBOLS = []
CAT = "Electrical;RF"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def r3(v):
    return round(v, 3)


def pt(cx, cy, r, deg):
    a = math.radians(deg)
    return (r3(cx + r * math.cos(a)), r3(cy + r * math.sin(a)))


# ---------------------------------------------------------------- circulator (10-xx, ferrite devices)
# three ports: left, right and bottom; the arc arrow inside turns clockwise (port 1 -> 2 -> 3)
arc_r = 3.6
a0, a1 = 200, -60
circ = [circle(10, 10, 6), line((0, 10), (4, 10)), line((16, 10), (20, 10)), line((10, 0), (10, 4)),
        path([("M",) + pt(10, 10, arc_r, a0), ("A",) + pt(10, 10, arc_r, 70) + pt(10, 10, arc_r, 135),
              ("A",) + pt(10, 10, arc_r, a1) + pt(10, 10, arc_r, 5)]),
        arrowhead(pt(10, 10, arc_r, a1 - 4), pt(10, 10, arc_r, a1 + 30), 1.8, 1.4),
        # (JD35) switchable: a second head at the start, the direction of circulation can be reversed
        arrowhead(pt(10, 10, arc_r, a0 + 4), pt(10, 10, arc_r, a0 - 30), 1.8, 1.4, show="User.Switchable=1")]
add(Sym(
    "Circulator", "circulator", 20, 20,
    T("Zirkulator", "Circulator", "Circulador", "Circolatore", "Circulateur"),
    T("Zirkulator nach IEC 60617-10: ein Kreis mit drei Toren und dem gebogenen Pfeil der Umlaufrichtung.",
      "Circulator to IEC 60617-10: a circle with three ports and the curved arrow of the direction of circulation.",
      "Circulador según IEC 60617-10: un círculo con tres puertos y la flecha curva del sentido de circulación.",
      "Circolatore secondo IEC 60617-10: un cerchio con tre porte e la freccia curva del verso di circolazione.",
      "Circulateur selon la CEI 60617-10 : un cercle à trois accès et la flèche courbe du sens de circulation."),
    T("Zirkulator, Ferrit, Hochfrequenz, Mikrowelle, Wellenleiter, Tore, IEC 60617-10",
      "circulator, ferrite, radio frequency, microwave, waveguide, ports, IEC 60617-10",
      "circulador, ferrita, alta frecuencia, microondas, guía de onda, puertos, IEC 60617-10",
      "circolatore, ferrite, alta frequenza, microonde, guida d'onda, porte, IEC 60617-10",
      "circulateur, ferrite, haute fréquence, hyperfréquence, guide d'ondes, accès, CEI 60617-10"),
    [(0, 10, "L"), (20, 10, "R"), (10, 0, "D")],
    circ, text="top",
    choices=[Choice("Switchable", T("Umschaltbar", "Switchable", "Conmutable", "Commutabile", "Commutable"),
                    T("Umlaufrichtung umschaltbar (Bogenpfeil mit zwei Spitzen)", "Direction of circulation switchable (curved arrow with two heads)",
                      "Sentido de circulación conmutable (flecha curva con dos puntas)",
                      "Verso di circolazione commutabile (freccia curva a due punte)",
                      "Sens de circulation commutable (flèche courbe à deux pointes)"),
                    None, 0, T("Umschaltbar", "Switchable", "Conmutable", "Commutabile", "Commutable"))],
    comment="Zirkulator (IEC 60617-10, nicht reziproke Bauelemente): Kreis 12 mm, Tore links, rechts und unten, innen\n"
            "der gebogene Pfeil der Umlaufrichtung (im Uhrzeigersinn: links -> rechts -> unten).  (JD35) Umschaltbar\n"
            "(Ja/Nein im Kontextmenü) mit einer zweiten Spitze am Anfang des Bogens.  Visios „Zirkulator fest“ und\n"
            "„Zirkulator umschaltb.“.  Unsicher: die Spitze der umschaltbaren Form (eigene Annahme).",
))

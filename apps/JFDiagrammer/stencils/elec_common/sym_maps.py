# sym_maps.py -- (JD35) the symbols of "Kraftwerke und Stationen" (stencils/elec_maps, SH-066) for
# make_electrical.py, first part (probe sheet): generating station and substation for site and network
# plans after the system of IEC 60617-11 in its DIN EN form (F14), drawn anew.  The inner marks of the
# kinds of station are an own plain drawing (the norm text was not at hand); the probe sheet asks for a
# judgement.  Coordinates in mm inside the box (x right, y up); a connection point in the middle of each
# side.

import math

from make_electrical import T, Sym, Choice, line, rect, circle, path
from sym_trafo import r3

SYMBOLS = []
CAT = "Electrical;Map"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


SIDES = [(5, 0, "D"), (10, 5, "R"), (5, 10, "U"), (0, 5, "L")]
KINDS = [T("Allgemein", "General", "General", "Generale", "Général"),
         T("Wasserkraft", "Hydroelectric", "Hidroeléctrica", "Idroelettrica", "Hydraulique"),
         T("Wärmekraft", "Thermal", "Térmica", "Termoelettrica", "Thermique"),
         T("Kernkraft", "Nuclear", "Nuclear", "Nucleare", "Nucléaire"),
         T("Windkraft", "Wind", "Eólica", "Eolica", "Éolienne"),
         T("Sonnenkraft", "Solar", "Solar", "Solare", "Solaire")]


def wave(x0, x1, y, show):
    w = (x1 - x0) / 4
    segs = [("M", x0, y)]
    for k in range(4):
        a = x0 + k * w
        segs.append(("A", r3(a + w), y, r3(a + w / 2), r3(y + (0.6 if k % 2 == 0 else -0.6))))
    return path(segs, show=show)


plant = [rect(1, 1, 9, 9),
         wave(2.2, 7.8, 6.2, "User.Kind=1"), wave(2.2, 7.8, 3.8, "User.Kind=1"),
         line((1, 5), (9, 5), show="User.Kind=2"),
         circle(5, 5, 2.4, kind="line", show="User.Kind=3"), circle(5, 5, 0.6, kind="ink", show="User.Kind=3")]
for deg in (90, 210, 330):
    a = math.radians(deg)
    plant.append(line((5, 5), (r3(5 + 3.2 * math.cos(a)), r3(5 + 3.2 * math.sin(a))), show="User.Kind=4"))
plant.append(circle(5, 5, 1.6, kind="line", show="User.Kind=5"))
for deg in range(0, 360, 45):
    a = math.radians(deg)
    plant.append(line((r3(5 + 2.2 * math.cos(a)), r3(5 + 2.2 * math.sin(a))), (r3(5 + 3.4 * math.cos(a)), r3(5 + 3.4 * math.sin(a))), show="User.Kind=5"))

add(Sym(
    "Generating station", "generating_station", 10, 10,
    T("Kraftwerk", "Generating station", "Central eléctrica", "Centrale elettrica", "Centrale électrique"),
    T("Kraftwerk für Lage- und Netzpläne nach IEC 60617-11: ein Quadrat, innen das Kennzeichen der Energieart.",
      "Generating station for site and network plans to IEC 60617-11: a square, inside the mark of the kind of energy.",
      "Central eléctrica para planos de situación y de red según IEC 60617-11: un cuadrado con la marca del tipo de energía.",
      "Centrale elettrica per planimetrie e schemi di rete secondo IEC 60617-11: un quadrato con il segno del tipo di energia.",
      "Centrale électrique pour plans de situation et de réseau selon la CEI 60617-11 : un carré avec la marque du type d'énergie."),
    T("Kraftwerk, Wasserkraftwerk, Wärmekraftwerk, Kernkraftwerk, Windkraftwerk, Solarkraftwerk, Netzplan, IEC 60617-11",
      "generating station, power station, power plant, hydroelectric, thermal, nuclear, wind, solar, network plan, IEC 60617-11",
      "central eléctrica, central hidroeléctrica, térmica, nuclear, eólica, solar, plano de red, IEC 60617-11",
      "centrale elettrica, idroelettrica, termoelettrica, nucleare, eolica, solare, schema di rete, IEC 60617-11",
      "centrale électrique, hydraulique, thermique, nucléaire, éolienne, solaire, plan de réseau, CEI 60617-11"),
    SIDES, plant, text="right",
    choices=[Choice("Kind", T("Energieart", "Kind of energy", "Tipo de energía", "Tipo di energia", "Type d'énergie"),
                    T("Allgemein oder die Energieart des Kraftwerks", "General or the kind of energy of the station",
                      "General o el tipo de energía de la central", "Generale o il tipo di energia della centrale",
                      "Général ou le type d'énergie de la centrale"), KINDS)],
    comment="Kraftwerk (IEC 60617-11, Systematik der Kraftwerke in Lageplänen): Quadrat 8 mm, innen das Kennzeichen\n"
            "der Energieart (eigene schlichte Zeichnung: Wellen, Strich, Kreis mit Kern, Rotor, Sonne), Art im\n"
            "Kontextmenü.  Visios Kraftwerke (Wasser-, Wärme-, Kern-, Wind-, Sonnenkraftwerk).",
))

add(Sym(
    "Substation", "substation", 10, 10,
    T("Umspannwerk", "Substation", "Subestación", "Sottostazione", "Poste de transformation"),
    T("Umspannwerk für Lage- und Netzpläne nach IEC 60617-11: ein Kreis, innen das Kennzeichen Transformator.",
      "Substation for site and network plans to IEC 60617-11: a circle, inside the transformer mark.",
      "Subestación para planos de situación y de red según IEC 60617-11: un círculo con la marca de transformador.",
      "Sottostazione per planimetrie e schemi di rete secondo IEC 60617-11: un cerchio con il segno del trasformatore.",
      "Poste de transformation pour plans de situation et de réseau selon la CEI 60617-11 : un cercle avec la marque transformateur."),
    T("Umspannwerk, Umspannstation, Unterwerk, Station, Transformatorstation, Netzplan, IEC 60617-11",
      "substation, transformer station, station, network plan, IEC 60617-11",
      "subestación, estación transformadora, plano de red, IEC 60617-11",
      "sottostazione, cabina di trasformazione, schema di rete, IEC 60617-11",
      "poste de transformation, sous-station, plan de réseau, CEI 60617-11"),
    SIDES, [circle(5, 5, 4), circle(5, 6.1, 1.6, kind="line"), circle(5, 3.9, 1.6, kind="line")], text="right",
    comment="Umspannwerk (IEC 60617-11, Systematik der Stationen): Kreis 8 mm mit dem Kennzeichen Transformator\n"
            "(zwei Kreise) darin; eigene Zusammensetzung.  Visios „Umspannstation“, „Unterstation“.",
))

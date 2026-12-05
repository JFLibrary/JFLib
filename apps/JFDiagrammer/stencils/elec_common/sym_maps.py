# sym_maps.py -- (JD35) the symbols of "Kraftwerke und Stationen" (stencils/elec_maps, SH-066) for
# make_electrical.py, first part (probe sheet): generating station and substation for site and network
# plans after the system of IEC 60617-11 in its DIN EN form (F14), drawn anew.  The inner marks of the
# kinds of station are an own plain drawing (the norm text was not at hand); the probe sheet asks for a
# judgement.  Coordinates in mm inside the box (x right, y up); a connection point in the middle of each
# side.  (JD35, second part) more kinds of generating station (kinds 6-13: hydro sub-kinds, coal, oil and
# gas, geothermal, MHD, combined heat and power) and kinds of substation (general, switching station,
# rectifier station); the radio and telecommunication stations are in sym_maps2.py.

import math

from make_electrical import T, Sym, Choice, line, rect, circle, path, ink, arrow
from strokes import text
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
         T("Sonnenkraft", "Solar", "Solar", "Solare", "Solaire"),
         # (JD35, second part) appended, so the probe sheet's rows Kind1-Kind5 keep their meaning
         T("Laufwasserkraft", "Run-of-river hydro", "Hidroeléctrica de pasada", "Idroelettrica ad acqua fluente", "Hydraulique au fil de l'eau"),
         T("Speicherkraft", "Storage hydro", "Hidroeléctrica de embalse", "Idroelettrica a serbatoio", "Hydraulique à réservoir"),
         T("Pumpspeicherkraft", "Pumped storage", "Bombeo", "Pompaggio", "Pompage-turbinage"),
         T("Kohle", "Coal", "Carbón", "Carbone", "Charbon"),
         T("Öl oder Gas", "Oil or gas", "Fuel o gas", "Olio o gas", "Fioul ou gaz"),
         T("Erdwärme", "Geothermal", "Geotérmica", "Geotermica", "Géothermique"),
         T("Plasma (MHD)", "Plasma (MHD)", "Plasma (MHD)", "Plasma (MHD)", "Plasma (MHD)"),
         T("Kraft-Wärme-Kopplung", "Combined heat and power", "Cogeneración", "Cogenerazione", "Cogénération")]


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
# (JD35, second part) the further kinds, own plain marks like the probe's
plant += [wave(2.2, 7.8, 6.4, "User.Kind=6")] + arrow((2.6, 3.4), (7.6, 3.4), 1.6, 1.3, show="User.Kind=6")      # flowing water
plant += [line((2.3, 6.8), (2.3, 2.2), (7.7, 2.2), (7.7, 6.8), show="User.Kind=7"), wave(2.3, 7.7, 4.9, "User.Kind=7")]  # reservoir
plant += [wave(2.2, 7.8, 6.6, "User.Kind=8")] + arrow((3.8, 2.2), (3.8, 5.0), 1.5, 1.3, show="User.Kind=8") \
    + arrow((6.2, 5.0), (6.2, 2.2), 1.5, 1.3, show="User.Kind=8")                                             # pumping both ways
plant += [line((1, 5), (9, 5), show="User.Kind=9"), ink((3.5, 2.2), (6.5, 2.2), (6.5, 3.8), (3.5, 3.8), show="User.Kind=9")]  # coal
plant += [line((1, 5), (9, 5), show="User.Kind=10"),
          path([("M", 5, 4.3), ("L", 4.12, 3.25), ("A", 5.88, 3.25, 5, 1.5)], show="User.Kind=10", kind="ink")]  # a drop
plant += [line((2, 3.6), (8, 3.6), show="User.Kind=11")] + [line((x, 3.6), (x - 1.2, 2.2), show="User.Kind=11") for x in (3.6, 5.6, 7.6)] \
    + arrow((5, 3.6), (5, 8), 1.6, 1.3, show="User.Kind=11")                                                 # heat from the earth
plant += text("MHD", 5, 5, 2.2, show="User.Kind=12")
plant += [line((1, 5), (9, 5), show="User.Kind=13")] + arrow((2.6, 7), (7.6, 7), 1.6, 1.3, show="User.Kind=13")  # heat out

add(Sym(
    "Generating station", "generating_station", 10, 10,
    T("Kraftwerk", "Generating station", "Central eléctrica", "Centrale elettrica", "Centrale électrique"),
    T("Kraftwerk für Lage- und Netzpläne nach IEC 60617-11: ein Quadrat, innen das Kennzeichen der Energieart.",
      "Generating station for site and network plans to IEC 60617-11: a square, inside the mark of the kind of energy.",
      "Central eléctrica para planos de situación y de red según IEC 60617-11: un cuadrado con la marca del tipo de energía.",
      "Centrale elettrica per planimetrie e schemi di rete secondo IEC 60617-11: un quadrato con il segno del tipo di energia.",
      "Centrale électrique pour plans de situation et de réseau selon la CEI 60617-11 : un carré avec la marque du type d'énergie."),
    T("Kraftwerk, Wasserkraftwerk, Wärmekraftwerk, Kernkraftwerk, Windkraftwerk, Heizkraftwerk, Netzplan, IEC 60617-11",
      "power station, hydroelectric, thermal, nuclear, wind, solar, combined heat and power, IEC 60617-11",
      "central eléctrica, hidroeléctrica, térmica, nuclear, eólica, cogeneración, plano de red, IEC 60617-11",
      "centrale elettrica, idroelettrica, termoelettrica, nucleare, eolica, cogenerazione, schema di rete, IEC 60617-11",
      "centrale électrique, hydraulique, thermique, nucléaire, éolienne, cogénération, plan de réseau, CEI 60617-11"),
    SIDES, plant, text="right",
    choices=[Choice("Kind", T("Energieart", "Kind of energy", "Tipo de energía", "Tipo di energia", "Type d'énergie"),
                    T("Allgemein oder die Energieart des Kraftwerks", "General or the kind of energy of the station",
                      "General o el tipo de energía de la central", "Generale o il tipo di energia della centrale",
                      "Général ou le type d'énergie de la centrale"), KINDS)],
    comment="Kraftwerk (IEC 60617-11, Systematik der Kraftwerke in Lageplänen): Quadrat 8 mm, innen das Kennzeichen\n"
            "der Energieart (eigene schlichte Zeichnung: Wellen, Strich, Kreis mit Kern, Rotor, Sonne), Art im\n"
            "Kontextmenü.  Dazu (JD35, zweiter Teil): Laufwasser (Welle, Pfeil), Speicher (Becken mit Welle),\n"
            "Pumpspeicher (Welle, Pfeile auf und ab), Kohle (Strich, voller Block), Öl oder Gas (Strich, Tropfen),\n"
            "Erdwärme (Erde, Pfeil nach oben), Plasma (MHD als Strichschrift), Kraft-Wärme-Kopplung (Strich, Pfeil\n"
            "hinaus).  Ein Master für Visios Kraftwerk, Wasserkraftwerk 1-4, Wärme-, Kohle-, Öl-/Gas-, Kern-,\n"
            "Erdwärme-, Sonnen-, Wind-, Heiz- und Plasmakraftwerk (MHD).  Unsicher: alle Innenkennzeichen (eigene\n"
            "Zeichnung); IEC 60617-11 unterscheidet „geplant“ und „in Betrieb“ (ausgefüllt), das ist hier nicht\n"
            "gezeichnet.",
))

STATION_KINDS = [T("Umspannwerk", "Transformer substation", "Subestación transformadora", "Sottostazione di trasformazione",
                   "Poste de transformation"),
                 T("Station allgemein (Unterwerk)", "Station, general", "Estación en general", "Stazione generica", "Poste en général"),
                 T("Schaltanlage", "Switching station", "Estación de maniobra", "Stazione di smistamento", "Poste de sectionnement"),
                 T("Gleichrichterwerk", "Rectifier station", "Estación rectificadora", "Stazione di conversione", "Poste de conversion")]
station = [circle(5, 5, 4),
           circle(5, 6.1, 1.6, kind="line", show="User.Kind=0"), circle(5, 3.9, 1.6, kind="line", show="User.Kind=0"),
           line((1, 5), (3.6, 5), (6.7, 6.8), show="User.Kind=2"), line((6.4, 5), (9, 5), show="User.Kind=2"),
           line((2.3, 2.3), (7.7, 7.7), show="User.Kind=3"), line((5.4, 3.5), (7.6, 3.5), show="User.Kind=3")]
station += text("~", 3.5, 6.3, 3.2, show="User.Kind=3")

add(Sym(
    "Substation", "substation", 10, 10,
    T("Umspannwerk", "Substation", "Subestación", "Sottostazione", "Poste de transformation"),
    T("Umspannwerk für Lage- und Netzpläne nach IEC 60617-11: ein Kreis, innen das Kennzeichen Transformator.",
      "Substation for site and network plans to IEC 60617-11: a circle, inside the transformer mark.",
      "Subestación para planos de situación y de red según IEC 60617-11: un círculo con la marca de transformador.",
      "Sottostazione per planimetrie e schemi di rete secondo IEC 60617-11: un cerchio con il segno del trasformatore.",
      "Poste de transformation pour plans de situation et de réseau selon la CEI 60617-11 : un cercle avec la marque transformateur."),
    T("Umspannwerk, Unterwerk, Station, Schaltanlage, Gleichrichterwerk, Umrichterstation, Netzplan, IEC 60617-11",
      "substation, transformer station, switching station, rectifier station, converter station, network plan, IEC 60617-11",
      "subestación, estación transformadora, estación de maniobra, rectificadora, plano de red, IEC 60617-11",
      "sottostazione, cabina di trasformazione, stazione di smistamento, conversione, schema di rete, IEC 60617-11",
      "poste de transformation, sous-station, poste de sectionnement, poste de conversion, plan de réseau, CEI 60617-11"),
    SIDES, station, text="right",
    choices=[Choice("Kind", T("Art", "Kind", "Tipo", "Tipo", "Type"),
                    T("Umspannwerk, Station allgemein (Unterwerk), Schaltanlage oder Gleichrichterwerk",
                      "Transformer substation, station in general, switching station or rectifier station",
                      "Subestación transformadora, estación en general, estación de maniobra o rectificadora",
                      "Sottostazione di trasformazione, stazione generica, stazione di smistamento o di conversione",
                      "Poste de transformation, poste en général, poste de sectionnement ou de conversion"),
                    STATION_KINDS)],
    comment="Umspannwerk (IEC 60617-11, Systematik der Stationen): Kreis 8 mm mit dem Kennzeichen Transformator\n"
            "(zwei Kreise) darin; eigene Zusammensetzung.  Art im Kontextmenü (JD35, zweiter Teil): Station allgemein\n"
            "(leerer Kreis), Schaltanlage (ein Trennschalter quer durch den Kreis), Gleichrichterwerk (das\n"
            "Umrichterkennzeichen aus IEC 60617-6: Diagonale, ~ oben links, Gleichstromstrich unten rechts).  Ein\n"
            "Master für Visios „Umspannstation“, „Unterstation“, „Schaltstation“ und „Gleichrichterwerk“.  Unsicher:\n"
            "die Innenkennzeichen (eigene Zusammensetzung).",
))

# sym_rot.py -- (JD35) the symbols of "Maschinen und mechanische Funktionen" (stencils/elec_rotating,
# SH-067) for make_electrical.py, first part (probe sheet): the rotating machine after IEC 60617-6 in its
# DIN EN form (F14), drawn anew.  Coordinates in mm inside the box (x right, y up); boxes multiples of
# 10 mm, terminals on the 5 mm grid.

import math

from make_electrical import T, Sym, Choice, line, circle
from strokes import text

SYMBOLS = []
CAT = "Electrical;Machine"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


# ---------------------------------------------------------------- machine (06-04-01)
R = 7.0
CY = 9.0


def on_circle(x):
    """the height of the circle's top at x"""
    return round(CY + math.sqrt(R * R - (x - 10) ** 2), 3)


KIND = Choice("Kind", T("Art", "Kind", "Tipo", "Tipo", "Type"),
              T("Motor oder Generator", "Motor or generator", "Motor o generador", "Motore o generatore", "Moteur ou générateur"),
              [T("Motor", "Motor", "Motor", "Motore", "Moteur"), T("Generator", "Generator", "Generador", "Generatore", "Générateur")])
CURRENT = Choice("Current", T("Stromart", "Current", "Corriente", "Corrente", "Courant"),
                 T("Gleichstrom, Wechselstrom oder Drehstrom", "Direct, alternating or three-phase current",
                   "Corriente continua, alterna o trifásica", "Corrente continua, alternata o trifase", "Courant continu, alternatif ou triphasé"),
                 [T("Gleichstrom", "Direct current", "Continua", "Continua", "Continu"),
                  T("Wechselstrom", "Alternating current", "Alterna", "Alternata", "Alternatif"),
                  T("Drehstrom", "Three-phase", "Trifásica", "Trifase", "Triphasé")], 2)
SINGLE = Choice("Single", T("Einpolig", "Single-line", "Unifilar", "Unifilare", "Unifilaire"),
                T("Einpolige Darstellung: ein Anschluss auch bei Drehstrom", "Single-line representation: one terminal also for three-phase",
                  "Representación unifilar: un borne también en trifásica", "Rappresentazione unifilare: un morsetto anche in trifase",
                  "Représentation unifilaire : une borne aussi en triphasé"),
                None, 0, T("Einpolig", "Single-line", "Unifilar", "Unifilare", "Unifilaire"))
THREE = "AND(User.Current=2,User.Single=0)"
draw = [circle(10, CY, R), line((10, 20), (10, on_circle(10))),
        line((5, 20), (5, on_circle(5)), show=THREE), line((15, 20), (15, on_circle(15)), show=THREE),
        text("M", 10, 11, 4, show="User.Kind=0"), text("G", 10, 11, 4, show="User.Kind=1"),
        line((7.6, 6), (12.4, 6), show="User.Current=0"),
        text("~", 10, 6, 3, show="User.Current=1"), text("3~", 10, 6, 3, show="User.Current=2")]
add(Sym(
    "Machine", "machine", 20, 20,
    T("Maschine (Motor, Generator)", "Machine (motor, generator)", "Máquina (motor, generador)", "Macchina (motore, generatore)",
      "Machine (moteur, générateur)"),
    T("Drehende Maschine nach IEC 60617-6: ein Kreis mit M (Motor) oder G (Generator) und der Stromart; drehstrom mit drei Anschlüssen.",
      "Rotating machine to IEC 60617-6: a circle with M (motor) or G (generator) and the kind of current; three-phase with three terminals.",
      "Máquina rotativa según IEC 60617-6: un círculo con M (motor) o G (generador) y el tipo de corriente; trifásica con tres bornes.",
      "Macchina rotante secondo IEC 60617-6: un cerchio con M (motore) o G (generatore) e il tipo di corrente; trifase con tre morsetti.",
      "Machine tournante selon la CEI 60617-6 : un cercle avec M (moteur) ou G (générateur) et la nature du courant ; triphasée avec trois bornes."),
    T("Motor, Generator, Maschine, rotierende Maschine, Drehstrommotor, Gleichstrommotor, M, G, IEC 60617-6",
      "motor, generator, machine, rotating machine, three-phase motor, DC motor, M, G, IEC 60617-6",
      "motor, generador, máquina rotativa, motor trifásico, motor de continua, M, G, IEC 60617-6",
      "motore, generatore, macchina rotante, motore trifase, motore in continua, M, G, IEC 60617-6",
      "moteur, générateur, machine tournante, moteur triphasé, moteur à courant continu, M, G, CEI 60617-6"),
    # U and W move to the middle terminal when there is only one
    [("raw", f"IF({THREE},Width*0.25,Width*0.5)", "Height", "0", "-1"), (10, 20, "U"),
     ("raw", f"IF({THREE},Width*0.75,Width*0.5)", "Height", "0", "-1")],
    draw, text="right", choices=[KIND, CURRENT, SINGLE],
    comment="Drehende Maschine (IEC 60617-6, Grundsymbol mit Kennbuchstabe): Kreis 14 mm mit M oder G und darunter\n"
            "der Stromart (Strich = Gleichstrom, ~, 3~); Anschlüsse oben, bei Drehstrom drei (U, V, W bei x 5, 10,\n"
            "15 mm), sonst und in einpoliger Darstellung (Kontextmenü) der mittlere, die äußeren Punkte liegen\n"
            "dann auf ihm.  Art und Stromart im Kontextmenü, voreingestellt Motor 3~.  Visios\n"
            "„Rotierende Maschine“.",
))

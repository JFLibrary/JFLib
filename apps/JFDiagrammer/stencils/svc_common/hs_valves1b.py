# hs_valves1b.py -- (JD44) the masters of "Rohre und Ventile – Ventile 1" (stencils/piping_valves1, SH-203)
# for make_services.py, second part: the rest of Visio's list.  The valves of SH-091 (JD38's pid_valves,
# ISO 10628-2) are shared with the same drawing under a NameU of their own; new: the valve with screwed
# ends after DIN 2429-2.  They sit in the pipe they are dropped on.

from make_pid import T, Sym, line, body
from pv_parts import shared

SYMBOLS = []
CAT = "Building;Valve"


def sh(module, nu, new, file, visio, words="", **kw):
    SYMBOLS.append(shared(module, nu, new, file, CAT, "SH-203", visio, words, **kw))


sh("sym_valves2", "Angle valve", "Building angle valve", "angle_valve", "Eckventile (allgemein oder Ventil im Kontextmenü)",
   words="Eckventile")
sh("sym_valves2", "Float valve", "Building float valve", "float_valve", "Schwimmerventil",
   words="Schwimmerventil")
sh("sym_valves2", "Flanged valve", "Building flanged valve", "flanged_valve", "Flanschventil",
   words="Flanschventil")
sh("sym_valves", "Butterfly valve", "Building butterfly valve", "butterfly_valve", "Drosselventil (die Drosselklappe)",
   words="Drosselventil")
sh("sym_valves2", "Needle valve", "Building needle valve", "needle_valve", "Nadelventile",
   words="Nadelventile")
sh("sym_valves2", "Diaphragm valve", "Building membrane valve", "membrane_valve", "Membranventil",
   words="Membranventil")
sh("sym_valves2", "Plug valve", "Building plug valve", "plug_valve", "Kegelventil, Keilschieber/Zylinder (der Zylinderhahn; den Keilschieber\n"
   "zeichnet der Absperrschieber)",
   words="Kegelventil, Keilschieber/Zylinder")
sh("sym_valves", "Control valve", "Building control valve", "control_valve",
   "Gesteuerte Ventile (Antrieb und Bauart im Kontextmenü; alle Antriebe von Ventile 2 hat pv_actuators)",
   words="Gesteuerte Ventile")
sh("sym_valves2", "Pressure reducing valve", "Building pressure reducing valve", "pressure_reducing_valve", "Reduzierventil",
   words="Reduzierventil")
sh("sym_valves", "Three-way valve", "Building three-way valve", "three_way_valve",
   "Mischventil (Bauart allgemein), 3-Wege-Kegelventil (Bauart Hahn, im Kontextmenü)",
   words="Mischventil, 3-Wege-Kegelventil")
sh("sym_valves2", "Four-way valve", "Building four-way valve", "four_way_valve", "Wegeventil",
   words="Wegeventil")

# the valve with screwed ends: JD38's straight-through form in the middle of 20 mm, at each end the screwed
# joint (two short strokes close together, as JD38's pipe joint "Schraubverbindung")
SYMBOLS.append(Sym(
    "Building screwed valve", "screwed_valve", 20, 10,
    T("Schraubventil", "Screwed valve", "Válvula roscada", "Valvola filettata", "Robinet taraudé"),
    T("Durchgangsventil mit Schraubanschlüssen nach DIN 2429-2: die Durchgangsform zwischen zwei Schraubverbindungen; setzt sich in die Leitung.",
      "Straight-through valve with screwed ends to DIN 2429-2: the straight-through form between two screwed joints; sits in the pipe.",
      "Válvula de paso recto con extremos roscados según DIN 2429-2: la forma de paso recto entre dos uniones roscadas; se inserta en la tubería.",
      "Valvola a passaggio diritto con estremità filettate secondo DIN 2429-2: la forma a passaggio diritto tra due giunzioni filettate; si inserisce nella tubazione.",
      "Robinet droit à extrémités taraudées selon DIN 2429-2 : la forme droite entre deux raccords vissés ; s'insère dans la tuyauterie."),
    T("Schraubventil, Gewindeventil, Schraubanschluss, Gewinde, Absperrventil, DIN 2429", "screwed valve, threaded valve, screwed ends, threaded",
      "válvula roscada, extremos roscados", "valvola filettata, estremità filettate", "robinet taraudé, extrémités filetées"),
    [(0, 5, "L"), (20, 5, "R")],
    [body((5, 2.5), (10, 5), (5, 7.5)), body((15, 2.5), (10, 5), (15, 7.5)), line((0, 5), (5, 5)), line((15, 5), (20, 5)),
     line((2.4, 3), (2.4, 7)), line((3.6, 3), (3.6, 7)), line((16.4, 3), (16.4, 7)), line((17.6, 3), (17.6, 7))],
    text="top", kind="inline", categories=CAT,
    comment="Schraubventil (SH-203, Visio: Schraubventil; DIN 2429-2, Deutung): JD38s Durchgangsform 10 x 5 mm in der Mitte\n"
            "eines Kastens 20 x 10 mm, an beiden Seiten die Schraubverbindung wie in JD38s Rohrverbindung (zwei Striche 4 mm,\n"
            "1,2 mm Abstand), die Leitung bis an den Rand.  Wie JD38s Flanschventil mit Flanschen.",
))

# hs_valves1.py -- (JD44) the masters of "Rohre und Ventile – Ventile 1" (stencils/piping_valves1, SH-203)
# for make_services.py, first part (probe sheet).  Visio's list repeats the valves of SH-091 (JD38's
# pid_valves, ISO 10628-2): shared with the same drawing under a NameU of their own.  They sit in the
# pipe they are dropped on.  The rest of Visio's list is in hs_valves1b.py.

from make_pid import T
from pv_parts import shared

SYMBOLS = []
CAT = "Building;Valve"


def sh(module, nu, new, file, visio, words="", **kw):
    SYMBOLS.append(shared(module, nu, new, file, CAT, "SH-203", visio, words, **kw))


sh("sym_valves", "Valve", "Building valve", "valve", "Reihen-Ventil (Durchgangsventil allgemein)",
   names=T("Durchgangsventil", "In-line valve", "Válvula en línea", "Valvola in linea", "Robinet droit"),
   words="Reihen-Ventil")
sh("sym_valves", "Gate valve", "Building gate valve", "gate_valve", "Schieberventil, Keilschieber/Zylinder (der Keilschieber)",
   words="Schieberventil, Keilschieber")
sh("sym_valves", "Globe valve", "Building globe valve", "globe_valve", "Kugelventile (Globe valve, das Absperrventil)",
   words="Kugelventile")
sh("sym_valves", "Ball valve", "Building ball valve", "ball_valve", "Kugelhähne",
   words="Kugelhähne")
sh("sym_valves", "Check valve", "Building check valve", "check_valve", "Rückschlagventil",
   words="Rückschlagventil")
sh("sym_valves", "Safety valve", "Building safety valve", "safety_valve",
   "Druck (Eckventil) = Eckform, Überdruckventil = Durchgangsform (Form im Kontextmenü)",
   words="Überdruckventil, Druck (Eckventil)")

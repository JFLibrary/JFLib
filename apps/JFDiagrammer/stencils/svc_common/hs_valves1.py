# hs_valves1.py -- (JD44) the masters of "Rohre und Ventile – Ventile 1" (stencils/piping_valves1, SH-203)
# for make_services.py, first part (probe sheet).  Visio's list repeats the valves of SH-091 (JD38's
# pid_valves, ISO 10628-2): shared with the same drawing under a NameU of their own.  They sit in the
# pipe they are dropped on.

from make_pid import T
from make_services import share

SYMBOLS = []
CAT = "Building;Valve"

SYMBOLS.append(share("sym_valves", "Valve", "Building valve", file="valve", categories=CAT,
                     names=T("Durchgangsventil", "In-line valve", "Válvula en línea", "Valvola in linea", "Robinet droit")))
SYMBOLS.append(share("sym_valves", "Gate valve", "Building gate valve", file="gate_valve", categories=CAT))
SYMBOLS.append(share("sym_valves", "Globe valve", "Building globe valve", file="globe_valve", categories=CAT))
SYMBOLS.append(share("sym_valves", "Ball valve", "Building ball valve", file="ball_valve", categories=CAT))
SYMBOLS.append(share("sym_valves", "Check valve", "Building check valve", file="check_valve", categories=CAT))
SYMBOLS.append(share("sym_valves", "Safety valve", "Building safety valve", file="safety_valve", categories=CAT))

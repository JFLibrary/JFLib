# hs_valves2.py -- (JD44) the masters of "Rohre und Ventile – Ventile 2" (stencils/piping_valves2, SH-204)
# for make_services.py, first part (probe sheet): valve bodies with their actuators after ISO 10628 and
# ISA 5.1.  JD38's control valve (body and actuator in the context menu) is shared; each master is
# dropped with the actuator Visio has as its own master.  They sit in the pipe they are dropped on.

from make_pid import T
from make_services import share

SYMBOLS = []
CAT = "Building;Valve"


def preset(nameu, file, names, actuator):
    SYMBOLS.append(share("sym_valves", "Control valve", nameu, file=file, categories=CAT, defaults={"Actuator": actuator}, names=names))


preset("Building manual valve", "manual_valve", T("Handbetätigte Absperrung", "Manual isolation valve", "Válvula manual", "Valvola manuale",
                                                  "Robinet manuel"), 4)
preset("Building motor valve", "motor_valve", T("Ventil mit Elektroantrieb", "Electric actuated valve", "Válvula con actuador eléctrico",
                                                "Valvola con attuatore elettrico", "Vanne à actionneur électrique"), 1)
preset("Building solenoid valve", "solenoid_valve", T("Magnetventil", "Solenoid valve", "Electroválvula", "Elettrovalvola", "Électrovanne"), 2)
preset("Building diaphragm valve", "diaphragm_actuated_valve", T("Ventil mit Membranantrieb", "Diaphragm actuated valve",
                                                                 "Válvula con actuador de membrana", "Valvola con attuatore a membrana",
                                                                 "Vanne à actionneur à membrane"), 0)

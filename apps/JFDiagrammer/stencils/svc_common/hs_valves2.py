# hs_valves2.py -- (JD44) the masters of "Rohre und Ventile – Ventile 2" (stencils/piping_valves2, SH-204)
# for make_services.py, first part (probe sheet): valve bodies with their actuators after ISO 10628-2 and
# ISA 5.1.  Every master is the valve with actuator of pv_actuators.py (JD38's body and its five
# actuators, the others drawn there), dropped with the actuator Visio has as its own master; the
# actuator, the body and the arrow "adjustable" are variants in the context menu.  They sit in the
# pipe they are dropped on.  The rest of Visio's list is in hs_valves2b.py.

from make_pid import T
import pv_actuators as A

SYMBOLS = []

SYMBOLS.append(A.actuated(
    "Building manual valve", "manual_valve",
    T("Handbetätigte Absperrung", "Manual isolation valve", "Válvula de aislamiento manual", "Valvola di intercettazione manuale",
      "Robinet d'isolement manuel"),
    T("Absperrventil mit Handantrieb nach ISO 10628-2: über der Armatur der T-Griff.",
      "Isolation valve with manual actuator to ISO 10628-2: the T handle above the valve.",
      "Válvula de aislamiento con accionamiento manual según ISO 10628-2: la manija en T sobre la válvula.",
      "Valvola di intercettazione con comando manuale secondo ISO 10628-2: la maniglia a T sopra la valvola.",
      "Robinet d'isolement à commande manuelle selon l'ISO 10628-2 : la poignée en T au-dessus du robinet."),
    T("Handbetätigt, Absperrung, Handrad, Manuelle Isolierung, Absperrventil", "manual, isolation valve, handwheel, hand operated",
      "manual, aislamiento, volante", "manuale, intercettazione, volantino", "manuel, isolement, volant"),
    A.MANUAL,
    "Handbetätigte Absperrung (SH-204, Visio: Manuelle Isolierung): Antrieb Hand (T-Griff).",
))
SYMBOLS.append(A.actuated(
    "Building motor valve", "motor_valve",
    T("Ventil mit Motorantrieb", "Motor operated valve", "Válvula motorizada", "Valvola motorizzata", "Vanne motorisée"),
    T("Ventil mit Elektromotor-Antrieb nach ISA 5.1: über der Armatur der Kreis mit M.",
      "Valve with an electric motor actuator to ISA 5.1: the circle with M above the valve.",
      "Válvula con accionamiento por motor eléctrico según ISA 5.1: el círculo con M sobre la válvula.",
      "Valvola con attuatore a motore elettrico secondo ISA 5.1: il cerchio con M sopra la valvola.",
      "Vanne à actionneur à moteur électrique selon l'ISA 5.1 : le cercle avec M au-dessus de la vanne."),
    T("Motorventil, Motorantrieb, Motorelement, Stellmotor, Elektromotor, M", "motor operated valve, motor actuator, MOV, electric motor, M",
      "válvula motorizada, motor eléctrico, M", "valvola motorizzata, motore elettrico, M", "vanne motorisée, moteur électrique, M"),
    A.MOTOR,
    "Ventil mit Motorantrieb (SH-204, Visio: Motorelement): Antrieb Elektromotor (Kreis mit M, JD38).",
))
SYMBOLS.append(A.actuated(
    "Building solenoid valve", "solenoid_valve",
    T("Magnetventil", "Solenoid valve", "Electroválvula", "Elettrovalvola", "Électrovanne"),
    T("Magnetventil nach ISA 5.1: über der Armatur der Kasten mit S.",
      "Solenoid valve to ISA 5.1: the box with S above the valve.",
      "Electroválvula según ISA 5.1: el recuadro con S sobre la válvula.",
      "Elettrovalvola secondo ISA 5.1: il riquadro con S sopra la valvola.",
      "Électrovanne selon l'ISA 5.1 : le cadre avec S au-dessus de la vanne."),
    T("Magnetventil, Elektromagnet, Elektromagnetisch, Solenoid, S", "solenoid valve, solenoid, electromagnetic valve, S",
      "electroválvula, solenoide, S", "elettrovalvola, solenoide, S", "électrovanne, solénoïde, S"),
    A.SOLENOID,
    "Magnetventil (SH-204, Visio: Elektromagnetisch): Antrieb Magnet (Kasten mit S, JD38).",
))
SYMBOLS.append(A.actuated(
    "Building diaphragm valve", "diaphragm_actuated_valve",
    T("Ventil mit Membranantrieb", "Diaphragm actuated valve", "Válvula con actuador de membrana", "Valvola con attuatore a membrana",
      "Vanne à actionneur à membrane"),
    T("Ventil mit pneumatischem Membranantrieb nach ISO 10628-2 und ISA 5.1: über der Armatur die Kuppel der Membran.",
      "Valve with a pneumatic diaphragm actuator to ISO 10628-2 and ISA 5.1: the dome of the diaphragm above the valve.",
      "Válvula con actuador neumático de membrana según ISO 10628-2 e ISA 5.1: la cúpula de la membrana sobre la válvula.",
      "Valvola con attuatore pneumatico a membrana secondo ISO 10628-2 e ISA 5.1: la cupola della membrana sopra la valvola.",
      "Vanne à actionneur pneumatique à membrane selon l'ISO 10628-2 et l'ISA 5.1 : le dôme de la membrane au-dessus de la vanne."),
    T("Membranantrieb, Membran, pneumatisch, Stellventil", "diaphragm actuator, diaphragm, pneumatic, control valve",
      "membrana, neumático", "membrana, pneumatico", "membrane, pneumatique"),
    A.DIAPHRAGM,
    "Ventil mit Membranantrieb (SH-204, Visio: Membran): Antrieb Membran (Kuppel, JD38).",
))

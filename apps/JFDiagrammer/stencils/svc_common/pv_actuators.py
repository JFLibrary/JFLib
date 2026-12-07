# pv_actuators.py -- (JD44) a valve body with its actuator for make_services.py ("Rohre und Ventile –
# Ventile 2", SH-204): JD38's straight-through body (sym_valves: bowtie, the body kinds in BODY) with
# the actuators of ISO 10628-2 and ISA 5.1, the actuator a variant in the shape data and the context
# menu.  The first five actuators are JD38's control valve's own (diaphragm, motor, solenoid, piston,
# manual; the same items, imported), the others are drawn here in the same measures: box 10 x 20 mm,
# the body in the lower half (points 1 and 2 on the pipe at 5 mm), the spindle up the middle, the
# actuator above it up to the top edge; connection point 3 on top of the actuator, where a signal
# line glues (on the weight, the float, the lever or the link where those stand off the middle; on
# the body's middle without an actuator).  A second variant marks the valve as adjustable (the
# arrow through the body).  Not a generator itself: hs_valves2*.py call actuated().

import copy
import math

from make_pid import T, Sym, Choice, line, body, circle, rect, letters, dashed, arrow, flat
import sym_valves as V

# the actuators: JD38's five first (their index is the same as in JD38's control valve), then ours
NAMES = [
    *V.ACT.options,                                                                                       # 0-4
    T("Feder", "Spring", "Muelle", "Molla", "Ressort"),                                                  # 5
    T("Gewicht mit Hebel", "Lever and weight", "Contrapeso con palanca", "Leva con peso", "Levier à contrepoids"),  # 6
    T("Lastgewicht", "Dead weight", "Peso muerto", "Peso diretto", "Poids mort"),                       # 7
    T("Schwimmer", "Float", "Flotador", "Galleggiante", "Flotteur"),                                    # 8
    T("Kettenrad", "Chain wheel", "Rueda de cadena", "Volantino a catena", "Volant à chaîne"),            # 9
    T("Getriebe mit Handrad", "Gear and handwheel", "Reductor con volante", "Riduttore con volantino", "Réducteur à volant"),  # 10
    T("Elektrisch", "Electric", "Eléctrico", "Elettrico", "Électrique"),                                # 11
    T("Fernbetätigt", "Remote", "Remoto", "Comando a distanza", "Télécommandé"),                        # 12
    T("Schnellschlusshebel", "Quick-acting lever", "Palanca de cierre rápido", "Leva a chiusura rapida", "Levier à fermeture rapide"),  # 13
    T("Gestänge", "Linkage", "Varillaje", "Leveraggio", "Tringlerie"),                                  # 14
    T("Ohne", "None", "Ninguno", "Nessuno", "Aucun"),                                                   # 15
]
DIAPHRAGM, MOTOR, SOLENOID, PISTON, MANUAL, SPRING, WEIGHT, LOAD, FLOAT, CHAIN, GEAR, ELECTRIC, REMOTE, QUICK, LINKAGE, NONE = range(16)

ACT_LABEL = V.ACT.label
ACT_PROMPT = T("Der Antrieb über dem Ventil (ISO 10628-2, ISA 5.1)", "The actuator above the valve (ISO 10628-2, ISA 5.1)",
               "El accionamiento sobre la válvula (ISO 10628-2, ISA 5.1)", "L'attuatore sopra la valvola (ISO 10628-2, ISA 5.1)",
               "L'actionneur au-dessus de la vanne (ISO 10628-2, ISA 5.1)")

ADJ = Choice(
    "Adjustable", T("Einstellbar", "Adjustable", "Regulable", "Regolabile", "Réglable"),
    T("Der Pfeil schräg durch den Körper: das Ventil ist einstellbar (Regel- oder Regulierventil)",
      "The arrow across the body: the valve is adjustable (control or regulating valve)",
      "La flecha oblicua sobre el cuerpo: la válvula es regulable (válvula de regulación)",
      "La freccia obliqua sul corpo: la valvola è regolabile (valvola di regolazione)",
      "La flèche oblique sur le corps : la vanne est réglable (vanne de réglage)"),
    None, 0,
    menu=T("Einstellbar (Pfeil)", "Adjustable (arrow)", "Regulable (flecha)", "Regolabile (freccia)", "Réglable (flèche)"),
)


def on(k):
    return f"User.Actuator={k}"


def _jd38_items():
    """JD38's control valve's actuators 0-4 and body kinds, without its spindle up to 15 mm (ours below
    is drawn per actuator); its manual actuator keeps its own spindle up to the T"""
    return [copy.copy(i) for i in flat(V.act) if i.show != "User.Actuator<>4"]


def _actuators():
    d = []
    # the spindle up to the actuator's foot (15 mm) for the boxes and the dome of JD38 and ours
    for k in (DIAPHRAGM, MOTOR, SOLENOID, PISTON, CHAIN, GEAR, ELECTRIC, REMOTE, QUICK, FLOAT):
        d.append(line((5, 5), (5, 15), show=on(k)))
    # 5 spring: a zigzag on the spindle up to the top edge (as the safety valve's spring)
    d += [line((5, 5), (5, 14), (7, 14.75), (3, 16.25), (7, 17.75), (3, 19.25), (5, 20), show=on(SPRING))]
    # 6 lever with a weight: the lever on the spindle's head turns on a bearing at its left end, the weight
    # a solid ball on its right end
    d += [line((5, 5), (5, 15), show=on(WEIGHT)), line((1.5, 15), (9.5, 15), show=on(WEIGHT)),
          body((0.5, 13.5), (2.5, 13.5), (1.5, 15), show=on(WEIGHT)), circle(7.5, 17, 2, kind="ink", show=on(WEIGHT))]
    # 7 dead weight: a solid block on the spindle
    d += [line((5, 5), (5, 16), show=on(LOAD)), rect(3, 16, 7, 20, kind="ink", show=on(LOAD))]
    # 8 float: the lever 45 degrees up to the right, the float a circle at its end (as JD38's float valve)
    r = 2.0
    fx, fy = 7.5, 20 - r
    d += [line((5, 15), (round(fx - r * math.sqrt(0.5), 4), round(fy - r * math.sqrt(0.5), 4)), show=on(FLOAT)),
          circle(fx, fy, r, show=on(FLOAT))]
    # 9 chain wheel: the wheel with its hub, the chain hanging round it (dashed)
    d += [circle(5, 17.5, 2.5, show=on(CHAIN)), circle(5, 17.5, 0.5, kind="ink", show=on(CHAIN)),
          dashed((2.5, 17.5), (2.5, 10.5), dash=0.9, gap=0.6, show=on(CHAIN)),
          dashed((7.5, 17.5), (7.5, 10.5), dash=0.9, gap=0.6, show=on(CHAIN)),
          dashed((2.5, 10.5), (7.5, 10.5), dash=0.9, gap=0.6, show=on(CHAIN))]
    # 10 gear: the gearbox on the spindle, its handwheel on a shaft to the side
    d += [rect(2.5, 15, 7.5, 20, show=on(GEAR)), line((7.5, 17.5), (9.5, 17.5), show=on(GEAR)),
          line((9.5, 15.5), (9.5, 19.5), show=on(GEAR)), circle(4.25, 17.5, 0.9, kind="line", show=on(GEAR)),
          circle(5.95, 17.5, 0.8, kind="line", show=on(GEAR))]
    # 11 electric: a box with E
    d += [rect(2.5, 15, 7.5, 20, show=on(ELECTRIC)), letters("E", 5, 16.5, 2.0, show=on(ELECTRIC))]
    # 12 remote: a box with the zigzag arrow of a signal sent from afar
    d += [rect(2.5, 15, 7.5, 20, show=on(REMOTE)), line((6.7, 19.3), (4.3, 17.7), (5.7, 17.3), show=on(REMOTE)),
          arrow((5.7, 17.3), (3.3, 15.7), length=1.4, width=1.2, show=on(REMOTE))]
    # 13 quick-acting lever: the lever on a bearing at the spindle's head, 45 degrees up to the corner
    d += [line((5, 15), (10, 20), show=on(QUICK)), circle(5, 15, 0.6, kind="ink", show=on(QUICK)),
          circle(9.3, 19.3, 0.7, kind="ink", show=on(QUICK))]
    # 14 linkage: the rod up to the top edge with its joints as solid dots (ISA 5.1 mechanical link) and a
    # crank to the side
    d += [line((5, 5), (5, 20), show=on(LINKAGE)), line((5, 16.5), (8.5, 16.5), show=on(LINKAGE)),
          circle(5, 13, 0.6, kind="ink", show=on(LINKAGE)), circle(5, 16.5, 0.6, kind="ink", show=on(LINKAGE)),
          circle(8.5, 16.5, 0.6, kind="ink", show=on(LINKAGE))]
    return d


ADJUST = arrow((0.75, 0.75), (9.25, 9.25), length=2.0, width=1.4, show="User.Adjustable=1")

# connection point 3 (on the 5 mm grid in every variant): on top of the actuator in the middle; on the
# spindle's head where the weight's and the float's lever sit on it, at the end of the quick-acting lever
# in the corner, on the body's middle without an actuator
P3_X = f"IF({on(QUICK)},Width,Width*0.5)"
P3_Y = f"IF({on(NONE)},Height*0.25,IF(OR({on(WEIGHT)},{on(FLOAT)}),Height*0.75,Height))"
PINS = V.THROUGH + [("raw", P3_X, P3_Y, "0", "-1")]

CAT = "Building;Valve"

TAIL = T(" Die Wirkungslinie klebt oben am Antrieb; setzt sich in die Leitung.",
         " The signal line glues to the top of the actuator; sits in the pipe.",
         " La línea de señal se pega arriba, en el accionamiento; se inserta en la tubería.",
         " La linea di segnale si incolla in alto, all'attuatore; si inserisce nella tubazione.",
         " La ligne de signal se colle en haut, à l'actionneur ; s'insère dans la tuyauterie.")
KW = T(", Stellventil, Antrieb, Stellantrieb, ISO 10628, ISA 5.1", ", valve, actuator, actuated valve, ISO 10628, ISA 5.1",
       ", válvula, accionamiento, actuador, ISO 10628", ", valvola, attuatore, azionamento, ISO 10628",
       ", vanne, actionneur, servomoteur, ISO 10628")

COMMENT = ("Ventil mit Antrieb (SH-204, JD44; ISO 10628-2, Antriebe nach ISO 10628-2 und ISA 5.1): JD38s Durchgangsform\n"
           "im unteren Teil des Kastens 10 x 20 mm (Punkte 1/2 auf 5 mm), die Spindel in der Mitte, darüber der Antrieb bis\n"
           "an den oberen Rand, Punkt 3 oben am Antrieb (Gewicht und Schwimmer: am Spindelkopf auf 15 mm, wo der Hebel\n"
           "ansetzt; Schnellschlusshebel: in der Ecke; ohne Antrieb: Mitte des Körpers), immer im 5-mm-Raster.\n"
           "Antriebe im Kontextmenü: Membran, Elektromotor, Magnet, Kolben, Hand (JD38s Zeichnung, aus sym_valves), Feder\n"
           "(Zickzack), Gewicht mit Hebel (Lager links, volle Kugel), Lastgewicht (voller Block auf der Spindel), Schwimmer\n"
           "(Kreis am Hebel wie JD38s Schwimmerventil), Kettenrad (Rad mit Nabe, die Kette gestrichelt), Getriebe mit Handrad\n"
           "(Kasten mit zwei Zahnrädern, das Handrad seitlich), Elektrisch (Kasten mit E), Fernbetätigt (Kasten mit dem\n"
           "Zickzackpfeil eines Signals aus der Ferne), Schnellschlusshebel (Hebel 45 Grad mit Lager), Gestänge (Stange mit\n"
           "Kurbel, die Gelenke als volle Punkte wie ISA 5.1s mechanische Verbindung), Ohne.  Bauart wie JD38s Stellventil\n"
           "(Ventil, Armatur allgemein, Kugelhahn, Klappe); „Einstellbar“: Pfeil schräg durch den Körper.\n"
           "Deutung: Feder, Gewicht, Last, Kettenrad, Getriebe, Elektrisch, Fernbetätigt, Schnellschluss, Gestänge und der\n"
           "Pfeil sind nicht aus einem Normtext übernommen, sondern nach dem Brauch der Normzeichen gezeichnet.")


def actuated(nameu, file, names, desc, keywords, actuator, comment, adjustable=0):
    """a master of the valve with actuator: dropped with `actuator` (index into NAMES), adjustable or not;
    desc: one sentence (the tail on the variants is added), keywords: the master's own words"""
    act = Choice("Actuator", ACT_LABEL, ACT_PROMPT, NAMES, actuator)
    adj = Choice(ADJ.name, ADJ.label, ADJ.prompt, None, adjustable, menu=ADJ.menu)
    draw = V.bowtie() + _jd38_items() + _actuators() + [ADJUST]
    return Sym(nameu, file, 10, 20, names, {l: desc[l] + TAIL[l] for l in desc}, {l: keywords[l] + KW[l] for l in keywords},
               PINS, draw, text="right", choices=[act, V.BODY, adj], kind="inline", categories=CAT,
               comment=comment.rstrip() + "\n" + COMMENT)

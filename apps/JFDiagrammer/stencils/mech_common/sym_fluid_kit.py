# sym_fluid_kit.py -- (JD41) the masters of "Fluidtechnik – Ventilbaukasten" (stencils/fluid_valve_kit,
# SH-080) for make_mech.py, first part (probe sheet): the lines of a circuit diagram (working, pilot,
# drain, electric) as dynamic connectors with their pattern masters, the junction, a valve body,
# a single switching position, a position insert and two actuators, after ISO 1219-1, drawn anew.
#
# The kit draws as the finished valves of fluid_valves (fluid.py): squares of 20 mm, inserts the size
# of a square without its outline (put one on a square of a body: both lie on the 5 mm grid),
# actuators 10 x 20 mm whose right edge touches the body.  Lines glue to the ports of every symbol;
# valves and other inline parts dropped on a working line sit in it.

from make_pid import T, Sym, Choice, line, rect, circle, n
from fluid import fluid_line, pattern, position, at, shift, actuator_with, PORTS, digits, NUMBERS

SYMBOLS = []


def add(s):
    SYMBOLS.append(s)
    return s


# ---------------------------------------------------------------- lines
add(fluid_line(
    "Working line", "working_line",
    T("Arbeitsleitung", "Working line", "Línea de trabajo", "Linea di lavoro", "Conduite de travail"),
    T("Arbeits-, Zu- oder Rücklaufleitung nach ISO 1219-1: ein Verbinder, die Enden kleben an den Anschlüssen; Ventile setzen sich hinein.",
      "Working, supply or return line to ISO 1219-1: a connector whose ends glue to the ports; valves sit in it.",
      "Línea de trabajo, alimentación o retorno según ISO 1219-1: un conector cuyos extremos se pegan a las conexiones; las válvulas se insertan en ella.",
      "Linea di lavoro, alimentazione o ritorno secondo ISO 1219-1: un connettore le cui estremità si incollano alle connessioni; le valvole vi si inseriscono.",
      "Conduite de travail, d'alimentation ou de retour selon l'ISO 1219-1 : un connecteur dont les extrémités se collent aux orifices ; les valves s'y insèrent."),
    T("Arbeitsleitung, Leitung, Druckleitung, Zuleitung, Rücklauf, Schlauch, Verbindung, ISO 1219",
      "working line, line, pressure line, supply line, return line, connection, ISO 1219",
      "línea de trabajo, línea, línea de presión, alimentación, retorno, ISO 1219",
      "linea di lavoro, linea, linea in pressione, alimentazione, ritorno, ISO 1219",
      "conduite de travail, conduite, conduite de pression, alimentation, retour, ISO 1219"),
    "Arbeitsleitung (ISO 1219-1): dynamischer Verbinder, durchgezogen, Strömungspfeil im Kontextmenü (voreingestellt\n"
    "keiner).  Visio: Verbindung… (die Leitung selbst).",
))
add(fluid_line(
    "Pilot line", "pilot_line",
    T("Steuerleitung", "Pilot line", "Línea de pilotaje", "Linea di pilotaggio", "Conduite de pilotage"),
    T("Steuerleitung nach ISO 1219-1: ein gestrichelter Verbinder, etwa zu den Steueranschlüssen 12 und 14 eines Ventils.",
      "Pilot line to ISO 1219-1: a dashed connector, e.g. to a valve's pilot ports 12 and 14.",
      "Línea de pilotaje según ISO 1219-1: un conector discontinuo, p. ej. a las conexiones de pilotaje 12 y 14 de una válvula.",
      "Linea di pilotaggio secondo ISO 1219-1: un connettore tratteggiato, ad es. verso le connessioni di pilotaggio 12 e 14 di una valvola.",
      "Conduite de pilotage selon l'ISO 1219-1 : un connecteur en tirets, par ex. vers les orifices de pilotage 12 et 14 d'un distributeur."),
    T("Steuerleitung, Pilotleitung, Vorsteuerung, gestrichelt, Leitung, ISO 1219",
      "pilot line, control line, pilot, dashed, line, ISO 1219",
      "línea de pilotaje, línea de mando, pilotaje, discontinua, ISO 1219",
      "linea di pilotaggio, linea di comando, pilotaggio, tratteggiata, ISO 1219",
      "conduite de pilotage, ligne de commande, pilotage, en tirets, ISO 1219"),
    "Steuerleitung (ISO 1219-1): dynamischer Verbinder mit dem Linienmuster „Fluid pattern pilot“ (Striche 5 mm,\n"
    "Lücken 2 mm).  Visio: keine eigene Zeile.",
    pat="Fluid pattern pilot", splittable=False,
))
add(fluid_line(
    "Drain line", "drain_line",
    T("Leckleitung", "Drain line", "Línea de drenaje", "Linea di drenaggio", "Conduite de fuite"),
    T("Leck-, Entlastungs- oder Spülleitung nach ISO 1219-1: ein kurz gestrichelter Verbinder.",
      "Drain, bleed or flushing line to ISO 1219-1: a connector with short dashes.",
      "Línea de drenaje, purga o lavado según ISO 1219-1: un conector con trazos cortos.",
      "Linea di drenaggio, sfiato o lavaggio secondo ISO 1219-1: un connettore a tratti corti.",
      "Conduite de fuite, de purge ou de rinçage selon l'ISO 1219-1 : un connecteur à tirets courts."),
    T("Leckleitung, Leckölleitung, Entlastung, Spülleitung, gestrichelt, ISO 1219",
      "drain line, leakage line, bleed line, flushing line, dashed, ISO 1219",
      "línea de drenaje, fugas, purga, lavado, discontinua, ISO 1219",
      "linea di drenaggio, trafilamento, sfiato, lavaggio, tratteggiata, ISO 1219",
      "conduite de fuite, drain, purge, rinçage, en tirets, ISO 1219"),
    "Leckleitung (ISO 1219-1): dynamischer Verbinder mit dem Linienmuster „Fluid pattern drain“ (Striche 2 mm,\n"
    "Lücken 1,5 mm).  Visio: keine eigene Zeile.",
    pat="Fluid pattern drain", splittable=False,
))
add(fluid_line(
    "Electric line", "electric_line",
    T("Elektrische Leitung", "Electric line", "Línea eléctrica", "Linea elettrica", "Ligne électrique"),
    T("Elektrische Leitung in Fluidschaltplänen nach ISO 1219-1: ein Verbinder mit Blitzpfeil-Marken, etwa zu einem Elektromagneten.",
      "Electric line in fluid power diagrams to ISO 1219-1: a connector with lightning marks, e.g. to a solenoid.",
      "Línea eléctrica en esquemas de fluidos según ISO 1219-1: un conector con marcas de rayo, p. ej. hacia un electroimán.",
      "Linea elettrica negli schemi fluidici secondo ISO 1219-1: un connettore con segni a fulmine, ad es. verso un elettromagnete.",
      "Ligne électrique dans les schémas fluidiques selon l'ISO 1219-1 : un connecteur avec des marques d'éclair, par ex. vers un électroaimant."),
    T("elektrische Leitung, Kabel, Signal, Elektromagnet, Steuerung, ISO 1219",
      "electric line, cable, signal, solenoid, control, ISO 1219",
      "línea eléctrica, cable, señal, electroimán, mando, ISO 1219",
      "linea elettrica, cavo, segnale, elettromagnete, comando, ISO 1219",
      "ligne électrique, câble, signal, électroaimant, commande, ISO 1219"),
    "Elektrische Leitung (ISO 1219-1): dynamischer Verbinder mit dem Linienmuster „Fluid pattern electric“ (je 20 mm\n"
    "ein Blitzzeichen; Deutung).  Visio: Elektrisch.",
    pat="Fluid pattern electric", splittable=False,
))

Y = 2.0
add(pattern("Fluid pattern pilot", "pattern_pilot", 7, [line((0, Y), (5, Y))],
            T("Muster Steuerleitung", "Pattern pilot line", "Patrón línea de pilotaje", "Motivo linea di pilotaggio", "Motif conduite de pilotage"),
            "Linienmuster Steuerleitung (ISO 1219-1): Striche 5 mm, Lücken 2 mm."))
add(pattern("Fluid pattern drain", "pattern_drain", 3.5, [line((0, Y), (2, Y))],
            T("Muster Leckleitung", "Pattern drain line", "Patrón línea de drenaje", "Motivo linea di drenaggio", "Motif conduite de fuite"),
            "Linienmuster Leckleitung (ISO 1219-1): Striche 2 mm, Lücken 1,5 mm."))
add(pattern("Fluid pattern electric", "pattern_electric", 20,
            [line((0, Y), (8.8, Y)), line((8.8, Y), (10.6, Y + 1.6), (9.4, Y - 1.6), (11.2, Y)), line((11.2, Y), (20, Y))],
            T("Muster elektrische Leitung", "Pattern electric line", "Patrón línea eléctrica", "Motivo linea elettrica", "Motif ligne électrique"),
            "Linienmuster elektrische Leitung: je 20 mm ein Blitzzeichen (Deutung)."))

# ---------------------------------------------------------------- junction
add(Sym(
    "Junction", "junction", 10, 10,
    T("Leitungsverbindung", "Line junction", "Unión de líneas", "Giunzione di linee", "Jonction de conduites"),
    T("Verbindungsstelle von Leitungen nach ISO 1219-1: ein voller Punkt; kleben Sie die Leitungen an seine Mitte.",
      "Junction of lines to ISO 1219-1: a solid dot; glue the lines to its centre.",
      "Unión de líneas según ISO 1219-1: un punto lleno; pegue las líneas a su centro.",
      "Giunzione di linee secondo ISO 1219-1: un punto pieno; incolla le linee al suo centro.",
      "Jonction de conduites selon l'ISO 1219-1 : un point plein ; collez les conduites à son centre."),
    T("Verbindungsstelle, Abzweig, Knoten, Punkt, Leitung, ISO 1219",
      "junction, branch, node, dot, line, ISO 1219",
      "unión, derivación, nodo, punto, ISO 1219",
      "giunzione, derivazione, nodo, punto, ISO 1219",
      "jonction, dérivation, nœud, point, ISO 1219"),
    [(5, 5, "C")], [circle(5, 5, 1.0, kind="ink")], text="right", categories="Fluid;Line",
    comment="Leitungsverbindung (ISO 1219-1): voller Punkt Ø 2 mm in der Linienfarbe, ein Verbindungspunkt in der Mitte.\n"
            "Visio: Verbindung… (Verbind./Kreuzung: Master „Line crossing“).",
))

# ---------------------------------------------------------------- valve body, square, insert, actuators
PORT_COUNT = Choice(
    "Ports", T("Anschlüsse", "Ports", "Conexiones", "Connessioni", "Orifices"),
    T("Wie viele Anschlüsse der Ventilkörper hat (ISO 5599-3: 1 Zuluft, 2 und 4 Arbeitsanschlüsse, 3 und 5 Entlüftung)",
      "How many ports the valve body has (ISO 5599-3: 1 supply, 2 and 4 working ports, 3 and 5 exhausts)",
      "Cuántas conexiones tiene el cuerpo (ISO 5599-3: 1 alimentación, 2 y 4 utilización, 3 y 5 escape)",
      "Quante connessioni ha il corpo valvola (ISO 5599-3: 1 alimentazione, 2 e 4 utilizzi, 3 e 5 scarichi)",
      "Combien d'orifices a le corps (ISO 5599-3 : 1 alimentation, 2 et 4 utilisation, 3 et 5 échappement)"),
    [T("2 Anschlüsse", "2 ports", "2 conexiones", "2 connessioni", "2 orifices"),
     T("3 Anschlüsse", "3 ports", "3 conexiones", "3 connessioni", "3 orifices"),
     T("4 Anschlüsse", "4 ports", "4 conexiones", "4 connessioni", "4 orifices"),
     T("5 Anschlüsse", "5 ports", "5 conexiones", "5 connessioni", "5 orifices")], 3)
# where a port that the chosen count lacks lies: on port 1 (bottom) or port 2 (top)
_STAND_IN = {"3": "1", "4": "2", "5": "1"}


def valve_body(npos, nameu, file, names, desc, keywords, comment, ports=3):
    """a valve body of the kit: `npos` squares of 20 mm side by side (no room for actuators: put
    them against its ends), the port lines (5 mm) on the square of the rest position (2 and 3
    positions: the second from the left), their count chosen in the context menu; the connection
    points in the order of the port numbers 1 to 5 (a port the chosen count lacks lies on port 1 or
    2), port numbers after ISO 5599-3 (switch)"""
    w, h = 20 * npos, 30
    x0 = 20
    draw = [rect(20 * i, 5, 20 * i + 20, 25) for i in range(npos)]
    where = []      # per option: {number: (x, edge)}
    for k, nports in enumerate((2, 3, 4, 5)):
        pos = {}
        for px, e, num in PORTS[nports]:
            x = x0 + px
            pos[num] = (x, e)
            show = f"User.Ports={k}"
            if e == "b":
                draw.append(line((x, 0), (x, 5), show=show))
                draw += digits(num, x + 1.2, 2.5, show=f"AND(User.Numbers=1,{show})")
            else:
                draw.append(line((x, 25), (x, 30), show=show))
                draw += digits(num, x + 1.2, 27.5, show=f"AND(User.Numbers=1,{show})")
        where.append(pos)
    pins = []
    for num in "12345":
        xs = [p[num][0] if num in p else p[_STAND_IN[num]][0] for p in where]
        edge = "t" if num in "24" else "b"
        fx = "IF(User.Ports=0,{},IF(User.Ports=1,{},IF(User.Ports=2,{},{})))".format(*(f"Width*{n(x / w)}" for x in xs))
        pins.append(("raw", fx, "Height" if edge == "t" else "0", 0, -1 if edge == "t" else 1))
    ch = Choice(PORT_COUNT.name, PORT_COUNT.label, PORT_COUNT.prompt, PORT_COUNT.options, ports)
    return Sym(nameu, file, w, h, names, desc, keywords, pins, draw, text="left", choices=[ch, NUMBERS],
               categories="Fluid;Valve", comment=comment)


add(valve_body(
    2, "Valve body 2 positions", "body_2",
    T("Ventilkörper 2 Stellungen", "Valve body 2 positions", "Cuerpo de válvula 2 posiciones", "Corpo valvola 2 posizioni",
      "Corps de distributeur 2 positions"),
    T("Ventilkörper mit zwei Schaltstellungen nach ISO 1219-1 für zwei bis fünf Anschlüsse: legen Sie Feldeinsätze in die Felder und Betätigungen an die Enden.",
      "Valve body with two positions to ISO 1219-1 for two to five ports: put position inserts into the squares and actuators at the ends.",
      "Cuerpo de válvula de dos posiciones según ISO 1219-1 para dos a cinco conexiones: coloque insertos en las casillas y accionamientos en los extremos.",
      "Corpo valvola a due posizioni secondo ISO 1219-1 per da due a cinque connessioni: metti gli inserti nelle caselle e i comandi alle estremità.",
      "Corps de distributeur à deux positions selon l'ISO 1219-1 pour deux à cinq orifices : placez les inserts dans les cases et les commandes aux extrémités."),
    T("Ventilkörper, Wegeventil, Schaltstellung, Baukasten, Ventilanordnung, ISO 1219",
      "valve body, directional valve, switching position, kit, valve assembly, ISO 1219",
      "cuerpo de válvula, válvula distribuidora, posición, kit, ISO 1219",
      "corpo valvola, valvola distributrice, posizione, kit, ISO 1219",
      "corps de distributeur, distributeur, position, kit, ISO 1219"),
    "Ventilkörper 2 Stellungen (ISO 1219-1): zwei Felder 20 mm nebeneinander, die Anschlussleitungen am rechten Feld\n"
    "(Ruhestellung) bei 5, 10 und 15 mm wie die fertigen Wegeventile; Anschlusszahl 2 bis 5 im Kontextmenü (voreingestellt\n"
    "5: unten 5, 1, 3, oben 4, 2), Anschlussnummern nach ISO 5599-3.  Betätigungen aus dem Baukasten liegen außen an den\n"
    "Enden.  Visio: 2 Stellung 2,3,4 Anschl., 2 Stellungen 5 Anschl.",
))

add(Sym(
    "Switching position", "position",
    20, 20,
    T("Schaltfeld", "Switching position", "Casilla de posición", "Casella di posizione", "Case de position"),
    T("Ein Schaltfeld (Quadrat) nach ISO 1219-1: reihen Sie Felder zu einem Ventilkörper und legen Sie Feldeinsätze hinein.",
      "One switching position (square) to ISO 1219-1: line up squares to a valve body and put inserts into them.",
      "Una casilla de posición (cuadrado) según ISO 1219-1: alinee casillas para formar un cuerpo y coloque insertos.",
      "Una casella di posizione (quadrato) secondo ISO 1219-1: allinea le caselle in un corpo valvola e inserisci gli inserti.",
      "Une case de position (carré) selon l'ISO 1219-1 : alignez les cases en un corps de distributeur et placez-y des inserts."),
    T("Schaltfeld, Feld, Schaltstellung, Quadrat, Baukasten, ISO 1219",
      "switching position, square, envelope, kit, ISO 1219",
      "casilla, posición, cuadrado, kit, ISO 1219",
      "casella, posizione, quadrato, kit, ISO 1219",
      "case, position, carré, kit, ISO 1219"),
    [], [rect(0, 0, 20, 20)], text="top", categories="Fluid;Valve",
    comment="Schaltfeld (ISO 1219-1): Quadrat 20 mm.  Visio: Feld.",
))


def insert(nameu, file, names, desc, keywords, nports, spec, comment):
    """a position insert: the inside of a square (no outline), 20 x 20 mm"""
    items = shift(at(position(spec), 0), -10, -5)
    return Sym(nameu, file, 20, 20, names, desc, keywords, [], items, text="top", categories="Fluid;Valve", comment=comment)


def B(x):
    return (x, "b")


def U(x):
    return (x, "t")


add(insert(
    "Insert 4 ports crossed", "insert_4_crossed",
    T("Feldeinsatz 4 Anschl. gekreuzt", "Insert 4 ports crossed", "Inserto 4 conexiones cruzadas", "Inserto 4 connessioni incrociate",
      "Insert 4 orifices croisés"),
    T("Feldeinsatz für vier Anschlüsse nach ISO 1219-1: zwei sich kreuzende Strömungswege (1→2, 4→3); legen Sie ihn auf ein Schaltfeld.",
      "Position insert for four ports to ISO 1219-1: two crossing flow paths (1→2, 4→3); put it on a switching position.",
      "Inserto para cuatro conexiones según ISO 1219-1: dos vías de flujo cruzadas (1→2, 4→3); colóquelo en una casilla.",
      "Inserto per quattro connessioni secondo ISO 1219-1: due vie di flusso incrociate (1→2, 4→3); mettilo su una casella.",
      "Insert pour quatre orifices selon l'ISO 1219-1 : deux voies croisées (1→2, 4→3) ; posez-le sur une case."),
    T("Feldeinsatz, Strömungsweg, gekreuzt, Baukasten, ISO 1219",
      "position insert, flow path, crossed, kit, ISO 1219",
      "inserto, vía de flujo, cruzada, kit, ISO 1219",
      "inserto, via di flusso, incrociata, kit, ISO 1219",
      "insert, voie, croisée, kit, ISO 1219"),
    4, [("a", B(5), U(15)), ("a", U(5), B(15))],
    "Feldeinsatz 4 Anschlüsse gekreuzt (ISO 1219-1): 1→2 und 4→3 über Kreuz.  Visio: 4 Anschl. gekreuzt.",
))


def act_master(nameu, file, key, names, desc, keywords, comment):
    """an actuator of the kit: 10 x 20 mm, its right edge on the valve's side"""
    return Sym(nameu, file, 10, 20, names, desc, keywords, [], shift(actuator_with(key, None), 0, -5), text="top",
               categories="Fluid;Actuator", comment=comment)


add(act_master(
    "Spring", "act_spring", "spring",
    T("Feder", "Spring", "Resorte", "Molla", "Ressort"),
    T("Federrückstellung nach ISO 1219-1: legen Sie sie mit der rechten Kante an das Ende eines Ventilkörpers (gespiegelt für rechts).",
      "Spring return to ISO 1219-1: put it with its right edge at the end of a valve body (flip it for the right end).",
      "Retorno por resorte según ISO 1219-1: colóquelo con su borde derecho en el extremo de un cuerpo (voltéelo para el lado derecho).",
      "Ritorno a molla secondo ISO 1219-1: mettilo con il bordo destro all'estremità di un corpo valvola (capovolgilo per il lato destro).",
      "Rappel par ressort selon l'ISO 1219-1 : placez-le, bord droit contre l'extrémité d'un corps (retournez-le pour le côté droit)."),
    T("Feder, Federrückstellung, Betätigung, Baukasten, ISO 1219",
      "spring, spring return, actuator, kit, ISO 1219",
      "resorte, retorno por resorte, accionamiento, kit, ISO 1219",
      "molla, ritorno a molla, comando, kit, ISO 1219",
      "ressort, rappel par ressort, commande, kit, ISO 1219"),
    "Feder (ISO 1219-1): Zickzack 7,5 mm, drei Spitzen.  Visio: Feder.",
))
add(act_master(
    "Solenoid", "act_solenoid", "solenoid",
    T("Elektromagnet", "Solenoid", "Electroimán", "Elettromagnete", "Électroaimant"),
    T("Betätigung durch Elektromagnet nach ISO 1219-1: Rechteck mit Schrägstrich; an das Ende eines Ventilkörpers legen.",
      "Solenoid actuator to ISO 1219-1: a rectangle with an oblique stroke; put it at the end of a valve body.",
      "Accionamiento por electroimán según ISO 1219-1: rectángulo con trazo oblicuo; colóquelo en el extremo de un cuerpo.",
      "Comando con elettromagnete secondo ISO 1219-1: rettangolo con tratto obliquo; mettilo all'estremità di un corpo valvola.",
      "Commande par électroaimant selon l'ISO 1219-1 : rectangle avec trait oblique ; placez-le à l'extrémité d'un corps."),
    T("Elektromagnet, Magnet, Spule, Betätigung, elektrisch, Baukasten, ISO 1219",
      "solenoid, magnet, coil, actuator, electric, kit, ISO 1219",
      "electroimán, bobina, accionamiento, eléctrico, kit, ISO 1219",
      "elettromagnete, bobina, comando, elettrico, kit, ISO 1219",
      "électroaimant, bobine, commande, électrique, kit, ISO 1219"),
    "Elektromagnet (ISO 1219-1): Rechteck 4 x 8 mm mit Schrägstrich.  Visio: Elektr. (line…).",
))

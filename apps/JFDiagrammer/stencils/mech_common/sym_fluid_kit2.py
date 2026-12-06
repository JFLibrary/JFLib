# sym_fluid_kit2.py -- (JD41) the masters of "Fluidtechnik – Ventilbaukasten" (stencils/fluid_valve_kit,
# SH-080) for make_mech.py, second part: valve bodies with three and four positions, the other
# position inserts, the other actuators and the line elements (hose, crossing, bleed, exhaust, energy
# and flow triangles, rotary joint, arrows, shaft, rod, closed port, restriction, temperature mark)
# after ISO 1219-1, drawn anew.
#
# As the first part: squares of 20 mm, inserts the size of a square without its outline (ports at x 5,
# 10, 15 mm of its lower and upper edge), actuators 10 x 20 mm whose right edge touches the body (the
# axis at half height; detent and latch above the axis, so that they combine with a lever or a button).
# Line elements that sit in a line (flow triangle, rotary joint, restriction) are kind "inline": point 1
# left, point 2 right on the middle line.  The hose is a 1-D shape (plans_common.Master) with an arc
# whose ends glue to the ports.

import math

from make_pid import T, Sym, Choice, line, rect, circle, path
from fluid import arrowhead, triangle_to, digits, inline_pins, MEDIUM, adjustable, orifice
from sym_fluid_kit import valve_body, insert, act_master, B, U
from sym_fluid_valves import throttle
from sym_fluid_valves2 import RESTRICTION
import plans_common as PC

SYMBOLS = []


def add(s):
    SYMBOLS.append(s)
    return s


# ---------------------------------------------------------------- valve bodies
BODY_KW = T("Ventilkörper, Wegeventil, Schaltstellung, Baukasten, Ventilanordnung, ISO 1219",
            "valve body, directional valve, switching position, kit, valve assembly, ISO 1219",
            "cuerpo de válvula, válvula distribuidora, posición, kit, ISO 1219",
            "corpo valvola, valvola distributrice, posizione, kit, ISO 1219",
            "corps de distributeur, distributeur, position, kit, ISO 1219")

add(valve_body(
    3, "Valve body 3 positions", "body_3",
    T("Ventilkörper 3 Stellungen", "Valve body 3 positions", "Cuerpo de válvula 3 posiciones", "Corpo valvola 3 posizioni",
      "Corps de distributeur 3 positions"),
    T("Ventilkörper mit drei Schaltstellungen nach ISO 1219-1 für zwei bis fünf Anschlüsse: legen Sie Feldeinsätze in die Felder und Betätigungen an die Enden.",
      "Valve body with three positions to ISO 1219-1 for two to five ports: put position inserts into the squares and actuators at the ends.",
      "Cuerpo de válvula de tres posiciones según ISO 1219-1 para dos a cinco conexiones: coloque insertos en las casillas y accionamientos en los extremos.",
      "Corpo valvola a tre posizioni secondo ISO 1219-1 per da due a cinque connessioni: metti gli inserti nelle caselle e i comandi alle estremità.",
      "Corps de distributeur à trois positions selon l'ISO 1219-1 pour deux à cinq orifices : placez les inserts dans les cases et les commandes aux extrémités."),
    BODY_KW,
    "Ventilkörper 3 Stellungen (ISO 1219-1): drei Felder 20 mm, die Anschlussleitungen am mittleren Feld (Mittelstellung),\n"
    "Anschlusszahl 2 bis 5 im Kontextmenü (voreingestellt 4), Anschlussnummern nach ISO 5599-3.\n"
    "Visio: 3 Stellungen 2,3,4 Anschl., 3 Stellungen 5 Anschl.",
    ports=2,
))
add(valve_body(
    4, "Valve body 4 positions", "body_4",
    T("Ventilkörper 4 Stellungen", "Valve body 4 positions", "Cuerpo de válvula 4 posiciones", "Corpo valvola 4 posizioni",
      "Corps de distributeur 4 positions"),
    T("Ventilkörper mit vier Schaltstellungen nach ISO 1219-1 für zwei bis fünf Anschlüsse: legen Sie Feldeinsätze in die Felder und Betätigungen an die Enden.",
      "Valve body with four positions to ISO 1219-1 for two to five ports: put position inserts into the squares and actuators at the ends.",
      "Cuerpo de válvula de cuatro posiciones según ISO 1219-1 para dos a cinco conexiones: coloque insertos en las casillas y accionamientos en los extremos.",
      "Corpo valvola a quattro posizioni secondo ISO 1219-1 per da due a cinque connessioni: metti gli inserti nelle caselle e i comandi alle estremità.",
      "Corps de distributeur à quatre positions selon l'ISO 1219-1 pour deux à cinq orifices : placez les inserts dans les cases et les commandes aux extrémités."),
    BODY_KW,
    "Ventilkörper 4 Stellungen (ISO 1219-1): vier Felder 20 mm, die Anschlussleitungen am zweiten Feld von links\n"
    "(Ruhestellung; gespiegelt am dritten), Anschlusszahl 2 bis 5 im Kontextmenü (voreingestellt 4), Anschlussnummern nach\n"
    "ISO 5599-3.  Visio: 4 Stellungen 2,3,4 Anschl., 4 Stellungen 5 Anschl.",
    ports=2,
))


# ---------------------------------------------------------------- position inserts
def ins(nameu, file, nports, label, conn, spec, comment):
    """a position insert named after what it connects: `label` the name after the word insert,
    `conn` what it connects (both T(...))"""
    names = T(f"Feldeinsatz {label['de']}", f"Insert {label['en']}", f"Inserto {label['es']}", f"Inserto {label['it']}",
              f"Insert {label['fr']}")
    desc = T(f"Feldeinsatz für {nports} Anschlüsse nach ISO 1219-1: {conn['de']}; legen Sie ihn auf ein Schaltfeld.",
             f"Position insert for {nports} ports to ISO 1219-1: {conn['en']}; put it on a switching position.",
             f"Inserto para {nports} conexiones según ISO 1219-1: {conn['es']}; colóquelo en una casilla.",
             f"Inserto per {nports} connessioni secondo ISO 1219-1: {conn['it']}; mettilo su una casella.",
             f"Insert pour {nports} orifices selon l'ISO 1219-1 : {conn['fr']} ; posez-le sur une case.")
    kw = T("Feldeinsatz, Strömungsweg, Schaltstellung, Baukasten, Wegeventil, ISO 1219",
           "position insert, flow path, switching position, kit, directional valve, ISO 1219",
           "inserto, vía de flujo, posición, kit, válvula distribuidora, ISO 1219",
           "inserto, via di flusso, posizione, kit, valvola distributrice, ISO 1219",
           "insert, voie, position, kit, distributeur, ISO 1219")
    return add(insert(nameu, file, names, desc, kw, nports, spec, comment))


ins("Insert 2 ports open", "insert_2_open", 2,
    T("2 Anschl. 1→2", "2 ports 1→2", "2 conex. 1→2", "2 conn. 1→2", "2 orifices 1→2"),
    T("Durchfluss von 1 nach 2", "flow from 1 to 2", "paso de 1 a 2", "passaggio da 1 a 2", "passage de 1 vers 2"),
    [("a", B(10), U(10))],
    "Feldeinsatz 2 Anschlüsse offen (ISO 1219-1): Pfeil 1→2 in der Mitte.  Visio: 2 Anschl.")
ins("Insert 2 ports closed", "insert_2_closed", 2,
    T("2 Anschl. gesperrt", "2 ports closed", "2 conex. cerradas", "2 conn. chiuse", "2 orifices fermés"),
    T("beide Anschlüsse gesperrt", "both ports blocked", "ambas conexiones cerradas", "entrambe le connessioni chiuse",
      "les deux orifices fermés"),
    [("x", B(10)), ("x", U(10))],
    "Feldeinsatz 2 Anschlüsse gesperrt (ISO 1219-1): zwei Sperrzeichen (T).  Visio: 2 Anschl. geschl.")
ins("Insert 3 ports 1-2", "insert_3_12", 3,
    T("3 Anschl. 1→2", "3 ports 1→2", "3 conex. 1→2", "3 conn. 1→2", "3 orifices 1→2"),
    T("1 nach 2, 3 gesperrt", "1 to 2, 3 blocked", "1 a 2, 3 cerrada", "1 a 2, 3 chiusa", "1 vers 2, 3 fermé"),
    [("a", B(5), U(5)), ("x", B(15))],
    "Feldeinsatz 3 Anschlüsse (ISO 1219-1): 1→2 gerade, 3 gesperrt (die betätigte Stellung eines 3/2-Wegeventils NC).\n"
    "Visio: 3 Anschl.")
ins("Insert 3 ports 2-3", "insert_3_23", 3,
    T("3 Anschl. 2→3", "3 ports 2→3", "3 conex. 2→3", "3 conn. 2→3", "3 orifices 2→3"),
    T("2 nach 3 schräg, 1 gesperrt", "2 to 3 diagonally, 1 blocked", "2 a 3 en diagonal, 1 cerrada", "2 a 3 in diagonale, 1 chiusa",
      "2 vers 3 en diagonale, 1 fermé"),
    [("a", U(5), B(15)), ("x", B(5))],
    "Feldeinsatz 3 Anschlüsse überkreuzt (ISO 1219-1): 2→3 schräg über das Feld, 1 gesperrt (Ruhestellung eines\n"
    "3/2-Wegeventils NC).  Visio: 3 Anschl. überkreuzt.")
ins("Insert 4 ports parallel", "insert_4_parallel", 4,
    T("4 Anschl. 1→4, 2→3", "4 ports 1→4, 2→3", "4 conex. 1→4, 2→3", "4 conn. 1→4, 2→3", "4 orifices 1→4, 2→3"),
    T("1 nach 4 und 2 nach 3 nebeneinander", "1 to 4 and 2 to 3 side by side", "1 a 4 y 2 a 3 en paralelo",
      "1 a 4 e 2 a 3 in parallelo", "1 vers 4 et 2 vers 3 en parallèle"),
    [("a", B(5), U(5)), ("a", U(15), B(15))],
    "Feldeinsatz 4 Anschlüsse (ISO 1219-1): 1→4 und 2→3 gerade nebeneinander.  Visio: 4 Anschl.")
ins("Insert 4 ports closed", "insert_4_closed", 4,
    T("4 Anschl. gesperrt", "4 ports closed", "4 conex. cerradas", "4 conn. chiuse", "4 orifices fermés"),
    T("alle vier Anschlüsse gesperrt", "all four ports blocked", "las cuatro conexiones cerradas",
      "tutte e quattro le connessioni chiuse", "les quatre orifices fermés"),
    [("x", B(5)), ("x", B(15)), ("x", U(5)), ("x", U(15))],
    "Feldeinsatz 4 Anschlüsse gesperrt (ISO 1219-1): vier Sperrzeichen.  Visio: 4 Anschl. geschl.")
ins("Insert 4 ports open", "insert_4_open", 4,
    T("4 Anschl. alle verbunden", "4 ports all connected", "4 conex. todas unidas", "4 conn. tutte collegate",
      "4 orifices tous reliés"),
    T("alle vier Anschlüsse miteinander verbunden", "all four ports connected", "las cuatro conexiones unidas entre sí",
      "tutte e quattro le connessioni collegate", "les quatre orifices reliés entre eux"),
    [("j", [B(5), B(15), U(5), U(15)])],
    "Feldeinsatz 4 Anschlüsse offen (ISO 1219-1): alle Anschlüsse über die Mitte verbunden, Verbindungspunkte.\n"
    "Visio: 4 Anschl. offen.")
ins("Insert 4 ports float", "insert_4_float", 4,
    T("4 Anschl. 2, 4 → 3", "4 ports 2, 4 → 3", "4 conex. 2, 4 → 3", "4 conn. 2, 4 → 3", "4 orifices 2, 4 → 3"),
    T("2 und 4 mit 3 verbunden, 1 gesperrt (Schwimmstellung)", "2 and 4 connected to 3, 1 blocked (float)",
      "2 y 4 unidas a 3, 1 cerrada (flotante)", "2 e 4 collegate a 3, 1 chiusa (flottante)",
      "2 et 4 reliés à 3, 1 fermé (flottant)"),
    [("j", [U(5), U(15), B(15)]), ("x", B(5))],
    "Feldeinsatz 4 Anschlüsse halb verbunden (ISO 1219-1): 2, 4 und 3 verbunden, 1 gesperrt (Schwimmstellung).\n"
    "Visio: 4 Anschl. halbverb.")
ins("Insert 4 ports tandem", "insert_4_tandem", 4,
    T("4 Anschl. 1 → 3", "4 ports 1 → 3", "4 conex. 1 → 3", "4 conn. 1 → 3", "4 orifices 1 → 3"),
    T("1 mit 3 verbunden, 2 und 4 gesperrt (Umlauf)", "1 connected to 3, 2 and 4 blocked (tandem)",
      "1 unida a 3, 2 y 4 cerradas (tándem)", "1 collegata a 3, 2 e 4 chiuse (tandem)",
      "1 relié à 3, 2 et 4 fermés (tandem)"),
    [("j", [B(5), B(15)]), ("x", U(5)), ("x", U(15))],
    "Feldeinsatz 4 Anschlüsse Umlauf (ISO 1219-1): 1 und 3 verbunden, 2 und 4 gesperrt.  Visio: 4 Anschl. überkreuzt\n"
    "(Deutung: Visios Zeile ohne klare Normentsprechung, hier die Umlaufstellung).")
ins("Insert 4 ports tee", "insert_4_tee", 4,
    T("4 Anschl. 1 → 2, 4", "4 ports 1 → 2, 4", "4 conex. 1 → 2, 4", "4 conn. 1 → 2, 4", "4 orifices 1 → 2, 4"),
    T("1 mit 2 und 4 verbunden (T), 3 gesperrt", "1 connected to 2 and 4 (tee), 3 blocked",
      "1 unida a 2 y 4 (T), 3 cerrada", "1 collegata a 2 e 4 (T), 3 chiusa", "1 relié à 2 et 4 (T), 3 fermé"),
    [("j", [B(5), U(5), U(15)]), ("x", B(15))],
    "Feldeinsatz 4 Anschlüsse T-Verbindung (ISO 1219-1): 1 mit 2 und 4 verbunden, 3 gesperrt (belüftete Mitte).\n"
    "Visio: 4-Anschl.-T…")
ins("Insert 5 ports 1-2", "insert_5_12", 5,
    T("5 Anschl. 1→2, 4→5", "5 ports 1→2, 4→5", "5 conex. 1→2, 4→5", "5 conn. 1→2, 4→5", "5 orifices 1→2, 4→5"),
    T("1 nach 2 und 4 nach 5, 3 gesperrt", "1 to 2 and 4 to 5, 3 blocked", "1 a 2 y 4 a 5, 3 cerrada",
      "1 a 2 e 4 a 5, 3 chiusa", "1 vers 2 et 4 vers 5, 3 fermé"),
    [("a", B(10), U(15)), ("a", U(5), B(5)), ("x", B(15))],
    "Feldeinsatz 5 Anschlüsse (ISO 1219-1, Lage wie das 5/2-Wegeventil): 1→2, 4→5, 3 gesperrt (Ruhestellung).\n"
    "Visio: 5 Anschl.")
ins("Insert 5 ports 1-4", "insert_5_14", 5,
    T("5 Anschl. 1→4, 2→3", "5 ports 1→4, 2→3", "5 conex. 1→4, 2→3", "5 conn. 1→4, 2→3", "5 orifices 1→4, 2→3"),
    T("1 nach 4 und 2 nach 3, 5 gesperrt", "1 to 4 and 2 to 3, 5 blocked", "1 a 4 y 2 a 3, 5 cerrada",
      "1 a 4 e 2 a 3, 5 chiusa", "1 vers 4 et 2 vers 3, 5 fermé"),
    [("a", B(10), U(5)), ("a", U(15), B(15)), ("x", B(5))],
    "Feldeinsatz 5 Anschlüsse gewechselt (ISO 1219-1): 1→4, 2→3, 5 gesperrt (betätigte Stellung des 5/2-Wegeventils).\n"
    "Visio: 5 Anschl. überkreuzt.")
ins("Insert 5 ports closed", "insert_5_closed", 5,
    T("5 Anschl. gesperrt", "5 ports closed", "5 conex. cerradas", "5 conn. chiuse", "5 orifices fermés"),
    T("alle fünf Anschlüsse gesperrt", "all five ports blocked", "las cinco conexiones cerradas",
      "tutte e cinque le connessioni chiuse", "les cinq orifices fermés"),
    [("x", B(5)), ("x", B(10)), ("x", B(15)), ("x", U(5)), ("x", U(15))],
    "Feldeinsatz 5 Anschlüsse gesperrt (ISO 1219-1): fünf Sperrzeichen (gesperrte Mitte des 5/3-Wegeventils).\n"
    "Visio: 5 Anschl. geschl.")


# ---------------------------------------------------------------- actuators
def act_texts(de, en, es, it, fr, what):
    """name and QuickInfo of an actuator: `what` = T(...) a short description after the colon"""
    names = T(de, en, es, it, fr)
    desc = T(f"{de} (Betätigung) nach ISO 1219-1: {what['de']}; legen Sie sie mit der rechten Kante an das Ende eines Ventilkörpers.",
             f"{en} (actuator) to ISO 1219-1: {what['en']}; put it with its right edge at the end of a valve body.",
             f"{es} (accionamiento) según ISO 1219-1: {what['es']}; colóquelo con su borde derecho en el extremo de un cuerpo.",
             f"{it} (comando) secondo ISO 1219-1: {what['it']}; mettilo con il bordo destro all'estremità di un corpo valvola.",
             f"{fr} (commande) selon l'ISO 1219-1 : {what['fr']} ; placez-la, bord droit contre l'extrémité d'un corps.")
    return names, desc


def act_kw(de, en, es, it, fr):
    return T(f"{de}, Betätigung, Baukasten, Wegeventil, ISO 1219", f"{en}, actuator, kit, directional valve, ISO 1219",
             f"{es}, accionamiento, kit, válvula distribuidora, ISO 1219", f"{it}, comando, kit, valvola distributrice, ISO 1219",
             f"{fr}, commande, kit, distributeur, ISO 1219")


def kit_act(nameu, file, key, names_desc, keywords, comment):
    names, desc = names_desc
    return add(act_master(nameu, file, key, names, desc, keywords, comment))


kit_act("Pilot pressure", "act_pilot", "pilot",
        act_texts("Steuerdruck", "Pilot pressure", "Presión de pilotaje", "Pressione di pilotaggio", "Pression de pilotage",
                  T("Steuerkolben mit Energiedreieck, die Steuerleitung kommt von links",
                    "a pilot piston with the energy triangle, the pilot line comes from the left",
                    "émbolo de pilotaje con el triángulo de energía, la línea de pilotaje llega por la izquierda",
                    "pistone di pilotaggio con il triangolo dell'energia, la linea di pilotaggio arriva da sinistra",
                    "piston de pilotage avec le triangle d'énergie, la conduite de pilotage arrive par la gauche")),
        act_kw("Steuerdruck, Kolben, Druckbetätigung, pneumatisch", "pilot pressure, piston, pressure operated, pneumatic",
               "presión de pilotaje, émbolo, neumático", "pressione di pilotaggio, pistone, pneumatico",
               "pression de pilotage, piston, pneumatique"),
        "Steuerdruck (ISO 1219-1): Rechteck 5 x 8 mm mit Energiedreieck zum Ventil, Steuerleitung von links.  Visio: Kolben.")
kit_act("Roller", "act_roller", "roller",
        act_texts("Rolle", "Roller", "Rodillo", "Rullo", "Galet",
                  T("ein Stößel mit Rolle, von einer Nocke betätigt", "a plunger with a roller, operated by a cam",
                    "un empujador con rodillo, accionado por una leva", "un tastatore con rullo, azionato da una camma",
                    "un poussoir à galet, actionné par une came")),
        act_kw("Rolle, Rollenstößel, mechanisch, Nocke", "roller, roller plunger, mechanical, cam", "rodillo, mecánico, leva",
               "rullo, meccanico, camma", "galet, mécanique, came"),
        "Rolle (ISO 1219-1): Stößel mit Kreis Ø 4 mm.  Visio: Walze.")
kit_act("Manual operation", "act_manual", "manual",
        act_texts("Muskelkraft", "Manual", "Manual", "Manuale", "Manuelle",
                  T("Betätigung von Hand allgemein (Stößel mit Querstrich)", "operation by hand in general (a stem with a cross bar)",
                    "accionamiento manual en general (vástago con barra)", "comando manuale in generale (stelo con barra)",
                    "commande manuelle en général (tige avec barre)")),
        act_kw("Muskelkraft, Hand, manuell, Handbetätigung", "manual, hand, muscular force, hand operated", "manual, mano, fuerza muscular",
               "manuale, mano, forza muscolare", "manuelle, main, force musculaire"),
        "Muskelkraft allgemein (ISO 1219-1): Stößel mit Querstrich.  Visio: Manuelle Korrektur.")
kit_act("Lever", "act_lever", "lever",
        act_texts("Hebel", "Lever", "Palanca", "Leva", "Levier",
                  T("ein Handhebel", "a hand lever", "una palanca manual", "una leva manuale", "un levier à main")),
        act_kw("Hebel, Handhebel, manuell", "lever, hand lever, manual", "palanca, palanca manual, manual",
               "leva, leva manuale, manuale", "levier, levier à main, manuel"),
        "Hebel (ISO 1219-1): Stößel mit schräg gestelltem Hebel und Knopf.  Visio: Hebel.")
kit_act("Pedal", "act_pedal", "pedal",
        act_texts("Pedal", "Pedal", "Pedal", "Pedale", "Pédale",
                  T("ein Fußpedal", "a foot pedal", "un pedal", "un pedale", "une pédale")),
        act_kw("Pedal, Fußhebel, Fußbetätigung", "pedal, treadle, foot operated", "pedal, accionamiento por pie",
               "pedale, comando a pedale", "pédale, commande au pied"),
        "Pedal (ISO 1219-1): Stößel mit schräger Trittplatte.  Visio: Pedal/Fußhebel.")
kit_act("Solenoid pilot", "act_solenoid_pilot", "solenoid_pilot",
        act_texts("Vorsteuerung elektrisch", "Solenoid pilot", "Pilotaje eléctrico", "Pilotaggio elettrico", "Pilotage électrique",
                  T("ein Elektromagnet schaltet den Steuerdruck auf den Steuerkolben (indirekt, ferngesteuert)",
                    "a solenoid switches pilot pressure onto the pilot piston (indirect, remote control)",
                    "un electroimán conmuta la presión de pilotaje sobre el émbolo (indirecto, a distancia)",
                    "un elettromagnete commuta la pressione di pilotaggio sul pistone (indiretto, a distanza)",
                    "un électroaimant commute la pression de pilotage sur le piston (indirect, à distance)")),
        act_kw("Vorsteuerung, Elektromagnet, vorgesteuert, Fernbetätigung", "solenoid pilot, pilot operated, remote control, solenoid",
               "pilotaje, electroimán, pilotado, mando a distancia", "pilotaggio, elettromagnete, pilotato, comando a distanza",
               "pilotage, électroaimant, piloté, commande à distance"),
        "Vorsteuerung elektrisch (ISO 1219-1): Elektromagnet und Steuerkolben mit Energiedreieck hintereinander.\n"
        "Visio: Fernbedient (Fernbetätigung über Vorsteuerung; Deutung).")

PUSH = Choice("Kind", T("Art", "Kind", "Tipo", "Tipo", "Type"),
              T("Druckknopf oder Druck-Zug-Knopf (ISO 1219-1)", "Push button or push-pull button (ISO 1219-1)",
                "Pulsador o pulsador de tirar y empujar (ISO 1219-1)", "Pulsante o pulsante a tirare e spingere (ISO 1219-1)",
                "Bouton-poussoir ou bouton pousser-tirer (ISO 1219-1)"),
              [T("Druckknopf", "Push button", "Pulsador", "Pulsante", "Bouton-poussoir"),
               T("Druck-Zug-Knopf", "Push-pull button", "Pulsador de tirar y empujar", "Pulsante a tirare e spingere",
                 "Bouton pousser-tirer")], 1)
nd = act_texts("Druck-Zug-Knopf", "Push-pull button", "Pulsador de tirar y empujar", "Pulsante a tirare e spingere",
               "Bouton pousser-tirer",
               T("ein Knopf, der gedrückt oder gezogen wird", "a button that is pushed or pulled", "un botón que se empuja o se tira",
                 "un pulsante che si spinge o si tira", "un bouton que l'on pousse ou que l'on tire"))
add(Sym(
    "Push-pull button", "act_push_pull", 10, 20, nd[0], nd[1],
    act_kw("Druckknopf, Zugknopf, Taster, manuell", "push button, pull button, button, manual", "pulsador, botón, manual",
           "pulsante, bottone, manuale", "bouton-poussoir, bouton, manuel"),
    [], [line((10, 10), (5, 10)), path([("M", 5, 6.5), ("A", 5, 13.5, 1.5, 10)]),
         line((5, 6.5), (5, 13.5), show="User.Kind=1")],
    text="top", choices=[PUSH], categories="Fluid;Actuator",
    comment="Druck-Zug-Knopf (ISO 1219-1): Stößel mit Knopf als Halbkreis; Druck-Zug-Knopf mit geschlossener Knopfplatte\n"
            "(Deutung), Druckknopf ohne (Kontextmenü).  Visio: Druck-/Zug…",
))

nd = act_texts("Elektromotor", "Electric motor", "Motor eléctrico", "Motore elettrico", "Moteur électrique",
               T("ein Elektromotor, der den Ventilkolben über eine Welle dreht", "an electric motor that turns the spool by a shaft",
                 "un motor eléctrico que gira la corredera mediante un eje", "un motore elettrico che ruota il cursore tramite un albero",
                 "un moteur électrique qui tourne le tiroir par un arbre"))
add(Sym(
    "Electric motor", "act_motor", 10, 20, nd[0], nd[1],
    act_kw("Elektromotor, Motor, elektrisch, Drehantrieb", "electric motor, motor, electric, rotary drive", "motor eléctrico, eléctrico",
           "motore elettrico, elettrico", "moteur électrique, électrique"),
    [], [circle(3.5, 10, 3.2), digits("M", 3.5, 10, 2.6, align="c"), line((6.7, 9.3), (10, 9.3)), line((6.7, 10.7), (10, 10.7))],
    text="top", categories="Fluid;Actuator",
    comment="Elektromotor als Betätigung (ISO 1219-1): Kreis mit M, Welle als Doppellinie zum Ventil.  Visio: Elektr. Rotor.",
))

NOTCHES = Choice("Positions", T("Raststellungen", "Detent positions", "Posiciones de enclavamiento", "Posizioni di arresto",
                                "Positions de crantage"),
                 T("Wie viele Raststellungen die Raste hat", "How many positions the detent holds", "Cuántas posiciones retiene el enclavamiento",
                   "Quante posizioni trattiene l'arresto", "Combien de positions le cran retient"),
                 [T("2 Stellungen", "2 positions", "2 posiciones", "2 posizioni", "2 positions"),
                  T("3 Stellungen", "3 positions", "3 posiciones", "3 posizioni", "3 positions")], 0)


def detent(xs, show):
    """a detent above the axis: a bar at y 16.5 with V notches at xs, the spring-loaded pawl from
    above in the first notch"""
    pts = [(10, 16.5)]
    for xc in xs:
        pts += [(xc + 1, 16.5), (xc, 15.2), (xc - 1, 16.5)]
    pts.append((0.5, 16.5))
    x0 = xs[0]
    return [line(*pts, show=show), line((x0, 15.4), (x0, 19.5), show=show), line((x0 - 1.4, 19.5), (x0 + 1.4, 19.5), show=show)]


nd = act_texts("Raste", "Detent", "Enclavamiento", "Arresto", "Cran",
               T("hält das Ventil in seinen Stellungen fest (über der Achse, zusammen mit einer anderen Betätigung)",
                 "it holds the valve in its positions (above the axis, together with another actuator)",
                 "retiene la válvula en sus posiciones (sobre el eje, junto con otro accionamiento)",
                 "trattiene la valvola nelle sue posizioni (sopra l'asse, insieme a un altro comando)",
                 "il maintient le distributeur dans ses positions (au-dessus de l'axe, avec une autre commande)"))
add(Sym(
    "Detent", "act_detent", 10, 20, nd[0], nd[1],
    act_kw("Raste, Rastung, Positionsraste, Sperre", "detent, position detent, notch, lock", "enclavamiento, retén, posición",
           "arresto, scatto, posizione", "cran, crantage, position"),
    [], detent([7.5, 4.5], "User.Positions=0") + detent([8, 5.5, 3], "User.Positions=1"),
    text="top", choices=[NOTCHES], categories="Fluid;Actuator",
    comment="Raste (ISO 1219-1): Raststange mit V-Kerben über der Achse, die Klinke von oben in der ersten Kerbe; 2 oder 3\n"
            "Raststellungen (Kontextmenü; Deutung der Lage).  Visio: Sperre (2 Stellungen), Positionsre… (3 Stellungen).",
))

nd = act_texts("Verriegelung", "Latch", "Bloqueo", "Blocco", "Verrouillage",
               T("sperrt das Ventil in einer Stellung, bis der Riegel gelöst wird",
                 "it locks the valve in one position until the latch is released",
                 "bloquea la válvula en una posición hasta que se suelta el cerrojo",
                 "blocca la valvola in una posizione finché il chiavistello non viene sbloccato",
                 "il verrouille le distributeur dans une position jusqu'à ce que le verrou soit libéré"))
add(Sym(
    "Latch", "act_latch", 10, 20, nd[0], nd[1],
    act_kw("Verriegelung, Riegel, Sperre, Arretierung", "latch, lock, locking device, catch", "bloqueo, cerrojo, retención",
           "blocco, chiavistello, fermo", "verrouillage, verrou, loquet"),
    [], [line((10, 16.5), (6.5, 16.5), (6.5, 15), (3.5, 15), (3.5, 16.5), (0.5, 16.5)),
         line((5, 15.3), (5, 18)), rect(3.5, 18, 6.5, 20, kind="line")],
    text="top", categories="Fluid;Actuator",
    comment="Verriegelung (ISO 1219-1): Stange mit einer Rechteckkerbe über der Achse, der Riegel von oben darin, oben das\n"
            "Lösen als Kästchen (Deutung; anders als die V-Kerben der Raste).  Visio: Riegel.",
))


# ---------------------------------------------------------------- line elements
def hose():
    """the hose: a 1-D shape whose ends glue to the ports; an arc whose bow the yellow handle sets"""
    m = PC.Master(
        "hose", "Flexible line",
        T("Schlauchleitung", "Flexible line", "Línea flexible", "Linea flessibile", "Conduite flexible"),
        T("Schlauchleitung nach ISO 1219-1: ein Bogen, dessen Enden an den Anschlüssen kleben; der gelbe Punkt ändert den Durchhang.",
          "Flexible line (hose) to ISO 1219-1: an arc whose ends glue to the ports; the yellow handle changes its sag.",
          "Línea flexible (manguera) según ISO 1219-1: un arco cuyos extremos se pegan a las conexiones; el punto amarillo cambia la curvatura.",
          "Linea flessibile (tubo) secondo ISO 1219-1: un arco le cui estremità si incollano alle connessioni; il punto giallo cambia la curvatura.",
          "Conduite flexible (tuyau) selon l'ISO 1219-1 : un arc dont les extrémités se collent aux orifices ; le point jaune change la flèche."),
        T("Schlauchleitung, Schlauch, flexible Leitung, Hydraulikschlauch, bewegliche Verbindung, ISO 1219",
          "flexible line, hose, flexible hose, hydraulic hose, moving connection, ISO 1219",
          "línea flexible, manguera, tubo flexible, conexión móvil, ISO 1219",
          "linea flessibile, tubo flessibile, manichetta, collegamento mobile, ISO 1219",
          "conduite flexible, tuyau, flexible, flexible hydraulique, liaison mobile, ISO 1219"),
        comment="Schlauchleitung (ISO 1219-1): 1D-Shape (Enden kleben an den Anschlüssen, GlueType 2), ein Bogen (ArcTo) durch den\n"
                "gelben Punkt unter der Mitte, anfangs 15 % der Länge Durchhang; Linie 2 der Verbinder-Liste wie die Symbole.\n"
                "Visio: Flexible Linie.",
        style="Connector")
    m.cells(BeginX="0 mm", BeginY=("10 mm", "0.4 in"), EndX=("40 mm", "1.6 in"), EndY=("10 mm", "0.4 in"),
            Height=("0 mm", "0 in"), GlueType="2")
    m.cells(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", QuickStyleFontMatrix="1",
            TxtWidth=("30 mm", "1.2 in"), TxtHeight=("8 mm", "0.32 in"), TxtPinX="Width*0.5", TxtPinY="Controls.Row_1.Y",
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5")
    m.user([("msvShapeCategories", '"Fluid;Line"')])
    m.geom([PC.moveto("0", "Height*0.5"), PC.arcto("Width", "Height*0.5", "Height*0.5-Controls.Row_1.Y")], nofill=True)
    m.controls([{"name": "Row_1", "x": "Width*0.5", "y": "Height*0.5-Width*0.15", "xcon": 1, "ycon": 2,
                 "tip": T("Durchhang ändern", "Change the sag", "Cambiar la curvatura", "Cambia la curvatura", "Modifier la flèche")}])
    return m


add(hose())

CONNECTED = Choice("Connected", T("Verbunden", "Connected", "Conectadas", "Collegate", "Reliées"),
                   T("Ja: die Leitungen sind an der Kreuzung verbunden (voller Punkt)",
                     "Yes: the lines are connected at the crossing (solid dot)",
                     "Sí: las líneas están unidas en el cruce (punto lleno)",
                     "Sì: le linee sono collegate all'incrocio (punto pieno)",
                     "Oui : les conduites sont reliées au croisement (point plein)"),
                   None, 0, T("Verbunden", "Connected", "Conectadas", "Collegate", "Reliées"))
add(Sym(
    "Line crossing", "crossing", 20, 20,
    T("Leitungskreuzung", "Line crossing", "Cruce de líneas", "Incrocio di linee", "Croisement de conduites"),
    T("Kreuzung zweier Leitungen nach ISO 1219-1, ohne oder mit Verbindung; kleben Sie die Leitungen an die vier Enden.",
      "Crossing of two lines to ISO 1219-1, without or with a connection; glue the lines to the four ends.",
      "Cruce de dos líneas según ISO 1219-1, sin o con unión; pegue las líneas a los cuatro extremos.",
      "Incrocio di due linee secondo ISO 1219-1, senza o con collegamento; incolla le linee alle quattro estremità.",
      "Croisement de deux conduites selon l'ISO 1219-1, sans ou avec jonction ; collez les conduites aux quatre extrémités."),
    T("Kreuzung, Leitungskreuzung, Verbindung, Abzweig, Knoten, Leitung, ISO 1219",
      "crossing, line crossing, connection, junction, node, line, ISO 1219",
      "cruce, cruce de líneas, unión, derivación, nodo, ISO 1219",
      "incrocio, incrocio di linee, collegamento, derivazione, nodo, ISO 1219",
      "croisement, croisement de conduites, jonction, dérivation, nœud, ISO 1219"),
    [(0, 10, "L"), (20, 10, "R"), (10, 0, "D"), (10, 20, "U")],
    [line((0, 10), (20, 10)), line((10, 0), (10, 20)), circle(10, 10, 1.0, kind="ink", show="User.Connected=1")],
    text="right", choices=[CONNECTED], categories="Fluid;Line",
    comment="Leitungskreuzung (ISO 1219-1): zwei Linien 20 mm, verbunden mit vollem Punkt Ø 2 mm (Kontextmenü); vier\n"
            "Verbindungspunkte an den Enden.  Visio: Verbind./Kreuzung.",
))

BLEED = Choice("Kind", T("Art", "Kind", "Tipo", "Tipo", "Type"),
               T("Entlüftung frei oder dauernd über eine Drossel (ISO 1219-1)", "Bleed open or continuous through a throttle (ISO 1219-1)",
                 "Purga libre o continua a través de un estrangulador (ISO 1219-1)", "Spurgo libero o continuo tramite uno strozzatore (ISO 1219-1)",
                 "Purge libre ou continue par un étrangleur (ISO 1219-1)"),
               [T("Entlüftung", "Bleed", "Purga", "Spurgo", "Purge"),
                T("Dauernd, gedrosselt", "Continuous, throttled", "Continua, estrangulada", "Continuo, strozzato", "Continue, étranglée")], 0)
add(Sym(
    "Bleed", "bleed", 10, 20,
    T("Entlüftung", "Bleed", "Purga de aire", "Spurgo", "Purge d'air"),
    T("Entlüftungsstelle nach ISO 1219-1: Luft entweicht nach oben aus der Leitung, an deren Abzweig der Anschluss unten klebt.",
      "Air bleed to ISO 1219-1: air escapes upwards from the line whose branch the port at the bottom glues to.",
      "Purga de aire según ISO 1219-1: el aire escapa hacia arriba de la línea a cuya derivación se pega la conexión inferior.",
      "Spurgo d'aria secondo ISO 1219-1: l'aria esce verso l'alto dalla linea alla cui derivazione si incolla la connessione in basso.",
      "Purge d'air selon l'ISO 1219-1 : l'air s'échappe vers le haut de la conduite à la dérivation de laquelle se colle l'orifice du bas."),
    T("Entlüftung, Entlüftungsstelle, Luftauslass, Entlüftungsventil, Drossel, ISO 1219",
      "bleed, air bleed, vent, bleed point, throttle, ISO 1219",
      "purga, purga de aire, venteo, estrangulador, ISO 1219",
      "spurgo, sfiato, sfiato d'aria, strozzatore, ISO 1219",
      "purge, purge d'air, évent, étrangleur, ISO 1219"),
    [(5, 0, "D")],
    [line((5, 0), (5, 15)), triangle_to((5, 19.5), (5, 15), 4.4),
     # the throttle across the vertical line: two arcs bowed towards it
     path([("M", 2.6, 5.5), ("A", 2.6, 10.5, 4.0, 8)], show="User.Kind=1"),
     path([("M", 7.4, 5.5), ("A", 7.4, 10.5, 6.0, 8)], show="User.Kind=1")],
    text="right", choices=[BLEED], categories="Fluid;Line",
    comment="Entlüftung (ISO 1219-1): Stich nach oben mit hohlem Dreieck (Luft ins Freie); dauernd gedrosselt mit Drossel im\n"
            "Stich (Kontextmenü).  Visio: Entlüftung.",
))

THREAD = Choice("Thread", T("Mit Anschluss", "Threaded", "Con conexión", "Con attacco", "Avec raccord"),
                T("Ja: der Auslass hat ein Gewinde für einen Schalldämpfer oder eine Leitung",
                  "Yes: the outlet has a thread for a silencer or a line",
                  "Sí: la salida tiene una rosca para un silenciador o una línea",
                  "Sì: l'uscita ha una filettatura per un silenziatore o una linea",
                  "Oui : la sortie a un filetage pour un silencieux ou une conduite"),
                None, 0, T("Mit Anschluss", "Threaded", "Con conexión", "Con attacco", "Avec raccord"))
add(Sym(
    "Exhaust outlet", "exhaust_outlet", 10, 10,
    T("Abluftauslass", "Exhaust outlet", "Salida de escape", "Uscita di scarico", "Sortie d'échappement"),
    T("Abluftauslass nach ISO 1219-1: Luft strömt am Anschluss oben ins Freie (hohles Dreieck).",
      "Exhaust outlet to ISO 1219-1: air flows to atmosphere at the port at the top (hollow triangle).",
      "Salida de escape según ISO 1219-1: el aire sale a la atmósfera en la conexión superior (triángulo hueco).",
      "Uscita di scarico secondo ISO 1219-1: l'aria esce in atmosfera dalla connessione in alto (triangolo vuoto).",
      "Sortie d'échappement selon l'ISO 1219-1 : l'air s'échappe à l'air libre à l'orifice du haut (triangle creux)."),
    T("Abluftauslass, Abluft, Entlüftung, Auslass, Pneumatik, ISO 1219",
      "exhaust outlet, exhaust, vent, outlet, pneumatics, ISO 1219",
      "salida de escape, escape, venteo, neumática, ISO 1219",
      "uscita di scarico, scarico, sfiato, pneumatica, ISO 1219",
      "sortie d'échappement, échappement, évent, pneumatique, ISO 1219"),
    [(5, 10, "U")],
    [line((5, 10), (5, 5.5)), triangle_to((5, 1.5), (5, 5.5), 4.6), line((5, 5.5), (5, 0), show="User.Thread=1")],
    text="right", choices=[THREAD], categories="Fluid;Line",
    comment="Abluftauslass (ISO 1219-1): Stich mit hohlem Dreieck, Spitze vom Anschluss weg; mit Gewindeanschluss geht der\n"
            "Stich durch das Dreieck (Kontextmenü).  Visio: Abluftauslass.",
))

add(Sym(
    "Energy triangle", "energy_triangle", 10, 10,
    T("Energiedreieck", "Energy triangle", "Triángulo de energía", "Triangolo dell'energia", "Triangle d'énergie"),
    T("Energiedreieck nach ISO 1219-1: zeigt die Richtung des Energieflusses, hohl für Druckluft, voll für Hydraulik.",
      "Energy triangle to ISO 1219-1: it shows the direction of the energy flow, hollow for compressed air, solid for hydraulics.",
      "Triángulo de energía según ISO 1219-1: indica la dirección del flujo de energía, hueco para aire comprimido, lleno para hidráulica.",
      "Triangolo dell'energia secondo ISO 1219-1: indica la direzione del flusso di energia, vuoto per aria compressa, pieno per oleodinamica.",
      "Triangle d'énergie selon l'ISO 1219-1 : il indique le sens du flux d'énergie, creux pour l'air comprimé, plein pour l'hydraulique."),
    T("Energiedreieck, Energierichtung, Dreieck, pneumatisch, hydraulisch, ISO 1219",
      "energy triangle, energy direction, triangle, pneumatic, hydraulic, ISO 1219",
      "triángulo de energía, dirección de la energía, neumático, hidráulico, ISO 1219",
      "triangolo dell'energia, direzione dell'energia, pneumatico, idraulico, ISO 1219",
      "triangle d'énergie, sens de l'énergie, pneumatique, hydraulique, ISO 1219"),
    [],
    [triangle_to((8.5, 5), (2.5, 5), 6.0, show="User.Medium=0"), triangle_to((8.5, 5), (2.5, 5), 6.0, solid=True, show="User.Medium=1")],
    text="right", choices=[MEDIUM], categories="Fluid;Line",
    comment="Energiedreieck (ISO 1219-1): gleichseitig, 6 mm, Spitze nach rechts; hohl = pneumatisch, voll = hydraulisch\n"
            "(Kontextmenü).  Visio: Pneum./Hyd. Energie.",
))

add(Sym(
    "Flow direction", "flow_direction", 20, 10,
    T("Strömungsrichtung", "Flow direction", "Sentido del flujo", "Direzione del flusso", "Sens d'écoulement"),
    T("Strömungsrichtung in einer Leitung nach ISO 1219-1: ein Dreieck in Fließrichtung; setzt sich in die Leitung, auf die es fällt.",
      "Flow direction in a line to ISO 1219-1: a triangle pointing downstream; sits in the line it is dropped on.",
      "Sentido del flujo en una línea según ISO 1219-1: un triángulo en el sentido del flujo; se inserta en la línea sobre la que cae.",
      "Direzione del flusso in una linea secondo ISO 1219-1: un triangolo nel senso del flusso; si inserisce nella linea su cui cade.",
      "Sens d'écoulement dans une conduite selon l'ISO 1219-1 : un triangle dans le sens du flux ; s'insère dans la ligne où il est déposé."),
    T("Strömungsrichtung, Fließrichtung, Durchflussrichtung, Dreieck, pneumatisch, hydraulisch, ISO 1219",
      "flow direction, direction of flow, triangle, pneumatic, hydraulic, ISO 1219",
      "sentido del flujo, dirección del caudal, triángulo, neumático, hidráulico, ISO 1219",
      "direzione del flusso, senso del flusso, triangolo, pneumatico, idraulico, ISO 1219",
      "sens d'écoulement, sens du débit, triangle, pneumatique, hydraulique, ISO 1219"),
    inline_pins(20, 10),
    [line((0, 5), (7, 5)), line((13, 5), (20, 5)),
     triangle_to((13, 5), (7, 5), 5.4, show="User.Medium=0"), triangle_to((13, 5), (7, 5), 5.4, solid=True, show="User.Medium=1")],
    text="top", choices=[MEDIUM], kind="inline", categories="Fluid;Line",
    comment="Strömungsrichtung (ISO 1219-1): Dreieck 6 x 5,4 mm in der Leitung, Spitze in Fließrichtung (rechts); hohl =\n"
            "pneumatisch, voll = hydraulisch.  Visio: Pneu./Hyd. Fluss.",
))

add(Sym(
    "Rotary joint", "rotary_joint", 20, 10,
    T("Drehdurchführung", "Rotary joint", "Junta rotativa", "Giunto rotante", "Joint tournant"),
    T("Drehdurchführung nach ISO 1219-1: verbindet eine Leitung mit einem drehenden Teil; setzt sich in die Leitung, auf die sie fällt.",
      "Rotary joint to ISO 1219-1: it connects a line to a rotating part; sits in the line it is dropped on.",
      "Junta rotativa según ISO 1219-1: une una línea con una pieza giratoria; se inserta en la línea sobre la que cae.",
      "Giunto rotante secondo ISO 1219-1: collega una linea a una parte rotante; si inserisce nella linea su cui cade.",
      "Joint tournant selon l'ISO 1219-1 : il relie une conduite à une pièce tournante ; s'insère dans la ligne où il est déposé."),
    T("Drehdurchführung, Drehverbindung, Drehgelenk, Drehkupplung, Leitung, ISO 1219",
      "rotary joint, rotary union, swivel, rotating connection, line, ISO 1219",
      "junta rotativa, unión giratoria, rótula, conexión giratoria, ISO 1219",
      "giunto rotante, raccordo girevole, snodo, collegamento rotante, ISO 1219",
      "joint tournant, raccord tournant, rotule, liaison tournante, ISO 1219"),
    inline_pins(20, 10),
    [circle(10, 5, 3.6), line((0, 5), (20, 5)), arrowhead((11.9, 1.6), (9.2, 1.4), length=1.8, width=1.4)],
    text="top", kind="inline", categories="Fluid;Line",
    comment="Drehdurchführung (ISO 1219-1): Kreis Ø 7,2 mm auf der durchgehenden Leitung, unten eine Pfeilspitze für die Drehung.\n"
            "Visio: Drehverbin…",
))

add(Sym(
    "Adjustment arrow", "arrow_adjust", 20, 20,
    T("Einstellpfeil", "Adjustment arrow", "Flecha de ajuste", "Freccia di regolazione", "Flèche de réglage"),
    T("Schrägpfeil nach ISO 1219-1: legen Sie ihn quer über ein Symbol, das einstellbar oder verstellbar ist.",
      "Oblique arrow to ISO 1219-1: put it across a symbol that is adjustable or variable.",
      "Flecha oblicua según ISO 1219-1: colóquela sobre un símbolo regulable o variable.",
      "Freccia obliqua secondo ISO 1219-1: mettila di traverso su un simbolo regolabile o variabile.",
      "Flèche oblique selon l'ISO 1219-1 : placez-la en travers d'un symbole réglable ou variable."),
    T("Einstellpfeil, variabler Pfeil, einstellbar, verstellbar, Schrägpfeil, ISO 1219",
      "adjustment arrow, variable arrow, adjustable, variable, oblique arrow, ISO 1219",
      "flecha de ajuste, flecha variable, regulable, variable, ISO 1219",
      "freccia di regolazione, freccia variabile, regolabile, variabile, ISO 1219",
      "flèche de réglage, flèche variable, réglable, variable, ISO 1219"),
    [], adjustable(1.5, 1.5, 18.5, 18.5), text="right", categories="Fluid;Line",
    comment="Einstellpfeil (ISO 1219-1): schräger Pfeil mit voller Spitze über ein Symbol.  Visio: Variabler Pfeil.",
))


def arc_arrow(p0, pm, p1, heads, show=None):
    """an arc from p0 through pm to p1 with solid arrowheads at the ends in `heads` ("1": at p1,
    "0": at p0), tangent to the arc"""
    (ax, ay), (bx, by), (cx, cy) = p0, pm, p1
    d = 2 * (ax * (by - cy) + bx * (cy - ay) + cx * (ay - by))
    ux = ((ax * ax + ay * ay) * (by - cy) + (bx * bx + by * by) * (cy - ay) + (cx * cx + cy * cy) * (ay - by)) / d
    uy = ((ax * ax + ay * ay) * (cx - bx) + (bx * bx + by * by) * (ax - cx) + (cx * cx + cy * cy) * (bx - ax)) / d
    turn = 1 if (bx - ax) * (cy - ay) - (by - ay) * (cx - ax) > 0 else -1   # +1 counter-clockwise
    out = [path([("M", ax, ay), ("A", cx, cy, bx, by)], show=show)]
    for end, sign in (("1", 1), ("0", -1)):
        if end not in heads:
            continue
        px, py = (cx, cy) if end == "1" else (ax, ay)
        rx, ry = px - ux, py - uy
        r = math.hypot(rx, ry)
        tx, ty = -ry / r * turn * sign, rx / r * turn * sign
        out.append(arrowhead((px, py), (px - tx * 3, py - ty * 3), length=2.4, width=2.0, show=show))
    return out


HEADS = Choice("Heads", T("Pfeilspitzen", "Arrowheads", "Puntas de flecha", "Punte di freccia", "Pointes de flèche"),
               T("Eine Spitze (eine Richtung) oder zwei Spitzen (beide Richtungen)", "One head (one direction) or two heads (both directions)",
                 "Una punta (un sentido) o dos puntas (ambos sentidos)", "Una punta (un senso) o due punte (entrambi i sensi)",
                 "Une pointe (un sens) ou deux pointes (les deux sens)"),
               [T("Eine Richtung", "One direction", "Un sentido", "Un senso", "Un sens"),
                T("Beide Richtungen", "Both directions", "Ambos sentidos", "Entrambi i sensi", "Les deux sens")], 0)

add(Sym(
    "Curved arrow", "arrow_curved", 10, 20,
    T("Drehpfeil", "Curved arrow", "Flecha curva", "Freccia curva", "Flèche courbe"),
    T("Gekrümmter Pfeil nach ISO 1219-1: zeigt eine Drehbewegung oder Drehrichtung, etwa an einer Pumpe oder einem Motor.",
      "Curved arrow to ISO 1219-1: it shows a rotary motion or direction of rotation, e.g. at a pump or a motor.",
      "Flecha curva según ISO 1219-1: indica un movimiento o sentido de giro, p. ej. en una bomba o un motor.",
      "Freccia curva secondo ISO 1219-1: indica un movimento o senso di rotazione, ad es. su una pompa o un motore.",
      "Flèche courbe selon l'ISO 1219-1 : elle indique un mouvement ou un sens de rotation, par ex. sur une pompe ou un moteur."),
    T("Drehpfeil, gekrümmter Pfeil, Drehrichtung, Drehbewegung, Pfeil, ISO 1219",
      "curved arrow, arc arrow, direction of rotation, rotary motion, arrow, ISO 1219",
      "flecha curva, sentido de giro, movimiento giratorio, flecha, ISO 1219",
      "freccia curva, senso di rotazione, moto rotatorio, freccia, ISO 1219",
      "flèche courbe, sens de rotation, mouvement rotatif, flèche, ISO 1219"),
    [], arc_arrow((3, 2), (7.5, 10), (3, 18), "1", show="User.Heads=0") + arc_arrow((3, 2), (7.5, 10), (3, 18), "10", show="User.Heads=1"),
    text="right", choices=[HEADS], categories="Fluid;Line",
    comment="Drehpfeil (ISO 1219-1): Kreisbogen 16 mm mit voller Spitze tangential am Ende, beidseitig für beide Drehrichtungen\n"
            "(Kontextmenü).  Visio: Pfeil gekrümmt.",
))

add(Sym(
    "Straight arrow", "arrow_straight", 20, 10,
    T("Richtungspfeil", "Straight arrow", "Flecha recta", "Freccia diritta", "Flèche droite"),
    T("Gerader Pfeil nach ISO 1219-1: zeigt eine Richtung, eine Bewegung oder einen Strömungsweg.",
      "Straight arrow to ISO 1219-1: it shows a direction, a motion or a flow path.",
      "Flecha recta según ISO 1219-1: indica una dirección, un movimiento o una vía de flujo.",
      "Freccia diritta secondo ISO 1219-1: indica una direzione, un movimento o una via di flusso.",
      "Flèche droite selon l'ISO 1219-1 : elle indique une direction, un mouvement ou une voie d'écoulement."),
    T("Richtungspfeil, Pfeil, Richtung, Bewegung, Strömungsweg, ISO 1219",
      "straight arrow, arrow, direction, motion, flow path, ISO 1219",
      "flecha recta, flecha, dirección, movimiento, ISO 1219",
      "freccia diritta, freccia, direzione, movimento, ISO 1219",
      "flèche droite, flèche, direction, mouvement, ISO 1219"),
    [],
    [line((1, 5), (16.8, 5), show="User.Heads=0"), line((3.2, 5), (16.8, 5), show="User.Heads=1"),
     arrowhead((19, 5), (15, 5)), arrowhead((1, 5), (5, 5), show="User.Heads=1")],
    text="top", choices=[HEADS], categories="Fluid;Line",
    comment="Richtungspfeil (ISO 1219-1): gerader Pfeil 18 mm mit voller Spitze, auf Wunsch an beiden Enden (Kontextmenü).\n"
            "Visio: Pfeil.",
))

ROTATION = Choice("Rotation", T("Drehrichtung", "Rotation", "Sentido de giro", "Senso di rotazione", "Sens de rotation"),
                  T("Ein Drehpfeil über der Welle: keiner, eine Richtung oder beide Richtungen",
                    "A rotation arrow across the shaft: none, one direction or both directions",
                    "Una flecha de giro sobre el eje: ninguna, un sentido o ambos",
                    "Una freccia di rotazione sull'albero: nessuna, un senso o entrambi",
                    "Une flèche de rotation sur l'arbre : aucune, un sens ou les deux"),
                  [T("Ohne", "None", "Ninguno", "Nessuno", "Aucun"),
                   T("Eine Richtung", "One direction", "Un sentido", "Un senso", "Un sens"),
                   T("Beide Richtungen", "Both directions", "Ambos sentidos", "Entrambi i sensi", "Les deux sens")], 0)
add(Sym(
    "Shaft", "shaft", 30, 10,
    T("Welle", "Shaft", "Eje", "Albero", "Arbre"),
    T("Welle nach ISO 1219-1: mechanische Verbindung als Doppellinie, etwa zwischen Motor und Pumpe.",
      "Shaft to ISO 1219-1: a mechanical connection as a double line, e.g. between motor and pump.",
      "Eje según ISO 1219-1: unión mecánica como doble línea, p. ej. entre motor y bomba.",
      "Albero secondo ISO 1219-1: collegamento meccanico come doppia linea, ad es. tra motore e pompa.",
      "Arbre selon l'ISO 1219-1 : liaison mécanique en double trait, par ex. entre moteur et pompe."),
    T("Welle, Antriebswelle, Schaft, mechanische Verbindung, Drehrichtung, ISO 1219",
      "shaft, drive shaft, mechanical connection, rotation, ISO 1219",
      "eje, árbol de transmisión, unión mecánica, sentido de giro, ISO 1219",
      "albero, albero di trasmissione, collegamento meccanico, senso di rotazione, ISO 1219",
      "arbre, arbre d'entraînement, liaison mécanique, sens de rotation, ISO 1219"),
    [(0, 5, "L"), (30, 5, "R")],
    [line((0, 4.2), (30, 4.2)), line((0, 5.8), (30, 5.8))]
    + arc_arrow((13.5, 0.8), (16, 5), (13.5, 9.2), "1", show="User.Rotation=1")
    + arc_arrow((13.5, 0.8), (16, 5), (13.5, 9.2), "10", show="User.Rotation=2"),
    text="top", choices=[ROTATION], categories="Fluid;Line",
    comment="Welle (ISO 1219-1): Doppellinie (1,6 mm Abstand), Drehrichtung als Bogenpfeil quer darüber (Kontextmenü);\n"
            "Verbindungspunkte an den Enden.  Visio: Schaft.",
))

add(Sym(
    "Rod", "rod", 30, 10,
    T("Stange", "Rod", "Varilla", "Asta", "Tige"),
    T("Stange nach ISO 1219-1: mechanische Verbindung für Schub und Zug, etwa eine Kolbenstange oder ein Gestänge.",
      "Rod to ISO 1219-1: a mechanical connection for push and pull, e.g. a piston rod or a linkage.",
      "Varilla según ISO 1219-1: unión mecánica de empuje y tracción, p. ej. un vástago o una varillaje.",
      "Asta secondo ISO 1219-1: collegamento meccanico di spinta e trazione, ad es. uno stelo o un tirante.",
      "Tige selon l'ISO 1219-1 : liaison mécanique en poussée et traction, par ex. une tige de piston ou une tringlerie."),
    T("Stange, Stab, Gestänge, Kolbenstange, mechanische Verbindung, ISO 1219",
      "rod, bar, linkage, piston rod, mechanical connection, ISO 1219",
      "varilla, barra, varillaje, vástago, unión mecánica, ISO 1219",
      "asta, barra, tirante, stelo, collegamento meccanico, ISO 1219",
      "tige, barre, tringlerie, tige de piston, liaison mécanique, ISO 1219"),
    [(0, 5, "L"), (30, 5, "R")], [rect(0, 4, 30, 6)],
    text="top", categories="Fluid;Line",
    comment="Stange (ISO 1219-1): schmales Rechteck 2 mm (wie die Kolbenstange der Norm), anders als die offene Doppellinie\n"
            "der Welle; Verbindungspunkte an den Enden.  Visio: Stab.",
))

add(Sym(
    "Closed port", "closed_port", 10, 10,
    T("Gesperrter Anschluss", "Closed port", "Conexión cerrada", "Connessione chiusa", "Orifice fermé"),
    T("Gesperrter Weg oder Anschluss nach ISO 1219-1: das Sperrzeichen (T) am Ende einer Leitung oder in einem Schaltfeld.",
      "Closed path or port to ISO 1219-1: the blocking sign (T) at the end of a line or in a switching position.",
      "Vía o conexión cerrada según ISO 1219-1: el signo de bloqueo (T) al final de una línea o en una casilla.",
      "Via o connessione chiusa secondo ISO 1219-1: il segno di blocco (T) alla fine di una linea o in una casella.",
      "Voie ou orifice fermé selon l'ISO 1219-1 : le signe de blocage (T) au bout d'une conduite ou dans une case."),
    T("gesperrter Weg, gesperrter Anschluss, Sperre, Verschluss, Stopfen, ISO 1219",
      "closed path, closed port, blocked, plug, stop, ISO 1219",
      "vía cerrada, conexión cerrada, bloqueo, tapón, ISO 1219",
      "via chiusa, connessione chiusa, blocco, tappo, ISO 1219",
      "voie fermée, orifice fermé, blocage, bouchon, ISO 1219"),
    [(5, 0, "D")], [line((5, 0), (5, 6)), line((2, 6), (8, 6))],
    text="right", categories="Fluid;Line",
    comment="Gesperrter Weg (ISO 1219-1): Stich 6 mm mit Querstrich 6 mm, Anschluss unten (gedreht in jede Lage).\n"
            "Visio: Geschl. Pfad, Geschl. Pfad (2).",
))

add(Sym(
    "Restriction", "restriction", 20, 10,
    T("Drosselstelle", "Restriction", "Restricción", "Strozzatura", "Restriction"),
    T("Drosselstelle in einer Leitung nach ISO 1219-1, Drossel oder Blende; setzt sich in die Leitung, auf die sie fällt.",
      "Restriction in a line to ISO 1219-1, throttle or orifice; sits in the line it is dropped on.",
      "Restricción en una línea según ISO 1219-1, estrangulador o diafragma; se inserta en la línea sobre la que cae.",
      "Strozzatura in una linea secondo ISO 1219-1, strozzatore o diaframma; si inserisce nella linea su cui cade.",
      "Restriction dans une conduite selon l'ISO 1219-1, étrangleur ou diaphragme ; s'insère dans la ligne où elle est déposée."),
    T("Drosselstelle, Drossel, Blende, Düse, Reduzierung, Querschnittsverengung, ISO 1219",
      "restriction, throttle, orifice, nozzle, reduction, ISO 1219",
      "restricción, estrangulador, diafragma, boquilla, ISO 1219",
      "strozzatura, strozzatore, diaframma, ugello, ISO 1219",
      "restriction, étrangleur, diaphragme, buse, réduction, ISO 1219"),
    inline_pins(20, 10),
    [line((0, 5), (20, 5))] + throttle(10, 5, show="User.Restriction=0")
    + orifice(10, 5, show="User.Restriction=1"),
    text="top", choices=[RESTRICTION], kind="inline", categories="Fluid;Line",
    comment="Drosselstelle (ISO 1219-1): Drossel (zwei Bögen) oder Blende (zwei Spitzen) auf der durchgehenden Leitung\n"
            "(Kontextmenü).  Visio: Reduzierung.",
))

add(Sym(
    "Temperature mark", "temperature_mark", 10, 10,
    T("Temperaturkennzeichen", "Temperature mark", "Marca de temperatura", "Segno di temperatura", "Marque de température"),
    T("Temperaturkennzeichen nach ISO 1219-1: Strich mit Punkt, legen Sie es in ein Symbol, das Temperatur misst oder regelt.",
      "Temperature mark to ISO 1219-1: a stroke with a dot; put it into a symbol that measures or controls temperature.",
      "Marca de temperatura según ISO 1219-1: un trazo con un punto; colóquela en un símbolo que mide o regula la temperatura.",
      "Segno di temperatura secondo ISO 1219-1: un tratto con un punto; mettilo in un simbolo che misura o regola la temperatura.",
      "Marque de température selon l'ISO 1219-1 : un trait avec un point ; placez-la dans un symbole qui mesure ou règle la température."),
    T("Temperatur, Temperaturkennzeichen, Thermometer, Thermostat, Kennzeichen, ISO 1219",
      "temperature, temperature mark, thermometer, thermostat, mark, ISO 1219",
      "temperatura, marca de temperatura, termómetro, termostato, ISO 1219",
      "temperatura, segno di temperatura, termometro, termostato, ISO 1219",
      "température, marque de température, thermomètre, thermostat, ISO 1219"),
    [], [line((5, 9), (5, 4)), circle(5, 3.2, 1.0, kind="ink")],
    text="right", categories="Fluid;Line",
    comment="Temperaturkennzeichen (ISO 1219-1): senkrechter Strich 5 mm mit vollem Punkt Ø 2 mm.  Visio: Temperatur.",
))

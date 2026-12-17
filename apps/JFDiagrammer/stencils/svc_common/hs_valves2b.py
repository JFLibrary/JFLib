# hs_valves2b.py -- (JD44) the masters of "Rohre und Ventile – Ventile 2" (stencils/piping_valves2,
# SH-204) for make_services.py, second part: the rest of Visio's list, one master per Visio shape, each
# the valve with actuator of pv_actuators.py dropped with its own actuator (ISO 10628-2, ISA 5.1); the
# actuator, the body and the arrow "adjustable" are variants in the context menu.  They sit in the
# pipe they are dropped on.

from make_pid import T
import pv_actuators as A

SYMBOLS = []


def add(nameu, file, names, desc, keywords, actuator, comment, adjustable=0):
    SYMBOLS.append(A.actuated(nameu, file, names, desc, keywords, actuator, comment, adjustable))


add("Building valve body", "valve_body",
    T("Ventilkörper", "Valve body", "Cuerpo de válvula", "Corpo valvola", "Corps de vanne"),
    T("Durchgangsventil allgemein nach ISO 10628-2 ohne Antrieb: der Körper, dem ein Antrieb gegeben werden kann.",
      "General straight-through valve to ISO 10628-2 without an actuator: the body, to which an actuator can be given.",
      "Válvula de paso recto general según ISO 10628-2 sin accionamiento: el cuerpo, al que se puede dar un accionamiento.",
      "Valvola a passaggio diritto generica secondo ISO 10628-2 senza attuatore: il corpo, a cui si può dare un attuatore.",
      "Robinet droit général selon l'ISO 10628-2 sans actionneur : le corps, auquel on peut donner un actionneur."),
    T("Ventilkörper, Durchgangsventil, Reihen-Ventil, Armatur, Absperrarmatur", "valve body, in-line valve, straight-through valve, valve",
      "cuerpo de válvula, válvula en línea", "corpo valvola, valvola in linea", "corps de vanne, robinet droit"),
    A.NONE,
    "Ventilkörper (SH-204, Visio: Reihen-Ventil): Antrieb Ohne; Punkt 3 in der Mitte des Körpers.")
add("Building electric valve", "electric_valve",
    T("Ventil mit Elektroantrieb", "Electrically actuated valve", "Válvula con actuador eléctrico", "Valvola con attuatore elettrico",
      "Vanne à actionneur électrique"),
    T("Ventil mit elektrischem Stellantrieb (etwa elektrothermisch): über der Armatur der Kasten mit E.",
      "Valve with an electric actuator (e.g. thermoelectric): the box with E above the valve.",
      "Válvula con actuador eléctrico (p. ej. electrotérmico): el recuadro con E sobre la válvula.",
      "Valvola con attuatore elettrico (ad es. elettrotermico): il riquadro con E sopra la valvola.",
      "Vanne à actionneur électrique (p. ex. électrothermique) : le cadre avec E au-dessus de la vanne."),
    T("Elektrisch, Elektroantrieb, Stellantrieb, elektrothermisch, Thermoantrieb, E", "electric, electric actuator, thermoelectric actuator, E",
      "eléctrico, actuador eléctrico, electrotérmico", "elettrico, attuatore elettrico, elettrotermico", "électrique, actionneur électrique, électrothermique"),
    A.ELECTRIC,
    "Ventil mit Elektroantrieb (SH-204, Visio: Elektrisch): Antrieb Elektrisch (Kasten mit E; Deutung: elektrischer\n"
    "Stellantrieb, den Elektromotor zeigt der Kreis mit M, Visio: Motorelement).")
add("Building load valve", "load_valve",
    T("Ventil mit Lastgewicht", "Dead weight loaded valve", "Válvula con peso muerto", "Valvola a peso diretto", "Vanne à poids mort"),
    T("Ventil, das ein Lastgewicht auf der Spindel schließt: über der Armatur der volle Block.",
      "Valve closed by a dead weight on its spindle: the solid block above the valve.",
      "Válvula cerrada por un peso muerto sobre el husillo: el bloque lleno sobre la válvula.",
      "Valvola chiusa da un peso diretto sullo stelo: il blocco pieno sopra la valvola.",
      "Vanne fermée par un poids mort sur sa tige : le bloc plein au-dessus de la vanne."),
    T("Lastgewicht, statisch geladen, Gewicht, Last, gewichtsbelastet", "dead weight, statically loaded, weight loaded, load",
      "peso muerto, carga estática", "peso diretto, carico statico", "poids mort, charge statique"),
    A.LOAD,
    "Ventil mit Lastgewicht (SH-204, Visio: Statisch geladen): Antrieb Lastgewicht (voller Block auf der Spindel; Deutung).")
add("Building spring valve", "spring_valve",
    T("Ventil mit Federantrieb", "Spring loaded valve", "Válvula con resorte", "Valvola a molla", "Vanne à ressort"),
    T("Ventil, das eine Feder schließt oder öffnet, nach ISO 10628-2: über der Armatur die Feder als Zickzack.",
      "Valve closed or opened by a spring to ISO 10628-2: the spring as a zigzag above the valve.",
      "Válvula cerrada o abierta por un muelle según ISO 10628-2: el muelle en zigzag sobre la válvula.",
      "Valvola chiusa o aperta da una molla secondo ISO 10628-2: la molla a zigzag sopra la valvola.",
      "Vanne fermée ou ouverte par un ressort selon l'ISO 10628-2 : le ressort en zigzag au-dessus de la vanne."),
    T("Feder, Federantrieb, federbelastet, federbetrieben", "spring, spring loaded, spring operated, spring return",
      "muelle, resorte, cargado por muelle", "molla, caricata a molla", "ressort, à ressort"),
    A.SPRING,
    "Ventil mit Federantrieb (SH-204, Visio: Federbetrieben): Antrieb Feder (Zickzack bis an den oberen Rand).")
add("Building remote valve", "remote_valve",
    T("Ferngesteuertes Ventil", "Remote operated valve", "Válvula telecomandada", "Valvola telecomandata", "Vanne télécommandée"),
    T("Ventil, dessen Antrieb aus der Ferne betätigt wird: im Kasten des Antriebs der Zickzackpfeil des Signals.",
      "Valve whose actuator is operated from afar: the zigzag arrow of the signal in the actuator's box.",
      "Válvula cuyo accionamiento se maneja a distancia: en el recuadro del accionamiento la flecha en zigzag de la señal.",
      "Valvola il cui attuatore è comandato a distanza: nel riquadro dell'attuatore la freccia a zigzag del segnale.",
      "Vanne dont l'actionneur est commandé à distance : dans le cadre de l'actionneur la flèche en zigzag du signal."),
    T("Ferngesteuert, Fernsteuerung, Fernbetätigung, Fernantrieb", "remote operated, remote control, remote actuator",
      "telecomandada, control remoto", "telecomandata, comando a distanza", "télécommandée, commande à distance"),
    A.REMOTE,
    "Ferngesteuertes Ventil (SH-204, Visio: Fernsteuerung): Antrieb Fernbetätigt (Kasten mit dem Zickzackpfeil des\n"
    "Signals aus der Ferne; Deutung).")
add("Building chain valve", "chain_valve",
    T("Ventil mit Kettenrad", "Chain wheel operated valve", "Válvula con rueda de cadena", "Valvola con volantino a catena",
      "Vanne à volant à chaîne"),
    T("Hochliegendes Ventil mit Kettenrad: das Rad über der Armatur, die Kette hängt herab.",
      "Valve mounted high with a chain wheel: the wheel above the valve, the chain hanging down.",
      "Válvula elevada con rueda de cadena: la rueda sobre la válvula, la cadena colgando.",
      "Valvola in quota con volantino a catena: la ruota sopra la valvola, la catena pendente.",
      "Vanne en hauteur à volant à chaîne : la roue au-dessus de la vanne, la chaîne pendante."),
    T("Kettenrad, Kette, kettengesteuert, Handrad", "chain wheel, chain operated, chainwheel, handwheel",
      "rueda de cadena, cadena", "volantino a catena, catena", "volant à chaîne, chaîne"),
    A.CHAIN,
    "Ventil mit Kettenrad (SH-204, Visio: Ketten gesteuert): Antrieb Kettenrad (Kreis mit Nabe, Kette gestrichelt; Deutung).")
add("Building gear valve", "gear_valve",
    T("Ventil mit Getriebe", "Gear operated valve", "Válvula con reductor", "Valvola con riduttore", "Vanne à réducteur"),
    T("Ventil mit Getriebe und Handrad: der Getriebekasten über der Armatur, das Handrad seitlich.",
      "Valve with a gearbox and handwheel: the gearbox above the valve, the handwheel at the side.",
      "Válvula con reductor y volante: la caja del reductor sobre la válvula, el volante al lado.",
      "Valvola con riduttore e volantino: la scatola del riduttore sopra la valvola, il volantino a lato.",
      "Vanne à réducteur et volant : le boîtier au-dessus de la vanne, le volant sur le côté."),
    T("Getriebe, getriebegesteuert, Handrad, Schneckengetriebe", "gear operated, gearbox, handwheel, worm gear",
      "reductor, volante", "riduttore, volantino", "réducteur, volant"),
    A.GEAR,
    "Ventil mit Getriebe (SH-204, Visio: Getriebegesteuert): Antrieb Getriebe mit Handrad (Deutung).")
add("Building weight valve", "weight_valve",
    T("Gewichtsbelastetes Ventil", "Lever and weight valve", "Válvula de contrapeso", "Valvola a contrappeso", "Vanne à contrepoids"),
    T("Ventil mit Hebel und Gewicht nach ISO 10628-2: der Hebel auf einem Lager, das Gewicht als volle Kugel.",
      "Valve with lever and weight to ISO 10628-2: the lever on a bearing, the weight as a solid ball.",
      "Válvula de palanca y contrapeso según ISO 10628-2: la palanca sobre un apoyo, el peso como bola llena.",
      "Valvola a leva e contrappeso secondo ISO 10628-2: la leva su un supporto, il peso come sfera piena.",
      "Vanne à levier et contrepoids selon l'ISO 10628-2 : le levier sur un appui, le poids en boule pleine."),
    T("Gewicht, Gewichtsteuerung, gewichtsbelastet, Hebel, Kontergewicht", "weight, lever, weight loaded, counterweight",
      "contrapeso, palanca", "contrappeso, leva", "contrepoids, levier"),
    A.WEIGHT,
    "Gewichtsbelastetes Ventil (SH-204, Visio: Gewichtsteuerung): Antrieb Gewicht mit Hebel; Punkt 3 am Spindelkopf.")
add("Building float actuated valve", "float_actuated_valve",
    T("Ventil mit Schwimmer", "Float actuated valve", "Válvula de flotador", "Valvola a galleggiante", "Vanne à flotteur"),
    T("Ventil, das ein Schwimmer am Hebel betätigt, nach ISO 10628-2.",
      "Valve operated by a float on a lever to ISO 10628-2.",
      "Válvula accionada por un flotador en una palanca según ISO 10628-2.",
      "Valvola azionata da un galleggiante su una leva secondo ISO 10628-2.",
      "Vanne actionnée par un flotteur sur un levier selon l'ISO 10628-2."),
    T("Schwimmer, Schwimmerventil, Niveau, Füllstand", "float, float valve, level, ball cock",
      "flotador, nivel", "galleggiante, livello", "flotteur, niveau"),
    A.FLOAT,
    "Ventil mit Schwimmer (SH-204, Visio: Schwimmer…): Antrieb Schwimmer; Punkt 3 am Spindelkopf.  Das selbsttätige\n"
    "Schwimmerventil ohne Wahl des Antriebs ist JD38s, in Ventile 1.")
add("Building piston valve", "piston_valve",
    T("Ventil mit Kolbenantrieb", "Piston actuated valve", "Válvula con actuador de pistón", "Valvola con attuatore a pistone",
      "Vanne à vérin"),
    T("Ventil mit Kolbenantrieb nach ISA 5.1: über der Armatur der Zylinder mit dem Kolben.",
      "Valve with a piston actuator to ISA 5.1: the cylinder with its piston above the valve.",
      "Válvula con actuador de pistón según ISA 5.1: el cilindro con su pistón sobre la válvula.",
      "Valvola con attuatore a pistone secondo ISA 5.1: il cilindro con il pistone sopra la valvola.",
      "Vanne à vérin selon l'ISA 5.1 : le cylindre avec son piston au-dessus de la vanne."),
    T("Kolben, Kolbenantrieb, Zylinder, Puffer, Kolbenventil", "piston, piston actuator, cylinder, pneumatic cylinder",
      "pistón, cilindro", "pistone, cilindro", "piston, vérin"),
    A.PISTON,
    "Ventil mit Kolbenantrieb (SH-204, Visio: Puffer-/Kolbenventil): Antrieb Kolben (JD38).")
add("Building quick acting valve", "quick_acting_valve",
    T("Schnellschlussventil", "Quick-acting valve", "Válvula de cierre rápido", "Valvola a chiusura rapida", "Vanne à fermeture rapide"),
    T("Schnell öffnendes oder schließendes Ventil mit Hebel: der Hebel auf dem Spindelkopf, eine Vierteldrehung.",
      "Quick-opening or quick-closing valve with a lever: the lever on the spindle head, a quarter turn.",
      "Válvula de apertura o cierre rápido con palanca: la palanca sobre el husillo, un cuarto de vuelta.",
      "Valvola ad apertura o chiusura rapida con leva: la leva sullo stelo, un quarto di giro.",
      "Vanne à ouverture ou fermeture rapide à levier : le levier sur la tige, un quart de tour."),
    T("Schnellschluss, schnell öffnend, schnell schließend, Hebel, Schnellschlussventil", "quick-acting, quick-opening, quick-closing, lever",
      "cierre rápido, apertura rápida, palanca", "chiusura rapida, apertura rapida, leva", "fermeture rapide, ouverture rapide, levier"),
    A.QUICK,
    "Schnellschlussventil (SH-204, Visio: Schnell öffnend/schließend): Antrieb Schnellschlusshebel (Deutung); Punkt 3 am\n"
    "Hebelende in der Ecke.")
add("Building linkage valve", "linkage_valve",
    T("Ventil mit Gestänge", "Linkage operated valve", "Válvula con varillaje", "Valvola a leveraggio", "Vanne à tringlerie"),
    T("Ventil, das über ein Gestänge von einem anderen Gerät betätigt wird: Kurbel und Stange mit den Gelenken.",
      "Valve operated through a linkage from another device: crank and rod with their joints.",
      "Válvula accionada por un varillaje desde otro aparato: manivela y varilla con sus articulaciones.",
      "Valvola azionata tramite un leveraggio da un altro apparecchio: manovella e asta con le articolazioni.",
      "Vanne actionnée par une tringlerie depuis un autre appareil : manivelle et tige avec leurs articulations."),
    T("Gestänge, Verbindung, mechanisch, Kurbel, Verbindungsantrieb", "linkage, mechanical link, crank, rod",
      "varillaje, enlace mecánico", "leveraggio, collegamento meccanico", "tringlerie, liaison mécanique"),
    A.LINKAGE,
    "Ventil mit Gestänge (SH-204, Visio: Verbindung…): Antrieb Gestänge (Deutung nach ISA 5.1s mechanischer Verbindung);\n"
    "Punkt 3 oben an der Stange.")
add("Building regulating valve", "regulating_valve",
    T("Regelventil", "Regulating valve", "Válvula de regulación", "Valvola di regolazione", "Vanne de réglage"),
    T("Einstellbares Ventil (Regel- oder Regulierventil): der Pfeil schräg durch den Körper; ein Antrieb kann gewählt werden.",
      "Adjustable valve (control or regulating valve): the arrow across the body; an actuator can be chosen.",
      "Válvula regulable (de control o de regulación): la flecha oblicua sobre el cuerpo; se puede elegir un accionamiento.",
      "Valvola regolabile (di controllo o di taratura): la freccia obliqua sul corpo; si può scegliere un attuatore.",
      "Vanne réglable (de régulation ou de réglage) : la flèche oblique sur le corps ; un actionneur peut être choisi."),
    T("Regelventil, Regulierventil, Regulieren, einstellbar, Strangregulierventil", "regulating valve, control valve, adjustable, balancing valve",
      "válvula de regulación, regulable, equilibrado", "valvola di regolazione, regolabile, bilanciamento", "vanne de réglage, réglable, équilibrage"),
    A.NONE,
    "Regelventil (SH-204, Visio: Regulieren): Antrieb Ohne, Einstellbar an (Pfeil schräg durch den Körper wie das\n"
    "„einstellbar“ der Schaltzeichen; Deutung).",
    adjustable=1)

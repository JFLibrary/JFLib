# sym_fluid_valves2.py -- (JD41) the masters of "Fluidtechnik – Ventile" (stencils/fluid_valves, SH-081)
# for make_mech.py, second part: the other directional control valves (2/2, 4/2, 4/3) from
# fluid.valve(), flow control valves (throttle, flow control, flow divider), shut-off valve, quick
# coupling, quick exhaust valve, pilot-operated non-return valve and the pressure valves (relief,
# regulator) after ISO 1219-1, drawn anew.
#
# Directional control valves as in sym_fluid_valves.py: 20 mm squares, ports on the rest position,
# numbered after ISO 5599-3, connection points in the order of the port numbers, then the pilot ports.
#
# Inline valves (kind "inline") sit in a line: point 1 inlet (left), point 2 outlet (right), both on
# the middle line, on the 5 mm grid; further ports (pilot, exhaust) follow as points 3 ...  Pressure
# valves lie with the flow from left to right, the spring at the top and the pilot line from below
# (ISO 1219-1 turned by 90 degrees, so that they sit in a horizontal line).

from make_pid import T, Sym, Choice, line, rect, circle, path
from fluid import valve, flow, spring_v, dashed, adjustable, inline_pins, triangle_to, arrowhead, orifice, mirror
from sym_fluid_valves import B, U, REST, SPRUNG, THR, check, throttle

SYMBOLS = []


def add(s):
    SYMBOLS.append(s)
    return s


def yes_no(choice, default):
    """a yes/no choice of another master with its own preset"""
    return Choice(choice.name, choice.label, choice.prompt, None, default, choice.menu)


# ---------------------------------------------------------------- 2/2 directional valve
# normally closed: left (actuated) 1→2; right (rest) 1 and 2 blocked; open: the squares swapped
NC_22 = ([("a", B(10), U(10))], [("x", B(10)), ("x", U(10))])
add(valve(
    "2/2-way valve", "valve_2_2",
    T("2/2-Wegeventil", "2/2-way valve", "Válvula 2/2 vías", "Valvola 2/2 vie", "Distributeur 2/2"),
    T("2/2-Wegeventil nach ISO 1219-1: zwei Anschlüsse, zwei Schaltstellungen, sperrt oder öffnet einen Weg.",
      "2/2-way directional valve to ISO 1219-1: two ports, two positions, it blocks or opens one path.",
      "Válvula distribuidora 2/2 según ISO 1219-1: dos conexiones, dos posiciones, cierra o abre un paso.",
      "Valvola distributrice 2/2 secondo ISO 1219-1: due connessioni, due posizioni, chiude o apre un passaggio.",
      "Distributeur 2/2 selon l'ISO 1219-1 : deux orifices, deux positions, il ferme ou ouvre un passage."),
    T("2/2-Wegeventil, Wegeventil, Sperrventil, Magnetventil, Ventil, Pneumatik, Hydraulik, ISO 1219",
      "2/2-way valve, directional control valve, on-off valve, solenoid valve, valve, pneumatics, ISO 1219",
      "válvula 2/2, válvula distribuidora, válvula todo-nada, electroválvula, neumática, ISO 1219",
      "valvola 2/2, valvola distributrice, valvola on-off, elettrovalvola, pneumatica, ISO 1219",
      "distributeur 2/2, distributeur, vanne tout-ou-rien, électrodistributeur, pneumatique, ISO 1219"),
    2, 2, [[NC_22[0], NC_22[1]], [NC_22[1], NC_22[0]]], 1, "solenoid", "spring", ("12", "10"),
    "2/2-Wegeventil (ISO 1219-1): Anschluss 1 unten, 2 oben auf dem rechten Feld (Ruhestellung, Federseite).\n"
    "Ruhestellung gesperrt (NC): rechts beide gesperrt, links 1→2; offen (NO): die Felder getauscht.  Voreingestellt\n"
    "Elektromagnet links, Feder rechts.  Visio: 2/2-Ventil.",
    state=REST,
))

# ---------------------------------------------------------------- 4/2 directional valve
add(valve(
    "4/2-way valve", "valve_4_2",
    T("4/2-Wegeventil", "4/2-way valve", "Válvula 4/2 vías", "Valvola 4/2 vie", "Distributeur 4/2"),
    T("4/2-Wegeventil nach ISO 1219-1: vier Anschlüsse, zwei Schaltstellungen, etwa für doppelt wirkende Zylinder.",
      "4/2-way directional valve to ISO 1219-1: four ports, two positions, e.g. for double-acting cylinders.",
      "Válvula distribuidora 4/2 según ISO 1219-1: cuatro conexiones, dos posiciones, p. ej. para cilindros de doble efecto.",
      "Valvola distributrice 4/2 secondo ISO 1219-1: quattro connessioni, due posizioni, ad es. per cilindri a doppio effetto.",
      "Distributeur 4/2 selon l'ISO 1219-1 : quatre orifices, deux positions, par ex. pour vérins double effet."),
    T("4/2-Wegeventil, Wegeventil, Magnetventil, Ventil, Hydraulik, Pneumatik, ISO 1219",
      "4/2-way valve, directional control valve, solenoid valve, valve, hydraulics, pneumatics, ISO 1219",
      "válvula 4/2, válvula distribuidora, electroválvula, válvula, hidráulica, neumática, ISO 1219",
      "valvola 4/2, valvola distributrice, elettrovalvola, valvola, oleodinamica, pneumatica, ISO 1219",
      "distributeur 4/2, distributeur, électrodistributeur, valve, hydraulique, pneumatique, ISO 1219"),
    2, 4,
    # left (actuated): 1→4, 2→3 side by side; right (rest): 1→2, 4→3 crossed
    [[("a", B(5), U(5)), ("a", U(15), B(15))],
     [("a", B(5), U(15)), ("a", U(5), B(15))]],
    1, "solenoid", "spring", ("14", "12"),
    "4/2-Wegeventil (ISO 1219-1, Anschlüsse ISO 5599-3): unten 1 und 3, oben 4 und 2 auf dem rechten Feld.\n"
    "Rechts (Ruhe): 1→2, 4→3 gekreuzt; links: 1→4, 2→3.  Voreingestellt Elektromagnet links, Feder rechts.\n"
    "Visio: 4/2-Ventil.",
))

# ---------------------------------------------------------------- 4/3 directional valve
CENTRE_43 = Choice(
    "Centre", T("Mittelstellung", "Centre position", "Posición central", "Posizione centrale", "Position centrale"),
    T("Was die Mittelstellung verbindet (ISO 1219-1)", "What the centre position connects (ISO 1219-1)",
      "Lo que conecta la posición central (ISO 1219-1)", "Cosa collega la posizione centrale (ISO 1219-1)",
      "Ce que relie la position centrale (ISO 1219-1)"),
    [T("Gesperrt", "Closed", "Cerrada", "Chiusa", "Fermée"),
     T("Schwimmstellung (2, 4 → 3)", "Float (2, 4 → 3)", "Flotante (2, 4 → 3)", "Flottante (2, 4 → 3)", "Flottante (2, 4 → 3)"),
     T("Umlauf (1 → 3)", "Tandem (1 → 3)", "Tándem (1 → 3)", "Tandem (1 → 3)", "Tandem (1 → 3)"),
     T("Offen (alle verbunden)", "Open (all connected)", "Abierta (todas unidas)", "Aperta (tutte collegate)",
       "Ouverte (tous reliés)"),
     T("Belüftet (1 → 2, 4)", "Pressurized (1 → 2, 4)", "Presurizada (1 → 2, 4)", "In pressione (1 → 2, 4)",
       "Sous pression (1 → 2, 4)")], 0)

add(valve(
    "4/3-way valve", "valve_4_3",
    T("4/3-Wegeventil", "4/3-way valve", "Válvula 4/3 vías", "Valvola 4/3 vie", "Distributeur 4/3"),
    T("4/3-Wegeventil nach ISO 1219-1: vier Anschlüsse, drei Schaltstellungen, die Mittelstellung wählbar.",
      "4/3-way directional valve to ISO 1219-1: four ports, three positions, the centre position to choose.",
      "Válvula distribuidora 4/3 según ISO 1219-1: cuatro conexiones, tres posiciones, la posición central a elegir.",
      "Valvola distributrice 4/3 secondo ISO 1219-1: quattro connessioni, tre posizioni, la posizione centrale a scelta.",
      "Distributeur 4/3 selon l'ISO 1219-1 : quatre orifices, trois positions, la position centrale au choix."),
    T("4/3-Wegeventil, Wegeventil, Mittelstellung, Schwimmstellung, Umlaufstellung, Hydraulik, ISO 1219",
      "4/3-way valve, directional control valve, centre position, float centre, tandem centre, hydraulics, ISO 1219",
      "válvula 4/3, válvula distribuidora, posición central, centro flotante, centro tándem, hidráulica, ISO 1219",
      "valvola 4/3, valvola distributrice, posizione centrale, centro flottante, centro tandem, oleodinamica, ISO 1219",
      "distributeur 4/3, distributeur, position centrale, centre flottant, centre tandem, hydraulique, ISO 1219"),
    3, 4,
    [[("a", B(5), U(5)), ("a", U(15), B(15))],
     [[("x", B(5)), ("x", B(15)), ("x", U(5)), ("x", U(15))],
      [("j", [U(5), U(15), B(15)]), ("x", B(5))],
      [("j", [B(5), B(15)]), ("x", U(5)), ("x", U(15))],
      [("j", [B(5), B(15), U(5), U(15)])],
      [("j", [B(5), U(5), U(15)]), ("x", B(15))]],
     [("a", B(5), U(15)), ("a", U(5), B(15))]],
    1, "solenoid_spring", "solenoid_spring", ("14", "12"),
    "4/3-Wegeventil (ISO 1219-1, Anschlüsse ISO 5599-3): unten 1 und 3, oben 4 und 2 auf dem mittleren Feld.\n"
    "Links 1→4, 2→3; rechts 1→2, 4→3 gekreuzt; Mitte (Kontextmenü) gesperrt, Schwimmstellung (2, 4 und 3 verbunden,\n"
    "1 gesperrt), Umlauf (1 mit 3, 2 und 4 gesperrt), offen (alle verbunden) oder belüftet (1 mit 2 und 4, 3 gesperrt);\n"
    "Verbindungen in der Mitte mit Punkt, wo drei Linien zusammentreffen.  Voreingestellt federzentriert mit\n"
    "Elektromagneten auf beiden Seiten.  Visio: 4/3 Ventil.",
    state=CENTRE_43,
))

# ---------------------------------------------------------------- throttle valve
RESTRICTION = Choice(
    "Restriction", T("Drosselstelle", "Restriction", "Restricción", "Strozzatura", "Restriction"),
    T("Drossel (zwei Bögen, abhängig von der Viskosität) oder Blende (zwei Spitzen, weitgehend unabhängig davon), ISO 1219-1",
      "Throttle (two arcs, dependent on viscosity) or orifice (two points, largely independent of it), ISO 1219-1",
      "Estrangulador (dos arcos, depende de la viscosidad) o diafragma (dos puntas, casi independiente), ISO 1219-1",
      "Strozzatore (due archi, dipende dalla viscosità) o diaframma (due punte, quasi indipendente), ISO 1219-1",
      "Étrangleur (deux arcs, dépend de la viscosité) ou diaphragme (deux pointes, presque indépendant), ISO 1219-1"),
    [T("Drossel", "Throttle", "Estrangulador", "Strozzatore", "Étrangleur"),
     T("Blende", "Orifice", "Diafragma", "Diaframma", "Diaphragme")], 0)
ADJ_NO = yes_no(THR, 0)

add(Sym(
    "Throttle valve", "throttle_valve", 20, 20,
    T("Drosselventil", "Throttle valve", "Válvula de estrangulación", "Valvola di strozzamento", "Valve d'étranglement"),
    T("Drosselventil nach ISO 1219-1: drosselt den Durchfluss in beiden Richtungen; setzt sich in die Leitung, auf die es fällt.",
      "Throttle valve to ISO 1219-1: it restricts the flow in both directions; sits in the line it is dropped on.",
      "Válvula de estrangulación según ISO 1219-1: restringe el caudal en ambos sentidos; se inserta en la línea sobre la que cae.",
      "Valvola di strozzamento secondo ISO 1219-1: strozza il flusso nei due sensi; si inserisce nella linea su cui cade.",
      "Valve d'étranglement selon l'ISO 1219-1 : elle étrangle le débit dans les deux sens ; s'insère dans la ligne où elle est déposée."),
    T("Drosselventil, Drossel, Blende, Stromventil, Reduzierventil, Durchfluss, ISO 1219",
      "throttle valve, throttle, orifice, needle valve, flow control, restrictor, ISO 1219",
      "válvula de estrangulación, estrangulador, diafragma, regulación de caudal, ISO 1219",
      "valvola di strozzamento, strozzatore, diaframma, regolazione di portata, ISO 1219",
      "valve d'étranglement, étrangleur, diaphragme, régleur de débit, ISO 1219"),
    inline_pins(20, 20),
    [line((0, 10), (20, 10)), throttle(10, 10, show="User.Restriction=0"), orifice(10, 10, show="User.Restriction=1"),
     adjustable(4.5, 4.5, 15.5, 15.5, show="User.Adjustable=1")],
    text="top", choices=[RESTRICTION, ADJ_NO], kind="inline", categories="Fluid;Valve",
    comment="Drosselventil (ISO 1219-1): Drossel (zwei Bögen) oder Blende (zwei Spitzen) auf der durchgehenden Leitung,\n"
            "einstellbar mit dem Schrägpfeil (Kontextmenü, voreingestellt nicht einstellbar).  Visio: Reduzierve…",
))

# ---------------------------------------------------------------- shut-off valve
add(Sym(
    "Shut-off valve", "shutoff_valve", 20, 10,
    T("Absperrventil", "Shut-off valve", "Válvula de cierre", "Valvola di intercettazione", "Vanne d'arrêt"),
    T("Absperrventil nach ISO 1219-1 (vereinfacht): sperrt eine Leitung von Hand ab; setzt sich in die Leitung, auf die es fällt.",
      "Shut-off valve to ISO 1219-1 (simplified): it closes a line by hand; sits in the line it is dropped on.",
      "Válvula de cierre según ISO 1219-1 (simplificada): cierra una línea a mano; se inserta en la línea sobre la que cae.",
      "Valvola di intercettazione secondo ISO 1219-1 (semplificata): chiude una linea a mano; si inserisce nella linea su cui cade.",
      "Vanne d'arrêt selon l'ISO 1219-1 (simplifiée) : elle ferme une conduite à la main ; s'insère dans la ligne où elle est déposée."),
    T("Absperrventil, Absperrhahn, Absperrschieber, Kugelhahn, Hahn, Ventil, ISO 1219",
      "shut-off valve, stop valve, isolating valve, ball valve, cock, valve, ISO 1219",
      "válvula de cierre, llave de paso, válvula de aislamiento, grifo, ISO 1219",
      "valvola di intercettazione, rubinetto, valvola d'isolamento, saracinesca, ISO 1219",
      "vanne d'arrêt, robinet d'arrêt, vanne d'isolement, robinet, ISO 1219"),
    inline_pins(20, 10),
    [line((0, 5), (5, 5)), line((15, 5), (20, 5)),
     # two triangles, tip to tip (they touch in one point, no overlap)
     path([("M", 5, 1.5), ("L", 5, 8.5), ("L", 10, 5)], kind="body"),
     path([("M", 15, 1.5), ("L", 15, 8.5), ("L", 10, 5)], kind="body")],
    text="top", kind="inline", categories="Fluid;Valve",
    comment="Absperrventil (ISO 1219-1, vereinfachte Darstellung): zwei Dreiecke Spitze an Spitze in der Leitung.\n"
            "Visio: Absperrschi…",
))

# ---------------------------------------------------------------- flow control valve
add(Sym(
    "Flow control valve", "flow_control_valve", 30, 20,
    T("Stromregelventil", "Flow control valve", "Válvula reguladora de caudal", "Regolatore di portata", "Régulateur de débit"),
    T("Stromregelventil (2-Wege) nach ISO 1219-1: hält den Durchfluss von links nach rechts unabhängig vom Druck konstant; setzt sich in die Leitung.",
      "Flow control valve (2-way) to ISO 1219-1: it keeps the flow from left to right constant whatever the pressure; sits in the line.",
      "Válvula reguladora de caudal (2 vías) según ISO 1219-1: mantiene constante el caudal de izquierda a derecha sea cual sea la presión; se inserta en la línea.",
      "Regolatore di portata (2 vie) secondo ISO 1219-1: mantiene costante la portata da sinistra a destra indipendentemente dalla pressione; si inserisce nella linea.",
      "Régulateur de débit (2 voies) selon l'ISO 1219-1 : il maintient constant le débit de gauche à droite quelle que soit la pression ; s'insère dans la ligne."),
    T("Stromregelventil, Stromventil, Druckwaage, Durchfluss, Drossel, Blende, ISO 1219",
      "flow control valve, flow regulator, pressure compensated, flow, throttle, orifice, ISO 1219",
      "válvula reguladora de caudal, compensada en presión, caudal, estrangulador, ISO 1219",
      "regolatore di portata, compensato in pressione, portata, strozzatore, ISO 1219",
      "régulateur de débit, compensé en pression, débit, étrangleur, diaphragme, ISO 1219"),
    inline_pins(30, 20),
    [rect(5, 2, 25, 18), line((0, 10), (30, 10)),
     throttle(13, 10, show="User.Restriction=0"), orifice(13, 10, show="User.Restriction=1"),
     adjustable(8, 5, 18, 15, show="User.Adjustable=1"),
     # the arrow of the pressure compensator: the flow direction it regulates
     arrowhead((22.5, 10), (19, 10), length=2.4, width=2.2)],
    text="top", choices=[RESTRICTION, THR], kind="inline", categories="Fluid;Valve",
    comment="Stromregelventil 2-Wege (ISO 1219-1): Gehäuse 20 x 16 mm, darin die durchgehende Leitung mit Drossel oder Blende\n"
            "(Kontextmenü; Blende = weitgehend viskositätsunabhängig), Schrägpfeil einstellbar, Pfeilspitze der Druckwaage in\n"
            "Strömungsrichtung.  Visio: Strömungs…",
))

# ---------------------------------------------------------------- flow divider
DIVIDER = Choice(
    "Function", T("Funktion", "Function", "Función", "Funzione", "Fonction"),
    T("Nur teilen oder teilen und zusammenführen (Pfeile in beide Richtungen)",
      "Divide only, or divide and combine (arrows both ways)",
      "Solo dividir, o dividir y combinar (flechas en ambos sentidos)",
      "Solo dividere, o dividere e unire (frecce nei due sensi)",
      "Diviser seulement, ou diviser et réunir (flèches dans les deux sens)"),
    [T("Stromteiler", "Flow divider", "Divisor de caudal", "Divisore di flusso", "Diviseur de débit"),
     T("Stromteiler und -summierer", "Flow divider and combiner", "Divisor y combinador de caudal",
       "Divisore e combinatore di flusso", "Diviseur-combineur de débit")], 0)

add(Sym(
    "Flow divider", "flow_divider", 30, 30,
    T("Stromteilventil", "Flow divider", "Divisor de caudal", "Divisore di flusso", "Diviseur de débit"),
    T("Stromteilventil nach ISO 1219-1: teilt den Zufluss unten auf zwei Abflüsse oben auf.",
      "Flow divider to ISO 1219-1: it splits the inflow at the bottom into two outflows at the top.",
      "Divisor de caudal según ISO 1219-1: reparte el caudal de entrada inferior en dos salidas superiores.",
      "Divisore di flusso secondo ISO 1219-1: divide il flusso in ingresso in basso in due uscite in alto.",
      "Diviseur de débit selon l'ISO 1219-1 : il partage le débit d'entrée en bas entre deux sorties en haut."),
    T("Stromteilventil, Stromteiler, Mengenteiler, Stromsummierer, Gleichlauf, Hydraulik, ISO 1219",
      "flow divider, flow divider valve, flow combiner, synchronisation, hydraulics, ISO 1219",
      "divisor de caudal, válvula divisora, combinador, sincronización, hidráulica, ISO 1219",
      "divisore di flusso, valvola divisoria, combinatore, sincronismo, oleodinamica, ISO 1219",
      "diviseur de débit, valve diviseuse, combineur, synchronisation, hydraulique, ISO 1219"),
    [(15, 0, "D"), (10, 30, "U"), (20, 30, "U")],
    [rect(5, 5, 25, 25), line((15, 0), (15, 8)), line((10, 30), (10, 8), (20, 8), (20, 30)),
     circle(15, 8, 0.8, kind="ink"),
     orifice(10, 16, vertical=True), orifice(20, 16, vertical=True),
     arrowhead((10, 23.5), (10, 20), length=2.4, width=2.0), arrowhead((20, 23.5), (20, 20), length=2.4, width=2.0),
     arrowhead((10, 10.5), (10, 14), length=2.4, width=2.0, show="User.Function=1"),
     arrowhead((20, 10.5), (20, 14), length=2.4, width=2.0, show="User.Function=1")],
    text="right", choices=[DIVIDER], categories="Fluid;Valve",
    comment="Stromteilventil (ISO 1219-1): Gehäuse 20 mm, Zufluss unten (Punkt 1), zwei Blenden in den Zweigen zu den\n"
            "Abflüssen oben (Punkte 2 und 3), Pfeile in Strömungsrichtung; als Teiler und Summierer mit Pfeilen in beide\n"
            "Richtungen (Kontextmenü).  Visio: Strömungst…",
))

# ---------------------------------------------------------------- quick coupling
COUPLED = Choice(
    "State", T("Zustand", "State", "Estado", "Stato", "État"),
    T("Gekuppelt (beide Hälften verbunden) oder getrennt", "Coupled (both halves joined) or uncoupled",
      "Acoplado (ambas mitades unidas) o desacoplado", "Accoppiato (le due metà unite) o separato",
      "Accouplé (les deux moitiés réunies) ou désaccouplé"),
    [T("Gekuppelt", "Coupled", "Acoplado", "Accoppiato", "Accouplé"),
     T("Getrennt", "Uncoupled", "Desacoplado", "Separato", "Désaccouplé")], 0)
SEALING = Choice(
    "Check", T("Selbstabsperrend", "Self-sealing", "Autoobturante", "Autobloccante", "Autobturant"),
    T("Ja: in beiden Hälften ein Rückschlagventil, das beim Trennen schließt",
      "Yes: a non-return valve in both halves that closes when uncoupled",
      "Sí: una válvula antirretorno en cada mitad que se cierra al desacoplar",
      "Sì: una valvola di non ritorno in ogni metà che si chiude alla separazione",
      "Oui : un clapet dans chaque moitié qui se ferme au désaccouplement"),
    None, 0, T("Mit Rückschlagventilen", "With non-return valves", "Con antirretornos", "Con valvole di non ritorno",
               "Avec clapets"))


def half(show_check, show_open):
    """the left half of a quick coupling: the seat as a V with its tip at x 12.5, the line from x 0;
    with a check the ball in the seat"""
    return [line((10, 7.5), (12.5, 5), (10, 2.5)),
            line((0, 5), (12.5, 5), show=show_open), line((0, 5), (8.64, 5), show=show_check),
            circle(10.24, 5, 1.6, kind="line", show=show_check)]


add(Sym(
    "Quick coupling", "quick_coupling", 30, 10,
    T("Schnellkupplung", "Quick coupling", "Acoplamiento rápido", "Innesto rapido", "Raccord rapide"),
    T("Schnellkupplung nach ISO 1219-1, gekuppelt oder getrennt, auf Wunsch selbstabsperrend; setzt sich in die Leitung, auf die sie fällt.",
      "Quick coupling to ISO 1219-1, coupled or uncoupled, self-sealing if chosen; sits in the line it is dropped on.",
      "Acoplamiento rápido según ISO 1219-1, acoplado o desacoplado, autoobturante si se desea; se inserta en la línea sobre la que cae.",
      "Innesto rapido secondo ISO 1219-1, accoppiato o separato, autobloccante a scelta; si inserisce nella linea su cui cade.",
      "Raccord rapide selon l'ISO 1219-1, accouplé ou désaccouplé, autobturant au choix ; s'insère dans la ligne où il est déposé."),
    T("Schnellkupplung, Kupplung, Steckkupplung, Kupplungsstecker, Schlauchkupplung, ISO 1219",
      "quick coupling, coupling, quick release coupling, plug, hose coupling, ISO 1219",
      "acoplamiento rápido, acoplamiento, enchufe rápido, racor, ISO 1219",
      "innesto rapido, giunto, attacco rapido, raccordo, ISO 1219",
      "raccord rapide, coupleur, accouplement, raccord de tuyau, ISO 1219"),
    inline_pins(30, 10),
    half("User.Check=1", "User.Check=0") + mirror(half("User.Check=1", "User.Check=0"), 30)
    + [line((12.5, 5), (17.5, 5), show="User.State=0"), line((15, 2.5), (15, 7.5), show="User.State=0"),
       line((13.5, 2.5), (13.5, 7.5), show="User.State=1"), line((12.5, 5), (13.5, 5), show="User.State=1"),
       line((16.5, 2.5), (16.5, 7.5), show="User.State=1"), line((16.5, 5), (17.5, 5), show="User.State=1")],
    text="top", choices=[COUPLED, SEALING], kind="inline", categories="Fluid;Line",
    comment="Schnellkupplung (ISO 1219-1, liegend): beide Hälften mit Sitz (V); gekuppelt durchgehend mit Trennfuge, getrennt\n"
            "jede Hälfte mit Abschlussstrich und Lücke; selbstabsperrend mit Kugel im Sitz (Kontextmenü).\n"
            "Visio: Kupplung (verb.), Kupplung (gelöst).",
))

# ---------------------------------------------------------------- quick exhaust valve
add(Sym(
    "Quick exhaust valve", "quick_exhaust_valve", 30, 20,
    T("Schnellentlüftungsventil", "Quick exhaust valve", "Válvula de escape rápido", "Valvola di scarico rapido",
      "Valve d'échappement rapide"),
    T("Schnellentlüftungsventil nach ISO 1219-1: Luft strömt von links nach rechts zum Zylinder und entweicht beim Umsteuern direkt nach unten ins Freie; setzt sich in die Leitung.",
      "Quick exhaust valve to ISO 1219-1: air flows from left to right to the cylinder and escapes straight down to atmosphere on reversal; sits in the line.",
      "Válvula de escape rápido según ISO 1219-1: el aire pasa de izquierda a derecha al cilindro y al invertir escapa directamente abajo a la atmósfera; se inserta en la línea.",
      "Valvola di scarico rapido secondo ISO 1219-1: l'aria passa da sinistra a destra al cilindro e all'inversione scarica direttamente in basso in atmosfera; si inserisce nella linea.",
      "Valve d'échappement rapide selon l'ISO 1219-1 : l'air passe de gauche à droite vers le vérin et s'échappe directement vers le bas à l'inversion ; s'insère dans la ligne."),
    T("Schnellentlüftungsventil, Schnellentlüfter, Entlüftung, Zylinder, Geschwindigkeit, Pneumatik, ISO 1219",
      "quick exhaust valve, quick exhaust, exhaust, cylinder, speed, pneumatics, ISO 1219",
      "válvula de escape rápido, escape rápido, escape, cilindro, velocidad, neumática, ISO 1219",
      "valvola di scarico rapido, scarico rapido, scarico, cilindro, velocità, pneumatica, ISO 1219",
      "valve d'échappement rapide, échappement rapide, échappement, vérin, vitesse, pneumatique, ISO 1219"),
    inline_pins(30, 20) + [(20, 0, "D")],
    [rect(5, 4, 25, 16),
     # inlet: seat (V open to the right) and ball; outlet from the chamber to the right
     line((0, 10), (9, 10)), line((12.5, 13.5), (9, 10), (12.5, 6.5)), circle(12.1, 10, 2.2, kind="line"),
     line((14.3, 10), (30, 10)),
     # exhaust from the chamber downwards, the exhaust triangle (to atmosphere) below the housing
     line((20, 10), (20, 4)), circle(20, 10, 0.8, kind="ink"),
     triangle_to((20, 0.6), (20, 4), 3.4)],
    text="top", kind="inline", categories="Fluid;Valve",
    comment="Schnellentlüftungsventil (ISO 1219-1, liegend; Deutung der Anordnung): Eingang 1 links mit Sitz und Kugel, Ausgang 2\n"
            "rechts zum Zylinder, Entlüftung 3 nach unten (Punkt 3, hohles Dreieck = ins Freie; ein Schalldämpfer klebt dort).\n"
            "Visio: Schnellausl…",
))

# ---------------------------------------------------------------- pilot-operated non-return valve
add(Sym(
    "Pilot-operated check valve", "pilot_check_valve", 30, 20,
    T("Entsperrbares Rückschlagventil", "Pilot-operated check valve", "Válvula antirretorno pilotada",
      "Valvola di non ritorno pilotata", "Clapet anti-retour piloté"),
    T("Entsperrbares Rückschlagventil nach ISO 1219-1: frei von links nach rechts, zurück gesperrt, bis Steuerdruck unten den Kolben gegen die Kugel drückt; setzt sich in die Leitung.",
      "Pilot-operated check valve to ISO 1219-1: free from left to right, blocked back until pilot pressure below pushes the piston against the ball; sits in the line.",
      "Válvula antirretorno pilotada según ISO 1219-1: libre de izquierda a derecha, cerrada en sentido contrario hasta que la presión de pilotaje abajo empuja el émbolo contra la bola; se inserta en la línea.",
      "Valvola di non ritorno pilotata secondo ISO 1219-1: libera da sinistra a destra, chiusa al ritorno finché la pressione di pilotaggio in basso spinge il pistone contro la sfera; si inserisce nella linea.",
      "Clapet anti-retour piloté selon l'ISO 1219-1 : libre de gauche à droite, fermé en retour jusqu'à ce que la pression de pilotage en bas pousse le piston contre la bille ; s'insère dans la ligne."),
    T("entsperrbares Rückschlagventil, Rückschlagventil, Kolbenventil, Sperrventil, Lasthalteventil, Hydraulik, ISO 1219",
      "pilot-operated check valve, releasable check valve, non-return valve, load holding valve, hydraulics, ISO 1219",
      "válvula antirretorno pilotada, antirretorno desbloqueable, válvula de bloqueo, hidráulica, ISO 1219",
      "valvola di non ritorno pilotata, valvola di blocco, valvola di tenuta del carico, oleodinamica, ISO 1219",
      "clapet anti-retour piloté, clapet débrayable, clapet de verrouillage, hydraulique, ISO 1219"),
    inline_pins(30, 20) + [(20, 0, "D")],
    [rect(5, 3, 25, 17)] + check(13, 10, 0, 30)
    + [dashed((20, 0), (20, 5), 1.2, 0.8), dashed((20, 5), (14.4, 8.3), 1.2, 0.8)],
    text="top", choices=[yes_no(SPRUNG, 1)], kind="inline", categories="Fluid;Valve",
    comment="Entsperrbares Rückschlagventil (ISO 1219-1, liegend): Gehäuse 20 x 14 mm, Rückschlagventil frei von 1 (links)\n"
            "nach 2 (rechts), Feder (Kontextmenü), Steueranschluss X unten (Punkt 3) mit gestrichelter Steuerleitung zur Kugel.\n"
            "Visio: Kolbenventil („Sitzventil mit Kolben“; Deutung als entsperrbares Rückschlagventil).",
))


# ---------------------------------------------------------------- pressure valves
def spring_top(y0, y1, show=None):
    return spring_v(20, y0, y1, 2.0, 3, show=show)


CONTROL = Choice(
    "Control", T("Einstellung", "Setting", "Ajuste", "Regolazione", "Réglage"),
    T("Wie der Druck eingestellt wird: Feder direkt, vorgesteuert (Vorsteuerstufe) oder elektrisch proportional",
      "How the pressure is set: spring directly, pilot-operated (pilot stage) or electrically proportional",
      "Cómo se ajusta la presión: resorte directo, pilotada (etapa piloto) o proporcional eléctrica",
      "Come si regola la pressione: molla diretta, pilotata (stadio pilota) o proporzionale elettrica",
      "Comment la pression est réglée : ressort direct, piloté (étage pilote) ou proportionnel électrique"),
    [T("Direkt gesteuert", "Direct", "Directa", "Diretta", "Directe"),
     T("Vorgesteuert", "Pilot-operated", "Pilotada", "Pilotata", "Pilotée"),
     T("Proportional, elektrisch", "Proportional, electric", "Proporcional, eléctrica", "Proporzionale, elettrica",
       "Proportionnelle, électrique")], 0)

add(Sym(
    "Pressure relief valve", "pressure_relief_valve", 40, 40,
    T("Druckbegrenzungsventil", "Pressure relief valve", "Válvula limitadora de presión", "Valvola limitatrice di pressione",
      "Limiteur de pression"),
    T("Druckbegrenzungsventil nach ISO 1219-1: öffnet von links nach rechts, wenn der Eingangsdruck die Federkraft übersteigt; setzt sich in die Leitung.",
      "Pressure relief valve to ISO 1219-1: it opens from left to right when the inlet pressure exceeds the spring force; sits in the line.",
      "Válvula limitadora de presión según ISO 1219-1: abre de izquierda a derecha cuando la presión de entrada supera la fuerza del resorte; se inserta en la línea.",
      "Valvola limitatrice di pressione secondo ISO 1219-1: apre da sinistra a destra quando la pressione d'ingresso supera la forza della molla; si inserisce nella linea.",
      "Limiteur de pression selon l'ISO 1219-1 : il s'ouvre de gauche à droite quand la pression d'entrée dépasse la force du ressort ; s'insère dans la ligne."),
    T("Druckbegrenzungsventil, Überdruckventil, Sicherheitsventil, DBV, Druckventil, proportional, ISO 1219",
      "pressure relief valve, relief valve, safety valve, pressure valve, proportional, pilot-operated, ISO 1219",
      "válvula limitadora de presión, válvula de alivio, válvula de seguridad, proporcional, ISO 1219",
      "valvola limitatrice di pressione, valvola di massima, valvola di sicurezza, proporzionale, ISO 1219",
      "limiteur de pression, soupape de sûreté, valve de surpression, proportionnel, ISO 1219"),
    inline_pins(40, 40),
    [rect(10, 10, 30, 30), line((0, 20), (10, 20)), line((30, 20), (40, 20)),
     # the flow path out of line with the ports: closed at rest (ISO 1219-1)
     flow((11.5, 15), (28.5, 15)),
     # the pilot line from the inlet to the end opposite the spring
     dashed((5, 20), (5, 5), 1.2, 0.8), dashed((5, 5), (20, 5), 1.2, 0.8), dashed((20, 5), (20, 10), 1.2, 0.8),
     circle(5, 20, 0.8, kind="ink"),
     # direct: the spring on the square
     spring_top(30, 38, show="User.Control=0"),
     adjustable(15, 29.5, 25.5, 39.5, show="AND(User.Adjustable=1,User.Control=0)"),
     # pilot-operated: the pilot stage (hydraulic actuation) between square and spring, its drain to the outlet
     rect(15, 30, 25, 33.5, kind="line", show="User.Control=1"),
     triangle_to((20, 33.1), (20, 30.5), 3.2, solid=True, show="User.Control=1"),
     spring_top(33.5, 39.5, show="User.Control=1"),
     adjustable(15.5, 33, 24.5, 40, show="AND(User.Adjustable=1,User.Control=1)"),
     dashed((25, 31.75), (35, 31.75), 1.2, 0.8, show="User.Control=1"),
     dashed((35, 31.75), (35, 20.8), 1.2, 0.8, show="User.Control=1"),
     # proportional: spring and a proportional solenoid (rectangle, oblique stroke, arrow across)
     spring_top(30, 34, show="User.Control=2"),
     rect(16, 34, 24, 39.5, kind="line", show="User.Control=2"),
     line((16, 34), (24, 39.5), show="User.Control=2"),
     adjustable(13.5, 33.5, 26.5, 40, show="User.Control=2")],
    text="right", choices=[CONTROL, THR], kind="inline", categories="Fluid;Valve",
    comment="Druckbegrenzungsventil (ISO 1219-1, liegend): Feld 20 mm, der Pfeil versetzt zu den Anschlüssen (in Ruhe\n"
            "geschlossen), Steuerleitung vom Eingang 1 unten an das Feld, Feder oben, einstellbar mit Schrägpfeil.  Einstellung\n"
            "(Kontextmenü): direkt; vorgesteuert mit Vorsteuerstufe (volles Dreieck) und Leckleitung zum Ausgang (Deutung der\n"
            "vereinfachten Form); proportional mit Proportionalmagnet über der Feder.  Visio: Überdr.ventil, Überdr.ventil 2,\n"
            "Überdr.-ventil (E).",
))

RELIEVING = Choice(
    "Relieving", T("Mit Entlüftung", "Relieving", "Con escape", "Con scarico", "Avec échappement"),
    T("Ja: bei zu hohem Ausgangsdruck entlüftet das Ventil den Ausgang ins Freie (3-Wege-Druckregelventil)",
      "Yes: when the outlet pressure is too high the valve vents the outlet to atmosphere (3-way pressure regulator)",
      "Sí: si la presión de salida es excesiva, la válvula descarga la salida a la atmósfera (regulador de 3 vías)",
      "Sì: se la pressione d'uscita è troppo alta la valvola scarica l'uscita in atmosfera (regolatore a 3 vie)",
      "Oui : si la pression de sortie est trop haute, la valve met la sortie à l'échappement (régulateur 3 voies)"),
    None, 0, T("Mit Entlüftung", "Relieving", "Con escape", "Con scarico", "Avec échappement"))

add(Sym(
    "Pressure regulating valve", "pressure_regulator", 40, 40,
    T("Druckregelventil", "Pressure regulator", "Válvula reguladora de presión", "Regolatore di pressione",
      "Régulateur de pression"),
    T("Druckregelventil (Druckminderventil) nach ISO 1219-1: hält den Druck am Ausgang rechts unter dem Eingangsdruck konstant; setzt sich in die Leitung.",
      "Pressure regulator (pressure reducing valve) to ISO 1219-1: it keeps the pressure at the outlet on the right constant below the inlet pressure; sits in the line.",
      "Válvula reguladora (reductora) de presión según ISO 1219-1: mantiene constante la presión de salida a la derecha por debajo de la de entrada; se inserta en la línea.",
      "Regolatore (riduttore) di pressione secondo ISO 1219-1: mantiene costante la pressione d'uscita a destra sotto quella d'ingresso; si inserisce nella linea.",
      "Régulateur (réducteur) de pression selon l'ISO 1219-1 : il maintient constante la pression de sortie à droite sous la pression d'entrée ; s'insère dans la ligne."),
    T("Druckregelventil, Druckminderventil, Druckregler, Druckminderer, Entlüftung, Druckventil, ISO 1219",
      "pressure regulator, pressure reducing valve, reducer, relieving regulator, pressure valve, ISO 1219",
      "válvula reguladora de presión, válvula reductora, regulador, manorreductor, ISO 1219",
      "regolatore di pressione, valvola riduttrice, riduttore, scarico, ISO 1219",
      "régulateur de pression, réducteur de pression, détendeur, échappement, ISO 1219"),
    inline_pins(40, 40),
    [rect(10, 10, 30, 30), line((0, 20), (10, 20)), line((30, 20), (40, 20)),
     # the flow path in line with the ports: open at rest
     flow((11.5, 20), (28.5, 20)),
     # the pilot line from the outlet to the end opposite the spring
     dashed((35, 20), (35, 5), 1.2, 0.8), dashed((35, 5), (20, 5), 1.2, 0.8), dashed((20, 5), (20, 10), 1.2, 0.8),
     circle(35, 20, 0.8, kind="ink"),
     spring_top(30, 38), adjustable(15, 29.5, 25.5, 39.5, show="User.Adjustable=1"),
     # relieving: a second path from the outlet side to the exhaust below the square
     flow((25, 20), (15, 10.6), show="User.Relieving=1"), line((15, 10), (15, 4.2), show="User.Relieving=1"),
     triangle_to((15, 0.8), (15, 4.2), 3.4, show="User.Relieving=1")],
    text="right", choices=[THR, RELIEVING], kind="inline", categories="Fluid;Valve",
    comment="Druckregelventil (Druckminderventil, ISO 1219-1, liegend): Feld 20 mm, Pfeil in Linie mit den Anschlüssen (in Ruhe\n"
            "offen), Steuerleitung vom Ausgang 2 unten an das Feld, Feder oben, einstellbar.  Mit Entlüftung (Kontextmenü): ein\n"
            "zweiter Weg vom Ausgang zur Entlüftung nach unten mit hohlem Dreieck (3-Wege-Druckregelventil; Deutung der\n"
            "Anordnung).  Visio: Druckmind…",
))

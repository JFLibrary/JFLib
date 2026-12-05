# sym_fluid_valves.py -- (JD41) the masters of "Fluidtechnik – Ventile" (stencils/fluid_valves, SH-081)
# for make_mech.py, first part (probe sheet): directional control valves from fluid.valve() and the
# first non-return and flow control valves after ISO 1219-1, drawn anew.
#
# Directional control valves: 20 mm squares, the ports on the rest position (2 positions: the right
# square, the spring's side; 3 positions: the middle one), numbered after ISO 5599-3 (1 supply, 2 and
# 4 working ports, 3 and 5 exhausts, 12 and 14 pilot ports); actuators of both ends, the rest
# position (normally closed or open) and the centre position in the context menu.  Connection points
# in the order of the port numbers, then the pilot ports left and right.
#
# Non-return, throttle and other inline valves sit in a line (kind "inline"): point 1 inlet (left),
# point 2 outlet (right), both on the middle line, on the 5 mm grid.

from make_pid import T, Sym, Choice, line, circle, arc
from fluid import valve, flow, spring_zz, dashdot_rect, adjustable, inline_pins

SYMBOLS = []


def add(s):
    SYMBOLS.append(s)
    return s


def B(x):
    """a port on the lower edge of a square"""
    return (x, "b")


def U(x):
    """a port on the upper edge of a square"""
    return (x, "t")


REST = Choice("Rest", T("Ruhestellung", "Normal position", "Posición de reposo", "Posizione di riposo", "Position de repos"),
              T("Was das Ventil in Ruhe verbindet: Durchfluss gesperrt (normal geschlossen) oder offen",
                "What the valve connects at rest: flow blocked (normally closed) or open",
                "Lo que conecta la válvula en reposo: paso cerrado (normalmente cerrada) o abierto",
                "Cosa collega la valvola a riposo: passaggio chiuso (normalmente chiusa) o aperto",
                "Ce que le distributeur relie au repos : passage fermé (normalement fermé) ou ouvert"),
              [T("Gesperrt (NC)", "Closed (NC)", "Cerrada (NC)", "Chiusa (NC)", "Fermé (NF)"),
               T("Offen (NO)", "Open (NO)", "Abierta (NO)", "Aperta (NA)", "Ouvert (NO)")], 0)

CENTRE = Choice("Centre", T("Mittelstellung", "Centre position", "Posición central", "Posizione centrale", "Position centrale"),
                T("Was die Mittelstellung verbindet (ISO 1219-1)", "What the centre position connects (ISO 1219-1)",
                  "Lo que conecta la posición central (ISO 1219-1)", "Cosa collega la posizione centrale (ISO 1219-1)",
                  "Ce que relie la position centrale (ISO 1219-1)"),
                [T("Gesperrt", "Closed", "Cerrada", "Chiusa", "Fermée"),
                 T("Entlüftet", "Exhausted", "En escape", "In scarico", "À l'échappement"),
                 T("Belüftet", "Pressurized", "Presurizada", "In pressione", "Sous pression")], 0)

# ---------------------------------------------------------------- 3/2 directional valve
# normally closed: left (actuated) 1→2, 3 blocked; right (rest) 2→3, 1 blocked; open: swapped
NC_32 = ([("a", B(5), U(5)), ("x", B(15))], [("a", U(5), B(15)), ("x", B(5))])
add(valve(
    "3/2-way valve", "valve_3_2",
    T("3/2-Wegeventil", "3/2-way valve", "Válvula 3/2 vías", "Valvola 3/2 vie", "Distributeur 3/2"),
    T("3/2-Wegeventil nach ISO 1219-1: drei Anschlüsse, zwei Schaltstellungen; Ruhestellung und Betätigungen wählen Sie im Kontextmenü.",
      "3/2-way directional valve to ISO 1219-1: three ports, two positions; the normal position and the actuators are chosen in the context menu.",
      "Válvula distribuidora 3/2 según ISO 1219-1: tres conexiones, dos posiciones; la posición de reposo y los accionamientos se eligen en el menú contextual.",
      "Valvola distributrice 3/2 secondo ISO 1219-1: tre connessioni, due posizioni; posizione di riposo e comandi si scelgono nel menu contestuale.",
      "Distributeur 3/2 selon l'ISO 1219-1 : trois orifices, deux positions ; la position de repos et les commandes se choisissent dans le menu contextuel."),
    T("3/2-Wegeventil, Wegeventil, Ventil, Schaltventil, Pneumatik, Hydraulik, ISO 1219",
      "3/2-way valve, directional control valve, valve, pneumatics, hydraulics, ISO 1219",
      "válvula 3/2, válvula distribuidora, válvula, neumática, hidráulica, ISO 1219",
      "valvola 3/2, valvola distributrice, valvola, pneumatica, oleodinamica, ISO 1219",
      "distributeur 3/2, distributeur, valve, pneumatique, hydraulique, ISO 1219"),
    2, 3, [[NC_32[0], NC_32[1]], [NC_32[1], NC_32[0]]], 1, "button", "spring", ("12", "10"),
    "3/2-Wegeventil (ISO 1219-1): Anschlüsse 1 und 3 unten, 2 oben auf dem rechten Feld (Ruhestellung, Federseite).\n"
    "Ruhestellung gesperrt (NC): rechts 2→3, 1 gesperrt; links 1→2, 3 gesperrt.  Offen (NO): die Felder getauscht.\n"
    "Visio: 3/2-Ventil.",
    state=REST,
))

# ---------------------------------------------------------------- 5/2 directional valve
add(valve(
    "5/2-way valve", "valve_5_2",
    T("5/2-Wegeventil", "5/2-way valve", "Válvula 5/2 vías", "Valvola 5/2 vie", "Distributeur 5/2"),
    T("5/2-Wegeventil nach ISO 1219-1: fünf Anschlüsse, zwei Schaltstellungen, etwa für doppelt wirkende Zylinder; Betätigungen im Kontextmenü.",
      "5/2-way directional valve to ISO 1219-1: five ports, two positions, e.g. for double-acting cylinders; actuators in the context menu.",
      "Válvula distribuidora 5/2 según ISO 1219-1: cinco conexiones, dos posiciones, p. ej. para cilindros de doble efecto; accionamientos en el menú contextual.",
      "Valvola distributrice 5/2 secondo ISO 1219-1: cinque connessioni, due posizioni, ad es. per cilindri a doppio effetto; comandi nel menu contestuale.",
      "Distributeur 5/2 selon l'ISO 1219-1 : cinq orifices, deux positions, par ex. pour vérins double effet ; commandes dans le menu contextuel."),
    T("5/2-Wegeventil, Wegeventil, Magnetventil, Impulsventil, Ventil, Pneumatik, ISO 1219",
      "5/2-way valve, directional control valve, solenoid valve, valve, pneumatics, ISO 1219",
      "válvula 5/2, válvula distribuidora, electroválvula, válvula, neumática, ISO 1219",
      "valvola 5/2, valvola distributrice, elettrovalvola, valvola, pneumatica, ISO 1219",
      "distributeur 5/2, distributeur, électrodistributeur, valve, pneumatique, ISO 1219"),
    2, 5,
    # left (actuated): 1→4, 2→3, 5 blocked; right (rest): 1→2, 4→5, 3 blocked
    [[("a", B(10), U(5)), ("a", U(15), B(15)), ("x", B(5))],
     [("a", B(10), U(15)), ("a", U(5), B(5)), ("x", B(15))]],
    1, "solenoid", "spring", ("14", "12"),
    "5/2-Wegeventil (ISO 1219-1, Anschlüsse ISO 5599-3): unten 5, 1, 3, oben 4 und 2 auf dem rechten Feld.\n"
    "Rechts (Ruhe): 1→2, 4→5, 3 gesperrt; links: 1→4, 2→3, 5 gesperrt.  Voreingestellt Elektromagnet links, Feder\n"
    "rechts.  Visio: 5/2-Ventil.",
))

# ---------------------------------------------------------------- 5/3 directional valve
add(valve(
    "5/3-way valve", "valve_5_3",
    T("5/3-Wegeventil", "5/3-way valve", "Válvula 5/3 vías", "Valvola 5/3 vie", "Distributeur 5/3"),
    T("5/3-Wegeventil nach ISO 1219-1: fünf Anschlüsse, drei Schaltstellungen; Mittelstellung und Betätigungen wählen Sie im Kontextmenü.",
      "5/3-way directional valve to ISO 1219-1: five ports, three positions; the centre position and the actuators are chosen in the context menu.",
      "Válvula distribuidora 5/3 según ISO 1219-1: cinco conexiones, tres posiciones; la posición central y los accionamientos se eligen en el menú contextual.",
      "Valvola distributrice 5/3 secondo ISO 1219-1: cinque connessioni, tre posizioni; posizione centrale e comandi si scelgono nel menu contestuale.",
      "Distributeur 5/3 selon l'ISO 1219-1 : cinq orifices, trois positions ; la position centrale et les commandes se choisissent dans le menu contextuel."),
    T("5/3-Wegeventil, Wegeventil, Mittelstellung, Ventil, Pneumatik, ISO 1219",
      "5/3-way valve, directional control valve, centre position, valve, pneumatics, ISO 1219",
      "válvula 5/3, válvula distribuidora, posición central, válvula, neumática, ISO 1219",
      "valvola 5/3, valvola distributrice, posizione centrale, valvola, pneumatica, ISO 1219",
      "distributeur 5/3, distributeur, position centrale, valve, pneumatique, ISO 1219"),
    3, 5,
    [[("a", B(10), U(5)), ("a", U(15), B(15)), ("x", B(5))],
     # the centre: closed, exhausted (4→5, 2→3, 1 blocked), pressurized (1→4 and 1→2, 3 and 5 blocked)
     [[("x", B(5)), ("x", B(10)), ("x", B(15)), ("x", U(5)), ("x", U(15))],
      [("a", U(5), B(5)), ("a", U(15), B(15)), ("x", B(10))],
      [("a", B(10), U(5)), ("a", B(10), U(15)), ("x", B(5)), ("x", B(15))]],
     [("a", B(10), U(15)), ("a", U(5), B(5)), ("x", B(15))]],
    1, "solenoid_spring", "solenoid_spring", ("14", "12"),
    "5/3-Wegeventil (ISO 1219-1): Anschlüsse auf dem mittleren Feld; Mittelstellung gesperrt, entlüftet oder belüftet\n"
    "(Kontextmenü).  Voreingestellt federzentriert mit Elektromagneten auf beiden Seiten.  Visio: 5/3-Ventil.",
    state=CENTRE,
))

# ---------------------------------------------------------------- non-return valve
SPRUNG = Choice("Spring", T("Federbelastet", "Spring-loaded", "Con resorte", "Con molla", "À ressort"),
                T("Ja: eine Feder drückt die Kugel auf den Sitz", "Yes: a spring presses the ball onto its seat",
                  "Sí: un resorte presiona la bola contra su asiento", "Sì: una molla preme la sfera sulla sede",
                  "Oui : un ressort presse la bille sur son siège"),
                None, 0, T("Federbelastet", "Spring-loaded", "Con resorte", "Con molla", "À ressort"))


def check(cx, cy, x0, x1, show=None, spring="User.Spring"):
    """a non-return valve on the line y = cy from x0 to x1: the seat (a V open to the right, its tip
    at cx - 3.1) and the ball (centre cx, radius 2.2); free flow from left to right; with `spring`
    a zigzag spring behind the ball"""
    r = 2.2
    tip = cx - r * 1.4142
    out = [line((x0, cy), (round(tip, 4), cy), show=show),
           line((round(tip + 3.5, 4), cy + 3.5), (round(tip, 4), cy), (round(tip + 3.5, 4), cy - 3.5), show=show),
           circle(cx, cy, r, kind="line", show=show)]
    if spring:
        sp = f"AND({show},{spring}=1)" if show else f"{spring}=1"
        ns = f"AND({show},{spring}=0)" if show else f"{spring}=0"
        out += [spring_zz(cx + r, cx + r + 4.5, cy, 1.6, 2, show=sp), line((cx + r + 4.5, cy), (x1, cy), show=sp),
                line((cx + r, cy), (x1, cy), show=ns)]
    else:
        out.append(line((cx + r, cy), (x1, cy), show=show))
    return out


add(Sym(
    "Non-return valve", "non_return_valve", 20, 10,
    T("Rückschlagventil", "Non-return valve", "Válvula antirretorno", "Valvola di non ritorno", "Clapet anti-retour"),
    T("Rückschlagventil nach ISO 1219-1: Kugel und Sitz, freier Durchfluss von links nach rechts; setzt sich in die Leitung, auf die es fällt.",
      "Non-return valve to ISO 1219-1: ball and seat, free flow from left to right; sits in the line it is dropped on.",
      "Válvula antirretorno según ISO 1219-1: bola y asiento, paso libre de izquierda a derecha; se inserta en la línea sobre la que cae.",
      "Valvola di non ritorno secondo ISO 1219-1: sfera e sede, flusso libero da sinistra a destra; si inserisce nella linea su cui cade.",
      "Clapet anti-retour selon l'ISO 1219-1 : bille et siège, passage libre de gauche à droite ; s'insère dans la ligne où il est déposé."),
    T("Rückschlagventil, Sperrventil, Kugel, Sitz, Ventil, Pneumatik, Hydraulik, ISO 1219",
      "non-return valve, check valve, ball, seat, valve, pneumatics, hydraulics, ISO 1219",
      "válvula antirretorno, válvula de retención, bola, asiento, neumática, hidráulica, ISO 1219",
      "valvola di non ritorno, valvola di ritegno, sfera, sede, pneumatica, oleodinamica, ISO 1219",
      "clapet anti-retour, clapet de non-retour, bille, siège, pneumatique, hydraulique, ISO 1219"),
    inline_pins(20, 10), check(10, 5, 0, 20), text="top", choices=[SPRUNG], kind="inline", categories="Fluid;Valve",
    comment="Rückschlagventil (ISO 1219-1): Sitz als 90°-Winkel, Kugel 4,4 mm; federbelastet im Kontextmenü.\n"
            "Visio: Rückschlag.",
))

# ---------------------------------------------------------------- one-way flow control valve
THR = Choice("Adjustable", T("Einstellbar", "Adjustable", "Regulable", "Regolabile", "Réglable"),
             T("Ja: der Pfeil der Einstellbarkeit quer über die Drossel", "Yes: the arrow of adjustability across the throttle",
               "Sí: la flecha de regulación cruza el estrangulador", "Sì: la freccia di regolazione attraversa lo strozzatore",
               "Oui : la flèche de réglage traverse l'étrangleur"),
             None, 1, T("Einstellbar", "Adjustable", "Regulable", "Regolabile", "Réglable"))


def throttle(cx, cy, show=None):
    """a throttle on the line y = cy: two arcs bowed towards the line (ISO 1219-1)"""
    return [arc(cx - 2.5, cy + 2.4, cx + 2.5, cy + 2.4, cx, cy + 1.0, show=show),
            arc(cx - 2.5, cy - 2.4, cx + 2.5, cy - 2.4, cx, cy - 1.0, show=show)]


add(Sym(
    "One-way flow control valve", "one_way_flow_control", 30, 20,
    T("Drosselrückschlagventil", "One-way flow control valve", "Válvula reguladora unidireccional", "Regolatore di flusso unidirezionale",
      "Réducteur de débit unidirectionnel"),
    T("Drosselrückschlagventil nach ISO 1219-1: Drossel und Rückschlagventil parallel, von links nach rechts frei, zurück gedrosselt; setzt sich in die Leitung.",
      "One-way flow control valve to ISO 1219-1: throttle and non-return valve in parallel, free from left to right, throttled back; sits in the line.",
      "Válvula reguladora unidireccional según ISO 1219-1: estrangulador y antirretorno en paralelo, libre de izquierda a derecha, estrangulada al volver; se inserta en la línea.",
      "Regolatore di flusso unidirezionale secondo ISO 1219-1: strozzatore e valvola di non ritorno in parallelo, libero da sinistra a destra, strozzato al ritorno; si inserisce nella linea.",
      "Réducteur de débit unidirectionnel selon l'ISO 1219-1 : étrangleur et clapet en parallèle, libre de gauche à droite, étranglé au retour ; s'insère dans la ligne."),
    T("Drosselrückschlagventil, Drossel, Rückschlagventil, Stromventil, Abluftdrosselung, ISO 1219",
      "one-way flow control valve, throttle, non-return valve, flow control, meter-out, ISO 1219",
      "válvula reguladora unidireccional, estrangulador, antirretorno, regulación de caudal, ISO 1219",
      "regolatore di flusso unidirezionale, strozzatore, valvola di non ritorno, regolazione di portata, ISO 1219",
      "réducteur de débit unidirectionnel, étrangleur, clapet anti-retour, régulateur de débit, ISO 1219"),
    inline_pins(30, 20),
    [line((0, 10), (5, 10)), line((5, 5), (5, 15)), line((25, 5), (25, 15)), line((25, 10), (30, 10)),
     line((5, 15), (25, 15)), throttle(15, 15),
     adjustable(10.5, 10.5, 19.5, 19.5, show="User.Adjustable=1")]
    + check(15, 5, 5, 25, spring=None)
    + dashdot_rect(2, 1, 28, 19),
    text="top", choices=[THR], kind="inline", categories="Fluid;Valve",
    comment="Drosselrückschlagventil (ISO 1219-1): oben die (einstellbare) Drossel, unten das Rückschlagventil, frei von\n"
            "1 (links) nach 2 (rechts); strichpunktierte Baugruppengrenze.  Visio: Einwegredu…",
))

# ---------------------------------------------------------------- shuttle valve
add(Sym(
    "Shuttle valve", "shuttle_valve", 30, 20,
    T("Wechselventil", "Shuttle valve", "Válvula selectora", "Valvola selettrice", "Sélecteur de circuit"),
    T("Wechselventil (ODER) nach ISO 1219-1: zwei Eingänge links und rechts, der Ausgang oben führt den höheren Druck.",
      "Shuttle valve (OR) to ISO 1219-1: two inlets left and right, the outlet at the top carries the higher pressure.",
      "Válvula selectora (O) según ISO 1219-1: dos entradas a izquierda y derecha, la salida superior lleva la presión mayor.",
      "Valvola selettrice (OR) secondo ISO 1219-1: due ingressi a sinistra e a destra, l'uscita in alto porta la pressione maggiore.",
      "Sélecteur de circuit (OU) selon l'ISO 1219-1 : deux entrées à gauche et à droite, la sortie en haut porte la pression la plus haute."),
    T("Wechselventil, ODER-Ventil, Oder, Logikventil, Pneumatik, ISO 1219",
      "shuttle valve, OR valve, OR, logic valve, pneumatics, ISO 1219",
      "válvula selectora, válvula O, lógica, neumática, ISO 1219",
      "valvola selettrice, valvola OR, logica, pneumatica, ISO 1219",
      "sélecteur de circuit, cellule OU, logique, pneumatique, ISO 1219"),
    [(0, 10, "L"), (30, 10, "R"), (15, 20, "U")],
    [line((0, 10), (9, 10)), line((21, 10), (30, 10)),
     line((12, 13), (9, 10), (12, 7)), line((18, 13), (21, 10), (18, 7)),
     circle(12.1, 10, 2.2, kind="line"), line((15, 12.5), (15, 20)), line((14.3, 10), (18, 10))],
    text="left", categories="Fluid;Valve",
    comment="Wechselventil (ISO 1219-1, ODER): zwei Sitze, die Kugel am linken; Anschlüsse 1 links und rechts, 2 oben.\n"
            "Visio: Wechselven…",
))

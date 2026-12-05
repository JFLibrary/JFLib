#!/usr/bin/env python3
# nt_room.py -- (JD43) the masters of the ROOM stencil (SH-282, stencils/room), written by
# make_notations.py.  ROOM (Real-time Object-Oriented Modeling, Selic, Gullekson, Ward 1994) in the
# form the eTrice tools draw it, drawn anew (F2): actor references are boxes, ports small squares on
# their border (regular filled, conjugated hollow; an end port with a circle inside, a relay port with
# a small square), bindings lines between ports; ROOMcharts of states (rounded boxes), transitions
# with a hollow arrowhead, initial point (circle with a bar) and choice point (circle with C).
# A line notation: lines from the connector list (nt_common.lined).

import nt_common as c
from nt_common import BM, Part, T, kw, q, n, W, H, ellipse, lineto, moveto
import bp_common as bp

FOLDER = "room"
LIGHT = bp.LIGHT
INKC = "THEMEGUARD(THEMEVAL(\"VariantColor1\"))"


def kws(de, en, es, it, fr):
    return kw(de + ", ROOM", en + ", ROOM", es + ", ROOM", it + ", ROOM", fr + ", ROOM")


def box(file, nameu, names, prompts, keys, comment, text, size, rounded=False, cats="ROOM;Actor"):
    m = c.lined(file, nameu, names, prompts, keys, comment, text)
    bp.box(m, *size)
    bp.text_block(m, 0.05, 0.05, 0.95, 0.95)
    m.cells(ObjType="1")
    m.u("msvShapeCategories", q(cats))
    if rounded:
        m.u("R", "MIN(Height*0.3,3 mm)", "MIN(Height*0.3,0.12 in)", "der Halbmesser der Ecken")
        m.geom(c.soft_rect())
    else:
        m.geom(c.RECT)
    m.conn(bp.conn4())
    return m


CONJ_LABEL = T("Konjugiert", "Conjugated", "Conjugado", "Coniugata", "Conjugué")
CONJ_PROMPT = T("Konjugierter Port: hohl statt gefüllt", "Conjugated port: hollow instead of filled",
                "Puerto conjugado: hueco en lugar de relleno", "Porta coniugata: vuota invece che piena",
                "Port conjugué : creux au lieu de plein")
ROLE_LABEL = T("Art", "Kind", "Tipo", "Tipo", "Type")
ROLE_PROMPT = T("Port, Endport (Kreis) oder Relaisport (Quadrat)", "Port, end port (circle) or relay port (square)",
                "Puerto, puerto final (círculo) o puerto de relé (cuadrado)", "Porta, porta finale (cerchio) o porta relè (quadrato)",
                "Port, port terminal (cercle) ou port relais (carré)")
ROLES = [T("Port", "Port", "Puerto", "Porta", "Port"),
         T("Endport", "End port", "Puerto final", "Porta finale", "Port terminal"),
         T("Relaisport", "Relay port", "Puerto de relé", "Porta relè", "Port relais")]


def port(file, nameu, names, prompts, keys, comment, conj, role):
    m = BM(file, nameu, names, prompts, keys, comment=comment, line_style="Connector")
    bp.box(m, 3, 3, 0.12, 0.12)
    for k, v in bp.LINES:
        m.cell(k, v)
    m.cells(ObjType="4", SelectMode="0", HideText="TRUE")
    m.u("msvShapeCategories", q("ROOM;Port"))
    m.switch("Conjugated", CONJ_LABEL, CONJ_PROMPT, default=conj)
    m.choice("Role", ROLE_LABEL, ROLE_PROMPT, ROLES, default=role)
    # the square: filled in the line colour (regular) or light (conjugated)
    body = Part("Body", line_style="Connector").cells([(k, v) for k, v in bp.LINES])
    body.cells([("FillForegnd", f"IF(Sheet.1!Prop.Conjugated,{LIGHT},LineColor)"), ("FillBkgnd", "FillForegnd"), ("FillPattern", "1"),
                ("BeginArrow", "0"), ("EndArrow", "0")])
    body.geom(c.RECT)
    # the mark inside, in the colour the square has not
    mark = Part("Mark").cells([("LinePattern", "0"), ("FillForegnd", f"IF(Sheet.1!Prop.Conjugated,Sheet.2!LineColor,{LIGHT})"),
                               ("FillBkgnd", "FillForegnd"), ("FillPattern", "1")])
    mark.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.225", "Height*0.225")], noshow="Sheet.1!User.Role<>1", comment="Endport: Kreis")
    mark.geom(bp.fpoly([(0.3, 0.3), (0.7, 0.3), (0.7, 0.7), (0.3, 0.7)]), noshow="Sheet.1!User.Role<>2", comment="Relaisport: Quadrat")
    m.add(body).add(mark)
    m.conn([("Width*0.5", "Height*0.5", 0, 0)])
    return m


def masters():
    ms = []
    ms.append(box("actor_reference", "Actor reference",
                  T("Akteurreferenz", "Actor reference", "Referencia de actor", "Riferimento ad attore", "Référence d'acteur"),
                  T("Ein Akteur in der Struktur einer Akteurklasse; Ports auf seinem Rand.", "An actor in the structure of an actor class; ports on its border.",
                    "Un actor en la estructura de una clase de actor; puertos en su borde.", "Un attore nella struttura di una classe di attori; porte sul bordo.",
                    "Un acteur dans la structure d'une classe d'acteurs ; ports sur son bord."),
                  kws("Akteur, Referenz, Kapsel, Struktur", "actor, reference, capsule, structure", "actor, referencia, cápsula",
                      "attore, riferimento, capsula", "acteur, référence, capsule"),
                  "Akteurreferenz (SH-282, ROOM): ein Kasten mit dem Namen, Ports kommen auf den Rand.",
                  T("akteur : Klasse", "actor : Class", "actor : Clase", "attore : Classe", "acteur : Classe"), (40, 25, 1.5, 1.0)))

    rep = c.lined("replicated_actor_reference", "Replicated actor reference",
                  T("Vervielfachte Akteurreferenz", "Replicated actor reference", "Referencia de actor replicada", "Riferimento ad attore replicato",
                    "Référence d'acteur répliquée"),
                  T("Mehrere Akteure derselben Klasse; die Anzahl steht in eckigen Klammern hinter dem Namen.",
                    "Several actors of the same class; the number stands in brackets after the name.",
                    "Varios actores de la misma clase; el número va entre corchetes tras el nombre.",
                    "Più attori della stessa classe; il numero sta tra parentesi quadre dopo il nome.",
                    "Plusieurs acteurs de la même classe ; le nombre figure entre crochets après le nom."),
                  kws("Akteur, vervielfacht, Anzahl, Multiplizität", "actor, replicated, number, multiplicity", "actor, replicado, multiplicidad",
                      "attore, replicato, molteplicità", "acteur, répliqué, multiplicité"),
                  "Vervielfachte Akteurreferenz (SH-282, ROOM): zwei Kästen hintereinander (der hintere nach rechts oben\n"
                  "versetzt, nur sein sichtbarer Winkel mit Fuge), der Name mit der Anzahl in eckigen Klammern.",
                  T("akteur[3] : Klasse", "actor[3] : Class", "actor[3] : Clase", "attore[3] : Classe", "acteur[3] : Classe"))
    bp.box(rep, 40, 25, 1.5, 1.0)
    bp.text_block(rep, 0.03, 0.03, 0.88, 0.85)
    rep.cells(ObjType="1")
    rep.u("msvShapeCategories", q("ROOM;Actor"))
    rep.u("D", "MIN(2.5 mm,Height*0.12)", "MIN(0.1 in,Height*0.12)", "der Versatz der hinteren Referenz")
    rep.u("G", "0.8 mm", "0.03 in", "die Fuge")
    rep.geom(bp.poly([("User.D", "Height"), ("Width", "Height"), ("Width", "User.D"), ("Width-User.D+User.G", "User.D"),
                      ("Width-User.D+User.G", "Height-User.D+User.G"), ("User.D", "Height-User.D+User.G")]), comment="die hintere Referenz")
    rep.geom(bp.poly([("0", "0"), ("Width-User.D", "0"), ("Width-User.D", "Height-User.D"), ("0", "Height-User.D")]))
    rep.conn([("(Width-User.D)*0.5", "0", 0, 1), ("Width-User.D", "(Height-User.D)*0.5", -1, 0), ("(Width-User.D)*0.5", "Height-User.D", 0, -1),
              ("0", "(Height-User.D)*0.5", 1, 0)])
    ms.append(rep)

    pk = kws("Port, Anschluss, Schnittstelle, Protokoll", "port, interface, protocol", "puerto, interfaz, protocolo", "porta, interfaccia, protocollo",
             "port, interface, protocole")
    ms.append(port("port", "Port", T("Port", "Port", "Puerto", "Porta", "Port"),
                   T("Ein Anschluss auf dem Rand eines Akteurs; Art und konjugiert im Kontextmenü.",
                     "A port on the border of an actor; kind and conjugated in the context menu.",
                     "Un puerto en el borde de un actor; tipo y conjugado en el menú contextual.",
                     "Una porta sul bordo di un attore; tipo e coniugata nel menu contestuale.",
                     "Un port sur le bord d'un acteur ; type et conjugué dans le menu contextuel."),
                   pk, "Port (SH-282, ROOM): ein kleines Quadrat, gefüllt in der Linienfarbe; konjugiert hohl (Schalter).", False, 0))
    ms.append(port("conjugated_port", "Conjugated port",
                   T("Konjugierter Port", "Conjugated port", "Puerto conjugado", "Porta coniugata", "Port conjugué"),
                   T("Ein Port mit umgekehrten Richtungen des Protokolls (hohl).", "A port with the protocol's directions reversed (hollow).",
                     "Un puerto con las direcciones del protocolo invertidas (hueco).", "Una porta con le direzioni del protocollo invertite (vuota).",
                     "Un port aux directions du protocole inversées (creux)."),
                   pk, "Konjugierter Port (SH-282, ROOM): das hohle Quadrat.", True, 0))
    ms.append(port("end_port", "End port", T("Endport", "End port", "Puerto final", "Porta finale", "Port terminal"),
                   T("Ein Port, der beim Verhalten des Akteurs endet (Kreis im Quadrat).", "A port that ends at the actor's behaviour (circle in the square).",
                     "Un puerto que termina en el comportamiento del actor (círculo en el cuadrado).",
                     "Una porta che termina nel comportamento dell'attore (cerchio nel quadrato).",
                     "Un port qui aboutit au comportement de l'acteur (cercle dans le carré)."),
                   pk, "Endport (SH-282, ROOM): das Quadrat mit einem Kreis in der Gegenfarbe.", False, 1))
    ms.append(port("relay_port", "Relay port", T("Relaisport", "Relay port", "Puerto de relé", "Porta relè", "Port relais"),
                   T("Ein Port, der zu einem Port einer inneren Akteurreferenz weiterleitet (Quadrat im Quadrat).",
                     "A port that relays to a port of an inner actor reference (square in the square).",
                     "Un puerto que retransmite a un puerto de una referencia interna (cuadrado en el cuadrado).",
                     "Una porta che inoltra a una porta di un riferimento interno (quadrato nel quadrato).",
                     "Un port qui relaie vers un port d'une référence interne (carré dans le carré)."),
                   pk, "Relaisport (SH-282, ROOM): das Quadrat mit einem kleineren Quadrat in der Gegenfarbe.", False, 2))

    bd = bp.link("binding", "Binding", T("Bindung", "Binding", "Enlace", "Collegamento", "Liaison"),
                 T("Verbindet zwei Ports, die dasselbe Protokoll sprechen.", "Connects two ports that speak the same protocol.",
                   "Une dos puertos que hablan el mismo protocolo.", "Collega due porte che parlano lo stesso protocollo.",
                   "Relie deux ports qui parlent le même protocole."),
                 kws("Bindung, Verbindung, Port, Linie", "binding, connection, port, line", "enlace, conexión, puerto", "collegamento, porta, linea",
                     "liaison, connexion, port, ligne"),
                 "Bindung (SH-282, ROOM): dynamischer Verbinder ohne Spitzen zwischen zwei Ports (die Mitte des Ports klebt).", route=1)
    bd.u("msvShapeCategories", q("ROOM;Binding"))
    ms.append(bd)

    ms.append(box("state", "State", T("Zustand", "State", "Estado", "Stato", "État"),
                  T("Ein Zustand im ROOMchart.", "A state in the ROOMchart.", "Un estado en el ROOMchart.", "Uno stato nel ROOMchart.",
                    "Un état dans le ROOMchart."),
                  kws("Zustand, ROOMchart, Zustandsautomat", "state, ROOMchart, state machine", "estado, máquina de estados",
                      "stato, macchina a stati", "état, machine à états"),
                  "Zustand (SH-282, ROOM): ein Kasten mit runden Ecken.", T("Zustand", "State", "Estado", "Stato", "État"), (30, 15, 1.25, 0.625),
                  rounded=True, cats="ROOM;State"))
    tr = bp.link("transition", "Transition", T("Übergang", "Transition", "Transición", "Transizione", "Transition"),
                 T("Ein Übergang zwischen Zuständen; der Auslöser (Nachricht:Port) steht daran.",
                   "A transition between states; its trigger (message:port) stands on it.",
                   "Una transición entre estados; su disparador (mensaje:puerto) va en ella.",
                   "Una transizione tra stati; il suo innesco (messaggio:porta) sta su di essa.",
                   "Une transition entre états ; son déclencheur (message:port) y figure."),
                 kws("Übergang, Transition, Auslöser", "transition, trigger", "transición, disparador", "transizione, innesco", "transition, déclencheur"),
                 "Übergang (SH-282, ROOM): dynamischer Verbinder mit Bögen (ConLineRouteExt 2) und hohler Dreieckspitze (14).",
                 end="14", route=1)
    tr.cell("ConLineRouteExt", "2").cell("EndArrowSize", "2")
    tr.u("msvShapeCategories", q("ROOM;Transition"))
    ms.append(tr)

    def point(file, nameu, names, prompts, keys, comment, text, marks):
        m = c.lined(file, nameu, names, prompts, keys, comment, text)
        bp.box(m, 5, 5, 0.2, 0.2)
        m.cells(ObjType="4")
        m.u("msvShapeCategories", q("ROOM;Point"))
        m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")])
        for rows in marks:
            m.geom(rows, nofill=True)
        m.conn([("Width*0.5", "Height*0.5", 0, 0)])
        return m

    ip = point("initial_point", "Initial point", T("Anfangspunkt", "Initial point", "Punto inicial", "Punto iniziale", "Point initial"),
               T("Wo der Zustandsautomat beginnt.", "Where the state machine starts.", "Donde empieza la máquina de estados.",
                 "Dove inizia la macchina a stati.", "Où commence la machine à états."),
               kws("Anfang, Initial, Start", "initial, start", "inicial, inicio", "iniziale, avvio", "initial, départ"),
               "Anfangspunkt (SH-282, ROOM): ein Kreis mit einem senkrechten Strich.", None,
               [[moveto("Width*0.5", "Height*0.22"), lineto("Width*0.5", "Height*0.78")]])
    ip.cell("HideText", "TRUE")
    ms.append(ip)
    ms.append(point("choice_point", "Choice point", T("Entscheidungspunkt", "Choice point", "Punto de elección", "Punto di scelta", "Point de choix"),
                    T("Eine Verzweigung nach Bedingungen; ein Zweig ist der Standard.", "A branch on conditions; one branch is the default.",
                      "Una bifurcación según condiciones; una rama es la predeterminada.", "Una diramazione secondo condizioni; un ramo è il predefinito.",
                      "Un branchement selon des conditions ; une branche est celle par défaut."),
                    kws("Entscheidung, Auswahl, Bedingung, Choice", "choice, decision, condition", "elección, decisión, condición",
                        "scelta, decisione, condizione", "choix, décision, condition"),
                    "Entscheidungspunkt (SH-282, ROOM): ein Kreis mit C.", c.same("C"), []))
    return ms


ORDER = ["actor_reference", "replicated_actor_reference", "port", "conjugated_port", "end_port", "relay_port", "binding", "state",
         "transition", "initial_point", "choice_point"]

HEAD = dict(stencil="ROOM", file=FOLDER, category="software", quick=4,
            name=T("ROOM", "ROOM", "ROOM", "ROOM", "ROOM"),
            comment="ROOM (SH-282, JD43): Echtzeitsysteme nach Real-time Object-Oriented Modeling, in der Form der eTrice-Werkzeuge\n"
                    "neu gezeichnet: Akteure, Ports, Bindungen, ROOMcharts.")

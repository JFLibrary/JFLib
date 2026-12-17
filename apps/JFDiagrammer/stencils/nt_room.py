#!/usr/bin/env python3
# nt_room.py -- (JD43) the masters of the ROOM stencil (SH-282, stencils/room), written by
# make_notations.py.  ROOM (Real-time Object-Oriented Modeling, Selic, Gullekson, Ward 1994) in the
# form the eTrice tools draw it, drawn anew (F2):
#
# - structure: the actor class is a frame with a thick line, its name below it on the left; actor
#   references are boxes (replicated: two boxes, optional: dashed); ports are small squares on a
#   border (regular filled, conjugated hollow; an end port with a circle inside, a relay port with a
#   small square, a replicated port with a second square behind it); bindings are lines between
#   ports; SPPs are circles on the upper border, layer connections lines with an open arrowhead to
#   the SPP;
# - behaviour (ROOMcharts): the state graph is a frame with a thick line and round corners, its name
#   below it, the path of the state inside at the upper right; states are rounded boxes (with a sub
#   graph: a small mark at the lower right); transitions have a hollow arrowhead; transition points
#   are circles on the frame (filled, handler hollow), entry points circles with a cross, exit points
#   circles with a diamond; initial point (circle with a bar), choice point (circle with C), history
#   (circle with H, an interpretation: eTrice has no history symbol);
# - text definitions: a text block aligned at the upper left.
# A line notation: lines from the connector list (nt_common.lined).

import nt_common as c
from nt_common import BM, Part, T, kw, q, n, W, H, arcto, ellipse, lineto, moveto
import bp_common as bp

FOLDER = "room"
LIGHT = bp.LIGHT
# the thick line of the actor class and of the state graph (eTrice draws both frames thick): the one
# line weight in these masters
THICK = "2.25 pt"
BRIGHT = bp.tint(95)


def kws(de, en, es, it, fr):
    return kw(de + ", ROOM", en + ", ROOM", es + ", ROOM", it + ", ROOM", fr + ", ROOM")


def seg(x0, y0, x1, y1):
    return [moveto(W(x0), H(y0)), lineto(W(x1), H(y1))]


def soft_box(x0, y0, x1, y1, r):
    """a small rectangle with round corners from (x0, y0) to (x1, y1), corner radius r (formulas)"""
    k = 0.2929
    return [moveto(f"{x0}+{r}", y0), lineto(f"{x1}-{r}", y0), arcto(x1, f"{y0}+{r}", f"{r}*{k}"), lineto(x1, f"{y1}-{r}"),
            arcto(f"{x1}-{r}", y1, f"{r}*{k}"), lineto(f"{x0}+{r}", y1), arcto(x0, f"{y1}-{r}", f"{r}*{k}"), lineto(x0, f"{y0}+{r}"),
            arcto(f"{x0}+{r}", y0, f"{r}*{k}")]


SUB_LABEL = T("Unterzustandsgraph", "Sub state graph", "Subgrafo de estados", "Sottografo di stati", "Sous-graphe d'états")
SUB_PROMPT = T("Der Zustand hat einen eigenen Zustandsgraphen (Zeichen unten rechts)",
               "The state has a state graph of its own (mark at the lower right)",
               "El estado tiene un grafo de estados propio (marca abajo a la derecha)",
               "Lo stato ha un proprio grafo di stati (segno in basso a destra)",
               "L'état a son propre graphe d'états (marque en bas à droite)")


def box(file, nameu, names, prompts, keys, comment, text, size, rounded=False, cats="ROOM;Actor", dashed=False, subgraph=False):
    m = c.lined(file, nameu, names, prompts, keys, comment, text)
    bp.box(m, *size)
    bp.text_block(m, 0.05, 0.05, 0.95, 0.95)
    m.cells(ObjType="1")
    if dashed:
        m.cell("LinePattern", "2")
    m.u("msvShapeCategories", q(cats))
    if subgraph:
        m.switch("Subgraph", SUB_LABEL, SUB_PROMPT, default=False)
    if rounded:
        m.u("R", "MIN(Height*0.3,3 mm)", "MIN(Height*0.3,0.12 in)", "der Halbmesser der Ecken")
        m.geom(c.soft_rect())
    else:
        m.geom(c.RECT)
    if subgraph:
        # two small states joined by a line, at the lower right (the mark of a state with a sub graph)
        y0, y1, r = "1.5 mm", "3.5 mm", "0.6 mm"
        m.geom(soft_box("Width-9 mm", y0, "Width-6.5 mm", y1, r) + soft_box("Width-4.5 mm", y0, "Width-2 mm", y1, r)
               + [moveto("Width-6.5 mm", "2.5 mm"), lineto("Width-4.5 mm", "2.5 mm")],
               nofill=True, noshow="NOT(Prop.Subgraph)", comment="das Zeichen des Unterzustandsgraphen")
    m.conn(bp.conn4())
    return m


def name_part(name, text, x, y, halign, valign, width="Width"):
    """a text of a frame (path of the state graph) in the font of the lined masters, over an
    invisible box (the renderer draws the text of a part with geometry); x, y: the pin of the text"""
    p = Part(name, text=text, text_style="Normal")
    p.cells([("QuickStyleType", "3"), ("QuickStyleFontMatrix", "1"), ("TxtPinX", x), ("TxtPinY", y), ("TxtWidth", width),
             ("TxtHeight", "6 mm"), ("TxtLocPinX", "TxtWidth*0.5"), ("TxtLocPinY", "TxtHeight*0.5"), ("VerticalAlign", str(valign)),
             ("LeftMargin", "1 mm"), ("RightMargin", "1 mm"), ("TopMargin", "0.5 mm"), ("BottomMargin", "0.5 mm")])
    p.raw(f"[Paragraph]\nRow  HorzAlign = {halign}")
    p.geom(bp.poly([(f"{x}-TxtWidth*0.5", f"{y}-3 mm"), (f"{x}+TxtWidth*0.5", f"{y}-3 mm"), (f"{x}+TxtWidth*0.5", f"{y}+3 mm"),
                    (f"{x}-TxtWidth*0.5", f"{y}+3 mm")]), nofill=True, noline=True)
    return p


def frame(file, nameu, names, prompts, keys, comment, text, size, cats, rounded=False, path=None):
    """a frame with the thick line (actor class, state graph), its name below it on the left"""
    m = c.lined(file, nameu, names, prompts, keys, comment, text)
    bp.box(m, *size)
    m.cells(ObjType="4", LineWeight=THICK, FillForegnd=BRIGHT)
    m.cells(TxtWidth="Width", TxtHeight=("6 mm", "0.25 in"), TxtPinX="0", TxtPinY="-1 mm", TxtLocPinX="0", TxtLocPinY="TxtHeight",
            VerticalAlign="0", LeftMargin="0 mm")
    m.raw("[Paragraph]\nRow  HorzAlign = 0")
    m.u("msvShapeCategories", q(cats))
    if rounded:
        m.u("R", "MIN(Height*0.2,Width*0.2,5 mm)", "MIN(Height*0.2,Width*0.2,0.2 in)", "der Halbmesser der Ecken")
        m.geom(c.soft_rect())
    else:
        m.geom(c.RECT)
    if path:
        m.cell("DisplayMode", "1")
        m.add(name_part("Path", path, "Width-Sheet.1!User.R-TxtWidth*0.5" if rounded else "Width-TxtWidth*0.5", "Height-4 mm", 2, 0,
                        width="MIN(60 mm,Width*0.6)"))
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
REP_LABEL = T("Vervielfacht", "Replicated", "Replicado", "Replicata", "Répliqué")
REP_PROMPT = T("Vervielfachter Port: ein zweites Quadrat dahinter", "Replicated port: a second square behind it",
               "Puerto replicado: un segundo cuadrado detrás", "Porta replicata: un secondo quadrato dietro",
               "Port répliqué : un second carré derrière")


def port(file, nameu, names, prompts, keys, comment, conj, role, rep=False):
    m = BM(file, nameu, names, prompts, keys, comment=comment, line_style="Connector")
    bp.box(m, 3, 3, 0.12, 0.12)
    for k, v in bp.LINES:
        m.cell(k, v)
    m.cells(ObjType="4", SelectMode="0", HideText="TRUE")
    m.u("msvShapeCategories", q("ROOM;Port"))
    m.switch("Conjugated", CONJ_LABEL, CONJ_PROMPT, default=conj)
    m.choice("Role", ROLE_LABEL, ROLE_PROMPT, ROLES, default=role)
    m.switch("Replicated", REP_LABEL, REP_PROMPT, default=rep)
    fill = f"IF(Sheet.1!Prop.Conjugated,{LIGHT},LineColor)"
    # the square: filled in the line colour (regular) or light (conjugated)
    body = Part("Body", line_style="Connector").cells([(k, v) for k, v in bp.LINES])
    body.cells([("FillForegnd", fill), ("FillBkgnd", "FillForegnd"), ("FillPattern", "1"), ("BeginArrow", "0"), ("EndArrow", "0")])
    body.geom(c.RECT)
    # the mark inside, in the colour the square has not
    mark = Part("Mark").cells([("LinePattern", "0"), ("FillForegnd", f"IF(Sheet.1!Prop.Conjugated,Sheet.2!LineColor,{LIGHT})"),
                               ("FillBkgnd", "FillForegnd"), ("FillPattern", "1")])
    mark.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.225", "Height*0.225")], noshow="Sheet.1!User.Role<>1", comment="Endport: Kreis")
    mark.geom(bp.fpoly([(0.3, 0.3), (0.7, 0.3), (0.7, 0.7), (0.3, 0.7)]), noshow="Sheet.1!User.Role<>2", comment="Relaisport: Quadrat")
    # replicated: the visible angle of a second square behind, offset to the upper right, with a gap
    # (it does not overlap the front square, so it may come last)
    back = Part("Back", line_style="Connector").cells([(k, v) for k, v in bp.LINES])
    back.cells([("FillForegnd", fill), ("FillBkgnd", "FillForegnd"), ("FillPattern", "1"), ("BeginArrow", "0"), ("EndArrow", "0")])
    d, g = "Width*0.35", "Width*0.12"
    back.geom(bp.poly([(d, f"Height+{g}"), (d, f"Height+{d}"), (f"Width+{d}", f"Height+{d}"), (f"Width+{d}", d), (f"Width+{g}", d),
                       (f"Width+{g}", f"Height+{g}")]), noshow="NOT(Sheet.1!Prop.Replicated)", comment="vervielfacht: das Quadrat dahinter")
    m.add(body).add(mark).add(back)
    m.conn([("Width*0.5", "Height*0.5", 0, 0)])
    return m


SPP_LABEL = T("Am Klassenrand", "On the class border", "En el borde de la clase", "Sul bordo della classe", "Sur le bord de la classe")
SPP_PROMPT = T("Am Rand der Akteurklasse hohl, an einer Akteurreferenz gefüllt", "Hollow on the border of the actor class, filled on an actor reference",
               "Hueco en el borde de la clase de actor, relleno en una referencia de actor",
               "Vuoto sul bordo della classe di attori, pieno su un riferimento ad attore",
               "Creux sur le bord de la classe d'acteurs, plein sur une référence d'acteur")


def spp():
    m = BM("spp", "Service provision point",
           T("Dienstpunkt (SPP)", "Service provision point", "Punto de servicio (SPP)", "Punto di servizio (SPP)", "Point de service (SPP)"),
           T("Ein Dienst, den ein Akteur der Schicht darüber anbietet, auf dem oberen Rand; hohl am Rand der Akteurklasse (Kontextmenü).",
             "A service an actor provides to the layer above, on the upper border; hollow on the border of the actor class (context menu).",
             "Un servicio que un actor ofrece a la capa superior, en el borde superior; hueco en el borde de la clase (menú contextual).",
             "Un servizio che un attore offre allo strato superiore, sul bordo superiore; vuoto sul bordo della classe (menu contestuale).",
             "Un service qu'un acteur offre à la couche supérieure, sur le bord supérieur ; creux sur le bord de la classe (menu contextuel)."),
           kws("SPP, Dienst, Dienstpunkt, Schicht, Service", "SPP, service, service provision point, layer", "SPP, servicio, capa",
               "SPP, servizio, strato", "SPP, service, couche"),
           comment="Dienstpunkt (SH-282, ROOM, Service Provision Point): ein kleiner Kreis auf dem oberen Rand einer\n"
                   "Akteurreferenz (gefüllt in der Linienfarbe) oder der Akteurklasse (hohl, Schalter Am Klassenrand); die\n"
                   "Schichtverbindung endet an ihm.  Vier Verbindungspunkte auf dem Kreis.",
           line_style="Connector")
    bp.box(m, 3, 3, 0.12, 0.12)
    for k, v in bp.LINES:
        m.cell(k, v)
    m.cells(ObjType="4", HideText="TRUE", FillForegnd=f"IF(Prop.OnClass,{LIGHT},LineColor)", FillBkgnd="FillForegnd", FillPattern="1")
    m.u("msvShapeCategories", q("ROOM;SPP"))
    m.switch("OnClass", SPP_LABEL, SPP_PROMPT, default=False)
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")])
    m.conn(c.DIAMOND_CONN)
    return m


HANDLER_LABEL = T("Handler", "Handler", "Handler", "Handler", "Handler")
HANDLER_PROMPT = T("Handler-Übergangspunkt: hohl; seine Übergänge verlassen den Zustand nicht",
                   "Handler transition point: hollow; its transitions do not leave the state",
                   "Punto de transición handler: hueco; sus transiciones no abandonan el estado",
                   "Punto di transizione handler: vuoto; le sue transizioni non lasciano lo stato",
                   "Point de transition handler : creux ; ses transitions ne quittent pas l'état")


def point(file, nameu, names, prompts, keys, comment, text, marks, size=(5, 5, 0.2, 0.2), fill=None, switch=None):
    m = c.lined(file, nameu, names, prompts, keys, comment, text)
    bp.box(m, *size)
    m.cells(ObjType="4")
    if text is None:
        m.cell("HideText", "TRUE")
    if fill:
        m.cell("FillForegnd", fill)
    m.u("msvShapeCategories", q("ROOM;Point"))
    if switch:
        m.switch(*switch)
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")])
    for rows in marks:
        m.geom(rows, nofill=True)
    m.conn(c.DIAMOND_CONN)
    return m


def transition(file, nameu, names, prompts, keys, comment, group=False):
    tr = bp.link(file, nameu, names, prompts, keys, comment, end="14", route=1, begin="IF(Prop.Handler,41,42)" if group else "0")
    tr.cell("ConLineRouteExt", "2").cell("EndArrowSize", "2")
    tr.u("msvShapeCategories", q("ROOM;Transition"))
    if group:
        tr.cell("BeginArrowSize", "2")
        tr.switch("Handler", HANDLER_LABEL, HANDLER_PROMPT, default=False)
    return tr


def loop(file, nameu, names, prompts, keys, comment):
    """an internal transition: a loop from a state back to it (a 1D shape with its own arc, not routed)"""
    m = BM(file, nameu, names, prompts, keys, comment=comment, style="Connector")
    m.cell("BeginX", "0 mm", "0 in")
    m.cell("BeginY", "8 mm", "0.3 in")
    m.cell("EndX", "10 mm", "0.4 in")
    m.cell("EndY", "8 mm", "0.3 in")
    m.cell("Height", "0 mm", "0 in")
    for k, v in c.CONN_LINES:
        m.cell(k, v)
    # the hollow head is drawn here (a line end of the design would point along the chord of the arc,
    # not along its end): the arc ends at the base of the head
    m.cells(BeginArrow="0", EndArrow="0")
    m.cell("TxtWidth", "30 mm", "1.25 in")
    m.cell("TxtHeight", "8 mm", "0.3 in")
    m.cells(TxtPinX="Width*0.5", TxtPinY="Height*0.5+User.S+TxtHeight*0.5", TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5")
    m.u("msvShapeCategories", q("ROOM;Transition"))
    m.u("S", "MAX(Controls.Bend.Y-Height*0.5,1 mm)", "MAX(Controls.Bend.Y-Height*0.5,0.04 in)", "die Höhe des Bogens über der Linie")
    m.u("R", "(Width^2*0.25+User.S^2)/(User.S*2)", None, "der Halbmesser des Bogens (Mitte bei y = S-R)")
    m.u("L", "MIN(2.5 mm,User.S*0.8)", "MIN(0.1 in,User.S*0.8)", "die Länge der Spitze")
    m.u("T", "ATAN2(User.R-User.S,Width*0.5)+User.L/User.R", None, "der Winkel des Punkts Q, an dem der Bogen in die Spitze übergeht")
    m.u("QX", "Width*0.5+User.R*COS(User.T)")
    m.u("QY", "User.S-User.R+User.R*SIN(User.T)")
    m.u("D", "MAX(SQRT((Width-User.QX)^2+User.QY^2),0.01 mm)")
    m.u("UX", "(Width-User.QX)/User.D", None, "die Richtung der Spitze (von Q zum Ende)")
    m.u("UY", "-User.QY/User.D")
    m.u("HW", "User.L*0.4", None, "die halbe Breite der Spitze")
    y0 = "Height*0.5"
    m.geom([moveto("0", y0), c.earcto("User.QX", f"{y0}+User.QY", "Width*0.5", f"{y0}+User.S")], nofill=True, comment="der Bogen bis Q")
    m.geom(bp.poly([("Width", y0), ("User.QX-User.HW*User.UY", f"{y0}+User.QY+User.HW*User.UX"),
                    ("User.QX+User.HW*User.UY", f"{y0}+User.QY-User.HW*User.UX")]), nofill=True, comment="die hohle Spitze")
    m.controls([dict(name="Bend", x="Width*0.5", y=("7 mm", "0.28 in"), xcon=1, ycon=2,
                     tip=T("Schleife höher oder flacher", "Make the loop higher or flatter", "Hacer el bucle más alto o más plano",
                           "Rendere l'anello più alto o più piatto", "Rendre la boucle plus haute ou plus plate"))])
    return m


def masters():
    ms = []
    ms.append(frame("actor_class", "Actor class",
                    T("Akteurklasse", "Actor class", "Clase de actor", "Classe di attori", "Classe d'acteurs"),
                    T("Der Rahmen einer Akteurklasse mit ihrer inneren Struktur; Ports auf dem Rand, der Name darunter.",
                      "The frame of an actor class with its inner structure; ports on the border, the name below it.",
                      "El marco de una clase de actor con su estructura interna; puertos en el borde, el nombre debajo.",
                      "La cornice di una classe di attori con la sua struttura interna; porte sul bordo, il nome sotto.",
                      "Le cadre d'une classe d'acteurs avec sa structure interne ; ports sur le bord, le nom en dessous."),
                    kws("Akteurklasse, Akteur, Klasse, Struktur, Rahmen, Kapsel", "actor class, actor, class, structure, frame, capsule",
                        "clase de actor, actor, estructura, marco", "classe di attori, attore, struttura, cornice",
                        "classe d'acteurs, acteur, structure, cadre"),
                    "Akteurklasse (SH-282, ROOM, wie eTrice): ein Rahmen mit dicker Linie (LineWeight 2,25 pt, begründete Ausnahme:\n"
                    "eTrice zeichnet den Rahmen der Klasse dick), innen hell (Tönung 95 %), der Klassenname unter dem Rahmen\n"
                    "links.  ObjType 4: ein Rahmen, kein Hindernis.",
                    T("Klasse", "ActorClass", "ClaseActor", "ClasseAttore", "ClasseActeur"), (80, 50, 3.0, 2.0), "ROOM;ActorClass"))
    ms.append(box("actor_reference", "Actor reference",
                  T("Akteurreferenz", "Actor reference", "Referencia de actor", "Riferimento ad attore", "Référence d'acteur"),
                  T("Ein Akteur in der Struktur einer Akteurklasse; Ports auf seinem Rand.", "An actor in the structure of an actor class; ports on its border.",
                    "Un actor en la estructura de una clase de actor; puertos en su borde.", "Un attore nella struttura di una classe di attori; porte sul bordo.",
                    "Un acteur dans la structure d'une classe d'acteurs ; ports sur son bord."),
                  kws("Akteur, Referenz, Kapsel, Struktur", "actor, reference, capsule, structure", "actor, referencia, cápsula",
                      "attore, riferimento, capsula", "acteur, référence, capsule"),
                  "Akteurreferenz (SH-282, ROOM): ein Kasten mit dem Namen, Ports kommen auf den Rand.",
                  T("akteur : Klasse", "actor : Class", "actor : Clase", "attore : Classe", "acteur : Classe"), (40, 25, 1.5, 1.0)))

    pk = kws("Port, Anschluss, Schnittstelle, Protokoll", "port, interface, protocol", "puerto, interfaz, protocolo", "porta, interfaccia, protocollo",
             "port, interface, protocole")
    ms.append(port("port", "ROOM port", T("Port", "Port", "Puerto", "Porta", "Port"),
                   T("Ein Anschluss auf dem Rand eines Akteurs; Art, konjugiert und vervielfacht im Kontextmenü.",
                     "A port on the border of an actor; kind, conjugated and replicated in the context menu.",
                     "Un puerto en el borde de un actor; tipo, conjugado y replicado en el menú contextual.",
                     "Una porta sul bordo di un attore; tipo, coniugata e replicata nel menu contestuale.",
                     "Un port sur le bord d'un acteur ; type, conjugué et répliqué dans le menu contextuel."),
                   pk, "Port (SH-282, ROOM): ein kleines Quadrat, gefüllt in der Linienfarbe; konjugiert hohl, vervielfacht mit einem\n"
                       "zweiten Quadrat dahinter (Schalter); Art (Endport, Relaisport) im Kontextmenü.", False, 0))

    bd = bp.link("binding", "Binding", T("Bindung", "Binding", "Enlace", "Collegamento", "Liaison"),
                 T("Verbindet zwei Ports, die dasselbe Protokoll sprechen.", "Connects two ports that speak the same protocol.",
                   "Une dos puertos que hablan el mismo protocolo.", "Collega due porte che parlano lo stesso protocollo.",
                   "Relie deux ports qui parlent le même protocole."),
                 kws("Bindung, Verbindung, Port, Linie", "binding, connection, port, line", "enlace, conexión, puerto", "collegamento, porta, linea",
                     "liaison, connexion, port, ligne"),
                 "Bindung (SH-282, ROOM): dynamischer Verbinder ohne Spitzen zwischen zwei Ports (die Mitte des Ports klebt).", route=1)
    bd.u("msvShapeCategories", q("ROOM;Binding"))
    ms.append(bd)

    ms.append(box("state", "ROOM state", T("Zustand", "State", "Estado", "Stato", "État"),
                  T("Ein Zustand im ROOMchart; ob er einen eigenen Zustandsgraphen hat, schalten Sie im Kontextmenü.",
                    "A state in the ROOMchart; switch on in the context menu whether it has a state graph of its own.",
                    "Un estado en el ROOMchart; active en el menú contextual si tiene un grafo de estados propio.",
                    "Uno stato nel ROOMchart; attiva nel menu contestuale se ha un proprio grafo di stati.",
                    "Un état dans le ROOMchart ; indiquez dans le menu contextuel s'il a son propre graphe d'états."),
                  kws("Zustand, ROOMchart, Zustandsautomat, Unterzustand", "state, ROOMchart, state machine, substate", "estado, máquina de estados",
                      "stato, macchina a stati", "état, machine à états"),
                  "Zustand (SH-282, ROOM): ein Kasten mit runden Ecken; mit Unterzustandsgraph (Schalter) unten rechts ein kleines\n"
                  "Zeichen aus zwei verbundenen Zuständen (Deutung: eTrice markiert solche Zustände unten rechts, das Zeichen hier\n"
                  "ist eigene Darstellung).", T("Zustand", "State", "Estado", "Stato", "État"), (30, 15, 1.25, 0.625),
                  rounded=True, cats="ROOM;State", subgraph=True))
    ms.append(transition("transition", "ROOM transition", T("Übergang", "Transition", "Transición", "Transizione", "Transition"),
                         T("Ein Übergang zwischen Zuständen; der Auslöser (Nachricht:Port) steht daran.",
                           "A transition between states; its trigger (message:port) stands on it.",
                           "Una transición entre estados; su disparador (mensaje:puerto) va en ella.",
                           "Una transizione tra stati; il suo innesco (messaggio:porta) sta su di essa.",
                           "Une transition entre états ; son déclencheur (message:port) y figure."),
                         kws("Übergang, Transition, Auslöser", "transition, trigger", "transición, disparador", "transizione, innesco",
                             "transition, déclencheur"),
                         "Übergang (SH-282, ROOM): dynamischer Verbinder mit Bögen (ConLineRouteExt 2) und hohler Dreieckspitze (14)."))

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
    ms.append(box("optional_actor_reference", "Optional actor reference",
                  T("Optionale Akteurreferenz", "Optional actor reference", "Referencia de actor opcional", "Riferimento ad attore opzionale",
                    "Référence d'acteur optionnelle"),
                  T("Ein Akteur, der zur Laufzeit erzeugt und entfernt wird (gestrichelter Kasten).",
                    "An actor that is created and removed at run time (dashed box).",
                    "Un actor que se crea y elimina en tiempo de ejecución (caja discontinua).",
                    "Un attore creato e rimosso in fase di esecuzione (riquadro tratteggiato).",
                    "Un acteur créé et supprimé à l'exécution (boîte en tirets)."),
                  kws("Akteur, optional, dynamisch, Referenz, gestrichelt", "actor, optional, dynamic, reference, dashed",
                      "actor, opcional, dinámico, discontinua", "attore, opzionale, dinamico, tratteggiato", "acteur, optionnel, dynamique, tirets"),
                  "Optionale Akteurreferenz (SH-282, ROOM; Visio: Veränderte Akteurref.): Deutung, eTrice zeigt kein eigenes\n"
                  "Zeichen: der Kasten der Akteurreferenz gestrichelt (LinePattern 2).",
                  T("akteur : Klasse", "actor : Class", "actor : Clase", "attore : Classe", "acteur : Classe"), (40, 25, 1.5, 1.0), dashed=True))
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
    ms.append(port("replicated_port", "Replicated port",
                   T("Vervielfachter Port", "Replicated port", "Puerto replicado", "Porta replicata", "Port répliqué"),
                   T("Ein Port mit mehreren Verbindungen, etwa port[3] (zweites Quadrat dahinter).",
                     "A port with several connections, such as port[3] (a second square behind it).",
                     "Un puerto con varias conexiones, como port[3] (un segundo cuadrado detrás).",
                     "Una porta con più collegamenti, come port[3] (un secondo quadrato dietro).",
                     "Un port à plusieurs connexions, comme port[3] (un second carré derrière)."),
                   kws("Port, vervielfacht, Multiplizität, Anschluss", "port, replicated, multiplicity, interface", "puerto, replicado, multiplicidad",
                       "porta, replicata, molteplicità", "port, répliqué, multiplicité"),
                   "Vervielfachter Port (SH-282, ROOM): der Port mit dem Schalter Vervielfacht eingeschaltet: hinter dem Quadrat\n"
                   "ein zweites, nach rechts oben versetzt (nur sein sichtbarer Winkel, mit Fuge).", False, 0, rep=True))
    ms.append(spp())
    lc = bp.link("layer_connection", "Layer connection",
                 T("Schichtverbindung", "Layer connection", "Conexión de capa", "Collegamento di strato", "Connexion de couche"),
                 T("Verbindet einen Akteur mit dem Dienst (SPP) der Schicht darunter; die offene Spitze zeigt auf den SPP.",
                   "Connects an actor to the service (SPP) of the layer below; the open arrowhead points at the SPP.",
                   "Une un actor con el servicio (SPP) de la capa inferior; la punta abierta señala el SPP.",
                   "Collega un attore al servizio (SPP) dello strato inferiore; la punta aperta indica lo SPP.",
                   "Relie un acteur au service (SPP) de la couche inférieure ; la pointe ouverte désigne le SPP."),
                 kws("Schicht, Layer, Verbindung, SPP, Dienst", "layer, connection, SPP, service", "capa, conexión, SPP, servicio",
                     "strato, collegamento, SPP, servizio", "couche, connexion, SPP, service"),
                 "Schichtverbindung (SH-282, ROOM; Visio: Layer/Export-Verbindungen): dynamischer Verbinder mit der offenen\n"
                 "Spitze (Linienende 3) am Dienstpunkt (SPP).", end="3", route=1)
    lc.cell("EndArrowSize", "2")
    lc.u("msvShapeCategories", q("ROOM;LayerConnection"))
    ms.append(lc)

    ms.append(frame("state_graph", "State graph",
                    T("Zustandsgraph", "State graph", "Grafo de estados", "Grafo di stati", "Graphe d'états"),
                    T("Der Rahmen eines Zustandsgraphen; der Name steht darunter, der Pfad des Zustands innen oben rechts.",
                      "The frame of a state graph; the name stands below it, the path of the state inside at the upper right.",
                      "El marco de un grafo de estados; el nombre va debajo, la ruta del estado dentro arriba a la derecha.",
                      "La cornice di un grafo di stati; il nome sta sotto, il percorso dello stato dentro in alto a destra.",
                      "Le cadre d'un graphe d'états ; le nom figure en dessous, le chemin de l'état à l'intérieur en haut à droite."),
                    kws("Zustandsgraph, Zustandskontext, ROOMchart, Rahmen, Verhalten", "state graph, state context, ROOMchart, frame, behaviour",
                        "grafo de estados, ROOMchart, marco, comportamiento", "grafo di stati, ROOMchart, cornice, comportamento",
                        "graphe d'états, ROOMchart, cadre, comportement"),
                    "Zustandsgraph (SH-282, ROOM, wie eTrice; Visio: Zustandskontext): ein Rahmen mit dicker Linie (2,25 pt,\n"
                    "begründete Ausnahme wie die Akteurklasse) und runden Ecken, innen hell, der Name darunter links, der Pfad\n"
                    "des Zustands innen oben rechts (Teil Path, zweiter Klick zum Ändern).  Übergangs-, Eintritts- und\n"
                    "Austrittspunkte kommen auf den Rahmen.",
                    T("Klasse", "ActorClass", "ClaseActor", "ClasseAttore", "ClasseActeur"), (100, 60, 4.0, 2.5), "ROOM;StateGraph",
                    rounded=True, path=T("/Betrieb", "/Running", "/Funcionamiento", "/Funzionamento", "/Fonctionnement")))
    ms.append(transition("group_transition", "Group transition",
                         T("Gruppenübergang", "Group transition", "Transición de grupo", "Transizione di gruppo", "Transition de groupe"),
                         T("Ein Übergang vom Übergangspunkt auf dem Rahmen, der in jedem Unterzustand gilt; Handler im Kontextmenü.",
                           "A transition from the transition point on the frame that applies in every substate; handler in the context menu.",
                           "Una transición desde el punto de transición del marco, válida en cada subestado; handler en el menú contextual.",
                           "Una transizione dal punto di transizione sulla cornice, valida in ogni sottostato; handler nel menu contestuale.",
                           "Une transition depuis le point de transition du cadre, valable dans chaque sous-état ; handler dans le menu contextuel."),
                         kws("Gruppenübergang, Übergangspunkt, Gruppe, Übergang", "group transition, transition point, group, transition",
                             "transición de grupo, punto de transición", "transizione di gruppo, punto di transizione",
                             "transition de groupe, point de transition"),
                         "Gruppenübergang (SH-282, ROOM): der Übergang (gleiche Funktion) mit dem Übergangspunkt am Anfang: ein\n"
                         "gefüllter Punkt (Linienende 42), Handler (Schalter) ein hohler (41).  Deutung: in eTrice ist der\n"
                         "Übergangspunkt ein eigenes Element auf dem Rahmen; hier trägt ihn der Übergang mit.", group=True))
    ms.append(loop("internal_transition", "Internal transition",
                   T("Interner Übergang", "Internal transition", "Transición interna", "Transizione interna", "Transition interne"),
                   T("Eine Schleife, die am selben Zustand beginnt und endet; der gelbe Steuerpunkt macht sie höher oder flacher.",
                     "A loop that starts and ends at the same state; the yellow control handle makes it higher or flatter.",
                     "Un bucle que empieza y termina en el mismo estado; el controlador amarillo lo hace más alto o más plano.",
                     "Un anello che inizia e finisce nello stesso stato; la maniglia gialla lo rende più alto o più piatto.",
                     "Une boucle qui commence et finit au même état ; la poignée jaune la rend plus haute ou plus plate."),
                   kws("interner Übergang, Schleife, Selbstübergang, Handler", "internal transition, loop, self transition, handler",
                       "transición interna, bucle", "transizione interna, anello", "transition interne, boucle"),
                   "Interner Übergang (SH-282, ROOM): Deutung, als Schleife statt als Textzeile im Zustand: eTrice zeichnet\n"
                   "jeden Übergang als Bogen mit hohler Spitze und schreibt nichts in Zustände; ein Übergang, der den Zustand\n"
                   "nicht verlässt, läuft dort von einem Handler-Übergangspunkt zu ihm zurück.  Ein 1D-Shape mit eigenem\n"
                   "Kreisbogen (kein ObjType 2, nicht verlegt), Höhe am Steuerpunkt Bend; die hohle Spitze ist eigene Geometrie\n"
                   "entlang dem Bogenende (ein Linienende zeigte in JFDiagrammer entlang der Sehne); die Enden\n"
                   "kleben an zwei Punkte desselben Zustands."))
    ms.append(point("initial_point", "Initial point", T("Anfangspunkt", "Initial point", "Punto inicial", "Punto iniziale", "Point initial"),
                    T("Wo der Zustandsautomat beginnt.", "Where the state machine starts.", "Donde empieza la máquina de estados.",
                      "Dove inizia la macchina a stati.", "Où commence la machine à états."),
                    kws("Anfang, Initial, Start", "initial, start", "inicial, inicio", "iniziale, avvio", "initial, départ"),
                    "Anfangspunkt (SH-282, ROOM): ein Kreis mit einem senkrechten Strich; vier Verbindungspunkte auf dem Kreis.", None,
                    [seg(0.5, 0.22, 0.5, 0.78)]))
    ms.append(point("transition_point", "Transition point",
                    T("Übergangspunkt", "Transition point", "Punto de transición", "Punto di transizione", "Point de transition"),
                    T("Ein Punkt auf dem Rahmen des Zustandsgraphen, von dem Gruppenübergänge ausgehen; Handler (hohl) im Kontextmenü.",
                      "A point on the frame of the state graph where group transitions start; handler (hollow) in the context menu.",
                      "Un punto en el marco del grafo de estados del que parten las transiciones de grupo; handler (hueco) en el menú contextual.",
                      "Un punto sulla cornice del grafo di stati da cui partono le transizioni di gruppo; handler (vuoto) nel menu contestuale.",
                      "Un point sur le cadre du graphe d'états d'où partent les transitions de groupe ; handler (creux) dans le menu contextuel."),
                    kws("Übergangspunkt, Gruppenübergang, Handler, Rahmen", "transition point, group transition, handler, frame",
                        "punto de transición, transición de grupo, handler", "punto di transizione, transizione di gruppo, handler",
                        "point de transition, transition de groupe, handler"),
                    "Übergangspunkt (SH-282, ROOM, wie eTrice): ein gefüllter Kreis (Linienfarbe) auf dem Rahmen des\n"
                    "Zustandsgraphen; Handler-Übergangspunkt (Schalter): hohl (Tönung wie die übrigen Punkte).", None, [],
                    size=(4, 4, 0.16, 0.16), fill=f"IF(Prop.Handler,{bp.TINT},LineColor)",
                    switch=("Handler", HANDLER_LABEL, HANDLER_PROMPT, False)))
    ms.append(point("entry_point", "Entry point", T("Eintrittspunkt", "Entry point", "Punto de entrada", "Punto di ingresso", "Point d'entrée"),
                    T("Ein Punkt auf dem Rahmen eines Unterzustandsgraphen, über den ein Übergang in ihn hineinführt.",
                      "A point on the frame of a sub state graph through which a transition leads into it.",
                      "Un punto en el marco de un subgrafo de estados por el que una transición entra en él.",
                      "Un punto sulla cornice di un sottografo di stati attraverso cui una transizione vi entra.",
                      "Un point sur le cadre d'un sous-graphe d'états par lequel une transition y entre."),
                    kws("Eintrittspunkt, Eintritt, Unterzustand, Rahmen", "entry point, entry, substate, frame", "punto de entrada, entrada, subestado",
                        "punto di ingresso, ingresso, sottostato", "point d'entrée, entrée, sous-état"),
                    "Eintrittspunkt (SH-282, ROOM, wie eTrice): ein Kreis mit Kreuz (die Arme bis an den Kreis) auf dem Rahmen.", None,
                    [seg(0.1464, 0.1464, 0.8536, 0.8536) + seg(0.1464, 0.8536, 0.8536, 0.1464)], size=(4, 4, 0.16, 0.16)))
    ms.append(point("exit_point", "Exit point", T("Austrittspunkt", "Exit point", "Punto de salida", "Punto di uscita", "Point de sortie"),
                    T("Ein Punkt auf dem Rahmen eines Unterzustandsgraphen, über den ein Übergang ihn verlässt.",
                      "A point on the frame of a sub state graph through which a transition leaves it.",
                      "Un punto en el marco de un subgrafo de estados por el que una transición sale de él.",
                      "Un punto sulla cornice di un sottografo di stati attraverso cui una transizione ne esce.",
                      "Un point sur le cadre d'un sous-graphe d'états par lequel une transition en sort."),
                    kws("Austrittspunkt, Austritt, Unterzustand, Rahmen", "exit point, exit, substate, frame", "punto de salida, salida, subestado",
                        "punto di uscita, uscita, sottostato", "point de sortie, sortie, sous-état"),
                    "Austrittspunkt (SH-282, ROOM, wie eTrice): ein Kreis mit einer Raute darin auf dem Rahmen.", None,
                    [bp.fpoly([(0.5, 0.18), (0.82, 0.5), (0.5, 0.82), (0.18, 0.5)])], size=(4, 4, 0.16, 0.16)))
    ms.append(point("choice_point", "Choice point", T("Entscheidungspunkt", "Choice point", "Punto de elección", "Punto di scelta", "Point de choix"),
                    T("Eine Verzweigung nach Bedingungen; ein Zweig ist der Standard.", "A branch on conditions; one branch is the default.",
                      "Una bifurcación según condiciones; una rama es la predeterminada.", "Una diramazione secondo condizioni; un ramo è il predefinito.",
                      "Un branchement selon des conditions ; une branche est celle par défaut."),
                    kws("Entscheidung, Auswahl, Bedingung, Choice", "choice, decision, condition", "elección, decisión, condición",
                        "scelta, decisione, condizione", "choix, décision, condition"),
                    "Entscheidungspunkt (SH-282, ROOM): ein Kreis mit C; vier Verbindungspunkte auf dem Kreis.", c.same("C"), []))
    ms.append(point("history", "ROOM history", T("History", "History", "Historial", "Cronologia", "Historique"),
                    T("Das Ziel eines Übergangs zur History: der Zustand wird dort fortgesetzt, wo er verlassen wurde.",
                      "The target of a transition to history: the state resumes where it was left.",
                      "El destino de una transición al historial: el estado continúa donde se dejó.",
                      "La destinazione di una transizione alla cronologia: lo stato riprende da dove era stato lasciato.",
                      "La cible d'une transition vers l'historique : l'état reprend là où il a été quitté."),
                    kws("History, Historie, Übergang, fortsetzen, Gedächtnis", "history, transition, resume, deep history",
                        "historial, transición, reanudar", "cronologia, transizione, riprendere", "historique, transition, reprendre"),
                    "History (SH-282, ROOM; Visio: Übergang zu History): Deutung, eTrice hat kein Zeichen dafür (jeder Zustand\n"
                    "setzt dort seine tiefe History fort): ein Kreis mit H (als Linien), an dem ein gewöhnlicher Übergang endet.", None,
                    [seg(0.34, 0.27, 0.34, 0.73) + seg(0.66, 0.27, 0.66, 0.73) + seg(0.34, 0.5, 0.66, 0.5)]))

    td = BM("text_definitions", "Text definitions",
            T("Textdefinitionen", "Text definitions", "Definiciones de texto", "Definizioni testuali", "Définitions textuelles"),
            T("Ein Textblock für Attribute, Operationen und andere Definitionen, links oben ausgerichtet.",
              "A text block for attributes, operations and other definitions, aligned at the upper left.",
              "Un bloque de texto para atributos, operaciones y otras definiciones, alineado arriba a la izquierda.",
              "Un blocco di testo per attributi, operazioni e altre definizioni, allineato in alto a sinistra.",
              "Un bloc de texte pour les attributs, opérations et autres définitions, aligné en haut à gauche."),
            kws("Text, Definition, Attribut, Operation, Code", "text, definition, attribute, operation, code", "texto, definición, atributo, operación",
                "testo, definizione, attributo, operazione", "texte, définition, attribut, opération"),
            comment="Textdefinitionen (SH-282, ROOM): ein Textblock (Text Only, ohne Linie und Fläche), links oben ausgerichtet,\n"
                    "mit Definitionen in der Textform von eTrice.",
            text=c.same("Attribute count: int32\nOperation reset(): void"), style="Text Only")
    bp.box(td, 50, 20, 2.0, 0.75)
    td.cells(ObjType="4", VerticalAlign="0", LeftMargin="1 mm", RightMargin="1 mm", TopMargin="1 mm", BottomMargin="1 mm")
    td.raw("[Paragraph]\nRow  HorzAlign = 0")
    td.u("msvShapeCategories", q("ROOM;Text"))
    td.geom(c.RECT, nofill=True, noline=True)
    ms.append(td)
    return ms


ORDER = ["actor_class", "actor_reference", "port", "binding", "state", "transition",
         "replicated_actor_reference", "optional_actor_reference", "conjugated_port", "end_port", "relay_port", "replicated_port", "spp",
         "layer_connection", "state_graph", "group_transition", "internal_transition", "initial_point", "transition_point", "entry_point",
         "exit_point", "choice_point", "history", "text_definitions"]

HEAD = dict(stencil="ROOM", file=FOLDER, category="software", quick=6,
            name=T("ROOM", "ROOM", "ROOM", "ROOM", "ROOM"),
            comment="ROOM (SH-282, JD43): Echtzeitsysteme nach Real-time Object-Oriented Modeling, in der Form der eTrice-Werkzeuge\n"
                    "neu gezeichnet: Akteurklassen, Akteure, Ports, Bindungen, Dienstpunkte und Schichtverbindungen, ROOMcharts\n"
                    "mit Zustandsgraph, Zuständen, Übergängen und Punkten, Textdefinitionen.")

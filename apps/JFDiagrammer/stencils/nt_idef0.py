#!/usr/bin/env python3
# nt_idef0.py -- (JD43) the masters of the IDEF0 stencil (SH-017, stencils/idef0), written by
# make_notations.py.  IDEF0 after FIPS PUB 183 / IEEE 1320.1, drawn anew (FEATURES.md F2):
#
# - Activity: a box with the four ICOM sides as connection points: inputs left (points 1-3, top to
#   bottom), controls on top (4-6, left to right), outputs right (7-9, top to bottom), mechanisms
#   below (10-12, left to right), each facing into the box.  GlueType 8 (Visio's "no dynamic glue
#   to this shape"): arrows glue to a point of a side, never to the whole box, so an input stays on
#   the left however the boxes move.  The box number (shape data) in the lower right corner, the
#   detail reference (DRE) under that corner.
# - Arrows: dynamic connectors with right angles and the filled arrowhead; a switch takes the head
#   away (the piece into a branch point); the straight arrow has one segment.
# - Branch point: where arrows fork and join; one connection point in its middle, not printed.
# - Arrow label: a text with the squiggle to the arrow (yellow handle on the arrow).
# - Title block: the footer of the IDEF0 form (node, title, number); Diagram form: the whole form (header,
#   working area, footer).
# - Tunnels: arrows whose line ends are the hidden masters "IDEF0 tunnel end" / "IDEF0 tunnel" (a circle
#   broken where the line runs through it, FIPS 183).

import nt_common as c
from nt_common import BM, Part, T, kw, q, n, W, H, arcto, lineto, moveto
import bp_common as bp

FOLDER = "idef0"


def icom_points():
    """the twelve connection points of an activity box: I1-I3, C1-C3, O1-O3, M1-M3"""
    pts = []
    for f in (0.75, 0.5, 0.25):
        pts.append(("0", H(f), 1, 0))
    for f in (0.25, 0.5, 0.75):
        pts.append((W(f), "Height", 0, -1))
    for f in (0.75, 0.5, 0.25):
        pts.append(("Width", H(f), -1, 0))
    for f in (0.25, 0.5, 0.75):
        pts.append((W(f), "0", 0, 1))
    return pts


def activity():
    m = BM("activity", "Activity",
           T("Aktivität", "Activity", "Actividad", "Attività", "Activité"),
           T("Eine Funktion nach IDEF0: Eingaben links, Steuerungen oben, Ausgaben rechts, Mechanismen unten; Pfeile kleben an den Punkten der Seiten.",
             "A function in IDEF0: inputs on the left, controls on top, outputs on the right, mechanisms below; arrows glue to the points of the sides.",
             "Una función en IDEF0: entradas a la izquierda, controles arriba, salidas a la derecha, mecanismos abajo; las flechas se pegan a los puntos de los lados.",
             "Una funzione in IDEF0: input a sinistra, controlli in alto, output a destra, meccanismi in basso; le frecce si incollano ai punti dei lati.",
             "Une fonction IDEF0 : entrées à gauche, contrôles en haut, sorties à droite, mécanismes en bas ; les flèches se collent aux points des côtés."),
           kw("Aktivität, Funktion, IDEF0, Kasten, ICOM, Eingabe, Steuerung, Ausgabe, Mechanismus",
              "activity, function, IDEF0, box, ICOM, input, control, output, mechanism",
              "actividad, función, IDEF0, caja, ICOM, entrada, control, salida, mecanismo",
              "attività, funzione, IDEF0, riquadro, ICOM, input, controllo, output, meccanismo",
              "activité, fonction, IDEF0, boîte, ICOM, entrée, contrôle, sortie, mécanisme"),
           comment="Aktivität (SH-017, IDEF0 nach FIPS 183): der Kasten der Funktion, Text in der Mitte, die Kastennummer\n"
                   "innen in der Ecke rechts unten, der Detailverweis (DRE) unter dieser Ecke (beides Shape-Daten, Felder in\n"
                   "den Teilen Number und Detail).  Zwölf Verbindungspunkte, je drei an jeder ICOM-Seite: 1-3 Eingaben\n"
                   "(links, von oben), 4-6 Steuerungen (oben, von links), 7-9 Ausgaben (rechts, von oben), 10-12 Mechanismen\n"
                   "(unten, von links).  GlueType 8: Pfeile kleben nur an Punkten, nie am ganzen Kasten (Visio: keine\n"
                   "dynamische Klebung an dieses Shape), damit jeder Pfeil an seiner Seite bleibt.",
           text=T("Aktivität", "Activity", "Actividad", "Attività", "Activité"))
    bp.box(m, 40, 25, 1.5, 1.0)
    bp.text_block(m, 0.04, 0.2, 0.96, 0.96)
    m.cells(ObjType="1", SelectMode="0", DisplayMode="1", GlueType="8")
    m.u("msvShapeCategories", q("IDEF0;Activity"))
    m.prop(name="Number", label=T("Kastennummer", "Box number", "Número de caja", "Numero del riquadro", "Numéro de boîte"),
           prompt=T("Die Nummer des Kastens im Diagramm (0 bis 6), rechts unten im Kasten",
                    "The number of the box in the diagram (0 to 6), at the lower right inside the box",
                    "El número de la caja en el diagrama (0 a 6), abajo a la derecha dentro de la caja",
                    "Il numero del riquadro nel diagramma (da 0 a 6), in basso a destra nel riquadro",
                    "Le numéro de la boîte dans le diagramme (0 à 6), en bas à droite dans la boîte"),
           type=0, value=q("1"))
    m.prop(name="Detail", label=T("Detailverweis", "Detail reference", "Referencia de detalle", "Riferimento di dettaglio", "Renvoi de détail"),
           prompt=T("Wo die Aktivität zerlegt ist (DRE: Knotennummer, Diagramm oder Seite), unter der Ecke rechts unten",
                    "Where the activity is detailed (DRE: node number, diagram or page), below the lower right corner",
                    "Dónde se detalla la actividad (DRE: número de nodo, diagrama o página), bajo la esquina inferior derecha",
                    "Dove l'attività è dettagliata (DRE: numero di nodo, diagramma o pagina), sotto l'angolo in basso a destra",
                    "Où l'activité est détaillée (DRE : numéro de nœud, diagramme ou page), sous le coin inférieur droit"),
           type=0, value=q(""))
    m.geom(c.RECT)
    m.add(c.text_part("Number", c.same("{fld 0}"), "Width-12 mm", "0", "Width", "5 mm", size="8 pt", halign=2, valign=2,
                      fields=[{"value": "Sheet.1!Prop.Number", "format": q("@"), "type": 0}]))
    m.add(c.text_part("Detail", c.same("{fld 0}"), "Width-14 mm", "-5 mm", "Width+4 mm", "0", size="7 pt", halign=2, valign=0,
                      fields=[{"value": "Sheet.1!Prop.Detail", "format": q("@"), "type": 0}], outside=True))
    m.conn(icom_points())
    return m


HEAD_SWITCH = (T("Pfeilspitze", "Arrowhead", "Punta de flecha", "Punta di freccia", "Pointe de flèche"),
               T("Ohne Spitze endet der Pfeil an einer Verzweigung", "Without a head the arrow ends at a branch point",
                 "Sin punta la flecha termina en un punto de bifurcación", "Senza punta la freccia finisce in un punto di diramazione",
                 "Sans pointe la flèche s'arrête à un point d'embranchement"))


def arrow(file, nameu, names, prompts, keywords, comment, route, head=True, straight=False):
    m = bp.link(file, nameu, names, prompts, keywords, comment, end="IF(Prop.Head,13,0)", route=route)
    m.cell("EndArrowSize", "2")
    if not straight:
        # bends as 90-degree arcs (FIPS 183)
        m.cell("Rounding", "2.5 mm", "0.1 in")
    m.u("msvShapeCategories", q("IDEF0;Arrow"))
    m.switch("Head", *HEAD_SWITCH, default=head)
    if straight:
        # one segment: the master's way is the straight line from Begin to End
        m.sections = [s for s in m.sections if not s.startswith("[Geometry]")]
        m.geom(["RelMoveTo  X = 0; Y = 0\n", "RelLineTo  X = 1; Y = 1\n"], nofill=True)
    return m


def arrows():
    out = []
    out.append(arrow("arrow", "IDEF0 arrow",
                     T("Pfeil", "Arrow", "Flecha", "Freccia", "Flèche"),
                     T("Ein IDEF0-Pfeil mit rechten Winkeln: Anfang an einer Ausgabe, Ende an einer Eingabe, Steuerung oder an einem Mechanismus.",
                       "An IDEF0 arrow with right angles: begin at an output, end at an input, control or mechanism.",
                       "Una flecha IDEF0 en ángulo recto: inicio en una salida, final en una entrada, un control o un mecanismo.",
                       "Una freccia IDEF0 ad angoli retti: inizio su un output, fine su un input, un controllo o un meccanismo.",
                       "Une flèche IDEF0 à angles droits : début sur une sortie, fin sur une entrée, un contrôle ou un mécanisme."),
                     kw("Pfeil, IDEF0, Verbinder, ICOM, rechtwinklig, Daten, Objekt",
                        "arrow, IDEF0, connector, ICOM, right angle, data, object",
                        "flecha, IDEF0, conector, ICOM, ángulo recto, datos, objeto",
                        "freccia, IDEF0, connettore, ICOM, angolo retto, dati, oggetto",
                        "flèche, IDEF0, connecteur, ICOM, angle droit, données, objet"),
                     "Pfeil (SH-017, IDEF0): dynamischer Verbinder mit rechten Winkeln (ShapeRouteStyle 1) und gefüllter Spitze\n"
                     "(13); der Schalter Pfeilspitze nimmt sie weg (das Stück in eine Verzweigung).",
                     route=1))
    out.append(arrow("arrow_straight", "IDEF0 straight arrow",
                     T("Pfeil, gerade", "Straight arrow", "Flecha recta", "Freccia diritta", "Flèche droite"),
                     T("Ein IDEF0-Pfeil aus einem geraden Stück.", "An IDEF0 arrow of one straight segment.",
                       "Una flecha IDEF0 de un solo tramo recto.", "Una freccia IDEF0 di un solo tratto diritto.",
                       "Une flèche IDEF0 d'un seul segment droit."),
                     kw("Pfeil, gerade, IDEF0, Verbinder, ein Abschnitt", "arrow, straight, IDEF0, connector, one segment",
                        "flecha, recta, IDEF0, conector, un tramo", "freccia, diritta, IDEF0, connettore, un tratto",
                        "flèche, droite, IDEF0, connecteur, un segment"),
                     "Pfeil, gerade (SH-017, IDEF0): ein gerades Stück (ShapeRouteStyle 2), gefüllte Spitze (13).",
                     route=2, straight=True))
    out.append(arrow("arrow_segment", "IDEF0 arrow segment",
                     T("Pfeilabschnitt", "Arrow segment", "Tramo de flecha", "Tratto di freccia", "Segment de flèche"),
                     T("Ein Pfeilstück ohne Spitze, das an einer Verzweigung endet; von dort gehen die Äste aus.",
                       "A piece of arrow without a head that ends at a branch point; the branches leave from there.",
                       "Un tramo de flecha sin punta que termina en un punto de bifurcación; de allí salen las ramas.",
                       "Un tratto di freccia senza punta che termina in un punto di diramazione; da lì partono i rami.",
                       "Un segment de flèche sans pointe qui s'arrête à un point d'embranchement ; les branches en partent."),
                     kw("Pfeilabschnitt, Linie, Verzweigung, Ast, IDEF0", "arrow segment, line, branch, fork, IDEF0",
                        "tramo, línea, bifurcación, rama, IDEF0", "tratto, linea, diramazione, ramo, IDEF0",
                        "segment, ligne, embranchement, branche, IDEF0"),
                     "Pfeilabschnitt (SH-017, IDEF0): der Pfeil ohne Spitze, für das Stück vor einer Verzweigung.",
                     route=1, head=False))
    return out


def branch_point():
    m = BM("branch_point", "Branch point",
           T("Verzweigung", "Branch point", "Punto de bifurcación", "Punto di diramazione", "Point d'embranchement"),
           T("Hier teilt sich ein Pfeil in Äste oder Äste laufen zusammen; der Kreis wird nicht gedruckt.",
             "Here an arrow forks into branches or branches join; the circle is not printed.",
             "Aquí una flecha se divide en ramas o las ramas se unen; el círculo no se imprime.",
             "Qui una freccia si divide in rami o i rami si uniscono; il cerchio non viene stampato.",
             "Ici une flèche se divise en branches ou des branches se rejoignent ; le cercle n'est pas imprimé."),
           kw("Verzweigung, Knoten, Abzweig, Gabelung, Zusammenführung, IDEF0", "branch point, junction, fork, join, node, IDEF0",
              "bifurcación, nodo, unión, rama, IDEF0", "diramazione, nodo, biforcazione, unione, IDEF0",
              "embranchement, nœud, fourche, jonction, IDEF0"),
           comment="Verzweigung (SH-017, IDEF0): IDEF0 zeichnet an Gabelungen keinen Punkt; das Shape ist ein kleiner Kreis,\n"
                   "der nicht gedruckt wird (NonPrinting), mit einem Verbindungspunkt in der Mitte, an dem der zulaufende\n"
                   "Pfeil (ohne Spitze) und die Äste kleben.  ObjType 4: Verbinder weichen ihm nicht aus; GlueType 8: nur\n"
                   "der Punkt klebt.", line_style="Connector")
    bp.box(m, 3, 3, 0.12, 0.12)
    for k, v in c.CONN_LINES:
        m.cell(k, v)
    m.cells(ObjType="4", GlueType="8", NonPrinting="TRUE", HideText="TRUE")
    m.u("msvShapeCategories", q("IDEF0;Branch"))
    m.geom([c.ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")], nofill=True)
    m.conn([("Width*0.5", "Height*0.5", 0, 0)])
    return m


def label():
    m = BM("arrow_label", "Arrow label",
           T("Pfeilbeschriftung", "Arrow label", "Etiqueta de flecha", "Etichetta della freccia", "Étiquette de flèche"),
           T("Der Name eines Pfeils mit der Zacke zum Pfeil. Ziehen Sie den gelben Steuerpunkt auf den Pfeil.",
             "The name of an arrow with the squiggle to the arrow. Drag the yellow control handle onto the arrow.",
             "El nombre de una flecha con el trazo ondulado hacia ella. Arrastre el controlador amarillo sobre la flecha.",
             "Il nome di una freccia con il tratto ondulato verso di essa. Trascina la maniglia gialla sulla freccia.",
             "Le nom d'une flèche avec le trait ondulé vers elle. Faites glisser la poignée jaune sur la flèche."),
           kw("Beschriftung, Pfeilname, Zacke, Etikett, IDEF0", "label, arrow name, squiggle, tag, IDEF0",
              "etiqueta, nombre, trazo ondulado, IDEF0", "etichetta, nome, tratto ondulato, IDEF0",
              "étiquette, nom, trait ondulé, IDEF0"),
           comment="Pfeilbeschriftung (SH-017, IDEF0): der Text und die Zacke (squiggle), eine S-Linie aus zwei Kreisbögen vom\n"
                   "Rand des Textblocks (auf der Linie von seiner Mitte zum Steuerpunkt) bis zum Steuerpunkt Tip, den der\n"
                   "Nutzer auf den Pfeil zieht.  Liegt Tip im Textblock, ist die Zacke aus.  Linie aus der Verbinder-Liste\n"
                   "in der Farbe der Pfeile, Text dunkel auf der Seite.",
           text=T("Beschriftung", "Label", "Etiqueta", "Etichetta", "Étiquette"), style="Connector")
    bp.box(m, 25, 8, 1.0, 0.3)
    for k, v in c.CONN_LINES:
        m.cell(k, v)
    m.cells(ObjType="4", TxtWidth="Width", TxtHeight="Height", TxtPinX="Width*0.5", TxtPinY="Height*0.5",
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5")
    m.u("DX", "Controls.Tip-Width*0.5")
    m.u("DY", "Controls.Tip.Y-Height*0.5")
    m.u("K", "MAX(ABS(User.DX)/(Width*0.5),ABS(User.DY)/(Height*0.5))", None,
        "der Strahl von der Mitte zum Steuerpunkt verlässt den Textblock bei 1/K")
    m.u("X0", "Width*0.5+User.DX/MAX(User.K,1)")
    m.u("Y0", "Height*0.5+User.DY/MAX(User.K,1)")
    m.u("L", "MAX(SQRT((Controls.Tip-User.X0)^2+(Controls.Tip.Y-User.Y0)^2),0.01 mm)")
    m.u("Z", "MIN(User.L*0.18,1.5 mm)", "MIN(User.L*0.18,0.06 in)", "wie weit die Knicke der Zacke seitlich ausschlagen")
    # the unit normal of the way from the text to the tip, times Z
    m.u("NX", "-(Controls.Tip.Y-User.Y0)/User.L*User.Z")
    m.u("NY", "(Controls.Tip-User.X0)/User.L*User.Z")
    m.geom([moveto("User.X0", "User.Y0"),
            lineto("User.X0+(Controls.Tip-User.X0)*0.42+User.NX", "User.Y0+(Controls.Tip.Y-User.Y0)*0.42+User.NY"),
            lineto("User.X0+(Controls.Tip-User.X0)*0.58-User.NX", "User.Y0+(Controls.Tip.Y-User.Y0)*0.58-User.NY"),
            lineto("Controls.Tip", "Controls.Tip.Y")],
           nofill=True, noshow="User.K<=1", comment="die Zacke")
    m.controls([dict(name="Tip", x=("Width+6 mm", "Width+0.25 in"), y=("-6 mm", "-0.25 in"),
                     tip=T("Auf den Pfeil ziehen", "Drag onto the arrow", "Arrastrar sobre la flecha",
                           "Trascina sulla freccia", "Faire glisser sur la flèche"))])
    m.conn([])
    return m


def title_block():
    m = BM("title_block", "IDEF0 title block",
           T("Titelblock", "Title block", "Bloque de título", "Riquadro del titolo", "Cartouche"),
           T("Der Fuß des IDEF0-Formblatts: Knoten, Titel und Nummer des Diagramms; ohne Titel steht dort der Seitenname.",
             "The footer of the IDEF0 form: node, title and number of the diagram; without a title it shows the page name.",
             "El pie del formulario IDEF0: nodo, título y número del diagrama; sin título muestra el nombre de la página.",
             "Il piè di pagina del modulo IDEF0: nodo, titolo e numero del diagramma; senza titolo mostra il nome della pagina.",
             "Le pied du formulaire IDEF0 : nœud, titre et numéro du diagramme ; sans titre il affiche le nom de la page."),
           kw("Titelblock, Fußzeile, Knoten, Titel, Nummer, Formblatt, IDEF0", "title block, footer, node, title, number, form, IDEF0",
              "bloque de título, pie, nodo, título, número, IDEF0", "riquadro, piè di pagina, nodo, titolo, numero, IDEF0",
              "cartouche, pied, nœud, titre, numéro, IDEF0"),
           comment="Titelblock (SH-017, IDEF0): der Fuß des Formblatts nach FIPS 183 mit den Feldern Knoten (links), Titel\n"
                   "(Mitte) und Nummer (rechts), drei Teile mit Fugen (Designs ohne Shape-Linien); oben links in jedem Feld\n"
                   "die kleine Überschrift, darunter der Wert aus den Shape-Daten (Titel leer: der Seitenname).")
    bp.box(m, 180, 12, 7.0, 0.5)
    m.cells(ObjType="4", DisplayMode="1")
    m.u("G", "0.8 mm", "0.03 in", "die Fuge zwischen den Feldern")
    m.u("msvShapeCategories", q("IDEF0;TitleBlock"))
    m.prop(name="Node", label=T("Knoten", "Node", "Nodo", "Nodo", "Nœud"),
           prompt=T("Die Knotennummer des Diagramms, z. B. A0 oder A21", "The node number of the diagram, e.g. A0 or A21",
                    "El número de nodo del diagrama, p. ej. A0 o A21", "Il numero di nodo del diagramma, ad es. A0 o A21",
                    "Le numéro de nœud du diagramme, p. ex. A0 ou A21"), type=0, value=q("A0"))
    m.prop(name="Title", label=T("Titel", "Title", "Título", "Titolo", "Titre"),
           prompt=T("Der Name der zerlegten Aktivität; leer: der Seitenname", "The name of the detailed activity; empty: the page name",
                    "El nombre de la actividad detallada; vacío: el nombre de la página",
                    "Il nome dell'attività dettagliata; vuoto: il nome della pagina",
                    "Le nom de l'activité détaillée ; vide : le nom de la page"), type=0, value=q(""))
    m.prop(name="Number", label=T("Nummer", "Number", "Número", "Numero", "Numéro"),
           prompt=T("Die Nummer des Blatts (C-Nummer)", "The number of the sheet (C-number)", "El número de la hoja (número C)",
                    "Il numero del foglio (numero C)", "Le numéro de la feuille (numéro C)"), type=0, value=q(""))
    cells = [("Node", T("KNOTEN:", "NODE:", "NODO:", "NODO:", "NŒUD :"), "0", "0.2", "Sheet.1!Prop.Node", 0),
             ("Title", T("TITEL:", "TITLE:", "TÍTULO:", "TITOLO:", "TITRE :"), "0.2", "0.8",
              'IF(STRSAME(Sheet.1!Prop.Title,""),PAGENAME(),Sheet.1!Prop.Title)', 1),
             ("Number", T("NUMMER:", "NUMBER:", "NÚMERO:", "NUMERO:", "NUMÉRO :"), "0.8", "1", "Sheet.1!Prop.Number", 0)]
    for name, cap, f0, f1, value, align in cells:
        x0 = "0" if f0 == "0" else f"Width*{f0}+Sheet.1!User.G*0.5"
        x1 = "Width" if f1 == "1" else f"Width*{f1}-Sheet.1!User.G*0.5"
        p = Part(name, text={l: cap[l] + "\n{cp 1}{fld 0}" for l in c.LANGS})
        p.cells([("TxtPinX", f"({x0}+{x1})*0.5"), ("TxtPinY", "Height*0.5"), ("TxtWidth", f"{x1}-({x0})"), ("TxtHeight", "Height"),
                 ("TxtLocPinX", "TxtWidth*0.5"), ("TxtLocPinY", "TxtHeight*0.5"), ("VerticalAlign", "0"),
                 ("LeftMargin", "1 mm"), ("RightMargin", "1 mm"), ("TopMargin", "0.5 mm"), ("BottomMargin", "0.5 mm")])
        p.raw("[Character]\nRow  Size = 6 pt\nRow  Size = 10 pt; Style = 1")
        p.raw("[Paragraph]\nRow  HorzAlign = 0")
        p.fields([{"value": value, "format": q("@"), "type": 0}])
        p.geom(bp.poly([(x0, "0"), (x1, "0"), (x1, "Height"), (x0, "Height")]))
        m.add(p)
    return m


class LineEnd(BM):
    """a hidden line end master (line_end: true, stencils/README.md): drawn unstretched with its LocPin on
    the end of the line, x outward"""

    def render(self, gen):
        return super().render(gen).replace("hidden: true\n", "hidden: true\nline_end: true\n", 1)


def tunnel_end(file, nameu, names, prompts, comment, head):
    """the tunnel of IDEF0 (FIPS 183): a circle around the line, open where the line crosses it (an arc
    above and one below), its diameter about twice the arrowhead; with `head` the arrowhead inside,
    the circle's far edge at the tip, else the circle's outer edge on the end of the line"""
    m = LineEnd(file, nameu, names, prompts,
                kw("Tunnel, Linienende, IDEF0", "tunnel, line end, IDEF0", "túnel, extremo de línea, IDEF0", "tunnel, estremità, IDEF0",
                   "tunnel, extrémité, IDEF0"), comment=comment, hidden=True)
    m.cell("Width", "6 mm", "0.24 in").cell("Height", "6 mm", "0.24 in")
    m.cell("LocPinX", "Width").cell("LocPinY", "Height*0.5")
    m.cell("FillForegnd", "RGB(0,0,0)").cell("FillPattern", "GUARD(1)").cell("LineColor", "RGB(0,0,0)")
    # the gaps of the circle where the line runs through: 20 degrees either side
    k, s20, c20 = 0.6580, 0.3420, 0.9397
    cx, r = "Width*0.5", "Width*0.5"
    if head:
        m.geom([moveto("Width*0.5", "Height*0.5-Width*0.17"), lineto("Width", "Height*0.5"), lineto("Width*0.5", "Height*0.5+Width*0.17"),
                lineto("Width*0.5", "Height*0.5-Width*0.17")], comment="die Pfeilspitze, ihre Basis in der Mitte des Kreises")
    m.geom([moveto(f"{cx}-{r}*{c20}", f"Height*0.5+{r}*{s20}"), arcto(f"{cx}+{r}*{c20}", f"Height*0.5+{r}*{s20}", f"-{r}*{k}"),
            moveto(f"{cx}+{r}*{c20}", f"Height*0.5-{r}*{s20}"), arcto(f"{cx}-{r}*{c20}", f"Height*0.5-{r}*{s20}", f"-{r}*{k}")],
           nofill=True, comment="die Bögen über und unter der Linie")
    return m


def tunneled(file, nameu, names, prompts, keywords, comment, at_end):
    m = bp.link(file, nameu, names, prompts, keywords, comment,
                end='USE("IDEF0 tunnel end")' if at_end else "IF(Prop.Head,13,0)",
                begin="0" if at_end else 'USE("IDEF0 tunnel")', route=1)
    m.cell("EndArrowSize", "2").cell("Rounding", "2.5 mm", "0.1 in")
    m.u("msvShapeCategories", q("IDEF0;Arrow"))
    # Visio copies a line end master along with a shape only when a formula names it
    m.u("JFD_TunnelEnd", 'USE("IDEF0 tunnel end")' if at_end else 'USE("IDEF0 tunnel")')
    if not at_end:
        m.switch("Head", *HEAD_SWITCH, default=True)
    return m


def form():
    """the IDEF0 diagram form (FIPS 183): the header band (used at; author, project, notes; date, revision;
    status; reader; date; context), the working area, the footer (node, title, number)"""
    m = BM("form", "IDEF0 form",
           T("Formblatt", "Diagram form", "Formulario de diagrama", "Modulo del diagramma", "Formulaire de diagramme"),
           T("Das IDEF0-Formblatt einer Seite: Kopf mit Autor, Projekt, Datum und Status, die Arbeitsfläche, der Fuß mit Knoten, Titel und Nummer.",
             "The IDEF0 form of a page: header with author, project, date and status, the working area, the footer with node, title and number.",
             "El formulario IDEF0 de una página: cabecera con autor, proyecto, fecha y estado, el área de trabajo, el pie con nodo, título y número.",
             "Il modulo IDEF0 di una pagina: intestazione con autore, progetto, data e stato, l'area di lavoro, il piè con nodo, titolo e numero.",
             "Le formulaire IDEF0 d'une page : en-tête avec auteur, projet, date et état, la zone de travail, le pied avec nœud, titre et numéro."),
           kw("Formblatt, Formular, Rahmen, Kopf, Fuß, Titelblock, IDEF0", "diagram form, form, frame, header, footer, title block, IDEF0",
              "formulario, marco, cabecera, pie, IDEF0", "modulo, cornice, intestazione, piè, IDEF0", "formulaire, cadre, en-tête, pied, IDEF0"),
           comment="Formblatt (SH-017, IDEF0 nach FIPS 183): Rahmen der Seite (A4 bzw. Letter quer) mit dem Kopfband (etwa ein\n"
                   "Achtel der Höhe: Verwendet in | Autor, Projekt, Notizen 1-10 | Datum, Revision | Status Arbeitsstand, Entwurf,\n"
                   "Empfohlen, Veröffentlichung | Leser | Datum | Kontext) und dem Fuß (Knoten | Titel | Nummer).  Jedes Feld ist\n"
                   "ein Teil mit Fuge (Designs ohne Shape-Linien); Autor, Datum und Revision sind Felder der Dokumenteigenschaften,\n"
                   "der Rest Shape-Daten, der Status eine Typwahl mit Kreuz im Kästchen (Teil Marks, Ink).  Die Arbeitsfläche ist\n"
                   "leer (ohne Füllung); ObjType 4: Verbinder gehen über den Rahmen hinweg.")
    m.cell("Width", "277 mm", "10 in").cell("Height", "190 mm", "7.5 in")
    m.cells(ObjType="4", DisplayMode="1", SelectMode="0")
    m.u("G", "0.8 mm", "0.03 in", "die Fuge zwischen den Feldern")
    m.u("HH", "MIN(24 mm,Height*0.2)", "MIN(0.95 in,Height*0.2)", "die Höhe des Kopfbands")
    m.u("FH", "MIN(10 mm,Height*0.1)", "MIN(0.4 in,Height*0.1)", "die Höhe des Fußes")
    m.u("msvShapeCategories", q("IDEF0;Form"))
    status = [T("Arbeitsstand", "Working", "En trabajo", "Di lavoro", "De travail"),
              T("Entwurf", "Draft", "Borrador", "Bozza", "Ébauche"),
              T("Empfohlen", "Recommended", "Recomendado", "Raccomandato", "Recommandé"),
              T("Veröffentlichung", "Publication", "Publicación", "Pubblicazione", "Publication")]
    m.choice("Status", T("Status", "Status", "Estado", "Stato", "État"),
             T("Der Stand des Diagramms", "The state of the diagram", "El estado del diagrama", "Lo stato del diagramma", "L'état du diagramme"),
             status, default=0)
    def p(name, label, prompt, value=""):
        m.prop(name=name, label=label, prompt=prompt, type=0, value=q(value))
    p("UsedAt", T("Verwendet in", "Used at", "Usado en", "Usato in", "Utilisé dans"),
      T("Wo das Diagramm sonst verwendet wird", "Where else the diagram is used", "Dónde más se usa el diagrama",
        "Dove altro si usa il diagramma", "Où le diagramme est utilisé ailleurs"))
    p("Project", T("Projekt", "Project", "Proyecto", "Progetto", "Projet"),
      T("Das Projekt des Modells", "The project of the model", "El proyecto del modelo", "Il progetto del modello", "Le projet du modèle"))
    p("Reader", T("Leser", "Reader", "Lector", "Lettore", "Lecteur"),
      T("Wer das Diagramm gelesen hat", "Who read the diagram", "Quién leyó el diagrama", "Chi ha letto il diagramma", "Qui a lu le diagramme"))
    p("ReaderDate", T("Lesedatum", "Reader date", "Fecha de lectura", "Data di lettura", "Date de lecture"),
      T("Wann es gelesen wurde", "When it was read", "Cuándo se leyó", "Quando è stato letto", "Quand il a été lu"))
    p("Context", T("Kontext", "Context", "Contexto", "Contesto", "Contexte"),
      T("Die Lage im Elterndiagramm; TOP beim A-0", "Its place in the parent diagram; TOP on the A-0",
        "Su lugar en el diagrama padre; TOP en el A-0", "La posizione nel diagramma padre; TOP sull'A-0",
        "Sa place dans le diagramme parent ; TOP pour l'A-0"), "TOP")
    p("Node", T("Knoten", "Node", "Nodo", "Nodo", "Nœud"),
      T("Die Knotennummer des Diagramms, z. B. A0 oder A21", "The node number of the diagram, e.g. A0 or A21",
        "El número de nodo del diagrama, p. ej. A0 o A21", "Il numero di nodo del diagramma, ad es. A0 o A21",
        "Le numéro de nœud du diagramme, p. ex. A0 ou A21"), "A0")
    p("Title", T("Titel", "Title", "Título", "Titolo", "Titre"),
      T("Der Name der zerlegten Aktivität; leer: der Seitenname", "The name of the detailed activity; empty: the page name",
        "El nombre de la actividad detallada; vacío: el nombre de la página", "Il nome dell'attività dettagliata; vuoto: il nome della pagina",
        "Le nom de l'activité détaillée ; vide : le nom de la page"))
    p("Number", T("Nummer", "Number", "Número", "Numero", "Numéro"),
      T("Die Nummer des Blatts (C-Nummer)", "The number of the sheet (C-number)", "El número de la hoja (número C)",
        "Il numero del foglio (numero C)", "Le numéro de la feuille (numéro C)"))
    m.geom(c.RECT, nofill=True, comment="der Rahmen der Arbeitsfläche")
    G = "Sheet.1!User.G*0.5"
    top, hb = "Height", "Height-Sheet.1!User.HH"

    def cell(name, text, x0, x1, y0, y1, fields=(), size="6.5 pt", indent="1 mm"):
        xa = "0" if x0 == 0 else f"Width*{n(x0)}+{G}"
        xb = "Width" if x1 == 1 else f"Width*{n(x1)}-{G}"
        ya = y0 if y0 == "0" else f"{y0}+{G}"
        yb = y1 if y1 == "Height" else f"{y1}-{G}"
        q_ = Part(name, text=text)
        q_.cells([("TxtPinX", f"({xa}+{xb})*0.5"), ("TxtPinY", f"({ya}+{yb})*0.5"), ("TxtWidth", f"{xb}-({xa})"), ("TxtHeight", f"{yb}-({ya})"),
                  ("TxtLocPinX", "TxtWidth*0.5"), ("TxtLocPinY", "TxtHeight*0.5"), ("VerticalAlign", "0"),
                  ("LeftMargin", indent), ("RightMargin", "1 mm"), ("TopMargin", "0.5 mm"), ("BottomMargin", "0.5 mm")])
        q_.raw(f"[Character]\nRow  Size = {size}")
        q_.raw("[Paragraph]\nRow  HorzAlign = 0")
        if fields:
            q_.fields(list(fields))
        q_.geom(bp.poly([(xa, ya), (xb, ya), (xb, yb), (xa, yb)]))
        m.add(q_)

    def fld(v, date=False):
        return {"value": v, "format": q("ddddd"), "type": 5, "unit": "date"} if date else {"value": v, "format": q("@"), "type": 0}

    cap = lambda de, en, es, it, fr: T(de, en, es, it, fr)
    cell("UsedAt", {l: x + "\n{fld 0}" for l, x in cap("VERWENDET IN:", "USED AT:", "USADO EN:", "USATO IN:", "UTILISÉ DANS :").items()},
         0, 0.11, hb, top, [fld("Sheet.1!Prop.UsedAt")])
    notes = "  1  2  3  4  5  6  7  8  9  10"
    cell("Author", {l: a + " {fld 0}\n" + b + " {fld 1}\n" + c_ + notes for l, (a, b, c_) in
                    {"de": ("AUTOR:", "PROJEKT:", "NOTIZEN:"), "en": ("AUTHOR:", "PROJECT:", "NOTES:"),
                     "es": ("AUTOR:", "PROYECTO:", "NOTAS:"), "it": ("AUTORE:", "PROGETTO:", "NOTE:"),
                     "fr": ("AUTEUR :", "PROJET :", "NOTES :")}.items()},
         0.11, 0.37, hb, top, [fld("CREATOR()"), fld("Sheet.1!Prop.Project")])
    cell("Date", {l: a + " {fld 0}\n" + b + " {fld 1}" for l, (a, b) in
                  {"de": ("DATUM:", "REV.:"), "en": ("DATE:", "REV:"), "es": ("FECHA:", "REV.:"), "it": ("DATA:", "REV.:"),
                   "fr": ("DATE :", "RÉV. :")}.items()},
         0.37, 0.53, hb, top, [fld("DOCCREATION()", True), fld("DOCLASTSAVE()", True)])
    first_status = len(m.parts) + 2  # Sheet.N of the first status row: the group is 1, the parts follow
    for k, st in enumerate(status):
        y1 = f"Height-Sheet.1!User.HH*{n(k / 4)}" if k else "Height"
        y0 = f"Height-Sheet.1!User.HH*{n((k + 1) / 4)}"
        cell(f"Status{k}", {l: st[l].upper() for l in c.LANGS}, 0.53, 0.68, y0, y1, indent="5 mm")
    cell("Reader", {l: x + "\n{fld 0}" for l, x in cap("LESER:", "READER:", "LECTOR:", "LETTORE:", "LECTEUR :").items()},
         0.68, 0.81, hb, top, [fld("Sheet.1!Prop.Reader")])
    cell("ReaderDate", {l: x + "\n{fld 0}" for l, x in cap("DATUM:", "DATE:", "FECHA:", "DATA:", "DATE :").items()},
         0.81, 0.88, hb, top, [fld("Sheet.1!Prop.ReaderDate")])
    cell("Context", {l: x + "\n{fld 0}" for l, x in cap("KONTEXT:", "CONTEXT:", "CONTEXTO:", "CONTESTO:", "CONTEXTE :").items()},
         0.88, 1, hb, top, [fld("Sheet.1!Prop.Context")])
    fh = "Sheet.1!User.FH"
    for name, capt, x0, x1, value in [("Node", cap("KNOTEN:", "NODE:", "NODO:", "NODO:", "NŒUD :"), 0, 0.17, "Sheet.1!Prop.Node"),
                                      ("Title", cap("TITEL:", "TITLE:", "TÍTULO:", "TITOLO:", "TITRE :"), 0.17, 0.76,
                                       'IF(STRSAME(Sheet.1!Prop.Title,""),PAGENAME(),Sheet.1!Prop.Title)'),
                                      ("Number", cap("NUMMER:", "NUMBER:", "NÚMERO:", "NUMERO:", "NUMÉRO :"), 0.76, 1, "Sheet.1!Prop.Number")]:
        cell(name, {l: capt[l] + " {fld 0}" for l in c.LANGS}, x0, x1, "0", fh, [fld(value)], size="9 pt")
    # the status boxes and the cross in the one chosen, in the line colour of the first status row (Ink)
    ink = Part("Marks").cells([(k2, v.replace("Sheet.2!", f"Sheet.{first_status}!")) for k2, v in bp.INK])
    bx = "Width*0.53+Sheet.1!User.G+1.2 mm"
    for k in range(4):
        yc = f"Height-Sheet.1!User.HH*{n((k + 0.5) / 4)}"
        ink.geom(bp.poly([(bx, f"{yc}-1 mm"), (f"{bx}+2 mm", f"{yc}-1 mm"), (f"{bx}+2 mm", f"{yc}+1 mm"), (bx, f"{yc}+1 mm")]),
                 nofill=True, comment=f"das Kästchen von Status {k}")
        ink.geom([moveto(bx, f"{yc}-1 mm"), lineto(f"{bx}+2 mm", f"{yc}+1 mm"), moveto(bx, f"{yc}+1 mm"), lineto(f"{bx}+2 mm", f"{yc}-1 mm")],
                 nofill=True, noshow=f"Sheet.1!User.Status<>{k}")
    m.add(ink)
    return m


def text_8pt():
    m = BM("text_8pt", "Text block 8 pt",
           T("Textblock 8 pt", "Text block 8 pt", "Bloque de texto 8 pt", "Blocco di testo 8 pt", "Bloc de texte 8 pt"),
           T("Ein Text ohne Rahmen in 8 pt, etwa für Notizen und ICOM-Kennungen.", "A text without a frame in 8 pt, e.g. for notes and ICOM codes.",
             "Un texto sin marco en 8 pt, p. ej. para notas y códigos ICOM.", "Un testo senza cornice in 8 pt, ad es. per note e codici ICOM.",
             "Un texte sans cadre en 8 pt, p. ex. pour des notes et des codes ICOM."),
           kw("Text, Textblock, 8 pt, Notiz, ICOM, IDEF0", "text, text block, 8 pt, note, ICOM, IDEF0", "texto, bloque, 8 pt, nota, IDEF0",
              "testo, blocco, 8 pt, nota, IDEF0", "texte, bloc, 8 pt, note, IDEF0"),
           comment="Textblock 8 pt (SH-017, IDEF0): Text ohne Linie und Füllung (Formatvorlage Text Only) in fester Größe 8 pt,\n"
                   "links oben im Kasten (begründete Ausnahme: die feste Schriftgröße ist der Sinn des Shapes).",
           text=T("Text", "Text", "Texto", "Testo", "Texte"), style="Text Only")
    bp.box(m, 30, 8, 1.25, 0.3)
    m.cells(VerticalAlign="0", ObjType="4")
    m.geom(c.RECT, nofill=True, noline=True)
    m.raw("[Character]\nRow  Size = 8 pt")
    m.raw("[Paragraph]\nRow  HorzAlign = 0")
    return m


def masters():
    ms = [activity()] + arrows()
    ms.append(tunneled("arrow_tunnel_end", "IDEF0 arrow tunneled at end",
                       T("Pfeil, Tunnel am Ziel", "Arrow tunneled at end", "Flecha con túnel en el destino", "Freccia con tunnel alla destinazione",
                         "Flèche en tunnel à l'arrivée"),
                       T("Ein Pfeil, der im Detaildiagramm des Kastens am Ende nicht erscheint (Klammern um die Spitze).",
                         "An arrow that does not appear on the detail diagram of the box at its end (parentheses around the head).",
                         "Una flecha que no aparece en el diagrama de detalle de la caja del extremo (paréntesis alrededor de la punta).",
                         "Una freccia che non compare nel diagramma di dettaglio del riquadro alla fine (parentesi attorno alla punta).",
                         "Une flèche qui n'apparaît pas dans le diagramme de détail de la boîte d'arrivée (parenthèses autour de la pointe)."),
                       kw("Tunnel, Pfeil, Klammern, verborgen, IDEF0", "tunnel, arrow, parentheses, hidden, IDEF0", "túnel, flecha, paréntesis, IDEF0",
                          "tunnel, freccia, parentesi, IDEF0", "tunnel, flèche, parenthèses, IDEF0"),
                       "Pfeil, Tunnel am Ziel (SH-017, IDEF0): der Pfeil mit dem Linienende USE(\"IDEF0 tunnel end\"): Spitze und die\n"
                       "Klammern (ein fast geschlossener Kreis, Bögen über und unter der Linie) um ihre Basis.", True))
    ms.append(tunneled("arrow_tunnel_start", "IDEF0 arrow tunneled at start",
                       T("Pfeil, Tunnel an der Quelle", "Arrow tunneled at start", "Flecha con túnel en el origen", "Freccia con tunnel all'origine",
                         "Flèche en tunnel au départ"),
                       T("Ein Pfeil, der im Elterndiagramm nicht erscheint (Klammern am freien Anfang).",
                         "An arrow that does not appear on the parent diagram (parentheses at its free start).",
                         "Una flecha que no aparece en el diagrama padre (paréntesis en el inicio libre).",
                         "Una freccia che non compare nel diagramma padre (parentesi all'inizio libero).",
                         "Une flèche qui n'apparaît pas dans le diagramme parent (parenthèses au début libre)."),
                       kw("Tunnel, Pfeil, Klammern, Grenze, IDEF0", "tunnel, arrow, parentheses, boundary, IDEF0", "túnel, flecha, paréntesis, IDEF0",
                          "tunnel, freccia, parentesi, IDEF0", "tunnel, flèche, parenthèses, IDEF0"),
                       "Pfeil, Tunnel an der Quelle (SH-017, IDEF0): der Pfeil mit dem Linienende USE(\"IDEF0 tunnel\") am Anfang:\n"
                       "die Klammern, ihr äußerer Rand am Anfang der Linie.", False))
    ms += [branch_point(), label(), text_8pt(), title_block(), form()]
    ms.append(tunnel_end("tunnel_head", "IDEF0 tunnel end",
                         T("Tunnel mit Spitze", "Tunnel with head", "Túnel con punta", "Tunnel con punta", "Tunnel avec pointe"),
                         T("Linienende: Pfeilspitze in Tunnelklammern.", "Line end: arrowhead in tunnel parentheses.",
                           "Extremo de línea: punta en paréntesis de túnel.", "Estremità: punta tra parentesi di tunnel.",
                           "Extrémité : pointe entre parenthèses de tunnel."),
                         "Linienende Tunnel mit Spitze (verborgen, line_end): die Pfeilspitze, ihre Basis in der Mitte eines fast\n"
                         "geschlossenen Kreises (Bögen über und unter der Linie, je 20° offen), dessen fernes Ende die Spitze ist; schwarz,\n"
                         "Visio setzt die Linienfarbe ein.", True))
    ms.append(tunnel_end("tunnel", "IDEF0 tunnel",
                         T("Tunnel", "Tunnel", "Túnel", "Tunnel", "Tunnel"),
                         T("Linienende: Tunnelklammern.", "Line end: tunnel parentheses.", "Extremo de línea: paréntesis de túnel.",
                           "Estremità: parentesi di tunnel.", "Extrémité : parenthèses de tunnel."),
                         "Linienende Tunnel (verborgen, line_end): der fast geschlossene Kreis, sein äußerer Rand auf dem Ende der Linie.", False))
    return ms


ORDER = ["activity", "arrow", "arrow_straight", "arrow_segment", "arrow_tunnel_end", "arrow_tunnel_start", "branch_point", "arrow_label",
         "text_8pt", "title_block", "form", "tunnel_head", "tunnel"]

HEAD = dict(stencil="IDEF0 Diagram Shapes", file=FOLDER, category="flowchart", quick=3,
            name=T("IDEF0-Diagramm-Shapes", "IDEF0 diagram shapes", "Formas de diagrama IDEF0", "Forme per diagrammi IDEF0",
                   "Formes de diagramme IDEF0"),
            comment="IDEF0-Diagramm-Shapes (SH-017, JD43): Funktionsmodelle nach FIPS 183 / IEEE 1320.1 (Normform, F2):\n"
                    "Aktivitäten mit ICOM-Seiten, Pfeile als Verbinder, die an der Seite ihres Punkts kleben, Verzweigung,\n"
                    "Pfeilbeschriftung mit Zacke, Titelblock.")

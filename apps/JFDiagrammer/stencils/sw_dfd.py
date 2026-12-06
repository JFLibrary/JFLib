#!/usr/bin/env python3
# sw_dfd.py -- (JD42) the data flow stencils: SH-244 Datenflussdiagramm-Shapes (DFD after Yourdon and
# DeMarco, with Ward and Mellor's control elements and the state diagram and entity symbols of
# structured analysis) and SH-246 Gane-Sarson.  Used by make_software.py; not a generator itself.
#
# Drawn to the notation (F2), in the NetLab style: style Normal (fill, line, type from the design),
# 5 mm grid.  Processes carry their number and name as shape data the text shows as fields
# (sw_common.number_name); flows are dynamic connectors (sw_common/flow.inc), Yourdon's curved
# (ConLineRouteExt 2), Gane-Sarson's with right angles.  Lines on a face (the bands of a Gane-Sarson
# process, the ID box of a store) come from the connector list and turn white in Kontrast
# (sw_common.line_part, JD29's headings).  Visio's names are in each master's comment.

from sw_common import (SM, SPart, T, mm, q, LANGS, five, sec, poly, moveto, lineto, arcto, ellipse_row, plus, minus,
                       prop_text, prop_bool, act_toggle, four_points, category, text_block, rect_rows, round_rect_rows,
                       circle_points, number_name, flow, line_part)

# ------------------------------------------------------------------------------- shared texts

NUM_PROMPT = T("Die Nummer des Prozesses (Ebene und Stelle, z. B. 1.2)", "The number of the process (level and place, e.g. 1.2)",
               "El número del proceso (nivel y posición, p. ej. 1.2)", "Il numero del processo (livello e posizione, ad es. 1.2)",
               "Le numéro du processus (niveau et rang, p. ex. 1.2)")
NAME_PROMPT = T("Was der Prozess tut, Verb und Objekt (z. B. Bestellung prüfen)", "What the process does, verb and object (e.g. Check order)",
                "Lo que hace el proceso, verbo y objeto (p. ej. Comprobar pedido)", "Cosa fa il processo, verbo e oggetto (ad es. Verifica ordine)",
                "Ce que fait le processus, verbe et objet (p. ex. Vérifier la commande)")
PROCESS = T("Prozess", "Process", "Proceso", "Processo", "Processus")

STORE_NUM_PROMPT = T("Die Kennung des Speichers (z. B. D1)", "The identifier of the store (e.g. D1)", "El identificador del almacén (p. ej. D1)",
                     "L'identificativo dell'archivio (ad es. D1)", "L'identifiant du stockage (p. ex. D1)")
STORE_NAME_PROMPT = T("Was der Speicher hält (z. B. Kunden)", "What the store holds (e.g. Customers)", "Lo que guarda el almacén (p. ej. Clientes)",
                      "Cosa contiene l'archivio (ad es. Clienti)", "Ce que contient le stockage (p. ex. Clients)")
STORE = T("Datenspeicher", "Data store", "Almacén de datos", "Archivio dati", "Stockage de données")

TYPED = T(" Tippen Sie zwei Zeilen, Nummer und Name, oder eine für den Namen allein.",
          " Type two lines, number and name, or one for the name alone.",
          " Escriba dos líneas, número y nombre, o una sola para el nombre.",
          " Digita due righe, numero e nome, oppure una per il solo nome.",
          " Tapez deux lignes, numéro et nom, ou une seule pour le nom.")


def plus5(a, b):
    return {l: a[l] + b[l] for l in LANGS}


# ------------------------------------------------------------------------------- SH-244 Yourdon/DeMarco

def bubble(file, nu, names, prompt, kw, comment, dashed=False):
    m = SM(file, nu, names, plus5(prompt, TYPED), kw, comment, mm(30, 1.25), mm(30, 1.25))
    number_name(m, "1", PROCESS, NUM_PROMPT, NAME_PROMPT)
    m.geom(sec([ellipse_row("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")], noline=dashed))
    text_block(m, w="Width*0.8", h="Height*0.7")
    circle_points(m)
    m.cell("ObjType", "1")
    category(m, "DFD;Process")
    if dashed:
        # the dashed ring as a line of the connector list: white on the full face in Kontrast
        ring = line_part("Ring", [ellipse_row("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")], comment="der gestrichelte Rand")
        ring.cell("LinePattern", "2")
        m.cell("DisplayMode", "1")
        m.part(ring)
    return m


def process():
    return bubble("process", "DFD process",
                  T("Prozess", "Process", "Proceso", "Processo", "Processus"),
                  T("Prozess (Yourdon/DeMarco): ein Kreis mit Nummer und Name aus den Shape-Daten.",
                    "Process (Yourdon/DeMarco): a circle with number and name from the shape data.",
                    "Proceso (Yourdon/DeMarco): un círculo con número y nombre de los datos de forma.",
                    "Processo (Yourdon/DeMarco): un cerchio con numero e nome dai dati della forma.",
                    "Processus (Yourdon/DeMarco) : un cercle avec numéro et nom issus des données de forme."),
                  T("Prozess, Kreis, Blase, Datenfluss, DFD, Yourdon, DeMarco", "process, circle, bubble, data flow, DFD, Yourdon, DeMarco",
                    "proceso, círculo, burbuja, flujo de datos, DFD, Yourdon", "processo, cerchio, bolla, flusso di dati, DFD, Yourdon",
                    "processus, cercle, bulle, flux de données, DFD, Yourdon"),
                  "Prozess nach Yourdon/DeMarco: Kreis Ø 30 mm (US 1,25 in), Nummer über dem Namen als Felder\n"
                  "(Prop.Number, Prop.Name).  Visio: „Datenverarbeitung“.")


def control_process():
    return bubble("control_process", "DFD control process",
                  T("Steuerprozess", "Control process", "Proceso de control", "Processo di controllo", "Processus de contrôle"),
                  T("Steuerprozess (Ward/Mellor): ein gestrichelter Kreis, der Steuerflüsse verarbeitet; Nummer und Name aus den Shape-Daten.",
                    "Control process (Ward/Mellor): a dashed circle that handles control flows; number and name from the shape data.",
                    "Proceso de control (Ward/Mellor): un círculo discontinuo que trata flujos de control; número y nombre de los datos de forma.",
                    "Processo di controllo (Ward/Mellor): un cerchio tratteggiato che gestisce flussi di controllo; numero e nome dai dati della forma.",
                    "Processus de contrôle (Ward/Mellor) : un cercle en tirets qui traite des flux de contrôle ; numéro et nom issus des données de forme."),
                  T("Steuerprozess, Steuerung, Echtzeit, Ward, Mellor, gestrichelt, DFD", "control process, control, real time, Ward, Mellor, dashed, DFD",
                    "proceso de control, tiempo real, Ward, Mellor, DFD", "processo di controllo, tempo reale, Ward, Mellor, DFD",
                    "processus de contrôle, temps réel, Ward, Mellor, DFD"),
                  "Steuerprozess (Erweiterung für Echtzeitsysteme nach Ward/Mellor): Kreis Ø 30 mm ohne eigenen Rand, der Rand\n"
                  "gestrichelt im Teil Ring (LinePattern 2, begründete Ausnahme: die Strichelung ist die Bedeutung; Verbinder-Liste,\n"
                  "in Kontrast weiß).  Bei Visio nicht vorhanden.",
                  dashed=True)


def multiple_process():
    m = SM("multiple_process", "DFD multiple process", T("Mehrfachprozess", "Multiple process", "Proceso múltiple", "Processo multiplo",
                                                         "Processus multiple"),
           plus5(T("Mehrfachprozess: mehrere gleiche Prozesse, ein Kreis vor einem zweiten; Nummer und Name aus den Shape-Daten.",
                   "Multiple process: several alike processes, one circle in front of another; number and name from the shape data.",
                   "Proceso múltiple: varios procesos iguales, un círculo delante de otro; número y nombre de los datos de forma.",
                   "Processo multiplo: più processi uguali, un cerchio davanti a un altro; numero e nome dai dati della forma.",
                   "Processus multiple : plusieurs processus identiques, un cercle devant un autre ; numéro et nom issus des données de forme."), TYPED),
           T("Mehrfachprozess, mehrfach, Instanzen, Kreis, DFD", "multiple process, multiple instances, circle, DFD", "proceso múltiple, instancias, DFD",
             "processo multiplo, istanze, DFD", "processus multiple, instances, DFD"),
           "Mehrfachprozess: zwei Kreise, der hintere 3 mm nach rechts oben versetzt (Teile Back und Front, damit\n"
           "Visio die Überdeckung nicht ausspart).  Visio: „Mehrfachverarbeitung“ (doppelter Kreis).", mm(30, 1.25), mm(30, 1.25))
    number_name(m, "1", PROCESS, NUM_PROMPT, NAME_PROMPT)
    text_block(m, x="Width*0.45", y="Height*0.45", w="Width*0.7", h="Height*0.6")
    circle_points(m, eight=False)
    m.cell("ObjType", "1")
    category(m, "DFD;Process")
    d = "Sheet.1!Width*0.1"
    for name, x, y in (("Back", f"Sheet.1!Width*0.55", f"Sheet.1!Height*0.55"), ("Front", "Sheet.1!Width*0.45", "Sheet.1!Height*0.45")):
        p = SPart(name)
        p.place(x, y, "Sheet.1!Width*0.9", "Sheet.1!Height*0.9")
        p.cell("LockTextEdit", "1")
        p.geom(sec([ellipse_row("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")]))
        m.part(p)
    seam = line_part("Seam", [ellipse_row("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")],
                     comment="der Rand des vorderen Kreises aus der Verbinder-Liste: in Kontrast weiß, trennt die Kreise")
    seam.place("Sheet.1!Width*0.45", "Sheet.1!Height*0.45", "Sheet.1!Width*0.9", "Sheet.1!Height*0.9")
    m.part(seam)
    return m


def external_entity():
    m = SM("external_entity", "DFD external entity",
           T("Externe Einheit", "External entity", "Entidad externa", "Entità esterna", "Entité externe"),
           T("Externe Einheit (Quelle oder Senke): ein Rechteck für Personen, Stellen und Systeme außerhalb des Systems.",
             "External entity (source or sink): a rectangle for people, units and systems outside the system.",
             "Entidad externa (origen o destino): un rectángulo para personas, unidades y sistemas fuera del sistema.",
             "Entità esterna (sorgente o destinazione): un rettangolo per persone, unità e sistemi esterni al sistema.",
             "Entité externe (source ou destination) : un rectangle pour les personnes, services et systèmes hors du système."),
           T("externe Einheit, Terminator, Quelle, Senke, Akteur, DFD", "external entity, terminator, source, sink, actor, DFD",
             "entidad externa, terminador, origen, destino, DFD", "entità esterna, terminatore, sorgente, destinazione, DFD",
             "entité externe, terminateur, source, destination, DFD"),
           "Externe Einheit nach Yourdon/DeMarco: Rechteck 30 x 20 mm (US 1,25 x 0,75 in).  Visio: „Externe Einheit“.",
           mm(30, 1.25), mm(20, 0.75), text=T("Kunde", "Customer", "Cliente", "Cliente", "Client"))
    m.geom(sec(rect_rows("0", "0", "Width", "Height")))
    text_block(m)
    four_points(m)
    m.cell("ObjType", "1")
    category(m, "DFD;External")
    return m


def store_lines(file, nu, names, prompt, kw, comment, dashed=False):
    """Yourdon's store: two parallel lines (lines of the connector list, so they show in Kontrast),
    an invisible face between them takes the click"""
    m = SM(file, nu, names, prompt, kw, comment, mm(40, 1.5), mm(10, 0.4), style="Connector",
           text=T("Kunden", "Customers", "Clientes", "Clienti", "Clients"))
    m.cells(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", QuickStyleFillMatrix="100",
            QuickStyleFontMatrix="100", BeginArrow="0", EndArrow="0", LinePattern="2" if dashed else "1")
    m.cell("FillForegndTrans", "100%")
    m.geom(sec(rect_rows("0", "0", "Width", "Height"), noline=True, comment="die Fläche zwischen den Linien (durchsichtig, nimmt den Klick)"))
    m.geom(sec([moveto("0", "Height"), lineto("Width", "Height"), moveto("0", "0"), lineto("Width", "0")], nofill=True,
               comment="die beiden Linien"))
    text_block(m)
    four_points(m)
    category(m, "DFD;Store")
    return m


def data_store():
    return store_lines("data_store", "DFD data store", STORE,
                       T("Datenspeicher (Yourdon): zwischen zwei Linien der Name des Speichers.",
                         "Data store (Yourdon): the name of the store between two lines.",
                         "Almacén de datos (Yourdon): el nombre del almacén entre dos líneas.",
                         "Archivio dati (Yourdon): il nome dell'archivio tra due linee.",
                         "Stockage de données (Yourdon) : le nom du stockage entre deux lignes."),
                       T("Datenspeicher, Speicher, Datei, Tabelle, Ablage, DFD", "data store, store, file, table, DFD",
                         "almacén de datos, archivo, tabla, DFD", "archivio dati, file, tabella, DFD", "stockage de données, fichier, table, DFD"),
                       "Datenspeicher nach Yourdon: zwei waagrechte Linien 40 mm lang, 10 mm Abstand (US 1,5 x 0,4 in),\n"
                       "Linien aus der Verbinder-Liste (Kontrast).  Visio: „Datenspeicher“.")


def event_store():
    return store_lines("event_store", "DFD event store",
                       T("Ereignisspeicher", "Event store", "Almacén de eventos", "Archivio di eventi", "Stockage d'événements"),
                       T("Ereignisspeicher (Ward/Mellor): ein Speicher für Steuerereignisse zwischen zwei gestrichelten Linien.",
                         "Event store (Ward/Mellor): a store for control events between two dashed lines.",
                         "Almacén de eventos (Ward/Mellor): un almacén de eventos de control entre dos líneas discontinuas.",
                         "Archivio di eventi (Ward/Mellor): un archivio di eventi di controllo tra due linee tratteggiate.",
                         "Stockage d'événements (Ward/Mellor) : un stockage d'événements de contrôle entre deux lignes en tirets."),
                       T("Ereignisspeicher, Steuerspeicher, Echtzeit, Ward, Mellor, DFD", "event store, control store, real time, Ward, Mellor, DFD",
                         "almacén de eventos, tiempo real, DFD", "archivio di eventi, tempo reale, DFD", "stockage d'événements, temps réel, DFD"),
                       "Ereignisspeicher (Ward/Mellor): wie der Datenspeicher, gestrichelt (LinePattern 2).  Bei Visio nicht vorhanden.",
                       dashed=True)


def cloud_rows():
    """a cloud: eight bumps on an ellipse, counter-clockwise, each an arc bowed outward"""
    import math
    pts = []
    for k in range(8):
        a = math.radians(-90 + 45 * k + 10)
        pts.append((0.5 + 0.40 * math.cos(a), 0.5 + 0.36 * math.sin(a)))
    rows = [moveto(f"Width*{pts[0][0]:.4f}", f"Height*{pts[0][1]:.4f}")]
    for k in range(1, 9):
        x, y = pts[k % 8]
        rows.append(arcto(f"Width*{x:.4f}", f"Height*{y:.4f}", "MIN(Width,Height)*0.11"))
    return rows


def cloud_points(m):
    """connection points on the cloud's outline: bottom, right, top, left"""
    m.conn("Width*0.5", "Height*0.06", 0, 1).conn("Width*0.95", "Height*0.5", -1, 0).conn("Width*0.5", "Height*0.94", 0, -1)
    m.conn("Width*0.05", "Height*0.5", 1, 0)


def dfd_object():
    m = SM("object", "DFD object", T("Objekt", "Object", "Objeto", "Oggetto", "Objet"),
           T("Objekt: eine Wolke für etwas außerhalb des Modells oder noch Unbestimmtes.",
             "Object: a cloud for something outside the model or not yet defined.",
             "Objeto: una nube para algo fuera del modelo o aún indefinido.",
             "Oggetto: una nuvola per qualcosa fuori dal modello o non ancora definito.",
             "Objet : un nuage pour quelque chose hors du modèle ou pas encore défini."),
           T("Objekt, Wolke, extern, unbestimmt, DFD", "object, cloud, external, undefined, DFD", "objeto, nube, externo, DFD",
             "oggetto, nuvola, esterno, DFD", "objet, nuage, externe, DFD"),
           "Objekt: Wolke 40 x 25 mm (US 1,5 x 1 in) aus acht Bögen.  Visio: „Objekt“ (Wolkenform).", mm(40, 1.5), mm(25, 1),
           text=T("Objekt", "Object", "Objeto", "Oggetto", "Objet"))
    m.geom(sec(cloud_rows()))
    text_block(m, w="Width*0.7", h="Height*0.6")
    cloud_points(m)
    category(m, "DFD;Object")
    return m


FLOW_KW = T("Datenfluss, Fluss, Pfeil, Verbinder, DFD", "data flow, flow, arrow, connector, DFD", "flujo de datos, flecha, conector, DFD",
            "flusso di dati, freccia, connettore, DFD", "flux de données, flèche, connecteur, DFD")
FLOW_TEXT = T("Daten", "Data", "Datos", "Dati", "Données")


def flows():
    out = []
    out.append(flow("data_flow", "DFD data flow", T("Datenfluss", "Data flow", "Flujo de datos", "Flusso di dati", "Flux de données"),
                    T("Datenfluss (Yourdon): ein gebogener Pfeil; der Text ist der Name der Daten. Kleben Sie die Enden an Prozesse und Speicher.",
                      "Data flow (Yourdon): a curved arrow; the text is the name of the data. Glue the ends to processes and stores.",
                      "Flujo de datos (Yourdon): una flecha curva; el texto es el nombre de los datos. Pegue los extremos a procesos y almacenes.",
                      "Flusso di dati (Yourdon): una freccia curva; il testo è il nome dei dati. Incolla le estremità a processi e archivi.",
                      "Flux de données (Yourdon) : une flèche courbe ; le texte est le nom des données. Collez les extrémités aux processus et stockages."),
                    FLOW_KW, "Datenfluss nach Yourdon: dynamischer Verbinder, gebogen (ConLineRouteExt 2), Pfeil 13 am Ende.\n"
                    "Visio: „Mitte an Mitte 1“.", end=13, curved=True, text=FLOW_TEXT))
    out.append(flow("data_flow_straight", "DFD straight data flow",
                    T("Datenfluss gerade", "Straight data flow", "Flujo de datos recto", "Flusso di dati diritto", "Flux de données droit"),
                    T("Datenfluss als gerade Linie mit Pfeil; der Text ist der Name der Daten.",
                      "Data flow as a straight line with an arrow; the text is the name of the data.",
                      "Flujo de datos como línea recta con flecha; el texto es el nombre de los datos.",
                      "Flusso di dati come linea diritta con freccia; il testo è il nome dei dati.",
                      "Flux de données en ligne droite avec flèche ; le texte est le nom des données."),
                    FLOW_KW, "Datenfluss gerade: dynamischer Verbinder, gerade (ShapeRouteStyle 2), Pfeil 13.  Visio: „Mitte an Mitte 2“.",
                    end=13, straight=True, text=FLOW_TEXT))
    out.append(flow("dialog_flow", "DFD dialog flow",
                    T("Dialogfluss", "Dialog flow", "Flujo de diálogo", "Flusso di dialogo", "Flux de dialogue"),
                    T("Dialogfluss: ein gebogener Pfeil mit Spitzen an beiden Enden für Frage und Antwort.",
                      "Dialog flow: a curved arrow with heads at both ends for request and response.",
                      "Flujo de diálogo: una flecha curva con puntas en ambos extremos para petición y respuesta.",
                      "Flusso di dialogo: una freccia curva con punte a entrambe le estremità per richiesta e risposta.",
                      "Flux de dialogue : une flèche courbe avec des pointes aux deux extrémités pour la demande et la réponse."),
                    FLOW_KW, "Dialogfluss (Yourdon): gebogen, Pfeil 13 an beiden Enden.", begin=13, end=13, curved=True, text=FLOW_TEXT))
    out.append(flow("control_flow", "DFD control flow",
                    T("Steuerfluss", "Control flow", "Flujo de control", "Flusso di controllo", "Flux de contrôle"),
                    T("Steuerfluss (Ward/Mellor): ein gestrichelter, gebogener Pfeil für Signale und Ereignisse.",
                      "Control flow (Ward/Mellor): a dashed curved arrow for signals and events.",
                      "Flujo de control (Ward/Mellor): una flecha curva discontinua para señales y eventos.",
                      "Flusso di controllo (Ward/Mellor): una freccia curva tratteggiata per segnali ed eventi.",
                      "Flux de contrôle (Ward/Mellor) : une flèche courbe en tirets pour les signaux et événements."),
                    T("Steuerfluss, Signal, Ereignis, gestrichelt, Echtzeit, DFD", "control flow, signal, event, dashed, real time, DFD",
                      "flujo de control, señal, evento, DFD", "flusso di controllo, segnale, evento, DFD", "flux de contrôle, signal, événement, DFD"),
                    "Steuerfluss (Ward/Mellor): gebogen, gestrichelt (LinePattern 2), Pfeil 13.", end=13, pattern=2, curved=True,
                    categories="DFD;Control", text=T("Signal", "Signal", "Señal", "Segnale", "Signal")))
    return out


def loop():
    """a flow from a process back to itself: a 1D arc above the line between its ends"""
    m = SM("loop", "DFD loop", T("Schleife", "Loop", "Bucle", "Ciclo", "Boucle"),
           T("Schleife: ein Datenfluss, der zum selben Prozess zurückkehrt. Kleben Sie beide Enden an den Prozess.",
             "Loop: a data flow that returns to the same process. Glue both ends to the process.",
             "Bucle: un flujo de datos que vuelve al mismo proceso. Pegue ambos extremos al proceso.",
             "Ciclo: un flusso di dati che torna allo stesso processo. Incolla entrambe le estremità al processo.",
             "Boucle : un flux de données qui revient au même processus. Collez les deux extrémités au processus."),
           T("Schleife, Rückbezug, Datenfluss, Bogen, DFD", "loop, self flow, data flow, arc, DFD", "bucle, flujo de datos, arco, DFD",
             "ciclo, flusso di dati, arco, DFD", "boucle, flux de données, arc, DFD"),
           "Schleife: 1D-Shape, ein Kreisbogen über der Strecke zwischen den Enden (10 mm), 12 mm hoch, Pfeil 13 am Ende;\n"
           "ein Spiegeln (FlipY) legt ihn unter die Strecke.  Visio: „Schleife auf Mitte 1“ und „2“.", None, None,
           style="Connector", text=FLOW_TEXT)
    m.cells(BeginX=("0 mm", "0 in"), BeginY=("12 mm", "0.5 in"), EndX=("10 mm", "0.4 in"), EndY=("12 mm", "0.5 in"))
    m.cell("Height", "24 mm", "1 in")
    m.cells(QuickStyleType="3", BeginArrow="0", EndArrow="13")
    m.geom(sec([moveto("0", "Height*0.5"), "EllipticalArcTo  X = Width; Y = Height*0.5; A = Width*0.5; B = Height; C = 0 deg; D = 1\n"],
               nofill=True))
    m.cells(TxtWidth=("30 mm", "1.25 in"), TxtHeight=("8 mm", "0.3 in"), TxtPinX="Width*0.5", TxtPinY=("Height+4 mm", "Height+0.15 in"),
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", TxtAngle="IF(BITXOR(FlipX,FlipY),1,-1)*Angle")
    m.cell("GlueType", "2")
    category(m, "DFD;Flow")
    return m


# ------------------------------------------------------------------------------- state diagram and entities

def box_master(file, nu, names, prompts, kw, comment, w, h, text, cats, diamond=False):
    m = SM(file, nu, names, prompts, kw, comment, w, h, text=text)
    if diamond:
        m.geom(sec(poly([("Width*0.5", "0"), ("Width", "Height*0.5"), ("Width*0.5", "Height"), ("0", "Height*0.5")])))
        text_block(m, w="Width*0.7", h="Height*0.7")
    else:
        m.geom(sec(rect_rows("0", "0", "Width", "Height")))
        text_block(m)
    four_points(m)
    m.cell("ObjType", "1")
    category(m, cats)
    return m


STATE = T("Zustand", "State", "Estado", "Stato", "État")
STATE_KW = T("Zustand, Zustandsdiagramm, Steuerung, Echtzeit, Yourdon", "state, state transition diagram, control, real time, Yourdon",
             "estado, diagrama de transición de estados, control", "stato, diagramma di transizione di stato, controllo",
             "état, diagramme de transition d'états, contrôle")


def state():
    return box_master("state", "DFD state", STATE,
                      T("Zustand eines Zustandsübergangsdiagramms (Yourdon): ein Rechteck mit dem Namen des Zustands.",
                        "State of a state transition diagram (Yourdon): a rectangle with the name of the state.",
                        "Estado de un diagrama de transición de estados (Yourdon): un rectángulo con el nombre del estado.",
                        "Stato di un diagramma di transizione di stato (Yourdon): un rettangolo con il nome dello stato.",
                        "État d'un diagramme de transition d'états (Yourdon) : un rectangle avec le nom de l'état."),
                      STATE_KW, "Zustand (Zustandsübergangsdiagramm nach Yourdon): Rechteck 30 x 15 mm (US 1,25 x 0,6 in).  Visio: „Zustand“.",
                      mm(30, 1.25), mm(15, 0.6), STATE, "DFD;State")


def initial_state():
    m = box_master("initial_state", "DFD initial state", T("Anfangszustand", "Initial state", "Estado inicial", "Stato iniziale", "État initial"),
                   T("Anfangszustand: ein Zustand, in den ein Pfeil von nirgendwo führt; damit beginnt das System.",
                     "Initial state: a state an arrow leads into from nowhere; this is where the system starts.",
                     "Estado inicial: un estado al que llega una flecha desde ninguna parte; ahí empieza el sistema.",
                     "Stato iniziale: uno stato in cui entra una freccia dal nulla; da qui parte il sistema.",
                     "État initial : un état dans lequel entre une flèche venant de nulle part ; le système commence là."),
                   STATE_KW, "Anfangszustand nach Yourdon: Zustand 30 x 15 mm mit einem Pfeil 8 mm von oben in die Mitte der Oberkante\n"
                   "(Teil Entry, Linie aus der Verbinder-Liste, Linienende 13).  Visio: „Anfangszustand“.",
                   mm(30, 1.25), mm(15, 0.6), T("Bereit", "Ready", "Listo", "Pronto", "Prêt"), "DFD;State;Initial")
    m.cell("DisplayMode", "1")
    e = SPart("Entry", comment="der Pfeil von nirgendwo", line_style="Connector", fill_style="Normal", text_style="Normal")
    e.cells(LockTextEdit="1", QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", QuickStyleFillMatrix="100",
            BeginArrow="0", EndArrow="13")
    e.geom(sec([moveto("Width*0.5", "Height+8 mm"), lineto("Width*0.5", "Height")], nofill=True))
    m.part(e)
    return m


def final_state():
    m = box_master("final_state", "DFD final state", T("Endzustand", "Final state", "Estado final", "Stato finale", "État final"),
                   T("Endzustand: ein Zustand ohne Ausgang, mit doppeltem Rand.", "Final state: a state without exit, with a double border.",
                     "Estado final: un estado sin salida, con doble borde.", "Stato finale: uno stato senza uscita, con doppio bordo.",
                     "État final : un état sans sortie, à double bordure."),
                   STATE_KW, "Endzustand: Zustand 30 x 15 mm mit einem inneren Rand 1,5 mm weiter innen (Teil Inner, Verbinder-Liste: weiß in\n"
                   "Kontrast).  Visio: „Endzustand 1“.", mm(30, 1.25), mm(15, 0.6), T("Beendet", "Done", "Terminado", "Terminato", "Terminé"),
                   "DFD;State;Final")
    m.cell("DisplayMode", "1")
    m.part(line_part("Inner", rect_rows("1.5 mm", "1.5 mm", "Width-1.5 mm", "Height-1.5 mm"), comment="der innere Rand"))
    return m


def final_dot():
    m = SM("final_state_dot", "DFD final state dot", T("Endzustand (Punkt)", "Final state (dot)", "Estado final (punto)", "Stato finale (punto)",
                                                       "État final (point)"),
           T("Endzustand als Kreis mit Punkt: hier endet der Ablauf.", "Final state as a circle with a dot: the flow ends here.",
             "Estado final como círculo con punto: aquí termina el flujo.", "Stato finale come cerchio con punto: qui finisce il flusso.",
             "État final en cercle avec point : le flux se termine ici."),
           STATE_KW, "Endzustand (Punkt): Kreis Ø 10 mm, darin ein Punkt Ø 6 mm in der Linienfarbe (Teil Dot; in Kontrast die Schrift).\n"
           "Visio: „Endzustand 2“.", mm(10, 0.4), mm(10, 0.4))
    m.geom(sec([ellipse_row("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")]))
    m.cell("DisplayMode", "1")
    m.cell("LockTextEdit", "1")
    four_points(m)
    m.cell("ObjType", "1")
    category(m, "DFD;State;Final")
    d = SPart("Dot", comment="der Punkt in der Linienfarbe des Kreises")
    d.place("Sheet.1!Width*0.5", "Sheet.1!Height*0.5", "Sheet.1!Width*0.6", "Sheet.1!Height*0.6")
    d.cells(FillForegnd="GUARD(IF(Sheet.1!LinePattern=0,Sheet.1!Char.Color,Sheet.1!LineColor))", FillBkgnd="FillForegnd", LinePattern="0",
            LockTextEdit="1")
    d.geom(sec([ellipse_row("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")], noline=True))
    m.part(d)
    return m


def transition():
    m = flow("transition", "DFD transition", T("Zustandsübergang", "Transition", "Transición", "Transizione", "Transition"),
             T("Zustandsübergang: ein Pfeil von Zustand zu Zustand; oben die Bedingung (unterstrichen), darunter die Aktion.",
               "Transition: an arrow from state to state; the condition on top (underlined), the action below.",
               "Transición: una flecha de estado a estado; arriba la condición (subrayada), debajo la acción.",
               "Transizione: una freccia da stato a stato; sopra la condizione (sottolineata), sotto l'azione.",
               "Transition : une flèche d'état à état ; la condition en haut (soulignée), l'action dessous."),
             STATE_KW, "Zustandsübergang nach Yourdon: dynamischer Verbinder, gerade, Pfeil 13; der Text zwei Zeilen, die Bedingung\n"
             "unterstrichen (Yourdons Strich zwischen Bedingung und Aktion).  Visio: kein eigener Master.", end=13, straight=True,
             categories="DFD;Transition",
             text=T("Bedingung\n{cp 1}Aktion", "Condition\n{cp 1}Action", "Condición\n{cp 1}Acción", "Condizione\n{cp 1}Azione",
                    "Condition\n{cp 1}Action"))
    m.char(Style="4")
    m.char(Style="0")
    m.cell("TxtHeight", "10 mm", "0.4 in")
    return m


ENTITY_KW = T("Entität, Beziehung, ER, Datenmodell, Yourdon", "entity, relationship, ER, data model, Yourdon", "entidad, relación, ER, modelo de datos",
              "entità, relazione, ER, modello dei dati", "entité, relation, ER, modèle de données")


def entity():
    return box_master("entity", "DFD entity", T("Entität", "Entity", "Entidad", "Entità", "Entité"),
                      T("Entität eines Datenmodells der strukturierten Analyse: ein Rechteck mit dem Namen.",
                        "Entity of a structured analysis data model: a rectangle with the name.",
                        "Entidad de un modelo de datos del análisis estructurado: un rectángulo con el nombre.",
                        "Entità di un modello dei dati dell'analisi strutturata: un rettangolo con il nome.",
                        "Entité d'un modèle de données de l'analyse structurée : un rectangle avec le nom."),
                      ENTITY_KW, "Entität (Entity-Relationship-Diagramm der strukturierten Analyse nach Yourdon): Rechteck 30 x 15 mm.\n"
                      "Visio: „Entität 1“.", mm(30, 1.25), mm(15, 0.6), T("Kunde", "Customer", "Cliente", "Cliente", "Client"), "DFD;Entity")


def relationship():
    return box_master("relationship", "DFD relationship", T("Beziehung", "Relationship", "Relación", "Relazione", "Relation"),
                      T("Beziehung zwischen Entitäten: eine Raute mit dem Namen der Beziehung.",
                        "Relationship between entities: a diamond with the name of the relationship.",
                        "Relación entre entidades: un rombo con el nombre de la relación.",
                        "Relazione tra entità: un rombo con il nome della relazione.",
                        "Relation entre entités : un losange avec le nom de la relation."),
                      ENTITY_KW, "Beziehung: Raute 30 x 20 mm.  Visio: „Entitätsbeziehung“.",
                      mm(30, 1.25), mm(20, 0.75), T("bestellt", "orders", "pide", "ordina", "commande"), "DFD;Relationship", diamond=True)


def associative_entity():
    m = box_master("associative_entity", "DFD associative entity",
                   T("Assoziative Entität", "Associative entity", "Entidad asociativa", "Entità associativa", "Entité associative"),
                   T("Assoziative Entität: eine Beziehung mit eigenen Daten, ein Rechteck mit einer Raute darin.",
                     "Associative entity: a relationship with data of its own, a rectangle with a diamond inside.",
                     "Entidad asociativa: una relación con datos propios, un rectángulo con un rombo dentro.",
                     "Entità associativa: una relazione con dati propri, un rettangolo con un rombo all'interno.",
                     "Entité associative : une relation avec ses propres données, un rectangle avec un losange à l'intérieur."),
                   ENTITY_KW, "Assoziative Entität: Rechteck 30 x 20 mm, darin die Raute (Teil Diamond, Verbinder-Liste: weiß in Kontrast).\n"
                   "Visio: „Entität 2“.", mm(30, 1.25), mm(20, 0.75), T("Bestellung", "Order", "Pedido", "Ordine", "Commande"),
                   "DFD;Entity;Associative")
    m.cell("DisplayMode", "1")
    m.part(line_part("Diamond", poly([("Width*0.5", "0"), ("Width", "Height*0.5"), ("Width*0.5", "Height"), ("0", "Height*0.5")]),
                     comment="die Raute im Rechteck"))
    return m


def oval_process():
    m = SM("oval_process", "DFD oval process", T("Ovaler Prozess", "Oval process", "Proceso ovalado", "Processo ovale", "Processus ovale"),
           plus5(T("Prozess als Ellipse (Platz für längere Namen); Nummer und Name aus den Shape-Daten.",
                   "Process as an ellipse (room for longer names); number and name from the shape data.",
                   "Proceso como elipse (espacio para nombres más largos); número y nombre de los datos de forma.",
                   "Processo come ellisse (spazio per nomi più lunghi); numero e nome dai dati della forma.",
                   "Processus en ellipse (place pour des noms plus longs) ; numéro et nom issus des données de forme."), TYPED),
           T("Prozess, Ellipse, oval, Datenfluss, DFD", "process, ellipse, oval, data flow, DFD", "proceso, elipse, óvalo, DFD",
             "processo, ellisse, ovale, DFD", "processus, ellipse, ovale, DFD"),
           "Ovaler Prozess: Ellipse 40 x 25 mm (US 1,5 x 1 in), Nummer über dem Namen als Felder.  Visio: „Ovaler Prozess“; Visios\n"
           "„Ovaler Prozess (Datenübertragung)“ hat kein Gegenstück in der Notation und entfällt.", mm(40, 1.5), mm(25, 1))
    number_name(m, "1", PROCESS, NUM_PROMPT, NAME_PROMPT)
    m.geom(sec([ellipse_row("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")]))
    text_block(m, w="Width*0.8", h="Height*0.75")
    circle_points(m)
    m.cell("ObjType", "1")
    category(m, "DFD;Process")
    return m


def yourdon(probe=False):
    fl = flows()
    ms = [process(), multiple_process(), external_entity(), data_store(), dfd_object()] + fl[:3] + [loop()]
    if probe:
        return ms
    return ms + [oval_process(), state(), initial_state(), final_state(), final_dot(), transition(), entity(), relationship(),
                 associative_entity(), control_process(), event_store(), fl[3]]


# ------------------------------------------------------------------------------- SH-246 Gane-Sarson

LOCATION_L = T("Ort", "Location", "Ubicación", "Luogo", "Emplacement")
SHOW_LOCATION_L = T("Ort zeigen", "Show location", "Mostrar ubicación", "Mostra luogo", "Afficher l'emplacement")
DUPLICATE_L = T("Kopie", "Duplicate", "Duplicado", "Duplicato", "Doublon")


def add_parts(m, parts):
    for p in parts:
        m.part(p)


def field_part(name, value, comment, place, line_rows, noshow=None):
    """a band of a Gane-Sarson shape -> two parts: the text (Normal, the lettering of the face) showing
    a field of the group, and (line_rows, in the band's box) the line that parts it from the face"""
    p = SPart(name, text=five({l: "{fld 0}" for l in LANGS}), comment=comment)
    p.place(*place)
    p.field(value)
    p.user("JFD_TextProps", q(value.split("!Prop.")[-1]), comment="das Feld zeigt diese Shape-Daten der Gruppe (die App schreibt Getipptes zurück)")
    if noshow:
        p.cell("HideText", noshow)
    p.geom(sec(rect_rows("0", "0", "Width", "Height"), nofill=True, noline=True, noshow=noshow, comment="der Kasten des Texts"))
    for c in ("LeftMargin", "RightMargin", "TopMargin", "BottomMargin"):
        p.cell(c, "0.5 mm")
    p.cell("VerticalAlign", "1")
    ln = line_part(name + "Line", line_rows, comment="die Linie zur Fläche", noshow=noshow)
    ln.place(*place)
    return [p, ln]


def gs_process():
    m = SM("gs_process", "Gane-Sarson process", T("Prozess", "Process", "Proceso", "Processo", "Processus"),
           T("Prozess (Gane-Sarson): ein abgerundetes Rechteck, oben die Nummer, in der Mitte der Name, unten auf Wunsch der Ort.",
             "Process (Gane-Sarson): a rounded rectangle, the number at the top, the name in the middle, the location at the bottom if you like.",
             "Proceso (Gane-Sarson): un rectángulo redondeado, arriba el número, en el centro el nombre, abajo la ubicación si lo desea.",
             "Processo (Gane-Sarson): un rettangolo arrotondato, in alto il numero, al centro il nome, in basso il luogo se vuoi.",
             "Processus (Gane-Sarson) : un rectangle arrondi, le numéro en haut, le nom au milieu, l'emplacement en bas si vous le souhaitez."),
           T("Prozess, Gane-Sarson, Datenfluss, DFD, Nummer, abgerundet", "process, Gane-Sarson, data flow, DFD, number, rounded",
             "proceso, Gane-Sarson, flujo de datos, DFD", "processo, Gane-Sarson, flusso di dati, DFD", "processus, Gane-Sarson, flux de données, DFD"),
           "Prozess nach Gane-Sarson: abgerundetes Rechteck 30 x 40 mm (US 1,25 x 1,5 in, Eckenradius 3 mm aus der Norm,\n"
           "nicht aus dem Design), Band oben 8 mm mit der Nummer (Teil Id), Name in der Mitte, Band unten mit dem Ort\n"
           "(Teil Place, Prop.ShowLocation).  Visio: „Prozess“.", mm(30, 1.25), mm(40, 1.5))
    number_name(m, "1", PROCESS, NUM_PROMPT, NAME_PROMPT, fields=False)
    prop_text(m, "Location", LOCATION_L, T("Wer oder wo der Prozess ausgeführt wird (unten im Shape)",
                                          "Who or where performs the process (at the bottom of the shape)",
                                          "Quién o dónde se ejecuta el proceso (abajo en la forma)",
                                          "Chi o dove esegue il processo (in basso nella forma)",
                                          "Qui ou où le processus est exécuté (en bas de la forme)"), "")
    prop_bool(m, "ShowLocation", SHOW_LOCATION_L, T("Band für den Ort unten zeigen", "Show the band for the location at the bottom",
                                                     "Mostrar la banda de la ubicación abajo", "Mostra la fascia del luogo in basso",
                                                     "Afficher la bande de l'emplacement en bas"))
    act_toggle(m, "ShowLocation", "ShowLocation", SHOW_LOCATION_L)
    m.users = [u for u in m.users if u[0] != "JFD_TextProps"]
    m.user("JFD_TextProps", q("Name"), comment="der Text zeigt den Namen als Feld (die App schreibt Getipptes zurück)")
    m.user("Band", "8 mm", "0.3 in", comment="die Höhe der Bänder oben und unten")
    m.user("Low", "IF(Prop.ShowLocation,User.Band,0)", comment="das untere Band, wenn es zu sehen ist")
    m.field("Prop.Name")
    m.text = five({l: "{fld 0}" for l in LANGS})
    m.geom(sec(round_rect_rows("0", "0", "Width", "Height", "MIN(3 mm,Width*0.2,Height*0.2)")))
    m.cell("DisplayMode", "1")
    text_block(m, y="(Height-User.Band+User.Low)*0.5", h="Height-User.Band-User.Low")
    four_points(m)
    m.cell("ObjType", "1")
    category(m, "DFD;Process;GaneSarson")
    add_parts(m, field_part("Id", "Sheet.1!Prop.Number", "die Nummer oben im Band, die Linie darunter",
                      ("Sheet.1!Width*0.5", "Sheet.1!Height-Sheet.1!User.Band*0.5", "Sheet.1!Width", "Sheet.1!User.Band"),
                      [moveto("0", "0"), lineto("Width", "0")]))
    add_parts(m, field_part("Place", "Sheet.1!Prop.Location", "der Ort unten im Band, die Linie darüber (nur mit Prop.ShowLocation)",
                      ("Sheet.1!Width*0.5", "Sheet.1!User.Band*0.5", "Sheet.1!Width", "Sheet.1!User.Band"),
                      [moveto("0", "Height"), lineto("Width", "Height")], noshow="NOT(Sheet.1!Prop.ShowLocation)"))
    return m


def gs_entity():
    m = SM("gs_external_entity", "Gane-Sarson external entity",
           T("Externe Einheit", "External entity", "Entidad externa", "Entità esterna", "Entité externe"),
           T("Externe Einheit (Gane-Sarson): ein Quadrat mit doppelter Kante oben und links; eine Kopie bekommt einen Schrägstrich unten rechts.",
             "External entity (Gane-Sarson): a square with a double edge at the top and left; a duplicate gets a slash at the bottom right.",
             "Entidad externa (Gane-Sarson): un cuadrado con doble borde arriba y a la izquierda; un duplicado lleva una barra abajo a la derecha.",
             "Entità esterna (Gane-Sarson): un quadrato con doppio bordo in alto e a sinistra; un duplicato ha una barra in basso a destra.",
             "Entité externe (Gane-Sarson) : un carré à double bord en haut et à gauche ; un doublon porte une barre en bas à droite."),
           T("externe Einheit, Schnittstelle, Gane-Sarson, Quelle, Senke, DFD", "external entity, interface, Gane-Sarson, source, sink, DFD",
             "entidad externa, interfaz, Gane-Sarson, DFD", "entità esterna, interfaccia, Gane-Sarson, DFD",
             "entité externe, interface, Gane-Sarson, DFD"),
           "Externe Einheit nach Gane-Sarson: Quadrat 25 x 25 mm (US 1 x 1 in), dahinter ein zweites 2 mm nach links oben\n"
           "versetzt (Teile Back und Front); Kopie (Prop.Duplicate): Schrägstrich unten rechts.  Visio: „Schnittstelle“.",
           mm(25, 1), mm(25, 1), text=T("Kunde", "Customer", "Cliente", "Cliente", "Client"))
    prop_bool(m, "Duplicate", DUPLICATE_L, T("Die Einheit steht mehrmals im Diagramm (Schrägstrich)", "The entity appears more than once (slash)",
                                             "La entidad aparece más de una vez (barra)", "L'entità compare più volte (barra)",
                                             "L'entité apparaît plusieurs fois (barre)"))
    act_toggle(m, "Duplicate", "Duplicate", DUPLICATE_L)
    m.user("D", "2 mm", "0.08 in", comment="der Versatz der hinteren Kante")
    text_block(m, x="(Width+User.D)*0.5", y="(Height-User.D)*0.5", w="Width-User.D", h="Height-User.D")
    four_points(m)
    m.cell("ObjType", "1")
    category(m, "DFD;External;GaneSarson")
    b = SPart("Back")
    b.place("(Sheet.1!Width-Sheet.1!User.D)*0.5", "(Sheet.1!Height+Sheet.1!User.D)*0.5", "Sheet.1!Width-Sheet.1!User.D",
            "Sheet.1!Height-Sheet.1!User.D")
    b.cell("LockTextEdit", "1")
    b.geom(sec(rect_rows("0", "0", "Width", "Height")))
    m.part(b)
    f = SPart("Front")
    f.place("(Sheet.1!Width+Sheet.1!User.D)*0.5", "(Sheet.1!Height-Sheet.1!User.D)*0.5", "Sheet.1!Width-Sheet.1!User.D",
            "Sheet.1!Height-Sheet.1!User.D")
    f.cell("LockTextEdit", "1")
    f.geom(sec(rect_rows("0", "0", "Width", "Height")))
    m.part(f)
    seam = line_part("Seam", rect_rows("0", "0", "Width", "Height"),
                     comment="der Rand des vorderen Quadrats aus der Verbinder-Liste: in Kontrast weiß, trennt die Kanten")
    seam.place("(Sheet.1!Width+Sheet.1!User.D)*0.5", "(Sheet.1!Height-Sheet.1!User.D)*0.5", "Sheet.1!Width-Sheet.1!User.D",
               "Sheet.1!Height-Sheet.1!User.D")
    m.part(seam)
    m.part(line_part("Mark", [moveto("Width-Sheet.1!User.D*2.5", "0"), lineto("Width", "Sheet.1!User.D*2.5")],
                     comment="der Schrägstrich einer Kopie", noshow="NOT(Sheet.1!Prop.Duplicate)"))
    return m


def gs_store():
    m = SM("gs_data_store", "Gane-Sarson data store", STORE,
           T("Datenspeicher (Gane-Sarson): ein rechts offenes Rechteck, links die Kennung, daneben der Name; eine Kopie bekommt eine zweite Linie.",
             "Data store (Gane-Sarson): a rectangle open on the right, the identifier on the left, the name beside it; a duplicate gets a second line.",
             "Almacén de datos (Gane-Sarson): un rectángulo abierto a la derecha, el identificador a la izquierda y el nombre al lado; un duplicado lleva una segunda línea.",
             "Archivio dati (Gane-Sarson): un rettangolo aperto a destra, l'identificativo a sinistra e il nome accanto; un duplicato ha una seconda linea.",
             "Stockage de données (Gane-Sarson) : un rectangle ouvert à droite, l'identifiant à gauche, le nom à côté ; un doublon porte une seconde ligne."),
           T("Datenspeicher, Gane-Sarson, Speicher, Datei, DFD", "data store, Gane-Sarson, store, file, DFD", "almacén de datos, Gane-Sarson, DFD",
             "archivio dati, Gane-Sarson, DFD", "stockage de données, Gane-Sarson, DFD"),
           "Datenspeicher nach Gane-Sarson: 50 x 10 mm (US 2 x 0,4 in), rechts offen; Feld für die Kennung 10 mm (Teil Id mit\n"
           "Prop.Number, „D1“), der Name als Feld daneben; Kopie (Prop.Duplicate): zweite senkrechte Linie im Kennungsfeld.\n"
           "Visio: „Datenspeicher“.", mm(50, 2), mm(10, 0.4))
    number_name(m, "D1", T("Kunden", "Customers", "Clientes", "Clienti", "Clients"), STORE_NUM_PROMPT, STORE_NAME_PROMPT, fields=False)
    m.users = [u for u in m.users if u[0] != "JFD_TextProps"]
    m.user("JFD_TextProps", q("Name"), comment="der Text zeigt den Namen als Feld (die App schreibt Getipptes zurück)")
    prop_bool(m, "Duplicate", DUPLICATE_L, T("Der Speicher steht mehrmals im Diagramm (zweite Linie)", "The store appears more than once (second line)",
                                             "El almacén aparece más de una vez (segunda línea)", "L'archivio compare più volte (seconda linea)",
                                             "Le stockage apparaît plusieurs fois (seconde ligne)"))
    act_toggle(m, "Duplicate", "Duplicate", DUPLICATE_L)
    m.user("Id", "10 mm", "0.4 in", comment="die Breite des Kennungsfelds")
    m.field("Prop.Name")
    m.text = five({l: "{fld 0}" for l in LANGS})
    m.geom(sec(rect_rows("0", "0", "Width", "Height"), noline=True, comment="die Fläche"))
    m.geom(sec([moveto("Width", "Height"), lineto("0", "Height"), lineto("0", "0"), lineto("Width", "0")], nofill=True,
               comment="oben, links, unten; rechts offen"))
    m.cell("DisplayMode", "1")
    text_block(m, x="(Width+User.Id)*0.5", w="Width-User.Id", halign=0, margin="1.5 mm")
    four_points(m)
    category(m, "DFD;Store;GaneSarson")
    add_parts(m, field_part("Id", "Sheet.1!Prop.Number", "die Kennung links, die Linie rechts davon; die zweite Linie einer Kopie",
                      ("Sheet.1!User.Id*0.5", "Sheet.1!Height*0.5", "Sheet.1!User.Id", "Sheet.1!Height"),
                      [moveto("Width", "0"), lineto("Width", "Height")]))
    m.part(line_part("Mark", [moveto("Sheet.1!User.Id*0.75", "0"), lineto("Sheet.1!User.Id*0.75", "Height")],
                     comment="die zweite Linie einer Kopie", noshow="NOT(Sheet.1!Prop.Duplicate)"))
    return m


def gs_flow():
    return flow("gs_data_flow", "Gane-Sarson data flow", T("Datenfluss", "Data flow", "Flujo de datos", "Flusso di dati", "Flux de données"),
                T("Datenfluss (Gane-Sarson): ein Pfeil mit rechten Winkeln; der Text ist der Name der Daten.",
                  "Data flow (Gane-Sarson): an arrow with right angles; the text is the name of the data.",
                  "Flujo de datos (Gane-Sarson): una flecha con ángulos rectos; el texto es el nombre de los datos.",
                  "Flusso di dati (Gane-Sarson): una freccia ad angoli retti; il testo è il nome dei dati.",
                  "Flux de données (Gane-Sarson) : une flèche à angles droits ; le texte est le nom des données."),
                FLOW_KW, "Datenfluss nach Gane-Sarson: dynamischer Verbinder (rechte Winkel), Pfeil 13.  Visio: „Datenfluss“.", end=13,
                categories="DFD;Flow;GaneSarson", text=FLOW_TEXT)


def gane_sarson():
    return [gs_process(), gs_entity(), gs_store(), gs_flow()]


def masters(folder, probe=False):
    if folder == "sw_dfd":
        return yourdon(probe), {}
    if folder == "sw_gane_sarson":
        return gane_sarson(), {}
    return [], {}

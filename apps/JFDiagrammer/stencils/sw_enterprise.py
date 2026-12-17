#!/usr/bin/env python3
# sw_enterprise.py -- (JD42) SH-259 Unternehmensanwendung.  Used by make_software.py; not a generator itself; shared helpers in
# sw_parts.py, looks and units in sw_common.py.
#
# The computers are the shared network symbols (symbols/network, JD13; not changed here): one machine
# as it is, several as three copies (sw_parts.composite), the standby server as the tower with a
# badge (standby_svg below, the role servers' layout).  The generic shapes (boundary, store, object,
# process, callout, document, component) are drawn in the NetLab style: style Normal, lines on the
# page from the connector list.

import os
import re

import wf_controls as wfc
from sw_common import (WM, WPart, SM, SPart, T, P, px, mm, q, n, LANGS, five, sec, poly, moveto, lineto, ellipse_row, plus, minus,
                       prop_text, prop_bool, prop_num, prop_list, act_toggle, act_list, control, four_points, category, text_block,
                       rect_rows, circle_points, flow, line_part, esc, HERE)
from sw_dfd import cloud_rows, cloud_points
from sw_parts import cat, line1d, lollipop, cells_bar, composite, SYMBOLS, IFACE_PROMPT, IFACE_KW

# ------------------------------------------------------------------------------- SH-259 Unternehmensanwendung

MACHINES = [
    # (file, NameU, names, keywords, symbol, copies, Visio's name)
    ("server", "Enterprise server", T("Server", "Server", "Servidor", "Server", "Serveur"),
     T("Server, Anwendungsserver, Rechner, Dienst", "server, application server, computer, service", "servidor, aplicación, equipo",
       "server, applicazione, computer", "serveur, application, ordinateur"), "server_tower", 1, "Server"),
    ("servers", "Enterprise servers", T("Server (mehrere)", "Servers", "Servidores", "Server (più)", "Serveurs"),
     T("Server, mehrere, Cluster, Farm, Rechner", "servers, several, cluster, farm, computers", "servidores, varios, clúster",
       "server, più, cluster", "serveurs, plusieurs, grappe"), "server_tower", 3, "Server.7"),
    ("mainframe", "Mainframe computer", T("Großrechner", "Mainframe", "Ordenador central", "Mainframe", "Ordinateur central"),
     T("Großrechner, Mainframe, Host, Rechenzentrum", "mainframe, host, data centre, computer", "ordenador central, mainframe, host",
       "mainframe, host, centro dati", "ordinateur central, mainframe, hôte"), "mainframe", 1, "Mainframe"),
    ("mainframes", "Mainframe computers", T("Großrechner (mehrere)", "Mainframes", "Ordenadores centrales", "Mainframe (più)",
                                            "Ordinateurs centraux"),
     T("Großrechner, mehrere, Mainframes, Host", "mainframes, several, hosts", "ordenadores centrales, varios", "mainframe, più, host",
       "ordinateurs centraux, plusieurs"), "mainframe", 3, "Mainframes"),
    ("workstation", "Workstation computer", T("Arbeitsstation", "Workstation", "Estación de trabajo", "Workstation", "Poste de travail"),
     T("Arbeitsstation, PC, Arbeitsplatz, Client, Rechner", "workstation, PC, desktop, client, computer", "estación de trabajo, PC, cliente",
       "workstation, PC, client", "poste de travail, PC, client"), "pc", 1, "Arbeitsstation"),
    ("workstations", "Workstation computers", T("Arbeitsstationen", "Workstations", "Estaciones de trabajo", "Workstation (più)",
                                                "Postes de travail"),
     T("Arbeitsstationen, mehrere, PCs, Clients", "workstations, several, PCs, clients", "estaciones de trabajo, varias, PC",
       "workstation, più, PC", "postes de travail, plusieurs, PC"), "pc", 3, "Arbeitsstationen"),
    ("laptop", "Laptop computer", T("Laptop", "Laptop", "Portátil", "Portatile", "Ordinateur portable"),
     T("Laptop, Notebook, tragbar, Client", "laptop, notebook, portable, client", "portátil, notebook, cliente", "portatile, notebook, client",
       "ordinateur portable, client"), "laptop", 1, "Laptop"),
    ("laptops", "Laptop computers", T("Laptops", "Laptops", "Portátiles", "Portatili", "Ordinateurs portables"),
     T("Laptops, mehrere, Notebooks, Clients", "laptops, several, notebooks, clients", "portátiles, varios", "portatili, più",
       "ordinateurs portables, plusieurs"), "laptop", 3, "Laptops"),
    ("user", "Application user", T("Benutzer", "User", "Usuario", "Utente", "Utilisateur"),
     T("Benutzer, Person, Anwender, Akteur", "user, person, actor", "usuario, persona, actor", "utente, persona, attore",
       "utilisateur, personne, acteur"), "user", 1, "Benutzer"),
]

MACHINE_PROMPT = T("„{}“ in einem Architekturbild einer Anwendung; der Name steht darunter.",
                   "“{}” in an architecture picture of an application; the name is below.",
                   "«{}» en un esquema de arquitectura de una aplicación; el nombre está debajo.",
                   "«{}» in uno schema dell'architettura di un'applicazione; il nome è sotto.",
                   "« {} » dans un schéma d'architecture d'une application ; le nom est dessous.")


def symbol_text(m):
    """the name under a symbol stands on the page, not on a face: font style 1 of the design (JD29's rule for text
    outside a face), else Kontrast writes it white on the white page"""
    m.cells(QuickStyleFontMatrix="1", QuickStyleVariation="2")


def machine(row):
    file, nu, names, kw, sym, copies, visio = row
    if copies == 1:
        svg = f"../../symbols/network/{sym}.svg"
        files = {}
        how = f"das gemeinsame Netzwerksymbol symbols/network/{sym}.svg (JD13)"
    else:
        svg = f"{file}.svg"
        files = {svg: composite(sym, copies)}
        how = f"drei Kopien des Netzwerksymbols symbols/network/{sym}.svg, hintereinander (geschrieben von sw_parts.composite)"
    m = SM(file, nu, names, {l: MACHINE_PROMPT[l].format(names[l]) for l in LANGS}, kw,
           f"{names['de']}: {how}; Größe und Text wie die Netzwerksymbole (net_common/symbol.inc).\nVisio: „{visio}“.", None, None,
           svg=svg, include="../net_common/symbol.inc", text=names)
    symbol_text(m)
    cat(m, "Enterprise;Computer")
    return m, files


# the standby badge: a disc in the symbols' warning amber with the light ring of the role badges
# (symbols/network/server_*.svg), the pause sign in the ink colour (white on amber reads too weakly)
STANDBY_BADGE = """<circle cx="45.5" cy="33" r="10" fill="#D39A2C" stroke="#F7F8FA" stroke-width="1.5"/>
<rect x="41.3" y="28" width="2.8" height="10" rx="0.6" fill="#2E343B" stroke="none"/>
<rect x="46.9" y="28" width="2.8" height="10" rx="0.6" fill="#2E343B" stroke="none"/>
"""


def standby_svg(src="server_tower", dx=-9):
    """the shared symbol src moved left by dx (where the role servers have their tower) with the standby
    badge in front, its green ready light turned amber; returns the SVG text"""
    with open(os.path.join(SYMBOLS, src + ".svg"), encoding="utf-8") as fh:
        text = fh.read()
    head = re.search(r"<svg\b([^>]*)>", text)
    attrs = re.sub(r'\s(xmlns|viewBox|width|height)="[^"]*"', "", head.group(1)).strip()
    body = text[head.end():text.rindex("</svg>")]
    body = re.sub(r'(<circle class="ok"[^>]*?)fill="#3C9A5F"', r'\1fill="#D39A2C"', body)
    out = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 48">\n'
    out += f'<g transform="translate({dx} 0)" {attrs}>{body}</g>\n'
    out += STANDBY_BADGE
    out += "</svg>\n"
    return out


def standby_server():
    names = T("Bereitschaftsserver", "Standby server", "Servidor en espera", "Server di riserva", "Serveur de secours")
    m = SM("standby_server", "Standby server", names,
           T("Bereitschaftsserver: ein Server, der bereitsteht und übernimmt, wenn ein anderer ausfällt; der Name steht darunter.",
             "Standby server: a server that stands ready and takes over when another one fails; the name is below.",
             "Servidor en espera: un servidor preparado que toma el relevo cuando otro falla; el nombre está debajo.",
             "Server di riserva: un server pronto che subentra quando un altro si guasta; il nome è sotto.",
             "Serveur de secours : un serveur prêt qui prend le relais quand un autre tombe en panne ; le nom est dessous."),
           T("Bereitschaftsserver, Reserve, Standby, Ausfallsicherheit, Failover, Redundanz, Server",
             "standby server, spare, standby, failover, redundancy, server", "servidor en espera, reserva, conmutación por error, redundancia, servidor",
             "server di riserva, standby, failover, ridondanza, server", "serveur de secours, réserve, basculement, redondance, serveur"),
           "Bereitschaftsserver: das Netzwerksymbol symbols/network/server_tower.svg (JD13) um 9 nach links gerückt wie bei den\n"
           "Rollen-Servern, rechts unten eine Plakette (Scheibe Ø 20 im Raster 64 x 48, Bernstein #D39A2C der Symbole mit hellem\n"
           "Ring) mit Pause-Zeichen, die Bereitschaftsleuchte bernsteinfarben statt grün; geschrieben von standby_svg().  Feste\n"
           "Farben wie alle Netzwerksymbole.  Größe und Text wie die Netzwerksymbole (net_common/symbol.inc).\n"
           "Visio: „Reserve“.", None, None, svg="standby_server.svg", include="../net_common/symbol.inc", text=names)
    symbol_text(m)
    cat(m, "Enterprise;Computer")
    return m, {"standby_server.svg": standby_svg()}


def boundary():
    m = SM("boundary", "Application boundary", T("Grenze", "Boundary", "Límite", "Confine", "Limite"),
           T("Grenze: ein gestrichelter Rahmen um die Teile eines Systems; was Sie darin ablegen, gehört dazu.",
             "Boundary: a dashed frame around the parts of a system; what you drop into it belongs to it.",
             "Límite: un marco discontinuo alrededor de las partes de un sistema; lo que coloque dentro le pertenece.",
             "Confine: una cornice tratteggiata intorno alle parti di un sistema; ciò che vi rilasci ne fa parte.",
             "Limite : un cadre en tirets autour des parties d'un système ; ce que vous y déposez lui appartient."),
           T("Grenze, Systemgrenze, Rahmen, Container, gestrichelt", "boundary, system boundary, frame, container, dashed",
             "límite, marco, contenedor", "confine, cornice, contenitore", "limite, cadre, conteneur"),
           "Grenze: Container (JD10) 120 x 80 mm, ein reines Linien-Shape (Linie 2 der Verbinder-Liste, gestrichelt), der Name oben\n"
           "links.  Visio: „Grenze“.", mm(120, 4.75), mm(80, 3.25), style="Connector",
           text=T("System", "System", "Sistema", "Sistema", "Système"))
    m.cells(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="106", QuickStyleFontMatrix="1", QuickStyleVariation="2",
            BeginArrow="0", EndArrow="0", LinePattern="2")
    m.geom(sec(rect_rows("0", "0", "Width", "Height"), nofill=True))
    text_block(m, x="Width*0.5", y="Height-4 mm", h="8 mm", halign=0, margin="2 mm")
    from wf_common import container
    container(m, heading_edge="Top", heading="8 mm", margin=4, resize=1, categories="Enterprise;Boundary")
    m.users = [(u[0], "5 mm" if u[0] == "msvSDContainerMargin" else u[1], "0.2 in" if u[0] == "msvSDContainerMargin" else u[2], u[3])
               for u in m.users]
    return m


def data_store_cylinder():
    m = SM("app_data_store", "Application data store", T("Datenspeicher", "Data store", "Almacén de datos", "Archivio dati", "Stockage de données"),
           T("Datenspeicher: ein stehender Zylinder für eine Datenbank oder einen Speicher.",
             "Data store: an upright cylinder for a database or a store.", "Almacén de datos: un cilindro vertical para una base de datos.",
             "Archivio dati: un cilindro verticale per un database o un archivio.", "Stockage de données : un cylindre debout pour une base de données."),
           T("Datenspeicher, Datenbank, Zylinder, Speicher", "data store, database, cylinder, storage", "almacén de datos, base de datos, cilindro",
             "archivio dati, database, cilindro", "stockage de données, base de données, cylindre"),
           "Datenspeicher: stehender Zylinder 20 x 25 mm (US 0,75 x 1 in), Deckel 4 mm tief; zweiter Abschnitt ohne Füllung für\n"
           "den Rand des Deckels (wie flowchart/database).  Visio: „Datenspeicher“.", mm(20, 0.75), mm(25, 1),
           text=T("Daten", "Data", "Datos", "Dati", "Données"))
    m.user("E", "MIN(4 mm,Height*0.25)", "MIN(0.16 in,Height*0.25)", comment="die halbe Tiefe des Deckels")
    m.user("Ratio", "User.E*2/Width", comment="das Verhältnis der Ellipse")
    m.geom(sec([moveto("0", "Height-User.E"), lineto("0", "User.E"),
                "EllipticalArcTo  X = Width; Y = User.E; A = Width*0.5; B = 0; C = 0 deg; D = 1/User.Ratio\n",
                lineto("Width", "Height-User.E"),
                "EllipticalArcTo  X = 0; Y = Height-User.E; A = Width*0.5; B = Height; C = 0 deg; D = 1/User.Ratio\n"], comment="der Zylinder"))
    m.geom(sec([moveto("0", "Height-User.E"),
                "EllipticalArcTo  X = Width; Y = Height-User.E; A = Width*0.5; B = Height-User.E*2; C = 0 deg; D = 1/User.Ratio\n"],
               nofill=True, comment="der vordere Rand des Deckels"))
    text_block(m, y="(Height-User.E*2)*0.5", h="Height-User.E*2")
    four_points(m)
    m.cell("ObjType", "1")
    cat(m, "Enterprise;DataStore")
    return m


def app_object():
    m = SM("app_object", "Application object", T("Objekt", "Object", "Objeto", "Oggetto", "Objet"),
           T("Objekt: eine Ellipse für ein Objekt oder eine Instanz in der Anwendung; der Text ist sein Name.",
             "Object: an ellipse for an object or an instance in the application; the text is its name.",
             "Objeto: una elipse para un objeto o una instancia de la aplicación; el texto es su nombre.",
             "Oggetto: un'ellisse per un oggetto o un'istanza dell'applicazione; il testo è il suo nome.",
             "Objet : une ellipse pour un objet ou une instance de l'application ; le texte est son nom."),
           T("Objekt, Ellipse, Instanz, Entität, Anwendung", "object, ellipse, instance, entity, application", "objeto, elipse, instancia, entidad",
             "oggetto, ellisse, istanza, entità", "objet, ellipse, instance, entité"),
           "Objekt: Ellipse 30 x 20 mm (US 1,25 x 0,75 in), acht Verbindungspunkte (unten, rechts, oben, links, dann die\n"
           "Diagonalen).  Visio: „Objekt“.", mm(30, 1.25), mm(20, 0.75), text=T("Objekt", "Object", "Objeto", "Oggetto", "Objet"))
    m.geom(sec([ellipse_row("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")]))
    text_block(m, w="Width*0.8", h="Height*0.8")
    circle_points(m)
    m.cell("ObjType", "1")
    cat(m, "Enterprise;Object")
    return m


def app_process():
    m = SM("app_process", "Application process", T("Prozess", "Process", "Proceso", "Processo", "Processus"),
           T("Prozess: ein Rechteck für einen laufenden Prozess oder Dienst der Anwendung; der Text ist sein Name.",
             "Process: a rectangle for a running process or service of the application; the text is its name.",
             "Proceso: un rectángulo para un proceso o servicio en ejecución de la aplicación; el texto es su nombre.",
             "Processo: un rettangolo per un processo o servizio in esecuzione dell'applicazione; il testo è il suo nome.",
             "Processus : un rectangle pour un processus ou un service en cours de l'application ; le texte est son nom."),
           T("Prozess, Rechteck, Dienst, Task, Anwendung", "process, rectangle, service, task, application", "proceso, rectángulo, servicio, tarea",
             "processo, rettangolo, servizio, attività", "processus, rectangle, service, tâche"),
           "Prozess: Rechteck 30 x 20 mm (US 1,25 x 0,75 in).  Visio: „Prozess“.", mm(30, 1.25), mm(20, 0.75),
           text=T("Prozess", "Process", "Proceso", "Processo", "Processus"))
    m.geom(sec(rect_rows("0", "0", "Width", "Height")))
    text_block(m)
    four_points(m)
    m.cell("ObjType", "1")
    cat(m, "Enterprise;Process")
    return m


ASSOC_TIP = T("Zeiger auf das Ziel ziehen", "Drag the pointer onto the target", "Arrastre el puntero hasta el destino",
              "Trascina il puntatore sulla destinazione", "Faites glisser le pointeur sur la cible")


def app_callout():
    m = SM("app_callout", "Application callout", T("Beschriftung", "Callout", "Llamada", "Richiamo", "Bulle d'annotation"),
           T("Beschriftung: ein Hinweis im Kasten mit einem Zeiger auf ein Shape. Ziehen Sie den gelben Punkt auf das Ziel.",
             "Callout: a note in a box with a pointer to a shape. Drag the yellow handle onto the target.",
             "Llamada: una nota en un cuadro con un puntero a una forma. Arrastre el punto amarillo hasta el destino.",
             "Richiamo: una nota in un riquadro con un puntatore a una forma. Trascina il punto giallo sulla destinazione.",
             "Bulle d'annotation : une note dans un cadre avec un pointeur vers une forme. Faites glisser la poignée jaune sur la cible."),
           T("Beschriftung, Hinweis, Kommentar, Anmerkung, Zeiger, Leitlinie", "callout, note, comment, annotation, pointer, leader",
             "llamada, nota, comentario, anotación, puntero", "richiamo, nota, commento, annotazione, puntatore",
             "bulle d'annotation, note, commentaire, annotation, pointeur"),
           "Beschriftung: Kasten 30 x 15 mm (US 1,25 x 0,6 in) mit Leitlinie vom nächsten Punkt des Kastens zur Spitze und einem\n"
           "Punkt (Ø 1,6 mm) dort.  Die Zellen einer Beschriftung wie callouts/callout_box (JD10: msvStructureType \"Callout\",\n"
           "msvSDCalloutNoHighlight, Steuerpunkt Association mit Ax/Ay/Out/Px/Py); liegt die Spitze im Kasten, ist der Zeiger aus.\n"
           "Leitlinie und Punkt sind der Teil Leader mit der Linie der Verbinder-Liste (Linien auf der Seite), der Punkt in der\n"
           "Linienfarbe; die Gruppe liegt hinter ihm (DisplayMode 1), der Zeiger beginnt am Rand und verdeckt den Text nicht.\n"
           "Visio: „Beschriftung“.", mm(30, 1.25), mm(15, 0.6), text=T("Hinweis", "Note", "Nota", "Nota", "Note"))
    m.geom(sec(rect_rows("0", "0", "Width", "Height"), comment="der Kasten"))
    text_block(m)
    m.cell("DisplayMode", "1")
    m.user("msvStructureType", q("Callout"))
    cat(m, "Enterprise;Callout")
    m.user("msvSDCalloutNoHighlight", "FALSE")
    m.user("Ax", "Controls.Association", comment="die Spitze des Zeigers")
    m.user("Ay", "Controls.Association.Y")
    m.user("Out", "OR(User.Ax<0,User.Ax>Width,User.Ay<0,User.Ay>Height)", comment="die Spitze liegt außerhalb des Kastens")
    m.user("Px", "MIN(MAX(User.Ax,0),Width)", comment="der nächste Punkt des Kastens")
    m.user("Py", "MIN(MAX(User.Ay,0),Height)")
    m.user("Dot", "0.8 mm", "0.03 in", comment="der Halbmesser des Punkts an der Spitze")
    s = "Association:  X = -12 mm; Y = -10 mm\n"
    s += "              X.us = -0.5 in; Y.us = -0.4 in\n"
    s += "              XDyn = User.Px; YDyn = User.Py\n"
    s += "              XCon = 2; YCon = 2; CanGlue = FALSE\n"
    s += "".join(f"              Tip.{l} = {q(ASSOC_TIP[l])}\n" for l in LANGS)
    m.control(s)
    p = SPart("Leader", comment="Leitlinie und Punkt an der Spitze (Verbinder-Liste, Variantenfarbe; der Punkt in der Linienfarbe)",
              line_style="Connector", fill_style="Normal", text_style="Normal")
    p.cells(LockTextEdit="1", QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", QuickStyleFillMatrix="100",
            QuickStyleFontMatrix="100", BeginArrow="0", EndArrow="0", FillForegnd="LineColor", FillBkgnd="FillForegnd", FillPattern="1")
    p.geom(sec([moveto("Sheet.1!User.Px", "Sheet.1!User.Py"), lineto("Sheet.1!User.Ax", "Sheet.1!User.Ay")], nofill=True,
               noshow="NOT(Sheet.1!User.Out)", comment="die Leitlinie"))
    p.geom(sec([ellipse_row("Sheet.1!User.Ax", "Sheet.1!User.Ay", "Sheet.1!User.Dot", "Sheet.1!User.Dot")], noline=True,
               noshow="NOT(Sheet.1!User.Out)", comment="der Punkt an der Spitze"))
    m.part(p)
    return m


def app_document():
    m = SM("app_document", "Application document", T("Dokument", "Document", "Documento", "Documento", "Document"),
           T("Dokument: ein Blatt mit Eselsohr für eine Datei, einen Bericht oder eine Nachricht der Anwendung.",
             "Document: a sheet with a folded corner for a file, a report or a message of the application.",
             "Documento: una hoja con la esquina doblada para un archivo, un informe o un mensaje de la aplicación.",
             "Documento: un foglio con l'angolo piegato per un file, un rapporto o un messaggio dell'applicazione.",
             "Document : une feuille au coin plié pour un fichier, un rapport ou un message de l'application."),
           T("Dokument, Datei, Blatt, Eselsohr, Bericht, Nachricht", "document, file, sheet, folded corner, report, message",
             "documento, archivo, hoja, informe, mensaje", "documento, file, foglio, rapporto, messaggio",
             "document, fichier, feuille, rapport, message"),
           "Dokument: Blatt 25 x 30 mm (US 1 x 1,25 in), oben rechts eine Ecke von 5 mm abgeschnitten; die Kanten des Eselsohrs\n"
           "liegen auf der Fläche (Teil Fold, Verbinder-Liste: weiß in Kontrast), die Gruppe hinter ihm (DisplayMode 1).\n"
           "Visio: „Dokument“.", mm(25, 1), mm(30, 1.25), text=T("Dokument", "Document", "Documento", "Documento", "Document"))
    m.user("E", "MIN(5 mm,Width*0.4,Height*0.4)", "MIN(0.2 in,Width*0.4,Height*0.4)", comment="die Größe des Eselsohrs")
    m.geom(sec(poly([("0", "0"), ("Width", "0"), ("Width", "Height-User.E"), ("Width-User.E", "Height"), ("0", "Height")]), comment="das Blatt"))
    text_block(m, y="(Height-User.E)*0.5", h="Height-User.E")
    four_points(m)
    m.cell("ObjType", "1")
    m.cell("DisplayMode", "1")
    cat(m, "Enterprise;Document")
    m.part(line_part("Fold", [moveto("Width-Sheet.1!User.E", "Height"), lineto("Width-Sheet.1!User.E", "Height-Sheet.1!User.E"),
                              lineto("Width", "Height-Sheet.1!User.E")], comment="die Kanten des Eselsohrs"))
    return m


def component():
    m = SM("app_component", "Application component", T("Komponente", "Component", "Componente", "Componente", "Composant"),
           T("Komponente: ein Kasten mit zwei kleinen Laschen links, ein austauschbarer Teil der Anwendung.",
             "Component: a box with two small tabs on the left, a replaceable part of the application.",
             "Componente: un cuadro con dos pestañas a la izquierda, una parte reemplazable de la aplicación.",
             "Componente: un riquadro con due linguette a sinistra, una parte sostituibile dell'applicazione.",
             "Composant : une boîte avec deux languettes à gauche, une partie remplaçable de l'application."),
           T("Komponente, Modul, Baustein, Bibliothek", "component, module, building block, library", "componente, módulo, biblioteca",
             "componente, modulo, libreria", "composant, module, bibliothèque"),
           "Komponente: Kasten 30 x 20 mm, links zwei Laschen 6 x 4 mm halb über dem Rand (Teil Tabs vor dem Kasten, sonst\n"
           "spart Visio die Überdeckung aus; die Gruppe liegt dahinter, DisplayMode 1, die Laschen enden vor dem Text).\n"
           "Visio: „Komponente“.", mm(30, 1.25), mm(20, 0.75),
           text=T("Komponente", "Component", "Componente", "Componente", "Composant"))
    m.geom(sec(rect_rows("0", "0", "Width", "Height")))
    text_block(m, x="Width*0.5+1.5 mm", w="Width-6 mm")
    four_points(m)
    m.cell("ObjType", "1")
    m.cell("DisplayMode", "1")
    cat(m, "Enterprise;Component")
    p = SPart("Tabs")
    p.cell("LockTextEdit", "1")
    for y in ("Height*0.7", "Height*0.3"):
        p.geom(sec(rect_rows("-3 mm", f"{y}-2 mm", "3 mm", f"{y}+2 mm")))
    m.part(p)
    return m


def enterprise_interface():
    return lollipop("app_interface", "Application interface", T("Schnittstelle", "Interface", "Interfaz", "Interfaccia", "Interface"), IFACE_PROMPT,
                    IFACE_KW, "Schnittstelle: 1D-Lollipop wie COM (sw_parts.lollipop).  Visio: „Schnittstelle“.", "Enterprise;Interface")


def communication():
    return flow("app_communication", "Application communication", T("Kommunikation", "Communication", "Comunicación", "Comunicazione",
                                                                     "Communication"),
                T("Kommunikation: eine gerade Verbindung mit Pfeilen an beiden Enden zwischen Teilen, die Daten austauschen; der Text ist "
                  "das Protokoll. Kleben Sie die Enden an die Shapes.",
                  "Communication: a straight connection with arrows at both ends between parts that exchange data; the text is the "
                  "protocol. Glue the ends to the shapes.",
                  "Comunicación: una conexión recta con flechas en ambos extremos entre partes que intercambian datos; el texto es el "
                  "protocolo. Pegue los extremos a las formas.",
                  "Comunicazione: un collegamento diritto con frecce a entrambe le estremità tra parti che scambiano dati; il testo è il "
                  "protocollo. Incolla le estremità alle forme.",
                  "Communication : une liaison droite avec des flèches aux deux extrémités entre des parties qui échangent des données ; "
                  "le texte est le protocole. Collez les extrémités aux formes."),
                T("Kommunikation, Verbindung, Protokoll, Datenaustausch, Verbinder, Pfeil", "communication, connection, protocol, data exchange, "
                  "connector, arrow", "comunicación, conexión, protocolo, intercambio de datos, conector",
                  "comunicazione, collegamento, protocollo, scambio di dati, connettore",
                  "communication, liaison, protocole, échange de données, connecteur"),
                "Kommunikation: dynamischer Verbinder, gerade (ShapeRouteStyle 2), Pfeil 13 an beiden Enden: Daten gehen in beide\n"
                "Richtungen (das unterscheidet ihn von den einseitigen Pfeilen der anderen Schablonen); Text leer bis zum Tippen.\n"
                "Visio: „Kommunikationsverbinder“.", begin=13, end=13, straight=True, categories="Enterprise;Communication")


def enterprise(probe=False):
    ms, files = [], {}
    for row in MACHINES:
        if row[0] == "user":
            # Visio's order: the standby server after the laptops, before the user
            m, f = standby_server()
            ms.append(m)
            files.update(f)
        m, f = machine(row)
        ms.append(m)
        files.update(f)
    ms += [boundary(), data_store_cylinder(), app_object(), app_process(), app_callout(), app_document(), component(), enterprise_interface(),
           communication()]
    return ms, files



def masters(folder, probe=False):
    if folder == "sw_enterprise":
        return enterprise(probe)
    return [], {}

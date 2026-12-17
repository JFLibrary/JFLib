#!/usr/bin/env python3
# make_c4.py -- (JD34) writes the masters of the C4 stencil (stencils/c4, SH-E02 C4-Modell) from the
# tables below.  Deterministic; run it after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_c4.py
#
# Do not edit the .master files of c4/ by hand (their first line says so); stencil.txt is written
# here as well.  Why a generator: the elements share their whole ShapeSheet (colours by level, the
# context menu "Extern", the three text runs) and differ in their form, level and texts.
#
# The C4 model (Simon Brown, c4model.com) is an open method: people, software systems, containers
# and components drawn as plain boxes, joined by labelled relationships, grouped by boundaries.
# Nothing here is taken from a template of another tool; the forms are our own NetLab drawings.
#
# - Elements (Person, Software system, Container in five forms, Component, Infrastructure node):
#   one shape each.  The level sets the colour: a tint of variant colour 1 (User.Tint, MSOTINT),
#   darker for people, lighter down to the components, as the C4 colour scheme does; an external
#   element (Prop.External, also the context menu row "Extern") takes variant colour 7 (slate, grey)
#   at the same tint.  The text is white on dark fills, dark on light ones.  Name bold over the
#   type in brackets and the description ({cp 1}).
# - Forms: box; person (head over a body with rounded shoulders); database (standing cylinder);
#   queue (lying pipe); web browser (window with a title bar); mobile app (phone).  Where two
#   areas meet they are separate areas with a gap of 1 mm (Kontrast has no shape lines); small
#   details (the bar's buttons, the phone's speaker and button) are holes.
# - Relationship: a dynamic connector (ObjType 2), dashed, an arrowhead at the end; the description
#   over the technology in brackets.
# - Boundaries (software system, container, enterprise) and the deployment node: containers (JD10,
#   msvStructureType "Container") drawn as lines only (style Connector, QuickStyleType 3, line 2 of
#   the connector list in variant colour 7), the boundaries dashed; the name and type at the bottom
#   left (JFD_HeadingEdge "Bottom") as in Structurizr's drawings.  They grow with what is put in.
#   The heading is also a part "Heading" (msvStructureType, msvSDContainerHeadingEdge "Top", as in
#   Visio's own containers): Visio fits a container to its members and that part only.
# - Diagram title: text only, the kind of diagram and the name over a description.

import os

HERE = os.path.dirname(os.path.abspath(__file__))
LANGS = ("de", "en", "es", "it", "fr")
GEN = "# Erzeugt von stencils/make_c4.py (JD34) -- nicht von Hand ändern.\n"
FOLDER = "c4"


def T(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


def tr(table, key):
    return "".join(f"{key}.{l}: {table[l]}\n" for l in LANGS)


def cells5(name, table, indent="        "):
    out = []
    for l in LANGS:
        v = table[l].replace('"', '""')
        out.append(f'{indent}{name}.{l} = "{v}"\n')
    return "".join(out)


def text3(name, kind, desc):
    """the text of an element: name (run 0) over kind and description (run 1)"""
    return {l: f"{name[l]}\\n{{cp 1}}{kind[l]}\\n{desc[l]}" for l in LANGS}


def text2(a, b):
    return {l: f"{a[l]}\\n{{cp 1}}{b[l]}" for l in LANGS}


DESC = T("Beschreibung", "Description", "Descripción", "Descrizione", "Description")
TECH = T("Technologie", "Technology", "Tecnología", "Tecnologia", "Technologie")
K_PERSON = T("[Person]", "[Person]", "[Persona]", "[Persona]", "[Personne]")
K_SYSTEM = T("[Softwaresystem]", "[Software System]", "[Sistema de software]", "[Sistema software]", "[Système logiciel]")
K_CONTAINER = {l: f"[{w}: {TECH[l]}]" if l != "fr" else f"[{w} : {TECH[l]}]" for l, w in T("Container", "Container", "Contenedor", "Container", "Conteneur").items()}
K_COMPONENT = {l: f"[{w}: {TECH[l]}]" if l != "fr" else f"[{w} : {TECH[l]}]" for l, w in T("Komponente", "Component", "Componente", "Componente", "Composant").items()}
K_INFRA = {l: f"[{w}: {TECH[l]}]" if l != "fr" else f"[{w} : {TECH[l]}]" for l, w in T("Infrastrukturknoten", "Infrastructure Node", "Nodo de infraestructura", "Nodo di infrastruttura", "Nœud d'infrastructure").items()}
K_NODE = {l: f"[{w}: {TECH[l]}]" if l != "fr" else f"[{w} : {TECH[l]}]" for l, w in T("Deployment-Knoten", "Deployment Node", "Nodo de despliegue", "Nodo di deployment", "Nœud de déploiement").items()}

EXTERNAL_LABEL = T("Extern", "External", "Externo", "Esterno", "Externe")
EXTERNAL_PROMPT = T("Außerhalb des betrachteten Systems (grau gezeichnet)", "Outside the system in scope (drawn grey)",
                    "Fuera del sistema considerado (dibujado en gris)", "Fuori dal sistema considerato (disegnato in grigio)",
                    "En dehors du système étudié (dessiné en gris)")
EXTERNAL_MENU = T("Extern", "External", "Externo", "Esterno", "Externe")

# ---------------------------------------------------------------- the pieces of a ShapeSheet


def connections_box():
    return ("[Connection]\n"
            "Row  X = Width*0.5; Y = 0; DirX = 0; DirY = 1\n"
            "Row  X = Width; Y = Height*0.5; DirX = -1; DirY = 0\n"
            "Row  X = Width*0.5; Y = Height; DirX = 0; DirY = -1\n"
            "Row  X = 0; Y = Height*0.5; DirX = 1; DirY = 0\n")


# the element's form: (cells of [Shape] beyond size and colour, [User] rows, geometry sections,
# connection points).  Lengths in mm with their .us form where they are not proportional.
def form_box():
    geo = ("[Geometry]\n"
           "MoveTo  X = 0; Y = 0\n"
           "LineTo  X = Width; Y = 0\n"
           "LineTo  X = Width; Y = Height\n"
           "LineTo  X = 0; Y = Height\n"
           "LineTo  X = Geometry1.X1; Y = Geometry1.Y1\n")
    shape = ("TxtWidth = Width\nTxtHeight = Height\nTxtPinX = Width*0.5\nTxtPinY = Height*0.5\n"
             "TxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\n")
    return shape, "", geo, connections_box()


def form_person():
    # the head a circle over the body; the body a box with rounded shoulders (arcs through their
    # 45-degree points); 1 mm between them
    user = ("# Durchmesser des Kopfs, Abstand zum Körper, Höhe des Körpers, Radius der Schultern\n"
            "D:  Value = MIN(Width*0.4,Height*0.32)\n"
            "G:  Value = 1 mm\n"
            "    Value.us = 0.04 in\n"
            "BH:  Value = MAX(Height-User.D-User.G,0)\n"
            "R:  Value = MIN(Width*0.25,User.BH*0.4)\n")
    geo = ("# 1 der Körper mit runden Schultern\n"
           "[Geometry]\n"
           "MoveTo  X = 0; Y = 0\n"
           "LineTo  X = Width; Y = 0\n"
           "LineTo  X = Width; Y = User.BH-User.R\n"
           "EllipticalArcTo  X = Width-User.R; Y = User.BH; A = Width-User.R*0.29289; B = User.BH-User.R*0.29289; C = 0 deg; D = 1\n"
           "LineTo  X = User.R; Y = User.BH\n"
           "EllipticalArcTo  X = 0; Y = User.BH-User.R; A = User.R*0.29289; B = User.BH-User.R*0.29289; C = 0 deg; D = 1\n"
           "LineTo  X = 0; Y = 0\n"
           "\n"
           "# 2 der Kopf\n"
           "[Geometry]\n"
           "Ellipse  X = Width*0.5; Y = Height-User.D*0.5; A = Width*0.5+User.D*0.5; B = Height-User.D*0.5; C = Width*0.5; D = Height\n")
    shape = ("TxtWidth = Width\nTxtHeight = User.BH\nTxtPinX = Width*0.5\nTxtPinY = User.BH*0.5\n"
             "TxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\n")
    conn = ("[Connection]\n"
            "Row  X = Width*0.5; Y = 0; DirX = 0; DirY = 1\n"
            "Row  X = Width; Y = User.BH*0.5; DirX = -1; DirY = 0\n"
            "Row  X = Width*0.5; Y = Height; DirX = 0; DirY = -1\n"
            "Row  X = 0; Y = User.BH*0.5; DirX = 1; DirY = 0\n")
    return shape, user, geo, conn


def form_database():
    # a standing cylinder: the lid a whole ellipse, the body below it with its upper edge the
    # lid's lower half 1 mm lower (a gap, not an inner line)
    user = ("# senkrechte Halbachse des Deckels, Abstand, Verhältnis der Halbachsen\n"
            "RY:  Value = MIN(Height*0.12,Width*0.15)\n"
            "G:  Value = 1 mm\n"
            "    Value.us = 0.04 in\n"
            "Ratio:  Value = Width*0.5/User.RY\n")
    geo = ("# 1 der Körper\n"
           "[Geometry]\n"
           "MoveTo  X = 0; Y = Height-User.RY-User.G\n"
           "LineTo  X = 0; Y = User.RY\n"
           "EllipticalArcTo  X = Width; Y = User.RY; A = Width*0.5; B = 0; C = 0 deg; D = User.Ratio\n"
           "LineTo  X = Width; Y = Height-User.RY-User.G\n"
           "EllipticalArcTo  X = 0; Y = Height-User.RY-User.G; A = Width*0.5; B = Height-User.RY*2-User.G; C = 0 deg; D = User.Ratio\n"
           "\n"
           "# 2 der Deckel\n"
           "[Geometry]\n"
           "Ellipse  X = Width*0.5; Y = Height-User.RY; A = Width; B = Height-User.RY; C = Width*0.5; D = Height\n")
    shape = ("TxtWidth = Width\nTxtHeight = MAX(Height-User.RY*2-User.G,0.04 in)\nTxtPinX = Width*0.5\n"
             "TxtPinY = TxtHeight*0.5\nTxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\n")
    return shape, user, geo, connections_box()


def form_queue():
    # a lying pipe: the end on the right a whole ellipse, the body left of it
    user = ("# waagrechte Halbachse des Endes, Abstand, Verhältnis der Halbachsen\n"
            "RX:  Value = MIN(Width*0.1,Height*0.25)\n"
            "G:  Value = 1 mm\n"
            "    Value.us = 0.04 in\n"
            "Ratio:  Value = User.RX/(Height*0.5)\n")
    geo = ("# 1 der Körper\n"
           "[Geometry]\n"
           "MoveTo  X = Width-User.RX-User.G; Y = Height\n"
           "LineTo  X = User.RX; Y = Height\n"
           "EllipticalArcTo  X = User.RX; Y = 0; A = 0; B = Height*0.5; C = 0 deg; D = User.Ratio\n"
           "LineTo  X = Width-User.RX-User.G; Y = 0\n"
           "EllipticalArcTo  X = Width-User.RX-User.G; Y = Height; A = Width-User.RX*2-User.G; B = Height*0.5; C = 0 deg; D = User.Ratio\n"
           "\n"
           "# 2 das Ende\n"
           "[Geometry]\n"
           "Ellipse  X = Width-User.RX; Y = Height*0.5; A = Width; B = Height*0.5; C = Width-User.RX; D = Height\n")
    shape = ("TxtWidth = MAX(Width-User.RX*3-User.G,0.04 in)\nTxtHeight = Height\nTxtPinX = (Width-User.RX-User.G)*0.5\n"
             "TxtPinY = Height*0.5\nTxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\n")
    return shape, user, geo, connections_box()


def form_browser():
    # a window: the title bar on top (three buttons and the address field as holes), the page below
    user = ("# Höhe der Titelleiste, Abstand zur Seite\n"
            "BH:  Value = 5 mm\n"
            "     Value.us = 0.2 in\n"
            "G:  Value = 1 mm\n"
            "    Value.us = 0.04 in\n"
            "# Durchmesser der Knöpfe\n"
            "K:  Value = User.BH*0.4\n")
    geo = ("# 1 die Seite\n"
           "[Geometry]\n"
           "MoveTo  X = 0; Y = 0\n"
           "LineTo  X = Width; Y = 0\n"
           "LineTo  X = Width; Y = Height-User.BH-User.G\n"
           "LineTo  X = 0; Y = Height-User.BH-User.G\n"
           "LineTo  X = 0; Y = 0\n"
           "\n"
           "# 2 die Titelleiste\n"
           "[Geometry]\n"
           "MoveTo  X = 0; Y = Height-User.BH\n"
           "LineTo  X = Width; Y = Height-User.BH\n"
           "LineTo  X = Width; Y = Height\n"
           "LineTo  X = 0; Y = Height\n"
           "LineTo  X = 0; Y = Height-User.BH\n")
    for k, cx in enumerate(("User.BH*0.6", "User.BH*1.2", "User.BH*1.8")):
        geo += (f"\n# {k + 3} Knopf {k + 1} (Loch)\n"
                "[Geometry]\n"
                f"Ellipse  X = {cx}; Y = Height-User.BH*0.5; A = {cx}+User.K*0.5; B = Height-User.BH*0.5; C = {cx}; D = Height-User.BH*0.5+User.K*0.5\n")
    geo += ("\n# 6 das Adressfeld (Loch)\n"
            "[Geometry]\n"
            "MoveTo  X = User.BH*2.6; Y = Height-User.BH*0.75\n"
            "LineTo  X = Width-User.BH*0.6; Y = Height-User.BH*0.75\n"
            "LineTo  X = Width-User.BH*0.6; Y = Height-User.BH*0.25\n"
            "LineTo  X = User.BH*2.6; Y = Height-User.BH*0.25\n"
            "LineTo  X = User.BH*2.6; Y = Height-User.BH*0.75\n")
    shape = ("TxtWidth = Width\nTxtHeight = MAX(Height-User.BH-User.G,0.04 in)\nTxtPinX = Width*0.5\n"
             "TxtPinY = TxtHeight*0.5\nTxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\n")
    return shape, user, geo, connections_box()


def form_phone():
    # a phone standing upright: rounded corners, the speaker slot at the top and the button at the
    # bottom as holes; the text between them
    user = ("# Radius der Ecken, Rand oben und unten (Lautsprecher, Knopf), Durchmesser des Knopfs\n"
            "R:  Value = MIN(Width,Height)*0.12\n"
            "E:  Value = 7 mm\n"
            "    Value.us = 0.28 in\n"
            "K:  Value = User.E*0.45\n")
    geo = ("# 1 das Gehäuse\n"
           "[Geometry]\n"
           "MoveTo  X = User.R; Y = 0\n"
           "LineTo  X = Width-User.R; Y = 0\n"
           "EllipticalArcTo  X = Width; Y = User.R; A = Width-User.R*0.29289; B = User.R*0.29289; C = 0 deg; D = 1\n"
           "LineTo  X = Width; Y = Height-User.R\n"
           "EllipticalArcTo  X = Width-User.R; Y = Height; A = Width-User.R*0.29289; B = Height-User.R*0.29289; C = 0 deg; D = 1\n"
           "LineTo  X = User.R; Y = Height\n"
           "EllipticalArcTo  X = 0; Y = Height-User.R; A = User.R*0.29289; B = Height-User.R*0.29289; C = 0 deg; D = 1\n"
           "LineTo  X = 0; Y = User.R\n"
           "EllipticalArcTo  X = User.R; Y = 0; A = User.R*0.29289; B = User.R*0.29289; C = 0 deg; D = 1\n"
           "\n"
           "# 2 der Lautsprecher (Loch)\n"
           "[Geometry]\n"
           "MoveTo  X = Width*0.35; Y = Height-User.E*0.45\n"
           "LineTo  X = Width*0.65; Y = Height-User.E*0.45\n"
           "LineTo  X = Width*0.65; Y = Height-User.E*0.3\n"
           "LineTo  X = Width*0.35; Y = Height-User.E*0.3\n"
           "LineTo  X = Width*0.35; Y = Height-User.E*0.45\n"
           "\n"
           "# 3 der Knopf (Loch)\n"
           "[Geometry]\n"
           "Ellipse  X = Width*0.5; Y = User.E*0.5; A = Width*0.5+User.K*0.5; B = User.E*0.5; C = Width*0.5; D = User.E*0.5+User.K*0.5\n")
    shape = ("TxtWidth = Width\nTxtHeight = MAX(Height-User.E*2,0.04 in)\nTxtPinX = Width*0.5\nTxtPinY = Height*0.5\n"
             "TxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\n")
    return shape, user, geo, connections_box()


FORMS = {"box": form_box, "person": form_person, "database": form_database, "queue": form_queue,
         "browser": form_browser, "phone": form_phone}

# ---------------------------------------------------------------- the elements

# levels: the tint of the variant colour (MSOTINT, negative is darker); text dark from 50 on
TINT = {"person": -30, "system": 0, "container": 30, "component": 60, "infra": 75}

ELEMENTS = [
    # file, NameU, form, level, external, category, size (mm, in), names, prompts, keywords, text
    ("person", "Person", "person", "person", False, "Person", ((40, 45), (1.5, 1.75)),
     T("Person", "Person", "Persona", "Persona", "Personne"),
     T("Eine Person, die das System nutzt: ein Kunde, eine Rolle, ein Team. Im Kontextmenü: Extern.",
       "A person who uses the system: a customer, a role, a team. In the context menu: External.",
       "Una persona que usa el sistema: un cliente, un rol, un equipo. En el menú contextual: Externo.",
       "Una persona che usa il sistema: un cliente, un ruolo, un team. Nel menu contestuale: Esterno.",
       "Une personne qui utilise le système : un client, un rôle, une équipe. Dans le menu contextuel : Externe."),
     T("C4, Person, Nutzer, Akteur, Rolle, Kunde", "C4, person, user, actor, role, customer",
       "C4, persona, usuario, actor, rol, cliente", "C4, persona, utente, attore, ruolo, cliente",
       "C4, personne, utilisateur, acteur, rôle, client"),
     text3(T("Person", "Person", "Persona", "Persona", "Personne"), K_PERSON, DESC)),
    ("software_system", "Software system", "box", "system", False, "SoftwareSystem", ((50, 30), (2, 1.25)),
     T("Softwaresystem", "Software system", "Sistema de software", "Sistema software", "Système logiciel"),
     T("Ein Softwaresystem: was einem Nutzer Wert bringt, ob es das eigene ist oder ein fremdes. Im Kontextmenü: Extern.",
       "A software system: something that delivers value to its users, your own or someone else's. In the context menu: External.",
       "Un sistema de software: algo que aporta valor a sus usuarios, propio o ajeno. En el menú contextual: Externo.",
       "Un sistema software: qualcosa che dà valore ai suoi utenti, proprio o di altri. Nel menu contestuale: Esterno.",
       "Un système logiciel : ce qui apporte de la valeur à ses utilisateurs, le vôtre ou celui d'un autre. Dans le menu contextuel : Externe."),
     T("C4, Softwaresystem, System, Anwendung, Kontext, Architektur", "C4, software system, system, application, context, architecture",
       "C4, sistema de software, sistema, aplicación, contexto, arquitectura", "C4, sistema software, sistema, applicazione, contesto, architettura",
       "C4, système logiciel, système, application, contexte, architecture"),
     text3(T("Softwaresystem", "Software System", "Sistema de software", "Sistema software", "Système logiciel"), K_SYSTEM, DESC)),
    ("container", "Container", "box", "container", False, "Container", ((50, 30), (2, 1.25)),
     T("Container", "Container", "Contenedor", "Container", "Conteneur"),
     T("Ein Container im Sinn von C4: eine Anwendung oder ein Datenspeicher, der für sich läuft (Webanwendung, Dienst, Datenbank). Im Kontextmenü: Extern.",
       "A container in the C4 sense: an application or a data store that runs on its own (web application, service, database). In the context menu: External.",
       "Un contenedor en el sentido de C4: una aplicación o un almacén de datos que se ejecuta por sí solo (aplicación web, servicio, base de datos). En el menú contextual: Externo.",
       "Un container nel senso di C4: un'applicazione o un archivio dati che gira da solo (applicazione web, servizio, database). Nel menu contestuale: Esterno.",
       "Un conteneur au sens de C4 : une application ou un stockage de données qui s'exécute seul (application web, service, base de données). Dans le menu contextuel : Externe."),
     T("C4, Container, Anwendung, Dienst, Webanwendung, API", "C4, container, application, service, web application, API",
       "C4, contenedor, aplicación, servicio, aplicación web, API", "C4, container, applicazione, servizio, applicazione web, API",
       "C4, conteneur, application, service, application web, API"),
     text3(T("Container", "Container", "Contenedor", "Container", "Conteneur"), K_CONTAINER, DESC)),
    ("container_database", "Database container", "database", "container", False, "Container;Database", ((50, 35), (2, 1.5)),
     T("Container: Datenbank", "Container: database", "Contenedor: base de datos", "Container: database", "Conteneur : base de données"),
     T("Ein Container, der Daten speichert: eine Datenbank, ein Dateispeicher. Im Kontextmenü: Extern.",
       "A container that stores data: a database, a file store. In the context menu: External.",
       "Un contenedor que almacena datos: una base de datos, un almacén de archivos. En el menú contextual: Externo.",
       "Un container che memorizza dati: un database, un archivio di file. Nel menu contestuale: Esterno.",
       "Un conteneur qui stocke des données : une base de données, un stockage de fichiers. Dans le menu contextuel : Externe."),
     T("C4, Container, Datenbank, Datenspeicher, Zylinder, Speicher", "C4, container, database, data store, cylinder, storage",
       "C4, contenedor, base de datos, almacén de datos, cilindro, almacenamiento", "C4, container, database, archivio dati, cilindro, memoria",
       "C4, conteneur, base de données, stockage de données, cylindre, stockage"),
     text3(T("Datenbank", "Database", "Base de datos", "Database", "Base de données"), K_CONTAINER, DESC)),
    ("container_queue", "Queue container", "queue", "container", False, "Container;Queue", ((50, 25), (2, 1)),
     T("Container: Warteschlange", "Container: queue", "Contenedor: cola", "Container: coda", "Conteneur : file d'attente"),
     T("Ein Container, der Nachrichten weiterreicht: eine Warteschlange, ein Ereignisstrom. Im Kontextmenü: Extern.",
       "A container that passes messages on: a queue, an event stream. In the context menu: External.",
       "Un contenedor que transmite mensajes: una cola, un flujo de eventos. En el menú contextual: Externo.",
       "Un container che inoltra messaggi: una coda, un flusso di eventi. Nel menu contestuale: Esterno.",
       "Un conteneur qui transmet des messages : une file d'attente, un flux d'événements. Dans le menu contextuel : Externe."),
     T("C4, Container, Warteschlange, Nachrichten, Ereignisse, Broker", "C4, container, queue, messages, events, broker",
       "C4, contenedor, cola, mensajes, eventos, broker", "C4, container, coda, messaggi, eventi, broker",
       "C4, conteneur, file d'attente, messages, événements, broker"),
     text3(T("Warteschlange", "Queue", "Cola", "Coda", "File d'attente"), K_CONTAINER, DESC)),
    ("container_web_browser", "Web browser container", "browser", "container", False, "Container;WebBrowser", ((50, 35), (2, 1.5)),
     T("Container: Webbrowser", "Container: web browser", "Contenedor: navegador web", "Container: browser web", "Conteneur : navigateur web"),
     T("Ein Container, der im Webbrowser läuft: eine Single-Page-App, eine Weboberfläche. Im Kontextmenü: Extern.",
       "A container that runs in a web browser: a single-page app, a web front end. In the context menu: External.",
       "Un contenedor que se ejecuta en el navegador web: una aplicación de página única, una interfaz web. En el menú contextual: Externo.",
       "Un container che gira nel browser web: un'app a pagina singola, un'interfaccia web. Nel menu contestuale: Esterno.",
       "Un conteneur qui s'exécute dans le navigateur web : une application monopage, une interface web. Dans le menu contextuel : Externe."),
     T("C4, Container, Webbrowser, Browser, Single-Page-App, Weboberfläche", "C4, container, web browser, browser, single-page app, web front end",
       "C4, contenedor, navegador web, navegador, aplicación de página única, interfaz web", "C4, container, browser web, browser, app a pagina singola, interfaccia web",
       "C4, conteneur, navigateur web, navigateur, application monopage, interface web"),
     text3(T("Web-App", "Web App", "Aplicación web", "App web", "Application web"), K_CONTAINER, DESC)),
    ("container_mobile_app", "Mobile app container", "phone", "container", False, "Container;MobileApp", ((35, 55), (1.5, 2.25)),
     T("Container: Mobile App", "Container: mobile app", "Contenedor: aplicación móvil", "Container: app mobile", "Conteneur : application mobile"),
     T("Ein Container, der auf einem Smartphone oder Tablet läuft: eine App. Im Kontextmenü: Extern.",
       "A container that runs on a phone or a tablet: an app. In the context menu: External.",
       "Un contenedor que se ejecuta en un teléfono o una tableta: una aplicación. En el menú contextual: Externo.",
       "Un container che gira su uno smartphone o un tablet: un'app. Nel menu contestuale: Esterno.",
       "Un conteneur qui s'exécute sur un téléphone ou une tablette : une application. Dans le menu contextuel : Externe."),
     T("C4, Container, Mobile App, App, Smartphone, Tablet", "C4, container, mobile app, app, phone, tablet",
       "C4, contenedor, aplicación móvil, app, teléfono, tableta", "C4, container, app mobile, app, smartphone, tablet",
       "C4, conteneur, application mobile, app, téléphone, tablette"),
     text3(T("Mobile App", "Mobile App", "Aplicación móvil", "App mobile", "Application mobile"), K_CONTAINER, DESC)),
    ("component", "Component", "box", "component", False, "Component", ((50, 30), (2, 1.25)),
     T("Komponente", "Component", "Componente", "Componente", "Composant"),
     T("Eine Komponente in einem Container: ein Baustein hinter einer klaren Schnittstelle. Im Kontextmenü: Extern.",
       "A component inside a container: a building block behind a clear interface. In the context menu: External.",
       "Un componente dentro de un contenedor: una pieza detrás de una interfaz clara. En el menú contextual: Externo.",
       "Un componente in un container: un elemento dietro un'interfaccia chiara. Nel menu contestuale: Esterno.",
       "Un composant dans un conteneur : une brique derrière une interface claire. Dans le menu contextuel : Externe."),
     T("C4, Komponente, Baustein, Modul, Schnittstelle, Dienst", "C4, component, building block, module, interface, service",
       "C4, componente, pieza, módulo, interfaz, servicio", "C4, componente, elemento, modulo, interfaccia, servizio",
       "C4, composant, brique, module, interface, service"),
     text3(T("Komponente", "Component", "Componente", "Componente", "Composant"), K_COMPONENT, DESC)),
    ("infrastructure_node", "Infrastructure node", "box", "infra", False, "InfrastructureNode", ((50, 30), (2, 1.25)),
     T("Infrastrukturknoten", "Infrastructure node", "Nodo de infraestructura", "Nodo di infrastruttura", "Nœud d'infrastructure"),
     T("Ein Baustein der Infrastruktur in einem Deployment-Bild: Lastverteiler, Firewall, DNS, Zertifikatsdienst. Im Kontextmenü: Extern.",
       "A piece of infrastructure in a deployment view: load balancer, firewall, DNS, certificate service. In the context menu: External.",
       "Una pieza de infraestructura en una vista de despliegue: balanceador de carga, cortafuegos, DNS, servicio de certificados. En el menú contextual: Externo.",
       "Un elemento di infrastruttura in una vista di deployment: bilanciatore di carico, firewall, DNS, servizio di certificati. Nel menu contestuale: Esterno.",
       "Un élément d'infrastructure dans une vue de déploiement : répartiteur de charge, pare-feu, DNS, service de certificats. Dans le menu contextuel : Externe."),
     T("C4, Infrastrukturknoten, Lastverteiler, Firewall, DNS, Deployment", "C4, infrastructure node, load balancer, firewall, DNS, deployment",
       "C4, nodo de infraestructura, balanceador de carga, cortafuegos, DNS, despliegue", "C4, nodo di infrastruttura, bilanciatore di carico, firewall, DNS, deployment",
       "C4, nœud d'infrastructure, répartiteur de charge, pare-feu, DNS, déploiement"),
     text3(T("Infrastrukturknoten", "Infrastructure Node", "Nodo de infraestructura", "Nodo di infrastruttura", "Nœud d'infrastructure"), K_INFRA, DESC)),
]

# the external copies: (file, NameU, of, names, prompts, keywords)
EXTERNALS = [
    ("external_person", "External person", "person",
     T("Externe Person", "External person", "Persona externa", "Persona esterna", "Personne externe"),
     T("Eine Person außerhalb des betrachteten Systems, grau gezeichnet. Im Kontextmenü: Extern ausschalten.",
       "A person outside the system in scope, drawn grey. In the context menu: turn External off.",
       "Una persona fuera del sistema considerado, dibujada en gris. En el menú contextual: desactivar Externo.",
       "Una persona fuori dal sistema considerato, disegnata in grigio. Nel menu contestuale: disattivare Esterno.",
       "Une personne en dehors du système étudié, dessinée en gris. Dans le menu contextuel : désactiver Externe."),
     T("C4, externe Person, Person, Nutzer, Akteur, extern", "C4, external person, person, user, actor, external",
       "C4, persona externa, persona, usuario, actor, externo", "C4, persona esterna, persona, utente, attore, esterno",
       "C4, personne externe, personne, utilisateur, acteur, externe")),
    ("external_system", "External software system", "software_system",
     T("Externes Softwaresystem", "External software system", "Sistema de software externo", "Sistema software esterno", "Système logiciel externe"),
     T("Ein Softwaresystem außerhalb des betrachteten Systems, grau gezeichnet. Im Kontextmenü: Extern ausschalten.",
       "A software system outside the system in scope, drawn grey. In the context menu: turn External off.",
       "Un sistema de software fuera del sistema considerado, dibujado en gris. En el menú contextual: desactivar Externo.",
       "Un sistema software fuori dal sistema considerato, disegnato in grigio. Nel menu contestuale: disattivare Esterno.",
       "Un système logiciel en dehors du système étudié, dessiné en gris. Dans le menu contextuel : désactiver Externe."),
     T("C4, externes System, Softwaresystem, Fremdsystem, extern, Schnittstelle", "C4, external system, software system, third-party system, external, interface",
       "C4, sistema externo, sistema de software, sistema de terceros, externo, interfaz", "C4, sistema esterno, sistema software, sistema di terzi, esterno, interfaccia",
       "C4, système externe, système logiciel, système tiers, externe, interface")),
]


def element(file, nu, form, level, external, category, size, names, prompts, keywords, text, comment):
    shape, user, geo, conn = FORMS[form]()
    (wm, hm), (wu, hu) = size
    tint = TINT[level]
    out = GEN + comment
    out += f"master: {nu}\n" + tr(names, "name") + tr(prompts, "prompt") + tr(keywords, "keywords") + tr(text, "text")
    out += "\n[Shape]\n"
    out += f"Width = {wm} mm\nWidth.us = {wu} in\nHeight = {hm} mm\nHeight.us = {hu} in\n"
    out += ("ObjType = 1\n"
            "# die Farbe der Ebene: Variantenfarbe 1 (extern: 7) in der Tönung der Ebene, die Linie dunkler;\n"
            "# die Schrift hell auf dunklen, dunkel auf hellen Flächen\n"
            "QuickStyleFillColor = IF(Prop.External,106,100)\n"
            "QuickStyleLineColor = IF(Prop.External,106,100)\n"
            "FillForegnd = THEMEGUARD(MSOTINT(User.Base,User.Tint))\n"
            "FillBkgnd = FillForegnd\n"
            "FillPattern = 1\n"
            "LineColor = THEMEGUARD(MSOTINT(User.Base,User.Tint-35))\n"
            "VerticalAlign = 1\n")
    out += shape
    out += "\n[User]\n"
    out += f'msvShapeCategories:  Value = "C4;{category}"\n'
    out += f"# Ebene: Tönung der Variantenfarbe (negativ dunkler)\nTint:  Value = {tint}\n"
    out += "External:  Value = IF(Prop.External,1,0)\n"
    out += ("# die Grundfarbe: die Variantenfarbe; ohne Design (der Master in der Schablone und ihr Symbol, eine Visio-Seite\n"
            "# ohne Design) NetLabs Blau bzw. Schiefer statt Visios Farben für „Kein Design“\n"
            "Base:  Value = IF(ISTHEMED(),THEMEVAL(QuickStyleFillColor),IF(Prop.External,RGB(77,85,96),RGB(31,95,168)))\n")
    out += user
    out += "\n[Property]\nExternal:  Type = 3\n" + cells5("Label", EXTERNAL_LABEL) + cells5("Prompt", EXTERNAL_PROMPT)
    out += f"        Value = {'TRUE' if external else 'FALSE'}\n"
    out += ("\n[Actions]\n"
            "External:  Action = SETF(GETREF(Prop.External),NOT(Prop.External))\n"
            "        Checked = User.External=1\n" + cells5("Menu", EXTERNAL_MENU))
    out += ("\n[Character]\n"
            'Row  Style = 1; Size = 10 pt; Color = THEMEGUARD(IF(User.Tint>=50,THEMEVAL("Dark"),THEMEVAL("Light")))\n'
            "Row  Style = 0; Size = 8 pt; Color = Char.Color; Font = Char.Font\n"
            "\n[Paragraph]\nRow  HorzAlign = 1\n\n")
    out += geo + "\n" + conn
    return out


ELEMENT_COMMENT = {
    "person": "# Person (SH-E02, C4): wer das System nutzt; Kopf über einem Körper mit runden Schultern.\n",
    "software_system": "# Softwaresystem (SH-E02, C4): die oberste Ebene, ein Kasten in Variantenfarbe 1.\n",
    "container": "# Container (SH-E02, C4): eine Anwendung oder ein Datenspeicher, der für sich läuft; ein Kasten.\n",
    "container_database": "# Container: Datenbank (SH-E02, C4): ein stehender Zylinder, der Deckel durch eine Fuge abgesetzt.\n",
    "container_queue": "# Container: Warteschlange (SH-E02, C4): eine liegende Röhre, das Ende rechts durch eine Fuge abgesetzt.\n",
    "container_web_browser": "# Container: Webbrowser (SH-E02, C4): ein Fenster mit Titelleiste (Knöpfe und Adressfeld als Löcher).\n",
    "container_mobile_app": "# Container: Mobile App (SH-E02, C4): ein Smartphone (Lautsprecher und Knopf als Löcher).\n",
    "component": "# Komponente (SH-E02, C4): ein Baustein in einem Container; ein heller Kasten mit dunkler Schrift.\n",
    "infrastructure_node": "# Infrastrukturknoten (SH-E02, C4): Lastverteiler, Firewall, DNS in Deployment-Bildern; ein sehr heller Kasten.\n",
}

# ---------------------------------------------------------------- relationship, boundaries, title


def relationship():
    names = T("Beziehung", "Relationship", "Relación", "Relazione", "Relation")
    out = GEN + ("# Beziehung (SH-E02, C4): ein dynamischer Verbinder (ObjType 2), gestrichelt mit Pfeilspitze am\n"
                 "# Ende, wie C4 sie zeichnet; der Text ist die Beschreibung über der Technologie in Klammern.  Linie,\n"
                 "# Farbe und Größe aus \"Connector\"; Muster und Spitze sind die Bedeutung (begründete Ausnahme).\n")
    out += "master: Relationship\n" + tr(names, "name")
    out += tr(T("Eine Beziehung: wer wen nutzt, beschriftet mit Zweck und Technologie. Kleben Sie die Enden an die Elemente.",
                "A relationship: who uses whom, labelled with purpose and technology. Glue its ends to the elements.",
                "Una relación: quién usa a quién, rotulada con propósito y tecnología. Pegue sus extremos a los elementos.",
                "Una relazione: chi usa chi, etichettata con scopo e tecnologia. Incolla le estremità agli elementi.",
                "Une relation : qui utilise qui, avec le but et la technologie. Collez ses extrémités aux éléments."), "prompt")
    out += tr(T("C4, Beziehung, nutzt, Verbindung, Pfeil, Aufruf", "C4, relationship, uses, connection, arrow, call",
                "C4, relación, usa, conexión, flecha, llamada", "C4, relazione, usa, collegamento, freccia, chiamata",
                "C4, relation, utilise, connexion, flèche, appel"), "keywords")
    out += tr(text2(T("Nutzt", "Uses", "Usa", "Usa", "Utilise"), {l: f"[{TECH[l]}]" for l in LANGS}), "text")
    out += "style: Connector\n"
    out += ("\n[Shape]\n"
            "BeginX = 0 mm\nBeginY = 0 mm\nEndX = 40 mm\nEndX.us = 1.5 in\nEndY = 20 mm\nEndY.us = 0.75 in\n"
            "Width = GUARD(EndX-BeginX)\nHeight = GUARD(EndY-BeginY)\nAngle = GUARD(0DA)\n"
            "ObjType = 2\nShapeSplittable = 1\nGlueType = 2\nShapeRouteStyle = 0\nConLineRouteExt = 0\nConFixedCode = 0\n"
            "NoAlignBox = TRUE\nDynFeedback = 2\n"
            "BeginArrow = 0\nEndArrow = 13\nLinePattern = 2\n"
            "TxtWidth = 35 mm\nTxtWidth.us = 1.375 in\nTxtHeight = 10 mm\nTxtHeight.us = 0.4 in\n"
            "TxtPinX = Controls.TextPosition\nTxtPinY = Controls.TextPosition.Y\n"
            "TxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\n"
            "\n[User]\n"
            'msvShapeCategories:  Value = "C4;Relationship"\n'
            "\n[Geometry]\n"
            "NoFill = TRUE\n"
            "RelMoveTo  X = 0; Y = 0\n"
            "RelLineTo  X = 0.5; Y = 0\n"
            "RelLineTo  X = 0.5; Y = 1\n"
            "RelLineTo  X = 1; Y = 1\n"
            "\n[Controls]\n"
            "TextPosition:  X = Width*0.5; Y = Height*0.5\n"
            "        XDyn = Controls.TextPosition; YDyn = Controls.TextPosition.Y\n"
            "        XCon = IF(OR(STRSAME(SHAPETEXT(TheText),\"\"),HideText),5,0); YCon = 0; CanGlue = FALSE\n"
            + cells5("Tip", T("Text verschieben", "Move the text", "Mover el texto", "Sposta il testo", "Déplacer le texte"))
            + "\n[Character]\n"
            "Row  Size = 8 pt\n"
            "Row  Size = 8 pt; Color = Char.Color; Font = Char.Font\n")
    return out


BOUNDARIES = [
    # file, NameU, dashed, category, names, prompts, keywords, text (name, kind)
    ("system_boundary", "Software system boundary", True, "SystemBoundary",
     T("Systemgrenze", "Software system boundary", "Límite del sistema", "Confine del sistema", "Limite du système"),
     T("Die Grenze eines Softwaresystems: legen Sie seine Container hinein, sie wächst mit. Name und Art stehen unten links.",
       "The boundary of a software system: drop its containers into it and it grows with them. Name and type are at the bottom left.",
       "El límite de un sistema de software: coloque sus contenedores dentro y crece con ellos. Nombre y tipo abajo a la izquierda.",
       "Il confine di un sistema software: rilascia i suoi container al suo interno e cresce con essi. Nome e tipo in basso a sinistra.",
       "La limite d'un système logiciel : déposez-y ses conteneurs, elle s'agrandit avec eux. Nom et type en bas à gauche."),
     T("C4, Systemgrenze, Grenze, Rahmen, Systemkontext, Container", "C4, system boundary, boundary, frame, system context, container",
       "C4, límite del sistema, límite, marco, contexto del sistema, contenedor", "C4, confine del sistema, confine, cornice, contesto del sistema, contenitore",
       "C4, limite du système, limite, cadre, contexte du système, conteneur"),
     T("Systemname", "System name", "Nombre del sistema", "Nome del sistema", "Nom du système"), K_SYSTEM),
    ("container_boundary", "Container boundary", True, "ContainerBoundary",
     T("Containergrenze", "Container boundary", "Límite del contenedor", "Confine del container", "Limite du conteneur"),
     T("Die Grenze eines Containers: legen Sie seine Komponenten hinein, sie wächst mit. Name und Art stehen unten links.",
       "The boundary of a container: drop its components into it and it grows with them. Name and type are at the bottom left.",
       "El límite de un contenedor: coloque sus componentes dentro y crece con ellos. Nombre y tipo abajo a la izquierda.",
       "Il confine di un container: rilascia i suoi componenti al suo interno e cresce con essi. Nome e tipo in basso a sinistra.",
       "La limite d'un conteneur : déposez-y ses composants, elle s'agrandit avec eux. Nom et type en bas à gauche."),
     T("C4, Containergrenze, Grenze, Rahmen, Komponenten, Container", "C4, container boundary, boundary, frame, components, container",
       "C4, límite del contenedor, límite, marco, componentes, contenedor", "C4, confine del container, confine, cornice, componenti, contenitore",
       "C4, limite du conteneur, limite, cadre, composants, conteneur"),
     T("Containername", "Container name", "Nombre del contenedor", "Nome del container", "Nom du conteneur"),
     T("[Container]", "[Container]", "[Contenedor]", "[Container]", "[Conteneur]")),
    ("enterprise_boundary", "Enterprise boundary", True, "EnterpriseBoundary",
     T("Unternehmensgrenze", "Enterprise boundary", "Límite de la empresa", "Confine dell'azienda", "Limite de l'entreprise"),
     T("Die Grenze eines Unternehmens: was darin liegt, gehört ihm. Sie wächst mit, der Name steht unten links.",
       "The boundary of an enterprise: what lies inside belongs to it. It grows with its contents, the name is at the bottom left.",
       "El límite de una empresa: lo que hay dentro le pertenece. Crece con su contenido, el nombre está abajo a la izquierda.",
       "Il confine di un'azienda: ciò che sta dentro le appartiene. Cresce con il contenuto, il nome è in basso a sinistra.",
       "La limite d'une entreprise : ce qui s'y trouve lui appartient. Elle s'agrandit avec son contenu, le nom est en bas à gauche."),
     T("C4, Unternehmensgrenze, Unternehmen, Organisation, Grenze, Rahmen", "C4, enterprise boundary, enterprise, organisation, boundary, frame",
       "C4, límite de la empresa, empresa, organización, límite, marco", "C4, confine dell'azienda, azienda, organizzazione, confine, cornice",
       "C4, limite de l'entreprise, entreprise, organisation, limite, cadre"),
     T("Unternehmensname", "Enterprise name", "Nombre de la empresa", "Nome dell'azienda", "Nom de l'entreprise"),
     T("[Unternehmen]", "[Enterprise]", "[Empresa]", "[Azienda]", "[Entreprise]")),
    ("deployment_node", "Deployment node", False, "DeploymentNode",
     T("Deployment-Knoten", "Deployment node", "Nodo de despliegue", "Nodo di deployment", "Nœud de déploiement"),
     T("Ein Ort, an dem Container laufen: ein Server, eine virtuelle Maschine, ein Cluster. Knoten lassen sich ineinander legen.",
       "A place where containers run: a server, a virtual machine, a cluster. Nodes can be nested.",
       "Un lugar donde se ejecutan contenedores: un servidor, una máquina virtual, un clúster. Los nodos se pueden anidar.",
       "Un luogo dove girano i container: un server, una macchina virtuale, un cluster. I nodi si possono annidare.",
       "Un endroit où s'exécutent des conteneurs : un serveur, une machine virtuelle, un cluster. Les nœuds s'imbriquent."),
     T("C4, Deployment-Knoten, Knoten, Server, Verteilung, Infrastruktur", "C4, deployment node, node, server, deployment, infrastructure",
       "C4, nodo de despliegue, nodo, servidor, despliegue, infraestructura", "C4, nodo di deployment, nodo, server, distribuzione, infrastruttura",
       "C4, nœud de déploiement, nœud, serveur, déploiement, infrastructure"),
     T("Knotenname", "Node name", "Nombre del nodo", "Nome del nodo", "Nom du nœud"), K_NODE),
]


def boundary(file, nu, dashed, category, names, prompts, keywords, name, kind):
    out = GEN
    if dashed:
        out += (f"# {names['de']} (SH-E02, C4): ein Container (JD10) ohne Fläche, gestrichelt; Name und Art unten links\n"
                "# (JFD_HeadingEdge \"Bottom\").  Ein reines Linien-Shape (style Connector, QuickStyleType 3, Linie 2 der\n"
                "# Verbinder-Liste in Variantenfarbe 7): in Designs ohne Shape-Linien (Kontrast) bleibt sie sichtbar.\n"
                "# ObjType 4: Beziehungen laufen über sie hinweg.\n")
    else:
        out += ("# Deployment-Knoten (SH-E02, C4): ein Container (JD10) ohne Fläche mit durchgezogenem Rahmen, Name und\n"
                "# Art unten links; Knoten lassen sich ineinander legen.  Ein reines Linien-Shape wie die Grenzen.\n")
    out += f"master: {nu}\n" + tr(names, "name") + tr(prompts, "prompt") + tr(keywords, "keywords") + tr(text2(name, kind), "text")
    out += "style: Connector\n"
    out += ("\n[Shape]\n"
            "Width = 120 mm\nWidth.us = 4.75 in\nHeight = 80 mm\nHeight.us = 3.25 in\n"
            "ObjType = 4\nQuickStyleType = 3\nQuickStyleLineMatrix = 2\nQuickStyleLineColor = 106\n"
            "BeginArrow = 0\nEndArrow = 0\n"
            f"LinePattern = {2 if dashed else 1}\n"
            "TxtWidth = MAX(Width-User.Pad*2,0.04 in)\n"
            "TxtHeight = User.JFD_HeadingSize\n"
            "TxtPinX = Width*0.5\n"
            "TxtPinY = User.JFD_HeadingSize*0.5\n"
            "TxtLocPinX = TxtWidth*0.5\n"
            "TxtLocPinY = TxtHeight*0.5\n"
            "VerticalAlign = 1\n"
            "\n[User]\n"
            'msvStructureType:                 Value = "Container"\n'
            f'msvShapeCategories:               Value = "C4;{category}"\n'
            "msvSDContainerMargin:             Value = 5 mm\n"
            "                                  Value.us = 0.2 in\n"
            "msvSDContainerResize:             Value = 1\n"
            "msvSDContainerLocked:             Value = FALSE\n"
            "msvSDContainerNoHighlight:        Value = FALSE\n"
            "msvSDContainerNoRibbon:           Value = FALSE\n"
            "msvSDContainerStyle:              Value = 1\n"
            "msvSDContainerStyleCount:         Value = 1\n"
            "msvSDHeadingStyle:                Value = 1\n"
            "msvSDHeadingStyleCount:           Value = 1\n"
            'msvSDContainerRequiredCategories: Value = ""\n'
            'msvSDContainerExcludedCategories: Value = "DoNotContain"\n'
            'JFD_HeadingEdge:                  Value = "Bottom"\n'
            "JFD_HeadingSize:                  Value = GUARD(MAX(10 mm,TEXTHEIGHT(TheText,Width)))\n"
            "                                  Value.us = GUARD(MAX(0.4 in,TEXTHEIGHT(TheText,Width)))\n"
            "# der Abstand des Texts zum Rahmen\n"
            "Pad:                              Value = 2 mm\n"
            "                                  Value.us = 0.08 in\n"
            "\n# der Rahmen\n"
            "[Geometry]\n"
            "NoFill = TRUE\n"
            "MoveTo  X = 0; Y = 0\n"
            "LineTo  X = Width; Y = 0\n"
            "LineTo  X = Width; Y = Height\n"
            "LineTo  X = 0; Y = Height\n"
            "LineTo  X = Geometry1.X1; Y = Geometry1.Y1\n"
            "\n" + connections_box() +
            "\n[Character]\n"
            "Row  Style = 1; Size = 10 pt\n"
            "Row  Style = 0; Size = 8 pt; Color = Char.Color; Font = Char.Font\n"
            "\n[Paragraph]\nRow  HorzAlign = 0\n"
            "\n# der Kopf unten als Teil wie bei Visios Containern (msvStructureType \"Heading\", die Innenseite oben):\n"
            "# Visio misst den Container aus Mitgliedern und Kopf-Teil, sonst legt es beim Anpassen Mitglieder auf den\n"
            "# Namen.  Der Teil zeichnet nichts; der Text gehört der Gruppe.\n"
            "[Part Heading]\n"
            "style: Connector\n"
            "\n[Shape]\n"
            "Height = GUARD(Sheet.1!User.JFD_HeadingSize)\n"
            "PinY = GUARD(Sheet.1!User.JFD_HeadingSize*0.5)\n"
            "LockTextEdit = 1\n"
            "\n[User]\n"
            "msvStructureType:           Value = \"Heading\"\n"
            "msvSDContainerHeadingEdge:  Value = \"Top\"\n")
    return out


def title():
    names = T("Diagrammtitel", "Diagram title", "Título del diagrama", "Titolo del diagramma", "Titre du diagramme")
    out = GEN + ("# Diagrammtitel (SH-E02, C4): die Art des Diagramms und der Name fett über einer Beschreibung, Text ohne\n"
                 "# Rahmen (Text Only), links oben ausgerichtet; der Kasten ohne Linie und Fläche ist das Ziel für den Klick.\n")
    out += "master: Diagram title\n" + tr(names, "name")
    out += tr(T("Der Titel eines C4-Diagramms: Art und Name, darunter eine Beschreibung.",
                "The title of a C4 diagram: its kind and name, a description below.",
                "El título de un diagrama C4: tipo y nombre, debajo una descripción.",
                "Il titolo di un diagramma C4: tipo e nome, sotto una descrizione.",
                "Le titre d'un diagramme C4 : type et nom, en dessous une description."), "prompt")
    out += tr(T("C4, Titel, Diagrammtitel, Überschrift, Systemkontext, Legende", "C4, title, diagram title, heading, system context, key",
                "C4, título, título del diagrama, encabezado, contexto del sistema, leyenda", "C4, titolo, titolo del diagramma, intestazione, contesto del sistema, legenda",
                "C4, titre, titre du diagramme, en-tête, contexte du système, légende"), "keywords")
    out += tr(text2(T("[Systemkontext] Name des Systems", "[System Context] System name", "[Contexto del sistema] Nombre del sistema",
                      "[Contesto del sistema] Nome del sistema", "[Contexte du système] Nom du système"),
                    T("Beschreibung des Diagramms", "Description of the diagram", "Descripción del diagrama", "Descrizione del diagramma",
                      "Description du diagramme")), "text")
    out += "style: Text Only\n"
    out += ("\n[Shape]\n"
            "Width = 120 mm\nWidth.us = 4.75 in\nHeight = 15 mm\nHeight.us = 0.625 in\n"
            "TxtWidth = Width\nTxtHeight = Height\nTxtPinX = Width*0.5\nTxtPinY = Height*0.5\n"
            "TxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\n"
            "VerticalAlign = 0\n"
            "\n[User]\n"
            'msvShapeCategories:  Value = "C4;Title"\n'
            "\n[Character]\n"
            "Row  Style = 1; Size = 14 pt\n"
            "Row  Style = 0; Size = 9 pt; Color = Char.Color; Font = Char.Font\n"
            "\n[Paragraph]\nRow  HorzAlign = 0\n"
            "\n# der Kasten: ohne Linie und Fläche, ein Ziel für den Klick\n"
            "[Geometry]\nNoFill = TRUE\nNoLine = TRUE\n"
            "MoveTo  X = 0; Y = 0\nLineTo  X = Width; Y = 0\nLineTo  X = Width; Y = Height\nLineTo  X = 0; Y = Height\nLineTo  X = 0; Y = 0\n")
    return out


# ---------------------------------------------------------------- the stencil

ORDER = ["person", "software_system", "container", "container_database", "component", "system_boundary",
         "external_person", "external_system", "container_queue", "container_web_browser", "container_mobile_app",
         "container_boundary", "enterprise_boundary", "deployment_node", "infrastructure_node", "relationship", "diagram_title"]


def stencil_txt():
    out = GEN + ("# C4-Modell (SH-E02, JD34): Person, Softwaresystem, Container in fünf Formen, Komponente, Beziehung,\n"
                 "# Grenzen (Systemkontext-Rahmen) und Deployment-Knoten als Container, Infrastrukturknoten, Diagrammtitel.\n"
                 "# Schnell-Shapes: die ersten sechs.\n")
    out += "stencil: C4 Model\nfile: c4\n"
    out += tr(T("C4-Modell", "C4 model", "Modelo C4", "Modello C4", "Modèle C4"), "name")
    out += "category: software\n"
    out += "masters: " + ", ".join(ORDER) + "\nquick: 6\n"
    return out


def main():
    d = os.path.join(HERE, FOLDER)
    os.makedirs(d, exist_ok=True)
    files = {}
    for (file, nu, form, level, external, category, size, names, prompts, keywords, text) in ELEMENTS:
        files[file] = element(file, nu, form, level, external, category, size, names, prompts, keywords, text, ELEMENT_COMMENT[file])
    by_file = {e[0]: e for e in ELEMENTS}
    for (file, nu, of, names, prompts, keywords) in EXTERNALS:
        e = by_file[of]
        comment = f"# {names['de']} (SH-E02, C4): wie {e[7]['de']}, mit Extern eingeschaltet (Variantenfarbe 7).\n"
        files[file] = element(file, nu, e[2], e[3], True, e[5], e[6], names, prompts, keywords, e[10], comment)
    for b in BOUNDARIES:
        files[b[0]] = boundary(*b)
    files["relationship"] = relationship()
    files["diagram_title"] = title()
    assert sorted(files) == sorted(ORDER), (sorted(files), sorted(ORDER))
    for name, body in files.items():
        with open(os.path.join(d, name + ".master"), "w", encoding="utf-8", newline="\n") as f:
            f.write(body)
    with open(os.path.join(d, "stencil.txt"), "w", encoding="utf-8", newline="\n") as f:
        f.write(stencil_txt())
    # masters no longer in the table go
    for f in os.listdir(d):
        if f.endswith(".master") and f[:-7] not in files:
            os.remove(os.path.join(d, f))
    print(f"wrote {len(files)} masters to stencils/{FOLDER}")


if __name__ == "__main__":
    main()

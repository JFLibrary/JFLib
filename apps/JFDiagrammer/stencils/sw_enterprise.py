#!/usr/bin/env python3
# sw_enterprise.py -- (JD42) SH-259 Unternehmensanwendung.  Used by make_software.py; not a generator itself; shared helpers in
# sw_parts.py, looks and units in sw_common.py.

import os
import re

import wf_controls as wfc
from sw_common import (WM, WPart, SM, SPart, T, P, px, mm, q, n, LANGS, five, sec, poly, moveto, lineto, ellipse_row, plus, minus,
                       prop_text, prop_bool, prop_num, prop_list, act_toggle, act_list, control, four_points, category, text_block,
                       rect_rows, flow, line_part, HERE)
from sw_dfd import cloud_rows, cloud_points
from sw_parts import cat, line1d, lollipop, cells_bar, composite, SYMBOLS, IFACE_PROMPT, IFACE_KW

# ------------------------------------------------------------------------------- SH-259 Unternehmensanwendung

MACHINES = [
    # (file, NameU, names, keywords, symbol, copies, Visio's name)
    ("server", "Application server", T("Server", "Server", "Servidor", "Server", "Serveur"),
     T("Server, Anwendungsserver, Rechner, Dienst", "server, application server, computer, service", "servidor, aplicación, equipo",
       "server, applicazione, computer", "serveur, application, ordinateur"), "server_tower", 1, "Server"),
    ("servers", "Application servers", T("Server (mehrere)", "Servers", "Servidores", "Server (più)", "Serveurs"),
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
    cat(m, "Enterprise;Computer")
    return m, files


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
           "spart Visio die Überdeckung aus).  Visio: „Komponente“.", mm(30, 1.25), mm(20, 0.75),
           text=T("Komponente", "Component", "Componente", "Componente", "Composant"))
    m.geom(sec(rect_rows("0", "0", "Width", "Height")))
    text_block(m, x="Width*0.5+1.5 mm", w="Width-6 mm")
    four_points(m)
    m.cell("ObjType", "1")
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


def enterprise(probe=False):
    ms, files = [], {}
    for row in MACHINES:
        m, f = machine(row)
        ms.append(m)
        files.update(f)
    ms += [boundary(), data_store_cylinder(), component(), enterprise_interface()]
    return ms, files



def masters(folder, probe=False):
    if folder == "sw_enterprise":
        return enterprise(probe)
    return [], {}

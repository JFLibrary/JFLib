#!/usr/bin/env python3
# make_building_templates.py -- (JD34) writes the templates of the building and network part of JD34:
# escape_plan (Flucht- und Rettungsplan, SH-E08), smart_home (Gebäudeautomation, SH-E05) and net_docs
# (Netzwerk-Dokumentation, SH-E13), each template.txt and its starter.  Deterministic; run it after a
# change here and commit what it writes:
#
#     python apps/JFDiagrammer/templates/make_building_templates.py
#
# Why a generator: the starters are one office floor (the escape plan, at 1:100 on A3) and two
# diagrams on A3 at 1:1 whose coordinates are computed once here, metric in mm and the US starter the
# same drawing in inches, scaled to fit (make_plan_templates.US = 0.9 / 25.4).
#
# Pages: the escape plan A3 landscape at 1:100 (DIN ISO 23601: no smaller than 1:100 for small and
# medium buildings), US Tabloid landscape at 1/8" = 1'-0" (1:96); the others A3 landscape at 1:1, US
# Tabloid.  The patch panel's ports are parts of its group: their shape data come from Sub.<n>.Prop.<Row>
# (templates/README.md; the ports are Sub.2, 4, 6 ..., the labels between them).

import os

from make_plan_templates import Starter, L5, length, write, LANGS, n

GEN = "# Erzeugt von templates/make_building_templates.py (JD34) -- nicht von Hand ändern.\n"

PAGE_100 = """[PageSheet]
PageWidth = 42000 mm
PageHeight = 29700 mm
PageScale = 1 mm
DrawingScale = 100 mm
DrawingScaleType = 4
PageWidth.us = 1632 in
PageHeight.us = 1056 in
PageScale.us = 0.125 in
DrawingScale.us = 12 in
DrawingScaleType.us = 1
PrintPageOrientation = 2
"""

PAGE_A3 = """[PageSheet]
PageWidth = 420 mm
PageHeight = 297 mm
PageWidth.us = 17 in
PageHeight.us = 11 in
PrintPageOrientation = 2
"""


# (JD51) the context register a template brings (VL-04): Plan (building plans), its space plan form,
# Verfahrenstechnik
REGISTERS = {'escape_plan': 'plan'}


def template(folder, name_u, names, descs, category, order, stencils, active, starters, page, comment, extra=""):
    s = GEN + "".join(f"# {l}\n" for l in comment.strip().splitlines())
    s += f"template: {name_u}\nfile: {folder}\n"
    s += "".join(f"name.{l}: {names[l]}\n" for l in LANGS)
    s += "".join(f"description.{l}: {descs[l]}\n" for l in LANGS)
    s += f"category: {category}\norder: {order}\nstencils: {', '.join(stencils)}\nactive: {active}\n"
    # (JD51) the register Plan or Verfahrenstechnik (templates/README.md, registers)
    if folder in REGISTERS:
        s += f"registers: {REGISTERS[folder]}\n"
    if starters:
        s += f"starters: {', '.join(starters)}\n"
    s += "\n" + page + extra
    return s


def starter(name_u, names, descs, comment):
    st = Starter(name_u, names, descs, comment)
    st.head = st.head.replace("# Erzeugt von templates/make_plan_templates.py (JD31) -- nicht von Hand ändern.\n", GEN)
    return st


def sized(w, h):
    return length("Width", w) + "; " + length("Height", h)


def texts(t):
    return [f'Text.{l} = "{t[l]}"' for l in LANGS]


def tip(st, p, w, h, t):
    st.row("tip", 'Stencil = "callouts"; Master = "Tip"; Tip = TRUE', length("PinX", p[0]) + "; " + length("PinY", p[1]), sized(w, h), *texts(t))


# ------------------------------------------------------------------------------- the escape plan

# the office floor (drawing mm at 1:100): 24 x 13 m, a corridor of 2 m along x
BX0, BY0, BX1, BY1 = 2500, 7000, 26500, 20000
CY0, CY1 = 12500, 14500

SIGNS = {
    "Emergency exit": L5("Notausgang", "Emergency exit", "Salida de emergencia", "Uscita di emergenza", "Sortie de secours"),
    "First aid": L5("Erste Hilfe", "First aid", "Primeros auxilios", "Pronto soccorso", "Premiers secours"),
    "Fire extinguisher": L5("Feuerlöscher", "Fire extinguisher", "Extintor", "Estintore", "Extincteur"),
    "Fire alarm call point": L5("Brandmelder", "Fire alarm call point", "Pulsador de alarma", "Pulsante di allarme", "Déclencheur manuel"),
    "Assembly point": L5("Sammelstelle", "Assembly point", "Punto de reunión", "Punto di raccolta", "Point de rassemblement"),
    "You are here": L5("Standort", "You are here", "Usted está aquí", "Voi siete qui", "Vous êtes ici"),
    "Escape direction": L5("Fluchtrichtung", "Escape direction", "Dirección de evacuación", "Direzione di fuga", "Sens d'évacuation"),
    "route1": L5("Erster Rettungsweg", "First escape route", "Primera vía de evacuación", "Prima via di fuga", "Premier chemin d'évacuation"),
    "route2": L5("Zweiter Rettungsweg", "Second escape route", "Segunda vía de evacuación", "Seconda via di fuga", "Second chemin d'évacuation"),
}

ROOMS = [
    (L5("Büro 1", "Office 1", "Oficina 1", "Ufficio 1", "Bureau 1"), 5500, 17500),
    (L5("Büro 2", "Office 2", "Oficina 2", "Ufficio 2", "Bureau 2"), 11500, 17500),
    (L5("Besprechung", "Meeting", "Reuniones", "Riunioni", "Réunion"), 17500, 17500),
    (L5("Büro 3", "Office 3", "Oficina 3", "Ufficio 3", "Bureau 3"), 23500, 17500),
    (L5("Treppenhaus", "Staircase", "Escalera", "Vano scala", "Cage d'escalier"), 4500, 7350),
    (L5("Teeküche", "Kitchenette", "Office", "Angolo cottura", "Kitchenette"), 9500, 10000),
    (L5("Lager", "Store room", "Almacén", "Magazzino", "Réserve"), 15500, 10000),
    (L5("Technik", "Plant room", "Sala técnica", "Locale tecnico", "Local technique"), 22500, 10000),
]


def building(st):
    """the floor's walls, doors and windows (the template tool joins the walls and docks the openings)"""
    for i, (b, e) in enumerate([((BX0, BY0), (BX1, BY0)), ((BX1, BY0), (BX1, BY1)), ((BX1, BY1), (BX0, BY1)), ((BX0, BY1), (BX0, BY0))]):
        st.line(f"wall{i + 1}", "walls", "Wall", b, e, "Prop.Thickness = 365 mm; Prop.Thickness.us = 14 in")
    inner = [((BX0, CY0), (BX1, CY0), 240), ((BX0, CY1), (BX1, CY1), 240), ((8500, CY1), (8500, BY1), 115), ((14500, CY1), (14500, BY1), 115),
             ((20500, CY1), (20500, BY1), 115), ((6500, BY0), (6500, CY0), 240), ((12500, BY0), (12500, CY0), 115), ((18500, BY0), (18500, CY0), 115)]
    for i, (b, e, t) in enumerate(inner):
        us = {240: "9.5 in", 115: "4.5 in"}[t]
        st.line(f"inner{i + 1}", "walls", "Wall", b, e, f"Prop.Thickness = {t} mm; Prop.Thickness.us = {us}")
    k = 0
    for x in (3500, 9500, 15500, 21500):
        k += 1
        st.line(f"door{k}", "walls", "Door", (x, CY1), (x + 1010, CY1))
    for x in (3500, 8500, 14500, 20500):
        k += 1
        st.line(f"door{k}", "walls", "Door", (x + 1010, CY0), (x, CY0))
    st.line("exit1", "walls", "Door", (BX0, CY0 + 400), (BX0, CY1 - 400))
    st.line("exit2", "walls", "Door", (BX1, CY1 - 400), (BX1, CY0 + 400))
    for i, (x0, x1) in enumerate([(3500, 5500), (10000, 12000), (16000, 18000), (22000, 24500)]):
        st.line(f"win{i + 1}", "walls", "Window", (x0, BY1), (x1, BY1))


def escape_starter():
    st = starter("sample", L5("Beispiel: Bürogeschoss", "Sample: Office floor", "Ejemplo: planta de oficinas", "Esempio: piano uffici",
                              "Exemple : étage de bureaux"),
                 L5("Ein Flucht- und Rettungsplan für ein Bürogeschoss im Maßstab 1:100 nach der Systematik von DIN ISO 23601: Rettungswege, "
                    "Zeichen, Standort, Legende, Hinweise, Übersichtsplan und Planangaben, zum Abwandeln.",
                    "An escape plan of an office floor at a scale of 1:100 after the system of ISO 23601: escape routes, signs, location, "
                    "legend, notices, overview plan and plan data, to adapt.",
                    "Un plano de evacuación de una planta de oficinas a escala 1:100 según el sistema de ISO 23601, para adaptar.",
                    "Un piano di evacuazione di un piano uffici in scala 1:100 secondo il sistema della ISO 23601, da adattare.",
                    "Un plan d'évacuation d'un étage de bureaux à l'échelle 1:100 selon le système de l'ISO 23601, à adapter."),
                 "Startdiagramm „Beispiel: Bürogeschoss“ (SH-E08, JD34): ein Bürogeschoss 24 x 13 m mit Flur; die Rettungswege\n"
                 "liegen unter den Wänden; die Zeichen in Papiergröße (10 mm), wo sie hängen; rechts Legende, Hinweise,\n"
                 "Übersichtsplan und Planangaben.")
    ep = "escape_plan"
    # the routes first, under the walls
    st.at("route", ep, "Escape route", ((BX0 + BX1) / 2, (CY0 + CY1) / 2), sized(BX1 - BX0, CY1 - CY0))
    st.at("route2", ep, "Escape route", ((BX0 + 6500) / 2, (BY0 + CY0) / 2), sized(6500 - BX0, CY0 - BY0), 'Actions = "Kind1"')
    building(st)
    st.at("stairs", ep, "Stairs", (4500, 9400))
    for i, (x, y, ang) in enumerate([(6000, 13500, 180), (10500, 13500, 180), (18500, 13500, 0), (23000, 13500, 0), (5800, 11300, 90)]):
        more = [f"Angle = {ang} deg"] if ang else []
        st.at(f"arrow{i + 1}", ep, "Escape direction", (x, y), sized(1200, 900), *more)
    for i, (m, x, y) in enumerate([("Emergency exit", BX0 + 700, CY1 - 500), ("Emergency exit", BX1 - 700, CY1 - 500),
                                   ("Fire extinguisher", 12000, CY1 - 600), ("Fire alarm call point", 13200, CY1 - 600),
                                   ("First aid", 16800, CY1 - 600), ("Fire extinguisher", 24300, CY0 + 600)]):
        st.at(f"sign{i + 1}", ep, m, (x, y), sized(1000, 1000))
    st.at("here", ep, "You are here", (14400, CY0 + 500), sized(1000, 1000))
    for i, (t, x, y) in enumerate(ROOMS):
        st.row(f"room{i + 1}", 'Stencil = "standard"; Master = "Text box"', length("PinX", x) + "; " + length("PinY", y), sized(3000, 500), *texts(t))
    # header and the right column
    st.at("header", ep, "Escape plan header", (21000, 27650), sized(40000, 2100))
    cx = 35000
    st.at("legend", ep, "Legend frame", (cx, 21600), sized(9500, 7400))
    rows = ["Emergency exit", "First aid", "Fire extinguisher", "Fire alarm call point", "Assembly point", "You are here", "Escape direction",
            "route1", "route2"]
    for i, key in enumerate(rows):
        col, row = divmod(i, 5)
        x, y = cx - 4000 + 4800 * col, 23800 - 1250 * row
        if key.startswith("route"):
            more = ['Actions = "Kind1"'] if key == "route2" else []
            st.at(f"lg{i + 1}", ep, "Escape route", (x, y), sized(1000, 700), *more)
        else:
            size = sized(1000, 750) if key == "Escape direction" else sized(900, 900)
            more = [f'Text.{l} = ""' for l in LANGS] if key == "You are here" else []
            st.at(f"lg{i + 1}", ep, key, (x, y), size, *more)
        st.row(f"lt{i + 1}", f'Stencil = "{ep}"; Master = "Legend text"', length("PinX", x + 2300) + "; " + length("PinY", y), sized(3400, 500),
               *texts(SIGNS[key]))
    st.at("fire", ep, "Fire safety notice", (cx, 14900), sized(9500, 5200))
    st.at("accident", ep, "Emergency safety notice", (cx, 10500), sized(9500, 3400))
    st.at("overview", ep, "Overview plan", (cx, 6050), sized(9500, 4500))
    st.at("ov_house", ep, "Plan section", (cx - 1400, 5700), sized(4200, 2200), 'In = "overview"')
    st.at("ov_assembly", ep, "Assembly point", (cx + 2900, 5300), sized(1000, 1000), 'In = "overview"')
    st.row("ov_text", 'Stencil = "standard"; Master = "Text box"', length("PinX", cx + 2900) + "; " + length("PinY", 4400), sized(2600, 400),
           *texts(L5("Sammelstelle", "Assembly point", "Punto de reunión", "Punto di raccolta", "Point de rassemblement")), 'In = "overview"')
    st.at("info", ep, "Plan information", (cx, 2200), sized(9500, 2800))
    st.at("north", "annotations", "North arrow 1", (27500, 22000))
    st.at("scale", "annotations", "Drawing scale", (5500, 2400))
    tip(st, (17500, 2300), 12500, 2600,
        L5("Tipp: Wände, Türen und Treppen kommen aus Wände und Flucht- und Rettungspläne; die Zeichen gehören an die Stelle, an der sie "
           "hängen. Objekt und Ersteller stehen unter Datei › Eigenschaften. Diesen Hinweis können Sie löschen.",
           "Tip: walls, doors and stairs come from Walls and Escape and Evacuation Plans; put the signs where they hang. Facility and "
           "designer are under File › Properties. You can delete this note.",
           "Consejo: muros, puertas y escaleras vienen de Muros y de Planos de evacuación; coloque las señales donde cuelgan. Edificio y "
           "autor en Archivo › Propiedades. Puede eliminar esta nota.",
           "Suggerimento: muri, porte e scale provengono da Muri e da Piani di evacuazione; mettere i segnali dove sono appesi. Edificio e "
           "redattore in File › Proprietà. È possibile eliminare questa nota.",
           "Astuce : murs, portes et escaliers viennent de Murs et de Plans d'évacuation ; placez les signaux là où ils sont accrochés. "
           "Bâtiment et auteur sous Fichier › Propriétés. Vous pouvez supprimer cette note."))
    return st


# ------------------------------------------------------------------------------- smart home

def smart_starter():
    st = starter("sample", L5("Beispiel: Einfamilienhaus", "Sample: House", "Ejemplo: vivienda unifamiliar", "Esempio: casa unifamiliare",
                              "Exemple : maison individuelle"),
                 L5("Die KNX-Topologie eines Hauses mit zwei Linien, Koppler, Spannungsversorgungen, Sensoren und Aktoren, dazu ein "
                    "Thread- und ein Zigbee-Netz und zwei Szenen, zum Abwandeln.",
                    "The KNX topology of a house with two lines, couplers, power supplies, sensors and actuators, a Thread and a Zigbee "
                    "network and two scenes, to adapt.",
                    "La topología KNX de una vivienda con dos líneas, acopladores, fuentes, sensores y actuadores, una red Thread y una "
                    "Zigbee y dos escenas, para adaptar.",
                    "La topologia KNX di una casa con due linee, accoppiatori, alimentatori, sensori e attuatori, una rete Thread e una "
                    "Zigbee e due scenari, da adattare.",
                    "La topologie KNX d'une maison avec deux lignes, coupleurs, alimentations, capteurs et actionneurs, un réseau Thread "
                    "et un réseau Zigbee et deux scènes, à adapter."),
                 "Startdiagramm „Beispiel: Einfamilienhaus“ (SH-E05, JD34): Bereich 1 mit den Linien 1.1 (Erdgeschoss) und 1.2\n"
                 "(Obergeschoss), Geräte mit physischer Adresse an der Busleitung, der IP-Router als Bereichskoppler; rechts\n"
                 "Thread, Zigbee und die Szenen.")
    sh = "smart_home"
    # the IP router (area coupler) at the left, the couplers first in their lines: the area line runs down
    # the left edge and into each line, no bus line crosses a name
    st.at("area", sh, "Bus area", (153, 168), sized(290, 230), "Prop.AreaName.de = \"Haus\"; Prop.AreaName.en = \"House\"; "
          "Prop.AreaName.es = \"Casa\"; Prop.AreaName.it = \"Casa\"; Prop.AreaName.fr = \"Maison\"")
    st.at("router", sh, "Bus/IP router", (28, 255), 'Prop.Address = "1.0.0"', 'In = "area"')
    floors = [("l1", 1, 196, L5("Erdgeschoss", "Ground floor", "Planta baja", "Piano terra", "Rez-de-chaussée"),
               [("Line coupler", "1.1.0"), ("Bus power supply", ""), ("Push-button sensor", "1.1.1"), ("Presence detector", "1.1.2"),
                ("Switch actuator", "1.1.3"), ("Blind actuator", "1.1.4")]),
              ("l2", 2, 103, L5("Obergeschoss", "Upper floor", "Planta alta", "Primo piano", "Étage"),
               [("Line coupler", "1.2.0"), ("Bus power supply", ""), ("Room temperature controller", "1.2.1"), ("Window contact", "1.2.2"),
                ("Heating actuator", "1.2.3"), ("Dimming actuator", "1.2.4")])]
    for key, line, y, name, devs in floors:
        st.at(key, sh, "Bus line area", (172, y), sized(248, 72), f"Prop.Line = {line}", *[f'Prop.LineName.{l} = "{name[l]}"' for l in LANGS],
              'In = "area"')
        prev = None
        for i, (m, addr) in enumerate(devs):
            dk = f"{key}d{i + 1}"
            more = [f'Prop.Address = "{addr}"'] if addr else []
            st.at(dk, sh, m, (72 + 42 * i, y - 6), *more, f'In = "{key}"')
            if prev:
                st.row(f"{dk}bus", f'Stencil = "{sh}"; Master = "Bus line"; From = "{prev}"; To = "{dk}"')
            prev = dk
        st.row(f"{key}up", f'Stencil = "{sh}"; Master = "Bus line"; From = "router"; To = "{key}d1"')
    # IP, Thread, Zigbee
    st.at("hub", sh, "Smart home hub", (350, 255), 'Prop.Address = "10.0.0.20"')
    st.row("ip1", 'Stencil = "net_docs"; Master = "Copper cable"; From = "router"; To = "hub"')
    st.at("br", sh, "Thread border router", (330, 200))
    st.at("plug", sh, "Smart plug", (395, 215))
    st.at("leak", sh, "Water leak sensor", (395, 180))
    st.row("ip2", 'Stencil = "net_docs"; Master = "Copper cable"; From = "hub"; To = "br"')
    st.row("r1", f'Stencil = "{sh}"; Master = "Radio link"; From = "br"; To = "plug"')
    st.row("r2", f'Stencil = "{sh}"; Master = "Radio link"; From = "br"; To = "leak"')
    st.at("zc", sh, "Zigbee coordinator", (330, 140))
    st.at("motion", sh, "Motion detector", (395, 140))
    st.row("r3", f'Stencil = "{sh}"; Master = "Radio link"; From = "zc"; To = "motion"', 'Actions = "Protocol1"')
    st.row("ip3", 'Stencil = "net_docs"; Master = "Copper cable"; From = "hub"; To = "zc"')
    st.at("scene1", sh, "Scene", (330, 70), "Prop.SceneNo = 3")
    st.at("scene2", sh, "Scene", (390, 70), "Prop.SceneNo = 1",
          *[f'Prop.SceneName.{l} = "{v}"' for l, v in L5("Alles aus", "All off", "Todo apagado", "Tutto spento", "Tout éteint").items()],
          *texts(L5("Alle Leuchten aus\\nJalousien ab\\nHeizung Absenkbetrieb", "All lights off\\nBlinds down\\nHeating set back",
                    "Todas las luces apagadas\\nPersianas abajo\\nCalefacción reducida", "Tutte le luci spente\\nTapparelle giù\\nRiscaldamento ridotto",
                    "Toutes les lumières éteintes\\nStores baissés\\nChauffage réduit")))
    tip(st, (150, 25), 200, 22,
        L5("Tipp: Legen Sie Geräte in eine Linie, Linien in einen Bereich; die physische Adresse steht in den Shape-Daten und unter dem "
           "Namen. Diesen Hinweis können Sie löschen.",
           "Tip: put devices into a line and lines into an area; the physical address is in the shape data and under the name. You can "
           "delete this note.",
           "Consejo: coloque los dispositivos en una línea y las líneas en un área; la dirección física está en los datos y bajo el "
           "nombre. Puede eliminar esta nota.",
           "Suggerimento: mettere i dispositivi in una linea e le linee in un'area; l'indirizzo fisico è nei dati e sotto il nome. È "
           "possibile eliminare questa nota.",
           "Astuce : placez les appareils dans une ligne et les lignes dans une zone ; l'adresse physique figure dans les données et "
           "sous le nom. Vous pouvez supprimer cette note."))
    return st


# ------------------------------------------------------------------------------- network documentation

PITCH, EAR, GAP = 10, 9, 3


def port_x(x0, k):
    return x0 + EAR + (k - 0.5) * PITCH + ((k - 1) // 6) * GAP


OUTLETS = ["1.01", "1.02", "1.03", "1.04", "1.05", "1.06", "1.07", "1.08", "AP 1", "AP 2", "", "", "2.01", "2.02", "2.03", "2.04",
           "", "", "", "", "", "", "", ""]


def net_starter():
    st = starter("sample", L5("Beispiel: Patchfeld und Switch", "Sample: Patch panel and switch", "Ejemplo: panel de parcheo y switch",
                              "Esempio: pannello e switch", "Exemple : panneau de brassage et commutateur"),
                 L5("Ein Patchfeld über einem Switch mit Portbelegung, Patchkabeln, PoE und den Uplinks, zum Abwandeln.",
                    "A patch panel over a switch with the port assignment, patch cables, PoE and the uplinks, to adapt.",
                    "Un panel de parcheo sobre un switch con asignación de puertos, latiguillos, PoE y enlaces ascendentes.",
                    "Un pannello di permutazione sopra uno switch con assegnazione delle porte, cavi di patch, PoE e uplink.",
                    "Un panneau de brassage au-dessus d'un commutateur avec affectation des ports, cordons, PoE et liaisons montantes."),
                 "Startdiagramm „Beispiel: Patchfeld und Switch“ (SH-E13, JD34): die Ports auf gleicher Teilung übereinander; die\n"
                 "Belegung in den Shape-Daten der Ports (Sub.<n>.Prop), die Patchkabel an den Ports geklebt.")
    nd = "net_docs"
    x0 = 50
    st.at("panel", nd, "Patch panel", (x0 + 267 / 2, 200), *texts(L5("Patchfeld A", "Patch panel A", "Panel A", "Pannello A", "Panneau A")),
          'Prop.Rack = "Schrank 1, HE 40"; Prop.Category = "Cat6A"')
    port_cells, sw_cells = [], []
    for k, t in enumerate(OUTLETS, start=1):
        if not t:
            continue
        port_cells.append(f'Sub.{2 * k}.Prop.Target = "{t}"; Sub.{2 * k}.Prop.Status = "Belegt"')
        vlan = "Trunk" if t.startswith("AP") else "10"
        cell = f'Sub.{2 * k}.Prop.Target = "PP-A {k}"; Sub.{2 * k}.Prop.VLAN = "{vlan}"; Sub.{2 * k}.Prop.Status = "Belegt"'
        if t.startswith("AP"):
            cell += f'; Sub.{2 * k}.Prop.PoE = "PoE+ (30 W)"'
        sw_cells.append(cell)
    st.rows[-1] += "\n" + "\n".join(" " * 7 + c for c in port_cells)
    st.at("switch", nd, "Access switch", (x0 + 313 / 2, 120), 'Sub.50.Prop.Target = "Core 1/0/1"; Sub.50.Prop.VLAN = "Trunk"')
    st.rows[-1] += "\n" + "\n".join(" " * 8 + c for c in sw_cells)
    for k, t in enumerate(OUTLETS, start=1):
        if not t:
            continue
        x = port_x(x0, k)
        st.line(f"patch{k}", nd, "Copper cable", (x, 180), (x, 140), f'BeginOn = "panel"; BeginPoint = {k}; EndOn = "switch"; EndPoint = {k}')
    st.at("core", "netsym", "Workgroup switch", (395, 165), *texts(L5("Core-Switch", "Core switch", "Switch troncal", "Switch di core", "Commutateur cœur")))
    sfp = x0 + EAR + 24 * PITCH + 3 * GAP + 6 + 0.5 * PITCH
    st.line("uplink", nd, "DAC cable", (sfp, 140), (395, 165), 'BeginOn = "switch"; BeginPoint = 25; EndOn = "core"; EndPoint = 1', 'Prop.CableId = "DAC-1"')
    tip(st, (210, 40), 220, 18,
        L5("Tipp: Ein zweiter Klick auf einen Port wählt ihn; seine Shape-Daten nennen Ziel, Raum, Kabel und Status bzw. Ziel, VLAN, PoE und "
           "Status. Patchkabel kleben an den Ports. Diesen Hinweis können Sie löschen.",
           "Tip: a second click on a port selects it; its shape data give destination, room, cable and status, or destination, VLAN, PoE "
           "and status. Patch cables glue to the ports. You can delete this note.",
           "Consejo: un segundo clic en un puerto lo selecciona; sus datos indican destino, sala, cable y estado, o destino, VLAN, PoE y "
           "estado. Los latiguillos se pegan a los puertos. Puede eliminar esta nota.",
           "Suggerimento: un secondo clic su una porta la seleziona; i suoi dati indicano destinazione, stanza, cavo e stato, oppure "
           "destinazione, VLAN, PoE e stato. I cavi si incollano alle porte. È possibile eliminare questa nota.",
           "Astuce : un deuxième clic sur un port le sélectionne ; ses données donnent destination, salle, câble et état, ou destination, "
           "VLAN, PoE et état. Les cordons se collent aux ports. Vous pouvez supprimer cette note."))
    return st


# ------------------------------------------------------------------------------- the templates

def main():
    write("escape_plan", {
        "template.txt": template(
            "escape_plan", "Escape Plan",
            L5("Flucht- und Rettungsplan", "Escape Plan", "Plano de evacuación", "Piano di evacuazione", "Plan d'évacuation"),
            L5("Flucht- und Rettungspläne nach der Systematik von DIN ISO 23601 im Maßstab 1:100: Rettungswege, Fluchtrichtung, Standort, "
               "Rettungs- und Brandschutzzeichen (eigene Piktogramme), Legende und Hinweise.",
               "Escape plans after the system of ISO 23601 at a scale of 1:100: escape routes, escape direction, location, safe condition "
               "and fire equipment signs (own pictograms), legend and notices.",
               "Planos de evacuación según el sistema de ISO 23601 a escala 1:100: vías, dirección, ubicación, señales (pictogramas "
               "propios), leyenda y avisos.",
               "Piani di evacuazione secondo il sistema della ISO 23601 in scala 1:100: vie di fuga, direzione, posizione, segnali "
               "(pittogrammi propri), legenda e avvisi.",
               "Plans d'évacuation selon le système de l'ISO 23601 à l'échelle 1:100 : chemins, sens, position, signaux (pictogrammes "
               "propres), légende et consignes."),
            "maps", 84, ["escape_plan", "walls", "annotations"], "escape_plan", ["sample"], PAGE_100,
            "Flucht- und Rettungsplan (SH-E08, JD34): A3 quer 1:100 (US: Tabloid, 1/8\" = 1'-0\"), Flucht- und Rettungspläne\n"
            "vorn, dazu Wände und Anmerkungen; ein Startdiagramm mit einem Bürogeschoss."),
        "sample.starter": escape_starter().render(),
    })
    write("smart_home", {
        "template.txt": template(
            "smart_home", "Building Automation",
            L5("Gebäudeautomation", "Building Automation", "Domótica", "Automazione degli edifici", "Domotique"),
            L5("Smart Home und Gebäudeautomation herstellerneutral: KNX-Bereiche und -Linien, Sensoren, Aktoren, Koppler, Thread, Matter "
               "und Zigbee, Szenen; die Adressen in den Shape-Daten.",
               "Smart home and building automation, vendor-neutral: KNX areas and lines, sensors, actuators, couplers, Thread, Matter and "
               "Zigbee, scenes; the addresses in the shape data.",
               "Hogar inteligente y domótica sin fabricante: áreas y líneas KNX, sensores, actuadores, acopladores, Thread, Matter y "
               "Zigbee, escenas.",
               "Smart home e automazione degli edifici senza marchi: aree e linee KNX, sensori, attuatori, accoppiatori, Thread, Matter e "
               "Zigbee, scenari.",
               "Maison connectée et domotique sans marque : zones et lignes KNX, capteurs, actionneurs, coupleurs, Thread, Matter et "
               "Zigbee, scènes."),
            "network", 56, ["smart_home", "net_docs"], "smart_home", ["sample"], PAGE_A3,
            "Gebäudeautomation (SH-E05, JD34): A3 quer (US: Tabloid), Smart Home und Gebäudeautomation vorn, die\n"
            "Netzwerk-Dokumentation für die IP-Seite; ein Startdiagramm mit einem Einfamilienhaus.",
            extra="\n[Style Connector]\nEndArrow = 0\nBeginArrow = 0\n"),
        "sample.starter": smart_starter().render(),
    })
    write("net_docs", {
        "template.txt": template(
            "net_docs", "Network Documentation",
            L5("Netzwerk-Dokumentation", "Network Documentation", "Documentación de red", "Documentazione di rete", "Documentation réseau"),
            L5("Netzwerk dokumentieren im Stil von JFNetworker: Patchfelder und Switches mit Portbelegung, VLAN- und Subnetz-Bereiche, "
               "PoE, WLAN-Ausleuchtung und Kabelarten.",
               "Document networks in JFNetworker's style: patch panels and switches with their port assignment, VLAN and subnet areas, PoE, "
               "WLAN coverage and cable kinds.",
               "Documente redes al estilo de JFNetworker: paneles y switches con asignación de puertos, VLAN, subredes, PoE, cobertura WLAN "
               "y tipos de cable.",
               "Documentare reti nello stile di JFNetworker: pannelli e switch con assegnazione delle porte, VLAN, sottoreti, PoE, "
               "copertura WLAN e tipi di cavo.",
               "Documentez les réseaux dans le style de JFNetworker : panneaux et commutateurs avec affectation des ports, VLAN, "
               "sous-réseaux, PoE, couverture WLAN et types de câble."),
            "network", 55, ["net_docs", "netsym", "netperi"], "net_docs", ["sample"], PAGE_A3,
            "Netzwerk-Dokumentation (SH-E13, JD34): A3 quer (US: Tabloid), Netzwerk-Dokumentation vorn, dazu Netzwerksymbole\n"
            "und Peripheriegeräte; ein Startdiagramm mit einem Patchfeld über einem Switch.",
            extra="\n[Style Connector]\nEndArrow = 0\nBeginArrow = 0\n"),
        "sample.starter": net_starter().render(),
    })


if __name__ == "__main__":
    main()

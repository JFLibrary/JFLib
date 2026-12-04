#!/usr/bin/env python3
# make_smart_home.py -- (JD34) writes the stencil stencils/smart_home (SH-E05 Smart Home und
# Gebäudeautomation) and its shared sections in stencils/sh_common.  Deterministic; run it after a
# change here and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_smart_home.py
#
# Vendor-neutral: KNX, Zigbee, Thread and Matter appear only as the names of the technologies (in
# names, lists and the shape data), no logos, no vendor's device.  The model:
#
# - Devices are symbols of the shared set (symbols/building/, raster 64 x 48 like the network symbols,
#   symbols/README.md): 24 x 18 mm with the name under the symbol and, in a second line, the physical
#   address (Prop.Address, a field), as a KNX plan writes it.  The tint says the role: sensors (inputs)
#   teal, actuators (outputs) ochre, system devices and gateways network blue.
# - Shape data of every device (sh_common/device.inc): address, medium (KNX TP, KNX RF, KNX IP,
#   Zigbee, Thread, WLAN, Ethernet, Bluetooth LE), room, function, manufacturer, product.
# - The topology: KNX areas and lines are containers (JD10, as the VLAN of the network documentation)
#   whose heading band shows the address (area 1, line 1.1) and the name from the shape data.
# - The bus line is a dynamic connector in the green of the KNX bus cable (a convention, fixed like
#   the cable colours of the network documentation); radio links are dashed, their protocol (Prop.
#   Protocol, context menu) sets the pattern.
# - A scene is a card: a band with number and name, the actions below as text.

import plans_common
from plans_common import Master, write_stencil, write_inc, LANGS, q, n
from make_net_docs import kw, L, rgb, prop5, five_user, area_master, sep, nested_if

plans_common.TAG = "JD34"
GEN = "make_smart_home.py"
FOLDER = "smart_home"

SENSOR, ACTUATOR, SYSTEM = "#3E8A86", "#A0703C", "#4F7396"
BUS = "#4C8C4A"
RADIO = "#3D8C84"

MEDIA = {"de": "KNX TP;KNX RF;KNX IP;Zigbee;Thread;WLAN;Ethernet;Bluetooth LE",
         "en": "KNX TP;KNX RF;KNX IP;Zigbee;Thread;Wi-Fi;Ethernet;Bluetooth LE",
         "es": "KNX TP;KNX RF;KNX IP;Zigbee;Thread;Wi-Fi;Ethernet;Bluetooth LE",
         "it": "KNX TP;KNX RF;KNX IP;Zigbee;Thread;Wi-Fi;Ethernet;Bluetooth LE",
         "fr": "KNX TP;KNX RF;KNX IP;Zigbee;Thread;Wi-Fi;Ethernet;Bluetooth LE"}


def device_inc():
    """sh_common/device.inc: the shape data and the address field of every device"""
    s = ("# Shape-Daten jedes Geräts der Gebäudeautomation (JD34, SH-E05) und das Feld der Adresse unter dem Namen.\n"
         "# Der Text des Masters ist „Name\\n{fld 0}“: Feldzeile 0 zeigt Prop.Address.\n")
    s += "[Shape]\nTxtHeight = 10 mm\nTxtHeight.us = 0.4 in\n\n"
    s += "[Field]\nRow  Value = Prop.Address; Format = \"@\"; Type = 0\n\n"
    s += "[Property]\n"
    s += prop5("Address", 0, kw("Adresse", "Address", "Dirección", "Indirizzo", "Adresse"),
               kw("Physikalische Adresse (KNX: Bereich.Linie.Teilnehmer, z. B. 1.1.5) oder Netzwerkadresse",
                  "Physical address (KNX: area.line.device, e.g. 1.1.5) or network address",
                  "Dirección física (KNX: área.línea.dispositivo, p. ej. 1.1.5) o dirección de red",
                  "Indirizzo fisico (KNX: area.linea.dispositivo, ad es. 1.1.5) o indirizzo di rete",
                  "Adresse physique (KNX : zone.ligne.appareil, p. ex. 1.1.5) ou adresse réseau"), value='""')
    s += prop5("Medium", 1, kw("Medium", "Medium", "Medio", "Mezzo", "Support"),
               kw("Über welches Medium das Gerät kommuniziert", "The medium the device communicates over",
                  "Medio por el que se comunica el dispositivo", "Mezzo con cui comunica il dispositivo",
                  "Support par lequel l'appareil communique"), fmt=MEDIA)
    s += prop5("Room", 0, kw("Raum", "Room", "Sala", "Stanza", "Pièce"),
               kw("Raum, in dem das Gerät sitzt", "Room the device is in", "Sala donde está el dispositivo", "Stanza del dispositivo",
                  "Pièce où se trouve l'appareil"), value='""')
    s += prop5("Function", 0, kw("Funktion", "Function", "Función", "Funzione", "Fonction"),
               kw("Was das Gerät schaltet, misst oder steuert", "What the device switches, measures or controls",
                  "Qué conmuta, mide o controla el dispositivo", "Cosa commuta, misura o controlla il dispositivo",
                  "Ce que l'appareil commute, mesure ou commande"), value='""')
    s += prop5("Manufacturer", 0, kw("Hersteller", "Manufacturer", "Fabricante", "Produttore", "Fabricant"),
               kw("Hersteller des Geräts", "Manufacturer of the device", "Fabricante del dispositivo", "Produttore del dispositivo",
                  "Fabricant de l'appareil"), value='""')
    s += prop5("Product", 0, kw("Produkt", "Product", "Producto", "Prodotto", "Produit"),
               kw("Typ oder Bestellnummer", "Type or order number", "Tipo o referencia", "Tipo o codice d'ordine",
                  "Type ou référence"), value='""')
    return s


def device(file, name_u, names, prompt, keywords, comment, medium, tint_role):
    """a device: a symbol of symbols/building/ with the name and the address under it"""
    m = Master(file, name_u, names, prompt, keywords, comment=comment + f"\nRolle: {tint_role}.",
               text={l: names[l] + "\\n{fld 0}" for l in LANGS}, svg=f"../../symbols/building/{file}.svg",
               include="../net_common/symbol.inc, ../sh_common/device.inc")
    m.raw("[Property]\n" + f"Medium: Value.de = {q(MEDIA['de'].split(';')[medium])}\n" +
          "".join(f"        Value.{l} = {q(MEDIA[l].split(';')[medium])}\n" for l in LANGS[1:]))
    return m


def devices():
    return [
        device("power_supply", "Bus power supply",
               kw("Spannungsversorgung", "Bus power supply", "Fuente de alimentación", "Alimentatore", "Alimentation"),
               kw("Spannungsversorgung einer Buslinie mit Drossel, Reiheneinbau.", "Power supply of a bus line with choke, DIN-rail mounted.",
                  "Fuente de alimentación de una línea de bus con bobina, para carril DIN.",
                  "Alimentatore di una linea bus con bobina, su guida DIN.", "Alimentation d'une ligne de bus avec self, sur rail DIN."),
               kw("Spannungsversorgung, Netzteil, Drossel, KNX, Bus, Reiheneinbau", "power supply, choke, KNX, bus, DIN rail",
                  "fuente de alimentación, bobina, KNX, bus", "alimentatore, bobina, KNX, bus", "alimentation, self, KNX, bus"),
               "Spannungsversorgung (SH-E05): Reiheneinbaugerät mit Wechsel- zu Gleichstrom und Drossel.", 0, "Systemgerät, Netzwerk-Blau"),
        device("line_coupler", "Line coupler",
               kw("Linienkoppler", "Line coupler", "Acoplador de línea", "Accoppiatore di linea", "Coupleur de ligne"),
               kw("Koppler zwischen Linie und Bereichslinie (oder Bereich und Hauptlinie), filtert Telegramme.",
                  "Coupler between a line and the area line (or an area and the backbone), filters telegrams.",
                  "Acoplador entre línea y línea de área, filtra telegramas.", "Accoppiatore tra linea e linea d'area, filtra i telegrammi.",
                  "Coupleur entre ligne et ligne de zone, filtre les télégrammes."),
               kw("Linienkoppler, Bereichskoppler, Koppler, Linienverstärker, KNX", "line coupler, area coupler, coupler, repeater, KNX",
                  "acoplador de línea, acoplador de área, KNX", "accoppiatore di linea, accoppiatore d'area, KNX",
                  "coupleur de ligne, coupleur de zone, KNX"),
               "Linienkoppler (SH-E05): Reiheneinbaugerät, zwei Busanschlüsse, Pfeile in beide Richtungen.", 0, "Systemgerät, Netzwerk-Blau"),
        device("bus_ip_router", "Bus/IP router",
               kw("IP-Router (Bus)", "Bus/IP router", "Router IP (bus)", "Router IP (bus)", "Routeur IP (bus)"),
               kw("Verbindet Buslinien über das IP-Netz (Router) oder einen Rechner mit dem Bus (Schnittstelle).",
                  "Joins bus lines over the IP network (router) or a computer to the bus (interface).",
                  "Une líneas de bus a través de la red IP o un ordenador con el bus.",
                  "Collega linee bus tramite la rete IP o un computer al bus.", "Relie des lignes de bus par le réseau IP ou un ordinateur au bus."),
               kw("IP-Router, IP-Schnittstelle, KNX IP, Gateway, Bus, Netzwerk", "IP router, IP interface, KNX IP, gateway, bus, network",
                  "router IP, interfaz IP, KNX IP, pasarela", "router IP, interfaccia IP, KNX IP, gateway", "routeur IP, interface IP, KNX IP, passerelle"),
               "IP-Router (SH-E05): Reiheneinbaugerät mit Netzwerkbuchse oben und Busanschluss unten.", 2, "Systemgerät, Netzwerk-Blau"),
        device("push_button", "Push-button sensor",
               kw("Taster", "Push-button sensor", "Pulsador", "Pulsante", "Bouton-poussoir"),
               kw("Taster mit zwei Wippen: schaltet, dimmt, fährt Jalousien oder ruft Szenen auf.",
                  "Push-button sensor with two rockers: switches, dims, moves blinds or calls scenes.",
                  "Pulsador con dos teclas: conmuta, regula, mueve persianas o llama escenas.",
                  "Pulsante a due bilancieri: commuta, regola, muove tapparelle o richiama scenari.",
                  "Bouton-poussoir à deux bascules : commute, varie, pilote les volets ou appelle des scènes."),
               kw("Taster, Tastsensor, Schalter, Wippe, Sensor, KNX", "push button, sensor, switch, rocker, KNX", "pulsador, sensor, interruptor, KNX",
                  "pulsante, sensore, interruttore, KNX", "bouton-poussoir, capteur, interrupteur, KNX"),
               "Taster (SH-E05): Wandplatte mit zwei Wippen.", 0, "Sensor, Petrol"),
        device("presence_detector", "Presence detector",
               kw("Präsenzmelder", "Presence detector", "Detector de presencia", "Rilevatore di presenza", "Détecteur de présence"),
               kw("Präsenz- oder Bewegungsmelder an der Decke: meldet Anwesenheit und Helligkeit.",
                  "Presence or motion detector on the ceiling: reports occupancy and brightness.",
                  "Detector de presencia o movimiento en el techo: informa de ocupación y luminosidad.",
                  "Rilevatore di presenza o movimento a soffitto: segnala presenza e luminosità.",
                  "Détecteur de présence ou de mouvement au plafond : signale l'occupation et la luminosité."),
               kw("Präsenzmelder, Bewegungsmelder, Anwesenheit, Sensor, Decke", "presence detector, motion detector, occupancy, sensor, ceiling",
                  "detector de presencia, movimiento, sensor", "rilevatore di presenza, movimento, sensore", "détecteur de présence, mouvement, capteur"),
               "Präsenzmelder (SH-E05): Deckenkuppel mit Linse und Erfassungsbereich.", 0, "Sensor, Petrol"),
        device("switch_actuator", "Switch actuator",
               kw("Schaltaktor", "Switch actuator", "Actuador de conmutación", "Attuatore di commutazione", "Actionneur de commutation"),
               kw("Schaltaktor im Verteiler: schaltet Verbraucher über Relais ein und aus.",
                  "Switch actuator in the distribution board: switches loads on and off through relays.",
                  "Actuador en el cuadro: conmuta cargas mediante relés.", "Attuatore nel quadro: commuta i carichi tramite relè.",
                  "Actionneur dans le tableau : commute les charges par relais."),
               kw("Schaltaktor, Aktor, Relais, Schalten, Reiheneinbau, KNX", "switch actuator, actuator, relay, switching, DIN rail, KNX",
                  "actuador, relé, conmutación, KNX", "attuatore, relè, commutazione, KNX", "actionneur, relais, commutation, KNX"),
               "Schaltaktor (SH-E05): Reiheneinbaugerät mit offenem Schaltkontakt.", 0, "Aktor, Ocker"),
        device("mesh_border_router", "Thread border router",
               kw("Thread-Border-Router", "Thread border router", "Router de borde Thread", "Border router Thread", "Routeur de bordure Thread"),
               kw("Verbindet ein Thread-Funknetz (Matter) mit dem IP-Netz.", "Joins a Thread radio mesh (Matter) to the IP network.",
                  "Une una red de malla Thread (Matter) con la red IP.", "Collega una rete mesh Thread (Matter) alla rete IP.",
                  "Relie un maillage radio Thread (Matter) au réseau IP."),
               kw("Thread, Border-Router, Matter, Mesh, Funk, Gateway", "Thread, border router, Matter, mesh, radio, gateway",
                  "Thread, router de borde, Matter, malla", "Thread, border router, Matter, mesh", "Thread, routeur de bordure, Matter, maillage"),
               "Thread-Border-Router (SH-E05): kleiner Hub unter einem Maschennetz.", 4, "Gateway, Netzwerk-Blau mit Funk-Petrol"),
        device("mesh_coordinator", "Zigbee coordinator",
               kw("Zigbee-Koordinator", "Zigbee coordinator", "Coordinador Zigbee", "Coordinatore Zigbee", "Coordinateur Zigbee"),
               kw("Koordinator eines Zigbee-Netzes: gründet das Netz und nimmt Geräte auf.",
                  "Coordinator of a Zigbee network: forms the network and admits devices.",
                  "Coordinador de una red Zigbee: crea la red y admite dispositivos.",
                  "Coordinatore di una rete Zigbee: crea la rete e ammette i dispositivi.",
                  "Coordinateur d'un réseau Zigbee : forme le réseau et admet les appareils."),
               kw("Zigbee, Koordinator, Gateway, Hub, Funk, Mesh", "Zigbee, coordinator, gateway, hub, radio, mesh",
                  "Zigbee, coordinador, pasarela, malla", "Zigbee, coordinatore, gateway, mesh", "Zigbee, coordinateur, passerelle, maillage"),
               "Zigbee-Koordinator (SH-E05): Hub mit Antenne im Stern seiner Geräte.", 3, "Gateway, Funk-Petrol"),
    ]


# ------------------------------------------------------------------------------- topology

def knx_area():
    props = prop5("Area", 2, kw("Bereich", "Area", "Área", "Area", "Zone"),
                  kw("Nummer des Bereichs (0 bis 15)", "Number of the area (0 to 15)", "Número del área (0 a 15)",
                     "Numero dell'area (da 0 a 15)", "Numéro de la zone (0 à 15)"), value="1", fmt='"0"')
    props += prop5("AreaName", 0, kw("Name", "Name", "Nombre", "Nome", "Nom"),
                   kw("Name des Bereichs, z. B. das Geschoss", "Name of the area, e.g. the floor", "Nombre del área, p. ej. la planta",
                      "Nome dell'area, ad es. il piano", "Nom de la zone, p. ex. l'étage"),
                   value=kw("Erdgeschoss", "Ground floor", "Planta baja", "Piano terra", "Rez-de-chaussée"))
    users = five_user("TWord", kw("Bereich", "Area", "Área", "Area", "Zone"), "das Wort vor der Nummer im Band")
    heading = f'Sheet.1!User.TWord&" "&FORMAT(Sheet.1!Prop.Area,"0")&{sep("AreaName")}'
    return area_master("knx_area", "Bus area",
                       kw("Bereich (KNX)", "Bus area", "Área (KNX)", "Area (KNX)", "Zone (KNX)"),
                       kw("Bereich einer KNX-Anlage: ein Container für seine Linien; das Band zeigt Nummer und Name.",
                          "Area of a KNX installation: a container for its lines; the band shows number and name.",
                          "Área de una instalación KNX: un contenedor para sus líneas; la banda muestra número y nombre.",
                          "Area di un impianto KNX: un contenitore per le sue linee; la fascia mostra numero e nome.",
                          "Zone d'une installation KNX : un conteneur pour ses lignes ; le bandeau montre numéro et nom."),
                       kw("Bereich, KNX, Topologie, Bereichslinie, Container", "area, KNX, topology, area line, container",
                          "área, KNX, topología, contenedor", "area, KNX, topologia, contenitore", "zone, KNX, topologie, conteneur"),
                       "Bereich (SH-E05): Container wie das VLAN der Netzwerk-Dokumentation; das Band zeigt „Bereich 1 · Name“.",
                       heading, props, cats="Building", extra_users=users, size=((180, 7), (110, 4.25)), color=1)


def knx_line():
    props = prop5("Area", 2, kw("Bereich", "Area", "Área", "Area", "Zone"),
                  kw("Nummer des Bereichs (0 bis 15)", "Number of the area (0 to 15)", "Número del área (0 a 15)",
                     "Numero dell'area (da 0 a 15)", "Numéro de la zone (0 à 15)"), value="1", fmt='"0"')
    props += prop5("Line", 2, kw("Linie", "Line", "Línea", "Linea", "Ligne"),
                   kw("Nummer der Linie im Bereich (0 bis 15)", "Number of the line in the area (0 to 15)", "Número de la línea (0 a 15)",
                      "Numero della linea (da 0 a 15)", "Numéro de la ligne (0 à 15)"), value="1", fmt='"0"')
    props += prop5("LineName", 0, kw("Name", "Name", "Nombre", "Nome", "Nom"),
                   kw("Name der Linie", "Name of the line", "Nombre de la línea", "Nome della linea", "Nom de la ligne"), value='""')
    users = five_user("TWord", kw("Linie", "Line", "Línea", "Linea", "Ligne"), "das Wort vor der Adresse im Band")
    heading = f'Sheet.1!User.TWord&" "&FORMAT(Sheet.1!Prop.Area,"0")&"."&FORMAT(Sheet.1!Prop.Line,"0")&{sep("LineName")}'
    return area_master("knx_line", "Bus line area",
                       kw("Linie (KNX)", "Bus line area", "Línea (KNX)", "Linea (KNX)", "Ligne (KNX)"),
                       kw("Linie einer KNX-Anlage: ein Container für ihre Geräte; das Band zeigt die Adresse (1.1) und den Namen.",
                          "Line of a KNX installation: a container for its devices; the band shows the address (1.1) and the name.",
                          "Línea de una instalación KNX: un contenedor para sus dispositivos; la banda muestra la dirección (1.1).",
                          "Linea di un impianto KNX: un contenitore per i dispositivi; la fascia mostra l'indirizzo (1.1).",
                          "Ligne d'une installation KNX : un conteneur pour ses appareils ; le bandeau montre l'adresse (1.1)."),
                       kw("Linie, KNX, Topologie, Buslinie, Container", "line, KNX, topology, bus line, container",
                          "línea, KNX, topología, contenedor", "linea, KNX, topologia, contenitore", "ligne, KNX, topologie, conteneur"),
                       "Linie (SH-E05): Container; das Band zeigt „Linie 1.1 · Name“.", heading, props, cats="Building",
                       extra_users=users, size=((140, 5.5), (60, 2.4)), color=3)


# ------------------------------------------------------------------------------- links

def link(file, name_u, names, prompt, keywords, comment, color, pattern_formula, weight, protocol=None):
    m = Master(file, name_u, names, prompt, keywords, comment=comment, style="Connector")
    m.cells(BeginX="0 mm", BeginY="0 mm", EndX=L(40, 1.5), EndY=L(20, 0.75), Width="GUARD(EndX-BeginX)", Height="GUARD(EndY-BeginY)",
            Angle="GUARD(0DA)", ObjType="2", GlueType="2", ShapeRouteStyle="0", ConLineRouteExt="1", ConFixedCode="0",
            NoAlignBox="TRUE", DynFeedback="2", QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100",
            QuickStyleFontMatrix="1", BeginArrow="0", EndArrow="0", LineColor=rgb(color), LinePattern=pattern_formula,
            LineWeight=weight, TxtWidth=L(24, 1), TxtHeight=L(5, 0.2), TxtPinX="Controls.TextPosition",
            TxtPinY="Controls.TextPosition.Y", TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5")
    if protocol:
        m.user([("K", "MAX(0,LOOKUP(Prop.Protocol,Prop.Protocol.Format))", None, "das Protokoll (Prop.Protocol)")])
        fmt, value = protocol
        m.raw("[Property]\n" + prop5("Protocol", 1, kw("Protokoll", "Protocol", "Protocolo", "Protocollo", "Protocole"),
                                     kw("Funkprotokoll; bestimmt das Linienmuster", "Radio protocol; sets the line pattern",
                                        "Protocolo de radio; fija el trazo", "Protocollo radio; determina il tratto",
                                        "Protocole radio ; fixe le trait"), value=value, fmt=fmt))
    m.geom(["RelMoveTo  X = 0; Y = 0\n", "RelLineTo  X = 0.5; Y = 0\n", "RelLineTo  X = 0.5; Y = 1\n", "RelLineTo  X = 1; Y = 1\n"], nofill=True)
    m.controls([{"name": "TextPosition", "x": "Width*0.5", "y": "Height*0.5",
                 "xcon": 'IF(OR(STRSAME(SHAPETEXT(TheText),""),HideText),5,0)', "ycon": "0",
                 "tip": kw("Text verschieben", "Move the text", "Mover el texto", "Sposta il testo", "Déplacer le texte")}])
    if protocol:
        items = protocol[0]["de"].split(";")
        acts = [{"name": "Protocol", "menu": kw("Protokoll", "Protocol", "Protocolo", "Protocollo", "Protocole")}]
        for i in range(len(items)):
            acts.append({"name": f"Protocol{i}", "action": f'SETF(GETREF(Prop.Protocol),"INDEX({i},Prop.Protocol.Format)")',
                         "checked": f"User.K={i}", "flyout": True, "menu": {l: protocol[0][l].split(";")[i] for l in LANGS}})
        m.actions(acts)
    return m


PROTOCOLS = kw("Thread;Zigbee;KNX RF;Bluetooth LE;WLAN", "Thread;Zigbee;KNX RF;Bluetooth LE;Wi-Fi", "Thread;Zigbee;KNX RF;Bluetooth LE;Wi-Fi",
               "Thread;Zigbee;KNX RF;Bluetooth LE;Wi-Fi", "Thread;Zigbee;KNX RF;Bluetooth LE;Wi-Fi")


def links():
    return [
        link("bus_line", "Bus line",
             kw("Busleitung", "Bus line", "Línea de bus", "Linea bus", "Ligne de bus"),
             kw("Busleitung (KNX TP) zwischen Geräten und Kopplern, grün wie das Buskabel.",
                "Bus line (KNX TP) between devices and couplers, green like the bus cable.",
                "Línea de bus (KNX TP) entre dispositivos y acopladores, verde como el cable.",
                "Linea bus (KNX TP) tra dispositivi e accoppiatori, verde come il cavo.",
                "Ligne de bus (KNX TP) entre appareils et coupleurs, verte comme le câble."),
             kw("Busleitung, KNX, TP, Buskabel, Verbindung", "bus line, KNX, TP, bus cable, connection", "línea de bus, KNX, cable",
                "linea bus, KNX, cavo", "ligne de bus, KNX, câble"),
             "Busleitung (SH-E05): dynamischer Verbinder in festem Grün (das Buskabel; eine Konvention wie die Kabelfarben der\n"
             "Netzwerk-Dokumentation).", BUS, "1", "1.75 pt"),
        link("radio_link", "Radio link",
             kw("Funkverbindung", "Radio link", "Enlace de radio", "Collegamento radio", "Liaison radio"),
             kw("Funkverbindung im Maschennetz; das Protokoll (Thread, Zigbee, KNX RF …) bestimmt das Muster.",
                "Radio link in the mesh; the protocol (Thread, Zigbee, KNX RF …) sets the pattern.",
                "Enlace de radio en la malla; el protocolo (Thread, Zigbee, KNX RF …) fija el trazo.",
                "Collegamento radio nella mesh; il protocollo (Thread, Zigbee, KNX RF …) determina il tratto.",
                "Liaison radio dans le maillage ; le protocole (Thread, Zigbee, KNX RF …) fixe le trait."),
             kw("Funk, Funkverbindung, Thread, Zigbee, Mesh, Matter", "radio, wireless link, Thread, Zigbee, mesh, Matter",
                "radio, enlace, Thread, Zigbee, malla", "radio, collegamento, Thread, Zigbee, mesh", "radio, liaison, Thread, Zigbee, maillage"),
             "Funkverbindung (SH-E05): dynamischer Verbinder im Funk-Petrol; Muster nach Prop.Protocol (Thread gestrichelt,\n"
             "Zigbee Strich-Punkt, KNX RF gepunktet, Bluetooth LE Strich-Punkt-Punkt, WLAN lang gestrichelt).", RADIO,
             nested_if(["2", "4", "3", "5", "9"], "2"), "1.25 pt", protocol=(PROTOCOLS, {l: "Thread" for l in LANGS})),
    ]


# ------------------------------------------------------------------------------- scenes

def scene():
    m = Master("scene", "Scene",
               kw("Szene", "Scene", "Escena", "Scenario", "Scène"),
               kw("Szene: Nummer und Name im Band, darunter die Aktionen als Text (eine je Zeile).",
                  "Scene: number and name in the band, the actions below as text (one per line).",
                  "Escena: número y nombre en la banda, debajo las acciones como texto (una por línea).",
                  "Scenario: numero e nome nella fascia, sotto le azioni come testo (una per riga).",
                  "Scène : numéro et nom dans le bandeau, les actions dessous en texte (une par ligne)."),
               kw("Szene, Lichtszene, Stimmung, Aktion, Automation", "scene, light scene, mood, action, automation",
                  "escena, ambiente, acción, automatización", "scenario, scena luci, azione, automazione", "scène, ambiance, action, automatisation"),
               comment="Szene (SH-E05): Gruppe; Karte (Normal) mit den Aktionen als Text, Teil Band in Variantenfarbe 3 mit\n"
                       "„Szene 3 · Name“ aus den Shape-Daten.",
               text=kw("Licht Wohnen 30 %\\nJalousien ab\\nTV-Steckdose ein", "Living room light 30 %\\nBlinds down\\nTV socket on",
                       "Luz salón 30 %\\nPersianas abajo\\nEnchufe TV encendido", "Luce soggiorno 30 %\\nTapparelle giù\\nPresa TV accesa",
                       "Lumière séjour 30 %\\nStores baissés\\nPrise TV allumée"))
    m.cells(Width=L(50, 2), Height=L(32, 1.25), DisplayMode="1", QuickStyleFillColor="102", QuickStyleLineColor="102",
            TxtPinX="Width*0.5", TxtPinY="(Height-User.B)*0.5", TxtWidth="Width", TxtHeight="Height-User.B",
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", VerticalAlign="0", LeftMargin="2 mm", TopMargin="1.5 mm")
    m.raw("[User]\nB: Value = 7 mm*User.S\n   Value.us = 0.28 in*User.S\nS: Value = ThePage!DrawingScale/ThePage!PageScale\n" + five_user("TWord", kw("Szene", "Scene", "Escena", "Scenario", "Scène"), "das Wort im Band"))
    props = prop5("SceneNo", 2, kw("Nummer", "Number", "Número", "Numero", "Numéro"),
                  kw("Nummer der Szene (1 bis 64)", "Number of the scene (1 to 64)", "Número de la escena (1 a 64)",
                     "Numero dello scenario (da 1 a 64)", "Numéro de la scène (1 à 64)"), value="1", fmt='"0"')
    props += prop5("SceneName", 0, kw("Name", "Name", "Nombre", "Nome", "Nom"),
                   kw("Name der Szene", "Name of the scene", "Nombre de la escena", "Nome dello scenario", "Nom de la scène"),
                   value=kw("Fernsehen", "Watching TV", "Ver la tele", "Guardare la TV", "Regarder la télé"))
    props += prop5("GroupAddress", 0, kw("Gruppenadresse", "Group address", "Dirección de grupo", "Indirizzo di gruppo", "Adresse de groupe"),
                   kw("Gruppenadresse, über die die Szene aufgerufen wird (z. B. 1/5/0)", "Group address that calls the scene (e.g. 1/5/0)",
                      "Dirección de grupo que llama la escena (p. ej. 1/5/0)", "Indirizzo di gruppo che richiama lo scenario (ad es. 1/5/0)",
                      "Adresse de groupe qui appelle la scène (p. ex. 1/5/0)"), value='""')
    m.raw("[Property]\n" + props)
    m.chars([{"Size": "7 pt"}])
    m.paras([{"HorzAlign": "0"}])
    from plans_common import rect
    m.geom(rect("0", "0", "Width", "Height"), comment="die Karte")
    m.connections([("Width*0.5", "0", 0, 1), ("Width", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("0", "Height*0.5", 1, 0)])
    heading = f'Sheet.1!User.TWord&" "&FORMAT(Sheet.1!Prop.SceneNo,"0")&{sep("SceneName")}'
    band = "".join(f"text.{l}: {{fld 0}}\n" for l in LANGS)
    band += ("\n[Shape]\nPinX = GUARD(Sheet.1!Width*0.5)\nPinY = GUARD(Sheet.1!Height-Sheet.1!User.B*0.5)\n"
             "Width = GUARD(Sheet.1!Width)\nHeight = GUARD(Sheet.1!User.B)\nLocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\n"
             "FillForegnd = THEMEGUARD(THEMEVAL(Sheet.1!QuickStyleFillColor))\nFillBkgnd = FillForegnd\nFillPattern = 1\nLinePattern = 0\n"
             "ShdwPattern = 0\nVerticalAlign = 1\nLeftMargin = 2 mm\nRightMargin = 2 mm\nTopMargin = 0 pt\nBottomMargin = 0 pt\n"
             '\n[Character]\nRow  Size = 7.5 pt; Style = 1; Color = THEMEGUARD(THEMEVAL("Light"))\n'
             "\n[Paragraph]\nRow  HorzAlign = 0\n"
             f"\n[Field]\nRow  Value = {heading}; Format = \"@\"; Type = 0\n"
             "\n[Geometry]\n" + "".join(rect("0", "0", "Width", "Height")))
    m.part("Band", band)
    return m


HEAD = {
    "stencil": "Smart Home and Building Automation",
    "file": "smart_home",
    "name": kw("Smart Home und Gebäudeautomation", "Smart Home and Building Automation", "Hogar inteligente y domótica",
               "Smart home e automazione degli edifici", "Maison connectée et domotique"),
    "category": "network",
    "quick": 6,
    "comment": "Smart Home und Gebäudeautomation (SH-E05, JD34): KNX-Topologie (Bereich, Linie, Koppler, Spannungsversorgung),\n"
               "Sensoren, Aktoren, Gateways für Thread/Matter und Zigbee, Bus- und Funkverbindungen, Szenen; herstellerneutral.\n"
               "Erzeugt von make_smart_home.py.",
}


def masters():
    d = devices()
    by = {x.file: x for x in d}
    order = ["push_button", "presence_detector", "switch_actuator", "power_supply", "line_coupler", "bus_ip_router",
             "mesh_border_router", "mesh_coordinator"]
    return [by[f] for f in order] + links() + [knx_area(), knx_line(), scene()]


if __name__ == "__main__":
    write_inc("sh_common", "device.inc", GEN, device_inc())
    write_stencil(FOLDER, GEN, HEAD, masters())

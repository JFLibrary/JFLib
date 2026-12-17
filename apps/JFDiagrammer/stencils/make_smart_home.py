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
#   teal, actuators (outputs) ochre, system devices and gateways network blue (their radio parts in
#   the radio teal of the symbol set).  DIN-rail modules share one body with terminals, wall units are
#   plates, ceiling units domes.
# - The name under the symbol is written in the font of the connector list (line style Connector,
#   QuickStyleType 3, font matrix 100, as the workflow symbols of JD27): dark on the page also in
#   designs that write white on shapes (Kontrast).
# - Shape data of every device (sh_common/device.inc): address, medium (KNX TP, KNX RF, KNX IP,
#   Zigbee, Thread, WLAN, Ethernet, Bluetooth LE; each master sets its usual one), room, function,
#   manufacturer, product.
# - The topology: KNX areas and lines are containers (JD10, as the VLAN of the network documentation)
#   whose heading band shows the address (area 1, line 1.1) and the name from the shape data.
# - The bus line is a dynamic connector in the green of the KNX bus cable (a convention, fixed like
#   the cable colours of the network documentation); radio links are dashed, their protocol (Prop.
#   Protocol, context menu) sets the pattern.
# - A scene is a card: a band with number and name, the actions below as text.
# - A group address is a small tag (paper size, 16 x 6 mm) to lay on a connection: its text is a field
#   "main/middle/sub" from the shape data (three-level addresses).

import plans_common
from plans_common import Master, write_stencil, write_inc, LANGS, q, n, rect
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
TP, RF, IP, ZIGBEE, THREAD, WLAN, ETHERNET, BLE = range(8)

# the roles (the comment of each master names its role and tint)
R_SENSOR = "Sensor, Petrol"
R_ACTUATOR = "Aktor, Ocker"
R_SYSTEM = "Systemgerät, Netzwerk-Blau"
R_GATEWAY = "Gateway, Netzwerk-Blau mit Funk-Petrol"


def device_inc():
    """sh_common/device.inc: the shape data and the address field of every device"""
    s = ("# Shape-Daten jedes Geräts der Gebäudeautomation (JD34, SH-E05) und das Feld der Adresse unter dem Namen.\n"
         "# Der Text des Masters ist „Name\\n{fld 0}“: Feldzeile 0 zeigt Prop.Address.  Der Text steht in der Schrift\n"
         "# der Verbinder-Liste (Linien-Formatvorlage Connector im Master, QuickStyleType 3, Schriftmatrix 100 wie die\n"
         "# Arbeitsfluss-Symbole, JD27): dunkel auf der Seite auch in Designs, die auf Shapes weiß schreiben (Kontrast).\n")
    s += ("# Die Gruppe nimmt die Linien-Formatvorlage Connector nur für ihren Text; BeginArrow und EndArrow 0 schreibt\n"
          "# der Master selbst (plans_common, bei Connector).\n")
    s += ("[Shape]\nTxtHeight = 10 mm\nTxtHeight.us = 0.4 in\nQuickStyleType = 3\nQuickStyleFontMatrix = 100\n"
          "QuickStyleFillMatrix = 100\nQuickStyleLineMatrix = 100\n\n")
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
               text={l: names[l] + "\\n{fld 0}" for l in LANGS}, line_style="Connector", svg=f"../../symbols/building/{file}.svg",
               include="../net_common/symbol.inc, ../sh_common/device.inc")
    m.raw("[Property]\n" + f"Medium: Value.de = {q(MEDIA['de'].split(';')[medium])}\n" +
          "".join(f"        Value.{l} = {q(MEDIA[l].split(';')[medium])}\n" for l in LANGS[1:]))
    return m


# ------------------------------------------------------------------------------- devices

def quick_devices():
    """the Schnell-Shapes (first in the stencil): push button, presence detector, switch and dimming actuator,
    power supply, line coupler"""
    return [
        device("push_button", "Push-button sensor",
               kw("Taster", "Push-button sensor", "Pulsador", "Pulsante", "Bouton-poussoir"),
               kw("Taster mit zwei Wippen: schaltet, dimmt, fährt Jalousien oder ruft Szenen auf.",
                  "Push-button sensor with two rockers: switches, dims, moves blinds or calls scenes.",
                  "Pulsador con dos teclas: conmuta, regula, mueve persianas o llama escenas.",
                  "Pulsante a due bilancieri: commuta, regola, muove tapparelle o richiama scenari.",
                  "Bouton-poussoir à deux bascules : commute, varie, pilote les volets ou appelle des scènes."),
               kw("Taster, Tastsensor, Schalter, Wippe, Sensor, KNX", "push button, sensor, switch, rocker, KNX",
                  "pulsador, sensor, interruptor, tecla, KNX", "pulsante, sensore, interruttore, bilanciere, KNX",
                  "bouton-poussoir, capteur, interrupteur, bascule, KNX"),
               "Taster (SH-E05): Wandplatte mit zwei Wippen.", TP, R_SENSOR),
        device("presence_detector", "Presence detector",
               kw("Präsenzmelder", "Presence detector", "Detector de presencia", "Rilevatore di presenza", "Détecteur de présence"),
               kw("Präsenz- oder Bewegungsmelder an der Decke: meldet Anwesenheit und Helligkeit.",
                  "Presence or motion detector on the ceiling: reports occupancy and brightness.",
                  "Detector de presencia o movimiento en el techo: informa de ocupación y luminosidad.",
                  "Rilevatore di presenza o movimento a soffitto: segnala presenza e luminosità.",
                  "Détecteur de présence ou de mouvement au plafond : signale l'occupation et la luminosité."),
               kw("Präsenzmelder, Bewegungsmelder, Anwesenheit, Sensor, Decke", "presence detector, motion detector, occupancy, sensor, ceiling",
                  "detector de presencia, movimiento, ocupación, sensor, techo",
                  "rilevatore di presenza, movimento, occupazione, sensore, soffitto",
                  "détecteur de présence, mouvement, occupation, capteur, plafond"),
               "Präsenzmelder (SH-E05): Deckenkuppel mit Linse und Erfassungsbereich.", TP, R_SENSOR),
        device("switch_actuator", "Switch actuator",
               kw("Schaltaktor", "Switch actuator", "Actuador de conmutación", "Attuatore di commutazione", "Actionneur de commutation"),
               kw("Schaltaktor im Verteiler: schaltet Verbraucher über Relais ein und aus.",
                  "Switch actuator in the distribution board: switches loads on and off through relays.",
                  "Actuador en el cuadro: conmuta cargas mediante relés.", "Attuatore nel quadro: commuta i carichi tramite relè.",
                  "Actionneur dans le tableau : commute les charges par relais."),
               kw("Schaltaktor, Aktor, Relais, Schalten, Reiheneinbau, KNX", "switch actuator, actuator, relay, switching, DIN rail, KNX",
                  "actuador, relé, conmutación, carril DIN, KNX", "attuatore, relè, commutazione, guida DIN, KNX",
                  "actionneur, relais, commutation, rail DIN, KNX"),
               "Schaltaktor (SH-E05): Reiheneinbaugerät mit offenem Schaltkontakt.", TP, R_ACTUATOR),
        device("dimmer_actuator", "Dimming actuator",
               kw("Dimmaktor", "Dimming actuator", "Actuador de regulación", "Attuatore dimmer", "Actionneur de variation"),
               kw("Dimmaktor im Verteiler: schaltet und dimmt Leuchten.",
                  "Dimming actuator in the distribution board: switches and dims luminaires.",
                  "Actuador de regulación en el cuadro: conmuta y regula luminarias.",
                  "Attuatore dimmer nel quadro: commuta e regola gli apparecchi di illuminazione.",
                  "Actionneur de variation dans le tableau : commute et fait varier les luminaires."),
               kw("Dimmaktor, Dimmer, Aktor, Licht, Helligkeit, Reiheneinbau, KNX",
                  "dimming actuator, dimmer, actuator, light, brightness, DIN rail, KNX",
                  "actuador de regulación, regulador, actuador, luz, carril DIN, KNX",
                  "attuatore dimmer, dimmer, attuatore, luce, guida DIN, KNX",
                  "actionneur de variation, variateur, actionneur, lumière, rail DIN, KNX"),
               "Dimmaktor (SH-E05): Reiheneinbaugerät mit Klemmen und einer ansteigenden Rampe (die Helligkeit).", TP, R_ACTUATOR),
        device("power_supply", "Bus power supply",
               kw("Spannungsversorgung", "Bus power supply", "Fuente de alimentación", "Alimentatore", "Alimentation"),
               kw("Spannungsversorgung einer Buslinie mit Drossel, Reiheneinbau.", "Power supply of a bus line with choke, DIN-rail mounted.",
                  "Fuente de alimentación de una línea de bus con bobina, para carril DIN.",
                  "Alimentatore di una linea bus con bobina, su guida DIN.", "Alimentation d'une ligne de bus avec self, sur rail DIN."),
               kw("Spannungsversorgung, Netzteil, Drossel, KNX, Bus, Reiheneinbau", "power supply, choke, KNX, bus, DIN rail",
                  "fuente de alimentación, bobina, KNX, bus, carril DIN", "alimentatore, bobina, KNX, bus, guida DIN",
                  "alimentation, self, KNX, bus, rail DIN"),
               "Spannungsversorgung (SH-E05): Reiheneinbaugerät mit Wechsel- zu Gleichstrom und Drossel.", TP, R_SYSTEM),
        device("line_coupler", "Line coupler",
               kw("Linienkoppler", "Line coupler", "Acoplador de línea", "Accoppiatore di linea", "Coupleur de ligne"),
               kw("Koppler zwischen Linie und Bereichslinie (oder Bereich und Hauptlinie), filtert Telegramme.",
                  "Coupler between a line and the area line (or an area and the backbone), filters telegrams.",
                  "Acoplador entre línea y línea de área, filtra telegramas.", "Accoppiatore tra linea e linea d'area, filtra i telegrammi.",
                  "Coupleur entre ligne et ligne de zone, filtre les télégrammes."),
               kw("Linienkoppler, Bereichskoppler, Koppler, Linienverstärker, KNX", "line coupler, area coupler, coupler, repeater, KNX",
                  "acoplador de línea, acoplador de área, repetidor, topología, KNX",
                  "accoppiatore di linea, accoppiatore d'area, ripetitore, topologia, KNX",
                  "coupleur de ligne, coupleur de zone, répéteur, topologie, KNX"),
               "Linienkoppler (SH-E05): Reiheneinbaugerät, zwei Busanschlüsse, Pfeile in beide Richtungen.", TP, R_SYSTEM),
    ]


def sensors():
    return [
        device("motion_detector", "Motion detector",
               kw("Bewegungsmelder", "Motion detector", "Detector de movimiento", "Rilevatore di movimento", "Détecteur de mouvement"),
               kw("Bewegungsmelder an der Wand: meldet Bewegung im Erfassungsbereich, oft auch die Helligkeit.",
                  "Motion detector on the wall: reports movement in its detection area, often the brightness too.",
                  "Detector de movimiento en la pared: informa del movimiento en su zona de detección, a menudo también de la luminosidad.",
                  "Rilevatore di movimento a parete: segnala il movimento nella sua area di rilevamento, spesso anche la luminosità.",
                  "Détecteur de mouvement mural : signale les mouvements dans sa zone de détection, souvent aussi la luminosité."),
               kw("Bewegungsmelder, PIR, Bewegung, Sensor, Wand, Außenbereich", "motion detector, PIR, motion, sensor, wall, outdoor",
                  "detector de movimiento, PIR, movimiento, sensor, pared", "rilevatore di movimento, PIR, movimento, sensore, parete",
                  "détecteur de mouvement, PIR, mouvement, capteur, mur"),
               "Bewegungsmelder (SH-E05): Wandgerät von der Seite mit Linse, der Erfassungsfächer reicht in den Raum.", TP, R_SENSOR),
        device("room_controller", "Room temperature controller",
               kw("Raumtemperaturregler", "Room temperature controller", "Termostato de ambiente", "Termostato ambiente",
                  "Thermostat d'ambiance"),
               kw("Raumtemperaturregler an der Wand: misst die Temperatur, zeigt sie an und stellt den Sollwert.",
                  "Room temperature controller on the wall: measures and shows the temperature and sets the set point.",
                  "Termostato de ambiente en la pared: mide y muestra la temperatura y fija la consigna.",
                  "Termostato ambiente a parete: misura e mostra la temperatura e imposta il valore nominale.",
                  "Thermostat d'ambiance mural : mesure et affiche la température et règle la consigne."),
               kw("Raumtemperaturregler, Thermostat, Temperatur, Sollwert, Heizung, Sensor",
                  "room temperature controller, thermostat, temperature, set point, heating, sensor",
                  "termostato, temperatura, consigna, calefacción, sensor", "termostato, temperatura, valore nominale, riscaldamento, sensore",
                  "thermostat, température, consigne, chauffage, capteur"),
               "Raumtemperaturregler (SH-E05): Wandgerät mit kleiner Anzeige (Thermometer und Stufen) und den Tasten Minus und Plus.",
               TP, R_SENSOR),
        device("window_contact", "Window contact",
               kw("Fensterkontakt", "Window contact", "Contacto de ventana", "Contatto finestra", "Contact de fenêtre"),
               kw("Magnetkontakt am Fensterrahmen: meldet, ob das Fenster offen oder geschlossen ist.",
                  "Magnetic contact on the window frame: reports whether the window is open or closed.",
                  "Contacto magnético en el marco de la ventana: indica si la ventana está abierta o cerrada.",
                  "Contatto magnetico sul telaio della finestra: segnala se la finestra è aperta o chiusa.",
                  "Contact magnétique sur le cadre de la fenêtre : signale si la fenêtre est ouverte ou fermée."),
               kw("Fensterkontakt, Magnetkontakt, Reedkontakt, Fenster, Öffnungsmelder, Sensor",
                  "window contact, magnetic contact, reed contact, window, opening sensor, sensor",
                  "contacto de ventana, contacto magnético, reed, ventana, sensor",
                  "contatto finestra, contatto magnetico, reed, finestra, sensore",
                  "contact de fenêtre, contact magnétique, reed, fenêtre, capteur"),
               "Fensterkontakt (SH-E05): Fenster mit Rahmen, Flügel, Glas und Bank; der Magnet am Flügel über dem Griff,\n"
               "der Kontakt daneben am Rahmen.", ZIGBEE, R_SENSOR),
        device("binary_input", "Binary input",
               kw("Binäreingang", "Binary input", "Entrada binaria", "Ingresso binario", "Entrée binaire"),
               kw("Binäreingang im Verteiler: liest potentialfreie Kontakte ein (Taster, Fensterkontakte, Meldungen).",
                  "Binary input in the distribution board: reads potential-free contacts (buttons, window contacts, signals).",
                  "Entrada binaria en el cuadro: lee contactos libres de potencial (pulsadores, contactos de ventana, avisos).",
                  "Ingresso binario nel quadro: legge contatti puliti (pulsanti, contatti finestra, segnalazioni).",
                  "Entrée binaire dans le tableau : lit des contacts secs (boutons, contacts de fenêtre, signaux)."),
               kw("Binäreingang, Eingang, potentialfrei, Kontakt, Reiheneinbau, KNX", "binary input, input, potential-free, contact, DIN rail, KNX",
                  "entrada binaria, entrada, contacto, carril DIN, KNX", "ingresso binario, ingresso, contatto, guida DIN, KNX",
                  "entrée binaire, entrée, contact sec, rail DIN, KNX"),
               "Binäreingang (SH-E05): Reiheneinbaugerät mit Eingangsklemmen oben, Busanschluss unten und einem Rechtecksignal.",
               TP, R_SENSOR),
        device("weather_station", "Weather station",
               kw("Wetterstation", "Weather station", "Estación meteorológica", "Stazione meteo", "Station météo"),
               kw("Wetterstation im Freien: misst Wind, Helligkeit, Regen und Temperatur für Jalousien und Markisen.",
                  "Outdoor weather station: measures wind, brightness, rain and temperature for blinds and awnings.",
                  "Estación meteorológica exterior: mide viento, luminosidad, lluvia y temperatura para persianas y toldos.",
                  "Stazione meteo da esterno: misura vento, luminosità, pioggia e temperatura per tapparelle e tende.",
                  "Station météo extérieure : mesure vent, luminosité, pluie et température pour stores et marquises."),
               kw("Wetterstation, Wind, Regen, Helligkeit, Temperatur, Außen, Sensor",
                  "weather station, wind, rain, brightness, temperature, outdoor, sensor",
                  "estación meteorológica, viento, lluvia, luminosidad, temperatura, sensor",
                  "stazione meteo, vento, pioggia, luminosità, temperatura, sensore",
                  "station météo, vent, pluie, luminosité, température, capteur"),
               "Wetterstation (SH-E05): Außengerät mit Schalenkreuz-Windmesser, Lichtsensor und Regensensor.", TP, R_SENSOR),
        device("smoke_alarm", "Smoke alarm",
               kw("Rauchwarnmelder", "Smoke alarm", "Detector de humo", "Rilevatore di fumo", "Détecteur de fumée"),
               kw("Rauchwarnmelder an der Decke: warnt bei Rauch und meldet den Alarm an die Anlage.",
                  "Smoke alarm on the ceiling: sounds at smoke and reports the alarm to the system.",
                  "Detector de humo en el techo: avisa en caso de humo y comunica la alarma a la instalación.",
                  "Rilevatore di fumo a soffitto: avvisa in caso di fumo e segnala l'allarme all'impianto.",
                  "Détecteur de fumée au plafond : avertit en cas de fumée et signale l'alarme à l'installation."),
               kw("Rauchwarnmelder, Rauchmelder, Brand, Alarm, Decke, Sicherheit", "smoke alarm, smoke detector, fire, alarm, ceiling, safety",
                  "detector de humo, humo, incendio, alarma, techo", "rilevatore di fumo, fumo, incendio, allarme, soffitto",
                  "détecteur de fumée, fumée, incendie, alarme, plafond"),
               "Rauchwarnmelder (SH-E05): flache Deckenkuppel mit Schlitzen der Rauchkammer und Prüftaste, darunter\n"
               "aufsteigender Rauch.", RF, R_SENSOR),
        device("leak_sensor", "Water leak sensor",
               kw("Wassermelder", "Water leak sensor", "Detector de fugas de agua", "Sensore di perdite d'acqua", "Détecteur de fuite d'eau"),
               kw("Wassermelder am Boden: meldet austretendes Wasser, z. B. unter der Waschmaschine oder an der Heizung.",
                  "Water leak sensor on the floor: reports leaking water, e.g. under the washing machine or at the heating.",
                  "Detector de fugas en el suelo: avisa de agua derramada, p. ej. bajo la lavadora o junto a la calefacción.",
                  "Sensore di perdite a pavimento: segnala l'acqua fuoriuscita, ad es. sotto la lavatrice o presso il riscaldamento.",
                  "Détecteur de fuite au sol : signale l'eau qui s'échappe, p. ex. sous le lave-linge ou près du chauffage."),
               kw("Wassermelder, Leckage, Wasser, Überflutung, Boden, Sensor", "water leak sensor, leak, water, flood, floor, sensor",
                  "detector de fugas, fuga, agua, inundación, suelo, sensor",
                  "sensore di perdite, perdita, acqua, allagamento, pavimento, sensore",
                  "détecteur de fuite, fuite, eau, inondation, sol, capteur"),
               "Wassermelder (SH-E05): flaches Gerät am Boden mit Fühlern in einer Pfütze, darüber ein Tropfen.", ZIGBEE, R_SENSOR),
        device("air_quality_sensor", "Air quality sensor",
               kw("Luftgütesensor", "Air quality sensor", "Sensor de calidad del aire", "Sensore di qualità dell'aria",
                  "Capteur de qualité de l'air"),
               kw("Luftgütesensor an der Wand: misst CO2 (oft auch Feuchte und Temperatur) für die Lüftung.",
                  "Air quality sensor on the wall: measures CO2 (often humidity and temperature too) for the ventilation.",
                  "Sensor de calidad del aire en la pared: mide el CO2 (a menudo también humedad y temperatura) para la ventilación.",
                  "Sensore di qualità dell'aria a parete: misura la CO2 (spesso anche umidità e temperatura) per la ventilazione.",
                  "Capteur de qualité de l'air mural : mesure le CO2 (souvent aussi l'humidité et la température) pour la ventilation."),
               kw("Luftgütesensor, CO2, Luftqualität, Lüftung, Feuchte, Sensor", "air quality sensor, CO2, air quality, ventilation, humidity, sensor",
                  "sensor de calidad del aire, CO2, calidad del aire, ventilación, humedad, sensor",
                  "sensore qualità dell'aria, CO2, qualità dell'aria, ventilazione, umidità, sensore",
                  "capteur de qualité de l'air, CO2, qualité de l'air, ventilation, humidité, capteur"),
               "Luftgütesensor (SH-E05): Wandgerät mit Lüftungsschlitzen und einem CO2-Molekül (O=C=O) als Zeichen.", TP, R_SENSOR),
    ]


def actuators():
    return [
        device("blind_actuator", "Blind actuator",
               kw("Jalousieaktor", "Blind actuator", "Actuador de persianas", "Attuatore per tapparelle", "Actionneur de stores"),
               kw("Jalousieaktor im Verteiler: fährt Jalousien, Rollläden und Markisen und stellt die Lamellen.",
                  "Blind actuator in the distribution board: moves blinds, shutters and awnings and sets the slats.",
                  "Actuador de persianas en el cuadro: mueve persianas, contraventanas y toldos y orienta las lamas.",
                  "Attuatore per tapparelle nel quadro: muove tapparelle, persiane e tende e orienta le lamelle.",
                  "Actionneur de stores dans le tableau : pilote stores, volets roulants et marquises et oriente les lamelles."),
               kw("Jalousieaktor, Rollladenaktor, Jalousie, Rollladen, Markise, Aktor, KNX",
                  "blind actuator, shutter actuator, blind, shutter, awning, actuator, KNX",
                  "actuador de persianas, persiana, toldo, lamas, actuador, KNX",
                  "attuatore per tapparelle, tapparella, tenda, lamelle, attuatore, KNX",
                  "actionneur de stores, store, volet roulant, marquise, actionneur, KNX"),
               "Jalousieaktor (SH-E05): Reiheneinbaugerät mit Klemmen, Lamellen und einem Pfeil auf und ab.", TP, R_ACTUATOR),
        device("heating_actuator", "Heating actuator",
               kw("Heizungsaktor", "Heating actuator", "Actuador de calefacción", "Attuatore di riscaldamento", "Actionneur de chauffage"),
               kw("Stellantrieb am Ventil eines Heizkörpers oder Heizkreises: öffnet und schließt es nach dem Regler.",
                  "Valve drive on the valve of a radiator or heating circuit: opens and closes it as the controller asks.",
                  "Accionamiento en la válvula de un radiador o circuito: la abre y la cierra según el regulador.",
                  "Attuatore sulla valvola di un radiatore o circuito: la apre e la chiude secondo il regolatore.",
                  "Moteur sur la vanne d'un radiateur ou d'un circuit : l'ouvre et la ferme selon le régulateur."),
               kw("Heizungsaktor, Stellantrieb, Ventil, Heizkörper, Heizung, Aktor", "heating actuator, valve drive, valve, radiator, heating, actuator",
                  "actuador de calefacción, accionamiento, válvula, radiador, calefacción",
                  "attuatore di riscaldamento, attuatore valvola, valvola, radiatore, riscaldamento",
                  "actionneur de chauffage, moteur de vanne, vanne, radiateur, chauffage"),
               "Heizungsaktor (SH-E05): Stellantrieb auf dem Ventil im Rohr, mit Hubanzeige im Schlitz; Wärmewellen daneben.",
               TP, R_ACTUATOR),
        device("smart_plug", "Smart plug",
               kw("Zwischenstecker", "Smart plug", "Enchufe inteligente", "Presa intelligente", "Prise connectée"),
               kw("Zwischenstecker für die Steckdose: schaltet das angesteckte Gerät und misst oft seinen Verbrauch.",
                  "Smart plug for the socket: switches the device plugged into it and often measures its consumption.",
                  "Enchufe inteligente para la toma: conmuta el aparato conectado y a menudo mide su consumo.",
                  "Presa intelligente per la presa a muro: commuta l'apparecchio collegato e spesso ne misura il consumo.",
                  "Prise connectée pour la prise murale : commute l'appareil branché et mesure souvent sa consommation."),
               kw("Zwischenstecker, Steckdose, Schaltsteckdose, Energiemessung, Matter, Aktor",
                  "smart plug, socket, switched outlet, energy metering, Matter, actuator",
                  "enchufe inteligente, toma, medición de energía, Matter, actuador",
                  "presa intelligente, presa, misura dell'energia, Matter, attuatore",
                  "prise connectée, prise, prise commandée, mesure d'énergie, Matter, actionneur"),
               "Zwischenstecker (SH-E05): Adapter in einer Wandsteckdose mit eigener Steckdose und beleuchteter Taste.", THREAD, R_ACTUATOR),
        device("luminaire", "Luminaire",
               kw("Leuchte", "Luminaire", "Luminaria", "Lampada", "Luminaire"),
               kw("Leuchte oder smarte Lampe: wird geschaltet, gedimmt oder in der Farbe gesteuert.",
                  "Luminaire or smart lamp: switched, dimmed or controlled in colour.",
                  "Luminaria o lámpara inteligente: se conmuta, se regula o se controla su color.",
                  "Lampada o lampadina intelligente: viene commutata, regolata o controllata nel colore.",
                  "Luminaire ou lampe connectée : commuté, varié ou piloté en couleur."),
               kw("Leuchte, Lampe, Licht, Glühlampe, Beleuchtung, Aktor", "luminaire, lamp, light, bulb, lighting, actuator",
                  "luminaria, lámpara, luz, bombilla, iluminación", "lampada, luce, lampadina, illuminazione, apparecchio",
                  "luminaire, lampe, lumière, ampoule, éclairage"),
               "Leuchte (SH-E05): Glühlampe mit Sockel und Strahlen (das allgemein verstandene Zeichen für Licht).", ZIGBEE, R_ACTUATOR),
        device("door_lock", "Smart lock",
               kw("Türschloss", "Smart lock", "Cerradura inteligente", "Serratura intelligente", "Serrure connectée"),
               kw("Elektronisches Türschloss: verriegelt und entriegelt die Tür und meldet ihren Zustand.",
                  "Electronic door lock: locks and unlocks the door and reports its state.",
                  "Cerradura electrónica: bloquea y desbloquea la puerta e informa de su estado.",
                  "Serratura elettronica: blocca e sblocca la porta e ne segnala lo stato.",
                  "Serrure électronique : verrouille et déverrouille la porte et signale son état."),
               kw("Türschloss, Schloss, Smart Lock, Tür, Zutritt, Sicherheit", "smart lock, door lock, lock, door, access, security",
                  "cerradura inteligente, cerradura, puerta, acceso, seguridad", "serratura intelligente, serratura, porta, accesso, sicurezza",
                  "serrure connectée, serrure, porte, accès, sécurité"),
               "Türschloss (SH-E05): Türschild mit Drücker, Schlüsselloch und Zustandsanzeige.", THREAD, R_ACTUATOR),
        device("siren", "Siren",
               kw("Sirene", "Siren", "Sirena", "Sirena", "Sirène"),
               kw("Sirene mit Blitzleuchte: warnt laut und sichtbar bei Einbruch, Rauch oder Wasser.",
                  "Siren with a flashing light: warns loud and visibly of intrusion, smoke or water.",
                  "Sirena con luz destellante: avisa de forma audible y visible de intrusión, humo o agua.",
                  "Sirena con lampeggiante: avvisa in modo udibile e visibile di intrusione, fumo o acqua.",
                  "Sirène avec flash : avertit de façon sonore et visible d'une intrusion, de fumée ou d'eau."),
               kw("Sirene, Alarm, Blitzleuchte, Warnung, Einbruch, Aktor", "siren, alarm, flashing light, warning, intrusion, actuator",
                  "sirena, alarma, luz destellante, aviso, intrusión", "sirena, allarme, lampeggiante, avviso, intrusione",
                  "sirène, alarme, flash, avertissement, intrusion"),
               "Sirene (SH-E05): Gehäuse mit Blitzleuchte oben, Lautsprechergitter und Schallwellen.", ZIGBEE, R_ACTUATOR),
    ]


def system_devices():
    return [
        device("bus_ip_router", "Bus/IP router",
               kw("IP-Router (Bus)", "Bus/IP router", "Router IP (bus)", "Router IP (bus)", "Routeur IP (bus)"),
               kw("Verbindet Buslinien über das IP-Netz (Router) oder einen Rechner mit dem Bus (Schnittstelle).",
                  "Joins bus lines over the IP network (router) or a computer to the bus (interface).",
                  "Une líneas de bus a través de la red IP o un ordenador con el bus.",
                  "Collega linee bus tramite la rete IP o un computer al bus.", "Relie des lignes de bus par le réseau IP ou un ordinateur au bus."),
               kw("IP-Router, IP-Schnittstelle, KNX IP, Gateway, Bus, Netzwerk", "IP router, IP interface, KNX IP, gateway, bus, network",
                  "router IP, interfaz IP, KNX IP, pasarela, red", "router IP, interfaccia IP, KNX IP, gateway, rete",
                  "routeur IP, interface IP, KNX IP, passerelle, réseau"),
               "IP-Router (SH-E05): Reiheneinbaugerät mit Netzwerkbuchse oben und Busanschluss unten.", IP, R_SYSTEM),
        device("logic_module", "Logic module",
               kw("Logikmodul", "Logic module", "Módulo lógico", "Modulo logico", "Module logique"),
               kw("Logikmodul: verknüpft Meldungen, Zeiten und Werte und löst daraus Aktionen aus.",
                  "Logic module: combines signals, times and values and triggers actions from them.",
                  "Módulo lógico: combina avisos, horarios y valores y desencadena acciones a partir de ellos.",
                  "Modulo logico: combina segnalazioni, orari e valori e ne fa scattare azioni.",
                  "Module logique : combine signaux, horaires et valeurs et en déclenche des actions."),
               kw("Logikmodul, Logik, Verknüpfung, Zeitschaltuhr, Automation, KNX", "logic module, logic, gate, timer, automation, KNX",
                  "módulo lógico, lógica, puerta lógica, temporizador, automatización, KNX",
                  "modulo logico, logica, porta logica, timer, automazione, KNX",
                  "module logique, logique, porte logique, minuterie, automatisation, KNX"),
               "Logikmodul (SH-E05): Reiheneinbaugerät mit Busanschluss und einem UND-Gatter.", TP, R_SYSTEM),
        device("touch_panel", "Touch panel",
               kw("Visualisierung", "Touch panel", "Panel táctil", "Pannello touch", "Écran tactile"),
               kw("Bediengerät mit Touchscreen an der Wand: zeigt Räume, Werte und Szenen und bedient sie.",
                  "Wall touch panel: shows rooms, values and scenes and operates them.",
                  "Panel táctil de pared: muestra estancias, valores y escenas y permite manejarlos.",
                  "Pannello touch a parete: mostra stanze, valori e scenari e permette di comandarli.",
                  "Écran tactile mural : affiche pièces, valeurs et scènes et permet de les commander."),
               kw("Visualisierung, Touchpanel, Bildschirm, Bedienung, Display, Wand", "touch panel, visualisation, display, screen, control, wall",
                  "panel táctil, visualización, pantalla, mando, pared", "pannello touch, visualizzazione, display, schermo, comando",
                  "écran tactile, visualisation, écran, commande, mur"),
               "Visualisierung (SH-E05): Wanddisplay mit den Kacheln einer Bedienoberfläche.", IP, R_SYSTEM),
        device("smart_home_hub", "Smart home hub",
               kw("Smart-Home-Zentrale", "Smart home hub", "Centralita domótica", "Centrale domotica", "Box domotique"),
               kw("Smart-Home-Zentrale: verbindet die Geräte der Funk- und Bussysteme und führt Automationen und die App aus.",
                  "Smart home hub: joins the devices of the radio and bus systems and runs automations and the app.",
                  "Centralita domótica: une los dispositivos de radio y de bus y ejecuta automatizaciones y la app.",
                  "Centrale domotica: collega i dispositivi radio e bus ed esegue automazioni e l'app.",
                  "Box domotique : relie les appareils radio et bus et exécute les automatisations et l'appli."),
               kw("Smart-Home-Zentrale, Hub, Zentrale, Gateway, Automation, Smart Home", "smart home hub, hub, controller, gateway, automation, smart home",
                  "centralita domótica, hub, controlador, pasarela, automatización",
                  "centrale domotica, hub, controllore, gateway, automazione",
                  "box domotique, hub, contrôleur, passerelle, automatisation"),
               "Smart-Home-Zentrale (SH-E05): Gerät mit einem Haus als Zeichen, Funkwellen darüber.", ETHERNET, R_GATEWAY),
        device("matter_bridge", "Matter bridge",
               kw("Matter-Bridge", "Matter bridge", "Puente Matter", "Bridge Matter", "Pont Matter"),
               kw("Matter-Bridge: macht Geräte anderer Netze (Zigbee, KNX, eigener Funk) in einem Matter-Netz bedienbar.",
                  "Matter bridge: makes devices of other networks (Zigbee, KNX, proprietary radio) usable in a Matter network.",
                  "Puente Matter: hace utilizables en una red Matter dispositivos de otras redes (Zigbee, KNX, radio propia).",
                  "Bridge Matter: rende utilizzabili in una rete Matter i dispositivi di altre reti (Zigbee, KNX, radio proprietaria).",
                  "Pont Matter : rend utilisables dans un réseau Matter les appareils d'autres réseaux (Zigbee, KNX, radio propriétaire)."),
               kw("Matter, Bridge, Brücke, Gateway, Zigbee, Netzwerk", "Matter, bridge, gateway, Zigbee, network, interoperability",
                  "Matter, puente, pasarela, Zigbee, red", "Matter, bridge, ponte, gateway, Zigbee, rete",
                  "Matter, pont, passerelle, Zigbee, réseau"),
               "Matter-Bridge (SH-E05): kleines Gerät unter einer Brücke (eigenes Zeichen, kein Logo).", ETHERNET, R_SYSTEM),
        device("mesh_border_router", "Thread border router",
               kw("Thread-Border-Router", "Thread border router", "Router de borde Thread", "Border router Thread", "Routeur de bordure Thread"),
               kw("Verbindet ein Thread-Funknetz (Matter) mit dem IP-Netz.", "Joins a Thread radio mesh (Matter) to the IP network.",
                  "Une una red de malla Thread (Matter) con la red IP.", "Collega una rete mesh Thread (Matter) alla rete IP.",
                  "Relie un maillage radio Thread (Matter) au réseau IP."),
               kw("Thread, Border-Router, Matter, Mesh, Funk, Gateway", "Thread, border router, Matter, mesh, radio, gateway",
                  "Thread, router de borde, Matter, malla, pasarela", "Thread, border router, Matter, mesh, gateway",
                  "Thread, routeur de bordure, Matter, maillage, passerelle"),
               "Thread-Border-Router (SH-E05): kleiner Hub unter einem Maschennetz.", THREAD, R_GATEWAY),
        device("mesh_coordinator", "Zigbee coordinator",
               kw("Zigbee-Koordinator", "Zigbee coordinator", "Coordinador Zigbee", "Coordinatore Zigbee", "Coordinateur Zigbee"),
               kw("Koordinator eines Zigbee-Netzes: gründet das Netz und nimmt Geräte auf.",
                  "Coordinator of a Zigbee network: forms the network and admits devices.",
                  "Coordinador de una red Zigbee: crea la red y admite dispositivos.",
                  "Coordinatore di una rete Zigbee: crea la rete e ammette i dispositivi.",
                  "Coordinateur d'un réseau Zigbee : forme le réseau et admet les appareils."),
               kw("Zigbee, Koordinator, Gateway, Hub, Funk, Mesh", "Zigbee, coordinator, gateway, hub, radio, mesh",
                  "Zigbee, coordinador, pasarela, radio, malla", "Zigbee, coordinatore, gateway, radio, mesh",
                  "Zigbee, coordinateur, passerelle, radio, maillage"),
               "Zigbee-Koordinator (SH-E05): Hub mit Antenne im Stern seiner Geräte.", ZIGBEE, "Gateway, Funk-Petrol"),
        device("mesh_repeater", "Mesh repeater",
               kw("Funk-Repeater", "Mesh repeater", "Repetidor de malla", "Ripetitore mesh", "Répéteur radio"),
               kw("Funk-Repeater für die Steckdose: ein Router eines Zigbee- oder Thread-Netzes, der die Reichweite vergrößert.",
                  "Plug-in mesh repeater: a router of a Zigbee or Thread mesh that extends its range.",
                  "Repetidor de enchufe: un router de una malla Zigbee o Thread que amplía su alcance.",
                  "Ripetitore a spina: un router di una rete mesh Zigbee o Thread che ne estende la portata.",
                  "Répéteur à brancher : un routeur d'un maillage Zigbee ou Thread qui en étend la portée."),
               kw("Funk-Repeater, Repeater, Router, Mesh, Zigbee, Thread, Reichweite", "mesh repeater, repeater, router, mesh, Zigbee, Thread, range",
                  "repetidor, router, malla, Zigbee, Thread, alcance", "ripetitore, router, mesh, Zigbee, Thread, portata",
                  "répéteur, routeur, maillage, Zigbee, Thread, portée"),
               "Funk-Repeater (SH-E05): Steckergerät mit Funkwellen nach beiden Seiten.", ZIGBEE, R_GATEWAY),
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
                          "área, KNX, topología, línea de área, contenedor", "area, KNX, topologia, linea d'area, contenitore",
                          "zone, KNX, topologie, ligne de zone, conteneur"),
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
                          "línea, KNX, topología, línea de bus, contenedor", "linea, KNX, topologia, linea bus, contenitore",
                          "ligne, KNX, topologie, ligne de bus, conteneur"),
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
             kw("Busleitung, KNX, TP, Buskabel, Verbindung", "bus line, KNX, TP, bus cable, connection", "línea de bus, KNX, TP, cable, conexión",
                "linea bus, KNX, TP, cavo, collegamento", "ligne de bus, KNX, TP, câble, liaison"),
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
                  "escena, escena de luz, ambiente, acción, automatización", "scenario, scena luci, atmosfera, azione, automazione",
                  "scène, scène lumineuse, ambiance, action, automatisation"),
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


# ------------------------------------------------------------------------------- group addresses

def group_address():
    """a small tag (paper size) with the three-level group address main/middle/sub as a field"""
    m = Master("group_address", "Group address",
               kw("Gruppenadresse", "Group address", "Dirección de grupo", "Indirizzo di gruppo", "Adresse de groupe"),
               kw("Gruppenadresse als kleines Schild auf einer Verbindung; Haupt-, Mittel- und Untergruppe stehen in den Shape-Daten.",
                  "Group address as a small tag on a connection; main, middle and sub group are in the shape data.",
                  "Dirección de grupo como pequeña etiqueta sobre una conexión; grupo principal, intermedio y subgrupo en los datos.",
                  "Indirizzo di gruppo come piccola etichetta su un collegamento; gruppo principale, intermedio e sottogruppo nei dati.",
                  "Adresse de groupe en petite étiquette sur une liaison ; groupe principal, intermédiaire et sous-groupe dans les données."),
               kw("Gruppenadresse, KNX, Adresse, Schild, Hauptgruppe, Funktion", "group address, KNX, address, tag, main group, function",
                  "dirección de grupo, KNX, dirección, etiqueta, grupo principal",
                  "indirizzo di gruppo, KNX, indirizzo, etichetta, gruppo principale",
                  "adresse de groupe, KNX, adresse, étiquette, groupe principal"),
               comment="Gruppenadresse (SH-E05): Schild in Papiergröße (16 x 6 mm, Normal) zum Auflegen auf eine Verbindung; der Text\n"
                       "ist ein Feld „Haupt/Mittel/Unter“ aus den Shape-Daten (dreistufig), die Zahlen mit FORMAT(…,\"0\").  Kein\n"
                       "ShapeSplit: das Schild teilt den Verbinder nicht, auf den es gelegt wird.",
               text={l: "{fld 0}" for l in LANGS})
    m.cells(Width=L(16, 0.625), Height=L(6, 0.25), LeftMargin="0.5 mm", RightMargin="0.5 mm", TopMargin="0 pt", BottomMargin="0 pt",
            VerticalAlign="1")
    props = prop5("Main", 2, kw("Hauptgruppe", "Main group", "Grupo principal", "Gruppo principale", "Groupe principal"),
                  kw("Hauptgruppe (0 bis 31), meist das Gewerk, z. B. Licht", "Main group (0 to 31), usually the trade, e.g. lighting",
                     "Grupo principal (0 a 31), normalmente el oficio, p. ej. iluminación",
                     "Gruppo principale (da 0 a 31), di solito l'impianto, ad es. luci",
                     "Groupe principal (0 à 31), en général le lot, p. ex. éclairage"), value="1", fmt='"0"')
    props += prop5("Middle", 2, kw("Mittelgruppe", "Middle group", "Grupo intermedio", "Gruppo intermedio", "Groupe intermédiaire"),
                   kw("Mittelgruppe (0 bis 7), z. B. das Geschoss oder die Funktion", "Middle group (0 to 7), e.g. the floor or the function",
                      "Grupo intermedio (0 a 7), p. ej. la planta o la función", "Gruppo intermedio (da 0 a 7), ad es. il piano o la funzione",
                      "Groupe intermédiaire (0 à 7), p. ex. l'étage ou la fonction"), value="0", fmt='"0"')
    props += prop5("Sub", 2, kw("Untergruppe", "Sub group", "Subgrupo", "Sottogruppo", "Sous-groupe"),
                   kw("Untergruppe (0 bis 255), die einzelne Funktion", "Sub group (0 to 255), the single function",
                      "Subgrupo (0 a 255), la función individual", "Sottogruppo (da 0 a 255), la singola funzione",
                      "Sous-groupe (0 à 255), la fonction individuelle"), value="1", fmt='"0"')
    props += prop5("GroupName", 0, kw("Bezeichnung", "Name", "Nombre", "Nome", "Nom"),
                   kw("Was die Gruppenadresse schaltet oder meldet, z. B. Licht Wohnen schalten",
                      "What the group address switches or reports, e.g. switch living room light",
                      "Qué conmuta o informa la dirección de grupo, p. ej. conmutar luz salón",
                      "Cosa commuta o segnala l'indirizzo di gruppo, ad es. commutare luce soggiorno",
                      "Ce que l'adresse de groupe commute ou signale, p. ex. commuter lumière séjour"), value='""')
    m.raw("[Property]\n" + props)
    m.fields([{"value": 'FORMAT(Prop.Main,"0")&"/"&FORMAT(Prop.Middle,"0")&"/"&FORMAT(Prop.Sub,"0")', "format": '"@"', "type": 0}])
    m.chars([{"Size": "7 pt"}])
    m.paras([{"HorzAlign": "1"}])
    m.geom(rect("0", "0", "Width", "Height"), comment="das Schild")
    m.connections([("Width*0.5", "0", 0, 1), ("Width", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("0", "Height*0.5", 1, 0)])
    return m


HEAD = {
    "stencil": "Smart Home and Building Automation",
    "file": "smart_home",
    "name": kw("Smart Home und Gebäudeautomation", "Smart Home and Building Automation", "Hogar inteligente y domótica",
               "Smart home e automazione degli edifici", "Maison connectée et domotique"),
    "category": "network",
    "quick": 6,
    "comment": "Smart Home und Gebäudeautomation (SH-E05, JD34): KNX-Topologie (Bereich, Linie, Koppler, Spannungsversorgung),\n"
               "Sensoren, Aktoren, Systemgeräte und Gateways für KNX, Thread/Matter und Zigbee, Bus- und Funkverbindungen,\n"
               "Szenen und Gruppenadressen; herstellerneutral.  Erzeugt von make_smart_home.py.",
}


def masters():
    """the order of the stencil: the six quick shapes, sensors, actuators, system devices and gateways,
    links, topology, scene, group address"""
    return quick_devices() + sensors() + actuators() + system_devices() + links() + [knx_area(), knx_line(), scene(), group_address()]


if __name__ == "__main__":
    write_inc("sh_common", "device.inc", GEN, device_inc())
    write_stencil(FOLDER, GEN, HEAD, masters())

#!/usr/bin/env python3
# fu_media.py -- (JD46) vending machines, water dispenser and media devices of SH-182 Haushaltsgeräte (also in
# SH-173 Bürozubehör) in top view, real size; written by make_furnishing.py.  Own drawings in the look of the
# P2 furniture (fu_common.py).

from fu_common import Piece, fronts
from make_furniture import kw


# ------------------------------------------------------------------------------- vending machines

def water_dispenser():
    m = Piece("water_dispenser", "Water dispenser",
              kw("Wasserspender", "Water dispenser", "Dispensador de agua", "Erogatore d'acqua", "Fontaine à eau"),
              kw("Wasserspender mit aufgesetzter Flasche in Draufsicht, maßstäblich: Gehäuse, darin die Flasche; die Größe steht in den Shape-Daten.",
                 "Water dispenser with its bottle on top in top view, to scale: housing, the bottle in it; the size is in the shape data.",
                 "Dispensador de agua con la garrafa encima en planta, a escala: carcasa y en ella la garrafa; el tamaño está en los datos de la forma.",
                 "Erogatore d'acqua con la bottiglia sopra in pianta, in scala: corpo e al centro la bottiglia; le dimensioni sono nei dati della forma.",
                 "Fontaine à eau avec sa bonbonne vue de dessus, à l'échelle : boîtier et dedans la bonbonne ; la taille est dans les données de la forme."),
              kw("Wasserspender, Trinkwasserspender, Wasserflasche, Büro, Küche, Gerät",
                 "water dispenser, water cooler, water bottle, office, kitchen, appliance",
                 "dispensador de agua, fuente de agua, garrafa, oficina, cocina",
                 "erogatore d'acqua, distributore d'acqua, boccione, ufficio, cucina",
                 "fontaine à eau, distributeur d'eau, bonbonne, bureau, cuisine"),
              "Wasserspender (SH-182): Gehäuse mit rundem Loch, darin die Flasche als Scheibe, eine Fuge.", 330, 330)
    m.area(m.rect(0, 0, 330, 330) + m.ell(165, 165, 115, 115, j=-1), comment="Gehäuse")
    m.area(m.ell(165, 165, 115, 115), comment="Flasche")
    return m


def snack_machine():
    m = Piece("snack_machine", "Snack vending machine",
              kw("Snackautomat", "Snack vending machine", "Máquina expendedora de snacks", "Distributore di snack", "Distributeur de snacks"),
              kw("Snackautomat in Draufsicht, maßstäblich: Gehäuse, vorn die Glasfront und rechts das Bedienfeld, die Aufschrift als Text; die Größe steht in den Shape-Daten.",
                 "Snack vending machine in top view, to scale: housing, the glass front and on the right the control panel, the label as text; the size is in the shape data.",
                 "Máquina expendedora de snacks en planta, a escala: carcasa, delante el frontal de cristal y a la derecha el panel, la inscripción como texto; el tamaño está en los datos de la forma.",
                 "Distributore di snack in pianta, in scala: corpo, davanti il fronte in vetro e a destra la pulsantiera, la scritta come testo; le dimensioni sono nei dati della forma.",
                 "Distributeur de snacks vu de dessus, à l'échelle : boîtier, devant la vitrine et à droite le panneau de commande, l'inscription en texte ; la taille est dans les données de la forme."),
              kw("Lebensmittelautomat, Snackautomat, Verkaufsautomat, Automat, Pausenraum, Büro",
                 "snack machine, vending machine, food vending machine, snacks, break room, office",
                 "máquina expendedora, snacks, vending, comida, sala de descanso, oficina",
                 "distributore automatico, snack, vending, merendine, area relax, ufficio",
                 "distributeur automatique, snacks, friandises, vending, salle de pause, bureau"),
              "Snackautomat (SH-182, Visio: „Lebensmittelautomat“): Gehäuse, vorn links die Glasfront (Rahmen mit dem Glas\n"
              "als Loch), rechts das Bedienfeld, je eine Fuge; Aufschrift Snacks/Snacks/Snacks/Snack/Snacks als Text, weil\n"
              "der Getränkeautomat von oben sonst gleich aussieht.", 900, 800,
              text=kw("Snacks", "Snacks", "Snacks", "Snack", "Snacks"))
    m.box(0, (120, .5), 900, 800, comment="Gehäuse")
    m.area(m.rect(0, 0, (620, -.5), (120, -.5)) + m.rect(50, 35, 570, 65), comment="Glasfront")
    m.box((620, .5), 0, 900, (120, -.5), comment="Bedienfeld")
    return m


def vending_machine():
    m = Piece("vending_machine", "Beverage vending machine",
              kw("Getränkeautomat", "Drinks vending machine", "Máquina expendedora de bebidas", "Distributore di bevande",
                 "Distributeur de boissons"),
              kw("Getränkeautomat in Draufsicht, maßstäblich: Gehäuse, vorn die Tür mit Bedienfeld und Ausgabefach, die Aufschrift als Text; die Größe steht in den Shape-Daten.",
                 "Drinks vending machine in top view, to scale: housing, the door with the control panel and the delivery slot in front, the label as text; the size is in the shape data.",
                 "Máquina expendedora de bebidas en planta, a escala: carcasa, delante la puerta con el panel y la bandeja de salida, la inscripción como texto; el tamaño está en los datos de la forma.",
                 "Distributore di bevande in pianta, in scala: corpo, davanti lo sportello con la pulsantiera e il vano di prelievo, la scritta come testo; le dimensioni sono nei dati della forma.",
                 "Distributeur de boissons vu de dessus, à l'échelle : boîtier, devant la porte avec le panneau de commande et le bac de distribution, l'inscription en texte ; la taille est dans les données de la forme."),
              kw("Verkaufsautomat, Getränkeautomat, Automat, Getränke, Pausenraum, Büro",
                 "vending machine, drinks machine, beverage machine, drinks, break room, office",
                 "máquina expendedora, bebidas, refrescos, vending, sala de descanso, oficina",
                 "distributore automatico, bevande, bibite, vending, area relax, ufficio",
                 "distributeur automatique, boissons, canettes, vending, salle de pause, bureau"),
              "Getränkeautomat (SH-182, Visio: „Verkaufsautomat“; Deutung: Getränke, neben dem Lebensmittelautomaten): Gehäuse,\n"
              "vorn die durchgehende Tür mit dem Ausgabefach und dem Bedienfeld als Löchern, eine Fuge; Aufschrift\n"
              "Getränke/Drinks/Bebidas/Bevande/Boissons als Text, weil der Snackautomat von oben sonst gleich aussieht.", 900, 800,
              text=kw("Getränke", "Drinks", "Bebidas", "Bevande", "Boissons"))
    m.box(0, (120, .5), 900, 800, comment="Gehäuse")
    m.area(m.rect(0, 0, 900, (120, -.5)) + m.rect(150, 30, 450, 70) + m.rect(640, 30, 820, 70), comment="Tür mit Ausgabefach und Bedienfeld")
    return m


# ------------------------------------------------------------------------------- media

def game_console():
    # a controller, 160 x 110 mm: the body at the back, the two grips towards the player
    pad = [(25, 110), (135, 110), (160, 80), (160, 15), (148, 0), (120, 0), (108, 45), (52, 45), (40, 0), (12, 0), (0, 15), (0, 80)]
    m = Piece("game_console", "Game console",
              kw("Spielkonsole", "Game console", "Videoconsola", "Console per videogiochi", "Console de jeux"),
              kw("Spielkonsole mit zwei Controllern davor in Draufsicht, maßstäblich.",
                 "Game console with two controllers in front of it in top view, to scale.",
                 "Videoconsola con dos mandos delante en planta, a escala.",
                 "Console per videogiochi con due controller davanti in pianta, in scala.",
                 "Console de jeux avec deux manettes devant vue de dessus, à l'échelle."),
              kw("Videospiel, Spielkonsole, Konsole, Controller, Gamepad, Wohnzimmer",
                 "video game, game console, console, controller, gamepad, living room",
                 "videojuego, videoconsola, consola, mando, salón", "videogioco, console, controller, gamepad, soggiorno",
                 "jeu vidéo, console de jeux, console, manette, salon"),
              "Spielkonsole (SH-182, Visio: „Videospiel“; Deutung: Konsole mit Controllern): hinten die Konsole (Gehäuse und\n"
              "Blende, eine Fuge), davor zwei Controller mit den Griffen nach vorn, frei liegend.", 360, 350, size=None, cap=0.04)
    m.box(30, (170, .5), 330, 350, comment="Konsole")
    m.box(30, 140, 330, (170, -.5), comment="Blende")
    for i, x0 in enumerate((10, 190)):
        m.area(m.poly([(x0 + x, y) for x, y in pad]), comment="Controller" if i == 0 else None)
    return m


def media_player():
    m = Piece("media_player", "Media player",
              kw("Mediaplayer", "Media player", "Reproductor multimedia", "Lettore multimediale", "Lecteur multimédia"),
              kw("Flaches Wiedergabegerät (Receiver, Blu-ray-Player) in Draufsicht, maßstäblich: Gehäuse, vorn die Blende mit Anzeige und dem Drehknopf; die Größe steht in den Shape-Daten.",
                 "Flat playback device (receiver, Blu-ray player) in top view, to scale: housing, the front panel with display and the knob in front; the size is in the shape data.",
                 "Aparato de reproducción plano (receptor, reproductor Blu-ray) en planta, a escala: carcasa, delante el frontal con pantalla y el mando giratorio; el tamaño está en los datos de la forma.",
                 "Apparecchio di riproduzione piatto (ricevitore, lettore Blu-ray) in pianta, in scala: corpo, davanti il frontale con display e la manopola; le dimensioni sono nei dati della forma.",
                 "Appareil de lecture plat (ampli-tuner, lecteur Blu-ray) vu de dessus, à l'échelle : boîtier, devant la façade avec afficheur et le bouton rotatif ; la taille est dans les données de la forme."),
              kw("Medienwiedergabegerät, Mediaplayer, Receiver, Blu-ray-Player, Hi-Fi, Wohnzimmer",
                 "media player, receiver, Blu-ray player, AV receiver, hi-fi, living room",
                 "reproductor multimedia, receptor, reproductor Blu-ray, alta fidelidad, salón",
                 "lettore multimediale, sintoamplificatore, lettore Blu-ray, hi-fi, soggiorno",
                 "lecteur multimédia, ampli-tuner, lecteur Blu-ray, hi-fi, salon"),
              "Mediaplayer (SH-182, Visio: „Medienwiedergabegerät“): Gehäuse, davor die Blende mit der Anzeige als Loch,\n"
              "rechts vor der Blende der Drehknopf, je eine Fuge.", 430, 300)
    m.box(0, (86, .5), 430, 300, comment="Gehäuse")
    m.area(m.rect(0, 36, 430, (86, -.5)) + m.rect(50, 50, 220, 70), comment="Blende mit Anzeige")
    m.box(330, 0, 390, (36, -1), comment="Drehknopf")
    return m


def tower_speaker():
    m = Piece("tower_speaker", "Tower speaker",
              kw("Standlautsprecher", "Tower speaker", "Altavoz de columna", "Diffusore da pavimento", "Enceinte colonne"),
              kw("Standlautsprecher in Draufsicht, maßstäblich: Sockelplatte, darauf das Gehäuse mit der Bespannung vorn; die Größe steht in den Shape-Daten.",
                 "Floor-standing speaker in top view, to scale: plinth, on it the cabinet with the grille in front; the size is in the shape data.",
                 "Altavoz de columna en planta, a escala: zócalo y encima la caja con la rejilla delante; el tamaño está en los datos de la forma.",
                 "Diffusore da pavimento in pianta, in scala: zoccolo e sopra il cabinet con la griglia davanti; le dimensioni sono nei dati della forma.",
                 "Enceinte colonne vue de dessus, à l'échelle : socle et dessus le caisson avec la grille devant ; la taille est dans les données de la forme."),
              kw("Turmlautsprecher, Standlautsprecher, Lautsprecher, Box, Hi-Fi, Wohnzimmer",
                 "tower speaker, floor-standing speaker, loudspeaker, speaker, hi-fi, living room",
                 "altavoz de columna, altavoz de suelo, altavoz, alta fidelidad, salón",
                 "diffusore da pavimento, cassa a colonna, altoparlante, hi-fi, soggiorno",
                 "enceinte colonne, enceinte, haut-parleur, hi-fi, salon"),
              "Standlautsprecher (SH-182, Visio: „Turmlautsprecher“): Sockelplatte mit Loch, darin das Gehäuse und vorn die\n"
              "Bespannung, je eine Fuge.", 250, 300)
    m.area(m.rect(0, 0, 250, 300) + m.rect(30, 30, 220, 270), comment="Sockel")
    m.box((30, 1), (90, .5), (220, -1), (270, -1), comment="Gehäuse")
    m.box((30, 1), (30, 1), (220, -1), (90, -.5), comment="Bespannung")
    return m


def subwoofer():
    m = Piece("subwoofer", "Subwoofer", kw("Subwoofer", "Subwoofer", "Subwoofer", "Subwoofer", "Caisson de basses"),
              kw("Subwoofer mit dem Tieftöner nach oben in Draufsicht, maßstäblich: Gehäuse, darin die Membran mit der Kalotte; die Größe steht in den Shape-Daten.",
                 "Subwoofer with the driver facing up in top view, to scale: cabinet, the cone with its dust cap in it; the size is in the shape data.",
                 "Subwoofer con el altavoz hacia arriba en planta, a escala: caja y en ella el cono con la cúpula; el tamaño está en los datos de la forma.",
                 "Subwoofer con il woofer rivolto in alto in pianta, in scala: cabinet e al centro il cono con la cupola; le dimensioni sono nei dati della forma.",
                 "Caisson de basses avec le haut-parleur vers le haut vu de dessus, à l'échelle : caisson et dedans la membrane avec le cache-noyau ; la taille est dans les données de la forme."),
              kw("Woofer, Subwoofer, Basslautsprecher, Tieftöner, Hi-Fi, Wohnzimmer",
                 "woofer, subwoofer, bass speaker, loudspeaker, hi-fi, living room",
                 "subwoofer, altavoz de graves, woofer, alta fidelidad, salón",
                 "subwoofer, altoparlante dei bassi, woofer, hi-fi, soggiorno",
                 "caisson de basses, subwoofer, boomer, hi-fi, salon"),
              "Subwoofer (SH-182, Visio: „Woofer“): Gehäuse mit rundem Loch, darin die Membran als Ring und die Kalotte, je\n"
              "eine Fuge.", 400, 400)
    m.area(m.rect(0, 0, 400, 400) + m.ell(200, 200, 140, 140, j=-1), comment="Gehäuse")
    m.area(m.ell(200, 200, 140, 140) + m.ell(200, 200, 50, 50, j=-1), comment="Membran")
    m.area(m.ell(200, 200, 50, 50), comment="Kalotte")
    return m


def speaker():
    m = Piece("speaker", "Bookshelf speaker",
              kw("Lautsprecher", "Speaker", "Altavoz", "Altoparlante", "Enceinte"),
              kw("Kleiner Regallautsprecher in Draufsicht, maßstäblich: Gehäuse, vorn die Bespannung; die Größe steht in den Shape-Daten.",
                 "Small bookshelf speaker in top view, to scale: cabinet, the grille in front; the size is in the shape data.",
                 "Altavoz pequeño de estantería en planta, a escala: caja, delante la rejilla; el tamaño está en los datos de la forma.",
                 "Piccolo diffusore da scaffale in pianta, in scala: cabinet, davanti la griglia; le dimensioni sono nei dati della forma.",
                 "Petite enceinte d'étagère vue de dessus, à l'échelle : caisson, devant la grille ; la taille est dans les données de la forme."),
              kw("Lautsprecher, Regallautsprecher, Box, Hi-Fi, Wohnzimmer", "speaker, bookshelf speaker, loudspeaker, hi-fi, living room",
                 "altavoz, altavoz de estantería, bafle, alta fidelidad, salón", "altoparlante, diffusore da scaffale, cassa, hi-fi, soggiorno",
                 "enceinte, enceinte d'étagère, haut-parleur, hi-fi, salon"),
              "Lautsprecher (SH-182): kleines Gehäuse, vorn die Bespannung, eine Fuge.", 170, 220, cap=0.04)
    m.box(0, (40, .5), 170, 220, comment="Gehäuse")
    m.box(0, 0, 170, (40, -.5), comment="Bespannung")
    return m

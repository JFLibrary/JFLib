#!/usr/bin/env python3
# fu_office.py -- (JD46) office equipment (SH-169 Büroausstattung) and office accessories (SH-173
# Bürozubehör) in top view, real size; written by make_furnishing.py.  Own drawings of generally common
# things in the look of the P2 furniture (fu_common.py).

from fu_common import Piece, fronts
from make_furniture import kw


# ------------------------------------------------------------------------------- SH-169 devices

def desktop_pc():
    m = Piece("desktop_pc", "PC", kw("PC", "PC", "PC", "PC", "PC"),
              kw("Rechner im Tischgehäuse in Draufsicht, maßstäblich; die Größe steht in den Shape-Daten.",
                 "Desktop computer in top view, to scale; the size is in the shape data.",
                 "Ordenador de sobremesa en planta, a escala; el tamaño está en los datos de la forma.",
                 "Computer desktop in pianta, in scala; le dimensioni sono nei dati della forma.",
                 "Ordinateur de bureau vu de dessus, à l'échelle ; la taille est dans les données de la forme."),
              kw("PC, Rechner, Computer, Desktop, Büro, Gerät", "PC, computer, desktop, workstation, office, device",
                 "PC, ordenador, computadora, sobremesa, oficina", "PC, computer, desktop, ufficio, dispositivo",
                 "PC, ordinateur, unité centrale, bureau, appareil"),
              "PC (SH-169): liegendes Gehäuse, vorn die Blende mit dem Laufwerksschacht (Loch), eine Fuge.", 420, 400)
    m.box(0, (60, .5), 420, 400, comment="Gehäuse")
    m.area(m.rect(0, 0, 420, (60, -.5)) + m.rect(60, 18, 240, 40), comment="Blende mit Laufwerksschacht")
    return m


def monitor():
    m = Piece("monitor", "Monitor", kw("Monitor", "Monitor", "Monitor", "Monitor", "Moniteur"),
              kw("Flachbildschirm auf Standfuß in Draufsicht, maßstäblich; der Bildschirm sieht nach vorn (unten).",
                 "Flat-screen monitor on its stand in top view, to scale; the screen faces the front (down).",
                 "Monitor plano sobre su pie en planta, a escala; la pantalla mira hacia delante (abajo).",
                 "Monitor piatto sul suo piede in pianta, in scala; lo schermo guarda in avanti (in basso).",
                 "Moniteur plat sur son pied vu de dessus, à l'échelle ; l'écran regarde vers l'avant (en bas)."),
              kw("Monitor, Bildschirm, Display, Flachbildschirm, Büro, Gerät", "monitor, screen, display, flat screen, office, device",
                 "monitor, pantalla, oficina, dispositivo", "monitor, schermo, display, ufficio, dispositivo",
                 "moniteur, écran, affichage, bureau, appareil"),
              "Monitor (SH-169, Bildschirm): hinten das Gerät, davor Hals und Fuß, je eine Fuge.", 620, 220)
    m.box(0, (170, .5), 620, 220, comment="Gerät")
    m.box(280, (100, .5), 340, (170, -.5), comment="Hals")
    m.box(190, 0, 430, (100, -.5), comment="Fuß")
    return m


def keyboard():
    m = Piece("keyboard", "Keyboard", kw("Tastatur", "Keyboard", "Teclado", "Tastiera", "Clavier"),
              kw("Tastatur in Draufsicht, maßstäblich: Rahmen und fünf Tastenreihen.",
                 "Keyboard in top view, to scale: frame and five rows of keys.",
                 "Teclado en planta, a escala: marco y cinco filas de teclas.",
                 "Tastiera in pianta, in scala: cornice e cinque file di tasti.",
                 "Clavier vu de dessus, à l'échelle : cadre et cinq rangées de touches."),
              kw("Tastatur, Keyboard, Eingabe, Computer, Büro", "keyboard, input, computer, office, device",
                 "teclado, entrada, ordenador, oficina", "tastiera, input, computer, ufficio", "clavier, saisie, ordinateur, bureau"),
              "Tastatur (SH-169): Rahmen mit Loch, darin fünf Tastenreihen, je eine Fuge.", 450, 150, cap=0.04)
    m.area(m.rect(0, 0, 450, 150) + m.rect(14, 14, 436, 136), comment="Rahmen")
    for i in range(5):
        y0, y1 = 14 + 24.4 * i, 14 + 24.4 * (i + 1)
        m.box((14, 1), (y0, 1 if i == 0 else .5), (436, -1), (y1, -1 if i == 4 else -.5), comment="Tastenreihen" if i == 0 else None)
    return m


def mouse():
    m = Piece("mouse", "Mouse", kw("Maus", "Mouse", "Ratón", "Mouse", "Souris"),
              kw("Computermaus in Draufsicht, maßstäblich; die Tasten zeigen nach hinten (oben).",
                 "Computer mouse in top view, to scale; the buttons point to the back (up).",
                 "Ratón en planta, a escala; los botones apuntan hacia atrás (arriba).",
                 "Mouse in pianta, in scala; i tasti puntano indietro (in alto).",
                 "Souris vue de dessus, à l'échelle ; les boutons pointent vers l'arrière (en haut)."),
              kw("Maus, Computermaus, Eingabe, Computer, Büro", "mouse, computer mouse, input, computer, office",
                 "ratón, entrada, ordenador, oficina", "mouse, input, computer, ufficio", "souris, saisie, ordinateur, bureau"),
              "Maus (SH-169): Handballen und zwei Tasten, achteckig wie die Möbel, je eine Fuge.", 64, 110, size=None, cap=0.04)
    m.area(m.poly([(12, 0), (52, 0), (64, 14), (64, (62, -.5)), (0, (62, -.5)), (0, 14)]), comment="Handballen")
    m.area(m.poly([(0, (62, .5)), ((32, -.5), (62, .5)), ((32, -.5), 110), (14, 110), (0, 94)]), comment="Tasten")
    m.area(m.poly([((32, .5), (62, .5)), (64, (62, .5)), (64, 94), (50, 110), ((32, .5), 110)]))
    return m


def printer():
    m = Piece("printer", "Printer", kw("Drucker", "Printer", "Impresora", "Stampante", "Imprimante"),
              kw("Laserdrucker in Draufsicht, maßstäblich: Gehäuse mit Ausgabefach, vorn die Papierkassette.",
                 "Laser printer in top view, to scale: housing with output tray, the paper cassette in front.",
                 "Impresora láser en planta, a escala: carcasa con bandeja de salida, delante el casete de papel.",
                 "Stampante laser in pianta, in scala: corpo con vassoio di uscita, davanti il cassetto della carta.",
                 "Imprimante laser vue de dessus, à l'échelle : boîtier avec bac de sortie, devant la cassette papier."),
              kw("Drucker, Laserdrucker, Ausdruck, Büro, Gerät", "printer, laser printer, print, office, device",
                 "impresora, impresora láser, oficina", "stampante, stampante laser, ufficio", "imprimante, imprimante laser, bureau"),
              "Drucker (SH-169): Gehäuse mit Loch (Ausgabefach), darin das Blatt; vorn die Papierkassette, je eine Fuge.", 420, 400)
    m.area(m.rect(0, (60, .5), 420, 400) + m.rect(70, 170, 350, 340), comment="Gehäuse mit Ausgabefach")
    m.box((70, 1), (170, 1), (350, -1), (340, -1), comment="Blatt")
    m.box(30, 0, 390, (60, -.5), comment="Papierkassette")
    return m


def copier():
    m = Piece("copier", "Copier", kw("Kopierer", "Copier", "Fotocopiadora", "Fotocopiatrice", "Photocopieur"),
              kw("Multifunktionskopierer in Draufsicht, maßstäblich: Gehäuse, Vorlageneinzug hinten, Bedienfeld vorn rechts, Ablage links.",
                 "Multifunction copier in top view, to scale: housing, document feeder behind, control panel front right, output tray on the left.",
                 "Fotocopiadora multifunción en planta, a escala: carcasa, alimentador detrás, panel delante a la derecha, bandeja a la izquierda.",
                 "Fotocopiatrice multifunzione in pianta, in scala: corpo, alimentatore dietro, pannello davanti a destra, vassoio a sinistra.",
                 "Photocopieur multifonction vu de dessus, à l'échelle : boîtier, chargeur derrière, panneau devant à droite, bac à gauche."),
              kw("Kopierer, Kopiergerät, Multifunktionsgerät, Drucker, Scanner, Büro", "copier, photocopier, multifunction printer, MFP, office",
                 "fotocopiadora, copiadora, multifunción, oficina", "fotocopiatrice, copiatrice, multifunzione, ufficio",
                 "photocopieur, copieur, multifonction, bureau"),
              "Kopierer (SH-169): Gehäuse mit Loch für das Bedienfeld, hinten der Vorlageneinzug, links die Ablage, je eine Fuge.",
              1000, 700)
    m.area(m.rect((300, .5), 0, 1000, (470, -.5)) + m.rect(780, 30, 970, 150), comment="Gehäuse mit Loch für das Bedienfeld")
    m.box((780, 1), (30, 1), (970, -1), (150, -1), comment="Bedienfeld")
    m.box((300, .5), (470, .5), 1000, 700, comment="Vorlageneinzug")
    m.box(0, 150, (300, -.5), 480, comment="Ablage")
    return m


def notebook():
    m = Piece("notebook", "Notebook", kw("Notebook", "Notebook", "Portátil", "Notebook", "Ordinateur portable"),
              kw("Aufgeklapptes Notebook in Draufsicht, maßstäblich: hinten der Bildschirm, vorn Tastatur und Touchpad.",
                 "Open notebook in top view, to scale: the screen behind, keyboard and touchpad in front.",
                 "Portátil abierto en planta, a escala: la pantalla detrás, teclado y panel táctil delante.",
                 "Notebook aperto in pianta, in scala: lo schermo dietro, tastiera e touchpad davanti.",
                 "Ordinateur portable ouvert vu de dessus, à l'échelle : l'écran derrière, clavier et pavé tactile devant."),
              kw("Notebook, Laptop, Klapprechner, Computer, Büro", "notebook, laptop, portable computer, computer, office",
                 "portátil, ordenador portátil, laptop, oficina", "notebook, portatile, laptop, ufficio",
                 "ordinateur portable, portable, laptop, bureau"),
              "Notebook (SH-169): Bildschirm hinten, Unterteil mit Löchern für Tastatur und Touchpad, darin die Felder, je eine Fuge.",
              340, 260)
    m.box(0, (225, .5), 340, 260, comment="Bildschirm")
    m.area(m.rect(0, 0, 340, (225, -.5)) + m.rect(22, 100, 318, 210) + m.rect(125, 18, 215, 82), comment="Unterteil")
    m.box((22, 1), (100, 1), (318, -1), (210, -1), comment="Tastatur")
    m.box((125, 1), (18, 1), (215, -1), (82, -1), comment="Touchpad")
    return m


def telephone():
    m = Piece("telephone", "Telephone", kw("Telefon", "Telephone", "Teléfono", "Telefono", "Téléphone"),
              kw("Tischtelefon in Draufsicht, maßstäblich: links der Hörer, rechts das Gerät mit dem Tastenfeld.",
                 "Desk telephone in top view, to scale: the handset on the left, the base with the keypad on the right.",
                 "Teléfono de mesa en planta, a escala: el auricular a la izquierda, la base con el teclado a la derecha.",
                 "Telefono da tavolo in pianta, in scala: la cornetta a sinistra, la base con la tastiera a destra.",
                 "Téléphone de bureau vu de dessus, à l'échelle : le combiné à gauche, la base avec le clavier à droite."),
              kw("Telefon, Tischtelefon, Hörer, Büro, Gerät", "telephone, phone, desk phone, handset, office",
                 "teléfono, auricular, oficina", "telefono, cornetta, ufficio", "téléphone, combiné, bureau"),
              "Telefon (SH-169): Hörer links, Gerät mit Loch für das Tastenfeld, darin das Feld, je eine Fuge.", 220, 200, cap=0.04)
    m.area(m.poly([(0, 20), (20, 0), ((70, -.5), 0), ((70, -.5), 200), (20, 200), (0, 180)]), comment="Hörer")
    m.area(m.rect((70, .5), 0, 220, 200) + m.rect(105, 20, 200, 130), comment="Gerät")
    m.box((105, 1), (20, 1), (200, -1), (130, -1), comment="Tastenfeld")
    return m


# ------------------------------------------------------------------------------- SH-173 accessories

def person(file, name_u, names, prompts, keywords, comment, woman, posture):
    """a person from above, facing the front (down): the shoulders with a hole for the head, the head
    (a woman's longer to the back: tied hair), arms (and legs) after the posture"""
    deep = posture == "relaxing"
    h = 1150 if deep else 600
    m = Piece(file, name_u, names, prompts, keywords, comment, 600, h, size=None, cap=0.03)
    cy = h - 320 if deep else 300           # the head's centre
    d = 140                                 # half the depth of the shoulders
    if woman:
        head = (300, cy + 12, 85, 108)
    else:
        head = (300, cy, 90, 90)
    m.area(m.poly([(80, cy - 70), (160, cy - d), (440, cy - d), (520, cy - 70), (520, cy + 70), (440, cy + d), (160, cy + d), (80, cy + 70)])
           + m.ell(*head, j=-1), comment="Schultern mit Loch für den Kopf")
    m.area(m.ell(*head), comment="Kopf (Frau: länger nach hinten, die Haare zusammengebunden)" if woman else "Kopf")
    f = (cy - d, -1)                        # just in front of the shoulders
    arms = []
    if posture == "standing":
        arms = [[(15, cy - 55), ((80, -1), cy - 55), ((80, -1), cy + 55), (15, cy + 55)],
                [((520, 1), cy - 55), (585, cy - 55), (585, cy + 55), ((520, 1), cy + 55)]]
    elif posture == "walking":
        arms = [[(95, f), (180, f), (150, cy - d - 150), (70, cy - d - 140)],
                [(420, (cy + d, 1)), (505, (cy + d, 1)), (530, cy + d + 150), (450, cy + d + 160)]]
    elif posture == "working":
        arms = [[(105, f), (195, f), (285, 25), (215, 0)],
                [(405, f), (495, f), (385, 0), (315, 25)]]
    elif posture == "waiting":
        arms = [[(130, cy - d - 110), (470, cy - d - 110), (470, f), (130, f)]]
    elif posture == "relaxing":
        # legs stretched out in front, the forearms on the armrests
        arms = [[(170, 0), (290, 0), (290, f), (170, f)],
                [(310, 0), (430, 0), (430, f), (310, f)],
                [(15, cy - 300), ((80, -1), cy - 300), ((80, -1), cy + 20), (15, cy + 20)],
                [((520, 1), cy - 300), (585, cy - 300), (585, cy + 20), ((520, 1), cy + 20)]]
    for i, a in enumerate(arms):
        m.area(m.poly(a), comment=("Beine und Arme" if posture == "relaxing" else "Arme") if i == 0 else None)
    return m


def working_man():
    return person("working_man", "Working man", kw("Arbeitender Mann", "Working man", "Hombre trabajando", "Uomo al lavoro",
                                                   "Homme au travail"),
                  kw("Mann von oben, die Arme nach vorn auf dem Tisch; maßstäblich.", "Man from above, his arms forward on the desk; to scale.",
                     "Hombre visto desde arriba, los brazos hacia delante sobre la mesa; a escala.",
                     "Uomo visto dall'alto, le braccia in avanti sul tavolo; in scala.",
                     "Homme vu de dessus, les bras en avant sur le bureau ; à l'échelle."),
                  kw("Arbeitender Mann, Mann, Person, Mensch, Arbeitsplatz, Büro", "working man, man, person, people, workplace, office",
                     "hombre trabajando, hombre, persona, oficina", "uomo al lavoro, uomo, persona, ufficio",
                     "homme au travail, homme, personne, bureau"),
                  "Arbeitender Mann (SH-173): Schultern, Kopf, beide Arme nach vorn.", False, "working")


def walking_woman():
    return person("walking_woman", "Walking woman", kw("Gehende Frau", "Walking woman", "Mujer caminando", "Donna che cammina",
                                                       "Femme qui marche"),
                  kw("Frau von oben im Gehen, ein Arm vorn, einer hinten; maßstäblich.",
                     "Woman from above, walking, one arm forward, one back; to scale.",
                     "Mujer vista desde arriba, caminando, un brazo delante y otro detrás; a escala.",
                     "Donna vista dall'alto mentre cammina, un braccio avanti e uno indietro; in scala.",
                     "Femme vue de dessus en marche, un bras devant, un derrière ; à l'échelle."),
                  kw("Gehende Frau, Frau, Person, Mensch, gehen, Verkehrsweg", "walking woman, woman, person, people, walking, circulation",
                     "mujer caminando, mujer, persona, circulación", "donna che cammina, donna, persona, percorso",
                     "femme qui marche, femme, personne, circulation"),
                  "Gehende Frau (SH-173): Schultern, Kopf (länger nach hinten), ein Arm vorn, einer hinten.", True, "walking")


def pool_table():
    m = Piece("pool_table", "Pool table", kw("Poolbillardtisch", "Pool table", "Mesa de billar americano", "Tavolo da biliardo americano",
                                              "Table de billard américain"),
              kw("Poolbillardtisch (8 ft) in Draufsicht, maßstäblich: Bande mit sechs Taschen, das Tuch.",
                 "Pool table (8 ft) in top view, to scale: cushion rail with six pockets, the cloth.",
                 "Mesa de billar americano (8 pies) en planta, a escala: banda con seis troneras, el paño.",
                 "Tavolo da biliardo americano (8 piedi) in pianta, in scala: sponda con sei buche, il panno.",
                 "Table de billard américain (8 pieds) vue de dessus, à l'échelle : bande avec six poches, le tapis."),
              kw("Poolbillardtisch, Billard, Billardtisch, Freizeit, Spiel", "pool table, billiards, billiard table, leisure, game",
                 "billar, mesa de billar, ocio, juego", "biliardo, tavolo da biliardo, tempo libero, gioco", "billard, table de billard, loisirs, jeu"),
              "Poolbillardtisch (SH-173): Bande als Rahmen mit Loch und sechs Taschen (Löcher), darin das Tuch, eine Fuge.",
              2540, 1420)
    pockets = []
    for (x, y) in ((90, 90), (1270, 75), (2450, 90), (90, 1330), (1270, 1345), (2450, 1330)):
        pockets += m.ell(x, y, 50, 50)
    m.area(m.rect(0, 0, 2540, 1420) + m.rect(150, 150, 2390, 1270) + pockets, comment="Bande mit Taschen")
    m.box((150, 1), (150, 1), (2390, -1), (1270, -1), comment="Tuch")
    return m


def foosball_table():
    m = Piece("foosball_table", "Foosball table", kw("Kickertisch", "Foosball table", "Futbolín", "Calcio balilla", "Baby-foot"),
              kw("Tischfußball in Draufsicht, maßstäblich: das Spielfeld, quer die acht Stangen mit den Griffen.",
                 "Table football in top view, to scale: the field, across it the eight rods with their handles.",
                 "Futbolín en planta, a escala: el campo, a lo ancho las ocho barras con sus empuñaduras.",
                 "Calcio balilla in pianta, in scala: il campo, di traverso le otto stecche con le manopole.",
                 "Baby-foot vu de dessus, à l'échelle : le terrain, en travers les huit barres avec leurs poignées."),
              kw("Kickertisch, Tischfußball, Kicker, Freizeit, Spiel", "foosball table, table football, foosball, leisure, game",
                 "futbolín, fútbol de mesa, ocio, juego", "calcio balilla, biliardino, tempo libero, gioco", "baby-foot, football de table, loisirs, jeu"),
              "Kickertisch (SH-173): der Kasten als Streifen zwischen den acht Stangen (Fugen von 30 mm), die Stangen ragen\n"
              "auf der Seite ihres Spielers heraus und tragen dort den Griff.", 1500, 1150)
    rods = [235 + 147 * i for i in range(8)]
    edges = [150] + [x for r in rods for x in (r - 15, r + 15)] + [1350]
    for i in range(0, len(edges), 2):
        m.box(edges[i], 225, edges[i + 1], 925, comment="Kasten zwischen den Stangen" if i == 0 else None)
    for i, r in enumerate(rods):
        # rods 1, 2, 4, 6 belong to the player at the front, the others to the one behind (handle outside)
        front = i in (0, 1, 3, 5)
        if front:
            m.box(r - 15, 120, r + 15, (225, -1), comment="Stangen und Griffe" if i == 0 else None)
            m.box(r - 25, 0, r + 25, (120, -1))
        else:
            m.box(r - 15, (925, 1), r + 15, 1030)
            m.box(r - 25, (1030, 1), r + 25, 1150)
    return m


def round_waste_bin():
    m = Piece("round_waste_bin", "Round waste bin", kw("Runder Abfalleimer", "Round waste bin", "Papelera redonda", "Cestino rotondo",
                                                       "Corbeille ronde"),
              kw("Runder Papierkorb in Draufsicht, maßstäblich.", "Round waste-paper bin in top view, to scale.",
                 "Papelera redonda en planta, a escala.", "Cestino rotondo in pianta, in scala.", "Corbeille ronde vue de dessus, à l'échelle."),
              kw("Runder Abfalleimer, Papierkorb, Mülleimer, Abfall, Büro", "round waste bin, waste-paper basket, trash can, bin, office",
                 "papelera redonda, papelera, basura, oficina", "cestino rotondo, cestino, rifiuti, ufficio", "corbeille ronde, poubelle, déchets, bureau"),
              "Runder Abfalleimer (SH-173): der Rand als Ring.", 300, 300, size="Diameter")
    m.area(m.ell(150, 150, 150, 150) + m.ell(150, 150, 128, 128), comment="Rand")
    return m


def desk_lamp():
    m = Piece("desk_lamp", "Desk lamp", kw("Schreibtischlampe", "Desk lamp", "Lámpara de escritorio", "Lampada da scrivania", "Lampe de bureau"),
              kw("Gelenkleuchte in Draufsicht, maßstäblich: Fuß, Arm und Schirm.", "Desk lamp with an arm in top view, to scale: base, arm and shade.",
                 "Lámpara de escritorio articulada en planta, a escala: pie, brazo y pantalla.",
                 "Lampada da scrivania snodata in pianta, in scala: base, braccio e paralume.",
                 "Lampe de bureau articulée vue de dessus, à l'échelle : pied, bras et abat-jour."),
              kw("Schreibtischlampe, Leuchte, Lampe, Gelenkleuchte, Büro", "desk lamp, lamp, light, task light, office",
                 "lámpara de escritorio, lámpara, luz, oficina", "lampada da scrivania, lampada, luce, ufficio", "lampe de bureau, lampe, lumière, bureau"),
              "Schreibtischlampe (SH-173): Fuß links, Arm, Schirm rechts, je eine Fuge.", 520, 180, size=None)
    m.box(0, 15, 150, 165, comment="Fuß")
    m.box((150, 1), 78, (370, -1), 102, comment="Arm")
    m.area(m.poly([(370, 50), (520, 0), (520, 180), (370, 130)]), comment="Schirm")
    return m

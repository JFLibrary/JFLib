#!/usr/bin/env python3
# fu_office.py -- (JD46) office equipment (SH-169 Büroausstattung) and office accessories (SH-173
# Bürozubehör) in top view, real size; written by make_furnishing.py.  Own drawings of generally common
# things in the look of the P2 furniture (fu_common.py).

import math

import make_furniture as fur
import plans_common as pc
from fu_common import Piece, fronts
from make_furniture import kw


def _jn(v):
    """a number of joints, 0 where it is negligible"""
    v = round(v, 4)
    return 0 if abs(v) < 1e-4 else v


def _at(x, y, jx=0.0, jy=0.0):
    """a point in mm, moved by jx, jy joints"""
    jx, jy = _jn(jx), _jn(jy)
    return ((x, jx) if jx else x, (y, jy) if jy else y)


def bar(m, p, q, hw, ep=("sq", 0), eq=("sq", 0)):
    """the outline of a straight bar from p to q (mm) as a list of points; hw the half width (or (at p,
    at q)).  An end ("sq", k) is cut square and moved k joints towards the other end; ("h", k) is cut
    along the horizontal line through the end point, moved k joints in y (+ up); ("v", k) along the vertical
    line, moved k joints in x (+ right)"""
    (px, py), (qx, qy) = p, q
    ln = math.hypot(qx - px, qy - py)
    dx, dy = (qx - px) / ln, (qy - py) / ln
    nx, ny = -dy, dx
    hp, hq = hw if isinstance(hw, tuple) else (hw, hw)

    def end(e, x, y, h, sgn):
        kind, k = e
        out = []
        for s in (1, -1):
            ax, ay = x + s * nx * h, y + s * ny * h
            if kind == "sq":
                out.append(_at(ax, ay, sgn * k * dx, sgn * k * dy))
            elif kind == "h":
                t = (y - ay) / dy
                out.append(_at(ax + t * dx, y, k * dx / dy, k))
            else:
                t = (x - ax) / dx
                out.append(_at(x, ay + t * dy, k, k * dy / dx))
        return out
    a = end(ep, px, py, hp, 1)
    b = end(eq, qx, qy, hq, -1)
    return [a[0], b[0], b[1], a[1]]


# ------------------------------------------------------------------------------- SH-169 devices

def desktop_pc():
    m = Piece("desktop_pc", "Desktop computer", kw("PC", "PC", "PC", "PC", "PC"),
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
    m = Piece("monitor", "Flat-screen monitor", kw("Monitor", "Monitor", "Monitor", "Monitor", "Moniteur"),
              kw("Flachbildschirm auf Standfuß in Draufsicht, maßstäblich; der Bildschirm sieht nach vorn (unten).",
                 "Flat-screen monitor on its stand in top view, to scale; the screen faces the front (down).",
                 "Monitor plano sobre su pie en planta, a escala; la pantalla mira hacia delante (abajo).",
                 "Monitor piatto sul suo piede in pianta, in scala; lo schermo guarda in avanti (in basso).",
                 "Moniteur plat sur son pied vu de dessus, à l'échelle ; l'écran regarde vers l'avant (en bas)."),
              kw("Monitor, Bildschirm, Display, Flachbildschirm, Büro, Gerät", "monitor, screen, display, flat screen, office, device",
                 "monitor, pantalla, pantalla plana, oficina, dispositivo", "monitor, schermo, display, ufficio, dispositivo",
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
                 "teclado, entrada, ordenador, periférico, oficina", "tastiera, input, computer, periferica, ufficio", "clavier, saisie, ordinateur, périphérique, bureau"),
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
                 "ratón, entrada, ordenador, periférico, oficina", "mouse, input, computer, periferica, ufficio", "souris, saisie, ordinateur, périphérique, bureau"),
              "Maus (SH-169): Handballen und zwei Tasten, achteckig wie die Möbel, je eine Fuge.", 64, 110, size=None, cap=0.04)
    m.area(m.poly([(12, 0), (52, 0), (64, 14), (64, (62, -.5)), (0, (62, -.5)), (0, 14)]), comment="Handballen")
    m.area(m.poly([(0, (62, .5)), ((32, -.5), (62, .5)), ((32, -.5), 110), (14, 110), (0, 94)]), comment="Tasten")
    m.area(m.poly([((32, .5), (62, .5)), (64, (62, .5)), (64, 94), (50, 110), ((32, .5), 110)]))
    return m


def printer():
    m = Piece("printer", "Laser printer", kw("Drucker", "Printer", "Impresora", "Stampante", "Imprimante"),
              kw("Laserdrucker in Draufsicht, maßstäblich: Gehäuse mit Ausgabefach, vorn die Papierkassette.",
                 "Laser printer in top view, to scale: housing with output tray, the paper cassette in front.",
                 "Impresora láser en planta, a escala: carcasa con bandeja de salida, delante el casete de papel.",
                 "Stampante laser in pianta, in scala: corpo con vassoio di uscita, davanti il cassetto della carta.",
                 "Imprimante laser vue de dessus, à l'échelle : boîtier avec bac de sortie, devant la cassette papier."),
              kw("Drucker, Laserdrucker, Ausdruck, Büro, Gerät", "printer, laser printer, print, office, device",
                 "impresora, impresora láser, imprimir, oficina, dispositivo", "stampante, stampante laser, stampa, ufficio, dispositivo", "imprimante, imprimante laser, impression, bureau, appareil"),
              "Drucker (SH-169): Gehäuse mit Loch (Ausgabefach), darin das Blatt; vorn die Papierkassette, je eine Fuge.", 420, 400)
    m.area(m.rect(0, (60, .5), 420, 400) + m.rect(70, 170, 350, 340), comment="Gehäuse mit Ausgabefach")
    m.box((70, 1), (170, 1), (350, -1), (340, -1), comment="Blatt")
    m.box(30, 0, 390, (60, -.5), comment="Papierkassette")
    return m


def copier():
    m = Piece("copier", "Office copier", kw("Kopierer", "Copier", "Fotocopiadora", "Fotocopiatrice", "Photocopieur"),
              kw("Multifunktionskopierer in Draufsicht, maßstäblich: Gehäuse, Vorlageneinzug hinten, Bedienfeld vorn rechts, Ablage links.",
                 "Multifunction copier in top view, to scale: housing, document feeder behind, control panel front right, output tray on the left.",
                 "Fotocopiadora multifunción en planta, a escala: carcasa, alimentador detrás, panel delante a la derecha, bandeja a la izquierda.",
                 "Fotocopiatrice multifunzione in pianta, in scala: corpo, alimentatore dietro, pannello davanti a destra, vassoio a sinistra.",
                 "Photocopieur multifonction vu de dessus, à l'échelle : boîtier, chargeur derrière, panneau devant à droite, bac à gauche."),
              kw("Kopierer, Kopiergerät, Multifunktionsgerät, Drucker, Scanner, Büro", "copier, photocopier, multifunction printer, MFP, office",
                 "fotocopiadora, copiadora, multifunción, impresora, oficina", "fotocopiatrice, copiatrice, multifunzione, stampante, ufficio",
                 "photocopieur, copieur, multifonction, imprimante, bureau"),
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
                 "portátil, ordenador portátil, laptop, ordenador, oficina", "notebook, portatile, laptop, computer, ufficio",
                 "ordinateur portable, portable, laptop, ordinateur, bureau"),
              "Notebook (SH-169): Bildschirm hinten, Unterteil mit Löchern für Tastatur und Touchpad, darin die Felder, je eine Fuge.",
              340, 260)
    m.box(0, (225, .5), 340, 260, comment="Bildschirm")
    m.area(m.rect(0, 0, 340, (225, -.5)) + m.rect(22, 100, 318, 210) + m.rect(125, 18, 215, 82), comment="Unterteil")
    m.box((22, 1), (100, 1), (318, -1), (210, -1), comment="Tastatur")
    m.box((125, 1), (18, 1), (215, -1), (82, -1), comment="Touchpad")
    return m


def telephone():
    m = Piece("telephone", "Desk telephone", kw("Telefon", "Telephone", "Teléfono", "Telefono", "Téléphone"),
              kw("Tischtelefon in Draufsicht, maßstäblich: links der Hörer, rechts das Gerät mit dem Tastenfeld.",
                 "Desk telephone in top view, to scale: the handset on the left, the base with the keypad on the right.",
                 "Teléfono de mesa en planta, a escala: el auricular a la izquierda, la base con el teclado a la derecha.",
                 "Telefono da tavolo in pianta, in scala: la cornetta a sinistra, la base con la tastiera a destra.",
                 "Téléphone de bureau vu de dessus, à l'échelle : le combiné à gauche, la base avec le clavier à droite."),
              kw("Telefon, Tischtelefon, Hörer, Büro, Gerät", "telephone, phone, desk phone, handset, office",
                 "teléfono, teléfono de mesa, auricular, oficina, dispositivo", "telefono, telefono da tavolo, cornetta, ufficio, dispositivo", "téléphone, téléphone de bureau, combiné, bureau, appareil"),
              "Telefon (SH-169): Hörer links, Gerät mit Loch für das Tastenfeld, darin das Feld, je eine Fuge.", 220, 200, cap=0.04)
    m.area(m.poly([(0, 20), (20, 0), ((70, -.5), 0), ((70, -.5), 200), (20, 200), (0, 180)]), comment="Hörer")
    m.area(m.rect((70, .5), 0, 220, 200) + m.rect(105, 20, 200, 130), comment="Gerät")
    m.box((105, 1), (20, 1), (200, -1), (130, -1), comment="Tastenfeld")
    return m


def fax_machine():
    m = Piece("fax_machine", "Fax machine", kw("Faxgerät", "Fax machine", "Fax", "Fax", "Télécopieur"),
              kw("Faxgerät in Draufsicht, maßstäblich: links der Hörer, hinten der Vorlagenschacht, rechts das Tastenfeld, vorn der "
                 "Ausgabeschlitz; die Größe steht in den Shape-Daten.",
                 "Fax machine in top view, to scale: the handset on the left, the document feeder behind, the keypad on the right, "
                 "the output slot in front; the size is in the shape data.",
                 "Fax en planta, a escala: el auricular a la izquierda, detrás la bandeja de documentos, a la derecha el teclado, "
                 "delante la ranura de salida; el tamaño está en los datos de la forma.",
                 "Fax in pianta, in scala: la cornetta a sinistra, dietro l'alimentatore dei documenti, a destra la tastiera, "
                 "davanti la fessura di uscita; le dimensioni sono nei dati della forma.",
                 "Télécopieur vu de dessus, à l'échelle : le combiné à gauche, le chargeur de documents derrière, le clavier à droite, "
                 "la fente de sortie devant ; la taille est dans les données de la forme."),
              kw("Faxgerät, Fax, Telefax, Fernkopierer, Büro, Gerät", "fax machine, fax, telefax, facsimile, office, device",
                 "fax, telefax, máquina de fax, oficina, dispositivo", "fax, telefax, apparecchio fax, ufficio, dispositivo",
                 "télécopieur, fax, télécopie, bureau, appareil"),
              "Faxgerät (SH-169): Hörer links, Gehäuse mit Löchern für das Tastenfeld und den Ausgabeschlitz, darin das\n"
              "Tastenfeld; hinten der Vorlagenschacht, je eine Fuge.", 400, 350)
    m.area(m.poly([(0, 55), (20, 35), ((75, -.5), 35), ((75, -.5), 265), (20, 265), (0, 245)]), comment="Hörer")
    m.area(m.rect((75, .5), 0, 400, (270, -.5)) + m.rect(270, 30, 380, 220) + m.rect(110, 30, 245, 55),
           comment="Gehäuse mit Löchern für Tastenfeld und Ausgabeschlitz")
    m.box((270, 1), (30, 1), (380, -1), (220, -1), comment="Tastenfeld")
    m.area(m.poly([(120, (270, .5)), (360, (270, .5)), (385, 350), (95, 350)]), comment="Vorlagenschacht")
    return m


def scanner():
    m = Piece("scanner", "Flatbed scanner", kw("Scanner", "Scanner", "Escáner", "Scanner", "Scanner"),
              kw("Flachbettscanner in Draufsicht, maßstäblich: der Deckel mit Griffmulde, hinten die Scharniere, vorn die "
                 "Bedienleiste; die Größe steht in den Shape-Daten.",
                 "Flatbed scanner in top view, to scale: the lid with its finger recess, the hinges behind, the control strip in "
                 "front; the size is in the shape data.",
                 "Escáner plano en planta, a escala: la tapa con su hueco para los dedos, detrás las bisagras, delante la barra de "
                 "mandos; el tamaño está en los datos de la forma.",
                 "Scanner piano in pianta, in scala: il coperchio con l'incavo per le dita, dietro le cerniere, davanti la barra "
                 "dei comandi; le dimensioni sono nei dati della forma.",
                 "Scanner à plat vu de dessus, à l'échelle : le couvercle avec son creux de préhension, les charnières derrière, la "
                 "barre de commandes devant ; la taille est dans les données de la forme."),
              kw("Scanner, Flachbettscanner, Einscannen, Bildabtaster, Büro, Gerät", "scanner, flatbed scanner, scan, image scanner, office, device",
                 "escáner, escáner plano, escanear, digitalizar, oficina", "scanner, scanner piano, scansione, digitalizzare, ufficio",
                 "scanner, scanner à plat, numériseur, numériser, bureau"),
              "Scanner (SH-169): vorn die Bedienleiste, der Deckel mit der Griffmulde (Kerbe vorn), hinten zwei Scharniere,\n"
              "je eine Fuge.", 480, 330)
    m.box(0, 0, 480, (55, -.5), comment="Bedienleiste")
    m.area(m.poly([(0, (55, .5)), (190, (55, .5)), (190, 100), (290, 100), (290, (55, .5)), (480, (55, .5)), (480, (285, -.5)),
                   (0, (285, -.5))]), comment="Deckel mit Griffmulde")
    m.box(70, (285, .5), 150, 330, comment="Scharniere")
    m.box(330, (285, .5), 410, 330)
    return m


def plotter():
    m = Piece("plotter", "Large-format plotter", kw("Plotter", "Plotter", "Plóter", "Plotter", "Traceur"),
              kw("Großformatdrucker auf Gestell in Draufsicht, maßstäblich: hinten das Gehäuse mit der Rollenabdeckung, davor der "
                 "Ablagekorb mit dem Blatt, seitlich die Füße des Gestells; die Größe steht in den Shape-Daten.",
                 "Large-format printer on its stand in top view, to scale: the housing with the roll cover behind, the output "
                 "basket with a sheet in front, the feet of the stand at the sides; the size is in the shape data.",
                 "Impresora de gran formato sobre su soporte en planta, a escala: detrás la carcasa con la tapa del rollo, delante "
                 "la cesta de salida con una hoja, a los lados las patas del soporte; el tamaño está en los datos de la forma.",
                 "Stampante di grande formato sul suo supporto in pianta, in scala: dietro il corpo con il coperchio del rotolo, "
                 "davanti il cesto di raccolta con un foglio, ai lati i piedi del supporto; le dimensioni sono nei dati della forma.",
                 "Traceur grand format sur son pied vu de dessus, à l'échelle : derrière le boîtier avec le capot du rouleau, devant "
                 "le panier de réception avec une feuille, sur les côtés les pieds du support ; la taille est dans les données de la "
                 "forme."),
              kw("Plotter, Großformatdrucker, Drucker, Pläne, Büro, Gerät", "plotter, large-format printer, wide-format printer, printer, plans, office",
                 "plóter, plotter, impresora de gran formato, impresora, planos, oficina",
                 "plotter, stampante di grande formato, stampante, disegni, ufficio",
                 "traceur, imprimante grand format, imprimante, plans, bureau"),
              "Plotter (SH-169): hinten das Druckwerk und die Rollenabdeckung, davor der Ablagekorb mit Loch, darin das Blatt;\n"
              "seitlich die Füße des Gestells vor und hinter dem Gehäuse, je eine Fuge.", 1300, 700)
    m.box(0, (420, .5), 1300, (540, -.5), comment="Druckwerk")
    m.box(60, (540, .5), 1240, (640, -.5), comment="Rollenabdeckung")
    m.area(m.poly([(300, 40), (1000, 40), (1050, (420, -.5)), (250, (420, -.5))]) + m.rect(380, 110, 920, 330),
           comment="Ablagekorb mit Loch")
    m.box((380, 1), (110, 1), (920, -1), (330, -1), comment="Blatt")
    for i, (x0, x1) in enumerate(((70, 170), (1130, 1230))):
        m.box(x0, 0, x1, (420, -.5), comment="Füße des Gestells (vor und hinter dem Gehäuse)" if i == 0 else None)
        m.box(x0, (640, .5), x1, 700)
    return m


def shredder():
    m = Piece("shredder", "Shredder", kw("Aktenvernichter", "Shredder", "Destructora de papel", "Distruggidocumenti",
                                         "Destructeur de documents"),
              kw("Aktenvernichter in Draufsicht, maßstäblich: das Schneidwerk mit dem Einführschlitz, vorn der herausziehbare "
                 "Behälter mit Griff; die Größe steht in den Shape-Daten.",
                 "Paper shredder in top view, to scale: the cutting head with its feed slot, in front the pull-out bin with its "
                 "handle; the size is in the shape data.",
                 "Destructora de papel en planta, a escala: el cabezal de corte con la ranura de entrada, delante la papelera "
                 "extraíble con su asa; el tamaño está en los datos de la forma.",
                 "Distruggidocumenti in pianta, in scala: la testa di taglio con la fessura di inserimento, davanti il cestino "
                 "estraibile con la maniglia; le dimensioni sono nei dati della forma.",
                 "Destructeur de documents vu de dessus, à l'échelle : la tête de coupe avec sa fente d'introduction, devant la "
                 "corbeille extractible avec sa poignée ; la taille est dans les données de la forme."),
              kw("Aktenvernichter, Papiervernichter, Schredder, Datenschutz, Büro, Gerät",
                 "shredder, paper shredder, document shredder, data protection, office, device",
                 "destructora de papel, trituradora de papel, destructora, oficina, dispositivo",
                 "distruggidocumenti, trituratore, distruggi carta, ufficio, dispositivo",
                 "destructeur de documents, broyeur, déchiqueteuse, bureau, appareil"),
              "Aktenvernichter (SH-169): Schneidwerk mit dem Einführschlitz als Loch, vorn der Behälter mit der Griffmulde als\n"
              "Loch, eine Fuge.", 400, 300)
    m.area(m.rect(0, (90, .5), 400, 300) + m.rect(50, 175, 350, 205), comment="Schneidwerk mit Einführschlitz")
    m.area(m.rect(25, 0, 375, (90, -.5)) + m.rect(140, 25, 260, 55), comment="Behälter mit Griffmulde")
    return m


def terminal():
    m = Piece("terminal", "Video terminal", kw("Terminal", "Terminal", "Terminal", "Terminale", "Terminal"),
              kw("Bildschirmterminal in Draufsicht, maßstäblich: hinten das Bildschirmgerät, vorn die fest angebaute Tastatur; "
                 "die Größe steht in den Shape-Daten.",
                 "Video terminal in top view, to scale: the display unit behind, the built-in keyboard in front; the size is in "
                 "the shape data.",
                 "Terminal de pantalla en planta, a escala: detrás la unidad de pantalla, delante el teclado fijo; el tamaño está "
                 "en los datos de la forma.",
                 "Terminale video in pianta, in scala: dietro l'unità video, davanti la tastiera fissa; le dimensioni sono nei "
                 "dati della forma.",
                 "Terminal à écran vu de dessus, à l'échelle : l'unité d'affichage derrière, le clavier fixe devant ; la taille est "
                 "dans les données de la forme."),
              kw("Terminal, Bildschirmterminal, Datensichtgerät, Bildschirmgerät, Computer, Büro",
                 "terminal, video terminal, computer terminal, display unit, computer, office",
                 "terminal, terminal de pantalla, terminal informático, ordenador, oficina",
                 "terminale, terminale video, videoterminale, computer, ufficio",
                 "terminal, terminal à écran, terminal informatique, ordinateur, bureau"),
              "Terminal (SH-169): hinten das Bildschirmgerät (nach hinten schmaler), davor seine Blende, vorn die Tastatur als\n"
              "Rahmen mit Loch und dem Tastenfeld darin, je eine Fuge.", 450, 550)
    m.area(m.poly([(20, (270, .5)), (430, (270, .5)), (430, 360), (365, 550), (85, 550), (20, 360)]), comment="Bildschirmgerät")
    m.box(0, (200, .5), 450, (270, -.5), comment="Blende")
    m.area(m.rect(0, 0, 450, (200, -.5)) + m.rect(30, 30, 420, 160), comment="Tastatur (Rahmen)")
    m.box((30, 1), (30, 1), (420, -1), (160, -1), comment="Tastenfeld")
    return m


def hub():
    m = Piece("hub", "Network hub", kw("Hub", "Hub", "Concentrador", "Hub", "Concentrateur"),
              kw("Netzwerkverteiler (Hub oder Switch) in Draufsicht, maßstäblich: Gehäuse, vorn eine Reihe Anschlüsse; die Größe "
                 "steht in den Shape-Daten.",
                 "Network hub or switch in top view, to scale: housing, a row of ports in front; the size is in the shape data.",
                 "Concentrador o conmutador de red en planta, a escala: carcasa, delante una fila de puertos; el tamaño está en los "
                 "datos de la forma.",
                 "Hub o switch di rete in pianta, in scala: corpo, davanti una fila di porte; le dimensioni sono nei dati della forma.",
                 "Concentrateur ou commutateur réseau vu de dessus, à l'échelle : boîtier, devant une rangée de ports ; la taille "
                 "est dans les données de la forme."),
              kw("Hub, Switch, Netzwerkverteiler, Netzwerk, LAN, Büro", "hub, switch, network hub, network, LAN, office",
                 "concentrador, hub, conmutador, switch, red, oficina", "hub, switch, concentratore, rete, LAN, ufficio",
                 "concentrateur, hub, commutateur, switch, réseau, bureau"),
              "Hub (SH-169, Netzwerkverteiler): Gehäuse mit acht Löchern für die Anschlüsse vorn.", 300, 200)
    ports = []
    for i in range(8):
        ports += m.rect(26 + 32 * i, 22, 50 + 32 * i, 44)
    m.area(m.rect(0, 0, 300, 200) + ports, comment="Gehäuse mit Anschlüssen")
    return m


def monitor_arm():
    m = Piece("monitor_arm", "Monitor arm", kw("Monitorarm", "Monitor arm", "Brazo para monitor", "Braccio per monitor", "Bras pour écran"),
              kw("Monitorarm mit Bildschirm in Draufsicht, maßstäblich: hinten die Klemme an der Tischkante, zwei Armglieder mit "
                 "Gelenk, vorn Halteplatte und Bildschirm; die Größe steht in den Shape-Daten.",
                 "Monitor arm with its screen in top view, to scale: the clamp at the back edge of the desk, two arm links with a "
                 "joint, the mounting plate and the screen in front; the size is in the shape data.",
                 "Brazo para monitor con pantalla en planta, a escala: detrás la abrazadera en el borde de la mesa, dos tramos con "
                 "articulación, delante la placa de soporte y la pantalla; el tamaño está en los datos de la forma.",
                 "Braccio per monitor con lo schermo in pianta, in scala: dietro il morsetto sul bordo della scrivania, due bracci "
                 "con snodo, davanti la piastra e lo schermo; le dimensioni sono nei dati della forma.",
                 "Bras pour écran avec son moniteur vu de dessus, à l'échelle : la pince sur le bord arrière du bureau, deux "
                 "segments articulés, devant la plaque de fixation et l'écran ; la taille est dans les données de la forme."),
              kw("Monitorarm, Monitorhalterung, Bildschirmhalterung, Tischhalterung, Bildschirm, Büro",
                 "monitor arm, monitor mount, screen mount, desk mount, monitor, office",
                 "brazo para monitor, soporte de monitor, soporte de pantalla, pantalla, oficina",
                 "braccio per monitor, supporto monitor, staffa, schermo, ufficio",
                 "bras pour écran, support d'écran, bras articulé, écran, bureau"),
              "Monitorarm (SH-169, Visio: „Monitorarme“): hinten die Klemme, zwei Armglieder mit dem Gelenk (Kreis)\n"
              "dazwischen, vorn die Halteplatte und der Bildschirm, je eine Fuge.", 700, 450)
    ex, ey, er = 200, 290, 34                 # the joint between the links
    m.box(0, 0, 700, (55, -.5), comment="Bildschirm")
    m.box(300, (55, .5), 400, (135, -.5), comment="Halteplatte")
    # the front link stands on the plate (cut along its back edge), the back one on the clamp's left side
    for i, (x, y, cut) in enumerate(((350, 135, ("h", .5)), (480, 380, ("v", -.5)))):
        d = math.hypot(x - ex, y - ey)
        q = (ex + (x - ex) * er / d, ey + (y - ey) * er / d)
        m.area(m.poly(bar(m, (x, y), q, 18, cut, ("sq", 1))), comment="Armglieder" if i == 0 else None)
    m.area(m.ell(ex, ey, er), comment="Gelenk")
    m.box((480, .5), 330, 600, 450, comment="Klemme")
    return m


def pbx():
    m = Piece("pbx", "Wall-mounted PBX", kw("Telefonanlage", "PBX", "Centralita telefónica", "Centralino telefonico", "Autocommutateur"),
              kw("Telefonanlage im Wandgehäuse in Draufsicht, maßstäblich: hinten die Wandschiene, davor das Gehäuse mit den "
                 "Kabeleinführungen; die Größe steht in den Shape-Daten.",
                 "Telephone system (PBX) in a wall housing in top view, to scale: the wall rail behind, the housing with the cable "
                 "entries in front of it; the size is in the shape data.",
                 "Centralita telefónica en caja mural en planta, a escala: detrás el riel de pared, delante la caja con las "
                 "entradas de cables; el tamaño está en los datos de la forma.",
                 "Centralino telefonico in custodia a parete in pianta, in scala: dietro la guida a muro, davanti la custodia con "
                 "gli ingressi dei cavi; le dimensioni sono nei dati della forma.",
                 "Autocommutateur (PABX) en boîtier mural vu de dessus, à l'échelle : le rail mural derrière, devant le boîtier "
                 "avec les entrées de câbles ; la taille est dans les données de la forme."),
              kw("Telefonanlage, TK-Anlage, Nebenstellenanlage, PBX, Telefon, Büro",
                 "PBX, telephone system, private branch exchange, phone system, telephone, office",
                 "centralita telefónica, centralita, PBX, telefonía, teléfono, oficina",
                 "centralino telefonico, centralino, PBX, telefonia, telefono, ufficio",
                 "autocommutateur, PABX, standard téléphonique, téléphonie, téléphone, bureau"),
              "Telefonanlage (SH-169): hinten an der Wand die Schiene, davor das Gehäuse mit drei runden Löchern, darin die\n"
              "Kabel, je eine Fuge.", 450, 150)
    glands = (120, 225, 330)
    holes = []
    for x in glands:
        holes += m.ell(x, 60, 20, j=-1)
    m.box(0, (120, .5), 450, 150, comment="Wandschiene")
    m.area(m.rect(15, 0, 435, (120, -.5)) + holes, comment="Gehäuse mit Kabeleinführungen")
    for i, x in enumerate(glands):
        m.area(m.ell(x, 60, 20), comment="Kabel" if i == 0 else None)
    return m


def projection_screen():
    m = Piece("projection_screen", "Roller projection screen",
              kw("Projektionsleinwand", "Projection screen", "Pantalla de proyección", "Schermo di proiezione", "Écran de projection"),
              kw("Rollo-Leinwand an Wand oder Decke in Draufsicht, maßstäblich: der Kasten mit den Endkappen; Länge und Dicke "
                 "stehen in den Shape-Daten.",
                 "Roller projection screen on the wall or ceiling in top view, to scale: the case with its end caps; length and "
                 "thickness are in the shape data.",
                 "Pantalla de proyección enrollable en pared o techo en planta, a escala: la caja con sus tapas laterales; la "
                 "longitud y el espesor están en los datos de la forma.",
                 "Schermo di proiezione avvolgibile a parete o a soffitto in pianta, in scala: il cassonetto con i tappi laterali; "
                 "lunghezza e spessore sono nei dati della forma.",
                 "Écran de projection enroulable au mur ou au plafond vu de dessus, à l'échelle : le carter avec ses embouts ; la "
                 "longueur et l'épaisseur sont dans les données de la forme."),
              kw("Projektionsleinwand, Leinwand, Rollo-Leinwand, Beamer, Präsentation, Besprechung",
                 "projection screen, screen, roller screen, projector, presentation, meeting",
                 "pantalla de proyección, pantalla, pantalla enrollable, proyector, presentación",
                 "schermo di proiezione, telo, schermo avvolgibile, proiettore, presentazione",
                 "écran de projection, écran, écran enroulable, vidéoprojecteur, présentation"),
              "Projektionsleinwand (SH-169): der Rollo-Kasten, an beiden Enden die breiteren Endkappen, je eine Fuge.", 2100, 120,
              size=("Length", "Thickness"))
    m.box((70, .5), 15, (2030, -.5), 105, comment="Kasten")
    m.box(0, 0, (70, -.5), 120, comment="Endkappen")
    m.box((2030, .5), 0, 2100, 120)
    return m


def projector():
    m = Piece("projector", "Video projector", kw("Projektor", "Projector", "Proyector", "Proiettore", "Vidéoprojecteur"),
              kw("Beamer in Draufsicht, maßstäblich: Gehäuse, vorn links das runde Objektiv; die Größe steht in den Shape-Daten.",
                 "Video projector in top view, to scale: housing, the round lens at the front left; the size is in the shape data.",
                 "Proyector de vídeo en planta, a escala: carcasa, delante a la izquierda el objetivo redondo; el tamaño está en los "
                 "datos de la forma.",
                 "Videoproiettore in pianta, in scala: corpo, davanti a sinistra l'obiettivo rotondo; le dimensioni sono nei dati "
                 "della forma.",
                 "Vidéoprojecteur vu de dessus, à l'échelle : boîtier, l'objectif rond à l'avant gauche ; la taille est dans les "
                 "données de la forme."),
              kw("Projektor, Beamer, Videoprojektor, Präsentation, Besprechung, Gerät",
                 "projector, video projector, beamer, presentation, meeting, device",
                 "proyector, proyector de vídeo, videoproyector, presentación, reunión",
                 "proiettore, videoproiettore, presentazione, riunione, dispositivo",
                 "vidéoprojecteur, projecteur, présentation, réunion, appareil"),
              "Projektor (SH-169, Beamer): Gehäuse mit rundem Loch, darin das Objektiv als Scheibe, eine Fuge.", 300, 250)
    m.area(m.rect(0, 0, 300, 250) + m.ell(90, 85, 42, j=-1), comment="Gehäuse")
    m.area(m.ell(90, 85, 42), comment="Objektiv")
    return m


def tablet():
    m = Piece("tablet", "Tablet", kw("Tablet", "Tablet", "Tableta", "Tablet", "Tablette"),
              kw("Tablet in Draufsicht, maßstäblich: Rahmen und Bildschirm.", "Tablet computer in top view, to scale: frame and screen.",
                 "Tableta en planta, a escala: marco y pantalla.", "Tablet in pianta, in scala: cornice e schermo.",
                 "Tablette vue de dessus, à l'échelle : cadre et écran."),
              kw("Tablet, Tablet-PC, Tablet-Computer, Touchscreen, mobil, Büro", "tablet, tablet computer, touchscreen, mobile, device, office",
                 "tableta, tablet, pantalla táctil, móvil, dispositivo", "tablet, tablet PC, touchscreen, dispositivo mobile, ufficio",
                 "tablette, tablette tactile, écran tactile, mobile, appareil"),
              "Tablet (SH-169): Rahmen mit Loch, darin der Bildschirm, eine Fuge.", 250, 175, size=None, cap=0.04)
    m.area(m.rect(0, 0, 250, 175) + m.rect(16, 16, 234, 159), comment="Rahmen")
    m.box((16, 1), (16, 1), (234, -1), (159, -1), comment="Bildschirm")
    return m


def tower_pc():
    m = Piece("tower_pc", "Tower PC", kw("Tower-PC", "Tower PC", "PC de torre", "PC tower", "PC tour"),
              kw("Rechner im Tower-Gehäuse in Draufsicht, maßstäblich: vorn die Blende, oben der Lüfter; die Größe steht in den "
                 "Shape-Daten.",
                 "Tower computer in top view, to scale: the front bezel, the fan on top; the size is in the shape data.",
                 "Ordenador de torre en planta, a escala: delante el frontal, arriba el ventilador; el tamaño está en los datos de "
                 "la forma.",
                 "Computer tower in pianta, in scala: davanti il frontale, sopra la ventola; le dimensioni sono nei dati della forma.",
                 "Ordinateur tour vu de dessus, à l'échelle : la façade devant, le ventilateur sur le dessus ; la taille est dans "
                 "les données de la forme."),
              kw("Tower-PC, Tower, Rechner, Computer, PC, Büro", "tower PC, tower, computer, PC, desktop, office",
                 "PC de torre, torre, ordenador, computadora, oficina", "PC tower, tower, computer, PC, ufficio",
                 "PC tour, tour, ordinateur, unité centrale, bureau"),
              "Tower-PC (SH-169): schmales Gehäuse mit rundem Loch für den Lüfter, darin das Lüfterrad; vorn die Blende,\n"
              "je eine Fuge.", 200, 450)
    m.area(m.rect(0, (45, .5), 200, 450) + m.ell(100, 300, 62, j=-1), comment="Gehäuse mit Loch für den Lüfter")
    m.area(m.ell(100, 300, 62), comment="Lüfterrad")
    m.box(0, 0, 200, (45, -.5), comment="Blende")
    return m


def overhead_projector():
    m = Piece("overhead_projector", "Overhead projector",
              kw("Overheadprojektor", "Overhead projector", "Retroproyector", "Lavagna luminosa", "Rétroprojecteur"),
              kw("Overheadprojektor in Draufsicht, maßstäblich: das Grundgerät mit der Glasfläche, hinten die Säule, der Arm und über "
                 "der Glasfläche der Kopf mit dem Objektiv; die Größe steht in den Shape-Daten.",
                 "Overhead projector in top view, to scale: the base with its glass stage, the column behind, the arm and above the "
                 "stage the head with its lens; the size is in the shape data.",
                 "Retroproyector en planta, a escala: la base con la superficie de vidrio, detrás la columna, el brazo y sobre el "
                 "vidrio el cabezal con el objetivo; el tamaño está en los datos de la forma.",
                 "Lavagna luminosa in pianta, in scala: la base con il piano di vetro, dietro la colonna, il braccio e sopra il "
                 "vetro la testa con l'obiettivo; le dimensioni sono nei dati della forma.",
                 "Rétroprojecteur vu de dessus, à l'échelle : le socle avec sa vitre, la colonne derrière, le bras et au-dessus de la "
                 "vitre la tête avec l'objectif ; la taille est dans les données de la forme."),
              kw("Overheadprojektor, Tageslichtprojektor, Polylux, Folie, Präsentation, Schule",
                 "overhead projector, OHP, transparency, slide, presentation, school",
                 "retroproyector, proyector de transparencias, transparencia, presentación, escuela",
                 "lavagna luminosa, proiettore per lucidi, lucido, presentazione, scuola",
                 "rétroprojecteur, transparent, projecteur, présentation, école"),
              "Overheadprojektor (SH-169): das Grundgerät als Rahmen um die Glasfläche (hinten offen für den Arm), die\n"
              "Glasfläche rings um Kopf und Arm, der Kopf mit dem Objektiv (Loch und Scheibe), der Arm bis zur Säule hinten,\n"
              "je eine Fuge.", 450, 650)
    # stage 45..405 x 60..420, head 115..335 x 150..350, arm 185..265 up to the column at 560
    m.area(m.poly([(0, 0), (450, 0), (450, 500), ((265, .5), 500), ((265, .5), (420, .5)), ((405, .5), (420, .5)), ((405, .5), (60, -.5)),
                   ((45, -.5), (60, -.5)), ((45, -.5), (420, .5)), ((185, -.5), (420, .5)), ((185, -.5), 500), (0, 500)]),
           comment="Grundgerät (Rahmen um die Glasfläche, hinten offen für den Arm)")
    m.area(m.poly([((45, .5), (60, .5)), ((405, -.5), (60, .5)), ((405, -.5), (420, -.5)), ((265, .5), (420, -.5)), ((265, .5), (350, .5)),
                   ((335, .5), (350, .5)), ((335, .5), (150, -.5)), ((115, -.5), (150, -.5)), ((115, -.5), (350, .5)),
                   ((185, -.5), (350, .5)), ((185, -.5), (420, -.5)), ((45, .5), (420, -.5))]), comment="Glasfläche")
    m.area(m.rect((115, .5), (150, .5), (335, -.5), (350, -.5)) + m.ell(225, 250, 35, j=-1), comment="Kopf mit Loch für das Objektiv")
    m.area(m.ell(225, 250, 35), comment="Objektiv")
    m.box((185, .5), (350, .5), (265, -.5), (560, -.5), comment="Arm")
    m.box(170, (560, .5), 280, 650, comment="Säule")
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
        arms = [[(170, f), (290, f), (225, 0), (125, 0)],
                [(310, f), (430, f), (475, 0), (375, 0)],
                [(15, cy - 420), ((80, -1), cy - 420), ((80, -1), cy - 100), (15, cy - 100)],
                [((520, 1), cy - 420), (585, cy - 420), (585, cy - 100), ((520, 1), cy - 100)]]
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
                     "hombre trabajando, hombre, persona, puesto de trabajo, oficina", "uomo al lavoro, uomo, persona, postazione, ufficio",
                     "homme au travail, homme, personne, poste de travail, bureau"),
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
                     "mujer caminando, mujer, persona, gente, circulación", "donna che cammina, donna, persona, gente, percorso",
                     "femme qui marche, femme, personne, gens, circulation"),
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
                 "billar, mesa de billar, billar americano, ocio, juego", "biliardo, tavolo da biliardo, biliardo americano, tempo libero, gioco", "billard, table de billard, billard américain, loisirs, jeu"),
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
                 "futbolín, fútbol de mesa, ocio, juego, sala de juegos", "calcio balilla, biliardino, tempo libero, gioco, sala giochi", "baby-foot, football de table, loisirs, jeu, salle de jeux"),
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
                 "papelera redonda, papelera, basura, residuos, oficina", "cestino rotondo, cestino, rifiuti, pattumiera, ufficio", "corbeille ronde, corbeille, poubelle, déchets, bureau"),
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
                 "lámpara de escritorio, flexo, lámpara, luz, oficina", "lampada da scrivania, lampada, luce, illuminazione, ufficio", "lampe de bureau, lampe, lumière, éclairage, bureau"),
              "Schreibtischlampe (SH-173): Fuß links, Arm, Schirm rechts, je eine Fuge.", 520, 180, size=None)
    m.box(0, 15, 150, 165, comment="Fuß")
    m.box((150, 1), 78, (370, -1), 102, comment="Arm")
    m.area(m.poly([(370, 50), (520, 0), (520, 180), (370, 130)]), comment="Schirm")
    return m


def whiteboard():
    m = Piece("whiteboard", "Whiteboard", kw("Tafel", "Whiteboard", "Pizarra", "Lavagna", "Tableau blanc"),
              kw("Wandtafel (Whiteboard) in Draufsicht, maßstäblich: die Tafel an der Wand, davor die Ablageleiste; Länge und Dicke "
                 "stehen in den Shape-Daten.",
                 "Wall whiteboard in top view, to scale: the board on the wall, the marker tray in front; length and thickness are "
                 "in the shape data.",
                 "Pizarra blanca de pared en planta, a escala: la pizarra en la pared, delante la bandeja para rotuladores; la "
                 "longitud y el espesor están en los datos de la forma.",
                 "Lavagna bianca a parete in pianta, in scala: la lavagna sul muro, davanti la vaschetta portapennarelli; lunghezza "
                 "e spessore sono nei dati della forma.",
                 "Tableau blanc mural vu de dessus, à l'échelle : le tableau au mur, l'auget devant ; la longueur et l'épaisseur "
                 "sont dans les données de la forme."),
              kw("Tafel, Whiteboard, Wandtafel, Schreibtafel, Besprechung, Schule", "whiteboard, board, wall board, marker board, meeting, school",
                 "pizarra, pizarra blanca, pizarra de pared, reunión, escuela", "lavagna, lavagna bianca, lavagna a parete, riunione, scuola",
                 "tableau blanc, tableau, tableau mural, réunion, école"),
              "Tafel (SH-173): die Tafel an der Wand (hinten), davor die Ablageleiste als Rahmen mit der Rinne als Loch,\n"
              "eine Fuge.", 1800, 100, size=("Length", "Thickness"))
    m.box(0, (55, .5), 1800, 100, comment="Tafel")
    m.area(m.rect(120, 0, 1680, (55, -.5)) + m.rect(150, 14, 1650, 38), comment="Ablageleiste mit Rinne")
    return m


def table_lamp():
    m = Piece("table_lamp", "Table lamp", kw("Tischlampe", "Table lamp", "Lámpara de mesa", "Lampada da tavolo", "Lampe de table"),
              kw("Tischlampe in Draufsicht, maßstäblich: der runde Schirm, in seiner Öffnung der Schirmträger mit vier Streben; der "
                 "Durchmesser steht in den Shape-Daten.",
                 "Table lamp in top view, to scale: the round shade, in its opening the shade holder with four struts; the diameter "
                 "is in the shape data.",
                 "Lámpara de mesa en planta, a escala: la pantalla redonda, en su abertura el soporte de la pantalla con cuatro "
                 "varillas; el diámetro está en los datos de la forma.",
                 "Lampada da tavolo in pianta, in scala: il paralume rotondo, nella sua apertura il portaparalume a quattro bracci; "
                 "il diametro è nei dati della forma.",
                 "Lampe de table vue de dessus, à l'échelle : l'abat-jour rond, dans son ouverture le support d'abat-jour à quatre "
                 "branches ; le diamètre est dans les données de la forme."),
              kw("Tischlampe, Lampe, Leuchte, Nachttischlampe, Licht, Büro", "table lamp, lamp, light, bedside lamp, lighting, office",
                 "lámpara de mesa, lámpara, luz, iluminación, oficina", "lampada da tavolo, lampada, luce, abat-jour, illuminazione",
                 "lampe de table, lampe, luminaire, lampe de chevet, éclairage"),
              "Tischlampe (SH-173): der Schirm als Ring, in seiner oberen Öffnung der Schirmträger: die Kappe in der Mitte und\n"
              "vier Streben über Kreuz, je eine Fuge (anders als die Stehlampe von Innen).", 350, 350, size="Diameter", cap=0.04)
    c, r0, r1 = 175, 28, 135
    m.area(m.ell(c, c, 175) + m.ell(c, c, r1), comment="Schirm")
    m.area(m.ell(c, c, r0), comment="Kappe")
    for k in range(4):
        a = math.radians(45 + 90 * k)
        u, v = math.cos(a), math.sin(a)
        m.area(m.poly(bar(m, (c + u * r0, c + v * r0), (c + u * r1, c + v * r1), 11, ("sq", 1), ("sq", 1))),
               comment="Streben" if k == 0 else None)
    return m


def square_waste_bin():
    m = Piece("square_waste_bin", "Square waste bin", kw("Quadratischer Abfalleimer", "Square waste bin", "Papelera cuadrada",
                                                         "Cestino quadrato", "Corbeille carrée"),
              kw("Quadratischer Papierkorb in Draufsicht, maßstäblich; die Größe steht in den Shape-Daten.",
                 "Square waste-paper bin in top view, to scale; the size is in the shape data.",
                 "Papelera cuadrada en planta, a escala; el tamaño está en los datos de la forma.",
                 "Cestino quadrato in pianta, in scala; le dimensioni sono nei dati della forma.",
                 "Corbeille carrée vue de dessus, à l'échelle ; la taille est dans les données de la forme."),
              kw("Quadratischer Abfalleimer, Papierkorb, Mülleimer, Abfall, Büro", "square waste bin, waste-paper basket, trash can, bin, office",
                 "papelera cuadrada, papelera, basura, residuos, oficina", "cestino quadrato, cestino, rifiuti, pattumiera, ufficio",
                 "corbeille carrée, corbeille, poubelle, déchets, bureau"),
              "Quadratischer Abfalleimer (SH-173): der Rand als Rahmen.", 300, 300)
    m.area(m.rect(0, 0, 300, 300) + m.rect(22, 22, 278, 278), comment="Rand")
    return m


def coat_stand():
    m = Piece("coat_stand", "Coat stand", kw("Garderobenständer", "Coat stand", "Perchero", "Appendiabiti", "Portemanteau"),
              kw("Frei stehender Garderobenständer in Draufsicht, maßstäblich: oben die Mittelsäule mit vier Haken, darunter die "
                 "vier Füße; der Durchmesser steht in den Shape-Daten.",
                 "Free-standing coat stand in top view, to scale: the central pole with four hooks, below it the four feet; the "
                 "diameter is in the shape data.",
                 "Perchero de pie en planta, a escala: el poste central con cuatro ganchos, debajo las cuatro patas; el diámetro "
                 "está en los datos de la forma.",
                 "Appendiabiti a stelo in pianta, in scala: il palo centrale con quattro ganci, sotto i quattro piedi; il diametro "
                 "è nei dati della forma.",
                 "Portemanteau sur pied vu de dessus, à l'échelle : le mât central avec quatre patères, dessous les quatre pieds ; "
                 "le diamètre est dans les données de la forme."),
              kw("Garderobenständer, Kleiderständer, Kleiderhaken, Garderobe, Mantel, Büro",
                 "coat stand, coat rack, hat stand, coat hook, cloakroom, office",
                 "perchero, perchero de pie, colgador, guardarropa, abrigo", "appendiabiti, attaccapanni, appendiabiti a stelo, "
                 "guardaroba, cappotto", "portemanteau, portemanteau sur pied, patère, vestiaire, manteau"),
              "Garderobenständer (SH-173, Visio: „Kleiderhaken“): die Mittelsäule (Kreis), vier Haken über Eck und darunter\n"
              "vier längere Füße längs der Achsen, je eine Fuge.  Deutung: Visios „Kleiderhaken“ als frei stehender\n"
              "Garderobenständer.", 500, 500, size="Diameter", cap=0.04)
    c = 250
    m.area(m.ell(c, c, 60), comment="Mittelsäule")
    for k in range(4):
        a = math.radians(45 + 90 * k)
        u, v = math.cos(a), math.sin(a)
        m.area(m.poly(bar(m, (c + u * 60, c + v * 60), (c + u * 195, c + v * 195), 18, ("sq", 1))),
               comment="Haken" if k == 0 else None)
    for k in range(4):
        a = math.radians(90 * k)
        u, v = math.cos(a), math.sin(a)
        m.area(m.poly(bar(m, (c + u * 70, c + v * 70), (c + u * 250, c + v * 250), (24, 16), ("sq", 1))),
               comment="Füße" if k == 0 else None)
    return m


def pinboard():
    m = Piece("pinboard", "Pinboard", kw("Pinnwand", "Pinboard", "Tablón de corcho", "Bacheca", "Tableau d'affichage"),
              kw("Pinnwand an der Wand in Draufsicht, maßstäblich: der Rahmen, darin die Korkplatte; Länge und Dicke stehen in den "
                 "Shape-Daten.",
                 "Wall pinboard in top view, to scale: the frame with the cork board inside; length and thickness are in the shape data.",
                 "Tablón de corcho de pared en planta, a escala: el marco con la plancha de corcho dentro; la longitud y el espesor "
                 "están en los datos de la forma.",
                 "Bacheca a parete in pianta, in scala: la cornice con il pannello di sughero; lunghezza e spessore sono nei dati "
                 "della forma.",
                 "Tableau d'affichage mural vu de dessus, à l'échelle : le cadre avec le panneau de liège ; la longueur et l'épaisseur "
                 "sont dans les données de la forme."),
              kw("Pinnwand, Pinbrett, Korkwand, Aushang, Notizen, Büro", "pinboard, bulletin board, corkboard, notice board, notes, office",
                 "tablón de corcho, tablón de anuncios, corcho, avisos, oficina", "bacheca, bacheca di sughero, sughero, avvisi, ufficio",
                 "tableau d'affichage, tableau en liège, liège, affichage, bureau"),
              "Pinnwand (SH-173, Visio: „Pinbrett“): Rahmen mit Loch, darin die Korkplatte, eine Fuge.", 1200, 40,
              size=("Length", "Thickness"))
    m.area(m.rect(0, 0, 1200, 40) + m.rect(25, 9, 1175, 31), comment="Rahmen")
    m.box((25, 1), (9, 1), (1175, -1), (31, -1), comment="Korkplatte")
    return m


# ---- people (person() above): the postures standing, working, waiting, relaxing and walking

def standing_woman():
    return person("standing_woman", "Standing woman", kw("Stehende Frau", "Standing woman", "Mujer de pie", "Donna in piedi", "Femme debout"),
                  kw("Frau von oben im Stehen, die Arme an den Seiten; maßstäblich.",
                     "Woman from above, standing, her arms at her sides; to scale.",
                     "Mujer vista desde arriba, de pie, con los brazos a los lados; a escala.",
                     "Donna vista dall'alto, in piedi, con le braccia lungo i fianchi; in scala.",
                     "Femme vue de dessus, debout, les bras le long du corps ; à l'échelle."),
                  kw("Stehende Frau, Frau, Person, Mensch, stehen, Büro", "standing woman, woman, person, people, standing, office",
                     "mujer de pie, mujer, persona, gente, oficina", "donna in piedi, donna, persona, gente, ufficio",
                     "femme debout, femme, personne, gens, bureau"),
                  "Stehende Frau (SH-173): Schultern, Kopf (länger nach hinten), die Arme an den Seiten.", True, "standing")


def working_woman():
    return person("working_woman", "Working woman", kw("Arbeitende Frau", "Working woman", "Mujer trabajando", "Donna al lavoro",
                                                       "Femme au travail"),
                  kw("Frau von oben, die Arme nach vorn auf dem Tisch; maßstäblich.", "Woman from above, her arms forward on the desk; to scale.",
                     "Mujer vista desde arriba, los brazos hacia delante sobre la mesa; a escala.",
                     "Donna vista dall'alto, le braccia in avanti sul tavolo; in scala.",
                     "Femme vue de dessus, les bras en avant sur le bureau ; à l'échelle."),
                  kw("Arbeitende Frau, Frau, Person, Mensch, Arbeitsplatz, Büro", "working woman, woman, person, people, workplace, office",
                     "mujer trabajando, mujer, persona, puesto de trabajo, oficina", "donna al lavoro, donna, persona, postazione, ufficio",
                     "femme au travail, femme, personne, poste de travail, bureau"),
                  "Arbeitende Frau (SH-173): Schultern, Kopf (länger nach hinten), beide Arme nach vorn.", True, "working")


def waiting_woman():
    return person("waiting_woman", "Waiting woman", kw("Wartende Frau", "Waiting woman", "Mujer esperando", "Donna in attesa",
                                                       "Femme qui attend"),
                  kw("Frau von oben, wartend mit verschränkten Armen; maßstäblich.", "Woman from above, waiting with her arms folded; to scale.",
                     "Mujer vista desde arriba, esperando con los brazos cruzados; a escala.",
                     "Donna vista dall'alto, in attesa con le braccia conserte; in scala.",
                     "Femme vue de dessus, qui attend les bras croisés ; à l'échelle."),
                  kw("Wartende Frau, Frau, Person, Mensch, warten, Wartebereich", "waiting woman, woman, person, people, waiting, waiting area",
                     "mujer esperando, mujer, persona, espera, sala de espera", "donna in attesa, donna, persona, attesa, sala d'attesa",
                     "femme qui attend, femme, personne, attente, salle d'attente"),
                  "Wartende Frau (SH-173): Schultern, Kopf (länger nach hinten), davor die verschränkten Arme.", True, "waiting")


def relaxing_woman():
    return person("relaxing_woman", "Relaxing woman", kw("Sich entspannende Frau", "Relaxing woman", "Mujer relajándose",
                                                         "Donna che si rilassa", "Femme qui se détend"),
                  kw("Frau von oben, zurückgelehnt sitzend, die Beine ausgestreckt, die Unterarme auf den Armlehnen; maßstäblich.",
                     "Woman from above, sitting leaning back, her legs stretched out, her forearms on the armrests; to scale.",
                     "Mujer vista desde arriba, sentada y recostada, con las piernas estiradas y los antebrazos en los reposabrazos; a escala.",
                     "Donna vista dall'alto, seduta e appoggiata all'indietro, le gambe distese, gli avambracci sui braccioli; in scala.",
                     "Femme vue de dessus, assise et renversée en arrière, les jambes allongées, les avant-bras sur les accoudoirs ; "
                     "à l'échelle."),
                  kw("Sich entspannende Frau, Frau, Person, Mensch, sitzen, entspannen, Pause",
                     "relaxing woman, woman, person, people, sitting, relaxing, break",
                     "mujer relajándose, mujer, persona, sentada, descanso", "donna che si rilassa, donna, persona, seduta, relax, pausa",
                     "femme qui se détend, femme, personne, assise, détente, pause"),
                  "Sich entspannende Frau (SH-173): zurückgelehnt sitzend: Schultern, Kopf (länger nach hinten), die Beine nach\n"
                  "vorn ausgestreckt, die Unterarme seitlich auf den Armlehnen.", True, "relaxing")


def walking_man():
    return person("walking_man", "Walking man", kw("Gehender Mann", "Walking man", "Hombre caminando", "Uomo che cammina",
                                                   "Homme qui marche"),
                  kw("Mann von oben im Gehen, ein Arm vorn, einer hinten; maßstäblich.",
                     "Man from above, walking, one arm forward, one back; to scale.",
                     "Hombre visto desde arriba, caminando, un brazo delante y otro detrás; a escala.",
                     "Uomo visto dall'alto mentre cammina, un braccio avanti e uno indietro; in scala.",
                     "Homme vu de dessus en marche, un bras devant, un derrière ; à l'échelle."),
                  kw("Gehender Mann, Mann, Person, Mensch, gehen, Verkehrsweg", "walking man, man, person, people, walking, circulation",
                     "hombre caminando, hombre, persona, gente, circulación", "uomo che cammina, uomo, persona, gente, percorso",
                     "homme qui marche, homme, personne, gens, circulation"),
                  "Gehender Mann (SH-173): Schultern, Kopf, ein Arm vorn, einer hinten.", False, "walking")


def standing_man():
    return person("standing_man", "Standing man", kw("Stehender Mann", "Standing man", "Hombre de pie", "Uomo in piedi", "Homme debout"),
                  kw("Mann von oben im Stehen, die Arme an den Seiten; maßstäblich.",
                     "Man from above, standing, his arms at his sides; to scale.",
                     "Hombre visto desde arriba, de pie, con los brazos a los lados; a escala.",
                     "Uomo visto dall'alto, in piedi, con le braccia lungo i fianchi; in scala.",
                     "Homme vu de dessus, debout, les bras le long du corps ; à l'échelle."),
                  kw("Stehender Mann, Mann, Person, Mensch, stehen, Büro", "standing man, man, person, people, standing, office",
                     "hombre de pie, hombre, persona, gente, oficina", "uomo in piedi, uomo, persona, gente, ufficio",
                     "homme debout, homme, personne, gens, bureau"),
                  "Stehender Mann (SH-173): Schultern, Kopf, die Arme an den Seiten.", False, "standing")


def waiting_man():
    return person("waiting_man", "Waiting man", kw("Wartender Mann", "Waiting man", "Hombre esperando", "Uomo in attesa", "Homme qui attend"),
                  kw("Mann von oben, wartend mit verschränkten Armen; maßstäblich.", "Man from above, waiting with his arms folded; to scale.",
                     "Hombre visto desde arriba, esperando con los brazos cruzados; a escala.",
                     "Uomo visto dall'alto, in attesa con le braccia conserte; in scala.",
                     "Homme vu de dessus, qui attend les bras croisés ; à l'échelle."),
                  kw("Wartender Mann, Mann, Person, Mensch, warten, Wartebereich", "waiting man, man, person, people, waiting, waiting area",
                     "hombre esperando, hombre, persona, espera, sala de espera", "uomo in attesa, uomo, persona, attesa, sala d'attesa",
                     "homme qui attend, homme, personne, attente, salle d'attente"),
                  "Wartender Mann (SH-173): Schultern, Kopf, davor die verschränkten Arme.", False, "waiting")


def relaxing_man():
    return person("relaxing_man", "Relaxing man", kw("Sich entspannender Mann", "Relaxing man", "Hombre relajándose",
                                                     "Uomo che si rilassa", "Homme qui se détend"),
                  kw("Mann von oben, zurückgelehnt sitzend, die Beine ausgestreckt, die Unterarme auf den Armlehnen; maßstäblich.",
                     "Man from above, sitting leaning back, his legs stretched out, his forearms on the armrests; to scale.",
                     "Hombre visto desde arriba, sentado y recostado, con las piernas estiradas y los antebrazos en los reposabrazos; a escala.",
                     "Uomo visto dall'alto, seduto e appoggiato all'indietro, le gambe distese, gli avambracci sui braccioli; in scala.",
                     "Homme vu de dessus, assis et renversé en arrière, les jambes allongées, les avant-bras sur les accoudoirs ; "
                     "à l'échelle."),
                  kw("Sich entspannender Mann, Mann, Person, Mensch, sitzen, entspannen, Pause",
                     "relaxing man, man, person, people, sitting, relaxing, break",
                     "hombre relajándose, hombre, persona, sentado, descanso", "uomo che si rilassa, uomo, persona, seduto, relax, pausa",
                     "homme qui se détend, homme, personne, assis, détente, pause"),
                  "Sich entspannender Mann (SH-173): zurückgelehnt sitzend: Schultern, Kopf, die Beine nach vorn ausgestreckt,\n"
                  "die Unterarme seitlich auf den Armlehnen.", False, "relaxing")


# ---- large plants: the P2 plants of make_furniture.py, larger

def _large(m, file, name_u, names, prompts, keywords, comment, size):
    m.file, m.name_u, m.names, m.prompts, m.keywords, m.comment = file, name_u, names, prompts, keywords, comment
    m.cells(Width=(pc.mm(size), pc.inch(size / 25.4)), Height=(pc.mm(size), pc.inch(size / 25.4)))
    return m


def large_palm():
    return _large(fur.palm(), "large_palm", "Large palm", kw("Große Palme", "Large palm", "Palmera grande", "Palma grande", "Grand palmier"),
                  kw("Große Zimmerpalme in Draufsicht (Ø 140 cm): Topf und Wedel.", "Large indoor palm in top view (Ø 140 cm): pot and fronds.",
                     "Palmera de interior grande en planta (Ø 140 cm): maceta y hojas.",
                     "Palma da interno grande in pianta (Ø 140 cm): vaso e fronde.",
                     "Grand palmier d'intérieur vu de dessus (Ø 140 cm) : pot et palmes."),
                  kw("Große Palme, Palme, Pflanze, Topfpflanze, Grün, Dekoration", "large palm, palm, plant, pot plant, green, decoration",
                     "palmera grande, palmera, planta, maceta, decoración", "palma grande, palma, pianta, pianta in vaso, decorazione",
                     "grand palmier, palmier, plante, plante en pot, décoration"),
                  "Große Palme (SH-173): die Palme aus furniture (SH-192) mit Ø 140 statt 90 cm: acht spitze Wedel als ein Stern\n"
                  "um den runden Topf (Loch in der Mitte).", 1400)


def large_leafy_plant():
    return _large(fur.leaf_plant(), "large_leafy_plant", "Large leafy plant",
                  kw("Große Blattpflanze", "Large leafy plant", "Planta de hojas grande", "Pianta da foglia grande", "Grande plante verte"),
                  kw("Große Topfpflanze mit breiten Blättern in Draufsicht (Ø 110 cm).", "Large pot plant with broad leaves in top view (Ø 110 cm).",
                     "Planta grande en maceta con hojas anchas en planta (Ø 110 cm).",
                     "Pianta grande in vaso con foglie larghe in pianta (Ø 110 cm).",
                     "Grande plante en pot à larges feuilles vue de dessus (Ø 110 cm)."),
                  kw("Großes Blatt, Große Blattpflanze, Blattpflanze, großblättrig, Pflanze, Topfpflanze, Grün",
                     "large leafy plant, leafy plant, large leaves, plant, pot plant, green, decoration",
                     "planta de hojas grande, planta de hojas, planta, maceta, decoración",
                     "pianta da foglia grande, pianta da foglia, pianta, pianta in vaso, decorazione",
                     "grande plante verte, plante verte, plante, plante en pot, décoration"),
                  "Große Blattpflanze (SH-173, Visio: „Großes Blatt“): die Blattpflanze aus furniture (SH-192) mit Ø 110 statt\n"
                  "70 cm: sieben Blätter (je zwei Kreisbögen) strahlenförmig um den runden Topf, nebeneinander ohne Überlappung.",
                  1100)


def large_flowering_plant():
    return _large(fur.flowering_plant(), "large_flowering_plant", "Large flowering plant",
                  kw("Große Blühpflanze", "Large flowering plant", "Planta con flores grande", "Pianta fiorita grande", "Grande plante fleurie"),
                  kw("Große blühende Topfpflanze in Draufsicht (Ø 100 cm).", "Large flowering pot plant in top view (Ø 100 cm).",
                     "Planta con flores grande en maceta en planta (Ø 100 cm).", "Pianta fiorita grande in vaso in pianta (Ø 100 cm).",
                     "Grande plante fleurie en pot vue de dessus (Ø 100 cm)."),
                  kw("Große Blüte, Große Blühpflanze, Blühpflanze, Blume, Pflanze, Topfpflanze, Dekoration",
                     "large flowering plant, flowering plant, flower, plant, pot plant, decoration",
                     "planta con flores grande, planta con flores, flor, planta, maceta, decoración",
                     "pianta fiorita grande, pianta fiorita, fiore, pianta, pianta in vaso, decorazione",
                     "grande plante fleurie, plante fleurie, fleur, plante, plante en pot, décoration"),
                  "Große Blühpflanze (SH-173, Visio: „Große Blüte“): die Blühpflanze aus furniture (SH-192) mit Ø 100 statt\n"
                  "60 cm: eine Blüte aus sieben gleichen Kreisen (Mitte und sechs ringsum), je eine Fuge.", 1000)

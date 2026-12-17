# sym_video2.py -- (JD45) SH-211 Videoüberwachung, the rest after the probe sheet (sym_video.py): video motion
# detector, light barrier, window contact, pressure mat, video switchers, viewer, multiplexer, control keyboard
# and the cable.
#
# Own plan symbols in paper size like the first part (sym_video.detector, common.paper): outlines without
# fill, marks filled in the line colour (line from the connector list, so they show in every design), the wall
# at the bottom, the name (Prop.Name) under the symbol; the video equipment as filled housings with an opening
# like the recorder and the monitor.  The light barrier is one 1D master in real length like the beam smoke
# detector of SH-163 (see the head of sym_fire2.py): transmitter and receiver in paper size at the ends, the beam
# dashed as geometry.  The cable is a 1D line in paper size like the wiring of JD31 (make_install.wiring).

import math

from common import kw, more, props, prop, q, P, R, C, path, box, arc_pts, poly, W, H, LANGS, S_CELL, PC
from sym_video import detector, VIDEO_KW, NAME, NAME_TIP
from sym_fire2 import dashes, beam_text, disc, band, BEAM_ENDS, TEXT

Master = PC.Master

PAPER_LINE = dict(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", QuickStyleFillMatrix="100",
                  QuickStyleFontMatrix="1", FillForegnd="LineColor", FillBkgnd="LineColor", ShdwPattern="0")


def outline(m, rows, comment):
    m.geom(rows, nofill=True, comment=comment)


def housing(m, w, h, frame=0.7):
    """an equipment housing as a filled frame (frame mm thick) round an opening, w x h mm, 2 % margin left and right"""
    x0, x1 = 0.02, 0.98
    y0, y1 = 0.1, 0.9
    fx, fy = frame / w, frame / h
    m.geom(R(x0, y0, x1, y1, [box(x0 + fx, y0 + fy, x1 - fx, y1 - fy)]), comment="Gehäuse (Rahmen um eine Öffnung)")


# ------------------------------------------------------------------------------- detectors

def video_motion_detector():
    def draw(m):
        m.geom(R(0.38, 0.0, 0.62, 0.28), comment="Kamera an der Wand: Gehäuse")
        m.geom(P([(0.41, 0.32), (0.59, 0.32), (0.7, 0.48), (0.3, 0.48)]), comment="Objektiv in den Raum")
        rows = []
        for r in (0.2, 0.33, 0.46):
            rows += path(arc_pts(0.5, 0.46, r, r, 38, 142, 8))
        outline(m, rows, "drei Erfassungsbögen")
    return detector("video_motion_detector", "Video motion detector",
                    kw("Videobewegungsmelder", "Video motion detector", "Detector de movimiento por vídeo", "Rivelatore di movimento video",
                       "Détecteur de mouvement vidéo"),
                    kw("Kamera, deren Bildauswertung Bewegung meldet; die Wand unten.", "camera whose image analysis reports motion; the wall at the bottom.",
                       "cámara cuyo análisis de imagen detecta movimiento.", "telecamera la cui analisi d'immagine rileva il movimento.",
                       "caméra dont l'analyse d'image détecte le mouvement."),
                    kw("Videobewegungsmelder, VMD, Videoanalyse, Bewegung", "video motion detector, VMD, video analytics, motion",
                       "detector de movimiento por vídeo, VMD, análisis de vídeo", "rivelatore di movimento video, VMD, analisi video",
                       "détection de mouvement vidéo, VMD, analyse vidéo"),
                    "Videobewegungsmelder (SH-211): unten an der Wand eine Kamera (Gehäuse und Objektiv in den Raum, nebeneinander mit\n"
                    "Fuge), darüber drei Erfassungsbögen wie beim Bewegungsmelder.", draw, tag="VMD1")


def photo_beam():
    names = kw("Lichtschranke", "Photoelectric beam", "Barrera fotoeléctrica", "Barriera fotoelettrica", "Barrière photoélectrique")
    what = kw("Sender und Empfänger mit dem Strahl in echter Länge; ziehen Sie die Enden an die beiden Wände.",
              "transmitter and receiver with the beam in real length; drag the ends to the two walls.",
              "emisor y receptor con el haz a longitud real; arrastre los extremos a las dos paredes.",
              "trasmettitore e ricevitore con il raggio in lunghezza reale; trascinare le estremità sulle due pareti.",
              "émetteur et récepteur avec le faisceau en longueur réelle ; tirez les extrémités sur les deux murs.")
    keys = kw("Lichtschranke, Infrarot-Lichtschranke, Bistatischer Strahlensensor, Sender, Empfänger",
              "photoelectric beam, infrared beam, bistatic beam sensor, transmitter, receiver",
              "barrera fotoeléctrica, barrera de infrarrojos, emisor, receptor", "barriera fotoelettrica, barriera a infrarossi, trasmettitore",
              "barrière photoélectrique, barrière infrarouge, émetteur, récepteur")
    m = Master("photo_beam", "Photoelectric beam", names, {l: f"{names[l]}: {what[l]}" for l in LANGS}, more(keys, VIDEO_KW),
               comment="Lichtschranke (SH-211; Visio: „Bistatischer Strahlensens.“): 1D-Master in echter Länge (Masterseite 1:50, 6 m) wie\n"
                       "der linienförmige Rauchmelder von SH-163; die Enden an den Wänden, Sender und Empfänger in Papiergröße (Gehäuse\n"
                       "3 x 6 mm, User.S) innen an den Enden, der Sender mit einem Dreieck zum Empfänger, der Empfänger mit einer zum\n"
                       "Strahl offenen Klammer; dazwischen der Strahl gestrichelt als Geometrie (Striche 1,25 mm alle 2,5 mm auf dem\n"
                       "Papier, auf langen Strahlen länger).",
               text=TEXT, scale="1:50", line_style="Connector", fill_style="Normal", text_style="Normal")
    m.kind = "paper"
    m.cells(**BEAM_ENDS)
    m.cells(**PAPER_LINE)
    beam_text(m)
    m.user([S_CELL, ("R", "3 mm*User.S", "0.12 in*User.S", "halbe Breite der Gehäuse auf dem Papier (Tiefe = R)"),
            ("Pd", "MAX(2.5 mm*User.S,(Width-User.R*2)/60)", "MAX(0.1 in*User.S,(Width-User.R*2)/60)",
             "Strichabstand: 2,5 mm auf dem Papier, auf langen Strahlen ein Sechzigstel")])
    props(m, [prop("Name", 0, NAME, NAME_TIP, value=q("LS1"))])
    m.fields([{"value": "Prop.Name", "type": 0, "format": q("@")}])
    c = "Height*0.5"
    outline(m, poly([("0", "0"), ("User.R", "0"), ("User.R", "Height"), ("0", "Height")]), "Sender: Gehäuse")
    m.geom(poly([("User.R*0.18", f"{c}-User.R*0.5"), ("User.R*0.82", c), ("User.R*0.18", f"{c}+User.R*0.5")]), comment="Sender: Dreieck zum Empfänger")
    outline(m, poly([("Width-User.R", "0"), ("Width", "0"), ("Width", "Height"), ("Width-User.R", "Height")]), "Empfänger: Gehäuse")
    xs = ("Width-User.R*0.82", "Width-User.R*0.18", "Width-User.R*0.48")
    m.geom(poly([(xs[0], f"{c}-User.R*0.5"), (xs[1], f"{c}-User.R*0.5"), (xs[1], f"{c}+User.R*0.5"), (xs[0], f"{c}+User.R*0.5"),
                 (xs[0], f"{c}+User.R*0.24"), (xs[2], f"{c}+User.R*0.24"), (xs[2], f"{c}-User.R*0.24"), (xs[0], f"{c}-User.R*0.24")]),
           comment="Empfänger: Klammer, zum Strahl offen")
    outline(m, dashes("User.R", "Width-User.R", c), "Strahl: Striche als Geometrie")
    return m


def window(m):
    """a window in the wall at the bottom of the box: frame and glass"""
    outline(m, R(0.04, 0.0, 0.96, 0.28), "Fenster: Rahmen in der Wand")
    outline(m, path([(0.04, 0.14), (0.96, 0.14)]), "Glas")


def window_contact():
    def draw(m):
        window(m)
        m.geom(R(0.24, 0.36, 0.46, 0.5), comment="Magnetkontakt: Kontakt am Rahmen")
        m.geom(R(0.54, 0.36, 0.76, 0.5), comment="Magnet am Flügel (mit Fuge)")
        bell = [(0.3, 0.58), (0.7, 0.58), (0.64, 0.66), (0.63, 0.82), (0.58, 0.9), (0.5, 0.93), (0.42, 0.9), (0.37, 0.82), (0.36, 0.66)]
        m.geom(P(bell), comment="Glocke (Alarm)")
    return detector("window_contact", "Window with alarm contact",
                    kw("Fenster mit Alarmkontakt", "Window with alarm contact", "Ventana con contacto de alarma", "Finestra con contatto d'allarme",
                       "Fenêtre avec contact d'alarme"),
                    kw("Fenster mit Magnetkontakt, der beim Öffnen Alarm gibt; die Wand unten.",
                       "window with a magnetic contact that raises the alarm when it opens; the wall at the bottom.",
                       "ventana con contacto magnético que da la alarma al abrirse.", "finestra con contatto magnetico che dà l'allarme all'apertura.",
                       "fenêtre avec contact magnétique qui déclenche l'alarme à l'ouverture."),
                    kw("Fenster, Magnetkontakt, Öffnungsmelder, Alarmkontakt, Sicherheitsfenster", "window, magnetic contact, door contact, alarm contact",
                       "ventana, contacto magnético, alarma", "finestra, contatto magnetico, allarme", "fenêtre, contact magnétique, alarme"),
                    "Fenster mit Alarmkontakt (SH-211; Visio: „Sicherheitsf… m. Alarm“): unten das Fenster in der Wand (Rahmen und\n"
                    "Glas), darüber der Magnetkontakt (Kontakt und Magnet nebeneinander mit Fuge) und eine Glocke für den Alarm.",
                    draw, tag="M1")


def pressure_mat():
    def draw(m):
        outline(m, R(0.04, 0.04, 0.96, 0.42), "Matte")
        for k in range(6):
            x = 0.12 + k * 0.13
            m.geom(R(x, 0.1, x + 0.06, 0.36), comment="Rippen" if k == 0 else None)
        m.geom(P([(0.44, 0.96), (0.56, 0.96), (0.56, 0.68), (0.7, 0.68), (0.5, 0.5), (0.3, 0.68), (0.44, 0.68)]), comment="Pfeil: Druck von oben")
    return detector("pressure_mat", "Pressure mat",
                    kw("Trittmatte", "Pressure mat", "Alfombra de presión", "Tappeto a pressione", "Tapis contact"),
                    kw("Matte mit Schaltkontakt, die meldet, wenn jemand darauf tritt.", "mat with a switch contact that reports when someone steps on it.",
                       "alfombra con contacto que avisa cuando alguien la pisa.", "tappeto con contatto che segnala quando qualcuno lo calpesta.",
                       "tapis à contact qui signale quand quelqu'un marche dessus."),
                    kw("Trittmatte, Schaltmatte, Druckschalter, Kontaktmatte", "pressure mat, switch mat, pressure switch, contact mat",
                       "alfombra de presión, interruptor de presión", "tappeto a pressione, pedana sensibile", "tapis contact, tapis sensible"),
                    "Trittmatte (SH-211; Visio: „Druckschalter“): Matte (Umriss) mit sechs Rippen, darüber ein gefüllter Pfeil nach\n"
                    "unten für den Druck.", draw, tag="M1")


# ------------------------------------------------------------------------------- video equipment


def switcher_manual():
    def draw(m):
        housing(m, 12, 8)
        for k in range(4):
            x = 0.17 + k * 0.18
            m.geom(R(x, 0.4, x + 0.12, 0.6), comment="vier Wahltasten" if k == 0 else None)
    return detector("switcher_manual", "Manual video switcher",
                    kw("Videoumschalter, manuell", "Manual video switcher", "Conmutador de vídeo manual", "Commutatore video manuale",
                       "Commutateur vidéo manuel"),
                    kw("schaltet eine von mehreren Kameras von Hand auf den Monitor.", "puts one of several cameras on the monitor by hand.",
                       "conmuta a mano una de varias cámaras al monitor.", "commuta a mano una di più telecamere sul monitor.",
                       "commute à la main une caméra parmi plusieurs sur le moniteur."),
                    kw("Videoumschalter, Umschalter, Schalter manuell, Kreuzschiene", "video switcher, manual switcher, switch, matrix",
                            "conmutador de vídeo, conmutador manual", "commutatore video, commutatore manuale", "commutateur vidéo, commutateur manuel"),
                    "Videoumschalter, manuell (SH-211; Visio: „Schalter manuell“; Deutung: der Umschalter der Videoanlage, nicht ein\n"
                    "Lichtschalter): Gehäuse 12 x 8 mm (Rahmen 0,7 mm um eine Öffnung) mit vier Wahltasten.", draw, w=12, h=8, tag="SW1")


def switcher_auto():
    def draw(m):
        housing(m, 12, 8)
        k = 12 / 8  # y per x: circles in the 12 x 8 box
        m.geom(band(0.3, 0.5, 0.075, 0.115, 70, 328, 14, ry=k), comment="Umlaufpfeil (Folge): Bogen")
        pol = lambda r, a: (0.3 + r * math.cos(math.radians(a)), 0.5 + r * k * math.sin(math.radians(a)))  # noqa: E731
        m.geom(P([pol(0.05, 336), pol(0.14, 336), pol(0.095, 12)]), comment="Pfeilspitze (mit Fuge zum Bogen)")
        for j in range(2):
            x = 0.53 + j * 0.18
            m.geom(R(x, 0.4, x + 0.12, 0.6), comment="zwei Tasten" if j == 0 else None)
    return detector("switcher_auto", "Automatic video switcher",
                    kw("Videoumschalter, automatisch", "Automatic video switcher", "Conmutador de vídeo automático", "Commutatore video automatico",
                       "Commutateur vidéo automatique"),
                    kw("schaltet die Kameras nacheinander auf den Monitor (Folgeschaltung).", "puts the cameras on the monitor one after another (sequencing).",
                       "conmuta las cámaras al monitor una tras otra (secuencia).", "commuta le telecamere sul monitor in sequenza.",
                       "commute les caméras sur le moniteur l'une après l'autre (séquence)."),
                    kw("Videoumschalter, Folgeschalter, Schalter automatisch, Sequenzer", "video switcher, sequential switcher, automatic switcher, sequencer",
                            "conmutador secuencial, conmutador automático", "commutatore sequenziale, commutatore automatico",
                            "commutateur séquentiel, commutateur automatique"),
                    "Videoumschalter, automatisch (SH-211; Visio: „Schalter automatisch“; Deutung: der Folgeschalter der Videoanlage):\n"
                    "Gehäuse 12 x 8 mm mit einem Umlaufpfeil (Bogen und Spitze nebeneinander) und zwei Tasten.", draw, w=12, h=8, tag="SW1")


def viewer():
    def draw(m):
        m.geom(R(0.04, 0.1, 0.96, 0.9, [box(0.11, 0.1875, 0.89, 0.8125)]), comment="Bildschirm (Rahmen um die Bildfläche)")
        top = [(0.24 + 0.52 * i / 12, 0.5 + 0.19 * math.sin(math.pi * i / 12)) for i in range(13)]
        low = [(x, 1.0 - y) for x, y in reversed(top[1:-1])]
        m.geom(P(top + low, [disc(0.5, 0.5, 0.09, 0.1125)]), comment="Auge mit Pupille (Loch)")
        m.geom(C(0.5, 0.5, 0.045), comment="Iris (in der Pupille)")
    return detector("viewer", "Video viewer",
                    kw("Sichtgerät", "Video viewer", "Visor de vídeo", "Visualizzatore video", "Visionneuse vidéo"),
                    kw("Bildschirm zum Sichten der Bilder einer Kamera oder der Aufzeichnung.", "screen for viewing the pictures of a camera or the recording.",
                       "pantalla para ver las imágenes de una cámara o la grabación.", "schermo per visionare le immagini o la registrazione.",
                       "écran pour visionner les images d'une caméra ou l'enregistrement."),
                    kw("Sichtgerät, Sichtungsgerät, Sichtplatz, Bildschirm", "viewer, viewing station, display, screen", "visor, pantalla",
                            "visualizzatore, schermo", "visionneuse, écran"),
                    "Sichtgerät (SH-211; Visio: „Sichtungsg…“): Bildschirm 10 x 8 mm ohne Fuß (Rahmen um die Bildfläche), darin ein\n"
                    "Auge: Mandel mit runder Pupille als Loch und der Iris darin; Deutung: ein Gerät zum Sichten, vom Monitor durch\n"
                    "das Auge unterschieden.", draw, w=10, h=8, tag="SG1")


def multiplexer():
    def draw(m):
        housing(m, 12, 8)
        m.geom(P([(0.3, 0.3), (0.6, 0.4), (0.6, 0.6), (0.3, 0.7)]), comment="Trapez (Multiplexer), breit an den Eingängen")
        ins = []
        for y in (0.38, 0.5, 0.62):
            ins += path([(0.15, y), (0.27, y)])
        outline(m, ins, "drei Eingänge")
        outline(m, path([(0.63, 0.5), (0.84, 0.5)]), "ein Ausgang")
    return detector("multiplexer", "Video multiplexer",
                    kw("Video-Multiplexer", "Video multiplexer", "Multiplexor de vídeo", "Multiplexer video", "Multiplexeur vidéo"),
                    kw("führt mehrere Kamerabilder auf eine Leitung oder einen Bildschirm zusammen.",
                       "combines several camera pictures onto one line or screen.", "combina varias imágenes de cámara en una línea o pantalla.",
                       "combina più immagini di telecamera su una linea o uno schermo.", "combine plusieurs images de caméra sur une ligne ou un écran."),
                    kw("Multiplexer, MUX, Bildteiler, Quad", "multiplexer, MUX, quad splitter", "multiplexor, MUX, divisor de imagen",
                            "multiplexer, MUX, divisore", "multiplexeur, MUX, diviseur"),
                    "Video-Multiplexer (SH-211): Gehäuse 12 x 8 mm, darin das Trapez des Multiplexers (breit an den Eingängen) mit drei\n"
                    "Eingängen links und einem Ausgang rechts.", draw, w=12, h=8, tag="MUX1")


def video_keyboard():
    def draw(m):
        housing(m, 12, 8)
        for r in range(2):
            for c in range(4):
                x, y = 0.15 + c * 0.11, 0.35 + r * 0.19
                m.geom(R(x, y, x + 0.075, y + 0.1125), comment="acht Tasten" if r == c == 0 else None)
        k = 12 / 8
        m.geom(P(disc(0.74, 0.5, 0.115, 0.115 * k, 20), [disc(0.74, 0.5, 0.08, 0.08 * k, 20)]), comment="Joystick: Ring")
        m.geom(C(0.74, 0.5, 0.045), comment="Joystick: Knauf")
    return detector("video_keyboard", "Control keyboard",
                    kw("Bedientastatur", "Control keyboard", "Teclado de control", "Tastiera di comando", "Pupitre de commande"),
                    kw("Tastatur mit Joystick zum Wählen und Schwenken der Kameras.", "keyboard with a joystick for choosing and turning the cameras.",
                       "teclado con joystick para elegir y mover las cámaras.", "tastiera con joystick per scegliere e muovere le telecamere.",
                       "clavier avec joystick pour choisir et orienter les caméras."),
                    kw("Bedientastatur, Video-Tastatur, Joystick, Bedienpult", "control keyboard, video keyboard, joystick, control desk",
                            "teclado de control, joystick", "tastiera di comando, joystick", "pupitre de commande, clavier vidéo, joystick"),
                    "Bedientastatur (SH-211; Visio: „Video-Tasta…“): Gehäuse 12 x 8 mm mit acht Tasten (2 x 4) und einem Joystick\n"
                    "(Ring mit Knauf).", draw, w=12, h=8, tag="KB1")


# ------------------------------------------------------------------------------- the cable

def cable():
    names = kw("Kabelverbindung", "Cable connection", "Conexión por cable", "Collegamento via cavo", "Liaison câblée")
    what = kw("Kabel zwischen Kamera, Rekorder und Monitor; die Enden kleben an den Symbolen, die Bezeichnung über der Linie.",
              "cable between camera, recorder and monitor; the ends glue to the symbols, the label above the line.",
              "cable entre cámara, grabador y monitor; los extremos se pegan a los símbolos.",
              "cavo tra telecamera, registratore e monitor; le estremità si incollano ai simboli.",
              "câble entre caméra, enregistreur et moniteur ; les extrémités se collent aux symboles.")
    keys = kw("Kabel, Kabelverbindung, Videokabel, Leitung", "cable, cable connection, video cable, wiring", "cable, conexión, cable de vídeo",
              "cavo, collegamento, cavo video", "câble, liaison, câble vidéo")
    m = Master("cable", "Cable connection", names, {l: f"{names[l]}: {what[l]}" for l in LANGS}, more(keys, VIDEO_KW),
               comment="Kabelverbindung (SH-211): 1D-Linie in Papiermaß wie die Leitung von JD31 (make_install.wiring), die Linie aus der\n"
                       "Verbinder-Liste; an beiden Enden ein gefüllter Punkt (Anschluss, 1,2 mm), die Bezeichnung (Prop.Name, leer)\n"
                       "über der Mitte.",
               text=TEXT, line_style="Connector", fill_style="Normal", text_style="Normal")
    m.kind = "paper"
    m.cells(BeginX=("2.5 mm", "0.1 in"), BeginY=("2.5 mm", "0.1 in"), EndX=("42.5 mm", "1.7 in"), EndY=("2.5 mm", "0.1 in"), Height="0 mm")
    m.cells(**PAPER_LINE)
    m.cells(FillPattern="1", TxtPinX="Width*0.5", TxtPinY=("0.6 mm*User.S", "0.024 in*User.S"), TxtWidth=("30 mm*User.S", "1.2 in*User.S"),
            TxtHeight=("4 mm*User.S", "0.16 in*User.S"), TxtLocPinX="TxtWidth*0.5", TxtLocPinY="0", VerticalAlign="2",
            TxtAngle="IF(BITXOR(FlipX,FlipY),1,-1)*Angle")
    m.user([("S", "ThePage!DrawingScale/ThePage!PageScale", None, "Zeichnungs- zu Papiermaß"),
            ("Dr", "0.6 mm*User.S", "0.024 in*User.S", "Halbmesser der Anschlusspunkte")])
    m.chars([{"Size": "6 pt"}])
    props(m, [prop("Name", 0, kw("Bezeichnung", "Label", "Etiqueta", "Etichetta", "Repère"),
                   kw("Bezeichnung des Kabels (Nummer, Typ), der Text über der Linie", "Label of the cable (number, type), the text above the line",
                      "Etiqueta del cable (número, tipo)", "Etichetta del cavo (numero, tipo)", "Repère du câble (numéro, type)"), value=q(""))])
    m.fields([{"value": "Prop.Name", "type": 0, "format": q("@")}])
    outline(m, [PC.moveto("0", "0"), PC.lineto("Width", "0")], "das Kabel")
    m.geom([PC.ellipse("0", "0", "User.Dr", "User.Dr")], noline=True, comment="Anschluss am Anfang")
    m.geom([PC.ellipse("Width", "0", "User.Dr", "User.Dr")], noline=True, comment="Anschluss am Ende")
    return m


SYMBOLS = [video_motion_detector(), photo_beam(), window_contact(), pressure_mat(), switcher_manual(), switcher_auto(), viewer(), multiplexer(),
           video_keyboard(), cable()]

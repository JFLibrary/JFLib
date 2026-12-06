# sym_video.py -- (JD45) SH-211 Videoüberwachung, first part (the probe sheet): cameras with their field of
# view, detectors and video equipment.
#
# Cameras are real-size masters (1:50) like the WLAN coverage of JD34 (net_docs): the box is the field of
# view in real size from the shape data (Prop.Range, Prop.ViewAngle; Prop.ShowView hides it and shrinks the
# box to the camera), the camera itself a mark in paper size (part Camera, User.S) at the left middle; the
# shape turns about the camera (LocPin), so its angle is the camera's direction.  The field is a circular
# sector in the design's fill, translucent (a justified exception like JD34's plan section: the plan below
# stays visible).  Detectors and equipment are own plan symbols in paper size (common.paper).

from common import (kw, more, paper, real, symbol_text_below, props, prop, q, n, moveto, lineto, arcto, ellipse, P, R, C, E, F, path,
                    box, arc_pts, W, H, seg, add_user, part_cells, pieces_text, toggle_action, S_CELL)

VIDEO_KW = kw("Videoüberwachung, Video, Sicherheit, Sicherheitsplan", "video surveillance, CCTV, video, security, security plan",
              "videovigilancia, CCTV, vídeo, seguridad", "videosorveglianza, TVCC, video, sicurezza", "vidéosurveillance, vidéo, sécurité")

NAME = kw("Name", "Name", "Nombre", "Nome", "Nom")
NAME_TIP = kw("Bezeichnung im Plan (der Text am Symbol)", "Label in the plan (the text at the symbol)", "Nombre en el plano",
              "Nome nel piano", "Nom sur le plan")
SHOW = kw("Blickfeld zeigen", "Show field of view", "Mostrar campo de visión", "Mostra campo visivo", "Afficher le champ de vision")
SHOW_TIP = kw("Ja: das Blickfeld wird in echter Größe gezeichnet", "Yes: the field of view is drawn in real size",
              "Sí: el campo de visión se dibuja a tamaño real", "Sì: il campo visivo è disegnato in scala reale",
              "Oui : le champ de vision est dessiné en taille réelle")
RANGE = kw("Reichweite", "Range", "Alcance", "Portata", "Portée")
RANGE_TIP = kw("Reichweite des Blickfelds", "Range of the field of view", "Alcance del campo de visión", "Portata del campo visivo",
               "Portée du champ de vision")


def camera_mark(ptz):
    """the camera in paper size, drawn in its part's box: body and lens (the front to +x); the pan camera a
    dome with a curved double arrow"""
    body = R(0.0, 0.18, 0.6, 0.82)
    lens = P([(0.65, 0.34), (1.0, 0.08), (1.0, 0.92), (0.65, 0.66)])
    pieces = [(body, "Gehäuse"), (lens, "Objektiv")]
    s = pieces_text(pieces)
    if ptz:
        s += "\n# Schwenkbereich (Doppelpfeil im Bogen)\n[Geometry]\nNoFill = TRUE\n" + "".join(path(arc_pts(0.3, 0.5, 0.42, 0.62, 30, 150, 8)))
    return s


def camera(file, name_u, names, prompts, keywords, comment, ptz=False):
    m = real(file, name_u, names, prompts, more(keywords, VIDEO_KW), comment, 10000, 5774, joint=False,
             text=kw("{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}"))
    add_user(m, [("Cx", "7 mm*User.S", "0.28 in*User.S", "Länge der Kamera auf dem Papier"),
                 ("Ch", "4 mm*User.S", "0.16 in*User.S", "Höhe der Kamera auf dem Papier"),
                 ("Rr", "IF(Prop.ShowView,Prop.Range,0 mm)", "IF(Prop.ShowView,Prop.Range,0 in)", "Reichweite, 0 ohne Blickfeld")])
    if ptz:
        # the field is a circle about the camera
        m.cells(Width="GUARD(MAX(User.Rr*2,User.Cx))", Height="GUARD(MAX(User.Rr*2,User.Cx))", LocPinX="GUARD(Width*0.5)",
                LocPinY="GUARD(Height*0.5)")
        cx, cy = "Width*0.5", "Height*0.5"
        m.geom([ellipse(cx, cy, "User.Rr", "User.Rr")], noshow="NOT(Prop.ShowView)", comment="Blickfeld: Kreis um die Kamera")
        mark = {"PinX": "GUARD(Sheet.1!Width*0.5)", "PinY": "GUARD(Sheet.1!Height*0.5)", "Width": "GUARD(Sheet.1!User.Cx)",
                "Height": "GUARD(Sheet.1!User.Cx)", "LocPinX": "GUARD(Width*0.5)", "LocPinY": "GUARD(Height*0.5)"}
        txt_x, txt_y = "Width*0.5", "Height*0.5-User.Cx*0.5"
        m.connections([("Width*0.5", "Height*0.5")])
    else:
        add_user(m, [("A2", "MIN(MAX(Prop.ViewAngle,5),180)*PI()/360", None, "halber Blickwinkel (Bogenmaß), 5° bis 180°")])
        m.cells(Width="GUARD(User.Cx+User.Rr)", Height="GUARD(MAX(2*User.Rr*SIN(MIN(User.A2,PI()/2)),User.Ch))",
                LocPinX="GUARD(User.Cx*0.5)", LocPinY="GUARD(Height*0.5)")
        x0, cy = "User.Cx", "Height*0.5"
        xe = "User.Cx+User.Rr*COS(User.A2)"
        m.geom([moveto(x0, cy), lineto(xe, f"{cy}-User.Rr*SIN(User.A2)"),
                arcto(xe, f"{cy}+User.Rr*SIN(User.A2)", "User.Rr*(1-COS(User.A2))"), lineto(x0, cy)],
               noshow="NOT(Prop.ShowView)", comment="Blickfeld: Kreisausschnitt vor dem Objektiv")
        mark = {"PinX": "GUARD(Sheet.1!User.Cx*0.5)", "PinY": "GUARD(Sheet.1!Height*0.5)", "Width": "GUARD(Sheet.1!User.Cx)",
                "Height": "GUARD(Sheet.1!User.Ch)", "LocPinX": "GUARD(Width*0.5)", "LocPinY": "GUARD(Height*0.5)"}
        txt_x, txt_y = "User.Cx*0.5", "Height*0.5-User.Ch*0.5"
        m.connections([("0", "Height*0.5", "1", "0"), ("User.Cx", "Height*0.5")])
    m.cells(FillForegndTrans="70%", DisplayMode="1", SelectMode="0", TxtPinX=txt_x, TxtPinY=f"{txt_y}-0.5 mm*User.S",
            TxtWidth=("20 mm*User.S", "0.8 in*User.S"), TxtHeight=("4 mm*User.S", "0.16 in*User.S"), TxtLocPinX="TxtWidth*0.5",
            TxtLocPinY="TxtHeight", TxtAngle="-Angle", VerticalAlign="0")
    m.cells(LockWidth="1", LockHeight="1")
    m.chars([{"Size": "6 pt"}])
    rows = [prop("Name", 0, NAME, NAME_TIP, value=q("K1")),
            prop("Range", 2, RANGE, RANGE_TIP, value="10 m", value_us="30 ft", fmt=q("0.# u"))]
    if not ptz:
        rows.append(prop("ViewAngle", 2, kw("Blickwinkel (°)", "Angle of view (°)", "Ángulo de visión (°)", "Angolo di campo (°)",
                                            "Angle de vue (°)"),
                         kw("Öffnungswinkel des Objektivs in Grad (5 bis 180)", "Angle of view of the lens in degrees (5 to 180)",
                            "Ángulo de visión del objetivo en grados (5 a 180)", "Angolo di campo dell'obiettivo in gradi (da 5 a 180)",
                            "Angle de vue de l'objectif en degrés (5 à 180)"), value="60", fmt=q("0")))
    rows.append(prop("ShowView", 3, SHOW, SHOW_TIP, value="TRUE"))
    props(m, rows)
    m.actions([toggle_action("ShowView", SHOW, "ShowView")])
    m.fields([{"value": "Prop.Name", "type": 0, "format": q("@")}])
    m.part("Camera", part_cells(fill='THEMEGUARD(THEMEVAL("LineColor"))', transform=mark, line=True) + camera_mark(ptz))
    return m


def fixed_camera():
    return camera("camera", "Camera", kw("Kamera", "Camera", "Cámara", "Telecamera", "Caméra"),
                  kw("Feste Kamera mit ihrem Blickfeld in echter Größe: Reichweite und Blickwinkel in den Shape-Daten; drehen Sie das Shape in die Blickrichtung.",
                     "Fixed camera with its field of view in real size: range and angle of view in the shape data; turn the shape to the direction of view.",
                     "Cámara fija con su campo de visión a tamaño real: alcance y ángulo en los datos; gire la forma hacia la dirección de visión.",
                     "Telecamera fissa con il campo visivo in scala reale: portata e angolo nei dati; ruotare la forma nella direzione di ripresa.",
                     "Caméra fixe avec son champ de vision en taille réelle : portée et angle dans les données ; tournez la forme dans la direction de vue."),
                  kw("Kamera, Überwachungskamera, Blickfeld, Sichtfeld", "camera, surveillance camera, field of view", "cámara, cámara de vigilancia, campo de visión",
                     "telecamera, campo visivo", "caméra, champ de vision"),
                  "Kamera (SH-211): Blickfeld als Kreisausschnitt in echter Größe (10 m, 60°), die Kamera in Papiergröße (7 x 4 mm)\n"
                  "links in der Mitte, Drehpunkt an der Kamera; ohne Blickfeld ist das Shape nur die Kamera.")


def ptz_camera():
    return camera("camera_ptz", "PTZ camera", kw("Schwenkkamera", "PTZ camera", "Cámara PTZ", "Telecamera PTZ", "Caméra PTZ"),
                  kw("Schwenk-Neige-Kamera mit dem Kreis, den sie überblickt, in echter Größe (Reichweite in den Shape-Daten).",
                     "Pan-tilt-zoom camera with the circle it covers in real size (range in the shape data).",
                     "Cámara PTZ con el círculo que cubre a tamaño real (alcance en los datos).",
                     "Telecamera PTZ con il cerchio che copre in scala reale (portata nei dati).",
                     "Caméra PTZ avec le cercle qu'elle couvre en taille réelle (portée dans les données)."),
                  kw("Schwenkkamera, PTZ, Dome-Kamera, Schwenk-Neige-Kamera", "PTZ camera, pan tilt zoom, dome camera", "cámara PTZ, domo",
                     "telecamera PTZ, dome", "caméra PTZ, dôme"),
                  "Schwenkkamera (SH-211): Kreis der Reichweite in echter Größe um die Kamera, die Kamera in Papiergröße mit einem\n"
                  "Bogen über ihr (Schwenkbereich).", ptz=True)


def detector(file, name_u, names, what, keywords, comment, draw, w=8, h=8, tag="M1"):
    prompts = {l: f"{names[l]}: {what[l]}" for l in names}
    m = paper(file, name_u, names, prompts, more(keywords, VIDEO_KW), comment, w=w, h=h,
              text=kw("{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}"))
    symbol_text_below(m)
    props(m, [prop("Name", 0, NAME, NAME_TIP, value=q(tag))])
    m.fields([{"value": "Prop.Name", "type": 0, "format": q("@")}])
    draw(m)
    return m


def motion_detector():
    def draw(m):
        m.geom([moveto(W(0.15), H(0.0)), lineto(W(0.85), H(0.0)), arcto(W(0.15), H(0.0), W(0.35))], comment="Kuppel an der Wand (gefüllt)")
        rows = []
        for r in (0.52, 0.72, 0.92):
            rows += path(arc_pts(0.5, 0.0, r * 0.55, r, 35, 145, 8))
        m.geom(rows, nofill=True, comment="drei Erfassungsbögen")
    return detector("motion_detector", "Motion detector", kw("Bewegungsmelder", "Motion detector", "Detector de movimiento", "Rivelatore di movimento",
                                                            "Détecteur de mouvement"),
                    kw("Passiv-Infrarot-Melder der Einbruchmeldeanlage; die flache Seite zur Wand.", "passive infrared detector of the intruder alarm; flat side to the wall.",
                       "detector de infrarrojos pasivo de la alarma; lado plano hacia la pared.", "rivelatore a infrarossi passivi dell'antifurto; lato piatto verso la parete.",
                       "détecteur infrarouge passif de l'alarme intrusion ; côté plat vers le mur."),
                    kw("Bewegungsmelder, PIR, Infrarot, Einbruchmelder, Alarm", "motion detector, PIR, infrared, intruder alarm", "detector de movimiento, PIR, alarma",
                       "rivelatore di movimento, PIR, antifurto", "détecteur de mouvement, IRP, alarme"),
                    "Bewegungsmelder (SH-211): gefüllte Halbkuppel an der Wand, darüber drei Erfassungsbögen.", draw)


def glass_break():
    def draw(m):
        m.geom([ellipse(W(0.5), H(0.5), W(0.45), H(0.45))], nofill=True, comment="Kreis")
        m.geom(path([(0.28, 0.82), (0.42, 0.6), (0.34, 0.5), (0.58, 0.38), (0.5, 0.26), (0.7, 0.14)]), nofill=True, comment="Sprung")
    return detector("glass_break", "Glass break detector", kw("Glasbruchmelder", "Glass break detector", "Detector de rotura de cristal",
                                                             "Rivelatore di rottura vetro", "Détecteur de bris de vitre"),
                    kw("meldet zerbrechendes Glas an Fenstern und Türen.", "reports breaking glass at windows and doors.", "detecta la rotura de cristales.",
                       "segnala la rottura dei vetri.", "signale le bris de vitres."),
                    kw("Glasbruchmelder, Glasbruch, Fenster, Einbruchmelder", "glass break detector, glass break, window, intruder alarm",
                       "rotura de cristal, ventana, alarma", "rottura vetro, finestra, antifurto", "bris de vitre, fenêtre, alarme"),
                    "Glasbruchmelder (SH-211): Kreis mit einem Sprung im Zickzack.", draw)


def monitor():
    def draw(m):
        m.geom(R(0.04, 0.3, 0.96, 0.96, [box(0.12, 0.38, 0.88, 0.88)]), comment="Bildschirm mit Rand")
        m.geom(R(0.42, 0.14, 0.58, 0.27), comment="Fuß")
        m.geom(R(0.24, 0.04, 0.76, 0.12), comment="Standplatte")
    return detector("monitor", "Monitor", kw("Monitor", "Monitor", "Monitor", "Monitor", "Moniteur"),
                    kw("Bildschirm der Videoanlage.", "screen of the video system.", "pantalla del sistema de vídeo.", "schermo dell'impianto video.",
                       "écran du système vidéo."),
                    kw("Monitor, Bildschirm, Sichtgerät, Leitstand", "monitor, screen, display, control room", "monitor, pantalla", "monitor, schermo",
                       "moniteur, écran"),
                    "Monitor (SH-211): Bildschirm (Rahmen mit Fläche als Loch), Fuß und Standplatte.", draw, w=10, h=8, tag="MON1")


def recorder():
    def draw(m):
        m.geom(R(0.02, 0.2, 0.98, 0.8, [box(0.12, 0.3, 0.88, 0.7)]), comment="Gehäuse")
        m.geom(C(0.25, 0.5, 0.07), comment="Aufnahme (Punkt)")
        m.geom(R(0.42, 0.44, 0.8, 0.56), comment="Laufwerk")
    return detector("recorder", "Video recorder", kw("Videorekorder", "Video recorder", "Grabador de vídeo", "Videoregistratore", "Enregistreur vidéo"),
                    kw("Netzwerk-Videorekorder, zeichnet die Kameras auf.", "network video recorder, records the cameras.", "grabador de vídeo en red.",
                       "videoregistratore di rete.", "enregistreur vidéo réseau."),
                    kw("Rekorder, NVR, Aufzeichnung, Speicher", "recorder, NVR, recording, storage", "grabador, NVR, grabación", "registratore, NVR, registrazione",
                       "enregistreur, NVR, enregistrement"),
                    "Videorekorder (SH-211): flaches Gehäuse mit Aufnahmepunkt und Laufwerk.", draw, w=12, h=6, tag="NVR1")


SYMBOLS = [fixed_camera(), ptz_camera(), motion_detector(), glass_break(), monitor(), recorder()]

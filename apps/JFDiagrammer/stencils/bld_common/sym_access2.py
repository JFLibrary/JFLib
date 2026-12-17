# sym_access2.py -- (JD45) SH-160 Alarm und Zutrittskontrolle, the rest after the probe sheet (sym_access.py):
# readers with keypad and time clock, revolving door, induction loop, door stations with a camera and a
# monitored window.  Own plan symbols in paper size like the first part (sym_access.device): outlines without
# fill, marks filled in the line colour, the wall at the bottom (connection point 1), the name (Prop.Name)
# as the text under the symbol.

import math

from common import kw, P, R, C, path, box, arc_pts, W, H, seg
from sym_access import device, outline


def keys(m, x0, y0, cols, rows, size, step_x, step_y, comment):
    """a grid of filled keys (cols x rows), the lower left one at (x0, y0)"""
    k = 0
    for r in range(rows):
        for c in range(cols):
            x, y = x0 + c * step_x, y0 + r * step_y
            m.geom(R(x, y, x + size, y + size), comment=comment if k == 0 else None)
            k += 1


def card(m, x0, y0, x1, y1):
    """an access card: outline and a filled magnetic stripe near its top"""
    outline(m, R(x0, y0, x1, y1), "Karte")
    h = y1 - y0
    m.geom(R(x0, y1 - h * 0.36, x1, y1 - h * 0.18), comment="Magnetstreifen")


def camera_pict(m, y0=0.68, y1=0.9):
    """the door station's camera as a small pictogram at the top: body and lens (front to +x), side by side"""
    h = y1 - y0
    m.geom(R(0.24, y0 + h * 0.12, 0.54, y1 - h * 0.12), comment="Kamera: Gehäuse")
    m.geom(P([(0.58, y0 + h * 0.32), (0.78, y0), (0.78, y1), (0.58, y1 - h * 0.32)]), comment="Kamera: Objektiv")


def card_reader_keypad():
    def draw(m):
        outline(m, R(0.12, 0.04, 0.88, 0.96), "Gehäuse")
        card(m, 0.28, 0.62, 0.72, 0.88)
        keys(m, 0.27, 0.1, 3, 3, 0.11, 0.17, 0.155, "neun Tasten")
    return device("card_reader_keypad", "Card reader with keypad",
                  kw("Kartenleser mit Tastenfeld", "Card reader with keypad", "Lector de tarjetas con teclado", "Lettore di badge con tastierino",
                     "Lecteur de badges avec clavier"),
                  kw("Karte und PIN an der Tür (zwei Merkmale); die flache Seite zur Wand.", "card and PIN at the door (two factors); the flat side towards the wall.",
                     "tarjeta y PIN junto a la puerta (dos factores); el lado plano hacia la pared.",
                     "badge e PIN alla porta (due fattori); il lato piatto verso la parete.",
                     "badge et code PIN à la porte (deux facteurs) ; le côté plat vers le mur."),
                  kw("Kartenleser, Tastenfeld, PIN, Zwei-Faktor", "card reader, keypad, PIN, two-factor", "lector de tarjetas, teclado, PIN",
                     "lettore di badge, tastierino, PIN", "lecteur de badges, clavier, code PIN"),
                  "Kartenleser mit Tastenfeld (SH-160): Gehäuse 8 x 8 mm, oben die Karte mit Magnetstreifen wie beim Kartenleser,\n"
                  "darunter neun Tasten (3 x 3, gefüllt).", draw)


def time_clock_reader():
    def draw(m):
        outline(m, R(0.12, 0.04, 0.88, 0.96), "Gehäuse")
        outline(m, C(0.5, 0.66, 0.22), "Zifferblatt")
        outline(m, path([(0.5, 0.82), (0.5, 0.66), (0.63, 0.66)]), "Zeiger auf drei Uhr")
        m.geom(C(0.5, 0.66, 0.035), comment="Zeigerachse")
        card(m, 0.3, 0.1, 0.7, 0.36)
    return device("time_clock_reader", "Card reader with time clock",
                  kw("Kartenleser mit Zeiterfassung", "Card reader with time clock", "Lector de fichaje", "Lettore rilevazione presenze",
                     "Pointeuse à badge"),
                  kw("Zeiterfassung mit Ausweiskarte (Kommen und Gehen); die flache Seite zur Wand.",
                     "time recording with an access card (arrival and departure); the flat side towards the wall.",
                     "registro de entrada y salida con tarjeta; el lado plano hacia la pared.",
                     "rilevazione di entrata e uscita con badge; il lato piatto verso la parete.",
                     "pointage des arrivées et départs par badge ; le côté plat vers le mur."),
                  kw("Zeiterfassung, Stechuhr, Kartenleser m. Stechuhr, Terminal", "time clock, time and attendance, time recording, terminal",
                     "fichaje, control horario, control de presencia", "rilevazione presenze, marcatempo, timbratura",
                     "pointeuse, badgeuse, gestion des temps"),
                  "Kartenleser mit Zeiterfassung (SH-160; Visio: „Kartenleser m. Stechuhr“): Gehäuse 8 x 8 mm, oben ein Zifferblatt\n"
                  "mit Zeigern auf drei Uhr, unten die Karte mit Magnetstreifen.", draw)


def revolving_door():
    def draw(m):
        rows = path(arc_pts(0.5, 0.5, 0.46, 0.46, -50, 50, 10)) + path(arc_pts(0.5, 0.5, 0.46, 0.46, 130, 230, 10))
        outline(m, rows, "Trommel: zwei Wandbögen, oben und unten offen")
        wings = []
        for a in (45, 135, 225, 315):
            c, s = math.cos(math.radians(a)), math.sin(math.radians(a))
            wings += seg(W(0.5 + 0.1 * c), H(0.5 + 0.1 * s), W(0.5 + 0.42 * c), H(0.5 + 0.42 * s))
        outline(m, wings, "vier Flügel")
        m.geom(C(0.5, 0.5, 0.07), comment="Achse")
        r, a0, ab, at = 0.3, 64, 110, 126
        outline(m, path(arc_pts(0.5, 0.5, r, r, a0, ab, 6)), "Drehrichtung (Bogen zwischen zwei Flügeln)")
        pol = lambda rr, a: (0.5 + rr * math.cos(math.radians(a)), 0.5 + rr * math.sin(math.radians(a)))  # noqa: E731
        m.geom(P([pol(r, at), pol(r + 0.07, ab), pol(r - 0.07, ab)]), comment="Pfeilspitze")
    return device("revolving_door", "Revolving door",
                  kw("Karusselltür", "Revolving door", "Puerta giratoria", "Porta girevole", "Porte tambour"),
                  kw("Karusselltür als Zutrittspunkt (Vereinzelung); das Bauteil selbst liegt in der Wand.",
                     "revolving door as an access point (one person at a time); the door itself is in the wall.",
                     "puerta giratoria como punto de acceso.", "porta girevole come varco di accesso.",
                     "porte tambour comme point d'accès."),
                  kw("Karusselltür, Drehtür, Vereinzelung, Zutrittspunkt", "revolving door, security revolving door, interlock, access point",
                     "puerta giratoria, esclusa, punto de acceso", "porta girevole, bussola, varco", "porte tambour, tambour, sas, point d'accès"),
                  "Karusselltür (SH-160; Visio: „Drehtür“) als Plansymbol der Zutrittskontrolle, nicht das Bauteil (das ist in SH-212):\n"
                  "Trommel aus zwei Wandbögen (oben und unten offen), vier Flügel im Kreuz, Achse gefüllt, ein Bogenpfeil für die\n"
                  "Drehrichtung.", draw)


def car(m, cx, y0, s):
    """a small car from the side (filled body with wheel arches, wheels in them), s its width (fraction)"""
    k = s / 0.44
    wx, rw, ra = 0.11 * k, 0.045 * k, 0.062 * k
    pts = [(cx - 0.22 * k, y0)]
    for wc in (cx - wx, cx + wx):
        pts += arc_pts(wc, y0, ra, ra, 180, 0, 6)
    pts += [(cx + 0.22 * k, y0), (cx + 0.22 * k, y0 + 0.1 * k), (cx + 0.14 * k, y0 + 0.12 * k), (cx + 0.08 * k, y0 + 0.21 * k),
            (cx - 0.1 * k, y0 + 0.21 * k), (cx - 0.15 * k, y0 + 0.12 * k), (cx - 0.22 * k, y0 + 0.1 * k)]
    m.geom(P(pts), comment="Fahrzeug: Karosserie mit Radkästen")
    for i, wc in enumerate((cx - wx, cx + wx)):
        m.geom(C(wc, y0, rw), comment="Räder in den Radkästen" if i == 0 else None)


def induction_loop():
    def draw(m):
        loop = [(0.45, 0.0), (0.45, 0.1), (0.04, 0.1), (0.04, 0.96), (0.96, 0.96), (0.96, 0.1), (0.62, 0.1), (0.62, 0.2),
                (0.86, 0.2), (0.86, 0.86), (0.14, 0.86), (0.14, 0.2), (0.55, 0.2), (0.55, 0.0)]
        outline(m, path(loop), "Schleife: zwei Windungen, die Zuleitung nach unten")
        car(m, 0.5, 0.42, 0.56)
    return device("induction_loop", "Induction loop",
                  kw("Induktionsschleife", "Induction loop", "Espira magnética", "Spira induttiva", "Boucle magnétique"),
                  kw("Schleife im Boden, die Fahrzeuge erkennt (Schranke, Tor); die Zuleitung unten.",
                     "loop in the ground that detects vehicles (barrier, gate); the lead at the bottom.",
                     "espira en el suelo que detecta vehículos; el cable abajo.", "spira nel terreno che rileva i veicoli; il cavo in basso.",
                     "boucle dans le sol qui détecte les véhicules ; le câble en bas."),
                  kw("Induktionsschleife, Fahrzeugerkennung, Schleifendetektor, Zufahrt", "induction loop, inductive loop, vehicle detection, loop detector",
                     "espira magnética, lazo inductivo, detección de vehículos", "spira induttiva, rilevamento veicoli",
                     "boucle magnétique, boucle inductive, détection de véhicules"),
                  "Induktionsschleife (SH-160, Fahrzeugerkennung): eine Schleife aus zwei rechteckigen Windungen, beide Enden als\n"
                  "Zuleitung nach unten (Wand, Detektor); darin ein kleines Fahrzeug von der Seite (Radkästen, Räder als eigene\n"
                  "Flächen).", draw)


def station(file, name_u, names, what, keywords, comment, inner):
    """a door station: housing, the camera at the top, below what it has besides"""
    def draw(m):
        outline(m, R(0.12, 0.04, 0.88, 0.96), "Gehäuse")
        camera_pict(m)
        inner(m)
    return device(file, name_u, names, what, keywords, comment, draw)


STATION_KW = kw("Türstation, Kamera", "door station, camera", "placa de calle, cámara", "pulsantiera, telecamera", "platine de rue, caméra")


def camera_keypad():
    def inner(m):
        keys(m, 0.27, 0.1, 3, 3, 0.11, 0.17, 0.165, "neun Tasten")
    return station("camera_keypad", "Camera with keypad",
                   kw("Kamera mit Tastenfeld", "Camera with keypad", "Cámara con teclado", "Telecamera con tastierino", "Caméra avec clavier"),
                   kw("Türstation mit Kamera und Codeeingabe; die flache Seite zur Wand.", "door station with a camera and code entry; the flat side towards the wall.",
                      "placa de calle con cámara y teclado.", "pulsantiera con telecamera e tastierino.", "platine de rue avec caméra et clavier."),
                   {l: STATION_KW[l] + ", " + x for l, x in kw("Tastenfeld, PIN, Codeschloss", "keypad, PIN, code", "teclado, PIN", "tastierino, PIN",
                                                                 "clavier, digicode").items()},
                   "Kamera mit Tastenfeld (SH-160, Türstation): Gehäuse 8 x 8 mm, oben die Kamera (Gehäuse und Objektiv), darunter\n"
                   "neun Tasten (3 x 3).", inner)


def camera_intercom():
    def inner(m):
        for k, y in enumerate((0.38, 0.46, 0.54)):
            m.geom(R(0.28, y, 0.72, y + 0.04), comment="Lautsprechergitter (drei Schlitze)" if k == 0 else None)
        m.geom(C(0.5, 0.2, 0.08), comment="Ruftaste")
    return station("camera_intercom", "Camera with intercom",
                   kw("Kamera mit Sprechanlage", "Camera with intercom", "Cámara con interfono", "Telecamera con citofono", "Caméra avec interphone"),
                   kw("Video-Türstation mit Gegensprechen und Ruftaste; die flache Seite zur Wand.",
                      "video door station with intercom and call button; the flat side towards the wall.",
                      "videoportero con interfono y pulsador de llamada.", "videocitofono con pulsante di chiamata.",
                      "visiophone avec interphone et bouton d'appel."),
                   {l: STATION_KW[l] + ", " + x for l, x in kw("Sprechanlage, Gegensprechanlage, Video-Türsprechanlage, Klingel",
                                                                 "intercom, video intercom, door phone, bell", "interfono, videoportero",
                                                                 "citofono, videocitofono", "interphone, visiophone").items()},
                   "Kamera mit Sprechanlage (SH-160, Türstation): Gehäuse 8 x 8 mm, oben die Kamera, darunter das Lautsprechergitter\n"
                   "(drei Schlitze) und eine runde Ruftaste.", inner)


def camera_card_reader():
    def inner(m):
        card(m, 0.28, 0.14, 0.72, 0.56)
    return station("camera_card_reader", "Camera with card reader",
                   kw("Kamera mit Kartenleser", "Camera with card reader", "Cámara con lector de tarjetas", "Telecamera con lettore di badge",
                      "Caméra avec lecteur de badges"),
                   kw("Türstation mit Kamera und Kartenleser; die flache Seite zur Wand.", "door station with a camera and a card reader; the flat side towards the wall.",
                      "placa de calle con cámara y lector de tarjetas.", "pulsantiera con telecamera e lettore di badge.",
                      "platine de rue avec caméra et lecteur de badges."),
                   {l: STATION_KW[l] + ", " + x for l, x in kw("Kartenleser, Ausweis, RFID", "card reader, badge, RFID", "lector de tarjetas, RFID",
                                                                 "lettore di badge, RFID", "lecteur de badges, RFID").items()},
                   "Kamera mit Kartenleser (SH-160, Türstation): Gehäuse 8 x 8 mm, oben die Kamera, darunter die Karte mit\n"
                   "Magnetstreifen.", inner)


def window(m):
    """a window in the wall at the bottom of the box: frame and glass"""
    outline(m, R(0.04, 0.0, 0.96, 0.28), "Fenster: Rahmen in der Wand")
    outline(m, path([(0.04, 0.14), (0.96, 0.14)]), "Glas")


def security_window():
    def draw(m):
        window(m)
        shield = [(0.3, 0.94), (0.5, 0.98), (0.7, 0.94), (0.7, 0.68), (0.64, 0.54), (0.5, 0.42), (0.36, 0.54), (0.3, 0.68)]
        m.geom(P(shield, [box(0.46, 0.56, 0.54, 0.84)]), comment="Schild (gefüllt, mit einem Schlitz)")
    return device("security_window", "Security window",
                  kw("Sicherheitsfenster", "Security window", "Ventana de seguridad", "Finestra di sicurezza", "Fenêtre de sécurité"),
                  kw("Fenster, dessen Verschluss die Anlage überwacht; die Wand unten.", "window whose closing the system monitors; the wall at the bottom.",
                     "ventana cuyo cierre vigila el sistema; la pared abajo.", "finestra la cui chiusura è sorvegliata; la parete in basso.",
                     "fenêtre dont la fermeture est surveillée ; le mur en bas."),
                  kw("Sicherheitsfenster, Fenster, Verschlussüberwachung, überwacht", "security window, window, monitored, lock monitoring",
                     "ventana de seguridad, ventana, vigilada", "finestra di sicurezza, finestra, sorvegliata", "fenêtre de sécurité, fenêtre, surveillée"),
                  "Sicherheitsfenster (SH-160; Visio: „Sicherheitsf…“, überwachtes Fenster): unten ein Fenster in der Wand (Rahmen\n"
                  "und Glas), darüber ein gefülltes Schild mit einem Schlitz.  Deutung: das Schild steht für die Überwachung.", draw)


SYMBOLS = [card_reader_keypad(), time_clock_reader(), revolving_door(), induction_loop(), camera_keypad(), camera_intercom(),
           camera_card_reader(), security_window()]

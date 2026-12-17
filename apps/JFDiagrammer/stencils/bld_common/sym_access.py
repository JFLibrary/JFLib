# sym_access.py -- (JD45) SH-160 Alarm und Zutrittskontrolle, first part (the probe sheet): readers, keypad,
# turnstile, barrier, electric lock and exit button as own plan symbols in paper size (no binding standard;
# FEATURES 4.2: Visio-Design).  Line symbols like the installation symbols of JD31 (common.paper): outlines
# without fill, marks filled in the line colour, the wall at the bottom (connection point 1).  Every device
# carries its name (Prop.Name) as the text under it.

from common import (kw, more, paper, symbol_text_below, props, prop, q, n, moveto, lineto, arcto, ellipse, P, R, C, E, F, path,
                    box, arc_pts, W, H, seg)

ACCESS_KW = kw("Zutrittskontrolle, Zutritt, Sicherheit, Sicherheitsplan", "access control, access, security, security plan",
               "control de acceso, acceso, seguridad", "controllo accessi, accesso, sicurezza", "contrôle d'accès, accès, sécurité")

NAME = kw("Name", "Name", "Nombre", "Nome", "Nom")
NAME_TIP = kw("Bezeichnung des Geräts im Plan (der Text unter dem Symbol)", "Label of the device in the plan (the text under the symbol)",
              "Nombre del equipo en el plano (texto bajo el símbolo)", "Nome del dispositivo nel piano (testo sotto il simbolo)",
              "Nom de l'appareil sur le plan (texte sous le symbole)")


def device(file, name_u, names, what, keywords, comment, draw, w=8, h=8, tag="Z1"):
    """an access control device: the symbol, its name in the shape data shown under it"""
    prompts = {l: f"{names[l]}: {what[l]}" for l in names}
    m = paper(file, name_u, names, prompts, more(keywords, ACCESS_KW), comment, w=w, h=h,
              text=kw("{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}"))
    symbol_text_below(m)
    props(m, [prop("Name", 0, NAME, NAME_TIP, value=q(tag))])
    m.fields([{"value": "Prop.Name", "type": 0, "format": q("@")}])
    draw(m)
    return m


def outline(m, rows, comment):
    m.geom(rows, nofill=True, comment=comment)


def card_reader():
    def draw(m):
        outline(m, R(0.22, 0.04, 0.78, 0.96), "Gehäuse")
        outline(m, R(0.32, 0.42, 0.68, 0.78), "Karte")
        m.geom(R(0.32, 0.64, 0.68, 0.7), comment="Magnetstreifen")
        m.geom(C(0.5, 0.2, 0.06), comment="Leuchtanzeige")
    return device("card_reader", "Card reader", kw("Kartenleser", "Card reader", "Lector de tarjetas", "Lettore di badge", "Lecteur de badges"),
                  kw("liest Ausweiskarten an der Tür; die flache Seite zur Wand.", "reads access cards at the door; the flat side towards the wall.",
                     "lee tarjetas de acceso junto a la puerta; el lado plano hacia la pared.",
                     "legge i badge alla porta; il lato piatto verso la parete.", "lit les badges à la porte ; le côté plat vers le mur."),
                  kw("Kartenleser, Ausweisleser, Leser, Karte, RFID", "card reader, badge reader, reader, card, RFID", "lector de tarjetas, lector, tarjeta, RFID",
                     "lettore di badge, lettore, tessera, RFID", "lecteur de badges, lecteur, carte, RFID"),
                  "Kartenleser (SH-160): Gehäuse hochkant, darin eine Karte mit Magnetstreifen, unten eine Leuchtanzeige.", draw)


def keypad():
    def draw(m):
        outline(m, R(0.12, 0.04, 0.88, 0.96), "Gehäuse")
        keys = []
        for r in range(4):
            for c in range(3):
                x, y = 0.24 + c * 0.2, 0.14 + r * 0.19
                keys.append(R(x, y, x + 0.12, y + 0.12))
        for k, rows in enumerate(keys):
            m.geom(rows, comment="zwölf Tasten" if k == 0 else None)
    return device("keypad", "Keypad", kw("Tastenfeld", "Keypad", "Teclado", "Tastierino", "Clavier"),
                  kw("Codeeingabe an der Tür; die flache Seite zur Wand.", "code entry at the door; the flat side towards the wall.",
                     "entrada de código junto a la puerta.", "inserimento del codice alla porta.", "saisie de code à la porte."),
                  kw("Tastenfeld, Codeschloss, PIN, Zifferntastatur", "keypad, code lock, PIN, number pad", "teclado, código, PIN", "tastierino, codice, PIN",
                     "clavier, digicode, code, PIN"),
                  "Tastenfeld (SH-160): Gehäuse mit zwölf Tasten (3 x 4, gefüllt).", draw)


def biometric():
    def draw(m):
        outline(m, R(0.12, 0.04, 0.88, 0.96), "Gehäuse")
        rows = []
        for r in (0.07, 0.14, 0.21, 0.28):
            rows += path(arc_pts(0.5, 0.46, r, r * 1.3, -55, 235, 14))
        outline(m, rows, "Fingerabdruck (vier Bögen)")
    return device("biometric_reader", "Biometric reader", kw("Biometrischer Leser", "Biometric reader", "Lector biométrico", "Lettore biometrico",
                                                            "Lecteur biométrique"),
                  kw("erkennt Finger oder Gesicht an der Tür; die flache Seite zur Wand.", "recognises a finger or a face at the door.",
                     "reconoce la huella o el rostro junto a la puerta.", "riconosce l'impronta o il volto alla porta.",
                     "reconnaît l'empreinte ou le visage à la porte."),
                  kw("biometrisch, Fingerabdruck, Leser, Gesichtserkennung", "biometric, fingerprint, reader, face recognition", "biométrico, huella, lector",
                     "biometrico, impronta, lettore", "biométrique, empreinte, lecteur"),
                  "Biometrischer Leser (SH-160): Gehäuse mit Fingerabdruck aus vier offenen Bögen.", draw)


def turnstile():
    def draw(m):
        outline(m, [ellipse("Width*0.5", "Height*0.5", "Width*0.45", "Height*0.45")], "Drehbereich")
        rows = []
        for a in (90, 210, 330):
            import math
            c, s = math.cos(math.radians(a)), math.sin(math.radians(a))
            rows += seg(W(0.5), H(0.5), W(0.5 + 0.42 * c), H(0.5 + 0.42 * s))
        outline(m, rows, "drei Arme")
        m.geom(C(0.5, 0.5, 0.08), comment="Säule")
    return device("turnstile", "Turnstile", kw("Drehsperre", "Turnstile", "Torniquete", "Tornello", "Tourniquet"),
                  kw("Drehkreuz für den Durchgang einer Person.", "turnstile for one person at a time.", "torniquete para el paso de una persona.",
                     "tornello per il passaggio di una persona.", "tourniquet pour le passage d'une personne."),
                  kw("Drehsperre, Drehkreuz, Vereinzelung, Durchgang", "turnstile, tripod turnstile, passage", "torniquete, paso", "tornello, passaggio",
                     "tourniquet, passage"),
                  "Drehsperre (SH-160): Kreis des Drehbereichs, drei Arme zu 120°, Säule in der Mitte.", draw,
                  )


def barrier():
    def draw(m):
        outline(m, R(0.0, 0.1, 0.16, 0.9), "Antrieb")
        outline(m, R(0.16, 0.38, 1.0, 0.62), "Schlagbaum")
        for k, x in enumerate((0.3, 0.52, 0.74)):
            m.geom(R(x, 0.38, x + 0.1, 0.62), comment="Streifen" if k == 0 else None)
    return device("barrier", "Barrier", kw("Schranke", "Barrier", "Barrera", "Barriera", "Barrière"),
                  kw("Schranke für Fahrzeuge: Antrieb und Schlagbaum.", "barrier for vehicles: drive and boom.", "barrera para vehículos: motor y brazo.",
                     "barriera per veicoli: motore e asta.", "barrière pour véhicules : moteur et lisse."),
                  kw("Schranke, Schlagbaum, Zufahrt, Parkplatz", "barrier, boom gate, entrance, car park", "barrera, acceso, aparcamiento",
                     "barriera, sbarra, accesso, parcheggio", "barrière, lisse, accès, parking"),
                  "Schranke (SH-160): Antrieb links, Schlagbaum mit drei Streifen (16 x 4 mm).", draw, w=16, h=4)


def electric_lock():
    def draw(m):
        outline(m, [moveto(W(0.3), H(0.5)), lineto(W(0.3), H(0.72)), arcto(W(0.7), H(0.72), "-" + W(0.2)), lineto(W(0.7), H(0.5))], "Bügel")
        m.geom(R(0.18, 0.08, 0.82, 0.5, [box(0.45, 0.18, 0.55, 0.36)]), comment="Schlosskörper mit Schlüsselloch")
    return device("electric_lock", "Electric lock", kw("Elektrisches Schloss", "Electric lock", "Cerradura eléctrica", "Serratura elettrica",
                                                      "Serrure électrique"),
                  kw("Motorschloss oder Türöffner der Zutrittskontrolle.", "motor lock or door strike of the access control.",
                     "cerradura motorizada o abrepuertas.", "serratura motorizzata o apriporta.", "serrure motorisée ou gâche électrique."),
                  kw("Schloss, Motorschloss, Türöffner, Verriegelung", "lock, motor lock, door strike, locking", "cerradura, abrepuertas",
                     "serratura, apriporta", "serrure, gâche, verrouillage"),
                  "Elektrisches Schloss (SH-160): Vorhängeschloss, Körper gefüllt mit Schlüsselloch, Bügel als Bogen.", draw)


def exit_button():
    def draw(m):
        outline(m, R(0.12, 0.04, 0.88, 0.8), "Gehäuse")
        m.geom(C(0.5, 0.42, 0.2), comment="Taste")
        outline(m, path([(0.5, 0.8), (0.5, 0.98)]) + path([(0.4, 0.88), (0.5, 0.98), (0.6, 0.88)]), "Pfeil hinaus")
    return device("exit_button", "Exit button", kw("Türtaster", "Exit button", "Pulsador de salida", "Pulsante di uscita", "Bouton de sortie"),
                  kw("Taster, der die Tür von innen freigibt.", "button that releases the door from inside.", "pulsador que libera la puerta desde dentro.",
                     "pulsante che sblocca la porta dall'interno.", "bouton qui libère la porte de l'intérieur."),
                  kw("Türtaster, Ausgangstaster, Taster, Freigabe", "exit button, request to exit, push button", "pulsador de salida, pulsador",
                     "pulsante di uscita, pulsante", "bouton de sortie, bouton poussoir"),
                  "Türtaster (SH-160): Gehäuse mit runder Taste, ein Pfeil hinaus.", draw)


SYMBOLS = [card_reader(), keypad(), biometric(), electric_lock(), exit_button(), turnstile(), barrier()]

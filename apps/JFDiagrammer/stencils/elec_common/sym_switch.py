# sym_switch.py -- (JD35) the symbols of "Schalter und Relais" (stencils/elec_switches, SH-068) for
# make_electrical.py, first part (probe sheet): contacts, actuated switches and relay coils after
# IEC 60617-7 with the actuators of IEC 60617-2, DIN EN form (F14), drawn anew; no IEEE 315 forms.
# Contacts stand upright as in circuit diagrams with vertical current paths: terminals at the top and
# the bottom (A1/A2 of a coil likewise), the actuator on the left, joined to the blade by the dashed
# mechanical link.  Coordinates in mm inside the box (x right, y up); boxes multiples of 10 mm,
# terminals on the 5 mm grid.

from make_electrical import T, Sym, Choice, line, rect, circle, body, ink, path
from strokes import text

SYMBOLS = []
CAT = "Electrical;Switch"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


# ---------------------------------------------------------------- contact geometry (shared)
# a contact on the vertical x = cx of a box 20 mm high: fixed leads from the terminals to y 6 (pivot)
# and to y 13 (fixed contact); the blade 8.9 mm long, slanted up to the left
PIV = 6.0
FIX = 13.0
TIP = (-3.6, 14.2)   # the blade's tip, x relative to cx


def blade(cx, show=None):
    return line((cx, PIV), (cx + TIP[0], TIP[1]), show=show)


def blade_mid(cx):
    return (round(cx + TIP[0] / 2, 3), round((PIV + TIP[1]) / 2, 3))


def make(cx, show=None):
    """make contact (IEC 60617-7, Schließer): the blade stops short of the fixed contact"""
    return [line((cx, 0), (cx, PIV), show=show), line((cx, 20), (cx, FIX), show=show), blade(cx, show)]


def brk(cx, show=None):
    """break contact (Öffner): the fixed contact bends to the left under the blade's tip"""
    return [line((cx, 0), (cx, PIV), show=show), line((cx, 20), (cx, FIX), (cx - 4.2, FIX), show=show), blade(cx, show)]


def dashed(p, q, dash=1.0, gap=0.7, show=None):
    """the mechanical link (IEC 60617-2): a dashed line from p to q"""
    import math
    dx, dy = q[0] - p[0], q[1] - p[1]
    d = math.hypot(dx, dy)
    ux, uy = dx / d, dy / d
    out, t = [], 0.0
    while t < d - 1e-6:
        e = min(t + dash, d)
        out.append(line((round(p[0] + ux * t, 3), round(p[1] + uy * t, 3)), (round(p[0] + ux * e, 3), round(p[1] + uy * e, 3)), show=show))
        t = e + gap
    return out


def link(cx, x_end, show=None):
    """the dashed link from the blade's middle to the left, ending at x_end"""
    m = blade_mid(cx)
    return dashed(m, (x_end, m[1]), show=show)


def push(x, y, show=None):
    """operated by pushing (IEC 60617-2): a bracket open towards the switch, its back at x"""
    return [line((x + 1.4, y + 2), (x, y + 2), (x, y - 2), (x + 1.4, y - 2), show=show)]


def manual(x, y, show=None):
    """manually operated, general (IEC 60617-2): a short bar across the link"""
    return [line((x, y + 2), (x, y - 2), show=show)]


CONTACT = Choice("Contact", T("Kontakt", "Contact", "Contacto", "Contatto", "Contact"),
                 T("Schließer oder Öffner", "Make (normally open) or break (normally closed) contact",
                   "Contacto de cierre (NA) o de apertura (NC)", "Contatto di chiusura (NA) o di apertura (NC)",
                   "Contact à fermeture (NO) ou à ouverture (NF)"),
                 [T("Schließer", "Make contact", "Cierre (NA)", "Chiusura (NA)", "Fermeture (NO)"),
                  T("Öffner", "Break contact", "Apertura (NC)", "Apertura (NC)", "Ouverture (NF)")])

V2 = [(5, 20, "U"), (5, 0, "D")]
V2W = [(15, 20, "U"), (15, 0, "D")]

# (JD35) make, break or change-over contact (the change-over with three terminals)
CONTACT3 = Choice("Contact", T("Kontakt", "Contact", "Contacto", "Contatto", "Contact"),
                  T("Schließer, Öffner oder Wechsler", "Make, break or change-over contact",
                    "Contacto de cierre, de apertura o conmutado", "Contatto di chiusura, di apertura o di scambio",
                    "Contact à fermeture, à ouverture ou inverseur"),
                  [T("Schließer", "Make contact", "Cierre (NA)", "Chiusura (NA)", "Fermeture (NO)"),
                   T("Öffner", "Break contact", "Apertura (NC)", "Apertura (NC)", "Ouverture (NF)"),
                   T("Wechsler", "Change-over contact", "Conmutado", "Scambio", "Inverseur")])


def changeover(cx, show=None):
    """change-over contact (Wechsler): common terminal at the bottom, the break side at cx-5 (its fixed
    contact bent under the blade's tip), the make side at cx+5"""
    return [line((cx, 0), (cx, PIV), show=show), blade(cx, show),
            line((cx - 5, 20), (cx - 5, FIX), (round(cx - 2.4, 3), FIX), show=show), line((cx + 5, 20), (cx + 5, FIX), show=show)]


def wx(v, w):
    """x = v mm of a box w wide as a formula (for points that move with a variant)"""
    from make_electrical import share
    return "0" if abs(v) < 1e-9 else ("Width" if abs(v - w) < 1e-9 else f"Width*{share(v, w)}")


def co_pins(cx, w, cond="User.Contact=2"):
    """the top terminals of a contact at cx that becomes a change-over under `cond`: break side, make
    side (both on cx otherwise)"""
    return [("raw", f"IF({cond},{wx(cx - 5, w)},{wx(cx, w)})", "Height", "0", "-1"),
            ("raw", f"IF({cond},{wx(cx + 5, w)},{wx(cx, w)})", "Height", "0", "-1")]


DELAY = Choice("Delay", T("Verzögerung", "Delay", "Retardo", "Ritardo", "Temporisation"),
               T("Ohne, beim Anzug (Schließen) oder beim Abfall (Öffnen) verzögert", "None, delayed on operating (closing) or on release (opening)",
                 "Sin retardo, retardado a la conexión o a la desconexión", "Senza, ritardato all'eccitazione o alla diseccitazione",
                 "Sans, temporisé au travail ou au repos"),
               [T("Unverzögert", "Not delayed", "Sin retardo", "Non ritardato", "Non temporisé"),
                T("Anzugverzögert", "Delayed on operating", "Retardo a la conexión", "Ritardato all'eccitazione", "Temporisé au travail"),
                T("Abfallverzögert", "Delayed on release", "Retardo a la desconexión", "Ritardato alla diseccitazione", "Temporisé au repos")])


def delay_marks(cx):
    """delayed (IEC 60617-7): the "parachute" on the blade; like a canopy its bulge faces away from the
    motion it brakes: operating (the blade moves to the right) -> "(", release -> ")"; the blade moves the
    same way in make, break and change-over contacts, so the mark is the same"""
    a, b = round(cx - 3.4, 3), round(cx - 4.6, 3)
    return [path([("M", a, 11.9), ("A", a, 8.3, b, 10.1)], show="User.Delay=1"),
            line((b, 10.1), blade_mid(cx), show="User.Delay=1"),
            path([("M", b, 11.9), ("A", b, 8.3, a, 10.1)], show="User.Delay=2"),
            line((a, 10.1), blade_mid(cx), show="User.Delay=2")]

# ---------------------------------------------------------------- make contact (07-02-01)
add(Sym(
    "Make contact", "make_contact", 10, 20,
    T("Schließer", "Make contact", "Contacto de cierre", "Contatto di chiusura", "Contact à fermeture"),
    T("Schließer (Arbeitskontakt) nach IEC 60617-7: in Ruhestellung offen; auch anzug- oder abfallverzögert.",
      "Make contact (normally open) to IEC 60617-7: open at rest; also delayed on operating or on release.",
      "Contacto de cierre (normalmente abierto) según IEC 60617-7: abierto en reposo; también con retardo a la conexión o a la desconexión.",
      "Contatto di chiusura (normalmente aperto) secondo IEC 60617-7: aperto a riposo; anche ritardato all'eccitazione o alla diseccitazione.",
      "Contact à fermeture (normalement ouvert) selon la CEI 60617-7 : ouvert au repos ; aussi temporisé au travail ou au repos."),
    T("Schließer, Arbeitskontakt, Kontakt, NO, Schalter, SPST, Schließkontakt, verzögert, IEC 60617-7",
      "make contact, normally open, NO, contact, switch, SPST, delayed, IEC 60617-7",
      "contacto de cierre, normalmente abierto, NA, contacto, interruptor, retardado, IEC 60617-7",
      "contatto di chiusura, normalmente aperto, NA, contatto, interruttore, ritardato, IEC 60617-7",
      "contact à fermeture, normalement ouvert, NO, contact, interrupteur, temporisé, CEI 60617-7"),
    V2,
    [make(5), delay_marks(5)],
    text="right",
    choices=[DELAY],
    comment="Schließer (IEC 60617-7 Kontakt, Arbeitskontakt): Anschlüsse oben und unten, das bewegliche Kontaktstück\n"
            "schräg nach links oben, in Ruhe offen.  Verzögerung im Kontextmenü: der Bogen des Verzögerungsglieds\n"
            "(IEC 60617-7, „Fallschirm“) am Kontaktstück; die Wölbung zeigt wie ein Schirm gegen die gebremste\n"
            "Bewegung (anzugverzögert „(“, abfallverzögert „)“).",
))

# ---------------------------------------------------------------- break contact (07-02-03)
add(Sym(
    "Break contact", "break_contact", 10, 20,
    T("Öffner", "Break contact", "Contacto de apertura", "Contatto di apertura", "Contact à ouverture"),
    T("Öffner (Ruhekontakt) nach IEC 60617-7: in Ruhestellung geschlossen; auch anzug- oder abfallverzögert.",
      "Break contact (normally closed) to IEC 60617-7: closed at rest; also delayed on operating or on release.",
      "Contacto de apertura (normalmente cerrado) según IEC 60617-7: cerrado en reposo; también con retardo a la conexión o a la desconexión.",
      "Contatto di apertura (normalmente chiuso) secondo IEC 60617-7: chiuso a riposo; anche ritardato all'eccitazione o alla diseccitazione.",
      "Contact à ouverture (normalement fermé) selon la CEI 60617-7 : fermé au repos ; aussi temporisé au travail ou au repos."),
    T("Öffner, Ruhekontakt, Kontakt, NC, Unterbrecher, Schalter, verzögert, IEC 60617-7",
      "break contact, normally closed, NC, contact, switch, delayed, IEC 60617-7",
      "contacto de apertura, normalmente cerrado, NC, contacto, interruptor, retardado, IEC 60617-7",
      "contatto di apertura, normalmente chiuso, NC, contatto, interruttore, ritardato, IEC 60617-7",
      "contact à ouverture, normalement fermé, NF, contact, interrupteur, temporisé, CEI 60617-7"),
    V2, [brk(5), delay_marks(5)], text="right", choices=[DELAY],
    comment="Öffner (IEC 60617-7, Ruhekontakt): das feste Kontaktstück knickt nach links unter die Spitze des\n"
            "beweglichen, in Ruhe geschlossen.  Verzögerung im Kontextmenü wie beim Schließer (das Kontaktstück\n"
            "bewegt sich beim Betätigen ebenfalls nach rechts).  Visios „Unterbrecher“ und „Verzögerte\n"
            "Unterbrechung 1/2“.",
))

# ---------------------------------------------------------------- change-over contact (07-02-04)
add(Sym(
    "Change-over contact", "changeover_contact", 10, 20,
    T("Wechsler", "Change-over contact", "Contacto conmutado", "Contatto di scambio", "Contact inverseur"),
    T("Wechsler nach IEC 60617-7: ein beweglicher Kontakt zwischen Öffner (links) und Schließer (rechts); auch verzögert.",
      "Change-over contact to IEC 60617-7: one moving contact between the break side (left) and the make side (right); also delayed.",
      "Contacto conmutado según IEC 60617-7: un contacto móvil entre el lado de apertura (izquierda) y el de cierre (derecha); también retardado.",
      "Contatto di scambio secondo IEC 60617-7: un contatto mobile tra il lato di apertura (sinistra) e quello di chiusura (destra); anche ritardato.",
      "Contact inverseur selon la CEI 60617-7 : un contact mobile entre le côté ouverture (gauche) et le côté fermeture (droite) ; aussi temporisé."),
    T("Wechsler, Umschalter, Wechselkontakt, SPDT, Kontakt, verzögert, IEC 60617-7",
      "change-over contact, changeover, SPDT, two-way contact, contact, delayed, IEC 60617-7",
      "contacto conmutado, conmutador, SPDT, contacto, retardado, IEC 60617-7",
      "contatto di scambio, deviatore, SPDT, contatto, ritardato, IEC 60617-7",
      "contact inverseur, inverseur, SPDT, contact, temporisé, CEI 60617-7"),
    [(5, 0, "D"), (0, 20, "U"), (10, 20, "U")],
    [line((5, 0), (5, PIV)), blade(5), line((0, 20), (0, FIX), (2.6, FIX)), line((10, 20), (10, FIX)), delay_marks(5)],
    text="right", choices=[DELAY],
    comment="Wechsler (IEC 60617-7): gemeinsamer Anschluss unten, das bewegliche Kontaktstück liegt am Öffner\n"
            "links oben (Anschluss bei x 0), der Schließer rechts oben (x 10).  Verzögerung im Kontextmenü wie beim\n"
            "Schließer.  Visios „Wechslerkontakt“.",
))

# ---------------------------------------------------------------- push-button (07-07-02 with 02-13-05)
add(Sym(
    "Push-button", "push_button", 20, 20,
    T("Taster", "Push-button", "Pulsador", "Pulsante", "Bouton-poussoir"),
    T("Taster nach IEC 60617-7: handbetätigt durch Drücken, mit selbsttätigem Rückgang; Schließer oder Öffner.",
      "Push-button to IEC 60617-7: manually operated by pushing, returning by itself; make or break contact.",
      "Pulsador según IEC 60617-7: accionado a mano por presión, con retorno automático; contacto de cierre o de apertura.",
      "Pulsante secondo IEC 60617-7: azionato a mano per pressione, con ritorno automatico; contatto di chiusura o di apertura.",
      "Bouton-poussoir selon la CEI 60617-7 : commandé à la main par poussée, à rappel automatique ; contact à fermeture ou à ouverture."),
    T("Taster, Drucktaster, Tastschalter, Drücken, Schließer, Öffner, Handbetätigung, Ein, Aus, IEC 60617-7",
      "push-button, push button switch, pushing, make contact, break contact, manual, start, stop, IEC 60617-7",
      "pulsador, botón, presión, contacto de cierre, contacto de apertura, manual, marcha, paro, IEC 60617-7",
      "pulsante, pulsantiera, pressione, contatto di chiusura, contatto di apertura, manuale, marcia, arresto, IEC 60617-7",
      "bouton-poussoir, poussoir, poussée, contact à fermeture, contact à ouverture, manuel, marche, arrêt, CEI 60617-7"),
    V2W,
    [make(15, show="User.Contact=0"), brk(15, show="User.Contact=1"),
     link(15, 4.4), push(3, blade_mid(15)[1])],
    text="right", choices=[CONTACT],
    comment="Taster (IEC 60617-7, Drucktaster mit selbsttätigem Rückgang): Kontakt rechts (Anschlüsse bei x 15), die\n"
            "Wirkverbindung gestrichelt vom Kontaktstück nach links zur Betätigung durch Drücken (IEC 60617-2, eckige\n"
            "Klammer).  Schließer oder Öffner im Kontextmenü.  Visios „Tastschalter“.",
))

# ---------------------------------------------------------------- position switch (07-08-01, -02)
add(Sym(
    "Position switch", "position_switch", 10, 20,
    T("Positionsschalter", "Position switch", "Interruptor de posición", "Interruttore di posizione", "Interrupteur de position"),
    T("Positionsschalter (Endschalter) nach IEC 60617-7: Kontakt mit dem Kennzeichen der Positionsbetätigung; Schließer, Öffner oder Wechsler.",
      "Position switch (limit switch) to IEC 60617-7: a contact with the qualifier of position operation; make, break or change-over contact.",
      "Interruptor de posición (final de carrera) según IEC 60617-7: contacto con el símbolo de accionamiento por posición; cierre, apertura o conmutado.",
      "Interruttore di posizione (finecorsa) secondo IEC 60617-7: contatto con il simbolo di azionamento per posizione; chiusura, apertura o scambio.",
      "Interrupteur de position (fin de course) selon la CEI 60617-7 : contact avec le symbole de commande par position ; fermeture, ouverture ou inverseur."),
    T("Positionsschalter, Endschalter, Grenzschalter, Grenztaster, Schließer, Öffner, Wechsler, IEC 60617-7",
      "position switch, limit switch, end switch, make contact, break contact, change-over, IEC 60617-7",
      "interruptor de posición, final de carrera, límite, cierre, apertura, conmutado, IEC 60617-7",
      "interruttore di posizione, finecorsa, fine corsa, chiusura, apertura, scambio, IEC 60617-7",
      "interrupteur de position, fin de course, contact de position, fermeture, ouverture, inverseur, CEI 60617-7"),
    # (JD35) the first two points as before (top, bottom); the change-over moves the top one to its break
    # side (x 0) and puts the third on its make side (x 10), else the third lies on the top one
    [co_pins(5, 10)[0], (5, 0, "D"), co_pins(5, 10)[1]],
    [make(5, show="User.Contact=0"), brk(5, show="User.Contact=1"), changeover(5, show="User.Contact=2"),
     line((blade_mid(5)[0] - 0.2, blade_mid(5)[1] + 0.5), (blade_mid(5)[0] - 2.2, blade_mid(5)[1] + 0.5),
          (blade_mid(5)[0] - 1.2, blade_mid(5)[1] - 1.4), (blade_mid(5)[0] - 0.2, blade_mid(5)[1] + 0.5))],
    text="right", choices=[CONTACT3],
    comment="Positionsschalter (IEC 60617-7): Schließer, Öffner oder Wechsler (Kontextmenü) mit dem Kennzeichen\n"
            "der Positionsbetätigung, einem kleinen Dreieck am Kontaktstück.  Beim Wechsler liegt der erste\n"
            "Verbindungspunkt am Öffner (x 0), der dritte am Schließer (x 10); sonst liegt der dritte auf dem\n"
            "ersten.  Visios „Grenzschalter“, „Grenzschalter n/a“ und „Grenzschalter offen/geschlossen“.",
))

# ---------------------------------------------------------------- circuit-breaker (07-13-05)
add(Sym(
    "Circuit-breaker", "circuit_breaker", 10, 20,
    T("Leistungsschalter", "Circuit-breaker", "Interruptor automático", "Interruttore automatico", "Disjoncteur"),
    T("Leistungsschalter nach IEC 60617-7: Schließer mit dem Kreuz der Leistungsschalterfunktion am festen Kontakt.",
      "Circuit-breaker to IEC 60617-7: a make contact with the cross of the circuit-breaker function at the fixed contact.",
      "Interruptor automático según IEC 60617-7: contacto de cierre con la cruz de la función de interruptor automático en el contacto fijo.",
      "Interruttore automatico secondo IEC 60617-7: contatto di chiusura con la croce della funzione di interruttore al contatto fisso.",
      "Disjoncteur selon la CEI 60617-7 : contact à fermeture avec la croix de la fonction disjoncteur au contact fixe."),
    T("Leistungsschalter, Schutzschalter, Schaltkreisunterbrecher, Trennung, Kurzschluss, IEC 60617-7",
      "circuit-breaker, breaker, power switch, protection, short circuit, IEC 60617-7",
      "interruptor automático, disyuntor, protección, cortocircuito, IEC 60617-7",
      "interruttore automatico, interruttore di potenza, protezione, cortocircuito, IEC 60617-7",
      "disjoncteur, interrupteur de puissance, protection, court-circuit, CEI 60617-7"),
    V2,
    [make(5), line((4, FIX + 1), (6, FIX - 1)), line((4, FIX - 1), (6, FIX + 1))],
    text="right",
    comment="Leistungsschalter (IEC 60617-7): Schließer mit dem Kennzeichen Leistungsschalterfunktion (ein Kreuz)\n"
            "am Ende des festen Kontakts.  Visios „Schaltkreisunterbrecher“.",
))

# ---------------------------------------------------------------- relay coil (07-15-01, -07, -08, -21)
add(Sym(
    "Relay coil", "relay_coil", 20, 20,
    T("Relaisspule", "Relay coil", "Bobina de relé", "Bobina di relè", "Bobine de relais"),
    T("Spule eines Relais oder Schützes nach IEC 60617-7: ein Rechteck, Anschlüsse A1 oben, A2 unten; auch verzögert oder für Wechselstrom.",
      "Coil of a relay or contactor to IEC 60617-7: a rectangle, terminals A1 at the top, A2 at the bottom; also delayed or for AC.",
      "Bobina de relé o contactor según IEC 60617-7: un rectángulo, bornes A1 arriba y A2 abajo; también retardada o de corriente alterna.",
      "Bobina di relè o contattore secondo IEC 60617-7: un rettangolo, morsetti A1 in alto e A2 in basso; anche ritardata o in alternata.",
      "Bobine de relais ou de contacteur selon la CEI 60617-7 : un rectangle, bornes A1 en haut et A2 en bas ; aussi temporisée ou en alternatif."),
    T("Relaisspule, Relais, Schütz, Spule, Antrieb, A1, A2, abfallverzögert, anzugverzögert, IEC 60617-7",
      "relay coil, relay, contactor, coil, operating device, A1, A2, slow-release, slow-operating, IEC 60617-7",
      "bobina de relé, relé, contactor, bobina, A1, A2, retardo, IEC 60617-7",
      "bobina di relè, relè, contattore, bobina, A1, A2, ritardo, IEC 60617-7",
      "bobine de relais, relais, contacteur, bobine, A1, A2, temporisation, CEI 60617-7"),
    [(10, 20, "U"), (10, 0, "D")],
    [rect(5, 7.5, 15, 12.5), line((10, 20), (10, 12.5)), line((10, 0), (10, 7.5)),
     # slow-release: a solid rectangle beside it; slow-operating: one with a cross; AC: the sine sign inside
     ink((2, 7.5), (5, 7.5), (5, 12.5), (2, 12.5), show="User.Type=1"),
     rect(2, 7.5, 5, 12.5, show="User.Type=2"), line((2, 7.5), (5, 12.5), show="User.Type=2"), line((2, 12.5), (5, 7.5), show="User.Type=2"),
     path([("M", 7.6, 10), ("A", 10, 10, 8.8, 11.2), ("A", 12.4, 10, 11.2, 8.8)], show="User.Type=3")],
    text="right",
    choices=[Choice("Type", T("Art", "Kind", "Tipo", "Tipo", "Type"),
                    T("Allgemein, abfallverzögert, anzugverzögert oder Wechselstromrelais", "General, slow-release, slow-operating or AC relay",
                      "General, retardo a la desconexión, retardo a la conexión o relé de alterna",
                      "Generale, ritardato alla diseccitazione, ritardato all'eccitazione o relè in alternata",
                      "Générale, temporisée au repos, temporisée au travail ou relais alternatif"),
                    [T("Allgemein", "General", "General", "Generale", "Générale"),
                     T("Abfallverzögert", "Slow-release", "Retardo a la desconexión", "Ritardato alla diseccitazione", "Temporisée au repos"),
                     T("Anzugverzögert", "Slow-operating", "Retardo a la conexión", "Ritardato all'eccitazione", "Temporisée au travail"),
                     T("Wechselstrom", "AC relay", "Corriente alterna", "Corrente alternata", "Alternatif")])],
    comment="Relaisspule, Antrieb (IEC 60617-7): Rechteck 10 x 5 mm, Anschlüsse A1 oben, A2 unten.  Art im\n"
            "Kontextmenü: abfallverzögert (volles Rechteck daneben), anzugverzögert (Rechteck mit Kreuz),\n"
            "Wechselstromrelais (Sinuszeichen).  Visios „Relaisspule“.",
))

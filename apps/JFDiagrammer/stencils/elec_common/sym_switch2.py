# sym_switch2.py -- (JD35) more symbols of "Schalter und Relais" (stencils/elec_switches, SH-068) for
# make_electrical.py: relay with contact, contactor, disconnector, fuse, signal lamp, manual switches
# (one- and two-pole, with detent or automatic return), push-button with two contacts, emergency stop,
# multi-position switch, switches operated by a non-electrical quantity, protective switches and the
# release.  IEC 60617-7 with the actuators and mechanical marks of IEC 60617-2, DIN EN form (F14), drawn
# anew; no IEEE 315 forms.  Same layout as sym_switch.py: contacts upright (terminals at the top and the
# bottom, the common one of a change-over at the bottom), the actuator on the left, joined to the blade by
# the dashed mechanical link.  Coordinates in mm inside the box (x right, y up); boxes multiples of 10 mm,
# terminals on the 5 mm grid.

from make_electrical import T, Sym, Choice, line, rect, circle, body, ink, path, arrow
from strokes import text
from sym_switch import (PIV, FIX, blade, blade_mid, make, brk, dashed, push, manual, changeover, wx, co_pins,
                        CONTACT, CONTACT3)

SYMBOLS = []
CAT = "Electrical;Switch"
LY = blade_mid(0)[1]   # the height of the link: the blade's middle (10.1)


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def r3(v):
    return round(v, 3)


# ---------------------------------------------------------------- actuators and marks (IEC 60617-2)
# the actuator sits at the link's left end xa (on the line y), drawn to the left of it

def actuator(xa, y, k, show=None):
    """0 manual, general (a bar); 1 pushing ("[" open to the switch); 2 pulling ("]"); 3 turning (a
    step); 4 mushroom head (emergency, a half disc with its flat side to the link)"""
    if k == 0:
        return manual(xa, y, show=show)
    if k == 1:
        return push(r3(xa - 1.4), y, show=show)
    if k == 2:
        return [line((r3(xa - 1.4), y + 2), (xa, y + 2), (xa, y - 2), (r3(xa - 1.4), y - 2), show=show)]
    if k == 3:
        return [line((r3(xa - 1.4), r3(y + 2)), (xa, r3(y + 2)), (xa, r3(y - 2)), (r3(xa + 1.4), r3(y - 2)), show=show)]
    return [path([("M", xa, r3(y + 2)), ("A", xa, r3(y - 2), r3(xa - 2), y), ("L", xa, r3(y + 2))], show=show)]


def detent(xm, y, show=None):
    """stay-put, detent (Rastung): a notch (V) across the link"""
    return [line((r3(xm - 1.0), r3(y + 1.3)), (xm, r3(y - 1.0)), (r3(xm + 1.0), r3(y + 1.3)), show=show)]


def auto_return(xm, y, left=True, show=None):
    """automatic return (selbsttätiger Rückgang): an open triangle on the link, its point in the
    direction of the return"""
    k = -1 if left else 1
    tip = (r3(xm + k * 1.1), y)
    bx = r3(xm - k * 0.9)
    return [line(tip, (bx, r3(y + 1.15)), (bx, r3(y - 1.15)), tip, show=show)]


def thermal(cx, cy, show=None):
    """the thermal effect (IEC 60617-2, bimetal): a step"""
    return [line((r3(cx - 1), r3(cy - 0.8)), (cx, r3(cy - 0.8)), (cx, r3(cy + 0.8)), (r3(cx + 1), r3(cy + 0.8)), show=show)]


def cross(cx, cy, a=1.0, show=None):
    """the circuit-breaker function (IEC 60617-7): a cross at the end of the fixed contact"""
    return [line((cx - a, cy + a), (cx + a, cy - a), show=show), line((cx - a, cy - a), (cx + a, cy + a), show=show)]


ACTUATOR = Choice("Actuator", T("Betätigung", "Actuator", "Accionamiento", "Azionamento", "Commande"),
                  T("Handbetätigung allgemein, durch Drücken, Ziehen oder Drehen (IEC 60617-2)",
                    "Manual operation, general, by pushing, pulling or turning (IEC 60617-2)",
                    "Accionamiento manual general, por presión, tracción o giro (IEC 60617-2)",
                    "Azionamento manuale generale, a pressione, a trazione o a rotazione (IEC 60617-2)",
                    "Commande manuelle générale, par poussée, traction ou rotation (CEI 60617-2)"),
                  [T("Hand, allgemein", "Manual, general", "Manual, general", "Manuale, generale", "Manuelle, générale"),
                   T("Drücken", "Pushing", "Presión", "Pressione", "Poussée"),
                   T("Ziehen", "Pulling", "Tracción", "Trazione", "Traction"),
                   T("Drehen", "Turning", "Giro", "Rotazione", "Rotation")])

CONTACT5 = Choice("Contact", T("Kontakt", "Contact", "Contacto", "Contatto", "Contact"),
                  T("Schließer, Öffner oder Wechsler (mit oder ohne Unterbrechung, mit Mittelstellung)",
                    "Make, break or change-over contact (break-before-make, make-before-break, centre-off)",
                    "Cierre, apertura o conmutado (con o sin interrupción, con posición central)",
                    "Chiusura, apertura o scambio (con o senza interruzione, con posizione centrale)",
                    "Fermeture, ouverture ou inverseur (avec ou sans coupure, à position médiane)"),
                  [T("Schließer", "Make contact", "Cierre (NA)", "Chiusura (NA)", "Fermeture (NO)"),
                   T("Öffner", "Break contact", "Apertura (NC)", "Apertura (NC)", "Ouverture (NF)"),
                   T("Wechsler", "Change-over contact", "Conmutado", "Scambio", "Inverseur"),
                   T("Wechsler ohne Unterbrechung", "Change-over, make-before-break", "Conmutado sin interrupción",
                     "Scambio senza interruzione", "Inverseur sans coupure"),
                   T("Wechsler mit Mittelstellung", "Change-over with centre-off", "Conmutado con posición central",
                     "Scambio con posizione centrale", "Inverseur à position médiane")])

RETURN = Choice("Return", T("Rückstellung", "Return", "Retorno", "Ritorno", "Rappel"),
                T("Ohne Angabe, mit Rastung (bleibt stehen) oder mit selbsttätigem Rückgang (IEC 60617-2)",
                  "Not stated, with detent (stay-put) or with automatic return (IEC 60617-2)",
                  "Sin indicar, con retención (se queda) o con retorno automático (IEC 60617-2)",
                  "Non indicato, con ritenuta (resta in posizione) o con ritorno automatico (IEC 60617-2)",
                  "Non indiqué, à accrochage (reste en position) ou à rappel automatique (CEI 60617-2)"),
                [T("Ohne Angabe", "Not stated", "Sin indicar", "Non indicato", "Non indiqué"),
                 T("Mit Rastung", "With detent", "Con retención", "Con ritenuta", "À accrochage"),
                 T("Selbsttätiger Rückgang", "Automatic return", "Retorno automático", "Ritorno automatico", "Rappel automatique")])


def contact5(cx, show_of):
    """the five contacts of CONTACT5 at cx; show_of(k) the condition of contact k"""
    return [make(cx, show=show_of(0)), brk(cx, show=show_of(1)), changeover(cx, show=show_of(2)),
            # make-before-break: the make side reaches over the blade's tip (it is touched before the
            # blade leaves the break side)
            line((cx, 0), (cx, PIV), show=show_of(3)), blade(cx, show_of(3)),
            line((cx - 5, 20), (cx - 5, FIX), (r3(cx - 2.4), FIX), show=show_of(3)),
            line((cx + 5, 20), (cx + 5, 15.4), (r3(cx - 3.6), 15.4), show=show_of(3)),
            # centre-off: the blade upright between the two fixed contacts
            line((cx, 0), (cx, 13.4), show=show_of(4)),
            line((cx - 5, 20), (cx - 5, FIX), (r3(cx - 2.4), FIX), show=show_of(4)),
            line((cx + 5, 20), (cx + 5, FIX), (r3(cx + 2.4), FIX), show=show_of(4))]


# ---------------------------------------------------------------- relay (07-15-01 with a contact)
COIL = Choice("Coil", T("Spule", "Coil", "Bobina", "Bobina", "Bobine"),
              T("Allgemein, abfallverzögert, anzugverzögert oder Wechselstromrelais", "General, slow-release, slow-operating or AC relay",
                "General, retardo a la desconexión, retardo a la conexión o relé de alterna",
                "Generale, ritardato alla diseccitazione, ritardato all'eccitazione o relè in alternata",
                "Générale, temporisée au repos, temporisée au travail ou relais alternatif"),
              [T("Allgemein", "General", "General", "Generale", "Générale"),
               T("Abfallverzögert", "Slow-release", "Retardo a la desconexión", "Ritardato alla diseccitazione", "Temporisée au repos"),
               T("Anzugverzögert", "Slow-operating", "Retardo a la conexión", "Ritardato all'eccitazione", "Temporisée au travail"),
               T("Wechselstrom", "AC relay", "Corriente alterna", "Corrente alternata", "Alternatif")])
add(Sym(
    "Relay", "relay", 30, 20,
    T("Relais (Spule mit Kontakt)", "Relay (coil with contact)", "Relé (bobina con contacto)", "Relè (bobina con contatto)",
      "Relais (bobine avec contact)"),
    T("Relais nach IEC 60617-7 in zusammenhängender Darstellung: die Spule links, ein Kontakt rechts, verbunden durch die Wirkverbindung.",
      "Relay to IEC 60617-7 in attached representation: the coil on the left, a contact on the right, joined by the mechanical link.",
      "Relé según IEC 60617-7 en representación agrupada: la bobina a la izquierda, un contacto a la derecha, unidos por el enlace mecánico.",
      "Relè secondo IEC 60617-7 in rappresentazione raggruppata: la bobina a sinistra, un contatto a destra, uniti dal collegamento meccanico.",
      "Relais selon la CEI 60617-7 en représentation assemblée : la bobine à gauche, un contact à droite, reliés par la liaison mécanique."),
    T("Relais, Spule, Kontakt, Wirkverbindung, Schließer, Öffner, Wechsler, IEC 60617-7",
      "relay, coil, contact, mechanical link, make contact, break contact, change-over, IEC 60617-7",
      "relé, bobina, contacto, enlace mecánico, cierre, apertura, conmutado, IEC 60617-7",
      "relè, bobina, contatto, collegamento meccanico, chiusura, apertura, scambio, IEC 60617-7",
      "relais, bobine, contact, liaison mécanique, fermeture, ouverture, inverseur, CEI 60617-7"),
    [(10, 20, "U"), (10, 0, "D"), co_pins(25, 30)[0], (25, 0, "D"), co_pins(25, 30)[1]],
    [rect(5, 7.5, 15, 12.5), line((10, 20), (10, 12.5)), line((10, 0), (10, 7.5)),
     ink((2, 7.5), (5, 7.5), (5, 12.5), (2, 12.5), show="User.Coil=1"),
     rect(2, 7.5, 5, 12.5, show="User.Coil=2"), line((2, 7.5), (5, 12.5), show="User.Coil=2"), line((2, 12.5), (5, 7.5), show="User.Coil=2"),
     path([("M", 7.6, 10), ("A", 10, 10, 8.8, 11.2), ("A", 12.4, 10, 11.2, 8.8)], show="User.Coil=3"),
     make(25, show="User.Contact=0"), brk(25, show="User.Contact=1"), changeover(25, show="User.Contact=2"),
     dashed((15, LY), blade_mid(25))],
    text="right", choices=[CONTACT3, COIL],
    comment="Relais in zusammenhängender Darstellung (IEC 60617-7, Spule 07-15-01 mit Kontakt): Spule 10 x 5 mm\n"
            "links (A1 oben, A2 unten bei x 10), der Kontakt rechts bei x 25, die gestrichelte Wirkverbindung\n"
            "vom Spulenrand zum Kontaktstück.  Kontakt (Schließer, Öffner, Wechsler; beim Wechsler wandern die\n"
            "Punkte 3 und 5 auf x 20 und 30) und Spulenart (wie Relaisspule) im Kontextmenü.  Visios „Relais“.",
))

# ---------------------------------------------------------------- contactor (07-13-02, -04)
add(Sym(
    "Contactor", "contactor", 10, 20,
    T("Schütz (Hauptkontakt)", "Contactor (main contact)", "Contactor (contacto principal)", "Contattore (contatto principale)",
      "Contacteur (contact principal)"),
    T("Hauptkontakt eines Schützes nach IEC 60617-7: Schließer oder Öffner mit dem Halbkreis der Schützfunktion am festen Kontakt.",
      "Main contact of a contactor to IEC 60617-7: make or break contact with the half circle of the contactor function at the fixed contact.",
      "Contacto principal de un contactor según IEC 60617-7: cierre o apertura con el semicírculo de la función de contactor en el contacto fijo.",
      "Contatto principale di un contattore secondo IEC 60617-7: chiusura o apertura con il semicerchio della funzione di contattore al contatto fisso.",
      "Contact principal d'un contacteur selon la CEI 60617-7 : fermeture ou ouverture avec le demi-cercle de la fonction contacteur au contact fixe."),
    T("Schütz, Hauptkontakt, Hauptstromkreis, Leistungsschütz, Schließer, Öffner, IEC 60617-7",
      "contactor, main contact, power contact, main circuit, make contact, break contact, IEC 60617-7",
      "contactor, contacto principal, circuito principal, cierre, apertura, IEC 60617-7",
      "contattore, contatto principale, circuito di potenza, chiusura, apertura, IEC 60617-7",
      "contacteur, contact principal, circuit de puissance, fermeture, ouverture, CEI 60617-7"),
    [(5, 20, "U"), (5, 0, "D")],
    [make(5, show="User.Contact=0"), brk(5, show="User.Contact=1"),
     path([("M", 5, FIX), ("A", 5, FIX + 2.4, 6.2, FIX + 1.2)])],
    text="right", choices=[CONTACT],
    comment="Schütz, Hauptkontakt (IEC 60617-7): Schließer oder Öffner (Kontextmenü) mit dem Kennzeichen\n"
            "Schützfunktion, einem Halbkreis (Durchmesser 2,4 mm) am Ende des festen Kontakts.  Unsicher: die Lage\n"
            "des Halbkreises (hier nach rechts gewölbt, vom Kontaktstück weg).",
))

# ---------------------------------------------------------------- disconnector, switch-disconnector (07-13-06, -08)
add(Sym(
    "Disconnector", "disconnector", 10, 20,
    T("Trennschalter", "Disconnector", "Seccionador", "Sezionatore", "Sectionneur"),
    T("Trennschalter (Trenner) nach IEC 60617-7: Schließer mit dem Querstrich der Trennerfunktion; auch Lasttrennschalter.",
      "Disconnector (isolator) to IEC 60617-7: a make contact with the bar of the disconnector function; also switch-disconnector.",
      "Seccionador según IEC 60617-7: contacto de cierre con la barra de la función de seccionador; también interruptor-seccionador.",
      "Sezionatore secondo IEC 60617-7: contatto di chiusura con la barra della funzione di sezionatore; anche interruttore di manovra-sezionatore.",
      "Sectionneur selon la CEI 60617-7 : contact à fermeture avec la barre de la fonction sectionneur ; aussi interrupteur-sectionneur."),
    T("Trennschalter, Trenner, Lasttrennschalter, Isolator, Freischalten, Sicherheitsschalter, IEC 60617-7",
      "disconnector, isolator, switch-disconnector, load-break switch, isolating switch, safety switch, IEC 60617-7",
      "seccionador, interruptor-seccionador, aislador, seccionamiento, interruptor de seguridad, IEC 60617-7",
      "sezionatore, interruttore di manovra-sezionatore, isolatore, sezionamento, interruttore di sicurezza, IEC 60617-7",
      "sectionneur, interrupteur-sectionneur, isolateur, sectionnement, interrupteur de sécurité, CEI 60617-7"),
    [(5, 20, "U"), (5, 0, "D")],
    [line((5, 0), (5, PIV)), blade(5), line((3.6, FIX), (6.4, FIX)),
     line((5, 20), (5, FIX), show="User.Type=0"),
     line((5, 20), (5, 15.6), show="User.Type=1"), circle(5, 14.7, 0.9, kind="line", show="User.Type=1"),
     line((5, 13.8), (5, FIX), show="User.Type=1")],
    text="right",
    choices=[Choice("Type", T("Art", "Kind", "Tipo", "Tipo", "Type"),
                    T("Trennschalter oder Lasttrennschalter", "Disconnector or switch-disconnector", "Seccionador o interruptor-seccionador",
                      "Sezionatore o interruttore di manovra-sezionatore", "Sectionneur ou interrupteur-sectionneur"),
                    [T("Trennschalter", "Disconnector", "Seccionador", "Sezionatore", "Sectionneur"),
                     T("Lasttrennschalter", "Switch-disconnector", "Interruptor-seccionador", "Interruttore di manovra-sezionatore",
                       "Interrupteur-sectionneur")])],
    comment="Trennschalter (IEC 60617-7): Schließer mit dem Kennzeichen Trennerfunktion, einem Querstrich 2,8 mm am\n"
            "Ende des festen Kontakts.  Art im Kontextmenü: Lasttrennschalter (dazu der Kreis der\n"
            "Lasttrennerfunktion im festen Kontakt).  Visios „Trennschalter“, „Isolator“ und „Sicherheitsschalter“\n"
            "(der amerikanische safety switch ist ein Lasttrennschalter).  Unsicher: Lage des Kreises.",
))

# ---------------------------------------------------------------- fuse (07-21-01, -02, -07)
# the fuse-disconnector's fuse lies on the blade: a rectangle around its middle
_u = ((-3.6) / 8.955, 8.2 / 8.955)
_n = (_u[1], -_u[0])
_m = blade_mid(5)
FUSE_BLADE = [(r3(_m[0] + a * 2.6 * _u[0] + b * 1.1 * _n[0]), r3(_m[1] + a * 2.6 * _u[1] + b * 1.1 * _n[1]))
              for a, b in ((-1, -1), (-1, 1), (1, 1), (1, -1))]
add(Sym(
    "Fuse", "fuse", 10, 20,
    T("Sicherung", "Fuse", "Fusible", "Fusibile", "Fusible"),
    T("Sicherung nach IEC 60617-7, senkrecht: ein Rechteck mit durchgehender Leitung; auch mit gekennzeichneter Netzseite oder als Sicherungstrennschalter.",
      "Fuse to IEC 60617-7, upright: a rectangle with the line through it; also with the supply side marked or as a fuse-disconnector.",
      "Fusible según IEC 60617-7, vertical: un rectángulo atravesado por la línea; también con el lado de la red marcado o como seccionador fusible.",
      "Fusibile secondo IEC 60617-7, verticale: un rettangolo attraversato dalla linea; anche con il lato rete marcato o come sezionatore con fusibili.",
      "Fusible selon la CEI 60617-7, vertical : un rectangle traversé par la ligne ; aussi avec le côté réseau marqué ou en sectionneur à fusibles."),
    T("Sicherung, Schmelzsicherung, Feinsicherung, Sicherungstrennschalter, NH-Sicherung, F, IEC 60617-7",
      "fuse, fuse-link, cartridge fuse, fuse-disconnector, fuse switch, F, IEC 60617-7",
      "fusible, cartucho fusible, seccionador fusible, protección, F, IEC 60617-7",
      "fusibile, cartuccia fusibile, sezionatore con fusibili, protezione, F, IEC 60617-7",
      "fusible, cartouche fusible, sectionneur à fusibles, protection, F, CEI 60617-7"),
    [(5, 20, "U"), (5, 0, "D")],
    [rect(3.5, 5, 6.5, 15, show="User.Type<2"), line((5, 0), (5, 20), show="User.Type<2"),
     ink((3.5, 13.8), (6.5, 13.8), (6.5, 15), (3.5, 15), show="User.Type=1"),
     body(*FUSE_BLADE, show="User.Type=2"), line((5, 0), (5, PIV), show="User.Type=2"), blade(5, "User.Type=2"),
     line((5, 20), (5, FIX), show="User.Type=2"), line((3.6, FIX), (6.4, FIX), show="User.Type=2")],
    text="right",
    choices=[Choice("Type", T("Art", "Kind", "Tipo", "Tipo", "Type"),
                    T("Sicherung, mit gekennzeichneter Netzseite (oben) oder Sicherungstrennschalter",
                      "Fuse, with the supply side marked (top) or fuse-disconnector",
                      "Fusible, con el lado de la red marcado (arriba) o seccionador fusible",
                      "Fusibile, con il lato rete marcato (in alto) o sezionatore con fusibili",
                      "Fusible, avec le côté réseau marqué (en haut) ou sectionneur à fusibles"),
                    [T("Sicherung", "Fuse", "Fusible", "Fusibile", "Fusible"),
                     T("Netzseite gekennzeichnet", "Supply side marked", "Lado de red marcado", "Lato rete marcato", "Côté réseau marqué"),
                     T("Sicherungstrennschalter", "Fuse-disconnector", "Seccionador fusible", "Sezionatore con fusibili",
                       "Sectionneur à fusibles")])],
    comment="Sicherung (IEC 60617-7): Rechteck 3 x 10 mm, die Leitung läuft durch, Anschlüsse oben und unten wie bei\n"
            "den Kontakten.  Art im Kontextmenü: Netzseite gekennzeichnet (ein voller Balken am oberen Ende des\n"
            "Rechtecks), Sicherungstrennschalter (die Sicherung liegt auf dem Kontaktstück eines Trennschalters).\n"
            "Visios „Sicherung“.",
))

# ---------------------------------------------------------------- signal lamp (08-10-01)
add(Sym(
    "Signal lamp", "signal_lamp", 10, 20,
    T("Meldeleuchte", "Signal lamp", "Lámpara de señalización", "Lampada di segnalazione", "Voyant lumineux"),
    T("Meldeleuchte (Signallampe) nach IEC 60617-8: ein Kreis mit Kreuz, Anschlüsse oben und unten wie die Kontakte.",
      "Signal lamp to IEC 60617-8: a circle with a cross, terminals at the top and the bottom like the contacts.",
      "Lámpara de señalización según IEC 60617-8: un círculo con una cruz, bornes arriba y abajo como los contactos.",
      "Lampada di segnalazione secondo IEC 60617-8: un cerchio con una croce, morsetti in alto e in basso come i contatti.",
      "Voyant lumineux selon la CEI 60617-8 : un cercle avec une croix, bornes en haut et en bas comme les contacts."),
    T("Meldeleuchte, Leuchtmelder, Signallampe, Kontrollleuchte, Lampe, Steuerlicht, H, IEC 60617-8",
      "signal lamp, indicator light, pilot light, lamp, indicator, H, IEC 60617-8",
      "lámpara de señalización, piloto, indicador luminoso, lámpara, H, IEC 60617-8",
      "lampada di segnalazione, spia, indicatore luminoso, lampada, H, IEC 60617-8",
      "voyant lumineux, lampe de signalisation, voyant, lampe, H, CEI 60617-8"),
    [(5, 20, "U"), (5, 0, "D")],
    [circle(5, 10, 3.5), line((5, 20), (5, 13.5)), line((5, 0), (5, 6.5)),
     line((2.525, 7.525), (7.475, 12.475)), line((2.525, 12.475), (7.475, 7.525))],
    text="right",
    comment="Meldeleuchte (IEC 60617-8, Leuchte allgemein): Kreis 7 mm mit Kreuz, senkrecht für Steuerstromkreise\n"
            "(Anschlüsse oben und unten).  Die Farbe (RD, GN …) gehört in die Beschriftung.  Visios „Steuerlicht“.",
))

# ---------------------------------------------------------------- manual switch (07-07-01 and variants)
XA = 4.4   # the actuator's end of the link
XM = 8.5   # the place of the detent or return mark on the link
add(Sym(
    "Manual switch", "manual_switch", 20, 20,
    T("Schalter, handbetätigt", "Switch, manually operated", "Interruptor manual", "Interruttore manuale", "Interrupteur manuel"),
    T("Handbetätigter Schalter nach IEC 60617-7: Kontakt, Wirkverbindung und Betätigung; auch Umschalter, mit Rastung oder selbsttätigem Rückgang.",
      "Manually operated switch to IEC 60617-7: contact, mechanical link and actuator; also change-over, with detent or automatic return.",
      "Interruptor de accionamiento manual según IEC 60617-7: contacto, enlace mecánico y accionamiento; también conmutador, con retención o retorno automático.",
      "Interruttore ad azionamento manuale secondo IEC 60617-7: contatto, collegamento meccanico e azionamento; anche deviatore, con ritenuta o ritorno automatico.",
      "Interrupteur à commande manuelle selon la CEI 60617-7 : contact, liaison mécanique et commande ; aussi inverseur, à accrochage ou rappel automatique."),
    T("Schalter, Handschalter, Ein-Aus-Schalter, Umschalter, Rastschalter, Rückfederung, SPST, SPDT",
      "switch, manual switch, on-off switch, change-over switch, latching switch, spring return, SPST, SPDT",
      "interruptor, interruptor manual, conmutador, con retención, rotativo, retorno por resorte, SPST, SPDT",
      "interruttore, interruttore manuale, deviatore, con ritenuta, rotativo, ritorno a molla, SPST, SPDT",
      "interrupteur, interrupteur manuel, inverseur, à accrochage, rotatif, rappel par ressort, SPST, SPDT"),
    [co_pins(15, 20, "User.Contact>=2")[0], (15, 0, "D"), co_pins(15, 20, "User.Contact>=2")[1]],
    [contact5(15, lambda k: f"User.Contact={k}"),
     dashed(blade_mid(15), (XA, LY)), dashed(blade_mid(15), (15, LY), show="User.Contact=4"),
     [actuator(XA, LY, k, show=f"User.Actuator={k}") for k in range(4)],
     detent(XM, LY, show="User.Return=1"), auto_return(XM, LY, show="User.Return=2")],
    text="right", choices=[CONTACT5, ACTUATOR, RETURN],
    comment="Schalter, handbetätigt (IEC 60617-7 mit den Betätigungen aus IEC 60617-2): Kontakt rechts bei x 15,\n"
            "die Wirkverbindung nach links zur Betätigung (Querstrich = allgemein, eckige Klammer = Drücken bzw.\n"
            "Ziehen, Stufe = Drehen).  Im Kontextmenü: Kontakt (Schließer, Öffner, Wechsler, Wechsler ohne\n"
            "Unterbrechung, Wechsler mit Mittelstellung; bei den Wechslern liegen die Punkte 1 und 3 auf x 10\n"
            "und 20), Betätigung, Rückstellung (Rastung: Kerbe quer zur Verbindung; selbsttätiger Rückgang:\n"
            "Dreieck mit der Spitze zur Betätigung).  Visios „Manueller Schalter“, „SPST“, „SPDT“, „Arretiert“,\n"
            "„Rückfederung 1/2/3“ (Rückgang, 3 mit Mittelstellung) und „Durchgang“ (Wechsler ohne Unterbrechung:\n"
            "der Schließer greift über die Spitze des Kontaktstücks).  Unsicher: die Zeichnung des Wechslers ohne\n"
            "Unterbrechung und der Rastung.",
))

# ---------------------------------------------------------------- two-pole switch
XA2 = 3.4
add(Sym(
    "Two-pole switch", "two_pole_switch", 30, 20,
    T("Schalter, zweipolig", "Switch, two-pole", "Interruptor bipolar", "Interruttore bipolare", "Interrupteur bipolaire"),
    T("Zweipoliger handbetätigter Schalter nach IEC 60617-7: zwei Kontakte auf einer Wirkverbindung; Ein-Aus- oder Umschalter.",
      "Two-pole manually operated switch to IEC 60617-7: two contacts on one mechanical link; on-off or change-over.",
      "Interruptor bipolar de accionamiento manual según IEC 60617-7: dos contactos en un enlace mecánico; interruptor o conmutador.",
      "Interruttore bipolare ad azionamento manuale secondo IEC 60617-7: due contatti su un collegamento meccanico; interruttore o deviatore.",
      "Interrupteur bipolaire à commande manuelle selon la CEI 60617-7 : deux contacts sur une liaison mécanique ; interrupteur ou inverseur."),
    T("Schalter, zweipolig, Doppelschalter, Umschalter, DPST, DPDT, Wirkverbindung, IEC 60617-7",
      "switch, two-pole, double-pole, change-over switch, DPST, DPDT, mechanical link, IEC 60617-7",
      "interruptor, bipolar, doble polo, conmutador, DPST, DPDT, IEC 60617-7",
      "interruttore, bipolare, doppio polo, deviatore, DPST, DPDT, IEC 60617-7",
      "interrupteur, bipolaire, double pôle, inverseur, DPST, DPDT, CEI 60617-7"),
    [co_pins(10, 30)[0], (10, 0, "D"), co_pins(10, 30)[1], co_pins(25, 30)[0], (25, 0, "D"), co_pins(25, 30)[1]],
    [[make(cx, show="User.Contact=0"), brk(cx, show="User.Contact=1"), changeover(cx, show="User.Contact=2")] for cx in (10, 25)]
    + [dashed(blade_mid(25), (XA2, LY)), [actuator(XA2, LY, k, show=f"User.Actuator={k}") for k in range(4)]],
    text="right", choices=[CONTACT3, ACTUATOR],
    comment="Schalter, zweipolig (IEC 60617-7): zwei gleiche Kontakte bei x 10 und 25 auf einer gestrichelten\n"
            "Wirkverbindung, die Betätigung links.  Kontakt (Schließer, Öffner, Wechsler; beim Wechsler liegen die\n"
            "Punkte 1, 3, 4, 6 auf x 5, 15, 20, 30) und Betätigung im Kontextmenü.  Visios „DPST“ und „DPDT“.",
))

# ---------------------------------------------------------------- push-button with two contacts
add(Sym(
    "Push-button, two contacts", "push_button_two", 30, 20,
    T("Taster mit Schließer und Öffner", "Push-button, make and break contact", "Pulsador con cierre y apertura",
      "Pulsante con chiusura e apertura", "Bouton-poussoir à fermeture et ouverture"),
    T("Taster nach IEC 60617-7 mit zwei Kontakten, Schließer und Öffner, auf einer Wirkverbindung; selbsttätiger Rückgang.",
      "Push-button to IEC 60617-7 with two contacts, make and break, on one mechanical link; returning by itself.",
      "Pulsador según IEC 60617-7 con dos contactos, cierre y apertura, en un enlace mecánico; retorno automático.",
      "Pulsante secondo IEC 60617-7 con due contatti, chiusura e apertura, su un collegamento meccanico; ritorno automatico.",
      "Bouton-poussoir selon la CEI 60617-7 avec deux contacts, fermeture et ouverture, sur une liaison mécanique ; rappel automatique."),
    T("Taster, Drucktaster, Schließer, Öffner, zwei Kontakte, Tastschalter, IEC 60617-7",
      "push-button, two contacts, make contact, break contact, NO NC, push switch, IEC 60617-7",
      "pulsador, dos contactos, cierre, apertura, NA NC, IEC 60617-7",
      "pulsante, due contatti, chiusura, apertura, NA NC, IEC 60617-7",
      "bouton-poussoir, deux contacts, fermeture, ouverture, NO NF, CEI 60617-7"),
    [(15, 20, "U"), (15, 0, "D"), (25, 20, "U"), (25, 0, "D")],
    [make(15), brk(25), dashed(blade_mid(25), (XA, LY)), push(3, LY)],
    text="right",
    comment="Taster mit zwei Kontakten (IEC 60617-7): Schließer bei x 15, Öffner bei x 25, eine gestrichelte\n"
            "Wirkverbindung durch beide Kontaktstücke zur Betätigung durch Drücken.  Visios „Tastschalter\n"
            "2-Schaltkreis“.",
))

# ---------------------------------------------------------------- emergency stop (07-07-? mushroom head, detent)
add(Sym(
    "Emergency stop", "emergency_stop", 20, 20,
    T("Not-Halt (Pilztaster)", "Emergency stop (mushroom head)", "Parada de emergencia (seta)", "Arresto di emergenza (a fungo)",
      "Arrêt d'urgence (coup de poing)"),
    T("Not-Halt-Taster nach IEC 60617-7: Öffner, betätigt durch einen Pilzdruckknopf, mit Rastung.",
      "Emergency stop to IEC 60617-7: a break contact operated by a mushroom-head push-button, with detent.",
      "Parada de emergencia según IEC 60617-7: contacto de apertura accionado por un pulsador de seta, con retención.",
      "Arresto di emergenza secondo IEC 60617-7: contatto di apertura azionato da un pulsante a fungo, con ritenuta.",
      "Arrêt d'urgence selon la CEI 60617-7 : contact à ouverture commandé par un bouton coup de poing, à accrochage."),
    T("Not-Halt, Not-Aus, Pilztaster, Pilzdruckknopf, Öffner, Rastung, Sicherheit, IEC 60617-7",
      "emergency stop, e-stop, mushroom head, emergency switch, break contact, detent, safety, IEC 60617-7",
      "parada de emergencia, seta, pulsador de seta, apertura, retención, seguridad, IEC 60617-7",
      "arresto di emergenza, fungo, pulsante a fungo, apertura, ritenuta, sicurezza, IEC 60617-7",
      "arrêt d'urgence, coup de poing, bouton champignon, ouverture, accrochage, sécurité, CEI 60617-7"),
    [(15, 20, "U"), (15, 0, "D")],
    [brk(15), dashed(blade_mid(15), (XA, LY)), actuator(XA, LY, 4), detent(XM, LY)],
    text="right",
    comment="Not-Halt (IEC 60617-7 mit IEC 60617-2): Öffner bei x 15, Wirkverbindung zum Pilzdruckknopf (ein\n"
            "Halbkreis, die flache Seite zur Verbindung) und die Rastung (eine Kerbe quer zur Verbindung).\n"
            "Unsicher: die Zeichnung der Rastung.",
))

# ---------------------------------------------------------------- multi-position switch (07-11-?)
POS = {0: (10, 20), 1: (5, 15, 25), 2: (0, 10, 20, 30)}
POS_SHOW = {0: "User.Positions=0", 1: "User.Positions=1", 2: "User.Positions=2"}


def _pos_x(k):
    """formula of the k-th top terminal: unused ones lie on the last used"""
    v = [POS[n][min(k, len(POS[n]) - 1)] for n in (0, 1, 2)]
    return f"IF(User.Positions=0,{wx(v[0], 30)},IF(User.Positions=1,{wx(v[1], 30)},{wx(v[2], 30)}))"


_leads = {}
for n, xs in POS.items():
    for x in xs:
        _leads.setdefault(x, []).append(n)
_mp = []
for x, ns in sorted(_leads.items()):
    cond = POS_SHOW[ns[0]] if len(ns) == 1 else "OR(" + ",".join(POS_SHOW[k] for k in ns) + ")"
    _mp.append(line((x, 20), (x, FIX), show=cond))
for n, xs in POS.items():
    # the blade points at position 1 and stops short of it, like an open contact
    _d = ((xs[0] - 15) ** 2 + (FIX - 5) ** 2) ** 0.5
    _k = (_d - 1.6) / _d
    _mp.append(line((15, 5), (r3(15 + (xs[0] - 15) * _k), r3(5 + (FIX - 5) * _k)), show=POS_SHOW[n]))
    # the link meets the blade 2 mm above its pivot
    _mp.append(dashed((r3(15 + (xs[0] - 15) * 0.25), 7), (XA, 7), show=f"AND(User.Actuator=1,{POS_SHOW[n]})"))
add(Sym(
    "Multi-position switch", "multi_position_switch", 30, 20,
    T("Stufenschalter", "Multi-position switch", "Conmutador de varias posiciones", "Commutatore a più posizioni",
      "Commutateur à plusieurs positions"),
    T("Stufenschalter nach IEC 60617-7: ein Kontaktstück und zwei, drei oder vier Stellungen; als Wahlschalter mit Drehbetätigung.",
      "Multi-position switch to IEC 60617-7: one moving contact and two, three or four positions; as a selector switch operated by turning.",
      "Conmutador de varias posiciones según IEC 60617-7: un contacto móvil y dos, tres o cuatro posiciones; como selector de giro.",
      "Commutatore a più posizioni secondo IEC 60617-7: un contatto mobile e due, tre o quattro posizioni; come selettore a rotazione.",
      "Commutateur à plusieurs positions selon la CEI 60617-7 : un contact mobile et deux, trois ou quatre positions ; en sélecteur rotatif."),
    T("Stufenschalter, Wahlschalter, Drehschalter, Zweistellungsschalter, Dreistellungsschalter, Vierstellungsschalter, IEC 60617-7",
      "multi-position switch, selector switch, rotary switch, two-position, three-position, four-position, IEC 60617-7",
      "conmutador de posiciones, selector, conmutador rotativo, dos posiciones, tres posiciones, cuatro posiciones, IEC 60617-7",
      "commutatore a posizioni, selettore, commutatore rotativo, due posizioni, tre posizioni, quattro posizioni, IEC 60617-7",
      "commutateur à positions, sélecteur, commutateur rotatif, deux positions, trois positions, quatre positions, CEI 60617-7"),
    [(15, 0, "D")] + [("raw", _pos_x(k), "Height", "0", "-1") for k in range(4)],
    [line((15, 0), (15, 5)), _mp,
     line((r3(XA - 1.4), 9), (XA, 9), (XA, 5), (r3(XA + 1.4), 5), show="User.Actuator=1")],
    text="right",
    choices=[Choice("Positions", T("Stellungen", "Positions", "Posiciones", "Posizioni", "Positions"),
                    T("Zwei, drei oder vier Stellungen", "Two, three or four positions", "Dos, tres o cuatro posiciones",
                      "Due, tre o quattro posizioni", "Deux, trois ou quatre positions"),
                    [T("2 Stellungen", "2 positions", "2 posiciones", "2 posizioni", "2 positions"),
                     T("3 Stellungen", "3 positions", "3 posiciones", "3 posizioni", "3 positions"),
                     T("4 Stellungen", "4 positions", "4 posiciones", "4 posizioni", "4 positions")], 1),
             Choice("Actuator", T("Betätigung", "Actuator", "Accionamiento", "Azionamento", "Commande"),
                    T("Ohne Angabe oder Drehen (Wahlschalter)", "Not stated or turning (selector switch)", "Sin indicar o giro (selector)",
                      "Non indicato o rotazione (selettore)", "Non indiqué ou rotation (sélecteur)"),
                    [T("Ohne Angabe", "Not stated", "Sin indicar", "Non indicato", "Non indiqué"),
                     T("Drehen (Wahlschalter)", "Turning (selector)", "Giro (selector)", "Rotazione (selettore)", "Rotation (sélecteur)")])],
    comment="Stufenschalter (IEC 60617-7, Mehrstellungsschalter): gemeinsamer Anschluss unten bei x 15, die\n"
            "Stellungen oben im Abstand 10 mm (2: x 10, 20; 3: x 5, 15, 25; 4: x 0 … 30), das Kontaktstück in\n"
            "Richtung Stellung 1 (offen gezeichnet).  Stellungen im Kontextmenü (die Punkte wandern mit,\n"
            "unbenutzte liegen auf dem letzten); Betätigung Drehen macht ihn zum Wahlschalter.  Visios\n"
            "„Zweistellungs-“, „Dreistellungs-“, „Vierstellungsschalter“ und „Wahlschalter 1“.  Unsicher: die\n"
            "Darstellung der Stellungen (IEC zeichnet sie auch auf einem Bogen um den Drehpunkt).",
))

# ---------------------------------------------------------------- switch operated by a non-electrical quantity
BX0, BX1 = 1.4, 6.4
BC = r3((BX0 + BX1) / 2)
QUANTITY = Choice("Quantity", T("Betätigt durch", "Operated by", "Accionado por", "Azionato da", "Commandé par"),
                  T("Temperatur, Druck, Strömung (Flüssigkeit oder Gas), Füllstand oder Annäherung",
                    "Temperature, pressure, flow (liquid or gas), level or proximity",
                    "Temperatura, presión, caudal (líquido o gas), nivel o proximidad",
                    "Temperatura, pressione, flusso (liquido o gas), livello o prossimità",
                    "Température, pression, débit (liquide ou gaz), niveau ou proximité"),
                  [T("Temperatur", "Temperature", "Temperatura", "Temperatura", "Température"),
                   T("Druck", "Pressure", "Presión", "Pressione", "Pression"),
                   T("Strömung (Flüssigkeit)", "Flow (liquid)", "Caudal (líquido)", "Flusso (liquido)", "Débit (liquide)"),
                   T("Strömung (Gas)", "Flow (gas)", "Caudal (gas)", "Flusso (gas)", "Débit (gaz)"),
                   T("Füllstand (Schwimmer)", "Level (float)", "Nivel (flotador)", "Livello (galleggiante)", "Niveau (flotteur)"),
                   T("Annäherung", "Proximity", "Proximidad", "Prossimità", "Proximité")])
add(Sym(
    "Sensor-operated switch", "sensor_switch", 20, 20,
    T("Schalter, betätigt durch Temperatur, Druck …", "Switch operated by temperature, pressure …",
      "Interruptor accionado por temperatura, presión …", "Interruttore azionato da temperatura, pressione …",
      "Interrupteur commandé par température, pression …"),
    T("Schalter nach IEC 60617-7, betätigt durch eine nichtelektrische Größe: Temperatur, Druck, Strömung, Füllstand oder Annäherung.",
      "Switch to IEC 60617-7 operated by a non-electrical quantity: temperature, pressure, flow, level or proximity.",
      "Interruptor según IEC 60617-7 accionado por una magnitud no eléctrica: temperatura, presión, caudal, nivel o proximidad.",
      "Interruttore secondo IEC 60617-7 azionato da una grandezza non elettrica: temperatura, pressione, flusso, livello o prossimità.",
      "Interrupteur selon la CEI 60617-7 commandé par une grandeur non électrique : température, pression, débit, niveau ou proximité."),
    T("Thermostat, Temperaturschalter, Druckschalter, Strömungswächter, Schwimmerschalter, Näherungsschalter, Wächter",
      "thermostat, temperature switch, pressure switch, flow switch, float switch, level switch, proximity switch",
      "termostato, presostato, interruptor de caudal, interruptor de flotador, de nivel, de proximidad",
      "termostato, pressostato, flussostato, interruttore a galleggiante, di livello, di prossimità",
      "thermostat, pressostat, contrôleur de débit, interrupteur à flotteur, de niveau, de proximité"),
    [co_pins(15, 20)[0], (15, 0, "D"), co_pins(15, 20)[1]],
    [make(15, show="User.Contact=0"), brk(15, show="User.Contact=1"), changeover(15, show="User.Contact=2"),
     dashed(blade_mid(15), (BX1, LY)),
     rect(BX0, r3(LY - 2.5), BX1, r3(LY + 2.5), show="User.Quantity<5"),
     text("θ", BC, LY, 3.0, show="User.Quantity=0"),
     text("p", BC, r3(LY + 0.36 * 3.4), 3.4, show="User.Quantity=1"),
     arrow((2.2, LY), (5.6, LY), 1.6, 1.5, show="User.Quantity=2"),
     line((2.2, LY), (5.6, LY), show="User.Quantity=3"), line((4.4, r3(LY + 0.8)), (5.6, LY), (4.4, r3(LY - 0.8)), show="User.Quantity=3"),
     circle(BC, r3(LY + 0.5), 1.1, kind="line", show="User.Quantity=4"),
     line((2.2, r3(LY - 0.2)), (5.6, r3(LY - 0.2)), show="User.Quantity=4"),
     body((BX0, LY), (BC, r3(LY + 2.5)), (BX1, LY), (BC, r3(LY - 2.5)), show="User.Quantity=5")],
    text="right", choices=[CONTACT3, QUANTITY],
    comment="Schalter, betätigt durch eine nichtelektrische Größe (IEC 60617-7 mit IEC 60617-2): Kontakt bei x 15,\n"
            "die Wirkverbindung zum Kennzeichen der Größe links: ein Quadrat 5 mm mit θ (Temperatur), p (Druck),\n"
            "Strömungspfeil (Flüssigkeit voll, Gas offen), Schwimmer am Pegel (Füllstand); die Annäherung als\n"
            "Raute.  Kontakt (Schließer, Öffner, Wechsler) und Größe im Kontextmenü.  Visios „Thermostat“,\n"
            "„Temperaturschalter“, „Druckabhängig“, „Flussabhängig“, „Gasflussabhängig“, „Flüssigkeitsstand 1/2“,\n"
            "„Näherungsschalter“.  Unsicher: die Kennzeichen für Strömung und Füllstand.",
))

# ---------------------------------------------------------------- protective switch (circuit-breaker with releases)
RELEASES = [
    T("Thermisch und magnetisch (Motorschutz, LS)", "Thermal and magnetic (motor protection, MCB)", "Térmico y magnético (guardamotor, PIA)",
      "Termico e magnetico (salvamotore, MCB)", "Thermique et magnétique (disjoncteur-moteur)"),
    T("Magnetisch (Überstrom)", "Magnetic (overcurrent)", "Magnético (sobreintensidad)", "Magnetico (sovracorrente)", "Magnétique (surintensité)"),
    T("Thermisch (Überlast)", "Thermal (overload)", "Térmico (sobrecarga)", "Termico (sovraccarico)", "Thermique (surcharge)"),
    T("Fehlerstrom (FI)", "Residual current (RCD)", "Corriente diferencial", "Corrente differenziale", "Courant différentiel"),
    T("Fehlerstrom und Überstrom (FI/LS)", "Residual current and overcurrent (RCBO)", "Diferencial y sobreintensidad",
      "Differenziale e sovracorrente", "Différentiel et surintensité"),
    T("Unterspannung", "Undervoltage", "Mínima tensión", "Minima tensione", "Manque de tension"),
]


def release_sign(k, cx, cy, h, show):
    if k == "I>":
        return text("I>", cx, cy, h, show=show)
    if k == "th":
        return thermal(cx, cy, show=show)
    if k == "IΔ":
        return text("IΔ", cx, cy, h * 0.92, show=show)
    return text("U<", cx, cy, h * 0.92, show=show)


# what each release draws: (left box, right box)
REL_BOXES = {0: ("th", "I>"), 1: (None, "I>"), 2: (None, "th"), 3: (None, "IΔ"), 4: ("IΔ", "I>"), 5: (None, "U<")}
_pr = [rect(6, r3(LY - 2), 10, r3(LY + 2))]
for k, (lb, rb) in REL_BOXES.items():
    _pr.append(release_sign(rb, 8, LY, 2.4, f"User.Release={k}"))
    if lb:
        _pr.append(release_sign(lb, 3, LY, 2.4, f"User.Release={k}"))
_two = "OR(User.Release=0,User.Release=4)"
_pr += [rect(1, r3(LY - 2), 5, r3(LY + 2), show=_two), line((5, LY), (6, LY), show=_two)]
add(Sym(
    "Protective switch", "protective_switch", 20, 20,
    T("Schutzschalter mit Auslöser", "Protective switch with release", "Interruptor de protección con disparador",
      "Interruttore di protezione con sganciatore", "Disjoncteur avec déclencheur"),
    T("Leistungsschalter mit Auslösern nach IEC 60617-7: Motorschutz- und Leitungsschutzschalter, Fehlerstrom-Schutzschalter, Unterspannungsauslösung.",
      "Circuit-breaker with releases to IEC 60617-7: motor protection and miniature circuit-breakers, residual current devices, undervoltage release.",
      "Interruptor automático con disparadores según IEC 60617-7: guardamotor, magnetotérmico, diferencial, disparo por mínima tensión.",
      "Interruttore automatico con sganciatori secondo IEC 60617-7: salvamotore, magnetotermico, differenziale, sgancio di minima tensione.",
      "Disjoncteur avec déclencheurs selon la CEI 60617-7 : disjoncteur-moteur, disjoncteur divisionnaire, différentiel, déclencheur à manque de tension."),
    T("Motorschutzschalter, Leitungsschutzschalter, LS-Schalter, FI-Schalter, Fehlerstrom-Schutzschalter, RCD, Auslöser, IEC 60617-7",
      "motor protection switch, motor circuit-breaker, MCB, RCD, residual current device, RCBO, release, IEC 60617-7",
      "guardamotor, magnetotérmico, diferencial, interruptor diferencial, disparador, IEC 60617-7",
      "salvamotore, magnetotermico, differenziale, interruttore differenziale, sganciatore, IEC 60617-7",
      "disjoncteur-moteur, disjoncteur divisionnaire, différentiel, interrupteur différentiel, déclencheur, CEI 60617-7"),
    [(15, 20, "U"), (15, 0, "D")],
    [make(15), cross(15, FIX), dashed(blade_mid(15), (10, LY)), _pr],
    text="right",
    choices=[Choice("Release", T("Auslöser", "Release", "Disparador", "Sganciatore", "Déclencheur"),
                    T("Die Auslöser des Schalters (IEC 60617-2)", "The releases of the switch (IEC 60617-2)",
                      "Los disparadores del interruptor (IEC 60617-2)", "Gli sganciatori dell'interruttore (IEC 60617-2)",
                      "Les déclencheurs du disjoncteur (CEI 60617-2)"), RELEASES)],
    comment="Schutzschalter (IEC 60617-7, Leistungsschalter mit Auslösern aus IEC 60617-2): Leistungsschalter bei\n"
            "x 15, die Wirkverbindung nach links zu einem oder zwei Kästchen 4 x 4 mm der Auslöser: I> magnetisch\n"
            "(Überstrom), Stufe thermisch (Überlast, Bimetall), IΔ Fehlerstrom, U< Unterspannung.  Auslöser im\n"
            "Kontextmenü; thermisch und magnetisch ist der Motorschutz- bzw. Leitungsschutzschalter.  Visios\n"
            "„Auslösungsschalter“; Motorschutz- und Fehlerstrom-Schutzschalter ohne Visio-Vorbild.",
))

# ---------------------------------------------------------------- release (IEC 60617-2, on its own)
add(Sym(
    "Release", "release", 10, 10,
    T("Auslöser", "Release", "Disparador", "Sganciatore", "Déclencheur"),
    T("Auslöser nach IEC 60617-2 zum Anschluss an eine Wirkverbindung: Überstrom, Überlast, Fehlerstrom oder Unterspannung.",
      "Release to IEC 60617-2 for a mechanical link: overcurrent, overload, residual current or undervoltage.",
      "Disparador según IEC 60617-2 para un enlace mecánico: sobreintensidad, sobrecarga, corriente diferencial o mínima tensión.",
      "Sganciatore secondo IEC 60617-2 per un collegamento meccanico: sovracorrente, sovraccarico, corrente differenziale o minima tensione.",
      "Déclencheur selon la CEI 60617-2 pour une liaison mécanique : surintensité, surcharge, courant différentiel ou manque de tension."),
    T("Auslöser, Überstromauslöser, Bimetall, thermisch, Fehlerstrom, Unterspannungsauslöser, Auslösung, IEC 60617-2",
      "release, trip, overcurrent release, bimetal, thermal, residual current, undervoltage release, IEC 60617-2",
      "disparador, sobreintensidad, bimetal, térmico, diferencial, mínima tensión, IEC 60617-2",
      "sganciatore, sovracorrente, bimetallo, termico, differenziale, minima tensione, IEC 60617-2",
      "déclencheur, surintensité, bilame, thermique, différentiel, manque de tension, CEI 60617-2"),
    [(10, 5, "R")],
    [rect(1, 2.5, 6, 7.5), dashed((6, 5), (10, 5)),
     text("I>", 3.5, 5, 3, show="User.Release=0"), thermal(3.5, 5, show="User.Release=1"),
     text("IΔ", 3.5, 5, 2.6, show="User.Release=2"), text("U<", 3.5, 5, 2.6, show="User.Release=3")],
    text="top",
    choices=[Choice("Release", T("Art", "Kind", "Tipo", "Tipo", "Type"),
                    T("Überstrom, Überlast (thermisch), Fehlerstrom oder Unterspannung", "Overcurrent, overload (thermal), residual current or undervoltage",
                      "Sobreintensidad, sobrecarga (térmico), diferencial o mínima tensión",
                      "Sovracorrente, sovraccarico (termico), differenziale o minima tensione",
                      "Surintensité, surcharge (thermique), différentiel ou manque de tension"),
                    [T("Überstrom (magnetisch)", "Overcurrent (magnetic)", "Sobreintensidad (magnético)", "Sovracorrente (magnetico)",
                       "Surintensité (magnétique)"),
                     T("Überlast (thermisch)", "Overload (thermal)", "Sobrecarga (térmico)", "Sovraccarico (termico)", "Surcharge (thermique)"),
                     T("Fehlerstrom", "Residual current", "Corriente diferencial", "Corrente differenziale", "Courant différentiel"),
                     T("Unterspannung", "Undervoltage", "Mínima tensión", "Minima tensione", "Manque de tension")])],
    objtype=1,
    comment="Auslöser (IEC 60617-2, Antriebe und Auslöser): Quadrat 5 mm mit dem Kennzeichen (I> magnetisch,\n"
            "Stufe thermisch, IΔ Fehlerstrom, U< Unterspannung), die gestrichelte Wirkverbindung nach rechts zum\n"
            "Verbindungspunkt; zum Anfügen an mehrpolige Schalter.  Art im Kontextmenü.  Visios „Auslösung“.\n"
            "Die Freiauslösung fehlt (keine gesicherte IEC-Form).",
))

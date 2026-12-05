# sym_rot2.py -- (JD35) more symbols of "Maschinen und mechanische Funktionen" (stencils/elec_rotating,
# SH-067) for make_electrical.py: the machine with its winding connection, machine windings, brush,
# permanent magnet, and the mechanical functions of IEC 60617-2 (actuator, delayed action, automatic
# return, detent, latch, blocking, interlock, coupling, brake, gearing, direction of rotation).  IEC
# 60617-6 and -2 in their DIN EN form (F14), drawn anew; no IEEE 315 forms.  The mechanical functions lie
# on a dashed mechanical link through the middle of a 20 x 10 mm box, its ends are connection points
# (left and right, on the 5 mm grid), so links can be glued to them.  Coordinates in mm inside the box
# (x right, y up); boxes multiples of 10 mm, terminals on the 5 mm grid.

import math

from make_electrical import T, Sym, Choice, line, rect, circle, body, ink, path, humps, arrowhead
from strokes import text
from sym_rot import KIND
from sym_switch import dashed
from sym_switch2 import actuator, detent, auto_return
from sym_trafo import star, delta

SYMBOLS = []
CAT = "Electrical;Machine"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def r3(v):
    return round(v, 3)


LR = [(0, 5, "L"), (20, 5, "R")]   # the ends of a mechanical link through a 20 x 10 box


# ---------------------------------------------------------------- machine with winding connection (06-04-01 with 06-02)
CX, CY, R = 15, 13, 10


def on_top(x):
    return r3(CY + math.sqrt(R * R - (x - CX) ** 2))


CONNECTION = Choice("Connection", T("Schaltung", "Connection", "Conexión", "Collegamento", "Couplage"),
                    T("Stern, Dreieck oder Stern mit herausgeführtem Sternpunkt (N)", "Star, delta or star with the neutral brought out (N)",
                      "Estrella, triángulo o estrella con neutro accesible (N)", "Stella, triangolo o stella con neutro accessibile (N)",
                      "Étoile, triangle ou étoile avec neutre sorti (N)"),
                    [T("Stern", "Star", "Estrella", "Stella", "Étoile"),
                     T("Dreieck", "Delta", "Triángulo", "Triangolo", "Triangle"),
                     T("Stern mit Sternpunkt", "Star with neutral", "Estrella con neutro", "Stella con neutro", "Étoile avec neutre")])
add(Sym(
    "Machine with winding connection", "machine_connection", 30, 30,
    T("Maschine mit Wicklungsschaltung", "Machine with winding connection", "Máquina con conexión de devanados",
      "Macchina con collegamento degli avvolgimenti", "Machine avec couplage des enroulements"),
    T("Drehstrommaschine nach IEC 60617-6: Kreis mit M oder G, 3~ und dem Kennzeichen der Wicklungsschaltung (Stern, Dreieck).",
      "Three-phase machine to IEC 60617-6: a circle with M or G, 3~ and the qualifier of the winding connection (star, delta).",
      "Máquina trifásica según IEC 60617-6: un círculo con M o G, 3~ y el símbolo de la conexión de devanados (estrella, triángulo).",
      "Macchina trifase secondo IEC 60617-6: un cerchio con M o G, 3~ e il simbolo del collegamento degli avvolgimenti (stella, triangolo).",
      "Machine triphasée selon la CEI 60617-6 : un cercle avec M ou G, 3~ et le symbole du couplage des enroulements (étoile, triangle)."),
    T("Motor, Generator, Drehstrommotor, Sternschaltung, Dreieckschaltung, Sternpunkt, Wicklung, IEC 60617-6",
      "motor, generator, three-phase motor, star connection, delta connection, neutral, winding, IEC 60617-6",
      "motor, generador, motor trifásico, estrella, triángulo, neutro, devanado, IEC 60617-6",
      "motore, generatore, motore trifase, stella, triangolo, neutro, avvolgimento, IEC 60617-6",
      "moteur, générateur, moteur triphasé, étoile, triangle, neutre, enroulement, CEI 60617-6"),
    [(10, 30, "U"), (15, 30, "U"), (20, 30, "U"),
     # N at the bottom with the neutral brought out, else on V
     ("raw", "Width*0.5", "IF(User.Connection=2,0,Height)", "0", "IF(User.Connection=2,1,-1)")],
    [circle(CX, CY, R), [line((x, 30), (x, on_top(x))) for x in (10, 15, 20)],
     text("M", CX, 18.6, 4.4, show="User.Kind=0"), text("G", CX, 18.6, 4.4, show="User.Kind=1"),
     text("3~", CX, 12.8, 3),
     star(CX, 7.2, 2.6, show="User.Connection<>1"), delta(CX, 6.8, 2.8, show="User.Connection=1"),
     line((CX, 7.2), (CX, 0), show="User.Connection=2")],
    text="right", choices=[KIND, CONNECTION],
    comment="Drehstrommaschine mit Wicklungsschaltung (IEC 60617-6, Grundsymbol mit Kennbuchstabe und den\n"
            "Schaltungskennzeichen aus IEC 60617-6): Kreis 20 mm mit M oder G, 3~ und darunter Stern oder Dreieck;\n"
            "Anschlüsse U, V, W oben bei x 10, 15, 20.  Art und Schaltung im Kontextmenü; „Stern mit Sternpunkt“\n"
            "führt N nach unten heraus (Verbindungspunkt 4, sonst auf V).  Visios „Wicklungsverbindung“.",
))

# ---------------------------------------------------------------- windings of machines (IEC 60617-6)
WIND = {0: (4, 4, 16), 1: (3, 5.5, 14.5), 2: (2, 7, 13)}
_wd = []
for k, (cnt, x0, x1) in WIND.items():
    sh = f"User.Type={k}"
    _wd += [line((0, 5), (x0, 5), show=sh), humps(x0, x1, 5, cnt, show=sh), line((x1, 5), (20, 5), show=sh)]
add(Sym(
    "Machine winding", "machine_winding", 20, 10,
    T("Wicklung (Maschine)", "Winding (machine)", "Devanado (máquina)", "Avvolgimento (macchina)", "Enroulement (machine)"),
    T("Wicklung einer Maschine nach IEC 60617-6: Feld- bzw. Nebenschlusswicklung (vier Bögen), Reihenschlusswicklung (drei), Wendepolwicklung (zwei).",
      "Machine winding to IEC 60617-6: field or shunt winding (four arcs), series winding (three), commutating winding (two).",
      "Devanado de máquina según IEC 60617-6: de campo o derivación (cuatro arcos), serie (tres), de conmutación (dos).",
      "Avvolgimento di macchina secondo IEC 60617-6: di campo o derivato (quattro archi), serie (tre), di commutazione (due).",
      "Enroulement de machine selon la CEI 60617-6 : d'excitation ou shunt (quatre arcs), série (trois), de commutation (deux)."),
    T("Wicklung, Feldwicklung, Erregerwicklung, Nebenschluss, Reihenschluss, Wendepol, Läufer, IEC 60617-6",
      "winding, field winding, excitation, shunt winding, series winding, commutating winding, rotor, IEC 60617-6",
      "devanado, devanado de campo, excitación, derivación, serie, conmutación, rotor, IEC 60617-6",
      "avvolgimento, avvolgimento di campo, eccitazione, derivato, serie, commutazione, rotore, IEC 60617-6",
      "enroulement, enroulement d'excitation, shunt, série, commutation, rotor, CEI 60617-6"),
    [(0, 5, "L"), (20, 5, "R")], _wd, text="top",
    choices=[Choice("Type", T("Art", "Kind", "Tipo", "Tipo", "Type"),
                    T("Feld- oder Nebenschlusswicklung, Reihenschlusswicklung, Wendepol- oder Kompensationswicklung",
                      "Field or shunt winding, series winding, commutating or compensating winding",
                      "Devanado de campo o derivación, serie, de conmutación o compensación",
                      "Avvolgimento di campo o derivato, serie, di commutazione o compensazione",
                      "Enroulement d'excitation ou shunt, série, de commutation ou de compensation"),
                    [T("Feld-/Nebenschlusswicklung", "Field/shunt winding", "Campo/derivación", "Campo/derivato", "Excitation/shunt"),
                     T("Reihenschlusswicklung", "Series winding", "Serie", "Serie", "Série"),
                     T("Wendepolwicklung", "Commutating winding", "Conmutación", "Commutazione", "Commutation")])],
    comment="Wicklung einer Maschine (IEC 60617-6): Halbkreise von 3 mm auf der Leitung, waagrecht 20 x 10 mm mit\n"
            "Anschlüssen links und rechts.  Art im Kontextmenü: Feld- bzw. Nebenschlusswicklung vier Bögen,\n"
            "Reihenschlusswicklung drei, Wendepol- oder Kompensationswicklung zwei.  Visios „Feld“ und „Läufer“\n"
            "(eine Läuferwicklung zeichnet IEC mit demselben Wicklungszeichen).",
))

# ---------------------------------------------------------------- brush on slip-ring (IEC 60617-6)
add(Sym(
    "Brush on slip-ring", "brush", 10, 20,
    T("Bürste auf Schleifring", "Brush on slip-ring", "Escobilla sobre anillo", "Spazzola su anello", "Balai sur bague"),
    T("Bürste auf einem Schleifring nach IEC 60617-6: die Bürste oben, der Schleifring als Strich darunter, Anschluss zum Läufer unten.",
      "Brush on a slip-ring to IEC 60617-6: the brush at the top, the slip-ring as a bar below it, the terminal to the rotor at the bottom.",
      "Escobilla sobre un anillo rozante según IEC 60617-6: la escobilla arriba, el anillo como una barra debajo, el borne al rotor abajo.",
      "Spazzola su un anello collettore secondo IEC 60617-6: la spazzola in alto, l'anello come barra sotto, il morsetto verso il rotore in basso.",
      "Balai sur une bague collectrice selon la CEI 60617-6 : le balai en haut, la bague en trait dessous, la borne vers le rotor en bas."),
    T("Bürste, Schleifring, Kohlebürste, Läufer, Schleifringläufer, IEC 60617-6",
      "brush, slip-ring, carbon brush, rotor, slip-ring rotor, IEC 60617-6",
      "escobilla, anillo rozante, escobilla de carbón, rotor, IEC 60617-6",
      "spazzola, anello collettore, spazzola di carbone, rotore, IEC 60617-6",
      "balai, bague collectrice, balai de charbon, rotor, CEI 60617-6"),
    [(5, 20, "U"), (5, 0, "D")],
    [rect(3.8, 9.6, 6.2, 13.6), line((5, 20), (5, 13.6)), line((1, 9.6), (9, 9.6)), line((5, 9.6), (5, 0))],
    text="right",
    comment="Bürste auf Schleifring (IEC 60617-6, Maschinenelemente): die Bürste als Rechteck 2,4 x 4 mm auf dem\n"
            "Schleifring (ein Strich 8 mm), Anschluss oben zur Bürste, unten vom Ring zum Läufer.  Visios „Bürste“.\n"
            "Unsicher: die Form (eigene Annahme nach IEC 60617-6).",
))

# ---------------------------------------------------------------- permanent magnet
add(Sym(
    "Permanent magnet", "permanent_magnet", 20, 10,
    T("Dauermagnet", "Permanent magnet", "Imán permanente", "Magnete permanente", "Aimant permanent"),
    T("Dauermagnet nach IEC 60617: ein Stab, eine Hälfte voll; als Kennzeichen in oder neben einer Maschine.",
      "Permanent magnet to IEC 60617: a bar, one half solid; as a qualifier in or beside a machine.",
      "Imán permanente según IEC 60617: una barra con una mitad rellena; como símbolo en o junto a una máquina.",
      "Magnete permanente secondo IEC 60617: una barra con una metà piena; come simbolo in o accanto a una macchina.",
      "Aimant permanent selon la CEI 60617 : un barreau dont une moitié est pleine ; comme symbole dans ou près d'une machine."),
    T("Dauermagnet, Permanentmagnet, Magnet, Erregung, permanenterregt, IEC 60617",
      "permanent magnet, magnet, excitation, permanent-magnet excited, PM, IEC 60617",
      "imán permanente, imán, excitación, excitación por imanes, IEC 60617",
      "magnete permanente, magnete, eccitazione, a magneti permanenti, IEC 60617",
      "aimant permanent, aimant, excitation, à aimants permanents, CEI 60617"),
    [], [rect(4, 3, 16, 7), ink((4, 3), (10, 3), (10, 7), (4, 7))],
    text="top", objtype=0,
    comment="Dauermagnet: ein Stab 12 x 4 mm, die linke Hälfte voll (Teil Ink), ohne Anschlüsse.  Visios\n"
            "„Dauermagnet“.  Unsicher: die Form (IEC 60617 zeichnet den Dauermagneten nicht eindeutig, eigene\n"
            "Annahme).",
))

# ---------------------------------------------------------------- mechanical functions (IEC 60617-2)


def link(x0, x1, show=None):
    return dashed((x0, 5), (x1, 5), show=show)


MECH_KW = T("Wirkverbindung, IEC 60617-2", "mechanical link, IEC 60617-2", "enlace mecánico, IEC 60617-2",
            "collegamento meccanico, IEC 60617-2", "liaison mécanique, CEI 60617-2")


def kw(*words):
    """keywords: own words in five languages and the shared tail"""
    return {l: ", ".join([w[l] for w in words] + [MECH_KW[l]]) for l in MECH_KW}


# actuator (Betätigung), on its own
ACT = Choice("Kind", T("Art", "Kind", "Tipo", "Tipo", "Type"),
             T("Hand allgemein, Drücken, Ziehen, Drehen, Pilzdruckknopf oder Rolle", "Manual general, pushing, pulling, turning, mushroom head or roller",
               "Manual general, presión, tracción, giro, seta o rodillo", "Manuale generale, pressione, trazione, rotazione, fungo o rullo",
               "Manuelle générale, poussée, traction, rotation, coup de poing ou galet"),
             [T("Hand, allgemein", "Manual, general", "Manual, general", "Manuale, generale", "Manuelle, générale"),
              T("Drücken", "Pushing", "Presión", "Pressione", "Poussée"),
              T("Ziehen", "Pulling", "Tracción", "Trazione", "Traction"),
              T("Drehen", "Turning", "Giro", "Rotazione", "Rotation"),
              T("Pilzdruckknopf", "Mushroom head", "Seta", "Fungo", "Coup de poing"),
              T("Rolle", "Roller", "Rodillo", "Rullo", "Galet")])
add(Sym(
    "Actuator", "actuator", 10, 10,
    T("Betätigung", "Actuator", "Accionamiento", "Azionamento", "Commande"),
    T("Betätigung nach IEC 60617-2 am Ende einer Wirkverbindung: Hand allgemein, Drücken, Ziehen, Drehen, Pilzdruckknopf oder Rolle.",
      "Actuator to IEC 60617-2 at the end of a mechanical link: manual general, pushing, pulling, turning, mushroom head or roller.",
      "Accionamiento según IEC 60617-2 al final de un enlace mecánico: manual, presión, tracción, giro, seta o rodillo.",
      "Azionamento secondo IEC 60617-2 all'estremità di un collegamento meccanico: manuale, pressione, trazione, rotazione, fungo o rullo.",
      "Commande selon la CEI 60617-2 au bout d'une liaison mécanique : manuelle, poussée, traction, rotation, coup de poing ou galet."),
    kw(T("Betätigung, Handbetätigung, Drücken, Ziehen, Drehen, Pilzdruckknopf", "actuator, manual operation, push, pull, turn, mushroom head",
         "accionamiento, manual, presión, tracción, giro, seta", "azionamento, manuale, pressione, trazione, rotazione, fungo",
         "commande, manuelle, poussée, traction, rotation, coup de poing")),
    [(10, 5, "R")],
    [link(4.4, 10), [actuator(4.4, 5, k, show=f"User.Kind={k}") for k in range(5)],
     circle(3.2, 5, 1.2, kind="line", show="User.Kind=5")],
    text="top", choices=[ACT],
    comment="Betätigung (IEC 60617-2, Betätigungen): das Kennzeichen links, die gestrichelte Wirkverbindung nach\n"
            "rechts zum Verbindungspunkt.  Art im Kontextmenü: Hand allgemein (Querstrich), Drücken, Ziehen\n"
            "(eckige Klammer), Drehen (Stufe), Pilzdruckknopf (Halbkreis, Not-Halt), Rolle (Kreis).  Visios\n"
            "„Manuelle Steuerung“.",
))

# delayed action
add(Sym(
    "Delayed action", "delayed_action", 20, 10,
    T("Verzögerte Wirkung", "Delayed action", "Acción retardada", "Azione ritardata", "Action retardée"),
    T("Verzögerte Wirkung nach IEC 60617-2 auf einer Wirkverbindung: verzögert wird die Bewegung zum Mittelpunkt des Bogens.",
      "Delayed action to IEC 60617-2 on a mechanical link: the movement towards the centre of the arc is delayed.",
      "Acción retardada según IEC 60617-2 en un enlace mecánico: se retarda el movimiento hacia el centro del arco.",
      "Azione ritardata secondo IEC 60617-2 su un collegamento meccanico: è ritardato il movimento verso il centro dell'arco.",
      "Action retardée selon la CEI 60617-2 sur une liaison mécanique : le mouvement vers le centre de l'arc est retardé."),
    kw(T("verzögert, Verzögerung, Zeitverzögerung, Fallschirm", "delayed, delay, time delay, dashpot",
         "retardado, retardo, temporización", "ritardato, ritardo, temporizzazione", "retardé, retard, temporisation")),
    LR,
    [link(0, 20),
     path([("M", 11.2, 6.8), ("A", 11.2, 3.2, 10, 5)], show="User.Direction=0"),
     path([("M", 8.8, 6.8), ("A", 8.8, 3.2, 10, 5)], show="User.Direction=1")],
    text="top",
    choices=[Choice("Direction", T("Richtung", "Direction", "Dirección", "Direzione", "Sens"),
                    T("Verzögert bei Bewegung nach rechts oder nach links", "Delayed when moving to the right or to the left",
                      "Retardado al moverse a la derecha o a la izquierda", "Ritardato con movimento a destra o a sinistra",
                      "Retardé lors d'un mouvement vers la droite ou vers la gauche"),
                    [T("Nach rechts", "To the right", "Hacia la derecha", "Verso destra", "Vers la droite"),
                     T("Nach links", "To the left", "Hacia la izquierda", "Verso sinistra", "Vers la gauche")])],
    comment="Verzögerte Wirkung (IEC 60617-2): der Bogen („Fallschirm“) auf der gestrichelten Wirkverbindung; wie bei\n"
            "den verzögerten Kontakten in sym_switch.py bremst „(“ die Bewegung nach rechts, „)“ die nach links\n"
            "(Kontextmenü).  Visios „Verzögerte Aktion“.",
))

# automatic return
add(Sym(
    "Automatic return", "automatic_return", 20, 10,
    T("Selbsttätiger Rückgang", "Automatic return", "Retorno automático", "Ritorno automatico", "Rappel automatique"),
    T("Selbsttätiger Rückgang nach IEC 60617-2: ein Dreieck auf der Wirkverbindung, die Spitze in Richtung des Rückgangs.",
      "Automatic return to IEC 60617-2: a triangle on the mechanical link, its point in the direction of the return.",
      "Retorno automático según IEC 60617-2: un triángulo en el enlace mecánico, con la punta en el sentido del retorno.",
      "Ritorno automatico secondo IEC 60617-2: un triangolo sul collegamento meccanico, con la punta nella direzione del ritorno.",
      "Rappel automatique selon la CEI 60617-2 : un triangle sur la liaison mécanique, pointe dans le sens du rappel."),
    kw(T("Rückgang, Rückstellung, Federrückstellung, Rückfederung, tastend", "automatic return, spring return, self-resetting, momentary",
         "retorno automático, retorno por resorte, momentáneo", "ritorno automatico, ritorno a molla, instabile",
         "rappel automatique, rappel par ressort, fugitif")),
    LR,
    [link(0, 8.9, show="User.Direction=0"), link(10.9, 20, show="User.Direction=0"), auto_return(10, 5, True, show="User.Direction=0"),
     link(0, 9.1, show="User.Direction=1"), link(11.1, 20, show="User.Direction=1"), auto_return(10, 5, False, show="User.Direction=1")],
    text="top",
    choices=[Choice("Direction", T("Richtung", "Direction", "Dirección", "Direzione", "Sens"),
                    T("Rückgang nach links oder nach rechts", "Return to the left or to the right", "Retorno hacia la izquierda o la derecha",
                      "Ritorno verso sinistra o verso destra", "Rappel vers la gauche ou vers la droite"),
                    [T("Nach links", "To the left", "Hacia la izquierda", "Verso sinistra", "Vers la gauche"),
                     T("Nach rechts", "To the right", "Hacia la derecha", "Verso destra", "Vers la droite")])],
    comment="Selbsttätiger Rückgang (IEC 60617-2): ein offenes Dreieck auf der Wirkverbindung, die Spitze in\n"
            "Richtung des Rückgangs (Kontextmenü).  Visios „Autom. Rücksetzung“.",
))

# detent (stay-put)
add(Sym(
    "Detent", "detent", 20, 10,
    T("Rastung", "Detent", "Retención", "Ritenuta", "Crantage"),
    T("Rastung (nicht selbsttätiger Rückgang) nach IEC 60617-2: eine Kerbe auf der Wirkverbindung; das Gerät bleibt in seiner Stellung.",
      "Detent (stay-put, no automatic return) to IEC 60617-2: a notch on the mechanical link; the device stays in its position.",
      "Retención (sin retorno automático) según IEC 60617-2: una muesca en el enlace mecánico; el aparato permanece en su posición.",
      "Ritenuta (senza ritorno automatico) secondo IEC 60617-2: una tacca sul collegamento meccanico; il dispositivo resta in posizione.",
      "Crantage (sans rappel automatique) selon la CEI 60617-2 : une encoche sur la liaison mécanique ; l'appareil reste en position."),
    kw(T("Rastung, Raste, rastend, Arretierung, mechanische Sperre", "detent, stay-put, latching, maintained, locking",
         "retención, enclavamiento, mantenido", "ritenuta, arresto, mantenuto", "crantage, maintien, accrochage")),
    LR, [link(0, 20), detent(10, 5)],
    text="top",
    comment="Rastung, nicht selbsttätiger Rückgang (IEC 60617-2): eine Kerbe (V, 2 x 2,3 mm) quer über der\n"
            "Wirkverbindung, wie bei Schalter und Not-Halt in sym_switch2.py.  Visios „Mechanische Sperre“.\n"
            "Unsicher: die Form.",
))

# latching device
add(Sym(
    "Latching device", "latching_device", 20, 10,
    T("Sperre (Klinke)", "Latching device", "Dispositivo de enganche", "Dispositivo di aggancio", "Dispositif d'accrochage"),
    T("Sperre (Klinke) nach IEC 60617-2: ein Zahn auf der Wirkverbindung und die Klinke, eingeklinkt oder ausgeklinkt.",
      "Latching device to IEC 60617-2: a tooth on the mechanical link and the pawl, engaged or released.",
      "Dispositivo de enganche según IEC 60617-2: un diente en el enlace mecánico y el trinquete, enganchado o liberado.",
      "Dispositivo di aggancio secondo IEC 60617-2: un dente sul collegamento meccanico e il nottolino, agganciato o sganciato.",
      "Dispositif d'accrochage selon la CEI 60617-2 : une dent sur la liaison mécanique et le cliquet, accroché ou libéré."),
    kw(T("Sperre, Klinke, Sperrklinke, Verklinkung, eingeklinkt, ausgeklinkt", "latch, latching device, pawl, ratchet, engaged, released",
         "enganche, trinquete, enganchado, liberado", "aggancio, nottolino, arpionismo, agganciato, sganciato",
         "accrochage, cliquet, verrou, accroché, libéré")),
    LR,
    [link(0, 8.4), line((8.4, 5), (11, 6.6), (11, 5)), link(11, 20),
     line((13.8, 9), (11.2, 6.6), show="User.State=0"), line((13.8, 9), (11.4, 9.6), show="User.State=1")],
    text="top",
    choices=[Choice("State", T("Zustand", "State", "Estado", "Stato", "État"),
                    T("Eingeklinkt oder ausgeklinkt", "Engaged or released", "Enganchado o liberado", "Agganciato o sganciato", "Accroché ou libéré"),
                    [T("Eingeklinkt", "Engaged", "Enganchado", "Agganciato", "Accroché"),
                     T("Ausgeklinkt", "Released", "Liberado", "Sganciato", "Libéré")])],
    comment="Sperre, Klinke (IEC 60617-2): ein Sägezahn auf der Wirkverbindung, die Klinke von rechts oben greift\n"
            "hinter ihn (eingeklinkt) oder ist abgehoben (ausgeklinkt, Kontextmenü).  Visios „Sperre“.  Unsicher:\n"
            "die Form (eigene Annahme).",
))

# blocking device
add(Sym(
    "Blocking device", "blocking_device", 20, 10,
    T("Blockierung", "Blocking device", "Bloqueo", "Bloccaggio", "Blocage"),
    T("Blockiereinrichtung nach IEC 60617-2: ein Riegel aus dem festen Teil hält die Wirkverbindung in ihrer Stellung.",
      "Blocking device to IEC 60617-2: a bolt from the fixed part holds the mechanical link in its position.",
      "Dispositivo de bloqueo según IEC 60617-2: un pestillo de la parte fija mantiene el enlace mecánico en su posición.",
      "Dispositivo di bloccaggio secondo IEC 60617-2: un chiavistello della parte fissa tiene il collegamento meccanico in posizione.",
      "Dispositif de blocage selon la CEI 60617-2 : un verrou de la partie fixe maintient la liaison mécanique en position."),
    kw(T("Blockierung, Blockiereinrichtung, Riegel, festgesetzt, gesperrt", "blocking device, blocking, bolt, locked, blocked",
         "bloqueo, cerrojo, bloqueado", "bloccaggio, chiavistello, bloccato", "blocage, verrou, bloqué")),
    LR,
    [link(0, 20), line((7.8, 7.2), (12.2, 7.2)), line((10, 7.2), (10, 3)),
     [line((x, 7.2), (r3(x + 1.0), 8.6)) for x in (8.0, 9.6, 11.2)]],
    text="top",
    comment="Blockiereinrichtung (IEC 60617-2): ein Riegel aus einem festen Teil (Strich mit Schraffur) greift von\n"
            "oben durch die Wirkverbindung.  Visios „Blockierung“ (Sperre in einer Stellung).  Unsicher: die\n"
            "Form (eigene Annahme).",
))

# mechanical interlock
add(Sym(
    "Mechanical interlock", "mechanical_interlock", 20, 10,
    T("Verriegelung", "Mechanical interlock", "Enclavamiento mecánico", "Interblocco meccanico", "Verrouillage mécanique"),
    T("Mechanische Verriegelung zwischen zwei Geräten nach IEC 60617-2: ein Dreieck zwischen ihren Wirkverbindungen.",
      "Mechanical interlock between two devices to IEC 60617-2: a triangle between their mechanical links.",
      "Enclavamiento mecánico entre dos aparatos según IEC 60617-2: un triángulo entre sus enlaces mecánicos.",
      "Interblocco meccanico tra due dispositivi secondo IEC 60617-2: un triangolo tra i loro collegamenti meccanici.",
      "Verrouillage mécanique entre deux appareils selon la CEI 60617-2 : un triangle entre leurs liaisons mécaniques."),
    kw(T("Verriegelung, gegenseitige Verriegelung, Wendeschütz, Interlock", "interlock, mutual interlock, reversing contactor",
         "enclavamiento, enclavamiento mutuo, inversor", "interblocco, interblocco reciproco, invertitore",
         "verrouillage, verrouillage mutuel, inverseur")),
    LR,
    [link(0, 8.56), line((7.6, 6.6), (12.4, 6.6), (10, 2.6), (7.6, 6.6)), link(11.44, 20)],
    text="top",
    comment="Mechanische Verriegelung zwischen zwei Geräten (IEC 60617-2): ein Dreieck mit der Spitze nach unten\n"
            "zwischen den beiden Wirkverbindungen (links Gerät 1, rechts Gerät 2), z. B. zwischen den Spulen eines\n"
            "Wendeschützes.  Visios „Verriegelung“.  Unsicher: die Form.",
))

# coupling
add(Sym(
    "Coupling", "coupling", 20, 10,
    T("Kupplung", "Coupling", "Acoplamiento", "Giunto", "Accouplement"),
    T("Kupplung nach IEC 60617-2 zwischen zwei Wellen bzw. Wirkverbindungen, ausgekuppelt oder eingekuppelt.",
      "Coupling to IEC 60617-2 between two shafts or mechanical links, disengaged or engaged.",
      "Acoplamiento según IEC 60617-2 entre dos ejes o enlaces mecánicos, desacoplado o acoplado.",
      "Giunto secondo IEC 60617-2 tra due alberi o collegamenti meccanici, disinnestato o innestato.",
      "Accouplement selon la CEI 60617-2 entre deux arbres ou liaisons mécaniques, désaccouplé ou accouplé."),
    kw(T("Kupplung, Welle, ausgekuppelt, eingekuppelt, ausgerückt, eingerückt", "coupling, clutch, shaft, disengaged, engaged",
         "acoplamiento, embrague, eje, desacoplado, acoplado", "giunto, frizione, albero, disinnestato, innestato",
         "accouplement, embrayage, arbre, désaccouplé, accouplé")),
    LR,
    [link(0, 8.6, show="User.State=0"), line((8.6, 2.5), (8.6, 7.5), show="User.State=0"),
     line((11.4, 2.5), (11.4, 7.5), show="User.State=0"), link(11.4, 20, show="User.State=0"),
     link(0, 9.6, show="User.State=1"), line((9.6, 2.5), (9.6, 7.5), show="User.State=1"),
     line((10.4, 2.5), (10.4, 7.5), show="User.State=1"), link(10.4, 20, show="User.State=1")],
    text="top",
    choices=[Choice("State", T("Zustand", "State", "Estado", "Stato", "État"),
                    T("Ausgekuppelt oder eingekuppelt", "Disengaged or engaged", "Desacoplado o acoplado", "Disinnestato o innestato",
                      "Désaccouplé ou accouplé"),
                    [T("Ausgekuppelt", "Disengaged", "Desacoplado", "Disinnestato", "Désaccouplé"),
                     T("Eingekuppelt", "Engaged", "Acoplado", "Innestato", "Accouplé")])],
    comment="Kupplung (IEC 60617-2): zwei Wirkverbindungen, jede endet in einem Querstrich 5 mm; ausgekuppelt mit\n"
            "2,8 mm Abstand, eingekuppelt dicht beieinander (Kontextmenü).  Visios „Kupplung“ und „Kupplung 2“.\n"
            "Unsicher: die Form.",
))

# brake
add(Sym(
    "Brake", "brake", 20, 10,
    T("Bremse", "Brake", "Freno", "Freno", "Frein"),
    T("Bremse nach IEC 60617-2 an einer Welle bzw. Wirkverbindung: der Bremsbacken liegt an (angezogen) oder ist abgehoben (gelüftet).",
      "Brake to IEC 60617-2 on a shaft or mechanical link: the brake shoe applied or released.",
      "Freno según IEC 60617-2 sobre un eje o enlace mecánico: la zapata aplicada o liberada.",
      "Freno secondo IEC 60617-2 su un albero o collegamento meccanico: il ceppo applicato o rilasciato.",
      "Frein selon la CEI 60617-2 sur un arbre ou une liaison mécanique : le sabot serré ou desserré."),
    kw(T("Bremse, Bremsmotor, Haltebremse, angezogen, gelüftet", "brake, brake motor, holding brake, applied, released",
         "freno, motor freno, freno de retención, aplicado, liberado", "freno, motore autofrenante, freno di stazionamento, applicato, rilasciato",
         "frein, moteur-frein, frein de maintien, serré, desserré")),
    LR,
    [link(0, 20), rect(8.2, 5, 11.8, 7.4, show="User.State=0"), line((10, 7.4), (10, 9.4), show="User.State=0"),
     rect(8.2, 6.2, 11.8, 8.6, show="User.State=1"), line((10, 8.6), (10, 10), show="User.State=1")],
    text="top",
    choices=[Choice("State", T("Zustand", "State", "Estado", "Stato", "État"),
                    T("Angezogen (bremst) oder gelüftet", "Applied (braking) or released", "Aplicado (frena) o liberado",
                      "Applicato (frena) o rilasciato", "Serré (freine) ou desserré"),
                    [T("Angezogen", "Applied", "Aplicado", "Applicato", "Serré"),
                     T("Gelüftet", "Released", "Liberado", "Rilasciato", "Desserré")])],
    comment="Bremse (IEC 60617-2): ein Bremsbacken 3,6 x 2,4 mm mit Stößel über der Wirkverbindung (Welle); angezogen\n"
            "liegt er auf, gelüftet ist er 1,2 mm abgehoben (Kontextmenü).  Visios „Bremse“.  Unsicher: die Form\n"
            "(eigene Annahme).",
))

# gearing
add(Sym(
    "Gearing", "gearing", 20, 10,
    T("Getriebe", "Gearing", "Engranaje", "Ingranaggio", "Engrenage"),
    T("Getriebe nach IEC 60617-2: zwei sich berührende Zahnräder zwischen zwei Wellen bzw. Wirkverbindungen.",
      "Gearing to IEC 60617-2: two touching gear wheels between two shafts or mechanical links.",
      "Engranaje según IEC 60617-2: dos ruedas dentadas en contacto entre dos ejes o enlaces mecánicos.",
      "Ingranaggio secondo IEC 60617-2: due ruote dentate a contatto tra due alberi o collegamenti meccanici.",
      "Engrenage selon la CEI 60617-2 : deux roues dentées en contact entre deux arbres ou liaisons mécaniques."),
    kw(T("Getriebe, Zahnrad, Untersetzung, Übersetzung", "gearing, gear, gearbox, reduction gear",
         "engranaje, rueda dentada, reductor", "ingranaggio, ruota dentata, riduttore", "engrenage, roue dentée, réducteur")),
    LR,
    [circle(7.5, 5, 2.5), circle(12.5, 5, 2.5), link(0, 5), link(15, 20)],
    text="top",
    comment="Getriebe (IEC 60617-2): zwei Kreise 5 mm, die sich in der Mitte berühren (Zahnräder im Eingriff), die\n"
            "Wirkverbindungen links und rechts.  Visios „Getriebe“.  Unsicher: die Form.",
))

# direction of rotation
RC, RR = (5, 4.6), 3.2


def _arc_items(a0, a1, show):
    """the arc of the rotation arrow from a0 to a1 degrees in pieces of at most 80 degrees"""
    n = max(1, math.ceil(abs(a1 - a0) / 80))
    P = lambda a: (r3(RC[0] + RR * math.cos(math.radians(a))), r3(RC[1] + RR * math.sin(math.radians(a))))  # noqa: E731
    segs = [("M",) + P(a0)]
    for k in range(n):
        b0 = a0 + (a1 - a0) * k / n
        b1 = a0 + (a1 - a0) * (k + 1) / n
        segs.append(("A",) + P(b1) + P((b0 + b1) / 2))
    return path(segs, show=show)


def _head(a_tip, a_base, show):
    P = lambda a: (r3(RC[0] + RR * math.cos(math.radians(a))), r3(RC[1] + RR * math.sin(math.radians(a))))  # noqa: E731
    return arrowhead(P(a_tip), P(a_base), 1.8, 1.7, show=show)


add(Sym(
    "Direction of rotation", "rotation", 10, 10,
    T("Drehrichtung", "Direction of rotation", "Sentido de giro", "Senso di rotazione", "Sens de rotation"),
    T("Drehbewegung nach IEC 60617-2: ein Bogenpfeil für Rechtslauf, Linkslauf oder beide Richtungen.",
      "Rotation to IEC 60617-2: a curved arrow for clockwise, counter-clockwise or both directions.",
      "Movimiento de rotación según IEC 60617-2: una flecha curva a la derecha, a la izquierda o en ambos sentidos.",
      "Movimento di rotazione secondo IEC 60617-2: una freccia curva oraria, antioraria o in entrambi i sensi.",
      "Mouvement de rotation selon la CEI 60617-2 : une flèche courbe horaire, antihoraire ou dans les deux sens."),
    T("Drehrichtung, Drehung, Rechtslauf, Linkslauf, Drehpfeil, Bewegung, IEC 60617-2",
      "direction of rotation, rotation, clockwise, counter-clockwise, curved arrow, movement, IEC 60617-2",
      "sentido de giro, rotación, horario, antihorario, flecha curva, IEC 60617-2",
      "senso di rotazione, rotazione, orario, antiorario, freccia curva, IEC 60617-2",
      "sens de rotation, rotation, horaire, antihoraire, flèche courbe, CEI 60617-2"),
    [],
    [_arc_items(210, -5, "User.Direction=0"), _head(-30, -5, "User.Direction=0"),
     _arc_items(-30, 185, "User.Direction=1"), _head(210, 185, "User.Direction=1"),
     _arc_items(185, -5, "User.Direction=2"), _head(-30, -5, "User.Direction=2"), _head(210, 185, "User.Direction=2")],
    text="top", objtype=0,
    choices=[Choice("Direction", T("Richtung", "Direction", "Sentido", "Senso", "Sens"),
                    T("Rechtslauf (im Uhrzeigersinn), Linkslauf oder beide Richtungen", "Clockwise, counter-clockwise or both directions",
                      "Horario, antihorario o en ambos sentidos", "Orario, antiorario o in entrambi i sensi", "Horaire, antihoraire ou dans les deux sens"),
                    [T("Rechtslauf", "Clockwise", "Horario", "Orario", "Horaire"),
                     T("Linkslauf", "Counter-clockwise", "Antihorario", "Antiorario", "Antihoraire"),
                     T("Beide Richtungen", "Both directions", "Ambos sentidos", "Entrambi i sensi", "Deux sens")])],
    comment="Drehbewegung (IEC 60617-2, Richtung der Bewegung): ein Bogen von 240 Grad um die Mitte (Radius 3,2 mm)\n"
            "mit voller Pfeilspitze (Teil Ink); Rechtslauf, Linkslauf oder beide Richtungen im Kontextmenü.  Ein\n"
            "Kennzeichen ohne Anschlüsse.  Visios „Drehung“.",
))

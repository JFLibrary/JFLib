# sym_tele2.py -- (JD35) more symbols of "Vermittlung und Peripherie" (stencils/elec_telecom, SH-071) for
# make_electrical.py: the frequency plan (band, carrier), the switching symbols of IEC 60617-9 (connecting
# stage, switching and marking stage, switching equipment), storage and head with the recording functions,
# moving coil and core, and the transmission blocks of IEC 60617-10 (line with amplifier, pulse modulation,
# converter, two-port, hybrid, modulator), the line concentrator (IEC 60617-11) and the optoelectronic
# sensor.  DIN EN form (F14), drawn anew; no IEEE 315 forms.  Coordinates in mm inside the box (x right,
# y up); boxes multiples of 10 mm, terminals on the 5 mm grid.  Labels from the stroke font.
#
# Visio's single shapes that go into one master here: "Frequenzband" and "Freq.-spek.-element" (Frequency
# spectrum element); "Schaltstufe" and "Signalstufe" (Switching stage, kind); "Schalteinrichtung 1/2"
# (Switching equipment, kind); "Magnetplatte", "Magnetband Film", "Magnettrommel" and "Magnetisch"
# (Magnetic storage); "Wandlerkopf", "Aufzeichnung", "Wiedergeben", "Aufzeichnung und Wiedergabe",
# "Löschen" and "Stereo" (Head, function and stereo); "Bewegliche Spule" and "Beweglicher Kern" (Moving
# coil or core); "Modulator" with the demodulator as a kind.

import math

from make_electrical import T, Sym, Choice, line, rect, body, path, arrowhead, humps
from strokes import text
from blocks import KIND
from sym_switch import dashed
from sym_tele import tilde

SYMBOLS = []
CAT = "Electrical;Telecom"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def r3(v):
    return round(v, 3)


def dbl(p, q, length=1.4, width=1.1, show=None):
    """a straight double arrow from p to q (solid heads at both ends; IEC 60617-2, movement both ways)"""
    dx, dy = q[0] - p[0], q[1] - p[1]
    d = math.hypot(dx, dy)
    ux, uy = dx / d, dy / d
    a = (r3(p[0] + ux * length * 0.9), r3(p[1] + uy * length * 0.9))
    b = (r3(q[0] - ux * length * 0.9), r3(q[1] - uy * length * 0.9))
    return [line(a, b, show=show), arrowhead(q, p, length, width, show=show), arrowhead(p, q, length, width, show=show)]


def arr(p, q, length=1.4, width=1.1, show=None):
    """a straight arrow from p to its tip q"""
    dx, dy = q[0] - p[0], q[1] - p[1]
    d = math.hypot(dx, dy)
    b = (r3(q[0] - dx / d * length * 0.9), r3(q[1] - dy / d * length * 0.9))
    return [line(p, b, show=show), arrowhead(q, p, length, width, show=show)]


def cross_square(x0, y0, x1, y1, kind="body", show=None):
    """the connecting stage (IEC 60617-9): a square with a cross from corner to corner"""
    return [rect(x0, y0, x1, y1, kind=kind, show=show), line((x0, y0), (x1, y1), show=show), line((x0, y1), (x1, y0), show=show)]


def ring(cx, cy, r, a0, a1, show=None):
    """an open circular arc from a0 to a1 degrees (counter-clockwise), in pieces of at most 90 degrees"""
    n = max(1, math.ceil(abs(a1 - a0) / 90 - 1e-9))
    P = lambda a: (r3(cx + r * math.cos(math.radians(a))), r3(cy + r * math.sin(math.radians(a))))  # noqa: E731
    segs = [("M",) + P(a0)]
    for k in range(n):
        b0 = a0 + (a1 - a0) * k / n
        b1 = a0 + (a1 - a0) * (k + 1) / n
        segs.append(("A",) + P(b1) + P((b0 + b1) / 2))
    return path(segs, show=show)


def ell_pts(cx, cy, a, b, d0=0, d1=360, n=32):
    """points of an ellipse (half axes a, b) from d0 to d1 degrees"""
    return [(r3(cx + a * math.cos(math.radians(d0 + (d1 - d0) * k / n))), r3(cy + b * math.sin(math.radians(d0 + (d1 - d0) * k / n))))
            for k in range(n + 1)]


def hf(cx, cy, show=None):
    """high frequency (IEC 60617-2): two AC signs one above the other"""
    return [tilde(cx, r3(cy + 0.7), 1.6, 0.8, show=show), tilde(cx, r3(cy - 0.7), 1.6, 0.8, show=show)]


def sub(s, i, x, y, h, show=None):
    """a letter with a small index (f1): the letter's middle at (x, y)"""
    return text(s, x - 0.4, y, h, show=show) + text(i, r3(x + 0.2 * h), r3(y - 0.35 * h), r3(0.62 * h), "l", show=show)


# ---------------------------------------------------------------- frequency spectrum (IEC 60617-10)
FS = "User.Type"
add(Sym(
    "Frequency spectrum element", "frequency_spectrum", 20, 10,
    T("Frequenzband, Träger", "Frequency band, carrier", "Banda de frecuencias, portadora", "Banda di frequenza, portante",
      "Bande de fréquences, porteuse"),
    T("Element eines Frequenzplans nach IEC 60617-10: Frequenzband in Regel- oder Kehrlage (Dreieck) oder Träger (senkrechter Strich), auf einem Stück Frequenzachse.",
      "Element of a frequency spectrum diagram to IEC 60617-10: frequency band erect or inverted (triangle) or carrier (vertical stroke), on a piece of frequency axis.",
      "Elemento de un plan de frecuencias según IEC 60617-10: banda de frecuencias en posición normal o invertida (triángulo) o portadora (trazo vertical), sobre un tramo del eje de frecuencias.",
      "Elemento di un piano di frequenze secondo IEC 60617-10: banda di frequenza in posizione diritta o invertita (triangolo) o portante (tratto verticale), su un tratto dell'asse delle frequenze.",
      "Élément d'un plan de fréquences selon la CEI 60617-10 : bande de fréquences en position droite ou inversée (triangle) ou porteuse (trait vertical), sur un segment de l'axe des fréquences."),
    T("Frequenzband, Frequenzplan, Regellage, Kehrlage, Träger, Spektrum, Trägerfrequenztechnik, IEC 60617-10",
      "frequency band, frequency plan, erect position, inverted position, carrier, spectrum, carrier frequency, IEC 60617-10",
      "banda de frecuencias, plan de frecuencias, posición normal, posición invertida, portadora, espectro, IEC 60617-10",
      "banda di frequenza, piano di frequenze, posizione diritta, posizione invertita, portante, spettro, IEC 60617-10",
      "bande de fréquences, plan de fréquences, position droite, position inversée, porteuse, spectre, CEI 60617-10"),
    [],
    [line((0, 1), (20, 1)),
     body((4, 1), (16, 1), (16, 9), show=f"{FS}=0"), body((4, 1), (16, 1), (4, 9), show=f"{FS}=1"),
     line((10, 1), (10, 9), show=f"{FS}=2"), dashed((10, 1), (10, 9), show=f"{FS}=3")],
    text="top", objtype=0,
    choices=[Choice("Type", KIND,
                    T("Frequenzband in Regellage oder Kehrlage, Träger oder unterdrückter Träger",
                      "Frequency band erect or inverted, carrier or suppressed carrier",
                      "Banda en posición normal o invertida, portadora o portadora suprimida",
                      "Banda in posizione diritta o invertita, portante o portante soppressa",
                      "Bande en position droite ou inversée, porteuse ou porteuse supprimée"),
                    [T("Band, Regellage", "Band, erect", "Banda, posición normal", "Banda, diritta", "Bande, droite"),
                     T("Band, Kehrlage", "Band, inverted", "Banda, invertida", "Banda, invertita", "Bande, inversée"),
                     T("Träger", "Carrier", "Portadora", "Portante", "Porteuse"),
                     T("Träger, unterdrückt", "Carrier, suppressed", "Portadora suprimida", "Portante soppressa", "Porteuse supprimée")])],
    comment="Element eines Frequenzplans (IEC 60617-10, Frequenzbanddarstellung): ein Stück Frequenzachse unten (die\n"
            "Elemente stehen nebeneinander auf einer Achse), darauf das Band als rechtwinkliges Dreieck 12 x 8 mm, in\n"
            "Regellage zu hohen Frequenzen (rechts) ansteigend, in Kehrlage fallend; oder der Träger als senkrechter\n"
            "Strich, unterdrückt gestrichelt (Kontextmenü).  Ohne Anschlüsse.  Visios „Frequenzband“ und\n"
            "„Freq.-spek.-element“.  Unsicher: die Striche des Trägers.",
))

# ---------------------------------------------------------------- connecting stage (IEC 60617-9)
OUT2 = "User.Outlets=1"
add(Sym(
    "Connecting stage", "connecting_stage", 20, 20,
    T("Koppelstufe", "Connecting stage", "Etapa de conexión", "Stadio di connessione", "Étage de connexion"),
    T("Koppelstufe einer Vermittlungseinrichtung nach IEC 60617-9: ein Quadrat mit Kreuz, Eingänge links, eine oder zwei Gruppen von Ausgängen rechts.",
      "Connecting stage of switching equipment to IEC 60617-9: a square with a cross, inlets on the left, one or two groups of outlets on the right.",
      "Etapa de conexión de un equipo de conmutación según IEC 60617-9: un cuadrado con una cruz, entradas a la izquierda, uno o dos grupos de salidas a la derecha.",
      "Stadio di connessione di un'apparecchiatura di commutazione secondo IEC 60617-9: un quadrato con una croce, ingressi a sinistra, uno o due gruppi di uscite a destra.",
      "Étage de connexion d'un équipement de commutation selon la CEI 60617-9 : un carré avec une croix, entrées à gauche, un ou deux groupes de sorties à droite."),
    T("Koppelstufe, Koppelfeld, Koppelvielfach, Verbindungsstufe, Vermittlung, Eingänge, Ausgänge, IEC 60617-9",
      "connecting stage, switching network, switching matrix, exchange, inlets, outlets, crosspoint, IEC 60617-9",
      "etapa de conexión, red de conmutación, matriz de conmutación, central, entradas, salidas, IEC 60617-9",
      "stadio di connessione, rete di commutazione, matrice di commutazione, centrale, ingressi, uscite, IEC 60617-9",
      "étage de connexion, réseau de connexion, matrice de commutation, central, entrées, sorties, CEI 60617-9"),
    [(0, 10, "L"),
     # with one group of outlets both points lie on the middle one
     ("raw", "Width", f"IF({OUT2},Height*0.75,Height*0.5)", "-1", "0"),
     ("raw", "Width", f"IF({OUT2},Height*0.25,Height*0.5)", "-1", "0")],
    [cross_square(4, 4, 16, 16), line((0, 10), (4, 10)),
     line((16, 10), (20, 10), show=f"NOT({OUT2})"), line((16, 15), (20, 15), show=OUT2), line((16, 5), (20, 5), show=OUT2)],
    text="top",
    choices=[Choice("Outlets", T("Ausgangsgruppen", "Outlet groups", "Grupos de salidas", "Gruppi di uscite", "Groupes de sorties"),
                    T("Eine Gruppe von Ausgängen oder zwei", "One group of outlets or two", "Un grupo de salidas o dos",
                      "Un gruppo di uscite o due", "Un groupe de sorties ou deux"),
                    [T("Eine", "One", "Uno", "Uno", "Un"), T("Zwei", "Two", "Dos", "Due", "Deux")])],
    comment="Koppelstufe (IEC 60617-9, Koppelstufe allgemein): ein Quadrat 12 mm mit dem Kreuz von Ecke zu Ecke im\n"
            "Kasten 20 x 20 mm, Eingänge links auf halber Höhe; eine Gruppe Ausgänge rechts auf halber Höhe oder zwei\n"
            "Gruppen 5 mm über und unter der Mitte (Kontextmenü; mit einer Gruppe liegen beide Punkte in der Mitte).\n"
            "Visios „Verbindung…“ (Verbindungsstufe).  Unsicher: die Form (Kreuz im Quadrat, eigene Annahme).",
))

# ---------------------------------------------------------------- switching and marking stage (IEC 60617-9)
ONE, MANY = "User.Stages=0", "User.Stages=1"
_st = [rect(4, 2, 36, 18), line((0, 10), (4, 10)), line((36, 10), (40, 10)),
       cross_square(16, 6, 24, 14, "line", ONE), line((4, 10), (16, 10), show=ONE), line((24, 10), (36, 10), show=ONE),
       [cross_square(x, 7, x + 6, 13, "line", MANY) for x in (8, 17, 26)],
       line((4, 10), (8, 10), show=MANY), line((14, 10), (17, 10), show=MANY), line((23, 10), (26, 10), show=MANY),
       line((32, 10), (36, 10), show=MANY),
       text("M", 7.2, 15.4, 2.4, show="User.Kind=1")]
add(Sym(
    "Switching stage", "switching_stage", 40, 20,
    T("Schaltstufe", "Switching stage", "Etapa de conmutación", "Stadio di commutazione", "Étage de commutation"),
    T("Schalt- oder Markierstufe nach IEC 60617-9: abgehender Verkehr über eine oder mehrere Koppelstufen (Quadrate mit Kreuz) in einem Rahmen.",
      "Switching or marking stage to IEC 60617-9: outgoing calls via one or several connecting stages (squares with a cross) in a frame.",
      "Etapa de conmutación o de marcación según IEC 60617-9: llamadas salientes a través de una o varias etapas de conexión (cuadrados con cruz) en un marco.",
      "Stadio di commutazione o di marcatura secondo IEC 60617-9: chiamate uscenti attraverso uno o più stadi di connessione (quadrati con croce) in una cornice.",
      "Étage de commutation ou de marquage selon la CEI 60617-9 : appels sortants par un ou plusieurs étages de connexion (carrés avec croix) dans un cadre."),
    T("Schaltstufe, Wahlstufe, Markierstufe, Signalstufe, Koppelstufe, Vermittlung, abgehender Verkehr, IEC 60617-9",
      "switching stage, marking stage, signal stage, connecting stage, exchange, outgoing calls, IEC 60617-9",
      "etapa de conmutación, etapa de marcación, etapa de conexión, central, llamadas salientes, IEC 60617-9",
      "stadio di commutazione, stadio di marcatura, stadio di connessione, centrale, chiamate uscenti, IEC 60617-9",
      "étage de commutation, étage de marquage, étage de connexion, central, appels sortants, CEI 60617-9"),
    [(0, 10, "L"), (40, 10, "R")], _st, text="top",
    choices=[Choice("Kind", KIND,
                    T("Schaltstufe oder Markierstufe (Kennbuchstabe M)", "Switching stage or marking stage (letter M)",
                      "Etapa de conmutación o de marcación (letra M)", "Stadio di commutazione o di marcatura (lettera M)",
                      "Étage de commutation ou de marquage (lettre M)"),
                    [T("Schaltstufe", "Switching stage", "Conmutación", "Commutazione", "Commutation"),
                     T("Markierstufe", "Marking stage", "Marcación", "Marcatura", "Marquage")]),
             Choice("Stages", T("Koppelstufen", "Connecting stages", "Etapas de conexión", "Stadi di connessione", "Étages de connexion"),
                    T("Über eine Koppelstufe oder über mehrere (drei gezeichnet)", "Via one connecting stage or via several (three drawn)",
                      "A través de una etapa de conexión o de varias (tres dibujadas)", "Attraverso uno stadio di connessione o più (tre disegnati)",
                      "Par un étage de connexion ou par plusieurs (trois dessinés)"),
                    [T("Eine", "One", "Una", "Uno", "Un"), T("Mehrere", "Several", "Varias", "Più", "Plusieurs")])],
    comment="Schaltstufe bzw. Markierstufe (IEC 60617-9, abgehender Verkehr über eine bzw. mehrere Koppelstufen): ein\n"
            "Rahmen 32 x 16 mm im Kasten 40 x 20 mm, darin eine Koppelstufe (Quadrat 8 mm mit Kreuz) oder drei (6 mm)\n"
            "auf der Leitung von links nach rechts.  Art (Schaltstufe, Markierstufe mit M) und Zahl der Koppelstufen\n"
            "im Kontextmenü.  Visios „Schaltstufe“ und „Signalstufe“ (als Markierstufe gedeutet).  Unsicher: die Form,\n"
            "das M der Markierstufe (eigene Annahme).",
))

# ---------------------------------------------------------------- switching equipment (IEC 60617-9)
AUTO, MAN = "User.Kind=0", "User.Kind=1"
add(Sym(
    "Switching equipment", "switching_equipment", 20, 20,
    T("Schalteinrichtung", "Switching equipment", "Equipo de conmutación", "Apparecchiatura di commutazione", "Équipement de commutation"),
    T("Schalteinrichtung nach IEC 60617-9: die Koppelstufe in einem Rahmen, automatisch oder handbedient (mit Handbetätigung).",
      "Switching equipment to IEC 60617-9: the connecting stage in a frame, automatic or manually operated (with the manual actuator).",
      "Equipo de conmutación según IEC 60617-9: la etapa de conexión en un marco, automático o de accionamiento manual (con el accionamiento manual).",
      "Apparecchiatura di commutazione secondo IEC 60617-9: lo stadio di connessione in una cornice, automatica o a comando manuale (con l'azionamento manuale).",
      "Équipement de commutation selon la CEI 60617-9 : l'étage de connexion dans un cadre, automatique ou à commande manuelle (avec la commande manuelle)."),
    T("Schalteinrichtung, Vermittlungseinrichtung, Wähleinrichtung, automatisch, handbedient, Vermittlung, Koppelstufe, IEC 60617-9",
      "switching equipment, exchange, automatic switching, manual switching, switchboard, connecting stage, IEC 60617-9",
      "equipo de conmutación, central, conmutación automática, conmutación manual, centralita, IEC 60617-9",
      "apparecchiatura di commutazione, centrale, commutazione automatica, commutazione manuale, centralino, IEC 60617-9",
      "équipement de commutation, central, autocommutateur, commutation manuelle, standard, CEI 60617-9"),
    [(0, 10, "L"), (20, 10, "R")],
    [rect(2, 2, 18, 18), line((0, 10), (2, 10)), line((18, 10), (20, 10)),
     cross_square(6, 6, 14, 14, "line", AUTO), line((2, 10), (6, 10), show=AUTO), line((14, 10), (18, 10), show=AUTO),
     cross_square(6.5, 8, 13.5, 15, "line", MAN), line((2, 10), (6.5, 10), show=MAN), line((13.5, 10), (18, 10), show=MAN),
     dashed((10, 8), (10, 4.6), show=MAN), line((8.4, 4.6), (11.6, 4.6), show=MAN)],
    text="top",
    choices=[Choice("Kind", KIND,
                    T("Automatisch oder handbedient", "Automatic or manually operated", "Automático o de accionamiento manual",
                      "Automatica o a comando manuale", "Automatique ou à commande manuelle"),
                    [T("Automatisch", "Automatic", "Automático", "Automatica", "Automatique"),
                     T("Handbedient", "Manual", "Manual", "Manuale", "Manuelle")])],
    comment="Schalteinrichtung (IEC 60617-9, automatische Schalteinrichtung: Objektumriss mit Koppelstufe): ein Rahmen\n"
            "16 mm im Kasten 20 x 20 mm, darin die Koppelstufe (Quadrat 8 mm mit Kreuz) auf der Leitung; handbedient\n"
            "mit der Handbetätigung nach IEC 60617-2 (Wirkverbindung und Querstrich) unter der Koppelstufe\n"
            "(Kontextmenü).  Visios „Schalteinrichtung 1“ und „Schalteinrichtung 2“.  Unsicher: die handbediente Form\n"
            "(eigene Zusammensetzung).",
))

# ---------------------------------------------------------------- magnetic storage (pictorial)
DISC, TAPE, DRUM = "User.Medium=0", "User.Medium=1", "User.Medium=2"
_drum = ([(6, 2), (14, 2)] + ell_pts(14, 5, 1.6, 3, -90, 90, 16)[1:] + [(6, 8)] + ell_pts(6, 5, 1.6, 3, 90, 270, 16)[1:-1])
add(Sym(
    "Magnetic storage", "magnetic_storage", 20, 10,
    T("Magnetspeicher", "Magnetic storage", "Almacenamiento magnético", "Memoria magnetica", "Mémoire magnétique"),
    T("Magnetischer Speicher als Bildzeichen: Platte, Band oder Film, Trommel; zusammen mit einem Tonkopf für Aufnahme und Wiedergabe.",
      "Magnetic storage medium as a pictorial symbol: disc, tape or film, drum; together with a head for recording and reproducing.",
      "Medio de almacenamiento magnético como pictograma: disco, cinta o película, tambor; junto con un cabezal de grabación y reproducción.",
      "Supporto di memoria magnetica come pittogramma: disco, nastro o pellicola, tamburo; insieme a una testina di registrazione e riproduzione.",
      "Support de mémoire magnétique en pictogramme : disque, bande ou film, tambour ; avec une tête d'enregistrement et de lecture."),
    T("Magnetspeicher, Plattenspeicher, Magnetplatte, Magnetband, Film, Trommelspeicher, Speicher, Aufzeichnung",
      "magnetic storage, disc storage, magnetic disc, magnetic tape, film, drum storage, storage, recording",
      "almacenamiento magnético, disco magnético, cinta magnética, película, tambor magnético, grabación",
      "memoria magnetica, disco magnetico, nastro magnetico, pellicola, tamburo magnetico, registrazione",
      "mémoire magnétique, disque magnétique, bande magnétique, film, tambour magnétique, enregistrement"),
    [],
    [body(*ell_pts(10, 5, 8, 3.2)[:-1], show=DISC), line(*ell_pts(10, 5, 1.6, 0.64, n=24), show=DISC),
     [body(*ell_pts(x, 5.6, 3.2, 3.2, n=36)[:-1], show=TAPE) for x in (5, 15)],
     [line(*ell_pts(x, 5.6, 0.8, 0.8, n=16), show=TAPE) for x in (5, 15)], line((5, 2.4), (15, 2.4), show=TAPE),
     body(*_drum, show=DRUM), line(*ell_pts(6, 5, 1.6, 3, -90, 90, 16), show=DRUM)],
    text="top", objtype=0,
    choices=[Choice("Medium", T("Träger", "Medium", "Soporte", "Supporto", "Support"),
                    T("Platte, Band oder Film, Trommel", "Disc, tape or film, drum", "Disco, cinta o película, tambor",
                      "Disco, nastro o pellicola, tamburo", "Disque, bande ou film, tambour"),
                    [T("Platte", "Disc", "Disco", "Disco", "Disque"),
                     T("Band oder Film", "Tape or film", "Cinta o película", "Nastro o pellicola", "Bande ou film"),
                     T("Trommel", "Drum", "Tambor", "Tamburo", "Tambour")])],
    comment="Magnetspeicher: eigene Darstellung als Bildzeichen (IEC 60617-9 zeichnet Aufnahme und Wiedergabe mit dem\n"
            "Kopf; der Träger hier schlicht), Kasten 20 x 10 mm, ohne Anschlüsse.  Träger im Kontextmenü: Platte (flache\n"
            "Ellipse 16 x 6,4 mm mit Mittelloch), Band oder Film (zwei Spulen 6,4 mm, das Band unten tangential),\n"
            "Trommel (liegender Zylinder 11 x 6 mm).  Visios „Magnetplatte“, „Magnetban… Film“, „Magnettro…“ und\n"
            "„Magnetisch“ (magnetische Speicherung).",
))

# ---------------------------------------------------------------- head with the recording functions (IEC 60617-9)
HC, HR = (10, 9), 5
FN = "User.Function"
add(Sym(
    "Head", "head", 20, 20,
    T("Tonkopf", "Head", "Cabezal", "Testina", "Tête"),
    T("Kopf nach IEC 60617-9: ein Ringkern mit dem Spalt zum Träger hin; die Funktion (Aufnahme, Wiedergabe, beides, Löschen) als Pfeil bzw. Kreuz, wahlweise stereo.",
      "Head to IEC 60617-9: a ring core with its gap towards the medium; the function (recording, reproducing, both, erasing) as an arrow or cross, optionally stereo.",
      "Cabezal según IEC 60617-9: un núcleo anular con el entrehierro hacia el soporte; la función (grabación, reproducción, ambas, borrado) como flecha o cruz, opcionalmente estéreo.",
      "Testina secondo IEC 60617-9: un nucleo ad anello con il traferro verso il supporto; la funzione (registrazione, riproduzione, entrambe, cancellazione) come freccia o croce, a scelta stereo.",
      "Tête selon la CEI 60617-9 : un noyau annulaire avec l'entrefer vers le support ; la fonction (enregistrement, lecture, les deux, effacement) en flèche ou croix, au choix stéréo."),
    T("Tonkopf, Magnetkopf, Wandlerkopf, Aufnahme, Wiedergabe, Löschkopf, Stereo, IEC 60617-9",
      "head, magnetic head, transducer head, recording, reproducing, playback, erasing head, stereo, IEC 60617-9",
      "cabezal, cabezal magnético, grabación, reproducción, borrado, estéreo, IEC 60617-9",
      "testina, testina magnetica, registrazione, riproduzione, cancellazione, stereo, IEC 60617-9",
      "tête, tête magnétique, enregistrement, lecture, effacement, stéréo, CEI 60617-9"),
    [(10, 20, "U")],
    [ring(HC[0], HC[1], HR, -80, 260), line((10, 20), (10, 14)),
     arr((10, 12.4), (10, 5.2), show=f"{FN}=1"), arr((10, 5.6), (10, 12.6), show=f"{FN}=2"),
     dbl((10, 5.4), (10, 12.6), show=f"{FN}=3"),
     line((8, 7), (12, 11), show=f"{FN}=4"), line((8, 11), (12, 7), show=f"{FN}=4"),
     line((8.8, 15.6), (11.2, 17), show="User.Stereo=1"), line((8.8, 17.2), (11.2, 18.6), show="User.Stereo=1")],
    text="right",
    choices=[Choice("Function", T("Funktion", "Function", "Función", "Funzione", "Fonction"),
                    T("Allgemein, Aufnahme, Wiedergabe, Aufnahme und Wiedergabe oder Löschen",
                      "General, recording, reproducing, recording and reproducing, or erasing",
                      "General, grabación, reproducción, grabación y reproducción, o borrado",
                      "Generale, registrazione, riproduzione, registrazione e riproduzione, o cancellazione",
                      "Général, enregistrement, lecture, enregistrement et lecture, ou effacement"),
                    [T("Allgemein", "General", "General", "Generale", "Général"),
                     T("Aufnahme", "Recording", "Grabación", "Registrazione", "Enregistrement"),
                     T("Wiedergabe", "Reproducing", "Reproducción", "Riproduzione", "Lecture"),
                     T("Aufnahme und Wiedergabe", "Recording and reproducing", "Grabación y reproducción", "Registrazione e riproduzione",
                       "Enregistrement et lecture"),
                     T("Löschen", "Erasing", "Borrado", "Cancellazione", "Effacement")]),
             Choice("Stereo", T("Stereo", "Stereo", "Estéreo", "Stereo", "Stéréo"),
                    T("Stereo: zwei Kanäle (zwei Striche an der Zuleitung)", "Stereo: two channels (two strokes on the lead)",
                      "Estéreo: dos canales (dos trazos en el conductor)", "Stereo: due canali (due tratti sul conduttore)",
                      "Stéréo : deux canaux (deux traits sur le conducteur)"),
                    None, 0, T("Stereo", "Stereo", "Estéreo", "Stereo", "Stéréo"))],
    comment="Kopf, Tonkopf (IEC 60617-9, Wandler für Aufnahme und Wiedergabe): ein Ringkern (Kreis 10 mm, Mitte bei\n"
            "10/9 mm) mit dem Spalt unten zum Träger hin, die Zuleitung nach oben zum Anschluss.  Funktion im\n"
            "Kontextmenü: Aufnahme (Pfeil zum Spalt), Wiedergabe (Pfeil vom Spalt), beides (Doppelpfeil), Löschen\n"
            "(Kreuz); Stereo (Ja/Nein) mit zwei Strichen an der Zuleitung (zwei Kanäle).  Visios „Wandlerkopf“,\n"
            "„Aufzeichnu…“, „Wiedergeben“, „Aufzeichnu… und Wiede…“, „Löschen“ und „Stereo“ in einem Master.\n"
            "Unsicher: der Ringkern als Kopf und das Stereo-Kennzeichen (eigene Annahme).",
))

# ---------------------------------------------------------------- moving coil, moving core
COIL, CORE = "User.Kind=0", "User.Kind=1"
add(Sym(
    "Moving coil or core", "moving_coil", 20, 10,
    T("Tauchspule, Tauchkern", "Moving coil, moving core", "Bobina móvil, núcleo móvil", "Bobina mobile, nucleo mobile",
      "Bobine mobile, noyau plongeur"),
    T("Wandlerprinzip: eine Wicklung mit beweglicher Spule (Tauchspule, elektrodynamisch) oder beweglichem Kern (Tauchkern), die Bewegung als Doppelpfeil nach IEC 60617-2.",
      "Transducer principle: a winding with a moving coil (electrodynamic) or a moving core (plunger), the movement as a double arrow to IEC 60617-2.",
      "Principio del transductor: un devanado con bobina móvil (electrodinámico) o núcleo móvil, el movimiento como doble flecha según IEC 60617-2.",
      "Principio del trasduttore: un avvolgimento con bobina mobile (elettrodinamico) o nucleo mobile, il movimento come doppia freccia secondo IEC 60617-2.",
      "Principe du transducteur : un enroulement à bobine mobile (électrodynamique) ou à noyau plongeur, le mouvement en double flèche selon la CEI 60617-2."),
    T("Tauchspule, Tauchkern, bewegliche Spule, beweglicher Kern, elektrodynamisch, Wandler, Lautsprecher, Mikrofon",
      "moving coil, moving core, plunger, electrodynamic, transducer, loudspeaker, microphone, moving iron",
      "bobina móvil, núcleo móvil, electrodinámico, transductor, altavoz, micrófono",
      "bobina mobile, nucleo mobile, elettrodinamico, trasduttore, altoparlante, microfono",
      "bobine mobile, noyau plongeur, électrodynamique, transducteur, haut-parleur, microphone"),
    [(0, 5, "L"), (20, 5, "R")],
    [line((0, 5), (4, 5)), humps(4, 16, 5, 4), line((16, 5), (20, 5)),
     dbl((6, 8.8), (14, 8.8), show=COIL),
     line((5, 3.4), (15, 3.4), show=CORE), dbl((6, 1.4), (14, 1.4), show=CORE)],
    text="top",
    choices=[Choice("Kind", KIND,
                    T("Bewegliche Spule (Tauchspule) oder beweglicher Kern (Tauchkern)", "Moving coil or moving core (plunger)",
                      "Bobina móvil o núcleo móvil", "Bobina mobile o nucleo mobile", "Bobine mobile ou noyau plongeur"),
                    [T("Bewegliche Spule", "Moving coil", "Bobina móvil", "Bobina mobile", "Bobine mobile"),
                     T("Beweglicher Kern", "Moving core", "Núcleo móvil", "Nucleo mobile", "Noyau plongeur")])],
    comment="Tauchspule bzw. Tauchkern: die Wicklung nach IEC 60617-4 (vier Halbkreise 3 mm) waagrecht 20 x 10 mm mit\n"
            "Anschlüssen links und rechts; bewegliche Spule mit dem Doppelpfeil der Bewegung (IEC 60617-2) darüber,\n"
            "beweglicher Kern mit dem Kernstrich unter der Wicklung und dem Doppelpfeil darunter (Kontextmenü).\n"
            "Visios „Bewegliche Spule“ und „Beweglicher Kern“.  Unsicher: die Form (eigene Zusammensetzung aus\n"
            "IEC 60617-2/-4).",
))

# ---------------------------------------------------------------- line with amplifier (IEC 60617-10)
ONEW, TWOW = "User.Direction=0", "User.Direction=1"
add(Sym(
    "Line with amplifier", "line_amplifier", 30, 10,
    T("Leitung mit Verstärker", "Line with amplifier", "Línea con amplificador", "Linea con amplificatore", "Ligne avec amplificateur"),
    T("Übertragungsleitung mit Verstärker nach IEC 60617-10: das Dreieck in Signalrichtung auf der Leitung, oder ein Zweirichtungsverstärker (zwei Dreiecke gegeneinander).",
      "Transmission line with amplifier to IEC 60617-10: the triangle on the line in the direction of the signal, or a two-way repeater (two opposed triangles).",
      "Línea de transmisión con amplificador según IEC 60617-10: el triángulo sobre la línea en el sentido de la señal, o un repetidor bidireccional (dos triángulos opuestos).",
      "Linea di trasmissione con amplificatore secondo IEC 60617-10: il triangolo sulla linea nel verso del segnale, o un ripetitore bidirezionale (due triangoli opposti).",
      "Ligne de transmission avec amplificateur selon la CEI 60617-10 : le triangle sur la ligne dans le sens du signal, ou un répéteur bidirectionnel (deux triangles opposés)."),
    T("Leitungsverstärker, Verstärker, Zwischenverstärker, Zweidrahtverstärker, Übertragung, Leitung, IEC 60617-10",
      "line amplifier, amplifier, repeater, two-way repeater, transmission, line, IEC 60617-10",
      "amplificador de línea, amplificador, repetidor, repetidor bidireccional, transmisión, IEC 60617-10",
      "amplificatore di linea, amplificatore, ripetitore, ripetitore bidirezionale, trasmissione, IEC 60617-10",
      "amplificateur de ligne, amplificateur, répéteur, répéteur bidirectionnel, transmission, CEI 60617-10"),
    [(0, 5, "L"), (30, 5, "R")],
    [line((0, 5), (10, 5)), line((20, 5), (30, 5)),
     body((10, 1), (20, 5), (10, 9), show=ONEW),
     rect(10, 1, 20, 9, show=TWOW), line((12, 5.8), (18, 7), (12, 8.2), (12, 5.8), show=TWOW),
     line((18, 1.8), (12, 3), (18, 4.2), (18, 1.8), show=TWOW)],
    text="top",
    choices=[Choice("Direction", T("Richtung", "Direction", "Sentido", "Verso", "Sens"),
                    T("Verstärkung in einer Richtung oder in beiden (Zweirichtungsverstärker)", "Amplification in one direction or in both (two-way repeater)",
                      "Amplificación en un sentido o en ambos (repetidor bidireccional)", "Amplificazione in un verso o in entrambi (ripetitore bidirezionale)",
                      "Amplification dans un sens ou dans les deux (répéteur bidirectionnel)"),
                    [T("Eine Richtung", "One way", "Un sentido", "Un verso", "Un sens"),
                     T("Zwei Richtungen", "Two way", "Dos sentidos", "Due versi", "Deux sens")])],
    comment="Leitung mit Verstärker (IEC 60617-10, Verstärker): waagrecht 30 x 10 mm, die Leitung von links nach rechts,\n"
            "in der Mitte das Verstärkerdreieck 10 x 8 mm in Signalrichtung; Zweirichtungsverstärker (Kontextmenü) als\n"
            "Rechteck 10 x 8 mm mit zwei Dreiecken gegeneinander.  Visios „Schaltkreis m. Verstärker“.  Unsicher:\n"
            "die Form des Zweirichtungsverstärkers.",
))

# ---------------------------------------------------------------- pulse modulation (IEC 60617-10)
PT = "User.Type"


def pulses(*xs, h=7, show=None):
    """a pulse train on the base line y 2: xs are the rising and falling edges in turn, 2 ... 18"""
    pts = [(2, 2)]
    for k, x in enumerate(xs):
        up = k % 2 == 0
        pts += [(x, 2 if up else h), (x, h if up else 2)]
    pts.append((18, 2))
    return line(*pts, show=show)


add(Sym(
    "Pulse modulation", "pulse_modulation", 20, 10,
    T("Pulsmodulation", "Pulse modulation", "Modulación de impulsos", "Modulazione a impulsi", "Modulation d'impulsions"),
    T("Kennzeichen der Pulsmodulation: ein Impuls mit dem Pfeil der veränderten Größe (Amplitude, Dauer, Lage, Frequenz) oder eine Impulsgruppe für Pulscodemodulation.",
      "Qualifier of pulse modulation: a pulse with the arrow of the modulated quantity (amplitude, duration, position, frequency) or a pulse group for pulse-code modulation.",
      "Símbolo distintivo de la modulación de impulsos: un impulso con la flecha de la magnitud modulada (amplitud, duración, posición, frecuencia) o un grupo de impulsos para la modulación por codificación de impulsos.",
      "Simbolo distintivo della modulazione a impulsi: un impulso con la freccia della grandezza modulata (ampiezza, durata, posizione, frequenza) o un gruppo di impulsi per la modulazione a codice di impulsi.",
      "Symbole distinctif de la modulation d'impulsions : une impulsion avec la flèche de la grandeur modulée (amplitude, durée, position, fréquence) ou un groupe d'impulsions pour la modulation par impulsions et codage."),
    T("Pulsmodulation, PAM, PDM, PWM, PPM, PCM, Pulscodemodulation, Impuls",
      "pulse modulation, PAM, PDM, PWM, PPM, PCM, pulse-code modulation, pulse",
      "modulación de impulsos, PAM, PWM, PPM, PCM, MIC, impulso",
      "modulazione a impulsi, PAM, PWM, PPM, PCM, impulso",
      "modulation d'impulsions, MIA, MID, MIP, MIC, PCM, impulsion"),
    [],
    [pulses(8, 12, show=f"{PT}=0"), dbl((10, 4.6), (10, 9.8), show=f"{PT}=0"),
     pulses(7, 11, show=f"{PT}=1"), dbl((8.6, 4.6), (14.4, 4.6), show=f"{PT}=1"),
     pulses(8, 12, show=f"{PT}=2"), dbl((5.4, 8.8), (14.6, 8.8), show=f"{PT}=2"),
     pulses(5, 7.5, 12.5, 15, show=f"{PT}=3"), dbl((6.25, 8.8), (13.75, 8.8), show=f"{PT}=3"),
     pulses(4, 6, 8, 10, 14, 16, show=f"{PT}=4")],
    text="top", objtype=0,
    choices=[Choice("Type", KIND,
                    T("Pulsamplituden-, Pulsdauer-, Pulslage-, Pulsfrequenz- oder Pulscodemodulation",
                      "Pulse-amplitude, pulse-duration, pulse-position, pulse-frequency or pulse-code modulation",
                      "Modulación de impulsos en amplitud, duración, posición, frecuencia o por codificación",
                      "Modulazione di impulsi in ampiezza, durata, posizione, frequenza o a codice",
                      "Modulation d'impulsions en amplitude, durée, position, fréquence ou par codage"),
                    [T("Amplitude (PAM)", "Amplitude (PAM)", "Amplitud (PAM)", "Ampiezza (PAM)", "Amplitude (MIA)"),
                     T("Dauer (PDM)", "Duration (PDM)", "Duración (PDM)", "Durata (PDM)", "Durée (MID)"),
                     T("Lage (PPM)", "Position (PPM)", "Posición (PPM)", "Posizione (PPM)", "Position (MIP)"),
                     T("Frequenz (PFM)", "Frequency (PFM)", "Frecuencia (PFM)", "Frequenza (PFM)", "Fréquence (MIF)"),
                     T("Code (PCM)", "Code (PCM)", "Código (PCM)", "Codice (PCM)", "Codage (MIC)")])],
    comment="Pulsmodulation (IEC 60617-10, Kennzeichen der Modulationsart): ein Kennzeichen ohne Anschlüsse, 20 x 10 mm,\n"
            "Impulse 5 mm hoch auf einer Grundlinie; Art im Kontextmenü: Amplitude (senkrechter Doppelpfeil durch\n"
            "das Dach), Dauer (Doppelpfeil durch die Rückflanke), Lage (Doppelpfeil über dem Impuls), Frequenz (zwei\n"
            "Impulse, Doppelpfeil zwischen ihnen), Code (eine Impulsgruppe 1101).  Visios „Impulsmod…“.  Unsicher:\n"
            "die Pfeile (eigene Annahme nach IEEE-üblicher Lesart, die IEC-Formen nicht geprüft).",
))

# ---------------------------------------------------------------- converter (IEC 60617-2/-10)
add(Sym(
    "Signal converter", "signal_converter", 20, 20,
    T("Umsetzer, Wandler", "Signal converter", "Convertidor", "Convertitore", "Convertisseur"),
    T("Umsetzer nach IEC 60617-2/-10: ein Quadrat mit Diagonale, die Eingangsgröße links oben, die Ausgangsgröße rechts unten; wahlweise Frequenzumsetzer (f1, f2).",
      "Converter to IEC 60617-2/-10: a square with a diagonal, the input quantity top left, the output quantity bottom right; optionally a frequency changer (f1, f2).",
      "Convertidor según IEC 60617-2/-10: un cuadrado con una diagonal, la magnitud de entrada arriba a la izquierda, la de salida abajo a la derecha; opcionalmente convertidor de frecuencia (f1, f2).",
      "Convertitore secondo IEC 60617-2/-10: un quadrato con una diagonale, la grandezza d'ingresso in alto a sinistra, quella d'uscita in basso a destra; a scelta convertitore di frequenza (f1, f2).",
      "Convertisseur selon la CEI 60617-2/-10 : un carré avec une diagonale, la grandeur d'entrée en haut à gauche, celle de sortie en bas à droite ; au choix changeur de fréquence (f1, f2)."),
    T("Umsetzer, Wandler, Frequenzumsetzer, Signalwandler, Umformer, Konverter, IEC 60617-10",
      "converter, transducer, frequency changer, frequency converter, signal converter, IEC 60617-10",
      "convertidor, transductor, convertidor de frecuencia, cambiador de frecuencia, IEC 60617-10",
      "convertitore, trasduttore, convertitore di frequenza, cambiatore di frequenza, IEC 60617-10",
      "convertisseur, transducteur, changeur de fréquence, convertisseur de fréquence, CEI 60617-10"),
    [(0, 10, "L"), (20, 10, "R")],
    [rect(5, 5, 15, 15), line((5, 5), (15, 15)), line((0, 10), (5, 10)), line((15, 10), (20, 10)),
     sub("f", "1", 7.8, 12.4, 2.6, show="User.Type=1"), sub("f", "2", 12.2, 7.6, 2.6, show="User.Type=1")],
    text="top",
    choices=[Choice("Type", KIND,
                    T("Umsetzer allgemein oder Frequenzumsetzer", "Converter, general, or frequency changer",
                      "Convertidor general o convertidor de frecuencia", "Convertitore generale o convertitore di frequenza",
                      "Convertisseur général ou changeur de fréquence"),
                    [T("Allgemein", "General", "General", "Generale", "Général"),
                     T("Frequenzumsetzer", "Frequency changer", "Convertidor de frecuencia", "Convertitore di frequenza",
                       "Changeur de fréquence")])],
    comment="Umsetzer, Wandler (IEC 60617-2 Umformer allgemein, IEC 60617-10 Frequenzumsetzer): ein Quadrat 10 mm mit der\n"
            "Diagonale von links unten nach rechts oben im Kasten 20 x 20 mm, Ein- und Ausgang links und rechts auf\n"
            "halber Höhe.  Frequenzumsetzer (Kontextmenü) mit f1 links oben und f2 rechts unten.  Visios „Wandler“.",
))

# ---------------------------------------------------------------- two-port network
add(Sym(
    "Two-port network", "two_port_network", 20, 20,
    T("Vierpol (Netzwerk)", "Two-port network", "Cuadripolo", "Quadripolo", "Quadripôle"),
    T("Vierpol, Netzwerk nach IEC 60617: ein Rechteck mit zwei Klemmenpaaren, Eingang links, Ausgang rechts.",
      "Two-port network to IEC 60617: a rectangle with two pairs of terminals, input on the left, output on the right.",
      "Cuadripolo, red según IEC 60617: un rectángulo con dos pares de bornes, entrada a la izquierda, salida a la derecha.",
      "Quadripolo, rete secondo IEC 60617: un rettangolo con due coppie di morsetti, ingresso a sinistra, uscita a destra.",
      "Quadripôle, réseau selon la CEI 60617 : un rectangle avec deux paires de bornes, entrée à gauche, sortie à droite."),
    T("Vierpol, Netzwerk, Zweitor, Klemmenpaar, Übertragungsglied, Nachbildung, IEC 60617",
      "two-port, network, quadripole, four-terminal network, terminal pair, IEC 60617",
      "cuadripolo, red, bipuerta, red de cuatro terminales, IEC 60617",
      "quadripolo, rete, doppio bipolo, rete a quattro terminali, IEC 60617",
      "quadripôle, réseau, biporte, réseau à quatre bornes, CEI 60617"),
    [(0, 15, "L"), (0, 5, "L"), (20, 15, "R"), (20, 5, "R")],
    [rect(5, 2, 15, 18), line((0, 15), (5, 15)), line((0, 5), (5, 5)), line((15, 15), (20, 15)), line((15, 5), (20, 5))],
    text="top",
    comment="Vierpol, Netzwerk (IEC 60617, Objektumriss mit zwei Klemmenpaaren): ein Rechteck 10 x 16 mm im Kasten\n"
            "20 x 20 mm, Eingangsklemmen links und Ausgangsklemmen rechts je 5 mm über und unter der Mitte.  Visios\n"
            "„Netzwerke“.",
))

# ---------------------------------------------------------------- hybrid (IEC 60617-10)
add(Sym(
    "Hybrid", "hybrid", 20, 20,
    T("Gabelschaltung", "Hybrid", "Híbrido", "Ibrido (forchetta)", "Hybride (termineur)"),
    T("Gabelschaltung: Übergang von der Zweidrahtseite (links) auf die Vierdrahtseite (rechts) mit Sende- und Empfangszweig.",
      "Hybrid: transition from the two-wire side (left) to the four-wire side (right) with its send and receive paths.",
      "Híbrido: paso del lado de dos hilos (izquierda) al de cuatro hilos (derecha) con sus ramas de emisión y recepción.",
      "Ibrido (forchetta): passaggio dal lato a due fili (sinistra) al lato a quattro fili (destra) con i rami di trasmissione e ricezione.",
      "Hybride (termineur) : passage du côté deux fils (gauche) au côté quatre fils (droite) avec ses voies d'émission et de réception."),
    T("Gabelschaltung, Gabel, Gabelübertrager, Zweidraht, Vierdraht, Hybrid, Fernsprechen, IEC 60617-10",
      "hybrid, hybrid transformer, two-wire, four-wire, termination, telephony, IEC 60617-10",
      "híbrido, transformador híbrido, dos hilos, cuatro hilos, telefonía, IEC 60617-10",
      "ibrido, forchetta, trasformatore ibrido, due fili, quattro fili, telefonia, IEC 60617-10",
      "hybride, termineur, transformateur différentiel, deux fils, quatre fils, téléphonie, CEI 60617-10"),
    [(0, 10, "L"), (20, 15, "R"), (20, 5, "R")],
    [rect(5, 3, 15, 17), line((0, 10), (5, 10)),
     line((5, 10), (9, 10), (15, 15)), line((9, 10), (15, 5)),
     arr((15, 15), (19.6, 15)), arr((20, 5), (15.6, 5))],
    text="top",
    comment="Gabelschaltung (Gabel, Übergang Zweidraht/Vierdraht): ein Rechteck 10 x 14 mm im Kasten 20 x 20 mm, die\n"
            "Zweidrahtseite links auf halber Höhe, innen gabelt sich der Weg zur Vierdrahtseite rechts, oben der\n"
            "Sendezweig (Pfeil hinaus), unten der Empfangszweig (Pfeil hinein), je 5 mm über und unter der Mitte.\n"
            "Visios „Gabelschalt…“.  Unsicher: die Form (eigene Darstellung; die IEC-60617-10-Form nicht geprüft).",
))

# ---------------------------------------------------------------- modulator, demodulator (IEC 60617-10)
MOD, DEM = "User.Kind=0", "User.Kind=1"
add(Sym(
    "Modulator", "modulator", 20, 20,
    T("Modulator, Demodulator", "Modulator, demodulator", "Modulador, demodulador", "Modulatore, demodulatore", "Modulateur, démodulateur"),
    T("Modulator bzw. Demodulator nach IEC 60617-10: ein Quadrat mit Diagonale, das Signal (~) und die modulierte Hochfrequenz (≈) zu beiden Seiten, der Träger von unten.",
      "Modulator or demodulator to IEC 60617-10: a square with a diagonal, the signal (~) and the modulated high frequency (≈) on either side, the carrier from below.",
      "Modulador o demodulador según IEC 60617-10: un cuadrado con una diagonal, la señal (~) y la alta frecuencia modulada (≈) a cada lado, la portadora desde abajo.",
      "Modulatore o demodulatore secondo IEC 60617-10: un quadrato con una diagonale, il segnale (~) e l'alta frequenza modulata (≈) ai due lati, la portante dal basso.",
      "Modulateur ou démodulateur selon la CEI 60617-10 : un carré avec une diagonale, le signal (~) et la haute fréquence modulée (≈) de part et d'autre, la porteuse par le bas."),
    T("Modulator, Demodulator, Modulation, Träger, Trägerfrequenz, Mischer, IEC 60617-10",
      "modulator, demodulator, modulation, carrier, carrier frequency, mixer, IEC 60617-10",
      "modulador, demodulador, modulación, portadora, mezclador, IEC 60617-10",
      "modulatore, demodulatore, modulazione, portante, miscelatore, IEC 60617-10",
      "modulateur, démodulateur, modulation, porteuse, mélangeur, CEI 60617-10"),
    [(0, 10, "L"), (20, 10, "R"), (10, 0, "D")],
    [rect(5, 5, 15, 15), line((5, 5), (15, 15)), line((0, 10), (5, 10)), line((15, 10), (20, 10)), line((10, 0), (10, 5)),
     tilde(8, 12.2, 1.6, 0.8, show=MOD), hf(12, 7.8, show=MOD),
     hf(8, 12.2, show=DEM), tilde(12, 7.8, 1.6, 0.8, show=DEM)],
    text="top",
    choices=[Choice("Kind", KIND,
                    T("Modulator oder Demodulator", "Modulator or demodulator", "Modulador o demodulador", "Modulatore o demodulatore",
                      "Modulateur ou démodulateur"),
                    [T("Modulator", "Modulator", "Modulador", "Modulatore", "Modulateur"),
                     T("Demodulator", "Demodulator", "Demodulador", "Demodulatore", "Démodulateur")])],
    comment="Modulator bzw. Demodulator (IEC 60617-10, Modulator, Demodulator): ein Quadrat 10 mm mit Diagonale im\n"
            "Kasten 20 x 20 mm wie der Umsetzer, Eingang links, Ausgang rechts, der Träger von unten.  Modulator: das\n"
            "Signal (~) links oben, die Hochfrequenz (≈, IEC 60617-2) rechts unten; Demodulator umgekehrt\n"
            "(Kontextmenü).  Visios „Modulator“.  Unsicher: die Form (Umsetzer mit Kennzeichen, eigene Annahme).",
))

# ---------------------------------------------------------------- line concentrator (IEC 60617-11)
add(Sym(
    "Line concentrator", "line_concentrator", 20, 20,
    T("Konzentrator", "Line concentrator", "Concentrador de líneas", "Concentratore di linee", "Concentrateur de lignes"),
    T("Leitungskonzentrator nach IEC 60617-11: viele Leitungen links werden auf weniger Leitungen rechts zusammengefasst.",
      "Line concentrator to IEC 60617-11: many lines on the left are concentrated onto fewer lines on the right.",
      "Concentrador de líneas según IEC 60617-11: muchas líneas a la izquierda se concentran en menos líneas a la derecha.",
      "Concentratore di linee secondo IEC 60617-11: molte linee a sinistra sono concentrate su meno linee a destra.",
      "Concentrateur de lignes selon la CEI 60617-11 : de nombreuses lignes à gauche sont concentrées sur moins de lignes à droite."),
    T("Konzentrator, Leitungskonzentrator, Konzentration, Teilnehmerleitungen, Vermittlung, IEC 60617-11",
      "concentrator, line concentrator, concentration, subscriber lines, exchange, IEC 60617-11",
      "concentrador, concentrador de líneas, líneas de abonado, central, IEC 60617-11",
      "concentratore, concentratore di linee, linee d'utente, centrale, IEC 60617-11",
      "concentrateur, concentrateur de lignes, lignes d'abonné, central, CEI 60617-11"),
    [(0, 15, "L"), (0, 10, "L"), (0, 5, "L"), (20, 10, "R")],
    [body((5, 2), (15, 7), (15, 13), (5, 18)),
     line((0, 15), (5, 15)), line((0, 10), (5, 10)), line((0, 5), (5, 5)), line((15, 10), (20, 10))],
    text="top",
    comment="Leitungskonzentrator (IEC 60617-11): ein Trapez im Kasten 20 x 20 mm, links 16 mm hoch, rechts 6 mm, drei\n"
            "Leitungen links (5 mm Abstand) und eine rechts auf halber Höhe.  Visios „Konzentrier…“.  Unsicher: die\n"
            "Form (eigene Annahme nach der Beschreibung „viele Leitungen links auf weniger rechts“).",
))

# ---------------------------------------------------------------- optoelectronic sensor
add(Sym(
    "Optoelectronic sensor", "optoelectronic_sensor", 20, 20,
    T("Optoelektronischer Sensor", "Optoelectronic sensor", "Sensor optoelectrónico", "Sensore optoelettronico", "Capteur optoélectronique"),
    T("Lichtempfindlicher Sensor: ein Block, auf den die zwei parallelen Pfeile der optischen Strahlung (IEC 60617-2) zeigen.",
      "Light-sensitive sensor: a block with the two parallel arrows of optical radiation (IEC 60617-2) pointing at it.",
      "Sensor sensible a la luz: un bloque al que apuntan las dos flechas paralelas de la radiación óptica (IEC 60617-2).",
      "Sensore sensibile alla luce: un blocco su cui puntano le due frecce parallele della radiazione ottica (IEC 60617-2).",
      "Capteur photosensible : un bloc vers lequel pointent les deux flèches parallèles du rayonnement optique (CEI 60617-2)."),
    T("Lichtsensor, optoelektronisch, Fotosensor, Lichtschranke, lichtempfindlich, Strahlung, IEC 60617-2",
      "light sensor, optoelectronic, photosensor, photoelectric, light-sensitive, radiation, IEC 60617-2",
      "sensor de luz, optoelectrónico, fotosensor, fotoeléctrico, radiación, IEC 60617-2",
      "sensore di luce, optoelettronico, fotosensore, fotoelettrico, radiazione, IEC 60617-2",
      "capteur de lumière, optoélectronique, photocapteur, photoélectrique, rayonnement, CEI 60617-2"),
    [(0, 10, "L"), (20, 10, "R")],
    [rect(5, 6, 15, 14), line((0, 10), (5, 10)), line((15, 10), (20, 10)),
     arr((2.2, 19.4), (6.4, 15.2)), arr((5.6, 19.4), (9.8, 15.2))],
    text="right",
    comment="Optoelektronischer Sensor: ein Block 10 x 8 mm im Kasten 20 x 20 mm mit Anschlüssen links und rechts auf\n"
            "halber Höhe, von links oben zeigen die zwei parallelen Pfeile der optischen Strahlung (IEC 60617-2) auf\n"
            "ihn.  Visios „Optoelektr. Sensor“.  Unsicher: Block statt eines bestimmten Bauelements (eigene\n"
            "Zusammensetzung).",
))

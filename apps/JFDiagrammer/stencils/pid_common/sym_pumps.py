# sym_pumps.py -- (JD38) the masters of "Geräte – Pumpen und Verdichter" (stencils/pid_pumps, SH-086)
# for make_pid.py, first part (probe sheet): pumps, compressors, fans and ejectors after ISO 10628-2,
# drawn anew.  The circle of a machine is 20 mm across in a 20 x 20 mm box, inlet (suction) left and
# outlet (discharge) right on the middle line, so a pump sits in a straight pipe.

import math

from make_pid import T, Sym, Choice, line, body, circle, ellipse, path, ink, arc, arrow

SYMBOLS = []
CAT = "Process;Equipment;Pump"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def on(deg, r=10.0, c=(10.0, 10.0)):
    """a point on the circle at `deg` degrees"""
    a = math.radians(deg)
    return (round(c[0] + r * math.cos(a), 4), round(c[1] + r * math.sin(a), 4))


def lobe(cx, cy, a, r, vertical, show=None):
    """a two-lobe rotor (Roots): the outline of two circles of radius r, their centres 2a apart"""
    h = math.sqrt(r * r - a * a)
    if vertical:
        p1, p2, far1, far2 = (cx + h, cy), (cx - h, cy), (cx, cy + a + r), (cx, cy - a - r)
    else:
        p1, p2, far1, far2 = (cx, cy + h), (cx, cy - h), (cx - a - r, cy), (cx + a + r, cy)
    r4 = lambda p: (round(p[0], 4), round(p[1], 4))
    p1, p2, far1, far2 = r4(p1), r4(p2), r4(far1), r4(far2)
    return path([("M",) + p1, ("A",) + p2 + far1, ("A",) + p1 + far2], kind="line", show=show)


def piston(cx, top, w=6.0, h=2.5, rod=4.5, show=None):
    """a piston (an open box w x h, its top at `top`) with the rod below it"""
    x0, x1, y0 = cx - w / 2, cx + w / 2, top - h
    return [line((x0, y0), (x1, y0), (x1, top), (x0, top), (x0, y0), show=show), line((cx, y0), (cx, y0 - rod), show=show)]


INOUT = [(0, 10, "L"), (20, 10, "R")]

KIND = Choice(
    "Kind", T("Bauart", "Kind", "Tipo", "Tipo", "Type"),
    T("Die Bauart der Pumpe", "The kind of pump", "El tipo de bomba", "Il tipo di pompa", "Le type de pompe"),
    [T("Kreiselpumpe", "Centrifugal pump", "Bomba centrífuga", "Pompa centrifuga", "Pompe centrifuge"),
     T("Verdrängerpumpe", "Positive displacement pump", "Bomba volumétrica", "Pompa volumetrica", "Pompe volumétrique"),
     T("Zahnradpumpe", "Gear pump", "Bomba de engranajes", "Pompa a ingranaggi", "Pompe à engrenages"),
     T("Schraubenpumpe", "Screw pump", "Bomba de tornillo", "Pompa a vite", "Pompe à vis"),
     T("Membranpumpe", "Diaphragm pump", "Bomba de membrana", "Pompa a membrana", "Pompe à membrane"),
     T("Kolbenpumpe", "Piston pump", "Bomba de pistón", "Pompa a pistone", "Pompe à piston"),
     T("Drehkolbenpumpe", "Rotary lobe pump", "Bomba de lóbulos", "Pompa a lobi", "Pompe à lobes"),
     T("Dosierpumpe", "Metering pump", "Bomba dosificadora", "Pompa dosatrice", "Pompe doseuse")],
    0,
)
pump_draw = [
    circle(10, 10, 10),
    # centrifugal: the triangle pointing to the outlet
    line(on(120), (20, 10), on(240), show="User.Kind=0"),
    # positive displacement: the triangle and a short bar across the inlet side
    line(on(120), (20, 10), on(240), show="User.Kind=1"),
    line((5, 6), (5, 14), show="User.Kind=1"),
    # gear: two small circles touching
    circle(10, 13, 3, kind="line", show="User.Kind=2"),
    circle(10, 7, 3, kind="line", show="User.Kind=2"),
    # screw: a zigzag along the axis
    line((3, 10), (5, 13), (7.5, 7), (10, 13), (12.5, 7), (15, 13), (17, 10), show="User.Kind=3"),
    # diaphragm: an arc across the middle
    arc(10, 2, 10, 18, 14, 10, show="User.Kind=4"),
    line(on(120), (20, 10), on(240), show="User.Kind=4"),
    # piston (reciprocating): the triangle and a piston with its rod in it (Deutung)
    line(on(120), (20, 10), on(240), show="User.Kind=5"),
    piston(10, 13.5, show="User.Kind=5"),
    # rotary lobe: two meshing two-lobe rotors (Roots), one upright, one lying
    lobe(6.4, 10, 2.0, 2.4, True, show="User.Kind=6"),
    lobe(13.8, 10, 2.0, 2.4, False, show="User.Kind=6"),
    # metering: the triangle and the arrow of adjustability across the symbol (ISO 10628: variable)
    line(on(120), (20, 10), on(240), show="User.Kind=7"),
    arrow((2.5, 2.5), (17.5, 17.5), show="User.Kind=7"),
]
add(Sym(
    "Pump", "pump", 20, 20,
    T("Pumpe", "Pump", "Bomba", "Pompa", "Pompe"),
    T("Pumpe nach ISO 10628: ein Kreis, Saugstutzen links, Druckstutzen rechts; Bauart (Kreisel-, Verdränger-, Zahnrad-, Schrauben-, Membran-, Kolben-, Drehkolben-, Dosierpumpe) im Kontextmenü.",
      "Pump to ISO 10628: a circle, suction left, discharge right; kind (centrifugal, positive displacement, gear, screw, diaphragm, piston, rotary lobe, metering) in the context menu.",
      "Bomba según ISO 10628: un círculo, aspiración a la izquierda, impulsión a la derecha; tipo en el menú contextual.",
      "Pompa secondo ISO 10628: un cerchio, aspirazione a sinistra, mandata a destra; tipo nel menu contestuale.",
      "Pompe selon l'ISO 10628 : un cercle, aspiration à gauche, refoulement à droite ; type dans le menu contextuel."),
    T("Pumpe, Kreiselpumpe, Verdrängerpumpe, Zahnradpumpe, Kolbenpumpe, Drehkolbenpumpe, Dosierpumpe, ISO 10628",
      "pump, centrifugal pump, positive displacement pump, gear pump, piston pump, rotary lobe pump, metering pump, ISO 10628",
      "bomba, bomba centrífuga, bomba volumétrica, bomba de engranajes, bomba de pistón, bomba de lóbulos, bomba dosificadora, ISO 10628",
      "pompa, pompa centrifuga, pompa volumetrica, pompa a ingranaggi, pompa a pistone, pompa a lobi, pompa dosatrice, ISO 10628",
      "pompe, pompe centrifuge, pompe volumétrique, pompe à engrenages, pompe à piston, pompe à lobes, pompe doseuse, ISO 10628"),
    INOUT, pump_draw, text="bottom", choices=[KIND],
    comment="Pumpe (ISO 10628-2): Kreis Ø 20 mm; Kreiselpumpe mit dem Dreieck zur Druckseite, die übrigen Bauarten\n"
            "nach eigener Deutung (Querstrich, zwei Zahnräder, Schraube, Membran, Kolben mit Stange, zwei\n"
            "Drehkolben, Dreieck mit dem Pfeil der Einstellbarkeit).  Visio: Zentrifugalpumpe, Pumpe 1-3 (wählbar),\n"
            "Verdrängerpumpe, Drehkolbenpumpe 1/2, Dosierpumpe, Kolbenpumpe/-verdichter, Hubkolbenpumpe 2\n"
            "(die Inlinepumpe ist ein eigener Master, der sich in die Leitung setzt).",
))

CKIND = Choice(
    "Kind", T("Bauart", "Kind", "Tipo", "Tipo", "Type"),
    T("Verdichter (enger werdend), Turbine (weiter werdend), Kolben- oder Rotationsverdichter",
      "Compressor (narrowing), turbine (widening), piston or rotary compressor",
      "Compresor (se estrecha), turbina (se ensancha), compresor de pistón o rotativo",
      "Compressore (si restringe), turbina (si allarga), compressore a pistone o rotativo",
      "Compresseur (se rétrécit), turbine (s'élargit), compresseur à piston ou rotatif"),
    [T("Verdichter", "Compressor", "Compresor", "Compressore", "Compresseur"),
     T("Turbine", "Turbine", "Turbina", "Turbina", "Turbine"),
     T("Kolbenverdichter", "Piston compressor", "Compresor de pistón", "Compressore a pistone", "Compresseur à piston"),
     T("Rotationsverdichter", "Rotary compressor", "Compresor rotativo", "Compressore rotativo", "Compresseur rotatif")],
    0,
)
add(Sym(
    "Compressor", "compressor", 20, 20,
    T("Verdichter", "Compressor", "Compresor", "Compressore", "Compresseur"),
    T("Verdichter nach ISO 10628: ein Kreis mit zwei Linien, die zur Druckseite enger werden; als Turbine umgekehrt, als Kolben- oder Rotationsverdichter mit Kolben bzw. Rotoren (Kontextmenü).",
      "Compressor to ISO 10628: a circle with two lines narrowing towards the discharge; as a turbine the other way round, as a piston or rotary compressor with a piston or rotors (context menu).",
      "Compresor según ISO 10628: un círculo con dos líneas que se estrechan hacia la impulsión; como turbina al revés, como compresor de pistón o rotativo con pistón o rotores (menú contextual).",
      "Compressore secondo ISO 10628: un cerchio con due linee che si restringono verso la mandata; come turbina al contrario, come compressore a pistone o rotativo con pistone o rotori (menu contestuale).",
      "Compresseur selon l'ISO 10628 : un cercle avec deux lignes qui se resserrent vers le refoulement ; en turbine à l'inverse, en compresseur à piston ou rotatif avec piston ou rotors (menu contextuel)."),
    T("Verdichter, Kompressor, Gebläse, Turbine, Turboverdichter, Kolbenverdichter, Rotationsverdichter, ISO 10628",
      "compressor, blower, turbine, turbocompressor, piston compressor, rotary compressor, Roots blower, ISO 10628",
      "compresor, soplante, turbina, compresor de pistón, compresor rotativo, soplante Roots, ISO 10628",
      "compressore, soffiante, turbina, compressore a pistone, compressore rotativo, soffiante Roots, ISO 10628",
      "compresseur, soufflante, turbine, compresseur à piston, compresseur rotatif, surpresseur Roots, ISO 10628"),
    INOUT,
    [circle(10, 10, 10),
     line(on(145), on(20), show="User.Kind=0"), line(on(215), on(340), show="User.Kind=0"),
     line(on(160), on(35), show="User.Kind=1"), line(on(200), on(325), show="User.Kind=1"),
     # piston compressor: the narrowing lines and a piston with its rod between them (Deutung)
     line(on(145), on(20), show="User.Kind=2"), line(on(215), on(340), show="User.Kind=2"),
     piston(10, 12.8, w=5.0, h=2.3, rod=3.8, show="User.Kind=2"),
     # rotary compressor: the narrowing lines and two rotors between them (Deutung)
     line(on(145), on(20), show="User.Kind=3"), line(on(215), on(340), show="User.Kind=3"),
     circle(7.6, 10, 2.4, kind="line", show="User.Kind=3"), circle(12.4, 10, 2.4, kind="line", show="User.Kind=3")],
    text="bottom", choices=[CKIND],
    comment="Verdichter (ISO 10628-2): Kreis Ø 20 mm mit zwei Linien, die zur Druckseite (rechts) enger werden;\n"
            "Turbine: zur Austrittsseite weiter.  Kolbenverdichter mit Kolben und Stange, Rotationsverdichter mit\n"
            "zwei Rotoren zwischen den Linien (Deutung).  Visio: Verdichter 1-3, Verdichter/Turbine,\n"
            "Rotationsverdichter, Kolbenpumpe/-verdichter.",
))

FKIND = Choice(
    "Kind", T("Bauart", "Kind", "Tipo", "Tipo", "Type"),
    T("Die Bauart des Ventilators", "The kind of fan", "El tipo de ventilador", "Il tipo di ventilatore", "Le type de ventilateur"),
    [T("Ventilator", "Fan", "Ventilador", "Ventilatore", "Ventilateur"),
     T("Radialventilator", "Centrifugal fan", "Ventilador centrífugo", "Ventilatore centrifugo", "Ventilateur centrifuge"),
     T("Axialventilator", "Axial fan", "Ventilador axial", "Ventilatore assiale", "Ventilateur axial")],
    0,
)
add(Sym(
    "Fan", "fan", 20, 20,
    T("Ventilator", "Fan", "Ventilador", "Ventilatore", "Ventilateur"),
    T("Ventilator nach ISO 10628: ein Kreis mit dem Flügelrad; Eintritt links, Austritt rechts; Radial- oder Axialventilator im Kontextmenü.",
      "Fan to ISO 10628: a circle with the impeller; inlet left, outlet right; centrifugal or axial fan in the context menu.",
      "Ventilador según ISO 10628: un círculo con el rodete; entrada a la izquierda, salida a la derecha; centrífugo o axial en el menú contextual.",
      "Ventilatore secondo ISO 10628: un cerchio con la girante; ingresso a sinistra, uscita a destra; centrifugo o assiale nel menu contestuale.",
      "Ventilateur selon l'ISO 10628 : un cercle avec la roue ; entrée à gauche, sortie à droite ; centrifuge ou axial dans le menu contextuel."),
    T("Ventilator, Lüfter, Gebläse, Axiallüfter, Radiallüfter, Fliehkraftlüfter, Radialventilator, ISO 10628",
      "fan, blower, axial fan, centrifugal fan, radial fan, ISO 10628",
      "ventilador, soplante, ventilador axial, ventilador centrífugo, ventilador radial, ISO 10628",
      "ventilatore, soffiante, ventilatore assiale, ventilatore centrifugo, ventilatore radiale, ISO 10628",
      "ventilateur, soufflante, ventilateur axial, ventilateur centrifuge, ventilateur radial, ISO 10628"),
    INOUT,
    [circle(10, 10, 10), ink((10, 10), (6, 16), (14, 16), show="User.Kind=0"), ink((10, 10), (6, 4), (14, 4), show="User.Kind=0"),
     # centrifugal: the impeller with its hub and backward curved blades, seen along the axis (Deutung)
     circle(10, 10, 2.2, kind="line", show="User.Kind=1"),
     [arc(*on(a, 2.2), *on(a + 55, 7.2), *on(a + 22, 5.2), show="User.Kind=1") for a in range(0, 360, 45)],
     # axial: the propeller seen from the side, the hub on the axis and two blades (Deutung)
     ellipse(10, 14.9, 1.7, 3.6, kind="ink", show="User.Kind=2"), ellipse(10, 5.1, 1.7, 3.6, kind="ink", show="User.Kind=2"),
     line((8, 8.6), (12.6, 8.6), (12.6, 11.4), (8, 11.4), (8, 8.6), show="User.Kind=2")],
    text="bottom", choices=[FKIND],
    comment="Ventilator (ISO 10628-2): Kreis Ø 20 mm mit zwei Flügeln, die sich in der Mitte treffen (Deutung).\n"
            "Radialventilator: Laufrad mit Nabe und rückwärts gekrümmten Schaufeln; Axialventilator: Propeller von\n"
            "der Seite mit Nabe und zwei Flügeln (beides Deutung).  Visio: Ventilator 1/2 (wählbar), Axiallüfter 1/2,\n"
            "Fliehkraftlüfter.",
))

add(Sym(
    "Ejector", "ejector", 30, 10,
    T("Strahlpumpe", "Ejector", "Eyector", "Eiettore", "Éjecteur"),
    T("Strahlpumpe (Ejektor, Injektor) nach ISO 10628: Treibstrom links, Saugstutzen unten, Austritt rechts.",
      "Ejector (injector) to ISO 10628: motive flow left, suction below, outlet right.",
      "Eyector (inyector) según ISO 10628: flujo motriz a la izquierda, aspiración abajo, salida a la derecha.",
      "Eiettore (iniettore) secondo ISO 10628: flusso motore a sinistra, aspirazione in basso, uscita a destra.",
      "Éjecteur (injecteur) selon l'ISO 10628 : fluide moteur à gauche, aspiration en bas, sortie à droite."),
    T("Strahlpumpe, Ejektor, Injektor, Dampfstrahlpumpe, Strahlsauger, ISO 10628",
      "ejector, injector, jet pump, eductor, ISO 10628",
      "eyector, inyector, bomba de chorro, eyector de vapor, ISO 10628",
      "eiettore, iniettore, pompa a getto, eiettore a vapore, ISO 10628",
      "éjecteur, injecteur, pompe à jet, éjecteur à vapeur, ISO 10628"),
    [(0, 5, "L"), (30, 5, "R"), (10, 0, "D")],
    [body((0, 2.5), (10, 4), (15, 4), (30, 1), (30, 9), (15, 6), (10, 6), (0, 7.5)), line((10, 4), (10, 0))],
    text="top",
    comment="Strahlpumpe (ISO 10628-2): Düse und Diffusor als Umriss 30 x 10 mm, Saugstutzen unten bei 10 mm\n"
            "(Deutung).  Visio: Ejektor/Injektor.",
))

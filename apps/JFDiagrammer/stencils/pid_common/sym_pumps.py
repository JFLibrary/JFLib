# sym_pumps.py -- (JD38) the masters of "Geräte – Pumpen und Verdichter" (stencils/pid_pumps, SH-086)
# for make_pid.py, first part (probe sheet): pumps, compressors, fans and ejectors after ISO 10628-2,
# drawn anew.  The circle of a machine is 20 mm across in a 20 x 20 mm box, inlet (suction) left and
# outlet (discharge) right on the middle line, so a pump sits in a straight pipe.

import math

from make_pid import T, Sym, Choice, line, body, circle, path, ink, arc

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


INOUT = [(0, 10, "L"), (20, 10, "R")]

KIND = Choice(
    "Kind", T("Bauart", "Kind", "Tipo", "Tipo", "Type"),
    T("Die Bauart der Pumpe", "The kind of pump", "El tipo de bomba", "Il tipo di pompa", "Le type de pompe"),
    [T("Kreiselpumpe", "Centrifugal pump", "Bomba centrífuga", "Pompa centrifuga", "Pompe centrifuge"),
     T("Verdrängerpumpe", "Positive displacement pump", "Bomba volumétrica", "Pompa volumetrica", "Pompe volumétrique"),
     T("Zahnradpumpe", "Gear pump", "Bomba de engranajes", "Pompa a ingranaggi", "Pompe à engrenages"),
     T("Schraubenpumpe", "Screw pump", "Bomba de tornillo", "Pompa a vite", "Pompe à vis"),
     T("Membranpumpe", "Diaphragm pump", "Bomba de membrana", "Pompa a membrana", "Pompe à membrane")],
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
]
add(Sym(
    "Pump", "pump", 20, 20,
    T("Pumpe", "Pump", "Bomba", "Pompa", "Pompe"),
    T("Pumpe nach ISO 10628: ein Kreis, Saugstutzen links, Druckstutzen rechts; Bauart (Kreisel-, Verdränger-, Zahnrad-, Schrauben-, Membranpumpe) im Kontextmenü.",
      "Pump to ISO 10628: a circle, suction left, discharge right; kind (centrifugal, positive displacement, gear, screw, diaphragm) in the context menu.",
      "Bomba según ISO 10628: un círculo, aspiración a la izquierda, impulsión a la derecha; tipo en el menú contextual.",
      "Pompa secondo ISO 10628: un cerchio, aspirazione a sinistra, mandata a destra; tipo nel menu contestuale.",
      "Pompe selon l'ISO 10628 : un cercle, aspiration à gauche, refoulement à droite ; type dans le menu contextuel."),
    T("Pumpe, Kreiselpumpe, Verdrängerpumpe, Zahnradpumpe, Schraubenpumpe, Membranpumpe, Fördern, ISO 10628",
      "pump, centrifugal pump, positive displacement, gear pump, screw pump, diaphragm pump, ISO 10628",
      "bomba, bomba centrífuga, volumétrica, engranajes, tornillo, membrana, ISO 10628",
      "pompa, pompa centrifuga, volumetrica, ingranaggi, vite, membrana, ISO 10628",
      "pompe, pompe centrifuge, volumétrique, engrenages, vis, membrane, ISO 10628"),
    INOUT, pump_draw, text="bottom", choices=[KIND],
    comment="Pumpe (ISO 10628-2): Kreis Ø 20 mm; Kreiselpumpe mit dem Dreieck zur Druckseite, die übrigen Bauarten\n"
            "nach eigener Deutung (Querstrich, zwei Zahnräder, Schraube, Membran).  Visio: Zentrifugalpumpe,\n"
            "Inlinepumpe, Pumpe 1-3 (wählbar), Verdrängerpumpe, Drehkolbenpumpe, Dosierpumpe.",
))

CKIND = Choice(
    "Kind", T("Bauart", "Kind", "Tipo", "Tipo", "Type"),
    T("Verdichter (enger werdend) oder Turbine (weiter werdend)", "Compressor (narrowing) or turbine (widening)",
      "Compresor (se estrecha) o turbina (se ensancha)", "Compressore (si restringe) o turbina (si allarga)",
      "Compresseur (se rétrécit) ou turbine (s'élargit)"),
    [T("Verdichter", "Compressor", "Compresor", "Compressore", "Compresseur"),
     T("Turbine", "Turbine", "Turbina", "Turbina", "Turbine")],
    0,
)
add(Sym(
    "Compressor", "compressor", 20, 20,
    T("Verdichter", "Compressor", "Compresor", "Compressore", "Compresseur"),
    T("Verdichter nach ISO 10628: ein Kreis mit zwei Linien, die zur Druckseite enger werden; als Turbine umgekehrt (Kontextmenü).",
      "Compressor to ISO 10628: a circle with two lines narrowing towards the discharge; as a turbine the other way round (context menu).",
      "Compresor según ISO 10628: un círculo con dos líneas que se estrechan hacia la impulsión; como turbina al revés (menú contextual).",
      "Compressore secondo ISO 10628: un cerchio con due linee che si restringono verso la mandata; come turbina al contrario (menu contestuale).",
      "Compresseur selon l'ISO 10628 : un cercle avec deux lignes qui se resserrent vers le refoulement ; en turbine à l'inverse (menu contextuel)."),
    T("Verdichter, Kompressor, Gebläse, Turbine, Turboverdichter, ISO 10628",
      "compressor, blower, turbine, turbocompressor, ISO 10628",
      "compresor, soplante, turbina, ISO 10628", "compressore, soffiante, turbina, ISO 10628",
      "compresseur, soufflante, turbine, ISO 10628"),
    INOUT,
    [circle(10, 10, 10),
     line(on(145), on(20), show="User.Kind=0"), line(on(215), on(340), show="User.Kind=0"),
     line(on(160), on(35), show="User.Kind=1"), line(on(200), on(325), show="User.Kind=1")],
    text="bottom", choices=[CKIND],
    comment="Verdichter (ISO 10628-2): Kreis Ø 20 mm mit zwei Linien, die zur Druckseite (rechts) enger werden;\n"
            "Turbine: zur Austrittsseite weiter.  Visio: Verdichter 1-3, Verdichter/Turbine, Rotationsverdichter.",
))

add(Sym(
    "Fan", "fan", 20, 20,
    T("Ventilator", "Fan", "Ventilador", "Ventilatore", "Ventilateur"),
    T("Ventilator nach ISO 10628: ein Kreis mit dem Flügelrad; Eintritt links, Austritt rechts.",
      "Fan to ISO 10628: a circle with the impeller; inlet left, outlet right.",
      "Ventilador según ISO 10628: un círculo con el rodete; entrada a la izquierda, salida a la derecha.",
      "Ventilatore secondo ISO 10628: un cerchio con la girante; ingresso a sinistra, uscita a destra.",
      "Ventilateur selon l'ISO 10628 : un cercle avec la roue ; entrée à gauche, sortie à droite."),
    T("Ventilator, Lüfter, Gebläse, Axiallüfter, Radiallüfter, ISO 10628",
      "fan, blower, axial fan, centrifugal fan, ISO 10628",
      "ventilador, soplante, ventilador axial, ventilador centrífugo, ISO 10628",
      "ventilatore, soffiante, ventilatore assiale, ventilatore centrifugo, ISO 10628",
      "ventilateur, soufflante, ventilateur axial, ventilateur centrifuge, ISO 10628"),
    INOUT,
    [circle(10, 10, 10), ink((10, 10), (6, 16), (14, 16)), ink((10, 10), (6, 4), (14, 4))],
    text="bottom",
    comment="Ventilator (ISO 10628-2): Kreis Ø 20 mm mit zwei Flügeln, die sich in der Mitte treffen (Deutung).\n"
            "Visio: Ventilator 1/2 (wählbar), Axiallüfter, Fliehkraftlüfter.",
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
      "eyector, inyector, bomba de chorro, ISO 10628", "eiettore, iniettore, pompa a getto, ISO 10628",
      "éjecteur, injecteur, pompe à jet, ISO 10628"),
    [(0, 5, "L"), (30, 5, "R"), (10, 0, "D")],
    [body((0, 2.5), (10, 4), (15, 4), (30, 1), (30, 9), (15, 6), (10, 6), (0, 7.5)), line((10, 4), (10, 0))],
    text="top",
    comment="Strahlpumpe (ISO 10628-2): Düse und Diffusor als Umriss 30 x 10 mm, Saugstutzen unten bei 10 mm\n"
            "(Deutung).  Visio: Ejektor/Injektor.",
))

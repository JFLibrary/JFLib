# sym_pumps2.py -- (JD38) the masters of "Geräte – Pumpen und Verdichter" (stencils/pid_pumps, SH-086)
# for make_pid.py, second part (drawing wave): the in-line pump, the turbine with its motor, the spray
# nozzle and the fan wheel after ISO 10628-2, drawn anew.  Same look as the first part: the machine's
# circle 20 mm across, suction left and discharge right on the middle line.

import math

from make_pid import T, Sym, Choice, line, body, circle, path, ink, letters, dashed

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


# ---------------------------------------------------------------- in-line pump
add(Sym(
    "Inline pump", "inline_pump", 30, 20,
    T("Inlinepumpe", "In-line pump", "Bomba en línea", "Pompa in linea", "Pompe en ligne"),
    T("Inlinepumpe (Rohreinbaupumpe) nach ISO 10628: Kreiselpumpe mit Saug- und Druckstutzen auf einer Achse; auf eine Leitung gezogen setzt sie sich hinein.",
      "In-line pump to ISO 10628: a centrifugal pump with suction and discharge on one axis; dragged onto a pipe it sits in it.",
      "Bomba en línea según ISO 10628: bomba centrífuga con aspiración e impulsión en un mismo eje; arrastrada sobre una tubería se inserta en ella.",
      "Pompa in linea secondo ISO 10628: pompa centrifuga con aspirazione e mandata sullo stesso asse; trascinata su una tubazione vi si inserisce.",
      "Pompe en ligne selon l'ISO 10628 : pompe centrifuge avec aspiration et refoulement sur un même axe ; glissée sur une tuyauterie, elle s'y insère."),
    T("Inlinepumpe, Rohreinbaupumpe, Kreiselpumpe, Umwälzpumpe, Pumpe in der Leitung, ISO 10628",
      "in-line pump, pipeline pump, centrifugal pump, circulator, circulating pump, ISO 10628",
      "bomba en línea, bomba centrífuga, bomba de circulación, circulador, ISO 10628",
      "pompa in linea, pompa centrifuga, pompa di circolazione, circolatore, ISO 10628",
      "pompe en ligne, pompe in-line, pompe centrifuge, circulateur, pompe de circulation, ISO 10628"),
    [(0, 10, "L"), (30, 10, "R")],
    [circle(15, 10, 10), line((0, 10), (5, 10)), line((25, 10), (30, 10)),
     line(on(120, c=(15, 10)), (25, 10), on(240, c=(15, 10)))],
    text="bottom", kind="inline",
    comment="Inlinepumpe (ISO 10628-2, Kreiselpumpe): Kreis Ø 20 mm mit dem Dreieck zur Druckseite wie die Pumpe,\n"
            "dazu je 5 mm Rohrstutzen links und rechts auf der Achse (Kasten 30 x 20 mm).  Setzt sich in die Leitung,\n"
            "auf die sie fällt (inline); Punkt 1 Saugseite, Punkt 2 Druckseite.  Visio: Inlinepumpe.",
))

# ---------------------------------------------------------------- turbine with motor
add(Sym(
    "Motor turbine", "motor_turbine", 20, 30,
    T("Turbine mit Motor", "Motor-driven turbine", "Turbina con motor", "Turbina con motore", "Turbine avec moteur"),
    T("Turbomaschine mit Motor nach ISO 10628: der Kreis der Turbine mit den weiter werdenden Linien, darüber der Motor auf der Welle; Eintritt links, Austritt rechts.",
      "Turbomachine with motor to ISO 10628: the turbine's circle with the widening lines, the motor on the shaft above; inlet left, outlet right.",
      "Turbomáquina con motor según ISO 10628: el círculo de la turbina con las líneas que se ensanchan y el motor sobre el eje; entrada a la izquierda, salida a la derecha.",
      "Turbomacchina con motore secondo ISO 10628: il cerchio della turbina con le linee che si allargano e il motore sull'albero; ingresso a sinistra, uscita a destra.",
      "Turbomachine avec moteur selon l'ISO 10628 : le cercle de la turbine avec les lignes qui s'élargissent et le moteur sur l'arbre ; entrée à gauche, sortie à droite."),
    T("Turbine, Motorturbine, Motor, Antrieb, Turbosatz, Welle, ISO 10628",
      "turbine, motor-driven turbine, motor, drive, turbo set, shaft, ISO 10628",
      "turbina, turbina con motor, motor, accionamiento, árbol, ISO 10628",
      "turbina, turbina con motore, motore, azionamento, albero, ISO 10628",
      "turbine, turbine avec moteur, moteur, entraînement, arbre, ISO 10628"),
    [(0, 10, "L"), (20, 10, "R")],
    [circle(10, 10, 10), line(on(160), on(35)), line(on(200), on(325)),
     line((10, 20), (10, 22)), circle(10, 26, 4), letters("M", 10, 24.9, 2.2)],
    text=(28, 26),
    comment="Turbine mit Motor (ISO 10628-2): der Turbinenkreis Ø 20 mm wie beim Verdichter (Bauart Turbine), darüber\n"
            "auf der Welle der Motor Ø 8 mm mit M wie beim Rührwerk (Kasten 20 x 30 mm).  Deutung von Visios\n"
            "„Motorturbine“ (Turbine mit Antrieb).  Die Beschriftung rechts neben dem Motor, über der Austrittsleitung.\n"
            "Visio: Motorturbine.",
))

# ---------------------------------------------------------------- spray nozzle
add(Sym(
    "Spray nozzle", "spray_nozzle", 10, 10,
    T("Sprühdüse", "Spray nozzle", "Boquilla pulverizadora", "Ugello spruzzatore", "Buse de pulvérisation"),
    T("Sprühdüse (Zerstäuber) nach ISO 10628: die Düse mit dem Sprühkegel; der Zulauf klebt oben, in einen Behälter oder Turm setzen.",
      "Spray nozzle (atomizer) to ISO 10628: the nozzle with its spray cone; the feed glues at the top; put it into a vessel or tower.",
      "Boquilla pulverizadora (atomizador) según ISO 10628: la boquilla con el cono de pulverización; la alimentación se pega arriba; colóquela en un recipiente o torre.",
      "Ugello spruzzatore (atomizzatore) secondo ISO 10628: l'ugello con il cono di spruzzo; l'alimentazione si incolla in alto; mettetelo in un recipiente o in una torre.",
      "Buse de pulvérisation (atomiseur) selon l'ISO 10628 : la buse avec son cône de pulvérisation ; l'alimentation se colle en haut ; placez-la dans un réservoir ou une tour."),
    T("Sprühdüse, Zerstäuber, Düse, Sprühkegel, Berieselung, ISO 10628",
      "spray nozzle, atomizer, sprayer, nozzle, spray cone, ISO 10628",
      "boquilla pulverizadora, atomizador, pulverizador, boquilla, ISO 10628",
      "ugello spruzzatore, atomizzatore, nebulizzatore, ugello, ISO 10628",
      "buse de pulvérisation, atomiseur, pulvérisateur, buse, ISO 10628"),
    [(5, 10, "U")],
    [line((5, 10), (5, 7.5)), ink((3.2, 7.5), (6.8, 7.5), (5, 5)),
     dashed((4.4, 4.2), (1, 0.3), dash=1.0, gap=0.8), dashed((5, 4.1), (5, 0.3), dash=1.0, gap=0.8),
     dashed((5.6, 4.2), (9, 0.3), dash=1.0, gap=0.8)],
    text="right", objtype=0,
    comment="Sprühdüse (ISO 10628-2): Zulauf von oben, die Düse als volles Dreieck, der Sprühkegel als drei\n"
            "gestrichelte Strahlen (Kasten 10 x 10 mm, Deutung der Strahlen).  Ein Verbindungspunkt oben für den Zulauf;\n"
            "wie das Rührwerk ohne ObjType, sie liegt in einem Behälter oder Turm.  Visio: Zerstäuber.",
))

# ---------------------------------------------------------------- fan wheel


def blade(deg, r0, r1, lead, trail, show=None):
    """one blade of a fan wheel seen along the axis: from the hub (r0) to the tip (r1), bulging by
    `lead` mm on the leading and `trail` mm on the trailing side"""
    a = math.radians(deg)
    ux, uy = math.cos(a), math.sin(a)
    nx, ny = -uy, ux
    rm = (r0 + r1) / 2
    base = (round(10 + ux * r0, 4), round(10 + uy * r0, 4))
    tip = (round(10 + ux * r1, 4), round(10 + uy * r1, 4))
    m1 = (round(10 + ux * rm + nx * lead, 4), round(10 + uy * rm + ny * lead, 4))
    m2 = (round(10 + ux * rm - nx * trail, 4), round(10 + uy * rm - ny * trail, 4))
    return path([("M",) + base, ("A",) + tip + m1, ("A",) + base + m2], kind="ink", show=show)


BLADES = Choice(
    "Blades", T("Flügel", "Blades", "Aspas", "Pale", "Pales"),
    T("Die Zahl der Flügel", "The number of blades", "El número de aspas", "Il numero di pale", "Le nombre de pales"),
    [T("2 Flügel", "2 blades", "2 aspas", "2 pale", "2 pales"),
     T("3 Flügel", "3 blades", "3 aspas", "3 pale", "3 pales")],
    1,
)
add(Sym(
    "Fan wheel", "fan_wheel", 20, 20,
    T("Lüfterrad", "Fan wheel", "Rodete de ventilador", "Girante del ventilatore", "Roue de ventilateur"),
    T("Lüfterrad (Flügelrad eines Ventilators) nach ISO 10628, in Achsrichtung gesehen; zwei oder drei Flügel; in einen Kühlturm, Luftkühler oder Kanal setzen.",
      "Fan wheel (the impeller of a fan) to ISO 10628, seen along the axis; two or three blades; put it into a cooling tower, air cooler or duct.",
      "Rodete de ventilador según ISO 10628, visto en la dirección del eje; dos o tres aspas; colóquelo en una torre de refrigeración, un aerorrefrigerante o un conducto.",
      "Girante del ventilatore secondo ISO 10628, vista lungo l'asse; due o tre pale; mettetela in una torre di raffreddamento, un aerorefrigerante o un condotto.",
      "Roue de ventilateur selon l'ISO 10628, vue dans l'axe ; deux ou trois pales ; placez-la dans une tour de refroidissement, un aéroréfrigérant ou une gaine."),
    T("Lüfterrad, Gebläseflügel, Flügelrad, Propeller, Ventilator, Kühlturm, ISO 10628",
      "fan wheel, blower blade, impeller, propeller, fan, cooling tower, ISO 10628",
      "rodete de ventilador, aspa, hélice, ventilador, torre de refrigeración, ISO 10628",
      "girante del ventilatore, pala, elica, ventilatore, torre di raffreddamento, ISO 10628",
      "roue de ventilateur, pale, hélice, ventilateur, tour de refroidissement, ISO 10628"),
    [],
    [circle(10, 10, 2.4),
     [blade(a, 2.4, 9.6, 2.6, 1.2, show="User.Blades=0") for a in (30, 210)],
     [blade(a, 2.4, 9.6, 2.6, 1.2, show="User.Blades=1") for a in (90, 210, 330)]],
    text="right", choices=[BLADES], objtype=0,
    comment="Lüfterrad (ISO 10628-2, Ventilator in Achsrichtung gesehen; Deutung): Nabe Ø 4,8 mm, Flügel als volle\n"
            "Blätter bis Ø 19,2 mm, die Vorderkante stärker gewölbt; zwei oder drei Flügel im Kontextmenü (Kasten\n"
            "20 x 20 mm).  Ohne Verbindungspunkte und ObjType: es liegt in einem Kühlturm, Luftkühler oder Kanal.\n"
            "Visio: Gebläseflügel, 3 Gebläseflügel.",
))

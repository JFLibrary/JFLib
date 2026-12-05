# sym_equipment.py -- (JD38) the masters of "Geräte – Maschinen und Fördertechnik" (stencils/pid_equipment,
# SH-092, Visio's "Zubehör – Allgemein", a mistranslation of "Equipment – General") for make_pid.py,
# first part (probe sheet): mixers, separators, centrifuges, conveyors and motors after ISO 10628-2,
# drawn anew.

from make_pid import T, Sym, Choice, line, body, circle, rect, ink, letters, zigzag

SYMBOLS = []
CAT = "Process;Equipment;Machine"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


IMP = Choice(
    "Impeller", T("Rührorgan", "Impeller", "Rodete", "Girante", "Mobile"),
    T("Die Form des Rührorgans", "The form of the impeller", "La forma del rodete", "La forma della girante", "La forme du mobile"),
    [T("Blattrührer", "Paddle", "Paletas", "Pale", "Pales"),
     T("Propellerrührer", "Propeller", "Hélice", "Elica", "Hélice"),
     T("Ankerrührer", "Anchor", "Ancla", "Ancora", "Ancre")],
    0,
)
add(Sym(
    "Agitator", "agitator", 20, 30,
    T("Rührwerk", "Agitator", "Agitador", "Agitatore", "Agitateur"),
    T("Rührwerk mit Motor nach ISO 10628: Motor, Welle und Rührorgan (Blatt, Propeller, Anker im Kontextmenü); in einen Behälter setzen.",
      "Agitator with motor to ISO 10628: motor, shaft and impeller (paddle, propeller, anchor in the context menu); put it into a vessel.",
      "Agitador con motor según ISO 10628: motor, eje y rodete (paletas, hélice, ancla en el menú contextual); colóquelo en un recipiente.",
      "Agitatore con motore secondo ISO 10628: motore, albero e girante (pale, elica, ancora nel menu contestuale); mettetelo in un recipiente.",
      "Agitateur avec moteur selon l'ISO 10628 : moteur, arbre et mobile (pales, hélice, ancre dans le menu contextuel) ; placez-le dans une cuve."),
    T("Rührwerk, Rührer, Mischer, Rührorgan, Propeller, Anker, Motor, ISO 10628",
      "agitator, stirrer, mixer, impeller, propeller, anchor, motor, ISO 10628",
      "agitador, mezclador, rodete, hélice, ancla, motor, ISO 10628",
      "agitatore, miscelatore, girante, elica, ancora, motore, ISO 10628",
      "agitateur, mélangeur, mobile, hélice, ancre, moteur, ISO 10628"),
    [],
    [circle(10, 26, 4), letters("M", 10, 24.9, 2.2), line((10, 22), (10, 5)),
     line((3, 5), (17, 5), show="User.Impeller=0"), line((3, 3), (3, 7), show="User.Impeller=0"), line((17, 3), (17, 7), show="User.Impeller=0"),
     ink((10, 5), (4, 7.5), (4, 2.5), show="User.Impeller=1"), ink((10, 5), (16, 7.5), (16, 2.5), show="User.Impeller=1"),
     line((3, 12), (3, 2), (17, 2), (17, 12), show="User.Impeller=2"), line((10, 5), (10, 2), show="User.Impeller=2")],
    text="right", choices=[IMP], objtype=0,
    comment="Rührwerk (ISO 10628-2): Motor (Kreis Ø 8 mm mit M) oben, Welle, Rührorgan unten; Blatt-, Propeller- oder\n"
            "Ankerrührer im Kontextmenü.  Ohne Verbindungspunkte: es liegt im Behälter.  Visio: Flüssigkeitsmischer\n"
            "(Mischer, Versch. Mischer, Bandmischer, Doppelmischer und Kneter deckt der Master Mischer).",
))

add(Sym(
    "Cyclone", "cyclone", 20, 40,
    T("Zyklon", "Cyclone", "Ciclón", "Ciclone", "Cyclone"),
    T("Zyklon (Fliehkraftabscheider) nach ISO 10628: Zylinder mit Kegel; Eintritt seitlich, Gas oben, Feststoff unten.",
      "Cyclone (centrifugal separator) to ISO 10628: cylinder with a cone; inlet at the side, gas at the top, solids at the bottom.",
      "Ciclón (separador centrífugo) según ISO 10628: cilindro con cono; entrada lateral, gas arriba, sólidos abajo.",
      "Ciclone (separatore centrifugo) secondo ISO 10628: cilindro con cono; ingresso laterale, gas in alto, solidi in basso.",
      "Cyclone (séparateur centrifuge) selon l'ISO 10628 : cylindre avec cône ; entrée latérale, gaz en haut, solides en bas."),
    T("Zyklon, Fliehkraftabscheider, Abscheider, Entstauber, ISO 10628",
      "cyclone, centrifugal separator, separator, dust collector, ISO 10628",
      "ciclón, separador centrífugo, separador, colector de polvo, ISO 10628",
      "ciclone, separatore centrifugo, separatore, depolveratore, ISO 10628",
      "cyclone, séparateur centrifuge, séparateur, dépoussiéreur, ISO 10628"),
    [(0, 35, "L"), (10, 40, "U"), (10, 0, "D")],
    [body((0, 40), (0, 25), (8, 3), (12, 3), (20, 25), (20, 40), (13, 40), (13, 33), (7, 33), (7, 40)),
     line((10, 3), (10, 0)), line((7, 40), (13, 40))],
    text=(27, 43),
    comment="Zyklon (ISO 10628-2): Zylinder 20 x 15 mm über einem Kegel, das Tauchrohr oben als Einschnitt.\n"
            "Visio: Zyklon 1/2.",
))

ZKIND = Choice(
    "Kind", T("Bauart", "Kind", "Tipo", "Tipo", "Type"),
    T("Die Bauart der Zentrifuge", "The kind of centrifuge", "El tipo de centrífuga", "Il tipo di centrifuga", "Le type de centrifugeuse"),
    [T("Trommelzentrifuge", "Basket centrifuge", "Centrífuga de cesta", "Centrifuga a cesto", "Centrifugeuse à panier"),
     T("Dekanter", "Decanter centrifuge", "Decantador centrífugo", "Decanter centrifugo", "Décanteur centrifuge")],
    0,
)
add(Sym(
    "Centrifuge", "centrifuge", 30, 20,
    T("Zentrifuge", "Centrifuge", "Centrífuga", "Centrifuga", "Centrifugeuse"),
    T("Zentrifuge nach ISO 10628: die Trommel um die senkrechte Achse (oder der liegende Dekanter, Kontextmenü); Zulauf oben, Abläufe an den Seiten.",
      "Centrifuge to ISO 10628: the drum round the upright axis (or the horizontal decanter, context menu); feed at the top, outlets at the sides.",
      "Centrífuga según ISO 10628: el tambor alrededor del eje vertical (o el decantador horizontal, menú contextual); alimentación arriba, salidas a los lados.",
      "Centrifuga secondo ISO 10628: il tamburo attorno all'asse verticale (o il decanter orizzontale, menu contestuale); alimentazione in alto, uscite ai lati.",
      "Centrifugeuse selon l'ISO 10628 : le tambour autour de l'axe vertical (ou le décanteur horizontal, menu contextuel) ; alimentation en haut, sorties sur les côtés."),
    T("Zentrifuge, Schleuder, Separator, Dekanter, Trommel, Schälzentrifuge, ISO 10628",
      "centrifuge, separator, decanter, drum, basket centrifuge, ISO 10628",
      "centrífuga, separador, decantador, tambor, ISO 10628", "centrifuga, separatore, decanter, tamburo, ISO 10628",
      "centrifugeuse, séparateur, décanteur, tambour, ISO 10628"),
    [(15, 20, "U"), (0, 5, "L"), (30, 5, "R")],
    [body((0, 0), (30, 0), (30, 15), (0, 15)),
     line((5, 3), (25, 3), (22, 12), (8, 12), (5, 3), show="User.Kind=0"), line((15, 15), (15, 20)),
     line((15, 12), (15, 1), show="User.Kind=0"),
     # decanter: the lying bowl, cylinder and cone, with the screw on its axis (Deutung)
     line((3, 3.5), (20, 3.5), (27, 6), (27, 9), (20, 11.5), (3, 11.5), (3, 3.5), show="User.Kind=1"),
     line((1, 7.5), (29, 7.5), show="User.Kind=1"), zigzag(4, 20, 7.5, 4, 3, show="User.Kind=1"),
     line((15, 15), (15, 11.5), show="User.Kind=1")],
    text=(36, 22), choices=[ZKIND],
    comment="Zentrifuge (ISO 10628-2): Gehäuse 30 x 15 mm mit der Trommel als Trapez und der Achse (Deutung).\n"
            "Dekanter im Kontextmenü: liegende Trommel aus Zylinder und Kegel mit der Schnecke (Deutung).\n"
            "Visio: Zentrifuge 1/2.",
))

add(Sym(
    "Belt conveyor", "belt_conveyor", 40, 10,
    T("Bandförderer", "Belt conveyor", "Cinta transportadora", "Nastro trasportatore", "Convoyeur à bande"),
    T("Bandförderer nach ISO 10628: das Band um zwei Trommeln; Aufgabe links, Abwurf rechts.",
      "Belt conveyor to ISO 10628: the belt round two pulleys; loading left, discharge right.",
      "Cinta transportadora según ISO 10628: la cinta alrededor de dos tambores; carga a la izquierda, descarga a la derecha.",
      "Nastro trasportatore secondo ISO 10628: il nastro attorno a due tamburi; carico a sinistra, scarico a destra.",
      "Convoyeur à bande selon l'ISO 10628 : la bande autour de deux tambours ; chargement à gauche, déchargement à droite."),
    T("Bandförderer, Förderband, Band, Fördertechnik, ISO 10628",
      "belt conveyor, conveyor belt, conveyor, belt, ISO 10628",
      "cinta transportadora, transportador de banda, transportador, banda, ISO 10628",
      "nastro trasportatore, trasportatore a nastro, trasportatore, nastro, ISO 10628",
      "convoyeur à bande, bande transporteuse, transporteur, tapis, ISO 10628"),
    [(5, 10, "U"), (40, 5, "R")],
    [circle(5, 5, 4, kind="line"), circle(35, 5, 4, kind="line"), line((5, 9), (35, 9)), line((5, 1), (35, 1)),
     ink((5, 5.8), (5.8, 5), (5, 4.2), (4.2, 5)), ink((35, 5.8), (35.8, 5), (35, 4.2), (34.2, 5))],
    text="bottom",
    comment="Bandförderer (ISO 10628-2): zwei Trommeln Ø 8 mm, das Band als obere und untere Tangente.  Visio: Förderband.",
))

add(Sym(
    "Motor", "motor", 10, 10,
    T("Motor", "Motor", "Motor", "Motore", "Moteur"),
    T("Antriebsmotor nach ISO 10628: ein Kreis mit M; die Welle klebt an der Maschine.",
      "Drive motor to ISO 10628: a circle with M; the shaft glues to the machine.",
      "Motor de accionamiento según ISO 10628: un círculo con M; el eje se pega a la máquina.",
      "Motore di azionamento secondo ISO 10628: un cerchio con M; l'albero si incolla alla macchina.",
      "Moteur d'entraînement selon l'ISO 10628 : un cercle avec M ; l'arbre se colle à la machine."),
    T("Motor, Elektromotor, Antrieb, M, ISO 10628", "motor, electric motor, drive, M, ISO 10628",
      "motor, motor eléctrico, accionamiento, M, ISO 10628", "motore, motore elettrico, azionamento, M, ISO 10628",
      "moteur, moteur électrique, entraînement, M, ISO 10628"),
    [(10, 5, "R"), (0, 5, "L"), (5, 0, "D"), (5, 10, "U")],
    [circle(5, 5, 5), letters("M", 5, 3.6, 2.8)],
    text="top",
    comment="Motor (ISO 10628-2): Kreis Ø 10 mm mit M; vier Verbindungspunkte für die Welle.  Visio: Elektromotor.",
))

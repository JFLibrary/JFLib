#!/usr/bin/env python3
# fu_kitchen.py -- (JD46) household appliances (SH-182 Haushaltsgeräte) and cabinets (SH-207 Schränke) in
# top view, real size; written by make_furnishing.py.  Own drawings in the look of the P2 furniture
# (fu_common.py).
#
# Cabinets: base and tall cabinets show their top (the worktop) and in front a strip of fronts, like
# the P2 cabinets; wall cabinets lie above the plane of the plan and are drawn dashed without a fill
# (DIN 1356-1: parts above the section dashed), their line from the design's connector list (visible
# in designs without shape lines).
# Appliances carry a short label in the language of the drawing (KS, GS ...): in top view a fridge or
# a dishwasher looks like any cabinet.

import math

from fu_common import Piece, fronts
from make_furniture import kw
from plans_common import n, moveto, lineto, earcto

FRONT = 60  # the depth of a strip of fronts (mm), as in the P2 cabinets
R2 = math.sqrt(2.0)
SIZE_DE = "die Größe steht in den Shape-Daten."
SIZE_EN = "the size is in the shape data."
SIZE_ES = "el tamaño está en los datos de la forma."
SIZE_IT = "le dimensioni sono nei dati della forma."
SIZE_FR = "la taille est dans les données de la forme."


def above(m):
    """a wall cabinet: dashed outline from the connector list, no fill"""
    m.line_style, m.fill_style, m.text_style = "Connector", "Normal", "Normal"
    m.cells(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", LinePattern="2")
    return m


def arc(m, p1, c, r, a0, a1):
    """an arc of the circle around c (mm) with radius r (mm) from the angle a0 to a1 (degrees) ending
    in p1 (mm or (mm, joints)): the EllipticalArcTo through the middle point, its axis ratio from the
    box (a circle at the nominal size, an ellipse when stretched)"""
    am = math.radians((a0 + a1) * 0.5)
    mx, my = round(c[0] + r * math.cos(am), 3), round(c[1] + r * math.sin(am), 3)
    ratio = "Width/Height" if m.w == m.h else f"Width*{n(m.h / m.w)}/Height"
    return earcto(m.X(p1[0]), m.Y(p1[1]), m.X(mx), m.Y(my), "0 deg", ratio)


def path(m, start, *steps):
    """a closed outline: from start (mm), each step a point (lineto) or a ready row (arc())"""
    rows = [moveto(*m.P(*start))]
    for s in steps:
        rows.append(s if isinstance(s, str) else lineto(*m.P(*s)))
    rows.append(lineto(*m.P(*start)))
    return rows


def under_counter(m, w, d=600):
    """a cabinet under the worktop: worktop behind, a strip of one front"""
    m.box(0, (FRONT, .5), w, d, comment="Arbeitsplatte")
    m.box(0, 0, w, (FRONT, -.5), comment="Front")
    return m


# ------------------------------------------------------------------------------- SH-207 cabinets

def base_cabinet(k):
    w = 600 if k == 1 else 800
    m = Piece(f"base_cabinet_{k}", f"Base cabinet {k}",
              kw(f"Unterschrank {k}", f"Base cabinet {k}", f"Mueble bajo {k}", f"Base {k}", f"Meuble bas {k}"),
              kw(f"Küchenunterschrank mit {'einer Tür' if k == 1 else 'zwei Türen'} in Draufsicht, maßstäblich: Arbeitsplatte und Fronten; die Größe steht in den Shape-Daten.",
                 f"Kitchen base cabinet with {'one door' if k == 1 else 'two doors'} in top view, to scale: worktop and fronts; the size is in the shape data.",
                 f"Mueble bajo de cocina con {'una puerta' if k == 1 else 'dos puertas'} en planta, a escala: encimera y frentes; el tamaño está en los datos de la forma.",
                 f"Base da cucina con {'un’anta' if k == 1 else 'due ante'} in pianta, in scala: piano di lavoro e frontali; le dimensioni sono nei dati della forma.",
                 f"Meuble bas de cuisine à {'une porte' if k == 1 else 'deux portes'} vu de dessus, à l'échelle : plan de travail et façades ; la taille est dans les données de la forme."),
              kw("Unterschrank, Küchenschrank, Küche, Arbeitsplatte, Schrank", "base cabinet, kitchen cabinet, kitchen, worktop, cabinet",
                 "mueble bajo, armario de cocina, cocina, encimera", "base, mobile da cucina, cucina, piano di lavoro",
                 "meuble bas, élément de cuisine, cuisine, plan de travail"),
              f"Unterschrank {k} (SH-207): Arbeitsplatte, vorn {'eine Tür' if k == 1 else 'zwei Türen'} (je eine Fuge).", w, 600)
    m.box(0, (FRONT, .5), w, 600, comment="Arbeitsplatte")
    fronts(m, 0, w, 0, (FRONT, -.5), k, comment="Fronten")
    return m


def l_base_cabinet():
    m = Piece("l_base_cabinet", "L-shaped base cabinet",
              kw("L-förmiger Unterschrank", "L-shaped base cabinet", "Mueble bajo en L", "Base a L", "Meuble bas en L"),
              kw("L-förmiger Unterschrank für die Ecke (100 x 100 cm, 60 cm tief) in Draufsicht, maßstäblich: Arbeitsplatte, Fronten an der Innenecke.",
                 "L-shaped corner base cabinet (100 x 100 cm, 60 cm deep) in top view, to scale: worktop, fronts at the inner corner.",
                 "Mueble bajo de esquina en L (100 x 100 cm, 60 cm de fondo) en planta, a escala: encimera, frentes en la esquina interior.",
                 "Base angolare a L (100 x 100 cm, profonda 60 cm) in pianta, in scala: piano di lavoro, frontali all'angolo interno.",
                 "Meuble bas d'angle en L (100 x 100 cm, 60 cm de profondeur) vu de dessus, à l'échelle : plan de travail, façades à l'angle intérieur."),
              kw("L-förmiger Unterschrank, L-Unterschrank, Eckschrank, Küche, Ecke, Schrank", "L-shaped base cabinet, corner cabinet, kitchen, corner, cabinet",
                 "mueble bajo en L, mueble de esquina, rincón, cocina", "base a L, base angolare, angolo, cucina", "meuble bas en L, meuble d'angle, angle, cuisine"),
              "L-förmiger Unterschrank (SH-207): Wände oben und links, die Arbeitsplatte als L, die Fronten an den beiden Innenkanten\n"
              "(die linke reicht bis in die Ecke), je eine Fuge.", 1000, 1000)
    f = FRONT
    m.area(m.poly([(0, 0), ((600 - f, -.5), 0), ((600 - f, -.5), (400 + f, .5)), (1000, (400 + f, .5)), (1000, 1000), (0, 1000)]),
           comment="Arbeitsplatte")
    m.box((600 - f, .5), 0, 600, (400 + f, -.5), comment="Fronten")
    m.box((600, .5), 400, 1000, (400 + f, -.5))
    return m


def wall_cabinet(k):
    w = 400 if k == 1 else 800
    m = above(Piece(f"wall_cabinet_{k}", f"Wall cabinet {k}",
                    kw(f"Wandschrank {k}", f"Wall cabinet {k}", f"Mueble alto {k}", f"Pensile {k}", f"Meuble haut {k}"),
                    kw(f"Küchenoberschrank mit {'einer Tür' if k == 1 else 'zwei Türen'} in Draufsicht, maßstäblich, gestrichelt (über der Schnittebene).",
                       f"Kitchen wall cabinet with {'one door' if k == 1 else 'two doors'} in top view, to scale, dashed (above the section plane).",
                       f"Mueble alto de cocina con {'una puerta' if k == 1 else 'dos puertas'} en planta, a escala, discontinuo (sobre el plano de corte).",
                       f"Pensile da cucina con {'un’anta' if k == 1 else 'due ante'} in pianta, in scala, tratteggiato (sopra il piano di sezione).",
                       f"Meuble haut de cuisine à {'une porte' if k == 1 else 'deux portes'} vu de dessus, à l'échelle, en tirets (au-dessus du plan de coupe)."),
                    kw("Wandschrank, Oberschrank, Hängeschrank, Küche, Schrank", "wall cabinet, upper cabinet, wall unit, kitchen, cabinet",
                       "mueble alto, armario colgante, cocina", "pensile, mobile pensile, cucina", "meuble haut, élément haut, cuisine"),
                    f"Wandschrank {k} (SH-207): Umriss gestrichelt ohne Füllung, vorn die Türfuge{'n' if k == 2 else ''} als Linie.",
                    w, 350))
    rows = m.rect(0, 0, w, 350) + m.lines([[(0, FRONT), (w, FRONT)]] + ([[(w / 2, 0), (w / 2, FRONT)]] if k == 2 else []))
    m.area(rows, comment="Umriss und Fronten", nofill=True)
    return m


def locker():
    m = Piece("locker", "Locker", kw("Schließfach", "Locker", "Taquilla", "Armadietto", "Casier"),
              kw("Spind mit einer Tür in Draufsicht, maßstäblich: Deckel mit Lüftungsschlitzen, vorn die Tür.",
                 "Locker with one door in top view, to scale: top with vents, the door in front.",
                 "Taquilla de una puerta en planta, a escala: tapa con ranuras, delante la puerta.",
                 "Armadietto a un'anta in pianta, in scala: coperchio con feritoie, davanti l'anta.",
                 "Casier à une porte vu de dessus, à l'échelle : dessus avec aérations, devant la porte."),
              kw("Schließfach, Spind, Garderobenschrank, Umkleide, Schrank", "locker, cabinet, changing room, storage",
                 "taquilla, vestuario, armario", "armadietto, spogliatoio, armadio", "casier, vestiaire, armoire"),
              "Schließfach (SH-207, Spind): Deckel mit drei Lüftungsschlitzen (Löcher), vorn die Tür, eine Fuge.", 300, 500)
    slots = []
    for i in range(3):
        slots += m.rect(90, 200 + 80 * i, 210, 230 + 80 * i)
    m.area(m.rect(0, (FRONT, .5), 300, 500) + slots, comment="Deckel mit Lüftungsschlitzen")
    m.box(0, 0, 300, (FRONT, -.5), comment="Tür")
    return m


def base_end_shelf():
    m = Piece("base_end_shelf", "Base end shelf",
              kw("Seitenregal für Unterschrank", "Base end shelf", "Estante terminal bajo", "Terminale a giorno base",
                 "Étagère d'extrémité basse"),
              kw(f"Offenes Endregal am Ende einer Unterschrankzeile in Draufsicht, maßstäblich: Arbeitsplatte, die vordere Außenecke als Viertelkreis; {SIZE_DE}",
                 f"Open end shelf at the end of a run of base cabinets in top view, to scale: worktop, the outer front corner a quarter circle; {SIZE_EN}",
                 f"Estante abierto al final de una fila de muebles bajos en planta, a escala: encimera, la esquina delantera exterior en cuarto de círculo; {SIZE_ES}",
                 f"Terminale a giorno alla fine di una fila di basi in pianta, in scala: piano di lavoro, l'angolo anteriore esterno a quarto di cerchio; {SIZE_IT}",
                 f"Étagère ouverte en bout d'une rangée de meubles bas vue de dessus, à l'échelle : plan de travail, l'angle avant extérieur en quart de cercle ; {SIZE_FR}"),
              kw("Seitenregal, Endregal, Abschlussregal, Viertelkreisregal, Unterschrank, Küche",
                 "base end shelf, end shelf, open shelf, quarter-round shelf, base cabinet, kitchen",
                 "estante terminal, terminal curvo, estante abierto, mueble bajo, cocina",
                 "terminale a giorno, terminale curvo, mensole aperte, base, cucina",
                 "étagère d'extrémité, étagère arrondie, élément ouvert, meuble bas, cuisine"),
              "Seitenregal für Unterschrank (SH-207, Visio: „Seitenregal für US“): offenes Endregal rechts am Ende einer Zeile;\n"
              "die Böden sieht man nicht, also nur die Arbeitsplatte mit der vorderen Außenecke als Viertelkreis (Radius = Breite).", 300, 600)
    m.area(path(m, (0, 0), arc(m, (300, 300), (0, 300), 300, -90, 0), (300, 600), (0, 600)), comment="Arbeitsplatte")
    return m


def corner_base_cabinet():
    m = Piece("corner_base_cabinet", "Corner base cabinet",
              kw("Eckunterschrank", "Corner base cabinet", "Mueble bajo de esquina", "Base angolare", "Meuble bas d'angle"),
              kw(f"Eckunterschrank (90 x 90 cm, Schenkel 60 cm tief) mit schräger Tür an der Innenecke in Draufsicht, maßstäblich; {SIZE_DE}",
                 f"Corner base cabinet (90 x 90 cm, legs 60 cm deep) with an angled door at the inner corner in top view, to scale; {SIZE_EN}",
                 f"Mueble bajo de esquina (90 x 90 cm, lados de 60 cm de fondo) con puerta en chaflán en la esquina interior, en planta, a escala; {SIZE_ES}",
                 f"Base angolare (90 x 90 cm, lati profondi 60 cm) con anta obliqua all'angolo interno, in pianta, in scala; {SIZE_IT}",
                 f"Meuble bas d'angle (90 x 90 cm, côtés de 60 cm de profondeur) avec porte en biais à l'angle intérieur, vu de dessus, à l'échelle ; {SIZE_FR}"),
              kw("Eckunterschrank, Eckschrank, Diagonalschrank, Ecke, Unterschrank, Küche",
                 "corner base cabinet, corner cabinet, diagonal corner, corner, base cabinet, kitchen",
                 "mueble bajo de esquina, rinconero, chaflán, esquina, cocina",
                 "base angolare, mobile ad angolo, anta obliqua, angolo, cucina",
                 "meuble bas d'angle, meuble d'angle, porte biaise, angle, cuisine"),
              "Eckunterschrank (SH-207): Wände oben und links, Fünfeck mit schräger Front (45°) an der Innenecke;\n"
              "Arbeitsplatte, die Tür als Streifen entlang der Schräge (eine Fuge, quer zur Schräge gemessen).", 900, 900)
    c = 600 - FRONT * R2  # the joint's middle line x - y = c
    h = round(R2 / 2, 5)
    m.area(m.poly([(0, 0), ((c, -h), 0), (900, (900 - c, h)), (900, 900), (0, 900)]), comment="Arbeitsplatte")
    m.area(m.poly([((c, h), 0), (600, 0), (900, 300), (900, (900 - c, -h))]), comment="Tür entlang der Schräge")
    return m


def corner_base_blind():
    m = Piece("corner_base_blind", "Blind corner base cabinet",
              kw("Eckunterschrank mit Blende", "Blind corner base cabinet", "Mueble bajo rincón ciego", "Base angolo cieco",
                 "Meuble bas d'angle avec fileur"),
              kw(f"Eckunterschrank, der in die Ecke läuft, in Draufsicht, maßstäblich: Arbeitsplatte, vorn die Blende und die Tür; {SIZE_DE}",
                 f"Blind corner base cabinet running into the corner in top view, to scale: worktop, the filler and the door in front; {SIZE_EN}",
                 f"Mueble bajo de rincón ciego que entra en la esquina, en planta, a escala: encimera, delante la regleta y la puerta; {SIZE_ES}",
                 f"Base ad angolo cieco che entra nell'angolo, in pianta, in scala: piano di lavoro, davanti il compensatore e l'anta; {SIZE_IT}",
                 f"Meuble bas d'angle qui entre dans l'angle, vu de dessus, à l'échelle : plan de travail, devant le fileur et la porte ; {SIZE_FR}"),
              kw("Eckunterschrank, Blende, Passleiste, Eckschrank, Ecke, Unterschrank, Küche",
                 "blind corner base cabinet, blind corner, filler, corner cabinet, corner, kitchen",
                 "rincón ciego, mueble bajo de esquina, regleta, esquina, cocina",
                 "angolo cieco, base angolare, compensatore, angolo, cucina",
                 "meuble d'angle, angle aveugle, fileur, meuble bas, angle, cuisine"),
              "Eckunterschrank mit Blende (SH-207, Visio: „Eckunterschrank Blende“): 100 cm breit, läuft links in die Ecke; dort\n"
              "steht die andere Zeile davor (60 cm), die Arbeitsplatte reicht bis vorn; daneben die Blende als schmaler\n"
              "Frontstreifen (10 cm), rechts die Tür, je eine Fuge.", 1000, 600)
    m.area(m.poly([(0, 0), ((600, -.5), 0), ((600, -.5), (FRONT, .5)), (1000, (FRONT, .5)), (1000, 600), (0, 600)]), comment="Arbeitsplatte")
    m.box((600, .5), 0, (700, -.5), (FRONT, -.5), comment="Blende")
    m.box((700, .5), 0, 1000, (FRONT, -.5), comment="Tür")
    return m


def angled_base_cabinet():
    m = Piece("angled_base_cabinet", "Angled base cabinet",
              kw("Unterschrank schräg", "Angled base cabinet", "Mueble bajo achaflanado", "Base obliqua", "Meuble bas biais"),
              kw(f"Unterschrank mit schräg abgeschnittener vorderer Ecke (Abschluss einer Zeile) in Draufsicht, maßstäblich: Arbeitsplatte, die Tür entlang der Schräge; {SIZE_DE}",
                 f"Base cabinet with an angled front corner (end of a run) in top view, to scale: worktop, the door along the angle; {SIZE_EN}",
                 f"Mueble bajo con la esquina delantera en chaflán (final de una fila) en planta, a escala: encimera, la puerta a lo largo del chaflán; {SIZE_ES}",
                 f"Base con l'angolo anteriore smussato (fine di una fila) in pianta, in scala: piano di lavoro, l'anta lungo lo smusso; {SIZE_IT}",
                 f"Meuble bas à l'angle avant coupé en biais (fin de rangée) vu de dessus, à l'échelle : plan de travail, la porte le long du biais ; {SIZE_FR}"),
              kw("Unterschrank schräg, Schrägschrank, Abschlussschrank, Unterschrank, Küche",
                 "angled base cabinet, angled end cabinet, end cabinet, base cabinet, kitchen",
                 "mueble bajo achaflanado, terminal en chaflán, mueble terminal, mueble bajo, cocina",
                 "base obliqua, terminale obliquo, base terminale, base, cucina",
                 "meuble bas biais, élément biais, meuble de fin, meuble bas, cuisine"),
              "Unterschrank schräg (SH-207): links schließt die Zeile an (60 cm tief), rechts nur 30 cm tief; die vordere\n"
              "rechte Ecke schräg abgeschnitten, Arbeitsplatte und die Tür als Streifen entlang der Schräge\n"
              "(eine Fuge, quer zur Schräge gemessen).", 600, 600)
    k = math.sqrt(5) / 2  # the slope 1:2: a distance across the slant is k times as much in y
    c = FRONT * k
    h = round(k / 2, 5)
    m.area(m.poly([(0, (c, h)), (600, (300 + c, h)), (600, 600), (0, 600)]), comment="Arbeitsplatte")
    m.area(m.poly([(0, 0), (600, 300), (600, (300 + c, -h)), (0, (c, -h))]), comment="Tür entlang der Schräge")
    return m


def island_end_shelf():
    m = Piece("island_end_shelf", "Island end shelf",
              kw("Seitenregal für Insel", "Island end shelf", "Estante terminal de isla", "Terminale a giorno per isola",
                 "Étagère d'extrémité d'îlot"),
              kw(f"Offenes Endregal am Ende einer Kochinsel in Draufsicht, maßstäblich: Arbeitsplatte, beide Außenecken als Viertelkreis; {SIZE_DE}",
                 f"Open end shelf at the end of a kitchen island in top view, to scale: worktop, both outer corners quarter circles; {SIZE_EN}",
                 f"Estante abierto al final de una isla de cocina en planta, a escala: encimera, las dos esquinas exteriores en cuarto de círculo; {SIZE_ES}",
                 f"Terminale a giorno alla fine di un'isola in pianta, in scala: piano di lavoro, i due angoli esterni a quarto di cerchio; {SIZE_IT}",
                 f"Étagère ouverte en bout d'îlot vue de dessus, à l'échelle : plan de travail, les deux angles extérieurs en quart de cercle ; {SIZE_FR}"),
              kw("Seitenregal, Endregal, Kochinsel, Insel, Viertelkreisregal, Küche",
                 "island end shelf, end shelf, kitchen island, island, quarter-round shelf, kitchen",
                 "estante terminal, isla de cocina, isla, terminal curvo, cocina",
                 "terminale a giorno, isola, terminale curvo, mensole aperte, cucina",
                 "étagère d'extrémité, îlot central, îlot, étagère arrondie, cuisine"),
              "Seitenregal für Insel (SH-207): Endregal rechts an einer Kochinsel (90 cm tief); die Böden sieht man nicht,\n"
              "also nur die Arbeitsplatte mit beiden Außenecken als Viertelkreis (Radius = Breite).", 300, 900)
    m.area(path(m, (0, 0), arc(m, (300, 300), (0, 300), 300, -90, 0), (300, 600), arc(m, (0, 900), (0, 600), 300, 0, 90)),
           comment="Arbeitsplatte")
    return m


def island_base_cabinet(k):
    w = 600 if k == 1 else 800
    doors = ("einer Tür", "one door", "una puerta", "un'anta", "une porte") if k == 1 else \
        ("zwei Türen", "two doors", "dos puertas", "due ante", "deux portes")
    m = Piece(f"island_base_cabinet_{k}", f"Island base cabinet {k}",
              kw(f"Inselunterschrank {k}", f"Island base cabinet {k}", f"Mueble bajo de isla {k}", f"Base per isola {k}",
                 f"Meuble bas d'îlot {k}"),
              kw(f"Unterschrank einer Kochinsel mit {doors[0]} in Draufsicht, maßstäblich: Arbeitsplatte mit Überstand nach hinten (Sitzseite), vorn die Fronten; {SIZE_DE}",
                 f"Kitchen island base cabinet with {doors[1]} in top view, to scale: worktop overhanging at the back (seating side), the fronts in front; {SIZE_EN}",
                 f"Mueble bajo de isla con {doors[2]} en planta, a escala: encimera con voladizo detrás (lado de los asientos), delante los frentes; {SIZE_ES}",
                 f"Base per isola con {doors[3]} in pianta, in scala: piano di lavoro sporgente sul retro (lato sedute), davanti i frontali; {SIZE_IT}",
                 f"Meuble bas d'îlot à {doors[4]} vu de dessus, à l'échelle : plan de travail en débord à l'arrière (côté assises), devant les façades ; {SIZE_FR}"),
              kw("Inselunterschrank, Kochinsel, Insel, Unterschrank, Theke, Küche",
                 "island base cabinet, kitchen island, island, base cabinet, breakfast bar, kitchen",
                 "mueble bajo de isla, isla de cocina, isla, barra, cocina",
                 "base per isola, isola, penisola, bancone, cucina",
                 "meuble bas d'îlot, îlot central, îlot, comptoir, cuisine"),
              f"Inselunterschrank {k} (SH-207): 90 cm tief, die Arbeitsplatte steht hinten 30 cm über (Sitzseite, eine Fläche),\n"
              f"vorn {doors[0]} (je eine Fuge).", w, 900)
    m.box(0, (FRONT, .5), w, 900, comment="Arbeitsplatte mit Überstand hinten")
    fronts(m, 0, w, 0, (FRONT, -.5), k, comment="Fronten")
    return m


def wall_end_shelf():
    m = above(Piece("wall_end_shelf", "Wall end shelf",
                    kw("Seitenregal für Wandschrank", "Wall end shelf", "Estante terminal alto", "Terminale a giorno pensile",
                       "Étagère d'extrémité haute"),
                    kw(f"Offenes Endregal am Ende einer Wandschrankzeile in Draufsicht, maßstäblich, gestrichelt (über der Schnittebene), die vordere Ecke gerundet; {SIZE_DE}",
                       f"Open end shelf at the end of a run of wall cabinets in top view, to scale, dashed (above the section plane), the front corner rounded; {SIZE_EN}",
                       f"Estante abierto al final de una fila de muebles altos en planta, a escala, discontinuo (sobre el plano de corte), la esquina delantera redondeada; {SIZE_ES}",
                       f"Terminale a giorno alla fine di una fila di pensili in pianta, in scala, tratteggiato (sopra il piano di sezione), l'angolo anteriore arrotondato; {SIZE_IT}",
                       f"Étagère ouverte en bout d'une rangée de meubles hauts vue de dessus, à l'échelle, en tirets (au-dessus du plan de coupe), l'angle avant arrondi ; {SIZE_FR}"),
                    kw("Seitenregal, Endregal, Wandregal, Wandschrank, Oberschrank, Küche",
                       "wall end shelf, end shelf, wall shelf, wall cabinet, upper cabinet, kitchen",
                       "estante terminal, estante alto, mueble alto, terminal curvo, cocina",
                       "terminale a giorno, pensile, mensola, terminale curvo, cucina",
                       "étagère d'extrémité, étagère haute, meuble haut, étagère arrondie, cuisine"),
                    "Seitenregal für Wandschrank (SH-207, Visio: „Seitenregal für WS“): Umriss gestrichelt ohne Füllung, die vordere\n"
                    "rechte Ecke als Viertelkreis (Radius = Breite); offene Böden, keine Tür.", 300, 350))
    m.area(path(m, (0, 0), arc(m, (300, 300), (0, 300), 300, -90, 0), (300, 350), (0, 350)), comment="Umriss", nofill=True)
    return m


def corner_wall_cabinet():
    m = above(Piece("corner_wall_cabinet", "Corner wall cabinet",
                    kw("Eckwandschrank", "Corner wall cabinet", "Mueble alto de esquina", "Pensile angolare", "Meuble haut d'angle"),
                    kw(f"L-förmiger Eck-Oberschrank (60 x 60 cm, 35 cm tief) in Draufsicht, maßstäblich, gestrichelt (über der Schnittebene), die Türen an der Innenecke; {SIZE_DE}",
                       f"L-shaped corner wall cabinet (60 x 60 cm, 35 cm deep) in top view, to scale, dashed (above the section plane), the doors at the inner corner; {SIZE_EN}",
                       f"Mueble alto de esquina en L (60 x 60 cm, 35 cm de fondo) en planta, a escala, discontinuo (sobre el plano de corte), las puertas en la esquina interior; {SIZE_ES}",
                       f"Pensile angolare a L (60 x 60 cm, profondo 35 cm) in pianta, in scala, tratteggiato (sopra il piano di sezione), le ante all'angolo interno; {SIZE_IT}",
                       f"Meuble haut d'angle en L (60 x 60 cm, 35 cm de profondeur) vu de dessus, à l'échelle, en tirets (au-dessus du plan de coupe), les portes à l'angle intérieur ; {SIZE_FR}"),
                    kw("Eckwandschrank, Eckwand, Eck-Oberschrank, Hängeschrank, Ecke, Küche",
                       "corner wall cabinet, corner upper cabinet, wall cabinet, corner, kitchen",
                       "mueble alto de esquina, rinconero alto, mueble alto, esquina, cocina",
                       "pensile angolare, pensile ad angolo, pensile, angolo, cucina",
                       "meuble haut d'angle, élément haut d'angle, meuble haut, angle, cuisine"),
                    "Eckwandschrank (SH-207, Visio: „Eckwand“): Wände oben und links, L mit 35 cm tiefen Schenkeln, gestrichelt\n"
                    "ohne Füllung; die Türfugen an den Innenkanten als Linien (die linke Tür reicht bis in die Ecke).", 600, 600))
    f, d = FRONT, 350
    rows = m.poly([(0, 0), (d, 0), (d, 600 - d), (600, 600 - d), (600, 600), (0, 600)])
    rows += m.lines([[(d - f, 0), (d - f, 600 - d + f), (600, 600 - d + f)], [(d, 600 - d), (d, 600 - d + f)]])
    m.area(rows, comment="Umriss und Fronten", nofill=True)
    return m


def wall_corner_filler(k):
    if k == 1:
        what = kw("Gerade Blende zwischen Wandschrank und Wand oder Ecke",
                  "Straight filler between a wall cabinet and the wall or a corner",
                  "Regleta recta entre un mueble alto y la pared o una esquina",
                  "Compensatore diritto tra un pensile e la parete o un angolo",
                  "Fileur droit entre un meuble haut et le mur ou un angle")
        w, h, com = 100, 350, "gerade Blende 10 x 35 cm"
    else:
        what = kw("L-förmige Eckblende, die zwei Wandschrankzeilen an der Innenecke schließt",
                  "L-shaped corner filler closing two runs of wall cabinets at the inner corner",
                  "Regleta de esquina en L que cierra dos filas de muebles altos en la esquina interior",
                  "Compensatore angolare a L che chiude due file di pensili all'angolo interno",
                  "Fileur d'angle en L qui ferme deux rangées de meubles hauts à l'angle intérieur")
        w, h, com = 350, 350, "L-förmige Eckblende 35 x 35 cm mit 10 cm breiten Schenkeln vorn und rechts (die tote Ecke\nliegt dahinter an den Wänden oben und links)"
    m = above(Piece(f"wall_corner_filler_{k}", f"Wall corner filler {k}",
                    kw(f"Wandschrank-Eckblende {k}", f"Wall corner filler {k}", f"Regleta de esquina alta {k}",
                       f"Compensatore angolare pensile {k}", f"Fileur d'angle haut {k}"),
                    kw(f"{what['de']} in Draufsicht, maßstäblich, gestrichelt (über der Schnittebene); {SIZE_DE}",
                       f"{what['en']} in top view, to scale, dashed (above the section plane); {SIZE_EN}",
                       f"{what['es']} en planta, a escala, discontinua (sobre el plano de corte); {SIZE_ES}",
                       f"{what['it']} in pianta, in scala, tratteggiato (sopra il piano di sezione); {SIZE_IT}",
                       f"{what['fr']} vu de dessus, à l'échelle, en tirets (au-dessus du plan de coupe) ; {SIZE_FR}"),
                    kw("Eckblende, Blende, Passleiste, Wandschrank, Oberschrank, Küche",
                       "wall corner filler, filler, filler strip, wall cabinet, upper cabinet, kitchen",
                       "regleta, suplemento, regleta de esquina, mueble alto, cocina",
                       "compensatore, fascia di compensazione, pensile, angolo, cucina",
                       "fileur, fileur d'angle, meuble haut, angle, cuisine"),
                    f"Wandschrank-Eckblende {k} (SH-207, Visio: „WS Eckblende {k}“): {com}; gestrichelt ohne Füllung.", w, h))
    if k == 1:
        rows = m.rect(0, 0, 100, 350)
    else:
        rows = m.poly([(0, 0), (350, 0), (350, 350), (250, 350), (250, 100), (0, 100)])
    m.area(rows, comment="Umriss", nofill=True)
    return m


def angled_wall_corner():
    m = above(Piece("angled_wall_corner", "Angled wall corner",
                    kw("Wandschrank-Ecke schräg", "Angled wall corner", "Mueble alto de esquina achaflanado", "Pensile angolare obliquo",
                       "Meuble haut d'angle biais"),
                    kw(f"Eck-Oberschrank mit schräger Tür (60 x 60 cm, 35 cm tief) in Draufsicht, maßstäblich, gestrichelt (über der Schnittebene); {SIZE_DE}",
                       f"Corner wall cabinet with an angled door (60 x 60 cm, 35 cm deep) in top view, to scale, dashed (above the section plane); {SIZE_EN}",
                       f"Mueble alto de esquina con puerta en chaflán (60 x 60 cm, 35 cm de fondo) en planta, a escala, discontinuo (sobre el plano de corte); {SIZE_ES}",
                       f"Pensile angolare con anta obliqua (60 x 60 cm, profondo 35 cm) in pianta, in scala, tratteggiato (sopra il piano di sezione); {SIZE_IT}",
                       f"Meuble haut d'angle à porte biaise (60 x 60 cm, 35 cm de profondeur) vu de dessus, à l'échelle, en tirets (au-dessus du plan de coupe) ; {SIZE_FR}"),
                    kw("Eck-Oberschrank, Diagonalschrank, Wandschrank, Hängeschrank, Ecke, Küche",
                       "angled wall corner, diagonal corner wall cabinet, wall cabinet, corner, kitchen",
                       "mueble alto de esquina, chaflán, rinconero alto, esquina, cocina",
                       "pensile angolare, anta obliqua, pensile, angolo, cucina",
                       "meuble haut d'angle, porte biaise, meuble haut, angle, cuisine"),
                    "Wandschrank-Ecke schräg (SH-207, Visio: „WS Ecke schräg“): Wände oben und links, Fünfeck mit schräger Front (45°),\n"
                    "Schenkel 35 cm tief, gestrichelt ohne Füllung; die Türfuge parallel zur Schräge als Linie.", 600, 600))
    d = 350
    c = d - FRONT * R2
    rows = m.poly([(0, 0), (d, 0), (600, 600 - d), (600, 600), (0, 600)]) + m.lines([[(c, 0), (600, 600 - c)]])
    m.area(rows, comment="Umriss und Front", nofill=True)
    return m


def bridge_wall_cabinet():
    m = above(Piece("bridge_wall_cabinet", "Bridge wall cabinet",
                    kw("Brückenschrank", "Bridge wall cabinet", "Altillo", "Pensile ponte", "Meuble pont"),
                    kw(f"Niedriger Oberschrank mit Klappe über Kühlschrank oder Dunstabzug in Draufsicht, maßstäblich, gestrichelt (über der Schnittebene); {SIZE_DE}",
                       f"Low wall cabinet with a flap door above a refrigerator or a cooker hood in top view, to scale, dashed (above the section plane); {SIZE_EN}",
                       f"Mueble alto bajo con puerta abatible sobre el frigorífico o la campana en planta, a escala, discontinuo (sobre el plano de corte); {SIZE_ES}",
                       f"Pensile basso con anta a ribalta sopra il frigorifero o la cappa in pianta, in scala, tratteggiato (sopra il piano di sezione); {SIZE_IT}",
                       f"Meuble haut bas à abattant au-dessus du réfrigérateur ou de la hotte vu de dessus, à l'échelle, en tirets (au-dessus du plan de coupe) ; {SIZE_FR}"),
                    kw("Brückenschrank, Hängeschrank, Klappenschrank, Oberschrank, Wandschrank, Küche",
                       "bridge wall cabinet, bridge cabinet, over-fridge cabinet, flap door, wall cabinet, kitchen",
                       "altillo, mueble puente, mueble alto, puerta abatible, cocina",
                       "pensile ponte, pensile sopra frigo, anta a ribalta, pensile, cucina",
                       "meuble pont, meuble au-dessus du frigo, abattant, meuble haut, cuisine"),
                    "Brückenschrank (SH-207, Visio: „Wandschr.-… 1“, Deutung: niedriger Oberschrank über Kühlschrank oder Dunstabzug):\n"
                    "Umriss gestrichelt ohne Füllung, vorn die Klappe als waagrechte Linie.", 600, 350))
    m.area(m.rect(0, 0, 600, 350) + m.lines([[(0, FRONT), (600, FRONT)]]), comment="Umriss und Klappe", nofill=True)
    return m


def island_wall_cabinet():
    m = above(Piece("island_wall_cabinet", "Island wall cabinet",
                    kw("Inselhängeschrank", "Island wall cabinet", "Mueble alto de isla", "Pensile per isola", "Meuble haut d'îlot"),
                    kw(f"Hängeschrank über einer Kochinsel mit Türen an beiden Langseiten in Draufsicht, maßstäblich, gestrichelt (über der Schnittebene); {SIZE_DE}",
                       f"Cabinet hanging above a kitchen island with doors on both long sides in top view, to scale, dashed (above the section plane); {SIZE_EN}",
                       f"Mueble colgado sobre una isla de cocina con puertas en los dos lados largos en planta, a escala, discontinuo (sobre el plano de corte); {SIZE_ES}",
                       f"Pensile sospeso sopra un'isola con ante sui due lati lunghi in pianta, in scala, tratteggiato (sopra il piano di sezione); {SIZE_IT}",
                       f"Meuble suspendu au-dessus d'un îlot avec portes sur les deux grands côtés vu de dessus, à l'échelle, en tirets (au-dessus du plan de coupe) ; {SIZE_FR}"),
                    kw("Inselhängeschrank, Inselwandschrank, Hängeschrank, Kochinsel, Insel, Küche",
                       "island wall cabinet, island cabinet, hanging cabinet, kitchen island, island, kitchen",
                       "mueble alto de isla, mueble colgado, isla de cocina, isla, cocina",
                       "pensile per isola, pensile sospeso, isola, pensile, cucina",
                       "meuble haut d'îlot, meuble suspendu, îlot central, îlot, cuisine"),
                    "Inselhängeschrank (SH-207, Visio: „Inselwandschrank 2“): hängt über der Insel (80 x 70 cm), gestrichelt ohne Füllung;\n"
                    "an beiden Langseiten je zwei Türen, die Fugen als Linien.", 800, 700))
    f = FRONT
    rows = m.rect(0, 0, 800, 700) + m.lines([[(0, f), (800, f)], [(400, 0), (400, f)], [(0, 700 - f), (800, 700 - f)],
                                             [(400, 700 - f), (400, 700)]])
    m.area(rows, comment="Umriss und Fronten", nofill=True)
    return m


def island_wall_filler():
    m = above(Piece("island_wall_filler", "Island wall filler",
                    kw("Blende für Inselhängeschrank", "Island wall filler", "Regleta de mueble alto de isla",
                       "Compensatore per pensile isola", "Fileur de meuble haut d'îlot"),
                    kw(f"Blende neben einem Hängeschrank über der Kochinsel in Draufsicht, maßstäblich, gestrichelt (über der Schnittebene); {SIZE_DE}",
                       f"Filler next to a cabinet hanging above a kitchen island in top view, to scale, dashed (above the section plane); {SIZE_EN}",
                       f"Regleta junto a un mueble colgado sobre la isla en planta, a escala, discontinua (sobre el plano de corte); {SIZE_ES}",
                       f"Compensatore accanto a un pensile sospeso sopra l'isola in pianta, in scala, tratteggiato (sopra il piano di sezione); {SIZE_IT}",
                       f"Fileur à côté d'un meuble suspendu au-dessus de l'îlot vu de dessus, à l'échelle, en tirets (au-dessus du plan de coupe) ; {SIZE_FR}"),
                    kw("Blende, Passleiste, Inselhängeschrank, Kochinsel, Insel, Küche",
                       "island wall filler, filler, filler strip, island cabinet, kitchen island, kitchen",
                       "regleta, suplemento, mueble alto de isla, isla, cocina",
                       "compensatore, fascia di compensazione, pensile per isola, isola, cucina",
                       "fileur, fileur haut, meuble haut d'îlot, îlot, cuisine"),
                    "Blende für Inselhängeschrank (SH-207, Visio: „Insel-WS, Blende“): 10 x 70 cm, gestrichelt ohne Füllung.", 100, 700))
    m.area(m.rect(0, 0, 100, 700), comment="Umriss", nofill=True)
    return m


RAIL = {
    "de": "Lichtblende unter den Oberschränken (Leiste vor der Unterbauleuchte)",
    "en": "Light rail under the wall cabinets (the strip in front of the under-cabinet light)",
    "es": "Tapaluz bajo los muebles altos (el listón delante de la luz bajo mueble)",
    "it": "Profilo sottopensile (il listello davanti alla luce sottopensile)",
    "fr": "Cache-lumière sous les meubles hauts (la baguette devant l'éclairage sous meuble)",
}
RAIL_KW = kw("Lichtblende, Lichtleiste, Blende, Leiste, Oberschrank, Küche",
             "light rail, light rail moulding, rail, moulding, wall cabinet, kitchen",
             "tapaluz, listón, moldura, mueble alto, cocina",
             "profilo sottopensile, sottopensile, listello, pensile, cucina",
             "cache-lumière, baguette, moulure, meuble haut, cuisine")


def rail(file, name_u, names, piece, comment, w, h, size=("Width", "Depth")):
    """a piece of the light rail: dashed like the wall cabinets, its name first among the keywords"""
    m = above(Piece(file, name_u, names,
                    kw(f"{RAIL['de']}, {piece['de']}, in Draufsicht, maßstäblich, gestrichelt; {SIZE_DE}",
                       f"{RAIL['en']}, {piece['en']}, in top view, to scale, dashed; {SIZE_EN}",
                       f"{RAIL['es']}, {piece['es']}, en planta, a escala, discontinuo; {SIZE_ES}",
                       f"{RAIL['it']}, {piece['it']}, in pianta, in scala, tratteggiato; {SIZE_IT}",
                       f"{RAIL['fr']}, {piece['fr']}, vu de dessus, à l'échelle, en tirets ; {SIZE_FR}"),
                    {l: f"{names[l]}, {RAIL_KW[l]}" for l in RAIL_KW},
                    comment, w, h, size=size))
    return m


def rail_end():
    m = rail("rail_end", "Light rail end",
             kw("Schienenabschluss", "Light rail end", "Remate de tapaluz", "Terminale profilo sottopensile", "Embout de cache-lumière"),
             kw("gerades Endstück", "straight end piece", "pieza final recta", "pezzo terminale diritto", "pièce d'extrémité droite"),
             "Schienenabschluss (SH-207, Deutung: gerades Endstück der Lichtblende unter den Oberschränken): 60 x 3 cm,\n"
             "gestrichelt wie die Oberschränke, ohne Füllung.", 600, 30, size=("Length", "Thickness"))
    m.area(m.rect(0, 0, 600, 30), comment="Umriss", nofill=True)
    return m


def rail_corner():
    m = rail("rail_corner", "Light rail corner",
             kw("Schienenecke", "Light rail corner", "Esquina de tapaluz", "Angolo profilo sottopensile", "Angle de cache-lumière"),
             kw("Eckstück an der Innenecke", "corner piece at the inner corner", "pieza de esquina interior",
                "pezzo angolare all'angolo interno", "pièce d'angle à l'angle intérieur"),
             "Schienenecke (SH-207, Deutung: Eckstück der Lichtblende an der Innenecke zweier Oberschrankzeilen): L 30 x 30 cm\n"
             "mit 3 cm breiten Schenkeln oben und links, gestrichelt ohne Füllung.", 300, 300)
    t = 30
    m.area(m.poly([(0, 0), (t, 0), (t, 300 - t), (300, 300 - t), (300, 300), (0, 300)]), comment="Umriss", nofill=True)
    return m


def rail_45():
    m = rail("rail_45", "Light rail 45°",
             kw("45°-Schiene", "Light rail 45°", "Tapaluz a 45°", "Profilo sottopensile a 45°", "Cache-lumière à 45°"),
             kw("Stück unter 45° für schräge Ecken", "45° piece for angled corners", "pieza a 45° para esquinas en chaflán",
                "pezzo a 45° per angoli obliqui", "pièce à 45° pour les angles biais"),
             "45°-Schiene (SH-207, Deutung: Stück der Lichtblende unter 45° für die schräge Ecke): 3 cm breit diagonal durch\n"
             "30 x 30 cm, die Enden waagrecht und senkrecht geschnitten, gestrichelt ohne Füllung.", 300, 300)
    s = round(15 * R2, 3)
    m.area(m.poly([(0, 0), (s, 0), (300, 300 - s), (300, 300), (300 - s, 300), (0, s)]), comment="Umriss", nofill=True)
    return m


def tray_cabinet():
    m = Piece("tray_cabinet", "Tray cabinet",
              kw("Tablettschrank", "Tray cabinet", "Mueble bandejero", "Base portateglie", "Meuble range-plateaux"),
              kw(f"Schmaler Unterschrank (15 cm) für Bleche und Tabletts in Draufsicht, maßstäblich: Arbeitsplatte, vorn die Front; {SIZE_DE}",
                 f"Narrow base cabinet (15 cm) for trays and baking sheets in top view, to scale: worktop, the front in front; {SIZE_EN}",
                 f"Mueble bajo estrecho (15 cm) para bandejas en planta, a escala: encimera, delante el frente; {SIZE_ES}",
                 f"Base stretta (15 cm) per teglie e vassoi in pianta, in scala: piano di lavoro, davanti il frontale; {SIZE_IT}",
                 f"Meuble bas étroit (15 cm) pour plateaux et plaques vu de dessus, à l'échelle : plan de travail, devant la façade ; {SIZE_FR}"),
              kw("Tablettschrank, Tablettfach, Backblechschrank, Unterschrank, schmal, Küche",
                 "tray cabinet, tray divider, baking sheet cabinet, base cabinet, narrow, kitchen",
                 "mueble bandejero, bandejero, mueble bajo, estrecho, cocina",
                 "base portateglie, portateglie, base, stretta, cucina",
                 "meuble range-plateaux, range-plateaux, meuble bas, étroit, cuisine"),
              "Tablettschrank (SH-207, Visio: „Tablettschi…“): schmaler Unterschrank, Arbeitsplatte, vorn die Front (eine Fuge).", 150, 600)
    return under_counter(m, 150)


# ------------------------------------------------------------------------------- SH-182 appliances

def refrigerator():
    m = Piece("refrigerator", "Refrigerator", kw("Kühlschrank", "Refrigerator", "Frigorífico", "Frigorifero", "Réfrigérateur"),
              kw("Freistehender Kühlschrank in Draufsicht, maßstäblich: Gehäuse, vorn die Tür, das Kürzel als Text.",
                 "Free-standing refrigerator in top view, to scale: housing, the door in front, its abbreviation as text.",
                 "Frigorífico independiente en planta, a escala: carcasa, delante la puerta, su abreviatura como texto.",
                 "Frigorifero a libera installazione in pianta, in scala: corpo, davanti la porta, la sigla come testo.",
                 "Réfrigérateur pose libre vu de dessus, à l'échelle : boîtier, devant la porte, son abréviation en texte."),
              kw("Kühlschrank, Kühlgerät, Küche, Haushaltsgerät, Gerät", "refrigerator, fridge, kitchen, appliance",
                 "frigorífico, nevera, cocina, electrodoméstico", "frigorifero, frigo, cucina, elettrodomestico",
                 "réfrigérateur, frigo, cuisine, électroménager"),
              "Kühlschrank (SH-182): Gehäuse, vorn die Tür (eine Fuge); Kürzel KS/REF/FRI/FRI/RÉF als Text.", 600, 650,
              text=kw("KS", "REF", "FRI", "FRI", "RÉF"))
    m.box(0, (FRONT, .5), 600, 650, comment="Gehäuse")
    m.box(0, 0, 600, (FRONT, -.5), comment="Tür")
    return m


def range_cooker():
    m = Piece("range", "Range", kw("Herdzeile", "Range", "Cocina", "Cucina", "Cuisinière"),
              kw("Standherd mit vier Kochzonen in Draufsicht, maßstäblich; vorn die Bedienblende.",
                 "Free-standing cooker with four hobs in top view, to scale; the control panel in front.",
                 "Cocina independiente con cuatro zonas en planta, a escala; delante el panel de mandos.",
                 "Cucina a libera installazione con quattro zone in pianta, in scala; davanti il pannello comandi.",
                 "Cuisinière avec quatre foyers vue de dessus, à l'échelle ; devant le bandeau de commande."),
              kw("Herd, Herdzeile, Kochfeld, Backofen, Küche, Haushaltsgerät", "range, cooker, stove, hob, oven, kitchen",
                 "cocina, fogón, placa, horno, cocina", "cucina, piano cottura, forno, cucina", "cuisinière, plaque de cuisson, four, cuisine"),
              "Herdzeile (SH-182): Kochfeld mit vier runden Löchern, darin die Kochzonen (eine Fuge), vorn die Blende.", 600, 600)
    zones = [(160, 220, 85), (440, 220, 85), (160, 450, 70), (440, 450, 100)]
    holes = []
    for x, y, r in zones:
        holes += m.ell(x, y, r, r, j=-1)
    m.area(m.rect(0, (FRONT, .5), 600, 600) + holes, comment="Kochfeld")
    for i, (x, y, r) in enumerate(zones):
        m.area(m.ell(x, y, r, r), comment="Kochzonen" if i == 0 else None)
    m.box(0, 0, 600, (FRONT, -.5), comment="Bedienblende")
    return m


def dishwasher():
    m = Piece("dishwasher", "Dishwasher", kw("Geschirrspüler", "Dishwasher", "Lavavajillas", "Lavastoviglie", "Lave-vaisselle"),
              kw("Geschirrspüler (60 cm) in Draufsicht, maßstäblich: Deckplatte, vorn die Tür, das Kürzel als Text.",
                 "Dishwasher (60 cm) in top view, to scale: top, the door in front, its abbreviation as text.",
                 "Lavavajillas (60 cm) en planta, a escala: tapa, delante la puerta, su abreviatura como texto.",
                 "Lavastoviglie (60 cm) in pianta, in scala: piano, davanti la porta, la sigla come testo.",
                 "Lave-vaisselle (60 cm) vu de dessus, à l'échelle : dessus, devant la porte, son abréviation en texte."),
              kw("Geschirrspüler, Spülmaschine, Küche, Haushaltsgerät", "dishwasher, kitchen, appliance", "lavavajillas, cocina, electrodoméstico",
                 "lavastoviglie, cucina, elettrodomestico", "lave-vaisselle, cuisine, électroménager"),
              "Geschirrspüler (SH-182): Deckplatte, vorn die Tür (eine Fuge); Kürzel GS/DW/LV/LS/LV als Text.", 600, 600,
              text=kw("GS", "DW", "LV", "LS", "LV"))
    m.box(0, (FRONT, .5), 600, 600, comment="Deckplatte")
    m.box(0, 0, 600, (FRONT, -.5), comment="Tür")
    return m


def washer_dryer():
    m = Piece("washer_dryer", "Washer and dryer",
              kw("Waschmaschine und Trockner", "Washer and dryer", "Lavadora y secadora", "Lavatrice e asciugatrice", "Lave-linge et sèche-linge"),
              kw("Waschmaschine und Trockner nebeneinander in Draufsicht, maßstäblich: zwei Geräte mit Trommel und Bedienblende.",
                 "Washer and dryer side by side in top view, to scale: two machines with drum and control panel.",
                 "Lavadora y secadora una junto a otra en planta, a escala: dos aparatos con tambor y panel.",
                 "Lavatrice e asciugatrice affiancate in pianta, in scala: due apparecchi con cestello e pannello.",
                 "Lave-linge et sèche-linge côte à côte vus de dessus, à l'échelle : deux appareils avec tambour et bandeau."),
              kw("Waschmaschine, Trockner, Wäschetrockner, Waschküche, Haushaltsgerät", "washer, dryer, washing machine, tumble dryer, laundry",
                 "lavadora, secadora, lavandería, electrodoméstico", "lavatrice, asciugatrice, lavanderia, elettrodomestico",
                 "lave-linge, sèche-linge, buanderie, électroménager"),
              "Waschmaschine und Trockner (SH-182): zwei Geräte zu 60 cm, je Deckel mit rundem Loch und Trommel darin,\n"
              "hinten die Bedienblende, je eine Fuge.", 1200, 650)
    for i, (x0, x1) in enumerate(((0, (600, -.5)), ((600, .5), 1200))):
        cx = 300 + 600 * i
        m.area(m.rect(x0, 0, x1, (540, -.5)) + m.ell(cx, 270, 210, 210, j=-1), comment="Deckel" if i == 0 else None)
        m.area(m.ell(cx, 270, 210, 210), comment="Trommel" if i == 0 else None)
        m.box(x0, (540, .5), x1, 650, comment="Bedienblende" if i == 0 else None)
    return m


def microwave():
    m = Piece("microwave", "Microwave", kw("Mikrowelle", "Microwave", "Microondas", "Microonde", "Micro-ondes"),
              kw("Mikrowellengerät in Draufsicht, maßstäblich: Gehäuse, vorn die Tür, das Kürzel als Text.",
                 "Microwave oven in top view, to scale: housing, the door in front, its abbreviation as text.",
                 "Horno microondas en planta, a escala: carcasa, delante la puerta, su abreviatura como texto.",
                 "Forno a microonde in pianta, in scala: corpo, davanti lo sportello, la sigla come testo.",
                 "Four à micro-ondes vu de dessus, à l'échelle : boîtier, devant la porte, son abréviation en texte."),
              kw("Mikrowelle, Mikrowellengerät, Küche, Haushaltsgerät", "microwave, microwave oven, kitchen, appliance",
                 "microondas, cocina, electrodoméstico", "microonde, forno a microonde, cucina", "micro-ondes, four, cuisine, électroménager"),
              "Mikrowelle (SH-182): Gehäuse, vorn die Tür (eine Fuge); Kürzel MW/MW/MO/MO/MO als Text.", 500, 400,
              text=kw("MW", "MW", "MO", "MO", "MO"))
    m.box(0, (45, .5), 500, 400, comment="Gehäuse")
    m.box(0, 0, 500, (45, -.5), comment="Tür")
    return m


def built_in_refrigerator():
    m = Piece("built_in_refrigerator", "Built-in refrigerator",
              kw("Einbaukühlschrank", "Built-in refrigerator", "Frigorífico integrable", "Frigorifero da incasso", "Réfrigérateur encastrable"),
              kw(f"Einbaukühlschrank im Hochschrank in Draufsicht, maßstäblich: Korpus, vorn die Möbelfront, das Kürzel als Text; {SIZE_DE}",
                 f"Built-in refrigerator in a tall cabinet in top view, to scale: carcass, the furniture door in front, its abbreviation as text; {SIZE_EN}",
                 f"Frigorífico integrable en un armario columna en planta, a escala: cuerpo, delante la puerta del mueble, su abreviatura como texto; {SIZE_ES}",
                 f"Frigorifero da incasso in una colonna in pianta, in scala: corpo, davanti l'anta del mobile, la sigla come testo; {SIZE_IT}",
                 f"Réfrigérateur encastrable dans une colonne vu de dessus, à l'échelle : caisson, devant la porte du meuble, son abréviation en texte ; {SIZE_FR}"),
              kw("Einbaukühlschrank, Kühlschrank, Hochschrank, Einbaugerät, Küche, Haushaltsgerät",
                 "built-in refrigerator, integrated fridge, fridge, tall cabinet, kitchen, appliance",
                 "frigorífico integrable, frigorífico, nevera, columna, cocina, electrodoméstico",
                 "frigorifero da incasso, frigorifero, frigo, colonna, cucina, elettrodomestico",
                 "réfrigérateur encastrable, réfrigérateur, frigo, colonne, cuisine, électroménager"),
              "Einbaukühlschrank (SH-182): Hochschrank (Korpus), vorn die Möbelfront (eine Fuge); Kürzel KS/REF/FRI/FRI/RÉF als Text.",
              600, 580, text=kw("KS", "REF", "FRI", "FRI", "RÉF"))
    m.box(0, (FRONT, .5), 600, 580, comment="Korpus")
    m.box(0, 0, 600, (FRONT, -.5), comment="Front")
    return m


def chest_freezer():
    m = Piece("chest_freezer", "Chest freezer",
              kw("Gefriertruhe", "Chest freezer", "Arcón congelador", "Congelatore a pozzetto", "Congélateur coffre"),
              kw(f"Gefriertruhe in Draufsicht, maßstäblich: Deckel, vorn die Griffleiste, das Kürzel als Text; {SIZE_DE}",
                 f"Chest freezer in top view, to scale: lid, the handle strip in front, its abbreviation as text; {SIZE_EN}",
                 f"Arcón congelador en planta, a escala: tapa, delante el tirador, su abreviatura como texto; {SIZE_ES}",
                 f"Congelatore a pozzetto in pianta, in scala: coperchio, davanti la maniglia, la sigla come testo; {SIZE_IT}",
                 f"Congélateur coffre vu de dessus, à l'échelle : couvercle, devant la poignée, son abréviation en texte ; {SIZE_FR}"),
              kw("Gefriertruhe, Tiefkühltruhe, Kühltruhe, Gefriergerät, Keller, Haushaltsgerät",
                 "chest freezer, freezer, deep freezer, storage, basement, appliance",
                 "arcón congelador, congelador, arcón, despensa, electrodoméstico",
                 "congelatore a pozzetto, congelatore, freezer, cantina, elettrodomestico",
                 "congélateur coffre, congélateur, coffre, cellier, électroménager"),
              "Gefriertruhe (SH-182): Deckel, vorn in der Mitte die Griffleiste (eine Fuge); Kürzel GT/FRZ/CONG/CONG/CONG als Text.",
              1000, 650, text=kw("GT", "FRZ", "CONG", "CONG", "CONG"))
    m.box(0, (FRONT, .5), 1000, 650, comment="Deckel")
    m.box(300, 0, 700, (FRONT, -.5), comment="Griffleiste")
    return m


def built_in_oven():
    m = Piece("built_in_oven", "Built-in oven",
              kw("Einbauofen", "Built-in oven", "Horno integrable", "Forno da incasso", "Four encastrable"),
              kw(f"Einbaubackofen im Hochschrank in Draufsicht, maßstäblich: Korpus, vorn die Backofentür mit Griffleiste, das Kürzel als Text; {SIZE_DE}",
                 f"Built-in oven in a tall cabinet in top view, to scale: carcass, the oven door with its handle bar in front, its abbreviation as text; {SIZE_EN}",
                 f"Horno integrable en un armario columna en planta, a escala: cuerpo, delante la puerta del horno con su tirador, su abreviatura como texto; {SIZE_ES}",
                 f"Forno da incasso in una colonna in pianta, in scala: corpo, davanti lo sportello con la maniglia, la sigla come testo; {SIZE_IT}",
                 f"Four encastrable dans une colonne vu de dessus, à l'échelle : caisson, devant la porte du four avec sa poignée, son abréviation en texte ; {SIZE_FR}"),
              kw("Einbauofen, Einbaubackofen, Backofen, Hochschrank, Einbaugerät, Küche, Haushaltsgerät",
                 "built-in oven, wall oven, oven, tall cabinet, kitchen, appliance",
                 "horno integrable, horno, columna, cocina, electrodoméstico",
                 "forno da incasso, forno, colonna, cucina, elettrodomestico",
                 "four encastrable, four, colonne, cuisine, électroménager"),
              "Einbauofen (SH-182): Hochschrank (Korpus), vorn die Backofentür und davor die Griffleiste (je eine Fuge);\n"
              "Kürzel BO/OV/HOR/FOR/FOUR als Text.", 600, 580, text=kw("BO", "OV", "HOR", "FOR", "FOUR"))
    m.box(0, (130, .5), 600, 580, comment="Korpus")
    m.box(0, (50, .5), 600, (130, -.5), comment="Backofentür")
    m.box(100, 0, 500, (50, -.5), comment="Griffleiste")
    return m


def air_conditioner():
    m = Piece("air_conditioner", "Air conditioner",
              kw("Klimagerät", "Air conditioner", "Aire acondicionado", "Condizionatore", "Climatiseur"),
              kw(f"Wandgerät einer Klimaanlage (Split-Innengerät) in Draufsicht, maßstäblich: Gehäuse, vorn die Luftauslass-Lamellen; {SIZE_DE}",
                 f"Wall-mounted air conditioner (split indoor unit) in top view, to scale: housing, the air outlet louvres in front; {SIZE_EN}",
                 f"Aire acondicionado de pared (unidad interior split) en planta, a escala: carcasa, delante las lamas de salida de aire; {SIZE_ES}",
                 f"Condizionatore a parete (unità interna split) in pianta, in scala: involucro, davanti le alette di uscita dell'aria; {SIZE_IT}",
                 f"Climatiseur mural (unité intérieure split) vu de dessus, à l'échelle : boîtier, devant les volets de soufflage ; {SIZE_FR}"),
              kw("Klimagerät, Klimaanlage, Split-Gerät, Wandgerät, Kühlung, Lüftung",
                 "air conditioner, air conditioning, split unit, wall unit, cooling, ventilation",
                 "aire acondicionado, split, unidad interior, climatización, refrigeración",
                 "condizionatore, climatizzatore, split, unità interna, raffrescamento",
                 "climatiseur, climatisation, split, unité murale, rafraîchissement"),
              "Klimagerät (SH-182): Wandgerät, die Wand oben; Gehäuse mit Aussparung vorn, darin drei Lamellen als Streifen\n"
              "(je eine Fuge).", 900, 250)
    m.area(m.poly([(0, 0), ((80, -.5), 0), ((80, -.5), (120, .5)), ((820, .5), (120, .5)), ((820, .5), 0), (900, 0), (900, 250),
                   (0, 250)]), comment="Gehäuse")
    for i, (y0, y1) in enumerate(((0, (40, -.5)), ((40, .5), (80, -.5)), ((80, .5), (120, -.5)))):
        m.box((80, .5), y0, (820, -.5), y1, comment="Lamellen" if i == 0 else None)
    return m


def water_heater():
    m = Piece("water_heater", "Water heater",
              kw("Warmwasserspeicher", "Water heater", "Calentador de agua", "Scaldabagno", "Chauffe-eau"),
              kw("Stehender Warmwasserspeicher in Draufsicht, maßstäblich: Mantel, Deckel, hinten der Anschlussstutzen; der Durchmesser steht in den Shape-Daten.",
                 "Upright water heater tank in top view, to scale: jacket, top, the pipe connection at the back; the diameter is in the shape data.",
                 "Calentador de agua vertical (termo) en planta, a escala: envolvente, tapa, detrás la toma; el diámetro está en los datos de la forma.",
                 "Scaldabagno verticale in pianta, in scala: mantello, coperchio, dietro l'attacco; il diametro è nei dati della forma.",
                 "Chauffe-eau vertical (ballon) vu de dessus, à l'échelle : enveloppe, couvercle, derrière le raccord ; le diamètre est dans les données de la forme."),
              kw("Warmwasserspeicher, Boiler, Speicher, Warmwasser, Haustechnik, Heizung",
                 "water heater, hot water tank, boiler, storage tank, hot water, utility",
                 "calentador de agua, termo, acumulador, agua caliente, instalaciones",
                 "scaldabagno, scaldacqua, boiler, accumulo, acqua calda",
                 "chauffe-eau, ballon d'eau chaude, cumulus, eau chaude, chaufferie"),
              "Warmwasserspeicher (SH-182, Visio: „Warmwasse…“): Mantel als Ring, darin der Deckel mit einem runden Loch hinten\n"
              "und dem Anschlussstutzen darin, je eine Fuge (ein Stutzen: zwei nebeneinander wirkten mit dem Ring wie ein Gesicht).",
              550, 550, size="Diameter")
    c, ri, sy = 275, 215, 385
    m.area(m.ell(c, c, 275) + m.ell(c, c, ri, j=-.5), comment="Mantel (Ring)")
    m.area(m.ell(c, c, ri, j=.5) + m.ell(c, sy, 25, j=-1), comment="Deckel")
    m.area(m.ell(c, sy, 25), comment="Anschlussstutzen")
    return m


def trash_compactor():
    m = Piece("trash_compactor", "Trash compactor",
              kw("Müllpresse", "Trash compactor", "Compactador de basura", "Compattatore di rifiuti", "Compacteur de déchets"),
              kw(f"Müllpresse unter der Arbeitsplatte in Draufsicht, maßstäblich: Arbeitsplatte, vorn die Front, das Kürzel als Text; {SIZE_DE}",
                 f"Trash compactor under the worktop in top view, to scale: worktop, the front in front, its abbreviation as text; {SIZE_EN}",
                 f"Compactador de basura bajo la encimera en planta, a escala: encimera, delante el frente, su abreviatura como texto; {SIZE_ES}",
                 f"Compattatore di rifiuti sotto il piano di lavoro in pianta, in scala: piano di lavoro, davanti il frontale, la sigla come testo; {SIZE_IT}",
                 f"Compacteur de déchets sous le plan de travail vu de dessus, à l'échelle : plan de travail, devant la façade, son abréviation en texte ; {SIZE_FR}"),
              kw("Müllpresse, Müllverdichter, Müllkompressor, Abfall, Küche, Haushaltsgerät",
                 "trash compactor, garbage compactor, waste, rubbish, kitchen, appliance",
                 "compactador de basura, compactador, basura, residuos, cocina",
                 "compattatore di rifiuti, compattatore, rifiuti, spazzatura, cucina",
                 "compacteur de déchets, compacteur, déchets, ordures, cuisine"),
              "Müllpresse (SH-182, Visio: „Müllkompr…“): wie ein schmaler Unterschrank, Arbeitsplatte, vorn die Front (eine Fuge);\n"
              "Kürzel MP/TC/CB/CR/CD als Text.", 380, 600, text=kw("MP", "TC", "CB", "CR", "CD"))
    return under_counter(m, 380)


def coffee_maker():
    m = Piece("coffee_maker", "Coffee maker",
              kw("Kaffeemaschine", "Coffee maker", "Cafetera", "Macchina da caffè", "Cafetière"),
              kw("Kaffeemaschine in Draufsicht, maßstäblich: hinten der Wassertank, das Gehäuse, vorn die Abtropfschale mit der Kanne.",
                 "Coffee maker in top view, to scale: the water tank at the back, the housing, the drip tray with the jug in front.",
                 "Cafetera en planta, a escala: detrás el depósito de agua, la carcasa, delante la bandeja con la jarra.",
                 "Macchina da caffè in pianta, in scala: dietro il serbatoio dell'acqua, il corpo, davanti la vaschetta con la caraffa.",
                 "Cafetière vue de dessus, à l'échelle : derrière le réservoir d'eau, le boîtier, devant le bac avec la verseuse."),
              kw("Kaffeemaschine, Kaffeeautomat, Kaffee, Teeküche, Büroküche, Küche",
                 "coffee maker, coffee machine, coffee, kitchenette, break room, kitchen",
                 "cafetera, máquina de café, café, office, cocina",
                 "macchina da caffè, caffettiera, caffè, angolo cottura, cucina",
                 "cafetière, machine à café, café, coin café, cuisine"),
              "Kaffeemaschine (SH-182, SH-173): hinten der Wassertank, das Gehäuse, vorn die Abtropfschale mit rundem Loch und der\n"
              "Kanne darin, je eine Fuge; feste Größe.", 300, 400, size=None, cap=0.04)
    m.area(m.rect(0, 0, 300, (170, -.5)) + m.ell(150, 85, 60, j=-1), comment="Abtropfschale")
    m.area(m.ell(150, 85, 60), comment="Kanne")
    m.box(0, (170, .5), 300, (300, -.5), comment="Gehäuse")
    m.box(0, (300, .5), 300, 400, comment="Wassertank")
    return m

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

from fu_common import Piece, fronts
from make_furniture import kw

FRONT = 60  # the depth of a strip of fronts (mm), as in the P2 cabinets


def above(m):
    """a wall cabinet: dashed outline from the connector list, no fill"""
    m.line_style, m.fill_style, m.text_style = "Connector", "Normal", "Normal"
    m.cells(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", LinePattern="2")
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

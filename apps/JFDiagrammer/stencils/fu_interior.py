#!/usr/bin/env python3
# fu_interior.py -- (JD46) the new shapes of SH-188 Innen (lamps, sanitary objects, kitchen sinks, a lounger)
# in top view, real size; written by make_furnishing.py.  Own drawings of generally common things in the
# look of the P2 furniture (fu_common.py); the rest of SH-188 are copies of the P2 masters.
#
# Sanitary objects here are furniture-like top views (Visio-Design rows of SH-188); the symbols after
# the standard (SH-205) are another stage's.

import math

from fu_common import Piece, fronts
from make_furniture import kw
from plans_common import moveto, lineto, earcto, n


# ------------------------------------------------------------------------------- arcs (also fu_work.py)

def at(m, cx, cy, rx, ry, a, k=0):
    """the point at the angle a (degrees) of the ellipse around (cx, cy) mm with the radii rx, ry mm,
    moved outward by k joints"""
    c, s = math.cos(math.radians(a)), math.sin(math.radians(a))
    jx, jy = round(k * c, 5), round(k * s, 5)
    x, y = cx + rx * c, cy + ry * s
    return m.P((x, jx) if jx else x, (y, jy) if jy else y)


def arc(m, cx, cy, rx, ry, a0, a1, k=0):
    """one row: the elliptical arc from the angle a0 (the current point) to a1 through the middle angle;
    D is the ratio of the drawn radii (they stretch with the box, the joints do not)"""
    t = "" if not k else f"{'+' if k > 0 else '-'}User.J" + ("" if abs(k) == 1 else f"*{n(abs(k))}")
    d = f"(Width*{n(rx / m.w)}{t})/(Height*{n(ry / m.h)}{t})"
    return [earcto(*at(m, cx, cy, rx, ry, a1, k), *at(m, cx, cy, rx, ry, (a0 + a1) / 2, k), "0 deg", d)]


def d_outline(m, xb0, xb1, yb, ys, cx, rx, ry):
    """a bowl against the wall: the back edge from xb0 to xb1 at yb, the sides down to (cx -+ rx, ys),
    the front a half ellipse around (cx, ys) with the radii rx, ry"""
    return ([moveto(*m.P(xb0, yb)), lineto(*m.P(cx - rx, ys))] + arc(m, cx, ys, rx, ry, 180, 360)
            + [lineto(*m.P(xb1, yb)), lineto(*m.P(xb0, yb))])


def floor_lamp():
    m = Piece("floor_lamp", "Floor lamp", kw("Stehlampe", "Floor lamp", "Lámpara de pie", "Lampada da terra", "Lampadaire"),
              kw("Stehlampe in Draufsicht, maßstäblich: der runde Schirm, in der Mitte die Fassung.",
                 "Floor lamp in top view, to scale: the round shade, the lamp holder in the middle.",
                 "Lámpara de pie en planta, a escala: la pantalla redonda, en el centro el portalámparas.",
                 "Lampada da terra in pianta, in scala: il paralume rotondo, al centro il portalampada.",
                 "Lampadaire vu de dessus, à l'échelle : l'abat-jour rond, au milieu la douille."),
              kw("Lampe, Stehlampe, Leuchte, Licht, Wohnzimmer", "lamp, floor lamp, standard lamp, light, living room",
                 "lámpara, lámpara de pie, luz, salón", "lampada, lampada da terra, luce, soggiorno", "lampe, lampadaire, luminaire, salon"),
              "Stehlampe (SH-188, Lampe): der Schirm als Ring, in der Mitte die Fassung als kleiner Kreis.", 450, 450, size="Diameter")
    m.area(m.ell(225, 225, 225, 225) + m.ell(225, 225, 190, 190), comment="Schirm")
    m.area(m.ell(225, 225, 55, 55), comment="Fassung")
    return m


def bathtub():
    m = Piece("bathtub", "Bathtub", kw("Badewanne", "Bathtub", "Bañera", "Vasca da bagno", "Baignoire"),
              kw("Rechteckige Badewanne in Draufsicht, maßstäblich: Rand, Becken mit dem Ablauf am Fußende; die Größe steht in den Shape-Daten.",
                 "Rectangular bathtub in top view, to scale: rim, basin with the drain at the foot end; the size is in the shape data.",
                 "Bañera rectangular en planta, a escala: borde, cubeta con el desagüe a los pies; el tamaño está en los datos de la forma.",
                 "Vasca da bagno rettangolare in pianta, in scala: bordo, vasca con lo scarico ai piedi; le dimensioni sono nei dati della forma.",
                 "Baignoire rectangulaire vue de dessus, à l'échelle : bord, cuve avec la bonde au pied ; la taille est dans les données de la forme."),
              kw("Badewanne, Wanne, Bad, Sanitär, Badezimmer", "bathtub, bath, tub, bathroom, sanitary", "bañera, baño, sanitario",
                 "vasca da bagno, vasca, bagno, sanitari", "baignoire, bain, salle de bains, sanitaire"),
              "Badewanne 1 (SH-188): Rand mit Loch, darin das Becken (achteckig, am Kopfende breiter) mit dem Ablauf als Loch.", 1700, 750)
    basin = [(150, 90), (1520, 90), (1610, 180), (1610, 570), (1520, 660), (150, 660), (90, 600), (90, 150)]
    m.area(m.rect(0, 0, 1700, 750) + m.poly(basin), comment="Rand mit Loch")
    inner = [((150, 1), (90, 1)), ((1520, -1), (90, 1)), ((1610, -1), (180, 1)), ((1610, -1), (570, -1)), ((1520, -1), (660, -1)),
             ((150, 1), (660, -1)), ((90, 1), (600, -1)), ((90, 1), (150, 1))]
    m.area(m.poly(inner) + m.ell(1500, 375, 30, 30), comment="Becken mit Ablauf")
    return m


def toilet():
    m = Piece("toilet", "Toilet", kw("Toilette", "Toilet", "Inodoro", "WC", "WC"),
              kw("Stand-WC mit Spülkasten in Draufsicht, maßstäblich: hinten der Kasten, davor die Schüssel mit dem Sitz.",
                 "Floor-standing toilet with cistern in top view, to scale: the cistern behind, the bowl with its seat in front.",
                 "Inodoro de pie con cisterna en planta, a escala: detrás la cisterna, delante la taza con el asiento.",
                 "WC a pavimento con cassetta in pianta, in scala: dietro la cassetta, davanti la tazza con il sedile.",
                 "WC à poser avec réservoir vu de dessus, à l'échelle : derrière le réservoir, devant la cuvette avec l'abattant."),
              kw("Toilette, WC, Klosett, Bad, Sanitär", "toilet, WC, lavatory, bathroom, sanitary", "inodoro, váter, WC, baño, sanitario",
                 "WC, water, gabinetto, bagno, sanitari", "WC, toilettes, cuvette, salle de bains, sanitaire"),
              "Toilette 1 (SH-188): Spülkasten hinten, davor der Sitz als Ring (Ellipse), eine Fuge.", 400, 680)
    m.box(0, (500, .5), 400, 680, comment="Spülkasten")
    m.area(m.ell(200, 250, 180, 250, j=0.5) + m.ell(200, 230, 110, 160), comment="Sitz")
    return m


def vanity():
    m = Piece("vanity", "Vanity unit", kw("Waschtisch mit Unterschrank", "Vanity unit", "Lavabo con mueble", "Lavabo con mobile",
                                          "Meuble-vasque"),
              kw("Waschtisch mit Unterschrank in Draufsicht, maßstäblich: Platte mit Becken und Armatur, vorn zwei Türen.",
                 "Vanity unit in top view, to scale: top with basin and tap, two doors in front.",
                 "Lavabo con mueble en planta, a escala: encimera con lavabo y grifo, delante dos puertas.",
                 "Lavabo con mobile in pianta, in scala: piano con lavabo e rubinetto, davanti due ante.",
                 "Meuble-vasque vu de dessus, à l'échelle : plan avec vasque et robinet, devant deux portes."),
              kw("Unterbauspüle, Waschtisch, Waschbecken, Unterschrank, Bad", "vanity unit, vanity, washbasin, sink cabinet, bathroom",
                 "lavabo con mueble, lavabo, baño", "lavabo con mobile, lavabo, bagno", "meuble-vasque, lavabo, vasque, salle de bains"),
              "Waschtisch mit Unterschrank (SH-188, Unterbauspüle): Platte mit Löchern für Becken und Armatur, im\n"
              "Beckenloch das Becken mit dem Ablauf als Loch (die Armatur bleibt ein Loch: in 6 cm passt keine Fuge);\n"
              "vorn zwei Türen.", 800, 500)
    m.area(m.rect(0, (60, .5), 800, 500) + m.ell(400, 250, 230, 140, j=-1) + m.rect(370, 405, 430, 470),
           comment="Platte mit Löchern für Becken und Armatur")
    m.area(m.ell(400, 250, 230, 140) + m.ell(400, 250, 22, 22), comment="Becken mit Ablauf")
    fronts(m, 0, 800, 0, (60, -.5), 2, comment="Türen")
    return m


def kitchen_sink(k):
    w = {1: 600, 2: 1000, 3: 1160}[k]
    names = {1: kw("Spüle 1", "Sink 1", "Fregadero 1", "Lavello 1", "Évier 1"),
             2: kw("Spüle 2", "Sink 2", "Fregadero 2", "Lavello 2", "Évier 2"),
             3: kw("Spüle 3", "Sink 3", "Fregadero 3", "Lavello 3", "Évier 3")}[k]
    nb = {1: kw("einem Becken", "one bowl", "una cubeta", "una vasca", "un bac"),
          2: kw("zwei Becken", "two bowls", "dos cubetas", "due vasche", "deux bacs"),
          3: kw("drei Becken", "three bowls", "tres cubetas", "tre vasche", "trois bacs")}[k]
    m = Piece(f"kitchen_sink_{k}", f"Kitchen sink {k}", names,
              kw(f"Einbauspüle mit {nb['de']} in Draufsicht, maßstäblich; auf den Unterschrank legen.",
                 f"Inset kitchen sink with {nb['en']} in top view, to scale; place it on the base cabinet.",
                 f"Fregadero encastrado con {nb['es']} en planta, a escala; colóquelo sobre el mueble bajo.",
                 f"Lavello a incasso con {nb['it']} in pianta, in scala; posizionarlo sulla base.",
                 f"Évier encastré à {nb['fr']} vu de dessus, à l'échelle ; posez-le sur le meuble bas."),
              kw("Spüle, Spülbecken, Küche, Becken, Spültisch", "sink, kitchen sink, bowl, kitchen", "fregadero, pila, cocina",
                 "lavello, lavandino, cucina", "évier, bac, cuisine"),
              f"Spüle {k} (SH-188): Rahmen mit Löchern für {nb['de']} und die Armatur, darin die Becken mit dem Ablauf als Loch\n"
              "(die Armatur bleibt ein Loch: in 5 cm passt keine Fuge).",
              w, 500)
    bowls = {1: [(80, 520)], 2: [(70, 480), (520, 930)], 3: [(60, 470), (500, 700), (730, 1100)]}[k]
    holes = []
    for x0, x1 in bowls:
        holes += m.rect(x0, 60, x1, 420)
    m.area(m.rect(0, 0, w, 500) + holes + m.rect(w / 2 - 25, 440, w / 2 + 25, 490), comment="Rahmen")
    for i, (x0, x1) in enumerate(bowls):
        m.area(m.rect((x0, 1), (60, 1), (x1, -1), (420, -1)) + m.ell((x0 + x1) / 2, 240, 22, 22), comment="Becken" if i == 0 else None)
    return m


def floor_lamp_side():
    m = Piece("floor_lamp_side", "Floor lamp side view",
              kw("Stehlampe (seitlich)", "Floor lamp (side view)", "Lámpara de pie (vista lateral)", "Lampada da terra (vista laterale)",
                 "Lampadaire (vue de côté)"),
              kw("Stehlampe in Seitenansicht für Ansichten und Schnitte, maßstäblich: flacher Fuß, dünner Stab, oben der Schirm.",
                 "Floor lamp in side view for elevations and sections, to scale: flat base, thin stem, the shade on top.",
                 "Lámpara de pie en vista lateral para alzados y secciones, a escala: base plana, vástago fino, arriba la pantalla.",
                 "Lampada da terra in vista laterale per prospetti e sezioni, in scala: base piatta, stelo sottile, in alto il paralume.",
                 "Lampadaire en vue de côté pour élévations et coupes, à l'échelle : pied plat, tige fine, en haut l'abat-jour."),
              kw("Lampe, Stehlampe, Leuchte, Seitenansicht, Ansicht, Wohnzimmer",
                 "lamp, floor lamp, standard lamp, side view, elevation, living room",
                 "lámpara, lámpara de pie, luz, vista lateral, alzado, salón",
                 "lampada, lampada da terra, luce, vista laterale, prospetto, soggiorno",
                 "lampe, lampadaire, luminaire, vue de côté, élévation, salon"),
              "Stehlampe seitlich (SH-188, Visio: „Lampe (seitlich)“): Ansicht statt Draufsicht (oben ist oben): unten der\n"
              "flache Fuß, der Stab, oben der Schirm als Trapez, je eine Fuge.", 450, 1600, size=None)
    m.box(100, 0, 350, (50, -.5), comment="Fuß")
    m.box(205, (50, .5), 245, (1250, -.5), comment="Stab")
    m.area(m.poly([(0, (1250, .5)), (450, (1250, .5)), (350, 1600), (100, 1600)]), comment="Schirm")
    return m


def lounger():
    m = Piece("lounger", "Lounger", kw("Liege", "Lounger", "Tumbona", "Lettino", "Chaise longue"),
              kw("Liege in Draufsicht, maßstäblich: Rahmen, darin die Liegefläche mit Rückenteil (oben) und Fußteil; die Größe steht in den Shape-Daten.",
                 "Lounger in top view, to scale: frame, inside it the lying surface with the backrest (top) and the foot part; the size is in the shape data.",
                 "Tumbona en planta, a escala: bastidor y dentro la superficie con el respaldo (arriba) y la parte de los pies; el tamaño está en los datos de la forma.",
                 "Lettino in pianta, in scala: telaio e all'interno il piano con lo schienale (in alto) e la parte dei piedi; le dimensioni sono nei dati della forma.",
                 "Chaise longue vue de dessus, à l'échelle : cadre et à l'intérieur la surface avec le dossier (en haut) et la partie pieds ; la taille est dans les données de la forme."),
              kw("Liegestuhl, Liege, Sonnenliege, Gartenliege, Relaxliege, Möbel",
                 "lounger, sun lounger, chaise longue, deck chair, daybed, furniture",
                 "tumbona, hamaca, chaise longue, terraza, jardín, mueble",
                 "lettino, sdraio, chaise longue, terrazza, giardino, mobile",
                 "chaise longue, transat, bain de soleil, terrasse, jardin, mobilier"),
              "Liege (SH-188, Visio: „Liegestuhl“): Rahmen mit Loch, darin die Liegefläche aus Rückenteil (oben) und\n"
              "Fußteil, je eine Fuge.", 700, 1900)
    m.area(m.rect(0, 0, 700, 1900) + m.rect(70, 70, 630, 1830), comment="Rahmen")
    m.box((70, 1), (1250, .5), (630, -1), (1830, -1), comment="Rückenteil")
    m.box((70, 1), (70, 1), (630, -1), (1250, -.5), comment="Fußteil")
    return m


def wall_tv():
    m = Piece("wall_tv", "Wall-mounted television",
              kw("Wandfernseher", "Wall-mounted TV", "Televisor de pared", "Televisore a parete", "Téléviseur mural"),
              kw("Flacher Fernseher an der Wand in Draufsicht, maßstäblich: hinten die Halterung, davor das Gerät; die Größe steht in den Shape-Daten.",
                 "Flat television on the wall in top view, to scale: the bracket behind, the set in front of it; the size is in the shape data.",
                 "Televisor plano en la pared en planta, a escala: detrás el soporte, delante el aparato; el tamaño está en los datos de la forma.",
                 "Televisore piatto a parete in pianta, in scala: dietro la staffa, davanti l'apparecchio; le dimensioni sono nei dati della forma.",
                 "Téléviseur plat au mur vu de dessus, à l'échelle : derrière le support, devant l'appareil ; la taille est dans les données de la forme."),
              kw("Fernseher, Wandfernseher, Flachbildfernseher, TV, Wandhalterung, Wohnzimmer",
                 "television, wall-mounted TV, flat screen, TV, wall bracket, living room",
                 "televisor, televisor de pared, pantalla plana, TV, soporte de pared, salón",
                 "televisore, TV a parete, schermo piatto, TV, staffa a parete, soggiorno",
                 "téléviseur, TV murale, écran plat, TV, support mural, salon"),
              "Wandfernseher (SH-188, Visio: „Fernseher“; Deutung: der zweite Fernseher neben „Fernsehgerät“, flach an\n"
              "der Wand): oben die Halterung an der Wand, davor das Gerät, eine Fuge.", 1200, 90)
    m.box(450, (50, .5), 750, 90, comment="Halterung")
    m.box(0, 0, 1200, (50, -.5), comment="Gerät")
    return m


def shower():
    m = Piece("shower", "Shower tray", kw("Dusche", "Shower", "Ducha", "Doccia", "Douche"),
              kw("Duschwanne in Draufsicht, maßstäblich: Rand, darin die Wanne mit dem Ablauf in der Mitte; die Größe steht in den Shape-Daten.",
                 "Shower tray in top view, to scale: rim, inside it the tray with the drain in the middle; the size is in the shape data.",
                 "Plato de ducha en planta, a escala: borde y dentro el plato con el desagüe en el centro; el tamaño está en los datos de la forma.",
                 "Piatto doccia in pianta, in scala: bordo e all'interno il piatto con lo scarico al centro; le dimensioni sono nei dati della forma.",
                 "Receveur de douche vu de dessus, à l'échelle : bord et à l'intérieur le receveur avec la bonde au milieu ; la taille est dans les données de la forme."),
              kw("Dusche, Duschwanne, Duschtasse, Bad, Sanitär, Badezimmer",
                 "shower, shower tray, shower base, bathroom, sanitary",
                 "ducha, plato de ducha, baño, sanitario", "doccia, piatto doccia, bagno, sanitari",
                 "douche, receveur de douche, bac à douche, salle de bains, sanitaire"),
              "Dusche (SH-188): Duschwanne, Rand mit Loch, darin die Wanne mit dem Ablauf als Loch, eine Fuge.", 900, 900)
    m.area(m.rect(0, 0, 900, 900) + m.rect(60, 60, 840, 840), comment="Rand mit Loch")
    m.area(m.rect((60, 1), (60, 1), (840, -1), (840, -1)) + m.ell(450, 450, 45, 45), comment="Wanne mit Ablauf")
    return m


def corner_bathtub():
    r2 = math.sqrt(2)
    c = 500 - 80 * r2       # the basin's front: x - y = c (the rim 80 mm wide there, 100 mm at the walls)
    sh = r2 - 1             # a corner between a straight and a 45° edge moves by (r2 - 1) joints along the straight one
    m = Piece("corner_bathtub", "Corner bathtub",
              kw("Eckbadewanne", "Corner bathtub", "Bañera de esquina", "Vasca angolare", "Baignoire d'angle"),
              kw("Eckbadewanne in Draufsicht, maßstäblich: Wände oben und links, die Vorderseite abgeschrägt, darin das Becken mit dem Ablauf; die Größe steht in den Shape-Daten.",
                 "Corner bathtub in top view, to scale: walls at the top and on the left, the front bevelled, inside the basin with the drain; the size is in the shape data.",
                 "Bañera de esquina en planta, a escala: paredes arriba y a la izquierda, el frente achaflanado y dentro la cubeta con el desagüe; el tamaño está en los datos de la forma.",
                 "Vasca angolare in pianta, in scala: pareti in alto e a sinistra, il fronte smussato e all'interno la vasca con lo scarico; le dimensioni sono nei dati della forma.",
                 "Baignoire d'angle vue de dessus, à l'échelle : murs en haut et à gauche, la façade biseautée et à l'intérieur la cuve avec la bonde ; la taille est dans les données de la forme."),
              kw("Badewanne, Eckbadewanne, Eckwanne, Wanne, Bad, Sanitär",
                 "bathtub, corner bathtub, corner bath, tub, bathroom, sanitary",
                 "bañera, bañera de esquina, bañera angular, baño, sanitario",
                 "vasca da bagno, vasca angolare, vasca, bagno, sanitari",
                 "baignoire, baignoire d'angle, baignoire angulaire, salle de bains, sanitaire"),
              "Eckbadewanne (SH-188, Visio: „Badewanne 2“; Deutung: Eckwanne für die Ecke oben links): Rand als Fünfeck mit\n"
              "abgeschrägter Vorderseite und einem Loch, darin das Becken (an der Ecke abgeschrägt) mit dem Ablauf als Loch,\n"
              "eine Fuge (an den Schrägen um 45° gemessen).", 1400, 1400)
    hole = [(100, 100), (c + 100, 100), (1300, 1300 - c), (1300, 1300), (500, 1300), (100, 900)]
    m.area(m.poly([(0, 0), (500, 0), (1400, 900), (1400, 1400), (0, 1400)]) + m.poly(hole), comment="Rand mit Loch")
    basin = [((100, 1), (100, 1)), ((c + 100, -sh), (100, 1)), ((1300, -1), (1300 - c, sh)), ((1300, -1), (1300, -1)),
             ((500, sh), (1300, -1)), ((100, 1), (900, -sh))]
    m.area(m.poly(basin) + m.ell(760, 560, 30, 30), comment="Becken mit Ablauf")
    return m


def oval_bathtub():
    m = Piece("oval_bathtub", "Oval bathtub", kw("Ovale Badewanne", "Oval bathtub", "Bañera ovalada", "Vasca ovale", "Baignoire ovale"),
              kw("Freistehende ovale Badewanne in Draufsicht, maßstäblich: Rand, darin das Becken mit dem Ablauf; die Größe steht in den Shape-Daten.",
                 "Freestanding oval bathtub in top view, to scale: rim, inside it the basin with the drain; the size is in the shape data.",
                 "Bañera ovalada exenta en planta, a escala: borde y dentro la cubeta con el desagüe; el tamaño está en los datos de la forma.",
                 "Vasca ovale freestanding in pianta, in scala: bordo e all'interno la vasca con lo scarico; le dimensioni sono nei dati della forma.",
                 "Baignoire ovale îlot vue de dessus, à l'échelle : bord et à l'intérieur la cuve avec la bonde ; la taille est dans les données de la forme."),
              kw("Badewanne, ovale Badewanne, freistehende Badewanne, Wanne, Bad, Sanitär",
                 "bathtub, oval bathtub, freestanding bathtub, tub, bathroom, sanitary",
                 "bañera, bañera ovalada, bañera exenta, baño, sanitario",
                 "vasca da bagno, vasca ovale, vasca freestanding, bagno, sanitari",
                 "baignoire, baignoire ovale, baignoire îlot, salle de bains, sanitaire"),
              "Ovale Badewanne (SH-188): Rand als Ellipse mit elliptischem Loch, darin das Becken mit dem Ablauf als Loch,\n"
              "eine Fuge.", 1800, 850)
    m.area(m.ell(900, 425, 900, 425) + m.ell(900, 425, 770, 315, j=-1), comment="Rand mit Loch")
    m.area(m.ell(900, 425, 770, 315) + m.ell(1420, 425, 30, 30), comment="Becken mit Ablauf")
    return m


def wall_hung_toilet():
    m = Piece("wall_hung_toilet", "Wall-hung toilet", kw("Wand-WC", "Wall-hung toilet", "Inodoro suspendido", "WC sospeso", "WC suspendu"),
              kw("Wandhängendes WC ohne sichtbaren Spülkasten in Draufsicht, maßstäblich: hinten die Betätigungsplatte an der Wand, davor die Schüssel mit dem Sitz.",
                 "Wall-hung toilet without a visible cistern in top view, to scale: the flush plate on the wall behind, the bowl with its seat in front.",
                 "Inodoro suspendido sin cisterna vista en planta, a escala: detrás el pulsador en la pared, delante la taza con el asiento.",
                 "WC sospeso senza cassetta a vista in pianta, in scala: dietro la placca di comando a parete, davanti la tazza con il sedile.",
                 "WC suspendu sans réservoir apparent vu de dessus, à l'échelle : derrière la plaque de commande au mur, devant la cuvette avec l'abattant."),
              kw("Toilette, WC, Wand-WC, Hänge-WC, Bad, Sanitär",
                 "toilet, WC, wall-hung toilet, wall-mounted toilet, bathroom, sanitary",
                 "inodoro, WC, inodoro suspendido, baño, sanitario",
                 "WC, vaso sospeso, WC sospeso, bagno, sanitari",
                 "WC, toilettes, WC suspendu, cuvette suspendue, salle de bains, sanitaire"),
              "Wand-WC (SH-188, Visio: „Toilette 2“; Deutung: wandhängend, Spülkasten in der Wand): hinten die flache\n"
              "Betätigungsplatte, davor die Schüssel mit Sitz (eine Ellipse, hinten an der Wand gerade abgeschnitten) mit\n"
              "der Öffnung als Loch, eine Fuge.", 360, 540)
    m.box(80, (480, 1), 280, 540, comment="Betätigungsplatte")
    a = math.degrees(math.asin((480 - 280) / 280))  # where the ellipse meets the back edge (y = 480)
    start = at(m, 180, 280, 180, 280, 180 - a)
    bowl = [moveto(*start)] + arc(m, 180, 280, 180, 280, 180 - a, 360 + a) + [lineto(*start)]
    m.area(bowl + m.ell(180, 250, 105, 150), comment="Schüssel mit Sitz")
    return m


def bidet():
    m = Piece("bidet", "Bidet", kw("Bidet", "Bidet", "Bidé", "Bidet", "Bidet"),
              kw("Stand-Bidet in Draufsicht, maßstäblich: Rand mit dem Becken und dem Ablauf, hinten die Armatur.",
                 "Floor-standing bidet in top view, to scale: rim with the bowl and the drain, the tap at the back.",
                 "Bidé de pie en planta, a escala: borde con la cubeta y el desagüe, detrás el grifo.",
                 "Bidet a pavimento in pianta, in scala: bordo con la vasca e lo scarico, dietro il rubinetto.",
                 "Bidet à poser vu de dessus, à l'échelle : bord avec la cuvette et la bonde, derrière le robinet."),
              kw("Bidet, Sitzwaschbecken, Bad, Sanitär, Badezimmer", "bidet, bathroom, sanitary, washbasin",
                 "bidé, baño, sanitario, cuarto de baño", "bidet, bagno, sanitari, sanitario", "bidet, salle de bains, sanitaire"),
              "Bidet (SH-188): Rand (hinten gerade, vorn eine halbe Ellipse) mit Löchern für Becken und Armatur, darin das\n"
              "Becken mit dem Ablauf als Loch und die runde Armatur, je eine Fuge.", 360, 560)
    m.area(d_outline(m, 30, 330, 560, 280, 180, 180, 280) + m.ell(180, 240, 120, 170, j=-1) + m.ell(180, 500, 20, 20, j=-1),
           comment="Rand")
    m.area(m.ell(180, 240, 120, 170) + m.ell(180, 200, 22, 22), comment="Becken mit Ablauf")
    m.area(m.ell(180, 500, 20, 20), comment="Armatur")
    return m


def pedestal_basin(k):
    if k == 1:
        names = kw("Rundes Standwaschbecken", "Round pedestal basin", "Lavabo de pie redondo", "Lavabo a colonna tondo",
                   "Lavabo sur colonne rond")
        what = kw("vorn rund", "rounded at the front", "redondeado por delante", "arrotondato sul davanti", "arrondi à l'avant")
        w, h = 550, 460
    else:
        names = kw("Eckiges Standwaschbecken", "Rectangular pedestal basin", "Lavabo de pie rectangular", "Lavabo a colonna rettangolare",
                   "Lavabo sur colonne rectangulaire")
        what = kw("eckig", "rectangular", "rectangular", "rettangolare", "rectangulaire")
        w, h = 650, 480
    m = Piece(f"pedestal_basin_{k}", names["en"], names,
              kw(f"Waschbecken auf einer Säule, {what['de']}, in Draufsicht, maßstäblich: Rand mit dem Becken und dem Ablauf, hinten die Armatur; die Größe steht in den Shape-Daten.",
                 f"Washbasin on a pedestal, {what['en']}, in top view, to scale: rim with the bowl and the drain, the tap at the back; the size is in the shape data.",
                 f"Lavabo sobre pedestal, {what['es']}, en planta, a escala: borde con la cubeta y el desagüe, detrás el grifo; el tamaño está en los datos de la forma.",
                 f"Lavabo su colonna, {what['it']}, in pianta, in scala: bordo con la vasca e lo scarico, dietro il rubinetto; le dimensioni sono nei dati della forma.",
                 f"Lavabo sur colonne, {what['fr']}, vu de dessus, à l'échelle : bord avec la vasque et la bonde, derrière le robinet ; la taille est dans les données de la forme."),
              kw("Waschbecken, Standwaschbecken, Säulenwaschbecken, Handwaschbecken, Bad, Sanitär",
                 "washbasin, pedestal basin, pedestal sink, basin, bathroom, sanitary",
                 "lavabo, lavabo de pie, lavabo con pedestal, baño, sanitario",
                 "lavabo, lavabo a colonna, lavandino, bagno, sanitari",
                 "lavabo, lavabo sur colonne, lavabo sur pied, salle de bains, sanitaire"),
              f"{names['de']} (SH-188, Visio: „Bodenstehende Spüle{'' if k == 1 else ' 2'}“; Deutung: Waschbecken auf Säule): Rand"
              + (" (hinten gerade, vorn eine halbe Ellipse)" if k == 1 else " (vorn die Ecken gebrochen)") + "\n"
              "mit Löchern für Becken und Armatur, darin das Becken mit dem Ablauf als Loch und die runde Armatur, je eine Fuge.",
              w, h)
    if k == 1:
        rim = d_outline(m, 0, 550, 460, 230, 275, 275, 230)
        basin, hole = m.ell(275, 180, 200, 105), m.ell(275, 180, 200, 105, j=-1)
        drain, tap = (275, 170), (275, 392)
    else:
        rim = m.poly([(0, 60), (60, 0), (590, 0), (650, 60), (650, 480), (0, 480)])
        basin, hole = m.rect(80, 80, 570, 290), m.rect((80, -1), (80, -1), (570, 1), (290, 1))
        drain, tap = (325, 185), (325, 410)
    m.area(rim + hole + m.ell(*tap, 20, 20, j=-1), comment="Rand")
    m.area(basin + m.ell(*drain, 20, 20), comment="Becken mit Ablauf")
    m.area(m.ell(*tap, 20, 20), comment="Armatur")
    return m

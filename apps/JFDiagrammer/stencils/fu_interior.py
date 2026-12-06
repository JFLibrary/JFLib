#!/usr/bin/env python3
# fu_interior.py -- (JD46) the new shapes of SH-188 Innen (lamps, sanitary objects, kitchen sinks, a lounger)
# in top view, real size; written by make_furnishing.py.  Own drawings of generally common things in the
# look of the P2 furniture (fu_common.py); the rest of SH-188 are copies of the P2 masters.
#
# Sanitary objects here are furniture-like top views (Visio-Design rows of SH-188); the symbols after
# the standard (SH-205) are another stage's.

from fu_common import Piece, fronts
from make_furniture import kw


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
              "Waschtisch mit Unterschrank (SH-188, Unterbauspüle): Platte mit Löchern für Becken und Armatur, darin die\n"
              "Teile, das Becken mit dem Ablauf als Loch; vorn zwei Türen.", 800, 500)
    m.area(m.rect(0, (60, .5), 800, 500) + m.ell(400, 250, 230, 140, j=-1) + m.rect(370, 405, 430, 470), comment="Platte")
    m.area(m.ell(400, 250, 230, 140) + m.ell(400, 250, 22, 22), comment="Becken mit Ablauf")
    m.box((370, 1), (405, 1), (430, -1), (470, -1), comment="Armatur")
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
              f"Spüle {k} (SH-188): Rahmen mit Löchern für {nb['de']} und die Armatur, darin die Becken mit dem Ablauf als Loch.",
              w, 500)
    bowls = {1: [(80, 520)], 2: [(70, 480), (520, 930)], 3: [(60, 470), (500, 700), (730, 1100)]}[k]
    holes = []
    for x0, x1 in bowls:
        holes += m.rect(x0, 60, x1, 420)
    m.area(m.rect(0, 0, w, 500) + holes + m.rect(w / 2 - 25, 440, w / 2 + 25, 490), comment="Rahmen")
    for i, (x0, x1) in enumerate(bowls):
        m.area(m.rect((x0, 1), (60, 1), (x1, -1), (420, -1)) + m.ell((x0 + x1) / 2, 240, 22, 22), comment="Becken" if i == 0 else None)
    m.box((w / 2 - 25, 1), (440, 1), (w / 2 + 25, -1), (490, -1), comment="Armatur")
    return m

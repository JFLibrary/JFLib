# sym_recreation.py -- (JD48) SH-216 Freizeitanlagen, first part (the probe sheet): pictogram tiles of recreation maps.
#
# A tile (dcommon.tile): a square field of 10 mm in the variant colour of the design, the pictogram in the design's
# light colour as the part Pictogram (Visio's are black tiles; here the design colours them, as SH-274 and SH-189).
# Own pictograms (the user's decision: no tracing of ISO 7001/7010): plain, angular, every surface a figure of its
# own beside the others with a joint (about 0.03 of the field), small inner forms as holes, arcs only for round
# things; built with the items of bld_common/sym_poi2.py (poly, rect, disc, stroke, drop, zigzag ...), coordinates
# in fractions of the field (y up), the motive within about 0.12 .. 0.88.  Surfaces of one pictogram must not overlap:
# the part is one shape, its sections are filled together even-odd.

import sym_poi2 as P2
from dcommon import kw, tile


def campground():
    tent = P2.poly([(0.13, 0.2), (0.43, 0.2), (0.5, 0.43), (0.57, 0.2), (0.87, 0.2), (0.5, 0.8)], com="Zelt mit Eingang")
    ground = P2.rect(0.1, 0.12, 0.9, 0.17, com="Boden")
    return tile("rec_campground", "Map campground",
                kw("Campingplatz", "Campground", "Camping", "Campeggio", "Camping"),
                kw("Zeltplatz", "a campsite for tents", "zona de acampada", "area per tende", "terrain de camping"),
                kw("Campingplatz, Zelt, Zelten, Camping", "campground, tent, camping, campsite", "camping, tienda, acampar",
                   "campeggio, tenda, camping", "camping, tente, campement"),
                "Campingplatz (SH-216, JD48): Zelt mit Eingang auf einem Boden (eigenes Zeichen).", [tent, ground])


def campfire():
    flame = P2.poly([(0.5, 0.86), (0.36, 0.62), (0.34, 0.5), (0.39, 0.41), (0.5, 0.37), (0.61, 0.41), (0.66, 0.5), (0.64, 0.62)],
                    [[(0.5, 0.66), (0.44, 0.53), (0.46, 0.46), (0.5, 0.44), (0.54, 0.46), (0.56, 0.53)]], com="Flamme mit innerer Flamme als Loch")
    logs = [P2.rect(0.18, 0.13, 0.82, 0.2, com="Holzscheite, nebeneinander"), P2.rect(0.25, 0.23, 0.75, 0.3)]
    return tile("rec_campfire", "Map campfire",
                kw("Lagerfeuer", "Campfire", "Hoguera", "Falò", "Feu de camp"),
                kw("Feuerstelle", "a fireplace", "zona de fuego", "punto fuoco", "foyer"),
                kw("Lagerfeuer, Feuerstelle, Grillplatz, Feuer", "campfire, fireplace, fire pit, fire", "hoguera, fogata, fuego",
                   "falò, focolare, fuoco", "feu de camp, foyer, feu"),
                "Lagerfeuer (SH-216, JD48): Flamme (innen ausgespart) über Holzscheiten (eigenes Zeichen).", [flame] + logs)


def hiking():
    head = P2.disc(0.56, 0.79, 0.07, "Kopf")
    torso = P2.poly([(0.48, 0.42), (0.6, 0.42), (0.64, 0.68), (0.5, 0.68)], com="Rumpf")
    pack = P2.poly([(0.36, 0.48), (0.46, 0.48), (0.48, 0.66), (0.38, 0.66)], com="Rucksack")
    leg1 = P2.stroke([(0.505, 0.39), (0.45, 0.26), (0.39, 0.13)], 0.07)
    leg1["com"] = "Beine"
    leg2 = P2.stroke([(0.595, 0.39), (0.64, 0.26), (0.67, 0.13)], 0.07)
    stick = P2.stroke([(0.79, 0.6), (0.84, 0.13)], 0.04)
    stick["com"] = "Wanderstock"
    arm = P2.stroke([(0.67, 0.6), (0.72, 0.52)], 0.055)
    return tile("rec_hiking", "Map hiking",
                kw("Wandern", "Hiking", "Senderismo", "Escursionismo", "Randonnée"),
                kw("Wanderweg", "a hiking trail", "sendero", "sentiero", "sentier de randonnée"),
                kw("Wandern, Wanderweg, Wanderer, Rucksack", "hiking, trail, hiker, backpack", "senderismo, sendero, excursionista",
                   "escursionismo, sentiero, escursionista", "randonnée, sentier, randonneur"),
                "Wandern (SH-216, JD48): Wanderer mit Rucksack und Stock, im Schritt (eigenes Zeichen).",
                [head, torso, pack, leg1, leg2, stick, arm])


def swimming():
    head = P2.disc(0.32, 0.6, 0.075, "Kopf")
    body = P2.stroke([(0.42, 0.53), (0.6, 0.6), (0.76, 0.7)], 0.075)
    body["com"] = "Körper und Arm"
    waves = [P2.zigzag(0.12, 0.88, 0.36, 0.06, 0.05, 5, "Wellen"), P2.zigzag(0.12, 0.88, 0.2, 0.06, 0.05, 5)]
    return tile("rec_swimming", "Map swimming",
                kw("Schwimmen", "Swimming", "Natación", "Nuoto", "Baignade"),
                kw("Badestelle oder Schwimmbad", "a place to swim or a pool", "zona de baño o piscina", "zona balneabile o piscina",
                   "baignade ou piscine"),
                kw("Schwimmen, Baden, Badestelle, Schwimmbad", "swimming, bathing, pool, beach", "natación, baño, piscina", "nuoto, bagno, piscina",
                   "baignade, natation, piscine"),
                "Schwimmen (SH-216, JD48): Schwimmer über zwei Wellen (eigenes Zeichen).", [head, body] + waves)


SYMBOLS = [campground(), campfire(), hiking(), swimming()]

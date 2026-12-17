# sym_recreation2.py -- (JD48) SH-216 Freizeitanlagen, the rest after the probe sheet (sym_recreation.py): 24 tiles.
#
# Tiles as in the first part (dcommon.tile): the field of 10 mm in the variant colour, the own pictogram in the light
# colour, plain and angular, every surface beside the others with a joint (about 0.03 of the field), small inner forms
# as holes, coordinates in fractions of the field (y up), the motive within about 0.12 .. 0.88.  Surfaces of one
# pictogram must not overlap (the part is one shape, its sections are filled together even-odd); where one thing lies
# before another (the rider's leg before the horse, the kayak before its paddle and the paddle before the kayaker) the
# one behind is cut back around it with a joint (sym_poi2.cut).
#
# Figures are drawn as the hiker of the first part (figure()): a round head, the torso a bar of 0.12, legs 0.07 and
# arms 0.055 as bent bars, each with a joint to the torso.  The toilets take the standing man and woman of SH-274
# (make_signs.person, sym_poi2.man), the parking tile the P of SH-274, drinking water the motive of SH-189; the shower
# follows SH-E08's safety shower (pipe from the wall, shower head, water).

import math

import sym_poi2 as P2
from common import arc_pts, box  # bld_common/common.py
from dcommon import kw, tile

G = P2.GAP                                    # the joint between surfaces
HEAD, TORSO, LEG, ARM = 0.07, 0.12, 0.07, 0.055   # the figure of rec_hiking: head radius, widths of torso, legs, arms


# ------------------------------------------------------------------------------- helpers

def unit(a, b):
    d = math.dist(a, b)
    return ((b[0] - a[0]) / d, (b[1] - a[1]) / d)


def _half(pts, c, nrm, off):
    """the part of a polygon with (p - c).nrm >= off (Sutherland-Hodgman)"""
    def d(p):
        return (p[0] - c[0]) * nrm[0] + (p[1] - c[1]) * nrm[1] - off
    out = []
    for i, a in enumerate(pts):
        b = pts[(i + 1) % len(pts)]
        da, db = d(a), d(b)
        if da >= 0:
            out.append(a)
        if (da >= 0) != (db >= 0):
            t = da / (da - db)
            out.append((a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])))
    return out


def keep(it, c, nrm, off):
    """a poly item cut back to the side (p - c).nrm >= off"""
    holes = [h for h in (_half(h, c, nrm, off) for h in it["holes"]) if len(h) >= 3]
    return P2.poly(_half(it["pts"], c, nrm, off), holes, it["com"])


def ell(cx, cy, rx, ry, rot=0.0, k=36):
    """the corners of an ellipse turned by rot degrees"""
    a = math.radians(rot)
    ca, sa = math.cos(a), math.sin(a)
    out = []
    for i in range(k):
        t = 2 * math.pi * i / k
        x, y = rx * math.cos(t), ry * math.sin(t)
        out.append((cx + x * ca - y * sa, cy + x * sa + y * ca))
    return out


def pointed(pts, w, tip, com=None):
    """a stroke (sym_poi2.stroke) whose last end runs out to a point `tip` beyond its last point"""
    s = P2.stroke(pts, w, com)
    k = len(pts)
    return P2.poly(s["pts"][:k] + [tip] + s["pts"][k:], com=com)


def figure(hip, sh, legs=(), arms=(), lw=LEG, aw=ARM):
    """a figure in the manner of the hiker (rec_hiking): the torso a bar from hip to shoulder, the head on its axis with
    a joint of 0.04; legs (polylines from about the hip) cut back to a joint below the torso, arms (side +1 left / -1
    right of the axis looking from hip to shoulder, polylines from about the shoulder) cut back to a joint beside it; a
    leg given as (side, points) is cut back beside the torso like an arm (a thigh that leaves the torso forwards)"""
    u = unit(hip, sh)
    nr = (-u[1], u[0])
    out = [P2.disc(sh[0] + u[0] * (0.04 + HEAD), sh[1] + u[1] * (0.04 + HEAD), HEAD, "Kopf"), P2.stroke([hip, sh], TORSO, "Rumpf")]
    for i, leg in enumerate(legs):
        it = P2.stroke(leg[1] if isinstance(leg, tuple) else leg, lw, "Beine" if i == 0 else None)
        if isinstance(leg, tuple):
            out.append(keep(it, hip, (nr[0] * leg[0], nr[1] * leg[0]), TORSO / 2 + G))
        else:
            out.append(keep(it, hip, (-u[0], -u[1]), G))
    for i, (side, pts) in enumerate(arms):
        out.append(keep(P2.stroke(pts, aw, "Arme" if i == 0 else None), sh, (nr[0] * side, nr[1] * side), TORSO / 2 + G))
    return out


def waves(y, com="Welle", x0=0.12, x1=0.88, k=5):
    return P2.zigzag(x0, x1, y, 0.04, 0.045, k, com)


def woman(cx, y0, s):
    """the standing woman of make_signs.person("women") as items, feet at (cx, y0), scaled by s (sym_poi2.man is the man)"""
    def f(x, y):
        return (cx + x * s, y0 + y * s)
    dress = [f(-0.1, 0.51), f(0.1, 0.51), f(0.08, 0.37), f(0.16, 0.14), f(-0.16, 0.14), f(-0.08, 0.37)]
    return [P2.disc(cx, y0 + 0.625 * s, 0.075 * s, "Kopf"), P2.poly(dress, com="Kleid"),
            P2.rect(*f(-0.06, 0.0), *f(-0.015, 0.11), com="Beine"), P2.rect(*f(0.015, 0.0), *f(0.06, 0.11)),
            P2.rect(*f(-0.2, 0.27), *f(-0.145, 0.51), com="Arme"), P2.rect(*f(0.145, 0.27), *f(0.2, 0.51))]


# ------------------------------------------------------------------------------- the tiles

def restroom():
    s, y0 = 0.85, 0.2
    return tile("rec_restroom", "Map restroom",
                kw("Toiletten", "Toilets", "Aseos", "Servizi igienici", "Toilettes"),
                kw("öffentliche Toiletten für Damen und Herren", "public toilets for women and men", "aseos públicos de señoras y caballeros",
                   "servizi igienici pubblici per donne e uomini", "toilettes publiques pour femmes et hommes"),
                kw("Toiletten, WC, Toilette, Damen, Herren, Sanitär", "toilets, restrooms, WC, toilet, ladies, gentlemen",
                   "aseos, servicios, baño, WC, señoras, caballeros", "servizi igienici, bagni, toilette, WC, donne, uomini",
                   "toilettes, WC, sanitaires, dames, hommes"),
                "Toiletten (SH-216, JD48; Visio: Restroom): Herr und Dame nach den Piktogrammen von SH-274 (sym_poi2.man,\n"
                "make_signs.person) nebeneinander (eigenes Zeichen).",
                P2.man(0.3, y0, s) + woman(0.7, y0, s))


def parking():
    return tile("rec_parking", "Map parking",
                kw("Parkplatz", "Parking", "Aparcamiento", "Parcheggio", "Parking"),
                kw("Parkplatz für Autos", "a car park", "aparcamiento de coches", "parcheggio per auto", "parking pour voitures"),
                kw("Parkplatz, Parken, Parkhaus, P", "parking, car park, parking lot, P", "aparcamiento, parking, estacionamiento, P",
                   "parcheggio, posteggio, P", "parking, stationnement, P"),
                "Parkplatz (SH-216, JD48): das eckige P von SH-274 (sym_poi2.P_letter), der Bauch als Loch (eigenes Zeichen).",
                P2.P_letter())


def drinking_water():
    tap = [(0.15, 0.86), (0.21, 0.86), (0.21, 0.78), (0.58, 0.78), (0.64, 0.72), (0.64, 0.62), (0.56, 0.62), (0.56, 0.7), (0.21, 0.7),
           (0.21, 0.62), (0.15, 0.62)]
    return tile("rec_drinking_water", "Map drinking water",
                kw("Trinkwasser", "Drinking water", "Agua potable", "Acqua potabile", "Eau potable"),
                kw("Trinkwasserstelle", "a drinking water point", "punto de agua potable", "punto di acqua potabile", "point d'eau potable"),
                kw("Trinkwasser, Trinkbrunnen, Wasserhahn, Wasser", "drinking water, potable water, drinking fountain, tap, water",
                   "agua potable, fuente, grifo, agua", "acqua potabile, fontanella, rubinetto, acqua", "eau potable, fontaine, robinet, eau"),
                "Trinkwasser (SH-216, JD48; Visio: Potable water): Wasserhahn an der Wand, Griff, Tropfen und Glas mit Wasser wie\n"
                "sym_poi2.drinking_water (SH-189), je mit Fuge (eigenes Zeichen).",
                [P2.poly(tap, com="Wasserhahn"), P2.rect(0.33, 0.81, 0.47, 0.86, com="Griff"), P2.drop(0.6, 0.5, 0.04, "Tropfen"),
                 P2.poly(P2.tumbler(0.42, 0.78, 0.42, 0.15, 0.03, 0.3), com="Glas mit Wasser")])


def scuba_diving():
    tank = arc_pts(0.55, 0.565, 0.035, 0.035, -90, 90, 6) + arc_pts(0.37, 0.565, 0.035, 0.035, 90, 270, 6)
    diver = [P2.disc(0.22, 0.46, HEAD, "Kopf"), P2.stroke([(0.33, 0.44), (0.58, 0.44)], TORSO, "Rumpf"),
             P2.poly(tank, com="Pressluftflasche"),
             P2.poly([(0.61, 0.455), (0.75, 0.485), (0.87, 0.5), (0.87, 0.6), (0.75, 0.555), (0.61, 0.525)], com="Beine mit Flossen"),
             P2.poly([(0.61, 0.355), (0.75, 0.325), (0.87, 0.28), (0.87, 0.38), (0.75, 0.395), (0.61, 0.425)])]
    bubbles = [P2.disc(0.15, 0.6, 0.025, "Luftblasen"), P2.disc(0.19, 0.68, 0.03)]
    return tile("rec_scuba_diving", "Map scuba diving",
                kw("Tauchen", "Scuba diving", "Buceo", "Immersioni", "Plongée"),
                kw("Tauchplatz", "a diving site", "zona de buceo", "punto di immersione", "site de plongée"),
                kw("Tauchen, Gerätetauchen, Taucher, Tauchplatz", "scuba diving, diving, diver, dive site", "buceo, submarinismo, buzo",
                   "immersioni, subacquea, sub", "plongée, plongée sous-marine, plongeur"),
                "Tauchen (SH-216, JD48; Visio: SCUBA diving): Taucher mit Pressluftflasche, die Beine in Flossen, schräg abwärts\n"
                "unter der Wasseroberfläche, Luftblasen über dem Kopf (eigenes Zeichen).",
                P2.xf(diver, rot=12, c=(0.5, 0.45), dy=0.01) + bubbles + [waves(0.8, "Wasseroberfläche")])


def skating():
    boot = [(0.28, 0.36), (0.8, 0.36), (0.8, 0.45), (0.74, 0.5), (0.58, 0.54), (0.55, 0.84), (0.3, 0.84), (0.3, 0.6), (0.28, 0.55)]
    laces = [box(0.45, y, 0.51, y + 0.035) for y in (0.6, 0.67, 0.74)]
    blade = [(0.2, 0.16), (0.82, 0.16), (0.86, 0.2), (0.86, 0.25), (0.82, 0.21), (0.73, 0.21), (0.73, 0.33), (0.66, 0.33), (0.66, 0.21),
             (0.42, 0.21), (0.42, 0.33), (0.35, 0.33), (0.35, 0.21), (0.2, 0.21)]
    return tile("rec_skating", "Map skating",
                kw("Eis- und Rollschuhlauf", "Skating", "Patinaje", "Pattinaggio", "Patinage"),
                kw("Eisbahn oder Rollschuhbahn", "an ice rink or a skating rink", "pista de hielo o de patinaje",
                   "pista di pattinaggio su ghiaccio o a rotelle", "patinoire ou piste de roller"),
                kw("Eislaufen, Schlittschuh, Rollschuh, Inlineskates, Eisbahn", "skating, ice skating, roller skating, inline skating, rink",
                   "patinaje, patines, pista de hielo, patinaje sobre ruedas", "pattinaggio, pattini, pista, pattini a rotelle",
                   "patinage, patins, patinoire, roller"),
                "Eis- und Rollschuhlauf (SH-216, JD48; Visio: Skating): Schlittschuh von der Seite, die Schnürung als Löcher, die\n"
                "Kufe mit zwei Stützen darunter mit Fuge (eigenes Zeichen).",
                [P2.poly(boot, laces, "Stiefel, Schnürung als Löcher"), P2.poly(blade, com="Kufe mit Stützen")])


def motorhome():
    yb, w1, w2, ra = 0.3, 0.3, 0.68, 0.1
    body = ([(0.12, yb)] + arc_pts(w1, yb, ra, ra, 180, 0, 10) + arc_pts(w2, yb, ra, ra, 180, 0, 10)
            + [(0.88, yb), (0.88, 0.43), (0.84, 0.48), (0.79, 0.59), (0.86, 0.63), (0.86, 0.76), (0.82, 0.8), (0.12, 0.8)])
    win = [[(0.71, 0.48), (0.8, 0.48), (0.76, 0.56), (0.71, 0.56)], box(0.18, 0.56, 0.32, 0.68), box(0.46, 0.56, 0.6, 0.68)]
    return tile("rec_motorhome", "Map motorhome",
                kw("Wohnmobil", "Motorhome", "Autocaravana", "Camper", "Camping-car"),
                kw("Stellplatz für Wohnmobile", "a motorhome pitch", "área de autocaravanas", "area di sosta camper", "aire de camping-cars"),
                kw("Wohnmobil, Reisemobil, Stellplatz, Camping", "motorhome, RV, camper van, recreational vehicle", "autocaravana, caravana, camper",
                   "camper, autocaravan, area di sosta", "camping-car, autocaravane, aire de service"),
                "Wohnmobil (SH-216, JD48; Visio: RV): Wohnmobil mit Alkoven von der Seite, Fenster als Löcher, zwei Räder (eigenes\n"
                "Zeichen).",
                [P2.poly(body, win, "Aufbau mit Alkoven, Fenster als Löcher"), P2.disc(w1, yb, 0.075, "Räder"), P2.disc(w2, yb, 0.075)])


def marina():
    return tile("rec_marina", "Map marina",
                kw("Jachthafen", "Marina", "Puerto deportivo", "Porto turistico", "Port de plaisance"),
                kw("Hafen für Sportboote", "a harbour for pleasure boats", "puerto para embarcaciones de recreo",
                   "porto per imbarcazioni da diporto", "port pour bateaux de plaisance"),
                kw("Jachthafen, Yachthafen, Sportboothafen, Segelboot, Hafen", "marina, yacht harbour, sailing boat, harbour",
                   "puerto deportivo, velero, puerto", "porto turistico, darsena, barca a vela", "port de plaisance, voilier, port"),
                "Jachthafen (SH-216, JD48; Visio: Marina): Segelboot (Rumpf, Mast, Groß- und Vorsegel je mit Fuge) über einer\n"
                "Welle (eigenes Zeichen).",
                [P2.poly([(0.14, 0.385), (0.86, 0.385), (0.76, 0.255), (0.24, 0.255)], com="Rumpf"),
                 P2.rect(0.48, 0.415, 0.52, 0.87, com="Mast"),
                 P2.poly([(0.45, 0.415), (0.45, 0.85), (0.18, 0.415)], com="Großsegel"),
                 P2.poly([(0.55, 0.415), (0.55, 0.78), (0.8, 0.415)], com="Vorsegel"), waves(0.165)])


def snowmobile():
    track = arc_pts(0.56, 0.25, 0.07, 0.07, -90, 90, 8) + arc_pts(0.24, 0.25, 0.07, 0.07, 90, 270, 8)
    holes = [P2.circle_pts(x, 0.25, 0.028, 16) for x in (0.24, 0.4, 0.56)]
    body = [(0.18, 0.35), (0.72, 0.35), (0.86, 0.43), (0.86, 0.47), (0.64, 0.5), (0.18, 0.46)]
    ski = [(0.64, 0.14), (0.84, 0.14), (0.89, 0.19), (0.86, 0.21), (0.82, 0.18), (0.75, 0.18), (0.75, 0.32), (0.71, 0.32), (0.71, 0.18),
           (0.64, 0.18)]
    rider = figure((0.42, 0.53), (0.45, 0.7), arms=[(-1, [(0.48, 0.66), (0.62, 0.57)])])
    return tile("rec_snowmobile", "Map snowmobile",
                kw("Motorschlitten", "Snowmobile", "Moto de nieve", "Motoslitta", "Motoneige"),
                kw("Strecke für Motorschlitten", "a snowmobile trail", "pista para motos de nieve", "pista per motoslitte", "piste de motoneige"),
                kw("Motorschlitten, Schneemobil, Skidoo, Schnee", "snowmobile, snow scooter, skidoo, snow", "moto de nieve, motonieve, nieve",
                   "motoslitta, slitta a motore, neve", "motoneige, scooter des neiges, neige"),
                "Motorschlitten (SH-216, JD48; Visio: Snowmobile): Fahrer auf dem Motorschlitten von der Seite, die Raupe mit\n"
                "Rollen als Löchern, vorn die Kufe mit Strebe, je mit Fuge (eigenes Zeichen).",
                [P2.poly(track, holes, "Raupe, Rollen als Löcher"), P2.poly(body, com="Aufbau mit Sitz"), P2.poly(ski, com="Kufe mit Strebe")]
                + rider)


def supplies():
    basket = [(0.3, 0.74), (0.87, 0.74), (0.8, 0.36), (0.37, 0.36)]
    holes = [box(x, y, x + 0.09, y + 0.09) for y in (0.42, 0.56) for x in (0.42, 0.55, 0.68)]
    return tile("rec_supplies", "Map supplies",
                kw("Einkauf", "Supplies", "Provisiones", "Provviste", "Ravitaillement"),
                kw("Laden für Lebensmittel und Vorräte", "a store for food and supplies", "tienda de alimentos y provisiones",
                   "negozio di alimentari e provviste", "magasin d'alimentation et de ravitaillement"),
                kw("Einkauf, Laden, Geschäft, Vorräte, Lebensmittel, Einkaufswagen", "supplies, store, shop, groceries, provisions, shopping cart",
                   "provisiones, tienda, comercio, alimentos, carrito", "provviste, negozio, alimentari, spesa, carrello",
                   "ravitaillement, magasin, épicerie, provisions, chariot"),
                "Einkauf (SH-216, JD48; Visio: Supplies/store): Einkaufswagen von der Seite, Schiebebügel und Fahrgestell eine\n"
                "Fläche wie sym_poi2.baggage_trolley, der Korb mit Gitter als Löchern, zwei Räder (eigenes Zeichen).",
                [P2.stroke([(0.13, 0.8), (0.22, 0.8), (0.32, 0.3), (0.84, 0.3)], 0.05, "Schiebebügel und Fahrgestell"),
                 P2.poly(basket, holes, "Korb, Gitter als Löcher"), P2.disc(0.38, 0.19, 0.055, "Räder"), P2.disc(0.76, 0.19, 0.055)])


def shower():
    pipe = P2.stroke([(0.2, 0.2), (0.2, 0.84), (0.58, 0.84), (0.58, 0.74)], 0.06, "Wandrohr")
    head = P2.poly([(0.42, 0.62), (0.74, 0.62), (0.65, 0.71), (0.51, 0.71)], com="Brausekopf")
    jets = []
    for i, (xt, xb) in enumerate(((0.46, 0.38), (0.54, 0.5), (0.62, 0.62), (0.7, 0.74))):
        jets.append(P2.stroke([(xt, 0.58), (xb, 0.2)], 0.04, "Wasserstrahlen" if i == 0 else None))
    return tile("rec_shower", "Map shower",
                kw("Dusche", "Shower", "Ducha", "Doccia", "Douche"),
                kw("Duschen", "showers", "duchas", "docce", "douches"),
                kw("Dusche, Duschen, Waschhaus, Sanitär", "shower, showers, washhouse, sanitary facilities", "ducha, duchas, aseos",
                   "doccia, docce, servizi", "douche, douches, sanitaires"),
                "Dusche (SH-216, JD48): Wandrohr und Brausekopf nach der Notdusche von SH-E08 (make_escape_plan.safety_shower),\n"
                "darunter vier Wasserstrahlen, je mit Fuge (eigenes Zeichen).",
                [pipe, head] + jets)


def canoe_access():
    c, ang = (0.64, 0.5), -78.0
    a = math.radians(ang)

    def at(t):
        return (c[0] + math.cos(a) * t, c[1] + math.sin(a) * t)
    canoe = P2.poly([(0.12, 0.48), (0.2, 0.33), (0.8, 0.33), (0.88, 0.48), (0.78, 0.42), (0.22, 0.42)], com="Kanu")
    paddle = [P2.stroke([at(-0.36), at(0.04)], 0.04, "Stechpaddel, hinter dem Kanu"), P2.stroke([at(0.215), at(0.33)], 0.08)]
    man = figure((0.38, 0.46), (0.4, 0.66), arms=[(-1, [(0.42, 0.64), (0.56, 0.59)])])
    return tile("rec_canoe_access", "Map canoe access",
                kw("Kanu-Einstieg", "Canoe access", "Acceso para canoas", "Accesso canoe", "Accès canoë"),
                kw("Einstiegsstelle für Kanus", "a put-in for canoes", "punto de embarque de canoas", "punto di imbarco per canoe",
                   "point de mise à l'eau des canoës"),
                kw("Kanu, Kanadier, Einstieg, Einsetzstelle, Paddeln", "canoe, canoe access, put-in, launch, paddling",
                   "canoa, piragüismo, embarque, remo", "canoa, imbarco, pagaiare", "canoë, mise à l'eau, embarquement, pagaie"),
                "Kanu-Einstieg (SH-216, JD48; Visio: Canoe access): Paddler im Kanadier mit Stechpaddel, das Paddel hinter dem Kanu\n"
                "(Schaft darüber, Blatt darunter im Wasser), die Welle um das Blatt ausgespart (eigenes Zeichen).",
                [canoe] + paddle + man + P2.cut([waves(0.17)], c, ang, 0.04 + G))


def golf():
    green = P2.poly(ell(0.5, 0.2, 0.36, 0.07), [ell(0.42, 0.21, 0.05, 0.022)], "Grün, das Loch als Loch")
    return tile("rec_golf", "Map golf",
                kw("Golf", "Golf", "Golf", "Golf", "Golf"),
                kw("Golfplatz", "a golf course", "campo de golf", "campo da golf", "parcours de golf"),
                kw("Golf, Golfplatz, Fahne, Loch, Golfball", "golf, golf course, flag, hole, golf ball", "golf, campo de golf, bandera, hoyo",
                   "golf, campo da golf, bandiera, buca", "golf, parcours de golf, drapeau, trou"),
                "Golf (SH-216, JD48): Fahne an der Stange über dem Grün (das Loch als Loch), daneben der Ball (eigenes Zeichen).",
                [green, P2.rect(0.4, 0.3, 0.44, 0.86, com="Fahnenstange"), P2.poly([(0.47, 0.86), (0.8, 0.75), (0.47, 0.64)], com="Fahne"),
                 P2.disc(0.66, 0.36, 0.06, "Ball")])


def fishing():
    top = [(0.15, 0.33), (0.24, 0.42), (0.42, 0.48), (0.6, 0.44), (0.7, 0.35)]
    tail = [(0.86, 0.47), (0.82, 0.33), (0.86, 0.19)]
    fish = top + tail + [(x, 0.66 - y) for x, y in reversed(top[1:])]
    hook = pointed([(0.36, 0.88), (0.36, 0.6), (0.4, 0.55), (0.46, 0.55), (0.5, 0.6), (0.5, 0.64)], 0.04, (0.5, 0.7), "Haken an der Schnur")
    return tile("rec_fishing", "Map fishing",
                kw("Angeln", "Fishing", "Pesca", "Pesca", "Pêche"),
                kw("Angelplatz", "a fishing spot", "lugar de pesca", "zona di pesca", "coin de pêche"),
                kw("Angeln, Angelplatz, Fisch, Angelhaken, Fischen", "fishing, angling, fish, hook", "pesca, caña, pez, anzuelo",
                   "pesca, pescare, pesce, amo", "pêche, pêcher, poisson, hameçon"),
                "Angeln (SH-216, JD48): Fisch (das Auge als Loch) unter dem Angelhaken an der Schnur (eigenes Zeichen).",
                [P2.poly(fish, [box(0.24, 0.35, 0.28, 0.39)], "Fisch, Auge als Loch"), hook])


def downhill_skiing():
    ski = P2.xf([P2.poly([(-0.36, -0.0225), (0.3, -0.0225), (0.36, 0.02), (0.34, 0.035), (0.29, 0.0225), (-0.36, 0.0225)], com="Ski")],
                rot=-20, c=(0.0, 0.0), dx=0.5, dy=0.29)
    man = figure((0.42, 0.5), (0.52, 0.68), legs=[(-1, [(0.42, 0.5), (0.6, 0.42), (0.54, 0.345)])], arms=[(-1, [(0.55, 0.66), (0.68, 0.57)])])
    pole = P2.stroke([(0.74, 0.62), (0.8, 0.3)], 0.04, "Stock")
    return tile("rec_downhill_skiing", "Map downhill skiing",
                kw("Abfahrtslauf", "Downhill skiing", "Esquí alpino", "Sci alpino", "Ski alpin"),
                kw("Skipiste", "a ski slope", "pista de esquí", "pista da sci", "piste de ski"),
                kw("Abfahrtslauf, Ski alpin, Skifahren, Skipiste, Ski", "downhill skiing, alpine skiing, skiing, ski slope, ski",
                   "esquí alpino, esquí, pista, descenso", "sci alpino, sci, discesa, pista", "ski alpin, ski, descente, piste"),
                "Abfahrtslauf (SH-216, JD48; Visio: Downhill skiing): Skifahrer mit gebeugten Knien und Stock auf dem Ski, der schräg\n"
                "den Hang hinab zeigt (eigenes Zeichen).",
                ski + man + [pole])


def horse_riding():
    horse = [(0.2, 0.5), (0.6, 0.51), (0.69, 0.7), (0.71, 0.76), (0.745, 0.71), (0.87, 0.58), (0.85, 0.53), (0.76, 0.57), (0.71, 0.44),
             (0.7, 0.36), (0.72, 0.12), (0.67, 0.12), (0.66, 0.3), (0.63, 0.12), (0.58, 0.12), (0.6, 0.34), (0.34, 0.34), (0.33, 0.12),
             (0.28, 0.12), (0.28, 0.28), (0.24, 0.12), (0.19, 0.12), (0.2, 0.36)]
    tail = P2.stroke([(0.155, 0.47), (0.12, 0.38), (0.12, 0.24)], 0.045, "Schweif")
    rider = figure((0.44, 0.55), (0.47, 0.71), arms=[(-1, [(0.5, 0.68), (0.62, 0.6)])])
    leg = P2.stroke([(0.445, 0.52), (0.47, 0.28)], 0.065, "Bein des Reiters")
    ang = math.degrees(math.atan2(0.28 - 0.52, 0.47 - 0.445))
    return tile("rec_horse_riding", "Map horse riding",
                kw("Reiten", "Horse riding", "Equitación", "Equitazione", "Équitation"),
                kw("Reitweg oder Reitstall", "a bridleway or riding stable", "camino ecuestre o picadero", "sentiero o maneggio",
                   "chemin équestre ou centre équestre"),
                kw("Reiten, Reitweg, Pferd, Reiter, Reitstall", "horse riding, horseback riding, bridleway, horse, rider",
                   "equitación, caballo, jinete, picadero", "equitazione, cavallo, cavaliere, maneggio",
                   "équitation, cheval, cavalier, centre équestre"),
                "Reiten (SH-216, JD48; Visio: Horseback riding): Pferd im Schritt mit Schweif, darauf der Reiter, sein Bein vor\n"
                "dem Pferd (das Pferd darum ausgespart) (eigenes Zeichen).",
                P2.xf(P2.cut([P2.poly(horse, com="Pferd")], (0.455, 0.4), ang, 0.0325 + G) + [tail] + rider + [leg], dx=0.01))


def amphitheatre():
    cx, cy = 0.5, 0.4
    rows = []
    for k, (r0, r1, m) in enumerate(((0.14, 0.2, 3), (0.23, 0.29, 4), (0.32, 0.38, 5))):
        gap = math.degrees(G / ((r0 + r1) / 2))
        a0, a1 = -25.0, 205.0
        step = (a1 - a0 + gap) / m
        for i in range(m):
            rows.append(P2.sector(cx, cy, r0, r1, a0 + i * step, a0 + (i + 1) * step - gap, 10, "Sitzreihen" if k == i == 0 else None))
    return tile("rec_amphitheatre", "Map amphitheatre",
                kw("Freilichtbühne", "Amphitheatre", "Anfiteatro", "Anfiteatro", "Amphithéâtre"),
                kw("Freilichtbühne oder Amphitheater", "an open-air theatre", "teatro al aire libre", "teatro all'aperto", "théâtre de plein air"),
                kw("Freilichtbühne, Amphitheater, Freilichttheater, Bühne, Theater", "amphitheatre, amphitheater, open-air theatre, stage, theatre",
                   "anfiteatro, teatro al aire libre, escenario", "anfiteatro, teatro all'aperto, palcoscenico",
                   "amphithéâtre, théâtre de plein air, scène"),
                "Freilichtbühne (SH-216, JD48; Visio: Amphitheater): Draufsicht, drei Sitzreihen im Bogen (Ringsektoren, durch Gänge\n"
                "geteilt) um die runde Spielfläche, davor die Bühne (eigenes Zeichen).",
                rows + [P2.disc(cx, cy, 0.1, "Spielfläche"), P2.rect(0.24, 0.12, 0.76, 0.19, com="Bühne")])


def boat_launch():
    # drawn along the ramp (x along it, y across), then turned down the slope
    rig = [P2.rect(-0.42, -0.06, 0.2, 0.0, com="Rampe"), P2.disc(-0.08, 0.08, 0.05, "Rad"), P2.rect(-0.3, 0.16, 0.2, 0.2, com="Anhänger"),
           P2.poly([(-0.38, 0.37), (-0.1, 0.37), (-0.04, 0.46), (0.1, 0.46), (0.1, 0.37), (0.2, 0.37), (0.18, 0.23), (-0.24, 0.23)],
                   com="Motorboot mit Kajüte")]
    return tile("rec_boat_launch", "Map boat launch",
                kw("Slipanlage", "Boat launch", "Rampa de botadura", "Scivolo per barche", "Cale de mise à l'eau"),
                kw("Rampe zum Einsetzen von Booten", "a ramp to put boats into the water", "rampa para echar embarcaciones al agua",
                   "rampa per mettere in acqua le barche", "rampe pour mettre les bateaux à l'eau"),
                kw("Slipanlage, Slipstelle, Bootsrampe, Boot, Anhänger", "boat launch, slipway, boat ramp, boat, trailer",
                   "rampa, botadura, embarcación, remolque", "scivolo, alaggio, barca, carrello", "cale de mise à l'eau, rampe, bateau, remorque"),
                "Slipanlage (SH-216, JD48; Visio: Boat launch): Motorboot auf dem Anhänger auf der schrägen Rampe, am Fuß der Rampe\n"
                "eine Welle (eigenes Zeichen).",
                P2.xf(rig, rot=-20, c=(0.0, 0.0), dx=0.535, dy=0.36) + [waves(0.17, x0=0.66, k=2)])


def cross_country_skiing():
    ski = P2.poly([(0.12, 0.16), (0.82, 0.16), (0.88, 0.22), (0.86, 0.24), (0.8, 0.2), (0.12, 0.2)], com="Skier")
    man = figure((0.47, 0.5), (0.53, 0.7), legs=[[(0.513, 0.487), (0.62, 0.38), (0.67, 0.25)], [(0.427, 0.513), (0.37, 0.37), (0.27, 0.26)]],
                 arms=[(-1, [(0.57, 0.67), (0.7, 0.57)]), (1, [(0.49, 0.67), (0.36, 0.57)])])
    poles = [P2.stroke([(0.76, 0.62), (0.81, 0.265)], 0.04, "Stöcke"), P2.stroke([(0.31, 0.56), (0.15, 0.24)], 0.04)]
    return tile("rec_cross_country_skiing", "Map cross-country skiing",
                kw("Skilanglauf", "Cross-country skiing", "Esquí de fondo", "Sci di fondo", "Ski de fond"),
                kw("Langlaufloipe", "a cross-country ski trail", "pista de esquí de fondo", "pista di sci di fondo", "piste de ski de fond"),
                kw("Skilanglauf, Langlauf, Loipe, Ski", "cross-country skiing, Nordic skiing, ski trail, ski", "esquí de fondo, esquí nórdico, pista",
                   "sci di fondo, sci nordico, pista", "ski de fond, ski nordique, piste"),
                "Skilanglauf (SH-216, JD48): Läufer im weiten Schritt auf den Skiern, je ein Stock vorn und hinten (eigenes Zeichen).",
                [ski] + man + poles)


def climbing():
    rock = P2.poly([(0.72, 0.12), (0.88, 0.12), (0.88, 0.88), (0.79, 0.88), (0.74, 0.72), (0.8, 0.56), (0.72, 0.4), (0.76, 0.26)],
                   com="Felswand")
    man = figure((0.46, 0.42), (0.52, 0.62), legs=[[(0.503, 0.407), (0.6, 0.34), (0.63, 0.24)], [(0.417, 0.433), (0.41, 0.26), (0.4, 0.13)]],
                 arms=[(-1, [(0.57, 0.6), (0.66, 0.72), (0.68, 0.84)]), (1, [(0.47, 0.6), (0.4, 0.72), (0.42, 0.84)])])
    return tile("rec_climbing", "Map climbing",
                kw("Klettern", "Climbing", "Escalada", "Arrampicata", "Escalade"),
                kw("Kletterfelsen oder Klettergarten", "a climbing rock or crag", "zona de escalada", "falesia o palestra di roccia",
                   "site d'escalade"),
                kw("Klettern, Kletterfelsen, Klettergarten, Felsen, Bergsteigen", "climbing, rock climbing, crag, rock",
                   "escalada, roca, escalador", "arrampicata, roccia, falesia", "escalade, rocher, falaise"),
                "Klettern (SH-216, JD48): Kletterer an einer steilen Felswand, die Arme oben, ein Bein angezogen (eigenes Zeichen).",
                [rock] + man)


def kayaking():
    kayak = [P2.poly([(0.13, 0.34), (0.3, 0.27), (0.7, 0.27), (0.87, 0.34), (0.7, 0.38), (0.3, 0.38)], com="Kajak")]
    c, ang = (0.5, 0.56), 38.0
    a = math.radians(ang)
    u = (math.cos(a), math.sin(a))

    def at(t):
        return (c[0] + u[0] * t, c[1] + u[1] * t)
    paddle = [P2.stroke([at(-0.27), at(0.27)], 0.04, "Doppelpaddel"), P2.stroke([at(-0.43), at(-0.3)], 0.075),
              P2.stroke([at(0.3), at(0.43)], 0.075)]
    man = figure((0.5, 0.42), (0.5, 0.62))
    return tile("rec_kayaking", "Map kayaking",
                kw("Kajak", "Kayaking", "Kayak", "Kayak", "Kayak"),
                kw("Kajakstrecke", "a kayaking area", "zona de kayak", "zona per il kayak", "parcours de kayak"),
                kw("Kajak, Kajakfahren, Paddeln, Doppelpaddel", "kayaking, kayak, paddling, double paddle", "kayak, piragüismo, remo, pala doble",
                   "kayak, canoa, pagaia doppia", "kayak, pagaie double, canoë-kayak"),
                "Kajak (SH-216, JD48; Visio: Kayaking): Paddler im flachen Kajak, das Doppelpaddel schräg hinter dem Rumpf und vor dem\n"
                "Boot (beide darum ausgespart), darunter eine Welle (eigenes Zeichen).",
                P2.cut(kayak, c, ang, 0.0375 + G) + P2.cut(paddle, (0.5, 0.52), 90.0, TORSO / 2 + G) + man + [waves(0.17)])


def snowboarding():
    board = P2.poly([(0.18, 0.2), (0.82, 0.2), (0.86, 0.235), (0.82, 0.27), (0.18, 0.27), (0.14, 0.235)], com="Brett")
    man = figure((0.5, 0.48), (0.52, 0.68), legs=[[(0.455, 0.48), (0.37, 0.4), (0.37, 0.3)], [(0.545, 0.48), (0.63, 0.4), (0.63, 0.3)]],
                 arms=[(1, [(0.46, 0.66), (0.29, 0.61)]), (-1, [(0.58, 0.66), (0.76, 0.71)])])
    return tile("rec_snowboarding", "Map snowboarding",
                kw("Snowboarden", "Snowboarding", "Snowboard", "Snowboard", "Snowboard"),
                kw("Snowboardpiste", "a snowboard slope", "pista de snowboard", "pista da snowboard", "piste de snowboard"),
                kw("Snowboarden, Snowboard, Brett, Piste", "snowboarding, snowboard, board, slope", "snowboard, tabla, pista",
                   "snowboard, tavola, pista", "snowboard, planche, piste"),
                "Snowboarden (SH-216, JD48): Fahrer mit ausgebreiteten Armen und gebeugten Knien auf dem Brett, schräg den Hang\n"
                "hinab (eigenes Zeichen).",
                P2.xf([board] + man, rot=-15, dx=0.02, dy=0.03))


def tennis():
    c, rot = (0.42, 0.6), 35.0
    head = ell(c[0], c[1], 0.17, 0.23, rot)
    a = math.radians(rot)

    def loc(x, y):
        return (c[0] + x * math.cos(a) - y * math.sin(a), c[1] + x * math.sin(a) + y * math.cos(a))
    holes = []
    for j in range(-2, 3):
        for i in range(-1, 2):
            x, y = i * 0.07, j * 0.07
            if (abs(x) + 0.03) ** 2 / 0.13 ** 2 + (abs(y) + 0.03) ** 2 / 0.19 ** 2 <= 1:
                holes.append([loc(x - 0.025, y - 0.025), loc(x + 0.025, y - 0.025), loc(x + 0.025, y + 0.025), loc(x - 0.025, y + 0.025)])
    grip = P2.stroke([loc(0, -0.26), loc(0, -0.46)], 0.06, "Griff")
    return tile("rec_tennis", "Map tennis",
                kw("Tennis", "Tennis", "Tenis", "Tennis", "Tennis"),
                kw("Tennisplatz", "a tennis court", "pista de tenis", "campo da tennis", "court de tennis"),
                kw("Tennis, Tennisplatz, Schläger, Ball", "tennis, tennis court, racket, ball", "tenis, pista de tenis, raqueta, pelota",
                   "tennis, campo da tennis, racchetta, pallina", "tennis, court de tennis, raquette, balle"),
                "Tennis (SH-216, JD48): Schläger, die Bespannung als Löcher im Kopf, der Griff mit Fuge, daneben der Ball (eigenes\n"
                "Zeichen).",
                [P2.poly(head, holes, "Schlägerkopf, Bespannung als Löcher"), grip, P2.disc(0.74, 0.76, 0.07, "Ball")])


def volleyball():
    c, R = (0.5, 0.63), 0.21

    def seam(k, t, side):
        """a point of seam k (from the middle to the rim, bent) at t, moved by half a joint to side +1 / -1"""
        d0 = math.radians(90 + 120 * k)
        d = (math.cos(d0), math.sin(d0))
        nn = (-d[1], d[0])
        b = 0.28 * math.sin(math.pi * t)
        p = (c[0] + R * (t * d[0] + b * nn[0]), c[1] + R * (t * d[1] + b * nn[1]))
        db = 0.28 * math.pi * math.cos(math.pi * t)
        tg = (d[0] + db * nn[0], d[1] + db * nn[1])
        tl = math.hypot(*tg)
        nt = (-tg[1] / tl, tg[0] / tl)
        return (p[0] + side * nt[0] * G / 2, p[1] + side * nt[1] * G / 2)
    panels = []
    ts = [0.06 + 0.94 * i / 10 for i in range(11)]
    for k in range(3):
        m = (k + 1) % 3
        bis = math.radians(90 + 120 * k + 60)
        mid = (c[0] + math.cos(bis) * G / 2 / math.sin(math.radians(60)), c[1] + math.sin(bis) * G / 2 / math.sin(math.radians(60)))
        a_side = [seam(k, t, 1) for t in ts]
        b_side = [seam(m, t, -1) for t in ts]
        a0 = math.degrees(math.atan2(a_side[-1][1] - c[1], a_side[-1][0] - c[0]))
        a1 = math.degrees(math.atan2(b_side[-1][1] - c[1], b_side[-1][0] - c[0]))
        while a1 < a0:
            a1 += 360
        rim = arc_pts(c[0], c[1], R, R, a0, a1, 12)
        panels.append(P2.poly([mid] + a_side + rim[1:-1] + b_side[::-1], com="Ball: drei Felder" if k == 0 else None))
    net = P2.rect(0.12, 0.2, 0.88, 0.36, [box(0.16 + 0.09 * i, 0.235, 0.21 + 0.09 * i, 0.31) for i in range(8)], "Netz, Maschen als Löcher")
    return tile("rec_volleyball", "Map volleyball",
                kw("Volleyball", "Volleyball", "Voleibol", "Pallavolo", "Volley-ball"),
                kw("Volleyballfeld", "a volleyball court", "cancha de voleibol", "campo da pallavolo", "terrain de volley-ball"),
                kw("Volleyball, Beachvolleyball, Netz, Ball", "volleyball, beach volleyball, net, ball", "voleibol, vóley playa, red, balón",
                   "pallavolo, beach volley, rete, pallone", "volley-ball, beach-volley, filet, ballon"),
                "Volleyball (SH-216, JD48): Ball aus drei gebogenen Feldern mit Fugen über dem Netz (Maschen als Löcher) (eigenes\n"
                "Zeichen).",
                panels + [net])


def handball():
    man = figure((0.42, 0.44), (0.39, 0.64), legs=[[(0.465, 0.447), (0.56, 0.36), (0.54, 0.24)], [(0.375, 0.433), (0.36, 0.28), (0.3, 0.16)]],
                 arms=[(-1, [(0.45, 0.62), (0.57, 0.6)]), (1, [(0.33, 0.63), (0.26, 0.7), (0.25, 0.76)])])
    ball = P2.disc(0.22, 0.83, 0.055, "Ball")
    goal = P2.poly([(0.64, 0.12), (0.67, 0.12), (0.67, 0.42), (0.85, 0.42), (0.85, 0.12), (0.88, 0.12), (0.88, 0.45), (0.64, 0.45)],
                   com="Tor")
    mesh = []
    for j in range(4):
        for i in range(3):
            x, y = 0.73 + 0.06 * i - (0.03 if j % 2 else 0), 0.16 + 0.06 * j
            if 0.7 <= x - 0.025 and x + 0.025 <= 0.82:
                mesh.append([(x, y - 0.025), (x + 0.025, y), (x, y + 0.025), (x - 0.025, y)])
    net = P2.rect(0.7, 0.12, 0.82, 0.39, mesh, "Netz, Maschen als Löcher")
    return tile("rec_handball", "Map handball",
                kw("Handball", "Handball", "Balonmano", "Pallamano", "Handball"),
                kw("Handballfeld", "a handball court", "cancha de balonmano", "campo da pallamano", "terrain de handball"),
                kw("Handball, Ballspiel, Tor, Wurf", "handball, team handball, ball game, goal", "balonmano, juego de pelota, portería",
                   "pallamano, gioco con la palla, porta", "handball, jeu de ballon, but"),
                "Handball (SH-216, JD48; Visio: Racquetball, hier als Handball gedeutet): Spieler im Sprungwurf, der Ball über dem\n"
                "Kopf, rechts das Tor mit Netz (Maschen als Löcher) (eigenes Zeichen).",
                man + [ball, goal, net])


SYMBOLS = [restroom(), parking(), drinking_water(), scuba_diving(), skating(), motorhome(), marina(), snowmobile(), supplies(), shower(),
           canoe_access(), golf(), fishing(), downhill_skiing(), horse_riding(), amphitheatre(), boat_launch(), cross_country_skiing(),
           climbing(), kayaking(), snowboarding(), tennis(), volleyball(), handball()]

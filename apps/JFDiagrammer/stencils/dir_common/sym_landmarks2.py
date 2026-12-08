# sym_landmarks2.py -- (JD48) SH-217 Markante Gebäude, the rest after the probe sheet (sym_landmarks.py): buildings,
# vehicles, trees and waters as 3-D symbols in the oblique view of JD37 (symbols/draw3d.py), drawn by landmark() of
# the first part (14 x 10.5 mm, the name under the symbol, a yellow handle moves it; colour: 100 buildings, 101 nature
# and water, 102 traffic, 104 public buildings, 105 commerce, 106 industry).
#
# One scale for the buildings: the front faces stand on the ground line y = 40 of the 64 x 48 grid (as in the first
# part), a storey is about 7 units, windows about 4 x 4.5, doors 5 x 8.  Bodies are planned on the ground (x to the
# right, z into the depth, h up) and drawn with P(); the faces of one tone that follow each other touch but never
# overlap (Visio fills them even-odd).

import math

from draw3d import box, prism, poly, rect, circle, line, path, ellipse, fmt
from dcommon import kw
from sym_landmarks import landmark

G = 40.0                      # the ground line of the front faces


def P(x, z, h=0.0):
    """a point of the plan (x to the right, z into the depth) at height h, in the oblique view"""
    return (x + z, G - h - z)


def blk(x, z, w, d, h, h0=0.0, **roles):
    """a box on the plan x .. x+w, z .. z+d from height h0 to h0+h (front, top and right face)"""
    fx, fy = P(x, z, h0 + h)
    return box(fx, fy, w, h, d, **roles)


def flat(plan, h, role, **k):
    """a figure lying flat at height h (plan points)"""
    return poly([P(x, z, h) for x, z in plan], role, **k)


def oval(cx, cz, rx, rz, n=48):
    """an ellipse of the plan as points"""
    return [(cx + rx * math.cos(2 * math.pi * i / n), cz + rz * math.sin(2 * math.pi * i / n)) for i in range(n)]


def side_quad(xr, z0, dz, y, hh, role="deep", stroke=False, width=None):
    """a window on the right face of a box whose front edge is at x = xr: depth z0 .. z0+dz, y .. y+hh at the front"""
    return poly([(xr + z0, y - z0), (xr + z0 + dz, y - z0 - dz), (xr + z0 + dz, y + hh - z0 - dz), (xr + z0, y + hh - z0)],
                role, stroke=stroke, width=width)


def grid(x0, y0, cols, rows, w, h, gx, gy, role="screen", stroke=True, width=0.6, skip=()):
    """windows in rows and columns (skip: (col, row) pairs left out)"""
    out = ""
    for j in range(rows):
        for i in range(cols):
            if (i, j) not in skip:
                out += rect(x0 + i * gx, y0 + j * gy, w, h, role, stroke=stroke, width=width if stroke else None)
    return out


def cylinder(cx, cz, rx, rz, h, h0=0.0, wall="front", top="top", n=48):
    """an upright cylinder of elliptic plan: the part of the wall that faces the viewer, then the top"""
    t1 = math.atan2(rz, rx)                          # where the wall turns away (normal along the view)
    ts = [t1 - math.pi + math.pi * i / n for i in range(n + 1)]
    low = [P(cx + rx * math.cos(t), cz + rz * math.sin(t), h0) for t in ts]
    high = [P(cx + rx * math.cos(t), cz + rz * math.sin(t), h0 + h) for t in reversed(ts)]
    return poly(low + high, wall) + flat(oval(cx, cz, rx, rz, n), h0 + h, top)


def crown(cx, cy, s):
    """the round crown of the first part's deciduous tree at scale s (1 = 32 x 26): crown, light, shade"""
    def p(dx, dy):
        return f"{fmt(cx + dx * s)} {fmt(cy + dy * s)}"
    out = ellipse(cx, cy, 16 * s, 13 * s, "front")
    out += path(f"M{p(-8, -5)} A{fmt(9 * s)} {fmt(7 * s)} 0 0 1 {p(5, -10)} A{fmt(12 * s)} {fmt(10 * s)} 0 0 0 {p(-8, -5)} Z", "top",
                stroke=False)
    out += path(f"M{p(6, 9)} A{fmt(16 * s)} {fmt(13 * s)} 0 0 0 {p(15, -2)} A{fmt(14 * s)} {fmt(12 * s)} 0 0 1 {p(6, 9)} Z", "side",
                stroke=False)
    return out


def leaf_tree(bx, by, s):
    """the first part's deciduous tree at scale s, its trunk standing on (bx, by)"""
    cy = by - 20 * s
    return rect(bx - 3 * s, cy + 8 * s, 6 * s, 12 * s, "deep") + crown(bx, cy, s)


def fir(bx, by, s):
    """a conifer at scale s (1 = the master's 26 x 38), its trunk standing on (bx, by): three tiers, light left, shade
    right"""
    def q(points):
        return [(bx + (x - 32) * s, by + (y - 42) * s) for x, y in points]
    out = rect(bx - 2.5 * s, by - 7.5 * s, 5 * s, 7.5 * s, "deep")
    out += poly(q([(32, 4), (39, 13.5), (36, 13.5), (42.5, 23.5), (38.5, 23.5), (45, 34.5), (19, 34.5), (25.5, 23.5), (21.5, 23.5),
                   (28, 13.5), (25, 13.5)]), "front")
    out += poly(q([(31.2, 7.2), (27.4, 12.6), (29.2, 12.6)]), "top", stroke=False)
    out += poly(q([(28.3, 14.6), (23.6, 22.6), (25.6, 22.6)]), "top", stroke=False)
    out += poly(q([(24.8, 24.6), (20.3, 33.4), (22.4, 33.4)]), "top", stroke=False)
    out += poly(q([(33, 7.4), (37.5, 12.9), (33, 12.9)]), "side", stroke=False)
    out += poly(q([(33, 14.4), (35.6, 14.4), (41, 22.9), (33, 22.9)]), "side", stroke=False)
    out += poly(q([(33, 24.4), (38.1, 24.4), (43.6, 33.9), (33, 33.9)]), "side", stroke=False)
    return out


def wheel(cx, cy, r):
    """a wheel seen from the side: tyre, rim, hub"""
    return circle(cx, cy, r, "deep") + circle(cx, cy, r * 0.45, "screen", width=0.6)


def waves(x0, x1, y, amp=0.7, period=4.0, step=0.5):
    """the points of a wavy line from x0 to x1 about y"""
    k = max(2, int(round((x1 - x0) / step)))
    return [(x0 + (x1 - x0) * i / k, y - amp * math.sin(2 * math.pi * ((x1 - x0) * i / k) / period)) for i in range(k + 1)]


def plan_waves(x0, x1, z, h, amp=0.5, period=4.0):
    """a wavy line lying on a water surface at depth z, height h"""
    return [P(x, z + dz, h) for x, dz in waves(x0, x1, 0.0, amp, period)]


# ------------------------------------------------------------------------------- traffic

def airport():
    b = blk(18, 0, 34, 10, 10)                                       # the terminal
    b += rect(20, 31.5, 30, 4, "screen", width=0.6)
    b += line([(26, 31.5), (26, 35.5)], width=0.5) + line([(44, 31.5), (44, 35.5)], width=0.5)
    b += rect(32, 35.5, 6, 4.5, "deep")
    b += side_quad(52, 1.5, 7, 31.5, 4)
    b += blk(6, 0, 5, 5, 24)                                         # the tower: shaft
    cab = [P(3, -1, 30), P(14, -1, 30), P(12.5, -1, 24), P(4.5, -1, 24)]
    b += prism(cab, 7)                                                # the cab, wider at the top
    b += poly([(3.1, 12.2), (11.9, 12.2), (11.1, 15.4), (3.9, 15.4)], "screen", width=0.6)
    b += line([(7.5, 12.2), (7.5, 15.4)], width=0.5)
    b += line([P(8.5, 2.5, 30), P(8.5, 2.5, 34)], width=0.75)         # the antenna
    # the aircraft climbing over the terminal: far wing, body with fin, near wing (wings drawn into the depth)
    th = math.radians(14)

    def A(x, y, z=0.0):
        xr = x * math.cos(th) + y * math.sin(th)
        yr = -x * math.sin(th) + y * math.cos(th)
        return (27 + xr + z, 14 + yr - z)
    b += poly([A(13, 0), A(19, 0), A(14.5, 0, 6), A(11, 0, 6)], "side")
    b += poly([A(-0.5, -7.5), A(2.5, -7.5), A(7.5, -2.2), A(25, -2.2), A(28, -1.7), A(29.7, -0.6), A(30, 0.4), A(29, 1.5),
               A(26.5, 2.2), A(6, 2.2), A(1, 0.6), A(0, -1.2)], "screen")
    b += poly([A(13, 0.5), A(19, 0.5), A(14.5, 0.5, -6), A(11, 0.5, -6)], "top")
    return landmark("lm_airport", "Map airport",
                    kw("Flughafen", "Airport", "Aeropuerto", "Aeroporto", "Aéroport"),
                    kw("Flugzeug im Steigflug über Terminal und Tower", "an aircraft climbing over the terminal and the control tower",
                       "avión en ascenso sobre la terminal y la torre de control", "aereo in salita sopra il terminal e la torre di controllo",
                       "avion en montée au-dessus de l'aérogare et de la tour de contrôle"),
                    kw("Flughafen, Flugplatz, Flugzeug, Terminal, Tower", "airport, airfield, aircraft, plane, terminal",
                       "aeropuerto, aeródromo, avión, terminal", "aeroporto, aereo, terminal", "aéroport, aérodrome, avion, aérogare"),
                    "Flughafen (SH-217, JD48): Flugzeug im Steigflug mit Flügeln in die Tiefe über dem Terminal, Tower mit Kanzel\n"
                    "links (eigene Zeichnung).", b, 102)


def bicycle():
    b = wheel(17, 32.5, 7.5) + wheel(45, 32.5, 7.5)
    frame = [[(17, 32.5), (29, 33.5), (25, 21), (17, 32.5)], [(25, 21), (40.5, 21), (29, 33.5)], [(40.5, 21), (45, 32.5)],
             [(25, 21), (24.4, 18.5)], [(40.5, 21), (40, 17.5)]]
    for f in frame:                                                  # the tubes: dark edge, tone inside
        b += line(f, width=3.2)
    for f in frame:
        b += line(f, "side", width=1.6)
    b += line([(37.5, 20), (42.5, 15)], width=1.4)                    # the handlebar across, into the depth
    b += poly([(21.2, 17.3), (28.2, 17.3), (27, 19), (22.6, 19)], "deep")      # the saddle
    b += circle(29, 33.5, 2.4, "front", width=0.75)                    # chainring, crank, pedal
    b += line([(29, 33.5), (31.5, 37.5)], width=1.2)
    b += line([(30, 38.8), (33, 35.8)], width=1.4)
    return landmark("lm_bicycle", "Map bicycle",
                    kw("Fahrrad", "Bicycle", "Bicicleta", "Bicicletta", "Vélo"),
                    kw("Fahrrad von der Seite", "a bicycle from the side", "bicicleta de perfil", "bicicletta di profilo",
                       "vélo de profil"),
                    kw("Fahrrad, Rad, Radweg, Radverleih", "bicycle, bike, cycle path, bike hire", "bicicleta, bici, carril bici",
                       "bicicletta, bici, pista ciclabile", "vélo, bicyclette, piste cyclable"),
                    "Fahrrad (SH-217, JD48): Rad von der Seite, Rahmen als Rohre mit Umriss, Lenker und Pedal in die Tiefe\n"
                    "(eigene Zeichnung).", b, 102)


def bus():
    b = blk(4, 0, 46, 10, 16, h0=3)                                    # the body
    b += blk(20, 2, 14, 6, 1.5, h0=19)                                 # the air conditioning on the roof
    b += rect(6, 23, 42, 6, "screen", width=0.6)                       # the windows
    b += rect(4, 31.5, 46, 1.6, "deep", stroke=False)                  # the stripe
    b += rect(8.5, 23, 5.5, 13, "deep")                                # the door
    for x in (20, 28, 36, 43):
        b += line([(x, 23), (x, 29)], width=0.6)
    b += side_quad(50, 1.2, 7.6, 22.5, 7.5, "screen", stroke=True, width=0.6)   # the windscreen in front
    b += circle(52.2, 31.8, 0.9, "screen", width=0.5) + circle(57.8, 26.2, 0.9, "screen", width=0.5)
    b += wheel(13, 37, 3.8) + wheel(41, 37, 3.8)
    return landmark("lm_bus", "Map bus",
                    kw("Bus", "Bus", "Autobús", "Autobus", "Bus"),
                    kw("Linienbus mit Fensterband, Tür und Frontscheibe", "a city bus with its windows, door and windscreen",
                       "autobús urbano con ventanas, puerta y parabrisas", "autobus urbano con finestrini, porta e parabrezza",
                       "autobus urbain avec vitres, porte et pare-brise"),
                    kw("Bus, Omnibus, Haltestelle, Nahverkehr", "bus, coach, bus stop, public transport",
                       "autobús, parada, transporte público", "autobus, fermata, trasporto pubblico",
                       "bus, autobus, arrêt, transports en commun"),
                    "Bus (SH-217, JD48): Linienbus mit Fensterband, Tür, Klimagerät auf dem Dach und Frontscheibe auf der\n"
                    "rechten Seite (eigene Zeichnung).", b, 102)


def ferry():
    b = prism([(3, 29), (53, 29), (49, 37), (7, 37)], 8)               # the hull
    b += rect(5, 31, 45.5, 1.4, "deep", stroke=False)                  # its stripe
    b += blk(10, 1, 30, 6, 6, h0=11)                                   # the decks
    b += rect(13, 23.5, 26, 2.6, "screen", width=0.6)
    b += blk(14, 2, 20, 4, 5, h0=17)
    b += rect(18, 17.5, 16, 2.3, "screen", width=0.6)
    b += blk(26, 3, 5, 3, 6, h0=22)                                     # the funnel
    b += rect(29, 10.5, 5, 1.5, "deep", stroke=False)
    b += poly(waves(1, 61, 37.2, 0.8, 5.0) + [(61, 40.5), (1, 40.5)], "top")   # the water
    return landmark("lm_ferry", "Map ferry",
                    kw("Fähre", "Ferry", "Transbordador", "Traghetto", "Ferry"),
                    kw("Fährschiff mit zwei Decks und Schornstein auf dem Wasser", "a ferry with two decks and a funnel on the water",
                       "transbordador con dos cubiertas y chimenea sobre el agua", "traghetto con due ponti e fumaiolo sull'acqua",
                       "ferry à deux ponts et cheminée sur l'eau"),
                    kw("Fähre, Schiff, Anleger, Hafen, Überfahrt", "ferry, ship, boat, pier, port, crossing",
                       "transbordador, ferri, barco, puerto", "traghetto, nave, porto, imbarcadero", "ferry, bac, bateau, port, embarcadère"),
                    "Fähre (SH-217, JD48): Rumpf mit Bug rechts, zwei Decks mit Fenstern, Schornstein, Wellen davor\n"
                    "(eigene Zeichnung).", b, 102)


def taxi():
    b = blk(4, 0, 46, 10, 7, h0=4)                                     # the body
    cab = [P(15, 1, 18), P(31, 1, 18), P(37, 1, 11), P(10, 1, 11)]
    b += prism(cab, 8, faces={1: "screen"})                             # the cab; its slope at the right is the windscreen
    b += poly([(13.5, 26.3), (16.5, 22.3), (24.2, 22.3), (24.2, 26.3)], "screen", width=0.6)
    b += poly([(26, 22.3), (31.6, 22.3), (34.6, 26.3), (26, 26.3)], "screen", width=0.6)
    b += blk(21, 3, 7, 3, 2.8, h0=18)                                    # the taxi sign on the roof
    b += rect(5, 30.4, 44, 3.6, "deep", stroke=False)                   # the chequered band
    for i in range(22):
        b += rect(5 + i * 2, 30.4 + (i % 2) * 1.8, 2, 1.8, "screen", stroke=False)
    b += side_quad(50, 1.5, 3, 30, 2, "screen", stroke=True, width=0.5)
    b += wheel(14, 36, 4) + wheel(40, 36, 4)
    return landmark("lm_taxi", "Map taxi",
                    kw("Taxi", "Taxi", "Taxi", "Taxi", "Taxi"),
                    kw("Taxi mit Dachschild und Schachbrettband", "a taxi with a roof sign and a chequered band",
                       "taxi con letrero en el techo y franja a cuadros", "taxi con insegna sul tetto e fascia a scacchi",
                       "taxi avec enseigne sur le toit et bande à damier"),
                    kw("Taxi, Taxistand, Auto, Fahrdienst", "taxi, cab, taxi rank, car", "taxi, parada de taxis, coche",
                       "taxi, posteggio taxi, auto", "taxi, station de taxis, voiture"),
                    "Taxi (SH-217, JD48): Wagen mit Dachschild, Schachbrettband an der Seite und Frontscheibe rechts (eigene\n"
                    "Zeichnung).", b, 102)


# ------------------------------------------------------------------------------- buildings

def building_1():
    b = blk(16, 0, 28, 8, 30)                                           # the block
    b += blk(21, 2, 9, 4, 3, h0=30)                                      # a plant room on the roof
    for y in (12.5, 18.5, 24.5):                                         # the ribbon windows
        b += rect(18, y, 24, 3.5, "screen", width=0.6)
    b += rect(18, 31, 24, 9, "screen", width=0.6)                         # the glazed ground floor
    for y in (12.5, 18.5, 24.5):
        b += side_quad(44, 1.2, 5.6, y, 3.5)
    b += side_quad(44, 1.2, 5.6, 31, 7)
    for x in (24, 30, 36):
        for y in (12.5, 18.5, 24.5):
            b += line([(x, y), (x, y + 3.5)], width=0.5)
    b += rect(27, 33, 6, 7, "deep")                                       # the entrance
    return landmark("lm_building_1", "Map building 1",
                    kw("Gebäude 1", "Building 1", "Edificio 1", "Edificio 1", "Bâtiment 1"),
                    kw("Bürohaus mit Fensterbändern und Flachdach", "an office block with ribbon windows and a flat roof",
                       "edificio de oficinas con ventanas corridas y cubierta plana",
                       "palazzo per uffici con finestre a nastro e tetto piano",
                       "immeuble de bureaux à fenêtres en bandeau et toit plat"),
                    kw("Gebäude, Bürohaus, Büro, Firma", "building, office, office block, company", "edificio, oficinas, empresa",
                       "edificio, uffici, azienda", "bâtiment, bureaux, entreprise"),
                    "Gebäude 1 (SH-217, JD48): Bürohaus mit Fensterbändern, verglastem Erdgeschoss und Technikaufbau auf dem\n"
                    "Flachdach (eigene Zeichnung).", b, 100)


def building_2():
    b = blk(12, 0, 34, 10, 20)                                          # the walls
    # the hipped roof (overhang 1): the front slope and the right hip face the viewer, the others turn away
    rl, rr = P(20, 5, 29), P(38, 5, 29)
    b += poly([P(11, -1, 20), P(47, -1, 20), rr, rl], "top")
    b += poly([P(47, -1, 20), P(47, 11, 20), rr], "side")
    xs = [12 + 34 * (i + 0.5) / 5 - 2 for i in range(5)]
    for x in xs:
        b += rect(x, 23, 4, 4.5, "screen", width=0.6)
    for i, x in enumerate(xs):
        if i != 2:
            b += rect(x, 31, 4, 4.5, "screen", width=0.6)
    b += rect(26, 31, 6, 9, "deep")                                       # the door under a porch roof
    b += blk(24.5, -2.5, 9, 2.5, 1.2, h0=9.4)
    b += side_quad(46, 2, 3, 23, 4.5) + side_quad(46, 7, 3, 23, 4.5)
    b += side_quad(46, 2, 3, 31, 4.5) + side_quad(46, 7, 3, 31, 4.5)
    return landmark("lm_building_2", "Map building 2",
                    kw("Gebäude 2", "Building 2", "Edificio 2", "Edificio 2", "Bâtiment 2"),
                    kw("Gebäude mit Walmdach und Eingang in der Mitte", "a building with a hipped roof and a central entrance",
                       "edificio con cubierta a cuatro aguas y entrada central", "edificio con tetto a padiglione e ingresso centrale",
                       "bâtiment à toit en croupe avec entrée centrale"),
                    kw("Gebäude, Haus, Verwaltung, Altbau", "building, house, administration", "edificio, casa, administración",
                       "edificio, casa, amministrazione", "bâtiment, maison, administration"),
                    "Gebäude 2 (SH-217, JD48): zweigeschossiger Bau mit Walmdach, Fensterreihen und Eingang unter einem Vordach\n"
                    "(eigene Zeichnung).", b, 100)


def city():
    b = ""
    back = [(3, 26, 22), (20, 11, 28), (36, 10, 20)]                    # x, w, h at the back (z 5 .. 10)
    front = [(2, 13, 15), (17, 12, 20), (31, 14, 12)]                    # at the front (z 0 .. 5)
    for z, row in ((5, back), (0, front)):
        for x, w, h in row:
            b += blk(x, z, w, 5, h)
            fx, fy = P(x, z, h)
            cols = max(2, int(w // 4))
            gx = (w - 2) / cols
            rows = int((h - 3) // 4)
            b += grid(fx + 1 + (gx - 2) / 2, fy + 2, cols, rows, 2, 2.2, gx, 4, "deep", stroke=False)
    b += line([P(25.5, 7.5, 28), P(25.5, 7.5, 33)], width=1)              # the spire of the highest
    return landmark("lm_city", "Map city",
                    kw("Großstadt", "City", "Ciudad", "Città", "Grande ville"),
                    kw("Silhouette aus Hochhäusern verschiedener Höhe", "a skyline of towers of different heights",
                       "perfil urbano de torres de distintas alturas", "skyline di torri di altezze diverse",
                       "silhouette de tours de hauteurs différentes"),
                    kw("Stadt, Großstadt, Innenstadt, Skyline, Zentrum", "city, downtown, skyline, centre", "ciudad, centro, rascacielos",
                       "città, centro, skyline", "ville, centre-ville, gratte-ciel"),
                    "Großstadt (SH-217, JD48): sechs Hochhäuser in zwei Reihen mit Fensterraster, das höchste mit\n"
                    "Spitze (eigene Zeichnung).", b, 100)


def apartment_blocks():
    b = blk(20, 8, 24, 6, 24)                                           # the back block
    fx, fy = P(20, 8, 24)
    b += grid(fx + 2, fy + 1.4, 5, 3, 3, 3.8, 4.6, 6, "deep", stroke=False)
    b += grid(fx + 1.4, fy + 3.6, 5, 3, 4.2, 2, 4.6, 6, "screen", width=0.5)
    b += blk(6, 0, 26, 6, 18)                                            # the front block
    b += grid(8.3, 23.4, 5, 3, 3, 3.8, 4.8, 6, "deep", stroke=False, skip={(2, 2)})
    b += grid(7.7, 25.6, 5, 3, 4.2, 2, 4.8, 6, "screen", width=0.5, skip={(2, 2)})
    b += rect(17.3, 34.5, 3.4, 5.5, "deep")                               # the entrance
    for y in (23.4, 29.4, 35.4):
        b += side_quad(32, 1.2, 3.6, y, 3.8)
    return landmark("lm_apartment_blocks", "Map apartment blocks",
                    kw("Wohnanlage", "Apartment blocks", "Conjunto residencial", "Complesso residenziale", "Résidence"),
                    kw("zwei Wohnblöcke mit Balkonen", "two blocks of flats with balconies", "dos bloques de pisos con balcones",
                       "due palazzine con balconi", "deux immeubles d'habitation avec balcons"),
                    kw("Wohnanlage, Wohnungen, Wohnblock, Eigentumswohnungen", "apartments, flats, condos, housing estate",
                       "viviendas, pisos, apartamentos", "appartamenti, condominio, abitazioni", "appartements, logements, copropriété"),
                    "Wohnanlage (SH-217, JD48; Visio: Condos): zwei Wohnblöcke hintereinander, Balkone vor jeder Wohnung\n"
                    "(eigene Zeichnung).", b, 100)


def skyscraper():
    b = blk(22, 0, 16, 6, 32)                                           # the tower
    for x in (24, 27.5, 31, 34.5):                                       # the glass façade
        b += rect(x, 10, 2.2, 28, "screen", width=0.5)
    b += side_quad(38, 1, 1.6, 10, 28) + side_quad(38, 3.6, 1.6, 10, 28)
    for y in (16, 22, 28, 34):
        b += line([(22, y), (38, y)], width=0.5)
    b += rect(28, 35, 4, 5, "deep")
    b += line([P(30, 3, 32), P(30, 3, 37)], width=1)                      # the antenna
    return landmark("lm_skyscraper", "Map skyscraper",
                    kw("Hochhaus", "Skyscraper", "Rascacielos", "Grattacielo", "Gratte-ciel"),
                    kw("Hochhaus mit Glasfassade und Antenne", "a high-rise with a glass façade and an antenna",
                       "rascacielos con fachada de vidrio y antena", "grattacielo con facciata in vetro e antenna",
                       "gratte-ciel à façade vitrée et antenne"),
                    kw("Hochhaus, Wolkenkratzer, Turm, Büroturm", "skyscraper, high-rise, tower, office tower",
                       "rascacielos, torre, edificio alto", "grattacielo, torre, palazzo alto", "gratte-ciel, tour, immeuble de grande hauteur"),
                    "Hochhaus (SH-217, JD48): schlanker Turm mit Glasstreifen, Geschosslinien und Antenne (eigene Zeichnung).", b, 100)


def detached_house():
    b = blk(14, 0, 28, 12, 12)                                          # the walls
    b += poly([(14, 28), (28, 18), (42, 28)], "front")                   # the gable
    b += poly([P(13, -1, 12), P(28, -1, 22.5), P(28, 13, 22.5), P(13, 13, 12)], "top")   # the roof
    b += poly([P(28, -1, 22.5), P(43, -1, 12), P(43, 13, 12), P(28, 13, 22.5)], "top")
    b += blk(35, 7, 3, 3, 5, h0=17.5, top="deep")                         # the chimney
    b += rect(17.5, 32, 5, 8, "deep")                                     # door, windows
    b += rect(26, 31.5, 5, 4.5, "screen", width=0.6) + rect(34, 31.5, 5, 4.5, "screen", width=0.6)
    b += rect(26, 21.8, 4, 3.8, "screen", width=0.6)
    b += side_quad(42, 3, 3, 31.5, 4.5) + side_quad(42, 7.5, 3, 31.5, 4.5)
    return landmark("lm_detached_house", "Map detached house",
                    kw("Einfamilienhaus", "Detached house", "Casa unifamiliar", "Casa unifamiliare", "Maison individuelle"),
                    kw("Haus mit Satteldach, Schornstein, Tür und Fenstern", "a house with a gable roof, chimney, door and windows",
                       "casa con tejado a dos aguas, chimenea, puerta y ventanas", "casa con tetto a due falde, camino, porta e finestre",
                       "maison à toit à deux pans, cheminée, porte et fenêtres"),
                    kw("Haus, Einfamilienhaus, Wohnhaus, Vorort, Zuhause", "house, home, detached house, suburban home, residence",
                       "casa, vivienda, chalé, hogar", "casa, villetta, abitazione", "maison, pavillon, domicile, habitation"),
                    "Einfamilienhaus (SH-217, JD48; Visio: Suburban home): Giebelhaus mit Satteldach, Schornstein, Tür und Fenstern\n"
                    "(eigene Zeichnung).", b, 100)


def town_house():
    b = ""
    for x, hw, door in ((8, 20, 0), (21, 24, 1), (34, 18, 0)):            # three narrow houses, left to right
        top = G - hw
        b += prism([(x, G), (x, top), (x + 6.5, top - 7), (x + 13, top), (x + 13, G)], 10)
        dx = x + 1.8 if door == 0 else x + 7
        b += rect(dx, G - 7.5, 4.2, 7.5, "deep")
        wx = x + 7.4 if door == 0 else x + 1.8
        b += rect(wx, G - 7, 3.8, 4.2, "screen", width=0.6)
        y = G - 14
        while y > top + 1:
            b += rect(x + 1.8, y, 3.8, 4.2, "screen", width=0.6) + rect(x + 7.4, y, 3.8, 4.2, "screen", width=0.6)
            y -= 7
        b += circle(x + 6.5, top - 2.4, 1.1, "screen", width=0.5)
    return landmark("lm_town_house", "Map town house",
                    kw("Reihenhaus", "Town house", "Casa adosada", "Casa a schiera", "Maison de ville"),
                    kw("drei schmale Giebelhäuser in einer Reihe", "three narrow gabled houses in a row",
                       "tres casas estrechas con frontón en hilera", "tre case strette a timpano in fila",
                       "trois maisons étroites à pignon en rangée"),
                    kw("Reihenhaus, Stadthaus, Häuserzeile, Altstadt", "town house, terraced house, row house, terrace",
                       "casa adosada, casa de ciudad, hilera de casas", "casa a schiera, case in fila, centro storico",
                       "maison de ville, maisons mitoyennes, maisons en bande"),
                    "Reihenhaus (SH-217, JD48): drei schmale Giebelhäuser verschiedener Höhe aneinander, Türen\n"
                    "und Fenster (eigene Zeichnung).", b, 100)


def barn():
    front = [(10, 40), (10, 27), (14, 19.5), (27, 14), (40, 19.5), (44, 27), (44, 40)]
    b = prism(front, 12)                                               # walls and gambrel roof
    b += rect(20.5, 28.5, 13, 11.5, "side")                              # the barn door with its braces
    b += line([(27, 28.5), (27, 40)], width=0.6)
    for x0, x1 in ((20.5, 27), (27, 33.5)):
        b += line([(x0 + 0.8, 29.3), (x1 - 0.8, 39.2)], "screen", width=1) + line([(x1 - 0.8, 29.3), (x0 + 0.8, 39.2)], "screen", width=1)
    b += rect(24, 20.5, 6, 5, "deep")                                    # the hay loft door
    b += side_quad(44, 4, 4, 30, 4)
    return landmark("lm_barn", "Map barn",
                    kw("Scheune", "Barn", "Granero", "Fienile", "Grange"),
                    kw("Scheune mit Mansarddach und Scheunentor", "a barn with a gambrel roof and a barn door",
                       "granero con cubierta amansardada y portón", "fienile con tetto a mansarda e portone",
                       "grange à toit mansardé et grande porte"),
                    kw("Scheune, Bauernhof, Hof, Landwirtschaft, Stall", "barn, farm, farmhouse, agriculture, stable",
                       "granero, granja, establo, agricultura", "fienile, fattoria, stalla, agricoltura", "grange, ferme, étable, agriculture"),
                    "Scheune (SH-217, JD48): Giebel mit Mansarddach, zweiflügeliges Tor mit Streben, Heubodenluke (eigene\n"
                    "Zeichnung).", b, 100)


# ------------------------------------------------------------------------------- public buildings

def stadium():
    b = line([P(8, 17, 0), P(8, 17, 21)], width=1) + line([P(46, 15, 0), P(46, 15, 21)], width=1)   # the floodlights
    for x, z in ((8, 17), (46, 15)):
        sx, sy = P(x, z, 21)
        b += rect(sx - 3, sy - 2.6, 6, 2.6, "screen", width=0.6)
    b += cylinder(27, 9, 22, 8, 9)                                      # the bowl
    b += flat(oval(27, 9, 16.5, 5.6), 9, "side")                         # the stands
    b += flat(oval(27, 9, 10.5, 3.3), 9, "screen", width=0.75)            # the pitch
    b += line([P(27, 5.7, 9), P(27, 12.3, 9)], width=0.5)
    for t in (-2.7, -2.2, -1.6, -1.0, -0.4, 0.2):                          # ribs of the stands outside
        x, z = 27 + 22 * math.cos(t), 9 + 8 * math.sin(t)
        b += line([P(x, z, 0.8), P(x, z, 8.2)], width=0.5)
    return landmark("lm_stadium", "Map stadium",
                    kw("Stadion", "Stadium", "Estadio", "Stadio", "Stade"),
                    kw("ovales Stadion mit Rängen, Spielfeld und Flutlicht", "an oval stadium with stands, pitch and floodlights",
                       "estadio ovalado con gradas, campo y focos", "stadio ovale con tribune, campo e riflettori",
                       "stade ovale avec tribunes, terrain et projecteurs"),
                    kw("Stadion, Arena, Sport, Fußball, Sportplatz", "stadium, arena, sports ground, football",
                       "estadio, arena, deporte, fútbol", "stadio, arena, sport, calcio", "stade, arène, sport, football"),
                    "Stadion (SH-217, JD48): ovale Schüssel mit Rängen, Spielfeld mit Mittellinie, zwei Flutlichtmasten dahinter\n"
                    "(eigene Zeichnung).", b, 104)


def fire_station():
    b = blk(4, 0, 9, 7, 32)                                             # the drill tower
    for y in (11, 18, 25):
        b += rect(7.5, y, 2, 4, "deep", stroke=False)
    b += blk(18, 0, 34, 10, 18)                                          # the hall
    for x in (20, 31.5, 43):                                             # three gates
        b += rect(x, 28, 9, 12, "side")
        b += rect(x + 1, 29.3, 7, 2.6, "screen", width=0.5)
        b += line([(x, 34.5), (x + 9, 34.5)], width=0.5) + line([(x, 37.3), (x + 9, 37.3)], width=0.5)
    b += circle(35, 25, 1.9, "screen", width=0.6)                         # the emblem
    b += side_quad(52, 3, 4, 28, 4)
    return landmark("lm_fire_station", "Map fire station",
                    kw("Feuerwache", "Fire station", "Parque de bomberos", "Caserma dei vigili del fuoco", "Caserne de pompiers"),
                    kw("Feuerwache mit drei Toren und Übungsturm", "a fire station with three gates and a drill tower",
                       "parque de bomberos con tres portones y torre de prácticas", "caserma con tre portoni e torre di addestramento",
                       "caserne avec trois portes et tour d'exercice"),
                    kw("Feuerwehr, Feuerwache, Brandschutz, Rettung", "fire station, fire department, firehouse, fire brigade",
                       "bomberos, parque de bomberos, emergencias", "vigili del fuoco, pompieri, caserma", "pompiers, caserne, secours"),
                    "Feuerwache (SH-217, JD48; Visio: Fire department): Halle mit drei Toren und Emblem, schlanker Übungsturm\n"
                    "links (eigene Zeichnung).", b, 104)


def school():
    b = blk(8, 0, 40, 10, 16)                                            # the building
    b += poly([P(49, -1, 16), P(49, 11, 16), P(49, 5, 24)], "side")        # the roof: gable end, front slope
    b += poly([P(7, -1, 16), P(49, -1, 16), P(49, 5, 24), P(7, 5, 24)], "top")
    b += blk(26.5, 3.5, 4, 3, 5, h0=22.5)                                  # the bell turret
    tx, ty = P(26.5, 3.5, 27.5)
    b += prism([(tx - 0.6, ty), (tx + 2, ty - 4), (tx + 4.6, ty)], 3)
    b += rect(tx + 1, ty + 1, 2, 3, "deep", stroke=False)
    xs = (9.6, 14.2, 18.8, 33.6, 38.2, 42.8)
    for x in xs:                                                          # tall classroom windows
        for y in (26, 33):
            b += rect(x, y, 3.6, 5, "screen", width=0.6)
    for x in xs:
        b += line([(x, 28.5), (x + 3.6, 28.5)], width=0.5) + line([(x, 35.5), (x + 3.6, 35.5)], width=0.5)
    b += rect(25, 31.5, 6, 8.5, "deep")                                   # the entrance with its gable
    b += prism([(24.2, 31.5), (28, 28.3), (31.8, 31.5)], 1.5)
    b += side_quad(48, 2.5, 5, 27, 4)
    return landmark("lm_school", "Map school",
                    kw("Schule", "School", "Escuela", "Scuola", "École"),
                    kw("Schulhaus mit Glockentürmchen und großen Fenstern", "a school house with a bell turret and large windows",
                       "escuela con campanario y ventanales", "scuola con campanile e grandi finestre",
                       "école avec clocheton et grandes fenêtres"),
                    kw("Schule, Grundschule, Gymnasium, Bildung", "school, primary school, education", "escuela, colegio, educación",
                       "scuola, istituto, istruzione", "école, collège, lycée, enseignement"),
                    "Schule (SH-217, JD48): langes Schulhaus mit Satteldach, Glockentürmchen, großen Fenstern und Eingang unter\n"
                    "einem Giebel (eigene Zeichnung).", b, 104)


# ------------------------------------------------------------------------------- commerce

def convenience_store():
    b = blk(10, 0, 38, 10, 18)                                           # the shop
    b += rect(13, 23, 32, 3.6, "screen", width=0.6)                        # the sign
    b += rect(13, 31, 23, 8, "screen", width=0.6)                          # the shop window
    b += line([(20.7, 31), (20.7, 39)], width=0.5) + line([(28.3, 31), (28.3, 39)], width=0.5)
    b += rect(39, 29, 6, 11, "deep")                                        # the door
    # the striped awning over the window (from the wall at h 12.5 to z -2.5 at h 10)
    b += poly([P(12, 0, 12.5), P(37, 0, 12.5), P(37, -2.5, 10), P(12, -2.5, 10)], "screen")
    b += poly([P(12, -2.5, 10), P(37, -2.5, 10), P(37, -2.5, 8.6), P(12, -2.5, 8.6)], "screen")
    for i in range(1, 10, 2):
        x0, x1 = 12 + 25 * i / 10, 12 + 25 * (i + 1) / 10
        b += poly([P(x0, 0, 12.5), P(x1, 0, 12.5), P(x1, -2.5, 10), P(x0, -2.5, 10)], "side", width=0.5)
        b += poly([P(x0, -2.5, 10), P(x1, -2.5, 10), P(x1, -2.5, 8.6), P(x0, -2.5, 8.6)], "side", width=0.5)
    return landmark("lm_convenience_store", "Map convenience store",
                    kw("Laden", "Convenience store", "Tienda", "Minimarket", "Supérette"),
                    kw("kleiner Laden mit gestreifter Markise, Schaufenster und Schild",
                       "a small shop with a striped awning, a window and a sign",
                       "tienda pequeña con toldo a rayas, escaparate y letrero", "piccolo negozio con tenda a righe, vetrina e insegna",
                       "petite boutique avec store rayé, vitrine et enseigne"),
                    kw("Laden, Geschäft, Kiosk, Lebensmittel, Einkaufen", "shop, store, convenience store, grocery, shopping",
                       "tienda, comercio, colmado, compras", "negozio, alimentari, minimarket, spesa", "magasin, boutique, épicerie, courses"),
                    "Laden (SH-217, JD48): eingeschossiger Laden mit Schild, gestreifter Markise über dem\n"
                    "Schaufenster und Tür (eigene Zeichnung).", b, 105)


def hotel():
    b = blk(14, 0, 30, 8, 26)                                            # the hotel
    xs = [14 + 30 * (i + 0.5) / 4 - 2 for i in range(4)]
    for y in (16.5, 22, 27.5):
        for x in xs:
            b += rect(x, y, 4, 3.6, "screen", width=0.6)
    b += rect(xs[0], 33.5, 4, 3.6, "screen", width=0.6) + rect(xs[3], 33.5, 4, 3.6, "screen", width=0.6)
    b += rect(26.5, 33, 5, 7, "deep")                                      # the entrance under its canopy
    b += blk(23.5, -3, 11, 3, 1, h0=7.4)
    for y in (16.5, 22, 27.5, 33.5):
        b += side_quad(44, 1.5, 2.2, y, 3.6) + side_quad(44, 4.5, 2.2, y, 3.6)
    b += box(26, 3, 10, 7, 1.5, top="screen", front="screen", side="side")   # the sign with the H on the roof
    b += line([(28.8, 4.4), (28.8, 8.6)], width=1.3) + line([(33.2, 4.4), (33.2, 8.6)], width=1.3)
    b += line([(28.8, 6.5), (33.2, 6.5)], width=1.3)
    return landmark("lm_hotel", "Map hotel",
                    kw("Hotel", "Hotel", "Hotel", "Albergo", "Hôtel"),
                    kw("Hotel mit Vordach und H auf dem Dach", "a hotel with an entrance canopy and an H on the roof",
                       "hotel con marquesina y una H en el tejado", "albergo con pensilina e una H sul tetto",
                       "hôtel avec marquise et un H sur le toit"),
                    kw("Hotel, Motel, Pension, Übernachtung, Unterkunft", "hotel, motel, inn, accommodation, lodging",
                       "hotel, motel, hostal, alojamiento", "albergo, hotel, motel, pensione, alloggio", "hôtel, motel, auberge, hébergement"),
                    "Hotel (SH-217, JD48; Visio: Motel): vierstöckiges Haus mit Fensterreihen, Vordach über dem Eingang und\n"
                    "Schild mit H auf dem Dach (eigene Zeichnung).", b, 105)


def shopping_centre():
    b = blk(3, 0, 40, 10, 12)                                            # the row of shops
    b += blk(16, 0, 14, 10, 16)                                          # the higher entrance hall
    b += rect(18, 30, 10, 10, "screen", width=0.6)
    b += line([(23, 30), (23, 40)], width=0.5)
    b += rect(18, 25.5, 10, 2.6, "deep", stroke=False)
    for x in (4.5, 31.5):                                                 # shop windows under awnings
        b += rect(x, 33, 10, 7, "screen", width=0.6)
        b += poly([P(x - 0.5, 0, 8.5), P(x + 10.5, 0, 8.5), P(x + 10.5, -2, 6.6), P(x - 0.5, -2, 6.6)], "side")
    b += blk(54, 0, 3, 2, 26)                                             # the sign pylon with a shopping trolley
    b += box(48, 5, 12.5, 9.5, 1.5)
    b += poly([(51.2, 7.6), (58.6, 7.6), (57.4, 11.2), (52.4, 11.2)], "deep", stroke=False)
    b += line([(49.8, 6.6), (51.2, 7.6), (52.6, 12.4), (57.6, 12.4)], width=0.75)
    b += circle(53.4, 13.4, 0.8, "deep", stroke=False) + circle(56.8, 13.4, 0.8, "deep", stroke=False)
    return landmark("lm_shopping_centre", "Map shopping centre",
                    kw("Einkaufszentrum", "Shopping centre", "Centro comercial", "Centro commerciale", "Centre commercial"),
                    kw("Ladenzeile mit Markisen und Pylon mit Einkaufswagen", "a row of shops with awnings and a pylon with a shopping trolley",
                       "galería de tiendas con toldos y pilono con carro de la compra",
                       "fila di negozi con tende e totem con carrello della spesa", "rangée de boutiques avec stores et totem à chariot"),
                    kw("Einkaufszentrum, Einkaufen, Geschäfte, Fachmarktzentrum", "shopping centre, mall, outdoor mall, shops, retail park",
                       "centro comercial, tiendas, compras", "centro commerciale, negozi, shopping",
                       "centre commercial, magasins, galerie marchande"),
                    "Einkaufszentrum (SH-217, JD48; Visio: Outdoor mall): flache Ladenzeile mit höherer Eingangshalle, Markisen\n"
                    "und Pylon mit Einkaufswagen (eigene Zeichnung).", b, 105)


# ------------------------------------------------------------------------------- industry

def factory():
    b = blk(4, 0, 40, 12, 12)                                            # the hall
    for i in range(4):                                                    # the sawtooth roof, glazed to the right
        x = 4 + 10 * i
        b += prism([(x, 28), (x + 10, 21), (x + 10, 28)], 12, faces={0: "top", 1: "deep"})
    for x in (7, 14, 21):
        b += rect(x, 31, 4, 5.5, "screen", width=0.6)
    b += rect(30, 31, 10, 9, "deep")                                      # the gate
    b += blk(50, 1, 5, 4, 28, top="deep")                                  # the chimney with a band
    b += rect(51, 14, 5, 1.8, "screen", width=0.5)
    b += side_quad(56, 0, 4, 14, 1.8, "screen", stroke=True, width=0.5)
    b += circle(53.6, 4.3, 2.5, "screen", width=0.75) + circle(48.2, 2.7, 1.9, "screen", width=0.75)   # smoke
    return landmark("lm_factory", "Map factory",
                    kw("Fabrik", "Factory", "Fábrica", "Fabbrica", "Usine"),
                    kw("Halle mit Sheddach und rauchendem Schornstein", "a hall with a sawtooth roof and a smoking chimney",
                       "nave con cubierta en diente de sierra y chimenea humeante", "capannone con copertura a shed e ciminiera fumante",
                       "halle à toiture en sheds et cheminée qui fume"),
                    kw("Fabrik, Werk, Industrie, Industriegebiet", "factory, plant, works, industry, industrial estate",
                       "fábrica, planta, industria", "fabbrica, stabilimento, industria", "usine, fabrique, industrie"),
                    "Fabrik (SH-217, JD48): Halle mit Sheddach (Glas nach rechts), Fenster und Tor, runder Schornstein mit Rauch\n"
                    "(eigene Zeichnung).", b, 106)


def warehouse():
    b = prism([(4, 40), (4, 26), (28, 21), (52, 26), (52, 40)], 10)         # the hall with its flat gable roof
    for x in (7.5, 22, 36.5):                                               # roller doors
        b += rect(x, 29, 12, 8.5, "deep")
        for y in (31.5, 34):
            b += line([(x, y), (x + 12, y)], "side", width=0.6)
    b += blk(4, -3, 48, 3, 2.5)                                            # the loading dock
    b += blk(43, -2.4, 4, 2, 3, h0=2.5) + blk(47.5, -2.4, 3.5, 2, 2.4, h0=2.5)   # crates on it
    return landmark("lm_warehouse", "Map warehouse",
                    kw("Lagerhalle", "Warehouse", "Almacén", "Magazzino", "Entrepôt"),
                    kw("flache Halle mit Rolltoren, Rampe und Kisten", "a low hall with roller doors, a loading dock and crates",
                       "nave baja con puertas enrollables, muelle de carga y cajas", "capannone basso con portoni avvolgibili, banchina e casse",
                       "halle basse avec portes roulantes, quai de chargement et caisses"),
                    kw("Lager, Lagerhalle, Logistik, Spedition, Depot", "warehouse, storage, logistics, depot, distribution",
                       "almacén, nave, logística, depósito", "magazzino, deposito, logistica", "entrepôt, dépôt, logistique, stockage"),
                    "Lagerhalle (SH-217, JD48): flache Halle mit drei Rolltoren über einer Laderampe, Kisten darauf (eigene\n"
                    "Zeichnung).", b, 106)


# ------------------------------------------------------------------------------- nature and water

def park():
    b = blk(4, 0, 44, 14, 3)                                             # the lawn
    c = [(z, 30 - 12 * z / 14 + 3.5 * math.sin(math.pi * z / 7)) for z in [i * 14 / 12 for i in range(13)]]
    b += flat([(x - 2, z) for z, x in c] + [(x + 2, z) for z, x in reversed(c)], 3, "screen", width=0.5)   # the path
    b += fir(*P(40, 11, 3), 0.5)
    b += leaf_tree(*P(24, 11, 3), 0.45)
    b += blk(36, 4.6, 9, 0.8, 4, h0=3)                                    # a bench: back rest, legs, seat
    b += line([P(37, 2.8, 3), P(37, 2.8, 4.4)], width=0.8) + line([P(44, 2.8, 3), P(44, 2.8, 4.4)], width=0.8)
    b += blk(36, 2.6, 9, 2, 0.9, h0=4.4, top="screen")
    b += leaf_tree(*P(12, 4, 3), 0.6)
    return landmark("lm_park", "Map park",
                    kw("Park", "Park", "Parque", "Parco", "Parc"),
                    kw("Rasen mit Bäumen, Weg und Bank", "a lawn with trees, a path and a bench", "césped con árboles, camino y banco",
                       "prato con alberi, vialetto e panchina", "pelouse avec arbres, allée et banc"),
                    kw("Park, Grünanlage, Garten, Bäume", "park, garden, green space, trees", "parque, jardín, zona verde",
                       "parco, giardino, verde", "parc, jardin, espace vert"),
                    "Park (SH-217, JD48): Rasenplatte mit geschwungenem Weg, zwei Laubbäumen, Nadelbaum und Bank (eigene\n"
                    "Zeichnung).", b, 101)


def coniferous_tree():
    return landmark("lm_coniferous_tree", "Map coniferous tree",
                    kw("Nadelbaum", "Coniferous tree", "Conífera", "Conifera", "Conifère"),
                    kw("Nadelbaum mit gestufter, spitzer Krone", "a conifer with a tiered, pointed crown",
                       "conífera de copa escalonada y puntiaguda", "conifera con chioma a palchi appuntita",
                       "conifère à couronne étagée et pointue"),
                    kw("Baum, Nadelbaum, Tanne, Fichte, Wald", "tree, conifer, fir, spruce, forest", "árbol, conífera, abeto, pino, bosque",
                       "albero, conifera, abete, pino, bosco", "arbre, conifère, sapin, épicéa, forêt"),
                    "Nadelbaum (SH-217, JD48): Stamm und spitze Krone in drei Stufen, Licht links, Schatten rechts, passend zum\n"
                    "Laubbaum (eigene Zeichnung).", fir(32, 42, 1.0), 101)


def lake():
    b = blk(4, 0, 44, 14, 4)                                             # the meadow
    n = 60
    shore = []
    for i in range(n):                                                    # the water: an irregular oval
        t = 2 * math.pi * i / n
        r = 1 + 0.07 * math.sin(3 * t + 0.6) + 0.05 * math.cos(5 * t)
        shore.append((28.5 + 17 * r * math.cos(t), 7 + 5.6 * r * math.sin(t)))
    b += flat(shore, 4, "side")
    for x0, x1, z in ((16, 23, 6.5), (19, 25, 3.2), (32, 40, 9.5)):
        b += line(plan_waves(x0, x1, z, 4, 0.35, 3.0), "screen", width=0.8)
    rim = [(30, 3.6), (35, 3.4), (40.5, 5), (35, 6.6), (30, 6.4)]          # a rowing boat: hull, inside
    b += poly([P(x, z, 5.6) for x, z in rim[:3]] + [P(39.5, 4.8, 4), P(35, 3.4, 4), P(30.8, 3.6, 4)], "screen")
    b += flat(rim, 5.6, "deep")
    b += fir(*P(44, 11.5, 4), 0.34)
    reeds = ((7, 6, 8.5), (10, 8.5, 10), (12.5, 3.5, 7))
    for x, z, h in reeds:
        b += line([P(x, z, 4), P(x, z, 4 + h)], width=0.8)
    for x, z, h in reeds:
        sx, sy = P(x, z, 4 + h - 1.8)
        b += ellipse(sx, sy, 0.8, 2, "deep")
    return landmark("lm_lake", "Map lake",
                    kw("See", "Lake", "Lago", "Lago", "Lac"),
                    kw("See auf einer Wiese mit Ruderboot und Schilf", "a lake in a meadow with a rowing boat and reeds",
                       "lago en un prado con barca de remos y juncos", "lago in un prato con barca a remi e canne",
                       "lac dans un pré avec barque et roseaux"),
                    kw("See, Teich, Weiher, Gewässer, Badesee", "lake, pond, water, bathing lake", "lago, laguna, estanque, agua",
                       "lago, stagno, laghetto, acqua", "lac, étang, plan d'eau"),
                    "See (SH-217, JD48): unregelmäßig ovale Wasserfläche mit Wellen und Ruderboot auf einer Wiese, Schilf am\n"
                    "linken Ufer, kleiner Nadelbaum dahinter (eigene Zeichnung).", b, 101)


def sea():
    # the water as a slab: its surface, the right face, the front with waves along its top
    b = flat([(2, 0), (48, 0), (48, 14), (2, 14)], 8, "front")
    b += poly([P(48, 0, 8), P(48, 14, 8), P(48, 14, 0), P(48, 0, 0)], "deep")
    b += poly(waves(2, 48, 32, 1.1, 7.66) + [(48, 40), (2, 40)], "side")
    for x0, x1, z in ((6, 24, 3.5), (26, 44, 5), (8, 22, 9), (24, 40, 11.5)):
        b += line(plan_waves(x0, x1, z, 8, 0.6, 4.5), "screen", width=1)
    return landmark("lm_sea", "Map sea",
                    kw("Meer", "Sea", "Mar", "Mare", "Mer"),
                    kw("offenes Wasser mit Wellen", "open water with waves", "mar abierto con olas", "mare aperto con onde",
                       "pleine mer avec des vagues"),
                    kw("Meer, Ozean, See, Küste, Wellen", "sea, ocean, coast, waves", "mar, océano, costa, olas", "mare, oceano, costa, onde",
                       "mer, océan, côte, vagues"),
                    "Meer (SH-217, JD48; Visio: Ocean): Wasserblock mit gewellter Vorderkante und Wellenlinien auf der\n"
                    "Oberfläche (eigene Zeichnung).", b, 101)


def river():
    b = blk(4, 0, 44, 14, 4)                                             # the meadow
    zs = [i * 14 / 14 for i in range(15)]
    c = [(z, 17 + 13 * z / 14 + 4.5 * math.sin(math.pi * z / 7)) for z in zs]
    b += flat([(x - 4, z) for z, x in c] + [(x + 4, z) for z, x in reversed(c)], 4, "side")   # the river
    x0 = c[0][1]
    b += rect(x0 - 4, 36, 8, 2.4, "deep")                              # where it leaves the meadow
    for z0 in (2, 6.5, 11):
        pts = [(x, z) for z, x in c if z0 <= z <= z0 + 2.5]
        b += line([P(x, z, 4) for x, z in pts], "screen", width=0.8)
    b += fir(*P(42, 11, 4), 0.34)
    return landmark("lm_river", "Map river",
                    kw("Fluss", "River", "Río", "Fiume", "Rivière"),
                    kw("Fluss, der sich durch eine Wiese windet", "a river winding through a meadow", "río que serpentea por un prado",
                       "fiume che serpeggia in un prato", "rivière qui serpente dans un pré"),
                    kw("Fluss, Bach, Strom, Gewässer, Ufer", "river, stream, creek, water, bank", "río, arroyo, agua, orilla",
                       "fiume, torrente, acqua, riva", "rivière, fleuve, ruisseau, rive"),
                    "Fluss (SH-217, JD48): gewundenes Band über die Wiese bis an die Vorderkante, Strömungslinien, ein Baum am\n"
                    "Ufer (eigene Zeichnung).", b, 101)


def map_scale():
    """(JD48) the scale of a sketch map: a bar of paper size in four sections, "0" under its begin, the distance (the
    shape's text, typed) under its end; a directions map is not to scale, so the bar says what it stands for"""
    from dcommon import master, more, PL, rect, DARK, kw as K
    m = master("lm_scale", "Map scale",
               K("Maßstab", "Scale", "Escala", "Scala", "Échelle"),
               K("Maßstabsleiste einer Skizze: vier Abschnitte, die Entfernung am Ende ist der Text (z. B. 1 km); Länge nach Belieben.",
                 "Scale bar of a sketch: four sections, the distance at its end is the text (e.g. 1 km); any length.",
                 "Barra de escala de un croquis: cuatro tramos, la distancia al final es el texto (p. ej. 1 km).",
                 "Barra di scala di uno schizzo: quattro tratti, la distanza alla fine è il testo (ad es. 1 km).",
                 "Barre d'échelle d'un croquis : quatre segments, la distance à la fin est le texte (p. ex. 1 km)."),
               more(K("Maßstab, Maßstabsleiste, Entfernung, Kilometer", "scale, scale bar, distance, kilometres", "escala, distancia, kilómetros",
                      "scala, distanza, chilometri", "échelle, distance, kilomètres"),
                    K("Karte, Wegbeschreibung", "map, directions", "mapa, indicaciones", "mappa, indicazioni", "carte, itinéraire")),
               "Maßstab (SH-217, JD48; Visio: Maßstab): Leiste in Papiergröße (30 x 1,5 mm, Breite frei), Abschnitte 1 und 3\n"
               "dunkel gefüllt; unter dem Anfang die 0 (Teil Zero), unter dem Ende der Text des Shapes (die Entfernung, frei\n"
               "einzugeben): eine Wegbeschreibung ist eine Skizze, nicht maßstäblich (eigene Zeichnung).",
               text=K("1 km", "1 km", "1 km", "1 km", "1 km"), text_style="Normal")
    m.cells(Width=PL(30), Height=PL(5), LineColor=DARK, FillForegnd=DARK, FillBkgnd=DARK, FillPattern="1", LineWeight="0.5 pt",
            LinePattern="1", ShdwPattern="0", SelectMode="0", DisplayMode="1", TxtPinX="Width", TxtPinY="Height*0.6-0.5 mm",
            TxtWidth=PL(16), TxtHeight=PL(3), TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight", VerticalAlign="0",
            TopMargin="0 pt", BottomMargin="0 pt", LeftMargin="0 pt", RightMargin="0 pt")
    m.chars([{"Size": "6 pt"}])
    m.connections([("0", "Height*0.8"), ("Width", "Height*0.8")])
    m.geom(rect("0", "Height*0.6", "Width", "Height"), nofill=True, comment="der Rahmen der Leiste")
    m.geom(rect("0", "Height*0.6", "Width*0.25", "Height"), noline=True, comment="Abschnitt 1")
    m.geom(rect("Width*0.5", "Height*0.6", "Width*0.75", "Height"), noline=True, comment="Abschnitt 3")
    m.part("Zero", "text.de: 0\ntext.en: 0\ntext.es: 0\ntext.it: 0\ntext.fr: 0\n\n[Shape]\nWidth = GUARD(6 mm)\nWidth.us = GUARD(0.24 in)\n"
           "Height = GUARD(3 mm)\nHeight.us = GUARD(0.12 in)\nPinX = GUARD(0 mm)\nPinY = GUARD(Sheet.1!Height*0.6-0.5 mm)\n"
           "PinY.us = GUARD(Sheet.1!Height*0.6-0.02 in)\nLocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height)\nVerticalAlign = 0\n"
           "TopMargin = 0 pt\nBottomMargin = 0 pt\nLeftMargin = 0 pt\nRightMargin = 0 pt\nFillPattern = 0\nLinePattern = 0\n\n"
           "[Character]\nRow  Size = 6 pt")
    return m


SYMBOLS = [airport(), building_1(), park(), stadium(), barn(), bicycle(), building_2(), bus(), city(), apartment_blocks(),
           coniferous_tree(), convenience_store(), factory(), ferry(), fire_station(), lake(), hotel(), sea(), shopping_centre(),
           river(), school(), skyscraper(), detached_house(), taxi(), town_house(), warehouse(), map_scale()]

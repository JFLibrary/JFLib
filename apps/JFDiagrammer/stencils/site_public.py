# site_public.py -- (JD47) the masters of "Öffentliche Plätze" (stencils/site_public, SH-214) for make_site.py, and the
# street light that "Außen" (SH-164) shares.  Not a generator itself.
#
# Street furniture and outdoor things in top view, real size on master pages of 1:100 (site_common.Real):
# surfaces side by side with a joint, holes for small inner forms.  Wood (benches, tables) ochre, water
# variant colour 1, the rest the shape's own colour.  The front (where one sits) points down (-y).
#
# - Street furniture, lights and garden furniture have fixed sizes (no shape data); water, jetty, bridge,
#   boulder, parasol and speed bump have their size in metres in the shape data (SETATREF both ways).
# - Rows of things in real spacing (bicycle stands, the boom's stripes, the jetty's planks, the hatching of the
#   speed bump) count them from a pitch in a User cell of its own (User.P, a constant that instance::place scales
#   on a page outside Visio's range of eight); the ones past User.N lie on the last and are hidden.
# - Markings (wheelchair, speed bump) are white (the design's light colour) in real width on a surface in the
#   design's stronger fill without an outline, as the parking spaces of site_parking.py.
# - The entrance gate is drawn like site_garden.gate() with two leaves: it docks into fences and garden walls.  Stream 2 is a strip on its
#   axis of a kind of its own (KIND_WATER 6): streams join end to end, nothing else joins or docks.

import math

from site_common import (Real, T, n, arcto, earcto, moveto, lineto, ellipse, rect, seg, strip, finish_strip, sized, length_row,  # noqa: F401
                         opening, paper, KIND_FENCE, KIND_WATER, WOOD, WATER, STONE, BRICK, ASPHALT, LIGHT, MID_FILL, LIGHT_FILL)
import make_walls as MW

PUBLIC_KW = T("Stadtmobiliar, Außenanlage, Platz, Park, Lageplan", "street furniture, outdoor, square, park, site plan",
              "mobiliario urbano, exterior, plaza, parque", "arredo urbano, esterno, piazza, parco", "mobilier urbain, extérieur, place, parc")
LIGHT_KW = T("Beleuchtung, Außenbeleuchtung, Leuchte, Lageplan", "lighting, outdoor lighting, luminaire, site plan",
             "iluminación, alumbrado exterior, luminaria", "illuminazione, illuminazione esterna, apparecchio",
             "éclairage, éclairage extérieur, luminaire")
TRAFFIC_KW = T("Verkehr, Straße, Parkplatz, Lageplan", "traffic, road, car park, site plan", "tráfico, calle, aparcamiento",
               "traffico, strada, parcheggio", "circulation, route, parking")
GARDEN_KW = T("Garten, Terrasse, Gartenmöbel, Lageplan", "garden, patio, garden furniture, site plan", "jardín, terraza, muebles de jardín",
              "giardino, terrazza, mobili da giardino", "jardin, terrasse, mobilier de jardin")
WATER_KW = T("Gewässer, Wasser, Park, Lageplan", "water, waterside, park, site plan", "agua, parque, plano de situación",
             "acqua, parco, planimetria", "eau, parc, plan de masse")



def words(de, en, es, it, fr):
    return {l: w + ", " + PUBLIC_KW[l] for l, w in zip(("de", "en", "es", "it", "fr"), (de, en, es, it, fr))}


def kw(group, de, en, es, it, fr):
    """own keywords, then the group's"""
    return {l: w + ", " + group[l] for l, w in zip(("de", "en", "es", "it", "fr"), (de, en, es, it, fr))}


def park_bench():
    W, H = 1800, 650
    m = Real("park_bench", "Park bench", T("Bank", "Park bench", "Banco", "Panchina", "Banc"),
             T("Parkbank von oben: drei Sitzlatten, Rückenlehne hinten, Armlehnen an den Enden.",
               "Park bench from above: three seat slats, the backrest behind, armrests at the ends.",
               "Banco de parque visto desde arriba: tres listones, respaldo detrás y reposabrazos.",
               "Panchina vista dall'alto: tre doghe, schienale dietro e braccioli alle estremità.",
               "Banc public vu de dessus : trois lattes, dossier derrière, accoudoirs aux extrémités."),
             words("Bank, Parkbank, Sitzbank, Sitzgelegenheit, Holzbank", "bench, park bench, seat, seating, wooden bench",
                   "banco, asiento", "panchina, seduta", "banc, assise"),
             "Bank (SH-214): 1,80 x 0,65 m; Armlehnen an den Enden über die ganze Tiefe, dazwischen drei Sitzlatten (vorn) und die\n"
             "Rückenlehne (hinten), alle mit Fuge.", W, H, color=WOOD, cap=0.05)
    m.box(0, 0, (70, -0.5), H, comment="Armlehnen")
    m.box((W - 70, 0.5), 0, W, H)
    for i in range(3):
        y0, y1 = 150 * i, 150 * (i + 1)
        m.box((70, 0.5), (y0, 0.5) if i else y0, (W - 70, -0.5), (y1, -0.5), comment="Sitzlatten" if i == 0 else None)
    m.box((70, 0.5), 500, (W - 70, -0.5), H, comment="Rückenlehne")
    return m


def street_light():
    W, H = 1900, 600
    m = Real("street_light", "Street light", T("Straßenlaterne", "Street light", "Farola", "Lampione stradale", "Lampadaire"),
             T("Straßenleuchte von oben: Mast, Ausleger und Leuchtenkopf über der Fahrbahn.",
               "Street light from above: pole, arm and lamp head over the road.",
               "Farola vista desde arriba: poste, brazo y luminaria sobre la calzada.",
               "Lampione visto dall'alto: palo, braccio e armatura sopra la carreggiata.",
               "Lampadaire vu de dessus : mât, crosse et tête de luminaire au-dessus de la chaussée."),
             words("Straßenlaterne, Straßenleuchte, Mastleuchte, Beleuchtung, Laterne", "street light, street lamp, lamp post, lighting",
                   "farola, alumbrado, iluminación", "lampione, illuminazione pubblica", "lampadaire, éclairage public, candélabre"),
             "Straßenlaterne (SH-214; SH-164): 1,90 x 0,60 m; Mast rund (Ø 20 cm) links mit einem Loch, Ausleger nach rechts, der\n"
             "Leuchtenkopf am Ende mit dem Lichtaustritt als Loch, je mit Fuge.", W, H, cap=0.05)
    m.area(m.ell(200, 300, 110), comment="Mast")
    m.area(m.ell(200, 300, 50), comment="Mast (Loch)")
    m.box((310, 0.5), 270, (1250, -0.5), 330, comment="Ausleger")
    m.box((1250, 0.5), 120, W, 480, comment="Leuchtenkopf")
    m.box(1400, 220, 1800, 380, comment="Lichtaustritt (Loch)")
    return m


def litter_bin():
    d = 500
    m = Real("litter_bin", "Litter bin", T("Papierkorb", "Litter bin", "Papelera", "Cestino", "Corbeille"),
             T("Abfallbehälter von oben: runder Korb mit Öffnung.", "Litter bin from above: a round bin with its opening.",
               "Papelera vista desde arriba: cubo redondo con su abertura.", "Cestino visto dall'alto: contenitore rotondo con apertura.",
               "Corbeille vue de dessus : récipient rond avec son ouverture."),
             words("Papierkorb, Abfallbehälter, Mülleimer, Abfall, Abfalleimer", "litter bin, waste bin, rubbish bin, trash can",
                   "papelera, basura", "cestino, rifiuti", "corbeille, poubelle"),
             "Papierkorb (SH-214): Ø 0,50 m; Ring (Korb) mit Loch, darin der Einsatz mit Fuge.  NameU „Litter bin“: „Waste bin“ ist das\n"
             "Piktogramm der Symbole (JD31).", d, d, cap=0.05)
    m.area(m.ell(250, 250, 250), comment="Korb")
    m.area(m.ell(250, 250, 190), comment="Öffnung (Loch)")
    m.area(m.ell(250, 250, 190, j=1), comment="Einsatz")
    return m


def picnic_table():
    W, H = 1800, 1600
    m = Real("picnic_table", "Picnic table", T("Picknick-Tisch", "Picnic table", "Mesa de picnic", "Tavolo da picnic", "Table de pique-nique"),
             T("Picknicktisch mit zwei angebauten Bänken von oben.", "Picnic table with two attached benches from above.",
               "Mesa de picnic con dos bancos fijos vista desde arriba.", "Tavolo da picnic con due panche vista dall'alto.",
               "Table de pique-nique avec deux bancs fixes vue de dessus."),
             words("Picknicktisch, Biertisch, Tisch, Bank, Rastplatz", "picnic table, table, bench, rest area, park",
                   "mesa de picnic, mesa, banco, merendero", "tavolo da picnic, panca, area picnic", "table de pique-nique, banc, aire de repos"),
             "Picknick-Tisch (SH-214): 1,80 x 1,60 m; Tischplatte aus drei Brettern in der Mitte, vorn und hinten je eine Bank, alle mit\n"
             "Fuge.", W, H, color=WOOD, cap=0.05)
    for i in range(3):
        y0, y1 = 500 + 200 * i, 500 + 200 * (i + 1)
        m.box(0, (y0, 0.5) if i else y0, W, (y1, -0.5) if i < 2 else y1, comment="Tischplatte" if i == 0 else None)
    m.box(0, 0, W, 300, comment="Bänke")
    m.box(0, 1300, W, H)
    return m


def blob(m, cx, cy, radii, bow=0.07, phase=0.0):
    """a free round form (water): points at the given radii (mm) around (cx, cy), arcs bulging outwards"""
    k = len(radii)
    pts = [(cx + r * math.cos(phase + 2 * math.pi * i / k) * m.w / m.h, cy + r * math.sin(phase + 2 * math.pi * i / k))
           for i, r in enumerate(radii)]
    rows = [moveto(*m.P(*pts[0]))]
    for i in range(k):
        x0, y0 = pts[i]
        x1, y1 = pts[(i + 1) % k]
        chord = math.hypot(x1 - x0, y1 - y0)
        rows.append(arcto(*m.P(x1, y1), f"Width*{n(chord * bow / m.w)}"))
    return rows


def pond(k):
    W, H = 6000, 4000
    m = Real(f"pond_{k}", f"Pond {k}", T(f"Gewässer {k}", f"Pond {k}", f"Estanque {k}", f"Laghetto {k}", f"Bassin {k}"),
             T("Teich in freier Form von oben: Wasserfläche mit Uferrand; Länge und Breite in den Shape-Daten.",
               "Pond of free form from above: water with its bank; length and width in the shape data.",
               "Estanque de forma libre visto desde arriba: agua con su orilla; longitud y anchura en los datos de forma.",
               "Laghetto di forma libera visto dall'alto: acqua con la sponda; lunghezza e larghezza nei dati della forma.",
               "Bassin de forme libre vu de dessus : eau et berge ; longueur et largeur dans les données de forme."),
             words("Teich, Gartenteich, Gewässer, Wasser, Biotop, See", "pond, garden pond, water, pool, lake",
                   "estanque, agua, lago", "laghetto, stagno, acqua", "bassin, mare, étang, eau"),
             f"Gewässer {k} (SH-214, Visio: Gewässer {k}): 6,00 x 4,00 m; Ufer als freie Form aus 14 flachen Bögen (Ring mit Loch), darin das\n"
             "Wasser mit Fuge.", W, H, size=("Length", "AreaWidth"), color=WATER, cap=0.03)
    radii = [1900, 1820, 1700, 1600, 1560, 1640, 1800, 1900, 1950, 1880, 1760, 1720, 1800, 1900]
    m.area(blob(m, 3000, 2000, radii), comment="Ufer")
    m.area(blob(m, 3000, 2000, [r - 220 for r in radii]), comment="Ufer innen (Loch)")
    m.area(blob(m, 3000, 2000, [r - 290 for r in radii]), comment="Wasser")
    return m


# =============================================================================== (JD47) the rest of SH-214

# ------------------------------------------------------------------------------- helpers

def pj(m, x, y, jx=0.0, jy=0.0):
    """the point (x, y) mm moved by (jx, jy) joints"""
    return m.P((x, round(jx, 4)) if abs(jx) > 1e-4 else x, (y, round(jy, 4)) if abs(jy) > 1e-4 else y)


def inset(pts, ds):
    """the corners of a polygon (mm, counter-clockwise) moved in by ds[i] joints from its edge i (pts[i] -> pts[i+1]):
    (mm, joints) pairs for Real.poly (site_garden.jointed with the joints given per edge)"""
    k = len(pts)
    nrm = []
    for i in range(k):
        p, r = pts[i], pts[(i + 1) % k]
        dx, dy = r[0] - p[0], r[1] - p[1]
        ln = math.hypot(dx, dy)
        nrm.append((-dy / ln, dx / ln))
    out = []
    for i in range(k):
        (ax, ay), da = nrm[i - 1], ds[i - 1]
        (bx, by), db = nrm[i], ds[i]
        det = ax * by - ay * bx
        if abs(det) < 1e-3:
            vx, vy = ax * da, ay * da
        else:
            vx, vy = (da * by - ay * db) / det, (ax * db - da * bx) / det
        x, y = pts[i]
        out.append(((x, round(vx, 4)) if abs(vx) > 1e-4 else x, (y, round(vy, 4)) if abs(vy) > 1e-4 else y))
    return out


def ccw(pts):
    return 0.5 * sum(pts[i - 1][0] * pts[i][1] - pts[i][0] * pts[i - 1][1] for i in range(len(pts))) > 0


def cells(m, x0, y0, x1, y1, nx, ny, comment=None):
    """nx x ny boxes in the hole x0..x1 x y0..y1 (mm): a joint from the hole's edge, a joint between them"""
    for r in range(ny):
        ya = (y0 + (y1 - y0) * r / ny, 1 if r == 0 else 0.5)
        yb = (y0 + (y1 - y0) * (r + 1) / ny, -1 if r == ny - 1 else -0.5)
        for c in range(nx):
            xa = (x0 + (x1 - x0) * c / nx, 1 if c == 0 else 0.5)
            xb = (x0 + (x1 - x0) * (c + 1) / nx, -1 if c == nx - 1 else -0.5)
            m.box(xa, ya, xb, yb, comment=comment if r == 0 and c == 0 else None)


def slats(m, x0, x1, y0, y1, k, along_x=True, ends=(0.5, 0.5), comment=None):
    """k slats side by side between x0 and x1 (along_x: their joints across x) or y0 and y1, a joint between them
    and `ends` joints at the two ends"""
    for i in range(k):
        if along_x:
            a = (x0 + (x1 - x0) * i / k, ends[0] if i == 0 else 0.5)
            b = (x0 + (x1 - x0) * (i + 1) / k, -(ends[1] if i == k - 1 else 0.5))
            m.box(a if a[1] else a[0], y0, b if b[1] else b[0], y1, comment=comment if i == 0 else None)
        else:
            a = (y0 + (y1 - y0) * i / k, ends[0] if i == 0 else 0.5)
            b = (y0 + (y1 - y0) * (i + 1) / k, -(ends[1] if i == k - 1 else 0.5))
            m.box(x0, a if a[1] else a[0], x1, b if b[1] else b[0], comment=comment if i == 0 else None)


def user_len(name, v, comment):
    """a User cell with a length of its own (a constant: instance::place scales it on a page outside Visio's range)"""
    return (name, f"{n(v)} mm", f"{n(v / 25.4)} in", comment)


C45 = 1 - math.cos(math.pi / 4)


def quarter(m, cx, cy, r, k):
    """quarter k (0 right, 1 top, 2 left, 3 bottom) of a disc of radius r mm in a hole of that radius: a joint from
    the hole's edge, half a joint from each neighbouring quarter (the joints form an X)"""
    th = math.pi / 2 * k
    a0, a1 = th - math.pi / 4, th + math.pi / 4

    def u(a):
        return math.cos(a), math.sin(a)
    q = 0.5 / math.sin(math.pi / 4)
    apex = pj(m, cx, cy, q * u(th)[0], q * u(th)[1])
    p1 = pj(m, cx + r * u(a0)[0], cy + r * u(a0)[1], -u(a0)[0] + 0.5 * u(a0 + math.pi / 2)[0], -u(a0)[1] + 0.5 * u(a0 + math.pi / 2)[1])
    p2 = pj(m, cx + r * u(a1)[0], cy + r * u(a1)[1], -u(a1)[0] + 0.5 * u(a1 - math.pi / 2)[0], -u(a1)[1] + 0.5 * u(a1 - math.pi / 2)[1])
    return [moveto(*apex), lineto(*p1), arcto(*p2, f"Width*{n(r * C45 / m.w)}-User.J*{n(C45)}"), lineto(*apex)]


# ------------------------------------------------------------------------------- lights

def lamp_post():
    d = 450
    m = Real("lamp_post", "Lamp post", T("Mastleuchte", "Lamp post", "Farola de columna", "Lampione a palo", "Lanterne sur mât"),
             T("Mastleuchte mit Zylinderleuchte von oben: runder Leuchtenkopf ohne Ausleger.",
               "Lamp post with a cylindrical post-top luminaire from above: round lamp head without an arm.",
               "Farola de columna con luminaria cilíndrica vista desde arriba: cabeza redonda sin brazo.",
               "Lampione a palo con lanterna cilindrica visto dall'alto: testa rotonda senza braccio.",
               "Lanterne sur mât avec luminaire cylindrique vue de dessus : tête ronde sans crosse."),
             kw(LIGHT_KW, "Mastleuchte, Lampenpfosten, Laterne", "lamp post, post-top light, lantern", "farola, columna, farol",
                "lampione, palo, lanterna", "lanterne, mât, candélabre"),
             "Mastleuchte (SH-214, Visio: „Lampenpfo…“): Leuchtenkopf Ø 0,45 m (Zylinderleuchte auf dem Mast, der Mast darunter\n"
             "verdeckt); Dachring mit Loch, darin der Deckel in vier Vierteln, je mit Fuge (die Fugen bilden ein Kreuz wie das\n"
             "Leuchtenzeichen im Plan).  Anders als die Straßenlaterne ohne Ausleger.", d, d, cap=0.05)
    c = d / 2
    m.area(m.ell(c, c, 225), comment="Dachring")
    m.area(m.ell(c, c, 170), comment="Dachring innen (Loch)")
    for k in range(4):
        m.area(quarter(m, c, c, 170, k), comment="Deckel in vier Vierteln" if k == 0 else None)
    return m


AREA = {1: T("einem Strahler", "one floodlight", "un proyector", "un proiettore", "un projecteur"),
        2: T("zwei Strahlern Rücken an Rücken", "two floodlights back to back", "dos proyectores espalda con espalda",
             "due proiettori contrapposti", "deux projecteurs dos à dos")}


def floodlight(m, x0, x1, out_right, first):
    """a floodlight 0.45 x 0.50 m from x0 to x1 (mm, joints as there), the light's opening as a hole on its outer side"""
    m.box(x0, 0, x1, 500, comment="Strahler" if first else None)
    a = x0[0] if isinstance(x0, tuple) else x0
    if out_right:
        m.box(a + 250, 50, a + 410, 450, comment="Lichtaustritt (Loch)" if first else None)
    else:
        m.box(a + 40, 50, a + 200, 450, comment="Lichtaustritt (Loch)" if first else None)


def area_light(k):
    W = 810 if k == 1 else 1460
    m = Real(f"area_light_{k}", f"Area light {k}",
             T(f"Strahlermast {k}", f"Area light {k}", f"Báculo con proyector {k}", f"Palo con proiettore {k}", f"Mât à projecteur {k}"),
             T(f"Flächenleuchte von oben: Mast mit {AREA[k]['de']} am kurzen Ausleger, für Plätze und Parkplätze.",
               f"Area light from above: pole with {AREA[k]['en']} on a short bracket, for squares and car parks.",
               f"Proyector de área visto desde arriba: báculo con {AREA[k]['es']} en un brazo corto, para plazas y aparcamientos.",
               f"Proiettore per aree visto dall'alto: palo con {AREA[k]['it']} su un braccio corto, per piazze e parcheggi.",
               f"Éclairage de zone vu de dessus : mât avec {AREA[k]['fr']} sur une courte console, pour places et parkings."),
             kw(LIGHT_KW, "Strahler, Flutlicht, Platzbeleuchtung", "floodlight, area lighting, car park lighting", "proyector, alumbrado de áreas",
                "proiettore, illuminazione di aree", "projecteur, éclairage de zone"),
             f"Strahlermast {k} (SH-214, Visio: „Beleuchtung {k}“): {n(W / 1000).replace('.', ',')} x 0,50 m; Mast Ø 16 cm (Ring mit Loch), "
             + ("ein Ausleger von 20 cm nach rechts, daran der Strahler" if k == 1 else "je ein Ausleger von 20 cm nach links und rechts, daran die Strahler")
             + " 0,45 x 0,50 m\nmit dem Lichtaustritt als Loch auf der Außenseite, je mit Fuge.  Deutung: „Beleuchtung“ als Mast mit Flutlichtstrahlern\n"
             "(Platz- und Parkplatzbeleuchtung).", W, 500, cap=0.05)
    if k == 1:
        cx = 80
        m.area(m.ell(cx, 250, 80), comment="Mast")
        m.area(m.ell(cx, 250, 35), comment="Mast (Loch)")
        m.box((160, 0.5), 225, (360, -0.5), 275, comment="Ausleger")
        floodlight(m, (360, 0.5), W, True, True)
    else:
        cx = 730
        floodlight(m, 0, (450, -0.5), False, True)
        m.box((450, 0.5), 225, (650, -0.5), 275, comment="Ausleger")
        m.area(m.ell(cx, 250, 80), comment="Mast")
        m.area(m.ell(cx, 250, 35), comment="Mast (Loch)")
        m.box((810, 0.5), 225, (1010, -0.5), 275)
        floodlight(m, (1010, 0.5), W, True, False)
    return m


def ground_light():
    d = 150
    m = Real("ground_light", "Ground light", T("Bodenleuchte", "Ground light", "Foco empotrado en el suelo", "Faretto da incasso a terra",
                                               "Spot encastré au sol"),
             T("Bodeneinbauleuchte von oben (Ø 15 cm): Rahmen mit vier Schrauben, darin das Glas.",
               "In-ground light from above (Ø 15 cm): frame with four screws, the glass inside.",
               "Foco empotrado en el suelo visto desde arriba (Ø 15 cm): marco con cuatro tornillos y el cristal dentro.",
               "Faretto da incasso a terra visto dall'alto (Ø 15 cm): cornice con quattro viti e il vetro all'interno.",
               "Spot encastré au sol vu de dessus (Ø 15 cm) : cadre à quatre vis, le verre à l'intérieur."),
             kw(LIGHT_KW, "Bodenleuchte, Einbauleuchte, Bodenstrahler", "ground light, in-ground light, uplight", "foco empotrado, luz de suelo",
                "faretto a terra, incasso", "spot encastré, encastré de sol"),
             "Bodenleuchte (SH-214, Visio: „Licht“): Bodeneinbauleuchte Ø 150 mm; Rahmen als Ring mit vier Schrauben (Löcher), darin\n"
             "das Glas mit Fuge.  Deutung: „Licht“ als Bodeneinbauleuchte (Wege, Fassaden).", d, d, cap=0.05)
    c = d / 2
    m.area(m.ell(c, c, 75), comment="Rahmen")
    m.area(m.ell(c, c, 52), comment="Rahmen innen (Loch)")
    m.area(m.ell(c, c, 52, j=1), comment="Glas")
    for i in range(4):
        a = math.pi / 4 + math.pi / 2 * i
        m.area(m.ell(c + 64 * math.cos(a), c + 64 * math.sin(a), 5), comment="Schrauben (Löcher)" if i == 0 else None)
    return m


# ------------------------------------------------------------------------------- street furniture

def waste_container():
    W, H = 1370, 1070
    m = Real("waste_container", "Waste container",
             T("Müllcontainer", "Waste container", "Contenedor de basura", "Cassonetto", "Conteneur à déchets"),
             T("Müllgroßbehälter 1100 l von oben (1,37 x 1,07 m): zweiteiliger Flachdeckel, Griffe an den Seiten.",
               "1100 l waste container from above (1.37 x 1.07 m): two-part flat lid, handles at the sides.",
               "Contenedor de basura de 1100 l visto desde arriba (1,37 x 1,07 m): tapa plana en dos partes, asas laterales.",
               "Cassonetto da 1100 l visto dall'alto (1,37 x 1,07 m): coperchio piatto in due parti, maniglie laterali.",
               "Conteneur à déchets de 1100 l vu de dessus (1,37 x 1,07 m) : couvercle plat en deux parties, poignées latérales."),
             kw(PUBLIC_KW, "Müllcontainer, Müllgroßbehälter, Abfall", "waste container, wheelie bin, refuse", "contenedor, basura, residuos",
                "cassonetto, rifiuti, bidone", "conteneur, déchets, poubelle"),
             "Müllcontainer (SH-214, Visio: „Müllcontai…“): Müllgroßbehälter 1100 l (DIN EN 840), 1,37 x 1,07 m mit den Griffen;\n"
             "Behälterrand als Ring mit Loch, darin zwei Deckelhälften mit je einer Griffmulde (Loch), die Schiebegriffe an den\n"
             "Seiten, je mit Fuge; vorn unten.", W, H, cap=0.03)
    m.box(0, 380, (80, -1), 690, comment="Schiebegriffe")
    m.box((1290, 1), 380, W, 690)
    m.box(80, 0, 1290, H, comment="Behälterrand")
    m.box(140, 60, 1230, 1010, comment="Behälterrand innen (Loch)")
    m.box((140, 1), (60, 1), (685, -0.5), (1010, -1), comment="Deckelhälften")
    m.box((685, 0.5), (60, 1), (1230, -1), (1010, -1))
    for x in (290, 835):
        m.box(x, 130, x + 250, 190, comment="Griffmulden (Löcher)" if x == 290 else None)
    return m


def fire_hydrant():
    W, H = 560, 360
    m = Real("fire_hydrant", "Fire hydrant", T("Überflurhydrant", "Fire hydrant", "Hidrante de columna", "Idrante soprasuolo", "Poteau d'incendie"),
             T("Überflurhydrant von oben: Säule mit Haube und Betätigungsmutter, zwei seitliche B-Abgänge und vorn der A-Abgang.",
               "Pillar fire hydrant from above: column with cap and operating nut, two side outlets and the large outlet in front.",
               "Hidrante de columna visto desde arriba: columna con caperuza y tuerca de maniobra, dos salidas laterales y la grande delante.",
               "Idrante soprasuolo visto dall'alto: colonna con cappello e dado di manovra, due uscite laterali e quella grande davanti.",
               "Poteau d'incendie vu de dessus : colonne avec chapeau et écrou de manœuvre, deux sorties latérales et la grande devant."),
             kw(TRAFFIC_KW, "Hydrant, Überflurhydrant, Löschwasser, Feuerwehr", "fire hydrant, pillar hydrant, fire brigade",
                "hidrante, bomberos, agua contra incendios", "idrante, vigili del fuoco, antincendio", "poteau d'incendie, hydrant, pompiers"),
             "Überflurhydrant (SH-214, Visio: „Feuerhydrant“; NameU „Fire hydrant“, „Hydrant“ ist vergeben): 0,56 x 0,36 m; Säule\n"
             "Ø 0,24 m, darin die Haube (Loch und Fläche mit Fuge) mit der Betätigungsmutter als fünfeckiges Loch; links und rechts\n"
             "je ein B-Abgang, vorn der A-Abgang (Stutzen und Kupplung), alles mit Fuge.", W, H, cap=0.04)
    cx, cy, r = 280, 240, 120
    m.area(m.ell(cx, cy, r), comment="Säule")
    m.area(m.ell(cx, cy, 80), comment="Haube (Loch)")
    m.area(m.ell(cx, cy, 80, j=1), comment="Haube")
    m.area(m.poly([(cx + 32 * math.cos(math.pi / 2 + 2 * math.pi * i / 5), cy + 32 * math.sin(math.pi / 2 + 2 * math.pi * i / 5))
                   for i in range(5)]), comment="Betätigungsmutter (Loch)")
    m.box(0, 185, (60, -0.5), 295, comment="B-Abgänge: Kupplung, Stutzen")
    m.box((60, 0.5), 205, (cx - r, -0.5), 275)
    m.box((W - 60, 0.5), 185, W, 295)
    m.box((cx + r, 0.5), 205, (W - 60, -0.5), 275)
    m.box(cx - 70, 0, cx + 70, (60, -0.5), comment="A-Abgang: Kupplung, Stutzen")
    m.box(cx - 45, (60, 0.5), cx + 45, (cy - r, -0.5))
    return m


def pay_station():
    W, H = 600, 420
    m = Real("pay_station", "Pay station", T("Parkscheinautomat", "Pay station", "Parquímetro", "Parcometro", "Horodateur"),
             T("Parkscheinautomat von oben: Gehäuse mit Solarmodul auf dem Dach, vorn das Bedienfeld mit Anzeige und Kartenschlitz.",
               "Parking pay station from above: housing with a solar module on top, the control panel with display and card slot in front.",
               "Parquímetro visto desde arriba: carcasa con módulo solar arriba, delante el panel con pantalla y ranura.",
               "Parcometro visto dall'alto: armadio con modulo solare sopra, davanti il pannello con display e fessura.",
               "Horodateur vu de dessus : boîtier avec module solaire sur le toit, devant le panneau avec écran et fente."),
             kw(TRAFFIC_KW, "Parkscheinautomat, Parkautomat, Parkuhr, Parkschein", "pay station, parking meter, ticket machine",
                "parquímetro, expendedor de tiques", "parcometro, distributore di biglietti", "horodateur, parcmètre, ticket"),
             "Parkscheinautomat (SH-214, Visio: „Zahlautomat“): 0,60 x 0,42 m; vorn das schräge Bedienfeld mit Anzeige und\n"
             "Kartenschlitz (Löcher), dahinter das Gehäusedach mit dem Solarmodul (Rahmen mit Loch, darin 4 x 2 Zellen), je mit Fuge.\n"
             "Deutung: Zahlautomat als Parkscheinautomat.", W, H, cap=0.04)
    m.box(0, 0, W, (120, -0.5), comment="Bedienfeld")
    m.box(60, 30, 300, 95, comment="Anzeige (Loch)")
    m.box(390, 52, 540, 72, comment="Kartenschlitz (Loch)")
    m.box(0, (120, 0.5), W, H, comment="Gehäusedach")
    m.box(45, 165, 555, 375, comment="Solarmodul (Loch)")
    cells(m, 45, 165, 555, 375, 4, 2, comment="Solarzellen")
    return m


def guard_house():
    W, H, t = 3000, 2500, 175
    m = Real("guard_house", "Guard house", T("Pförtnerhaus", "Guard house", "Caseta de vigilancia", "Guardiola", "Poste de garde"),
             T("Pförtnerhaus im Grundriss (3,00 x 2,50 m): Wände, Fenster nach drei Seiten, Tür hinten und der Tresen am Frontfenster.",
               "Guard house in plan (3.00 x 2.50 m): walls, windows on three sides, the door at the back and the counter at the front window.",
               "Caseta de vigilancia en planta (3,00 x 2,50 m): muros, ventanas en tres lados, la puerta detrás y el mostrador junto a la ventana.",
               "Guardiola in pianta (3,00 x 2,50 m): muri, finestre su tre lati, la porta dietro e il bancone alla finestra anteriore.",
               "Poste de garde en plan (3,00 x 2,50 m) : murs, fenêtres sur trois côtés, la porte à l'arrière et le comptoir à la fenêtre."),
             kw(PUBLIC_KW, "Pförtnerhaus, Pförtnerloge, Wachhaus", "guard house, gatehouse, security booth", "caseta, garita, control de acceso",
                "guardiola, portineria, casotto", "poste de garde, loge, guérite"),
             "Pförtnerhaus (SH-214, Visio: „Wächterhä…“): 3,00 x 2,50 m im Grundriss (geschnitten wie ein Raum): Wände 17,5 cm als\n"
             "vier Eckstücke, Fenster vorn (1,80 m) und an beiden Seiten (1,10 m) als Scheiben in der Wandmitte, hinten die Tür\n"
             "(0,90 m) nach innen offen mit dem Aufschlag als Linie, innen der Tresen am Frontfenster; je mit Fuge.", W, H, cap=0.04)
    m.area(m.poly([(0, 0), (600, 0), (600, t), (t, t), (t, 700), (0, 700)]), comment="Wände (vier Eckstücke)")
    m.area(m.poly([(2400, 0), (W, 0), (W, 700), (W - t, 700), (W - t, t), (2400, t)]))
    m.area(m.poly([(W - t, 1800), (W, 1800), (W, H), (2700, H), (2700, H - t), (W - t, H - t)]))
    m.area(m.poly([(0, 1800), (t, 1800), (t, H - t), (1800, H - t), (1800, H), (0, H)]))
    m.box((600, 1), 57.5, (2400, -1), 117.5, comment="Fenster")
    m.box(57.5, (700, 1), 117.5, (1800, -1))
    m.box(W - 117.5, (700, 1), W - 57.5, (1800, -1))
    m.box((t, 1), (t, 1), (W - t, -1), 600, comment="Tresen")
    m.box(2660, 1425, 2700, (H - t, -1), comment="Türflügel")
    m.area([moveto(*m.P(2700, 1425)), arcto(*m.P(1800, H - t), f"-Width*{n(900 * C45 / W)}")], nofill=True, comment="Aufschlag")
    return m


def boom_gate():
    W, H = 4400, 400
    K = 30
    m = Real("boom_gate", "Boom gate", T("Schranke", "Boom gate", "Barrera", "Sbarra", "Barrière levante"),
             T("Schranke von oben: Antriebssäule und Schlagbaum mit Streifen; die Länge (Säule und Baum) steht in den Shape-Daten.",
               "Boom gate from above: drive column and striped boom; the length (column and boom) is in the shape data.",
               "Barrera vista desde arriba: columna de accionamiento y pluma a rayas; la longitud (columna y pluma) está en los datos de forma.",
               "Sbarra vista dall'alto: colonna motore e asta a strisce; la lunghezza (colonna e asta) è nei dati della forma.",
               "Barrière levante vue de dessus : fût motorisé et lisse rayée ; la longueur (fût et lisse) est dans les données de forme."),
             kw(TRAFFIC_KW, "Schranke, Schlagbaum, Zufahrt, Einfahrtskontrolle", "boom gate, barrier, boom barrier, access control",
                "barrera, pluma, control de acceso", "sbarra, barriera, controllo accessi", "barrière, lisse, contrôle d'accès"),
             "Schranke (SH-214): Antriebssäule 0,40 x 0,40 m (so breit wie das Shape hoch ist) mit der Drehachse als Loch, der Baum\n"
             "10 cm breit mit Fuge daran; Länge 4,40 m in den Shape-Daten (Prop.Length, Säule und Baum).  Der Baum ist in Felder von\n"
             f"0,50 m in echter Länge geteilt (User.P, bis {K}), jedes zweite ein Loch mit Rand (die rot-weißen Streifen); ein längerer\n"
             "Baum verteilt sie weiter, die über User.N sind ausgeblendet.", W, H, cap=0.05)
    m.cells(Width=sized("Length"))
    m.prop_rows.append(length_row("Length", T("Länge", "Length", "Longitud", "Lunghezza", "Longueur"),
                                  T("Länge der Schranke (Antriebssäule und Baum)", "Length of the boom gate (column and boom)",
                                    "Longitud de la barrera (columna y pluma)", "Lunghezza della sbarra (colonna e asta)",
                                    "Longueur de la barrière (fût et lisse)"), W))
    m.user_rows += [user_len("P", 500, "Länge eines Felds des Baums (echte Länge)"),
                    ("X0", "Height+User.J", None, "Anfang des Baums (die Säule ist so breit wie das Shape hoch)"),
                    ("B", "Width-User.X0", None, "Länge des Baums"),
                    ("N", f"MAX(1,MIN({K},ROUND(User.B/User.P,0)))", None, f"Felder über die Länge (1 bis {K})"),
                    ("E", "Height*0.05", None, "Rand der Löcher (2 cm)")]
    m.area(rect("0", "0", "Height", "Height"), comment="Antriebssäule")
    m.area([ellipse("Height*0.62", "Height*0.5", "Height*0.12", "Height*0.12")], comment="Drehachse (Loch)")
    m.area(rect("User.X0", "Height*0.375", "Width", "Height*0.625"), comment="Baum")
    first = True
    for i in range(1, K, 2):
        xa = f"User.X0+User.B*MIN({i},User.N)/User.N+User.E"
        xb = f"User.X0+User.B*MIN({i + 1},User.N)/User.N-User.E"
        m.area(rect(xa, "Height*0.425", xb, "Height*0.575"), noshow=f"User.N<{i + 1}",
               comment="Streifen (Löcher, die über User.N ausgeblendet)" if first else None)
        first = False
    return m


def street_bollard():
    d = 200
    m = Real("street_bollard", "Street bollard", T("Poller", "Street bollard", "Bolardo", "Dissuasore", "Borne"),
             T("Poller von oben (Ø 20 cm): Rohr mit Kappe.", "Bollard from above (Ø 20 cm): tube with its cap.",
               "Bolardo visto desde arriba (Ø 20 cm): tubo con su tapa.", "Dissuasore visto dall'alto (Ø 20 cm): tubo con il cappuccio.",
               "Borne vue de dessus (Ø 20 cm) : tube avec son chapeau."),
             kw(TRAFFIC_KW, "Poller, Absperrpfosten, Sperrpfosten", "bollard, post, traffic bollard", "bolardo, pilona",
                "dissuasore, paletto, colonnina", "borne, potelet, bollard"),
             "Poller (SH-214; NameU „Street bollard“, „Bollard“ ist vergeben): Rohr Ø 200 mm als Ring (Wand 12 mm), darin die Kappe\n"
             "mit Fuge, in ihrer Mitte die Öse als Loch.", d, d, cap=0.05)
    m.area(m.ell(100, 100, 100), comment="Rohr")
    m.area(m.ell(100, 100, 88), comment="Rohr innen (Loch)")
    m.area(m.ell(100, 100, 88, j=1), comment="Kappe")
    m.area(m.ell(100, 100, 22), comment="Öse (Loch)")
    return m


RACKS = 15


def bicycle_rack():
    pitch, count, H = 1200, 5, 1000
    m = Real("bicycle_rack", "Bicycle rack", T("Fahrradständer", "Bicycle rack", "Aparcabicicletas", "Rastrelliera per biciclette", "Arceaux à vélos"),
             T("Reihe von Anlehnbügeln von oben; ziehen Sie die Breite oder setzen Sie Anzahl und Abstand in den Shape-Daten.",
               "Row of bicycle stands (hoops) from above; drag the width or set number and spacing in the shape data.",
               "Fila de soportes para bicicletas vista desde arriba; arrastre la anchura o fije número y separación en los datos de forma.",
               "Fila di archetti portabiciclette vista dall'alto; trascinare la larghezza o impostare numero e interasse nei dati della forma.",
               "Rangée d'arceaux à vélos vue de dessus ; tirez la largeur ou réglez le nombre et l'entraxe dans les données de forme."),
             kw(PUBLIC_KW, "Fahrradständer, Anlehnbügel, Fahrradparken", "bicycle rack, bike stand, bike parking", "aparcabicicletas, bicicleta, soporte",
                "rastrelliera, portabiciclette, bicicletta", "arceau, stationnement vélo, vélo"),
             f"Fahrradständer (SH-214, Visio: „Fahrradgest…“): Anlehnbügel (Rohr Ø 6 cm, 0,70 m zwischen aufgedübelten Fußplatten\n"
             f"15 x 15 cm, 1,00 m lang) im Abstand von 1,20 m; Prop.Count 1 bis {RACKS} Bügel zu Prop.Spacing, Width = Anzahl x Abstand\n"
             "(Ziehen schickt per SETATREF die gerundete Anzahl in die Shape-Daten); die Bügel über User.N liegen auf dem letzten und\n"
             "sind ausgeblendet.  Deutung: Fahrradgestell als Reihe von Anlehnbügeln, 5 Bügel.", pitch * count, H, cap=0.02)
    m.cells(Width=(f"SETATREF(Prop.Count,SETATREFEVAL(MAX(1,MIN({RACKS},ROUND((SETATREFEXPR()+0 m)/Prop.Spacing,0)))))*Prop.Spacing",
                   f"SETATREF(Prop.Count,SETATREFEVAL(MAX(1,MIN({RACKS},ROUND((SETATREFEXPR()+0 ft)/Prop.Spacing,0)))))*Prop.Spacing"))
    m.user_rows.append(("N", f"INT(MAX(1,MIN({RACKS},Prop.Count)))", None, f"Bügel 1 bis {RACKS}"))
    m.prop_rows += [{"name": "Count", "label": T("Bügel", "Stands", "Soportes", "Archetti", "Arceaux"),
                     "prompt": T(f"Anzahl der Bügel (1 bis {RACKS}); Ziehen an der Breite ändert sie",
                                 f"Number of stands (1 to {RACKS}); dragging the width changes it",
                                 f"Número de soportes (1 a {RACKS}); arrastrar la anchura lo cambia",
                                 f"Numero di archetti (da 1 a {RACKS}); trascinare la larghezza lo cambia",
                                 f"Nombre d'arceaux (1 à {RACKS}) ; tirer la largeur le modifie"),
                     "type": 2, "format": '"0"', "value": str(count)},
                    length_row("Spacing", T("Bügelabstand", "Stand spacing", "Separación", "Interasse", "Entraxe"),
                               T("Abstand der Bügel (Mitte zu Mitte)", "Distance between the stands (centre to centre)",
                                 "Distancia entre soportes (de eje a eje)", "Distanza tra gli archetti (da asse ad asse)",
                                 "Distance entre les arceaux (d'axe en axe)"), pitch)]
    for i in range(RACKS):
        c = "Width*0.5/User.N" if i == 0 else f"Width*(MIN({i},User.N-1)+0.5)/User.N"
        hide = None if i == 0 else f"User.N<{i + 1}"
        m.area(rect(f"{c}-Height*0.075", "0", f"{c}+Height*0.075", "Height*0.15"), noshow=hide,
               comment="Bügel: Fußplatte, Rohr, Fußplatte (die über User.N ausgeblendet)" if i == 0 else None)
        m.area(rect(f"{c}-Height*0.03", "Height*0.15+User.J", f"{c}+Height*0.03", "Height*0.85-User.J"), noshow=hide)
        m.area(rect(f"{c}-Height*0.075", "Height*0.85", f"{c}+Height*0.075", "Height"), noshow=hide)
    return m


def manhole_cover():
    d = 850
    m = Real("manhole_cover", "Manhole cover", T("Schachtdeckel", "Manhole cover", "Tapa de registro", "Chiusino", "Tampon de regard"),
             T("Schachtabdeckung von oben: quadratischer Rahmen mit rundem Deckel (lichte Weite 625 mm), Lüftungs- und Aushebeöffnungen.",
               "Manhole cover from above: square frame with a round lid (clear opening 625 mm), vent holes and lifting slots.",
               "Tapa de registro vista desde arriba: marco cuadrado con tapa redonda (paso libre 625 mm), orificios de ventilación y de elevación.",
               "Chiusino visto dall'alto: telaio quadrato con coperchio rotondo (luce netta 625 mm), fori di aerazione e di sollevamento.",
               "Tampon de regard vu de dessus : cadre carré avec couvercle rond (passage libre 625 mm), trous d'aération et de levage."),
             kw(TRAFFIC_KW, "Schachtdeckel, Kanaldeckel, Schachtabdeckung, Kanalisation", "manhole cover, sewer, inspection chamber",
                "tapa de registro, alcantarilla, pozo", "chiusino, tombino, pozzetto, fognatura", "tampon, regard, égout"),
             "Schachtdeckel (SH-214, Visio: „Einsteigesc…“; NameU „Manhole cover“, „Manhole“ ist vergeben): Schachtabdeckung nach\n"
             "DIN EN 124, lichte Weite 625 mm; Rahmen 0,85 x 0,85 m mit rundem Loch (Ø 660 mm), darin der Deckel mit Fuge, im Deckel\n"
             "acht Lüftungsöffnungen und zwei Aushebeschlitze (Löcher).  Deutung: Einsteigeschacht als seine Abdeckung von oben.",
             d, d, cap=0.03)
    c = d / 2
    m.box(0, 0, d, d, comment="Rahmen")
    m.area(m.ell(c, c, 330), comment="Rahmen innen (Loch)")
    m.area(m.ell(c, c, 330, j=1), comment="Deckel")
    for i in range(8):
        a = math.pi / 8 + math.pi / 4 * i
        m.area(m.ell(c + 160 * math.cos(a), c + 160 * math.sin(a), 18), comment="Lüftungsöffnungen (Löcher)" if i == 0 else None)
    for s in (-1, 1):
        m.box(c + s * 250 - 30, c - 14, c + s * 250 + 30, c + 14, comment="Aushebeschlitze (Löcher)" if s < 0 else None)
    return m


def drain_grate():
    W, H = 500, 300
    m = Real("drain_grate", "Drain grate", T("Straßenablauf", "Drain grate", "Sumidero", "Caditoia", "Avaloir"),
             T("Straßenablauf (Gully) von oben, 50 x 30 cm: Rahmen und Rost mit Schlitzen.",
               "Street drain (gully) from above, 50 x 30 cm: frame and grate with slots.",
               "Sumidero de calzada visto desde arriba, 50 x 30 cm: marco y rejilla con ranuras.",
               "Caditoia stradale vista dall'alto, 50 x 30 cm: telaio e griglia con fessure.",
               "Avaloir de chaussée vu de dessus, 50 x 30 cm : cadre et grille à fentes."),
             kw(TRAFFIC_KW, "Gully, Straßenablauf, Rost, Entwässerung", "drain, gully, grating, drainage", "sumidero, rejilla, imbornal",
                "caditoia, tombino, griglia", "avaloir, grille, bouche d'égout"),
             "Straßenablauf (SH-214, Visio: „Abfluss“): Aufsatz 500 x 300 mm (DIN 19583); Rahmen als Ring mit Loch, darin der Rost\n"
             "mit Fuge und sechs Schlitzen quer zur Länge (Löcher).  Deutung: Abfluss als Straßenablauf.", W, H, cap=0.04)
    m.box(0, 0, W, H, comment="Rahmen")
    m.box(40, 40, W - 40, H - 40, comment="Rahmen innen (Loch)")
    m.box((40, 1), (40, 1), (W - 40, -1), (H - 40, -1), comment="Rost")
    for i in range(6):
        x = 250 + (i - 2.5) * 56
        m.box(x - 13, 75, x + 13, 225, comment="Schlitze (Löcher)" if i == 0 else None)
    return m


def wheelchair_symbol():
    d = 1500
    m = Real("wheelchair_symbol", "Wheelchair marking",
             T("Rollstuhl-Markierung", "Wheelchair marking", "Marca de silla de ruedas", "Segnaletica disabili", "Marquage fauteuil roulant"),
             T("Bodenmarkierung für Behindertenstellplätze (1,50 x 1,50 m): Rollstuhl in Weiß auf farbigem Feld; auf den Stellplatz legen.",
               "Ground marking for accessible parking spaces (1.50 x 1.50 m): a wheelchair in white on a coloured square; place it on the space.",
               "Marca vial para plazas accesibles (1,50 x 1,50 m): silla de ruedas en blanco sobre un cuadro de color; colóquela sobre la plaza.",
               "Segnaletica orizzontale per posti disabili (1,50 x 1,50 m): sedia a rotelle bianca su un riquadro colorato; posizionarla sul posto.",
               "Marquage au sol des places PMR (1,50 x 1,50 m) : fauteuil roulant en blanc sur un carré de couleur ; posez-le sur la place."),
             kw(TRAFFIC_KW, "Rollstuhl, barrierefrei, Behindertenparkplatz, Markierung", "wheelchair, accessible, disabled parking, marking",
                "silla de ruedas, accesible, plaza PMR", "sedia a rotelle, accessibile, posto disabili", "fauteuil roulant, accessible, place PMR"),
             "Rollstuhl-Markierung (SH-214, Visio: „Barrierefrei…“): Feld 1,50 x 1,50 m in der kräftigeren Füllung des Designs ohne\n"
             "Umriss, darauf ein Rollstuhl von der Seite in Weiß (THEMEVAL(\"Light\")), Strichbreite 10 cm in echter Größe (User.MW,\n"
             "höchstens 7 % der kleineren Seite), runde Enden.  Eigene Zeichnung: der Rollstuhl ohne Person (großes Rad mit Nabe,\n"
             "Lenkrad, Sitz, Lehne mit Schiebegriff, Armlehne, Fußstütze), kein Nachbau des internationalen Zeichens.",
             d, d, cap=0.02, paper=True)
    m.cells(QuickStyleFillMatrix=MID_FILL, LineColor=LIGHT, LineWeight="User.MW/User.S", LineCap="0", LinePattern="1")
    m.user_rows += [user_len("M0", 100, "Strichbreite in echter Größe"),
                    ("MW", "MIN(User.M0,MIN(Width,Height)*0.07)", None, "Strichbreite, höchstens 7 % der kleineren Seite")]
    m.area(m.rect(0, 0, d, d), noline=True, comment="Feld")
    rows = [ellipse(*m.P(620, 580), f"Width*{n(360 / d)}", f"Height*{n(360 / d)}"),
            ellipse(*m.P(620, 580), f"Width*{n(40 / d)}", f"Height*{n(40 / d)}"),
            ellipse(*m.P(1160, 300), f"Width*{n(80 / d)}", f"Height*{n(80 / d)}")]
    rows += m.lines([[(260, 1300), (380, 1300), (430, 860), (1030, 860), (1160, 420)],
                     [(470, 1070), (880, 1070), (880, 860)],
                     [(1110, 590), (1300, 590)]])
    m.geom(rows, nofill=True, comment="Rollstuhl (weiß): Rad mit Nabe, Lenkrad, Lehne mit Schiebegriff, Sitz, Vorderrahmen, Armlehne, Fußstütze")
    return m


# ------------------------------------------------------------------------------- garden furniture

def outdoor_bench():
    W, H = 2000, 450
    m = Real("outdoor_bench", "Outdoor bench", T("Bank ohne Lehne", "Outdoor bench", "Banco sin respaldo", "Panca senza schienale",
                                                 "Banquette sans dossier"),
             T("Sitzbank ohne Lehne von oben (2,00 x 0,45 m): Querlatten zwischen zwei Wangen, von beiden Seiten nutzbar.",
               "Backless outdoor bench from above (2.00 x 0.45 m): cross slats between two end frames, usable from both sides.",
               "Banco sin respaldo visto desde arriba (2,00 x 0,45 m): listones transversales entre dos laterales, utilizable por ambos lados.",
               "Panca senza schienale vista dall'alto (2,00 x 0,45 m): doghe trasversali tra due fiancate, utilizzabile dai due lati.",
               "Banquette sans dossier vue de dessus (2,00 x 0,45 m) : lattes transversales entre deux flasques, utilisable des deux côtés."),
             kw(PUBLIC_KW, "Bank, Sitzbank, Hockerbank", "bench, backless bench, seat", "banco, asiento, banqueta", "panca, seduta, panchina",
                "banquette, banc, assise"),
             "Bank ohne Lehne (SH-214, Visio: „Bank für den Außenbereich“): 2,00 x 0,45 m; Wangen an den Enden über die ganze Tiefe,\n"
             "dazwischen 15 Querlatten, alle mit Fuge.  Deutung: Bank für den Außenbereich als Sitzbank ohne Lehne (die Parkbank hat\n"
             "eine).", W, H, color=WOOD, cap=0.05)
    m.box(0, 0, (60, -0.5), H, comment="Wangen")
    m.box((W - 60, 0.5), 0, W, H)
    slats(m, 60, W - 60, 0, H, 15, comment="Querlatten")
    return m


def garden_chair():
    W, H = 560, 600
    m = Real("garden_chair", "Garden chair", T("Gartenstuhl", "Garden chair", "Silla de jardín", "Sedia da giardino", "Chaise de jardin"),
             T("Gartenstuhl mit Armlehnen von oben: Sitz aus drei Latten, Rückenlehne hinten.",
               "Garden chair with armrests from above: seat of three slats, the backrest behind.",
               "Silla de jardín con reposabrazos vista desde arriba: asiento de tres listones, respaldo detrás.",
               "Sedia da giardino con braccioli vista dall'alto: seduta a tre doghe, schienale dietro.",
               "Chaise de jardin avec accoudoirs vue de dessus : assise de trois lattes, dossier derrière."),
             kw(GARDEN_KW, "Gartenstuhl, Stuhl, Armlehnstuhl", "garden chair, chair, armchair", "silla, sillón, silla de exterior",
                "sedia, poltroncina, sedia da esterno", "chaise, fauteuil, chaise d'extérieur"),
             "Gartenstuhl (SH-214, Visio: „Gartenstuhl“): 0,56 x 0,60 m; Armlehnen an den Seiten (vorn 8 cm kürzer), dazwischen der\n"
             "Sitz aus drei Latten und hinten die Rückenlehne, alle mit Fuge; vorn unten.", W, H, color=WOOD, cap=0.05)
    m.box(0, 80, (60, -0.5), H, comment="Armlehnen")
    m.box((W - 60, 0.5), 80, W, H)
    slats(m, (60, 0.5), (W - 60, -0.5), 0, 440, 3, along_x=False, ends=(0, 0.5), comment="Sitzlatten")
    m.box((60, 0.5), (440, 0.5), (W - 60, -0.5), H, comment="Rückenlehne")
    return m


def deck_chair():
    W, H = 600, 1400
    m = Real("deck_chair", "Deck chair", T("Liegestuhl", "Deck chair", "Tumbona plegable", "Sedia a sdraio", "Transat"),
             T("Klappbarer Liegestuhl von oben (1,40 x 0,60 m): Holzrahmen mit gestreifter Bespannung, Kopfende oben.",
               "Folding deck chair from above (1.40 x 0.60 m): wooden frame with striped canvas, head end at the top.",
               "Tumbona plegable vista desde arriba (1,40 x 0,60 m): bastidor de madera con lona a rayas, cabecera arriba.",
               "Sedia a sdraio vista dall'alto (1,40 x 0,60 m): telaio in legno con tela a strisce, testa in alto.",
               "Transat vu de dessus (1,40 x 0,60 m) : cadre en bois avec toile rayée, tête en haut."),
             kw(GARDEN_KW, "Liegestuhl, Strandstuhl, Klappliege", "deck chair, beach chair, folding chair", "tumbona, hamaca, silla de playa",
                "sdraio, sedia pieghevole, lettino", "transat, chaise longue, chilienne"),
             "Liegestuhl (SH-214, Visio: „Liegestuhl“): 1,40 x 0,60 m, die Länge senkrecht (Kopfende oben wie die Liege von JD46); zwei\n"
             "Holme an den Seiten, Querstäbe oben und unten, dazwischen die Bespannung in drei Streifen, beim Knick zwischen Sitz und\n"
             "Lehne geteilt, alle mit Fuge.", W, H, color=WOOD, cap=0.04)
    m.box(0, 0, (45, -0.5), H, comment="Holme")
    m.box((W - 45, 0.5), 0, W, H)
    m.box((45, 0.5), 0, (W - 45, -0.5), (60, -0.5), comment="Querstäbe")
    m.box((45, 0.5), (H - 60, 0.5), (W - 45, -0.5), H)
    first = True
    for y0, y1 in (((60, 0.5), (620, -0.5)), ((620, 0.5), (H - 60, -0.5))):
        for i in range(3):
            xa = (45 + 170 * i, 0.5)
            xb = (45 + 170 * (i + 1), -0.5)
            m.box(xa, y0, xb, y1, comment="Bespannung (drei Streifen, Sitz und Lehne)" if first else None)
            first = False
    return m


def parasol():
    d = 3000
    m = Real("parasol", "Parasol", T("Sonnenschirm", "Parasol", "Sombrilla", "Ombrellone", "Parasol"),
             T("Sonnenschirm von oben: achteckiges Dach aus acht Segmenten um die Spitze; Durchmesser in den Shape-Daten.",
               "Parasol from above: octagonal canopy of eight segments around the top; diameter in the shape data.",
               "Sombrilla vista desde arriba: toldo octogonal de ocho segmentos alrededor de la punta; diámetro en los datos de forma.",
               "Ombrellone visto dall'alto: tetto ottagonale di otto spicchi intorno alla punta; diametro nei dati della forma.",
               "Parasol vu de dessus : toile octogonale de huit pans autour du sommet ; diamètre dans les données de forme."),
             kw(GARDEN_KW, "Sonnenschirm, Schirm, Marktschirm", "parasol, sunshade, patio umbrella", "sombrilla, parasol, sombra",
                "ombrellone, parasole, ombra", "parasol, ombrelle, ombre"),
             "Sonnenschirm (SH-214, Visio: „Regenschirm“): Ø 3,00 m über die Flächen (Prop.Diameter), achteckig; acht Segmente zwischen\n"
             "den Streben (die Fugen), in der Mitte die Spitze Ø 0,24 m, je mit Fuge.  Deutung: der Regenschirm der Außenanlagen als\n"
             "Sonnenschirm.", d, d, size="Diameter", cap=0.02)
    c = d / 2
    rv = c / math.cos(math.pi / 8)
    ri = 120 / math.cos(math.pi / 8) + 1
    m.area(m.ell(c, c, 120), comment="Spitze")
    for i in range(8):
        a0 = math.pi / 8 + math.pi / 4 * i
        a1 = a0 + math.pi / 4
        pts = [(c + ri * math.cos(a0), c + ri * math.sin(a0)), (c + rv * math.cos(a0), c + rv * math.sin(a0)),
               (c + rv * math.cos(a1), c + rv * math.sin(a1)), (c + ri * math.cos(a1), c + ri * math.sin(a1))]
        pts = [(round(x, 2), round(y, 2)) for x, y in pts]
        m.area(m.poly(inset(pts, [0.5, 0, 0.5, 1])), comment="Segmente zwischen den Streben" if i == 0 else None)
    return m


def patio_table():
    d, r = 1000, 500
    m = Real("patio_table", "Patio table", T("Gartentisch", "Patio table", "Mesa de jardín", "Tavolo da giardino", "Table de jardin"),
             T("Runder Gartentisch von oben (Ø 1,00 m): Platte aus fünf Latten, in der Mitte das Loch für den Sonnenschirm.",
               "Round patio table from above (Ø 1.00 m): top of five slats, the hole for the parasol in the middle.",
               "Mesa de jardín redonda vista desde arriba (Ø 1,00 m): tablero de cinco listones, en el centro el orificio para la sombrilla.",
               "Tavolo da giardino rotondo visto dall'alto (Ø 1,00 m): piano a cinque doghe, al centro il foro per l'ombrellone.",
               "Table de jardin ronde vue de dessus (Ø 1,00 m) : plateau de cinq lattes, au milieu le trou du parasol."),
             kw(GARDEN_KW, "Gartentisch, Tisch, Terrassentisch", "patio table, garden table, table", "mesa, mesa de terraza, mesa redonda",
                "tavolo, tavolo da esterno, tavolo rotondo", "table, table de terrasse, table ronde"),
             "Gartentisch (SH-214, Visio: „Tisch“): rund Ø 1,00 m, Platte aus fünf Latten von 0,20 m (die äußeren Kreisabschnitte), alle\n"
             "mit Fuge, in der mittleren das Schirmloch Ø 5 cm.  Deutung: Tisch als runder Gartentisch (der Picknick-Tisch ist der\n"
             "rechteckige mit Bänken).", d, d, color=WOOD, cap=0.03)
    c = d / 2

    def edge(y, k):
        """the slat edge at y (mm from the centre) moved by k joints along y: its x (mm) and the joints of x on the circle"""
        x = math.sqrt(r * r - y * y)
        return x, -y / x * k

    def sag(y0, y1):
        x0, x1 = math.sqrt(r * r - y0 * y0), math.sqrt(r * r - y1 * y1)
        ch = math.hypot(x1 - x0, y1 - y0)
        return r - math.sqrt(r * r - ch * ch / 4)
    bands = [(-300, 0.5), (-100, 0.5), (100, 0.5), (300, 0.5)]
    # the outer slats: segments of the circle
    for y, k, top in ((-300, -0.5, False), (300, 0.5, True)):
        x, jx = edge(y, k)
        s = f"Width*{n((r - abs(y)) / d)}-User.J*0.5"
        if top:
            rows = [moveto(*pj(m, c + x, c + y, jx, k)), arcto(*pj(m, c - x, c + y, -jx, k), s), lineto(*pj(m, c + x, c + y, jx, k))]
        else:
            rows = [moveto(*pj(m, c - x, c + y, -jx, k)), arcto(*pj(m, c + x, c + y, jx, k), s), lineto(*pj(m, c - x, c + y, -jx, k))]
        m.area(rows, comment="Latten (außen Kreisabschnitte)" if not top else None)
    for (ya, _), (yb, _) in zip(bands, bands[1:]):
        xa, ja = edge(ya, 0.5)
        xb, jb = edge(yb, -0.5)
        s = f"Width*{n(sag(ya, yb) / d)}"
        m.area([moveto(*pj(m, c - xa, c + ya, -ja, 0.5)), lineto(*pj(m, c + xa, c + ya, ja, 0.5)),
                arcto(*pj(m, c + xb, c + yb, jb, -0.5), s), lineto(*pj(m, c - xb, c + yb, -jb, -0.5)),
                arcto(*pj(m, c - xa, c + ya, -ja, 0.5), s)])
    m.area(m.ell(c, c, 25), comment="Schirmloch (Loch)")
    return m


def boulder():
    W, H = 1400, 1000
    m = Real("boulder", "Boulder", T("Findling", "Boulder", "Roca", "Masso", "Rocher"),
             T("Findling von oben: unregelmäßiger Stein mit Flächen (Facetten); Länge und Breite in den Shape-Daten.",
               "Boulder from above: irregular stone with facets; length and width in the shape data.",
               "Roca vista desde arriba: piedra irregular con caras; longitud y anchura en los datos de forma.",
               "Masso visto dall'alto: pietra irregolare con facce; lunghezza e larghezza nei dati della forma.",
               "Rocher vu de dessus : pierre irrégulière à facettes ; longueur et largeur dans les données de forme."),
             kw(GARDEN_KW, "Findling, Felsbrocken, Stein, Naturstein", "boulder, rock, stone, natural stone", "roca, piedra, peñasco",
                "masso, roccia, pietra", "rocher, bloc, pierre"),
             "Findling (SH-214, Visio: „Felsbrocken“): 1,40 x 1,00 m (Prop.Length, Prop.Width), unregelmäßiger Umriss aus neun geraden\n"
             "Kanten; die Oberseite als sechseckige Fläche, ringsum sechs Flanken, alle mit Fuge (die Fugen sind die Grate).",
             W, H, size=("Length", "AreaWidth"), color=STONE, cap=0.04)
    o = [(120, 80), (620, 0), (1080, 60), (W, 380), (1330, 760), (980, H), (460, 940), (90, 720), (0, 360)]
    c = [(420, 330), (860, 300), (1040, 470), (870, 720), (520, 730), (340, 520)]
    at = [0, 2, 3, 5, 6, 8]   # the corner of the outline each corner of the top joins
    for i in range(6):
        a, b = at[i], at[(i + 1) % 6]
        outer = [o[j % 9] for j in range(a, b + (9 if b < a else 0) + 1)]
        pts = outer + [c[(i + 1) % 6], c[i]]
        ds = [0] * (len(outer) - 1) + [0.5, 0.5, 0.5]
        assert ccw(pts)
        m.area(m.poly(inset(pts, ds)), comment="Flanken" if i == 0 else None)
    assert ccw(c)
    m.area(m.poly(inset(c, [0.5] * 6)), comment="Oberseite")
    return m


def bird_bath():
    d = 600
    m = Real("bird_bath", "Bird bath", T("Vogeltränke", "Bird bath", "Bebedero para pájaros", "Abbeveratoio per uccelli", "Bain d'oiseaux"),
             T("Vogeltränke von oben (Ø 0,60 m): Schale mit gewelltem Rand, darin das Wasser.",
               "Bird bath from above (Ø 0.60 m): bowl with a scalloped rim, the water inside.",
               "Bebedero para pájaros visto desde arriba (Ø 0,60 m): cuenco de borde ondulado con el agua dentro.",
               "Abbeveratoio per uccelli visto dall'alto (Ø 0,60 m): vasca con bordo ondulato, l'acqua all'interno.",
               "Bain d'oiseaux vu de dessus (Ø 0,60 m) : vasque au bord festonné, l'eau à l'intérieur."),
             kw(GARDEN_KW, "Vogeltränke, Vogelbad, Schale", "bird bath, bird bowl, garden ornament", "bebedero, pájaros, fuente",
                "abbeveratoio, uccelli, vasca", "bain d'oiseaux, abreuvoir, oiseaux"),
             "Vogeltränke (SH-214): Schale Ø 0,60 m mit gewelltem Rand (zwölf flache Bögen) als Ring mit Loch, darin das Wasser mit\n"
             "Fuge.", d, d, color=STONE, cap=0.04)
    c = d / 2
    m.area(m.lobes(c, c, 285, 12, 0.16, phase=math.pi / 12), comment="Schale")
    m.area(m.ell(c, c, 215), comment="Schale innen (Loch)")
    m.area(m.ell(c, c, 215, j=1), comment="Wasser")
    return m


def barbecue():
    W, H = 740, 570
    m = Real("barbecue", "Barbecue", T("Grill", "Barbecue", "Barbacoa", "Barbecue", "Barbecue"),
             T("Kugelgrill von oben ohne Deckel (Ø 0,57 m): Kessel mit Rost und zwei Griffen.",
               "Kettle barbecue from above without its lid (Ø 0.57 m): bowl with grate and two handles.",
               "Barbacoa de caldera vista desde arriba sin tapa (Ø 0,57 m): cuba con parrilla y dos asas.",
               "Barbecue a carbone visto dall'alto senza coperchio (Ø 0,57 m): braciere con griglia e due maniglie.",
               "Barbecue boule vu de dessus sans couvercle (Ø 0,57 m) : cuve avec grille et deux poignées."),
             kw(GARDEN_KW, "Grill, Kugelgrill, Grillplatz, Holzkohle", "barbecue, grill, kettle grill, charcoal", "barbacoa, parrilla, carbón",
                "barbecue, griglia, carbonella", "barbecue, gril, charbon"),
             "Grill (SH-214): Kugelgrill Ø 0,57 m, 0,74 x 0,57 m mit den Griffen; Kesselrand als Ring mit Loch, darin der Rost mit Fuge\n"
             "und sieben Schlitzen (Löcher, außen kürzer), die Griffe links und rechts mit Fuge.", W, H, cap=0.04)
    cx, cy, r = W / 2, H / 2, 285
    m.box(0, cy - 45, (cx - r, -1), cy + 45, comment="Griffe")
    m.box((cx + r, 1), cy - 45, W, cy + 45)
    m.area(m.ell(cx, cy, r), comment="Kessel")
    m.area(m.ell(cx, cy, 250), comment="Kessel innen (Loch)")
    m.area(m.ell(cx, cy, 250, j=1), comment="Rost")
    for i in range(7):
        dx = (i - 3) * 60
        h = math.sqrt(200 ** 2 - (abs(dx) + 10) ** 2)
        m.box(cx + dx - 10, cy - h, cx + dx + 10, cy + h, comment="Schlitze im Rost (Löcher)" if i == 0 else None)
    return m


# ------------------------------------------------------------------------------- traffic

BUMP_K = 40


def speed_bump():
    W, H = 4000, 600
    m = Real("speed_bump", "Speed bump", T("Bodenschwelle", "Speed bump", "Banda reductora", "Dosso rallentatore", "Ralentisseur"),
             T("Bodenschwelle quer über die Fahrbahn mit weißer Schrägschraffur; Länge und Breite in den Shape-Daten.",
               "Speed bump across the carriageway with white diagonal hatching; length and width in the shape data.",
               "Banda reductora transversal a la calzada con rayado diagonal blanco; longitud y anchura en los datos de forma.",
               "Dosso rallentatore trasversale alla carreggiata con tratteggio diagonale bianco; lunghezza e larghezza nei dati della forma.",
               "Ralentisseur en travers de la chaussée avec hachures diagonales blanches ; longueur et largeur dans les données de forme."),
             kw(TRAFFIC_KW, "Bodenschwelle, Temposchwelle, Verkehrsberuhigung", "speed bump, speed hump, traffic calming",
                "banda reductora, resalto, reductor de velocidad", "dosso, rallentatore, moderazione del traffico",
                "ralentisseur, dos-d'âne, modération du trafic"),
             "Bodenschwelle (SH-214, Visio: „Bodenschw…“): 4,00 x 0,60 m (Prop.Length quer über die Fahrbahn, Prop.Width in\n"
             "Fahrtrichtung); Asphalt in der kräftigeren Füllung des Designs ohne Umriss, weiß markiert (Strichbreite 8 cm, User.MW,\n"
             f"höchstens 15 % der Breite): die beiden Kanten und ein Schrägstrich je 0,50 m in echter Länge (User.P, bis {BUMP_K}; eine\n"
             "längere Schwelle verteilt sie weiter), die über User.N liegen auf dem letzten.", W, H, size=("Length", "AreaWidth"),
             color=ASPHALT, cap=0.02, paper=True)
    m.cells(QuickStyleFillMatrix=MID_FILL, LineColor=LIGHT, LineWeight="User.MW/User.S", LineCap="1", LinePattern="1")
    m.user_rows += [user_len("M0", 80, "Strichbreite in echter Größe"),
                    ("MW", "MIN(User.M0,Height*0.15)", None, "Strichbreite, höchstens 15 % der Breite"),
                    user_len("P", 500, "Abstand der Schrägstriche (echte Länge)"),
                    ("N", f"MAX(1,MIN({BUMP_K},ROUND(Width/User.P,0)))", None, f"Schrägstriche über die Länge (1 bis {BUMP_K})")]
    m.area(rect("0", "0", "Width", "Height"), noline=True, comment="Schwelle")
    rows = seg("0", "User.MW*0.5", "Width", "User.MW*0.5") + seg("0", "Height-User.MW*0.5", "Width", "Height-User.MW*0.5")
    for i in range(BUMP_K):
        k = "0" if i == 0 else f"MIN({i},User.N-1)"
        rows += seg(f"Width*({k}+0.25)/User.N", "User.MW", f"Width*({k}+0.75)/User.N", "Height-User.MW")
    m.geom(rows, nofill=True, comment="Markierung: Kanten und Schrägstriche (die über User.N auf dem letzten)")
    return m


def entrance_gate():
    m = opening("entrance_gate", "Entrance gate",
                T("Einfahrtstor", "Entrance gate", "Puerta de entrada", "Cancello d'ingresso", "Portail d'entrée"),
                T("Zweiflügeliges Einfahrtstor (4 m): rastet in einen Zaun oder eine Mauer ein; Aufschlagseite im Kontextmenü.",
                  "Double-leaf entrance gate (4 m): snaps into a fence or wall; swing side in the context menu.",
                  "Puerta de entrada de dos hojas (4 m): encaja en una valla o un muro; lado de apertura en el menú contextual.",
                  "Cancello d'ingresso a due ante (4 m): si inserisce in una recinzione o un muro; lato di apertura nel menu contestuale.",
                  "Portail d'entrée à deux vantaux (4 m) : s'insère dans une clôture ou un mur ; côté d'ouverture dans le menu contextuel."),
                kw(PUBLIC_KW, "Tor, Einfahrtstor, Hoftor", "gate, entrance gate, driveway gate",
                   "puerta, portón, entrada", "cancello, cancello carraio, ingresso", "portail, portail d'entrée, accès"),
                "Einfahrtstor (SH-214, Visio: „Eingangstor“): 1D längs im Zaun wie das Holzzauntor (site_garden.gate: User.JFD_Opening 1,\n"
                "Art Zaun, rastet in Zäune und Gartenmauern ein und nimmt ihre Dicke an), 4,00 m breit; deckt den Zaun ab, Torpfeiler an\n"
                "beiden Enden (Quadrate 2 mm auf dem Papier), zwei Flügel mit Viertelkreisen; die Aufschlagseite im Kontextmenü.\n"
                "Deutung: Eingangstor als zweiflügeliges Einfahrtstor, das in Zäune dockt (site_garden.gate hat einen Flügel).",
                4000, KIND_FENCE, 1, 100, None)
    m.user(m.open_user + [
        ("M", "MAX(Height*0.5,1 mm*User.S)", "MAX(Height*0.5,0.04 in*User.S)", "halbe Höhe der Abdeckung über der Zaunlinie"),
        ("D", "IF(Prop.OtherSide,-1,1)", None, "Aufschlag zur einen oder anderen Seite")])
    MW.swing_parts(m, hinge=False)
    a = paper(1.0)[0]
    m.cells(FillForegnd=LIGHT, FillBkgnd=LIGHT, FillPattern="1")
    m.geom(rect("0", "Height*0.5-User.M", "Width", "Height*0.5+User.M"), noline=True, comment="deckt den Zaun im Tor ab")
    m.geom(sum(([moveto(f"{x}-{a}", f"Height*0.5-{a}"), lineto(f"{x}+{a}", f"Height*0.5-{a}"), lineto(f"{x}+{a}", f"Height*0.5+{a}"),
                 lineto(f"{x}-{a}", f"Height*0.5+{a}"), lineto(f"{x}-{a}", f"Height*0.5-{a}")] for x in ("0", "Width")), []),
           nofill=True, comment="Torpfeiler")
    r = "Width*0.5"
    m.geom([moveto("0", "Height*0.5"), lineto("0", f"Height*0.5+User.D*{r}"),
            earcto(r, "Height*0.5", f"{r}*0.70711", f"Height*0.5+User.D*{r}*0.70711"),
            moveto("Width", "Height*0.5"), lineto("Width", f"Height*0.5+User.D*{r}"),
            earcto(r, "Height*0.5", f"Width-{r}*0.70711", f"Height*0.5+User.D*{r}*0.70711")], nofill=True, comment="zwei Flügel")
    return m


def traffic_cone():
    d = 400
    m = Real("traffic_cone", "Traffic cone", T("Leitkegel", "Traffic cone", "Cono de tráfico", "Cono stradale", "Cône de signalisation"),
             T("Leitkegel von oben: quadratischer Fuß (0,40 x 0,40 m), Kegel in zwei Ringen, die Spitze offen.",
               "Traffic cone from above: square base (0.40 x 0.40 m), the cone in two rings, the top open.",
               "Cono de tráfico visto desde arriba: base cuadrada (0,40 x 0,40 m), el cono en dos anillos, la punta abierta.",
               "Cono stradale visto dall'alto: base quadrata (0,40 x 0,40 m), il cono in due anelli, la punta aperta.",
               "Cône de signalisation vu de dessus : socle carré (0,40 x 0,40 m), le cône en deux anneaux, le sommet ouvert."),
             kw(TRAFFIC_KW, "Leitkegel, Pylone, Verkehrshütchen, Baustelle", "traffic cone, pylon, road cone, roadworks",
                "cono, señalización, obras", "cono, birillo, cantiere", "cône, plot, chantier"),
             "Leitkegel (SH-214, Visio: „Verkehrspyl…“): Fuß 0,40 x 0,40 m mit gefasten Ecken, darin der Kegel Ø 0,32 m in zwei Ringen\n"
             "(unterer und oberer Teil, getrennt wo der Reflexstreifen sitzt) und die offene Spitze (Loch), je mit Fuge; Ziegelfarbe\n"
             "(Variantenfarbe 103) für das Rotorange der Kegel.", d, d, color=BRICK, cap=0.05)
    c = d / 2
    m.area(m.octagon(0, 0, d, d, 60), comment="Fuß")
    m.area(m.ell(c, c, 160), comment="Fuß innen (Loch)")
    m.area(m.ell(c, c, 160, j=1), comment="Kegel unten")
    m.area(m.ell(c, c, 95), comment="Fuge am Reflexstreifen (Loch)")
    m.area(m.ell(c, c, 95, j=1), comment="Kegel oben")
    m.area(m.ell(c, c, 25), comment="Spitze (Loch)")
    return m


# ------------------------------------------------------------------------------- water

PLANKS = 60


def jetty():
    W, H = 6000, 1500
    m = Real("jetty", "Jetty", T("Steg", "Jetty", "Embarcadero", "Pontile", "Ponton"),
             T("Holzsteg am Wasser aus quer liegenden Bohlen; Länge und Breite in den Shape-Daten.",
               "Wooden jetty on the water made of cross planks; length and width in the shape data.",
               "Embarcadero de madera de tablones transversales; longitud y anchura en los datos de forma.",
               "Pontile in legno di tavole trasversali; lunghezza e larghezza nei dati della forma.",
               "Ponton en bois de planches transversales ; longueur et largeur dans les données de forme."),
             kw(WATER_KW, "Steg, Bootssteg, Holzsteg, Anleger", "jetty, landing stage, boardwalk, pier", "embarcadero, muelle, pasarela",
                "pontile, molo, passerella", "ponton, embarcadère, appontement"),
             "Steg (SH-214, Visio: „Steg“): Holzsteg 6,00 x 1,50 m (Prop.Length, Prop.Width); Bohlen quer über die ganze Breite im Raster\n"
             f"von 0,20 m in echter Länge (User.P, bis {PLANKS} Bohlen = 12 m, ein längerer Steg verteilt sie weiter), alle mit Fuge; die\n"
             "über User.N liegen auf der letzten und sind ausgeblendet.", W, H, size=("Length", "AreaWidth"), color=WOOD, cap=0.02)
    m.user_rows += [user_len("P", 200, "Raster der Bohlen (echte Länge)"),
                    ("N", f"MAX(1,MIN({PLANKS},ROUND(Width/User.P,0)))", None, f"Bohlen über die Länge (1 bis {PLANKS})")]
    for i in range(PLANKS):
        k = "0" if i == 0 else f"MIN({i},User.N-1)"
        x0 = "0" if i == 0 else f"Width*{k}/User.N+User.J*0.5"
        x1 = f"Width*({k}+1)/User.N-User.J*0.5*({k}<User.N-1)"
        m.area(rect(x0, "0", x1, "Height"), noshow=None if i == 0 else f"User.N<{i + 1}",
               comment="Bohlen (die über User.N ausgeblendet)" if i == 0 else None)
    return m


def meander(w, span, hb, full):
    """the axis of a meander over the length w: half an arc, `full` whole arcs turning in turn, half an arc; it swings
    over `span` and starts and ends at y = hb heading along x.  Returns the arcs (centre, radius, left, start
    heading, end heading)"""
    a = w / (2 * (full + 1))
    t = 2 * math.atan(span / 2 / a)
    rad = a / math.sin(t)
    turns = [t] + [(-2 * t if i % 2 == 0 else 2 * t) for i in range(full)]
    turns.append(-sum(turns))
    arcs, p, h = [], (0.0, hb), 0.0
    for tau in turns:
        left = tau > 0
        if left:
            cen = (p[0] - rad * math.sin(h), p[1] + rad * math.cos(h))
        else:
            cen = (p[0] + rad * math.sin(h), p[1] - rad * math.cos(h))
        arcs.append((cen, rad, left, h, h + tau))
        h += tau
        p = on_arc(arcs[-1], h, 0.0)
    return arcs


def on_arc(arc, phi, d):
    """the point at heading phi of the arc, moved by d to the left"""
    (cx, cy), rad, left, _, _ = arc
    if left:
        x, y = cx + rad * math.sin(phi), cy - rad * math.cos(phi)
    else:
        x, y = cx - rad * math.sin(phi), cy + rad * math.cos(phi)
    return x - d * math.sin(phi), y + d * math.cos(phi)


def band(m, arcs, lo, hi):
    """the surface between the offsets lo and hi of the axis ((mm, joints) to the left; lo on the right): elliptical
    arcs through their middle, so they stretch with the box"""
    def pt(arc, phi, off):
        x, y = on_arc(arc, phi, off[0])
        return pj(m, x, y, -off[1] * math.sin(phi), off[1] * math.cos(phi))

    def ratio(arc, off):
        rho = arc[1] - off[0] if arc[2] else arc[1] + off[0]
        k = -off[1] if arc[2] else off[1]
        j = "" if abs(k) < 1e-6 else f"{'+' if k > 0 else '-'}User.J*{n(abs(k))}"
        return f"(Width*{n(rho / m.w)}{j})/(Height*{n(rho / m.h)}{j})"
    rows = [moveto(*pt(arcs[0], arcs[0][3], lo))]
    for arc in arcs:
        rows.append(earcto(*pt(arc, arc[4], lo), *pt(arc, (arc[3] + arc[4]) / 2, lo), "0 deg", ratio(arc, lo)))
    rows.append(lineto(*pt(arcs[-1], arcs[-1][4], hi)))
    for arc in reversed(arcs):
        rows.append(earcto(*pt(arc, arc[3], hi), *pt(arc, (arc[3] + arc[4]) / 2, hi), "0 deg", ratio(arc, hi)))
    rows.append(lineto(*pt(arcs[0], arcs[0][3], lo)))
    return rows


def stream(k):
    names = T(f"Bach {k}", f"Stream {k}", f"Arroyo {k}", f"Ruscello {k}", f"Ruisseau {k}")
    words_ = kw(WATER_KW, "Bach, Fließgewässer, Graben, Wasserlauf", "stream, brook, creek, watercourse", "arroyo, riachuelo, cauce",
                "ruscello, torrente, corso d'acqua", "ruisseau, cours d'eau, ru")
    if k == 1:
        W, H, w, b = 10000, 3000, 1200, 300
        m = Real("stream_1", "Stream 1", names,
                 T("Bach in geschwungener Form von oben: Wasser mit Ufer zu beiden Seiten; Länge und Breite in den Shape-Daten.",
                   "Stream in a winding form from above: water with banks on both sides; length and width in the shape data.",
                   "Arroyo sinuoso visto desde arriba: agua con orillas a ambos lados; longitud y anchura en los datos de forma.",
                   "Ruscello sinuoso visto dall'alto: acqua con sponde sui due lati; lunghezza e larghezza nei dati della forma.",
                   "Ruisseau sinueux vu de dessus : eau et berges des deux côtés ; longueur et largeur dans les données de forme."),
                 words_,
                 "Bach 1 (SH-214, Visio: „Gewässer 3“): Fläche 10,00 x 3,00 m (Prop.Length, Prop.Width); die Achse ein Mäander aus fünf\n"
                 "Kreisbögen (ein halber, drei ganze im Wechsel, ein halber; Radius 1,60 m), das Wasser 1,20 m breit, beiderseits ein Ufer\n"
                 "von 0,30 m, je mit Fuge; die Enden gerade an den Rändern.  Die Bögen sind Ellipsenbögen durch ihre Mitte: sie dehnen sich\n"
                 "mit dem Kasten.  Deutung: Gewässer 3 und 4 als Bach (Gewässer 1 und 2 sind die Teiche), hier als Fläche in Bachform.",
                 W, H, size=("Length", "AreaWidth"), color=WATER, cap=0.02)
        hb = w / 2 + b
        arcs = meander(W, H - 2 * hb, hb, 3)
        m.area(band(m, arcs, (w / 2, 0.5), (hb, 0)), comment="Ufer links")
        m.area(band(m, arcs, (-w / 2, 0.5), (w / 2, -0.5)), comment="Wasser")
        m.area(band(m, arcs, (-hb, 0), (-w / 2, -0.5)), comment="Ufer rechts")
        return m
    m = strip("stream_2", "Stream 2", names,
              T("Bach als Streifen auf seiner Achse: ziehen Sie die Enden, die Breite steht in den Shape-Daten; Bäche verbinden sich Ende an Ende.",
                "Stream as a strip on its axis: drag its ends, the width is in the shape data; streams join end to end.",
                "Arroyo como franja sobre su eje: arrastre los extremos, la anchura está en los datos de forma; los arroyos se unen por sus extremos.",
                "Ruscello come striscia sul suo asse: trascinarne le estremità, la larghezza è nei dati della forma; i ruscelli si uniscono alle estremità.",
                "Ruisseau en bande sur son axe : faites glisser ses extrémités, la largeur est dans les données de forme ; les ruisseaux se raccordent bout à bout."),
              words_,
              "Bach 2 (SH-214, Visio: „Gewässer 4“): Streifen auf der Achse (site_common.strip), 1,50 m breit (Prop.Width), eine eigene\n"
              f"Art (User.JFD_DockKind {KIND_WATER}, KIND_WATER): Bäche verbinden sich nur untereinander Ende an Ende, nichts dockt hinein;\n"
              "das Wasser getönt ohne Umriss (Bäche laufen ineinander), die Ufer als Linien.  Deutung wie Bach 1, hier als Streifen\n"
              "für Bachläufe aus Geraden.", 1500, 10000, KIND_WATER, WATER,
              wprompt=T("Breite des Bachs", "Width of the stream", "Anchura del arroyo", "Larghezza del ruscello", "Largeur du ruisseau"))
    m.strip_user[2] = ("JFD_DockKind", str(KIND_WATER), None, f"Art {KIND_WATER} Gewässer: Bäche verbinden sich nur untereinander")
    finish_strip(m)
    m.geom(rect("0", "0", "Width", "Height"), noline=True, comment="das Wasser (Bäche laufen ineinander)")
    m.geom(seg("0", "0", "Width", "0") + seg("0", "Height", "Width", "Height"), nofill=True, comment="die Ufer")
    return m


def footbridge():
    W, H = 6000, 2000
    m = Real("footbridge", "Footbridge", T("Fußgängerbrücke", "Footbridge", "Pasarela peatonal", "Passerella pedonale", "Passerelle piétonne"),
             T("Fußgängerbrücke von oben: Widerlager an den Enden, Gehbahn und Geländer mit Pfosten; Länge und Breite in den Shape-Daten.",
               "Footbridge from above: abutments at the ends, deck and railings with posts; length and width in the shape data.",
               "Pasarela peatonal vista desde arriba: estribos en los extremos, tablero y barandillas con postes; longitud y anchura en los datos de forma.",
               "Passerella pedonale vista dall'alto: spalle alle estremità, impalcato e parapetti con montanti; lunghezza e larghezza nei dati della forma.",
               "Passerelle piétonne vue de dessus : culées aux extrémités, tablier et garde-corps avec poteaux ; longueur et largeur dans les données de forme."),
             kw(WATER_KW, "Brücke, Fußgängerbrücke, Holzbrücke", "bridge, footbridge, pedestrian bridge", "puente, pasarela, puente peatonal",
                "ponte, passerella, ponte pedonale", "pont, passerelle, pont piéton"),
             "Fußgängerbrücke (SH-214, Visio: „Brücke“; NameU „Footbridge“, „Bridge“ ist vergeben): 6,00 x 2,00 m (Prop.Length,\n"
             "Prop.Width); Widerlager 0,40 m an beiden Enden über die ganze Breite, dazwischen die Gehbahn und an beiden Seiten das\n"
             "Geländer (Handlauf 8 cm zwischen fünf Pfosten 14 x 14 cm), alles mit Fuge; das Muster dehnt sich mit.", W, H,
             size=("Length", "AreaWidth"), color=WOOD, cap=0.02)
    a, p = 400, 140
    m.box(0, 0, (a, -0.5), H, comment="Widerlager")
    m.box((W - a, 0.5), 0, W, H)
    m.box((a, 0.5), (p, 0.5), (W - a, -0.5), (H - p, -0.5), comment="Gehbahn")
    xs = [a + p / 2 + (W - 2 * a - p) * i / 4 for i in range(5)]
    first = True
    for y0, y1, r0, r1 in ((0, p, 30, 110), (H - p, H, H - 110, H - 30)):
        for i, x in enumerate(xs):
            xa = (x - p / 2, 0.5) if i == 0 else x - p / 2
            xb = (x + p / 2, -0.5) if i == 4 else x + p / 2
            m.box(xa, y0, xb, y1, comment="Geländer: Pfosten, Handlauf" if first else None)
            first = False
            if i < 4:
                m.box((x + p / 2, 0.5), r0, (xs[i + 1] - p / 2, -0.5), r1)
    return m

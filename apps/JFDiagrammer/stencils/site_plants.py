# site_plants.py -- (JD47) the masters of "Pflanzen" (stencils/site_plants, SH-196) for make_site.py, and the plants
# that "Außen" (SH-164) shares.  Not a generator itself.
#
# Trees and shrubs in top view, real size on master pages of 1:100: the crown's diameter is shape data
# (Prop.Diameter, SETATREF both ways), the drawing a proportion of the box.  Deciduous crowns are rounds of
# arcs bulging outwards, conifers stars, the trunk a small hole in the middle; shrubs have no trunk.
# Hedges are strips on their axis (site_common.strip, User.JFD_DockKind 4): both long sides a zigzag of
# a fixed pitch in real size, the width shape data.  All in the design's variant colour 6 (PLANT: olive
# in NetLab variant 1).  Evergreens have a second ring of fine arcs inside, palms fronds, succulents a
# rosette of pointed leaves, grasses a star of blades.  Ground cover and perennial bed are areas (Length
# and Width, site_garden.area_master; the drifts of the bed cut like site_garden's stone patterns).  The
# plant label is a callout of make_annotations.py (paper size, msvStructureType Callout).

import math
import random

from site_common import Real, T, PLANT, KIND_HEDGE, strip, finish_strip, n, q, moveto, lineto, arcto, ellipse, paper, Master  # noqa: F401
import site_garden as G
import make_annotations as A

PLANT_KW = T("Pflanze, Bepflanzung, Garten, Grünfläche, Lageplan, Landschaftsplan", "plant, planting, garden, green space, site plan, landscape plan",
             "planta, plantación, jardín, zona verde, plano de situación", "pianta, piantagione, giardino, area verde, planimetria",
             "plante, plantation, jardin, espace vert, plan de masse")


def words(de, en, es, it, fr):
    return {l: w + ", " + PLANT_KW[l] for l, w in zip(("de", "en", "es", "it", "fr"), (de, en, es, it, fr))}


def crown_tail(d):
    """the QuickInfo's tail: the crown's diameter in the shape data"""
    v = n(d / 1000)
    return {"de": f" Kronendurchmesser {v.replace('.', ',')} m, einstellbar in den Shape-Daten.",
            "en": f" Crown diameter {v} m, set in the shape data.",
            "es": f" Diámetro de copa {v.replace('.', ',')} m, ajustable en los datos de forma.",
            "it": f" Diametro della chioma {v.replace('.', ',')} m, regolabile nei dati della forma.",
            "fr": f" Diamètre de couronne {v.replace('.', ',')} m, réglable dans les données de forme."}


def plant(file, name_u, names, what, keywords, comment, d):
    tail = crown_tail(d)
    return Real(file, name_u, names, {l: what[l] + tail[l] for l in what}, keywords, comment, d, d, size="Diameter", color=PLANT,
                cap=0.03, paper=True)


TRUNK = "MIN(Width*0.05,0.6 mm*User.S)"


def trunk(m):
    """the trunk: a dot in the crown's open middle"""
    m.area([ellipse("Width*0.5", "Height*0.5", TRUNK, TRUNK)], comment="Stamm (Punkt in der offenen Mitte)")


# the forms of the deciduous trees: (diameter mm, description); A is the one of the probe sheet
TREES = {
    "a": (8000, "Krone aus elf Bögen nach außen, innen ein Kreis aus sieben Bögen als Loch, darin der Stamm als Punkt"),
    "b": (10000, "breite, unruhige Krone aus 16 Bögen auf zwei Radien, innen ein Kreis aus fünf Bögen als Loch, darin der Stamm"),
    "c": (6000, "Krone aus acht großen Bögen, innen die Äste als sechsstrahliger Stern (Loch), darin der Stamm"),
}


def deciduous_tree(kind):
    d, desc = TREES[kind]
    m = plant("deciduous_tree_" + kind, "Deciduous tree " + kind.upper(),
              T(f"Laubbaum {kind.upper()}", f"Deciduous tree {kind.upper()}", f"Árbol caducifolio {kind.upper()}",
                f"Latifoglia {kind.upper()}", f"Feuillu {kind.upper()}"),
              T("Laubbaum von oben: runde Krone aus Bögen, in der Mitte der Stamm.",
                "Deciduous tree from above: a round crown of arcs, the trunk in the middle.",
                "Árbol caducifolio visto desde arriba: copa redonda de arcos y el tronco en el centro.",
                "Latifoglia vista dall'alto: chioma rotonda di archi, il tronco al centro.",
                "Feuillu vu de dessus : couronne ronde en arcs, le tronc au milieu."),
              words("Baum, Laubbaum, Krone, Kronendurchmesser, Straßenbaum, Hausbaum", "tree, deciduous tree, crown, canopy, street tree, shade tree",
                    "árbol, caducifolio, copa", "albero, latifoglia, chioma", "arbre, feuillu, couronne"),
              f"Laubbaum {kind.upper()} (SH-196): {desc}; Kronendurchmesser {n(d / 1000).replace('.', ',')} m.", d)
    r = d * 0.5
    if kind == "a":
        m.area(m.lobes(r, r, r * 0.97, 11, 0.32), comment="Krone")
        m.area(m.lobes(r, r, r * 0.4, 7, 0.3, phase=0.3), comment="Kronenmitte (Loch)")
    elif kind == "b":
        m.area(m.lobes(r, r, r * 0.97, 16, 0.3, rr=r * 0.86), comment="Krone")
        m.area(m.lobes(r, r, r * 0.3, 5, 0.32, phase=0.5), comment="Kronenmitte (Loch)")
    else:
        m.area(m.lobes(r, r, r * 0.97, 8, 0.38, phase=0.2), comment="Krone")
        m.area(spikes(m, r, r, [r * 0.55] * 6, r * 0.12, phase=0.4), comment="Äste (Loch)")
    trunk(m)
    return m


# the forms of the conifers: (diameter mm, description)
CONIFERS = {
    "a": (5000, "Stern aus 28 kurzen Spitzen, der Stamm als Loch"),
    "b": (6000, "Tanne in Etagen: Stern aus 20 Spitzen, innen ein Stern aus zehn Spitzen als Loch, darin der Stamm"),
    "c": (4000, "Kiefer: zwölf lange, schräg gestellte Nadelbüschel, in der Mitte der Stamm"),
}


def conifer(kind):
    d, desc = CONIFERS[kind]
    m = plant("conifer_" + kind, "Conifer " + kind.upper(),
              T(f"Nadelbaum {kind.upper()}", f"Conifer {kind.upper()}", f"Conífera {kind.upper()}", f"Conifera {kind.upper()}",
                f"Conifère {kind.upper()}"),
              T("Nadelbaum von oben: Krone als Stern spitzer Zweige, in der Mitte der Stamm.",
                "Conifer from above: a crown as a star of pointed branches, the trunk in the middle.",
                "Conífera vista desde arriba: copa en estrella de ramas puntiagudas y el tronco en el centro.",
                "Conifera vista dall'alto: chioma a stella di rami appuntiti, il tronco al centro.",
                "Conifère vu de dessus : couronne en étoile de branches pointues, le tronc au milieu."),
              words("Baum, Nadelbaum, Konifere, Tanne, Fichte, Kiefer", "tree, conifer, evergreen, fir, spruce, pine",
                    "árbol, conífera, abeto, pino", "albero, conifera, abete, pino", "arbre, conifère, sapin, épicéa, pin"),
              f"Nadelbaum {kind.upper()} (SH-196): {desc}; Kronendurchmesser {n(d / 1000).replace('.', ',')} m.", d)
    r = d * 0.5
    if kind == "a":
        m.area(m.star(r, r, r, r * 0.84, 28), comment="Krone")
    elif kind == "b":
        m.area(spikes(m, r, r, [r * 0.97] * 20, r * 0.78), comment="Krone")
        m.area(spikes(m, r, r, [r * 0.46] * 10, r * 0.3, phase=math.pi / 10), comment="obere Etage (Loch)")
    else:
        m.area(spikes(m, r, r, [r * 0.97] * 12, r * 0.42, twist=0.12), comment="Krone")
    trunk(m)
    return m


# the forms of the deciduous shrubs: (diameter mm, description)
SHRUBS = {
    "a": (1500, "sieben Bögen nach außen, ein Bogenkreis innen als Loch"),
    "b": (1200, "kleine, dichte Form: zehn Bögen auf zwei Radien, innen ein Bogenkreis aus vier Bögen als Loch"),
    "c": (2000, "große, unregelmäßige Form: neun Bögen ungleicher Weite, ohne Loch"),
}


def deciduous_shrub(kind):
    d, desc = SHRUBS[kind]
    m = plant("deciduous_shrub_" + kind, "Deciduous shrub " + kind.upper(),
              T(f"Laubstrauch {kind.upper()}", f"Deciduous shrub {kind.upper()}", f"Arbusto caducifolio {kind.upper()}",
                f"Arbusto caducifoglio {kind.upper()}", f"Arbuste caduc {kind.upper()}"),
              T("Laubstrauch von oben: runder Umriss aus Bögen ohne Stamm.", "Deciduous shrub from above: a round outline of arcs without a trunk.",
                "Arbusto caducifolio visto desde arriba: contorno redondo de arcos sin tronco.",
                "Arbusto caducifoglio visto dall'alto: contorno rotondo di archi senza tronco.",
                "Arbuste caduc vu de dessus : contour rond en arcs sans tronc."),
              words("Strauch, Laubstrauch, Busch, Gehölz, Zierstrauch", "shrub, deciduous shrub, bush, ornamental shrub",
                    "arbusto, caducifolio, mata", "arbusto, cespuglio, caducifoglio", "arbuste, buisson, caduc"),
              f"Laubstrauch {kind.upper()} (SH-196{'; SH-164 „Strauch“' if kind == 'a' else ''}): {desc};\n"
              f"Durchmesser {n(d / 1000).replace('.', ',')} m.", d)
    r = d * 0.5
    if kind == "a":
        m.area(m.lobes(r, r, r * 0.95, 7, 0.36), comment="Strauch")
        m.area(m.lobes(r, r, r * 0.38, 5, 0.3, phase=0.6), comment="Mitte (Loch)")
    elif kind == "b":
        m.area(m.lobes(r, r, r * 0.95, 10, 0.32, rr=r * 0.8), comment="Strauch")
        m.area(m.lobes(r, r, r * 0.3, 4, 0.36, phase=0.4), comment="Mitte (Loch)")
    else:
        m.area(uneven_lobes(m, r, r, [x * r for x in _wave(9, 0.86, 0.1, 53)], 0.34, phase=0.3), comment="Strauch")
    return m


def uneven_lobes(m, cx, cy, radii, bow, phase=0.0):
    """like Real.lobes with a radius per point (an uneven bush)"""
    k = len(radii)
    pts = [(cx + radii[i] * math.cos(phase + 2 * math.pi * i / k), cy + radii[i] * math.sin(phase + 2 * math.pi * i / k)) for i in range(k)]
    rows = [moveto(*m.P(*pts[0]))]
    for i in range(k):
        x0, y0 = pts[i]
        x1, y1 = pts[(i + 1) % k]
        rows.append(arcto(*m.P(x1, y1), f"Width*{n(math.hypot(x1 - x0, y1 - y0) * bow / m.w)}"))
    return rows


def potted_plant(k):
    d = 600
    m = Real(f"potted_plant_{k}", f"Potted plant {k}",
             T(f"Topfpflanze {k}", f"Potted plant {k}", f"Planta en maceta {k}", f"Pianta in vaso {k}", f"Plante en pot {k}"),
             T("Kübelpflanze für Terrasse und Balkon von oben: runder Kübel, darin die Pflanze.",
               "Potted plant for terrace and balcony from above: a round tub with the plant in it.",
               "Planta en maceta para terraza y balcón vista desde arriba: maceta redonda con la planta.",
               "Pianta in vaso per terrazza e balcone vista dall'alto: vaso rotondo con la pianta.",
               "Plante en pot pour terrasse et balcon vue de dessus : bac rond avec la plante."),
             words("Topfpflanze, Kübelpflanze, Kübel, Pflanzkübel, Terrasse, Balkon", "potted plant, tub plant, planter, terrace, balcony",
                   "planta en maceta, maceta, jardinera, terraza", "pianta in vaso, vaso, fioriera, terrazza", "plante en pot, bac, jardinière, terrasse"),
             f"Topfpflanze {k} (SH-196; SH-164 „Topfpflanze“): Kübel als Ring (Rand mit Loch), darin die Pflanze aus Bögen mit Fuge;\n"
             "Durchmesser 0,60 m.", d, d, size="Diameter", color=PLANT, cap=0.04)
    r = d * 0.5
    m.area([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")], comment="Kübel")
    m.area([ellipse("Width*0.5", "Height*0.5", "Width*0.42", "Height*0.42")], comment="Kübelrand innen (Loch)")
    m.area(m.lobes(r, r, r * 0.42 - 25, 6 if k == 1 else 9, 0.3), comment="Pflanze")
    return m


# ------------------------------------------------------------------------------- hedges

HEDGE_PITCH = 400   # half a wave of a hedge's sides, real (mm)
HEDGE_WAVES = 250   # half waves drawn at most (100 m of hedge)


def hedge(file, name_u, names, prompts, keywords, comment, width, pitch, depth, waves=HEDGE_WAVES, cap=1):
    """a hedge: both sides a zigzag of half waves of `pitch` mm (at most `waves` of them), the teeth depth*Height deep,
    at most cap*pitch"""
    m = strip(file, name_u, names, prompts, keywords, comment, width, 6000, KIND_HEDGE, PLANT,
              wprompt=T("Breite der Hecke", "Width of the hedge", "Anchura del seto", "Larghezza della siepe", "Largeur de la haie"))
    finish_strip(m, user=[("P", f"{pitch} mm", f"{n(pitch / 25.4)} in", "halbe Welle der Ränder (echte Länge)"),
                          ("A", f"MIN(Height*{depth},{n(pitch * cap)} mm)", f"MIN(Height*{depth},{n(pitch * cap / 25.4)} in)", "Tiefe der Zacken")])
    k = waves
    low = [(f"MIN(Width,User.P*{i})" if i else "0", "User.A" if i % 2 else "0") for i in range(k + 1)]
    high = [(f"MIN(Width,User.P*{i})" if i else "0", "Height-User.A" if i % 2 else "Height") for i in range(k, -1, -1)]
    pts = low + [("Width", "0"), ("Width", "Height")] + high
    m.geom([moveto(*pts[0])] + [lineto(x, y) for x, y in pts[1:]] + [lineto(*pts[0])], comment="die Hecke: Ränder als Zickzack")
    return m


def broadleaf_hedge():
    return hedge("broadleaf_hedge", "Broadleaf hedge",
                 T("Laubhecke", "Broadleaf hedge", "Seto de hoja ancha", "Siepe a foglia larga", "Haie de feuillus"),
                 T("Hecke aus Laubgehölzen auf ihrer Achse: ziehen Sie die Enden, die Breite steht in den Shape-Daten; Hecken verbinden sich Ende an Ende.",
                   "Hedge of broadleaf shrubs on its axis: drag its ends, the width is in the shape data; hedges join end to end.",
                   "Seto de arbustos de hoja ancha sobre su eje: arrastre los extremos, la anchura está en los datos de forma.",
                   "Siepe di arbusti a foglia larga sul suo asse: trascinarne le estremità, la larghezza è nei dati della forma.",
                   "Haie d'arbustes feuillus sur son axe : faites glisser ses extrémités, la largeur est dans les données de forme."),
                 words("Hecke, Laubhecke, Hainbuche, Liguster, Einfriedung, Sichtschutz", "hedge, broadleaf hedge, hornbeam, privet, boundary, screen",
                       "seto, cerco vivo, linde", "siepe, recinzione verde, confine", "haie, haie vive, clôture végétale"),
                 "Laubhecke (SH-196 „Breitblättrige Hecke“; SH-164 „Hecke“): Streifen auf der Achse (KIND_HEDGE), 0,80 m breit,\n"
                 "die Ränder als Zickzack mit 40 cm halber Welle in echter Länge (bis 100 m), getönte Fläche.", 800, HEDGE_PITCH, 0.25)


def conifer_hedge():
    return hedge("conifer_hedge", "Conifer hedge",
                 T("Nadelhecke", "Conifer hedge", "Seto de coníferas", "Siepe di conifere", "Haie de conifères"),
                 T("Hecke aus Nadelgehölzen (Thuja, Eibe) auf ihrer Achse: ziehen Sie die Enden, die Breite steht in den Shape-Daten; Hecken verbinden sich Ende an Ende.",
                   "Hedge of conifers (thuja, yew) on its axis: drag its ends, the width is in the shape data; hedges join end to end.",
                   "Seto de coníferas (tuya, tejo) sobre su eje: arrastre los extremos, la anchura está en los datos de forma.",
                   "Siepe di conifere (tuia, tasso) sul suo asse: trascinarne le estremità, la larghezza è nei dati della forma.",
                   "Haie de conifères (thuya, if) sur son axe : faites glisser ses extrémités, la largeur est dans les données de forme."),
                 words("Hecke, Nadelhecke, Thuja, Lebensbaum, Eibe, Sichtschutz", "hedge, conifer hedge, thuja, arborvitae, yew, screen",
                       "seto, coníferas, tuya, tejo", "siepe, conifere, tuia, tasso", "haie, conifères, thuya, if"),
                 "Nadelhecke (SH-196): Streifen auf der Achse (KIND_HEDGE) wie die Laubhecke, 1,00 m breit; die Ränder als spitze\n"
                 "Zacken: 20 cm halbe Welle, 35 % der Breite tief (höchstens 40 cm), in echter Länge bis 80 m.", 1000, 200, 0.35,
                 waves=400, cap=2)


# ------------------------------------------------------------------------------- more trees and shrubs

def spikes(m, cx, cy, tips, valleys, phase=0.0, twist=0.0):
    """a star: points at the radii `tips` (mm, one per point), valleys between at the radii `valleys` (one per point or
    a number); twist turns the points by that angle against their valleys (blades bent one way)"""
    k = len(tips)
    pts = []
    for i in range(k):
        a = phase + 2 * math.pi * i / k
        v = valleys[i] if isinstance(valleys, list) else valleys
        pts.append((cx + tips[i] * math.cos(a + twist), cy + tips[i] * math.sin(a + twist)))
        b = a + math.pi / k
        pts.append((cx + v * math.cos(b), cy + v * math.sin(b)))
    return m.poly(pts)


def petals(m, cx, cy, rt, rv, k, bow, phase=0.0):
    """a rosette of k pointed leaves: each leaf two arcs bulging outwards from the valleys (radius rv) to its tip
    (radius rt, at the angle phase + 360°*i/k)"""
    def at(r, a):
        return (cx + r * math.cos(a), cy + r * math.sin(a))
    pts = []
    for i in range(k):
        a = phase + 2 * math.pi * i / k
        pts += [at(rv, a - math.pi / k), at(rt, a)]
    rows = [moveto(*m.P(*pts[0]))]
    for i in range(len(pts)):
        x0, y0 = pts[i]
        x1, y1 = pts[(i + 1) % len(pts)]
        rows.append(arcto(*m.P(x1, y1), f"Width*{n(math.hypot(x1 - x0, y1 - y0) * bow / m.w)}"))
    return rows


# the conifer shrubs: (tips, valleys, the hole) per form; radii as shares of the radius
def _wave(k, base, amp, seed):
    rnd = random.Random(seed)
    return [base + amp * (rnd.random() - 0.5) * 2 for _ in range(k)]


CONIFER_SHRUBS = {
    "a": ("Kugelform: Stern aus 16 Spitzen (Tiefe 25 %), innen ein Stern aus 8 Spitzen als Loch",
          [0.97] * 16, 0.72, ([0.4] * 8, 0.27)),
    "b": ("dichte Form: Stern aus 24 Spitzen, lang und kurz im Wechsel, innen ein Stern aus 12 Spitzen als Loch",
          [0.97 if i % 2 == 0 else 0.85 for i in range(24)], 0.74, ([0.5] * 12, 0.4)),
    "c": ("unregelmäßig breite Form (Kriechwacholder): Stern aus 18 Spitzen ungleicher Länge und Tiefe, ohne Loch",
          None, None, None),
}


def conifer_shrub(kind):
    d = 1500
    desc, tips, valley, hole = CONIFER_SHRUBS[kind]
    m = plant("conifer_shrub_" + kind, "Conifer shrub " + kind.upper(),
              T(f"Nadelstrauch {kind.upper()}", f"Conifer shrub {kind.upper()}", f"Arbusto conífero {kind.upper()}",
                f"Conifera arbustiva {kind.upper()}", f"Conifère arbustif {kind.upper()}"),
              T("Nadelgehölz in Strauchform von oben: Umriss aus spitzen Zweigen ohne Stamm.",
                "Shrub-sized conifer from above: an outline of pointed branches without a trunk.",
                "Conífera arbustiva vista desde arriba: contorno de ramas puntiagudas sin tronco.",
                "Conifera arbustiva vista dall'alto: contorno di rami appuntiti senza tronco.",
                "Conifère arbustif vu de dessus : contour de branches pointues sans tronc."),
              words("Strauch, Nadelstrauch, Konifere, Zwergkonifere, Wacholder, Eibe", "shrub, conifer shrub, dwarf conifer, juniper, yew",
                    "arbusto, conífera, enebro, tejo", "arbusto, conifera nana, ginepro, tasso", "arbuste, conifère nain, genévrier, if"),
              f"Nadelstrauch {kind.upper()} (SH-196): {desc}; Durchmesser 1,5 m.", d)
    r = d * 0.5
    if kind == "c":
        m.area(spikes(m, r, r, [x * r for x in _wave(18, 0.88, 0.09, 31)], [x * r for x in _wave(18, 0.66, 0.05, 37)], phase=0.2),
               comment="Strauch")
        return m
    m.area(spikes(m, r, r, [x * r for x in tips], valley * r), comment="Strauch")
    ht, hv = hole
    m.area(spikes(m, r, r, [x * r for x in ht], hv * r, phase=math.pi / len(ht)), comment="Mitte (Loch)")
    return m


def evergreen_tree():
    d = 6000
    m = plant("evergreen_tree", "Evergreen broadleaf tree",
              T("Immergrüner Laubbaum", "Evergreen broadleaf tree", "Árbol de hoja perenne", "Latifoglia sempreverde", "Feuillu persistant"),
              T("Immergrüner Laubbaum von oben: dichte Krone aus feinen Bögen in zwei Ringen, in der Mitte der Stamm.",
                "Evergreen broadleaf tree from above: a dense crown of fine arcs in two rings, the trunk in the middle.",
                "Árbol de hoja perenne visto desde arriba: copa densa de arcos finos en dos anillos y el tronco en el centro.",
                "Latifoglia sempreverde vista dall'alto: chioma densa di archi fini in due anelli, il tronco al centro.",
                "Feuillu persistant vu de dessus : couronne dense en arcs fins sur deux anneaux, le tronc au milieu."),
              words("Baum, immergrün, Laubbaum, Stechpalme, Lorbeer, Magnolie", "tree, evergreen, broadleaf, holly, laurel, magnolia",
                    "árbol, perenne, acebo, laurel, magnolio", "albero, sempreverde, agrifoglio, alloro, magnolia",
                    "arbre, persistant, houx, laurier, magnolia"),
              "Immergrüner Laubbaum (SH-196, Visio: „Breitbl. immer…“): Kronenrand aus 22 kleinen Bögen als Ring (Loch aus 16\n"
              "Bögen), darin mit Abstand die innere Krone aus 16 Bögen, der Stamm als Loch; Kronendurchmesser 6 m.  Anders als der\n"
              "Laubbaum (elf große Bögen, offene Mitte).", d)
    r = d * 0.5
    m.area(m.lobes(r, r, r * 0.97, 22, 0.28), comment="Kronenrand")
    m.area(m.lobes(r, r, r * 0.62, 16, 0.25), comment="Kronenrand innen (Loch)")
    m.area(m.lobes(r, r, r * 0.53, 16, 0.25), comment="innere Krone")
    trunk(m)
    return m


def evergreen_shrub():
    d = 1500
    m = plant("evergreen_shrub", "Evergreen shrub",
              T("Immergrüner Strauch", "Evergreen shrub", "Arbusto de hoja perenne", "Arbusto sempreverde", "Arbuste persistant"),
              T("Immergrüner Strauch von oben: dichter Rand aus feinen Bögen, innen ein zweiter Ring, ohne Stamm.",
                "Evergreen shrub from above: a dense rim of fine arcs with a second ring inside, without a trunk.",
                "Arbusto de hoja perenne visto desde arriba: borde denso de arcos finos con un segundo anillo, sin tronco.",
                "Arbusto sempreverde visto dall'alto: bordo denso di archi fini con un secondo anello, senza tronco.",
                "Arbuste persistant vu de dessus : bord dense en arcs fins avec un second anneau, sans tronc."),
              words("Strauch, immergrün, Buchsbaum, Kirschlorbeer, Rhododendron, Gehölz", "shrub, evergreen, box, cherry laurel, rhododendron",
                    "arbusto, perenne, boj, laurel cerezo, rododendro", "arbusto, sempreverde, bosso, lauroceraso, rododendro",
                    "arbuste, persistant, buis, laurier-cerise, rhododendron"),
              "Immergrüner Strauch (SH-196, Visio: „Strauch, immergrün“): Rand aus 13 kleinen Bögen als Ring (Loch aus 9 Bögen),\n"
              "darin mit Abstand ein Kern aus 9 Bögen; Durchmesser 1,5 m.  Anders als der Laubstrauch (sieben große Bögen, offene\n"
              "Mitte).", d)
    r = d * 0.5
    m.area(m.lobes(r, r, r * 0.97, 13, 0.3), comment="Rand")
    m.area(m.lobes(r, r, r * 0.56, 9, 0.28, phase=0.35), comment="Rand innen (Loch)")
    m.area(m.lobes(r, r, r * 0.45, 9, 0.28, phase=0.35), comment="Kern")
    return m


def frond(cx, cy, a, r0, r1, wmax, k=11, bend=0.14):
    """a palm frond along the angle a from radius r0 to r1 (mm): leaflets as teeth towards the tip on both sides,
    bent slightly to one side"""
    def w(s):
        t = (s - r0) / (r1 - r0)
        return wmax * math.sin(math.pi * min(max(t, 0.0), 1.0)) ** 0.8

    def at(s, off):
        t = (s - r0) / (r1 - r0)
        b = a + bend * t * t
        return (cx + s * math.cos(b) - off * math.sin(b), cy + s * math.sin(b) + off * math.cos(b))
    ds = (r1 - r0) / k
    side = []
    for j in range(1, k):
        s = r0 + ds * j
        side.append((s, 0.62 * w(s)))
        side.append((s + 0.5 * ds, w(s + 0.5 * ds)))
    pts = [at(r0, 0)] + [at(s, o) for s, o in side] + [at(r1, 0)] + [at(s, -o) for s, o in reversed(side)]
    return pts


def palm_tree():
    d = 5000
    m = plant("palm_tree", "Palm tree", T("Palme", "Palm tree", "Palmera", "Palma", "Palmier"),
              T("Palme von oben: neun gefiederte Wedel strahlenförmig um den Stamm.",
                "Palm tree from above: nine feathered fronds radiating around the trunk.",
                "Palmera vista desde arriba: nueve hojas pinnadas en estrella alrededor del tronco.",
                "Palma vista dall'alto: nove fronde pennate a raggiera attorno al tronco.",
                "Palmier vu de dessus : neuf palmes pennées en étoile autour du stipe."),
              words("Palme, Palmenwedel, Hanfpalme, Dattelpalme, Kübelpalme, mediterran", "palm, palm tree, frond, fan palm, date palm, mediterranean",
                    "palmera, palma, hoja, mediterráneo", "palma, fronda, palma da datteri, mediterraneo", "palmier, palme, méditerranéen"),
              "Palme (SH-196): neun Wedel als eigene Flächen von 0,15 bis 0,97 des Radius, die Fiedern als zehn flache Zähne je\n"
              "Seite zur Spitze hin,\n"
              "leicht zur Seite gebogen, mit Abstand um den Stamm (Kreis, Ø 0,45 m); Kronendurchmesser 5 m.", d)
    r = d * 0.5
    m.area(m.ell(r, r, r * 0.09), comment="Stamm")
    for i in range(9):
        m.area(m.poly(frond(r, r, 0.3 + 2 * math.pi * i / 9, r * 0.15, r * 0.97, r * 0.13)), comment="Wedel" if i == 0 else None)
    return m


def succulent():
    d = 300
    m = plant("succulent", "Succulent", T("Sukkulente", "Succulent", "Suculenta", "Succulenta", "Plante succulente"),
              T("Sukkulente von oben: Rosette aus spitzen, fleischigen Blättern in zwei Kränzen.",
                "Succulent from above: a rosette of pointed fleshy leaves in two whorls.",
                "Suculenta vista desde arriba: roseta de hojas carnosas y puntiagudas en dos coronas.",
                "Succulenta vista dall'alto: rosetta di foglie carnose appuntite in due corone.",
                "Plante succulente vue de dessus : rosette de feuilles charnues pointues en deux couronnes."),
              words("Sukkulente, Rosette, Echeverie, Hauswurz, Agave, Steingarten", "succulent, rosette, echeveria, houseleek, agave, rock garden",
                    "suculenta, roseta, echeveria, agave", "succulenta, pianta grassa, rosetta, agave", "succulente, rosette, joubarbe, agave"),
              "Sukkulente (SH-196): äußerer Kranz aus zehn spitzen Blättern (je zwei Bögen nach außen) als Ring, darin versetzt der\n"
              "innere Kranz aus zehn Blättern, in der Mitte ein Loch; Durchmesser 0,30 m.", d)
    r = d * 0.5
    m.area(petals(m, r, r, r * 0.97, r * 0.6, 10, 0.12), comment="äußerer Kranz")
    m.area(petals(m, r, r, r * 0.5, r * 0.3, 10, 0.1, phase=math.pi / 10), comment="äußerer Kranz innen (Loch)")
    m.area(petals(m, r, r, r * 0.42, r * 0.25, 10, 0.1, phase=math.pi / 10), comment="innerer Kranz")
    m.area(m.ell(r, r, r * 0.09), comment="Herz (Loch)")
    return m


GRASS_TIPS = [0.97, 0.8, 0.9, 0.74, 0.95, 0.84, 0.78]


def ornamental_grass():
    d = 1000
    m = plant("ornamental_grass", "Ornamental grass", T("Ziergras", "Ornamental grass", "Gramínea ornamental", "Graminacea ornamentale",
                                                      "Graminée ornementale"),
              T("Ziergras von oben: Horst mit strahlenförmigen Halmen.", "Ornamental grass from above: a clump with radiating blades.",
                "Gramínea ornamental vista desde arriba: mata con hojas en estrella.", "Graminacea ornamentale vista dall'alto: cespo con foglie a raggiera.",
                "Graminée ornementale vue de dessus : touffe aux feuilles rayonnantes."),
              words("Ziergras, Gras, Horst, Chinaschilf, Lampenputzergras, Staude", "ornamental grass, grass, clump, miscanthus, fountain grass",
                    "gramínea, hierba ornamental, mata, miscanto", "graminacea, erba ornamentale, cespo, miscanto",
                    "graminée, herbe ornementale, touffe, miscanthus"),
              "Ziergras (SH-196): Horst als Stern aus 26 langen, schmalen Halmen ungleicher Länge (bis 0,97 des Radius, Grund\n"
              "0,17), leicht zur Seite gebogen, in der Mitte ein Loch; Durchmesser 1,0 m.", d)
    r = d * 0.5
    tips = [GRASS_TIPS[i % len(GRASS_TIPS)] * r for i in range(26)]
    m.area(spikes(m, r, r, tips, r * 0.17, phase=0.1, twist=0.06), comment="Horst")
    m.area(m.ell(r, r, r * 0.08), comment="Mitte (Loch)")
    return m


# ------------------------------------------------------------------------------- beds (areas)

def ground_cover():
    w, h = 2000, 1200
    m = G.area_master("ground_cover", "Ground cover", T("Bodendecker", "Ground cover", "Plantas tapizantes", "Tappezzanti", "Couvre-sol"),
                      G.told(T("Fläche mit Bodendeckern: dicht gesetzte kleine Blattpolster.", "Area of ground cover: small cushions of leaves set close.",
                               "Superficie de plantas tapizantes: pequeños cojines de hojas muy juntos.",
                               "Superficie di tappezzanti: piccoli cuscini di foglie fitti.",
                               "Surface de couvre-sol : petits coussins de feuilles serrés."), w, h),
                      words("Bodendecker, Flächenbepflanzung, Polsterstauden, Efeu, Immergrün, Beet",
                            "ground cover, mass planting, cushion plants, ivy, periwinkle, bed",
                            "tapizantes, cubresuelos, hiedra, vinca, arriate", "tappezzanti, copertura del suolo, edera, pervinca, aiuola",
                            "couvre-sol, plantes tapissantes, lierre, pervenche, massif"),
                      "Bodendecker (SH-196, Visio: „Bodenbede…“): 38 kleine Polster aus sechs bis acht Bögen in fünf versetzten Reihen,\n"
                      "leicht verrückt (fester Startwert), jedes eine Fläche, so groß, dass sie einander und den Rand nicht berühren; der Rand der Fläche\n"
                      "als Linie (Muster dehnt sich mit), 2,00 x 1,20 m.", w, h, PLANT)
    rnd = random.Random(55)
    seeds = []
    for j in range(5):
        for i in range(8 - j % 2):
            seeds.append(((i + 0.5 + 0.5 * (j % 2)) * w / 8 + (rnd.random() - 0.5) * 50, (j + 0.5) * h / 5 + (rnd.random() - 0.5) * 40))
    for i, (x, y) in enumerate(seeds):
        near = min(math.hypot(x - u, y - v) for j, (u, v) in enumerate(seeds) if j != i)
        edge = min(x, y, w - x, h - y)
        r = min(0.47 * near, edge - 15, 120) / 1.18
        k = 6 + int(rnd.random() * 3)
        m.area(m.lobes(x, y, r, k, 0.3, phase=rnd.random() * 2 * math.pi), comment="Polster" if i == 0 else None)
    m.geom(m.rect(0, 0, w, h), nofill=True, comment="Rand der Fläche")
    return m


def _inside(p, poly, r):
    """p lies in the convex polygon at least r from each edge"""
    for i in range(len(poly)):
        (x0, y0), (x1, y1) = poly[i - 1], poly[i]
        ln = math.hypot(x1 - x0, y1 - y0)
        if ((x1 - x0) * (p[1] - y0) - (y1 - y0) * (p[0] - x0)) / ln < r:
            return False
    return True


def perennial_bed():
    w, h = 3000, 2000
    m = G.area_master("perennial_bed", "Perennial bed", T("Staudenbeet", "Perennial bed", "Arriate de vivaces", "Aiuola di perenni",
                                                          "Massif de vivaces"),
                      G.told(T("Staudenbeet mit Pflanzengruppen (Tuffs), die Pflanzen als Punkte.",
                               "Perennial bed with groups of plants (drifts), the plants as dots.",
                               "Arriate de vivaces con grupos de plantas, las plantas como puntos.",
                               "Aiuola di perenni con gruppi di piante, le piante come punti.",
                               "Massif de vivaces avec des groupes de plantes, les plantes en points."), w, h),
                      words("Staudenbeet, Stauden, Rabatte, Beet, Pflanzengruppe, Pflanzplan", "perennial bed, perennials, border, flower bed, drift, planting plan",
                            "arriate, vivaces, parterre, plantación", "aiuola, perenni, bordura, piano di impianto", "massif, vivaces, plate-bande, plan de plantation"),
                      "Staudenbeet (SH-196, Visio: „Staudenrab…“): neun Pflanzengruppen als Flächen mit Fuge (Voronoi-Zellen eines\n"
                      "verrückten Rasters, fester Startwert), in jeder zwei bis fünf Pflanzen als Löcher (Ø 0,16 m) mit Abstand zum Rand der\n"
                      "Gruppe (Muster dehnt sich mit), 3,00 x 2,00 m.", w, h, PLANT)
    cells = G.voronoi(G.jittered(4, 2, w, h, 0.36, 4242, offset=True), w, h, 60)
    G.lay(m, cells, w, h, "Pflanzengruppen")
    r = 80
    first = True
    for c in sorted((p if G._area(p) > 0 else p[::-1] for p in cells), key=lambda p: (round(min(y for _, y in p)), round(min(x for x, _ in p)))):
        cx = sum(x for x, _ in c) / len(c)
        cy = sum(y for _, y in c) / len(c)
        cand = [(cx, cy)] + [(cx + 0.55 * (x - cx), cy + 0.55 * (y - cy)) for x, y in c]
        dots = []
        for p in cand:
            if len(dots) < 5 and _inside(p, c, r + 70) and all(math.hypot(p[0] - u, p[1] - v) >= 3 * r for u, v in dots):
                dots.append(p)
        for x, y in dots:
            m.area(m.ell(x, y, r), comment="Pflanzen (Löcher)" if first else None)
            first = False
    return m


# ------------------------------------------------------------------------------- plant label (a callout)

def plant_label():
    """a callout like the annotations' (make_annotations.py, JD31): text over an underline, the leader from its end nearer
    to the tip (Controls.Association), msvStructureType Callout: the tip dropped on a plant ties the label to it"""
    m = Master("plant_label", "Plant label",
               T("Pflanzenbeschriftung", "Plant label", "Rótulo de planta", "Etichetta pianta", "Étiquette de plante"),
               T("Anzahl und Name einer Pflanze mit Zeiger: ziehen Sie den gelben Punkt auf die Pflanze, die Beschriftung wandert mit ihr; Anzahl und Name in den Shape-Daten.",
                 "Number and name of a plant with a leader: drag the yellow handle onto the plant, the label moves with it; number and name in the shape data.",
                 "Cantidad y nombre de una planta con línea guía: arrastre el punto amarillo hasta la planta, el rótulo se mueve con ella; cantidad y nombre en los datos de forma.",
                 "Quantità e nome di una pianta con linea guida: trascina il punto giallo sulla pianta, l'etichetta la segue; quantità e nome nei dati della forma.",
                 "Nombre et nom d'une plante avec ligne de repère : faites glisser la poignée jaune sur la plante, l'étiquette la suit ; nombre et nom dans les données de forme."),
               words("Pflanzenbeschriftung, Beschriftung, Pflanzenliste, Pflanzname, Stückzahl, Bezugslinie", "plant label, label, plant list, plant name, quantity, leader",
                     "rótulo, etiqueta, lista de plantas, nombre, cantidad", "etichetta, elenco piante, nome, quantità, linea guida",
                     "étiquette, liste des plantes, nom, quantité, ligne de repère"),
               comment="Pflanzenbeschriftung (SH-196, Visio: „Pflanzenbes…“): wie die Beschriftung gerade Linie der Anmerkungen (JD31,\n"
                       "make_annotations.py, Papiergröße 40 x 8 mm): Text über dem Unterstrich, Bezugslinie vom näheren Ende zur Spitze\n"
                       "(Controls.Association, msvStructureType Callout: auf eine Pflanze gezogen klebt die Spitze dort und die\n"
                       "Beschriftung wandert mit); die Spitze endet in einem Punkt (sie liegt in der Fläche der Pflanze, ISO 128-22).\n"
                       "Text: Anzahl und Pflanzenname aus den Shape-Daten (Felder), z. B. „3 Acer campestre“.",
               text={l: "{fld 0} {fld 1}" for l in ("de", "en", "es", "it", "fr")}, style="Text Only")
    m.cells(Width=("40 mm", "1.5 in"), Height=("8 mm", "0.3 in"), VerticalAlign="2", LeftMargin="0 pt", RightMargin="0 pt",
            TopMargin="0 pt", BottomMargin=("1 mm", "0.04 in"), FillForegnd="LineColor", FillPattern="1", **A.LINES, **A.DARK)
    m.cell("LinePattern", "1")
    m.user(A.STRUCT + [("Ax", "Controls.Association"), ("Ay", "Controls.Association.Y"), ("Out", A.OUT_BOX),
                       ("E", "IF(User.Ax<Width*0.5,0,Width)", None, "das Ende des Unterstrichs, das der Spitze näher ist"),
                       ("Dot", "0.8 mm", "0.03 in", "Radius des Punkts an der Spitze")])
    m.paras([{"HorzAlign": "IF(User.Ax<Width*0.5,0,2)"}])
    m.props([{"name": "Count", "label": T("Anzahl", "Number", "Cantidad", "Quantità", "Nombre"),
              "prompt": T("Anzahl der Pflanzen (die Zahl vor dem Namen)", "Number of plants (the figure before the name)",
                          "Número de plantas (la cifra delante del nombre)", "Numero di piante (la cifra prima del nome)",
                          "Nombre de plantes (le chiffre devant le nom)"),
              "type": 2, "format": q("0"), "value": "3"},
             {"name": "Plant", "label": T("Pflanze", "Plant", "Planta", "Pianta", "Plante"),
              "prompt": T("Name der Pflanze (botanisch oder deutsch)", "Name of the plant (botanical or common)",
                          "Nombre de la planta (botánico o común)", "Nome della pianta (botanico o comune)",
                          "Nom de la plante (botanique ou courant)"),
              "type": 0, "value": q("Acer campestre")}])
    m.fields([{"value": "Prop.Count", "format": q("0"), "type": 2}, {"value": "Prop.Plant", "format": q("@"), "type": 0}])
    m.geom([moveto("0", "0"), lineto("Width", "0")], nofill=True, comment="Unterstrich")
    m.geom([moveto("User.E", "0"), lineto("User.Ax", "User.Ay")], nofill=True, noshow="NOT(User.Out)", comment="Bezugslinie")
    m.geom([ellipse("User.Ax", "User.Ay", "User.Dot", "User.Dot")], noline=True, noshow="NOT(User.Out)", comment="Punkt in Linienfarbe")
    m.controls([A.assoc("User.E", "0")])
    return m

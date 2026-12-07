# sym_poi2.py -- (JD45) SH-189 Interessante Punkte, the rest after the probe sheet (sym_poi.py): 61 pins.
#
# The pin of sym_poi.pin: a tile of 10 mm on a pointer, the pictogram in the design's light colour on the
# variant colour (part Pictogram, 90 % of the tile); the fire alarm in safety red after ISO 3864-1 with a
# white pictogram.  Pictograms of JD31 (make_signs.py) and JD34 (make_escape_plan.py) are taken where they
# fit (stairs, airport, bus, rail, accommodation, waste bin, drinks, fire alarm); the other motives are drawn
# here in their style (the user's decision: own pictograms, no tracing of ISO 7001/7010): plain, angular,
# every surface a figure of its own beside the others with a joint (about 0.03 of the field, 0.27 mm),
# small inner forms as holes (a round hole is a disc of its own: the sections of a part are filled together
# even-odd), arcs only for round things.  Coordinates are fractions of the square field, the motive within
# about 0.15 .. 0.85.
#
# Prohibitions (no smoking, no entry, no exit, no parking): the motive with a slanted bar from top left to
# bottom right in the same light colour, a surface of its own; the motive is cut back around the bar with a
# joint (cut()).  The tile stays in the variant colour: these are guidance pins, not the red prohibition
# sign of ISO 7010.
#
# The motives are built as items (poly / disc, in fractions) so they can be moved, scaled, turned and cut;
# pieces() turns them into the (rows, comment) pieces of pieces_text.

import math

import make_escape_plan as EP
import make_signs as SG
from common import kw, P, C, box, arc_pts, pieces_text, RED
from sym_poi import pin, from_signs, from_master, sections_of  # noqa: F401 -- the shared pin helpers of SH-189

GAP = 0.03          # the joint between surfaces (fraction of the field)
BAR = 0.045         # half the width of the prohibition bar


# ------------------------------------------------------------------------------- items

def poly(pts, holes=(), com=None):
    return {"k": "poly", "pts": [tuple(p) for p in pts], "holes": [[tuple(p) for p in h] for h in holes], "com": com}


def rect(x0, y0, x1, y1, holes=(), com=None):
    return poly(box(x0, y0, x1, y1), holes, com)


def disc(cx, cy, r, com=None):
    return {"k": "disc", "c": (cx, cy), "r": r, "com": com}


def circle_pts(cx, cy, r, k=40):
    return [(cx + r * math.cos(2 * math.pi * i / k), cy + r * math.sin(2 * math.pi * i / k)) for i in range(k)]


def area(pts):
    return 0.5 * sum(pts[i][0] * pts[(i + 1) % len(pts)][1] - pts[(i + 1) % len(pts)][0] * pts[i][1] for i in range(len(pts)))


def _clean(pts):
    """rounded to 1/10000 of the field, repeated points left out"""
    out = []
    for x, y in pts:
        p = (round(x, 4), round(y, 4))
        if not out or p != out[-1]:
            out.append(p)
    if len(out) > 1 and out[0] == out[-1]:
        out.pop()
    return out


def pieces(items):
    """the items as pieces (rows, comment) for pieces_text"""
    out = []
    for it in items:
        if it["k"] == "disc":
            out.append((C(round(it["c"][0], 4), round(it["c"][1], 4), round(it["r"], 4)), it["com"]))
        else:
            out.append((P(_clean(it["pts"]), [_clean(h) for h in it["holes"]]), it["com"]))
    return out


def xf(items, s=1.0, dx=0.0, dy=0.0, rot=0.0, c=(0.5, 0.5), flip=False):
    """items turned by rot degrees about c, scaled by s about c (mirrored left-right first if flip), moved by dx, dy"""
    a = math.radians(rot)
    ca, sa = math.cos(a), math.sin(a)

    def f(p):
        x, y = p[0] - c[0], p[1] - c[1]
        if flip:
            x = -x
        x, y = x * ca - y * sa, x * sa + y * ca
        return (c[0] + s * x + dx, c[1] + s * y + dy)
    out = []
    for it in items:
        if it["k"] == "disc":
            out.append(disc(*f(it["c"]), it["r"] * s, it["com"]))
        else:
            out.append(poly([f(p) for p in it["pts"]], [[f(p) for p in h] for h in it["holes"]], it["com"]))
    return out


def _clip(pts, nx, ny, c, off):
    """the part of a polygon with (p - c).n >= off (Sutherland-Hodgman); None if nothing worth keeping is left"""
    def d(p):
        return (p[0] - c[0]) * nx + (p[1] - c[1]) * ny - off
    out = []
    for i, a in enumerate(pts):
        b = pts[(i + 1) % len(pts)]
        da, db = d(a), d(b)
        if da >= 0:
            out.append(a)
        if (da >= 0) != (db >= 0):
            t = da / (da - db)
            out.append((a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])))
    return out if len(out) >= 3 and abs(area(out)) > 6e-4 else None


def cut(items, c, ang, half):
    """items cut back from a band of half width `half` through c in the direction ang (degrees)"""
    a = math.radians(ang)
    nx, ny = -math.sin(a), math.cos(a)
    out = []
    for it in items:
        if it["k"] == "disc":
            dc = (it["c"][0] - c[0]) * nx + (it["c"][1] - c[1]) * ny
            if abs(dc) >= it["r"] + half:
                out.append(it)
                continue
            it = poly(circle_pts(it["c"][0], it["c"][1], it["r"]), com=it["com"])
        com = it["com"]
        for sg in (1, -1):
            o = _clip(it["pts"], sg * nx, sg * ny, c, half)
            if o:
                hs = [h2 for h2 in (_clip(h, sg * nx, sg * ny, c, half) for h in it["holes"]) if h2]
                out.append(poly(o, hs, com))
                com = None
    return out


def band(c, ang, length, half):
    """a straight bar: middle c, direction ang (degrees), half length and half width"""
    a = math.radians(ang)
    ux, uy, nx, ny = math.cos(a), math.sin(a), -math.sin(a), math.cos(a)
    return [(c[0] + sl * length * ux + sh * half * nx, c[1] + sl * length * uy + sh * half * ny)
            for sl, sh in ((-1, -1), (1, -1), (1, 1), (-1, 1))]


def prohibited(items):
    """the motive cut back around the prohibition bar (top left to bottom right), the bar itself"""
    return cut(items, (0.5, 0.5), -45, BAR + GAP) + [poly(band((0.5, 0.5), -45, 0.4, BAR), com="Verbotsbalken (eigene Fläche)")]


def sector(cx, cy, r0, r1, a0, a1, k=12, com=None):
    """a ring sector between the radii r0 < r1 from a0 to a1 (degrees)"""
    return poly(arc_pts(cx, cy, r1, r1, a0, a1, k) + arc_pts(cx, cy, r0, r0, a1, a0, k), com=com)


def ring(cx, cy, r0, r1, com=None):
    """a ring: the outer disc and the inner one as a hole (two sections, filled together even-odd)"""
    return [disc(cx, cy, r1, com), disc(cx, cy, r0)]


def drop(cx, cy, r, com=None):
    """a drop: round below (radius r about cx, cy), the tip 2 r above the middle"""
    return poly([(cx, cy + 2 * r)] + arc_pts(cx, cy, r, r, 30, -210, 14), com=com)


def stroke(pts, w, com=None):
    """a polyline of width w as one figure (mitred joints, square ends)"""
    def unit(a, b):
        d = math.dist(a, b)
        return ((b[0] - a[0]) / d, (b[1] - a[1]) / d)
    left, right = [], []
    for i, p in enumerate(pts):
        if i == 0 or i == len(pts) - 1:
            u = unit(pts[0], pts[1]) if i == 0 else unit(pts[-2], pts[-1])
            nx, ny, k = -u[1], u[0], w / 2
        else:
            u1, u2 = unit(pts[i - 1], p), unit(p, pts[i + 1])
            n1, n2 = (-u1[1], u1[0]), (-u2[1], u2[0])
            mx, my = n1[0] + n2[0], n1[1] + n2[1]
            ml = math.hypot(mx, my)
            nx, ny = mx / ml, my / ml
            k = (w / 2) / (nx * n1[0] + ny * n1[1])
        left.append((p[0] + nx * k, p[1] + ny * k))
        right.append((p[0] - nx * k, p[1] - ny * k))
    return poly(left + right[::-1], com=com)


def zigzag(x0, x1, y, amp, t, k, com=None):
    """a wave band from x0 to x1: k teeth of height amp, thickness t"""
    top = [(x0 + (x1 - x0) * i / (2 * k), y + (amp if i % 2 else 0)) for i in range(2 * k + 1)]
    return poly(top + [(x, yy - t) for x, yy in reversed(top)], com=com)


# ------------------------------------------------------------------------------- motives used more than once

def man(cx=0.5, y0=0.15, s=1.0, arms=True):
    """a standing figure after make_signs.person("men"), scaled by s from its feet (cx, y0); joints stay 0.025"""
    g = 0.025
    hw, lw = 0.12 * s, 0.055 * s
    top, crotch = y0 + 0.51 * s, y0 + 0.25 * s
    body = [(cx - hw, top), (cx + hw, top), (cx + hw, crotch), (cx + hw - lw, crotch), (cx + hw - lw, y0), (cx + g / 2, y0),
            (cx + g / 2, crotch), (cx - g / 2, crotch), (cx - g / 2, y0), (cx - hw + lw, y0), (cx - hw + lw, crotch), (cx - hw, crotch)]
    out = [disc(cx, y0 + 0.625 * s, 0.075 * s, "Kopf"), poly(body, com="Rumpf und Beine")]
    if arms:
        out += [rect(cx - hw - g - lw, y0 + 0.27 * s, cx - hw - g, top, com="Arme"), rect(cx + hw + g, y0 + 0.27 * s, cx + hw + g + lw, top)]
    return out


def bust(cx, y0, s=1.0, com="Person"):
    """head and shoulders, the shoulders from y0 up (width 0.36 s)"""
    w = 0.18 * s
    sh = [(cx - w, y0), (cx + w, y0), (cx + w, y0 + 0.12 * s), (cx + 0.12 * s, y0 + 0.19 * s), (cx - 0.12 * s, y0 + 0.19 * s),
          (cx - w, y0 + 0.12 * s)]
    return [disc(cx, y0 + 0.19 * s + GAP + 0.085 * s, 0.085 * s, f"{com}: Kopf"), poly(sh, com="Schultern")]


def car_side():
    """a car from the side, driving to +x: body with wheel arches and two windows (holes), wheels as discs"""
    yb, w1, w2, rw, ra = 0.3, 0.31, 0.69, 0.075, 0.1
    body = ([(0.15, yb)] + arc_pts(w1, yb, ra, ra, 180, 0, 10) + arc_pts(w2, yb, ra, ra, 180, 0, 10)
            + [(0.85, yb), (0.85, 0.44), (0.8, 0.47), (0.66, 0.48), (0.58, 0.62), (0.34, 0.62), (0.25, 0.48), (0.15, 0.46)])
    win = [[(0.53, 0.505), (0.615, 0.505), (0.565, 0.59), (0.53, 0.59)], [(0.295, 0.505), (0.5, 0.505), (0.5, 0.59), (0.35, 0.59)]]
    return [poly(body, win, "Auto von der Seite, Fenster als Löcher"), disc(w1, yb, rw, "Räder"), disc(w2, yb, rw)]


def car_front():
    """a car from the front: body with windscreen and lamps (holes), two tyres below"""
    body = [(0.18, 0.31), (0.82, 0.31), (0.82, 0.5), (0.75, 0.54), (0.68, 0.73), (0.32, 0.73), (0.25, 0.54), (0.18, 0.5)]
    holes = [[(0.335, 0.57), (0.665, 0.57), (0.625, 0.68), (0.375, 0.68)], box(0.23, 0.39, 0.34, 0.46), box(0.66, 0.39, 0.77, 0.46)]
    return [poly(body, holes, "Auto von vorn: Scheibe und Lampen als Löcher"), rect(0.22, 0.17, 0.34, 0.28, com="Reifen"),
            rect(0.66, 0.17, 0.78, 0.28)]


def exit_door():
    """the exit: door frame with an open leaf at the left, the arrow out to the right"""
    frame = [(0.15, 0.16), (0.21, 0.16), (0.21, 0.78), (0.45, 0.78), (0.45, 0.16), (0.51, 0.16), (0.51, 0.84), (0.15, 0.84)]
    return [poly(frame, com="Türzarge und Sturz"), poly([(0.24, 0.19), (0.36, 0.24), (0.36, 0.7), (0.24, 0.75)], com="offenes Türblatt"),
            poly(EP.arrow_pts(0.56, 0.86, 0.47, 0.045, 0.125, 0.13), com="Pfeil hinaus")]


def cigarette():
    """a cigarette lying, filter at the left, two strands of smoke over the burning end"""
    def strand(x, y0, y1, k=4, amp=0.03, w=0.035):
        left = [(x + (amp if i % 2 else 0), y0 + (y1 - y0) * i / k) for i in range(k + 1)]
        return poly(left + [(px + w, py) for px, py in reversed(left)])
    smoke = [strand(0.62, 0.53, 0.84), strand(0.72, 0.53, 0.76)]
    smoke[0]["com"] = "Rauch"
    return [rect(0.15, 0.36, 0.29, 0.47, com="Filter"), rect(0.315, 0.36, 0.85, 0.47, com="Zigarette")] + smoke


def valve(y, com="Absperrventil"):
    """a valve in a pipe on the height y: the two pipe ends, the body (bow tie) with its stem, the hand wheel above"""
    body = [(0.37, y - 0.12), (0.5, y - 0.025), (0.63, y - 0.12), (0.63, y + 0.12), (0.52, y + 0.04), (0.52, y + 0.2), (0.48, y + 0.2),
            (0.48, y + 0.04), (0.37, y + 0.12)]
    return [rect(0.15, y - 0.05, 0.34, y + 0.05, com="Leitung"), rect(0.66, y - 0.05, 0.85, y + 0.05), poly(body, com=f"{com} mit Spindel"),
            rect(0.35, y + 0.23, 0.65, y + 0.29, com="Handrad")]


def P_letter():
    """the angular P of make_signs.parking"""
    outer = [(0.33, 0.18), (0.46, 0.18), (0.46, 0.42), (0.6, 0.42), (0.69, 0.51), (0.69, 0.73), (0.6, 0.82), (0.33, 0.82)]
    hole = [(0.46, 0.53), (0.54, 0.53), (0.57, 0.56), (0.57, 0.68), (0.54, 0.71), (0.46, 0.71)]
    return [poly(outer, [hole], "P")]


def suitcase(x0, y0, x1, y1, hw=0.12, com="Koffer"):
    """a suitcase: body with two straps (holes), the handle above"""
    cx, t = (x0 + x1) / 2, 0.05
    straps = [box(x0 + (x1 - x0) * 0.2, y0 + 0.05, x0 + (x1 - x0) * 0.2 + t, y1 - 0.05),
              box(x1 - (x1 - x0) * 0.2 - t, y0 + 0.05, x1 - (x1 - x0) * 0.2, y1 - 0.05)]
    hy = y1 + GAP
    handle = [(cx - hw, hy), (cx - hw + t, hy), (cx - hw + t, hy + 0.06), (cx + hw - t, hy + 0.06), (cx + hw - t, hy), (cx + hw, hy),
              (cx + hw, hy + 0.11), (cx - hw, hy + 0.11)]
    return [poly(box(x0, y0, x1, y1), straps, com), poly(handle, com="Griff")]


def info_i(x0, y0, s):
    """the angular i of make_signs.information, its box (0.4 .. 0.6 x 0.2 .. 0.8) at x0, y0 scaled by s"""
    stem = [(0.4, 0.2), (0.6, 0.2), (0.6, 0.26), (0.55, 0.26), (0.55, 0.62), (0.4, 0.62), (0.4, 0.56), (0.45, 0.56), (0.45, 0.26), (0.4, 0.26)]
    f = [(x0 + (x - 0.4) * s, y0 + (y - 0.2) * s) for x, y in stem]
    return [rect(x0 + 0.05 * s, y0 + 0.5 * s, x0 + 0.15 * s, y0 + 0.6 * s, com="i: Punkt"), poly(f, com="i: Schaft")]


def bed(x0, y0, s):
    """the bed of make_signs.accommodation (box 0.16 .. 0.84 x 0.22 .. 0.62) at x0, y0 scaled by s"""
    pts = [(0.16, 0.22), (0.22, 0.22), (0.22, 0.3), (0.78, 0.3), (0.78, 0.22), (0.84, 0.22), (0.84, 0.42), (0.22, 0.42), (0.22, 0.62),
           (0.16, 0.62)]

    def f(x, y):
        return (x0 + (x - 0.16) * s, y0 + (y - 0.22) * s)
    blanket = [f(0.41, 0.45), f(0.82, 0.45), f(0.82, 0.57), f(0.41, 0.57)]
    hx, hy = f(0.33, 0.505)
    return [poly([f(x, y) for x, y in pts], com="Bett"), disc(hx, hy, 0.055 * s, "Kopf"), poly(blanket, com="Decke")]


def spanner(xl=-0.29, xr=0.26, R=0.12, Rl=0.085, hw=0.04, jaw=0.05, hexa=0.045):
    """an open-ended spanner along x about 0 (head right, ring end left with a hexagonal hole), as one figure"""
    th = math.degrees(math.asin(hw / R))
    tj = math.degrees(math.asin(jaw / R))
    tl = math.degrees(math.asin(hw / Rl))
    pts = [(xl + Rl * math.cos(math.radians(tl)), hw)]
    pts += arc_pts(xr, 0, R, R, 180 - th, tj, 14)
    xj = xr + R * math.cos(math.radians(tj))
    pts += [(xr, jaw), (xr, -jaw), (xj, -jaw)]          # the jaw, open to the right
    pts += arc_pts(xr, 0, R, R, -tj, -180 + th, 14)
    pts += arc_pts(xl, 0, Rl, Rl, -tl, -360 + tl, 16)
    hexagon = [(xl + hexa * math.cos(math.radians(30 + 60 * i)), hexa * math.sin(math.radians(30 + 60 * i))) for i in range(6)]
    return [poly([(x + 0.5, y + 0.5) for x, y in pts], [[(x + 0.5, y + 0.5) for x, y in hexagon]], "Schraubenschlüssel")]


# ------------------------------------------------------------------------------- the pins

def mk(file, name_u, names, what, keys, comment, items, colour=None):
    """a pin from items (drawn here) or from a pictogram master of JD31/JD34"""
    if hasattr(items, "parts"):
        picto = from_master(items)
    else:
        picto = [("Pictogram", pieces_text(pieces(items)), None)]
    return pin(file, name_u, names, what, keys, comment, picto, colour)


def exit_pin():
    return mk("poi_exit", "Exit", kw("Ausgang", "Exit", "Salida", "Uscita", "Sortie"),
              kw("ein Ausgang aus dem Gebäude oder Bereich", "an exit from the building or area", "una salida del edificio o de la zona",
                 "un'uscita dall'edificio o dall'area", "une sortie du bâtiment ou de la zone"),
              kw("Ausgang, Exit, Tür, Hinausgehen, Beenden", "exit, way out, door, leave", "salida, puerta, salir", "uscita, porta, uscire",
                 "sortie, porte, sortir"),
              "Ausgang (SH-189; Visio: „Beenden“, Fehlübersetzung von Exit): eigenes Motiv, Türzarge mit offenem Türblatt links,\n"
              "ein Pfeil nach rechts hinaus (anders als das grüne Notausgang-Zeichen von SH-E08, dort zeigt der Pfeil in die Tür).",
              exit_door())


def no_smoking():
    return mk("poi_no_smoking", "No smoking", kw("Rauchverbot", "No smoking", "Prohibido fumar", "Vietato fumare", "Interdiction de fumer"),
              kw("Rauchen verboten", "smoking prohibited", "aquí no se permite fumar", "divieto di fumo", "il est interdit de fumer ici"),
              kw("Rauchverbot, Nichtraucher, Rauchen verboten, Zigarette, Verbot", "no smoking, non-smoking, smoking prohibited, cigarette",
                 "prohibido fumar, no fumadores, cigarrillo, prohibición", "vietato fumare, non fumatori, sigaretta, divieto",
                 "interdiction de fumer, non-fumeurs, cigarette, interdiction"),
              "Rauchverbot (SH-189): die Zigarette des Raucherbereichs, ausgespart um den schrägen Verbotsbalken (helle Farbe,\n"
              "eigene Fläche); die Kachel bleibt in der Variantenfarbe (kein rotes Verbotszeichen).",
              prohibited(cigarette()))


def smoking_area():
    return mk("poi_smoking_area", "Smoking area", kw("Raucherbereich", "Smoking area", "Zona de fumadores", "Area fumatori", "Espace fumeurs"),
              kw("ein Bereich, in dem Rauchen erlaubt ist", "an area where smoking is allowed", "una zona donde se permite fumar",
                 "un'area dove è consentito fumare", "un espace où il est permis de fumer"),
              kw("Raucherbereich, Raucher, Raucherzone, Rauchen, Zigarette", "smoking area, smokers, smoking zone, smoking, cigarette",
                 "zona de fumadores, fumadores, fumar, cigarrillo", "area fumatori, fumatori, fumare, sigaretta",
                 "espace fumeurs, fumeurs, fumer, cigarette"),
              "Raucherbereich (SH-189; Visio: „Raucher“): liegende Zigarette (Filter mit Fuge), zwei Rauchfahnen über dem Ende.",
              cigarette())


def fire_alarm():
    return mk("poi_fire_alarm", "Fire alarm", kw("Feueralarm", "Fire alarm", "Alarma de incendio", "Allarme incendio", "Alarme incendie"),
              kw("ein Handfeuermelder (Brandmelder) zum Auslösen des Feueralarms", "a manual call point to raise the fire alarm",
                 "un pulsador manual para dar la alarma de incendio", "un pulsante manuale per dare l'allarme incendio",
                 "un déclencheur manuel pour donner l'alarme incendie"),
              kw("Feueralarm, Brandmelder, Feuermelder, Handfeuermelder, Alarm, Brandschutz",
                 "fire alarm, call point, manual call point, alarm, fire safety",
                 "alarma de incendio, pulsador de alarma, pulsador manual, alarma", "allarme incendio, pulsante di allarme, pulsante manuale, allarme",
                 "alarme incendie, déclencheur manuel, bouton d'alarme, alarme"),
              "Feueralarm (SH-189): Piktogramm „Brandmelder“ aus SH-E08 (make_escape_plan.fire_alarm), Kachel rot nach\n"
              "ISO 3864-1, weißes Piktogramm.", EP.fire_alarm(), RED)


def sprinkler_shutoff():
    # the pipe at the top with the valve at the left, the sprinkler head under it at the right with its spray
    y = 0.62
    pipe = [rect(0.44, y - 0.045, 0.85, y + 0.045, com="Leitung")]
    body = [(0.15, y - 0.11), (0.28, y - 0.02), (0.41, y - 0.11), (0.41, y + 0.11), (0.3, y + 0.035), (0.3, y + 0.15), (0.26, y + 0.15),
            (0.26, y + 0.035), (0.15, y + 0.11)]
    wheel = rect(0.16, y + 0.18, 0.4, y + 0.23, com="Handrad")
    head = poly([(0.635, y - 0.075), (0.685, y - 0.075), (0.685, y - 0.12), (0.77, y - 0.12), (0.77, y - 0.165), (0.55, y - 0.165),
                 (0.55, y - 0.12), (0.635, y - 0.12)], com="Sprinklerkopf mit Sprühteller")
    spray = []
    for k, a in enumerate((-140, -115, -90, -65, -40)):
        ang = math.radians(a)
        cx, cy = 0.66 + 0.2 * math.cos(ang), y - 0.17 + 0.2 * math.sin(ang)
        spray.append(poly(band((cx, cy), a, 0.05, 0.02), com="Sprühstrahlen" if k == 0 else None))
    return mk("poi_sprinkler_shutoff", "Sprinkler shutoff",
              kw("Sprinklerabsperrung", "Sprinkler shutoff", "Corte de rociadores", "Intercettazione sprinkler", "Vanne d'arrêt sprinkler"),
              kw("die Absperrung (Ventil) der Sprinkleranlage", "the shut-off valve of the sprinkler system",
                 "la válvula de corte del sistema de rociadores", "la valvola di intercettazione dell'impianto sprinkler",
                 "la vanne d'arrêt de l'installation sprinkler"),
              kw("Sprinklerabsperrung, Sprinkler, Sprinklerventil, Absperrventil, Löschanlage",
                 "sprinkler shutoff, sprinkler, sprinkler valve, shut-off valve, extinguishing system",
                 "corte de rociadores, rociadores, válvula de rociadores, válvula de corte",
                 "sprinkler, valvola sprinkler, valvola di intercettazione, impianto di estinzione",
                 "vanne d'arrêt sprinkler, sprinkler, vanne d'arrêt, extinction automatique"),
              "Sprinklerabsperrung (SH-189): Leitung oben mit Absperrventil (Doppelkegel, Spindel, Handrad) am linken Ende, rechts\n"
              "unter der Leitung der Sprinklerkopf mit Sprühteller und fünf Sprühstrahlen im Fächer, je mit Fuge.  Deutung: Kachel in der\n"
              "Variantenfarbe (Haustechnik, kein Brandschutzzeichen nach ISO 7010).",
              pipe + [poly(body, com="Absperrventil mit Spindel"), wheel, head] + spray)


def water_shutoff():
    return mk("poi_water_shutoff", "Water shutoff",
              kw("Wasserabsperrung", "Water shutoff", "Corte de agua", "Chiusura dell'acqua", "Coupure d'eau"),
              kw("der Absperrhahn der Wasserleitung", "the main water shut-off valve", "la llave de paso del agua",
                 "il rubinetto di chiusura dell'acqua", "le robinet d'arrêt de l'eau"),
              kw("Wasserabsperrung, Absperrhahn, Hauptwasserhahn, Wasser, Ventil", "water shutoff, shut-off valve, stopcock, water main, valve",
                 "corte de agua, llave de paso, válvula, agua", "chiusura dell'acqua, rubinetto, valvola, acqua",
                 "coupure d'eau, robinet d'arrêt, vanne, eau"),
              "Wasserabsperrung (SH-189): Absperrventil in der Leitung (Doppelkegel mit Spindel, Handrad darüber), ein Tropfen\n"
              "darüber, je mit Fuge.", valve(0.3) + [drop(0.5, 0.7, 0.075, "Tropfen")])


def main_switch():
    cx, cy = 0.5, 0.45
    return mk("poi_main_electrical_switch", "Main electrical switch",
              kw("Elektro-Hauptschalter", "Main electrical switch", "Interruptor general", "Interruttore generale", "Interrupteur général"),
              kw("der Hauptschalter der Stromversorgung", "the main switch of the power supply", "el interruptor general del suministro eléctrico",
                 "l'interruttore generale dell'alimentazione elettrica", "l'interrupteur général de l'alimentation électrique"),
              kw("Elektro-Hauptschalter, Hauptschalter, Strom, Abschaltung, Elektrik", "main switch, electrical shutoff, power, isolator, electricity",
                 "interruptor general, corte eléctrico, electricidad, corriente", "interruttore generale, sezionatore, elettricità, corrente",
                 "interrupteur général, coupure électrique, électricité, courant"),
              "Elektro-Hauptschalter (SH-189): Ein-Aus-Zeichen nach der Art von IEC 60417-5010 (eigene Maße), ein oben offener\n"
              "Ring (Außenradius 0,3) und ein Strich durch die Öffnung, mit Fuge.",
              [sector(cx, cy, 0.22, 0.3, 120, 420, 30, "Ring, oben offen"), rect(0.455, 0.5, 0.545, 0.85, com="Strich")])


def generator():
    bolt = [(0.675, 0.65), (0.54, 0.45), (0.63, 0.45), (0.58, 0.31), (0.74, 0.51), (0.65, 0.51), (0.74, 0.65)]
    louvres = [box(0.22, y, 0.44, y + 0.04) for y in (0.38, 0.47, 0.56)]
    return mk("poi_emergency_generator", "Emergency generator",
              kw("Notstromaggregat", "Emergency generator", "Grupo electrógeno", "Gruppo elettrogeno", "Groupe électrogène"),
              kw("ein fest eingebautes Stromaggregat für die Notstromversorgung", "a fixed generator set for emergency power",
                 "un grupo electrógeno fijo para la alimentación de emergencia", "un gruppo elettrogeno fisso per l'alimentazione di emergenza",
                 "un groupe électrogène fixe pour l'alimentation de secours"),
              kw("Notstromaggregat, Generator, feststehender Generator, Stromaggregat, Notstrom",
                 "emergency generator, generator, standby generator, generator set, emergency power",
                 "grupo electrógeno, generador, generador de emergencia, energía de emergencia",
                 "gruppo elettrogeno, generatore, generatore di emergenza, alimentazione di emergenza",
                 "groupe électrogène, générateur, groupe de secours, alimentation de secours"),
              "Notstromaggregat (SH-189; Visio: „Feststehend… Generator“): Gehäuse auf einem Grundrahmen, links drei\n"
              "Lüftungsschlitze (Motor) und der Auspuff darüber, rechts ein Blitz (Generator), Schlitze und Blitz als Löcher.",
              [rect(0.15, 0.28, 0.85, 0.7, louvres + [bolt], "Gehäuse mit Lüftungsschlitzen und Blitz (Löcher)"),
               rect(0.15, 0.18, 0.85, 0.25, com="Grundrahmen"), rect(0.26, 0.73, 0.33, 0.84, com="Auspuff")])


def no_entry():
    return mk("poi_no_entry", "No entry", kw("Keine Einfahrt", "No entry", "Entrada prohibida", "Divieto di accesso", "Accès interdit"),
              kw("keine Einfahrt für Fahrzeuge", "no entry for vehicles", "prohibida la entrada de vehículos", "divieto di accesso ai veicoli",
                 "accès interdit aux véhicules"),
              kw("Keine Einfahrt, Einfahrt verboten, Zufahrt, Fahrzeuge, Verbot", "no entry, do not enter, no vehicles, access, prohibition",
                 "entrada prohibida, prohibido el paso, vehículos, prohibición", "divieto di accesso, accesso vietato, veicoli, divieto",
                 "accès interdit, sens interdit, véhicules, interdiction"),
              "Keine Einfahrt (SH-189): Auto von vorn, ausgespart um den schrägen Verbotsbalken (helle Farbe, eigene Fläche).\n"
              "Deutung: „Einfahrt“ für Fahrzeuge (Verkehrszeichen „Verbot der Einfahrt“), darum das Auto.",
              prohibited(car_front()))


def no_exit():
    return mk("poi_no_exit", "No exit", kw("Kein Ausgang", "No exit", "No es salida", "Non è un'uscita", "Pas de sortie"),
              kw("hier ist kein Ausgang", "this is not an exit", "aquí no hay salida", "qui non c'è uscita", "ce n'est pas une sortie"),
              kw("Kein Ausgang, kein Notausgang, Tür, Verbot", "no exit, not an exit, door, prohibition", "no es salida, sin salida, puerta, prohibición",
                 "non è un'uscita, nessuna uscita, porta, divieto", "pas de sortie, sortie interdite, porte, interdiction"),
              "Kein Ausgang (SH-189): das Motiv „Ausgang“, ausgespart um den schrägen Verbotsbalken (helle Farbe, eigene Fläche).",
              prohibited(exit_door()))


def stairs():
    return mk("poi_stairs", "Stairs", kw("Treppen", "Stairs", "Escaleras", "Scale", "Escalier"),
              kw("eine Treppe zu anderen Geschossen", "stairs to other floors", "escaleras a otras plantas", "scale verso altri piani",
                 "un escalier vers les autres étages"),
              kw("Treppen, Treppe, Treppenhaus, Stufen, Geschoss", "stairs, staircase, steps, floor", "escaleras, escalera, peldaños, planta",
                 "scale, scala, gradini, piano", "escalier, marches, étage"),
              "Treppen (SH-189): Piktogramm „Treppe“ aus SH-274 (make_signs.stairs) auf der Pin-Kachel.", SG.stairs())


def lift():
    cab = poly(box(0.38, 0.15, 0.85, 0.85), [box(0.44, 0.21, 0.79, 0.79)], "Kabine (Rahmen)")
    return mk("poi_lift", "Lift", kw("Aufzug", "Lift", "Ascensor", "Ascensore", "Ascenseur"),
              kw("ein Aufzug", "a lift (elevator)", "un ascensor", "un ascensore", "un ascenseur"),
              kw("Aufzug, Fahrstuhl, Lift, Personenaufzug", "lift, elevator, passenger lift", "ascensor, elevador", "ascensore, elevatore",
                 "ascenseur, élévateur"),
              "Aufzug (SH-189): Kabine als Rahmen mit einer Person darin (ohne Arme), links zwei Dreiecke auf und ab.",
              [cab] + man(0.615, 0.25, 0.68, arms=False)
              + [poly([(0.15, 0.55), (0.33, 0.55), (0.24, 0.7)], com="auf"), poly([(0.15, 0.45), (0.33, 0.45), (0.24, 0.3)], com="ab")])


def air_transport():
    return mk("poi_air_transport", "Air transport", kw("Luftverkehr", "Air transport", "Transporte aéreo", "Trasporto aereo", "Transport aérien"),
              kw("Flughafen oder Flugverbindung", "an airport or air connection", "aeropuerto o conexión aérea", "aeroporto o collegamento aereo",
                 "aéroport ou liaison aérienne"),
              kw("Luftverkehr, Flughafen, Flugzeug, Flug, Abflug", "air transport, airport, aeroplane, flight, departures",
                 "transporte aéreo, aeropuerto, avión, vuelo", "trasporto aereo, aeroporto, aereo, volo", "transport aérien, aéroport, avion, vol"),
              "Luftverkehr (SH-189): Piktogramm „Flughafen“ aus SH-274 (make_signs.airport) auf der Pin-Kachel.", SG.airport())


def baggage():
    return mk("poi_baggage", "Baggage", kw("Gepäck", "Baggage", "Equipaje", "Bagagli", "Bagages"),
              kw("Gepäckausgabe oder Gepäckaufbewahrung", "baggage claim or left luggage", "recogida o consigna de equipaje",
                 "ritiro o deposito bagagli", "retrait ou consigne des bagages"),
              kw("Gepäck, Koffer, Gepäckausgabe, Gepäckaufbewahrung", "baggage, luggage, suitcase, baggage claim, left luggage",
                 "equipaje, maleta, recogida de equipaje, consigna", "bagagli, valigia, ritiro bagagli, deposito bagagli",
                 "bagages, valise, retrait des bagages, consigne"),
              "Gepäck (SH-189): Koffer mit zwei Riemen (Löcher), der Griff darüber mit Fuge.", suitcase(0.2, 0.17, 0.8, 0.66))


def baggage_trolley():
    frame = [(0.15, 0.84), (0.22, 0.84), (0.27, 0.3), (0.85, 0.3), (0.85, 0.24), (0.21, 0.24)]
    return mk("poi_baggage_trolley", "Baggage trolley",
              kw("Gepäckwagen", "Baggage trolley", "Carro de equipaje", "Carrello portabagagli", "Chariot à bagages"),
              kw("Gepäckwagen zum Ausleihen", "baggage trolleys to borrow", "carros de equipaje disponibles", "carrelli portabagagli disponibili",
                 "chariots à bagages à disposition"),
              kw("Gepäckwagen, Kofferkuli, Gepäckkarren, Gepäck", "baggage trolley, luggage cart, baggage cart, luggage",
                 "carro de equipaje, carrito, equipaje", "carrello portabagagli, carrello, bagagli", "chariot à bagages, chariot, bagages"),
              "Gepäckwagen (SH-189): Wagen von der Seite (schräger Schiebebügel und Ladefläche eine Fläche, zwei Räder), darauf\n"
              "ein großer und ein kleiner Koffer, je mit Fuge.",
              [poly(frame, com="Schiebebügel und Ladefläche"), disc(0.33, 0.17, 0.05, "Räder"), disc(0.75, 0.17, 0.05)]
              + [rect(0.3, 0.33, 0.56, 0.68, com="großer Koffer"), rect(0.38, 0.71, 0.48, 0.75, com="Griff"),
                 rect(0.59, 0.33, 0.83, 0.55, com="kleiner Koffer"), rect(0.66, 0.58, 0.76, 0.62, com="Griff")])


def bus():
    return mk("poi_bus", "Bus", kw("Bus", "Bus", "Autobús", "Autobus", "Bus"),
              kw("Bushaltestelle oder Busbahnhof", "a bus stop or bus station", "parada o estación de autobuses", "fermata o stazione degli autobus",
                 "arrêt de bus ou gare routière"),
              kw("Bus, Bushaltestelle, Busbahnhof, Omnibus, Nahverkehr", "bus, bus stop, bus station, coach, public transport",
                 "autobús, parada de autobús, estación de autobuses, transporte público", "autobus, fermata, stazione degli autobus, trasporto pubblico",
                 "bus, autobus, arrêt de bus, gare routière, transports en commun"),
              "Bus (SH-189): Piktogramm „Bushaltestelle“ aus SH-274 (make_signs.bus_stop) auf der Pin-Kachel.", SG.bus_stop())


def metro():
    cx, cy, r0, r1 = 0.5, 0.47, 0.31, 0.37
    arch = ([(cx - r1, 0.15), (cx - r0, 0.15)] + arc_pts(cx, cy, r0, r0, 180, 0, 18) + [(cx + r0, 0.15), (cx + r1, 0.15)]
            + arc_pts(cx, cy, r1, r1, 0, 180, 18))
    body = [(0.3, 0.22), (0.7, 0.22), (0.7, 0.62), (0.64, 0.7), (0.36, 0.7), (0.3, 0.62)]
    holes = [[(0.35, 0.47), (0.65, 0.47), (0.65, 0.6), (0.61, 0.65), (0.39, 0.65), (0.35, 0.6)], box(0.35, 0.29, 0.42, 0.35), box(0.58, 0.29, 0.65, 0.35)]
    return mk("poi_metro", "Metro", kw("U-Bahn", "Metro", "Metro", "Metropolitana", "Métro"),
              kw("eine U-Bahn-Station", "a metro (underground) station", "una estación de metro", "una stazione della metropolitana",
                 "une station de métro"),
              kw("U-Bahn, Untergrundbahn, Metro, U-Bahnhof, Nahverkehr", "metro, underground, subway, tube, station",
                 "metro, metropolitano, subterráneo, estación", "metropolitana, metro, sotterranea, stazione",
                 "métro, métropolitain, station, souterrain"),
              "U-Bahn (SH-189): Triebwagen von vorn (Scheibe und Lampen als Löcher) in einem Tunnelbogen, mit Fuge.",
              [poly(arch, com="Tunnelbogen"), poly(body, holes, "Triebwagen von vorn")])


def taxi():
    return mk("poi_taxi", "Taxi", kw("Taxi", "Taxi", "Taxi", "Taxi", "Taxi"),
              kw("ein Taxistand", "a taxi rank", "una parada de taxis", "un posteggio taxi", "une station de taxis"),
              kw("Taxi, Taxistand, Droschke, Fahrdienst", "taxi, taxi rank, cab, taxi stand", "taxi, parada de taxis", "taxi, posteggio taxi",
                 "taxi, station de taxis"),
              "Taxi (SH-189): Auto von der Seite (Fenster als Löcher, Räder mit Fuge in den Radkästen), das Taxischild auf dem\n"
              "Dach.", car_side() + [rect(0.38, 0.65, 0.54, 0.73, com="Taxischild")])


def rail_transport():
    return mk("poi_rail_transport", "Rail transport",
              kw("Schienenverkehr", "Rail transport", "Transporte ferroviario", "Trasporto ferroviario", "Transport ferroviaire"),
              kw("Bahnhof oder Bahnverbindung", "a railway station or rail connection", "estación o conexión ferroviaria",
                 "stazione o collegamento ferroviario", "gare ou liaison ferroviaire"),
              kw("Schienenverkehr, Bahn, Zug, Bahnhof, Eisenbahn", "rail transport, railway, train, station",
                 "transporte ferroviario, tren, ferrocarril, estación", "trasporto ferroviario, treno, ferrovia, stazione",
                 "transport ferroviaire, train, chemin de fer, gare"),
              "Schienenverkehr (SH-189): Piktogramm aus SH-274 (make_signs.rail) auf der Pin-Kachel.", SG.rail())


def heliport():
    body = [(0.15, 0.5), (0.5, 0.46), (0.5, 0.36), (0.74, 0.36), (0.85, 0.46), (0.85, 0.53), (0.76, 0.63), (0.5, 0.63), (0.5, 0.55),
            (0.22, 0.56), (0.19, 0.68), (0.15, 0.68)]
    skid = [(0.44, 0.22), (0.86, 0.22), (0.86, 0.26), (0.76, 0.26), (0.76, 0.33), (0.72, 0.33), (0.72, 0.26), (0.58, 0.26), (0.58, 0.33),
            (0.54, 0.33), (0.54, 0.26), (0.44, 0.26)]
    return mk("poi_heliport", "Heliport",
              kw("Hubschrauberlandeplatz", "Heliport", "Helipuerto", "Eliporto", "Héliport"),
              kw("ein Landeplatz für Hubschrauber", "a landing site for helicopters", "un lugar de aterrizaje para helicópteros",
                 "un'area di atterraggio per elicotteri", "une aire d'atterrissage pour hélicoptères"),
              kw("Hubschrauberlandeplatz, Hubschrauber, Helikopter, Landeplatz", "heliport, helipad, helicopter, landing site",
                 "helipuerto, helicóptero, helisuperficie", "eliporto, elisuperficie, elicottero", "héliport, hélisurface, hélicoptère"),
              "Hubschrauberlandeplatz (SH-189; Visio: „Hubschrauber“): Hubschrauber von der Seite (Kabine mit Scheibe als Loch,\n"
              "Heckausleger und Leitwerk eine Fläche), Rotor mit Mast, Kufen mit Streben, je mit Fuge.",
              [poly(body, [[(0.7, 0.5), (0.8, 0.5), (0.74, 0.58), (0.7, 0.58)]], "Rumpf"), rect(0.6, 0.66, 0.64, 0.71, com="Mast"),
               rect(0.25, 0.74, 0.86, 0.79, com="Rotor"), poly(skid, com="Kufen")])


def water_transport():
    return mk("poi_water_transport", "Water transport",
              kw("Wasserverkehr", "Water transport", "Transporte acuático", "Trasporto per via d'acqua", "Transport par voie d'eau"),
              kw("Fähranleger oder Schiffsanlegestelle", "a ferry terminal or boat landing", "embarcadero de ferry o barco",
                 "imbarco traghetti o battelli", "embarcadère de ferry ou de bateau"),
              kw("Wasserverkehr, Fähre, Schiff, Anleger, Hafen", "water transport, ferry, ship, boat, pier", "ferry, barco, embarcadero, puerto",
                 "traghetto, nave, battello, imbarcadero", "ferry, bateau, navire, embarcadère"),
              "Wasserverkehr (SH-189): Schiff (Fähre) von der Seite (Rumpf, Aufbau mit Fenstern als Löchern, Brücke, Schornstein),\n"
              "darunter eine Welle, je mit Fuge.",
              [poly([(0.14, 0.45), (0.86, 0.45), (0.77, 0.29), (0.21, 0.29)], com="Rumpf"),
               rect(0.25, 0.48, 0.67, 0.6, [box(0.3, 0.52, 0.36, 0.56), box(0.43, 0.52, 0.49, 0.56), box(0.56, 0.52, 0.62, 0.56)], "Aufbau"),
               rect(0.33, 0.63, 0.55, 0.71, com="Brücke"), poly([(0.6, 0.63), (0.7, 0.63), (0.72, 0.8), (0.62, 0.8)], com="Schornstein"),
               zigzag(0.14, 0.86, 0.21, 0.035, 0.045, 5, "Welle")])


def tunnel():
    cx, cy, r = 0.5, 0.46, 0.21
    portal = ([(0.15, 0.16), (cx - r, 0.16), (cx - r, cy)] + arc_pts(cx, cy, r, r, 180, 0, 18) + [(cx + r, 0.16), (0.85, 0.16), (0.85, 0.8),
                                                                                                    (0.15, 0.8)])
    road = [(0.33, 0.16), (0.67, 0.16), (0.555, 0.42), (0.445, 0.42)]
    dashes = [[(0.487, 0.19), (0.513, 0.19), (0.51, 0.26), (0.49, 0.26)], [(0.492, 0.3), (0.508, 0.3), (0.506, 0.36), (0.494, 0.36)]]
    return mk("poi_tunnel", "Tunnel", kw("Tunnel", "Tunnel", "Túnel", "Galleria", "Tunnel"),
              kw("ein Tunnel", "a tunnel", "un túnel", "una galleria", "un tunnel"),
              kw("Tunnel, Unterführung, Durchfahrt, Straße", "tunnel, underpass, road", "túnel, paso subterráneo, carretera",
                 "galleria, tunnel, sottopasso, strada", "tunnel, passage souterrain, route"),
              "Tunnel (SH-189): Tunnelportal mit runder Öffnung, darin die Straße in Fluchtperspektive mit Fuge.",
              [poly(portal, com="Portal"), poly(road, dashes, "Straße mit Mittellinie (Löcher)")])


def car_rental():
    car = xf(car_side(), 0.72, 0.0, 0.26)
    shaft = [(0.42, 0.255), (0.62, 0.255), (0.62, 0.19), (0.67, 0.19), (0.67, 0.255), (0.72, 0.255), (0.72, 0.19), (0.77, 0.19), (0.77, 0.255),
             (0.84, 0.255), (0.84, 0.315), (0.42, 0.315)]
    return mk("poi_car_rental", "Car rental", kw("Autoverleih", "Car rental", "Alquiler de coches", "Autonoleggio", "Location de voitures"),
              kw("eine Autovermietung", "a car hire desk", "una oficina de alquiler de coches", "un servizio di autonoleggio",
                 "une agence de location de voitures"),
              kw("Autoverleih, Autovermietung, Mietwagen, Schlüssel", "car rental, car hire, rent a car, key", "alquiler de coches, coche de alquiler, llave",
                 "autonoleggio, noleggio auto, chiave", "location de voitures, loueur, clé"),
              "Autoverleih (SH-189): Auto von der Seite oben (das Auto von „Taxi“ auf 72 %), darunter ein Schlüssel (Ring mit\n"
              "Loch, Bart), je mit Fuge.  Deutung: der Vermietschalter; „Mietwagen“ ist Abholung und Rückgabe.",
              car + ring(0.28, 0.285, 0.05, 0.11, "Schlüsselring") + [poly(shaft, com="Schlüsselbart")])


def rental_car():
    car = xf(car_side(), 0.72, 0.0, 0.26)
    tag = xf([poly([(0.34, 0.3), (0.43, 0.39), (0.82, 0.39), (0.82, 0.21), (0.43, 0.21)], com="Anhängeschild")]
             + [disc(0.43, 0.3, 0.03, "Loch")], 1.0, 0, 0, -12, (0.58, 0.3))
    return mk("poi_rental_car", "Rental car", kw("Mietwagen", "Rental car", "Coche de alquiler", "Auto a noleggio", "Voiture de location"),
              kw("Abholung und Rückgabe von Mietwagen", "rental car pick-up and return", "recogida y devolución de coches de alquiler",
                 "ritiro e riconsegna delle auto a noleggio", "retrait et retour des voitures de location"),
              kw("Mietwagen, Mietauto, Rückgabe, Abholung", "rental car, hire car, car return, pick-up", "coche de alquiler, devolución, recogida",
                 "auto a noleggio, riconsegna, ritiro", "voiture de location, retour, retrait"),
              "Mietwagen (SH-189): Auto von der Seite oben (72 %), darunter ein Anhängeschild mit Loch (schräg), je mit Fuge; anders\n"
              "als „Autoverleih“ (Schlüssel).  Deutung: Abholung und Rückgabe der Mietwagen.", car + tag)


def no_parking():
    return mk("poi_no_parking", "No parking", kw("Parkverbot", "No parking", "Prohibido aparcar", "Divieto di sosta", "Stationnement interdit"),
              kw("Parken verboten", "parking prohibited", "aquí no se permite estacionar", "sosta vietata", "il est interdit de stationner ici"),
              kw("Parkverbot, Parken verboten, Halteverbot, Verbot", "no parking, parking prohibited, no stopping, prohibition",
                 "prohibido aparcar, no estacionar, prohibición", "divieto di sosta, sosta vietata, divieto",
                 "stationnement interdit, interdiction de stationner, interdiction"),
              "Parkverbot (SH-189): das eckige P von SH-274 (make_signs.parking), ausgespart um den schrägen Verbotsbalken (helle\n"
              "Farbe, eigene Fläche).", prohibited(P_letter()))


def traffic_lights():
    return mk("poi_traffic_lights", "Traffic lights", kw("Ampel", "Traffic lights", "Semáforo", "Semaforo", "Feux de circulation"),
              kw("eine Ampel", "traffic lights", "un semáforo", "un semaforo", "des feux de circulation"),
              kw("Ampel, Lichtsignal, Kreuzung, Verkehr", "traffic lights, traffic signal, crossing, traffic", "semáforo, cruce, tráfico",
                 "semaforo, incrocio, traffico", "feux tricolores, feu rouge, carrefour, circulation"),
              "Ampel (SH-189): Gehäuse mit drei runden Leuchten als Löchern (je ein Kreis), der Mast darunter mit Fuge.",
              [rect(0.36, 0.27, 0.64, 0.86, com="Gehäuse"), disc(0.5, 0.37, 0.075, "Leuchten (Löcher)"), disc(0.5, 0.565, 0.075),
               disc(0.5, 0.76, 0.075), rect(0.47, 0.14, 0.53, 0.24, com="Mast")])


def ticket_sales():
    x0, x1, y0, y1, r = 0.17, 0.83, 0.33, 0.67, 0.065
    yc = (y0 + y1) / 2
    out = ([(x0, y0), (x1, y0), (x1, yc - r)] + arc_pts(x1, yc, r, r, 270, 90, 10) + [(x1, y1), (x0, y1)]
           + arc_pts(x0, yc, r, r, 90, -90, 10))
    perf = [box(0.335, y, 0.36, y + 0.04) for y in (0.37, 0.43, 0.49, 0.55, 0.61)]
    lines = [box(0.42, 0.53, 0.75, 0.57), box(0.42, 0.43, 0.65, 0.47)]
    return mk("poi_ticket_sales", "Ticket sales", kw("Kartenverkauf", "Ticket sales", "Venta de billetes", "Biglietteria", "Billetterie"),
              kw("Verkauf von Fahrkarten oder Eintrittskarten", "a ticket office", "venta de billetes y entradas", "vendita di biglietti",
                 "vente de billets"),
              kw("Kartenverkauf, Fahrkarten, Eintrittskarten, Tickets, Kasse", "ticket sales, ticket office, tickets, box office",
                 "venta de billetes, taquilla, entradas", "biglietteria, biglietti, cassa", "billetterie, guichet, billets"),
              "Kartenverkauf (SH-189): Eintrittskarte, schräg, mit runden Kerben an den Enden, Perforation und zwei Textzeilen als\n"
              "Löchern.", xf([poly(out, perf + lines, "Karte mit Perforation und Zeilen (Löcher)")], rot=15))


def hotel_information():
    return mk("poi_hotel_information", "Hotel information",
              kw("Hotelinformation", "Hotel information", "Información hotelera", "Informazioni alberghiere", "Information hôtelière"),
              kw("Auskunft und Vermittlung von Hotelzimmern", "hotel information and booking", "información y reserva de hoteles",
                 "informazioni e prenotazione alberghi", "information et réservation d'hôtels"),
              kw("Hotelinformation, Zimmervermittlung, Hotelreservierung, Information", "hotel information, hotel booking, accommodation desk, information",
                 "información hotelera, reserva de hotel, información", "informazioni alberghiere, prenotazione alberghi, informazioni",
                 "information hôtelière, réservation d'hôtel, information"),
              "Hotelinformation (SH-189): das i von SH-274 (make_signs.information) links, das Bett von „Unterkunft“ rechts,\n"
              "beide verkleinert.", info_i(0.15, 0.2, 0.9) + bed(0.36, 0.26, 0.72))


def hotel():
    return mk("poi_hotel", "Hotel", kw("Hotel", "Hotel", "Hotel", "Albergo", "Hôtel"),
              kw("ein Hotel oder eine Unterkunft", "a hotel or accommodation", "un hotel o alojamiento", "un albergo o alloggio",
                 "un hôtel ou un hébergement"),
              kw("Hotel, Unterkunft, Übernachtung, Bett", "hotel, accommodation, lodging, bed", "hotel, alojamiento, cama", "albergo, hotel, alloggio, letto",
                 "hôtel, hébergement, lit"),
              "Hotel (SH-189): Piktogramm „Unterkunft“ aus SH-274 (make_signs.accommodation) auf der Pin-Kachel.", SG.accommodation())


def room_service():
    dome = [(0.19, 0.38)] + arc_pts(0.5, 0.38, 0.31, 0.31, 180, 0, 20)
    return mk("poi_room_service", "Room service",
              kw("Zimmerservice", "Room service", "Servicio de habitaciones", "Servizio in camera", "Service d'étage"),
              kw("Speisen und Getränke auf das Zimmer", "food and drinks served to the room", "comida y bebida servidas en la habitación",
                 "cibo e bevande serviti in camera", "repas et boissons servis en chambre"),
              kw("Zimmerservice, Etagenkellner, Etagenservice, Speiseglocke", "room service, floor waiter, cloche, in-room dining",
                 "servicio de habitaciones, camarero de piso, campana", "servizio in camera, cameriere di piano, cloche",
                 "service d'étage, service en chambre, cloche"),
              "Zimmerservice (SH-189; Visio: „Etagenkellner“): Speiseglocke (Halbkreis) mit Knauf auf einem Tablett, je mit\n"
              "Fuge.", [poly(dome, com="Glocke"), disc(0.5, 0.75, 0.04, "Knauf"), rect(0.15, 0.28, 0.85, 0.345, com="Tablett")])


def cocktail():
    glass = [(0.2, 0.8), (0.72, 0.8), (0.49, 0.5), (0.49, 0.22), (0.6, 0.18), (0.6, 0.15), (0.32, 0.15), (0.32, 0.18), (0.43, 0.22),
             (0.43, 0.5)]
    return mk("poi_cocktail", "Cocktail", kw("Cocktail", "Cocktail", "Cóctel", "Cocktail", "Cocktail"),
              kw("eine Cocktailbar", "a cocktail bar", "una coctelería", "un cocktail bar", "un bar à cocktails"),
              kw("Cocktail, Cocktailbar, Longdrink, Getränke", "cocktail, cocktail bar, drinks, lounge", "cóctel, coctelería, bebidas",
                 "cocktail, cocktail bar, bevande", "cocktail, bar à cocktails, boissons"),
              "Cocktail (SH-189): Cocktailglas (Kelch, Stiel und Fuß eine Fläche) mit Olive als Loch, ein Spieß schräg darüber.",
              [poly(glass, com="Glas"), disc(0.4, 0.69, 0.045, "Olive (Loch)"), poly(band((0.7, 0.87), 30, 0.1, 0.02), com="Spieß")])


def beer():
    r = 0.05625
    foam = [(0.18, 0.66), (0.63, 0.66), (0.63, 0.74)]
    for k in range(4):
        foam += arc_pts(0.63 - r - 2 * r * k, 0.74, r, r, 0, 180, 8)
    return mk("poi_beer", "Beer", kw("Bier", "Beer", "Cerveza", "Birra", "Bière"),
              kw("Bierausschank oder Kneipe", "a pub or beer bar", "una cervecería", "una birreria", "une brasserie ou un bar à bière"),
              kw("Bier, Kneipe, Bierkrug, Ausschank, Biergarten", "beer, pub, beer mug, tavern, beer garden", "cerveza, cervecería, jarra, bar",
                 "birra, birreria, boccale, pub", "bière, brasserie, chope, pub"),
              "Bier (SH-189): Bierkrug mit zwei Rillen (Löcher), eckiger Henkel (Rahmen), die Schaumkrone darüber mit runden\n"
              "Blasen, je mit Fuge.",
              [rect(0.21, 0.15, 0.6, 0.63, [box(0.3, 0.22, 0.34, 0.56), box(0.47, 0.22, 0.51, 0.56)], "Krug"),
               poly(box(0.63, 0.24, 0.81, 0.55), [box(0.68, 0.3, 0.76, 0.49)], "Henkel"), poly(foam, com="Schaum")])


def wine():
    bottle = [(0.17, 0.15), (0.37, 0.15), (0.37, 0.56), (0.3, 0.65), (0.3, 0.85), (0.24, 0.85), (0.24, 0.65), (0.17, 0.56)]
    gx, r, top, lvl, t = 0.64, 0.17, 0.84, 0.64, 0.035
    bowl = ([(gx - r, top), (gx - r + t, top), (gx - r + t, lvl), (gx + r - t, lvl), (gx + r - t, top), (gx + r, top), (gx + r, 0.62)]
            + arc_pts(gx, 0.62, r, r, 0, -180, 16))
    foot = [(gx - 0.02, 0.42), (gx + 0.02, 0.42), (gx + 0.02, 0.2), (gx + 0.12, 0.2), (gx + 0.12, 0.15), (gx - 0.12, 0.15), (gx - 0.12, 0.2),
            (gx - 0.02, 0.2)]
    return mk("poi_wine", "Wine", kw("Wein", "Wine", "Vino", "Vino", "Vin"),
              kw("Weinbar oder Weinverkauf", "a wine bar or wine shop", "una vinoteca o bar de vinos", "un'enoteca o wine bar",
                 "un bar à vin ou une cave"),
              kw("Wein, Weinbar, Weinstube, Weinglas, Flasche", "wine, wine bar, wine shop, wine glass, bottle", "vino, vinoteca, copa, botella",
                 "vino, enoteca, bicchiere, bottiglia", "vin, bar à vin, cave, verre, bouteille"),
              "Wein (SH-189): Weinflasche mit Etikett (Loch) und Weinglas; im Glas der Wein als Fläche, darüber nur der Rand,\n"
              "Stiel und Fuß mit Fuge.",
              [poly(bottle, [box(0.2, 0.27, 0.34, 0.43)], "Flasche mit Etikett"), poly(bowl, com="Glas mit Wein"), poly(foot, com="Stiel und Fuß")])


def tumbler(xl, xr, top, bottom, inset, level, t=0.035):
    """a glass (trapezoid, narrower below by `inset` each side) with a drink up to `level`: above it only the
    rim of thickness t, below it full (one figure)"""
    def xl_at(y):
        return xl + inset * (top - y) / (top - bottom)

    def xr_at(y):
        return xr - inset * (top - y) / (top - bottom)
    return [(xl, top), (xl + t, top), (xl_at(level) + t, level), (xr_at(level) - t, level), (xr - t, top), (xr, top),
            (xr - inset, bottom), (xl + inset, bottom)]


def fruit_juice():
    glass = tumbler(0.15, 0.5, 0.62, 0.15, 0.04, 0.42)
    straw = [(0.3, 0.46), (0.335, 0.46), (0.335, 0.81), (0.25, 0.865), (0.232, 0.835), (0.3, 0.79)]
    cx, cy = 0.69, 0.69
    orange = [disc(cx, cy, 0.15, "Orangenscheibe, sechs Spalten als Löcher")]
    for k in range(6):
        mid = math.radians(60 * k + 30)
        orange.append(poly([(cx + 0.022 * math.cos(mid), cy + 0.022 * math.sin(mid))] + arc_pts(cx, cy, 0.112, 0.112, 60 * k + 7, 60 * k + 53, 6)))
    return mk("poi_fruit_juice", "Fruit juice", kw("Fruchtsaft", "Fruit juice", "Zumo de fruta", "Succo di frutta", "Jus de fruits"),
              kw("Saftbar oder alkoholfreie Getränke", "a juice bar or soft drinks", "un bar de zumos o bebidas sin alcohol",
                 "un bar di spremute o bevande analcoliche", "un bar à jus ou des boissons sans alcool"),
              kw("Fruchtsaft, Saft, Saftbar, Orangensaft, alkoholfrei", "fruit juice, juice, juice bar, orange juice, soft drinks",
                 "zumo, jugo, zumo de naranja, sin alcohol", "succo di frutta, succo, spremuta, analcolico", "jus de fruits, jus, jus d'orange, sans alcool"),
              "Fruchtsaft (SH-189): Glas mit Saft (oben nur der Rand), ein geknickter Strohhalm, rechts oben eine Orangenscheibe\n"
              "mit sechs Spalten als Löchern, je mit Fuge.",
              [poly(glass, com="Glas mit Saft"), poly(straw, com="Strohhalm")] + orange)


def bar():
    return mk("poi_bar", "Bar", kw("Bar", "Bar", "Bar", "Bar", "Bar"),
              kw("eine Bar oder Getränkeausgabe", "a bar or drinks counter", "un bar o barra de bebidas", "un bar o banco bevande",
                 "un bar ou un comptoir à boissons"),
              kw("Bar, Getränke, Theke, Ausschank, Balken", "bar, drinks, counter, beverages", "bar, bebidas, barra", "bar, bevande, bancone",
                 "bar, boissons, comptoir"),
              "Bar (SH-189; Visio: „Balken“, Fehlübersetzung von Bar): Piktogramm „Getränke“ aus SH-274 (make_signs.drinks).",
              SG.drinks())


def notes():
    """two quavers with a beam: heads (ellipses) and stems one figure"""
    rx, ry, w = 0.095, 0.068, 0.04          # the heads' radii, the stems' width
    h1, h2 = (0.3, 0.3), (0.67, 0.24)       # the heads' middles
    t0 = math.degrees(math.acos((rx - w) / rx))   # where a stem's left edge meets its head
    s1, s2 = h1[0] + rx, h2[0] + rx         # the stems' right edges (tangent at the heads' right ends)
    top1, top2, th = 0.84, 0.77, 0.09       # the beam: top at the left and right end, thickness
    k = (top2 - top1) / (s2 - (s1 - w))

    def beam(x, base):
        return base + k * (x - (s1 - w))

    def head(h):
        return [(h[0] + rx * math.cos(math.radians(a)), h[1] + ry * math.sin(math.radians(a)))
                for a in [t0 + (360 - t0) * i / 20 for i in range(21)]]
    # inner side of the stems and the beam, round the right head, outer side, round the left head
    pts = [(s1, h1[1]), (s1, beam(s1, top1 - th)), (s2 - w, beam(s2 - w, top1 - th))] + head(h2)
    pts += [(s2, beam(s2, top1)), (s1 - w, top1)] + head(h1)
    return [poly(pts, com="zwei Achtelnoten mit Balken")]


def live_music():
    return mk("poi_live_music", "Live music", kw("Livemusik", "Live music", "Música en directo", "Musica dal vivo", "Musique live"),
              kw("ein Ort mit Livemusik", "a live music venue", "un local con música en directo", "un locale con musica dal vivo",
                 "un lieu de musique live"),
              kw("Livemusik, Musik, Konzert, Bühne, Noten", "live music, music, concert, stage, notes", "música en directo, música, concierto, escenario",
                 "musica dal vivo, musica, concerto, palco", "musique live, musique, concert, scène"),
              "Livemusik (SH-189): zwei Achtelnoten mit Balken, Köpfe (Ellipsen), Hälse und Balken eine Fläche.", notes())


def casino():
    def die(cx, cy, a, pips, com):
        hs = 0.145
        d = [disc(cx + px, cy + py, 0.032, None) for px, py in pips]
        return xf([rect(cx - hs, cy - hs, cx + hs, cy + hs, com=com)] + d, rot=a, c=(cx, cy))
    q = 0.075
    return mk("poi_casino", "Casino", kw("Kasino", "Casino", "Casino", "Casinò", "Casino"),
              kw("ein Spielkasino", "a casino", "un casino", "un casinò", "un casino"),
              kw("Kasino, Spielbank, Glücksspiel, Würfel", "casino, gambling, gaming, dice", "casino, juego, apuestas, dados",
                 "casinò, gioco d'azzardo, dadi", "casino, jeux d'argent, dés"),
              "Kasino (SH-189): zwei Würfel, gegeneinander gedreht, die Augen (5 und 3) als runde Löcher.",
              die(0.33, 0.35, -10, [(-q, -q), (q, -q), (0, 0), (-q, q), (q, q)], "Würfel (Augen als Löcher)")
              + die(0.66, 0.65, 14, [(-q, -q), (0, 0), (q, q)], None))


def atm():
    keys = [box(x, y, x + 0.05, y + 0.04) for y in (0.5, 0.57) for x in (0.28, 0.355, 0.43)]
    holes = [box(0.28, 0.66, 0.72, 0.8)] + keys + [box(0.53, 0.53, 0.72, 0.57), box(0.3, 0.42, 0.7, 0.45)]
    housing = rect(0.2, 0.36, 0.8, 0.86, holes, "Automat mit Bildschirm, Tasten, Kartenschlitz und Ausgabeschlitz (Löcher)")
    return mk("poi_atm", "ATM", kw("Geldautomat", "ATM", "Cajero automático", "Bancomat", "Distributeur de billets"),
              kw("ein Geldautomat", "a cash machine", "un cajero automático", "uno sportello bancomat", "un distributeur automatique de billets"),
              kw("Geldautomat, Bankautomat, Bargeld, Bank", "ATM, cash machine, cashpoint, cash, bank", "cajero automático, efectivo, banco",
                 "bancomat, sportello automatico, contanti, banca", "distributeur de billets, DAB, espèces, banque"),
              "Geldautomat (SH-189): Automat mit Bildschirm, sechs Tasten, Karten- und Ausgabeschlitz (Löcher), darunter ein\n"
              "Geldschein mit Wertkreis (Loch), je mit Fuge.",
              [housing, rect(0.27, 0.15, 0.73, 0.33, com="Geldschein"), disc(0.5, 0.24, 0.05, "Wertkreis (Loch)")])


def currency_exchange():
    note = rect(0.15, 0.5, 0.58, 0.8, com="Geldschein")
    up = poly(EP.arrow_pts(0.62, 0.86, 0.69, 0.03, 0.08, 0.09), com="Pfeile")
    down = xf([poly(EP.arrow_pts(0.62, 0.86, 0.69, 0.03, 0.08, 0.09))], flip=True, dx=0.0, dy=-0.39)
    return mk("poi_currency_exchange", "Currency exchange",
              kw("Geldwechsel", "Currency exchange", "Cambio de divisas", "Cambio valuta", "Bureau de change"),
              kw("eine Wechselstube", "a bureau de change", "una oficina de cambio", "un ufficio di cambio", "un bureau de change"),
              kw("Geldwechsel, Wechselstube, Devisen, Währung", "currency exchange, bureau de change, foreign exchange, money",
                 "cambio de divisas, casa de cambio, moneda", "cambio valuta, valuta, denaro", "bureau de change, change, devises"),
              "Geldwechsel (SH-189): Geldschein mit Wertkreis (Loch) oben links, Münze (Scheibe mit Randring als Loch) unten\n"
              "rechts, zwei Pfeile gegeneinander, je mit Fuge.",
              [note, disc(0.365, 0.65, 0.07, "Wertkreis (Loch)"), up] + down + ring(0.66, 0.32, 0.12, 0.17, "Münze") + [disc(0.66, 0.32, 0.09)])


def customs():
    cap = [(0.58, 0.79), (0.8, 0.79), (0.8, 0.815), (0.76, 0.815), (0.74, 0.87), (0.62, 0.87), (0.6, 0.815), (0.58, 0.815)]
    return mk("poi_customs", "Customs", kw("Zoll", "Customs", "Aduana", "Dogana", "Douane"),
              kw("die Zollkontrolle", "customs control", "el control de aduanas", "il controllo doganale", "le contrôle douanier"),
              kw("Zoll, Zollkontrolle, Zollabfertigung, Grenze", "customs, customs control, border, declaration", "aduana, control aduanero, frontera",
                 "dogana, controllo doganale, confine", "douane, contrôle douanier, frontière"),
              "Zoll (SH-189): Zollbeamter mit Mütze hinter dem Tresen, ein Koffer auf dem Tresen, je mit Fuge.",
              [rect(0.15, 0.36, 0.85, 0.42, com="Tresen"), rect(0.19, 0.15, 0.81, 0.33, com="Tresen vorn"),
               poly([(0.56, 0.45), (0.82, 0.45), (0.82, 0.58), (0.76, 0.63), (0.62, 0.63), (0.56, 0.58)], com="Beamter: Schultern"),
               disc(0.69, 0.71, 0.055, "Kopf"), poly(cap, com="Mütze")]
              + suitcase(0.18, 0.45, 0.48, 0.64, 0.07, "Koffer"))


def immigration():
    book = poly(box(0.5, 0.2, 0.82, 0.74), [box(0.56, 0.3, 0.76, 0.34)], "Reisepass mit Zeile (Loch)")
    return mk("poi_immigration", "Immigration", kw("Einwanderung", "Immigration", "Inmigración", "Immigrazione", "Immigration"),
              kw("die Passkontrolle", "passport control", "el control de pasaportes", "il controllo passaporti", "le contrôle des passeports"),
              kw("Einwanderung, Passkontrolle, Reisepass, Grenzkontrolle, Einreise", "immigration, passport control, passport, border control, arrivals",
                 "inmigración, control de pasaportes, pasaporte, frontera", "immigrazione, controllo passaporti, passaporto, frontiera",
                 "immigration, contrôle des passeports, passeport, frontière"),
              "Einwanderung (SH-189; Passkontrolle): eine Person (Kopf und Schultern) links, rechts ein Reisepass mit Wappen\n"
              "(Ring als Loch mit Scheibe) und Zeile, je mit Fuge.",
              bust(0.3, 0.2, 1.0) + [book, disc(0.66, 0.55, 0.075, "Wappen: Ring als Loch"), disc(0.66, 0.55, 0.045)])


def prayer_room():
    right = ([(0.515, 0.27), (0.515, 0.79)] + arc_pts(0.56, 0.79, 0.045, 0.045, 180, 0, 8)
             + [(0.63, 0.7), (0.665, 0.58), (0.67, 0.47), (0.645, 0.37), (0.64, 0.27)])
    thumb = [(0.54, 0.33), (0.565, 0.33), (0.565, 0.55), (0.54, 0.575)]
    return mk("poi_prayer_room", "Prayer room", kw("Andachtsraum", "Prayer room", "Sala de oración", "Sala di preghiera", "Salle de prière"),
              kw("ein Raum für Gebet und Stille", "a room for prayer and quiet", "una sala para la oración y el recogimiento",
                 "una sala per la preghiera e il raccoglimento", "une salle pour la prière et le recueillement"),
              kw("Andachtsraum, Gebet, Gebetsraum, Raum der Stille, Kapelle", "prayer room, prayer, multi-faith room, quiet room, chapel",
                 "sala de oración, oración, capilla, sala multiconfesional", "sala di preghiera, preghiera, cappella, sala multiconfessionale",
                 "salle de prière, prière, chapelle, salle multiconfessionnelle"),
              "Andachtsraum (SH-189; Visio: „Gebet“): zwei zum Gebet zusammengelegte Hände (je eine Fläche mit runden\n"
              "Fingerspitzen, der Daumen durch einen Schlitz, die Fuge in der Mitte), darunter die Ärmel, um 15° geneigt; ohne\n"
              "religiöses Zeichen.",
              xf([poly(right, [thumb], "rechte Hand, der Daumen durch einen Schlitz (Loch)"),
                  poly([(1 - x, y) for x, y in right], [[(1 - x, y) for x, y in thumb]], "linke Hand"),
                  rect(0.515, 0.15, 0.67, 0.245, com="Ärmel"), rect(0.33, 0.15, 0.485, 0.245)], rot=-15, dx=0.02))


def repair():
    return mk("poi_repair", "Repair", kw("Reparatur", "Repair", "Reparación", "Riparazione", "Réparation"),
              kw("ein Reparaturdienst", "a repair service", "un servicio de reparación", "un servizio di riparazione", "un service de réparation"),
              kw("Reparatur, Reparaturdienst, Service, Schraubenschlüssel", "repair, repair service, maintenance, spanner, wrench",
                 "reparación, servicio técnico, llave", "riparazione, assistenza, chiave inglese", "réparation, dépannage, clé"),
              "Reparatur (SH-189): Gabelschlüssel schräg, Maul oben rechts, Ringende mit Sechskant (Loch) unten links, eine Fläche.",
              xf(spanner(), rot=45))


def workshop():
    sp = xf(spanner(xl=-0.27, xr=0.25, R=0.11, Rl=0.075, hw=0.035, jaw=0.045, hexa=0.038), rot=45)
    hammer = [(-0.36, -0.035), (0.17, -0.035), (0.17, 0.035), (-0.36, 0.035)]
    head = [(0.2, -0.16), (0.32, -0.16), (0.32, 0.07), (0.28, 0.15), (0.2, 0.15)]
    hm = xf([poly([(x + 0.5, y + 0.5) for x, y in hammer], com="Hammer: Stiel"), poly([(x + 0.5, y + 0.5) for x, y in head], com="Kopf")], rot=135)
    return mk("poi_workshop", "Workshop", kw("Werkstatt", "Workshop", "Taller", "Officina", "Atelier"),
              kw("eine Werkstatt", "a workshop", "un taller", "un'officina", "un atelier"),
              kw("Werkstatt, Werkzeug, Hammer, Schraubenschlüssel, Handwerk", "workshop, tools, hammer, spanner, maintenance",
                 "taller, herramientas, martillo, llave", "officina, attrezzi, martello, chiave", "atelier, outils, marteau, clé"),
              "Werkstatt (SH-189): Hammer und Gabelschlüssel gekreuzt; der Schlüssel ist um den Hammerstiel mit Fuge ausgespart.",
              cut(sp, (0.5, 0.5), 135, 0.035 + GAP) + hm)


def hairdresser():
    a0, a1 = (0.35, 0.32), (0.67, 0.86)
    L = math.dist(a0, a1)
    ux, uy = (a1[0] - a0[0]) / L, (a1[1] - a0[1]) / L
    nx, ny = -uy, ux
    prof = [(0.06, 0.022), (0.45, 0.05), (0.6, 0.04), (1.0, 0.0)]
    left = [(a0[0] + ux * L * t + nx * w, a0[1] + uy * L * t + ny * w) for t, w in prof]
    right = [(a0[0] + ux * L * t - nx * w, a0[1] + uy * L * t - ny * w) for t, w in reversed(prof[:-1])]
    blade_a = [poly(left + right, com="Klinge")] + ring(a0[0] - 0.02, a0[1] - 0.075, 0.045, 0.085, "Griffring")
    blade_b = xf(blade_a, flip=True)
    for it in blade_b:
        it["com"] = None
    return mk("poi_hairdresser", "Hairdresser", kw("Friseur", "Hairdresser", "Peluquería", "Parrucchiere", "Coiffeur"),
              kw("ein Friseursalon", "a hairdressing salon", "una peluquería", "un salone di parrucchiere", "un salon de coiffure"),
              kw("Friseur, Friseursalon, Salon, Haare, Schere", "hairdresser, hair salon, salon, barber, scissors", "peluquería, peluquero, salón, tijeras",
                 "parrucchiere, barbiere, salone, forbici", "coiffeur, salon de coiffure, salon, ciseaux"),
              "Friseur (SH-189; Visio: „Salon“): geöffnete Schere, zwei Klingen mit Griffringen; die eine Klinge ist um die\n"
              "andere mit Fuge ausgespart.",
              blade_a + cut(blade_b, a0, math.degrees(math.atan2(uy, ux)), 0.05 + GAP * 0.8))


def wifi():
    cx, cy = 0.5, 0.22
    arcs = [sector(cx, cy, r0, r0 + 0.075, 42, 138, 12, "Wellen" if i == 0 else None) for i, r0 in enumerate((0.15, 0.285, 0.42))]
    return mk("poi_wifi", "Wi-Fi", kw("WLAN", "Wi-Fi", "Wifi", "Wi-Fi", "Wi-Fi"),
              kw("drahtloser Internetzugang", "wireless internet access", "acceso inalámbrico a internet", "accesso wireless a internet",
                 "accès internet sans fil"),
              kw("WLAN, Wi-Fi, Internet, Funknetz, Hotspot", "Wi-Fi, WLAN, wireless, internet, hotspot", "wifi, inalámbrico, internet, hotspot",
                 "Wi-Fi, wireless, internet, hotspot", "Wi-Fi, sans fil, internet, hotspot"),
              "WLAN (SH-189): Punkt und drei Kreisbogen-Wellen darüber (je 96°), je mit Fuge.",
              [disc(cx, cy, 0.07, "Punkt")] + arcs)


def waste_bin():
    return mk("poi_waste_bin", "Waste bin", kw("Papierkorb", "Waste bin", "Papelera", "Cestino", "Poubelle"),
              kw("ein Abfallbehälter", "a waste bin", "una papelera", "un cestino dei rifiuti", "une poubelle"),
              kw("Papierkorb, Mülleimer, Abfall, Müll", "waste bin, litter bin, rubbish, trash", "papelera, basura, residuos",
                 "cestino, rifiuti, spazzatura", "poubelle, corbeille, déchets"),
              "Papierkorb (SH-189): Piktogramm „Mülleimer“ aus SH-274 (make_signs.waste_bin) auf der Pin-Kachel.", SG.waste_bin())


def drinking_water():
    tap = [(0.15, 0.86), (0.21, 0.86), (0.21, 0.78), (0.58, 0.78), (0.64, 0.72), (0.64, 0.62), (0.56, 0.62), (0.56, 0.7), (0.21, 0.7),
           (0.21, 0.62), (0.15, 0.62)]
    glass = tumbler(0.42, 0.78, 0.42, 0.15, 0.03, 0.3)
    return mk("poi_drinking_water", "Drinking water", kw("Trinkwasser", "Drinking water", "Agua potable", "Acqua potabile", "Eau potable"),
              kw("eine Trinkwasserstelle", "a drinking water point", "un punto de agua potable", "un punto di acqua potabile",
                 "un point d'eau potable"),
              kw("Trinkwasser, Trinkbrunnen, Wasserspender, Wasserhahn, Wasser", "drinking water, drinking fountain, water dispenser, tap, water",
                 "agua potable, fuente, grifo, agua", "acqua potabile, fontanella, rubinetto, acqua", "eau potable, fontaine, robinet, eau"),
              "Trinkwasser (SH-189): Wasserhahn an der Wand (eine Fläche), Griff darüber, ein Tropfen und ein Glas mit Wasser\n"
              "(oben nur der Rand) darunter, je mit Fuge.",
              [poly(tap, com="Wasserhahn"), rect(0.33, 0.81, 0.47, 0.86, com="Griff"), drop(0.6, 0.5, 0.04, "Tropfen"),
               poly(glass, com="Glas mit Wasser")])


def baby_changing():
    torso = [(0.365, 0.45), (0.56, 0.47), (0.56, 0.57), (0.365, 0.6)]
    legs = stroke([(0.595, 0.52), (0.68, 0.67), (0.78, 0.565)], 0.055, "Beine angezogen")
    arm = stroke([(0.43, 0.635), (0.49, 0.75)], 0.045, "Arm erhoben")
    return mk("poi_baby_changing", "Baby changing", kw("Wickelraum", "Baby changing", "Cambiador de bebés", "Fasciatoio", "Table à langer"),
              kw("ein Raum oder Tisch zum Wickeln von Babys", "a room or table for changing babies", "una sala o mesa para cambiar a los bebés",
                 "una stanza o un fasciatoio per cambiare i neonati", "une salle ou une table pour changer les bébés"),
              kw("Wickelraum, Wickeltisch, Säuglingspflege, Baby, Kinder", "baby changing, changing table, baby care, nursery, baby",
                 "cambiador, bebé, cuidado infantil", "fasciatoio, neonato, cura del bambino", "table à langer, bébé, soins du nourrisson"),
              "Wickelraum (SH-189; Visio: „Säuglingspflege“): Wickeltisch (Platte, zwei Beine), darauf ein liegendes Baby mit\n"
              "großem Kopf, Rumpf, angezogenen Beinen und einem erhobenen Arm, je mit Fuge.",
              [rect(0.15, 0.36, 0.85, 0.42, com="Tischplatte"), rect(0.19, 0.15, 0.25, 0.33, com="Tischbeine"), rect(0.75, 0.15, 0.81, 0.33),
               disc(0.255, 0.53, 0.08, "Kopf"), poly(torso, com="Rumpf"), legs, arm])


def gym():
    return mk("poi_gym", "Gym", kw("Turnhalle", "Gym", "Gimnasio", "Palestra", "Salle de sport"),
              kw("Turnhalle oder Fitnessraum", "a gym or fitness room", "un gimnasio o sala de fitness", "una palestra o sala fitness",
                 "une salle de sport ou de fitness"),
              kw("Turnhalle, Fitnessraum, Fitness, Sport, Hantel", "gym, fitness room, fitness, sports, dumbbell", "gimnasio, fitness, deporte, mancuerna",
                 "palestra, fitness, sport, manubrio", "salle de sport, fitness, sport, haltère"),
              "Turnhalle (SH-189): Hantel, die Stange und je zwei Scheiben auf beiden Seiten, je mit Fuge.  Deutung: Turnhalle\n"
              "oder Fitnessraum (Visio: „Turnhalle“, Gym), die Hantel steht für den Sport.",
              [rect(0.355, 0.465, 0.645, 0.535, com="Stange"), rect(0.255, 0.27, 0.33, 0.73, com="Scheiben"), rect(0.67, 0.27, 0.745, 0.73),
               rect(0.175, 0.35, 0.23, 0.65), rect(0.77, 0.35, 0.825, 0.65)])


def yoga():
    torso = [(0.42, 0.66), (0.58, 0.66), (0.56, 0.39), (0.44, 0.39)]
    arm = stroke([(0.383, 0.645), (0.3, 0.49), (0.205, 0.41)], 0.045)["pts"]
    legs = [(0.14, 0.28), (0.22, 0.22), (0.5, 0.19), (0.78, 0.22), (0.86, 0.28), (0.78, 0.33), (0.58, 0.36), (0.5, 0.33), (0.42, 0.36),
            (0.22, 0.33)]
    return mk("poi_yoga", "Yoga", kw("Yoga", "Yoga", "Yoga", "Yoga", "Yoga"),
              kw("ein Raum für Yoga und Entspannung", "a room for yoga and relaxation", "una sala de yoga y relajación",
                 "una sala per yoga e rilassamento", "une salle de yoga et de détente"),
              kw("Yoga, Meditation, Entspannung, Gymnastik", "yoga, meditation, relaxation, exercise", "yoga, meditación, relajación",
                 "yoga, meditazione, rilassamento", "yoga, méditation, détente"),
              "Yoga (SH-189): Figur im Schneidersitz (Kopf, Rumpf, verschränkte Beine), die Arme zu den Knien, je mit Fuge.",
              [disc(0.5, 0.77, 0.075, "Kopf"), poly(torso, com="Rumpf"), poly(arm, com="Arme"), poly([(1 - x, y) for x, y in arm]),
               poly(legs, com="Beine")])


def swimming_pool():
    arm = [(0.4, 0.5), (0.62, 0.5), (0.8, 0.68), (0.75, 0.72), (0.6, 0.57), (0.4, 0.57)]
    return mk("poi_swimming_pool", "Swimming pool", kw("Schwimmbad", "Swimming pool", "Piscina", "Piscina", "Piscine"),
              kw("ein Schwimmbad", "a swimming pool", "una piscina", "una piscina", "une piscine"),
              kw("Schwimmbad, Pool, Schwimmen, Hallenbad, Freibad", "swimming pool, pool, swimming, baths", "piscina, natación, nadar",
                 "piscina, nuoto, nuotare", "piscine, natation, nager"),
              "Schwimmbad (SH-189; Visio: „Pool“): Schwimmer (Kopf, Schultern mit erhobenem Arm) über zwei Wellen, je mit Fuge.",
              [disc(0.3, 0.56, 0.075, "Kopf"), poly(arm, com="Schultern und Arm"), zigzag(0.15, 0.85, 0.4, 0.04, 0.05, 5, "Wellen"),
               zigzag(0.15, 0.85, 0.24, 0.04, 0.05, 5)])


def table_football():
    # the rod goes through the figures' shoulders: head above it, body and foot below, each with a joint
    out = [rect(0.15, 0.64, 0.78, 0.685, com="Stange"), rect(0.81, 0.615, 0.86, 0.71, com="Griff")]
    for i, x in enumerate((0.27, 0.46, 0.65)):
        body = [(x - 0.05, 0.61), (x + 0.05, 0.61), (x + 0.05, 0.43), (x + 0.03, 0.43), (x + 0.03, 0.3), (x - 0.03, 0.3), (x - 0.03, 0.43),
                (x - 0.05, 0.43)]
        out += [disc(x, 0.755, 0.045, "Figuren: Kopf" if i == 0 else None), poly(body, com="Körper und Fuß" if i == 0 else None)]
    out.append(disc(0.56, 0.21, 0.05, "Ball"))
    return mk("poi_table_football", "Table football", kw("Tischfußball", "Table football", "Futbolín", "Calcio balilla", "Baby-foot"),
              kw("ein Tischfußball (Kicker)", "a table football game", "un futbolín", "un calcio balilla", "un baby-foot"),
              kw("Tischfußball, Kicker, Tischkicker, Spiel", "table football, foosball, table soccer, game", "futbolín, juego",
                 "calcio balilla, biliardino, gioco", "baby-foot, football de table, jeu"),
              "Tischfußball (SH-189): drei Figuren an einer Stange mit Griff (die Stange durch die Schultern: Kopf darüber, Körper\n"
              "und Fuß darunter, je mit Fuge), darunter der Ball.", out)


def table_tennis():
    c, r = (0.45, 0.58), 0.22
    a = -115
    hand = band((c[0] + (r + GAP + 0.07) * math.cos(math.radians(a)), c[1] + (r + GAP + 0.07) * math.sin(math.radians(a))), a, 0.07, 0.055)
    return mk("poi_table_tennis", "Table tennis", kw("Tischtennis", "Table tennis", "Tenis de mesa", "Tennistavolo", "Tennis de table"),
              kw("eine Tischtennisplatte", "a table tennis table", "una mesa de tenis de mesa", "un tavolo da ping-pong", "une table de ping-pong"),
              kw("Tischtennis, Pingpong, Schläger, Ball", "table tennis, ping-pong, bat, ball", "tenis de mesa, ping-pong, pala, pelota",
                 "tennistavolo, ping-pong, racchetta, pallina", "tennis de table, ping-pong, raquette, balle"),
              "Tischtennis (SH-189): Schläger (runde Fläche, kurzer breiter Griff schräg darunter mit Fuge) und Ball.",
              [disc(*c, r, "Schlägerblatt"), poly(hand, com="Griff"), disc(0.78, 0.8, 0.06, "Ball")])


def video_games():
    body = [(0.15, 0.32), (0.2, 0.24), (0.31, 0.24), (0.39, 0.36), (0.61, 0.36), (0.69, 0.24), (0.8, 0.24), (0.85, 0.32), (0.85, 0.6),
            (0.78, 0.68), (0.22, 0.68), (0.15, 0.6)]
    cx, cy, a, b = 0.3, 0.5, 0.03, 0.085
    cross = [(cx - a, cy + b), (cx + a, cy + b), (cx + a, cy + a), (cx + b, cy + a), (cx + b, cy - a), (cx + a, cy - a), (cx + a, cy - b),
             (cx - a, cy - b), (cx - a, cy - a), (cx - b, cy - a), (cx - b, cy + a), (cx - a, cy + a)]
    return mk("poi_video_games", "Video games", kw("Videospiele", "Video games", "Videojuegos", "Videogiochi", "Jeux vidéo"),
              kw("ein Raum mit Videospielen", "a video games area", "una zona de videojuegos", "un'area videogiochi", "un espace de jeux vidéo"),
              kw("Videospiele, Spielkonsole, Gamepad, Spiele", "video games, games console, gamepad, gaming, arcade",
                 "videojuegos, consola, mando, juegos", "videogiochi, console, joypad, giochi", "jeux vidéo, console, manette, jeux"),
              "Videospiele (SH-189): Gamepad mit Griffen, das Steuerkreuz und zwei Knöpfe als Löcher.",
              [poly(body, [cross], "Gamepad mit Steuerkreuz (Loch)"), disc(0.64, 0.46, 0.04, "Knöpfe (Löcher)"), disc(0.73, 0.55, 0.04)])


def conference_room():
    out = []
    for i, x in enumerate((0.27, 0.5, 0.73)):
        out += bust(x, 0.42, 0.6, "Personen" if i == 0 else "Person")
    return mk("poi_conference_room", "Conference room",
              kw("Konferenzraum", "Conference room", "Sala de conferencias", "Sala conferenze", "Salle de conférence"),
              kw("ein Konferenz- oder Besprechungsraum", "a conference or meeting room", "una sala de conferencias o reuniones",
                 "una sala conferenze o riunioni", "une salle de conférence ou de réunion"),
              kw("Konferenzraum, Besprechungsraum, Sitzung, Meeting, Tagung", "conference room, meeting room, boardroom, meeting",
                 "sala de conferencias, sala de reuniones, reunión", "sala conferenze, sala riunioni, riunione",
                 "salle de conférence, salle de réunion, réunion"),
              "Konferenzraum (SH-189): drei Personen (Kopf und Schultern) hinter einem Tisch (Platte in Schrägsicht, Vorderseite),\n"
              "je mit Fuge.", out + [poly([(0.15, 0.3), (0.85, 0.3), (0.8, 0.39), (0.2, 0.39)], com="Tischplatte"),
                                    rect(0.2, 0.15, 0.8, 0.27, com="Tisch vorn")])


def video_conference():
    out = [poly(box(0.15, 0.3, 0.85, 0.84), [box(0.2, 0.35, 0.8, 0.79)], "Bildschirm (Rahmen)"),
           poly([(0.46, 0.27), (0.54, 0.27), (0.54, 0.2), (0.66, 0.2), (0.66, 0.15), (0.34, 0.15), (0.34, 0.2), (0.46, 0.2)], com="Fuß")]
    out += bust(0.365, 0.38, 0.62, "Personen im Bild") + bust(0.635, 0.38, 0.62)
    return mk("poi_video_conference", "Video conference",
              kw("Videokonferenz", "Video conference", "Videoconferencia", "Videoconferenza", "Visioconférence"),
              kw("ein Raum für Video- und Telefonkonferenzen", "a room for video and telephone conferences",
                 "una sala para videoconferencias y teleconferencias", "una sala per videoconferenze e teleconferenze",
                 "une salle pour visioconférences et téléconférences"),
              kw("Videokonferenz, Telekonferenz, Videoanruf, Bildschirm", "video conference, teleconference, video call, screen",
                 "videoconferencia, teleconferencia, videollamada", "videoconferenza, teleconferenza, videochiamata",
                 "visioconférence, téléconférence, appel vidéo"),
              "Videokonferenz (SH-189; Visio: „Telekonferenz“): Bildschirm (Rahmen) auf einem Fuß, darin zwei Personen (Kopf und\n"
              "Schultern), je mit Fuge.", out)


def copier():
    return mk("poi_copier", "Copier", kw("Kopierer", "Copier", "Fotocopiadora", "Fotocopiatrice", "Photocopieur"),
              kw("ein Kopierer", "a photocopier", "una fotocopiadora", "una fotocopiatrice", "un photocopieur"),
              kw("Kopierer, Fotokopierer, Kopien, Kopierraum", "copier, photocopier, copies, copy room", "fotocopiadora, copias, fotocopias",
                 "fotocopiatrice, copie, fotocopie", "photocopieur, copieur, photocopies"),
              "Kopierer (SH-189): Standgerät, unten zwei Papierfächer (Griffe als Löcher), darüber die Glasplatte mit\n"
              "Bedienfeld und der Deckel, links das Ausgabefach mit einem Blatt (zwei Zeilen als Löcher), je mit Fuge.",
              [rect(0.3, 0.15, 0.82, 0.52, [box(0.48, 0.23, 0.64, 0.27), box(0.48, 0.37, 0.64, 0.41)], "Unterbau mit zwei Papierfächern"),
               rect(0.3, 0.55, 0.82, 0.68, [box(0.66, 0.6, 0.77, 0.64)], "Glasplatte mit Bedienfeld (Loch)"),
               rect(0.3, 0.71, 0.82, 0.76, com="Deckel"), rect(0.14, 0.4, 0.27, 0.44, com="Ausgabefach"),
               rect(0.15, 0.47, 0.27, 0.66, [box(0.175, 0.58, 0.245, 0.61), box(0.175, 0.52, 0.245, 0.55)], "Blatt mit zwei Zeilen (Löcher)")])


def printer():
    sheet_in = rect(0.3, 0.64, 0.7, 0.85, com="Papier hinten")
    body = rect(0.15, 0.33, 0.85, 0.61, [box(0.25, 0.4, 0.75, 0.44), box(0.72, 0.51, 0.78, 0.55)], "Drucker mit Schlitz und Leuchte (Löcher)")
    out = rect(0.3, 0.15, 0.7, 0.3, [box(0.36, 0.21, 0.64, 0.24)], "Ausdruck mit Zeile (Loch)")
    return mk("poi_printer", "Printer", kw("Drucker", "Printer", "Impresora", "Stampante", "Imprimante"),
              kw("ein Drucker", "a printer", "una impresora", "una stampante", "une imprimante"),
              kw("Drucker, Drucken, Ausdruck, Druckerraum", "printer, printing, print-out", "impresora, imprimir, impresión",
                 "stampante, stampa, stampare", "imprimante, impression, imprimer"),
              "Drucker (SH-189): Tischdrucker mit Schlitz und Leuchte (Löcher), oben das Papier, unten der Ausdruck mit einer\n"
              "Zeile (Loch), je mit Fuge.", [sheet_in, body, out])


def projector():
    return mk("poi_projector", "Projector", kw("Projektor", "Projector", "Proyector", "Proiettore", "Projecteur"),
              kw("ein Projektor (Beamer)", "a projector", "un proyector", "un proiettore", "un projecteur (vidéoprojecteur)"),
              kw("Projektor, Beamer, Präsentation, Leinwand", "projector, beamer, presentation, screen", "proyector, presentación, pantalla",
                 "proiettore, videoproiettore, presentazione, schermo", "projecteur, vidéoprojecteur, présentation, écran"),
              "Projektor (SH-189): Gerät mit Objektiv (Ring als Loch um eine Scheibe) und zwei Füßen, rechts der Lichtkegel als\n"
              "Trapez, je mit Fuge.",
              [rect(0.15, 0.32, 0.56, 0.56, com="Gehäuse"), disc(0.44, 0.44, 0.08, "Objektiv (Ring als Loch)"), disc(0.44, 0.44, 0.045),
               rect(0.19, 0.25, 0.25, 0.29, com="Füße"), rect(0.46, 0.25, 0.52, 0.29),
               poly([(0.59, 0.4), (0.85, 0.24), (0.85, 0.64), (0.59, 0.48)], com="Lichtkegel")])


def library():
    def book(x0, x1, h, com=None):
        return rect(x0, 0.24, x1, h, [box(x0 + 0.02, h - 0.1, x1 - 0.02, h - 0.07)], com)
    # the last book leans to the left, turned about its lower left corner, a joint from its neighbour
    lean = xf([book(0.755, 0.845, 0.64)], rot=15, c=(0.755, 0.24))
    return mk("poi_library", "Library", kw("Bibliothek", "Library", "Biblioteca", "Biblioteca", "Bibliothèque"),
              kw("eine Bibliothek", "a library", "una biblioteca", "una biblioteca", "une bibliothèque"),
              kw("Bibliothek, Bücherei, Bücher, Lesesaal", "library, books, reading room", "biblioteca, libros, sala de lectura",
                 "biblioteca, libri, sala di lettura", "bibliothèque, livres, salle de lecture"),
              "Bibliothek (SH-189): vier stehende Bücher verschiedener Höhe und ein schräg angelehntes auf einem Brett, die Bänder\n"
              "als Löcher, je mit Fuge.",
              [rect(0.15, 0.15, 0.85, 0.21, com="Brett"), book(0.16, 0.25, 0.72, "Bücher"), book(0.28, 0.39, 0.82), book(0.42, 0.5, 0.66),
               book(0.53, 0.62, 0.77)] + lean)


SYMBOLS = [
    exit_pin(), no_smoking(), smoking_area(), fire_alarm(), sprinkler_shutoff(), water_shutoff(), main_switch(), generator(), no_entry(),
    no_exit(), stairs(), lift(), air_transport(), baggage(), baggage_trolley(), bus(), metro(), taxi(), rail_transport(), heliport(),
    water_transport(), tunnel(), car_rental(), rental_car(), no_parking(), traffic_lights(), ticket_sales(), hotel_information(), hotel(),
    room_service(), cocktail(), beer(), wine(), fruit_juice(), bar(), live_music(), casino(), atm(), currency_exchange(), customs(),
    immigration(), prayer_room(), repair(), workshop(), hairdresser(), wifi(), waste_bin(), drinking_water(), baby_changing(), gym(), yoga(),
    swimming_pool(), table_football(), table_tennis(), video_games(), conference_room(), video_conference(), copier(), printer(), projector(),
    library(),
]

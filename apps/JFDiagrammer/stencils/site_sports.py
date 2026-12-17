# site_sports.py -- (JD47) the masters of "Sport- und Freizeitanlagen" (stencils/site_sports, SH-209) for make_site.py.
# Not a generator itself.
#
# Pools and play equipment in real size on master pages of 1:100, pitches and courts on 1:200 (LARGE: a
# site plan of 1:1600 still takes them in real size).  Pitches carry their lines after the rules of their
# federations (ITF, IFAB, FIBA, BWF, FIVB, FIH, NFL, MLB, MCC/ICC, World Athletics, IHF) in white (the
# design's light colour) in real width (LineWeight = width / User.S), thinner only when the shape is drawn
# smaller than its real size (the overview) and at least LINE_MIN on paper, on a surface tinted without an
# outline.  Water is variant colour 1 (WATER), courts brick or ochre, grass olive, play equipment wood
# (ochre), stands and metal slate.
#
# Grounds of several surfaces (baseball, cricket, stadium, indoor arena) are groups: a part per colour
# (Part), the lines a part of their own, the group selected as a whole (SelectMode 0).  Fixed sizes on
# pools whose size one chooses (rim, ladder, lane marks) shrink with User.K only on very small pools (the
# overview), so that nothing leaves the box.

import math
import re

from site_common import (Real, T, n, rect, moveto, lineto, earcto, ellipse, MID_FILL, LARGE, WATER, BRICK, WOOD, PLANT,
                         STONE, LIGHT)
from site_common import poly as fpoly

LANGS5 = ("de", "en", "es", "it", "fr")
YD = 914.4
FT = 304.8
INCH = 25.4

SPORT_KW = T("Sport, Freizeit, Sportanlage, Spielplatz, Lageplan", "sports, recreation, sports ground, playground, site plan",
             "deporte, ocio, instalación deportiva, parque infantil", "sport, tempo libero, impianto sportivo, parco giochi",
             "sport, loisirs, équipement sportif, aire de jeux")
FIELD_KW = T("Sport, Sportplatz, Spielfeld, Lageplan", "sports, sports ground, playing field, site plan",
             "deporte, campo deportivo, terreno de juego", "sport, campo sportivo, terreno di gioco", "sport, terrain de sport, aire de jeu")
POOL_KW = T("Schwimmbecken, Schwimmbad, Wasser, Lageplan", "swimming pool, pool, water, site plan", "piscina, agua, plano de situación",
            "piscina, acqua, planimetria", "piscine, bassin, eau, plan de masse")


def words(de, en, es, it, fr):
    return {l: w + ", " + SPORT_KW[l] for l, w in zip(LANGS5, (de, en, es, it, fr))}


def de_m(v):
    """v mm in metres as the German comments write them (decimal comma)"""
    return n(v / 1000).replace(".", ",")


def kw(base, de, en, es, it, fr):
    return {l: w + ", " + base[l] for l, w in zip(LANGS5, (de, en, es, it, fr))}


# ------------------------------------------------------------------------------- lines in real width

LINE_MIN = "0.35 pt"   # the thinnest line on paper: pitches on very small scales and in the overview
CASE = "0.7 pt"        # the coloured edge of a marking on its own (lane, three-point line): 0.35 pt each side


def line_weight(m, real):
    """a line of real width `real` mm: real size on the page (/User.S), thinner when the shape is drawn smaller than
    its nominal size (the overview shrinks it), at least LINE_MIN"""
    k = f"MIN(1,MIN(Width/({n(m.w)} mm),Height/({n(m.h)} mm)))"
    ku = f"MIN(1,MIN(Width/({n(m.w / INCH)} in),Height/({n(m.h / INCH)} in)))"
    return (f"MAX({n(real)} mm*{k}/User.S,{LINE_MIN})", f"MAX({n(real / INCH)} in*{ku}/User.S,{LINE_MIN})")


def lines_cells(m, real=50):
    m.cells(LineColor=LIGHT, LineWeight=line_weight(m, real), LineCap="1", LinePattern="1")


# ------------------------------------------------------------------------------- geometry in local frames

def _t(base, terms):
    """the formula base plus k * f for each (f, k) of terms (a formula name f)"""
    acc = {}
    for f, k in terms:
        acc[f] = acc.get(f, 0.0) + k
    s = base
    for f, k in acc.items():
        if abs(k) < 1e-9:
            continue
        t = f if abs(abs(k) - 1) < 1e-9 else f"{f}*{n(abs(k))}"
        if s == "0":
            s = t if k > 0 else f"-{t}"
        else:
            s = f"{s}{'+' if k > 0 else '-'}{t}"
    return s


def short(a0, a1):
    """a1 moved by whole turns so that the arc from a0 is the shorter one (degrees)"""
    while a1 - a0 > 180:
        a1 -= 360
    while a1 - a0 < -180:
        a1 += 360
    return a1


class Frame:
    """local coordinates (u, v) on a master's nominal box: x = ox + a*u*unit, y = oy + b*v*unit mm (a, b = +-1
    mirror an end of a field; unit 1 mm, FT, YD); offsets d as terms (formula, du, dv) in local directions"""

    def __init__(self, m, ox=0.0, oy=0.0, a=1, b=1, unit=1.0):
        self.m, self.ox, self.oy, self.a, self.b, self.k = m, ox, oy, a, b, unit
        self.rows = []

    def xy(self, u, v, d=()):
        x = self.ox + self.a * u * self.k
        y = self.oy + self.b * v * self.k
        return (_t(self.m.X(x), [(f, self.a * du) for f, du, dv in d]), _t(self.m.Y(y), [(f, self.b * dv) for f, du, dv in d]))

    def on(self, cu, cv, r, ang, rd=(), d=()):
        """the point at angle ang (deg) on the circle around (cu, cv), radius r plus k * f for (f, k) of rd"""
        c, s = math.cos(math.radians(ang)), math.sin(math.radians(ang))
        return self.xy(cu + r * c, cv + r * s, list(d) + [(f, k * c, k * s) for f, k in rd])

    def M(self, u, v, d=()):
        self.rows.append(moveto(*self.xy(u, v, d)))
        return self

    def L(self, u, v, d=()):
        self.rows.append(lineto(*self.xy(u, v, d)))
        return self

    def Mon(self, cu, cv, r, ang, rd=(), d=()):
        self.rows.append(moveto(*self.on(cu, cv, r, ang, rd, d)))
        return self

    def Lon(self, cu, cv, r, ang, rd=(), d=()):
        self.rows.append(lineto(*self.on(cu, cv, r, ang, rd, d)))
        return self

    def ratio(self):
        return f"Width/Height*{n(self.m.h / self.m.w)}"

    def A(self, cu, cv, r, a0, a1, rd=(), step=90.0):
        """arcs from the current point (at angle a0) to angle a1 around (cu, cv), elliptical arcs through their
        middle (exact when the shape is stretched)"""
        k = max(1, math.ceil(abs(a1 - a0) / step - 1e-9))
        for i in range(k):
            b1 = a0 + (a1 - a0) * (i + 1) / k
            bm = a0 + (a1 - a0) * (i + 0.5) / k
            self.rows.append(earcto(*self.on(cu, cv, r, b1, rd), *self.on(cu, cv, r, bm, rd), "0 deg", self.ratio()))
        return self

    def poly(self, pts, close=True):
        self.M(*pts[0])
        for p in pts[1:]:
            self.L(*p)
        if close:
            self.L(*pts[0])
        return self

    def seg(self, u0, v0, u1, v1):
        return self.M(u0, v0).L(u1, v1)

    def circle(self, cu, cv, r, rd=()):
        cx, cy = self.xy(cu, cv)
        rx = _t(f"Width*{n(r * self.k / self.m.w)}", rd)
        ry = _t(f"Height*{n(r * self.k / self.m.h)}", rd)
        self.rows.append(ellipse(cx, cy, rx, ry))
        return self

    def take(self):
        r, self.rows = self.rows, []
        return r


# ------------------------------------------------------------------------------- groups of several colours

class Part(Real):
    """a part of a group master (one colour each): draws on the group's nominal box, its size the group's"""

    def __init__(self, g, color=None, fill=None):
        super().__init__(g.file, g.name_u, g.names, g.prompts, None, "", g.w, g.h, scale=g.scale, color=color)
        if fill:
            self.cells(QuickStyleFillMatrix=fill)

    def part_text(self):
        out = "\n[Shape]\n"
        for name, value, us in self.shape:
            if name in ("Width", "Height"):
                continue
            out += f"{name} = {value}\n"
            if us is not None:
                out += f"{name}.us = {us}\n"
        for sec in self.sections:
            out += "\n" + sec
        # the joint and the paper scale are the group's
        return re.sub(r"(?<![!\w.])User\.", "Sheet.1!User.", out)


def group(file, name_u, names, prompts, keywords, comment, w, h, scale=LARGE):
    g = Real(file, name_u, names, prompts, keywords, comment, w, h, scale=scale, paper=True)
    g.cells(SelectMode="0")
    return g


def add(g, name, p):
    g.part(name, p.part_text())


def cased(g, color, real, rows, comment):
    """a marking on its own: white lines of real width with a thin edge in the variant colour below them, visible
    on white paper and on a court alike"""
    edge = Part(g, color)
    lw = line_weight(g, real)
    edge.cells(LineWeight=(f"{lw[0]}+{CASE}", f"{lw[1]}+{CASE}"), LineCap="1", LinePattern="1")
    edge.geom(rows, nofill=True, comment=f"{comment}: Rand in der Variantenfarbe")
    add(g, "Edge", edge)
    white = Part(g)
    lines_cells(white, real)
    white.geom(rows, nofill=True, comment=f"{comment} (weiß)")
    add(g, "Lines", white)


# ------------------------------------------------------------------------------- pools

def pool_user(m, rim, ref):
    """User.K (1, smaller only on pools smaller than ref mm: the overview) and the rim User.E"""
    m.user_rows += [("K", f"MIN(1,MIN(Width,Height)/({n(ref)} mm))", f"MIN(1,MIN(Width,Height)/({n(ref / INCH)} in))",
                     f"feste Maße (Rand, Leiter, Markierungen) unverkleinert ab {n(ref / 1000)} m kleinerer Seite"),
                    ("E", f"{n(rim)} mm*User.K", f"{n(rim / INCH)} in*User.K", "Beckenrand")]


def ladder(m):
    """two stiles of a ladder as holes in the water at the right end (the rectangular pool's)"""
    for y in (0.42, 0.55):
        m.area(rect("Width-User.E-User.J-400 mm*User.K", f"Height*{y}", "Width-User.E-User.J-150 mm*User.K", f"Height*{y}+60 mm*User.K"),
               comment="Leiter (Holme als Löcher)" if y == 0.42 else None)


def rectangular_pool():
    w, h = 10000, 5000
    m = Real("rectangular_pool", "Rectangular pool",
             T("Pool rechteckig", "Rectangular pool", "Piscina rectangular", "Piscina rettangolare", "Piscine rectangulaire"),
             T("Rechteckiges Schwimmbecken mit Beckenrand und Einstiegsleiter; Länge und Breite in den Shape-Daten.",
               "Rectangular swimming pool with coping and ladder; length and width in the shape data.",
               "Piscina rectangular con borde y escalera; longitud y anchura en los datos de forma.",
               "Piscina rettangolare con bordo e scaletta; lunghezza e larghezza nei dati della forma.",
               "Piscine rectangulaire avec margelle et échelle ; longueur et largeur dans les données de forme."),
             words("Pool, Schwimmbecken, Swimmingpool, Becken, Garten, Freibad", "pool, swimming pool, basin, garden, outdoor pool",
                   "piscina, pileta, jardín", "piscina, vasca, giardino", "piscine, bassin, jardin"),
             "Pool rechteckig (SH-209): 10,00 x 5,00 m außen, Beckenrand 30 cm (fest, nicht mitgedehnt; User.K verkleinert ihn nur\n"
             "auf Becken unter 3 m, etwa in der Übersicht) als Ring mit Loch, darin das Wasser mit Fuge, die Leiter als zwei Löcher\n"
             "am rechten Ende.", w, h, size=("Length", "AreaWidth"), color=WATER, cap=0.02)
    pool_user(m, 300, 3000)
    e = "User.E"
    m.area(rect("0", "0", "Width", "Height"), comment="Beckenrand außen")
    m.area(rect(e, e, f"Width-{e}", f"Height-{e}"), comment="Beckenrand innen (Loch)")
    m.area(rect(f"{e}+User.J", f"{e}+User.J", f"Width-{e}-User.J", f"Height-{e}-User.J"), comment="Wasser")
    ladder(m)
    return m


def oval_pool():
    w, h = 8000, 4000
    m = Real("oval_pool", "Oval pool", T("Pool oval", "Oval pool", "Piscina ovalada", "Piscina ovale", "Piscine ovale"),
             T("Ovales Schwimmbecken mit Beckenrand und Einstiegsleiter; Länge und Breite in den Shape-Daten.",
               "Oval swimming pool with coping and ladder; length and width in the shape data.",
               "Piscina ovalada con borde y escalera; longitud y anchura en los datos de forma.",
               "Piscina ovale con bordo e scaletta; lunghezza e larghezza nei dati della forma.",
               "Piscine ovale avec margelle et échelle ; longueur et largeur dans les données de forme."),
             kw(POOL_KW, "Pool oval, Ovalbecken, Garten", "oval pool, garden pool", "piscina ovalada, jardín", "piscina ovale, giardino",
                "piscine ovale, jardin"),
             "Pool oval (SH-209): Ellipse 8,00 x 4,00 m außen, Beckenrand 30 cm wie Pool rechteckig (User.E, fest; User.K nur\n"
             "auf Becken unter 3 m) als Ring mit Loch, darin das Wasser mit Fuge, die Leiter als zwei Löcher am rechten Ende.",
             w, h, size=("Length", "AreaWidth"), color=WATER, cap=0.02)
    pool_user(m, 300, 3000)

    def oval(d):
        return [ellipse("Width*0.5", "Height*0.5", f"Width*0.5{d}", f"Height*0.5{d}")]
    m.area(oval(""), comment="Beckenrand außen")
    m.area(oval("-User.E"), comment="Beckenrand innen (Loch)")
    m.area(oval("-User.E-User.J"), comment="Wasser")
    ladder(m)
    return m


# the kidney: two lobes (circles touching the box) joined by a straight bottom and a concave bite on top
KIDNEY_C1, KIDNEY_R1 = (1900.0, 1900.0), 1900.0
KIDNEY_C2, KIDNEY_R2 = (6500.0, 2500.0), 2500.0
KIDNEY_R3 = 1500.0


def _kidney_bite():
    (x1, y1), (x2, y2) = KIDNEY_C1, KIDNEY_C2
    r1, r2 = KIDNEY_R1 + KIDNEY_R3, KIDNEY_R2 + KIDNEY_R3
    dx, dy = x2 - x1, y2 - y1
    d = math.hypot(dx, dy)
    a = (r1 * r1 - r2 * r2 + d * d) / (2 * d)
    h = math.sqrt(r1 * r1 - a * a)
    xm, ym = x1 + a * dx / d, y1 + a * dy / d
    return max([(xm - h * dy / d, ym + h * dx / d), (xm + h * dy / d, ym - h * dx / d)], key=lambda p: p[1])


def kidney_pool():
    w, h = 9000, 5000
    m = Real("kidney_pool", "Kidney pool", T("Pool Nierenform", "Kidney pool", "Piscina en forma de riñón", "Piscina a fagiolo",
                                             "Piscine haricot"),
             T("Schwimmbecken in Nierenform mit Beckenrand und Einstiegsleiter; Länge und Breite in den Shape-Daten.",
               "Kidney-shaped swimming pool with coping and ladder; length and width in the shape data.",
               "Piscina en forma de riñón con borde y escalera; longitud y anchura en los datos de forma.",
               "Piscina a fagiolo con bordo e scaletta; lunghezza e larghezza nei dati della forma.",
               "Piscine en forme de haricot avec margelle et échelle ; longueur et largeur dans les données de forme."),
             kw(POOL_KW, "Nierenpool, Nierenbecken, Freiform, Garten", "kidney pool, freeform pool, garden pool", "piscina riñón, forma libre",
                "piscina a fagiolo, forma libera", "piscine haricot, forme libre"),
             "Pool Nierenform (SH-209): 9,00 x 5,00 m außen; zwei Rundungen (Kreise r 1,90 m links und 2,50 m rechts, sie\n"
             "berühren den Kasten), unten gerade verbunden, oben eine Einbuchtung (Kreis r 1,50 m, der beide berührt); Bögen als\n"
             "Ellipsenbögen durch ihre Mitte (stimmen beim Dehnen).  Beckenrand 30 cm wie Pool rechteckig (User.E) als Ring mit\n"
             "Loch, darin das Wasser mit Fuge, die Leiter als zwei Löcher am rechten Ende.",
             w, h, size=("Length", "AreaWidth"), color=WATER, cap=0.02)
    pool_user(m, 300, 3000)
    c3 = _kidney_bite()
    (x1, y1), (x2, y2) = KIDNEY_C1, KIDNEY_C2
    th1 = math.degrees(math.atan2(c3[1] - y1, c3[0] - x1))
    th2 = math.degrees(math.atan2(c3[1] - y2, c3[0] - x2))
    ph1 = math.degrees(math.atan2(y1 - c3[1], x1 - c3[0]))
    ph2 = th2 - 180.0

    def outline(offs):
        f = Frame(m)
        cv = [(o, -1) for o in offs]   # convex arcs: the offset inwards shrinks the radius
        cc = [(o, 1) for o in offs]    # the bite: it grows
        f.Mon(x1, y1, KIDNEY_R1, -90, cv).Lon(x2, y2, KIDNEY_R2, -90, cv)
        f.A(x2, y2, KIDNEY_R2, -90, th2, cv, step=80)
        f.A(c3[0], c3[1], KIDNEY_R3, ph2, ph1, cc, step=80)
        f.A(x1, y1, KIDNEY_R1, th1, 270, cv, step=80)
        return f.take()
    m.area(outline([]), comment="Beckenrand außen")
    m.area(outline(["User.E"]), comment="Beckenrand innen (Loch)")
    m.area(outline(["User.E", "User.J"]), comment="Wasser")
    ladder(m)
    return m


def hot_tub():
    w = 2200
    m = Real("hot_tub", "Hot tub", T("Whirlpool", "Hot tub", "Jacuzzi", "Idromassaggio", "Spa"),
             T("Whirlpool von oben: Wanne mit Rand, umlaufender Sitzbank und Fußraum; Länge und Breite in den Shape-Daten.",
               "Hot tub from above: shell with rim, bench seat all round and footwell; length and width in the shape data.",
               "Jacuzzi visto desde arriba: vaso con borde, banco perimetral y zona de pies; longitud y anchura en los datos de forma.",
               "Idromassaggio visto dall'alto: vasca con bordo, seduta perimetrale e zona piedi; lunghezza e larghezza nei dati della forma.",
               "Spa vu de dessus : cuve avec rebord, banquette périphérique et zone pieds ; longueur et largeur dans les données de forme."),
             kw(POOL_KW, "Whirlpool, Hot Tub, Spa, Außenwhirlpool", "hot tub, spa, whirlpool, jacuzzi", "jacuzzi, spa, hidromasaje",
                "idromassaggio, spa, minipiscina", "spa, jacuzzi, bain à remous"),
             "Whirlpool (SH-209): 2,20 x 2,20 m außen; Rand 18 cm als Ring mit Loch, darin mit Fuge die umlaufende Sitzbank\n"
             "45 cm (Ring mit Loch) und der Fußraum mit Fuge; Rand und Bank fest (User.E, User.B; auf kleineren Wannen anteilig, User.K).",
             w, w, size=("Length", "AreaWidth"), color=WATER, cap=0.04)
    pool_user(m, 180, 2200)
    m.user_rows.append(("B", "450 mm*User.K", f"{n(450 / INCH)} in*User.K", "Sitzbank"))
    m.area(rect("0", "0", "Width", "Height"), comment="Rand außen")
    for d, c in (("User.E", "Rand innen (Loch)"), ("User.E+User.J", "Sitzbank außen"), ("User.E+User.J+User.B", "Sitzbank innen (Loch)"),
                 ("User.E+User.J*2+User.B", "Fußraum")):
        m.area(rect(d, d, f"Width-({d})", f"Height-({d})"), comment=c)
    return m


def lane_pool(file, name_u, names, prompts, keywords, comment, length, lanes, ref, scale):
    """a pool of `lanes` lanes 2.50 m wide and `length` mm of water, a rim of 30 cm round it; the lanes as surfaces
    side by side (the joints are the lane ropes), each with its floor line as a hole: 0.25 m wide, ending 2.00 m
    before the end walls in a cross line 1.00 m long (World Aquatics FR 2.15)"""
    rim = 300
    w, h = length + 2 * rim, lanes * 2500 + 2 * rim
    m = Real(file, name_u, names, prompts, keywords, comment, w, h, size=("Length", "AreaWidth"), color=WATER, cap=0.02, scale=scale)
    pool_user(m, rim, ref)
    e = "User.E"
    m.area(rect("0", "0", "Width", "Height"), comment="Beckenrand außen")
    m.area(rect(e, e, f"Width-{e}", f"Height-{e}"), comment="Beckenrand innen (Loch)")

    def at(i):
        return f"{e}+(Height-{e}*2)*{n(i / lanes)}"
    x0, x1 = f"{e}+User.J", f"Width-{e}-User.J"
    for i in range(lanes):
        y0 = f"{e}+User.J" if i == 0 else f"{at(i)}+User.J*0.5"
        y1 = f"Height-{e}-User.J" if i == lanes - 1 else f"{at(i + 1)}-User.J*0.5"
        m.area(rect(x0, y0, x1, y1), comment="Bahnen (die Fugen sind die Leinen)" if i == 0 else None)
    k = "User.K"
    for i in range(lanes):
        yc = at(i + 0.5)
        a0, a1 = f"{e}+2000 mm*{k}", f"{e}+2250 mm*{k}"
        b1, b0 = f"Width-{e}-2000 mm*{k}", f"Width-{e}-2250 mm*{k}"
        s0, s1 = f"{yc}-125 mm*{k}", f"{yc}+125 mm*{k}"
        c0, c1 = f"{yc}-500 mm*{k}", f"{yc}+500 mm*{k}"
        m.area(fpoly([(a0, c0), (a1, c0), (a1, s0), (b0, s0), (b0, c0), (b1, c0), (b1, c1), (b0, c1), (b0, s1), (a1, s1), (a1, c1), (a0, c1)]),
               comment="Bodenlinien mit Querstrich (Löcher)" if i == 0 else None)
    return m


def training_pool():
    return lane_pool(
        "training_pool", "Training pool",
        T("Trainingsbecken", "Training pool", "Piscina de entrenamiento", "Piscina di allenamento", "Bassin d'entraînement"),
        T("Sportbecken 25 x 12,5 m mit 5 Bahnen zu 2,50 m und Bodenlinien; Länge und Breite in den Shape-Daten.",
          "Sports pool 25 x 12.5 m with 5 lanes of 2.50 m and floor lines; length and width in the shape data.",
          "Piscina deportiva de 25 x 12,5 m con 5 calles de 2,50 m y líneas de fondo; longitud y anchura en los datos de forma.",
          "Vasca sportiva 25 x 12,5 m con 5 corsie da 2,50 m e linee di fondo; lunghezza e larghezza nei dati della forma.",
          "Bassin sportif de 25 x 12,5 m à 5 couloirs de 2,50 m avec lignes de fond ; longueur et largeur dans les données de forme."),
        kw(POOL_KW, "Sportbecken, Schwimmerbecken, Bahnen, Hallenbad", "sports pool, lanes, short course, indoor pool",
           "piscina deportiva, calles, piscina cubierta", "vasca sportiva, corsie, piscina coperta", "bassin sportif, couloirs, piscine couverte"),
        "Trainingsbecken (SH-209): Wasser 25,00 x 12,50 m (Kurzbahn), 5 Bahnen zu 2,50 m (World Aquatics FR 2.8), Beckenrand\n"
        "30 cm ringsum (außen 25,60 x 13,10 m; Prop.Length/Prop.Width sind die Außenmaße); die Bahnen als Flächen mit Fuge (die\n"
        "Leinen), in jeder die Bodenlinie 0,25 m breit, 2,00 m vor den Wänden mit 1,00 m langem Querstrich (FR 2.15), als Loch.",
        25000, 5, 13100, "1:100")


def competition_pool():
    return lane_pool(
        "competition_pool", "Competition pool",
        T("Wettkampfbecken", "Competition pool", "Piscina olímpica", "Piscina olimpionica", "Bassin olympique"),
        T("Wettkampfbecken 50 x 25 m mit 10 Bahnen zu 2,50 m nach World Aquatics; Länge und Breite in den Shape-Daten.",
          "Competition pool 50 x 25 m with 10 lanes of 2.50 m to World Aquatics rules; length and width in the shape data.",
          "Piscina de competición de 50 x 25 m con 10 calles de 2,50 m según World Aquatics; longitud y anchura en los datos de forma.",
          "Piscina da competizione 50 x 25 m con 10 corsie da 2,50 m secondo World Aquatics; lunghezza e larghezza nei dati della forma.",
          "Bassin de compétition de 50 x 25 m à 10 couloirs de 2,50 m selon World Aquatics ; longueur et largeur dans les données de forme."),
        kw(POOL_KW, "Wettkampfbecken, Olympiabecken, 50-m-Becken, Bahnen", "competition pool, Olympic pool, long course, lanes",
           "piscina olímpica, 50 m, calles", "piscina olimpionica, 50 m, corsie", "bassin olympique, 50 m, couloirs"),
        "Wettkampfbecken (SH-209): Wasser 50,00 x 25,00 m (Langbahn), 10 Bahnen zu 2,50 m (World Aquatics FR 2.8/2.9),\n"
        "Beckenrand 30 cm ringsum (außen 50,60 x 25,60 m, die Shape-Daten); die Bahnen als Flächen mit Fuge (die Leinen), in\n"
        "jeder die Bodenlinie 0,25 m breit und 46 m lang, 2,00 m vor den Wänden mit 1,00 m langem Querstrich (FR 2.15), als Loch.",
        50000, 10, 25600, LARGE)


def diving_board(k):
    if k == 1:
        W, H = 5300, 1000
        m = Real("diving_board_1", "Diving board 1",
                 T("Sprungbrett 1 m", "1 m springboard", "Trampolín de 1 m", "Trampolino da 1 m", "Tremplin de 1 m"),
                 T("Sprungbrett 1 m von oben: Brett 4,80 x 0,50 m auf Bock mit Drehrolle.",
                   "1 m springboard from above: board 4.80 x 0.50 m on its stand with movable fulcrum.",
                   "Trampolín de 1 m visto desde arriba: tabla de 4,80 x 0,50 m sobre soporte con rodillo móvil.",
                   "Trampolino da 1 m visto dall'alto: tavola 4,80 x 0,50 m su cavalletto con rullo mobile.",
                   "Tremplin de 1 m vu de dessus : planche de 4,80 x 0,50 m sur chevalet avec rouleau mobile."),
                 kw(POOL_KW, "Sprungbrett, Einmeterbrett, Springen, Freibad", "springboard, diving board, 1 m board, diving",
                    "trampolín, saltos, 1 m", "trampolino, tuffi, 1 m", "tremplin, plongeon, 1 m"),
                 "Sprungbrett 1 m (SH-209): 5,30 x 1,00 m; Brett 4,80 x 0,50 m (World Aquatics FR 5: mindestens 4,80 x 0,50 m), darunter\n"
                 "der Bock 1,20 x 1,00 m (sichtbar hinter und neben dem Brett, U-förmig mit Fuge), die Drehrolle als Lager beidseits\n"
                 "des Bretts.", W, H, color=STONE, cap=0.05)
        m.area(m.poly([(0, 0), (1200, 0), (1200, (250, -1)), ((500, -1), (250, -1)), ((500, -1), (750, 1)), (1200, (750, 1)), (1200, 1000),
                       (0, 1000)]), comment="Bock")
        m.box(2300, 80, 2600, (250, -1), comment="Drehrolle (Lager beidseits)")
        m.box(2300, (750, 1), 2600, 920)
        m.box(500, 250, 5300, 750, comment="Brett")
        return m
    W, H = 6900, 1200
    m = Real("diving_board_2", "Diving board 2",
             T("Sprungbrett 3 m", "3 m springboard", "Trampolín de 3 m", "Trampolino da 3 m", "Tremplin de 3 m"),
             T("Sprungbrett 3 m von oben: Brett 4,80 x 0,50 m auf dem Gerüst mit Treppe und Geländer.",
               "3 m springboard from above: board 4.80 x 0.50 m on its stand with stairs and handrails.",
               "Trampolín de 3 m visto desde arriba: tabla de 4,80 x 0,50 m sobre su estructura con escalera y barandillas.",
               "Trampolino da 3 m visto dall'alto: tavola 4,80 x 0,50 m sulla struttura con scala e corrimano.",
               "Tremplin de 3 m vu de dessus : planche de 4,80 x 0,50 m sur sa structure avec escalier et garde-corps."),
             kw(POOL_KW, "Sprungbrett, Dreimeterbrett, Springen, Sprunganlage", "springboard, diving board, 3 m board, diving",
                "trampolín, saltos, 3 m", "trampolino, tuffi, 3 m", "tremplin, plongeon, 3 m"),
             "Sprungbrett 3 m (SH-209): 6,90 x 1,20 m; Treppe 1,80 m mit sechs Stufen (Fugen) zwischen zwei Geländern 10 cm bis\n"
             "1,30 m über das Brettende, Podest U-förmig um das Brettende, Drehrolle beidseits, Brett 4,80 x 0,50 m (World\n"
             "Aquatics FR 5).", W, H, color=STONE, cap=0.05)
    m.box(0, 0, 3400, 100, comment="Geländer")
    m.box(0, 1100, 3400, 1200)
    for i in range(6):
        m.box((300 * i, 0.5 if i else 0), (100, 1), (300 * (i + 1), -0.5), (1100, -1), comment="Treppe" if i == 0 else None)
    m.area(m.poly([((1800, 0.5), (100, 1)), (2600, (100, 1)), (2600, (350, -1)), ((2100, -1), (350, -1)), ((2100, -1), (850, 1)), (2600, (850, 1)),
                   (2600, (1100, -1)), ((1800, 0.5), (1100, -1))]), comment="Podest")
    m.box(3800, 200, 4100, (350, -1), comment="Drehrolle (Lager beidseits)")
    m.box(3800, (850, 1), 4100, 1000)
    m.box(2100, 350, 6900, 850, comment="Brett")
    return m


# ------------------------------------------------------------------------------- tennis, play equipment (accepted)

def tennis_court():
    W, H = 36570, 18290
    m = Real("tennis_court", "Tennis court", T("Tennisplatz", "Tennis court", "Pista de tenis", "Campo da tennis", "Court de tennis"),
             T("Tennisplatz nach ITF-Regeln (Doppelfeld 23,77 x 10,97 m) mit Auslauf, Linien und Netz.",
               "Tennis court to ITF rules (doubles court 23.77 x 10.97 m) with run-off, lines and net.",
               "Pista de tenis según el reglamento ITF (23,77 x 10,97 m) con zona exterior, líneas y red.",
               "Campo da tennis secondo le regole ITF (23,77 x 10,97 m) con fascia di rispetto, linee e rete.",
               "Court de tennis selon les règles ITF (23,77 x 10,97 m) avec dégagements, lignes et filet."),
             words("Tennis, Tennisplatz, Sandplatz, Hartplatz, Spielfeld, ITF", "tennis, tennis court, clay court, hard court, court",
                   "tenis, pista, cancha", "tennis, campo, terra rossa", "tennis, court, terre battue"),
             "Tennisplatz (SH-209): Anlage 36,57 x 18,29 m (Doppelfeld 23,77 x 10,97 m, Einzelfeld 8,23 m, Aufschlaglinie 6,40 m vom\n"
             "Netz), Belag getönt ohne Umriss, Linien weiß 5 cm, das Netz als Linie über die ganze Breite samt Pfosten.",
             W, H, scale=LARGE, color=BRICK, paper=True)
    m.cells(QuickStyleFillMatrix=MID_FILL)
    lines_cells(m, 50)
    m.area(m.rect(0, 0, W, H), comment="Belag", noline=True)
    cx, cy = W / 2, H / 2
    x0, x1 = cx - 11885, cx + 11885
    yd0, yd1 = cy - 5485, cy + 5485
    ys0, ys1 = cy - 4115, cy + 4115
    rows = m.rect(x0, yd0, x1, yd1)
    rows += m.poly([(x0, ys0), (x1, ys0)], close=False) + m.poly([(x0, ys1), (x1, ys1)], close=False)
    rows += m.poly([(cx - 6400, ys0), (cx - 6400, ys1)], close=False) + m.poly([(cx + 6400, ys0), (cx + 6400, ys1)], close=False)
    rows += m.poly([(cx - 6400, cy), (cx + 6400, cy)], close=False)
    rows += m.poly([(x0, cy), (x0 + 100, cy)], close=False) + m.poly([(x1 - 100, cy), (x1, cy)], close=False)
    m.geom(rows, nofill=True, comment="Linien (weiß, 5 cm)")
    m.geom(m.poly([(cx, yd0 - 914), (cx, yd1 + 914)], close=False), nofill=True, comment="Netz mit Pfosten 0,914 m außerhalb")
    return m


def swings():
    W, H = 3600, 2000
    m = Real("swings", "Swings", T("Schaukeln", "Swings", "Columpios", "Altalene", "Balançoires"),
             T("Doppelschaukel von oben: Querbalken auf zwei A-Böcken, zwei Sitze.", "Double swing from above: crossbeam on two A-frames, two seats.",
               "Columpio doble visto desde arriba: travesaño sobre dos caballetes, dos asientos.",
               "Altalena doppia vista dall'alto: trave su due cavalletti, due sedili.",
               "Balançoire double vue de dessus : poutre sur deux chevalets, deux sièges."),
             words("Schaukel, Spielplatz, Spielgerät, Kinder, DIN EN 1176", "swing, playground, play equipment, children, EN 1176",
                   "columpio, parque infantil, juego", "altalena, parco giochi, gioco", "balançoire, aire de jeux, jeu"),
             "Schaukeln (SH-209): 3,60 x 2,00 m; Querbalken, je Ende zwei schräge Beine (A-Bock) mit Fuge zum Balken, zwei Sitze\n"
             "vor dem Balken (ausgeschwungen).", W, H, color=WOOD, cap=0.05)
    m.box(250, 920, 3350, 1080, comment="Querbalken")
    for x, s in ((100, 1), (3500, -1)):
        m.area(m.poly([(x - 60 * s, 0), (x + 60 * s, 0), (x + 150 * s, (900, -1)), (x + 30 * s, (900, -1))]),
               comment="A-Bock" if s == 1 else None)
        m.area(m.poly([(x + 30 * s, (1100, 1)), (x + 150 * s, (1100, 1)), (x + 60 * s, 2000), (x - 60 * s, 2000)]))
    for x in (900, 2250):
        m.box(x, 1250, x + 450, 1430, comment="Sitz" if x == 900 else None)
    return m


def play_equipment():
    W, H = 5000, 2500
    m = Real("play_equipment", "Play equipment", T("Spielgeräte", "Play equipment", "Juegos infantiles", "Giochi per bambini",
                                                   "Jeux pour enfants"),
             T("Spielturm von oben: Podest mit Dach, Rutsche und Leiter.", "Play tower from above: platform with roof, slide and ladder.",
               "Torre de juegos vista desde arriba: plataforma con techo, tobogán y escalera.",
               "Torre gioco vista dall'alto: piattaforma con tetto, scivolo e scaletta.",
               "Tour de jeu vue de dessus : plateforme avec toit, toboggan et échelle."),
             words("Spielgerät, Spielturm, Rutsche, Klettergerüst, Spielplatz, DIN EN 1176", "play equipment, play tower, slide, climbing frame, playground",
                   "juego, torre, tobogán, parque infantil", "gioco, torre, scivolo, parco giochi", "jeu, tour, toboggan, aire de jeux"),
             "Spielgeräte (SH-209): 5,00 x 2,50 m; Turm 1,50 x 1,50 m mit Dachfirst (Fuge), Rutsche 3,40 m mit Rinne (Loch),\n"
             "Leiter unten mit drei Sprossen (Löcher).", W, H, color=WOOD, cap=0.05)
    m.box(0, 500, (750, -0.5), 2000, comment="Dachfläche links")
    m.box((750, 0.5), 500, 1500, 2000, comment="Dachfläche rechts")
    m.area(m.poly([((1500, 1), 950), (W, 1100), (W, 1400), ((1500, 1), 1550)]), comment="Rutsche")
    m.area(m.poly([((1500, 1), 1150), (W - 200, 1200), (W - 200, 1300), ((1500, 1), 1350)]), comment="Rinne (Loch)")
    m.box(450, 0, 1050, (500, -1), comment="Leiter")
    for y in (90, 210, 330):
        m.box(520, y, 980, y + 50, comment="Sprossen (Löcher)" if y == 90 else None)
    return m


# ------------------------------------------------------------------------------- pitches of one surface

def pitch(file, name_u, names, prompts, keywords, comment, W, H, color, real):
    """a court or pitch: the surface tinted (MID_FILL) without an outline, the lines white in real width"""
    m = Real(file, name_u, names, prompts, keywords, comment, W, H, scale=LARGE, color=color, paper=True)
    m.cells(QuickStyleFillMatrix=MID_FILL)
    lines_cells(m, real)
    m.area(m.rect(0, 0, W, H), comment="Belag", noline=True)
    return m


def football_lines(m, cx, cy):
    """the lines of a football pitch of 105 x 68 m around (cx, cy) mm (IFAB Law 1): sections"""
    L, B = 105000, 68000
    f = Frame(m, cx, cy)
    f.poly([(-L / 2, -B / 2), (L / 2, -B / 2), (L / 2, B / 2), (-L / 2, B / 2)]).seg(0, -B / 2, 0, B / 2)
    f.circle(0, 0, 9150).circle(0, 0, 55)
    for (x, y, a) in ((-L / 2, -B / 2, 0), (L / 2, -B / 2, 90), (L / 2, B / 2, 180), (-L / 2, B / 2, 270)):
        f.Mon(x, y, 1000, a).A(x, y, 1000, a, a + 90)
    out = [(f.take(), "Seitenlinien, Torlinien, Mittellinie, Mittelkreis 9,15 m, Anstoßpunkt, Eckbögen 1 m")]
    al = math.degrees(math.acos(5500 / 9150))
    for s in (-1, 1):
        e = Frame(m, cx + s * L / 2, cy, a=-s)
        e.poly([(0, -9160), (5500, -9160), (5500, 9160), (0, 9160)], close=False)
        e.poly([(0, -20160), (16500, -20160), (16500, 20160), (0, 20160)], close=False)
        e.circle(11000, 0, 55)
        e.Mon(11000, 0, 9150, -al).A(11000, 0, 9150, -al, al)
        e.poly([(0, -3720), (-2000, -3720), (-2000, 3720), (0, 3720)], close=False)
        out.append((e.rows, "Torraum 5,5 m, Strafraum 16,5 m, Strafstoßpunkt 11 m, Teilkreis 9,15 m, Tor 7,32 m (Netz 2 m tief)"
                    if s < 0 else None))
        e.rows = []
    return out


def football_pitch():
    W, H = 115000, 76000
    m = pitch("football_pitch", "Football pitch", T("Fußballfeld", "Football pitch", "Campo de fútbol", "Campo da calcio", "Terrain de football"),
              T("Fußballfeld 105 x 68 m nach den Fußballregeln (IFAB) mit Strafräumen, Torräumen, Mittelkreis und Toren.",
                "Football pitch 105 x 68 m to the Laws of the Game (IFAB) with penalty areas, goal areas, centre circle and goals.",
                "Campo de fútbol de 105 x 68 m según las Reglas de Juego (IFAB) con áreas, círculo central y porterías.",
                "Campo da calcio 105 x 68 m secondo il Regolamento (IFAB) con aree di rigore, aree di porta, cerchio e porte.",
                "Terrain de football de 105 x 68 m selon les Lois du Jeu (IFAB) avec surfaces de réparation, rond central et buts."),
              kw(FIELD_KW, "Fußball, Fußballplatz, Rasenplatz, FIFA", "football, soccer, football pitch, FIFA", "fútbol, campo de fútbol, FIFA",
                 "calcio, campo da calcio, FIFA", "football, terrain de football, FIFA"),
              "Fußballfeld (SH-209): Rasen 115 x 76 m (Auslauf 5 m hinter den Toren, 4 m an den Seiten, gewählt), Spielfeld\n"
              "105 x 68 m (IFAB Regel 1, von FIFA empfohlen), Linien weiß 12 cm (höchstens 12 cm): Torraum 5,5 m, Strafraum\n"
              "16,5 m vor den Pfosten, Strafstoßpunkt 11 m, Teilkreis und Mittelkreis 9,15 m, Eckbögen 1 m, Tore 7,32 m mit 2 m\n"
              "tiefem Netz; Punkte als Kreise 22 cm.", W, H, PLANT, 120)
    for rows, c in football_lines(m, W / 2, H / 2):
        m.geom(rows, nofill=True, comment=c)
    return m


def hockey_field():
    W, H = 101400, 63000
    m = pitch("hockey_field", "Hockey field", T("Hockeyfeld", "Hockey field", "Campo de hockey", "Campo da hockey", "Terrain de hockey"),
              T("Feldhockeyfeld 91,40 x 55,00 m nach FIH mit Schusskreisen, 23-m-Linien, Strafstoßpunkten und Toren.",
                "Field hockey pitch 91.40 x 55.00 m to FIH rules with shooting circles, 23 m lines, penalty spots and goals.",
                "Campo de hockey sobre hierba de 91,40 x 55,00 m según la FIH con áreas, líneas de 23 m y porterías.",
                "Campo da hockey su prato 91,40 x 55,00 m secondo la FIH con cerchi di tiro, linee dei 23 m e porte.",
                "Terrain de hockey sur gazon de 91,40 x 55,00 m selon la FIH avec cercles, lignes des 23 m et buts."),
              kw(FIELD_KW, "Hockey, Feldhockey, Kunstrasen, FIH", "hockey, field hockey, artificial turf, FIH", "hockey, hockey sobre hierba, FIH",
                 "hockey, hockey su prato, FIH", "hockey, hockey sur gazon, FIH"),
              "Hockeyfeld (SH-209): Kunstrasen 101,40 x 63,00 m (Auslauf 5 m hinter den Grundlinien, 4 m an den Seiten, gewählt),\n"
              "Spielfeld 91,40 x 55,00 m (FIH Rules of Hockey, Field), Linien weiß 75 mm: Mittellinie, 23-m-Linien, Schusskreise\n"
              "(Viertelkreise 14,63 m um die Torpfosten, verbunden durch 3,66 m), gestrichelte Linie 5 m außerhalb (Striche 0,30 m,\n"
              "Lücken 3,00 m, von der Mitte aus), Strafstoßpunkte 6,475 m vor dem Tor (Ø 150 mm), Marken 300 mm auf der Grundlinie\n"
              "5 m und 10 m neben den Pfosten, Tore 3,66 m breit, 1,20 m tief.", W, H, PLANT, 75)
    cx, cy = W / 2, H / 2
    L, B = 91400, 55000
    f = Frame(m, cx, cy)
    f.poly([(-L / 2, -B / 2), (L / 2, -B / 2), (L / 2, B / 2), (-L / 2, B / 2)]).seg(0, -B / 2, 0, B / 2)
    for x in (-L / 2 + 22900, L / 2 - 22900):
        f.seg(x, -B / 2, x, B / 2)
    m.geom(f.take(), nofill=True, comment="Seiten- und Grundlinien, Mittellinie, 23-m-Linien")
    r, r2, g = 14630, 19630, 1830
    half = g + r2 * math.pi / 2

    def dash_pt(s):
        if abs(s) <= g:
            return r2, s
        t = (abs(s) - g) / r2
        return r2 * math.cos(t), math.copysign(g + r2 * math.sin(t), s)
    for s in (-1, 1):
        e = Frame(m, cx + s * L / 2, cy, a=-s)
        e.Mon(0, g, r, 90).A(0, g, r, 90, 0).L(r, -g).A(0, -g, r, 0, -90)
        k = 0
        while k * 3300 + 150 <= half:
            for sg in ((1,) if k == 0 else (1, -1)):
                c = sg * k * 3300
                e.M(*dash_pt(c - 150)).L(*dash_pt(c + 150))
            k += 1
        e.circle(6475, 0, 37.5)
        for v in (g + 50 + 5000, g + 50 + 10000):
            e.seg(0, v, 300, v).seg(0, -v, 300, -v)
        e.poly([(0, -g - 25), (-1200, -g - 25), (-1200, g + 25), (0, g + 25)], close=False)
        m.geom(e.take(), nofill=True, comment="Schusskreis, gestrichelter Kreis, Strafstoßpunkt, Marken, Tor" if s < 0 else None)
    return m


def basketball_court():
    W, H = 34000, 19000
    m = pitch("basketball_court", "Basketball court",
              T("Basketballfeld", "Basketball court", "Cancha de baloncesto", "Campo da basket", "Terrain de basket-ball"),
              T("Basketballfeld 28 x 15 m nach FIBA mit Zonen, Dreipunktelinien, Mittelkreis und Körben.",
                "Basketball court 28 x 15 m to FIBA rules with restricted areas, three-point lines, centre circle and baskets.",
                "Cancha de baloncesto de 28 x 15 m según la FIBA con zonas, líneas de tres puntos, círculo central y canastas.",
                "Campo da basket 28 x 15 m secondo la FIBA con aree, linee da tre punti, cerchio centrale e canestri.",
                "Terrain de basket-ball de 28 x 15 m selon la FIBA avec zones restrictives, lignes à trois points et paniers."),
              kw(FIELD_KW, "Basketball, Basketballplatz, Korbball, FIBA", "basketball, basketball court, hoops, FIBA",
                 "baloncesto, básquet, FIBA", "pallacanestro, basket, FIBA", "basket-ball, basket, FIBA"),
              "Basketballfeld (SH-209): Boden 34 x 19 m (Auslauf 3 m an den Enden für die Korbanlagen, 2 m an den Seiten),\n"
              "Spielfeld 28 x 15 m (FIBA Official Basketball Rules, Art. 2), Linien weiß 5 cm: Mittellinie (0,15 m über die\n"
              "Seitenlinien), Mittelkreis 1,80 m, Zonen 4,90 x 5,80 m, Freiwurf-Halbkreise 1,80 m, Halbkreise ohne Offensivfoul\n"
              "1,25 m, Dreipunktelinien 6,75 m (gerade Stücke 0,90 m von den Seitenlinien), Einwurflinien 8,325 m vom Ende, Bretter\n"
              "1,80 m 1,20 m vor dem Ende, Ringe Ø 45 cm, Ausleger zum Fuß 2 m hinter dem Ende (Linien).", W, H, WOOD, 50)
    cx, cy = W / 2, H / 2
    f = Frame(m, cx, cy)
    hx, hy = 14025, 7525
    f.poly([(-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy)]).seg(0, -hy - 150, 0, hy + 150).circle(0, 0, 1775)
    f.seg(-14000 + 8325, hy + 25, -14000 + 8325, hy + 175).seg(14000 - 8325, hy + 25, 14000 - 8325, hy + 175)
    m.geom(f.take(), nofill=True, comment="Begrenzung, Mittellinie, Mittelkreis, Einwurflinien")
    for s in (-1, 1):
        e = Frame(m, cx + s * 14000, cy, a=-s)
        basket_marks(e)
        e.seg(1185, -900, 1185, 900).circle(1575, 0, 240).seg(1185, 0, 1335, 0).seg(1185, 0, -2000, 0)
        e.poly([(-2000, -400), (-2600, -400), (-2600, 400), (-2000, 400)])
        m.geom(e.take(), nofill=True, comment="Zone, Freiwurf-Halbkreis, Halbkreis, Dreipunktelinie, Brett, Ring, Ausleger" if s < 0 else None)
    return m


THREE_U = 1575 + math.sqrt(6725 ** 2 - 6575 ** 2)
THREE_A = math.degrees(math.asin(6575 / 6725))


def basket_marks(e, lane=True, three=True, closed=False):
    """the marks at one end of a FIBA court in the frame e (u from the inner edge of the end line into the court);
    closed: the lane with its piece of the end line (the lane on its own)"""
    if lane:
        if closed:
            e.poly([(-25, -2425), (5775, -2425), (5775, 2425), (-25, 2425)])
        else:
            e.poly([(0, -2425), (5775, -2425), (5775, 2425), (0, 2425)], close=False)
        e.Mon(5775, 0, 1775, -90).A(5775, 0, 1775, -90, 90)
        e.M(1200, -1275).L(1575, -1275).A(1575, 0, 1275, -90, 90).L(1200, 1275)
    if three:
        e.M(0, -6575).L(THREE_U, -6575).A(1575, 0, 6725, -THREE_A, THREE_A).L(0, 6575)


def badminton_court():
    W, H = 17400, 10100
    m = pitch("badminton_court", "Badminton court",
              T("Badmintonfeld", "Badminton court", "Pista de bádminton", "Campo da badminton", "Terrain de badminton"),
              T("Badmintonfeld 13,40 x 6,10 m nach BWF mit Aufschlaglinien, Einzel- und Doppelseitenlinien und Netz.",
                "Badminton court 13.40 x 6.10 m to BWF rules with service lines, singles and doubles sidelines and net.",
                "Pista de bádminton de 13,40 x 6,10 m según la BWF con líneas de servicio, laterales y red.",
                "Campo da badminton 13,40 x 6,10 m secondo la BWF con linee di servizio, laterali e rete.",
                "Terrain de badminton de 13,40 x 6,10 m selon la BWF avec lignes de service, couloirs et filet."),
              kw(FIELD_KW, "Badminton, Federball, Halle, BWF", "badminton, shuttlecock, sports hall, BWF", "bádminton, volante, BWF",
                 "badminton, volano, BWF", "badminton, volant, BWF"),
              "Badmintonfeld (SH-209): Boden 17,40 x 10,10 m (Auslauf 2 m ringsum, gewählt), Feld 13,40 x 6,10 m (BWF Laws of\n"
              "Badminton, Law 1), Linien weiß 40 mm: Einzelseitenlinien 0,46 m innen, hintere Aufschlaglinie Doppel 0,76 m vor\n"
              "der Grundlinie, vordere Aufschlaglinie 1,98 m vom Netz, Mittellinie, Netz mit Pfosten auf den Doppelseitenlinien.",
              W, H, PLANT, 40)
    f = Frame(m, W / 2, H / 2)
    hx, hy = 6680, 3030
    f.poly([(-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy)])
    for v in (-2570, 2570):
        f.seg(-hx, v, hx, v)
    for u in (-5920, -2000, 2000, 5920):
        f.seg(u, -hy, u, hy)
    f.seg(-hx, 0, -2000, 0).seg(2000, 0, hx, 0)
    m.geom(f.take(), nofill=True, comment="Linien (weiß, 40 mm)")
    m.geom(f.seg(0, -3050, 0, 3050).take(), nofill=True, comment="Netz zwischen den Pfosten")
    return m


def volleyball_court():
    W, H = 24000, 15000
    m = pitch("volleyball_court", "Volleyball court",
              T("Volleyballfeld", "Volleyball court", "Cancha de voleibol", "Campo da pallavolo", "Terrain de volley-ball"),
              T("Volleyballfeld 18 x 9 m nach FIVB mit Angriffslinien, Freizone und Netz.",
                "Volleyball court 18 x 9 m to FIVB rules with attack lines, free zone and net.",
                "Cancha de voleibol de 18 x 9 m según la FIVB con líneas de ataque, zona libre y red.",
                "Campo da pallavolo 18 x 9 m secondo la FIVB con linee d'attacco, zona libera e rete.",
                "Terrain de volley-ball de 18 x 9 m selon la FIVB avec lignes d'attaque, zone libre et filet."),
              kw(FIELD_KW, "Volleyball, Hallenvolleyball, Netz, FIVB", "volleyball, indoor volleyball, net, FIVB", "voleibol, vóley, FIVB",
                 "pallavolo, volley, FIVB", "volley-ball, volley, FIVB"),
              "Volleyballfeld (SH-209): Boden 24 x 15 m (Freizone 3 m ringsum, FIVB-Mindestmaß), Spielfeld 18 x 9 m (FIVB\n"
              "Official Volleyball Rules, Regel 1), Linien weiß 5 cm: Mittellinie, Angriffslinien 3 m von der Mittelachse, ihre\n"
              "Verlängerung aus fünf Strichen 15 cm mit 20 cm Abstand (1,75 m), Aufschlagzonen-Marken 15 cm 20 cm hinter den\n"
              "Grundlinien, Netz bis zu den Pfosten 1 m außerhalb der Seitenlinien.", W, H, BRICK, 50)
    f = Frame(m, W / 2, H / 2)
    hx, hy = 8975, 4475
    f.poly([(-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy)]).seg(0, -hy, 0, hy)
    for u in (-2975, 2975):
        f.seg(u, -hy, u, hy)
        for k in range(5):
            v0 = 4500 + 200 + 350 * k
            f.seg(u, v0, u, v0 + 150).seg(u, -v0, u, -v0 - 150)
    for u in (9200, -9200):
        f.seg(u, -hy, u + (150 if u > 0 else -150), -hy).seg(u, hy, u + (150 if u > 0 else -150), hy)
    m.geom(f.take(), nofill=True, comment="Linien (weiß, 5 cm)")
    f.seg(0, -5500, 0, 5500).circle(0, -5500, 50).circle(0, 5500, 50)
    m.geom(f.take(), nofill=True, comment="Netz und Pfosten")
    return m


def american_football_field():
    W, H = 128 * YD, (160 / 3 + 8) * YD
    m = pitch("american_football_field", "American football field",
              T("American-Football-Feld", "American football field", "Campo de fútbol americano", "Campo da football americano",
                "Terrain de football américain"),
              T("American-Football-Feld 120 x 53⅓ Yards (NFL) mit Endzonen, Yardlinien, Hashmarks und Torstangen.",
                "American football field 120 x 53⅓ yards (NFL) with end zones, yard lines, hash marks and goalposts.",
                "Campo de fútbol americano de 120 x 53⅓ yardas (NFL) con zonas de anotación, yardas y postes.",
                "Campo da football americano 120 x 53⅓ iarde (NFL) con end zone, linee delle iarde e pali.",
                "Terrain de football américain de 120 x 53⅓ yards (NFL) avec zones d'en-but, lignes de yards et poteaux."),
              kw(FIELD_KW, "American Football, Football, Yard, NFL", "American football, gridiron, yard lines, NFL",
                 "fútbol americano, yardas, NFL", "football americano, iarde, NFL", "football américain, yards, NFL"),
              "American-Football-Feld (SH-209; F14: US-Sport, Maße in Yard und Fuß): Rasen 128 x 61⅓ yd = 117,04 x 56,08 m\n"
              "(Auslauf 4 yd ringsum, gewählt), Feld 120 x 53⅓ yd = 360 x 160 ft (NFL Rule 1) mit Endzonen 10 yd, Linien weiß\n"
              "4 in: Yardlinien alle 5 yd, Hashmarks 2 ft lang jedes Yard 4 in innerhalb der Seitenlinien und an den Inbound-Linien\n"
              "70 ft 9 in von den Seitenlinien (18 ft 6 in auseinander), Two-Point-Linie 1 yd lang 2 yd vor der Torlinie,\n"
              "Torstangen 18 ft 6 in breit auf den Endlinien mit Ausleger 6 ft nach hinten.", W, H, PLANT, 4 * INCH)
    f = Frame(m, W / 2, H / 2, unit=YD)
    hx, hy = 60, 80 / 3
    f.poly([(-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy)])
    for k in range(21):
        u = -50 + 5 * k
        f.seg(u, -hy, u, hy)
    m.geom(f.take(), nofill=True, comment="Seiten- und Endlinien, Torlinien und Yardlinien alle 5 yd")
    a, b = 4 / 36, (4 + 24) / 36
    c, d = 68.75 / 3, 70.75 / 3
    for j in range(1, 100):
        if j % 5 == 0:
            continue
        u = -50 + j
        for v0, v1 in ((-hy + a, -hy + b), (hy - b, hy - a), (-hy + c, -hy + d), (hy - d, hy - c)):
            f.seg(u, v0, u, v1)
    m.geom(f.take(), nofill=True, comment="Hashmarks jedes Yard (2 ft)")
    for s in (-1, 1):
        f.seg(s * 48, -0.5, s * 48, 0.5)
        f.seg(s * hx, -18.5 / 6, s * hx, 18.5 / 6).seg(s * hx, 0, s * (hx + 2), 0)
    m.geom(f.take(), nofill=True, comment="Two-Point-Linien, Torstangen mit Ausleger")
    return m


# ------------------------------------------------------------------------------- markings on their own (basketball)

def basketball_hoop():
    W, H = 1920, 1800
    m = Real("basketball_hoop", "Basketball hoop", T("Basketballkorb", "Basketball hoop", "Canasta de baloncesto", "Canestro da basket",
                                                     "Panier de basket-ball"),
             T("Basketballkorb von oben: Ständer mit Ausleger, Brett 1,80 m und Ring Ø 45 cm.",
               "Basketball hoop from above: post with arm, backboard 1.80 m and ring 45 cm across.",
               "Canasta de baloncesto vista desde arriba: poste con brazo, tablero de 1,80 m y aro de 45 cm.",
               "Canestro da basket visto dall'alto: palo con braccio, tabellone da 1,80 m e anello da 45 cm.",
               "Panier de basket-ball vu de dessus : poteau avec bras, panneau de 1,80 m et cercle de 45 cm."),
             kw(FIELD_KW, "Basketballkorb, Korb, Basketball, Streetball", "basketball hoop, basket, backboard, streetball",
                "canasta, baloncesto, tablero", "canestro, pallacanestro, tabellone", "panier, basket-ball, panneau"),
             "Basketballkorb (SH-209): 1,92 x 1,80 m, der Ring zeigt nach rechts ins Feld; Ständer 25 x 25 cm, Ausleger 12 cm breit\n"
             "mit Fuge, Brett 1,80 m breit und 5 cm stark (FIBA: 1,80 x 1,05 m), Halter, Ring innen Ø 45 cm (Ring mit Loch), seine\n"
             "Mitte 0,375 m vor dem Brett wie auf dem Spielfeld.", W, H, scale=LARGE, color=STONE, cap=0.03)
    m.box(0, 775, 250, 1025, comment="Ständer")
    m.box((250, 1), 840, (1250, -1), 960, comment="Ausleger")
    m.box(1250, 0, 1300, 1800, comment="Brett")
    m.box((1300, 1), 825, (1430, -1), 975, comment="Halter")
    m.area(m.ell(1675, 900, 245), comment="Ring")
    m.area(m.ell(1675, 900, 225), comment="Ring innen (Loch)")
    return m


def basketball_lane():
    W, H = 7650, 4900
    g = group("basketball_lane", "Basketball free-throw lane",
              T("Basketball-Zone", "Basketball free-throw lane", "Zona de baloncesto", "Area dei tre secondi", "Zone restrictive de basket-ball"),
              T("Zone des Basketballfelds nach FIBA (4,90 x 5,80 m) mit Freiwurf-Halbkreis, nur die Markierung.",
                "Restricted area of a basketball court to FIBA rules (4.90 x 5.80 m) with free-throw semicircle, the marking only.",
                "Zona restringida de baloncesto según la FIBA (4,90 x 5,80 m) con semicírculo de tiro libre, solo la marca.",
                "Area dei tre secondi secondo la FIBA (4,90 x 5,80 m) con semicerchio del tiro libero, solo la segnatura.",
                "Zone restrictive de basket-ball selon la FIBA (4,90 x 5,80 m) avec demi-cercle de lancer franc, marquage seul."),
              kw(FIELD_KW, "Zone, Freiwurflinie, Basketball, FIBA", "free-throw lane, key, paint, FIBA", "zona, tiro libre, baloncesto",
                 "area, tiro libero, pallacanestro", "raquette, lancer franc, basket-ball"),
              "Basketball-Zone (SH-209): Markierung allein zum Auflegen auf einen Belag, 7,65 x 4,90 m, die Grundlinie links: Zone\n"
              "4,90 x 5,80 m (FIBA Art. 2.4.3, mit dem Stück der Grundlinie), Freiwurf-Halbkreis 1,80 m, Halbkreis ohne\n"
              "Offensivfoul 1,25 m um den Punkt unter dem Korb (1,575 m vor der Grundlinie); Linien weiß 5 cm mit dünnem Rand in der\n"
              "Variantenfarbe (sichtbar auf Papier und Belag), eine Gruppe aus Rand und Linien.", W, H)
    e = Frame(g, 50, H / 2)
    basket_marks(e, three=False, closed=True)
    cased(g, WOOD, 50, e.take(), "Zone, Freiwurf-Halbkreis, Halbkreis ohne Offensivfoul")
    return g


def basketball_three_point():
    W, H = 8325, 13200
    g = group("basketball_three_point", "Basketball three-point line",
              T("Basketball-Dreipunktelinie", "Basketball three-point line", "Línea de tres puntos", "Linea da tre punti", "Ligne à trois points"),
              T("Dreipunktelinie des Basketballfelds nach FIBA (6,75 m), nur die Markierung.",
                "Three-point line of a basketball court to FIBA rules (6.75 m), the marking only.",
                "Línea de tres puntos de baloncesto según la FIBA (6,75 m), solo la marca.",
                "Linea da tre punti secondo la FIBA (6,75 m), solo la segnatura.",
                "Ligne à trois points de basket-ball selon la FIBA (6,75 m), marquage seul."),
              kw(FIELD_KW, "Dreipunktelinie, Dreier, Basketball, FIBA", "three-point line, three-pointer, basketball, FIBA",
                 "línea de tres, triple, baloncesto", "linea da tre, tripla, pallacanestro", "ligne à trois points, basket-ball"),
              "Basketball-Dreipunktelinie (SH-209): Markierung allein, 8,325 x 13,20 m, die Grundlinie links: Bogen 6,75 m um den Punkt\n"
              "unter dem Korb (1,575 m vor der Grundlinie), gerade Stücke 0,90 m von den Seitenlinien eines 15 m breiten Felds\n"
              "(FIBA Art. 2.4.4); Linie weiß 5 cm mit dünnem Rand in der Variantenfarbe, eine Gruppe aus Rand und Linie.", W, H)
    e = Frame(g, 0, H / 2)
    basket_marks(e, lane=False)
    cased(g, WOOD, 50, e.take(), "Dreipunktelinie")
    return g


# ------------------------------------------------------------------------------- grounds of several surfaces

def baseball_field():
    s2 = math.sqrt(0.5)
    yc = (400 ** 2 - 2 * (325 * s2) ** 2) / (2 * (400 - 325 * s2))
    R = 400 - yc
    pr = (325 * s2, 325 * s2)
    aR = math.degrees(math.atan2(pr[1] - yc, pr[0]))
    prr = (pr[0] + 10 * s2, pr[1] - 10 * s2)
    ox, oy = prr[0], 60.0
    W, H = 2 * ox * FT, 460 * FT
    g = group("baseball_field", "Baseball field", T("Baseballfeld", "Baseball field", "Campo de béisbol", "Campo da baseball", "Terrain de baseball"),
              T("Baseballfeld mit Diamant 90 ft (MLB), Infield, Pitcher's Mound, Outfield bis zum Zaun und Foul-Linien.",
                "Baseball field with a 90 ft diamond (MLB), infield, pitcher's mound, outfield to the fence and foul lines.",
                "Campo de béisbol con diamante de 90 ft (MLB), cuadro interior, montículo, jardines y líneas de foul.",
                "Campo da baseball con diamante di 90 ft (MLB), interno, monte di lancio, esterno e linee di foul.",
                "Terrain de baseball avec losange de 90 ft (MLB), champ intérieur, monticule, champ extérieur et lignes de fausse balle."),
              kw(FIELD_KW, "Baseball, Diamant, Softball, MLB", "baseball, diamond, ballpark, MLB", "béisbol, diamante, MLB",
                 "baseball, diamante, MLB", "baseball, losange, MLB"),
              "Baseballfeld (SH-209; F14: US-Sport, Maße in Fuß): 144,40 x 140,21 m, Home Plate unten; Diamant 90 ft (27,43 m), Pitcher's\n"
              "Plate 60 ft 6 in vor der Spitze der Home Plate, Mound Ø 18 ft, Infield-Bogen 95 ft um die Pitcher's Plate, Kreis um\n"
              "Home Ø 26 ft, Aussparungen r 13 ft um die Bases, Infield-Rasen 3 ft innerhalb der Laufwege (MLB Official Baseball Rules\n"
              "2.01 und Plan), Zaun 325 ft an den Foul-Linien und 400 ft in der Mitte (Kreisbogen), Warning Track 15 ft, Foul-Gebiet\n"
              "60 ft hinter Home (Backstop) bis 10 ft neben den Foul Poles; Linien weiß 3 in: Foul-Linien, Batter's Boxes 4 x 6 ft,\n"
              "Catcher's Box, Laufgasse 3 ft, Bases 18 in, Home Plate, Pitcher's Plate.  Gruppe aus Rasen, Erde und Linien.", W, H)
    # grass
    p = Part(g, PLANT, MID_FILL)
    f = Frame(p, ox * FT, oy * FT, unit=FT)
    f.M(-pr[0], pr[1]).A(0, yc, R, 180 - aR, aR).L(*prr).L(60 * s2, -60 * s2).A(0, 0, 60, -45, -135).L(-prr[0], prr[1]).L(-pr[0], pr[1])
    p.area(f.take(), comment="Rasen (Spielfeld und Foul-Gebiet)", noline=True)
    add(g, "Grass", p)
    # dirt
    p = Part(g, WOOD, MID_FILL)
    f = Frame(p, ox * FT, oy * FT, unit=FT)
    ti = 60.5 * s2 + math.sqrt((60.5 * s2) ** 2 - 60.5 ** 2 + 95 ** 2)
    ai = math.degrees(math.atan2(ti * s2 - 60.5, ti * s2))
    f.M(ti * s2, ti * s2).A(0, 60.5, 95, ai, 180 - ai).L(-13 * s2, 13 * s2).A(0, 0, 13, 135, 405).L(ti * s2, ti * s2)
    p.area(f.take(), comment="Infield (Erde) mit dem Kreis um Home", noline=True)

    def pq(a, b):
        return ((a - b) * s2, (a + b) * s2)
    bases = {"h": (0, 0), "1": (90, 0), "2": (90, 90), "3": (0, 90)}
    c = math.sqrt(13 ** 2 - 3 ** 2)
    corners = [((c, 3), (90 - c, 3), "1"), ((87, c), (87, 90 - c), "2"), ((90 - c, 87), (c, 87), "3"), ((3, 90 - c), (3, c), "h")]
    f.M(*pq(*corners[0][0]))
    for i, (a0, a1, base) in enumerate(corners):
        f.L(*pq(*a1))
        nxt = corners[(i + 1) % 4][0]
        bc = pq(*bases[base])
        p0, p1 = pq(*a1), pq(*nxt)
        g0 = math.degrees(math.atan2(p0[1] - bc[1], p0[0] - bc[0]))
        g1 = short(g0, math.degrees(math.atan2(p1[1] - bc[1], p1[0] - bc[0])))
        f.A(bc[0], bc[1], 13, g0, g1)
    p.area(f.take(), comment="Infield-Rasen (Loch), die Ecken um die Bases und Home ausgespart", noline=True)
    p.area(f.circle(0, 59, 9).take(), comment="Pitcher's Mound", noline=True)
    tw = yc * s2 + math.sqrt((yc * s2) ** 2 - yc ** 2 + (R - 15) ** 2)
    aw = math.degrees(math.atan2(tw * s2 - yc, tw * s2))
    f.M(-pr[0], pr[1]).A(0, yc, R, 180 - aR, aR).L(tw * s2, tw * s2).A(0, yc, R - 15, aw, 180 - aw).L(-pr[0], pr[1])
    p.area(f.take(), comment="Warning Track 15 ft", noline=True)
    add(g, "Dirt", p)
    # lines
    p = Part(g)
    lines_cells(p, 3 * INCH)
    f = Frame(p, ox * FT, oy * FT, unit=FT)
    f.poly([(-pr[0], pr[1]), (0, 0), pr], close=False)
    for sg in (-1, 1):
        f.poly([(sg * 1.208, -2.29), (sg * 5.208, -2.29), (sg * 5.208, 3.71), (sg * 1.208, 3.71)])
    f.poly([(-1.79, -2.29), (-1.79, -10.29), (1.79, -10.29), (1.79, -2.29)], close=False)
    f.poly([pq(45, 0), pq(45, -3), pq(90, -3)], close=False)
    p.geom(f.take(), nofill=True, comment="Foul-Linien, Batter's Boxes, Catcher's Box, Laufgasse")
    f.poly([(0, 0), (0.708, 0.708), (0.708, 1.417), (-0.708, 1.417), (-0.708, 0.708)])
    for (a0, a1, b0, b1) in ((88.5, 90, 0, 1.5), (89.25, 90.75, 89.25, 90.75), (0, 1.5, 88.5, 90)):
        f.poly([pq(a0, b0), pq(a1, b0), pq(a1, b1), pq(a0, b1)])
    f.poly([(-1, 60.5), (1, 60.5), (1, 61), (-1, 61)])
    p.geom(f.take(), nofill=True, comment="Home Plate, Bases, Pitcher's Plate")
    add(g, "Lines", p)
    return g


def cricket_field():
    W, H = 140000, 130000
    g = group("cricket_field", "Cricket field", T("Cricketfeld", "Cricket field", "Campo de críquet", "Campo da cricket", "Terrain de cricket"),
              T("Ovales Cricketfeld (ca. 140 x 130 m) mit Pitch 20,12 x 3,05 m, Creases, Spielfeldgrenze und 30-Yard-Kreis.",
                "Oval cricket field (about 140 x 130 m) with a 20.12 x 3.05 m pitch, creases, boundary and 30-yard circle.",
                "Campo de críquet ovalado (unos 140 x 130 m) con pitch de 20,12 x 3,05 m, pliegues, límite y círculo de 30 yardas.",
                "Campo da cricket ovale (circa 140 x 130 m) con pitch 20,12 x 3,05 m, crease, confine e cerchio delle 30 iarde.",
                "Terrain de cricket ovale (env. 140 x 130 m) avec pitch de 20,12 x 3,05 m, lignes, limite et cercle des 30 yards."),
              kw(FIELD_KW, "Cricket, Pitch, Wicket, ICC", "cricket, pitch, wicket, oval, ICC", "críquet, pitch, wicket", "cricket, pitch, wicket",
                 "cricket, pitch, guichet"),
              "Cricketfeld (SH-209): Rasen-Oval 140 x 130 m, Spielfeldgrenze 2,50 m innerhalb (135 x 125 m, 67,5 bzw. 62,5 m von der\n"
              "Mitte: ICC mindestens 65 yd, höchstens 90 yd); Pitch 20,12 x 3,05 m (22 yd x 10 ft, Laws of Cricket 6) quer zur\n"
              "kürzeren Achse; Creases (Law 7): Bowling Crease 2,64 m durch die Stümpfe, Popping Crease 1,22 m davor (3,66 m lang\n"
              "gezeichnet), Return Creases 1,32 m neben der Mitte bis 2,44 m hinter die Popping Crease; Fielding Circle (ICC):\n"
              "Halbkreise 30 yd um die mittleren Stümpfe, verbunden, gestrichelt (Striche 1 m alle 5 yd); Linien weiß 5 cm.  Gruppe\n"
              "aus Rasen, Pitch und Linien.", W, H)
    cx, cy = W / 2, H / 2
    p = Part(g, PLANT, MID_FILL)
    p.area([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")], comment="Rasen", noline=True)
    add(g, "Grass", p)
    p = Part(g, WOOD, MID_FILL)
    p.area(p.rect(cx - 10060, cy - 1525, cx + 10060, cy + 1525), comment="Pitch 20,12 x 3,05 m", noline=True)
    add(g, "Pitch", p)
    p = Part(g)
    lines_cells(p, 50)
    p.geom([ellipse("Width*0.5", "Height*0.5", f"Width*{n(67500 / W)}", f"Height*{n(62500 / H)}")], nofill=True, comment="Spielfeldgrenze")
    f = Frame(p, cx, cy)
    for s in (-1, 1):
        e = Frame(p, cx + s * 10060, cy, a=-s)
        e.seg(0, -1320, 0, 1320).seg(1220, -1830, 1220, 1830).seg(1220, -1320, -1220, -1320).seg(1220, 1320, -1220, 1320)
        f.rows += e.take()
    p.geom(f.take(), nofill=True, comment="Bowling, Popping und Return Creases")
    r, hs = 30 * YD, 10060
    total = 4 * hs + 2 * math.pi * r

    def at(s):
        s %= total
        if s < 2 * hs:
            return hs - s, r
        s -= 2 * hs
        if s < math.pi * r:
            a = math.pi / 2 + s / r
            return -hs + r * math.cos(a), r * math.sin(a)
        s -= math.pi * r
        if s < 2 * hs:
            return -hs + s, -r
        s -= 2 * hs
        a = -math.pi / 2 + s / r
        return hs + r * math.cos(a), r * math.sin(a)
    k = round(total / (5 * YD))
    for i in range(k):
        s = total * i / k + hs
        f.M(*at(s - 500)).L(*at(s + 500))
    p.geom(f.take(), nofill=True, comment="Fielding Circle 30 yd (gestrichelt)")
    add(g, "Lines", p)
    return g


def track(f, r, rd=(), hs=42195):
    """the closed path of a 400 m track at radius r around the field (straights 2*hs)"""
    f.Mon(-hs, 0, r, -90, rd).Lon(hs, 0, r, -90, rd).A(hs, 0, r, -90, 90, rd).Lon(-hs, 0, r, 90, rd).A(-hs, 0, r, 90, 270, rd)
    return f


def stadium():
    hs, r0, lane = 42195, 36500, 1220
    rt = r0 + 8 * lane + 1000
    ro = rt + 20000
    W, H = 2 * hs + 2 * ro, 2 * ro
    cx, cy = W / 2, H / 2
    g = group("stadium", "Stadium", T("Stadion", "Stadium", "Estadio", "Stadio", "Stade"),
              T("Stadion mit 400-m-Laufbahn (8 Bahnen) um ein Fußballfeld 105 x 68 m und Tribünen ringsum.",
                "Stadium with a 400 m running track (8 lanes) round a 105 x 68 m football pitch and stands all round.",
                "Estadio con pista de atletismo de 400 m (8 calles) alrededor de un campo de fútbol de 105 x 68 m y gradas.",
                "Stadio con pista di atletica da 400 m (8 corsie) attorno a un campo da calcio 105 x 68 m e tribune.",
                "Stade avec piste d'athlétisme de 400 m (8 couloirs) autour d'un terrain de football de 105 x 68 m et tribunes."),
              kw(FIELD_KW, "Stadion, Leichtathletik, Laufbahn, Tribüne", "stadium, athletics, running track, stands",
                 "estadio, atletismo, pista, gradas", "stadio, atletica, pista, tribune", "stade, athlétisme, piste, tribunes"),
              f"Stadion (SH-209): Deutung: Leichtathletikstadion mit 400-m-Bahn um das Fußballfeld und Tribünen; {de_m(W)} x\n"
              f"{de_m(H)} m.  Laufbahn nach World Athletics (Track and Field Facilities Manual, 400-m-Standardbahn): Geraden 84,39 m,\n"
              "Kurven r 36,50 m an der Innenkante, 8 Bahnen zu 1,22 m, Belag 1 m über Bahn 8 hinaus; Bahnlinien weiß 5 cm, Ziellinie\n"
              "am Ende der Zielgeraden (unten, gelaufen wird gegen den Uhrzeigersinn).  Innenraum Rasen mit Fußballfeld 105 x 68 m\n"
              "(IFAB, Linien 12 cm).  Tribünen 20 m tief: je drei Blöcke an den Geraden und in den Kurven, Fugen als Gänge.  Gruppe\n"
              "aus Tribünen, Laufbahn, Rasen, Bahnlinien und Spielfeldlinien.", W, H)
    p = Part(g, STONE)
    f = Frame(p, cx, cy)
    for b in (1, -1):
        e = Frame(p, cx, cy, b=b)
        for i in range(3):
            x0, x1 = -hs + 2 * hs * i / 3, -hs + 2 * hs * (i + 1) / 3
            e.M(x0, -ro, [("User.J", 0.5, 0)]).L(x1, -ro, [("User.J", -0.5, 0)]).L(x1, -rt, [("User.J", -0.5, -1)])
            e.L(x0, -rt, [("User.J", 0.5, -1)]).L(x0, -ro, [("User.J", 0.5, 0)])
            p.area(e.take(), comment="Tribünen an den Geraden, je drei Blöcke" if (b, i) == (1, 0) else None)
    for s in (1, -1):
        c = s * hs
        base = -90 if s > 0 else 90
        for i in range(3):
            a0, a1 = base + 60 * i, base + 60 * (i + 1)
            am = (a0 + a1) / 2

            def tang(a, k):
                return [("User.J", -k * math.sin(math.radians(a)), k * math.cos(math.radians(a)))]
            f.Mon(c, 0, rt, a0, [("User.J", 1)], tang(a0, 0.5)).Lon(c, 0, ro, a0, (), tang(a0, 0.5))
            f.rows.append(earcto(*f.on(c, 0, ro, a1, (), tang(a1, -0.5)), *f.on(c, 0, ro, am), "0 deg", f.ratio()))
            f.Lon(c, 0, rt, a1, [("User.J", 1)], tang(a1, -0.5))
            f.rows.append(earcto(*f.on(c, 0, rt, a0, [("User.J", 1)], tang(a0, 0.5)), *f.on(c, 0, rt, am, [("User.J", 1)]), "0 deg", f.ratio()))
            p.area(f.take(), comment="Tribünen in den Kurven, je drei Blöcke" if (s, i) == (1, 0) else None)
    add(g, "Stands", p)
    p = Part(g, BRICK, MID_FILL)
    f = Frame(p, cx, cy)
    p.area(track(f, rt).take(), comment="Laufbahn außen", noline=True)
    p.area(track(f, r0).take(), comment="Laufbahn innen (Loch)", noline=True)
    add(g, "Track", p)
    p = Part(g, PLANT, MID_FILL)
    p.area(track(Frame(p, cx, cy), r0, [("User.J", -1)]).take(), comment="Innenraum (Rasen)", noline=True)
    add(g, "Grass", p)
    p = Part(g)
    lines_cells(p, 50)
    f = Frame(p, cx, cy)
    for k in range(9):
        track(f, r0 + lane * k)
    f.seg(hs, -r0, hs, -(r0 + 8 * lane))
    p.geom(f.take(), nofill=True, comment="Innenkante, Bahnlinien und Ziellinie (weiß, 5 cm)")
    add(g, "Lane_lines", p)
    p = Part(g)
    lines_cells(p, 120)
    for rows, c in football_lines(p, cx, cy):
        p.geom(rows, nofill=True, comment=c)
    add(g, "Pitch_lines", p)
    return g


def indoor_arena():
    wall, depth = 400, 12000
    fw, fh = 46000, 26000
    W, H = fw + 2 * depth + 2 * wall, fh + 2 * depth + 2 * wall
    cx, cy = W / 2, H / 2
    g = group("indoor_arena", "Indoor arena", T("Hallenstadion", "Indoor arena", "Pabellón deportivo", "Palazzetto dello sport", "Salle omnisports"),
              T("Sporthalle mit Spielfläche 40 x 20 m (Handball, IHF), Innenraum und Rängen ringsum.",
                "Indoor arena with a 40 x 20 m playing court (handball, IHF), arena floor and tiers of seats all round.",
                "Pabellón con pista de 40 x 20 m (balonmano, IHF), suelo de juego y gradas alrededor.",
                "Palazzetto con campo da 40 x 20 m (pallamano, IHF), parterre e gradinate tutt'intorno.",
                "Salle avec terrain de 40 x 20 m (handball, IHF), aire de jeu et gradins tout autour."),
              kw(FIELD_KW, "Hallenstadion, Arena, Sporthalle, Handball", "indoor arena, sports hall, handball, stands",
                 "pabellón, balonmano, gradas", "palazzetto, pallamano, gradinate", "salle omnisports, handball, gradins"),
              f"Hallenstadion (SH-209; Visio: „Hallenstadion“): Deutung: Sporthalle/Arena mit Spielfläche 40 x 20 m und Rängen;\n"
              f"{de_m(W)} x {de_m(H)} m.  Außenwand 40 cm, Ränge 12 m tief ringsum in zwölf Blöcken (Fugen als Gänge), Innenraum\n"
              "46 x 26 m (3 m um das Feld) als Hallenboden; Handballfeld 40 x 20 m nach IHF Regel 1, Linien weiß 5 cm: Mittellinie,\n"
              "Torraumlinien 6 m (Viertelkreise um die Pfosten, verbunden durch 3 m), gestrichelte Freiwurflinien 9 m (Striche und\n"
              "Lücken 15 cm), 7-m-Linien 1 m, Torwartgrenzlinien 15 cm bei 4 m, Auswechsellinien 4,5 m neben der Mitte, Tore 3 m\n"
              "breit, 1 m tief.  Gruppe aus Wänden, Rängen, Hallenboden und Linien.", W, H)
    p = Part(g, STONE, MID_FILL)
    p.area(p.rect(0, 0, W, H), comment="Außenwand")
    p.area(p.rect(wall, wall, W - wall, H - wall), comment="Außenwand innen (Loch)")
    add(g, "Walls", p)
    p = Part(g, STONE)
    fx0, fx1, fy0, fy1 = cx - fw / 2, cx + fw / 2, cy - fh / 2, cy + fh / 2
    xs = [wall, fx0, fx0 + fw / 3, fx0 + 2 * fw / 3, fx1, W - wall]
    ys = [wall, fy0, fy1, H - wall]
    first = True
    for (r0, r1) in ((0, 1), (2, 3)):
        for c in range(5):
            p.box((xs[c], 0.5), (ys[r0], 0.5), (xs[c + 1], -0.5), (ys[r1], -0.5), comment="Ränge, zwölf Blöcke" if first else None)
            first = False
    for c in (0, 4):
        p.box((xs[c], 0.5), (ys[1], 0.5), (xs[c + 1], -0.5), (ys[2], -0.5))
    add(g, "Tiers", p)
    p = Part(g, WOOD, MID_FILL)
    p.area(p.rect(fx0, fy0, fx1, fy1), comment="Innenraum (Hallenboden)", noline=True)
    add(g, "Floor", p)
    p = Part(g)
    lines_cells(p, 50)
    f = Frame(p, cx, cy)
    hx, hy = 19975, 9975
    f.poly([(-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy)]).seg(0, -hy, 0, hy)
    for u in (-4500, 4500):
        f.seg(u, -hy - 150, u, -hy + 150)
    p.geom(f.take(), nofill=True, comment="Seiten- und Torlinien, Mittellinie, Auswechsellinien")
    r6, r9, gp = 5975, 8975, 1500
    t9 = math.asin((hy - 25 - gp) / r9)
    half = gp + r9 * t9

    def at(s):
        if abs(s) <= gp:
            return r9, s
        t = (abs(s) - gp) / r9
        return r9 * math.cos(t), math.copysign(gp + r9 * math.sin(t), s)
    for s in (-1, 1):
        e = Frame(p, cx + s * 20000, cy, a=-s)
        e.Mon(0, gp, r6, 90).A(0, gp, r6, 90, 0).L(r6, -gp).A(0, -gp, r6, 0, -90)
        k = 0
        while k * 300 + 75 <= half:
            for sg in ((1,) if k == 0 else (1, -1)):
                c = sg * k * 300
                e.M(*at(c - 75)).L(*at(c + 75))
            k += 1
        e.seg(6975, -500, 6975, 500).seg(3975, -75, 3975, 75)
        e.poly([(0, -1540), (-1000, -1540), (-1000, 1540), (0, 1540)], close=False)
        p.geom(e.take(), nofill=True, comment="Torraum, Freiwurflinie, 7-m-Linie, Torwartgrenze, Tor" if s < 0 else None)
    add(g, "Lines", p)
    return g

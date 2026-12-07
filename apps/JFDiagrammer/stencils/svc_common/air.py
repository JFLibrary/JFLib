# air.py -- (JD44) the drawings of the parts of an air handling unit after DIN EN 12792 (filter,
# heating and cooling coil, fan, damper, humidifier, silencer ...), shared by the components that
# dock into a duct of a control diagram (hvac_schematic, ducts.in_duct) and the symbols of
# hvac_equipment (a 2-D symbol on the 5 mm grid).  Not a generator itself.
#
# A drawing is a list of (rows, geometry keywords) in the box: x 0..Width along the duct (the air
# flows from left to right), y 0..Height across it; written with Width and Height, so the same rows
# serve a part whose Height is the duct's width and a symbol of its own size.  Forms after the
# figures of DIN EN 12792 as far as known without the norm's text: each is marked "Deutung" in the
# master's comment and listed for the user's check.

from ducts import LOOK, TINT, Master, LANGS, moveto, lineto, earcto, poly, rect, seg, arrow_rows

import math

R = "MIN(Width,Height)"
K = f"{R}*0.45"  # the radius of a fan's circle


def num(v):
    return f"{v:.4f}".rstrip("0").rstrip(".") or "0"


def P(ux, uy, k=K):
    """a point at (ux, uy) times k from the middle of the box (formulas)"""
    sx = "+" if ux >= 0 else "-"
    sy = "+" if uy >= 0 else "-"
    return (f"Width*0.5{sx}{k}*{num(abs(ux))}", f"Height*0.5{sy}{k}*{num(abs(uy))}")


def polar(deg, r):
    a = math.radians(deg)
    return (r * math.cos(a), r * math.sin(a))


def ring(ux, uy, r, k=K):
    """a circle row around (ux, uy) of radius r (shares of k)"""
    cx, cy = P(ux, uy, k)
    return f"Ellipse  X = {cx}; Y = {cy}; A = {cx}+{k}*{num(r)}; B = {cy}; C = {cx}; D = {cy}+{k}*{num(r)}\n"


def oval(ux, uy, rx, ry, k=K):
    cx, cy = P(ux, uy, k)
    return f"Ellipse  X = {cx}; Y = {cy}; A = {cx}+{k}*{num(rx)}; B = {cy}; C = {cx}; D = {cy}+{k}*{num(ry)}\n"


def box():
    return [(rect("0", "0", "Width", "Height"), {})]


def coil(sign):
    """heating (+) or cooling (-) coil: the box, a diagonal, the sign in the upper left triangle"""
    out = box() + [(seg("0", "0", "Width", "Height"), {"nofill": True})]
    cx, cy, h = "Width*0.27", "Height*0.73", f"{R}*0.12"
    rows = seg(f"{cx}-{h}", cy, f"{cx}+{h}", cy)
    if sign == "+":
        rows += seg(cx, f"{cy}-{h}", cx, f"{cy}+{h}")
    out.append((rows, {"nofill": True}))
    return out


def heat_cool():
    """a heating and cooling coil: + above the diagonal, - below"""
    out = box() + [(seg("0", "0", "Width", "Height"), {"nofill": True})]
    h = f"{R}*0.1"
    out.append((seg(f"Width*0.27-{h}", "Height*0.73", f"Width*0.27+{h}", "Height*0.73")
                + seg("Width*0.27", f"Height*0.73-{h}", "Width*0.27", f"Height*0.73+{h}")
                + seg(f"Width*0.73-{h}", "Height*0.27", f"Width*0.73+{h}", "Height*0.27"), {"nofill": True}))
    return out


def filt():
    """a filter: the box with the pleats as a zigzag across the duct"""
    pts = []
    k = 6
    for i in range(k + 1):
        pts.append(("Width*0.35" if i % 2 == 0 else "Width*0.65", f"Height*{i / k:.4f}".rstrip("0").rstrip(".")))
    pts[0] = ("Width*0.35", "0")
    pts[-1] = ("Width*0.35" if k % 2 == 0 else "Width*0.65", "Height")
    return box() + [([moveto(*pts[0])] + [lineto(x, y) for x, y in pts[1:]], {"nofill": True})]


def fan():
    """a fan: a circle in the duct, two lines from its left to the point on its right (the flow's way)"""
    r = f"{R}*0.45"
    circle = f"Ellipse  X = Width*0.5; Y = Height*0.5; A = Width*0.5+{r}; B = Height*0.5; C = Width*0.5; D = Height*0.5+{r}\n"
    return [([circle], {}),
            ([moveto(f"Width*0.5-{r}*0.5", f"Height*0.5+{r}*0.866"), lineto(f"Width*0.5+{r}", "Height*0.5"),
              lineto(f"Width*0.5-{r}*0.5", f"Height*0.5-{r}*0.866")], {"nofill": True})]


def fan_kinds(user="User.Kind"):
    """the fan with its kinds (0 general, 1 centrifugal, 2 propeller, 3 axial with guide vanes): the
    circle, then each kind's lines (NoFill: inside the filled circle a filled part would be a hole)"""
    circle, tri = fan()
    out = [circle, (tri[0], {"nofill": True, "noshow": f"{user}<>0", "comment": "allgemein: die Spitze in Strömungsrichtung"})]
    # centrifugal: the impeller seen along its axis, hub and eight backward curved blades
    rows = [ring(0, 0, 0.22)]
    for a in range(0, 360, 45):
        rows += [moveto(*P(*polar(a, 0.22))), earcto(*P(*polar(a + 55, 0.72)), *P(*polar(a + 22, 0.52)))]
    out.append((rows, {"nofill": True, "noshow": f"{user}<>1", "comment": "Radialventilator: Laufrad mit Schaufeln"}))
    # propeller: three blades from the hub, seen along the axis
    rows = [ring(0, 0, 0.16)]
    for a in (90, 210, 330):
        base, tip = polar(a, 0.16), polar(a, 0.86)
        nx, ny = -math.sin(math.radians(a)), math.cos(math.radians(a))
        mid = polar(a, 0.51)
        m1 = (mid[0] + nx * 0.24, mid[1] + ny * 0.24)
        m2 = (mid[0] - nx * 0.09, mid[1] - ny * 0.09)
        rows += [moveto(*P(*base)), earcto(*P(*tip), *P(*m1)), earcto(*P(*base), *P(*m2))]
    out.append((rows, {"nofill": True, "noshow": f"{user}<>2", "comment": "Propellerventilator: drei Flügel"}))
    # axial with guide vanes: the propeller from the side (hub, two blades), three guide vanes behind it
    rows = [oval(0, 0.48, 0.16, 0.36), oval(0, -0.48, 0.16, 0.36)]
    rows += [moveto(*P(-0.2, -0.13)), lineto(*P(0.24, -0.13)), lineto(*P(0.24, 0.13)), lineto(*P(-0.2, 0.13)), lineto(*P(-0.2, -0.13))]
    for yc in (0.45, 0, -0.45):
        rows += seg(*P(0.5, yc + 0.12), *P(0.66, yc - 0.12))
    out.append((rows, {"nofill": True, "noshow": f"{user}<>3", "comment": "Axialventilator: Laufrad von der Seite, Leitschaufeln dahinter"}))
    return out


def fan_housing():
    """a fan housing: the spiral casing of a centrifugal fan (its wall from the tongue once round to
    the top, growing from 0.62 to 0.95 of the circle), the outlet to the right edge, the impeller"""
    pts = []
    for i in range(11):  # 30° each, from the tongue at 60° clockwise to the top (-270°)
        f0 = 60 - 30 * i
        r = lambda f: 0.62 + 0.33 * (60 - f) / 330
        pts.append((f0, f0 - 15, f0 - 30, r(f0 - 15), r(f0 - 30)))
    tongue = polar(60, 0.62)
    rows = [moveto(*P(*tongue))]
    for f0, fm, f1, rm, r1 in pts:
        rows.append(earcto(*P(*polar(f1, r1)), *P(*polar(fm, rm))))
    top = P(0, 0.95)
    rows += [lineto("Width", top[1]), lineto("Width", P(*tongue)[1]), lineto(*P(*tongue))]
    return [(rows, {"comment": "Spiralgehäuse mit Austritt"}), ([ring(0, 0, 0.4), ring(0, 0, 0.12)], {"nofill": True, "comment": "Laufrad"})]


def mixing():
    """a mixing chamber: the box, two streams from the corners on the left meeting and going on"""
    return box() + [([moveto("0", "Height"), lineto("Width*0.55", "Height*0.5"), lineto("0", "0"), moveto("Width*0.55", "Height*0.5"),
                      lineto("Width", "Height*0.5")], {"nofill": True})]


def vav(user="User.Kind"):
    """a volume flow controller: the box with the arrow of adjustability over its middle; dual duct
    (kind 1): the inlet divided by a line"""
    shaft, head = arrow_rows(f"Width*0.5-{R}*0.35", f"Height*0.5-{R}*0.35", f"Width*0.5+{R}*0.35", f"Height*0.5+{R}*0.35", f"{R}*0.22")
    return box() + [(shaft + head, {"nofill": True, "comment": "Pfeil der Verstellbarkeit, Spitze als Umriss"}),
                    (seg("0", "Height*0.5", f"Width*0.5-{R}*0.22", "Height*0.5"), {"nofill": True, "noshow": f"{user}<>1",
                                                                                   "comment": "Zweikanal: Eintritt geteilt"})]


def flow_measure():
    """a flow measuring section: the box with a measuring grid across (a line with three measuring
    points)"""
    s = f"{R}*0.07"
    rows = seg("Width*0.5", "0", "Width*0.5", "Height")
    pts = [f"Ellipse  X = Width*0.5; Y = Height*{f}; A = Width*0.5+{s}; B = Height*{f}; C = Width*0.5; D = Height*{f}+{s}\n"
           for f in ("0.25", "0.5", "0.75")]
    return box() + [(rows + pts, {"nofill": True})]


def heat_recovery(user="User.Kind"):
    """heat recovery: plate exchanger (the box with both diagonals) or rotary wheel (the rotor from the
    side, a narrow upright ellipse on its shaft)"""
    return box() + [(seg("0", "0", "Width", "Height") + seg("0", "Height", "Width", "0"), {"nofill": True, "noshow": f"{user}<>0",
                                                                                            "comment": "Plattenwärmeübertrager"}),
                    ([f"Ellipse  X = Width*0.5; Y = Height*0.5; A = Width*0.5+{R}*0.12; B = Height*0.5; C = Width*0.5; D = Height*0.92\n"]
                     + seg(f"Width*0.5-{R}*0.3", "Height*0.5", f"Width*0.5+{R}*0.3", "Height*0.5"),
                     {"nofill": True, "noshow": f"{user}<>1", "comment": "Rotationswärmeübertrager: Rad auf der Welle"})]


def drop(cx, cy, s):
    """a drop (outline): its round part around (cx, cy) of radius s, the tip 2.2 s above"""
    return [moveto(cx, f"{cy}+{s}*2.2"), earcto(f"{cx}+{s}", cy, f"{cx}+{s}*0.72", f"{cy}+{s}*1.2"),
            earcto(f"{cx}-{s}", cy, cx, f"{cy}-{s}"), earcto(cx, f"{cy}+{s}*2.2", f"{cx}-{s}*0.72", f"{cy}+{s}*1.2")]


def dehumidifier():
    """a dehumidifier: the box, a diagonal, the minus of cooling above it and drops of condensate
    below it"""
    h = f"{R}*0.12"
    s = f"{R}*0.05"
    rows = seg(f"Width*0.27-{h}", "Height*0.73", f"Width*0.27+{h}", "Height*0.73")
    drops = drop("Width*0.6", "Height*0.18", s) + drop("Width*0.78", "Height*0.18", s) + drop("Width*0.78", "Height*0.42", s)
    return box() + [(seg("0", "0", "Width", "Height"), {"nofill": True}), (rows, {"nofill": True}),
                    (drops, {"nofill": True, "comment": "Kondensattropfen"})]


def coil_kinds(user="User.Kind"):
    """a coil with its kinds: 0 heating and cooling (+ above the diagonal, - below), 1 heating (+),
    2 cooling (- above)"""
    h = f"{R}*0.1"
    plus = seg(f"Width*0.27-{h}", "Height*0.73", f"Width*0.27+{h}", "Height*0.73") + seg("Width*0.27", f"Height*0.73-{h}", "Width*0.27", f"Height*0.73+{h}")
    return box() + [(seg("0", "0", "Width", "Height"), {"nofill": True}),
                    (plus, {"nofill": True, "noshow": f"{user}=2", "comment": "Plus: heizen"}),
                    (seg(f"Width*0.73-{h}", "Height*0.27", f"Width*0.73+{h}", "Height*0.27"), {"nofill": True, "noshow": f"{user}<>0",
                                                                                              "comment": "Minus unten: kühlen"}),
                    (seg(f"Width*0.27-{h}", "Height*0.73", f"Width*0.27+{h}", "Height*0.73"), {"nofill": True, "noshow": f"{user}<>2",
                                                                                              "comment": "Minus oben: nur kühlen"})]


def damper():
    """a damper: the blade across the duct with its pivot"""
    p = f"{R}*0.08"
    return [(seg("Width*0.25", "Height*0.1", "Width*0.75", "Height*0.9"), {"nofill": True}),
            ([f"Ellipse  X = Width*0.5; Y = Height*0.5; A = Width*0.5+{p}; B = Height*0.5; C = Width*0.5; D = Height*0.5+{p}\n"], {})]


def humidifier():
    """a humidifier: the box, a diagonal, the spray as short strokes below it"""
    rows = []
    for fx, fy in ((0.55, 0.18), (0.7, 0.18), (0.85, 0.18), (0.7, 0.36), (0.85, 0.36), (0.85, 0.54)):
        rows += seg(f"Width*{fx}", f"Height*{fy}", f"Width*{fx}", f"Height*{fy + 0.1:.2f}")
    return box() + [(seg("0", "0", "Width", "Height"), {"nofill": True}), (rows, {"nofill": True})]


def silencer():
    """a silencer: the box with its baffles as waves along the duct"""
    rows = []
    for fy in (0.3, 0.5, 0.7):
        pts = [("Width*0.1", f"Height*{fy}")]
        for i in range(1, 9):
            pts.append((f"Width*{0.1 + 0.1 * i:.1f}", f"Height*{fy + (0.06 if i % 2 else 0):.2f}"))
        rows += [moveto(*pts[0])] + [lineto(x, y) for x, y in pts[1:]]
    return box() + [(rows, {"nofill": True})]


def symbol(file, name_u, names, prompts, keywords, comment, drawing, size=(20, 20), extra=None, user="", props="", actions=""):
    """a 2-D symbol on paper (hvac_equipment) with the drawing of a part: its box on the 5 mm grid
    (US 25 mm to the inch), connection points in the middle of each edge; user / props / actions: the
    rows of a variant (ducts.choice_rows)"""
    m = Master(file, name_u, names, prompts, keywords, comment=comment, line_style="Connector", fill_style="Normal",
               text_style="Normal")
    w, h = size
    m.cells(Width=(f"{w} mm", f"{w * 0.04:g} in"), Height=(f"{h} mm", f"{h * 0.04:g} in"), **LOOK)
    m.cells(FillForegnd=f"THEMEGUARD({TINT})", FillBkgnd="FillForegnd")
    m.raw('[User]\nmsvShapeCategories: Value = "HVAC;Equipment"\n' + user)
    if props:
        m.raw("[Property]\n" + props)
    if actions:
        m.raw("[Actions]\n" + actions)
    m.connections([("0", "Height*0.5", "1", "0"), ("Width", "Height*0.5", "-1", "0"), ("Width*0.5", "0", "0", "1"),
                   ("Width*0.5", "Height", "0", "-1")])
    for rows, kw in drawing:
        m.geom(rows, **kw)
    if extra:
        extra(m)
    return m

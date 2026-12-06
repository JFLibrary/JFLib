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

from ducts import LOOK, TINT, Master, LANGS, moveto, lineto, poly, rect, seg

R = "MIN(Width,Height)"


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


def symbol(file, name_u, names, prompts, keywords, comment, drawing, size=(20, 20), extra=None):
    """a 2-D symbol on paper (hvac_equipment) with the drawing of a part: its box on the 5 mm grid
    (US 25 mm to the inch), connection points in the middle of the left and the right edge"""
    m = Master(file, name_u, names, prompts, keywords, comment=comment, line_style="Connector", fill_style="Normal",
               text_style="Normal")
    w, h = size
    m.cells(Width=(f"{w} mm", f"{w * 0.04:g} in"), Height=(f"{h} mm", f"{h * 0.04:g} in"), **LOOK)
    m.cells(FillForegnd=f"THEMEGUARD({TINT})", FillBkgnd="FillForegnd")
    m.raw('[User]\nmsvShapeCategories: Value = "HVAC;Equipment"\n')
    m.connections([("0", "Height*0.5", "1", "0"), ("Width", "Height*0.5", "-1", "0"), ("Width*0.5", "0", "0", "1"),
                   ("Width*0.5", "Height", "0", "-1")])
    for rows, kw in drawing:
        m.geom(rows, **kw)
    if extra:
        extra(m)
    return m

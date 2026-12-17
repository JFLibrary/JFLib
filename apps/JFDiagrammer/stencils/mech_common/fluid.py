# fluid.py -- (JD41) shared helpers of the fluid power tables (sym_fluid_*.py) for make_mech.py: the
# drawing elements of ISO 1219-1 (arrows of flow paths, blocked ports, actuators, springs, port
# numbers), the generator of directional control valves and the lines (working, pilot, drain,
# electric) as dynamic connectors.  Not a table itself (no SYMBOLS).
#
# Grid and sizes (stencils/README.md, "Maschinenbau (JD41)"):
# - A switching position (the square of a valve) is 20 x 20 mm; its ports lie on the 5 mm grid of
#   its lower and upper edge (x 5, 10, 15 mm from its left edge); the port lines run 5 mm on to the
#   edge of the shape's box, where the connection points are.  An actuator takes 10 mm at each end.
#   So a valve with n positions is 20 + 20 n mm wide and 30 mm high; the US measure takes 25 mm to
#   the inch (0.2 in grid).
# - Coordinates are mm in the box (x right, y up); make_pid writes them as shares of the box, so a
#   symbol scales with its shape.
# - Look as make_pid: lines from the connector list, closed bodies with the light tint, what the norm
#   draws solid in the part Ink.  Dashed lines in a symbol are strokes (geometry), so they stay
#   dashed in every design.

import math

from make_pid import T, Sym, Choice, Data, line, body, ink, rect, circle, path, arc, flat, n
from strokes import text as strokes

LINE_CAT = "Fluid;Line"

# ------------------------------------------------------------------------------- small elements


def arrowhead(tip, frm, length=2.6, width=2.0, show=None):
    """a solid arrowhead with its tip at `tip`, pointing away from `frm`"""
    dx, dy = tip[0] - frm[0], tip[1] - frm[1]
    d = math.hypot(dx, dy)
    ux, uy = dx / d, dy / d
    bx, by = tip[0] - ux * length, tip[1] - uy * length
    h = width / 2
    return ink(tip, (round(bx - uy * h, 4), round(by + ux * h, 4)), (round(bx + uy * h, 4), round(by - ux * h, 4)), show=show)


def flow(frm, tip, show=None, head=True):
    """a flow path inside a switching position: a line from `frm` to `tip` with a solid arrowhead at
    `tip` (ISO 1219-1); head=False: a plain connection"""
    if not head:
        return [line(frm, tip, show=show)]
    dx, dy = tip[0] - frm[0], tip[1] - frm[1]
    d = math.hypot(dx, dy)
    base = (round(tip[0] - dx / d * 2.2, 4), round(tip[1] - dy / d * 2.2, 4))
    return [line(frm, base, show=show), arrowhead(tip, frm, show=show)]


def block(x, y, inward, show=None, stem=4.0, bar=4.0):
    """a blocked port: a stem from the edge point (x, y) into the square (`inward` +1 up, -1 down)
    and a cross bar at its end (the T of ISO 1219-1)"""
    e = y + inward * stem
    return [line((x, y), (x, e), show=show), line((x - bar / 2, e), (x + bar / 2, e), show=show)]


def spring_zz(x0, x1, y, amp=2.0, peaks=3, show=None):
    """a spring as a zigzag from (x0, y) to (x1, y) (ISO 1219-1)"""
    pts = [(x0, y)]
    k = 2 * peaks
    for i in range(k):
        pts.append((round(x0 + (x1 - x0) * (i + 0.5) / k, 4), round(y + (amp if i % 2 == 0 else -amp), 4)))
    pts.append((x1, y))
    return line(*pts, show=show)


def spring_v(x, y0, y1, amp=2.0, peaks=3, show=None):
    """a spring as a zigzag from (x, y0) to (x, y1), upright (the spring of a pressure valve)"""
    pts = [(x, y0)]
    k = 2 * peaks
    for i in range(k):
        pts.append((round(x + (amp if i % 2 == 0 else -amp), 4), round(y0 + (y1 - y0) * (i + 0.5) / k, 4)))
    pts.append((x, y1))
    return line(*pts, show=show)


def triangle_line(tip, base_mid, width, show=None):
    """the outline of a triangle (tip, middle of the base, width): a hollow triangle inside a
    tinted body, without a second fill (Visio fills one shape's figures by the even-odd rule)"""
    dx, dy = tip[0] - base_mid[0], tip[1] - base_mid[1]
    d = math.hypot(dx, dy)
    ux, uy = dx / d, dy / d
    h = width / 2
    a = (round(base_mid[0] - uy * h, 4), round(base_mid[1] + ux * h, 4))
    b = (round(base_mid[0] + uy * h, 4), round(base_mid[1] - ux * h, 4))
    return line(tip, a, b, tip, show=show)


def energy_mark(tip, base_mid, width, show=None, medium="User.Medium"):
    """an energy triangle inside a body after the choice Medium: an outline (0, pneumatic) or solid
    in the part Ink (1, hydraulic)"""
    s0 = f"{medium}=0" if show is None else f"AND({show},{medium}=0)"
    s1 = f"{medium}=1" if show is None else f"AND({show},{medium}=1)"
    return [triangle_line(tip, base_mid, width, show=s0), triangle_to(tip, base_mid, width, solid=True, show=s1)]


def orifice(cx, cy, show=None, vertical=False):
    """an orifice (Blende, nearly independent of viscosity, ISO 1219-1) on the line y = cy (or the
    line x = cx with vertical=True): two V pointing at the line from both sides"""
    if vertical:
        return [line((cx - 2.5, cy + 2.0), (cx - 0.8, cy), (cx - 2.5, cy - 2.0), show=show),
                line((cx + 2.5, cy + 2.0), (cx + 0.8, cy), (cx + 2.5, cy - 2.0), show=show)]
    return [line((cx - 2.0, cy + 2.5), (cx, cy + 0.8), (cx + 2.0, cy + 2.5), show=show),
            line((cx - 2.0, cy - 2.5), (cx, cy - 0.8), (cx + 2.0, cy - 2.5), show=show)]


def dashdot(p0, p1, dash=3.0, gap=1.0, dot=0.4, show=None):
    """a dash-dot line (the outline of an assembly, ISO 1219-1) as strokes"""
    dx, dy = p1[0] - p0[0], p1[1] - p0[1]
    d = math.hypot(dx, dy)
    if d < 1e-9:
        return None
    ux, uy = dx / d, dy / d
    unit = dash + gap + dot + gap
    k = max(1, int((d - dash) // unit))
    stretch = (d - dash) / (k * unit) if k else 1.0
    segs = []
    t = 0.0
    for i in range(k + 1):
        a = (p0[0] + ux * t, p0[1] + uy * t)
        b = (p0[0] + ux * (t + dash * stretch), p0[1] + uy * (t + dash * stretch))
        segs += [("M", round(a[0], 4), round(a[1], 4)), ("L", round(b[0], 4), round(b[1], 4))]
        if i < k:
            c = t + (dash + gap) * stretch
            a = (p0[0] + ux * c, p0[1] + uy * c)
            b = (p0[0] + ux * (c + dot * stretch), p0[1] + uy * (c + dot * stretch))
            segs += [("M", round(a[0], 4), round(a[1], 4)), ("L", round(b[0], 4), round(b[1], 4))]
        t += unit * stretch
    return path(segs, show=show)


def dashdot_rect(x0, y0, x1, y1, show=None):
    """the dash-dot frame of an assembly (a service unit, a valve block)"""
    return [dashdot((x0, y0), (x1, y0), show=show), dashdot((x1, y0), (x1, y1), show=show),
            dashdot((x1, y1), (x0, y1), show=show), dashdot((x0, y1), (x0, y0), show=show)]


def dashed(p0, p1, dash=1.6, gap=1.0, show=None):
    """a dashed straight line (a pilot or drain line inside a symbol) as strokes"""
    dx, dy = p1[0] - p0[0], p1[1] - p0[1]
    d = math.hypot(dx, dy)
    if d < 1e-9:
        return None
    ux, uy = dx / d, dy / d
    k = max(1, int((d + gap) // (dash + gap)))
    g = (d - k * dash) / (k - 1) if k > 1 else 0.0
    segs = []
    t = 0.0
    for _ in range(k):
        a = (p0[0] + ux * t, p0[1] + uy * t)
        b = (p0[0] + ux * (t + dash), p0[1] + uy * (t + dash))
        segs += [("M", round(a[0], 4), round(a[1], 4)), ("L", round(b[0], 4), round(b[1], 4))]
        t += dash + g
    return path(segs, show=show)


def triangle(cx, cy, size, up=True, solid=False, show=None):
    """an equilateral triangle (the energy triangle of ISO 1219-1: solid = hydraulic, hollow =
    pneumatic), centred on (cx, cy), its tip up (or down)"""
    h = size * math.sqrt(3) / 2
    s = 1 if up else -1
    pts = [(round(cx - size / 2, 4), round(cy - s * h / 3, 4)), (round(cx + size / 2, 4), round(cy - s * h / 3, 4)),
           (round(cx, 4), round(cy + s * 2 * h / 3, 4))]
    return ink(*pts, show=show) if solid else body(*pts, show=show)


def triangle_to(tip, base_mid, width, solid=False, show=None):
    """a triangle with its tip at `tip` and the middle of its base at `base_mid`"""
    dx, dy = tip[0] - base_mid[0], tip[1] - base_mid[1]
    d = math.hypot(dx, dy)
    ux, uy = dx / d, dy / d
    h = width / 2
    pts = [tip, (round(base_mid[0] - uy * h, 4), round(base_mid[1] + ux * h, 4)), (round(base_mid[0] + uy * h, 4), round(base_mid[1] - ux * h, 4))]
    return ink(*pts, show=show) if solid else body(*pts, show=show)


def digits(s, x, y, h=2.0, align="l", show=None):
    """port numbers and letters as strokes (strokes.py): cap height h mm, (x, y) the middle of the
    capitals' left edge (align "l"), middle ("c") or right edge ("r")"""
    return strokes(s, x, y, h, align, show=show)


def adjustable(x0, y0, x1, y1, show=None):
    """the oblique arrow across a symbol: adjustable (ISO 1219-1)"""
    return flow((x0, y0), (x1, y1), show=show)


# ------------------------------------------------------------------------------- actuators
# An actuator is drawn at the left end of a valve: its slot is x 0 .. 10 mm, the valve's side at
# x = 10, its axis at y = cy.  The right end is the mirror image (mirror()).  `kind` keys:

ACTUATOR_NAMES = [
    ("none", T("Keine", "None", "Ninguno", "Nessuno", "Aucun")),
    ("spring", T("Feder", "Spring", "Resorte", "Molla", "Ressort")),
    ("solenoid", T("Elektromagnet", "Solenoid", "Electroimán", "Elettromagnete", "Électroaimant")),
    ("solenoid_spring", T("Elektromagnet und Feder", "Solenoid and spring", "Electroimán y resorte", "Elettromagnete e molla",
                          "Électroaimant et ressort")),
    ("pilot", T("Steuerdruck", "Pilot pressure", "Presión de pilotaje", "Pressione di pilotaggio", "Pression de pilotage")),
    ("pilot_spring", T("Steuerdruck und Feder", "Pilot pressure and spring", "Presión de pilotaje y resorte",
                       "Pressione di pilotaggio e molla", "Pression de pilotage et ressort")),
    ("solenoid_pilot", T("Elektromagnet, vorgesteuert", "Solenoid, pilot operated", "Electroimán, pilotado",
                         "Elettromagnete, pilotato", "Électroaimant, piloté")),
    ("manual", T("Muskelkraft", "Manual", "Manual", "Manuale", "Manuel")),
    ("button", T("Druckknopf", "Push button", "Pulsador", "Pulsante", "Bouton-poussoir")),
    ("lever", T("Hebel", "Lever", "Palanca", "Leva", "Levier")),
    ("pedal", T("Pedal", "Pedal", "Pedal", "Pedale", "Pédale")),
    ("plunger", T("Stößel", "Plunger", "Empujador", "Tastatore", "Poussoir")),
    ("roller", T("Rolle", "Roller", "Rodillo", "Rullo", "Galet")),
]
ACT_KEYS = [k for k, _ in ACTUATOR_NAMES]


def act_index(key):
    return ACT_KEYS.index(key)


def _spring(cy, show):
    return [spring_zz(10, 2.5, cy, 2.2, 3, show=show)]


def _solenoid(cy, x0, show):
    # a narrow rectangle at the valve's side with the oblique stroke of the winding (ISO 1219-1)
    return [rect(x0, cy - 4, x0 + 4, cy + 4, show=show), line((x0, cy - 4), (x0 + 4, cy + 4), show=show)]


def _pilot(cy, x0, show):
    # pilot pressure: a small rectangle with the energy triangle pointing at the valve (an outline:
    # no second fill inside the rectangle); the pilot line arrives from outside
    return [rect(x0, cy - 4, x0 + 5, cy + 4, show=show), triangle_line((x0 + 4.2, cy), (x0 + 1.0, cy), 4.0, show=show)]


def actuator(kind, cy, show):
    """the drawing of one actuator at the left end, axis y = cy"""
    if kind == "none":
        return []
    if kind == "spring":
        return _spring(cy, show)
    if kind == "solenoid":
        return _solenoid(cy, 6, show)
    if kind == "pilot":
        return [line((0, cy), (5, cy), show=show)] + _pilot(cy, 5, show)
    if kind == "solenoid_pilot":
        return _solenoid(cy, 1, show) + _pilot(cy, 5, show)
    if kind == "manual":
        # muscular operation in general: a stem with a cross bar
        return [line((10, cy), (4, cy), show=show), line((4, cy - 3.5), (4, cy + 3.5), show=show)]
    if kind == "button":
        # push button: a stem with a half circle
        return [line((10, cy), (5, cy), show=show), path([("M", 5, cy - 3.5), ("A", 5, cy + 3.5, 1.5, cy)], show=show)]
    if kind == "lever":
        # lever: a stem with the lever turned up
        return [line((10, cy), (6, cy), (2.5, cy + 4), show=show), circle(2.5, cy + 4, 0.8, kind="line", show=show)]
    if kind == "pedal":
        # pedal: a stem with the foot plate
        return [line((10, cy), (6, cy), show=show), line((7.5, cy - 3.5), (3, cy + 1.5), show=show)]
    if kind == "plunger":
        # plunger: a stem with a short wide head
        return [line((10, cy), (5, cy), show=show), line((5, cy - 2), (5, cy + 2), (3.5, cy + 2), (3.5, cy - 2), (5, cy - 2), show=show)]
    if kind == "roller":
        # roller: a stem with a roller
        return [line((10, cy), (6, cy), show=show), circle(4, cy, 2, kind="line", show=show)]
    raise SystemExit(f"fluid: unbekannte Betätigung {kind}")


def actuator_with(kind, show, mid=15.0):
    """an actuator choice as drawn: alone on the axis; with a spring the spring above, the other below"""
    if kind.endswith("_spring"):
        other = kind[:-7]
        return _spring(mid + 5, show) + actuator(other, mid - 5, show)
    return actuator(kind, mid, show)


def mirror(items, w):
    """items drawn for the left end, mirrored to the right end of a box `w` mm wide"""
    out = []
    for it in flat(items):
        fig = it.fig
        if isinstance(fig, tuple) and fig[0] == "circle":
            _, cx, cy, r = fig
            out.append(type(it)(it.kind, ("circle", round(w - cx, 4), cy, r), it.show))
            continue
        segs = []
        for s in fig.segs:
            if s[0] in ("M", "L"):
                segs.append((s[0], round(w - s[1], 4), s[2]))
            elif s[0] == "A":
                segs.append(("A", round(w - s[1], 4), s[2], round(w - s[3], 4), s[4]))
            elif s[0] == "E":
                segs.append(("E", round(w - s[1], 4), s[2], round(w - s[3], 4), s[4], s[5]))
        out.append(type(it)(it.kind, type(fig)(segs, fig.closed), it.show))
    return out


def shift(items, dx=0.0, dy=0.0):
    """items moved by (dx, dy) mm"""
    out = []
    for it in flat(items):
        fig = it.fig
        if isinstance(fig, tuple) and fig[0] == "circle":
            _, cx, cy, r = fig
            out.append(type(it)(it.kind, ("circle", round(cx + dx, 4), round(cy + dy, 4), r), it.show))
            continue
        if isinstance(fig, tuple) and fig[0] == "ellipse":
            _, cx, cy, rx, ry = fig
            out.append(type(it)(it.kind, ("ellipse", round(cx + dx, 4), round(cy + dy, 4), rx, ry), it.show))
            continue
        segs = []
        for s in fig.segs:
            if s[0] in ("M", "L"):
                segs.append((s[0], round(s[1] + dx, 4), round(s[2] + dy, 4)))
            elif s[0] == "A":
                segs.append(("A", round(s[1] + dx, 4), round(s[2] + dy, 4), round(s[3] + dx, 4), round(s[4] + dy, 4)))
            elif s[0] == "E":
                segs.append(("E", round(s[1] + dx, 4), round(s[2] + dy, 4), round(s[3] + dx, 4), round(s[4] + dy, 4), s[5]))
        out.append(type(it)(it.kind, type(fig)(segs, fig.closed), it.show))
    return out


def with_show(items, show):
    """items with a condition (and-ed with their own)"""
    out = []
    for it in flat(items):
        s = show if it.show is None else (it.show if show is None else f"AND({show},{it.show})")
        out.append(type(it)(it.kind, it.fig, s))
    return out


# ------------------------------------------------------------------------------- directional valves
# Ports of a switching position, by the number of ports: (x in the square, edge "b"/"t", number)

PORTS = {
    2: [(10, "b", "1"), (10, "t", "2")],
    3: [(5, "b", "1"), (15, "b", "3"), (5, "t", "2")],
    4: [(5, "b", "1"), (15, "b", "3"), (5, "t", "4"), (15, "t", "2")],
    5: [(10, "b", "1"), (5, "b", "5"), (15, "b", "3"), (5, "t", "4"), (15, "t", "2")],
}


def port_xy(px, edge):
    return (px, 5.0 if edge == "b" else 25.0)


def position(spec, show=None):
    """the inside of one switching position from a spec: a list of ("a", from, to) (flow arrow),
    ("c", from, to) (connection without arrow), ("x", port) (blocked), ("j", [ports]) (ports joined
    by lines through the middle: an open centre); a port is (x, "b"|"t") in a square at x 0 .. 20"""
    out = []
    for el in spec:
        if el[0] == "a":
            out += flow(port_xy(*el[1]), port_xy(*el[2]), show=show)
        elif el[0] == "c":
            out += flow(port_xy(*el[1]), port_xy(*el[2]), show=show, head=False)
        elif el[0] == "x":
            x, e = el[1]
            out += block(x, 5.0 if e == "b" else 25.0, 1 if e == "b" else -1, show=show)
        elif el[0] == "j":
            pts = [port_xy(*p) for p in el[1]]
            ys = 15.0
            xs = sorted(p[0] for p in pts)
            for p in pts:
                out.append(line(p, (p[0], ys), show=show))
            if len(xs) > 1:
                out.append(line((xs[0], ys), (xs[-1], ys), show=show))
            # a dot where three or more lines meet (a junction inside the square, ISO 1219-1)
            for x in sorted(set(xs)):
                k = xs.count(x) + (2 if xs[0] < x < xs[-1] else (1 if len(set(xs)) > 1 else 0))
                if k >= 3:
                    out.append(circle(x, ys, 0.8, kind="ink", show=show))
        else:
            raise SystemExit(f"fluid: unbekanntes Element {el}")
    return out


def at(items, i):
    """items of a square moved to switching position i (the squares start at x = 10)"""
    return shift(items, 10 + 20 * i, 0)


MENU_LEFT = T("Betätigung links", "Left actuator", "Accionamiento izquierdo", "Comando sinistro", "Commande gauche")
MENU_RIGHT = T("Betätigung rechts", "Right actuator", "Accionamiento derecho", "Comando destro", "Commande droite")
PROMPT_LEFT = T("Wie das Ventil links betätigt wird (ISO 1219-1)", "How the valve is operated at its left end (ISO 1219-1)",
                "Cómo se acciona la válvula por la izquierda (ISO 1219-1)", "Come si comanda la valvola a sinistra (ISO 1219-1)",
                "Comment le distributeur est commandé à gauche (ISO 1219-1)")
PROMPT_RIGHT = T("Wie das Ventil rechts betätigt wird (ISO 1219-1)", "How the valve is operated at its right end (ISO 1219-1)",
                 "Cómo se acciona la válvula por la derecha (ISO 1219-1)", "Come si comanda la valvola a destra (ISO 1219-1)",
                 "Comment le distributeur est commandé à droite (ISO 1219-1)")
NUMBERS = Choice("Numbers", T("Anschlussnummern", "Port numbers", "Números de conexión", "Numeri delle connessioni", "Numéros des orifices"),
                 T("Ja: die Nummern der Anschlüsse nach ISO 5599-3 stehen an den Anschlüssen",
                   "Yes: the port numbers to ISO 5599-3 stand at the ports",
                   "Sí: los números de conexión según ISO 5599-3 figuran junto a las conexiones",
                   "Sì: i numeri delle connessioni secondo ISO 5599-3 sono accanto alle connessioni",
                   "Oui : les numéros d'orifice selon l'ISO 5599-3 figurent aux orifices"),
                 None, 1, T("Anschlussnummern zeigen", "Show port numbers", "Mostrar números de conexión", "Mostra numeri delle connessioni",
                            "Afficher les numéros d'orifice"))

PILOT_KINDS = ("pilot", "pilot_spring", "solenoid_pilot")


def actuator_choices(left, right, keys=None):
    """the two actuator choices (Prop.ActLeft, Prop.ActRight) over the actuator keys `keys` (default
    all), preset to `left` and `right`"""
    keys = keys or ACT_KEYS
    opts = [dict(ACTUATOR_NAMES)[k] for k in keys]
    return (Choice("ActLeft", MENU_LEFT, PROMPT_LEFT, opts, keys.index(left)),
            Choice("ActRight", MENU_RIGHT, PROMPT_RIGHT, opts, keys.index(right)), keys)


def valve(nameu, file, names, desc, keywords, npos, nports, positions, rest, left, right, pilots, comment,
          state=None, keys=None, inline=False, text="left"):
    """a directional control valve: `npos` switching positions of 20 mm, `nports` ports on the rest
    position `rest` (index), `positions[i]` the spec of position i (see position()), or a list of
    specs, one per option of the Choice `state` (the rest or the centre position chosen in the context
    menu); `left`, `right`: the preset actuators; `pilots`: the numbers of the pilot ports at the
    left and right end ("14", "12")"""
    w = 20 + 20 * npos
    h = 30
    ch_l, ch_r, keys = actuator_choices(left, right, keys)
    draw = []
    # the switching positions: tinted squares
    for i in range(npos):
        draw.append(rect(10 + 20 * i, 5, 30 + 20 * i, 25))
    for i in range(npos):
        spec = positions[i]
        if spec and isinstance(spec[0], list):
            for k, one in enumerate(spec):
                draw += at(position(one, show=f"User.{state.name}={k}"), i)
        else:
            draw += at(position(spec), i)
    # port lines from the rest position to the box's edge, and the connection points
    pins = []
    x0 = 10 + 20 * rest
    order = sorted(PORTS[nports], key=lambda p: int(p[2]))
    for px, e, num in order:
        x = x0 + px
        if e == "b":
            draw.append(line((x, 0), (x, 5)))
            pins.append((x, 0, "D"))
            draw += digits(num, x + 1.2, 2.5, show="User.Numbers=1")
        else:
            draw.append(line((x, 25), (x, 30)))
            pins.append((x, 30, "U"))
            draw += digits(num, x + 1.2, 27.5, show="User.Numbers=1")
    # actuators: each choice drawn at both ends
    for k, key in enumerate(keys):
        draw += actuator_with(key, f"User.ActLeft={k}")
        draw += mirror(actuator_with(key, f"User.ActRight={k}"), w)
    # pilot ports at both ends (glue the pilot line there): on the axis of a pilot actuator, 5 mm
    # lower with a spring above it; their numbers with pilot actuators
    for k, key in enumerate(keys):
        if key in ("pilot", "pilot_spring"):
            cy = 10.0 if key.endswith("_spring") else 15.0
            draw += digits(pilots[0], 0.5, cy - 2.4, h=1.8, show=f"AND(User.Numbers=1,User.ActLeft={k})")
            draw += digits(pilots[1], w - 0.5, cy - 2.4, h=1.8, align="r", show=f"AND(User.Numbers=1,User.ActRight={k})")
    ps = [k for k, key in enumerate(keys) if key == "pilot_spring"]
    lo = lambda side: ("IF(" + ",".join(f"User.{side}={k}" for k in ps) + ",Height*(1/3),Height*0.5)") if ps else "Height*0.5"  # noqa: E731
    pins.append(("raw", "0", lo("ActLeft"), 1, 0))
    pins.append(("raw", "Width", lo("ActRight"), -1, 0))
    choices = [ch_l, ch_r]
    if state is not None:
        choices.insert(0, state)
    choices.append(NUMBERS)
    s = Sym(nameu, file, w, h, names, desc, keywords, pins, draw, text=text, choices=choices, comment=comment,
            categories="Fluid;Valve", objtype=1)
    if inline:
        s.kind = "inline"
    return s


# ------------------------------------------------------------------------------- lines

FLOW = Choice(
    "Flow", T("Strömungsrichtung", "Flow direction", "Sentido del flujo", "Direzione del flusso", "Sens d'écoulement"),
    T("Ein Pfeil der Strömungsrichtung: ohne, am Ende oder am Anfang der Leitung",
      "A flow arrow: none, at the end or at the start of the line",
      "Una flecha del flujo: ninguna, al final o al principio de la línea",
      "Una freccia del flusso: nessuna, alla fine o all'inizio della linea",
      "Une flèche d'écoulement : aucune, à la fin ou au début de la ligne"),
    [T("Ohne Pfeil", "No arrow", "Sin flecha", "Senza freccia", "Sans flèche"),
     T("Pfeil am Ende", "Arrow at the end", "Flecha al final", "Freccia alla fine", "Flèche à la fin"),
     T("Pfeil am Anfang", "Arrow at the start", "Flecha al principio", "Freccia all'inizio", "Flèche au début")],
    0,
)
ARROWS = ["BeginArrow = IF(User.Flow=2,4,0)", "EndArrow = IF(User.Flow=1,4,0)", "BeginArrowSize = 2", "EndArrowSize = 2"]


def fluid_line(nameu, file, names, desc, keywords, comment, pat=None, splittable=True):
    """a line of a circuit diagram: a dynamic connector in the symbols' line whose ends glue to the
    ports; with `pat` dashed by a pattern master (USE), as JD38's signal lines; splittable: valves
    dropped on it sit in it"""
    extra = list(ARROWS)
    if pat:
        extra = [f'LinePattern = USE("{pat}")'] + extra
    s = Sym(nameu, file, 0, 0, names, desc, keywords, [], [], kind="pipe" if splittable else "signal", choices=[FLOW],
            extra_shape=extra, categories=LINE_CAT, comment=comment)
    return s


def pattern(nameu, file, w, draw, names, comment):
    """a line pattern master (hidden): one tile, x along the line, the line on y = 2 (Height 4 mm)"""
    return Sym(nameu, file, w, 4, names,
               T("Linienmuster", "Line pattern", "Patrón de línea", "Motivo di linea", "Motif de ligne"),
               None, [], draw, kind="pattern", comment=comment)


# ------------------------------------------------------------------------------- texts used often

MEDIUM = Choice("Medium", T("Medium", "Medium", "Fluido", "Fluido", "Fluide"),
                T("Hydraulisch (volles Dreieck) oder pneumatisch (hohles Dreieck), ISO 1219-1",
                  "Hydraulic (solid triangle) or pneumatic (hollow triangle), ISO 1219-1",
                  "Hidráulico (triángulo lleno) o neumático (triángulo hueco), ISO 1219-1",
                  "Idraulico (triangolo pieno) o pneumatico (triangolo vuoto), ISO 1219-1",
                  "Hydraulique (triangle plein) ou pneumatique (triangle creux), ISO 1219-1"),
                [T("Pneumatisch", "Pneumatic", "Neumático", "Pneumatico", "Pneumatique"),
                 T("Hydraulisch", "Hydraulic", "Hidráulico", "Idraulico", "Hydraulique")], 0)


def inline_pins(w, h):
    """inlet left, outlet right on the middle line (inline parts: the first two points)"""
    return [(0, h / 2, "L"), (w, h / 2, "R")]


__all__ = [n]

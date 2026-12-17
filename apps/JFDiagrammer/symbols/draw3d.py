#!/usr/bin/env python3
# draw3d.py -- (JD37) helpers for the 3-D symbols (network3d/ and JFDiagrammer's 3-D stencils): the
# oblique view, the tone roles and their colours, the SVG frame.  A drawing script imports it and
# writes plain SVG files; the SVG files are the source both apps read (README: network3d/).
#
#   from draw3d import svg, box, prism, ellipse, rect, poly, path, line, circle
#   open("x.svg", "w").write(svg("Router, 3-D: ...", box(6, 22, 44, 14) + rect(...)))
#
# The view: the front face true to shape, the depth up and to the right at 45 degrees (D = 8 units
# of the 64 x 48 grid by default); light from the upper left: top face light, front middle, right
# face dark.  The roles (class and colour; JFDiagrammer writes each colour as a tone of the shape's
# fill, stencils/README: Farben der Grafik aus Formeln; JFNetworker colours by class):

ROLES = {
    "ink": "#2E343B",     # outline, fixed
    "screen": "#ECF0F5",  # screens, labels, light marks (tone 226 of 240)
    "top": "#D8E1EA",     # top faces (212)
    "front": "#ACBFD3",   # front faces (180)
    "side": "#6C8EB1",    # right faces (134)
    "deep": "#415D7A",    # slots, ports, dark marks (88)
    "ok": "#3C9A5F",      # status lights, fixed
}

D = 8


def fmt(v):
    r = round(v, 2)
    return str(int(r)) if r == int(r) else ("%.2f" % r).rstrip("0").rstrip(".")


def pts(points):
    return " ".join(f"{fmt(x)},{fmt(y)}" for x, y in points)


def svg(title, body):
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 48" width="256" height="192"\n'
            '     fill="none" stroke="#2E343B" stroke-width="1" stroke-linejoin="round" stroke-linecap="round">\n'
            f"  <title>{title}</title>\n" + body + "</svg>\n")


def poly(points, role, stroke=True, width=None):
    s = "" if stroke else ' stroke="none"'
    w = f' stroke-width="{fmt(width)}"' if width else ""
    return f'  <polygon class="{role}" points="{pts(points)}" fill="{ROLES[role]}"{s}{w}/>\n'


def rect(x, y, w, h, role, stroke=True, rx=0, width=None):
    s = "" if stroke else ' stroke="none"'
    r = f' rx="{fmt(rx)}"' if rx else ""
    sw = f' stroke-width="{fmt(width)}"' if width else ""
    return f'  <rect class="{role}" x="{fmt(x)}" y="{fmt(y)}" width="{fmt(w)}" height="{fmt(h)}"{r} fill="{ROLES[role]}"{s}{sw}/>\n'


def circle(cx, cy, r, role, stroke=True, width=None):
    s = "" if stroke else ' stroke="none"'
    sw = f' stroke-width="{fmt(width)}"' if width else ""
    return f'  <circle class="{role}" cx="{fmt(cx)}" cy="{fmt(cy)}" r="{fmt(r)}" fill="{ROLES[role]}"{s}{sw}/>\n'


def ellipse(cx, cy, rx, ry, role, stroke=True):
    s = "" if stroke else ' stroke="none"'
    return f'  <ellipse class="{role}" cx="{fmt(cx)}" cy="{fmt(cy)}" rx="{fmt(rx)}" ry="{fmt(ry)}" fill="{ROLES[role]}"{s}/>\n'


def path(d, role, stroke=True, width=None, fill=True):
    s = "" if stroke else ' stroke="none"'
    sw = f' stroke-width="{fmt(width)}"' if width else ""
    f = f' fill="{ROLES[role]}"' if fill else ""
    c = role if fill else "ink"
    return f'  <path class="{c}" d="{d}"{f}{s}{sw}/>\n'


def line(points, role="ink", width=None):
    """an open line in a role's colour (no fill)"""
    sw = f' stroke-width="{fmt(width)}"' if width else ""
    col = "" if role == "ink" else f' stroke="{ROLES[role]}"'
    return f'  <polyline class="{role}" points="{pts(points)}"{col}{sw}/>\n'


def box(x, y, w, h, d=D, top="top", front="front", side="side"):
    """a box: front face x, y, w, h (y down), depth d up and to the right; top, right, front"""
    out = poly([(x, y), (x + w, y), (x + w + d, y - d), (x + d, y - d)], top)
    out += poly([(x + w, y), (x + w + d, y - d), (x + w + d, y + h - d), (x + w, y + h)], side)
    out += rect(x, y, w, h, front)
    return out


def prism(front, d=D, faces=None):
    """a body from a convex front polygon (clockwise in SVG's y-down view): the faces of the edges
    that look up or right (their outward normal against the depth), then the front"""
    n = len(front)
    out = ""
    for k in range(n):
        (x0, y0), (x1, y1) = front[k], front[(k + 1) % n]
        # outward normal of a clockwise polygon in y-down coordinates: (dy, -dx) turned; visible when
        # it points along (d, -d)
        nx, ny = (y1 - y0), -(x1 - x0)
        if nx * d + ny * (-d) <= 0:
            continue
        role = (faces or {}).get(k) or ("top" if ny < 0 and abs(ny) >= abs(nx) else "side")
        out += poly([(x0, y0), (x1, y1), (x1 + d, y1 - d), (x0 + d, y0 - d)], role)
    return out + poly(front, "front")

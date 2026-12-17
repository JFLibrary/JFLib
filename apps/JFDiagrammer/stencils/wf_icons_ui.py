#!/usr/bin/env python3
# wf_icons_ui.py -- (JD39) the UI icons of the wireframes (SH-228 Allgemeine Symbole): 79 icons in
# Visio's order.  Own drawings of commonly used motifs, nothing from Visio's stencils; the grid, the
# strokes and the helpers: wf_icons.py.  Used by make_wireframe.py (masters(folder)).
#
# Every icon is a line drawing on the 24 grid (2 units margin, strokes 1.5 with round caps); only
# small parts are filled (dots, a badge, a day of the calendar), and no two filled parts overlap
# (Visio fills even-odd).  Motifs drawn upright and turned (wrench, paper clip, pin, brush) use a
# rotate() about the middle of the grid.
#
# A row: (file, NameU, names, keywords, motif (German, for the comment), Visio's name, svg).

import math

from wf_common import T
from wf_icons import svg, g, path, circ, gear, icon_master, FAMILY, FILL


# ------------------------------------------------------------------------------- drawing helpers

def f(v):
    """a coordinate: at most two decimals, no trailing zeros"""
    s = f"{v:.2f}".rstrip("0").rstrip(".")
    return "0" if s == "-0" else s


def on(cx, cy, r, deg):
    """the point of a circle at deg degrees (clockwise from +x on the screen, y down)"""
    a = math.radians(deg)
    return cx + r * math.cos(a), cy + r * math.sin(a)


def arc(cx, cy, r, a0, a1):
    """a circular arc from a0 to a1 degrees (a1 > a0: clockwise on the screen)"""
    x0, y0 = on(cx, cy, r, a0)
    x1, y1 = on(cx, cy, r, a1)
    large = 1 if abs(a1 - a0) > 180 else 0
    sweep = 1 if a1 > a0 else 0
    return f"M{f(x0)} {f(y0)} A{f(r)} {f(r)} 0 {large} {sweep} {f(x1)} {f(y1)}"


def head(x, y, dx, dy, s=4.0):
    """an open arrowhead: two strokes of length s at 45 degrees, the tip at (x, y), pointing along
    (dx, dy)"""
    n = math.hypot(dx, dy)
    bx, by = -dx / n, -dy / n
    c = math.cos(math.radians(45))
    a1 = (x + s * (bx * c - by * c), y + s * (bx * c + by * c))
    a2 = (x + s * (bx * c + by * c), y + s * (-bx * c + by * c))
    return f"M{f(a1[0])} {f(a1[1])} L{f(x)} {f(y)} L{f(a2[0])} {f(a2[1])}"


def arc_arrow(cx, cy, r, a0, a1, s=4.0, at_start=False):
    """an arc with an arrowhead at its end (or at its start, pointing backwards)"""
    d = arc(cx, cy, r, a0, a1)
    sign = 1 if a1 > a0 else -1
    if at_start:
        a, sign = a0, -sign
    else:
        a = a1
    x, y = on(cx, cy, r, a)
    t = math.radians(a)
    return path(d) + path(head(x, y, -math.sin(t) * sign, math.cos(t) * sign, s))


def star(cx, cy, ro, ri):
    """a five-pointed star, one point up"""
    pts = []
    for k in range(10):
        r = ro if k % 2 == 0 else ri
        pts.append(on(cx, cy, r, -90 + 36 * k))
    return "M" + " L".join(f"{f(x)} {f(y)}" for x, y in pts) + " Z"


def rect(x, y, w, h, rx=None, attrs=None):
    r = f' rx="{f(rx)}"' if rx else ""
    a = f" {attrs}" if attrs else ""
    return f'<rect x="{f(x)}" y="{f(y)}" width="{f(w)}" height="{f(h)}"{r}{a}/>'


def turn(body, deg):
    """body turned by deg degrees about the middle of the grid"""
    return f'<g transform="rotate({deg} 12 12)">\n{body}\n</g>'


def dot(cx, cy, r=1.1):
    """a small filled dot"""
    return circ(cx, cy, r, FILL)


def lens(sign):
    """the magnifier of Suchen, Vergrößern, Verkleinern: the glass and the handle"""
    return circ(10.5, 10.5, 6.5) + path("M15.3 15.3 L20.5 20.5") + (path(sign) if sign else "")


def calendar(inner=""):
    """the calendar page: frame, header line and the two rings"""
    return path("M3.5 5.5 H20.5 V20.5 H3.5 Z") + path("M3.5 9.5 H20.5") + path("M8 3 V7 M16 3 V7") + inner


SHIELD = "M12 2.5 L19.5 5.2 V11 C19.5 15.8 16.4 19.4 12 21.5 C7.6 19.4 4.5 15.8 4.5 11 V5.2 Z"
BUBBLE = "M3.5 4.5 H20.5 V16 H10.5 L6 20 V16 H3.5 Z"
TRAY = "M3.5 15 V20.5 H20.5 V15"


# ------------------------------------------------------------------------------- the drawings

ART = {
    "back": svg(g(path("M19 12 H5") + path("M11 6 L5 12 L11 18"))),
    "forward": svg(g(path("M5 12 H19") + path("M13 6 L19 12 L13 18"))),
    "expand": svg(g(path("M14 10 L20 4 M14.5 4 H20 V9.5") + path("M10 14 L4 20 M4 14.5 V20 H9.5"))),
    "collapse": svg(g(path("M20 4 L14 10 M14 4.5 V10 H19.5") + path("M4 20 L10 14 M10 19.5 V14 H4.5"))),
    "add": svg(g(path("M12 5 V19 M5 12 H19"))),
    "remove": svg(g(path("M6.5 6.5 L17.5 17.5 M17.5 6.5 L6.5 17.5"))),
    "zoom_in": svg(g(lens("M7.5 10.5 H13.5 M10.5 7.5 V13.5"))),
    "zoom_out": svg(g(lens("M7.5 10.5 H13.5"))),
    "search": svg(g(lens(None))),
    # binoculars: two barrels, the bridge, two round lenses below
    "find": svg(g(path("M3.2 16 L5.3 5.5 H9.5 L10 16") + path("M20.8 16 L18.7 5.5 H14.5 L14 16") + path("M10 9.5 H14")
                  + circ(6.6, 16.8, 3.6) + circ(17.4, 16.8, 3.6))),
    "lock": svg(g(path("M5 10.5 H19 V21 H5 Z") + path("M8 10.5 V7.5 A4 4 0 0 1 16 7.5 V10.5") + path("M12 15.5 V18"))
                + dot(12, 14.8, 1.3)),
    "permission": svg(g(circ(7.8, 16.2, 4.2) + path("M10.8 13.2 L20 4 M17.2 6.8 L19.6 9.2 M14.6 9.4 L16.6 11.4"))),
    "security": svg(g(path(SHIELD) + path("M8.6 12 L11 14.4 L15.6 9.6"))),
    "privacy": svg(g(path(SHIELD) + path("M7.8 12 C9.2 9.6 14.8 9.6 16.2 12 C14.8 14.4 9.2 14.4 7.8 12 Z")) + dot(12, 12, 1.3)),
    "sort": svg(g(path("M4 11 L7 3.5 L10 11 M5.2 8 H8.8") + path("M4.5 13 H9.5 L4.5 20.5 H9.5")
                  + path("M16.5 3.5 V20.5") + path(head(16.5, 20.5, 0, 1, 4.6)))),
    "filter": svg(g(path("M3.5 4.5 H20.5 L14 12.5 V19.5 L10 21 V12.5 Z"))),
    # spanner: handle and an open jaw, drawn lying and turned up to the right
    "tools": svg(g(turn(path("M4.2 10.5 H12.76 A4.5 4.5 0 0 1 21.24 10.5 H17 V13.5 H21.24 A4.5 4.5 0 0 1 12.76 13.5 H4.2"
                             " A1.5 1.5 0 0 1 4.2 10.5 Z"), -45))),
    "configure": svg(g(gear(12, 12, 9.2, 6.8, 8, 3))),
    # magic wand with a band at the tip and three sparkles
    "wizard_icon": svg(g(path("M3.5 20.5 L14 10 M12.4 8.4 L15.6 11.6") + path("M18 3 V8 M15.5 5.5 H20.5")
                    + path("M20 11.5 V14.5 M18.5 13 H21.5") + path("M9.5 3.5 V6.5 M8 5 H11"))),
    "properties": svg(g(path("M3.5 4 H20.5 V20 H3.5 Z") + path("M10.5 8.5 H17 M10.5 12 H17 M10.5 15.5 H17"))
                      + dot(7.3, 8.5) + dot(7.3, 12) + dot(7.3, 15.5)),
    "flag": svg(g(path("M5.5 21 V3.5") + path("M5.5 4.5 H18.5 L15.5 9 L18.5 13.5 H5.5"))),
    "tag": svg(g(path("M3.5 3.5 H11.5 L20.5 12.5 L12.5 20.5 L3.5 11.5 Z") + circ(8, 8, 1.6))),
    "calendar": svg(g(calendar()) + dot(8, 13.3) + dot(12, 13.3) + dot(16, 13.3) + dot(8, 17) + dot(12, 17) + dot(16, 17)),
    "date": svg(g(calendar()) + rect(13, 13, 4, 4, None, FILL)),
    "time": svg(g(circ(12, 12, 9) + path("M12 6.5 V12 L15.5 14.5"))),
    "event": svg(g(calendar(path("M8.5 15 L11 17.5 L15.5 12.5")))),
    "document": svg(g(path("M5.5 2.5 H14.5 L19 7 V21.5 H5.5 Z") + path("M14.5 2.5 V7 H19")
                      + path("M8.5 11.5 H16 M8.5 14.5 H16 M8.5 17.5 H13"))),
    # a scroll: two rolls and the sheet between them
    "script": svg(g(rect(4, 3, 16, 3.5, 1.75) + rect(4, 17.5, 16, 3.5, 1.75) + path("M6.5 6.5 V17.5 M17.5 6.5 V17.5")
                    + path("M9.5 10 H14.5 M9.5 13.5 H14.5"))),
    "folder": svg(g(path("M3 5 H9.5 L11.5 7.5 H21 V19.5 H3 Z") + path("M3 10 H21"))),
    "attachment": svg(g(turn(path("M16 9 V16.5 A4 4 0 0 1 8 16.5 V6 A2.75 2.75 0 0 1 13.5 6 V16 A1.25 1.25 0 0 1 11 16 V9"), 40))),
    "database_icon": svg(g(path("M5 6 C5 4.3 8.1 3 12 3 C15.9 3 19 4.3 19 6 C19 7.7 15.9 9 12 9 C8.1 9 5 7.7 5 6 Z")
                      + path("M5 6 V18 C5 19.7 8.1 21 12 21 C15.9 21 19 19.7 19 18 V6")
                      + path("M5 12 C5 13.7 8.1 15 12 15 C15.9 15 19 13.7 19 12"))),
    # the drive opened: case, platter with its hub, the head arm on its pivot
    "hard_disk": svg(g(path("M5 2.5 H19 V21.5 H5 Z") + circ(12, 9.5, 5) + circ(15.8, 18, 1.4) + path("M15 16.85 L12.4 13"))
                     + dot(12, 9.5, 1.2)),
    "cloud_icon": svg(g(path("M7 19 A4 4 0 0 1 6.6 11.03 A6 6 0 0 1 17.8 10.2 A4.4 4.4 0 0 1 17.5 19 Z"))),
    "user": svg(g(circ(12, 8, 4) + path("M4 21 C4 16.6 7.6 14 12 14 C16.4 14 20 16.6 20 21"))),
    "add_user": svg(g(circ(9.5, 8, 3.8) + path("M2.5 20.5 C2.5 16.4 5.6 14 9.5 14 C13.4 14 16.5 16.4 16.5 20.5")
                      + path("M19 6.5 V12.5 M16 9.5 H22"))),
    # a business card: the person on the left, lines on the right
    "contact": svg(g(path("M2.5 5 H21.5 V19 H2.5 Z") + circ(8, 10, 2.2) + path("M4.6 16 C4.9 13.6 11.1 13.6 11.4 16")
                     + path("M14 9.5 H18.5 M14 12.5 H18.5 M14 15.5 H17"))),
    "network": svg(g(path("M9 3 H15 V8 H9 Z") + path("M3 16 H9 V21 H3 Z") + path("M15 16 H21 V21 H15 Z")
                     + path("M12 8 V12 M6 16 V12 H18 V16"))),
    "internet": svg(g(circ(12, 12, 9) + path("M12 3 C8.5 6 8.5 18 12 21 C15.5 18 15.5 6 12 3 Z") + path("M3.5 9 H20.5 M3.5 15 H20.5"))),
    # two chain links, drawn lying and turned
    "link": svg(g(turn(rect(2.5, 9.2, 11, 5.6, 2.8) + rect(10.5, 9.2, 11, 5.6, 2.8), -45))),
    "wireless": svg(g(path(arc(12, 17.5, 4, 225, 315)) + path(arc(12, 17.5, 8, 225, 315)) + path(arc(12, 17.5, 12, 225, 315)))
                    + dot(12, 17.5, 1.5)),
    "favorite": svg(g(path(star(12, 12.6, 9.6, 4.1)))),
    "like": svg(g(path("M3 10.5 H7 V20.5 H3 Z")
                  + path("M7 10.5 L10.5 3.5 C12.2 3.5 13.3 4.7 13 6.3 L12.4 9.5 H18.6 C20 9.5 21 10.8 20.6 12.2 "
                         "L18.9 18.9 C18.6 20 17.8 20.5 16.8 20.5 H7"))),
    "share": svg(g(circ(18, 5.5, 2.5) + circ(6, 12, 2.5) + circ(18, 18.5, 2.5) + path("M8.2 10.8 L15.8 6.7 M8.2 13.2 L15.8 17.3"))),
    "shopping_cart": svg(g(path("M2.5 3.5 H5.5 L8 15 H18.5 L20.5 7 H6.5") + circ(9.5, 19.5, 1.6) + circ(17, 19.5, 1.6))),
    "credit_card": svg(g(path("M2.5 5.5 H21.5 V18.5 H2.5 Z") + path("M2.5 9.5 H21.5") + path("M5.5 14.5 H10.5"))),
    "receipt": svg(g(path("M5.5 2.5 H18.5 V21 L16.33 19.5 L14.17 21 L12 19.5 L9.83 21 L7.67 19.5 L5.5 21 Z")
                     + path("M8.5 7 H15.5 M8.5 10.5 H15.5 M8.5 14 H12.5"))),
    # the feed: a dot and two quarter circles about it
    "rss": svg(g(path("M6.5 11 A7 7 0 0 1 13.5 18") + path("M6.5 4.5 A13.5 13.5 0 0 1 20 18")) + dot(6.5, 18, 1.7)),
    "email": svg(g(path("M3 5.5 H21 V18.5 H3 Z") + path("M3.5 6.5 L12 13 L20.5 6.5"))),
    "sent": svg(g(path("M21.5 2.5 L2.5 10 L10 13.8 L13.8 21.5 Z") + path("M21.5 2.5 L10 13.8"))),
    "reply": svg(g(path("M9.5 5 L3.5 11 L9.5 17") + path("M3.5 11 H13 C17.5 11 20.5 14.2 20.5 19.5"))),
    "reply_all": svg(g(path("M8 5.5 L2.5 11 L8 16.5") + path("M12.5 5.5 L7 11 L12.5 16.5") + path("M7 11 H14 C18.5 11 21 14.2 21 19.5"))),
    "comment": svg(g(path(BUBBLE) + path("M7.5 8.5 H16.5 M7.5 12 H13.5"))),
    # two bubbles: the back one hides behind the front one
    "chat": svg(g(path("M15.5 8.5 V3.5 H2.5 V12.5 H4 V15.5 L7 12.5 H8.5") + path("M8.5 8.5 H21.5 V17.5 H19 V20.5 L15.5 17.5 H8.5 Z"))),
    # a bubble whose corner gives way to the badge
    "unread_message": svg(g(path("M14.5 7 H3 V17.5 H6 V21 L10 17.5 H19.5 V10.5") + path("M6.5 11 H13 M6.5 14 H15.5"))
                          + dot(18.6, 5.4, 2.6)),
    "feedback": svg(g(path(BUBBLE) + path("M12 7.3 V11")) + dot(12, 13.4, 1.1)),
    "notification": svg(g(path("M5.5 17.5 C7 16 7 14.5 7 11 C7 7.8 9.2 5.5 12 5.5 C14.8 5.5 17 7.8 17 11 C17 14.5 17 16 18.5 17.5 Z")
                          + path("M12 3 V5.5") + path("M10 20 C10.4 21 11.1 21.5 12 21.5 C12.9 21.5 13.6 21 14 20"))),
    "emoticon": svg(g(circ(12, 12, 9) + path("M8.2 14 C9.6 16.6 14.4 16.6 15.8 14")) + dot(9, 9.8) + dot(15, 9.8)),
    # a clock whose rim runs back: the arrowhead at its start points against the clock
    "history": svg(g(arc_arrow(13.3, 12, 8.5, 180, 495, 3.6, at_start=True) + path("M13.3 7.5 V12 L16.3 14"))),
    "refresh": svg(g(arc_arrow(12, 12, 8, -40, 290, 4.0))),
    "home": svg(g(path("M3 11.5 L12 3.5 L21 11.5") + path("M5.5 9.5 V20.5 H10 V14.5 H14 V20.5 H18.5 V9.5"))),
    # an open hand, palm to the viewer: four fingers up, the thumb to the left
    "stop_hand": svg(g('<g transform="translate(1.3 0)">\n'
                       + path("M7.5 14.5 V6.2 A1.25 1.25 0 0 1 10 6.2 V11 V4.7 A1.25 1.25 0 0 1 12.5 4.7 V11 "
                              "V5.7 A1.25 1.25 0 0 1 15 5.7 V11.5 V8.2 A1.25 1.25 0 0 1 17.5 8.2 V15 "
                              "C17.5 18.8 15.5 21.5 12.5 21.5 H10.5 C8.6 21.5 7.4 20.4 6.4 18.8 L3.7 14.2 "
                              "A1.3 1.3 0 0 1 5.9 12.8 L7.5 14.5")
                       + '\n</g>')),
    "location": svg(g(path("M12 21.5 C9 18.3 5 14.2 5 9.7 A7 7 0 0 1 19 9.7 C19 14.2 15 18.3 12 21.5 Z") + circ(12, 9.7, 2.6))),
    "map_icon": svg(g(path("M3 6 L8.5 4 L15.5 6 L21 4 V18 L15.5 20 L8.5 18 L3 20 Z") + path("M8.5 4 V18 M15.5 6 V20"))),
    # a push pin, drawn upright and tilted
    "pin": svg(g(turn(path("M8.5 3 H15.5") + path("M10 3 V9 L7 12.5 V14 H17 V12.5 L14 9 V3") + path("M12 14 V21.5"), 40))),
    "save": svg(g(path("M3.5 3.5 H16.5 L20.5 7.5 V20.5 H3.5 Z") + path("M7.5 3.5 V8.5 H15 V3.5") + path("M7 20.5 V14 H17 V20.5"))),
    "print": svg(g(path("M7 8 V3.5 H17 V8") + path("M7 17 H4 V8 H20 V17 H17") + path("M7 13.5 H17 V21 H7 Z"))),
    "edit": svg(g(path("M4 20 L5.27 15.61 L16.44 4.44 A2.2 2.2 0 0 1 19.56 7.56 L8.39 18.73 Z")
                  + path("M5.27 15.61 L8.39 18.73 M13.97 6.91 L17.09 10.03"))),
    # a flat brush, drawn upright and turned so the bristles point down to the left
    "format": svg(g(turn(path("M10.5 10 V4 A1.5 1.5 0 0 1 13.5 4 V10") + path("M9.5 10 H14.5 V13 H9.5 Z")
                         + path("M9.5 13 V16 C9.5 18.6 10.8 20.2 12 21.5 C13.2 20.2 14.5 18.6 14.5 16 V13"), 45))),
    "copy": svg(g(path("M8.5 7.5 H20.5 V21 H8.5 Z") + path("M15.5 7.5 V3 H3.5 V17 H8.5"))),
    "cut": svg(g(circ(7, 17.5, 3) + circ(17, 17.5, 3) + path("M9.1 15.3 L17 3.5 M14.9 15.3 L7 3.5"))),
    "paste": svg(g(path("M8.5 4.5 H5 V21.5 H19 V4.5 H15.5") + path("M8.5 2.5 H15.5 V6.5 H8.5 Z") + path("M8.5 11.5 H15.5 M8.5 15 H15.5"))),
    "delete": svg(g(path("M3.5 6 H20.5") + path("M9 6 V3.5 H15 V6") + path("M5.5 6 L6.5 21 H17.5 L18.5 6") + path("M10 10 V17 M14 10 V17"))),
    "undo": svg(g(path("M8.5 4.5 L4 9 L8.5 13.5") + path("M4 9 H14.5 A5.5 5.5 0 0 1 14.5 20 H8"))),
    "redo": svg(g(path("M15.5 4.5 L20 9 L15.5 13.5") + path("M20 9 H9.5 A5.5 5.5 0 0 0 9.5 20 H16"))),
    "upload": svg(g(path("M12 15.5 V3.5 M7 8.5 L12 3.5 L17 8.5") + path(TRAY))),
    "download": svg(g(path("M12 3.5 V15.5 M7 10.5 L12 15.5 L17 10.5") + path(TRAY))),
    "information": svg(g(circ(12, 12, 9.5) + path("M12 10.5 V17")) + dot(12, 7.3, 1.15)),
    "faq": svg(g(circ(12, 12, 9.5) + path("M9.2 9.4 C9.2 7.7 10.4 6.6 12 6.6 C13.7 6.6 14.9 7.7 14.9 9.2 C14.9 11.4 12 11.7 12 14.2"))
               + dot(12, 17.3, 1.15)),
    "more": svg(dot(5, 12, 1.8) + dot(12, 12, 1.8) + dot(19, 12, 1.8)),
}


# ------------------------------------------------------------------------------- the table (Visio's order)

UI = [
    ("back", "Back", T("Zurück", "Back", "Atrás", "Indietro", "Retour"),
     T("Zurück, Pfeil, links, vorherige Seite", "back, arrow, left, previous page", "atrás, flecha, izquierda, página anterior",
       "indietro, freccia, sinistra, pagina precedente", "retour, flèche, gauche, page précédente"),
     "Pfeil nach links", "Zurück"),
    ("forward", "Forward", T("Vorwärts", "Forward", "Adelante", "Avanti", "Suivant"),
     T("Vorwärts, weiter, Pfeil, rechts, nächste Seite, Weiterleiten", "forward, next, arrow, right, next page",
       "adelante, siguiente, flecha, derecha, página siguiente", "avanti, successivo, freccia, destra, pagina successiva",
       "suivant, avancer, flèche, droite, page suivante"),
     "Pfeil nach rechts", "Weiterleiten"),
    ("expand", "Expand", T("Erweitern", "Expand", "Expandir", "Espandi", "Développer"),
     T("Erweitern, aufklappen, vergrößern, Doppelpfeil, maximieren", "expand, unfold, enlarge, double arrow, maximize",
       "expandir, desplegar, ampliar, flecha doble, maximizar", "espandi, apri, ingrandisci, doppia freccia, massimizza",
       "développer, déplier, agrandir, double flèche, maximiser"),
     "zwei Pfeile schräg nach außen", "Erweitern"),
    ("collapse", "Collapse", T("Reduzieren", "Collapse", "Contraer", "Comprimi", "Réduire"),
     T("Reduzieren, einklappen, verkleinern, Doppelpfeil, minimieren", "collapse, fold, shrink, double arrow, minimize",
       "contraer, plegar, reducir, flecha doble, minimizar", "comprimi, chiudi, riduci, doppia freccia, minimizza",
       "réduire, replier, rétrécir, double flèche, minimiser"),
     "zwei Pfeile schräg nach innen", "Reduzieren"),
    ("add", "Add", T("Hinzufügen", "Add", "Agregar", "Aggiungi", "Ajouter"),
     T("Hinzufügen, Plus, neu, ergänzen, anlegen", "add, plus, new, create, insert", "agregar, más, nuevo, añadir, crear",
       "aggiungi, più, nuovo, crea, inserisci", "ajouter, plus, nouveau, créer, insérer"),
     "Pluszeichen", "Hinzufügen"),
    ("remove", "Remove", T("Entfernen", "Remove", "Quitar", "Rimuovi", "Retirer"),
     T("Entfernen, Kreuz, schließen, abwählen, X", "remove, cross, close, dismiss, X", "quitar, cruz, cerrar, eliminar, X",
       "rimuovi, croce, chiudi, togli, X", "retirer, croix, fermer, enlever, X"),
     "schräges Kreuz", "Entfernen"),
    ("zoom_in", "Zoom in", T("Vergrößern", "Zoom in", "Acercar", "Ingrandisci", "Zoom avant"),
     T("Vergrößern, Zoom, Lupe, Plus, heranzoomen", "zoom in, magnify, magnifier, plus, enlarge", "acercar, zoom, lupa, ampliar, más",
       "ingrandisci, zoom, lente, più, avvicina", "zoom avant, agrandir, loupe, plus, zoomer"),
     "Lupe mit Plus", "Vergrößern"),
    ("zoom_out", "Zoom out", T("Verkleinern", "Zoom out", "Alejar", "Riduci", "Zoom arrière"),
     T("Verkleinern, Zoom, Lupe, Minus, herauszoomen", "zoom out, reduce, magnifier, minus, shrink", "alejar, zoom, lupa, reducir, menos",
       "riduci, zoom, lente, meno, allontana", "zoom arrière, réduire, loupe, moins, dézoomer"),
     "Lupe mit Minus", "Verkleinern"),
    ("search", "Search", T("Suchen", "Search", "Buscar", "Cerca", "Rechercher"),
     T("Suchen, Lupe, Suche, finden", "search, magnifier, find, query", "buscar, lupa, búsqueda, encontrar",
       "cerca, lente, ricerca, trovare", "rechercher, loupe, recherche, trouver"),
     "Lupe", "Suchen"),
    ("find", "Find", T("Finden", "Find", "Encontrar", "Trova", "Trouver"),
     T("Finden, Fernglas, suchen, entdecken, Ausschau", "find, binoculars, look up, discover, locate",
       "encontrar, prismáticos, localizar, descubrir, buscar", "trova, binocolo, individua, scopri, cerca",
       "trouver, jumelles, localiser, découvrir, chercher"),
     "Fernglas", "Finden"),
    ("lock", "Lock", T("Sperre", "Lock", "Bloqueo", "Blocco", "Verrou"),
     T("Sperre, Schloss, gesperrt, verriegeln, geschützt", "lock, padlock, locked, secure, protected",
       "bloqueo, candado, bloqueado, protegido, cerrar", "blocco, lucchetto, bloccato, protetto, chiudere",
       "verrou, cadenas, verrouillé, protégé, verrouiller"),
     "Vorhängeschloss mit Schlüsselloch", "Sperre"),
    ("permission", "Permission", T("Berechtigung", "Permission", "Permiso", "Autorizzazione", "Autorisation"),
     T("Berechtigung, Schlüssel, Zugriff, Recht, Freigabe, Zugang", "permission, key, access, right, authorization",
       "permiso, llave, acceso, derecho, autorización", "autorizzazione, chiave, accesso, permesso, diritto",
       "autorisation, clé, accès, droit, permission"),
     "Schlüssel", "Berechtigung"),
    ("security", "Security", T("Sicherheit", "Security", "Seguridad", "Sicurezza", "Sécurité"),
     T("Sicherheit, Schild, Schutz, geschützt, sicher", "security, shield, protection, protected, safe",
       "seguridad, escudo, protección, protegido, seguro", "sicurezza, scudo, protezione, protetto, sicuro",
       "sécurité, bouclier, protection, protégé, sûr"),
     "Schild mit Haken", "Sicherheit"),
    ("privacy", "Privacy", T("Datenschutz", "Privacy", "Privacidad", "Privacy", "Confidentialité"),
     T("Datenschutz, Privatsphäre, Schild, Auge, vertraulich, DSGVO", "privacy, data protection, shield, eye, confidential, GDPR",
       "privacidad, protección de datos, escudo, ojo, confidencial, RGPD", "privacy, protezione dei dati, scudo, occhio, riservato, GDPR",
       "confidentialité, protection des données, bouclier, œil, vie privée, RGPD"),
     "Schild mit Auge", "Datenschutz"),
    ("sort", "Sort", T("Sortieren", "Sort", "Ordenar", "Ordina", "Trier"),
     T("Sortieren, A–Z, alphabetisch, Reihenfolge, aufsteigend", "sort, A–Z, alphabetical, order, ascending",
       "ordenar, A–Z, alfabético, orden, ascendente", "ordina, A–Z, alfabetico, ordine, crescente",
       "trier, A–Z, alphabétique, ordre, croissant"),
     "Buchstaben A und Z, Pfeil nach unten", "Sortieren"),
    ("filter", "Filter", T("Filter", "Filter", "Filtro", "Filtro", "Filtre"),
     T("Filter, Trichter, filtern, eingrenzen, Auswahl", "filter, funnel, refine, narrow down, selection",
       "filtro, embudo, filtrar, acotar, selección", "filtro, imbuto, filtrare, restringere, selezione",
       "filtre, entonnoir, filtrer, affiner, sélection"),
     "Trichter", "Filter"),
    ("tools", "Tools", T("Werkzeuge", "Tools", "Herramientas", "Strumenti", "Outils"),
     T("Werkzeuge, Schraubenschlüssel, Tools, Extras, reparieren", "tools, wrench, spanner, utilities, repair",
       "herramientas, llave inglesa, utilidades, reparar", "strumenti, chiave inglese, utilità, riparare",
       "outils, clé plate, utilitaires, réparer"),
     "Maulschlüssel, schräg", "Tools"),
    ("configure", "Configure", T("Konfigurieren", "Configure", "Configurar", "Configura", "Configurer"),
     T("Konfigurieren, Zahnrad, Einstellungen, Optionen", "configure, gear, settings, options", "configurar, engranaje, ajustes, opciones",
       "configura, ingranaggio, impostazioni, opzioni", "configurer, engrenage, paramètres, options"),
     "Zahnrad", "Konfigurieren"),
    ("wizard_icon", "Wizard", T("Assistent", "Wizard", "Asistente", "Procedura guidata", "Assistant"),
     T("Assistent, Zauberstab, Schritt für Schritt, automatisch, Magie", "wizard, magic wand, step by step, automatic, magic",
       "asistente, varita mágica, paso a paso, automático", "procedura guidata, bacchetta magica, passo passo, automatico",
       "assistant, baguette magique, pas à pas, automatique"),
     "Zauberstab mit drei Funken", "Assistent"),
    ("properties", "Properties", T("Eigenschaften", "Properties", "Propiedades", "Proprietà", "Propriétés"),
     T("Eigenschaften, Attribute, Details, Liste, Merkmale", "properties, attributes, details, list, characteristics",
       "propiedades, atributos, detalles, lista", "proprietà, attributi, dettagli, elenco", "propriétés, attributs, détails, liste"),
     "Rahmen mit drei Zeilen (Punkt und Strich)", "Eigenschaft…"),
    ("flag", "Flag", T("Kennzeichnen", "Flag", "Marcar", "Contrassegna", "Indicateur"),
     T("Kennzeichnen, Fahne, Flagge, markieren, Nachverfolgung, Kennzeichen", "flag, mark, follow up, banner, marker",
       "marcar, bandera, seguimiento, marca", "contrassegna, bandiera, completamento, segnala", "indicateur, drapeau, marquer, suivi"),
     "Fahne am Mast", "Kennzeichen"),
    ("tag", "Tag", T("Schlagwort", "Tag", "Etiqueta", "Etichetta", "Étiquette"),
     T("Schlagwort, Tag, Etikett, Stichwort, Label", "tag, label, keyword, price tag, category",
       "etiqueta, palabra clave, categoría, marcar", "etichetta, tag, parola chiave, categoria",
       "étiquette, mot-clé, balise, catégorie"),
     "Anhängeetikett mit Loch", "Tag"),
    ("calendar", "Calendar", T("Kalender", "Calendar", "Calendario", "Calendario", "Calendrier"),
     T("Kalender, Termine, Monat, Planung, Datum", "calendar, appointments, month, schedule, date",
       "calendario, citas, mes, agenda, fecha", "calendario, appuntamenti, mese, agenda, data",
       "calendrier, rendez-vous, mois, agenda, date"),
     "Kalenderblatt mit Tagespunkten", "Kalender"),
    ("date", "Date", T("Datum", "Date", "Fecha", "Data", "Date"),
     T("Datum, Tag, Kalenderblatt, Stichtag, ausgewählter Tag", "date, day, calendar day, due date, selected day",
       "fecha, día, día del calendario, vencimiento", "data, giorno, giorno del calendario, scadenza",
       "date, jour, jour du calendrier, échéance"),
     "Kalenderblatt mit einem gefüllten Tag", "Datum"),
    ("time", "Time", T("Uhrzeit", "Time", "Hora", "Ora", "Heure"),
     T("Uhrzeit, Uhr, Zeit, Dauer, Zeitpunkt", "time, clock, hour, duration, time of day", "hora, reloj, tiempo, duración",
       "ora, orologio, tempo, durata", "heure, horloge, temps, durée"),
     "Uhr mit zwei Zeigern", "Uhrzeit"),
    ("event", "Event", T("Termin", "Event", "Evento", "Evento", "Événement"),
     T("Termin, Ereignis, Veranstaltung, Kalender, Eintrag", "event, appointment, calendar, scheduled, entry",
       "evento, cita, calendario, programado", "evento, appuntamento, calendario, programmato",
       "événement, rendez-vous, calendrier, programmé"),
     "Kalenderblatt mit Haken", "Ereignis"),
    ("document", "Document", T("Dokument", "Document", "Documento", "Documento", "Document"),
     T("Dokument, Datei, Blatt, Seite, Text", "document, file, sheet, page, text", "documento, archivo, hoja, página, texto",
       "documento, file, foglio, pagina, testo", "document, fichier, feuille, page, texte"),
     "Blatt mit Eselsohr und Zeilen", "Dokument"),
    ("script", "Script", T("Skript", "Script", "Script", "Script", "Script"),
     T("Skript, Schriftrolle, Makro, Code, Programm", "script, scroll, macro, code, program", "script, pergamino, macro, código, programa",
       "script, pergamena, macro, codice, programma", "script, parchemin, macro, code, programme"),
     "Schriftrolle", "Skript"),
    ("folder", "Folder", T("Ordner", "Folder", "Carpeta", "Cartella", "Dossier"),
     T("Ordner, Verzeichnis, Ablage, Dateien", "folder, directory, files, storage", "carpeta, directorio, archivos, almacenamiento",
       "cartella, directory, file, archivio", "dossier, répertoire, fichiers, classement"),
     "Ordner mit Reiter", "Ordner"),
    ("attachment", "Attachment", T("Anhang", "Attachment", "Adjunto", "Allegato", "Pièce jointe"),
     T("Anhang, Anlage, Büroklammer, anhängen, Datei", "attachment, paper clip, attach, file, enclosure",
       "adjunto, clip, adjuntar, archivo", "allegato, graffetta, allegare, file", "pièce jointe, trombone, joindre, fichier"),
     "Büroklammer, schräg", "Anlage"),
    ("database_icon", "Database icon", T("Datenbank", "Database", "Base de datos", "Database", "Base de données"),
     T("Datenbank, Daten, Speicher, Tabellen, SQL", "database, data, storage, tables, SQL",
       "base de datos, datos, almacenamiento, tablas, SQL", "database, dati, archivio, tabelle, SQL",
       "base de données, données, stockage, tables, SQL"),
     "Zylinder mit drei Lagen", "Datenbank"),
    ("hard_disk", "Hard disk", T("Festplatte", "Hard disk", "Disco duro", "Disco rigido", "Disque dur"),
     T("Festplatte, Laufwerk, Speicher, Datenträger, HDD", "hard disk, drive, storage, disk, HDD",
       "disco duro, unidad, almacenamiento, disco, HDD", "disco rigido, unità, archiviazione, disco, HDD",
       "disque dur, lecteur, stockage, disque, HDD"),
     "geöffnetes Laufwerk: Gehäuse, Scheibe, Schreib-Lese-Arm", "Festplatte"),
    ("cloud_icon", "Cloud", T("Cloud", "Cloud", "Nube", "Cloud", "Nuage"),
     T("Cloud, Wolke, online, Internet, Onlinespeicher", "cloud, online, internet, cloud storage, hosting",
       "nube, en línea, internet, almacenamiento en la nube", "cloud, nuvola, online, internet, archiviazione cloud",
       "nuage, cloud, en ligne, internet, stockage en ligne"),
     "Wolke", "Cloud"),
    ("user", "User", T("Benutzer", "User", "Usuario", "Utente", "Utilisateur"),
     T("Benutzer, Person, Konto, Profil", "user, person, account, profile", "usuario, persona, cuenta, perfil",
       "utente, persona, account, profilo", "utilisateur, personne, compte, profil"),
     "Kopf und Schultern", "Benutzer"),
    ("add_user", "Add user", T("Benutzer hinzufügen", "Add user", "Agregar usuario", "Aggiungi utente", "Ajouter un utilisateur"),
     T("Benutzer hinzufügen, Person, Plus, einladen, Konto anlegen, registrieren", "add user, person, plus, invite, create account, sign up",
       "agregar usuario, persona, más, invitar, crear cuenta", "aggiungi utente, persona, più, invita, crea account",
       "ajouter un utilisateur, personne, plus, inviter, créer un compte"),
     "Person mit Plus", "Benutzer hinzufügen"),
    ("contact", "Contact", T("Kontakt", "Contact", "Contacto", "Contatto", "Contact"),
     T("Kontakt, Visitenkarte, Adresse, Person, Adressbuch", "contact, business card, address, person, address book",
       "contacto, tarjeta de visita, dirección, persona, libreta de direcciones", "contatto, biglietto da visita, indirizzo, persona, rubrica",
       "contact, carte de visite, adresse, personne, carnet d'adresses"),
     "Visitenkarte mit Person und Zeilen", "Kontakt"),
    ("network", "Network", T("Netzwerk", "Network", "Red", "Rete", "Réseau"),
     T("Netzwerk, Verbindung, Knoten, LAN, vernetzt", "network, connection, nodes, LAN, connected", "red, conexión, nodos, LAN, conectado",
       "rete, connessione, nodi, LAN, collegato", "réseau, connexion, nœuds, LAN, connecté"),
     "drei verbundene Knoten", "Netzwerk"),
    ("internet", "Internet", T("Internet", "Internet", "Internet", "Internet", "Internet"),
     T("Internet, Globus, Web, weltweit, online", "internet, globe, web, worldwide, online", "internet, globo, web, mundial, en línea",
       "internet, globo, web, mondiale, online", "internet, globe, web, mondial, en ligne"),
     "Globus", "Internet"),
    ("link", "Link", T("Link", "Link", "Vínculo", "Collegamento", "Lien"),
     T("Link, Verknüpfung, Kette, Hyperlink, URL", "link, chain, hyperlink, URL, connect", "vínculo, enlace, cadena, hipervínculo, URL",
       "collegamento, link, catena, hyperlink, URL", "lien, chaîne, hyperlien, URL, relier"),
     "zwei Kettenglieder", "Link"),
    ("wireless", "Wireless network", T("WLAN", "Wireless network", "Red inalámbrica", "Rete wireless", "Réseau sans fil"),
     T("WLAN, Funknetz, drahtlos, Signal, Empfang", "wireless, WLAN, wireless network, signal, reception",
       "inalámbrico, WLAN, red inalámbrica, señal", "wireless, WLAN, senza fili, segnale", "sans fil, WLAN, réseau sans fil, signal"),
     "Funkwellen über einem Punkt", "WLAN"),
    ("favorite", "Favorite", T("Favorit", "Favorite", "Favorito", "Preferito", "Favori"),
     T("Favorit, Stern, merken, Lesezeichen, wichtig", "favorite, star, bookmark, save, important",
       "favorito, estrella, marcador, guardar, importante", "preferito, stella, segnalibro, salvare, importante",
       "favori, étoile, signet, enregistrer, important"),
     "Stern", "Favorit"),
    ("like", "Like", T("Gefällt mir", "Like", "Me gusta", "Mi piace", "J'aime"),
     T("Gefällt mir, Daumen hoch, Zustimmung, positiv, liken", "like, thumbs up, approve, positive, upvote",
       "me gusta, pulgar arriba, aprobar, positivo", "mi piace, pollice in su, approva, positivo", "j'aime, pouce levé, approuver, positif"),
     "Daumen hoch", "Gefällt mir"),
    ("share", "Share", T("Teilen", "Share", "Compartir", "Condividi", "Partager"),
     T("Teilen, weitergeben, verbreiten, freigeben", "share, pass on, spread, send", "compartir, difundir, enviar, publicar",
       "condividi, diffondere, inviare, pubblicare", "partager, diffuser, envoyer, publier"),
     "drei verbundene Punkte", "Teilen"),
    ("shopping_cart", "Shopping cart", T("Einkaufswagen", "Shopping cart", "Carrito", "Carrello", "Panier"),
     T("Einkaufswagen, Warenkorb, Einkauf, Shop", "shopping cart, basket, purchase, shop", "carrito, cesta, compra, tienda",
       "carrello, acquisto, negozio, spesa", "panier, chariot, achat, boutique"),
     "Wagen mit Korb und zwei Rädern", "Einkaufswa… 1"),
    ("credit_card", "Credit card", T("Kreditkarte", "Credit card", "Tarjeta de crédito", "Carta di credito", "Carte de crédit"),
     T("Kreditkarte, Bezahlen, Zahlung, Karte, Kasse", "credit card, pay, payment, card, checkout",
       "tarjeta de crédito, pagar, pago, tarjeta, caja", "carta di credito, pagare, pagamento, carta, cassa",
       "carte de crédit, payer, paiement, carte bancaire, caisse"),
     "Karte mit Magnetstreifen", "Kreditkarte"),
    ("receipt", "Receipt", T("Quittung", "Receipt", "Recibo", "Ricevuta", "Reçu"),
     T("Quittung, Beleg, Rechnung, Kassenbon, Bestellung", "receipt, invoice, bill, order, voucher",
       "recibo, factura, comprobante, ticket, pedido", "ricevuta, fattura, scontrino, ordine", "reçu, facture, ticket de caisse, commande"),
     "Kassenzettel mit gezacktem Rand", "Quittung"),
    ("rss", "RSS", T("RSS-Feed", "RSS feed", "Fuente RSS", "Feed RSS", "Flux RSS"),
     T("RSS, Feed, Abonnement, Nachrichten, Neuigkeiten", "RSS, feed, subscription, news, updates", "RSS, fuente, suscripción, noticias",
       "RSS, feed, abbonamento, notizie", "RSS, flux, abonnement, actualités"),
     "Punkt mit zwei Viertelkreisen (Feed-Wellen)", "RSS"),
    ("email", "Email", T("E-Mail", "Email", "Correo electrónico", "E-mail", "E-mail"),
     T("E-Mail, Brief, Nachricht, Post", "email, letter, message, mail", "correo electrónico, carta, mensaje, correo",
       "e-mail, lettera, messaggio, posta", "e-mail, courriel, lettre, message"),
     "Briefumschlag", "E-Mail"),
    ("sent", "Sent", T("Gesendet", "Sent", "Enviado", "Inviato", "Envoyé"),
     T("Gesendet, senden, Papierflieger, verschicken, abschicken", "sent, send, paper plane, submit, dispatch",
       "enviado, enviar, avión de papel, mandar", "inviato, inviare, aeroplanino di carta, spedire",
       "envoyé, envoyer, avion en papier, expédier"),
     "Papierflieger", "Gesendet"),
    ("reply", "Reply", T("Antworten", "Reply", "Responder", "Rispondi", "Répondre"),
     T("Antworten, Antwort, erwidern, Pfeil, E-Mail", "reply, answer, respond, arrow, email", "responder, respuesta, contestar, flecha, correo",
       "rispondi, risposta, freccia, e-mail", "répondre, réponse, flèche, e-mail"),
     "Pfeil nach links, der Schaft biegt nach unten", "Antworten"),
    ("reply_all", "Reply all", T("Allen antworten", "Reply all", "Responder a todos", "Rispondi a tutti", "Répondre à tous"),
     T("Allen antworten, Antwort, alle Empfänger, E-Mail, Doppelpfeil", "reply all, answer all, all recipients, email, double arrow",
       "responder a todos, todos los destinatarios, correo, flecha doble", "rispondi a tutti, tutti i destinatari, e-mail, doppia freccia",
       "répondre à tous, tous les destinataires, e-mail, double flèche"),
     "Antwortpfeil mit zweiter Spitze; Visios zweites Antwort-Symbol, als „Allen antworten“ gezeichnet", "Antwort"),
    ("comment", "Comment", T("Kommentar", "Comment", "Comentario", "Commento", "Commentaire"),
     T("Kommentar, Sprechblase, Anmerkung, Notiz, Bemerkung", "comment, speech bubble, remark, note, annotation",
       "comentario, bocadillo, observación, nota", "commento, fumetto, osservazione, nota", "commentaire, bulle, remarque, note"),
     "Sprechblase mit Zeilen", "Kommentar"),
    ("chat", "Chat", T("Chat", "Chat", "Chat", "Chat", "Discussion"),
     T("Chat, Unterhaltung, Gespräch, Nachrichten, Sprechblasen", "chat, conversation, talk, messages, speech bubbles",
       "chat, conversación, mensajes, bocadillos", "chat, conversazione, messaggi, fumetti", "discussion, chat, conversation, messages, bulles"),
     "zwei Sprechblasen", "Chats"),
    ("unread_message", "Unread message", T("Ungelesene Nachricht", "Unread message", "Mensaje no leído", "Messaggio non letto", "Message non lu"),
     T("Ungelesen, Nachricht, neu, Hinweis, Punkt", "unread, message, new, badge, notification dot", "no leído, mensaje, nuevo, aviso",
       "non letto, messaggio, nuovo, avviso", "non lu, message, nouveau, pastille"),
     "Sprechblase mit gefülltem Punkt", "Ungelesene Nachricht"),
    ("feedback", "Feedback", T("Feedback", "Feedback", "Opinión", "Feedback", "Avis"),
     T("Feedback, Rückmeldung, Meinung, Hinweis, melden", "feedback, response, opinion, report, suggestion",
       "opinión, sugerencia, comentarios, informar", "feedback, riscontro, opinione, segnalare", "avis, retour, commentaires, signaler, suggestion"),
     "Sprechblase mit Ausrufezeichen", "Feedback"),
    ("notification", "Notification", T("Benachrichtigung", "Notification", "Notificación", "Notifica", "Notification"),
     T("Benachrichtigung, Glocke, Hinweis, Mitteilung, Alarm", "notification, bell, alert, reminder, notice",
       "notificación, campana, alerta, aviso", "notifica, campanella, avviso, promemoria", "notification, cloche, alerte, rappel"),
     "Glocke", "Benachricht…"),
    ("emoticon", "Emoticon", T("Emoticon", "Emoticon", "Emoticono", "Emoticon", "Émoticône"),
     T("Emoticon, Smiley, Gesicht, lächeln, Stimmung, Emoji", "emoticon, smiley, face, smile, mood, emoji",
       "emoticono, cara sonriente, sonrisa, emoji", "emoticon, faccina, sorriso, umore, emoji", "émoticône, smiley, visage, sourire, emoji"),
     "lachendes Gesicht", "Emoticon"),
    ("history", "History", T("Verlauf", "History", "Historial", "Cronologia", "Historique"),
     T("Verlauf, Chronik, zuletzt, früher, Uhr", "history, recent, past, log, clock", "historial, reciente, pasado, registro, reloj",
       "cronologia, recenti, passato, registro, orologio", "historique, récent, passé, journal, horloge"),
     "Uhr, deren Rand als Pfeil zurückläuft", "Verlauf"),
    ("refresh", "Refresh", T("Aktualisieren", "Refresh", "Actualizar", "Aggiorna", "Actualiser"),
     T("Aktualisieren, neu laden, Kreispfeil, erneuern, synchronisieren", "refresh, reload, circular arrow, update, sync",
       "actualizar, recargar, flecha circular, sincronizar", "aggiorna, ricarica, freccia circolare, sincronizza",
       "actualiser, recharger, flèche circulaire, synchroniser"),
     "Kreispfeil", "Aktualisieren"),
    ("home", "Home", T("Start", "Home", "Inicio", "Home", "Accueil"),
     T("Start, Startseite, Haus, Home", "home, home page, house, start", "inicio, página de inicio, casa, principal",
       "home, pagina iniziale, casa, principale", "accueil, page d'accueil, maison, démarrage"),
     "Haus", "Start"),
    ("stop_hand", "Stop hand", T("Stopp", "Stop", "Detener", "Stop", "Arrêt"),
     T("Stopp, Hand, anhalten, halt, abbrechen", "stop, hand, halt, cancel, do not proceed", "detener, mano, alto, parar, cancelar",
       "stop, mano, fermare, alt, annullare", "arrêt, main, stop, arrêter, annuler"),
     "offene Hand, Handfläche nach vorn", "Stopp"),
    ("location", "Location", T("Standort", "Location", "Ubicación", "Posizione", "Emplacement"),
     T("Standort, Ort, Ortsmarke, Adresse, Position, Karte", "location, place, map marker, address, position",
       "ubicación, lugar, marcador, dirección, posición", "posizione, luogo, segnaposto, indirizzo", "emplacement, lieu, repère, adresse, position"),
     "Ortsmarke (Tropfen mit Kreis)", "Ort"),
    ("map_icon", "Map icon", T("Landkarte", "Map", "Mapa", "Mappa", "Carte"),
     T("Landkarte, Karte, Stadtplan, Route, Navigation", "map, city map, route, navigation, directions", "mapa, plano, ruta, navegación",
       "mappa, cartina, percorso, navigazione", "carte, plan, itinéraire, navigation"),
     "gefaltete Karte", "Karte"),
    ("pin", "Pin", T("Pinnnadel", "Pin", "Chincheta", "Puntina", "Punaise"),
     T("Pinnnadel, Reißzwecke, anheften, Stecknadel, festhalten", "pin, pushpin, thumbtack, pin to top, keep",
       "chincheta, alfiler, anclar, fijar", "puntina, spillo, fissare, appuntare", "punaise, épingle, épingler, fixer"),
     "Pinnnadel mit Kopf und Nadel, schräg", "Drehbezugs… (gemeint: Pin, Stecknadel)"),
    ("save", "Save", T("Speichern", "Save", "Guardar", "Salva", "Enregistrer"),
     T("Speichern, Diskette, sichern, ablegen", "save, floppy disk, store, keep", "guardar, disquete, almacenar, conservar",
       "salva, dischetto, memorizzare, conservare", "enregistrer, disquette, sauvegarder, stocker"),
     "Diskette", "Speichern"),
    ("print", "Print", T("Drucken", "Print", "Imprimir", "Stampa", "Imprimer"),
     T("Drucken, Drucker, Ausdruck, Papier", "print, printer, printout, paper", "imprimir, impresora, impresión, papel",
       "stampa, stampante, stampare, carta", "imprimer, imprimante, impression, papier"),
     "Drucker mit Blatt", "Drucken"),
    ("edit", "Edit", T("Bearbeiten", "Edit", "Editar", "Modifica", "Modifier"),
     T("Bearbeiten, Stift, ändern, schreiben, editieren", "edit, pencil, change, write, modify", "editar, lápiz, cambiar, escribir, modificar",
       "modifica, matita, cambiare, scrivere", "modifier, crayon, éditer, écrire, changer"),
     "Bleistift, schräg", "Bearbeiten"),
    ("format", "Format", T("Format", "Format", "Formato", "Formato", "Format"),
     T("Format, Pinsel, formatieren, Format übertragen, Stil", "format, brush, paintbrush, style, format painter",
       "formato, pincel, estilo, dar formato", "formato, pennello, stile, formattare", "format, pinceau, style, mettre en forme"),
     "Pinsel, schräg", "Format"),
    ("copy", "Copy", T("Kopieren", "Copy", "Copiar", "Copia", "Copier"),
     T("Kopieren, Kopie, duplizieren, Zwischenablage, Seiten", "copy, duplicate, clipboard, pages", "copiar, copia, duplicar, portapapeles",
       "copia, duplicare, appunti, pagine", "copier, copie, dupliquer, presse-papiers"),
     "zwei Blätter hintereinander", "Kopieren"),
    ("cut", "Cut", T("Ausschneiden", "Cut", "Cortar", "Taglia", "Couper"),
     T("Ausschneiden, Schere, schneiden, Zwischenablage, entfernen", "cut, scissors, clipboard, remove", "cortar, tijeras, portapapeles, recortar",
       "taglia, forbici, appunti, ritagliare", "couper, ciseaux, presse-papiers, découper"),
     "Schere", "Ausschneid…"),
    ("paste", "Paste", T("Einfügen", "Paste", "Pegar", "Incolla", "Coller"),
     T("Einfügen, Zwischenablage, Klemmbrett, ablegen", "paste, clipboard, insert, put", "pegar, portapapeles, insertar, colocar",
       "incolla, appunti, inserire, blocco appunti", "coller, presse-papiers, insérer, placer"),
     "Klemmbrett", "Einfügen"),
    ("delete", "Delete", T("Löschen", "Delete", "Eliminar", "Elimina", "Supprimer"),
     T("Löschen, Papierkorb, Mülleimer, entfernen, wegwerfen", "delete, trash, bin, remove, discard", "eliminar, papelera, borrar, quitar, descartar",
       "elimina, cestino, cancellare, rimuovere", "supprimer, corbeille, effacer, jeter, poubelle"),
     "Papierkorb mit Deckel", "Löschen"),
    ("undo", "Undo", T("Rückgängig", "Undo", "Deshacer", "Annulla", "Annuler"),
     T("Rückgängig, zurücknehmen, widerrufen, Pfeil, letzter Schritt", "undo, revert, step back, arrow, last action",
       "deshacer, revertir, flecha, paso atrás", "annulla, ripristina, freccia, passo indietro", "annuler, défaire, flèche, retour arrière"),
     "Wendepfeil nach links", "Rückgängig"),
    ("redo", "Redo", T("Wiederholen", "Redo", "Rehacer", "Ripeti", "Rétablir"),
     T("Wiederholen, wiederherstellen, erneut, Pfeil, nächster Schritt", "redo, repeat, restore, arrow, again",
       "rehacer, repetir, restaurar, flecha", "ripeti, rifare, ripristina, freccia", "rétablir, refaire, répéter, flèche"),
     "Wendepfeil nach rechts", "Wiederholen"),
    ("upload", "Upload", T("Hochladen", "Upload", "Subir", "Carica", "Charger"),
     T("Hochladen, Upload, senden, Pfeil nach oben, übertragen", "upload, send, arrow up, transfer", "subir, cargar, enviar, flecha arriba",
       "carica, upload, inviare, freccia su", "charger, téléverser, envoyer, flèche haut"),
     "Pfeil nach oben aus einer Schale", "Hochladen"),
    ("download", "Download", T("Herunterladen", "Download", "Descargar", "Scarica", "Télécharger"),
     T("Herunterladen, Download, speichern, Pfeil nach unten, übertragen", "download, save, arrow down, transfer",
       "descargar, bajar, guardar, flecha abajo", "scarica, download, salvare, freccia giù", "télécharger, enregistrer, flèche bas, récupérer"),
     "Pfeil nach unten in eine Schale", "Herunterlad…"),
    ("information", "Information", T("Information", "Information", "Información", "Informazioni", "Information"),
     T("Information, Info, Hinweis, Details, i", "information, info, hint, details, i", "información, info, aviso, detalles",
       "informazioni, info, suggerimento, dettagli", "information, info, indication, détails"),
     "Kreis mit i", "Information…"),
    ("faq", "FAQ", T("Häufige Fragen", "FAQ", "Preguntas frecuentes", "Domande frequenti", "Questions fréquentes"),
     T("Häufige Fragen, FAQ, Fragezeichen, Hilfe, Frage", "FAQ, frequently asked questions, question mark, help, question",
       "preguntas frecuentes, FAQ, signo de interrogación, ayuda", "domande frequenti, FAQ, punto interrogativo, aiuto",
       "questions fréquentes, FAQ, point d'interrogation, aide"),
     "Kreis mit Fragezeichen", "Häufig gestellte Fr…"),
    ("more", "More", T("Mehr", "More", "Más", "Altro", "Plus"),
     T("Mehr, drei Punkte, weitere Optionen, Menü, Auslassung", "more, three dots, more options, menu, ellipsis",
       "más, tres puntos, más opciones, menú", "altro, tre punti, altre opzioni, menu", "plus, trois points, plus d'options, menu"),
     "drei Punkte", "Mehr"),
]


def ui_masters():
    """the masters of the table and their SVG files; the comment names the motif and Visio's name"""
    comment = FAMILY["ui"][2]
    ms, svgs = [], {}
    for file, nu, names, kw, motif, visio in UI:
        m, s = icon_master("ui", (file, nu, names, kw, ART[file]), visio)
        m.comment = f"{names['de']}: {motif}.\n{comment}.\nVisio: „{visio}“."
        ms.append(m)
        svgs.update(s)
    return ms, svgs


def masters(folder):
    if folder == "wf_icons":
        return ui_masters()
    return [], {}

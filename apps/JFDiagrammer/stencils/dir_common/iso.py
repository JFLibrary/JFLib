#!/usr/bin/env python3
# dir_common/iso.py -- (JD48) the isometric view of the directions map 3-D (SH-221): SVG drawings in the tone
# colours of symbols/draw3d.py (JD37), so icon3d_common/tones.inc makes them tones of the shape's fill.
#
# The view: the ground plane in the 2:1 isometric of maps and games (the ground axes 26.57 degrees below the
# horizontal), z up.  One ground cell (1 x 1) is a diamond 2U wide and U high; a tile master is one cell (or 2 x 1
# for a long piece), 20 x 10 mm on paper (US 0.8 x 0.4 in): tiles laid on the grid of their diamonds fit without a
# gap.  Light from the upper left as in JD37: tops light (`top`), the faces towards the lower left (+v) `front`, the
# faces towards the lower right (+u) `side`, openings and shadows `deep`, marks and windows `screen`; the outline
# `ink` is fixed.  Ground pieces (roads, water, grass) have no outline, so tiles side by side flow into each other.
#
#   P(u, v, z) -> (x, y)      a point of the world on the SVG (y down)
#   ground(pts, role)         a polygon on the ground (u, v pairs), no outline
#   box(u0, v0, u1, v1, z0, z1, top=, front=, side=)   a block: the two visible walls and the top
#   prism_roof(...)           a gable roof over a box
#   svg_iso(title, body, cols, rows, height)            the SVG frame: viewBox of cols x rows cells and `height`
#                                                       cells of height above the ground

import os
import sys

HERE = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(HERE, "symbols"))

from draw3d import ROLES, fmt  # noqa: E402

U = 16.0          # viewBox units per half diamond width (a cell is 2U x U)


class View:
    """the projection of one SVG: the origin (u = v = 0, z = 0) at (ox, oy) of the viewBox"""

    def __init__(self, ox, oy):
        self.ox, self.oy = ox, oy

    def P(self, u, v, z=0.0):
        return (self.ox + (u - v) * U, self.oy + (u + v) * U * 0.5 - z * U)


def pts(points):
    return " ".join(f"{fmt(x)},{fmt(y)}" for x, y in points)


def polygon(points, role, stroke=True, width=None):
    s = "" if stroke else ' stroke="none"'
    w = f' stroke-width="{fmt(width)}"' if width else ""
    return f'  <polygon class="{role}" points="{pts(points)}" fill="{ROLES[role]}"{s}{w}/>\n'


def polyline(points, role="ink", width=None, close=False):
    w = f' stroke-width="{fmt(width)}"' if width else ""
    tag = "polygon" if close else "polyline"
    col = ROLES[role]
    return f'  <{tag} class="{role}" points="{pts(points)}" fill="none" stroke="{col}"{w}/>\n'


def ground(view, uv, role, z=0.0, stroke=False):
    """a polygon on the ground (or at height z): uv pairs"""
    return polygon([view.P(u, v, z) for u, v in uv], role, stroke)


def box(view, u0, v0, u1, v1, z0, z1, top="top", front="front", side="side", stroke=True):
    """a block over the ground rectangle u0..u1 x v0..v1 from z0 to z1: the wall at v = v1 (front, towards the lower
    left), the wall at u = u1 (side, towards the lower right), then the top"""
    P = view.P
    out = polygon([P(u0, v1, z0), P(u1, v1, z0), P(u1, v1, z1), P(u0, v1, z1)], front, stroke)
    out += polygon([P(u1, v0, z0), P(u1, v1, z0), P(u1, v1, z1), P(u1, v0, z1)], side, stroke)
    out += polygon([P(u0, v0, z1), P(u1, v0, z1), P(u1, v1, z1), P(u0, v1, z1)], top, stroke)
    return out


def roof(view, u0, v0, u1, v1, z0, ridge, along="u", left="top", right="side", gable="front"):
    """a gable roof over the rectangle at height z0 with its ridge at z0 + ridge, the ridge along u or v"""
    P = view.P
    if along == "u":
        vm = (v0 + v1) * 0.5
        out = polygon([P(u0, v0, z0), P(u1, v0, z0), P(u1, vm, z0 + ridge), P(u0, vm, z0 + ridge)], left)
        out += polygon([P(u0, v1, z0), P(u1, v1, z0), P(u1, vm, z0 + ridge), P(u0, vm, z0 + ridge)], right)
        out += polygon([P(u1, v0, z0), P(u1, v1, z0), P(u1, vm, z0 + ridge)], gable)
    else:
        um = (u0 + u1) * 0.5
        out = polygon([P(u0, v0, z0), P(u0, v1, z0), P(um, v1, z0 + ridge), P(um, v0, z0 + ridge)], left)
        out += polygon([P(u1, v0, z0), P(u1, v1, z0), P(um, v1, z0 + ridge), P(um, v0, z0 + ridge)], right)
        out += polygon([P(u0, v1, z0), P(u1, v1, z0), P(um, v1, z0 + ridge)], gable)
    return out


def windows(view, face, u0, u1, v0, v1, z0, z1, cols, rows, role="screen", inset=0.18):
    """a grid of windows on the wall `face` ("front": v = v1 from u0 to u1, "side": u = u1 from v0 to v1)"""
    P = view.P
    out = ""
    for r in range(rows):
        for c in range(cols):
            a0 = c / cols + inset / cols
            a1 = (c + 1) / cols - inset / cols
            b0 = z0 + (z1 - z0) * (r / rows + inset / rows)
            b1 = z0 + (z1 - z0) * ((r + 1) / rows - inset / rows)
            if face == "front":
                ua, ub = u0 + (u1 - u0) * a0, u0 + (u1 - u0) * a1
                q = [P(ua, v1, b0), P(ub, v1, b0), P(ub, v1, b1), P(ua, v1, b1)]
            else:
                va, vb = v0 + (v1 - v0) * a0, v0 + (v1 - v0) * a1
                q = [P(u1, va, b0), P(u1, vb, b0), P(u1, vb, b1), P(u1, va, b1)]
            out += polygon(q, role, stroke=False)
    return out


def svg_iso(title, body, view_w, view_h):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {fmt(view_w)} {fmt(view_h)}" width="{fmt(view_w * 4)}" '
            f'height="{fmt(view_h * 4)}"\n     fill="none" stroke="#2E343B" stroke-width="0.6" stroke-linejoin="round" '
            'stroke-linecap="round">\n'
            f"  <title>{title}</title>\n" + body + "</svg>\n")


def frame(cols, rows, height):
    """the view and the viewBox of a drawing over cols (u) x rows (v) cells with `height` cells above the ground: the
    cell (0, 0) at the top of the ground diamond"""
    w = (cols + rows) * U
    h = (cols + rows) * U * 0.5 + height * U
    view = View(rows * U, height * U)
    return view, w, h


def size_mm(view_w, view_h):
    """the paper size of a drawing: U viewBox units are 10 mm (US 0.4 in)"""
    k = 10.0 / U
    return view_w * k, view_h * k

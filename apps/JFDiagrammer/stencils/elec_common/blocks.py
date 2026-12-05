# blocks.py -- (JD35) helpers for the electrical tables of make_electrical.py: formula coordinates
# for masters whose height follows a choice, the IEC 60617-12 marks of binary elements (negation,
# dynamic input), labels from the stroke font, and the shared text of the variants.
#
# Formula coordinates: a master with Sym(height=...) changes its height, so its drawing cannot be in
# shares of the box.  Lengths are then shares of the (fixed) width, which also gives the US measure
# (the width is 0.8 in where it is 20 mm):
#     yb(w, 5)   -> "Width*0.25"            5 mm above the bottom edge (w the width in mm)
#     yt(w, 5)   -> "Height-Width*0.25"     5 mm below the top edge
#     top(items, w, h0)   moves drawn items (numbers, drawn for the height h0) to the top edge
#     bottom(items, w)    keeps them on the bottom edge

from make_electrical import T, Item, Path, n

LANG_NUM = lambda v: T(v, v, v, v, v)  # noqa: E731 -- a choice that reads the same in every language


def yb(w, mm):
    return "0" if abs(mm) < 1e-9 else f"Width*{n(mm / w)}"


def yt(w, mm):
    return "Height" if abs(mm) < 1e-9 else f"Height-Width*{n(mm / w)}"


def _map_items(items, fy):
    out = []
    for it in items:
        f = it.fig
        if isinstance(f, tuple) and f[0] == "circle":
            _, cx, cy, r = f
            nf = ("circle", cx, fy(cy) if not isinstance(cy, str) else cy, r)
        else:
            segs = []
            for sg in f.segs:
                if sg[0] in ("M", "L"):
                    segs.append((sg[0], sg[1], fy(sg[2]) if not isinstance(sg[2], str) else sg[2]))
                else:  # ("A", x, y, mx, my)
                    segs.append(("A", sg[1], fy(sg[2]) if not isinstance(sg[2], str) else sg[2], sg[3],
                                 fy(sg[4]) if not isinstance(sg[4], str) else sg[4]))
            nf = Path(segs, f.closed)
        out.append(Item(it.kind, nf, it.show))
    return out


def top(items, w, h0):
    """the items (drawn for a box h0 mm high) fixed to the top edge"""
    return _map_items(items, lambda y: yt(w, h0 - y))


def bottom(items, w):
    """the items fixed to the bottom edge"""
    return _map_items(items, lambda y: yb(w, y))


def neg_circle(x, y, r=0.8, side="R", show=None):
    """the negation (IEC 60617-12): a small circle outside the edge x at the line y; side "R" for an
    output on the right edge, "L" for an input on the left"""
    from make_electrical import circle
    cx = x + r if side == "R" else x - r
    return circle(cx, y, r, kind="line", show=show)


def dynamic(x, y, d=1.2, side="L", show=None):
    """the dynamic input (IEC 60617-12, edge-triggered): a small open triangle inside the edge x"""
    from make_electrical import line
    k = 1 if side == "L" else -1
    return line((x, y + d), (x + k * d * 1.3, y), (x, y - d), show=show)


# ---------------------------------------------------------------- texts of the variants
KIND = T("Art", "Kind", "Tipo", "Tipo", "Type")
INPUTS = T("Eingänge", "Inputs", "Entradas", "Ingressi", "Entrées")
INPUTS_PROMPT = T("Anzahl der Eingänge (das Symbol wächst mit)", "Number of inputs (the symbol grows with it)",
                  "Número de entradas (el símbolo crece con ellas)", "Numero di ingressi (il simbolo cresce con essi)",
                  "Nombre d'entrées (le symbole grandit avec elles)")

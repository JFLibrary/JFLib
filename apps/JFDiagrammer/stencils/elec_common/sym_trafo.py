# sym_trafo.py -- (JD35) the symbols of "Transformatoren und Wicklungen" (stencils/elec_transformers,
# SH-072) for make_electrical.py, first part (probe sheet): transformers in the winding form and in the
# circle form with the vector group, after IEC 60617-6 in its DIN EN form (F14), drawn anew.  Upright
# like a single-line diagram: the primary at the top, the secondary at the bottom.  Coordinates in mm
# inside the box (x right, y up); boxes multiples of 10 mm, terminals on the 5 mm grid.

import math

from make_electrical import T, Sym, Choice, line, rect, circle, body, ink, path

SYMBOLS = []
CAT = "Electrical;Transformer"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def r3(v):
    return round(v, 3)


def vhumps(x, y0, y1, count, right=True, show=None):
    """a winding upright: `count` half circles from (x, y0) up to (x, y1), bulging to the right or left"""
    h = (y1 - y0) / count
    r = h / 2
    segs = [("M", x, y0)]
    for k in range(count):
        a = y0 + k * h
        segs.append(("A", x, r3(a + h), r3(x + (r if right else -r)), r3(a + r)))
    return path(segs, show=show)


def star(cx, cy, r, show=None):
    """the star connection (IEC 60617-6): three strokes from the middle, one up"""
    out = []
    for deg in (90, 210, 330):
        a = math.radians(deg)
        out.append(line((r3(cx), r3(cy)), (r3(cx + r * math.cos(a)), r3(cy + r * math.sin(a))), show=show))
    return out


def delta(cx, cy, r, show=None):
    """the delta connection (IEC 60617-6): a triangle, point up"""
    pts = [(r3(cx + r * math.cos(math.radians(d))), r3(cy + r * math.sin(math.radians(d)))) for d in (90, 210, 330)]
    return [line(pts[0], pts[1], pts[2], pts[0], show=show)]


def zigzag(cx, cy, r, show=None):
    """the zigzag (interconnected star) connection: each arm of the star bent at its middle"""
    out = []
    for deg in (90, 210, 330):
        a, b = math.radians(deg), math.radians(deg + 60)
        m = (cx + r * 0.55 * math.cos(a), cy + r * 0.55 * math.sin(a))
        e = (m[0] + r * 0.5 * math.cos(b), m[1] + r * 0.5 * math.sin(b))
        out.append(line((r3(cx), r3(cy)), (r3(m[0]), r3(m[1])), (r3(e[0]), r3(e[1])), show=show))
    return out


# ---------------------------------------------------------------- transformer, winding form (06-09-01 form 2)
add(Sym(
    "Transformer", "transformer", 20, 20,
    T("Transformator", "Transformer", "Transformador", "Trasformatore", "Transformateur"),
    T("Transformator mit zwei Wicklungen nach IEC 60617-6 (Wicklungsform): Primärwicklung links, Sekundärwicklung rechts, dazwischen der Kern.",
      "Transformer with two windings to IEC 60617-6 (winding form): primary on the left, secondary on the right, the core between.",
      "Transformador de dos devanados según IEC 60617-6 (forma de devanados): primario a la izquierda, secundario a la derecha, el núcleo entre ambos.",
      "Trasformatore a due avvolgimenti secondo IEC 60617-6 (forma ad avvolgimenti): primario a sinistra, secondario a destra, il nucleo in mezzo.",
      "Transformateur à deux enroulements selon la CEI 60617-6 (forme à enroulements) : primaire à gauche, secondaire à droite, le noyau entre les deux."),
    T("Transformator, Trafo, Übertrager, Wicklung, Kern, Netztrafo, Spannungswandler, IEC 60617-6",
      "transformer, windings, core, mains transformer, coupling transformer, voltage transformer, IEC 60617-6",
      "transformador, devanados, núcleo, transformador de red, transformador de tensión, IEC 60617-6",
      "trasformatore, avvolgimenti, nucleo, trasformatore di rete, trasformatore di tensione, IEC 60617-6",
      "transformateur, enroulements, noyau, transformateur d'alimentation, transformateur de tension, CEI 60617-6"),
    [(0, 20, "L"), (0, 0, "L"), (20, 20, "R"), (20, 0, "R")],
    [line((0, 20), (6, 20), (6, 16)), line((0, 0), (6, 0), (6, 4)), vhumps(6, 4, 16, 4, True),
     line((20, 20), (14, 20), (14, 16)), line((20, 0), (14, 0), (14, 4)), vhumps(14, 4, 16, 4, False),
     line((9.3, 3), (9.3, 17), show="User.Core=1"), line((10.7, 3), (10.7, 17), show="User.Core=1")],
    text="top",
    choices=[Choice("Core", T("Kern", "Core", "Núcleo", "Nucleo", "Noyau"),
                    T("Mit Magnetkern (zwei Linien zwischen den Wicklungen)", "With a magnetic core (two lines between the windings)",
                      "Con núcleo magnético (dos líneas entre los devanados)", "Con nucleo magnetico (due linee tra gli avvolgimenti)",
                      "Avec noyau magnétique (deux lignes entre les enroulements)"),
                    None, 1, T("Magnetkern", "Magnetic core", "Núcleo magnético", "Nucleo magnetico", "Noyau magnétique"))],
    comment="Transformator mit zwei Wicklungen (IEC 60617-6, Form 2, Wicklungsform): je Wicklung vier Halbkreise\n"
            "3 mm, die Primärwicklung links (Anschlüsse links oben und unten), die Sekundärwicklung rechts, der\n"
            "Magnetkern als zwei Linien dazwischen (im Kontextmenü abschaltbar: Luftübertrager).",
))

# ---------------------------------------------------------------- transformer, circle form (06-09-01 form 1)
GROUPS = [
    (T("Ohne Angabe", "Not stated", "Sin indicar", "Non indicato", "Non indiqué"), None, None),
    (T("Yy", "Yy", "Yy", "Yy", "Yy"), "star", "star"),
    (T("Yd", "Yd", "Yd", "Yd", "Yd"), "star", "delta"),
    (T("Dy", "Dy", "Dy", "Dy", "Dy"), "delta", "star"),
    (T("Dd", "Dd", "Dd", "Dd", "Dd"), "delta", "delta"),
    (T("Yz", "Yz", "Yz", "Yz", "Yz"), "star", "zigzag"),
]
FORMS = {"star": star, "delta": delta, "zigzag": zigzag}
circ = [circle(10, 13, 4.5, kind="line"), circle(10, 7, 4.5, kind="line"), line((10, 20), (10, 17.5)), line((10, 0), (10, 2.5))]
for k, (_, up, lo) in enumerate(GROUPS):
    if up:
        circ += FORMS[up](10, 14.1, 2.1, show=f"User.Group={k}")
        circ += FORMS[lo](10, 5.9, 2.1, show=f"User.Group={k}")
add(Sym(
    "Transformer (circles)", "transformer_circles", 20, 20,
    T("Transformator (Kreise)", "Transformer (circles)", "Transformador (círculos)", "Trasformatore (cerchi)", "Transformateur (cercles)"),
    T("Transformator in Kreisform nach IEC 60617-6 (einpolige Darstellung) mit der Schaltgruppe in den Kreisen (Stern, Dreieck, Zickzack).",
      "Transformer in the circle form to IEC 60617-6 (single-line) with the vector group in the circles (star, delta, zigzag).",
      "Transformador en forma de círculos según IEC 60617-6 (unifilar) con el grupo de conexión en los círculos (estrella, triángulo, zigzag).",
      "Trasformatore in forma di cerchi secondo IEC 60617-6 (unifilare) con il gruppo di collegamento nei cerchi (stella, triangolo, zigzag).",
      "Transformateur en forme de cercles selon la CEI 60617-6 (unifilaire) avec le couplage dans les cercles (étoile, triangle, zigzag)."),
    T("Transformator, Drehstromtransformator, Schaltgruppe, Stern, Dreieck, Zickzack, Dy, Yd, einpolig, IEC 60617-6",
      "transformer, three-phase transformer, vector group, star, delta, zigzag, Dy, Yd, single-line, IEC 60617-6",
      "transformador, trifásico, grupo de conexión, estrella, triángulo, zigzag, unifilar, IEC 60617-6",
      "trasformatore, trifase, gruppo vettoriale, stella, triangolo, zigzag, unifilare, IEC 60617-6",
      "transformateur, triphasé, couplage, étoile, triangle, zigzag, unifilaire, CEI 60617-6"),
    [(10, 20, "U"), (10, 0, "D")],
    circ,
    text="right",
    choices=[Choice("Group", T("Schaltgruppe", "Vector group", "Grupo de conexión", "Gruppo vettoriale", "Couplage"),
                    T("Schaltung der Ober- und der Unterspannungswicklung", "Connection of the high- and the low-voltage winding",
                      "Conexión del devanado de alta y de baja tensión", "Collegamento dell'avvolgimento di alta e di bassa tensione",
                      "Couplage de l'enroulement haute et basse tension"),
                    [g[0] for g in GROUPS], 3)],
    comment="Transformator mit zwei Wicklungen in Kreisform (IEC 60617-6, Form 1, einpolig): zwei Kreise 9 mm, die\n"
            "sich überschneiden; Oberspannung oben, Unterspannung unten.  Schaltgruppe im Kontextmenü (Stern, Dreieck,\n"
            "Zickzack als Kennzeichen nach IEC 60617-6 in den Kreisen), voreingestellt Dy.  Visios „Transformator 2“\n"
            "und „3-Phasen-Transformator“.",
))

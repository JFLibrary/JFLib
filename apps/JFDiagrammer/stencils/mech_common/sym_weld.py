# sym_weld.py -- (JD41) the masters of "Schweißsymbole" (stencils/mech_welding, SH-084) for make_mech.py,
# first part (probe sheet): the complete welding symbol after ISO 2553 (system A) and the first
# elementary symbols.  Paper size (annot.py).  The elementary symbols (weld_items, KINDS), the
# supplementary ones (contour_items, backing_items) and xform() serve sym_weld2.py as well.
#
# The welding symbol: a reference line (solid, 40 mm) with the identification line (dashed) 1.5 mm
# below it, an arrow line from its left end to a yellow handle with a filled arrowhead, the weld
# symbol on the reference line (arrow side: above the solid line) or under the dashed line (other
# side), both for a symmetric weld (no dashed line then); left of the symbol the size (a5), right
# of it the length (n x l (e)) as text fields from the shape data; at the right end the tail with
# the process number when there is one; at the junction the all-around circle and the field weld
# flag when chosen.  The elementary symbols are those of ISO 2553:2019 table 1 (system A); resistance
# spot and seam welds sit centred on the reference line (no side), all others on their side.  The
# supplementary symbols of the weld surface (flat, convex, concave, toes blended smoothly) stand
# above the symbol (parallel to the face of a fillet weld), the backing strip (M, MR) and the
# backing run on the side opposite the symbol.

import math

from make_pid import T, line, circle, arc, ink, path, Item, Path
from annot import Annot, u, text_part, toggle_action, list_actions, list_prop, bool_prop, text_prop, LANGS
from fluid import dashed
from strokes import text as strokes

SYMBOLS = []


def add(a):
    SYMBOLS.append(a)
    return a


YR = 10.0          # the reference line
YI = 8.5           # the identification line (dashed)
CX = 20.0          # the middle of the symbol
R45 = math.sqrt(0.5)


def _q(cx, cy, r, a0, a1):
    """a circular arc around (cx, cy) from the angle a0 to a1 (degrees) as an item"""
    p = lambda a: (round(cx + r * math.cos(math.radians(a)), 4), round(cy + r * math.sin(math.radians(a)), 4))  # noqa: E731
    (x0, y0), (x1, y1), (xm, ym) = p(a0), p(a1), p((a0 + a1) / 2)
    return arc(x0, y0, x1, y1, xm, ym)


def weld_items(kind, up):
    """the elementary symbol `kind` (ISO 2553 table 1) on a line at y = 0, drawn upwards (`up`) or
    downwards, its middle at x = 0 (paper mm): a list of make_pid items"""
    s = 1 if up else -1
    if kind == "fillet":
        return [line((-2.2, 0), (-2.2, s * 4.4), (2.2, 0))]
    if kind == "square":
        return [line((-1.2, 0), (-1.2, s * 4)), line((1.2, 0), (1.2, s * 4))]
    if kind == "v":
        return [line((-2.6, s * 4.4), (0, 0), (2.6, s * 4.4))]
    if kind == "bevel":
        return [line((-1.4, s * 4.4), (-1.4, 0), (1.8, s * 4.4))]
    if kind == "y":
        return [line((-2.2, s * 4.4), (0, s * 1.8), (2.2, s * 4.4)), line((0, s * 1.8), (0, 0))]
    if kind == "hy":
        return [line((-1.0, 0), (-1.0, s * 4.4)), line((-1.0, s * 1.8), (1.6, s * 4.4))]
    if kind == "u":
        return [line((0, 0), (0, s * 2.2)), _q(0, s * 4.4, 2.2, 180, 360) if up else _q(0, -4.4, 2.2, 180, 0)]
    if kind == "hu":
        return [line((-1.0, 0), (-1.0, s * 4.4)), _q(-1.0, s * 4.4, 2.2, -90, 0) if up else _q(-1.0, -4.4, 2.2, 90, 0)]
    if kind == "steep_v":
        return [line((-1.8, s * 4.4), (-0.7, 0), (0.7, 0), (1.8, s * 4.4))]
    if kind == "steep_hv":
        return [line((-0.8, s * 4.4), (-0.8, 0), (0.4, 0), (1.4, s * 4.4))]
    if kind == "flare_v":
        if up:
            return [_q(-3.0, 0, 2.6, 0, 90), _q(3.0, 0, 2.6, 180, 90)]
        return [_q(-3.0, 0, 2.6, 0, -90), _q(3.0, 0, 2.6, 180, 270)]
    if kind == "flare_hv":
        return [line((-1.2, 0), (-1.2, s * 3.4)), _q(2.8, 0, 2.6, 180, 90) if up else _q(2.8, 0, 2.6, 180, 270)]
    if kind in ("flanged", "flanged_corner"):
        left = [line((-0.6, 0), (-0.6, s * 4.4))] if kind == "flanged_corner" else \
            [_q(-3.0, s * 2.4, 2.4, -90, 0) if up else _q(-3.0, -2.4, 2.4, 90, 0), line((-0.6, s * 2.4), (-0.6, s * 4.4))]
        right = [_q(3.0, s * 2.4, 2.4, 270, 180) if up else _q(3.0, -2.4, 2.4, 90, 180), line((0.6, s * 2.4), (0.6, s * 4.4))]
        return left + right
    if kind == "edge":
        return [line((-1.6, 0), (-1.6, s * 4.0), (1.6, s * 4.0), (1.6, 0)), line((0, 0), (0, s * 4.0))]
    if kind == "plug":
        return [line((-2.4, 0), (-2.4, s * 2.6), (2.4, s * 2.6), (2.4, 0))]
    if kind == "spot":
        return [circle(0, 0, 2.2, kind="line")]
    if kind == "spot_fusion":
        return [circle(0, s * 2.2, 2.2, kind="line")]
    if kind == "seam":
        return [circle(0, 0, 2.2, kind="line"), line((-3.0, 0.9), (3.0, 0.9)), line((-3.0, -0.9), (3.0, -0.9))]
    if kind == "seam_fusion":
        return [circle(0, s * 2.2, 2.2, kind="line"), line((-3.0, s * 3.1), (3.0, s * 3.1)), line((-3.0, s * 1.3), (3.0, s * 1.3))]
    if kind == "stud":
        d = 2.2 * R45
        return [circle(0, s * 2.2, 2.2, kind="line"), line((-d, s * (2.2 - d)), (d, s * (2.2 + d))), line((-d, s * (2.2 + d)), (d, s * (2.2 - d)))]
    if kind == "overlay":
        return [_q(-1.6, 0, 1.6, 180, 0) if up else _q(-1.6, 0, 1.6, 180, 360), _q(1.6, 0, 1.6, 180, 0) if up else _q(1.6, 0, 1.6, 180, 360)]
    if kind == "stake":
        return [line((-1.0, s * 4.4), (1.0, s * 4.4), (0, 0), (-1.0, s * 4.4))]
    if kind == "backing":
        return [line((-2.4, 0), (2.4, 0)), arc(-2.4, 0, 2.4, 0, 0, s * 1.8)]
    raise SystemExit(f"weld: unbekannte Naht {kind}")


# key, name; the order is the list of the shape data (fillet stays first: the welding symbol's default)
KINDS = [
    ("fillet", T("Kehlnaht", "Fillet weld", "Soldadura en ángulo", "Saldatura d'angolo", "Soudure d'angle")),
    ("square", T("I-Naht", "Square butt weld", "Soldadura a tope recta", "Saldatura testa a testa a I", "Soudure bord à bord")),
    ("v", T("V-Naht", "Single-V butt weld", "Soldadura en V", "Saldatura a V", "Soudure en V")),
    ("bevel", T("HV-Naht", "Single-bevel butt weld", "Soldadura en 1/2 V", "Saldatura a 1/2 V", "Soudure en demi-V")),
    ("y", T("Y-Naht", "Single-V butt weld with broad root face", "Soldadura en Y", "Saldatura a Y", "Soudure en Y")),
    ("hy", T("HY-Naht", "Single-bevel butt weld with broad root face", "Soldadura en 1/2 Y", "Saldatura a 1/2 Y", "Soudure en demi-Y")),
    ("u", T("U-Naht", "Single-U butt weld", "Soldadura en U", "Saldatura a U", "Soudure en U")),
    ("hu", T("HU-Naht (J-Naht)", "Single-J butt weld", "Soldadura en J", "Saldatura a J", "Soudure en J")),
    ("steep_v", T("Steilflankennaht", "Steep-flanked single-V butt weld", "Soldadura en V de flancos rectos", "Saldatura a V a fianchi ripidi",
                  "Soudure en V à flancs raides")),
    ("steep_hv", T("Halb-Steilflankennaht", "Steep-flanked single-bevel butt weld", "Soldadura en 1/2 V de flancos rectos",
                   "Saldatura a 1/2 V a fianchi ripidi", "Soudure en demi-V à flancs raides")),
    ("flare_v", T("Aufgeweitete Y-Naht (Bördel-V)", "Flare-V butt weld", "Soldadura en V abocinada", "Saldatura a V svasata", "Soudure en V évasée")),
    ("flare_hv", T("Aufgeweitete HY-Naht (Bördel-HV)", "Flare-bevel butt weld", "Soldadura en 1/2 V abocinada", "Saldatura a 1/2 V svasata",
                   "Soudure en demi-V évasée")),
    ("flanged", T("Bördelnaht", "Flanged butt weld", "Soldadura con bordes levantados", "Saldatura a lembi rialzati", "Soudure sur bords relevés")),
    ("edge", T("Stirnnaht", "Edge weld", "Soldadura de canto", "Saldatura di bordo", "Soudure sur chant")),
    ("plug", T("Lochnaht", "Plug weld", "Soldadura de tapón", "Saldatura a tappo", "Soudure en bouchon")),
    ("spot", T("Punktnaht", "Spot weld", "Soldadura por puntos", "Saldatura a punti", "Soudure par points")),
    ("spot_fusion", T("Schmelzpunktnaht", "Fusion spot weld", "Soldadura por puntos por fusión", "Saldatura a punti per fusione",
                      "Soudure par points par fusion")),
    ("seam", T("Rollennaht", "Resistance seam weld", "Soldadura por roldana", "Saldatura a rulli", "Soudure à la molette")),
    ("seam_fusion", T("Schmelzliniennaht", "Fusion seam weld", "Soldadura continua por fusión", "Saldatura continua per fusione",
                      "Soudure continue par fusion")),
    ("stud", T("Bolzenschweißung", "Stud weld", "Soldadura de espárragos", "Saldatura di prigionieri", "Soudage de goujons")),
    ("overlay", T("Auftragschweißung", "Overlay weld", "Recargue por soldadura", "Riporto di saldatura", "Rechargement par soudage")),
    ("stake", T("Stichnaht", "Stake weld", "Soldadura pasante", "Saldatura passante", "Soudure traversante")),
    ("backing", T("Gegenlage", "Backing run", "Pasada de respaldo", "Ripresa al rovescio", "Reprise à l'envers")),
]
# the symbols centred on the reference line (no side, ISO 2553 table 1 system A)
CENTRED = ("spot", "seam")
# the height of each symbol above its line (paper mm): the surface symbol stands 1 mm above it
TOP = {"fillet": 4.4, "square": 4.0, "v": 4.4, "bevel": 4.4, "y": 4.4, "hy": 4.4, "u": 4.4, "hu": 4.4, "steep_v": 4.4,
       "steep_hv": 4.4, "flare_v": 2.6, "flare_hv": 3.4, "flanged": 4.4, "edge": 4.0, "plug": 2.6, "spot": 2.2,
       "spot_fusion": 4.4, "seam": 2.2, "seam_fusion": 4.4, "stud": 4.4, "overlay": 1.6, "stake": 4.4, "backing": 1.8}

CONTOURS = [T("Ohne Angabe", "Not specified", "Sin indicación", "Non indicata", "Non indiquée"),
            T("Flach", "Flat (flush)", "Plana", "Piana", "Plate"),
            T("Gewölbt", "Convex", "Convexa", "Convessa", "Convexe"),
            T("Hohl", "Concave", "Cóncava", "Concava", "Concave"),
            T("Kerbfrei", "Toes blended smoothly", "Transición suave", "Raccordo dolce", "Raccordement progressif")]
L_CONTOUR = T("Nahtoberfläche", "Weld surface", "Superficie del cordón", "Superficie del cordone", "Surface du cordon")
P_CONTOUR = T("Zusatzsymbol der Nahtoberfläche nach ISO 2553 (über dem Grundsymbol)",
              "Supplementary symbol of the weld surface to ISO 2553 (above the elementary symbol)",
              "Símbolo suplementario de la superficie según ISO 2553 (sobre el símbolo elemental)",
              "Simbolo supplementare della superficie secondo ISO 2553 (sopra il simbolo elementare)",
              "Symbole supplémentaire de la surface selon l'ISO 2553 (au-dessus du symbole élémentaire)")


def contour_items(c, s=1):
    """the surface symbol `c` (index of CONTOURS, 1 to 4) on a base line at y = 0, away from the weld
    upwards (`s` 1) or downwards (-1), its middle at x = 0"""
    if c == 1:
        return [line((-2.4, 0), (2.4, 0))]
    if c == 2:
        return [arc(-2.4, 0, 2.4, 0, 0, s * 1.0)]
    if c == 3:
        return [arc(-2.4, s * 1.0, 2.4, s * 1.0, 0, 0)]
    if c == 4:
        return [line((0, 0), (0, s * 2.0)), arc(-1.3, s * 1.1, 1.3, s * 1.1, 0, 0)]
    return []


def xform(items, ang, dx, dy, flip=False):
    """make_pid items turned by `ang` degrees about (0, 0), moved by (dx, dy) and mirrored in y
    (`flip`, after the move): lines, arcs and circles"""
    ca, sa = math.cos(math.radians(ang)), math.sin(math.radians(ang))

    def p(x, y):
        x, y = x * ca - y * sa + dx, x * sa + y * ca + dy
        return round(x, 4), round(-y if flip else y, 4)

    out = []
    for it in items:
        fig = it.fig
        if isinstance(fig, tuple) and fig[0] == "circle":
            cx, cy = p(fig[1], fig[2])
            out.append(Item(it.kind, ("circle", cx, cy, fig[3]), it.show))
            continue
        segs = []
        for sg in fig.segs:
            if sg[0] in ("M", "L"):
                segs.append((sg[0],) + p(sg[1], sg[2]))
            elif sg[0] == "A":
                segs.append(("A",) + p(sg[1], sg[2]) + p(sg[3], sg[4]))
            else:
                raise SystemExit(f"weld: xform kann {sg[0]} nicht")
        out.append(Item(it.kind, Path(segs, fig.closed), it.show))
    return out


def fillet_contour(c):
    """the surface symbol `c` parallel to the face of a fillet weld drawn upwards at x = 0: 1 mm off
    the middle of its hypotenuse, turned by -45 degrees"""
    return xform(contour_items(c), -45, R45, 2.2 + R45)


BACKINGS = [T("Keine", "None", "Ninguno", "Nessuno", "Aucun"),
            T("Bleibend (M)", "Permanent (M)", "Permanente (M)", "Permanente (M)", "Permanent (M)"),
            T("Entfernt (MR)", "Removable (MR)", "Removible (MR)", "Rimovibile (MR)", "Amovible (MR)")]
L_BACKING = T("Schweißbadsicherung", "Backing strip", "Respaldo", "Piatto di sostegno", "Support envers")
P_BACKING = T("Unterlage an der Wurzelseite nach ISO 2553: M bleibt, MR wird entfernt (gegenüber dem Grundsymbol)",
              "Backing at the root side to ISO 2553: M stays, MR is removed (opposite the elementary symbol)",
              "Respaldo en la raíz según ISO 2553: M permanece, MR se retira (opuesto al símbolo)",
              "Sostegno al rovescio secondo ISO 2553: M resta, MR si rimuove (opposto al simbolo)",
              "Support à la racine selon l'ISO 2553 : M reste, MR est retiré (à l'opposé du symbole)")


def backing_items(b, s=1):
    """the backing strip symbol (b 1: M, 2: MR, ISO 2553) on a line at y = 0, upwards (`s` 1) or
    downwards: a rectangle open at the line with the letters"""
    if b == 1:
        return [line((-2.3, 0), (-2.3, s * 3.6), (2.3, s * 3.6), (2.3, 0))] + strokes("M", 0, s * 1.8, 2.2, "c")
    # MR: the two letters 0.5 mm apart (the stroke font's own gap looks closed at this size)
    return [line((-3.3, 0), (-3.3, s * 3.6), (3.3, s * 3.6), (3.3, 0))] + strokes("M", -0.9, s * 1.8, 2.0, "c") + strokes("R", 1.0, s * 1.8, 2.0, "c")
SIDES = [T("Pfeilseite", "Arrow side", "Lado de la flecha", "Lato freccia", "Côté flèche"),
         T("Gegenseite", "Other side", "Lado opuesto", "Lato opposto", "Autre côté"),
         T("Beidseitig", "Both sides", "Ambos lados", "Entrambi i lati", "Des deux côtés")]

L_KIND = T("Nahtart", "Weld type", "Tipo de soldadura", "Tipo di saldatura", "Type de soudure")
P_KIND = T("Das Grundsymbol der Naht nach ISO 2553", "The elementary symbol of the weld to ISO 2553",
           "El símbolo elemental de la soldadura según ISO 2553", "Il simbolo elementare della saldatura secondo ISO 2553",
           "Le symbole élémentaire de la soudure selon l'ISO 2553")
L_SIDE = T("Lage", "Side", "Lado", "Lato", "Côté")
P_SIDE = T("Pfeilseite: Symbol an der Volllinie; Gegenseite: an der Strichlinie; beidseitig: symmetrisch ohne Strichlinie",
           "Arrow side: symbol at the solid line; other side: at the dashed line; both: symmetric, no dashed line",
           "Lado de la flecha: símbolo en la línea continua; opuesto: en la discontinua; ambos: simétrica, sin línea discontinua",
           "Lato freccia: simbolo sulla linea continua; opposto: sulla tratteggiata; entrambi: simmetrica, senza tratteggiata",
           "Côté flèche : symbole sur le trait continu ; autre côté : sur le trait interrompu ; les deux : symétrique, sans trait interrompu")


L_BACKRUN = T("Gegenlage", "Backing run", "Pasada de respaldo", "Ripresa al rovescio", "Reprise à l'envers")


def top_formula():
    """User.Top of the welding symbol: the height of the chosen elementary symbol (TOP), grouped by value"""
    by = {}
    for k, (key, _) in enumerate(KINDS):
        by.setdefault(TOP[key], []).append(k)
    common = max(by, key=lambda v: len(by[v]))
    f = f"{common}"
    for v in sorted(by, reverse=True):
        if v == common:
            continue
        ks = by[v]
        cond = f"User.K={ks[0]}" if len(ks) == 1 else "OR(" + ",".join(f"User.K={k}" for k in ks) + ")"
        f = f"IF({cond},{v},{f})"
    return f"({f})*User.U"


def welding_symbol():
    a = Annot(
        "Welding symbol", "welding_symbol",
        T("Schweißangabe", "Welding symbol", "Símbolo de soldadura", "Simbolo di saldatura", "Symbole de soudage"),
        T("Schweißangabe nach ISO 2553 (System A): Pfeil-, Bezugs- und Kennlinie mit Nahtsymbol, Zusatzzeichen, Maßen und Prozess aus den Shape-Daten.",
          "Welding symbol to ISO 2553 (system A): arrow line, reference and identification line with weld symbol, supplementary symbols, dimensions and process from the shape data.",
          "Símbolo de soldadura según ISO 2553 (sistema A): línea de flecha, de referencia y de identificación con símbolo, símbolos suplementarios, cotas y proceso de los datos de forma.",
          "Simbolo di saldatura secondo ISO 2553 (sistema A): linea di freccia, di riferimento e di identificazione con simbolo, simboli supplementari, quote e processo dai dati forma.",
          "Symbole de soudage selon l'ISO 2553 (système A) : ligne de flèche, de référence et d'identification avec symbole, symboles supplémentaires, cotes et procédé tirés des données."),
        T("Schweißangabe, Schweißsymbol, Schweißnaht, Kehlnaht, V-Naht, Bezugslinie, ISO 2553",
          "welding symbol, weld symbol, weld, fillet weld, butt weld, reference line, ISO 2553",
          "símbolo de soldadura, soldadura, cordón, línea de referencia, ISO 2553",
          "simbolo di saldatura, saldatura, cordone, linea di riferimento, ISO 2553",
          "symbole de soudage, soudure, cordon, ligne de référence, ISO 2553"),
        40, 20,
        "Schweißangabe (ISO 2553, System A): Bezugslinie 40 mm bei y 10, Kennlinie gestrichelt 1,5 mm darunter (nicht bei\n"
        "beidseitig), Pfeillinie vom linken Ende zum gelben Punkt; Symbol in der Mitte, Maß links (Feld), Länge rechts\n"
        "(Feld), Gabel mit Prozess rechts, wenn einer eingetragen ist; Ringsum-Kreis und Fähnchen am Knick.  Nahtart: alle\n"
        "Grundsymbole von ISO 2553:2019 Tabelle 1 (Widerstandspunkt- und Rollennaht mittig auf der Bezugslinie, ohne Seite);\n"
        "Nahtoberfläche flach/gewölbt/hohl/kerbfrei 1 mm über dem Symbol (bei der Kehlnaht parallel zur Nahtfläche);\n"
        "Schweißbadsicherung M/MR und Gegenlage auf der Gegenseite des Symbols (nicht bei beidseitig).\n"
        "Visio: Pfeil, Pfeil mit Krümmung, Zusätzlicher Pfeil (mit den Nahtsymbolen kombiniert), Konturen, Unterlage/….",
    )
    a.user = [
        ("K", "MAX(0,LOOKUP(Prop.WeldType,Prop.WeldType.Format))", None, "Nahtart"),
        ("S", "MAX(0,LOOKUP(Prop.Side,Prop.Side.Format))", None, "0 Pfeilseite, 1 Gegenseite, 2 beidseitig"),
        ("Ax", "Controls.Arrow"), ("Ay", "Controls.Arrow.Y"),
        ("Al", "MAX(SQRT(User.Ax^2+(User.Ay-10*User.U)^2),0.001*User.U)", None, "Länge der Pfeillinie"),
        ("Tail", "LEN(Prop.Process)>0", None, "die Gabel nur mit Prozess"),
        ("F", "MAX(0,LOOKUP(Prop.Surface,Prop.Surface.Format))", None, "Nahtoberfläche, 0 ohne Angabe"),
        ("B", "MAX(0,LOOKUP(Prop.Backing,Prop.Backing.Format))", None, "Schweißbadsicherung, 0 keine, 1 M, 2 MR"),
        ("Top", top_formula(), None, "die Höhe des Grundsymbols über seiner Linie"),
        ("CA", f"{u(YR + 1)}+User.Top", None, "Grundlinie des Oberflächenzeichens: Pfeilseite"),
        ("CO", f"{u(YI - 1)}-User.Top", None, "Gegenseite, unter der Strichlinie"),
        ("CB", f"{u(YR - 1)}-User.Top", None, "beidseitig, unten"),
    ]
    a.props = [
        list_prop("WeldType", L_KIND, P_KIND, [k[1] for k in KINDS], 0),
        list_prop("Side", L_SIDE, P_SIDE, SIDES, 0),
        text_prop("Size", T("Nahtmaß", "Weld size", "Dimensión", "Dimensione", "Dimension"),
                  T("Maß vor dem Symbol, etwa a5 (Nahtdicke)", "Size before the symbol, e.g. a5 (throat)",
                    "Dimensión antes del símbolo, p. ej. a5", "Dimensione prima del simbolo, ad es. a5", "Dimension avant le symbole, par ex. a5"), "a5"),
        text_prop("Length", T("Nahtlänge", "Weld length", "Longitud", "Lunghezza", "Longueur"),
                  T("Angabe hinter dem Symbol, etwa 100 oder 3×50 (100)", "Text after the symbol, e.g. 100 or 3×50 (100)",
                    "Texto tras el símbolo, p. ej. 100 o 3×50 (100)", "Testo dopo il simbolo, ad es. 100 o 3×50 (100)",
                    "Texte après le symbole, par ex. 100 ou 3×50 (100)"), ""),
        text_prop("Process", T("Prozess", "Process", "Proceso", "Processo", "Procédé"),
                  T("Kennzahl des Schweißprozesses nach ISO 4063, etwa 135 (leer: keine Gabel)",
                    "Welding process number to ISO 4063, e.g. 135 (empty: no tail)",
                    "Número del proceso según ISO 4063, p. ej. 135 (vacío: sin horquilla)",
                    "Numero del processo secondo ISO 4063, ad es. 135 (vuoto: nessuna forcella)",
                    "Numéro du procédé selon l'ISO 4063, par ex. 135 (vide : pas de queue)"), ""),
        bool_prop("AllAround", T("Ringsum", "All around", "Todo alrededor", "Tutto attorno", "Tout autour"),
                  T("Ja: die Naht läuft rings um das Teil (Kreis am Knick)", "Yes: the weld runs all around (circle at the junction)",
                    "Sí: la soldadura rodea la pieza", "Sì: la saldatura gira tutto attorno", "Oui : la soudure fait le tour")),
        bool_prop("Field", T("Baustellennaht", "Field weld", "Soldadura en obra", "Saldatura in cantiere", "Soudure sur chantier"),
                  T("Ja: auf der Baustelle zu schweißen (Fähnchen)", "Yes: welded on site (flag)", "Sí: se suelda en obra (bandera)",
                    "Sì: da saldare in cantiere (bandierina)", "Oui : soudée sur chantier (drapeau)")),
        list_prop("Surface", L_CONTOUR, P_CONTOUR, CONTOURS, 0),
        list_prop("Backing", L_BACKING, P_BACKING, BACKINGS, 0),
        bool_prop("BackingRun", L_BACKRUN, T("Ja: Gegenlage auf der Gegenseite des Grundsymbols (ISO 2553)",
                                             "Yes: a backing run on the side opposite the elementary symbol (ISO 2553)",
                                             "Sí: pasada de respaldo en el lado opuesto al símbolo (ISO 2553)",
                                             "Sì: ripresa al rovescio sul lato opposto al simbolo (ISO 2553)",
                                             "Oui : reprise à l'envers du côté opposé au symbole (ISO 2553)")),
    ]
    a.actions = (list_actions("WeldType", L_KIND, [k[1] for k in KINDS], "K") + list_actions("Side", L_SIDE, SIDES, "S")
                 + list_actions("Surface", L_CONTOUR, CONTOURS, "F") + list_actions("Backing", L_BACKING, BACKINGS, "B")
                 + [toggle_action("BackingRun", L_BACKRUN),
                    toggle_action("AllAround", T("Ringsum", "All around", "Todo alrededor", "Tutto attorno", "Tout autour")),
                    toggle_action("Field", T("Baustellennaht", "Field weld", "Soldadura en obra", "Saldatura in cantiere", "Soudure sur chantier"))])
    a.controls = [{"name": "Arrow", "x": "-10*User.U", "y": "-6*User.U", "xcon": 0, "ycon": 0,
                   "tip": T("Pfeil an den Stoß ziehen", "Drag the arrow to the joint", "Arrastre la flecha a la unión",
                            "Trascina la freccia al giunto", "Faites glisser la flèche sur le joint")}]
    # reference line, identification line, arrow line
    a.lines([(0, YR), (40, YR)])
    a.items([dashed((0, YI), (40, YI), 2.0, 1.0)], show="User.S<2")
    a.lines([(0, YR), ("User.Ax", "User.Ay")])
    a.arrowhead("User.Ax", "User.Ay", "User.Ax/User.Al", f"(User.Ay-{u(YR)})/User.Al")
    # the symbols: arrow side on the solid line, other side under the dashed line, both: symmetric;
    # resistance spot and seam centred on the reference line whatever the side
    for k, (key, _) in enumerate(KINDS):
        if key in CENTRED:
            a.items(weld_items(key, True), ox=CX, oy=YR, show=f"User.K={k}")
            continue
        a.items(weld_items(key, True), ox=CX, oy=YR, show=f"AND(User.K={k},OR(User.S=0,User.S=2))")
        a.items(weld_items(key, False), ox=CX, oy=YI, show=f"AND(User.K={k},User.S=1)")
        a.items(weld_items(key, False), ox=CX, oy=YR, show=f"AND(User.K={k},User.S=2)")
    # the surface symbol 1 mm beyond the elementary symbol (User.Top), at a fillet weld parallel to its face
    fk = [k for k, (key, _) in enumerate(KINDS) if key == "fillet"][0]
    for c in range(1, len(CONTOURS)):
        a.items(contour_items(c, 1), ox=CX, oy="User.CA", show=f"AND(User.F={c},User.K<>{fk},OR(User.S=0,User.S=2))")
        a.items(contour_items(c, -1), ox=CX, oy="User.CO", show=f"AND(User.F={c},User.K<>{fk},User.S=1)")
        a.items(contour_items(c, -1), ox=CX, oy="User.CB", show=f"AND(User.F={c},User.K<>{fk},User.S=2)")
        a.items(fillet_contour(c), ox=CX, oy=YR, show=f"AND(User.F={c},User.K={fk},OR(User.S=0,User.S=2))")
        a.items(xform(fillet_contour(c), 0, 0, 0, flip=True), ox=CX, oy=YI, show=f"AND(User.F={c},User.K={fk},User.S=1)")
        a.items(xform(fillet_contour(c), 0, 0, 0, flip=True), ox=CX, oy=YR, show=f"AND(User.F={c},User.K={fk},User.S=2)")
    # backing strip and backing run on the side opposite the symbol (not with a symmetric weld)
    for b in (1, 2):
        a.items(backing_items(b, -1), ox=CX, oy=YI, show=f"AND(User.B={b},User.S=0)")
        a.items(backing_items(b, 1), ox=CX, oy=YR, show=f"AND(User.B={b},User.S=1)")
    a.items(weld_items("backing", False), ox=CX, oy=YI, show="AND(Prop.BackingRun,User.S=0)")
    a.items(weld_items("backing", True), ox=CX, oy=YR, show="AND(Prop.BackingRun,User.S=1)")
    # tail with the process, all around, field weld flag
    a.lines([(40, YR), (43, YR + 3)], [(40, YR), (43, YR - 3)], show="User.Tail")
    a.circle(0, YR, 1.5, show="Prop.AllAround")
    a.lines([(0, YR), (0, YR + 7)], show="Prop.Field")
    a.fill([(0, YR + 7), (4, YR + 5.75), (0, YR + 4.5)], show="Prop.Field")
    # the texts: size left of the symbol, length right of it, process behind the tail
    up = f"IF(Sheet.1!User.S=1,{YI - 3.2}*Sheet.1!User.U,{YR + 2.6}*Sheet.1!User.U)"
    a.parts.append(("Size", text_part("Size", f"{CX - 3.4}*Sheet.1!User.U-Sheet.1!User.U*6", up, "12*Sheet.1!User.U", "4.5*Sheet.1!User.U",
                                      [{"value": "Sheet.1!Prop.Size"}], halign=2, comment="das Nahtmaß links vom Symbol")))
    a.parts.append(("Length", text_part("Length", f"{CX + 3.4}*Sheet.1!User.U+Sheet.1!User.U*7", up, "14*Sheet.1!User.U", "4.5*Sheet.1!User.U",
                                        [{"value": "Sheet.1!Prop.Length"}], halign=0, comment="die Nahtlänge rechts vom Symbol")))
    a.parts.append(("Process", text_part("Process", "50*Sheet.1!User.U", f"{YR}*Sheet.1!User.U", "14*Sheet.1!User.U", "4.5*Sheet.1!User.U",
                                         [{"value": "Sheet.1!Prop.Process"}], halign=0, comment="der Prozess hinter der Gabel")))
    return a


add(welding_symbol())


def elementary(nameu, file, key, names, desc, keywords, comment):
    """an elementary symbol alone, 8 x 6 mm, drawn on its lower edge (put it on a reference line);
    the centred ones (resistance spot and seam) on the middle line of the box"""
    a = Annot(nameu, file, names, desc, keywords, 8, 6, comment)
    a.items(weld_items(key, True), ox=4, oy=3 if key in CENTRED else 0)
    return a


add(elementary(
    "Fillet weld", "fillet_weld", "fillet",
    T("Kehlnaht", "Fillet weld", "Soldadura en ángulo", "Saldatura d'angolo", "Soudure d'angle"),
    T("Grundsymbol Kehlnaht nach ISO 2553: ein rechtwinkliges Dreieck; setzen Sie es mit der Unterkante auf eine Bezugslinie.",
      "Elementary symbol fillet weld to ISO 2553: a right triangle; put its lower edge on a reference line.",
      "Símbolo elemental soldadura en ángulo según ISO 2553: un triángulo rectángulo; ponga su borde inferior sobre una línea de referencia.",
      "Simbolo elementare saldatura d'angolo secondo ISO 2553: un triangolo rettangolo; posa il bordo inferiore su una linea di riferimento.",
      "Symbole élémentaire soudure d'angle selon l'ISO 2553 : un triangle rectangle ; posez son bord inférieur sur une ligne de référence."),
    T("Kehlnaht, Nahtsymbol, Grundsymbol, Aussparung, Schweißsymbol, ISO 2553",
      "fillet weld, weld symbol, elementary symbol, welding symbol, ISO 2553",
      "soldadura en ángulo, símbolo, símbolo elemental, cordón, ISO 2553", "saldatura d'angolo, simbolo, simbolo elementare, cordone, ISO 2553",
      "soudure d'angle, symbole, symbole élémentaire, cordon, ISO 2553"),
    "Kehlnaht (ISO 2553): Dreieck 4,4 mm.  Visio: Aussparung (Fehlübersetzung).",
))
add(elementary(
    "Single-V butt weld", "v_weld", "v",
    T("V-Naht", "Single-V butt weld", "Soldadura en V", "Saldatura a V", "Soudure en V"),
    T("Grundsymbol V-Naht nach ISO 2553; setzen Sie es mit der Spitze auf eine Bezugslinie.",
      "Elementary symbol single-V butt weld to ISO 2553; put its tip on a reference line.",
      "Símbolo elemental soldadura en V según ISO 2553; ponga su vértice sobre una línea de referencia.",
      "Simbolo elementare saldatura a V secondo ISO 2553; posa il vertice su una linea di riferimento.",
      "Symbole élémentaire soudure en V selon l'ISO 2553 ; posez sa pointe sur une ligne de référence."),
    T("V-Naht, Stumpfnaht, Nahtsymbol, Grundsymbol, V-Fuge, ISO 2553", "single-V butt weld, butt weld, weld symbol, elementary symbol, ISO 2553",
      "soldadura en V, a tope, símbolo elemental, soldadura, ISO 2553", "saldatura a V, testa a testa, simbolo elementare, saldatura, ISO 2553",
      "soudure en V, bout à bout, symbole élémentaire, soudure, ISO 2553"),
    "V-Naht (ISO 2553): V mit 60° Öffnung.  Visio: V-Fuge.",
))
fl = Annot(
    "Field weld", "field_weld",
    T("Baustellennaht", "Field weld", "Soldadura en obra", "Saldatura in cantiere", "Soudure sur chantier"),
    T("Zusatzzeichen Baustellennaht nach ISO 2553: Fähnchen am Knick von Pfeil- und Bezugslinie.",
      "Supplementary symbol field weld to ISO 2553: a flag at the junction of arrow and reference line.",
      "Símbolo suplementario soldadura en obra según ISO 2553: bandera en la unión de flecha y línea de referencia.",
      "Simbolo supplementare saldatura in cantiere secondo ISO 2553: bandierina all'incrocio tra freccia e linea di riferimento.",
      "Symbole supplémentaire soudure sur chantier selon l'ISO 2553 : drapeau à la jonction de la flèche et de la ligne de référence."),
    T("Baustellennaht, Montagenaht, Montageschweißung, Fähnchen, Schweißsymbol, ISO 2553", "field weld, site weld, flag, welding symbol, ISO 2553",
      "soldadura en obra, bandera, montaje, símbolo, ISO 2553", "saldatura in cantiere, bandierina, montaggio, simbolo, ISO 2553",
      "soudure sur chantier, drapeau, montage, symbole, ISO 2553"),
    6, 8,
    "Baustellennaht (ISO 2553): Mast 7 mm mit gefülltem Fähnchen.  Visio: Montagesc…",
)
fl.lines([(1, 0), (1, 7)])
fl.fill([(1, 7), (5, 5.75), (1, 4.5)])
add(fl)

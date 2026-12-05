# sym_paths.py -- (JD35) the symbols of "Leitungen und Übertragungswege" (stencils/elec_paths, SH-075)
# for make_electrical.py, first part (probe sheet): kinds of conductors after IEC 60617-3 in its DIN EN
# form (F14), drawn anew, as straight 1D lines (kind "line1d"): the ends glue to the terminals of the
# symbols, the marks sit in the middle of the line and keep their size when the line grows.
#
# Coordinates: y in mm across the line's box (6 mm high, the line on y 3); x as formulas, because the
# length changes: mid(items) moves items drawn around x 0 to the middle of the line.

from make_electrical import T, Sym, Choice, Item, Path, line, circle, n
from strokes import text
from blocks import LANG_NUM

SYMBOLS = []
CAT = "Electrical;Conductor"
H = 6.0   # the box across the line
Y = 3.0   # the line


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def _x(x):
    if isinstance(x, str):
        return x
    return "Width*0.5" if abs(x) < 1e-9 else f"Width*0.5+Height*{n(x / H)}"


def mid(items):
    """items drawn around x 0 (mm), moved to the middle of the line"""
    out = []
    for it in items:
        f = it.fig
        if isinstance(f, tuple):
            _, cx, cy, r = f
            out.append(Item(it.kind, ("circle", _x(cx), cy, r), it.show))
            continue
        segs = []
        for sg in f.segs:
            if sg[0] in ("M", "L"):
                segs.append((sg[0], _x(sg[1]), sg[2]))
            else:
                segs.append(("A", _x(sg[1]), sg[2], _x(sg[3]), sg[4]))
        out.append(Item(it.kind, Path(segs, f.closed), it.show))
    return out


def conductor(show=None):
    return Item("line", Path([("M", 0, Y), ("L", "Width", Y)]), show)


def stroke(dx, show=None):
    """an oblique stroke across the line at dx from the middle"""
    return line((dx - 0.9, Y - 1.8), (dx + 0.9, Y + 1.8), show=show)


# ---------------------------------------------------------------- group of conductors (03-01-02, -03)
COUNT = Choice("Conductors", T("Leiter", "Conductors", "Conductores", "Conduttori", "Conducteurs"),
               T("Anzahl der Leiter", "Number of conductors", "Número de conductores", "Numero di conduttori", "Nombre de conducteurs"),
               [LANG_NUM(str(v)) for v in range(2, 10)], 1)
FORM = Choice("Form", T("Darstellung", "Form", "Representación", "Rappresentazione", "Représentation"),
              T("Je Leiter ein Strich (bis 5) oder ein Strich mit der Zahl", "A stroke per conductor (up to 5) or one stroke with the number",
                "Un trazo por conductor (hasta 5) o un trazo con el número", "Un tratto per conduttore (fino a 5) o un tratto con il numero",
                "Un trait par conducteur (jusqu'à 5) ou un trait avec le nombre"),
              [T("Striche", "Strokes", "Trazos", "Tratti", "Traits"), T("Zahl", "Number", "Número", "Numero", "Nombre")])
group = []
for k in range(2, 10):
    # strokes: k strokes 1.6 mm apart (only up to 5), else one stroke and the number
    if k <= 5:
        for j in range(k):
            group.append(stroke(round((j - (k - 1) / 2) * 1.6, 3), show=f"AND(User.Form=0,User.N={k})"))
    group += text(str(k), 2.1, Y + 1.75, 2.2, "l", show=f"AND(OR(User.Form=1,User.N>5),User.N={k})")
group.append(stroke(0, show="OR(User.Form=1,User.N>5)"))
add(Sym(
    "Group of conductors", "conductor_group", 20, H,
    T("Leitergruppe", "Group of conductors", "Grupo de conductores", "Gruppo di conduttori", "Groupe de conducteurs"),
    T("Mehrere Leiter in einer Linie nach IEC 60617-3: je Leiter ein Schrägstrich oder ein Strich mit der Zahl; die Enden kleben an Anschlüssen.",
      "Several conductors in one line to IEC 60617-3: an oblique stroke per conductor or one stroke with the number; the ends glue to terminals.",
      "Varios conductores en una línea según IEC 60617-3: un trazo oblicuo por conductor o uno con el número; los extremos se pegan a los terminales.",
      "Più conduttori in una linea secondo IEC 60617-3: un tratto obliquo per conduttore o uno con il numero; le estremità si incollano ai terminali.",
      "Plusieurs conducteurs en une ligne selon la CEI 60617-3 : un trait oblique par conducteur ou un trait avec le nombre ; les extrémités se collent aux bornes."),
    T("Leitergruppe, Leiter, mehrpolig, einpolige Darstellung, dreipolig, Leitung, Kabel, IEC 60617-3",
      "group of conductors, conductors, multi-pole, single-line, three-pole, line, cable, IEC 60617-3",
      "grupo de conductores, conductores, multipolar, unifilar, tripolar, línea, cable, IEC 60617-3",
      "gruppo di conduttori, conduttori, multipolare, unifilare, tripolare, linea, cavo, IEC 60617-3",
      "groupe de conducteurs, conducteurs, multipolaire, unifilaire, tripolaire, ligne, câble, CEI 60617-3"),
    [], [conductor()] + mid(group), kind="line1d", objtype=0, choices=[COUNT, FORM],
    extra_user=["N:  Value = User.Conductors+2"],
    comment="Leitergruppe (IEC 60617-3): eine gerade Linie (1D, die Enden kleben an Anschlüssen) mit den\n"
            "Schrägstrichen der Leiterzahl in der Mitte; ab 6 Leitern oder in der Darstellung „Zahl“ ein Strich\n"
            "mit der Zahl.  Leiterzahl 2-9 und Darstellung im Kontextmenü, voreingestellt 3 Striche.",
))

# ---------------------------------------------------------------- screened conductor (03-01-07)
add(Sym(
    "Screened conductor", "screened_conductor", 20, H,
    T("Geschirmter Leiter", "Screened conductor", "Conductor apantallado", "Conduttore schermato", "Conducteur blindé"),
    T("Geschirmter Leiter nach IEC 60617-3: die Linie mit dem Kreis des Schirms; die Enden kleben an Anschlüssen.",
      "Screened conductor to IEC 60617-3: the line with the circle of the screen; the ends glue to terminals.",
      "Conductor apantallado según IEC 60617-3: la línea con el círculo de la pantalla; los extremos se pegan a los terminales.",
      "Conduttore schermato secondo IEC 60617-3: la linea con il cerchio dello schermo; le estremità si incollano ai terminali.",
      "Conducteur blindé selon la CEI 60617-3 : la ligne avec le cercle de l'écran ; les extrémités se collent aux bornes."),
    T("geschirmt, Schirm, Abschirmung, geschirmte Leitung, Leiter, IEC 60617-3",
      "screened, shielded, screen, shield, conductor, IEC 60617-3",
      "apantallado, blindado, pantalla, conductor, IEC 60617-3",
      "schermato, schermo, conduttore, IEC 60617-3",
      "blindé, écran, conducteur blindé, CEI 60617-3"),
    [], [conductor()] + mid([circle(0, Y, 2.2, kind="line")]), kind="line1d", objtype=0,
    comment="Geschirmter Leiter (IEC 60617-3): die Linie mit einem Kreis 4,4 mm (der Schirm) in der Mitte.",
))

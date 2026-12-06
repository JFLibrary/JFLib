# sym_screws2.py -- (JD41) the masters of "Schrauben und Muttern" (stencils/mech_screws, SH-082) for
# make_mech.py, second part (drawing wave): square head bolt and nut (DIN 478, DIN 557), nuts and socket
# heads seen from above, domed cap nut (DIN 1587), socket set screw (ISO 4026 ... 4029), wing screw and
# wing nut (DIN 316, DIN 315), the slotted and cross recessed heads (pan ISO 1580 / 7045, round DIN 96,
# countersunk ISO 2009 / 7046, raised countersunk ISO 2010 / 7047, cheese ISO 1207 / 7048) in side
# and top view, hexagon fit bolt (DIN 609) and slotted shoulder screw (DIN 923); to scale from the
# thread size and the length, simplified after ISO 6410 (parts.py).
#
# Screws lie along x, the head at the left (x 0), views from above are centred on the axis with the
# centre line cross.  Slot or cross recess is a list in the shape data and the context menu (one
# master where Visio has two): in the side view the slot is a notch n wide and t deep, the cross
# recess a V notch as wide as the recess m (the wing in the plane of the drawing); seen from above the
# slot is two lines across the head, the cross recess the outline of the cross, form Z (ISO 4757)
# with its four marks at 45°.  The helpers here are used by sym_screws4.py as well.

from make_pid import T
from parts import Part, table, pick, SIZES, HEX_S, HEX_E, CAP_DK, CAP_S, KW_PARTS, fill_keywords
from sym_screws import shank

SYMBOLS = []


def add(p):
    SYMBOLS.append(p)
    return p


MID = "Height*0.5"
CX = "Width*0.5"
L5 = ("de", "en", "es", "it", "fr")


def tab(values, names):
    """a table over SIZES picked for a part's own thread list"""
    return table(pick(values, names))


def menu_rows(p, prop, menu, opts, user):
    """a list's submenu: one row per entry, checked where User.<user> is its index"""
    p.actions.append({"name": prop, "menu": menu})
    for k, opt in enumerate(opts):
        p.actions.append({"name": f"{prop}{k}", "action": f'SETF(GETREF(Prop.{prop}),"INDEX({k},Prop.{prop}.Format)")',
                          "checked": f"User.{user}={k}", "flyout": True, "menu": opt})


def listprop(name, label, prompt, opts, value=0):
    """a list of the shape data from five-language entries"""
    return {"name": name, "type": 1, "label": label, "prompt": prompt,
            "format": T(*[";".join(o[l] for o in opts) for l in L5]), "value": f"INDEX({value},Prop.{name}.Format)"}


def sgn(v, s):
    """v (a formula) with a sign: s 1 or -1"""
    return v if s > 0 else f"-{v}"


# ---------------------------------------------------------------- drives
DRIVE = T("Antrieb", "Drive", "Accionamiento", "Impronta", "Empreinte")
DRIVE_P = T("Schlitz oder Kreuzschlitz (die Kopfmaße folgen der Norm des Antriebs)",
            "Slot or cross recess (the head dimensions follow the standard of the drive)",
            "Ranura o cruz (las medidas de la cabeza siguen la norma del accionamiento)",
            "Intaglio o croce (le misure della testa seguono la norma dell'impronta)",
            "Fente ou empreinte cruciforme (les cotes de la tête suivent la norme de l'empreinte)")
SLOT = T("Schlitz", "Slot", "Ranura", "Intaglio", "Fente")
CROSS = T("Kreuzschlitz", "Cross recess", "Cruz", "Croce", "Cruciforme")
CROSS_H = T("Kreuzschlitz H", "Cross recess H", "Cruz H", "Croce H", "Cruciforme H")
CROSS_Z = T("Kreuzschlitz Z", "Cross recess Z", "Cruz Z", "Croce Z", "Cruciforme Z")


def drive_prop(three):
    return listprop("Drive", DRIVE, DRIVE_P, [SLOT, CROSS_H, CROSS_Z] if three else [SLOT, CROSS])


def drive_menu(p, three):
    menu_rows(p, "Drive", DRIVE, [SLOT, CROSS_H, CROSS_Z] if three else [SLOT, CROSS], "V")


DRIVE_USER = ("V", "MAX(0,LOOKUP(Prop.Drive,Prop.Drive.Format))", None, "Antrieb: 0 Schlitz, 1 Kreuzschlitz (H), 2 Kreuzschlitz Z")


def notch(x_top, kind):
    """the drive's notch in the side view, from the lower edge to the upper (points after the
    head's lower contour): slot n x t, cross recess a V m wide and Q deep; x_top: x of the head's
    top at the notch's edges (a formula)"""
    if kind == "slot":
        return [(x_top, f"{MID}-User.N*0.5"), ("User.T", f"{MID}-User.N*0.5"), ("User.T", f"{MID}+User.N*0.5"), (x_top, f"{MID}+User.N*0.5")]
    return [(x_top, f"{MID}-User.M*0.5"), ("User.Q", MID), (x_top, f"{MID}+User.M*0.5")]


def drive_top(p, slot, cross_h, cross_z, r="User.DK*0.5"):
    """the drive seen from above, centred: slot (two lines across the head of radius r), cross
    recess (outline of the cross m wide, arms 0.22 m) and the four marks at 45° of form Z; the
    arguments are show conditions (None: never)"""
    w = "User.N*0.5"
    ch = f"SQRT(MAX(0,POW({r},2)-POW({w},2)))"
    if slot:
        slot = None if slot is True else slot
        p.lines([(f"{CX}-{ch}", f"{MID}+{w}"), (f"{CX}+{ch}", f"{MID}+{w}")], [(f"{CX}-{ch}", f"{MID}-{w}"), (f"{CX}+{ch}", f"{MID}-{w}")], show=slot)
    if cross_h or cross_z:
        m, b = "User.M*0.5", "User.M*0.11"
        pts = []
        for sx, sy in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
            # je Ecke des Kreuzes: Arm in x, Innenecke, Arm in y (gegen den Uhrzeigersinn)
            a = (f"{CX}{'+' if sx > 0 else '-'}{m}", f"{MID}{'+' if sy > 0 else '-'}{b}")
            c = (f"{CX}{'+' if sx > 0 else '-'}{b}", f"{MID}{'+' if sy > 0 else '-'}{b}")
            d = (f"{CX}{'+' if sx > 0 else '-'}{b}", f"{MID}{'+' if sy > 0 else '-'}{m}")
            pts += [a, c, d] if sx * sy > 0 else [d, c, a]
        # order around: start at the left arm's lower edge
        ring = pts + [pts[0]]
        cond = cross_h if not cross_z else (cross_z if not cross_h else f"OR({cross_h},{cross_z})")
        p.lines(ring, show=cond)
    if cross_z:
        ticks = []
        for sx in (1, -1):
            for sy in (1, -1):
                ox, oy = ("+" if sx > 0 else "-"), ("+" if sy > 0 else "-")
                ticks.append([(f"{CX}{ox}User.M*0.21", f"{MID}{oy}User.M*0.21"), (f"{CX}{ox}User.M*0.33", f"{MID}{oy}User.M*0.33")])
        p.thin(*ticks, show=cross_z)


def dome_cells(pre, x0, xr, vr, w):
    """User cells of a domed head (a circular arc from the rim (x0 + xr, +-vr) through the apex (x0,
    0)): its radius and the x of the arc at the notch's half width w and halfway to the rim"""
    return [(f"{pre}R", f"(POW({xr},2)+POW({vr},2))/(2*({xr}))", None, "Radius der Kuppe"),
            (f"{pre}W", f"{x0}+User.{pre}R-SQRT(MAX(0,POW(User.{pre}R,2)-POW({w},2)))", None, "x der Kuppe am Rand der Kerbe"),
            (f"{pre}V", f"({vr}+{w})*0.5", None, "halber Abstand zwischen Kerbe und Rand"),
            (f"{pre}M", f"{x0}+User.{pre}R-SQRT(MAX(0,POW(User.{pre}R,2)-POW(User.{pre}V,2)))", None, "x der Kuppe dort")]


def dome(pre, xr, vr, kind):
    """the contour of a domed head from the lower rim to the upper with the drive's notch"""
    lo = [(xr, f"{MID}-{vr}"), (f"User.{pre}W", f"{MID}-{'User.N' if kind == 'slot' else 'User.M'}*0.5", f"User.{pre}M", f"{MID}-User.{pre}V")]
    up = [(xr, f"{MID}+{vr}", f"User.{pre}M", f"{MID}+User.{pre}V")]
    return lo + notch(f"User.{pre}W", kind)[1:-1] + [(f"User.{pre}W", f"{MID}+{'User.N' if kind == 'slot' else 'User.M'}*0.5")] + up


# ---------------------------------------------------------------- polygons seen from above
def hexagon(e="User.E", s="User.S"):
    """a hexagon on the centre, the corners left and right (across corners e along x)"""
    return [(f"{CX}-{e}*0.5", MID), (f"{CX}-{e}*0.25", f"{MID}-{s}*0.5"), (f"{CX}+{e}*0.25", f"{MID}-{s}*0.5"),
            (f"{CX}+{e}*0.5", MID), (f"{CX}+{e}*0.25", f"{MID}+{s}*0.5"), (f"{CX}-{e}*0.25", f"{MID}+{s}*0.5")]


def square(s="User.S", e="User.E"):
    """a square of width s on the centre, its corners cut to the width across corners e"""
    c = f"MAX({e}*0.7071-{s}*0.5,0)"   # Abstand der Schnittkante von der Mitte der Seite
    h = f"{s}*0.5"
    t = f"MIN({c},{h})"
    return [(f"{CX}-{h}", f"{MID}-{t}"), (f"{CX}-{t}", f"{MID}-{h}"), (f"{CX}+{t}", f"{MID}-{h}"), (f"{CX}+{h}", f"{MID}-{t}"),
            (f"{CX}+{h}", f"{MID}+{t}"), (f"{CX}+{t}", f"{MID}+{h}"), (f"{CX}-{t}", f"{MID}+{h}"), (f"{CX}-{h}", f"{MID}+{t}")]


def int_thread_top(p, show=None):
    """an internal thread seen from the end (ISO 6410): the core hole a hole in the face, the
    nominal diameter a thin three-quarter circle open at the upper right"""
    p.circle(CX, MID, "User.D3*0.5", show=show)
    r = "User.D*0.5"
    p.thin_arc(CX, f"{MID}+{r}", f"{CX}+{r}", MID, f"{CX}-{r}*0.7071", f"{MID}-{r}*0.7071", show=show)


def ext_thread_top(p):
    """an external thread seen from the end (ISO 6410): the nominal diameter the face's edge, the
    core a thin three-quarter circle"""
    p.circle(CX, MID, "User.D*0.5")
    r = "User.D3*0.5"
    p.thin_arc(CX, f"{MID}+{r}", f"{CX}+{r}", MID, f"{CX}-{r}*0.7071", f"{MID}-{r}*0.7071")


def centre_cross(p):
    p.axis([("-2 mm", MID), ("Width+2 mm", MID)], [(CX, "-2 mm"), (CX, "Height+2 mm")])


def corners_across(p, x0, x1, e="User.E"):
    """a hexagon seen across the corners from x0 to x1: face e high with the edges at e/4"""
    p.body([(x0, f"{MID}-{e}*0.5"), (x1, f"{MID}-{e}*0.5"), (x1, f"{MID}+{e}*0.5"), (x0, f"{MID}+{e}*0.5")])
    p.lines([(x0, f"{MID}-{e}*0.25"), (x1, f"{MID}-{e}*0.25")], [(x0, f"{MID}+{e}*0.25"), (x1, f"{MID}+{e}*0.25")])


def square_across(p, x0, x1, e="User.E"):
    """a square seen across the corners from x0 to x1: face e high with the edge in the middle"""
    p.body([(x0, f"{MID}-{e}*0.5"), (x1, f"{MID}-{e}*0.5"), (x1, f"{MID}+{e}*0.5"), (x0, f"{MID}+{e}*0.5")])
    p.lines([(x0, MID), (x1, MID)])


THREAD_C = ("C", "(User.D-User.D3)*0.5", None, "Fase am Gewindeende")

# ---------------------------------------------------------------- square head bolt DIN 478
SQ = ["M5", "M6", "M8", "M10", "M12", "M16", "M20", "M24"]
SQ_K = [7, 8, 10, 13, 15, 20, 25, 28]          # Kopfhöhe mit Bund
SQ_C = [2, 2, 2, 3, 3, 4, 5, 6]                # Bundhöhe
SQ_DC = [9.5, 10.5, 13.5, 16.5, 19.5, 25, 31, 36]
SQ_E = [6.5, 8, 10, 13, 17, 21, 27, 32]
SQ_S = [5, 6, 8, 10, 13, 16, 21, 24]
sqb = Part(
    "Square head bolt", "square_bolt",
    T("Vierkantschraube mit Bund", "Square head bolt with collar", "Tornillo de cabeza cuadrada con collar", "Vite a testa quadra con collarino",
      "Vis à tête carrée à embase"),
    T("Vierkantschraube mit Bund nach DIN 478 in Ansicht über Eck, maßstäblich aus Gewindegröße und Länge.",
      "Square head bolt with collar to DIN 478, seen across the corners, to scale from the thread size and the length.",
      "Tornillo de cabeza cuadrada con collar según DIN 478 visto por las aristas, a escala según métrica y longitud.",
      "Vite a testa quadra con collarino secondo DIN 478 vista sugli spigoli, in scala da filettatura e lunghezza.",
      "Vis à tête carrée à embase selon la DIN 478 vue sur les angles, à l'échelle selon filetage et longueur."),
    T("Vierkantschraube, Vierkant, Bund, Schraube, DIN 478, Normteil, Vierkantsch…",
      "square head bolt, square bolt, collar, bolt, DIN 478, standard part",
      "tornillo de cabeza cuadrada, collar, tornillo, DIN 478, pieza normalizada",
      "vite a testa quadra, collarino, vite, DIN 478, parte normalizzata",
      "vis à tête carrée, embase, vis, DIN 478, pièce normalisée"),
    "User.K+User.L", "MAX(User.E,User.DC)",
    "Vierkantschraube mit Bund (DIN 478, M5 bis M24): Vierkant über Eck e mit der Kante in der Mitte, Kopfhöhe k\n"
    "einschließlich Bund c, Bund dc; Gewindelänge b = 2d + 6 mm (l bis 125 mm), vereinfacht nach ISO 6410.\n"
    "Visio: Vierkantsch…",
    size=3, sizes=SQ, length=40,
    user=[("K", table(SQ_K), None, "Kopfhöhe k mit Bund"), ("CB", table(SQ_C), None, "Bundhöhe c"),
          ("DC", table(SQ_DC), None, "Bunddurchmesser dc"), ("E", table(SQ_E), None, "Eckmaß e"), ("S", table(SQ_S), None, "Schlüsselweite s"),
          ("B", "MIN(User.L,2*User.D+6 mm)", None, "Gewindelänge b"), THREAD_C],
)
square_across(sqb, 0, "User.K-User.CB")
sqb.body([("User.K-User.CB", f"{MID}-User.DC*0.5"), ("User.K", f"{MID}-User.DC*0.5"), ("User.K", f"{MID}+User.DC*0.5"),
          ("User.K-User.CB", f"{MID}+User.DC*0.5")])
shank(sqb, "User.K", "User.B")
add(sqb)

sqt = Part(
    "Square head top view", "square_top",
    T("Vierkant von oben", "Square head, top view", "Cabeza cuadrada, vista superior", "Testa quadra, vista dall'alto", "Tête carrée, vue de dessus"),
    T("Vierkantkopf mit Bund nach DIN 478 in der Draufsicht, maßstäblich: Vierkant mit gebrochenen Ecken über dem Bund, Mittellinienkreuz.",
      "Square head with collar to DIN 478 seen from above, to scale: the square with chamfered corners over the collar, centre lines.",
      "Cabeza cuadrada con collar según DIN 478 vista desde arriba, a escala: cuadrado sobre el collar, líneas de centro.",
      "Testa quadra con collarino secondo DIN 478 vista dall'alto, in scala: quadro sopra il collarino, assi.",
      "Tête carrée à embase selon la DIN 478 vue de dessus, à l'échelle : carré au-dessus de l'embase, axes."),
    T("Vierkant, Draufsicht, Schraubenkopf, Bund, DIN 478, Vierkant oben",
      "square head, top view, screw head, collar, DIN 478",
      "cabeza cuadrada, vista superior, collar, DIN 478",
      "testa quadra, vista dall'alto, collarino, DIN 478",
      "tête carrée, vue de dessus, embase, DIN 478"),
    "User.DC", "User.DC",
    "Vierkant von oben (DIN 478): Bund dc als Kreis, darüber der Vierkant s mit den Ecken auf das Eckmaß e gebrochen\n"
    "(Teil Cover), Mittellinien.  Visio: Vierkant oben.",
    size=3, sizes=SQ, label="right",
    user=[("DC", table(SQ_DC), None, "Bunddurchmesser dc"), ("E", table(SQ_E), None, "Eckmaß e"), ("S", table(SQ_S), None, "Schlüsselweite s")],
)
sqt.circle(CX, MID, "User.DC*0.5")
sqt.cover(square())
centre_cross(sqt)
add(sqt)

# ---------------------------------------------------------------- square nut DIN 557
SN = ["M5", "M6", "M8", "M10", "M12", "M16"]
SN_S = [8, 10, 13, 16, 18, 24]
SN_M = [4, 5, 6.5, 8, 10, 13]
SN_E = [11.3, 14.1, 18.4, 22.6, 25.4, 33.9]
sqn = Part(
    "Square nut", "square_nut",
    T("Vierkantmutter", "Square nut", "Tuerca cuadrada", "Dado quadro", "Écrou carré"),
    T("Vierkantmutter nach DIN 557 in Ansicht über Eck, maßstäblich aus der Gewindegröße.",
      "Square nut to DIN 557, seen across the corners, to scale from the thread size.",
      "Tuerca cuadrada según DIN 557 vista por las aristas, a escala según la métrica.",
      "Dado quadro secondo DIN 557 visto sugli spigoli, in scala dalla filettatura.",
      "Écrou carré selon la DIN 557 vu sur les angles, à l'échelle selon le filetage."),
    T("Vierkantmutter, Mutter, Vierkant, DIN 557, Normteil, Vierkantmu…",
      "square nut, nut, square, DIN 557, standard part",
      "tuerca cuadrada, tuerca, DIN 557, pieza normalizada",
      "dado quadro, dado, DIN 557, parte normalizzata",
      "écrou carré, écrou, DIN 557, pièce normalisée"),
    "User.M", "User.E",
    "Vierkantmutter (DIN 557, M5 bis M16; M10 und M12 mit s 16 und 18): Ansicht über Eck m x e mit der Kante in der\n"
    "Mitte, die Achse waagrecht.  Visio: Vierkantmu…",
    size=3, sizes=SN,
    user=[("M", table(SN_M), None, "Mutterhöhe m"), ("E", table(SN_E), None, "Eckmaß e"), ("S", table(SN_S), None, "Schlüsselweite s")],
)
square_across(sqn, 0, "Width")
sqn.axis([("-2 mm", MID), ("Width+2 mm", MID)])
add(sqn)

sqnt = Part(
    "Square nut top view", "square_nut_top",
    T("Vierkantmutter von oben", "Square nut, top view", "Tuerca cuadrada, vista superior", "Dado quadro, vista dall'alto",
      "Écrou carré, vue de dessus"),
    T("Vierkantmutter nach DIN 557 in der Draufsicht, maßstäblich: Vierkant mit Fasenkreis, Gewinde nach ISO 6410 und Mittellinienkreuz.",
      "Square nut to DIN 557 seen from above, to scale: the square with its chamfer circle, the thread to ISO 6410 and centre lines.",
      "Tuerca cuadrada según DIN 557 vista desde arriba, a escala: cuadrado con chaflán, rosca según ISO 6410 y líneas de centro.",
      "Dado quadro secondo DIN 557 visto dall'alto, in scala: quadro con smusso, filettatura secondo ISO 6410 e assi.",
      "Écrou carré selon la DIN 557 vu de dessus, à l'échelle : carré avec chanfrein, filetage selon l'ISO 6410 et axes."),
    T("Vierkantmutter, Draufsicht, Mutter, DIN 557, Vierkantmu… oben",
      "square nut, top view, nut, DIN 557", "tuerca cuadrada, vista superior, DIN 557", "dado quadro, vista dall'alto, DIN 557",
      "écrou carré, vue de dessus, DIN 557"),
    "User.S", "User.S",
    "Vierkantmutter von oben (DIN 557): Quadrat s, Fasenkreis 0,95 s (einseitige Fase), Kernloch als Loch, Nenndurchmesser\n"
    "als dünner Dreiviertelkreis (ISO 6410), Mittellinien.  Visio: Vierkantmu… oben.",
    size=3, sizes=SN, label="right",
    user=[("S", table(SN_S), None, "Schlüsselweite s")],
)
sqnt.body([(0, 0), ("Width", 0), ("Width", "Height"), (0, "Height")])
sqnt.circle(CX, MID, "User.S*0.475", fill=False)
int_thread_top(sqnt)
centre_cross(sqnt)
add(sqnt)

# ---------------------------------------------------------------- hexagon nut from above
hnt = Part(
    "Hexagon nut top view", "hex_nut_top",
    T("Sechskantmutter von oben", "Hexagon nut, top view", "Tuerca hexagonal, vista superior", "Dado esagonale, vista dall'alto",
      "Écrou hexagonal, vue de dessus"),
    T("Sechskantmutter nach ISO 4032 in der Draufsicht, maßstäblich: Sechseck mit Fasenkreis, Gewinde nach ISO 6410 und Mittellinienkreuz.",
      "Hexagon nut to ISO 4032 seen from above, to scale: the hexagon with its chamfer circle, the thread to ISO 6410 and centre lines.",
      "Tuerca hexagonal según ISO 4032 vista desde arriba, a escala: hexágono con chaflán, rosca según ISO 6410 y líneas de centro.",
      "Dado esagonale secondo ISO 4032 visto dall'alto, in scala: esagono con smusso, filettatura secondo ISO 6410 e assi.",
      "Écrou hexagonal selon l'ISO 4032 vu de dessus, à l'échelle : hexagone avec chanfrein, filetage selon l'ISO 6410 et axes."),
    T("Sechskantmutter, Draufsicht, Mutter, ISO 4032, DIN 934, Sechskant… (oben)",
      "hexagon nut, top view, nut, ISO 4032", "tuerca hexagonal, vista superior, ISO 4032", "dado esagonale, vista dall'alto, ISO 4032",
      "écrou hexagonal, vue de dessus, ISO 4032"),
    "User.E", "User.S",
    "Sechskantmutter von oben (ISO 4032): Sechseck über Eck e waagrecht, Fasenkreis 0,95 s, Kernloch als Loch,\n"
    "Nenndurchmesser als dünner Dreiviertelkreis (ISO 6410), Mittellinien.  Visio: Sechskant… (oben).",
    size=5, label="right",
    user=[("S", table(HEX_S), None, "Schlüsselweite s"), ("E", table(HEX_E), None, "Eckmaß e")],
)
hnt.body(hexagon())
hnt.circle(CX, MID, "User.S*0.475", fill=False)
int_thread_top(hnt)
centre_cross(hnt)
add(hnt)

# ---------------------------------------------------------------- hexagon domed cap nut DIN 1587
CN = SIZES[1:]
cpn = Part(
    "Hexagon domed cap nut", "cap_nut",
    T("Hutmutter", "Hexagon domed cap nut", "Tuerca ciega hexagonal", "Dado cieco esagonale", "Écrou borgne hexagonal"),
    T("Sechskant-Hutmutter hohe Form nach DIN 1587 in Ansicht über Eck, maßstäblich aus der Gewindegröße.",
      "Hexagon domed cap nut, high type, to DIN 1587, seen across the corners, to scale from the thread size.",
      "Tuerca ciega hexagonal alta según DIN 1587 vista por las aristas, a escala según la métrica.",
      "Dado cieco esagonale alto secondo DIN 1587 visto sugli spigoli, in scala dalla filettatura.",
      "Écrou borgne hexagonal haut selon la DIN 1587 vu sur les angles, à l'échelle selon le filetage."),
    T("Hutmutter, Sechskant-Hutmutter, Mutter, DIN 1587, Normteil, Sechskanth…",
      "cap nut, acorn nut, domed nut, hexagon, DIN 1587, standard part",
      "tuerca ciega, tuerca de sombrerete, hexagonal, DIN 1587",
      "dado cieco, dado a cappello, esagonale, DIN 1587",
      "écrou borgne, écrou à calotte, hexagonal, DIN 1587"),
    "User.HH", "User.E",
    "Hutmutter (DIN 1587 hohe Form, M4 bis M24): Sechskant m über Eck e mit den Kanten bei e/4, daran die Kappe dk bis\n"
    "zur Gesamthöhe h mit halbkugeligem Ende (Deutung: Kuppel als Halbkreis dk/2).  Visio: Sechskanth…",
    size=4, sizes=CN,
    user=[("S", tab(HEX_S, CN), None, "Schlüsselweite s"), ("E", tab(HEX_E, CN), None, "Eckmaß e"),
          ("M", table([4.1, 5.4, 6, 8.5, 10, 11.7, 16, 19.7, 23.5]), None, "Höhe des Sechskants m"),
          ("HH", table([8, 10, 12, 15, 18, 22, 28, 34, 42]), None, "Gesamthöhe h"),
          ("DK", table([6.5, 7.5, 9.5, 12.5, 15, 17, 23, 28, 34]), None, "Durchmesser der Kappe dk"),
          ("XK", "MAX(User.M,User.HH-User.DK*0.5)", None, "Beginn der Kuppel")],
)
corners_across(cpn, 0, "User.M")
cpn.body([("User.M", f"{MID}-User.DK*0.5"), ("User.XK", f"{MID}-User.DK*0.5"), ("User.XK", f"{MID}+User.DK*0.5", "Width", MID),
          ("User.M", f"{MID}+User.DK*0.5")])
cpn.axis([("-2 mm", MID), ("Width+2 mm", MID)])
add(cpn)

# ---------------------------------------------------------------- socket head cap screw from above
sct = Part(
    "Socket head cap screw top view", "socket_cap_top",
    T("Zylinderschraube mit Innensechskant von oben", "Socket head cap screw, top view", "Tornillo Allen, vista superior",
      "Vite a brugola, vista dall'alto", "Vis CHC, vue de dessus"),
    T("Kopf der Zylinderschraube mit Innensechskant nach ISO 4762 in der Draufsicht, maßstäblich: Kreis dk mit dem Sechskant s und Mittellinienkreuz.",
      "Head of a socket head cap screw to ISO 4762 seen from above, to scale: circle dk with the hexagon socket s and centre lines.",
      "Cabeza de tornillo Allen según ISO 4762 vista desde arriba, a escala: círculo dk con el hexágono s y líneas de centro.",
      "Testa di vite a brugola secondo ISO 4762 vista dall'alto, in scala: cerchio dk con l'esagono s e assi.",
      "Tête de vis CHC selon l'ISO 4762 vue de dessus, à l'échelle : cercle dk avec le six pans creux s et axes."),
    T("Innensechskant, Draufsicht, Zylinderschraube, ISO 4762, DIN 912, Innensechs… oben",
      "hexagon socket, top view, socket head cap screw, ISO 4762", "hexágono interior, vista superior, ISO 4762",
      "esagono incassato, vista dall'alto, ISO 4762", "six pans creux, vue de dessus, ISO 4762"),
    "User.DK", "User.DK",
    "Zylinderschraube mit Innensechskant von oben (ISO 4762): Kopfkreis dk, Innensechskant s (Ecken waagrecht) als Loch,\n"
    "Mittellinien.  Visio: Innensechs… oben.",
    size=5, label="right",
    user=[("DK", table(CAP_DK), None, "Kopfdurchmesser dk"), ("S", table(CAP_S), None, "Schlüsselweite s"),
          ("E", "User.S*1.1547", None, "Eckmaß des Sechskants")],
)
sct.circle(CX, MID, "User.DK*0.5")
sct.body(hexagon())
centre_cross(sct)
add(sct)

# ---------------------------------------------------------------- hexagon socket set screw ISO 4026 ... 4029
POINTS = [T("Kegelstumpf (ISO 4026)", "Flat point (ISO 4026)", "Punta plana (ISO 4026)", "Punta piana (ISO 4026)", "Bout plat (ISO 4026)"),
          T("Spitze (ISO 4027)", "Cone point (ISO 4027)", "Punta cónica (ISO 4027)", "Punta conica (ISO 4027)", "Bout pointu (ISO 4027)"),
          T("Zapfen (ISO 4028)", "Dog point (ISO 4028)", "Espiga (ISO 4028)", "Nocciolo (ISO 4028)", "Bout à téton (ISO 4028)"),
          T("Ringschneide (ISO 4029)", "Cup point (ISO 4029)", "Punta hueca (ISO 4029)", "Punta a coppa (ISO 4029)", "Bout cuvette (ISO 4029)")]
POINT = T("Kuppe", "Point", "Punta", "Estremità", "Bout")


def socket_set_screw():
    """the hexagon socket set screw (ISO 4026 ... 4029) as a new master (it lies in both screw stencils)"""
    p = Part(
        "Hexagon socket set screw", "set_screw_socket",
        T("Gewindestift mit Innensechskant", "Hexagon socket set screw", "Prisionero de hexágono interior", "Grano a esagono incassato",
          "Vis sans tête à six pans creux"),
        T("Gewindestift mit Innensechskant nach ISO 4026 bis 4029 in Ansicht (Kuppe wählbar), der Sechskant verdeckt; maßstäblich aus Gewindegröße und Länge.",
          "Hexagon socket set screw to ISO 4026 to 4029 in side view (point selectable), the socket hidden; to scale from the thread size and the length.",
          "Prisionero de hexágono interior según ISO 4026 a 4029 en vista (punta a elegir), el hexágono oculto; a escala según métrica y longitud.",
          "Grano a esagono incassato secondo ISO 4026-4029 in vista (estremità a scelta), l'esagono nascosto; in scala da filettatura e lunghezza.",
          "Vis sans tête à six pans creux selon l'ISO 4026 à 4029 en vue (bout au choix), le six pans caché ; à l'échelle selon filetage et longueur."),
        T("Gewindestift, Madenschraube, Innensechskant, ISO 4026, ISO 4029, DIN 913, DIN 916, Sechskantg…",
          "set screw, grub screw, hexagon socket, ISO 4026, ISO 4027, ISO 4028, ISO 4029",
          "prisionero, tornillo sin cabeza, hexágono interior, ISO 4026, ISO 4029",
          "grano, vite senza testa, esagono incassato, ISO 4026, ISO 4029",
          "vis sans tête, vis pointeau, six pans creux, ISO 4026, ISO 4029"),
        "User.L", "User.D",
        "Gewindestift mit Innensechskant (ISO 4026 Kegelstumpf, 4027 Spitze, 4028 Zapfen, 4029 Ringschneide; s, t, dp nach\n"
        "DIN 913, dz und z nach ISO 4029 / 4028 kurz): Gewinde über die ganze Länge, Fase 45° am Sechskantende; der\n"
        "Innensechskant über Eck mit Bohrspitze 118° verdeckt (gestrichelt, Teil Hidden), die Ringschneide als verdeckte\n"
        "Kerbe.  Visio: Sechskantg… (Schrauben 1 und 2), SechskantGS.",
        size=5, length=16,
        user=[("K", "MAX(0,LOOKUP(Prop.Point,Prop.Point.Format))", None, "Kuppe: 0 Kegelstumpf, 1 Spitze, 2 Zapfen, 3 Ringschneide"),
              THREAD_C, ("S", table([1.5, 2, 2.5, 3, 4, 5, 6, 8, 10, 12]), None, "Schlüsselweite s"),
              ("ES", "User.S*1.1547", None, "Eckmaß des Innensechskants"), ("TS", table([1.2, 1.5, 2, 2, 3, 4, 4.8, 6.4, 8, 10]), None, "Tiefe t"),
              ("DP", table([2, 2.5, 3.5, 4, 5.5, 7, 8.5, 12, 15, 18]), None, "Kuppendurchmesser dp"),
              ("DZ", table([1.4, 2, 2.5, 3, 5, 6, 8, 10, 14, 16]), None, "Durchmesser der Ringschneide dz"),
              ("Z", table([0.75, 1, 1.25, 1.5, 2, 2.5, 3, 4, 5, 6]), None, "Zapfenlänge z (kurz)"),
              ("XE", "IF(User.K=0,(User.D3-User.DP)*0.5,IF(User.K=1,User.D3*0.5,IF(User.K=2,User.Z,(User.D3-User.DZ)*0.5)))", None,
               "Ende der dünnen Kernlinie vor dem Ende")],
        props=[listprop("Point", POINT, T("Form der Kuppe", "Form of the point", "Forma de la punta", "Forma dell'estremità", "Forme du bout"), POINTS)],
    )
    hi, lo3, hi3 = "Height", f"{MID}-User.D3*0.5", f"{MID}+User.D3*0.5"
    left = [(0, hi3), (0, lo3), ("User.C", 0)]
    ends = {
        0: [("Width-(User.D-User.DP)*0.5", 0), ("Width", f"{MID}-User.DP*0.5"), ("Width", f"{MID}+User.DP*0.5"), ("Width-(User.D-User.DP)*0.5", hi)],
        1: [("Width-User.D*0.5", 0), ("Width", MID), ("Width-User.D*0.5", hi)],
        2: [("Width-User.Z-User.C", 0), ("Width-User.Z", lo3), ("Width-User.Z", f"{MID}-User.DP*0.5"), ("Width", f"{MID}-User.DP*0.5"),
            ("Width", f"{MID}+User.DP*0.5"), ("Width-User.Z", f"{MID}+User.DP*0.5"), ("Width-User.Z", hi3), ("Width-User.Z-User.C", hi)],
        3: [("Width-(User.D-User.DZ)*0.5", 0), ("Width", f"{MID}-User.DZ*0.5"), ("Width", f"{MID}+User.DZ*0.5"), ("Width-(User.D-User.DZ)*0.5", hi)],
    }
    for k, e in ends.items():
        p.body(left + e + [("User.C", hi)], show=f"User.K={k}")
    p.thin([("User.C", lo3), ("Width-User.XE", lo3)], [("User.C", hi3), ("Width-User.XE", hi3)])
    p.dashed([(0, f"{MID}+User.ES*0.5"), ("User.TS", f"{MID}+User.ES*0.5"), ("User.TS+User.ES*0.3", MID), ("User.TS", f"{MID}-User.ES*0.5"),
              (0, f"{MID}-User.ES*0.5")], [("User.TS", f"{MID}+User.ES*0.5"), ("User.TS", f"{MID}-User.ES*0.5")])
    p.dashed([("Width", f"{MID}-User.DZ*0.35"), ("Width-User.DZ*0.25", MID), ("Width", f"{MID}+User.DZ*0.35")], show="User.K=3")
    p.axis([("-2 mm", MID), ("Width+2 mm", MID)])
    menu_rows(p, "Point", POINT, POINTS, "K")
    return p


add(socket_set_screw())

# ---------------------------------------------------------------- wing screw DIN 316 and wing nut DIN 315
WG = SIZES[1:]
WING = {
    "screw": dict(D2=[6, 8, 10, 13, 17, 20, 26, 32, 41], D3=[5.5, 7.5, 9, 10.5, 14.5, 17.5, 21, 27, 35],
                  EW=[18, 24, 30, 36, 48, 62, 70, 86, 106], G=[1.7, 2.3, 2.7, 3.6, 4.6, 5.6, 6.5, 7, 9.5],
                  HW=[8.5, 11, 15, 18, 23, 31, 35, 44, 53.5], MW=[3.2, 4, 5, 6.5, 8, 10, 13, 16, 20]),
    "nut": dict(D2=[8, 11, 13, 16, 20, 23, 29, 35, 44], EW=[20, 26, 33, 39, 51, 65, 73, 90, 110], G=[1.9, 2.3, 2.3, 2.8, 4.4, 4.9, 6.4, 6.9, 9.4],
                HW=[10.5, 13, 17, 20, 25, 35.5, 37.5, 46.5, 56.5], MW=[4.6, 6.5, 8, 10, 12, 14, 17, 21, 25]),
}


def wing_cells(kind):
    t = WING[kind]
    cells = [("NB", table(t["D2"]), None, "Nabendurchmesser unten d2"),
             ("NT", table(t["D3"]) if "D3" in t else "User.NB*0.85", None, "Nabendurchmesser oben d3" + ("" if "D3" in t else " (Deutung: 0,85 d2)")),
             ("EW", table(t["EW"]), None, "Flügelspannweite e"), ("G", table(t["G"]), None, "Flügeldicke g"),
             ("HW", table(t["HW"]), None, "Höhe h"), ("MW", table(t["MW"]), None, "Nabenhöhe m")]
    return cells


def wing_head(p, x0="0"):
    """the wings and the hub seen with the wings in the plane of the drawing: the tops at x0, the
    bearing face at x0 + h; round wings (DIN 315 / 316): outer edge an arc, inner edge an arc down to
    the hub's top (an own drawing in shares of h and e)"""
    def P(u, v):
        return (f"{x0}+User.HW-({u})", f"{MID}+({v})")
    pts = []
    for s in (-1, 1):
        half = [P("0", sgn("User.NB*0.5", s)), P("User.HW*0.3", sgn("User.EW*0.44", s)),
                P("User.HW", sgn("User.EW*0.3", s)) + P("User.HW*0.68", sgn("User.EW*0.5", s)),
                P("User.MW", sgn("User.NT*0.5", s)) + P("(User.HW+User.MW)*0.5+User.HW*0.03", sgn("(User.EW*0.3+User.NT*0.5)*0.47", s))]
        if s < 0:
            pts += half
        else:
            # die obere Hälfte rückwärts (Bögen behalten ihre Mitte)
            rev = [half[-1][:2]]
            for i in range(len(half) - 1, 0, -1):
                cur, prev = half[i], half[i - 1]
                rev.append((prev[0], prev[1], cur[2], cur[3]) if len(cur) == 4 else (prev[0], prev[1]))
            pts += rev
    p.body(pts)


def wing_top(p, hole):
    """the wing screw or nut from above: the hub d2 and the wings e x g as one outline, the hub's top
    d3 between the wings (screw) or the thread (nut)"""
    r, w = "User.NB*0.5", "User.G*0.5"
    ch = f"SQRT(MAX(0,POW({r},2)-POW({w},2)))"
    p.body([(f"{CX}-User.EW*0.5", f"{MID}-{w}"), (f"{CX}-{ch}", f"{MID}-{w}"), (f"{CX}+{ch}", f"{MID}-{w}", CX, f"{MID}-{r}"),
            (f"{CX}+User.EW*0.5", f"{MID}-{w}"), (f"{CX}+User.EW*0.5", f"{MID}+{w}"), (f"{CX}+{ch}", f"{MID}+{w}"),
            (f"{CX}-{ch}", f"{MID}+{w}", CX, f"{MID}+{r}"), (f"{CX}-User.EW*0.5", f"{MID}+{w}")])
    if hole:
        # die Flügelflächen über der Nabe bis zum Kernloch, das Gewinde
        h = f"SQRT(MAX(0,POW(User.D3*0.5,2)-POW({w},2)))"
        p.lines(*[[(f"{CX}{a}{ch}", f"{MID}{b}{w}"), (f"{CX}{a}{h}", f"{MID}{b}{w}")] for a in "+-" for b in "+-"])
        int_thread_top(p)
    else:
        # die Flügelflächen quer über die Nabe, die Nabenoberseite d3 zwischen den Flügeln
        r3 = "User.NT*0.5"
        c3 = f"SQRT(MAX(0,POW({r3},2)-POW({w},2)))"
        p.lines([(f"{CX}-{ch}", f"{MID}-{w}"), (f"{CX}+{ch}", f"{MID}-{w}")], [(f"{CX}-{ch}", f"{MID}+{w}"), (f"{CX}+{ch}", f"{MID}+{w}")])
        p.lines([(f"{CX}-{c3}", f"{MID}-{w}"), (f"{CX}+{c3}", f"{MID}-{w}", CX, f"{MID}-{r3}")],
                [(f"{CX}-{c3}", f"{MID}+{w}"), (f"{CX}+{c3}", f"{MID}+{w}", CX, f"{MID}+{r3}")])
    centre_cross(p)


wsc = Part(
    "Wing screw", "wing_screw",
    T("Flügelschraube", "Wing screw", "Tornillo de mariposa", "Vite ad alette", "Vis à oreilles"),
    T("Flügelschraube mit runden Flügeln nach DIN 316 in Ansicht, die Flügel in der Zeichenebene; maßstäblich aus Gewindegröße und Länge.",
      "Wing screw with round wings to DIN 316 in side view, the wings in the plane of the drawing; to scale from the thread size and the length.",
      "Tornillo de mariposa de alas redondas según DIN 316 en vista, las alas en el plano del dibujo; a escala según métrica y longitud.",
      "Vite ad alette tonde secondo DIN 316 in vista, le alette nel piano del disegno; in scala da filettatura e lunghezza.",
      "Vis à oreilles rondes selon la DIN 316 en vue, les oreilles dans le plan du dessin ; à l'échelle selon filetage et longueur."),
    T("Flügelschraube, Schraube, Flügel, DIN 316, Normteil, Flügelschra…",
      "wing screw, thumb screw, wing bolt, DIN 316, standard part",
      "tornillo de mariposa, tornillo de orejetas, DIN 316, pieza normalizada",
      "vite ad alette, vite a farfalla, DIN 316, parte normalizzata",
      "vis à oreilles, vis papillon, DIN 316, pièce normalisée"),
    "User.HW+User.L", "User.EW",
    "Flügelschraube (DIN 316 runde Flügelform, M4 bis M24, Mindestmaße der Normtabelle): Nabe m mit d2 unten und d3 oben,\n"
    "die Flügel bis zur Spannweite e und Höhe h als eine Fläche (Außenkante und Innenkante Bögen: eigene Zeichnung nach\n"
    "dem Normbild); Gewinde bis zum Auslauf a = 3 P an der Auflage, vereinfacht nach ISO 6410.  Visio: Flügelschra…",
    size=4, sizes=WG, length=30,
    user=wing_cells("screw") + [THREAD_C, ("B", "MAX(User.L-User.P*3,User.C)", None, "Gewindelänge b (Auslauf a = 3 P)")],
)
wing_head(wsc)
shank(wsc, "User.HW", "User.B")
add(wsc)

wst = Part(
    "Wing screw top view", "wing_screw_top",
    T("Flügelschraube von oben", "Wing screw, top view", "Tornillo de mariposa, vista superior", "Vite ad alette, vista dall'alto",
      "Vis à oreilles, vue de dessus"),
    T("Flügelschraube nach DIN 316 in der Draufsicht, maßstäblich: Nabe und Flügel als ein Umriss, die Nabenoberseite zwischen den Flügeln, Mittellinienkreuz.",
      "Wing screw to DIN 316 seen from above, to scale: hub and wings as one outline, the top of the hub between the wings, centre lines.",
      "Tornillo de mariposa según DIN 316 visto desde arriba, a escala: cubo y alas en un contorno, líneas de centro.",
      "Vite ad alette secondo DIN 316 vista dall'alto, in scala: mozzo e alette in un contorno, assi.",
      "Vis à oreilles selon la DIN 316 vue de dessus, à l'échelle : moyeu et oreilles en un contour, axes."),
    T("Flügelschraube, Draufsicht, DIN 316, Flügelschra… oben",
      "wing screw, top view, DIN 316", "tornillo de mariposa, vista superior, DIN 316", "vite ad alette, vista dall'alto, DIN 316",
      "vis à oreilles, vue de dessus, DIN 316"),
    "User.EW", "User.NB",
    "Flügelschraube von oben (DIN 316): Nabe d2 und Flügel e x g (größte Dicke) als ein Umriss, die Nabenoberseite d3\n"
    "zwischen den Flügeln, Mittellinien.  Visio: Flügelschra… oben.",
    size=4, sizes=WG, label="right", user=wing_cells("screw"),
)
wing_top(wst, hole=False)
add(wst)

wnt = Part(
    "Wing nut", "wing_nut",
    T("Flügelmutter", "Wing nut", "Tuerca de mariposa", "Dado ad alette", "Écrou à oreilles"),
    T("Flügelmutter mit runden Flügeln nach DIN 315 in Ansicht, die Flügel in der Zeichenebene, die Achse waagrecht; maßstäblich aus der Gewindegröße.",
      "Wing nut with round wings to DIN 315 in side view, the wings in the plane of the drawing, the axis horizontal; to scale from the thread size.",
      "Tuerca de mariposa de alas redondas según DIN 315 en vista, eje horizontal; a escala según la métrica.",
      "Dado ad alette tonde secondo DIN 315 in vista, asse orizzontale; in scala dalla filettatura.",
      "Écrou à oreilles rondes selon la DIN 315 en vue, axe horizontal ; à l'échelle selon le filetage."),
    T("Flügelmutter, Mutter, Flügel, DIN 315, Normteil, Flügelmutt…",
      "wing nut, butterfly nut, nut, DIN 315, standard part",
      "tuerca de mariposa, tuerca de orejetas, DIN 315, pieza normalizada",
      "dado ad alette, dado a farfalla, DIN 315, parte normalizzata",
      "écrou à oreilles, écrou papillon, DIN 315, pièce normalisée"),
    "User.HW", "User.EW",
    "Flügelmutter (DIN 315 runde Flügelform, M4 bis M24, Größtmaße der Normtabelle): Nabe m mit d2 an der Auflage\n"
    "(rechts) und 0,85 d2 oben (Deutung), Flügel bis e und h wie die Flügelschraube; das Gewinde verdeckt, nicht gezeichnet.\n"
    "Visio: Flügelmutt… (2).",
    size=4, sizes=WG, user=wing_cells("nut"),
)
wing_head(wnt)
wnt.axis([("-2 mm", MID), ("Width+2 mm", MID)])
add(wnt)

wnto = Part(
    "Wing nut top view", "wing_nut_top",
    T("Flügelmutter von oben", "Wing nut, top view", "Tuerca de mariposa, vista superior", "Dado ad alette, vista dall'alto",
      "Écrou à oreilles, vue de dessus"),
    T("Flügelmutter nach DIN 315 in der Draufsicht, maßstäblich: Nabe und Flügel als ein Umriss, Gewinde nach ISO 6410, Mittellinienkreuz.",
      "Wing nut to DIN 315 seen from above, to scale: hub and wings as one outline, the thread to ISO 6410, centre lines.",
      "Tuerca de mariposa según DIN 315 vista desde arriba, a escala: cubo y alas en un contorno, rosca según ISO 6410.",
      "Dado ad alette secondo DIN 315 visto dall'alto, in scala: mozzo e alette in un contorno, filettatura secondo ISO 6410.",
      "Écrou à oreilles selon la DIN 315 vu de dessus, à l'échelle : moyeu et oreilles en un contour, filetage selon l'ISO 6410."),
    T("Flügelmutter, Draufsicht, DIN 315, Flügelmutter oben",
      "wing nut, top view, DIN 315", "tuerca de mariposa, vista superior, DIN 315", "dado ad alette, vista dall'alto, DIN 315",
      "écrou à oreilles, vue de dessus, DIN 315"),
    "User.EW", "User.NB",
    "Flügelmutter von oben (DIN 315): Nabe d2 und Flügel e x g als ein Umriss, Kernloch als Loch, Nenndurchmesser als\n"
    "dünner Dreiviertelkreis (ISO 6410), Mittellinien.  Visio: Flügelmutter oben.",
    size=4, sizes=WG, label="right", user=wing_cells("nut"),
)
wing_top(wnto, hole=True)
add(wnto)

# ---------------------------------------------------------------- slotted and cross recessed heads
SM = ["M3", "M4", "M5", "M6", "M8", "M10"]
HEADS = {
    # ISO 1580 (Schlitz) / ISO 7045 (Kreuzschlitz H/Z): Flachkopf
    "pan": dict(DK=[5.6, 8, 9.5, 12, 16, 20], K=[1.8, 2.4, 3, 3.6, 4.8, 6], DK2=[6, 8, 10, 12, 16, 20], K2=[2.4, 3.1, 3.8, 4.6, 6, 7.5],
                N=[0.8, 1.2, 1.2, 1.6, 2, 2.5], T=[0.7, 1, 1.2, 1.4, 1.9, 2.4], M=[3, 4.4, 4.9, 6.9, 9, 10.1]),
    # ISO 2009 / ISO 7046: Senkkopf 90°
    "csk": dict(DK=[5.5, 8.4, 9.3, 11.3, 15.8, 18.3], K=[1.65, 2.7, 2.7, 3.3, 4.65, 5], N=[0.8, 1.2, 1.2, 1.6, 2, 2.5],
                T=[0.85, 1.3, 1.4, 1.6, 2.3, 2.6], M=[3.2, 4.6, 5.2, 6.8, 8.9, 10]),
    # ISO 2010 / ISO 7047: Linsensenkkopf
    "rcsk": dict(DK=[5.5, 8.4, 9.3, 11.3, 15.8, 18.3], K=[1.65, 2.7, 2.7, 3.3, 4.65, 5], F=[0.7, 1, 1.2, 1.4, 2, 2.3],
                 N=[0.8, 1.2, 1.2, 1.6, 2, 2.5], T=[1.45, 1.9, 2.4, 2.8, 3.7, 4.4], M=[3.4, 5.2, 5.4, 7.3, 9.6, 10.4]),
    # ISO 1207 / ISO 7048: Zylinderkopf
    "cheese": dict(DK=[5.5, 7, 8.5, 10, 13, 16], K=[2, 2.6, 3.3, 3.9, 5, 6], N=[0.8, 1.2, 1.2, 1.6, 2, 2.5], T=[0.85, 1.1, 1.3, 1.6, 2, 2.4],
                   M=[3.5, 4.6, 5.3, 6.6, 8.8, 10]),
}
BB = [25, 38, 38, 38, 38, 38]     # Gewindelänge b bei langen Schrauben (ISO 1580, 2009 ...)
LB = [30, 40, 40, 40, 40, 40]     # bis zu dieser Länge Gewinde bis zum Kopf


def head_cells(kind, drive_dims=False):
    h = HEADS[kind]
    cells = [DRIVE_USER, THREAD_C]
    if kind == "pan":
        cells += [("DK", f"IF(User.V=0,{table(h['DK'])},{table(h['DK2'])})", None, "Kopfdurchmesser dk (ISO 1580 bzw. ISO 7045)"),
                  ("K", f"IF(User.V=0,{table(h['K'])},{table(h['K2'])})", None, "Kopfhöhe k (ISO 1580 bzw. ISO 7045)")]
    else:
        cells += [("DK", table(h["DK"]), None, "Kopfdurchmesser dk"), ("K", table(h["K"]), None, "Kopfhöhe k")]
    if "F" in h:
        cells.append(("F", table(h["F"]), None, "Höhe der Linse f"))
    cells += [("N", table(h["N"]), None, "Schlitzbreite n"), ("T", table(h["T"]), None, "Schlitztiefe t"),
              ("M", table(h["M"]), None, "Durchmesser des Kreuzschlitzes m (Größe nach der Norm)"),
              ("Q", "MIN(User.M*0.5,User.K*0.85+User.F*0.5)" if "F" in h else "MIN(User.M*0.5,User.K*0.85)", None,
               "Tiefe der Kreuzschlitz-Kerbe (Deutung: 0,5 m)")]
    return cells


def thread_b(over):
    """the thread length: to the head up to the length LB, otherwise BB (ISO 1580, 2009 ...); `over`
    the length under the head"""
    return ("B", f"IF({over}<={table(LB)},{over},MIN({over},{table(BB)}))", None, "Gewindelänge b")


def head_part(nameu, file, names, desc, kw, comment, kind, w, user=(), three=False, label="top", length=20, h="User.DK"):
    p = Part(nameu, file, names, desc, kw, w, h, comment, size=3, sizes=SM, length=length,
             label=label, user=head_cells(kind) + list(user), props=[drive_prop(three)])
    return p


# Flachkopf: ISO 1580 flach mit gerundetem Rand, ISO 7045 gewölbt
PAN_EDGE = "User.DK*0.5"
pan = head_part(
    "Pan head screw", "pan_head_screw",
    T("Flachkopfschraube", "Pan head screw", "Tornillo de cabeza alomada", "Vite a testa bombata", "Vis à tête cylindrique bombée"),
    T("Flachkopfschraube mit Schlitz (ISO 1580) oder Kreuzschlitz (ISO 7045) in Ansicht, maßstäblich aus Gewindegröße und Länge.",
      "Pan head screw with slot (ISO 1580) or cross recess (ISO 7045) in side view, to scale from the thread size and the length.",
      "Tornillo de cabeza alomada con ranura (ISO 1580) o cruz (ISO 7045) en vista, a escala según métrica y longitud.",
      "Vite a testa bombata con intaglio (ISO 1580) o croce (ISO 7045) in vista, in scala da filettatura e lunghezza.",
      "Vis à tête cylindrique bombée fendue (ISO 1580) ou cruciforme (ISO 7045) en vue, à l'échelle selon filetage et longueur."),
    T("Flachkopfschraube, Schlitz, Kreuzschlitz, ISO 1580, ISO 7045, DIN 7985, Flachkopf (Schlitz), Flachkopf (Kreuzschlitz)",
      "pan head screw, slotted, cross recessed, Phillips, ISO 1580, ISO 7045",
      "tornillo de cabeza alomada, ranurado, cruz, ISO 1580, ISO 7045",
      "vite a testa bombata, intaglio, croce, ISO 1580, ISO 7045",
      "vis à tête cylindrique bombée, fendue, cruciforme, ISO 1580, ISO 7045"),
    "Flachkopfschraube (M3 bis M10): mit Schlitz nach ISO 1580 (flacher Kopf, Rand gerundet: Bogen durch eigene Stützpunkte),\n"
    "mit Kreuzschlitz nach ISO 7045 (gewölbter Kopf ab halber Kopfhöhe, Kreuzschlitz m nach der Norm); Gewinde bis zum\n"
    "Kopf bis l = 40 mm (M3: 30 mm), sonst b = 38 mm (M3: 25 mm).  Visio: Flachkopf (Schlitz), Flachkopf (Kreuzschlitz).",
    "pan", "User.K+User.L", user=dome_cells("P", "0", "User.K*0.5", PAN_EDGE, "User.M*0.5") + [thread_b("User.L")])
pan.body([("User.K", f"{MID}-User.DK*0.5"), ("User.K*0.35", f"{MID}-User.DK*0.485"), (0, f"{MID}-User.DK*0.31", "User.K*0.08", f"{MID}-User.DK*0.43")]
         + notch("0", "slot") + [(0, f"{MID}+User.DK*0.31"), ("User.K*0.35", f"{MID}+User.DK*0.485", "User.K*0.08", f"{MID}+User.DK*0.43"),
                                 ("User.K", f"{MID}+User.DK*0.5")], show="User.V=0")
pan.body([("User.K", f"{MID}-User.DK*0.5")] + dome("P", "User.K*0.5", PAN_EDGE, "cross") + [("User.K", f"{MID}+User.DK*0.5")], show="User.V>0")
shank(pan, "User.K", "User.B")
drive_menu(pan, False)
add(pan)


def top_part(nameu, file, names, desc, kw, comment, kind, three=True, inner=None, inner_cross=True):
    """a head seen from above: circle dk, an inner edge circle (`inner`: its radius, interrupted by the
    slot; inner_cross: also with the cross recess) and the drive"""
    p = Part(nameu, file, names, desc, kw, "User.DK", "User.DK", comment, size=3, sizes=SM, label="right",
             user=head_cells(kind), props=[drive_prop(three)])
    p.circle(CX, MID, "User.DK*0.5")
    if inner:
        w = "User.N*0.5"
        c = f"SQRT(MAX(0,POW({inner},2)-POW({w},2)))"
        p.lines([(f"{CX}-{c}", f"{MID}-{w}"), (f"{CX}+{c}", f"{MID}-{w}", CX, f"{MID}-{inner}")],
                [(f"{CX}-{c}", f"{MID}+{w}"), (f"{CX}+{c}", f"{MID}+{w}", CX, f"{MID}+{inner}")], show="User.V=0")
        if inner_cross:
            p.circle(CX, MID, inner, fill=False, show="User.V>0")
    drive_top(p, "User.V=0", "User.V=1" if three else "User.V>0", "User.V=2" if three else None)
    centre_cross(p)
    drive_menu(p, three)
    return add(p)


top_part("Pan head top view", "pan_head_top",
         T("Flachkopf von oben", "Pan head, top view", "Cabeza alomada, vista superior", "Testa bombata, vista dall'alto",
           "Tête cylindrique bombée, vue de dessus"),
         T("Kopf der Flachkopfschraube in der Draufsicht mit Schlitz oder Kreuzschlitz H oder Z, maßstäblich aus der Gewindegröße.",
           "Pan head seen from above with slot or cross recess H or Z, to scale from the thread size.",
           "Cabeza alomada vista desde arriba con ranura o cruz H o Z, a escala según la métrica.",
           "Testa bombata vista dall'alto con intaglio o croce H o Z, in scala dalla filettatura.",
           "Tête cylindrique bombée vue de dessus, fendue ou cruciforme H ou Z, à l'échelle selon le filetage."),
         T("Flachkopf, Draufsicht, Kreuzschlitz, Schlitz, ISO 1580, ISO 7045, Flachkopf oben, Kreuzschlitz oben",
           "pan head, top view, cross recess, Phillips, Pozidriv, slot, ISO 1580, ISO 7045",
           "cabeza alomada, vista superior, cruz, Phillips, Pozidriv, ranura",
           "testa bombata, vista dall'alto, croce, Phillips, Pozidriv, intaglio",
           "tête bombée, vue de dessus, cruciforme, Phillips, Pozidriv, fente"),
         "Flachkopf von oben (ISO 1580 / ISO 7045, M3 bis M10): Kopfkreis dk, beim Schlitzkopf die Kante der flachen Oberseite\n"
         "(0,62 dk, vom Schlitz unterbrochen); Kreuzschlitz H (Phillips) oder Z (Pozidriv) nach ISO 4757 als Umriss des\n"
         "Kreuzes, Z mit den vier Marken unter 45°.  Visio: Flachkopf oben, Kreuzschlitz oben 1, Kreuzschlitz oben 2.",
         "pan", inner="User.DK*0.31", inner_cross=False)

# Halbrundkopf (DIN 96-Kopfmaße, metrisch DIN 86 zurückgezogen)
RM = ["M3", "M4", "M5", "M6", "M8"]
rnd_cells = [THREAD_C, ("DK", table([6, 8, 10, 12, 16]), None, "Kopfdurchmesser dk = 2 d"), ("K", table([2.1, 2.8, 3.5, 4.2, 5.6]), None, "Kopfhöhe k = 0,7 d"),
             ("N", table([0.8, 1, 1.2, 1.6, 2]), None, "Schlitzbreite n"), ("T", table([1.2, 1.6, 2, 2.4, 3.2]), None, "Schlitztiefe t")]
rnd = Part(
    "Round head screw", "round_head_screw",
    T("Halbrundschraube", "Round head screw", "Tornillo de cabeza redonda", "Vite a testa tonda", "Vis à tête ronde"),
    T("Halbrundschraube mit Schlitz in Ansicht, Kopf als Kugelabschnitt (Maße wie DIN 96), maßstäblich aus Gewindegröße und Länge.",
      "Slotted round head screw in side view, the head a spherical cap (dimensions as DIN 96), to scale from the thread size and the length.",
      "Tornillo de cabeza redonda ranurado en vista, la cabeza un casquete esférico (medidas como DIN 96), a escala.",
      "Vite a testa tonda con intaglio in vista, la testa una calotta sferica (misure come DIN 96), in scala.",
      "Vis à tête ronde fendue en vue, la tête une calotte sphérique (cotes comme la DIN 96), à l'échelle."),
    T("Halbrundschraube, Linsenschraube, Schlitz, DIN 86, DIN 96, Halbrund (Schlitz)",
      "round head screw, slotted, button head, DIN 86, DIN 96",
      "tornillo de cabeza redonda, ranurado, DIN 86, DIN 96",
      "vite a testa tonda, intaglio, DIN 86, DIN 96",
      "vis à tête ronde, fendue, DIN 86, DIN 96"),
    "User.K+User.L", "User.DK",
    "Halbrundschraube mit Schlitz (DIN 86, metrisch, zurückgezogen; Kopfmaße dk = 2 d, k = 0,7 d, n und t nach DIN 96,\n"
    "M3 bis M8: Deutung): Kopf ein Kugelabschnitt durch Rand und Scheitel, Schlitz n x t; Gewinde wie ISO 1580.\n"
    "Visio: Halbrund (Schlitz).",
    size=3, sizes=RM, length=20,
    user=rnd_cells + dome_cells("R", "0", "User.K", "User.DK*0.5", "User.N*0.5") + [
        ("B", f"IF(User.L<={table(LB[:5])},User.L,MIN(User.L,{table(BB[:5])}))", None, "Gewindelänge b")],
)
rnd.body(dome("R", "User.K", "User.DK*0.5", "slot"))
shank(rnd, "User.K", "User.B")
add(rnd)

rnt = Part(
    "Round head top view", "round_head_top",
    T("Halbrundkopf von oben", "Round head, top view", "Cabeza redonda, vista superior", "Testa tonda, vista dall'alto", "Tête ronde, vue de dessus"),
    T("Halbrundkopf mit Schlitz in der Draufsicht, maßstäblich aus der Gewindegröße: Kopfkreis, Schlitz, Mittellinienkreuz.",
      "Slotted round head seen from above, to scale from the thread size: head circle, slot, centre lines.",
      "Cabeza redonda ranurada vista desde arriba, a escala según la métrica: círculo, ranura, líneas de centro.",
      "Testa tonda con intaglio vista dall'alto, in scala dalla filettatura: cerchio, intaglio, assi.",
      "Tête ronde fendue vue de dessus, à l'échelle selon le filetage : cercle, fente, axes."),
    T("Halbrundkopf, Draufsicht, Schlitz, DIN 86, DIN 96, Halbrund oben",
      "round head, top view, slot, DIN 86, DIN 96", "cabeza redonda, vista superior, ranura", "testa tonda, vista dall'alto, intaglio",
      "tête ronde, vue de dessus, fente"),
    "User.DK", "User.DK",
    "Halbrundkopf von oben (Maße wie DIN 96, M3 bis M8): Kopfkreis dk und Schlitz n als zwei Linien, Mittellinien.\n"
    "Visio: Halbrund oben.",
    size=3, sizes=RM, label="right", user=rnd_cells,
)
rnt.circle(CX, MID, "User.DK*0.5")
drive_top(rnt, True, None, None)
centre_cross(rnt)
add(rnt)

# Senkkopf 90°: ISO 2009 / ISO 7046
csk = head_part(
    "Countersunk screw", "countersunk_screw",
    T("Senkschraube", "Countersunk screw", "Tornillo de cabeza avellanada", "Vite a testa svasata", "Vis à tête fraisée"),
    T("Senkschraube mit Schlitz (ISO 2009) oder Kreuzschlitz (ISO 7046) in Ansicht, maßstäblich aus Gewindegröße und Gesamtlänge.",
      "Countersunk screw with slot (ISO 2009) or cross recess (ISO 7046) in side view, to scale from the thread size and the overall length.",
      "Tornillo de cabeza avellanada con ranura (ISO 2009) o cruz (ISO 7046) en vista, a escala según métrica y longitud total.",
      "Vite a testa svasata con intaglio (ISO 2009) o croce (ISO 7046) in vista, in scala da filettatura e lunghezza totale.",
      "Vis à tête fraisée fendue (ISO 2009) ou cruciforme (ISO 7046) en vue, à l'échelle selon filetage et longueur totale."),
    T("Senkschraube, Schlitz, Kreuzschlitz, ISO 2009, ISO 7046, DIN 965, Senkschr. (Schlitz), Senkschr. (Kreuzschlitz)",
      "countersunk screw, flat head screw, slotted, cross recessed, ISO 2009, ISO 7046",
      "tornillo avellanado, cabeza plana, ranurado, cruz, ISO 2009, ISO 7046",
      "vite svasata, testa piana, intaglio, croce, ISO 2009, ISO 7046",
      "vis à tête fraisée, fendue, cruciforme, ISO 2009, ISO 7046"),
    "Senkschraube (ISO 2009 / ISO 7046, Kopf nach ISO 7721, M3 bis M10): Kopf mit Rand dk (tatsächlich) und Kegel 90° bis\n"
    "d bei der Kopfhöhe k; l ist die Gesamtlänge mit Kopf; Schlitz n x t oder Kreuzschlitz m als Kerbe; Gewinde bis zum\n"
    "Kopf bis l = 40 mm (M3: 30 mm), sonst b = 38 mm (M3: 25 mm).  Visio: Senkschr. (Schlitz), Senkschr. (Kreuzschlitz).",
    "csk", "User.L", user=[("XR", "MAX(0,User.K-(User.DK-User.D)*0.5)", None, "Höhe des zylindrischen Rands"), thread_b("User.L-User.K")],
    length=20)


for kind, cond in (("slot", "User.V=0"), ("cross", "User.V>0")):
    csk.body([("User.K", f"{MID}-User.D*0.5"), ("User.XR", f"{MID}-User.DK*0.5"), (0, f"{MID}-User.DK*0.5")] + notch("0", kind)
             + [(0, f"{MID}+User.DK*0.5"), ("User.XR", f"{MID}+User.DK*0.5"), ("User.K", f"{MID}+User.D*0.5")], show=cond)
shank(csk, "User.K", "User.B")
drive_menu(csk, False)
add(csk)

top_part("Countersunk head top view", "countersunk_top",
         T("Senkkopf von oben", "Countersunk head, top view", "Cabeza avellanada, vista superior", "Testa svasata, vista dall'alto",
           "Tête fraisée, vue de dessus"),
         T("Senkkopf in der Draufsicht mit Schlitz oder Kreuzschlitz H oder Z, maßstäblich aus der Gewindegröße.",
           "Countersunk head seen from above with slot or cross recess H or Z, to scale from the thread size.",
           "Cabeza avellanada vista desde arriba con ranura o cruz H o Z, a escala según la métrica.",
           "Testa svasata vista dall'alto con intaglio o croce H o Z, in scala dalla filettatura.",
           "Tête fraisée vue de dessus, fendue ou cruciforme H ou Z, à l'échelle selon le filetage."),
         T("Senkkopf, Draufsicht, Schlitz, Kreuzschlitz, ISO 2009, ISO 7046, Senkschr. oben",
           "countersunk head, top view, slot, cross recess, ISO 2009, ISO 7046",
           "cabeza avellanada, vista superior, ranura, cruz, ISO 2009, ISO 7046",
           "testa svasata, vista dall'alto, intaglio, croce, ISO 2009, ISO 7046",
           "tête fraisée, vue de dessus, fente, cruciforme, ISO 2009, ISO 7046"),
         "Senkkopf von oben (ISO 2009 / ISO 7046, M3 bis M10): Kopfkreis dk, Schlitz oder Kreuzschlitz H / Z (ISO 4757),\n"
         "Mittellinien.  Visio: Senkschr. oben.",
         "csk")

# Linsensenkkopf: ISO 2010 / ISO 7047
rcsk = head_part(
    "Raised countersunk screw", "raised_countersunk_screw",
    T("Linsensenkschraube", "Raised countersunk screw", "Tornillo de cabeza avellanada abombada", "Vite a testa svasata con calotta",
      "Vis à tête fraisée bombée"),
    T("Linsensenkschraube mit Schlitz (ISO 2010) oder Kreuzschlitz (ISO 7047) in Ansicht, maßstäblich aus Gewindegröße und Länge.",
      "Raised countersunk screw with slot (ISO 2010) or cross recess (ISO 7047) in side view, to scale from the thread size and the length.",
      "Tornillo de cabeza avellanada abombada con ranura (ISO 2010) o cruz (ISO 7047) en vista, a escala según métrica y longitud.",
      "Vite a testa svasata con calotta con intaglio (ISO 2010) o croce (ISO 7047) in vista, in scala da filettatura e lunghezza.",
      "Vis à tête fraisée bombée fendue (ISO 2010) ou cruciforme (ISO 7047) en vue, à l'échelle selon filetage et longueur."),
    T("Linsensenkschraube, Schlitz, Kreuzschlitz, ISO 2010, ISO 7047, DIN 966, Lins-senk. (Schlitz), Lins-senk. (Kreuzschlitz)",
      "raised countersunk screw, oval head screw, slotted, cross recessed, ISO 2010, ISO 7047",
      "tornillo avellanado abombado, ranurado, cruz, ISO 2010, ISO 7047",
      "vite svasata con calotta, intaglio, croce, ISO 2010, ISO 7047",
      "vis à tête fraisée bombée, fendue, cruciforme, ISO 2010, ISO 7047"),
    "Linsensenkschraube (ISO 2010 / ISO 7047, M3 bis M10): Senkkopf wie ISO 2009 mit der Linse f als Kreisbogen durch Rand\n"
    "und Scheitel; l ohne die Linse gemessen; Schlitztiefe t ab dem Scheitel; Gewinde wie ISO 2009.\n"
    "Visio: Lins-senk. (Schlitz), Lins-senk. (Kreuzschlitz).",
    "rcsk", "User.F+User.L",
    user=[("XR", "MAX(0,User.K-(User.DK-User.D)*0.5)", None, "Höhe des zylindrischen Rands")]
    + dome_cells("S", "0", "User.F", "User.DK*0.5", "User.N*0.5") + dome_cells("Y", "0", "User.F", "User.DK*0.5", "User.M*0.5")
    + [thread_b("User.L-User.K")])
for kind, pre, cond in (("slot", "S", "User.V=0"), ("cross", "Y", "User.V>0")):
    rcsk.body([("User.F+User.K", f"{MID}-User.D*0.5"), ("User.F+User.XR", f"{MID}-User.DK*0.5")] + dome(pre, "User.F", "User.DK*0.5", kind)
              + [("User.F+User.XR", f"{MID}+User.DK*0.5"), ("User.F+User.K", f"{MID}+User.D*0.5")], show=cond)
shank(rcsk, "User.F+User.K", "User.B")
drive_menu(rcsk, False)
add(rcsk)

top_part("Raised countersunk head top view", "raised_countersunk_top",
         T("Linsensenkkopf von oben", "Raised countersunk head, top view", "Cabeza avellanada abombada, vista superior",
           "Testa svasata con calotta, vista dall'alto", "Tête fraisée bombée, vue de dessus"),
         T("Linsensenkkopf in der Draufsicht mit Schlitz oder Kreuzschlitz H oder Z, maßstäblich aus der Gewindegröße.",
           "Raised countersunk head seen from above with slot or cross recess H or Z, to scale from the thread size.",
           "Cabeza avellanada abombada vista desde arriba con ranura o cruz H o Z, a escala según la métrica.",
           "Testa svasata con calotta vista dall'alto con intaglio o croce H o Z, in scala dalla filettatura.",
           "Tête fraisée bombée vue de dessus, fendue ou cruciforme H ou Z, à l'échelle selon le filetage."),
         T("Linsensenkkopf, Draufsicht, Schlitz, Kreuzschlitz, ISO 2010, ISO 7047, Linsensenk… oben",
           "raised countersunk head, top view, slot, cross recess, ISO 2010, ISO 7047",
           "cabeza avellanada abombada, vista superior, ISO 2010, ISO 7047",
           "testa svasata con calotta, vista dall'alto, ISO 2010, ISO 7047",
           "tête fraisée bombée, vue de dessus, ISO 2010, ISO 7047"),
         "Linsensenkkopf von oben (ISO 2010 / ISO 7047, M3 bis M10): Kopfkreis dk, Schlitz oder Kreuzschlitz H / Z (ISO\n"
         "4757), Mittellinien.  Visio: Linsensenk… oben.",
         "rcsk")

# Zylinderkopf: ISO 1207 / ISO 7048
chz = head_part(
    "Cheese head screw", "cheese_head_screw",
    T("Zylinderschraube mit Schlitz", "Cheese head screw", "Tornillo de cabeza cilíndrica", "Vite a testa cilindrica", "Vis à tête cylindrique"),
    T("Zylinderschraube mit Schlitz (ISO 1207) oder Kreuzschlitz (ISO 7048) in Ansicht, maßstäblich aus Gewindegröße und Länge.",
      "Cheese head screw with slot (ISO 1207) or cross recess (ISO 7048) in side view, to scale from the thread size and the length.",
      "Tornillo de cabeza cilíndrica con ranura (ISO 1207) o cruz (ISO 7048) en vista, a escala según métrica y longitud.",
      "Vite a testa cilindrica con intaglio (ISO 1207) o croce (ISO 7048) in vista, in scala da filettatura e lunghezza.",
      "Vis à tête cylindrique fendue (ISO 1207) ou cruciforme (ISO 7048) en vue, à l'échelle selon filetage et longueur."),
    T("Zylinderschraube, Zylinderkopf, Schlitz, Kreuzschlitz, ISO 1207, ISO 7048, DIN 84, Zylinderkopf (Schlitz)",
      "cheese head screw, slotted, cross recessed, ISO 1207, ISO 7048",
      "tornillo de cabeza cilíndrica, ranurado, cruz, ISO 1207, ISO 7048",
      "vite a testa cilindrica, intaglio, croce, ISO 1207, ISO 7048",
      "vis à tête cylindrique, fendue, cruciforme, ISO 1207, ISO 7048"),
    "Zylinderschraube mit Schlitz (ISO 1207) oder Kreuzschlitz (ISO 7048; dort bis M8, M10 mit m wie ISO 7045: Deutung),\n"
    "M3 bis M10: Kopf dk x k mit Fase 0,1 dk an der Oberkante (für die Rundung); Gewinde wie ISO 1580.\n"
    "Visio: Zylinderkopf (Schlitz) (2).",
    "cheese", "User.K+User.L", user=[("CK", "User.DK*0.08", None, "Fase der Oberkante"), thread_b("User.L")])
for kind, cond in (("slot", "User.V=0"), ("cross", "User.V>0")):
    chz.body([("User.K", f"{MID}-User.DK*0.5"), ("User.CK", f"{MID}-User.DK*0.5"), (0, f"{MID}-User.DK*0.5+User.CK")] + notch("0", kind)
             + [(0, f"{MID}+User.DK*0.5-User.CK"), ("User.CK", f"{MID}+User.DK*0.5"), ("User.K", f"{MID}+User.DK*0.5")], show=cond)
chz.lines([("User.CK", f"{MID}-User.DK*0.5"), ("User.CK", f"{MID}-User.N*0.5")], [("User.CK", f"{MID}+User.N*0.5"), ("User.CK", f"{MID}+User.DK*0.5")],
          show="User.V=0")
chz.lines([("User.CK", f"{MID}-User.DK*0.5"), ("User.CK", f"{MID}+User.DK*0.5")], show="User.V>0")
shank(chz, "User.K", "User.B")
drive_menu(chz, False)
add(chz)

top_part("Cheese head top view", "cheese_head_top",
         T("Zylinderkopf von oben", "Cheese head, top view", "Cabeza cilíndrica, vista superior", "Testa cilindrica, vista dall'alto",
           "Tête cylindrique, vue de dessus"),
         T("Zylinderkopf in der Draufsicht mit Schlitz oder Kreuzschlitz H oder Z, maßstäblich aus der Gewindegröße.",
           "Cheese head seen from above with slot or cross recess H or Z, to scale from the thread size.",
           "Cabeza cilíndrica vista desde arriba con ranura o cruz H o Z, a escala según la métrica.",
           "Testa cilindrica vista dall'alto con intaglio o croce H o Z, in scala dalla filettatura.",
           "Tête cylindrique vue de dessus, fendue ou cruciforme H ou Z, à l'échelle selon le filetage."),
         T("Zylinderkopf, Draufsicht, Schlitz, Kreuzschlitz, ISO 1207, ISO 7048, Zylinder oben, Zylinderkopf oben",
           "cheese head, top view, slot, cross recess, ISO 1207, ISO 7048",
           "cabeza cilíndrica, vista superior, ISO 1207, ISO 7048",
           "testa cilindrica, vista dall'alto, ISO 1207, ISO 7048",
           "tête cylindrique, vue de dessus, ISO 1207, ISO 7048"),
         "Zylinderkopf von oben (ISO 1207 / ISO 7048, M3 bis M10): Kopfkreis dk, Kante der Fase (dk - 0,16 dk, vom Schlitz\n"
         "unterbrochen), Schlitz oder Kreuzschlitz H / Z (ISO 4757), Mittellinien.  Visio: Zylinder oben, Zylinderkopf oben.",
         "cheese", inner="User.DK*0.42")

# ---------------------------------------------------------------- hexagon fit bolt DIN 609
FB = ["M8", "M10", "M12", "M16", "M20", "M24"]
fit = Part(
    "Hexagon fit bolt", "hex_fit_bolt",
    T("Sechskant-Ansatzschraube", "Hexagon shoulder bolt", "Tornillo hexagonal de ajuste", "Vite esagonale di accoppiamento",
      "Vis hexagonale ajustée"),
    T("Sechskant-Passschraube mit langem Gewindezapfen nach DIN 609 in Ansicht: Schaft ds größer als das Gewinde; maßstäblich aus Gewindegröße und Länge.",
      "Hexagon fit bolt with long thread to DIN 609 in side view: the shank ds larger than the thread; to scale from the thread size and the length.",
      "Tornillo hexagonal de ajuste con rosca larga según DIN 609 en vista: caña ds mayor que la rosca; a escala según métrica y longitud.",
      "Vite esagonale di accoppiamento a filetto lungo secondo DIN 609 in vista: gambo ds maggiore del filetto; in scala.",
      "Vis hexagonale ajustée à filetage long selon la DIN 609 en vue : tige ds plus grande que le filetage ; à l'échelle."),
    T("Ansatzschraube, Passschraube, Sechskant, Schaft, DIN 609, Sechskanta…",
      "shoulder bolt, fit bolt, hexagon, shank, DIN 609",
      "tornillo de ajuste, tornillo con resalte, hexagonal, DIN 609",
      "vite di accoppiamento, vite con spallamento, esagonale, DIN 609",
      "vis ajustée, vis à épaulement, hexagonale, DIN 609"),
    "User.K+User.L", "User.E",
    "Sechskant-Ansatzschraube als Passschraube mit langem Gewindezapfen (DIN 609, M8 bis M24; Deutung: DIN kennt keine\n"
    "Sechskant-Ansatzschraube): Kopf wie ISO 4014 über Eck, Schaft ds = d + 1 mm, Gewinde b nach l (bis 50 mm bzw.\n"
    "darüber), am Übergang die Stufe von ds auf d.  Visio: Sechskanta…",
    size=1, sizes=FB, length=50,
    user=[("S", table([13, 16, 18, 24, 30, 36]), None, "Schlüsselweite s"), ("K", table([5.3, 6.4, 7.5, 10, 12.5, 15]), None, "Kopfhöhe k"),
          ("E", table([14.38, 17.77, 19.85, 26.17, 32.95, 39.55]), None, "Eckmaß e"), ("DS", table([9, 11, 13, 17, 21, 25]), None, "Schaftdurchmesser ds"),
          ("B", f"MIN(User.L*0.8,IF(User.L<=50 mm,{table([14.5, 17.5, 20.5, 25, 28.5, 36.5])},{table([16.5, 19.5, 22.5, 27, 30.5, 36.5])}))", None,
           "Gewindelänge b"), THREAD_C],
)
corners_across(fit, 0, "User.K")
fit.body([("User.K", f"{MID}-User.DS*0.5"), ("Width-User.B", f"{MID}-User.DS*0.5"), ("Width-User.B", f"{MID}+User.DS*0.5"),
          ("User.K", f"{MID}+User.DS*0.5")])
shank(fit, "Width-User.B", "User.B")
add(fit)

# ---------------------------------------------------------------- slotted pan head shoulder screw DIN 923
sh = Part(
    "Slotted shoulder screw", "slotted_shoulder_screw",
    T("Ansatzschraube mit Schlitz", "Slotted shoulder screw", "Tornillo ranurado con resalte", "Vite con intaglio e spallamento",
      "Vis fendue à épaulement"),
    T("Flachkopfschraube mit Schlitz und Ansatz nach DIN 923 in Ansicht, maßstäblich aus Gewindegröße und Ansatzlänge.",
      "Slotted pan head shoulder screw to DIN 923 in side view, to scale from the thread size and the shoulder length.",
      "Tornillo de cabeza alomada ranurado con resalte según DIN 923 en vista, a escala según métrica y longitud del resalte.",
      "Vite a testa bombata con intaglio e spallamento secondo DIN 923 in vista, in scala da filettatura e lunghezza dello spallamento.",
      "Vis à tête cylindrique bombée fendue à épaulement selon la DIN 923 en vue, à l'échelle selon filetage et longueur d'épaulement."),
    T("Ansatzschraube, Schlitz, Flachkopf, Ansatz, DIN 923, Ansatz (Schlitz)",
      "shoulder screw, slotted, pan head, shoulder, DIN 923",
      "tornillo con resalte, ranurado, cabeza alomada, DIN 923",
      "vite con spallamento, intaglio, testa bombata, DIN 923",
      "vis à épaulement, fendue, tête bombée, DIN 923"),
    "User.K+User.L+User.B", "User.DK",
    "Ansatzschraube mit Schlitz (DIN 923, M3 bis M10): Flachkopf dk x k wie ISO 1580 gezeichnet, Ansatz ds mit der Länge l\n"
    "(Shape-Daten), Gewinde b (Mindestmaß) mit Fase; vereinfacht nach ISO 6410.  Visio: Ansatz (Schlitz).",
    size=2, sizes=SM, length=8,
    length_text=(T("Ansatzlänge l (mm)", "Shoulder length l (mm)", "Longitud del resalte l (mm)", "Lunghezza dello spallamento l (mm)",
                   "Longueur d'épaulement l (mm)"),
                 T("Länge des Ansatzes unter dem Kopf", "Length of the shoulder under the head", "Longitud del resalte bajo la cabeza",
                   "Lunghezza dello spallamento sotto la testa", "Longueur de l'épaulement sous la tête")),
    user=[("DK", table([7, 8.5, 11, 13, 16, 20]), None, "Kopfdurchmesser dk"), ("K", table([1.8, 2.4, 2.7, 3.1, 3.8, 4.6]), None, "Kopfhöhe k"),
          ("DS", table([4, 5.5, 7, 8, 10, 13]), None, "Ansatzdurchmesser ds"), ("B", table([4.5, 6, 7, 9, 11, 13.5]), None, "Gewindelänge b"),
          ("N", table([0.8, 1, 1.2, 1.6, 2, 2.5]), None, "Schlitzbreite n"), ("T", table([0.9, 1.2, 1.3, 1.5, 1.9, 2.3]), None, "Schlitztiefe t"),
          THREAD_C],
)
sh.body([("User.K", f"{MID}-User.DK*0.5"), ("User.K*0.35", f"{MID}-User.DK*0.485"), (0, f"{MID}-User.DK*0.31", "User.K*0.08", f"{MID}-User.DK*0.43")]
        + notch("0", "slot") + [(0, f"{MID}+User.DK*0.31"), ("User.K*0.35", f"{MID}+User.DK*0.485", "User.K*0.08", f"{MID}+User.DK*0.43"),
                                ("User.K", f"{MID}+User.DK*0.5")])
sh.body([("User.K", f"{MID}-User.DS*0.5"), ("User.K+User.L", f"{MID}-User.DS*0.5"), ("User.K+User.L", f"{MID}+User.DS*0.5"),
         ("User.K", f"{MID}+User.DS*0.5")])
shank(sh, "User.K+User.L", "User.B")
add(sh)
fill_keywords(SYMBOLS, KW_PARTS)

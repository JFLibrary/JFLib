# hs_sanitary.py -- (JD44) the masters of "Sanitär und Heizung" (stencils/sanitary, SH-205) for
# make_services.py, first part (probe sheet): sanitary objects and radiators in plan view in real sizes
# on a master page of 1:50, drawn like JD31's furniture (make_furniture.py): the design's fill and
# line (formatting Normal), one area per part with joints of 1 mm on paper between them, small inner
# forms (basin, drain) as holes.  The wall is at the top of the box; the connection points for the
# pipes sit on that edge, in the same order in every object: 1 cold water (PWC), 2 hot water (PWH),
# 3 waste (or what the object has instead); seen from the front (wall at the top) hot water is on the
# left, cold water on the right, the waste between them.  A radiator's flow and return are at its ends.
# Plan symbols after DIN 1356-1 as far as known without the norm's text.
#
# Views and forms that Visio has as masters of their own ("Waschbecken (seitl.)", "Toilette 2",
# "Bad (seitl.)", "Endansicht") are variants (shape data and context menu, San.choice): a row sets the
# variant and the box to the real size of that view (Width = User.BW, Height = User.BH; the formula
# stays until the shape is stretched).  In a side view the wall is on the left, the floor (or the
# lowest point of the object) at the bottom; the connection points move to the wall.

from ducts import T, Master, LANGS, n, q, moveto, lineto, poly, rect, seg, choice_rows

SYMBOLS = []
CAT = "Building;Sanitary"


def kw(extra):
    base = {"de": "Sanitär, Bad, Grundriss, DIN 1356", "en": "plumbing, bathroom, floor plan", "es": "sanitario, baño, plano",
            "it": "sanitari, bagno, pianta", "fr": "sanitaire, salle de bain, plan"}
    return {l: extra[l] + ", " + base[l] for l in LANGS}


def heat_kw(extra):
    base = {"de": "Heizung, Haustechnik, Grundriss", "en": "heating, building services, floor plan",
            "es": "calefacción, instalaciones, plano", "it": "riscaldamento, impianti, pianta", "fr": "chauffage, CVC, plan"}
    return {l: extra[l] + ", " + base[l] for l in LANGS}


# ------------------------------------------------------------------------------- geometry in shares

def X(f):
    """a share of the width as a formula (a string is taken as it is)"""
    if isinstance(f, str):
        return f
    return "0" if abs(f) < 1e-9 else ("Width" if abs(f - 1) < 1e-9 else f"Width*{n(round(f, 4))}")


def Y(f):
    if isinstance(f, str):
        return f
    return "0" if abs(f) < 1e-9 else ("Height" if abs(f - 1) < 1e-9 else f"Height*{n(round(f, 4))}")


def P(pts):
    """a closed polygon through points in shares (or formulas)"""
    return poly([(X(x), Y(y)) for x, y in pts])


def R(x0, y0, x1, y1):
    return rect(X(x0), Y(y0), X(x1), Y(y1))


def ell(cx, cy, rx, ry):
    return [f"Ellipse  X = {X(cx)}; Y = {Y(cy)}; A = {X(cx)}+{rx}; B = {Y(cy)}; C = {X(cx)}; D = {Y(cy)}+{ry}\n"]


def mm_pts(pts, w, h):
    """points in mm of a box w x h as shares"""
    return [(x / w if isinstance(x, (int, float)) else x, y / h if isinstance(y, (int, float)) else y) for x, y in pts]


def up(f, k=1.0):
    """a share of the height plus k joints"""
    return f"Height*{n(round(f, 4))}+User.J*{n(k)}" if f else f"User.J*{n(k)}"


def down(f, k=1.0):
    return f"Height*{n(round(f, 4))}-User.J*{n(k)}" if f != 1 else f"Height-User.J*{n(k)}"


def plus_hole(cx, cy, a="Height*0.12", t="User.J*0.45"):
    """a plus sign as a hole: centre in shares, half length and half thickness as formulas"""
    x, y = X(cx), Y(cy)
    pts = [(-1, -0.1), (-0.1, -0.1), (-0.1, -1), (0.1, -1), (0.1, -0.1), (1, -0.1), (1, 0.1), (0.1, 0.1), (0.1, 1), (-0.1, 1), (-0.1, 0.1), (-1, 0.1)]

    def c(base, k):
        if abs(k) == 1:
            return f"{base}{'+' if k > 0 else '-'}{a}"
        return f"{base}{'+' if k > 0 else '-'}{t}"
    return poly([(c(x, px), c(y, py)) for px, py in pts])


def minus_hole(cx, cy, a="Height*0.12", t="User.J*0.45"):
    x, y = X(cx), Y(cy)
    return rect(f"{x}-{a}", f"{y}-{t}", f"{x}+{a}", f"{y}+{t}")


def slot_x(x0, x1, y, t="User.J*0.3"):
    """a narrow slot along x (a hole of 2 t on paper)"""
    return rect(X(x0), f"{Y(y)}-{t}", X(x1), f"{Y(y)}+{t}")


def slot_y(x, y0, y1, t="User.J*0.3"):
    return rect(f"{X(x)}-{t}", Y(y0), f"{X(x)}+{t}", Y(y1))


# ------------------------------------------------------------------------------- the master

class San:
    """a sanitary or heating object at 1:50: the Master with its user cells, shape data, context
    menu, connection points and geometry, written in that order by done()"""

    def __init__(self, file, nameu, names, prompts, keywords, comment, w, h, points=(), cat=CAT, lines=False):
        self.m = Master(file, nameu, names, prompts, keywords, comment=comment, scale="1:50",
                        line_style="Connector" if lines else None, fill_style="Normal" if lines else None,
                        text_style="Normal" if lines else None)
        self.m.cells(Width=(f"{w[0]} mm", f"{w[1]} in"), Height=(f"{h[0]} mm", f"{h[1]} in"))
        if lines:
            # a pure line object (stencils/README.md, Stilregeln): the line from the connector list
            self.m.cells(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", QuickStyleFillMatrix="100",
                         QuickStyleFontMatrix="1")
        self.user = ("# Fuge zwischen Flächen, 1 mm auf dem Papier\nJ: Value = 1 mm*ThePage!DrawingScale/ThePage!PageScale\n"
                     "   Value.us = 0.04 in*ThePage!DrawingScale/ThePage!PageScale\n"
                     f"msvShapeCategories: Value = {q(cat)}\n")
        self.prop = ""
        self.act = ""
        self.points = list(points)
        self.geo = []

    def choice(self, name, label, prompt, options, default=0, resize=False):
        """a variant: Prop.<name> (a list of T options), User.<name>, context menu rows; resize: every
        row also sets the box to User.BW x User.BH (size())"""
        opts = {l: ";".join(o[l] for o in options) for l in LANGS}
        u, p, a = choice_rows(name, label, prompt, opts, default)
        if resize:
            a = a.replace(f'.Format)")\n', '.Format)")+SETF(GETREF(Width),"User.BW")+SETF(GETREF(Height),"User.BH")\n')
        self.user += u
        self.prop += p
        self.act += a
        return self

    def size(self, index, sizes):
        """the real size of each variant: `index` a formula giving the variant's number, `sizes` per
        number ((w mm, w in), (h mm, h in)); the sizes are constants (User.W<k>, User.H<k>), so that an
        instance dropped beyond the range of eight scales them with its box (instance::place), and
        User.BW / User.BH pick the current one"""
        rows = "# Breite und Höhe jeder Ansicht (echte Maße, Konstanten: beim Ablegen außerhalb des Achterbereichs\n" \
               "# mit dem Shape umgerechnet); BW und BH die der aktuellen, die das Kontextmenü einsetzt\n"
        for k, ((wm, wu), (hm, hu)) in enumerate(sizes):
            rows += f"W{k}: Value = {wm} mm\n    Value.us = {wu} in\nH{k}: Value = {hm} mm\n    Value.us = {hu} in\n"

        def pick(c):
            f = f"User.{c}{len(sizes) - 1}"
            for k in range(len(sizes) - 2, -1, -1):
                f = f"IF({index}={k},User.{c}{k},{f})"
            return f
        self.user += rows + f"BW: Value = {pick('W')}\nBH: Value = {pick('H')}\n"
        return self

    def geom(self, rows, comment=None, show=None, nofill=False):
        self.geo.append((rows, comment, None if show is None else f"NOT({show})", nofill))
        return self

    def done(self, into=None):
        """write the sections and append the master to `into` (this module's SYMBOLS by default)"""
        m = self.m
        m.raw("[User]\n" + self.user)
        if self.prop:
            m.raw("[Property]\n" + self.prop)
        if self.act:
            m.raw("[Actions]\n" + self.act)
        if self.points:
            m.connections(self.points)
        for rows, comment, noshow, nofill in self.geo:
            m.geom(rows, comment=comment, noshow=noshow, nofill=nofill)
        (SYMBOLS if into is None else into).append(m)
        return m


VIEW = T("Ansicht", "View", "Vista", "Vista", "Vue")
VIEW_PROMPT = T("Draufsicht für den Grundriss, Seitenansicht für Schnitt und Ansicht", "Plan view for the floor plan, side view for sections and elevations",
                "Vista en planta para el plano, vista lateral para secciones y alzados", "Vista in pianta per la pianta, vista laterale per sezioni e prospetti",
                "Vue en plan pour le plan, vue latérale pour coupes et élévations")
PLAN = T("Draufsicht", "Plan view", "Vista en planta", "Vista in pianta", "Vue en plan")
SIDE = T("Seitenansicht", "Side view", "Vista lateral", "Vista laterale", "Vue latérale")
END = T("Stirnansicht", "End view", "Vista frontal", "Vista di testa", "Vue de bout")


def wall_point(plan_x, side_y, view="User.View=1", plan_y="Height"):
    """a connection point on the wall: in plan view at the top edge (plan_x), in the side view on the
    left edge (side_y, a formula)"""
    return (f"IF({view},0,{X(plan_x)})", f"IF({view},{side_y},{plan_y})", f"IF({view},1,0)", f"IF({view},0,-1)")


# ------------------------------------------------------------------------------- washbasin
s = San("washbasin", "Sanitary washbasin",
        T("Waschtisch", "Washbasin", "Lavabo", "Lavabo", "Lavabo"),
        T("Waschtisch in echter Größe, Draufsicht oder Seitenansicht; Anschlüsse an der Wand (oben), von vorn gesehen: links Warmwasser, in der Mitte Abwasser, rechts Kaltwasser.",
          "Washbasin in real size, plan or side view; connections at the wall (top), seen from the front: hot water left, waste in the middle, cold water right.",
          "Lavabo a tamaño real, en planta o de lado; conexiones en la pared (arriba), vistas de frente: agua caliente a la izquierda, desagüe en el centro, agua fría a la derecha.",
          "Lavabo in grandezza reale, in pianta o di lato; attacchi alla parete (in alto), visti di fronte: acqua calda a sinistra, scarico al centro, acqua fredda a destra.",
          "Lavabo en taille réelle, en plan ou de côté ; raccords au mur (en haut), vus de face : eau chaude à gauche, évacuation au milieu, eau froide à droite."),
        kw(T("Waschtisch, Waschbecken, Handwaschbecken, seitlich", "washbasin, wash basin, lavatory, side view", "lavabo, lavamanos",
             "lavabo, lavandino", "lavabo, vasque")),
        "Waschtisch (SH-205, Visio: Waschbecken, Waschbecken (seitl.)): Draufsicht 600 x 480 mm, Platte, Becken als Loch,\n"
        "Armatur als Loch; Seitenansicht 480 x 400 mm (Wand links): Becken, Armatur und Röhrensiphon zur Wand.\n"
        "Anschlüsse (DIN 1988, von vorn gesehen): 1 Kaltwasser rechts, 2 Warmwasser links, 3 Abwasser Mitte.",
        (600, 24), (480, 19),
        [wall_point(0.6, "Height*0.22"), wall_point(0.4, "Height*0.3"), wall_point(0.5, "Height*0.1375")])
s.choice("View", VIEW, VIEW_PROMPT, [PLAN, SIDE], 0, resize=True)
s.size("User.View", [((600, 24), (480, 19)), ((480, 19), (400, 16))])
V0, V1 = "User.View=0", "User.View=1"
s.geom(R(0, 0, 1, 1), "Draufsicht: Platte", V0)
s.geom(ell(0.5, 0.42, "Width*0.38", "Height*0.32"), "Becken (Loch)", V0)
s.geom(R(0.46, 0.8, 0.54, 0.94), "Armatur (Loch)", V0)
s.geom(P(mm_pts([(0, 150), (300, 150), (440, 220), (480, 260), (480, 300), (0, 300)], 480, 400)), "Seitenansicht: Becken", V1)
s.geom(P([(0.0833, up(0.75)), (0.1667, up(0.75)), (0.1667, 0.875), (0.3333, 0.875), (0.3333, 0.95), (0.0833, 0.95)]), "Armatur", V1)
s.geom(P([(0, 0.1), (0.5417, 0.1), (0.5417, down(0.375)), (0.4792, down(0.375)), (0.4792, 0.175), (0, 0.175)]), "Siphon zur Wand", V1)
s.done()

# ------------------------------------------------------------------------------- WC
s = San("wc", "Sanitary toilet",
        T("WC", "Toilet", "Inodoro", "WC", "WC"),
        T("WC in echter Größe: Stand-WC mit Spülkasten oder Wand-WC, Draufsicht oder Seitenansicht; an der Wand Kaltwasser und Abwasser.",
          "Toilet in real size: floor-standing with cistern or wall-hung, plan or side view; cold water and waste at the wall.",
          "Inodoro a tamaño real: de pie con cisterna o suspendido, en planta o de lado; agua fría y desagüe en la pared.",
          "WC in grandezza reale: a pavimento con cassetta o sospeso, in pianta o di lato; acqua fredda e scarico alla parete.",
          "WC en taille réelle : posé avec réservoir ou suspendu, en plan ou de côté ; eau froide et évacuation au mur."),
        kw(T("WC, Toilette, Klosett, Spülkasten, Wand-WC, Stand-WC", "toilet, WC, water closet, cistern, wall-hung", "inodoro, WC, váter",
             "WC, vaso, gabinetto", "WC, toilettes, cuvette")),
        "WC (SH-205, Visio: Toilette 1, Toilette 2, Toilette (seitl.)): Bauart Stand-WC mit aufgesetztem Spülkasten\n"
        "(Draufsicht 400 x 700 mm: Spülkasten, Becken mit Fuge, Öffnung als Loch; Seitenansicht 700 x 780 mm) oder\n"
        "Wand-WC mit Unterputzspülkasten (Draufsicht 360 x 540 mm, Becken mit gerader Rückseite; Seitenansicht\n"
        "540 x 400 mm).  Anschlüsse: 1 Kaltwasser, 2 Abwasser.",
        (400, 16), (700, 28),
        [wall_point(0.4, "Height*IF(User.Form=0,0.9,0.95)"), wall_point(0.5, "Height*IF(User.Form=0,0.2244,0.45)")])
s.choice("Form", T("Bauart", "Type", "Tipo", "Tipo", "Type"),
         T("Stand-WC mit aufgesetztem Spülkasten oder Wand-WC (Spülkasten in der Vorwand)", "Floor-standing with close-coupled cistern or wall-hung (cistern in the wall)",
           "De pie con cisterna o suspendido (cisterna empotrada)", "A pavimento con cassetta o sospeso (cassetta incassata)",
           "Posé avec réservoir ou suspendu (réservoir encastré)"),
         [T("Stand-WC mit Spülkasten", "Floor-standing with cistern", "De pie con cisterna", "A pavimento con cassetta", "Posé avec réservoir"),
          T("Wand-WC", "Wall-hung", "Suspendido", "Sospeso", "Suspendu")], 0, resize=True)
s.choice("View", VIEW, VIEW_PROMPT, [PLAN, SIDE], 0, resize=True)
s.size("User.View*2+User.Form", [((400, 16), (700, 28)), ((360, 14), (540, 21)), ((700, 28), (780, 31)), ((540, 21), (400, 16))])
A, B, C, D = ("AND(User.View=0,User.Form=0)", "AND(User.View=0,User.Form=1)", "AND(User.View=1,User.Form=0)", "AND(User.View=1,User.Form=1)")
s.geom(rect("0", "Height*0.78+User.J*0.5", "Width", "Height"), "Stand-WC, Draufsicht: Spülkasten", A)
s.geom(ell(0.5, 0.4, "Width*0.44", "Height*0.38-User.J*0.5"), "Becken", A)
s.geom(ell(0.5, 0.38, "Width*0.28", "Height*0.24"), "Öffnung (Loch)", A)
s.geom([moveto("Width*0.06", "Height"), lineto("Width*0.06", "Height*0.45"),
        "EllipticalArcTo  X = Width*0.94; Y = Height*0.45; A = Width*0.5; B = 0; C = 0 deg; D = Width/Height*0.9778\n",
        lineto("Width*0.94", "Height"), lineto("Width*0.06", "Height")], "Wand-WC, Draufsicht: Becken mit gerader Rückseite", B)
s.geom(ell(0.5, 0.45, "Width*0.28", "Height*0.27"), "Öffnung (Loch)", B)
s.geom(P(mm_pts([(120, 0), (400, 0), (430, 180), (620, 260), (700, 330), (700, 390), (40, 390), (40, 260), (120, 200)], 700, 780)),
       "Stand-WC, Seitenansicht: Fuß und Becken", C)
s.geom(P([(0, 0.1923), (0.1714, 0.1923), (0.1714, 0.2564), (0, 0.2564)]), "Abgang zur Wand (an den Fuß gestoßen)", C)
s.geom(P([(0.0571, up(0.5)), (0.9857, up(0.5)), (0.9857, 0.5385), (0.0571, 0.5385)]), "Sitz und Deckel", C)
s.geom(P([(0, up(0.5385)), (0.2857, up(0.5385)), (0.2857, 1), (0, 1)]), "Spülkasten", C)
s.geom(P(mm_pts([(0, 120), (170, 40), (330, 20), (450, 60), (515, 140), (540, 240), (540, 350), (0, 350)], 540, 400)),
       "Wand-WC, Seitenansicht: Becken, unten zur Wand hin ansteigend", D)
s.geom(P([(0.037, up(0.875)), (0.9815, up(0.875)), (0.9815, 1), (0.037, 1)]), "Sitz und Deckel", D)
s.done()

# ------------------------------------------------------------------------------- bathtub
s = San("bathtub", "Sanitary bathtub",
        T("Badewanne", "Bathtub", "Bañera", "Vasca da bagno", "Baignoire"),
        T("Badewanne in echter Größe: Draufsicht, Seitenansicht oder Stirnansicht; an der Wand Kaltwasser, Warmwasser und Abwasser.",
          "Bathtub in real size: plan, side or end view; cold water, hot water and waste at the wall.",
          "Bañera a tamaño real: en planta, de lado o de frente; agua fría, caliente y desagüe en la pared.",
          "Vasca da bagno in grandezza reale: in pianta, di lato o di testa; acqua fredda, calda e scarico alla parete.",
          "Baignoire en taille réelle : en plan, de côté ou de bout ; eau froide, eau chaude et évacuation au mur."),
        kw(T("Badewanne, Wanne, Bad, seitlich, Endansicht", "bathtub, bath, tub, side view, end view", "bañera, baño", "vasca, bagno",
             "baignoire, bain")),
        "Badewanne (SH-205, Visio: Bad, Bad (seitl.), Endansicht): Draufsicht 1700 x 750 mm, Wannenrand, die Wanne als\n"
        "Loch mit runder Kopfseite, der Ablauf als Punkt darin; Seitenansicht 1700 x 600 mm und Stirnansicht 750 x 600 mm:\n"
        "Wannenrand, Wannenkörper, zwei Füße (Deutung).  Anschlüsse an der Wand über dem Ablauf: 1 Kaltwasser,\n"
        "2 Warmwasser (links davon), 3 Abwasser.",
        (1700, 67), (750, 30),
        [("IF(User.View=2,0,Width*0.16)", "IF(User.View=2,Height*0.95,Height)", "IF(User.View=2,1,0)", "IF(User.View=2,0,-1)"),
         ("IF(User.View=2,0,Width*0.08)", "IF(User.View=2,Height*0.85,Height)", "IF(User.View=2,1,0)", "IF(User.View=2,0,-1)"),
         ("IF(User.View=2,0,Width*0.12)", "IF(User.View=0,Height,IF(User.View=1,0,Height*0.1))", "IF(User.View=2,1,0)",
          "IF(User.View=0,-1,IF(User.View=1,1,0))")])
s.choice("View", VIEW, T("Draufsicht, Seitenansicht (Längsseite) oder Stirnansicht", "Plan view, side view (long side) or end view",
                         "Vista en planta, lateral (lado largo) o frontal", "Vista in pianta, laterale (lato lungo) o di testa",
                         "Vue en plan, latérale (grand côté) ou de bout"), [PLAN, SIDE, END], 0, resize=True)
s.size("User.View", [((1700, 67), (750, 30)), ((1700, 67), (600, 24)), ((750, 30), (600, 24))])
V0, V1, V2 = "User.View=0", "User.View=1", "User.View=2"
s.geom(R(0, 0, 1, 1), "Draufsicht: Wannenrand", V0)
s.geom([moveto("Width*0.06", "Height*0.12"), lineto("Width*0.75", "Height*0.12"),
        "EllipticalArcTo  X = Width*0.75; Y = Height*0.88; A = Width*0.95; B = Height*0.5; C = 0 deg; D = Width/Height*0.5263\n",
        lineto("Width*0.06", "Height*0.88"), lineto("Width*0.06", "Height*0.12")], "Wanne (Loch)", V0)
s.geom(ell(0.12, 0.5, "Width*0.02", "Width*0.02"), "Ablauf (in der Wanne: wieder gefüllt)", V0)
s.geom(R(0, 0.9, 1, 1), "Seitenansicht: Wannenrand", V1)
s.geom(P([(0.0588, 0.2), (0.9412, 0.2), (0.9941, down(0.9)), (0.0059, down(0.9))]), "Wannenkörper", V1)
s.geom(P([(0.1176, 0), (0.1882, 0), (0.1882, down(0.2)), (0.1176, down(0.2))]), "Füße", V1)
s.geom(P([(0.8118, 0), (0.8824, 0), (0.8824, down(0.2)), (0.8118, down(0.2))]), None, V1)
s.geom(R(0, 0.9, 1, 1), "Stirnansicht: Wannenrand", V2)
s.geom(P([(0.1467, 0.2), (0.8533, 0.2), (0.9867, down(0.9)), (0.0133, down(0.9))]), "Wannenkörper", V2)
s.geom(P([(0.24, 0), (0.4, 0), (0.4, down(0.2)), (0.24, down(0.2))]), "Füße", V2)
s.geom(P([(0.6, 0), (0.76, 0), (0.76, down(0.2)), (0.6, down(0.2))]), None, V2)
s.done()

# ------------------------------------------------------------------------------- shower tray
s = San("shower", "Sanitary shower tray",
        T("Duschwanne", "Shower tray", "Plato de ducha", "Piatto doccia", "Receveur de douche"),
        T("Duschwanne in echter Größe (Draufsicht) mit den Diagonalen; die Wand oben.",
          "Shower tray in real size (plan view) with its diagonals; the wall at the top.",
          "Plato de ducha a tamaño real (vista en planta) con sus diagonales; la pared arriba.",
          "Piatto doccia in grandezza reale (vista in pianta) con le diagonali; la parete in alto.",
          "Receveur de douche en taille réelle (vue en plan) avec ses diagonales ; le mur en haut."),
        kw(T("Dusche, Duschwanne, Brause", "shower, shower tray", "ducha, plato de ducha", "doccia, piatto doccia", "douche, receveur")),
        "Duschwanne (SH-205): Quadrat 900 x 900 mm mit den Diagonalen und dem Ablauf (Deutung nach DIN 1356-1).",
        (900, 36), (900, 36), [("Width*0.5", "Height", "0", "-1"), ("Width*0.5", "Height*0.5", "0", "0")])
s.geom(R(0, 0, 1, 1), "Wanne")
s.geom(seg("0", "0", "Width", "Height") + seg("0", "Height", "Width", "0"), "Diagonalen", nofill=True)
s.geom(ell(0.5, 0.5, "Width*0.05", "Width*0.05"), "Ablauf (Loch)")
s.done()

# ------------------------------------------------------------------------------- radiator
s = San("radiator", "Radiator",
        T("Heizkörper", "Radiator", "Radiador", "Radiatore", "Radiateur"),
        T("Heizkörper in echter Größe (Draufsicht) vor der Wand; Vor- und Rücklauf an den Enden. Ziehen Sie die Länge.",
          "Radiator in real size (plan view) in front of the wall; flow and return at its ends. Drag its length.",
          "Radiador a tamaño real (vista en planta) delante de la pared; ida y retorno en los extremos. Arrastre su longitud.",
          "Radiatore in grandezza reale (vista in pianta) davanti alla parete; mandata e ritorno alle estremità. Trascina la lunghezza.",
          "Radiateur en taille réelle (vue en plan) devant le mur ; départ et retour aux extrémités. Faites glisser sa longueur."),
        T("Heizkörper, Radiator, Plattenheizkörper, Heizung", "radiator, panel radiator, heater, heating", "radiador, calefacción",
          "radiatore, termosifone, riscaldamento", "radiateur, chauffage"),
        "Heizkörper (SH-205, Visio: Radiator): Rechteck 1000 x 100 mm mit Lamellen quer (Deutung); Anschlüsse an den Enden\n"
        "unten (Vorlauf links, Rücklauf rechts).", (1000, 40), (100, 4), [("0", "Height*0.5", "1", "0"), ("Width", "Height*0.5", "-1", "0")],
        cat="Building;Heating")
s.geom(R(0, 0, 1, 1), "Heizkörper")
rows = []
for k in range(1, 12):
    rows += seg(f"Width*{k / 12:.4f}", "0", f"Width*{k / 12:.4f}", "Height")
s.geom(rows, "Lamellen", nofill=True)
s.done()

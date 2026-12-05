# parts.py -- (JD41) shared helpers of the standard part tables (sym_springs*.py, sym_screws*.py) for
# make_mech.py: parts drawn to scale in their real sizes from shape data.  Not a table itself.
#
# What every part master is (stencils/README.md, "Maschinenbau (JD41)"):
# - The real size: the thread size is a list in the shape data (Prop.Size, M3 ... M24) and a submenu
#   of the context menu; the lengths of the part (head height, width across flats ...) come from the
#   tables of the standard for that size (User cells with nested IF over User.I, the index of the
#   size); a length the user chooses (Prop.Length, mm) is a number.  Width and Height follow (GUARD,
#   locked): a part changes its size through its data, not with the handles.  On a page of another
#   scale it keeps its real size (2:1 draws it twice as large on paper).
# - Look: visible edges in the line of the connector list (as the fluid symbols), the part's faces
#   with the light tint of the variant colour (a part in front hides what lies behind it); thin lines
#   (thread roots, ISO 6410) in the part Thin at half the line weight; centre lines dash-dot in the
#   part Axis, 2 mm beyond the outline.  The geometry is written in lengths (formulas of the User
#   cells), not in shares of the box.
# - The label (position number, designation) sits above the part and stays upright, a yellow handle
#   moves it (as the electrical symbols).
#
# A table builds a Part (a plans_common.Master with these cells) and adds its geometry with body(),
# lines(), thin() and axis(); points are pairs of formulas (strings) or numbers in mm.

import plans_common as PC
from make_pid import T, cells5

LANGS = PC.LANGS

# ------------------------------------------------------------------------------- sizes and tables

SIZES = ["M3", "M4", "M5", "M6", "M8", "M10", "M12", "M16", "M20", "M24"]
D = [3, 4, 5, 6, 8, 10, 12, 16, 20, 24]                                   # nominal diameter
P = [0.5, 0.7, 0.8, 1, 1.25, 1.5, 1.75, 2, 2.5, 3]                      # pitch, coarse thread
# ISO 4014 / 4017 hexagon head bolts and screws, ISO 4032 nuts
HEX_S = [5.5, 7, 8, 10, 13, 16, 18, 24, 30, 36]                         # width across flats
HEX_K = [2, 2.8, 3.5, 4, 5.3, 6.4, 7.5, 10, 12.5, 15]                   # head height
HEX_E = [6.01, 7.66, 8.79, 11.05, 14.38, 17.77, 20.03, 26.75, 33.53, 39.98]  # width across corners
NUT_M = [2.4, 3.2, 4.7, 5.2, 6.8, 8.4, 10.8, 14.8, 18, 21.5]            # nut height
# ISO 4762 hexagon socket head cap screws
CAP_DK = [5.5, 7, 8.5, 10, 13, 16, 18, 24, 30, 36]                      # head diameter (k = d)
CAP_S = [2.5, 3, 4, 5, 6, 8, 10, 14, 17, 19]                            # socket width
# ISO 7089 plain washers
WASH_D1 = [3.2, 4.3, 5.3, 6.4, 8.4, 10.5, 13, 17, 21, 25]
WASH_D2 = [7, 9, 10, 12, 16, 20, 24, 30, 37, 44]
WASH_H = [0.5, 0.8, 1, 1.6, 1.6, 2, 2.5, 3, 3, 4]


def n(x):
    return PC.n(x)


def table(values, index="User.I"):
    """a value of a size table as a formula: nested IF over the size index, in mm"""
    f = n(values[-1])
    for k in range(len(values) - 2, -1, -1):
        f = f"IF({index}={k},{n(values[k])},{f})"
    return f"({f})*1 mm"


def q(s):
    return PC.q(s)


SIZE_LABEL = T("Gewindegröße", "Thread size", "Métrica", "Filettatura", "Filetage")
SIZE_PROMPT = T("Nenndurchmesser des metrischen Gewindes (ISO 261); Maße des Teils nach der Norm",
                "Nominal diameter of the metric thread (ISO 261); the part's dimensions follow the standard",
                "Diámetro nominal de la rosca métrica (ISO 261); las medidas siguen la norma",
                "Diametro nominale della filettatura metrica (ISO 261); le misure seguono la norma",
                "Diamètre nominal du filetage métrique (ISO 261) ; les cotes suivent la norme")
LEN_LABEL = T("Länge l (mm)", "Length l (mm)", "Longitud l (mm)", "Lunghezza l (mm)", "Longueur l (mm)")
LEN_PROMPT = T("Nennlänge in Millimetern", "Nominal length in millimetres", "Longitud nominal en milímetros",
               "Lunghezza nominale in millimetri", "Longueur nominale en millimètres")
SIZE_MENU = T("Gewindegröße", "Thread size", "Métrica", "Filettatura", "Filetage")
TEXT_TIP = T("Beschriftung verschieben", "Move the label", "Mover la etiqueta", "Sposta l'etichetta", "Déplacer l'étiquette")

LOOK = [
    ("QuickStyleType", "3"), ("QuickStyleLineMatrix", "2"), ("QuickStyleLineColor", "100"), ("QuickStyleFillMatrix", "1"),
    ("QuickStyleFillColor", "100"), ("QuickStyleFontMatrix", "1"), ("BeginArrow", "0"), ("EndArrow", "0"),
    ("FillForegnd", "THEMEGUARD(MSOTINT(THEMEVAL(QuickStyleFillColor),85))"), ("FillBkgnd", "FillForegnd"),
]


def X(v):
    """a coordinate: a formula as it is, a number as mm"""
    return v if isinstance(v, str) else PC.mm(v)


class Part:
    """a standard part master: `w`, `h` formulas of its box (lengths), its geometry added with the
    methods below; `size`: default index into SIZES or None (a part without thread size);
    `length`: default Prop.Length or None; `user`: further User rows (name, formula, comment)"""

    def __init__(self, nameu, file, names, desc, keywords, w, h, comment, size=5, length=None, user=(), props=(),
                 categories="Mechanical;Part", label="top"):
        self.m = PC.Master(file, nameu, names, {l: desc[l] for l in LANGS}, keywords, comment=comment,
                           line_style="Connector", fill_style="Normal", text_style="Normal")
        self.file = file
        self.name_u = nameu
        self.size = size
        self.length = length
        self.user = list(user)
        self.props = list(props)
        self.categories = categories
        self.label = label
        self.w, self.h = w, h
        self.own = []      # sections of the master shape (rendered strings)
        self.thin_ = []    # sections of the part Thin
        self.axis_ = []    # sections of the part Axis
        self.cover_ = []   # sections of the part Cover (tinted faces over the shape's own: rolling elements)
        self.actions = []  # extra action rows (dicts as plans_common)
        self.extra = []    # extra [Shape] cells

    # ---- geometry
    def body(self, pts, show=None):
        """a closed face: tinted and outlined"""
        self.own.append(self._sec(pts, True, show))
        return self

    def lines(self, *polylines, show=None):
        """visible edges (no fill): each argument a list of points"""
        self.own.append(self._lines(polylines, show))
        return self

    def circle(self, cx, cy, r, fill=True, show=None):
        rows = PC.ellipse(X(cx), X(cy), X(r), X(r))
        sec = "[Geometry]\n" + (f"NoShow = NOT({show})\n" if show else "") + ("" if fill else "NoFill = TRUE\n") + rows
        self.own.append(sec)
        return self

    def thin(self, *polylines, show=None):
        """thin lines (thread roots, hatching): in the part Thin"""
        self.thin_.append(self._lines(polylines, show, part=True))
        return self

    def thin_arc(self, x0, y0, x1, y1, mx, my, show=None):
        """a thin circular arc from (x0, y0) to (x1, y1) through (mx, my) (the 3/4 circle of a thread)"""
        sec = "[Geometry]\nNoFill = TRUE\n" + (f"NoShow = NOT({self._p(show)})\n" if show else "")
        sec += PC.moveto(self._p(X(x0)), self._p(X(y0))) + PC.earcto(self._p(X(x1)), self._p(X(y1)), self._p(X(mx)), self._p(X(my)))
        self.thin_.append(sec)
        return self

    def cover(self, pts=None, circle=None, show=None):
        """a tinted face over the shape's own faces (a ball over the rings: Visio fills the faces of one
        shape by the even-odd rule, overlapping faces would cut holes): a polygon or circle (cx, cy, r)"""
        sec = "[Geometry]\n" + (f"NoShow = NOT({self._p(show)})\n" if show else "")
        if circle is not None:
            cx, cy, r = (self._p(X(v)) for v in circle)
            sec += PC.ellipse(cx, cy, r, r)
        else:
            rows = [PC.moveto(self._p(X(pts[0][0])), self._p(X(pts[0][1])))] + [PC.lineto(self._p(X(x)), self._p(X(y))) for x, y in pts[1:]]
            rows.append(PC.lineto(self._p(X(pts[0][0])), self._p(X(pts[0][1]))))
            sec += "".join(rows)
        self.cover_.append(sec)
        return self

    def axis_circle(self, cx, cy, r, show=None):
        """a dash-dot circle in the part Axis (the pitch circle of a gear, ISO 2203)"""
        sec = "[Geometry]\nNoFill = TRUE\n" + (f"NoShow = NOT({self._p(show)})\n" if show else "")
        cx, cy, r = (self._p(X(v)) for v in (cx, cy, r))
        self.axis_.append(sec + PC.ellipse(cx, cy, r, r))
        return self

    def thin_circle(self, cx, cy, r, show=None):
        """a thin circle in the part Thin"""
        sec = "[Geometry]\nNoFill = TRUE\n" + (f"NoShow = NOT({self._p(show)})\n" if show else "")
        cx, cy, r = (self._p(X(v)) for v in (cx, cy, r))
        self.thin_.append(sec + PC.ellipse(cx, cy, r, r))
        return self

    def axis(self, *polylines, show=None):
        """centre lines: in the part Axis (dash-dot)"""
        self.axis_.append(self._lines(polylines, show, part=True))
        return self

    def _p(self, f):
        """a formula of the master shape as seen from a part: its User cells and box are Sheet.1's"""
        import re
        f = re.sub(r"(?<![!.\w])User\.", "Sheet.1!User.", f)
        f = re.sub(r"(?<![!.\w])(Width|Height)\b", r"Sheet.1!\1", f)
        return f

    def _sec(self, pts, closed, show):
        sec = "[Geometry]\n" + (f"NoShow = NOT({show})\n" if show else "")
        rows = [PC.moveto(X(pts[0][0]), X(pts[0][1]))] + [PC.lineto(X(x), X(y)) for x, y in pts[1:]]
        if closed:
            rows.append(PC.lineto(X(pts[0][0]), X(pts[0][1])))
        return sec + "".join(rows)

    def _lines(self, polylines, show, part=False):
        f = self._p if part else (lambda v: v)
        sec = "[Geometry]\nNoFill = TRUE\n" + (f"NoShow = NOT({f(show)})\n" if show else "")
        for pl in polylines:
            sec += PC.moveto(f(X(pl[0][0])), f(X(pl[0][1])))
            for x, y in pl[1:]:
                sec += PC.lineto(f(X(x)), f(X(y)))
        return sec

    # ---- the master
    def render(self, gen):
        m = self.m
        cells = [("Width", f"GUARD({self.w})"), ("Height", f"GUARD({self.h})"), ("LockWidth", "1"), ("LockHeight", "1")]
        cells += LOOK
        has_parts = bool(self.thin_ or self.axis_ or self.cover_)
        if has_parts:
            cells += [("SelectMode", "0"), ("DisplayMode", "1")]
        cells += [("TxtWidth", "MAX(TEXTWIDTH(TheText)*1.15+1 mm,4 mm)"), ("TxtHeight", "TEXTHEIGHT(TheText,TxtWidth)"),
                  ("TxtPinX", "Controls.Row_1"), ("TxtPinY", "Controls.Row_1.Y"), ("TxtLocPinX", "TxtWidth*0.5"),
                  ("TxtLocPinY", "TxtHeight*0.5"), ("TxtAngle", "IF(BITXOR(FlipX,FlipY),1,-1)*Angle")]
        cells += self.extra
        m.shape = []
        for k, v in cells:
            m.cell(k, v)
        users = [("msvShapeCategories", q(self.categories))]
        if self.size is not None:
            users.append(("I", "MAX(0,LOOKUP(Prop.Size,Prop.Size.Format))", None, "Index der Gewindegröße in SIZES"))
            users.append(("D", table(D), None, "Nenndurchmesser d"))
            users.append(("P", table(P), None, "Steigung P (Regelgewinde)"))
            users.append(("D3", "User.D-1.2269*User.P", None, "Kerndurchmesser (ISO 724), die dünne Linie nach ISO 6410"))
        if self.length is not None:
            users.append(("L", "Prop.Length*1 mm", None, "Länge l"))
        users += self.user
        m.sections = []
        m.user(users)
        props = []
        if self.size is not None:
            props.append({"name": "Size", "type": 1, "label": SIZE_LABEL, "prompt": SIZE_PROMPT, "format": q(";".join(SIZES)),
                          "value": f"INDEX({self.size},Prop.Size.Format)"})
        if self.length is not None:
            props.append({"name": "Length", "type": 2, "label": LEN_LABEL, "prompt": LEN_PROMPT, "value": n(self.length)})
        props += self.props
        if props:
            m.props(props)
        acts = []
        if self.size is not None:
            acts.append({"name": "Size", "menu": SIZE_MENU})
            for k, sz in enumerate(SIZES):
                acts.append({"name": f"Size{k}", "action": f'SETF(GETREF(Prop.Size),"INDEX({k},Prop.Size.Format)")',
                             "checked": f"User.I={k}", "flyout": True, "menu": {l: sz for l in LANGS}})
        acts += self.actions
        if acts:
            m.actions(acts)
        across = "0.5*(ABS(SIN(Angle))*TxtWidth+ABS(COS(Angle))*TxtHeight)"
        along = "0.5*(ABS(SIN(Angle))*TxtHeight+ABS(COS(Angle))*TxtWidth)"
        if self.label == "top":
            x, y = "Width*0.5", f"Height+1 mm+{across}"
        elif self.label == "bottom":
            x, y = "Width*0.5", f"-1 mm-{across}"
        else:
            x, y = f"Width+1 mm+{along}", "Height*0.5"
        m.controls([{"name": "Row_1", "x": x, "y": y, "xdyn": "Controls.Row_1", "ydyn": "Controls.Row_1.Y",
                     "xcon": '(Controls.Row_1>Width/2)*2+2+IF(OR(HideText,STRSAME(SHAPETEXT(TheText),"")),5,0)',
                     "ycon": "(Controls.Row_1.Y>Height/2)*2+2", "tip": TEXT_TIP}])
        for sec in self.own:
            m.raw(sec)
        m.parts = []
        if self.cover_:
            head = ("# getönte Flächen über den eigenen (Wälzkörper über den Ringen)\n[Shape]\n"
                    "LineColor = Sheet.1!LineColor\nLineWeight = Sheet.1!LineWeight\nLinePattern = 1\n"
                    "FillForegnd = Sheet.1!FillForegnd\nFillBkgnd = Sheet.1!FillForegnd\nFillPattern = 1\n"
                    "ShdwPattern = 0\nLockTextEdit = 1\n")
            m.part("Cover", head + "".join("\n" + s for s in self.cover_))
        if self.thin_:
            head = ("# dünne Linien (ISO 128: Gewindegrund, ISO 6410) in halber Linienbreite\n[Shape]\n"
                    "LineColor = Sheet.1!LineColor\nLineWeight = Sheet.1!LineWeight*0.5\nLinePattern = 1\n"
                    "ShdwPattern = 0\nLockTextEdit = 1\n")
            m.part("Thin", head + "".join("\n" + s for s in self.thin_))
        if self.axis_:
            head = ("# Mittellinien strichpunktiert (ISO 128), dünn\n[Shape]\n"
                    "LineColor = Sheet.1!LineColor\nLineWeight = Sheet.1!LineWeight*0.5\nLinePattern = 4\n"
                    "ShdwPattern = 0\nLockTextEdit = 1\n")
            m.part("Axis", head + "".join("\n" + s for s in self.axis_))
        return m.render(gen)

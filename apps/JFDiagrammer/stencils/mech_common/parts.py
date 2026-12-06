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
# lines(), thin() and axis(); points are pairs of formulas (strings) or numbers in mm.  A point of
# four (x, y, mx, my) is a circular arc to (x, y) through (mx, my) (EllipticalArcTo).
#
# (JD41, drawing wave) Further means of a part:
# - its own size list: `sizes` names (a part of SIZES keeps the thread cells User.D, User.P,
#   User.D3; any other list, rivet diameters or key sizes, only User.I) with `size_text` = (label,
#   prompt, menu) in five languages when it is no thread size;
# - hidden edges dashed in the part Hidden (dashed(), ISO 128 line 02.1, a socket in a side view), solid marks
#   in the line colour in the part Ink (arrowheads), a face without outline (body(noline=True)) whose
#   edges are drawn as lines and thin break lines;
# - a text of its own (`text`, `fields`: a designation such as "1:10" or "ISO 6411-A4/8,5") and a
#   leader from the label's reference line to a point of the part (designation()), the label's
#   default place as a pair of formulas (`label`).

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


def table(values, index="User.I", unit=" mm"):
    """a value of a size table as a formula: nested IF over the size index, in mm (unit "" for a
    plain number)"""
    f = n(values[-1])
    for k in range(len(values) - 2, -1, -1):
        f = f"IF({index}={k},{n(values[k])},{f})"
    return f"({f})*1{unit}" if unit else f"({f})"


def pick(values, names):
    """the values of a table over SIZES for the thread sizes `names` (a part's own thread list)"""
    return [values[SIZES.index(s)] for s in names]


# search terms a part's keywords are filled up with (fill_keywords): standard parts, form elements
KW_PARTS = T(["Normteil", "Verbindungselement", "Maschinenbau", "technische Zeichnung"],
             ["standard part", "fastener", "mechanical engineering", "technical drawing"],
             ["pieza normalizada", "elemento de unión", "ingeniería mecánica", "dibujo técnico"],
             ["parte normalizzata", "elemento di collegamento", "ingegneria meccanica", "disegno tecnico"],
             ["pièce normalisée", "élément de fixation", "construction mécanique", "dessin technique"])
KW_FORMS = T(["Maschinenbau", "technische Zeichnung", "Konstruktion", "Normteil"],
             ["mechanical engineering", "technical drawing", "design", "standard part"],
             ["ingeniería mecánica", "dibujo técnico", "diseño", "pieza normalizada"],
             ["ingegneria meccanica", "disegno tecnico", "progettazione", "parte normalizzata"],
             ["construction mécanique", "dessin technique", "conception", "pièce normalisée"])


def fill_keywords(parts, pool, least=5):
    """the keywords of the parts filled up to `least` per language with the terms of `pool` they do
    not have yet (the style rule asks for 5 to 8)"""
    for p in parts:
        kw = p.m.keywords
        for l in LANGS:
            have = [x.strip() for x in kw[l].split(",") if x.strip()]
            for t in pool[l]:
                if len(have) >= least:
                    break
                if t.lower() not in (h.lower() for h in have):
                    have.append(t)
            kw[l] = ", ".join(have)


# drawing units per paper unit of the page (a leader's arrowhead prints alike on every scale)
PAPER = "ThePage!DrawingScale/ThePage!PageScale"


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
    methods below; `size`: default index into the size list or None (a part without a size list);
    `sizes`: its size list (default SIZES, the thread sizes M3 ... M24; a part of SIZES stays a thread
    list, any other list needs `size_text` = (label, prompt, menu)); `length`: default Prop.Length or
    None; `user`: further User rows (name, formula, comment); `text`/`fields`: the label's text in
    five languages and its [Field] rows; `label`: "top", "bottom", "right" or a pair of formulas;
    `length_text`: (label, prompt) of Prop.Length when it is no nominal length (a depth, a thickness)"""

    def __init__(self, nameu, file, names, desc, keywords, w, h, comment, size=5, length=None, user=(), props=(),
                 categories="Mechanical;Part", label="top", sizes=None, size_text=None, text=None, fields=(),
                 length_text=None):
        self.m = PC.Master(file, nameu, names, {l: desc[l] for l in LANGS}, keywords, comment=comment,
                           line_style="Connector", fill_style="Normal", text_style="Normal", text=text)
        self.file = file
        self.name_u = nameu
        self.size = size
        self.sizes = list(sizes) if sizes is not None else list(SIZES)
        self.size_text = size_text
        self.thread = size_text is None
        if self.thread and any(s not in SIZES for s in self.sizes):
            raise ValueError(f"{nameu}: a size list of its own needs size_text")
        self.length = length
        self.length_text = length_text
        self.user = list(user)
        self.props = list(props)
        self.fields = list(fields)
        self.categories = categories
        self.label = label
        self.w, self.h = w, h
        self.own = []      # sections of the master shape (rendered strings)
        self.thin_ = []    # sections of the part Thin
        self.axis_ = []    # sections of the part Axis
        self.cover_ = []   # sections of the part Cover (tinted faces over the shape's own: rolling elements)
        self.hidden_ = []  # sections of the part Hidden (dashed)
        self.ink_ = []     # sections of the part Ink (solid in the line colour)
        self.actions = []  # extra action rows (dicts as plans_common)
        self.extra = []    # extra [Shape] cells

    # ---- geometry
    def body(self, pts, show=None, noline=False):
        """a closed face: tinted and outlined (noline: tinted only, its edges drawn with lines() and
        thin())"""
        self.own.append(self._sec(pts, True, show, noline=noline))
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
        if circle is not None:
            sec = "[Geometry]\n" + (f"NoShow = NOT({self._p(show)})\n" if show else "")
            cx, cy, r = (self._p(X(v)) for v in circle)
            sec += PC.ellipse(cx, cy, r, r)
        else:
            sec = self._sec(pts, True, show, part=True)
        self.cover_.append(sec)
        return self

    def dashed(self, *polylines, show=None):
        """hidden edges (ISO 128 line 02.1, thin dashed): in the part Hidden"""
        self.hidden_.append(self._lines(polylines, show, part=True))
        return self

    def ink(self, pts, show=None):
        """a solid face in the line colour (an arrowhead): in the part Ink"""
        self.ink_.append(self._sec(pts, True, show, part=True, noline=True))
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

    def designation(self, tx, ty, sym=0, show=None):
        """the label as a designation on a reference line (thin, under the text, `sym` longer to the
        left for a symbol in front of the text) with a thin leader from its nearer end to (tx, ty) and
        a solid arrowhead there (ISO 128-22: a leader ending on an outline); the arrowhead 2.5 mm long
        on paper.  Uses the User cells RL (left end of the line), RY (its height), RX (the leader's
        start) and RA (the leader's angle)"""
        self.user += [("RL", f"Controls.Row_1-TxtWidth*0.5-({X(sym)})", None, "linkes Ende der Bezugslinie (Platz für das Symbol)"),
                      ("RY", "Controls.Row_1.Y-TxtHeight*0.5", None, "Höhe der Bezugslinie unter dem Text"),
                      ("RX", f"IF({X(tx)}<Controls.Row_1,User.RL,Controls.Row_1+TxtWidth*0.5)", None, "Anfang der Hinweislinie"),
                      ("RA", f"ATAN2(({X(ty)})-User.RY,({X(tx)})-User.RX)", None, "Richtung der Hinweislinie")]
        self.thin([("User.RL", "User.RY"), ("Controls.Row_1+TxtWidth*0.5", "User.RY")], [("User.RX", "User.RY"), (tx, ty)], show=show)
        L, Hh = f"2.5 mm*{PAPER}", f"0.6 mm*{PAPER}"
        tx, ty = X(tx), X(ty)
        p1 = (f"{tx}-COS(User.RA)*{L}+SIN(User.RA)*{Hh}", f"{ty}-SIN(User.RA)*{L}-COS(User.RA)*{Hh}")
        p2 = (f"{tx}-COS(User.RA)*{L}-SIN(User.RA)*{Hh}", f"{ty}-SIN(User.RA)*{L}+COS(User.RA)*{Hh}")
        self.ink([(tx, ty), p1, p2], show=show)
        return self

    def _p(self, f):
        """a formula of the master shape as seen from a part: its User cells and box are Sheet.1's"""
        import re
        f = re.sub(r"(?<![!.\w])User\.", "Sheet.1!User.", f)
        f = re.sub(r"(?<![!.\w])(Width|Height|TxtWidth|TxtHeight)\b", r"Sheet.1!\1", f)
        f = re.sub(r"(?<![!.\w])Controls\.", "Sheet.1!Controls.", f)
        return f

    def _rows(self, pts, f):
        """MoveTo and LineTo / EllipticalArcTo rows of a point list"""
        rows = PC.moveto(f(X(pts[0][0])), f(X(pts[0][1])))
        for p in pts[1:]:
            if len(p) == 4:
                rows += PC.earcto(f(X(p[0])), f(X(p[1])), f(X(p[2])), f(X(p[3])))
            else:
                rows += PC.lineto(f(X(p[0])), f(X(p[1])))
        return rows

    def _sec(self, pts, closed, show, part=False, noline=False):
        f = self._p if part else (lambda v: v)
        sec = "[Geometry]\n" + ("NoLine = TRUE\n" if noline else "") + (f"NoShow = NOT({f(show)})\n" if show else "")
        rows = self._rows(pts, f)
        if closed and tuple(pts[-1][:2]) != tuple(pts[0][:2]):
            rows += PC.lineto(f(X(pts[0][0])), f(X(pts[0][1])))
        return sec + rows

    def _lines(self, polylines, show, part=False):
        f = self._p if part else (lambda v: v)
        sec = "[Geometry]\nNoFill = TRUE\n" + (f"NoShow = NOT({f(show)})\n" if show else "")
        for pl in polylines:
            sec += self._rows(pl, f)
        return sec

    # ---- the master
    def render(self, gen):
        m = self.m
        cells = [("Width", f"GUARD({self.w})"), ("Height", f"GUARD({self.h})"), ("LockWidth", "1"), ("LockHeight", "1")]
        cells += LOOK
        has_parts = bool(self.thin_ or self.axis_ or self.cover_ or self.hidden_ or self.ink_)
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
            if self.thread:
                users.append(("I", "MAX(0,LOOKUP(Prop.Size,Prop.Size.Format))", None,
                              "Index der Gewindegröße in SIZES" if self.sizes == SIZES else
                              "Index der Gewindegröße in der eigenen Liste (" + ", ".join(self.sizes) + ")"))
                users.append(("D", table(pick(D, self.sizes)), None, "Nenndurchmesser d"))
                users.append(("P", table(pick(P, self.sizes)), None, "Steigung P (Regelgewinde)"))
                users.append(("D3", "User.D-1.2269*User.P", None, "Kerndurchmesser (ISO 724), die dünne Linie nach ISO 6410"))
            else:
                users.append(("I", "MAX(0,LOOKUP(Prop.Size,Prop.Size.Format))", None, "Index in der Größenliste"))
        if self.length is not None:
            users.append(("L", "Prop.Length*1 mm", None, "Länge l"))
        users += self.user
        m.sections = []
        m.user(users)
        props = []
        if self.size is not None:
            if self.thread:
                props.append({"name": "Size", "type": 1, "label": SIZE_LABEL, "prompt": SIZE_PROMPT, "format": q(";".join(self.sizes)),
                              "value": f"INDEX({self.size},Prop.Size.Format)"})
            else:
                lab, prompt, _ = self.size_text
                fmt = self.sizes if isinstance(self.sizes[0], dict) else None
                props.append({"name": "Size", "type": 1, "label": lab, "prompt": prompt,
                              "format": {l: ";".join(s[l] for s in self.sizes) for l in LANGS} if fmt else q(";".join(self.sizes)),
                              "value": f"INDEX({self.size},Prop.Size.Format)"})
        if self.length is not None:
            lab, prompt = self.length_text or (LEN_LABEL, LEN_PROMPT)
            props.append({"name": "Length", "type": 2, "label": lab, "prompt": prompt, "value": n(self.length)})
        props += self.props
        if props:
            m.props(props)
        acts = []
        if self.size is not None:
            acts.append({"name": "Size", "menu": SIZE_MENU if self.thread else self.size_text[2]})
            for k, sz in enumerate(self.sizes):
                acts.append({"name": f"Size{k}", "action": f'SETF(GETREF(Prop.Size),"INDEX({k},Prop.Size.Format)")',
                             "checked": f"User.I={k}", "flyout": True, "menu": sz if isinstance(sz, dict) else {l: sz for l in LANGS}})
        acts += self.actions
        if acts:
            m.actions(acts)
        if self.fields:
            m.fields(self.fields)
        across = "0.5*(ABS(SIN(Angle))*TxtWidth+ABS(COS(Angle))*TxtHeight)"
        along = "0.5*(ABS(SIN(Angle))*TxtHeight+ABS(COS(Angle))*TxtWidth)"
        if isinstance(self.label, tuple):
            x, y = self.label
        elif self.label == "top":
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
        if self.hidden_:
            head = ("# verdeckte Kanten (ISO 128, Linie 02.1) gestrichelt, dünn\n[Shape]\n"
                    "LineColor = Sheet.1!LineColor\nLineWeight = Sheet.1!LineWeight*0.5\nLinePattern = 2\n"
                    "ShdwPattern = 0\nLockTextEdit = 1\n")
            m.part("Hidden", head + "".join("\n" + s for s in self.hidden_))
        if self.axis_:
            head = ("# Mittellinien strichpunktiert (ISO 128), dünn\n[Shape]\n"
                    "LineColor = Sheet.1!LineColor\nLineWeight = Sheet.1!LineWeight*0.5\nLinePattern = 4\n"
                    "ShdwPattern = 0\nLockTextEdit = 1\n")
            m.part("Axis", head + "".join("\n" + s for s in self.axis_))
        if self.ink_:
            head = ("# volle Flächen in der Linienfarbe (Pfeilspitzen der Hinweislinien)\n[Shape]\n"
                    "LineColor = Sheet.1!LineColor\nLinePattern = 1\nFillForegnd = Sheet.1!LineColor\n"
                    "FillBkgnd = Sheet.1!LineColor\nFillPattern = 1\nShdwPattern = 0\nLockTextEdit = 1\n")
            m.part("Ink", head + "".join("\n" + s for s in self.ink_))
        return m.render(gen)

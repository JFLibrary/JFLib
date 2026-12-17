#!/usr/bin/env python3
# make_house_of_quality.py -- (JD36) writes the masters and stencil.txt of the House of Quality stencil
# (SH-042, Six Sigma, QFD; stencils/house_of_quality).  Deterministic; run it after a change here and
# commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_house_of_quality.py
#
# Do not edit the .master files of house_of_quality/ by hand.  What the stencil is (stencils/README.md,
# "Geschäftsprozess (JD36)"):
#
# - One mechanism for all grids, the one of JD26 ("Anzahl aus Shape-Daten"): the number of rows and
#   columns is shape data (Prop.Rows, Prop.Columns), the size of a cell follows the shape's size (stretch
#   the shape, the cells follow).  Every text cell (requirement, feature, weight, target) is a part with
#   its own text, hidden above the count (HideText); lines above the count lie on the border.  A second
#   click selects a text cell to type into it.
# - Look in every design alike: header bands in a light tint of variant colour 1, lines from the
#   connector list in variant colour 1 (stencils/README.md, JD30), dark text of the connector list:
#   designs without shape lines (Kontrast) keep the grid.
# - The pieces fit: the House of Quality (complete), rows and columns, row and column blocks, single rows
#   and columns, labels, the matrix and the roof share the cell size 8 mm (US 0.32 in) when dropped.
# - Rating (strong, medium, weak: ● ○ △, weights 9, 3, 1), correlation (++ + − −−) and value are small
#   shapes dropped into the cells; their kind is shape data and context menu (JD27).

import bp_common as bp
from bp_common import BM, DARK, Part, T, ellipse, lineto, moveto, n, q

GEN = "make_house_of_quality.py"
FOLDER = "house_of_quality"

CELL = (8, 0.32)       # the cell size (mm, in)
LEFT = (40, 1.6)       # the width of the requirements column
WEIGHT = (10, 0.4)     # the width of the weight column
TOP = (28, 1.12)       # the height of the column headers
SLANT = (20, 0.8)      # the height of slanted column headers
BOTTOM = (8, 0.32)     # the height of a row under the matrix

ROWS_PROP = dict(label=T("Zeilen", "Rows", "Filas", "Righe", "Lignes"),
                 prompt=T("Anzahl der Zeilen", "Number of rows", "Número de filas", "Numero di righe", "Nombre de lignes"))
COLS_PROP = dict(label=T("Spalten", "Columns", "Columnas", "Colonne", "Colonnes"),
                 prompt=T("Anzahl der Spalten", "Number of columns", "Número de columnas", "Numero di colonne", "Nombre de colonnes"))


def kw(de, en, es, it, fr):
    return T(de, en, es, it, fr)


def num_text(base, k):
    return {l: f"{base[l]} {k}" for l in bp.LANGS}


REQ = T("Anforderung", "Requirement", "Requisito", "Requisito", "Exigence")
FEAT = T("Merkmal", "Feature", "Característica", "Caratteristica", "Caractéristique")


def text_part(name, text, box, angle=None, hide=None, align=None, size=None):
    """a text cell: box (x0, y0, x1, y1) formulas in the group's coordinates; the text in the font of the
    connector list (dark in every design); angle: the text's angle (formula)"""
    x0, y0, x1, y1 = box
    p = Part(name, text=text, line_style="Connector")
    p.cells([("PinX", f"GUARD(({x0}+{x1})*0.5)"), ("PinY", f"GUARD(({y0}+{y1})*0.5)"),
             ("Width", f"GUARD({x1}-({x0}))"), ("Height", f"GUARD({y1}-({y0}))"),
             ("LocPinX", "GUARD(Width*0.5)"), ("LocPinY", "GUARD(Height*0.5)")])
    p.cells(bp.OUTSIDE)
    p.cells([("BeginArrow", "0"), ("EndArrow", "0"), ("LeftMargin", "1 pt"), ("RightMargin", "1 pt"),
             ("TopMargin", "1 pt"), ("BottomMargin", "1 pt")])
    if angle:
        # a turned text block: as wide as the cell is high
        p.cells([("TxtAngle", angle), ("TxtPinX", "Width*0.5"), ("TxtPinY", "Height*0.5"), ("TxtWidth", "Height"),
                 ("TxtHeight", "Width"), ("TxtLocPinX", "TxtWidth*0.5"), ("TxtLocPinY", "TxtHeight*0.5")])
    if hide:
        p.cell("HideText", hide)
    if align is not None:
        p.raw(f"[Paragraph]\nRow  HorzAlign = {align}")
    if size:
        p.raw(f"[Character]\nRow  Size = {size}")
    return p


def grid(file, nameu, names, prompts, keywords, comment, rows=None, cols=None, left=False, weight=False,
         top=None, roof=False, bottom=False, size=None):
    """a grid master.  rows/cols: None (none), 1 (one, fixed) or (default, max) from shape data; left: a
    requirements column with a text per row; weight: a weight column; top: column headers None, "turned"
    (90°) or "slanted" (45°); roof: the correlation roof over the columns; bottom: rows for target values
    and importance under the matrix"""
    m = BM(file, nameu, names, prompts, keywords, comment=comment, line_style="Connector")
    for k, v in bp.LINES:
        m.cell(k, v)
    m.cells(BeginArrow="0", EndArrow="0", ObjType="4")
    nr = 0 if rows is None else (1 if rows == 1 else rows[1])
    nc = 0 if cols is None else (1 if cols == 1 else cols[1])
    if isinstance(rows, tuple):
        m.prop(name="Rows", type=2, format='"0"', value=str(rows[0]), **ROWS_PROP)
        m.u("N", f"MIN(MAX(ROUND(Prop.Rows,0),1),{rows[1]})", None, f"die Zahl der Zeilen (1 bis {rows[1]}) und der Spalten")
    elif rows == 1:
        m.u("N", "1")
    if isinstance(cols, tuple):
        m.prop(name="Columns", type=2, format='"0"', value=str(cols[0]), **COLS_PROP)
        m.u("M", f"MIN(MAX(ROUND(Prop.Columns,0),1),{cols[1]})")
    elif cols == 1:
        m.u("M", "1")
    # widths and heights of the bands (lengths, US in inches)
    m.u("WL", f"{n(LEFT[0])} mm" if left else "0 mm", f"{n(LEFT[1])} in" if left else "0 in",
        "die Breiten der Spalte der Anforderungen und der Gewichte, die Höhe der Spaltenköpfe und der Zeilen darunter")
    m.u("WW", f"{n(WEIGHT[0])} mm" if weight else "0 mm", f"{n(WEIGHT[1])} in" if weight else "0 in")
    th = SLANT if top == "slanted" else TOP
    m.u("HC", f"{n(th[0])} mm" if top else "0 mm", f"{n(th[1])} in" if top else "0 in")
    m.u("HB", f"{n(BOTTOM[0])} mm" if bottom else "0 mm", f"{n(BOTTOM[1])} in" if bottom else "0 in")
    if cols is None and left:
        m.u("WL", "Width")     # labels only: the column is the whole shape
    if rows is None and top:
        m.u("HC", "Height")    # headers only: the band is the whole shape
    # the matrix: left edge X0, cell width C, bottom YB, row height R, top YM; the roof over YM+HC
    slant_x = "User.HC" if top == "slanted" else "0 mm"
    m.u("X0", "User.WL+User.WW", None, "das Raster: linker Rand, Zellbreite, unterer Rand, Zeilenhöhe, oberer Rand, Dachhöhe")
    if cols is not None:
        # at least 2 mm: a shape made too small draws its cells beyond its box, not upside down
        m.u("C", f"MAX((Width-User.X0-{slant_x})/User.M,2 mm)", f"MAX((Width-User.X0-{slant_x})/User.M,0.08 in)")
    m.u("YB", "User.HB*2" if bottom else "0 mm")
    m.u("RH", "(Width-User.X0)*0.5" if roof else "0 mm")
    if rows is not None:
        m.u("R", "MAX((Height-User.YB-User.HC-User.RH)/User.N,2 mm)", "MAX((Height-User.YB-User.HC-User.RH)/User.N,0.08 in)")
        m.u("YM", "User.YB+User.N*User.R")
    else:
        m.u("YM", "0 mm")
    # dedupe user rows (the labels-only masters set WL / HC twice: keep the last)
    seen = {}
    for r in m._user:
        seen[r[0]] = r
    m._user = [seen[k] for k in dict.fromkeys(r[0] for r in m._user)]
    if size:
        bp.box(m, *size)

    yt = "User.YM+User.HC"           # the top of the headers, the base of the roof
    S1 = "Sheet.1!User."

    # --- Back: the tinted header bands (no line)
    back = Part("Back", line_style="Connector")
    back.cells(bp.LINES).cells([("FillForegnd", bp.TINT), ("FillBkgnd", "FillForegnd"), ("FillPattern", "1"),
                                ("BeginArrow", "0"), ("EndArrow", "0")])
    tinted = []
    if left or weight:
        tinted.append((f"0", f"{S1}YB", f"{S1}X0", f"{S1}YM"))
    if top:
        if top == "slanted":
            tinted.append(("slant",))
        else:
            tinted.append((f"{S1}X0" if cols is not None else "0", f"{S1}YM", "Width", f"{S1}YM+{S1}HC"))
        if left or weight:
            tinted.append(("0", f"{S1}YM", f"{S1}X0", f"{S1}YM+{S1}HC"))
    if bottom:
        tinted.append(("0", "0", "Width", f"{S1}YB"))
    for t in tinted:
        if t[0] == "slant":
            for k in range(1, nc + 1):
                x = f"{S1}X0+{k - 1}*{S1}C"
                back.geom(bp.poly([(x, f"{S1}YM"), (f"{x}+{S1}C", f"{S1}YM"), (f"{x}+{S1}C+{S1}HC", f"{S1}YM+{S1}HC"),
                                   (f"{x}+{S1}HC", f"{S1}YM+{S1}HC")]), noline=True, noshow=f"{k}>{S1}M")
        else:
            back.geom(bp.rect(*t), noline=True)
    if tinted:
        m.add(back)

    # --- the roof: a light triangle and its lattice
    if roof:
        rp = Part("Roof", line_style="Connector")
        rp.cells(bp.LINES).cells([("FillForegnd", bp.tint(92)), ("FillBkgnd", "FillForegnd"), ("FillPattern", "1"),
                                  ("BeginArrow", "0"), ("EndArrow", "0")])
        x0, xr, yb = f"{S1}X0", "Width", f"{S1}YM+{S1}HC"
        apex = (f"({x0}+Width)*0.5", "Height")
        rp.geom(bp.poly([(x0, yb), (xr, yb), apex]), noline=True, comment="die Fläche des Dachs")
        rows_ = [moveto(x0, yb), lineto(*apex), lineto(xr, yb), lineto(x0, yb)]
        # the line from the k-th column border up to the right meets the right edge at (M-k)/M of the
        # roof's height, the one up to the left the left edge at k/M (any height of the shape)
        ha = f"(Height-({yb}))"
        for i in range(1, nc):
            ir = f"IF({i}<{S1}M,{i},0)"
            il = f"IF({i}<{S1}M,{i},{S1}M)"
            rows_ += [moveto(f"{x0}+{ir}*{S1}C", yb), lineto(f"{x0}+({S1}M+{ir})*{S1}C*0.5", f"{yb}+({S1}M-{ir})/{S1}M*{ha}")]
            rows_ += [moveto(f"{x0}+{il}*{S1}C", yb), lineto(f"{x0}+{il}*{S1}C*0.5", f"{yb}+{il}/{S1}M*{ha}")]
        rp.geom(rows_, nofill=True, comment="die Rauten: von jeder Spaltengrenze eine Linie nach rechts und nach links oben")
        m.add(rp)

    # --- text cells
    if left:
        for k in range(1, nr + 1):
            y1 = f"{S1}YM-{k - 1}*{S1}R"
            m.add(text_part(f"R{k}", num_text(REQ, k), ("0", f"{y1}-{S1}R", f"{S1}WL", y1),
                            hide=f"{k}>{S1}N" if nr > 1 else None, align=0))
    if weight:
        for k in range(1, nr + 1):
            y1 = f"{S1}YM-{k - 1}*{S1}R"
            m.add(text_part(f"W{k}", None, (f"{S1}WL", f"{y1}-{S1}R", f"{S1}X0", y1), hide=f"{k}>{S1}N" if nr > 1 else None))
        m.add(text_part("WH", T("Gewichtung", "Weight", "Ponderación", "Peso", "Pondération"),
                        (f"{S1}WL", f"{S1}YM", f"{S1}X0", f"{S1}YM+{S1}HC"), angle="90 deg", align=0, size="7 pt"))
    if top and cols is not None:
        for k in range(1, nc + 1):
            x0 = f"{S1}X0+{k - 1}*{S1}C"
            hide = f"{k}>{S1}M" if nc > 1 else None
            if top == "slanted":
                p = text_part(f"C{k}", num_text(FEAT, k), (x0, f"{S1}YM", f"{x0}+{S1}C+{S1}HC", f"{S1}YM+{S1}HC"), hide=hide, align=0)
                # the text along the slant: a block as long as the slanted edge, turned 45°
                p.cells([("TxtAngle", "45 deg"), ("TxtPinX", "Width*0.5"), ("TxtPinY", "Height*0.5"),
                         ("TxtWidth", "Height*1.4142"), ("TxtHeight", f"{S1}C*0.7071"), ("TxtLocPinX", "TxtWidth*0.5"),
                         ("TxtLocPinY", "TxtHeight*0.5")])
            else:
                p = text_part(f"C{k}", num_text(FEAT, k), (x0, f"{S1}YM", f"{x0}+{S1}C", f"{S1}YM+{S1}HC"), angle="90 deg",
                              hide=hide, align=0)
            m.add(p)
    if bottom:
        for k in range(1, nc + 1):
            x0 = f"{S1}X0+{k - 1}*{S1}C"
            hide = f"{k}>{S1}M" if nc > 1 else None
            m.add(text_part(f"T{k}", None, (x0, f"{S1}HB", f"{x0}+{S1}C", f"{S1}HB*2"), hide=hide, size="7 pt"))
            m.add(text_part(f"I{k}", None, (x0, "0", f"{x0}+{S1}C", f"{S1}HB"), hide=hide, size="7 pt"))
        m.add(text_part("TH", T("Zielwert", "Target", "Valor objetivo", "Valore obiettivo", "Valeur cible"),
                        ("0", f"{S1}HB", f"{S1}X0", f"{S1}HB*2"), align=2, size="7 pt"))
        m.add(text_part("IH", T("Bedeutung", "Importance", "Importancia", "Importanza", "Importance"),
                        ("0", "0", f"{S1}X0", f"{S1}HB"), align=2, size="7 pt"))

    # --- Lines: the grid on top of everything (one figure per line, all in one section)
    lp = Part("Lines", line_style="Connector")
    lp.cells(bp.LINES).cells([("BeginArrow", "0"), ("EndArrow", "0")])
    L = []
    y_top = f"{S1}YM+{S1}HC"
    x_end = "Width" if top != "slanted" else f"Width-{S1}HC"

    def hline(y, xa="0", xb=x_end):
        L.extend([moveto(xa, y), lineto(xb, y)])

    def vline(x, ya="0", yb=y_top):
        L.extend([moveto(x, ya), lineto(x, yb)])
    if rows is not None:
        hline("0")
        if bottom:
            hline(f"{S1}HB")
            hline(f"{S1}YB")
        for k in range(1, nr):
            hline(f"{S1}YM-MIN({k},{S1}N)*{S1}R")
        hline(f"{S1}YM")
    if top and top != "slanted":
        hline(y_top, f"{S1}X0" if not (left or weight) else "0")
    if left or weight:
        vline("0", f"{S1}YB" if not bottom else "0")
        if left and weight:
            vline(f"{S1}WL", f"{S1}YB")
    if cols is not None:
        top_y = y_top if top != "slanted" else f"{S1}YM"
        if top != "slanted" or rows is not None:
            vline(f"{S1}X0", "0", top_y)
            for k in range(1, nc):
                vline(f"{S1}X0+MIN({k},{S1}M)*{S1}C", "0", top_y)
            vline(x_end, "0", top_y)
        if top == "slanted":
            # the slanted edges and the top line of the headers
            for k in range(0, nc + 1):
                kk = f"MIN({k},{S1}M)"
                L.extend([moveto(f"{S1}X0+{kk}*{S1}C", f"{S1}YM"), lineto(f"{S1}X0+{kk}*{S1}C+{S1}HC", f"{S1}YM+{S1}HC")])
            L.extend([moveto(f"{S1}X0+{S1}HC", f"{S1}YM+{S1}HC"), lineto("Width", f"{S1}YM+{S1}HC")])
    elif rows is not None:
        vline("Width", "0" if bottom else f"{S1}YB", f"{S1}YM")
    if rows is None and top:
        hline("0" if cols is None else f"{S1}YM", f"{S1}X0")
    lp.geom(L, nofill=True)
    m.add(lp)
    return m


def rating():
    m = BM("rating", "Rating",
           T("Bewertung", "Rating", "Valoración", "Valutazione", "Évaluation"),
           T("Stärke der Beziehung zwischen Anforderung und Merkmal: stark (9), mittel (3), schwach (1); im Kontextmenü wählen.",
             "Strength of the relation between requirement and feature: strong (9), medium (3), weak (1); choose in the context menu.",
             "Fuerza de la relación entre requisito y característica: fuerte (9), media (3), débil (1); elija en el menú contextual.",
             "Forza della relazione tra requisito e caratteristica: forte (9), media (3), debole (1); scegli nel menu contestuale.",
             "Force de la relation entre exigence et caractéristique : forte (9), moyenne (3), faible (1) ; choisissez dans le menu contextuel."),
           kw("Bewertung, Beziehung, stark, mittel, schwach, QFD", "rating, relationship, strong, medium, weak, QFD",
              "valoración, relación, fuerte, media, débil", "valutazione, relazione, forte, media, debole", "évaluation, relation, forte, moyenne, faible"),
           comment="Bewertung (SH-042): ● stark, ○ mittel, △ schwach (die übliche QFD-Schreibweise), schwarz (Dark des Designs)\n"
                   "auf den hellen Zellen; Ringe als zwei Abschnitte (Visio füllt nach der Gerade-Ungerade-Regel).")
    bp.box(m, 6, 6, 0.24, 0.24)
    m.cells(LockAspect="1", LinePattern="0", FillForegnd=DARK, FillBkgnd="FillForegnd", FillPattern="1", ObjType="4")
    m.choice("Rating", T("Bewertung", "Rating", "Valoración", "Valutazione", "Évaluation"),
             T("stark, mittel oder schwach", "strong, medium or weak", "fuerte, media o débil", "forte, media o debole", "forte, moyenne ou faible"),
             [T("Stark", "Strong", "Fuerte", "Forte", "Forte"), T("Mittel", "Medium", "Media", "Media", "Moyenne"),
              T("Schwach", "Weak", "Débil", "Debole", "Faible")])
    m.u("Weight", "IF(User.Rating=0,9,IF(User.Rating=1,3,1))", None, "das Gewicht der Bewertung (9, 3, 1)")
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.46", "Height*0.46")], noshow="User.Rating=2", comment="Kreis (stark, mittel)")
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.3", "Height*0.3")], noshow="User.Rating<>1", comment="das Loch (mittel)")
    m.geom(bp.fpoly([(0.04, 0.08), (0.96, 0.08), (0.5, 0.92)]), noshow="User.Rating<>2", comment="Dreieck (schwach)")
    m.geom(bp.fpoly([(0.22, 0.22), (0.78, 0.22), (0.5, 0.71)]), noshow="User.Rating<>2", comment="sein Loch")
    m.conn([("Width*0.5", "Height*0.5", 0, 0)])
    return m


def correlation():
    m = BM("correlation", "Correlation",
           T("Korrelation", "Correlation", "Correlación", "Correlazione", "Corrélation"),
           T("Wechselwirkung zweier Merkmale im Dach: stark positiv, positiv, negativ, stark negativ; im Kontextmenü wählen.",
             "Interaction of two features in the roof: strong positive, positive, negative, strong negative; choose in the context menu.",
             "Interacción de dos características en el tejado: muy positiva, positiva, negativa, muy negativa; elija en el menú contextual.",
             "Interazione di due caratteristiche nel tetto: molto positiva, positiva, negativa, molto negativa; scegli nel menu contestuale.",
             "Interaction de deux caractéristiques dans le toit : très positive, positive, négative, très négative ; choisissez dans le menu."),
           kw("Korrelation, Dach, positiv, negativ, Wechselwirkung, QFD", "correlation, roof, positive, negative, interaction, QFD",
              "correlación, tejado, positiva, negativa", "correlazione, tetto, positiva, negativa", "corrélation, toit, positive, négative"),
           comment="Korrelation (SH-042): ++ stark positiv, + positiv, − negativ, −− stark negativ, schwarz (Dark des Designs).")
    bp.box(m, 6, 6, 0.24, 0.24)
    m.cells(LockAspect="1", LinePattern="0", FillForegnd=DARK, FillBkgnd="FillForegnd", FillPattern="1", ObjType="4")
    m.choice("Correlation", T("Korrelation", "Correlation", "Correlación", "Correlazione", "Corrélation"),
             T("Art der Wechselwirkung", "Kind of interaction", "Tipo de interacción", "Tipo di interazione", "Type d'interaction"),
             [T("Stark positiv", "Strong positive", "Muy positiva", "Molto positiva", "Très positive"),
              T("Positiv", "Positive", "Positiva", "Positiva", "Positive"),
              T("Negativ", "Negative", "Negativa", "Negativa", "Négative"),
              T("Stark negativ", "Strong negative", "Muy negativa", "Molto negativa", "Très négative")], default=1)
    m.u("Value", "IF(User.Correlation=0,2,IF(User.Correlation=1,1,IF(User.Correlation=2,-1,-2)))", None, "der Wert (2, 1, −1, −2)")

    def plus(cx, s):
        pts = bp.arms(4, 0.12, 0.5, 0.0)
        return bp.poly([(f"Width*{n(cx - s / 2 + a * s)}", f"Height*{n(0.5 - s / 2 + b * s)}") for a, b in pts])

    def minus(cx, s):
        return bp.fpoly([(cx - s / 2, 0.44), (cx + s / 2, 0.44), (cx + s / 2, 0.56), (cx - s / 2, 0.56)])
    m.geom(plus(0.27, 0.5), noshow="User.Correlation<>0", comment="++")
    m.geom(plus(0.73, 0.5), noshow="User.Correlation<>0")
    m.geom(plus(0.5, 0.8), noshow="User.Correlation<>1", comment="+")
    m.geom(minus(0.5, 0.8), noshow="User.Correlation<>2", comment="−")
    m.geom(minus(0.27, 0.44), noshow="User.Correlation<>3", comment="−−")
    m.geom(minus(0.73, 0.44), noshow="User.Correlation<>3")
    m.conn([("Width*0.5", "Height*0.5", 0, 0)])
    return m


def value():
    m = BM("value", "Value",
           T("Wert", "Value", "Valor", "Valore", "Valeur"),
           T("Ein Zahlenfeld für eine Zelle: Gewicht, Zielwert oder Bedeutung.", "A number field for a cell: weight, target or importance.",
             "Un campo numérico para una celda: peso, objetivo o importancia.", "Un campo numerico per una cella: peso, obiettivo o importanza.",
             "Un champ numérique pour une cellule : poids, cible ou importance."),
           kw("Wert, Zahl, Feld, Gewicht, Zielwert", "value, number, field, weight, target", "valor, número, campo",
              "valore, numero, campo", "valeur, nombre, champ"),
           comment="Wert (SH-042): ein Zahlenfeld so groß wie eine Zelle, Text in der dunklen Schrift der Verbinder-Liste.",
           text=bp.same("5"), line_style="Connector")
    bp.box(m, 8, 8, 0.32, 0.32)
    for k, v in bp.LINES:
        m.cell(k, v)
    m.cells(BeginArrow="0", EndArrow="0", FillForegnd=bp.tint(92), FillBkgnd="FillForegnd", FillPattern="1", ObjType="4")
    m.geom(bp.rect("0", "0", "Width", "Height"))
    m.conn([("Width*0.5", "Height*0.5", 0, 0)])
    return m


def masters():
    ms = []
    c, cu = CELL
    ms.append(grid("complete", "House of Quality",
                   T("House of Quality", "House of Quality", "Casa de la calidad", "Casa della qualità", "Maison de la qualité"),
                   T("Das vollständige Qualitätshaus: Anforderungen mit Gewichtung, Merkmale, Beziehungsmatrix, Dach, Zielwerte und "
                     "Bedeutung; Zeilen und Spalten in den Shape-Daten.",
                     "The complete house of quality: requirements with weights, features, relationship matrix, roof, targets and "
                     "importance; rows and columns in the shape data.",
                     "La casa de la calidad completa: requisitos con ponderación, características, matriz, tejado, objetivos e "
                     "importancia; filas y columnas en los datos de la forma.",
                     "La casa della qualità completa: requisiti con pesi, caratteristiche, matrice, tetto, obiettivi e importanza; "
                     "righe e colonne nei dati della forma.",
                     "La maison de la qualité complète : exigences pondérées, caractéristiques, matrice, toit, cibles et importance ; "
                     "lignes et colonnes dans les données."),
                   kw("House of Quality, Qualitätshaus, QFD, Six Sigma, Matrix, Dach", "house of quality, QFD, Six Sigma, matrix, roof",
                      "casa de la calidad, QFD, Six Sigma, matriz", "casa della qualità, QFD, Six Sigma, matrice", "maison de la qualité, QFD, Six Sigma, matrice"),
                   "House of Quality (SH-042, Komplett): Anforderungen (Teile R1…R10) mit Gewichten (W1…W10), Merkmale\n"
                   "(C1…C10, gedreht), Beziehungsmatrix, Korrelationsdach, Zielwerte (T1…T10) und Bedeutung (I1…I10).",
                   rows=(5, 10), cols=(5, 10), left=True, weight=True, top="turned", roof=True, bottom=True,
                   size=(LEFT[0] + WEIGHT[0] + 5 * c, 2 * BOTTOM[0] + 5 * c + TOP[0] + 5 * c / 2,
                         LEFT[1] + WEIGHT[1] + 5 * cu, 2 * BOTTOM[1] + 5 * cu + TOP[1] + 5 * cu / 2)))
    ms.append(rating())
    ms.append(correlation())
    ms.append(value())
    ms.append(grid("rows_columns", "Rows and columns",
                   T("Zeilen und Spalten", "Rows and columns", "Filas y columnas", "Righe e colonne", "Lignes et colonnes"),
                   T("Raster mit beschrifteten Zeilen links und Spalten oben; Zahl in den Shape-Daten.",
                     "Grid with labelled rows on the left and columns on top; numbers in the shape data.",
                     "Cuadrícula con filas rotuladas a la izquierda y columnas arriba; número en los datos.",
                     "Griglia con righe etichettate a sinistra e colonne in alto; numero nei dati.",
                     "Grille avec lignes libellées à gauche et colonnes en haut ; nombre dans les données."),
                   kw("Raster, Zeilen, Spalten, Tabelle, QFD", "grid, rows, columns, table, QFD", "cuadrícula, filas, columnas",
                      "griglia, righe, colonne", "grille, lignes, colonnes"),
                   "Zeilen und Spalten (SH-042): Beschriftungen links (R1…R10) und oben (C1…C10) um die Matrix.",
                   rows=(5, 10), cols=(5, 10), left=True, top="turned",
                   size=(LEFT[0] + 5 * c, 5 * c + TOP[0], LEFT[1] + 5 * cu, 5 * cu + TOP[1])))
    ms.append(grid("row_block", "Row block",
                   T("Zeilenblock", "Row block", "Bloque de filas", "Blocco di righe", "Bloc de lignes"),
                   T("Mehrere Zeilen mit Beschriftung und Zellen; Zahl der Zeilen und Spalten in den Shape-Daten.",
                     "Several rows with labels and cells; numbers of rows and columns in the shape data.",
                     "Varias filas con rótulo y celdas; número en los datos.", "Più righe con etichetta e celle; numero nei dati.",
                     "Plusieurs lignes avec libellé et cellules ; nombre dans les données."),
                   kw("Zeilen, Block, Anforderungen, QFD", "rows, block, requirements, QFD", "filas, bloque, requisitos",
                      "righe, blocco, requisiti", "lignes, bloc, exigences"),
                   "Zeilenblock (SH-042): Zeilen mit Beschriftung links (R1…R10) und Zellen.",
                   rows=(3, 10), cols=(5, 10), left=True,
                   size=(LEFT[0] + 5 * c, 3 * c, LEFT[1] + 5 * cu, 3 * cu)))
    ms.append(grid("row_labels", "Row labels",
                   T("Zeilenbeschriftungen", "Row labels", "Rótulos de filas", "Etichette di riga", "Libellés de lignes"),
                   T("Eine Spalte mit Beschriftungen untereinander; Zahl in den Shape-Daten.",
                     "A column of labels one below the other; number in the shape data.",
                     "Una columna de rótulos uno debajo de otro; número en los datos.", "Una colonna di etichette una sotto l'altra; numero nei dati.",
                     "Une colonne de libellés les uns sous les autres ; nombre dans les données."),
                   kw("Beschriftungen, Zeilen, Anforderungen, QFD", "labels, rows, requirements, QFD", "rótulos, filas",
                      "etichette, righe", "libellés, lignes"),
                   "Zeilenbeschriftungen (SH-042): Beschriftungen R1…R10 untereinander.",
                   rows=(5, 10), left=True, size=(LEFT[0], 5 * c, LEFT[1], 5 * cu)))
    ms.append(grid("row", "Row",
                   T("Zeile", "Row", "Fila", "Riga", "Ligne"),
                   T("Eine Zeile mit Beschriftung und Zellen; Zahl der Zellen in den Shape-Daten.",
                     "A row with a label and cells; number of cells in the shape data.", "Una fila con rótulo y celdas.",
                     "Una riga con etichetta e celle.", "Une ligne avec libellé et cellules."),
                   kw("Zeile, Anforderung, QFD", "row, requirement, QFD", "fila, requisito", "riga, requisito", "ligne, exigence"),
                   "Zeile (SH-042): eine Zeile mit Beschriftung (R1) und Zellen.",
                   rows=1, cols=(5, 10), left=True, size=(LEFT[0] + 5 * c, c, LEFT[1] + 5 * cu, cu)))
    ms.append(grid("column", "Column",
                   T("Spalte", "Column", "Columna", "Colonna", "Colonne"),
                   T("Eine Spalte mit gedrehter Beschriftung und Zellen; Zahl der Zellen in den Shape-Daten.",
                     "A column with a turned label and cells; number of cells in the shape data.", "Una columna con rótulo girado y celdas.",
                     "Una colonna con etichetta ruotata e celle.", "Une colonne avec libellé tourné et cellules."),
                   kw("Spalte, Merkmal, QFD", "column, feature, QFD", "columna, característica", "colonna, caratteristica", "colonne, caractéristique"),
                   "Spalte (SH-042): eine Spalte mit gedrehter Beschriftung (C1) und Zellen.",
                   rows=(5, 10), cols=1, top="turned", size=(c, 5 * c + TOP[0], cu, 5 * cu + TOP[1])))
    ms.append(grid("matrix", "Matrix",
                   T("Matrix", "Matrix", "Matriz", "Matrice", "Matrice"),
                   T("Die Beziehungsmatrix: Zellen ohne Beschriftung; Zahl der Zeilen und Spalten in den Shape-Daten.",
                     "The relationship matrix: cells without labels; numbers of rows and columns in the shape data.",
                     "La matriz de relaciones: celdas sin rótulos; número en los datos.", "La matrice delle relazioni: celle senza etichette.",
                     "La matrice des relations : cellules sans libellés ; nombre dans les données."),
                   kw("Matrix, Beziehungen, Raster, QFD", "matrix, relationships, grid, QFD", "matriz, relaciones", "matrice, relazioni",
                      "matrice, relations"),
                   "Matrix (SH-042): die Zellen der Beziehungsmatrix (bis 20 x 20).",
                   rows=(5, 20), cols=(5, 20), size=(5 * c, 5 * c, 5 * cu, 5 * cu)))
    ms.append(grid("column_block", "Column block",
                   T("Spaltenblock", "Column block", "Bloque de columnas", "Blocco di colonne", "Bloc de colonnes"),
                   T("Mehrere Spalten mit gedrehter Beschriftung und Zellen; Zahl in den Shape-Daten.",
                     "Several columns with turned labels and cells; numbers in the shape data.", "Varias columnas con rótulo girado y celdas.",
                     "Più colonne con etichetta ruotata e celle.", "Plusieurs colonnes avec libellé tourné et cellules."),
                   kw("Spalten, Block, Merkmale, QFD", "columns, block, features, QFD", "columnas, bloque", "colonne, blocco", "colonnes, bloc"),
                   "Spaltenblock (SH-042): Spalten mit gedrehter Beschriftung (C1…C10) und Zellen.",
                   rows=(3, 10), cols=(5, 10), top="turned", size=(5 * c, 3 * c + TOP[0], 5 * cu, 3 * cu + TOP[1])))
    ms.append(grid("column_labels", "Column labels",
                   T("Spaltenbeschriftungen", "Column labels", "Rótulos de columnas", "Etichette di colonna", "Libellés de colonnes"),
                   T("Eine Reihe gedrehter Beschriftungen nebeneinander; Zahl in den Shape-Daten.",
                     "A row of turned labels side by side; number in the shape data.", "Una fila de rótulos girados; número en los datos.",
                     "Una fila di etichette ruotate; numero nei dati.", "Une rangée de libellés tournés ; nombre dans les données."),
                   kw("Beschriftungen, Spalten, Merkmale, QFD", "labels, columns, features, QFD", "rótulos, columnas", "etichette, colonne",
                      "libellés, colonnes"),
                   "Spaltenbeschriftungen (SH-042): gedrehte Beschriftungen C1…C10 nebeneinander.",
                   cols=(5, 10), top="turned", size=(5 * c, TOP[0], 5 * cu, TOP[1])))
    ms.append(grid("slanted_columns", "Slanted columns",
                   T("Schräge Spalten", "Slanted columns", "Columnas inclinadas", "Colonne inclinate", "Colonnes inclinées"),
                   T("Spaltenköpfe mit schräger Beschriftung (45°); Zahl in den Shape-Daten.",
                     "Column headers with slanted labels (45°); number in the shape data.", "Cabeceras con rótulos inclinados (45°).",
                     "Intestazioni con etichette inclinate (45°).", "En-têtes avec libellés inclinés (45°)."),
                   kw("schräg, Spalten, Köpfe, Beschriftung, QFD", "slanted, columns, headers, labels, QFD", "inclinadas, columnas",
                      "inclinate, colonne", "inclinées, colonnes"),
                   "Schräge Spalten (SH-042): Spaltenköpfe als Parallelogramme, die Beschriftung um 45° gedreht.",
                   cols=(5, 10), top="slanted", size=(5 * c + SLANT[0], SLANT[0], 5 * cu + SLANT[1], SLANT[1])))
    ms.append(grid("roof", "Correlation roof",
                   T("Korrelationsdach", "Correlation roof", "Tejado de correlación", "Tetto di correlazione", "Toit de corrélation"),
                   T("Das dreieckige Dach über den Spalten, eine Raute je Paar von Merkmalen; Zahl der Spalten in den Shape-Daten.",
                     "The triangular roof over the columns, a diamond per pair of features; number of columns in the shape data.",
                     "El tejado triangular sobre las columnas, un rombo por par de características.",
                     "Il tetto triangolare sopra le colonne, un rombo per coppia di caratteristiche.",
                     "Le toit triangulaire au-dessus des colonnes, un losange par paire de caractéristiques."),
                   kw("Dach, Korrelation, Dreieck, QFD, House of Quality", "roof, correlation, triangle, QFD, house of quality",
                      "tejado, correlación, triángulo", "tetto, correlazione, triangolo", "toit, corrélation, triangle"),
                   "Korrelationsdach (SH-042): das Dach über bis zu 20 Spalten; die Rauten aus Linien von jeder Spaltengrenze.",
                   cols=(5, 20), roof=True, size=(5 * c, 5 * c / 2, 5 * cu, 5 * cu / 2)))
    return ms


ORDER = ["complete", "rating", "correlation", "value", "rows_columns", "row_block", "row_labels", "row", "column", "matrix",
         "column_block", "column_labels", "slanted_columns", "roof"]

HEAD = dict(stencil="House of Quality Shapes", file=FOLDER, category="business", quick=4,
            name=T("House of Quality-Shapes", "House of Quality shapes", "Formas de casa de la calidad",
                   "Forme per la casa della qualità", "Formes de maison de la qualité"),
            comment="House of Quality-Shapes (SH-042, JD36): das Qualitätshaus der QFD aus Rastern, deren Zeilen und Spalten in den\n"
                    "Shape-Daten stehen, dazu Bewertung, Korrelation und Wert (eigene Darstellung).")


def main():
    by = {m.file: m for m in masters()}
    missing = [f for f in ORDER if f not in by] + [f for f in by if f not in ORDER]
    if missing:
        raise SystemExit(f"make_house_of_quality.py: ORDER und Master passen nicht: {missing}")
    bp.write(FOLDER, GEN, HEAD, [by[f] for f in ORDER])


if __name__ == "__main__":
    main()

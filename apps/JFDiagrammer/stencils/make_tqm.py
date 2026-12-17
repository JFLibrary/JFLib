#!/usr/bin/env python3
# make_tqm.py -- (JD36) writes the masters and stencil.txt of the TQM diagram stencil (SH-043,
# stencils/tqm).  Deterministic; run it after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_tqm.py
#
# Do not edit the .master files of tqm/ by hand.  What the stencil is (stencils/README.md,
# "Geschäftsprozess (JD36)"):
#
# - The process chart symbols of ASME (operation ○, inspection □, transport ⇨, delay D, storage ▽) in their
#   norm form (FEATURES.md F2), with the combined operation/inspection and the black variants (manufacturing,
#   move, inspection) of the work flow charts; small symbols (14 mm) with their text below in the font of the
#   connector list.  Incoming goods (▽ with an arrow) and the intermediate store (△) are own drawings next to
#   them.
# - The rest is generic: the flowchart and function shapes of TQM charts (36 x 24 mm like the flowchart, US
#   1.5 x 1 in), system circles, flow lines (1-D, lines and arrowheads from the connector list), cross-functional
#   grids and the force field (counts from shape data, like the grids of the House of Quality), own drawings in
#   the NetLab style.  Divided shapes are groups of two fields with a fugue (designs without shape lines), marks
#   in Body's line colour are the part Ink (JD27).
# - Shared masters (bp.Copy, same NameU): process and on-page reference of the flowchart, the cause and effect
#   pieces of SH-041, line and dynamic connector.

import math

import bp_common as bp
from bp_common import BM, DARK, Part, T, arcto, ellipse, lineto, moveto, n, q

GEN = "make_tqm.py"
FOLDER = "tqm"

SMALL = (14, 14, 0.56, 0.56)
FLOW = (36, 24, 1.5, 1.0)          # the flowchart shapes (3:2)
BOX24 = (24, 24, 1.0, 1.0)         # square symbols as high as the flowchart shapes
BELOW24 = (40, 1.6)                # their text block below (mm, in): wider than the 30 mm of the small symbols
END = 'THEMEVAL("ConnectorEnd",13)'  # the design's arrowhead (needs QuickStyleType 3, in bp.LINES)


def kw(de, en, es, it, fr):
    return T(de, en, es, it, fr)


def small(file, nameu, names, prompts, keywords, comment, text, rows, size=SMALL, black=False, conn=None, cats="TQM",
          ink=None, body_cells=(), below=None):
    """a small symbol with its text below: rows its form (sections); black: filled in the design's Dark;
    ink: sections of a part Ink (marks in Body's line colour, bp.INK); body_cells: cells of Body (variant colour);
    below: the width of the text block (mm, in), default 30 mm"""
    m = BM(file, nameu, names, prompts, keywords, comment=comment, text=text, line_style="Connector")
    bp.box(m, *size)
    if below:
        bp.text_below(m, *below)
    else:
        bp.text_below(m)
    m.cells(ObjType="1")
    m.u("msvShapeCategories", q(cats))
    if black:
        m.cells(QuickStyleLineMatrix="2", QuickStyleLineColor="100", LinePattern="0", FillForegnd=DARK, FillBkgnd="FillForegnd",
                FillPattern="1")
        for sec in rows:
            m.geom(sec)
    else:
        m.cells(QuickStyleLineMatrix="100", SelectMode="0")
        b = Part("Body").cells(body_cells)
        for sec in rows:
            b.geom(sec)
        m.add(b)
        if ink:
            p = Part("Ink").cells(bp.INK)
            for sec in ink:
                p.geom(sec)
            m.add(p)
    m.conn(conn or bp.conn4())
    return m


def shape(file, nameu, names, prompts, keywords, comment, text, rows, size=FLOW, cats="Flowchart", txt=(0, 0, 1, 1), conn=None,
          ink=None, user=(), obj="1"):
    """a shape with its text inside (style Normal): rows its form (sections); ink: sections of a part Ink, the
    shape is then a group of Body and Ink (SelectMode 0, the text on the group); user: (name, value[, us, comment])"""
    m = BM(file, nameu, names, prompts, keywords, comment=comment, text=text)
    bp.box(m, *size)
    bp.text_block(m, *txt)
    m.cells(ShapeSplit="1", ObjType=obj)
    m.u("msvShapeCategories", q(cats))
    for u in user:
        m.u(*u)
    if ink is None:
        for sec in rows:
            m.geom(sec)
    else:
        m.cell("SelectMode", "0")
        b = Part("Body")
        for sec in rows:
            b.geom(sec)
        p = Part("Ink").cells(bp.INK)
        for sec in ink:
            p.geom(sec)
        m.add(b).add(p)
    m.conn(conn or bp.conn4())
    return m


def divided(file, nameu, names, prompts, keywords, comment, text, second, second_text, where, frac, size=FLOW, cats="Flowchart"):
    """a box of two fields with a fugue (User.G, 1 mm) between them, each with its own text: the master's text on
    the first field (part Body), the second field is the part `second` with second_text; where: "top" (the
    second a head band, frac its share of the height), "bottom" or "right" (frac its share of the width).
    A click selects the group, a second one a field"""
    m = BM(file, nameu, names, prompts, keywords, comment=comment, text=text)
    bp.box(m, *size)
    m.cells(ShapeSplit="1", ObjType="1")
    m.u("msvShapeCategories", q(cats))
    m.u("G", "1 mm", "0.04 in", "die Fuge zwischen den Feldern")
    g = "Sheet.1!User.G*0.5"
    p = Part(second, text=second_text)
    if where == "top":
        ys = f"Height*{n(1 - frac)}"
        bp.text_block(m, 0, 0, 1, 1 - frac)
        body = bp.rect("0", "0", "Width", f"{ys}-{g}")
        field = bp.rect("0", f"{ys}+{g}", "Width", "Height")
        tb = ("Width*0.5", f"Height*{n(1 - frac / 2)}", "Width", f"Height*{n(frac)}")
    elif where == "bottom":
        ys = f"Height*{n(frac)}"
        bp.text_block(m, 0, frac, 1, 1)
        body = bp.rect("0", f"{ys}+{g}", "Width", "Height")
        field = bp.rect("0", "0", "Width", f"{ys}-{g}")
        tb = ("Width*0.5", f"Height*{n(frac / 2)}", "Width", f"Height*{n(frac)}")
    else:
        xs = f"Width*{n(1 - frac)}"
        bp.text_block(m, 0, 0, 1 - frac, 1)
        body = bp.rect("0", "0", f"{xs}-{g}", "Height")
        field = bp.rect(f"{xs}+{g}", "0", "Width", "Height")
        tb = (f"Width*{n(1 - frac / 2)}", "Height*0.5", f"Width*{n(frac)}", "Height")
    b = Part("Body")
    b.geom(body)
    p.cells([("TxtPinX", tb[0]), ("TxtPinY", tb[1]), ("TxtWidth", tb[2]), ("TxtHeight", tb[3]),
             ("TxtLocPinX", "TxtWidth*0.5"), ("TxtLocPinY", "TxtHeight*0.5")])
    p.geom(field)
    m.add(b).add(p)
    m.conn(bp.conn4())
    return m


# ------------------------------------------------------------------------------- 1-D shapes

def one_d(m, length=(40, 1.6), thick=(0, 0)):
    """a straight 1-D master from (0, t/2) to (length, t/2), t thick (the box lies on the line)"""
    L, Lu = length
    t, tu = thick
    # the ends half the thickness above 0 (at least 2.5 mm: a line needs a page that is not empty)
    y, yu = max(t / 2, 2.5), max(tu / 2, 0.1)
    m.cell("BeginX", "0 mm", "0 in").cell("BeginY", f"{n(y)} mm", f"{n(yu)} in")
    m.cell("EndX", f"{n(L)} mm", f"{n(Lu)} in").cell("EndY", f"{n(y)} mm", f"{n(yu)} in")
    m.cell("Height", f"{n(t)} mm", f"{n(tu)} in")
    return m


def upright(m, begin, end):
    """a 1-D master with an upright box like the dynamic connector (stencils/README.md "1D-Shapes"): local (0, 0)
    is the beginning, (Width, Height) the end, both may be negative; begin/end (x mm, y mm, x in, y in)"""
    m.cell("BeginX", f"{n(begin[0])} mm", f"{n(begin[2])} in").cell("BeginY", f"{n(begin[1])} mm", f"{n(begin[3])} in")
    m.cell("EndX", f"{n(end[0])} mm", f"{n(end[2])} in").cell("EndY", f"{n(end[1])} mm", f"{n(end[3])} in")
    m.cells(Width="GUARD(EndX-BeginX)", Height="GUARD(EndY-BeginY)", Angle="GUARD(0DA)", LocPinX="GUARD(Width*0.5)",
            LocPinY="GUARD(Height*0.5)")
    return m


def flow_line(m, arrow=True):
    """the cells of a flow line: line and arrowhead from the connector list (variant colour 1, 1 pt, also in
    designs without shape lines), ends glue to points or whole shapes, a 30 x 8 mm text block on the line"""
    for k, v in bp.LINES:
        m.cell(k, v)
    m.cells(BeginArrow="0", EndArrow=END if arrow else "0", ObjType="4", GlueType="2")
    m.cell("TxtWidth", "30 mm", "1.2 in").cell("TxtHeight", "8 mm", "0.32 in")
    return m


def line_text(m, x="Width*0.5", y="Height*0.5"):
    m.cells(TxtPinX=x, TxtPinY=y, TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5")
    return m


# ------------------------------------------------------------------------------- geometry (rows)

CIRCLE = [ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")]
SQUARE = bp.rect("0", "0", "Width", "Height")
TRI_DOWN = bp.fpoly([(0.5, 0), (1, 1), (0, 1)])
TRI_UP = bp.fpoly([(0, 0), (1, 0), (0.5, 1)])
ARROW = bp.fpoly([(0, 0.3), (0.55, 0.3), (0.55, 0.05), (1, 0.5), (0.55, 0.95), (0.55, 0.7), (0, 0.7)])
DELAY = [moveto("0", "0"), lineto("Width*0.5", "0"), bp.arcto("Width*0.5", "Height", "Width*0.5"), lineto("0", "Height"), lineto("0", "0")]
DIAMOND = bp.fpoly([(0.5, 0), (1, 0.5), (0.5, 1), (0, 0.5)])
HEXAGON = bp.fpoly([(0.15, 0), (0.85, 0), (1, 0.5), (0.85, 1), (0.15, 1), (0, 0.5)])
# the connection points of a triangle: the middle of the flat side, of both slanted sides and the tip
TRI_CONN = [("Width*0.5", "0", 0, 1), ("Width*0.75", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("Width*0.25", "Height*0.5", 1, 0)]


def rounded(r):
    """a rectangle with round corners of radius r (formula): quarter circles as ArcTo (bow r*(1-cos 45°))"""
    a = f"{r}*0.29289"
    return [moveto(r, "0"), lineto(f"Width-{r}", "0"), arcto("Width", r, a), lineto("Width", f"Height-{r}"),
            arcto(f"Width-{r}", "Height", a), lineto(r, "Height"), arcto("0", f"Height-{r}", a), lineto("0", r), arcto(r, "0", a)]


def inset_diamond(d):
    """a diamond with its corners d (fraction) inside the box"""
    return bp.fpoly([(0.5, d), (1 - d, 0.5), (0.5, 1 - d), (d, 0.5)])


def head_at(tip, angle, length, width, box):
    """an arrowhead (triangle, fractions of the box) with its tip at `tip`, pointing at `angle` degrees; length and
    width in mm of the box (w, h mm), so it keeps its form in a box that is not square"""
    w, h = box
    a = math.radians(angle)
    ux, uy = math.cos(a), math.sin(a)
    tx, ty = tip[0] * w, tip[1] * h
    bx, by = tx - ux * length, ty - uy * length
    px, py = -uy * width * 0.5, ux * width * 0.5
    return bp.fpoly([(tx / w, ty / h), ((bx + px) / w, (by + py) / h), ((bx - px) / w, (by - py) / h)])


def comb(x0, x1, yb, t, w, lengths):
    """a scale as one outline (fractions): a bar from x0 to x1 at yb, t thick, with a tick of width w and the
    given length above the bar per entry of `lengths`, the first at x0, the last ending at x1"""
    k = len(lengths)
    xs = [x0 + (x1 - x0 - w) * i / (k - 1) for i in range(k)]
    top = yb + t
    pts = [(x0, yb), (x1, yb)]
    for i in reversed(range(k)):
        xl, xr = xs[i], xs[i] + w
        if i < k - 1:
            pts.append((xr, top))
        pts += [(xr, top + lengths[i]), (xl, top + lengths[i])]
        if i > 0:
            pts.append((xl, top))
    return bp.fpoly(pts)


def slanted_arrow(x0, y0, length, shaft, head, head_len, angle=45.0):
    """a block arrow (fractions of a square box) from its tail at (x0, y0) at `angle` degrees: shaft and head are
    half widths"""
    a = math.radians(angle)
    c, s = math.cos(a), math.sin(a)
    loc = [(0, -shaft), (length - head_len, -shaft), (length - head_len, -head), (length, 0), (length - head_len, head),
           (length - head_len, shaft), (0, shaft)]
    return bp.fpoly([(x0 + u * c - v * s, y0 + u * s + v * c) for u, v in loc])


# ------------------------------------------------------------------------------- the ASME symbols (unchanged)

def asme():
    ms = []
    ms.append(small("operation", "Operation",
                    T("Vorgang", "Operation", "Operación", "Operazione", "Opération"),
                    T("Ein Arbeitsgang, der das Werkstück oder die Information verändert (ASME-Symbol).",
                      "A work step that changes the part or the information (ASME symbol).",
                      "Un paso de trabajo que cambia la pieza o la información (símbolo ASME).",
                      "Una fase di lavoro che cambia il pezzo o l'informazione (simbolo ASME).",
                      "Une étape de travail qui modifie la pièce ou l'information (symbole ASME)."),
                    kw("Vorgang, Arbeitsgang, Bearbeitung, Kreis, ASME, TQM", "operation, work step, processing, circle, ASME, TQM",
                       "operación, paso, círculo, ASME", "operazione, fase, cerchio, ASME", "opération, étape, cercle, ASME"),
                    "Vorgang (SH-043): der Kreis der ASME-Arbeitsablaufsymbole, Text darunter.",
                    T("Vorgang", "Operation", "Operación", "Operazione", "Opération"), [CIRCLE]))
    ms.append(small("inspection", "Inspection",
                    T("Prüfung", "Inspection", "Inspección", "Ispezione", "Contrôle"),
                    T("Eine Prüfung von Menge oder Qualität (ASME-Symbol).", "A check of quantity or quality (ASME symbol).",
                      "Una inspección de cantidad o calidad (símbolo ASME).", "Un controllo di quantità o qualità (simbolo ASME).",
                      "Un contrôle de quantité ou de qualité (symbole ASME)."),
                    kw("Prüfung, Kontrolle, Qualität, Quadrat, ASME, TQM", "inspection, check, quality, square, ASME, TQM",
                       "inspección, control, calidad, cuadrado", "ispezione, controllo, qualità, quadrato", "contrôle, inspection, qualité, carré"),
                    "Prüfung (SH-043): das Quadrat der ASME-Arbeitsablaufsymbole, Text darunter.",
                    T("Prüfung", "Inspection", "Inspección", "Ispezione", "Contrôle"), [SQUARE]))
    ms.append(small("transport", "Transport",
                    T("Transport", "Transport", "Transporte", "Trasporto", "Transport"),
                    T("Ein Transport von einem Ort zum anderen (ASME-Symbol).", "A move from one place to another (ASME symbol).",
                      "Un traslado de un lugar a otro (símbolo ASME).", "Uno spostamento da un luogo all'altro (simbolo ASME).",
                      "Un déplacement d'un lieu à un autre (symbole ASME)."),
                    kw("Transport, Verkehr, Bewegung, Pfeil, ASME, TQM", "transport, move, movement, arrow, ASME, TQM",
                       "transporte, movimiento, flecha", "trasporto, movimento, freccia", "transport, déplacement, flèche"),
                    "Transport (SH-043, in Visio „Verkehr“): der Blockpfeil der ASME-Arbeitsablaufsymbole, Text darunter.",
                    T("Transport", "Transport", "Transporte", "Trasporto", "Transport"), [ARROW], size=(18, 12, 0.72, 0.48)))
    ms.append(small("delay", "Delay",
                    T("Verzögerung", "Delay", "Demora", "Attesa", "Attente"),
                    T("Eine Wartezeit, bevor es weitergeht (ASME-Symbol).", "A wait before the work goes on (ASME symbol).",
                      "Una espera antes de continuar (símbolo ASME).", "Un'attesa prima di proseguire (simbolo ASME).",
                      "Une attente avant de continuer (symbole ASME)."),
                    kw("Verzögerung, Wartezeit, Liegezeit, D, ASME, TQM", "delay, waiting, wait time, D, ASME, TQM",
                       "demora, espera, D, ASME", "attesa, ritardo, D, ASME", "attente, retard, D, ASME"),
                    "Verzögerung (SH-043): das D der ASME-Arbeitsablaufsymbole, Text darunter.",
                    T("Verzögerung", "Delay", "Demora", "Attesa", "Attente"), [DELAY]))
    ms.append(small("storage", "Storage",
                    T("Lagerung", "Storage", "Almacenamiento", "Immagazzinamento", "Stockage"),
                    T("Ein geplantes Lager, aus dem nur gegen Beleg entnommen wird (ASME-Symbol).",
                      "A planned store from which only a document releases goods (ASME symbol).",
                      "Un almacén previsto del que solo se retira con documento (símbolo ASME).",
                      "Un magazzino previsto da cui si preleva solo con documento (simbolo ASME).",
                      "Un stockage prévu dont on ne sort que sur document (symbole ASME)."),
                    kw("Lager, Lagerung, Speicher, Dreieck, ASME, TQM", "storage, store, warehouse, triangle, ASME, TQM",
                       "almacén, almacenamiento, triángulo", "magazzino, immagazzinamento, triangolo", "stockage, magasin, triangle"),
                    "Lagerung (SH-043, in Visio „Speicher“): das Dreieck mit der Spitze nach unten der ASME-Arbeitsablaufsymbole.",
                    T("Lager", "Storage", "Almacén", "Magazzino", "Stock"), [TRI_DOWN],
                    conn=[("Width*0.5", "0", 0, 1), ("Width*0.75", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("Width*0.25", "Height*0.5", 1, 0)]))
    ms.append(small("operation_inspection", "Operation/inspection",
                    T("Vorgang mit Prüfung", "Operation/inspection", "Operación con inspección", "Operazione con ispezione", "Opération avec contrôle"),
                    T("Ein Arbeitsgang, der zugleich prüft (kombiniertes ASME-Symbol).", "An operation that checks at the same time (combined ASME symbol).",
                      "Una operación que a la vez inspecciona (símbolo ASME combinado).", "Un'operazione che allo stesso tempo controlla (simbolo ASME combinato).",
                      "Une opération qui contrôle en même temps (symbole ASME combiné)."),
                    kw("Vorgang, Prüfung, kombiniert, ASME, TQM", "operation, inspection, combined, ASME, TQM", "operación, inspección, combinado",
                       "operazione, ispezione, combinato", "opération, contrôle, combiné"),
                    "Vorgang mit Prüfung (SH-043): der Kreis im Quadrat; der Kreis ist ein Loch (Gerade-Ungerade-Regel) mit einem\n"
                    "kleineren Kreis darin, so bleiben beide Formen auch in Designs ohne Shape-Linien zu sehen.",
                    T("Vorgang/Prüfung", "Operation/inspection", "Operación/inspección", "Operazione/ispezione", "Opération/contrôle"),
                    [SQUARE, [ellipse("Width*0.5", "Height*0.5", "Width*0.42", "Height*0.42")],
                     [ellipse("Width*0.5", "Height*0.5", "Width*0.34", "Height*0.34")]]))
    ms.append(small("manufacturing", "Manufacturing",
                    T("Fertigung", "Manufacturing", "Fabricación", "Fabbricazione", "Fabrication"),
                    T("Ein wertschöpfender Fertigungsschritt, als schwarzer Kreis.", "A value-adding manufacturing step, as a black circle.",
                      "Un paso de fabricación que añade valor, como círculo negro.", "Una fase di fabbricazione a valore aggiunto, come cerchio nero.",
                      "Une étape de fabrication à valeur ajoutée, en cercle noir."),
                    kw("Fertigung, Herstellung, wertschöpfend, Kreis, schwarz, TQM", "manufacturing, production, value adding, circle, black, TQM",
                       "fabricación, producción, círculo, negro", "fabbricazione, produzione, cerchio, nero", "fabrication, production, cercle, noir"),
                    "Fertigung (SH-043): ein schwarzer Kreis (Dark des Designs), Text darunter.",
                    T("Fertigung", "Manufacturing", "Fabricación", "Fabbricazione", "Fabrication"), [CIRCLE], size=(10, 10, 0.4, 0.4), black=True))
    ms.append(small("move", "Move",
                    T("Verschieben", "Move", "Traslado", "Spostamento", "Déplacement"),
                    T("Ein Weitergeben ohne Wertschöpfung, als schwarzes Dreieck nach unten.", "Passing on without adding value, as a black triangle pointing down.",
                      "Un traslado sin valor añadido, como triángulo negro hacia abajo.", "Un passaggio senza valore aggiunto, come triangolo nero verso il basso.",
                      "Un passage sans valeur ajoutée, en triangle noir pointe en bas."),
                    kw("Verschieben, Weitergabe, Dreieck, schwarz, TQM", "move, hand over, triangle, black, TQM", "traslado, triángulo, negro",
                       "spostamento, triangolo, nero", "déplacement, triangle, noir"),
                    "Verschieben (SH-043): ein schwarzes Dreieck mit der Spitze nach unten (Dark des Designs), Text darunter.",
                    T("Verschieben", "Move", "Traslado", "Spostamento", "Déplacement"), [TRI_DOWN], size=(10, 10, 0.4, 0.4), black=True))
    return ms


# ------------------------------------------------------------------------------- more symbols with text below

def symbols():
    ms = []
    ms.append(small("incoming_goods", "Incoming goods",
                    T("Wareneingang", "Incoming goods", "Entrada de mercancías", "Merci in entrata", "Réception de marchandises"),
                    T("Waren, die von außen ins Lager kommen: das Lagerdreieck mit einem Pfeil hinein.",
                      "Goods arriving from outside into the store: the storage triangle with an arrow into it.",
                      "Mercancías que llegan de fuera al almacén: el triángulo de almacén con una flecha hacia dentro.",
                      "Merci che arrivano dall'esterno in magazzino: il triangolo del magazzino con una freccia verso l'interno.",
                      "Marchandises qui arrivent de l'extérieur au stock : le triangle de stockage avec une flèche vers l'intérieur."),
                    kw("Wareneingang, Anlieferung, Eingang, Lager, Dreieck, TQM", "incoming goods, receiving, delivery, inbound, triangle, TQM",
                       "entrada de mercancías, recepción, entrega, triángulo, TQM", "merci in entrata, ricevimento, consegna, triangolo, TQM",
                       "réception, marchandises, livraison, entrée, triangle, TQM"),
                    "Wareneingang (SH-043, in Visio „Eingehende Waren“): das Dreieck der Lagerung mit der Spitze nach unten, darin\n"
                    "ein Pfeil von der Oberkante nach unten (Teil Ink, Linienfarbe von Body, in Designs ohne Shape-Linien seine\n"
                    "Schriftfarbe).  Eigene Darstellung: ASME hat kein Zeichen für den Wareneingang.",
                    T("Wareneingang", "Incoming goods", "Entrada", "Entrata merci", "Réception"), [TRI_DOWN], conn=TRI_CONN,
                    ink=[bp.fpoly([(0.44, 1), (0.56, 1), (0.56, 0.64), (0.68, 0.64), (0.5, 0.36), (0.32, 0.64), (0.44, 0.64)])]))
    ms.append(small("storage_2", "Storage 2",
                    T("Zwischenlager", "Storage 2", "Almacén intermedio", "Deposito intermedio", "Stock intermédiaire"),
                    T("Ein Zwischenlager oder Puffer im Ablauf, als Dreieck mit der Spitze nach oben.",
                      "An intermediate store or buffer in the flow, as a triangle pointing up.",
                      "Un almacén intermedio o búfer en el flujo, como triángulo hacia arriba.",
                      "Un deposito intermedio o buffer nel flusso, come triangolo verso l'alto.",
                      "Un stock intermédiaire ou tampon dans le flux, en triangle pointe en haut."),
                    kw("Zwischenlager, Puffer, Lager, Dreieck, Speicher, TQM", "storage, intermediate store, buffer, triangle, stock, TQM",
                       "almacén intermedio, búfer, almacén, triángulo, TQM", "deposito intermedio, buffer, magazzino, triangolo, TQM",
                       "stock intermédiaire, tampon, stockage, triangle, TQM"),
                    "Zwischenlager (SH-043, in Visio „Speicher.29“): ein Dreieck mit der Spitze nach oben, Text darunter.  Eigene\n"
                    "Darstellung neben dem Lager nach ASME (Spitze unten).",
                    T("Zwischenlager", "Storage", "Almacén", "Deposito", "Stock"), [TRI_UP], conn=TRI_CONN))
    ms.append(small("inspection_black", "Inspection black",
                    T("Prüfung schwarz", "Inspection black", "Inspección negra", "Ispezione nera", "Contrôle noir"),
                    T("Eine Prüfung im Arbeitsfluss, als schwarzes Quadrat.", "An inspection in the work flow, as a black square.",
                      "Una inspección en el flujo de trabajo, como cuadrado negro.", "Un'ispezione nel flusso di lavoro, come quadrato nero.",
                      "Un contrôle dans le flux de travail, en carré noir."),
                    kw("Prüfung, Kontrolle, Quadrat, schwarz, Arbeitsfluss, TQM", "inspection, check, square, black, work flow, TQM",
                       "inspección, control, cuadrado, negro, TQM", "ispezione, controllo, quadrato, nero, TQM", "contrôle, vérification, carré, noir, TQM"),
                    "Prüfung schwarz (SH-043, in Visio „Prüfung“): ein schwarzes Quadrat (Dark des Designs) wie Fertigung und\n"
                    "Verschieben, Text darunter.",
                    T("Prüfung", "Inspection", "Inspección", "Ispezione", "Contrôle"), [SQUARE], size=(10, 10, 0.4, 0.4), black=True))
    return ms


# ------------------------------------------------------------------------------- flowchart shapes

FORM_LABEL = T("Form", "Form", "Forma", "Forma", "Forme")
FORM_PROMPT = T("Die Form des Prozesses", "The form of the process", "La forma del proceso", "La forma del processo", "La forme du processus")
FORMS = [T("Rechteck", "Rectangle", "Rectángulo", "Rettangolo", "Rectangle"),
         T("Abgerundet", "Rounded", "Redondeado", "Arrotondato", "Arrondi"),
         T("Raute", "Diamond", "Rombo", "Rombo", "Losange"),
         T("Ellipse", "Ellipse", "Elipse", "Ellisse", "Ellipse"),
         T("Sechseck", "Hexagon", "Hexágono", "Esagono", "Hexagone")]


def flowchart():
    ms = []
    ms.append(bp.Copy("flowchart", "process", "der Prozess des Standardflussdiagramms (ISO 5807)"))

    ms.append(shape("procedure", "Procedure",
                    T("Prozedur", "Procedure", "Procedimiento", "Procedura", "Procédure"),
                    T("Ein festgelegter Ablauf, der an anderer Stelle beschrieben ist (Rechteck mit Seitenstreifen).",
                      "A defined procedure described elsewhere (rectangle with side stripes).",
                      "Un procedimiento definido descrito en otro lugar (rectángulo con franjas laterales).",
                      "Una procedura definita descritta altrove (rettangolo con fasce laterali).",
                      "Une procédure définie décrite ailleurs (rectangle avec bandes latérales)."),
                    kw("Prozedur, Verfahren, Unterprozess, vordefiniert, Anweisung, Flussdiagramm",
                       "procedure, predefined process, subprocess, instruction, routine, flowchart",
                       "procedimiento, proceso predefinido, subproceso, instrucción, diagrama de flujo",
                       "procedura, processo predefinito, sottoprocesso, istruzione, diagramma di flusso",
                       "procédure, processus prédéfini, sous-processus, instruction, logigramme"),
                    "Prozedur (SH-043): ein Rechteck 36 x 24 mm mit einem Streifen an jeder Seite wie der vordefinierte Prozess nach\n"
                    "ISO 5807; Streifen und Mitte sind drei Flächen mit Fugen (1 mm), damit die Streifen auch in Designs ohne\n"
                    "Shape-Linien zu sehen sind.",
                    T("Prozedur", "Procedure", "Procedimiento", "Procedura", "Procédure"),
                    [bp.rect("0", "0", "User.S-User.G*0.5", "Height"),
                     bp.rect("User.S+User.G*0.5", "0", "Width-User.S-User.G*0.5", "Height"),
                     bp.rect("Width-User.S+User.G*0.5", "0", "Width", "Height")],
                    txt=(0.12, 0, 0.88, 1),
                    user=[("S", "Width*0.1", None, "die Breite der Seitenstreifen und die Fuge davor"), ("G", "1 mm", "0.04 in")]))

    ms.append(shape("topic", "Topic",
                    T("Thema", "Topic", "Tema", "Argomento", "Sujet"),
                    T("Ein Thema oder Arbeitsgebiet, als Rechteck mit runden Ecken.", "A topic or area of work, as a rectangle with round corners.",
                      "Un tema o área de trabajo, como rectángulo con esquinas redondeadas.",
                      "Un argomento o ambito di lavoro, come rettangolo con angoli arrotondati.",
                      "Un sujet ou domaine de travail, en rectangle aux coins arrondis."),
                    kw("Thema, Gebiet, Bereich, abgerundet, Rechteck, TQM", "topic, subject, area, rounded, rectangle, TQM",
                       "tema, área, asunto, redondeado, rectángulo", "argomento, tema, ambito, arrotondato, rettangolo",
                       "sujet, thème, domaine, arrondi, rectangle"),
                    "Thema (SH-043): ein Rechteck 36 x 24 mm mit runden Ecken (Radius ein Viertel der kürzeren Seite).  Die Rundung\n"
                    "ist hier die Form selbst (ArcTo wie die EPK-Funktion), nicht die Rundung des Designs.  Eigene Darstellung.",
                    T("Thema", "Topic", "Tema", "Argomento", "Sujet"), [rounded("User.R")], txt=(0.06, 0.04, 0.94, 0.96),
                    user=[("R", "MIN(Width,Height)*0.25", None, "der Radius der Ecken")]))

    sp = shape("selectable_process", "Selectable process",
               T("Auswählbarer Prozess", "Selectable process", "Proceso seleccionable", "Processo selezionabile", "Processus sélectionnable"),
               T("Ein Prozess, dessen Form Sie im Kontextmenü „Form“ wählen: Rechteck, abgerundet, Raute, Ellipse oder Sechseck.",
                 "A process whose form you choose in the context menu “Form”: rectangle, rounded, diamond, ellipse or hexagon.",
                 "Un proceso cuya forma elige en el menú contextual «Forma»: rectángulo, redondeado, rombo, elipse o hexágono.",
                 "Un processo di cui scegli la forma nel menu contestuale «Forma»: rettangolo, arrotondato, rombo, ellisse o esagono.",
                 "Un processus dont vous choisissez la forme dans le menu contextuel « Forme » : rectangle, arrondi, losange, ellipse ou hexagone."),
               kw("Prozess, Form, wählbar, Rechteck, Raute, Ellipse, Sechseck", "process, form, selectable, rectangle, diamond, ellipse, hexagon",
                  "proceso, forma, seleccionable, rectángulo, rombo, elipse", "processo, forma, selezionabile, rettangolo, rombo, ellisse",
                  "processus, forme, sélectionnable, rectangle, losange, ellipse"),
               "Auswählbarer Prozess (SH-043): ein Prozess 36 x 24 mm, dessen Form das Kontextmenü „Form“ (Shape-Daten, Typwahl\n"
               "wie JD27) wählt: Rechteck, abgerundet, Raute, Ellipse oder Sechseck; je Form ein Geometrieabschnitt, die übrigen\n"
               "NoShow.  Der Textblock wird bei Raute, Ellipse und Sechseck schmaler.  Eigene Darstellung.",
               T("Prozess", "Process", "Proceso", "Processo", "Processus"), [],
               user=[("R", "MIN(Width,Height)*0.25", None, "der Radius der Ecken der abgerundeten Form")])
    sp.choice("Form", FORM_LABEL, FORM_PROMPT, FORMS)
    sp.cells(TxtWidth="IF(User.Form>=2,Width*0.75,Width)", TxtHeight="IF(User.Form=2,Height*0.75,Height)")
    for k, rows in enumerate([SQUARE, rounded("User.R"), DIAMOND, CIRCLE, HEXAGON]):
        sp.geom(rows, noshow=f"User.Form<>{k}", comment=FORMS[k]["de"])
    ms.append(sp)

    ms.append(shape("decision_1", "Decision 1",
                    T("Entscheidung 1", "Decision 1", "Decisión 1", "Decisione 1", "Décision 1"),
                    T("Eine Verzweigung nach einer Frage oder Bedingung, als Raute.", "A branch after a question or condition, as a diamond.",
                      "Una bifurcación tras una pregunta o condición, como rombo.", "Una diramazione dopo una domanda o condizione, come rombo.",
                      "Un embranchement après une question ou condition, en losange."),
                    kw("Entscheidung, Raute, Verzweigung, Frage, Bedingung, Ja, Nein", "decision, diamond, branch, question, condition, yes, no",
                       "decisión, rombo, bifurcación, pregunta, condición", "decisione, rombo, diramazione, domanda, condizione",
                       "décision, losange, embranchement, question, condition"),
                    "Entscheidung 1 (SH-043): eine Raute 36 x 24 mm, die Verbindungspunkte an den Ecken.",
                    T("Entscheidung", "Decision", "Decisión", "Decisione", "Décision"), [DIAMOND], cats="Flowchart;Decision",
                    txt=(0.125, 0.125, 0.875, 0.875)))
    ms.append(small("decision_2", "Decision 2",
                    T("Entscheidung 2", "Decision 2", "Decisión 2", "Decisione 2", "Décision 2"),
                    T("Eine kleine Entscheidung im Ablauf, die Frage darunter.", "A small decision in the flow, the question below it.",
                      "Una pequeña decisión en el flujo, la pregunta debajo.", "Una piccola decisione nel flusso, la domanda sotto.",
                      "Une petite décision dans le flux, la question en dessous."),
                    kw("Entscheidung, Raute, klein, Frage, Verzweigung, TQM", "decision, diamond, small, question, branch, TQM",
                       "decisión, rombo, pequeño, pregunta, bifurcación", "decisione, rombo, piccolo, domanda, diramazione",
                       "décision, losange, petit, question, embranchement"),
                    "Entscheidung 2 (SH-043): eine kleine Raute 24 x 24 mm (so hoch wie die Flussdiagramm-Shapes), Text darunter.",
                    T("Entscheidung", "Decision", "Decisión", "Decisione", "Décision"), [DIAMOND], size=BOX24, cats="Flowchart;Decision",
                    below=BELOW24))

    box = (36.0, 24.0)
    # the exits: arrowheads inside the diamond at the bottom corner and the middles of the lower edges, pointing out
    n_left = math.degrees(math.atan2(-box[0] * 0.5, -box[1] * 0.5))
    ms.append(shape("multi_branch", "Multi-branch",
                    T("Mehrfachverzweigung", "Multi-branch", "Bifurcación múltiple", "Diramazione multipla", "Embranchement multiple"),
                    T("Eine Entscheidung mit mehr als zwei Ausgängen; zusätzliche Verbindungspunkte liegen auf den unteren Kanten.",
                      "A decision with more than two exits; extra connection points lie on the lower edges.",
                      "Una decisión con más de dos salidas; hay puntos de conexión adicionales en los bordes inferiores.",
                      "Una decisione con più di due uscite; punti di connessione aggiuntivi sui bordi inferiori.",
                      "Une décision à plus de deux sorties ; des points de connexion supplémentaires sont sur les bords inférieurs."),
                    kw("Verzweigung, mehrfach, Entscheidung, Raute, Fallunterscheidung, Ausgänge", "multi-branch, multiple, decision, diamond, case, exits",
                       "bifurcación múltiple, decisión, rombo, casos, salidas", "diramazione multipla, decisione, rombo, casi, uscite",
                       "embranchement multiple, décision, losange, cas, sorties"),
                    "Mehrfachverzweigung (SH-043): eine Raute 36 x 24 mm mit drei kleinen Pfeilspitzen innen an der unteren Ecke und\n"
                    "den Mitten der unteren Kanten (Teil Ink); dort liegen zusätzliche Verbindungspunkte (Ecken, dann die Mitten der\n"
                    "unteren Kanten).  Eigene Darstellung.",
                    T("Verzweigung", "Branch", "Bifurcación", "Diramazione", "Embranchement"), [DIAMOND], cats="Flowchart;Decision",
                    txt=(0.14, 0.4, 0.86, 0.84),
                    ink=[head_at((0.5, 0.09), -90.0, 3.2, 2.4, box),
                         head_at((0.25 + 1.5 * 0.5547 / box[0], 0.25 + 1.5 * 0.8321 / box[1]), n_left, 3.2, 2.4, box),
                         head_at((0.75 - 1.5 * 0.5547 / box[0], 0.25 + 1.5 * 0.8321 / box[1]), 180.0 - n_left, 3.2, 2.4, box)],
                    conn=bp.conn4() + [("Width*0.25", "Height*0.25", 0, 1), ("Width*0.75", "Height*0.25", 0, 1)]))

    ms.append(small("external_process", "External process",
                    T("Externer Prozess", "External process", "Proceso externo", "Processo esterno", "Processus externe"),
                    T("Ein Prozess, den eine andere Organisation ausführt.", "A process carried out by another organization.",
                      "Un proceso que realiza otra organización.", "Un processo svolto da un'altra organizzazione.",
                      "Un processus réalisé par une autre organisation."),
                    kw("extern, Prozess, Fremdleistung, Raute, Quadrat, TQM", "external, process, outsourced, diamond, square, TQM",
                       "externo, proceso, subcontratado, rombo, cuadrado", "esterno, processo, esternalizzato, rombo, quadrato",
                       "externe, processus, sous-traité, losange, carré"),
                    "Externer Prozess (SH-043): eine Raute im Quadrat 24 x 24 mm, Text darunter; die Raute ist ein Loch\n"
                    "(Gerade-Ungerade-Regel) mit einer kleineren Raute darin wie beim Vorgang mit Prüfung, so bleiben beide Formen\n"
                    "auch in Designs ohne Shape-Linien zu sehen.  Eigene Darstellung.",
                    T("Externer Prozess", "External process", "Proceso externo", "Processo esterno", "Processus externe"),
                    [SQUARE, inset_diamond(0.04), inset_diamond(0.1)], size=BOX24, below=BELOW24))
    g = "0.7 mm"
    ms.append(small("external_organization", "External organization",
                    T("Externe Organisation", "External organization", "Organización externa", "Organizzazione esterna", "Organisation externe"),
                    T("Eine Organisation außerhalb des betrachteten Bereichs, etwa Lieferant oder Kunde.",
                      "An organization outside the area in view, such as a supplier or customer.",
                      "Una organización fuera del ámbito considerado, como un proveedor o cliente.",
                      "Un'organizzazione fuori dall'ambito considerato, ad esempio fornitore o cliente.",
                      "Une organisation hors du périmètre étudié, par exemple fournisseur ou client."),
                    kw("extern, Organisation, Lieferant, Kunde, Quadrat, Diagonalen", "external, organization, supplier, customer, square, diagonals",
                       "externa, organización, proveedor, cliente, cuadrado", "esterna, organizzazione, fornitore, cliente, quadrato",
                       "externe, organisation, fournisseur, client, carré"),
                    "Externe Organisation (SH-043): ein Quadrat 24 x 24 mm mit beiden Diagonalen, Text darunter; die Diagonalen\n"
                    "sind Fugen (1 mm) zwischen vier Dreiecken, damit sie auch in Designs ohne Shape-Linien zu sehen sind.\n"
                    "Eigene Darstellung.",
                    T("Extern", "External", "Externa", "Esterna", "Externe"),
                    [bp.poly([(g, "0"), (f"Width-{g}", "0"), ("Width*0.5", f"Height*0.5-{g}")]),
                     bp.poly([("Width", g), ("Width", f"Height-{g}"), (f"Width*0.5+{g}", "Height*0.5")]),
                     bp.poly([(f"Width-{g}", "Height"), (g, "Height"), ("Width*0.5", f"Height*0.5+{g}")]),
                     bp.poly([("0", f"Height-{g}"), ("0", g), (f"Width*0.5-{g}", "Height*0.5")])], size=BOX24, below=BELOW24))

    ms.append(shape("external_control", "External control",
                    T("Externe Steuerung", "External control", "Control externo", "Controllo esterno", "Contrôle externe"),
                    T("Ein Einfluss von außen auf den Ablauf, etwa eine Vorgabe oder Norm, als Kasten mit Pfeil von oben.",
                      "An outside influence on the flow, such as a rule or standard, as a box with an arrow from above.",
                      "Una influencia externa sobre el flujo, como una norma, como cuadro con una flecha desde arriba.",
                      "Un'influenza esterna sul flusso, ad esempio una regola o norma, come riquadro con freccia dall'alto.",
                      "Une influence extérieure sur le flux, par exemple une règle ou une norme, en cadre avec une flèche venant d'en haut."),
                    kw("extern, Steuerung, Einfluss, Vorgabe, Norm, Pfeil", "external, control, influence, rule, standard, arrow",
                       "externo, control, influencia, norma, flecha", "esterno, controllo, influenza, norma, freccia",
                       "externe, contrôle, influence, norme, flèche"),
                    "Externe Steuerung (SH-043, in Visio „Externes Steuerelement“): ein Kasten 36 x 24 mm mit einem Pfeil von der\n"
                    "Oberkante nach unten (Teil Ink), der Text darunter.  Eigene Darstellung.",
                    T("Steuerung", "Control", "Control", "Controllo", "Contrôle"), [SQUARE], cats="Flowchart",
                    txt=(0.04, 0, 0.96, 0.5),
                    ink=[bp.fpoly([(0.47, 1), (0.53, 1), (0.53, 0.74), (0.6, 0.74), (0.5, 0.52), (0.4, 0.74), (0.47, 0.74)])]))

    ms.append(small("improvement", "Improvement",
                    T("Verbesserung", "Improvement", "Mejora", "Miglioramento", "Amélioration"),
                    T("Eine Verbesserung oder ein Trend nach oben, als schräger Blockpfeil.", "An improvement or upward trend, as a slanted block arrow.",
                      "Una mejora o tendencia al alza, como flecha de bloque inclinada.",
                      "Un miglioramento o una tendenza al rialzo, come freccia a blocco inclinata.",
                      "Une amélioration ou tendance à la hausse, en flèche pleine inclinée."),
                    kw("Verbesserung, Trend, Steigerung, Pfeil, Kaizen, TQM", "improvement, trend, increase, arrow, kaizen, TQM",
                       "mejora, tendencia, aumento, flecha, kaizen", "miglioramento, tendenza, aumento, freccia, kaizen",
                       "amélioration, tendance, hausse, flèche, kaizen"),
                    "Verbesserung (SH-043): ein Blockpfeil schräg nach rechts oben (45°) in Petrol (Variantenfarbe 2), Text darunter;\n"
                    "Verbindungspunkte am Schaftende und an der Spitze.  Eigene Darstellung.",
                    T("Verbesserung", "Improvement", "Mejora", "Miglioramento", "Amélioration"),
                    [slanted_arrow(0.08, 0.08, 0.84 * math.sqrt(2), 0.11, 0.25, 0.42)], size=(20, 20, 0.8, 0.8),
                    body_cells=[("QuickStyleFillColor", "101"), ("QuickStyleLineColor", "101")],
                    conn=[("Width*0.08", "Height*0.08", 1, 1), ("Width*0.92", "Height*0.92", -1, -1)]))

    ms.append(shape("tqm_connector", "TQM connector",
                    T("TQM-Verbinder", "TQM connector", "Conector TQM", "Connettore TQM", "Connecteur TQM"),
                    T("Eine Sprungstelle: zwei Kreise mit derselben Marke verbinden zwei Stellen des Diagramms.",
                      "A jump point: two circles with the same label join two places of the diagram.",
                      "Un punto de salto: dos círculos con la misma marca unen dos lugares del diagrama.",
                      "Un punto di salto: due cerchi con la stessa etichetta collegano due punti del diagramma.",
                      "Un point de renvoi : deux cercles avec le même repère relient deux endroits du diagramme."),
                    kw("Verbinder, Sprungstelle, Konnektor, Kreis, Marke, Verweis", "connector, jump, off-page, circle, label, reference",
                       "conector, salto, círculo, marca, referencia", "connettore, salto, cerchio, etichetta, riferimento",
                       "connecteur, renvoi, cercle, repère, référence"),
                    "TQM-Verbinder (SH-043, in Visio „Verbinder“): ein kleiner Kreis 10 mm mit der Sprungmarke darin.",
                    bp.same("A"), [CIRCLE], size=(10, 10, 0.4, 0.4)))

    ms.append(small("related_topics", "Related topics",
                    T("Verbundene Themen", "Related topics", "Temas relacionados", "Argomenti correlati", "Sujets liés"),
                    T("Ein Querbezug zu verwandten Themen, als dickes Kreuz.", "A cross-reference to related topics, as a thick cross.",
                      "Una referencia cruzada a temas relacionados, como una cruz gruesa.",
                      "Un riferimento ad argomenti correlati, come una croce spessa.",
                      "Un renvoi vers des sujets liés, en croix épaisse."),
                    kw("Querbezug, Themen, verbunden, Kreuz, Plus, Verweis", "cross-reference, topics, related, cross, plus, link",
                       "referencia, temas, relacionados, cruz, más", "riferimento, argomenti, correlati, croce, più",
                       "renvoi, sujets, liés, croix, plus"),
                    "Verbundene Themen (SH-043): ein dickes Kreuz (Plus) als eine Fläche, Text darunter.  Eigene Darstellung.",
                    T("Verbunden", "Related", "Relacionado", "Correlato", "Lié"), [bp.fpoly(bp.arms(4, 0.17, 0.5, 0.0))]))
    return ms


# ------------------------------------------------------------------------------- functions and measures

def functions():
    ms = []
    ms.append(divided("organization_function", "Organization function",
                      T("Organisationsfunktion", "Organization function", "Función de organización", "Funzione organizzativa", "Fonction d'organisation"),
                      T("Eine Funktion mit der zuständigen Organisationseinheit in der Kopfleiste; ein zweiter Klick wählt die Kopfleiste.",
                        "A function with the responsible unit in the head band; a second click selects the head band.",
                        "Una función con la unidad responsable en la cabecera; un segundo clic selecciona la cabecera.",
                        "Una funzione con l'unità responsabile nell'intestazione; un secondo clic seleziona l'intestazione.",
                        "Une fonction avec l'unité responsable dans l'en-tête ; un second clic sélectionne l'en-tête."),
                      kw("Funktion, Organisation, Abteilung, Kopfleiste, Zuständigkeit, TQM", "function, organization, department, head band, responsibility, TQM",
                         "función, organización, departamento, cabecera, responsabilidad", "funzione, organizzazione, reparto, intestazione, responsabilità",
                         "fonction, organisation, service, en-tête, responsabilité"),
                      "Organisationsfunktion (SH-043): ein Rechteck 36 x 24 mm mit Kopfleiste (30 % der Höhe); Kopf und Funktion\n"
                      "sind zwei Flächen mit einer Fuge (1 mm), jede mit eigenem Text.  Ein Klick wählt die Gruppe, ein zweiter die\n"
                      "Kopfleiste.  Eigene Darstellung.",
                      T("Funktion", "Function", "Función", "Funzione", "Fonction"),
                      "Head", T("Organisation", "Organization", "Organización", "Organizzazione", "Organisation"), "top", 0.3))
    ms.append(divided("two_part_function", "Two-part function",
                      T("Zweiteilige Funktion", "Two-part function", "Función de dos partes", "Funzione in due parti", "Fonction en deux parties"),
                      T("Eine Funktion mit einem zweiten Feld rechts, etwa für die zuständige Rolle; ein zweiter Klick wählt das Feld.",
                        "A function with a second field on the right, for instance for the responsible role; a second click selects the field.",
                        "Una función con un segundo campo a la derecha, por ejemplo para el rol responsable; un segundo clic selecciona el campo.",
                        "Una funzione con un secondo campo a destra, ad esempio per il ruolo responsabile; un secondo clic seleziona il campo.",
                        "Une fonction avec un second champ à droite, par exemple pour le rôle responsable ; un second clic sélectionne le champ."),
                      kw("Funktion, zweiteilig, Feld, Rolle, Zuständigkeit, TQM", "function, two-part, field, role, owner, TQM",
                         "función, dos partes, campo, rol, responsable", "funzione, due parti, campo, ruolo, responsabile",
                         "fonction, deux parties, champ, rôle, responsable"),
                      "Zweiteilige Funktion (SH-043): ein Rechteck 36 x 24 mm aus zwei Feldern nebeneinander mit einer Fuge (1 mm),\n"
                      "jedes mit eigenem Text (links die Funktion, rechts die zuständige Rolle).  Eigene Darstellung.",
                      T("Funktion", "Function", "Función", "Funzione", "Fonction"),
                      "Role", T("Rolle", "Role", "Rol", "Ruolo", "Rôle"), "right", 0.5))
    ms.append(shape("inspection_measurement", "Inspection/measurement",
                    T("Prüfung/Messung", "Inspection/measurement", "Inspección/medición", "Ispezione/misurazione", "Contrôle/mesure"),
                    T("Eine Prüfung oder Messung im Ablauf, als Quadrat mit dem Text darin.",
                      "An inspection or measurement in the flow, as a square with the text inside.",
                      "Una inspección o medición en el flujo, como cuadrado con el texto dentro.",
                      "Un'ispezione o misurazione nel flusso, come quadrato con il testo all'interno.",
                      "Un contrôle ou une mesure dans le flux, en carré avec le texte à l'intérieur."),
                    kw("Prüfung, Messung, Kontrolle, Quadrat, Qualität, TQM", "inspection, measurement, check, square, quality, TQM",
                       "inspección, medición, control, cuadrado, calidad", "ispezione, misurazione, controllo, quadrato, qualità",
                       "contrôle, mesure, vérification, carré, qualité"),
                    "Prüfung/Messung (SH-043): ein Quadrat 24 x 24 mm (so hoch wie die Flussdiagramm-Shapes) mit dem Text darin.",
                    T("Prüfen", "Inspect", "Inspeccionar", "Ispezionare", "Contrôler"), [SQUARE], size=BOX24))
    ms.append(shape("metric", "Metric",
                    T("Kennzahl", "Metric", "Indicador", "Indicatore", "Indicateur"),
                    T("Eine Kennzahl oder Messgröße, als Kasten mit Skala.", "A metric or measured quantity, as a box with a scale.",
                      "Un indicador o magnitud medida, como cuadro con escala.", "Un indicatore o grandezza misurata, come riquadro con scala.",
                      "Un indicateur ou une grandeur mesurée, en cadre avec échelle."),
                    kw("Kennzahl, Messgröße, Metrik, Skala, KPI, Messung", "metric, measure, KPI, scale, indicator, measurement",
                       "indicador, métrica, KPI, escala, medición", "indicatore, metrica, KPI, scala, misurazione",
                       "indicateur, métrique, KPI, échelle, mesure"),
                    "Kennzahl (SH-043, in Visio „Metrisch“): ein Kasten 36 x 24 mm mit einer Skala aus neun Teilstrichen an der\n"
                    "Unterkante (Teil Ink, ein Umriss), der Text darüber.  Eigene Darstellung.",
                    T("Kennzahl", "Metric", "Indicador", "Indicatore", "Indicateur"), [SQUARE], txt=(0.04, 0.36, 0.96, 1),
                    ink=[comb(0.1, 0.9, 0.1, 0.025, 0.014, [0.17 if i % 2 == 0 else 0.09 for i in range(9)])]))
    ms.append(divided("two_part_measure", "Two-part measure",
                      T("Zweiteiliges Maß", "Two-part measure", "Medida de dos partes", "Misura in due parti", "Mesure en deux parties"),
                      T("Eine Messgröße mit ihrem Wert im unteren Feld; ein zweiter Klick wählt das Feld.",
                        "A measure with its value in the lower field; a second click selects the field.",
                        "Una medida con su valor en el campo inferior; un segundo clic selecciona el campo.",
                        "Una misura con il suo valore nel campo inferiore; un secondo clic seleziona il campo.",
                        "Une mesure avec sa valeur dans le champ inférieur ; un second clic sélectionne le champ."),
                      kw("Maß, Messgröße, Wert, zweiteilig, Kennzahl, TQM", "measure, quantity, value, two-part, metric, TQM",
                         "medida, magnitud, valor, dos partes, indicador", "misura, grandezza, valore, due parti, indicatore",
                         "mesure, grandeur, valeur, deux parties, indicateur"),
                      "Zweiteiliges Maß (SH-043, in Visio „2-teiliges Maß“): ein Kasten 36 x 24 mm aus zwei Feldern übereinander mit\n"
                      "einer Fuge (1 mm), oben die Messgröße, unten ihr Wert, jedes mit eigenem Text.  Eigene Darstellung.",
                      T("Messgröße", "Measure", "Medida", "Misura", "Mesure"),
                      "Value", T("Wert", "Value", "Valor", "Valore", "Valeur"), "bottom", 0.5))
    return ms


# ------------------------------------------------------------------------------- system circles

def system():
    ms = []
    ms.append(small("system_data", "System data",
                    T("Systemdaten", "System data", "Datos del sistema", "Dati di sistema", "Données système"),
                    T("Daten, die ein System liefert oder speichert, als Kreis mit zwei Balken.",
                      "Data that a system supplies or stores, as a circle with two bars.",
                      "Datos que un sistema suministra o guarda, como círculo con dos barras.",
                      "Dati che un sistema fornisce o memorizza, come cerchio con due barre.",
                      "Données qu'un système fournit ou enregistre, en cercle avec deux barres."),
                    kw("System, Daten, EDV, Kreis, Datenbestand, TQM", "system, data, IT, circle, records, TQM",
                       "sistema, datos, informática, círculo, TQM", "sistema, dati, informatica, cerchio, TQM",
                       "système, données, informatique, cercle, TQM"),
                    "Systemdaten (SH-043): ein Kreis 14 mm mit zwei waagrechten Balken (Teil Ink), Text darunter.  Eigene Darstellung.",
                    T("Systemdaten", "System data", "Datos", "Dati", "Données"), [CIRCLE],
                    ink=[bp.fpoly([(0.26, 0.56), (0.74, 0.56), (0.74, 0.66), (0.26, 0.66)]),
                         bp.fpoly([(0.26, 0.34), (0.74, 0.34), (0.74, 0.44), (0.26, 0.44)])]))
    ms.append(small("system_interrupt", "System interrupt",
                    T("Systemunterbrechung", "System interrupt", "Interrupción del sistema", "Interruzione di sistema", "Interruption système"),
                    T("Eine Unterbrechung oder ein Ereignis, das ein System auslöst, als Kreis mit Blitz.",
                      "An interrupt or event raised by a system, as a circle with a lightning bolt.",
                      "Una interrupción o evento que provoca un sistema, como círculo con un rayo.",
                      "Un'interruzione o un evento generato da un sistema, come cerchio con un fulmine.",
                      "Une interruption ou un événement déclenché par un système, en cercle avec un éclair."),
                    kw("System, Unterbrechung, Störung, Ereignis, Blitz, Kreis", "system, interrupt, fault, event, lightning, circle",
                       "sistema, interrupción, fallo, evento, rayo", "sistema, interruzione, guasto, evento, fulmine",
                       "système, interruption, panne, événement, éclair"),
                    "Systemunterbrechung (SH-043): ein Kreis 14 mm mit einem Blitz (Teil Ink), Text darunter.  Eigene Darstellung.",
                    T("Unterbrechung", "Interrupt", "Interrupción", "Interruzione", "Interruption"), [CIRCLE],
                    ink=[bp.fpoly([(0.56, 0.88), (0.32, 0.5), (0.48, 0.5), (0.4, 0.12), (0.7, 0.56), (0.54, 0.56), (0.7, 0.88)])]))
    ms.append(small("system_function", "System function",
                    T("Systemfunktion", "System function", "Función del sistema", "Funzione di sistema", "Fonction système"),
                    T("Eine Funktion, die ein System selbsttätig ausführt, als Kreis mit Quadrat.",
                      "A function that a system carries out by itself, as a circle with a square.",
                      "Una función que un sistema ejecuta por sí mismo, como círculo con un cuadrado.",
                      "Una funzione che un sistema svolge da sé, come cerchio con un quadrato.",
                      "Une fonction qu'un système exécute de lui-même, en cercle avec un carré."),
                    kw("System, Funktion, automatisch, Kreis, Quadrat, TQM", "system, function, automatic, circle, square, TQM",
                       "sistema, función, automático, círculo, cuadrado", "sistema, funzione, automatico, cerchio, quadrato",
                       "système, fonction, automatique, cercle, carré"),
                    "Systemfunktion (SH-043): ein Kreis 14 mm mit einem kleinen Quadrat (Teil Ink), Text darunter.  Eigene Darstellung.",
                    T("Systemfunktion", "System function", "Función", "Funzione", "Fonction"), [CIRCLE],
                    ink=[bp.fpoly([(0.33, 0.33), (0.67, 0.33), (0.67, 0.67), (0.33, 0.67)])]))
    return ms


# ------------------------------------------------------------------------------- lines (1-D)

def lines():
    ms = []
    m = BM("workflow_1", "Workflow 1",
           T("Arbeitsfluss 1", "Workflow 1", "Flujo de trabajo 1", "Flusso di lavoro 1", "Flux de travail 1"),
           T("Eine Linie des Arbeitsflusses mit Pfeil und einer Marke in der Mitte; die Enden ziehen.",
             "A work flow line with an arrow and a mark in the middle; drag the ends.",
             "Una línea de flujo de trabajo con flecha y una marca en el centro; arrastre los extremos.",
             "Una linea del flusso di lavoro con freccia e un segno al centro; trascina le estremità.",
             "Une ligne de flux de travail avec flèche et une marque au milieu ; faites glisser les extrémités."),
           kw("Arbeitsfluss, Linie, Pfeil, Fluss, Marke, Verbindung", "workflow, line, arrow, flow, mark, link",
              "flujo de trabajo, línea, flecha, flujo, marca", "flusso di lavoro, linea, freccia, flusso, segno",
              "flux de travail, ligne, flèche, flux, marque"),
           comment="Arbeitsfluss 1 (SH-043): eine gerade Linie mit der Pfeilspitze des Designs (Verbinder-Liste, Variantenfarbe 1,\n"
                   "auch in Designs ohne Shape-Linien) und einem gefüllten Kreis in der Mitte in Linienfarbe.  Der Kasten ist 4 mm\n"
                   "dick und liegt auf der Linie; die Linie ist der letzte Pfad (die Spitze sitzt am Ende des letzten Pfads).",
           style="Connector")
    one_d(m, (40, 1.6), (4, 0.16))
    flow_line(m)
    m.cells(FillForegnd="LineColor", FillBkgnd="FillForegnd", FillPattern="1")
    line_text(m, y="Height*0.5+4 mm")
    m.geom([ellipse("Width*0.5", "Height*0.5", "Height*0.32", "Height*0.32")], comment="die Marke")
    m.geom([moveto("0", "Height*0.5"), lineto("Width", "Height*0.5")], nofill=True)
    ms.append(m)

    m = BM("workflow_2", "Workflow 2",
           T("Arbeitsfluss 2", "Workflow 2", "Flujo de trabajo 2", "Flusso di lavoro 2", "Flux de travail 2"),
           T("Eine gestrichelte Linie des Arbeitsflusses mit Pfeil, etwa für Informationen; die Enden ziehen.",
             "A dashed work flow line with an arrow, for instance for information; drag the ends.",
             "Una línea discontinua de flujo de trabajo con flecha, por ejemplo para información; arrastre los extremos.",
             "Una linea tratteggiata del flusso di lavoro con freccia, ad esempio per informazioni; trascina le estremità.",
             "Une ligne pointillée de flux de travail avec flèche, par exemple pour l'information ; faites glisser les extrémités."),
           kw("Arbeitsfluss, gestrichelt, Linie, Pfeil, Information, Fluss", "workflow, dashed, line, arrow, information, flow",
              "flujo de trabajo, discontinua, línea, flecha, información", "flusso di lavoro, tratteggiata, linea, freccia, informazione",
              "flux de travail, pointillés, ligne, flèche, information"),
           comment="Arbeitsfluss 2 (SH-043): eine gestrichelte Linie (LinePattern 2, das Muster ist der Sinn des Shapes) mit der\n"
                   "Pfeilspitze des Designs aus der Verbinder-Liste.",
           style="Connector")
    one_d(m)
    flow_line(m)
    m.cell("LinePattern", "2")
    line_text(m)
    m.geom([moveto("0", "Height*0.5"), lineto("Width", "Height*0.5")], nofill=True)
    ms.append(m)

    m = BM("feedback", "Feedback",
           T("Rückkopplung", "Feedback", "Retroalimentación", "Retroazione", "Rétroaction"),
           T("Eine Rückführung von einem späteren zu einem früheren Schritt; die Enden ziehen, der gelbe Punkt bestimmt die Tiefe.",
             "A return from a later to an earlier step; drag the ends, the yellow handle sets the depth.",
             "Un retorno de un paso posterior a uno anterior; arrastre los extremos, el punto amarillo fija la profundidad.",
             "Un ritorno da una fase successiva a una precedente; trascina le estremità, il punto giallo regola la profondità.",
             "Un retour d'une étape ultérieure vers une étape antérieure ; faites glisser les extrémités, la poignée jaune règle la profondeur."),
           kw("Rückkopplung, Rückführung, Schleife, Korrektur, Regelkreis, Pfeil", "feedback, return, loop, correction, control loop, arrow",
              "retroalimentación, retorno, bucle, corrección, flecha", "retroazione, ritorno, ciclo, correzione, freccia",
              "rétroaction, retour, boucle, correction, flèche"),
           comment="Rückkopplung (SH-043): ein 1D-Shape mit aufrechtem Kasten (wie der dynamische Verbinder: lokal (0, 0) ist der\n"
                   "Anfang, (Width, Height) das Ende): die Linie geht vom Anfang nach unten, waagrecht zurück und hinauf zum Ende,\n"
                   "Pfeilspitze des Designs am Ende.  Die Tiefe unter dem tieferen Ende setzt der Steuerpunkt (mindestens 2 mm).\n"
                   "Linie aus der Verbinder-Liste.  Eigene Darstellung.",
           style="Connector")
    upright(m, (40, 12, 1.6, 0.5), (0, 12, 0, 0.5))
    flow_line(m)
    m.u("Y", "MIN(Controls.Depth.Y,MIN(0,Height)-2 mm)", "MIN(Controls.Depth.Y,MIN(0,Height)-0.08 in)", "die Höhe der waagrechten Rückführung")
    line_text(m, y="User.Y")
    m.geom([moveto("0", "0"), lineto("0", "User.Y"), lineto("Width", "User.Y"), lineto("Width", "Height")], nofill=True)
    m.controls([dict(name="Depth", x="Width*0.5", y=("-8 mm", "-0.32 in"), xcon=1, ycon=2,
                     tip=T("Tiefe ändern", "Change the depth", "Cambiar la profundidad", "Cambia la profondità", "Modifier la profondeur"))])
    ms.append(m)

    for name, nameu, names, prompts, keys, text, cmt in (
            ("result_yes", "Yes result", T("Ja-Ergebnis", "Yes result", "Resultado sí", "Risultato sì", "Résultat oui"),
             T("Ein kurzer Pfeil für den Ja-Ausgang einer Entscheidung, mit der Beschriftung „Ja“; die Enden ziehen.",
               "A short arrow for the yes exit of a decision, labelled “Yes”; drag the ends.",
               "Una flecha corta para la salida sí de una decisión, rotulada «Sí»; arrastre los extremos.",
               "Una freccia corta per l'uscita sì di una decisione, con la scritta «Sì»; trascina le estremità.",
               "Une flèche courte pour la sortie oui d'une décision, marquée « Oui » ; faites glisser les extrémités."),
             kw("Ja, Ergebnis, Ausgang, Entscheidung, Pfeil, Verzweigung", "yes, result, exit, decision, arrow, branch",
                "sí, resultado, salida, decisión, flecha", "sì, risultato, uscita, decisione, freccia", "oui, résultat, sortie, décision, flèche"),
             T("Ja", "Yes", "Sí", "Sì", "Oui"), "Ja-Ergebnis (SH-043, in Visio „Ergebnis“)"),
            ("result_no", "No result", T("Nein-Ergebnis", "No result", "Resultado no", "Risultato no", "Résultat non"),
             T("Ein kurzer Pfeil für den Nein-Ausgang einer Entscheidung, mit der Beschriftung „Nein“; die Enden ziehen.",
               "A short arrow for the no exit of a decision, labelled “No”; drag the ends.",
               "Una flecha corta para la salida no de una decisión, rotulada «No»; arrastre los extremos.",
               "Una freccia corta per l'uscita no di una decisione, con la scritta «No»; trascina le estremità.",
               "Une flèche courte pour la sortie non d'une décision, marquée « Non » ; faites glisser les extrémités."),
             kw("Nein, Ergebnis, Ausgang, Entscheidung, Pfeil, Verzweigung", "no, result, exit, decision, arrow, branch",
                "no, resultado, salida, decisión, flecha", "no, risultato, uscita, decisione, freccia", "non, résultat, sortie, décision, flèche"),
             T("Nein", "No", "No", "No", "Non"), "Nein-Ergebnis (SH-043)")):
        m = BM(name, nameu, names, prompts, keys,
               comment=cmt + ": ein kurzer Pfeil 20 mm (Linie und Spitze aus der Verbinder-Liste) mit der Beschriftung\n"
                             "über der Linie (Text des Masters in fünf Sprachen).",
               text=text, style="Connector")
        one_d(m, (20, 0.8))
        flow_line(m)
        m.cell("TxtWidth", "16 mm", "0.64 in").cell("TxtHeight", "6 mm", "0.24 in")
        line_text(m, y="Height*0.5+3.5 mm")
        m.geom([moveto("0", "Height*0.5"), lineto("Width", "Height*0.5")], nofill=True)
        ms.append(m)

    m = BM("branch_return", "Branch with return",
           T("Zweig mit Rückkehr", "Branch with return", "Rama con retorno", "Ramo con ritorno", "Branche avec retour"),
           T("Ein Nebenweg, der seitlich abzweigt und weiter hinten zurückkehrt; die Enden ziehen, der gelbe Punkt bestimmt den Abstand.",
             "A side path that branches off and returns further on; drag the ends, the yellow handle sets the distance.",
             "Un camino lateral que se separa y vuelve más adelante; arrastre los extremos, el punto amarillo fija la distancia.",
             "Un percorso laterale che si dirama e rientra più avanti; trascina le estremità, il punto giallo regola la distanza.",
             "Un chemin latéral qui bifurque et revient plus loin ; faites glisser les extrémités, la poignée jaune règle l'écart."),
           kw("Zweig, Rückkehr, Umgehung, Nebenweg, Schleife, Pfeil", "branch, return, bypass, side path, loop, arrow",
              "rama, retorno, desvío, camino lateral, flecha", "ramo, ritorno, deviazione, percorso laterale, freccia",
              "branche, retour, contournement, dérivation, flèche"),
           comment="Zweig mit Rückkehr (SH-043, in Visio „Zweig: Rückkehr“): ein 1D-Shape mit aufrechtem Kasten; die Linie geht\n"
                   "vom Anfang hinauf, waagrecht weiter und hinunter zum Ende (Klammerform), Pfeilspitze des Designs am Ende.  Den\n"
                   "Abstand über dem höheren Ende setzt der Steuerpunkt (mindestens 2 mm).  Eigene Darstellung.",
           style="Connector")
    upright(m, (0, 12, 0, 0.5), (40, 12, 1.6, 0.5))
    flow_line(m)
    m.u("Y", "MAX(Controls.Rise.Y,MAX(0,Height)+2 mm)", "MAX(Controls.Rise.Y,MAX(0,Height)+0.08 in)", "die Höhe des Nebenwegs")
    line_text(m, y="User.Y")
    m.geom([moveto("0", "0"), lineto("0", "User.Y"), lineto("Width", "User.Y"), lineto("Width", "Height")], nofill=True)
    m.controls([dict(name="Rise", x="Width*0.5", y=("8 mm", "0.32 in"), xcon=1, ycon=2,
                     tip=T("Abstand ändern", "Change the distance", "Cambiar la distancia", "Cambia la distanza", "Modifier l'écart"))])
    ms.append(m)

    m = BM("branch_no_return", "Branch without return",
           T("Zweig ohne Rückkehr", "Branch without return", "Rama sin retorno", "Ramo senza ritorno", "Branche sans retour"),
           T("Ein Nebenweg, der seitlich abzweigt und dort endet; die Enden ziehen.", "A side path that branches off and ends there; drag the ends.",
             "Un camino lateral que se separa y termina allí; arrastre los extremos.",
             "Un percorso laterale che si dirama e finisce lì; trascina le estremità.",
             "Un chemin latéral qui bifurque et s'y termine ; faites glisser les extrémités."),
           kw("Zweig, Abzweig, Nebenweg, Ende, Ausstieg, Pfeil", "branch, side path, exit, end, spur, arrow",
              "rama, desvío, salida, fin, flecha", "ramo, deviazione, uscita, fine, freccia", "branche, dérivation, sortie, fin, flèche"),
           comment="Zweig ohne Rückkehr (SH-043, in Visio „Zweig: ohne Rückkehr“): ein 1D-Shape mit aufrechtem Kasten; die Linie\n"
                   "geht vom Anfang senkrecht weg und waagrecht zum Ende (in Anteilen des Kastens, RelLineTo), Pfeilspitze des\n"
                   "Designs am Ende.  Eigene Darstellung.",
           style="Connector")
    upright(m, (0, 2.5, 0, 0.1), (30, 17.5, 1.2, 0.7))
    flow_line(m)
    line_text(m, y="Height")
    m.geom(["RelMoveTo  X = 0; Y = 0\n", "RelLineTo  X = 0; Y = 1\n", "RelLineTo  X = 1; Y = 1\n"], nofill=True)
    ms.append(m)

    m = BM("interruption", "Interruption",
           T("Unterbrechung", "Interruption", "Interrupción", "Interruzione", "Interruption"),
           T("Eine Flusslinie mit Unterbrechungszeichen: hier ruht der Ablauf oder wird verkürzt dargestellt; die Enden ziehen.",
             "A flow line with a break mark: the flow pauses here or is shown shortened; drag the ends.",
             "Una línea de flujo con marca de interrupción: el flujo se detiene aquí o se muestra acortado; arrastre los extremos.",
             "Una linea di flusso con segno di interruzione: qui il flusso si ferma o è mostrato accorciato; trascina le estremità.",
             "Une ligne de flux avec marque d'interruption : le flux s'arrête ici ou est montré raccourci ; faites glisser les extrémités."),
           kw("Unterbrechung, Pause, Bruch, Linie, Pfeil, Fluss", "interruption, pause, break, line, arrow, flow",
              "interrupción, pausa, corte, línea, flecha", "interruzione, pausa, taglio, linea, freccia", "interruption, pause, coupure, ligne, flèche"),
           comment="Unterbrechung (SH-043, in Visio „Unterbrechung“): eine Flusslinie, in der Mitte unterbrochen von zwei kurzen\n"
                   "Schrägstrichen (schmale Flächen in Linienfarbe), Pfeilspitze des Designs am Ende.  Der Kasten ist 6 mm dick und\n"
                   "liegt auf der Linie.  Eigene Darstellung.",
           style="Connector")
    one_d(m, (40, 1.6), (6, 0.24))
    flow_line(m)
    m.cells(FillForegnd="LineColor", FillBkgnd="FillForegnd", FillPattern="1")
    line_text(m, y="Height+2 mm")
    for k, sgn in enumerate(("-", "+")):
        xc = f"Width*0.5{sgn}1.1 mm"
        m.geom(bp.poly([(f"{xc}-1.4 mm", "0"), (f"{xc}-0.7 mm", "0"), (f"{xc}+1.4 mm", "Height"), (f"{xc}+0.7 mm", "Height")]),
               comment="die Schrägstriche" if k == 0 else None)
    m.geom([moveto("0", "Height*0.5"), lineto("Width*0.5-1.1 mm", "Height*0.5"), moveto("Width*0.5+1.1 mm", "Height*0.5"),
            lineto("Width", "Height*0.5")], nofill=True, comment="die Linie, in der Mitte unterbrochen; als letzter Pfad trägt sie die Spitze")
    ms.append(m)
    return ms


# ------------------------------------------------------------------------------- cross-functional grids, force field

S1 = "Sheet.1!User."


def cell_text(name, text, box, angle=None, hide=None, size=None, align=None):
    """a text part over box (x0, y0, x1, y1, formulas in the group's coordinates) in the font of the connector list
    (dark on the page in every design); angle: the text turned (90 deg)"""
    x0, y0, x1, y1 = box
    p = Part(name, text=text, line_style="Connector")
    p.cells([("PinX", f"GUARD(({x0}+{x1})*0.5)"), ("PinY", f"GUARD(({y0}+{y1})*0.5)"),
             ("Width", f"GUARD({x1}-({x0}))"), ("Height", f"GUARD({y1}-({y0}))"),
             ("LocPinX", "GUARD(Width*0.5)"), ("LocPinY", "GUARD(Height*0.5)")])
    p.cells(bp.OUTSIDE)
    p.cells([("BeginArrow", "0"), ("EndArrow", "0"), ("LeftMargin", "2 pt"), ("RightMargin", "2 pt"),
             ("TopMargin", "2 pt"), ("BottomMargin", "2 pt")])
    if angle:
        p.cells([("TxtAngle", angle), ("TxtPinX", "Width*0.5"), ("TxtPinY", "Height*0.5"), ("TxtWidth", "Height"),
                 ("TxtHeight", "Width"), ("TxtLocPinX", "TxtWidth*0.5"), ("TxtLocPinY", "TxtHeight*0.5")])
    if hide:
        p.cell("HideText", hide)
    if align is not None:
        p.raw(f"[Paragraph]\nRow  HorzAlign = {align}")
    if size:
        p.raw(f"[Character]\nRow  Size = {size}")
    return p


def lines_cells(m):
    """the master (group) in the connector list: dark text, lines in variant colour 1"""
    for k, v in bp.LINES:
        m.cell(k, v)
    m.cells(BeginArrow="0", EndArrow="0", ObjType="4")
    return m


LANE = T("Funktion", "Function", "Función", "Funzione", "Fonction")
TITLE = T("Titel", "Title", "Título", "Titolo", "Titre")
MAXLANES = 8


def cross_functional(vertical):
    tag = "vertical" if vertical else "horizontal"
    names = (T("Funktionsübergreifendes Raster senkrecht", "Cross-functional grid vertical", "Cuadrícula interfuncional vertical",
               "Griglia interfunzionale verticale", "Grille interfonctionnelle verticale") if vertical else
             T("Funktionsübergreifendes Raster waagrecht", "Cross-functional grid horizontal", "Cuadrícula interfuncional horizontal",
               "Griglia interfunzionale orizzontale", "Grille interfonctionnelle horizontale"))
    d = (T("Senkrechte Bahnen", "Vertical lanes", "Carriles verticales", "Corsie verticali", "Couloirs verticaux") if vertical else
         T("Waagrechte Bahnen", "Horizontal lanes", "Carriles horizontales", "Corsie orizzontali", "Couloirs horizontaux"))
    prompts = T(f"{d['de']} für Funktionen oder Abteilungen mit Titel und Kopf je Bahn; die Zahl der Bahnen (2 bis 8) steht in den Shape-Daten.",
                f"{d['en']} for functions or departments with a title and a head per lane; the number of lanes (2 to 8) is in the shape data.",
                f"{d['es']} para funciones o departamentos con título y cabecera por carril; el número de carriles (2 a 8) está en los datos de la forma.",
                f"{d['it']} per funzioni o reparti con titolo e intestazione per corsia; il numero di corsie (da 2 a 8) è nei dati della forma.",
                f"{d['fr']} pour fonctions ou services avec titre et en-tête par couloir ; le nombre de couloirs (2 à 8) est dans les données de la forme.")
    keys = kw(f"funktionsübergreifend, Swimlane, Bahnen, Raster, Abteilungen, {'senkrecht' if vertical else 'waagrecht'}",
              f"cross-functional, swimlane, lanes, grid, departments, {tag}",
              f"interfuncional, carriles, cuadrícula, departamentos, {'vertical' if vertical else 'horizontal'}",
              f"interfunzionale, corsie, griglia, reparti, {'verticale' if vertical else 'orizzontale'}",
              f"interfonctionnel, couloirs, grille, services, {'vertical' if vertical else 'horizontal'}")
    comment = ("Funktionsübergreifendes Raster {} (SH-043, in Visio „Funktionsübergreifend {}“): Bahnen für Funktionen,\n"
               "ihre Zahl aus den Shape-Daten (Prop.Lanes, 2 bis 8, User.N) wie die Raster des House of Quality (JD26 „Anzahl aus\n"
               "Shape-Daten“): die Bahnbreite folgt der Größe des Shapes, jeder Bahnkopf ist ein Teil mit eigenem Text (L1…L8,\n"
               "über der Zahl HideText), Trennlinien über der Zahl liegen auf dem Rand (ein Abschnitt für alle Linien).  Titel\n"
               "(Text des Masters) und Köpfe in einer hellen Tönung von Variantenfarbe 1, Linien und Schrift aus der\n"
               "Verbinder-Liste: in jedem Design gleich.  Kein Hindernis (ObjType 4).  Eigene Darstellung.").format(
        "senkrecht" if vertical else "waagrecht", "vert." if vertical else "horiz.")
    m = BM(f"cross_functional_{tag}", f"Cross-functional grid {tag}", names, prompts, keys, comment=comment, text=TITLE,
           line_style="Connector")
    if vertical:
        bp.box(m, 120, 100, 4.8, 4.0)
    else:
        bp.box(m, 150, 85, 6.0, 3.4)
    lines_cells(m)
    m.prop(name="Lanes", type=2, format='"0"', value="3",
           label=T("Bahnen", "Lanes", "Carriles", "Corsie", "Couloirs"),
           prompt=T("Anzahl der Bahnen (2 bis 8)", "Number of lanes (2 to 8)", "Número de carriles (2 a 8)", "Numero di corsie (da 2 a 8)",
                    "Nombre de couloirs (2 à 8)"))
    m.u("N", f"MIN(MAX(ROUND(Prop.Lanes,0),2),{MAXLANES})", None, "die Zahl der Bahnen, die Höhe des Titels, die Breite (Höhe) der Köpfe und die Bahnbreite")
    m.u("HT", "10 mm", "0.4 in")
    if vertical:
        m.u("HL", "10 mm", "0.4 in")
        m.u("C", "MAX(Width/User.N,2 mm)", "MAX(Width/User.N,0.08 in)")
    else:
        m.u("WL", "15 mm", "0.6 in")
        m.u("R", "MAX((Height-User.HT)/User.N,2 mm)", "MAX((Height-User.HT)/User.N,0.08 in)")
    m.cells(TxtPinX="Width*0.5", TxtPinY="Height-User.HT*0.5", TxtWidth="Width", TxtHeight="User.HT",
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5")
    top = f"Height-{S1}HT"

    back = Part("Back", line_style="Connector")
    back.cells(bp.LINES).cells([("FillForegnd", bp.TINT), ("FillBkgnd", "FillForegnd"), ("FillPattern", "1"),
                                ("BeginArrow", "0"), ("EndArrow", "0")])
    back.geom(bp.rect("0", top, "Width", "Height"), noline=True, comment="der Titel")
    if vertical:
        back.geom(bp.rect("0", f"{top}-{S1}HL", "Width", top), noline=True, comment="die Köpfe")
    else:
        back.geom(bp.rect("0", "0", f"{S1}WL", top), noline=True, comment="die Köpfe")
    m.add(back)

    # a text part has its own box: its formulas name the group's height (Sheet.1!Height), not its own
    gtop = f"Sheet.1!Height-{S1}HT"
    for k in range(1, MAXLANES + 1):
        hide = f"{k}>{S1}N" if k > 2 else None
        text = {l: f"{LANE[l]} {k}" for l in bp.LANGS}
        if vertical:
            m.add(cell_text(f"L{k}", text, (f"{k - 1}*{S1}C", f"{gtop}-{S1}HL", f"{k}*{S1}C", gtop), hide=hide))
        else:
            m.add(cell_text(f"L{k}", text, ("0", f"{gtop}-{k}*{S1}R", f"{S1}WL", f"{gtop}-{k - 1}*{S1}R"), angle="90 deg", hide=hide))

    lp = Part("Lines", line_style="Connector")
    lp.cells(bp.LINES).cells([("BeginArrow", "0"), ("EndArrow", "0")])
    L = [moveto("0", "0"), lineto("Width", "0"), lineto("Width", "Height"), lineto("0", "Height"), lineto("0", "0"),
         moveto("0", top), lineto("Width", top)]
    if vertical:
        L += [moveto("0", f"{top}-{S1}HL"), lineto("Width", f"{top}-{S1}HL")]
        for k in range(1, MAXLANES):
            x = f"MIN({k},{S1}N)*{S1}C"
            L += [moveto(x, "0"), lineto(x, top)]
    else:
        L += [moveto(f"{S1}WL", "0"), lineto(f"{S1}WL", top)]
        for k in range(1, MAXLANES):
            y = f"{top}-MIN({k},{S1}N)*{S1}R"
            L += [moveto("0", y), lineto("Width", y)]
    lp.geom(L, nofill=True, comment="alle Linien: Rand, unter dem Titel, an den Köpfen und zwischen den Bahnen")
    m.add(lp)
    return m


MAXFORCES = 6


def force_arrow(name, k, side, text):
    """a force: a block arrow towards the middle line in variant colour 2 (driving, left) or 4 (restraining,
    right), its text on the shaft; hidden above the count of its side"""
    left = side == "L"
    p = Part(name, text=text)
    p.cells([("QuickStyleFillColor", "101" if left else "103"), ("QuickStyleLineColor", "101" if left else "103")])
    cnt, slot, a = (f"{S1}NL", f"{S1}SL", f"{S1}AL") if left else (f"{S1}NR", f"{S1}SR", f"{S1}AR")
    p.u("Y", f"Height-{S1}HT-({k}-0.5)*{slot}")
    p.u("X", f"Width*0.5-{S1}AX-{S1}G" if left else f"Width*0.5+{S1}AX+{S1}G")
    hl, sh, hh = f"{a}*0.8", f"{a}*0.3", f"{a}*0.5"
    if left:
        pts = [("0", f"User.Y-{sh}"), (f"User.X-{hl}", f"User.Y-{sh}"), (f"User.X-{hl}", f"User.Y-{hh}"), ("User.X", "User.Y"),
               (f"User.X-{hl}", f"User.Y+{hh}"), (f"User.X-{hl}", f"User.Y+{sh}"), ("0", f"User.Y+{sh}")]
        tx, tw = f"(User.X-{hl})*0.5", f"User.X-{hl}-2 mm"
    else:
        pts = [("Width", f"User.Y-{sh}"), (f"User.X+{hl}", f"User.Y-{sh}"), (f"User.X+{hl}", f"User.Y-{hh}"), ("User.X", "User.Y"),
               (f"User.X+{hl}", f"User.Y+{hh}"), (f"User.X+{hl}", f"User.Y+{sh}"), ("Width", f"User.Y+{sh}")]
        tx, tw = f"(Width+User.X+{hl})*0.5", f"Width-User.X-{hl}-2 mm"
    hide = f"{k}>{cnt}" if k > 1 else None
    cells = [("TxtPinX", tx), ("TxtPinY", "User.Y"), ("TxtWidth", tw), ("TxtHeight", f"{sh}*2"), ("TxtLocPinX", "TxtWidth*0.5"),
             ("TxtLocPinY", "TxtHeight*0.5"), ("TopMargin", "0 pt"), ("BottomMargin", "0 pt")]
    if hide:
        cells.append(("HideText", hide))
    p.cells(cells)
    p.raw("[Character]\nRow  Size = 8 pt")
    p.geom(bp.poly(pts), noshow=hide)
    return p


def force_field():
    m = BM("force_field", "Force field",
           T("Kräftediagramm", "Force field", "Diagrama de campo de fuerzas", "Diagramma del campo di forze", "Diagramme des champs de force"),
           T("Eine Kraftfeldanalyse: fördernde Kräfte links, hemmende rechts, das Ziel oben; die Zahl je Seite (1 bis 6) steht in den Shape-Daten.",
             "A force field analysis: driving forces on the left, restraining ones on the right, the goal on top; the number per side (1 to 6) is in the shape data.",
             "Un análisis de campo de fuerzas: fuerzas impulsoras a la izquierda, restrictivas a la derecha, el objetivo arriba; el número por lado (1 a 6) está en los datos de la forma.",
             "Un'analisi del campo di forze: forze favorevoli a sinistra, contrarie a destra, l'obiettivo in alto; il numero per lato (da 1 a 6) è nei dati della forma.",
             "Une analyse des champs de force : forces motrices à gauche, forces de résistance à droite, l'objectif en haut ; le nombre par côté (1 à 6) est dans les données de la forme."),
           kw("Kräftediagramm, Kraftfeldanalyse, fördernd, hemmend, Lewin, Veränderung", "force field, analysis, driving, restraining, Lewin, change",
              "campo de fuerzas, análisis, impulsoras, restrictivas, Lewin, cambio", "campo di forze, analisi, favorevoli, contrarie, Lewin, cambiamento",
              "champ de force, analyse, motrices, résistance, Lewin, changement"),
           comment="Kräftediagramm (SH-043, Kraftfeldanalyse nach Lewin): oben das Ziel (Text des Masters in einem Kasten der\n"
                   "Verbinder-Liste, helle Tönung), darunter die Mittellinie (schmale Fläche in Dark des Designs); links fördernde\n"
                   "Kräfte als Blockpfeile nach rechts in Petrol (Variantenfarbe 2, Teile P1…P6), rechts hemmende nach links in\n"
                   "Ziegelrot (Variantenfarbe 4, Teile C1…C6), jede mit eigenem Text.  Die Zahl je Seite aus den Shape-Daten\n"
                   "(Prop.Driving, Prop.Restraining, 1 bis 6): Pfeile über der Zahl NoShow und HideText, die übrigen teilen die\n"
                   "Höhe.  Kein Hindernis (ObjType 4).  Eigene Darstellung.",
           text=T("Ziel", "Goal", "Objetivo", "Obiettivo", "Objectif"), line_style="Connector")
    bp.box(m, 120, 80, 4.8, 3.2)
    lines_cells(m)
    for name, lab, pr in (("Driving", T("Fördernde Kräfte", "Driving forces", "Fuerzas impulsoras", "Forze favorevoli", "Forces motrices"),
                           T("Anzahl der fördernden Kräfte (1 bis 6)", "Number of driving forces (1 to 6)", "Número de fuerzas impulsoras (1 a 6)",
                             "Numero di forze favorevoli (da 1 a 6)", "Nombre de forces motrices (1 à 6)")),
                          ("Restraining", T("Hemmende Kräfte", "Restraining forces", "Fuerzas restrictivas", "Forze contrarie", "Forces de résistance"),
                           T("Anzahl der hemmenden Kräfte (1 bis 6)", "Number of restraining forces (1 to 6)", "Número de fuerzas restrictivas (1 a 6)",
                             "Numero di forze contrarie (da 1 a 6)", "Nombre de forces de résistance (1 à 6)"))):
        m.prop(name=name, type=2, format='"0"', value="3", label=lab, prompt=pr)
    m.u("NL", f"MIN(MAX(ROUND(Prop.Driving,0),1),{MAXFORCES})", None,
        "die Zahl der fördernden und der hemmenden Kräfte, die Höhe des Kopfs, die halbe Breite der Mittellinie, der Abstand\n"
        "# der Spitzen von ihr, die Höhe eines Platzes je Seite und eines Pfeils")
    m.u("NR", f"MIN(MAX(ROUND(Prop.Restraining,0),1),{MAXFORCES})")
    m.u("HT", "12 mm", "0.48 in")
    m.u("AX", "0.8 mm", "0.03 in")
    m.u("G", "1.5 mm", "0.06 in")
    m.u("SL", "(Height-User.HT)/User.NL")
    m.u("SR", "(Height-User.HT)/User.NR")
    m.u("AL", "MIN(User.SL*0.7,14 mm)", "MIN(User.SL*0.7,0.56 in)")
    m.u("AR", "MIN(User.SR*0.7,14 mm)", "MIN(User.SR*0.7,0.56 in)")
    m.cells(TxtPinX="Width*0.5", TxtPinY="Height-User.HT*0.5", TxtWidth="Width*0.36", TxtHeight="User.HT",
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5")
    top = f"Height-{S1}HT"

    goal = Part("Goal", line_style="Connector")
    goal.cells(bp.LINES).cells([("FillForegnd", bp.TINT), ("FillBkgnd", "FillForegnd"), ("FillPattern", "1"),
                                ("BeginArrow", "0"), ("EndArrow", "0")])
    goal.geom(bp.rect("Width*0.32", f"{top}+1 mm", "Width*0.68", "Height"))
    m.add(goal)
    axis = Part("Axis")
    axis.cells([("LinePattern", "0"), ("FillForegnd", DARK), ("FillBkgnd", "FillForegnd"), ("FillPattern", "1")])
    axis.geom(bp.rect(f"Width*0.5-{S1}AX", "0", f"Width*0.5+{S1}AX", f"{top}+1 mm"))
    m.add(axis)
    m.add(cell_text("HL", T("Fördernde Kräfte", "Driving forces", "Fuerzas impulsoras", "Forze favorevoli", "Forces motrices"),
                    ("0", f"Sheet.1!Height-{S1}HT", "Sheet.1!Width*0.32-1 mm", "Sheet.1!Height"), align=0))
    m.add(cell_text("HR", T("Hemmende Kräfte", "Restraining forces", "Fuerzas restrictivas", "Forze contrarie", "Forces de résistance"),
                    ("Sheet.1!Width*0.68+1 mm", f"Sheet.1!Height-{S1}HT", "Sheet.1!Width", "Sheet.1!Height"), align=2))
    drv = T("Treiber", "Driver", "Impulsor", "Spinta", "Moteur")
    res = T("Hemmnis", "Barrier", "Barrera", "Ostacolo", "Frein")
    for k in range(1, MAXFORCES + 1):
        m.add(force_arrow(f"P{k}", k, "L", {l: f"{drv[l]} {k}" for l in bp.LANGS}))
    for k in range(1, MAXFORCES + 1):
        m.add(force_arrow(f"C{k}", k, "R", {l: f"{res[l]} {k}" for l in bp.LANGS}))
    return m


# ------------------------------------------------------------------------------- the masters

def masters():
    ms = asme() + symbols() + flowchart() + functions() + system() + lines()
    ms += [cross_functional(True), cross_functional(False), force_field()]
    note = "Ursache/Wirkung (SH-041)"
    ms += [bp.Copy("cause_effect", "effect", note), bp.Copy("cause_effect", "category_1", note, dest="category"),
           bp.Copy("cause_effect", "primary_cause_1", note, dest="cause_1"), bp.Copy("cause_effect", "primary_cause_2", note, dest="cause_2"),
           bp.Copy("cause_effect", "secondary_cause_1", note, dest="cause_3"), bp.Copy("cause_effect", "fish_frame", note)]
    ms += [bp.Copy("connectors", "dynamic_connector", "der dynamische Verbinder"),
           bp.Copy("connectors", "line_connector", "der Verbinder als gerade Linie"),
           bp.Copy("flowchart", "on_page_reference", "die Verbindungsstelle nach ISO 5807")]
    return ms


ORDER = ["operation", "inspection", "transport", "delay", "storage", "operation_inspection",
         "incoming_goods", "storage_2", "manufacturing", "move", "inspection_black",
         "process", "procedure", "topic", "selectable_process", "decision_1", "decision_2", "multi_branch", "external_process",
         "external_organization", "external_control", "improvement", "tqm_connector", "related_topics",
         "organization_function", "two_part_function", "inspection_measurement", "metric", "two_part_measure",
         "system_data", "system_interrupt", "system_function",
         "workflow_1", "workflow_2", "feedback", "result_yes", "result_no", "branch_return", "branch_no_return", "interruption",
         "cross_functional_vertical", "cross_functional_horizontal", "force_field",
         "effect", "category", "cause_1", "cause_2", "cause_3", "fish_frame",
         "dynamic_connector", "line_connector", "on_page_reference"]

HEAD = dict(stencil="TQM Diagram Shapes", file=FOLDER, category="business", quick=6,
            name=T("TQM-Diagramm-Shapes", "TQM diagram shapes", "Formas de diagrama TQM", "Forme per diagrammi TQM", "Formes de diagramme TQM"),
            comment="TQM-Diagramm-Shapes (SH-043, JD36): die Arbeitsablaufsymbole nach ASME in Normform (F2) und die übrigen Shapes\n"
                    "von TQM-Diagrammen in eigener Zeichnung: Flussdiagramm-, Funktions- und Maß-Shapes, Systemkreise, Flusslinien,\n"
                    "funktionsübergreifende Raster und Kräftediagramm; Ursache/Wirkung und Verbinder als Kopien (gleicher NameU).")


def main():
    by = {m.file: m for m in masters()}
    missing = [f for f in ORDER if f not in by] + [f for f in by if f not in ORDER]
    if missing:
        raise SystemExit(f"make_tqm.py: ORDER und Master passen nicht: {missing}")
    bp.write(FOLDER, GEN, HEAD, [by[f] for f in ORDER])


if __name__ == "__main__":
    main()

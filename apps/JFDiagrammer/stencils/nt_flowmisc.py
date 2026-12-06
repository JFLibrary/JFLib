#!/usr/bin/env python3
# nt_flowmisc.py -- (JD43) the masters of "Verschiedene Flussdiagramm-Shapes" (SH-022,
# stencils/flowchart_misc), written by make_notations.py.  Norm forms (F2):
#
# - copies of the audit, flowchart, fault tree and SDL masters with the same NameU (the basic ISO 5807
#   symbols, the check markers, the gates, SDL create request, input and output);
# - data flow diagrams (de facto notations): Yourdon/DeMarco (process circle, data store of two lines,
#   external entity as a box) and Gane-Sarson (rounded process with ID band, open data store with ID
#   field, shaded external entity);
# - further ISO 5807 symbols: punched card, punched tape, preparation, parallel mode, loop limits,
#   communication link (1D);
# - the classic data processing symbols of ANSI X3.5 (sort, collate, merge, extract, offline storage,
#   card deck and file) and the summing and OR junctions; the microform symbols are
#   interpretations (named so in their head comments);
# - IDEF3 junction boxes (KBSI): AND, OR, XOR, synchronous, as a type choice;
# - the rest generic in the NetLab style.
#
# 36 x 24 mm like the flowchart shapes (SH-022), small symbols with their text below (group: the line
# style Connector writes the text in the connector list's font, the part Body draws the symbol in the
# design).  Inner lines of a norm form are Ink (nt_common.inked).

import math

import nt_common as c
from nt_common import BM, Part, T, kw, q, n, W, H, arcto, earcto, ellipse, lineto, moveto
import bp_common as bp

FOLDER = "flowchart_misc"


def tri_down():
    return bp.fpoly([(0, 1), (1, 1), (0.5, 0)])


def tri_up():
    return bp.fpoly([(0, 0), (1, 0), (0.5, 1)])


def fconn(pts):
    """connection points from fractions: (x, y, dirx, diry)"""
    return [(W(x), H(y), dx, dy) for x, y, dx, dy in pts]


def below(file, nameu, names, prompts, keywords, comment, text, size, body, ink=None, conn=None, user=()):
    """a small symbol with its text below: a group whose line style Connector writes the text in the
    connector list's font (dark on the page in every design), the part Body draws the symbol in the
    design (like the audit's floppy disks), Ink (optional) its inner lines and marks"""
    m = BM(file, nameu, names, prompts, keywords, comment=comment, text=text, line_style="Connector")
    bp.box(m, *size)
    bp.text_below(m)
    m.cells(QuickStyleLineMatrix="100", ObjType="1", SelectMode="0")
    m.u("msvShapeCategories", q("Flowchart"))
    for u in user:
        m.u(*u)
    b = Part("Body")
    for s in body:
        c._geom(b, s)
    m.add(b)
    if ink:
        k = Part("Ink").cells(bp.INK)
        for s in ink:
            c._geom(k, s)
        m.add(k)
    m.conn(conn if conn is not None else bp.conn4())
    return m


def wave_band(x0, x1, y0, y1, w):
    """a band from x0 to x1 whose lower edge (base y0) and upper edge (base y1) are waves in step, each
    two circular arcs of bow w (the left half bulges down, the right half up; ISO 5807 punched tape)"""
    xm = f"({x0}+{x1})*0.5"
    return [moveto(x0, y0), arcto(xm, y0, w), arcto(x1, y0, f"-{w}"), lineto(x1, y1), arcto(xm, y1, w),
            arcto(x0, y1, f"-{w}"), lineto(x0, y0)]


def holes(xs, y, s):
    """square holes of size s (formula) centred on the fractions xs of the width, lower edge at y"""
    return [bp.poly([(f"Width*{n(x)}-{s}*0.5", y), (f"Width*{n(x)}+{s}*0.5", y), (f"Width*{n(x)}+{s}*0.5", f"{y}+{s}"),
                     (f"Width*{n(x)}-{s}*0.5", f"{y}+{s}")]) for x in xs]


# ------------------------------------------------------------------------------- IDEF3 junctions

KIND_LABEL = T("Art", "Kind", "Tipo", "Tipo", "Type")
KIND_PROMPT = T("UND, ODER oder ausschließendes ODER", "AND, OR or exclusive OR", "Y, O u O exclusivo", "AND, OR o OR esclusivo",
                "ET, OU ou OU exclusif")
KINDS = [T("UND", "AND", "Y", "AND", "ET"), T("ODER", "OR", "O", "OR", "OU"), T("XOR", "XOR", "XOR", "XOR", "XOR")]
SYNC_LABEL = T("Synchron", "Synchronous", "Síncrono", "Sincrono", "Synchrone")
SYNC_PROMPT = T("Die Zweige beginnen oder enden gleichzeitig (Doppelstrich, nicht bei XOR)",
                "The branches start or end at the same time (double line, not with XOR)",
                "Las ramas empiezan o terminan a la vez (línea doble, no con XOR)",
                "I rami iniziano o finiscono insieme (doppia linea, non con XOR)",
                "Les branches commencent ou finissent en même temps (double trait, pas avec XOR)")


def sp(u, v):
    """a point of the junction's sign: (u, v) fractions of the sign box (User.S square, centred)"""
    def f(base, d):
        d = round(d, 4)
        if d == 0:
            return base
        return f"{base}{'+' if d > 0 else '-'}Sheet.1!User.S*{n(abs(d))}"
    return f("Width*0.5", u - 0.5), f("Height*0.5", v - 0.5)


def sbow(k):
    return f"Sheet.1!User.S*{n(k)}" if k > 0 else f"-Sheet.1!User.S*{n(-k)}"


def junction_box(file, nameu, names, prompts, keywords, comment, vertical, kind):
    """an IDEF3 junction box: a narrow box (tall for flows from left to right, wide for flows from top
    to bottom) with the sign of its kind as Ink lines: & (AND), O (OR), X (XOR); synchronous AND and OR
    get a second line inside along both long sides (double line)"""
    size = (10, 25, 0.4, 1.0) if vertical else (25, 10, 1.0, 0.4)
    m = BM(file, nameu, names, prompts, keywords, comment=comment, line_style="Connector")
    bp.box(m, *size)
    bp.text_below(m)
    m.cells(QuickStyleLineMatrix="100", ObjType="1", SelectMode="0")
    m.u("msvShapeCategories", q("Flowchart"))
    m.u("S", "MIN(Width,Height)*0.6", None, "die Größe des Zeichens")
    m.u("E", "MIN(1.2 mm,MIN(Width,Height)*0.12)", "MIN(0.05 in,MIN(Width,Height)*0.12)", "der Abstand der zweiten Linie (synchron)")
    m.choice("Kind", KIND_LABEL, KIND_PROMPT, KINDS, default=kind)
    m.prop(name="Sync", label=SYNC_LABEL, prompt=SYNC_PROMPT, type=3, value="FALSE")
    m.act(name="Sync", menu=SYNC_LABEL, action="SETF(GETREF(Prop.Sync),NOT(Prop.Sync))", checked="Prop.Sync", disabled="User.Kind=2",
          begin_group=True)
    body = Part("Body")
    body.geom(c.RECT)
    m.add(body)
    ink = Part("Ink").cells(bp.INK)
    amp = [moveto(*sp(0.9, 0.02)), lineto(*sp(0.32, 0.6)), arcto(*sp(0.62, 0.8), sbow(-0.28)), lineto(*sp(0.16, 0.36)),
           arcto(*sp(0.52, 0.04), sbow(0.18)), lineto(*sp(0.86, 0.42))]
    ink.geom(amp, nofill=True, noshow="Sheet.1!User.Kind<>0", comment="UND: &")
    ink.geom([ellipse("Width*0.5", "Height*0.5", "Sheet.1!User.S*0.34", "Sheet.1!User.S*0.48")], nofill=True,
             noshow="Sheet.1!User.Kind<>1", comment="ODER: O")
    ink.geom([moveto(*sp(0.2, 0.02)), lineto(*sp(0.8, 0.98)), moveto(*sp(0.2, 0.98)), lineto(*sp(0.8, 0.02))], nofill=True,
             noshow="Sheet.1!User.Kind<>2", comment="XOR: X")
    e = "Sheet.1!User.E"
    if vertical:
        dbl = [moveto(e, "0"), lineto(e, "Height"), moveto(f"Width-{e}", "0"), lineto(f"Width-{e}", "Height")]
    else:
        dbl = [moveto("0", e), lineto("Width", e), moveto("0", f"Height-{e}"), lineto("Width", f"Height-{e}")]
    ink.geom(dbl, nofill=True, noshow="OR(NOT(Sheet.1!Prop.Sync),Sheet.1!User.Kind=2)", comment="synchron: der Doppelstrich")
    m.add(ink)
    if vertical:
        extra = [("Width", "Height*0.2", -1, 0), ("Width", "Height*0.8", -1, 0), ("0", "Height*0.2", 1, 0), ("0", "Height*0.8", 1, 0)]
    else:
        extra = [("Width*0.2", "0", 0, 1), ("Width*0.8", "0", 0, 1), ("Width*0.2", "Height", 0, -1), ("Width*0.8", "Height", 0, -1)]
    m.conn(bp.conn4() + extra)
    return m


# ------------------------------------------------------------------------------- duplicate (two circles)

def crescent():
    """the visible sickle of the back circle of Duplicate: back circle (centre 0.58, radius 0.42 of the
    box) outside the front circle (centre 0.42) widened by the gap 0.05; fractions of the box, so the
    circles become ellipses when the shape is stretched (EllipticalArcTo with ratio Width/Height)"""
    fc, bc, r, rg = 0.42, 0.58, 0.42, 0.47
    d = math.sqrt(2) * (bc - fc)
    a = (d * d + rg * rg - r * r) / (2 * d)
    h = math.sqrt(rg * rg - a * a)
    ux = uy = 1 / math.sqrt(2)
    px, py = fc + a * ux, fc + a * uy
    p1 = (px - h * uy, py + h * ux)
    p2 = (px + h * uy, py - h * ux)
    far = (bc + r * ux, bc + r * uy)
    near = (fc + rg * ux, fc + rg * uy)
    return [moveto(W(p1[0]), H(p1[1])), earcto(W(p2[0]), H(p2[1]), W(far[0]), H(far[1]), "0 deg", "Width/Height"),
            earcto(W(p1[0]), H(p1[1]), W(near[0]), H(near[1]), "0 deg", "Width/Height")]


# ------------------------------------------------------------------------------- the masters

def masters():
    ms = []

    # --- copies of the basic forms (same NameU as their source)
    ms.append(bp.Copy("audit", "marked_process", "Visio: Markierter Vorgang"))
    ms.append(bp.Copy("audit", "divided_process", "Visio: Geteilter Vorgang 2"))
    ms.append(bp.Copy("audit", "process_shadow", "Visio: Prozess m. Schatten"))
    ms.append(bp.Copy("audit", "marked_document", "Visio: Markiertes Dokument"))
    ms.append(bp.Copy("audit", "lined_document", "Visio: Dokument mit Linien"))
    ms.append(bp.Copy("audit", "multiple_documents", "mehrere Dokumente nach ISO 5807"))
    ms.append(bp.Copy("flowchart", "database", "Visio: Datenbank (liegender Zylinder, ISO 5807)"))
    ms.append(bp.Copy("audit", "stored_data", "gespeicherte Daten nach ISO 5807"))
    ms.append(bp.Copy("audit", "magnetic_tape", "Visio: Magnetband"))
    ms.append(bp.Copy("audit", "check_1", "Visio: Prüfen"))
    ms.append(bp.Copy("audit", "check_2", "Visio: Prüfvorgang 2"))
    ms.append(bp.Copy("fault_tree", "and_gate", "Visio: UND-Gatter"))
    ms.append(bp.Copy("fault_tree", "or_gate", "Visio: ODER-Gatter"))
    ms.append(bp.Copy("sdl", "create_request", "Visio: Anfrage erstellen"))
    ms.append(bp.Copy("sdl", "input", "Visio: Meldung v. Anwender"))
    ms.append(bp.Copy("sdl", "output", "Visio: Meldung an Anwender"))
    ms.append(bp.Copy("sdl", "input_mirrored", "Visio: Eingang von Steuerung"))
    ms.append(bp.Copy("sdl", "output_mirrored", "Visio: Ausgang an Steuerung"))

    # --- data flow diagrams
    ms.append(c.sym(
        "dfd_process", "DFD process",
        T("Prozess (Kreis)", "Process (circle)", "Proceso (círculo)", "Processo (cerchio)", "Processus (cercle)"),
        T("Ein Prozess im Datenflussdiagramm nach Yourdon/DeMarco, der eingehende Daten in ausgehende umwandelt.",
          "A process in a Yourdon/DeMarco data flow diagram that turns incoming data into outgoing data.",
          "Un proceso en un diagrama de flujo de datos de Yourdon/DeMarco que transforma los datos de entrada en datos de salida.",
          "Un processo in un diagramma di flusso dei dati Yourdon/DeMarco che trasforma i dati in ingresso in dati in uscita.",
          "Un processus dans un diagramme de flux de données Yourdon/DeMarco qui transforme les données entrantes en données sortantes."),
        kw("Prozess, Kreis, Datenflussdiagramm, DFD, Yourdon, DeMarco", "process, circle, bubble, data flow diagram, DFD, Yourdon, DeMarco",
           "proceso, círculo, diagrama de flujo de datos, DFD, Yourdon", "processo, cerchio, diagramma di flusso dei dati, DFD, Yourdon",
           "processus, cercle, diagramme de flux de données, DFD, Yourdon"),
        "Prozess (Kreis) (SH-022, Datenflussdiagramm nach Yourdon/DeMarco, de facto): ein Kreis.",
        T("Prozess", "Process", "Proceso", "Processo", "Processus"),
        [[ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")]], size=(30, 30, 1.25, 1.25), txt=(0.12, 0.15, 0.88, 0.85)))

    ms.append(c.sym(
        "data_store", "Data store",
        T("Datenspeicher (DFD)", "Data store", "Almacén de datos", "Archivio dati", "Dépôt de données"),
        T("Ein Datenspeicher im Datenflussdiagramm nach Yourdon/DeMarco: Daten, die zwischen Prozessen ruhen.",
          "A data store in a Yourdon/DeMarco data flow diagram: data at rest between processes.",
          "Un almacén de datos en un diagrama de flujo de datos de Yourdon/DeMarco: datos en reposo entre procesos.",
          "Un archivio dati in un diagramma di flusso dei dati Yourdon/DeMarco: dati a riposo tra i processi.",
          "Un dépôt de données dans un diagramme de flux de données Yourdon/DeMarco : des données au repos entre les processus."),
        kw("Datenspeicher, Speicher, Datei, DFD, Yourdon, DeMarco, zwei Linien", "data store, store, file, DFD, Yourdon, DeMarco, two lines",
           "almacén de datos, archivo, DFD, Yourdon, dos líneas", "archivio dati, file, DFD, Yourdon, due linee",
           "dépôt de données, fichier, DFD, Yourdon, deux lignes"),
        "Datenspeicher (DFD) (SH-022, Datenflussdiagramm nach Yourdon/DeMarco, de facto; Visio: Datenspeicher): zwei\n"
        "waagrechte Linien oben und unten, links und rechts offen; die Fläche dazwischen ohne Umriss (in Designs ohne\n"
        "Shape-Linien ein Band).",
        T("Datenspeicher", "Data store", "Almacén", "Archivio", "Dépôt"),
        [c.sec(c.RECT, noline=True), c.sec([moveto("0", "0"), lineto("Width", "0"), moveto("0", "Height"), lineto("Width", "Height")], nofill=True)],
        size=(36, 12, 1.5, 0.5)))

    ds = c.inked(
        "data_store_open", "Open data store",
        T("Datenspeicher offen (DFD)", "Open data store", "Almacén de datos abierto", "Archivio dati aperto", "Dépôt de données ouvert"),
        T("Ein Datenspeicher im Datenflussdiagramm nach Gane-Sarson, links das Kennfeld; ein zweiter Klick wählt das Kennfeld.",
          "A data store in a Gane-Sarson data flow diagram, the ID field on the left; a second click selects the ID field.",
          "Un almacén de datos en un diagrama de flujo de datos de Gane-Sarson, a la izquierda el campo de identificador; un segundo clic "
          "selecciona el campo.",
          "Un archivio dati in un diagramma di flusso dei dati Gane-Sarson, a sinistra il campo identificativo; un secondo clic seleziona il "
          "campo.",
          "Un dépôt de données dans un diagramme de flux de données Gane-Sarson, à gauche le champ d'identifiant ; un second clic "
          "sélectionne le champ."),
        kw("Datenspeicher, offen, Gane-Sarson, DFD, Kennung, Datei", "data store, open, Gane-Sarson, DFD, ID, file",
           "almacén de datos, abierto, Gane-Sarson, DFD, identificador", "archivio dati, aperto, Gane-Sarson, DFD, identificativo",
           "dépôt de données, ouvert, Gane-Sarson, DFD, identifiant"),
        "Datenspeicher offen (DFD) (SH-022, Datenflussdiagramm nach Gane-Sarson, de facto; Visio: Datenspeicher 3): ein\n"
        "Rechteck, rechts offen (die Fläche ohne Umriss, der Umriss ohne Füllung); links das Kennfeld (Teil Id mit eigenem\n"
        "Text), abgetrennt durch eine senkrechte Linie (Ink).  Ein Klick wählt die Gruppe, ein zweiter ein Teil.",
        T("Datenspeicher", "Data store", "Almacén", "Archivio", "Dépôt"),
        [c.sec(c.RECT, noline=True), c.sec([moveto("Width", "Height"), lineto("0", "Height"), lineto("0", "0"), lineto("Width", "0")], nofill=True)],
        [c.sec([moveto("Sheet.1!User.F", "0"), lineto("Sheet.1!User.F", "Height")], nofill=True)],
        size=(36, 12, 1.5, 0.5), user=[("F", "MIN(8 mm,Width*0.3)", "MIN(0.3 in,Width*0.3)", "die Breite des Kennfelds")])
    ds.cells(SelectMode="1", TxtWidth="Width-User.F", TxtPinX="(Width+User.F)*0.5")
    ds.add(c.text_part("Id", c.same("D1"), "0", "0", "Sheet.1!User.F", "Height"))
    ms.append(ds)

    ee_keys = kw("Externe Entität, Quelle, Senke, Schnittstelle, DFD", "external entity, source, sink, terminator, interface, DFD",
                 "entidad externa, fuente, destino, interfaz, DFD", "entità esterna, sorgente, destinazione, interfaccia, DFD",
                 "entité externe, source, puits, interface, DFD")
    ms.append(c.inked(
        "external_entity_1", "External entity 1",
        T("Externe Entität 1", "External entity 1", "Entidad externa 1", "Entità esterna 1", "Entité externe 1"),
        T("Eine Quelle oder Senke von Daten außerhalb des Systems (Gane-Sarson).", "A source or sink of data outside the system (Gane-Sarson).",
          "Una fuente o destino de datos fuera del sistema (Gane-Sarson).", "Una sorgente o destinazione di dati esterna al sistema (Gane-Sarson).",
          "Une source ou un puits de données hors du système (Gane-Sarson)."),
        ee_keys,
        "Externe Entität 1 (SH-022, Datenflussdiagramm nach Gane-Sarson, de facto): ein Quadrat, dessen obere und linke Kante\n"
        "dicker sind: innen an der Kante ein Winkel in der Linienfarbe (Ink, schräge Enden wie eine Kante im Licht), mit\n"
        "einer schmalen Fuge zum Rand, damit er in Designs ohne Shape-Linien auf der Fläche bleibt.",
        T("Kunde", "Customer", "Cliente", "Cliente", "Client"),
        [c.RECT],
        [bp.poly([("Sheet.1!User.G", "Sheet.1!User.G"), ("Sheet.1!User.G+Sheet.1!User.T", "Sheet.1!User.G+Sheet.1!User.T"),
                  ("Sheet.1!User.G+Sheet.1!User.T", "Height-Sheet.1!User.G-Sheet.1!User.T"),
                  ("Width-Sheet.1!User.G-Sheet.1!User.T", "Height-Sheet.1!User.G-Sheet.1!User.T"),
                  ("Width-Sheet.1!User.G", "Height-Sheet.1!User.G"), ("Sheet.1!User.G", "Height-Sheet.1!User.G")])],
        size=(25, 25, 1.0, 1.0), txt=(0.1, 0, 1, 0.9),
        user=[("T", "MIN(1.5 mm,Width*0.08,Height*0.08)", "MIN(0.06 in,Width*0.08,Height*0.08)", "die Dicke des Winkels oben und links"),
              ("G", "0.6 mm", "0.025 in", "die Fuge zwischen Rand und Winkel")]))
    ms.append(c.sym(
        "external_entity_2", "External entity 2",
        T("Externe Entität 2", "External entity 2", "Entidad externa 2", "Entità esterna 2", "Entité externe 2"),
        T("Eine Quelle oder Senke von Daten außerhalb des Systems (Yourdon/DeMarco).",
          "A source or sink of data outside the system (Yourdon/DeMarco).",
          "Una fuente o destino de datos fuera del sistema (Yourdon/DeMarco).",
          "Una sorgente o destinazione di dati esterna al sistema (Yourdon/DeMarco).",
          "Une source ou un puits de données hors du système (Yourdon/DeMarco)."),
        ee_keys,
        "Externe Entität 2 (SH-022, Datenflussdiagramm nach Yourdon/DeMarco, de facto, dort „Terminator“): ein Rechteck.",
        T("Kunde", "Customer", "Cliente", "Cliente", "Client"), [c.RECT]))

    rp = c.inked(
        "rounded_process", "Rounded process",
        T("Abgerundeter Vorgang", "Rounded process", "Proceso redondeado", "Processo arrotondato", "Processus arrondi"),
        T("Ein Prozess im Datenflussdiagramm nach Gane-Sarson, oben das Kennfeld; ein zweiter Klick wählt das Kennfeld.",
          "A process in a Gane-Sarson data flow diagram, the ID field at the top; a second click selects the ID field.",
          "Un proceso en un diagrama de flujo de datos de Gane-Sarson, arriba el campo de identificador; un segundo clic selecciona el campo.",
          "Un processo in un diagramma di flusso dei dati Gane-Sarson, in alto il campo identificativo; un secondo clic seleziona il campo.",
          "Un processus dans un diagramme de flux de données Gane-Sarson, en haut le champ d'identifiant ; un second clic sélectionne le "
          "champ."),
        kw("Vorgang, Prozess, abgerundet, Gane-Sarson, DFD, Kennung", "process, rounded, Gane-Sarson, DFD, ID, step",
           "proceso, redondeado, Gane-Sarson, DFD, identificador", "processo, arrotondato, Gane-Sarson, DFD, identificativo",
           "processus, arrondi, Gane-Sarson, DFD, identifiant"),
        "Abgerundeter Vorgang (SH-022, Datenflussdiagramm nach Gane-Sarson, de facto; Visio: Vorgang abgerundet): ein\n"
        "Rechteck mit runden Ecken (Bögen, die Notation verlangt sie), oben ein Kopfband für die Kennung (die Linie als\n"
        "Ink, Teil Id mit eigenem Text).  Ein Klick wählt die Gruppe, ein zweiter ein Teil.",
        T("Vorgang", "Process", "Proceso", "Processo", "Processus"),
        [c.soft_rect("Sheet.1!User.R")],
        [c.sec([moveto("0", "Height-Sheet.1!User.B"), lineto("Width", "Height-Sheet.1!User.B")], nofill=True)],
        size=(30, 35, 1.25, 1.5),
        user=[("R", "MIN(4 mm,Width*0.2,Height*0.2)", "MIN(0.16 in,Width*0.2,Height*0.2)", "der Radius der Ecken"),
              ("B", "MIN(8 mm,Height*0.3)", "MIN(0.3 in,Height*0.3)", "die Höhe des Kopfbands")])
    rp.cells(SelectMode="1", TxtHeight="Height-User.B", TxtPinY="(Height-User.B)*0.5")
    rp.add(c.text_part("Id", c.same("1"), "0", "Height-Sheet.1!User.B", "Width", "Height"))
    ms.append(rp)

    # --- further ISO 5807 symbols
    ms.append(c.sym(
        "punched_card", "Punched card",
        T("Lochkarte", "Punched card", "Tarjeta perforada", "Scheda perforata", "Carte perforée"),
        T("Daten auf einer Lochkarte (ISO 5807).", "Data on a punched card (ISO 5807).", "Datos en una tarjeta perforada (ISO 5807).",
          "Dati su una scheda perforata (ISO 5807).", "Données sur une carte perforée (ISO 5807)."),
        kw("Lochkarte, Karte, Datenträger, Eingabe", "punched card, card, medium, input", "tarjeta perforada, tarjeta, soporte, entrada",
           "scheda perforata, scheda, supporto, input", "carte perforée, carte, support, entrée"),
        "Lochkarte (SH-022, ISO 5807 „card“): ein Rechteck mit abgeschnittener Ecke oben links.",
        T("Karte", "Card", "Tarjeta", "Scheda", "Carte"),
        [bp.poly([("0", "0"), ("Width", "0"), ("Width", "Height"), ("User.C", "Height"), ("0", "Height-User.C")])],
        user=[("C", "MIN(6 mm,Height*0.25,Width*0.25)", "MIN(0.25 in,Height*0.25,Width*0.25)", "die abgeschnittene Ecke")]))

    ms.append(c.sym(
        "punched_tape", "Punched tape",
        T("Lochstreifen", "Punched tape", "Cinta perforada", "Nastro perforato", "Bande perforée"),
        T("Daten auf einem Lochstreifen (ISO 5807).", "Data on a punched tape (ISO 5807).", "Datos en una cinta perforada (ISO 5807).",
          "Dati su un nastro perforato (ISO 5807).", "Données sur une bande perforée (ISO 5807)."),
        kw("Lochstreifen, Streifen, Datenträger, Welle", "punched tape, paper tape, medium, wave", "cinta perforada, soporte, onda",
           "nastro perforato, supporto, onda", "bande perforée, support, onde"),
        "Lochstreifen (SH-022, ISO 5807 „punched tape“): ein Band, Unter- und Oberkante gleichlaufende Wellen (je zwei\n"
        "Kreisbögen wie beim Dokument).",
        T("Streifen", "Tape", "Cinta", "Nastro", "Bande"),
        [wave_band("0", "Width", "User.Wave", "Height-User.Wave", "User.Wave")], txt=(0, 0.2, 1, 0.8),
        user=[("Wave", "Height*0.1", None, "die Lage der Mittellinie jeder Welle und die Auslenkung der Bögen")],
        conn=[("Width*0.5", "User.Wave", 0, 1), ("Width", "Height*0.5", -1, 0), ("Width*0.5", "Height-User.Wave", 0, -1), ("0", "Height*0.5", 1, 0)]))

    ms.append(c.sym(
        "preparation", "Preparation",
        T("Vorbereitung", "Preparation", "Preparación", "Preparazione", "Préparation"),
        T("Eine Vorbereitung, die den folgenden Ablauf einstellt, etwa eine Schleife beginnen oder einen Schalter setzen (ISO 5807).",
          "A preparation that sets up what follows, such as starting a loop or setting a switch (ISO 5807).",
          "Una preparación que dispone lo que sigue, como iniciar un bucle o poner un conmutador (ISO 5807).",
          "Una preparazione che predispone ciò che segue, come avviare un ciclo o impostare un interruttore (ISO 5807).",
          "Une préparation qui règle la suite, comme commencer une boucle ou positionner un commutateur (ISO 5807)."),
        kw("Vorbereitung, Initialisierung, Sechseck, Schleife, Schalter", "preparation, initialization, hexagon, loop, switch",
           "preparación, inicialización, hexágono, bucle", "preparazione, inizializzazione, esagono, ciclo",
           "préparation, initialisation, hexagone, boucle"),
        "Vorbereitung (SH-022, ISO 5807 „preparation“): ein langgezogenes Sechseck mit Spitzen links und rechts.",
        T("Vorbereitung", "Preparation", "Preparación", "Preparazione", "Préparation"),
        [bp.fpoly([(0.15, 0), (0.85, 0), (1, 0.5), (0.85, 1), (0.15, 1), (0, 0.5)])], txt=(0.12, 0, 0.88, 1)))

    pm = BM("parallel_mode", "Parallel mode",
            T("Parallelbetrieb", "Parallel mode", "Modo paralelo", "Modo parallelo", "Mode parallèle"),
            T("Beginn oder Ende gleichzeitiger Abläufe (ISO 5807); die Zweige kommen oben an und gehen unten ab.",
              "Start or end of simultaneous operations (ISO 5807); the branches arrive at the top and leave at the bottom.",
              "Inicio o fin de operaciones simultáneas (ISO 5807); las ramas llegan arriba y salen abajo.",
              "Inizio o fine di operazioni simultanee (ISO 5807); i rami arrivano in alto ed escono in basso.",
              "Début ou fin d'opérations simultanées (ISO 5807) ; les branches arrivent en haut et partent en bas."),
            kw("Parallelbetrieb, parallel, gleichzeitig, Synchronisation, Doppellinie", "parallel mode, parallel, simultaneous, synchronization, double line",
               "modo paralelo, simultáneo, sincronización, doble línea", "modo parallelo, simultaneo, sincronizzazione, doppia linea",
               "mode parallèle, simultané, synchronisation, double ligne"),
            comment="Parallelbetrieb (SH-022, ISO 5807 „parallel mode“): zwei waagrechte parallele Linien, reine Linien aus der\n"
                    "Verbinder-Liste in Variantenfarbe 1 (sichtbar in jedem Design, auch ohne Shape-Linien); oben und unten je drei\n"
                    "Verbindungspunkte für die Zweige.", style="Connector")
    bp.box(pm, 36, 3, 1.5, 0.12)
    for k2, v in bp.LINES:
        pm.cell(k2, v)
    pm.cells(ObjType="1", HideText="TRUE")
    pm.u("msvShapeCategories", q("Flowchart"))
    pm.geom([moveto("0", "0"), lineto("Width", "0"), moveto("0", "Height"), lineto("Width", "Height")], nofill=True)
    pm.conn(bp.conn4() + [("Width*0.2", "0", 0, 1), ("Width*0.8", "0", 0, 1), ("Width*0.2", "Height", 0, -1), ("Width*0.8", "Height", 0, -1)])
    ms.append(pm)

    loop_keys = kw("Schleife, Schleifenbegrenzung, Wiederholung, Bedingung, Anfang, Ende", "loop, loop limit, repetition, condition, start, end",
                   "bucle, límite de bucle, repetición, condición", "ciclo, limite di ciclo, ripetizione, condizione",
                   "boucle, limite de boucle, répétition, condition")
    loop_user = [("C", "MIN(6 mm,Height*0.25,Width*0.25)", "MIN(0.25 in,Height*0.25,Width*0.25)", "die abgeschnittenen Ecken")]
    ms.append(c.sym(
        "loop_start", "Loop limit start",
        T("Schleifenanfang", "Loop limit start", "Inicio de bucle", "Inizio ciclo", "Début de boucle"),
        T("Der Anfang einer Schleife mit Name und Bedingung (ISO 5807); das Ende trägt denselben Namen.",
          "The start of a loop with its name and condition (ISO 5807); the end carries the same name.",
          "El inicio de un bucle con su nombre y condición (ISO 5807); el fin lleva el mismo nombre.",
          "L'inizio di un ciclo con nome e condizione (ISO 5807); la fine porta lo stesso nome.",
          "Le début d'une boucle avec son nom et sa condition (ISO 5807) ; la fin porte le même nom."),
        loop_keys,
        "Schleifenanfang (SH-022, ISO 5807 „loop limit“, Anfang): ein Rechteck mit beiden oberen Ecken abgeschnitten (45°).",
        T("Schleife", "Loop", "Bucle", "Ciclo", "Boucle"),
        [bp.poly([("0", "0"), ("Width", "0"), ("Width", "Height-User.C"), ("Width-User.C", "Height"), ("User.C", "Height"),
                  ("0", "Height-User.C")])], user=loop_user))
    ms.append(c.sym(
        "loop_end", "Loop limit end",
        T("Schleifenende", "Loop limit end", "Fin de bucle", "Fine ciclo", "Fin de boucle"),
        T("Das Ende einer Schleife (ISO 5807); es trägt den Namen ihres Anfangs.", "The end of a loop (ISO 5807); it carries the name of its start.",
          "El fin de un bucle (ISO 5807); lleva el nombre de su inicio.", "La fine di un ciclo (ISO 5807); porta il nome del suo inizio.",
          "La fin d'une boucle (ISO 5807) ; elle porte le nom de son début."),
        loop_keys,
        "Schleifenende (SH-022, ISO 5807 „loop limit“, Ende): ein Rechteck mit beiden unteren Ecken abgeschnitten (45°).",
        T("Schleife", "Loop", "Bucle", "Ciclo", "Boucle"),
        [bp.poly([("User.C", "0"), ("Width-User.C", "0"), ("Width", "User.C"), ("Width", "Height"), ("0", "Height"), ("0", "User.C")])],
        user=loop_user))

    cl = BM("communication_link", "Communication link",
            T("Kommunikationsverbindung", "Communication link", "Enlace de comunicación", "Collegamento di comunicazione", "Liaison de communication"),
            T("Daten, die über eine Fernverbindung übertragen werden (ISO 5807).", "Data transferred over a telecommunication link (ISO 5807).",
              "Datos transferidos por un enlace de telecomunicación (ISO 5807).", "Dati trasferiti su un collegamento di telecomunicazione (ISO 5807).",
              "Données transmises par une liaison de télécommunication (ISO 5807)."),
            kw("Kommunikation, Verbindung, Übertragung, Fernverbindung, Blitz, Linie", "communication, link, transmission, telecommunication, lightning, line",
               "comunicación, enlace, transmisión, rayo, línea", "comunicazione, collegamento, trasmissione, fulmine, linea",
               "communication, liaison, transmission, éclair, ligne"),
            comment="Kommunikationsverbindung (SH-022, ISO 5807 „communication link“): eine 1D-Linie mit einem Blitz (Zickzack, der\n"
                    "mittlere Strich zurück) in der Mitte; reine Linie aus der Verbinder-Liste in der Farbe der Flusslinien, ohne\n"
                    "Spitzen.  Kein ObjType (eine Linie ist kein Hindernis), keine Verbindungspunkte (die Enden kleben).  Text über\n"
                    "der Linie.", style="Connector")
    cl.cells(BeginX=("5 mm", "0.2 in"), BeginY=("5 mm", "0.2 in"), EndX=("35 mm", "1.4 in"), EndY=("5 mm", "0.2 in"), Height="0 mm")
    for k2, v in c.CONN_LINES:
        cl.cell(k2, v)
    cl.cells(TxtWidth=("30 mm", "1.25 in"), TxtHeight=("8 mm", "0.3 in"), TxtPinX="Width*0.5", TxtPinY=("Height*0.5+7 mm", "Height*0.5+0.28 in"),
             TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5")
    cl.u("msvShapeCategories", q("Flowchart;Flow"))
    cl.u("Z", "3 mm", "0.12 in", "die halbe Breite des Blitzes")
    cl.u("Hz", "4 mm", "0.16 in", "die Höhe der Zacken")
    cl.geom([moveto("0", "Height*0.5"), lineto("Width*0.5-User.Z", "Height*0.5"), lineto("Width*0.5+User.Z*0.3", "Height*0.5+User.Hz"),
             lineto("Width*0.5-User.Z*0.3", "Height*0.5-User.Hz"), lineto("Width*0.5+User.Z", "Height*0.5"), lineto("Width", "Height*0.5")],
            nofill=True, comment="die Linie mit dem Blitz")
    ms.append(cl)

    # --- ANSI X3.5 and classic data processing
    ms.append(c.sym(
        "delay", "Delay",
        T("Verzögerung", "Delay", "Retraso", "Ritardo", "Délai"),
        T("Eine Wartezeit im Ablauf.", "A waiting time in the flow.", "Un tiempo de espera en el flujo.",
          "Un tempo di attesa nel flusso.", "Un temps d'attente dans le flux."),
        kw("Verzögerung, Warten, Wartezeit, D-Form, Pause", "delay, wait, waiting time, D shape, pause",
           "retraso, espera, forma D, pausa", "ritardo, attesa, forma D, pausa", "délai, attente, forme D, pause"),
        "Verzögerung (SH-022): die D-Form (links eckig, rechts ein Halbkreis über die ganze Höhe).",
        T("Verzögerung", "Delay", "Retraso", "Ritardo", "Délai"),
        [[moveto("0", "0"), lineto("Width-User.R", "0"),
          c.earcto("Width-User.R", "Height", "Width", "Height*0.5", "0 deg", "User.R*2/Height"),
          lineto("0", "Height"), lineto("0", "0")]],
        user=[("R", "MIN(Height*0.5,Width*0.5)", None, "der Halbmesser des Bogens rechts")],
        txt=(0.04, 0, 0.85, 1)))

    sort = c.inked(
        "sort", "Sort",
        T("Sortieren", "Sort", "Ordenar", "Ordinamento", "Tri"),
        T("Daten in eine Reihenfolge bringen (ANSI X3.5).", "Putting data in order (ANSI X3.5).",
          "Poner los datos en orden (ANSI X3.5).", "Mettere i dati in ordine (ANSI X3.5).",
          "Mettre les données en ordre (ANSI X3.5)."),
        kw("Sortieren, Ordnen, Reihenfolge, Raute", "sort, order, sequence, diamond", "ordenar, secuencia, rombo",
           "ordinare, sequenza, rombo", "trier, ordre, losange"),
        "Sortieren (SH-022, ANSI X3.5): die Raute mit der waagrechten Linie durch die Mitte (Ink).  Visios „Sortiervorgang 2“\n"
        "ist dieselbe Form und fehlt deshalb.",
        T("Sortieren", "Sort", "Ordenar", "Ordina", "Trier"),
        [c.DIAMOND], [c.sec([moveto("0", "Height*0.5"), lineto("Width", "Height*0.5")], nofill=True)],
        txt=(0.2, 0.5, 0.8, 0.85), conn=c.DIAMOND_CONN)
    ms.append(sort)

    ms.append(c.sym(
        "collate", "Collate",
        T("Mischen", "Collate", "Intercalar", "Fusione ordinata", "Interclassement"),
        T("Zwei oder mehr Datenbestände zu einem mischen und wieder trennen (ANSI X3.5).",
          "Merging two or more sets of data into one and separating them again (ANSI X3.5).",
          "Intercalar dos o más conjuntos de datos y volver a separarlos (ANSI X3.5).",
          "Fondere due o più insiemi di dati e separarli di nuovo (ANSI X3.5).",
          "Interclasser deux ensembles de données ou plus et les séparer à nouveau (ANSI X3.5)."),
        kw("Mischen, Sanduhr, Zusammenführen, Trennen", "collate, hourglass, merge, separate", "intercalar, reloj de arena",
           "fusione, clessidra", "interclassement, sablier"),
        "Mischen (SH-022, ANSI X3.5 „collate“; Visio: Sortierer): zwei Dreiecke Spitze an Spitze (Sanduhr), ein Umriss.",
        None, [bp.fpoly([(0, 1), (1, 1), (0.5, 0.5), (1, 0), (0, 0), (0.5, 0.5)])], size=(24, 24, 1.0, 1.0),
        conn=[("Width*0.5", "0", 0, 1), ("Width*0.75", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("Width*0.25", "Height*0.5", 1, 0)]))

    ms.append(c.sym(
        "merge", "Merge",
        T("Zusammenführen", "Merge", "Combinar", "Unione", "Fusion"),
        T("Zwei oder mehr Datenbestände zu einem zusammenführen (ANSI X3.5).", "Combining two or more sets of data into one (ANSI X3.5).",
          "Combinar dos o más conjuntos de datos en uno (ANSI X3.5).", "Unire due o più insiemi di dati in uno (ANSI X3.5).",
          "Réunir deux ensembles de données ou plus en un seul (ANSI X3.5)."),
        kw("Zusammenführen, Dreieck, Vereinigen, Mischen", "merge, triangle, combine, join", "combinar, triángulo, unir",
           "unire, triangolo, combinare", "fusionner, triangle, réunir"),
        "Zusammenführen (SH-022, ANSI X3.5): ein Dreieck mit der Spitze nach unten.",
        None,
        [tri_down()], size=(30, 24, 1.25, 1.0), txt=(0.15, 0.5, 0.85, 0.95),
        conn=[("Width*0.5", "0", 0, 1), ("Width*0.75", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("Width*0.25", "Height*0.5", 1, 0)]))

    ms.append(c.sym(
        "extract", "Extract",
        T("Trennen", "Extract", "Extraer", "Estrazione", "Extraction"),
        T("Einen Teil der Daten aus einem Bestand herausnehmen (ANSI X3.5).", "Taking part of the data out of a set (ANSI X3.5).",
          "Extraer una parte de los datos de un conjunto (ANSI X3.5).", "Estrarre una parte dei dati da un insieme (ANSI X3.5).",
          "Extraire une partie des données d'un ensemble (ANSI X3.5)."),
        kw("Trennen, Herausnehmen, Dreieck, Aufteilen", "extract, take out, triangle, split", "extraer, triángulo, dividir",
           "estrarre, triangolo, dividere", "extraire, triangle, diviser"),
        "Trennen (SH-022, ANSI X3.5 „extract“): ein Dreieck mit der Spitze nach oben.",
        None,
        [tri_up()], size=(30, 24, 1.25, 1.0), txt=(0.15, 0.05, 0.85, 0.5),
        conn=[("Width*0.5", "0", 0, 1), ("Width*0.75", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("Width*0.25", "Height*0.5", 1, 0)]))

    ms.append(c.inked(
        "offline_storage", "Offline storage",
        T("Offlinespeicher", "Offline storage", "Almacenamiento sin conexión", "Archivio offline", "Stockage hors ligne"),
        T("Daten, die außerhalb des Systems abgelegt sind (ANSI X3.5).", "Data stored outside the system (ANSI X3.5).",
          "Datos almacenados fuera del sistema (ANSI X3.5).", "Dati archiviati fuori dal sistema (ANSI X3.5).",
          "Données stockées hors du système (ANSI X3.5)."),
        kw("Offline, Ablage, Archiv, Speicher, Dreieck", "offline, storage, archive, file, triangle", "sin conexión, archivo, triángulo",
           "offline, archivio, triangolo", "hors ligne, archive, triangle"),
        "Offlinespeicher (SH-022, ANSI X3.5): das Dreieck mit der Spitze nach unten und dem Querstrich nahe der Spitze (Ink).",
        T("Ablage", "Storage", "Archivo", "Archivio", "Archive"),
        [tri_down()], [c.sec([moveto("Width*0.4", "Height*0.2"), lineto("Width*0.6", "Height*0.2")], nofill=True)],
        size=(30, 24, 1.25, 1.0), txt=(0.15, 0.5, 0.85, 0.95),
        conn=[("Width*0.5", "0", 0, 1), ("Width*0.75", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("Width*0.25", "Height*0.5", 1, 0)]))

    # card deck: three punched cards (corner cut top left), the two behind as the strips that show
    card = [("0", "0"), ("Width-2*User.D", "0"), ("Width-2*User.D", "Height-2*User.D"), ("User.C", "Height-2*User.D"),
            ("0", "Height-2*User.D-User.C")]
    ms.append(c.sym(
        "card_deck", "Card deck",
        T("Kartenstapel", "Card deck", "Mazo de tarjetas", "Pacco di schede", "Paquet de cartes"),
        T("Ein Stapel Lochkarten (ANSI X3.5).", "A deck of punched cards (ANSI X3.5).", "Un mazo de tarjetas perforadas (ANSI X3.5).",
          "Un pacco di schede perforate (ANSI X3.5).", "Un paquet de cartes perforées (ANSI X3.5)."),
        kw("Kartenstapel, Lochkarte, Karte, Stapel, Datenträger", "card deck, punched card, card, deck, medium",
           "mazo, tarjeta perforada, soporte", "pacco, scheda perforata, supporto", "paquet, carte perforée, support"),
        "Kartenstapel (SH-022, ANSI X3.5): drei Lochkarten (Ecke oben links abgeschnitten) versetzt hintereinander; die\n"
        "hinteren nur als sichtbare Streifen mit Fuge (Designs ohne Shape-Linien), ein Umriss je Fläche.",
        T("Karten", "Cards", "Tarjetas", "Schede", "Cartes"),
        [bp.poly([("2*User.D+User.C", "Height"), ("Width", "Height"), ("Width", "2*User.D"), ("Width-User.D+User.G", "2*User.D"),
                  ("Width-User.D+User.G", "Height-User.D+User.G"), ("User.D+User.C+User.G*0.5", "Height-User.D+User.G")]),
         bp.poly([("User.D+User.C", "Height-User.D"), ("Width-User.D", "Height-User.D"), ("Width-User.D", "User.D"),
                  ("Width-2*User.D+User.G", "User.D"), ("Width-2*User.D+User.G", "Height-2*User.D+User.G"),
                  ("User.C+User.G*0.5", "Height-2*User.D+User.G")]),
         bp.poly(card)],
        user=[("D", "MIN(3 mm,Height*0.12)", "MIN(0.12 in,Height*0.12)", "der Versatz der Karten"),
              ("C", "MIN(5 mm,Height*0.25)", "MIN(0.2 in,Height*0.25)", "die abgeschnittene Ecke"),
              ("G", "0.8 mm", "0.03 in", "die Fuge")],
        txt=(0, 0, 0.85, 0.75)))

    # card file: the front card with two cards behind it, offset straight up (only their strips)
    ms.append(c.sym(
        "card_file", "Card file",
        T("Kartendatei", "Card file", "Archivo de tarjetas", "Archivio di schede", "Fichier de cartes"),
        T("Eine Datei aus Lochkarten (ANSI X3.5).", "A file of punched cards (ANSI X3.5).", "Un archivo de tarjetas perforadas (ANSI X3.5).",
          "Un archivio di schede perforate (ANSI X3.5).", "Un fichier de cartes perforées (ANSI X3.5)."),
        kw("Kartendatei, Lochkarte, Datei, Kartei, Datenträger", "card file, punched card, file, medium", "archivo de tarjetas, tarjeta perforada, soporte",
           "archivio di schede, scheda perforata, supporto", "fichier de cartes, carte perforée, support"),
        "Kartendatei (SH-022, ANSI X3.5 „card file“; Deutung): die Lochkarte mit zwei Karten dahinter, gerade nach oben\n"
        "versetzt; die hinteren nur als sichtbare Streifen mit Fuge (Designs ohne Shape-Linien).  Der Kartenstapel daneben\n"
        "versetzt schräg.",
        T("Datei", "File", "Archivo", "Archivio", "Fichier"),
        [bp.poly([("0", "Height-User.D-User.C+User.G"), ("User.C", "Height-User.D+User.G"), ("Width", "Height-User.D+User.G"), ("Width", "Height"),
                  ("User.C", "Height"), ("0", "Height-User.C")]),
         bp.poly([("0", "Height-2*User.D-User.C+User.G"), ("User.C", "Height-2*User.D+User.G"), ("Width", "Height-2*User.D+User.G"),
                  ("Width", "Height-User.D"), ("User.C", "Height-User.D"), ("0", "Height-User.D-User.C")]),
         bp.poly([("0", "0"), ("Width", "0"), ("Width", "Height-2*User.D"), ("User.C", "Height-2*User.D"), ("0", "Height-2*User.D-User.C")])],
        user=[("D", "MIN(3 mm,Height*0.12)", "MIN(0.12 in,Height*0.12)", "der Versatz der Karten"),
              ("C", "MIN(5 mm,Height*0.25)", "MIN(0.2 in,Height*0.25)", "die abgeschnittene Ecke"),
              ("G", "0.8 mm", "0.03 in", "die Fuge")],
        txt=(0, 0, 1, 0.75)))

    r, d = "Sheet.1!User.R", "2*Sheet.1!User.R/Height"
    ms.append(c.inked(
        "drum_storage", "Drum storage",
        T("Trommelspeicher", "Drum storage", "Almacenamiento en tambor", "Memoria a tamburo", "Mémoire à tambour"),
        T("Daten auf einem Magnettrommelspeicher (ANSI X3.5).", "Data on magnetic drum storage (ANSI X3.5).",
          "Datos en un almacenamiento de tambor magnético (ANSI X3.5).", "Dati su una memoria a tamburo magnetico (ANSI X3.5).",
          "Données sur une mémoire à tambour magnétique (ANSI X3.5)."),
        kw("Trommel, Trommelspeicher, Zylinder, Speicher, Magnettrommel", "drum, drum storage, cylinder, storage, magnetic drum",
           "tambor, cilindro, almacenamiento, tambor magnético", "tamburo, cilindro, memoria, tamburo magnetico",
           "tambour, cylindre, mémoire, tambour magnétique"),
        "Trommelspeicher (SH-022, ANSI X3.5 „magnetic drum“): ein liegender Zylinder, die sichtbare Stirnfläche rechts als Ink.\n"
        "Dieselbe Form wie die Datenbank (ISO 5807, Speicher mit direktem Zugriff), eigener Name wie bei Visio.",
        T("Trommel", "Drum", "Tambor", "Tamburo", "Tambour"),
        [[moveto(r, "0"), lineto(f"Width-{r}", "0"), earcto(f"Width-{r}", "Height", "Width", "Height*0.5", "0 deg", d),
          lineto(r, "Height"), earcto(r, "0", "0", "Height*0.5", "0 deg", d)]],
        [c.sec([moveto(f"Width-{r}", "Height"), earcto(f"Width-{r}", "0", f"Width-2*{r}", "Height*0.5", "0 deg", d)], nofill=True)],
        txt=(0.05, 0, 0.78, 1),
        user=[("R", "MIN(Width*0.15,Height*0.25)", None, "die waagrechte Halbachse der Ellipsen an den Enden")]))

    s = "User.S"
    six = [(k + 0.5) / 6 for k in range(6)]
    film_keys = kw("Mikroform, Mikrofilm, Mikrofiche, Film, Datenträger", "microform, microfilm, microfiche, film, medium",
                   "microforma, microfilme, microficha, película, soporte", "microforma, microfilm, microscheda, pellicola, supporto",
                   "microforme, microfilm, microfiche, film, support")
    hole_user = [("S", "MIN(1.6 mm,Height*0.08)", "MIN(0.06 in,Height*0.08)", "die Größe der Perforationslöcher")]
    ms.append(c.sym(
        "microform", "Microform",
        T("Mikroform", "Microform", "Microforma", "Microforma", "Microforme"),
        T("Daten auf Mikrofilm oder Mikrofiche.", "Data on microfilm or microfiche.", "Datos en microfilme o microficha.",
          "Dati su microfilm o microscheda.", "Données sur microfilm ou microfiche."),
        film_keys,
        "Mikroform (SH-022, eigene Darstellung): ein Filmstreifen, das Rechteck mit je einer Reihe Perforationslöcher oben\n"
        "und unten (Löcher, sichtbar in jedem Design).",
        T("Mikrofilm", "Microfilm", "Microfilme", "Microfilm", "Microfilm"),
        [c.RECT] + holes(six, f"{s}*0.6", s) + holes(six, f"Height-{s}*1.6", s), txt=(0, 0.15, 1, 0.85), user=hole_user))
    ms.append(c.sym(
        "microform_storage", "Microform storage",
        T("Mikroformspeicher", "Microform storage", "Almacenamiento en microforma", "Archivio su microforma", "Stockage sur microforme"),
        T("Daten, die auf Mikrofilm abgelegt sind.", "Data stored on microfilm.", "Datos almacenados en microfilme.",
          "Dati archiviati su microfilm.", "Données stockées sur microfilm."),
        film_keys,
        "Mikroformspeicher (SH-022, eigene Darstellung): gespeicherte Daten nach ISO 5807 (beide Seiten nach links gewölbt)\n"
        "mit den Perforationslöchern der Mikroform oben und unten.",
        T("Filmarchiv", "Film archive", "Archivo de película", "Archivio film", "Archives film"),
        [[moveto("Width*0.15", "0"), lineto("Width", "0"), earcto("Width", "Height", "Width*0.85", "Height*0.5", "0 deg", "Width*0.3/Height"),
          lineto("Width*0.15", "Height"), earcto("Width*0.15", "0", "0", "Height*0.5", "0 deg", "Width*0.3/Height")]]
        + holes([0.25, 0.38, 0.51, 0.64, 0.77], f"{s}*0.6", s) + holes([0.25, 0.38, 0.51, 0.64, 0.77], f"Height-{s}*1.6", s),
        txt=(0.1, 0.15, 0.85, 0.85), user=hole_user,
        conn=[("Width*0.55", "0", 0, 1), ("Width*0.85", "Height*0.5", -1, 0), ("Width*0.55", "Height", 0, -1), ("0", "Height*0.5", 1, 0)]))
    b, bs, g = "Sheet.1!User.B", "Sheet.1!User.B*0.4", "Sheet.1!User.G"
    top = f"Height-{g}"
    ms.append(c.inked(
        "microform_processing", "Microform processing",
        T("Mikroformverarbeitung", "Microform processing", "Procesamiento de microforma", "Elaborazione di microforme", "Traitement de microformes"),
        T("Ein Arbeitsschritt, der Mikrofilm erzeugt oder liest.", "A step that produces or reads microfilm.", "Un paso que produce o lee microfilme.",
          "Una fase che produce o legge microfilm.", "Une étape qui produit ou lit du microfilm."),
        film_keys,
        "Mikroformverarbeitung (SH-022, eigene Darstellung): das Rechteck der Verarbeitung mit einem Filmband oben (Ink, die\n"
        "Fenster als Löcher), mit einer schmalen Fuge zum Rand, damit es in Designs ohne Shape-Linien auf der Fläche bleibt.",
        T("Verfilmung", "Filming", "Filmación", "Microfilmatura", "Microfilmage"),
        [c.RECT],
        [bp.poly([(g, f"{top}-{b}"), (f"Width-{g}", f"{top}-{b}"), (f"Width-{g}", top), (g, top)])]
        + holes(six, f"{top}-{b}*0.5-{bs}*0.5", bs),
        txt=(0, 0, 1, 0.72), user=[("B", "MIN(5 mm,Height*0.22)", "MIN(0.2 in,Height*0.22)", "die Höhe des Filmbands"),
                                   ("G", "0.8 mm", "0.03 in", "die Fuge zwischen Rand und Filmband")]))

    def junction(file, nameu, names, prompts, keys, comment, angle):
        arm = [c.sec([moveto(f"Width*0.5+Width*0.5*COS({angle})", f"Height*0.5+Height*0.5*SIN({angle})"),
                      lineto(f"Width*0.5-Width*0.5*COS({angle})", f"Height*0.5-Height*0.5*SIN({angle})"),
                      moveto(f"Width*0.5-Width*0.5*SIN({angle})", f"Height*0.5+Height*0.5*COS({angle})"),
                      lineto(f"Width*0.5+Width*0.5*SIN({angle})", f"Height*0.5-Height*0.5*COS({angle})")], nofill=True)]
        m = c.inked(file, nameu, names, prompts, keys, comment, None,
                    [[ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")]], arm, size=(15, 15, 0.625, 0.625))
        m.cell("HideText", "TRUE")
        return m

    ms.append(junction(
        "summing_junction", "Summing junction",
        T("Summierverbindung", "Summing junction", "Unión de suma", "Giunzione di somma", "Jonction de sommation"),
        T("Mehrere Zweige laufen zusammen (Kreis mit Kreuz).", "Several branches come together (circle with a cross).",
          "Varias ramas se unen (círculo con aspa).", "Più rami si uniscono (cerchio con croce).",
          "Plusieurs branches se rejoignent (cercle avec une croix)."),
        kw("Summieren, Verbindung, Zusammenfluss, Kreis, Kreuz", "summing, junction, confluence, circle, cross",
           "suma, unión, círculo, aspa", "somma, giunzione, cerchio, croce", "sommation, jonction, cercle, croix"),
        "Summierverbindung (SH-022): ein Kreis mit einem Schrägkreuz (×) bis an den Rand (Ink).", "45 deg"))
    ms.append(junction(
        "or_junction", "Or",
        T("Oder", "Or", "O", "Oppure", "Ou"),
        T("Eine Oder-Verknüpfung von Zweigen (Kreis mit Plus).", "An OR of branches (circle with a plus).",
          "Una O de ramas (círculo con signo más).", "Un OR di rami (cerchio con più).", "Un OU de branches (cercle avec un plus)."),
        kw("Oder, Verknüpfung, Kreis, Plus, Logik", "or, junction, circle, plus, logic", "o, unión, círculo, más, lógica",
           "oppure, giunzione, cerchio, più, logica", "ou, jonction, cercle, plus, logique"),
        "Oder (SH-022): ein Kreis mit einem Kreuz (+) bis an den Rand (Ink).", "0 deg"))

    # --- IDEF3 junction boxes
    jkeys = kw("Verknüpfung, IDEF3, UND, ODER, XOR, Verzweigung, synchron", "junction, IDEF3, AND, OR, XOR, branch, synchronous",
               "unión, IDEF3, Y, O, XOR, rama, síncrono", "giunzione, IDEF3, AND, OR, XOR, ramo, sincrono",
               "jonction, IDEF3, ET, OU, XOR, branche, synchrone")

    def jprompt(de, en, es, it, fr):
        return T(de + "; Art und synchron wählen Sie im Kontextmenü.", en + "; choose the kind and synchronous in the context menu.",
                 es + "; elija el tipo y síncrono en el menú contextual.", it + "; scegli il tipo e sincrono nel menu contestuale.",
                 fr + " ; choisissez le type et synchrone dans le menu contextuel.")

    jhead = ("ein schmaler Kasten mit dem Zeichen der Art als Ink-Linien\n"
             "(keine Textzeichen, gleich in jedem Design): & (UND), O (ODER), X (XOR); synchron mit einer zweiten Linie innen an\n"
             "den langen Seiten (Doppelstrich; nicht bei XOR, dort ist der Schalter gesperrt).  Art (Typwahl) und synchron\n"
             "(Schalter) im Kontextmenü, Text darunter.  Die Form des & ist eigene Darstellung.")
    ms.append(junction_box(
        "xor_junction", "XOR junction",
        T("XOR-Verknüpfung", "XOR junction", "Unión XOR", "Giunzione XOR", "Jonction XOR"),
        jprompt("Eine ausschließende Verzweigung im IDEF3-Prozessschema, waagrecht für Abläufe von oben nach unten",
                "An exclusive junction in an IDEF3 process schematic, horizontal for flows from top to bottom",
                "Una unión exclusiva en un esquema de proceso IDEF3, horizontal para flujos de arriba abajo",
                "Una giunzione esclusiva in uno schema di processo IDEF3, orizzontale per flussi dall'alto in basso",
                "Une jonction exclusive dans un schéma de processus IDEF3, horizontale pour les flux de haut en bas"),
        jkeys,
        "XOR-Verknüpfung (SH-022, IDEF3 nach KBSI, „junction box“; Visio: Ausschließendes ODER (XOR)): waagrecht,\n" + jhead,
        False, 2))
    ms.append(junction_box(
        "xor_junction_vertical", "XOR junction, vertical",
        T("XOR-Verknüpfung senkrecht", "XOR junction, vertical", "Unión XOR vertical", "Giunzione XOR verticale", "Jonction XOR verticale"),
        jprompt("Eine ausschließende Verzweigung im IDEF3-Prozessschema, senkrecht für Abläufe von links nach rechts",
                "An exclusive junction in an IDEF3 process schematic, vertical for flows from left to right",
                "Una unión exclusiva en un esquema de proceso IDEF3, vertical para flujos de izquierda a derecha",
                "Una giunzione esclusiva in uno schema di processo IDEF3, verticale per flussi da sinistra a destra",
                "Une jonction exclusive dans un schéma de processus IDEF3, verticale pour les flux de gauche à droite"),
        jkeys,
        "XOR-Verknüpfung senkrecht (SH-022, IDEF3 nach KBSI, „junction box“; Visio: Vertikales XOR): senkrecht,\n" + jhead,
        True, 2))
    ms.append(junction_box(
        "and_junction_vertical", "AND junction, vertical",
        T("UND-Verknüpfung senkrecht", "AND junction, vertical", "Unión Y vertical", "Giunzione AND verticale", "Jonction ET verticale"),
        jprompt("Eine Verzweigung im IDEF3-Prozessschema, nach der alle Zweige laufen, senkrecht für Abläufe von links nach rechts",
                "A junction in an IDEF3 process schematic after which all branches run, vertical for flows from left to right",
                "Una unión en un esquema de proceso IDEF3 tras la que corren todas las ramas, vertical para flujos de izquierda a derecha",
                "Una giunzione in uno schema di processo IDEF3 dopo la quale corrono tutti i rami, verticale per flussi da sinistra a destra",
                "Une jonction dans un schéma de processus IDEF3 après laquelle toutes les branches s'exécutent, verticale pour les flux de "
                "gauche à droite"),
        jkeys,
        "UND-Verknüpfung senkrecht (SH-022, IDEF3 nach KBSI, „junction box“; Visio: Vertikales P-UND, P als parallel\n"
        "gedeutet): senkrecht, " + jhead,
        True, 0))

    # --- the rest, generic in the NetLab style
    ms.append(c.sym(
        "duplicate", "Duplicate",
        T("Duplizieren", "Duplicate", "Duplicar", "Duplicazione", "Duplication"),
        T("Daten oder Belege vervielfältigen.", "Duplicating data or documents.", "Duplicar datos o documentos.",
          "Duplicare dati o documenti.", "Dupliquer des données ou des pièces."),
        kw("Duplizieren, Kopie, vervielfältigen, zwei Kreise", "duplicate, copy, replicate, two circles", "duplicar, copia, réplica, dos círculos",
           "duplicare, copia, replica, due cerchi", "dupliquer, copie, réplique, deux cercles"),
        "Duplizieren (SH-022, eigene Darstellung): zwei Kreise hintereinander wie gestapelte Kopien; der hintere nach rechts\n"
        "oben versetzt, nur seine sichtbare Sichel mit Fuge (Designs ohne Shape-Linien), ein Umriss je Fläche.",
        T("Kopie", "Copy", "Copia", "Copia", "Copie"),
        [crescent(), [ellipse("Width*0.42", "Height*0.42", "Width*0.42", "Height*0.42")]], size=(30, 30, 1.25, 1.25),
        txt=(0.1, 0.12, 0.74, 0.72),
        conn=fconn([(0.42, 0, 0, 1), (1, 0.58, -1, 0), (0.58, 1, 0, -1), (0, 0.42, 1, 0)])))

    ms.append(c.inked(
        "data_output", "Data output",
        T("Ausgabe", "Data output", "Salida de datos", "Output dati", "Sortie de données"),
        T("Daten, die der Ablauf an einen Empfänger ausgibt.", "Data the flow hands out to a recipient.",
          "Datos que el flujo entrega a un destinatario.", "Dati che il flusso consegna a un destinatario.",
          "Données que le flux remet à un destinataire."),
        kw("Ausgabe, Daten, Empfänger, Export, Parallelogramm, Pfeil", "output, data, recipient, export, parallelogram, arrow",
           "salida, datos, destinatario, exportar, paralelogramo", "output, dati, destinatario, esportazione, parallelogramma",
           "sortie, données, destinataire, export, parallélogramme"),
        "Ausgabe (SH-022, eigene Darstellung, anders als der SDL-Ausgang): das Parallelogramm der Daten nach ISO 5807 mit\n"
        "einem kleinen Blockpfeil nach rechts unten rechts (Ink), der die Richtung nach außen zeigt.",
        T("Ausgabe", "Output", "Salida", "Output", "Sortie"),
        [bp.fpoly([(0, 0), (0.8333, 0), (1, 1), (0.1667, 1)])],
        [bp.fpoly([(0.56, 0.18), (0.7, 0.18), (0.7, 0.12), (0.8, 0.22), (0.7, 0.32), (0.7, 0.26), (0.56, 0.26)])],
        txt=(0.12, 0.32, 0.88, 0.95),
        conn=fconn([(0.5, 0, 0, 1), (0.9167, 0.5, -1, 0), (0.5, 1, 0, -1), (0.0833, 0.5, 1, 0)])))

    p, w = "User.P", "User.Wave"
    ms.append(c.sym(
        "feedback", "Feedback",
        T("Rückmeldung", "Feedback", "Retroalimentación", "Feedback", "Rétroaction"),
        T("Eine Rückmeldung an einen früheren Schritt, als Fahne.", "Feedback to an earlier step, as a flag.",
          "Una respuesta a un paso anterior, como bandera.", "Un riscontro a una fase precedente, come bandiera.",
          "Un retour vers une étape antérieure, sous forme de drapeau."),
        kw("Rückmeldung, Feedback, Fahne, Hinweis, Rückkopplung", "feedback, flag, response, notice, loop",
           "retroalimentación, bandera, respuesta, aviso", "feedback, bandiera, riscontro, avviso", "rétroaction, drapeau, retour, avis"),
        "Rückmeldung (SH-022, eigene Darstellung; Visio: Feedback): eine Fahne am Mast; das Tuch mit gleichlaufenden Wellen\n"
        "oben und unten wie der Lochstreifen; Mast und Tuch zwei Flächen nebeneinander.  Anders als Benutzerdefiniert 3 der\n"
        "Flussdiagramm-Shapes (Rechteck mit Kerbe).",
        T("Rückmeldung", "Feedback", "Respuesta", "Feedback", "Retour"),
        [bp.poly([("0", "0"), (p, "0"), (p, "Height"), ("0", "Height")]),
         wave_band(p, "Width", "Height*0.3", f"Height-{w}", w)],
        txt=(0.06, 0.38, 1, 0.9),
        user=[("P", "MIN(1.5 mm,Width*0.06)", "MIN(0.06 in,Width*0.06)", "die Dicke des Masts"),
              ("Wave", "Height*0.08", None, "die Auslenkung der Wellen des Tuchs")],
        conn=[(f"({p}+Width)*0.5", "Height*0.3", 0, 1), ("Width", f"(Height*0.3+Height-{w})*0.5", -1, 0), (f"({p}+Width)*0.5", f"Height-{w}", 0, -1),
              ("0", "Height*0.5", 1, 0)]))

    hh, u = 0.25, 0.1333
    ms.append(below(
        "improvement", "Improvement",
        T("Verbesserung", "Improvement", "Mejora", "Miglioramento", "Amélioration"),
        T("Eine Verbesserung, die in den Ablauf zurückgeführt wird (Rückführpfeil).", "An improvement fed back into the flow (return arrow).",
          "Una mejora que se reintroduce en el flujo (flecha de retorno).", "Un miglioramento che rientra nel flusso (freccia di ritorno).",
          "Une amélioration réinjectée dans le flux (flèche de retour)."),
        kw("Verbesserung, Rückführung, Pfeil, Kreislauf, KVP", "improvement, feedback loop, arrow, cycle, continuous improvement",
           "mejora, retorno, flecha, ciclo", "miglioramento, ritorno, freccia, ciclo", "amélioration, retour, flèche, cycle"),
        "Verbesserung (SH-022, eigene Darstellung): ein Rückführpfeil als Fläche (eckig): oben nach rechts, rechts nach unten\n"
        "und unten zurück nach links mit der Spitze (doppelt so hoch wie der Schaft); Text darunter (in der Schleife stünde\n"
        "er in Designs ohne Shape-Linien weiß auf der Seite).",
        None, (36, 24, 1.5, 1.0),
        [bp.fpoly([(0, 0.2), (hh, 0.4), (hh, 0.3), (1 - u, 0.3), (1 - u, 0.8), (0, 0.8), (0, 1), (1, 1), (1, 0.1), (hh, 0.1), (hh, 0)])],
        conn=fconn([(0.6, 0.1, 0, 1), (1, 0.55, -1, 0), (0.5, 1, 0, -1), (0, 0.2, 1, 0), (0, 0.9, 1, 0)])))

    bkeys = ("Zweig, Sprung, Pfeil", "branch, jump, arrow", "rama, salto, flecha", "ramo, salto, freccia", "branche, saut, flèche")
    ms.append(below(
        "branch_return", "Branch with return",
        T("Zweig mit Rückkehr", "Branch with return", "Rama con retorno", "Ramo con ritorno", "Branche avec retour"),
        T("Ein Sprung an eine andere Stelle, von der der Ablauf zurückkehrt.", "A jump to another place from which the flow returns.",
          "Un salto a otro lugar desde el que el flujo vuelve.", "Un salto a un altro punto da cui il flusso ritorna.",
          "Un saut vers un autre endroit d'où le flux revient."),
        kw(bkeys[0] + ", Rückkehr, Aufruf", bkeys[1] + ", return, call", bkeys[2] + ", retorno, llamada", bkeys[3] + ", ritorno, chiamata",
           bkeys[4] + ", retour, appel"),
        "Zweig mit Rückkehr (SH-022, eigene Darstellung; Visio: Zweig: Rückkehr): zwei Blockpfeile übereinander, oben nach\n"
        "rechts, unten zurück nach links (Spitze doppelt so hoch wie der Schaft); Text darunter.",
        None, (36, 24, 1.5, 1.0),
        [bp.fpoly([(0, 0.62), (0.65, 0.62), (0.65, 0.52), (1, 0.72), (0.65, 0.92), (0.65, 0.82), (0, 0.82)]),
         bp.fpoly([(1, 0.18), (0.35, 0.18), (0.35, 0.08), (0, 0.28), (0.35, 0.48), (0.35, 0.38), (1, 0.38)])],
        conn=fconn([(0.5, 0.18, 0, 1), (1, 0.72, -1, 0), (0.5, 0.82, 0, -1), (0, 0.28, 1, 0), (0, 0.72, 1, 0), (1, 0.28, -1, 0)])))
    ms.append(below(
        "branch_no_return", "Branch without return",
        T("Zweig ohne Rückkehr", "Branch without return", "Rama sin retorno", "Ramo senza ritorno", "Branche sans retour"),
        T("Ein Sprung an eine andere Stelle ohne Rückkehr.", "A jump to another place without return.", "Un salto a otro lugar sin retorno.",
          "Un salto a un altro punto senza ritorno.", "Un saut vers un autre endroit sans retour."),
        kw(bkeys[0] + ", ohne Rückkehr", bkeys[1] + ", no return, go to", bkeys[2] + ", sin retorno", bkeys[3] + ", senza ritorno",
           bkeys[4] + ", sans retour"),
        "Zweig ohne Rückkehr (SH-022, eigene Darstellung; Visio: Zweig: ohne Rückkehr): ein Blockpfeil nach rechts (Spitze\n"
        "doppelt so hoch wie der Schaft); Text darunter.",
        None, (36, 24, 1.5, 1.0),
        [bp.fpoly([(0, 0.3), (0.6, 0.3), (0.6, 0.1), (1, 0.5), (0.6, 0.9), (0.6, 0.7), (0, 0.7)])],
        conn=fconn([(0.3, 0.3, 0, 1), (1, 0.5, -1, 0), (0.3, 0.7, 0, -1), (0, 0.5, 1, 0)])))

    ms.append(below(
        "interrupt", "Interrupt",
        T("Unterbrechung", "Interrupt", "Interrupción", "Interruzione", "Interruption"),
        T("Eine Unterbrechung des Ablaufs von außen.", "An interruption of the flow from outside.", "Una interrupción del flujo desde fuera.",
          "Un'interruzione del flusso dall'esterno.", "Une interruption du flux depuis l'extérieur."),
        kw("Unterbrechung, Interrupt, Blitz, Störung, Ereignis", "interrupt, interruption, lightning, disruption, event",
           "interrupción, rayo, perturbación, evento", "interruzione, fulmine, disturbo, evento", "interruption, éclair, perturbation, événement"),
        "Unterbrechung (SH-022, eigene Darstellung): ein Blitz als Fläche, Text darunter.",
        None, (15, 25, 0.6, 1.0),
        [bp.fpoly([(0.4, 1), (0.85, 1), (0.58, 0.62), (0.85, 0.62), (0.18, 0), (0.4, 0.44), (0.15, 0.44)])],
        conn=fconn([(0.18, 0, 0, 1), (0.85, 0.62, -1, 0), (0.625, 1, 0, -1), (0.15, 0.44, 1, 0)])))

    ms.append(c.sym(
        "external_control", "External control",
        T("Externe Steuerung", "External control", "Control externo", "Controllo esterno", "Contrôle externe"),
        T("Ein Einfluss von außen, der den Ablauf steuert.", "An influence from outside that controls the flow.",
          "Una influencia externa que controla el flujo.", "Un'influenza esterna che controlla il flusso.",
          "Une influence extérieure qui pilote le flux."),
        kw("Steuerung, extern, Einfluss, Vorgabe, Kerbe", "control, external, influence, constraint, notch", "control, externo, influencia, restricción",
           "controllo, esterno, influenza, vincolo", "contrôle, externe, influence, contrainte"),
        "Externe Steuerung (SH-022, eigene Darstellung; Visio: Externes Steuerelement): ein Rechteck mit einer V-Kerbe in der\n"
        "Oberkante, in die die Steuerung von oben kommt; der obere Verbindungspunkt in der Spitze der Kerbe.",
        T("Steuerung", "Control", "Control", "Controllo", "Contrôle"),
        [bp.fpoly([(0, 0), (1, 0), (1, 1), (0.62, 1), (0.5, 0.7), (0.38, 1), (0, 1)])], txt=(0, 0, 1, 0.7),
        conn=fconn([(0.5, 0, 0, 1), (1, 0.5, -1, 0), (0.5, 0.7, 0, -1), (0, 0.5, 1, 0)])))

    ms.append(c.sym(
        "ellipse", "Ellipse",
        T("Ellipse", "Ellipse", "Elipse", "Ellisse", "Ellipse"),
        T("Eine Ellipse, etwa für einen Zustand oder ein Ereignis.", "An ellipse, for instance for a state or an event.",
          "Una elipse, por ejemplo para un estado o un evento.", "Un'ellisse, ad esempio per uno stato o un evento.",
          "Une ellipse, par exemple pour un état ou un événement."),
        kw("Ellipse, Oval, Zustand, Ereignis", "ellipse, oval, state, event", "elipse, óvalo, estado, evento", "ellisse, ovale, stato, evento",
           "ellipse, ovale, état, événement"),
        "Ellipse (SH-022, generisch).",
        None, [[ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")]], txt=(0.12, 0.12, 0.88, 0.88)))

    fkeys = kw("Rechteck, Rahmen, Kasten, hervorgehoben", "rectangle, frame, box, highlighted", "rectángulo, marco, cuadro, destacado",
               "rettangolo, cornice, riquadro, evidenziato", "rectangle, cadre, boîte, mis en évidence")
    for file, nameu, num, inset, inset_us, pde, pen, pes, pit, pfr, cmt in (
            ("framed_rectangle", "Framed rectangle", "", "1.5 mm", "0.06 in",
             "Ein Kasten mit einem inneren Rahmen, etwa für einen hervorgehobenen Schritt.",
             "A box with an inner frame, for instance for a highlighted step.",
             "Un cuadro con un marco interior, por ejemplo para un paso destacado.",
             "Un riquadro con una cornice interna, ad esempio per una fase evidenziata.",
             "Une boîte avec un cadre intérieur, par exemple pour une étape mise en évidence.",
             "Rechteck mit Rahmen (SH-022, generisch): ein Rechteck mit einer Innenlinie 1,5 mm vom Rand (Ink)."),
            ("framed_rectangle_2", "Framed rectangle 2", " 2", "4 mm", "0.16 in",
             "Ein Kasten mit einem breiten inneren Rahmen.", "A box with a wide inner frame.", "Un cuadro con un marco interior ancho.",
             "Un riquadro con un'ampia cornice interna.", "Une boîte avec un large cadre intérieur.",
             "Rechteck mit Rahmen 2 (SH-022, generisch; Visio: Rechteck mit Rahmen.10): die Innenlinie 4 mm vom Rand (Ink),\n"
             "ein breiterer Rahmen.")):
        f = "Sheet.1!User.F"
        ms.append(c.inked(
            file, nameu,
            T("Rechteck mit Rahmen" + num, "Framed rectangle" + num, "Rectángulo con marco" + num, "Rettangolo con cornice" + num,
              "Rectangle encadré" + num),
            T(pde, pen, pes, pit, pfr), fkeys, cmt, None, [c.RECT],
            [c.sec(bp.rect(f, f, f"Width-{f}", f"Height-{f}"), nofill=True)],
            user=[("F", f"MIN({inset},Width*0.2,Height*0.2)", f"MIN({inset_us},Width*0.2,Height*0.2)", "der Abstand der Innenlinie vom Rand")]))

    ms.append(c.sym(
        "open_rectangle", "Open rectangle",
        T("Offenes Rechteck", "Open rectangle", "Rectángulo abierto", "Rettangolo aperto", "Rectangle ouvert"),
        T("Ein Rechteck, das rechts offen ist, etwa für eine Anmerkung.", "A rectangle open on the right, for instance for an annotation.",
          "Un rectángulo abierto por la derecha, por ejemplo para una anotación.", "Un rettangolo aperto a destra, ad esempio per un'annotazione.",
          "Un rectangle ouvert à droite, par exemple pour une annotation."),
        kw("Rechteck, offen, Anmerkung, Klammer", "rectangle, open, annotation, bracket", "rectángulo, abierto, anotación, corchete",
           "rettangolo, aperto, annotazione, parentesi", "rectangle, ouvert, annotation, crochet"),
        "Offenes Rechteck (SH-022, generisch): ein Rechteck ohne rechte Seite; die Fläche ohne Umriss, der Umriss als eigener\n"
        "Abschnitt ohne Füllung.",
        None,
        [c.sec(c.RECT, noline=True), c.sec([moveto("Width", "Height"), lineto("0", "Height"), lineto("0", "0"), lineto("Width", "0")], nofill=True)]))

    sv = c.sym(
        "start_variable", "Start (variable)",
        T("Start (variabel)", "Start (variable)", "Inicio (variable)", "Inizio (variabile)", "Début (variable)"),
        T("Anfang oder Ende des Ablaufs mit einstellbarem Eckenradius. Der gelbe Steuerpunkt ändert den Radius.",
          "Start or end of the flow with an adjustable corner radius. The yellow control handle changes the radius.",
          "Inicio o fin del flujo con radio de esquina ajustable. El controlador amarillo cambia el radio.",
          "Inizio o fine del flusso con raggio degli angoli regolabile. La maniglia gialla cambia il raggio.",
          "Début ou fin du flux avec un rayon d'angle réglable. La poignée jaune modifie le rayon."),
        kw("Start, Ende, variabel, Eckenradius, abgerundet", "start, end, variable, corner radius, rounded", "inicio, fin, variable, radio, redondeado",
           "inizio, fine, variabile, raggio, arrotondato", "début, fin, variable, rayon, arrondi"),
        "Start (variabel) (SH-022, generisch): ein Rechteck mit runden Ecken (Bögen, der Name verlangt sie); der Radius am\n"
        "Steuerpunkt Radius auf der Oberkante (Abstand von links, bleibt beim Strecken), höchstens die halbe Höhe (dann\n"
        "ein Stadion wie Start/Ende).",
        T("Start", "Start", "Inicio", "Inizio", "Début"),
        [c.soft_rect("User.R")], cats="Flowchart;Terminator",
        user=[("R", "MIN(MAX(Controls.Radius,0),Height*0.5,Width*0.5)", None, "der Radius der Ecken")])
    sv.cells(TxtWidth="Width-User.R*0.6", TxtPinX="Width*0.5")
    sv.controls([dict(name="Radius", x=("8 mm", "0.3 in"), y="Height", xcon=2, ycon=1,
                      tip=T("Eckenradius ändern", "Change the corner radius", "Cambiar el radio de las esquinas", "Cambia il raggio degli angoli",
                            "Modifier le rayon des angles"))])
    ms.append(sv)

    pv = c.sym(
        "process_variable", "Process (variable)",
        T("Prozess (variabel)", "Process (variable)", "Proceso (variable)", "Processo (variabile)", "Processus (variable)"),
        T("Ein Verarbeitungsschritt mit einstellbar abgeschrägten Ecken. Der gelbe Steuerpunkt ändert die Schräge.",
          "A processing step with adjustable bevelled corners. The yellow control handle changes the bevel.",
          "Un paso de procesamiento con esquinas biseladas ajustables. El controlador amarillo cambia el bisel.",
          "Una fase di elaborazione con angoli smussati regolabili. La maniglia gialla cambia lo smusso.",
          "Une étape de traitement aux coins biseautés réglables. La poignée jaune modifie le biseau."),
        kw("Prozess, Vorgang, variabel, Ecken, abgeschrägt, Achteck", "process, step, variable, corners, bevelled, octagon",
           "proceso, variable, esquinas, biselado, octágono", "processo, variabile, angoli, smussato, ottagono",
           "processus, variable, coins, biseauté, octogone"),
        "Prozess (variabel) (SH-022, generisch): ein Rechteck mit abgeschrägten Ecken; die Schräge am Steuerpunkt Corner auf\n"
        "der Oberkante (Abstand von links, bleibt beim Strecken), von 0 (Rechteck) bis zur halben Höhe (Achteck).",
        T("Prozess", "Process", "Proceso", "Processo", "Processus"),
        [bp.poly([("User.C", "0"), ("Width-User.C", "0"), ("Width", "User.C"), ("Width", "Height-User.C"), ("Width-User.C", "Height"),
                  ("User.C", "Height"), ("0", "Height-User.C"), ("0", "User.C")])],
        user=[("C", "MIN(MAX(Controls.Corner,0),Height*0.5,Width*0.5)", None, "die Schräge der Ecken")])
    pv.cells(TxtWidth="Width-User.C*0.6", TxtPinX="Width*0.5")
    pv.controls([dict(name="Corner", x=("5 mm", "0.2 in"), y="Height", xcon=2, ycon=1,
                      tip=T("Schräge der Ecken ändern", "Change the bevel of the corners", "Cambiar el bisel de las esquinas",
                            "Cambia lo smusso degli angoli", "Modifier le biseau des angles"))])
    ms.append(pv)
    return ms


ORDER = [
    # copies of the basic forms
    "marked_process", "divided_process", "process_shadow", "marked_document", "lined_document", "multiple_documents", "database",
    "stored_data", "magnetic_tape", "check_1", "check_2", "and_gate", "or_gate", "create_request", "input", "output", "input_mirrored", "output_mirrored",
    # data flow diagrams
    "dfd_process", "data_store", "data_store_open", "external_entity_1", "external_entity_2", "rounded_process",
    # further ISO 5807
    "punched_card", "punched_tape", "preparation", "parallel_mode", "loop_start", "loop_end", "communication_link",
    # ANSI X3.5 and classic
    "delay", "sort", "collate", "merge", "extract", "offline_storage", "card_deck", "card_file", "drum_storage", "microform",
    "microform_storage", "microform_processing", "summing_junction", "or_junction",
    # IDEF3
    "xor_junction", "xor_junction_vertical", "and_junction_vertical",
    # the rest
    "duplicate", "data_output", "feedback", "improvement", "branch_return", "branch_no_return", "interrupt", "external_control", "ellipse",
    "framed_rectangle", "framed_rectangle_2", "open_rectangle", "start_variable", "process_variable"]

HEAD = dict(stencil="Miscellaneous Flowchart Shapes", file=FOLDER, category="flowchart", quick=0,
            name=T("Verschiedene Flussdiagramm-Shapes", "Miscellaneous flowchart shapes", "Formas varias de diagrama de flujo",
                   "Forme varie per diagrammi di flusso", "Formes diverses de diagramme de flux"),
            comment="Verschiedene Flussdiagramm-Shapes (SH-022, JD43): weitere Symbole nach ISO 5807 (Kopien aus audit,\n"
                    "flowchart, fault_tree und sdl mit gleichem NameU, dazu Lochkarte, Lochstreifen, Vorbereitung, Parallelbetrieb,\n"
                    "Schleifenbegrenzung, Kommunikationsverbindung), Datenflussdiagramme nach Yourdon/DeMarco und Gane-Sarson, die\n"
                    "klassischen Datenverarbeitungssymbole nach ANSI X3.5, IDEF3-Verknüpfungen; der Rest generisch im NetLab-Stil.")

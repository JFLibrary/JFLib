#!/usr/bin/env python3
# make_process.py -- (JD27) writes the masters of the process notations BPMN (stencils/bpmn,
# SH-015) and EPK (stencils/epc, SH-036) from the tables below.  Deterministic; run it after a
# change here and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_process.py
#
# Do not edit the .master files of bpmn/ and epc/ by hand (their first line says so); stencil.txt
# and the copies from cff/ are written here as well.  Why a generator: the three BPMN events, the
# task and the collapsed sub-process, the three EPK connectors share their whole ShapeSheet (types,
# markers, actions) and differ only in the type they are dropped with; the markers are polygons
# computed once (crosses, stars, gears, dashed rings).
#
# What the masters are (stencils/README.md, "Prozessnotationen"):
#
# - Flow objects are groups of two parts: Body (the outline and fill of the design, style Normal,
#   like every flowchart shape) and Ink (rings, thick borders, dashes and markers) in the line
#   colour and weight of Body, filled in that colour.  A design without shape lines (Kontrast)
#   gives Body no line: Ink then takes Body's text colour, white on the solid fill there, so the
#   norm forms stay readable in every design.  Text outside the outline (events, gateways, data)
#   comes from the connector list: dark on the page.  SelectMode 0: a click always takes the
#   whole shape.
# - The type of a shape is shape data (a list, Prop.<Type>) and every row of the list is an Actions
#   row (FlyoutChild below a row with the list's name, Checked on the current type): the context
#   menu switches the type in JFDiagrammer and in Visio, the shape data pane does it as well.  The
#   rows write the formula INDEX(n,Prop.<Type>.Format) (SETF), so the type survives a change of
#   language; User cells read it back with LOOKUP.
# - Disabled follows BPMN 2.0 (the triggers an event type allows, the task type only for tasks).

import math
import os

HERE = os.path.dirname(os.path.abspath(__file__))
LANGS = ("de", "en", "es", "it", "fr")
GEN = "# Erzeugt von stencils/make_process.py (JD27) -- nicht von Hand ändern.\n"


# ------------------------------------------------------------------------------- numbers, formulas

def n(x):
    """a number as the master files write it"""
    s = f"{x:.4f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def fx(f):
    return "0" if abs(f) < 1e-9 else ("Width" if abs(f - 1) < 1e-9 else f"Width*{n(f)}")


def fy(f):
    return "0" if abs(f) < 1e-9 else ("Height" if abs(f - 1) < 1e-9 else f"Height*{n(f)}")


def tr(table, key):
    """the five texts of a translation entry as `key.<lang>: text` lines"""
    return "".join(f"{key}.{l}: {table[l]}\n" for l in LANGS)


def cells5(name, table, indent="        "):
    """`Name.de = "..."` ... as continuation lines of a row"""
    out = []
    for l in LANGS:
        v = table[l].replace('"', '""')
        out.append(f'{indent}{name}.{l} = "{v}"\n')
    return "".join(out)


def joinl(items, l):
    return ";".join(i[l] for i in items)


# ------------------------------------------------------------------------------- geometry rows
# Points are fractions of the part's box (x right, y up) unless a function says mm.

def poly_rows(pts, close=True, X=fx, Y=fy):
    rows = [f"MoveTo  X = {X(pts[0][0])}; Y = {Y(pts[0][1])}\n"]
    for p in pts[1:]:
        rows.append(f"LineTo  X = {X(p[0])}; Y = {Y(p[1])}\n")
    if close:
        rows.append(f"LineTo  X = {X(pts[0][0])}; Y = {Y(pts[0][1])}\n")
    return "".join(rows)


def ellipse_row(cx, cy, rx, ry, X=fx, Y=fy):
    return f"Ellipse  X = {X(cx)}; Y = {Y(cy)}; A = {X(cx + rx)}; B = {Y(cy)}; C = {X(cx)}; D = {Y(cy + ry)}\n"


def dashed_ring_rows(cx, cy, r, count=16, duty=0.55):
    """a circle of radius r (fraction of the box) drawn as `count` dashes, each a figure of its
    own (MoveTo + EllipticalArcTo through its middle): dashed in every design"""
    rows = []
    step = 2 * math.pi / count
    for k in range(count):
        a0 = k * step + step * (1 - duty) / 2 + math.pi / 2
        a1 = a0 + step * duty
        am = (a0 + a1) / 2
        p0 = (cx + r * math.cos(a0), cy + r * math.sin(a0))
        p1 = (cx + r * math.cos(a1), cy + r * math.sin(a1))
        pm = (cx + r * math.cos(am), cy + r * math.sin(am))
        rows.append(f"MoveTo  X = {fx(p0[0])}; Y = {fy(p0[1])}\n")
        rows.append(f"EllipticalArcTo  X = {fx(p1[0])}; Y = {fy(p1[1])}; A = {fx(pm[0])}; B = {fy(pm[1])}; C = 0 deg; D = Width/Height\n")
    return "".join(rows)


def arms(count, w, r, rot=0.0, cx=0.5, cy=0.5):
    """the outline of `count` bars of half width w from the centre to r, the first at angle rot
    (degrees): a plus (4, 0), an X (4, 45), an asterisk (8, 0); fractions of the box"""
    pts = []
    half = math.pi / count
    inner = w / math.sin(half)
    for k in range(count):
        a = math.radians(rot) + 2 * math.pi * k / count
        c, s = math.cos(a), math.sin(a)
        pts.append((cx + r * c + w * s, cy + r * s - w * c))
        pts.append((cx + r * c - w * s, cy + r * s + w * c))
        b = a + half
        pts.append((cx + inner * math.cos(b), cy + inner * math.sin(b)))
    return pts


def regular(count, r, cx=0.5, cy=0.5, rot=90.0):
    return [(cx + r * math.cos(math.radians(rot + 360 * k / count)), cy + r * math.sin(math.radians(rot + 360 * k / count))) for k in range(count)]


def section(cells, rows, comment=None):
    """[Geometry] sections: cells is a dict of section cells (NoShow, NoFill ...).  Rows that can
    be filled are split into one section per figure (each MoveTo): Visio fills the figures of one
    section as a single figure joined by lines; it fills a shape's sections together by the
    even-odd rule, so rings and holes stay"""
    figs = [rows]
    if cells.get("NoFill") != "TRUE":
        figs = []
        for line in rows.splitlines(keepends=True):
            if line.startswith("MoveTo") or not figs:
                figs.append(line)
            else:
                figs[-1] += line
    out = ""
    for i, fig in enumerate(figs):
        s = "\n"
        if comment and i == 0:
            s += f"# {comment}\n"
        s += "[Geometry]\n"
        for k, v in cells.items():
            s += f"{k} = {v}\n"
        out += s + fig
    return out


# ------------------------------------------------------------------------------- masters

class Master:
    def __init__(self, file, nameu, name, prompt, keywords, comment, text=None, style=None):
        self.file, self.nameu, self.name, self.prompt, self.keywords = file, nameu, name, prompt, keywords
        self.comment, self.text, self.style = comment, text, style
        self.body = ""

    def write(self, folder):
        out = GEN
        for line in self.comment.strip().split("\n"):
            out += f"# {line}\n" if line else "#\n"
        out += f"master: {self.nameu}\n"
        out += tr(self.name, "name") + tr(self.prompt, "prompt") + tr(self.keywords, "keywords")
        if self.text:
            out += tr(self.text, "text")
        if self.style:
            out += self.style
        out += self.body
        path = os.path.join(HERE, folder, self.file + ".master")
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            f.write(out)


def T(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


# the parts every flow object has: Ink draws in the line colour and weight of Body (Sheet.2, the
# first part); where the design draws shapes without a line (Kontrast) in the text colour of Body
# instead, the colour that stands out on the fill there
INK_SHAPE = """LineColor = IF(Sheet.2!LinePattern=0,Sheet.2!Char.Color,Sheet.2!LineColor)
LineWeight = IF(Sheet.2!LinePattern=0,1 pt,Sheet.2!LineWeight)
LinePattern = 1
FillForegnd = LineColor
FillBkgnd = LineColor
FillPattern = 1
FillForegndTrans = 0%
"""

# a group whose text sits outside its outline (events, gateways, data): the text from the
# connector list, dark on the page in every design (Kontrast writes white on shapes); with the
# line style Connector (JFDiagrammer picks the list by its name) and QuickStyleType 3 (Visio)
OUTSIDE_TEXT = """QuickStyleType = 3
QuickStyleFontMatrix = 100
QuickStyleFillMatrix = 100
QuickStyleLineMatrix = 100
"""

LINE_CONNECTOR = "line_style: Connector\n"


CONN4 = """
[Connection]
Row  X = Width*0.5; Y = 0; DirX = 0; DirY = 1
Row  X = Width; Y = Height*0.5; DirX = -1; DirY = 0
Row  X = Width*0.5; Y = Height; DirX = 0; DirY = -1
Row  X = 0; Y = Height*0.5; DirX = 1; DirY = 0
"""

TEXT_BELOW = """TxtWidth = 30 mm
TxtWidth.us = 1.25 in
TxtHeight = 10 mm
TxtHeight.us = 0.4 in
TxtPinX = Width*0.5
TxtPinY = 0 mm
TxtLocPinX = TxtWidth*0.5
TxtLocPinY = TxtHeight
VerticalAlign = 0
"""

# the marker unit: 1 mm, US 0.04 in (marker drawings in a stretchable box keep their size)
UNIT_USER = """U:  Value = 1 mm
    Value.us = 0.04 in
"""


def prop_list(row, label, prompt, items, default):
    """a shape data row with a fixed list; the value is the formula INDEX(default, Format)"""
    s = f"{row}:  Type = 1\n"
    s += cells5("Label", label)
    s += cells5("Prompt", prompt)
    s += cells5("Format", {l: joinl(items, l) for l in LANGS})
    s += f"        Value = INDEX({default},Prop.{row}.Format)\n"
    return s


def prop_bool(row, label, prompt):
    s = f"{row}:  Type = 3; Value = FALSE\n"
    s += cells5("Label", label)
    s += cells5("Prompt", prompt)
    return s


def actions_list(prefix, prop, menu, items, user, disabled=None, parent_disabled=None):
    """a parent row named after the list and one FlyoutChild row per item"""
    s = f"{prefix}:  Action = 0\n"
    if parent_disabled:
        s += f"        Disabled = {parent_disabled}\n"
    s += cells5("Menu", menu)
    for k, it in enumerate(items):
        s += f"{prefix}{k}:  Action = SETF(GETREF(Prop.{prop}),\"INDEX({k},Prop.{prop}.Format)\")\n"
        s += f"        Checked = {user}={k}; FlyoutChild = TRUE\n"
        if disabled and disabled[k]:
            s += f"        Disabled = {disabled[k]}\n"
        s += cells5("Menu", it)
    return s


def action_toggle(row, prop, menu, disabled=None, begin_group=False):
    s = f"{row}:  Action = SETF(GETREF(Prop.{prop}),NOT(Prop.{prop}))\n"
    s += f"        Checked = Prop.{prop}\n"
    if disabled:
        s += f"        Disabled = {disabled}\n"
    if begin_group:
        s += "        BeginGroup = TRUE\n"
    s += cells5("Menu", menu)
    return s


# =============================================================================== BPMN

# ---- event types and triggers (BPMN 2.0, table 10.84 ff.)
EVENT_TYPES = [
    T("Start", "Start", "Inicio", "Inizio", "Début"),
    T("Start, nicht unterbrechend", "Start, non-interrupting", "Inicio, no interruptor", "Inizio, non interrompente", "Début, non interruptif"),
    T("Zwischenereignis, eintretend", "Intermediate, catching", "Intermedio, de captura", "Intermedio, di cattura", "Intermédiaire, réception"),
    T("Zwischenereignis, auslösend", "Intermediate, throwing", "Intermedio, de lanzamiento", "Intermedio, di lancio", "Intermédiaire, émission"),
    T("Zwischenereignis, nicht unterbrechend", "Intermediate, non-interrupting", "Intermedio, no interruptor", "Intermedio, non interrompente", "Intermédiaire, non interruptif"),
    T("Ende", "End", "Fin", "Fine", "Fin"),
]
TRIGGERS = [
    T("Ohne", "None", "Ninguno", "Nessuno", "Aucun"),
    T("Nachricht", "Message", "Mensaje", "Messaggio", "Message"),
    T("Zeitgeber", "Timer", "Temporizador", "Timer", "Minuterie"),
    T("Eskalation", "Escalation", "Escalamiento", "Escalation", "Escalade"),
    T("Bedingung", "Conditional", "Condicional", "Condizionale", "Conditionnel"),
    T("Link", "Link", "Enlace", "Collegamento", "Lien"),
    T("Fehler", "Error", "Error", "Errore", "Erreur"),
    T("Abbruch", "Cancel", "Cancelación", "Annullamento", "Annulation"),
    T("Kompensation", "Compensation", "Compensación", "Compensazione", "Compensation"),
    T("Signal", "Signal", "Señal", "Segnale", "Signal"),
    T("Mehrfach", "Multiple", "Múltiple", "Multiplo", "Multiple"),
    T("Mehrfach parallel", "Parallel multiple", "Múltiple paralelo", "Multiplo parallelo", "Multiple parallèle"),
    T("Terminierung", "Terminate", "Terminación", "Terminazione", "Terminaison"),
]
# which triggers each event type allows (indexes into TRIGGERS); start also with the triggers of
# an event sub-process (error, escalation, compensation)
ALLOWED = {
    0: {0, 1, 2, 3, 4, 6, 8, 9, 10, 11},
    1: {1, 2, 3, 4, 9, 10, 11},
    2: {1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11},
    3: {0, 1, 3, 5, 8, 9, 10},
    4: {1, 2, 3, 4, 9, 10, 11},
    5: {0, 1, 3, 6, 7, 8, 9, 10, 12},
}


def trigger_disabled(t):
    kinds = [k for k in range(6) if t not in ALLOWED[k]]
    if not kinds:
        return None
    if len(kinds) == 1:
        return f"User.Kind={kinds[0]}"
    return "OR(" + ",".join(f"User.Kind={k}" for k in kinds) + ")"


def event_markers(throw, catch_only):
    """the 13 trigger markers of an event in its box (fractions; the circle is 0..1)"""
    s = ""
    show = lambda k: f"Sheet.1!User.Trig<>{k}"
    fill = "NOT(Sheet.1!User.Throw)"
    # 1 message: outline when catching, filled with a gap under the flap when throwing
    x0, x1, y0, y1, ym = 0.28, 0.72, 0.34, 0.66, 0.50
    s += section({"NoShow": f"OR({show(1)},Sheet.1!User.Throw)", "NoFill": "TRUE"},
                 poly_rows([(x0, y0), (x1, y0), (x1, y1), (x0, y1)]) + poly_rows([(x0, y1), (0.5, ym), (x1, y1)], close=False),
                 "Nachricht, eintretend: Umschlag als Umriss")
    g = 0.075
    s += section({"NoShow": f"OR({show(1)},NOT(Sheet.1!User.Throw))"},
                 poly_rows([(x0, y1), (x1, y1), (0.5, ym)]) + poly_rows([(x0, y0), (x1, y0), (x1, y1 - g * 1.2), (0.5, ym - g), (x0, y1 - g * 1.2)]),
                 "Nachricht, auslösend: gefüllter Umschlag, die Klappe mit einer Fuge abgesetzt")
    # 2 timer (catching only)
    r = 0.25
    ticks = ""
    for k in range(12):
        a = math.radians(90 - 30 * k)
        r0 = r * (0.78 if k % 3 == 0 else 0.86)
        ticks += poly_rows([(0.5 + r0 * math.cos(a), 0.5 + r0 * math.sin(a)), (0.5 + r * math.cos(a), 0.5 + r * math.sin(a))], close=False)
    s += section({"NoShow": show(2), "NoFill": "TRUE"},
                 ellipse_row(0.5, 0.5, r, r) + ticks + poly_rows([(0.5, 0.68), (0.5, 0.5), (0.63, 0.56)], close=False),
                 "Zeitgeber: Uhr mit zwölf Strichen und zwei Zeigern")
    # 3 escalation
    s += section({"NoShow": show(3), "NoFill": fill}, poly_rows([(0.5, 0.75), (0.68, 0.27), (0.5, 0.45), (0.32, 0.27)]), "Eskalation: Pfeilspitze nach oben")
    # 4 conditional (catching only)
    rows = poly_rows([(0.33, 0.27), (0.67, 0.27), (0.67, 0.73), (0.33, 0.73)])
    for y in (0.64, 0.55, 0.45, 0.36):
        rows += poly_rows([(0.38, y), (0.62, y)], close=False)
    s += section({"NoShow": show(4), "NoFill": "TRUE"}, rows, "Bedingung: Blatt mit vier Zeilen")
    # 5 link
    s += section({"NoShow": show(5), "NoFill": fill},
                 poly_rows([(0.27, 0.43), (0.52, 0.43), (0.52, 0.32), (0.74, 0.5), (0.52, 0.68), (0.52, 0.57), (0.27, 0.57)]), "Link: Pfeil nach rechts")
    # 6 error
    s += section({"NoShow": show(6), "NoFill": fill},
                 poly_rows([(0.29, 0.29), (0.42, 0.67), (0.55, 0.47), (0.71, 0.73), (0.58, 0.33), (0.45, 0.53)]), "Fehler: Blitz")
    # 7 cancel
    s += section({"NoShow": show(7), "NoFill": fill}, poly_rows(arms(4, 0.055, 0.25, 45)), "Abbruch: breites X")
    # 8 compensation
    s += section({"NoShow": show(8), "NoFill": fill},
                 poly_rows([(0.25, 0.5), (0.49, 0.65), (0.49, 0.35)]) + poly_rows([(0.49, 0.5), (0.73, 0.65), (0.73, 0.35)]), "Kompensation: zwei Dreiecke nach links")
    # 9 signal
    s += section({"NoShow": show(9), "NoFill": fill}, poly_rows([(0.5, 0.76), (0.735, 0.34), (0.265, 0.34)]), "Signal: Dreieck")
    # 10 multiple
    s += section({"NoShow": show(10), "NoFill": fill}, poly_rows(regular(5, 0.25, 0.5, 0.48)), "Mehrfach: Fünfeck")
    # 11 parallel multiple (outline only)
    s += section({"NoShow": show(11), "NoFill": "TRUE"}, poly_rows(arms(4, 0.075, 0.26, 0)), "Mehrfach parallel: Kreuz als Umriss")
    # 12 terminate (end only, filled)
    s += section({"NoShow": show(12)}, ellipse_row(0.5, 0.5, 0.27, 0.27), "Terminierung: gefüllter Kreis")
    return s


EVENT_COMMENT = """{what} (BPMN 2.0, SH-015): ein Kreis, 12 mm, der Text darunter.  Ereignisart und Auslöser
sind Shape-Daten (Listen) und stehen im Kontextmenü ({menus}), so wird aus diesem Shape jedes
andere Ereignis: Start dünner Rand, Zwischenereignis doppelter Rand, Ende dicker Rand, nicht
unterbrechend gestrichelt; eintretende Auslöser als Umriss, auslösende gefüllt.  Gesperrt ist,
was BPMN für die Art nicht kennt.  Teile: Body (Kreis aus dem Design), Ink (Ringe und Marke in
der Linienfarbe von Body, in Designs ohne Shape-Linien in seiner Schriftfarbe)."""


def event_master(file, nameu, kind, name, prompt, keywords, what):
    m = Master(file, nameu, name, prompt, keywords, EVENT_COMMENT.format(what=what, menus="Ereignisart, Auslöser"), style=LINE_CONNECTOR)
    b = "\n[Shape]\nWidth = 12 mm\nWidth.us = 0.5 in\nHeight = 12 mm\nHeight.us = 0.5 in\n"
    b += TEXT_BELOW + OUTSIDE_TEXT + "SelectMode = 0\nObjType = 1\n"
    b += "\n[User]\n"
    b += {0: 'msvShapeCategories:  Value = "BPMN;Event;StartEvent"\n',
          2: 'msvShapeCategories:  Value = "BPMN;Event;IntermediateEvent"\n',
          5: 'msvShapeCategories:  Value = "BPMN;Event;EndEvent"\n'}[kind]
    b += "# Art 0 Start, 1 Start nicht unterbrechend, 2 eintretend, 3 auslösend, 4 nicht unterbrechend, 5 Ende\n"
    b += "Kind:    Value = MAX(0,LOOKUP(Prop.EventType,Prop.EventType.Format))\n"
    b += "Trig:    Value = MAX(0,LOOKUP(Prop.Trigger,Prop.Trigger.Format))\n"
    b += "NonInt:  Value = OR(User.Kind=1,User.Kind=4)\n"
    b += "Inter:   Value = AND(User.Kind>=2,User.Kind<=4)\n"
    b += "Throw:   Value = OR(User.Kind=3,User.Kind=5)\n"
    b += "# Body ohne Linie (Design Kontrast): Ink zeichnet dicke Ränder etwas weiter innen\n"
    b += "Bare:    Value = Sheet.2!LinePattern=0\n"
    b += "\n[Property]\n"
    b += prop_list("EventType", T("Ereignisart", "Event type", "Tipo de evento", "Tipo di evento", "Type d'événement"),
                   T("Start-, Zwischen- oder Endereignis", "Start, intermediate or end event", "Evento de inicio, intermedio o de fin",
                     "Evento di inizio, intermedio o di fine", "Événement de début, intermédiaire ou de fin"), EVENT_TYPES, kind)
    b += prop_list("Trigger", T("Auslöser", "Trigger", "Desencadenante", "Innesco", "Déclencheur"),
                   T("Was das Ereignis auslöst oder was es auslöst", "What triggers the event or what it triggers",
                     "Lo que desencadena el evento o lo que este desencadena", "Ciò che innesca l'evento o ciò che esso innesca",
                     "Ce qui déclenche l'événement ou ce qu'il déclenche"), TRIGGERS, 0)
    b += "\n[Actions]\n"
    b += actions_list("Type", "EventType", T("Ereignisart", "Event type", "Tipo de evento", "Tipo di evento", "Type d'événement"), EVENT_TYPES, "User.Kind")
    b += actions_list("Trig", "Trigger", T("Auslöser", "Trigger", "Desencadenante", "Innesco", "Déclencheur"), TRIGGERS, "User.Trig",
                      [trigger_disabled(t) for t in range(len(TRIGGERS))])
    b += CONN4
    # Body
    b += "\n[Part Body]\n"
    b += section({"NoLine": "Sheet.1!User.NonInt"}, ellipse_row(0.5, 0.5, 0.5, 0.5), "der Kreis (gestrichelt zeichnet Ink)")
    # Ink
    b += "\n[Part Ink]\n\n[Shape]\n" + INK_SHAPE
    b += section({"NoShow": "NOT(AND(Sheet.1!User.Inter,NOT(Sheet.1!User.NonInt)))", "NoFill": "TRUE"},
                 ellipse_row(0.5, 0.5, 0.42, 0.42), "innerer Ring der Zwischenereignisse")
    b += section({"NoShow": "NOT(Sheet.1!User.NonInt)", "NoFill": "TRUE"}, dashed_ring_rows(0.5, 0.5, 0.5),
                 "gestrichelter Rand der nicht unterbrechenden Ereignisse")
    b += section({"NoShow": "Sheet.1!User.Kind<>4", "NoFill": "TRUE"}, dashed_ring_rows(0.5, 0.5, 0.42, 14),
                 "gestrichelter innerer Ring des nicht unterbrechenden Zwischenereignisses")
    ring = lambda r: (f"Ellipse  X = Width*0.5; Y = Height*0.5; A = Width*(0.5+{r}); B = Height*0.5; "
                      f"C = Width*0.5; D = Height*(0.5+{r})\n")
    b += section({"NoShow": "Sheet.1!User.Kind<>5"}, ring("IF(Sheet.1!User.Bare,0.44,0.5)") + ring("IF(Sheet.1!User.Bare,0.37,0.43)"),
                 "dicker Rand des Endereignisses: ein gefüllter Ring (ohne Linie von Body etwas nach innen)")
    b += event_markers(True, False)
    m.body = b
    return m


# ---- tasks and collapsed sub-processes
ACT_KINDS = [
    T("Aufgabe", "Task", "Tarea", "Task", "Tâche"),
    T("Teilprozess", "Sub-process", "Subproceso", "Sottoprocesso", "Sous-processus"),
    T("Transaktion", "Transaction", "Transacción", "Transazione", "Transaction"),
    T("Aufrufaktivität", "Call activity", "Actividad de llamada", "Attività di chiamata", "Activité d'appel"),
]
TASK_TYPES = [
    T("Ohne Typ", "None", "Ninguno", "Nessuno", "Aucun"),
    T("Senden", "Send", "Envío", "Invio", "Envoi"),
    T("Empfangen", "Receive", "Recepción", "Ricezione", "Réception"),
    T("Benutzer", "User", "Usuario", "Utente", "Utilisateur"),
    T("Manuell", "Manual", "Manual", "Manuale", "Manuelle"),
    T("Geschäftsregel", "Business rule", "Regla de negocio", "Regola di business", "Règle métier"),
    T("Service", "Service", "Servicio", "Servizio", "Service"),
    T("Skript", "Script", "Script", "Script", "Script"),
]
LOOPS = [
    T("Keine", "None", "Ninguno", "Nessuno", "Aucune"),
    T("Schleife", "Loop", "Bucle", "Ciclo", "Boucle"),
    T("Mehrfach parallel", "Multi-instance, parallel", "Multiinstancia paralela", "Multi-istanza parallela", "Multi-instance parallèle"),
    T("Mehrfach sequenziell", "Multi-instance, sequential", "Multiinstancia secuencial", "Multi-istanza sequenziale", "Multi-instance séquentielle"),
]


def mm_xy(x0, ytop):
    """marker coordinates in units of User.U: x to the right of x0, y down from ytop below the
    top edge of the shape"""
    X = lambda v: f"Sheet.1!User.U*{n(x0 + v)}" if abs(x0 + v) > 1e-9 else "0"
    Y = lambda v: f"Height-Sheet.1!User.U*{n(ytop + v)}"
    return X, Y


def rect_rows(x0, y0, x1, y1, X, Y):
    return poly_rows([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], X=X, Y=Y)


def rounded_rows(inset, r, shift=False):
    """a rectangle with round corners of radius r, inset from the box (lengths in User.U, the
    parts' Sheet.1!User.U); shift: one unit further in where Body has no line (Sheet.1!User.Bare,
    Kontrast), so a thick border drawn in the text colour does not melt into the page"""
    u = "Sheet.1!User.U"
    bow = n(r * (1 - math.cos(math.pi / 4)))
    L = (lambda v: f"{u}*({n(v)}+Sheet.1!User.Bare)") if shift else (lambda v: f"{u}*{n(v)}")
    xl, xr = (L(inset), f"Width-{L(inset)}") if inset or shift else ("0", "Width")
    yb, yt = (L(inset), f"Height-{L(inset)}") if inset or shift else ("0", "Height")
    a, b = L(inset + r), L(inset + r)
    return (f"MoveTo  X = {a}; Y = {yb}\n"
            f"LineTo  X = Width-{a}; Y = {yb}\n"
            f"ArcTo   X = {xr}; Y = {b}; A = {u}*{bow}\n"
            f"LineTo  X = {xr}; Y = Height-{b}\n"
            f"ArcTo   X = Width-{a}; Y = {yt}; A = {u}*{bow}\n"
            f"LineTo  X = {a}; Y = {yt}\n"
            f"ArcTo   X = {xl}; Y = Height-{b}; A = {u}*{bow}\n"
            f"LineTo  X = {xl}; Y = {b}\n"
            f"ArcTo   X = {a}; Y = {yb}; A = {u}*{bow}\n")


def task_type_icons():
    """the task type icons at the top left (units of User.U), one section each"""
    s = ""
    show = lambda k: f"OR(Sheet.1!User.Act<>0,Sheet.1!User.TType<>{k})"
    X, Y = mm_xy(2.0, 2.0)
    # 1 send: filled envelope with a gap under the flap (5 x 3.6)
    s += section({"NoShow": show(1)},
                 poly_rows([(0, 0), (5, 0), (2.5, 1.6)], X=X, Y=Y) + poly_rows([(0, 0.75), (2.5, 2.35), (5, 0.75), (5, 3.6), (0, 3.6)], X=X, Y=Y),
                 "Senden: gefüllter Umschlag")
    # 2 receive: outline envelope
    s += section({"NoShow": show(2), "NoFill": "TRUE"},
                 poly_rows([(0, 0), (5, 0), (5, 3.6), (0, 3.6)], X=X, Y=Y) + poly_rows([(0, 0), (2.5, 1.8), (5, 0)], close=False, X=X, Y=Y),
                 "Empfangen: Umschlag als Umriss")
    # 3 user: head and shoulders
    s += section({"NoShow": show(3), "NoFill": "TRUE"},
                 f"Ellipse  X = {X(2.4)}; Y = {Y(1.15)}; A = {X(3.45)}; B = {Y(1.15)}; C = {X(2.4)}; D = {Y(0.1)}\n"
                 f"MoveTo  X = {X(0)}; Y = {Y(4.4)}\n"
                 f"LineTo  X = {X(0)}; Y = {Y(3.6)}\n"
                 f"EllipticalArcTo  X = {X(4.8)}; Y = {Y(3.6)}; A = {X(2.4)}; B = {Y(2.2)}; C = 0 deg; D = 1.7\n"
                 f"LineTo  X = {X(4.8)}; Y = {Y(4.4)}\n"
                 f"LineTo  X = {X(0)}; Y = {Y(4.4)}\n",
                 "Benutzer: Kopf und Schultern")
    # 4 manual: a flat hand, fingers to the right
    hand = [(0, 1.2), (2.0, 1.2), (2.6, 0.2), (3.3, 0.2), (3.0, 1.2), (5.6, 1.2), (5.6, 1.9), (3.4, 1.9), (5.9, 1.9),
            (5.9, 2.6), (3.4, 2.6), (5.6, 2.6), (5.6, 3.3), (3.4, 3.3), (5.0, 3.3), (5.0, 4.0), (1.6, 4.0), (0, 3.4)]
    s += section({"NoShow": show(4), "NoFill": "TRUE"}, poly_rows(hand, X=X, Y=Y), "Manuell: flache Hand, Finger nach rechts")
    # 5 business rule: table with a header row
    s += section({"NoShow": show(5), "NoFill": "TRUE"},
                 poly_rows([(0, 0), (5, 0), (5, 3.8), (0, 3.8)], X=X, Y=Y) +
                 poly_rows([(0, 1.1), (5, 1.1)], close=False, X=X, Y=Y) + poly_rows([(0, 2.45), (5, 2.45)], close=False, X=X, Y=Y) +
                 poly_rows([(1.5, 1.1), (1.5, 3.8)], close=False, X=X, Y=Y),
                 "Geschäftsregel: Tabelle mit Kopfzeile")
    # 6 service: a gear with eight teeth and a hole
    cx, cy, ro, ri = 2.4, 2.2, 2.2, 1.6
    pts = []
    for k in range(8):
        a = 2 * math.pi * k / 8
        for da, r in ((-0.22, ri), (-0.13, ro), (0.13, ro), (0.22, ri)):
            pts.append((cx + r * math.cos(a + da), cy + r * math.sin(a + da)))
    s += section({"NoShow": show(6), "NoFill": "TRUE"},
                 poly_rows(pts, X=X, Y=Y) + f"Ellipse  X = {X(cx)}; Y = {Y(cy)}; A = {X(cx + 0.7)}; B = {Y(cy)}; C = {X(cx)}; D = {Y(cy - 0.7)}\n",
                 "Service: Zahnrad")
    # 7 script: a slanted sheet with three lines
    s += section({"NoShow": show(7), "NoFill": "TRUE"},
                 poly_rows([(0.9, 0), (5.2, 0), (4.3, 4.4), (0, 4.4)], X=X, Y=Y) +
                 poly_rows([(1.4, 1.2), (4.1, 1.2)], close=False, X=X, Y=Y) + poly_rows([(1.2, 2.2), (3.9, 2.2)], close=False, X=X, Y=Y) +
                 poly_rows([(1.0, 3.2), (3.7, 3.2)], close=False, X=X, Y=Y),
                 "Skript: schräges Blatt mit drei Zeilen")
    return s


def bottom_markers(kind_user="Sheet.1!User.Act", with_collapsed=True):
    """the markers at the bottom centre: loop or multi-instance, ad hoc, collapsed (+),
    compensation; each one 4 units wide, the visible ones centred as a group"""
    s = ""
    u = "Sheet.1!User.U"
    # x of slot k: Sheet.1!User.Mk (the left edge, see the master's User cells)
    def mk(slot):
        Xs = lambda v: f"Sheet.1!User.M{slot}+{u}*{n(v)}"
        Ys = lambda v: f"{u}*{n(v)}"
        return Xs, Ys
    X, Y = mk(1)
    # loop: an open circle with an arrow head
    r, cx, cy = 1.45, 2.0, 2.6
    a0, a1 = math.radians(-60), math.radians(225)
    p0 = (cx + r * math.cos(a0), cy + r * math.sin(a0))
    p1 = (cx + r * math.cos(a1), cy + r * math.sin(a1))
    pm = (cx + r * math.cos((a0 + a1) / 2), cy + r * math.sin((a0 + a1) / 2))
    s += section({"NoShow": "Sheet.1!User.Loop<>1", "NoFill": "TRUE"},
                 f"MoveTo  X = {X(p0[0])}; Y = {Y(p0[1])}\n"
                 f"EllipticalArcTo  X = {X(p1[0])}; Y = {Y(p1[1])}; A = {X(pm[0])}; B = {Y(pm[1])}; C = 0 deg; D = 1\n" +
                 poly_rows([(p1[0] + 0.95 * math.cos(math.radians(170)), p1[1] + 0.95 * math.sin(math.radians(170))), (p1[0], p1[1]),
                            (p1[0] + 0.95 * math.cos(math.radians(100)), p1[1] + 0.95 * math.sin(math.radians(100)))], close=False, X=X, Y=Y),
                 "Schleife: Kreis mit Pfeil")
    s += section({"NoShow": "Sheet.1!User.Loop<>2"},
                 "".join(poly_rows([(x, 1.0), (x + 0.6, 1.0), (x + 0.6, 4.0), (x, 4.0)], X=X, Y=Y) for x in (0.6, 1.7, 2.8)),
                 "mehrfach parallel: drei senkrechte Balken")
    s += section({"NoShow": "Sheet.1!User.Loop<>3"},
                 "".join(poly_rows([(0.5, y), (3.5, y), (3.5, y + 0.6), (0.5, y + 0.6)], X=X, Y=Y) for y in (1.0, 2.2, 3.4)),
                 "mehrfach sequenziell: drei waagrechte Balken")
    X, Y = mk(2)
    pts = []
    for k in range(17):
        t = k / 16
        pts.append((0.4 + 3.2 * t, 2.5 + 0.55 * math.sin(2 * math.pi * t)))
    s += section({"NoShow": "NOT(Sheet.1!User.AdHoc)", "NoFill": "TRUE"}, poly_rows(pts, close=False, X=X, Y=Y), "ad hoc: Tilde")
    if with_collapsed:
        X, Y = mk(3)
        s += section({"NoShow": f"{kind_user}<>1", "NoFill": "TRUE"},
                     poly_rows([(0.3, 0.9), (3.7, 0.9), (3.7, 4.3), (0.3, 4.3)], X=X, Y=Y) +
                     poly_rows([(2.0, 1.5), (2.0, 3.7)], close=False, X=X, Y=Y) + poly_rows([(0.9, 2.6), (3.1, 2.6)], close=False, X=X, Y=Y),
                     "zugeklappter Teilprozess: Quadrat mit Plus")
    X, Y = mk(4)
    s += section({"NoShow": "NOT(Sheet.1!User.Comp)", "NoFill": "TRUE"},
                 poly_rows([(0.2, 2.6), (2.0, 3.7), (2.0, 1.5)], X=X, Y=Y) + poly_rows([(2.0, 2.6), (3.8, 3.7), (3.8, 1.5)], X=X, Y=Y),
                 "Kompensation: zwei Dreiecke nach links")
    return s


TASK_COMMENT = """{what} (BPMN 2.0, SH-015): ein Rechteck mit runden Ecken, 36 x 24 mm wie die
Flussdiagramm-Shapes.  Aktivitätsart, Aufgabentyp und Schleife sind Shape-Daten (Listen) und
stehen im Kontextmenü, dazu Kompensation und ad hoc: Teilprozess zeigt das Plus unten, Transaktion
einen doppelten, Aufrufaktivität einen dicken Rand; der Aufgabentyp (nur bei Aufgaben) steht als
Zeichen oben links, Schleife, ad hoc, Plus und Kompensation unten in der Mitte, die sichtbaren als
Gruppe zentriert.  Die runden Ecken sind Teil der Norm und deshalb gezeichnet (Radius 3 mm, bleibt
beim Strecken).  Teile wie bei den Ereignissen: Body aus dem Design, Ink in der Linienfarbe von
Body."""


def task_master(file, nameu, act, name, prompt, keywords, text, what):
    m = Master(file, nameu, name, prompt, keywords, TASK_COMMENT.format(what=what), text=text)
    b = "\n[Shape]\nWidth = 36 mm\nWidth.us = 1.5 in\nHeight = 24 mm\nHeight.us = 1 in\n"
    b += "TxtWidth = Width-6 mm\nTxtWidth.us = Width-0.24 in\nTxtHeight = Height-10 mm\nTxtHeight.us = Height-0.4 in\n"
    b += "TxtPinX = Width*0.5\nTxtPinY = Height*0.5\nTxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\n"
    b += "SelectMode = 0\nObjType = 1\nShapeSplit = 1\n"
    b += "\n[User]\n"
    b += 'msvShapeCategories:  Value = "BPMN;Activity"\n' if act == 0 else 'msvShapeCategories:  Value = "BPMN;Activity;SubProcess"\n'
    b += UNIT_USER
    b += "# Art 0 Aufgabe, 1 Teilprozess, 2 Transaktion, 3 Aufrufaktivität; Typ und Schleife als Index\n"
    b += "Act:    Value = MAX(0,LOOKUP(Prop.ActivityType,Prop.ActivityType.Format))\n"
    b += "TType:  Value = MAX(0,LOOKUP(Prop.TaskType,Prop.TaskType.Format))\n"
    b += "Loop:   Value = MAX(0,LOOKUP(Prop.Loop,Prop.Loop.Format))\n"
    b += "AdHoc:  Value = AND(Prop.AdHoc,User.Act<>0)\n"
    b += "Comp:   Value = Prop.Compensation\n"
    b += "# Body ohne Linie (Design Kontrast): Ink zeichnet den dicken Rand etwas weiter innen\n"
    b += "Bare:   Value = Sheet.2!LinePattern=0\n"
    b += "# die Marken unten: welche sichtbar sind, ihre Anzahl und der linke Rand jeder Marke (4 Einheiten breit)\n"
    b += "B1:     Value = User.Loop>0\n"
    b += "B2:     Value = User.AdHoc\n"
    b += "B3:     Value = User.Act=1\n"
    b += "B4:     Value = User.Comp\n"
    b += "N:      Value = User.B1+User.B2+User.B3+User.B4\n"
    b += "M1:     Value = Width*0.5-User.U*2*User.N\n"
    b += "M2:     Value = User.M1+User.U*4*User.B1\n"
    b += "M3:     Value = User.M2+User.U*4*User.B2\n"
    b += "M4:     Value = User.M3+User.U*4*User.B3\n"
    b += "\n[Property]\n"
    b += prop_list("ActivityType", T("Aktivitätsart", "Activity type", "Tipo de actividad", "Tipo di attività", "Type d'activité"),
                   T("Aufgabe, Teilprozess, Transaktion oder Aufrufaktivität", "Task, sub-process, transaction or call activity",
                     "Tarea, subproceso, transacción o actividad de llamada", "Task, sottoprocesso, transazione o attività di chiamata",
                     "Tâche, sous-processus, transaction ou activité d'appel"), ACT_KINDS, act)
    b += prop_list("TaskType", T("Aufgabentyp", "Task type", "Tipo de tarea", "Tipo di task", "Type de tâche"),
                   T("Wie die Aufgabe ausgeführt wird", "How the task is performed", "Cómo se realiza la tarea", "Come viene eseguito il task",
                     "Comment la tâche est exécutée"), TASK_TYPES, 0)
    b += prop_list("Loop", T("Schleife", "Loop", "Bucle", "Ciclo", "Boucle"),
                   T("Ob die Aktivität wiederholt oder mehrfach ausgeführt wird", "Whether the activity repeats or runs several times",
                     "Si la actividad se repite o se ejecuta varias veces", "Se l'attività si ripete o viene eseguita più volte",
                     "Si l'activité se répète ou s'exécute plusieurs fois"), LOOPS, 0)
    b += prop_bool("Compensation", T("Kompensation", "Compensation", "Compensación", "Compensazione", "Compensation"),
                   T("Die Aktivität macht eine andere rückgängig", "The activity undoes another one", "La actividad deshace otra",
                     "L'attività annulla un'altra", "L'activité en annule une autre"))
    b += prop_bool("AdHoc", T("Ad hoc", "Ad hoc", "Ad hoc", "Ad hoc", "Ad hoc"),
                   T("Teilprozess ohne feste Reihenfolge", "Sub-process without a fixed order", "Subproceso sin orden fijo",
                     "Sottoprocesso senza ordine fisso", "Sous-processus sans ordre fixe"))
    b += "\n[Actions]\n"
    b += actions_list("Act", "ActivityType", T("Aktivitätsart", "Activity type", "Tipo de actividad", "Tipo di attività", "Type d'activité"), ACT_KINDS, "User.Act")
    b += actions_list("Type", "TaskType", T("Aufgabentyp", "Task type", "Tipo de tarea", "Tipo di task", "Type de tâche"), TASK_TYPES, "User.TType",
                      parent_disabled="User.Act<>0")
    b += actions_list("Loop", "Loop", T("Schleife", "Loop", "Bucle", "Ciclo", "Boucle"), LOOPS, "User.Loop")
    b += action_toggle("Comp", "Compensation", T("Kompensation", "Compensation", "Compensación", "Compensazione", "Compensation"))
    b += action_toggle("AdHoc", "AdHoc", T("Ad hoc", "Ad hoc", "Ad hoc", "Ad hoc", "Ad hoc"), disabled="User.Act=0")
    b += CONN4
    b += "\n[Part Body]\n"
    b += section({}, rounded_rows(0, 3), "das Rechteck mit runden Ecken")
    b += "\n[Part Ink]\n\n[Shape]\n" + INK_SHAPE
    b += section({"NoShow": "Sheet.1!User.Act<>2", "NoFill": "TRUE"}, rounded_rows(0.9, 2.1), "Transaktion: zweiter Rand innen")
    b += section({"NoShow": "Sheet.1!User.Act<>3"}, rounded_rows(0, 3, True) + rounded_rows(0.8, 2.2, True),
                 "Aufrufaktivität: dicker Rand, ein gefüllter Ring (ohne Linie von Body etwas nach innen)")
    b += task_type_icons()
    b += bottom_markers()
    m.body = b
    return m


# ---- gateways
GATEWAYS = [
    T("Exklusiv", "Exclusive", "Exclusiva", "Esclusivo", "Exclusive"),
    T("Exklusiv mit Markierung", "Exclusive with marker", "Exclusiva con marcador", "Esclusivo con marcatore", "Exclusive avec marqueur"),
    T("Inklusiv", "Inclusive", "Inclusiva", "Inclusivo", "Inclusive"),
    T("Parallel", "Parallel", "Paralela", "Parallelo", "Parallèle"),
    T("Komplex", "Complex", "Compleja", "Complesso", "Complexe"),
    T("Ereignisbasiert", "Event-based", "Basada en eventos", "Basato su eventi", "Basée sur les événements"),
    T("Ereignisbasiert, startend exklusiv", "Event-based, instantiating exclusive", "Basada en eventos, de inicio exclusiva",
      "Basato su eventi, di avvio esclusivo", "Basée sur les événements, de départ exclusive"),
    T("Ereignisbasiert, startend parallel", "Event-based, instantiating parallel", "Basada en eventos, de inicio paralela",
      "Basato su eventi, di avvio parallelo", "Basée sur les événements, de départ parallèle"),
]


def gateway_master():
    m = Master("gateway", "Gateway",
               T("Gateway", "Gateway", "Compuerta", "Gateway", "Passerelle"),
               T("Verzweigung oder Zusammenführung des Ablaufs. Den Typ wählen Sie im Kontextmenü.",
                 "Splits or joins the flow. Choose the type in the context menu.",
                 "Divide o une el flujo. Elija el tipo en el menú contextual.",
                 "Divide o unisce il flusso. Scegli il tipo nel menu contestuale.",
                 "Divise ou réunit le flux. Choisissez le type dans le menu contextuel."),
               T("Gateway, Verzweigung, Zusammenführung, exklusiv, parallel, inklusiv, BPMN",
                 "gateway, split, join, exclusive, parallel, inclusive, BPMN",
                 "compuerta, gateway, división, unión, exclusiva, paralela, inclusiva, BPMN",
                 "gateway, diramazione, unione, esclusivo, parallelo, inclusivo, BPMN",
                 "passerelle, gateway, division, jonction, exclusive, parallèle, inclusive, BPMN"),
               """Gateway (BPMN 2.0, SH-015): eine Raute, 16 mm, der Text darunter.  Der Typ ist eine
Shape-Daten-Liste und steht im Kontextmenü (Gateway-Typ): exklusiv ohne und mit X, inklusiv (Ring),
parallel (Plus), komplex (Stern), ereignisbasiert (Kreis, Ring und Fünfeck), startend exklusiv
und startend parallel.  Teile: Body (Raute aus dem Design), Ink (Marke in der Linienfarbe von
Body).""", style=LINE_CONNECTOR)
    b = "\n[Shape]\nWidth = 16 mm\nWidth.us = 0.625 in\nHeight = 16 mm\nHeight.us = 0.625 in\n"
    b += TEXT_BELOW + OUTSIDE_TEXT + "SelectMode = 0\nObjType = 1\n"
    b += "\n[User]\n"
    b += 'msvShapeCategories:  Value = "BPMN;Gateway"\n'
    b += "GType:  Value = MAX(0,LOOKUP(Prop.GatewayType,Prop.GatewayType.Format))\n"
    b += "\n[Property]\n"
    b += prop_list("GatewayType", T("Gateway-Typ", "Gateway type", "Tipo de compuerta", "Tipo di gateway", "Type de passerelle"),
                   T("Wie der Ablauf verzweigt oder zusammenläuft", "How the flow splits or joins", "Cómo se divide o se une el flujo",
                     "Come il flusso si divide o si unisce", "Comment le flux se divise ou se réunit"), GATEWAYS, 0)
    b += "\n[Actions]\n"
    b += actions_list("Type", "GatewayType", T("Gateway-Typ", "Gateway type", "Tipo de compuerta", "Tipo di gateway", "Type de passerelle"), GATEWAYS, "User.GType")
    b += CONN4
    b += "\n[Part Body]\n"
    b += section({}, poly_rows([(0.5, 0), (1, 0.5), (0.5, 1), (0, 0.5)]), "die Raute")
    b += "\n[Part Ink]\n\n[Shape]\n" + INK_SHAPE
    show = lambda k: f"Sheet.1!User.GType<>{k}"
    b += section({"NoShow": show(1)}, poly_rows(arms(4, 0.05, 0.19, 45)), "exklusiv: X")
    b += section({"NoShow": show(2)}, ellipse_row(0.5, 0.5, 0.21, 0.21) + ellipse_row(0.5, 0.5, 0.15, 0.15), "inklusiv: dicker Ring")
    b += section({"NoShow": show(3)}, poly_rows(arms(4, 0.055, 0.23, 0)), "parallel: Plus")
    b += section({"NoShow": show(4)}, poly_rows(arms(8, 0.042, 0.23, 0)), "komplex: Stern aus Plus und X")
    b += section({"NoShow": show(5), "NoFill": "TRUE"},
                 ellipse_row(0.5, 0.5, 0.22, 0.22) + ellipse_row(0.5, 0.5, 0.18, 0.18) + poly_rows(regular(5, 0.12, 0.5, 0.49)),
                 "ereignisbasiert: Kreis, Ring und Fünfeck")
    b += section({"NoShow": show(6), "NoFill": "TRUE"}, ellipse_row(0.5, 0.5, 0.22, 0.22) + poly_rows(regular(5, 0.13, 0.5, 0.49)),
                 "startend exklusiv: Kreis und Fünfeck")
    b += section({"NoShow": show(7), "NoFill": "TRUE"}, ellipse_row(0.5, 0.5, 0.22, 0.22) + poly_rows(arms(4, 0.04, 0.15, 0)),
                 "startend parallel: Kreis und Plus")
    m.body = b
    return m


# ---- data object
DATA_KINDS = [
    T("Datenobjekt", "Data object", "Objeto de datos", "Oggetto dati", "Objet de données"),
    T("Dateneingabe", "Data input", "Entrada de datos", "Input dati", "Entrée de données"),
    T("Datenausgabe", "Data output", "Salida de datos", "Output dati", "Sortie de données"),
]


def data_object_master():
    m = Master("data_object", "Data object",
               T("Datenobjekt", "Data object", "Objeto de datos", "Oggetto dati", "Objet de données"),
               T("Daten, die eine Aktivität braucht oder erzeugt. Eingabe, Ausgabe und Sammlung wählen Sie im Kontextmenü.",
                 "Data an activity needs or produces. Choose input, output and collection in the context menu.",
                 "Datos que una actividad necesita o produce. Elija entrada, salida y colección en el menú contextual.",
                 "Dati di cui un'attività ha bisogno o che produce. Scegli input, output e raccolta nel menu contestuale.",
                 "Données dont une activité a besoin ou qu'elle produit. Choisissez entrée, sortie et collection dans le menu contextuel."),
               T("Datenobjekt, Daten, Dokument, Eingabe, Ausgabe, Sammlung, BPMN",
                 "data object, data, document, input, output, collection, BPMN",
                 "objeto de datos, datos, documento, entrada, salida, colección, BPMN",
                 "oggetto dati, dati, documento, input, output, raccolta, BPMN",
                 "objet de données, données, document, entrée, sortie, collection, BPMN"),
               """Datenobjekt (BPMN 2.0, SH-015): ein Blatt mit Eselsohr, 12 x 15 mm, der Text darunter.
Datenart (Datenobjekt, Eingabe mit hohlem, Ausgabe mit gefülltem Pfeil oben links) und Sammlung
(drei Balken unten) stehen in den Shape-Daten und im Kontextmenü.  Das Eselsohr ist 3 mm groß
und bleibt es beim Strecken.""", style=LINE_CONNECTOR)
    b = "\n[Shape]\nWidth = 12 mm\nWidth.us = 0.5 in\nHeight = 15 mm\nHeight.us = 0.625 in\n"
    b += TEXT_BELOW + OUTSIDE_TEXT + "SelectMode = 0\nObjType = 1\n"
    b += "\n[User]\n"
    b += 'msvShapeCategories:  Value = "BPMN;Data"\n'
    b += UNIT_USER
    b += "DKind:  Value = MAX(0,LOOKUP(Prop.DataKind,Prop.DataKind.Format))\n"
    b += "\n[Property]\n"
    b += prop_list("DataKind", T("Datenart", "Data kind", "Tipo de datos", "Tipo di dati", "Type de données"),
                   T("Datenobjekt, Eingabe oder Ausgabe des Prozesses", "Data object, input or output of the process",
                     "Objeto de datos, entrada o salida del proceso", "Oggetto dati, input o output del processo",
                     "Objet de données, entrée ou sortie du processus"), DATA_KINDS, 0)
    b += prop_bool("Collection", T("Sammlung", "Collection", "Colección", "Raccolta", "Collection"),
                   T("Mehrere Daten derselben Art", "Several data items of the same kind", "Varios datos del mismo tipo",
                     "Più dati dello stesso tipo", "Plusieurs données du même type"))
    b += "\n[Actions]\n"
    b += actions_list("Kind", "DataKind", T("Datenart", "Data kind", "Tipo de datos", "Tipo di dati", "Type de données"), DATA_KINDS, "User.DKind")
    b += action_toggle("Coll", "Collection", T("Sammlung", "Collection", "Colección", "Raccolta", "Collection"))
    b += CONN4
    u = "Sheet.1!User.U"
    b += "\n[Part Body]\n"
    b += section({}, f"MoveTo  X = 0; Y = 0\nLineTo  X = Width; Y = 0\nLineTo  X = Width; Y = Height-{u}*3\n"
                     f"LineTo  X = Width-{u}*3; Y = Height\nLineTo  X = 0; Y = Height\nLineTo  X = 0; Y = 0\n", "das Blatt mit abgeschnittener Ecke")
    b += "\n[Part Ink]\n\n[Shape]\n" + INK_SHAPE
    b += section({"NoFill": "TRUE"}, f"MoveTo  X = Width-{u}*3; Y = Height\nLineTo  X = Width-{u}*3; Y = Height-{u}*3\nLineTo  X = Width; Y = Height-{u}*3\n",
                 "das Eselsohr")
    X, Y = mm_xy(1.2, 1.4)
    arrow = [(0, 1.0), (1.6, 1.0), (1.6, 0), (3.4, 1.6), (1.6, 3.2), (1.6, 2.2), (0, 2.2)]
    b += section({"NoShow": "Sheet.1!User.DKind<>1", "NoFill": "TRUE"}, poly_rows(arrow, X=X, Y=Y), "Eingabe: hohler Pfeil")
    b += section({"NoShow": "Sheet.1!User.DKind<>2"}, poly_rows(arrow, X=X, Y=Y), "Ausgabe: gefüllter Pfeil")
    Xc = lambda v: f"Width*0.5+{u}*{n(v)}" if v >= 0 else f"Width*0.5-{u}*{n(-v)}"
    Yc = lambda v: f"{u}*{n(v)}"
    b += section({"NoShow": "NOT(Prop.Collection)".replace("Prop.", "Sheet.1!Prop.")},
                 "".join(poly_rows([(x, 1.0), (x + 0.6, 1.0), (x + 0.6, 4.0), (x, 4.0)], X=Xc, Y=Yc) for x in (-1.7, -0.3, 1.1)),
                 "Sammlung: drei senkrechte Balken")
    m.body = b
    return m


# ---- flows: dynamic connectors (ObjType 2, the app routes them) with the ends of the norm

FLOW_SHAPE = """
[Shape]
BeginX = 0 mm
BeginY = 0 mm
EndX = 40 mm
EndX.us = 1.5 in
EndY = 20 mm
EndY.us = 0.75 in
Width = GUARD(EndX-BeginX)
Height = GUARD(EndY-BeginY)
Angle = GUARD(0DA)
ObjType = 2
ShapeSplittable = 1
GlueType = 2
ShapeRouteStyle = 0
ConLineRouteExt = 0
ConFixedCode = 0
NoAlignBox = TRUE
DynFeedback = 2
TxtWidth = 30 mm
TxtWidth.us = 1.25 in
TxtHeight = 8 mm
TxtHeight.us = 0.3 in
TxtPinX = Controls.TextPosition
TxtPinY = Controls.TextPosition.Y
TxtLocPinX = TxtWidth*0.5
TxtLocPinY = TxtHeight*0.5
QuickStyleType = 3
"""

FLOW_TAIL = """
[Geometry]
NoFill = TRUE
RelMoveTo  X = 0; Y = 0
RelLineTo  X = 0.5; Y = 0
RelLineTo  X = 0.5; Y = 1
RelLineTo  X = 1; Y = 1

[Controls]
TextPosition:  X = Width*0.5; Y = Height*0.5
        XDyn = Controls.TextPosition; YDyn = Controls.TextPosition.Y
        XCon = IF(OR(STRSAME(SHAPETEXT(TheText),""),HideText),5,0); YCon = 0; CanGlue = FALSE
        Tip.de = "Text verschieben"
        Tip.en = "Move the text"
        Tip.es = "Mover el texto"
        Tip.it = "Sposta il testo"
        Tip.fr = "Déplacer le texte"
"""

FLOW_TYPES = [
    T("Normal", "Normal", "Normal", "Normale", "Normal"),
    T("Bedingt", "Conditional", "Condicional", "Condizionale", "Conditionnel"),
    T("Standard", "Default", "Predeterminado", "Predefinito", "Par défaut"),
]
DIRECTIONS = [
    T("Ohne Richtung", "No direction", "Sin dirección", "Senza direzione", "Sans direction"),
    T("Eine Richtung", "One way", "Una dirección", "Una direzione", "Une direction"),
    T("Beide Richtungen", "Both ways", "Ambas direcciones", "Entrambe le direzioni", "Deux directions"),
]


def flow_master(file, nameu, name, prompt, keywords, comment, cells, props="", user="", actions="", category="BPMN;Flow"):
    m = Master(file, nameu, name, prompt, keywords, comment, style="style: Connector\n")
    b = FLOW_SHAPE + cells
    b += f'\n[User]\nmsvShapeCategories:  Value = "{category}"\n' + user
    if props:
        b += "\n[Property]\n" + props
    if actions:
        b += "\n[Actions]\n" + actions
    b += FLOW_TAIL
    m.body = b
    return m


def sequence_flow():
    return flow_master(
        "sequence_flow", "Sequence flow",
        T("Sequenzfluss", "Sequence flow", "Flujo de secuencia", "Flusso di sequenza", "Flux de séquence"),
        T("Die Reihenfolge zweier Aktivitäten, Ereignisse oder Gateways. Bedingt oder Standard wählen Sie im Kontextmenü.",
          "The order of two activities, events or gateways. Choose conditional or default in the context menu.",
          "El orden de dos actividades, eventos o compuertas. Elija condicional o predeterminado en el menú contextual.",
          "L'ordine di due attività, eventi o gateway. Scegli condizionale o predefinito nel menu contestuale.",
          "L'ordre de deux activités, événements ou passerelles. Choisissez conditionnel ou par défaut dans le menu contextuel."),
        T("Sequenzfluss, Fluss, Reihenfolge, Pfeil, Verbinder, bedingt, BPMN",
          "sequence flow, flow, order, arrow, connector, conditional, BPMN",
          "flujo de secuencia, flujo, orden, flecha, conector, condicional, BPMN",
          "flusso di sequenza, flusso, ordine, freccia, connettore, condizionale, BPMN",
          "flux de séquence, flux, ordre, flèche, connecteur, conditionnel, BPMN"),
        """Sequenzfluss (BPMN 2.0, SH-015): ein dynamischer Verbinder mit gefüllter Spitze.  Die
Flussart steht in den Shape-Daten und im Kontextmenü: bedingt (hohle Raute am Anfang) oder
Standard (Schrägstrich am Anfang).  Spitzen und Linie sind fest, weil sie die Norm ausmachen
(Kontur hätte sonst offene Spitzen wie der Nachrichtenfluss).  Nummern der Linienenden wie in
Visio 16 (gemessen 2026-11-28): 13 schmale gefüllte Spitze, 22 hohle Raute, 9 Schrägstrich.""",
        "LinePattern = 1\nEndArrow = 13\nBeginArrow = IF(User.F=1,22,IF(User.F=2,9,0))\nBeginArrowSize = 2\nEndArrowSize = 2\n",
        props=prop_list("FlowType", T("Flussart", "Flow type", "Tipo de flujo", "Tipo di flusso", "Type de flux"),
                        T("Normal, bedingt oder Standardfluss eines Gateways", "Normal, conditional or the default flow of a gateway",
                          "Normal, condicional o el flujo predeterminado de una compuerta", "Normale, condizionale o il flusso predefinito di un gateway",
                          "Normal, conditionnel ou le flux par défaut d'une passerelle"), FLOW_TYPES, 0),
        user="F:  Value = MAX(0,LOOKUP(Prop.FlowType,Prop.FlowType.Format))\n",
        actions=actions_list("Flow", "FlowType", T("Flussart", "Flow type", "Tipo de flujo", "Tipo di flusso", "Type de flux"), FLOW_TYPES, "User.F"),
        category="BPMN;Flow;SequenceFlow")


def message_flow():
    return flow_master(
        "message_flow", "Message flow",
        T("Nachrichtenfluss", "Message flow", "Flujo de mensaje", "Flusso di messaggi", "Flux de messages"),
        T("Eine Nachricht zwischen zwei Pools oder ihren Elementen.", "A message between two pools or their elements.",
          "Un mensaje entre dos piscinas o sus elementos.", "Un messaggio tra due pool o i loro elementi.",
          "Un message entre deux bassins ou leurs éléments."),
        T("Nachrichtenfluss, Nachricht, Kommunikation, gestrichelt, Pool, BPMN",
          "message flow, message, communication, dashed, pool, BPMN",
          "flujo de mensaje, mensaje, comunicación, discontinuo, piscina, BPMN",
          "flusso di messaggi, messaggio, comunicazione, tratteggiato, pool, BPMN",
          "flux de messages, message, communication, pointillé, bassin, BPMN"),
        """Nachrichtenfluss (BPMN 2.0, SH-015): ein gestrichelter dynamischer Verbinder mit hohlem
Kreis am Anfang (Linienende 20) und hohler Spitze am Ende (14), beides fest (die Norm).""",
        "LinePattern = 2\nBeginArrow = 20\nEndArrow = 14\nBeginArrowSize = 2\nEndArrowSize = 2\n",
        category="BPMN;Flow;MessageFlow")


def association():
    return flow_master(
        "association", "Association",
        T("Assoziation", "Association", "Asociación", "Associazione", "Association"),
        T("Verbindet Daten oder eine Textanmerkung mit einem Element. Die Richtung wählen Sie im Kontextmenü.",
          "Links data or a text annotation to an element. Choose the direction in the context menu.",
          "Vincula datos o una anotación de texto con un elemento. Elija la dirección en el menú contextual.",
          "Collega dati o un'annotazione di testo a un elemento. Scegli la direzione nel menu contestuale.",
          "Relie des données ou une annotation textuelle à un élément. Choisissez la direction dans le menu contextuel."),
        T("Assoziation, Verbindung, gepunktet, Daten, Anmerkung, BPMN",
          "association, link, dotted, data, annotation, BPMN",
          "asociación, vínculo, punteado, datos, anotación, BPMN",
          "associazione, collegamento, punteggiato, dati, annotazione, BPMN",
          "association, lien, pointillé, données, annotation, BPMN"),
        """Assoziation (BPMN 2.0, SH-015): ein gepunkteter dynamischer Verbinder, ohne, mit einer oder
mit zwei offenen Spitzen (Shape-Daten und Kontextmenü: Richtung).""",
        "LinePattern = 3\nBeginArrow = IF(User.D=2,1,0)\nEndArrow = IF(User.D>=1,1,0)\nBeginArrowSize = 2\nEndArrowSize = 2\n",
        props=prop_list("Direction", T("Richtung", "Direction", "Dirección", "Direzione", "Direction"),
                        T("Ob die Assoziation eine Richtung zeigt", "Whether the association shows a direction", "Si la asociación muestra una dirección",
                          "Se l'associazione mostra una direzione", "Si l'association indique une direction"), DIRECTIONS, 0),
        user="D:  Value = MAX(0,LOOKUP(Prop.Direction,Prop.Direction.Format))\n",
        actions=actions_list("Dir", "Direction", T("Richtung", "Direction", "Dirección", "Direzione", "Direction"), DIRECTIONS, "User.D"),
        category="BPMN;Flow;Association")


# ---- message, data store, text annotation, group, expanded sub-process

def message_master():
    m = Master("message", "Message",
               T("Nachricht", "Message", "Mensaje", "Messaggio", "Message"),
               T("Der Inhalt einer Nachricht zwischen zwei Beteiligten.", "The content of a message between two participants.",
                 "El contenido de un mensaje entre dos participantes.", "Il contenuto di un messaggio tra due partecipanti.",
                 "Le contenu d'un message entre deux participants."),
               T("Nachricht, Brief, Umschlag, Mitteilung, BPMN", "message, letter, envelope, notice, BPMN",
                 "mensaje, carta, sobre, aviso, BPMN", "messaggio, lettera, busta, avviso, BPMN", "message, lettre, enveloppe, avis, BPMN"),
               """Nachricht (BPMN 2.0, SH-015): ein Umschlag, 14 x 10 mm, der Text darunter.  Teile wie bei den
Ereignissen: Body (Umschlag aus dem Design), Ink (die Klappe in der Linienfarbe von Body).""", style=LINE_CONNECTOR)
    b = "\n[Shape]\nWidth = 14 mm\nWidth.us = 0.55 in\nHeight = 10 mm\nHeight.us = 0.4 in\n"
    b += TEXT_BELOW + OUTSIDE_TEXT + "SelectMode = 0\nObjType = 1\n"
    b += '\n[User]\nmsvShapeCategories:  Value = "BPMN;Message"\n'
    b += CONN4
    b += "\n[Part Body]\n" + section({}, poly_rows([(0, 0), (1, 0), (1, 1), (0, 1)]), "der Umschlag")
    b += "\n[Part Ink]\n\n[Shape]\n" + INK_SHAPE
    b += section({"NoFill": "TRUE"}, poly_rows([(0, 1), (0.5, 0.45), (1, 1)], close=False), "die Klappe")
    m.body = b
    return m


def data_store_master():
    m = Master("data_store", "Data store",
               T("Datenspeicher", "Data store", "Almacén de datos", "Archivio dati", "Stockage de données"),
               T("Daten, die über den Prozess hinaus gespeichert bleiben, zum Beispiel eine Datenbank.",
                 "Data that stays stored beyond the process, for example a database.",
                 "Datos que permanecen almacenados más allá del proceso, por ejemplo una base de datos.",
                 "Dati che restano memorizzati oltre il processo, ad esempio un database.",
                 "Données qui restent stockées au-delà du processus, par exemple une base de données."),
               T("Datenspeicher, Datenbank, Speicher, Daten, Zylinder, BPMN", "data store, database, storage, data, cylinder, BPMN",
                 "almacén de datos, base de datos, almacenamiento, datos, cilindro, BPMN",
                 "archivio dati, database, memoria, dati, cilindro, BPMN", "stockage de données, base de données, stockage, données, cylindre, BPMN"),
               """Datenspeicher (BPMN 2.0, SH-015): ein stehender Zylinder, 16 x 14 mm, der Text darunter; Body ist
der Umriss, Ink zeichnet die vordere Kante des Deckels und zwei Ringe darunter.""", style=LINE_CONNECTOR)
    b = "\n[Shape]\nWidth = 16 mm\nWidth.us = 0.625 in\nHeight = 14 mm\nHeight.us = 0.55 in\n"
    b += TEXT_BELOW + OUTSIDE_TEXT + "SelectMode = 0\nObjType = 1\n"
    b += '\n[User]\nmsvShapeCategories:  Value = "BPMN;Data;DataStore"\n'
    b += CONN4
    e = 0.14
    arc = lambda y0, ym: f"EllipticalArcTo  X = Width; Y = {fy(y0)}; A = Width*0.5; B = {fy(ym)}; C = 0 deg; D = Width/(Height*{n(2 * e)})\n"
    body = (f"MoveTo  X = 0; Y = {fy(e)}\nLineTo  X = 0; Y = {fy(1 - e)}\n" + arc(1 - e, 1) +
            f"LineTo  X = Width; Y = {fy(e)}\n"
            f"EllipticalArcTo  X = 0; Y = {fy(e)}; A = Width*0.5; B = 0; C = 0 deg; D = Width/(Height*{n(2 * e)})\n")
    b += "\n[Part Body]\n" + section({}, body, "der Zylinder")
    b += "\n[Part Ink]\n\n[Shape]\n" + INK_SHAPE
    rings = "".join(f"MoveTo  X = 0; Y = {fy(y)}\n" + arc(y, y - e) for y in (1 - e, 1 - 1.9 * e, 1 - 2.8 * e))
    b += section({"NoFill": "TRUE"}, rings, "die vordere Kante des Deckels und zwei Ringe")
    m.body = b
    return m


def text_annotation_master():
    m = Master("text_annotation", "Text annotation",
               T("Textanmerkung", "Text annotation", "Anotación de texto", "Annotazione di testo", "Annotation textuelle"),
               T("Ein Hinweis zum Diagramm. Verbinden Sie ihn mit einer Assoziation mit dem Element, zu dem er gehört.",
                 "A note on the diagram. Link it with an association to the element it belongs to.",
                 "Una nota sobre el diagrama. Vincúlela con una asociación al elemento al que pertenece.",
                 "Una nota sul diagramma. Collegala con un'associazione all'elemento a cui si riferisce.",
                 "Une remarque sur le diagramme. Reliez-la par une association à l'élément concerné."),
               T("Textanmerkung, Anmerkung, Notiz, Kommentar, Hinweis, BPMN", "text annotation, annotation, note, comment, remark, BPMN",
                 "anotación de texto, anotación, nota, comentario, BPMN", "annotazione di testo, annotazione, nota, commento, BPMN",
                 "annotation textuelle, annotation, note, commentaire, remarque, BPMN"),
               """Textanmerkung (BPMN 2.0, SH-015): eine offene eckige Klammer links, der Text daneben, 36 x 16 mm.
Eine reine Linie: Formatvorlage Connector mit QuickStyleType 3 und Linie 2 der Verbinder-Liste in
Variantenfarbe 1, so ist sie auch in Designs ohne Shape-Linien da; die Schrift ebenfalls aus der
Verbinder-Liste (dunkel auf der Seite).""",
               text=T("Anmerkung", "Annotation", "Anotación", "Annotazione", "Annotation"),
               style="line_style: Connector\nfill_style: Normal\ntext_style: Normal\n")
    b = "\n[Shape]\nWidth = 36 mm\nWidth.us = 1.5 in\nHeight = 16 mm\nHeight.us = 0.625 in\n"
    b += "TxtWidth = Width-User.U*3\nTxtHeight = Height\nTxtPinX = User.U*2\nTxtPinY = Height*0.5\nTxtLocPinX = 0\nTxtLocPinY = TxtHeight*0.5\n"
    b += "QuickStyleType = 3\nQuickStyleLineMatrix = 2\nQuickStyleLineColor = 100\nQuickStyleFillMatrix = 100\nQuickStyleFontMatrix = 100\n"
    b += "BeginArrow = 0\nEndArrow = 0\nObjType = 1\n"
    b += '\n[User]\nmsvShapeCategories:  Value = "BPMN;Artifact;TextAnnotation"\n' + UNIT_USER
    b += "\n[Paragraph]\nRow  HorzAlign = 0\n"
    b += section({"NoFill": "TRUE"}, "MoveTo  X = User.U*4; Y = 0\nLineTo  X = 0; Y = 0\nLineTo  X = 0; Y = Height\nLineTo  X = User.U*4; Y = Height\n",
                 "die Klammer")
    b += "\n[Connection]\nRow  X = 0; Y = Height*0.5; DirX = 1; DirY = 0\n"
    m.body = b
    return m


def group_master():
    m = Master("group", "Group",
               T("Gruppe", "Group", "Grupo", "Gruppo", "Groupe"),
               T("Fasst Elemente zusammen, die inhaltlich zusammengehören; sie ändert den Ablauf nicht.",
                 "Groups elements that belong together; it does not change the flow.",
                 "Agrupa elementos que van juntos; no cambia el flujo.", "Raggruppa elementi che vanno insieme; non cambia il flusso.",
                 "Regroupe des éléments qui vont ensemble ; elle ne change pas le flux."),
               T("Gruppe, Gruppierung, Rahmen, Kategorie, gestrichelt, BPMN", "group, grouping, frame, category, dashed, BPMN",
                 "grupo, agrupación, marco, categoría, BPMN", "gruppo, raggruppamento, cornice, categoria, BPMN",
                 "groupe, regroupement, cadre, catégorie, BPMN"),
               """Gruppe (BPMN 2.0, SH-015): ein Rechteck mit runden Ecken, Strich-Punkt-Linie, ohne Füllung,
60 x 40 mm, der Text oben.  Eine reine Linie wie die Textanmerkung (Connector, QuickStyleType 3,
Linie 2 in Variantenfarbe 1); die Linienart ist fest (4, Strich-Punkt), weil sie die Norm ausmacht.""",
               text=T("Gruppe", "Group", "Grupo", "Gruppo", "Groupe"),
               style="line_style: Connector\nfill_style: Normal\ntext_style: Normal\n")
    b = "\n[Shape]\nWidth = 60 mm\nWidth.us = 2.5 in\nHeight = 40 mm\nHeight.us = 1.5 in\n"
    b += "TxtWidth = Width-User.U*6\nTxtHeight = 8 mm\nTxtHeight.us = 0.3 in\nTxtPinX = Width*0.5\nTxtPinY = Height-User.U*1\nTxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight\nVerticalAlign = 0\n"
    b += "QuickStyleType = 3\nQuickStyleLineMatrix = 2\nQuickStyleLineColor = 100\nQuickStyleFillMatrix = 100\nQuickStyleFontMatrix = 100\n"
    b += "LinePattern = 4\nBeginArrow = 0\nEndArrow = 0\n"
    b += '\n[User]\nmsvShapeCategories:  Value = "BPMN;Artifact;Group"\n' + UNIT_USER
    b += section({"NoFill": "TRUE"}, rounded_rows(0, 3).replace("Sheet.1!", ""), "das Rechteck mit runden Ecken")
    m.body = b
    return m


SUB_KINDS = [
    T("Teilprozess", "Sub-process", "Subproceso", "Sottoprocesso", "Sous-processus"),
    T("Transaktion", "Transaction", "Transacción", "Transazione", "Transaction"),
    T("Ereignis-Teilprozess", "Event sub-process", "Subproceso de evento", "Sottoprocesso di evento", "Sous-processus événementiel"),
]


def expanded_master():
    m = Master("expanded_subprocess", "Expanded sub-process",
               T("Aufgeklappter Teilprozess", "Expanded sub-process", "Subproceso expandido", "Sottoprocesso espanso", "Sous-processus développé"),
               T("Ein Teilprozess, dessen Ablauf sichtbar ist; er nimmt die Elemente auf, die Sie hineinziehen. Transaktion und Ereignis-Teilprozess wählen Sie im Kontextmenü.",
                 "A sub-process with its flow shown; it holds the elements you drag into it. Choose transaction or event sub-process in the context menu.",
                 "Un subproceso con su flujo visible; contiene los elementos que arrastre a él. Elija transacción o subproceso de evento en el menú contextual.",
                 "Un sottoprocesso con il flusso visibile; contiene gli elementi che vi trascini. Scegli transazione o sottoprocesso di evento nel menu contestuale.",
                 "Un sous-processus dont le flux est visible ; il contient les éléments que vous y faites glisser. Choisissez transaction ou sous-processus événementiel dans le menu contextuel."),
               T("Teilprozess, aufgeklappt, Container, Transaktion, Ereignis-Teilprozess, BPMN",
                 "sub-process, expanded, container, transaction, event sub-process, BPMN",
                 "subproceso, expandido, contenedor, transacción, subproceso de evento, BPMN",
                 "sottoprocesso, espanso, contenitore, transazione, sottoprocesso di evento, BPMN",
                 "sous-processus, développé, conteneur, transaction, sous-processus événementiel, BPMN"),
               """Aufgeklappter Teilprozess (BPMN 2.0, SH-015): ein Container (ST-01) mit runden Ecken, 90 x 55 mm,
der Titel oben links.  Die Art steht in den Shape-Daten und im Kontextmenü: Transaktion zeichnet
einen zweiten Rand innen, Ereignis-Teilprozess einen gepunkteten Rand (Body ohne Linie, Ink mit
Linienart 3).  Ein Container- und ein Kopfzeilenstil (die App bietet keine Stil-Galerie an).""",
               text=T("Teilprozess", "Sub-process", "Subproceso", "Sottoprocesso", "Sous-processus"))
    b = "\n[Shape]\nWidth = 90 mm\nWidth.us = 3.5 in\nHeight = 55 mm\nHeight.us = 2.2 in\n"
    b += "TxtWidth = Width-User.U*8\nTxtHeight = 8 mm\nTxtHeight.us = 0.3 in\nTxtPinX = User.U*4\nTxtPinY = Height-User.U*2\nTxtLocPinX = 0\nTxtLocPinY = TxtHeight\nVerticalAlign = 0\n"
    b += "SelectMode = 0\nObjType = 1\n"
    b += "\n[User]\n"
    b += """msvStructureType:                 Value = "Container"
msvShapeCategories:               Value = "BPMN;Activity;SubProcess"
msvSDContainerMargin:             Value = 6 mm
                                  Value.us = 0.25 in
msvSDContainerResize:             Value = 1
msvSDContainerLocked:             Value = FALSE
msvSDContainerNoHighlight:        Value = FALSE
msvSDContainerNoRibbon:           Value = FALSE
msvSDContainerStyle:              Value = 1
msvSDContainerStyleCount:         Value = 1
msvSDHeadingStyle:                Value = 1
msvSDHeadingStyleCount:           Value = 1
msvSDContainerRequiredCategories: Value = ""
msvSDContainerExcludedCategories: Value = "DoNotContain"
"""
    b += UNIT_USER
    b += "Act:    Value = MAX(0,LOOKUP(Prop.SubKind,Prop.SubKind.Format))\n"
    b += "Bare:   Value = Sheet.2!LinePattern=0\n"
    b += "\n[Property]\n"
    b += prop_list("SubKind", T("Art", "Kind", "Clase", "Genere", "Genre"),
                   T("Teilprozess, Transaktion oder Ereignis-Teilprozess", "Sub-process, transaction or event sub-process",
                     "Subproceso, transacción o subproceso de evento", "Sottoprocesso, transazione o sottoprocesso di evento",
                     "Sous-processus, transaction ou sous-processus événementiel"), SUB_KINDS, 0)
    b += "\n[Actions]\n"
    b += actions_list("Kind", "SubKind", T("Art", "Kind", "Clase", "Genere", "Genre"), SUB_KINDS, "User.Act")
    b += CONN4
    b += "\n[Part Body]\n" + section({"NoLine": "Sheet.1!User.Act=2"}, rounded_rows(0, 3), "das Rechteck mit runden Ecken")
    b += "\n[Part Ink]\n\n[Shape]\n" + INK_SHAPE.replace("LinePattern = 1\n", "LinePattern = IF(Sheet.1!User.Act=2,3,1)\n")
    b += section({"NoShow": "Sheet.1!User.Act<>1", "NoFill": "TRUE"}, rounded_rows(0.9, 2.1), "Transaktion: zweiter Rand innen")
    b += section({"NoShow": "Sheet.1!User.Act<>2", "NoFill": "TRUE"}, rounded_rows(0, 3), "Ereignis-Teilprozess: gepunkteter Rand")
    m.body = b
    return m


def pool_copy(folder, nameu, name, prompt, keywords, text, what):
    """a copy of cff/swimlane.master (a lane: the app builds the cross-functional flowchart around
    it when it is dropped outside one) under its own names"""
    src = open(os.path.join(HERE, "cff", "swimlane.master"), encoding="utf-8").read()
    body = src[src.index("\n[Shape]"):]
    out = GEN + f"# {what}: eine Kopie von cff/swimlane.master mit eigenen Namen (die App baut beim Ablegen\n"
    out += "# außerhalb eines Flussdiagramms den Pool samt Bahnen darum, wie bei der Bahn).\n"
    out += f"master: {nameu}\n" + tr(name, "name") + tr(prompt, "prompt") + tr(keywords, "keywords") + tr(text, "text") + body
    with open(os.path.join(HERE, folder, "pool.master"), "w", encoding="utf-8", newline="\n") as f:
        f.write(out)


def stencil_txt(folder, nameu, file, name, category, masters, quick, comment):
    out = GEN
    for line in comment.strip().split("\n"):
        out += f"# {line}\n"
    out += f"stencil: {nameu}\nfile: {file}\n" + tr(name, "name") + f"category: {category}\nmasters: {', '.join(masters)}\nquick: {quick}\n"
    with open(os.path.join(HERE, folder, "stencil.txt"), "w", encoding="utf-8", newline="\n") as f:
        f.write(out)


def write_bpmn():
    folder = "bpmn"
    os.makedirs(os.path.join(HERE, folder), exist_ok=True)
    masters = []
    masters.append(task_master(
        "task", "Task", 0,
        T("Aufgabe", "Task", "Tarea", "Task", "Tâche"),
        T("Eine Tätigkeit im Prozess. Aufgabentyp, Schleife und Art wählen Sie im Kontextmenü.",
          "An activity in the process. Choose the task type, loop and kind in the context menu.",
          "Una actividad del proceso. Elija el tipo de tarea, el bucle y la clase en el menú contextual.",
          "Un'attività del processo. Scegli il tipo di task, il ciclo e il genere nel menu contestuale.",
          "Une activité du processus. Choisissez le type de tâche, la boucle et le genre dans le menu contextuel."),
        T("Aufgabe, Tätigkeit, Aktivität, Benutzer, Service, Skript, BPMN",
          "task, activity, user, service, script, manual, BPMN",
          "tarea, actividad, usuario, servicio, script, manual, BPMN",
          "task, attività, utente, servizio, script, manuale, BPMN",
          "tâche, activité, utilisateur, service, script, manuelle, BPMN"),
        T("Aufgabe", "Task", "Tarea", "Task", "Tâche"), "Aufgabe"))
    masters.append(gateway_master())
    masters.append(event_master(
        "start_event", "Start event", 0,
        T("Startereignis", "Start event", "Evento de inicio", "Evento di inizio", "Événement de début"),
        T("Hier beginnt der Prozess. Art und Auslöser wählen Sie im Kontextmenü.",
          "The process starts here. Choose the type and trigger in the context menu.",
          "Aquí empieza el proceso. Elija el tipo y el desencadenante en el menú contextual.",
          "Qui inizia il processo. Scegli il tipo e l'innesco nel menu contestuale.",
          "Le processus commence ici. Choisissez le type et le déclencheur dans le menu contextuel."),
        T("Startereignis, Start, Beginn, Ereignis, Nachricht, Zeitgeber, BPMN",
          "start event, start, begin, event, message, timer, BPMN",
          "evento de inicio, inicio, comienzo, evento, mensaje, temporizador, BPMN",
          "evento di inizio, inizio, avvio, evento, messaggio, timer, BPMN",
          "événement de début, début, départ, événement, message, minuterie, BPMN"), "Startereignis"))
    masters.append(event_master(
        "intermediate_event", "Intermediate event", 2,
        T("Zwischenereignis", "Intermediate event", "Evento intermedio", "Evento intermedio", "Événement intermédiaire"),
        T("Etwas, das während des Prozesses eintritt oder ausgelöst wird. Art und Auslöser wählen Sie im Kontextmenü.",
          "Something that happens or is triggered during the process. Choose the type and trigger in the context menu.",
          "Algo que ocurre o se desencadena durante el proceso. Elija el tipo y el desencadenante en el menú contextual.",
          "Qualcosa che accade o viene innescato durante il processo. Scegli il tipo e l'innesco nel menu contestuale.",
          "Quelque chose qui survient ou est déclenché pendant le processus. Choisissez le type et le déclencheur dans le menu contextuel."),
        T("Zwischenereignis, Ereignis, eintretend, auslösend, Zeitgeber, Nachricht, BPMN",
          "intermediate event, event, catching, throwing, timer, message, BPMN",
          "evento intermedio, evento, captura, lanzamiento, temporizador, mensaje, BPMN",
          "evento intermedio, evento, cattura, lancio, timer, messaggio, BPMN",
          "événement intermédiaire, événement, réception, émission, minuterie, message, BPMN"), "Zwischenereignis"))
    masters.append(event_master(
        "end_event", "End event", 5,
        T("Endereignis", "End event", "Evento de fin", "Evento di fine", "Événement de fin"),
        T("Hier endet ein Pfad des Prozesses. Den Auslöser wählen Sie im Kontextmenü.",
          "A path of the process ends here. Choose the trigger in the context menu.",
          "Aquí termina un camino del proceso. Elija el desencadenante en el menú contextual.",
          "Qui termina un percorso del processo. Scegli l'innesco nel menu contestuale.",
          "Un chemin du processus se termine ici. Choisissez le déclencheur dans le menu contextuel."),
        T("Endereignis, Ende, Schluss, Ereignis, Terminierung, Fehler, BPMN",
          "end event, end, finish, event, terminate, error, BPMN",
          "evento de fin, fin, final, evento, terminación, error, BPMN",
          "evento di fine, fine, termine, evento, terminazione, errore, BPMN",
          "événement de fin, fin, terminaison, événement, erreur, BPMN"), "Endereignis"))
    masters.append(task_master(
        "collapsed_subprocess", "Collapsed sub-process", 1,
        T("Zugeklappter Teilprozess", "Collapsed sub-process", "Subproceso contraído", "Sottoprocesso compresso", "Sous-processus réduit"),
        T("Ein Teilprozess, dessen Einzelheiten verborgen sind. Art, Schleife und ad hoc wählen Sie im Kontextmenü.",
          "A sub-process whose details are hidden. Choose the kind, loop and ad hoc in the context menu.",
          "Un subproceso cuyos detalles están ocultos. Elija la clase, el bucle y ad hoc en el menú contextual.",
          "Un sottoprocesso i cui dettagli sono nascosti. Scegli il genere, il ciclo e ad hoc nel menu contestuale.",
          "Un sous-processus dont les détails sont masqués. Choisissez le genre, la boucle et ad hoc dans le menu contextuel."),
        T("Teilprozess, Unterprozess, zugeklappt, Plus, Transaktion, BPMN",
          "sub-process, subprocess, collapsed, plus, transaction, BPMN",
          "subproceso, contraído, más, transacción, BPMN",
          "sottoprocesso, compresso, più, transazione, BPMN",
          "sous-processus, réduit, plus, transaction, BPMN"),
        T("Teilprozess", "Sub-process", "Subproceso", "Sottoprocesso", "Sous-processus"), "Zugeklappter Teilprozess"))
    masters.append(expanded_master())
    masters.append(text_annotation_master())
    masters.append(sequence_flow())
    masters.append(association())
    masters.append(message_flow())
    masters.append(message_master())
    masters.append(data_object_master())
    masters.append(data_store_master())
    masters.append(group_master())
    for m in masters:
        m.write(folder)
    pool_copy(folder, "Pool/Lane",
              T("Pool / Bahn", "Pool / Lane", "Piscina / Carril", "Pool / Corsia", "Bassin / Couloir"),
              T("Ein Pool für einen Beteiligten mit Bahnen für Rollen. Ziehen Sie ihn auf die Seite, weitere Bahnen fügen Sie im Register hinzu.",
                "A pool for a participant with lanes for roles. Drag it onto the page and add more lanes from the tab.",
                "Una piscina para un participante con carriles para roles. Arrástrela a la página y añada carriles desde la ficha.",
                "Un pool per un partecipante con corsie per i ruoli. Trascinalo sulla pagina e aggiungi corsie dalla scheda.",
                "Un bassin pour un participant avec des couloirs pour les rôles. Faites-le glisser sur la page et ajoutez des couloirs depuis l'onglet."),
              T("Pool, Bahn, Lane, Beteiligter, Rolle, Swimlane, BPMN",
                "pool, lane, participant, role, swimlane, BPMN",
                "piscina, carril, participante, rol, calle, BPMN",
                "pool, corsia, partecipante, ruolo, swimlane, BPMN",
                "bassin, couloir, participant, rôle, swimlane, BPMN"),
              T("Beteiligter", "Participant", "Participante", "Partecipante", "Participant"), "Pool / Bahn (BPMN 2.0, SH-015)")
    files = [m.file for m in masters] + ["pool"]
    stencil_txt(folder, "BPMN Basic Shapes", "bpmn",
                T("BPMN-Grundelemente", "BPMN basic elements", "Elementos básicos de BPMN", "Elementi di base BPMN", "Éléments de base BPMN"),
                "flowchart", files, 6,
                """BPMN-Grundelemente (SH-015, JD27): die Elemente der BPMN 2.0 in ihrer Normform (FEATURES.md F2),
Farben, Linien und Schrift aus dem Design.  Ereignisart, Auslöser, Aufgaben- und Gateway-Typ
wählt das Kontextmenü (Actions mit FlyoutChild), siehe make_process.py.""")
    return files


# =============================================================================== EPK
# Ereignisgesteuerte Prozesskette in der verbreiteten erweiterten Form (eEPK).  The element kinds
# keep their usual colours as variant colours of the design (QuickStyleFillColor 100-106: in
# NetLab Signalblau, Petrol, Ocker, Ziegel, Violett, Oliv, Schiefer): events violet, functions
# teal, organisation ochre, information blue, systems slate.

EPC_SIZE = "\n[Shape]\nWidth = 36 mm\nWidth.us = 1.5 in\nHeight = 20 mm\nHeight.us = 0.8 in\n"
EPC_TEXT = "TxtWidth = Width*0.86\nTxtHeight = Height*0.86\nTxtPinX = Width*0.5\nTxtPinY = Height*0.5\nTxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\n"


def colour(c):
    return f"QuickStyleFillColor = {c}\nQuickStyleLineColor = {c}\n"


def epc_simple(file, nameu, name, prompt, keywords, text, comment, colour_no, geometry, category, size=EPC_SIZE, txt=EPC_TEXT, user=""):
    """a single shape of the design (style Normal) in a variant colour"""
    m = Master(file, nameu, name, prompt, keywords, comment, text=text)
    b = size + txt + colour(colour_no) + "ObjType = 1\nShapeSplit = 1\n"
    b += f'\n[User]\nmsvShapeCategories:  Value = "{category}"\n' + user
    b += geometry + CONN4
    m.body = b
    return m


def epc_group(file, nameu, name, prompt, keywords, text, comment, colour_no, body, ink, category, size=EPC_SIZE, txt=EPC_TEXT,
              extra_shape="", extra=""):
    """Body (outline and fill of the design in a variant colour) and Ink (inner lines in the line
    colour of Body) as for BPMN"""
    m = Master(file, nameu, name, prompt, keywords, comment, text=text)
    b = size + txt + extra_shape + "SelectMode = 0\nObjType = 1\nShapeSplit = 1\n"
    b += f'\n[User]\nmsvShapeCategories:  Value = "{category}"\n' + extra + CONN4
    b += "\n[Part Body]\n\n[Shape]\n" + colour(colour_no) + body
    b += "\n[Part Ink]\n\n[Shape]\n" + INK_SHAPE + ink
    m.body = b
    return m


HEXAGON = [(0, 0.5), (0.12, 0), (0.88, 0), (1, 0.5), (0.88, 1), (0.12, 1)]
LOGICS = [T("XOR", "XOR", "XOR", "XOR", "XOR"), T("UND", "AND", "Y", "E", "ET"), T("ODER", "OR", "O", "O", "OU")]


def epc_connector(file, nameu, k, name, keywords):
    m = Master(file, nameu, name,
               T("Verknüpft Abläufe: genau einer (XOR), alle (UND) oder mindestens einer (ODER). Die Art wählen Sie im Kontextmenü.",
                 "Joins or splits the flow: exactly one (XOR), all (AND) or at least one (OR). Choose the logic in the context menu.",
                 "Une o divide el flujo: exactamente uno (XOR), todos (Y) o al menos uno (O). Elija la lógica en el menú contextual.",
                 "Unisce o divide il flusso: esattamente uno (XOR), tutti (E) o almeno uno (O). Scegli la logica nel menu contestuale.",
                 "Réunit ou divise le flux : exactement un (XOR), tous (ET) ou au moins un (OU). Choisissez la logique dans le menu contextuel."),
               keywords,
               """{0} der EPK (SH-036): ein Kreis, 10 mm, mit dem Zeichen der Verknüpfung (× für XOR,
∧ für UND, ∨ für ODER).  Die Verknüpfung ist eine Shape-Daten-Liste und steht im Kontextmenü, so
wird aus jedem der drei Konnektoren jeder andere.  Teile wie bei BPMN: Body aus dem Design (in
Schiefer), Ink das Zeichen in der Linienfarbe von Body.""".format(name["de"]), style=LINE_CONNECTOR)
    b = "\n[Shape]\nWidth = 10 mm\nWidth.us = 0.4 in\nHeight = 10 mm\nHeight.us = 0.4 in\n"
    b += TEXT_BELOW + OUTSIDE_TEXT + "SelectMode = 0\nObjType = 1\n"
    b += '\n[User]\nmsvShapeCategories:  Value = "EPC;Connector"\n'
    b += "Logic:  Value = MAX(0,LOOKUP(Prop.Logic,Prop.Logic.Format))\n"
    b += "\n[Property]\n"
    b += prop_list("Logic", T("Verknüpfung", "Logic", "Lógica", "Logica", "Logique"),
                   T("XOR: genau einer, UND: alle, ODER: mindestens einer", "XOR: exactly one, AND: all, OR: at least one",
                     "XOR: exactamente uno, Y: todos, O: al menos uno", "XOR: esattamente uno, E: tutti, O: almeno uno",
                     "XOR : exactement un, ET : tous, OU : au moins un"), LOGICS, k)
    b += "\n[Actions]\n"
    b += actions_list("Logic", "Logic", T("Verknüpfung", "Logic", "Lógica", "Logica", "Logique"), LOGICS, "User.Logic")
    b += CONN4
    b += "\n[Part Body]\n\n[Shape]\n" + colour(106)
    b += section({}, ellipse_row(0.5, 0.5, 0.5, 0.5), "der Kreis")
    b += "\n[Part Ink]\n\n[Shape]\n" + INK_SHAPE
    b += section({"NoShow": "Sheet.1!User.Logic<>0"}, poly_rows(arms(4, 0.06, 0.27, 45)), "XOR: ×")
    b += section({"NoShow": "Sheet.1!User.Logic<>1"}, poly_rows([(0.27, 0.27), (0.5, 0.75), (0.73, 0.27), (0.62, 0.27), (0.5, 0.53), (0.38, 0.27)]), "UND: ∧")
    b += section({"NoShow": "Sheet.1!User.Logic<>2"}, poly_rows([(0.27, 0.73), (0.5, 0.25), (0.73, 0.73), (0.62, 0.73), (0.5, 0.47), (0.38, 0.73)]), "ODER: ∨")
    m.body = b
    return m


def epc_flow(file, nameu, name, prompt, keywords, comment, cells, category):
    return flow_master(file, nameu, name, prompt, keywords, comment, cells, category=category)


def write_epc():
    folder = "epc"
    os.makedirs(os.path.join(HERE, folder), exist_ok=True)
    ms = []
    ms.append(epc_simple(
        "event", "Event", T("Ereignis", "Event", "Evento", "Evento", "Événement"),
        T("Ein Zustand, der eine Funktion auslöst oder aus ihr folgt.", "A state that triggers a function or results from it.",
          "Un estado que desencadena una función o resulta de ella.", "Uno stato che innesca una funzione o ne deriva.",
          "Un état qui déclenche une fonction ou en résulte."),
        T("Ereignis, Zustand, EPK, Prozesskette, Sechseck", "event, state, EPC, process chain, hexagon",
          "evento, estado, EPC, cadena de procesos, hexágono", "evento, stato, EPC, catena di processo, esagono",
          "événement, état, CPE, chaîne de processus, hexagone"),
        T("Ereignis", "Event", "Evento", "Evento", "Événement"),
        "Ereignis der EPK (SH-036): ein Sechseck, 36 x 20 mm, in Violett (Variantenfarbe 5).",
        104, section({}, poly_rows(HEXAGON), "das Sechseck"), "EPC;Event"))
    ms.append(epc_simple(
        "function", "Function", T("Funktion", "Function", "Función", "Funzione", "Fonction"),
        T("Eine Tätigkeit, die Ereignisse verbindet.", "An activity between events.", "Una actividad entre eventos.",
          "Un'attività tra eventi.", "Une activité entre des événements."),
        T("Funktion, Tätigkeit, Aufgabe, EPK, Prozesskette", "function, activity, task, EPC, process chain",
          "función, actividad, tarea, EPC, cadena de procesos", "funzione, attività, compito, EPC, catena di processo",
          "fonction, activité, tâche, CPE, chaîne de processus"),
        T("Funktion", "Function", "Función", "Funzione", "Fonction"),
        "Funktion der EPK (SH-036): ein Rechteck mit runden Ecken (Radius 3 mm, Teil der Notation), 36 x\n20 mm, in Petrol (Variantenfarbe 2).",
        101, section({}, rounded_rows(0, 3).replace("Sheet.1!", ""), "das Rechteck mit runden Ecken"), "EPC;Function", user=UNIT_USER))
    for k, (file, nameu, nm, kw) in enumerate([
        ("xor", "XOR connector", T("XOR-Konnektor", "XOR connector", "Conector XOR", "Connettore XOR", "Connecteur XOR"),
         T("XOR, exklusives Oder, Konnektor, Verknüpfung, EPK", "XOR, exclusive or, connector, logic, EPC",
           "XOR, o exclusivo, conector, lógica, EPC", "XOR, o esclusivo, connettore, logica, EPC", "XOR, ou exclusif, connecteur, logique, CPE")),
        ("and", "AND connector", T("UND-Konnektor", "AND connector", "Conector Y", "Connettore E", "Connecteur ET"),
         T("UND, Konnektor, Verknüpfung, parallel, EPK", "AND, connector, logic, parallel, EPC",
           "Y, conector, lógica, paralelo, EPC", "E, connettore, logica, parallelo, EPC", "ET, connecteur, logique, parallèle, CPE")),
        ("or", "OR connector", T("ODER-Konnektor", "OR connector", "Conector O", "Connettore O", "Connecteur OU"),
         T("ODER, Konnektor, Verknüpfung, inklusiv, EPK", "OR, connector, logic, inclusive, EPC",
           "O, conector, lógica, inclusivo, EPC", "O, connettore, logica, inclusivo, EPC", "OU, connecteur, logique, inclusif, CPE")),
    ]):
        ms.append(epc_connector(file, nameu, k, nm, kw))
    u = "User.U"
    ms.append(epc_group(
        "process_path", "Process path", T("Prozesswegweiser", "Process interface", "Interfaz de proceso", "Interfaccia di processo", "Interface de processus"),
        T("Verweist auf einen anderen Prozess, der hier anschließt.", "Refers to another process that continues here.",
          "Remite a otro proceso que continúa aquí.", "Rimanda a un altro processo che prosegue qui.", "Renvoie à un autre processus qui se poursuit ici."),
        T("Prozesswegweiser, Verweis, Prozess, Schnittstelle, EPK", "process interface, reference, process, link, EPC",
          "interfaz de proceso, referencia, proceso, enlace, EPC", "interfaccia di processo, riferimento, processo, collegamento, EPC",
          "interface de processus, renvoi, processus, lien, CPE"),
        T("Prozess", "Process", "Proceso", "Processo", "Processus"),
        "Prozesswegweiser der EPK (SH-036): eine Funktion (Petrol) vor einem Ereignis-Sechseck (Violett), das\nrechts oben hervorschaut.",
        104, section({}, poly_rows([(0.16, 0.6), (0.26, 0.2), (0.9, 0.2), (1, 0.6), (0.9, 1), (0.26, 1)]), "das Sechseck dahinter"),
        "", "EPC;ProcessPath", extra=UNIT_USER))
    # the front function: a third part
    ms[-1].body = ms[-1].body.replace("\n[Part Ink]\n\n[Shape]\n" + INK_SHAPE,
                                      "\n[Part Front]\n\n[Shape]\nWidth = GUARD(Sheet.1!Width*0.84)\nHeight = GUARD(Sheet.1!Height*0.8)\n"
                                      "PinX = GUARD(Width*0.5)\nPinY = GUARD(Height*0.5)\n" + colour(101) +
                                      section({}, rounded_rows(0, 2.5), "die Funktion davor"))
    ms[-1].body = ms[-1].body.replace("TxtWidth = Width*0.86\nTxtHeight = Height*0.86\nTxtPinX = Width*0.5\nTxtPinY = Height*0.5\n",
                                      "TxtWidth = Width*0.76\nTxtHeight = Height*0.7\nTxtPinX = Width*0.42\nTxtPinY = Height*0.4\n")
    ms.append(epc_group(
        "org_unit", "Organizational unit", T("Organisationseinheit", "Organizational unit", "Unidad organizativa", "Unità organizzativa", "Unité organisationnelle"),
        T("Wer eine Funktion ausführt: eine Abteilung oder ein Team.", "Who performs a function: a department or a team.",
          "Quién realiza una función: un departamento o un equipo.", "Chi esegue una funzione: un reparto o un team.",
          "Qui exécute une fonction : un service ou une équipe."),
        T("Organisationseinheit, Abteilung, Team, Zuständigkeit, EPK", "organizational unit, department, team, responsibility, EPC",
          "unidad organizativa, departamento, equipo, responsabilidad, EPC", "unità organizzativa, reparto, team, responsabilità, EPC",
          "unité organisationnelle, service, équipe, responsabilité, CPE"),
        T("Abteilung", "Department", "Departamento", "Reparto", "Service"),
        "Organisationseinheit der EPK (SH-036): eine Ellipse mit einem senkrechten Strich links, 36 x 20 mm,\nin Ocker (Variantenfarbe 3).",
        102, section({}, ellipse_row(0.5, 0.5, 0.5, 0.5), "die Ellipse"),
        section({"NoFill": "TRUE"}, poly_rows([(0.17, 0.12), (0.17, 0.88)], close=False), "der Strich links"), "EPC;OrgUnit"))
    ms.append(epc_group(
        "position", "Position", T("Stelle", "Position", "Puesto", "Posizione", "Poste"),
        T("Eine Stelle oder Rolle, die eine Funktion ausführt.", "A position or role that performs a function.",
          "Un puesto o rol que realiza una función.", "Una posizione o un ruolo che esegue una funzione.", "Un poste ou un rôle qui exécute une fonction."),
        T("Stelle, Rolle, Person, Zuständigkeit, EPK", "position, role, person, responsibility, EPC",
          "puesto, rol, persona, responsabilidad, EPC", "posizione, ruolo, persona, responsabilità, EPC", "poste, rôle, personne, responsabilité, CPE"),
        T("Stelle", "Position", "Puesto", "Posizione", "Poste"),
        "Stelle der EPK (SH-036): eine Ellipse mit je einem senkrechten Strich links und rechts, 36 x 20 mm,\nin Ocker (Variantenfarbe 3).",
        102, section({}, ellipse_row(0.5, 0.5, 0.5, 0.5), "die Ellipse"),
        section({"NoFill": "TRUE"}, poly_rows([(0.17, 0.12), (0.17, 0.88)], close=False) + poly_rows([(0.83, 0.12), (0.83, 0.88)], close=False),
                "die Striche links und rechts"), "EPC;Position"))
    ms.append(epc_group(
        "information", "Information object", T("Informationsobjekt", "Information object", "Objeto de información", "Oggetto informativo", "Objet d'information"),
        T("Daten, die eine Funktion liest oder schreibt.", "Data a function reads or writes.", "Datos que una función lee o escribe.",
          "Dati che una funzione legge o scrive.", "Données qu'une fonction lit ou écrit."),
        T("Informationsobjekt, Daten, Information, Datei, EPK", "information object, data, information, file, EPC",
          "objeto de información, datos, información, archivo, EPC", "oggetto informativo, dati, informazione, file, EPC",
          "objet d'information, données, information, fichier, CPE"),
        T("Daten", "Data", "Datos", "Dati", "Données"),
        "Informationsobjekt der EPK (SH-036): ein Rechteck mit einer Kopflinie, 36 x 20 mm, in Signalblau\n(Variantenfarbe 1).",
        100, section({}, poly_rows([(0, 0), (1, 0), (1, 1), (0, 1)]), "das Rechteck"),
        section({"NoFill": "TRUE"}, poly_rows([(0, 0.8), (1, 0.8)], close=False), "die Kopflinie"), "EPC;Information",
        txt="TxtWidth = Width*0.9\nTxtHeight = Height*0.75\nTxtPinX = Width*0.5\nTxtPinY = Height*0.4\nTxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\n"))
    ms.append(epc_group(
        "application", "Application system", T("Anwendungssystem", "Application system", "Sistema de aplicación", "Sistema applicativo", "Système applicatif"),
        T("Die Software, die eine Funktion unterstützt.", "The software that supports a function.", "El software que da soporte a una función.",
          "Il software che supporta una funzione.", "Le logiciel qui prend en charge une fonction."),
        T("Anwendungssystem, Software, Programm, IT-System, EPK", "application system, software, program, IT system, EPC",
          "sistema de aplicación, software, programa, sistema informático, EPC", "sistema applicativo, software, programma, sistema IT, EPC",
          "système applicatif, logiciel, programme, système informatique, CPE"),
        T("System", "System", "Sistema", "Sistema", "Système"),
        "Anwendungssystem der EPK (SH-036): ein Rechteck mit je einem senkrechten Strich innen links und\nrechts, 36 x 20 mm, in Schiefer (Variantenfarbe 7).",
        106, section({}, poly_rows([(0, 0), (1, 0), (1, 1), (0, 1)]), "das Rechteck"),
        section({"NoFill": "TRUE"}, poly_rows([(0.08, 0), (0.08, 1)], close=False) + poly_rows([(0.92, 0), (0.92, 1)], close=False),
                "die Striche innen"), "EPC;Application",
        txt="TxtWidth = Width*0.8\nTxtHeight = Height*0.86\nTxtPinX = Width*0.5\nTxtPinY = Height*0.5\nTxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\n"))
    wave = [(1, 0.1), (1, 1), (0, 1), (0, 0.1)]
    doc_rows = poly_rows(wave, close=False) + "".join(
        f"LineTo  X = {fx(t)}; Y = {fy(0.1 + 0.09 * math.sin(2 * math.pi * t))}\n" for t in [k / 16 for k in range(1, 17)])
    ms.append(epc_simple(
        "document", "Document", T("Dokument", "Document", "Documento", "Documento", "Document"),
        T("Ein Schriftstück, das eine Funktion braucht oder erzeugt.", "A paper document a function needs or produces.",
          "Un documento que una función necesita o produce.", "Un documento di cui una funzione ha bisogno o che produce.",
          "Un document dont une fonction a besoin ou qu'elle produit."),
        T("Dokument, Schriftstück, Formular, Beleg, EPK", "document, paper, form, receipt, EPC",
          "documento, papel, formulario, comprobante, EPC", "documento, carta, modulo, ricevuta, EPC", "document, papier, formulaire, justificatif, CPE"),
        T("Dokument", "Document", "Documento", "Documento", "Document"),
        "Dokument der EPK (SH-036): ein Blatt mit gewellter Unterkante, 36 x 20 mm, in Signalblau\n(Variantenfarbe 1).",
        100, section({}, doc_rows, "das Blatt mit der Welle"), "EPC;Document",
        txt="TxtWidth = Width*0.9\nTxtHeight = Height*0.7\nTxtPinX = Width*0.5\nTxtPinY = Height*0.58\nTxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\n"))
    ms.append(epc_flow(
        "control_flow", "Control flow", T("Kontrollfluss", "Control flow", "Flujo de control", "Flusso di controllo", "Flux de contrôle"),
        T("Die Reihenfolge von Ereignissen, Funktionen und Konnektoren.", "The order of events, functions and connectors.",
          "El orden de eventos, funciones y conectores.", "L'ordine di eventi, funzioni e connettori.", "L'ordre des événements, fonctions et connecteurs."),
        T("Kontrollfluss, Fluss, Pfeil, Verbinder, EPK", "control flow, flow, arrow, connector, EPC",
          "flujo de control, flujo, flecha, conector, EPC", "flusso di controllo, flusso, freccia, connettore, EPC", "flux de contrôle, flux, flèche, connecteur, CPE"),
        "Kontrollfluss der EPK (SH-036): ein dynamischer Verbinder mit gefüllter Spitze.",
        "LinePattern = 1\nEndArrow = 13\nEndArrowSize = 2\n", "EPC;Flow;ControlFlow"))
    ms.append(epc_flow(
        "information_flow", "Information flow", T("Informationsfluss", "Information flow", "Flujo de información", "Flusso di informazioni", "Flux d'information"),
        T("Welche Daten eine Funktion liest oder schreibt.", "Which data a function reads or writes.", "Qué datos lee o escribe una función.",
          "Quali dati una funzione legge o scrive.", "Quelles données une fonction lit ou écrit."),
        T("Informationsfluss, Daten, Eingabe, Ausgabe, EPK", "information flow, data, input, output, EPC",
          "flujo de información, datos, entrada, salida, EPC", "flusso di informazioni, dati, input, output, EPC", "flux d'information, données, entrée, sortie, CPE"),
        "Informationsfluss der EPK (SH-036): ein gestrichelter dynamischer Verbinder mit offener Spitze.",
        "LinePattern = 2\nEndArrow = 1\nEndArrowSize = 2\n", "EPC;Flow;InformationFlow"))
    ms.append(epc_flow(
        "assignment", "Assignment", T("Zuordnung", "Assignment", "Asignación", "Assegnazione", "Affectation"),
        T("Ordnet einer Funktion eine Organisationseinheit, Stelle oder ein System zu.", "Assigns an organizational unit, position or system to a function.",
          "Asigna una unidad organizativa, un puesto o un sistema a una función.", "Assegna un'unità organizzativa, una posizione o un sistema a una funzione.",
          "Affecte une unité organisationnelle, un poste ou un système à une fonction."),
        T("Zuordnung, Verbindung, Linie, Zuständigkeit, EPK", "assignment, link, line, responsibility, EPC",
          "asignación, vínculo, línea, responsabilidad, EPC", "assegnazione, collegamento, linea, responsabilità, EPC", "affectation, lien, ligne, responsabilité, CPE"),
        "Zuordnung der EPK (SH-036): ein dynamischer Verbinder ohne Spitzen.",
        "LinePattern = 1\nBeginArrow = 0\nEndArrow = 0\n", "EPC;Flow;Assignment"))
    for m in ms:
        m.write(folder)
    files = [m.file for m in ms]
    stencil_txt(folder, "EPC Diagram Shapes", "epc",
                T("EPK-Elemente", "EPC elements", "Elementos de EPC", "Elementi EPC", "Éléments CPE"),
                "business", files, 5,
                """EPK-Elemente (SH-036, JD27): ereignisgesteuerte Prozessketten in der erweiterten Form (eEPK):
Ereignis, Funktion, Konnektoren, Prozesswegweiser, Organisation, Daten, Systeme und die drei
Flüsse.  Die Arten tragen ihre üblichen Farben als Variantenfarben des Designs, siehe
make_process.py.""")
    return files


if __name__ == "__main__":
    print("bpmn:", ", ".join(write_bpmn()))
    print("epc:", ", ".join(write_epc()))

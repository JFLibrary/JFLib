#!/usr/bin/env python3
# make_timeline.py -- (JD33) writes the masters of the timeline stencil (stencils/timeline, SH-266
# Zeitachsen-Shapes) from the tables below.  Deterministic; run it after a change here and commit
# what it writes:
#
#     python apps/JFDiagrammer/stencils/make_timeline.py
#
# Do not edit the .master files of timeline/ by hand (their first line says so); stencil.txt is
# written here as well.  Why a generator: the eight milestones share their whole ShapeSheet and
# differ in their default form, the intervals likewise; the timelines differ in their default kind.
#
# What the masters are (stencils/README.md, "Zeitachse"; diagram_core::timeline):
#
# - The cell names are Visio's (visBeginDate, visEndDate, visTimeScale, visTimeline, solsh,
#   visShapeType, visMilestoneDate, visIntervalBegin/End, visTLShape ...): Visio and its timeline
#   add-on find dates and kinds where they look for them.  Formulas and drawings are our own.
# - A timeline is a 1-D group (its ends can be dragged; a vertical timeline is a turned one).  The
#   group draws the bar, the line or the tube (Prop.visType, User.visTLShape 0 / 1 / 4 as in
#   Visio), the parts draw the ticks at its ends and the begin and end dates.  The ticks between are
#   subshapes the app lays out (master "Timeline tick", named with USE so that it travels with a
#   dropped timeline).  Scratch.X1/Y1 is the begin point on the page: the formulas Visio's add-on
#   writes into its own markers read it.
# - A marker is set onto a timeline by the app (diagram_core::timeline::attach): its place, length
#   and angle then follow its dates by formulas, in Visio as well.  Loose it shows its dates.
# - Milestones: a symbol on the timeline's upper edge (on a line timeline on the line), a leader
#   to the label (control point "Label"), the date (bold) over the description (Prop.visName).
#   Eight forms (Prop.Type, also in the context menu).  Intervals: a block over the timeline or a
#   bracket above it, the description over "begin – end".  Today: a red stroke across the
#   timeline (DATEVALUE(NOW())), elapsed time: a bar inside the timeline from its begin to today.
#   Synchronized markers: the same, their dates follow another marker (Synchronisieren); a dashed
#   leader or outline shows it.
# - Colours: design colours only (variant colours 100-106 with THEMEVAL(QuickStyle...Color)); lines
#   (ticks, leaders, brackets) from the connector lists (Kontrast has no shape lines).

import os

HERE = os.path.dirname(os.path.abspath(__file__))
LANGS = ("de", "en", "es", "it", "fr")
GEN = "# Erzeugt von stencils/make_timeline.py (JD33) -- nicht von Hand ändern.\n"
FOLDER = "timeline"
SOLUTION = "{C3EB9826-CDD3-4823-9E1B-0C6D073C3B20}"
# 1 January 2026 and 1 July 2026 (days since 30.12.1899): the dates a timeline has in the stencil
D0, D1 = 46023, 46204


def T(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


def tr(table, key):
    return "".join(f"{key}.{l}: {table[l]}\n" for l in LANGS)


def cells5(name, table, indent="        "):
    out = []
    for l in LANGS:
        v = table[l].replace('"', '""')
        out.append(f'{indent}{name}.{l} = "{v}"\n')
    return "".join(out)


def actions(rows):
    """[Actions] rows: (name, action, menu table, extra cells)"""
    out = "[Actions]\n"
    for name, action, menu, extra in rows:
        out += f"{name}:  Action = {action}\n"
        if extra:
            out += f"        {extra}\n"
        out += cells5("Menu", menu)
    return out + "\n"


def lang_row(name, cell, table):
    """a named row whose cell is a text in five languages (the first on the head line)"""
    q = {l: table[l].replace('"', '""') for l in LANGS}
    rest = "".join(f'        {cell}.{l} = "{q[l]}"\n' for l in LANGS[1:])
    return f'{name}:  {cell}.de = "{q["de"]}"\n' + rest


def toggle(name, cell, menu):
    return (name, f"SETF(GETREF(User.{cell}),NOT(User.{cell}))", menu, f"Checked = User.{cell}")


# the date pictures of a marker's and of the begin/end dates, by language
DATE_MASK = T("{{d.M.yyyy}}", "{{M/d/yyyy}}", "{{d/M/yyyy}}", "{{d/M/yyyy}}", "{{d/M/yyyy}}")
SHORT_MASK = T("{{d.M.}}", "{{M/d}}", "{{d/M}}", "{{d/M}}", "{{d/M}}")

# ---------------------------------------------------------------- the timelines

TL_TYPES = T("Block;Linie;Röhre", "Block;Line;Tube", "Bloque;Línea;Tubo", "Blocco;Linea;Tubo", "Bloc;Ligne;Tube")
TL_KINDS = [  # menu entries of the kinds, index into TL_TYPES
    T("Block", "Block", "Bloque", "Blocco", "Bloc"),
    T("Linie", "Line", "Línea", "Linea", "Ligne"),
    T("Röhre", "Tube", "Tubo", "Tubo", "Tube"),
]
TIMELINES = [
    # file, NameU, kind index, names, prompts, keywords, expanded
    ("block_timeline", "Block timeline", 0,
     T("Blockzeitachse", "Block timeline", "Escala de tiempo de bloque", "Sequenza temporale a blocco", "Chronologie en bloc"),
     T("Eine Zeitachse als Balken von einem Anfangs- bis zu einem Enddatum. Meilensteine und Intervalle, die man darauf ablegt, setzen sich nach ihrem Datum.",
       "A timeline as a bar from a begin to an end date. Milestones and intervals dropped onto it go to their dates.",
       "Una escala de tiempo como barra entre una fecha de inicio y una de fin. Los hitos y los intervalos que se colocan en ella se sitúan según su fecha.",
       "Una sequenza temporale come barra da una data di inizio a una di fine. Le milestone e gli intervalli rilasciati sopra si posizionano secondo la loro data.",
       "Une chronologie en barre entre une date de début et une date de fin. Les jalons et intervalles déposés dessus se placent selon leur date."),
     T("Zeitachse, Zeitstrahl, Termine, Projekt, Plan, Balken", "timeline, time bar, dates, project, schedule, bar",
       "escala de tiempo, cronología, fechas, proyecto, plan, barra", "sequenza temporale, cronologia, date, progetto, piano, barra",
       "chronologie, frise, dates, projet, planning, barre"), False),
    ("line_timeline", "Line timeline", 1,
     T("Linienzeitachse", "Line timeline", "Escala de tiempo de línea", "Sequenza temporale a linea", "Chronologie en ligne"),
     T("Eine Zeitachse als schlichte Linie mit Teilstrichen. Meilensteine und Intervalle, die man darauf ablegt, setzen sich nach ihrem Datum.",
       "A timeline as a plain line with ticks. Milestones and intervals dropped onto it go to their dates.",
       "Una escala de tiempo como línea sencilla con marcas. Los hitos y los intervalos que se colocan en ella se sitúan según su fecha.",
       "Una sequenza temporale come linea semplice con tacche. Le milestone e gli intervalli rilasciati sopra si posizionano secondo la loro data.",
       "Une chronologie en simple ligne avec graduations. Les jalons et intervalles déposés dessus se placent selon leur date."),
     T("Zeitachse, Zeitstrahl, Linie, Termine, Projekt, Plan", "timeline, time line, line, dates, project, schedule",
       "escala de tiempo, cronología, línea, fechas, proyecto, plan", "sequenza temporale, cronologia, linea, date, progetto, piano",
       "chronologie, frise, ligne, dates, projet, planning"), False),
    ("tube_timeline", "Cylindrical timeline", 2,
     T("Röhrenzeitachse", "Tube timeline", "Escala de tiempo de tubo", "Sequenza temporale a tubo", "Chronologie en tube"),
     T("Eine Zeitachse als Röhre mit sichtbarem Ende. Meilensteine und Intervalle, die man darauf ablegt, setzen sich nach ihrem Datum.",
       "A timeline as a tube with its end showing. Milestones and intervals dropped onto it go to their dates.",
       "Una escala de tiempo como tubo con el extremo visible. Los hitos y los intervalos que se colocan en ella se sitúan según su fecha.",
       "Una sequenza temporale come tubo con l'estremità visibile. Le milestone e gli intervalli rilasciati sopra si posizionano secondo la loro data.",
       "Une chronologie en tube dont l'extrémité est visible. Les jalons et intervalles déposés dessus se placent selon leur date."),
     T("Zeitachse, Röhre, Zylinder, Termine, Projekt, Plan", "timeline, tube, cylinder, dates, project, schedule",
       "escala de tiempo, tubo, cilindro, fechas, proyecto, plan", "sequenza temporale, tubo, cilindro, date, progetto, piano",
       "chronologie, tube, cylindre, dates, projet, planning"), False),
    ("expanded_timeline", "Expanded timeline", 0,
     T("Erweiterte Zeitachse", "Expanded timeline", "Escala de tiempo ampliada", "Sequenza temporale espansa", "Chronologie agrandie"),
     T("Zeigt einen Abschnitt einer anderen Zeitachse vergrößert; Linien führen zu seinen Daten auf ihr (Zeitachse › Erweitern).",
       "Shows a part of another timeline enlarged; lines lead to its dates on that one (Timeline › Expand).",
       "Muestra ampliada una parte de otra escala de tiempo; unas líneas llevan a sus fechas en ella (Escala de tiempo › Ampliar).",
       "Mostra ingrandita una parte di un'altra sequenza temporale; delle linee portano alle sue date su di essa (Sequenza temporale › Espandi).",
       "Montre agrandie une partie d'une autre chronologie ; des lignes mènent à ses dates sur celle-ci (Chronologie › Agrandir)."),
     T("Zeitachse, erweitert, Ausschnitt, Detail, Vergrößerung", "timeline, expanded, detail, zoom, part",
       "escala de tiempo, ampliada, detalle, sección, zoom", "sequenza temporale, espansa, dettaglio, sezione, zoom",
       "chronologie, agrandie, détail, extrait, zoom"), True),
]

TL_ACTIONS_COMMON = [
    ("Kind", "0", T("Art der Zeitachse", "Timeline kind", "Tipo de escala de tiempo", "Tipo di sequenza temporale", "Type de chronologie"), "BeginGroup = TRUE"),
] + [
    (f"Kind{k}", f'SETF(GETREF(Prop.visType),"INDEX({k},Prop.visType.Format)")', TL_KINDS[k], f"Checked = User.Kind={k}; FlyoutChild = TRUE")
    for k in range(3)
] + [
    ("Arrow", "0", T("Pfeilspitze", "Arrowhead", "Punta de flecha", "Punta di freccia", "Pointe de flèche"), ""),
    ("Arrow0", "SETF(GETREF(User.visArrowhead),0)", T("Keine", "None", "Ninguna", "Nessuna", "Aucune"), "Checked = User.visArrowhead=0; FlyoutChild = TRUE"),
    ("Arrow1", "SETF(GETREF(User.visArrowhead),1)", T("Am Ende", "At the end", "Al final", "Alla fine", "À la fin"), "Checked = User.visArrowhead=1; FlyoutChild = TRUE"),
    ("Arrow2", "SETF(GETREF(User.visArrowhead),2)", T("Am Anfang", "At the begin", "Al principio", "All'inizio", "Au début"), "Checked = User.visArrowhead=2; FlyoutChild = TRUE"),
    ("Arrow3", "SETF(GETREF(User.visArrowhead),3)", T("An beiden Enden", "At both ends", "En ambos extremos", "A entrambe le estremità", "Aux deux bouts"), "Checked = User.visArrowhead=3; FlyoutChild = TRUE"),
    toggle("ShowBE", "visDisplayBE", T("Anfangs- und Enddatum anzeigen", "Show begin and end dates", "Mostrar fechas de inicio y fin", "Mostra date di inizio e fine", "Afficher les dates de début et de fin")),
    toggle("ShowTicks", "visDisplayIntm", T("Teilstriche anzeigen", "Show ticks", "Mostrar marcas", "Mostra tacche", "Afficher les graduations")),
    toggle("ShowTickDates", "visDisplayIntmDates", T("Datum an Teilstrichen anzeigen", "Show dates at ticks", "Mostrar fechas en las marcas", "Mostra date sulle tacche", "Afficher les dates aux graduations")),
]


def timeline_master(file, name_u, kind, names, prompts, keywords, expanded):
    out = GEN
    out += f"# {names['de']} (SH-266, JD33): eine 1D-Gruppe wie Visios Zeitachse; Zellnamen Visios, Formeln und Zeichnung eigene.\n"
    out += f"master: {name_u}\n" + tr(names, "name") + tr(prompts, "prompt") + tr(keywords, "keywords")
    out += "\n[Shape]\n"
    out += "BeginX = 5 mm\nBeginX.us = 0.2 in\nBeginY = 15 mm\nBeginY.us = 0.6 in\nEndX = 185 mm\nEndX.us = 7.2 in\nEndY = 15 mm\nEndY.us = 0.6 in\n"
    out += "Height = 10 mm\nHeight.us = 0.4 in\n"
    # the shape lists (a 1-D shape takes the connector lists by default) and the design's arrowheads off
    out += "QuickStyleType = 2\nBeginArrow = 0\nEndArrow = 0\n"
    # dropped in Visio (without our app): the dates from this month on, as values
    out += "EventDrop = SETF(GETREF(User.visBeginDate),DATEVALUE(NOW())-DAY(NOW())+1)+SETF(GETREF(User.visEndDate),DATEVALUE(NOW())-DAY(NOW())+182)\n"
    out += "\n[User]\n"
    out += "# die Längeneinheit der Zeichnung (1 mm), der Halbmesser der Röhrenenden, die Pfeilspitzen\n"
    out += "U:  Value = 1 mm\n    Value.us = 0.04 in\n"
    out += "R:  Value = Height*0.25\n"
    out += "TB:  Value = IF(OR(User.visArrowhead=2,User.visArrowhead=3),IF(User.visTLShape=1,User.U*4,Height*0.6),0)\n"
    out += "TE:  Value = IF(OR(User.visArrowhead=1,User.visArrowhead=3),IF(User.visTLShape=1,User.U*4,Height*0.6),0)\n"
    out += "# die Enden der Teilstriche (Linie: quer über die Linie; sonst unter dem Balken)\n"
    out += "TickTop:  Value = IF(User.visTLShape=1,Height*0.5+User.U*2.5,0)\n"
    out += "TickBot:  Value = IF(User.visTLShape=1,Height*0.5-User.U*2.5,-User.U*2.5)\n"
    out += "Kind:  Value = MAX(0,LOOKUP(Prop.visType,Prop.visType.Format))\n"
    out += f"visBeginDate:  Value = DATETIME({D0})\n"
    out += f"visEndDate:  Value = DATETIME({D1})\n"
    out += "visTimeScale:  Value = 5\n"
    out += "visBeginWeek:  Value = 1\n"
    out += lang_row("visBEMask", "Value", DATE_MASK)
    out += 'visIntmMask:  Value = "{{MMM yyyy}}"\n'
    out += "visDisplayBE:  Value = 1\nvisDisplayIntm:  Value = 1\nvisDisplayIntmDates:  Value = 1\n"
    out += 'visTimeline:  Value = "v1.0"\n'
    out += f'solsh:  Value = "{SOLUTION}"\n'
    out += "visShapeType:  Value = 10\n"
    out += "visTLType:  Value = 0\n"
    # a number (INDEX would give a text, and Visio compares "1" with 1 as different)
    out += "visTLShape:  Value = IF(User.Kind=2,4,User.Kind)\n"
    out += "visArrowhead:  Value = 0\n"
    out += "visAutoUpdate:  Value = 1\n"
    out += "Calendar:  Value = 0\n"
    out += 'JFD_TickMaster:  Value = USE("Timeline tick")\n'
    if expanded:
        out += "visParentTL:  Value = 0\n"
        out += "JFD_Expanded:  Value = FALSE\n"
        out += "JFD_PB:  Value = PNT(0,Height)\nJFD_PE:  Value = PNT(Width,Height)\n"
    out += "\n[Property]\n"
    out += f"visType:  Type = 1\n" + cells5("Label", T("Art der Zeitachse", "Timeline kind", "Tipo de escala de tiempo", "Tipo di sequenza temporale", "Type de chronologie"))
    out += cells5("Prompt", T("Balken, Linie oder Röhre", "Bar, line or tube", "Barra, línea o tubo", "Barra, linea o tubo", "Barre, ligne ou tube"))
    out += cells5("Format", TL_TYPES)
    out += f"        Value = INDEX({kind},Prop.visType.Format)\n"
    out += "visBeginDate:  Type = 5; Value = SETATREF(User.visBeginDate); Format = User.visBEMask\n"
    out += cells5("Label", T("Anfang", "Begin", "Inicio", "Inizio", "Début"))
    out += cells5("Prompt", T("Das erste Datum der Zeitachse", "The first date of the timeline", "La primera fecha de la escala de tiempo", "La prima data della sequenza temporale", "La première date de la chronologie"))
    out += "visEndDate:  Type = 5; Value = SETATREF(User.visEndDate); Format = User.visBEMask\n"
    out += cells5("Label", T("Ende", "End", "Fin", "Fine", "Fin"))
    out += cells5("Prompt", T("Das letzte Datum der Zeitachse", "The last date of the timeline", "La última fecha de la escala de tiempo", "L'ultima data della sequenza temporale", "La dernière date de la chronologie"))
    out += "\n# der Anfangspunkt auf der Seite: Visios Add-on liest ihn in den Formeln seiner eigenen Marker\n"
    out += "[Scratch]\nRow  X = PNTX(LOCTOLOC(PNT(0,Height*0.5),Width,ThePage!PageWidth)); Y = PNTY(LOCTOLOC(PNT(0,Height*0.5),Width,ThePage!PageWidth))\n\n"
    out += actions(TL_ACTIONS_COMMON)
    # the bar (block)
    out += "# Balken mit Pfeilspitzen nach User.visArrowhead\n[Geometry]\nNoShow = User.visTLShape<>0\n"
    out += "MoveTo  X = User.TB; Y = 0\nLineTo  X = Width-User.TE; Y = 0\nLineTo  X = Width; Y = Height*0.5\n"
    out += "LineTo  X = Width-User.TE; Y = Height\nLineTo  X = User.TB; Y = Height\nLineTo  X = 0; Y = Height*0.5\nLineTo  X = User.TB; Y = 0\n\n"
    # the line: a thin bar (fills show in every design)
    out += "# Linie: ein schmaler Balken (Flächen zeigt jedes Design), Pfeilspitzen breiter\n[Geometry]\nNoShow = User.visTLShape<>1\n"
    t, a = "User.U*0.5", "IF(User.TE>0,User.U*2,User.U*0.5)"
    ab = "IF(User.TB>0,User.U*2,User.U*0.5)"
    m = "Height*0.5"
    for i, (x, y) in enumerate([
        ("User.TB", f"{m}-{t}"), ("Width-User.TE", f"{m}-{t}"), ("Width-User.TE", f"{m}-{a}"), ("Width", m),
        ("Width-User.TE", f"{m}+{a}"), ("Width-User.TE", f"{m}+{t}"), ("User.TB", f"{m}+{t}"), ("User.TB", f"{m}+{ab}"),
        ("0", m), ("User.TB", f"{m}-{ab}"), ("User.TB", f"{m}-{t}"),
    ]):
        out += f"{'MoveTo' if i == 0 else 'LineTo'}  X = {x}; Y = {y}\n"
    out += "\n"
    # the tube
    out += "# Röhre: Mantel mit runden Enden (das rechte Ende als Fläche im Teil Face)\n[Geometry]\nNoShow = User.visTLShape<>4\n"
    out += "MoveTo  X = User.R; Y = 0\nLineTo  X = Width-User.R; Y = 0\n"
    out += "EllipticalArcTo  X = Width-User.R; Y = Height; A = Width; B = Height*0.5; C = 0 deg; D = User.R/(Height*0.5)\n"
    out += "LineTo  X = User.R; Y = Height\n"
    out += "EllipticalArcTo  X = User.R; Y = 0; A = 0; B = Height*0.5; C = 0 deg; D = User.R/(Height*0.5)\n\n"
    # the tube's end face
    out += "# das sichtbare Ende der Röhre, dunkler\n[Part Face]\n\n[Shape]\n"
    out += 'FillForegnd = THEMEGUARD(SHADE(THEMEVAL("FillColor"),40))\nFillBkgnd = FillForegnd\n\n'
    out += "[Geometry]\nNoShow = Sheet.1!User.visTLShape<>4\n"
    out += "Ellipse  X = Width-Sheet.1!User.R; Y = Height*0.5; A = Width; B = Height*0.5; C = Width-Sheet.1!User.R; D = Height\n\n"
    # the ticks at the ends
    out += "# die Teilstriche an den Enden\n[Part Ends]\nline_style: Connector\n\n[Shape]\nQuickStyleType = 3\nQuickStyleLineMatrix = 1\nBeginArrow = 0\nEndArrow = 0\n\n"
    for x in ("0", "Width"):
        out += f"[Geometry]\nNoFill = TRUE\nNoShow = NOT(Sheet.1!User.visDisplayBE)\nMoveTo  X = {x}; Y = Sheet.1!User.TickTop\nLineTo  X = {x}; Y = Sheet.1!User.TickBot\n\n"
    # the begin and end dates
    for part, x, cell in (("Begin", "0", "visBeginDate"), ("End", "Sheet.1!Width", "visEndDate")):
        out += f"# das {'Anfangs' if part == 'Begin' else 'End'}datum unter dem Ende\n[Part {part}]\n"
        out += "".join(f"text.{l}: {{fld 0}}\n" for l in LANGS)
        out += "style: Text Only\n\n[Shape]\n"
        out += f"PinX = GUARD({x})\nPinY = GUARD(Sheet.1!User.TickBot-Sheet.1!User.U*3)\n"
        out += "Width = GUARD(Sheet.1!User.U*34)\nHeight = GUARD(Sheet.1!User.U*5)\nLocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\n"
        out += "Angle = GUARD(0 deg)\n"
        out += "HideText = NOT(Sheet.1!User.visDisplayBE)\nVerticalAlign = 1\nLeftMargin = 0 mm\nRightMargin = 0 mm\nTopMargin = 0 mm\nBottomMargin = 0 mm\n\n"
        out += f"[Field]\nRow  Value = Sheet.1!User.{cell}; Unit = date; Type = 5; Format = Sheet.1!User.visBEMask\n\n"
        out += "[Character]\nRow  Size = 8 pt\n\n[Paragraph]\nRow  HorzAlign = 1\n\n"
    if expanded:
        out += "# die Linien zu den Daten auf der Zeitachse, die diese erweitert (Zeitachse › Erweitern)\n[Part Leaders]\nline_style: Connector\n\n[Shape]\n"
        out += "QuickStyleType = 3\nQuickStyleLineMatrix = 1\nLinePattern = 2\nBeginArrow = 0\nEndArrow = 0\n\n"
        for x, cell in (("0", "JFD_PB"), ("Width", "JFD_PE")):
            out += f"[Geometry]\nNoFill = TRUE\nNoShow = NOT(Sheet.1!User.JFD_Expanded)\n"
            out += f"MoveTo  X = {x}; Y = IF(PNTY(Sheet.1!User.{cell})>Height*0.5,Height,0)\n"
            out += f"LineTo  X = PNTX(Sheet.1!User.{cell}); Y = PNTY(Sheet.1!User.{cell})\n\n"
    return out


# ---------------------------------------------------------------- the tick (hidden)

def tick_master():
    out = GEN
    out += "# Teilstrich (SH-266, JD33): ein Datum der Skala; die App legt ihn als Untershape in die Zeitachse und\n"
    out += "# schreibt PinX aus seinem Datum (User.JFD_TickDate) und die Bezüge auf die Zeitachse (timeline::relayout_ticks).\n"
    out += "master: Timeline tick\n"
    out += tr(T("Teilstrich", "Tick", "Marca", "Tacca", "Graduation"), "name")
    out += tr(T("Ein Datum der Skala einer Zeitachse.", "A date of a timeline's scale.", "Una fecha de la escala de una escala de tiempo.", "Una data della scala di una sequenza temporale.", "Une date de l'échelle d'une chronologie."), "prompt")
    out += "".join(f"text.{l}: {{fld 0}}\n" for l in LANGS)
    out += "line_style: Connector\nfill_style: Normal\ntext_style: Normal\nhidden: true\n\n[Shape]\n"
    out += "Width = 30 mm\nWidth.us = 1.2 in\nHeight = 10 mm\nHeight.us = 0.4 in\n"
    out += "QuickStyleType = 3\nQuickStyleLineMatrix = 1\nQuickStyleFontMatrix = 100\nBeginArrow = 0\nEndArrow = 0\n"
    out += "HideText = OR(NOT(User.JFD_Inside),NOT(User.JFD_ShowTick),NOT(User.JFD_ShowDate))\n"
    out += "TxtPinX = Width*0.5\nTxtPinY = User.Bot-User.U*0.5\nTxtWidth = Width\nTxtHeight = User.U*5\nTxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight\nTxtAngle = 0 deg\n"
    out += "VerticalAlign = 0\nLeftMargin = 0 mm\nRightMargin = 0 mm\nTopMargin = 0 mm\nBottomMargin = 0 mm\n\n"
    out += "[User]\nU:  Value = 1 mm\n    Value.us = 0.04 in\n"
    out += f"JFD_TickDate:  Value = DATETIME({D0 + 31})\n"
    out += "JFD_Inside:  Value = TRUE\nJFD_ShowTick:  Value = 1\nJFD_ShowDate:  Value = 1\n"
    out += 'JFD_Mask:  Value = "{{MMM yyyy}}"\n'
    out += "JFD_TLKind:  Value = 0\nJFD_TLHeight:  Value = 10 mm\n    Value.us = 0.4 in\n"
    out += "# die Enden des Strichs (Linie: quer darüber; sonst unter dem Balken)\n"
    out += "Top:  Value = IF(User.JFD_TLKind=1,Height*0.5+User.U*2,Height*0.5-User.JFD_TLHeight*0.5)\n"
    out += "Bot:  Value = IF(User.JFD_TLKind=1,Height*0.5-User.U*2,Height*0.5-User.JFD_TLHeight*0.5-User.U*2)\n\n"
    out += "[Field]\nRow  Value = User.JFD_TickDate; Unit = date; Type = 5; Format = User.JFD_Mask\n\n"
    out += "[Character]\nRow  Size = 7 pt\n\n[Paragraph]\nRow  HorzAlign = 1\n\n"
    out += "[Geometry]\nNoFill = TRUE\nNoShow = OR(NOT(User.JFD_Inside),NOT(User.JFD_ShowTick))\n"
    out += "MoveTo  X = Width*0.5; Y = User.Top\nLineTo  X = Width*0.5; Y = User.Bot\n"
    return out


# ---------------------------------------------------------------- the milestones

MS_FORMS = T("Raute;Linie;Nadel;Dreieck;Doppeldreieck;Kreuz;Quadrat;Kreis",
             "Diamond;Line;Pin;Triangle;Double triangle;Cross;Square;Circle",
             "Rombo;Línea;Alfiler;Triángulo;Doble triángulo;Cruz;Cuadrado;Círculo",
             "Rombo;Linea;Spillo;Triangolo;Doppio triangolo;Croce;Quadrato;Cerchio",
             "Losange;Ligne;Épingle;Triangle;Double triangle;Croix;Carré;Cercle")


def forms(lang):
    return MS_FORMS[lang].split(";")


MILESTONES = [
    # file, NameU, form index
    ("diamond_milestone", "Diamond milestone", 0),
    ("line_milestone", "Line milestone", 1),
    ("pin_milestone", "Pin milestone", 2),
    ("triangle_milestone", "Triangle milestone", 3),
    ("double_triangle_milestone", "Double triangle milestone", 4),
    ("cross_milestone", "Cross milestone", 5),
    ("square_milestone", "Square milestone", 6),
    ("circle_milestone", "Circle milestone", 7),
]


def ms_name(k, lang):
    f = forms(lang)[k]
    return {"de": f"Meilenstein {f}", "en": f"{f} milestone", "es": f"Hito {f.lower()}", "it": f"Milestone {f.lower()}", "fr": f"Jalon {f.lower()}"}[lang]


MS_PROMPT = T("Ein Meilenstein: ein Termin auf der Zeitachse, darüber Datum und Beschreibung. Auf eine Zeitachse gelegt, setzt er sich nach seinem Datum; der gelbe Punkt verschiebt die Beschriftung.",
              "A milestone: a date on the timeline with the date and a description above it. Dropped onto a timeline it goes to its date; the yellow handle moves the label.",
              "Un hito: una fecha en la escala de tiempo con la fecha y una descripción encima. Colocado en una escala de tiempo se sitúa en su fecha; el punto amarillo mueve la etiqueta.",
              "Una milestone: una data sulla sequenza temporale con data e descrizione sopra. Rilasciata su una sequenza temporale si posiziona alla sua data; il punto giallo sposta l'etichetta.",
              "Un jalon : une date sur la chronologie avec la date et une description au-dessus. Déposé sur une chronologie, il se place à sa date ; la poignée jaune déplace l'étiquette.")
MS_KEYS = T("Meilenstein, Termin, Datum, Zeitachse, Ereignis, Projekt", "milestone, deadline, date, timeline, event, project",
            "hito, plazo, fecha, escala de tiempo, evento, proyecto", "milestone, scadenza, data, sequenza temporale, evento, progetto",
            "jalon, échéance, date, chronologie, événement, projet")
MS_DESC = T("Meilenstein", "Milestone", "Hito", "Milestone", "Jalon")
SYNC_MS = T("Synchronisierter Meilenstein", "Synchronized milestone", "Hito sincronizado", "Milestone sincronizzata", "Jalon synchronisé")
SYNC_MS_PROMPT = T("Ein Meilenstein, dessen Datum einem anderen folgt (Zeitachse › Synchronisieren), etwa auf einer erweiterten Zeitachse. Die Linie zur Beschriftung ist gestrichelt.",
                   "A milestone whose date follows another one (Timeline › Synchronize), for example on an expanded timeline. Its leader is dashed.",
                   "Un hito cuya fecha sigue a la de otro (Escala de tiempo › Sincronizar), por ejemplo en una escala de tiempo ampliada. Su línea guía es discontinua.",
                   "Una milestone la cui data segue quella di un'altra (Sequenza temporale › Sincronizza), per esempio su una sequenza temporale espansa. La linea guida è tratteggiata.",
                   "Un jalon dont la date suit celle d'un autre (Chronologie › Synchroniser), par exemple sur une chronologie agrandie. Sa ligne de repère est en tirets.")


def ms_geometry():
    """the eight forms, each shown with User.F = its index; the symbol's box is the shape's (Width x
    Height), the axis at User.Ax (LocPinY)"""
    g = ""
    # the forms that cross the timeline reach this far from the axis
    span = "(User.JFD_TLHeight*0.5+User.U*2)"
    w, h = "Width", "Height"

    def sec(k, body, nofill=False):
        s = f"[Geometry]\nNoShow = User.F<>{k}\n" + ("NoFill = TRUE\n" if nofill else "")
        return s + body + "\n"

    def poly(pts):
        return "".join(f"{'MoveTo' if i == 0 else 'LineTo'}  X = {x}; Y = {y}\n" for i, (x, y) in enumerate(pts + [pts[0]]))

    g += sec(0, poly([(f"{w}*0.5", "0"), (w, f"{h}*0.5"), (f"{w}*0.5", h), ("0", f"{h}*0.5")]))
    g += sec(1, poly([(f"{w}*0.5-User.U*0.6", f"User.Ax-{span}"), (f"{w}*0.5+User.U*0.6", f"User.Ax-{span}"),
                      (f"{w}*0.5+User.U*0.6", f"User.Ax+{span}"), (f"{w}*0.5-User.U*0.6", f"User.Ax+{span}")]))
    # the pin: a stick from the axis up and a head
    g += sec(2, poly([(f"{w}*0.5-User.U*0.4", "User.Ax"), (f"{w}*0.5+User.U*0.4", "User.Ax"),
                      (f"{w}*0.5+User.U*0.4", f"{h}*0.6"), (f"{w}*0.5-User.U*0.4", f"{h}*0.6")]))
    g += sec(2, f"Ellipse  X = {w}*0.5; Y = {h}*0.75; A = {w}*0.8; B = {h}*0.75; C = {w}*0.5; D = {h}*1.05\n")
    g += sec(3, poly([("0", h), (w, h), (f"{w}*0.5", "0")]))
    g += sec(4, poly([("0", h), (w, h), (f"{w}*0.5", f"{h}*0.5")]))
    g += sec(4, poly([("0", "0"), (f"{w}*0.5", f"{h}*0.5"), (w, "0")]))
    # the cross: two bars
    d = "User.U*0.9"
    g += sec(5, poly([("0", d), (d, "0"), (w, f"{h}-{d}"), (f"{w}-{d}", h)]))
    g += sec(5, poly([("0", f"{h}-{d}"), (f"{w}-{d}", "0"), (w, d), (d, h)]))
    g += sec(6, poly([(f"{w}*0.1", f"{h}*0.1"), (f"{w}*0.9", f"{h}*0.1"), (f"{w}*0.9", f"{h}*0.9"), (f"{w}*0.1", f"{h}*0.9")]))
    g += sec(7, f"Ellipse  X = {w}*0.5; Y = {h}*0.5; A = {w}; B = {h}*0.5; C = {w}*0.5; D = {h}\n")
    return g


def marker_user(shape_type, extra=""):
    out = "[User]\n"
    out += "# die Längeneinheit (1 mm); die Dicke der Zeitachse (attach schreibt Sheet.N!Height) und ihre Art (visTLShape)\n"
    out += "U:  Value = 1 mm\n    Value.us = 0.04 in\n"
    out += "JFD_TLHeight:  Value = 10 mm\n    Value.us = 0.4 in\n"
    out += f'solsh:  Value = "{SOLUTION}"\n'
    out += f"visShapeType:  Value = {shape_type}\n"
    out += "visTLShape:  Value = 0\n"
    out += lang_row("visMask", "Value", DATE_MASK)
    out += "visAutoUpdate:  Value = 1\n"
    out += extra
    return out + "\n"


def milestone_master(file, name_u, k, names, prompt, shape_type, dashed):
    out = GEN
    out += f"# {names['de']} (SH-266, JD33): Symbol auf der Oberkante der Zeitachse (auf einer Linie mittig), Beschriftung am gelben Punkt.\n"
    out += f"master: {name_u}\n" + tr(names, "name") + tr(prompt, "prompt") + tr(MS_KEYS, "keywords")
    out += "".join(f"text.{l}: {{fld 0}}\\n{{cp 1}}{{fld 1}}\n" for l in LANGS)
    out += "line_style: Connector\nfill_style: Normal\ntext_style: Normal\n\n[Shape]\n"
    out += "Width = 6 mm\nWidth.us = 0.24 in\nHeight = 6 mm\nHeight.us = 0.24 in\n"
    out += "LocPinX = Width*0.5\nLocPinY = User.Ax\n"
    out += "QuickStyleType = 3\nQuickStyleLineMatrix = 100\nQuickStyleFillMatrix = 100\nQuickStyleFontMatrix = 100\n"
    out += "QuickStyleLineColor = 102\nQuickStyleFillColor = 102\nFillForegnd = THEMEGUARD(THEMEVAL(QuickStyleFillColor))\nFillBkgnd = FillForegnd\n"
    out += "BeginArrow = 0\nEndArrow = 0\nObjType = 4\n"
    out += "TxtPinX = Controls.Label\nTxtPinY = Controls.Label.Y\nTxtWidth = User.U*40\nTxtHeight = User.U*9\nTxtLocPinX = TxtWidth*0.5\n"
    out += "TxtLocPinY = IF(Controls.Label.Y>Height*0.5,0,TxtHeight)\nTxtAngle = -Angle\nVerticalAlign = IF(Controls.Label.Y>Height*0.5,2,0)\n"
    out += "LeftMargin = 0 mm\nRightMargin = 0 mm\nTopMargin = 0.5 mm\nBottomMargin = 0.5 mm\n\n"
    extra = "F:  Value = MAX(0,LOOKUP(Prop.Type,Prop.Type.Format))\n"
    extra += "# wo die Achse im Kasten liegt: auf der Oberkante der Zeitachse sitzt die Mitte des Symbols\n"
    extra += "Ax:  Value = IF(User.visTLShape=1,Height*0.5,Height*0.5-User.JFD_TLHeight*0.5)\n"
    extra += "visMilestoneDate:  Value = DATEVALUE(NOW())\n"
    out += marker_user(shape_type, extra)
    out += "[Property]\nType:  Type = 1\n" + cells5("Label", T("Form", "Form", "Forma", "Forma", "Forme"))
    out += cells5("Prompt", T("Das Symbol des Meilensteins", "The milestone's symbol", "El símbolo del hito", "Il simbolo della milestone", "Le symbole du jalon"))
    out += cells5("Format", MS_FORMS) + f"        Value = INDEX({k},Prop.Type.Format)\n"
    out += "visName:  Type = 0\n" + cells5("Label", T("Beschreibung", "Description", "Descripción", "Descrizione", "Description"))
    out += cells5("Prompt", T("Was an diesem Tag geschieht", "What happens on this date", "Qué ocurre en esta fecha", "Cosa accade in questa data", "Ce qui se passe à cette date"))
    out += cells5("Value", MS_DESC)
    out += "visMilestoneDate:  Type = 5; Value = SETATREF(User.visMilestoneDate); Format = User.visMask\n"
    out += cells5("Label", T("Datum", "Date", "Fecha", "Data", "Date"))
    out += cells5("Prompt", T("Der Termin des Meilensteins", "The milestone's date", "La fecha del hito", "La data della milestone", "La date du jalon"))
    out += "\n[Field]\nRow  Value = User.visMilestoneDate; Unit = date; Type = 5; Format = User.visMask\n"
    out += 'Row  Value = Prop.visName; Type = 0; Format = "@"\n\n'
    out += "[Character]\nRow  Style = 1; Size = 8 pt\nRow  Style = 0; Size = 8 pt; Color = Char.Color; Font = Char.Font\n\n"
    out += "[Paragraph]\nRow  HorzAlign = 1\n\n"
    out += "[Controls]\nLabel:  X = Width*0.5; Y = Height+User.U*9\n        XDyn = Width*0.5; YDyn = Height*0.5\n        XCon = 0; YCon = 0; CanGlue = FALSE\n"
    out += cells5("Tip", T("Beschriftung verschieben", "Move the label", "Mover la etiqueta", "Sposta l'etichetta", "Déplacer l'étiquette"))
    out += "\n"
    rows = [("Form", "0", T("Form", "Form", "Forma", "Forma", "Forme"), "BeginGroup = TRUE")]
    for i in range(8):
        rows.append((f"Form{i}", f'SETF(GETREF(Prop.Type),"INDEX({i},Prop.Type.Format)")', T(*[forms(l)[i] for l in LANGS]), f"Checked = User.F={i}; FlyoutChild = TRUE"))
    rows.append(("Above", "SETF(GETREF(Controls.Label.Y),\"Height+User.U*9\")", T("Beschriftung oben", "Label above", "Etiqueta arriba", "Etichetta sopra", "Étiquette au-dessus"), "BeginGroup = TRUE; Checked = Controls.Label.Y>Height*0.5"))
    rows.append(("Below", "SETF(GETREF(Controls.Label.Y),\"User.Ax-User.JFD_TLHeight*0.5-User.U*6\")", T("Beschriftung unten", "Label below", "Etiqueta abajo", "Etichetta sotto", "Étiquette en dessous"), "Checked = Controls.Label.Y<=Height*0.5"))
    out += actions(rows)
    out += ms_geometry()
    # the leader
    out += "# die Linie zur Beschriftung\n[Part Leader]\nline_style: Connector\n\n[Shape]\n"
    out += "QuickStyleType = 3\nQuickStyleLineMatrix = 2\nQuickStyleLineColor = 102\nBeginArrow = 0\nEndArrow = 0\n"
    if dashed:
        out += "LinePattern = 2\n"
    out += "\n[Geometry]\nNoFill = TRUE\n"
    out += "MoveTo  X = Sheet.1!Width*0.5; Y = IF(Sheet.1!Controls.Label.Y>Sheet.1!Height*0.5,Sheet.1!Height,0)\n"
    out += "LineTo  X = Sheet.1!Controls.Label; Y = Sheet.1!Controls.Label.Y\n"
    return out


# ---------------------------------------------------------------- the intervals

IV_FORMS = T("Block;Eckige Klammer;Geschweifte Klammer", "Block;Square bracket;Curly bracket", "Bloque;Corchete;Llave",
             "Blocco;Parentesi quadra;Parentesi graffa", "Bloc;Crochet;Accolade")
INTERVALS = [
    ("block_interval", "Block interval", 0,
     T("Blockintervall", "Block interval", "Intervalo de bloque", "Intervallo a blocco", "Intervalle en bloc")),
    ("square_bracket_interval", "Square bracket interval", 1,
     T("Intervall mit eckiger Klammer", "Square bracket interval", "Intervalo con corchete", "Intervallo con parentesi quadra", "Intervalle avec crochet")),
    ("curly_bracket_interval", "Curly bracket interval", 2,
     T("Intervall mit geschweifter Klammer", "Curly bracket interval", "Intervalo con llave", "Intervallo con parentesi graffa", "Intervalle avec accolade")),
]
IV_PROMPT = T("Ein Intervall: ein Zeitraum auf der Zeitachse mit Beschreibung, Anfangs- und Enddatum. Auf eine Zeitachse gelegt, reicht es von seinem Anfang bis zu seinem Ende.",
              "An interval: a span on the timeline with a description, begin and end date. Dropped onto a timeline it reaches from its begin to its end.",
              "Un intervalo: un periodo en la escala de tiempo con descripción y fechas de inicio y fin. Colocado en una escala de tiempo va de su inicio a su fin.",
              "Un intervallo: un periodo sulla sequenza temporale con descrizione, data di inizio e di fine. Rilasciato su una sequenza temporale va dal suo inizio alla sua fine.",
              "Un intervalle : une période sur la chronologie avec une description, une date de début et de fin. Déposé sur une chronologie, il va de son début à sa fin.")
IV_KEYS = T("Intervall, Zeitraum, Phase, Dauer, Zeitachse, Projekt", "interval, period, phase, duration, timeline, project",
            "intervalo, periodo, fase, duración, escala de tiempo, proyecto", "intervallo, periodo, fase, durata, sequenza temporale, progetto",
            "intervalle, période, phase, durée, chronologie, projet")
IV_DESC = T("Phase", "Phase", "Fase", "Fase", "Phase")
SYNC_IV = T("Synchronisiertes Intervall", "Synchronized interval", "Intervalo sincronizado", "Intervallo sincronizzato", "Intervalle synchronisé")
SYNC_IV_PROMPT = T("Ein Intervall, dessen Daten einem anderen folgen (Zeitachse › Synchronisieren), etwa auf einer erweiterten Zeitachse. Der Rand ist gestrichelt.",
                   "An interval whose dates follow another one (Timeline › Synchronize), for example on an expanded timeline. Its outline is dashed.",
                   "Un intervalo cuyas fechas siguen a las de otro (Escala de tiempo › Sincronizar), por ejemplo en una escala de tiempo ampliada. Su contorno es discontinuo.",
                   "Un intervallo le cui date seguono quelle di un altro (Sequenza temporale › Sincronizza), per esempio su una sequenza temporale espansa. Il bordo è tratteggiato.",
                   "Un intervalle dont les dates suivent celles d'un autre (Chronologie › Synchroniser), par exemple sur une chronologie agrandie. Son contour est en tirets.")


def interval_master(file, name_u, k, names, prompt, shape_type, dashed):
    out = GEN
    out += f"# {names['de']} (SH-266, JD33): ein Block über der Zeitachse oder eine Klammer darüber, Text Beschreibung über „Anfang – Ende“.\n"
    out += f"master: {name_u}\n" + tr(names, "name") + tr(prompt, "prompt") + tr(IV_KEYS, "keywords")
    out += "".join(f"text.{l}: {{fld 0}}\\n{{cp 1}}{{fld 1}} – {{fld 2}}\n" for l in LANGS)
    out += "line_style: Connector\nfill_style: Normal\ntext_style: Normal\n\n[Shape]\n"
    out += "Width = 40 mm\nWidth.us = 1.6 in\nHeight = 10 mm\nHeight.us = 0.4 in\n"
    out += "QuickStyleType = 3\nQuickStyleLineMatrix = 100\nQuickStyleFillMatrix = 100\nQuickStyleFontMatrix = 100\n"
    out += f"QuickStyleLineColor = {106 if dashed else 101}\nQuickStyleFillColor = 101\nFillForegnd = THEMEGUARD(THEMEVAL(QuickStyleFillColor))\nFillBkgnd = FillForegnd\n"
    out += "BeginArrow = 0\nEndArrow = 0\nObjType = 4\n"
    if dashed:
        out += "LinePattern = 2\nLineWeight = 1 pt\n"
    # the block takes the timeline's thickness; brackets stand above it
    out += "TxtPinX = Width*0.5\nTxtPinY = IF(User.IT=0,Height*0.5,User.Y1+User.U*1.5)\nTxtWidth = MAX(Width,User.U*30)\nTxtHeight = User.U*9\n"
    out += "TxtLocPinX = TxtWidth*0.5\nTxtLocPinY = IF(User.IT=0,TxtHeight*0.5,0)\nTxtAngle = -Angle\nVerticalAlign = IF(User.IT=0,1,2)\n"
    out += "LeftMargin = 0.5 mm\nRightMargin = 0.5 mm\nTopMargin = 0.5 mm\nBottomMargin = 0.5 mm\n\n"
    extra = "IT:  Value = MAX(0,LOOKUP(Prop.visType,Prop.visType.Format))\n"
    extra += "# die Höhe der Klammer über der Zeitachse\nY0:  Value = Height*0.5+User.JFD_TLHeight*0.5+User.U*1.5\nY1:  Value = User.Y0+User.U*3\n"
    extra += "JFD_TLSpan:  Value = 0.2\n"
    extra += "visIntervalBegin:  Value = DATEVALUE(NOW())\nvisIntervalEnd:  Value = DATEVALUE(NOW())+30\n"
    extra += "visTLType:  Value = 0\n"
    extra += 'Ink:  Value = IF(User.IT=0,THEMEGUARD(THEMEVAL("Light")),THEMEGUARD(THEMEVAL("Dark")))\n'
    out += marker_user(shape_type, extra)
    out += "[Property]\nvisType:  Type = 1\n" + cells5("Label", T("Form", "Form", "Forma", "Forma", "Forme"))
    out += cells5("Prompt", T("Block über der Zeitachse oder Klammer darüber", "A block over the timeline or a bracket above it", "Un bloque sobre la escala de tiempo o un corchete encima", "Un blocco sulla sequenza temporale o una parentesi sopra", "Un bloc sur la chronologie ou une accolade au-dessus"))
    out += cells5("Format", IV_FORMS) + f"        Value = INDEX({k},Prop.visType.Format)\n"
    out += "visName:  Type = 0\n" + cells5("Label", T("Beschreibung", "Description", "Descripción", "Descrizione", "Description"))
    out += cells5("Prompt", T("Was in diesem Zeitraum geschieht", "What happens in this span", "Qué ocurre en este periodo", "Cosa accade in questo periodo", "Ce qui se passe pendant cette période"))
    out += cells5("Value", IV_DESC)
    out += "visIntervalBegin:  Type = 5; Value = SETATREF(User.visIntervalBegin); Format = User.visMask\n"
    out += cells5("Label", T("Anfang", "Begin", "Inicio", "Inizio", "Début"))
    out += cells5("Prompt", T("Der erste Tag des Intervalls", "The interval's first date", "La primera fecha del intervalo", "La prima data dell'intervallo", "La première date de l'intervalle"))
    out += "visIntervalEnd:  Type = 5; Value = SETATREF(User.visIntervalEnd); Format = User.visMask\n"
    out += cells5("Label", T("Ende", "End", "Fin", "Fine", "Fin"))
    out += cells5("Prompt", T("Der letzte Tag des Intervalls", "The interval's last date", "La última fecha del intervalo", "L'ultima data dell'intervallo", "La dernière date de l'intervalle"))
    out += "\n[Field]\n"
    out += 'Row  Value = Prop.visName; Type = 0; Format = "@"\n'
    out += "Row  Value = User.visIntervalBegin; Unit = date; Type = 5; Format = User.visMask\n"
    out += "Row  Value = User.visIntervalEnd; Unit = date; Type = 5; Format = User.visMask\n\n"
    out += "[Character]\nRow  Style = 1; Size = 8 pt; Color = User.Ink\nRow  Style = 0; Size = 7 pt; Color = User.Ink; Font = Char.Font\n\n"
    out += "[Paragraph]\nRow  HorzAlign = 1\n\n"
    rows = [("Form", "0", T("Form", "Form", "Forma", "Forma", "Forme"), "BeginGroup = TRUE")]
    for i in range(3):
        rows.append((f"Form{i}", f'SETF(GETREF(Prop.visType),"INDEX({i},Prop.visType.Format)")', T(*[IV_FORMS[l].split(";")[i] for l in LANGS]), f"Checked = User.IT={i}; FlyoutChild = TRUE"))
    out += actions(rows)
    out += "# der Block über der Zeitachse\n[Geometry]\nNoShow = User.IT<>0\n"
    out += "MoveTo  X = 0; Y = 0\nLineTo  X = Width; Y = 0\nLineTo  X = Width; Y = Height\nLineTo  X = 0; Y = Height\nLineTo  X = 0; Y = 0\n\n"
    # the brackets: a part with connector lines
    out += "# die Klammern\n[Part Bracket]\nline_style: Connector\n\n[Shape]\n"
    out += "QuickStyleType = 3\nQuickStyleLineMatrix = 2\nQuickStyleLineColor = 101\nBeginArrow = 0\nEndArrow = 0\n"
    if dashed:
        out += "LinePattern = 2\n"
    out += "\n[Geometry]\nNoFill = TRUE\nNoShow = Sheet.1!User.IT<>1\n"
    out += "MoveTo  X = 0; Y = Sheet.1!User.Y0\nLineTo  X = 0; Y = Sheet.1!User.Y1\nLineTo  X = Width; Y = Sheet.1!User.Y1\nLineTo  X = Width; Y = Sheet.1!User.Y0\n\n"
    # the curly bracket: quarter arcs at the ends and at the middle tip (r the radius)
    r = "MIN(Sheet.1!User.U*1.5,Width*0.25)"
    y0, ym = "Sheet.1!User.Y0", "Sheet.1!User.Y0+" + r
    yt = f"Sheet.1!User.Y0+{r}*2"
    c = "0.29289"  # 1 - cos 45°
    s = "0.70711"
    out += "[Geometry]\nNoFill = TRUE\nNoShow = Sheet.1!User.IT<>2\n"
    out += f"MoveTo  X = 0; Y = {y0}\n"
    out += f"EllipticalArcTo  X = {r}; Y = {ym}; A = {r}*{c}; B = {y0}+{r}*{s}; C = 0 deg; D = 1\n"
    out += f"LineTo  X = Width*0.5-{r}; Y = {ym}\n"
    out += f"EllipticalArcTo  X = Width*0.5; Y = {yt}; A = Width*0.5-{r}*{c}; B = {ym}+{r}*{c}; C = 0 deg; D = 1\n"
    out += f"EllipticalArcTo  X = Width*0.5+{r}; Y = {ym}; A = Width*0.5+{r}*{c}; B = {ym}+{r}*{c}; C = 0 deg; D = 1\n"
    out += f"LineTo  X = Width-{r}; Y = {ym}\n"
    out += f"EllipticalArcTo  X = Width; Y = {y0}; A = Width-{r}*{c}; B = {y0}+{r}*{s}; C = 0 deg; D = 1\n"
    return out


# ---------------------------------------------------------------- today and the elapsed time

def today_master():
    names = T("Heute-Markierung", "Today marker", "Marcador de hoy", "Indicatore di oggi", "Repère du jour")
    prompt = T("Zeigt den heutigen Tag auf der Zeitachse; jeden Tag rückt er weiter.",
               "Shows today on the timeline; it moves on every day.",
               "Muestra el día de hoy en la escala de tiempo; avanza cada día.",
               "Mostra il giorno di oggi sulla sequenza temporale; avanza ogni giorno.",
               "Montre le jour même sur la chronologie ; il avance chaque jour.")
    keys = T("heute, Stichtag, jetzt, Datum, Zeitachse", "today, now, current date, date, timeline", "hoy, ahora, fecha actual, fecha, escala de tiempo",
             "oggi, adesso, data corrente, data, sequenza temporale", "aujourd'hui, maintenant, date du jour, date, chronologie")
    text = T("Heute", "Today", "Hoy", "Oggi", "Aujourd'hui")
    out = GEN + "# Heute-Markierung (SH-266, JD33): ein roter Strich quer über die Zeitachse am heutigen Tag (DATEVALUE(NOW())).\n"
    out += "master: Today marker\n" + tr(names, "name") + tr(prompt, "prompt") + tr(keys, "keywords") + tr(text, "text")
    out += "line_style: Connector\nfill_style: Normal\ntext_style: Normal\n\n[Shape]\n"
    out += "Width = 4 mm\nWidth.us = 0.16 in\nHeight = 18 mm\nHeight.us = 0.72 in\n"
    out += "LocPinX = Width*0.5\nLocPinY = User.Ax\n"
    out += "QuickStyleType = 3\nQuickStyleLineMatrix = 100\nQuickStyleFillMatrix = 100\nQuickStyleFontMatrix = 100\n"
    out += "QuickStyleLineColor = 103\nQuickStyleFillColor = 103\nFillForegnd = THEMEGUARD(THEMEVAL(QuickStyleFillColor))\nFillBkgnd = FillForegnd\nLinePattern = 0\n"
    out += "BeginArrow = 0\nEndArrow = 0\nObjType = 4\n"
    out += "TxtPinX = Width*0.5\nTxtPinY = User.Ax+User.JFD_TLHeight*0.5+User.U*6.5\nTxtWidth = User.U*24\nTxtHeight = User.U*5\nTxtLocPinX = TxtWidth*0.5\nTxtLocPinY = 0\nTxtAngle = -Angle\n"
    out += "VerticalAlign = 2\nLeftMargin = 0 mm\nRightMargin = 0 mm\nTopMargin = 0 mm\nBottomMargin = 0 mm\n\n"
    extra = "# die Achse: so tief im Kasten, dass der Strich 3 mm unter und 6 mm über die Zeitachse reicht\n"
    extra += "Ax:  Value = User.U*3+User.JFD_TLHeight*0.5\n"
    extra += "visMilestoneDate:  Value = DATEVALUE(NOW())\n"
    out += marker_user(15, extra)
    out += "[Character]\nRow  Style = 1; Size = 8 pt; Color = THEMEGUARD(THEMEVAL(QuickStyleFillColor))\n\n[Paragraph]\nRow  HorzAlign = 1\n\n"
    out += "# der Strich und das Dreieck oben\n[Geometry]\n"
    top = "User.Ax+User.JFD_TLHeight*0.5+User.U*6"
    for i, (x, y) in enumerate([("Width*0.5-User.U*0.4", "User.Ax-User.JFD_TLHeight*0.5-User.U*3"), ("Width*0.5+User.U*0.4", "User.Ax-User.JFD_TLHeight*0.5-User.U*3"),
                                ("Width*0.5+User.U*0.4", f"{top}-User.U*2"), ("Width", top), ("0", top), ("Width*0.5-User.U*0.4", f"{top}-User.U*2"),
                                ("Width*0.5-User.U*0.4", "User.Ax-User.JFD_TLHeight*0.5-User.U*3")]):
        out += f"{'MoveTo' if i == 0 else 'LineTo'}  X = {x}; Y = {y}\n"
    return out


def elapsed_master():
    names = T("Vergangene Zeit", "Elapsed time", "Tiempo transcurrido", "Tempo trascorso", "Temps écoulé")
    prompt = T("Ein schmaler Balken in der Zeitachse von ihrem Anfang bis heute.",
               "A narrow bar inside the timeline from its begin to today.",
               "Una barra estrecha dentro de la escala de tiempo desde su inicio hasta hoy.",
               "Una barra sottile dentro la sequenza temporale dal suo inizio fino a oggi.",
               "Une barre étroite dans la chronologie, de son début à aujourd'hui.")
    keys = T("vergangen, Fortschritt, bisher, heute, Zeitachse", "elapsed, progress, so far, today, timeline", "transcurrido, progreso, hasta ahora, hoy, escala de tiempo",
             "trascorso, avanzamento, finora, oggi, sequenza temporale", "écoulé, avancement, jusqu'ici, aujourd'hui, chronologie")
    out = GEN + "# Vergangene Zeit (SH-266, JD33): ein schmaler Balken in der Zeitachse von ihrem Anfang (attach) bis heute.\n"
    out += "master: Elapsed time\n" + tr(names, "name") + tr(prompt, "prompt") + tr(keys, "keywords")
    out += "line_style: Connector\nfill_style: Normal\ntext_style: Normal\n\n[Shape]\n"
    out += "Width = 30 mm\nWidth.us = 1.2 in\nHeight = 4 mm\nHeight.us = 0.16 in\n"
    out += "QuickStyleType = 3\nQuickStyleLineMatrix = 100\nQuickStyleFillMatrix = 100\n"
    out += "QuickStyleLineColor = 104\nQuickStyleFillColor = 104\nFillForegnd = THEMEGUARD(THEMEVAL(QuickStyleFillColor))\nFillBkgnd = FillForegnd\nLinePattern = 0\n"
    out += "BeginArrow = 0\nEndArrow = 0\nObjType = 4\n\n"
    extra = "JFD_TLSpan:  Value = 0.2\nvisIntervalBegin:  Value = DATEVALUE(NOW())-30\nvisIntervalEnd:  Value = DATEVALUE(NOW())\n"
    out += marker_user(16, extra)
    out += "[Geometry]\n"
    out += "MoveTo  X = 0; Y = Height*0.5-User.JFD_TLHeight*0.18\nLineTo  X = Width; Y = Height*0.5-User.JFD_TLHeight*0.18\n"
    out += "LineTo  X = Width; Y = Height*0.5+User.JFD_TLHeight*0.18\nLineTo  X = 0; Y = Height*0.5+User.JFD_TLHeight*0.18\nLineTo  X = 0; Y = Height*0.5-User.JFD_TLHeight*0.18\n"
    return out


# ---------------------------------------------------------------- the stencil

STENCIL_NAMES = T("Zeitachsen-Shapes", "Timeline Shapes", "Formas de escala de tiempo", "Forme per sequenze temporali", "Formes de chronologie")


def main():
    folder = os.path.join(HERE, FOLDER)
    os.makedirs(folder, exist_ok=True)
    order = []

    def write(file, text):
        with open(os.path.join(folder, file + ".master"), "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
        order.append(file)

    for file, nu, kind, names, prompts, keys, expanded in TIMELINES[:3]:
        write(file, timeline_master(file, nu, kind, names, prompts, keys, expanded))
    for file, nu, k in MILESTONES:
        names = {l: ms_name(k, l) for l in LANGS}
        write(file, milestone_master(file, nu, k, names, MS_PROMPT, 13, False))
    for file, nu, k, names in INTERVALS:
        write(file, interval_master(file, nu, k, names, IV_PROMPT, 11, False))
    write("today_marker", today_master())
    write("elapsed_time", elapsed_master())
    file, nu, kind, names, prompts, keys, expanded = TIMELINES[3]
    write(file, timeline_master(file, nu, kind, names, prompts, keys, expanded))
    write("synchronized_milestone", milestone_master("synchronized_milestone", "Synchronized milestone", 0, SYNC_MS, SYNC_MS_PROMPT, 14, True))
    write("synchronized_interval", interval_master("synchronized_interval", "Synchronized interval", 0, SYNC_IV, SYNC_IV_PROMPT, 12, True))
    write("timeline_tick", tick_master())
    st = GEN
    st += "# Zeitachsen-Shapes (SH-266, JD33): Zeitachsen, Meilensteine, Intervalle, Heute, vergangene Zeit, erweiterte Zeitachse,\n"
    st += "# synchronisierte Marker; der Teilstrich ist verborgen (die App legt ihn in die Zeitachse).  Schnell-Shapes: die ersten sechs.\n"
    st += "stencil: Timeline Shapes\nfile: timeline\n" + tr(STENCIL_NAMES, "name") + "category: schedule\n"
    st += "masters: " + ", ".join(order) + "\nquick: 6\n"
    with open(os.path.join(folder, "stencil.txt"), "w", encoding="utf-8", newline="\n") as f:
        f.write(st)
    print(f"wrote {len(order)} masters to {folder}")


if __name__ == "__main__":
    main()

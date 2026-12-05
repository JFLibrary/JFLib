#!/usr/bin/env python3
# make_schedule.py -- (JD40) writes the masters of the schedule stencils from the tables below:
# stencils/gantt (SH-263 Gantt-Diagramm-Shapes), stencils/calendar (SH-264 Kalender-Shapes) and
# stencils/pert (SH-265 PERT-Diagramm-Shapes).  Deterministic; run it after a change here and commit
# what it writes:
#
#     python apps/JFDiagrammer/stencils/make_schedule.py
#
# Do not edit the .master files of those folders by hand (their first line says so); stencil.txt is
# written here as well, the two callouts of gantt/ are copied from callouts/ (same NameU).
#
# What the masters are (stencils/README.md, "Terminplan"; diagram_core::gantt, calendar, pert):
#
# - Cell names are our own (JFD_G..., JFD_C..., Prop.ES ...): Visio's Gantt chart, calendar and PERT
#   shapes are driven by its add-ons, ours by formulas that Visio computes as well.
# - Dates in arithmetic are plain numbers (days since 30.12.1899): Visio 16 types every result of a
#   formula that reads a date as a date ("09.01.1900" for a duration of 10, measured 2026-12-05),
#   x/DATETIME(1) gives the plain number, DATETIME(x) the date again.  Shape data that show a date
#   are DATETIME(...), counts are plain.
# - Working days: a week of User.JFD_GK days from weekday User.JFD_GWFirst (1 Monday .. 7 Sunday).
#   g(x) = K*INT((x-E)/7)+MIN(MODULUS(x-E,7)+1,K) counts the working days up to day x (E = the epoch,
#   a first working day: JFD_GWFirst+1), its inverse E+7*INT((G-1)/K)+MODULUS(G-1,K) is the G-th
#   working day; diagram_core::gantt::Week computes the same.
# - Gantt chart: a group (the frame: header, scale) whose members the app lays out: task rows
#   (master "Gantt task", a group of cells and the bar), links (master "Gantt link", glued from the
#   end of one bar to the start of another) and the ticks of the scale (master "Gantt tick").  A row
#   reads the chart through mirror cells (User.JFD_G... = Sheet.N!User.JFD_G...), its place by its
#   number.  Start = MAX(plan, the day after each predecessor) (SETATREF: typing a start sets the
#   plan), finish from start and duration in working days (SETATREF: typing a finish sets the
#   duration), a summary row from its children by formula: in Visio too a changed date moves the
#   bars that follow.
# - Calendar: month, week and day sheets (groups of day cells whose dates come from Prop.Month /
#   Prop.Year by formula, holidays of the app's region by formula, Easter included); appointments
#   and multi-day events are set onto a sheet by the app and follow their dates by formula.
# - PERT: nodes with Prop.Duration and the early and late dates and floats as formulas the app writes
#   from the links (forward and backward pass), so that Visio recalculates the network too.
# - Colours: design colours only (variant colours 100-106 with THEMEVAL(QuickStyle...Color), tints
#   and shades of them); table rules 0.5 pt in a light tint of the slate variant colour (a table grid
#   in 1 pt would weigh more than the bars).

import os
import shutil

HERE = os.path.dirname(os.path.abspath(__file__))
LANGS = ("de", "en", "es", "it", "fr")
GEN = "# Erzeugt von stencils/make_schedule.py (JD40) -- nicht von Hand ändern.\n"

# 1 January 2026 (days since 30.12.1899), 5 January 2026 (a Monday), 1 March 2026
D_JAN1 = 46023
D_JAN5 = 46027
D_MAR1 = 46082


def T(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


def tr(table, key):
    return "".join(f"{key}.{l}: {table[l]}\n" for l in LANGS)


def q(s):
    return s.replace('"', '""')


def cells5(name, table, indent="        "):
    return "".join(f'{indent}{name}.{l} = "{q(table[l])}"\n' for l in LANGS)


def lang_row(name, cell, table):
    """a named row whose cell is a text in five languages (the first on the head line)"""
    rest = "".join(f'        {cell}.{l} = "{q(table[l])}"\n' for l in LANGS[1:])
    return f'{name}:  {cell}.de = "{q(table["de"])}"\n' + rest


def us(mm):
    """the US length for `mm` millimetres: 1 mm = 0.04 in, as the other stencils round"""
    v = round(mm * 0.04, 4)
    return f"{v:g}"


def length(name, mm):
    """a single cell `name` of `mm` millimetres with its US line"""
    return f"{name} = {mm:g} mm\n{name}.us = {us(mm)} in\n"


def len_row(name, mm):
    """a named row whose Value is `mm` millimetres"""
    return f"{name}:  Value = {mm:g} mm\n    Value.us = {us(mm)} in\n"


def texts(table):
    return "".join(f"text.{l}: {table[l]}\n" for l in LANGS)


def fld_text():
    return "".join(f"text.{l}: {{fld 0}}\n" for l in LANGS)


def head(nu, names, prompts, keywords, comment):
    out = GEN + f"# {comment}\n"
    out += f"master: {nu}\n" + tr(names, "name") + tr(prompts, "prompt") + tr(keywords, "keywords")
    return out


def path(points, first="MoveTo"):
    out = ""
    for i, (x, y) in enumerate(points):
        out += f"{first if i == 0 else 'LineTo'}  X = {x}; Y = {y}\n"
    return out


def text_box_shape(pinx, piny, width, height, hide=None, align_v=1, margins=("0 mm", "0 mm", "0 mm", "0 mm")):
    """the [Shape] lines of a text part placed by GUARD formulas"""
    out = f"PinX = GUARD({pinx})\nPinY = GUARD({piny})\nWidth = GUARD({width})\nHeight = GUARD({height})\n"
    out += "LocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\nAngle = GUARD(0 deg)\n"
    if hide:
        out += f"HideText = {hide}\n"
    l, r, t, b = margins
    out += f"VerticalAlign = {align_v}\nLeftMargin = {l}\nRightMargin = {r}\nTopMargin = {t}\nBottomMargin = {b}\n"
    return out


# table rules: thin and light (see the head comment)
RULE_LINE = 'LineWeight = 0.5 pt\nLineColor = THEMEGUARD(TINT(THEMEVAL("VariantColor7"),110))\nLinePattern = 1\n'
RULE_SHAPE = "QuickStyleType = 3\nQuickStyleLineMatrix = 2\nQuickStyleLineColor = 106\nBeginArrow = 0\nEndArrow = 0\n" + RULE_LINE


# ================================================================ Gantt (SH-263)

G_COLS = [
    # cell suffix, header text, default width mm
    ("1", T("Nr.", "No.", "N.º", "N.", "N°"), 8),
    ("2", T("Vorgang", "Task", "Tarea", "Attività", "Tâche"), 45),
    ("3", T("Anfang", "Start", "Inicio", "Inizio", "Début"), 17),
    ("4", T("Ende", "Finish", "Fin", "Fine", "Fin"), 17),
    ("5", T("Dauer", "Duration", "Duración", "Durata", "Durée"), 15),
    ("6", T("Fortschritt", "Complete", "Progreso", "Avanzamento", "Avancement"), 0),
    ("7", T("Ressourcen", "Resources", "Recursos", "Risorse", "Ressources"), 0),
]

# date pictures without braces: Visio 16 shows nothing for a picture in braces in a document whose language
# it leaves unset (DocLangID 4096; measured, notes jd40-terminplan.md); the app formats them as dates too
G_DATE_MASK = T("dd.MM.yy", "M/d/yy", "dd/MM/yy", "dd/MM/yy", "dd/MM/yy")
G_SHORT_MASK = T("d.M.", "M/d", "d/M", "d/M", "d/M")
G_DAY1 = T("Tag", "day", "día", "giorno", "jour")
G_DAYS = T("Tage", "days", "días", "giorni", "jours")
G_WEEK = T("KW", "W", "S", "S", "S")

# the chart's cells that a row and a tick mirror (attach writes Sheet.N!User.<name>)
G_MIRROR = ["JFD_GStart", "JFD_GEnd", "JFD_GDayW", "JFD_GE", "JFD_GK", "JFD_GRowH"] + \
           [f"JFD_GW{c}" for c, _, _ in G_COLS] + [f"JFD_GX{i}" for i in range(1, 9)] + \
           ["JFD_GDateMask", "JFD_GDay1", "JFD_GDays"]


def g_of(x):
    """the working days up to day x (plain numbers; see the head comment)"""
    return f"User.JFD_GK*INT(({x}-User.JFD_GE)/7)+MIN(MODULUS({x}-User.JFD_GE,7)+1,User.JFD_GK)"


def g_inv(G):
    """the G-th working day"""
    return f"User.JFD_GE+7*INT(({G}-1)/User.JFD_GK)+MODULUS({G}-1,User.JFD_GK)"


def chart_scale_rows():
    """the chart's own cells (also the defaults of a row's and a tick's mirrors)"""
    out = f"JFD_GStart:  Value = {D_JAN1}\n"
    out += f"JFD_GEnd:  Value = {D_MAR1}\n"
    out += len_row("JFD_GDayW", 2)
    out += "JFD_GWFirst:  Value = 1\nJFD_GWDays:  Value = 5\n"
    return out


def mirror_defaults(kind):
    """a row's copies of the chart's cells as the master holds them: loose (dropped beside a chart,
    or in Visio) a row is its bar alone -- no columns, a scale of its own days (a milestone: its
    diamond in the middle)"""
    if kind == 1:
        out = f"JFD_GStart:  Value = {D_JAN5 - 1}\nJFD_GEnd:  Value = {D_JAN5 + 1}\n" + len_row("JFD_GDayW", 3.5)
    else:
        out = f"JFD_GStart:  Value = {D_JAN5}\nJFD_GEnd:  Value = {D_JAN5 + 5}\n" + len_row("JFD_GDayW", 6)
    out += "JFD_GE:  Value = 2\nJFD_GK:  Value = 5\n"
    out += len_row("JFD_GRowH", 7)
    for c, _, w in G_COLS:
        out += len_row(f"JFD_GW{c}", 0)
    for i in range(8):
        out += len_row(f"JFD_GX{i + 1}", 0)
    out += lang_row("JFD_GDateMask", "Value", G_DATE_MASK)
    out += lang_row("JFD_GDay1", "Value", G_DAY1)
    out += lang_row("JFD_GDays", "Value", G_DAYS)
    return out


def gantt_chart():
    names = T("Gantt-Diagramm", "Gantt chart", "Diagrama de Gantt", "Diagramma di Gantt", "Diagramme de Gantt")
    prompts = T("Ein Gantt-Diagramm: links die Vorgänge als Tabelle (Nummer, Name, Anfang, Ende, Dauer), rechts ihre Balken auf einer Zeitskala. Abgelegt fragt es nach Zeitraum und Vorgängen (Gantt-Optionen).",
                "A Gantt chart: the tasks as a table on the left (number, name, start, finish, duration), their bars on a time scale on the right. Dropped, it asks for the time span and the tasks (Gantt options).",
                "Un diagrama de Gantt: a la izquierda las tareas en una tabla (número, nombre, inicio, fin, duración), a la derecha sus barras sobre una escala de tiempo. Al colocarlo pide el periodo y las tareas (opciones de Gantt).",
                "Un diagramma di Gantt: a sinistra le attività in una tabella (numero, nome, inizio, fine, durata), a destra le loro barre su una scala temporale. Rilasciato chiede il periodo e le attività (opzioni Gantt).",
                "Un diagramme de Gantt : à gauche les tâches dans un tableau (numéro, nom, début, fin, durée), à droite leurs barres sur une échelle de temps. Déposé, il demande la période et les tâches (options Gantt).")
    keys = T("Gantt, Balkenplan, Terminplan, Projektplan, Vorgänge, Zeitplan", "Gantt, bar chart, schedule, project plan, tasks, timeline",
             "Gantt, diagrama de barras, cronograma, plan de proyecto, tareas, calendario", "Gantt, diagramma a barre, cronoprogramma, piano di progetto, attività, pianificazione",
             "Gantt, diagramme à barres, planning, plan de projet, tâches, échéancier")
    out = head("Gantt chart", names, prompts, keys, "Gantt-Diagramm (SH-263, JD40): der Rahmen mit Kopf und Skala; Vorgänge, Verknüpfungen und Teilstriche legt die App als Untershapes hinein.")
    out += "line_style: Connector\nfill_style: Normal\ntext_style: Normal\n\n[Shape]\n"
    out += "Width = GUARD(User.JFD_GX8+(User.JFD_GEnd-User.JFD_GStart)*User.JFD_GDayW)\n"
    out += "Height = GUARD(User.JFD_GHeadH+MAX(User.JFD_GRows,1)*User.JFD_GRowH)\n"
    # the pin at the top left: new rows and a longer scale make the chart grow down and right
    out += "LocPinX = 0 mm\nLocPinY = Height\n" + length("PinX", 0) + length("PinY", 19)
    out += "QuickStyleType = 3\nQuickStyleLineMatrix = 1\nBeginArrow = 0\nEndArrow = 0\nHideText = TRUE\n\n"
    out += "[User]\n" + len_row("U", 1)
    out += "JFD_GChart:  Value = 1\n"
    out += chart_scale_rows()
    out += "JFD_GE:  Value = User.JFD_GWFirst+1\nJFD_GK:  Value = MAX(1,MIN(7,User.JFD_GWDays))\n"
    out += "# die Einheiten der beiden Bänder der Skala (diagram_core::timeline::Scale: 3 Tage, 4 Wochen, 5 Monate, 6 Quartale, 7 Jahre)\n"
    out += "JFD_GMajor:  Value = 5\nJFD_GMinor:  Value = 4\n"
    out += len_row("JFD_GRowH", 7)
    out += len_row("JFD_GHeadH", 12)
    out += "JFD_GRows:  Value = 0\n"
    for c, _, w in G_COLS:
        out += len_row(f"JFD_GW{c}", w)
    out += "JFD_GX1:  Value = 0 mm\n    Value.us = 0 in\n"
    for i in range(2, 9):
        out += f"JFD_GX{i}:  Value = User.JFD_GX{i - 1}+User.JFD_GW{i - 1}\n"
    out += lang_row("JFD_GDateMask", "Value", G_DATE_MASK)
    out += lang_row("JFD_GShortMask", "Value", G_SHORT_MASK)
    out += lang_row("JFD_GDay1", "Value", G_DAY1)
    out += lang_row("JFD_GDays", "Value", G_DAYS)
    out += lang_row("JFD_GWeek", "Value", G_WEEK)
    out += 'JFD_GTaskMaster:  Value = USE("Gantt task")\nJFD_GLinkMaster:  Value = USE("Gantt link")\nJFD_GTickMaster:  Value = USE("Gantt tick")\n'
    out += 'JFD_GMilestoneMaster:  Value = USE("Gantt milestone")\nJFD_GSummaryMaster:  Value = USE("Gantt summary")\n\n'
    # the header band (a tint of the variant colour)
    out += "# das Band des Kopfs\n[Part Band]\n\n[Shape]\n"
    out += 'FillForegnd = THEMEGUARD(TINT(THEMEVAL("VariantColor1"),125))\nFillBkgnd = FillForegnd\n\n'
    out += "[Geometry]\nNoLine = TRUE\n"
    out += path([("0", "Height-Sheet.1!User.JFD_GHeadH"), ("Width", "Height-Sheet.1!User.JFD_GHeadH"), ("Width", "Height"), ("0", "Height"), ("0", "Height-Sheet.1!User.JFD_GHeadH")]) + "\n"
    # the lines: outline, under the header, between the bands, table | scale, header columns
    out += "# die Linien: Umriss, unter dem Kopf, zwischen den Bändern, Tabelle | Skala, Spalten im Kopf\n[Part Lines]\nline_style: Connector\n\n[Shape]\n"
    out += "QuickStyleType = 3\nQuickStyleLineMatrix = 1\nBeginArrow = 0\nEndArrow = 0\n\n"
    out += "[Geometry]\nNoFill = TRUE\n" + path([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height"), ("0", "0")]) + "\n"
    out += "[Geometry]\nNoFill = TRUE\n" + path([("0", "Height-Sheet.1!User.JFD_GHeadH"), ("Width", "Height-Sheet.1!User.JFD_GHeadH")]) + "\n"
    out += "[Geometry]\nNoFill = TRUE\n" + path([("Sheet.1!User.JFD_GX8", "0"), ("Sheet.1!User.JFD_GX8", "Height")]) + "\n"
    out += "[Part Rules]\nline_style: Connector\n\n[Shape]\n" + RULE_SHAPE + "\n"
    out += "[Geometry]\nNoFill = TRUE\n" + path([("Sheet.1!User.JFD_GX8", "Height-Sheet.1!User.JFD_GHeadH*0.5"), ("Width", "Height-Sheet.1!User.JFD_GHeadH*0.5")]) + "\n"
    for c, _, _ in G_COLS[1:]:
        out += f"[Geometry]\nNoFill = TRUE\nNoShow = Sheet.1!User.JFD_GW{c}<=0\n"
        out += path([(f"Sheet.1!User.JFD_GX{c}", "Height-Sheet.1!User.JFD_GHeadH"), (f"Sheet.1!User.JFD_GX{c}", "Height")]) + "\n"
    # the column titles
    for c, title, _ in G_COLS:
        out += f"[Part Title{c}]\n" + texts(title) + "style: Text Only\n\n[Shape]\n"
        out += text_box_shape(f"Sheet.1!User.JFD_GX{c}+Sheet.1!User.JFD_GW{c}*0.5", "Sheet.1!Height-Sheet.1!User.JFD_GHeadH*0.5",
                              f"MAX(Sheet.1!User.JFD_GW{c},Sheet.1!User.U*0.1)", "Sheet.1!User.JFD_GHeadH", hide=f"Sheet.1!User.JFD_GW{c}<=0",
                              margins=("1 mm", "1 mm", "0 mm", "0 mm"))
        out += "\n[Character]\nRow  Style = 1; Size = 8 pt\n\n[Paragraph]\nRow  HorzAlign = " + ("0" if c == "2" else "1") + "\n\n"
    return out


def gantt_tick():
    names = T("Skalenfeld", "Scale cell", "Celda de escala", "Cella della scala", "Case d'échelle")
    prompts = T("Ein Abschnitt der Zeitskala eines Gantt-Diagramms (Monat, Woche, Tag ...).", "A period of a Gantt chart's time scale (month, week, day ...).",
                "Un periodo de la escala de tiempo de un diagrama de Gantt (mes, semana, día...).", "Un periodo della scala temporale di un diagramma di Gantt (mese, settimana, giorno...).",
                "Une période de l'échelle de temps d'un diagramme de Gantt (mois, semaine, jour...).")
    out = GEN + "# Skalenfeld (SH-263, JD40): ein Abschnitt eines Bands der Skala; die App legt es in das Gantt-Diagramm und\n"
    out += "# schreibt seine Daten und die Bezüge auf den Rahmen (diagram_core::gantt::relayout_scale).  Der Strich links reicht\n"
    out += "# im oberen Band durch die Zeilen; im unteren Band mit Tagen färbt es arbeitsfreie Tage in den Zeilen.\n"
    out += "master: Gantt tick\n" + tr(names, "name") + tr(prompts, "prompt")
    out += fld_text() + "line_style: Connector\nfill_style: Normal\ntext_style: Normal\nhidden: true\n\n[Shape]\n"
    out += length("Width", 30) + length("Height", 6)
    out += "QuickStyleType = 3\nQuickStyleLineMatrix = 2\nQuickStyleLineColor = 106\nQuickStyleFontMatrix = 100\nBeginArrow = 0\nEndArrow = 0\n"
    out += RULE_LINE
    out += 'FillForegnd = THEMEGUARD(TINT(THEMEVAL("VariantColor7"),150))\nFillBkgnd = FillForegnd\n'
    out += "HideText = TEXTWIDTH(TheText)>Width+User.U*0.5\n"
    out += "VerticalAlign = 1\nLeftMargin = 0 mm\nRightMargin = 0 mm\nTopMargin = 0 mm\nBottomMargin = 0 mm\n\n"
    out += "[User]\n" + len_row("U", 1)
    out += f"JFD_TickDate:  Value = {D_JAN1}\nJFD_TickEnd:  Value = {D_JAN1 + 31}\n"
    out += "# 0 oberes Band (Strich durch die Zeilen), 1 unteres Band; 1: arbeitsfreie Tage färben\n"
    out += "JFD_TickBand:  Value = 0\nJFD_TickShade:  Value = 0\n"
    out += "# die Beschriftung als Text (Wochen-, Quartals- und Jahresnummern); Daten zeigt das Datumsfeld\n"
    out += 'JFD_TickLabel:  Value = ""\n'
    out += "JFD_GE:  Value = 2\nJFD_GK:  Value = 5\n"
    out += len_row("JFD_GBodyH", 21)
    out += "JFD_Off:  Value = MODULUS(User.JFD_TickDate-User.JFD_GE,7)>=User.JFD_GK\n\n"
    # a date field, not FORMAT(): Visio formats a field itself; FORMAT() with a date picture gives #VALUE! in a
    # document whose language Visio leaves unset (4096; measured in Visio 16, notes jd40-terminplan.md)
    out += "[Field]\nRow  Value = DATETIME(User.JFD_TickDate); Unit = date; Type = 5; Format = \"MMMM yyyy\"\n\n"
    out += "[Character]\nRow  Size = 7 pt\n\n[Paragraph]\nRow  HorzAlign = 1\n\n"
    out += "# der Strich am Anfang, im oberen Band bis unter die Zeilen\n[Geometry]\nNoFill = TRUE\n"
    out += path([("0", "0"), ("0", "Height")]) + "\n"
    out += "[Geometry]\nNoFill = TRUE\nNoShow = User.JFD_TickBand<>0\n" + path([("0", "0"), ("0", "-User.JFD_GBodyH")]) + "\n"
    out += "# arbeitsfreier Tag: Fläche über die Zeilen\n[Geometry]\nNoLine = TRUE\nNoShow = OR(User.JFD_TickShade=0,NOT(User.JFD_Off))\n"
    out += path([("0", "0"), ("Width", "0"), ("Width", "-User.JFD_GBodyH"), ("0", "-User.JFD_GBodyH"), ("0", "0")])
    return out


G_KIND_NAMES = {
    0: ("Gantt task", "task", T("Vorgang", "Task", "Tarea", "Attività", "Tâche")),
    1: ("Gantt milestone", "milestone", T("Meilenstein", "Milestone", "Hito", "Milestone", "Jalon")),
    2: ("Gantt summary", "summary_task", T("Sammelvorgang", "Summary task", "Tarea de resumen", "Attività di riepilogo", "Tâche récapitulative")),
}


def gantt_row(kind):
    nu, _, names = G_KIND_NAMES[kind]
    prompts = {
        0: T("Ein Vorgang: eine Zeile mit Nummer, Name, Anfang, Ende und Dauer (Arbeitstage) und sein Balken. Auf ein Gantt-Diagramm gelegt, wird er dort eine Zeile; der gelbe Punkt am Ende des Balkens ändert das Ende.",
             "A task: a row with number, name, start, finish and duration (working days) and its bar. Dropped onto a Gantt chart it becomes a row there; the yellow handle at the end of the bar changes the finish.",
             "Una tarea: una fila con número, nombre, inicio, fin y duración (días laborables) y su barra. Colocada en un diagrama de Gantt se convierte en una fila; el punto amarillo al final de la barra cambia el fin.",
             "Un'attività: una riga con numero, nome, inizio, fine e durata (giorni lavorativi) e la sua barra. Rilasciata su un diagramma di Gantt diventa una riga; il punto giallo alla fine della barra cambia la fine.",
             "Une tâche : une ligne avec numéro, nom, début, fin et durée (jours ouvrés) et sa barre. Déposée sur un diagramme de Gantt, elle y devient une ligne ; la poignée jaune au bout de la barre change la fin."),
        1: T("Ein Meilenstein: ein Termin ohne Dauer, als Raute auf der Zeitskala. Auf ein Gantt-Diagramm gelegt, wird er dort eine Zeile.",
             "A milestone: a date without duration, a diamond on the time scale. Dropped onto a Gantt chart it becomes a row there.",
             "Un hito: una fecha sin duración, un rombo en la escala de tiempo. Colocado en un diagrama de Gantt se convierte en una fila.",
             "Una milestone: una data senza durata, un rombo sulla scala temporale. Rilasciata su un diagramma di Gantt diventa una riga.",
             "Un jalon : une date sans durée, un losange sur l'échelle de temps. Déposé sur un diagramme de Gantt, il y devient une ligne."),
        2: T("Ein Sammelvorgang: fasst die eingerückten Vorgänge darunter zusammen, Anfang, Ende und Fortschritt folgen ihnen.",
             "A summary task: sums up the indented tasks below it; its start, finish and progress follow them.",
             "Una tarea de resumen: resume las tareas sangradas debajo; su inicio, fin y progreso las siguen.",
             "Un'attività di riepilogo: riassume le attività rientrate sotto di essa; inizio, fine e avanzamento le seguono.",
             "Une tâche récapitulative : résume les tâches en retrait au-dessous ; son début, sa fin et son avancement les suivent."),
    }[kind]
    keys = {
        0: T("Vorgang, Aufgabe, Balken, Gantt, Arbeitspaket, Termin", "task, activity, bar, Gantt, work package, schedule",
             "tarea, actividad, barra, Gantt, paquete de trabajo, plazo", "attività, compito, barra, Gantt, pacchetto di lavoro, scadenza",
             "tâche, activité, barre, Gantt, lot de travail, échéance"),
        1: T("Meilenstein, Termin, Raute, Gantt, Stichtag", "milestone, date, diamond, Gantt, deadline", "hito, fecha, rombo, Gantt, fecha límite",
             "milestone, data, rombo, Gantt, scadenza", "jalon, date, losange, Gantt, échéance"),
        2: T("Sammelvorgang, Phase, Gliederung, Gantt, Zusammenfassung", "summary task, phase, outline, Gantt, summary", "resumen, fase, esquema, Gantt, tarea resumen",
             "riepilogo, fase, struttura, Gantt, sommario", "récapitulatif, phase, plan, Gantt, synthèse"),
    }[kind]
    default_name = names
    out = head(nu, names, prompts, keys, f"{names['de']} (SH-263, JD40): eine Zeile des Gantt-Diagramms, eine Gruppe aus Zellen und Balken; "
               "gantt::attach schreibt die Bezüge auf den Rahmen.")
    out += "line_style: Connector\nfill_style: Normal\ntext_style: Normal\n\n[Shape]\n"
    out += length("Width", 7 if kind == 1 else 30) + length("Height", 7)
    # a click selects the row, never one of its cells (their texts come from the shape data)
    out += "SelectMode = 0\n"
    out += "QuickStyleType = 3\nQuickStyleLineMatrix = 1\nBeginArrow = 0\nEndArrow = 0\nHideText = TRUE\n\n"
    out += "[User]\n" + len_row("U", 1)
    out += f"JFD_GIndex:  Value = 1\nJFD_GLevel:  Value = 0\nJFD_GKind:  Value = {kind}\n"
    out += f"JFD_GPlan:  Value = {D_JAN5}\n"
    out += mirror_defaults(kind)
    out += "# Anfang und Ende als Zahl, die Arbeitstage bis vor den Anfang, der erste Arbeitstag nach dem Ende\n"
    out += "JFD_GSn:  Value = INT(Prop.Start/DATETIME(1))\n"
    out += "JFD_GFn:  Value = INT(Prop.Finish/DATETIME(1))\n"
    out += f"JFD_GS0:  Value = {g_of('User.JFD_GSn-1')}\n"
    out += "JFD_GDn:  Value = MAX(INT(Prop.Duration),1)\n"
    if kind == 1:
        out += f"JFD_GNext:  Value = {g_inv('User.JFD_GS0+1')}\n"
    else:
        out += f"JFD_GNext:  Value = {g_inv(g_of('User.JFD_GFn') + '+1')}\n"
    out += "# die Lage des Balkens (ungekürzt, dann auf die Skala gekürzt)\n"
    out += "XS:  Value = User.JFD_GX8+(User.JFD_GSn-User.JFD_GStart)*User.JFD_GDayW\n"
    if kind == 1:
        out += "XF:  Value = User.XS\n"
    else:
        out += "XF:  Value = User.JFD_GX8+(User.JFD_GFn+1-User.JFD_GStart)*User.JFD_GDayW\n"
    out += "B0:  Value = MIN(MAX(User.XS,User.JFD_GX8),Width)\nB1:  Value = MIN(MAX(User.XF,User.JFD_GX8),Width)\n"
    out += "XP:  Value = MIN(MAX(User.XS+(User.XF-User.XS)*MAX(MIN(Prop.Complete,100),0)/100,User.JFD_GX8),Width)\n"
    out += "Bar:  Value = IF(User.JFD_GKind=1,AND(User.XS>=User.JFD_GX8,User.XS<=Width),User.B1>User.B0)\n"
    out += "R:  Value = Height*0.3\n\n"
    # shape data
    out += "[Property]\n"
    out += "Name:  Type = 0\n" + cells5("Label", T("Name", "Name", "Nombre", "Nome", "Nom"))
    out += cells5("Prompt", T("Der Name des Vorgangs", "The task's name", "El nombre de la tarea", "Il nome dell'attività", "Le nom de la tâche"))
    out += cells5("Value", default_name)
    out += "Start:  Type = 5; Format = User.JFD_GDateMask\n" + cells5("Label", T("Anfang", "Start", "Inicio", "Inizio", "Début"))
    out += cells5("Prompt", T("Der erste Arbeitstag (frühestens nach den Vorgängern)", "The first working day (not before the predecessors end)",
                              "El primer día laborable (no antes de que terminen las predecesoras)", "Il primo giorno lavorativo (non prima della fine delle predecessore)",
                              "Le premier jour ouvré (pas avant la fin des prédécesseurs)"))
    out += "        Value = DATETIME(SETATREF(User.JFD_GPlan))\n"
    out += "Finish:  Type = 5; Format = User.JFD_GDateMask\n" + cells5("Label", T("Ende", "Finish", "Fin", "Fine", "Fin"))
    out += cells5("Prompt", T("Der letzte Arbeitstag", "The last working day", "El último día laborable", "L'ultimo giorno lavorativo", "Le dernier jour ouvré"))
    if kind == 1:
        out += "        Value = GUARD(Prop.Start)\n"
    else:
        # SETATREF once, its value times 0: typing a finish sends its working days into Prop.Duration
        redirect = "SETATREF(Prop.Duration,SETATREFEVAL(MAX(" + g_of("INT(SETATREFEXPR()/DATETIME(1))") + "-User.JFD_GS0,1)))"
        out += f"        Value = DATETIME({g_inv('User.JFD_GS0+User.JFD_GDn')}+0*{redirect})\n"
    out += "Duration:  Type = 2; Format = \"0\"\n" + cells5("Label", T("Dauer", "Duration", "Duración", "Durata", "Durée"))
    out += cells5("Prompt", T("Die Dauer in Arbeitstagen", "The duration in working days", "La duración en días laborables", "La durata in giorni lavorativi", "La durée en jours ouvrés"))
    out += "        Value = " + ("GUARD(0)" if kind == 1 else "5") + "\n"
    out += "Complete:  Type = 2; Format = \"0\"\n" + cells5("Label", T("Fortschritt (%)", "Complete (%)", "Progreso (%)", "Avanzamento (%)", "Avancement (%)"))
    out += cells5("Prompt", T("Wie viel erledigt ist, in Prozent", "How much is done, in percent", "Cuánto está hecho, en porcentaje", "Quanto è fatto, in percentuale", "Ce qui est fait, en pourcentage"))
    out += "        Value = 0\n"
    out += "Resources:  Type = 0\n" + cells5("Label", T("Ressourcen", "Resources", "Recursos", "Risorse", "Ressources"))
    out += cells5("Prompt", T("Wer oder was daran arbeitet", "Who or what works on it", "Quién o qué trabaja en ella", "Chi o cosa ci lavora", "Qui ou quoi y travaille"))
    out += '        Value = ""\n\n'
    # connection points: the bar's start and end
    out += "# Anfang und Ende des Balkens: dort kleben die Verknüpfungen\n[Connection]\n"
    if kind == 1:
        out += "Row  X = User.XS-User.R; Y = Height*0.5; DirX = 1; DirY = 0\nRow  X = User.XS+User.R; Y = Height*0.5; DirX = -1; DirY = 0\n\n"
    else:
        out += "Row  X = User.B0; Y = Height*0.5; DirX = 1; DirY = 0\nRow  X = User.B1; Y = Height*0.5; DirX = -1; DirY = 0\n\n"
    # the end handle (tasks): drags the finish
    if kind == 0:
        # the handle sits at the end of the bar (a function of the duration); dragged, SETATREF sends the
        # working days up to the day under it into Prop.Duration
        day = "ROUND((SETATREFEXPR()-User.JFD_GX8)/User.JFD_GDayW,0)+User.JFD_GStart-1"
        dur = f"SETATREF(Prop.Duration,SETATREFEVAL(MAX({g_of(day)}-User.JFD_GS0,1)))"
        out += "[Controls]\n"
        out += f"Finish:  X = User.JFD_GX8+(User.JFD_GFn+1-User.JFD_GStart)*User.JFD_GDayW+{dur}*User.U*0; Y = Height*0.5\n"
        out += "        XDyn = Controls.Finish; YDyn = Controls.Finish.Y\n        XCon = 2; YCon = 1; CanGlue = FALSE\n"
        out += cells5("Tip", T("Ende verschieben", "Move the finish", "Mover el fin", "Spostare la fine", "Déplacer la fin"))
        out += "\n"
    # the rules of the row
    out += "# die Linien der Zeile: unten und zwischen den Spalten\n[Part Rules]\nline_style: Connector\n\n[Shape]\n" + RULE_SHAPE + "\n"
    # (loose, without columns, the row is its bar alone)
    out += "[Geometry]\nNoFill = TRUE\nNoShow = Sheet.1!User.JFD_GX8<=0\n" + path([("0", "0"), ("Width", "0")]) + "\n"
    for c, _, _ in G_COLS[1:]:
        out += f"[Geometry]\nNoFill = TRUE\nNoShow = Sheet.1!User.JFD_GW{c}<=0\n" + path([(f"Sheet.1!User.JFD_GX{c}", "0"), (f"Sheet.1!User.JFD_GX{c}", "Height")]) + "\n"
    out += "[Geometry]\nNoFill = TRUE\nNoShow = Sheet.1!User.JFD_GX8<=0\n" + path([("Sheet.1!User.JFD_GX8", "0"), ("Sheet.1!User.JFD_GX8", "Height")]) + "\n"
    # the cells
    cell_fields = {
        "1": ("Sheet.1!User.JFD_GIndex", "Type = 2; Format = \"0\""),
        "2": ("Sheet.1!Prop.Name", "Type = 0; Format = \"@\""),
        "3": ("Sheet.1!Prop.Start", "Unit = date; Type = 5; Format = Sheet.1!User.JFD_GDateMask"),
        "4": ("Sheet.1!Prop.Finish", "Unit = date; Type = 5; Format = Sheet.1!User.JFD_GDateMask"),
        "5": ("Sheet.1!Prop.Duration&\" \"&IF(Sheet.1!Prop.Duration=1,Sheet.1!User.JFD_GDay1,Sheet.1!User.JFD_GDays)", "Type = 0; Format = \"@\""),
        "6": ("ROUND(Sheet.1!Prop.Complete,0)&\" %\"", "Type = 0; Format = \"@\""),
        "7": ("Sheet.1!Prop.Resources", "Type = 0; Format = \"@\""),
    }
    for c, _, _ in G_COLS:
        out += f"[Part Cell{c}]\n" + fld_text() + "style: Text Only\n\n[Shape]\n"
        left = "Sheet.1!User.U+Sheet.1!User.JFD_GLevel*Sheet.1!User.U*3" if c == "2" else "0.5 mm"
        out += text_box_shape(f"Sheet.1!User.JFD_GX{c}+Sheet.1!User.JFD_GW{c}*0.5", "Sheet.1!Height*0.5",
                              f"MAX(Sheet.1!User.JFD_GW{c},Sheet.1!User.U*0.1)", "Sheet.1!Height", hide=f"Sheet.1!User.JFD_GW{c}<=0",
                              margins=(left, "0.5 mm", "0 mm", "0 mm"))
        val, rest = cell_fields[c]
        out += f"\n[Field]\nRow  Value = {val}; {rest}\n\n"
        style = "IF(Sheet.1!User.JFD_GKind=2,1,0)"
        out += f"[Character]\nRow  Style = {style}; Size = 8 pt\n\n[Paragraph]\nRow  HorzAlign = " + ("0" if c in ("2", "7") else "1") + "\n\n"
    # the bar: a task, a summary or a milestone
    out += "# der Balken: Vorgang (Variantenfarbe 1), Sammelvorgang (Schiefer, Enden nach unten), Meilenstein (Raute, Ocker)\n[Part Bar]\n\n[Shape]\n"
    out += "QuickStyleFillColor = IF(Sheet.1!User.JFD_GKind=1,102,IF(Sheet.1!User.JFD_GKind=2,106,100))\n"
    out += "FillForegnd = THEMEGUARD(THEMEVAL(QuickStyleFillColor))\nFillBkgnd = FillForegnd\n\n"
    h = "Height"
    out += "[Geometry]\nNoLine = TRUE\nNoShow = OR(Sheet.1!User.JFD_GKind<>0,NOT(Sheet.1!User.Bar))\n"
    out += path([("Sheet.1!User.B0", f"{h}*0.25"), ("Sheet.1!User.B1", f"{h}*0.25"), ("Sheet.1!User.B1", f"{h}*0.75"), ("Sheet.1!User.B0", f"{h}*0.75"), ("Sheet.1!User.B0", f"{h}*0.25")]) + "\n"
    out += "[Geometry]\nNoLine = TRUE\nNoShow = OR(Sheet.1!User.JFD_GKind<>2,NOT(Sheet.1!User.Bar))\n"
    t = f"MIN({h}*0.2,(Sheet.1!User.B1-Sheet.1!User.B0)*0.5)"
    out += path([("Sheet.1!User.B0", f"{h}*0.3"), ("Sheet.1!User.B0", f"{h}*0.7"), ("Sheet.1!User.B1", f"{h}*0.7"), ("Sheet.1!User.B1", f"{h}*0.3"),
                 (f"Sheet.1!User.B1-{t}", f"{h}*0.48"), (f"Sheet.1!User.B0+{t}", f"{h}*0.48"), ("Sheet.1!User.B0", f"{h}*0.3")]) + "\n"
    out += "[Geometry]\nNoLine = TRUE\nNoShow = OR(Sheet.1!User.JFD_GKind<>1,NOT(Sheet.1!User.Bar))\n"
    out += path([("Sheet.1!User.XS", f"{h}*0.5-Sheet.1!User.R"), ("Sheet.1!User.XS+Sheet.1!User.R", f"{h}*0.5"), ("Sheet.1!User.XS", f"{h}*0.5+Sheet.1!User.R"),
                 ("Sheet.1!User.XS-Sheet.1!User.R", f"{h}*0.5"), ("Sheet.1!User.XS", f"{h}*0.5-Sheet.1!User.R")]) + "\n"
    # the progress: a darker band inside the bar
    out += "# der Fortschritt: ein dunkleres Band im Balken\n[Part Progress]\n\n[Shape]\n"
    out += "QuickStyleFillColor = IF(Sheet.1!User.JFD_GKind=2,106,100)\n"
    out += "FillForegnd = THEMEGUARD(SHADE(THEMEVAL(QuickStyleFillColor),45))\nFillBkgnd = FillForegnd\n\n"
    out += "[Geometry]\nNoLine = TRUE\nNoShow = OR(Sheet.1!User.JFD_GKind<>0,NOT(Sheet.1!User.Bar),Sheet.1!User.XP<=Sheet.1!User.B0)\n"
    out += path([("Sheet.1!User.B0", f"{h}*0.4"), ("Sheet.1!User.XP", f"{h}*0.4"), ("Sheet.1!User.XP", f"{h}*0.6"), ("Sheet.1!User.B0", f"{h}*0.6"), ("Sheet.1!User.B0", f"{h}*0.4")]) + "\n"
    out += "[Geometry]\nNoLine = TRUE\nNoShow = OR(Sheet.1!User.JFD_GKind<>2,NOT(Sheet.1!User.Bar),Sheet.1!User.XP<=Sheet.1!User.B0)\n"
    out += path([("Sheet.1!User.B0", f"{h}*0.56"), ("Sheet.1!User.XP", f"{h}*0.56"), ("Sheet.1!User.XP", f"{h}*0.66"), ("Sheet.1!User.B0", f"{h}*0.66"), ("Sheet.1!User.B0", f"{h}*0.56")]) + "\n"
    # the label right of the bar: the resources
    out += "# rechts neben dem Balken: die Ressourcen\n[Part Label]\n" + fld_text() + "style: Text Only\n\n[Shape]\n"
    out += text_box_shape("Sheet.1!User.B1+Sheet.1!User.U*22.5", "Sheet.1!Height*0.5", "Sheet.1!User.U*40", "Sheet.1!Height",
                          hide="OR(NOT(Sheet.1!User.Bar),Sheet.1!User.JFD_GKind=1,LEN(Sheet.1!Prop.Resources)=0)")
    out += "\n[Field]\nRow  Value = Sheet.1!Prop.Resources; Type = 0; Format = \"@\"\n\n"
    out += "[Character]\nRow  Size = 7 pt\n\n[Paragraph]\nRow  HorzAlign = 0\n\n"
    # at a milestone its date: a date field (see gantt_tick)
    out += "# beim Meilenstein sein Datum (ein Datumsfeld, siehe Skalenfeld)\n[Part Date]\n" + fld_text() + "style: Text Only\n\n[Shape]\n"
    out += text_box_shape("Sheet.1!User.XS+Sheet.1!User.R+Sheet.1!User.U*22.5", "Sheet.1!Height*0.5", "Sheet.1!User.U*40", "Sheet.1!Height",
                          hide="OR(NOT(Sheet.1!User.Bar),Sheet.1!User.JFD_GKind<>1)")
    out += "\n[Field]\nRow  Value = DATETIME(Sheet.1!User.JFD_GSn); Unit = date; Type = 5; Format = Sheet.1!User.JFD_GDateMask\n\n"
    out += "[Character]\nRow  Size = 7 pt\n\n[Paragraph]\nRow  HorzAlign = 0\n"
    return out


def gantt_link():
    names = T("Verknüpfung", "Link", "Vínculo", "Collegamento", "Lien")
    prompts = T("Eine Abhängigkeit zwischen zwei Vorgängen (Ende–Anfang): vom Ende eines Balkens zum Anfang eines anderen. Der nachfolgende Vorgang beginnt frühestens am Arbeitstag nach dem Ende des vorigen.",
                "A dependency between two tasks (finish to start): from the end of one bar to the start of another. The following task starts on the working day after the previous one ends at the earliest.",
                "Una dependencia entre dos tareas (fin a inicio): del final de una barra al inicio de otra. La tarea siguiente empieza como pronto el día laborable después de que termine la anterior.",
                "Una dipendenza tra due attività (fine-inizio): dalla fine di una barra all'inizio di un'altra. L'attività successiva inizia al più presto il giorno lavorativo dopo la fine della precedente.",
                "Une dépendance entre deux tâches (fin à début) : de la fin d'une barre au début d'une autre. La tâche suivante commence au plus tôt le jour ouvré après la fin de la précédente.")
    keys = T("Verknüpfung, Abhängigkeit, Vorgänger, Nachfolger, Pfeil, Gantt", "link, dependency, predecessor, successor, arrow, Gantt",
             "vínculo, dependencia, predecesora, sucesora, flecha, Gantt", "collegamento, dipendenza, predecessore, successore, freccia, Gantt",
             "lien, dépendance, prédécesseur, successeur, flèche, Gantt")
    out = head("Gantt link", names, prompts, keys, "Verknüpfung (SH-263, JD40): ein 1D-Shape mit aufrechtem Kasten; der Weg (rechts, runter, rechts; "
               "zu knapp: ein S) ist eine Formel, kein Verlegen.")
    out += "style: Connector\n\n[Shape]\n"
    out += length("BeginX", 2.5) + length("BeginY", 9.5) + length("EndX", 17.5) + length("EndY", 2.5)
    out += "Width = GUARD(EndX-BeginX)\nHeight = GUARD(EndY-BeginY)\nAngle = GUARD(0 deg)\n"
    out += "PinX = GUARD((BeginX+EndX)/2)\nPinY = GUARD((BeginY+EndY)/2)\nLocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\n"
    out += "QuickStyleType = 3\nHideText = TRUE\n\n"
    out += "[User]\n" + len_row("G", 2)
    out += "S:  Value = Width<User.G*2\nJFD_GLink:  Value = 1\n\n"
    out += "[Geometry]\nNoFill = TRUE\n"
    out += path([("0", "0"), ("User.G", "0"), ("User.G", "IF(User.S,Height*0.5,Height)"), ("IF(User.S,Width-User.G,User.G)", "IF(User.S,Height*0.5,Height)"),
                 ("IF(User.S,Width-User.G,User.G)", "Height"), ("Width", "Height")])
    return out


def simple_bar(nu, names, prompts, keys, kind):
    """the loose bars (for free drawing; the app turns them into rows when dropped onto a chart)"""
    out = head(nu, names, prompts, keys, f"{names['de']} (SH-263, JD40): ein loser Balken; auf ein Gantt-Diagramm gelegt, macht die App daraus eine Zeile.")
    out += "\n[Shape]\n"
    if kind == 1:
        out += length("Width", 5) + length("Height", 5)
    else:
        out += length("Width", 30) + length("Height", 4)
    color = {0: 100, 1: 102, 2: 106}[kind]
    out += f"QuickStyleType = 3\nQuickStyleFillMatrix = 100\nQuickStyleFillColor = {color}\nQuickStyleFontMatrix = 100\n"
    out += "FillForegnd = THEMEGUARD(THEMEVAL(QuickStyleFillColor))\nFillBkgnd = FillForegnd\nLinePattern = 0\n"
    out += f"TxtPinX = Width+User.U*1\nTxtPinY = Height*0.5\nTxtWidth = User.U*30\nTxtHeight = User.U*5\nTxtLocPinX = 0\nTxtLocPinY = TxtHeight*0.5\n"
    out += "VerticalAlign = 1\nLeftMargin = 0 mm\nRightMargin = 0 mm\nTopMargin = 0 mm\nBottomMargin = 0 mm\n\n"
    out += "[User]\n" + len_row("U", 1) + f"JFD_GBar:  Value = {kind}\n\n"
    out += "[Character]\nRow  Size = 8 pt; Color = THEMEGUARD(THEMEVAL(\"Dark\"))\n\n[Paragraph]\nRow  HorzAlign = 0\n\n"
    out += "[Connection]\nRow  X = 0; Y = Height*0.5; DirX = 1; DirY = 0\nRow  X = Width; Y = Height*0.5; DirX = -1; DirY = 0\n\n"
    out += "[Geometry]\n"
    if kind == 1:
        out += path([("Width*0.5", "0"), ("Width", "Height*0.5"), ("Width*0.5", "Height"), ("0", "Height*0.5"), ("Width*0.5", "0")])
    elif kind == 2:
        t = "MIN(Height*0.6,Width*0.5)"
        out += path([("0", "0"), ("0", "Height"), ("Width", "Height"), ("Width", "0"), (f"Width-{t}", "Height*0.45"), (f"{t}", "Height*0.45"), ("0", "0")])
    else:
        out += path([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height"), ("0", "0")])
    return out


def gantt_today():
    names = T("Heute-Linie", "Today line", "Línea de hoy", "Linea di oggi", "Ligne d'aujourd'hui")
    prompts = T("Eine senkrechte Linie am heutigen Tag. Auf ein Gantt-Diagramm gelegt, steht sie über die ganze Höhe am heutigen Datum und wandert jeden Tag weiter.",
                "A vertical line at today's date. Dropped onto a Gantt chart it spans its height at today's date and moves on every day.",
                "Una línea vertical en la fecha de hoy. Colocada en un diagrama de Gantt ocupa toda su altura en la fecha de hoy y avanza cada día.",
                "Una linea verticale alla data di oggi. Rilasciata su un diagramma di Gantt ne occupa l'altezza alla data di oggi e avanza ogni giorno.",
                "Une ligne verticale à la date du jour. Déposée sur un diagramme de Gantt, elle en couvre la hauteur à la date du jour et avance chaque jour.")
    keys = T("heute, Stichtag, Linie, Gantt, Datum", "today, current date, line, Gantt, date", "hoy, fecha actual, línea, Gantt, fecha",
             "oggi, data corrente, linea, Gantt, data", "aujourd'hui, date du jour, ligne, Gantt, date")
    out = head("Gantt today", names, prompts, keys, "Heute-Linie (SH-263, JD40): gestrichelt in Variantenfarbe 4 (Ziegel); gantt::attach_today setzt sie über die Zeilen.")
    out += texts(T("Heute", "Today", "Hoy", "Oggi", "Aujourd'hui"))
    out += "line_style: Connector\nfill_style: Normal\ntext_style: Normal\n\n[Shape]\n"
    out += length("Width", 2) + length("Height", 40)
    out += "QuickStyleType = 3\nQuickStyleLineMatrix = 100\nQuickStyleLineColor = 103\nQuickStyleFontMatrix = 100\n"
    out += "LineColor = THEMEGUARD(THEMEVAL(QuickStyleLineColor))\nLineWeight = 1 pt\nLinePattern = 2\nBeginArrow = 0\nEndArrow = 0\n"
    out += "TxtPinX = Width*0.5\nTxtPinY = Height\nTxtWidth = User.U*14\nTxtHeight = User.U*4\nTxtLocPinX = TxtWidth*0.5\nTxtLocPinY = 0\n"
    out += "VerticalAlign = 2\nLeftMargin = 0 mm\nRightMargin = 0 mm\nTopMargin = 0 mm\nBottomMargin = 0 mm\n\n"
    out += "[User]\n" + len_row("U", 1) + "JFD_GToday:  Value = 1\nJFD_GOff:  Value = FALSE\n\n"
    out += "[Character]\nRow  Style = 1; Size = 7 pt; Color = THEMEGUARD(THEMEVAL(QuickStyleLineColor))\n\n[Paragraph]\nRow  HorzAlign = 1\n\n"
    out += "[Geometry]\nNoFill = TRUE\nNoShow = User.JFD_GOff\n" + path([("Width*0.5", "0"), ("Width*0.5", "Height")])
    return out


def gantt_title():
    names = T("Titel", "Title", "Título", "Titolo", "Titre")
    prompts = T("Der Titel des Terminplans, fett.", "The schedule's title, bold.", "El título del plan, en negrita.", "Il titolo del piano, in grassetto.", "Le titre du planning, en gras.")
    keys = T("Titel, Überschrift, Projekt, Gantt", "title, heading, project, Gantt", "título, encabezado, proyecto, Gantt", "titolo, intestazione, progetto, Gantt",
             "titre, en-tête, projet, Gantt")
    out = head("Gantt title", names, prompts, keys, "Titel (SH-263, JD40): ein Textfeld in 14 pt fett.")
    out += texts(T("Projektplan", "Project plan", "Plan del proyecto", "Piano di progetto", "Plan de projet"))
    out += "style: Text Only\n\n[Shape]\n" + length("Width", 100) + length("Height", 10)
    out += "VerticalAlign = 1\nLeftMargin = 0 mm\nRightMargin = 0 mm\nTopMargin = 0 mm\nBottomMargin = 0 mm\n\n"
    out += "[Character]\nRow  Style = 1; Size = 14 pt\n\n[Paragraph]\nRow  HorzAlign = 0\n"
    return out


def gantt_column():
    names = T("Spalte", "Column", "Columna", "Colonna", "Colonne")
    prompts = T("Eine weitere Spalte der Vorgangstabelle (Fortschritt oder Ressourcen). Auf ein Gantt-Diagramm gelegt, blendet sie die gewählte Spalte ein.",
                "Another column of the task table (complete or resources). Dropped onto a Gantt chart it shows the chosen column.",
                "Otra columna de la tabla de tareas (progreso o recursos). Colocada en un diagrama de Gantt muestra la columna elegida.",
                "Un'altra colonna della tabella delle attività (avanzamento o risorse). Rilasciata su un diagramma di Gantt mostra la colonna scelta.",
                "Une autre colonne du tableau des tâches (avancement ou ressources). Déposée sur un diagramme de Gantt, elle affiche la colonne choisie.")
    keys = T("Spalte, Tabelle, Fortschritt, Ressourcen, Gantt", "column, table, complete, resources, Gantt", "columna, tabla, progreso, recursos, Gantt",
             "colonna, tabella, avanzamento, risorse, Gantt", "colonne, tableau, avancement, ressources, Gantt")
    out = head("Gantt column", names, prompts, keys, "Spalte (SH-263, JD40): der Kopf einer Tabellenspalte; auf einem Gantt-Diagramm blendet die App die gewählte Spalte ein.")
    out += "text.de: {fld 0}\ntext.en: {fld 0}\ntext.es: {fld 0}\ntext.it: {fld 0}\ntext.fr: {fld 0}\n"
    out += "line_style: Connector\nfill_style: Normal\ntext_style: Normal\n\n[Shape]\n" + length("Width", 20) + length("Height", 6)
    out += "QuickStyleType = 3\nQuickStyleLineMatrix = 1\nBeginArrow = 0\nEndArrow = 0\n"
    out += 'FillForegnd = THEMEGUARD(TINT(THEMEVAL("VariantColor1"),125))\nFillBkgnd = FillForegnd\n'
    out += "VerticalAlign = 1\nLeftMargin = 1 mm\nRightMargin = 1 mm\nTopMargin = 0 mm\nBottomMargin = 0 mm\n\n"
    out += "[User]\nJFD_GColumn:  Value = MAX(0,LOOKUP(Prop.Column,Prop.Column.Format))+6\n\n"
    cols = {l: ";".join(t[l] for _, t, _ in G_COLS[5:]) for l in LANGS}
    out += "[Property]\nColumn:  Type = 1\n" + cells5("Label", T("Spalte", "Column", "Columna", "Colonna", "Colonne"))
    out += cells5("Prompt", T("Welche Spalte eingeblendet wird", "Which column is shown", "Qué columna se muestra", "Quale colonna viene mostrata", "Quelle colonne est affichée"))
    out += cells5("Format", cols) + "        Value = INDEX(0,Prop.Column.Format)\n\n"
    out += "[Field]\nRow  Value = Prop.Column; Type = 0; Format = \"@\"\n\n"
    out += "[Character]\nRow  Style = 1; Size = 8 pt\n\n[Paragraph]\nRow  HorzAlign = 1\n\n"
    out += "[Geometry]\n" + path([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height"), ("0", "0")])
    return out


def gantt_legend():
    names = T("Gantt-Legende", "Gantt legend", "Leyenda de Gantt", "Legenda Gantt", "Légende Gantt")
    prompts = T("Erklärt die Balken: Vorgang, Fortschritt, Sammelvorgang, Meilenstein.", "Explains the bars: task, progress, summary task, milestone.",
                "Explica las barras: tarea, progreso, tarea de resumen, hito.", "Spiega le barre: attività, avanzamento, riepilogo, milestone.",
                "Explique les barres : tâche, avancement, tâche récapitulative, jalon.")
    keys = T("Legende, Erklärung, Balken, Gantt", "legend, key, bars, Gantt", "leyenda, explicación, barras, Gantt", "legenda, spiegazione, barre, Gantt",
             "légende, explication, barres, Gantt")
    out = head("Gantt legend", names, prompts, keys, "Legende (SH-263, JD40): vier Muster mit Text, eine Gruppe.")
    out += "line_style: Connector\nfill_style: Normal\ntext_style: Normal\n\n[Shape]\n" + length("Width", 50) + length("Height", 26)
    out += "QuickStyleType = 3\nQuickStyleLineMatrix = 1\nBeginArrow = 0\nEndArrow = 0\nHideText = TRUE\n\n"
    out += "[User]\n" + len_row("U", 1) + "\n"
    out += "[Geometry]\nNoFill = TRUE\n" + path([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height"), ("0", "0")]) + "\n"
    items = [
        ("Task", 100, None, T("Vorgang", "Task", "Tarea", "Attività", "Tâche")),
        ("Progress", 100, 45, T("Fortschritt", "Progress", "Progreso", "Avanzamento", "Avancement")),
        ("Summary", 106, None, T("Sammelvorgang", "Summary task", "Tarea de resumen", "Riepilogo", "Tâche récapitulative")),
        ("Milestone", 102, None, T("Meilenstein", "Milestone", "Hito", "Milestone", "Jalon")),
    ]
    for i, (key, color, shade, label) in enumerate(items):
        y = f"Sheet.1!Height-Sheet.1!User.U*{4 + 6 * i}"
        fill = f"THEMEGUARD(SHADE(THEMEVAL(QuickStyleFillColor),{shade}))" if shade else "THEMEGUARD(THEMEVAL(QuickStyleFillColor))"
        out += f"[Part {key}]\n\n[Shape]\nPinX = GUARD(Sheet.1!User.U*10)\nPinY = GUARD({y})\nWidth = GUARD(Sheet.1!User.U*14)\nHeight = GUARD(Sheet.1!User.U*4)\n"
        out += f"LocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\nAngle = GUARD(0 deg)\nQuickStyleFillColor = {color}\nFillForegnd = {fill}\nFillBkgnd = FillForegnd\n\n[Geometry]\nNoLine = TRUE\n"
        if key == "Milestone":
            out += path([("Width*0.5", "0"), ("Width*0.5+Height*0.5", "Height*0.5"), ("Width*0.5", "Height"), ("Width*0.5-Height*0.5", "Height*0.5"), ("Width*0.5", "0")]) + "\n"
        elif key == "Summary":
            out += path([("0", "Height*0.15"), ("0", "Height*0.85"), ("Width", "Height*0.85"), ("Width", "Height*0.15"), ("Width-Height*0.4", "Height*0.5"), ("Height*0.4", "Height*0.5"), ("0", "Height*0.15")]) + "\n"
        elif key == "Progress":
            out += path([("0", "Height*0.25"), ("Width*0.6", "Height*0.25"), ("Width*0.6", "Height*0.75"), ("0", "Height*0.75"), ("0", "Height*0.25")]) + "\n"
        else:
            out += path([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height"), ("0", "0")]) + "\n"
        out += f"[Part {key}Text]\n" + texts(label) + "style: Text Only\n\n[Shape]\n"
        out += text_box_shape("Sheet.1!User.U*34", y, "Sheet.1!User.U*28", "Sheet.1!User.U*5")
        out += "\n[Character]\nRow  Size = 8 pt\n\n[Paragraph]\nRow  HorzAlign = 0\n\n"
    # the task sample under the progress sample: a light bar
    return out


def gantt_stencil(folder):
    masters = []

    def write(file, text):
        with open(os.path.join(folder, file + ".master"), "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
        masters.append(file)

    write("gantt_chart", gantt_chart())
    for kind in (0, 1, 2):
        nu, file, _ = G_KIND_NAMES[kind]
        write(file, gantt_row(kind))
    write("gantt_link", gantt_link())
    write("gantt_column", gantt_column())
    write("task_bar", simple_bar("Task bar", T("Vorgangsbalken", "Task bar", "Barra de tarea", "Barra di attività", "Barre de tâche"),
                                 T("Ein Balken für einen Vorgang. Auf ein Gantt-Diagramm gelegt, wird er dort ein Vorgang an diesem Datum.",
                                   "A bar for a task. Dropped onto a Gantt chart it becomes a task at that date.",
                                   "Una barra para una tarea. Colocada en un diagrama de Gantt se convierte en una tarea en esa fecha.",
                                   "Una barra per un'attività. Rilasciata su un diagramma di Gantt diventa un'attività a quella data.",
                                   "Une barre pour une tâche. Déposée sur un diagramme de Gantt, elle y devient une tâche à cette date."),
                                 T("Balken, Vorgang, Gantt, Zeitraum", "bar, task, Gantt, period", "barra, tarea, Gantt, periodo", "barra, attività, Gantt, periodo", "barre, tâche, Gantt, période"), 0))
    write("milestone_symbol", simple_bar("Milestone symbol", T("Meilensteinsymbol", "Milestone symbol", "Símbolo de hito", "Simbolo di milestone", "Symbole de jalon"),
                                         T("Eine Raute für einen Termin. Auf ein Gantt-Diagramm gelegt, wird sie dort ein Meilenstein an diesem Datum.",
                                           "A diamond for a date. Dropped onto a Gantt chart it becomes a milestone at that date.",
                                           "Un rombo para una fecha. Colocado en un diagrama de Gantt se convierte en un hito en esa fecha.",
                                           "Un rombo per una data. Rilasciato su un diagramma di Gantt diventa una milestone a quella data.",
                                           "Un losange pour une date. Déposé sur un diagramme de Gantt, il y devient un jalon à cette date."),
                                         T("Meilenstein, Raute, Termin, Gantt", "milestone, diamond, date, Gantt", "hito, rombo, fecha, Gantt", "milestone, rombo, data, Gantt", "jalon, losange, date, Gantt"), 1))
    write("summary_bar", simple_bar("Summary bar", T("Sammelbalken", "Summary bar", "Barra de resumen", "Barra di riepilogo", "Barre récapitulative"),
                                    T("Ein Balken mit Enden nach unten, für eine Phase. Auf ein Gantt-Diagramm gelegt, wird er dort ein Sammelvorgang.",
                                      "A bar with ends pointing down, for a phase. Dropped onto a Gantt chart it becomes a summary task there.",
                                      "Una barra con los extremos hacia abajo, para una fase. Colocada en un diagrama de Gantt se convierte en una tarea de resumen.",
                                      "Una barra con le estremità verso il basso, per una fase. Rilasciata su un diagramma di Gantt diventa un'attività di riepilogo.",
                                      "Une barre aux bouts tournés vers le bas, pour une phase. Déposée sur un diagramme de Gantt, elle y devient une tâche récapitulative."),
                                    T("Sammelbalken, Phase, Gantt, Zusammenfassung", "summary bar, phase, Gantt, summary", "barra de resumen, fase, Gantt, resumen",
                                      "barra di riepilogo, fase, Gantt, sommario", "barre récapitulative, phase, Gantt, synthèse"), 2))
    write("gantt_today", gantt_today())
    write("gantt_title", gantt_title())
    write("gantt_legend", gantt_legend())
    for file in ("callout_side_box_90", "callout_side_line"):
        shutil.copyfile(os.path.join(HERE, "callouts", file + ".master"), os.path.join(folder, file + ".master"))
        masters.append(file)
    write("gantt_tick", gantt_tick())
    st = GEN
    st += "# Gantt-Diagramm-Shapes (SH-263, JD40): Rahmen, Vorgang, Meilenstein, Sammelvorgang, Verknüpfung, Spalte, lose Balken,\n"
    st += "# Heute-Linie, Titel, Legende, zwei Beschriftungen (Kopien aus callouts); das Skalenfeld ist verborgen.  Schnell-Shapes: die ersten fünf.\n"
    st += "stencil: Gantt Chart Shapes\nfile: gantt\n"
    st += tr(T("Gantt-Diagramm-Shapes", "Gantt Chart Shapes", "Formas de diagrama de Gantt", "Forme per diagrammi di Gantt", "Formes de diagramme de Gantt"), "name")
    st += "category: schedule\nmasters: " + ", ".join(masters) + "\nquick: 5\n"
    with open(os.path.join(folder, "stencil.txt"), "w", encoding="utf-8", newline="\n") as f:
        f.write(st)
    return len(masters)


# ================================================================ Calendar (SH-264)

C_MONTHS = T("Januar;Februar;März;April;Mai;Juni;Juli;August;September;Oktober;November;Dezember",
             "January;February;March;April;May;June;July;August;September;October;November;December",
             "enero;febrero;marzo;abril;mayo;junio;julio;agosto;septiembre;octubre;noviembre;diciembre",
             "gennaio;febbraio;marzo;aprile;maggio;giugno;luglio;agosto;settembre;ottobre;novembre;dicembre",
             "janvier;février;mars;avril;mai;juin;juillet;août;septembre;octobre;novembre;décembre")
C_DAYS = T("Mo;Di;Mi;Do;Fr;Sa;So", "Mon;Tue;Wed;Thu;Fri;Sat;Sun", "lu;ma;mi;ju;vi;sá;do", "lu;ma;me;gi;ve;sa;do", "lu;ma;me;je;ve;sa;di")
C_DAYS1 = T("M;D;M;D;F;S;S", "M;T;W;T;F;S;S", "L;M;X;J;V;S;D", "L;M;M;G;V;S;D", "L;M;M;J;V;S;D")
C_TIME = T("H:mm", "h:mm tt", "H:mm", "H:mm", "H:mm")
C_DATE = T("d.M.", "M/d", "d/M", "d/M", "d/M")
C_LONG = T("dddd, d. MMMM yyyy", "dddd, MMMM d, yyyy", "dddd, d 'de' MMMM 'de' yyyy", "dddd d MMMM yyyy", "dddd d MMMM yyyy")
C_WEEK = T("KW", "Week", "Semana", "Settimana", "Semaine")

# the holidays the master holds (Germany, nationwide); the app writes those of its region
# (diagram_core::calendar::holidays): ("fixed", month, day) or ("easter", offset days)
C_HOLIDAYS_DE = [
    ("Neujahr", ("fixed", 1, 1)),
    ("Karfreitag", ("easter", -2)),
    ("Ostermontag", ("easter", 1)),
    ("Tag der Arbeit", ("fixed", 5, 1)),
    ("Christi Himmelfahrt", ("easter", 39)),
    ("Pfingstmontag", ("easter", 50)),
    ("Tag der Deutschen Einheit", ("fixed", 10, 3)),
    ("1. Weihnachtstag", ("fixed", 12, 25)),
    ("2. Weihnachtstag", ("fixed", 12, 26)),
]


def holiday_formula(rule):
    if rule[0] == "fixed":
        return f"DATE(User.JFD_CY,{rule[1]},{rule[2]})/DATETIME(1)"
    return f"User.JFD_CEaster{rule[1]:+d}"


def easter_rows():
    """Easter Sunday of User.JFD_CY (the Gregorian computus, Meeus/Jones/Butcher), a plain number"""
    out = "# Ostersonntag des Jahres (gregorianisch, nach Meeus/Jones/Butcher)\n"
    out += "JFD_EA:  Value = MODULUS(User.JFD_CY,19)\nJFD_EB:  Value = INT(User.JFD_CY/100)\nJFD_EC:  Value = MODULUS(User.JFD_CY,100)\n"
    out += "JFD_EH:  Value = MODULUS(19*User.JFD_EA+User.JFD_EB-INT(User.JFD_EB/4)-INT((User.JFD_EB-INT((User.JFD_EB+8)/25)+1)/3)+15,30)\n"
    out += "JFD_EL:  Value = MODULUS(32+2*MODULUS(User.JFD_EB,4)+2*INT(User.JFD_EC/4)-User.JFD_EH-MODULUS(User.JFD_EC,4),7)\n"
    out += "JFD_EM:  Value = INT((User.JFD_EA+11*User.JFD_EH+22*User.JFD_EL)/451)\n"
    out += "JFD_CEaster:  Value = DATE(User.JFD_CY,INT((User.JFD_EH+User.JFD_EL-7*User.JFD_EM+114)/31),MODULUS(User.JFD_EH+User.JFD_EL-7*User.JFD_EM+114,31)+1)/DATETIME(1)\n"
    return out


def holiday_rows():
    out = "# die Feiertage der Region (die App schreibt die ihres Gebietsschemas), ihre Namen\n"
    for i, (_, rule) in enumerate(C_HOLIDAYS_DE):
        out += f"JFD_CH{i + 1}:  Value = {holiday_formula(rule)}\n"
    out += "JFD_CHCount:  Value = %d\n" % len(C_HOLIDAYS_DE)
    out += 'JFD_CHN:  Value = "' + ";".join(n for n, _ in C_HOLIDAYS_DE) + '"\n'
    return out


def holiday_of(d):
    """the number (1..) of the holiday on day `d`, 0 on none"""
    return "+".join(f"({d}=Sheet.1!User.JFD_CH{i + 1})*{i + 1}" for i in range(len(C_HOLIDAYS_DE)))


C_SHEETS = {
    # key: NameU, file, names, sizes (mm): width, title, head, rows or hours, cell height, timed, grid left
    "month": ("Month", "month", T("Monat", "Month", "Mes", "Mese", "Mois")),
    "mini": ("Mini month", "mini_month", T("Miniaturansicht des Monats", "Mini month", "Mes en miniatura", "Mese in miniatura", "Mois miniature")),
    "weeks": ("Multiple weeks", "multiple_weeks", T("Mehrere Wochen", "Multiple weeks", "Varias semanas", "Più settimane", "Plusieurs semaines")),
    "week": ("Week", "week", T("Woche", "Week", "Semana", "Settimana", "Semaine")),
    "day": ("Day", "day", T("Tag", "Day", "Día", "Giorno", "Jour")),
    "year": ("Year", "year", T("Jahr", "Year", "Año", "Anno", "Année")),
}

C_SHEET_PROMPTS = {
    "month": T("Ein Monatsblatt: sechs Wochen mit Wochenenden und Feiertagen der Region. Monat und Jahr stehen in den Shape-Daten; Termine, die man darauf ablegt, setzen sich auf ihren Tag.",
               "A month sheet: six weeks with the weekends and the region's holidays. Month and year are in the shape data; appointments dropped onto it go to their day.",
               "Una hoja de mes: seis semanas con fines de semana y festivos de la región. Mes y año están en los datos de forma; las citas que se colocan encima van a su día.",
               "Un foglio mensile: sei settimane con fine settimana e festività della regione. Mese e anno sono nei dati della forma; gli appuntamenti rilasciati sopra vanno al loro giorno.",
               "Une feuille de mois : six semaines avec les week-ends et les jours fériés de la région. Le mois et l'année sont dans les données de forme ; les rendez-vous déposés dessus vont à leur jour."),
    "mini": T("Ein kleiner Monatskalender: nur die Tage, Wochenenden und Feiertage hervorgehoben.", "A small month calendar: the days only, weekends and holidays marked.",
              "Un calendario mensual pequeño: solo los días, con fines de semana y festivos marcados.", "Un piccolo calendario mensile: solo i giorni, fine settimana e festività evidenziati.",
              "Un petit calendrier mensuel : les jours seulement, week-ends et jours fériés marqués."),
    "weeks": T("Mehrere Wochen untereinander ab einem Datum (Shape-Daten: Datum, Wochen); Termine setzen sich auf ihren Tag.",
               "Several weeks one below the other from a date (shape data: date, weeks); appointments go to their day.",
               "Varias semanas una debajo de otra desde una fecha (datos de forma: fecha, semanas); las citas van a su día.",
               "Più settimane una sotto l'altra da una data (dati della forma: data, settimane); gli appuntamenti vanno al loro giorno.",
               "Plusieurs semaines l'une sous l'autre à partir d'une date (données de forme : date, semaines) ; les rendez-vous vont à leur jour."),
    "week": T("Ein Wochenblatt: sieben Tage nebeneinander mit Stunden; Termine setzen sich nach Tag und Uhrzeit, mehrtägige Ereignisse in den Streifen oben.",
              "A week sheet: seven days side by side with hours; appointments go to their day and time, multi-day events into the strip at the top.",
              "Una hoja semanal: siete días uno al lado del otro con horas; las citas van a su día y hora, los eventos de varios días a la franja superior.",
              "Un foglio settimanale: sette giorni affiancati con le ore; gli appuntamenti vanno al loro giorno e ora, gli eventi di più giorni nella fascia in alto.",
              "Une feuille de semaine : sept jours côte à côte avec les heures ; les rendez-vous vont à leur jour et heure, les événements de plusieurs jours dans la bande du haut."),
    "day": T("Ein Tagesblatt mit Stunden; Termine setzen sich nach ihrer Uhrzeit.", "A day sheet with hours; appointments go to their time.",
             "Una hoja de día con horas; las citas van a su hora.", "Un foglio giornaliero con le ore; gli appuntamenti vanno alla loro ora.",
             "Une feuille de jour avec les heures ; les rendez-vous vont à leur heure."),
    "year": T("Eine Jahresübersicht: zwölf kleine Monate; die App legt sie beim Ablegen hinein (Jahr in den Shape-Daten).",
              "A year at a glance: twelve small months; the app lays them out when it is dropped (year in the shape data).",
              "Un resumen del año: doce meses pequeños; la aplicación los coloca al soltarlo (año en los datos de forma).",
              "Una panoramica dell'anno: dodici piccoli mesi; l'app li dispone al rilascio (anno nei dati della forma).",
              "Une vue de l'année : douze petits mois ; l'application les dispose au dépôt (année dans les données de forme)."),
}

C_KEYS = T("Kalender, Termin, Monat, Woche, Tag, Jahr, Datum, Planung", "calendar, appointment, month, week, day, year, date, planning",
           "calendario, cita, mes, semana, día, año, fecha, planificación", "calendario, appuntamento, mese, settimana, giorno, anno, data, pianificazione",
           "calendrier, rendez-vous, mois, semaine, jour, année, date, planification")


def c_common_user(kind, first, cols, rows, timed, grid_x0, grid_top, cell_w, cell_h, days):
    """the cells every calendar sheet has (appointments and events read them)"""
    out = len_row("U", 1)
    out += f"JFD_CSheet:  Value = {kind}\n"
    out += "JFD_CWS:  Value = 1\nJFD_CWF:  Value = 1\nJFD_CWK:  Value = 5\n"
    out += f"JFD_CFirst:  Value = {first}\n"
    out += f"JFD_CCols:  Value = {cols}\nJFD_CRows:  Value = {rows}\nJFD_CTimed:  Value = {timed}\nJFD_CDays:  Value = {days}\n"
    out += f"JFD_CGridX0:  Value = {grid_x0}\nJFD_CGridTop:  Value = {grid_top}\n"
    out += f"JFD_CCellW:  Value = {cell_w}\nJFD_CCellH:  Value = {cell_h}\n"
    if not timed:
        out += "JFD_CHourFrom:  Value = 8\nJFD_CHourTo:  Value = 18\nJFD_CAllDay:  Value = Height\n"
    out += "JFD_CToday:  Value = INT(NOW()/DATETIME(1))\n"
    out += lang_row("JFD_CDayNames", "Value", C_DAYS)
    out += lang_row("JFD_CTimeMask", "Value", C_TIME)
    return out


def c_month_props():
    out = "[Property]\nMonth:  Type = 1\n" + cells5("Label", T("Monat", "Month", "Mes", "Mese", "Mois"))
    out += cells5("Prompt", T("Der Monat des Blatts", "The sheet's month", "El mes de la hoja", "Il mese del foglio", "Le mois de la feuille"))
    out += cells5("Format", C_MONTHS) + "        Value = INDEX(11,Prop.Month.Format)\n"
    out += "Year:  Type = 2; Format = \"0\"\n" + cells5("Label", T("Jahr", "Year", "Año", "Anno", "Année"))
    out += cells5("Prompt", T("Das Jahr des Blatts", "The sheet's year", "El año de la hoja", "L'anno del foglio", "L'année de la feuille"))
    out += "        Value = 2026\n\n"
    return out


def c_date_props(weeks):
    out = "[Property]\nDate:  Type = 5; Format = \"dd.MM.yyyy\"\n" + cells5("Label", T("Datum", "Date", "Fecha", "Data", "Date"))
    out += cells5("Prompt", T("Ein Tag in der ersten Woche des Blatts" if weeks else "Der Tag des Blatts", "A day in the sheet's first week" if weeks else "The sheet's day",
                              "Un día de la primera semana de la hoja" if weeks else "El día de la hoja", "Un giorno della prima settimana del foglio" if weeks else "Il giorno del foglio",
                              "Un jour de la première semaine de la feuille" if weeks else "Le jour de la feuille"))
    out += f"        Value = DATETIME({D_JAN5 + 336})\n"
    if weeks:
        out += "Weeks:  Type = 2; Format = \"0\"\n" + cells5("Label", T("Wochen", "Weeks", "Semanas", "Settimane", "Semaines"))
        out += cells5("Prompt", T("Wie viele Wochen (1 bis 6)", "How many weeks (1 to 6)", "Cuántas semanas (1 a 6)", "Quante settimane (da 1 a 6)", "Combien de semaines (1 à 6)"))
        out += "        Value = 3\n"
    return out + "\n"


def date_field(value, picture):
    """a field row showing a date in a picture: Visio formats a field itself, FORMAT() with a date picture gives
    #VALUE! in a document whose language Visio leaves unset (4096; measured in Visio 16)"""
    return f"Row  Value = DATETIME({value}); Unit = date; Type = 5; Format = {picture}\n"


def text_field(value):
    return f"Row  Value = {value}; Type = 0; Format = \"@\"\n"


def c_title_part(fields, size, height_cell, text="{fld 0}"):
    """the title of a sheet: `fields` the field rows, `text` the text with their marks"""
    out = "[Part Title]\n" + "".join(f"text.{l}: {text}\n" for l in LANGS) + "style: Text Only\n\n[Shape]\n"
    out += text_box_shape("Sheet.1!Width*0.5", f"Sheet.1!Height-{height_cell}*0.5", "Sheet.1!Width", height_cell, margins=("1 mm", "1 mm", "0 mm", "0 mm"))
    out += "\n[Field]\n" + "".join(fields) + "\n"
    out += f"[Character]\nRow  Style = 1; Size = {size} pt\n\n[Paragraph]\nRow  HorzAlign = 0\n\n"
    return out


def c_day_cells(mini):
    """the 42 day cells of a month-like sheet (month, mini month, multiple weeks)"""
    out = ""
    for i in range(42):
        r, c = divmod(i, 7)
        out += f"[Part Day{i + 1}]\n"
        if mini:
            out += fld_text()
        else:
            out += "".join(f"text.{l}: {{fld 0}}\\n{{cp 1}}{{fld 1}}\n" for l in LANGS)
        out += "style: Text Only\n\n[Shape]\n"
        out += f"PinX = GUARD(Sheet.1!User.JFD_CGridX0+Sheet.1!User.JFD_CCellW*{c + 0.5:g})\n"
        out += f"PinY = GUARD(Sheet.1!User.JFD_CGridTop-Sheet.1!User.JFD_CCellH*{r + 0.5:g})\n"
        out += "Width = GUARD(Sheet.1!User.JFD_CCellW)\nHeight = GUARD(Sheet.1!User.JFD_CCellH)\n"
        out += "LocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\nAngle = GUARD(0 deg)\n"
        out += 'FillForegnd = THEMEGUARD(IF(User.Today,TINT(THEMEVAL("VariantColor1"),110),TINT(THEMEVAL("VariantColor7"),150)))\nFillBkgnd = FillForegnd\nFillPattern = 1\n'
        if mini:
            out += "HideText = OR(NOT(User.In),NOT(User.Shown))\nVerticalAlign = 1\nLeftMargin = 0 mm\nRightMargin = 0 mm\nTopMargin = 0 mm\nBottomMargin = 0 mm\n\n"
        else:
            out += "HideText = NOT(User.Shown)\nVerticalAlign = 0\nLeftMargin = 1 mm\nRightMargin = 1 mm\nTopMargin = 0.7 mm\nBottomMargin = 0 mm\n\n"
        out += "[User]\n"
        out += f"D:  Value = Sheet.1!User.JFD_CFirst+{i}\n"
        out += "In:  Value = OR(Sheet.1!User.JFD_CSheet=3,MONTH(User.D)=Sheet.1!User.JFD_CM)\n"
        out += f"Shown:  Value = {r}<Sheet.1!User.JFD_CRows\n"
        out += "Off:  Value = MODULUS(WEEKDAY(User.D)-Sheet.1!User.JFD_CWF+7,7)>=Sheet.1!User.JFD_CWK\n"
        out += f"Hol:  Value = {holiday_of('User.D')}\n"
        out += "Today:  Value = User.D=Sheet.1!User.JFD_CToday\n\n"
        out += "[Geometry]\nNoLine = TRUE\nNoShow = OR(NOT(User.Shown),NOT(User.In),AND(NOT(User.Today),NOT(User.Off),User.Hol=0))\n"
        out += path([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height"), ("0", "0")]) + "\n"
        day = "DAY(User.D)&\"\"" if mini else "IF(OR(DAY(User.D)=1,AND(Sheet.1!User.JFD_CSheet=3,User.D=Sheet.1!User.JFD_CFirst)),DAY(User.D)&\". \"&LEFT(INDEX(MONTH(User.D)-1,Sheet.1!User.JFD_CMonths),3),DAY(User.D)&\"\")"
        out += "[Field]\n" + f"Row  Value = {day}; Type = 0; Format = \"@\"\n"
        if not mini:
            out += "Row  Value = INDEX(User.Hol-1,Sheet.1!User.JFD_CHN); Type = 0; Format = \"@\"\n"
        out += "\n"
        ink = 'THEMEGUARD(IF(OR(User.Hol>0,User.Off),THEMEVAL("VariantColor4"),THEMEVAL("Dark")))'
        out += f"[Character]\nRow  Style = IF(User.Today,1,0); Size = {'6' if mini else '9'} pt; Color = {ink}; ColorTrans = IF(User.In,0%,60%)\n"
        if not mini:
            out += 'Row  Style = 0; Size = 6 pt; Color = THEMEGUARD(THEMEVAL("VariantColor4"))\n'
        out += f"\n[Paragraph]\nRow  HorzAlign = {'1' if mini else '0'}\n\n"
    return out


def c_weekday_heads(prefix, x0, cell_w, y, h, size, names_cell="JFD_CDayNames"):
    out = ""
    for c in range(7):
        out += f"[Part {prefix}{c + 1}]\n" + fld_text() + "style: Text Only\n\n[Shape]\n"
        out += text_box_shape(f"{x0}+{cell_w}*{c + 0.5:g}", y, cell_w, h)
        out += f"\n[Field]\nRow  Value = INDEX(MODULUS({c}+Sheet.1!User.JFD_CWS-1,7),Sheet.1!User.{names_cell}); Type = 0; Format = \"@\"\n\n"
        out += f"[Character]\nRow  Style = 1; Size = {size} pt\n\n[Paragraph]\nRow  HorzAlign = 1\n\n"
    return out


def c_grid_part(rows_formula, x0, top, cell_w, cell_h, bottom_rows):
    """the rules of a grid: outer frame, lines between the rows and the columns"""
    out = "[Part Grid]\nline_style: Connector\n\n[Shape]\n" + RULE_SHAPE + "\n"
    out += "[Geometry]\nNoFill = TRUE\n" + path([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height"), ("0", "0")]) + "\n"
    out += "[Geometry]\nNoFill = TRUE\n" + path([("0", top), ("Width", top)]) + "\n"
    for r in range(1, bottom_rows):
        out += f"[Geometry]\nNoFill = TRUE\nNoShow = {r}>={rows_formula}\n" + path([(x0, f"{top}-{cell_h}*{r}"), ("Width", f"{top}-{cell_h}*{r}")]) + "\n"
    for c in range(1, 7):
        out += "[Geometry]\nNoFill = TRUE\n" + path([(f"{x0}+{cell_w}*{c}", top), (f"{x0}+{cell_w}*{c}", f"MAX({top}-{cell_h}*{rows_formula},0)")]) + "\n"
    return out


def c_month_like(key):
    nu, _, names = C_SHEETS[key]
    mini = key == "mini"
    weeks = key == "weeks"
    width, title, headh = (49, 7, 5) if mini else (175, 12, 6)
    height = {"mini": 45, "month": 138, "weeks": 78}[key]
    out = head(nu, names, C_SHEET_PROMPTS[key], C_KEYS, f"{names['de']} (SH-264, JD40): eine Gruppe aus Kopf, Wochentagen und 42 Tagen; Daten, Wochenende, "
               "Feiertage und heute per Formel.")
    out += "line_style: Connector\nfill_style: Normal\ntext_style: Normal\n\n[Shape]\n"
    out += length("Width", width) + length("Height", height)
    out += "QuickStyleType = 3\nQuickStyleLineMatrix = 1\nBeginArrow = 0\nEndArrow = 0\nHideText = TRUE\n\n"
    if weeks:
        out += c_date_props(True)
    else:
        out += c_month_props()
    out += "[User]\n"
    rows = "MAX(1,MIN(6,INT(Prop.Weeks)))" if weeks else "6"
    if weeks:
        first = "INT(Prop.Date/DATETIME(1))-MODULUS(WEEKDAY(Prop.Date)-User.JFD_CWS+7,7)"
    else:
        first = "User.JFD_CF1-MODULUS(WEEKDAY(User.JFD_CF1)-User.JFD_CWS+7,7)"
    out += c_common_user(3 if weeks else (2 if mini else 1), first, 7, rows, 0, "0 mm", f"Height-User.U*{title + headh}",
                         "Width/7", f"(Height-User.U*{title + headh})/User.JFD_CRows", "7*User.JFD_CRows")
    if weeks:
        out += "JFD_CY:  Value = YEAR(User.JFD_CFirst)\nJFD_CM:  Value = MONTH(User.JFD_CFirst)\n"
    else:
        out += "JFD_CY:  Value = Prop.Year\nJFD_CM:  Value = MAX(1,LOOKUP(Prop.Month,Prop.Month.Format)+1)\n"
        out += "JFD_CF1:  Value = DATE(User.JFD_CY,User.JFD_CM,1)/DATETIME(1)\n"
    out += lang_row("JFD_CMonths", "Value", C_MONTHS)
    out += easter_rows() + holiday_rows() + "\n"
    if weeks:
        head_fields = ([date_field("Sheet.1!User.JFD_CFirst", "Sheet.1!User.JFD_CDateMask"),
                  date_field("Sheet.1!User.JFD_CFirst+Sheet.1!User.JFD_CDays-1", "Sheet.1!User.JFD_CDateMask"),
                  text_field("YEAR(Sheet.1!User.JFD_CFirst+Sheet.1!User.JFD_CDays-1)&\"\"")], "{fld 0} – {fld 1} {fld 2}")
        out = out.replace("JFD_CToday:  Value", lang_row("JFD_CDateMask", "Value", C_DATE) + "JFD_CToday:  Value", 1)
    else:
        head_fields = ([text_field("Sheet.1!Prop.Month&\" \"&Sheet.1!Prop.Year")], "{fld 0}")
    # the title band
    out += "[Part Band]\n\n[Shape]\n" + 'FillForegnd = THEMEGUARD(TINT(THEMEVAL("VariantColor1"),125))\nFillBkgnd = FillForegnd\n\n'
    out += "[Geometry]\nNoLine = TRUE\n" + path([("0", f"Height-Sheet.1!User.U*{title}"), ("Width", f"Height-Sheet.1!User.U*{title}"), ("Width", "Height"), ("0", "Height"), ("0", f"Height-Sheet.1!User.U*{title}")]) + "\n"
    out += c_title_part(head_fields[0], 8 if mini else 14, f"Sheet.1!User.U*{title}", head_fields[1])
    out += c_weekday_heads("Head", "0", "Sheet.1!User.JFD_CCellW", f"Sheet.1!Height-Sheet.1!User.U*{title + headh * 0.5:g}", f"Sheet.1!User.U*{headh}",
                           6 if mini else 8)
    out += c_day_cells(mini)
    out += c_grid_part("Sheet.1!User.JFD_CRows", "0", "Sheet.1!User.JFD_CGridTop", "Sheet.1!User.JFD_CCellW", "Sheet.1!User.JFD_CCellH", 6) if not mini else ""
    if mini:
        out += "[Part Grid]\nline_style: Connector\n\n[Shape]\n" + RULE_SHAPE + "\n"
        out += "[Geometry]\nNoFill = TRUE\n" + path([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height"), ("0", "0")]) + "\n"
    return out


def c_timed(key):
    """the week and the day sheet: day columns with hours"""
    nu, _, names = C_SHEETS[key]
    week = key == "week"
    cols = 7 if week else 1
    width = 12 + (7 * 24 if week else 80)
    title, headh, allday, hours, hour_h = 12, 10, 6, 10, 10
    height = title + headh + allday + hours * hour_h
    out = head(nu, names, C_SHEET_PROMPTS[key], C_KEYS, f"{names['de']} (SH-264, JD40): Tagesspalten mit Stunden von 8 bis 18 Uhr; Termine setzen sich nach Uhrzeit.")
    out += "line_style: Connector\nfill_style: Normal\ntext_style: Normal\n\n[Shape]\n"
    out += length("Width", width) + length("Height", height)
    out += "QuickStyleType = 3\nQuickStyleLineMatrix = 1\nBeginArrow = 0\nEndArrow = 0\nHideText = TRUE\n\n"
    out += c_date_props(False)
    out += "[User]\n"
    first = "INT(Prop.Date/DATETIME(1))-MODULUS(WEEKDAY(Prop.Date)-User.JFD_CWS+7,7)" if week else "INT(Prop.Date/DATETIME(1))"
    out += c_common_user(4 if week else 5, first, cols, 1, 1, "User.U*12", f"Height-User.U*{title + headh + allday}",
                         f"(Width-User.U*12)/{cols}", f"(Height-User.U*{title + headh + allday})/(User.JFD_CHourTo-User.JFD_CHourFrom)", cols)
    out += "JFD_CHourFrom:  Value = 8\nJFD_CHourTo:  Value = 18\n"
    out += f"JFD_CAllDay:  Value = Height-User.U*{title + headh}\n"
    out += "JFD_CY:  Value = YEAR(User.JFD_CFirst)\nJFD_CM:  Value = MONTH(User.JFD_CFirst)\n"
    out += lang_row("JFD_CMonths", "Value", C_MONTHS)
    out += lang_row("JFD_CDateMask", "Value", C_DATE)
    out += lang_row("JFD_CLongMask", "Value", C_LONG)
    out += lang_row("JFD_CWeek", "Value", C_WEEK)
    out += easter_rows() + holiday_rows() + "\n"
    out += "[Part Band]\n\n[Shape]\n" + 'FillForegnd = THEMEGUARD(TINT(THEMEVAL("VariantColor1"),125))\nFillBkgnd = FillForegnd\n\n'
    out += "[Geometry]\nNoLine = TRUE\n" + path([("0", f"Height-Sheet.1!User.U*{title}"), ("Width", f"Height-Sheet.1!User.U*{title}"), ("Width", "Height"), ("0", "Height"), ("0", f"Height-Sheet.1!User.U*{title}")]) + "\n"
    if week:
        iso = "INT((DAYOFYEAR(Sheet.1!User.JFD_CFirst+3-MODULUS(WEEKDAY(Sheet.1!User.JFD_CFirst)-1,7))-1)/7)+1"
        head_fields = ([text_field(f"Sheet.1!User.JFD_CWeek&\" \"&({iso})"),
                        date_field("Sheet.1!User.JFD_CFirst", "Sheet.1!User.JFD_CDateMask"),
                        date_field("Sheet.1!User.JFD_CFirst+6", "Sheet.1!User.JFD_CDateMask"),
                        text_field("YEAR(Sheet.1!User.JFD_CFirst+6)&\"\"")], "{fld 0}: {fld 1} – {fld 2} {fld 3}")
    else:
        head_fields = ([date_field("Sheet.1!User.JFD_CFirst", "Sheet.1!User.JFD_CLongMask")], "{fld 0}")
    out += c_title_part(head_fields[0], 14 if week else 12, f"Sheet.1!User.U*{title}", head_fields[1])
    # the day heads: weekday and date; weekend and holiday tinted
    for c in range(cols):
        out += f"[Part Head{c + 1}]\n"
        out += "".join(f"text.{l}: {{fld 0}} {{fld 1}}\\n{{cp 1}}{{fld 2}}\n" for l in LANGS)
        out += "style: Text Only\n\n[Shape]\n"
        out += text_box_shape(f"Sheet.1!User.JFD_CGridX0+Sheet.1!User.JFD_CCellW*{c + 0.5:g}", f"Sheet.1!Height-Sheet.1!User.U*{title + headh * 0.5:g}",
                              "Sheet.1!User.JFD_CCellW", f"Sheet.1!User.U*{headh}")
        out += 'FillForegnd = THEMEGUARD(IF(User.Today,TINT(THEMEVAL("VariantColor1"),110),TINT(THEMEVAL("VariantColor7"),150)))\nFillBkgnd = FillForegnd\nFillPattern = 1\n\n'
        out += f"[User]\nD:  Value = Sheet.1!User.JFD_CFirst+{c}\n"
        out += "Off:  Value = MODULUS(WEEKDAY(User.D)-Sheet.1!User.JFD_CWF+7,7)>=Sheet.1!User.JFD_CWK\n"
        out += f"Hol:  Value = {holiday_of('User.D')}\nToday:  Value = User.D=Sheet.1!User.JFD_CToday\n\n"
        out += "[Geometry]\nNoLine = TRUE\nNoShow = AND(NOT(User.Today),NOT(User.Off),User.Hol=0)\n"
        out += path([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height"), ("0", "0")]) + "\n"
        out += "[Field]\n" + text_field("INDEX(MODULUS(WEEKDAY(User.D)-1,7),Sheet.1!User.JFD_CDayNames)")
        out += date_field("User.D", "Sheet.1!User.JFD_CDateMask") + text_field("INDEX(User.Hol-1,Sheet.1!User.JFD_CHN)") + "\n"
        ink = 'THEMEGUARD(IF(OR(User.Hol>0,User.Off),THEMEVAL("VariantColor4"),THEMEVAL("Dark")))'
        out += f"[Character]\nRow  Style = 1; Size = 8 pt; Color = {ink}\nRow  Style = 0; Size = 6 pt; Color = THEMEGUARD(THEMEVAL(\"VariantColor4\"))\n\n[Paragraph]\nRow  HorzAlign = 1\n\n"
    # the hours
    for h in range(hours):
        out += f"[Part Hour{h + 1}]\n" + fld_text() + "style: Text Only\n\n[Shape]\n"
        out += text_box_shape("Sheet.1!User.U*6", f"Sheet.1!User.JFD_CGridTop-Sheet.1!User.JFD_CCellH*{h}-Sheet.1!User.U*2", "Sheet.1!User.U*11", "Sheet.1!User.U*4",
                              hide=f"Sheet.1!User.JFD_CHourFrom+{h}>=Sheet.1!User.JFD_CHourTo", align_v=0)
        out += "\n[Field]\n" + date_field(f"(Sheet.1!User.JFD_CHourFrom+{h})/24", "Sheet.1!User.JFD_CTimeMask") + "\n"
        out += "[Character]\nRow  Size = 7 pt\n\n[Paragraph]\nRow  HorzAlign = 1\n\n"
    # the rules
    out += "[Part Grid]\nline_style: Connector\n\n[Shape]\n" + RULE_SHAPE + "\n"
    out += "[Geometry]\nNoFill = TRUE\n" + path([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height"), ("0", "0")]) + "\n"
    for y in (f"Height-Sheet.1!User.U*{title}", "Sheet.1!User.JFD_CAllDay", "Sheet.1!User.JFD_CGridTop"):
        out += "[Geometry]\nNoFill = TRUE\n" + path([("0", y), ("Width", y)]) + "\n"
    for h in range(1, hours):
        y = f"Sheet.1!User.JFD_CGridTop-Sheet.1!User.JFD_CCellH*{h}"
        out += f"[Geometry]\nNoFill = TRUE\nNoShow = Sheet.1!User.JFD_CHourFrom+{h}>=Sheet.1!User.JFD_CHourTo\n" + path([("Sheet.1!User.JFD_CGridX0", y), ("Width", y)]) + "\n"
    for c in range(cols):
        x = f"Sheet.1!User.JFD_CGridX0+Sheet.1!User.JFD_CCellW*{c}"
        out += "[Geometry]\nNoFill = TRUE\n" + path([(x, f"Height-Sheet.1!User.U*{title}"), (x, "0")]) + "\n"
    return out


def c_year():
    nu, _, names = C_SHEETS["year"]
    out = head(nu, names, C_SHEET_PROMPTS["year"], C_KEYS, "Jahr (SH-264, JD40): Titel und Rahmen; die zwölf Monate (Master „Mini month“) legt die App hinein (calendar::layout_year).")
    out += "line_style: Connector\nfill_style: Normal\ntext_style: Normal\n\n[Shape]\n"
    out += length("Width", 4 * 49 + 3 * 4) + length("Height", 3 * 45 + 2 * 4 + 14)
    out += "QuickStyleType = 3\nQuickStyleLineMatrix = 1\nBeginArrow = 0\nEndArrow = 0\nHideText = TRUE\n\n"
    out += "[Property]\nYear:  Type = 2; Format = \"0\"\n" + cells5("Label", T("Jahr", "Year", "Año", "Anno", "Année"))
    out += cells5("Prompt", T("Das Jahr der Übersicht", "The year shown", "El año mostrado", "L'anno mostrato", "L'année affichée")) + "        Value = 2026\n\n"
    out += "[User]\n" + len_row("U", 1) + "JFD_CSheet:  Value = 6\nJFD_CWS:  Value = 1\nJFD_CWF:  Value = 1\nJFD_CWK:  Value = 5\n"
    out += 'JFD_CMonthMaster:  Value = USE("Mini month")\n\n'
    out += c_title_part([text_field("Sheet.1!Prop.Year&\"\"")], 16, "Sheet.1!User.U*12")
    return out


def c_appointment():
    names = T("Termin", "Appointment", "Cita", "Appuntamento", "Rendez-vous")
    prompts = T("Ein Termin mit Uhrzeit und Betreff. Auf ein Kalenderblatt gelegt, setzt er sich auf seinen Tag (im Wochen- und Tagesblatt auf seine Uhrzeit) und folgt, wenn sich Monat oder Woche des Blatts ändern.",
                "An appointment with a time and a subject. Dropped onto a calendar sheet it goes to its day (on a week or day sheet to its time) and follows when the sheet's month or week changes.",
                "Una cita con hora y asunto. Colocada en una hoja de calendario va a su día (en una hoja semanal o diaria a su hora) y sigue cuando cambia el mes o la semana de la hoja.",
                "Un appuntamento con ora e oggetto. Rilasciato su un foglio di calendario va al suo giorno (su un foglio settimanale o giornaliero alla sua ora) e segue quando cambia il mese o la settimana del foglio.",
                "Un rendez-vous avec une heure et un objet. Déposé sur une feuille de calendrier, il va à son jour (sur une feuille de semaine ou de jour à son heure) et suit quand le mois ou la semaine de la feuille change.")
    keys = T("Termin, Besprechung, Uhrzeit, Kalender, Eintrag, Ereignis", "appointment, meeting, time, calendar, entry, event",
             "cita, reunión, hora, calendario, entrada, evento", "appuntamento, riunione, ora, calendario, voce, evento",
             "rendez-vous, réunion, heure, calendrier, entrée, événement")
    out = head("Appointment", names, prompts, keys, "Termin (SH-264, JD40): ein Block mit Uhrzeit und Betreff; calendar::attach schreibt Lage und Größe aus seinem Datum.")
    out += "".join(f"text.{l}: {{fld 0}} {{cp 1}}{{fld 1}}\n" for l in LANGS)
    out += "\n[Shape]\n" + length("Width", 22) + length("Height", 4.5)
    out += "QuickStyleType = 3\nQuickStyleFillMatrix = 100\nQuickStyleLineMatrix = 100\nQuickStyleFontMatrix = 100\nQuickStyleFillColor = 100\nQuickStyleLineColor = 100\n"
    out += 'FillForegnd = THEMEGUARD(TINT(THEMEVAL(QuickStyleFillColor),85))\nFillBkgnd = FillForegnd\nLineColor = THEMEGUARD(THEMEVAL(QuickStyleLineColor))\nLineWeight = 0.5 pt\n'
    out += "HideText = NOT(User.JFD_CShown)\n"
    out += "VerticalAlign = 0\nLeftMargin = 0.7 mm\nRightMargin = 0.5 mm\nTopMargin = 0.3 mm\nBottomMargin = 0 mm\n\n"
    out += "[User]\n" + len_row("U", 1)
    out += "JFD_CEntry:  Value = 1\nJFD_CSlot:  Value = 0\nJFD_CShown:  Value = TRUE\n" + "JFD_CHG:  Value = MAX(User.U*4.5,TEXTHEIGHT(TheText,Width))\n" + len_row("JFD_COff", 0)
    out += lang_row("JFD_CTimeMask", "Value", C_TIME) + "\n"
    out += "[Property]\nSubject:  Type = 0\n" + cells5("Label", T("Betreff", "Subject", "Asunto", "Oggetto", "Objet"))
    out += cells5("Prompt", T("Worum es geht", "What it is about", "De qué se trata", "Di che cosa si tratta", "De quoi il s'agit"))
    out += cells5("Value", T("Besprechung", "Meeting", "Reunión", "Riunione", "Réunion"))
    out += "Start:  Type = 5; Format = \"dd.MM.yyyy HH:mm\"\n" + cells5("Label", T("Beginn", "Start", "Inicio", "Inizio", "Début"))
    out += cells5("Prompt", T("Tag und Uhrzeit des Beginns", "Day and time of the start", "Día y hora del inicio", "Giorno e ora dell'inizio", "Jour et heure du début"))
    out += f"        Value = DATETIME({D_JAN5}+10/24)\n"
    out += "End:  Type = 5; Format = \"dd.MM.yyyy HH:mm\"\n" + cells5("Label", T("Ende", "End", "Fin", "Fine", "Fin"))
    out += cells5("Prompt", T("Tag und Uhrzeit des Endes", "Day and time of the end", "Día y hora del fin", "Giorno e ora della fine", "Jour et heure de la fin"))
    out += f"        Value = DATETIME({D_JAN5}+11/24)\n"
    out += "Location:  Type = 0\n" + cells5("Label", T("Ort", "Location", "Lugar", "Luogo", "Lieu"))
    out += cells5("Prompt", T("Wo der Termin stattfindet", "Where it takes place", "Dónde tiene lugar", "Dove si svolge", "Où il a lieu"))
    out += '        Value = ""\n\n'
    out += "[Field]\n" + date_field("Prop.Start", "User.JFD_CTimeMask") + text_field("Prop.Subject") + "\n"
    out += "[Character]\nRow  Style = 1; Size = 7 pt\nRow  Style = 0; Size = 7 pt\n\n[Paragraph]\nRow  HorzAlign = 0\n\n"
    out += "[Geometry]\nNoShow = NOT(User.JFD_CShown)\n" + path([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height"), ("0", "0")])
    return out


def c_event():
    names = T("Mehrtägiges Ereignis", "Multi-day event", "Evento de varios días", "Evento di più giorni", "Événement sur plusieurs jours")
    prompts = T("Ein Balken über mehrere Tage (Urlaub, Messe, Reise). Auf ein Kalenderblatt gelegt, reicht er von seinem ersten bis zum letzten Tag, auch über Wochengrenzen.",
                "A bar over several days (holiday, fair, trip). Dropped onto a calendar sheet it reaches from its first to its last day, across weeks too.",
                "Una barra de varios días (vacaciones, feria, viaje). Colocada en una hoja de calendario va de su primer a su último día, también entre semanas.",
                "Una barra su più giorni (ferie, fiera, viaggio). Rilasciata su un foglio di calendario va dal suo primo all'ultimo giorno, anche oltre la settimana.",
                "Une barre sur plusieurs jours (congés, salon, voyage). Déposée sur une feuille de calendrier, elle va de son premier à son dernier jour, même d'une semaine à l'autre.")
    keys = T("Ereignis, mehrtägig, Urlaub, Messe, Reise, Kalender", "event, multi-day, holiday, fair, trip, calendar", "evento, varios días, vacaciones, feria, viaje, calendario",
             "evento, più giorni, ferie, fiera, viaggio, calendario", "événement, plusieurs jours, congés, salon, voyage, calendrier")
    out = head("Multi-day event", names, prompts, keys, "Mehrtägiges Ereignis (SH-264, JD40): sechs Abschnitte, je Woche einer; calendar::attach "
               "legt das Shape über das Raster des Blatts, die Abschnitte folgen den Daten per Formel.")
    out += fld_text() + "\n[Shape]\n" + length("Width", 60) + length("Height", 5)
    out += "QuickStyleType = 3\nQuickStyleFillMatrix = 100\nQuickStyleFontMatrix = 100\nQuickStyleFillColor = 101\n"
    out += "FillForegnd = THEMEGUARD(THEMEVAL(QuickStyleFillColor))\nFillBkgnd = FillForegnd\nLinePattern = 0\n"
    out += "TxtPinX = (User.X0+User.X1)*0.5\nTxtPinY = User.Y-User.H*0.5\nTxtWidth = MAX(User.X1-User.X0,User.U*2)\nTxtHeight = User.H\nTxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\n"
    out += "HideText = User.X1<=User.X0\nVerticalAlign = 1\nLeftMargin = 0.7 mm\nRightMargin = 0.7 mm\nTopMargin = 0 mm\nBottomMargin = 0 mm\n\n"
    out += "[User]\n" + len_row("U", 1)
    out += "JFD_CEntry:  Value = 2\nJFD_CSlot:  Value = 0\n"
    out += "# das Raster, auf dem es liegt (calendar::attach schreibt die Bezüge auf das Blatt), lose: eine Zeile\n"
    out += "JFD_CFirst:  Value = INT(Prop.Start/DATETIME(1))\nJFD_CCols:  Value = 7\nJFD_CRows:  Value = 1\nJFD_CTimed:  Value = 0\n"
    out += "JFD_CGridX0:  Value = 0 mm\n    Value.us = 0 in\nJFD_CGridTop:  Value = Height\nJFD_CCellW:  Value = Width/7\nJFD_CCellH:  Value = Height\nJFD_CAllDay:  Value = Height\n"
    out += "JFD_SI:  Value = INT(Prop.Start/DATETIME(1))-User.JFD_CFirst\nJFD_EI:  Value = INT(Prop.End/DATETIME(1))-User.JFD_CFirst\n"
    out += len_row("H", 4)
    out += "# der erste sichtbare Abschnitt (für den Text)\n"
    out += "R0:  Value = MIN(MAX(INT(MAX(User.JFD_SI,0)/User.JFD_CCols),0),User.JFD_CRows-1)\n"
    out += "X0:  Value = User.JFD_CGridX0+(MAX(User.JFD_SI,User.R0*User.JFD_CCols)-User.R0*User.JFD_CCols)*User.JFD_CCellW+User.U*0.5\n"
    out += "X1:  Value = User.JFD_CGridX0+(MIN(User.JFD_EI,User.R0*User.JFD_CCols+User.JFD_CCols-1)-User.R0*User.JFD_CCols+1)*User.JFD_CCellW-User.U*0.5\n"
    out += "Y:  Value = IF(User.JFD_CTimed,User.JFD_CAllDay-User.U*0.5,User.JFD_CGridTop-User.R0*User.JFD_CCellH-User.U*5)-User.JFD_CSlot*(User.H+User.U*0.5)\n\n"
    out += "[Property]\nSubject:  Type = 0\n" + cells5("Label", T("Betreff", "Subject", "Asunto", "Oggetto", "Objet"))
    out += cells5("Prompt", T("Worum es geht", "What it is about", "De qué se trata", "Di che cosa si tratta", "De quoi il s'agit"))
    out += cells5("Value", T("Messe", "Trade fair", "Feria", "Fiera", "Salon"))
    out += "Start:  Type = 5; Format = \"dd.MM.yyyy\"\n" + cells5("Label", T("Erster Tag", "First day", "Primer día", "Primo giorno", "Premier jour"))
    out += cells5("Prompt", T("Der erste Tag", "The first day", "El primer día", "Il primo giorno", "Le premier jour")) + f"        Value = DATETIME({D_JAN5})\n"
    out += "End:  Type = 5; Format = \"dd.MM.yyyy\"\n" + cells5("Label", T("Letzter Tag", "Last day", "Último día", "Ultimo giorno", "Dernier jour"))
    out += cells5("Prompt", T("Der letzte Tag", "The last day", "El último día", "L'ultimo giorno", "Le dernier jour")) + f"        Value = DATETIME({D_JAN5 + 6})\n\n"
    out += "[Field]\nRow  Value = Prop.Subject; Type = 0; Format = \"@\"\n\n"
    out += "[Character]\nRow  Style = 1; Size = 7 pt; Color = THEMEGUARD(THEMEVAL(\"Light\"))\n\n[Paragraph]\nRow  HorzAlign = 0\n\n"
    for r in range(6):
        s = f"MAX(User.JFD_SI,{r}*User.JFD_CCols)"
        e = f"MIN(User.JFD_EI,{r}*User.JFD_CCols+User.JFD_CCols-1)"
        x0 = f"User.JFD_CGridX0+({s}-{r}*User.JFD_CCols)*User.JFD_CCellW+User.U*0.5"
        x1 = f"User.JFD_CGridX0+({e}-{r}*User.JFD_CCols+1)*User.JFD_CCellW-User.U*0.5"
        y = f"IF(User.JFD_CTimed,User.JFD_CAllDay-User.U*0.5,User.JFD_CGridTop-User.JFD_CCellH*{r}-User.U*5)-User.JFD_CSlot*(User.H+User.U*0.5)"
        out += f"[Geometry]\nNoShow = OR({r}>=User.JFD_CRows,{e}<{s})\n"
        out += path([(x0, f"{y}-User.H"), (x1, f"{y}-User.H"), (x1, y), (x0, y), (x0, f"{y}-User.H")]) + "\n"
    return out


# the symbols: own drawings (calendar/*.svg), placed on a day by the app
C_ICONS = [
    # file, NameU, names
    ("clock", "Clock", T("Uhr", "Clock", "Reloj", "Orologio", "Horloge")),
    ("reminder", "Reminder", T("Erinnerung", "Reminder", "Recordatorio", "Promemoria", "Rappel")),
    ("note", "Note", T("Hinweis", "Note", "Nota", "Nota", "Note")),
    ("important", "Important", T("Wichtig", "Important", "Importante", "Importante", "Important")),
    ("attention", "Attention", T("Achtung", "Attention", "Atención", "Attenzione", "Attention")),
    ("meeting", "Meeting", T("Besprechung", "Meeting", "Reunión", "Riunione", "Réunion")),
    ("pin", "Pin", T("Nadel", "Pin", "Chincheta", "Puntina", "Punaise")),
    ("idea", "Idea", T("Idee", "Idea", "Idea", "Idea", "Idée")),
    ("travel_air", "Travel by air", T("Reise – Flug", "Travel by air", "Viaje en avión", "Viaggio in aereo", "Voyage en avion")),
    ("travel_train", "Travel by train", T("Reise – Zug", "Travel by train", "Viaje en tren", "Viaggio in treno", "Voyage en train")),
    ("travel_car", "Travel by car", T("Reise – Auto", "Travel by car", "Viaje en coche", "Viaggio in auto", "Voyage en voiture")),
    ("travel_ship", "Travel by ship", T("Reise – Schiff", "Travel by ship", "Viaje en barco", "Viaggio in nave", "Voyage en bateau")),
    ("special_event", "Special event", T("Besonderes Ereignis", "Special event", "Evento especial", "Evento speciale", "Événement spécial")),
    ("vacation", "Vacation", T("Urlaub", "Vacation", "Vacaciones", "Vacanza", "Vacances")),
    ("party", "Party", T("Feier", "Party", "Fiesta", "Festa", "Fête")),
    ("birthday", "Birthday", T("Geburtstag", "Birthday", "Cumpleaños", "Compleanno", "Anniversaire")),
    ("anniversary", "Anniversary", T("Jahrestag", "Anniversary", "Aniversario", "Ricorrenza", "Commémoration")),
    ("sport", "Sport", T("Sport", "Sport", "Deporte", "Sport", "Sport")),
    ("completion", "Completion", T("Fertigstellung", "Completion", "Finalización", "Completamento", "Achèvement")),
    ("milestone", "Calendar milestone", T("Meilenstein", "Milestone", "Hito", "Milestone", "Jalon")),
    ("start", "Start", T("Start", "Start", "Inicio", "Avvio", "Départ")),
    ("circle_mark", "Circle mark", T("Kreismarkierung", "Circle mark", "Marca circular", "Segno a cerchio", "Marque en cercle")),
    ("square_mark", "Square mark", T("Quadratmarkierung", "Square mark", "Marca cuadrada", "Segno a quadrato", "Marque en carré")),
    ("star_mark", "Star mark", T("Sternmarkierung", "Star mark", "Marca de estrella", "Segno a stella", "Marque en étoile")),
    ("tasks", "Tasks", T("Aufgaben", "Tasks", "Tareas", "Compiti", "Tâches")),
    ("moon_phases", "Moon phases", T("Mondphasen", "Moon phases", "Fases lunares", "Fasi lunari", "Phases de la lune")),
    ("sun", "Sun", T("Sonne", "Sun", "Sol", "Sole", "Soleil")),
    ("partly_cloudy", "Partly cloudy", T("Teilweise bewölkt", "Partly cloudy", "Parcialmente nublado", "Parzialmente nuvoloso", "Partiellement nuageux")),
    ("cloudy", "Cloudy", T("Bewölkt", "Cloudy", "Nublado", "Nuvoloso", "Nuageux")),
    ("rain", "Rain", T("Regen", "Rain", "Lluvia", "Pioggia", "Pluie")),
    ("lightning", "Lightning", T("Blitz", "Lightning", "Rayo", "Fulmine", "Éclair")),
    ("storm", "Storm", T("Sturm", "Storm", "Tormenta", "Tempesta", "Tempête")),
]

C_MARKS = ("circle_mark", "square_mark", "star_mark")


def c_icon(file, nu, names):
    mark = file in C_MARKS
    if mark:
        prompts = T("Hebt ein Datum hervor. Auf einen Tag eines Kalenderblatts gelegt, umrahmt es dessen Zahl.", "Highlights a date. Dropped onto a day of a calendar sheet it rings its number.",
                    "Resalta una fecha. Colocada en un día de una hoja de calendario rodea su número.", "Evidenzia una data. Rilasciato su un giorno di un foglio di calendario ne cerchia il numero.",
                    "Met une date en évidence. Déposée sur un jour d'une feuille de calendrier, elle entoure son numéro.")
    else:
        prompts = T(f"Ein Symbol für einen Eintrag: {names['de']}. Auf einen Tag eines Kalenderblatts gelegt, setzt es sich in dessen Ecke.",
                    f"A symbol for an entry: {names['en'].lower()}. Dropped onto a day of a calendar sheet it goes to its corner.",
                    f"Un símbolo para una entrada: {names['es'].lower()}. Colocado en un día de una hoja de calendario va a su esquina.",
                    f"Un simbolo per una voce: {names['it'].lower()}. Rilasciato su un giorno di un foglio di calendario va nel suo angolo.",
                    f"Un symbole pour une entrée : {names['fr'].lower()}. Déposé sur un jour d'une feuille de calendrier, il va dans son coin.")
    keys = {l: f"{names[l]}, " + C_KEYS[l].split(", ")[0] + ", " + {"de": "Symbol", "en": "symbol", "es": "símbolo", "it": "simbolo", "fr": "symbole"}[l] for l in LANGS}
    out = head(nu, names, prompts, keys, f"{names['de']} (SH-264, JD40): eigene Zeichnung im JFNetworker-Stil ({file}.svg); calendar::attach setzt es auf einen Tag.")
    out += f"svg: {file}.svg\n\n[Shape]\n" + (length("Width", 8) + length("Height", 8) if mark else length("Width", 7) + length("Height", 7))
    out += "\n[User]\n" + len_row("U", 1) + ("JFD_CEntry:  Value = 4\n" if mark else "JFD_CEntry:  Value = 3\n") + "JFD_CSlot:  Value = 0\nJFD_CShown:  Value = TRUE\n\n"
    out += "[Property]\nStart:  Type = 5; Format = \"dd.MM.yyyy\"\n" + cells5("Label", T("Datum", "Date", "Fecha", "Data", "Date"))
    out += cells5("Prompt", T("Der Tag, auf dem das Symbol sitzt", "The day the symbol sits on", "El día en que está el símbolo", "Il giorno su cui si trova il simbolo", "Le jour où se trouve le symbole"))
    out += f"        Value = DATETIME({D_JAN5})\n"
    return out


def calendar_stencil(folder):
    masters = []

    def write(file, text):
        with open(os.path.join(folder, file + ".master"), "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
        masters.append(file)

    for key in ("month", "weeks"):
        write(C_SHEETS[key][1], c_month_like(key))
    write("week", c_timed("week"))
    write("day", c_timed("day"))
    write("mini_month", c_month_like("mini"))
    write("year", c_year())
    write("appointment", c_appointment())
    write("multi_day_event", c_event())
    for file, nu, names in C_ICONS:
        if os.path.exists(os.path.join(folder, file + ".svg")):
            write(file, c_icon(file, nu, names))
    st = GEN
    st += "# Kalender-Shapes (SH-264, JD40): Monat, mehrere Wochen, Woche, Tag, kleiner Monat, Jahr, Termin, mehrtägiges Ereignis und\n"
    st += "# Symbole für Einträge (eigene Zeichnungen, calendar/*.svg).  Schnell-Shapes: Monat, Woche, Termin, mehrtägiges Ereignis.\n"
    st += "stencil: Calendar Shapes\nfile: calendar\n"
    st += tr(T("Kalender-Shapes", "Calendar Shapes", "Formas de calendario", "Forme per calendari", "Formes de calendrier"), "name")
    order = ["month", "week", "appointment", "multi_day_event"] + [m for m in masters if m not in ("month", "week", "appointment", "multi_day_event")]
    st += "category: schedule\nmasters: " + ", ".join(order) + "\nquick: 4\n"
    with open(os.path.join(folder, "stencil.txt"), "w", encoding="utf-8", newline="\n") as f:
        f.write(st)
    return len(masters)


# ================================================================ PERT (SH-265)

# the short names of the fields (Netzplantechnik, DIN 69900 in German), by language
P_ABBR = {
    "ES": T("FAZ", "ES", "IC", "IP", "DTO"),
    "D": T("D", "DUR", "D", "D", "D"),
    "EF": T("FEZ", "EF", "FC", "FP", "FTO"),
    "LS": T("SAZ", "LS", "IL", "IT", "DTA"),
    "TF": T("GP", "TF", "HT", "MT", "MT"),
    "LF": T("SEZ", "LF", "FL", "FT", "FTA"),
    "FF": T("FP", "FF", "HL", "ML", "ML"),
    "Nr": T("Nr.", "No.", "N.º", "N.", "N°"),
}
P_LONG = {
    "ES": T("Frühester Anfang", "Early start", "Inicio más cercano", "Inizio al più presto", "Début au plus tôt"),
    "D": T("Dauer", "Duration", "Duración", "Durata", "Durée"),
    "EF": T("Frühestes Ende", "Early finish", "Fin más cercano", "Fine al più presto", "Fin au plus tôt"),
    "LS": T("Spätester Anfang", "Late start", "Inicio más lejano", "Inizio al più tardi", "Début au plus tard"),
    "TF": T("Gesamtpuffer", "Total float", "Holgura total", "Margine totale", "Marge totale"),
    "LF": T("Spätestes Ende", "Late finish", "Fin más lejano", "Fine al più tardi", "Fin au plus tard"),
    "FF": T("Freier Puffer", "Free float", "Holgura libre", "Margine libero", "Marge libre"),
    "Nr": T("Nummer", "Number", "Número", "Numero", "Numéro"),
}
P_PROPS = ["Nr", "Duration", "ES", "EF", "LS", "LF", "TF", "FF"]

# the cells of a node, by layout: (prop, column 0..2 or None for the whole row's text, row from the top)
P_LAYOUTS = {
    1: {"rows": 3, "cells": [("ES", 0, 0), ("Duration", 1, 0), ("EF", 2, 0), ("Nr", None, 1), ("LS", 0, 2), ("TF", 1, 2), ("LF", 2, 2)]},
    2: {"rows": 4, "cells": [("Nr", None, 0), ("Duration", 0, 1), ("TF", 1, 1), ("FF", 2, 1), ("ES", 0, 2), ("EF", 2, 2), ("LS", 0, 3), ("LF", 2, 3)]},
}


def p_node(layout, legend):
    rows = P_LAYOUTS[layout]["rows"]
    w, rh = 54, 9 if layout == 1 else 8
    h = rows * rh
    nu = (f"PERT {layout}" if not legend else f"PERT legend {layout}")
    names = T(f"PERT {layout}", f"PERT {layout}", f"PERT {layout}", f"PERT {layout}", f"PERT {layout}") if not legend else \
        T(f"PERT-Legende {layout}", f"PERT legend {layout}", f"Leyenda PERT {layout}", f"Legenda PERT {layout}", f"Légende PERT {layout}")
    if legend:
        prompts = T(f"Erklärt die Felder der Knoten PERT {layout}.", f"Explains the fields of the PERT {layout} nodes.", f"Explica los campos de los nodos PERT {layout}.",
                    f"Spiega i campi dei nodi PERT {layout}.", f"Explique les champs des nœuds PERT {layout}.")
        keys = T("Legende, PERT, Netzplan, Erklärung", "legend, PERT, network, key", "leyenda, PERT, red, explicación", "legenda, PERT, reticolo, spiegazione", "légende, PERT, réseau, explication")
    else:
        prompts = T("Ein Vorgangsknoten des Netzplans: Dauer, früheste und späteste Lage, Puffer. Mit Verbindern verknüpft, rechnet die App Vor- und Rückwärtsrechnung; der kritische Weg ist rot.",
                    "A task node of the network: duration, early and late dates, float. Linked with connectors, the app computes the forward and backward pass; the critical path is red.",
                    "Un nodo de tarea de la red: duración, fechas más cercanas y más lejanas, holgura. Unidos con conectores, la aplicación calcula hacia delante y hacia atrás; la ruta crítica es roja.",
                    "Un nodo attività del reticolo: durata, date al più presto e al più tardi, margine. Collegati con connettori, l'app calcola in avanti e all'indietro; il percorso critico è rosso.",
                    "Un nœud de tâche du réseau : durée, dates au plus tôt et au plus tard, marge. Reliés par des connecteurs, l'application calcule en avant et en arrière ; le chemin critique est rouge.")
        keys = T("PERT, Netzplan, Vorgangsknoten, kritischer Weg, Puffer, CPM", "PERT, network, activity node, critical path, float, CPM",
                 "PERT, red, nodo, ruta crítica, holgura, CPM", "PERT, reticolo, nodo, percorso critico, margine, CPM", "PERT, réseau, nœud, chemin critique, marge, CPM")
    out = head(nu, names, prompts, keys, f"{names['de']} (SH-265, JD40): Vorgangsknoten nach der Netzplantechnik; pert::relink schreibt die Formeln der Vor- und Rückwärtsrechnung.")
    out += texts(T("Vorgang", "Task", "Tarea", "Attività", "Tâche"))
    out += "\n[Shape]\n" + length("Width", w) + length("Height", h)
    out += "QuickStyleLineColor = IF(User.JFD_PCrit,103,100)\nQuickStyleFillColor = IF(User.JFD_PCrit,103,100)\n"
    out += "LineWeight = IF(User.JFD_PCrit,2 pt,1 pt)\n"
    row_of_name = [r for p, c, r in P_LAYOUTS[layout]["cells"] if c is None][0]
    name_top = f"Height-User.U*{rh * row_of_name}"
    out += f"TxtPinX = Width*0.5+User.U*5\nTxtPinY = {name_top}-User.U*{rh * 0.5:g}\nTxtWidth = Width-User.U*10\nTxtHeight = User.U*{rh}\nTxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\n"
    out += "VerticalAlign = 1\nLeftMargin = 1 mm\nRightMargin = 1 mm\nTopMargin = 0 mm\nBottomMargin = 0 mm\n\n"
    out += "[User]\n" + len_row("U", 1)
    out += f"JFD_PNode:  Value = {0 if legend else 1}\nJFD_PCrit:  Value = {'FALSE' if legend else 'Prop.TF<=0'}\n\n"
    if not legend:
        out += "[Property]\n"
        out += "Nr:  Type = 0\n" + cells5("Label", P_LONG["Nr"]) + cells5("Prompt", T("Die Nummer des Vorgangs", "The task's number", "El número de la tarea", "Il numero dell'attività", "Le numéro de la tâche"))
        out += '        Value = "1"\n'
        out += "Duration:  Type = 2; Format = \"0\"\n" + cells5("Label", P_LONG["D"]) + cells5("Prompt", T("Die Dauer in Zeiteinheiten (Tagen)", "The duration in time units (days)", "La duración en unidades de tiempo (días)", "La durata in unità di tempo (giorni)", "La durée en unités de temps (jours)"))
        out += "        Value = 5\n"
        formulas = {"ES": "0", "EF": "GUARD(Prop.ES+Prop.Duration)", "LS": "GUARD(Prop.LF-Prop.Duration)", "LF": "GUARD(Prop.EF)", "TF": "GUARD(Prop.LS-Prop.ES)", "FF": "GUARD(0)"}
        for p in ("ES", "EF", "LS", "LF", "TF", "FF"):
            out += f"{p}:  Type = 2; Format = \"0\"\n" + cells5("Label", P_LONG[p])
            out += cells5("Prompt", T("Von der App berechnet", "Computed by the app", "Calculado por la aplicación", "Calcolato dall'app", "Calculé par l'application"))
            out += f"        Value = {formulas[p]}\n"
        out += "\n"
        # the middles of the sides (bottom, right, top, left): the links glue there
        out += "[Connection]\nRow  X = Width*0.5; Y = 0; DirX = 0; DirY = 1\nRow  X = Width; Y = Height*0.5; DirX = -1; DirY = 0\n"
        out += "Row  X = Width*0.5; Y = Height; DirX = 0; DirY = -1\nRow  X = 0; Y = Height*0.5; DirX = 1; DirY = 0\n\n"
    # the rules: rows and the columns of three-cell rows (the group draws its geometry over its
    # parts: lines only here, the fill is the first part)
    out += "[Geometry]\nNoFill = TRUE\n" + path([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height"), ("0", "0")]) + "\n"
    for r in range(1, rows):
        out += "[Geometry]\nNoFill = TRUE\n" + path([("0", f"Height-User.U*{rh * r}"), ("Width", f"Height-User.U*{rh * r}")]) + "\n"
    three = sorted({r for p, c, r in P_LAYOUTS[layout]["cells"] if c is not None})
    for r in three:
        top, bot = f"Height-User.U*{rh * r}", f"Height-User.U*{rh * (r + 1)}"
        cols_here = {c for p, c, rr in P_LAYOUTS[layout]["cells"] if rr == r}
        for x in ((1, 2) if 1 in cols_here else (1.5,)):
            out += "[Geometry]\nNoFill = TRUE\n" + path([(f"Width*{x / 3:.6g}", top), (f"Width*{x / 3:.6g}", bot)]) + "\n"
    # the number left in the name row
    out += "[Geometry]\nNoFill = TRUE\n" + path([("User.U*10", f"Height-User.U*{rh * row_of_name}"), ("User.U*10", f"Height-User.U*{rh * (row_of_name + 1)}")]) + "\n"
    out += "[Part Box]\nfill_style: Normal\nline_style: Normal\n\n[Shape]\n"
    out += "QuickStyleFillColor = IF(Sheet.1!User.JFD_PCrit,103,100)\n\n"
    out += "[Geometry]\nNoLine = TRUE\n" + path([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height"), ("0", "0")]) + "\n"
    # the fields
    for prop, col, row in P_LAYOUTS[layout]["cells"]:
        key = {"Duration": "D"}.get(prop, prop)
        if col is None:
            x, wcell = "Sheet.1!User.U*5", "Sheet.1!User.U*10"
        else:
            span = 3 if any(c == 1 for p, c, r in P_LAYOUTS[layout]["cells"] if r == row) else 2
            x = f"Sheet.1!Width*{(col if span == 3 else col / 2) / 3 + (1 / 6 if span == 3 else 1 / 4):.6g}" if False else None
            if span == 3:
                x = f"Sheet.1!Width*{(2 * col + 1) / 6:.6g}"
                wcell = "Sheet.1!Width/3"
            else:
                x = f"Sheet.1!Width*{0.25 if col == 0 else 0.75}"
                wcell = "Sheet.1!Width/2"
        y = f"Sheet.1!Height-Sheet.1!User.U*{rh * row + rh * 0.5:g}"
        out += f"[Part F{prop}]\n"
        if legend:
            out += "".join(f"text.{l}: {P_ABBR[key][l]}\n" for l in LANGS)
        else:
            out += fld_text()
        out += "style: Text Only\n\n[Shape]\n" + text_box_shape(x, y, wcell, f"Sheet.1!User.U*{rh}")
        if not legend:
            fmt = "Type = 0; Format = \"@\"" if prop == "Nr" else "Type = 2; Format = \"0\""
            out += f"\n[Field]\nRow  Value = Sheet.1!Prop.{prop}; {fmt}\n"
        size = 7 if legend else 8
        out += f"\n[Character]\nRow  Style = {'1' if prop in ('ES', 'EF') and not legend else '0'}; Size = {size} pt\n\n[Paragraph]\nRow  HorzAlign = 1\n\n"
    if legend:
        # the explanation beside the node
        expl = {l: "\\n".join(f"{P_ABBR[k][l]}: {P_LONG[k][l]}" for k in ("ES", "D", "EF", "LS", "TF", "LF") + (("FF",) if layout == 2 else ())) for l in LANGS}
        out += "[Part Key]\n" + "".join(f"text.{l}: {expl[l]}\n" for l in LANGS) + "style: Text Only\n\n[Shape]\n"
        out += text_box_shape("Sheet.1!Width+Sheet.1!User.U*22", "Sheet.1!Height*0.5", "Sheet.1!User.U*40", "Sheet.1!Height", align_v=1)
        out += "\n[Character]\nRow  Size = 7 pt\n\n[Paragraph]\nRow  HorzAlign = 0\n"
    return out


def p_event(kind):
    """the start and the end node: a node without duration"""
    nu = "PERT start" if kind == 2 else "PERT end"
    names = T("Start", "Start", "Inicio", "Inizio", "Début") if kind == 2 else T("Ende", "End", "Fin", "Fine", "Fin")
    prompts = T("Der Anfang des Netzplans (Dauer 0).", "The network's start (duration 0).", "El inicio de la red (duración 0).", "L'inizio del reticolo (durata 0).", "Le début du réseau (durée 0).") if kind == 2 else \
        T("Das Ende des Netzplans (Dauer 0); zeigt die Projektdauer.", "The network's end (duration 0); shows the project's duration.", "El final de la red (duración 0); muestra la duración del proyecto.",
          "La fine del reticolo (durata 0); mostra la durata del progetto.", "La fin du réseau (durée 0) ; montre la durée du projet.")
    keys = T("Start, Ende, Ereignis, PERT, Netzplan", "start, end, event, PERT, network", "inicio, fin, evento, PERT, red", "inizio, fine, evento, PERT, reticolo",
             "début, fin, événement, PERT, réseau")
    out = head(nu, names, prompts, keys, f"{names['de']} (SH-265, JD40): ein Ereignisknoten ohne Dauer; zeigt seinen Zeitpunkt (FAZ).")
    out += "".join(f"text.{l}: {names[l]}\\n{{cp 1}}{{fld 0}}\n" for l in LANGS)
    out += "\n[Shape]\n" + length("Width", 26) + length("Height", 14)
    out += "QuickStyleLineColor = IF(User.JFD_PCrit,103,100)\nQuickStyleFillColor = IF(User.JFD_PCrit,103,100)\nLineWeight = IF(User.JFD_PCrit,2 pt,1 pt)\n"
    out += "VerticalAlign = 1\nLeftMargin = 1 mm\nRightMargin = 1 mm\nTopMargin = 0 mm\nBottomMargin = 0 mm\n\n"
    out += "[User]\n" + len_row("U", 1) + f"JFD_PNode:  Value = {kind}\nJFD_PCrit:  Value = Prop.TF<=0\n\n"
    out += "[Property]\n"
    out += "Nr:  Type = 0\n" + cells5("Label", P_LONG["Nr"]) + cells5("Prompt", T("Die Nummer", "The number", "El número", "Il numero", "Le numéro")) + '        Value = ""\n'
    out += "Duration:  Type = 2; Format = \"0\"\n" + cells5("Label", P_LONG["D"]) + cells5("Prompt", T("Ein Ereignis dauert nicht", "An event takes no time", "Un evento no dura", "Un evento non dura", "Un événement ne dure pas")) + "        Value = GUARD(0)\n"
    formulas = {"ES": "0", "EF": "GUARD(Prop.ES)", "LS": "GUARD(Prop.LF)", "LF": "GUARD(Prop.EF)", "TF": "GUARD(Prop.LS-Prop.ES)", "FF": "GUARD(0)"}
    for p in ("ES", "EF", "LS", "LF", "TF", "FF"):
        out += f"{p}:  Type = 2; Format = \"0\"\n" + cells5("Label", P_LONG[p]) + cells5("Prompt", T("Von der App berechnet", "Computed by the app", "Calculado por la aplicación", "Calcolato dall'app", "Calculé par l'application"))
        out += f"        Value = {formulas[p]}\n"
    out += "\n[Field]\nRow  Value = Prop.ES; Type = 2; Format = \"0\"\n\n"
    out += "[Character]\nRow  Style = 1; Size = 9 pt\nRow  Style = 0; Size = 8 pt\n\n[Paragraph]\nRow  HorzAlign = 1\n\n"
    out += "[Connection]\nRow  X = Width*0.5; Y = 0; DirX = 0; DirY = 1\nRow  X = Width; Y = Height*0.5; DirX = -1; DirY = 0\nRow  X = Width*0.5; Y = Height; DirX = 0; DirY = -1\nRow  X = 0; Y = Height*0.5; DirX = 1; DirY = 0\n\n"
    r = "Height*0.5"
    out += "[Geometry]\n"
    out += f"MoveTo  X = {r}; Y = 0\nLineTo  X = Width-{r}; Y = 0\n"
    out += f"EllipticalArcTo  X = Width-{r}; Y = Height; A = Width; B = Height*0.5; C = 0 deg; D = 1\n"
    out += f"LineTo  X = {r}; Y = Height\n"
    out += f"EllipticalArcTo  X = {r}; Y = 0; A = 0; B = Height*0.5; C = 0 deg; D = 1\n"
    return out


def p_summary():
    names = T("Sammelvorgang", "Summary task", "Tarea de resumen", "Attività di riepilogo", "Tâche récapitulative")
    prompts = T("Ein Rahmen um zusammengehörige Vorgänge; zeigt ihren frühesten Anfang und ihr spätestes frühes Ende. Legen Sie Knoten hinein.",
                "A frame around related tasks; shows their early start and their latest early finish. Drop nodes into it.",
                "Un marco alrededor de tareas relacionadas; muestra su inicio más cercano y su último fin más cercano. Coloque nodos dentro.",
                "Una cornice intorno ad attività correlate; mostra il loro inizio al più presto e l'ultima fine al più presto. Rilasciare i nodi al suo interno.",
                "Un cadre autour de tâches liées ; montre leur début au plus tôt et leur dernière fin au plus tôt. Déposez des nœuds dedans.")
    keys = T("Sammelvorgang, Gruppe, Phase, PERT, Container", "summary, group, phase, PERT, container", "resumen, grupo, fase, PERT, contenedor",
             "riepilogo, gruppo, fase, PERT, contenitore", "récapitulatif, groupe, phase, PERT, conteneur")
    out = head("PERT summary", names, prompts, keys, "Sammelvorgang (SH-265, JD40): ein Container; pert::relink schreibt Anfang und Ende aus den Knoten darin.")
    out += "".join(f"text.{l}: {names[l]} {{cp 1}}({{fld 0}} – {{fld 1}})\n" for l in LANGS)
    out += "\n[Shape]\n" + length("Width", 120) + length("Height", 60)
    out += "QuickStyleType = 3\nQuickStyleFillMatrix = 100\nQuickStyleLineMatrix = 100\nQuickStyleFontMatrix = 100\nQuickStyleFillColor = 106\nQuickStyleLineColor = 106\n"
    out += 'FillForegnd = THEMEGUARD(TINT(THEMEVAL(QuickStyleFillColor),150))\nFillBkgnd = FillForegnd\nLineColor = THEMEGUARD(THEMEVAL(QuickStyleLineColor))\nLinePattern = 2\n'
    out += "TxtPinX = Width*0.5\nTxtPinY = Height-User.U*4\nTxtWidth = Width\nTxtHeight = User.U*8\nTxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\n"
    out += "VerticalAlign = 1\nLeftMargin = 2 mm\nRightMargin = 2 mm\nTopMargin = 0 mm\nBottomMargin = 0 mm\n\n"
    out += "[User]\n" + len_row("U", 1) + "JFD_PNode:  Value = 4\n"
    out += 'msvStructureType:  Value = "Container"\nmsvShapeCategories:  Value = ""\n' + len_row("msvSDContainerMargin", 5)
    out += "msvSDContainerResize:  Value = 1\nmsvSDContainerLocked:  Value = FALSE\nmsvSDContainerNoHighlight:  Value = FALSE\nmsvSDContainerNoRibbon:  Value = FALSE\n"
    out += 'msvSDContainerStyle:  Value = 1\nmsvSDContainerStyleCount:  Value = 1\nmsvSDHeadingStyle:  Value = 1\nmsvSDHeadingStyleCount:  Value = 1\n'
    out += 'msvSDContainerRequiredCategories:  Value = ""\nmsvSDContainerExcludedCategories:  Value = "DoNotContain"\n'
    out += 'JFD_HeadingEdge:  Value = "Top"\n' + len_row("JFD_HeadingSize", 8) + "\n"
    out += "[Property]\n"
    for p in ("ES", "EF"):
        out += f"{p}:  Type = 2; Format = \"0\"\n" + cells5("Label", P_LONG[p]) + cells5("Prompt", T("Von der App berechnet", "Computed by the app", "Calculado por la aplicación", "Calcolato dall'app", "Calculé par l'application"))
        out += "        Value = 0\n"
    out += "Duration:  Type = 2; Format = \"0\"\n" + cells5("Label", P_LONG["D"]) + cells5("Prompt", T("Von der App berechnet", "Computed by the app", "Calculado por la aplicación", "Calcolato dall'app", "Calculé par l'application"))
    out += "        Value = GUARD(Prop.EF-Prop.ES)\n\n"
    out += "[Field]\nRow  Value = Prop.ES; Type = 2; Format = \"0\"\nRow  Value = Prop.EF; Type = 2; Format = \"0\"\n\n"
    out += "[Character]\nRow  Style = 1; Size = 9 pt\nRow  Style = 0; Size = 8 pt\n\n[Paragraph]\nRow  HorzAlign = 0\n\n"
    out += "[Geometry]\n" + path([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height"), ("0", "0")])
    return out


def pert_stencil(folder):
    masters = []

    def write(file, text):
        with open(os.path.join(folder, file + ".master"), "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
        masters.append(file)

    write("pert_1", p_node(1, False))
    write("pert_2", p_node(2, False))
    write("pert_start", p_event(2))
    write("pert_end", p_event(3))
    shutil.copyfile(os.path.join(HERE, "connectors", "dynamic_connector.master"), os.path.join(folder, "dynamic_connector.master"))
    masters.append("dynamic_connector")
    write("pert_summary", p_summary())
    write("pert_legend_1", p_node(1, True))
    write("pert_legend_2", p_node(2, True))
    title = gantt_title().replace("Gantt title", "PERT title").replace("(SH-263, JD40)", "(SH-265, JD40)")
    title = title.replace("text.de: Projektplan", "text.de: Netzplan").replace("text.en: Project plan", "text.en: Network plan")
    write("pert_title", title)
    st = GEN
    st += "# PERT-Diagramm-Shapes (SH-265, JD40): Vorgangsknoten in zwei Aufteilungen, Start und Ende, Verbinder (Kopie aus\n"
    st += "# connectors), Sammelvorgang, zwei Legenden, Titel.  Schnell-Shapes: die ersten fünf.\n"
    st += "stencil: PERT Chart Shapes\nfile: pert\n"
    st += tr(T("PERT-Diagramm-Shapes", "PERT Chart Shapes", "Formas de diagrama PERT", "Forme per diagrammi PERT", "Formes de diagramme PERT"), "name")
    st += "category: schedule\nmasters: " + ", ".join(masters) + "\nquick: 5\n"
    with open(os.path.join(folder, "stencil.txt"), "w", encoding="utf-8", newline="\n") as f:
        f.write(st)
    return len(masters)


def main():
    done = []
    for name, fn in (("gantt", gantt_stencil), ("calendar", calendar_stencil), ("pert", pert_stencil)):
        folder = os.path.join(HERE, name)
        if os.path.isdir(folder):
            for f in os.listdir(folder):
                if f.endswith(".master"):
                    os.remove(os.path.join(folder, f))
        os.makedirs(folder, exist_ok=True)
        done.append(f"{name}: {fn(folder)}")
    print("wrote " + ", ".join(done))


if __name__ == "__main__":
    main()

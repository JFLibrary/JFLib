#!/usr/bin/env python3
# make_audit.py -- (JD36) writes the masters and stencil.txt of the audit diagram stencil (SH-035,
# stencils/audit).  Deterministic; run it after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_audit.py
#
# Do not edit the .master files of audit/ by hand.  What the stencil is (stencils/README.md,
# "Geschäftsprozess (JD36)"):
#
# - The basic symbols follow ISO 5807 in their norm form (FEATURES.md F2): process, decision, document,
#   data (I/O), manual operation and input, display, stored data, direct and sequential access storage,
#   terminator; 36 x 24 mm (3:2, US 1.5 x 1 in) like the flowchart shapes, so both line up in a column.
#   Markers, title block and note are own shapes in the NetLab style.
# - Audit mark: the work symbols carry a mark in the upper right corner (checked ✓, exception ✗, note !)
#   chosen in the context menu "Audit mark" or in the shape data; "Marked process" and "Marked document"
#   are dropped with ✓.  Such symbols are groups like BPMN's (JD27): Body draws the norm form in the
#   design, Ink the mark in Body's line colour (in designs without shape lines in its text colour).
# - Check and comparison markers are small and black or hollow (the classic audit convention), their
#   text below in the font of the connector list.

import bp_common as bp
from bp_common import BM, DARK, LIGHT, Part, T, W, H, arcto, earcto, ellipse, fpoly, lineto, moveto, n, poly, q

GEN = "make_audit.py"
FOLDER = "audit"

U = ("1 mm", "0.04 in")

MARK_LABEL = T("Prüfmarke", "Audit mark", "Marca de auditoría", "Segno di revisione", "Marque d'audit")
MARK_PROMPT = T("Zeichen in der Ecke: geprüft, Abweichung oder Hinweis",
                "Sign in the corner: checked, exception or note",
                "Signo en la esquina: revisado, desviación o nota",
                "Segno nell'angolo: verificato, scostamento o nota",
                "Signe dans le coin : vérifié, écart ou remarque")
MARKS = [T("Keine", "None", "Ninguna", "Nessuno", "Aucune"),
         T("Geprüft", "Checked", "Revisado", "Verificato", "Vérifié"),
         T("Abweichung", "Exception", "Desviación", "Scostamento", "Écart"),
         T("Hinweis", "Note", "Nota", "Nota", "Remarque")]
HEAD_TEXT = T("Bereich", "Area", "Área", "Area", "Domaine")


def kw(de, en, es, it, fr):
    return T(de, en, es, it, fr)


def mark_part(x, y):
    """the Ink part with the three marks; (x, y) the lower left corner of the mark's box (formulas of the
    part, which is as large as the group), its size Sheet.1!User.M"""
    p = Part("Ink").cells(bp.INK)
    s = "Sheet.1!User.M"
    p.geom(bp.check_mark(x, y, s), noshow="Sheet.1!User.Mark<>1", comment="geprüft: ✓")
    p.geom(bp.cross_mark(x, y, s), noshow="Sheet.1!User.Mark<>2", comment="Abweichung: ×")
    bar = [(0.39, 0.34), (0.61, 0.34), (0.64, 1.0), (0.36, 1.0)]
    p.geom(bp.poly([(f"{x}+{s}*{n(a)}", f"{y}+{s}*{n(b)}") for a, b in bar]), noshow="Sheet.1!User.Mark<>3",
           comment="Hinweis: !")
    dot = [(0.39, 0.0), (0.61, 0.0), (0.61, 0.22), (0.39, 0.22)]
    p.geom(bp.poly([(f"{x}+{s}*{n(a)}", f"{y}+{s}*{n(b)}") for a, b in dot]), noshow="Sheet.1!User.Mark<>3")
    return p


def symbol(file, nameu, names, prompts, keywords, comment, text, body, size=(36, 24, 1.5, 1.0),
           cats="Flowchart", mark=None, anchor=None, txt=(0, 0, 1, 1), conn=None, user=(), head=None,
           body_cells=(), select=None):
    """an ISO 5807 work symbol: body is a list of geometry sections (each a list of rows) of the part
    Body; mark None: no audit mark, else the index it is dropped with (0 none, 1 checked); anchor: the
    mark's lower left corner (formulas); head: (y0 of the head band as a fraction) for a divided symbol
    with a second text above"""
    m = BM(file, nameu, names, prompts, keywords, comment=comment, text=text)
    bp.box(m, *size)
    bp.text_block(m, *txt)
    m.cell("ShapeSplit", "1").cell("ObjType", "1")
    m.u("msvShapeCategories", q(cats))
    for u in user:
        m.u(*u)
    if mark is None and head is None:
        for sec in body:
            m.geom(sec)
    else:
        m.cell("SelectMode", "0" if select is None else select)
        if mark is not None:
            m.u("M", "5 mm", "0.2 in", "die Größe der Prüfmarke")
            m.choice("Mark", MARK_LABEL, MARK_PROMPT, MARKS, default=mark)
        b = Part("Body").cells(body_cells)
        for sec in body:
            b.geom(sec)
        m.add(b)
        if head is not None:
            m.add(head)
        if mark is not None:
            m.add(mark_part(*(anchor or ("Width-Sheet.1!User.M*1.3", "Height-Sheet.1!User.M*1.3"))))
    m.conn(conn or bp.conn4())
    return m


def marker(file, nameu, names, prompts, keywords, comment, text, rows, filled, diamond):
    """a small check or comparison marker (10 x 10 mm): black (Dark of the design) or hollow, the text
    below in the connector list's font"""
    m = BM(file, nameu, names, prompts, keywords, comment=comment, text=text, line_style="Connector")
    bp.box(m, 10, 10, 0.4, 0.4)
    bp.text_below(m)
    m.cell("QuickStyleLineMatrix", "2").cell("QuickStyleLineColor", "100")
    m.cell("LineColor", DARK)
    m.cell("FillForegnd", DARK if filled else LIGHT).cell("FillBkgnd", "FillForegnd").cell("FillPattern", "1")
    m.cell("ObjType", "1")
    m.u("msvShapeCategories", q("Flowchart"))
    m.geom(rows)
    if diamond:
        m.conn([("Width*0.5", "0", 0, 1), ("Width", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("0", "Height*0.5", 1, 0)])
    else:
        m.conn(bp.conn4())
    return m


# ------------------------------------------------------------------------------- geometry (rows)

RECT = bp.rect("0", "0", "Width", "Height")
DIAMOND = fpoly([(0.5, 0), (1, 0.5), (0.5, 1), (0, 0.5)])
PARALLELOGRAM = bp.poly([("0", "0"), ("Width*0.8333", "0"), ("Width", "Height"), ("Width*0.1667", "Height")])
TRAPEZOID = fpoly([(0.15, 0), (0.85, 0), (1, 1), (0, 1)])
MANUAL_INPUT = fpoly([(0, 0), (1, 0), (1, 1), (0, 0.7)])
HEXAGON = fpoly([(0.15, 0), (0.85, 0), (1, 0.5), (0.85, 1), (0.15, 1), (0, 0.5)])
TRIANGLE_DOWN = fpoly([(0.5, 0), (1, 1), (0, 1)])
PENTAGON_ARROW = fpoly([(0, 0), (0.7, 0), (1, 0.5), (0.7, 1), (0, 1)])


def document(x0="0", y0="0", x1="Width", y1="Height", wave="User.Wave"):
    """ISO 5807 document: a sheet with a wavy lower edge (two circular arcs), in the box x0..x1, y0..y1;
    `wave` the height of the wave's middle line above y0 (formulas of the part)"""
    xm = f"({x0}+{x1})*0.5"
    return [moveto(x0, f"{y0}+{wave}"), lineto(x0, y1), lineto(x1, y1), lineto(x1, f"{y0}+{wave}"),
            arcto(xm, f"{y0}+{wave}", wave), arcto(x0, f"{y0}+{wave}", f"-{wave}")]


def stadium(x0="0", x1="Width", h="Height"):
    r = f"MIN({h}*0.5,({x1}-{x0})*0.5)"
    return [moveto(f"{x0}+{r}", "0"), lineto(f"{x1}-{r}", "0"), arcto(f"{x1}-{r}", h, r), lineto(f"{x0}+{r}", h),
            arcto(f"{x0}+{r}", "0", r)]


DISPLAY = [moveto("0", "Height*0.5"), lineto("Width*0.18", "Height"), lineto("Width*0.82", "Height"),
           earcto("Width*0.82", "0", "Width", "Height*0.5", "0 deg", "Width*0.36/Height"),
           lineto("Width*0.18", "0"), lineto("0", "Height*0.5")]
STORED = [moveto("Width*0.15", "0"), lineto("Width", "0"),
          earcto("Width", "Height", "Width*0.85", "Height*0.5", "0 deg", "Width*0.3/Height"),
          lineto("Width*0.15", "Height"),
          earcto("Width*0.15", "0", "0", "Height*0.5", "0 deg", "Width*0.3/Height")]


def cylinder():
    """the cylinder of direct access storage (ISO 5807), lying like the flowchart's database"""
    return [[moveto("User.R", "0"), lineto("Width-User.R", "0"),
             earcto("Width-User.R", "Height", "Width", "Height*0.5", "0 deg", "User.Ratio"),
             lineto("User.R", "Height"),
             earcto("User.R", "0", "0", "Height*0.5", "0 deg", "User.Ratio")]]


def cylinder_rim():
    return [moveto("Width-User.R", "Height"),
            earcto("Width-User.R", "0", "Width-User.R*2", "Height*0.5", "0 deg", "User.Ratio")]


def stacked(front, d, g):
    """three stacked sheets (front at the lower left): the two behind only as the L-shaped strips that
    show, a gap g from the sheet in front (designs without shape lines, JD28); d the offset"""
    back = [(f"Width-{d}+{g}", f"2*{d}"), ("Width", f"2*{d}"), ("Width", "Height"), (f"2*{d}", "Height"),
            (f"2*{d}", f"Height-{d}+{g}"), (f"Width-{d}+{g}", f"Height-{d}+{g}")]
    mid = [(f"Width-2*{d}+{g}", d), (f"Width-{d}", d), (f"Width-{d}", f"Height-{d}"), (d, f"Height-{d}"),
           (d, f"Height-2*{d}+{g}"), (f"Width-2*{d}+{g}", f"Height-2*{d}+{g}")]
    return [bp.poly(back), bp.poly(mid), front]


def strip(pts):
    return bp.poly(pts)


# ------------------------------------------------------------------------------- the masters

def masters():
    ms = []
    wave = ("Wave", "Height*0.1", None, "die Höhe der Mittellinie der Welle und die Auslenkung beider Bögen")

    # --- quick shapes
    ms.append(symbol(
        "marked_process", "Marked process",
        T("Markierter Vorgang", "Marked process", "Proceso marcado", "Processo contrassegnato", "Processus marqué"),
        T("Ein geprüfter Verarbeitungsschritt (ISO 5807) mit Prüfmarke; die Marke wählen Sie im Kontextmenü.",
          "A checked processing step (ISO 5807) with an audit mark; choose the mark in the context menu.",
          "Un paso de procesamiento revisado (ISO 5807) con marca de auditoría; elija la marca en el menú contextual.",
          "Una fase di elaborazione verificata (ISO 5807) con segno di revisione; scegli il segno nel menu contestuale.",
          "Une étape de traitement vérifiée (ISO 5807) avec marque d'audit ; choisissez la marque dans le menu contextuel."),
        kw("Vorgang, Prozess, geprüft, Prüfmarke, Audit, Revision",
           "process, step, checked, audit mark, audit, tick",
           "proceso, paso, revisado, marca, auditoría",
           "processo, fase, verificato, segno, revisione",
           "processus, étape, vérifié, marque, audit"),
        "Markierter Vorgang (SH-035): das Rechteck der Verarbeitung nach ISO 5807 mit Prüfmarke ✓.",
        T("Vorgang", "Process", "Proceso", "Processo", "Processus"),
        [RECT], mark=1))
    ms.append(symbol(
        "decision", "Decision",
        T("Entscheidung", "Decision", "Decisión", "Decisione", "Décision"),
        T("Eine Verzweigung mit mehreren Ausgängen (ISO 5807).", "A branch with several exits (ISO 5807).",
          "Una bifurcación con varias salidas (ISO 5807).", "Una diramazione con più uscite (ISO 5807).",
          "Un embranchement à plusieurs sorties (ISO 5807)."),
        kw("Entscheidung, Raute, Verzweigung, Bedingung, Ja, Nein",
           "decision, diamond, branch, condition, yes, no",
           "decisión, rombo, bifurcación, condición, sí, no",
           "decisione, rombo, diramazione, condizione, sì, no",
           "décision, losange, embranchement, condition, oui, non"),
        "Entscheidung (SH-035): die Raute nach ISO 5807; die Prüfmarke sitzt innen unter der oberen Ecke.",
        T("Entscheidung", "Decision", "Decisión", "Decisione", "Décision"),
        [DIAMOND], cats="Flowchart;Decision", mark=0, anchor=("Width*0.5-Sheet.1!User.M*0.5", "Height-Sheet.1!User.M*1.75"),
        txt=(0.125, 0.125, 0.875, 0.875),
        conn=[("Width*0.5", "0", 0, 1), ("Width", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("0", "Height*0.5", 1, 0)]))
    ms.append(symbol(
        "marked_document", "Marked document",
        T("Markiertes Dokument", "Marked document", "Documento marcado", "Documento contrassegnato", "Document marqué"),
        T("Ein geprüftes Dokument (ISO 5807) mit Prüfmarke; die Marke wählen Sie im Kontextmenü.",
          "A checked document (ISO 5807) with an audit mark; choose the mark in the context menu.",
          "Un documento revisado (ISO 5807) con marca de auditoría; elija la marca en el menú contextual.",
          "Un documento verificato (ISO 5807) con segno di revisione; scegli il segno nel menu contestuale.",
          "Un document vérifié (ISO 5807) avec marque d'audit ; choisissez la marque dans le menu contextuel."),
        kw("Dokument, Beleg, geprüft, Prüfmarke, Audit, Bericht",
           "document, voucher, checked, audit mark, audit, report",
           "documento, comprobante, revisado, marca, auditoría",
           "documento, giustificativo, verificato, segno, revisione",
           "document, pièce, vérifié, marque, audit"),
        "Markiertes Dokument (SH-035): das Dokument nach ISO 5807 (Welle aus zwei Kreisbögen) mit Prüfmarke ✓.",
        T("Dokument", "Document", "Documento", "Documento", "Document"),
        [document(wave="Sheet.1!User.Wave")], mark=1, user=[wave], txt=(0, 0.2, 1, 1),
        conn=[("Width*0.5", "User.Wave", 0, 1), ("Width", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("0", "Height*0.5", 1, 0)]))
    ms.append(symbol(
        "in_out", "Input/output",
        T("Ein-/Ausgabe", "Input/output", "Entrada/salida", "Input/output", "Entrée/sortie"),
        T("Daten, die in den Ablauf kommen oder ihn verlassen (ISO 5807).", "Data entering or leaving the flow (ISO 5807).",
          "Datos que entran o salen del flujo (ISO 5807).", "Dati che entrano o escono dal flusso (ISO 5807).",
          "Données qui entrent dans le flux ou en sortent (ISO 5807)."),
        kw("Eingabe, Ausgabe, Daten, Parallelogramm, E/A", "input, output, data, parallelogram, I/O",
           "entrada, salida, datos, paralelogramo, E/S", "input, output, dati, parallelogramma, I/O",
           "entrée, sortie, données, parallélogramme, E/S"),
        "Ein-/Ausgabe (SH-035): das Parallelogramm der Daten nach ISO 5807.",
        T("Ein-/Ausgabe", "Input/output", "Entrada/salida", "Input/output", "Entrée/sortie"),
        [PARALLELOGRAM], mark=0, anchor=("Width*0.83-Sheet.1!User.M*1.3", "Height-Sheet.1!User.M*1.3"),
        txt=(0.1, 0, 0.9, 1),
        conn=[("Width*0.5", "0", 0, 1), ("Width*0.9167", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("Width*0.0833", "Height*0.5", 1, 0)]))
    ms.append(symbol(
        "manual_operation", "Manual operation",
        T("Manueller Vorgang", "Manual operation", "Operación manual", "Operazione manuale", "Opération manuelle"),
        T("Ein Schritt, der von Hand erledigt wird (ISO 5807).", "A step done by hand (ISO 5807).",
          "Un paso que se realiza a mano (ISO 5807).", "Una fase svolta a mano (ISO 5807).",
          "Une étape réalisée à la main (ISO 5807)."),
        kw("manuell, Handarbeit, Trapez, Vorgang", "manual, by hand, trapezoid, operation",
           "manual, a mano, trapecio, operación", "manuale, a mano, trapezio, operazione",
           "manuel, à la main, trapèze, opération"),
        "Manueller Vorgang (SH-035): das Trapez nach ISO 5807, oben breiter.",
        T("Manueller Vorgang", "Manual operation", "Operación manual", "Operazione manuale", "Opération manuelle"),
        [bp.fpoly([(0, 1), (1, 1), (0.85, 0), (0.15, 0)])], mark=0, txt=(0.12, 0, 0.88, 1),
        anchor=("Width-Sheet.1!User.M*1.4", "Height-Sheet.1!User.M*1.3"),
        conn=[("Width*0.5", "0", 0, 1), ("Width*0.925", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("Width*0.075", "Height*0.5", 1, 0)]))
    ms.append(symbol(
        "terminator", "Terminator",
        T("Ende", "Terminator", "Terminador", "Terminatore", "Terminaison"),
        T("Anfang oder Ende des Ablaufs (ISO 5807).", "Start or end of the flow (ISO 5807).",
          "Inicio o fin del flujo (ISO 5807).", "Inizio o fine del flusso (ISO 5807).",
          "Début ou fin du flux (ISO 5807)."),
        kw("Ende, Start, Anfang, Grenzstelle, Stadion", "end, start, terminator, terminal, stadium",
           "fin, inicio, terminador, estadio", "fine, inizio, terminatore, stadio", "fin, début, terminaison, stade"),
        "Ende (SH-035): die Grenzstelle nach ISO 5807, ein Rechteck mit Halbkreisen an den Enden.",
        T("Ende", "End", "Fin", "Fine", "Fin"),
        [stadium()], cats="Flowchart;Terminator", txt=(0.17, 0, 0.83, 1)))

    # --- process and document family
    ms.append(symbol(
        "process", "Process",
        T("Vorgang", "Process", "Proceso", "Processo", "Processus"),
        T("Ein Verarbeitungsschritt (ISO 5807); eine Prüfmarke wählen Sie im Kontextmenü.",
          "A processing step (ISO 5807); choose an audit mark in the context menu.",
          "Un paso de procesamiento (ISO 5807); elija una marca de auditoría en el menú contextual.",
          "Una fase di elaborazione (ISO 5807); scegli un segno di revisione nel menu contestuale.",
          "Une étape de traitement (ISO 5807) ; choisissez une marque d'audit dans le menu contextuel."),
        kw("Vorgang, Prozess, Schritt, Verarbeitung", "process, step, processing, operation",
           "proceso, paso, procesamiento", "processo, fase, elaborazione", "processus, étape, traitement"),
        "Vorgang (SH-035): das Rechteck der Verarbeitung nach ISO 5807, ohne Marke abgelegt.",
        T("Vorgang", "Process", "Proceso", "Processo", "Processus"), [RECT], mark=0))
    ms.append(symbol(
        "document", "Document",
        T("Dokument", "Document", "Documento", "Documento", "Document"),
        T("Daten auf Papier oder ein Bericht (ISO 5807); eine Prüfmarke wählen Sie im Kontextmenü.",
          "Data on paper or a report (ISO 5807); choose an audit mark in the context menu.",
          "Datos en papel o un informe (ISO 5807); elija una marca de auditoría en el menú contextual.",
          "Dati su carta o un rapporto (ISO 5807); scegli un segno di revisione nel menu contestuale.",
          "Données sur papier ou rapport (ISO 5807) ; choisissez une marque d'audit dans le menu contextuel."),
        kw("Dokument, Beleg, Bericht, Papier", "document, voucher, report, paper", "documento, informe, papel",
           "documento, rapporto, carta", "document, rapport, papier"),
        "Dokument (SH-035): das Dokument nach ISO 5807, ohne Marke abgelegt.",
        T("Dokument", "Document", "Documento", "Documento", "Document"),
        [document(wave="Sheet.1!User.Wave")], mark=0, user=[wave], txt=(0, 0.2, 1, 1),
        conn=[("Width*0.5", "User.Wave", 0, 1), ("Width", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("0", "Height*0.5", 1, 0)]))

    head = Part("Head", text=HEAD_TEXT)
    head.cells([("TxtPinX", "Width*0.5"), ("TxtPinY", "Height*0.875"), ("TxtWidth", "Width"), ("TxtHeight", "Height*0.25"),
                ("TxtLocPinX", "TxtWidth*0.5"), ("TxtLocPinY", "TxtHeight*0.5")])
    head.geom(bp.poly([("0", "Height*0.75+Sheet.1!User.G*0.5"), ("Width", "Height*0.75+Sheet.1!User.G*0.5"), ("Width", "Height"), ("0", "Height")]))
    ms.append(symbol(
        "divided_process", "Divided process",
        T("Geteilter Vorgang", "Divided process", "Proceso dividido", "Processo diviso", "Processus divisé"),
        T("Ein Vorgang mit einem Kopffeld, etwa für den Bereich; ein zweiter Klick wählt das Kopffeld.",
          "A process with a head field, for instance for the area; a second click selects the head field.",
          "Un proceso con un campo de cabecera, por ejemplo para el área; un segundo clic selecciona la cabecera.",
          "Un processo con un campo di intestazione, ad esempio per l'area; un secondo clic seleziona l'intestazione.",
          "Un processus avec un champ d'en-tête, par exemple pour le domaine ; un second clic sélectionne l'en-tête."),
        kw("Vorgang, geteilt, Kopf, Bereich, Zuständigkeit", "process, divided, head, area, responsibility",
           "proceso, dividido, cabecera, área", "processo, diviso, intestazione, area", "processus, divisé, en-tête, domaine"),
        "Geteilter Vorgang (SH-035): Kopffeld und Vorgang als zwei Flächen mit einer Fuge (Designs ohne Shape-Linien),\n"
        "jede mit eigenem Text; ein Klick wählt die Gruppe, ein zweiter das Kopffeld.",
        T("Vorgang", "Process", "Proceso", "Processo", "Processus"),
        [bp.poly([("0", "0"), ("Width", "0"), ("Width", "Height*0.75-Sheet.1!User.G*0.5"), ("0", "Height*0.75-Sheet.1!User.G*0.5")])],
        mark=0, txt=(0, 0, 1, 0.75), user=[("G", "1 mm", "0.04 in", "die Fuge zwischen Kopf und Vorgang")],
        head=head, select="1", anchor=("Width-Sheet.1!User.M*1.3", "Height*0.75-Sheet.1!User.M*1.3")))

    D = [("D", "2.5 mm", "0.1 in", "der Versatz der Blätter dahinter"), ("G", "0.8 mm", "0.03 in", "die Fuge zum Blatt davor")]
    ms.append(symbol(
        "multiple_processes", "Multiple processes",
        T("Mehrere Vorgänge", "Multiple processes", "Varios procesos", "Più processi", "Processus multiples"),
        T("Mehrere gleichartige Vorgänge, gestapelt gezeichnet.", "Several processes of the same kind, drawn as a stack.",
          "Varios procesos del mismo tipo, dibujados apilados.", "Più processi dello stesso tipo, disegnati in pila.",
          "Plusieurs processus de même nature, dessinés en pile."),
        kw("Vorgänge, mehrere, Stapel, parallel", "processes, multiple, stack, parallel", "procesos, varios, pila",
           "processi, più, pila", "processus, multiples, pile"),
        "Mehrere Vorgänge (SH-035): drei Rechtecke gestapelt; die hinteren nur als sichtbarer Rand mit Fuge.",
        T("Vorgänge", "Processes", "Procesos", "Processi", "Processus"),
        stacked(bp.poly([("0", "0"), ("Width-2*Sheet.1!User.D", "0"), ("Width-2*Sheet.1!User.D", "Height-2*Sheet.1!User.D"),
                         ("0", "Height-2*Sheet.1!User.D")]), d="Sheet.1!User.D", g="Sheet.1!User.G"),
        mark=0, user=D, txt=(0, 0, 0.86, 0.79),
        anchor=("Width-Sheet.1!User.D*2-Sheet.1!User.M*1.3", "Height-Sheet.1!User.D*2-Sheet.1!User.M*1.3")))
    ms.append(symbol(
        "multiple_documents", "Multiple documents",
        T("Mehrere Dokumente", "Multiple documents", "Varios documentos", "Più documenti", "Documents multiples"),
        T("Mehrere Dokumente oder Ausfertigungen (ISO 5807).", "Several documents or copies (ISO 5807).",
          "Varios documentos o copias (ISO 5807).", "Più documenti o copie (ISO 5807).", "Plusieurs documents ou exemplaires (ISO 5807)."),
        kw("Dokumente, mehrere, Stapel, Kopien, Ausfertigungen", "documents, multiple, stack, copies",
           "documentos, varios, copias", "documenti, più, copie", "documents, multiples, copies"),
        "Mehrere Dokumente (SH-035): drei Dokumente gestapelt; die hinteren nur als sichtbarer Rand mit Fuge.",
        T("Dokumente", "Documents", "Documentos", "Documenti", "Documents"),
        stacked(document("0", "0", "Width-2*Sheet.1!User.D", "Height-2*Sheet.1!User.D", "Sheet.1!User.Wave"),
                d="Sheet.1!User.D", g="Sheet.1!User.G"),
        mark=0, user=D + [("Wave", "(Height-2*User.D)*0.1", None, "die Welle des vorderen Blatts")], txt=(0, 0.17, 0.86, 0.79),
        anchor=("Width-Sheet.1!User.D*2-Sheet.1!User.M*1.3", "Height-Sheet.1!User.D*2-Sheet.1!User.M*1.3"),
        conn=[("(Width-2*User.D)*0.5", "User.Wave", 0, 1), ("Width", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("0", "Height*0.5", 1, 0)]))

    shadow = [("D", "2.5 mm", "0.1 in", "der Versatz des Schattens")]
    ms.append(symbol(
        "process_shadow", "Process with shadow",
        T("Vorgang mit Schatten", "Process with shadow", "Proceso con sombra", "Processo con ombra", "Processus avec ombre"),
        T("Ein hervorgehobener Vorgang mit Schatten.", "A highlighted process with a shadow.", "Un proceso destacado con sombra.",
          "Un processo evidenziato con ombra.", "Un processus mis en évidence avec une ombre."),
        kw("Vorgang, Schatten, hervorgehoben, wichtig", "process, shadow, highlighted, important", "proceso, sombra, destacado",
           "processo, ombra, evidenziato", "processus, ombre, mis en évidence"),
        "Vorgang mit Schatten (SH-035): der Schatten ist Geometrie (Teil Shadow, eine Stufe dunkler als die Füllung),\n"
        "damit er in jedem Design gleich aussieht; begründete Ausnahme der Stilregeln.",
        T("Vorgang", "Process", "Proceso", "Processo", "Processus"),
        [bp.poly([("0", "Sheet.1!User.D"), ("Width-Sheet.1!User.D", "Sheet.1!User.D"), ("Width-Sheet.1!User.D", "Height"), ("0", "Height")])],
        mark=0, user=shadow, txt=(0, 0.1, 0.93, 1),
        anchor=("Width-Sheet.1!User.D-Sheet.1!User.M*1.3", "Height-Sheet.1!User.M*1.3")))
    ms[-1].parts.insert(0, "[Part Shadow]\n\n[Shape]\nFillForegnd = THEMEGUARD(SHADE(THEMEVAL(\"FillColor\"),35))\n"
                           "FillBkgnd = FillForegnd\n\n[Geometry]\n"
                           + "".join(bp.poly([("Sheet.1!User.D", "0"), ("Width", "0"), ("Width", "Height-Sheet.1!User.D"),
                                              ("Sheet.1!User.D", "Height-Sheet.1!User.D")])))

    lined = symbol(
        "lined_document", "Lined document",
        T("Dokument mit Linien", "Lined document", "Documento con líneas", "Documento con righe", "Document ligné"),
        T("Ein beschriebenes Dokument: Formular, Liste oder Protokoll.", "A written document: form, list or record.",
          "Un documento escrito: formulario, lista o acta.", "Un documento scritto: modulo, elenco o verbale.",
          "Un document écrit : formulaire, liste ou procès-verbal."),
        kw("Dokument, Linien, Formular, Liste, Protokoll", "document, lines, form, list, record", "documento, líneas, formulario",
           "documento, righe, modulo", "document, lignes, formulaire"),
        "Dokument mit Linien (SH-035): das Dokument nach ISO 5807 mit drei Zeilen (Teil Ink) unter dem Text.",
        T("Dokument", "Document", "Documento", "Documento", "Document"),
        [document(wave="Sheet.1!User.Wave")], mark=0, user=[wave], txt=(0.05, 0.55, 0.95, 1),
        conn=[("Width*0.5", "User.Wave", 0, 1), ("Width", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("0", "Height*0.5", 1, 0)])
    # the three lines: thin bars in the Ink part, always shown
    ink = lined.parts[-1]
    bars = ""
    for k, y in enumerate((0.47, 0.37, 0.27)):
        x1 = 0.88 if k < 2 else 0.6
        bars += "\n[Geometry]\n" + "".join(bp.poly([("Width*0.12", f"Height*{n(y)}"), (f"Width*{n(x1)}", f"Height*{n(y)}"),
                                                     (f"Width*{n(x1)}", f"Height*{n(y)}+0.6 mm"), ("Width*0.12", f"Height*{n(y)}+0.6 mm")]))
    lined.parts[-1] = ink.rstrip("\n") + "\n" + bars
    ms.append(lined)

    ms.append(symbol(
        "manual_input", "Manual input",
        T("Manuelle Eingabe", "Manual input", "Entrada manual", "Input manuale", "Saisie manuelle"),
        T("Daten, die von Hand eingegeben werden (ISO 5807).", "Data entered by hand (ISO 5807).",
          "Datos introducidos a mano (ISO 5807).", "Dati inseriti a mano (ISO 5807).", "Données saisies à la main (ISO 5807)."),
        kw("Eingabe, manuell, Tastatur, Erfassung", "input, manual, keyboard, entry", "entrada, manual, teclado",
           "input, manuale, tastiera", "saisie, manuelle, clavier"),
        "Manuelle Eingabe (SH-035): das Viereck mit schräger Oberkante nach ISO 5807.",
        T("Eingabe", "Input", "Entrada", "Input", "Saisie"),
        [MANUAL_INPUT], mark=0, txt=(0, 0, 1, 0.75), anchor=("Width-Sheet.1!User.M*1.3", "Height-Sheet.1!User.M*1.3"),
        conn=[("Width*0.5", "0", 0, 1), ("Width", "Height*0.5", -1, 0), ("Width*0.5", "Height*0.85", 0, -1), ("0", "Height*0.35", 1, 0)]))
    ms.append(symbol(
        "display", "Display",
        T("Anzeige", "Display", "Pantalla", "Visualizzazione", "Affichage"),
        T("Daten, die auf einem Bildschirm angezeigt werden (ISO 5807).", "Data shown on a screen (ISO 5807).",
          "Datos mostrados en una pantalla (ISO 5807).", "Dati mostrati su uno schermo (ISO 5807).", "Données affichées à l'écran (ISO 5807)."),
        kw("Anzeige, Bildschirm, Monitor, Ausgabe", "display, screen, monitor, output", "pantalla, monitor, salida",
           "visualizzazione, schermo, monitor", "affichage, écran, moniteur"),
        "Anzeige (SH-035): das Symbol der Bildschirmanzeige nach ISO 5807, links spitz, rechts gewölbt.",
        T("Anzeige", "Display", "Pantalla", "Visualizzazione", "Affichage"),
        [DISPLAY], mark=0, txt=(0.15, 0, 0.85, 1), anchor=("Width*0.82-Sheet.1!User.M*1.2", "Height-Sheet.1!User.M*1.3")))
    ms.append(symbol(
        "file", "File",
        T("Ablage", "File", "Archivo", "Archiviazione", "Classement"),
        T("Ablage von Belegen, etwa im Aktenordner.", "Filing of documents, for instance in a binder.",
          "Archivo de documentos, por ejemplo en una carpeta.", "Archiviazione di documenti, ad esempio in un raccoglitore.",
          "Classement de pièces, par exemple dans un classeur."),
        kw("Ablage, Aktenordner, Archiv, ablegen, Dreieck", "file, binder, archive, filing, triangle",
           "archivo, carpeta, archivar, triángulo", "archiviazione, raccoglitore, archivio, triangolo",
           "classement, classeur, archive, triangle"),
        "Ablage (SH-035): ein Dreieck mit der Spitze nach unten und einem Querstrich darin (eigene Darstellung,\n"
        "ISO 5807 hat kein Zeichen für die Ablage).",
        T("Ablage", "File", "Archivo", "Archivio", "Classement"),
        [TRIANGLE_DOWN], mark=0, txt=(0.22, 0.5, 0.78, 0.95), anchor=("Width-Sheet.1!User.M*1.6", "Height-Sheet.1!User.M*1.4"),
        conn=[("Width*0.5", "0", 0, 1), ("Width*0.75", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("Width*0.25", "Height*0.5", 1, 0)]))
    ink = ms[-1].parts[-1]
    ms[-1].parts[-1] = ink.rstrip("\n") + "\n\n# der Querstrich nahe der Spitze\n[Geometry]\n" + "".join(
        bp.poly([("Width*0.4", "Height*0.2"), ("Width*0.6", "Height*0.2"), ("Width*0.6", "Height*0.2+0.8 mm"), ("Width*0.4", "Height*0.2+0.8 mm")]))
    ms.append(symbol(
        "data_transmission", "Data transmission",
        T("Datenübertragung", "Data transmission", "Transmisión de datos", "Trasmissione dati", "Transmission de données"),
        T("Daten, die an ein anderes System übertragen werden.", "Data transmitted to another system.",
          "Datos transmitidos a otro sistema.", "Dati trasmessi a un altro sistema.", "Données transmises à un autre système."),
        kw("Übertragung, Daten, Schnittstelle, Sechseck", "transmission, data, interface, hexagon", "transmisión, datos, interfaz",
           "trasmissione, dati, interfaccia", "transmission, données, interface"),
        "Datenübertragung (SH-035): ein Sechseck (eigene Darstellung).",
        T("Übertragung", "Transmission", "Transmisión", "Trasmissione", "Transmission"),
        [HEXAGON], mark=0, txt=(0.15, 0, 0.85, 1), anchor=("Width*0.85-Sheet.1!User.M*1.2", "Height-Sheet.1!User.M*1.3")))

    # --- storage (no mark)
    ms.append(symbol(
        "database", "Database",
        T("Datenbank", "Database", "Base de datos", "Database", "Base de données"),
        T("Daten in einer Datenbank, direkter Zugriff (ISO 5807).", "Data in a database, direct access (ISO 5807).",
          "Datos en una base de datos, acceso directo (ISO 5807).", "Dati in un database, accesso diretto (ISO 5807).",
          "Données dans une base, accès direct (ISO 5807)."),
        kw("Datenbank, Speicher, Zylinder, Daten", "database, storage, cylinder, data", "base de datos, almacenamiento, cilindro",
           "database, archivio, cilindro", "base de données, stockage, cylindre"),
        "Datenbank (SH-035): der Zylinder des Speichers mit direktem Zugriff nach ISO 5807, liegend.",
        T("Datenbank", "Database", "Base de datos", "Database", "Base de données"),
        cylinder(), user=[("R", "Width*0.12"), ("Ratio", "User.R*2/Height")], txt=(0, 0, 0.88, 1)))
    ms[-1].geom(cylinder_rim(), nofill=True, comment="der Rand der Stirnfläche")
    ms.append(symbol(
        "stored_data", "Stored data",
        T("Datenspeicher", "Stored data", "Datos almacenados", "Dati memorizzati", "Données stockées"),
        T("Gespeicherte Daten auf einem beliebigen Träger (ISO 5807).", "Stored data on any medium (ISO 5807).",
          "Datos almacenados en cualquier soporte (ISO 5807).", "Dati memorizzati su qualsiasi supporto (ISO 5807).",
          "Données stockées sur un support quelconque (ISO 5807)."),
        kw("Speicher, Daten, gespeichert, Datenträger", "storage, data, stored, medium", "almacenamiento, datos, soporte",
           "memoria, dati, supporto", "stockage, données, support"),
        "Datenspeicher (SH-035): gespeicherte Daten nach ISO 5807, beide Seiten nach links gewölbt.",
        T("Datenspeicher", "Stored data", "Datos almacenados", "Dati memorizzati", "Données stockées"),
        [STORED], txt=(0.1, 0, 0.88, 1),
        conn=[("Width*0.55", "0", 0, 1), ("Width*0.85", "Height*0.5", -1, 0), ("Width*0.55", "Height", 0, -1), ("0", "Height*0.5", 1, 0)]))

    # --- markers
    ms.append(marker("check_1", "Audit check 1",
                     T("Prüfschritt 1", "Audit check 1", "Comprobación 1", "Verifica 1", "Contrôle 1"),
                     T("Eine Prüfhandlung im Ablauf, als schwarze Raute.", "An audit procedure in the flow, as a black diamond.",
                       "Un procedimiento de auditoría en el flujo, como rombo negro.", "Una procedura di revisione nel flusso, come rombo nero.",
                       "Une procédure d'audit dans le flux, en losange noir."),
                     kw("Prüfung, Prüfschritt, Kontrolle, Raute, schwarz", "check, audit procedure, control, diamond, black",
                        "comprobación, control, rombo, negro", "verifica, controllo, rombo, nero", "contrôle, vérification, losange, noir"),
                     "Prüfschritt 1 (SH-035): eine schwarze Raute (Dark des Designs), Text darunter.",
                     T("Prüfung", "Check", "Comprobación", "Verifica", "Contrôle"), DIAMOND, True, True))
    ms.append(marker("check_2", "Audit check 2",
                     T("Prüfschritt 2", "Audit check 2", "Comprobación 2", "Verifica 2", "Contrôle 2"),
                     T("Eine Prüfhandlung im Ablauf, als schwarzes Quadrat.", "An audit procedure in the flow, as a black square.",
                       "Un procedimiento de auditoría en el flujo, como cuadrado negro.", "Una procedura di revisione nel flusso, come quadrato nero.",
                       "Une procédure d'audit dans le flux, en carré noir."),
                     kw("Prüfung, Prüfschritt, Kontrolle, Quadrat, schwarz", "check, audit procedure, control, square, black",
                        "comprobación, control, cuadrado, negro", "verifica, controllo, quadrato, nero", "contrôle, vérification, carré, noir"),
                     "Prüfschritt 2 (SH-035): ein schwarzes Quadrat (Dark des Designs), Text darunter.",
                     T("Prüfung", "Check", "Comprobación", "Verifica", "Contrôle"), RECT, True, False))
    ms.append(marker("compare_1", "Comparison 1",
                     T("Vergleich 1", "Comparison 1", "Comparación 1", "Confronto 1", "Comparaison 1"),
                     T("Ein Abgleich zweier Angaben, als hohle Raute.", "A comparison of two items, as a hollow diamond.",
                       "Una comparación de dos datos, como rombo hueco.", "Un confronto di due dati, come rombo vuoto.",
                       "Une comparaison de deux éléments, en losange creux."),
                     kw("Vergleich, Abgleich, Abstimmung, Raute", "comparison, reconciliation, match, diamond",
                        "comparación, conciliación, rombo", "confronto, riconciliazione, rombo", "comparaison, rapprochement, losange"),
                     "Vergleich 1 (SH-035): eine hohle Raute (Linie Dark, Fläche Light), Text darunter.",
                     T("Vergleich", "Comparison", "Comparación", "Confronto", "Comparaison"), DIAMOND, False, True))
    ms.append(marker("compare_2", "Comparison 2",
                     T("Vergleich 2", "Comparison 2", "Comparación 2", "Confronto 2", "Comparaison 2"),
                     T("Ein Abgleich zweier Angaben, als hohles Quadrat.", "A comparison of two items, as a hollow square.",
                       "Una comparación de dos datos, como cuadrado hueco.", "Un confronto di due dati, come quadrato vuoto.",
                       "Une comparaison de deux éléments, en carré creux."),
                     kw("Vergleich, Abgleich, Abstimmung, Quadrat", "comparison, reconciliation, match, square",
                        "comparación, conciliación, cuadrado", "confronto, riconciliazione, quadrato", "comparaison, rapprochement, carré"),
                     "Vergleich 2 (SH-035): ein hohles Quadrat (Linie Dark, Fläche Light), Text darunter.",
                     T("Vergleich", "Comparison", "Comparación", "Confronto", "Comparaison"), RECT, False, False))

    # --- events, references, title block, note
    ev = symbol(
        "event", "Event",
        T("Ereignis", "Event", "Evento", "Evento", "Événement"),
        T("Ein Ereignis, das den Ablauf auslöst oder abschließt.", "An event that starts or ends the flow.",
          "Un evento que inicia o termina el flujo.", "Un evento che avvia o conclude il flusso.",
          "Un événement qui déclenche ou termine le flux."),
        kw("Ereignis, Auslöser, Anlass, Stadion", "event, trigger, occasion, stadium", "evento, desencadenante",
           "evento, innesco", "événement, déclencheur"),
        "Ereignis (SH-035): eine Stadionform in Violett (Variantenfarbe 5, wie die Ereignisse der EPK).",
        T("Ereignis", "Event", "Evento", "Evento", "Événement"),
        [stadium()], size=(36, 18, 1.5, 0.75), txt=(0.17, 0, 0.83, 1))
    ev.cell("QuickStyleFillColor", "104").cell("QuickStyleLineColor", "104")
    ms.append(ev)
    dev = BM("divided_event", "Divided event",
             T("Geteiltes Ereignis", "Divided event", "Evento dividido", "Evento diviso", "Événement divisé"),
             T("Ein Ereignis mit einem Feld links, etwa für Datum oder Nummer; ein zweiter Klick wählt das Feld.",
               "An event with a field on the left, for instance for a date or number; a second click selects the field.",
               "Un evento con un campo a la izquierda, por ejemplo para fecha o número; un segundo clic selecciona el campo.",
               "Un evento con un campo a sinistra, ad esempio per data o numero; un secondo clic seleziona il campo.",
               "Un événement avec un champ à gauche, par exemple pour la date ou le numéro ; un second clic sélectionne le champ."),
             kw("Ereignis, geteilt, Datum, Nummer", "event, divided, date, number", "evento, dividido, fecha",
                "evento, diviso, data", "événement, divisé, date"),
             comment="Geteiltes Ereignis (SH-035): die Stadionform des Ereignisses, senkrecht geteilt (Fuge 1 mm); links ein Feld\n"
                     "mit eigenem Text.  Ein Klick wählt die Gruppe, ein zweiter das Feld.",
             text=T("Ereignis", "Event", "Evento", "Evento", "Événement"))
    bp.box(dev, 42, 18, 1.75, 0.75)
    dev.cells(TxtWidth="Width-User.X-User.R*0.4", TxtHeight="Height", TxtPinX="(User.X+Width-User.R*0.4)*0.5", TxtPinY="Height*0.5",
              TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", ObjType="1", ShapeSplit="1",
              QuickStyleFillColor="104", QuickStyleLineColor="104")
    dev.u("msvShapeCategories", q("Flowchart"))
    dev.u("R", "MIN(Height*0.5,Width*0.25)", None, "der Radius der Enden, die Lage der Fuge und ihre halbe Breite")
    dev.u("X", "MAX(User.R+5 mm,Width*0.3)", "MAX(User.R+0.2 in,Width*0.3)")
    dev.u("G", "0.5 mm", "0.02 in")
    left = Part("Field", text=T("Nr.", "No.", "N.º", "N.", "N°"))
    left.cells([("QuickStyleFillColor", "104"), ("QuickStyleLineColor", "104"),
                ("TxtPinX", "Sheet.1!User.X*0.5+Sheet.1!User.R*0.2"), ("TxtPinY", "Height*0.5"),
                ("TxtWidth", "Sheet.1!User.X-Sheet.1!User.R*0.4"), ("TxtHeight", "Height"),
                ("TxtLocPinX", "TxtWidth*0.5"), ("TxtLocPinY", "TxtHeight*0.5")])
    left.geom([moveto("Sheet.1!User.X-Sheet.1!User.G", "0"), lineto("Sheet.1!User.X-Sheet.1!User.G", "Height"),
               lineto("Sheet.1!User.R", "Height"), arcto("Sheet.1!User.R", "0", "Sheet.1!User.R"),
               lineto("Sheet.1!User.X-Sheet.1!User.G", "0")])
    right = Part("Body").cells([("QuickStyleFillColor", "104"), ("QuickStyleLineColor", "104")])
    right.geom([moveto("Sheet.1!User.X+Sheet.1!User.G", "0"), lineto("Width-Sheet.1!User.R", "0"),
                arcto("Width-Sheet.1!User.R", "Height", "Sheet.1!User.R"), lineto("Sheet.1!User.X+Sheet.1!User.G", "Height"),
                lineto("Sheet.1!User.X+Sheet.1!User.G", "0")])
    dev.add(right).add(left)
    dev.conn(bp.conn4())
    ms.append(dev)

    xr = symbol(
        "cross_reference", "Cross-reference",
        T("Querverweis", "Cross-reference", "Referencia cruzada", "Riferimento incrociato", "Renvoi"),
        T("Ein Verweis auf ein anderes Prüfungsdokument oder Arbeitspapier; die Nummer steht im Pfeil.",
          "A reference to another audit document or working paper; the number goes into the arrow.",
          "Una referencia a otro documento de auditoría o papel de trabajo; el número va en la flecha.",
          "Un rimando a un altro documento di revisione o carta di lavoro; il numero va nella freccia.",
          "Un renvoi vers un autre document d'audit ou papier de travail ; le numéro figure dans la flèche."),
        kw("Verweis, Querverweis, Referenz, Arbeitspapier, Pfeil", "reference, cross-reference, working paper, arrow",
           "referencia, papel de trabajo, flecha", "riferimento, carta di lavoro, freccia", "renvoi, référence, papier de travail, flèche"),
        "Querverweis (SH-035): ein Fünfeck als Pfeil nach rechts, die Nummer darin (eigene Darstellung).",
        T("A-1", "A-1", "A-1", "A-1", "A-1"),
        [PENTAGON_ARROW], size=(20, 10, 0.8, 0.4), txt=(0, 0, 0.8, 1),
        conn=[("Width*0.4", "0", 0, 1), ("Width", "Height*0.5", -1, 0), ("Width*0.4", "Height", 0, -1), ("0", "Height*0.5", 1, 0)])
    ms.append(xr)

    tb = BM("title_block", "Title block",
            T("Titelblock", "Title block", "Bloque de título", "Riquadro del titolo", "Cartouche"),
            T("Kopf eines Prüfablaufs: Titel, Prüfer, Datum und Blatt; die Felder füllen Sie per Klick in die Zeile.",
              "Head of an audit flow: title, auditor, date and sheet; click a row to fill it in.",
              "Cabecera de un flujo de auditoría: título, auditor, fecha y hoja; haga clic en una fila para rellenarla.",
              "Intestazione di un flusso di revisione: titolo, revisore, data e foglio; fai clic su una riga per compilarla.",
              "En-tête d'un flux d'audit : titre, auditeur, date et feuille ; cliquez sur une ligne pour la remplir."),
            kw("Titelblock, Kopf, Prüfer, Datum, Blatt, Titel", "title block, header, auditor, date, sheet, title",
               "bloque de título, auditor, fecha, hoja", "riquadro, revisore, data, foglio", "cartouche, auditeur, date, feuille"),
            comment="Titelblock (SH-035): vier Zeilen als Teile mit Fugen (Designs ohne Shape-Linien): Titel (fett), Prüfer und\n"
                    "Datum zum Ausfüllen, Blatt als Feld (Seitenzahl/Seitenanzahl).  Ein zweiter Klick wählt eine Zeile.")
    bp.box(tb, 70, 30, 2.75, 1.2)
    tb.cells(ObjType="4", DisplayMode="1")
    tb.u("G", "0.8 mm", "0.03 in", "die Fuge zwischen den Zeilen")
    rows = [("Title", T("Titel", "Title", "Título", "Titolo", "Titre"), 0.6, 1.0, True, None),
            ("Auditor", T("Prüfer:", "Auditor:", "Auditor:", "Revisore:", "Auditeur :"), 0.4, 0.6, False, None),
            ("Date", T("Datum:", "Date:", "Fecha:", "Data:", "Date :"), 0.2, 0.4, False, None),
            ("Sheet", T("Blatt: {fld 0}", "Sheet: {fld 0}", "Hoja: {fld 0}", "Foglio: {fld 0}", "Feuille : {fld 0}"), 0.0, 0.2, False,
             'PAGENUMBER()&"/"&PAGECOUNT()')]
    for name, text, y0, y1, bold, fld in rows:
        p = Part(name, text=text)
        top = "Height" if y1 == 1 else f"Height*{n(y1)}-Sheet.1!User.G*0.5"
        bot = "0" if y0 == 0 else f"Height*{n(y0)}+Sheet.1!User.G*0.5"
        p.cells([("TxtPinX", "Width*0.5"), ("TxtPinY", f"({bot}+{top})*0.5"), ("TxtWidth", "Width-2 mm"), ("TxtHeight", f"{top}-({bot})"),
                 ("TxtLocPinX", "TxtWidth*0.5"), ("TxtLocPinY", "TxtHeight*0.5")])
        if bold:
            p.raw("[Character]\nRow  Style = 1; Size = 11 pt")
        else:
            p.raw("[Paragraph]\nRow  HorzAlign = 0")
        if fld:
            p.fields([{"value": fld, "format": '"@"', "type": 0}])
        p.geom(bp.poly([("0", bot), ("Width", bot), ("Width", top), ("0", top)]))
        tb.add(p)
    ms.append(tb)

    note = BM("note", "Note",
              T("Notiz", "Note", "Nota", "Nota", "Note"),
              T("Ein Notizzettel für Anmerkungen der Prüfung.", "A note for remarks of the audit.", "Una nota para observaciones de la auditoría.",
                "Un foglietto per le osservazioni della revisione.", "Une note pour les remarques de l'audit."),
              kw("Notiz, Anmerkung, Zettel, Kommentar", "note, remark, sticky note, comment", "nota, observación, comentario",
                 "nota, osservazione, commento", "note, remarque, commentaire"),
              comment="Notiz (SH-035): ein Zettel mit Eselsohr oben rechts in Ocker (Variantenfarbe 3); das Eselsohr ist eine\n"
                      "eigene Fläche neben dem Zettel (Fuge), damit es auch in Designs ohne Shape-Linien zu sehen ist.",
              text=T("Notiz", "Note", "Nota", "Nota", "Note"))
    bp.box(note, 36, 24, 1.5, 1.0)
    note.cells(QuickStyleFillColor="102", QuickStyleLineColor="102")
    bp.text_block(note, 0.05, 0.05, 0.8, 0.95)
    note.cell("VerticalAlign", "0")
    note.raw("[Paragraph]\nRow  HorzAlign = 0")
    note.u("F", "MIN(6 mm,Height*0.4)", "MIN(0.24 in,Height*0.4)", "die Größe des Eselsohrs")
    note.geom(bp.poly([("0", "0"), ("Width", "0"), ("Width", "Height-User.F"), ("Width-User.F", "Height"), ("0", "Height")]))
    note.geom(bp.poly([("Width-User.F+0.8 mm", "Height-User.F+0.8 mm"), ("Width-0.4 mm", "Height-User.F+0.8 mm"),
                       ("Width-User.F+0.8 mm", "Height-0.4 mm")]), comment="das Eselsohr")
    note.conn(bp.conn4())
    ms.append(note)

    # --- storage media
    tape = symbol(
        "magnetic_tape", "Magnetic tape",
        T("Magnetband", "Magnetic tape", "Cinta magnética", "Nastro magnetico", "Bande magnétique"),
        T("Daten auf einem Band, sequenzieller Zugriff (ISO 5807).", "Data on a tape, sequential access (ISO 5807).",
          "Datos en una cinta, acceso secuencial (ISO 5807).", "Dati su un nastro, accesso sequenziale (ISO 5807).",
          "Données sur une bande, accès séquentiel (ISO 5807)."),
        kw("Band, Magnetband, sequenziell, Sicherung", "tape, magnetic tape, sequential, backup", "cinta, secuencial, copia",
           "nastro, sequenziale, backup", "bande, séquentiel, sauvegarde"),
        "Magnetband (SH-035): der Speicher mit sequenziellem Zugriff nach ISO 5807, ein Kreis mit waagrechter Tangente\n"
        "rechts unten; Kreis und Tangente sind ein Umriss (die Tangente ein schmaler Streifen, damit sie in Designs\n"
        "ohne Shape-Linien bleibt).",
        T("Band", "Tape", "Cinta", "Nastro", "Bande"),
        [[moveto("User.D*0.5", "0"), lineto("Width", "0"), lineto("Width", "User.T"), lineto("User.XC", "User.T"),
          earcto("User.D*0.5", "Height", "User.D", "Height*0.5", "0 deg", "User.D/Height"),
          earcto("User.D*0.5", "0", "0", "Height*0.5", "0 deg", "User.D/Height")]],
        size=(30, 24, 1.25, 1.0), txt=(0.1, 0.15, 0.7, 0.85),
        user=[("D", "MIN(Width,Height)", None, "der Durchmesser der Spule (links), die Dicke der Tangente, wo sie den Kreis verlässt"),
              ("T", "1.2 mm", "0.05 in"),
              ("XC", "User.D*0.5*(1+SQRT(1-(1-User.T/(Height*0.5))^2))")],
        conn=[("User.D*0.5", "0", 0, 1), ("User.D", "Height*0.5", -1, 0), ("User.D*0.5", "Height", 0, -1), ("0", "Height*0.5", 1, 0)])
    ms.append(tape)
    for k, (d35, cmt) in enumerate(((True, "Diskette 1 (SH-035): eine 3,5-Zoll-Diskette, die Ecke oben rechts abgeschrägt, oben der Schieber\n"
                                           "(Teil Ink), Text darunter.  Eigene Darstellung."),
                                    (False, "Diskette 2 (SH-035): eine 5,25-Zoll-Diskette mit Mittelloch und Indexloch (Löcher), Text\n"
                                            "darunter.  Eigene Darstellung.")), 1):
        dk = BM(f"disk_{k}", f"Floppy disk {k}",
                T(f"Diskette {k}", f"Floppy disk {k}", f"Disquete {k}", f"Floppy disk {k}", f"Disquette {k}"),
                T("Daten auf einer Diskette.", "Data on a floppy disk.", "Datos en un disquete.", "Dati su un floppy disk.",
                  "Données sur une disquette."),
                kw("Diskette, Datenträger, Speicher", "floppy disk, diskette, medium, storage", "disquete, soporte",
                   "floppy disk, dischetto, supporto", "disquette, support"),
                comment=cmt, text=T("Diskette", "Disk", "Disquete", "Dischetto", "Disquette"), line_style="Connector")
        bp.box(dk, 14, 14, 0.55, 0.55)
        bp.text_below(dk)
        dk.cells(QuickStyleLineMatrix="100", ObjType="1", SelectMode="0")
        dk.u("msvShapeCategories", q("Flowchart"))
        body = Part("Body")
        if d35:
            body.geom(bp.fpoly([(0, 0), (1, 0), (1, 0.88), (0.88, 1), (0, 1)]))
            body.geom(bp.fpoly([(0.18, 0.1), (0.82, 0.1), (0.82, 0.5), (0.18, 0.5)]), comment="das Etikett (Loch)")
            ink = Part("Ink").cells(bp.INK)
            ink.geom(bp.fpoly([(0.28, 0.66), (0.72, 0.66), (0.72, 1), (0.28, 1)]))
            dk.add(body).add(ink)
        else:
            body.geom(bp.fpoly([(0, 0), (1, 0), (1, 1), (0, 1)]))
            body.geom(bp.fpoly([(0.12, 0.8), (0.88, 0.8), (0.88, 0.92), (0.12, 0.92)]), comment="das Etikett (Loch)")
            body.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.15", "Height*0.15")], comment="das Mittelloch")
            body.geom([ellipse("Width*0.72", "Height*0.42", "Width*0.035", "Height*0.035")], comment="das Indexloch")
            body.geom(bp.fpoly([(0.44, 0.06), (0.56, 0.06), (0.56, 0.28), (0.44, 0.28)]), comment="das Leseloch")
            dk.add(body)
        dk.conn(bp.conn4())
        ms.append(dk)

    ms.append(bp.Copy("flowchart", "on_page_reference", "die Verbindungsstelle nach ISO 5807"))
    ms.append(bp.Copy("flowchart", "off_page_reference", "der Seitenverweis"))
    return ms


ORDER = ["marked_process", "decision", "marked_document", "in_out", "manual_operation", "terminator",
         "process", "document", "divided_process", "multiple_processes", "process_shadow", "lined_document",
         "multiple_documents", "manual_input", "display", "file", "data_transmission", "database", "stored_data",
         "magnetic_tape", "disk_1", "disk_2", "check_1", "check_2", "compare_1", "compare_2", "event", "divided_event",
         "cross_reference", "on_page_reference", "off_page_reference", "title_block", "note"]

HEAD = dict(stencil="Audit Diagram Shapes", file=FOLDER, category="business", quick=6,
            name=T("Auditdiagramm-Shapes", "Audit diagram shapes", "Formas de diagrama de auditoría",
                   "Forme per diagrammi di revisione", "Formes de diagramme d'audit"),
            comment="Auditdiagramm-Shapes (SH-035, JD36): Prüfabläufe mit den Grundsymbolen nach ISO 5807 (Normform, F2),\n"
                    "Prüfmarken im Kontextmenü, Prüf- und Vergleichszeichen, Titelblock und Notiz (eigene Darstellung).")


def main():
    by = {m.file: m for m in masters()}
    missing = [f for f in ORDER if f not in by] + [f for f in by if f not in ORDER]
    if missing:
        raise SystemExit(f"make_audit.py: ORDER und Master passen nicht: {missing}")
    bp.write(FOLDER, GEN, HEAD, [by[f] for f in ORDER])


if __name__ == "__main__":
    main()

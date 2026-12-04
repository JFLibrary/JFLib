#!/usr/bin/env python3
# make_title_blocks.py -- (JD31) writes the stencil stencils/title_blocks (SH-276 Titelblöcke; ISO 5457
# drawing sheets and frames, ISO 7200 title blocks).  Deterministic; run it after a change here and
# commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_title_blocks.py
#
# Title blocks and fields are sizes on paper (no master scale: on a plan of 1:50 they keep their size
# on paper).  Their values are text fields from the document's properties (Datei › Informationen ›
# Eigenschaften): TITLE(), CREATOR(), DOCLASTSAVE(), FILENAME() ..., the page's number and count and its
# scale (ThePage!DrawingScale / ThePage!PageScale), so they fill themselves.  A block is a group: the
# group draws the frame and the dividing lines, each field is a part with a small label (6 pt) over its
# value (9 pt).  The frame (ISO 5457) is as large as the page it lies on (pages_common/page.inc): the
# border 20 mm from the left edge (binding) and 10 mm from the others, 0.7 mm wide, centring marks in
# the middle of each side.
#
# Values no property holds (revision index, status, language, department, the entries of a revision)
# are placeholder texts in five languages: a label part (6 pt, the top 3 mm of the field) over a value
# part the user types into (its area is fully transparent, so a click hits it).  Tables (revision
# block, parts list, section overview, text columns) take their number of rows from the shape data
# (Prop.Rows): the height is header + rows x 6 mm (GUARD(User.HH+User.N*User.RH); the row heights and
# the label strip User.LH are constants, which the app and Visio scale with the shape on a page of
# another scale, while a length inside a formula would stay drawing units), rows above the number are NoShow / HideText
# and lie on the last shown one; their thin rules (0.35 mm, ISO 7200) are a part of their own.  Tables
# that sit on a title block (revision block, parts list) have their header at the bottom and grow
# upwards (LocPinY 0), the others grow downwards (LocPinY = Height).  The zone frames (ISO 5457) divide
# the border into fields: Prop.Zones fields along the long side (an even number), the short side the
# even number that gives fields about as long (2 x INTUP); numbers along the top and bottom, capital
# letters (without I and O) down the left and right, each a text part, all lengths in paper mm
# (User.JFD_Unit).

from plans_common import Master, write_stencil, LANGS, q, n, mm, inch, moveto, lineto, ellipse, rect, poly, seg

GEN = "make_title_blocks.py"


def kw(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


DATE = {"unit": "date", "type": 5, "format": q("ddddd")}

# the value fields: (key, label, value formula, field options)
FIELDS = {
    "title": (kw("Titel", "Title", "Título", "Titolo", "Titre"), "TITLE()", {}),
    "creator": (kw("Erstellt von", "Created by", "Creado por", "Creato da", "Créé par"), "CREATOR()", {}),
    "date": (kw("Datum", "Date", "Fecha", "Data", "Date"), "DOCLASTSAVE()", {"unit": "date", "type": 5, "format": q("ddddd")}),
    "scale": (kw("Maßstab", "Scale", "Escala", "Scala", "Échelle"),
              "ThePage!DrawingScale/ThePage!PageScale", {"type": 2, "format": q('"1:"0.##')}),
    "sheet": (kw("Blatt", "Sheet", "Hoja", "Foglio", "Feuille"), 'PAGENUMBER()&"/"&PAGECOUNT()', {}),
    "number": (kw("Sachnummer", "Identification number", "Número de identificación", "Numero di identificazione",
                  "Numéro d'identification"), "SUBJECT()", {}),
    "owner": (kw("Eigentümer", "Legal owner", "Propietario", "Proprietario", "Propriétaire"), "COMPANY()", {}),
    "file": (kw("Dateiname", "File name", "Nombre de archivo", "Nome file", "Nom de fichier"), "FILENAME()", {}),
    # the date the drawing was made (stays) and the date of its last revision (the last save)
    "created": (kw("Datum", "Date", "Fecha", "Data", "Date"), "DOCCREATION()", DATE),
    "revised": (kw("Überarbeitet", "Revised", "Revisado", "Revisionato", "Révisé"), "DOCLASTSAVE()", DATE),
    "issued": (kw("Ausgabedatum", "Date of issue", "Fecha de emisión", "Data di emissione", "Date d'émission"), "DOCLASTSAVE()", DATE),
    "description": (kw("Beschreibung", "Description", "Descripción", "Descrizione", "Description"), "DESCRIPTION()", {}),
    "path": (kw("Datei/Pfad", "File/path", "Archivo/ruta", "File/percorso", "Fichier/chemin"), "DIRECTORY()&FILENAME()", {}),
    "approver": (kw("Genehmigt von", "Approved by", "Aprobado por", "Approvato da", "Approuvé par"), "MANAGER()", {}),
    "doctype": (kw("Dokumentart", "Document type", "Tipo de documento", "Tipo di documento", "Type de document"), "CATEGORY()", {}),
}

NN = {l: "N. N." for l in LANGS}

# the placeholder fields: (label, placeholder value), both in five languages
PLACEHOLDERS = {
    "rev": (kw("Änderungsindex", "Revision index", "Índice de revisión", "Indice di revisione", "Indice de révision"),
            {l: "A" for l in LANGS}),
    "status": (kw("Dokumentstatus", "Document status", "Estado del documento", "Stato del documento", "Statut du document"),
               kw("In Bearbeitung", "In preparation", "En preparación", "In preparazione", "En préparation")),
    "lang": (kw("Sprache", "Language", "Idioma", "Lingua", "Langue"), kw("de", "en", "es", "it", "fr")),
    "dept": (kw("Abteilung", "Responsible department", "Departamento", "Reparto", "Service"),
             kw("Konstruktion", "Engineering", "Ingeniería", "Ufficio tecnico", "Bureau d'études")),
    "index": (kw("Index", "Index", "Índice", "Indice", "Indice"), {l: "A" for l in LANGS}),
    "change": (kw("Änderung", "Change", "Modificación", "Modifica", "Modification"),
               kw("Beschreibung der Änderung", "Description of the change", "Descripción de la modificación",
                  "Descrizione della modifica", "Description de la modification")),
    "rdate": (kw("Datum", "Date", "Fecha", "Data", "Date"), kw("JJJJ-MM-TT", "YYYY-MM-DD", "AAAA-MM-DD", "AAAA-MM-GG", "AAAA-MM-JJ")),
    "name": (kw("Name", "Name", "Nombre", "Nome", "Nom"), NN),
    "approved": (kw("Genehmigt", "Approved", "Aprobado", "Approvato", "Approuvé"), NN),
    "label": (kw("Bezeichnung", "Label", "Etiqueta", "Etichetta", "Libellé"), kw("Text", "Text", "Texto", "Testo", "Texte")),
}


def field_part(name, key, x0, y0, x1, y1, size="9 pt"):
    """a field of a block: its box in fractions of the group, the label over the value"""
    label, value, opts = FIELDS[key]
    s = "".join(f"text.{l}: {label[l]}\\n{{cp 1}}{{fld 0}}\n" for l in LANGS)
    s += "\n[Shape]\n"
    s += f"Width = GUARD(Sheet.1!Width*{n(x1 - x0)})\nHeight = GUARD(Sheet.1!Height*{n(y1 - y0)})\n"
    s += f"PinX = GUARD(Sheet.1!Width*{n((x0 + x1) / 2)})\nPinY = GUARD(Sheet.1!Height*{n((y0 + y1) / 2)})\n"
    s += "LocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\n"
    s += "VerticalAlign = 0\nLeftMargin = 1 mm\nLeftMargin.us = 0.04 in\nTopMargin = 0.5 mm\nTopMargin.us = 0.02 in\n"
    s += "QuickStyleFontMatrix = 1" + chr(10) + "QuickStyleVariation = 2" + chr(10)
    s += "RightMargin = 0.5 mm\nRightMargin.us = 0.02 in\nBottomMargin = 0 mm\nFillPattern = 0\nLinePattern = 0\n"
    s += f"\n[Character]\nRow  Size = 6 pt\nRow  Size = {size}\n"
    s += "\n[Paragraph]\nRow  HorzAlign = 0\n"
    f = f"Row  Value = {value}"
    if "unit" in opts:
        f += f"; Unit = {opts['unit']}"
    f += f"; Format = {opts.get('format', q('@'))}; Type = {opts.get('type', 0)}"
    s += "\n[Field]\n" + f + "\n"
    return name, s


def block(file, name_u, names, prompts, keywords, comment, w_mm, h_mm, cols, rows_lines):
    """a title block: a group w x h mm whose parts are fields (key, x0, y0, x1, y1 in fractions);
    rows_lines: the dividing lines as fraction segments"""
    m = Master(file, name_u, names, prompts, keywords, comment=comment)
    m.cells(Width=(f"{n(w_mm)} mm", f"{n(w_mm / 25.4)} in"), Height=(f"{n(h_mm)} mm", f"{n(h_mm / 25.4)} in"),
            FillForegnd="THEMEGUARD(THEMEVAL(\"Light\"))", FillPattern="1", LineWeight="0.7 mm", LineWeight_us=None)
    m.shape = [c for c in m.shape if c[0] != "LineWeight_us"]
    m.cell("SelectMode", "1")
    # the group's frame behind its fields (Visio's default 2 draws its fill over them)
    m.cell("DisplayMode", "1")
    m.cell("QuickStyleLineMatrix", "2")
    m.cell("QuickStyleLineColor", "106")
    m.cell("QuickStyleType", "3")
    m.geom(rect("0", "0", "Width", "Height"), comment="Rahmen des Schriftfelds (0,7 mm, ISO 7200)")
    rows = []
    for (x0, y0, x1, y1) in rows_lines:
        rows += seg(f"Width*{n(x0)}", f"Height*{n(y0)}", f"Width*{n(x1)}", f"Height*{n(y1)}")
    m.geom(rows, nofill=True, comment="Teilungslinien")
    for i, (key, x0, y0, x1, y1) in enumerate(cols):
        name, text = field_part(f"{key.capitalize()}", key, x0, y0, x1, y1)
        m.part(name, text)
    return m


# ------------------------------------------------------------------------------- parts of the new blocks

LOCPIN = "LocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\n"
TEXT_DARK = "QuickStyleFontMatrix = 1\nQuickStyleVariation = 2\n"
# a part that only shows its text
NO_AREA = "FillPattern = 0\nLinePattern = 0\n"
# a part the user types into: a fully transparent area, so a click hits it (like the rows of JD29)
HIT = "FillForegndTrans = 100%\nFillBkgndTrans = 100%\nLinePattern = 0\nShdwPattern = 0\n"


def cl(name, metric, us=None):
    """a cell line of a part (and its US line)"""
    s = f"{name} = {metric}\n"
    if us is not None:
        s += f"{name}.us = {us}\n"
    return s


def text_lines(t):
    return "".join(f"text.{l}: {t[l]}\n" for l in LANGS) if t else ""


def margins(valign, top=("0.5 mm", "0.02 in")):
    return (cl("VerticalAlign", valign) + cl("LeftMargin", "1 mm", "0.04 in") + cl("TopMargin", *top)
            + cl("RightMargin", "0.5 mm", "0.02 in") + cl("BottomMargin", "0 mm") + TEXT_DARK)


def char_para(size, bold=False, align=0):
    return (f"\n[Character]\nRow  Size = {size}" + ("; Style = 1" if bold else "") + "\n"
            + f"\n[Paragraph]\nRow  HorzAlign = {align}\n")


def hit_geom(noshow=None):
    s = "\n[Geometry]\nNoLine = TRUE\n"
    if noshow:
        s += f"NoShow = {noshow}\n"
    return s + "".join(rect("0", "0", "Width", "Height"))


def frac_place(x0, y0, x1, y1):
    """size and place of a part in fractions of the group"""
    return (cl("Width", f"GUARD(Sheet.1!Width*{n(x1 - x0)})") + cl("Height", f"GUARD(Sheet.1!Height*{n(y1 - y0)})")
            + cl("PinX", f"GUARD(Sheet.1!Width*{n((x0 + x1) / 2)})") + cl("PinY", f"GUARD(Sheet.1!Height*{n((y0 + y1) / 2)})")
            + LOCPIN)


def label_over_value(m, key, x0, y0, x1, y1, size="9 pt"):
    """a placeholder field: the label part in the top strip of the field (User.LH of the group, 3 mm),
    the value part below it"""
    label, value = PLACEHOLDERS[key]
    w, cx, h = n(x1 - x0), n((x0 + x1) / 2), n(y1 - y0)
    s = text_lines(label) + "\n[Shape]\n"
    s += cl("Width", f"GUARD(Sheet.1!Width*{w})") + cl("Height", "GUARD(Sheet.1!User.LH)") + cl("PinX", f"GUARD(Sheet.1!Width*{cx})")
    s += cl("PinY", f"GUARD(Sheet.1!Height*{n(y1)}-Sheet.1!User.LH*0.5)") + LOCPIN
    s += margins(0) + NO_AREA + char_para("6 pt")
    m.part(f"{key.capitalize()}Label", s)
    s = text_lines(value) + "\n[Shape]\n"
    s += cl("Width", f"GUARD(Sheet.1!Width*{w})") + cl("Height", f"GUARD(Sheet.1!Height*{h}-Sheet.1!User.LH)")
    s += cl("PinX", f"GUARD(Sheet.1!Width*{cx})") + cl("PinY", f"GUARD(Sheet.1!Height*{n(y0)}+(Sheet.1!Height*{h}-Sheet.1!User.LH)*0.5)")
    s += LOCPIN + margins(0, ("0 mm", None)) + HIT + char_para(size) + hit_geom()
    m.part(key.capitalize(), s)


def mixed(file, name_u, names, prompts, keywords, comment, w_mm, h_mm, cells, lines):
    """a block of fields ('f', key, x0, y0, x1, y1[, size]) and placeholders ('t', key, ...)"""
    m = block(file, name_u, names, prompts, keywords, comment, w_mm, h_mm, [], lines)
    if any(c[0] == "t" for c in cells):
        # a constant length: on a page of another scale the app (and Visio) scale it with the block
        m.user([("LH", "3 mm", "0.12 in", "Höhe des Beschriftungsstreifens über einem Platzhalter")])
    for c in cells:
        kind, key, x0, y0, x1, y1 = c[:6]
        size = c[6] if len(c) > 6 else "9 pt"
        if kind == "f":
            m.part(*field_part(key.capitalize(), key, x0, y0, x1, y1, size))
        else:
            label_over_value(m, key, x0, y0, x1, y1, size)
    return m


# ------------------------------------------------------------------------------- the accepted masters

def title_block_small():
    # 180 x 27 mm: top row Title | Number, bottom row Created by | Date | Scale | Sheet
    cols = [("title", 0, 0.5, 0.72, 1), ("number", 0.72, 0.5, 1, 1),
            ("creator", 0, 0, 0.36, 0.5), ("date", 0.36, 0, 0.58, 0.5), ("scale", 0.58, 0, 0.8, 0.5), ("sheet", 0.8, 0, 1, 0.5)]
    lines = [(0, 0.5, 1, 0.5), (0.72, 0.5, 0.72, 1), (0.36, 0, 0.36, 0.5), (0.58, 0, 0.58, 0.5), (0.8, 0, 0.8, 0.5)]
    return block("title_block_small", "Title block small",
                 kw("Titelblock klein", "Title block small", "Cuadro de rotulación pequeño", "Cartiglio piccolo", "Cartouche petit"),
                 kw("Schriftfeld nach ISO 7200 (180 mm breit); die Felder zeigen die Dokumenteigenschaften, Seite und Maßstab.",
                    "Title block after ISO 7200 (180 mm wide); its fields show the document properties, page and scale.",
                    "Cuadro de rotulación según ISO 7200 (180 mm); los campos muestran las propiedades del documento, la página y la escala.",
                    "Cartiglio secondo ISO 7200 (180 mm); i campi mostrano le proprietà del documento, la pagina e la scala.",
                    "Cartouche selon ISO 7200 (180 mm) ; les champs affichent les propriétés du document, la page et l'échelle."),
                 kw("Titelblock, Schriftfeld, Zeichnungskopf, ISO 7200, Plankopf", "title block, drawing header, ISO 7200",
                    "cuadro de rotulación, cajetín, ISO 7200", "cartiglio, intestazione, ISO 7200", "cartouche, ISO 7200"),
                 "Titelblock klein (SH-276, ISO 7200): 180 x 27 mm, sechs Felder.", 180, 27, cols, lines)


def scale_field():
    cols = [("scale", 0, 0, 1, 1)]
    return block("scale_field", "Scale",
                 kw("Maßstab", "Scale", "Escala", "Scala", "Échelle"),
                 kw("Einzelfeld mit dem Maßstab der Seite.", "Single field with the page's scale.", "Campo con la escala de la página.",
                    "Campo con la scala della pagina.", "Champ avec l'échelle de la page."),
                 kw("Maßstab, Feld, Schriftfeld, Titelblock", "scale, field, title block", "escala, campo, cajetín",
                    "scala, campo, cartiglio", "échelle, champ, cartouche"),
                 "Maßstab (SH-276): Einzelfeld 35 x 9 mm.", 35, 9, cols, [])


def frame():
    m = Master("frame", "Frame",
               kw("Rahmen", "Frame", "Marco", "Cornice", "Cadre"),
               kw("Zeichnungsrahmen nach ISO 5457: Abstand links 20 mm (Heftrand), sonst 10 mm, Mittenmarken; folgt der Seitengröße.",
                  "Drawing frame after ISO 5457: 20 mm from the left (binding), 10 mm elsewhere, centring marks; follows the page size.",
                  "Marco de dibujo según ISO 5457: 20 mm a la izquierda (encuadernación), 10 mm en los demás lados, marcas de centrado.",
                  "Cornice secondo ISO 5457: 20 mm a sinistra (rilegatura), 10 mm sugli altri lati, segni di centratura.",
                  "Cadre selon ISO 5457 : 20 mm à gauche (reliure), 10 mm ailleurs, repères de centrage ; suit la taille de la page."),
               kw("Rahmen, Zeichnungsrahmen, Blattrand, ISO 5457, Plan", "frame, border, drawing sheet, ISO 5457",
                  "marco, borde, hoja de dibujo, ISO 5457", "cornice, bordo, foglio, ISO 5457", "cadre, bordure, feuille, ISO 5457"),
               comment="Rahmen (SH-276, ISO 5457): so groß wie die Seite (pages_common/page.inc, gesperrt), Rahmenlinie 0,7 mm,\n"
                       "Mittenmarken vom Blattrand bis 5 mm in den Zeichenbereich.",
               include="../pages_common/page.inc", line_style="Connector", fill_style="Normal", text_style="Normal")
    m.size = ("297 mm x 210 mm", "11 in x 8.5 in")
    u = "User.JFD_Unit"
    m.cells(LineWeight="0.7 mm", QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="106", FillPattern="0")
    m.cell("LineWeight", "0.7 mm", "0.028 in")
    m.shape = [c for c in m.shape if not (c[0] == "LineWeight" and c[2] is None)]
    m.geom(rect(f"20*{u}", f"10*{u}", f"Width-10*{u}", f"Height-10*{u}"), nofill=True, comment="Rahmenlinie")
    marks = (seg("Width*0.5", "0", "Width*0.5", f"15*{u}") + seg("Width*0.5", "Height", "Width*0.5", f"Height-15*{u}")
             + seg(f"5*{u}", "Height*0.5", f"25*{u}", "Height*0.5") + seg("Width", "Height*0.5", f"Width-15*{u}", "Height*0.5"))
    m.geom(marks, nofill=True, comment="Mittenmarken")
    return m


def projection():
    m = Master("projection", "Projection method",
               kw("Projektionsmethode", "Projection method", "Método de proyección", "Metodo di proiezione", "Méthode de projection"),
               kw("Symbol der Projektionsmethode nach ISO 5456-2: Projektionsmethode 1 (Europa); Methode 3 in den Shape-Daten.",
                  "Projection method symbol after ISO 5456-2: first angle (Europe); third angle in the shape data.",
                  "Símbolo del método de proyección según ISO 5456-2: primer diedro; tercer diedro en los datos de la forma.",
                  "Simbolo del metodo di proiezione secondo ISO 5456-2: primo diedro; terzo diedro nei dati della forma.",
                  "Symbole de la méthode de projection selon ISO 5456-2 : premier dièdre ; troisième dièdre dans les données."),
               kw("Projektion, Projektionsmethode, Kegelstumpf, ISO 5456, Ansicht", "projection, first angle, third angle, ISO 5456",
                  "proyección, diedro, ISO 5456", "proiezione, diedro, ISO 5456", "projection, dièdre, ISO 5456"),
               comment="Projektionsmethode (SH-276, ISO 5456-2): Kegelstumpf in der Seitenansicht und als zwei Kreise;\n"
                       "Methode 1: Kreise rechts, das große Ende des Kegels zu ihnen; Methode 3 (Prop.Third): Kreise links.",
               line_style="Connector", fill_style="Normal", text_style="Normal")
    m.cells(Width=("26 mm", "1 in"), Height=("10 mm", "0.4 in"), QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100")
    m.props([{"name": "Third", "label": kw("Methode 3", "Third angle", "Tercer diedro", "Terzo diedro", "Troisième dièdre"),
              "prompt": kw("Ja: Projektionsmethode 3 (USA)", "Yes: third angle projection (USA)", "Sí: tercer diedro (EE. UU.)",
                           "Sì: terzo diedro (USA)", "Oui : troisième dièdre (États-Unis)"),
              "type": 3, "value": "FALSE", "value_us": "TRUE"}])
    m.user([("C", "IF(Prop.Third,Width*0.19,Width*0.81)", None, "Mitte der Kreise"),
            ("T0", "IF(Prop.Third,Width*0.45,0)", None, "die Seitenansicht: von T0 bis T1, das kleine Ende links"),
            ("T1", "IF(Prop.Third,Width,Width*0.55)")])
    m.geom(poly([("User.T0", "Height*0.32"), ("User.T1", "0"), ("User.T1", "Height"), ("User.T0", "Height*0.68")]), nofill=True,
           comment="Kegelstumpf von der Seite")
    m.geom([ellipse("User.C", "Height*0.5", "Height*0.5", "Height*0.5")], nofill=True, comment="großer Kreis")
    m.geom([ellipse("User.C", "Height*0.5", "Height*0.18", "Height*0.18")], nofill=True, comment="kleiner Kreis")
    m.geom(seg("User.T0-Width*0.03", "Height*0.5", "User.T1+Width*0.03", "Height*0.5")
           + seg("User.C-Height*0.6", "Height*0.5", "User.C+Height*0.6", "Height*0.5")
           + seg("User.C", "-Height*0.1", "User.C", "Height*1.1"), nofill=True, comment="Mittellinien")
    return m


# ------------------------------------------------------------------------------- zones (ISO 5457)

LETTERS = "ABCDEFGHJKLMNPQRSTUVWXYZ"
ZMAX = 16


def zone_label(t, x, y, hide):
    u = "Sheet.1!User.JFD_Unit"
    s = text_lines({l: t for l in LANGS}) + "\n[Shape]\n"
    s += cl("Width", f"GUARD(8*{u})") + cl("Height", f"GUARD(5*{u})") + cl("PinX", x) + cl("PinY", y) + LOCPIN
    s += f"HideText = {hide}\nVerticalAlign = 1\nLeftMargin = 0 mm\nRightMargin = 0 mm\nTopMargin = 0 mm\nBottomMargin = 0 mm\n"
    s += TEXT_DARK + NO_AREA + char_para("10 pt", align=1)
    return s


def zones(count):
    m = Master(f"zones_{count}", f"Zones - {count}",
               kw(f"Zonen - {count}", f"Zones - {count}", f"Zonas - {count}", f"Zone - {count}", f"Zones - {count}"),
               kw(f"Zeichnungsrahmen nach ISO 5457 mit Feldeinteilung, {count} Felder entlang der langen Seite; die Zahl steht in den Shape-Daten.",
                  f"Drawing frame after ISO 5457 with a grid reference system, {count} zones along the long side; the number is in the shape data.",
                  f"Marco de dibujo según ISO 5457 con cuadrícula de referencia, {count} zonas en el lado largo; el número está en los datos de la forma.",
                  f"Cornice secondo ISO 5457 con griglia di riferimento, {count} zone sul lato lungo; il numero è nei dati della forma.",
                  f"Cadre selon ISO 5457 avec quadrillage de repérage, {count} zones sur le grand côté ; le nombre est dans les données de la forme."),
               kw(f"Zonen - {count}, Feldeinteilung, Rahmen, Zeichnungsrahmen, Planquadrat, ISO 5457",
                  "zones, grid reference, frame, border, drawing sheet, ISO 5457",
                  "zonas, cuadrícula de referencia, marco, hoja de dibujo, ISO 5457",
                  "zone, griglia di riferimento, cornice, foglio, ISO 5457",
                  "zones, quadrillage, cadre, bordure, feuille, ISO 5457"),
               comment=f"Zonen - {count} (SH-276, ISO 5457): der Rahmen (wie Rahmen, Seitengröße, gesperrt) und die Feldeinteilung\n"
                       "im Rand (Teil Grid, 0,35 mm): Teilstriche zwischen Rahmen und einer Linie 5 mm außerhalb, die Teilung\n"
                       "beginnt an den Mittenmarken (gerade Zahl).  Prop.Zones Felder entlang der langen Seite (2 bis 16), die\n"
                       "kurze Seite gerade und so, dass die Felder höchstens so lang sind; Ziffern oben und unten von links,\n"
                       "Buchstaben links und rechts von oben (ohne I und O), 10 pt.",
               include="../pages_common/page.inc", line_style="Connector", fill_style="Normal", text_style="Normal")
    m.size = ("297 mm x 210 mm", "11 in x 8.5 in")
    u = "User.JFD_Unit"
    m.cells(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="106", FillPattern="0", SelectMode="0")
    m.cell("LineWeight", "0.7 mm", "0.028 in")
    m.props([{"name": "Zones", "label": kw("Felder (lange Seite)", "Zones (long side)", "Zonas (lado largo)", "Zone (lato lungo)",
                                           "Zones (grand côté)"),
              "prompt": kw("Anzahl der Felder entlang der langen Seite (gerade, 2 bis 16)",
                           "Number of zones along the long side (even, 2 to 16)",
                           "Número de zonas en el lado largo (par, de 2 a 16)",
                           "Numero di zone sul lato lungo (pari, da 2 a 16)",
                           "Nombre de zones sur le grand côté (pair, de 2 à 16)"),
              "type": 2, "format": q("0"), "value": str(count)}])
    m.user([("N", "2*INT(MAX(2,MIN(16,Prop.Zones))/2)", None, "Felder entlang der langen Seite, gerade, 2 bis 16"),
            ("R", f"MIN(Width-30*{u},Height-20*{u})/MAX(Width-30*{u},Height-20*{u})", None,
             "kurze zu langer Seite des Zeichenbereichs"),
            ("M", "MAX(2,MIN(12,2*INTUP(User.N*User.R/2)))", None, "Felder entlang der kurzen Seite"),
            ("Nc", "IF(Width>=Height,User.N,User.M)", None, "Felder waagerecht (Ziffern) und senkrecht (Buchstaben)"),
            ("Nr", "IF(Width>=Height,User.M,User.N)")])
    m.geom(rect(f"20*{u}", f"10*{u}", f"Width-10*{u}", f"Height-10*{u}"), nofill=True, comment="Rahmenlinie")
    marks = (seg("Width*0.5", "0", "Width*0.5", f"15*{u}") + seg("Width*0.5", "Height", "Width*0.5", f"Height-15*{u}")
             + seg(f"5*{u}", "Height*0.5", f"25*{u}", "Height*0.5") + seg("Width", "Height*0.5", f"Width-15*{u}", "Height*0.5"))
    m.geom(marks, nofill=True, comment="Mittenmarken")
    # the grid: thin lines of their own (0.35 mm), as large as the group
    U = "Sheet.1!User.JFD_Unit"
    s = "\n[Shape]\nFillPattern = 0\n" + cl("LineWeight", "0.35 mm", "0.014 in")
    s += "QuickStyleType = 3\nQuickStyleLineMatrix = 2\nQuickStyleLineColor = 106\nBeginArrow = 0\nEndArrow = 0\n"
    s += "\n# Rand der Feldeinteilung, 5 mm außerhalb des Rahmens\n[Geometry]\nNoFill = TRUE\n"
    s += "".join(rect(f"15*{U}", f"5*{U}", f"Width-5*{U}", f"Height-5*{U}"))
    for i in range(1, ZMAX):
        x = f"20*{U}+(Width-30*{U})*{i}/Sheet.1!User.Nc"
        s += ("\n# Teilstriche oben und unten\n" if i == 1 else "\n") + f"[Geometry]\nNoFill = TRUE\nNoShow = Sheet.1!User.Nc<={i}\n"
        s += "".join(seg(x, f"Height-10*{U}", x, f"Height-5*{U}") + seg(x, f"5*{U}", x, f"10*{U}"))
    for j in range(1, ZMAX):
        y = f"Height-10*{U}-(Height-20*{U})*{j}/Sheet.1!User.Nr"
        s += ("\n# Teilstriche links und rechts\n" if j == 1 else "\n") + f"[Geometry]\nNoFill = TRUE\nNoShow = Sheet.1!User.Nr<={j}\n"
        s += "".join(seg(f"15*{U}", y, f"20*{U}", y) + seg(f"Width-10*{U}", y, f"Width-5*{U}", y))
    m.part("Grid", s)
    for i in range(ZMAX):
        x = f"GUARD(20*{U}+(Sheet.1!Width-30*{U})*(MIN({i},Sheet.1!User.Nc-1)+0.5)/Sheet.1!User.Nc)"
        for side, y in (("Top", f"GUARD(Sheet.1!Height-7.5*{U})"), ("Bottom", f"GUARD(7.5*{U})")):
            m.part(f"Num{side}{i + 1}", zone_label(str(i + 1), x, y, f"Sheet.1!User.Nc<{i + 1}"))
    for j in range(ZMAX):
        y = f"GUARD(Sheet.1!Height-10*{U}-(Sheet.1!Height-20*{U})*(MIN({j},Sheet.1!User.Nr-1)+0.5)/Sheet.1!User.Nr)"
        for side, x in (("Left", f"GUARD(17.5*{U})"), ("Right", f"GUARD(Sheet.1!Width-7.5*{U})")):
            m.part(f"Letter{side}{j + 1}", zone_label(LETTERS[j], x, y, f"Sheet.1!User.Nr<{j + 1}"))
    return m


# ------------------------------------------------------------------------------- tables

ROWS_LABEL = kw("Zeilen", "Rows", "Filas", "Righe", "Lignes")


def table(file, name_u, names, prompts, keywords, comment, w, cols, head_top, rows, rows_max, head_text=None):
    """a table w = (mm, in) wide: a header row and Prop.Rows rows of 6 mm (US 0.25 in); cols:
    (x0, x1, label) in fractions of the width; head_top: the header at the top (grows downwards),
    else at the bottom (grows upwards); head_text: the header is one editable placeholder"""
    m = Master(file, name_u, names, prompts, keywords, comment=comment)
    m.cells(Width=(mm(w[0]), inch(w[1])), Height="GUARD(User.HH+User.N*User.RH)")
    if head_top:
        m.cells(LocPinY="Height", PinY=(mm(6 + 6 * rows), inch(0.25 + 0.25 * rows)))
    else:
        m.cells(LocPinY="0 mm", PinY="0 mm")
    m.cells(FillForegnd="THEMEGUARD(THEMEVAL(\"Light\"))", FillPattern="1", LineWeight="0.7 mm", SelectMode="1", DisplayMode="1",
            QuickStyleLineMatrix="2", QuickStyleLineColor="106", QuickStyleType="3")
    m.user([("N", f"INT(MAX(1,MIN({rows_max},Prop.Rows)))", None, f"Zeilen, 1 bis {rows_max}"),
            ("HH", "6 mm", "0.25 in", "Höhe der Kopfzeile und einer Zeile: Konstanten, die die App (und Visio) auf einer Seite\n"
             "# anderen Maßstabs mit dem Shape umrechnen (Achterregel), Height folgt"), ("RH", "6 mm", "0.25 in")])
    m.props([{"name": "Rows", "label": ROWS_LABEL,
              "prompt": kw(f"Anzahl der Zeilen (1 bis {rows_max})", f"Number of rows (1 to {rows_max})", f"Número de filas (1 a {rows_max})",
                           f"Numero di righe (da 1 a {rows_max})", f"Nombre de lignes (1 à {rows_max})"),
              "type": 2, "format": q("0"), "value": str(rows)}])
    m.geom(rect("0", "0", "Width", "Height"), comment="Rahmen (0,7 mm wie das Schriftfeld)")
    # the rules: header line, columns, rows (0.35 mm)
    hl = "Height-Sheet.1!User.HH" if head_top else "Sheet.1!User.HH"
    s = "\n[Shape]\nFillPattern = 0\n" + cl("LineWeight", "0.35 mm", "0.014 in")
    s += "QuickStyleType = 3\nQuickStyleLineMatrix = 2\nQuickStyleLineColor = 106\nBeginArrow = 0\nEndArrow = 0\n"
    rows_ = seg("0", hl, "Width", hl)
    for (x0, x1, _) in cols[:-1]:
        rows_ += seg(f"Width*{n(x1)}", "0", f"Width*{n(x1)}", "Height")
    s += "\n# Kopflinie und Spalten\n[Geometry]\nNoFill = TRUE\n" + "".join(rows_)
    for k in range(1, rows_max):
        y = f"{hl}-{k}*Sheet.1!User.RH" if head_top else f"{hl}+{k}*Sheet.1!User.RH"
        s += ("\n# Zeilenlinien, über der Zeilenzahl ausgeblendet\n" if k == 1 else "\n")
        s += f"[Geometry]\nNoFill = TRUE\nNoShow = Sheet.1!User.N<={k}\n" + "".join(seg("0", y, "Width", y))
    m.part("Rules", s)
    # the header
    hy = "GUARD(Sheet.1!Height-Sheet.1!User.HH*0.5)" if head_top else "GUARD(Sheet.1!User.HH*0.5)"
    for c, (x0, x1, label) in enumerate(cols):
        s = text_lines(head_text or label) + "\n[Shape]\n"
        s += cl("Width", f"GUARD(Sheet.1!Width*{n(x1 - x0)})") + cl("Height", "GUARD(Sheet.1!User.HH)")
        s += cl("PinX", f"GUARD(Sheet.1!Width*{n((x0 + x1) / 2)})") + cl("PinY", hy) + LOCPIN
        s += margins(1, ("0 mm", None))
        s += (HIT + char_para("8 pt", bold=True) + hit_geom()) if head_text else (NO_AREA + char_para("7 pt", bold=True))
        m.part(f"Head{c + 1}", s)
    # the rows: empty cells to type into
    for k in range(1, rows_max + 1):
        kk = f"(MIN({k},Sheet.1!User.N)-0.5)*Sheet.1!User.RH"
        py = f"GUARD(Sheet.1!Height-Sheet.1!User.HH-{kk})" if head_top else f"GUARD(Sheet.1!User.HH+{kk})"
        for c, (x0, x1, _) in enumerate(cols):
            s = "\n[Shape]\n"
            s += cl("Width", f"GUARD(Sheet.1!Width*{n(x1 - x0)})") + cl("Height", "GUARD(Sheet.1!User.RH)")
            s += cl("PinX", f"GUARD(Sheet.1!Width*{n((x0 + x1) / 2)})") + cl("PinY", py) + LOCPIN
            s += f"HideText = Sheet.1!User.N<{k}\n" + margins(1, ("0 mm", None)) + HIT + char_para("8 pt")
            s += hit_geom(f"Sheet.1!User.N<{k}")
            m.part(f"R{k}C{c + 1}", s)
    return m


def text_column(rows):
    return table(f"text_column_{rows}", f"Text column {rows} rows",
                 kw(f"Spalte {rows} Zeilen", f"Text column {rows} rows", f"Columna {rows} filas", f"Colonna {rows} righe",
                    f"Colonne {rows} lignes"),
                 kw(f"Tabellenspalte mit Überschrift und {rows} Zeilen zum Ausfüllen; die Zeilenzahl steht in den Shape-Daten.",
                    f"Table column with a heading and {rows} rows to fill in; the number of rows is in the shape data.",
                    f"Columna de tabla con encabezado y {rows} filas para rellenar; el número de filas está en los datos de la forma.",
                    f"Colonna di tabella con intestazione e {rows} righe da compilare; il numero di righe è nei dati della forma.",
                    f"Colonne de tableau avec en-tête et {rows} lignes à remplir ; le nombre de lignes est dans les données de la forme."),
                 kw(f"Spalte {rows} Zeilen, Spalte, Tabelle, Liste, Zeilen, Titelblock",
                    "column, table, list, rows, title block", "columna, tabla, lista, filas, cajetín",
                    "colonna, tabella, elenco, righe, cartiglio", "colonne, tableau, liste, lignes, cartouche"),
                 f"Spalte {rows} Zeilen (SH-276): 40 mm breit, Überschrift (Platzhalter, fett) oben, darunter Prop.Rows\n"
                 f"leere Zeilen (1 bis 25, Vorgabe {rows}).",
                 (40, 1.5), [(0, 1, None)], True, rows, 25,
                 head_text=kw("Überschrift", "Heading", "Encabezado", "Intestazione", "En-tête"))


def revision_block():
    return table("revision_block", "Revision block",
                 kw("Revisionsblock", "Revision block", "Bloque de revisiones", "Blocco revisioni", "Bloc de révisions"),
                 kw("Änderungstabelle über dem Schriftfeld (Index, Änderung, Datum, Name), wächst nach oben; die Zeilenzahl steht in den Shape-Daten.",
                    "Revision table above the title block (index, change, date, name), grows upwards; the number of rows is in the shape data.",
                    "Tabla de revisiones sobre el cuadro de rotulación (índice, modificación, fecha, nombre); el número de filas está en los datos de la forma.",
                    "Tabella delle revisioni sopra il cartiglio (indice, modifica, data, nome); il numero di righe è nei dati della forma.",
                    "Tableau des révisions au-dessus du cartouche (indice, modification, date, nom) ; le nombre de lignes est dans les données de la forme."),
                 kw("Revisionsblock, Änderungstabelle, Änderungsfeld, Revision, Index, ISO 7200",
                    "revision block, revision table, change, revision, index, ISO 7200",
                    "bloque de revisiones, tabla de revisiones, modificación, índice, ISO 7200",
                    "blocco revisioni, tabella revisioni, modifica, indice, ISO 7200",
                    "bloc de révisions, tableau des modifications, révision, indice, ISO 7200"),
                 "Revisionsblock (SH-276): Änderungstabelle 180 mm breit (wie das Schriftfeld), der Kopf unten, darüber\n"
                 "Prop.Rows Zeilen (1 bis 12, Vorgabe 4); sie wächst nach oben (LocPinY 0), Einträge von unten nach oben.",
                 (180, 7.08661),
                 [(0, 0.08, PLACEHOLDERS["index"][0]), (0.08, 0.66, PLACEHOLDERS["change"][0]), (0.66, 0.83, PLACEHOLDERS["rdate"][0]),
                  (0.83, 1, PLACEHOLDERS["name"][0])], False, 4, 12)


def parts_list():
    return table("parts_list", "Parts list",
                 kw("Stückliste", "Parts list", "Lista de piezas", "Distinta base", "Nomenclature"),
                 kw("Stückliste über dem Schriftfeld (Pos., Menge, Einheit, Benennung, Sachnummer), wächst nach oben; die Zeilenzahl steht in den Shape-Daten.",
                    "Parts list above the title block (item, quantity, unit, designation, part number), grows upwards; the number of rows is in the shape data.",
                    "Lista de piezas sobre el cuadro de rotulación (pos., cantidad, unidad, denominación, referencia); el número de filas está en los datos de la forma.",
                    "Distinta base sopra il cartiglio (pos., quantità, unità, denominazione, codice); il numero di righe è nei dati della forma.",
                    "Nomenclature au-dessus du cartouche (rep., quantité, unité, désignation, référence) ; le nombre de lignes est dans les données de la forme."),
                 kw("Stückliste, Stücklisten, Teileliste, Positionen, Sachnummer, Benennung",
                    "parts list, bill of materials, BOM, items, part number",
                    "lista de piezas, lista de materiales, posiciones, referencia",
                    "distinta base, elenco parti, posizioni, codice",
                    "nomenclature, liste des pièces, repères, référence"),
                 "Stückliste (SH-276): 180 mm breit, Kopf unten (Pos., Menge, Einheit, Benennung, Sachnummer), darüber\n"
                 "Prop.Rows Zeilen (1 bis 15, Vorgabe 5); wächst nach oben wie der Revisionsblock.",
                 (180, 7.08661),
                 [(0, 0.07, kw("Pos.", "Item", "Pos.", "Pos.", "Rep.")), (0.07, 0.15, kw("Menge", "Qty", "Cant.", "Q.tà", "Qté")),
                  (0.15, 0.23, kw("Einheit", "Unit", "Unidad", "Unità", "Unité")),
                  (0.23, 0.69, kw("Benennung", "Designation", "Denominación", "Denominazione", "Désignation")),
                  (0.69, 1, kw("Sachnummer", "Part number", "Referencia", "Codice", "Référence"))], False, 5, 15)


def section_overview():
    return table("section_overview", "Section overview",
                 kw("Abschnittsübersicht", "Section overview", "Resumen de secciones", "Riepilogo sezioni", "Récapitulatif des coupes"),
                 kw("Tabelle, auf welchem Blatt und in welchem Feld ein Schnitt oder eine Ansicht steht; die Zeilenzahl steht in den Shape-Daten.",
                    "Table of the sheet and zone each section or view is on; the number of rows is in the shape data.",
                    "Tabla de la hoja y la zona en que está cada sección o vista; el número de filas está en los datos de la forma.",
                    "Tabella del foglio e della zona in cui si trova ogni sezione o vista; il numero di righe è nei dati della forma.",
                    "Tableau de la feuille et de la zone de chaque coupe ou vue ; le nombre de lignes est dans les données de la forme."),
                 kw("Abschnittsübersicht, Schnitt, Ansicht, Blatt, Zone, Verweis",
                    "section overview, section, view, sheet, zone, reference",
                    "resumen de secciones, sección, vista, hoja, zona",
                    "riepilogo sezioni, sezione, vista, foglio, zona",
                    "récapitulatif, coupe, vue, feuille, zone"),
                 "Abschnittsübersicht (SH-276): 70 mm breit, Kopf oben (Schnitt/Ansicht, Blatt, Zone), Prop.Rows Zeilen\n"
                 "(1 bis 12, Vorgabe 4).",
                 (70, 2.75),
                 [(0, 0.5, kw("Schnitt/Ansicht", "Section/view", "Sección/vista", "Sezione/vista", "Coupe/vue")),
                  (0.5, 0.75, kw("Blatt", "Sheet", "Hoja", "Foglio", "Feuille")),
                  (0.75, 1, kw("Zone", "Zone", "Zona", "Zona", "Zone"))], True, 4, 12)


# ------------------------------------------------------------------------------- symbol and single fields

def si_symbol():
    m = Master("si_symbol", "SI symbol",
               kw("SI-Symbol", "SI symbol", "Símbolo SI", "Simbolo SI", "Symbole SI"),
               kw("Kennzeichen „SI-Einheiten“: die Maße der Zeichnung sind in Einheiten des internationalen Einheitensystems.",
                  "Mark “SI units”: the drawing's dimensions are in units of the International System of Units.",
                  "Marca «unidades SI»: las cotas del dibujo están en unidades del Sistema Internacional.",
                  "Marchio «unità SI»: le quote del disegno sono in unità del Sistema internazionale.",
                  "Marque « unités SI » : les cotes du dessin sont en unités du Système international."),
               kw("SI-Symbol, SI, Einheiten, metrisch, Millimeter, Kennzeichen", "SI symbol, SI, units, metric, millimetres, mark",
                  "símbolo SI, unidades, métrico, milímetros", "simbolo SI, unità, metrico, millimetri", "symbole SI, unités, métrique, millimètres"),
               comment="SI-Symbol (SH-276): eigene Gestaltung, ein Doppelrahmen (Linienfarbe wie die Projektionsmethode) mit „SI“\n"
                       "fett in der Mitte.",
               text={l: "SI" for l in LANGS}, line_style="Connector", fill_style="Normal", text_style="Normal")
    m.cells(Width=("14 mm", "0.55 in"), Height=("10 mm", "0.4 in"), QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100",
            FillPattern="0", QuickStyleFontMatrix="1", QuickStyleVariation="2", VerticalAlign="1",
            LeftMargin="0 pt", RightMargin="0 pt", TopMargin="0 pt", BottomMargin="0 pt")
    m.chars([{"Size": "14 pt", "Style": "1"}])
    m.paras([{"HorzAlign": "1"}])
    m.geom(rect("0", "0", "Width", "Height") + rect("Width*0.08", "Height*0.11", "Width*0.92", "Height*0.89"), nofill=True,
           comment="Doppelrahmen")
    return m


def single(file, name_u, names, prompts, keywords, key, w, h=9, size="9 pt"):
    m = block(file, name_u, names, prompts, keywords, f"{names['de']} (SH-276): Einzelfeld {n(w)} x {n(h)} mm, "
              f"{FIELDS[key][1]}.", w, h, [], [])
    m.part(*field_part(key.capitalize(), key, 0, 0, 1, 1, size))
    return m


def field_kw(de, en, es, it, fr):
    return kw(de + ", Feld, Schriftfeld, Titelblock", en + ", field, title block", es + ", campo, cajetín",
              it + ", campo, cartiglio", fr + ", champ, cartouche")


def single_fields():
    return {
        "date": single("date_field", "Date", kw("Datum", "Date", "Fecha", "Data", "Date"),
                       kw("Einzelfeld mit dem Datum, an dem die Zeichnung angelegt wurde.", "Single field with the date the drawing was created.",
                          "Campo con la fecha de creación del dibujo.", "Campo con la data di creazione del disegno.",
                          "Champ avec la date de création du dessin."),
                       field_kw("Datum, Erstellungsdatum", "date, creation date", "fecha", "data", "date"), "created", 35),
        "description": single("description_field", "Description", kw("Beschreibung", "Description", "Descripción", "Descrizione", "Description"),
                              kw("Einzelfeld mit der Beschreibung aus den Dokumenteigenschaften.", "Single field with the description from the document properties.",
                                 "Campo con la descripción de las propiedades del documento.", "Campo con la descrizione dalle proprietà del documento.",
                                 "Champ avec la description des propriétés du document."),
                              field_kw("Beschreibung, Kommentar", "description, comment", "descripción", "descrizione", "description"),
                              "description", 90),
        "creator": single("creator_field", "Created by", kw("Erstellt von", "Created by", "Creado por", "Creato da", "Créé par"),
                          kw("Einzelfeld mit dem Autor aus den Dokumenteigenschaften.", "Single field with the author from the document properties.",
                             "Campo con el autor de las propiedades del documento.", "Campo con l'autore dalle proprietà del documento.",
                             "Champ avec l'auteur des propriétés du document."),
                          field_kw("Erstellt von, Autor, Ersteller, gezeichnet", "created by, author, drawn by", "creado por, autor",
                                   "creato da, autore", "créé par, auteur, dessiné par"), "creator", 50),
        "file": single("file_name_field", "File name", kw("Dateiname", "File name", "Nombre de archivo", "Nome file", "Nom de fichier"),
                       kw("Einzelfeld mit dem Dateinamen der Zeichnung.", "Single field with the drawing's file name.",
                          "Campo con el nombre de archivo del dibujo.", "Campo con il nome file del disegno.", "Champ avec le nom de fichier du dessin."),
                       field_kw("Dateiname, Datei", "file name, file", "nombre de archivo, archivo", "nome file, file", "nom de fichier, fichier"),
                       "file", 60),
        "path": single("file_path_field", "File/path", kw("Datei/Pfad", "File/path", "Archivo/ruta", "File/percorso", "Fichier/chemin"),
                       kw("Einzelfeld mit Ordner und Dateiname der Zeichnung.", "Single field with the drawing's folder and file name.",
                          "Campo con la carpeta y el nombre de archivo del dibujo.", "Campo con cartella e nome file del disegno.",
                          "Champ avec le dossier et le nom de fichier du dessin."),
                       field_kw("Datei/Pfad, Pfad, Ordner, Speicherort", "file/path, path, folder, location", "archivo/ruta, ruta, carpeta",
                                "file/percorso, percorso, cartella", "fichier/chemin, chemin, dossier"), "path", 120),
        "sheet": single("sheet_field", "Drawing sheet", kw("Zeichenblatt", "Drawing sheet", "Hoja de dibujo", "Foglio di disegno", "Feuille de dessin"),
                        kw("Einzelfeld mit der Blattnummer und der Zahl der Blätter.", "Single field with the sheet number and the number of sheets.",
                           "Campo con el número de hoja y el total de hojas.", "Campo con il numero del foglio e il totale dei fogli.",
                           "Champ avec le numéro de feuille et le nombre de feuilles."),
                        field_kw("Zeichenblatt, Blatt, Blattnummer, Seite", "drawing sheet, sheet, sheet number, page", "hoja, número de hoja, página",
                                 "foglio, numero di foglio, pagina", "feuille, numéro de feuille, page"), "sheet", 30),
        "revised": single("revised_field", "Revised", kw("Überarbeitet", "Revised", "Revisado", "Revisionato", "Révisé"),
                          kw("Einzelfeld mit dem Datum der letzten Überarbeitung (letztes Speichern).",
                             "Single field with the date of the last revision (last save).",
                             "Campo con la fecha de la última revisión (último guardado).",
                             "Campo con la data dell'ultima revisione (ultimo salvataggio).",
                             "Champ avec la date de la dernière révision (dernier enregistrement)."),
                          field_kw("Überarbeitet, Revision, geändert, Änderungsdatum", "revised, revision, changed, modified", "revisado, revisión, modificado",
                                   "revisionato, revisione, modificato", "révisé, révision, modifié"), "revised", 35),
        "title": single("title_field", "Title", kw("Titel", "Title", "Título", "Titolo", "Titre"),
                        kw("Einzelfeld mit dem Titel aus den Dokumenteigenschaften.", "Single field with the title from the document properties.",
                           "Campo con el título de las propiedades del documento.", "Campo con il titolo dalle proprietà del documento.",
                           "Champ avec le titre des propriétés du document."),
                        field_kw("Titel, Benennung, Zeichnungstitel", "title, drawing title, name", "título, título del dibujo",
                                 "titolo, titolo del disegno", "titre, titre du dessin"), "title", 100, 12, "12 pt"),
    }


def side_block(top):
    if top:
        file, name_u, names = "block_text_top", "Block, top text", kw("Block, Text oben", "Block, top text", "Bloque, texto arriba",
                                                                        "Blocco, testo sopra", "Bloc, texte en haut")
    else:
        file, name_u, names = "block_text_side", "Block, side text", kw("Block, Text seitlich", "Block, side text", "Bloque, texto lateral",
                                                                          "Blocco, testo laterale", "Bloc, texte latéral")
    where = kw("oben", "on top", "arriba", "sopra", "en haut") if top else kw("links", "on the left", "a la izquierda", "a sinistra", "à gauche")
    prompts = {l: t.format(where[l]) for l, t in kw("Feld mit einer Beschriftung {}; Beschriftung und Text sind Platzhalter zum Überschreiben.",
                                                    "Field with a label {}; label and text are placeholders to type over.",
                                                    "Campo con una etiqueta {}; etiqueta y texto son marcadores para sobrescribir.",
                                                    "Campo con un'etichetta {}; etichetta e testo sono segnaposto da sovrascrivere.",
                                                    "Champ avec un libellé {} ; libellé et texte sont des espaces réservés à remplacer.").items()}
    keywords = kw(f"{names['de']}, Feld, Beschriftung, Schriftfeld, Titelblock", "block, field, label, title block",
                  "bloque, campo, etiqueta, cajetín", "blocco, campo, etichetta, cartiglio", "bloc, champ, libellé, cartouche")
    if top:
        return mixed(file, name_u, names, prompts, keywords,
                     "Block, Text oben (SH-276): 50 x 9 mm, Beschriftung (6 pt) über dem Text (9 pt), beide Platzhalter.", 50, 9,
                     [("t", "label", 0, 0, 1, 1)], [])
    m = block(file, name_u, names, prompts, keywords,
              "Block, Text seitlich (SH-276): 60 x 9 mm, Beschriftung links (6 pt, ein Drittel), Text rechts (9 pt), beide\n"
              "Platzhalter, senkrecht mittig.", 60, 9, [], [(0.35, 0, 0.35, 1)])
    label, value = PLACEHOLDERS["label"]
    s = text_lines(label) + "\n[Shape]\n" + frac_place(0, 0, 0.35, 1) + margins(1, ("0 mm", None)) + NO_AREA + char_para("6 pt")
    m.part("LabelLabel", s)
    s = text_lines(value) + "\n[Shape]\n" + frac_place(0.35, 0, 1, 1) + margins(1, ("0 mm", None)) + HIT + char_para("9 pt") + hit_geom()
    m.part("Label", s)
    return m


# ------------------------------------------------------------------------------- title blocks

def title_block_large():
    # 180 x 36 mm, four rows of 9 mm; the identification zone (number, revision, sheet) bottom right
    cells = [("f", "owner", 0, 0.5, 0.25, 1), ("f", "title", 0.25, 0.5, 0.65, 1, "12 pt"), ("f", "doctype", 0.65, 0.75, 1, 1),
             ("t", "status", 0.65, 0.5, 1, 0.75),
             ("t", "dept", 0, 0.25, 0.25, 0.5), ("f", "creator", 0.25, 0.25, 0.45, 0.5), ("f", "approver", 0.45, 0.25, 0.65, 0.5),
             ("f", "number", 0.65, 0.25, 1, 0.5),
             ("f", "scale", 0, 0, 0.25, 0.25), ("f", "issued", 0.25, 0, 0.45, 0.25), ("t", "lang", 0.45, 0, 0.65, 0.25),
             ("t", "rev", 0.65, 0, 0.8, 0.25), ("f", "sheet", 0.8, 0, 1, 0.25)]
    lines = [(0, 0.25, 1, 0.25), (0, 0.5, 1, 0.5), (0.65, 0.75, 1, 0.75), (0.25, 0, 0.25, 1), (0.65, 0, 0.65, 1),
             (0.45, 0, 0.45, 0.5), (0.8, 0, 0.8, 0.25)]
    return mixed("title_block_large", "Title block large",
                 kw("Titelblock groß", "Title block large", "Cuadro de rotulación grande", "Cartiglio grande", "Cartouche grand"),
                 kw("Vollständiges Schriftfeld nach ISO 7200 (180 mm breit); Felder aus den Dokumenteigenschaften, die übrigen sind Platzhalter.",
                    "Complete title block after ISO 7200 (180 mm wide); fields from the document properties, the others are placeholders.",
                    "Cuadro de rotulación completo según ISO 7200 (180 mm); campos de las propiedades del documento, los demás son marcadores.",
                    "Cartiglio completo secondo ISO 7200 (180 mm); campi dalle proprietà del documento, gli altri sono segnaposto.",
                    "Cartouche complet selon ISO 7200 (180 mm) ; champs issus des propriétés du document, les autres sont à remplir."),
                 kw("Titelblock groß, Schriftfeld, Zeichnungskopf, Plankopf, ISO 7200, Sachnummer, Eigentümer",
                    "title block, drawing header, ISO 7200, identification number, legal owner",
                    "cuadro de rotulación, cajetín, ISO 7200, número de identificación",
                    "cartiglio, intestazione, ISO 7200, numero di identificazione",
                    "cartouche, ISO 7200, numéro d'identification, propriétaire"),
                 "Titelblock groß (SH-276, ISO 7200): 180 x 36 mm, vier Zeilen zu 9 mm.  Felder: Eigentümer (COMPANY), Titel\n"
                 "(TITLE, 12 pt), Dokumentart (CATEGORY), Erstellt von (CREATOR), Genehmigt von (MANAGER), Sachnummer\n"
                 "(SUBJECT), Maßstab, Ausgabedatum (DOCLASTSAVE), Blatt; Platzhalter: Dokumentstatus, Abteilung, Sprache,\n"
                 "Änderungsindex.  Sachnummer, Änderungsindex und Blatt rechts unten (sichtbar, wenn das Blatt gefaltet ist).",
                 180, 36, cells, lines)


def continuation(large):
    if large:
        cells = [("f", "owner", 0, 0.5, 0.25, 1), ("f", "title", 0.25, 0.5, 1, 1),
                 ("f", "issued", 0, 0, 0.25, 0.5), ("f", "number", 0.25, 0, 0.65, 0.5), ("t", "rev", 0.65, 0, 0.8, 0.5),
                 ("f", "sheet", 0.8, 0, 1, 0.5)]
        lines = [(0, 0.5, 1, 0.5), (0.25, 0, 0.25, 1), (0.65, 0, 0.65, 0.5), (0.8, 0, 0.8, 0.5)]
        w, h, sz = 180, 18, "groß"
    else:
        cells = [("f", "number", 0, 0, 0.5, 1), ("t", "rev", 0.5, 0, 0.7, 1), ("f", "sheet", 0.7, 0, 1, 1)]
        lines = [(0.5, 0, 0.5, 1), (0.7, 0, 0.7, 1)]
        w, h, sz = 110, 9, "klein"
    what = (kw("Eigentümer, Titel, Ausgabedatum, Sachnummer, Änderungsindex und Blatt",
               "owner, title, date of issue, identification number, revision index and sheet",
               "propietario, título, fecha de emisión, número, índice de revisión y hoja",
               "proprietario, titolo, data di emissione, numero, indice di revisione e foglio",
               "propriétaire, titre, date d'émission, numéro, indice de révision et feuille") if large else
            kw("Sachnummer, Änderungsindex und Blatt", "identification number, revision index and sheet", "número, índice de revisión y hoja",
               "numero, indice di revisione e foglio", "numéro, indice de révision et feuille"))
    return mixed(f"continuation_{'large' if large else 'small'}", f"Continuation {'large' if large else 'small'}",
                 kw(f"Fortsetzung {sz}", f"Continuation {'large' if large else 'small'}",
                    f"Continuación {'grande' if large else 'pequeña'}", f"Continuazione {'grande' if large else 'piccola'}",
                    f"Suite {'grand' if large else 'petit'}"),
                 {l: t.format(what[l]) for l, t in kw("Schriftfeld für Folgeblätter nach ISO 7200: {}.",
                                                      "Title block for subsequent sheets after ISO 7200: {}.",
                                                      "Cuadro de rotulación para hojas siguientes según ISO 7200: {}.",
                                                      "Cartiglio per i fogli successivi secondo ISO 7200: {}.",
                                                      "Cartouche des feuilles suivantes selon ISO 7200 : {}.").items()},
                 kw(f"Fortsetzung {sz}, Folgeblatt, Schriftfeld, Titelblock, ISO 7200", "continuation, subsequent sheet, title block, ISO 7200",
                    "continuación, hoja siguiente, cajetín, ISO 7200", "continuazione, foglio successivo, cartiglio, ISO 7200",
                    "suite, feuille suivante, cartouche, ISO 7200"),
                 f"Fortsetzung {sz} (SH-276, ISO 7200): Schriftfeld für Folgeblätter, {w} x {h} mm; Sachnummer, Änderungsindex\n"
                 "und Blatt wie im Titelblock groß rechts unten.", w, h, cells, lines)


def revision_field(large, approval):
    variant = 2 if approval else 1
    if large:
        cols = ([("index", 0, 0.08), ("change", 0.08, 0.5), ("rdate", 0.5, 0.67), ("name", 0.67, 0.835), ("approved", 0.835, 1)] if approval
                else [("index", 0, 0.08), ("change", 0.08, 0.66), ("rdate", 0.66, 0.83), ("name", 0.83, 1)])
        w = 180
    else:
        cols = ([("index", 0, 1 / 7), ("rdate", 1 / 7, 3 / 7), ("name", 3 / 7, 5 / 7), ("approved", 5 / 7, 1)] if approval
                else [("index", 0, 0.2), ("rdate", 0.2, 0.6), ("name", 0.6, 1)])
        w = 105 if approval else 75
    cells = [("t", k, x0, 0, x1, 1) for (k, x0, x1) in cols]
    lines = [(x1, 0, x1, 1) for (_, _, x1) in cols[:-1]]
    sz = "groß" if large else "klein"
    what = (kw("mit Genehmigung", "with approval", "con aprobación", "con approvazione", "avec approbation") if approval else
            kw("ohne Genehmigung", "without approval", "sin aprobación", "senza approvazione", "sans approbation"))
    cont = (kw("Index, Änderung, Datum, Name", "index, change, date, name", "índice, modificación, fecha, nombre", "indice, modifica, data, nome",
               "indice, modification, date, nom") if large else
            kw("Index, Datum, Name", "index, date, name", "índice, fecha, nombre", "indice, data, nome", "indice, date, nom"))
    return mixed(f"revision_{'large' if large else 'small'}_{variant}", f"Revision {'large' if large else 'small'} {variant}",
                 kw(f"Überarbeitung {sz} {variant}", f"Revision {'large' if large else 'small'} {variant}",
                    f"Revisión {'grande' if large else 'pequeña'} {variant}", f"Revisione {'grande' if large else 'piccola'} {variant}",
                    f"Révision {'grand' if large else 'petit'} {variant}"),
                 {l: t.format(cont[l], what[l]) for l, t in kw("Revisionsfeld für einen Eintrag ({}), {}; die Werte sind Platzhalter zum Überschreiben.",
                                                               "Revision field for one entry ({}), {}; the values are placeholders to type over.",
                                                               "Campo de revisión para una entrada ({}), {}; los valores son marcadores para sobrescribir.",
                                                               "Campo di revisione per una voce ({}), {}; i valori sono segnaposto da sovrascrivere.",
                                                               "Champ de révision pour une entrée ({}), {} ; les valeurs sont à remplacer.").items()},
                 kw(f"Überarbeitung {sz}, Revision, Änderung, Revisionsfeld, Genehmigung, ISO 7200",
                    "revision, change, revision field, approval, ISO 7200", "revisión, modificación, campo de revisión, aprobación",
                    "revisione, modifica, campo di revisione, approvazione", "révision, modification, champ de révision, approbation"),
                 f"Überarbeitung {sz} {variant} (SH-276): Revisionsfeld für einen Eintrag, {w} x 9 mm, "
                 f"{'mit' if approval else 'ohne'} Spalte Genehmigt;\n"
                 "Beschriftung (6 pt) über Platzhaltern (9 pt): Index A, Datum nach ISO 8601, Name N. N.", w, 9, cells, lines)


HEAD = {
    "stencil": "Title Blocks",
    "file": "title_blocks",
    "name": {"de": "Titelblöcke", "en": "Title Blocks", "es": "Cuadros de rotulación", "it": "Cartigli", "fr": "Cartouches"},
    "category": "extras",
    "quick": 4,
    "comment": "Titelblöcke (SH-276, JD31): Zeichnungsrahmen nach ISO 5457 und Schriftfelder nach ISO 7200, deren Felder\n"
               "sich aus den Dokumenteigenschaften füllen.  Erzeugt von make_title_blocks.py.  Reihenfolge: die vier\n"
               "Schnell-Shapes, dann wie die Liste in FEATURES.md.",
}

if __name__ == "__main__":
    f = single_fields()
    write_stencil("title_blocks", GEN, HEAD, [
        title_block_small(), frame(), title_block_large(), revision_block(),
        zones(4), zones(8), projection(), text_column(5), text_column(15), si_symbol(), parts_list(), section_overview(),
        side_block(False), side_block(True),
        f["date"], f["description"], f["creator"], f["file"], f["path"], f["sheet"], f["revised"], scale_field(), f["title"],
        continuation(True), continuation(False),
        revision_field(True, False), revision_field(True, True), revision_field(False, False), revision_field(False, True)])

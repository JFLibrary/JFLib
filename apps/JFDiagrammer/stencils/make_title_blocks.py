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

from plans_common import Master, write_stencil, LANGS, q, n, moveto, lineto, ellipse, rect, poly, seg

GEN = "make_title_blocks.py"


def kw(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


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
}


def field_part(name, key, x0, y0, x1, y1):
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
    s += "\n[Character]\nRow  Size = 6 pt\nRow  Size = 9 pt\n"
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


HEAD = {
    "stencil": "Title Blocks",
    "file": "title_blocks",
    "name": {"de": "Titelblöcke", "en": "Title Blocks", "es": "Cuadros de rotulación", "it": "Cartigli", "fr": "Cartouches"},
    "category": "extras",
    "quick": 2,
    "comment": "Titelblöcke (SH-276, JD31): Zeichnungsrahmen nach ISO 5457 und Schriftfelder nach ISO 7200, deren Felder\n"
               "sich aus den Dokumenteigenschaften füllen.  Erzeugt von make_title_blocks.py.",
}

if __name__ == "__main__":
    write_stencil("title_blocks", GEN, HEAD, [title_block_small(), frame(), projection(), scale_field()])

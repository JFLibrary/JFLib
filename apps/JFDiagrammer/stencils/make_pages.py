#!/usr/bin/env python3
# make_pages.py -- (JD22 pages) writes the hidden stencil stencils/backgrounds: the motifs of
# Entwurf › Hintergründe (PG-09, RW-07) and Entwurf › Rahmen und Titel (PG-10, RW-08).
# Deterministic; run it after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_pages.py
#
# Do not edit the .master files of backgrounds/ by hand (their first line says so); stencil.txt is
# written here as well.  Why a generator: fourteen masters share their frame (the page's size, the
# paper unit, the category of stencils/pages_common/*.inc) and their kinds of parts (a fill, lines,
# a text with a field); the grid's lines are rows computed once.
#
# What the masters are (stencils/README.md, "Hintergründe und Rahmen"):
#
# - Own motifs in the NetLab style (angular, calm, no copies or imitations of Visio's protected
#   motifs).  Every master is a group the size of the page it lies on (ThePage!PageWidth /
#   PageHeight under GUARD, locked), its parts drawn in the group's coordinates.  Lengths are in
#   paper units (User.JFD_Unit, 1 mm / 0.04 in times the drawing scale), so margins and bands print
#   alike on every page size and scale; bands grow with the page within limits (MIN / MAX).
# - Colours come from the design: THEMEGUARD over THEMEVAL("VariantColor1") (the variant's main
#   colour), "VariantColor7" (its slate), "Light" and "Dark", lighter tones through MSOTINT.  A new
#   design or variant recolours them; nothing is a fixed colour.
# - Backgrounds: the first part (Base) fills the whole page; Hintergrundfarbe recolours it.  The
#   others are bands, bars, wedges, a grid or a panel above it.
# - Borders and titles: lines and fills in parts, a title part (an editable placeholder text in
#   five languages), the date (Field NOW()) and the page number (Field PAGENUMBER()).  On a
#   background page the page number shows the foreground page it is drawn under (as Visio).
# - User.Background 0 / 2 (pages_common/background.inc, border.inc), as Visio's own, marks
#   them for the galleries (Visio-Gegenprobe 2026-12-02).

import os

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "backgrounds")
LANGS = ("de", "en", "es", "it", "fr")
GEN = "# Erzeugt von stencils/make_pages.py (JD22) -- nicht von Hand ändern.\n"

# ------------------------------------------------------------------------------- formulas

U = "Sheet.1!User.JFD_Unit"
GW = "Sheet.1!Width"
GH = "Sheet.1!Height"


def u(x):
    """x paper units (mm) as a formula in a part"""
    return f"{n(x)}*{U}"


def g(name):
    """a User cell of the group, from a part"""
    return f"Sheet.1!User.{name}"


def n(x):
    s = f"{x:.4f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


VC1 = 'THEMEVAL("VariantColor1")'
VC7 = 'THEMEVAL("VariantColor7")'
LIGHT = 'THEMEVAL("Light")'
DARK = 'THEMEVAL("Dark")'


def col(c):
    return f"THEMEGUARD({c})"


def tint(c, p):
    return f"THEMEGUARD(MSOTINT({c},{p}))"


def tr(table, key):
    return "".join(f"{key}.{l}: {table[l]}\n" for l in LANGS)


# ------------------------------------------------------------------------------- geometry rows


def poly(pts, close=True):
    rows = [f"MoveTo  X = {pts[0][0]}; Y = {pts[0][1]}\n"]
    rows += [f"LineTo  X = {x}; Y = {y}\n" for x, y in pts[1:]]
    if close:
        rows.append(f"LineTo  X = {pts[0][0]}; Y = {pts[0][1]}\n")
    return "".join(rows)


def rect(x0, y0, x1, y1):
    return poly([(x0, y0), (x1, y0), (x1, y1), (x0, y1)])


def line(x0, y0, x1, y1):
    return f"MoveTo  X = {x0}; Y = {y0}\nLineTo  X = {x1}; Y = {y1}\n"


# ------------------------------------------------------------------------------- parts
# Parts without a transform of their own are the group's size (the build tool's GUARD(Sheet.1!...)):
# their geometry may use Width and Height for the page.


def fill_part(name, color, *geoms):
    s = f"\n[Part {name}]\n\n[Shape]\nFillForegnd = {color}\nFillPattern = 1\nShdwPattern = 0\n"
    for gm in geoms:
        s += "\n[Geometry]\nNoLine = TRUE\n" + gm
    return s


def line_part(name, color, weight, *geoms, cap=1):
    s = f"\n[Part {name}]\n\n[Shape]\nLineColor = {color}\nLineWeight = {weight}\nLinePattern = 1\nLineCap = {cap}\nShdwPattern = 0\n"
    for gm in geoms:
        s += "\n[Geometry]\nNoFill = TRUE\n" + gm
    return s


def box_part(name, fill, line_color, weight, *geoms):
    s = f"\n[Part {name}]\n\n[Shape]\nFillForegnd = {fill}\nFillPattern = 1\nLineColor = {line_color}\nLineWeight = {weight}\nLinePattern = 1\nShdwPattern = 0\n"
    for gm in geoms:
        s += "\n[Geometry]\n" + gm
    return s


TITLE = {"de": "Titel", "en": "Title", "es": "Título", "it": "Titolo", "fr": "Titre"}
PAGE = {"de": "Seite {fld 0}", "en": "Page {fld 0}", "es": "Página {fld 0}", "it": "Pagina {fld 0}", "fr": "Page {fld 0}"}
DATE = {l: "{fld 0}" for l in LANGS}
DATE_LABEL = {"de": "Datum: {fld 0}", "en": "Date: {fld 0}", "es": "Fecha: {fld 0}", "it": "Data: {fld 0}", "fr": "Date : {fld 0}"}
F_PAGE = "Value = PAGENUMBER(); Type = 2; Format = \"0\""
# ddddd: the system's short date (Visio takes it without the braces only); without a picture Visio formats the date as a number, "0"
F_DATE = "Value = NOW(); Type = 5; Unit = date; Format = \"ddddd\""


def text_part(name, texts, w, h, pinx, piny, size, color, align=0, valign=1, bold=False, field=None):
    """a text in its own box: w x h, its pin (formulas in the group's coordinates); align 0 left,
    1 centre, 2 right; valign 0 top, 1 middle, 2 bottom"""
    s = f"\n[Part {name}]\n" + tr(texts, "text")
    s += f"\n[Shape]\nWidth = GUARD({w})\nHeight = GUARD({h})\nPinX = GUARD({pinx})\nPinY = GUARD({piny})\n"
    s += f"VerticalAlign = {valign}\nLeftMargin = 0 pt\nRightMargin = 0 pt\nTopMargin = 0 pt\nBottomMargin = 0 pt\n"
    style = "; Style = 1" if bold else ""
    s += f"\n[Character]\nRow  Size = {size} pt; Color = {color}{style}\n"
    s += f"\n[Paragraph]\nRow  HorzAlign = {align}\n"
    if field:
        s += f"\n[Field]\nRow  {field}\n"
    return s


def left(x):
    return f"{x}+Width*0.5"


def right(x):
    return f"{x}-Width*0.5"


def bottom(y):
    return f"{y}+Height*0.5"


def top(y):
    return f"{y}-Height*0.5"


# ------------------------------------------------------------------------------- the masters

MASTERS = []


def master(stem, name_u, kind, names, prompts, comment, user, parts):
    MASTERS.append((stem, name_u, kind, names, prompts, comment, user, parts))


def five(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


BG_PROMPT = five(
    "Hintergrund: {}. Füllt die Hintergrundseite und folgt den Farben des Designs.",
    "Background: {}. Fills the background page and follows the colours of the design.",
    "Fondo: {}. Llena la página de fondo y sigue los colores del diseño.",
    "Sfondo: {}. Riempie la pagina di sfondo e segue i colori del tema.",
    "Arrière-plan : {}. Remplit la page d'arrière-plan et suit les couleurs du thème.",
)
BT_PROMPT = five(
    "Rahmen und Titel: {}. Titel, Datum und Seitenzahl auf der Hintergrundseite.",
    "Border and title: {}. Title, date and page number on the background page.",
    "Borde y título: {}. Título, fecha y número de página en la página de fondo.",
    "Bordo e titolo: {}. Titolo, data e numero di pagina nella pagina di sfondo.",
    "Bordure et titre : {}. Titre, date et numéro de page sur la page d'arrière-plan.",
)


def prompts(base, what):
    return {l: base[l].format(what[l]) for l in LANGS}


def base(color):
    return fill_part("Base", color, rect("0", "0", "Width", "Height"))


# ---- backgrounds

master(
    "bg_tint", "JFD Background - Tint", "background",
    five("Ton", "Tint", "Tono", "Tinta", "Teinte"),
    prompts(BG_PROMPT, five("die Seite in einem hellen Ton", "the page in a light tint", "la página en un tono claro", "la pagina in una tinta chiara", "la page dans une teinte claire")),
    "die ganze Seite in einem hellen Ton der Variantenfarbe 1.",
    "",
    [base(tint(VC1, 90))],
)

B = g("B")
master(
    "bg_header", "JFD Background - Header band", "background",
    five("Kopfband", "Header band", "Banda superior", "Fascia superiore", "Bandeau supérieur"),
    prompts(BG_PROMPT, five("ein Band in der Designfarbe oben", "a band in the design colour at the top", "una banda del color del diseño arriba", "una fascia nel colore del tema in alto", "un bandeau de la couleur du thème en haut")),
    "ein Band in Variantenfarbe 1 über die ganze Breite oben (10 % der Höhe, 14 bis 28 mm), darunter\n# eine schmale Kante in einem mittleren Ton.",
    "B:   Value = MIN(MAX(Height*0.1,14*User.JFD_Unit),28*User.JFD_Unit)\n",
    [
        base(tint(VC1, 96)),
        fill_part("Band", col(VC1), rect("0", f"Height-{B}", "Width", "Height")),
        fill_part("Edge", tint(VC1, 55), rect("0", f"Height-{B}-{u(2.2)}", "Width", f"Height-{B}-{u(1.2)}")),
    ],
)

S = g("S")
master(
    "bg_sidebar", "JFD Background - Side bar", "background",
    five("Seitenleiste", "Side bar", "Barra lateral", "Barra laterale", "Barre latérale"),
    prompts(BG_PROMPT, five("eine Leiste in der Designfarbe links", "a bar in the design colour on the left", "una barra del color del diseño a la izquierda", "una barra nel colore del tema a sinistra", "une barre de la couleur du thème à gauche")),
    "eine Leiste in Variantenfarbe 1 links über die ganze Höhe (5 % der Breite, 10 bis 24 mm),\n# daneben eine schmale Kante in einem mittleren Ton.",
    "S:   Value = MIN(MAX(Width*0.05,10*User.JFD_Unit),24*User.JFD_Unit)\n",
    [
        base(tint(VC1, 96)),
        fill_part("Bar", col(VC1), rect("0", "0", S, "Height")),
        fill_part("Edge", tint(VC1, 55), rect(f"{S}+{u(1.2)}", "0", f"{S}+{u(2.2)}", "Height")),
    ],
)

master(
    "bg_footer", "JFD Background - Base band", "background",
    five("Sockel", "Base band", "Zócalo", "Zoccolo", "Socle"),
    prompts(BG_PROMPT, five("ein dunkles Band unten", "a dark band at the bottom", "una banda oscura abajo", "una fascia scura in basso", "un bandeau sombre en bas")),
    "ein Band in Variantenfarbe 7 (Schiefer) unten (8 % der Höhe, 12 bis 24 mm) mit einer Linie in\n# Variantenfarbe 1 darauf, die Seite in einem hellen Grau.",
    "B:   Value = MIN(MAX(Height*0.08,12*User.JFD_Unit),24*User.JFD_Unit)\n",
    [
        base(tint(VC7, 96)),
        fill_part("Band", col(VC7), rect("0", "0", "Width", B)),
        fill_part("Line", col(VC1), rect("0", B, "Width", f"{B}+{u(1.5)}")),
    ],
)

master(
    "bg_wedge", "JFD Background - Wedge", "background",
    five("Keil", "Wedge", "Cuña", "Cuneo", "Biseau"),
    prompts(BG_PROMPT, five("zwei Keile in der Ecke unten rechts", "two wedges in the lower right corner", "dos cuñas en la esquina inferior derecha", "due cunei nell'angolo in basso a destra", "deux biseaux dans le coin inférieur droit")),
    "zwei gestaffelte Keile aus der Ecke unten rechts in zwei Tönen der Variantenfarbe 1, ihre\n# Schrägen parallel.",
    "",
    [
        base(tint(VC1, 95)),
        fill_part("Large", tint(VC1, 82), poly([("Width*0.42", "0"), ("Width", "0"), ("Width", "Height*0.58")])),
        fill_part("Small", tint(VC1, 62), poly([("Width*0.7", "0"), ("Width", "0"), ("Width", "Height*0.3")])),
    ],
)


def grid_lines(step, count):
    """vertical and horizontal lines at k * step (k = 1 .. count); a line past the page's edge
    collapses into the origin (no length, square caps: nothing drawn)"""
    rows = []
    for k in range(1, count + 1):
        d = f"{k}*{step}" if k > 1 else step
        x = f"IF({d}<Width,{d},0)"
        rows.append(line(x, "0", x, f"IF({d}<Width,Height,0)"))
    for k in range(1, count + 1):
        d = f"{k}*{step}" if k > 1 else step
        y = f"IF({d}<Height,{d},0)"
        rows.append(line("0", y, f"IF({d}<Height,Width,0)", y))
    return "".join(rows)


G = g("G")
master(
    "bg_grid", "JFD Background - Grid", "background",
    five("Raster", "Grid", "Cuadrícula", "Griglia", "Quadrillage"),
    prompts(BG_PROMPT, five("ein feines Raster wie Rechenpapier", "a fine grid like squared paper", "una cuadrícula fina como papel cuadriculado", "una griglia fine come carta a quadretti", "un quadrillage fin comme du papier quadrillé")),
    "ein Raster wie Rechenpapier: 10 mm (auf großen Seiten ein 48stel der längeren Seite),\n# jede fünfte Linie kräftiger.  Die Linien beginnen unten links; Linien jenseits der Seite fallen\n# in den Nullpunkt (Länge 0).",
    "G:   Value = MAX(10*User.JFD_Unit,Width/48,Height/48)\n",
    [
        base(tint(VC1, 97)),
        line_part("Fine", tint(VC1, 80), "0.25 pt", grid_lines(G, 48)),
        line_part("Major", tint(VC1, 62), "0.5 pt", grid_lines(f"5*{G}", 9)),
    ],
)

R = g("R")
master(
    "bg_panel", "JFD Background - Mat", "background",
    five("Passepartout", "Mat", "Paspartú", "Passe-partout", "Passe-partout"),
    prompts(BG_PROMPT, five("eine helle Fläche in einem farbigen Rand", "a light panel in a coloured margin", "un panel claro en un margen de color", "un pannello chiaro in un margine colorato", "un panneau clair dans une marge colorée")),
    "eine helle Fläche mit feiner Kante in einem Rand aus einem Ton der Variantenfarbe 7 (4 % der\n# kürzeren Seite, 6 bis 16 mm).",
    "R:   Value = MIN(MAX(MIN(Width,Height)*0.04,6*User.JFD_Unit),16*User.JFD_Unit)\n",
    [
        base(tint(VC7, 80)),
        box_part("Panel", col(LIGHT), tint(VC7, 45), "0.5 pt", rect(R, R, f"Width-{R}", f"Height-{R}")),
    ],
)

# ---- borders and titles

M = g("M")
MARGIN = "M:   Value = 10*User.JFD_Unit\n"
SMALL = 8


def length(x):
    """a length in paper units, or a formula as it is"""
    return x if isinstance(x, str) else u(x)


def date_part(pinx, piny, align, w=60, h=6, texts=DATE):
    return text_part("Date", texts, length(w), length(h), pinx, piny, SMALL, col(VC7), align, 1, field=F_DATE)


def page_part(pinx, piny, align, w=40, h=6, color=None, size=SMALL):
    return text_part("Page", PAGE, length(w), length(h), pinx, piny, size, color or col(VC7), align, 1, field=F_PAGE)


master(
    "border_simple", "JFD Border - Plain", "border",
    five("Schlicht", "Plain", "Sencillo", "Semplice", "Sobre"),
    prompts(BT_PROMPT, five("feiner Rahmen, Titel oben links", "a fine frame, the title at the top left", "marco fino, título arriba a la izquierda", "cornice sottile, titolo in alto a sinistra", "cadre fin, titre en haut à gauche")),
    "ein feiner Rahmen 10 mm vom Rand in Variantenfarbe 7, der Titel oben links mit einem kurzen\n# Strich in Variantenfarbe 1 darunter, Datum unten links, Seitenzahl unten rechts.",
    MARGIN,
    [
        line_part("Frame", col(VC7), "0.75 pt", rect(M, M, f"Width-{M}", f"Height-{M}")),
        fill_part("Rule", col(VC1), rect(f"{M}+{u(6)}", f"Height-{M}-{u(20)}", f"{M}+{u(30)}", f"Height-{M}-{u(18.5)}")),
        text_part("Title", TITLE, f"{GW}-2*{M}-{u(12)}", u(12), f"{GW}*0.5", top(f"{GH}-{M}-{u(5)}"), 20, col(DARK), 0, 2),
        date_part(left(f"{M}+{u(6)}"), bottom(f"{M}+{u(2)}"), 0),
        page_part(right(f"{GW}-{M}-{u(6)}"), bottom(f"{M}+{u(2)}"), 2),
    ],
)

BB = g("B")
master(
    "border_bar", "JFD Border - Title bar", "border",
    five("Kopfleiste", "Title bar", "Barra de título", "Barra del titolo", "Barre de titre"),
    prompts(BT_PROMPT, five("Titel in einer Leiste oben", "the title in a bar at the top", "título en una barra arriba", "titolo in una barra in alto", "titre dans une barre en haut")),
    "eine Leiste in Variantenfarbe 1 über die ganze Breite oben mit Titel und Seitenzahl in Weiß,\n# unten eine feine Linie mit dem Datum darunter.",
    MARGIN + "B:   Value = 16*User.JFD_Unit\n",
    [
        fill_part("Bar", col(VC1), rect("0", f"Height-{BB}", "Width", "Height")),
        line_part("Foot", col(VC7), "0.5 pt", line(M, M, f"Width-{M}", M)),
        text_part("Title", TITLE, f"{GW}-2*{M}-{u(50)}", BB, left(M), top(GH), 16, col(LIGHT), 0, 1),
        page_part(right(f"{GW}-{M}"), top(GH), 2, h=BB, color=col(LIGHT), size=9),
        date_part(left(M), top(f"{M}-{u(1.5)}"), 0),
    ],
)

BW, BH, RR = g("BW"), g("BH"), g("R")
X0 = f"{GW}-{M}-{BW}"
master(
    "border_block", "JFD Border - Title block", "border",
    five("Schriftfeld", "Title block", "Cajetín", "Cartiglio", "Cartouche"),
    prompts(BT_PROMPT, five("Rahmen mit Schriftfeld unten rechts", "a frame with a title block at the lower right", "marco con cajetín abajo a la derecha", "cornice con cartiglio in basso a destra", "cadre avec cartouche en bas à droite")),
    "ein Rahmen 10 mm vom Rand und ein Schriftfeld wie auf technischen Zeichnungen unten rechts\n# (110 x 24 mm): Titel oben, Datum und Seite darunter, links eine Kante in Variantenfarbe 1.",
    MARGIN + "BW:  Value = 110*User.JFD_Unit\nBH:  Value = 24*User.JFD_Unit\nR:   Value = 9*User.JFD_Unit\n",
    [
        fill_part("Block", col(LIGHT), rect(f"Width-{M}-{BW}", M, f"Width-{M}", f"{M}+{BH}")),
        fill_part("Edge", col(VC1), rect(f"Width-{M}-{BW}", M, f"Width-{M}-{BW}+{u(3)}", f"{M}+{BH}")),
        line_part(
            "Lines", col(VC7), "0.75 pt",
            rect(M, M, f"Width-{M}", f"Height-{M}"),
            poly([(f"Width-{M}-{BW}", M), (f"Width-{M}-{BW}", f"{M}+{BH}"), (f"Width-{M}", f"{M}+{BH}")], close=False),
            line(f"Width-{M}-{BW}+{u(3)}", f"{M}+{RR}", f"Width-{M}", f"{M}+{RR}"),
            line(f"Width-{M}-{BW}*0.5", M, f"Width-{M}-{BW}*0.5", f"{M}+{RR}"),
        ),
        text_part("Title", TITLE, f"{BW}-{u(10)}", f"{BH}-{RR}", left(f"{X0}+{u(6)}"), bottom(f"{M}+{RR}"), 14, col(DARK), 0, 1, bold=True),
        date_part(left(f"{X0}+{u(6)}"), bottom(M), 0, w=48, h=RR, texts=DATE_LABEL),
        page_part(left(f"{GW}-{M}-{BW}*0.5+{u(3)}"), bottom(M), 0, w=48, h=RR),
    ],
)

L = g("L")
master(
    "border_corners", "JFD Border - Corner marks", "border",
    five("Eckmarken", "Corner marks", "Marcas de esquina", "Segni d'angolo", "Repères d'angle"),
    prompts(BT_PROMPT, five("Winkel in den Ecken, Titel oben in der Mitte", "angles in the corners, the title at the top centre", "ángulos en las esquinas, título arriba en el centro", "angoli negli spigoli, titolo in alto al centro", "équerres dans les coins, titre en haut au centre")),
    "Winkel in Variantenfarbe 1 in den vier Ecken 10 mm vom Rand (Schenkel 14 mm), der Titel oben in\n# der Mitte, Datum und Seitenzahl unten auf der Höhe der Winkel.",
    MARGIN + "L:   Value = 14*User.JFD_Unit\n",
    [
        line_part(
            "Marks", col(VC1), "1.5 pt",
            poly([(M, f"{M}+{L}"), (M, M), (f"{M}+{L}", M)], close=False),
            poly([(f"Width-{M}-{L}", M), (f"Width-{M}", M), (f"Width-{M}", f"{M}+{L}")], close=False),
            poly([(f"Width-{M}", f"Height-{M}-{L}"), (f"Width-{M}", f"Height-{M}"), (f"Width-{M}-{L}", f"Height-{M}")], close=False),
            poly([(f"{M}+{L}", f"Height-{M}"), (M, f"Height-{M}"), (M, f"Height-{M}-{L}")], close=False),
            cap=2,
        ),
        text_part("Title", TITLE, f"{GW}-2*{M}-2*{L}-{u(8)}", u(12), f"{GW}*0.5", top(f"{GH}-{M}"), 18, col(DARK), 1, 1),
        date_part(left(f"{M}+{L}+{u(4)}"), M, 0),
        page_part(right(f"{GW}-{M}-{L}-{u(4)}"), M, 2),
    ],
)

T = g("T")
master(
    "border_rules", "JFD Border - Double rule", "border",
    five("Doppellinie", "Double rule", "Doble línea", "Doppia linea", "Double filet"),
    prompts(BT_PROMPT, five("Titel über einer doppelten Linie", "the title over a double rule", "título sobre una línea doble", "titolo sopra una doppia linea", "titre au-dessus d'un double filet")),
    "der Titel oben links über einer kräftigen Linie in Variantenfarbe 1 und einer feinen in\n# Variantenfarbe 7, unten eine feine Linie mit Datum und Seitenzahl darunter.",
    MARGIN + "T:   Value = 14*User.JFD_Unit\n",
    [
        line_part("Thick", col(VC1), "2.25 pt", line(M, f"Height-{M}-{T}", f"Width-{M}", f"Height-{M}-{T}")),
        line_part(
            "Thin", col(VC7), "0.5 pt",
            line(M, f"Height-{M}-{T}-{u(1.8)}", f"Width-{M}", f"Height-{M}-{T}-{u(1.8)}"),
            line(M, f"{M}+{u(7)}", f"Width-{M}", f"{M}+{u(7)}"),
        ),
        text_part("Title", TITLE, f"{GW}-2*{M}", u(11), f"{GW}*0.5", top(f"{GH}-{M}"), 18, col(DARK), 0, 2),
        date_part(left(M), bottom(M), 0),
        page_part(right(f"{GW}-{M}"), bottom(M), 2),
    ],
)

TW, TS = g("TW"), g("TS")
master(
    "border_tab", "JFD Border - Tab", "border",
    five("Reiter", "Tab", "Pestaña", "Linguetta", "Onglet"),
    prompts(BT_PROMPT, five("Rahmen mit Titel in einem Reiter", "a frame with the title in a tab", "marco con el título en una pestaña", "cornice con il titolo in una linguetta", "cadre avec le titre dans un onglet")),
    "ein Rahmen in Variantenfarbe 1 mit einem Reiter oben links (80 mm, rechts abgeschrägt), der Titel\n# darin in Weiß, Datum und Seitenzahl unten im Rahmen.",
    MARGIN + "T:   Value = 10*User.JFD_Unit\nTW:  Value = 80*User.JFD_Unit\nTS:  Value = 6*User.JFD_Unit\n",
    [
        fill_part("Tab", col(VC1), poly([(M, f"Height-{M}-{T}"), (M, f"Height-{M}"), (f"{M}+{TW}", f"Height-{M}"), (f"{M}+{TW}+{TS}", f"Height-{M}-{T}")])),
        line_part("Frame", col(VC1), "1 pt", rect(M, M, f"Width-{M}", f"Height-{M}-{T}")),
        text_part("Title", TITLE, f"{TW}-{u(6)}", T, left(f"{M}+{u(4)}"), top(f"{GH}-{M}"), 12, col(LIGHT), 0, 1, bold=True),
        date_part(left(f"{M}+{u(4)}"), bottom(f"{M}+{u(2)}"), 0),
        page_part(right(f"{GW}-{M}-{u(4)}"), bottom(f"{M}+{u(2)}"), 2),
    ],
)

F = g("F")
master(
    "border_footer", "JFD Border - Footer", "border",
    five("Fußzeile", "Footer", "Pie de página", "Piè di pagina", "Pied de page"),
    prompts(BT_PROMPT, five("Titel, Datum und Seite in einer Zeile unten", "title, date and page in one line at the bottom", "título, fecha y página en una línea abajo", "titolo, data e pagina in una riga in basso", "titre, date et page sur une ligne en bas")),
    "alles in einer Zeile unten, die Seite bleibt frei: eine feine Linie, eine Marke in\n# Variantenfarbe 1, der Titel, rechts Datum und Seitenzahl.",
    MARGIN + "F:   Value = 12*User.JFD_Unit\n",
    [
        line_part("Rule", col(VC7), "0.5 pt", line(M, f"{M}+{F}", f"Width-{M}", f"{M}+{F}")),
        fill_part("Mark", col(VC1), rect(M, f"{M}+{u(3)}", f"{M}+{u(6)}", f"{M}+{u(9)}")),
        text_part("Title", TITLE, f"{GW}*0.5", F, left(f"{M}+{u(10)}"), bottom(M), 12, col(DARK), 0, 1, bold=True),
        date_part(right(f"{GW}-{M}-{u(34)}"), bottom(M), 2, w=50, h=F),
        page_part(right(f"{GW}-{M}"), bottom(M), 2, w=30, h=F),
    ],
)

# ------------------------------------------------------------------------------- writing

STENCIL = """{gen}# Hintergründe und Rahmen (JD22, PG-09, PG-10): die Motive der Galerien Entwurf › Hintergründe und
# Entwurf › Rahmen und Titel.  Alle Master sind verborgen: die App (src/backgrounds.rs) legt sie auf
# die Hintergrundseite der Seite; die Seitenleiste und „Weitere Shapes“ zeigen die Schablone nicht.
# Eigene Motive im NetLab-Stil (make_pages.py), keine Kopien oder Nachahmungen von Visios Motiven.
stencil: Backgrounds and Borders
file: backgrounds
name.de: Hintergründe und Rahmen
name.en: Backgrounds and borders
name.es: Fondos y bordes
name.it: Sfondi e bordi
name.fr: Arrière-plans et bordures
category: extras
masters: {masters}
"""


def write(path, text):
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


def main():
    os.makedirs(OUT, exist_ok=True)
    stems = [m[0] for m in MASTERS]
    for old in os.listdir(OUT):
        if old.endswith(".master") and old[:-7] not in stems:
            os.remove(os.path.join(OUT, old))
    write(os.path.join(OUT, "stencil.txt"), STENCIL.format(gen=GEN, masters=", ".join(stems)))
    for stem, name_u, kind, names, prs, comment, user, parts in MASTERS:
        what = "Hintergrund" if kind == "background" else "Rahmen und Titel"
        s = GEN + f"# {what} „{names['de']}“ (JD22, {'PG-09' if kind == 'background' else 'PG-10'}):\n# {comment}\n"
        s += f"master: {name_u}\n" + tr(names, "name") + tr(prs, "prompt")
        s += "hidden: true\nsize: 297 mm x 210 mm\nsize.us: 11 in x 8.5 in\n"
        s += f"include: ../pages_common/page.inc, ../pages_common/{kind}.inc\n"
        if user:
            s += "\n[User]\n" + user
        s += "".join(parts)
        write(os.path.join(OUT, stem + ".master"), s)
    print(f"wrote {len(MASTERS)} masters to {OUT}")


if __name__ == "__main__":
    main()

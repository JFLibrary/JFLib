#!/usr/bin/env python3
# wf_icons.py -- (JD39) the icons of the wireframe and website stencils, drawn here as SVG (own
# drawings of commonly used motifs; nothing from Visio's stencils): UI icons (SH-228), media icons
# (SH-235), pointers and gestures (SH-229) and the content types of a site map (SH-262).  Used by
# make_wireframe.py; not a generator itself.
#
# An icon is a line drawing on a 24 x 24 grid in the wireframe grey (#595959, 1.5 units, round
# caps); a few parts are filled (dots, play triangles).  Pointers are white with a dark outline,
# gestures a hand on a 48 x 48 grid with marks for the motion.  The SVG goes next to the master
# (svg:), the build tool makes the geometry (stencils/README.md › "SVG-Grafik").

import math

from wf_common import WM, T, P, px, five, INK

STROKE = 'fill="none" stroke="#595959" stroke-width="1.5" stroke-linecap="round"'
FILL = 'fill="#595959" stroke="none"'
OUTLINE = 'fill="#FFFFFF" stroke="#404040" stroke-width="1.2" stroke-linecap="round"'
NOFILL = 'fill="none"'


def svg(body, vb=24):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {vb} {vb}">\n{body}\n</svg>\n'


def g(body, attrs=STROKE):
    return f'<g {attrs}>\n{body}\n</g>'


def path(d, attrs=None):
    return f'<path d="{d}"/>' if attrs is None else f'<path d="{d}" {attrs}/>'


def circ(cx, cy, r, attrs=None):
    a = f' {attrs}' if attrs else ''
    return f'<circle cx="{cx}" cy="{cy}" r="{r}"{a}/>'


def gear(cx, cy, ro, ri, teeth, rh):
    """a gear: teeth between radii ri and ro, a hole of radius rh"""
    pts = []
    for k in range(teeth):
        a0 = 2 * math.pi * k / teeth
        da = 2 * math.pi / teeth
        for f, r in ((0.0, ri), (0.18, ro), (0.5, ro), (0.68, ri)):
            a = a0 + f * da
            pts.append((cx + r * math.cos(a), cy + r * math.sin(a)))
    d = "M" + " L".join(f"{x:.2f} {y:.2f}" for x, y in pts) + " Z"
    return path(d) + circ(cx, cy, rh)


# the pointing hand on a 24 grid (y down): index finger up, three knuckles, thumb to the left
HAND = ("M9 14.5 V4.2 A1.6 1.6 0 0 1 12.2 4.2 V10.2 A1.5 1.5 0 0 1 15.2 10.2 V11.2 A1.5 1.5 0 0 1 18.2 11.2 V12.2 "
        "A1.45 1.45 0 0 1 21 12.6 V16 C21 19.5 18.8 22 15.5 22 H13 C10.8 22 9.6 21 8.4 19.6 L4.4 15 "
        "A1.5 1.5 0 0 1 6.6 13 L9 14.5 Z")
HAND_LINES = "M12.2 11 V13.6 M15.2 11.2 V13.6 M18.2 12.2 V13.8"


def hand(tx, ty, s):
    """the hand moved to (tx, ty) and scaled by s, white with a dark outline (the fingertip is at
    (10.6, 2.6) of the hand's grid)"""
    lines = path(HAND_LINES, NOFILL)
    return (f'<g transform="translate({tx} {ty}) scale({s})" fill="#FFFFFF" stroke="#404040" stroke-width="{1.1 / s:.3f}" '
            f'stroke-linecap="round">\n{path(HAND)}\n{lines}\n</g>')


def page(fold=True):
    """a page with a folded corner on the 24 grid (the base of the site map icons)"""
    if fold:
        return path("M5.5 2 H14.5 L19.5 7 V22 H5.5 Z") + path("M14.5 2 V7 H19.5")
    return path("M5.5 2 H19.5 V22 H5.5 Z")


# ------------------------------------------------------------------------------- the tables
# The rows live in wf_icons_ui.py (SH-228), wf_icons_media.py (SH-235, SH-229) and wf_icons_site.py
# (SH-262): (file, NameU, names, keywords, svg) -- the prompt is written from the name and the family.

# ------------------------------------------------------------------------------- the masters

FAMILY = {
    # family: (size in px, prompt template, comment, text below)
    "ui": (32, T("Symbol „{}“ für Drahtmodelle. Die Beschriftung darunter ist leer, bis Sie tippen.",
                 "“{}” icon for wireframes. The label below stays empty until you type.",
                 "Icono «{}» para esquemas de página. La etiqueta de abajo queda vacía hasta que escriba.",
                 "Icona «{}» per wireframe. L'etichetta sotto resta vuota finché non si digita.",
                 "Icône « {} » pour les maquettes fonctionnelles. L'étiquette dessous reste vide jusqu'à la saisie."),
           "Symbol 32 x 32 px (6,4 mm, US 0,256 in), eigene Zeichnung im Raster 24"),
    "pointer": (32, T("Mauszeiger „{}“ für Bildschirmentwürfe.", "“{}” mouse pointer for screen mock-ups.",
                      "Puntero «{}» para maquetas de pantalla.", "Puntatore «{}» per bozze di schermate.",
                      "Pointeur « {} » pour les maquettes d'écran."),
                "Mauszeiger 32 x 32 px, weiß mit dunklem Umriss"),
    "gesture": (64, T("Touch-Geste „{}“ für mobile Drahtmodelle.", "“{}” touch gesture for mobile wireframes.",
                      "Gesto táctil «{}» para esquemas móviles.", "Gesto touch «{}» per wireframe mobili.",
                      "Geste tactile « {} » pour les maquettes mobiles."),
                "Geste 64 x 64 px: die Hand und Marken für die Bewegung"),
    "sitemap": (48, T("„{}“ in einer Websiteübersicht. Schreiben Sie den Namen oder die Adresse darunter.",
                      "“{}” in a site map. Type the name or the address below it.",
                      "«{}» en un mapa del sitio. Escriba el nombre o la dirección debajo.",
                      "«{}» in una mappa del sito. Scrivi il nome o l'indirizzo sotto.",
                      "« {} » dans un plan du site. Tapez le nom ou l'adresse dessous."),
                "Inhaltsart einer Websiteübersicht 48 x 48 px, Name oder Adresse darunter"),
}


def icon_master(family, row, visio=None):
    """the master of an icon row; returns (master, {svg file: text})"""
    file, nu, names, keywords, text = row
    size, prompt, comment = FAMILY[family]
    prompts = {l: prompt[l].format(names[l]) for l in prompt}
    kw = {l: keywords[l] for l in keywords}
    com = f"{names['de']}: {comment}."
    if visio:
        com += f"\nVisio: „{visio}“."
    m = WM(file, nu, names, prompts, kw, com, size, size, svg=f"{file}.svg")
    m.cells(LockAspect="1", LockThemeColors="1", LockThemeEffects="1", ShdwPattern="0")
    # the label: centred below the icon, its own lettering (dark grey, 7 pt)
    m.cell("TxtWidth", "Width*3")
    m.cell("TxtHeight", P(16))
    m.cell("TxtPinX", "Width*0.5")
    m.cell("TxtPinY", "0")
    m.cell("TxtLocPinX", "TxtWidth*0.5")
    m.cell("TxtLocPinY", "TxtHeight")
    m.cell("VerticalAlign", "0")
    for c in ("LeftMargin", "RightMargin", "TopMargin", "BottomMargin"):
        m.cell(c, "0")
    m.char(Color=INK, Size="7 pt", Style="0")
    m.para(HorzAlign="1", SpBefore="0 pt", SpAfter="0 pt")
    m.conn("Width*0.5", "0", 0, 1).conn("Width", "Height*0.5", -1, 0).conn("Width*0.5", "Height", 0, -1).conn("0", "Height*0.5", 1, 0)
    return m, {f"{file}.svg": text}


def icons(family, rows):
    """the masters of a table and their SVG files"""
    ms, svgs = [], {}
    for r in rows:
        m, s = icon_master(family, r)
        ms.append(m)
        svgs.update(s)
    return ms, svgs

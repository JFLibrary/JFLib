#!/usr/bin/env python3
# make_signs.py -- (JD31) writes the stencil stencils/signs (SH-274 Symbole).  Deterministic; run it after a
# change here and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_signs.py
#
# Own pictograms.  The sign shapes and safety colours follow ISO 3864-1 (circle with bar for
# prohibition, triangle for warning, circle for mandatory action, square for safe condition): their
# colours are their meaning and therefore fixed (a justified exception of the style rules, like the
# traffic lights of the data graphics).  "Recycling 1" (circular arrows) is not built (FEATURES 4.13,
# trademark).  The weather symbols take fill and line from the design.  Symbols are sizes on paper.
#
# (JD31, the whole list; the user's decision: own pictograms in an own shape, no tracing of the
# graphics of ISO 7000/7001/7010.)
# - Safety signs only as ISO 3864-1 shapes and colours (red #C1121C, yellow #F9A800, black, white, fixed
#   because the colour is the sign's meaning): zone (red ring), no smoking (prohibition sign over an own
#   cigarette on white), radioactive and biohazard (the public-domain trefoil and biohazard symbol, own
#   drawings, in the warning sign's yellow triangle).  Groups: the white or black base is the group's
#   own geometry behind its parts (DisplayMode 1), one colour per part, SelectMode 0.
# - Guidance pictograms (traffic, WC, food and drink, accommodation, services, ways and places, waste
#   bin, fragile) all on one square field: the group fills the field solid in the variant colour
#   (THEMEVAL(QuickStyleFillColor), as the orgchart cards' edge, also solid in Kontrast), the part
#   "Pictogram" draws the pictogram in the design's light colour.  Plain, angular shapes; every
#   surface a figure of its own beside the others (gaps, never on top: Visio fills even-odd), small
#   inner forms (windows, keys) as holes (two or more: a Geometry section each, split_holes); arcs
#   only for round things (heads, wheels).  "Square field"
#   is the empty field.
# - Weather and the recycling triangle free like Sun and Rain: fill and line from the design (Normal).

import math

from plans_common import Master, write_stencil, LANGS, q, n, moveto, lineto, earcto, ellipse, rect, poly, seg, W, H

GEN = "make_signs.py"
RED, YELLOW, BLACK, WHITE = "#C1121C", "#F9A800", "#1E1E1E", "#FFFFFF"


def kw(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


def sign(file, name_u, names, prompts, keywords, comment, w=20, h=20):
    m = Master(file, name_u, names, prompts, keywords, comment=comment)
    m.cells(Width=(f"{n(w)} mm", f"{n(w / 25)} in"), Height=(f"{n(h)} mm", f"{n(h / 25)} in"))
    return m


def prohibition():
    m = sign("prohibition", "Prohibition sign",
             kw("Verbotsschild", "Prohibition sign", "Señal de prohibición", "Segnale di divieto", "Panneau d'interdiction"),
             kw("Verbotszeichen nach ISO 3864-1: roter Ring mit Querbalken auf Weiß; ein Piktogramm darunter legen.",
                "Prohibition sign after ISO 3864-1: red ring with a bar on white; put a pictogram under it.",
                "Señal de prohibición según ISO 3864-1: anillo rojo con barra sobre blanco.",
                "Segnale di divieto secondo ISO 3864-1: anello rosso con barra su bianco.",
                "Panneau d'interdiction selon ISO 3864-1 : anneau rouge avec barre sur blanc."),
             kw("Verbot, Verbotszeichen, Schild, Sicherheitszeichen", "prohibition, sign, safety sign", "prohibición, señal",
                "divieto, segnale", "interdiction, panneau"),
             "Verbotsschild (SH-274, ISO 3864-1): Ring (Breite 10 % des Durchmessers), Balken unter 45°; feste Farben.")
    m.cells(FillForegnd=RED, LinePattern="0", FillPattern="1")
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5"), ellipse("Width*0.5", "Height*0.5", "Width*0.4", "Height*0.4")],
           noline=True, comment="Ring")
    a, b = 0.4 * math.cos(math.pi / 4), 0.04
    pts = [(-a - b, a - b), (-a + b, a + b), (a + b, -a + b), (a - b, -a - b)]
    m.geom(poly([(f"Width*{n(0.5 + x)}", f"Height*{n(0.5 + y)}") for x, y in pts]), noline=True, comment="Balken")
    return m


def warning():
    m = sign("warning", "Warning sign",
             kw("Warnschild", "Warning sign", "Señal de advertencia", "Segnale di avvertimento", "Panneau d'avertissement"),
             kw("Warnzeichen nach ISO 3864-1: gelbes Dreieck mit schwarzem Rand, Ausrufezeichen.",
                "Warning sign after ISO 3864-1: yellow triangle with a black border, exclamation mark.",
                "Señal de advertencia según ISO 3864-1: triángulo amarillo con borde negro.",
                "Segnale di avvertimento secondo ISO 3864-1: triangolo giallo con bordo nero.",
                "Panneau d'avertissement selon ISO 3864-1 : triangle jaune à bord noir."),
             kw("Warnung, Warnzeichen, Achtung, Gefahr, Schild", "warning, caution, danger, sign", "advertencia, peligro, señal",
                "avvertimento, pericolo, segnale", "avertissement, danger, panneau"),
             "Warnschild (SH-274, ISO 3864-1): schwarzes Dreieck, gelbes Innendreieck, Ausrufezeichen (Strich und\n"
             "Punkt); feste Farben.", w=22, h=19.5)
    m.cells(FillForegnd=BLACK, LinePattern="0", FillPattern="1", SelectMode="0", DisplayMode="1")
    inner = [("Width*0.12", "Height*0.065"), ("Width*0.88", "Height*0.065"), ("Width*0.5", "Height*0.84")]
    m.geom(poly([("0", "0"), ("Width", "0"), ("Width*0.5", "Height")]) + poly(inner), noline=True, comment="schwarzer Rand (Loch innen)")
    head = "\n[Shape]\nFillForegnd = {}\nFillPattern = 1\nLinePattern = 0\n\n[Geometry]\nNoLine = TRUE\n"
    m.part("Field", head.format(YELLOW) + "".join(poly(inner)))
    bar = poly([("Width*0.46", "Height*0.62"), ("Width*0.54", "Height*0.62"), ("Width*0.52", "Height*0.3"), ("Width*0.48", "Height*0.3")])
    mark = head.format(BLACK) + "".join(bar)
    mark += "\n[Geometry]\nNoLine = TRUE\n" + ellipse("Width*0.5", "Height*0.2", "Width*0.04", "Width*0.04")
    m.part("Mark", mark)
    return m


def sun():
    m = sign("sun", "Sun", kw("Sonne", "Sun", "Sol", "Sole", "Soleil"),
             kw("Wettersymbol Sonne.", "Weather symbol sun.", "Símbolo meteorológico sol.", "Simbolo meteo sole.", "Symbole météo soleil."),
             kw("Sonne, Wetter, sonnig, Symbol", "sun, weather, sunny, symbol", "sol, tiempo, soleado", "sole, meteo, soleggiato",
                "soleil, météo, ensoleillé"),
             "Sonne (SH-274): Scheibe und acht Strahlen als getrennte Flächen; Farben aus dem Design.")
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.25", "Height*0.25")], comment="Scheibe")
    for k in range(8):
        a = math.pi * 2 * k / 8
        ca, sa = math.cos(a), math.sin(a)
        r0, r1, hw = 0.32, 0.5, 0.045
        pts = [(0.5 + r0 * ca - hw * sa, 0.5 + r0 * sa + hw * ca), (0.5 + r1 * ca, 0.5 + r1 * sa), (0.5 + r0 * ca + hw * sa, 0.5 + r0 * sa - hw * ca)]
        m.geom(poly([(f"Width*{n(x)}", f"Height*{n(y)}") for x, y in pts]), comment="Strahlen" if k == 0 else None)
    return m


def rain():
    m = sign("rain", "Rain", kw("Regen", "Rain", "Lluvia", "Pioggia", "Pluie"),
             kw("Wettersymbol Regen: Wolke mit Tropfen.", "Weather symbol rain: cloud with drops.", "Símbolo meteorológico lluvia.",
                "Simbolo meteo pioggia.", "Symbole météo pluie."),
             kw("Regen, Wolke, Wetter, Niederschlag", "rain, cloud, weather, precipitation", "lluvia, nube, tiempo", "pioggia, nuvola, meteo",
                "pluie, nuage, météo"),
             "Regen (SH-274): Wolke aus drei Bögen über einer Grundlinie, drei schräge Tropfen.")
    m.geom([moveto("Width*0.15", "Height*0.4"), lineto("Width*0.85", "Height*0.4"),
            earcto("Width*0.82", "Height*0.68", "Width*0.92", "Height*0.53"),
            earcto("Width*0.45", "Height*0.82", "Width*0.66", "Height*0.86"),
            earcto("Width*0.15", "Height*0.4", "Width*0.16", "Height*0.64")], comment="Wolke")
    for x in (0.3, 0.5, 0.7):
        m.geom(poly([(f"Width*{n(x)}", "Height*0.32"), (f"Width*{n(x - 0.08)}", "Height*0.1"), (f"Width*{n(x - 0.03)}", "Height*0.08")]),
               comment="Tropfen" if x == 0.3 else None)
    return m


# =============================================================================== the rest of SH-274

LIGHT = 'THEMEGUARD(THEMEVAL("Light"))'
PART = "\n[Shape]\nFillForegnd = {}\nFillPattern = 1\nLinePattern = 0\n"


def F(x, y):
    """a point in fractions of the box"""
    return (W(x), H(y))


def P(pts, holes=()):
    """a filled figure (fractions of the box) with holes"""
    rows = poly([F(x, y) for x, y in pts])
    for h in holes:
        rows += poly([F(x, y) for x, y in h])
    return rows


def box(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def R(x0, y0, x1, y1, holes=()):
    return P(box(x0, y0, x1, y1), holes)


def C(cx, cy, r):
    """a disc; both radii from the width, so it stays round"""
    return [ellipse(W(cx), H(cy), W(r), W(r))]


def split_holes(rows):
    """(Visio check) a figure with more than one hole as one Geometry section per sub-path: Visio fills a
    section's sub-paths as one path whose jumps from one MoveTo to the next are edges, so with two holes or
    more it drew slivers between them (one hole: the jump there and back cancels); the sections of a shape
    are filled together even-odd, here and in Visio, so the holes stay holes"""
    subs = []
    for r in rows:
        if r.startswith("MoveTo") or not subs:
            subs.append([r])
        else:
            subs[-1].append(r)
    return subs if len(subs) > 2 else [rows]


def part_text(color, pieces):
    s = PART.format(color)
    for rows, com in pieces:
        for k, sub in enumerate(split_holes(rows)):
            note = com if k == 0 else None
            s += (f"\n# {note}\n" if note else "\n") + "[Geometry]\nNoLine = TRUE\n" + "".join(sub)
    return s


# ------------------------------------------------------------------------------- safety signs (ISO 3864-1)

RING = [ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5"), ellipse("Width*0.5", "Height*0.5", "Width*0.4", "Height*0.4")]


def bar_rows():
    a, b = 0.4 * math.cos(math.pi / 4), 0.04
    pts = [(-a - b, a - b), (-a + b, a + b), (a + b, -a + b), (a - b, -a - b)]
    return poly([(f"Width*{n(0.5 + x)}", f"Height*{n(0.5 + y)}") for x, y in pts])


def zone():
    m = sign("zone", "Zone", kw("Zone", "Zone", "Zona", "Zona", "Zone"),
             kw("Roter Kreisrahmen in der Sicherheitsfarbe nach ISO 3864-1, innen frei für ein Piktogramm oder eine Zahl.",
                "Red circular frame in the safety colour after ISO 3864-1, free inside for a pictogram or a number.",
                "Marco circular rojo en el color de seguridad según ISO 3864-1, libre por dentro para un pictograma o un número.",
                "Cornice circolare rossa nel colore di sicurezza secondo ISO 3864-1, libera all'interno per un pittogramma o un numero.",
                "Cadre circulaire rouge dans la couleur de sécurité selon ISO 3864-1, libre à l'intérieur pour un pictogramme ou un nombre."),
             kw("Zone, Kreisrahmen, Ring, Schild, Sicherheitszeichen, ISO 3864", "zone, circular frame, ring, sign, safety sign, ISO 3864",
                "zona, marco circular, anillo, señal, ISO 3864", "zona, cornice circolare, anello, segnale, ISO 3864",
                "zone, cadre circulaire, anneau, panneau, ISO 3864"),
             "Zone (SH-274, ISO 3864-1): der rote Ring des Verbotsschilds ohne Balken (Breite 10 % des Durchmessers), innen\n"
             "offen; feste Farbe.")
    m.cells(FillForegnd=RED, LinePattern="0", FillPattern="1")
    m.geom(RING, noline=True, comment="Ring")
    return m


def no_smoking():
    m = sign("no_smoking", "No smoking",
             kw("Rauchverbot", "No smoking", "Prohibido fumar", "Vietato fumare", "Interdiction de fumer"),
             kw("Verbotszeichen nach ISO 3864-1 mit einer Zigarette: roter Ring und Balken über schwarzem Piktogramm auf Weiß.",
                "Prohibition sign after ISO 3864-1 with a cigarette: red ring and bar over a black pictogram on white.",
                "Señal de prohibición según ISO 3864-1 con un cigarrillo: anillo y barra rojos sobre pictograma negro en blanco.",
                "Segnale di divieto secondo ISO 3864-1 con una sigaretta: anello e barra rossi su pittogramma nero in bianco.",
                "Panneau d'interdiction selon ISO 3864-1 avec une cigarette : anneau et barre rouges sur pictogramme noir sur blanc."),
             kw("Rauchverbot, Rauchen verboten, Nichtraucher, Zigarette, Verbot, Schild", "no smoking, smoking prohibited, cigarette, prohibition, sign",
                "prohibido fumar, no fumar, cigarrillo, prohibición, señal", "vietato fumare, sigaretta, divieto, segnale",
                "interdiction de fumer, défense de fumer, cigarette, interdiction, panneau"),
             "Rauchverbot (SH-274, ISO 3864-1): Gruppe; weiße Scheibe (Gruppe), Teil Cigarette (schwarz: Filter links,\n"
             "Zigarette, Rauch über dem glühenden Ende rechts, je eine Fläche), Teil Ring (rot: Ring und Balken wie das\n"
             "Verbotsschild) darüber; feste Farben.")
    m.cells(FillForegnd=WHITE, LinePattern="0", FillPattern="1", SelectMode="0", DisplayMode="1")
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")], noline=True, comment="weißer Grund")
    # the filter left, the burning end and its smoke right, beside the bar (top left to bottom right)
    smoke_l = [(0.725, 0.555), (0.76, 0.615), (0.725, 0.675), (0.76, 0.735)]
    smoke = smoke_l + [(x + 0.035, y) for x, y in reversed(smoke_l)]
    m.part("Cigarette", part_text(BLACK, [(R(0.2, 0.43, 0.31, 0.51), "Filter"), (R(0.335, 0.43, 0.8, 0.51), "Zigarette"),
                                          (P(smoke), "Rauch")]))
    m.part("Ring", part_text(RED, [(RING, "Ring"), (bar_rows(), "Balken")]))
    return m


def warning_frame(m):
    """the warning sign's black triangle with the yellow field (part Field), as warning()"""
    m.cells(FillForegnd=BLACK, LinePattern="0", FillPattern="1", SelectMode="0", DisplayMode="1")
    inner = [("Width*0.12", "Height*0.065"), ("Width*0.88", "Height*0.065"), ("Width*0.5", "Height*0.84")]
    m.geom(poly([("0", "0"), ("Width", "0"), ("Width*0.5", "Height")]) + poly(inner), noline=True, comment="schwarzer Rand (Loch innen)")
    m.part("Field", PART.format(YELLOW) + "\n[Geometry]\nNoLine = TRUE\n" + "".join(poly(inner)))
    return m


# the middle of the yellow field's incircle (fractions of the height) and offsets in the width, so the
# round symbols stay round
CY = 0.318


def at(dx, dy):
    """a point dx, dy (fractions of the width) from the middle of the field"""
    def add(base, k):
        return f"{base}+Width*{n(k)}" if k >= 0 else f"{base}-Width*{n(-k)}"
    return (add("Width*0.5", dx), add(f"Height*{n(CY)}", dy))


def polar(r, deg):
    a = math.radians(deg)
    return at(r * math.cos(a), r * math.sin(a))


def radioactive():
    m = sign("radioactive", "Radioactive",
             kw("Radioaktiv", "Radioactive", "Radiactivo", "Radioattivo", "Radioactif"),
             kw("Warnzeichen nach ISO 3864-1 mit dem Strahlenwarnzeichen (Flügelrad): gelbes Dreieck mit schwarzem Rand.",
                "Warning sign after ISO 3864-1 with the radiation trefoil: yellow triangle with a black border.",
                "Señal de advertencia según ISO 3864-1 con el trébol de radiación: triángulo amarillo con borde negro.",
                "Segnale di avvertimento secondo ISO 3864-1 con il trifoglio delle radiazioni: triangolo giallo con bordo nero.",
                "Panneau d'avertissement selon ISO 3864-1 avec le trèfle de radioactivité : triangle jaune à bord noir."),
             kw("Radioaktiv, Strahlung, Radioaktivität, Strahlenwarnzeichen, Warnung, Gefahr", "radioactive, radiation, trefoil, warning, danger",
                "radiactivo, radiación, trébol, advertencia, peligro", "radioattivo, radiazioni, trifoglio, avvertimento, pericolo",
                "radioactif, rayonnement, trèfle, avertissement, danger"),
             "Radioaktiv (SH-274, ISO 3864-1): Warnschild mit dem Flügelrad (gemeinfrei, eigene Zeichnung): Scheibe mit\n"
             "Radius R, drei Flügel von 1,5 R bis 5 R zu je 60° (einer nach unten), mittig im Inkreis des gelben Felds;\n"
             "feste Farben.", w=22, h=19.5)
    warning_frame(m)
    r = 0.04
    pieces = [([ellipse("Width*0.5", f"Height*{n(CY)}", f"Width*{n(r)}", f"Width*{n(r)}")], "Scheibe")]
    for k, a in enumerate((270, 30, 150)):
        ri, ro = 1.5 * r, 5 * r
        rows = [moveto(*polar(ri, a - 30)), lineto(*polar(ro, a - 30)), earcto(*polar(ro, a + 30), *polar(ro, a)),
                lineto(*polar(ri, a + 30)), earcto(*polar(ri, a - 30), *polar(ri, a))]
        pieces.append((rows, "Flügel" if k == 0 else None))
    m.part("Mark", part_text(BLACK, pieces))
    return m


def biohazard():
    m = sign("biohazard", "Biohazard",
             kw("Biogefährdung", "Biohazard", "Riesgo biológico", "Rischio biologico", "Danger biologique"),
             kw("Warnzeichen nach ISO 3864-1 mit dem Symbol für Biogefährdung: gelbes Dreieck mit schwarzem Rand.",
                "Warning sign after ISO 3864-1 with the biohazard symbol: yellow triangle with a black border.",
                "Señal de advertencia según ISO 3864-1 con el símbolo de riesgo biológico: triángulo amarillo con borde negro.",
                "Segnale di avvertimento secondo ISO 3864-1 con il simbolo di rischio biologico: triangolo giallo con bordo nero.",
                "Panneau d'avertissement selon ISO 3864-1 avec le symbole de danger biologique : triangle jaune à bord noir."),
             kw("Biogefährdung, Lebensgefahr, Biologische Gefahr, Infektion, Warnung, Gefahr", "biohazard, biological hazard, infection, warning, danger",
                "riesgo biológico, peligro biológico, infección, advertencia", "rischio biologico, pericolo biologico, infezione, avvertimento",
                "danger biologique, risque biologique, infection, avertissement"),
             "Biogefährdung (SH-274, ISO 3864-1): Warnschild mit dem Symbol für Biogefährdung (gemeinfrei, eigene\n"
             "Zeichnung): drei Sicheln (Kreis Radius u um 0,7 u aus der Mitte, ausgespart ein Kreis Radius 0,75 u um 1,05 u,\n"
             "nach außen offen), ein Ring (0,95 bis 1,13 u) und das gelbe Loch in der Mitte (0,22 u); die Sicheln überlappen\n"
             "sich, darum je ein Teil (Visio füllt in einem Shape gerade-ungerade); feste Farben.", w=22, h=19.5)
    warning_frame(m)
    u = 0.12
    for k, th in enumerate((90, 210, 330)):
        t = math.radians(th)

        def pt(a, b):
            return at(u * (a * math.cos(t) - b * math.sin(t)), u * (a * math.sin(t) + b * math.cos(t)))
        rows = [moveto(*pt(1.5, 0.6)), earcto(*pt(1.5, -0.6), *pt(-0.3, 0)), earcto(*pt(1.5, 0.6), *pt(0.3, 0))]
        m.part(f"Crescent{k + 1}", part_text(BLACK, [(rows, "Sichel")]))
    c = ("Width*0.5", f"Height*{n(CY)}")
    m.part("Ring", part_text(BLACK, [([ellipse(*c, f"Width*{n(1.13 * u)}", f"Width*{n(1.13 * u)}"),
                                       ellipse(*c, f"Width*{n(0.95 * u)}", f"Width*{n(0.95 * u)}")], "Ring")]))
    m.part("Hole", part_text(YELLOW, [([ellipse(*c, f"Width*{n(0.22 * u)}", f"Width*{n(0.22 * u)}")], "Loch in der Mitte")]))
    return m


# ------------------------------------------------------------------------------- pictograms on a square field

def field_sign(file, name_u, names, desc, keywords, comment, pieces):
    """a guidance pictogram: the square field in the variant colour, the pictogram (pieces: (rows, comment))
    in the design's light colour as the part Pictogram"""
    prompts = {"de": f"Piktogramm „{names['de']}“: {desc['de']} auf quadratischem Feld; Farben aus dem Design.",
               "en": f"Pictogram “{names['en']}”: {desc['en']} on a square field; colours from the design.",
               "es": f"Pictograma «{names['es']}»: {desc['es']} sobre un campo cuadrado; colores del tema.",
               "it": f"Pittogramma «{names['it']}»: {desc['it']} su un campo quadrato; colori del tema.",
               "fr": f"Pictogramme « {names['fr']} » : {desc['fr']} sur un champ carré ; couleurs du thème."}
    tail = kw("Piktogramm, Schild", "pictogram, sign", "pictograma, señal", "pittogramma, segnale", "pictogramme, panneau")
    keys = {l: keywords[l] + ", " + tail[l] for l in LANGS}
    m = sign(file, name_u, names, prompts, keys, comment)
    m.cells(QuickStyleFillColor="100", QuickStyleLineColor="100", FillForegnd="THEMEGUARD(THEMEVAL(QuickStyleFillColor))",
            FillBkgnd="FillForegnd", FillPattern="1", LinePattern="0")
    m.geom(rect("0", "0", "Width", "Height"), noline=True, comment="das Feld in der Variantenfarbe (voll, auch in Kontrast)")
    if pieces:
        m.cells(SelectMode="0", DisplayMode="1")
        m.part("Pictogram", part_text(LIGHT, pieces))
    return m


def rotated(pts, deg, c=(0.5, 0.5)):
    a = math.radians(deg)
    ca, sa = math.cos(a), math.sin(a)
    return [(c[0] + (x - c[0]) * ca - (y - c[1]) * sa, c[1] + (x - c[0]) * sa + (y - c[1]) * ca) for x, y in pts]


def mirrored(right):
    """a figure symmetric to x = 0.5 from its right half (from the top down to the axis)"""
    return right + [(1 - x, y) for x, y in reversed(right) if x != 0.5]


def airport():
    plane = mirrored([(0.5, 0.88), (0.535, 0.8), (0.535, 0.6), (0.86, 0.44), (0.86, 0.37), (0.535, 0.47), (0.535, 0.27), (0.65, 0.19),
                      (0.65, 0.14), (0.5, 0.18)])
    return field_sign("airport", "Airport", kw("Flughafen", "Airport", "Aeropuerto", "Aeroporto", "Aéroport"),
                      kw("ein Flugzeug, schräg nach oben", "an aeroplane heading up and right", "un avión en diagonal hacia arriba",
                         "un aereo in diagonale verso l'alto", "un avion en diagonale vers le haut"),
                      kw("Flughafen, Flugzeug, Flug, Verkehr", "airport, aeroplane, plane, flight, transport", "aeropuerto, avión, vuelo, transporte",
                         "aeroporto, aereo, volo, trasporti", "aéroport, avion, vol, transport"),
                      "Flughafen (SH-274): Flugzeug in Draufsicht aus geraden Kanten (eine Fläche), um 45° gedreht.",
                      [(P(rotated(plane, -45)), "Flugzeug")])


def rail():
    body = [(0.14, 0.34), (0.84, 0.34), (0.88, 0.44), (0.88, 0.56), (0.76, 0.7), (0.14, 0.7)]
    holes = [box(0.2, 0.5, 0.32, 0.62), box(0.38, 0.5, 0.5, 0.62), box(0.56, 0.5, 0.68, 0.62),
             [(0.74, 0.5), (0.84, 0.5), (0.84, 0.55), (0.765, 0.635), (0.74, 0.635)]]
    pieces = [(P(body, holes), "Wagen mit Fenstern (Löcher)")]
    pieces += [(C(x, 0.27, 0.05), "Räder" if x == 0.26 else None) for x in (0.26, 0.4, 0.58, 0.72)]
    pieces.append((R(0.1, 0.16, 0.92, 0.2), "Schiene"))
    return field_sign("rail", "Rail transport", kw("Schienenverkehr", "Rail transport", "Ferrocarril", "Ferrovia", "Chemin de fer"),
                      kw("ein Zug von der Seite auf dem Gleis", "a train seen from the side on its track", "un tren visto de lado sobre la vía",
                         "un treno visto di lato sul binario", "un train vu de côté sur la voie"),
                      kw("Schienenverkehr, Bahn, Zug, Bahnhof, Verkehr", "rail transport, railway, train, station, transport",
                         "ferrocarril, tren, estación, transporte", "ferrovia, treno, stazione, trasporti", "chemin de fer, train, gare, transport"),
                      "Schienenverkehr (SH-274): Triebwagen von der Seite mit Fenstern als Löchern, vier Räder, Schiene.", pieces)


def bus_stop():
    body = [(0.27, 0.26), (0.73, 0.26), (0.73, 0.8), (0.69, 0.84), (0.31, 0.84), (0.27, 0.8)]
    holes = [box(0.32, 0.52, 0.68, 0.76), box(0.36, 0.785, 0.64, 0.81), box(0.32, 0.32, 0.39, 0.38), box(0.61, 0.32, 0.68, 0.38)]
    pieces = [(P(body, holes), "Bus von vorn: Scheibe, Zielanzeige, Lichter (Löcher)"),
              (R(0.31, 0.16, 0.41, 0.24), "Räder"), (R(0.59, 0.16, 0.69, 0.24), None),
              (R(0.215, 0.62, 0.25, 0.74), "Spiegel"), (R(0.75, 0.62, 0.785, 0.74), None)]
    return field_sign("bus_stop", "Bus stop", kw("Bushaltestelle", "Bus stop", "Parada de autobús", "Fermata dell'autobus", "Arrêt de bus"),
                      kw("ein Bus von vorn", "a bus seen from the front", "un autobús visto de frente", "un autobus visto di fronte",
                         "un bus vu de face"),
                      kw("Bushaltestelle, Bus, Haltestelle, Omnibus, Verkehr", "bus stop, bus, stop, coach, transport",
                         "parada de autobús, autobús, parada, transporte", "fermata dell'autobus, autobus, fermata, trasporti",
                         "arrêt de bus, bus, autobus, arrêt, transport"),
                      "Bushaltestelle (SH-274): Bus von vorn mit Scheibe, Zielanzeige und Lichtern als Löchern, Räder, Spiegel.", pieces)


def person(kind):
    head = (C(0.5, 0.775, 0.075), "Kopf")
    arms = [(R(0.3, 0.42, 0.355, 0.66), "Arme"), (R(0.645, 0.42, 0.7, 0.66), None)]
    if kind == "men":
        body = [(0.38, 0.66), (0.62, 0.66), (0.62, 0.4), (0.57, 0.4), (0.57, 0.15), (0.515, 0.15), (0.515, 0.4), (0.485, 0.4),
                (0.485, 0.15), (0.43, 0.15), (0.43, 0.4), (0.38, 0.4)]
        return [head, (P(body), "Rumpf und Beine")] + arms
    dress = [(0.4, 0.66), (0.6, 0.66), (0.58, 0.52), (0.66, 0.29), (0.34, 0.29), (0.42, 0.52)]
    return [head, (P(dress), "Kleid"), (R(0.44, 0.15, 0.485, 0.26), "Beine"), (R(0.515, 0.15, 0.56, 0.26), None)] + arms


WC = kw("WC, Toilette", "WC, toilet", "aseo, baño", "WC, bagno", "WC, toilettes")


def men():
    return field_sign("men", "Men", kw("Herren", "Men", "Caballeros", "Uomini", "Hommes"),
                      kw("ein Mann", "a man", "un hombre", "un uomo", "un homme"),
                      {l: v + ", " + WC[l] for l, v in kw("Herren, Männer, Mann", "men, gentlemen, man", "caballeros, hombres, hombre",
                                                         "uomini, signori, uomo", "hommes, messieurs, homme").items()},
                      "Herren (SH-274): eckige Figur, Rumpf und Beine eine Fläche, Arme daneben mit Fuge, runder Kopf.", person("men"))


def women():
    return field_sign("women", "Women", kw("Frauen", "Women", "Señoras", "Donne", "Femmes"),
                      kw("eine Frau", "a woman", "una mujer", "una donna", "une femme"),
                      {l: v + ", " + WC[l] for l, v in kw("Frauen, Damen, Frau", "women, ladies, woman", "señoras, mujeres, mujer",
                                                         "donne, signore, donna", "femmes, dames, femme").items()},
                      "Frauen (SH-274): eckige Figur mit Kleid (Trapez), Beine und Arme daneben mit Fuge, runder Kopf.", person("women"))


def accessible():
    body = [(0.36, 0.71), (0.44, 0.71), (0.44, 0.585), (0.68, 0.585), (0.68, 0.3), (0.75, 0.3), (0.75, 0.24), (0.62, 0.24),
            (0.62, 0.52), (0.36, 0.52)]
    pieces = [(C(0.4, 0.8, 0.065), "Kopf"), (P(body), "Rumpf und Beine (sitzend)"), (R(0.46, 0.625, 0.58, 0.665), "Arm"),
              (C(0.42, 0.32, 0.17) + C(0.42, 0.32, 0.125), "Rad (Ring)")]
    return field_sign("accessible", "Accessible", kw("Barrierefrei", "Accessible", "Accesible", "Accessibile", "Accessible"),
                      kw("eine Person im Rollstuhl", "a person in a wheelchair", "una persona en silla de ruedas",
                         "una persona in sedia a rotelle", "une personne en fauteuil roulant"),
                      kw("Barrierefrei, Behindert, Rollstuhl, Rollstuhlfahrer, WC, Zugang", "accessible, disabled, wheelchair, access, WC",
                         "accesible, discapacidad, silla de ruedas, acceso", "accessibile, disabili, sedia a rotelle, accesso",
                         "accessible, handicapé, fauteuil roulant, accès"),
                      "Barrierefrei (SH-274, „Behindert“): sitzende eckige Figur, das Rad als Ring daneben mit Fuge.", pieces)


def coffee():
    cup = [(0.3, 0.58), (0.64, 0.58), (0.6, 0.3), (0.34, 0.3)]
    handle = [(0.66, 0.54), (0.77, 0.54), (0.77, 0.38), (0.645, 0.38), (0.645, 0.43), (0.72, 0.43), (0.72, 0.49), (0.66, 0.49)]
    steam = [[(x, 0.64), (x + 0.03, 0.64), (x + 0.05, y), (x + 0.02, y)] for x, y in ((0.38, 0.78), (0.455, 0.8), (0.53, 0.78))]
    pieces = [(P(cup), "Tasse"), (P(handle), "Henkel"), (R(0.22, 0.23, 0.72, 0.27), "Untertasse")]
    pieces += [(P(s), "Dampf" if i == 0 else None) for i, s in enumerate(steam)]
    return field_sign("coffee", "Coffee", kw("Kaffee", "Coffee", "Café", "Caffè", "Café"),
                      kw("eine dampfende Tasse auf der Untertasse", "a steaming cup on its saucer", "una taza humeante sobre su platillo",
                         "una tazza fumante sul piattino", "une tasse fumante sur sa soucoupe"),
                      kw("Kaffee, Café, Tasse, Getränk, Gastronomie", "coffee, café, cup, drink, catering", "café, cafetería, taza, bebida",
                         "caffè, bar, tazza, bevanda", "café, tasse, boisson, restauration"),
                      "Kaffee (SH-274): Tasse (Trapez), eckiger Henkel, Untertasse und drei schräge Dampfstriche, alle mit Fuge.", pieces)


def restaurant():
    fork = [(0.33, 0.2), (0.37, 0.2), (0.37, 0.5), (0.43, 0.56), (0.43, 0.8), (0.4, 0.8), (0.4, 0.62), (0.365, 0.62), (0.365, 0.8),
            (0.335, 0.8), (0.335, 0.62), (0.3, 0.62), (0.3, 0.8), (0.27, 0.8), (0.27, 0.56), (0.33, 0.5)]
    knife = [(0.61, 0.2), (0.655, 0.2), (0.655, 0.48), (0.7, 0.52), (0.7, 0.7), (0.64, 0.8), (0.61, 0.8)]
    return field_sign("restaurant", "Restaurant", kw("Restaurant", "Restaurant", "Restaurante", "Ristorante", "Restaurant"),
                      kw("Gabel und Messer", "fork and knife", "tenedor y cuchillo", "forchetta e coltello", "fourchette et couteau"),
                      kw("Restaurant, Essen, Speisen, Besteck, Gastronomie", "restaurant, food, meal, cutlery, catering",
                         "restaurante, comida, cubiertos", "ristorante, cibo, posate", "restaurant, repas, couverts, restauration"),
                      "Restaurant (SH-274): Gabel mit drei Zinken und Messer, je eine Fläche.", [(P(fork), "Gabel"), (P(knife), "Messer")])


def drinks():
    bottle = [(0.28, 0.2), (0.44, 0.2), (0.44, 0.56), (0.39, 0.64), (0.39, 0.8), (0.33, 0.8), (0.33, 0.64), (0.28, 0.56)]
    glass = [(0.53, 0.2), (0.69, 0.2), (0.72, 0.54), (0.5, 0.54)]
    return field_sign("drinks", "Drinks", kw("Getränke", "Drinks", "Bebidas", "Bevande", "Boissons"),
                      kw("Flasche und Glas", "bottle and glass", "botella y vaso", "bottiglia e bicchiere", "bouteille et verre"),
                      kw("Getränke, Trinken, Flasche, Glas, Bar, Gastronomie", "drinks, beverages, bottle, glass, bar",
                         "bebidas, botella, vaso, bar", "bevande, bottiglia, bicchiere, bar", "boissons, bouteille, verre, bar"),
                      "Getränke (SH-274): Flasche mit Etikett (Loch) und Glas, nebeneinander.",
                      [(P(bottle, [box(0.31, 0.3, 0.41, 0.44)]), "Flasche mit Etikett"), (P(glass), "Glas")])


def accommodation():
    bed = [(0.16, 0.22), (0.22, 0.22), (0.22, 0.3), (0.78, 0.3), (0.78, 0.22), (0.84, 0.22), (0.84, 0.42), (0.22, 0.42), (0.22, 0.62),
           (0.16, 0.62)]
    return field_sign("accommodation", "Accommodation", kw("Unterkunft", "Accommodation", "Alojamiento", "Alloggio", "Hébergement"),
                      kw("eine Person im Bett", "a person in bed", "una persona en la cama", "una persona a letto", "une personne au lit"),
                      kw("Unterkunft, Hotel, Übernachtung, Bett, Schlafen", "accommodation, hotel, lodging, bed, sleep",
                         "alojamiento, hotel, cama, dormir", "alloggio, albergo, hotel, letto", "hébergement, hôtel, lit, nuitée"),
                      "Unterkunft (SH-274): Bett von der Seite (Kopfteil, Füße, Liegefläche eine Fläche), Kopf und Decke darüber mit Fuge.",
                      [(P(bed), "Bett"), (C(0.33, 0.505, 0.055), "Kopf"), (R(0.41, 0.45, 0.82, 0.57), "Decke")])


def telephone():
    keys = [box(x, y, x + 0.05, y + 0.05) for y in (0.25, 0.33, 0.41) for x in (0.385, 0.475, 0.565)]
    base = [(0.24, 0.2), (0.76, 0.2), (0.7, 0.5), (0.3, 0.5)]
    receiver = [(0.18, 0.55), (0.32, 0.55), (0.32, 0.62), (0.68, 0.62), (0.68, 0.55), (0.82, 0.55), (0.82, 0.68), (0.74, 0.76),
                (0.26, 0.76), (0.18, 0.68)]
    return field_sign("telephone", "Telephone", kw("Telefon", "Telephone", "Teléfono", "Telefono", "Téléphone"),
                      kw("ein Tischtelefon", "a desk telephone", "un teléfono de sobremesa", "un telefono da tavolo", "un téléphone de bureau"),
                      kw("Telefon, Fernsprecher, Anruf, Dienste", "telephone, phone, call, services", "teléfono, llamada, servicios",
                         "telefono, chiamata, servizi", "téléphone, appel, services"),
                      "Telefon (SH-274): Gehäuse mit neun Tasten (Löcher), der Hörer darüber mit Fuge.",
                      [(P(base, keys), "Gehäuse mit Tasten"), (P(receiver), "Hörer")])


def post():
    return field_sign("post", "Post", kw("Post", "Post", "Correos", "Posta", "Poste"),
                      kw("ein Briefumschlag", "an envelope", "un sobre", "una busta", "une enveloppe"),
                      kw("Post, Brief, Briefumschlag, Postamt, Dienste", "post, mail, letter, envelope, post office, services",
                         "correos, carta, sobre, servicios", "posta, lettera, busta, servizi", "poste, courrier, lettre, enveloppe, services"),
                      "Post (SH-274): Briefumschlag, Klappe und Umschlag getrennt durch eine V-förmige Fuge.",
                      [(P([(0.18, 0.72), (0.82, 0.72), (0.5, 0.48)]), "Klappe"),
                       (P([(0.18, 0.28), (0.82, 0.28), (0.82, 0.67), (0.5, 0.43), (0.18, 0.67)]), "Umschlag")])


def information():
    stem = [(0.4, 0.2), (0.6, 0.2), (0.6, 0.26), (0.55, 0.26), (0.55, 0.62), (0.4, 0.62), (0.4, 0.56), (0.45, 0.56), (0.45, 0.26), (0.4, 0.26)]
    return field_sign("information", "Information", kw("Information", "Information", "Información", "Informazioni", "Information"),
                      kw("ein kleines i", "a lower-case i", "una i minúscula", "una i minuscola", "un i minuscule"),
                      kw("Information, Auskunft, Info, Hilfe, Dienste", "information, info, help desk, services", "información, info, ayuda, servicios",
                         "informazioni, info, aiuto, servizi", "information, renseignements, accueil, services"),
                      "Information (SH-274): eckiges i (Schaft mit Serifen, quadratischer Punkt).",
                      [(R(0.45, 0.7, 0.55, 0.8), "Punkt"), (P(stem), "Schaft")])


def thick_triangle(pts, t):
    """a triangle as a band of thickness t: the outline and the same shrunk to its incentre"""
    (ax, ay), (bx, by), (cx, cy) = pts
    la, lb, lc = math.dist((bx, by), (cx, cy)), math.dist((ax, ay), (cx, cy)), math.dist((ax, ay), (bx, by))
    s = la + lb + lc
    ix, iy = (la * ax + lb * bx + lc * cx) / s, (la * ay + lb * by + lc * cy) / s
    area = abs((bx - ax) * (cy - ay) - (cx - ax) * (by - ay)) / 2
    k = 1 - t / (2 * area / s)
    return P(pts, [[(ix + (x - ix) * k, iy + (y - iy) * k) for x, y in pts]])


def bicycle():
    pieces = [(C(0.26, 0.33, 0.15) + C(0.26, 0.33, 0.11), "Räder (Ringe)"), (C(0.74, 0.33, 0.15) + C(0.74, 0.33, 0.11), None),
              (thick_triangle([(0.36, 0.63), (0.66, 0.63), (0.51, 0.37)], 0.05), "Rahmen"),
              (P([(0.3, 0.74), (0.44, 0.74), (0.44, 0.7), (0.4, 0.7), (0.4, 0.655), (0.365, 0.655), (0.365, 0.7), (0.3, 0.7)]), "Sattel"),
              (P([(0.635, 0.655), (0.67, 0.655), (0.67, 0.7), (0.76, 0.7), (0.76, 0.74), (0.635, 0.74)]), "Lenker")]
    return field_sign("bicycle", "Bicycle", kw("Fahrrad", "Bicycle", "Bicicleta", "Bicicletta", "Vélo"),
                      kw("ein Fahrrad", "a bicycle", "una bicicleta", "una bicicletta", "un vélo"),
                      kw("Fahrrad, Rad, Radweg, Fahrradstellplatz, Wege", "bicycle, bike, cycle path, bike parking",
                         "bicicleta, bici, carril bici, aparcabicis", "bicicletta, bici, pista ciclabile, rastrelliera",
                         "vélo, bicyclette, piste cyclable, parking vélos"),
                      "Fahrrad (SH-274): zwei Räder als Ringe, Rahmen als Dreieck mit Loch, Sattel und Lenker, alle mit Fuge.", pieces)


def parking():
    outer = [(0.33, 0.18), (0.46, 0.18), (0.46, 0.42), (0.6, 0.42), (0.69, 0.51), (0.69, 0.73), (0.6, 0.82), (0.33, 0.82)]
    hole = [(0.46, 0.53), (0.54, 0.53), (0.57, 0.56), (0.57, 0.68), (0.54, 0.71), (0.46, 0.71)]
    return field_sign("parking", "Parking", kw("Parkplatz", "Parking", "Aparcamiento", "Parcheggio", "Parking"),
                      kw("ein eckiges P", "an angular P", "una P angular", "una P angolare", "un P anguleux"),
                      kw("Park, Parkplatz, Parken, Parkhaus, P, Wege", "parking, car park, park, P", "aparcamiento, parking, estacionamiento, P",
                         "parcheggio, posteggio, P", "parking, stationnement, P"),
                      "Parkplatz (SH-274, „Park“): eckiges P mit abgeschrägten Ecken, der Bauch als Loch.", [(P(outer, [hole]), "P")])


def petrol_station():
    body = [(0.26, 0.18), (0.56, 0.18), (0.56, 0.22), (0.53, 0.22), (0.53, 0.8), (0.29, 0.8), (0.29, 0.22), (0.26, 0.22)]
    hose = [(0.555, 0.66), (0.64, 0.66), (0.71, 0.59), (0.71, 0.36), (0.68, 0.36), (0.68, 0.575), (0.625, 0.63), (0.555, 0.63)]
    return field_sign("petrol_station", "Petrol station",
                      kw("Tankstelle", "Petrol station", "Gasolinera", "Distributore di benzina", "Station-service"),
                      kw("eine Zapfsäule mit Schlauch", "a fuel pump with its hose", "un surtidor con su manguera", "una pompa con il tubo",
                         "une pompe à essence avec son tuyau"),
                      kw("Tankstelle, Zapfsäule, Benzin, Kraftstoff, Wege", "petrol station, gas station, fuel pump, fuel",
                         "gasolinera, surtidor, gasolina, combustible", "distributore, benzina, carburante, pompa",
                         "station-service, pompe à essence, carburant"),
                      "Tankstelle (SH-274): Zapfsäule mit Sockel und Anzeige (Loch), Schlauch und Zapfpistole daneben mit Fuge.",
                      [(P(body, [box(0.335, 0.58, 0.485, 0.74)]), "Zapfsäule mit Anzeige"), (P(hose), "Schlauch"),
                       (R(0.665, 0.25, 0.725, 0.33), "Zapfpistole")])


def stairs():
    steps = [(0.2, 0.2), (0.8, 0.2), (0.8, 0.8), (0.65, 0.8), (0.65, 0.65), (0.5, 0.65), (0.5, 0.5), (0.35, 0.5), (0.35, 0.35), (0.2, 0.35)]
    return field_sign("stairs", "Stairs", kw("Treppe", "Stairs", "Escaleras", "Scale", "Escalier"),
                      kw("vier Stufen", "four steps", "cuatro peldaños", "quattro gradini", "quatre marches"),
                      kw("Treppe, Stufen, Treppenhaus, Etage, Wege", "stairs, steps, staircase, floor", "escaleras, peldaños, planta",
                         "scale, gradini, scala, piano", "escalier, marches, étage"),
                      "Treppe (SH-274): vier Stufen im Schnitt, eine Fläche.", [(P(steps), "Stufen")])


def waste_bin():
    body = [(0.32, 0.65), (0.68, 0.65), (0.64, 0.2), (0.36, 0.2)]
    slots = [box(x, 0.28, x + 0.03, 0.58) for x in (0.41, 0.485, 0.56)]
    return field_sign("waste_bin", "Waste bin", kw("Mülleimer", "Waste bin", "Papelera", "Cestino", "Poubelle"),
                      kw("ein Abfalleimer mit Deckel", "a bin with a lid", "un cubo con tapa", "un cestino con coperchio",
                         "une poubelle avec couvercle"),
                      kw("Mülleimer, Abfall, Abfalleimer, Papierkorb, Müll", "waste bin, litter bin, rubbish, waste, trash",
                         "papelera, basura, residuos", "cestino, rifiuti, spazzatura", "poubelle, déchets, corbeille"),
                      "Mülleimer (SH-274): Eimer (Trapez) mit drei Rillen (Löcher), Deckel und Griff darüber mit Fuge.",
                      [(P(body, slots), "Eimer"), (R(0.29, 0.68, 0.71, 0.73), "Deckel"), (R(0.44, 0.755, 0.56, 0.79), "Griff")])


def fragile():
    crack = [(0.5, 0.82), (0.465, 0.73), (0.525, 0.65), (0.49, 0.5)]
    g = 0.015
    left = [(0.32, 0.82)] + [(x - g, y) for x, y in crack] + [(0.44, 0.5), (0.34, 0.6)]
    right = [(x + g, y) for x, y in crack] + [(0.56, 0.5), (0.66, 0.6), (0.68, 0.82)]
    return field_sign("fragile", "Fragile", kw("Zerbrechlich", "Fragile", "Frágil", "Fragile", "Fragile"),
                      kw("ein gesprungenes Glas", "a cracked glass", "una copa rota", "un bicchiere incrinato", "un verre fêlé"),
                      kw("Zerbrechlich, Vorsicht, Glas, Bruch, Verpackung", "fragile, handle with care, glass, breakable, packaging",
                         "frágil, cuidado, vidrio, embalaje", "fragile, attenzione, vetro, imballaggio", "fragile, attention, verre, emballage"),
                      "Zerbrechlich (SH-274): Kelchglas, der Kelch durch einen Zickzack-Sprung (Fuge) in zwei Flächen geteilt,\n"
                      "Stiel und Fuß darunter mit Fuge.",
                      [(P(left), "Kelch links"), (P(right), "Kelch rechts"), (R(0.485, 0.27, 0.515, 0.48), "Stiel"), (R(0.38, 0.2, 0.62, 0.245), "Fuß")])


def square_field():
    m = field_sign("square_field", "Square field",
                   kw("Quadratisches Feld", "Square field", "Campo cuadrado", "Campo quadrato", "Champ carré"),
                   kw("leer, für eigene Piktogramme oder einen Text", "empty, for own pictograms or a text", "vacío, para pictogramas propios o un texto",
                      "vuoto, per pittogrammi propri o un testo", "vide, pour des pictogrammes propres ou un texte"),
                   kw("Quadratisches Feld, Piktogrammfeld, Feld, Quadrat, leer", "square field, pictogram field, square, blank",
                      "campo cuadrado, cuadrado, vacío", "campo quadrato, quadrato, vuoto", "champ carré, carré, vide"),
                   "Quadratisches Feld (SH-274): das leere Feld der Piktogramme; ein Text darauf in der hellen Farbe des Designs,\n"
                   "fett, 24 pt.", None)
    m.chars([{"Color": LIGHT, "Style": "1", "Size": "24 pt"}])
    return m


# ------------------------------------------------------------------------------- weather and recycling (free, Normal)

CLOUD = [(0.15, 0.4), (0.85, 0.4), (0.92, 0.53), (0.82, 0.68), (0.66, 0.86), (0.45, 0.82), (0.16, 0.64)]


def cloud(s=1.0, ox=0.0, oy=0.0):
    """Rain's cloud scaled by s and moved: its rows and points (base left, base right, then the arcs' points)"""
    p = [(ox + s * x, oy + s * y) for x, y in CLOUD]
    rows = [moveto(*F(*p[0])), lineto(*F(*p[1])), earcto(*F(*p[3]), *F(*p[2])), earcto(*F(*p[5]), *F(*p[4])), earcto(*F(*p[0]), *F(*p[6]))]
    return rows, p


def circle3(a, b, c):
    """the circle through three points: (x, y, r)"""
    (ax, ay), (bx, by), (cx, cy) = a, b, c
    d = 2 * (ax * (by - cy) + bx * (cy - ay) + cx * (ay - by))
    ux = ((ax * ax + ay * ay) * (by - cy) + (bx * bx + by * by) * (cy - ay) + (cx * cx + cy * cy) * (ay - by)) / d
    uy = ((ax * ax + ay * ay) * (cx - bx) + (bx * bx + by * by) * (ax - cx) + (cx * cx + cy * cy) * (bx - ax)) / d
    return ux, uy, math.hypot(ax - ux, ay - uy)


def weather(file, name_u, names, prompts, keywords, comment):
    return sign(file, name_u, names, prompts, keywords, comment)


WEATHER_KW = kw("Wetter, Wettersymbol", "weather, weather symbol", "tiempo, meteorología", "meteo, tempo", "météo, temps")


def wkw(extra):
    return {l: extra[l] + ", " + WEATHER_KW[l] for l in LANGS}


def partly_cloudy():
    m = weather("partly_cloudy", "Partly cloudy",
                kw("Teilweise bewölkt", "Partly cloudy", "Parcialmente nublado", "Parzialmente nuvoloso", "Partiellement nuageux"),
                kw("Wettersymbol: die Sonne halb hinter einer Wolke.", "Weather symbol: the sun half behind a cloud.",
                   "Símbolo meteorológico: el sol medio oculto tras una nube.", "Simbolo meteo: il sole per metà dietro una nuvola.",
                   "Symbole météo : le soleil à moitié derrière un nuage."),
                wkw(kw("teilweise bewölkt, heiter, Sonne, Wolke", "partly cloudy, sunny spells, sun, cloud", "parcialmente nublado, sol, nube",
                       "parzialmente nuvoloso, sole, nuvola", "partiellement nuageux, éclaircies, soleil, nuage")),
                "Teilweise bewölkt (SH-274): Wolke wie bei Regen (verkleinert, links unten), dahinter die Sonne: ihre\n"
                "Scheibe ohne den um eine Fuge vergrößerten Kreis des mittleren Wolkenbogens (zwei Bögen), die Strahlen, die\n"
                "die Wolke nicht berühren.  Keine Fläche über einer anderen.")
    rows, p = cloud(0.8, -0.04, -0.16)
    bumps = [circle3(p[1], p[2], p[3]), circle3(p[3], p[4], p[5]), circle3(p[5], p[6], p[0])]
    sx, sy, sr, gap = 0.6, 0.62, 0.16, 0.045
    bx, by, br = bumps[1]
    br += gap
    d = math.hypot(bx - sx, by - sy)
    ux, uy = (bx - sx) / d, (by - sy) / d
    a = (sr * sr - br * br + d * d) / (2 * d)
    h = math.sqrt(sr * sr - a * a)
    i1 = (sx + a * ux - h * uy, sy + a * uy + h * ux)
    i2 = (sx + a * ux + h * uy, sy + a * uy - h * ux)
    far = (sx - sr * ux, sy - sr * uy)
    near = (bx - br * ux, by - br * uy)
    m.geom([moveto(*F(*i1)), earcto(*F(*i2), *F(*far)), earcto(*F(*i1), *F(*near))], comment="Sonne ohne den Teil hinter der Wolke")

    def clear(x, y):
        if not (0.02 < x < 0.98 and 0.02 < y < 0.98):
            return False
        if y < p[0][1] + gap:
            return False
        return all(math.hypot(x - cx, y - cy) > cr + gap for cx, cy, cr in bumps)
    first = True
    for k in range(8):
        t = math.pi * 2 * k / 8
        ct, st = math.cos(t), math.sin(t)
        r0, r1, hw = 0.205, 0.3, 0.03
        pts = [(sx + r0 * ct - hw * st, sy + r0 * st + hw * ct), (sx + r1 * ct, sy + r1 * st), (sx + r0 * ct + hw * st, sy + r0 * st - hw * ct)]
        if all(clear(x, y) for x, y in pts):
            m.geom(P(pts), comment="Strahlen, die die Wolke nicht berühren" if first else None)
            first = False
    m.geom(rows, comment="Wolke")
    return m


def cloudy():
    m = weather("cloudy", "Cloudy", kw("Bewölkt", "Cloudy", "Nublado", "Nuvoloso", "Nuageux"),
                kw("Wettersymbol: zwei Wolken.", "Weather symbol: two clouds.", "Símbolo meteorológico: dos nubes.",
                   "Simbolo meteo: due nuvole.", "Symbole météo : deux nuages."),
                wkw(kw("bewölkt, Wolken, bedeckt", "cloudy, clouds, overcast", "nublado, nubes, cubierto", "nuvoloso, nuvole, coperto",
                       "nuageux, nuages, couvert")),
                "Bewölkt (SH-274): eine große Wolke links unten und eine kleine rechts oben, beide wie die Wolke bei Regen,\n"
                "nebeneinander mit Abstand.")
    m.geom(cloud(0.55, 0.42, 0.4)[0], comment="kleine Wolke")
    m.geom(cloud(0.9, -0.08, -0.22)[0], comment="große Wolke")
    return m


def lightning():
    m = weather("lightning", "Lightning", kw("Blitz", "Lightning", "Rayo", "Fulmine", "Éclair"),
                kw("Wettersymbol Gewitter: Wolke mit Blitz.", "Weather symbol thunderstorm: cloud with lightning.",
                   "Símbolo meteorológico tormenta: nube con rayo.", "Simbolo meteo temporale: nuvola con fulmine.",
                   "Symbole météo orage : nuage avec éclair."),
                wkw(kw("Blitz, Gewitter, Unwetter, Wolke", "lightning, thunderstorm, storm, cloud", "rayo, tormenta, nube",
                       "fulmine, temporale, nuvola", "éclair, orage, nuage")),
                "Blitz (SH-274): die Wolke von Regen, darunter ein eckiger Blitz mit Abstand.")
    m.geom(cloud()[0], comment="Wolke")
    m.geom(P([(0.47, 0.36), (0.62, 0.36), (0.54, 0.24), (0.62, 0.24), (0.42, 0.03), (0.48, 0.19), (0.4, 0.19)]), comment="Blitz")
    return m


def hook_bar(x0, x1, y, t=0.05, r=0.06, tail=0.06):
    """a wind line from x0 to x1 at y (thickness t) whose right end curls up and back (radius r)"""
    h = t / 2
    return [moveto(*F(x0, y - h)), lineto(*F(x1, y - h)), earcto(*F(x1, y + 2 * r + h), *F(x1 + r + h, y + r)),
            lineto(*F(x1 - tail, y + 2 * r + h)), lineto(*F(x1 - tail, y + 2 * r - h)), lineto(*F(x1, y + 2 * r - h)),
            earcto(*F(x1, y + h), *F(x1 + r - h, y + r)), lineto(*F(x0, y + h)), lineto(*F(x0, y - h))]


def storm():
    m = weather("storm", "Storm", kw("Sturm", "Storm", "Tormenta", "Tempesta", "Tempête"),
                kw("Wettersymbol Sturm: drei Windlinien mit eingerollten Enden.", "Weather symbol storm: three wind lines with curled ends.",
                   "Símbolo meteorológico tormenta: tres líneas de viento con extremos enrollados.",
                   "Simbolo meteo tempesta: tre linee di vento con estremità arricciate.",
                   "Symbole météo tempête : trois lignes de vent aux extrémités enroulées."),
                wkw(kw("Sturm, Wind, Orkan, Böen", "storm, wind, gale, gusts", "tormenta, viento, vendaval, ráfagas",
                       "tempesta, vento, burrasca, raffiche", "tempête, vent, rafales")),
                "Sturm (SH-274): drei Windlinien (Breite 0,05), deren rechtes Ende sich im Halbkreis nach oben zurückrollt.")
    for k, (x0, x1, y) in enumerate(((0.14, 0.62, 0.66), (0.22, 0.74, 0.44), (0.14, 0.52, 0.22))):
        m.geom(hook_bar(x0, x1, y), comment="Windlinien" if k == 0 else None)
    return m


def chevron_arrow(s, corner, tip, t, h, wh):
    """a band of thickness t from s to corner to tip, the last leg ending in an arrowhead (length h, half width wh)"""
    def unit(a, b):
        d = math.dist(a, b)
        return ((b[0] - a[0]) / d, (b[1] - a[1]) / d)
    d1, d2 = unit(s, corner), unit(corner, tip)
    n1, n2 = (-d1[1], d1[0]), (-d2[1], d2[0])
    e = (tip[0] - d2[0] * h, tip[1] - d2[1] * h)

    def miter(sign):
        p = (s[0] + sign * t / 2 * n1[0], s[1] + sign * t / 2 * n1[1])
        q = (corner[0] + sign * t / 2 * n2[0], corner[1] + sign * t / 2 * n2[1])
        den = d1[0] * d2[1] - d1[1] * d2[0]
        k = ((q[0] - p[0]) * d2[1] - (q[1] - p[1]) * d2[0]) / den
        return (p[0] + k * d1[0], p[1] + k * d1[1])

    def off(p, nn, k):
        return (p[0] + k * nn[0], p[1] + k * nn[1])
    a = t / 2
    return [off(s, n1, a), miter(1), off(e, n2, a), off(e, n2, wh), tip, off(e, n2, -wh), off(e, n2, -a), miter(-1), off(s, n1, -a)]


def recycling():
    m = weather("recycling", "Recycling triangle",
                kw("Recyclingdreieck", "Recycling triangle", "Triángulo de reciclaje", "Triangolo del riciclo", "Triangle de recyclage"),
                kw("Recyclingzeichen: drei Pfeile, die einander im Dreieck folgen.", "Recycling symbol: three arrows chasing each other in a triangle.",
                   "Símbolo de reciclaje: tres flechas que se siguen en un triángulo.", "Simbolo del riciclo: tre frecce che si inseguono in un triangolo.",
                   "Symbole de recyclage : trois flèches qui se suivent en triangle."),
                kw("Recycling, Recycling 2, Wiederverwertung, Kreislauf, Umwelt, Pfeile", "recycling, recycle, reuse, environment, arrows",
                   "reciclaje, reciclar, reutilizar, medio ambiente, flechas", "riciclo, riciclaggio, riutilizzo, ambiente, frecce",
                   "recyclage, recycler, réutilisation, environnement, flèches"),
                "Recyclingdreieck (SH-274, „Recycling 2“; das gemeinfreie Zeichen aus drei Pfeilen als eigene, eckige\n"
                "Zeichnung): drei Bänder (Breite 0,1), jedes knickt um eine Ecke eines gleichseitigen Dreiecks und endet mit\n"
                "einer Spitze vor der Mitte der nächsten Seite; Fugen zwischen den Pfeilen.  „Recycling 1“ wird nicht gebaut.")
    side = 0.74
    c = [(0.5, 0.2 + side * math.sqrt(3) / 2), (0.5 + side / 2, 0.2), (0.5 - side / 2, 0.2)]
    gap = 0.07
    for k in range(3):
        prev, cur, nxt = c[k - 1], c[k], c[(k + 1) % 3]
        mp = ((prev[0] + cur[0]) / 2, (prev[1] + cur[1]) / 2)
        mn = ((cur[0] + nxt[0]) / 2, (cur[1] + nxt[1]) / 2)
        dp = ((cur[0] - prev[0]) / side, (cur[1] - prev[1]) / side)
        dn = ((nxt[0] - cur[0]) / side, (nxt[1] - cur[1]) / side)
        s = (mp[0] + dp[0] * gap / 2, mp[1] + dp[1] * gap / 2)
        tip = (mn[0] - dn[0] * gap / 2, mn[1] - dn[1] * gap / 2)
        m.geom(P(chevron_arrow(s, cur, tip, 0.1, 0.13, 0.115)), comment="Pfeile um je eine Ecke" if k == 0 else None)
    return m


HEAD = {
    "stencil": "Symbols",
    "file": "signs",
    "name": {"de": "Symbole", "en": "Symbols", "es": "Símbolos", "it": "Simboli", "fr": "Symboles"},
    "category": "extras",
    "quick": 4,
    "comment": "Symbole (SH-274, JD31): Zeichen und Piktogramme; Sicherheitszeichen in Form und Farbe nach ISO 3864-1, eigene\n"
               "Piktogramme auf quadratischem Feld, Wetter und Recyclingdreieck frei.  Die vier häufigsten vorn\n"
               "(Schnell-Shapes), dann die Liste aus FEATURES.md.  „Recycling 1“ wird nicht nachgebaut.  Erzeugt von\n"
               "make_signs.py.",
}


def masters():
    return [prohibition(), warning(), information(), sun(),
            zone(), no_smoking(), airport(), rail(), bus_stop(), men(), women(), accessible(), coffee(), restaurant(), drinks(),
            accommodation(), telephone(), post(), bicycle(), parking(), petrol_station(), stairs(), waste_bin(), fragile(), radioactive(),
            biohazard(), square_field(), partly_cloudy(), cloudy(), rain(), lightning(), storm(), recycling()]


if __name__ == "__main__":
    write_stencil("signs", GEN, HEAD, masters())

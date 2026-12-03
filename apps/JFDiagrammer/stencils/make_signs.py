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

import math

from plans_common import Master, write_stencil, LANGS, q, n, moveto, lineto, earcto, ellipse, rect, poly, seg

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


HEAD = {
    "stencil": "Symbols",
    "file": "signs",
    "name": {"de": "Symbole", "en": "Symbols", "es": "Símbolos", "it": "Simboli", "fr": "Symboles"},
    "category": "extras",
    "quick": 4,
    "comment": "Symbole (SH-274, JD31): Zeichen und Piktogramme; Sicherheitszeichen in Form und Farbe nach ISO 3864-1.\n"
               "„Recycling 1“ wird nicht nachgebaut.  Erzeugt von make_signs.py.",
}

if __name__ == "__main__":
    write_stencil("signs", GEN, HEAD, [prohibition(), warning(), sun(), rain()])

# sym_basic3.py -- (JD30) more symbols of "Grundlegende Elemente (Elektro)" (stencils/elec_basic,
# SH-061) for make_electrical.py: lamps, measuring instrument, sound devices and transducers,
# heads, thermal elements and thermocouples, arresters and spark gaps, squibs and igniters, loop
# antenna, kinds of material.  IEC 60617 in its DIN EN form (F14), drawn anew; where IEC 60617 has
# no symbol (squibs, spark plug) an own plain drawing from IEC elements.  Coordinates in mm inside
# the box (x right, y up); boxes multiples of 10 mm, terminals on the 5 mm grid.
#
# Letters that belong to a symbol (V, A, Hz of a measuring instrument, U of a varistor) are drawn as
# lines here, so that the shape's text stays free for the designation (P1, F2 ...).

import math

from make_electrical import (T, Sym, Choice, line, rect, circle, body, ink, arrow, arrowhead, plus, minus, path)

SYMBOLS = []


def add(s):
    SYMBOLS.append(s)
    return s


def r3(v):
    return round(v, 3)


# leads of a two-terminal symbol on the line y of a box w wide, from the edges to x0 and x1
def leads(x0, x1, y=5, w=20, show=None):
    return [line((0, y), (x0, y), show=show), line((x1, y), (w, y), show=show)]


TWO = [(0, 5, "L"), (20, 5, "R")]
BOTTOM2 = [(5, 0, "D"), (15, 0, "D")]


def pt(cx, cy, r, deg):
    a = math.radians(deg)
    return (r3(cx + r * math.cos(a)), r3(cy + r * math.sin(a)))


def arc_deg(cx, cy, r, a0, a1, amid, show=None, kind="line"):
    """a circular arc from the angle a0 to a1 (degrees) through amid"""
    return path([("M",) + pt(cx, cy, r, a0), ("A",) + pt(cx, cy, r, a1) + pt(cx, cy, r, amid)], show=show, kind=kind)


def dot(cx, cy, r=0.5, show=None):
    """a solid dot in the line colour"""
    return circle(cx, cy, r, kind="ink", show=show)


def thick(p, q, w=0.9, show=None):
    """a thick line from p to q as a solid band in the line colour"""
    dx, dy = q[0] - p[0], q[1] - p[1]
    d = math.hypot(dx, dy)
    nx, ny = -dy / d * w / 2, dx / d * w / 2
    return ink((r3(p[0] + nx), r3(p[1] + ny)), (r3(q[0] + nx), r3(q[1] + ny)),
               (r3(q[0] - nx), r3(q[1] - ny)), (r3(p[0] - nx), r3(p[1] - ny)), show=show)


def star(cx, cy, ro=2.0, ri=0.85, points=8, show=None):
    """a solid star (the charge of a squib)"""
    pts = []
    for k in range(2 * points):
        pts.append(pt(cx, cy, ro if k % 2 == 0 else ri, 90 + k * 180 / points))
    return ink(*pts, show=show)


def hatch(x0, y0, x1, y1, angle, step, show=None):
    """parallel lines at `angle` degrees, `step` mm apart, clipped to the rectangle"""
    a = math.radians(angle)
    ux, uy = math.cos(a), math.sin(a)      # along the lines
    nx, ny = -uy, ux                       # across them
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
    ds = [(px - cx) * nx + (py - cy) * ny for px, py in corners]
    out = []
    k = math.ceil(min(ds) / step + 1e-6)
    while k * step < max(ds) - 1e-6:
        d = k * step
        ox, oy = cx + nx * d, cy + ny * d
        lo, hi = -1e9, 1e9
        for o, u, a0, a1 in ((ox, ux, x0, x1), (oy, uy, y0, y1)):
            if abs(u) < 1e-12:
                if not (a0 <= o <= a1):
                    lo, hi = 1, 0
                continue
            t0, t1 = (a0 - o) / u, (a1 - o) / u
            lo, hi = max(lo, min(t0, t1)), min(hi, max(t0, t1))
        if hi - lo > 0.3:
            out.append(line((r3(ox + ux * lo), r3(oy + uy * lo)), (r3(ox + ux * hi), r3(oy + uy * hi)), show=show))
        k += 1
    return out


def wave(x0, x1, y, halves, amp, show=None):
    """a wavy line of `halves` half waves (arcs) from (x0, y) to (x1, y), first half up"""
    w = (x1 - x0) / halves
    segs = [("M", x0, y)]
    for k in range(halves):
        a = x0 + k * w
        segs.append(("A", r3(a + w), y, r3(a + w / 2), r3(y + (amp if k % 2 == 0 else -amp))))
    return path(segs, show=show)


# ---------------------------------------------------------------- letters drawn as lines
# x the left edge, y the baseline, h the cap height; each returns (items, advance)
XH = 0.62  # x-height of the small letters as a share of h


def g_V(x, y, h, show):
    w = 0.72 * h
    return [line((r3(x), r3(y + h)), (r3(x + w / 2), r3(y)), (r3(x + w), r3(y + h)), show=show)], w


def g_A(x, y, h, show):
    w = 0.78 * h
    f = 0.36
    return [line((r3(x), r3(y)), (r3(x + w / 2), r3(y + h)), (r3(x + w), r3(y)), show=show),
            line((r3(x + w / 2 * f), r3(y + h * f)), (r3(x + w - w / 2 * f), r3(y + h * f)), show=show)], w


def g_W(x, y, h, show):
    w = 1.1 * h
    return [line((r3(x), r3(y + h)), (r3(x + 0.25 * w), r3(y)), (r3(x + 0.5 * w), r3(y + 0.78 * h)),
                 (r3(x + 0.75 * w), r3(y)), (r3(x + w), r3(y + h)), show=show)], w


def g_H(x, y, h, show):
    w = 0.66 * h
    return [line((r3(x), r3(y)), (r3(x), r3(y + h)), show=show), line((r3(x + w), r3(y)), (r3(x + w), r3(y + h)), show=show),
            line((r3(x), r3(y + h / 2)), (r3(x + w), r3(y + h / 2)), show=show)], w


def g_z(x, y, h, show):
    w = 0.52 * h
    xh = XH * h
    return [line((r3(x), r3(y + xh)), (r3(x + w), r3(y + xh)), (r3(x), r3(y)), (r3(x + w), r3(y)), show=show)], w


def g_Omega(x, y, h, show):
    r = 0.42 * h
    cx, cy = x + 0.5 * h, y + h - r
    a0, a1 = pt(cx, cy, r, 243), pt(cx, cy, r, 297)
    return [path([("M", r3(x), r3(y)), ("L", r3(cx - 0.22 * h), r3(y)), ("L",) + a0, ("A",) + a1 + pt(cx, cy, r, 90),
                  ("L", r3(cx + 0.22 * h), r3(y)), ("L", r3(x + h), r3(y))], show=show)], h


def g_c(x, y, h, show):
    r = XH * h / 2
    return [arc_deg(x + r, y + r, r, 45, 315, 180, show=show)], 2 * r


def g_o(x, y, h, show):
    r = XH * h / 2
    return [circle(r3(x + r), r3(y + r), r3(r), kind="line", show=show)], 2 * r


def g_s(x, y, h, show):
    r = XH * h / 4
    cx = x + r
    up, lo = (cx, y + 3 * r), (cx, y + r)
    return [path([("M",) + pt(*up, r, 30), ("A",) + pt(*up, r, 270) + pt(*up, r, 150),
                  ("A",) + pt(*lo, r, 210) + pt(*lo, r, 330)], show=show)], 2 * r


def g_phi(x, y, h, show):
    r = XH * h / 2 * 1.05
    cx = x + r
    return [circle(r3(cx), r3(y + XH * h / 2), r3(r), kind="line", show=show),
            line((r3(cx), r3(y - 0.3 * h)), (r3(cx), r3(y + XH * h + 0.3 * h)), show=show)], 2 * r


def g_space(x, y, h, show):
    return [], 0.15 * h


GLYPHS = {"V": g_V, "A": g_A, "W": g_W, "H": g_H, "z": g_z, "Ω": g_Omega, "c": g_c, "o": g_o, "s": g_s,
          "φ": g_phi, " ": g_space}


def word(text, cx, cy, h, small=False, show=None):
    """a word of GLYPHS centred on (cx, cy): capitals centred by their height, a word of small
    letters by its x-height"""
    gap = 0.16 * h
    width = 0.0
    for k, ch in enumerate(text):
        _, adv = GLYPHS[ch](0, 0, h, None)
        width += adv + (gap if k else 0)
    x = cx - width / 2
    y = cy - (XH * h / 2 if small else h / 2)
    out = []
    for ch in text:
        items, adv = GLYPHS[ch](x, y, h, show)
        out += items
        x += adv + gap
    return out


def letter_u(x, y, w, h, show=None):
    """a capital U, x the left edge, y the baseline"""
    r = w / 2
    return path([("M", r3(x), r3(y + h)), ("L", r3(x), r3(y + r)), ("A", r3(x + w), r3(y + r), r3(x + r), r3(y)),
                 ("L", r3(x + w), r3(y + h))], show=show)


KIND = T("Art", "Kind", "Tipo", "Tipo", "Type")

# ---------------------------------------------------------------- glow lamp (IEC 60617, gas-filled lamp)
add(Sym(
    "Glow lamp", "glow_lamp", 20, 10,
    T("Glimmlampe", "Glow lamp", "Lámpara de efluvio", "Lampada a scarica luminescente", "Lampe à lueur"),
    T("Glimmlampe nach IEC 60617: ein Kreis mit zwei Elektroden und einem Punkt für die Gasfüllung.",
      "Glow lamp (neon lamp) to IEC 60617: a circle with two electrodes and a dot for the gas filling.",
      "Lámpara de efluvio (de neón) según IEC 60617: un círculo con dos electrodos y un punto para el relleno de gas.",
      "Lampada a scarica luminescente (al neon) secondo IEC 60617: un cerchio con due elettrodi e un punto per il riempimento di gas.",
      "Lampe à lueur (au néon) selon la CEI 60617 : un cercle avec deux électrodes et un point pour le remplissage de gaz."),
    T("Glimmlampe, Lampe 2, Neonlampe, Glimmentladung, Gasentladung, Kontrolllampe, Signallampe, IEC 60617",
      "glow lamp, neon lamp, lamp 2, glow discharge, gas discharge, indicator lamp, IEC 60617",
      "lámpara de efluvio, lámpara de neón, lámpara 2, descarga luminiscente, piloto, IEC 60617",
      "lampada a scarica, lampada al neon, lampada 2, scarica luminescente, spia, IEC 60617",
      "lampe à lueur, lampe au néon, lampe 2, décharge luminescente, voyant, CEI 60617"),
    TWO,
    [circle(10, 5, 4), leads(8.75, 11.25), line((8.75, 3.25), (8.75, 6.75)), line((11.25, 3.25), (11.25, 6.75)), dot(7.65, 3.1)],
    comment="Glimmlampe (Visios „Lampe 2“; die allgemeine Lampe mit Kreuz ist „Lamp“): Kreis 8 mm (Kolben), zwei\n"
            "Elektroden als Striche 3,5 mm im Abstand 2,5 mm, an die die Anschlüsse führen, links unten der Punkt der\n"
            "Gasfüllung (IEC 60617, Elektronenröhren).  Unsicherheit: als eigener Eintrag „Glimmlampe“ nicht\n"
            "nachgeprüft; die Form ist die verbreitete DIN-EN-Darstellung.  Visios Umschalter Signallampe /\n"
            "Standardlampe entfällt (beides ist „Lamp“).",
))

# ---------------------------------------------------------------- fluorescent lamp
FL4 = "User.Terms=1"
FL2 = "User.Terms=0"
add(Sym(
    "Fluorescent lamp", "fluorescent_lamp", 20, 10,
    T("Leuchtstofflampe", "Fluorescent lamp", "Lámpara fluorescente", "Lampada fluorescente", "Lampe fluorescente"),
    T("Leuchtstofflampe nach IEC 60617: eine Röhre mit Elektroden an beiden Enden; mit vier Anschlüssen als Heizwendeln.",
      "Fluorescent lamp to IEC 60617: a tube with electrodes at both ends; with four terminals as heated filaments.",
      "Lámpara fluorescente según IEC 60617: un tubo con electrodos en ambos extremos; con cuatro terminales como filamentos.",
      "Lampada fluorescente secondo IEC 60617: un tubo con elettrodi alle due estremità; con quattro terminali come filamenti.",
      "Lampe fluorescente selon la CEI 60617 : un tube avec des électrodes aux deux extrémités ; avec quatre bornes comme filaments."),
    T("Leuchtstofflampe, Leuchtstoffröhre, Gasentladungslampe, Heizwendel, Glühkathode, Röhre, IEC 60617",
      "fluorescent lamp, fluorescent tube, discharge lamp, filament, heated cathode, tube, IEC 60617",
      "lámpara fluorescente, tubo fluorescente, lámpara de descarga, filamento, cátodo caliente, IEC 60617",
      "lampada fluorescente, tubo fluorescente, lampada a scarica, filamento, catodo caldo, IEC 60617",
      "lampe fluorescente, tube fluorescent, lampe à décharge, filament, cathode chaude, CEI 60617"),
    [("raw", "IF(User.Terms=1,Width*0.25,0)", "IF(User.Terms=1,Height,Height*0.5)", "IF(User.Terms=1,0,1)", "IF(User.Terms=1,-1,0)"),
     ("raw", "IF(User.Terms=1,Width*0.75,Width)", "IF(User.Terms=1,Height,Height*0.5)", "IF(User.Terms=1,0,-1)", "IF(User.Terms=1,-1,0)"),
     ("raw", "IF(User.Terms=1,Width*0.25,0)", "IF(User.Terms=1,0,Height*0.5)", "IF(User.Terms=1,0,1)", "IF(User.Terms=1,1,0)"),
     ("raw", "IF(User.Terms=1,Width*0.75,Width)", "IF(User.Terms=1,0,Height*0.5)", "IF(User.Terms=1,0,-1)", "IF(User.Terms=1,1,0)")],
    [path([("M", 5, 7.5), ("L", 15, 7.5), ("A", 15, 2.5, 17.5, 5), ("L", 5, 2.5), ("A", 5, 7.5, 2.5, 5)], kind="body"),
     leads(5.5, 14.5, show=FL2), line((5.5, 3.75), (5.5, 6.25), show=FL2), line((14.5, 3.75), (14.5, 6.25), show=FL2),
     line((5, 10), (5, 6.5), show=FL4), line((5, 0), (5, 3.5), show=FL4), path([("M", 5, 6.5), ("A", 5, 3.5, 6.5, 5)], show=FL4),
     line((15, 10), (15, 6.5), show=FL4), line((15, 0), (15, 3.5), show=FL4), path([("M", 15, 6.5), ("A", 15, 3.5, 13.5, 5)], show=FL4),
     dot(10, 3.75, 0.45)],
    choices=[Choice("Terms", T("Anschlüsse", "Terminals", "Terminales", "Terminali", "Bornes"),
                    T("Zwei Anschlüsse oder vier (zwei Heizwendeln)", "Two terminals or four (two heated filaments)",
                      "Dos terminales o cuatro (dos filamentos)", "Due terminali o quattro (due filamenti)",
                      "Deux bornes ou quatre (deux filaments)"),
                    [T("2 Anschlüsse", "2 terminals", "2 terminales", "2 terminali", "2 bornes"),
                     T("4 Anschlüsse", "4 terminals", "4 terminales", "4 terminali", "4 bornes")])],
    comment="Leuchtstofflampe: die Röhre 15 x 5 mm mit runden Enden, der Punkt der Gasfüllung; mit zwei Anschlüssen\n"
            "(links, rechts) je eine Elektrode als Strich 2,5 mm, mit vier Anschlüssen (Kontextmenü) je eine\n"
            "Heizwendel als Bogen zwischen zwei Anschlüssen oben und unten.  Die vier Verbindungspunkte folgen der\n"
            "Wahl (bei zwei Anschlüssen liegen je zwei auf einem).  Unsicherheit: die Röhrenform ist die\n"
            "verbreitete DIN-EN-Darstellung (Entladungslampe mit Glühkathoden, IEC 60617), kein nachgeprüfter\n"
            "Eintrag.",
))

# ---------------------------------------------------------------- indicating instrument (IEC 60617-8)
QTY = [("V", False, 3.4, T("Spannung (V)", "Voltage (V)", "Tensión (V)", "Tensione (V)", "Tension (V)")),
       ("A", False, 3.4, T("Strom (A)", "Current (A)", "Corriente (A)", "Corrente (A)", "Courant (A)")),
       ("W", False, 3.2, T("Leistung (W)", "Power (W)", "Potencia (W)", "Potenza (W)", "Puissance (W)")),
       ("Hz", False, 3.0, T("Frequenz (Hz)", "Frequency (Hz)", "Frecuencia (Hz)", "Frequenza (Hz)", "Fréquence (Hz)")),
       ("Ω", False, 3.2, T("Widerstand (Ω)", "Resistance (Ω)", "Resistencia (Ω)", "Resistenza (Ω)", "Résistance (Ω)")),
       ("cos φ", True, 2.2, T("Leistungsfaktor (cos φ)", "Power factor (cos φ)", "Factor de potencia (cos φ)",
                              "Fattore di potenza (cos φ)", "Facteur de puissance (cos φ)")),
       ("φ", True, 3.0, T("Phasenwinkel (φ)", "Phase angle (φ)", "Ángulo de fase (φ)", "Angolo di fase (φ)", "Déphasage (φ)"))]
add(Sym(
    "Indicating instrument", "indicating_instrument", 20, 10,
    T("Messgerät, anzeigend", "Indicating instrument", "Instrumento indicador", "Strumento indicatore", "Appareil indicateur"),
    T("Anzeigendes Messgerät nach IEC 60617: ein Kreis mit dem Zeichen der Messgröße (V, A, W, Hz, Ω, cos φ, φ).",
      "Indicating instrument to IEC 60617: a circle with the symbol of the measured quantity (V, A, W, Hz, Ω, cos φ, φ).",
      "Instrumento indicador según IEC 60617: un círculo con el símbolo de la magnitud medida (V, A, W, Hz, Ω, cos φ, φ).",
      "Strumento indicatore secondo IEC 60617: un cerchio con il simbolo della grandezza misurata (V, A, W, Hz, Ω, cos φ, φ).",
      "Appareil de mesure indicateur selon la CEI 60617 : un cercle avec le symbole de la grandeur mesurée (V, A, W, Hz, Ω, cos φ, φ)."),
    T("Messgerät, Messinstrument, Indikator, Voltmeter, Amperemeter, Wattmeter, Frequenzmesser, Ohmmeter, IEC 60617",
      "measuring instrument, meter, indicator, voltmeter, ammeter, wattmeter, frequency meter, ohmmeter, IEC 60617",
      "instrumento de medida, indicador, voltímetro, amperímetro, vatímetro, frecuencímetro, ohmímetro, IEC 60617",
      "strumento di misura, indicatore, voltmetro, amperometro, wattmetro, frequenzimetro, ohmmetro, IEC 60617",
      "appareil de mesure, indicateur, voltmètre, ampèremètre, wattmètre, fréquencemètre, ohmmètre, CEI 60617"),
    TWO,
    [circle(10, 5, 4.5), leads(5.5, 14.5)]
    + [word(txt, 10, 5, h, small, show=f"User.Type={k}") for k, (txt, small, h, _) in enumerate(QTY)],
    choices=[Choice("Type", T("Messgröße", "Quantity", "Magnitud", "Grandezza", "Grandeur"),
                    T("Das Zeichen im Kreis: Spannung, Strom, Leistung, Frequenz, Widerstand, Leistungsfaktor oder Phasenwinkel",
                      "The sign in the circle: voltage, current, power, frequency, resistance, power factor or phase angle",
                      "El signo en el círculo: tensión, corriente, potencia, frecuencia, resistencia, factor de potencia o ángulo de fase",
                      "Il segno nel cerchio: tensione, corrente, potenza, frequenza, resistenza, fattore di potenza o angolo di fase",
                      "Le signe dans le cercle : tension, courant, puissance, fréquence, résistance, facteur de puissance ou déphasage"),
                    [q[3] for q in QTY])],
    comment="Anzeigendes Messgerät (IEC 60617-8, Messgeräte): Kreis 9 mm, innen das Einheiten- oder Formelzeichen\n"
            "als Linien (V, A, W, Hz, Ω, cos φ, φ; Messgröße im Kontextmenü), damit der Text des Shapes für das\n"
            "Kennzeichen (P1) frei bleibt.  Visios übrige Arten (Synchronoskop, Zähler ...) entfallen; Zähler\n"
            "sind in IEC 60617 eigene Symbole (Rechteck).",
))

# ---------------------------------------------------------------- bell, buzzer (IEC 60617-8)
BELL = Choice("Type", KIND,
              T("Wecker (Klingel) oder Sirene", "Bell or siren", "Timbre o sirena", "Campanello o sirena", "Sonnerie ou sirène"),
              [T("Wecker", "Bell", "Timbre", "Campanello", "Sonnerie"),
               T("Sirene", "Siren", "Sirena", "Sirena", "Sirène")])
add(Sym(
    "Bell", "bell", 20, 10,
    T("Wecker", "Bell", "Timbre", "Campanello", "Sonnerie"),
    T("Wecker (Klingel) nach IEC 60617: ein Halbkreis, die Anschlüsse an der geraden Seite; auch als Sirene.",
      "Bell to IEC 60617: a half circle with the terminals on its straight side; also as a siren.",
      "Timbre según IEC 60617: un semicírculo con los terminales en su lado recto; también como sirena.",
      "Campanello secondo IEC 60617: un semicerchio con i terminali sul lato diritto; anche come sirena.",
      "Sonnerie selon la CEI 60617 : un demi-cercle, les bornes sur le côté plat ; aussi en sirène."),
    T("Wecker, Klingel, Glocke, Läutewerk, Sirene, Signalgeber, akustisch, IEC 60617",
      "bell, door bell, alarm bell, siren, sounder, audible signal, IEC 60617",
      "timbre, campana, sirena, avisador acústico, señal acústica, IEC 60617",
      "campanello, suoneria, sirena, avvisatore acustico, segnale acustico, IEC 60617",
      "sonnerie, cloche, sirène, avertisseur sonore, signal sonore, CEI 60617"),
    BOTTOM2,
    [path([("M", 4, 3), ("L", 16, 3), ("A", 4, 3, 10, 9)], kind="body", show="User.Type=0"),
     body((4, 3), (16, 3), (10, 9), show="User.Type=1"),
     line((5, 0), (5, 3)), line((15, 0), (15, 3))],
    text="right", choices=[BELL],
    comment="Wecker, Klingel (IEC 60617-8): Halbkreis 12 mm, die Anschlüsse unten an der geraden Seite; als Sirene\n"
            "(Kontextmenü) ein Dreieck auf derselben Grundlinie.  Visios Einschlagwecker und Alternativform\n"
            "entfallen; Unsicherheit: die Sirene ist die verbreitete DIN-EN-Darstellung, nicht nachgeprüft.",
))

add(Sym(
    "Buzzer", "buzzer", 20, 10,
    T("Summer", "Buzzer", "Zumbador", "Cicalino", "Ronfleur"),
    T("Summer nach IEC 60617: ein Halbkreis, die Anschlüsse an der gewölbten Seite.",
      "Buzzer to IEC 60617: a half circle with the terminals on its curved side.",
      "Zumbador según IEC 60617: un semicírculo con los terminales en su lado curvo.",
      "Cicalino secondo IEC 60617: un semicerchio con i terminali sul lato curvo.",
      "Ronfleur (buzzer) selon la CEI 60617 : un demi-cercle, les bornes sur le côté arrondi."),
    T("Summer, Buzzer, Schnarre, Signalgeber, akustisch, Piepser, IEC 60617",
      "buzzer, beeper, sounder, audible signal, alarm, IEC 60617",
      "zumbador, chicharra, avisador acústico, señal acústica, alarma, IEC 60617",
      "cicalino, ronzatore, avvisatore acustico, segnale acustico, allarme, IEC 60617",
      "ronfleur, buzzer, vibreur, avertisseur sonore, signal sonore, CEI 60617"),
    BOTTOM2,
    [path([("M", 4, 9), ("L", 16, 9), ("A", 4, 9, 10, 3)], kind="body"),
     line((5, 0), (5, 5.683)), line((15, 0), (15, 5.683))],
    text="right",
    comment="Summer (IEC 60617-8): Halbkreis 12 mm, die gerade Seite oben, die Anschlüsse von unten an den Bogen\n"
            "(beim Wecker an die gerade Seite).  Visios Alternativsymbol und 1/2 Leitungen entfallen.",
))

# ---------------------------------------------------------------- loudspeaker, microphones (IEC 60617-9)
add(Sym(
    "Loudspeaker", "loudspeaker", 20, 10,
    T("Lautsprecher", "Loudspeaker", "Altavoz", "Altoparlante", "Haut-parleur"),
    T("Lautsprecher nach IEC 60617: ein kleines Rechteck mit dem Trichter (Membran) darauf.",
      "Loudspeaker to IEC 60617: a small rectangle with the cone on it.",
      "Altavoz según IEC 60617: un pequeño rectángulo con el cono encima.",
      "Altoparlante secondo IEC 60617: un piccolo rettangolo con il cono sopra.",
      "Haut-parleur selon la CEI 60617 : un petit rectangle surmonté du cône."),
    T("Lautsprecher, Box, Membran, Schallwandler, Audio, Beschallung, IEC 60617",
      "loudspeaker, speaker, cone, electroacoustic transducer, audio, sound, IEC 60617",
      "altavoz, bocina, cono, transductor electroacústico, audio, sonido, IEC 60617",
      "altoparlante, cassa, cono, trasduttore elettroacustico, audio, suono, IEC 60617",
      "haut-parleur, enceinte, membrane, transducteur électroacoustique, audio, son, CEI 60617"),
    TWO,
    [rect(8, 3.5, 12, 6.5), body((8, 6.5), (12, 6.5), (15, 9.5), (5, 9.5)), leads(8, 12)],
    comment="Lautsprecher (IEC 60617-9): Rechteck 4 x 3 mm (Antrieb), darauf der Trichter 3 mm hoch, oben 10 mm\n"
            "breit; die Anschlüsse links und rechts am Rechteck.  Visios „Mikrofon hinzufügen“ entfällt.",
))

add(Sym(
    "Microphone", "microphone", 20, 10,
    T("Mikrofon", "Microphone", "Micrófono", "Microfono", "Microphone"),
    T("Mikrofon nach IEC 60617: ein Kreis mit einem Strich (Membran) als Tangente.",
      "Microphone to IEC 60617: a circle with a bar (the diaphragm) as a tangent.",
      "Micrófono según IEC 60617: un círculo con una barra (la membrana) tangente.",
      "Microfono secondo IEC 60617: un cerchio con una barra (la membrana) tangente.",
      "Microphone selon la CEI 60617 : un cercle avec un trait (la membrane) tangent."),
    T("Mikrofon, Mikro, Schallwandler, Membran, Audio, Aufnahme, IEC 60617",
      "microphone, mic, electroacoustic transducer, diaphragm, audio, recording, IEC 60617",
      "micrófono, transductor electroacústico, membrana, audio, grabación, IEC 60617",
      "microfono, trasduttore elettroacustico, membrana, audio, registrazione, IEC 60617",
      "microphone, micro, transducteur électroacoustique, membrane, audio, enregistrement, CEI 60617"),
    TWO,
    [circle(10, 5, 4), leads(6, 14), line((5.5, 9), (14.5, 9))],
    comment="Mikrofon (IEC 60617-9): Kreis 8 mm, oben der Strich 9 mm als Tangente (die Membran liegt parallel\n"
            "zur Anschlussrichtung), Anschlüsse links und rechts.  Visios Gegentaktmikrofon entfällt (keine sichere\n"
            "IEC-Form); das Kondensatormikrofon ist „Condenser microphone“ (Mikrofon 2).",
))

add(Sym(
    "Condenser microphone", "condenser_microphone", 20, 10,
    T("Kondensatormikrofon", "Condenser microphone", "Micrófono de condensador", "Microfono a condensatore", "Microphone à condensateur"),
    T("Kondensatormikrofon (auch Elektretmikrofon): das Mikrofon nach IEC 60617 mit den Platten eines Kondensators im Kreis.",
      "Condenser microphone (also electret microphone): the microphone to IEC 60617 with the plates of a capacitor in the circle.",
      "Micrófono de condensador (también electret): el micrófono según IEC 60617 con las placas de un condensador en el círculo.",
      "Microfono a condensatore (anche electret): il microfono secondo IEC 60617 con le armature di un condensatore nel cerchio.",
      "Microphone à condensateur (aussi à électret) : le microphone selon la CEI 60617 avec les armatures d'un condensateur dans le cercle."),
    T("Kondensatormikrofon, Elektretmikrofon, Mikrofon 2, Mikrofonkapsel, Mikrofon, Audio, IEC 60617",
      "condenser microphone, electret microphone, microphone 2, capacitor microphone, capsule, audio, IEC 60617",
      "micrófono de condensador, micrófono electret, micrófono 2, cápsula, audio, IEC 60617",
      "microfono a condensatore, microfono electret, microfono 2, capsula, audio, IEC 60617",
      "microphone à condensateur, microphone à électret, microphone 2, capsule, audio, CEI 60617"),
    TWO,
    [circle(10, 5, 4), leads(9.25, 10.75), line((5.5, 9), (14.5, 9)),
     line((9.25, 2.75), (9.25, 7.25)), line((10.75, 2.75), (10.75, 7.25))],
    comment="Kondensatormikrofon (Visios „Mikrofon 2“): das Mikrofon (IEC 60617-9) mit den Platten eines\n"
            "Kondensators (IEC 60617-4) im Kreis, Plattenabstand 1,5 mm, an die die Anschlüsse führen; so zeichnet\n"
            "man auch die Elektretkapsel.  Gewählt als zweite übliche Bauart; Visios Umschalter 1/2 Leitungen\n"
            "entfällt.",
))

# ---------------------------------------------------------------- pickup head (IEC 60617-9)
add(Sym(
    "Pickup head", "pickup_head", 20, 10,
    T("Tonabnehmer", "Pickup head", "Cabezal magnético", "Testina magnetica", "Tête magnétique"),
    T("Tonkopf (Tonabnehmer) nach IEC 60617: ein Ringkern mit Spalt; der Pfeil zeigt Wiedergabe oder Aufnahme.",
      "Pickup head to IEC 60617: a ring core with a gap; the arrow shows playback or recording.",
      "Cabezal magnético según IEC 60617: un núcleo de anillo con entrehierro; la flecha indica reproducción o grabación.",
      "Testina magnetica secondo IEC 60617: un nucleo ad anello con traferro; la freccia indica riproduzione o registrazione.",
      "Tête magnétique selon la CEI 60617 : un noyau en anneau avec entrefer ; la flèche indique lecture ou enregistrement."),
    T("Tonabnehmer, Tonkopf, Magnetkopf, Pickupkopf, Lesekopf, Schreibkopf, Wiedergabe, Aufnahme, IEC 60617",
      "pickup head, magnetic head, tape head, read head, write head, playback, recording, IEC 60617",
      "cabezal magnético, cabezal de lectura, cabezal de grabación, reproducción, grabación, IEC 60617",
      "testina magnetica, testina di lettura, testina di registrazione, riproduzione, registrazione, IEC 60617",
      "tête magnétique, tête de lecture, tête d'enregistrement, lecture, enregistrement, CEI 60617"),
    TWO,
    [leads(7.172, 12.828), arc_deg(10, 6, 3, 288, 252, 90),
     arrow((10, 0.25), (10, 3.0), 1.6, 1.3, show="User.Function=0"),
     arrow((10, 3.0), (10, 0.25), 1.6, 1.3, show="User.Function=1")],
    choices=[Choice("Function", T("Funktion", "Function", "Función", "Funzione", "Fonction"),
                    T("Wiedergabe (Lesen vom Tonträger) oder Aufnahme (Schreiben auf den Tonträger)",
                      "Playback (reading from the medium) or recording (writing to the medium)",
                      "Reproducción (lectura del soporte) o grabación (escritura en el soporte)",
                      "Riproduzione (lettura dal supporto) o registrazione (scrittura sul supporto)",
                      "Lecture (depuis le support) ou enregistrement (sur le support)"),
                    [T("Wiedergabe", "Playback", "Reproducción", "Riproduzione", "Lecture"),
                     T("Aufnahme", "Recording", "Grabación", "Registrazione", "Enregistrement")])],
    comment="Tonkopf, Tonabnehmer: Ringkern 6 mm mit Spalt unten (zum Tonträger), die Anschlüsse links und rechts;\n"
            "unter dem Spalt der Pfeil zum Kopf (Wiedergabe) oder zum Tonträger (Aufnahme, Kontextmenü).\n"
            "Unsicherheit: angelehnt an die Köpfe in IEC 60617-9 (Kreissegment und Pfeile), die genaue Normform\n"
            "nicht nachgeprüft.  Visios Löschen, lichtempfindlich und magnetisch entfallen.",
))

# ---------------------------------------------------------------- transducers (converter, IEC 60617)
add(Sym(
    "Transducer", "transducer", 20, 10,
    T("Messumformer", "Transducer", "Transductor", "Trasduttore", "Transducteur"),
    T("Messumformer (Wandler) nach IEC 60617: ein Quadrat mit Diagonale, der Eingang links, der Ausgang rechts.",
      "Transducer (converter) to IEC 60617: a square with a diagonal, the input on the left, the output on the right.",
      "Transductor (convertidor) según IEC 60617: un cuadrado con diagonal, la entrada a la izquierda, la salida a la derecha.",
      "Trasduttore (convertitore) secondo IEC 60617: un quadrato con diagonale, l'ingresso a sinistra, l'uscita a destra.",
      "Transducteur (convertisseur) selon la CEI 60617 : un carré avec une diagonale, l'entrée à gauche, la sortie à droite."),
    T("Messumformer, Messwandler, Wandler, Umformer, Signalumformer, Sensor, IEC 60617",
      "transducer, converter, signal converter, measuring transducer, sensor, IEC 60617",
      "transductor, convertidor, convertidor de señal, sensor, IEC 60617",
      "trasduttore, convertitore, convertitore di segnale, sensore, IEC 60617",
      "transducteur, convertisseur, convertisseur de signal, capteur, CEI 60617"),
    TWO,
    [rect(5, 0, 15, 10), leads(5, 15), line((5, 0), (15, 10))],
    comment="Messumformer, Wandler (IEC 60617: Umformer allgemein, Quadrat mit Diagonale): Quadrat 10 mm, Eingang\n"
            "links, Ausgang rechts.  Visios deutscher Name „Messwandler“ als Stichwort; Strom- und Spannungswandler\n"
            "sind Transformatoren und haben eigene Symbole.",
))

add(Sym(
    "Transducer 2", "transducer_2", 20, 10,
    T("Messumformer, dreipolig", "Three-terminal transducer", "Transductor de tres terminales", "Trasduttore a tre terminali",
      "Transducteur à trois bornes"),
    T("Messumformer nach IEC 60617 mit drittem Anschluss unten (Bezug oder Hilfsenergie); kapazitiv mit Kondensator im Eingangsfeld.",
      "Transducer to IEC 60617 with a third terminal at the bottom (reference or auxiliary power); capacitive with a capacitor in the input field.",
      "Transductor según IEC 60617 con un tercer terminal abajo (referencia o energía auxiliar); capacitivo con un condensador en el campo de entrada.",
      "Trasduttore secondo IEC 60617 con un terzo terminale in basso (riferimento o alimentazione ausiliaria); capacitivo con un condensatore nel campo d'ingresso.",
      "Transducteur selon la CEI 60617 avec une troisième borne en bas (référence ou énergie auxiliaire) ; capacitif avec un condensateur dans le champ d'entrée."),
    T("Messumformer, Messwandler 2, Wandler, kapazitiv, Sensor, Bezug, Hilfsenergie, IEC 60617",
      "transducer, transducer 2, converter, capacitive, sensor, reference, auxiliary power, IEC 60617",
      "transductor, convertidor, capacitivo, sensor, referencia, energía auxiliar, IEC 60617",
      "trasduttore, convertitore, capacitivo, sensore, riferimento, alimentazione ausiliaria, IEC 60617",
      "transducteur, convertisseur, capacitif, capteur, référence, énergie auxiliaire, CEI 60617"),
    TWO + [(10, 0, "D")],
    [rect(5, 0, 15, 10), leads(5, 15), line((5, 0), (15, 10)),
     line((6.4, 7.6), (7.4, 7.6), show="User.Capacitive=1"), line((7.4, 6.4), (7.4, 8.8), show="User.Capacitive=1"),
     line((8.4, 6.4), (8.4, 8.8), show="User.Capacitive=1"), line((8.4, 7.6), (9.4, 7.6), show="User.Capacitive=1")],
    choices=[Choice("Capacitive", T("Kapazitiv", "Capacitive", "Capacitivo", "Capacitivo", "Capacitif"),
                    T("Kapazitiver Messumformer (Kondensator im Eingangsfeld)", "Capacitive transducer (a capacitor in the input field)",
                      "Transductor capacitivo (un condensador en el campo de entrada)", "Trasduttore capacitivo (un condensatore nel campo d'ingresso)",
                      "Transducteur capacitif (un condensateur dans le champ d'entrée)"),
                    None, 1, T("Kapazitiv", "Capacitive", "Capacitivo", "Capacitivo", "Capacitif"))],
    comment="Messumformer mit drittem Anschluss (Visios „Messwandler 2“): das Quadrat 10 mm mit Diagonale (IEC 60617,\n"
            "Umformer allgemein), Eingang links, Ausgang rechts, der dritte Anschluss unten an der Kante (Bezug\n"
            "oder Hilfsenergie); kapazitiv (Kontextmenü, Standard an) ein kleiner Kondensator im Eingangsfeld oben\n"
            "links.  Unsicherheit: Visios Vorlage meint wohl einen Wandler der IEEE-Welt; die Deutung als\n"
            "Messumformer mit Kennzeichen ist eine eigene Wahl.",
))

# ---------------------------------------------------------------- thermal element (IEC 60617-7)
add(Sym(
    "Thermal element", "thermal_element", 20, 10,
    T("Thermisches Element", "Thermal element", "Elemento térmico", "Elemento termico", "Élément thermique"),
    T("Thermisches Element (Bimetall, thermischer Auslöser) nach IEC 60617: ein Rechteck mit der Stufe der thermischen Wirkung.",
      "Thermal element (bimetal, thermal release) to IEC 60617: a rectangle with the step of the thermal effect.",
      "Elemento térmico (bimetal, disparador térmico) según IEC 60617: un rectángulo con el escalón del efecto térmico.",
      "Elemento termico (bimetallo, sganciatore termico) secondo IEC 60617: un rettangolo con il gradino dell'effetto termico.",
      "Élément thermique (bilame, déclencheur thermique) selon la CEI 60617 : un rectangle avec le créneau de l'effet thermique."),
    T("thermisches Element, Bimetall, thermischer Auslöser, Thermorelais, Überlast, Motorschutz, Thermoelement, IEC 60617",
      "thermal element, bimetal, thermal release, thermal relay, overload, motor protection, IEC 60617",
      "elemento térmico, bimetal, disparador térmico, relé térmico, sobrecarga, protección de motor, IEC 60617",
      "elemento termico, bimetallo, sganciatore termico, relè termico, sovraccarico, protezione motore, IEC 60617",
      "élément thermique, bilame, déclencheur thermique, relais thermique, surcharge, protection moteur, CEI 60617"),
    TWO,
    [rect(7.5, 1, 12.5, 9), leads(7.5, 12.5), line((7.5, 5), (8.5, 5), (8.5, 7.5), (11.5, 7.5), (11.5, 5), (12.5, 5))],
    comment="Thermisches Element (Visios „Thermoelement“ meint das thermische Auslöseelement; das Thermopaar ist\n"
            "„Thermocouple“): das Betätigungsglied eines thermischen Relais (IEC 60617-7), Rechteck 5 x 8 mm quer\n"
            "zur Leitung, darin die Leitung mit der Stufe der thermischen Wirkung.  Visios falscher deutscher\n"
            "Name „Thermoelement“ als Stichwort.",
))

# ---------------------------------------------------------------- thermocouple (IEC 60617-8)
POLARITY = Choice("Polarity", T("Polarität", "Polarity", "Polaridad", "Polarità", "Polarité"),
                  T("Polarität mit Plus- und Minuszeichen oder mit dem Minuspol als dicke Linie",
                    "Polarity with plus and minus signs or with the negative pole as a thick line",
                    "Polaridad con signos más y menos o con el polo negativo como línea gruesa",
                    "Polarità con segni più e meno o con il polo negativo come linea spessa",
                    "Polarité avec signes plus et moins ou avec le pôle négatif en trait épais"),
                  [T("Plus und Minus", "Plus and minus", "Más y menos", "Più e meno", "Plus et moins"),
                   T("Minuspol dick", "Thick negative pole", "Polo negativo grueso", "Polo negativo spesso", "Pôle négatif épais")])
HEATER = Choice("Heater", T("Heizelement", "Heater", "Calefactor", "Riscaldatore", "Élément chauffant"),
                T("Ohne Heizelement, mit isoliertem oder mit nicht isoliertem Heizelement (Thermoumformer)",
                  "Without a heater, with an insulated or with a non-insulated heater (thermal converter)",
                  "Sin calefactor, con calefactor aislado o no aislado (convertidor térmico)",
                  "Senza riscaldatore, con riscaldatore isolato o non isolato (convertitore termico)",
                  "Sans élément chauffant, avec élément chauffant isolé ou non isolé (convertisseur thermique)"),
                [T("Ohne", "None", "Sin", "Senza", "Sans"),
                 T("Isoliert", "Insulated", "Aislado", "Isolato", "Isolé"),
                 T("Nicht isoliert", "Non-insulated", "No aislado", "Non isolato", "Non isolé")])


def thermocouple():
    out = [leads(6, 14), line((0, 0), (20, 0), show="User.Heater>0")]
    for apex, cond in ((1.5, "User.Heater<2"), (0, "User.Heater=2")):
        out += [line((6, 5), (10, apex), (14, 5), show=cond),
                thick((10, apex), (14, 5), show=f"AND(User.Polarity=1,{cond})")]
    out += plus(6, 7.75, 0.9, show="User.Polarity=0") + minus(14, 7.75, 0.9, show="User.Polarity=0")
    return out


add(Sym(
    "Thermocouple", "thermocouple", 20, 10,
    T("Thermoelement", "Thermocouple", "Termopar", "Termocoppia", "Thermocouple"),
    T("Thermoelement (Thermopaar) nach IEC 60617: zwei Schenkel, die sich an der Messstelle treffen, mit Polarität; auch mit Heizelement.",
      "Thermocouple to IEC 60617: two legs meeting at the measuring junction, with polarity; also with a heater.",
      "Termopar según IEC 60617: dos ramas que se unen en el punto de medida, con polaridad; también con calefactor.",
      "Termocoppia secondo IEC 60617: due rami che si uniscono nel giunto di misura, con polarità; anche con riscaldatore.",
      "Thermocouple selon la CEI 60617 : deux branches réunies à la soudure de mesure, avec polarité ; aussi avec élément chauffant."),
    T("Thermoelement, Thermopaar, Temperaturfühler, Messstelle, Thermoumformer, Heizelement, IEC 60617",
      "thermocouple, temperature sensor, junction, thermal converter, heater, IEC 60617",
      "termopar, sensor de temperatura, unión, convertidor térmico, calefactor, IEC 60617",
      "termocoppia, sensore di temperatura, giunto, convertitore termico, riscaldatore, IEC 60617",
      "thermocouple, capteur de température, soudure, convertisseur thermique, élément chauffant, CEI 60617"),
    TWO + [("raw", "0", "IF(User.Heater>0,0,Height*0.5)", "1", "0"), ("raw", "Width", "IF(User.Heater>0,0,Height*0.5)", "-1", "0")],
    thermocouple(),
    choices=[POLARITY, HEATER],
    comment="Thermoelement, Thermopaar (IEC 60617-8): Anschlüsse links und rechts, die Schenkel treffen sich 3,5 mm\n"
            "unter der Leitung (Messstelle).  Polarität (Kontextmenü): Plus links, Minus rechts, oder der\n"
            "Minusschenkel dick.  Heizelement (Thermoumformer): eine Linie unten an der Kante mit zwei eigenen\n"
            "Verbindungspunkten an den Ecken (ohne Heizelement liegen sie auf den Anschlüssen); isoliert mit\n"
            "1,5 mm Abstand, nicht isoliert berührt die Messstelle die Linie.  Unsicherheit: die Darstellung des\n"
            "Heizelements ist die verbreitete, nicht nachgeprüft.  Visios Alternativsymbol entfällt.",
))

add(Sym(
    "Thermopile", "thermopile", 20, 10,
    T("Thermosäule", "Thermopile", "Termopila", "Termopila", "Thermopile"),
    T("Thermosäule: mehrere Thermoelemente nach IEC 60617 in Reihe, die Minusschenkel dick.",
      "Thermopile: several thermocouples to IEC 60617 in series, the negative legs thick.",
      "Termopila: varios termopares según IEC 60617 en serie, las ramas negativas gruesas.",
      "Termopila: più termocoppie secondo IEC 60617 in serie, i rami negativi spessi.",
      "Thermopile : plusieurs thermocouples selon la CEI 60617 en série, les branches négatives épaisses."),
    T("Thermosäule, Thermokette, Thermoelement, Thermopaar, Strahlungssensor, IEC 60617",
      "thermopile, thermocouple, series thermocouples, radiation sensor, IEC 60617",
      "termopila, termopar, termopares en serie, sensor de radiación, IEC 60617",
      "termopila, termocoppia, termocoppie in serie, sensore di radiazione, IEC 60617",
      "thermopile, thermocouple, thermocouples en série, capteur de rayonnement, CEI 60617"),
    TWO,
    [leads(4.5, 15.5), line((4.5, 5), (6, 1.5), (7.5, 5), (8.5, 5), (10, 1.5), (11.5, 5), (12.5, 5), (14, 1.5), (15.5, 5)),
     thick((6, 1.5), (7.5, 5), 0.7), thick((10, 1.5), (11.5, 5), 0.7), thick((14, 1.5), (15.5, 5), 0.7)],
    comment="Thermosäule: drei Thermoelemente (IEC 60617-8, Form mit dickem Minusschenkel) in Reihe, je 3 mm breit\n"
            "und 3,5 mm tief, dazwischen 1 mm Leitung.  Unsicherheit: ein eigenes Symbol der Thermosäule in IEC 60617 nicht gefunden; die\n"
            "Darstellung ist aus dem Thermoelement zusammengesetzt.",
))

# ---------------------------------------------------------------- surge arrester, spark gap (IEC 60617-7)
SA = Choice("Type", KIND,
            T("Überspannungsableiter allgemein, Varistor (spannungsabhängiger Widerstand) oder Gasableiter",
              "Surge arrester in general, varistor (voltage-dependent resistor) or gas discharge tube",
              "Descargador en general, varistor (resistencia dependiente de la tensión) o descargador de gas",
              "Scaricatore in generale, varistore (resistore dipendente dalla tensione) o scaricatore a gas",
              "Parafoudre en général, varistance (résistance dépendant de la tension) ou éclateur à gaz"),
            [T("Allgemein", "General", "General", "Generale", "Général"),
             T("Varistor", "Varistor", "Varistor", "Varistore", "Varistance"),
             T("Gasableiter", "Gas discharge tube", "Descargador de gas", "Scaricatore a gas", "Éclateur à gaz")])
add(Sym(
    "Surge arrester", "surge_arrester", 20, 10,
    T("Überspannungsableiter", "Surge arrester", "Descargador de sobretensiones", "Scaricatore di sovratensione", "Parafoudre"),
    T("Überspannungsableiter nach IEC 60617: ein Rechteck mit Pfeilspitze; auch als Varistor oder gasgefüllter Ableiter.",
      "Surge arrester to IEC 60617: a rectangle with an arrowhead; also as a varistor or a gas-filled arrester.",
      "Descargador de sobretensiones según IEC 60617: un rectángulo con punta de flecha; también varistor o descargador de gas.",
      "Scaricatore di sovratensione secondo IEC 60617: un rettangolo con punta di freccia; anche varistore o scaricatore a gas.",
      "Parafoudre selon la CEI 60617 : un rectangle avec une pointe de flèche ; aussi varistance ou éclateur à gaz."),
    T("Überspannungsableiter, Überspannungsschutz, Blitzschutz, Ableiter, Varistor, Gasableiter, IEC 60617",
      "surge arrester, surge protector, lightning arrester, surge diverter, varistor, gas discharge tube, IEC 60617",
      "descargador de sobretensiones, protección contra sobretensiones, pararrayos, varistor, descargador de gas, IEC 60617",
      "scaricatore di sovratensione, protezione da sovratensioni, varistore, scaricatore a gas, IEC 60617",
      "parafoudre, protection contre les surtensions, varistance, éclateur à gaz, CEI 60617"),
    TWO,
    [rect(5, 3, 15, 7, show="User.Type<2"), leads(5, 15, show="User.Type<2"),
     arrowhead((8, 5), (5, 5), 3.0, 2.0, show="User.Type=0"),
     line((4.5, 1.5), (6, 1.5), (14, 8.5), show="User.Type=1"), letter_u(10.6, 0.3, 1.7, 2.2, show="User.Type=1"),
     circle(10, 5, 4, show="User.Type=2"), leads(7, 13, show="User.Type=2"),
     arrowhead((9.4, 5), (7, 5), 2.4, 2.2, show="User.Type=2"), arrowhead((10.6, 5), (13, 5), 2.4, 2.2, show="User.Type=2"),
     dot(11.6, 2.6, show="User.Type=2")],
    choices=[SA],
    comment="Überspannungsableiter (IEC 60617-7): Rechteck 10 x 4 mm, an der Eingangsseite innen eine Pfeilspitze\n"
            "3 mm.  Art im Kontextmenü: Varistor (spannungsabhängiger Widerstand, IEC 60617-4: Schrägstrich mit\n"
            "Fuß und U) oder Gasableiter (Funkenstrecke im Kreis mit dem Punkt der Gasfüllung).  Visios Arten\n"
            "Mehrfachlücke, Ventil und elektrolytisch sind IEEE-Formen: Ventil ist der allgemeine Ableiter,\n"
            "Mehrfachlücke die Doppelfunkenstrecke (Spark gap), elektrolytisch entfällt.",
))

SG = Choice("Type", KIND,
            T("Einfache Funkenstrecke oder Doppelfunkenstrecke (zwei Strecken in Reihe)",
              "Single spark gap or double spark gap (two gaps in series)",
              "Explosor simple o doble (dos vías en serie)", "Spinterometro singolo o doppio (due intervalli in serie)",
              "Éclateur simple ou double (deux intervalles en série)"),
            [T("Einfach", "Single", "Simple", "Singolo", "Simple"),
             T("Doppelt", "Double", "Doble", "Doppio", "Double")])
add(Sym(
    "Spark gap", "spark_gap", 20, 10,
    T("Funkenstrecke", "Spark gap", "Explosor", "Spinterometro", "Éclateur"),
    T("Funkenstrecke nach IEC 60617: zwei Pfeilspitzen, die sich gegenüberstehen; auch als Doppelfunkenstrecke.",
      "Spark gap to IEC 60617: two arrowheads facing each other; also as a double spark gap.",
      "Explosor (vía de chispas) según IEC 60617: dos puntas de flecha enfrentadas; también doble.",
      "Spinterometro secondo IEC 60617: due punte di freccia una di fronte all'altra; anche doppio.",
      "Éclateur selon la CEI 60617 : deux pointes de flèche face à face ; aussi éclateur double."),
    T("Funkenstrecke, Schutzfunkenstrecke, Doppelfunkenstrecke, Überspannungsschutz 2, Ableiter, IEC 60617",
      "spark gap, protective gap, double spark gap, surge protector 2, arrester, IEC 60617",
      "explosor, vía de chispas, explosor doble, protección contra sobretensiones, IEC 60617",
      "spinterometro, spinterometro di protezione, spinterometro doppio, protezione da sovratensioni, IEC 60617",
      "éclateur, éclateur de protection, éclateur double, protection contre les surtensions, CEI 60617"),
    TWO,
    [leads(7, 13, show="User.Type=0"),
     arrowhead((9.25, 5), (7, 5), 2.25, 2.2, show="User.Type=0"), arrowhead((10.75, 5), (13, 5), 2.25, 2.2, show="User.Type=0"),
     leads(3.5, 16.5, show="User.Type=1"), line((9.25, 5), (10.75, 5), show="User.Type=1"),
     arrowhead((5.75, 5), (3.5, 5), 2.25, 2.2, show="User.Type=1"), arrowhead((7, 5), (9.25, 5), 2.25, 2.2, show="User.Type=1"),
     arrowhead((13, 5), (10.75, 5), 2.25, 2.2, show="User.Type=1"), arrowhead((14.25, 5), (16.5, 5), 2.25, 2.2, show="User.Type=1")],
    choices=[SG],
    comment="Funkenstrecke (Visios „Überspannungsschutz 2“; IEC 60617-7): zwei Pfeilspitzen 2,25 mm, Abstand 1,5 mm.\n"
            "Doppelfunkenstrecke (Kontextmenü): zwei Strecken in Reihe mit einer Mittelelektrode.  Unsicherheit:\n"
            "die Form der Doppelfunkenstrecke ist nicht nachgeprüft.  Visios Kohleblock, Kugel- und\n"
            "Hörnerfunkenstrecke sind IEEE-Formen und entfallen; der Gasableiter ist eine Art des\n"
            "Überspannungsableiters.",
))

# ---------------------------------------------------------------- squibs, igniter, spark plug (own drawings)
OWN = "eigene Darstellung (IEC 60617 kennt kein Symbol)"


def flame(cx, cy, show=None):
    """a solid flame: round below, a large tongue leaning right and a small one on the left;
    (cx, cy) the centre of the round part"""
    def p(dx, dy):
        return (r3(cx + dx), r3(cy + dy))
    return path([("M",) + p(-1.6, 0), ("A",) + p(1.6, 0) + p(0, -1.6),
                 ("A",) + p(0.6, 3.9) + p(0.71, 1.85),
                 ("A",) + p(-0.3, 1.8) + p(0.43, 2.73),
                 ("A",) + p(-1.0, 3.0) + p(-0.78, 2.32),
                 ("A",) + p(-1.6, 0) + p(-1.64, 1.57)], kind="ink", show=show)


add(Sym(
    "Explosive squib", "explosive_squib", 20, 10,
    T("Zündkapsel", "Explosive squib", "Cápsula detonante", "Capsula detonante", "Détonateur"),
    T("Zündkapsel (elektrischer Sprengzünder): eine Kapsel mit einem Stern für die Sprengladung.",
      "Explosive squib (electric detonator): a capsule with a star for the explosive charge.",
      "Cápsula detonante (detonador eléctrico): una cápsula con una estrella para la carga explosiva.",
      "Capsula detonante (detonatore elettrico): una capsula con una stella per la carica esplosiva.",
      "Détonateur (amorce électrique) : une capsule avec une étoile pour la charge explosive."),
    T("Zündkapsel, Sprengkapsel, Sprengzünder, elektrischer Zünder, Zünder, Pyrotechnik",
      "explosive squib, squib, detonator, electric detonator, blasting cap, pyrotechnics",
      "cápsula detonante, detonador, detonador eléctrico, pirotecnia",
      "capsula detonante, detonatore, detonatore elettrico, pirotecnica",
      "détonateur, amorce, amorce électrique, pyrotechnie"),
    TWO,
    [rect(6, 2.5, 14, 7.5), leads(6, 14), star(10, 5)],
    comment="Zündkapsel: " + OWN + ".  Kapsel als Rechteck 8 x 5 mm, darin ein Stern 4 mm (Sprengladung) in der\n"
            "Linienfarbe; Anschlüsse links und rechts.",
))

add(Sym(
    "Sensing link squib", "sensing_link_squib", 20, 10,
    T("Zündkapsel mit Schmelzdraht", "Sensing link squib", "Cápsula detonante con hilo fusible", "Capsula detonante con filo fusibile",
      "Détonateur à fil fusible"),
    T("Zündkapsel mit Schmelzdraht (Auslösemeldung): die Kapsel mit Stern und einem Schmelzleiter darin.",
      "Sensing link squib: the capsule with its star and a fuse link inside.",
      "Cápsula detonante con hilo fusible: la cápsula con estrella y un hilo fusible dentro.",
      "Capsula detonante con filo fusibile: la capsula con la stella e un filo fusibile all'interno.",
      "Détonateur à fil fusible : la capsule avec l'étoile et un fil fusible à l'intérieur."),
    T("Zündkapsel 2, Schmelzdraht, Schmelzleiter, Zündkapsel, Zünder, Auslösemeldung, Pyrotechnik",
      "sensing link squib, squib 2, fuse link, squib, detonator, pyrotechnics",
      "cápsula detonante, hilo fusible, detonador, pirotecnia",
      "capsula detonante, filo fusibile, detonatore, pirotecnica",
      "détonateur, fil fusible, amorce, pyrotechnie"),
    TWO,
    [rect(4, 2.5, 16, 7.5), rect(5, 4, 9.5, 6), leads(4, 16), line((4, 5), (10, 5)), star(12.75, 5, 1.9, 0.8)],
    comment="Zündkapsel mit Schmelzdraht (Visios „Zündkapsel 2“): " + OWN + ".  Die Kapsel 12 x 5 mm,\n"
            "links darin ein Schmelzleiter wie die Sicherung (Rechteck 4,5 x 2 mm, die Leitung läuft durch),\n"
            "rechts der Stern der Ladung.",
))

add(Sym(
    "Squib igniter", "squib_igniter", 20, 10,
    T("Anzünder", "Squib igniter", "Inflamador", "Accenditore", "Inflammateur"),
    T("Anzünder (Initialzünder): eine Kapsel mit einer Flamme für den Anzündsatz.",
      "Squib igniter: a capsule with a flame for the igniting charge.",
      "Inflamador (iniciador): una cápsula con una llama para la carga de ignición.",
      "Accenditore (iniziatore): una capsula con una fiamma per la carica d'innesco.",
      "Inflammateur (initiateur) : une capsule avec une flamme pour la charge d'allumage."),
    T("Anzünder, Initialzünder, Zünder, Anzündsatz, Flamme, Pyrotechnik",
      "squib igniter, igniter, initiator, igniting charge, flame, pyrotechnics",
      "inflamador, iniciador, encendedor, carga de ignición, llama, pirotecnia",
      "accenditore, iniziatore, innesco, carica d'innesco, fiamma, pirotecnica",
      "inflammateur, initiateur, allumeur, charge d'allumage, flamme, pyrotechnie"),
    TWO,
    [rect(6, 2, 14, 8), leads(6, 14), flame(9.8, 3.85)],
    comment="Anzünder, Initialzünder (Visios „Initialzünder“): " + OWN + ".  Kapsel als Rechteck 8 x 6 mm, darin\n"
            "eine Flamme in der Linienfarbe (unten rund, eine große Zunge nach rechts geneigt, eine kleine links,\n"
            "5,5 mm hoch); so von der Zündkapsel (Stern) zu unterscheiden.",
))

add(Sym(
    "Spark plug", "spark_plug", 10, 20,
    T("Zündkerze", "Spark plug", "Bujía", "Candela di accensione", "Bougie d'allumage"),
    T("Zündkerze: eine Funkenstrecke nach IEC 60617 gegen Masse, der Anschluss oben.",
      "Spark plug (igniter plug): a spark gap to IEC 60617 to the frame, the terminal at the top.",
      "Bujía: un explosor según IEC 60617 contra masa, el terminal arriba.",
      "Candela di accensione: uno spinterometro secondo IEC 60617 verso massa, il terminale in alto.",
      "Bougie d'allumage : un éclateur selon la CEI 60617 vers la masse, la borne en haut."),
    T("Zündkerze, Zündung, Motor, Funke, Funkenstrecke, Masse",
      "spark plug, igniter plug, ignition, engine, spark, spark gap, frame",
      "bujía, encendido, motor, chispa, explosor, masa",
      "candela di accensione, candela, accensione, motore, scintilla, massa",
      "bougie d'allumage, bougie, allumage, moteur, étincelle, masse"),
    [(5, 20, "U")],
    [line((5, 20), (5, 14.5)), arrowhead((5, 12.25), (5, 14.5), 2.25, 2.2), arrowhead((5, 10.75), (5, 8.5), 2.25, 2.2),
     line((5, 8.5), (5, 6)), line((2, 6), (8, 6)), line((2, 6), (0.5, 3.5)), line((5, 6), (3.5, 3.5)), line((8, 6), (6.5, 3.5))],
    text="right",
    comment="Zündkerze: " + OWN + ", aus IEC-Grundelementen: Anschluss oben, die Funkenstrecke (IEC 60617-7)\n"
            "senkrecht, die untere Elektrode an Masse (Gehäuse, IEC 60617-2) wie das Symbol „Chassis“.",
))

# ---------------------------------------------------------------- loop antenna (IEC 60617-10)
add(Sym(
    "Loop antenna", "loop_antenna", 20, 20,
    T("Rahmenantenne", "Loop antenna", "Antena de cuadro", "Antenna a telaio", "Antenne cadre"),
    T("Rahmenantenne nach IEC 60617: ein Quadrat als Schleife, die beiden Anschlüsse unten.",
      "Loop antenna to IEC 60617: a square loop with both terminals at the bottom.",
      "Antena de cuadro según IEC 60617: un bucle cuadrado con ambos terminales abajo.",
      "Antenna a telaio secondo IEC 60617: un anello quadrato con entrambi i terminali in basso.",
      "Antenne cadre selon la CEI 60617 : une boucle carrée avec les deux bornes en bas."),
    T("Rahmenantenne, Schleifenantenne, Loop, Peilantenne, Antenne, Funk, IEC 60617",
      "loop antenna, frame antenna, loop aerial, direction finding, antenna, radio, IEC 60617",
      "antena de cuadro, antena de bucle, radiogoniometría, antena, radio, IEC 60617",
      "antenna a telaio, antenna a spira, radiogoniometria, antenna, radio, IEC 60617",
      "antenne cadre, antenne boucle, radiogoniométrie, antenne, radio, CEI 60617"),
    BOTTOM2,
    [line((5, 0), (5, 4.5), (2.5, 4.5), (2.5, 19.5), (17.5, 19.5), (17.5, 4.5), (15, 4.5), (15, 0))],
    text="right",
    comment="Rahmenantenne (IEC 60617-10): Quadrat 15 mm als Schleife, unten offen; die Enden führen zu den\n"
            "Anschlüssen unten (5 und 15 mm).  Unsicherheit: die Lücke ist wegen des 5-mm-Rasters breiter als in\n"
            "der Norm gezeichnet.",
))

# ---------------------------------------------------------------- kinds of material (IEC 60617-2)
MAT = [T("Nicht angegeben", "Unspecified", "No especificado", "Non specificato", "Non spécifié"),
       T("Fest", "Solid", "Sólido", "Solido", "Solide"),
       T("Flüssig", "Liquid", "Líquido", "Liquido", "Liquide"),
       T("Gasförmig", "Gas", "Gas", "Gas", "Gaz"),
       T("Elektret", "Electret", "Electreto", "Elettrete", "Électret"),
       T("Halbleitend", "Semiconducting", "Semiconductor", "Semiconduttore", "Semi-conducteur"),
       T("Isolierend", "Insulating", "Aislante", "Isolante", "Isolant")]


def material():
    out = [rect(5, 1, 15, 9), leads(5, 15)]
    out += hatch(5, 1, 15, 9, 45, 2.0, show="User.Material=1")
    out += [wave(6.5, 13.5, y, 4, 0.55, show="User.Material=2") for y in (3, 5, 7)]
    out += [dot(x, y, 0.4, show="User.Material=3") for x, y in ((7, 3), (10, 3), (13, 3), (8.5, 5), (11.5, 5), (7, 7), (10, 7), (13, 7))]
    for x in (7.5, 10, 12.5):
        out += plus(x, 7, 0.8, show="User.Material=4") + minus(x, 3, 0.8, show="User.Material=4")
    out += hatch(5, 1, 15, 9, 45, 2.5, show="User.Material=5") + hatch(5, 1, 15, 9, -45, 2.5, show="User.Material=5")
    out += [line((6, y), (14, y), show="User.Material=6") for y in (2.6, 4.2, 5.8, 7.4)]
    return out


add(Sym(
    "Material", "material", 20, 10,
    T("Material", "Material", "Material", "Materiale", "Matériau"),
    T("Materialart nach IEC 60617: ein Rechteck mit dem Kennzeichen für fest, flüssig, gasförmig, Elektret, halbleitend oder isolierend.",
      "Kind of material to IEC 60617: a rectangle with the mark for solid, liquid, gas, electret, semiconducting or insulating.",
      "Tipo de material según IEC 60617: un rectángulo con la marca de sólido, líquido, gas, electreto, semiconductor o aislante.",
      "Tipo di materiale secondo IEC 60617: un rettangolo con il segno di solido, liquido, gas, elettrete, semiconduttore o isolante.",
      "Nature du matériau selon la CEI 60617 : un rectangle avec la marque solide, liquide, gaz, électret, semi-conducteur ou isolant."),
    T("Material, Werkstoff, fest, flüssig, gasförmig, Elektret, Halbleiter, Isolierstoff, IEC 60617",
      "material, solid, liquid, gas, electret, semiconducting, insulating, IEC 60617",
      "material, sólido, líquido, gas, electreto, semiconductor, aislante, IEC 60617",
      "materiale, solido, liquido, gas, elettrete, semiconduttore, isolante, IEC 60617",
      "matériau, solide, liquide, gaz, électret, semi-conducteur, isolant, CEI 60617"),
    TWO,
    material(),
    choices=[Choice("Material", T("Material", "Material", "Material", "Materiale", "Matériau"),
                    T("Die Art des Materials", "The kind of material", "El tipo de material", "Il tipo di materiale", "La nature du matériau"),
                    MAT)],
    comment="Material (IEC 60617-2, Materialarten): Rechteck 10 x 8 mm mit Anschlüssen links und rechts, darin das\n"
            "Kennzeichen (Kontextmenü): fest Schraffur 45 Grad, flüssig Wellenlinien, gasförmig Punkte, Elektret\n"
            "Plus oben und Minus unten, halbleitend Kreuzschraffur, isolierend waagrechte Striche.  Unsicherheit:\n"
            "die Kennzeichen sind nicht gegen IEC 60617-2 nachgeprüft (Quelle nicht zugänglich); gewählt sind die\n"
            "verbreiteten Darstellungen.  Visio hat vier Verbindungspunkte, hier zwei wie bei allen Zweipolen.",
))

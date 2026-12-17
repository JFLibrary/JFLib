#!/usr/bin/env python3
# make_install.py -- (JD31) writes the stencil stencils/electrical_install (SH-E03 Elektro-Hausinstallation,
# own category; symbols after DIN EN 60617-11 for installation plans).  Deterministic; run it after a
# change here and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_install.py
#
# Symbols are sizes on paper (no master scale: on a plan of 1:50 they keep their size on paper).  The
# wall is at the bottom of the box: the connection point "Wand" in the middle of the bottom edge is
# where the symbol sits on a wall (turn the shape with the wall); a second point in the middle takes
# lines.  Pure line symbols (stencils/README.md, Stilregeln): line style Connector, QuickStyleType 3,
# line matrix 2 and line colour 100 (the variant's colour), so they show in every design; boxes with
# a text (meter, distribution board) take fill and text from Normal.
#
# Sizes and forms of the symbols added after the accepted seven follow them: sockets 6 mm wide, the
# semicircle 2.4 mm in radius on its chord 1.8 mm above the wall (the chord is the protective contact),
# switches a filled dot with levers that end in a cross stroke, luminaires a circle with a cross.  A
# letter code (TV, TP, RJ45, 3~) stands above the symbol (6 pt, dark text outside an area).  Devices
# of the distribution (breaker, residual current device) are single-line symbols upright, with a third
# connection point on top; earth and bonding take their lead at the top.  The wiring is a 1-D line in
# paper size (User.S): solid on the surface, dashed concealed (Prop.Concealed), oblique strokes for the
# number of conductors (Prop.Conductors, filled thin bars, so a dashed line keeps them whole).
#
# (JD44) The symbols of Visio's "Elektrik und Telekommunikation" (SH-175) that were missing are here too
# (the user's choice, 2026-12-07: no stencil of its own), drawn by the same rules; SH175 below names the
# Visio shape on each master that already drew it.  Order of the masters: the four quick shapes, sockets
# and outlets, switches and controls, luminaires and the fan, distribution and protection, wiring,
# earthing, signalling and detectors.

import math

from plans_common import Master, write_stencil, LANGS, q, n, moveto, lineto, earcto, ellipse, rect, poly, seg, W, H

GEN = "make_install.py"


def kw(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


def symbol(file, name_u, names, prompts, keywords, comment, w=6, h=6, text=None, boxed=False, points=None):
    m = Master(file, name_u, names, prompts, keywords, comment=comment, text=text,
               line_style="Connector", fill_style="Normal", text_style="Normal")
    m.cells(Width=(f"{n(w)} mm", f"{n(w / 25)} in"), Height=(f"{n(h)} mm", f"{n(h / 25)} in"),
            QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", QuickStyleFillMatrix="100",
            QuickStyleFontMatrix="1" if not boxed else "100")
    if not boxed:
        m.cells(FillForegnd="LineColor")
    m.connections(points or [("Width*0.5", "0", "0", "1"), ("Width*0.5", "Height*0.5")])
    return m


SOCKET_KW = kw("Steckdose, Schuko, Schutzkontakt, Elektro, Installation, DIN EN 60617-11",
               "socket outlet, protective contact, earthing, electrical, installation",
               "toma de corriente, enchufe, toma de tierra, eléctrico, instalación",
               "presa, presa schuko, contatto di terra, elettrico, impianto",
               "prise de courant, prise de terre, électrique, installation")


def socket(count):
    names = {1: kw("Steckdose mit Schutzkontakt", "Socket outlet with protective contact", "Toma con contacto de protección",
                   "Presa con contatto di terra", "Prise avec contact de terre"),
             2: kw("Doppelsteckdose mit Schutzkontakt", "Double socket outlet with protective contact", "Toma doble con contacto de protección",
                   "Presa doppia con contatto di terra", "Prise double avec contact de terre")}[count]
    prompts = {1: kw("Schutzkontaktsteckdose nach DIN EN 60617-11; die flache Seite zur Wand.",
                     "Socket outlet with protective contact after DIN EN 60617-11; the flat side towards the wall.",
                     "Toma con contacto de protección según DIN EN 60617-11; el lado plano hacia la pared.",
                     "Presa con contatto di terra secondo DIN EN 60617-11; il lato piatto verso la parete.",
                     "Prise avec contact de terre selon DIN EN 60617-11 ; le côté plat vers le mur."),
               2: kw("Zweifach-Schutzkontaktsteckdose nach DIN EN 60617-11 (zwei Striche); die flache Seite zur Wand.",
                     "Double socket outlet with protective contact after DIN EN 60617-11 (two strokes); the flat side towards the wall.",
                     "Toma doble con contacto de protección según DIN EN 60617-11 (dos trazos); el lado plano hacia la pared.",
                     "Presa doppia con contatto di terra secondo DIN EN 60617-11 (due tratti); il lato piatto verso la parete.",
                     "Prise double avec contact de terre selon DIN EN 60617-11 (deux traits) ; le côté plat vers le mur.")}[count]
    m = symbol("socket" if count == 1 else "socket_double", "Socket outlet" if count == 1 else "Double socket outlet", names, prompts,
               SOCKET_KW, "Steckdose (SH-E03): Halbkreis über der Wand, Querstrich des Schutzkontakts auf der Wandseite,\n"
                          "Anschlussstrich zur Wand; die Zweifachsteckdose mit zwei Strichen am Anschluss.")
    # the semicircle: centre at (W/2, 0.3 H), radius 0.4 W, round side away from the wall
    r = "Width*0.4"
    m.geom([moveto(f"Width*0.5-{r}", "Height*0.3"), earcto(f"Width*0.5+{r}", "Height*0.3", "Width*0.5", f"Height*0.3+{r}")]
           + seg(f"Width*0.5-{r}", "Height*0.3", f"Width*0.5+{r}", "Height*0.3"), nofill=True,
           comment="Halbkreis und Schutzkontakt (Querstrich auf der flachen Seite)")
    m.geom(seg("Width*0.5", "0", "Width*0.5", "Height*0.3"), nofill=True, comment="Anschluss zur Wand")
    if count == 2:
        m.geom(seg("Width*0.3", "Height*0.05", "Width*0.45", "Height*0.25") + seg("Width*0.55", "Height*0.05", "Width*0.7", "Height*0.25"),
               nofill=True, comment="zwei Striche: zweifach")
    return m


def switch(kind):
    data = {
        "off": ("switch", "Switch", kw("Ausschalter", "Switch", "Interruptor", "Interruttore", "Interrupteur"),
                kw("Ausschalter einpolig nach DIN EN 60617-11.", "Single-pole switch after DIN EN 60617-11.",
                   "Interruptor unipolar según DIN EN 60617-11.", "Interruttore unipolare secondo DIN EN 60617-11.",
                   "Interrupteur unipolaire selon DIN EN 60617-11."),
                "Ausschalter (SH-E03): Kreis, ein Strich schräg nach oben mit einem Querstrich am Ende."),
        "two": ("switch_two_way", "Two-way switch", kw("Wechselschalter", "Two-way switch", "Conmutador", "Deviatore", "Va-et-vient"),
                kw("Wechselschalter nach DIN EN 60617-11.", "Two-way switch after DIN EN 60617-11.", "Conmutador según DIN EN 60617-11.",
                   "Deviatore secondo DIN EN 60617-11.", "Interrupteur va-et-vient selon DIN EN 60617-11."),
                "Wechselschalter (SH-E03): Kreis, je ein Strich mit Querstrich schräg nach oben rechts und unten links."),
    }[kind]
    m = symbol(data[0], data[1], data[2], data[3],
               kw("Schalter, Lichtschalter, Elektro, Installation", "switch, light switch, electrical, installation",
                  "interruptor, eléctrico, instalación", "interruttore, elettrico, impianto", "interrupteur, électrique, installation"),
               data[4])
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.12", "Height*0.12")], comment="Kreis (gefüllt)")
    rows = seg("Width*0.58", "Height*0.58", "Width*0.88", "Height*0.88") + seg("Width*0.88", "Height*0.88", "Width*0.98", "Height*0.78")
    if kind == "two":
        rows += seg("Width*0.42", "Height*0.42", "Width*0.12", "Height*0.12") + seg("Width*0.12", "Height*0.12", "Width*0.02", "Height*0.22")
    m.geom(rows, nofill=True, comment="Hebel mit Querstrich")
    return m


def lamp():
    m = symbol("lamp", "Light outlet", kw("Leuchte", "Light outlet", "Punto de luz", "Punto luce", "Point lumineux"),
               kw("Leuchte (Auslass) nach DIN EN 60617-11: Kreis mit Kreuz.", "Light outlet after DIN EN 60617-11: circle with a cross.",
                  "Punto de luz según DIN EN 60617-11: círculo con una cruz.", "Punto luce secondo DIN EN 60617-11: cerchio con croce.",
                  "Point lumineux selon DIN EN 60617-11 : cercle avec une croix."),
               kw("Leuchte, Lampe, Licht, Auslass, Elektro", "light, lamp, light outlet, luminaire, electrical", "luz, lámpara, punto de luz",
                  "luce, lampada, punto luce", "lumière, lampe, luminaire"),
               "Leuchte (SH-E03): Kreis, darin ein Kreuz in den Diagonalen.", w=8, h=8)
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")], nofill=True, comment="Kreis")
    d = "0.35355"
    m.geom(seg(f"Width*(0.5-{d})", f"Height*(0.5-{d})", f"Width*(0.5+{d})", f"Height*(0.5+{d})")
           + seg(f"Width*(0.5-{d})", f"Height*(0.5+{d})", f"Width*(0.5+{d})", f"Height*(0.5-{d})"), nofill=True, comment="Kreuz")
    return m


def box(file, name_u, names, prompts, keywords, comment, label, w=10, h=6):
    m = symbol(file, name_u, names, prompts, keywords, comment, w=w, h=h, text={l: label for l in LANGS}, boxed=True)
    m.cells(LeftMargin="0 pt", RightMargin="0 pt", TopMargin="0 pt", BottomMargin="0 pt")
    m.chars([{"Size": "6 pt"}])
    m.geom(rect("0", "0", "Width", "Height"))
    return m


def distribution():
    m = box("distribution_board", "Distribution board",
            kw("Verteiler", "Distribution board", "Cuadro de distribución", "Quadro di distribuzione", "Tableau de distribution"),
            kw("Verteiler (Unterverteilung) nach DIN EN 60617-11; der Text nennt ihn.",
               "Distribution board after DIN EN 60617-11; the text names it.",
               "Cuadro de distribución según DIN EN 60617-11; el texto lo identifica.",
               "Quadro di distribuzione secondo DIN EN 60617-11; il testo lo identifica.",
               "Tableau de distribution selon DIN EN 60617-11 ; le texte le désigne."),
            kw("Verteiler, Unterverteilung, Sicherungskasten, Elektro", "distribution board, consumer unit, fuse box, electrical",
               "cuadro de distribución, cuadro eléctrico", "quadro elettrico, centralino", "tableau électrique, coffret"),
            "Verteiler (SH-E03): Rechteck, die rechte Hälfte gefüllt (Linienfarbe), Text links.", "UV", w=12, h=6)
    m.cells(TxtWidth="Width*0.5", TxtPinX="Width*0.25", TxtHeight="Height", TxtPinY="Height*0.5", TxtLocPinX="TxtWidth*0.5",
            TxtLocPinY="TxtHeight*0.5", FillForegnd="LineColor")
    m.sections = [s for s in m.sections if not s.startswith("[Geometry]")]
    m.geom(rect("0", "0", "Width", "Height"), nofill=True)
    m.geom(rect("Width*0.5", "0", "Width", "Height"), noline=True, comment="gefüllte Hälfte")
    return m


def meter():
    return box("meter", "Electricity meter", kw("Zähler", "Electricity meter", "Contador", "Contatore", "Compteur"),
               kw("Elektrizitätszähler nach DIN EN 60617-11: Rechteck mit kWh.", "Electricity meter after DIN EN 60617-11: rectangle with kWh.",
                  "Contador eléctrico según DIN EN 60617-11: rectángulo con kWh.", "Contatore elettrico secondo DIN EN 60617-11: rettangolo con kWh.",
                  "Compteur électrique selon DIN EN 60617-11 : rectangle avec kWh."),
               kw("Zähler, Stromzähler, kWh, Elektro", "meter, electricity meter, kWh, electrical", "contador, kWh, eléctrico",
                  "contatore, kWh, elettrico", "compteur, kWh, électrique"),
               "Zähler (SH-E03): Rechteck mit „kWh“.", "kWh", w=10, h=6)


# ------------------------------------------------------------------------------- the further symbols

def pt(x, y):
    """a point in fractions of the box"""
    return (W(x), H(y))


def path(pts):
    """an open polyline through points in fractions"""
    return [moveto(*pt(*pts[0]))] + [lineto(*pt(x, y)) for x, y in pts[1:]]


def fpoly(pts):
    """a closed figure through points in fractions"""
    return poly([pt(x, y) for x, y in pts])


def socket_rows(base, chord=True):
    """the socket's semicircle: centre (W/2, base), radius 0.4 W, the round side away from the wall;
    the chord (the protective contact) on the wall side"""
    rows = [moveto("Width*0.1", base), earcto("Width*0.9", base, "Width*0.5", f"{base}+Width*0.4")]
    if chord:
        rows += seg("Width*0.1", base, "Width*0.9", base)
    return rows


def text_above(m, size="6 pt"):
    """a letter code above the symbol (the top of a box 6 x 9 mm), dark outside any area"""
    m.cells(TxtPinX="Width*0.5", TxtPinY="Height*0.7333", TxtWidth="Width*2", TxtHeight="Height*0.5333", TxtLocPinX="TxtWidth*0.5",
            TxtLocPinY="TxtHeight*0.5", LeftMargin="0 pt", RightMargin="0 pt", TopMargin="0 pt", BottomMargin="0 pt", VerticalAlign="1",
            QuickStyleVariation="2")
    m.chars([{"Size": size}])
    m.paras([{"HorzAlign": "1"}])


def lever(a, r1=0.537, c=(0.5, 0.5)):
    """a switch's lever from the dot at a degrees, the cross stroke at its end turned clockwise (as
    the accepted switches: 45 deg, from 0.113 to 0.537, stroke 0.141)"""
    d = (math.cos(math.radians(a)), math.sin(math.radians(a)))
    s = (c[0] + 0.113 * d[0], c[1] + 0.113 * d[1])
    e = (c[0] + r1 * d[0], c[1] + r1 * d[1])
    b = (e[0] + 0.141 * d[1], e[1] - 0.141 * d[0])
    return path([s, e, b])


def dot(m, r=0.12, comment="Kreis (gefüllt)"):
    m.geom([ellipse("Width*0.5", "Height*0.5", f"Width*{n(r)}", f"Height*{n(r)}")], comment=comment)


def arrow_head(tip, d, length=0.22, half=0.09):
    """a filled arrowhead: tip and unit direction it points to (fractions of a square box)"""
    bx, by = tip[0] - length * d[0], tip[1] - length * d[1]
    return fpoly([tip, (bx - half * d[1], by + half * d[0]), (bx + half * d[1], by - half * d[0])])


SOCKET_MORE_KW = kw("Steckdose, Elektro, Installation, Installationsplan, DIN EN 60617-11",
                    "socket outlet, electrical, installation, installation plan",
                    "toma de corriente, eléctrico, instalación, plano de instalación",
                    "presa, elettrico, impianto, schema di installazione",
                    "prise de courant, électrique, installation, plan d'installation")


def more_kw(extra, base=SOCKET_MORE_KW):
    return {l: extra[l] + ", " + base[l] for l in LANGS}


def socket_plain():
    m = symbol("socket_plain", "Socket outlet without protective contact",
               kw("Steckdose ohne Schutzkontakt", "Socket outlet without protective contact", "Toma sin contacto de protección",
                  "Presa senza contatto di terra", "Prise sans contact de terre"),
               kw("Steckdose ohne Schutzkontakt nach DIN EN 60617-11; die offene Seite zur Wand.",
                  "Socket outlet without protective contact after DIN EN 60617-11; the open side towards the wall.",
                  "Toma sin contacto de protección según DIN EN 60617-11; el lado abierto hacia la pared.",
                  "Presa senza contatto di terra secondo DIN EN 60617-11; il lato aperto verso la parete.",
                  "Prise sans contact de terre selon DIN EN 60617-11 ; le côté ouvert vers le mur."),
               more_kw(kw("Steckdose ohne Schutzkontakt, Eurosteckdose", "plain socket, without earth", "toma sin tierra",
                          "presa senza terra", "prise sans terre")),
               "Steckdose ohne Schutzkontakt (SH-E03): der Halbkreis der Schutzkontaktsteckdose ohne den Querstrich, der\n"
               "Anschlussstrich von der Wand bis zur Mitte des Halbkreises.")
    m.geom(socket_rows("Height*0.3", chord=False), nofill=True, comment="Halbkreis (ohne Schutzkontakt)")
    m.geom(seg("Width*0.5", "0", "Width*0.5", "Height*0.3"), nofill=True, comment="Anschluss zur Wand")
    return m


def socket_triple():
    m = symbol("socket_triple", "Triple socket outlet",
               kw("Dreifachsteckdose mit Schutzkontakt", "Triple socket outlet with protective contact", "Toma triple con contacto de protección",
                  "Presa tripla con contatto di terra", "Prise triple avec contact de terre"),
               kw("Dreifach-Schutzkontaktsteckdose nach DIN EN 60617-11 (drei Striche); die flache Seite zur Wand.",
                  "Triple socket outlet with protective contact after DIN EN 60617-11 (three strokes); the flat side towards the wall.",
                  "Toma triple con contacto de protección según DIN EN 60617-11 (tres trazos); el lado plano hacia la pared.",
                  "Presa tripla con contatto di terra secondo DIN EN 60617-11 (tre tratti); il lato piatto verso la parete.",
                  "Prise triple avec contact de terre selon DIN EN 60617-11 (trois traits) ; le côté plat vers le mur."),
               more_kw(kw("Dreifachsteckdose, dreifach, Schuko", "triple socket, three-gang", "toma triple", "presa tripla",
                          "prise triple")),
               "Dreifachsteckdose (SH-E03): wie die Doppelsteckdose, drei Striche über dem Anschluss.")
    m.geom(socket_rows("Height*0.3"), nofill=True, comment="Halbkreis und Schutzkontakt")
    m.geom(seg("Width*0.5", "0", "Width*0.5", "Height*0.3"), nofill=True, comment="Anschluss zur Wand")
    m.geom(seg("Width*0.2", "Height*0.05", "Width*0.35", "Height*0.25") + seg("Width*0.425", "Height*0.05", "Width*0.575", "Height*0.25")
           + seg("Width*0.65", "Height*0.05", "Width*0.8", "Height*0.25"), nofill=True, comment="drei Striche: dreifach")
    return m


def socket_switched():
    m = symbol("socket_switched", "Switched socket outlet",
               kw("Abschaltbare Steckdose", "Switched socket outlet", "Toma con interruptor", "Presa con interruttore", "Prise commandée"),
               kw("Schutzkontaktsteckdose mit Schalter nach DIN EN 60617-11; die flache Seite zur Wand.",
                  "Socket outlet with protective contact and switch after DIN EN 60617-11; the flat side towards the wall.",
                  "Toma con contacto de protección e interruptor según DIN EN 60617-11; el lado plano hacia la pared.",
                  "Presa con contatto di terra e interruttore secondo DIN EN 60617-11; il lato piatto verso la parete.",
                  "Prise avec contact de terre et interrupteur selon DIN EN 60617-11 ; le côté plat vers le mur."),
               more_kw(kw("abschaltbare Steckdose, Schaltersteckdose, Schalter", "switched socket, socket with switch",
                          "toma con interruptor", "presa interrotta, presa con interruttore", "prise commandée, prise avec interrupteur")),
               "Abschaltbare Steckdose (SH-E03): Schutzkontaktsteckdose (wie dort, Kasten 6 x 7 mm) und ein Schalthebel mit\n"
               "Querstrich, der unter 60° vom Halbkreis abgeht.", h=7)
    m.geom(socket_rows("Width*0.3"), nofill=True, comment="Halbkreis und Schutzkontakt (Maße wie die Steckdose)")
    m.geom(seg("Width*0.5", "0", "Width*0.5", "Width*0.3"), nofill=True, comment="Anschluss zur Wand")
    # the lever: from the arc at 60 deg outwards, 2.7 mm, the cross stroke 0.9 mm
    a = math.radians(60)
    s = (0.5 + 0.4 * math.cos(a), 0.3 + 0.4 * math.sin(a))
    e = (s[0] + 0.45 * math.cos(a), s[1] + 0.45 * math.sin(a))
    b = (e[0] - 0.15 * math.sin(a), e[1] + 0.15 * math.cos(a))
    m.geom([moveto(f"Width*{n(s[0])}", f"Width*{n(s[1])}"), lineto(f"Width*{n(e[0])}", f"Width*{n(e[1])}"),
            lineto(f"Width*{n(b[0])}", f"Width*{n(b[1])}")], nofill=True, comment="Schalthebel mit Querstrich")
    return m


def socket_three_phase():
    m = symbol("socket_three_phase", "Three-phase socket outlet",
               kw("Drehstromsteckdose", "Three-phase socket outlet", "Toma trifásica", "Presa trifase", "Prise triphasée"),
               kw("Drehstromsteckdose mit Schutzkontakt nach DIN EN 60617-11, gekennzeichnet mit 3~; die flache Seite zur Wand.",
                  "Three-phase socket outlet with protective contact after DIN EN 60617-11, marked 3~; the flat side towards the wall.",
                  "Toma trifásica con contacto de protección según DIN EN 60617-11, marcada 3~; el lado plano hacia la pared.",
                  "Presa trifase con contatto di terra secondo DIN EN 60617-11, marcata 3~; il lato piatto verso la parete.",
                  "Prise triphasée avec contact de terre selon DIN EN 60617-11, marquée 3~ ; le côté plat vers le mur."),
               more_kw(kw("Drehstromsteckdose, CEE, Kraftstrom, 400 V, 3~", "three-phase socket, CEE, power socket, 400 V",
                          "toma trifásica, CEE, 400 V", "presa trifase, CEE, 400 V", "prise triphasée, CEE, 400 V")),
               "Drehstromsteckdose (SH-E03): Schutzkontaktsteckdose (Kasten 6 x 9 mm, Halbkreis wie dort) mit „3~“ darüber.",
               h=9, text={l: "3~" for l in LANGS})
    text_above(m)
    m.geom(socket_rows("Height*0.2"), nofill=True, comment="Halbkreis und Schutzkontakt")
    m.geom(seg("Width*0.5", "0", "Width*0.5", "Height*0.2"), nofill=True, comment="Anschluss zur Wand")
    return m


def outlet(file, name_u, names, prompts, keywords, comment, code):
    """a telecommunication outlet: a bracket open towards the wall on the line from the wall, its code above"""
    m = symbol(file, name_u, names, prompts, keywords, comment, h=9, text={l: code for l in LANGS})
    text_above(m)
    top = "Height*0.4667"
    m.geom([moveto("Width*0.1", "Height*0.2"), lineto("Width*0.1", top), lineto("Width*0.9", top), lineto("Width*0.9", "Height*0.2")],
           nofill=True, comment="Bügel, zur Wand offen")
    m.geom(seg("Width*0.5", "0", "Width*0.5", top), nofill=True, comment="Anschluss von der Wand bis zum Bügel")
    return m


TELECOM_KW = kw("Fernmeldesteckdose, Kommunikation, Elektro, Installation", "telecommunication outlet, communication, electrical, installation",
                "toma de telecomunicaciones, comunicación, instalación", "presa di telecomunicazione, comunicazione, impianto",
                "prise de télécommunication, communication, installation")


def outlet_tv():
    return outlet("outlet_tv", "Antenna outlet",
                  kw("Antennensteckdose", "Antenna outlet", "Toma de antena", "Presa d'antenna", "Prise d'antenne"),
                  kw("Antennensteckdose (Fernsehen und Rundfunk), Fernmeldesteckdose mit der Kennung TV nach DIN EN 60617-11.",
                     "Antenna outlet (television and radio), telecommunication outlet marked TV after DIN EN 60617-11.",
                     "Toma de antena (televisión y radio), toma de telecomunicaciones con la marca TV según DIN EN 60617-11.",
                     "Presa d'antenna (televisione e radio), presa di telecomunicazione con la sigla TV secondo DIN EN 60617-11.",
                     "Prise d'antenne (télévision et radio), prise de télécommunication marquée TV selon DIN EN 60617-11."),
                  more_kw(kw("Antennensteckdose, TV, SAT, Fernsehen, Koax", "antenna outlet, TV, satellite, coax", "toma de antena, TV, satélite",
                             "presa d'antenna, TV, satellite", "prise d'antenne, TV, satellite"), TELECOM_KW),
                  "Antennensteckdose (SH-E03): Fernmeldesteckdose (Bügel zur Wand offen, Anschlussstrich) mit „TV“ darüber.", "TV")


def outlet_phone():
    return outlet("outlet_phone", "Telephone outlet",
                  kw("Telefonsteckdose (TAE)", "Telephone outlet", "Toma de teléfono", "Presa telefonica", "Prise téléphonique"),
                  kw("Telefonsteckdose (TAE), Fernmeldesteckdose mit der Kennung TP nach DIN EN 60617-11.",
                     "Telephone outlet, telecommunication outlet marked TP after DIN EN 60617-11.",
                     "Toma de teléfono, toma de telecomunicaciones con la marca TP según DIN EN 60617-11.",
                     "Presa telefonica, presa di telecomunicazione con la sigla TP secondo DIN EN 60617-11.",
                     "Prise téléphonique, prise de télécommunication marquée TP selon DIN EN 60617-11."),
                  more_kw(kw("Telefonsteckdose, TAE, Telefon, TP, Anschlussdose", "telephone outlet, phone, TP, jack", "toma de teléfono, teléfono, TP",
                             "presa telefonica, telefono, TP", "prise téléphonique, téléphone, TP"), TELECOM_KW),
                  "Telefonsteckdose (SH-E03): Fernmeldesteckdose mit „TP“ darüber (Telefon, auch TAE).", "TP")


def outlet_data():
    return outlet("outlet_data", "Data outlet",
                  kw("Datensteckdose", "Data outlet", "Toma de datos", "Presa dati", "Prise de données"),
                  kw("Datensteckdose (Netzwerk), Fernmeldesteckdose mit der Kennung RJ45.",
                     "Data outlet (network), telecommunication outlet marked RJ45.",
                     "Toma de datos (red), toma de telecomunicaciones con la marca RJ45.",
                     "Presa dati (rete), presa di telecomunicazione con la sigla RJ45.",
                     "Prise de données (réseau), prise de télécommunication marquée RJ45."),
                  more_kw(kw("Datensteckdose, Netzwerkdose, RJ45, LAN, EDV", "data outlet, network outlet, RJ45, LAN, Ethernet",
                             "toma de datos, toma de red, RJ45", "presa dati, presa di rete, RJ45", "prise de données, prise réseau, RJ45"),
                          TELECOM_KW),
                  "Datensteckdose (SH-E03): Fernmeldesteckdose mit „RJ45“ darüber (Kennung frei wählbar, etwa EDV).", "RJ45")


def outlet_audio():
    """(JD44, SH-175) the telecommunication outlet with the loudspeaker in place of a letter code"""
    m = symbol("outlet_audio", "Audio outlet",
               kw("Lautsprecheranschluss", "Loudspeaker outlet", "Toma de altavoz", "Presa per altoparlante", "Prise haut-parleur"),
               kw("Lautsprecher- und Audioanschlussdose, Fernmeldesteckdose mit dem Zeichen des Lautsprechers nach DIN EN 60617-11.",
                  "Loudspeaker and audio outlet, a telecommunication outlet marked with the loudspeaker after DIN EN 60617-11.",
                  "Toma de altavoz y audio, toma de telecomunicaciones con el signo del altavoz según DIN EN 60617-11.",
                  "Presa per altoparlante e audio, presa di telecomunicazione con il segno dell'altoparlante secondo DIN EN 60617-11.",
                  "Prise haut-parleur et audio, prise de télécommunication marquée du haut-parleur selon DIN EN 60617-11."),
               more_kw(kw("Lautsprecheranschluss, Audioanschluss, Stereoanschluss, Lautsprecher, Audio", "loudspeaker outlet, audio outlet, stereo jack, speaker",
                          "toma de altavoz, audio, estéreo", "presa altoparlante, audio, stereo", "prise haut-parleur, audio, stéréo"), TELECOM_KW),
               "Lautsprecheranschluss (SH-175, Visio: Stereoanschluss): Fernmeldesteckdose (Bügel zur Wand offen, Kasten\n"
               "6 x 9 mm) mit dem Lautsprecher (Rechteck und Trichter) darüber statt einer Kennung (Deutung:\n"
               "Stereoanschluss = Lautsprecher-/Audiodose; IEC 60617 kennzeichnet Fernmeldesteckdosen mit Buchstaben oder\n"
               "dem Lautsprecherzeichen).", h=9)
    top = "Height*0.4667"
    m.geom([moveto("Width*0.1", "Height*0.2"), lineto("Width*0.1", top), lineto("Width*0.9", top), lineto("Width*0.9", "Height*0.2")],
           nofill=True, comment="Bügel, zur Wand offen")
    m.geom(seg("Width*0.5", "0", "Width*0.5", top), nofill=True, comment="Anschluss von der Wand bis zum Bügel")
    m.geom(path([(0.32, 0.62), (0.5, 0.62), (0.5, 0.84), (0.32, 0.84), (0.32, 0.62)])
           + path([(0.5, 0.62), (0.76, 0.54), (0.76, 0.92), (0.5, 0.84)]), nofill=True, comment="Lautsprecher: Rechteck und Trichter")
    return m


SWITCH_MORE_KW = kw("Schalter, Lichtschalter, Elektro, Installation", "switch, light switch, electrical, installation",
                    "interruptor, eléctrico, instalación", "interruttore, elettrico, impianto", "interrupteur, électrique, installation")


def switch_series():
    m = symbol("switch_series", "Two-circuit switch",
               kw("Serienschalter", "Two-circuit switch", "Interruptor doble", "Commutatore", "Interrupteur double allumage"),
               kw("Serienschalter (zwei Stromkreise von einer Stelle) nach DIN EN 60617-11.",
                  "Two-circuit switch (two circuits from one place) after DIN EN 60617-11.",
                  "Interruptor doble (dos circuitos desde un punto) según DIN EN 60617-11.",
                  "Commutatore (due circuiti da un punto) secondo DIN EN 60617-11.",
                  "Interrupteur double allumage (deux circuits depuis un point) selon DIN EN 60617-11."),
               more_kw(kw("Serienschalter, Doppelschalter, zwei Kreise", "two-circuit switch, double switch, series switch",
                          "interruptor doble", "commutatore, interruttore doppio", "double allumage, interrupteur double"), SWITCH_MORE_KW),
               "Serienschalter (SH-E03): Kreis (gefüllt) mit zwei Hebeln unter 20° und 60°, je mit Querstrich.")
    dot(m)
    m.geom(lever(60, 0.45) + lever(20, 0.45), nofill=True, comment="zwei Hebel mit Querstrich")
    return m


def switch_intermediate():
    m = symbol("switch_intermediate", "Intermediate switch",
               kw("Kreuzschalter", "Intermediate switch", "Conmutador de cruce", "Invertitore", "Permutateur"),
               kw("Kreuzschalter (zwischen zwei Wechselschaltern) nach DIN EN 60617-11.",
                  "Intermediate switch (between two two-way switches) after DIN EN 60617-11.",
                  "Conmutador de cruce (entre dos conmutadores) según DIN EN 60617-11.",
                  "Invertitore (tra due deviatori) secondo DIN EN 60617-11.",
                  "Permutateur (entre deux va-et-vient) selon DIN EN 60617-11."),
               more_kw(kw("Kreuzschalter, Zwischenschalter", "intermediate switch, cross switch", "conmutador de cruce", "invertitore",
                          "permutateur, inverseur"), SWITCH_MORE_KW),
               "Kreuzschalter (SH-E03): Kreis (gefüllt) mit vier Hebeln in den Diagonalen, je mit Querstrich (der\n"
               "Wechselschalter in beide Richtungen gekreuzt).")
    dot(m)
    m.geom(lever(45) + lever(135) + lever(225) + lever(315), nofill=True, comment="vier Hebel mit Querstrich")
    return m


def push_button():
    m = symbol("push_button", "Push-button",
               kw("Taster", "Push-button", "Pulsador", "Pulsante", "Bouton-poussoir"),
               kw("Taster (etwa für Stromstoßschalter oder Klingel) nach DIN EN 60617-11.",
                  "Push-button (for an impulse relay or a bell, say) after DIN EN 60617-11.",
                  "Pulsador (por ejemplo para telerruptor o timbre) según DIN EN 60617-11.",
                  "Pulsante (ad esempio per relè passo-passo o campanello) secondo DIN EN 60617-11.",
                  "Bouton-poussoir (par exemple pour télérupteur ou sonnerie) selon DIN EN 60617-11."),
               more_kw(kw("Taster, Drucktaster, Klingeltaster, Stromstoß", "push-button, button, bell push", "pulsador, botón",
                          "pulsante, tasto", "bouton-poussoir, poussoir"), SWITCH_MORE_KW),
               "Taster (SH-E03): offener Kreis mit einem gefüllten Punkt in der Mitte.")
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.22", "Height*0.22")], nofill=True, comment="Kreis")
    dot(m, 0.07, "Punkt (gefüllt)")
    return m


def dimmer():
    m = symbol("dimmer", "Dimmer",
               kw("Dimmer", "Dimmer", "Regulador de luz", "Variatore di luce", "Variateur"),
               kw("Dimmer (Schalter mit Helligkeitssteller) nach DIN EN 60617-11.",
                  "Dimmer (switch with brightness control) after DIN EN 60617-11.",
                  "Regulador de luz (interruptor con regulación) según DIN EN 60617-11.",
                  "Variatore di luce (interruttore con regolazione) secondo DIN EN 60617-11.",
                  "Variateur (interrupteur avec réglage de la luminosité) selon DIN EN 60617-11."),
               more_kw(kw("Dimmer, Helligkeit, Dimmschalter, regelbar", "dimmer, brightness, dimmer switch", "regulador, dimmer",
                          "variatore, dimmer", "variateur, gradateur"), SWITCH_MORE_KW),
               "Dimmer (SH-E03): der Ausschalter und ein Pfeil der Einstellbarkeit quer durch den Kreis (von rechts unten\n"
               "nach links oben).")
    dot(m)
    m.geom(lever(45), nofill=True, comment="Hebel mit Querstrich")
    d = (-math.sqrt(0.5), math.sqrt(0.5))
    m.geom(path([(0.85, 0.15), (0.15 - 0.22 * d[0] * 0.5, 0.85 - 0.22 * d[1] * 0.5)]), nofill=True, comment="Pfeil der Einstellbarkeit")
    m.geom(arrow_head((0.15, 0.85), d, 0.2, 0.07), noline=True)
    return m


def time_switch():
    m = symbol("time_switch", "Time switch",
               kw("Zeitschalter", "Time switch", "Interruptor horario", "Interruttore a tempo", "Minuterie"),
               kw("Zeitschalter (Treppenlichtzeitschalter oder Schaltuhr) nach DIN EN 60617-11.",
                  "Time switch (staircase timer or time clock) after DIN EN 60617-11.",
                  "Interruptor horario (temporizador de escalera o reloj) según DIN EN 60617-11.",
                  "Interruttore a tempo (temporizzatore luce scale o orologio) secondo DIN EN 60617-11.",
                  "Minuterie (minuterie d'escalier ou horloge) selon DIN EN 60617-11."),
               more_kw(kw("Zeitschalter, Treppenlicht, Schaltuhr, Timer", "time switch, staircase timer, timer, time clock",
                          "interruptor horario, temporizador", "interruttore a tempo, temporizzatore", "minuterie, horloge"), SWITCH_MORE_KW),
               "Zeitschalter (SH-E03): Kasten mit Uhr (Kreis, zwei Zeiger) auf einem Anschlussstrich zur Wand.")
    m.geom(seg("Width*0.5", "0", "Width*0.5", "Height*0.1"), nofill=True, comment="Anschluss zur Wand")
    m.geom(rect("Width*0.1", "Height*0.1", "Width*0.9", "Height*0.9"), nofill=True, comment="Kasten")
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.28", "Height*0.28")] + path([(0.5, 0.71), (0.5, 0.5), (0.66, 0.5)]), nofill=True,
           comment="Uhr")
    return m


def motion_detector():
    m = symbol("motion_detector", "Motion detector",
               kw("Bewegungsmelder", "Motion detector", "Detector de movimiento", "Rilevatore di movimento", "Détecteur de mouvement"),
               kw("Bewegungsmelder (Infrarot), schaltet Licht bei Bewegung; die flache Seite zur Wand.",
                  "Motion detector (infrared), switches the light on movement; the flat side towards the wall.",
                  "Detector de movimiento (infrarrojo), enciende la luz al detectar movimiento; el lado plano hacia la pared.",
                  "Rilevatore di movimento (infrarossi), accende la luce al movimento; il lato piatto verso la parete.",
                  "Détecteur de mouvement (infrarouge), allume la lumière au passage ; le côté plat vers le mur."),
               more_kw(kw("Bewegungsmelder, Präsenzmelder, PIR, Sensor", "motion detector, presence detector, PIR, sensor",
                          "detector de movimiento, sensor, PIR", "rilevatore di movimento, sensore, PIR", "détecteur de mouvement, capteur, PIR"),
                       SWITCH_MORE_KW),
               "Bewegungsmelder (SH-E03): gefüllte Kuppel (Halbkreis) auf einem Anschlussstrich zur Wand, drei Strahlen\n"
               "(Erfassungsbereich).")
    m.geom(seg("Width*0.5", "0", "Width*0.5", "Height*0.2"), nofill=True, comment="Anschluss zur Wand")
    m.geom([moveto("Width*0.25", "Height*0.2"), earcto("Width*0.75", "Height*0.2", "Width*0.5", "Height*0.45"), lineto("Width*0.25", "Height*0.2")],
           comment="Kuppel (gefüllt)")
    rays = []
    for a in (30, 90, 150):
        c, s = math.cos(math.radians(a)), math.sin(math.radians(a))
        rays += path([(0.5 + 0.33 * c, 0.2 + 0.33 * s), (0.5 + 0.55 * c, 0.2 + 0.55 * s)])
    m.geom(rays, nofill=True, comment="Strahlen")
    return m


# ---- (JD44) the symbols of Visio's "Elektrik und Telekommunikation" (SH-175) that SH-E03 lacked (the user's
# choice, 2026-12-07: no stencil of its own); the six of the JD44 probe sheet first lived in
# svc_common/hs_electrical.py.  Forms after DIN EN 60617-11 as far as known without the norm's text; each
# comment says "Deutung" where the form is an interpretation.

INSTALL_KW = kw("Elektro, Installation, Installationsplan, DIN EN 60617-11", "electrical, installation, installation plan",
                "eléctrico, instalación, plano de instalación", "elettrico, impianto, schema di installazione",
                "électrique, installation, plan d'installation")


def maintenance_switch():
    m = symbol("maintenance_switch", "Maintenance switch",
               kw("Wartungsschalter", "Maintenance switch", "Interruptor de mantenimiento", "Interruttore di manutenzione",
                  "Interrupteur de maintenance"),
               kw("Wartungsschalter (Reparaturschalter) an einem Gerät: Ausschalter dreipolig nach DIN EN 60617-11.",
                  "Maintenance (repair) switch at a device: three-pole switch after DIN EN 60617-11.",
                  "Interruptor de mantenimiento junto a un equipo: interruptor tripolar según DIN EN 60617-11.",
                  "Interruttore di manutenzione presso un apparecchio: interruttore tripolare secondo DIN EN 60617-11.",
                  "Interrupteur de maintenance près d'un appareil : interrupteur tripolaire selon DIN EN 60617-11."),
               more_kw(kw("Wartungsschalter, Reparaturschalter, Revisionsschalter, dreipolig, abschließbar",
                          "maintenance switch, repair switch, isolator, three-pole, lockable", "interruptor de mantenimiento, tripolar",
                          "interruttore di manutenzione, tripolare", "interrupteur de maintenance, tripolaire"), SWITCH_MORE_KW),
               "Wartungsschalter (SH-175, Visio: Wartungsschalter): der Ausschalter mit drei Querstrichen am Hebel (dreipolig,\n"
               "wie der Reparaturschalter einer Drehstromanlage).  Deutung: DIN EN 60617-11 zeigt die Polzahl mit den\n"
               "Querstrichen; ein eigenes Zeichen für den Wartungsschalter gibt es nicht.")
    dot(m)
    d = (math.sqrt(0.5), math.sqrt(0.5))
    rows = path([(0.5 + 0.113 * d[0], 0.5 + 0.113 * d[1]), (0.5 + 0.537 * d[0], 0.5 + 0.537 * d[1])])
    for r in (0.537, 0.447, 0.357):
        e = (0.5 + r * d[0], 0.5 + r * d[1])
        rows += path([e, (e[0] + 0.141 * d[1], e[1] - 0.141 * d[0])])
    m.geom(rows, nofill=True, comment="Hebel mit drei Querstrichen (dreipolig)")
    return m


def pull_switch():
    m = symbol("pull_switch", "Pull switch",
               kw("Zugschalter", "Pull switch", "Interruptor de tirador", "Interruttore a tirante", "Interrupteur à tirette"),
               kw("Zugschalter einpolig nach DIN EN 60617-11: der Ausschalter mit der Zugschnur.",
                  "Pull-cord switch, single-pole, after DIN EN 60617-11: the switch with its cord.",
                  "Interruptor de tirador unipolar según DIN EN 60617-11: el interruptor con su cordón.",
                  "Interruttore a tirante unipolare secondo DIN EN 60617-11: l'interruttore con il cordone.",
                  "Interrupteur à tirette unipolaire selon DIN EN 60617-11 : l'interrupteur avec son cordon."),
               more_kw(kw("Zugschalter, Schnurschalter, Schalter", "pull switch, cord switch, switch", "interruptor de tirador",
                          "interruttore a tirante", "interrupteur à tirette"), INSTALL_KW),
               "Zugschalter (SH-175, Visio: Schnurschalter): Ausschalter, vom Hebel eine Zugschnur senkrecht nach unten mit\n"
               "kleinem Kreis (Deutung).")
    dot(m)
    m.geom(lever(45), nofill=True, comment="Hebel mit Querstrich")
    m.geom(path([(0.88, 0.88), (0.88, 0.25)]), nofill=True, comment="Zugschnur")
    m.geom([ellipse("Width*0.88", "Height*0.18", "Width*0.07", "Height*0.07")], nofill=True, comment="Griff")
    return m


def thermostat():
    m = symbol("room_thermostat", "Room thermostat",
               kw("Raumthermostat", "Room thermostat", "Termostato de ambiente", "Termostato ambiente", "Thermostat d'ambiance"),
               kw("Raumtemperaturregler (Thermostat) nach DIN EN 60617-11: Kreis mit Theta.",
                  "Room thermostat after DIN EN 60617-11: circle with theta.",
                  "Termostato de ambiente según DIN EN 60617-11: círculo con theta.",
                  "Termostato ambiente secondo DIN EN 60617-11: cerchio con theta.",
                  "Thermostat d'ambiance selon DIN EN 60617-11 : cercle avec thêta."),
               more_kw(kw("Thermostat, Raumthermostat, Temperaturregler, Heizung", "thermostat, room thermostat, temperature controller, heating",
                          "termostato, calefacción", "termostato, riscaldamento", "thermostat, chauffage"), INSTALL_KW),
               "Raumthermostat (SH-175, Visio: Thermostat): Kreis, darin ein Theta als Ellipse mit Querstrich (Deutung).")
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.45", "Height*0.45")], nofill=True, comment="Kreis")
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.14", "Height*0.25")] + seg("Width*0.36", "Height*0.5", "Width*0.64", "Height*0.5"),
           nofill=True, comment="Theta")
    return m


LIGHT_MORE_KW =kw("Leuchte, Licht, Elektro, Installation", "luminaire, light, electrical, installation", "luminaria, luz, instalación",
                   "lampada, luce, impianto", "luminaire, lumière, installation")


def wall_light():
    m = symbol("wall_light", "Wall luminaire",
               kw("Wandleuchte", "Wall luminaire", "Aplique de pared", "Applique", "Applique murale"),
               kw("Wandleuchte nach DIN EN 60617-11: Leuchte mit Anschlussstrich zur Wand.",
                  "Wall luminaire after DIN EN 60617-11: a luminaire with its line to the wall.",
                  "Aplique de pared según DIN EN 60617-11: luminaria con su línea hacia la pared.",
                  "Applique secondo DIN EN 60617-11: lampada con la linea verso la parete.",
                  "Applique murale selon DIN EN 60617-11 : luminaire avec son trait vers le mur."),
               more_kw(kw("Wandleuchte, Wandauslass, Wandlampe", "wall luminaire, wall light, wall lamp", "aplique, lámpara de pared",
                          "applique, lampada da parete", "applique, lampe murale"), LIGHT_MORE_KW),
               "Wandleuchte (SH-E03): die Leuchte (Kreis mit Kreuz, 8 mm) über einem Anschlussstrich zur Wand.", w=8, h=10)
    m.geom(seg("Width*0.5", "0", "Width*0.5", "Height*0.2"), nofill=True, comment="Anschluss zur Wand")
    m.geom([ellipse("Width*0.5", "Height*0.6", "Width*0.5", "Height*0.4")], nofill=True, comment="Kreis")
    d = 0.35355
    m.geom(seg(W(0.5 - d), H(0.6 - d * 0.8), W(0.5 + d), H(0.6 + d * 0.8)) + seg(W(0.5 - d), H(0.6 + d * 0.8), W(0.5 + d), H(0.6 - d * 0.8)),
           nofill=True, comment="Kreuz")
    return m


def tube(m):
    m.geom(seg("0", "Height*0.5", "Width", "Height*0.5") + seg("0", "Height*0.1", "0", "Height*0.9") + seg("Width", "Height*0.1", "Width", "Height*0.9"),
           nofill=True, comment="Leuchtstoffröhre: Strich mit Endstrichen")


def fluorescent():
    m = symbol("fluorescent", "Fluorescent luminaire",
               kw("Leuchtstofflampe", "Fluorescent luminaire", "Luminaria fluorescente", "Lampada fluorescente", "Luminaire fluorescent"),
               kw("Leuchte für Leuchtstofflampen (Langfeldleuchte) nach DIN EN 60617-11.",
                  "Luminaire for fluorescent lamps (batten) after DIN EN 60617-11.",
                  "Luminaria para lámparas fluorescentes según DIN EN 60617-11.",
                  "Apparecchio per lampade fluorescenti secondo DIN EN 60617-11.",
                  "Luminaire pour tubes fluorescents selon DIN EN 60617-11."),
               more_kw(kw("Leuchtstofflampe, Leuchtstoffröhre, Langfeldleuchte, Röhre", "fluorescent lamp, tube, batten",
                          "fluorescente, tubo", "fluorescente, tubo, plafoniera", "fluorescent, tube, réglette"), LIGHT_MORE_KW),
               "Leuchtstofflampe (SH-E03): waagerechter Strich mit Endstrichen, 16 x 4 mm.", w=16, h=4)
    tube(m)
    return m


def emergency_light():
    m = symbol("emergency_light", "Emergency luminaire",
               kw("Notleuchte", "Emergency luminaire", "Luminaria de emergencia", "Lampada di emergenza", "Luminaire de secours"),
               kw("Leuchte für Sicherheitsbeleuchtung (Notleuchte) nach DIN EN 60617-11.",
                  "Luminaire for emergency lighting after DIN EN 60617-11.",
                  "Luminaria de alumbrado de emergencia según DIN EN 60617-11.",
                  "Apparecchio per illuminazione di emergenza secondo DIN EN 60617-11.",
                  "Luminaire d'éclairage de sécurité selon DIN EN 60617-11."),
               more_kw(kw("Notleuchte, Sicherheitsleuchte, Notbeleuchtung, Rettungsweg", "emergency luminaire, emergency lighting, escape route",
                          "emergencia, alumbrado de emergencia", "emergenza, illuminazione di emergenza", "secours, éclairage de sécurité, BAES"),
                       LIGHT_MORE_KW),
               "Notleuchte (SH-E03): die Leuchtstofflampe mit einem Kreuz in der Mitte.", w=16, h=4)
    tube(m)
    m.geom(seg("Width*0.4", "Height*0.1", "Width*0.6", "Height*0.9") + seg("Width*0.4", "Height*0.9", "Width*0.6", "Height*0.1"),
           nofill=True, comment="Kreuz")
    return m


def spotlight():
    m = symbol("spotlight", "Spotlight",
               kw("Strahler", "Spotlight", "Foco", "Faretto", "Spot"),
               kw("Strahler (gerichtetes Licht) nach DIN EN 60617-11; der Lichtkegel zeigt die Richtung.",
                  "Spotlight (directed light) after DIN EN 60617-11; the beam shows the direction.",
                  "Foco (luz dirigida) según DIN EN 60617-11; el haz indica la dirección.",
                  "Faretto (luce orientata) secondo DIN EN 60617-11; il fascio indica la direzione.",
                  "Spot (lumière dirigée) selon DIN EN 60617-11 ; le faisceau indique la direction."),
               more_kw(kw("Strahler, Spot, Scheinwerfer, Einbaustrahler", "spotlight, spot, floodlight, downlight", "foco, proyector",
                          "faretto, proiettore", "spot, projecteur"), LIGHT_MORE_KW),
               "Strahler (SH-E03): kleine Leuchte (Kreis mit Kreuz) unten, der Lichtkegel nach oben (von der Wand weg).", w=8, h=8)
    r, c = 0.25, 0.3
    m.geom([ellipse("Width*0.5", f"Height*{n(c)}", f"Width*{n(r)}", f"Height*{n(r)}")], nofill=True, comment="Kreis")
    d = r * math.sqrt(0.5)
    m.geom(seg(W(0.5 - d), H(c - d), W(0.5 + d), H(c + d)) + seg(W(0.5 - d), H(c + d), W(0.5 + d), H(c - d)), nofill=True, comment="Kreuz")
    m.geom(path([(0.5 - d, c + d), (0.12, 0.98)]) + path([(0.5 + d, c + d), (0.88, 0.98)]), nofill=True, comment="Lichtkegel")
    return m


def recessed_light():
    m = symbol("recessed_light", "Recessed luminaire",
               kw("Einbauleuchte", "Recessed luminaire", "Luminaria empotrada", "Apparecchio da incasso", "Luminaire encastré"),
               kw("Einbauleuchte (Deckeneinbau): die Leuchte im Quadrat, nach DIN EN 60617-11.",
                  "Recessed luminaire (ceiling): the luminaire in a square, after DIN EN 60617-11.",
                  "Luminaria empotrada (techo): la luminaria en un cuadrado, según DIN EN 60617-11.",
                  "Apparecchio da incasso (soffitto): l'apparecchio in un quadrato, secondo DIN EN 60617-11.",
                  "Luminaire encastré (plafond) : le luminaire dans un carré, selon DIN EN 60617-11."),
               more_kw(kw("Einbauleuchte, Downlight, Deckenleuchte", "recessed luminaire, downlight, ceiling light", "empotrada, downlight",
                          "incasso, downlight", "encastré, downlight"), LIGHT_MORE_KW),
               "Einbauleuchte (SH-175, Visio: Eingelassene Deckenleuchte): Kreis mit Kreuz im Quadrat (Deutung).", w=8, h=8)
    m.geom(rect("0", "0", "Width", "Height"), nofill=True, comment="Quadrat")
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.36", "Height*0.36")], nofill=True, comment="Kreis")
    d = "0.2546"
    m.geom(seg(f"Width*(0.5-{d})", f"Height*(0.5-{d})", f"Width*(0.5+{d})", f"Height*(0.5+{d})")
           + seg(f"Width*(0.5-{d})", f"Height*(0.5+{d})", f"Width*(0.5+{d})", f"Height*(0.5-{d})"), nofill=True, comment="Kreuz")
    return m


def light_strip():
    m = symbol("light_strip", "Light strip",
               kw("Lichtband", "Light strip", "Línea de luz", "Linea luminosa", "Ligne lumineuse"),
               kw("Lichtband aus drei Leuchten für Leuchtstofflampen nach DIN EN 60617-11.",
                  "Light strip of three fluorescent luminaires after DIN EN 60617-11.",
                  "Línea de luz de tres luminarias fluorescentes según DIN EN 60617-11.",
                  "Linea luminosa di tre apparecchi fluorescenti secondo DIN EN 60617-11.",
                  "Ligne lumineuse de trois luminaires fluorescents selon DIN EN 60617-11."),
               more_kw(kw("Lichtband, Lichtleiste, Langfeldleuchte, Leuchtstofflampe", "light strip, light line, batten, fluorescent",
                          "línea de luz, fluorescente", "linea luminosa, fluorescente", "ligne lumineuse, fluorescent"), LIGHT_MORE_KW),
               "Lichtband (SH-175, Visio: Lichtleiste): drei Leuchtstofflampen-Striche hintereinander, 48 x 4 mm.", w=48, h=4)
    rows = seg("0", "Height*0.5", "Width", "Height*0.5")
    for k in range(4):
        x = f"Width*{k / 3:.4f}".replace("*0.0000", "*0")
        rows += seg(x, "Height*0.1", x, "Height*0.9")
    m.geom(rows, nofill=True, comment="drei Röhren mit Endstrichen")
    return m


def office_light():
    m = symbol("office_light", "Office luminaire",
               kw("Büroleuchte (Mehrlampenleuchte)", "Office luminaire", "Luminaria de oficina", "Apparecchio per ufficio", "Luminaire de bureau"),
               kw("Büroleuchte (Rasterleuchte) für drei Leuchtstofflampen nach DIN EN 60617-11: drei Röhren nebeneinander.",
                  "Office luminaire (louvre luminaire) for three fluorescent lamps after DIN EN 60617-11: three tubes side by side.",
                  "Luminaria de oficina (de rejilla) para tres lámparas fluorescentes según DIN EN 60617-11: tres tubos paralelos.",
                  "Apparecchio per ufficio (a lamelle) per tre lampade fluorescenti secondo DIN EN 60617-11: tre tubi affiancati.",
                  "Luminaire de bureau (à ventelles) pour trois tubes fluorescents selon DIN EN 60617-11 : trois tubes côte à côte."),
               more_kw(kw("Büroleuchte, Rasterleuchte, Mehrlampenleuchte, Leuchtstofflampe, drei Lampen", "office luminaire, louvre luminaire, three lamps, fluorescent",
                          "luminaria de oficina, fluorescente", "apparecchio per ufficio, fluorescente", "luminaire de bureau, fluorescent"),
                       LIGHT_MORE_KW),
               "Büroleuchte (SH-175, Visio: Büroleuchte): Leuchte für drei Leuchtstofflampen, drei Striche zwischen gemeinsamen\n"
               "Endstrichen, 16 x 6 mm (Deutung: DIN EN 60617-11 zeigt die Zahl der Lampen mit parallelen Strichen).", w=16, h=6)
    rows = seg("0", "Height*0.05", "0", "Height*0.95") + seg("Width", "Height*0.05", "Width", "Height*0.95")
    for y in (0.2, 0.5, 0.8):
        rows += seg("0", f"Height*{y}", "Width", f"Height*{y}")
    m.geom(rows, nofill=True, comment="drei Röhren zwischen den Endstrichen")
    return m


def exit_sign():
    m = symbol("exit_sign", "Exit sign luminaire",
               kw("Rettungszeichenleuchte", "Exit sign luminaire", "Señal luminosa de salida", "Lampada di segnalazione uscita",
                  "Bloc de signalisation d'issue"),
               kw("Rettungszeichenleuchte (Notsignal) für die Sicherheitsbeleuchtung: das beleuchtete Rettungszeichen mit dem Pfeil der Fluchtrichtung.",
                  "Exit sign luminaire (emergency signal) of the emergency lighting: the lit safety sign with the arrow of the escape direction.",
                  "Señal luminosa de salida del alumbrado de emergencia: la señal iluminada con la flecha de evacuación.",
                  "Lampada di segnalazione uscita dell'illuminazione di emergenza: il segnale illuminato con la freccia di fuga.",
                  "Bloc de signalisation d'issue de l'éclairage de sécurité : le signe éclairé avec la flèche d'évacuation."),
               more_kw(kw("Rettungszeichenleuchte, Notsignal, Notausgang, Fluchtweg, Sicherheitsbeleuchtung", "exit sign, emergency signal, escape route, exit",
                          "salida de emergencia, señalización", "uscita di emergenza, segnaletica", "issue de secours, signalisation, BAES"),
                       LIGHT_MORE_KW),
               "Rettungszeichenleuchte (SH-175, Visio: Notsignal): Kasten (das Zeichen) 10 x 6 mm auf einem Anschlussstrich zur\n"
               "Wand, darin ein voller Pfeil der Fluchtrichtung (Deutung: Notsignal = Rettungszeichenleuchte; die\n"
               "Fluchtrichtung wechselt mit Spiegeln).", w=10, h=6)
    m.geom(seg("Width*0.5", "0", "Width*0.5", "Height*0.15"), nofill=True, comment="Anschluss zur Wand")
    m.geom(rect("Width*0.04", "Height*0.15", "Width*0.96", "Height*0.95"), nofill=True, comment="Kasten (Zeichen)")
    m.geom(fpoly([(0.12, 0.55), (0.36, 0.83), (0.36, 0.66), (0.86, 0.66), (0.86, 0.44), (0.36, 0.44), (0.36, 0.27)]), noline=True,
           comment="voller Pfeil der Fluchtrichtung")
    return m


def ceiling_fan():
    m = symbol("ceiling_fan", "Ceiling fan",
               kw("Deckenventilator", "Ceiling fan", "Ventilador de techo", "Ventilatore a soffitto", "Ventilateur de plafond"),
               kw("Ventilator (Deckenventilator) nach DIN EN 60617-11: Kreis mit drei Flügeln.",
                  "Fan (ceiling fan) after DIN EN 60617-11: circle with three blades.",
                  "Ventilador (de techo) según DIN EN 60617-11: círculo con tres aspas.",
                  "Ventilatore (a soffitto) secondo DIN EN 60617-11: cerchio con tre pale.",
                  "Ventilateur (de plafond) selon DIN EN 60617-11 : cercle avec trois pales."),
               more_kw(kw("Ventilator, Deckenventilator, Lüfter", "fan, ceiling fan, ventilator", "ventilador", "ventilatore", "ventilateur"), INSTALL_KW),
               "Deckenventilator (SH-175, Visio: Deckenventilator): Kreis mit drei Flügeln als Dreiecke (Deutung).", w=8, h=8)
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")], nofill=True, comment="Kreis")
    for k in range(3):
        a = math.radians(90 + 120 * k)
        b1, b2 = a - math.radians(14), a + math.radians(14)
        p0 = (0.5, 0.5)
        p1 = (0.5 + 0.42 * math.cos(b1), 0.5 + 0.42 * math.sin(b1))
        p2 = (0.5 + 0.42 * math.cos(b2), 0.5 + 0.42 * math.sin(b2))
        m.geom(fpoly([p0, (round(p1[0], 4), round(p1[1], 4)), (round(p2[0], 4), round(p2[1], 4))]), comment="Flügel" if k == 0 else None)
    m.cells(FillForegnd="LineColor")
    return m


DIST_MORE_KW = kw("Elektro, Verteilung, Installation", "electrical, distribution, installation", "eléctrico, distribución, instalación",
                  "elettrico, distribuzione, impianto", "électrique, distribution, installation")


def main_distribution():
    m = box("main_distribution", "Main distribution board",
            kw("Hauptverteilung", "Main distribution board", "Cuadro general", "Quadro generale", "Tableau général"),
            kw("Hauptverteilung nach DIN EN 60617-11, wie der Verteiler; der Text nennt sie.",
               "Main distribution board after DIN EN 60617-11, like the distribution board; the text names it.",
               "Cuadro general según DIN EN 60617-11, como el cuadro de distribución; el texto lo identifica.",
               "Quadro generale secondo DIN EN 60617-11, come il quadro di distribuzione; il testo lo identifica.",
               "Tableau général selon DIN EN 60617-11, comme le tableau de distribution ; le texte le désigne."),
            more_kw(kw("Hauptverteilung, HV, Hauptverteiler, Zählerschrank", "main distribution board, main panel, MDB",
                       "cuadro general, cuadro principal", "quadro generale, quadro principale", "tableau général, TGBT"), DIST_MORE_KW),
            "Hauptverteilung (SH-E03): wie der Verteiler, Text „HV“.", "HV", w=12, h=6)
    m.cells(TxtWidth="Width*0.5", TxtPinX="Width*0.25", TxtHeight="Height", TxtPinY="Height*0.5", TxtLocPinX="TxtWidth*0.5",
            TxtLocPinY="TxtHeight*0.5", FillForegnd="LineColor")
    m.sections = [s for s in m.sections if not s.startswith("[Geometry]")]
    m.geom(rect("0", "0", "Width", "Height"), nofill=True)
    m.geom(rect("Width*0.5", "0", "Width", "Height"), noline=True, comment="gefüllte Hälfte")
    return m


def service_box():
    m = box("service_box", "Service connection box",
            kw("Hausanschlusskasten", "Service connection box", "Caja general de protección", "Cassetta di allacciamento",
               "Coffret de branchement"),
            kw("Hausanschlusskasten (Übergabe vom Netz ins Haus) nach DIN EN 60617-11; der Text nennt ihn.",
               "Service connection box (where the supply enters the house) after DIN EN 60617-11; the text names it.",
               "Caja general de protección (entrada de la acometida) según DIN EN 60617-11; el texto la identifica.",
               "Cassetta di allacciamento (ingresso della fornitura) secondo DIN EN 60617-11; il testo la identifica.",
               "Coffret de branchement (arrivée du réseau) selon DIN EN 60617-11 ; le texte le désigne."),
            more_kw(kw("Hausanschlusskasten, HAK, Hausanschluss, Zählerplatz, Netzanschluss", "service connection box, service entrance, supply",
                       "caja general de protección, acometida", "cassetta di allacciamento, fornitura", "coffret de branchement, branchement"),
                    DIST_MORE_KW),
            "Hausanschlusskasten (SH-E03): Rechteck mit der Diagonale, die Hälfte rechts unten gefüllt, Text „HAK“ links oben.",
            "HAK", w=10, h=6)
    m.cells(TxtWidth="Width*0.56", TxtPinX="Width*0.28", TxtHeight="Height*0.5", TxtPinY="Height*0.75", TxtLocPinX="TxtWidth*0.5",
            TxtLocPinY="TxtHeight*0.5", FillForegnd="LineColor")
    m.sections = [s for s in m.sections if not s.startswith("[Geometry]")]
    m.geom(rect("0", "0", "Width", "Height"), nofill=True)
    m.geom(poly([("0", "0"), ("Width", "0"), ("Width", "Height")]), noline=True, comment="gefüllte Hälfte unter der Diagonale")
    return m


UPRIGHT = [("Width*0.5", "0", "0", "1"), ("Width*0.5", "Height*0.5"), ("Width*0.5", "Height", "0", "-1")]


def breaker_rows(m):
    m.geom(seg("Width*0.5", "0", "Width*0.5", "Height*0.3") + seg("Width*0.5", "Height*0.7", "Width*0.5", "Height"), nofill=True,
           comment="Leiter unten und oben")
    m.geom(seg("Width*0.5", "Height*0.3", "Width*0.85", "Height*0.68"), nofill=True, comment="Schaltstück (offen)")
    m.geom(seg("Width*0.38", "Height*0.64", "Width*0.62", "Height*0.76") + seg("Width*0.38", "Height*0.76", "Width*0.62", "Height*0.64"),
           nofill=True, comment="Kreuz am festen Kontakt: Leistungsschalter")


def circuit_breaker():
    m = symbol("circuit_breaker", "Miniature circuit breaker",
               kw("Leitungsschutzschalter", "Miniature circuit breaker", "Interruptor magnetotérmico", "Interruttore magnetotermico",
                  "Disjoncteur divisionnaire"),
               kw("Leitungsschutzschalter (Sicherungsautomat) als einpoliges Schaltzeichen nach DIN EN 60617.",
                  "Miniature circuit breaker as a single-line symbol after DIN EN 60617.",
                  "Interruptor magnetotérmico como símbolo unifilar según DIN EN 60617.",
                  "Interruttore magnetotermico come simbolo unifilare secondo DIN EN 60617.",
                  "Disjoncteur divisionnaire en symbole unifilaire selon DIN EN 60617."),
               more_kw(kw("Leitungsschutzschalter, LS-Schalter, Sicherungsautomat, Sicherung, MCB", "circuit breaker, MCB, breaker, fuse",
                          "magnetotérmico, interruptor automático, PIA", "magnetotermico, interruttore automatico", "disjoncteur, protection"),
                       DIST_MORE_KW),
               "Leitungsschutzschalter (SH-E03): aufrechtes Schaltzeichen 6 x 10 mm, Leiter unten und oben, offenes\n"
               "Schaltstück, Kreuz am festen Kontakt; Verbindungspunkte unten, Mitte, oben.", h=10, points=UPRIGHT)
    breaker_rows(m)
    return m


def rcd():
    m = symbol("rcd", "Residual current device",
               kw("Fehlerstromschutzschalter", "Residual current device", "Interruptor diferencial", "Interruttore differenziale",
                  "Interrupteur différentiel"),
               kw("Fehlerstromschutzschalter (FI, RCD) als einpoliges Schaltzeichen: Schalter mit Summenstromwandler.",
                  "Residual current device (RCD) as a single-line symbol: a switch with a summation current transformer.",
                  "Interruptor diferencial como símbolo unifilar: interruptor con transformador toroidal.",
                  "Interruttore differenziale come simbolo unifilare: interruttore con trasformatore toroidale.",
                  "Interrupteur différentiel en symbole unifilaire : interrupteur avec tore de détection."),
               more_kw(kw("Fehlerstromschutzschalter, FI-Schalter, RCD, FI, Personenschutz", "residual current device, RCD, RCCB, earth leakage",
                          "diferencial, interruptor diferencial", "differenziale, salvavita", "différentiel, interrupteur différentiel, DDR"),
                       DIST_MORE_KW),
               "Fehlerstromschutzschalter (SH-E03): wie der Leitungsschutzschalter, dazu der Summenstromwandler (Ellipse um\n"
               "den unteren Leiter) und die gestrichelte Wirkverbindung zum Schaltstück.", h=10, points=UPRIGHT)
    breaker_rows(m)
    m.geom([ellipse("Width*0.5", "Height*0.15", "Width*0.25", "Height*0.05")], nofill=True, comment="Summenstromwandler")
    m.geom(seg("Width*0.75", "Height*0.2", "Width*0.75", "Height*0.28") + seg("Width*0.75", "Height*0.34", "Width*0.75", "Height*0.42")
           + seg("Width*0.75", "Height*0.48", "Width*0.75", "Height*0.56"), nofill=True, comment="Wirkverbindung (gestrichelt)")
    return m


def junction_box():
    m = symbol("junction_box", "Junction box",
               kw("Abzweigdose", "Junction box", "Caja de derivación", "Scatola di derivazione", "Boîte de dérivation"),
               kw("Abzweigdose nach DIN EN 60617-11; die Leitungen enden an ihrem Mittelpunkt.",
                  "Junction box after DIN EN 60617-11; the wiring ends at its centre.",
                  "Caja de derivación según DIN EN 60617-11; las líneas terminan en su centro.",
                  "Scatola di derivazione secondo DIN EN 60617-11; le linee terminano nel suo centro.",
                  "Boîte de dérivation selon DIN EN 60617-11 ; les lignes aboutissent à son centre."),
               more_kw(kw("Abzweigdose, Verteilerdose, Dose, Klemmdose", "junction box, connection box, box", "caja de derivación, caja de empalme",
                          "scatola di derivazione, cassetta", "boîte de dérivation, boîte de jonction"), DIST_MORE_KW),
               "Abzweigdose (SH-E03): Kreis mit drei kurzen Abgängen (links, rechts, zur Wand).")
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.3", "Height*0.3")], nofill=True, comment="Kreis")
    m.geom(seg("0", "Height*0.5", "Width*0.2", "Height*0.5") + seg("Width*0.8", "Height*0.5", "Width", "Height*0.5")
           + seg("Width*0.5", "0", "Width*0.5", "Height*0.2"), nofill=True, comment="Abgänge")
    return m


def wiring():
    m = Master("wiring", "Wiring",
               kw("Leitung", "Wiring", "Línea", "Linea", "Ligne"),
               kw("Elektrische Leitung zwischen den Symbolen; Unterputz gestrichelt und die Zahl der Adern in den Shape-Daten.",
                  "Electrical wiring between the symbols; concealed (dashed) and the number of conductors in the shape data.",
                  "Línea eléctrica entre los símbolos; empotrada (discontinua) y el número de conductores en los datos de la forma.",
                  "Linea elettrica tra i simboli; sotto traccia (tratteggiata) e il numero di conduttori nei dati della forma.",
                  "Ligne électrique entre les symboles ; encastrée (en tirets) et le nombre de conducteurs dans les données de la forme."),
               more_kw(kw("Leitung, Kabel, Aufputz, Unterputz, Adern, Installationsleitung", "wiring, cable, line, concealed, surface, conductors",
                          "línea, cable, empotrada, conductores", "linea, cavo, sotto traccia, conduttori", "ligne, câble, encastrée, conducteurs"),
                       kw("Elektro, Installation, DIN EN 60617-11", "electrical, installation", "eléctrico, instalación", "elettrico, impianto",
                          "électrique, installation")),
               comment="Leitung (SH-E03): 1D-Linie in Papiermaß; Prop.Concealed: Unterputz gestrichelt (LinePattern 2), sonst\n"
                       "durchgezogen; Prop.Conductors (0 bis 5): schräge Striche in der Mitte (gefüllte schmale Balken, damit\n"
                       "eine gestrichelte Leitung sie ganz zeigt).",
               line_style="Connector", fill_style="Normal", text_style="Normal")
    m.cells(BeginX=("2.5 mm", "0.1 in"), BeginY=("2.5 mm", "0.1 in"), EndX=("42.5 mm", "1.7 in"), EndY=("2.5 mm", "0.1 in"), Height="0 mm",
            QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", QuickStyleFillMatrix="100",
            FillForegnd="LineColor", FillPattern="1", ShdwPattern="0", LinePattern="IF(Prop.Concealed,2,1)")
    m.user([("S", "ThePage!DrawingScale/ThePage!PageScale", None, "Zeichnungs- zu Papiermaß"),
            ("N", "INT(MAX(0,MIN(5,Prop.Conductors)))", None, "Striche (Adern), 0 bis 5"),
            ("D", "1.2 mm*User.S", "0.05 in*User.S", "halbe Höhe und Abstand der Striche"),
            ("T", "0.18 mm*User.S", "0.007 in*User.S", "halbe Dicke eines Strichs")])
    m.props([{"name": "Concealed", "label": kw("Unter Putz", "Concealed", "Empotrada", "Sotto traccia", "Encastrée"),
              "prompt": kw("Ja: die Leitung liegt unter Putz (gestrichelt)", "Yes: the wiring is concealed (dashed)",
                           "Sí: la línea va empotrada (discontinua)", "Sì: la linea è sotto traccia (tratteggiata)",
                           "Oui : la ligne est encastrée (en tirets)"),
              "type": 3, "value": "FALSE"},
             {"name": "Conductors", "label": kw("Adern", "Conductors", "Conductores", "Conduttori", "Conducteurs"),
              "prompt": kw("Anzahl der Adern als Striche (0: keine Striche, bis 5)", "Number of conductors as strokes (0: no strokes, up to 5)",
                           "Número de conductores como trazos (0: ninguno, hasta 5)", "Numero di conduttori come tratti (0: nessuno, fino a 5)",
                           "Nombre de conducteurs en traits (0 : aucun, jusqu'à 5)"),
              "type": 2, "format": q("0"), "value": "3"}])
    m.actions([{"name": "Concealed", "action": "SETF(GETREF(Prop.Concealed),NOT(Prop.Concealed))", "checked": "Prop.Concealed",
                "menu": kw("Unter Putz", "Concealed", "Empotrada", "Sotto traccia", "Encastrée")}])
    m.geom(seg("0", "0", "Width", "0"), nofill=True, comment="die Leitung")
    for k in range(5):
        cx = f"Width*0.5+({k}-(User.N-1)*0.5)*User.D*0.9"
        m.geom(poly([(f"{cx}-User.D*0.5-User.T", "-User.D"), (f"{cx}-User.D*0.5+User.T", "-User.D"),
                     (f"{cx}+User.D*0.5+User.T", "User.D"), (f"{cx}+User.D*0.5-User.T", "User.D")]),
               noline=True, noshow=f"User.N<{k + 1}", comment="Striche der Adern" if k == 0 else None)
    return m


RISER = {"de": ["nach oben", "nach unten", "durchgehend"], "en": ["Up", "Down", "Through"],
         "es": ["Hacia arriba", "Hacia abajo", "Pasante"], "it": ["Verso l'alto", "Verso il basso", "Passante"],
         "fr": ["Vers le haut", "Vers le bas", "Traversante"]}


def wiring_riser():
    m = symbol("wiring_riser", "Wiring up or down",
               kw("Leitung nach oben/unten", "Wiring up or down", "Línea hacia arriba/abajo", "Linea verso l'alto/il basso",
                  "Ligne vers le haut/bas"),
               kw("Leitung, die nach oben, nach unten oder durch das Geschoss führt; die Richtung in den Shape-Daten und im Kontextmenü.",
                  "Wiring going up, down or through the storey; the direction in the shape data and the context menu.",
                  "Línea que sube, baja o atraviesa la planta; la dirección en los datos de la forma y el menú contextual.",
                  "Linea che sale, scende o attraversa il piano; la direzione nei dati della forma e nel menu contestuale.",
                  "Ligne qui monte, descend ou traverse l'étage ; la direction dans les données de la forme et le menu contextuel."),
               more_kw(kw("Leitung nach oben, Leitung nach unten, durchgehend, Steigleitung, Geschoss",
                          "wiring up, wiring down, passing through, riser, storey", "línea ascendente, descendente, pasante, montante",
                          "linea ascendente, discendente, passante, montante", "ligne montante, descendante, traversante, colonne"),
                       kw("Leitung, Elektro, DIN EN 60617-11", "wiring, electrical", "línea, eléctrico", "linea, elettrico", "ligne, électrique")),
               "Leitung nach oben/unten (SH-E03): Punkt (Leitungsende, Verbindungspunkt Mitte) mit schräger Linie;\n"
               "Prop.Direction: nach oben Pfeil vom Punkt weg, nach unten Pfeil zum Punkt hin, durchgehend die Linie durch\n"
               "den Punkt mit beiden Pfeilen in derselben Richtung.")
    m.user([("Dir", "MAX(0,LOOKUP(Prop.Direction,Prop.Direction.Format))", None, "0 nach oben, 1 nach unten, 2 durchgehend")])
    label = kw("Richtung", "Direction", "Dirección", "Direzione", "Direction")
    m.props([{"name": "Direction", "label": label,
              "prompt": kw("Wohin die Leitung führt", "Where the wiring goes", "Hacia dónde va la línea", "Dove va la linea", "Où va la ligne"),
              "type": 1, "format": {l: ";".join(RISER[l]) for l in LANGS}, "value": "INDEX(0,Prop.Direction.Format)"}])
    acts = [{"name": "Direction", "menu": label, "action": "0"}]
    for k in range(3):
        acts.append({"name": f"Direction{k}", "action": f'SETF(GETREF(Prop.Direction),"INDEX({k},Prop.Direction.Format)")',
                     "checked": f"User.Dir={k}", "flyout": True, "menu": {l: RISER[l][k] for l in LANGS}})
    m.actions(acts)
    dot(m, 0.08, "Punkt (gefüllt)")
    d = (math.sqrt(0.5), math.sqrt(0.5))
    m.geom(path([(0.5, 0.5), (0.92, 0.92)]), nofill=True, comment="Linie nach rechts oben")
    m.geom(path([(0.08, 0.08), (0.5, 0.5)]), nofill=True, noshow="User.Dir<>2", comment="durchgehend: Linie von links unten")
    m.geom(arrow_head((0.92, 0.92), d), noline=True, noshow="User.Dir=1", comment="Pfeil vom Punkt weg (nach oben, durchgehend)")
    m.geom(arrow_head((0.6, 0.6), (-d[0], -d[1])), noline=True, noshow="User.Dir<>1", comment="Pfeil zum Punkt hin (nach unten)")
    m.geom(arrow_head((0.4, 0.4), d), noline=True, noshow="User.Dir<>2", comment="durchgehend: Pfeil von unten zum Punkt")
    return m


LEAD_TOP = [("Width*0.5", "Height", "0", "-1"), ("Width*0.5", "Height*0.5")]


def earth():
    m = symbol("earth", "Earth",
               kw("Erdung", "Earth", "Toma de tierra", "Messa a terra", "Terre"),
               kw("Erdung (Erder, Erdungsanschluss) nach DIN EN 60617; die Leitung schließt oben an.",
                  "Earth (earth electrode, earthing connection) after DIN EN 60617; the wiring connects at the top.",
                  "Toma de tierra según DIN EN 60617; la línea se conecta arriba.",
                  "Messa a terra secondo DIN EN 60617; la linea si collega in alto.",
                  "Terre (prise de terre) selon DIN EN 60617 ; la ligne se raccorde en haut."),
               more_kw(kw("Erdung, Erde, Erder, Fundamenterder, PE", "earth, ground, earth electrode, PE", "tierra, puesta a tierra",
                          "terra, dispersore", "terre, mise à la terre"), DIST_MORE_KW),
               "Erdung (SH-E03): Anschlussstrich von oben, drei kürzer werdende Querstriche; Verbindungspunkt oben.",
               points=LEAD_TOP)
    m.geom(seg("Width*0.5", "Height", "Width*0.5", "Height*0.5") + seg("Width*0.1", "Height*0.5", "Width*0.9", "Height*0.5")
           + seg("Width*0.25", "Height*0.32", "Width*0.75", "Height*0.32") + seg("Width*0.4", "Height*0.14", "Width*0.6", "Height*0.14"),
           nofill=True, comment="Anschluss und drei Querstriche")
    return m


def equipotential():
    m = symbol("equipotential", "Equipotential bonding",
               kw("Potentialausgleich", "Equipotential bonding", "Conexión equipotencial", "Collegamento equipotenziale", "Liaison équipotentielle"),
               kw("Potentialausgleich (Anschluss an die Potentialausgleichsschiene) nach DIN EN 60617; die Leitung schließt oben an.",
                  "Equipotential bonding (connection to the bonding bar) after DIN EN 60617; the wiring connects at the top.",
                  "Conexión equipotencial (a la barra equipotencial) según DIN EN 60617; la línea se conecta arriba.",
                  "Collegamento equipotenziale (alla barra equipotenziale) secondo DIN EN 60617; la linea si collega in alto.",
                  "Liaison équipotentielle (à la barrette d'équipotentialité) selon DIN EN 60617 ; la ligne se raccorde en haut."),
               more_kw(kw("Potentialausgleich, PAS, Potentialausgleichsschiene, Schutzpotentialausgleich",
                          "equipotential bonding, bonding bar, equipotentiality", "equipotencial, barra equipotencial",
                          "equipotenziale, nodo equipotenziale", "équipotentielle, barrette"), DIST_MORE_KW),
               "Potentialausgleich (SH-E03): Anschlussstrich von oben auf einen Querstrich, darunter ein zur Spitze\n"
               "zulaufendes Dreieck (offen); Verbindungspunkt oben.", points=LEAD_TOP)
    m.geom(seg("Width*0.5", "Height", "Width*0.5", "Height*0.55"), nofill=True, comment="Anschluss")
    m.geom(fpoly([(0.1, 0.55), (0.9, 0.55), (0.5, 0.1)]), nofill=True, comment="Dreieck unter dem Querstrich")
    return m


SIGNAL_KW = kw("Klingelanlage, Elektro, Installation", "door bell system, electrical, installation", "timbre, instalación",
               "campanello, impianto", "sonnette, installation")


def bell_rows(m):
    m.geom([moveto("Width*0.15", "Height*0.35"), earcto("Width*0.85", "Height*0.35", "Width*0.5", "Height*0.7")]
           + seg("Width*0.15", "Height*0.35", "Width*0.85", "Height*0.35"), nofill=True, comment="Glocke (Halbkreis auf dem Querstrich)")
    m.geom(seg("Width*0.35", "Height*0.35", "Width*0.35", "0") + seg("Width*0.65", "Height*0.35", "Width*0.65", "0"), nofill=True,
           comment="zwei Anschlüsse")


def bell():
    m = symbol("bell", "Bell",
               kw("Klingel", "Bell", "Timbre", "Campanello", "Sonnerie"),
               kw("Klingel (Wecker) nach DIN EN 60617: Glocke mit zwei Anschlüssen; die Anschlüsse zur Wand.",
                  "Bell after DIN EN 60617: a bell with two leads; the leads towards the wall.",
                  "Timbre según DIN EN 60617: campana con dos conexiones; las conexiones hacia la pared.",
                  "Campanello secondo DIN EN 60617: campana con due collegamenti; i collegamenti verso la parete.",
                  "Sonnerie selon DIN EN 60617 : cloche à deux raccordements ; les raccordements vers le mur."),
               more_kw(kw("Klingel, Wecker, Türklingel, Glocke", "bell, door bell, ringer", "timbre, campana", "campanello, suoneria",
                          "sonnerie, sonnette"), SIGNAL_KW),
               "Klingel (SH-E03): Halbkreis auf seinem Querstrich, zwei Anschlussstriche zur Wand.")
    bell_rows(m)
    return m


def gong():
    m = symbol("gong", "Gong",
               kw("Gong", "Gong", "Gong", "Gong", "Carillon"),
               kw("Gong (Türgong) nach DIN EN 60617: Glocke mit innerem Bogen; die Anschlüsse zur Wand.",
                  "Gong (door chime) after DIN EN 60617: a bell with an inner arc; the leads towards the wall.",
                  "Gong (carillón de puerta) según DIN EN 60617: campana con un arco interior; las conexiones hacia la pared.",
                  "Gong (campanello a gong) secondo DIN EN 60617: campana con un arco interno; i collegamenti verso la parete.",
                  "Carillon (gong de porte) selon DIN EN 60617 : cloche avec un arc intérieur ; les raccordements vers le mur."),
               more_kw(kw("Gong, Türgong, Klangschale, Glocke", "gong, chime, door chime", "gong, carillón", "gong, carillon",
                          "carillon, gong"), SIGNAL_KW),
               "Gong (SH-E03): die Klingel mit einem zweiten, inneren Bogen.")
    bell_rows(m)
    m.geom([moveto("Width*0.3", "Height*0.35"), earcto("Width*0.7", "Height*0.35", "Width*0.5", "Height*0.55")], nofill=True,
           comment="innerer Bogen")
    return m


def door_opener():
    m = symbol("door_opener", "Electric door opener",
               kw("Türöffner", "Electric door opener", "Abrepuertas eléctrico", "Apriporta elettrico", "Gâche électrique"),
               kw("Elektrischer Türöffner (im Türrahmen) nach DIN EN 60617-11.",
                  "Electric door opener (in the door frame) after DIN EN 60617-11.",
                  "Abrepuertas eléctrico (en el marco) según DIN EN 60617-11.",
                  "Apriporta elettrico (nel telaio) secondo DIN EN 60617-11.",
                  "Gâche électrique (dans le dormant) selon DIN EN 60617-11."),
               more_kw(kw("Türöffner, Türsummer, elektrischer Türöffner, Gegensprechanlage", "door opener, door strike, buzzer",
                          "abrepuertas, cerradero eléctrico", "apriporta, serratura elettrica", "gâche, ouvre-porte"), SIGNAL_KW),
               "Türöffner (SH-E03): Kasten (Schließblech) auf einem Anschlussstrich zur Wand, darin ein Riegel mit gefülltem\n"
               "Keil (die Falle).", w=8, h=6)
    m.geom(seg("Width*0.5", "0", "Width*0.5", "Height*0.15"), nofill=True, comment="Anschluss zur Wand")
    m.geom(rect("Width*0.05", "Height*0.15", "Width*0.95", "Height*0.95"), nofill=True, comment="Kasten")
    m.geom(seg("Width*0.2", "Height*0.55", "Width*0.5", "Height*0.55"), nofill=True, comment="Riegel")
    m.geom(fpoly([(0.5, 0.35), (0.8, 0.55), (0.5, 0.75)]), noline=True, comment="Falle (gefüllt)")
    return m


def smoke_detector():
    m = symbol("smoke_detector", "Smoke detector",
               kw("Rauchmelder", "Smoke detector", "Detector de humo", "Rilevatore di fumo", "Détecteur de fumée"),
               kw("Rauchmelder (Rauchwarnmelder) an der Decke.", "Smoke detector (smoke alarm) on the ceiling.",
                  "Detector de humo (alarma de humo) en el techo.", "Rilevatore di fumo (allarme fumo) a soffitto.",
                  "Détecteur de fumée (avertisseur) au plafond."),
               more_kw(kw("Rauchmelder, Rauchwarnmelder, Brandmelder, Brandschutz", "smoke detector, smoke alarm, fire detector, fire safety",
                          "detector de humo, alarma, incendio", "rilevatore di fumo, allarme, incendio", "détecteur de fumée, DAAF, incendie"),
                       kw("Melder, Elektro, Installation", "detector, electrical, installation", "detector, instalación", "rilevatore, impianto",
                          "détecteur, installation")),
               "Rauchmelder (SH-E03): Kreis mit drei aufsteigenden Zickzacklinien (Rauch).")
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.45", "Height*0.45")], nofill=True, comment="Kreis")
    rows = []
    for x in (0.33, 0.5, 0.67):
        rows += path([(x, 0.25), (x + 0.05, 0.375), (x - 0.05, 0.5), (x + 0.05, 0.625), (x, 0.75)])
    m.geom(rows, nofill=True, comment="Rauch")
    return m


def call_point():
    m = symbol("manual_call_point", "Manual call point",
               kw("Brandmeldetaster", "Manual call point", "Pulsador de alarma", "Pulsante di allarme", "Déclencheur manuel"),
               kw("Handfeuermelder (Druckknopfmelder): Quadrat mit Druckknopf, nach DIN EN 60617-11 und DIN 14034-6.",
                  "Manual call point: square with push button, after DIN EN 60617-11 and DIN 14034-6.",
                  "Pulsador de alarma de incendio: cuadrado con pulsador, según DIN EN 60617-11 y DIN 14034-6.",
                  "Pulsante manuale d'allarme incendio: quadrato con pulsante, secondo DIN EN 60617-11 e DIN 14034-6.",
                  "Déclencheur manuel d'alarme incendie : carré avec bouton, selon DIN EN 60617-11 et DIN 14034-6."),
               more_kw(kw("Brandmelder, Handfeuermelder, Druckknopfmelder, Feueralarm, Brandschutz", "manual call point, fire alarm, break glass",
                          "pulsador, alarma de incendio", "pulsante, allarme incendio", "déclencheur manuel, alarme incendie"), INSTALL_KW),
               "Brandmeldetaster (SH-175, Visio: Feueralarm): Quadrat mit vollem Kreis (Druckknopf) -- Deutung.")
    m.geom(rect("0", "0", "Width", "Height"), nofill=True, comment="Quadrat")
    dot(m, r=0.2, comment="Druckknopf")
    return m


# (JD44) the 27 symbols of Visio's "Elektrik und Telekommunikation" (SH-175, FEATURES.md) on the masters that
# draw them: the comment names the Visio shape, the German keywords take Visio's name.  The new masters
# (recessed_light ... outlet_audio) say it in their own comment.
SH175 = {
    "lamp": ("Deckenleuchte, Anbauleuchte", "Deckenleuchte, Anbauleuchte, Aufbauleuchte", "ceiling light, surface-mounted luminaire",
             "DIN EN 60617-11 zeichnet Decken- und Aufbauleuchte gleich"),
    "wall_light": ("Wandleuchte, Außenleuchte", "Außenleuchte", "outdoor light",
                   "die Außenleuchte ist eine Wandleuchte an der Außenwand, die Schutzart (IP44) steht als Text daneben"),
    "spotlight": ("Spotleuchten", "Spotleuchten", "spot lights", None),
    "fluorescent": ("Leuchtstofflampe", "Leuchtstoffleuchte", "fluorescent fixture", None),
    "emergency_light": ("Notbeleuchtung", "Notbeleuchtung", "emergency light", None),
    "switch": ("Schalter", "Schalter", "switch", None),
    "dimmer": ("Dimmer", "Dimmschalter", "dimmer switch", None),
    "socket": ("Steckdose", "Steckdose", "outlet", None),
    "outlet_phone": ("Telefonanschluss", "Telefonanschluss", "phone jack", None),
    "outlet_tv": ("TV-Anschluss", "TV-Anschluss", "TV jack", None),
    "door_opener": ("Türöffner", "Türöffner", "door opener", None),
    "smoke_detector": ("Melder", "Melder", "detector", None),
    "main_distribution": ("Hauptsteuerung", "Hauptsteuerung", "main control panel", "Visios „Hauptsteuerung“ ist der Hauptverteiler"),
    "earth": ("Masse", "Masse", "ground", "Visios „Masse“ ist die Erdung (eine Fehlübersetzung von „Ground“)"),
    "wiring": ("Kabelverbindung", "Kabelverbindung", "cable connection", None),
}


def sh175(m):
    if m.file not in SH175:
        return m
    visio, de, en, why = SH175[m.file]
    m.comment = m.comment.rstrip("\n") + f"\nVisio (SH-175, Elektrik und Telekommunikation): {visio}" + (f"; {why}." if why else ".")
    m.keywords = dict(m.keywords)
    m.keywords["de"] += ", " + de
    m.keywords["en"] += ", " + en
    return m


HEAD = {
    "stencil": "Electrical House Installation",
    "file": "electrical_install",
    "name": {"de": "Elektro-Hausinstallation", "en": "Electrical House Installation", "es": "Instalación eléctrica doméstica",
             "it": "Impianto elettrico domestico", "fr": "Installation électrique domestique"},
    "category": "maps",
    "quick": 4,
    "comment": "Elektro-Hausinstallation (SH-E03, JD31, eigene Kategorie): Installationssymbole nach DIN EN 60617-11, dazu\n"
               "(JD44) die Symbole aus Visios „Elektrik und Telekommunikation“ (SH-175), die fehlten.\n"
               "Erzeugt von make_install.py.  Reihenfolge: die vier Schnell-Shapes, dann Steckdosen und Anschlussdosen,\n"
               "Schalter und Regler, Leuchten und Ventilator, Verteilung und Schutz, Leitungen, Erdung, Signal und Melder.",
}

if __name__ == "__main__":
    write_stencil("electrical_install", GEN, HEAD, [sh175(m) for m in [
        socket(1), socket(2), switch("off"), switch("two"),
        socket_plain(), socket_triple(), socket_switched(), socket_three_phase(), outlet_tv(), outlet_phone(), outlet_data(), outlet_audio(),
        switch_series(), switch_intermediate(), maintenance_switch(), pull_switch(), push_button(), dimmer(), time_switch(), motion_detector(),
        thermostat(),
        lamp(), wall_light(), recessed_light(), fluorescent(), light_strip(), office_light(), emergency_light(), exit_sign(), spotlight(),
        ceiling_fan(),
        distribution(), main_distribution(), meter(), service_box(), circuit_breaker(), rcd(), junction_box(),
        wiring(), wiring_riser(), earth(), equipotential(),
        bell(), gong(), door_opener(), smoke_detector(), call_point()]])

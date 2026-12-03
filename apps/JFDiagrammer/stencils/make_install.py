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

from plans_common import Master, write_stencil, LANGS, q, n, moveto, lineto, earcto, ellipse, rect, poly, seg

GEN = "make_install.py"


def kw(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


def symbol(file, name_u, names, prompts, keywords, comment, w=6, h=6, text=None, boxed=False):
    m = Master(file, name_u, names, prompts, keywords, comment=comment, text=text,
               line_style="Connector", fill_style="Normal", text_style="Normal")
    m.cells(Width=(f"{n(w)} mm", f"{n(w / 25)} in"), Height=(f"{n(h)} mm", f"{n(h / 25)} in"),
            QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", QuickStyleFillMatrix="100",
            QuickStyleFontMatrix="1" if not boxed else "100")
    if not boxed:
        m.cells(FillForegnd="LineColor")
    m.connections([("Width*0.5", "0", "0", "1"), ("Width*0.5", "Height*0.5")])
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


HEAD = {
    "stencil": "Electrical House Installation",
    "file": "electrical_install",
    "name": {"de": "Elektro-Hausinstallation", "en": "Electrical House Installation", "es": "Instalación eléctrica doméstica",
             "it": "Impianto elettrico domestico", "fr": "Installation électrique domestique"},
    "category": "maps",
    "quick": 4,
    "comment": "Elektro-Hausinstallation (SH-E03, JD31, eigene Kategorie): Installationssymbole nach DIN EN 60617-11.\n"
               "Erzeugt von make_install.py.",
}

if __name__ == "__main__":
    write_stencil("electrical_install", GEN, HEAD, [socket(1), socket(2), switch("off"), switch("two"), lamp(), distribution(), meter()])

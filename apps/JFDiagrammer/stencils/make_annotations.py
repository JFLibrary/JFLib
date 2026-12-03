#!/usr/bin/env python3
# make_annotations.py -- (JD31) writes the stencil stencils/annotations (SH-267 Anmerkungen; DIN 1356-1 /
# ISO 7519 for the section, level and north marks, generic for texts and callouts).  Deterministic; run it
# after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_annotations.py
#
# Marks and texts are sizes on paper: the masters have no scale, so on a plan of 1:50 they keep their
# size on paper (Visio's range of eight, instance::place).  What measures the drawing (the scale bar,
# the scale's text) reads the page's scale (ThePage!DrawingScale / ThePage!PageScale).  Callouts point
# with Controls.Association like the callouts of JD10 (msvStructureType "Callout").
#
# Families (the order of FEATURES.md SH-267, the four commonest first as quick shapes):
# - Callouts with an underline (Text Only, line style Connector for the leader): straight, curved, at a
#   right angle, ending in a circle.  Callouts with a body (ellipse, rectangle, the reference balloons):
#   a group, the body and the text from Normal, the part "Leader" draws the leader and its arrow or dot
#   in the line colour (one fill per shape: the body's from the design, the arrow's the line's).
# - Texts in a fixed size (Text Only, dark also in Kontrast), a text column of ruled lines whose rows are
#   parts with a text each (their number from Prop.Rows), two 1-D lines (info line with text, break line).
# - Plan marks after DIN 1356-1 / ISO 7519: sections, levels (open triangle = finished, filled = structure,
#   apex down = top edge, apex up = bottom edge), north arrows, revision cloud, references.
# Lengths that keep their size on paper are constants (instance::place scales them beyond the range of
# eight); the revision cloud counts its arcs over the page's scale (User.S), so they stay about 6 mm.

import math

from plans_common import Master, write_stencil, LANGS, q, n, moveto, lineto, earcto, arcto, ellipse, rect, poly, seg

GEN = "make_annotations.py"
S = "ThePage!DrawingScale/ThePage!PageScale"


def kw(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


TIP_ASSOC = kw("Zeiger auf das Ziel ziehen", "Drag the pointer onto the target", "Arrastre el puntero hasta el destino",
               "Trascina il puntatore sulla destinazione", "Faites glisser le pointeur sur la cible")


def callout_straight():
    m = Master("callout_straight", "Callout straight line",
               kw("Beschriftung gerade Linie", "Callout straight line", "Llamada línea recta", "Richiamo linea retta", "Annotation ligne droite"),
               kw("Hinweistext mit gerader Zeigerlinie und Pfeil. Ziehen Sie den gelben Punkt auf das Ziel.",
                  "Note with a straight leader and arrow. Drag the yellow handle onto the target.",
                  "Nota con línea guía recta y flecha. Arrastre el punto amarillo hasta el destino.",
                  "Nota con linea guida diritta e freccia. Trascina il punto giallo sulla destinazione.",
                  "Note avec ligne de repère droite et flèche. Faites glisser la poignée jaune sur la cible."),
               kw("Beschriftung, Hinweis, Bezugslinie, Zeiger, Anmerkung, Plan", "callout, note, leader, pointer, annotation, plan",
                  "llamada, nota, línea guía, anotación, plano", "richiamo, nota, linea guida, annotazione, pianta",
                  "annotation, note, ligne de repère, pointeur, plan"),
               comment="Beschriftung gerade Linie (SH-267): Text ohne Rahmen, Bezugslinie vom näheren unteren Ende zur Spitze\n"
                       "(Controls.Association) mit gefüllter Pfeilspitze; liegt die Spitze im Text, keine Linie.",
               text=kw("Hinweis", "Note", "Nota", "Nota", "Note"), style="Text Only")
    m.cells(Width=("40 mm", "1.5 in"), Height=("8 mm", "0.3 in"), VerticalAlign="2", LeftMargin="0 pt", RightMargin="0 pt",
            TopMargin="0 pt", BottomMargin=("1 mm", "0.04 in"), FillForegnd="LineColor", FillPattern="1",
            QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100")
    m.cell("LinePattern", "1")
    m.user([("msvStructureType", q("Callout")), ("msvShapeCategories", q("Callout")), ("msvSDCalloutNoHighlight", "FALSE"),
            ("Ax", "Controls.Association"), ("Ay", "Controls.Association.Y"),
            ("Out", "OR(User.Ax<0,User.Ax>Width,User.Ay<0,User.Ay>Height)"),
            ("E", "IF(User.Ax<Width*0.5,0,Width)", None, "das Ende des Unterstrichs, das der Spitze näher ist"),
            ("L", "SQRT((User.Ax-User.E)^2+User.Ay^2)"),
            ("Ux", "IF(User.L>0,(User.Ax-User.E)/User.L,1)"), ("Uy", "IF(User.L>0,User.Ay/User.L,0)"),
            ("A", "2.5 mm", "0.1 in"), ("Aw", "0.7 mm", "0.028 in")])
    m.paras([{"HorzAlign": "IF(User.Ax<Width*0.5,0,2)"}])
    m.geom([moveto("0", "0"), lineto("Width", "0")], nofill=True, comment="Unterstrich")
    m.geom([moveto("User.E", "0"), lineto("User.Ax", "User.Ay")], nofill=True, noshow="NOT(User.Out)", comment="Bezugslinie")
    m.geom(poly([("User.Ax", "User.Ay"), ("User.Ax-User.Ux*User.A-User.Uy*User.Aw", "User.Ay-User.Uy*User.A+User.Ux*User.Aw"),
                 ("User.Ax-User.Ux*User.A+User.Uy*User.Aw", "User.Ay-User.Uy*User.A-User.Ux*User.Aw")]),
           noline=True, noshow="NOT(User.Out)", comment="Pfeilspitze in Linienfarbe")
    m.controls([{"name": "Association", "x": ("-15 mm", "-0.6 in"), "y": ("-12 mm", "-0.5 in"), "xdyn": "User.E", "ydyn": "0",
                 "xcon": 2, "ycon": 2, "tip": TIP_ASSOC}])
    return m


def north_arrow():
    m = Master("north_arrow_1", "North arrow 1",
               kw("Nordpfeil 1", "North arrow 1", "Flecha norte 1", "Freccia nord 1", "Flèche nord 1"),
               kw("Nordpfeil: Kreis mit Pfeil und N. Drehen Sie das Shape nach Norden.",
                  "North arrow: circle with arrow and N. Rotate the shape to point north.",
                  "Flecha norte: círculo con flecha y N. Gire la forma hacia el norte.",
                  "Freccia nord: cerchio con freccia e N. Ruota la forma verso nord.",
                  "Flèche nord : cercle avec flèche et N. Faites pivoter la forme vers le nord."),
               kw("Nordpfeil, Norden, Himmelsrichtung, Lageplan, Grundriss", "north arrow, north, orientation, site plan, floor plan",
                  "flecha norte, norte, orientación, plano", "freccia nord, nord, orientamento, pianta", "flèche nord, nord, orientation, plan"),
               comment="Nordpfeil 1 (SH-267, DIN 1356-1): Kreis, Pfeil von unten bis über den Kreis (rechte Hälfte gefüllt,\n"
                       "linke offen), N darüber.",
               text=kw("N", "N", "N", "N", "N"), line_style="Connector", fill_style="Normal", text_style="Normal")
    m.cells(Width=("16 mm", "0.6 in"), Height=("22 mm", "0.85 in"), TxtPinX="Width*0.5", TxtPinY="Height*0.9", TxtWidth="Width",
            TxtHeight="Height*0.2", TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", FillForegnd="LineColor",
            QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", QuickStyleFillMatrix="100", QuickStyleFontMatrix="1")
    m.chars([{"Style": "1"}])
    m.geom([ellipse("Width*0.5", "Width*0.5", "Width*0.5", "Width*0.5")], nofill=True, comment="Kreis")
    m.geom(poly([("Width*0.5", "Height*0.78"), ("Width*0.72", "0"), ("Width*0.5", "Width*0.18")]), comment="rechte Hälfte, gefüllt")
    m.geom(poly([("Width*0.5", "Height*0.78"), ("Width*0.28", "0"), ("Width*0.5", "Width*0.18")]), nofill=True, comment="linke Hälfte, offen")
    return m


def section_1():
    m = Master("section_1", "Section 1",
               kw("Schnitt 1", "Section 1", "Sección 1", "Sezione 1", "Coupe 1"),
               kw("Schnittkennzeichen nach DIN 1356: Strich der Schnittlinie, Pfeil in Blickrichtung, Buchstabe.",
                  "Section mark after DIN 1356: stroke of the section line, arrow in the viewing direction, letter.",
                  "Marca de sección según DIN 1356: trazo de la línea de corte, flecha en la dirección de vista, letra.",
                  "Segno di sezione secondo DIN 1356: tratto della linea di sezione, freccia nella direzione di vista, lettera.",
                  "Repère de coupe selon DIN 1356 : trait de la ligne de coupe, flèche dans la direction de vue, lettre."),
               kw("Schnitt, Schnittlinie, Schnittkennzeichen, Ansicht, Grundriss", "section, section line, section mark, view, plan",
                  "sección, línea de corte, vista, plano", "sezione, linea di sezione, vista, pianta", "coupe, ligne de coupe, vue, plan"),
               comment="Schnitt 1 (SH-267, DIN 1356-1, ISO 7519): ein Ende der Schnittlinie: dicker Strich, gefüllter Pfeil\n"
                       "senkrecht dazu in Blickrichtung, der Kennbuchstabe neben dem Pfeil.  Zwei davon bezeichnen einen Schnitt.",
               text=kw("A", "A", "A", "A", "A"), line_style="Connector", fill_style="Normal", text_style="Normal")
    m.cells(Width=("14 mm", "0.55 in"), Height=("14 mm", "0.55 in"), TxtPinX="Width*0.8", TxtPinY="Height*0.75", TxtWidth="Width*0.4",
            TxtHeight="Height*0.4", TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", FillForegnd="LineColor",
            QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", QuickStyleFillMatrix="100", QuickStyleFontMatrix="1")
    m.chars([{"Style": "1", "Size": "12 pt"}])
    m.geom(rect("0", "0", "Width", "Height*0.12"), noline=True, comment="Strich der Schnittlinie (gefüllt)")
    m.geom(seg("Width*0.3", "Height*0.12", "Width*0.3", "Height*0.6"), nofill=True, comment="Schaft")
    m.geom(poly([("Width*0.3", "Height"), ("Width*0.12", "Height*0.6"), ("Width*0.48", "Height*0.6")]), noline=True, comment="Pfeil")
    return m


def level():
    m = Master("level", "Level",
               kw("Höhenkote", "Level", "Cota de nivel", "Quota altimetrica", "Cote de niveau"),
               kw("Höhenangabe nach DIN 1356: Dreieck mit der Spitze auf der Bezugslinie, die Höhe aus den Shape-Daten.",
                  "Level after DIN 1356: triangle pointing at the reference line, the height from the shape data.",
                  "Cota de nivel según DIN 1356: triángulo apuntando a la línea de referencia, la altura de los datos de la forma.",
                  "Quota altimetrica secondo DIN 1356: triangolo che punta alla linea di riferimento, l'altezza dai dati della forma.",
                  "Cote de niveau selon DIN 1356 : triangle pointant sur la ligne de référence, la hauteur depuis les données de la forme."),
               kw("Höhe, Kote, Höhenkote, Niveau, OKFF, Bezugshöhe", "level, height, elevation, datum, finished floor",
                  "cota, nivel, altura, elevación", "quota, livello, altezza", "cote, niveau, altitude, hauteur"),
               comment="Höhenkote (SH-267): offenes Dreieck (Fertigmaß), Spitze unten auf der Bezugslinie, Feld 0 = Prop.Level in m\n"
                       "mit Vorzeichen (+0,00 / -0,00 / ±0,00).",
               text={l: "{fld 0}" for l in LANGS}, line_style="Connector", fill_style="Normal", text_style="Normal")
    m.cells(Width=("24 mm", "0.95 in"), Height=("9 mm", "0.36 in"), TxtPinX="Width*0.62", TxtPinY="Height*0.55",
            TxtWidth="Width*0.76", TxtHeight="Height*0.5", TxtLocPinX="TxtWidth*0.5", TxtLocPinY="0 mm",
            VerticalAlign="2", QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", QuickStyleFillMatrix="100", QuickStyleFontMatrix="1")
    m.paras([{"HorzAlign": "0"}])
    m.props([{"name": "Level", "label": kw("Höhe", "Height", "Altura", "Altezza", "Hauteur"),
              "prompt": kw("Höhe über der Bezugshöhe in m", "Height above the datum in m", "Altura sobre la referencia en m",
                           "Altezza sopra il riferimento in m", "Hauteur au-dessus de la référence en m"),
              "type": 2, "format": q("0.00"), "value": "0"}])
    m.fields([{"value": "Prop.Level", "type": 2, "format": q('"+"0.00;"-"0.00;"±"0.00')}])
    m.geom(seg("0", "0", "Width", "0"), nofill=True, comment="Bezugslinie")
    m.geom(poly([("Width*0.12", "0"), ("0", "Height*0.5"), ("Width*0.24", "Height*0.5")]), nofill=True, comment="Dreieck")
    return m


def scale_bar():
    m = Master("scale_bar", "Scale bar",
               kw("Maßstabsleiste", "Scale bar", "Escala gráfica", "Scala grafica", "Échelle graphique"),
               kw("Maßstabsleiste: abwechselnd gefüllte Abschnitte in Metern; Anzahl und Länge in den Shape-Daten.",
                  "Scale bar: alternately filled sections in metres; number and length in the shape data.",
                  "Escala gráfica: tramos alternos rellenos en metros; número y longitud en los datos de la forma.",
                  "Scala grafica: tratti alternati pieni in metri; numero e lunghezza nei dati della forma.",
                  "Échelle graphique : segments alternés pleins en mètres ; nombre et longueur dans les données de la forme."),
               kw("Maßstab, Maßstabsleiste, Skala, Meter, Plan", "scale, scale bar, metres, plan", "escala, escala gráfica, metros, plano",
                  "scala, scala grafica, metri, pianta", "échelle, échelle graphique, mètres, plan"),
               comment="Maßstabsleiste (SH-267): Width = Abschnitte x Abschnittslänge in Zeichnungseinheiten (Prop.Count,\n"
                       "Prop.Step), also auf jeder Seite maßstäblich; Höhe auf dem Papier.  Eine Gruppe: unter jedem Teilstrich\n"
                       "ein Teil Tick0 bis Tick10 mit seinem Abstand vom Anfang in m (Feld; der letzte sichtbare mit der Einheit),\n"
                       "die Teile über der Zahl ohne Text deckungsgleich unter dem letzten.  Ein Text der Gruppe steht über der Leiste.",
               line_style="Connector", fill_style="Normal", text_style="Normal", scale="1:50")
    m.cells(Width="GUARD(User.N*Prop.Step)", Height=("GUARD(3 mm*User.S)", "GUARD(0.12 in*User.S)"), FillForegnd="LineColor",
            TxtPinX="Width*0.5", TxtPinY="Height", TxtWidth="Width", TxtHeight=("5 mm*User.S", "0.2 in*User.S"),
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="0 mm", VerticalAlign="2", SelectMode="0", DisplayMode="1",
            QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", QuickStyleFillMatrix="100", QuickStyleFontMatrix="1")
    m.size = ("5000 mm x 150 mm", "300 in x 6 in")
    m.user([("S", S, None, "Zeichnungs- zu Papiermaß"), ("N", "INT(MAX(1,MIN(10,Prop.Count)))")])
    m.props([{"name": "Count", "label": kw("Abschnitte", "Sections", "Tramos", "Tratti", "Segments"),
              "prompt": kw("Anzahl der Abschnitte (1 bis 10)", "Number of sections (1 to 10)", "Número de tramos (1 a 10)",
                           "Numero di tratti (da 1 a 10)", "Nombre de segments (1 à 10)"),
              "type": 2, "format": q("0"), "value": "5"},
             {"name": "Step", "label": kw("Abschnittslänge", "Section length", "Longitud de tramo", "Lunghezza tratto", "Longueur de segment"),
              "prompt": kw("Länge eines Abschnitts in der Wirklichkeit", "Real length of one section", "Longitud real de un tramo",
                           "Lunghezza reale di un tratto", "Longueur réelle d'un segment"),
              "type": 2, "format": q("0.## u"), "value": "1000 mm", "value_us": "60 in"}])
    m.geom(rect("0", "0", "Width", "Height"), nofill=True, comment="Rahmen")
    for i in range(0, 10, 2):
        m.geom(rect(f"Width*{i}/User.N", "0", f"Width*{i + 1}/User.N", "Height"), noline=True, noshow=f"User.N<{i + 1}",
               comment="gefüllte Abschnitte 1, 3, 5 ..." if i == 0 else None)
    # the labels under the ticks, Tick10 first: the parts beyond the number lie under the last visible one
    for i in range(10, -1, -1):
        t = "".join(f"text.{l}: {{fld 0}}\n" for l in LANGS)
        t += "\n[Shape]\n"
        t += "Width = GUARD(10 mm*Sheet.1!User.S)\nWidth.us = GUARD(0.4 in*Sheet.1!User.S)\n"
        t += "Height = GUARD(4 mm*Sheet.1!User.S)\nHeight.us = GUARD(0.16 in*Sheet.1!User.S)\n"
        t += f"PinX = GUARD(Sheet.1!Width*MIN({i},Sheet.1!User.N)/Sheet.1!User.N)\n"
        t += "PinY = GUARD(-2.5 mm*Sheet.1!User.S)\nPinY.us = GUARD(-0.1 in*Sheet.1!User.S)\n"
        t += "LocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\n"
        t += f"HideText = Sheet.1!User.N<{i}\n" if i > 0 else ""
        t += "VerticalAlign = 1\nLeftMargin = 0 pt\nRightMargin = 0 pt\nTopMargin = 0 pt\nBottomMargin = 0 pt\n"
        t += "FillPattern = 0\nLinePattern = 0\nQuickStyleFontMatrix = 1\nQuickStyleVariation = 2\n"
        t += "\n[Paragraph]\nRow  HorzAlign = 1\n"
        t += f"\n[Field]\nRow  Value = {i}*Sheet.1!Prop.Step; Unit = m; Format = IF(Sheet.1!User.N={i},\"0.## u\",\"0.##\"); Type = 2\n"
        t += "     Unit.us = ft\n"
        m.part(f"Tick{i}", t)
    return m


def reference_circle():
    m = Master("reference_circle", "Reference circle",
               kw("Referenz Kreis", "Reference circle", "Referencia círculo", "Riferimento cerchio", "Repère cercle"),
               kw("Positionsnummer im Kreis.", "Item number in a circle.", "Número de posición en un círculo.",
                  "Numero di posizione in un cerchio.", "Numéro de repère dans un cercle."),
               kw("Referenz, Positionsnummer, Kreis, Kennzeichen", "reference, item number, circle, tag", "referencia, número, círculo",
                  "riferimento, numero, cerchio", "repère, numéro, cercle"),
               comment="Referenz Kreis (SH-267): Kreis mit Text.",
               text=kw("1", "1", "1", "1", "1"))
    m.cells(Width=("8 mm", "0.3 in"), Height=("8 mm", "0.3 in"))
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")])
    return m


def drawing_scale():
    m = Master("drawing_scale", "Drawing scale",
               kw("Zeichnungsmaßstab", "Drawing scale", "Escala del dibujo", "Scala del disegno", "Échelle du dessin"),
               kw("Text mit dem Maßstab der Seite; folgt jeder Änderung in der Seiteneinrichtung.",
                  "Text with the page's scale; follows every change in the page setup.",
                  "Texto con la escala de la página; sigue cada cambio de la configuración de página.",
                  "Testo con la scala della pagina; segue ogni modifica dell'impostazione pagina.",
                  "Texte avec l'échelle de la page ; suit chaque changement de la mise en page."),
               kw("Maßstab, Zeichnungsmaßstab, Plan, Beschriftung", "scale, drawing scale, plan, label", "escala, plano, rótulo",
                  "scala, pianta, etichetta", "échelle, plan, étiquette"),
               comment="Zeichnungsmaßstab (SH-267): „Maßstab 1:{fld 0}“, Feld 0 = DrawingScale / PageScale der Seite.",
               text=kw("Maßstab 1:{fld 0}", "Scale 1:{fld 0}", "Escala 1:{fld 0}", "Scala 1:{fld 0}", "Échelle 1:{fld 0}"),
               style="Text Only")
    m.cells(Width=("40 mm", "1.5 in"), Height=("6 mm", "0.25 in"), VerticalAlign="1", LeftMargin="0 pt", RightMargin="0 pt",
            TopMargin="0 pt", BottomMargin="0 pt")
    m.paras([{"HorzAlign": "0"}])
    m.fields([{"value": S, "type": 2, "format": q("0.##")}])
    return m


# =============================================================================== the rest of SH-267

STRUCT = [("msvStructureType", q("Callout")), ("msvShapeCategories", q("Callout")), ("msvSDCalloutNoHighlight", "FALSE")]
OUT_BOX = "OR(User.Ax<0,User.Ax>Width,User.Ay<0,User.Ay>Height)"
NOTE = kw("Hinweis", "Note", "Nota", "Nota", "Note")
LINES = {"QuickStyleType": "3", "QuickStyleLineMatrix": "2", "QuickStyleLineColor": "100"}
# text outside a surface: dark also in Kontrast
DARK = {"QuickStyleFontMatrix": "1", "QuickStyleVariation": "2"}
ONE = {l: "1" for l in LANGS}


def size(m, w, h, w_us=None, h_us=None):
    """Width and Height in mm on paper, the US fassung in inches (default mm / 25)"""
    m.cells(Width=(f"{n(w)} mm", f"{n(w / 25 if w_us is None else w_us)} in"),
            Height=(f"{n(h)} mm", f"{n(h / 25 if h_us is None else h_us)} in"))
    return m


def assoc(xdyn, ydyn):
    return {"name": "Association", "x": ("-15 mm", "-0.6 in"), "y": ("-12 mm", "-0.5 in"), "xdyn": xdyn, "ydyn": ydyn,
            "xcon": 2, "ycon": 2, "tip": TIP_ASSOC}


def arrow_rows(x, y, ux, uy, a="User.A", aw="User.Aw"):
    """a filled arrowhead with its tip at (x, y), pointing along the unit vector (ux, uy)"""
    return poly([(x, y), (f"{x}-{ux}*{a}-{uy}*{aw}", f"{y}-{uy}*{a}+{ux}*{aw}"),
                 (f"{x}-{ux}*{a}+{uy}*{aw}", f"{y}-{uy}*{a}-{ux}*{aw}")])


ARROW = [("A", "2.5 mm", "0.1 in", "Länge und halbe Breite der Pfeilspitze"), ("Aw", "0.7 mm", "0.028 in")]


# ------------------------------------------------------------------------------- callouts with an underline

def underlined(file, name_u, names, prompts, keywords, comment, users):
    """a callout like callout_straight: the text over an underline, the leader from its end nearer to the
    tip (User.E); users: the User rows after Ax, Ay, Out and E"""
    m = Master(file, name_u, names, prompts, keywords, comment=comment, text=NOTE, style="Text Only")
    m.cells(Width=("40 mm", "1.5 in"), Height=("8 mm", "0.3 in"), VerticalAlign="2", LeftMargin="0 pt", RightMargin="0 pt",
            TopMargin="0 pt", BottomMargin=("1 mm", "0.04 in"), FillForegnd="LineColor", FillPattern="1", **LINES, **DARK)
    m.cell("LinePattern", "1")
    m.user(STRUCT + [("Ax", "Controls.Association"), ("Ay", "Controls.Association.Y"), ("Out", OUT_BOX),
                     ("E", "IF(User.Ax<Width*0.5,0,Width)", None, "das Ende des Unterstrichs, das der Spitze näher ist")] + users)
    m.paras([{"HorzAlign": "IF(User.Ax<Width*0.5,0,2)"}])
    m.geom([moveto("0", "0"), lineto("Width", "0")], nofill=True, comment="Unterstrich")
    return m


def callout_curved():
    m = underlined("callout_curved", "Callout curved line",
                   kw("Beschriftung gekrümmte Linie", "Callout curved line", "Llamada línea curva", "Richiamo linea curva",
                      "Annotation ligne courbe"),
                   kw("Hinweistext mit gebogener Zeigerlinie und Pfeil. Ziehen Sie den gelben Punkt auf das Ziel.",
                      "Note with a curved leader and arrow. Drag the yellow handle onto the target.",
                      "Nota con línea guía curva y flecha. Arrastre el punto amarillo hasta el destino.",
                      "Nota con linea guida curva e freccia. Trascina il punto giallo sulla destinazione.",
                      "Note avec ligne de repère courbe et flèche. Faites glisser la poignée jaune sur la cible."),
                   kw("Beschriftung, Beschriftung gekrümmte Linie, Hinweis, Bezugslinie, Bogen, Zeiger, Anmerkung",
                      "callout, curved line, note, leader, arc, pointer, annotation",
                      "llamada, línea curva, nota, línea guía, arco, anotación",
                      "richiamo, linea curva, nota, linea guida, arco, annotazione",
                      "annotation, ligne courbe, note, ligne de repère, arc, pointeur"),
                   "Beschriftung gekrümmte Linie (SH-267): wie die gerade, die Bezugslinie ein Kreisbogen (Pfeilhöhe 0,2 der\n"
                   "Sehne, nach außen gewölbt); die Pfeilspitze folgt der Richtung des Bogens an der Spitze.",
                   [("G", "IF(User.Ax<Width*0.5,1,-1)", None, "Seite des Bogens: rechts des Wegs (positive Pfeilhöhe) bei Spitze links"),
                    ("L", "SQRT((User.Ax-User.E)^2+User.Ay^2)"),
                    ("Ux", "IF(User.L>0,(User.Ax-User.E)/User.L,1)"), ("Uy", "IF(User.L>0,User.Ay/User.L,0)"),
                    ("Tx", "User.Ux*0.72414-User.G*User.Uy*0.68966", None,
                     "Richtung an der Spitze: die Sehne um den halben Mittelpunktswinkel gedreht (2*ATAN(0,4) = 43,6°)"),
                    ("Ty", "User.G*User.Ux*0.68966+User.Uy*0.72414")] + ARROW)
    m.geom([moveto("User.E", "0"), arcto("User.Ax", "User.Ay", "User.G*User.L*0.2")], nofill=True, noshow="NOT(User.Out)",
           comment="Bezugslinie (Kreisbogen)")
    m.geom(arrow_rows("User.Ax", "User.Ay", "User.Tx", "User.Ty"), noline=True, noshow="NOT(User.Out)",
           comment="Pfeilspitze in Linienfarbe")
    m.controls([assoc("User.E", "0")])
    return m


def callout_angled():
    m = underlined("callout_angled", "Callout angled line",
                   kw("Beschriftung winklige Linie", "Callout angled line", "Llamada línea angular", "Richiamo linea angolare",
                      "Annotation ligne coudée"),
                   kw("Hinweistext mit rechtwinklig geknickter Zeigerlinie und Pfeil. Ziehen Sie den gelben Punkt auf das Ziel.",
                      "Note with a leader bent at a right angle and an arrow. Drag the yellow handle onto the target.",
                      "Nota con línea guía en ángulo recto y flecha. Arrastre el punto amarillo hasta el destino.",
                      "Nota con linea guida ad angolo retto e freccia. Trascina il punto giallo sulla destinazione.",
                      "Note avec ligne de repère coudée à angle droit et flèche. Faites glisser la poignée jaune sur la cible."),
                   kw("Beschriftung, Beschriftung winklige Linie, Hinweis, Knick, Bezugslinie, Zeiger, Anmerkung",
                      "callout, angled line, elbow, note, leader, pointer, annotation",
                      "llamada, línea angular, codo, nota, línea guía, anotación",
                      "richiamo, linea angolare, gomito, nota, linea guida, annotazione",
                      "annotation, ligne coudée, coude, note, ligne de repère, pointeur"),
                   "Beschriftung winklige Linie (SH-267): die Bezugslinie läuft auf der Höhe des Unterstrichs waagrecht bis über\n"
                   "die Spitze und knickt dann senkrecht zu ihr ab; ist der senkrechte Schenkel kürzer als die Pfeilspitze, zeigt\n"
                   "sie waagrecht.",
                   [("V", "ABS(User.Ay)>=User.A", None, "der senkrechte Schenkel trägt die Pfeilspitze"),
                    ("Ux", "IF(User.V,0,IF(User.Ax<User.E,-1,1))"), ("Uy", "IF(User.V,IF(User.Ay<0,-1,1),0)")] + ARROW)
    m.geom([moveto("User.E", "0"), lineto("User.Ax", "0"), lineto("User.Ax", "User.Ay")], nofill=True, noshow="NOT(User.Out)",
           comment="Bezugslinie mit dem Knick über der Spitze")
    m.geom(arrow_rows("User.Ax", "User.Ay", "User.Ux", "User.Uy"), noline=True, noshow="NOT(User.Out)",
           comment="Pfeilspitze in Linienfarbe")
    m.controls([assoc("User.E", "0")])
    return m


def callout_circle_end():
    m = underlined("callout_circle", "Callout circle",
                   kw("Beschriftung Kreis", "Callout circle", "Llamada círculo", "Richiamo cerchio", "Annotation cercle"),
                   kw("Hinweistext mit Zeigerlinie, die in einem Kreis um das Ziel endet. Ziehen Sie den gelben Punkt auf das Ziel.",
                      "Note with a leader that ends in a circle around the target. Drag the yellow handle onto the target.",
                      "Nota con línea guía que termina en un círculo alrededor del destino. Arrastre el punto amarillo hasta el destino.",
                      "Nota con linea guida che termina in un cerchio attorno alla destinazione. Trascina il punto giallo sulla destinazione.",
                      "Note avec ligne de repère terminée par un cercle autour de la cible. Faites glisser la poignée jaune sur la cible."),
                   kw("Beschriftung, Beschriftung Kreis, Hinweis, Kreis, Markierung, Bezugslinie, Anmerkung",
                      "callout, circle, note, mark, leader, annotation",
                      "llamada, círculo, nota, marca, línea guía, anotación",
                      "richiamo, cerchio, nota, segno, linea guida, annotazione",
                      "annotation, cercle, note, repère, ligne de repère"),
                   "Beschriftung Kreis (SH-267): wie die gerade, die Bezugslinie endet an einem offenen Kreis (Radius 3 mm) um\n"
                   "die Spitze.",
                   [("L", "SQRT((User.Ax-User.E)^2+User.Ay^2)"),
                    ("Ux", "IF(User.L>0,(User.Ax-User.E)/User.L,1)"), ("Uy", "IF(User.L>0,User.Ay/User.L,0)"),
                    ("R", "3 mm", "0.12 in", "Radius des Kreises um das Ziel")])
    m.geom([moveto("User.E", "0"), lineto("User.Ax-User.Ux*User.R", "User.Ay-User.Uy*User.R")], nofill=True,
           noshow="OR(NOT(User.Out),User.L<=User.R)", comment="Bezugslinie bis zum Kreis")
    m.geom([ellipse("User.Ax", "User.Ay", "User.R", "User.R")], nofill=True, noshow="NOT(User.Out)", comment="Kreis um das Ziel")
    m.controls([assoc("User.E", "0")])
    return m


# ------------------------------------------------------------------------------- callouts with a body (groups)

def leader_part(end):
    """the part Leader of a callout with a body: the leader from the edge (Sheet.1!User.Px/Py) to the tip and an
    arrowhead or a dot, in the line colour of the design's connector lines (also in Kontrast)"""
    g = "Sheet.1!User."
    s = "line_style: Connector\nfill_style: Normal\ntext_style: Normal\n\n[Shape]\n"
    s += "FillForegnd = LineColor\nFillPattern = 1\nQuickStyleType = 3\nQuickStyleLineMatrix = 2\nQuickStyleLineColor = 100\n"
    s += "QuickStyleFillMatrix = 100\nBeginArrow = 0\nEndArrow = 0\n"
    s += f"\n# die Bezugslinie vom Rand zur Spitze\n[Geometry]\nNoFill = TRUE\nNoShow = NOT({g}Out)\n"
    s += moveto(g + "Px", g + "Py") + lineto(g + "Ax", g + "Ay")
    if end == "arrow":
        s += f"\n# die Pfeilspitze\n[Geometry]\nNoLine = TRUE\nNoShow = NOT({g}Out)\n"
        s += "".join(arrow_rows(g + "Ax", g + "Ay", g + "Ux", g + "Uy", g + "A", g + "Aw"))
    else:
        s += f"\n# der Punkt (die Spitze liegt in einer Fläche, ISO 128-22)\n[Geometry]\nNoLine = TRUE\nNoShow = NOT({g}Out)\n"
        s += ellipse(g + "Ax", g + "Ay", g + "Dot", g + "Dot")
    return s


def body_callout(file, name_u, names, prompts, keywords, comment, w, h, body, end, text, w_us=None, h_us=None):
    """a callout with a body: the group draws the body (ellipse, rectangle or circle) and carries the text and
    Controls.Association, the part Leader the leader"""
    m = Master(file, name_u, names, prompts, keywords, comment=comment, text=text)
    size(m, w, h, w_us, h_us)
    m.cells(SelectMode="0", DisplayMode="1")
    users = STRUCT + [("Ax", "Controls.Association"), ("Ay", "Controls.Association.Y")]
    if body == "rect":
        users += [("Out", OUT_BOX),
                  ("Px", "MIN(MAX(User.Ax,0),Width)", None, "der nächste Punkt des Kastens"), ("Py", "MIN(MAX(User.Ay,0),Height)")]
    else:
        users += [("Q", "POW((User.Ax-Width*0.5)/MAX(Width*0.5,0.001),2)+POW((User.Ay-Height*0.5)/MAX(Height*0.5,0.001),2)", None,
                   "die Lage der Spitze zur Ellipse: über 1 außerhalb"),
                  ("Out", "User.Q>1"),
                  ("Px", "Width*0.5+(User.Ax-Width*0.5)/SQRT(MAX(User.Q,0.000001))", None,
                   "der Punkt des Rands auf dem Weg von der Mitte zur Spitze"),
                  ("Py", "Height*0.5+(User.Ay-Height*0.5)/SQRT(MAX(User.Q,0.000001))")]
    users += [("L", "SQRT((User.Ax-User.Px)^2+(User.Ay-User.Py)^2)"),
              ("Ux", "IF(User.L>0,(User.Ax-User.Px)/User.L,1)"), ("Uy", "IF(User.L>0,(User.Ay-User.Py)/User.L,0)")]
    users += ARROW if end == "arrow" else [("Dot", "0.8 mm", "0.03 in", "Radius des Punkts an der Spitze")]
    m.user(users)
    if body == "rect":
        m.geom(rect("0", "0", "Width", "Height"), comment="der Kasten")
    else:
        m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")], comment="die Ellipse" if body == "oval" else "der Kreis")
    m.controls([assoc("User.Px", "User.Py")])
    m.part("Leader", leader_part(end))
    return m


def callout_oval():
    return body_callout("callout_oval", "Oval callout",
                        kw("Ovale Beschriftung", "Oval callout", "Llamada ovalada", "Richiamo ovale", "Annotation ovale"),
                        kw("Hinweistext in einer Ellipse mit Zeigerlinie und Pfeil. Ziehen Sie den gelben Punkt auf das Ziel.",
                           "Note in an ellipse with a leader and arrow. Drag the yellow handle onto the target.",
                           "Nota en una elipse con línea guía y flecha. Arrastre el punto amarillo hasta el destino.",
                           "Nota in un'ellisse con linea guida e freccia. Trascina il punto giallo sulla destinazione.",
                           "Note dans une ellipse avec ligne de repère et flèche. Faites glisser la poignée jaune sur la cible."),
                        kw("Beschriftung, Ovale Beschriftung, Ellipse, Oval, Hinweis, Zeiger, Anmerkung",
                           "callout, oval, ellipse, note, pointer, annotation",
                           "llamada, óvalo, elipse, nota, puntero, anotación",
                           "richiamo, ovale, ellisse, nota, puntatore, annotazione",
                           "annotation, ovale, ellipse, note, pointeur"),
                        "Ovale Beschriftung (SH-267): Gruppe; die Ellipse mit dem Text aus dem Design (Normal), das Teil Leader\n"
                        "zeichnet die Bezugslinie vom Rand zur Spitze und die Pfeilspitze in der Linienfarbe.",
                        30, 15, "oval", "arrow", NOTE, 1.2, 0.6)


def callout_rectangle():
    return body_callout("callout_rectangle", "Rectangular callout",
                        kw("Rechteckige Beschriftung", "Rectangular callout", "Llamada rectangular", "Richiamo rettangolare",
                           "Annotation rectangulaire"),
                        kw("Hinweistext in einem Rechteck mit Zeigerlinie und Pfeil. Ziehen Sie den gelben Punkt auf das Ziel.",
                           "Note in a rectangle with a leader and arrow. Drag the yellow handle onto the target.",
                           "Nota en un rectángulo con línea guía y flecha. Arrastre el punto amarillo hasta el destino.",
                           "Nota in un rettangolo con linea guida e freccia. Trascina il punto giallo sulla destinazione.",
                           "Note dans un rectangle avec ligne de repère et flèche. Faites glisser la poignée jaune sur la cible."),
                        kw("Beschriftung, Rechteckige Beschriftung, Rechteck, Kasten, Hinweis, Zeiger, Anmerkung",
                           "callout, rectangle, box, note, pointer, annotation",
                           "llamada, rectángulo, recuadro, nota, puntero, anotación",
                           "richiamo, rettangolo, riquadro, nota, puntatore, annotazione",
                           "annotation, rectangle, cadre, note, pointeur"),
                        "Rechteckige Beschriftung (SH-267): Gruppe wie die ovale; die Bezugslinie beginnt am nächsten Punkt\n"
                        "des Kastens.",
                        30, 12, "rect", "arrow", NOTE, 1.2, 0.5)


# ------------------------------------------------------------------------------- texts

def text_fixed(pt, h_mm, h_in):
    m = Master(f"text_{pt}pt", f"{pt} pt text",
               kw(f"{pt} Pt. Text", f"{pt} pt text", f"Texto de {pt} pt", f"Testo {pt} pt", f"Texte {pt} pt"),
               kw(f"Text ohne Rahmen in {pt} Punkt, links ausgerichtet.", f"Text without a frame in {pt} points, left-aligned.",
                  f"Texto sin marco de {pt} puntos, alineado a la izquierda.", f"Testo senza cornice a {pt} punti, allineato a sinistra.",
                  f"Texte sans cadre en {pt} points, aligné à gauche."),
               kw(f"Text, {pt} Pt. Text, Beschriftung, Schrift, Plan, Anmerkung", f"text, {pt} pt, label, lettering, plan, annotation",
                  f"texto, {pt} pt, rótulo, letra, plano, anotación", f"testo, {pt} pt, etichetta, scritta, pianta, annotazione",
                  f"texte, {pt} pt, étiquette, inscription, plan, annotation"),
               comment=f"{pt} Pt. Text (SH-267): Text Only in fester Schriftgröße {pt} pt, links, mittig in der Höhe, ohne Ränder.",
               text=kw("Text", "Text", "Texto", "Testo", "Texte"), style="Text Only")
    m.cells(Width=("40 mm", "1.5 in"), Height=(mm_(h_mm), f"{n(h_in)} in"), VerticalAlign="1", LeftMargin="0 pt", RightMargin="0 pt",
            TopMargin="0 pt", BottomMargin="0 pt", **DARK)
    m.chars([{"Size": f"{pt} pt"}])
    m.paras([{"HorzAlign": "0"}])
    return m


def mm_(x):
    return f"{n(x)} mm"


def column(rows):
    """a text column: a frame with ruled lines, each row a part with its own text (Row1 on top of the file's
    order last, so the rows beyond Prop.Rows lie under the visible ones)"""
    rmax = 15
    m = Master(f"column_{rows}", f"Column {rows} lines",
               kw(f"Spalte {rows} Zeilen", f"Column {rows} lines", f"Columna de {rows} líneas", f"Colonna {rows} righe",
                  f"Colonne {rows} lignes"),
               kw("Textspalte mit linierten Zeilen, jede Zeile ein eigener Text; die Zahl der Zeilen steht in den Shape-Daten.",
                  "Text column with ruled lines, each line a text of its own; the number of lines is in the shape data.",
                  "Columna de texto con líneas, cada línea un texto propio; el número de líneas está en los datos de la forma.",
                  "Colonna di testo con righe, ogni riga un testo proprio; il numero di righe è nei dati della forma.",
                  "Colonne de texte lignée, chaque ligne un texte propre ; le nombre de lignes est dans les données de la forme."),
               kw(f"Spalte, Spalte {rows} Zeilen, Textspalte, Zeilen, Liste, Legende, Notizen",
                  "column, lines, text column, list, legend, notes", "columna, líneas, columna de texto, lista, leyenda, notas",
                  "colonna, righe, colonna di testo, elenco, legenda, note", "colonne, lignes, colonne de texte, liste, légende, notes"),
               comment=f"Spalte {rows} Zeilen (SH-267): Rahmen und Zeilenlinien (reine Linien), die Zeilen Teile Row1 bis Row{rmax}\n"
                       f"mit je einem Text (8 pt); Prop.Rows 1 bis {rmax}, die Höhe teilt sich gleich auf.  Teile über der Zahl\n"
                       "liegen ohne Text deckungsgleich unter der letzten Zeile.",
               line_style="Connector", fill_style="Normal", text_style="Normal")
    size(m, 40, 5 * rows, 1.5, 0.2 * rows)
    m.cells(FillPattern="0", SelectMode="1", DisplayMode="1", **LINES)
    m.user([("N", f"INT(MAX(1,MIN({rmax},Prop.Rows)))", None, f"Zeilen 1 bis {rmax}")])
    m.props([{"name": "Rows", "label": kw("Zeilen", "Lines", "Líneas", "Righe", "Lignes"),
              "prompt": kw(f"Anzahl der Zeilen (1 bis {rmax})", f"Number of lines (1 to {rmax})", f"Número de líneas (1 a {rmax})",
                           f"Numero di righe (da 1 a {rmax})", f"Nombre de lignes (1 à {rmax})"),
              "type": 2, "format": q("0"), "value": str(rows)}])
    m.geom(rect("0", "0", "Width", "Height"), nofill=True, comment="Rahmen")
    for k in range(1, rmax):
        y = f"Height*(1-{k}/User.N)"
        m.geom(seg("0", y, "Width", y), nofill=True, noshow=f"User.N<{k + 1}", comment="Zeilenlinien" if k == 1 else None)
    for i in range(rmax, 0, -1):
        s = "\n[Shape]\n"
        s += "Width = GUARD(Sheet.1!Width)\nHeight = GUARD(Sheet.1!Height/Sheet.1!User.N)\nPinX = GUARD(Sheet.1!Width*0.5)\n"
        s += f"PinY = GUARD(Sheet.1!Height*(1-(MIN({i},Sheet.1!User.N)-0.5)/Sheet.1!User.N))\n"
        s += "LocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\n"
        s += f"HideText = Sheet.1!User.N<{i}\n"
        s += "VerticalAlign = 1\nLeftMargin = 1 mm\nLeftMargin.us = 0.04 in\nRightMargin = 0.5 mm\nRightMargin.us = 0.02 in\n"
        s += "TopMargin = 0 mm\nBottomMargin = 0 mm\nFillPattern = 0\nLinePattern = 0\n"
        s += "QuickStyleFontMatrix = 1\nQuickStyleVariation = 2\n"
        s += "\n[Character]\nRow  Size = 8 pt\n\n[Paragraph]\nRow  HorzAlign = 0\n"
        m.part(f"Row{i}", s)
    return m


# ------------------------------------------------------------------------------- 1-D lines

def one_d(m):
    m.cells(BeginX=("5 mm", "0.2 in"), BeginY=("5 mm", "0.2 in"), EndX=("45 mm", "1.8 in"), EndY=("5 mm", "0.2 in"), Height="0 mm", **LINES)
    return m


def info_line():
    m = Master("info_line", "Info line",
               kw("Infolinie", "Info line", "Línea de información", "Linea informativa", "Ligne d'information"),
               kw("Linie mit Text in der Mitte, etwa für Leitungen, Grenzen oder Achsen; die Enden lassen sich ziehen und ankleben.",
                  "Line with a text in the middle, e.g. for pipes, boundaries or axes; drag and glue its ends.",
                  "Línea con un texto en el centro, p. ej. para conducciones, límites o ejes; sus extremos se arrastran y se pegan.",
                  "Linea con un testo al centro, ad es. per condotte, confini o assi; le estremità si trascinano e si incollano.",
                  "Ligne avec un texte au milieu, p. ex. pour conduites, limites ou axes ; ses extrémités se déplacent et se collent."),
               kw("Infolinie, Linie, Linie mit Text, Leitung, Grenze, Achse, Beschriftung",
                  "info line, line, line with text, pipe, boundary, axis, label",
                  "línea de información, línea, línea con texto, conducción, límite, eje",
                  "linea informativa, linea, linea con testo, condotta, confine, asse",
                  "ligne d'information, ligne, ligne avec texte, conduite, limite, axe"),
               comment="Infolinie (SH-267): 1-D-Linie (Connector), der Text mittig auf der Linie mit dem Hintergrund der\n"
                       "Formatvorlage Connector, aufrecht lesbar (TxtAngle 180° ab 90° Neigung); Textblock mindestens 8 mm,\n"
                       "sonst so breit wie der Text.",
               text={l: "Info" for l in LANGS}, style="Connector")
    one_d(m)
    m.cells(TxtPinX="Width*0.5", TxtPinY="Height*0.5", TxtWidth="MAX(User.Tw,TEXTWIDTH(TheText)+User.Tp)", TxtHeight=("5 mm", "0.2 in"),
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", TxtAngle="IF(ABS(Angle)>90 deg,180 deg,0 deg)", VerticalAlign="1",
            LeftMargin="0 pt", RightMargin="0 pt", TopMargin="0 pt", BottomMargin="0 pt", **DARK)
    m.user([("Tw", "8 mm", "0.3 in", "kleinste Breite des Textblocks"), ("Tp", "2 mm", "0.08 in", "Luft links und rechts des Texts")])
    m.paras([{"HorzAlign": "1"}])
    m.geom(seg("0", "Height*0.5", "Width", "Height*0.5"), nofill=True, comment="die Linie")
    return m


def break_line():
    m = Master("break_line", "Break line",
               kw("Umbruchlinie", "Break line", "Línea de rotura", "Linea di interruzione", "Ligne de rupture"),
               kw("Bruchlinie mit Zickzack nach ISO 128: begrenzt ein abgebrochen gezeichnetes Bauteil; die Enden lassen sich ziehen.",
                  "Break line with a zigzag after ISO 128: bounds a part drawn broken off; drag its ends.",
                  "Línea de rotura en zigzag según ISO 128: limita una pieza dibujada interrumpida; sus extremos se arrastran.",
                  "Linea di interruzione a zigzag secondo ISO 128: delimita un elemento disegnato interrotto; le estremità si trascinano.",
                  "Ligne de rupture en zigzag selon ISO 128 : limite un élément dessiné interrompu ; ses extrémités se déplacent."),
               kw("Umbruchlinie, Bruchlinie, Zickzack, Abbruch, Unterbrechung, ISO 128",
                  "break line, zigzag, broken view, interruption, ISO 128",
                  "línea de rotura, zigzag, vista interrumpida, interrupción, ISO 128",
                  "linea di interruzione, zigzag, vista interrotta, rottura, ISO 128",
                  "ligne de rupture, zigzag, vue interrompue, interruption, ISO 128"),
               comment="Umbruchlinie (SH-267, ISO 128): 1-D-Linie mit einem Zickzack in der Mitte (4 mm breit, ±3,5 mm hoch,\n"
                       "Papiermaß); reine Linie (Connector).",
               style="Connector")
    one_d(m)
    m.user([("Z", "2 mm", "0.08 in", "halbe Breite des Zickzacks"), ("Hz", "3.5 mm", "0.14 in", "Höhe der Zacken")])
    m.geom([moveto("0", "Height*0.5"), lineto("Width*0.5-User.Z", "Height*0.5"), lineto("Width*0.5-User.Z*0.4", "Height*0.5+User.Hz"),
            lineto("Width*0.5+User.Z*0.4", "Height*0.5-User.Hz"), lineto("Width*0.5+User.Z", "Height*0.5"), lineto("Width", "Height*0.5")],
           nofill=True, comment="die Linie mit dem Zickzack")
    return m


# ------------------------------------------------------------------------------- sections

def mark_cells(m):
    """a plan mark of lines and line-coloured surfaces with a text outside them"""
    m.cells(FillForegnd="LineColor", QuickStyleFillMatrix="100", **LINES, **DARK)
    return m


def section_2():
    m = Master("section_2", "Section 2",
               kw("Schnitt 2", "Section 2", "Sección 2", "Sezione 2", "Coupe 2"),
               kw("Schnittkennzeichen: geteilter Kreis mit Buchstabe und Blattnummer, Pfeil in Blickrichtung, Strich der Schnittlinie.",
                  "Section mark: divided circle with letter and sheet number, arrow in the viewing direction, stroke of the section line.",
                  "Marca de sección: círculo dividido con letra y número de hoja, flecha en la dirección de vista, trazo de la línea de corte.",
                  "Segno di sezione: cerchio diviso con lettera e numero di foglio, freccia nella direzione di vista, tratto della linea di sezione.",
                  "Repère de coupe : cercle divisé avec lettre et numéro de feuille, flèche dans la direction de vue, trait de la ligne de coupe."),
               kw("Schnitt, Abschnitt, Schnittkennzeichen, Schnittlinie, Blattnummer, DIN 1356",
                  "section, section mark, section line, sheet number, reference, ISO 7519",
                  "sección, marca de sección, línea de corte, número de hoja, ISO 7519",
                  "sezione, segno di sezione, linea di sezione, numero di foglio, ISO 7519",
                  "coupe, repère de coupe, ligne de coupe, numéro de feuille, ISO 7519"),
               comment="Schnitt 2 (SH-267, DIN 1356-1 / ISO 7519): Strich der Schnittlinie bis zu einem Kreis (Radius 5 mm), der\n"
                       "waagrecht geteilt ist: oben der Kennbuchstabe (Text der Gruppe), unten die Blattnummer (Teil Sheet); auf\n"
                       "dem Kreis das gefüllte Dreieck in Blickrichtung (unten vom Kreisbogen begrenzt, keine Überdeckung).",
               text=kw("A", "A", "A", "A", "A"), line_style="Connector", fill_style="Normal", text_style="Normal")
    size(m, 20, 16, 0.8, 0.64)
    mark_cells(m)
    cy = "Height*0.34375"
    m.cells(TxtPinX="Width*0.7", TxtPinY=f"{cy}+Width*0.115", TxtWidth="Width*0.35", TxtHeight="Width*0.2", TxtLocPinX="TxtWidth*0.5",
            TxtLocPinY="TxtHeight*0.5", VerticalAlign="1", LeftMargin="0 pt", RightMargin="0 pt", TopMargin="0 pt", BottomMargin="0 pt",
            SelectMode="0", DisplayMode="1")
    m.chars([{"Style": "1", "Size": "9 pt"}])
    m.geom([ellipse("Width*0.7", cy, "Width*0.25", "Width*0.25")] + seg("Width*0.45", cy, "Width*0.95", cy), nofill=True,
           comment="Kreis und Teilung")
    m.geom(rect("0", f"{cy}-Width*0.03", "Width*0.45", f"{cy}+Width*0.03"), noline=True, comment="Strich der Schnittlinie")
    c = 0.25 * math.cos(math.pi / 4)
    m.geom([moveto("Width*0.7", f"{cy}+Width*0.4"), lineto(f"Width*{n(0.7 + c)}", f"{cy}+Width*{n(c)}"),
            earcto(f"Width*{n(0.7 - c)}", f"{cy}+Width*{n(c)}", "Width*0.7", f"{cy}+Width*0.25"), lineto("Width*0.7", f"{cy}+Width*0.4")],
           noline=True, comment="Pfeil in Blickrichtung, unten der Kreisbogen")
    s = "".join(f"text.{l}: 1\n" for l in LANGS)
    s += "\n[Shape]\n"
    s += f"TxtPinX = Width*0.7\nTxtPinY = {cy}-Width*0.115\nTxtWidth = Width*0.35\nTxtHeight = Width*0.2\n"
    s += "TxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\nVerticalAlign = 1\n"
    s += "LeftMargin = 0 pt\nRightMargin = 0 pt\nTopMargin = 0 pt\nBottomMargin = 0 pt\nFillPattern = 0\nLinePattern = 0\n"
    s += "QuickStyleFontMatrix = 1\nQuickStyleVariation = 2\n\n[Character]\nRow  Size = 7 pt\n"
    m.part("Sheet", s)
    return m


def section_3():
    m = Master("section_3", "Section 3",
               kw("Schnitt 3", "Section 3", "Sección 3", "Sezione 3", "Coupe 3"),
               kw("Schnittkennzeichen nach ISO 7519: dicker Strich der Schnittlinie, gefülltes Dreieck in Blickrichtung, Buchstabe darüber.",
                  "Section mark after ISO 7519: thick stroke of the section line, filled triangle in the viewing direction, letter above.",
                  "Marca de sección según ISO 7519: trazo grueso de la línea de corte, triángulo relleno en la dirección de vista, letra encima.",
                  "Segno di sezione secondo ISO 7519: tratto spesso della linea di sezione, triangolo pieno nella direzione di vista, lettera sopra.",
                  "Repère de coupe selon ISO 7519 : trait épais de la ligne de coupe, triangle plein dans la direction de vue, lettre au-dessus."),
               kw("Schnitt, Abschnitt, Schnittkennzeichen, Schnittlinie, Blickrichtung, DIN 1356",
                  "section, section mark, section line, viewing direction, ISO 7519",
                  "sección, marca de sección, línea de corte, dirección de vista, ISO 7519",
                  "sezione, segno di sezione, linea di sezione, direzione di vista, ISO 7519",
                  "coupe, repère de coupe, ligne de coupe, direction de vue, ISO 7519"),
               comment="Schnitt 3 (SH-267, ISO 7519 / DIN 1356-1): dicker Strich und gefülltes Dreieck in Blickrichtung als eine\n"
                       "Fläche, der Kennbuchstabe über der Spitze.",
               text=kw("A", "A", "A", "A", "A"), line_style="Connector", fill_style="Normal", text_style="Normal")
    size(m, 14, 14, 0.55, 0.55)
    mark_cells(m)
    m.cells(TxtPinX="Width*0.5", TxtPinY="Height*0.82", TxtWidth="Width*0.6", TxtHeight="Height*0.32", TxtLocPinX="TxtWidth*0.5",
            TxtLocPinY="TxtHeight*0.5", VerticalAlign="1")
    m.chars([{"Style": "1", "Size": "12 pt"}])
    m.geom(poly([("0", "0"), ("Width", "0"), ("Width", "Height*0.12"), ("Width*0.74", "Height*0.12"), ("Width*0.5", "Height*0.64"),
                 ("Width*0.26", "Height*0.12"), ("0", "Height*0.12")]), noline=True, comment="Strich und Dreieck (eine Fläche)")
    return m


# ------------------------------------------------------------------------------- levels (DIN 1356-1)

LEVEL_PROP = {"name": "Level", "label": kw("Höhe", "Height", "Altura", "Altezza", "Hauteur"),
              "prompt": kw("Höhe über der Bezugshöhe in m", "Height above the datum in m", "Altura sobre la referencia en m",
                           "Altezza sopra il riferimento in m", "Hauteur au-dessus de la référence en m"),
              "type": 2, "format": q("0.00"), "value": "0"}
ELEV_PROP = {"name": "Elevation", "label": kw("Höhe über NN", "Elevation", "Altitud", "Quota assoluta", "Altitude"),
             "prompt": kw("Höhe über Normalnull in m", "Elevation above sea level in m", "Altitud sobre el nivel del mar en m",
                          "Quota sul livello del mare in m", "Altitude au-dessus du niveau de la mer en m"),
             "type": 2, "format": q("0.00"), "value": "100"}
SIGNED = q('"+"0.00;"-"0.00;"±"0.00')
ABS_TEXT = kw("{fld 0} m ü. NN", "{fld 0} m a.s.l.", "{fld 0} m s. n. m.", "{fld 0} m s.l.m.", "{fld 0} m NGF")


def height_mark(file, name_u, names, prompts, keywords, comment, edge, w=24, text=None, elevation=False, fields=None):
    """a level mark like Level: the reference line at the bottom (edge "top": the triangle above it, apex down)
    or at the top (edge "bottom": the triangle below it, apex up), the text right of the triangle; the
    triangle 0.64 x 0.5 of the height as Level's"""
    m = Master(file, name_u, names, prompts, keywords, comment=comment, text=text or {l: "{fld 0}" for l in LANGS},
               line_style="Connector", fill_style="Normal", text_style="Normal")
    size(m, w, 9, w * 0.04, 0.36)
    mark_cells(m)
    # the text block from the triangle to the right end, wider with a longer text (no wrapping)
    m.cells(TxtPinX="Height*0.64", TxtWidth="MAX(Width-Height*0.64,TEXTWIDTH(TheText)+2 mm)", TxtHeight="Height*0.5", TxtLocPinX="0 mm",
            LeftMargin=("1 mm", "0.04 in"), RightMargin="0 pt", TopMargin="0 pt", BottomMargin="0 pt")
    if edge == "bottom":
        m.cells(TxtPinY="Height*0.45", TxtLocPinY="TxtHeight", VerticalAlign="0")
    else:
        m.cells(TxtPinY="Height*0.55", TxtLocPinY="0 mm", VerticalAlign="2")
    m.paras([{"HorzAlign": "0"}])
    m.props([ELEV_PROP if elevation else LEVEL_PROP])
    m.fields(fields or [{"value": "Prop.Elevation", "type": 2, "format": q("0.00")} if elevation else {"value": "Prop.Level", "type": 2, "format": SIGNED}])
    return m


def triangle(edge, x="Height*0.32", y=None):
    """the level triangle with its apex at (x, y): above the point (apex down) or below it (apex up)"""
    if edge == "bottom":
        y = y or "Height"
        return poly([(x, y), (f"{x}-Height*0.32", f"{y}-Height*0.5"), (f"{x}+Height*0.32", f"{y}-Height*0.5")])
    y = y or "0"
    return poly([(x, y), (f"{x}-Height*0.32", f"{y}+Height*0.5"), (f"{x}+Height*0.32", f"{y}+Height*0.5")])


LEVEL_KW = {"de": "Höhenbezug, Kote, Höhe, DIN 1356", "en": "level, elevation, height", "es": "cota, nivel, altura",
            "it": "quota, livello, altezza", "fr": "cote, niveau, hauteur"}


def lkw(extra):
    return {l: extra[l] + ", " + LEVEL_KW[l] for l in LANGS}


def reference_plane_location():
    m = height_mark("reference_plane_location", "Reference plane (location)",
                    kw("Referenzebene (Ort)", "Reference plane (location)", "Plano de referencia (ubicación)",
                       "Piano di riferimento (posizione)", "Plan de référence (emplacement)"),
                    kw("Höhenpunkt im Grundriss: Kreuz am Punkt, offenes Dreieck darüber, die Höhe aus den Shape-Daten.",
                       "Level point in a plan: cross at the point, open triangle above it, the height from the shape data.",
                       "Punto de cota en planta: cruz en el punto, triángulo abierto encima, la altura de los datos de la forma.",
                       "Punto quotato in pianta: croce sul punto, triangolo aperto sopra, l'altezza dai dati della forma.",
                       "Point coté en plan : croix au point, triangle ouvert au-dessus, la hauteur depuis les données de la forme."),
                    lkw(kw("Referenzebene, Referenzebene (Ort), Höhenpunkt, Grundriss", "reference plane, location, spot level, plan",
                           "plano de referencia, punto de cota, planta", "piano di riferimento, punto quotato, pianta",
                           "plan de référence, point coté, plan")),
                    "Referenzebene (Ort) (SH-267): Höhenpunkt im Grundriss: ein Kreuz am Punkt (unten links), darauf die\n"
                    "Spitze des offenen Dreiecks (Fertigmaß); Feld 0 = Prop.Level wie bei der Höhenkote.", "top")
    p = ("Height*0.32", "Height*0.2")
    m.geom(seg(f"{p[0]}-Height*0.24", p[1], f"{p[0]}+Height*0.24", p[1]) + seg(p[0], "0", p[0], p[1]), nofill=True,
           comment="Kreuz am Punkt (der senkrechte Arm nur unter dem Dreieck)")
    m.geom(triangle("top", p[0], p[1]), nofill=True, comment="offenes Dreieck")
    m.cells(TxtPinY="Height*0.25")
    return m


def reference_plane(k):
    edge = "top" if k == 1 else "bottom"
    which = {1: kw("Oberkante", "top edge", "canto superior", "bordo superiore", "arête supérieure"),
             2: kw("Unterkante", "bottom edge", "canto inferior", "bordo inferiore", "arête inférieure")}[k]
    where = {1: kw("auf der Bezugslinie", "on the reference line", "sobre la línea de referencia", "sulla linea di riferimento",
                   "sur la ligne de référence"),
             2: kw("unter der Bezugslinie", "under the reference line", "bajo la línea de referencia", "sotto la linea di riferimento",
                   "sous la ligne de référence")}[k]
    m = height_mark(f"reference_plane_{k}", f"Reference plane {k}",
                    kw(f"Referenzebene {k}", f"Reference plane {k}", f"Plano de referencia {k}", f"Piano di riferimento {k}",
                       f"Plan de référence {k}"),
                    {"de": f"Höhenangabe Rohbau ({which['de']}) nach DIN 1356: gefülltes Dreieck {where['de']}, die Höhe aus den Shape-Daten.",
                     "en": f"Structural level ({which['en']}) after DIN 1356: filled triangle {where['en']}, the height from the shape data.",
                     "es": f"Cota de obra bruta ({which['es']}) según DIN 1356: triángulo relleno {where['es']}, la altura de los datos de la forma.",
                     "it": f"Quota al rustico ({which['it']}) secondo DIN 1356: triangolo pieno {where['it']}, l'altezza dai dati della forma.",
                     "fr": f"Cote de gros œuvre ({which['fr']}) selon DIN 1356 : triangle plein {where['fr']}, la hauteur depuis les données de la forme."},
                    lkw({"de": f"Referenzebene, Referenzebene {k}, Rohbau, {which['de']}", "en": f"reference plane, structural, {which['en']}",
                         "es": f"plano de referencia, obra bruta, {which['es']}", "it": f"piano di riferimento, rustico, {which['it']}",
                         "fr": f"plan de référence, gros œuvre, {which['fr']}"}),
                    f"Referenzebene {k} (SH-267, DIN 1356-1): Rohbaumaß, gefülltes Dreieck, " +
                    ("Spitze unten auf der Bezugslinie (Oberkante)" if k == 1 else "Spitze oben unter der Bezugslinie (Unterkante)") +
                    ";\nFeld 0 = Prop.Level wie bei der Höhenkote.", edge)
    m.geom(seg("0", "0" if k == 1 else "Height", "Width", "0" if k == 1 else "Height"), nofill=True, comment="Bezugslinie")
    m.geom(triangle(edge), comment="Dreieck, gefüllt (Rohbau)")
    return m


def ceiling():
    m = height_mark("ceiling", "Ceiling",
                    kw("Deckenhöhe", "Ceiling", "Altura de techo", "Quota soffitto", "Hauteur sous plafond"),
                    kw("Unterkante der fertigen Decke nach DIN 1356: offenes Dreieck unter der Bezugslinie, die Höhe aus den Shape-Daten.",
                       "Finished ceiling (bottom edge) after DIN 1356: open triangle under the reference line, the height from the shape data.",
                       "Techo acabado (canto inferior) según DIN 1356: triángulo abierto bajo la línea de referencia, la altura de los datos de la forma.",
                       "Soffitto finito (bordo inferiore) secondo DIN 1356: triangolo aperto sotto la linea di riferimento, l'altezza dai dati della forma.",
                       "Plafond fini (arête inférieure) selon DIN 1356 : triangle ouvert sous la ligne de référence, la hauteur depuis les données de la forme."),
                    lkw(kw("Decke, Deckenhöhe, Unterkante, UK Decke, Raumhöhe", "ceiling, ceiling height, soffit, room height",
                           "techo, altura de techo, intradós", "soffitto, quota soffitto, intradosso", "plafond, hauteur sous plafond, sous-face")),
                    "Deckenhöhe (SH-267, DIN 1356-1): Fertigmaß der Unterkante, offenes Dreieck, Spitze oben unter der\n"
                    "Bezugslinie; Feld 0 = Prop.Level.", "bottom")
    m.geom(seg("0", "Height", "Width", "Height"), nofill=True, comment="Bezugslinie")
    m.geom(triangle("bottom"), nofill=True, comment="offenes Dreieck (Fertigmaß)")
    return m


def datum():
    m = height_mark("datum", "Datum",
                    kw("Bezugshöhe", "Datum", "Cota de referencia", "Quota di riferimento", "Niveau de référence"),
                    kw("Bezugshöhe ±0,00 mit ihrer Höhe über NN: halb gefülltes Dreieck auf der Bezugslinie; die Höhe in den Shape-Daten.",
                       "Datum ±0.00 with its elevation above sea level: half-filled triangle on the reference line; the elevation in the shape data.",
                       "Cota de referencia ±0,00 con su altitud: triángulo medio relleno sobre la línea de referencia; la altitud en los datos de la forma.",
                       "Quota di riferimento ±0,00 con la sua quota assoluta: triangolo pieno a metà sulla linea di riferimento; la quota nei dati della forma.",
                       "Niveau de référence ±0,00 avec son altitude : triangle à moitié plein sur la ligne de référence ; l'altitude dans les données de la forme."),
                    lkw(kw("Bezug, Bezugshöhe, ±0,00, Nullpunkt, NN, Normalnull", "datum, zero level, ±0.00, sea level",
                           "referencia, cota cero, ±0,00, nivel del mar", "riferimento, quota zero, ±0,00, livello del mare",
                           "référence, niveau zéro, ±0,00, NGF")),
                    "Bezugshöhe (SH-267, DIN 1356-1): ±0,00 = Höhe über NN; das Dreieck links gefüllt, rechts offen, Spitze auf\n"
                    "der Bezugslinie; Feld 0 = die Null (±0,00 im Dezimalzeichen der Sprache), Feld 1 = Prop.Elevation (m über NN).",
                    "top", w=54, text={l: "{fld 0} = " + ABS_TEXT[l].replace("{fld 0}", "{fld 1}") for l in LANGS}, elevation=True,
                    fields=[{"value": "0", "type": 2, "format": q('"±"0.00')}, {"value": "Prop.Elevation", "type": 2, "format": q("0.00")}])
    m.geom(seg("0", "0", "Width", "0"), nofill=True, comment="Bezugslinie")
    m.geom(poly([("Height*0.32", "0"), ("0", "Height*0.5"), ("Height*0.32", "Height*0.5")]), noline=True, comment="linke Hälfte, gefüllt")
    m.geom(triangle("top"), nofill=True, comment="Dreieck")
    return m


def benchmark():
    m = height_mark("benchmark", "Benchmark",
                    kw("Höhenfestpunkt", "Benchmark", "Punto de nivelación", "Caposaldo", "Repère de nivellement"),
                    kw("Höhenfestpunkt: Kreis mit zwei gefüllten Vierteln, die Höhe über NN aus den Shape-Daten.",
                       "Benchmark: circle with two filled quarters, the elevation above sea level from the shape data.",
                       "Punto de nivelación: círculo con dos cuartos rellenos, la altitud de los datos de la forma.",
                       "Caposaldo: cerchio con due quarti pieni, la quota sul livello del mare dai dati della forma.",
                       "Repère de nivellement : cercle avec deux quarts pleins, l'altitude depuis les données de la forme."),
                    lkw(kw("Benchmark, Höhenfestpunkt, Festpunkt, NN, Vermessung", "benchmark, survey point, sea level, survey",
                           "punto de nivelación, banco de nivel, topografía", "caposaldo, punto fisso, rilievo",
                           "repère de nivellement, point fixe, topographie")),
                    "Höhenfestpunkt (SH-267): Kreis (Radius 0,36 der Höhe), das rechte obere und das linke untere Viertel\n"
                    "gefüllt; Feld 0 = Prop.Elevation (m über NN), der Text mittig rechts.", "top", w=42, text=ABS_TEXT, elevation=True)
    m.cells(TxtPinX="Height", TxtWidth="MAX(Width-Height,TEXTWIDTH(TheText)+2 mm)", TxtPinY="Height*0.5", TxtHeight="Height", TxtLocPinY="TxtHeight*0.5",
            VerticalAlign="1", LeftMargin=("1 mm", "0.04 in"))
    c, r, d = "Height*0.5", "Height*0.36", "Height*0.25456"
    for sx, sy, com in ((1, 1, "Viertel rechts oben und links unten, gefüllt"), (-1, -1, None)):
        m.geom([moveto(c, c), lineto(f"{c}{'+' if sx > 0 else '-'}{r}", c),
                earcto(c, f"{c}{'+' if sy > 0 else '-'}{r}", f"{c}{'+' if sx > 0 else '-'}{d}", f"{c}{'+' if sy > 0 else '-'}{d}"),
                lineto(c, c)], noline=True, comment=com)
    m.geom([ellipse(c, c, r, r)] + seg(f"{c}-Height*0.48", c, f"{c}+Height*0.48", c) + seg(c, f"{c}-Height*0.48", c, f"{c}+Height*0.48"),
           nofill=True, comment="Kreis und Achsenkreuz")
    return m


# ------------------------------------------------------------------------------- north arrows 2 to 5

def north_base(k, prompt, comment, w=16, h=22, w_us=0.6, h_us=0.85):
    m = Master(f"north_arrow_{k}", f"North arrow {k}",
               kw(f"Nordpfeil {k}", f"North arrow {k}", f"Flecha norte {k}", f"Freccia nord {k}", f"Flèche nord {k}"),
               prompt,
               kw("Nordpfeil, Norden, Himmelsrichtung, Lageplan, Grundriss", "north arrow, north, orientation, site plan, floor plan",
                  "flecha norte, norte, orientación, plano", "freccia nord, nord, orientamento, pianta", "flèche nord, nord, orientation, plan"),
               comment=comment, text=kw("N", "N", "N", "N", "N"), line_style="Connector", fill_style="Normal", text_style="Normal")
    size(m, w, h, w_us, h_us)
    mark_cells(m)
    m.cells(TxtPinX="Width*0.5", TxtPinY="Height*0.9", TxtWidth="Width", TxtHeight="Height*0.2", TxtLocPinX="TxtWidth*0.5",
            TxtLocPinY="TxtHeight*0.5")
    m.chars([{"Style": "1"}])
    return m


def rotate_hint(de, en, es, it, fr):
    return kw(de + " Drehen Sie das Shape nach Norden.", en + " Rotate the shape to point north.", es + " Gire la forma hacia el norte.",
              it + " Ruota la forma verso nord.", fr + " Faites pivoter la forme vers le nord.")


def north_arrow_2():
    m = north_base(2, rotate_hint("Nordpfeil als gefüllte Pfeilspitze mit N.", "North arrow as a filled arrowhead with N.",
                                  "Flecha norte como punta de flecha rellena con N.", "Freccia nord come punta di freccia piena con N.",
                                  "Flèche nord en pointe de flèche pleine avec N."),
                   "Nordpfeil 2 (SH-267): eine gefüllte Pfeilspitze mit Kerbe (eine Fläche), N darüber.", w=14, h=22, w_us=0.55)
    m.geom(poly([("Width*0.5", "Height*0.8"), ("Width*0.95", "0"), ("Width*0.5", "Height*0.2"), ("Width*0.05", "0")]), comment="Pfeilspitze")
    return m


def north_arrow_3():
    m = north_base(3, rotate_hint("Nordpfeil als Windrose mit vier Spitzen, die Nordspitze gefüllt.",
                                  "North arrow as a compass rose with four points, the north point filled.",
                                  "Flecha norte como rosa de los vientos de cuatro puntas, la del norte rellena.",
                                  "Freccia nord come rosa dei venti a quattro punte, quella a nord piena.",
                                  "Flèche nord en rose des vents à quatre pointes, la pointe nord pleine."),
                   "Nordpfeil 3 (SH-267): Windrose mit vier Spitzen (Umriss), die Nordspitze gefüllt (Viereck aus Mitte, den\n"
                   "inneren Ecken und der Spitze), N darüber.", w=20, h=24, w_us=0.8, h_us=0.95)
    cx, cy = "Width*0.5", "Height*0.42"
    R, ri = 0.45, 0.11

    def p(dx, dy):
        return (f"{cx}+Width*{n(dx)}" if dx >= 0 else f"{cx}-Width*{n(-dx)}", f"{cy}+Width*{n(dy)}" if dy >= 0 else f"{cy}-Width*{n(-dy)}")
    d = ri * math.cos(math.pi / 4)
    star = [p(0, R), p(d, d), p(R, 0), p(d, -d), p(0, -R), p(-d, -d), p(-R, 0), p(-d, d)]
    m.geom([moveto(cx, cy), lineto(*p(-d, d)), lineto(*p(0, R)), lineto(*p(d, d)), lineto(cx, cy)], noline=True, comment="Nordspitze, gefüllt")
    m.geom(poly(star), nofill=True, comment="Umriss der Windrose")
    m.geom(seg(*p(-R * 0.55, 0), *p(R * 0.55, 0)) + seg(*p(0, -R * 0.55), cx, cy), nofill=True, comment="Achsen")
    return m


def north_arrow_4():
    m = north_base(4, rotate_hint("Nordpfeil: Kreis mit gefüllter Nordhälfte und N.", "North arrow: circle with a filled north half and N.",
                                  "Flecha norte: círculo con la mitad norte rellena y N.", "Freccia nord: cerchio con la metà nord piena e N.",
                                  "Flèche nord : cercle à moitié nord pleine et N."),
                   "Nordpfeil 4 (SH-267): Kreis, die nördliche Hälfte gefüllt, N darüber.")
    c, r = "Width*0.5", "Width*0.45"
    m.geom([moveto(f"{c}-{r}", c), lineto(f"{c}+{r}", c), earcto(f"{c}-{r}", c, c, f"{c}+{r}")], noline=True, comment="Nordhälfte, gefüllt")
    m.geom([ellipse(c, c, r, r)], nofill=True, comment="Kreis")
    return m


def north_arrow_5():
    m = north_base(5, rotate_hint("Nordpfeil: Strich mit halber Pfeilspitze und N.", "North arrow: line with a half arrowhead and N.",
                                  "Flecha norte: línea con media punta de flecha y N.", "Freccia nord: linea con mezza punta di freccia e N.",
                                  "Flèche nord : trait avec une demi-pointe de flèche et N."),
                   "Nordpfeil 5 (SH-267): senkrechter Strich mit Querstrich am Fuß, rechts oben eine halbe Pfeilspitze\n"
                   "(gefüllt), N darüber.", w=12, h=22, w_us=0.45)
    m.geom(seg("Width*0.5", "0", "Width*0.5", "Height*0.8") + seg("Width*0.25", "0", "Width*0.75", "0"), nofill=True, comment="Strich")
    m.geom(poly([("Width*0.5", "Height*0.8"), ("Width*0.5", "Height*0.5"), ("Width*0.95", "Height*0.45")]), comment="halbe Pfeilspitze")
    return m


# ------------------------------------------------------------------------------- cloud, note, references

def revision_cloud():
    m = Master("revision_cloud", "Revision cloud",
               kw("Revisionswolke", "Revision cloud", "Nube de revisión", "Nuvola di revisione", "Nuage de révision"),
               kw("Wolke aus Bögen um eine geänderte Stelle; beim Ziehen der Größe kommen Bögen hinzu, sie bleiben etwa 6 mm groß.",
                  "Cloud of arcs around a revised area; dragging the size adds arcs, they stay about 6 mm long.",
                  "Nube de arcos alrededor de una zona revisada; al arrastrar el tamaño se añaden arcos, que miden unos 6 mm.",
                  "Nuvola di archi attorno a una zona revisionata; trascinando le dimensioni si aggiungono archi di circa 6 mm.",
                  "Nuage d'arcs autour d'une zone révisée ; en tirant sur la taille, des arcs s'ajoutent, d'environ 6 mm."),
               kw("Revisionswolke, Überarbeitungswolke, Überarb. Wolke, Änderung, Revision, Wolke, Markierung",
                  "revision cloud, cloud, change, revision, markup", "nube de revisión, nube, cambio, revisión, marca",
                  "nuvola di revisione, nuvola, modifica, revisione, marcatura", "nuage de révision, nuage, modification, révision, repère"),
               comment="Revisionswolke (SH-267): ein geschlossener Weg aus Kreisbögen (Pfeilhöhe 0,3 der Sehne, nach außen), je\n"
                       "Seite User.Nx bzw. User.Ny Bögen von etwa 6 mm auf dem Papier (2 bis 30, über User.S); die Zeilen über der\n"
                       "Zahl enden in der Ecke (Länge 0).  Reine Linie (Connector), ohne Füllung.",
               line_style="Connector", fill_style="Normal", text_style="Normal")
    size(m, 60, 40, 2.4, 1.6)
    m.cells(FillPattern="0", **LINES)
    m.user([("S", S, None, "Zeichnungs- zu Papiermaß"),
            ("Nx", "INT(MAX(2,MIN(30,Width/(6 mm*User.S)+0.5)))", "INT(MAX(2,MIN(30,Width/(0.25 in*User.S)+0.5)))", "Bögen je waagrechte Seite"),
            ("Ny", "INT(MAX(2,MIN(30,Height/(6 mm*User.S)+0.5)))", "INT(MAX(2,MIN(30,Height/(0.25 in*User.S)+0.5)))", "Bögen je senkrechte Seite")])
    rows = [moveto("0", "0")]
    for side in range(4):
        for i in range(1, 31):
            if side == 0:
                x, y, b = f"Width*MIN({i},User.Nx)/User.Nx", "0", f"IF(User.Nx<{i},0,Width/User.Nx*0.3)"
            elif side == 1:
                x, y, b = "Width", f"Height*MIN({i},User.Ny)/User.Ny", f"IF(User.Ny<{i},0,Height/User.Ny*0.3)"
            elif side == 2:
                x, y, b = f"Width*(1-MIN({i},User.Nx)/User.Nx)", "Height", f"IF(User.Nx<{i},0,Width/User.Nx*0.3)"
            else:
                x, y, b = "0", f"Height*(1-MIN({i},User.Ny)/User.Ny)", f"IF(User.Ny<{i},0,Height/User.Ny*0.3)"
            rows.append(arcto(x, y, b))
    m.geom(rows, nofill=True, comment="die Bögen gegen den Uhrzeigersinn, Pfeilhöhe positiv: nach außen")
    return m


def note_symbol():
    m = Master("note_symbol", "Note symbol",
               kw("Hinweissymbol", "Note symbol", "Símbolo de nota", "Simbolo di nota", "Symbole de note"),
               kw("Hinweisdreieck mit Nummer, etwa für den Änderungsindex neben einer Revisionswolke oder für Anmerkungen.",
                  "Note triangle with a number, e.g. for the revision index next to a revision cloud or for notes.",
                  "Triángulo de nota con número, p. ej. para el índice de revisión junto a una nube de revisión o para notas.",
                  "Triangolo di nota con numero, ad es. per l'indice di revisione accanto a una nuvola di revisione o per note.",
                  "Triangle de note avec numéro, p. ex. pour l'indice de révision près d'un nuage de révision ou pour des notes."),
               kw("Hinweissymbol, Hinweisdreieck, Revision, Änderungsindex, Delta, Anmerkung",
                  "note symbol, note triangle, revision, revision index, delta, annotation",
                  "símbolo de nota, triángulo, revisión, índice de revisión, delta",
                  "simbolo di nota, triangolo, revisione, indice di revisione, delta",
                  "symbole de note, triangle, révision, indice de révision, delta"),
               comment="Hinweissymbol (SH-267): gleichseitiges Dreieck als Linie (Connector), die Nummer im unteren Teil.",
               text=ONE, line_style="Connector", fill_style="Normal", text_style="Normal")
    size(m, 9, 7.8, 0.36, 0.31)
    m.cells(FillPattern="0", TxtPinX="Width*0.5", TxtPinY="Height*0.36", TxtWidth="Width*0.6", TxtHeight="Height*0.5",
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", VerticalAlign="1", LeftMargin="0 pt", RightMargin="0 pt",
            TopMargin="0 pt", BottomMargin="0 pt", **LINES, **DARK)
    m.geom(poly([("0", "0"), ("Width", "0"), ("Width*0.5", "Height")]), nofill=True, comment="Dreieck")
    return m


def reference_frame(file, name_u, names, inside, shape, comment, w, h, rows, txt=None):
    m = Master(file, name_u, names,
               kw(f"Positionsnummer {inside['de']}.", f"Item number {inside['en']}.", f"Número de posición {inside['es']}.",
                  f"Numero di posizione {inside['it']}.", f"Numéro de repère {inside['fr']}."),
               kw(f"Referenz, Positionsnummer, {shape['de']}, Kennzeichen", f"reference, item number, {shape['en']}, tag",
                  f"referencia, número, {shape['es']}", f"riferimento, numero, {shape['it']}", f"repère, numéro, {shape['fr']}"),
               comment=comment, text=ONE)
    size(m, w, h)
    if txt:
        m.cells(**txt)
    m.connections([("Width*0.5", "0", "0", "1"), ("Width", "Height*0.5", "-1", "0"), ("Width*0.5", "Height", "0", "-1"), ("0", "Height*0.5", "1", "0")])
    m.geom(rows)
    return m


def reference_triangle():
    return reference_frame("reference_triangle", "Reference triangle",
                           kw("Referenz Dreieck", "Reference triangle", "Referencia triángulo", "Riferimento triangolo", "Repère triangle"),
                           kw("im Dreieck", "in a triangle", "en un triángulo", "in un triangolo", "dans un triangle"),
                           kw("Dreieck", "triangle", "triángulo", "triangolo", "triangle"),
                           "Referenz Dreieck (SH-267): gleichseitiges Dreieck mit Text im unteren Teil; Text auf der Fläche\n"
                           "(Schrift aus Normal, hell in Kontrast).", 10, 8.66,
                           poly([("0", "0"), ("Width", "0"), ("Width*0.5", "Height")]),
                           {"TxtPinY": "Height*0.36", "TxtHeight": "Height*0.5", "TxtWidth": "Width*0.6", "TxtPinX": "Width*0.5",
                            "TxtLocPinX": "TxtWidth*0.5", "TxtLocPinY": "TxtHeight*0.5"})


def reference_rectangle():
    return reference_frame("reference_rectangle", "Reference rectangle",
                           kw("Referenz Rechteck", "Reference rectangle", "Referencia rectángulo", "Riferimento rettangolo", "Repère rectangle"),
                           kw("im Rechteck", "in a rectangle", "en un rectángulo", "in un rettangolo", "dans un rectangle"),
                           kw("Rechteck", "rectangle", "rectángulo", "rettangolo", "rectangle"),
                           "Referenz Rechteck (SH-267): Rechteck mit Text.", 10, 7, rect("0", "0", "Width", "Height"))


def reference_hexagon():
    return reference_frame("reference_hexagon", "Reference hexagon",
                           kw("Referenz Sechseck", "Reference hexagon", "Referencia hexágono", "Riferimento esagono", "Repère hexagone"),
                           kw("im Sechseck", "in a hexagon", "en un hexágono", "in un esagono", "dans un hexagone"),
                           kw("Sechseck", "hexagon", "hexágono", "esagono", "hexagone"),
                           "Referenz Sechseck (SH-267): regelmäßiges Sechseck mit waagrechten Kanten oben und unten, Text.", 10, 8.66,
                           poly([("Width*0.25", "0"), ("Width*0.75", "0"), ("Width", "Height*0.5"), ("Width*0.75", "Height"),
                                 ("Width*0.25", "Height"), ("0", "Height*0.5")]))


def reference_ellipse():
    return reference_frame("reference_ellipse", "Reference ellipse",
                           kw("Referenz Ellipse", "Reference ellipse", "Referencia elipse", "Riferimento ellisse", "Repère ellipse"),
                           kw("in einer Ellipse", "in an ellipse", "en una elipse", "in un'ellisse", "dans une ellipse"),
                           kw("Ellipse", "ellipse", "elipse", "ellisse", "ellipse"),
                           "Referenz Ellipse (SH-267): Ellipse mit Text.", 12, 8,
                           [ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")])


def reference_callout(k):
    end = "dot" if k == 1 else "arrow"
    tail = {"dot": kw("und Punkt (Ziel in einer Fläche)", "and dot (target inside a surface)", "y punto (destino dentro de una superficie)",
                      "e punto (destinazione dentro una superficie)", "et point (cible à l'intérieur d'une surface)"),
            "arrow": kw("und Pfeil (Ziel auf einer Kante)", "and arrow (target on an edge)", "y flecha (destino sobre un borde)",
                        "e freccia (destinazione su uno spigolo)", "et flèche (cible sur une arête)")}[end]
    return body_callout(f"reference_callout_{k}", f"Reference callout {k}",
                        kw(f"Referenzbeschriftung {k}", f"Reference callout {k}", f"Llamada de referencia {k}",
                           f"Richiamo di riferimento {k}", f"Annotation de repère {k}"),
                        {"de": f"Positionsnummer im Kreis mit Zeigerlinie {tail['de']}. Ziehen Sie den gelben Punkt auf das Ziel.",
                         "en": f"Item number in a circle with a leader {tail['en']}. Drag the yellow handle onto the target.",
                         "es": f"Número de posición en un círculo con línea guía {tail['es']}. Arrastre el punto amarillo hasta el destino.",
                         "it": f"Numero di posizione in un cerchio con linea guida {tail['it']}. Trascina il punto giallo sulla destinazione.",
                         "fr": f"Numéro de repère dans un cercle avec ligne de repère {tail['fr']}. Faites glisser la poignée jaune sur la cible."},
                        kw(f"Referenzbeschriftung, Referenzbeschriftung {k}, Positionsnummer, Positionskreis, Zeiger, Stückliste",
                           "reference callout, item number, balloon, leader, parts list",
                           "llamada de referencia, número de posición, globo, línea guía, lista de piezas",
                           "richiamo di riferimento, numero di posizione, bolla, linea guida, distinta",
                           "annotation de repère, numéro de repère, bulle, ligne de repère, nomenclature"),
                        f"Referenzbeschriftung {k} (SH-267, ISO 128-22): Positionskreis wie Referenz Kreis als Gruppe, das Teil Leader\n"
                        "zeichnet die Bezugslinie vom Kreis zur Spitze mit " +
                        ("einem Punkt (Ziel in einer Fläche)." if k == 1 else "einer Pfeilspitze (Ziel auf einer Kante)."),
                        8, 8, "circle", end, ONE, 0.3, 0.3)


HEAD = {
    "stencil": "Annotations",
    "file": "annotations",
    "name": {"de": "Anmerkungen", "en": "Annotations", "es": "Anotaciones", "it": "Annotazioni", "fr": "Annotations"},
    "category": "extras",
    "quick": 4,
    "comment": "Anmerkungen (SH-267, JD31): Beschriftungen und Plankennzeichen (DIN 1356-1, ISO 7519).  Die vier häufigsten\n"
               "vorn (Schnell-Shapes), dann die Liste aus FEATURES.md.  Erzeugt von make_annotations.py.",
}


def masters():
    return [callout_straight(), north_arrow(), section_1(), level(),
            callout_curved(), callout_angled(), callout_circle_end(), callout_oval(), callout_rectangle(),
            text_fixed(12, 8, 0.3), text_fixed(8, 6, 0.25), text_fixed(6, 5, 0.2), column(5), column(15), info_line(), break_line(),
            section_2(), section_3(), reference_plane_location(), reference_plane(1), reference_plane(2), benchmark(), datum(), ceiling(),
            north_arrow_2(), north_arrow_3(), north_arrow_4(), north_arrow_5(), revision_cloud(), drawing_scale(), scale_bar(),
            note_symbol(), reference_triangle(), reference_rectangle(), reference_hexagon(), reference_ellipse(), reference_circle(),
            reference_callout(1), reference_callout(2)]


if __name__ == "__main__":
    write_stencil("annotations", GEN, HEAD, masters())

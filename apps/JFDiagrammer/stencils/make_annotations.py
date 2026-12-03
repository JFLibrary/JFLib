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

from plans_common import Master, write_stencil, LANGS, q, n, moveto, lineto, ellipse, rect, poly, seg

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
                       "Prop.Step), also auf jeder Seite maßstäblich; Höhe auf dem Papier.  Feld 0 die Gesamtlänge in m.",
               text={l: "0 … {fld 0}" for l in LANGS}, line_style="Connector", fill_style="Normal", text_style="Normal",
               scale="1:50")
    m.cells(Width="GUARD(User.N*Prop.Step)", Height=("GUARD(3 mm*User.S)", "GUARD(0.12 in*User.S)"), FillForegnd="LineColor",
            TxtPinX="Width*0.5", TxtPinY="0 mm", TxtWidth="Width", TxtHeight=("5 mm*User.S", "0.2 in*User.S"),
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight", VerticalAlign="0",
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
    m.fields([{"value": "Width", "unit": "m", "unit_us": "ft", "type": 2, "format": q("0.## u")}])
    m.geom(rect("0", "0", "Width", "Height"), nofill=True, comment="Rahmen")
    for i in range(0, 10, 2):
        m.geom(rect(f"Width*{i}/User.N", "0", f"Width*{i + 1}/User.N", "Height"), noline=True, noshow=f"User.N<{i + 1}",
               comment="gefüllte Abschnitte 1, 3, 5 ..." if i == 0 else None)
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
    m.cells(Width=("8 mm", "0.3 in"), Height=("8 mm", "0.3 in"), QuickStyleFontMatrix="1")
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


HEAD = {
    "stencil": "Annotations",
    "file": "annotations",
    "name": {"de": "Anmerkungen", "en": "Annotations", "es": "Anotaciones", "it": "Annotazioni", "fr": "Annotations"},
    "category": "extras",
    "quick": 4,
    "comment": "Anmerkungen (SH-267, JD31): Beschriftungen und Plankennzeichen (DIN 1356-1, ISO 7519).  Erzeugt von\n"
               "make_annotations.py.",
}

if __name__ == "__main__":
    write_stencil("annotations", GEN, HEAD, [callout_straight(), north_arrow(), section_1(), level(), scale_bar(), reference_circle(),
                                             drawing_scale()])

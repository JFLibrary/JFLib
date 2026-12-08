# sym_metro.py -- (JD48) SH-218 Stadtbahn, first part (the probe sheet): lines, a curve and the station of a metro map.
#
# A metro line is a wall of its own kind (dcommon.metro: 1-D on its axis, JFD_DockKind 8): a band in the variant
# colour without an outline (one colour per line: change the fill), its ends join other lines.  A station is a 1-D
# opening of the same kind (User.JFD_Opening 3): dropped on a line it docks into it like a door into a wall (both
# ends glued to points on the axis) and moves with it; the circle's diameter is its length, so it stays round
# whatever the line's width.

from dcommon import (kw, metro, junction, junction_user, opening, moveto, lineto, arcto, ellipse, LIGHT, DARK, DOCK_METRO, PL)

Q = 0.29289


def line():
    return metro("metro_line", "Metro line",
                 kw("Stadtbahnlinie", "Metro line", "Línea de metro", "Linea metropolitana", "Ligne de métro"),
                 kw("Gerades Linienstück; die Enden kleben an andere Linien, Stationen rasten ein. Farbe über die Füllung.",
                    "Straight piece of line; its ends glue to other lines, stations snap in. Colour by the fill.",
                    "Tramo recto de línea; los extremos se pegan a otras líneas, las estaciones encajan. Color por el relleno.",
                    "Tratto di linea diritto; le estremità si incollano ad altre linee, le stazioni si inseriscono.",
                    "Tronçon de ligne droit ; les extrémités se collent aux autres lignes, les stations s'insèrent."),
                 kw("Linie, gerade", "line, straight", "línea, recta", "linea, diritta", "ligne, droite"),
                 "Stadtbahnlinie (SH-218, JD48): 1D auf der Achse wie eine Wand (JFD_DockKind 8), Band in der Variantenfarbe ohne\n"
                 "Umriss, eine halbe Breite über die Enden.")


def rounded_line():
    return metro("metro_line_round", "Rounded metro line",
                 kw("Abgerundete Stadtbahnlinie", "Rounded metro line", "Línea de metro redondeada", "Linea metropolitana arrotondata",
                    "Ligne de métro arrondie"),
                 kw("Linienstück mit runden Enden; die Enden kleben an andere Linien, Stationen rasten ein.",
                    "Piece of line with round ends; its ends glue to other lines, stations snap in.",
                    "Tramo de línea con extremos redondeados; los extremos se pegan a otras líneas.",
                    "Tratto di linea con estremità arrotondate; le estremità si incollano ad altre linee.",
                    "Tronçon de ligne aux extrémités arrondies ; les extrémités se collent aux autres lignes."),
                 kw("Linie, abgerundet, Endstation", "line, rounded, terminus", "línea, redondeada", "linea, arrotondata", "ligne, arrondie"),
                 "Abgerundete Stadtbahnlinie (SH-218, JD48): wie die Stadtbahnlinie, die Enden als Halbkreise.", shape="round")


def flexible_line():
    return metro("metro_flexible", "Flexible metro line",
                 kw("Flexible Stadtbahn", "Flexible metro line", "Metro flexible", "Linea metropolitana flessibile", "Métro flexible"),
                 kw("Gebogenes Linienstück; der gelbe Punkt setzt die Biegung, die Enden kleben an andere Linien.",
                    "Bent piece of line; the yellow handle sets the bend, its ends glue to other lines.",
                    "Tramo de línea curvo; el punto amarillo fija la curvatura, los extremos se pegan a otras líneas.",
                    "Tratto di linea curvo; il punto giallo fissa la curvatura, le estremità si incollano ad altre linee.",
                    "Tronçon de ligne courbe ; la poignée jaune fixe la courbure, les extrémités se collent aux autres lignes."),
                 kw("Linie, flexibel, Bogen", "line, flexible, bend", "línea, flexible, curva", "linea, flessibile, curva", "ligne, flexible, courbe"),
                 "Flexible Stadtbahn (SH-218, JD48): Kreisbogen durch Anfang, Ende und den gelben Punkt, Band konzentrisch.",
                 shape="bend")


def station():
    m = opening("metro_station", "Metro station",
                kw("Station", "Station", "Estación", "Stazione", "Station"),
                kw("Haltestelle; auf eine Linie gezogen rastet sie ein und wandert mit ihr. Der Name steht daneben.",
                   "Stop; dragged onto a line it snaps in and moves with it. The name stands beside it.",
                   "Parada; arrastrada sobre una línea encaja y se mueve con ella.",
                   "Fermata; trascinata su una linea si inserisce e si sposta con essa.",
                   "Arrêt ; glissé sur une ligne, il s'y insère et la suit."),
                kw("Station, Haltestelle, Bahnhof, Stadtbahn", "station, stop, metro", "estación, parada, metro", "stazione, fermata, metropolitana",
                   "station, arrêt, métro"),
                "Station (SH-218, JD48): 1D-Öffnung derselben Art wie die Linien (JFD_Opening 3, JFD_DockKind 8): Kreis mit dem\n"
                "Durchmesser seiner Länge, weiß mit dunklem Ring; dockt in die Linie wie eine Tür in die Wand; ein Verbindungspunkt in\n"
                "der Mitte (Umsteigestation, Beschriftung).", DOCK_METRO, 4.0, 2.0)
    m.cells(FillForegnd=LIGHT, FillBkgnd=LIGHT, FillPattern="1", LineColor=DARK, LineWeight="1.25 pt", LinePattern="1",
            TxtPinX="Width*0.5", TxtPinY="Height*0.5+Width*0.5+0.5 mm*User.S", TxtWidth="30 mm*User.S", TxtHeight="4 mm*User.S",
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="0 mm", TxtAngle="-Angle", VerticalAlign="2")
    m.chars([{"Size": "6 pt"}])
    m.connections([("Width*0.5", "Height*0.5")])
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Width*0.5")], comment="der Kreis (Durchmesser = Länge)")
    return m


def curve():
    m = junction("metro_curve_1", "Metro curve 1",
                 kw("Stadtbahnkurve 1", "Metro curve 1", "Curva de metro 1", "Curva metropolitana 1", "Courbe de métro 1"),
                 kw("Viertelkreis-Kurve einer Linie; Linien kleben an ihren Enden, die Breite folgt den Shape-Daten.",
                    "Quarter-circle curve of a line; lines glue to its ends, the width follows the shape data.",
                    "Curva de un cuarto de círculo; las líneas se pegan a sus extremos.",
                    "Curva a quarto di cerchio; le linee si incollano alle sue estremità.",
                    "Courbe en quart de cercle ; les lignes se collent à ses extrémités."),
                 kw("Kurve, Bogen, 90 Grad", "curve, bend, 90 degrees", "curva, 90 grados", "curva, 90 gradi", "courbe, 90 degrés"),
                 "Stadtbahnkurve 1 (SH-218, JD48): Viertelkreis um die linke untere Ecke wie die Straßenkurve, in der\n"
                 "Variantenfarbe.", 12, 12, kind=DOCK_METRO, width=2.0, presets=((1.2, 0.05), (2, 0.08), (3, 0.12)))
    m.cells(LockAspect="1")
    r, h = "User.R", "Prop.Width*0.5"
    junction_user(m, 2)
    m.sections[-1] = m.sections[-1].rstrip("\n") + "\n# der Achsradius\nR: Value = MAX(Width-Prop.Width*0.5,Prop.Width*0.5)\n"
    m.connections([(r, "0", "0", "1"), ("0", r, "1", "0")])
    m.geom([moveto(f"{r}+{h}", "0"), arcto("0", f"{r}+{h}", f"({r}+{h})*{Q}"), lineto("0", f"{r}-{h}"),
            arcto(f"{r}-{h}", "0", f"-({r}-{h})*{Q}"), lineto(f"{r}+{h}", "0")], noline=True, comment="das Band")
    m.geom([moveto(r, "0"), arcto("0", r, f"{r}*{Q}")], nofill=True, noshow=True, comment="die Achse")
    return m


SYMBOLS = [line(), rounded_line(), flexible_line(), station(), curve()]

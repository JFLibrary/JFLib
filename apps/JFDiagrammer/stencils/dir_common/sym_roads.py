# sym_roads.py -- (JD48) SH-219 Straßen, first part (the probe sheet): roads, curves and junctions of a directions map.
#
# Roads are walls of their own kind (dcommon.road: 1-D on the axis, JFD_DockKind 2): a free end lying on another road
# glues to its end or onto its axis (diagram_core::plan::join).  Curves, corners and junctions are 2-D shapes with an
# axis (a Geometry section not shown, User.JFD_WallAxis) and a connection point at the end of each arm, where the
# roads' ends glue; their arms have the width of Prop.Width.  All in the road colour without an outline, so pieces
# that overlap flow into each other (as Visio's roads).  Several surfaces in one shape would be filled even-odd
# (stencils/README.md): a junction is one outline, the roundabout a group (ring and arms as parts).

from dcommon import (kw, road, junction, junction_user, centre_line_pattern, moveto, lineto, arcto, poly, seg, rect, ellipse,
                     ROAD, n)

Q = 0.29289       # 1 - cos 45 degrees: the bow of a quarter circle per radius


def straight():
    return road("road_square", "Map road",
                kw("Straße (eckig)", "Road (square)", "Carretera (recta)", "Strada (squadrata)", "Route (carrée)"),
                kw("Gerades Straßenstück mit Mittellinie; die Enden kleben an Kreuzungen und andere Straßen, Breite im Kontextmenü.",
                   "Straight piece of road with a centre line; its ends glue to junctions and other roads, width in the context menu.",
                   "Tramo recto de carretera con línea central; los extremos se pegan a cruces y otras carreteras.",
                   "Tratto di strada diritto con linea di mezzeria; le estremità si incollano a incroci e altre strade.",
                   "Tronçon de route droit avec ligne médiane ; les extrémités se collent aux carrefours et aux autres routes."),
                kw("Straße, gerade, eckig", "road, straight, square", "carretera, recta", "strada, diritta", "route, droite"),
                "Straße (eckig) (SH-219, JD48): 1D auf der Achse wie eine Wand (JFD_DockKind 2), das Band eine halbe Breite über\n"
                "die Enden hinaus (Ecken schließen sich), Mittellinie als Linienmuster.")


def rounded():
    return road("road_round", "Map rounded road",
                kw("Straße (abgerundet)", "Road (rounded)", "Carretera (redondeada)", "Strada (arrotondata)", "Route (arrondie)"),
                kw("Straßenstück mit runden Enden und Mittellinie; die Enden kleben an Kreuzungen und andere Straßen.",
                   "Piece of road with round ends and a centre line; its ends glue to junctions and other roads.",
                   "Tramo de carretera con extremos redondeados y línea central; los extremos se pegan a cruces y carreteras.",
                   "Tratto di strada con estremità arrotondate e linea di mezzeria; le estremità si incollano a incroci e strade.",
                   "Tronçon de route aux extrémités arrondies avec ligne médiane ; les extrémités se collent aux carrefours."),
                kw("Straße, abgerundet, rund", "road, rounded, round end", "carretera, redondeada", "strada, arrotondata", "route, arrondie"),
                "Straße (abgerundet) (SH-219, JD48): wie Straße (eckig), die Enden als Halbkreise.", shape="round")


def flexible_road():
    return road("road_flexible", "Map flexible road",
                kw("Flexible Straße", "Flexible road", "Carretera flexible", "Strada flessibile", "Route flexible"),
                kw("Gebogene Straße; der gelbe Punkt setzt die Biegung, die Enden kleben an Kreuzungen und andere Straßen.",
                   "Bent road; the yellow handle sets the bend, its ends glue to junctions and other roads.",
                   "Carretera curva; el punto amarillo fija la curvatura, los extremos se pegan a cruces y carreteras.",
                   "Strada curva; il punto giallo fissa la curvatura, le estremità si incollano a incroci e strade.",
                   "Route courbe ; la poignée jaune fixe la courbure, les extrémités se collent aux carrefours et routes."),
                kw("Straße, flexibel, Bogen, Kurve", "road, flexible, bend, arc", "carretera, flexible, curva", "strada, flessibile, curva",
                   "route, flexible, courbe"),
                "Flexible Straße (SH-219, JD48): Kreisbogen durch Anfang, Ende und den gelben Punkt (wie die gekrümmte Wand von\n"
                "JD31), Band und Mittellinie konzentrisch; Einmündungen nur an den Enden.", shape="bend")


def curve():
    m = junction("curve_1", "Map curve 1",
                 kw("Kurve 1", "Curve 1", "Curva 1", "Curva 1", "Virage 1"),
                 kw("Viertelkreis-Kurve; Straßen kleben an ihren Enden, die Breite folgt den Shape-Daten.",
                    "Quarter-circle curve; roads glue to its ends, the width follows the shape data.",
                    "Curva de un cuarto de círculo; las carreteras se pegan a sus extremos.",
                    "Curva a quarto di cerchio; le strade si incollano alle sue estremità.",
                    "Virage en quart de cercle ; les routes se collent à ses extrémités."),
                 kw("Kurve, Bogen, 90 Grad", "curve, bend, 90 degrees", "curva, 90 grados", "curva, 90 gradi", "virage, 90 degrés"),
                 "Kurve 1 (SH-219, JD48): Viertelkreis um die linke untere Ecke, Achsradius R = Width - Breite/2, die Enden\n"
                 "unten (R, 0) und links (0, R) mit je einem Verbindungspunkt.", 20, 20)
    m.cells(LockAspect="1")
    r, h = "User.R", "Prop.Width*0.5"
    junction_user(m, 2)
    m.sections[-1] = m.sections[-1].rstrip("\n") + "\n# der Achsradius\nR: Value = MAX(Width-Prop.Width*0.5,Prop.Width*0.5)\n"
    m.connections([(r, "0", "0", "1"), ("0", r, "1", "0")])
    m.geom([moveto(f"{r}+{h}", "0"), arcto("0", f"{r}+{h}", f"({r}+{h})*{Q}"), lineto("0", f"{r}-{h}"),
            arcto(f"{r}-{h}", "0", f"-({r}-{h})*{Q}"), lineto(f"{r}+{h}", "0")], noline=True, comment="das Band")
    m.geom([moveto(r, "0"), arcto("0", r, f"{r}*{Q}")], nofill=True, noshow=True, comment="die Achse")
    return m


def corner():
    m = junction("corner", "Map corner",
                 kw("Ecke", "Corner", "Esquina", "Angolo", "Angle"),
                 kw("Rechtwinklige Ecke; Straßen kleben an ihren Enden, die Breite folgt den Shape-Daten.",
                    "Right-angled corner; roads glue to its ends, the width follows the shape data.",
                    "Esquina en ángulo recto; las carreteras se pegan a sus extremos.",
                    "Angolo retto; le strade si incollano alle sue estremità.",
                    "Angle droit ; les routes se collent à ses extrémités."),
                 kw("Ecke, Abbiegen, rechter Winkel", "corner, turn, right angle", "esquina, giro", "angolo, svolta", "angle, tournant"),
                 "Ecke (SH-219, JD48): die Achse von unten (A, 0) nach oben und nach links (0, A), A = Width - Breite/2; ein Umriss.",
                 20, 20)
    m.cells(LockAspect="1")
    a, h = "User.A", "Prop.Width*0.5"
    junction_user(m, 2)
    m.sections[-1] = m.sections[-1].rstrip("\n") + "\n# die Lage der Achse\nA: Value = MAX(Width-Prop.Width*0.5,Prop.Width*0.5)\n"
    m.connections([(a, "0", "0", "1"), ("0", a, "1", "0")])
    m.geom(poly([(f"{a}-{h}", "0"), (f"{a}+{h}", "0"), (f"{a}+{h}", f"{a}+{h}"), ("0", f"{a}+{h}"), ("0", f"{a}-{h}"),
                 (f"{a}-{h}", f"{a}-{h}")]), noline=True, comment="das Band (ein Umriss)")
    m.geom([moveto(a, "0"), lineto(a, a), lineto("0", a)], nofill=True, noshow=True, comment="die Achse")
    return m


def four_way():
    m = junction("junction_4", "Map 4-way junction",
                 kw("4-Weg-Kreuzung", "4-way junction", "Cruce de 4 vías", "Incrocio a 4 vie", "Carrefour à 4 voies"),
                 kw("Kreuzung zweier Straßen; Straßen kleben an den vier Armen, die Breite folgt den Shape-Daten.",
                    "Crossing of two roads; roads glue to the four arms, the width follows the shape data.",
                    "Cruce de dos carreteras; las carreteras se pegan a los cuatro brazos.",
                    "Incrocio di due strade; le strade si incollano ai quattro bracci.",
                    "Croisement de deux routes ; les routes se collent aux quatre branches."),
                 kw("Kreuzung, Straßenkreuzung, vier Wege", "junction, crossroads, intersection", "cruce, intersección", "incrocio, intersezione",
                    "carrefour, intersection"),
                 "4-Weg-Kreuzung (SH-219, JD48): ein Kreuz als ein Umriss (zwei Rechtecke in einem Shape würden sich nach der\n"
                 "Gerade-Ungerade-Regel aufheben), die Achse aus zwei Strecken, je Arm ein Verbindungspunkt.", 20, 20)
    h = "Prop.Width*0.5"
    junction_user(m, 2)
    m.connections([("0", "Height*0.5", "1", "0"), ("Width", "Height*0.5", "-1", "0"), ("Width*0.5", "0", "0", "1"),
                   ("Width*0.5", "Height", "0", "-1")])
    cx, cy = "Width*0.5", "Height*0.5"
    m.geom(poly([(f"{cx}-{h}", "0"), (f"{cx}+{h}", "0"), (f"{cx}+{h}", f"{cy}-{h}"), ("Width", f"{cy}-{h}"), ("Width", f"{cy}+{h}"),
                 (f"{cx}+{h}", f"{cy}+{h}"), (f"{cx}+{h}", "Height"), (f"{cx}-{h}", "Height"), (f"{cx}-{h}", f"{cy}+{h}"),
                 ("0", f"{cy}+{h}"), ("0", f"{cy}-{h}"), (f"{cx}-{h}", f"{cy}-{h}")]), noline=True, comment="das Kreuz")
    m.geom(seg("0", cy, "Width", cy) + seg(cx, "0", cx, "Height"), nofill=True, noshow=True, comment="die Achse: zwei Strecken")
    return m


def three_way():
    m = junction("junction_3", "Map 3-way junction",
                 kw("3-Weg-Kreuzung", "3-way junction", "Cruce de 3 vías", "Incrocio a 3 vie", "Carrefour à 3 voies"),
                 kw("Einmündung; Straßen kleben an den drei Armen, die Breite folgt den Shape-Daten.",
                    "T-junction; roads glue to the three arms, the width follows the shape data.",
                    "Intersección en T; las carreteras se pegan a los tres brazos.",
                    "Incrocio a T; le strade si incollano ai tre bracci.",
                    "Carrefour en T ; les routes se collent aux trois branches."),
                 kw("Einmündung, T-Kreuzung, Abzweig", "T-junction, branch, fork", "intersección en T, desvío", "incrocio a T, diramazione",
                    "carrefour en T, embranchement"),
                 "3-Weg-Kreuzung (SH-219, JD48): durchgehende Straße in der Mitte, der dritte Arm nach unten; ein Umriss.", 20, 20)
    h = "Prop.Width*0.5"
    junction_user(m, 2)
    cx, cy = "Width*0.5", "Height*0.5"
    m.connections([("0", cy, "1", "0"), ("Width", cy, "-1", "0"), (cx, "0", "0", "1")])
    m.geom(poly([("0", f"{cy}+{h}"), ("Width", f"{cy}+{h}"), ("Width", f"{cy}-{h}"), (f"{cx}+{h}", f"{cy}-{h}"), (f"{cx}+{h}", "0"),
                 (f"{cx}-{h}", "0"), (f"{cx}-{h}", f"{cy}-{h}"), ("0", f"{cy}-{h}")]), noline=True, comment="das T")
    m.geom(seg("0", cy, "Width", cy) + seg(cx, "0", cx, cy), nofill=True, noshow=True, comment="die Achse: zwei Strecken")
    return m


def roundabout():
    m = junction("roundabout", "Map roundabout",
                 kw("Kreisverkehr", "Roundabout", "Rotonda", "Rotatoria", "Rond-point"),
                 kw("Kreisverkehr mit vier Armen; Straßen kleben an den Armen, die Breite folgt den Shape-Daten.",
                    "Roundabout with four arms; roads glue to the arms, the width follows the shape data.",
                    "Rotonda con cuatro brazos; las carreteras se pegan a los brazos.",
                    "Rotatoria con quattro bracci; le strade si incollano ai bracci.",
                    "Rond-point à quatre branches ; les routes se collent aux branches."),
                 kw("Kreisverkehr, Kreisel, Verkehrsinsel", "roundabout, traffic circle, rotary", "rotonda, glorieta", "rotatoria, rondò",
                    "rond-point, giratoire"),
                 "Kreisverkehr (SH-219, JD48): Gruppe aus Ring (Insel als Loch) und Armen als eigene Teile (Flächen eines Shapes\n"
                 "würden sich aufheben); die Arme reichen bis zur Mitte des Rings; Achse = die vier Arme.", 30, 30)
    m.cells(LockAspect="1", SelectMode="0", DisplayMode="1")
    junction_user(m, 1)
    m.sections[-1] = m.sections[-1].rstrip("\n") + ("\n# Inselradius und Außenradius des Rings\n"
                                                    "Ri: Value = Width*0.2\nRo: Value = User.Ri+Prop.Width\n")
    cx, cy = "Width*0.5", "Height*0.5"
    m.connections([("0", cy, "1", "0"), ("Width", cy, "-1", "0"), (cx, "0", "0", "1"), (cx, "Height", "0", "-1")])
    m.geom(seg("0", cy, f"{cx}-User.Ro", cy) + seg(f"{cx}+User.Ro", cy, "Width", cy) + seg(cx, "0", cx, f"{cy}-User.Ro")
           + seg(cx, f"{cy}+User.Ro", cx, "Height"), nofill=True, noshow=True, comment="die Achse: die vier Arme")
    head = f"\n[Shape]\nFillForegnd = {ROAD}\nFillBkgnd = {ROAD}\nFillPattern = 1\nLinePattern = 0\n"
    ring = (head + "\n# Ring, die Insel als Loch\n[Geometry]\nNoLine = TRUE\n"
            + ellipse("Width*0.5", "Height*0.5", "Sheet.1!User.Ro", "Sheet.1!User.Ro")
            + ellipse("Width*0.5", "Height*0.5", "Sheet.1!User.Ri", "Sheet.1!User.Ri"))
    m.part("Ring", ring)
    h, rm = "Sheet.1!Prop.Width*0.5", "(Sheet.1!User.Ri+Sheet.1!User.Ro)*0.5"
    arms = head
    for rows in (rect("0", f"{cy}-{h}", f"{cx}-{rm}", f"{cy}+{h}"), rect(f"{cx}+{rm}", f"{cy}-{h}", "Width", f"{cy}+{h}"),
                 rect(f"{cx}-{h}", "0", f"{cx}+{h}", f"{cy}-{rm}"), rect(f"{cx}-{h}", f"{cy}+{rm}", f"{cx}+{h}", "Height")):
        arms += "\n[Geometry]\nNoLine = TRUE\n" + "".join(rows)
    m.part("Arms", arms)
    return m


SYMBOLS = [straight(), rounded(), flexible_road(), curve(), corner(), four_way(), three_way(), roundabout(), centre_line_pattern()]

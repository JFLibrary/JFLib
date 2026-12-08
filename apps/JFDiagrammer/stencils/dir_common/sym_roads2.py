# sym_roads2.py -- (JD48) SH-219 Straßen, second part: the thin road, the 45-degree curve, bridge and road break
# (openings that dock into a road), cloverleaf and diamond interchange.
#
# Bridge and road break are openings of the roads' kind (dcommon.opening, User.JFD_Opening 3, JFD_DockKind 2):
# dropped on a road they dock into it like a door into a wall and move with it; their Height becomes the road's
# width.  The interchanges are groups (stencils/README.md: surfaces of one shape are filled even-odd, so the roads,
# the ramps and the loops are parts of their own); the road on top crosses on a bridge (its edges drawn dark), the
# axis are the two roads, a connection point at the end of each arm.

from dcommon import (kw, road, junction, junction_user, opening, moveto, lineto, arcto, poly, seg, rect, PL, pS, n, more,
                     ROAD, DARK, LIGHT, DOCK_ROAD, ROAD_KW)

C45, S45 = 0.70711, 0.70711
B45 = 0.07612            # 1 - cos 22.5 degrees: the bow of a 45-degree arc per radius
B135 = 0.61732           # 1 - cos 67.5 degrees: the bow of a 135-degree arc per radius


def thin_road():
    return road("road_thin", "Map thin road",
                kw("Schmale Straße", "Thin road", "Carretera estrecha", "Strada stretta", "Route étroite"),
                kw("Schmale Straße oder Weg ohne Mittellinie; die Enden kleben an Kreuzungen und andere Straßen, der Name steht darüber.",
                   "Narrow road or lane without a centre line; its ends glue to junctions and other roads, the name stands above it.",
                   "Carretera estrecha o camino sin línea central; los extremos se pegan a cruces y carreteras, el nombre va encima.",
                   "Strada stretta o viottolo senza mezzeria; le estremità si incollano a incroci e strade, il nome sta sopra.",
                   "Route étroite ou chemin sans ligne médiane ; les extrémités se collent aux carrefours et routes, le nom au-dessus."),
                kw("Straße, schmal, Weg, Gasse, Feldweg", "road, narrow, lane, track, path", "carretera, estrecha, camino",
                   "strada, stretta, viottolo", "route, étroite, chemin"),
                "Schmale Straße (SH-219, JD48): wie Straße (abgerundet) mit 1,5 mm Breite, ohne Mittellinie, der Name über der Straße.",
                shape="round", width=1.5, centre=False, presets=((1, 0.04), (1.5, 0.06), (2.5, 0.1)), label_above=True)


def curve45(m, w_cell="Prop.Width"):
    """a 45-degree curve in a 2-D junction shape: the axis radius from the Height (the band's top at the top edge),
    the centre left of the box; the band, the axis and the points at both ends.  Width follows the Height."""
    h = f"{w_cell}*0.5"
    m.cell("Width", f"GUARD(Height*0.41421+{w_cell}*0.70711)")
    m.sections[-1] = m.sections[-1].rstrip("\n") + (f"\n# der Achsradius (das Band reicht bis zur Oberkante) und die Mitte des Bogens links\n"
                                                    f"R: Value = MAX(Height/{n(S45)}-{h},{h}*1.5)\n"
                                                    f"Cx: Value = -(User.R-{h})*{n(C45)}\n")
    r, cx = "User.R", "User.Cx"
    ro, ri = f"({r}+{h})", f"({r}-{h})"
    m.connections([(f"{cx}+{r}", "0", "0", "1"), (f"{cx}+{r}*{n(C45)}", f"{r}*{n(S45)}", n(S45), n(-C45))])
    m.geom([moveto(f"{cx}+{ro}", "0"), arcto(f"{cx}+{ro}*{n(C45)}", f"{ro}*{n(S45)}", f"{ro}*{n(B45)}"),
            lineto(f"{cx}+{ri}*{n(C45)}", f"{ri}*{n(S45)}"), arcto(f"{cx}+{ri}", "0", f"-{ri}*{n(B45)}"), lineto(f"{cx}+{ro}", "0")],
           noline=True, comment="das Band")
    m.geom([moveto(f"{cx}+{r}", "0"), arcto(f"{cx}+{r}*{n(C45)}", f"{r}*{n(S45)}", f"{r}*{n(B45)}")], nofill=True, noshow=True,
           comment="die Achse")


def curve_2():
    m = junction("curve_2", "Map curve 2",
                 kw("Kurve 2", "Curve 2", "Curva 2", "Curva 2", "Virage 2"),
                 kw("Kurve um 45 Grad; Straßen kleben an ihren Enden, die Breite folgt den Shape-Daten.",
                    "45-degree curve; roads glue to its ends, the width follows the shape data.",
                    "Curva de 45 grados; las carreteras se pegan a sus extremos.",
                    "Curva a 45 gradi; le strade si incollano alle sue estremità.",
                    "Virage à 45 degrés ; les routes se collent à ses extrémités."),
                 kw("Kurve, Bogen, 45 Grad, schräg", "curve, bend, 45 degrees, diagonal", "curva, 45 grados", "curva, 45 gradi",
                    "virage, 45 degrés"),
                 "Kurve 2 (SH-219, JD48): Achtelkreis von unten (nach oben) nach links oben (45 Grad); der Radius folgt der Höhe,\n"
                 "die Breite des Shapes ergibt sich daraus (GUARD), ein Verbindungspunkt an jedem Ende.", 10.5, 16)
    junction_user(m, 2)
    curve45(m)
    return m


def bridge():
    m = opening("bridge", "Map bridge",
                kw("Brücke", "Bridge", "Puente", "Ponte", "Pont"),
                kw("Brücke; auf eine Straße gezogen rastet sie ein und wandert mit ihr, die Breite folgt der Straße.",
                   "Bridge; dragged onto a road it snaps in and moves with it, its width follows the road.",
                   "Puente; arrastrado sobre una carretera encaja y se mueve con ella.",
                   "Ponte; trascinato su una strada si inserisce e si sposta con essa.",
                   "Pont ; glissé sur une route, il s'y insère et la suit."),
                more(kw("Brücke, Überführung, Fluss, Straße", "bridge, overpass, river, road", "puente, paso elevado, río",
                        "ponte, cavalcavia, fiume", "pont, passerelle, rivière"), ROAD_KW),
                "Brücke (SH-219, JD48): 1D-Öffnung der Straßen (JFD_Opening 3, JFD_DockKind 2): die Fahrbahn in der Straßenfarbe,\n"
                "an beiden Rändern ein dunkles Geländer mit schräg auslaufenden Enden (das Kartenzeichen der Brücke).",
                DOCK_ROAD, 10.0, 5.0)
    g, f = "0.6 mm*User.S", "1.2 mm*User.S"
    m.cells(FillForegnd=ROAD, FillBkgnd=ROAD, FillPattern="1", LineColor=DARK, LineWeight="1 pt", LinePattern="1", LineCap="0",
            TxtPinX="Width*0.5", TxtPinY=f"Height+{f}+0.5 mm*User.S", TxtWidth="MAX(Width,10 mm*User.S)", TxtHeight=pS(4),
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="0 mm", TxtAngle="IF(ABS(Angle)>90.5 deg,180 deg,0 deg)", VerticalAlign="2")
    m.chars([{"Size": "6 pt"}])
    m.geom(rect("0", f"-{g}", "Width", f"Height+{g}"), noline=True, comment="die Fahrbahn über die Brücke")
    m.geom([moveto(f"-{f}", f"Height+{g}+{f}"), lineto("0", f"Height+{g}"), lineto("Width", f"Height+{g}"),
            lineto(f"Width+{f}", f"Height+{g}+{f}"),
            moveto(f"-{f}", f"-{g}-{f}"), lineto("0", f"-{g}"), lineto("Width", f"-{g}"), lineto(f"Width+{f}", f"-{g}-{f}")],
           nofill=True, comment="die Geländer, die Enden schräg nach außen")
    return m


def road_break():
    m = opening("road_break", "Map road break",
                kw("Straßenunterbrechung", "Road break", "Interrupción de carretera", "Interruzione stradale", "Coupure de route"),
                kw("Unterbrechung: die Straße geht weiter, ist hier aber verkürzt gezeichnet; rastet in die Straße ein.",
                   "Break: the road goes on but is drawn shortened here; snaps into the road.",
                   "Interrupción: la carretera sigue pero aquí se dibuja acortada; encaja en la carretera.",
                   "Interruzione: la strada prosegue ma qui è disegnata accorciata; si inserisce nella strada.",
                   "Coupure : la route continue mais est dessinée raccourcie ici ; s'insère dans la route."),
                more(kw("Unterbrechung, Bruch, verkürzt, Straße", "break, interruption, shortened, road", "interrupción, corte, carretera",
                        "interruzione, strada", "coupure, interruption, route"), ROAD_KW),
                "Straßenunterbrechung (SH-219, JD48): 1D-Öffnung der Straßen: ein heller schräger Streifen quer über die Straße\n"
                "zwischen zwei dunklen Bruchlinien (//), etwas über die Ränder hinaus.", DOCK_ROAD, 3.0, 5.0)
    g = "0.8 mm*User.S"
    m.cells(FillForegnd=LIGHT, FillBkgnd=LIGHT, FillPattern="1", LineColor=DARK, LineWeight="0.75 pt", LinePattern="1")
    m.geom(poly([("0", f"-{g}"), ("Width*0.55", f"-{g}"), ("Width", f"Height+{g}"), ("Width*0.45", f"Height+{g}")]), noline=True,
           comment="der helle Streifen")
    m.geom(seg("0", f"-{g}", "Width*0.45", f"Height+{g}") + seg("Width*0.55", f"-{g}", "Width", f"Height+{g}"), nofill=True,
           comment="die Bruchlinien")
    return m


def _fill_part(name, sections, color=ROAD):
    s = f"\n[Shape]\nFillForegnd = {color}\nFillBkgnd = {color}\nFillPattern = 1\nLinePattern = 0\n"
    for rows in sections:
        s += "\n[Geometry]\nNoLine = TRUE\n" + "".join(rows)
    return name, s


def _edges_part(rows):
    """the dark edges of the road on top where it crosses (a bridge)"""
    s = f"\n[Shape]\nLineColor = {DARK}\nLineWeight = 1 pt\nLinePattern = 1\nFillPattern = 0\n\n[Geometry]\nNoFill = TRUE\n" + "".join(rows)
    return "Edges", s


def _interchange_axis(m):
    cx, cy = "Width*0.5", "Height*0.5"
    m.connections([("0", cy, "1", "0"), ("Width", cy, "-1", "0"), (cx, "0", "0", "1"), (cx, "Height", "0", "-1")])
    m.geom(seg("0", cy, "Width", cy) + seg(cx, "0", cx, "Height"), nofill=True, noshow=True, comment="die Achse: die beiden Straßen")


def cloverleaf():
    m = junction("cloverleaf", "Map cloverleaf interchange",
                 kw("Kleeblatt", "Cloverleaf interchange", "Trébol", "Quadrifoglio", "Échangeur en trèfle"),
                 kw("Autobahnkreuz als Kleeblatt: zwei Straßen kreuzen auf einer Brücke, vier Schleifen verbinden sie; Straßen kleben an den Armen.",
                    "Cloverleaf interchange: two roads cross on a bridge, four loops link them; roads glue to the arms.",
                    "Enlace en trébol: dos carreteras se cruzan en un puente, cuatro lazos las unen.",
                    "Svincolo a quadrifoglio: due strade si incrociano su un ponte, quattro anse le collegano.",
                    "Échangeur en trèfle : deux routes se croisent sur un pont, quatre boucles les relient."),
                 kw("Kleeblatt, Autobahnkreuz, Anschlussstelle, Autobahn", "cloverleaf, interchange, motorway junction, highway",
                    "trébol, enlace, autopista", "quadrifoglio, svincolo, autostrada", "trèfle, échangeur, autoroute"),
                 "Kleeblatt (SH-219, JD48): Gruppe: die waagerechte Straße unten, vier Schleifen (je 270 Grad, eigene Teile, weil sie\n"
                 "sich auf den Straßen überlagern), die senkrechte Straße darüber mit dunklen Brückenrändern; Schleifenbreite 60 %.",
                 50, 50)
    m.cells(LockAspect="1", SelectMode="0", DisplayMode="1")
    junction_user(m, 1)
    m.sections[-1] = m.sections[-1].rstrip("\n") + ("\n# der Achsradius der Schleifen und ihre halbe Breite\n"
                                                    "D: Value = Width*0.17\nHr: Value = Prop.Width*0.3\n")
    _interchange_axis(m)
    cx, cy, h = "Width*0.5", "Height*0.5", "Sheet.1!Prop.Width*0.5"
    m.part(*_fill_part("Under", [rect("0", f"{cy}-{h}", "Width", f"{cy}+{h}")]))
    d, hr = "Sheet.1!User.D", "Sheet.1!User.Hr"
    for i, (sx, sy) in enumerate(((1, 1), (-1, 1), (-1, -1), (1, -1))):
        # the loop about (cx + sx d, cy + sy d): from the point on the horizontal road round the outside to the point on
        # the vertical one (270 degrees, the quarter towards the crossing left open)
        ox, oy = f"({cx}{'+' if sx > 0 else '-'}{d})", f"({cy}{'+' if sy > 0 else '-'}{d})"

        def P(r, ax, ay):
            return (f"{ox}+({r})*{n(ax)}", f"{oy}+({r})*{n(ay)}")
        ro, ri = f"{d}+{hr}", f"{d}-{hr}"
        a0, am, a1 = (0, -sy), (sx * C45, sy * S45), (-sx, 0)        # start, middle, end directions from the centre
        bow = "-" if sx * sy < 0 else ""
        rows = [moveto(*P(ro, *a0)), arcto(*P(ro, *am), f"{bow}({ro})*{n(B135)}"), arcto(*P(ro, *a1), f"{bow}({ro})*{n(B135)}"),
                lineto(*P(ri, *a1)), arcto(*P(ri, *am), f"{'' if bow else '-'}({ri})*{n(B135)}"),
                arcto(*P(ri, *a0), f"{'' if bow else '-'}({ri})*{n(B135)}"), lineto(*P(ro, *a0))]
        m.part(*_fill_part(f"Loop{i + 1}", [rows]))
    m.part(*_fill_part("Over", [rect(f"{cx}-{h}", "0", f"{cx}+{h}", "Height")]))
    e = f"{h}+0.6 mm*Sheet.1!User.S"
    m.part(*_edges_part(seg(f"{cx}-{e}", f"{cy}-{h}-2 mm*Sheet.1!User.S", f"{cx}-{e}", f"{cy}+{h}+2 mm*Sheet.1!User.S")
                        + seg(f"{cx}+{e}", f"{cy}-{h}-2 mm*Sheet.1!User.S", f"{cx}+{e}", f"{cy}+{h}+2 mm*Sheet.1!User.S")))
    return m


def diamond():
    m = junction("diamond", "Map diamond interchange",
                 kw("Raute", "Diamond interchange", "Enlace en diamante", "Svincolo a diamante", "Échangeur en losange"),
                 kw("Anschlussstelle als Raute: eine Straße kreuzt die Autobahn auf einer Brücke, vier schräge Rampen verbinden sie.",
                    "Diamond interchange: a road crosses the motorway on a bridge, four slanting ramps link them.",
                    "Enlace en diamante: una carretera cruza la autopista en un puente, cuatro rampas las unen.",
                    "Svincolo a diamante: una strada attraversa l'autostrada su un ponte, quattro rampe le collegano.",
                    "Échangeur en losange : une route franchit l'autoroute sur un pont, quatre bretelles les relient."),
                 kw("Raute, Anschlussstelle, Autobahn, Auffahrt, Abfahrt", "diamond, interchange, motorway, ramp, exit",
                    "diamante, enlace, autopista, rampa", "diamante, svincolo, autostrada, rampa", "losange, échangeur, autoroute, bretelle"),
                 "Raute (SH-219, JD48): Gruppe: die Autobahn senkrecht unten, vier schräge Rampen (ein Teil, sie berühren sich nicht),\n"
                 "die Querstraße darüber mit dunklen Brückenrändern; Rampenbreite 60 %.", 40, 40, width=6.0, presets=((4, 0.16), (6, 0.24), (9, 0.36)))
    m.cells(LockAspect="1", SelectMode="0", DisplayMode="1")
    junction_user(m, 1)
    # the ramp of the upper right quadrant from the motorway's edge (A) to the crossing road's edge (B), relative to the
    # middle; its half width Hr, the normal N (unit times Hr) of the band
    m.sections[-1] = m.sections[-1].rstrip("\n") + (
        "\n# die Rampe oben rechts von der Autobahn (A) zur Querstraße (B), bezogen auf die Mitte; N: Normale mal halbe Breite\n"
        "Hr: Value = Prop.Width*0.3\nAx: Value = Prop.Width*0.5-User.Hr\nAy: Value = Height*0.42\n"
        "Bx: Value = Width*0.3\nBy: Value = Prop.Width*0.5-User.Hr\n"
        "L: Value = MAX(SQRT((User.Bx-User.Ax)^2+(User.By-User.Ay)^2),0.01 mm)\n"
        "Nx: Value = (User.Ay-User.By)/User.L*User.Hr\nNy: Value = (User.Bx-User.Ax)/User.L*User.Hr\n")
    _interchange_axis(m)
    cx, cy, h = "Width*0.5", "Height*0.5", "Sheet.1!Prop.Width*0.5"
    m.part(*_fill_part("Under", [rect(f"{cx}-{h}", "0", f"{cx}+{h}", "Height")]))
    U = "Sheet.1!User."
    ramps = []
    for sx, sy in ((1, 1), (-1, 1), (-1, -1), (1, -1)):
        def P(x, y, k):
            px = f"{cx}{'+' if sx > 0 else '-'}({U}{x}{'+' if k > 0 else '-'}{U}Nx)"
            py = f"{cy}{'+' if sy > 0 else '-'}({U}{y}{'+' if k > 0 else '-'}{U}Ny)"
            return px, py
        ramps.append(poly([P("Ax", "Ay", 1), P("Bx", "By", 1), P("Bx", "By", -1), P("Ax", "Ay", -1)]))
    m.part(*_fill_part("Ramps", ramps))
    m.part(*_fill_part("Over", [rect("0", f"{cy}-{h}", "Width", f"{cy}+{h}")]))
    e = f"{h}+0.6 mm*Sheet.1!User.S"
    m.part(*_edges_part(seg(f"{cx}-{h}-2 mm*Sheet.1!User.S", f"{cy}-{e}", f"{cx}+{h}+2 mm*Sheet.1!User.S", f"{cy}-{e}")
                        + seg(f"{cx}-{h}-2 mm*Sheet.1!User.S", f"{cy}+{e}", f"{cx}+{h}+2 mm*Sheet.1!User.S", f"{cy}+{e}")))
    return m


SYMBOLS = [bridge(), curve_2(), cloverleaf(), diamond(), road_break(), thin_road()]

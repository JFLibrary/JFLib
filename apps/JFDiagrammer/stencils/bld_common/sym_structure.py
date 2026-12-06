# sym_structure.py -- (JD45) SH-212 Wände, Rohbau und Tragwerk, first part (the probe sheet): the walls,
# doors and windows of JD31 (make_walls.py) as copies with the categories of the door and window
# schedules, the outer wall, further doors after DIN 1356-1, columns, a beam and an axis of the grid.
#
# Doors and windows are 1-D shapes across the opening that snap into walls (User.JFD_Opening, JD31's
# model in make_walls.py and diagram_core::plan): they cover the wall in the opening (light colour, no
# outline), draw their jambs and their own mark.  Everything in real size on master pages at 1:50.

import make_walls as MW
from common import (Master, LANGS, q, n, moveto, lineto, arcto, earcto, ellipse, rect, poly, seg, W, H, LIGHT, DARK,
                    kw, RL, pS, add_user, copy_of, prop, props, S_CELL)

NOTE = "Kopie aus make_walls.py (JD31) für SH-212, mit der Kategorie für Türen- und Fensterplan (JD45)."


def categorised(m, cat):
    add_user(m, [("msvShapeCategories", q(cat), None, "Türen- und Fensterplan zählen die Shapes dieser Kategorie (legend.rs, lists)")])
    return m


def outer_wall():
    m = Master("outer_wall", "Exterior wall",
               kw("Außenwand", "Exterior wall", "Muro exterior", "Muro esterno", "Mur extérieur"),
               kw("Außenwand auf ihrer Achse, 36,5 cm dick. Ziehen Sie die Enden an die Enden anderer Wände; Türen und Fenster rasten ein.",
                  "Exterior wall on its axis, 36.5 cm thick. Drag the ends onto the ends of other walls; doors and windows snap in.",
                  "Muro exterior sobre su eje, de 36,5 cm. Arrastre los extremos a los de otros muros; puertas y ventanas encajan.",
                  "Muro esterno sul suo asse, spesso 36,5 cm. Trascina le estremità su quelle di altri muri; porte e finestre si inseriscono.",
                  "Mur extérieur sur son axe, épais de 36,5 cm. Faites glisser les extrémités sur celles d'autres murs ; portes et fenêtres s'insèrent."),
               kw("Außenwand, Wand, Mauerwerk, Fassade, Grundriss, Rohbau, DIN 1356", "exterior wall, outer wall, wall, masonry, facade, floor plan",
                  "muro exterior, fachada, muro, mampostería, plano", "muro esterno, facciata, muro, muratura, pianta",
                  "mur extérieur, façade, mur, maçonnerie, plan"),
               comment="Außenwand (SH-212): die Wand aus make_walls.py mit 36,5 cm Dicke (US 14 in); gleiche Achse, gleiche Darstellungen.",
               scale="1:50")
    m.cells(BeginX=("120 mm", "6 in"), BeginY=("300 mm", "12 in"), EndX=("4120 mm", "162 in"), EndY=("300 mm", "12 in"))
    m.cell("Height", MW.T)
    MW.wall_cells(m)
    m.user([("JFD_WallThickness", "Prop.Thickness", None, "die Dicke (diagram_core::plan)"), ("JFD_WallAxis", "2", None, "Geometry2 ist die Achse"),
            MW.mode_user()])
    MW.display_props(m, thickness=("365 mm", "14 in"))
    m.connections([("0", "Height*0.5"), ("Width", "Height*0.5"),
                   ("-Height*0.5", "0"), ("-Height*0.5", "Height"), ("Width+Height*0.5", "0"), ("Width+Height*0.5", "Height")])
    m.geom(rect("-Height*0.5", "0", "Width+Height*0.5", "Height"), noline="User.Mode=0", comment="die Wand")
    m.geom(seg("0", "Height*0.5", "Width", "Height*0.5"), nofill=True, noshow=True, comment="die Achse")
    return m


def opening(file, name_u, names, prompts, keywords, comment, width_mm, kind=1):
    """a 1-D opening of JD31's model (make_walls.opening_base) with the category of its schedule"""
    m = Master(file, name_u, names, prompts, keywords, comment=comment, scale="1:50")
    MW.opening_base(m, kind, (width_mm, round(width_mm / 25.4)), "1 Tür, 2 Fenster, 3 Öffnung (diagram_core::plan)")
    add_user(m, [("msvShapeCategories", q("Door" if kind == 1 else "Window"), None, "für Türen- und Fensterplan")])
    return m


def jambs(m, comment="Laibungen"):
    m.geom(rect("0", "0", "Width", "Height"), noline=True, comment="deckt die Wand in der Öffnung ab")
    m.geom(seg("0", "0", "0", "Height") + seg("Width", "0", "Width", "Height"), nofill=True, comment=comment)


def revolving_door():
    m = opening("revolving_door", "Revolving door",
                kw("Karusselltür", "Revolving door", "Puerta giratoria", "Porta girevole", "Porte tambour"),
                kw("Karusselltür (Drehtür) nach DIN 1356; rastet in eine Wand ein: Trommel und vier Flügel.",
                   "Revolving door after DIN 1356; snaps into a wall: drum and four wings.",
                   "Puerta giratoria según DIN 1356; encaja en un muro: tambor y cuatro hojas.",
                   "Porta girevole secondo DIN 1356; si inserisce in un muro: tamburo e quattro ante.",
                   "Porte tambour selon DIN 1356 ; s'insère dans un mur : tambour et quatre vantaux."),
                kw("Karusselltür, Drehtür, Eingang, Tür, Grundriss", "revolving door, carousel door, entrance, door, floor plan",
                   "puerta giratoria, entrada, puerta, plano", "porta girevole, ingresso, porta, pianta", "porte tambour, porte tournante, entrée, porte, plan"),
                "Karusselltür (SH-212): 1D quer über die Öffnung; die Trommel ein Kreis mit dem Durchmesser der Öffnung um die Mitte\n"
                "der Wand, die vier Flügel unter 45°, die Trommelwand als zwei Bögen (Deutung von DIN 1356-1: Drehtür).", 2000)
    jambs(m)
    r = "Width*0.5"
    m.geom([ellipse("Width*0.5", "Height*0.5", r, r)], nofill=True, comment="Trommel")
    d = f"{r}*0.70711"
    m.geom(seg(f"Width*0.5-{d}", f"Height*0.5-{d}", f"Width*0.5+{d}", f"Height*0.5+{d}")
           + seg(f"Width*0.5-{d}", f"Height*0.5+{d}", f"Width*0.5+{d}", f"Height*0.5-{d}"), nofill=True, comment="vier Flügel")
    return m


def sliding_door():
    m = opening("sliding_door", "Sliding door",
                kw("Schiebetür", "Sliding door", "Puerta corredera", "Porta scorrevole", "Porte coulissante"),
                kw("Schiebetür vor der Wand nach DIN 1356; rastet in eine Wand ein. Der Pfeil zeigt die Schieberichtung.",
                   "Sliding door in front of the wall after DIN 1356; snaps into a wall. The arrow shows the direction.",
                   "Puerta corredera delante del muro según DIN 1356; encaja en un muro. La flecha indica el sentido.",
                   "Porta scorrevole davanti al muro secondo DIN 1356; si inserisce in un muro. La freccia indica il verso.",
                   "Porte coulissante devant le mur selon DIN 1356 ; s'insère dans un mur. La flèche montre le sens."),
                kw("Schiebetür, Tür, Laufschiene, Grundriss", "sliding door, door, track, floor plan", "puerta corredera, puerta, riel, plano",
                   "porta scorrevole, porta, binario, pianta", "porte coulissante, porte, rail, plan"),
                "Schiebetür (SH-212): 1D quer über die Öffnung; das Türblatt (4 cm) vor der Wandfläche, halb über die Öffnung\n"
                "geschoben, und ein Pfeil in Schieberichtung in Papiergröße.", 1010)
    add_user(m, [S_CELL, ("L", "40 mm", "1.5 in", "Dicke des Türblatts")])
    jambs(m)
    m.geom(rect("Width*0.45", "Height", "Width*1.45", "Height+User.L"), nofill=True, comment="Türblatt vor der Wand")
    a = "1.2 mm*User.S"
    m.geom([moveto("Width*0.15", "Height+User.L*2+1 mm*User.S"), lineto("Width*0.4", "Height+User.L*2+1 mm*User.S"),
            moveto(f"Width*0.4-{a}", f"Height+User.L*2+1 mm*User.S+{a}*0.5"), lineto("Width*0.4", "Height+User.L*2+1 mm*User.S"),
            lineto(f"Width*0.4-{a}", f"Height+User.L*2+1 mm*User.S-{a}*0.5")], nofill=True, comment="Pfeil (Schieberichtung)")
    return m


def folding_door():
    m = opening("folding_door", "Folding door",
                kw("Falttür", "Folding door", "Puerta plegable", "Porta a soffietto", "Porte accordéon"),
                kw("Falttür nach DIN 1356; rastet in eine Wand ein: vier Paneele im Zickzack.",
                   "Folding door after DIN 1356; snaps into a wall: four panels in a zigzag.",
                   "Puerta plegable según DIN 1356; encaja en un muro: cuatro paneles en zigzag.",
                   "Porta a soffietto secondo DIN 1356; si inserisce in un muro: quattro pannelli a zigzag.",
                   "Porte accordéon selon DIN 1356 ; s'insère dans un mur : quatre panneaux en zigzag."),
                kw("Falttür, Harmonikatür, Tür, Grundriss", "folding door, bifold door, door, floor plan", "puerta plegable, puerta, plano",
                   "porta a soffietto, porta pieghevole, porta, pianta", "porte accordéon, porte pliante, porte, plan"),
                "Falttür (SH-212): 1D quer über die Öffnung; vier Paneele im Zickzack zur Aufschlagseite, halb gefaltet.", 1010)
    jambs(m)
    z = [("0", "Height"), ("Width*0.25", "Height+Width*0.18"), ("Width*0.5", "Height"), ("Width*0.75", "Height+Width*0.18"),
         ("Width", "Height")]
    m.geom([moveto(*z[0])] + [lineto(*p) for p in z[1:]], nofill=True, comment="vier Paneele")
    return m


def column(round_):
    names = (kw("Runde Stütze", "Round column", "Columna redonda", "Colonna rotonda", "Poteau rond") if round_ else
             kw("Rechteckige Stütze", "Rectangular column", "Columna rectangular", "Colonna rettangolare", "Poteau rectangulaire"))
    m = Master("column_round" if round_ else "column_rect", "Round column" if round_ else "Rectangular column", names,
               kw(f"{names['de']} im Grundriss, geschnitten und gefüllt wie die Wände (DIN 1356-1); Darstellung im Kontextmenü.",
                  f"{names['en']} in the floor plan, cut and filled like the walls (DIN 1356-1); display in the context menu.",
                  f"{names['es']} en planta, cortada y rellena como los muros (DIN 1356-1).",
                  f"{names['it']} in pianta, sezionata e piena come i muri (DIN 1356-1).",
                  f"{names['fr']} en plan, coupé et plein comme les murs (DIN 1356-1)."),
               kw("Stütze, Säule, Pfeiler, Tragwerk, Stahlbeton, Grundriss", "column, pillar, post, structure, reinforced concrete, floor plan",
                  "columna, pilar, estructura, hormigón armado, plano", "colonna, pilastro, struttura, cemento armato, pianta",
                  "poteau, colonne, structure, béton armé, plan"),
               comment=f"{names['de']} (SH-212): geschnitten wie die Wände (gefüllt, schraffiert, Umriss), Achskreuz durch die\n"
                       "Mitte in Papiergröße über den Rand hinaus (Achse des Rasters).",
               scale="1:50")
    size = 300 if round_ else 300
    m.cells(Width=RL(size), Height=RL(size))
    MW.wall_cells(m)
    m.user([MW.mode_user()])
    display_only(m)
    m.connections([("Width*0.5", "Height*0.5"), ("0", "Height*0.5"), ("Width", "Height*0.5"), ("Width*0.5", "0"), ("Width*0.5", "Height")])
    if round_:
        m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")], noline="User.Mode=0", comment="Stütze")
    else:
        m.geom(rect("0", "0", "Width", "Height"), noline="User.Mode=0", comment="Stütze")
    return m


def display_only(m):
    """the wall's display (filled, hatched, outline) in the shape data and the context menu, without a thickness"""
    d = MW.DISPLAY
    props(m, [prop("Display", 1, d["label"], d["prompt"], value="INDEX(0,Prop.Display.Format)",
                   fmt={l: ";".join(d["items"][l]) for l in LANGS})])
    rows = [{"name": "Display", "menu": d["label"], "action": "0"}]
    for k in range(3):
        rows.append({"name": f"Display{k}", "action": f'SETF(GETREF(Prop.Display),"INDEX({k},Prop.Display.Format)")',
                     "checked": f"User.Mode={k}", "flyout": True, "menu": {l: d["items"][l][k] for l in LANGS}})
    m.actions(rows)


def beam():
    m = Master("beam", "Beam",
               kw("Unterzug", "Beam", "Viga", "Trave", "Poutre"),
               kw("Unterzug (Trägerbalken) über der Schnittebene, gestrichelt nach DIN 1356-1; der Text nennt Breite und Höhe.",
                  "Beam above the section plane, dashed after DIN 1356-1; the text gives width and depth.",
                  "Viga sobre el plano de corte, discontinua según DIN 1356-1; el texto indica ancho y canto.",
                  "Trave sopra il piano di sezione, tratteggiata secondo DIN 1356-1; il testo indica larghezza e altezza.",
                  "Poutre au-dessus du plan de coupe, en tirets selon DIN 1356-1 ; le texte indique largeur et hauteur."),
               kw("Unterzug, Träger, Balken, Tragwerk, Decke, Grundriss", "beam, girder, downstand beam, structure, ceiling, floor plan",
                  "viga, jácena, estructura, forjado, plano", "trave, travatura, struttura, solaio, pianta", "poutre, retombée, structure, plancher, plan"),
               comment="Unterzug (SH-212): 1D auf der Achse des Balkens, Height = Breite (Prop.Width); die beiden Kanten gestrichelt\n"
                       "(über der Schnittebene, Deutung von DIN 1356-1), der Text „UZ b/h“ in cm aus den Shape-Daten.",
               text=kw("UZ {fld 0}/{fld 1}", "B {fld 0}/{fld 1}", "V {fld 0}/{fld 1}", "T {fld 0}/{fld 1}", "P {fld 0}/{fld 1}"),
               scale="1:50", line_style="Connector", fill_style="Normal", text_style="Normal")
    m.cells(BeginX=("120 mm", "6 in"), BeginY=("400 mm", "16 in"), EndX=("5120 mm", "198 in"), EndY=("400 mm", "16 in"))
    m.cells(Height="GUARD(Prop.Width)", LinePattern="2", QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100",
            QuickStyleFillMatrix="100", QuickStyleFontMatrix="1", TxtAngle="0 deg")
    props(m, [prop("Width", 2, kw("Breite", "Width", "Ancho", "Larghezza", "Largeur"),
                   kw("Breite des Unterzugs", "Width of the beam", "Ancho de la viga", "Larghezza della trave", "Largeur de la poutre"),
                   value="300 mm", value_us="12 in", fmt=q("0 u")),
              prop("Depth", 2, kw("Höhe", "Depth", "Canto", "Altezza", "Hauteur"),
                   kw("Höhe des Unterzugs", "Depth of the beam", "Canto de la viga", "Altezza della trave", "Hauteur de la poutre"),
                   value="500 mm", value_us="20 in", fmt=q("0 u"))])
    m.fields([{"value": "Prop.Width", "unit": "cm", "unit_us": "in", "type": 2, "format": q("0")},
              {"value": "Prop.Depth", "unit": "cm", "unit_us": "in", "type": 2, "format": q("0")}])
    m.geom(seg("0", "0", "Width", "0") + seg("0", "Height", "Width", "Height"), nofill=True, comment="Kanten")
    return m


def grid_line():
    m = Master("grid_line", "Grid line",
               kw("Rasterachse", "Grid line", "Eje de replanteo", "Asse di riferimento", "Axe de trame"),
               kw("Achse des Tragwerkrasters: strichpunktierte Linie mit der Achsbezeichnung im Kreis am Anfang (Text eingeben: A, B, 1, 2 …).",
                  "Axis of the structural grid: dash-dot line with the axis label in a circle at its start (type A, B, 1, 2 …).",
                  "Eje de la retícula estructural: línea de trazo y punto con la etiqueta en un círculo (escriba A, B, 1, 2…).",
                  "Asse della maglia strutturale: linea tratto-punto con l'etichetta in un cerchio (scrivere A, B, 1, 2…).",
                  "Axe de la trame structurelle : ligne mixte avec le repère dans un cercle (tapez A, B, 1, 2…)."),
               kw("Rasterachse, Achse, Achsraster, Tragwerk, Rohbau", "grid line, axis, structural grid, column grid", "eje, retícula, estructura",
                  "asse, maglia strutturale, griglia", "axe, trame, quadrillage, structure"),
               comment="Rasterachse (SH-212): 1D, die Achse strichpunktiert, am Anfang ein Kreis (8 mm Papier) mit der Bezeichnung\n"
                       "als Text des Shapes (aufrecht beim Drehen); Länge in echter Größe.",
               text=kw("A", "A", "A", "A", "A"), scale="1:50", line_style="Connector", fill_style="Normal", text_style="Normal")
    m.cells(BeginX=("120 mm", "6 in"), BeginY=("300 mm", "12 in"), EndX=("8120 mm", "318 in"), EndY=("300 mm", "12 in"))
    m.cells(Height="0 mm", LinePattern="4", QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100",
            QuickStyleFillMatrix="100", QuickStyleFontMatrix="1", TxtPinX="-User.R", TxtPinY="Height*0.5", TxtWidth="User.R*2",
            TxtHeight="User.R*2", TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", TxtAngle="-Angle", SelectMode="0")
    m.user([S_CELL, ("R", "4 mm*User.S", "0.16 in*User.S", "Radius des Kreises auf dem Papier")])
    m.chars([{"Size": "10 pt", "Style": "1"}])
    m.geom([moveto("0", "Height*0.5"), lineto("Width", "Height*0.5")], nofill=True, comment="die Achse (strichpunktiert)")
    # the circle as a part: drawn solid, filled light, under the shape's text
    t = {"PinX": "GUARD(-Sheet.1!User.R)", "PinY": "GUARD(Sheet.1!Height*0.5)", "Width": "GUARD(Sheet.1!User.R*2)",
         "Height": "GUARD(Sheet.1!User.R*2)", "LocPinX": "GUARD(Width*0.5)", "LocPinY": "GUARD(Height*0.5)"}
    m.part("Bubble", "\n[Shape]\n" + "".join(f"{k} = {v}\n" for k, v in t.items())
           + f"LinePattern = 1\nFillForegnd = {LIGHT}\nFillPattern = 1\n\n[Geometry]\n"
           + ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5"))
    return m


def probe():
    """the probe sheet's part of SH-212"""
    # the quick shapes first: wall, door, window, exterior wall
    return [copy_of(MW.wall(), "Kopie aus make_walls.py (JD31) für SH-212 (JD45)."), categorised(copy_of(MW.door(), NOTE), "Door"),
            categorised(copy_of(MW.window(), NOTE), "Window"), outer_wall(), revolving_door(), sliding_door(), folding_door(), column(False),
            column(True), beam(), grid_line()]


SYMBOLS = probe()

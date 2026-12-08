#!/usr/bin/env python3
# make_walls.py -- (JD31) writes the stencil stencils/walls (SH-213 Wände, Türen und Fenster; DIN
# 1356-1, ISO 7519).  Deterministic; run it after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_walls.py
#
# The model (stencils/README.md, "Pläne und Grundrisse"):
#
# - A wall is a 1-D shape on its axis (Begin and End are the axis' ends, Height is the thickness,
#   Prop.Thickness).  It is drawn half its thickness longer at both ends, so walls whose ends meet on
#   the axis close their corner, and filled without an outline (the design's dark colour, the
#   blackened section of DIN 1356-1); hatched and outlined are a choice in the shape data and the
#   context menu.  Connection points: the axis' ends (other walls glue there), the four corners of the
#   faces (dimensions glue there).
# - A room is a 2-D shape: Width and Height are its axis rectangle, the walls are drawn around it
#   half their thickness out and in; its text names it and shows the floor area inside the walls.
# - Walls and rooms tell the app where their axis runs: User.JFD_WallAxis is the number of a
#   Geometry section that is not shown (Geometry2 ...), User.JFD_WallThickness the thickness.
# - Doors, windows and openings are 1-D shapes across the opening: Begin and End lie on the wall's
#   axis, Height is the wall's thickness.  Dropped or moved onto a wall, the app glues both ends to
#   connection points it adds on the axis (diagram_core::plan, Visio's static glue PAR(PNT(...))) and
#   sets Height = GUARD(Sheet.N!User.JFD_WallThickness): they move and turn with the wall, in
#   JFDiagrammer as in Visio.  They cover the wall in the opening (filled in the design's light
#   colour, no outline) and draw jambs, the leaf with its swing (DIN 1356-1) or the glass.
#   User.JFD_Opening marks them (1 door, 2 window, 3 opening).
# - Sizes in drawing units at 1:50 (the master pages' scale; metric mm, US inches at the same
#   scale): a page of another scale within Visio's range of eight takes them in real size.

from plans_common import (Master, write_stencil, LANGS, q, n, moveto, lineto, earcto, arcto, rect, seg, poly,
                          DARK, LIGHT)

GEN = "make_walls.py"
FOLDER = "walls"

T = "User.JFD_WallThickness"
WALL_FILL = 'THEMEGUARD(IF(User.Mode=2,THEMEVAL("Light"),THEMEVAL("Dark")))'

DISPLAY = {
    "label": {"de": "Darstellung", "en": "Display", "es": "Representación", "it": "Rappresentazione", "fr": "Représentation"},
    "prompt": {"de": "Wie die Wand gezeichnet wird: gefüllt, schraffiert oder als Umriss",
               "en": "How the wall is drawn: filled, hatched or as an outline",
               "es": "Cómo se dibuja el muro: relleno, rayado o como contorno",
               "it": "Come viene disegnato il muro: pieno, tratteggiato o come contorno",
               "fr": "Comment le mur est dessiné : plein, hachuré ou en contour"},
    "items": {"de": ["Gefüllt", "Schraffiert", "Umriss"], "en": ["Filled", "Hatched", "Outline"],
              "es": ["Relleno", "Rayado", "Contorno"], "it": ["Pieno", "Tratteggiato", "Contorno"],
              "fr": ["Plein", "Hachuré", "Contour"]},
}

THICK = {
    "label": {"de": "Wanddicke", "en": "Wall thickness", "es": "Espesor del muro", "it": "Spessore del muro", "fr": "Épaisseur du mur"},
    "prompt": {"de": "Dicke der Wand", "en": "Thickness of the wall", "es": "Espesor del muro", "it": "Spessore del muro",
               "fr": "Épaisseur du mur"},
}


def display_props(m, thickness=("240 mm", "6 in")):
    m.props([
        {"name": "Thickness", "label": THICK["label"], "prompt": THICK["prompt"], "type": 2,
         "format": q("0 u"), "format_us": q("0.## u"), "value": thickness[0], "value_us": thickness[1]},
        {"name": "Display", "label": DISPLAY["label"], "prompt": DISPLAY["prompt"], "type": 1,
         "format": {l: ";".join(DISPLAY["items"][l]) for l in LANGS}, "value": "INDEX(0,Prop.Display.Format)"},
    ])
    rows = [{"name": "Display", "menu": DISPLAY["label"], "action": "0"}]
    for k in range(3):
        rows.append({"name": f"Display{k}", "action": f'SETF(GETREF(Prop.Display),"INDEX({k},Prop.Display.Format)")',
                     "checked": f"User.Mode={k}", "flyout": True, "menu": {l: DISPLAY["items"][l][k] for l in LANGS}})
    m.actions(rows)


def wall_cells(m):
    """fill and line of a wall shape after its mode (User.Mode)"""
    m.cell("FillForegnd", WALL_FILL)
    m.cell("FillBkgnd", LIGHT)
    m.cell("FillPattern", "IF(User.Mode=1,2,1)")
    m.cell("ShdwPattern", "0")


def mode_user():
    return ("Mode", "MAX(0,LOOKUP(Prop.Display,Prop.Display.Format))", None,
            "0 gefüllt, 1 schraffiert, 2 Umriss (Prop.Display, in der Sprache der Liste)")


# ------------------------------------------------------------------------------- the masters

def wall():
    m = Master("wall", "Wall",
               {"de": "Wand", "en": "Wall", "es": "Muro", "it": "Muro", "fr": "Mur"},
               {"de": "Wand auf ihrer Achse. Ziehen Sie die Enden an die Enden anderer Wände; Türen und Fenster rasten in die Wand ein.",
                "en": "Wall on its axis. Drag the ends onto the ends of other walls; doors and windows snap into the wall.",
                "es": "Muro sobre su eje. Arrastre los extremos a los extremos de otros muros; puertas y ventanas encajan en el muro.",
                "it": "Muro sul suo asse. Trascina le estremità sulle estremità di altri muri; porte e finestre si inseriscono nel muro.",
                "fr": "Mur sur son axe. Faites glisser les extrémités sur celles d'autres murs ; portes et fenêtres s'insèrent dans le mur."},
               {"de": "Wand, Mauer, Grundriss, Bauplan, Wanddicke, Achse, DIN 1356",
                "en": "wall, floor plan, building plan, thickness, axis, partition",
                "es": "muro, pared, plano de planta, plano, espesor, eje",
                "it": "muro, parete, pianta, progetto, spessore, asse",
                "fr": "mur, cloison, plan, plan de masse, épaisseur, axe"},
               comment="Wand (SH-213): 1D auf der Achse, Height = Wanddicke, gezeichnet eine halbe Dicke länger an\n"
                       "beiden Enden (Ecken schließen sich), gefüllt ohne Umriss; Achse als Geometry2 ohne Anzeige.",
               scale="1:50")
    m.cells(BeginX=("120 mm", "6 in"), BeginY=("200 mm", "8 in"), EndX=("3120 mm", "126 in"), EndY=("200 mm", "8 in"))
    m.cell("Height", T)
    wall_cells(m)
    m.user([("JFD_WallThickness", "Prop.Thickness", None, "die Dicke (diagram_core::plan, Türen und Fenster lesen sie)"),
            ("JFD_WallAxis", "2", None, "Geometry2 ist die Achse"),
            mode_user()])
    display_props(m)
    m.connections([("0", "Height*0.5"), ("Width", "Height*0.5"),
                   ("-Height*0.5", "0"), ("-Height*0.5", "Height"), ("Width+Height*0.5", "0"), ("Width+Height*0.5", "Height")])
    m.geom(rect("-Height*0.5", "0", "Width+Height*0.5", "Height"), noline="User.Mode=0", comment="die Wand")
    m.geom(seg("0", "Height*0.5", "Width", "Height*0.5"), nofill=True, noshow=True, comment="die Achse")
    return m


def room():
    m = Master("room", "Room",
               {"de": "Raum", "en": "Room", "es": "Habitación", "it": "Stanza", "fr": "Pièce"},
               {"de": "Raum aus vier Wänden; die Größe ist das Achsmaß, der Text zeigt die Fläche innerhalb der Wände.",
                "en": "Room of four walls; its size is the axis dimension, the text shows the floor area inside the walls.",
                "es": "Habitación de cuatro muros; su tamaño es la medida entre ejes, el texto muestra la superficie interior.",
                "it": "Stanza di quattro muri; la dimensione è la misura agli assi, il testo mostra la superficie interna.",
                "fr": "Pièce de quatre murs ; sa taille est la cote d'axe, le texte montre la surface intérieure."},
               {"de": "Raum, Zimmer, Wände, Fläche, Grundriss, Quadratmeter",
                "en": "room, walls, area, floor plan, square metres, space",
                "es": "habitación, sala, muros, superficie, plano, metros cuadrados",
                "it": "stanza, locale, muri, superficie, pianta, metri quadrati",
                "fr": "pièce, salle, murs, surface, plan, mètres carrés"},
               text={"de": "Raum\\n{fld 0}", "en": "Room\\n{fld 0}", "es": "Habitación\\n{fld 0}", "it": "Stanza\\n{fld 0}",
                     "fr": "Pièce\\n{fld 0}"},
               comment="Raum (SH-213): Width x Height ist das Achsrechteck, die Wände liegen eine halbe Dicke außen und\n"
                       "innen (ein Abschnitt aus zwei Rechtecken: Visio füllt nach der Gerade-Ungerade-Regel); der\n"
                       "Text steht innen: Name und Feld 0, die Fläche innerhalb der Wände.",
               scale="1:50")
    m.cells(Width=("4000 mm", "156 in"), Height=("3000 mm", "120 in"))
    wall_cells(m)
    m.cells(TxtWidth="MAX(Width-Prop.Thickness,0 mm)", TxtHeight="MAX(Height-Prop.Thickness,0 mm)", TxtPinX="Width*0.5", TxtPinY="Height*0.5",
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5")
    m.cells(QuickStyleFontMatrix="1", QuickStyleVariation="2")
    m.user([("JFD_WallThickness", "Prop.Thickness"), ("JFD_WallAxis", "2", None, "Geometry2 ist die Achse"), mode_user()])
    display_props(m)
    m.fields([{"value": "MAX(Width-Prop.Thickness,0 mm)/(1000 mm)*(MAX(Height-Prop.Thickness,0 mm)/(1000 mm))", "type": 2,
               "format": q('0.00 "m²"'),
               }])
    h = f"{T}*0.5"
    m.connections([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height"),
                   (f"-{h}", f"-{h}"), (f"Width+{h}", f"-{h}"), (f"Width+{h}", f"Height+{h}"), (f"-{h}", f"Height+{h}"),
                   (h, h), (f"Width-{h}", h), (f"Width-{h}", f"Height-{h}"), (h, f"Height-{h}")])
    m.geom(rect(f"-{h}", f"-{h}", f"Width+{h}", f"Height+{h}") + rect(h, h, f"Width-{h}", f"Height-{h}"),
           noline="User.Mode=0", comment="die Wände: außen und innen, gefüllt dazwischen")
    m.geom(rect("0", "0", "Width", "Height"), nofill=True, noshow=True, comment="die Achse")
    return m


def opening_base(m, kind, width, comment):
    """the cells every opening has: 1-D across the opening at 1:50, the mask in the light colour"""
    m.cells(BeginX=("120 mm", "6 in"), BeginY=("1200 mm", "48 in"), EndX=(f"{120 + width[0]} mm", f"{6 + width[1]} in"),
            EndY=("1200 mm", "48 in"))
    m.cell("Height", "240 mm", "6 in")
    m.cells(FillForegnd=LIGHT, FillPattern="1", ShdwPattern="0", BeginArrow="0", EndArrow="0")
    m.user([("JFD_Opening", str(kind), None, comment)])


def door_geometry(m, leaves):
    """jambs, leaf or leaves with their swing; User.R (hinge right), User.F (the face the door
    opens to), User.D (+1 or -1 away from the wall)"""
    m.geom(rect("0", "0", "Width", "Height"), noline=True, comment="deckt die Wand in der Öffnung ab")
    m.geom(seg("0", "0", "0", "Height") + seg("Width", "0", "Width", "Height"), nofill=True, comment="Laibungen")
    if leaves == 1:
        hx, ox, s, r = "User.Hx", "Width-User.Hx", "User.Sx", "Width"
        m.geom([moveto(hx, "User.F"), lineto(hx, f"User.F+User.D*{r}"),
                earcto(ox, "User.F", f"{hx}+{s}*{r}*0.70711", f"User.F+User.D*{r}*0.70711")],
               nofill=True, comment="Flügel und Aufschlag (Viertelkreis)")
    else:
        r = "Width*0.5"
        m.geom([moveto("0", "User.F"), lineto("0", f"User.F+User.D*{r}"),
                earcto(r, "User.F", f"{r}*0.70711", f"User.F+User.D*{r}*0.70711"),
                moveto("Width", "User.F"), lineto("Width", f"User.F+User.D*{r}"),
                earcto(r, "User.F", f"Width-{r}*0.70711", f"User.F+User.D*{r}*0.70711")],
               nofill=True, comment="zwei Flügel und ihr Aufschlag")


SWING = {
    "hinge": {"label": {"de": "Anschlag rechts", "en": "Hinges on the right", "es": "Bisagras a la derecha",
                        "it": "Cerniere a destra", "fr": "Charnières à droite"},
              "prompt": {"de": "Ja: die Bänder sitzen am Ende der Öffnung, sonst am Anfang",
                         "en": "Yes: the hinges sit at the end of the opening, else at its start",
                         "es": "Sí: las bisagras están al final de la abertura, si no al principio",
                         "it": "Sì: le cerniere sono alla fine dell'apertura, altrimenti all'inizio",
                         "fr": "Oui : les charnières sont à la fin de l'ouverture, sinon au début"},
              "menu": {"de": "Anschlag wechseln", "en": "Flip hinges", "es": "Cambiar bisagras", "it": "Inverti cerniere",
                       "fr": "Inverser les charnières"}},
    "side": {"label": {"de": "Aufschlag gegenüber", "en": "Opens to the other side", "es": "Abre al otro lado",
                       "it": "Apre dall'altro lato", "fr": "Ouvre de l'autre côté"},
             "prompt": {"de": "Ja: die Tür schlägt zur anderen Seite der Wand auf",
                        "en": "Yes: the door swings to the other side of the wall",
                        "es": "Sí: la puerta abre hacia el otro lado del muro",
                        "it": "Sì: la porta si apre verso l'altro lato del muro",
                        "fr": "Oui : la porte s'ouvre vers l'autre côté du mur"},
             "menu": {"de": "Aufschlagseite wechseln", "en": "Swing to the other side", "es": "Abrir hacia el otro lado",
                      "it": "Apri dall'altro lato", "fr": "Ouvrir de l'autre côté"}},
}


def swing_parts(m, hinge=True):
    props = []
    acts = []
    keys = (["hinge"] if hinge else []) + ["side"]
    for k in keys:
        name = "HingeRight" if k == "hinge" else "OtherSide"
        props.append({"name": name, "label": SWING[k]["label"], "prompt": SWING[k]["prompt"], "type": 3, "value": "FALSE"})
        acts.append({"name": name, "action": f"SETF(GETREF(Prop.{name}),NOT(Prop.{name}))", "checked": f"Prop.{name}",
                     "menu": SWING[k]["menu"]})
    m.props(props)
    m.actions(acts)


def door():
    m = Master("door", "Door",
               {"de": "Tür", "en": "Door", "es": "Puerta", "it": "Porta", "fr": "Porte"},
               {"de": "Drehflügeltür nach DIN 1356; rastet in eine Wand ein. Anschlag und Aufschlagseite im Kontextmenü.",
                "en": "Hinged door after DIN 1356; snaps into a wall. Hinges and swing side in the context menu.",
                "es": "Puerta batiente según DIN 1356; encaja en un muro. Bisagras y lado de apertura en el menú contextual.",
                "it": "Porta a battente secondo DIN 1356; si inserisce in un muro. Cerniere e lato di apertura nel menu contestuale.",
                "fr": "Porte battante selon DIN 1356 ; s'insère dans un mur. Charnières et côté d'ouverture dans le menu contextuel."},
               {"de": "Tür, Drehflügeltür, Aufschlag, Grundriss, Öffnung, DIN 1356",
                "en": "door, hinged door, swing, floor plan, opening",
                "es": "puerta, puerta batiente, apertura, plano, hueco",
                "it": "porta, porta a battente, apertura, pianta, vano",
                "fr": "porte, porte battante, ouverture, plan, baie"},
               comment="Tür (SH-213): 1D quer über die Öffnung (Rohbaurichtmaß 885 mm, DIN 18100), Height = Wanddicke;\n"
                       "Flügel senkrecht zur Wand mit Viertelkreis bis zur anderen Laibung (DIN 1356-1).",
               scale="1:50")
    opening_base(m, 1, (885, 32), "1 Tür, 2 Fenster, 3 Öffnung (diagram_core::plan)")
    m.sections[-1] = m.sections[-1].rstrip("\n") + "\n" + (
        "# Bänder am Ende (rechts) oder am Anfang; die Seite, zu der die Tür aufschlägt, und die Richtung dorthin\n"
        "Hx: Value = IF(Prop.HingeRight,Width,0)\n"
        "Sx: Value = IF(Prop.HingeRight,-1,1)\n"
        "F:  Value = IF(Prop.OtherSide,0,Height)\n"
        "D:  Value = IF(Prop.OtherSide,-1,1)\n")
    swing_parts(m)
    door_geometry(m, 1)
    return m


def double_door():
    m = Master("double_door", "Double door",
               {"de": "Doppeltür", "en": "Double door", "es": "Puerta doble", "it": "Porta doppia", "fr": "Porte double"},
               {"de": "Zweiflügelige Tür nach DIN 1356; rastet in eine Wand ein. Aufschlagseite im Kontextmenü.",
                "en": "Two-leaf door after DIN 1356; snaps into a wall. Swing side in the context menu.",
                "es": "Puerta de dos hojas según DIN 1356; encaja en un muro. Lado de apertura en el menú contextual.",
                "it": "Porta a due ante secondo DIN 1356; si inserisce in un muro. Lato di apertura nel menu contestuale.",
                "fr": "Porte à deux vantaux selon DIN 1356 ; s'insère dans un mur. Côté d'ouverture dans le menu contextuel."},
               {"de": "Doppeltür, zweiflügelig, Tür, Aufschlag, Grundriss",
                "en": "double door, two-leaf door, door, swing, floor plan",
                "es": "puerta doble, dos hojas, puerta, apertura, plano",
                "it": "porta doppia, due ante, porta, apertura, pianta",
                "fr": "porte double, deux vantaux, porte, ouverture, plan"},
               comment="Doppeltür (SH-213): wie die Tür, zwei Flügel mit je halber Breite.",
               scale="1:50")
    opening_base(m, 1, (1510, 60), "1 Tür, 2 Fenster, 3 Öffnung (diagram_core::plan)")
    m.sections[-1] = m.sections[-1].rstrip("\n") + "\n" + (
        "F:  Value = IF(Prop.OtherSide,0,Height)\n"
        "D:  Value = IF(Prop.OtherSide,-1,1)\n")
    swing_parts(m, hinge=False)
    door_geometry(m, 2)
    return m


def window():
    m = Master("window", "Window",
               {"de": "Fenster", "en": "Window", "es": "Ventana", "it": "Finestra", "fr": "Fenêtre"},
               {"de": "Fenster nach DIN 1356; rastet in eine Wand ein und nimmt ihre Dicke an.",
                "en": "Window after DIN 1356; snaps into a wall and takes its thickness.",
                "es": "Ventana según DIN 1356; encaja en un muro y toma su espesor.",
                "it": "Finestra secondo DIN 1356; si inserisce in un muro e ne assume lo spessore.",
                "fr": "Fenêtre selon DIN 1356 ; s'insère dans un mur et en prend l'épaisseur."},
               {"de": "Fenster, Verglasung, Öffnung, Grundriss, Wand, DIN 1356",
                "en": "window, glazing, opening, floor plan, wall",
                "es": "ventana, acristalamiento, hueco, plano, muro",
                "it": "finestra, vetrata, apertura, pianta, muro",
                "fr": "fenêtre, vitrage, baie, plan, mur"},
               comment="Fenster (SH-213): 1D quer über die Öffnung, Height = Wanddicke; Laibungen, die beiden\n"
                       "Wandflächen durchgezogen und die Verglasung als Doppellinie auf der Achse.",
               scale="1:50")
    opening_base(m, 2, (1260, 48), "1 Tür, 2 Fenster, 3 Öffnung (diagram_core::plan)")
    m.sections[-1] = m.sections[-1].rstrip("\n") + "\n" + (
        "# halber Abstand der Glaslinien, auf dem Papier 0,4 mm\n"
        "G:  Value = 0.4 mm*ThePage!DrawingScale/ThePage!PageScale\n"
        "    Value.us = 0.016 in*ThePage!DrawingScale/ThePage!PageScale\n")
    m.geom(rect("0", "0", "Width", "Height"), noline=True, comment="deckt die Wand in der Öffnung ab")
    m.geom(seg("0", "0", "0", "Height") + seg("Width", "0", "Width", "Height")
           + seg("0", "0", "Width", "0") + seg("0", "Height", "Width", "Height")
           + seg("0", "Height*0.5+User.G", "Width", "Height*0.5+User.G") + seg("0", "Height*0.5-User.G", "Width", "Height*0.5-User.G"),
           nofill=True, comment="Laibungen, Wandflächen, Verglasung")
    return m


def opening():
    m = Master("opening", "Opening",
               {"de": "Öffnung", "en": "Opening", "es": "Abertura", "it": "Apertura", "fr": "Ouverture"},
               {"de": "Wandöffnung ohne Tür; rastet in eine Wand ein und nimmt ihre Dicke an.",
                "en": "Opening in a wall without a door; snaps into a wall and takes its thickness.",
                "es": "Abertura en un muro sin puerta; encaja en un muro y toma su espesor.",
                "it": "Apertura nel muro senza porta; si inserisce in un muro e ne assume lo spessore.",
                "fr": "Ouverture dans un mur sans porte ; s'insère dans un mur et en prend l'épaisseur."},
               {"de": "Öffnung, Durchgang, Wandöffnung, Grundriss",
                "en": "opening, passage, wall opening, floor plan",
                "es": "abertura, paso, hueco, plano",
                "it": "apertura, passaggio, vano, pianta",
                "fr": "ouverture, passage, baie, plan"},
               comment="Öffnung (SH-213): 1D quer über die Öffnung, Height = Wanddicke; nur die Laibungen.",
               scale="1:50")
    opening_base(m, 3, (1010, 36), "1 Tür, 2 Fenster, 3 Öffnung (diagram_core::plan)")
    m.geom(rect("0", "0", "Width", "Height"), noline=True, comment="deckt die Wand in der Öffnung ab")
    m.geom(seg("0", "0", "0", "Height") + seg("Width", "0", "Width", "Height"), nofill=True, comment="Laibungen")
    return m


def pillar():
    m = Master("pillar", "Pillar",
               {"de": "Pfeiler", "en": "Pillar", "es": "Pilar", "it": "Pilastro", "fr": "Pilier"},
               {"de": "Pfeiler oder Stütze im Grundriss, gefüllt wie die Wände.",
                "en": "Pillar or column in the floor plan, filled like the walls.",
                "es": "Pilar o columna en el plano, relleno como los muros.",
                "it": "Pilastro o colonna in pianta, pieno come i muri.",
                "fr": "Pilier ou poteau en plan, plein comme les murs."},
               {"de": "Pfeiler, Stütze, Säule, Wandpfeiler, Grundriss",
                "en": "pillar, column, pier, floor plan",
                "es": "pilar, columna, plano",
                "it": "pilastro, colonna, pianta",
                "fr": "pilier, poteau, colonne, plan"},
               comment="Pfeiler (SH-213): 2D, gefüllt wie die Wände (Darstellung wie dort).",
               scale="1:50")
    m.cells(Width=("365 mm", "14 in"), Height=("365 mm", "14 in"))
    wall_cells(m)
    m.user([mode_user()])
    display_props(m)
    m.connections([("Width*0.5", "Height*0.5"), ("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")])
    m.geom(rect("0", "0", "Width", "Height"), noline="User.Mode=0")
    return m


def area():
    m = Master("area", "Area",
               {"de": "Fläche", "en": "Area", "es": "Superficie", "it": "Superficie", "fr": "Surface"},
               {"de": "Schraffierte Fläche, deren Text ihre Größe in Quadratmetern zeigt.",
                "en": "Hatched area whose text shows its size in square metres.",
                "es": "Superficie rayada cuyo texto muestra su tamaño en metros cuadrados.",
                "it": "Superficie tratteggiata il cui testo mostra la sua dimensione in metri quadrati.",
                "fr": "Surface hachurée dont le texte indique la taille en mètres carrés."},
               {"de": "Fläche, Schraffur, Quadratmeter, Grundfläche, Raumfläche",
                "en": "area, hatch, square metres, floor area, surface",
                "es": "superficie, área, rayado, metros cuadrados",
                "it": "superficie, area, tratteggio, metri quadrati",
                "fr": "surface, aire, hachure, mètres carrés"},
               text={"de": "Fläche\\n{fld 0}", "en": "Area\\n{fld 0}", "es": "Superficie\\n{fld 0}", "it": "Superficie\\n{fld 0}",
                     "fr": "Surface\\n{fld 0}"},
               comment="Fläche (SH-213): Rechteck mit Schraffur (Muster 22, in Schrift- und Hintergrundfarbe der Seite),\n"
                       "Feld 0 zeigt Width x Height in m² (US: ft²).",
               scale="1:50")
    m.cells(Width=("3000 mm", "120 in"), Height=("2000 mm", "80 in"))
    m.cells(FillForegnd='THEMEGUARD(THEMEVAL("LineColor"))', FillBkgnd=LIGHT, FillPattern="22", QuickStyleFontMatrix="1",
            QuickStyleVariation="2")
    m.fields([{"value": "Width/(1000 mm)*(Height/(1000 mm))", "type": 2, "format": q('0.00 "m²"')}])
    m.connections([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")])
    m.geom(rect("0", "0", "Width", "Height"))
    return m


def us_area_fix(m, expr_metric, expr_us):
    """the area field of the US fassung in square feet"""
    for i, s in enumerate(m.sections):
        if s.startswith("[Field]"):
            lines = s.rstrip("\n").split("\n")
            lines.append(f"     Value.us = {expr_us}")
            lines.append(f"     Format.us = {q('0.0 \"ft²\"')}")
            m.sections[i] = "\n".join(lines) + "\n"


def offset_rooms(kind):
    """the L and the T room: the axis polygon from Width, Height and a yellow handle; the walls half
    their thickness out and in (two polygons in one section); the area inside the walls"""
    h = "Prop.Thickness*0.5"
    if kind == "L":
        m = Master("room_l", "L-shaped room",
                   {"de": "„L“-Raum", "en": "L-shaped room", "es": "Habitación en L", "it": "Stanza a L", "fr": "Pièce en L"},
                   {"de": "Raum in L-Form; der gelbe Punkt setzt die innere Ecke, der Text zeigt die Fläche innerhalb der Wände.",
                    "en": "L-shaped room; the yellow handle sets the inner corner, the text shows the floor area inside the walls.",
                    "es": "Habitación en L; el punto amarillo fija la esquina interior, el texto muestra la superficie interior.",
                    "it": "Stanza a L; il punto giallo fissa l'angolo interno, il testo mostra la superficie interna.",
                    "fr": "Pièce en L ; la poignée jaune fixe l'angle intérieur, le texte montre la surface intérieure."},
                   {"de": "L-Raum, Raum, Zimmer, Wände, Fläche, Grundriss", "en": "L-shaped room, room, walls, area, floor plan",
                    "es": "habitación en L, habitación, muros, superficie, plano", "it": "stanza a L, stanza, muri, superficie, pianta",
                    "fr": "pièce en L, pièce, murs, surface, plan"},
                   text={"de": "Raum\\n{fld 0}", "en": "Room\\n{fld 0}", "es": "Habitación\\n{fld 0}", "it": "Stanza\\n{fld 0}",
                         "fr": "Pièce\\n{fld 0}"},
                   comment="„L“-Raum (SH-213): Achspolygon (0,0) (W,0) (W,Cy) (Cx,Cy) (Cx,H) (0,H), die innere Ecke am gelben\n"
                           "Punkt (begrenzt, eine Wanddicke Abstand zu den Rändern); die Fläche rechnet aus den Steuerpunkten\n"
                           "selbst (Visio liest gespeicherte User-Längen als Zahl).",
                   scale="1:50")
        m.cells(Width=("5000 mm", "200 in"), Height=("4000 mm", "160 in"))
        cx = "MIN(MAX(Controls.Notch,Prop.Thickness),Width-Prop.Thickness)"
        cy = "MIN(MAX(Controls.Notch.Y,Prop.Thickness),Height-Prop.Thickness)"
        axis = [("0", "0"), ("Width", "0"), ("Width", "User.Cy"), ("User.Cx", "User.Cy"), ("User.Cx", "Height"), ("0", "Height")]
        outer = [(f"-{h}", f"-{h}"), (f"Width+{h}", f"-{h}"), (f"Width+{h}", f"User.Cy+{h}"), (f"User.Cx+{h}", f"User.Cy+{h}"),
                 (f"User.Cx+{h}", f"Height+{h}"), (f"-{h}", f"Height+{h}")]
        inner = [(h, h), (f"Width-{h}", h), (f"Width-{h}", f"User.Cy-{h}"), (f"User.Cx-{h}", f"User.Cy-{h}"), (f"User.Cx-{h}", f"Height-{h}"),
                 (h, f"Height-{h}")]
        area = (f"(Width-Prop.Thickness)/(1000 mm)*(({cy})-Prop.Thickness)/(1000 mm)"
                f"+(({cx})-Prop.Thickness)/(1000 mm)*(Height-({cy}))/(1000 mm)")
        area_us = area.replace("(1000 mm)", "(12 in)")
        ctl = {"name": "Notch", "x": "Width*0.5", "y": "Height*0.5", "xcon": 0, "ycon": 0,
               "tip": {"de": "Innere Ecke verschieben", "en": "Move the inner corner", "es": "Mover la esquina interior",
                       "it": "Sposta l'angolo interno", "fr": "Déplacer l'angle intérieur"}}
        users = [("Cx", cx), ("Cy", cy)]
        txt = ("User.Cx*0.5", "Height*0.5")
    else:
        m = Master("room_t", "T-shaped room",
                   {"de": "„T“-Raum", "en": "T-shaped room", "es": "Habitación en T", "it": "Stanza a T", "fr": "Pièce en T"},
                   {"de": "Raum in T-Form; der gelbe Punkt setzt Breite und Länge des Stiels, der Text zeigt die Fläche innerhalb der Wände.",
                    "en": "T-shaped room; the yellow handle sets the stem's width and length, the text shows the floor area inside the walls.",
                    "es": "Habitación en T; el punto amarillo fija la anchura y la longitud del pie, el texto muestra la superficie interior.",
                    "it": "Stanza a T; il punto giallo fissa larghezza e lunghezza del gambo, il testo mostra la superficie interna.",
                    "fr": "Pièce en T ; la poignée jaune fixe la largeur et la longueur du pied, le texte montre la surface intérieure."},
                   {"de": "T-Raum, Raum, Zimmer, Wände, Fläche, Grundriss", "en": "T-shaped room, room, walls, area, floor plan",
                    "es": "habitación en T, habitación, muros, superficie, plano", "it": "stanza a T, stanza, muri, superficie, pianta",
                    "fr": "pièce en T, pièce, murs, surface, plan"},
                   text={"de": "Raum\\n{fld 0}", "en": "Room\\n{fld 0}", "es": "Habitación\\n{fld 0}", "it": "Stanza\\n{fld 0}",
                         "fr": "Pièce\\n{fld 0}"},
                   comment="„T“-Raum (SH-213): ein Balken oben über die ganze Breite und ein Stiel in der Mitte nach unten; der\n"
                           "gelbe Punkt ist die rechte obere Ecke des Stiels (halbe Stielbreite S, Stiellänge Cy).",
                   scale="1:50")
        m.cells(Width=("6000 mm", "240 in"), Height=("5000 mm", "200 in"))
        s_ = "MIN(MAX(Controls.Stem-Width*0.5,Prop.Thickness),Width*0.5-Prop.Thickness)"
        cy = "MIN(MAX(Controls.Stem.Y,Prop.Thickness),Height-Prop.Thickness)"
        axis = [("Width*0.5-User.S", "0"), ("Width*0.5+User.S", "0"), ("Width*0.5+User.S", "User.Cy"), ("Width", "User.Cy"), ("Width", "Height"),
                ("0", "Height"), ("0", "User.Cy"), ("Width*0.5-User.S", "User.Cy")]
        outer = [(f"Width*0.5-User.S-{h}", f"-{h}"), (f"Width*0.5+User.S+{h}", f"-{h}"), (f"Width*0.5+User.S+{h}", f"User.Cy-{h}"),
                 (f"Width+{h}", f"User.Cy-{h}"), (f"Width+{h}", f"Height+{h}"), (f"-{h}", f"Height+{h}"), (f"-{h}", f"User.Cy-{h}"),
                 (f"Width*0.5-User.S-{h}", f"User.Cy-{h}")]
        inner = [(f"Width*0.5-User.S+{h}", h), (f"Width*0.5+User.S-{h}", h), (f"Width*0.5+User.S-{h}", f"User.Cy+{h}"),
                 (f"Width-{h}", f"User.Cy+{h}"), (f"Width-{h}", f"Height-{h}"), (h, f"Height-{h}"), (h, f"User.Cy+{h}"),
                 (f"Width*0.5-User.S+{h}", f"User.Cy+{h}")]
        area = (f"(({s_})*2-Prop.Thickness)/(1000 mm)*({cy})/(1000 mm)"
                f"+(Width-Prop.Thickness)/(1000 mm)*(Height-({cy})-Prop.Thickness)/(1000 mm)")
        area_us = area.replace("(1000 mm)", "(12 in)")
        ctl = {"name": "Stem", "x": "Width*0.7", "y": "Height*0.5", "xcon": 0, "ycon": 0,
               "tip": {"de": "Stiel des T ändern", "en": "Change the stem of the T", "es": "Cambiar el pie de la T",
                       "it": "Modifica il gambo della T", "fr": "Modifier le pied du T"}}
        users = [("S", s_), ("Cy", cy)]
        txt = ("Width*0.5", "(User.Cy+Height)*0.5")
    wall_cells(m)
    m.cells(TxtWidth=("3000 mm", "120 in"), TxtHeight=("1000 mm", "40 in"), TxtPinX=txt[0], TxtPinY=txt[1],
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", QuickStyleFontMatrix="1", QuickStyleVariation="2")
    m.user([("JFD_WallThickness", "Prop.Thickness"), ("JFD_WallAxis", "2", None, "Geometry2 ist die Achse"), mode_user()] + users)
    display_props(m)
    m.fields([{"value": area, "type": 2, "format": q('0.00 "m²"')}])
    us_area_fix(m, None, area_us)
    m.controls([ctl])
    m.connections(axis)
    m.geom(poly(outer) + poly(inner), noline="User.Mode=0", comment="die Wände: außen und innen, gefüllt dazwischen")
    m.geom(poly(axis), nofill=True, noshow=True, comment="die Achse")
    return m


def curved_wall():
    m = Master("curved_wall", "Curved wall",
               {"de": "Gekrümmte Wand", "en": "Curved wall", "es": "Muro curvo", "it": "Muro curvo", "fr": "Mur courbe"},
               {"de": "Gebogene Wand auf ihrer Achse; der gelbe Punkt setzt die Krümmung. Die Enden kleben an andere Wände.",
                "en": "Curved wall on its axis; the yellow handle sets the bend. The ends glue to other walls.",
                "es": "Muro curvo sobre su eje; el punto amarillo fija la curvatura. Los extremos se pegan a otros muros.",
                "it": "Muro curvo sul suo asse; il punto giallo fissa la curvatura. Le estremità si incollano ad altri muri.",
                "fr": "Mur courbe sur son axe ; la poignée jaune fixe la courbure. Les extrémités se collent à d'autres murs."},
               {"de": "gekrümmte Wand, Bogenwand, Rundung, Wand, Grundriss", "en": "curved wall, arc wall, bend, wall, floor plan",
                "es": "muro curvo, pared curva, arco, muro, plano", "it": "muro curvo, parete curva, arco, muro, pianta",
                "fr": "mur courbe, mur en arc, courbure, mur, plan"},
               comment="Gekrümmte Wand (SH-213): 1D auf der Achse (Kreisbogen durch Anfang, Ende und die Pfeilhöhe am gelben\n"
                       "Punkt), die Flächen außen und innen konzentrisch: Radius R +- Dicke/2, Pfeilhöhe s*(R+-t)/R.\n"
                       "Türen rasten nur in gerade Wände ein (die Achse hat keine Strecke); die Enden kleben wie bei der Wand.",
               scale="1:50")
    m.cells(BeginX=("120 mm", "6 in"), BeginY=("1200 mm", "48 in"), EndX=("3120 mm", "126 in"), EndY=("1200 mm", "48 in"))
    m.cell("Height", T)
    wall_cells(m)
    m.user([("JFD_WallThickness", "Prop.Thickness", None, "die Dicke"),
            ("JFD_WallAxis", "2", None, "Geometry2 ist die Achse (ein Bogen: keine Strecke zum Einrasten)"),
            mode_user(),
            ("Sg", "Controls.Bulge.Y-Height*0.5", None, "die Pfeilhöhe der Achse (vorzeichenbehaftet)"),
            ("Sa", "IF(ABS(User.Sg)<1 mm,IF(User.Sg<0,-1 mm,1 mm),User.Sg)", "IF(ABS(User.Sg)<0.04 in,IF(User.Sg<0,-0.04 in,0.04 in),User.Sg)",
             "nie null (Radius endlich)"),
            ("R", "(Width*Width*0.25+User.Sa*User.Sa)/(2*User.Sa)", None, "der Radius, mit dem Vorzeichen der Pfeilhöhe"),
            ("Ko", "(User.R+Height*0.5*SIGN(User.Sa))/User.R", None, "Faktor außen (Seite der Pfeilhöhe)"),
            ("Ki", "(User.R-Height*0.5*SIGN(User.Sa))/User.R", None, "Faktor innen")])
    display_props(m)
    m.controls([{"name": "Bulge", "x": "Width*0.5", "y": "Height*0.5+Width*0.2", "xcon": 1, "ycon": 0,
                 "tip": {"de": "Krümmung ändern", "en": "Change the bend", "es": "Cambiar la curvatura", "it": "Modifica la curvatura",
                         "fr": "Modifier la courbure"}}])
    m.connections([("0", "Height*0.5"), ("Width", "Height*0.5")])
    # the arc's centre (W/2, H/2+Sa-R); a point of the axis at u from the centre scaled by k: centre + u*k
    cyc = "(Height*0.5+User.Sa-User.R)"

    def at(k, x_end):
        """the end of the arc scaled by k: x_end 0 (begin) or 1 (end)"""
        x = f"Width*0.5+({'-' if x_end == 0 else ''}Width*0.5)*{k}"
        y = f"{cyc}+(Height*0.5-{cyc})*{k}"
        return x, y
    o0, o1 = at("User.Ko", 0), at("User.Ko", 1)
    i0, i1 = at("User.Ki", 0), at("User.Ki", 1)
    rows = [moveto(*o0), arcto(*o1, "-User.Sa*User.Ko"), lineto(*i1), arcto(*i0, "User.Sa*User.Ki"), lineto(*o0)]
    m.geom(rows, noline="User.Mode=0", comment="die Wand zwischen den beiden Bögen")
    m.geom([moveto("0", "Height*0.5"), arcto("Width", "Height*0.5", "-User.Sa")], nofill=True, noshow=True, comment="die Achse")
    return m


def corner_pillar():
    m = Master("corner_pillar", "Corner pillar",
               {"de": "Eckpfeiler", "en": "Corner pillar", "es": "Pilar de esquina", "it": "Pilastro d'angolo", "fr": "Pilier d'angle"},
               {"de": "Pfeiler um eine Wandecke in L-Form; der gelbe Punkt setzt die Dicke der Schenkel.",
                "en": "L-shaped pillar around a wall corner; the yellow handle sets the thickness of the legs.",
                "es": "Pilar en L alrededor de una esquina; el punto amarillo fija el espesor de los brazos.",
                "it": "Pilastro a L attorno a un angolo; il punto giallo fissa lo spessore dei bracci.",
                "fr": "Pilier en L autour d'un angle ; la poignée jaune fixe l'épaisseur des branches."},
               {"de": "Eckpfeiler, Pfeiler, Ecke, Stütze, Grundriss", "en": "corner pillar, pillar, corner, column, floor plan",
                "es": "pilar de esquina, pilar, esquina, columna", "it": "pilastro d'angolo, pilastro, angolo, colonna",
                "fr": "pilier d'angle, pilier, angle, poteau"},
               comment="Eckpfeiler (SH-213): L-förmiger Pfeiler, die Schenkel bis zum gelben Punkt dick (Ecke unten links).",
               scale="1:50")
    m.cells(Width=("615 mm", "24 in"), Height=("615 mm", "24 in"))
    wall_cells(m)
    m.user([mode_user(), ("A", "MIN(MAX(Controls.Leg,Width*0.1),Width*0.9)"), ("B", "MIN(MAX(Controls.Leg.Y,Height*0.1),Height*0.9)")])
    display_props(m)
    m.controls([{"name": "Leg", "x": "Width*0.4", "y": "Height*0.4", "xcon": 0, "ycon": 0,
                 "tip": {"de": "Dicke der Schenkel", "en": "Thickness of the legs", "es": "Espesor de los brazos",
                         "it": "Spessore dei bracci", "fr": "Épaisseur des branches"}}])
    m.connections([("0", "0"), ("Width", "0"), ("0", "Height"), ("User.A", "User.B")])
    m.geom(poly([("0", "0"), ("Width", "0"), ("Width", "User.B"), ("User.A", "User.B"), ("User.A", "Height"), ("0", "Height")]),
           noline="User.Mode=0")
    return m


def masters():
    import make_dimensions as dims
    import make_annotations as notes
    r = room()
    us_area_fix(r, None, "MAX(Width-Prop.Thickness,0 in)/(12 in)*(MAX(Height-Prop.Thickness,0 in)/(12 in))")
    a = area()
    us_area_fix(a, None, "Width/(12 in)*(Height/(12 in))")
    # copies with the same look from the dimensioning and annotations stencils
    dim = dims.aligned("dimension", "Dimension",
                       {"de": "Steuerung: Bemaßung", "en": "Controller dimension", "es": "Cota de control", "it": "Quota di controllo",
                        "fr": "Cote de contrôle"},
                       {"de": "Maß zwischen zwei Punkten, parallel zur Strecke; die Enden an Wandecken kleben, der Wert folgt.",
                        "en": "Dimension between two points, parallel to the line; glue the ends to wall corners, the value follows.",
                        "es": "Cota entre dos puntos, paralela al segmento; pegue los extremos a esquinas de muros, el valor sigue.",
                        "it": "Quota tra due punti, parallela al segmento; incolla le estremità agli angoli dei muri, il valore segue.",
                        "fr": "Cote entre deux points, parallèle au segment ; collez les extrémités aux angles des murs, la valeur suit."},
                       dims.kw({"de": "Bemaßung, Wandmaß, Steuerung", "en": "dimension, wall dimension, controller",
                                "es": "cota, medida de muro", "it": "quota, misura del muro", "fr": "cote, mesure de mur"}),
                       False, "Steuerung: Bemaßung (SH-213): das ausgerichtete Maß aus make_dimensions.py unter eigenem Namen.")
    rd = dims.room_measure("room_dimensions", "Room dimensions",
                           {"de": "Raumabmessungen", "en": "Room dimensions", "es": "Dimensiones de habitación", "it": "Dimensioni del locale",
                            "fr": "Dimensions de pièce"},
                           {"de": "Breite und Tiefe eines Raums als Maßlinien; über den Raum legen und auf seine lichten Maße ziehen.",
                            "en": "Width and depth of a room as dimension lines; lay it over the room and size it to its inner size.",
                            "es": "Anchura y profundidad de una habitación como líneas de cota; colóquela sobre la habitación.",
                            "it": "Larghezza e profondità di un locale come linee di quota; posizionarla sul locale.",
                            "fr": "Largeur et profondeur d'une pièce en lignes de cote ; placez-la sur la pièce."},
                           dims.kw({"de": "Raumabmessungen, Raummaß, Breite, Tiefe", "en": "room dimensions, room size, width, depth",
                                    "es": "dimensiones de habitación, anchura, profundidad", "it": "dimensioni del locale, larghezza, profondità",
                                    "fr": "dimensions de pièce, largeur, profondeur"}),
                           "Raumabmessungen (SH-213): das Raummaß aus make_dimensions.py unter eigenem Namen.")
    callout = notes.callout_straight()
    # (JD52, SH-G02) the layers of Visio's own stencil of this kind (its masters' layer NameU, read
    # from Visio 16): the building envelope with wall, door, window or column, rooms on Wall, the
    # area on Space, dimensions on Dimensions, the callout on Notations
    d, dd, w = door(), double_door(), window()
    for m in (d, dd):
        m.shape_categories = "Door"
    w.shape_categories = "Window"
    for m in (dim, rd):
        m.layer, m.shape_categories = "Dimensions", "Dimension"
    callout.layer = "Notations"
    a.layer = "Space"
    # the most used first (quick shapes), then as FEATURES.md lists them
    ms = [wall(), r, d, w, dd, opening(), offset_rooms("L"), offset_rooms("T"), curved_wall(), pillar(),
          corner_pillar(), dim, rd, a, callout]
    walls = {"wall", "room", "room_l", "room_t", "curved_wall"}
    doors = {"door", "double_door", "opening"}
    for m in ms:
        if m.file in walls:
            m.layer = "Building Envelope, Wall"
        elif m.file in doors:
            m.layer = "Building Envelope, Door"
        elif m.file == "window":
            m.layer = "Building Envelope, Window"
        elif m.file in ("pillar", "corner_pillar"):
            m.layer = "Building Envelope, Column"
    return ms


HEAD = {
    "stencil": "Walls, Doors and Windows",
    "file": "walls",
    "name": {"de": "Wände, Türen und Fenster", "en": "Walls, Doors and Windows", "es": "Muros, puertas y ventanas",
             "it": "Muri, porte e finestre", "fr": "Murs, portes et fenêtres"},
    "category": "maps",
    "quick": 4,
    "shape_categories": "Wall",
    "comment": "Wände, Türen und Fenster (SH-213, JD31): Grundteile für Grundrisse nach DIN 1356-1 / ISO 7519.\n"
               "Erzeugt von make_walls.py; Modell im Kopf dort und in stencils/README.md (Pläne und Grundrisse).",
}

if __name__ == "__main__":
    write_stencil(FOLDER, GEN, HEAD, masters())

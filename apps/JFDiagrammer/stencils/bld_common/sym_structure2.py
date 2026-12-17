# sym_structure2.py -- (JD45) SH-212 Wände, Rohbau und Tragwerk, second part: the rest of JD31's walls, rooms and
# openings as copies, rooms with a hatched floor, further doors and windows after DIN 1356-1, slab, pillars, the
# dimensions of JD31, the door and window schedules and the origin of the grid.
#
# Doors and windows follow JD31's model (make_walls.py, diagram_core::plan): 1-D across the opening, they snap
# into a wall, cover it in the opening (the light colour, no outline) and draw their marks with the design's line.
# Interpretations of DIN 1356-1 are named "Deutung" in the masters' comments.

import make_walls as MW
from common import (Master, LANGS, q, n, moveto, lineto, arcto, earcto, ellipse, rect, poly, seg, W, H, LIGHT, DARK, kw, RL, PL, pS,
                    add_user, copy_of, prop, props, S_CELL, part_cells, paper)
from sym_structure import NOTE, categorised, opening as new_opening, jambs, display_only

NOTE2 = "Kopie aus make_walls.py (JD31) für SH-212 (JD45)."


def jd31():
    """the masters of make_walls.py by file"""
    return {m.file: m for m in MW.masters()}


def copies():
    w = jd31()
    room = copy_of(w["room"], NOTE2)
    room_l = copy_of(w["room_l"], NOTE2)
    room_t = copy_of(w["room_t"], NOTE2)
    return w, room, room_l, room_t


# ------------------------------------------------------------------------------- rooms with a hatched floor

def hatched(src, file, name_u, names, inner):
    """a room of JD31 with its floor inside the walls hatched: the part Floor (pattern 22 like JD31's area) lies in
    the room's hole, beside the walls"""
    m = copy_of(src, "Raum mit schraffierter Bodenfläche (SH-212, JD45): der Raum aus make_walls.py, dazu das Teil Floor in der\n"
                     "Öffnung der Wände (Muster 22 wie die Fläche aus make_walls.py); Text und Flächenfeld wie dort.",
                file=file, name_u=name_u, names=names)
    m.prompts = {l: m.prompts[l] for l in LANGS}
    m.cells(DisplayMode="1")
    body = "\n[Geometry]\n" + "".join(poly(inner))
    m.part("Floor", part_cells(fill=None, line=None, extra={"FillForegnd": 'THEMEGUARD(THEMEVAL("LineColor"))', "FillBkgnd": LIGHT,
                                                           "FillPattern": "22"}) + body)
    return m


def hatched_rooms(room, room_l, room_t):
    h = "Sheet.1!Prop.Thickness*0.5"
    r = hatched(copy_of(MW.room(), ""), "room_hatched", "Room, hatched",
                kw("Raum (schraffiert)", "Room (hatched)", "Habitación (rayada)", "Stanza (tratteggiata)", "Pièce (hachurée)"),
                [(h, h), (f"Width-{h}", h), (f"Width-{h}", f"Height-{h}"), (h, f"Height-{h}")])
    MW.us_area_fix(r, None, "MAX(Width-Prop.Thickness,0 in)/(12 in)*(MAX(Height-Prop.Thickness,0 in)/(12 in))")
    cx, cy = "Sheet.1!User.Cx", "Sheet.1!User.Cy"
    rl = hatched(MW.offset_rooms("L"), "room_l_hatched", "L-shaped room, hatched",
                 kw("„L“-Raum (schraffiert)", "L-shaped room (hatched)", "Habitación en L (rayada)", "Stanza a L (tratteggiata)",
                    "Pièce en L (hachurée)"),
                 [(h, h), (f"Width-{h}", h), (f"Width-{h}", f"{cy}-{h}"), (f"{cx}-{h}", f"{cy}-{h}"), (f"{cx}-{h}", f"Height-{h}"), (h, f"Height-{h}")])
    s = "Sheet.1!User.S"
    rt = hatched(MW.offset_rooms("T"), "room_t_hatched", "T-shaped room, hatched",
                 kw("„T“-Raum (schraffiert)", "T-shaped room (hatched)", "Habitación en T (rayada)", "Stanza a T (tratteggiata)",
                    "Pièce en T (hachurée)"),
                 [(f"Width*0.5-{s}+{h}", h), (f"Width*0.5+{s}-{h}", h), (f"Width*0.5+{s}-{h}", f"{cy}+{h}"), (f"Width-{h}", f"{cy}+{h}"),
                  (f"Width-{h}", f"Height-{h}"), (h, f"Height-{h}"), (h, f"{cy}+{h}"), (f"Width*0.5-{s}+{h}", f"{cy}+{h}")])
    for m, base in ((r, "Raum"), (rl, "„L“-Raum"), (rt, "„T“-Raum")):
        m.prompts = {l: m.prompts[l] for l in LANGS}
        m.prompts["de"] = m.prompts["de"].rstrip(".") + "; die Bodenfläche schraffiert."
        m.prompts["en"] = m.prompts["en"].rstrip(".") + "; the floor hatched."
        m.prompts["es"] = m.prompts["es"].rstrip(".") + "; el suelo rayado."
        m.prompts["it"] = m.prompts["it"].rstrip(".") + "; il pavimento tratteggiato."
        m.prompts["fr"] = m.prompts["fr"].rstrip(".") + " ; le sol hachuré."
    return [r, rl, rt]


# ------------------------------------------------------------------------------- doors

DOOR_KW = kw("Tür, Öffnung, Grundriss, Rohbau, DIN 1356", "door, opening, floor plan, shell", "puerta, hueco, plano", "porta, vano, pianta",
             "porte, baie, plan")


def door(file, name_u, names, prompts, keywords, comment, width, kind=1):
    m = new_opening(file, name_u, names, prompts, {l: keywords[l] + ", " + DOOR_KW[l] for l in LANGS}, comment, width, kind)
    return m


def swing_side(m):
    """the side the leaves open to (Prop.OtherSide, context menu): User.F the face, User.D +1/-1 away from the wall"""
    add_user(m, [("F", "IF(Prop.OtherSide,0,Height)"), ("D", "IF(Prop.OtherSide,-1,1)")])
    MW.swing_parts(m, hinge=False)


def leaf(hx, r, sx):
    """a leaf hinged at x = hx (formula), radius r, opening towards x direction sx ("1"/"-1"): the leaf upright on the
    face User.F away from the wall (User.D) and its quarter circle back to the face"""
    return [moveto(hx, "User.F"), lineto(hx, f"User.F+User.D*{r}"),
            earcto(f"{hx}+({sx})*{r}", "User.F", f"{hx}+({sx})*{r}*0.70711", f"User.F+User.D*{r}*0.70711")]


def unequal_door():
    m = door("door_unequal", "Unequal double door",
             kw("Ungleichflügelige Tür", "Unequal double door", "Puerta de hojas desiguales", "Porta a battenti disuguali", "Porte à vantaux inégaux"),
             kw("Zweiflügelige Tür mit Gang- und Standflügel (2/3 und 1/3) nach DIN 1356; rastet in eine Wand ein.",
                "Two-leaf door with an active and a passive leaf (2/3 and 1/3) after DIN 1356; snaps into a wall.",
                "Puerta de dos hojas desiguales (2/3 y 1/3) según DIN 1356; encaja en un muro.",
                "Porta a due battenti disuguali (2/3 e 1/3) secondo DIN 1356; si inserisce in un muro.",
                "Porte à deux vantaux inégaux (2/3 et 1/3) selon DIN 1356 ; s'insère dans un mur."),
             kw("ungleichflügelig, Gangflügel, Standflügel, zweiflügelig", "unequal leaves, active leaf, passive leaf, two-leaf",
                "hojas desiguales, dos hojas", "battenti disuguali, due ante", "vantaux inégaux, deux vantaux"),
             "Ungleichflügelige Tür (SH-212): 1D quer über die Öffnung (1,26 m), Gangflügel 2/3 links, Standflügel 1/3 rechts, je mit\n"
             "Viertelkreis (DIN 1356-1); Aufschlagseite im Kontextmenü.", 1260)
    swing_side(m)
    jambs(m)
    m.geom(leaf("0", "Width*0.6667", "1") + leaf("Width", "Width*0.3333", "-1"), nofill=True, comment="Gang- und Standflügel mit Aufschlag")
    return m


def opposed_door():
    m = door("door_opposed", "Opposed double door",
             kw("Gegenläufige Doppeltür", "Opposed double door", "Puerta doble contrapuesta", "Porta doppia contrapposta", "Porte double opposée"),
             kw("Zweiflügelige Tür, deren Flügel zu verschiedenen Seiten der Wand aufschlagen; rastet in eine Wand ein.",
                "Two-leaf door whose leaves open to different sides of the wall; snaps into a wall.",
                "Puerta de dos hojas que abren hacia lados distintos del muro; encaja en un muro.",
                "Porta a due ante che si aprono verso lati diversi del muro; si inserisce in un muro.",
                "Porte à deux vantaux qui s'ouvrent de part et d'autre du mur ; s'insère dans un mur."),
             kw("gegenläufig, Doppeltür, zweiflügelig", "opposed, double door, two-leaf", "contrapuesta, puerta doble", "contrapposta, porta doppia",
                "opposée, porte double"),
             "Gegenläufige Doppeltür (SH-212; Visio: „Gegenüberl…“): zwei gleiche Flügel, der linke schlägt zur einen, der rechte zur\n"
             "anderen Wandseite auf (DIN 1356-1), je mit Viertelkreis.", 1510)
    jambs(m)
    r = "Width*0.5"
    rows = [moveto("0", "Height"), lineto("0", f"Height+{r}"), earcto(r, "Height", f"{r}*0.70711", f"Height+{r}*0.70711"),
            moveto("Width", "0"), lineto("Width", f"-{r}"), earcto(f"Width-{r}", "0", f"Width-{r}*0.70711", f"-{r}*0.70711")]
    m.geom(rows, nofill=True, comment="zwei Flügel zu beiden Seiten")
    return m


def swing_door():
    m = door("door_swing", "Double-acting door",
             kw("Pendeltür", "Double-acting door", "Puerta de vaivén", "Porta a vento", "Porte va-et-vient"),
             kw("Pendeltür nach DIN 1356: der Flügel schlägt zu beiden Seiten auf; rastet in eine Wand ein.",
                "Double-acting door after DIN 1356: the leaf swings to both sides; snaps into a wall.",
                "Puerta de vaivén según DIN 1356: la hoja abre hacia ambos lados; encaja en un muro.",
                "Porta a vento secondo DIN 1356: l'anta si apre da entrambi i lati; si inserisce in un muro.",
                "Porte va-et-vient selon DIN 1356 : le vantail s'ouvre des deux côtés ; s'insère dans un mur."),
             kw("Pendeltür, Schwingtür, Doppelkipp, zu beiden Seiten", "double-acting door, swing door, both ways", "puerta de vaivén, batiente doble",
                "porta a vento, va e vieni", "porte va-et-vient, battante"),
             "Pendeltür (SH-212; Visio: „Doppelkipp…“): ein Flügel, quer über beide Wandflächen gezeichnet, mit Viertelkreisen zu\n"
             "beiden Seiten (Deutung von DIN 1356-1).", 1010)
    jambs(m)
    rows = [moveto("0", "-Width"), lineto("0", "Height+Width"),
            moveto("Width", "Height"), earcto("0", "Height+Width", "Width*0.70711", "Height+Width*0.70711"),
            moveto("Width", "0"), earcto("0", "-Width", "Width*0.70711", "-Width*0.70711")]
    m.geom(rows, nofill=True, comment="Flügel und beide Aufschläge")
    return m


def pocket(file, name_u, names, prompts, keywords, comment, width, double):
    m = door(file, name_u, names, prompts, keywords, comment, width)
    jambs(m)
    if double:
        m.geom(rect("-Width*0.5", "Height*0.35", "0", "Height*0.65") + rect("Width", "Height*0.35", "Width*1.5", "Height*0.65"), noline=True,
               comment="Taschen in der Wand (hell)")
        m.geom(rect("-Width*0.45", "Height*0.45", "Width*0.05", "Height*0.55") + rect("Width*0.95", "Height*0.45", "Width*1.45", "Height*0.55"),
               nofill=True, comment="zwei Türblätter in den Taschen")
    else:
        m.geom(rect("Width", "Height*0.35", "Width*2", "Height*0.65"), noline=True, comment="Tasche in der Wand (hell)")
        m.geom(rect("Width*0.9", "Height*0.45", "Width*1.95", "Height*0.55"), nofill=True, comment="Türblatt in der Tasche")
    return m


def pocket_door():
    return pocket("door_pocket", "Pocket door", kw("Einschubtür", "Pocket door", "Puerta corredera empotrada", "Porta scorrevole a scomparsa",
                                                  "Porte à galandage"),
                  kw("Schiebetür, die in die Wand läuft (Tasche in der Wand); rastet in eine Wand ein.",
                     "Sliding door that runs into the wall (a pocket in the wall); snaps into a wall.",
                     "Puerta corredera que entra en el muro; encaja en un muro.", "Porta scorrevole che rientra nel muro; si inserisce in un muro.",
                     "Porte coulissante qui rentre dans le mur ; s'insère dans un mur."),
                  kw("Einschubtür, Schiebetür, Tasche, in der Wand", "pocket door, sliding door, in the wall", "puerta empotrada, corredera",
                     "porta a scomparsa, scorrevole", "porte à galandage, coulissante"),
                  "Einschubtür (SH-212): 1D quer über die Öffnung; rechts davon eine Tasche in der Wand (hell, so lang wie die Öffnung),\n"
                  "darin das Türblatt halb eingeschoben (Deutung von DIN 1356-1).", 885, False)


def double_pocket_door():
    return pocket("door_pocket_double", "Double pocket door",
                  kw("Doppel-Einschubtür", "Double pocket door", "Puerta corredera empotrada doble", "Porta a scomparsa doppia",
                     "Porte à galandage double"),
                  kw("Zwei Schiebeflügel, die in die Wand laufen; rastet in eine Wand ein.", "Two sliding leaves that run into the wall; snaps into a wall.",
                     "Dos hojas correderas que entran en el muro.", "Due ante scorrevoli che rientrano nel muro.", "Deux vantaux qui rentrent dans le mur."),
                  kw("Doppel-Einschubtür, Schiebetür, zweiflügelig", "double pocket door, sliding, two-leaf", "corredera doble, empotrada",
                     "scorrevole doppia, a scomparsa", "galandage double, coulissante"),
                  "Doppel-Einschubtür (SH-212; Visio: „Doppeleins…“): Taschen zu beiden Seiten, je halb so lang wie die Öffnung, darin\n"
                  "die Türblätter.", 1510, True)


def double_folding_door():
    m = door("door_folding_double", "Double folding door",
             kw("Doppelfalttür", "Double folding door", "Puerta plegable doble", "Porta a soffietto doppia", "Porte accordéon double"),
             kw("Falttür mit zwei Paketen von beiden Laibungen; rastet in eine Wand ein.", "Folding door with two stacks from both jambs; snaps into a wall.",
                "Puerta plegable con dos paquetes; encaja en un muro.", "Porta a soffietto con due pacchi; si inserisce in un muro.",
                "Porte accordéon à deux paquets ; s'insère dans un mur."),
             kw("Doppelfalttür, Falttür, Harmonikatür", "double folding door, bifold, folding", "plegable doble", "soffietto doppio", "accordéon double"),
             "Doppelfalttür (SH-212): von jeder Laibung zwei Paneele im Zickzack, halb gefaltet.", 1760)
    jambs(m)
    z = [("0", "Height"), ("Width*0.125", "Height+Width*0.1"), ("Width*0.25", "Height")]
    z2 = [("Width", "Height"), ("Width*0.875", "Height+Width*0.1"), ("Width*0.75", "Height")]
    m.geom([moveto(*z[0])] + [lineto(*p) for p in z[1:]] + [moveto(*z2[0])] + [lineto(*p) for p in z2[1:]], nofill=True, comment="zwei Pakete")
    return m


def glass_sliding_door():
    m = door("door_glass_sliding", "Glass sliding door",
             kw("Glasschiebetür", "Glass sliding door", "Puerta corredera de vidrio", "Porta scorrevole in vetro", "Porte coulissante vitrée"),
             kw("Hebeschiebetür aus Glas: ein fester und ein schiebbarer Flügel auf zwei Schienen; rastet in eine Wand ein.",
                "Glass sliding door: a fixed and a sliding leaf on two tracks; snaps into a wall.",
                "Puerta corredera de vidrio: una hoja fija y otra corredera.", "Porta scorrevole in vetro: un'anta fissa e una scorrevole.",
                "Porte coulissante vitrée : un vantail fixe et un coulissant."),
             kw("Glasschiebetür, Hebeschiebetür, Terrassentür, Glas", "glass sliding door, patio door, glass", "corredera de vidrio, vidrio",
                "scorrevole in vetro, vetro", "coulissante vitrée, baie, verre"),
             "Glasschiebetür (SH-212): zwei Flügel als Doppellinien (Glas) auf zwei Schienen, überlappend in der Mitte, Pfeil am\n"
             "schiebbaren Flügel (Papiergröße).", 2385, kind=1)
    add_user(m, [S_CELL, ("G", "0.4 mm*User.S", "0.016 in*User.S", "halber Abstand der Glaslinien auf dem Papier")])
    jambs(m)
    rows = []
    for (x0, x1, y) in (("0", "Width*0.55", "Height*0.35"), ("Width*0.45", "Width", "Height*0.65")):
        rows += [moveto(x0, f"{y}-User.G"), lineto(x1, f"{y}-User.G"), moveto(x0, f"{y}+User.G"), lineto(x1, f"{y}+User.G")]
    m.geom(rows, nofill=True, comment="zwei Glasflügel")
    a = "1.2 mm*User.S"
    m.geom([moveto("Width*0.6", "Height*0.65+2 mm*User.S"), lineto("Width*0.85", "Height*0.65+2 mm*User.S"),
            moveto(f"Width*0.6+{a}", f"Height*0.65+2 mm*User.S+{a}*0.5"), lineto("Width*0.6", "Height*0.65+2 mm*User.S"),
            lineto(f"Width*0.6+{a}", f"Height*0.65+2 mm*User.S-{a}*0.5")], nofill=True, comment="Pfeil (Schieberichtung)")
    return m


def up_and_over_door():
    m = door("door_up_and_over", "Up-and-over door",
             kw("Schwingtor", "Up-and-over door", "Puerta basculante", "Porta basculante", "Porte basculante"),
             kw("Garagen-Schwingtor: im Grundriss die geöffnete Lage unter der Decke gestrichelt; rastet in eine Wand ein.",
                "Up-and-over garage door: in the plan its open position under the ceiling dashed; snaps into a wall.",
                "Puerta basculante de garaje: la posición abierta en discontinuo.", "Porta basculante da garage: la posizione aperta tratteggiata.",
                "Porte de garage basculante : la position ouverte en tirets."),
             kw("Schwingtor, Kipptor, Garagentor, Tor", "up-and-over door, garage door, tilting door, gate", "puerta basculante, garaje",
                "porta basculante, garage", "porte basculante, garage"),
             "Schwingtor (SH-212; Visio: „Kipptor“): Laibungen und das Torblatt in der geöffneten Lage (2,00 m tief unter der Decke)\n"
             "als gestrichelter Kasten (Striche als Geometrie, über der Schnittebene; Deutung von DIN 1356-1).", 2500)
    jambs(m)
    rows = []
    d = "2000 mm"
    for k in range(10):
        a, b = k / 10 + 0.01, k / 10 + 0.07
        rows += seg(f"Width*{n(a)}", f"Height+{d}", f"Width*{n(b)}", f"Height+{d}")
    for k in range(6):
        a, b = k / 6 + 0.02, k / 6 + 0.12
        rows += seg("0", f"Height+{d}*{n(a)}", "0", f"Height+{d}*{n(b)}") + seg("Width", f"Height+{d}*{n(a)}", "Width", f"Height+{d}*{n(b)}")
    m.geom(rows, nofill=True, comment="Torblatt geöffnet (gestrichelt)")
    return m


# ------------------------------------------------------------------------------- windows

WIN_KW = kw("Fenster, Verglasung, Grundriss, DIN 1356", "window, glazing, floor plan", "ventana, acristalamiento, plano",
            "finestra, vetrata, pianta", "fenêtre, vitrage, plan")


def window_base(file, name_u, names, prompts, keywords, comment, width):
    m = new_opening(file, name_u, names, prompts, {l: keywords[l] + ", " + WIN_KW[l] for l in LANGS}, comment, width, 2)
    add_user(m, [("G", "0.4 mm*ThePage!DrawingScale/ThePage!PageScale", "0.016 in*ThePage!DrawingScale/ThePage!PageScale",
                  "halber Abstand der Glaslinien, auf dem Papier 0,4 mm")])
    m.geom(rect("0", "0", "Width", "Height"), noline=True, comment="deckt die Wand in der Öffnung ab")
    return m


def glass(x0, x1, y):
    return [moveto(x0, f"{y}+User.G"), lineto(x1, f"{y}+User.G"), moveto(x0, f"{y}-User.G"), lineto(x1, f"{y}-User.G")]


def frame_lines():
    return seg("0", "0", "0", "Height") + seg("Width", "0", "Width", "Height") + seg("0", "0", "Width", "0") + seg("0", "Height", "Width", "Height")


def sliding_window():
    m = window_base("window_sliding", "Sliding window",
                    kw("Schiebefenster", "Sliding window", "Ventana corredera", "Finestra scorrevole", "Fenêtre coulissante"),
                    kw("Schiebefenster: zwei Flügel auf zwei Ebenen, überlappend; rastet in eine Wand ein.",
                       "Sliding window: two sashes on two planes, overlapping; snaps into a wall.",
                       "Ventana corredera: dos hojas superpuestas; encaja en un muro.", "Finestra scorrevole: due ante sovrapposte; si inserisce in un muro.",
                       "Fenêtre coulissante : deux vantaux superposés ; s'insère dans un mur."),
                    kw("Schiebefenster, Schiebeflügel", "sliding window, slider", "ventana corredera", "finestra scorrevole", "fenêtre coulissante"),
                    "Schiebefenster (SH-212): Laibungen, Wandflächen, zwei Glasflügel als Doppellinien, gegeneinander versetzt und in der\n"
                    "Mitte überlappend.", 1510)
    m.geom(frame_lines() + glass("0", "Width*0.55", "Height*0.4") + glass("Width*0.45", "Width", "Height*0.6"), nofill=True,
           comment="Rahmen und zwei versetzte Glasflügel")
    return m


def casement_window():
    m = window_base("window_casement", "Casement window",
                    kw("Flügelfenster", "Casement window", "Ventana batiente", "Finestra a battente", "Fenêtre à battant"),
                    kw("Drehflügelfenster: der Flügel schlägt nach innen auf (Viertelkreis); rastet in eine Wand ein.",
                       "Casement window: the sash opens inwards (quarter circle); snaps into a wall.",
                       "Ventana batiente: la hoja abre hacia dentro.", "Finestra a battente: l'anta si apre verso l'interno.",
                       "Fenêtre à battant : le vantail s'ouvre vers l'intérieur."),
                    kw("Flügelfenster, Drehflügel, Fensterflügel", "casement window, sash, hinged window", "ventana batiente, hoja",
                       "finestra a battente, anta", "fenêtre à battant, vantail"),
                    "Flügelfenster (SH-212; Visio: „Fensterflügel“): Fenster wie aus make_walls.py, dazu der Flügel nach innen mit\n"
                    "Viertelkreis (Deutung; DIN 1356-1 zeigt den Aufschlag nur, wo er gebraucht wird).", 1010)
    m.geom(frame_lines() + glass("0", "Width", "Height*0.5"), nofill=True, comment="Rahmen und Glas")
    r = "Width*0.5"
    m.geom([moveto("0", "Height"), lineto("0", f"Height+{r}"), earcto(r, "Height", f"{r}*0.70711", f"Height+{r}*0.70711"),
            moveto("Width", "Height"), lineto("Width", f"Height+{r}"), earcto(f"Width-{r}", "Height", f"Width-{r}*0.70711", f"Height+{r}*0.70711")],
           nofill=True, comment="zwei Flügel nach innen")
    return m


def bay_window():
    m = window_base("window_bay", "Bay window",
                    kw("Erkerfenster", "Bay window", "Ventana mirador", "Finestra a bovindo", "Fenêtre en saillie"),
                    kw("Erkerfenster: der Erker tritt vor die Außenseite der Wand, verglast auf drei Seiten; rastet in eine Wand ein.",
                       "Bay window: the bay projects beyond the outer face of the wall, glazed on three sides; snaps into a wall.",
                       "Ventana mirador que sobresale del muro, acristalada en tres lados.", "Bovindo che sporge dal muro, vetrato su tre lati.",
                       "Fenêtre en saillie, vitrée sur trois côtés."),
                    kw("Erker, Erkerfenster, Gartenfenster, Bay", "bay window, oriel, garden window", "mirador, ventana saliente", "bovindo, erker",
                       "oriel, bow-window"),
                    "Erkerfenster (SH-212; Visio: „Gartenfenster“): Laibungen, vor der Außenseite (unten) ein Trapez 60 cm tief, seine drei\n"
                    "Seiten verglast (Doppellinien).", 2010)
    d = "600 mm"
    m.geom(seg("0", "0", "0", "Height") + seg("Width", "0", "Width", "Height") + seg("0", "Height", "Width", "Height"), nofill=True,
           comment="Laibungen und Innenseite")
    m.geom([moveto("0", "0"), lineto("Width*0.25", f"-{d}"), lineto("Width*0.75", f"-{d}"), lineto("Width", "0")], nofill=True,
           comment="Erker (Außenkante)")
    m.geom([moveto("Width*0.06", "-User.G*2"), lineto("Width*0.27", f"-{d}+User.G*4"), lineto("Width*0.73", f"-{d}+User.G*4"),
            lineto("Width*0.94", "-User.G*2")], nofill=True, comment="Glas (innere Linie)")
    return m


def panel_window(file, name_u, names, prompts, keywords, comment, width, panel, maxn, curtain):
    m = window_base(file, name_u, names, prompts, keywords, comment, width)
    props(m, [prop("Panels", 2, kw("Felder", "Panels", "Paños", "Campi", "Panneaux"),
                   kw("Anzahl der Felder zwischen den Pfosten (1 bis 30)", "Number of panels between the mullions (1 to 30)",
                      "Número de paños entre montantes (1 a 30)", "Numero di campi tra i montanti (da 1 a 30)",
                      "Nombre de panneaux entre les montants (1 à 30)"), value=str(round(width / panel)), fmt=q("0"))])
    add_user(m, [("N", f"MIN(MAX(INT(Prop.Panels),1),{maxn})", None, "Felder, begrenzt")])
    y = "Height*0.5"
    m.geom(frame_lines() if not curtain else seg("0", "0", "0", "Height") + seg("Width", "0", "Width", "Height"), nofill=True,
           comment="Rahmen" if not curtain else "Anschlüsse")
    m.geom(glass("0", "Width", y), nofill=True, comment="Glas")
    rows = []
    for k in range(1, maxn):
        x = f"Width*MIN({k},User.N-1)/User.N"
        rows += seg(x, f"{y}-User.G*3", x, f"{y}+User.G*3")
    m.geom(rows, nofill=True, comment="Pfosten (über N-1 deckungsgleich mit dem letzten)")
    return m


def curtain_wall():
    return panel_window("curtain_wall", "Curtain wall",
                        kw("Vorhangfassade", "Curtain wall", "Muro cortina", "Facciata continua", "Mur-rideau"),
                        kw("Vorhangfassade: Glas mit Pfosten in gleichen Feldern (Zahl in den Shape-Daten); rastet in eine Wand ein.",
                           "Curtain wall: glazing with mullions in equal panels (number in the shape data); snaps into a wall.",
                           "Muro cortina: vidrio con montantes en paños iguales.", "Facciata continua: vetro con montanti in campi uguali.",
                           "Mur-rideau : vitrage avec montants en panneaux égaux."),
                        kw("Vorhangfassade, Pfosten-Riegel, Glasfassade", "curtain wall, mullion and transom, glass facade", "muro cortina, fachada de vidrio",
                           "facciata continua, vetrata", "mur-rideau, façade vitrée"),
                        "Vorhangfassade (SH-212; Visio: „Vorhangwa…“): 1D über die Öffnung (6,00 m), die Wand dort hell, Glas als Doppellinie\n"
                        "auf der Achse, Pfosten (Striche) in Prop.Panels gleichen Feldern, ohne Wandflächen-Linien.", 6000, 1250, 30, True)


def window_band():
    return panel_window("window_band", "Window band",
                        kw("Fensterband", "Window band", "Ventana corrida", "Finestra a nastro", "Fenêtre en bande"),
                        kw("Fensterband: mehrere Fensterfelder nebeneinander mit Pfosten (Zahl in den Shape-Daten); rastet in eine Wand ein.",
                           "Window band: several window panels side by side with mullions (number in the shape data); snaps into a wall.",
                           "Ventana corrida: varios paños con montantes.", "Finestra a nastro: più campi con montanti.",
                           "Fenêtre en bande : plusieurs panneaux avec montants."),
                        kw("Fensterband, Fensterwand, Reihenfenster", "window band, ribbon window, window wall", "ventana corrida, ventanal",
                           "finestra a nastro, finestratura", "fenêtre en bande, bandeau vitré"),
                        "Fensterband (SH-212; Visio: „Fensterwand“): Fenster wie aus make_walls.py über 4,00 m mit Pfosten in Prop.Panels\n"
                        "gleichen Feldern.", 4000, 1000, 30, False)


# ------------------------------------------------------------------------------- structure

def slab():
    m = Master("slab", "Slab", kw("Bodenplatte", "Slab", "Losa", "Platea", "Dalle"),
               kw("Bodenplatte oder Fundament unter der Schnittebene: gestrichelter Umriss, der Text nennt die Dicke.",
                  "Slab or foundation below the section plane: dashed outline, the text gives the thickness.",
                  "Losa o cimentación bajo el plano de corte: contorno discontinuo, el texto indica el espesor.",
                  "Platea o fondazione sotto il piano di sezione: contorno tratteggiato, il testo indica lo spessore.",
                  "Dalle ou fondation sous le plan de coupe : contour en tirets, le texte indique l'épaisseur."),
               kw("Bodenplatte, Platte, Fundament, Gründung, Rohbau", "slab, base plate, foundation, raft, shell", "losa, cimentación, platea",
                  "platea, fondazione, soletta", "dalle, radier, fondation"),
               comment="Bodenplatte (SH-212; Visio: „Platte“): Rechteck in echter Größe, gestrichelt (verdeckt unter der Schnittebene,\n"
                       "DIN 1356-1), ohne Füllung; Text „Platte d = 25 cm“ aus Prop.Thickness.",
               text=kw("Platte d = {fld 0} cm", "Slab d = {fld 0} cm", "Losa e = {fld 0} cm", "Platea s = {fld 0} cm", "Dalle e = {fld 0} cm"),
               scale="1:50")
    m.cells(Width=RL(6000), Height=RL(4000), LinePattern="2", FillPattern="0")
    m.user([S_CELL])
    props(m, [prop("Thickness", 2, kw("Dicke", "Thickness", "Espesor", "Spessore", "Épaisseur"),
                   kw("Dicke der Platte", "Thickness of the slab", "Espesor de la losa", "Spessore della platea", "Épaisseur de la dalle"),
                   value="250 mm", value_us="10 in", fmt=q("0 u"))])
    from common import number_fields, cm
    number_fields(m, [(*cm("Prop.Thickness"), q("0"))])
    m.connections([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")])
    m.geom(rect("0", "0", "Width", "Height"), nofill=True)
    return m


CEILING_LINES = 40   # grid lines drawn at most in each direction (25 m at 62.5 cm)


def ceiling_grid():
    """(JD47) a suspended ceiling's grid for the reflected ceiling plan (VL-63)"""
    m = Master("ceiling_grid", "Suspended ceiling grid",
               kw("Rasterdecke", "Suspended ceiling grid", "Falso techo modular", "Controsoffitto modulare", "Faux plafond modulaire"),
               kw("Abgehängte Rasterdecke im Deckenspiegel: Raster ab der unteren linken Ecke; Größe und Rastermaß in den Shape-Daten.",
                  "Suspended ceiling grid in the reflected ceiling plan: the grid from the lower left corner; size and grid in the shape data.",
                  "Falso techo modular en el plano de techo: la retícula desde la esquina inferior izquierda; tamaño y módulo en los datos de forma.",
                  "Controsoffitto modulare nella pianta del controsoffitto: la maglia dall'angolo in basso a sinistra; dimensioni e modulo nei dati della forma.",
                  "Faux plafond modulaire dans le plan de plafond : la trame depuis le coin inférieur gauche ; taille et module dans les données de forme."),
               kw("Rasterdecke, Deckenraster, abgehängte Decke, Deckenspiegel, Mineralfaserplatten, Kassettendecke",
                  "suspended ceiling, ceiling grid, drop ceiling, reflected ceiling plan, ceiling tiles",
                  "falso techo, retícula de techo, plano de techo", "controsoffitto, griglia, pianta del controsoffitto",
                  "faux plafond, trame de plafond, plan de plafond"),
               comment="Rasterdecke (JD47, für den Deckenspiegel von VL-63; Visio hat dafür keinen Master im Material): Fläche in echter\n"
                       "Größe (Prop.Length x Prop.Width, SETATREF mit „+0 mm“ wie JD46), Rasterlinien im Abstand Prop.GridX/Prop.GridY ab der\n"
                       f"unteren linken Ecke (höchstens {CEILING_LINES} je Richtung, die übrigen liegen auf dem Rand); ohne Füllung, die Linien aus der\n"
                       "Verbinder-Liste (sichtbar auch in Designs ohne Shape-Linien), dünn und halb durchsichtig, damit die Leuchten und\n"
                       "Luftdurchlässe darauf vorn bleiben.",
               scale="1:50", line_style="Connector", fill_style="Normal", text_style="Normal")
    m.cells(Width=("SETATREF(Prop.Length,SETATREFEVAL(SETATREFEXPR()+0 mm))", "SETATREF(Prop.Length,SETATREFEVAL(SETATREFEXPR()+0 in))"),
            Height=("SETATREF(Prop.Width,SETATREFEVAL(SETATREFEXPR()+0 mm))", "SETATREF(Prop.Width,SETATREFEVAL(SETATREFEXPR()+0 in))"),
            QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", QuickStyleFillMatrix="1", QuickStyleFontMatrix="1",
            FillPattern="0", LineWeight="0.5 pt", LineColorTrans="50%")
    props(m, [prop("Length", 2, kw("Länge", "Length", "Longitud", "Lunghezza", "Longueur"),
                   kw("Länge der Decke (waagrecht)", "Length of the ceiling (horizontal)", "Longitud del techo (horizontal)",
                      "Lunghezza del soffitto (orizzontale)", "Longueur du plafond (horizontale)"), value="5000 mm", value_us="16 ft", fmt=q("0 u"),
                   fmt_us=q("0.## u")),
              prop("Width", 2, kw("Breite", "Width", "Anchura", "Larghezza", "Largeur"),
                   kw("Breite der Decke (senkrecht)", "Width of the ceiling (vertical)", "Anchura del techo (vertical)", "Larghezza del soffitto (verticale)",
                      "Largeur du plafond (verticale)"), value="3750 mm", value_us="12 ft", fmt=q("0 u"), fmt_us=q("0.## u")),
              prop("GridX", 2, kw("Raster waagrecht", "Grid horizontal", "Módulo horizontal", "Modulo orizzontale", "Module horizontal"),
                   kw("Rastermaß waagrecht (Plattenlänge)", "Grid spacing horizontally (tile length)", "Módulo horizontal (longitud de placa)",
                      "Modulo orizzontale (lunghezza del pannello)", "Module horizontal (longueur de dalle)"), value="625 mm", value_us="24 in",
                   fmt=q("0 u"), fmt_us=q("0.## u")),
              prop("GridY", 2, kw("Raster senkrecht", "Grid vertical", "Módulo vertical", "Modulo verticale", "Module vertical"),
                   kw("Rastermaß senkrecht (Plattenbreite)", "Grid spacing vertically (tile width)", "Módulo vertical (anchura de placa)",
                      "Modulo verticale (larghezza del pannello)", "Module vertical (largeur de dalle)"), value="625 mm", value_us="24 in",
                   fmt=q("0 u"), fmt_us=q("0.## u"))])
    m.connections([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")])
    m.geom(rect("0", "0", "Width", "Height"), nofill=True, comment="Rand")
    rows = []
    for i in range(1, CEILING_LINES + 1):
        x = f"MIN(Prop.GridX*{i},Width)"
        rows += seg(x, "0", x, "Height")
    for i in range(1, CEILING_LINES + 1):
        y = f"MIN(Prop.GridY*{i},Height)"
        rows += seg("0", y, "Width", y)
    m.geom(rows, nofill=True, comment="Rasterlinien (die über den Rand reichen, liegen auf ihm)")
    return m


def schedule(file, name_u, names, kind, what, comment):
    from sym_resources import report
    m = report(file, name_u, names, kind, what, comment)
    return m


def door_schedule():
    return schedule("door_schedule", "Door schedule", kw("Türenliste", "Door schedule", "Lista de puertas", "Elenco porte", "Liste des portes"), "Door",
                    kw("Liste aller Türen der Seite (Türen dieser Schablone); JFDiagrammer füllt sie beim Ablegen und Ändern.",
                       "a list of all doors on the page (the doors of this stencil); JFDiagrammer fills it when shapes are dropped or changed.",
                       "lista de todas las puertas de la página; JFDiagrammer la rellena.", "elenco di tutte le porte della pagina; JFDiagrammer lo compila.",
                       "liste de toutes les portes de la page ; JFDiagrammer la remplit."),
                    "Türenliste (SH-212; Visio: „Türenplan“): Textfeld, das die App aus den Shapes mit msvShapeCategories Door der Seite\n"
                    "füllt (legend.rs, lists), eine Zeile je Tür: ihr Text (z. B. T1) und ihr Name.")


def window_schedule():
    return schedule("window_schedule", "Window schedule", kw("Fensterliste", "Window schedule", "Lista de ventanas", "Elenco finestre", "Liste des fenêtres"),
                    "Window",
                    kw("Liste aller Fenster der Seite (Fenster dieser Schablone); JFDiagrammer füllt sie beim Ablegen und Ändern.",
                       "a list of all windows on the page (the windows of this stencil); JFDiagrammer fills it when shapes are dropped or changed.",
                       "lista de todas las ventanas de la página; JFDiagrammer la rellena.", "elenco di tutte le finestre della pagina; JFDiagrammer lo compila.",
                       "liste de toutes les fenêtres de la page ; JFDiagrammer la remplit."),
                    "Fensterliste (SH-212; Visio: „Fensterplan“): wie die Türenliste für msvShapeCategories Window.")


def grid_origin():
    m = paper("grid_origin", "Grid origin", kw("Rasterursprung", "Grid origin", "Origen de la retícula", "Origine della maglia", "Origine de la trame"),
              kw("Ursprung des Achsrasters: Kreis mit Kreuz und den beiden Achsrichtungen; an den Schnittpunkt der ersten Achsen legen.",
                 "Origin of the structural grid: a circle with a cross and both axis directions; place it where the first axes meet.",
                 "Origen de la retícula: círculo con cruz y las dos direcciones de los ejes.", "Origine della maglia: cerchio con croce e le due direzioni degli assi.",
                 "Origine de la trame : cercle avec croix et les deux directions des axes."),
              kw("Rasterursprung, Achsraster, Ursprung, Nullpunkt, Tragwerk", "grid origin, structural grid, origin, datum", "origen, retícula, ejes",
                 "origine, maglia, assi", "origine, trame, axes"),
              "Rasterursprung (SH-212; Visio: „Gitterursprung“): Papiergröße 12 x 12 mm; Kreis mit Kreuz in der unteren linken Ecke\n"
              "(der Ursprung, LocPin), die beiden Achsen nach rechts und oben mit offenen Pfeilen (Deutung).", w=12, h=12,
              points=[("Width*0.25", "Height*0.25")])
    m.cells(LocPinX="Width*0.25", LocPinY="Height*0.25")
    m.geom([ellipse("Width*0.25", "Height*0.25", "Width*0.1", "Height*0.1")], nofill=True, comment="Kreis")
    m.geom(seg("Width*0.08", "Height*0.25", "Width*0.42", "Height*0.25") + seg("Width*0.25", "Height*0.08", "Width*0.25", "Height*0.42"),
           nofill=True, comment="Kreuz")
    m.geom(seg("Width*0.42", "Height*0.25", "Width", "Height*0.25") + seg("Width*0.9", "Height*0.31", "Width", "Height*0.25")
           + seg("Width*0.9", "Height*0.19", "Width", "Height*0.25")
           + seg("Width*0.25", "Height*0.42", "Width*0.25", "Height") + seg("Width*0.19", "Height*0.9", "Width*0.25", "Height")
           + seg("Width*0.31", "Height*0.9", "Width*0.25", "Height"), nofill=True, comment="Achsrichtungen mit Pfeilen")
    return m


def masters():
    w, room, room_l, room_t = copies()
    note = NOTE2
    out = [room, room_l, room_t] + hatched_rooms(room, room_l, room_t)
    out += [copy_of(w["curved_wall"], note), categorised(copy_of(w["double_door"], NOTE), "Door"), unequal_door(), opposed_door(), swing_door(),
            pocket_door(), double_pocket_door(), double_folding_door(), glass_sliding_door(), up_and_over_door(),
            sliding_window(), casement_window(), bay_window(), curtain_wall(), window_band(),
            copy_of(w["opening"], note), slab(), ceiling_grid(), copy_of(w["pillar"], note), copy_of(w["corner_pillar"], note),
            copy_of(w["dimension"], note), copy_of(w["room_dimensions"], note), door_schedule(), window_schedule(), grid_origin()]
    return out


SYMBOLS = masters()

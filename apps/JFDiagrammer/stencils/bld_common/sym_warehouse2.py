# sym_warehouse2.py -- (JD45) SH-191 Lager – Versand und Warenannahme, second part: dock leveller and lift table, a
# container ramp, the doors and the gate of a warehouse (1-D across the opening, they snap into walls like the
# roller shutter of the first part and the doors of JD31), dock seal, wheel guide, impact protection, a skip, a gas
# tank, the 40-foot container and two harbour cranes.  Real size on master pages at 1:50 (common.obj), own plain
# drawings in the furniture style of JD31; the hall wall of the loading bay is at the top.

import math

import make_walls as MW
from common import (kw, more, obj, P, R, C, F, path, box, seg, rect, moveto, lineto, earcto, n, W, H, add_user, q, Master, S_CELL,
                    LANGS, prop, props, toggle_action)
from sym_warehouse import WH_KW

OPENING = "1 Tür, 2 Fenster, 3 Öffnung (diagram_core::plan)"


# ------------------------------------------------------------------------------- helpers

def dashed(p0, p1, k, on=0.6):
    """an open line from p0 to p1 (fractions of the box) as k dashes (a part `on` of each step drawn)"""
    rows = []
    for i in range(k):
        a, b = i / k, (i + on) / k
        rows += seg(W(p0[0] + (p1[0] - p0[0]) * a), H(p0[1] + (p1[1] - p0[1]) * a),
                    W(p0[0] + (p1[0] - p0[0]) * b), H(p0[1] + (p1[1] - p0[1]) * b))
    return rows


def band(pts, t, w, h):
    """the outline of a bar of thickness t (mm) along a polyline pts (mm) with mitred bends, in fractions of w x h"""
    def normal(a, b):
        dx, dy = b[0] - a[0], b[1] - a[1]
        d = math.hypot(dx, dy)
        return (-dy / d, dx / d)
    left, right = [], []
    for i, p in enumerate(pts):
        ns = ([normal(pts[i - 1], p)] if i > 0 else []) + ([normal(p, pts[i + 1])] if i < len(pts) - 1 else [])
        nx, ny = ns[0][0] + ns[-1][0], ns[0][1] + ns[-1][1]
        d = math.hypot(nx, ny)
        nx, ny = nx / d, ny / d
        k = t * 0.5 / (nx * ns[0][0] + ny * ns[0][1])
        left.append((p[0] + nx * k, p[1] + ny * k))
        right.append((p[0] - nx * k, p[1] - ny * k))
    out = [(x / w, y / h) for x, y in left + right[::-1]]
    assert all(-1e-9 <= x <= 1 + 1e-9 and -1e-9 <= y <= 1 + 1e-9 for x, y in out), out
    return [(min(max(x, 0.0), 1.0), min(max(y, 0.0), 1.0)) for x, y in out]


def stadium(a):
    """a figure with half-round ends a (fraction of the width) deep: two quarter arcs per end through the 45° points"""
    c = 0.70711
    d = f"Width*{n(2 * a)}/Height"
    return [moveto(W(a), "0"), lineto(W(1 - a), "0"),
            earcto("Width", H(0.5), W(1 - a + a * c), H(0.5 - 0.5 * c), "0 deg", d),
            earcto(W(1 - a), "Height", W(1 - a + a * c), H(0.5 + 0.5 * c), "0 deg", d),
            lineto(W(a), "Height"),
            earcto("0", H(0.5), W(a - a * c), H(0.5 + 0.5 * c), "0 deg", d),
            earcto(W(a), "0", W(a - a * c), H(0.5 - 0.5 * c), "0 deg", d)]


def opening_door(file, name_u, names, prompts, keywords, comment, width_mm):
    """a door or gate of JD31's model (make_walls.opening_base): 1-D across the opening, snaps into a wall, category
    Door for the door schedule; covers the wall in the opening and draws its jambs"""
    m = Master(file, name_u, names, prompts, more(keywords, WH_KW), comment=comment, scale="1:50")
    MW.opening_base(m, 1, (width_mm, round(width_mm / 25.4)), OPENING)
    add_user(m, [("msvShapeCategories", q("Door"), None, "Türenplan"), S_CELL])
    m.geom(rect("0", "0", "Width", "Height"), noline=True, comment="deckt die Wand in der Öffnung ab")
    m.geom(seg("0", "0", "0", "Height") + seg("Width", "0", "Width", "Height"), nofill=True, comment="Laibungen")
    return m


def hinge_choice(m):
    """hinges at the start or the end of the opening (Prop.HingeRight, context menu): User.Hx, User.Sx"""
    h = MW.SWING["hinge"]
    add_user(m, [("Hx", "IF(Prop.HingeRight,Width,0)", None, "Bänder am Ende (rechts) oder am Anfang"),
                 ("Sx", "IF(Prop.HingeRight,-1,1)", None, "Richtung von den Bändern zur anderen Laibung")])
    props(m, [prop("HingeRight", 3, h["label"], h["prompt"], value="FALSE")])
    m.actions([toggle_action("HingeRight", h["menu"], "HingeRight")])


# ------------------------------------------------------------------------------- loading

def dock_leveller():
    return obj("dock_leveller", "Dock leveller", kw("Ladebrücke", "Dock leveller", "Rampa niveladora", "Rampa di carico livellabile", "Niveleur de quai"),
               kw("Ladebrücke von oben: Plattform in der Grube, vorn das Vorschubblech; die Hallenseite oben",
                  "Dock leveller from above: platform in its pit, the lip at the front; the hall side at the top",
                  "Rampa niveladora vista desde arriba: plataforma en el foso, el labio delante; la nave arriba",
                  "Rampa di carico livellabile vista dall'alto: piattaforma nella fossa, il labbro davanti; il capannone in alto",
                  "Niveleur de quai vu de dessus : plateforme dans la fosse, la lèvre devant ; le bâtiment en haut"),
               more(kw("Ladebrücke, Ladedeck, Überladebrücke", "dock leveller, dock leveler, dock plate", "rampa niveladora, nivelador de muelle",
                       "rampa livellabile, pedana di carico", "niveleur de quai, pont de chargement"), WH_KW),
               "Ladebrücke (SH-191; Visio: „Ladedeck“): Grube 2,10 x 3,00 m (Rahmen als Linie, vorn offen), die Plattform (2,00 x 2,46 m)\n"
               "mit der Scharnierleiste hinten (Linie), vorn mit Fuge das Vorschubblech (0,42 m); die Hallenseite oben.", 2100, 3000,
               filled=[(R(0.03, 0.16, 0.97, 0.98), "Plattform"), (R(0.12, 0.0, 0.88, 0.14), "Vorschubblech")],
               lines=[(path([(0.0, 0.16), (0.0, 1.0), (1.0, 1.0), (1.0, 0.16)]), "Grube (Rahmen), vorn offen"),
                      (seg(W(0.03), H(0.94), W(0.97), H(0.94)), "Scharnierleiste")])


def dock_lift():
    return obj("dock_lift", "Dock lift table", kw("Hubtisch", "Dock lift table", "Mesa elevadora de muelle", "Tavola elevatrice di carico",
                                                  "Table élévatrice de quai"),
               kw("Hubtisch an der Laderampe von oben: Plattform mit Geländer links und rechts, vorn die Überfahrbrücke; die Schere gestrichelt darunter",
                  "Dock lift table from above: platform with railings left and right, the bridge plate at the front; the scissors dashed below",
                  "Mesa elevadora de muelle vista desde arriba: plataforma con barandillas, el puente delante; la tijera discontinua",
                  "Tavola elevatrice di carico vista dall'alto: piattaforma con parapetti, il ponte davanti; le forbici tratteggiate",
                  "Table élévatrice de quai vue de dessus : plateforme avec garde-corps, le pont devant ; les ciseaux en tirets"),
               more(kw("Hubtisch, Hebebühne, Scherenhubtisch, Ladedeck", "lift table, dock lift, scissor lift", "mesa elevadora, plataforma de tijera",
                       "tavola elevatrice, piattaforma a forbice", "table élévatrice, plateforme à ciseaux"), WH_KW),
               "Hubtisch (SH-191; Visio: „Hebebühne f. Ladedeck“): 2,20 x 3,50 m; Plattform 1,94 x 3,04 m, links und rechts das Geländer\n"
               "als schmale Flächen, vorn (unten) die Überfahrbrücke, je mit Fuge; die Schere unter der Plattform gestrichelt (verdeckt,\n"
               "die Striche als Geometrie).", 2200, 3500,
               filled=[(R(0.0, 0.13, 0.04, 1.0), "Geländer links"), (R(0.06, 0.13, 0.94, 1.0), "Plattform"), (R(0.96, 0.13, 1.0, 1.0), "Geländer rechts"),
                       (R(0.1, 0.0, 0.9, 0.11), "Überfahrbrücke")],
               lines=[(dashed((0.16, 0.2), (0.84, 0.93), 9) + dashed((0.16, 0.93), (0.84, 0.2), 9), "Schere (verdeckt, gestrichelt)")])


def container_ramp():
    a = "2 mm*User.S"
    bars = []
    for k in range(1, 12):
        x = W(0.83 * k / 12)
        bars += seg(x, H(0.07), x, H(0.4)) + seg(x, H(0.6), x, H(0.93))
    arrow = [moveto(W(0.04), H(0.5)), lineto(W(0.79), H(0.5)),
             moveto(f"Width*0.79-{a}", f"Height*0.5+{a}*0.45"), lineto(W(0.79), H(0.5)), lineto(f"Width*0.79-{a}", f"Height*0.5-{a}*0.45")]
    return obj("container_ramp", "Container ramp", kw("Containerrampe", "Container ramp", "Rampa para contenedores", "Rampa per container",
                                                     "Rampe pour conteneurs"),
               kw("Fahrbare Containerrampe (Verladerampe) von oben: Schräge mit Gitterrost, ebenes Podest und Auflage zum Container rechts; der Pfeil zeigt bergauf",
                  "Mobile container ramp (yard ramp) from above: slope with grating, level platform and lip towards the container on the right; the arrow points uphill",
                  "Rampa móvil para contenedores vista desde arriba: pendiente con rejilla, plataforma y labio a la derecha; la flecha sube",
                  "Rampa mobile per container vista dall'alto: pendenza con grigliato, piattaforma e labbro a destra; la freccia sale",
                  "Rampe mobile pour conteneurs vue de dessus : pente avec caillebotis, plateforme et lèvre à droite ; la flèche monte"),
               more(kw("Containerrampe, Verladerampe, Überladerampe, mobile Rampe", "container ramp, yard ramp, mobile ramp", "rampa móvil, rampa de carga",
                       "rampa mobile, rampa di carico", "rampe mobile, rampe de chargement"), WH_KW),
               "Containerrampe (SH-191): fahrbare Verladerampe 11,50 x 2,30 m; die Schräge (9,5 m) mit Gitterrost (Linien), das ebene\n"
               "Podest und die Auflage zum Container rechts, die Radabweiser oben und unten als schmale Flächen, alle mit Fugen; der Pfeil\n"
               "zeigt bergauf wie bei der Rampe nach DIN 1356-1 (Spitze in Papiergröße).", 11500, 2300,
               filled=[(R(0.0, 0.07, 0.83, 0.93), "Schräge"), (R(0.835, 0.07, 0.965, 0.93), "Podest"), (R(0.97, 0.15, 1.0, 0.85), "Auflage"),
                       (R(0.0, 0.0, 0.965, 0.05), "Radabweiser unten"), (R(0.0, 0.95, 0.965, 1.0), "Radabweiser oben")],
               lines=[(bars, "Gitterrost"), (arrow, "Pfeil bergauf")])


# ------------------------------------------------------------------------------- doors and gates (1-D, snap into walls)

DA_KW = kw("Pendeltür, Schwingtür, Tür, Grundriss", "double-acting door, swing door, door, floor plan", "puerta de vaivén, puerta, plano",
           "porta a vento, porta va e vieni, porta, pianta", "porte va-et-vient, porte battante, porte, plan")


def swing_door():
    m = opening_door("swing_door", "Double-acting door",
                     kw("Pendeltür einflügelig", "Double-acting door", "Puerta de vaivén", "Porta a vento", "Porte va-et-vient"),
                     kw("Einflügelige Pendeltür nach DIN 1356: der Flügel schlägt zu beiden Seiten auf; rastet in eine Wand ein. Anschlag im Kontextmenü.",
                        "Single-leaf double-acting door after DIN 1356: the leaf swings to both sides; snaps into a wall. Hinges in the context menu.",
                        "Puerta de vaivén de una hoja según DIN 1356: abre hacia ambos lados; encaja en un muro. Bisagras en el menú contextual.",
                        "Porta a vento a un'anta secondo DIN 1356: si apre da entrambi i lati; si inserisce in un muro. Cerniere nel menu contestuale.",
                        "Porte va-et-vient à un vantail selon DIN 1356 : s'ouvre des deux côtés ; s'insère dans un mur. Charnières dans le menu contextuel."),
                     DA_KW,
                     "Pendeltür einflügelig (SH-191; Visio: „Schwingtür 1“): 1D quer über die Öffnung (1,26 m), Height = Wanddicke; der Flügel\n"
                     "als Strich senkrecht zur Wand über beide Wandflächen hinaus, je ein Viertelkreis zur anderen Laibung (Deutung von\n"
                     "DIN 1356-1, wie die Pendeltür in SH-212); Anschlag im Kontextmenü.", 1260)
    hinge_choice(m)
    hx, ox, s, r = "User.Hx", "Width-User.Hx", "User.Sx", "Width"
    m.geom([moveto(hx, f"-{r}"), lineto(hx, f"Height+{r}"),
            moveto(ox, "Height"), earcto(hx, f"Height+{r}", f"{hx}+{s}*{r}*0.70711", f"Height+{r}*0.70711"),
            moveto(ox, "0"), earcto(hx, f"-{r}", f"{hx}+{s}*{r}*0.70711", f"-{r}*0.70711")],
           nofill=True, comment="Flügel (Strich über beide Seiten) und beide Aufschläge")
    return m


def swing_door_double():
    m = opening_door("swing_door_double", "Double-acting double door",
                     kw("Pendeltür zweiflügelig", "Double-acting double door", "Puerta de vaivén de dos hojas", "Porta a vento a due ante",
                        "Porte va-et-vient à deux vantaux"),
                     kw("Zweiflügelige Pendeltür nach DIN 1356: beide Flügel schlagen zu beiden Seiten auf; rastet in eine Wand ein.",
                        "Two-leaf double-acting door after DIN 1356: both leaves swing to both sides; snaps into a wall.",
                        "Puerta de vaivén de dos hojas según DIN 1356: ambas hojas abren hacia los dos lados; encaja en un muro.",
                        "Porta a vento a due ante secondo DIN 1356: entrambe le ante si aprono dai due lati; si inserisce in un muro.",
                        "Porte va-et-vient à deux vantaux selon DIN 1356 : les deux vantaux s'ouvrent des deux côtés ; s'insère dans un mur."),
                     more(kw("zweiflügelig, Doppeltür", "two-leaf, double door", "dos hojas", "due ante", "deux vantaux"), DA_KW),
                     "Pendeltür zweiflügelig (SH-191; Visio: „Schwingtür 2“): 1D quer über die Öffnung (2,01 m, Durchfahrt für Hubwagen);\n"
                     "zwei Flügel mit halber Breite, jeder als Strich senkrecht zur Wand über beide Wandflächen, je zwei Viertelkreise bis zur\n"
                     "Mitte (Deutung von DIN 1356-1).", 2010)
    r = "Width*0.5"
    rows = [moveto("0", f"-{r}"), lineto("0", f"Height+{r}"), moveto("Width", f"-{r}"), lineto("Width", f"Height+{r}")]
    for base, edge, sign in (("Height", f"Height+{r}", "+"), ("0", f"-{r}", "-")):
        far = f"{base}{sign}{r}*0.70711" if base != "0" else f"-{r}*0.70711"
        rows += [moveto(r, base), earcto("0", edge, f"{r}*0.70711", far),
                 moveto(r, base), earcto("Width", edge, f"Width-{r}*0.70711", far)]
    m.geom(rows, nofill=True, comment="zwei Flügel (Striche über beide Seiten) und vier Aufschläge")
    return m


def cold_room_door():
    m = opening_door("cold_room_door", "Cold room door",
                     kw("Kühlraumtür", "Cold room door", "Puerta de cámara frigorífica", "Porta per cella frigorifera", "Porte de chambre froide"),
                     kw("Kühlraumtür (Isoliertür) mit dickem gedämmtem Flügel und Blockzarge; rastet in eine Wand ein. Anschlag und Aufschlagseite im Kontextmenü.",
                        "Cold room door (insulated door) with a thick insulated leaf and block frame; snaps into a wall. Hinges and swing side in the context menu.",
                        "Puerta de cámara frigorífica (aislante) con hoja gruesa y marco de bloque; encaja en un muro. Bisagras y lado en el menú contextual.",
                        "Porta per cella frigorifera (isolata) con anta spessa e telaio a blocco; si inserisce in un muro. Cerniere e lato nel menu contestuale.",
                        "Porte de chambre froide (isotherme) avec vantail épais et huisserie bloc ; s'insère dans un mur. Charnières et côté dans le menu contextuel."),
                     kw("Kühlraumtür, Isoliertür, Kühlzelle, Tiefkühlraum", "cold room door, insulated door, cold store, freezer", "puerta frigorífica, puerta aislante",
                        "porta frigorifera, porta isolata", "porte isotherme, chambre froide"),
                     "Kühlraumtür (SH-191; Visio: „Isoliertür“): 1D quer über die Öffnung (1,20 m); Blockzarge an beiden Laibungen und der\n"
                     "gedämmte Flügel (12 cm dick) als Umrisse, der Flügel senkrecht zur Wand mit Viertelkreis (DIN 1356-1); Anschlag und\n"
                     "Aufschlagseite im Kontextmenü wie bei der Tür aus make_walls.py.", 1200)
    add_user(m, [("Hx", "IF(Prop.HingeRight,Width,0)", None, "Bänder am Ende (rechts) oder am Anfang"),
                 ("Sx", "IF(Prop.HingeRight,-1,1)"),
                 ("F", "IF(Prop.OtherSide,0,Height)", None, "die Wandfläche, zu der die Tür aufschlägt, und die Richtung dorthin"),
                 ("D", "IF(Prop.OtherSide,-1,1)"),
                 ("L", "120 mm", "5 in", "Dicke des gedämmten Flügels und der Zarge")])
    MW.swing_parts(m)
    hx, ox, s = "User.Hx", "Width-User.Hx", "User.Sx"
    m.geom(rect("0", "0", "User.L", "Height") + rect("Width-User.L", "0", "Width", "Height"), nofill=True, comment="Blockzarge")
    xl = f"{hx}+{s}*User.L"
    far = "User.F+User.D*Width"
    m.geom([moveto(hx, "User.F"), lineto(xl, "User.F"), lineto(xl, far), lineto(hx, far), lineto(hx, "User.F")],
           nofill=True, comment="gedämmter Flügel (Umriss)")
    m.geom([moveto(hx, far), earcto(ox, "User.F", f"{hx}+{s}*Width*0.70711", "User.F+User.D*Width*0.70711")],
           nofill=True, comment="Aufschlag (Viertelkreis)")
    return m


def sliding_gate():
    m = opening_door("sliding_gate", "Sliding gate",
                     kw("Schiebetor", "Sliding gate", "Portón corredizo", "Portone scorrevole", "Portail coulissant"),
                     kw("Schiebetor vor der Wand nach DIN 1356; rastet in eine Wand ein. Der Pfeil zeigt die Schieberichtung.",
                        "Sliding gate in front of the wall after DIN 1356; snaps into a wall. The arrow shows the direction.",
                        "Portón corredizo delante del muro según DIN 1356; encaja en un muro. La flecha indica el sentido.",
                        "Portone scorrevole davanti al muro secondo DIN 1356; si inserisce in un muro. La freccia indica il verso.",
                        "Portail coulissant devant le mur selon DIN 1356 ; s'insère dans un mur. La flèche montre le sens."),
                     kw("Tor, Schiebetor, Hallentor, Laufschiene", "gate, sliding gate, sliding door, hall door, track", "portón, puerta corredera, nave",
                        "portone, cancello scorrevole, capannone", "portail, porte coulissante, hall"),
                     "Schiebetor (SH-191): 1D quer über die Öffnung (4,00 m) wie die Schiebetür in SH-212; das Torblatt (8 cm) vor der\n"
                     "Wandfläche, halb über die Öffnung geschoben, und ein Pfeil in Schieberichtung in Papiergröße.", 4000)
    add_user(m, [("L", "80 mm", "3 in", "Dicke des Torblatts")])
    m.geom(rect("Width*0.45", "Height", "Width*1.45", "Height+User.L"), nofill=True, comment="Torblatt vor der Wand")
    a = "1.2 mm*User.S"
    y = "Height+User.L*2+1 mm*User.S"
    m.geom([moveto("Width*0.15", y), lineto("Width*0.4", y),
            moveto(f"Width*0.4-{a}", f"{y}+{a}*0.5"), lineto("Width*0.4", y), lineto(f"Width*0.4-{a}", f"{y}-{a}*0.5")],
           nofill=True, comment="Pfeil (Schieberichtung)")
    return m


# ------------------------------------------------------------------------------- at the dock

def dock_seal():
    return obj("dock_seal", "Dock seal", kw("Torabdichtung", "Dock seal", "Sellador de muelle", "Guarnizione per portone", "Joint de quai"),
               kw("Torabdichtung von oben: zwei Seitenpolster vor der Wand, das obere Polster gestrichelt; die Wand oben",
                  "Dock seal from above: two side pads in front of the wall, the top pad dashed; the wall at the top",
                  "Sellador de muelle visto desde arriba: dos cojines laterales, el superior discontinuo; la pared arriba",
                  "Guarnizione per portone vista dall'alto: due cuscini laterali, quello superiore tratteggiato; la parete in alto",
                  "Joint de quai vu de dessus : deux coussins latéraux, celui du haut en tirets ; le mur en haut"),
               more(kw("Torabdichtung, Torpolster, Verdichtung, Abdichtung", "dock seal, door seal, cushion seal", "sellador de muelle, cojines",
                       "guarnizione, cuscini di tenuta", "joint de quai, coussins d'étanchéité"), WH_KW),
               "Torabdichtung (SH-191; Visio: „Verdichtung“, eine Fehlübersetzung von „Seal“): 3,50 x 0,60 m für ein Tor von 2,94 m; die\n"
               "zwei Seitenpolster (0,28 m) als Flächen, das obere Polster über der Schnittebene gestrichelt (die Striche als\n"
               "Geometrie); die Hallenwand oben (Verbindungspunkt 3).", 3500, 600,
               filled=[(R(0.0, 0.0, 0.08, 1.0), "Seitenpolster links"), (R(0.92, 0.0, 1.0, 1.0), "Seitenpolster rechts")],
               lines=[(dashed((0.1, 0.12), (0.9, 0.12), 12), "oberes Polster (Vorderkante, gestrichelt)")])


def wheel_guide():
    pts = band([(2500, 330), (800, 330), (70, 75)], 110, 2500, 400)
    return obj("wheel_guide", "Wheel guide", kw("Radabweiser", "Wheel guide", "Guía de ruedas", "Guida ruote", "Guide-roues"),
               kw("Radabweiser vor der Laderampe von oben: Stahlrohr mit Einführschräge, führt die Räder des Lkw",
                  "Wheel guide in front of the loading dock from above: steel tube with a flared entry that guides the truck's wheels",
                  "Guía de ruedas delante del muelle vista desde arriba: tubo de acero con entrada abocinada",
                  "Guida ruote davanti alla banchina vista dall'alto: tubo d'acciaio con invito",
                  "Guide-roues devant le quai vu de dessus : tube d'acier avec entrée évasée"),
               more(kw("Radabweiser, Radführung, Radschutz, Einfahrhilfe", "wheel guide, truck guide, wheel guard", "guía de ruedas, guía de camión",
                       "guida ruote, guida camion", "guide-roues, guidage camion"), WH_KW),
               "Radabweiser (SH-191; Visio: „Radschutz“): 2,50 x 0,40 m, Rohr 11 cm, gerade 1,70 m, links die Einführschräge nach unten\n"
               "(weg von der Fahrspur oben), als eine Fläche.", 2500, 400,
               filled=[(P(pts), "Rohr mit Einführschräge")])


def safety_barrier():
    return obj("safety_barrier", "Impact barrier", kw("Anfahrschutz", "Impact barrier", "Barrera antichoque", "Barriera antiurto", "Barrière anti-collision"),
               kw("Anfahrschutzbügel von oben: Rohr zwischen zwei Fußplatten mit Pfosten", "Impact protection bar from above: tube between two base plates with posts",
                  "Barrera antichoque vista desde arriba: tubo entre dos placas con postes", "Barriera antiurto vista dall'alto: tubo tra due piastre con montanti",
                  "Barrière anti-collision vue de dessus : tube entre deux platines avec poteaux"),
               more(kw("Anfahrschutz, Rammschutz, Schutzbügel, Sicherheitsbügel", "impact barrier, crash protection, safety barrier, guard rail",
                       "barrera antichoque, protección, defensa", "barriera antiurto, protezione, paracolpi", "barrière, protection anti-choc, butoir"), WH_KW),
               "Anfahrschutz (SH-191; Visio: „Sicherheits… (2)“, erster Master): Bügel 1,00 x 0,20 m; die Fußplatten (20 x 20 cm) und\n"
               "das Rohr (Ø 76 mm) dazwischen mit Fugen, die Pfosten als Kreise auf den Platten.", 1000, 200,
               filled=[(R(0.0, 0.0, 0.2, 1.0), "Fußplatte links"), (R(0.8, 0.0, 1.0, 1.0), "Fußplatte rechts"), (R(0.21, 0.31, 0.79, 0.69), "Rohr")],
               lines=[(C(0.1, 0.5, 0.038), "Pfosten links"), (C(0.9, 0.5, 0.038), "Pfosten rechts")])


def bollard():
    return obj("bollard", "Bollard", kw("Poller", "Bollard", "Bolardo", "Paletto di protezione", "Borne de protection"),
               kw("Stahlpoller (Rammschutzpfosten) von oben mit Kappe", "Steel bollard (protection post) from above with its cap",
                  "Bolardo de acero visto desde arriba con su tapa", "Paletto di protezione in acciaio visto dall'alto con il tappo",
                  "Borne de protection en acier vue de dessus avec son capuchon"),
               more(kw("Poller, Rammpfosten, Schutzpfosten", "bollard, protection post, safety post", "bolardo, poste", "paletto, dissuasore",
                       "borne, potelet"), WH_KW),
               "Poller (SH-191; Visio: „Sicherheits… (2)“, zweiter Master): Ø 22 cm, die Scheibe mit der Kappe als Kreis.", 220, 220,
               filled=[(C(0.5, 0.5, 0.5), "Poller")], lines=[(C(0.5, 0.5, 0.3), "Kappe")])


# ------------------------------------------------------------------------------- containers and tanks

def skip():
    ends = (seg(W(0.03), H(0.135), W(0.2), H(0.17)) + seg(W(0.03), H(0.865), W(0.2), H(0.83))
            + seg(W(0.97), H(0.135), W(0.8), H(0.17)) + seg(W(0.97), H(0.865), W(0.8), H(0.83)))
    return obj("skip", "Skip", kw("Absetzmulde", "Skip", "Contenedor de escombros", "Benna per rifiuti", "Benne"),
               kw("Absetzmulde von oben: Rand, schräge Stirnwände, Boden und die beiden Aufnahmezapfen",
                  "Skip from above: rim, sloping end walls, floor and the two lifting lugs",
                  "Contenedor de escombros visto desde arriba: borde, paredes inclinadas, fondo y los dos muñones",
                  "Benna per rifiuti vista dall'alto: bordo, pareti inclinate, fondo e i due perni",
                  "Benne vue de dessus : bord, parois inclinées, fond et les deux tourillons"),
               more(kw("Absetzmulde, Mulde, Kippmulde, Abfall, Container", "skip, skip container, dumpster, waste", "contenedor, volquete, residuos",
                       "benna, cassone, rifiuti", "benne, conteneur à déchets, déchets"), WH_KW),
               "Absetzmulde (SH-191; Visio: „Kippmulde“): 7 m³, 3,60 x 1,90 m; der Rand als Fläche mit der Öffnung (Loch), darin mit Fuge\n"
               "der Boden, die schrägen Stirnwände als Linien zu den Ecken, die Aufnahmezapfen links und rechts der Längsseiten.", 3600, 1900,
               filled=[(R(0.0, 0.08, 1.0, 0.92, [box(0.03, 0.135, 0.97, 0.865)]), "Rand mit Öffnung"), (R(0.2, 0.17, 0.8, 0.83), "Boden"),
                       (R(0.46, 0.0, 0.54, 0.05), "Zapfen unten"), (R(0.46, 0.95, 0.54, 1.0), "Zapfen oben")],
               lines=[(ends, "Stirnwände (Kanten)")])


def gas_tank():
    a = 625 / 4900
    return obj("gas_tank", "Gas tank", kw("Gastank", "Gas tank", "Depósito de gas", "Serbatoio del gas", "Citerne de gaz"),
               kw("Liegender Flüssiggastank von oben mit Domdeckel", "Horizontal LPG tank from above with its dome cover",
                  "Depósito de gas licuado horizontal visto desde arriba con la tapa", "Serbatoio GPL orizzontale visto dall'alto con il coperchio",
                  "Citerne de gaz horizontale vue de dessus avec son capot"),
               more(kw("Gastank, Flüssiggas, Propan, Behälter", "gas tank, LPG tank, propane, vessel", "depósito de gas, GLP, propano",
                       "serbatoio, GPL, propano", "citerne, GPL, propane"), WH_KW),
               "Gastank (SH-191): liegender Flüssiggastank 4,9 t (4,90 x 1,25 m) mit gewölbten Böden (Viertelbögen durch den\n"
               "45°-Punkt), die Schweißnähte der Böden als Linien, der Domdeckel (Ø 0,6 m) als Kreis.", 4900, 1250,
               filled=[(stadium(a), "Behälter")],
               lines=[(seg(W(a), "0", W(a), "Height") + seg(W(1 - a), "0", W(1 - a), "Height"), "Schweißnähte"), (C(0.5, 0.5, 0.06), "Domdeckel")])


def container_40():
    lines = []
    for k in range(1, 24):
        lines += seg(W(k / 24), H(0.12), W(k / 24), H(0.88))
    c = 0.0124
    return obj("container_40", "Shipping container 40 ft", kw("Container 40 Fuß", "Shipping container 40 ft", "Contenedor de 40 pies",
                                                             "Container da 40 piedi", "Conteneur 40 pieds"),
               kw("ISO-Container 40 Fuß von oben (12,19 x 2,44 m), die Türen rechts", "ISO container 40 ft from above (12.19 x 2.44 m), doors on the right",
                  "Contenedor ISO de 40 pies visto desde arriba, puertas a la derecha", "Container ISO da 40 piedi visto dall'alto, porte a destra",
                  "Conteneur ISO 40 pieds vu de dessus, portes à droite"),
               more(kw("Container, Seecontainer, ISO-Container, FEU", "container, shipping container, ISO container, FEU", "contenedor, FEU",
                       "container, FEU", "conteneur, EVP"), WH_KW),
               "Container 40 Fuß (SH-191): 12192 x 2438 mm wie der 20-Fuß-Container, Dach mit Sicken (Linien), die vier Eckbeschläge\n"
               "als kleine Flächen, die Türseite rechts.", 12192, 2438,
               filled=[(R(c, 0.06, 1 - c, 0.94), "Dach")] + [(R(x, y, x + c, y + 0.06), None) for x in (0.0, 1 - c) for y in (0.0, 0.94)],
               lines=[(lines, "Sicken"), (seg(W(0.97), H(0.06), W(0.97), H(0.94)), "Türseite")])


# ------------------------------------------------------------------------------- cranes

def container_crane():
    xl, xw, b, j = 15000 / 85000, 45000 / 85000, 1000 / 85000, 50 / 27000
    y0, y1 = 0.3889, 0.6111
    legs = []
    for x in (xl, xw):
        legs += [(R(x - b, 0.0, x + b, y0 - j), None), (R(x - b, y1 + j, x + b, 1.0), None)]
    legs[0] = (legs[0][0], "Fahrwerke mit Portalstützen (land- und wasserseitig), unter dem Ausleger geteilt")
    return obj("container_crane", "Container crane", kw("Containerbrücke", "Container crane", "Grúa portacontenedores", "Gru portacontainer",
                                                       "Portique à conteneurs"),
               kw("Containerbrücke (Kaikran) von oben: Portal auf zwei Schienen, der Ausleger quer über die Kaikante mit Laufkatze, links das Maschinenhaus; die Wasserseite rechts",
                  "Ship-to-shore container crane from above: portal on two rails, the boom across the quay edge with its trolley, the machinery house on the left; the water side on the right",
                  "Grúa portacontenedores de muelle vista desde arriba: pórtico sobre dos carriles, pluma con carro, sala de máquinas; el agua a la derecha",
                  "Gru portacontainer di banchina vista dall'alto: portale su due rotaie, braccio con carrello, sala macchine; l'acqua a destra",
                  "Portique à conteneurs de quai vu de dessus : portique sur deux rails, flèche avec chariot, salle des machines ; l'eau à droite"),
               more(kw("Containerbrücke, Kaikran, Container-Kran, Portalkran, Hafen", "container crane, ship-to-shore crane, STS crane, quay crane, port",
                       "grúa de muelle, grúa STS, puerto", "gru di banchina, gru STS, porto", "portique de quai, grue STS, port"), WH_KW),
               "Containerbrücke (SH-191; Visio: „Container-Kran“): Kaikran 85 x 27 m; die Fahrwerke mit den Portalstützen auf der land- und\n"
               "der wasserseitigen Schiene (Spurweite 30 m, Flächen, unter dem Ausleger geteilt), die Portalriegel als Linien, der Ausleger\n"
               "(6 m breit) quer mit dem Maschinenhaus links (Rückausleger) und der Laufkatze über dem Wasser (Spreader als Loch),\n"
               "die Gelenklinie des Auslegers an der Wasserseite; alles nebeneinander mit Fugen.", 85000, 27000,
               filled=legs + [(R(0.0, 0.36, 0.1, 0.64), "Maschinenhaus"), (R(0.1006, y0, 0.5994, y1), "Ausleger, landseitig"),
                              (R(0.6, 0.37, 0.66, 0.63, [box(0.615, 0.45, 0.645, 0.55)]), "Laufkatze mit Spreader (Loch)"),
                              (R(0.6606, y0, 1.0, y1), "Ausleger, wasserseitig")],
               lines=[(seg(W(xl + b), H(0.2), W(xw - b), H(0.2)) + seg(W(xl + b), H(0.8), W(xw - b), H(0.8)), "Portalriegel"),
                      (seg(W(xw + 0.015), H(y0), W(xw + 0.015), H(y1)), "Gelenk des Auslegers")])


def harbour_crane():
    w, h = 36000.0, 11000.0

    def r(x0, y0, x1, y1, holes=()):
        return R(x0 / w, y0 / h, x1 / w, y1 / h, holes)
    bogies = [(r(x - 1000, y, x + 1000, y + 1000), "Fahrwerke" if (x, y) == (4000, 0) else None) for x in (4000, 14000) for y in (0, 10000)]
    jib = P([(11060 / w, 4700 / h), (34000 / w, 5150 / h), (34000 / w, 5850 / h), (11060 / w, 6300 / h)])
    portal = []
    for y in (500, 10500):
        portal += seg(W(5000 / w), H(y / h), W(13000 / w), H(y / h))
    portal += seg(W(4000 / w), H(1000 / h), W(4000 / w), H(2950 / h)) + seg(W(4000 / w), H(8050 / h), W(4000 / w), H(10000 / h))
    portal += seg(W(14000 / w), H(1000 / h), W(14000 / w), H(4650 / h)) + seg(W(14000 / w), H(6350 / h), W(14000 / w), H(10000 / h))
    return obj("harbour_crane", "Harbour crane", kw("Hafenkran", "Harbour crane", "Grúa portuaria", "Gru portuale", "Grue portuaire"),
               kw("Wippdrehkran auf Portal von oben: vier Fahrwerke, Kranhaus mit Gegengewicht und Führerhaus, Ausleger nach rechts",
                  "Level-luffing portal crane from above: four bogies, machinery house with counterweight and cab, the jib to the right",
                  "Grúa portuaria de pórtico vista desde arriba: cuatro carros, casa de máquinas con contrapeso y cabina, pluma a la derecha",
                  "Gru portuale a portale vista dall'alto: quattro carrelli, cabina macchine con contrappeso, braccio a destra",
                  "Grue portuaire sur portique vue de dessus : quatre bogies, cabine avec contrepoids, flèche à droite"),
               more(kw("Hafenkran, Wippdrehkran, Portaldrehkran, Kran", "harbour crane, level-luffing crane, portal crane, crane",
                       "grúa portuaria, grúa de pórtico", "gru portuale, gru a portale", "grue portuaire, grue sur portique"), WH_KW),
               "Hafenkran (SH-191): Wippdrehkran auf einem Portal, 36 x 11 m (Ausleger 25 m vor der Drehachse); die vier Fahrwerke an den\n"
               "Portalecken (Spur 10 m), der Portalrahmen als Linien (unter dem Kranhaus unterbrochen), das Kranhaus mit Gegengewicht\n"
               "und Führerhaus, der Ausleger verjüngt nach rechts mit dem Kopf; nebeneinander mit Fugen.", 36000, 11000,
               filled=bogies + [(r(0, 3500, 1800, 7500), "Gegengewicht"), (r(1850, 3000, 11000, 8000), "Kranhaus"),
                                (r(9500, 8050, 11000, 9200), "Führerhaus"), (jib, "Ausleger"), (r(34060, 4900, 36000, 6100), "Auslegerkopf")],
               lines=[(portal, "Portalrahmen")])


SYMBOLS = [dock_leveller(), dock_lift(), container_ramp(), swing_door(), swing_door_double(), cold_room_door(), sliding_gate(), dock_seal(),
           wheel_guide(), safety_barrier(), bollard(), skip(), gas_tank(), container_40(), container_crane(), harbour_crane()]

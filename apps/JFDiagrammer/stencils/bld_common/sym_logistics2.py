# sym_logistics2.py -- (JD45) SH-198 Fabrik – Lager und Verteilung (Visio: Produktionsstätte - Lagerhaltung und
# Verteilung), second part: industrial trucks (diesel forklift, order pickers, pallet trucks), a crane fork, belt
# conveyor and roller curve, jib, workshop and gantry cranes, racks and shelving, an aisle and a cable drum.  Real
# size on master pages at 1:50 (common.obj); vehicles drive to +x with the forks at the front, the access side of
# racks and shelving (where one stands) is at the bottom (-y).

from common import kw, more, obj, P, R, C, path, box, seg, moveto, lineto, earcto, n, W, H, arc_pts
from sym_logistics import LG_KW


# ------------------------------------------------------------------------------- helpers

def arrow(x0, y0, x1, y1, a="2 mm*User.S"):
    """an open arrow from (x0, y0) to (x1, y1) (fractions, along x or along y) with its head in paper size"""
    X0, Y0, X1, Y1 = W(x0), H(y0), W(x1), H(y1)
    if y0 == y1:
        s = "-" if x1 > x0 else "+"
        return [moveto(X0, Y0), lineto(X1, Y1), moveto(f"{X1}{s}{a}", f"{Y1}+{a}*0.45"), lineto(X1, Y1), lineto(f"{X1}{s}{a}", f"{Y1}-{a}*0.45")]
    s = "-" if y1 > y0 else "+"
    return [moveto(X0, Y0), lineto(X1, Y1), moveto(f"{X1}+{a}*0.45", f"{Y1}{s}{a}"), lineto(X1, Y1), lineto(f"{X1}-{a}*0.45", f"{Y1}{s}{a}")]


def tine(x0, x1, y0, y1, c=0.02):
    """a fork tine from x0 to its tip at x1 (fractions), chamfered at the tip"""
    d = (y1 - y0) * 0.3
    return P([(x0, y0), (x1 - c, y0), (x1, y0 + d), (x1, y1 - d), (x1 - c, y1), (x0, y1)])


def dashed(p0, p1, k, on=0.6):
    """an open line from p0 to p1 (fractions) as k dashes"""
    rows = []
    for i in range(k):
        a, b = i / k, (i + on) / k
        rows += seg(W(p0[0] + (p1[0] - p0[0]) * a), H(p0[1] + (p1[1] - p0[1]) * a),
                    W(p0[0] + (p1[0] - p0[0]) * b), H(p0[1] + (p1[1] - p0[1]) * b))
    return rows


def quarter_ring(r0, r1):
    """a quarter ring around the lower left corner between the radii r0 and r1 (fractions of width and height),
    the arcs as elliptical arcs through their 45° points (round on a square box)"""
    c, d = 0.70711, "Width/Height"
    return [moveto(W(r0), "0"), lineto(W(r1), "0"), earcto("0", H(r1), W(r1 * c), H(r1 * c), "0 deg", d),
            lineto("0", H(r0)), earcto(W(r0), "0", W(r0 * c), H(r0 * c), "0 deg", d)]


TRUCK_KW = kw("Flurförderzeug, Fahrzeug", "industrial truck, vehicle", "vehículo de manutención", "carrello, veicolo", "chariot, engin de manutention")


# ------------------------------------------------------------------------------- industrial trucks

def forklift_diesel():
    return obj("forklift_diesel", "Diesel forklift", kw("Diesel-Gabelstapler", "Diesel forklift", "Carretilla diésel", "Carrello elevatore diesel",
                                                       "Chariot élévateur diesel"),
               kw("Diesel-Gabelstapler von oben, die Gabel rechts", "Diesel forklift from above, the forks on the right",
                  "Carretilla elevadora diésel vista desde arriba, horquillas a la derecha", "Carrello elevatore diesel dall'alto, forche a destra",
                  "Chariot élévateur diesel vu de dessus, fourches à droite"),
               more(kw("Gabelstapler, Dieselstapler, Verbrenner, Stapler", "forklift, diesel forklift, IC forklift, lift truck", "carretilla diésel, toro",
                       "carrello diesel, muletto", "chariot thermique, chariot diesel"), LG_KW),
               "Diesel-Gabelstapler (SH-198): 3,60 x 1,20 m mit Gabel (1,20 m); Gegengewicht hinten abgeschrägt, Fahrerschutzdach (Loch:\n"
               "Sitz und Lenkrad darunter als Linien), Auspuff als Kreis, die Vorderräder seitlich vorstehend, Hubmast und zwei Zinken,\n"
               "alles nebeneinander mit Fugen.", 3600, 1200,
               filled=[(P([(0.0, 0.24), (0.04, 0.12), (0.14, 0.12), (0.14, 0.88), (0.04, 0.88), (0.0, 0.76)]), "Gegengewicht"),
                       (R(0.15, 0.12, 0.6, 0.88, [box(0.23, 0.25, 0.5, 0.75)]), "Fahrerschutzdach"),
                       (R(0.46, 0.0, 0.58, 0.075), "Vorderrad"), (R(0.46, 0.925, 0.58, 1.0), "Vorderrad"),
                       (R(0.61, 0.04, 0.65, 0.96), "Hubmast"), (tine(0.66, 1.0, 0.2, 0.3), "Zinke"), (tine(0.66, 1.0, 0.7, 0.8), "Zinke")],
               lines=[(R(0.27, 0.36, 0.38, 0.64), "Sitz"), (C(0.45, 0.5, 0.025), "Lenkrad"), (C(0.19, 0.8, 0.012), "Auspuff")])


def order_picker():
    return obj("order_picker", "Order picker", kw("Kommissionierstapler", "Order picker", "Recogepedidos", "Commissionatore verticale",
                                                  "Préparateur de commandes"),
               kw("Vertikal-Kommissionierstapler von oben: Antrieb, Hubmast, Hubkabine für den Fahrer, Gabel mit Radarmen rechts",
                  "Vertical order picker from above: drive unit, mast, elevating cab for the operator, forks with outriggers on the right",
                  "Recogepedidos vertical visto desde arriba: motor, mástil, cabina elevable, horquillas con brazos a la derecha",
                  "Commissionatore verticale visto dall'alto: trazione, montante, cabina elevabile, forche con bracci a destra",
                  "Préparateur de commandes vertical vu de dessus : moteur, mât, cabine élevable, fourches avec bras à droite"),
               more(kw("Kommissionierstapler, Hubkabine, Gabelstapler mit Hubkabine, Kommissionierer", "order picker, elevating cab, picker truck",
                       "recogepedidos, preparador de pedidos", "commissionatore, cabina elevabile", "préparateur de commandes, cabine élevable"), LG_KW),
               "Kommissionierstapler (SH-198; Visio: „Gabelst. mit Hubkabine“): 3,00 x 1,20 m; Antrieb mit Batterie (abgeschrägt),\n"
               "Hubmast, die Hubkabine als Rahmen mit Standfläche (Loch) und Pult (Linie), davor die Gabel (1,15 m) und die beiden\n"
               "Radarme außen, nebeneinander mit Fugen.", 3000, 1200,
               filled=[(P([(0.0, 0.2), (0.05, 0.08), (0.28, 0.08), (0.28, 0.92), (0.05, 0.92), (0.0, 0.8)]), "Antrieb und Batterie"),
                       (R(0.29, 0.04, 0.33, 0.96), "Hubmast"), (R(0.34, 0.06, 0.6, 0.94, [box(0.38, 0.16, 0.56, 0.84)]), "Hubkabine (Rahmen)"),
                       (tine(0.62, 1.0, 0.25, 0.36), "Zinke"), (tine(0.62, 1.0, 0.64, 0.75), "Zinke"),
                       (R(0.62, 0.0, 0.95, 0.1), "Radarm"), (R(0.62, 0.9, 0.95, 1.0), "Radarm")],
               lines=[(R(0.4, 0.3, 0.45, 0.7), "Bedienpult")])


def hand_pallet_truck():
    rollers = R(0.88, 0.07, 0.95, 0.226) + R(0.88, 0.774, 0.95, 0.93)
    return obj("hand_pallet_truck", "Hand pallet truck", kw("Handhubwagen", "Hand pallet truck", "Transpaleta manual", "Transpallet manuale",
                                                           "Transpalette manuel"),
               kw("Handhubwagen von oben: Deichsel mit Griff links, Pumpe, die Gabel rechts", "Hand pallet truck from above: tiller with handle on the left, pump, the forks on the right",
                  "Transpaleta manual vista desde arriba: timón con asa, bomba, horquillas a la derecha",
                  "Transpallet manuale visto dall'alto: timone con maniglia, pompa, forche a destra",
                  "Transpalette manuel vu de dessus : timon avec poignée, pompe, fourches à droite"),
               more(kw("Handhubwagen, Hubwagen, Ameise, Manueller Palettenwagen", "hand pallet truck, pallet jack, pump truck", "transpaleta, traspalé",
                       "transpallet, carrello", "transpalette, tire-palette"), LG_KW),
               "Handhubwagen (SH-198; Visio: „Manueller Palettenwagen“): 1,55 x 0,54 m, Gabel 1,15 m (Zinken 16 cm); Griff, Deichsel\n"
               "(aufgestellt, kurz), Chassis mit Pumpe (Kreis) und die zwei Zinken mit Einfahrschrägen, die Lastrollen als Linien.", 1550, 540,
               filled=[(R(0.0, 0.25, 0.04, 0.75), "Griff"), (R(0.075, 0.44, 0.17, 0.56), "Deichsel"), (R(0.19, 0.03, 0.255, 0.97), "Chassis"),
                       (tine(0.29, 1.0, 0.0, 0.296), "Zinke"), (tine(0.29, 1.0, 0.704, 1.0), "Zinke")],
               lines=[(C(0.2225, 0.5, 0.02), "Pumpe"), (rollers, "Lastrollen")])


def electric_pallet_truck():
    return obj("electric_pallet_truck", "Electric pallet truck", kw("Elektro-Hubwagen", "Electric pallet truck", "Transpaleta eléctrica",
                                                                   "Transpallet elettrico", "Transpalette électrique"),
               kw("Elektro-Hubwagen (Mitgänger) von oben: Deichselkopf links, Antriebsteil mit Batterie, die Gabel rechts",
                  "Electric pallet truck (pedestrian) from above: tiller head on the left, drive unit with battery, the forks on the right",
                  "Transpaleta eléctrica vista desde arriba: timón, unidad motriz con batería, horquillas a la derecha",
                  "Transpallet elettrico visto dall'alto: timone, unità di trazione con batteria, forche a destra",
                  "Transpalette électrique vu de dessus : timon, bloc moteur avec batterie, fourches à droite"),
               more(kw("Elektro-Hubwagen, Hubwagen, Mitgängerhubwagen, Niederhubwagen", "electric pallet truck, power pallet jack, walkie",
                       "transpaleta eléctrica", "transpallet elettrico", "transpalette électrique"), LG_KW),
               "Elektro-Hubwagen (SH-198): 1,75 x 0,72 m, Gabel 1,05 m; Deichselkopf, Deichsel, Antriebsteil (hinten abgeschrägt) mit\n"
               "dem Batteriedeckel als Linie, die zwei Zinken; nebeneinander mit Fugen.", 1750, 720,
               filled=[(R(0.0, 0.3, 0.05, 0.7), "Deichselkopf"), (R(0.08, 0.45, 0.17, 0.55), "Deichsel"),
                       (P([(0.2, 0.12), (0.24, 0.0), (0.37, 0.0), (0.37, 1.0), (0.24, 1.0), (0.2, 0.88)]), "Antriebsteil"),
                       (tine(0.4, 1.0, 0.11, 0.33), "Zinke"), (tine(0.4, 1.0, 0.67, 0.89), "Zinke")],
               lines=[(R(0.26, 0.15, 0.34, 0.85), "Batteriedeckel")])


def crane_fork():
    eye = arc_pts(0.385, 0.5, 0.03, 0.042, 0, 360, 16)[:-1]
    return obj("crane_fork", "Crane fork", kw("Palettengabel", "Crane fork", "Horquilla para grúa", "Forca per gru", "Fourche à palettes pour grue"),
               kw("Palettengabel zum Anhängen an einen Kran, von oben: Rücken, Oberträger mit Aufhängeöse, zwei Zinken rechts",
                  "Pallet fork for a crane hook, from above: back, top beam with suspension eye, two tines on the right",
                  "Horquilla portapalés para grúa vista desde arriba: dorso, viga con ojal, dos púas a la derecha",
                  "Forca portapallet per gru vista dall'alto: dorso, trave con occhiello, due rebbi a destra",
                  "Fourche porte-palettes pour grue vue de dessus : dos, poutre avec anneau, deux bras à droite"),
               more(kw("Palettengabel, Krangabel, Lastaufnahmemittel, Kran", "crane fork, pallet fork, lifting attachment, crane",
                       "horquilla para grúa, accesorio de elevación", "forca per gru, accessorio di sollevamento", "fourche pour grue, accessoire de levage"), LG_KW),
               "Palettengabel (SH-198; Krananbau): 1,40 x 1,00 m, Zinken 1,20 m; der Rücken links, die zwei Zinken außen und der\n"
               "Oberträger in der Mitte mit der Aufhängeöse im Schwerpunkt (Loch), nebeneinander mit Fugen.", 1400, 1000,
               filled=[(R(0.0, 0.0, 0.12, 1.0), "Rücken"), (tine(0.155, 1.0, 0.06, 0.2), "Zinke"), (tine(0.155, 1.0, 0.8, 0.94), "Zinke"),
                       (P(box(0.155, 0.42, 0.62, 0.58), [eye]), "Oberträger mit Öse (Loch)")])


def picking_truck():
    return obj("picking_truck", "Low-level order picker", kw("Kommissionierwagen", "Low-level order picker", "Recogepedidos de bajo nivel",
                                                            "Commissionatore orizzontale", "Préparateur de commandes au sol"),
               kw("Horizontal-Kommissionierer von oben: Antrieb, Fahrerstand, Lastschutzgitter und lange Gabel für zwei Paletten rechts",
                  "Low-level order picker from above: drive unit, operator platform, load backrest and long forks for two pallets on the right",
                  "Recogepedidos de bajo nivel visto desde arriba: motor, plataforma, respaldo de carga, horquillas largas para dos palés",
                  "Commissionatore orizzontale visto dall'alto: trazione, pedana, griglia reggicarico, forche lunghe per due pallet",
                  "Préparateur de commandes au sol vu de dessus : moteur, plateforme, dosseret, longues fourches pour deux palettes"),
               more(kw("Kommissionierwagen, Sammelhubwagen, Horizontalkommissionierer, Kommissionierung", "order picker, low-level picker, picking truck",
                       "recogepedidos, preparación de pedidos", "commissionatore, preparazione ordini", "préparateur, préparation de commandes"), LG_KW),
               "Kommissionierwagen (SH-198; Visio: „Sammelhubwagen“; Deutung: Horizontal-Kommissionierer, ein Niederhubwagen mit\n"
               "Fahrerstand): 3,70 x 0,80 m; Antrieb, Fahrerstand mit Standfläche (Linie), Lastschutzgitter und die Gabel (2,40 m) für\n"
               "zwei Paletten hintereinander, die Teilung als Linie; nebeneinander mit Fugen.", 3700, 800,
               filled=[(P([(0.0, 0.15), (0.04, 0.0), (0.17, 0.0), (0.17, 1.0), (0.04, 1.0), (0.0, 0.85)]), "Antrieb"),
                       (R(0.184, 0.04, 0.3, 0.96), "Fahrerstand"), (R(0.314, 0.0, 0.334, 1.0), "Lastschutzgitter"),
                       (tine(0.348, 1.0, 0.11, 0.33, 0.012), "Zinke"), (tine(0.348, 1.0, 0.67, 0.89, 0.012), "Zinke")],
               lines=[(R(0.2, 0.2, 0.285, 0.8), "Standfläche"), (seg(W(0.674), H(0.11), W(0.674), H(0.33)) + seg(W(0.674), H(0.67), W(0.674), H(0.89)),
                                                                  "Teilung für zwei Paletten")])


# ------------------------------------------------------------------------------- conveyors

def belt_conveyor():
    return obj("belt_conveyor", "Belt conveyor", kw("Gurtförderer", "Belt conveyor", "Cinta transportadora", "Nastro trasportatore", "Convoyeur à bande"),
               kw("Gerader Gurtförderer von oben, Förderrichtung nach rechts", "Straight belt conveyor from above, conveying to the right",
                  "Cinta transportadora recta vista desde arriba, transporte a la derecha", "Nastro trasportatore diritto, trasporto verso destra",
                  "Convoyeur à bande droit vu de dessus, transport vers la droite"),
               more(kw("Gurtförderer, Förderband, Bandförderer, Fördertechnik", "belt conveyor, conveyor belt, materials handling", "cinta transportadora",
                       "nastro trasportatore", "convoyeur à bande, tapis"), LG_KW),
               "Gurtförderer (SH-198; Visio: „Förderband“): 2,00 x 0,60 m; zwei Seitenwangen und der Gurt dazwischen (Flächen mit Fugen),\n"
               "die Trommeln an den Enden als Linien, der Pfeil in Förderrichtung (Spitze in Papiergröße).", 2000, 600,
               filled=[(R(0.0, 0.0, 1.0, 0.07), "Seitenwange"), (R(0.0, 0.155, 1.0, 0.845), "Gurt"), (R(0.0, 0.93, 1.0, 1.0), "Seitenwange")],
               lines=[(seg(W(0.04), H(0.155), W(0.04), H(0.845)) + seg(W(0.96), H(0.155), W(0.96), H(0.845)), "Trommeln"),
                      (arrow(0.3, 0.5, 0.7, 0.5), "Förderrichtung")])


def roller_curve():
    r_in, r0, r1, r_out = 760 / 1460, 820 / 1460, 1400 / 1460, 1.0
    rollers = []
    for k in range(1, 13):
        a = 90.0 * k / 13
        p = arc_pts(0, 0, 840 / 1460, 840 / 1460, a, a, 1)[0]
        q_ = arc_pts(0, 0, 1380 / 1460, 1380 / 1460, a, a, 1)[0]
        rollers += seg(W(p[0]), H(p[1]), W(q_[0]), H(q_[1]))
    m = 0.5 * (r0 + r1)
    return obj("roller_conveyor_curve", "Roller conveyor curve", kw("Rollenbahnkurve", "Roller conveyor curve", "Curva de rodillos", "Curva a rulli",
                                                                   "Courbe à rouleaux"),
               kw("Rollenbahnkurve 90° von oben, die Rollen strahlenförmig; Ein- und Auslauf unten und links",
                  "90° roller conveyor curve from above, the rollers radial; in and out at the bottom and on the left",
                  "Curva de rodillos de 90° vista desde arriba, rodillos radiales", "Curva a rulli a 90° vista dall'alto, rulli radiali",
                  "Courbe à rouleaux à 90° vue de dessus, rouleaux rayonnants"),
               more(kw("Rollenbahn, Kurve, Bogen, Fördertechnik", "roller conveyor, curve, bend, materials handling", "transportador, curva, rodillos",
                       "rulliera, curva", "convoyeur, courbe, rouleaux"), LG_KW),
               "Rollenbahnkurve (SH-198): 90°, Innenradius 0,76 m, Bahnbreite 0,64 m wie die gerade Rollenbahn (0,60 m) mit Wangen;\n"
               "Innen- und Außenwange als Viertelringe (Bögen durch den 45°-Punkt), zwölf Rollen strahlenförmig als Linien; Ein- und\n"
               "Auslauf an den Verbindungspunkten unten und links.", 1460, 1460,
               filled=[(quarter_ring(r_in, r0), "Innenwange"), (quarter_ring(r1, r_out), "Außenwange")],
               lines=[(rollers, "Rollen")],
               points=[(W(m), "0", "0", "1"), ("0", H(m), "1", "0")])


# ------------------------------------------------------------------------------- cranes

def jib_crane(top):
    file = "jib_crane_top" if top else "jib_crane_bottom"
    name_u = "Pillar jib crane top braced" if top else "Pillar jib crane bottom braced"
    names = (kw("Säulenschwenkkran oben abgestützt", "Pillar jib crane, top-braced", "Grúa de columna arriostrada arriba",
                "Gru a bandiera a colonna, tirante in alto", "Potence sur colonne, haubanée en haut") if top else
             kw("Säulenschwenkkran unten abgestützt", "Pillar jib crane, bottom-braced", "Grúa de columna arriostrada abajo",
                "Gru a bandiera a colonna, puntone in basso", "Potence sur colonne, contreventée en bas"))
    what = (kw("Säulenschwenkkran von oben: Fußplatte mit Säule, Ausleger mit Kettenzug nach rechts, die Zugstange über dem Ausleger",
               "Pillar jib crane from above: base plate with pillar, jib with chain hoist to the right, the tie rod above the jib",
               "Grúa giratoria de columna vista desde arriba: placa, columna, pluma con polipasto, tirante encima",
               "Gru a bandiera a colonna vista dall'alto: piastra, colonna, braccio con paranco, tirante sopra",
               "Potence sur colonne vue de dessus : platine, colonne, flèche avec palan, tirant au-dessus") if top else
            kw("Säulenschwenkkran von oben: Fußplatte mit Säule, Ausleger mit Kettenzug nach rechts, die Strebe darunter gestrichelt",
               "Pillar jib crane from above: base plate with pillar, jib with chain hoist to the right, the strut below dashed",
               "Grúa giratoria de columna vista desde arriba: placa, columna, pluma con polipasto, puntal debajo discontinuo",
               "Gru a bandiera a colonna vista dall'alto: piastra, colonna, braccio con paranco, puntone sotto tratteggiato",
               "Potence sur colonne vue de dessus : platine, colonne, flèche avec palan, jambe de force en tirets"))
    brace = ([(seg(W(0.09), H(0.5), W(0.62), H(0.5)), "Zugstange über dem Ausleger")] if top else
             [(dashed((0.13, 0.5), (0.45, 0.5), 6), "Strebe unter dem Ausleger (verdeckt, gestrichelt)")])
    return obj(file, name_u, names, what,
               more(kw("Schwenkkran, Säulenschwenkkran, Auslegerkran, " + ("obenverstrebt" if top else "untenverstrebt"),
                       "jib crane, pillar jib crane, slewing crane, " + ("top-braced" if top else "underbraced"),
                       "grúa giratoria, grúa de columna, pluma", "gru a bandiera, gru a colonna, braccio", "potence, grue pivotante, flèche"), LG_KW),
               ("Säulenschwenkkran oben abgestützt (SH-198; Visio: „Obenverstr. Auslegerkran“): " if top else
                "Säulenschwenkkran unten abgestützt (SH-198; Visio: „Untenverstr. Auslegerkran“): ")
               + "Ausladung 4,00 m, Fußplatte 0,80 x 0,80 m mit\n"
               "der Säule (Kreis), der Ausleger (20 cm) mit dem Kettenzug, nebeneinander mit Fugen; "
               + ("die Zugstange von der Säulenspitze über\ndem Ausleger als Linie (sichtbar)." if top else
                  "die Strebe von der Säule zum Ausleger\nliegt darunter und ist gestrichelt (verdeckt, die Striche als Geometrie)."),
               4400, 800,
               filled=[(R(0.0, 0.0, 0.18, 1.0), "Fußplatte"), (R(0.19, 0.375, 0.69, 0.625), "Ausleger"), (R(0.7, 0.19, 0.79, 0.81), "Kettenzug"),
                       (R(0.8, 0.375, 1.0, 0.625), "Ausleger, Spitze")],
               lines=[(C(0.09, 0.5, 0.037), "Säule")] + brace)


def wall_jib_crane():
    return obj("wall_jib_crane", "Wall jib crane", kw("Wandschwenkkran", "Wall jib crane", "Grúa de pared", "Gru a bandiera a parete", "Potence murale"),
               kw("Wandschwenkkran von oben: Konsole an der Wand links, Ausleger mit Kettenzug nach rechts, die Zugstange darüber",
                  "Wall jib crane from above: bracket on the wall on the left, jib with chain hoist to the right, the tie rod above",
                  "Grúa giratoria de pared vista desde arriba: consola en la pared, pluma con polipasto, tirante",
                  "Gru a bandiera a parete vista dall'alto: mensola a muro, braccio con paranco, tirante",
                  "Potence murale vue de dessus : console au mur, flèche avec palan, tirant"),
               more(kw("Wandschwenkkran, Schwenkkran, Wandkran, Konsolkran", "wall jib crane, wall-mounted jib crane, slewing crane", "grúa de pared, pluma",
                       "gru a parete, braccio", "potence murale, grue pivotante"), LG_KW),
               "Wandschwenkkran (SH-198): Ausladung 4,00 m; die Wandkonsole (0,30 x 0,64 m) links an der Wand (Verbindungspunkt 1), der\n"
               "Ausleger mit dem Kettenzug, nebeneinander mit Fugen; Drehpunkt (Kreis) und Zugstange über dem Ausleger als Linien.", 4300, 800,
               filled=[(R(0.0, 0.1, 0.07, 0.9), "Wandkonsole"), (R(0.08, 0.375, 0.69, 0.625), "Ausleger"), (R(0.7, 0.19, 0.79, 0.81), "Kettenzug"),
                       (R(0.8, 0.375, 1.0, 0.625), "Ausleger, Spitze")],
               lines=[(C(0.035, 0.5, 0.02), "Drehpunkt"), (seg(W(0.035), H(0.5), W(0.6), H(0.5)), "Zugstange")],
               points=[("0", "Height*0.5"), ("Width*0.5", "0"), ("Width", "Height*0.5"), ("Width*0.5", "Height")])


def floor_crane():
    castors = C(0.05, 0.05, 0.022) + C(0.05, 0.95, 0.022) + C(0.95, 0.05, 0.022) + C(0.95, 0.95, 0.022)
    return obj("floor_crane", "Workshop crane", kw("Werkstattkran", "Workshop crane", "Grúa de taller", "Gru da officina", "Grue d'atelier"),
               kw("Fahrbarer Werkstattkran von oben: Fahrgestell in U-Form mit Lenkrollen, Ausleger mit Lasthaken nach rechts",
                  "Mobile workshop crane from above: U-shaped base with castors, boom with load hook to the right",
                  "Grúa de taller móvil vista desde arriba: base en U con ruedas, pluma con gancho a la derecha",
                  "Gru da officina mobile vista dall'alto: base a U con ruote, braccio con gancio a destra",
                  "Grue d'atelier mobile vue de dessus : base en U à roulettes, flèche avec crochet à droite"),
               more(kw("Werkstattkran, Bodenkran, Motorkran, Hydraulikkran", "workshop crane, floor crane, engine hoist, shop crane", "grúa de taller, grúa hidráulica",
                       "gru da officina, gru idraulica", "grue d'atelier, chèvre de levage"), LG_KW),
               "Werkstattkran (SH-198; Visio: „Bodenkran“): 1,60 x 1,00 m; das Fahrgestell in U-Form (eine Fläche) mit den Lenkrollen\n"
               "(Kreise) und der Säule (Linie), der Ausleger und der Hakenblock mit Fugen.", 1600, 1000,
               filled=[(P([(0.0, 0.0), (1.0, 0.0), (1.0, 0.1), (0.16, 0.1), (0.16, 0.9), (1.0, 0.9), (1.0, 1.0), (0.0, 1.0)]), "Fahrgestell (U)"),
                       (R(0.19, 0.44, 0.82, 0.56), "Ausleger"), (R(0.85, 0.38, 0.92, 0.62), "Hakenblock")],
               lines=[(castors, "Lenkrollen"), (R(0.03, 0.4, 0.13, 0.6), "Säule")])


def gantry_crane():
    legs = []
    for x0, x1 in ((0.03, 0.075), (0.97, 0.925)):
        legs += path([(x0, 0.2), (x1, 0.43)]) + path([(x0, 0.8), (x1, 0.57)])
    rails = []
    for x in (0.03, 0.97):
        rails += seg(W(x), "0", W(x), H(0.15)) + seg(W(x), H(0.85), W(x), "Height")
    return obj("gantry_crane", "Gantry crane", kw("Portalkran", "Gantry crane", "Grúa pórtico", "Gru a portale", "Portique"),
               kw("Portalkran von oben: Fahrwerke auf zwei Bodenschienen, Stützen, Brücke mit Katze und Haken",
                  "Gantry crane from above: end carriages on two floor rails, legs, bridge with trolley and hook",
                  "Grúa pórtico vista desde arriba: testeros sobre carriles en el suelo, patas, puente con carro",
                  "Gru a portale vista dall'alto: testate su rotaie a terra, gambe, ponte con carrello",
                  "Portique vu de dessus : sommiers sur rails au sol, palées, pont avec chariot"),
               more(kw("Portalkran, Bockkran, Kran, Katze", "gantry crane, goliath crane, crane, trolley", "grúa pórtico, grúa", "gru a portale, gru",
                       "portique, grue"), LG_KW),
               "Portalkran (SH-198): Spannweite 10 m (x), Fahrwerke 4 m (y); die Fahrwerke links und rechts als Flächen auf den Bodenschienen\n"
               "(Linien, oben und unten weiterlaufend, durchgezogen im Gegensatz zu den Kranbahnen des Brückenkrans), die Stützen als\n"
               "Linien zur Brücke, die Brücke mit der Katze und dem Haken (Loch), nebeneinander mit Fugen.", 10600, 6000,
               filled=[(R(0.0, 0.17, 0.06, 0.83), "Fahrwerk links"), (R(0.94, 0.17, 1.0, 0.83), "Fahrwerk rechts"),
                       (R(0.065, 0.43, 0.445, 0.57), "Brücke links"), (R(0.45, 0.37, 0.55, 0.63, [box(0.48, 0.47, 0.52, 0.53)]), "Katze mit Haken (Loch)"),
                       (R(0.555, 0.43, 0.935, 0.57), "Brücke rechts")],
               lines=[(rails, "Bodenschienen"), (legs, "Stützen")])


# ------------------------------------------------------------------------------- racks and shelving

def mobile_rack():
    t = 5200.0
    j = 50 / t
    rows_ = [(0.0, 1000 / t - j / 2), (1000 / t + j / 2, 2000 / t), (3200 / t, 4200 / t - j / 2), (4200 / t + j / 2, 1.0)]
    filled, lines = [], []
    for k, (y0, y1) in enumerate(rows_):
        filled.append((R(0.0, y0, 0.955, y1), "Regalwagen" if k == 0 else None))
        filled.append((R(0.965, y0 + 0.03, 1.0, y1 - 0.03), "Antriebe" if k == 0 else None))
        ym = 0.5 * (y0 + y1)
        lines += seg("0", H(ym), W(0.955), H(ym))
        for b in range(1, 4):
            lines += seg(W(0.955 * b / 4), H(y0), W(0.955 * b / 4), H(y1))
    rails = []
    for x in (0.1, 0.48, 0.86):
        rails += seg(W(x), H(2000 / t), W(x), H(3200 / t))
    return obj("mobile_rack", "Mobile racking", kw("Verschieberegal", "Mobile racking", "Estantería móvil", "Scaffalatura mobile", "Rayonnage mobile"),
               kw("Verschieberegalanlage von oben: vier doppelseitige Regalwagen auf Schienen, ein Gang offen, die Antriebe rechts",
                  "Mobile racking from above: four double-sided rack carriages on rails, one aisle open, the drives on the right",
                  "Estantería móvil vista desde arriba: cuatro bloques sobre carriles, un pasillo abierto",
                  "Scaffalatura mobile vista dall'alto: quattro blocchi su rotaie, un corridoio aperto",
                  "Rayonnage mobile vu de dessus : quatre blocs sur rails, une allée ouverte"),
               more(kw("Verschieberegal, Fahrregal, Fahrbares Regal, Kompaktregal", "mobile racking, mobile shelving, compact shelving",
                       "estantería móvil, compactos", "scaffalatura mobile, compattabile", "rayonnage mobile, compactus"), LG_KW),
               "Verschieberegal (SH-198; Visio: „Fahrbares Regal“): 5,20 x 5,20 m; vier doppelseitige Regalwagen (je 1,00 m tief, 4 Felder,\n"
               "Mitte und Feldteilung als Linien) dicht an dicht mit Fugen, ein Gang (1,20 m) offen, darin die Schienen als Linien; die\n"
               "Antriebe rechts als kleine Flächen.", 5200, 5200,
               filled=filled, lines=[(lines, "Mitte und Felder"), (rails, "Schienen im Gang")])


def double_shelving():
    return obj("double_shelving", "Double-sided shelving", kw("Standregal", "Double-sided shelving", "Estantería doble", "Scaffale bifronte",
                                                             "Rayonnage double face"),
               kw("Freistehendes Doppelregal von oben, von beiden Seiten zugänglich: zwei Felder je Seite",
                  "Free-standing double-sided shelving from above, open to both sides: two bays per side",
                  "Estantería doble independiente vista desde arriba, accesible por ambos lados",
                  "Scaffale bifronte autoportante visto dall'alto, accessibile dai due lati",
                  "Rayonnage double face autoportant vu de dessus, accessible des deux côtés"),
               more(kw("Standregal, Doppelregal, Regal, freistehend", "shelving, double-sided shelving, free-standing rack", "estantería, doble cara",
                       "scaffale, bifronte", "rayonnage, double face"), LG_KW),
               "Standregal (SH-198; Deutung: freistehendes Doppelregal, von beiden Seiten zugänglich): 2,10 x 1,00 m; zwei Felder je\n"
               "Seite (Fachböden 1,00 x 0,48 m als Flächen mit Fugen), die Rahmen und die Mitte als Linien.", 2100, 1000,
               filled=[(R(x0, y0, x0 + 0.47, y0 + 0.475), "Fachböden" if (x0, y0) == (0.015, 0.0) else None)
                       for x0 in (0.015, 0.515) for y0 in (0.0, 0.525)],
               lines=[(sum([seg(W(x), "0", W(x), "Height") for x in (0.0, 0.5, 1.0)], []), "Rahmen"),
                      (seg("0", H(0.5), "Width", H(0.5)), "Mitte (Rücken an Rücken)")])


def shelving():
    return obj("shelving", "Shelving unit", kw("Fachbodenregal", "Shelving unit", "Estantería de baldas", "Scaffale a ripiani", "Rayonnage à tablettes"),
               kw("Fachbodenregal von oben mit zwei Feldern; die Bedienseite unten", "Shelving unit from above with two bays; the access side at the bottom",
                  "Estantería de baldas vista desde arriba con dos módulos; el acceso abajo",
                  "Scaffale a ripiani visto dall'alto con due campate; l'accesso in basso",
                  "Rayonnage à tablettes vu de dessus avec deux travées ; l'accès en bas"),
               more(kw("Fachbodenregal, Regal, Standardregal, Lagerregal", "shelving, shelving unit, shelf, storage shelf", "estantería, baldas",
                       "scaffale, ripiani", "rayonnage, étagère"), LG_KW),
               "Fachbodenregal (SH-198; Visio: „Standardregal“): 2,10 x 0,50 m, zwei Felder (Fachböden 1,00 m als Flächen mit Fugen), die\n"
               "drei Rahmen als Linien; die Bedienseite unten.", 2100, 500,
               filled=[(R(0.015, 0.0, 0.485, 1.0), "Fachboden"), (R(0.515, 0.0, 0.985, 1.0), "Fachboden")],
               lines=[(sum([seg(W(x), "0", W(x), "Height") for x in (0.0, 0.5, 1.0)], []), "Rahmen")])


def rack_bay():
    w = 2605.0
    lines = []
    for x0 in (0.0, 877.5 / w, 1755 / w):
        lines += R(x0, 0.06, x0 + 756 / w, 0.94)
    u = 94.5 / w
    return obj("rack_bay", "Add-on rack bay", kw("Regalfeld", "Add-on rack bay", "Módulo adicional de estantería", "Campata aggiuntiva", "Travée suivante"),
               kw("Anbaufeld zum Palettenregal von oben: ein Rahmen rechts, die Traversen und drei Paletten; links an ein Regal anreihen",
                  "Add-on bay for the pallet rack from above: one frame on the right, the beams and three pallets; add it on the left to a rack",
                  "Módulo adicional para la estantería de palés: un bastidor a la derecha, largueros y tres palés",
                  "Campata aggiuntiva per la scaffalatura portapallet: una spalla a destra, correnti e tre pallet",
                  "Travée suivante du rayonnage à palettes : un échelle à droite, les lisses et trois palettes"),
               more(kw("Regalfeld, Anbaufeld, Gestellabschnitt, Palettenregal", "rack bay, add-on bay, rack section, pallet rack",
                       "módulo adicional, estantería", "campata, scaffalatura", "travée, rayonnage"), LG_KW),
               "Regalfeld (SH-198; Visio: „Gestellabschnitt“): Anbaufeld zum Palettenregal, 2,605 x 1,10 m; nur der Rahmen rechts (zwei\n"
               "Stützen), die Traversen und drei Paletten (Umrisse) wie beim Palettenregal; links teilt es den Rahmen des Nachbarfelds.",
               2605, 1100,
               filled=[(R(1 - u, 0.0, 1.0, 0.09), "Stützen"), (R(1 - u, 0.91, 1.0, 1.0), None),
                       (R(13.5 / w, 0.0, 1 - u - 13.5 / w, 0.05), "Traverse vorn"), (R(13.5 / w, 0.95, 1 - u - 13.5 / w, 1.0), "Traverse hinten")],
               lines=[(lines, "Paletten")],
               points=[("Width*0.5", "0"), ("Width", "Height*0.5"), ("Width*0.5", "Height"), ("0", "Height*0.5")])


def drawer_rack():
    rails = seg(W(0.04), "0", W(0.04), H(0.5)) + seg(W(0.96), "0", W(0.96), H(0.5))
    return obj("drawer_rack", "Drawer rack", kw("Auszugsregal", "Drawer rack", "Estantería con bandejas extraíbles", "Scaffale a cassetti estraibili",
                                                "Rayonnage à tiroirs"),
               kw("Schwerlast-Auszugsregal von oben, eine Lade nach vorn ausgezogen (Pfeil)", "Heavy-duty drawer rack from above, one drawer pulled out to the front (arrow)",
                  "Estantería con bandejas extraíbles vista desde arriba, una bandeja fuera", "Scaffale a cassetti estraibili visto dall'alto, un cassetto estratto",
                  "Rayonnage à tiroirs vu de dessus, un tiroir sorti"),
               more(kw("Auszugsregal, Schubladenregal, Werkzeugregal, Kranbeschickung", "drawer rack, roll-out rack, pull-out shelf, die storage",
                       "estantería extraíble, bandejas", "scaffale estraibile, cassetti", "rayonnage à tiroirs, tiroir extensible"), LG_KW),
               "Auszugsregal (SH-198): 1,50 x 1,80 m; das Regal (0,90 m tief) mit dem Rahmen als Linie, davor die ausgezogene Lade\n"
               "(Kranbeschickung von oben) mit den Auszugsschienen als Linien und einem Pfeil in Zugrichtung (Spitze in Papiergröße).",
               1500, 1800,
               filled=[(R(0.03, 0.51, 0.97, 1.0), "Regal mit den Laden"), (R(0.07, 0.0, 0.93, 0.48), "ausgezogene Lade")],
               lines=[(path([(0.0, 0.5), (0.0, 1.0), (1.0, 1.0), (1.0, 0.5)]), "Rahmen"), (rails, "Auszugsschienen"),
                      (arrow(0.5, 0.42, 0.5, 0.08), "Zugrichtung")])


def flow_rack():
    lanes, marks = [], []
    for k, (x0, x1) in enumerate(((0.03, 0.32), (0.355, 0.645), (0.68, 0.97))):
        lanes.append((R(x0, 0.03, x1, 0.97), "Bahnen" if k == 0 else None))
        for i in range(1, 12):
            y = H(0.03 + 0.94 * i / 12)
            marks += seg(W(x0 + 0.02), y, W(x0 + 0.07), y) + seg(W(x1 - 0.07), y, W(x1 - 0.02), y)
        cx = 0.5 * (x0 + x1)
        marks += arrow(cx, 0.85, cx, 0.15)
    return obj("flow_rack", "Flow rack", kw("Durchlaufregal", "Flow rack", "Estantería dinámica", "Scaffalatura a gravità", "Rayonnage dynamique"),
               kw("Durchlaufregal von oben: drei geneigte Rollenbahnen, beschickt hinten, entnommen vorn (Pfeile)",
                  "Flow rack from above: three inclined roller lanes, loaded at the back, picked at the front (arrows)",
                  "Estantería dinámica vista desde arriba: tres calles inclinadas de rodillos, carga detrás, recogida delante",
                  "Scaffalatura a gravità vista dall'alto: tre corsie inclinate a rulli, carico dietro, prelievo davanti",
                  "Rayonnage dynamique vu de dessus : trois couloirs inclinés à galets, chargement derrière, prélèvement devant"),
               more(kw("Durchlaufregal, Schräggestell, Fließregal, FIFO", "flow rack, carton flow rack, gravity rack, FIFO", "estantería dinámica, FIFO",
                       "scaffalatura a gravità, FIFO", "rayonnage dynamique, FIFO"), LG_KW),
               "Durchlaufregal (SH-198; Visio: „Schräggestell“): 1,80 x 2,40 m; drei Bahnen (Flächen mit Fugen) im Rahmen (Linie), die\n"
               "Röllchen an beiden Rändern als kurze Linien, je Bahn ein Pfeil von der Beschickung (hinten, oben) zur Entnahme (vorn).",
               1800, 2400,
               filled=lanes,
               lines=[(path([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.0, 0.0)]), "Rahmen"), (marks, "Röllchen und Pfeile")])


def drive_in_rack():
    uw, uh = 100 / 4400, 100 / 6400
    posts = []
    for xc in (0.0, 1 / 3, 2 / 3, 1.0):
        x0 = min(max(xc - uw / 2, 0.0), 1 - uw)
        for k in range(6):
            y0 = min(max(k / 5 - uh / 2, 0.0), 1 - uh)
            posts.append((R(x0, y0, x0 + uw, y0 + uh), "Stützen" if not posts else None))
    rails, arrows = [], []
    for k in range(3):
        for c in (k / 3 + 0.04, (k + 1) / 3 - 0.04):
            rails.append((R(c - 0.009, 0.0, c + 0.009, 1.0), "Auflageschienen" if not rails else None))
        arrows += arrow(k / 3 + 1 / 6, 0.03, k / 3 + 1 / 6, 0.14)
    return obj("drive_in_rack", "Drive-in rack", kw("Einfahrregal", "Drive-in rack", "Estantería compacta drive-in", "Scaffalatura drive-in",
                                                    "Rayonnage par accumulation"),
               kw("Einfahrregal von oben: drei Gassen mit Auflageschienen, der Stapler fährt von vorn ein (Pfeile)",
                  "Drive-in rack from above: three lanes with rails, the forklift drives in from the front (arrows)",
                  "Estantería drive-in vista desde arriba: tres calles con carriles, la carretilla entra por delante",
                  "Scaffalatura drive-in vista dall'alto: tre corsie con guide, il carrello entra davanti",
                  "Rayonnage par accumulation vu de dessus : trois couloirs avec rails, le chariot entre par l'avant"),
               more(kw("Einfahrregal, Drive-in, Kompaktlager, Blocklager", "drive-in rack, drive-in racking, compact storage", "drive-in, almacenaje compacto",
                       "drive-in, stoccaggio compatto", "accumulation, drive-in, stockage compact"), LG_KW),
               "Einfahrregal (SH-198): 4,40 x 6,40 m, drei Gassen (1,47 m) je fünf Paletten tief; die Stützen (10 x 10 cm) und die\n"
               "Auflageschienen (8 cm, neben den Stützen) als Flächen, hinten der Abschluss als Linie, vorn je Gasse ein Pfeil (Einfahrt,\n"
               "Spitze in Papiergröße).",
               4400, 6400,
               filled=posts + rails,
               lines=[(seg("0", "Height", "Width", "Height"), "Abschluss hinten"), (arrows, "Einfahrt")])


def aisle():
    head = [(0.18, 0.5), (0.25, 0.3), (0.25, 0.44), (0.75, 0.44), (0.75, 0.3), (0.82, 0.5), (0.75, 0.7), (0.75, 0.56), (0.25, 0.56), (0.25, 0.7)]

    def draw(m):
        m.cells(LinePattern="2", FillForegnd="LineColor", FillBkgnd="LineColor")
    m = obj("aisle", "Aisle", kw("Regalgang", "Aisle", "Pasillo", "Corsia", "Allée"),
            kw("Gang zwischen Regalen als gestrichelte Fläche mit Doppelpfeil (Fahrweg in beiden Richtungen)",
               "Aisle between racks as a dashed area with a double arrow (traffic in both directions)",
               "Pasillo entre estanterías como superficie discontinua con flecha doble",
               "Corsia tra scaffalature come area tratteggiata con doppia freccia",
               "Allée entre rayonnages, surface en tirets avec double flèche"),
            more(kw("Regalgang, Gang, Fahrweg, Zwischenraum", "aisle, gangway, traffic route, clearance", "pasillo, vía de circulación",
                    "corsia, passaggio", "allée, voie de circulation"), LG_KW),
            "Regalgang (SH-198; Visio: „Zwischenraum“): 10,00 x 3,00 m; der Rand gestrichelt (LinePattern 2, gilt nur für Linien;\n"
            "begründete Ausnahme: der Rand ist der Inhalt und bleibt auch in Designs ohne Shape-Linien sichtbar), die Fläche ohne\n"
            "Füllung (der Boden bleibt sichtbar), in der Mitte ein Doppelpfeil ohne Umriss, gefüllt in der Linienfarbe des Designs wie\n"
            "die Marken der Plansymbole (Fahrweg in beiden Richtungen).",
            10000, 3000, extra=draw)
    m.geom(P(head), noline=True, comment="Doppelpfeil (gefüllt, ohne Umriss)")
    m.geom(P(box(0.0, 0.0, 1.0, 1.0)), nofill=True, comment="Rand (gestrichelt)")
    return m


def cable_drum():
    turns = []
    for k in range(1, 12):
        x = 0.115 + 0.77 * k / 12
        turns += seg(W(x), H(0.06), W(x), H(0.94))
    return obj("cable_drum", "Cable drum", kw("Kabeltrommel", "Cable drum", "Bobina de cable", "Bobina per cavi", "Touret de câble"),
               kw("Stehende Kabeltrommel von oben (Achse waagrecht): zwei Flansche, dazwischen das Kabel",
                  "Standing cable drum from above (axis horizontal): two flanges with the cable between",
                  "Bobina de cable de pie vista desde arriba: dos bridas y el cable", "Bobina per cavi in piedi vista dall'alto: due flange e il cavo",
                  "Touret de câble debout vu de dessus : deux joues et le câble"),
               more(kw("Kabeltrommel, Lagertrommel, Kabelrolle, Spule", "cable drum, cable reel, drum, spool", "bobina, carrete", "bobina, tamburo",
                       "touret, bobine"), LG_KW),
               "Kabeltrommel (SH-198; Visio: „Lagertrommel“): stehend, Ø 1,60 m, Breite 1,10 m, Achse in x; die zwei Flansche und das\n"
               "Kabel dazwischen mit Fugen, die Windungen als Linien quer zur Achse.", 1100, 1600,
               filled=[(R(0.0, 0.0, 0.07, 1.0), "Flansch"), (R(0.115, 0.06, 0.885, 0.94), "Kabel"), (R(0.93, 0.0, 1.0, 1.0), "Flansch")],
               lines=[(turns, "Windungen")])


SYMBOLS = [forklift_diesel(), order_picker(), hand_pallet_truck(), electric_pallet_truck(), crane_fork(), picking_truck(), belt_conveyor(),
           roller_curve(), jib_crane(True), jib_crane(False), wall_jib_crane(), floor_crane(), gantry_crane(), mobile_rack(), double_shelving(),
           shelving(), rack_bay(), drawer_rack(), flow_rack(), drive_in_rack(), aisle(), cable_drum()]

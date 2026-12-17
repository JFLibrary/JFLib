# sym_3d.py -- (JD48) SH-221 Wegbeschreibung 3D, first part (the probe sheet): isometric tiles and things on them.
#
# The view of dir_common/iso.py: the ground in the 2:1 isometric, a cell a diamond 20 x 10 mm (US 0.8 x 0.4 in);
# tiles of one cell (or more) lie on the grid of their diamonds without a gap.  The pin of every master is the middle
# of its ground cell (LocPin), so a shape put on a grid point sits on that cell.  The drawings are own SVGs in the
# tone colours (screen, top, front, side, deep; icon3d_common/tones.inc: tones of the variant colour of the shape's
# quick style): roads 106 (slate: asphalt `side`, pavement `top`, marks `screen`), nature 101, buildings 100, 104, 105,
# vehicles 102, 103.  Ground pieces have no outline (tiles side by side flow into each other); bodies have the fixed
# outline (ink).  Surfaces of one fill in one SVG become sections of one shape and are filled even-odd: they must not
# overlap (a crossing is one outline, not two bands).

import iso as I
from dcommon import kw, svg_master, more, n

ISO_KW = kw("3D, isometrisch, Wegbeschreibung, Anfahrt", "3-D, isometric, directions, map", "3D, isométrico, indicaciones",
            "3D, isometrico, indicazioni", "3D, isométrique, itinéraire")

ROAD_C, NATURE_C, HOUSE_C, PUBLIC_C, SHOP_C, CAR_C, TRAIN_C = 106, 101, 100, 104, 105, 103, 102
A0, A1 = 0.22, 0.78          # the carriageway across a road tile (fractions of the cell)


def iso_master(file, name_u, names, what, keywords, comment, body, cols, rows, height, colour):
    view, vw, vh = I.frame(cols, rows, height)
    svg_text = I.svg_iso(f"{names['en']}, isometric", body(view), vw, vh)
    w, h = I.size_mm(vw, vh)
    prompts = {"de": f"{names['de']}: {what['de']} (isometrisch).", "en": f"{names['en']}: {what['en']} (isometric).",
               "es": f"{names['es']}: {what['es']} (isométrico).", "it": f"{names['it']}: {what['it']} (isometrico).",
               "fr": f"{names['fr']} : {what['fr']} (isométrique)."}
    m = svg_master(file, name_u, names, prompts, more(keywords, ISO_KW), comment, svg_text, w, h, colour=colour)
    gx, gy = view.P(cols * 0.5, rows * 0.5, 0)
    k = 10.0 / I.U
    m.cells(LocPinX=f"Width*{n(gx / vw)}", LocPinY=f"Height*{n(1 - gy / vh)}", LockAspect="1")
    return m


def sidewalk_road_u(view, u0=0.0, u1=1.0):
    """a straight road along u over the cell: pavement on both sides, the carriageway, the dashed centre line"""
    out = I.ground(view, [(u0, 0), (u1, 0), (u1, A0), (u0, A0)], "top")
    out += I.ground(view, [(u0, A1), (u1, A1), (u1, 1), (u0, 1)], "top")
    out += I.ground(view, [(u0, A0), (u1, A0), (u1, A1), (u0, A1)], "side")
    out += I.ground(view, [(u0 + 0.1, 0.48), (u0 + 0.4, 0.48), (u0 + 0.4, 0.52), (u0 + 0.1, 0.52)], "screen")
    out += I.ground(view, [(u0 + 0.6, 0.48), (u0 + 0.9, 0.48), (u0 + 0.9, 0.52), (u0 + 0.6, 0.52)], "screen")
    return out


def swap(uv):
    return [(v, u) for u, v in uv]


def straight_u():
    return iso_master("iso_road_straight_1", "3-D straight road 1",
                      kw("Gerade Straße 1", "Straight road 1", "Carretera recta 1", "Strada diritta 1", "Route droite 1"),
                      kw("Straßenkachel, Fahrbahn nach rechts unten", "road tile, the carriageway to the lower right",
                         "baldosa de carretera hacia abajo a la derecha", "tessera di strada verso il basso a destra",
                         "dalle de route vers le bas à droite"),
                      kw("Straße, gerade, Kachel", "road, straight, tile", "carretera, recta", "strada, diritta", "route, droite"),
                      "Gerade Straße 1 (SH-221, JD48): eine Zelle, Gehwege, Fahrbahn und Mittellinie längs der u-Achse.",
                      sidewalk_road_u, 1, 1, 0, ROAD_C)


def straight_v():
    def body(view):
        out = I.ground(view, swap([(0, 0), (1, 0), (1, A0), (0, A0)]), "top")
        out += I.ground(view, swap([(0, A1), (1, A1), (1, 1), (0, 1)]), "top")
        out += I.ground(view, swap([(0, A0), (1, A0), (1, A1), (0, A1)]), "side")
        out += I.ground(view, swap([(0.1, 0.48), (0.4, 0.48), (0.4, 0.52), (0.1, 0.52)]), "screen")
        out += I.ground(view, swap([(0.6, 0.48), (0.9, 0.48), (0.9, 0.52), (0.6, 0.52)]), "screen")
        return out
    return iso_master("iso_road_straight_2", "3-D straight road 2",
                      kw("Gerade Straße 2", "Straight road 2", "Carretera recta 2", "Strada diritta 2", "Route droite 2"),
                      kw("Straßenkachel, Fahrbahn nach links unten", "road tile, the carriageway to the lower left",
                         "baldosa de carretera hacia abajo a la izquierda", "tessera di strada verso il basso a sinistra",
                         "dalle de route vers le bas à gauche"),
                      kw("Straße, gerade, Kachel", "road, straight, tile", "carretera, recta", "strada, diritta", "route, droite"),
                      "Gerade Straße 2 (SH-221, JD48): wie Gerade Straße 1 längs der v-Achse.", body, 1, 1, 0, ROAD_C)


def crossroads():
    def body(view):
        out = ""
        for u0, v0 in ((0, 0), (A1, 0), (0, A1), (A1, A1)):
            out += I.ground(view, [(u0, v0), (u0 + A0, v0), (u0 + A0, v0 + A0), (u0, v0 + A0)], "top")
        out += I.ground(view, [(A0, 0), (A1, 0), (A1, A0), (1, A0), (1, A1), (A1, A1), (A1, 1), (A0, 1), (A0, A1), (0, A1), (0, A0),
                               (A0, A0)], "side")
        return out
    return iso_master("iso_crossroads", "3-D crossroads",
                      kw("Kreuzungen", "Crossroads", "Cruce", "Incrocio", "Carrefour"),
                      kw("Kreuzung zweier Straßen", "a crossing of two roads", "un cruce de dos carreteras", "un incrocio di due strade",
                         "un croisement de deux routes"),
                      kw("Kreuzung, Straßenkreuzung, Kachel", "crossroads, junction, tile", "cruce, intersección", "incrocio, intersezione",
                         "carrefour, intersection"),
                      "Kreuzungen (SH-221, JD48): die Fahrbahn als ein Kreuz (ein Umriss), Gehwege in den vier Ecken.", body, 1, 1, 0, ROAD_C)


def three_roads():
    def body(view):
        out = I.ground(view, [(0, 0), (1, 0), (1, A0), (0, A0)], "top")
        out += I.ground(view, [(0, A1), (A0, A1), (A0, 1), (0, 1)], "top")
        out += I.ground(view, [(A1, A1), (1, A1), (1, 1), (A1, 1)], "top")
        out += I.ground(view, [(0, A0), (1, A0), (1, A1), (A1, A1), (A1, 1), (A0, 1), (A0, A1), (0, A1)], "side")
        return out
    return iso_master("iso_three_roads", "3-D three roads",
                      kw("Drei Straßen", "Three roads", "Tres carreteras", "Tre strade", "Trois routes"),
                      kw("Einmündung einer Straße", "a T-junction", "una intersección en T", "un incrocio a T", "un carrefour en T"),
                      kw("Einmündung, T-Kreuzung, Kachel", "T-junction, three roads, tile", "intersección en T", "incrocio a T",
                         "carrefour en T"),
                      "Drei Straßen (SH-221, JD48): durchgehende Straße längs u, Abzweig nach links unten (+v); ein Umriss.",
                      body, 1, 1, 0, ROAD_C)


def corner():
    def body(view):
        out = I.ground(view, [(0, 0), (1, 0), (1, A0), (A0, A0), (A0, 1), (0, 1)], "top")
        out += I.ground(view, [(A1, A1), (1, A1), (1, 1), (A1, 1)], "top")
        out += I.ground(view, [(A0, A0), (1, A0), (1, A1), (A1, A1), (A1, 1), (A0, 1)], "side")
        return out
    return iso_master("iso_corner_1", "3-D corner 1",
                      kw("Ecke 1", "Corner 1", "Esquina 1", "Angolo 1", "Angle 1"),
                      kw("Straße um die Ecke", "a road turning a corner", "una carretera en esquina", "una strada ad angolo",
                         "une route en angle"),
                      kw("Ecke, Kurve, Abbiegen, Kachel", "corner, turn, tile", "esquina, giro", "angolo, svolta", "angle, virage"),
                      "Ecke 1 (SH-221, JD48): Fahrbahn von rechts unten (+u) nach links unten (+v), ein Umriss.", body, 1, 1, 0, ROAD_C)


def block():
    def body(view):
        out = I.box(view, 0.12, 0.12, 0.88, 0.88, 0, 1.3)
        out += I.windows(view, "front", 0.12, 0.88, 0.12, 0.88, 0.15, 1.15, 3, 3)
        out += I.windows(view, "side", 0.12, 0.88, 0.12, 0.88, 0.15, 1.15, 3, 3, role="deep")
        return out
    return iso_master("iso_block_1", "3-D block 1",
                      kw("Block 1", "Block 1", "Bloque 1", "Blocco 1", "Bloc 1"),
                      kw("Gebäudeblock mit Fenstern", "a building block with windows", "un bloque de edificios con ventanas",
                         "un blocco di edifici con finestre", "un bloc d'immeubles avec fenêtres"),
                      kw("Block, Gebäude, Haus, Häuserblock", "block, building, house", "bloque, edificio", "blocco, edificio", "bloc, immeuble"),
                      "Block 1 (SH-221, JD48): Quader auf einer Zelle, drei Geschosse mit Fenstern.", body, 1, 1, 1.4, HOUSE_C)


def petrol_station():
    def body(view):
        # the pillars at the left and the right corner (both in sight), the pump in the middle
        out = I.box(view, 0.15, 0.75, 0.25, 0.85, 0, 0.9, top="deep", front="front", side="side")
        out += I.box(view, 0.75, 0.15, 0.85, 0.25, 0, 0.9, top="deep", front="front", side="side")
        out += I.box(view, 0.42, 0.42, 0.58, 0.58, 0, 0.45)
        out += I.box(view, 0.08, 0.08, 0.92, 0.92, 0.9, 1.05, top="top", front="front", side="side")
        return out
    return iso_master("iso_petrol_station_1", "3-D petrol station 1",
                      kw("Tankstelle 1", "Petrol station 1", "Gasolinera 1", "Distributore 1", "Station-service 1"),
                      kw("Tankstelle mit Dach und Zapfsäule", "a filling station with its canopy and a pump",
                         "una gasolinera con marquesina y surtidor", "un distributore con pensilina e colonnina",
                         "une station-service avec auvent et pompe"),
                      kw("Tankstelle, Tanken, Zapfsäule", "petrol station, gas station, pump", "gasolinera, surtidor", "distributore, colonnina",
                         "station-service, pompe"),
                      "Tankstelle 1 (SH-221, JD48): Dach auf zwei Stützen über einer Zapfsäule.", body, 1, 1, 1.1, SHOP_C)


def tree():
    def body(view):
        x, y = view.P(0.5, 0.5, 0)
        out = I.box(view, 0.45, 0.45, 0.55, 0.55, 0, 0.45, top="deep", front="deep", side="deep")
        cx, cy = view.P(0.5, 0.5, 0.85)
        r = I.U * 0.42
        out += f'  <circle class="front" cx="{n(cx)}" cy="{n(cy)}" r="{n(r)}" fill="#ACBFD3"/>\n'
        out += (f'  <path class="top" d="M{n(cx - r * 0.75)} {n(cy - r * 0.1)} A{n(r * 0.8)} {n(r * 0.8)} 0 0 1 {n(cx + r * 0.2)} '
                f'{n(cy - r * 0.8)} A{n(r)} {n(r)} 0 0 0 {n(cx - r * 0.75)} {n(cy - r * 0.1)} Z" fill="#D8E1EA" stroke="none"/>\n')
        return out
    return iso_master("iso_tree", "3-D tree",
                      kw("Baum", "Tree", "Árbol", "Albero", "Arbre"),
                      kw("Laubbaum", "a deciduous tree", "un árbol de hoja caduca", "una latifoglia", "un feuillu"),
                      kw("Baum, Grün, Park", "tree, green, park", "árbol, parque", "albero, parco", "arbre, parc"),
                      "Baum (SH-221, JD48): Stamm und runde Krone über der Mitte einer Zelle.", body, 1, 1, 1.4, NATURE_C)


def car():
    def body(view):
        out = I.box(view, 0.25, 0.38, 0.75, 0.62, 0.04, 0.2)
        out += I.box(view, 0.38, 0.4, 0.66, 0.6, 0.2, 0.32, top="top", front="screen", side="screen")
        return out
    return iso_master("iso_car_1", "3-D car 1",
                      kw("Auto 1", "Car 1", "Coche 1", "Auto 1", "Voiture 1"),
                      kw("Auto längs der u-Achse", "a car along the u axis", "un coche a lo largo del eje u", "un'auto lungo l'asse u",
                         "une voiture le long de l'axe u"),
                      kw("Auto, Pkw, Fahrzeug, Verkehr", "car, vehicle, traffic", "coche, vehículo", "auto, veicolo", "voiture, véhicule"),
                      "Auto 1 (SH-221, JD48): Karosserie und Kabine mit Scheiben, auf der Mitte einer Zelle.", body, 1, 1, 0.4, CAR_C)


SYMBOLS = [straight_u(), straight_v(), crossroads(), three_roads(), corner(), block(), petrol_station(), tree(), car()]

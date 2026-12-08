#!/usr/bin/env python3
# make_map_templates.py -- (JD48) writes the templates of VL-64 (Pläne und Grundrisse: Wegbeschreibung, Wegbeschreibung
# 3D), each template.txt and its starter.  Deterministic; run it after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/templates/make_map_templates.py
#
# Pages: A4 landscape at 1:1 (US Letter landscape), category maps: a directions map is a sketch, not to scale.  The
# starters are laid out in mm; the US starter takes the same drawing in inches scaled to fit (US = 0.92 / 25.4).  The
# template tool joins the roads to each other and to the junction and docks the stations into the metro line
# (diagram_core::plan), as the app does when they are dropped.  The 3-D starter lays isometric tiles of 20 x 10 mm on
# their grid (the pin of a tile is the middle of its ground cell), back to front.

import os

HERE = os.path.dirname(os.path.abspath(__file__))
GEN = "# Erzeugt von templates/make_map_templates.py (JD48) -- nicht von Hand ändern.\n"
LANGS = ("de", "en", "es", "it", "fr")
US = 0.92 / 25.4


def L5(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


def n(x):
    s = f"{x:.4f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def length(cell, v):
    return f"{cell} = {n(v)} mm; {cell}.us = {n(v * US)} in"


PAGE = """[PageSheet]
PageWidth = 297 mm
PageHeight = 210 mm
PageWidth.us = 11 in
PageHeight.us = 8.5 in
PrintPageOrientation = 2
"""


class Starter:
    def __init__(self, name_u, names, descs, comment):
        self.head = GEN + "".join(f"# {l}\n" for l in comment.strip().splitlines())
        self.head += f"starter: {name_u}\n"
        self.head += "".join(f"name.{l}: {names[l]}\n" for l in LANGS)
        self.head += "".join(f"description.{l}: {descs[l]}\n" for l in LANGS)
        self.rows = []

    def row(self, key, *cells):
        pad = " " * (len(key) + 2)
        self.rows.append("\n".join([f"{key}: {cells[0]}"] + [pad + c for c in cells[1:]]))

    def line(self, key, stencil, master, b, e, *more):
        self.row(key, f'Stencil = "{stencil}"; Master = "{master}"', length("BeginX", b[0]) + "; " + length("BeginY", b[1]),
                 length("EndX", e[0]) + "; " + length("EndY", e[1]), *more)

    def at(self, key, stencil, master, p, *more):
        self.row(key, f'Stencil = "{stencil}"; Master = "{master}"', length("PinX", p[0]) + "; " + length("PinY", p[1]), *more)

    def render(self):
        return self.head + "\n[Shapes]\n" + "\n".join(self.rows) + "\n"


def texts(t):
    return [f'Text.{l} = "{t[l]}"' for l in LANGS]


def template(folder, name_u, names, descs, order, stencils, active, starters, default, comment):
    s = GEN + "".join(f"# {l}\n" for l in comment.strip().splitlines())
    s += f"template: {name_u}\nfile: {folder}\n"
    s += "".join(f"name.{l}: {names[l]}\n" for l in LANGS)
    s += "".join(f"description.{l}: {descs[l]}\n" for l in LANGS)
    s += f"category: maps\norder: {order}\nstencils: {', '.join(stencils)}\nactive: {active}\nstarters: {', '.join(starters)}\n"
    if default:
        s += f"default: {default}\n"
    return s + "\n" + PAGE


def write(folder, files):
    d = os.path.join(HERE, folder)
    os.makedirs(d, exist_ok=True)
    for name, text in files.items():
        with open(os.path.join(d, name), "w", encoding="utf-8", newline="\n") as fh:
            fh.write(text)


STREET = {
    "main": L5("Hauptstraße", "Main Street", "Calle Mayor", "Via Principale", "Grande Rue"),
    "station": L5("Bahnhofstraße", "Station Road", "Calle de la Estación", "Via della Stazione", "Rue de la Gare"),
    "park": L5("Am Park", "Park Lane", "Paseo del Parque", "Viale del Parco", "Allée du Parc"),
    "school": L5("Schulweg", "School Lane", "Calle del Colegio", "Via della Scuola", "Rue de l'École"),
    "goal": L5("Am Ziel", "Goal Street", "Calle del Destino", "Via d'Arrivo", "Rue du But"),
}
STOP = {"bf": L5("Bahnhof", "Station", "Estación", "Stazione", "Gare"),
        "rh": L5("Rathaus", "Town Hall", "Ayuntamiento", "Municipio", "Mairie")}
TIP_2D = L5("Tipp: Ziehen Sie Straßen auf die Seite; ihre Enden kleben an Kreuzungen und anderen Straßen, Stationen rasten in die Linie ein. "
            "Diesen Hinweis können Sie löschen.",
            "Tip: Drag roads onto the page; their ends glue to junctions and other roads, stations snap into the line. You can delete this note.",
            "Consejo: arrastre carreteras a la página; sus extremos se pegan a cruces y otras carreteras. Puede eliminar esta nota.",
            "Suggerimento: trascina le strade sulla pagina; le estremità si incollano a incroci e altre strade. Puoi eliminare questa nota.",
            "Astuce : faites glisser des routes sur la page ; leurs extrémités se collent aux carrefours et aux autres routes. "
            "Vous pouvez supprimer cette note.")
TIP_3D = L5("Tipp: Legen Sie Kacheln auf das Raster; der Pin einer Kachel ist die Mitte ihrer Bodenzelle. Diesen Hinweis können Sie löschen.",
            "Tip: Lay tiles on the grid; a tile's pin is the middle of its ground cell. You can delete this note.",
            "Consejo: coloque baldosas en la cuadrícula; el pin de una baldosa es el centro de su celda. Puede eliminar esta nota.",
            "Suggerimento: posa le tessere sulla griglia; il pin di una tessera è il centro della sua cella. Puoi eliminare questa nota.",
            "Astuce : posez les dalles sur la grille ; le repère d'une dalle est le milieu de sa case. Vous pouvez supprimer cette note.")


def tip(st, p, w, h, t):
    st.row("tip", 'Stencil = "callouts"; Master = "Tip"; Tip = TRUE', length("PinX", p[0]) + "; " + length("PinY", p[1]),
           length("Width", w) + "; " + length("Height", h), *texts(t))


def map_starter():
    st = Starter("sample", L5("Beispiel: Anfahrt", "Sample: Directions", "Ejemplo: cómo llegar", "Esempio: come arrivare",
                              "Exemple : plan d'accès"),
                 L5("Eine Wegbeschreibung mit Kreuzung, Einmündung, Kurve, Stadtbahn, Zeichen und Gebäuden bis zum Ziel, zum Abwandeln.",
                    "Directions with a junction, a T-junction, a curve, a metro line, signs and buildings up to the destination, to adapt.",
                    "Indicaciones con cruce, intersección, curva, metro, señales y edificios hasta el destino.",
                    "Indicazioni con incrocio, diramazione, curva, metropolitana, segnali ed edifici fino alla meta.",
                    "Un plan d'accès avec carrefour, embranchement, virage, métro, panneaux et bâtiments jusqu'à la destination."),
                 "Wegbeschreibung (VL-64): Hauptstraße mit 4-Weg-Kreuzung, Einmündung des Schulwegs, Kurve und flexible Straße zum\n"
                 "Ziel, Stadtbahnlinie U2 mit zwei Stationen, Zeichen und markante Gebäude.")
    st.at("junction", "map_roads", "Map 4-way junction", (120, 105))
    st.line("main1", "map_roads", "Map road", (20, 105), (110, 105), *texts(STREET["main"]))
    st.line("main2", "map_roads", "Map road", (130, 105), (230, 105), *texts(STREET["main"]))
    st.line("north", "map_roads", "Map road", (120, 115), (120, 192), *texts(STREET["station"]))
    st.line("south", "map_roads", "Map rounded road", (120, 95), (120, 30), *texts(STREET["park"]))
    st.line("school", "map_roads", "Map road", (205, 40), (205, 105), *texts(STREET["school"]))
    st.at("curve", "map_roads", "Map curve 1", (240, 112.5), "Angle = -90 deg")
    st.line("goal", "map_roads", "Map flexible road", (247.5, 122.5), (259.5, 175), "Controls.Bulge.Y = 9 mm; Controls.Bulge.Y.us = 0.33 in",
            *texts(STREET["goal"]))
    st.line("u2", "map_metro", "Metro line", (25, 165), (205, 165), *texts(L5("U2", "U2", "L2", "M2", "M2")))
    st.line("st1", "map_metro", "Metro station", (68, 165), (72, 165), *texts(STOP["bf"]))
    st.line("st2", "map_metro", "Metro station", (163, 165), (167, 165), *texts(STOP["rh"]))
    st.at("stop", "map_transport", "Stop sign", (212, 93))
    st.at("giveway", "map_transport", "Give way sign", (128, 120))
    st.at("parking", "map_transport", "Parking sign", (232, 168))
    st.at("light", "map_transport", "Traffic light", (110, 117))
    st.at("station", "map_landmarks", "Map train station", (45, 188))
    st.at("townhall", "map_landmarks", "Map town hall", (165, 135))
    st.at("petrol", "map_landmarks", "Map petrol station", (228, 85))
    st.at("tree1", "map_landmarks", "Map deciduous tree", (60, 80))
    st.at("tree2", "map_landmarks", "Map deciduous tree", (80, 78))
    st.at("goalflag", "map_landmarks", "Map destination", (272, 186))
    st.at("north_arrow", "map_landmarks", "Map north arrow", (275, 30))
    st.line("rail", "map_transport", "Map railway", (20, 18), (280, 18))
    tip(st, (60, 45), 70, 22, TIP_2D)
    return st


def cell(u, v):
    """the middle of the ground cell (u, v) on the page (mm): the grid of the 3-D starter"""
    ox, oy = 150.0, 150.0
    return (ox + (u - v) * 10.0, oy - (u + v) * 5.0)


def map3d_starter():
    st = Starter("sample", L5("Beispiel: Anfahrt 3D", "Sample: Directions 3-D", "Ejemplo: cómo llegar 3D", "Esempio: come arrivare 3D",
                              "Exemple : plan d'accès 3D"),
                 L5("Derselbe Ausschnitt als isometrische Wegbeschreibung: Straßen, Kreuzung, Einmündung, Ecke, Gebäude, Bäume, Auto und Ziel.",
                    "The same part of town as isometric directions: roads, crossroads, T-junction, corner, buildings, trees, a car and the goal.",
                    "La misma zona en indicaciones isométricas: carreteras, cruce, intersección, esquina, edificios, árboles y destino.",
                    "La stessa zona come indicazioni isometriche: strade, incrocio, diramazione, angolo, edifici, alberi e meta.",
                    "Le même quartier en plan d'accès isométrique : routes, carrefour, embranchement, angle, bâtiments, arbres et but."),
                 "Wegbeschreibung 3D (VL-64): Kacheln auf dem Raster, von hinten nach vorn, dann Gebäude, Bäume und Auto.")
    ground = []
    for u in range(9):
        ground.append((u, 3, {3: "3-D crossroads", 6: "3-D three roads"}.get(u, "3-D straight road 1")))
    ground.append((9, 3, "3-D corner 1"))
    for v in (0, 1, 2, 4, 5, 6):
        ground.append((3, v, "3-D straight road 2"))
    for v in (4, 5):
        ground.append((6, v, "3-D straight road 2"))
        ground.append((9, v, "3-D straight road 2"))
    ground.sort(key=lambda g: (g[0] + g[1], g[0]))
    for k, (u, v, nu) in enumerate(ground):
        st.at(f"g{k + 1}", "map_directions_3d", nu, cell(u + 0.5, v + 0.5))
    things = [(1, 1, "3-D block 5"), (4, 1, "3-D block 2"), (5, 2, "3-D petrol station 1"), (10, 2, "3-D block 7"), (1, 5, "3-D tree"),
              (2, 5, "3-D tree"), (4, 5, "3-D tree"), (5, 3, "3-D car 1"), (3, 5, "3-D car 2"), (8, 1, "3-D store 1"), (7, 1, "3-D block 1")]
    things.sort(key=lambda g: (g[0] + g[1], g[0]))
    for k, (u, v, nu) in enumerate(things):
        st.at(f"t{k + 1}", "map_directions_3d", nu, cell(u + 0.5, v + 0.5))
    x, y = cell(9.5, 5.5)
    st.at("goalflag", "map_landmarks", "Map destination", (x, y + 4))
    tip(st, (50, 190), 70, 22, TIP_3D)
    return st


def main():
    write("directional_map", {
        "template.txt": template(
            "directional_map", "Directional Map",
            L5("Wegbeschreibung", "Directional Map", "Mapa de indicaciones", "Mappa stradale", "Plan d'accès"),
            L5("Anfahrtsskizzen und Wegbeschreibungen mit Straßen, Kreuzungen, Stadtbahn, Verkehrszeichen und markanten Gebäuden.",
               "Sketch maps and directions with roads, junctions, metro lines, traffic signs and landmarks.",
               "Croquis y mapas de indicaciones con carreteras, cruces, metro, señales y lugares destacados.",
               "Schizzi e mappe stradali con strade, incroci, metropolitana, segnali e luoghi di riferimento.",
               "Croquis et plans d'accès avec routes, carrefours, métro, panneaux et points de repère."),
            90, ["map_roads", "map_transport", "map_landmarks", "map_metro", "map_recreation"], "map_roads", ["sample"], None,
            "Wegbeschreibung (VL-64, JD48): A4 quer 1:1 (US Letter), die Kartenschablonen, Startdiagramm „Beispiel: Anfahrt“."),
        "sample.starter": map_starter().render(),
    })
    write("directional_map_3d", {
        "template.txt": template(
            "directional_map_3d", "3-D Directional Map",
            L5("Wegbeschreibung 3D", "3-D Directional Map", "Mapa de indicaciones 3D", "Mappa stradale 3D", "Plan d'accès 3D"),
            L5("Isometrische Anfahrtsskizzen aus Kacheln: Straßen, Kreuzungen, Gebäude, Bäume und Fahrzeuge.",
               "Isometric sketch maps of tiles: roads, junctions, buildings, trees and vehicles.",
               "Croquis isométricos de baldosas: carreteras, cruces, edificios, árboles y vehículos.",
               "Schizzi isometrici a tessere: strade, incroci, edifici, alberi e veicoli.",
               "Croquis isométriques en dalles : routes, carrefours, bâtiments, arbres et véhicules."),
            91, ["map_directions_3d", "map_landmarks"], "map_directions_3d", ["sample"], None,
            "Wegbeschreibung 3D (VL-64, JD48): A4 quer 1:1 (US Letter), die isometrischen Kacheln, Startdiagramm „Beispiel: Anfahrt 3D“."),
        "sample.starter": map3d_starter().render(),
    })


if __name__ == "__main__":
    main()

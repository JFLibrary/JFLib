#!/usr/bin/env python3
# make_bld_templates.py -- (JD45) writes the templates of VL-63 (Pläne und Grundrisse: Deckenspiegel, Lageplan,
# Raumplan, Fabrikplan, Sicherheits- und Zutrittsplan; the Flucht- und Rettungsplan of VL-63 is JD34's escape_plan),
# each template.txt and its starter.  Deterministic; run it after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/templates/make_bld_templates.py
#
# Pages: A3 landscape like the plans of JD31 and JD34 (category maps); the ceiling plan at 1:50 (US 1/4" = 1'-0"), the
# site plan at 1:200 (US 1/16" = 1'-0"), the others at 1:100 (US 1/8" = 1'-0").  The starters are laid out in mm and the
# US starter takes the same drawing in inches, scaled to fit (make_plan_templates.US = 0.9 / 25.4).  The template tool
# glues the walls to each other and puts the doors and windows into them (diagram_core::plan).
#
# (JD47) The site plan takes the outdoor stencils (Außenanlagen: ways, parking, planting, fences) and its starter shows
# them; the ceiling plan takes the suspended ceiling grid (Wände, Rohbau und Tragwerk) and the air terminals of JD44.

from make_plan_templates import Starter, L5, length, write, LANGS, n

GEN = "# Erzeugt von templates/make_bld_templates.py (JD45) -- nicht von Hand ändern.\n"


def page(scale_m, scale_us_in):
    """A3 landscape at 1:scale_m (metric), Tabloid at scale_us_in inches = 1 foot (US)"""
    w, h = 420 * scale_m, 297 * scale_m
    uw, uh = 17 * 12 / scale_us_in, 11 * 12 / scale_us_in
    return (f"[PageSheet]\nPageWidth = {w} mm\nPageHeight = {h} mm\nPageScale = 1 mm\nDrawingScale = {scale_m} mm\nDrawingScaleType = 4\n"
            f"PageWidth.us = {n(uw)} in\nPageHeight.us = {n(uh)} in\nPageScale.us = {scale_us_in} in\nDrawingScale.us = 12 in\n"
            f"DrawingScaleType.us = 1\nPrintPageOrientation = 2\n")


# (JD51) the context register a template brings (VL-04): Plan (building plans), its space plan form,
# Verfahrenstechnik
REGISTERS = {'ceiling_plan': 'plan', 'plant_layout': 'plan', 'security_plan': 'plan', 'space_plan': 'space_plan'}


def template(folder, name_u, names, descs, order, stencils, active, starters, pg, comment):
    s = GEN + "".join(f"# {l}\n" for l in comment.strip().splitlines())
    s += f"template: {name_u}\nfile: {folder}\n"
    s += "".join(f"name.{l}: {names[l]}\n" for l in LANGS)
    s += "".join(f"description.{l}: {descs[l]}\n" for l in LANGS)
    s += f"category: maps\norder: {order}\nstencils: {', '.join(stencils)}\nactive: {active}\n"
    # (JD51) the register Plan or Verfahrenstechnik (templates/README.md, registers)
    if folder in REGISTERS:
        s += f"registers: {REGISTERS[folder]}\n"
    if starters:
        s += f"starters: {', '.join(starters)}\n"
    return s + "\n" + pg


def starter(name_u, names, descs, comment):
    st = Starter(name_u, names, descs, comment)
    st.head = st.head.replace("# Erzeugt von templates/make_plan_templates.py (JD31) -- nicht von Hand ändern.\n", GEN)
    return st


def sized(w, h):
    return length("Width", w) + "; " + length("Height", h)


def texts(t):
    return [f'Text.{l} = "{t[l]}"' for l in LANGS]


def label(st, key, p, w, h, t):
    st.row(key, 'Stencil = "standard"; Master = "Text box"', length("PinX", p[0]) + "; " + length("PinY", p[1]), sized(w, h), *texts(t))


def tip(st, p, w, h, t):
    st.row("tip", 'Stencil = "callouts"; Master = "Tip"; Tip = TRUE', length("PinX", p[0]) + "; " + length("PinY", p[1]), sized(w, h), *texts(t))


def walls(st, stencil, pts, t, prefix="wall"):
    """walls round a closed polygon (drawing mm), thickness t mm"""
    us = {365: "14 in", 300: "12 in", 240: "9.5 in", 175: "7 in", 115: "4.5 in"}[t]
    wall = "Wall (structure)" if stencil == "bld_structure" else "Wall"
    for i in range(len(pts)):
        st.line(f"{prefix}{i + 1}", stencil, wall, pts[i], pts[(i + 1) % len(pts)], f"Prop.Thickness = {t} mm; Prop.Thickness.us = {us}")


def inner(st, key, stencil, b, e, t):
    us = {365: "14 in", 240: "9.5 in", 175: "7 in", 115: "4.5 in"}[t]
    st.line(key, stencil, "Wall", b, e, f"Prop.Thickness = {t} mm; Prop.Thickness.us = {us}")


# ------------------------------------------------------------------------------- Deckenspiegel (1:50)

def ceiling_starter():
    st = starter("sample", L5("Beispiel: Büro", "Sample: Office", "Ejemplo: oficina", "Esempio: ufficio", "Exemple : bureau"),
                 L5("Ein Deckenspiegel eines Büros im Maßstab 1:50: Rasterdecke, Leuchten, Luftdurchlässe, Notleuchte, Rauchmelder und ein Schacht, zum Abwandeln.",
                    "A reflected ceiling plan of an office at 1:50: suspended ceiling grid, luminaires, air terminals, an emergency luminaire, smoke detectors and a shaft, to adapt.",
                    "Un plano de techo de una oficina a escala 1:50: falso techo modular, luminarias, difusores, luz de emergencia, detectores y un patinillo.",
                    "Una pianta del controsoffitto di un ufficio in scala 1:50: controsoffitto modulare, corpi illuminanti, diffusori, lampada di emergenza, rivelatori e un cavedio.",
                    "Un plan de plafond d'un bureau à l'échelle 1:50 : faux plafond modulaire, luminaires, diffuseurs, bloc de secours, détecteurs et une gaine."),
                 "Startdiagramm „Beispiel: Büro“ (VL-63, JD45): ein Büro 9,00 x 6,00 m (Wände aus Wände, Rohbau und Tragwerk),\n"
                 "die Decke von unten gesehen: (JD47) Rasterdecke 625 x 625 mm über dem ganzen Raum, darauf Leuchten in jeder dritten\n"
                 "Platte (Raster 1,875 m), zwei Zuluft- und ein Abluftdurchlass (Luftdurchlässe und Gitter, JD44), Notleuchte über der\n"
                 "Tür, zwei Rauchmelder, ein Schacht; alles mittig auf Platten.")
    x0, y0, x1, y1 = 3000, 3000, 12000, 9000
    g = 625
    gx, gy = x0 + 120, y0 + 120  # the grid from the inner faces of the walls (240 mm)

    def cell(i, j):
        return (gx + g * i + g / 2, gy + g * j + g / 2)

    st.at("grid", "bld_structure", "Suspended ceiling grid", ((x0 + x1) / 2, (y0 + y1) / 2), length("Prop.Length", x1 - x0 - 240),
          length("Prop.Width", y1 - y0 - 240), length("Prop.GridX", g) + "; " + length("Prop.GridY", g))
    walls(st, "bld_structure", [(x0, y0), (x1, y0), (x1, y1), (x0, y1)], 240)
    st.line("door", "bld_structure", "Door (structure)", (x0 + 800, y0), (x0 + 1810, y0))
    st.line("win1", "bld_structure", "Window (structure)", (x0 + 1500, y1), (x0 + 3500, y1))
    st.line("win2", "bld_structure", "Window (structure)", (x0 + 5500, y1), (x0 + 7500, y1))
    k = 0
    for i in range(4):
        for j in range(3):
            k += 1
            st.at(f"lum{k}", "electrical_install", "Fluorescent luminaire", cell(2 + 3 * i, 1 + 3 * j))
    st.at("supply1", "hvac_diffusers", "Supply diffuser", cell(3, 2))
    st.at("supply2", "hvac_diffusers", "Supply diffuser", cell(10, 2))
    st.at("return", "hvac_diffusers", "Return diffuser", cell(6, 8))
    st.at("emergency", "electrical_install", "Emergency luminaire", cell(1, 0))
    st.at("smoke1", "bld_fire", "Point smoke detector", cell(4, 5), 'Prop.Name = "1/1"')
    st.at("smoke2", "bld_fire", "Point smoke detector", cell(9, 5), 'Prop.Name = "1/2"')
    st.at("shaft", "bld_core", "Service shaft", (x1 - 500, y0 + 500))
    st.at("north", "annotations", "North arrow 1", (17500, 11500))
    st.at("scale", "annotations", "Drawing scale", (15500, 2000))
    label(st, "title", (7500, 10200), 9000, 600, L5("Deckenspiegel Büro 1.01 – Ansicht von unten", "Reflected ceiling plan office 1.01 – seen from below",
                                                    "Plano de techo oficina 1.01 – visto desde abajo", "Controsoffitto ufficio 1.01 – vista dal basso",
                                                    "Plan de plafond bureau 1.01 – vu de dessous"))
    tip(st, (16500, 6000), 7000, 2600,
        L5("Tipp: Ein Deckenspiegel zeigt die Decke von unten gesehen. Die Rasterdecke kommt aus Wände, Rohbau und Tragwerk, Leuchten aus "
           "Elektro-Hausinstallation, Luftdurchlässe aus Luftdurchlässe und Gitter, Melder aus Brandmelder und Feuerwehr. Diesen Hinweis "
           "können Sie löschen.",
           "Tip: a reflected ceiling plan shows the ceiling seen from below. The ceiling grid comes from Walls, Shell and Structure, "
           "luminaires from Electrical House Installation, air terminals from Air Terminals and Grilles, detectors from Fire Detection. "
           "You can delete this note.",
           "Consejo: el plano de techo muestra el techo visto desde abajo. Puede eliminar esta nota.",
           "Suggerimento: la pianta del controsoffitto mostra il soffitto visto dal basso. È possibile eliminare questa nota.",
           "Astuce : le plan de plafond montre le plafond vu de dessous. Vous pouvez supprimer cette note."))
    return st


# ------------------------------------------------------------------------------- Lageplan (1:200)

def site_starter():
    st = starter("sample", L5("Beispiel: Betriebsgelände", "Sample: Company site", "Ejemplo: recinto", "Esempio: area aziendale", "Exemple : site"),
                 L5("Ein Lageplan im Maßstab 1:200: Grundstück, Gebäude, Zufahrt mit Schranke, Parkplatz, Wege, Hecke, Zaun, Bäume, Pins und Nordpfeil.",
                    "A site plan at 1:200: plot, building, drive with a barrier, parking, paths, hedge, fence, trees, pins and a north arrow.",
                    "Un plano de situación a escala 1:200: parcela, edificio, acceso con barrera, aparcamiento, caminos, seto, valla, árboles y norte.",
                    "Una planimetria in scala 1:200: lotto, edificio, accesso con sbarra, parcheggio, vialetti, siepe, recinzione, alberi e nord.",
                    "Un plan de masse à l'échelle 1:200 : parcelle, bâtiment, accès avec barrière, parking, allées, haie, clôture, arbres et nord."),
                 "Startdiagramm „Beispiel: Betriebsgelände“ (VL-63, JD45): Grundstück 60 x 40 m (Grenze aus Ressourcen), ein Gebäude\n"
                 "30 x 15 m (Außenwände), Pins und Nordpfeil; (JD47) die Außenanlagen: Straße, Zufahrt 6 m mit Schranke zum Tor, Fahrgasse\n"
                 "und Parkstreifen mit acht Stellplätzen und zwei Pkw, Fußweg zum Eingang, Hecke und Maschendrahtzaun an der Grenze,\n"
                 "Rasen mit Bäumen, Bank, Leuchten und Papierkorb (Gartenzubehör, Pflanzen, Parkplätze und Straßen, Fahrzeuge,\n"
                 "Öffentliche Plätze).  Die Wege haben keinen Umriss und laufen ineinander; Zaun und Hecke kleben Ende an Ende.")
    st.at("plot", "bld_resources", "Boundary", (42000, 31000), sized(60000, 40000),
          *texts(L5("Grundstück Flur 3, Nr. 117", "Plot 3/117", "Parcela 3/117", "Particella 3/117", "Parcelle 3/117")))
    # outdoor first (under the building): lawn, ways, parking
    st.at("lawn", "site_garden", "Lawn", (19500, 38000), length("Prop.Length", 11000), length("Prop.Width", 21000))
    st.line("road", "site_parking", "Straight road", (0, 5500), (84000, 5500))
    st.line("drive", "site_garden", "Driveway", (50500, 8750), (50500, 24800), length("Prop.Width", 6000))
    st.line("aisle", "site_garden", "Driveway", (47500, 20000), (26000, 20000), length("Prop.Width", 6000))
    st.line("path1", "site_garden", "Garden path", (22000, 8750), (22000, 24000), length("Prop.Width", 1500))
    st.line("path2", "site_garden", "Garden path", (22000, 24000), (31005, 24000), length("Prop.Width", 1500))
    st.at("parking", "site_parking", "Parking row 1", (37000, 14500), "Prop.Count = 8")
    st.at("car1", "site_vehicles", "Midsize car", (30750, 14600), "Angle = 90 deg")
    st.at("car2", "site_vehicles", "Compact car", (38250, 14500), "Angle = 90 deg")
    # boundary: hedge on the west and north, chain-link fence on the east and south
    st.line("hedge1", "site_plants", "Broadleaf hedge", (21000, 11500), (13000, 11500))
    st.line("hedge2", "site_plants", "Broadleaf hedge", (13000, 11500), (13000, 49500))
    st.line("hedge3", "site_plants", "Broadleaf hedge", (13000, 49500), (40000, 49500))
    st.line("fence1", "site_garden", "Chain-link fence", (71500, 50500), (71500, 11500))
    st.line("fence2", "site_garden", "Chain-link fence", (71500, 11500), (53500, 11500))
    st.line("fence3", "site_garden", "Chain-link fence", (47500, 11500), (23000, 11500))
    # the building
    x0, y0, x1, y1 = 27000, 25000, 57000, 40000
    walls(st, "bld_structure", [(x0, y0), (x1, y0), (x1, y1), (x0, y1)], 365)
    st.line("entry", "bld_structure", "Door (structure)", (x0 + 3000, y0), (x0 + 5010, y0))
    st.line("gate", "bld_warehouse", "Roller shutter door", (x1 - 9000, y0), (x1 - 4000, y0))
    # planting and furniture
    st.at("tree1", "site_plants", "Deciduous tree A", (64000, 44000))
    st.at("tree2", "site_plants", "Deciduous tree B", (64000, 31000))
    st.at("tree3", "site_plants", "Conifer A", (17000, 45500))
    st.at("tree4", "site_plants", "Deciduous tree C", (21000, 33000))
    st.at("shrub1", "site_plants", "Deciduous shrub A", (25000, 47500))
    st.at("shrub2", "site_plants", "Deciduous shrub A", (60000, 22000))
    st.at("bench", "site_public", "Park bench", (24500, 25500), "Angle = 180 deg")
    st.at("bin", "site_public", "Litter bin", (33500, 24100))
    st.at("light1", "site_public", "Street light", (54800, 16000))
    st.at("light2", "site_public", "Street light", (24300, 17500))
    st.at("barrier", "bld_access", "Barrier", (50500, 13000))
    st.at("pin_here", "bld_poi", "You are here pin", (30000, 21500))
    st.at("pin_parking", "bld_poi", "Parking pin", (43250, 14500))
    st.at("pin_info", "bld_poi", "Information pin", (31000, 26500))
    st.at("pin_assembly", "bld_poi", "First aid pin", (17000, 30000))
    st.at("north", "annotations", "North arrow 1", (76000, 52000))
    st.at("scale", "annotations", "Drawing scale", (78000, 15000))
    label(st, "house", (42000, 32500), 12000, 1600, L5("Halle 1", "Hall 1", "Nave 1", "Capannone 1", "Halle 1"))
    tip(st, (42000, 55500), 30000, 6000,
        L5("Tipp: Gebäude zeichnen Sie mit den Wänden, das Grundstück ist eine Grenze aus Ressourcen. Wege, Parkplätze, Pflanzen und Zäune "
           "finden Sie unter Pläne und Grundrisse › Außenanlagen; ziehen Sie Wege und Zäune wie Wände, ihre Breite steht in den "
           "Shape-Daten. Diesen Hinweis können Sie löschen.",
           "Tip: draw buildings with the walls; the plot is a boundary from Resources. Ways, parking, plants and fences are under Plans "
           "and Floor Plans › Site Works; draw ways and fences like walls, their width is in the shape data. You can delete this note.",
           "Consejo: dibuje los edificios con los muros; la parcela es un límite de Recursos. Caminos, aparcamientos, plantas y vallas "
           "están en Planos › Exteriores. Puede eliminar esta nota.",
           "Suggerimento: disegnare gli edifici con i muri; il lotto è un confine di Risorse. Vialetti, parcheggi, piante e recinzioni "
           "sono in Piante › Sistemazioni esterne. È possibile eliminare questa nota.",
           "Astuce : dessinez les bâtiments avec les murs ; la parcelle est une limite de Ressources. Allées, parkings, plantes et "
           "clôtures se trouvent dans Plans › Aménagements extérieurs. Vous pouvez supprimer cette note."))
    return st


# ------------------------------------------------------------------------------- Raumplan (1:100)

def space_starter():
    st = starter("sample", L5("Beispiel: Büroetage", "Sample: Office floor", "Ejemplo: planta de oficinas", "Esempio: piano uffici",
                              "Exemple : étage de bureaux"),
                 L5("Ein Raumplan im Maßstab 1:100: Räume mit Name, Nummer, Abteilung und Fläche, Personen, Inventar und der Raumbericht.",
                    "A space plan at 1:100: rooms with name, number, department and area, people, assets and the room report.",
                    "Un plano de espacios a escala 1:100: salas con datos, personas, inventario e informe.",
                    "Una pianta degli spazi in scala 1:100: locali con dati, persone, inventario e rapporto.",
                    "Un plan des espaces à l'échelle 1:100 : pièces avec données, personnes, inventaire et rapport."),
                 "Startdiagramm „Beispiel: Büroetage“ (VL-63, JD45): eine Etage 24 x 12 m mit Flur und sechs Räumen; je Raum ein\n"
                 "Raum-Shape aus Ressourcen mit Daten (zuerst, unter Wänden und Türen), Personen und Posten darin, rechts der\n"
                 "Raumbericht mit den Zeilen, die die App schreibt.")
    x0, y0, x1, y1 = 4000, 7000, 28000, 19000
    cy0, cy1 = 11000, 13000
    # the room shapes first: walls, doors and the rest lie on them
    rooms = [("1.01", 7000, 16000, 5600, 5600), ("1.02", 13000, 16000, 5600, 5600), ("1.03", 19000, 16000, 5600, 5600),
             ("1.04", 25000, 16000, 5600, 5600), ("1.05", 10000, 9000, 11600, 3600), ("1.06", 22000, 9000, 11600, 3600)]
    for i, (no, x, y, w, h) in enumerate(rooms):
        st.at(f"space{i + 1}", "bld_resources", "Space", (x, y), sized(w, h), f'Prop.Number = "{no}"')
    walls(st, "walls", [(x0, y0), (x1, y0), (x1, y1), (x0, y1)], 365)
    inner(st, "c1", "walls", (x0, cy0), (x1, cy0), 240)
    inner(st, "c2", "walls", (x0, cy1), (x1, cy1), 240)
    for i, x in enumerate((10000, 16000, 22000)):
        inner(st, f"r{i + 1}", "walls", (x, cy1), (x, y1), 115)
    inner(st, "r4", "walls", (16000, y0), (16000, cy0), 115)
    for i, x in enumerate((5000, 11000, 17000, 23000)):
        st.line(f"door{i + 1}", "walls", "Door", (x, cy1), (x + 1010, cy1))
    for i, x in enumerate((6000, 18000)):
        st.line(f"doorb{i + 1}", "walls", "Door", (x + 1010, cy0), (x, cy0))
    people = [("A. Berg", 6000, 18300), ("C. Dorn", 8000, 18300), ("E. Falk", 13000, 18300), ("G. Hahn", 25000, 18300)]
    for i, (name, x, y) in enumerate(people):
        st.at(f"person{i + 1}", "bld_resources", "Occupant", (x, y), f'Prop.Name = "{name}"')
    st.at("asset1", "bld_resources", "Asset", (8600, 14000), 'Prop.AssetNo = "INV-0101"')
    st.at("asset2", "bld_resources", "Asset", (14600, 14000), 'Prop.AssetNo = "INV-0102"')
    # the lines the app writes into the report (legend.rs, lists): the rooms' texts, sorted, and the shape's name
    name = L5("Raum", "Space", "Espacio", "Spazio", "Espace")
    title = L5("Raumbericht", "Room report", "Informe de espacios", "Rapporto locali", "Rapport des pièces")
    office = L5("Büro", "Office", "Oficina", "Ufficio", "Bureau")
    dec = {"de": ",", "en": ".", "es": ",", "it": ",", "fr": ","}
    areas = {"1.01": "31.36", "1.02": "31.36", "1.03": "31.36", "1.04": "31.36", "1.05": "41.76", "1.06": "41.76"}
    lines = {l: title[l] + "".join(f"\\n{office[l]} {no} {areas[no].replace('.', dec[l])} m² – {name[l]}" for no in sorted(areas)) for l in LANGS}
    st.at("report", "bld_resources", "Room report", (35000, 16000), sized(10000, 4600), *texts(lines))
    st.at("north", "annotations", "North arrow 1", (36500, 24000))
    tip(st, (16000, 3500), 20000, 3000,
        L5("Tipp: Die Daten eines Raums stehen unter Daten › Shape-Daten; der Raumbericht schreibt sich beim Ablegen und Ändern neu. "
           "Diesen Hinweis können Sie löschen.",
           "Tip: a room's data are under Data › Shape Data; the room report rewrites itself when shapes are dropped or changed. You can "
           "delete this note.",
           "Consejo: los datos de una sala están en Datos › Datos de forma. Puede eliminar esta nota.",
           "Suggerimento: i dati di un locale sono in Dati › Dati forma. È possibile eliminare questa nota.",
           "Astuce : les données d'une pièce sont dans Données › Données de forme. Vous pouvez supprimer cette note."))
    return st


# ------------------------------------------------------------------------------- Fabrikplan (1:100)

def plant_starter():
    st = starter("sample", L5("Beispiel: Fertigungshalle", "Sample: Production hall", "Ejemplo: nave de producción", "Esempio: capannone di produzione",
                              "Exemple : halle de production"),
                 L5("Ein Fabrikplan im Maßstab 1:100: Halle mit Stützenraster, Maschinen, Lager mit Regalen, Stapler, Rollenbahn, Rolltor und Ladebucht.",
                    "A plant layout at 1:100: hall with a column grid, machines, storage with racks, forklift, roller conveyor, roller shutter and loading bay.",
                    "Un plano de planta a escala 1:100: nave, máquinas, almacén, carretilla, transportador y muelle.",
                    "Un layout di stabilimento in scala 1:100: capannone, macchine, magazzino, carrello, rulliera e baia.",
                    "Un plan d'usine à l'échelle 1:100 : halle, machines, stockage, chariot, convoyeur et quai."),
                 "Startdiagramm „Beispiel: Fertigungshalle“ (VL-63, JD45): Halle 30 x 18 m mit Stützen im Raster 7,50 x 6,00 m, links\n"
                 "die Fertigung (Drehmaschinen, Bohrmaschine, Werkbänke, Kompressor), rechts das Lager (Palettenregale, Stapler), unten\n"
                 "Rolltor und Ladebucht, eine Rollenbahn dazwischen.")
    x0, y0, x1, y1 = 5000, 6000, 35000, 24000
    walls(st, "bld_structure", [(x0, y0), (x1, y0), (x1, y1), (x0, y1)], 300)
    st.line("gate", "bld_warehouse", "Roller shutter door", (x1 - 9000, y0), (x1 - 5000, y0))
    st.line("door", "bld_structure", "Door (structure)", (x0 + 2000, y0), (x0 + 3010, y0))
    k = 0
    for gx in (x0 + 7500, x0 + 15000, x0 + 22500):
        for gy in (y0 + 6000, y0 + 12000):
            k += 1
            st.at(f"col{k}", "bld_structure", "Rectangular column", (gx, gy))
    st.line("axisA", "bld_structure", "Grid line", (x0 - 2500, y0 + 6000), (x1 + 500, y0 + 6000), *texts(L5("A", "A", "A", "A", "A")))
    st.line("axisB", "bld_structure", "Grid line", (x0 - 2500, y0 + 12000), (x1 + 500, y0 + 12000), *texts(L5("B", "B", "B", "B", "B")))
    for i, (x, y) in enumerate([(x0 + 3000, y0 + 14500), (x0 + 3000, y0 + 9500)]):
        st.at(f"lathe{i + 1}", "bld_machines", "CNC lathe", (x, y))
        st.at(f"op{i + 1}", "bld_machines", "Operator", (x, y - 1200))
    st.at("drill", "bld_machines", "Pillar drill", (x0 + 9500, y0 + 15500))
    st.at("bench1", "bld_machines", "Workbench", (x0 + 11500, y0 + 16900))
    st.at("bench2", "bld_machines", "Workbench", (x0 + 11500, y0 + 9000))
    st.at("comp", "bld_machines", "Air compressor", (x0 + 1200, y0 + 2000))
    for i in range(4):
        st.at(f"rack{i + 1}", "bld_logistics", "Pallet rack", (x0 + 20500, y0 + 16500 - 3000 * i))
        st.at(f"rackb{i + 1}", "bld_logistics", "Pallet rack", (x0 + 25500, y0 + 16500 - 3000 * i))
    st.at("forklift", "bld_logistics", "Electric forklift", (x0 + 18000, y0 + 4000))
    st.at("conv", "bld_logistics", "Roller conveyor", (x0 + 15000, y0 + 3000), 'Angle = 90 deg')
    st.at("pallet", "bld_logistics", "Euro pallet", (x0 + 15000, y0 + 5000))
    st.at("bay", "bld_warehouse", "Loading bay", (x1 - 7000, y0 - 2000), 'Angle = 180 deg')
    st.at("north", "annotations", "North arrow 1", (38500, 25000))
    st.at("scale", "annotations", "Drawing scale", (33000, 2500))
    tip(st, (14000, 2500), 16000, 2600,
        L5("Tipp: Maschinen und Regale sind in echter Größe; Wände, Stützen und Rasterachsen kommen aus Wände, Rohbau und Tragwerk. "
           "Diesen Hinweis können Sie löschen.",
           "Tip: machines and racks are in real size; walls, columns and grid lines come from Walls, Shell and Structure. You can delete "
           "this note.",
           "Consejo: máquinas y estanterías a tamaño real. Puede eliminar esta nota.",
           "Suggerimento: macchine e scaffali in scala reale. È possibile eliminare questa nota.",
           "Astuce : machines et rayonnages en taille réelle. Vous pouvez supprimer cette note."))
    return st


# ------------------------------------------------------------------------------- Sicherheits- und Zutrittsplan (1:100)

def security_starter():
    st = starter("sample", L5("Beispiel: Bürogeschoss", "Sample: Office floor", "Ejemplo: planta de oficinas", "Esempio: piano uffici",
                              "Exemple : étage de bureaux"),
                 L5("Ein Sicherheits- und Zutrittsplan im Maßstab 1:100: Kameras mit Blickfeld, Kartenleser und Türöffner, Melder der "
                    "Einbruch- und Brandmeldeanlage, Zentrale.",
                    "A security and access plan at 1:100: cameras with their field of view, card readers and door strikes, intruder and "
                    "fire detectors, panel.",
                    "Un plano de seguridad y acceso a escala 1:100: cámaras, lectores, detectores y central.",
                    "Una pianta di sicurezza e accessi in scala 1:100: telecamere, lettori, rivelatori e centrale.",
                    "Un plan de sûreté et d'accès à l'échelle 1:100 : caméras, lecteurs, détecteurs et centrale."),
                 "Startdiagramm „Beispiel: Bürogeschoss“ (VL-63, JD45): Geschoss 20 x 12 m mit Flur; Kamera am Eingang mit Blickfeld\n"
                 "in den Flur, Schwenkkamera im Flur, Kartenleser und Türöffner an Serverraum und Eingang, Bewegungs- und\n"
                 "Glasbruchmelder, Rauchmelder, Handfeuermelder und Brandmelderzentrale.")
    x0, y0, x1, y1 = 11000, 9000, 31000, 21000
    cy0, cy1 = 14000, 16000
    walls(st, "walls", [(x0, y0), (x1, y0), (x1, y1), (x0, y1)], 365)
    inner(st, "c1", "walls", (x0, cy0), (x1, cy0), 240)
    inner(st, "c2", "walls", (x0, cy1), (x1, cy1), 240)
    inner(st, "r1", "walls", (x0 + 7000, cy1), (x0 + 7000, y1), 115)
    inner(st, "r2", "walls", (x0 + 14000, cy1), (x0 + 14000, y1), 115)
    inner(st, "r3", "walls", (x0 + 10000, y0), (x0 + 10000, cy0), 115)
    st.line("entry", "walls", "Door", (x0, cy0 + 500), (x0, cy0 + 1500))
    for i, (b, e) in enumerate([((x0 + 3000, cy1), (x0 + 4010, cy1)), ((x0 + 10000, cy1), (x0 + 11010, cy1)), ((x0 + 17000, cy1), (x0 + 18010, cy1)),
                                ((x0 + 5000, cy0), (x0 + 6010, cy0)), ((x0 + 14000, cy0), (x0 + 15010, cy0))]):
        st.line(f"door{i + 1}", "walls", "Door", b, e)
    for i, (a, b) in enumerate([(2000, 4000), (9000, 11000), (16000, 18000)]):
        st.line(f"win{i + 1}", "walls", "Window", (x0 + a, y1), (x0 + b, y1))
    st.at("cam1", "bld_video", "Surveillance camera", (x0 + 600, cy0 + 1000), "Prop.Range = 12 m; Prop.Range.us = 40 ft", "Prop.ViewAngle = 50")
    st.at("cam2", "bld_video", "PTZ camera", (x0 + 13000, cy0 + 1000), "Prop.Range = 4 m; Prop.Range.us = 13 ft", 'Prop.Name = "K2"')
    st.at("reader1", "bld_access", "Card reader", (x0 + 1500, cy0 + 520), 'Prop.Name = "Z1"')
    st.at("reader2", "bld_access", "Card reader", (x0 + 15600, cy0 - 520), 'Prop.Name = "Z2"', 'Angle = 180 deg')
    st.at("lock2", "bld_access", "Electric lock", (x0 + 16200, cy0 - 520), 'Prop.Name = "Z2"', 'Angle = 180 deg')
    st.at("pir1", "bld_video", "Intruder motion detector", (x0 + 3500, y1 - 600), 'Angle = 180 deg')
    st.at("glass1", "bld_video", "Glass break detector", (x0 + 10000, y1 - 600))
    for i, (x, y, nm) in enumerate([(x0 + 3500, y0 + 2500, "1/1"), (x0 + 3500, y1 - 2500, "1/2"), (x0 + 10500, y1 - 2500, "1/3"), (x0 + 17000, y1 - 2500, "1/4"),
                                    (x0 + 15000, y0 + 2500, "1/5")]):
        st.at(f"smoke{i + 1}", "bld_fire", "Point smoke detector", (x, y), f'Prop.Name = "{nm}"')
    st.at("mcp", "bld_fire", "Manual fire alarm button", (x0 + 2600, cy0 + 520))
    st.at("panel", "bld_fire", "Fire alarm panel", (x0 + 1300, cy1 + 900))
    st.at("north", "annotations", "North arrow 1", (36000, 24000))
    st.at("scale", "annotations", "Drawing scale", (33000, 4000))
    tip(st, (15000, 4500), 18000, 3000,
        L5("Tipp: Reichweite und Blickwinkel einer Kamera stehen in ihren Shape-Daten; drehen Sie die Kamera in die Blickrichtung. "
           "Diesen Hinweis können Sie löschen.",
           "Tip: a camera's range and angle of view are in its shape data; turn the camera to its direction of view. You can delete "
           "this note.",
           "Consejo: alcance y ángulo de la cámara en sus datos; gírela hacia donde mira. Puede eliminar esta nota.",
           "Suggerimento: portata e angolo della telecamera nei suoi dati; ruotarla nella direzione di ripresa. È possibile eliminare questa nota.",
           "Astuce : portée et angle de la caméra dans ses données ; tournez-la dans sa direction de vue. Vous pouvez supprimer cette note."))
    return st


def main():
    write("ceiling_plan", {
        "template.txt": template(
            "ceiling_plan", "Reflected Ceiling Plan",
            L5("Deckenspiegel", "Reflected Ceiling Plan", "Plano de techo reflejado", "Pianta del controsoffitto", "Plan de plafond"),
            L5("Deckenspiegel im Maßstab 1:50: die Decke von unten gesehen mit Leuchten, Meldern und Schächten über dem Grundriss.",
               "Reflected ceiling plans at 1:50: the ceiling seen from below with luminaires, detectors and shafts over the floor plan.",
               "Planos de techo a escala 1:50: el techo visto desde abajo con luminarias, detectores y patinillos.",
               "Piante del controsoffitto in scala 1:50: il soffitto visto dal basso con corpi illuminanti, rivelatori e cavedi.",
               "Plans de plafond à l'échelle 1:50 : le plafond vu de dessous avec luminaires, détecteurs et gaines."),
            85, ["bld_structure", "electrical_install", "hvac_diffusers", "bld_fire", "bld_core", "annotations"], "electrical_install", ["sample"],
            page(50, 0.25),
            "Deckenspiegel (VL-63, JD45): A3 quer 1:50 (US: Tabloid, 1/4\" = 1'-0\"), Wände (mit der Rasterdecke, JD47),\n"
            "Elektro-Hausinstallation, Luftdurchlässe und Gitter (JD44), Brandmelder, Gebäudekern und Anmerkungen."),
        "sample.starter": ceiling_starter().render(),
    })
    write("site_plan", {
        "template.txt": template(
            "site_plan", "Site Plan",
            L5("Lageplan", "Site Plan", "Plano de situación", "Planimetria", "Plan de masse"),
            L5("Lagepläne im Maßstab 1:200: Grundstück, Gebäude, Wege, Parkplätze, Bepflanzung, Zäune, Pins für Orte und Nordpfeil.",
               "Site plans at 1:200: plot, buildings, ways, parking, planting, fences, pins for places and a north arrow.",
               "Planos de situación a escala 1:200: parcela, edificios, caminos, aparcamientos, vegetación, vallas, puntos de interés y norte.",
               "Planimetrie in scala 1:200: lotto, edifici, vialetti, parcheggi, verde, recinzioni, punti di interesse e nord.",
               "Plans de masse à l'échelle 1:200 : parcelle, bâtiments, allées, parkings, plantations, clôtures, points d'intérêt et nord."),
            86, ["site_garden", "site_plants", "site_parking", "site_vehicles", "site_public", "site_irrigation", "site_sports", "bld_structure",
                 "bld_poi", "bld_resources", "bld_access", "bld_warehouse", "annotations"], "site_garden", ["sample"], page(200, 0.0625),
            "Lageplan (VL-63, JD45): A3 quer 1:200 (US: Tabloid, 1/16\" = 1'-0\"); (JD47) vorn die Außenanlagen (Gartenzubehör,\n"
            "Pflanzen, Parkplätze und Straßen, Fahrzeuge, Öffentliche Plätze, Bewässerung, Sport- und Freizeitanlagen), dann Wände,\n"
            "Interessante Punkte, Ressourcen (Grenze), Zutritt (Schranke), Lager und Anmerkungen."),
        "sample.starter": site_starter().render(),
    })
    write("space_plan", {
        "template.txt": template(
            "space_plan", "Space Plan",
            L5("Raumplan", "Space Plan", "Plano de espacios", "Pianta degli spazi", "Plan des espaces"),
            L5("Raumpläne im Maßstab 1:100: Räume mit Daten und Fläche, Personen, Inventar, Raum- und Inventarbericht.",
               "Space plans at 1:100: rooms with data and area, people, assets, room and inventory reports.",
               "Planos de espacios a escala 1:100: salas con datos, personas, inventario e informes.",
               "Piante degli spazi in scala 1:100: locali con dati, persone, inventario e rapporti.",
               "Plans des espaces à l'échelle 1:100 : pièces avec données, personnes, inventaire et rapports."),
            87, ["bld_resources", "walls", "office_furniture", "furniture", "annotations"], "bld_resources", ["sample"], page(100, 0.125),
            "Raumplan (VL-63, JD45): A3 quer 1:100 (US: Tabloid, 1/8\" = 1'-0\"), Ressourcen vorn, dazu Wände und Möbel; ein\n"
            "Startdiagramm mit einer Büroetage."),
        "sample.starter": space_starter().render(),
    })
    write("plant_layout", {
        "template.txt": template(
            "plant_layout", "Plant Layout",
            L5("Fabrikplan", "Plant Layout", "Plano de planta industrial", "Layout di stabilimento", "Plan d'usine"),
            L5("Fabrikpläne im Maßstab 1:100: Halle mit Stützenraster, Maschinen, Lager, Förderer, Krane und Flurförderzeuge in echter Größe.",
               "Plant layouts at 1:100: hall with a column grid, machines, storage, conveyors, cranes and industrial trucks in real size.",
               "Planos de planta industrial a escala 1:100: nave, máquinas, almacén, transportadores y carretillas a tamaño real.",
               "Layout di stabilimento in scala 1:100: capannone, macchine, magazzino, trasportatori e carrelli in scala reale.",
               "Plans d'usine à l'échelle 1:100 : halle, machines, stockage, convoyeurs et chariots en taille réelle."),
            88, ["bld_machines", "bld_logistics", "bld_warehouse", "bld_structure", "bld_core", "annotations"], "bld_machines", ["sample"],
            page(100, 0.125),
            "Fabrikplan (VL-63, JD45): A3 quer 1:100 (US: Tabloid, 1/8\" = 1'-0\"), Maschinen, Lager und Verteilung, Lager,\n"
            "Rohbau und Gebäudekern; ein Startdiagramm mit einer Fertigungshalle."),
        "sample.starter": plant_starter().render(),
    })
    write("security_plan", {
        "template.txt": template(
            "security_plan", "Security and Access Plan",
            L5("Sicherheits- und Zutrittsplan", "Security and Access Plan", "Plano de seguridad y acceso", "Pianta di sicurezza e accessi",
               "Plan de sûreté et d'accès"),
            L5("Sicherheits- und Zutrittspläne im Maßstab 1:100: Kameras mit Blickfeld in echter Größe, Zutrittskontrolle, Einbruch- und "
               "Brandmelder auf dem Grundriss.",
               "Security and access plans at 1:100: cameras with their field of view in real size, access control, intruder and fire "
               "detectors on the floor plan.",
               "Planos de seguridad y acceso a escala 1:100: cámaras con campo de visión, control de acceso y detectores.",
               "Piante di sicurezza e accessi in scala 1:100: telecamere con campo visivo, controllo accessi e rivelatori.",
               "Plans de sûreté et d'accès à l'échelle 1:100 : caméras avec champ de vision, contrôle d'accès et détecteurs."),
            89, ["bld_access", "bld_video", "bld_fire", "walls", "bld_structure", "annotations"], "bld_access", ["sample"], page(100, 0.125),
            "Sicherheits- und Zutrittsplan (VL-63, JD45): A3 quer 1:100 (US: Tabloid, 1/8\" = 1'-0\"), Zutritt, Video und\n"
            "Brandmelder vorn, dazu Wände; ein Startdiagramm mit einem Bürogeschoss."),
        "sample.starter": security_starter().render(),
    })


if __name__ == "__main__":
    main()

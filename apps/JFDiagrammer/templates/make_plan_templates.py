#!/usr/bin/env python3
# make_plan_templates.py -- (JD31) writes the templates of Pläne und Grundrisse: floor_plan, home_plan,
# office_plan (VL-60) and electrical_plan (VL-61), each template.txt and its starters.  Deterministic;
# run it after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/templates/make_plan_templates.py
#
# Why a generator: the starters are one small flat in two measures (metric at 1:50 in mm, US at 1/4" = 1'
# in inches) and two plans (rooms with furniture and dimensions; the same walls with the electrical
# installation): the coordinates are computed once here.  The template tool glues the walls to each
# other and puts the doors and windows into them (diagram_core::plan, as a drop in the app does).
#
# Pages: A3 landscape at 1:50 (metric, DrawingScaleType 4), US Tabloid landscape at 1/4" = 1'-0"
# (PageScale 0.25 in, DrawingScale 12 in, DrawingScaleType 1, architectural).

import os

HERE = os.path.dirname(os.path.abspath(__file__))
LANGS = ("de", "en", "es", "it", "fr")
GEN = "# Erzeugt von templates/make_plan_templates.py (JD31) -- nicht von Hand ändern.\n"


def n(x):
    s = f"{x:.3f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def L5(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


# US: inches at 1:48 on 17 x 11 in; the flat is laid out in mm and the US starter takes the same
# plan in inches, scaled to fit (0.9) -- a plan of its own, not a conversion of every number
US = 0.9 / 25.4


def mm(v):
    return f"{n(v)} mm"


def inch(v):
    return f"{n(v * US)} in"


def length(cell, v):
    """a cell with a length in both measures"""
    return f"{cell} = {mm(v)}; {cell}.us = {inch(v)}"


PAGE = """[PageSheet]
PageWidth = 21000 mm
PageHeight = 14850 mm
PageScale = 1 mm
DrawingScale = 50 mm
DrawingScaleType = 4
PageWidth.us = 816 in
PageHeight.us = 528 in
PageScale.us = 0.25 in
DrawingScale.us = 12 in
DrawingScaleType.us = 1
PrintPageOrientation = 2
"""


# (JD51) the context register a template brings (VL-04): Plan (building plans), its space plan form,
# Verfahrenstechnik
REGISTERS = {'floor_plan': 'plan', 'home_plan': 'plan', 'office_plan': 'plan', 'electrical_plan': 'plan'}


def template(folder, name_u, names, descs, order, stencils, active, starters, comment):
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
    s += "\n" + PAGE
    return s


# ------------------------------------------------------------------------------- the flat

X0, Y0, X1, Y1, XI = 2500, 3700, 11500, 10200, 8000
EXT, INNER = 365, 115
H = EXT / 2


class Starter:
    def __init__(self, name_u, names, descs, comment):
        self.head = GEN + "".join(f"# {l}\n" for l in comment.strip().splitlines())
        self.head += f"starter: {name_u}\n"
        self.head += "".join(f"name.{l}: {names[l]}\n" for l in LANGS)
        self.head += "".join(f"description.{l}: {descs[l]}\n" for l in LANGS)
        self.rows = []

    def row(self, key, *cells):
        pad = " " * (len(key) + 2)
        lines = [f"{key}: {cells[0]}"] + [pad + c for c in cells[1:]]
        self.rows.append("\n".join(lines))

    def line(self, key, stencil, master, b, e, *more):
        self.row(key, f'Stencil = "{stencil}"; Master = "{master}"', length("BeginX", b[0]) + "; " + length("BeginY", b[1]),
                 length("EndX", e[0]) + "; " + length("EndY", e[1]), *more)

    def at(self, key, stencil, master, p, *more):
        self.row(key, f'Stencil = "{stencil}"; Master = "{master}"', length("PinX", p[0]) + "; " + length("PinY", p[1]), *more)

    def text(self, key, p, w, h, texts):
        self.row(key, 'Stencil = "standard"; Master = "Text box"', length("PinX", p[0]) + "; " + length("PinY", p[1]),
                 length("Width", w) + "; " + length("Height", h), *[f'Text.{l} = "{texts[l]}"' for l in LANGS])

    def render(self):
        return self.head + "\n[Shapes]\n" + "\n".join(self.rows) + "\n"


ROOMS = {"living": L5("Wohnen", "Living", "Salón", "Soggiorno", "Séjour"),
         "office": L5("Büro", "Office", "Despacho", "Ufficio", "Bureau"),
         "store": L5("Abstellraum", "Store room", "Trastero", "Ripostiglio", "Débarras")}


def walls(st):
    """the flat's walls, doors and windows, and the store room (a Room shape)"""
    for i, (b, e) in enumerate([((X0, Y0), (X1, Y0)), ((X1, Y0), (X1, Y1)), ((X1, Y1), (X0, Y1)), ((X0, Y1), (X0, Y0))]):
        st.line(f"wall{i + 1}", "walls", "Wall", b, e, "Prop.Thickness = 365 mm; Prop.Thickness.us = 14 in")
    st.line("inner", "walls", "Wall", (XI, Y0), (XI, Y1), "Prop.Thickness = 115 mm; Prop.Thickness.us = 4.5 in")
    st.line("door1", "walls", "Door", (X0 + 1500, Y0), (X0 + 2510, Y0))
    st.line("door2", "walls", "Door", (XI, Y0 + 3600), (XI, Y0 + 4485))
    st.line("win1", "walls", "Window", (X0 + 1500, Y1), (X0 + 3510, Y1))
    st.line("win2", "walls", "Window", (XI + 1000, Y1), (XI + 2260, Y1))
    st.line("win3", "walls", "Window", (X0, Y0 + 2500), (X0, Y0 + 4260))
    st.line("terrace", "walls", "Double door", (X1, Y0 + 3500), (X1, Y0 + 5010), "Prop.OtherSide = TRUE")
    st.at("store", "walls", "Room", (X1 + 2500, Y1 - 1500), length("Width", 3000) + "; " + length("Height", 3000))
    st.line("door3", "walls", "Door", (X1 + 2385, Y1 - 3000), (X1 + 1500, Y1 - 3000))


def title_block(st):
    st.at("frame", "title_blocks", "Frame", (10500, 7425))
    st.at("titleblock", "title_blocks", "Title block small", (21000 - 500 - 4500, 500 + 675))


def tip(st, texts):
    """the starter's note (callouts › Tip): what to do first; the user deletes it"""
    st.row("tip", 'Stencil = "callouts"; Master = "Tip"; Tip = TRUE', length("PinX", 17000) + "; " + length("PinY", 11700),
           length("Width", 4500) + "; " + length("Height", 1700), *[f'Text.{l} = "{texts[l]}"' for l in LANGS])


TIP_FLOOR = L5("Tipp: Ziehen Sie Wände auf die Seite und deren Enden an andere Wände; Türen und Fenster rasten beim Loslassen in die Wand ein. Diesen Hinweis können Sie löschen.",
               "Tip: Drag walls onto the page and their ends onto other walls; doors and windows snap into a wall when you let go. You can delete this note.",
               "Consejo: arrastre muros a la página y sus extremos a otros muros; puertas y ventanas encajan en el muro al soltarlas. Puede eliminar esta nota.",
               "Suggerimento: trascinare i muri sulla pagina e le loro estremità su altri muri; porte e finestre si inseriscono nel muro al rilascio. È possibile eliminare questa nota.",
               "Astuce : faites glisser des murs sur la page et leurs extrémités sur d'autres murs ; portes et fenêtres s'insèrent dans le mur au relâchement. Vous pouvez supprimer cette note.")
TIP_ELECTRICAL = L5("Tipp: Legen Sie Steckdosen und Schalter mit der flachen Seite an die Wand und drehen Sie sie mit ihr. Diesen Hinweis können Sie löschen.",
                    "Tip: Put sockets and switches with their flat side against the wall and turn them with it. You can delete this note.",
                    "Consejo: coloque tomas e interruptores con su lado plano contra el muro y gírelos con él. Puede eliminar esta nota.",
                    "Suggerimento: posizionare prese e interruttori con il lato piatto contro il muro e ruotarli con esso. È possibile eliminare questa nota.",
                    "Astuce : placez prises et interrupteurs côté plat contre le mur et faites-les pivoter avec lui. Vous pouvez supprimer cette note.")


def floor_starter():
    st = Starter("sample", L5("Beispiel: Wohnung", "Sample: Flat", "Ejemplo: vivienda", "Esempio: appartamento", "Exemple : appartement"),
                 L5("Eine kleine Wohnung im Maßstab 1:50 mit Wänden, Türen, Fenstern, Möbeln, Bemaßung und Schriftfeld, zum Abwandeln.",
                    "A small flat at a scale of 1:50 with walls, doors, windows, furniture, dimensions and a title block, to adapt.",
                    "Una vivienda pequeña a escala 1:50 con muros, puertas, ventanas, muebles, cotas y cajetín, para adaptar.",
                    "Un piccolo appartamento in scala 1:50 con muri, porte, finestre, mobili, quote e cartiglio, da adattare.",
                    "Un petit appartement à l'échelle 1:50 avec murs, portes, fenêtres, meubles, cotes et cartouche, à adapter."),
                 "Startdiagramm „Beispiel: Wohnung“ (VL-60, JD31): Wände, Türen und Fenster rasten beim Bauen ein\n"
                 "(diagram_core::plan); die Maße kleben an den Außenecken der Wände.")
    walls(st)
    st.at("sofa", "furniture", "Sofa", (X0 + 2500, Y1 - 700), "Angle = 180 deg")
    st.at("dining", "furniture", "Rectangular dining table", (X0 + 2700, Y0 + 2200))
    st.at("palm", "furniture", "Palm", (X0 + 650, Y1 - 650))
    st.at("desk", "office_furniture", "Desk", (XI + 1500, Y1 - 650))
    st.at("chair", "office_furniture", "Office chair", (XI + 1500, Y1 - 1450), "Angle = 180 deg")
    st.at("meeting", "office_furniture", "Rectangular conference table", (XI + 1630, Y0 + 1700), "Prop.Chairs = 6")
    y = Y0 - H
    st.line("dimall", "dimensions", "Horizontal", (X0 - H, y), (X1 + H, y), 'BeginOn = "wall1"; BeginPoint = 3; EndOn = "wall1"; EndPoint = 5',
            length("Controls.Line.Y", -1400))
    st.line("dim1", "dimensions", "Horizontal", (X0 - H, y), (XI, y), length("Controls.Line.Y", -700))
    st.line("dim2", "dimensions", "Horizontal", (XI, y), (X1 + H, y), length("Controls.Line.Y", -700))
    st.line("dimv", "dimensions", "Vertical", (X0 - H, Y1 + H), (X0 - H, Y0 - H), 'BeginOn = "wall4"; BeginPoint = 3; EndOn = "wall4"; EndPoint = 5',
            length("Controls.Line.X", -1000))
    st.at("north", "annotations", "North arrow 1", (X1 + 5500, Y1 - 400))
    st.at("level", "annotations", "Level", (X0 + 4200, Y0 + 700))
    st.at("scalebar", "annotations", "Scale bar", (X1 + 3500, Y0 + 800))
    title_block(st)
    tip(st, TIP_FLOOR)
    st.text("t_living", ((X0 + XI) / 2, (Y0 + Y1) / 2), 3000, 400, ROOMS["living"])
    st.text("t_office", ((XI + X1) / 2, Y0 + 4600), 3000, 400, ROOMS["office"])
    return st


def electrical_starter():
    st = Starter("sample", L5("Beispiel: Elektroplan", "Sample: Electrical plan", "Ejemplo: plano eléctrico", "Esempio: schema elettrico",
                              "Exemple : plan électrique"),
                 L5("Dieselbe kleine Wohnung mit Steckdosen, Schaltern, Leuchten, Verteiler und Zähler nach DIN EN 60617-11.",
                    "The same small flat with sockets, switches, lights, distribution board and meter after DIN EN 60617-11.",
                    "La misma vivienda con tomas, interruptores, puntos de luz, cuadro y contador según DIN EN 60617-11.",
                    "Lo stesso appartamento con prese, interruttori, punti luce, quadro e contatore secondo DIN EN 60617-11.",
                    "Le même appartement avec prises, interrupteurs, points lumineux, tableau et compteur selon DIN EN 60617-11."),
                 "Startdiagramm „Beispiel: Elektroplan“ (VL-61, JD31): die Wohnung aus dem Grundriss, Installationssymbole\n"
                 "an den Innenseiten der Wände (Symbole in Papiergröße).")
    walls(st)
    off = H + 150
    for key, master, p, ang in [
        ("s1", "Socket outlet", (X0 + 4000, Y0 + off), 0), ("s2", "Double socket outlet", (X0 + 1000, Y1 - off), 180),
        ("s3", "Double socket outlet", (XI + 2500, Y1 - off), 180), ("s4", "Socket outlet", (X1 - off, Y0 + 4500), 90),
        ("sw1", "Switch", (X0 + 2900, Y0 + off), 0), ("sw2", "Two-way switch", (XI - 58 - 150, Y0 + 4800), 90),
        ("l1", "Light outlet", ((X0 + XI) / 2, (Y0 + Y1) / 2), 0), ("l2", "Light outlet", ((XI + X1) / 2, (Y0 + Y1) / 2), 0),
        ("uv", "Distribution board", (X0 + 900, Y0 + off), 0), ("meter", "Electricity meter", (X1 + 1500, Y1 - 600), 0),
    ]:
        more = [f"Angle = {ang} deg"] if ang else []
        st.at(key, "electrical_install", master, p, *more)
    title_block(st)
    tip(st, TIP_ELECTRICAL)
    st.text("t_living", ((X0 + XI) / 2, (Y0 + Y1) / 2 + 900), 3000, 400, ROOMS["living"])
    st.text("t_office", ((XI + X1) / 2, (Y0 + Y1) / 2 + 900), 3000, 400, ROOMS["office"])
    return st


# ------------------------------------------------------------------------------- the templates

def write(folder, files):
    d = os.path.join(HERE, folder)
    os.makedirs(d, exist_ok=True)
    for name, text in files.items():
        with open(os.path.join(d, name), "w", encoding="utf-8", newline="\n") as fh:
            fh.write(text)


def main():
    write("floor_plan", {
        "template.txt": template(
            "floor_plan", "Floor Plan",
            L5("Grundriss", "Floor Plan", "Plano de planta", "Pianta", "Plan d'étage"),
            L5("Grundrisse im Maßstab 1:50 nach DIN 1356: Wände, Türen und Fenster rasten ineinander, Möbel in echter Größe, Bemaßung und Schriftfeld.",
               "Floor plans at a scale of 1:50 after DIN 1356: walls, doors and windows snap together, furniture in real size, dimensions and a title block.",
               "Planos de planta a escala 1:50 según DIN 1356: muros, puertas y ventanas encajan, muebles a tamaño real, cotas y cajetín.",
               "Piante in scala 1:50 secondo DIN 1356: muri, porte e finestre si incastrano, mobili in scala reale, quote e cartiglio.",
               "Plans d'étage à l'échelle 1:50 selon DIN 1356 : murs, portes et fenêtres s'emboîtent, meubles à taille réelle, cotes et cartouche."),
            80, ["walls", "furniture", "office_furniture", "dimensions", "annotations", "title_blocks"], "walls", ["sample"],
            "Grundriss (VL-60, JD31): A3 quer im Maßstab 1:50 (US: Tabloid, 1/4\" = 1'-0\"), die Schablonen Wände, Möbel,\n"
            "Büromöbel, Bemaßung, Anmerkungen und Titelblöcke, ein Startdiagramm mit einer kleinen Wohnung."),
        "sample.starter": floor_starter().render(),
    })
    write("home_plan", {
        "template.txt": template(
            "home_plan", "Home Plan",
            L5("Hausplan", "Home Plan", "Plano de vivienda", "Pianta della casa", "Plan de maison"),
            L5("Wohnungs- und Hauspläne im Maßstab 1:50: Wände, Türen und Fenster, Wohnmöbel, Bemaßung und Anmerkungen.",
               "Flat and house plans at a scale of 1:50: walls, doors and windows, furniture, dimensions and annotations.",
               "Planos de viviendas a escala 1:50: muros, puertas y ventanas, muebles, cotas y anotaciones.",
               "Piante di appartamenti e case in scala 1:50: muri, porte e finestre, mobili, quote e annotazioni.",
               "Plans d'appartements et de maisons à l'échelle 1:50 : murs, portes et fenêtres, meubles, cotes et annotations."),
            81, ["walls", "furniture", "dimensions", "annotations", "title_blocks"], "walls", [],
            "Hausplan (VL-60, JD31): wie der Grundriss, mit den Wohnmöbeln statt der Büromöbel; ohne Startdiagramm."),
    })
    write("office_plan", {
        "template.txt": template(
            "office_plan", "Office Layout",
            L5("Büroplan", "Office Layout", "Plano de oficina", "Layout dell'ufficio", "Plan de bureau"),
            L5("Büroflächen im Maßstab 1:50 einrichten: Wände, Türen und Fenster, Büromöbel und Konferenztische, Bemaßung.",
               "Lay out offices at a scale of 1:50: walls, doors and windows, office furniture and meeting tables, dimensions.",
               "Distribuya oficinas a escala 1:50: muros, puertas y ventanas, mobiliario de oficina y mesas de reunión, cotas.",
               "Arredare uffici in scala 1:50: muri, porte e finestre, arredi per ufficio e tavoli riunioni, quote.",
               "Aménagez des bureaux à l'échelle 1:50 : murs, portes et fenêtres, mobilier de bureau et tables de réunion, cotes."),
            82, ["walls", "office_furniture", "dimensions", "annotations", "title_blocks"], "office_furniture", [],
            "Büroplan (VL-60, JD31): wie der Grundriss, mit den Büromöbeln vorn; ohne Startdiagramm."),
    })
    write("electrical_plan", {
        "template.txt": template(
            "electrical_plan", "Electrical and Telecom Plan",
            L5("Elektro- und Telekommunikationsplan", "Electrical and Telecom Plan", "Plano eléctrico y de telecomunicaciones",
               "Schema elettrico e di telecomunicazione", "Plan électrique et télécom"),
            L5("Installationspläne nach DIN EN 60617-11 im Maßstab 1:50: Steckdosen, Schalter, Leuchten, Verteiler und Leitungen im Grundriss.",
               "Installation plans after DIN EN 60617-11 at a scale of 1:50: sockets, switches, lights, distribution boards and lines on the floor plan.",
               "Planos de instalación según DIN EN 60617-11 a escala 1:50: tomas, interruptores, luces, cuadros y líneas sobre el plano.",
               "Schemi di installazione secondo DIN EN 60617-11 in scala 1:50: prese, interruttori, luci, quadri e linee sulla pianta.",
               "Plans d'installation selon DIN EN 60617-11 à l'échelle 1:50 : prises, interrupteurs, points lumineux, tableaux et lignes sur le plan."),
            83, ["electrical_install", "walls", "dimensions", "annotations", "title_blocks"], "electrical_install", ["sample"],
            "Elektro- und Telekommunikationsplan (VL-61, JD31): A3 quer 1:50, Elektro-Hausinstallation (SH-E03) vorn, dazu\n"
            "Wände, Bemaßung, Anmerkungen und Titelblöcke; ein Startdiagramm mit der Wohnung aus dem Grundriss."),
        "sample.starter": electrical_starter().render(),
    })


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
# make_mech_templates.py -- (JD41) writes the templates of Maschinenbau (VL-41): mech_parts (Teile und
# Baugruppen: standard parts, tolerances, welding symbols, dimensions, title blocks) and fluid_power
# (Fluidtechnik, ISO 1219-1), each template.txt and its starter.  Deterministic; run it after a change
# here and commit what it writes:
#
#     python apps/JFDiagrammer/templates/make_mech_templates.py
#
# Why a generator: the fluid power starter is laid out once in mm on the 5 mm grid of the symbols; its
# US starter takes the same plan at 25 mm to the inch (the symbols' US measure), so every port stays
# on the grid in both.  The part drawing is real size (the parts are drawn to scale), so its US starter
# converts exactly (25.4 mm to the inch).  Pages: A4 landscape (US Letter), as the other engineering
# templates.  Lines glue with both ends to the ports (BeginOn / EndOn); the inline parts (service unit,
# one-way flow control valves) sit between two lines, as the app leaves them after a drop on a line.

import os

HERE = os.path.dirname(os.path.abspath(__file__))
LANGS = ("de", "en", "es", "it", "fr")
GEN = "# Erzeugt von templates/make_mech_templates.py (JD41) -- nicht von Hand ändern.\n"


def n(x):
    s = f"{x:.4f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def L5(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


class Plan:
    """the lengths of a starter: `inch` mm to the inch in the US measure (25 on the grid of the
    symbols, 25.4 for real sizes)"""

    def __init__(self, inch):
        self.inch = inch

    def length(self, cell, v):
        return f"{cell} = {n(v)} mm; {cell}.us = {n(v / self.inch)} in"


def template(folder, name_u, names, descs, order, stencils, active, starters, comment):
    s = GEN + "".join(f"# {l}\n" for l in comment.strip().splitlines())
    s += f"template: {name_u}\nfile: {folder}\n"
    s += "".join(f"name.{l}: {names[l]}\n" for l in LANGS)
    s += "".join(f"description.{l}: {descs[l]}\n" for l in LANGS)
    s += f"category: engineering\norder: {order}\nstencils: {', '.join(stencils)}\nactive: {active}\n"
    if starters:
        s += f"starters: {', '.join(starters)}\n"
    return s


class Starter:
    def __init__(self, name_u, names, descs, comment, plan):
        self.head = GEN + "".join(f"# {l}\n" for l in comment.strip().splitlines())
        self.head += f"starter: {name_u}\n"
        self.head += "".join(f"name.{l}: {names[l]}\n" for l in LANGS)
        self.head += "".join(f"description.{l}: {descs[l]}\n" for l in LANGS)
        self.rows = []
        self.points = {}
        self.p = plan

    def row(self, key, *cells):
        pad = " " * (len(key) + 2)
        lines = [f"{key}: {cells[0]}"] + [pad + c for c in cells[1:]]
        self.rows.append("\n".join(lines))

    def at(self, key, stencil, master, p, pins, *more):
        """a shape with its pin at p; `pins` its connection points relative to the pin (mm, in the
        order of the master's rows, already turned when the shape is)"""
        self.row(key, f'Stencil = "{stencil}"; Master = "{master}"', self.p.length("PinX", p[0]) + "; " + self.p.length("PinY", p[1]), *more)
        self.points[key] = [(p[0] + dx, p[1] + dy) for dx, dy in pins]

    def line(self, key, stencil, master, a, b, *more):
        """a 1-D master from point a = (shape, k) to b, glued to both (k from 1)"""
        pa = self.points[a[0]][a[1] - 1]
        pb = self.points[b[0]][b[1] - 1]
        self.row(key, f'Stencil = "{stencil}"; Master = "{master}"', self.p.length("BeginX", pa[0]) + "; " + self.p.length("BeginY", pa[1]),
                 self.p.length("EndX", pb[0]) + "; " + self.p.length("EndY", pb[1]),
                 f'BeginOn = "{a[0]}"; BeginPoint = {a[1]}; EndOn = "{b[0]}"; EndPoint = {b[1]}', *more)

    def text(self, key, p, w, h, texts):
        self.row(key, 'Stencil = "standard"; Master = "Text box"', self.p.length("PinX", p[0]) + "; " + self.p.length("PinY", p[1]),
                 self.p.length("Width", w) + "; " + self.p.length("Height", h), *[f'Text.{l} = "{texts[l]}"' for l in LANGS])

    def tip(self, p, w, h, texts):
        self.row("tip", 'Stencil = "callouts"; Master = "Tip"; Tip = TRUE', self.p.length("PinX", p[0]) + "; " + self.p.length("PinY", p[1]),
                 self.p.length("Width", w) + "; " + self.p.length("Height", h), *[f'Text.{l} = "{texts[l]}"' for l in LANGS])

    def render(self):
        return self.head + "\n[Shapes]\n" + "\n".join(self.rows) + "\n"


def tag(t):
    return [f'Text.{l} = "{t}"' for l in LANGS]


# the connection points of the masters relative to their pin (mm), as make_mech.py writes them
SOURCE = [(0, 5)]
SERVICE = [(-35, 0), (35, 0)]
VALVE_52 = [(10, -15), (15, 15), (15, -15), (5, 15), (5, -15), (-30, 0), (30, 0)]   # 1, 2, 3, 4, 5, 14, 12
CYLINDER = [(-20, -10), (10, -10)]                                                    # A, B
FLOW_UP = [(0, -15), (0, 15)]                    # the one-way flow control valve turned by 90°: inlet below
SILENCER = [(0, 5)]


def fluid_starter():
    st = Starter("sample", L5("Beispiel: Pneumatische Steuerung", "Sample: Pneumatic control", "Ejemplo: mando neumático",
                              "Esempio: comando pneumatico", "Exemple : commande pneumatique"),
                 L5("Ein doppelt wirkender Zylinder, gesteuert über ein 5/2-Magnetventil mit Wartungseinheit und Abluftdrosseln; zum Abwandeln.",
                    "A double-acting cylinder controlled by a 5/2 solenoid valve with service unit and exhaust throttles; to adapt.",
                    "Un cilindro de doble efecto mandado por una electroválvula 5/2 con unidad de mantenimiento y estranguladores de escape; para adaptar.",
                    "Un cilindro a doppio effetto comandato da un'elettrovalvola 5/2 con gruppo trattamento aria e strozzatori allo scarico; da adattare.",
                    "Un vérin double effet commandé par un électrodistributeur 5/2 avec unité de conditionnement et réducteurs à l'échappement ; à adapter."),
                 "Startdiagramm „Beispiel: Pneumatische Steuerung“ (VL-41): Druckquelle 0P1, Wartungseinheit 0Z1 in der\n"
                 "Zuleitung, 5/2-Wegeventil 1V1 (Elektromagnet, Feder), zwei Drosselrückschlagventile 1V2/1V3 (frei zum\n"
                 "Zylinder, gedrosselt zurück) in den Leitungen zum doppelt wirkenden Zylinder 1A1, Schalldämpfer an 3\n"
                 "und 5.  Kennzeichnung nach ISO 1219-2 (Anlage 0/1, Bauteilart, Nummer).", Plan(25))
    st.text("title", (140, 192), 250, 10, L5("Pneumatische Steuerung", "Pneumatic control", "Mando neumático", "Comando pneumatico",
                                              "Commande pneumatique"))
    st.at("cyl", "fluid_equipment", "Double-acting cylinder", (155, 165), CYLINDER, *tag("1A1"))
    st.at("v1", "fluid_valves", "5/2-way valve", (150, 80), VALVE_52, *tag("1V1"))
    st.at("fc1", "fluid_valves", "One-way flow control valve", (135, 125), FLOW_UP, "Angle = 90 deg", *tag("1V2"))
    st.at("fc2", "fluid_valves", "One-way flow control valve", (165, 125), FLOW_UP, "Angle = 90 deg", *tag("1V3"))
    st.at("src", "fluid_equipment", "Pressure source", (30, 15), SOURCE, *tag("0P1"))
    st.at("su", "fluid_equipment", "Service unit", (85, 30), SERVICE, *tag("0Z1"))
    st.at("s5", "fluid_equipment", "Silencer", (145, 45), SILENCER)
    st.at("s3", "fluid_equipment", "Silencer", (175, 45), SILENCER)
    st.line("l1", "fluid_valve_kit", "Working line", ("src", 1), ("su", 1))
    st.line("l2", "fluid_valve_kit", "Working line", ("su", 2), ("v1", 1))
    st.line("l3", "fluid_valve_kit", "Working line", ("v1", 4), ("fc1", 1))
    st.line("l4", "fluid_valve_kit", "Working line", ("fc1", 2), ("cyl", 1))
    st.line("l5", "fluid_valve_kit", "Working line", ("v1", 2), ("fc2", 1))
    st.line("l6", "fluid_valve_kit", "Working line", ("fc2", 2), ("cyl", 2))
    st.line("l7", "fluid_valve_kit", "Working line", ("v1", 5), ("s5", 1))
    st.line("l8", "fluid_valve_kit", "Working line", ("v1", 3), ("s3", 1))
    st.tip((235, 60), 90, 34, L5(
        "Tipp: Leitungen kleben an den Anschlüssen; Ventile auf einer Leitung setzen sich hinein. Betätigungen und Schaltstellungen wählen Sie im Kontextmenü. Diesen Hinweis können Sie löschen.",
        "Tip: Lines glue to the ports; valves dropped on a line sit in it. Choose actuators and switching positions in the context menu. You can delete this note.",
        "Consejo: las líneas se pegan a las conexiones; las válvulas sobre una línea se insertan en ella. Elija accionamientos y posiciones en el menú contextual. Puede borrar esta nota.",
        "Suggerimento: le linee si incollano alle connessioni; le valvole su una linea vi si inseriscono. Scegliete comandi e posizioni nel menu contestuale. Potete eliminare questa nota.",
        "Astuce : les conduites se collent aux orifices ; les valves posées sur une conduite s'y insèrent. Choisissez commandes et positions dans le menu contextuel. Vous pouvez supprimer cette note."))
    return st


def parts_starter():
    st = Starter("sample", L5("Beispiel: Schweißkonsole", "Sample: Welded bracket", "Ejemplo: escuadra soldada", "Esempio: staffa saldata",
                              "Exemple : console soudée"),
                 L5("Eine Grundplatte mit angeschweißter Rippe: Maß, Bezug, Rechtwinkligkeit, Oberfläche, Kehlnaht und Schraube; zum Abwandeln.",
                    "A base plate with a welded rib: dimension, datum, perpendicularity, surface texture, fillet weld and screw; to adapt.",
                    "Una placa base con un nervio soldado: cota, referencia, perpendicularidad, superficie, soldadura en ángulo y tornillo; para adaptar.",
                    "Una piastra di base con una nervatura saldata: quota, riferimento, perpendicolarità, rugosità, saldatura d'angolo e vite; da adattare.",
                    "Une platine avec une nervure soudée : cote, référence, perpendicularité, état de surface, soudure d'angle et vis ; à adapter."),
                 "Startdiagramm „Beispiel: Schweißkonsole“ (VL-41, Teile und Baugruppen) in echten Maßen auf A4 1:1:\n"
                 "Grundplatte 160 x 20 mm, Rippe 20 x 70 mm angeschweißt (Kehlnaht a4 beidseitig, Prozess 135), Lage der Rippe bemaßt, die linke\n"
                 "Fläche der Rippe rechtwinklig zu Bezug A (Unterseite der Platte) innerhalb 0,1 mm, Oberfläche oben\n"
                 "Ra 6,3 materialabtrennend, eine Zylinderschraube M10 x 40 durch die Platte.", Plan(25.4))
    st.text("title", (140, 192), 250, 10, L5("Schweißkonsole", "Welded bracket", "Escuadra soldada", "Staffa saldata", "Console soudée"))
    st.row("plate", 'Stencil = "standard"; Master = "Rectangle"', st.p.length("PinX", 130) + "; " + st.p.length("PinY", 70),
           st.p.length("Width", 160) + "; " + st.p.length("Height", 20))
    st.row("rib", 'Stencil = "standard"; Master = "Rectangle"', st.p.length("PinX", 150) + "; " + st.p.length("PinY", 115),
           st.p.length("Width", 20) + "; " + st.p.length("Height", 70))
    # the screw turned by -90 degrees: the head on top, its lower face on the plate's top (y 80), the
    # length l = 40 down through the plate; its box is d + l = 50 mm long, so the pin is 25 below the head
    st.row("screw", 'Stencil = "mech_screws"; Master = "Socket head cap screw"', st.p.length("PinX", 75) + "; " + st.p.length("PinY", 65),
           "Angle = -90 deg", *tag("1"))
    # the distance of the rib from the plate's left end, the dimension line 20 mm above the plate
    st.row("dim", 'Stencil = "dimensions"; Master = "Horizontal"', st.p.length("BeginX", 50) + "; " + st.p.length("BeginY", 80),
           st.p.length("EndX", 140) + "; " + st.p.length("EndY", 80), st.p.length("Controls.Line.Y", 20))
    # perpendicularity 0.1 to A, the leader on the rib's left face (x 140, y 125): the frame is 26 mm wide
    st.row("frame", 'Stencil = "mech_tolerances"; Master = "Tolerance frame"', st.p.length("PinX", 95) + "; " + st.p.length("PinY", 125),
           'Actions = "Characteristic7;Diameter"', 'Prop.Datum2 = ""',
           'Prop.Tolerance.de = "0,1"; Prop.Tolerance.en = "0.1"; Prop.Tolerance.es = "0,1"; Prop.Tolerance.it = "0,1"; Prop.Tolerance.fr = "0,1"',
           st.p.length("Controls.Leader.X", 58) + "; " + st.p.length("Controls.Leader.Y", 3.5))
    # datum A on the plate's lower face (y 60)
    st.row("datum", 'Stencil = "mech_tolerances"; Master = "Datum feature"', st.p.length("PinX", 185) + "; " + st.p.length("PinY", 35),
           st.p.length("Controls.Target.X", 3.5) + "; " + st.p.length("Controls.Target.Y", 28.5))
    # surface texture on the rib's top face (y 150), its tip 3 mm from its left edge
    st.row("surf", 'Stencil = "mech_tolerances"; Master = "Surface texture"', st.p.length("PinX", 163) + "; " + st.p.length("PinY", 156),
           'Prop.Requirement.de = "Ra 6,3"; Prop.Requirement.en = "Ra 6.3"; Prop.Requirement.es = "Ra 6,3"; Prop.Requirement.it = "Ra 6,3"; Prop.Requirement.fr = "Ra 6,3"')
    # the fillet weld on both sides of the rib's foot (x 160, y 80)
    st.row("weld", 'Stencil = "mech_welding"; Master = "Welding symbol"', st.p.length("PinX", 205) + "; " + st.p.length("PinY", 110),
           'Actions = "Side2"', 'Prop.Size = "a4"; Prop.Process = "135"',
           st.p.length("Controls.Arrow.X", -25) + "; " + st.p.length("Controls.Arrow.Y", -20))
    st.tip((245, 40), 80, 30, L5(
        "Tipp: Schrauben, Lager und Federn sind maßstäblich; Größe und Länge stehen in den Shape-Daten. Werte von Toleranzrahmen und Schweißangaben ebenso. Diesen Hinweis können Sie löschen.",
        "Tip: Screws, bearings and springs are to scale; size and length are in the shape data. So are the values of tolerance frames and welding symbols. You can delete this note.",
        "Consejo: tornillos, rodamientos y resortes están a escala; métrica y longitud están en los datos de forma, igual que los valores de tolerancias y soldaduras. Puede borrar esta nota.",
        "Suggerimento: viti, cuscinetti e molle sono in scala; filettatura e lunghezza sono nei dati della forma, come i valori di tolleranze e saldature. Potete eliminare questa nota.",
        "Astuce : vis, roulements et ressorts sont à l'échelle ; filetage et longueur sont dans les données de forme, comme les valeurs des tolérances et soudures. Vous pouvez supprimer cette note."))
    return st


PARTS_STENCILS = ["mech_screws", "mech_screws2", "mech_springs", "mech_tolerances", "mech_welding", "dimensions", "title_blocks"]
FLUID_STENCILS = ["fluid_valves", "fluid_equipment", "fluid_valve_kit"]


def write(folder, files):
    d = os.path.join(HERE, folder)
    os.makedirs(d, exist_ok=True)
    for name, text in files.items():
        with open(os.path.join(d, name), "w", encoding="utf-8", newline="\n") as f:
            f.write(text)


def main():
    write("mech_parts", {
        "template.txt": template(
            "mech_parts", "Part and Assembly Drawing",
            L5("Teile und Baugruppen", "Part and Assembly Drawing", "Dibujo de piezas y conjuntos", "Disegno di parti e assiemi",
               "Dessin de pièces et d'ensembles"),
            L5("Technische Zeichnungen von Teilen und Baugruppen: Normteile maßstäblich, Form- und Lagetoleranzen, Schweißangaben, Bemaßung und Schriftfelder.",
               "Technical drawings of parts and assemblies: standard parts to scale, geometrical tolerances, welding symbols, dimensions and title blocks.",
               "Dibujos técnicos de piezas y conjuntos: piezas normalizadas a escala, tolerancias geométricas, soldaduras, cotas y cajetines.",
               "Disegni tecnici di parti e assiemi: parti normalizzate in scala, tolleranze geometriche, saldature, quote e cartigli.",
               "Dessins techniques de pièces et d'ensembles : pièces normalisées à l'échelle, tolérances géométriques, soudures, cotes et cartouches."),
            112, PARTS_STENCILS, "mech_screws", ["sample"],
            "Teile und Baugruppen (VL-41, JD41): Normteile, Federn und Lager, Toleranzen, Schweißsymbole, dazu Bemaßung\n"
            "und Titelblöcke aus JD31; A4 bzw. Letter quer, Maßstab 1:1; ein Startdiagramm mit einer Schweißkonsole."),
        "sample.starter": parts_starter().render(),
    })
    write("fluid_power", {
        "template.txt": template(
            "fluid_power", "Fluid Power",
            L5("Fluidtechnik", "Fluid Power", "Neumática e hidráulica", "Oleodinamica e pneumatica", "Hydraulique et pneumatique"),
            L5("Schaltpläne der Pneumatik und Hydraulik nach ISO 1219: Wegeventile, Sperr-, Druck- und Stromventile, Zylinder, Pumpen, Aufbereitung und Leitungen.",
               "Pneumatic and hydraulic circuit diagrams to ISO 1219: directional, non-return, pressure and flow control valves, cylinders, pumps, conditioning and lines.",
               "Esquemas neumáticos e hidráulicos según ISO 1219: válvulas distribuidoras, antirretorno, de presión y de caudal, cilindros, bombas, tratamiento y líneas.",
               "Schemi pneumatici e oleodinamici secondo ISO 1219: valvole distributrici, di non ritorno, di pressione e di portata, cilindri, pompe, trattamento e linee.",
               "Schémas pneumatiques et hydrauliques selon l'ISO 1219 : distributeurs, clapets, valves de pression et de débit, vérins, pompes, conditionnement et conduites."),
            113, FLUID_STENCILS, "fluid_valves", ["sample"],
            "Fluidtechnik (VL-41, JD41): Schaltpläne nach ISO 1219-1/-2 mit den drei Fluidtechnik-Schablonen, A4 bzw.\n"
            "Letter quer; ein Startdiagramm mit einer pneumatischen Zylindersteuerung."),
        "sample.starter": fluid_starter().render(),
    })
    print("mech_parts, fluid_power")


if __name__ == "__main__":
    main()

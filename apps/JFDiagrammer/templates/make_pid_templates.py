#!/usr/bin/env python3
# make_pid_templates.py -- (JD38) writes the templates of Verfahrenstechnik (VL-42): pid (R&I-Fließbild,
# ISO 10628-2 and ISA 5.1) and process_flow (Verfahrensfließbild), each template.txt and its starter.
# Deterministic; run it after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/templates/make_pid_templates.py
#
# Why a generator: the starters are laid out once in mm on the 5 mm grid of the symbols; the US
# starter takes the same plan at 25 mm to the inch (the symbols' US measure), so every nozzle stays on
# the grid in both.  Pages: A4 landscape (US Letter), as the other engineering templates.  The pipes
# glue with both ends to the nozzles (BeginOn / EndOn); the valves sit between two pipes, as the app
# leaves them after a drop on a pipe.

import os

HERE = os.path.dirname(os.path.abspath(__file__))
LANGS = ("de", "en", "es", "it", "fr")
GEN = "# Erzeugt von templates/make_pid_templates.py (JD38) -- nicht von Hand ändern.\n"


def n(x):
    s = f"{x:.4f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def L5(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


def length(cell, v):
    """a cell with a length in both measures (US: 25 mm to the inch)"""
    return f"{cell} = {n(v)} mm; {cell}.us = {n(v / 25)} in"


# (JD51) the context register a template brings (VL-04): Plan (building plans), its space plan form,
# Verfahrenstechnik
REGISTERS = {'pid': 'process', 'process_flow': 'process'}


def template(folder, name_u, names, descs, order, stencils, active, starters, comment):
    s = GEN + "".join(f"# {l}\n" for l in comment.strip().splitlines())
    s += f"template: {name_u}\nfile: {folder}\n"
    s += "".join(f"name.{l}: {names[l]}\n" for l in LANGS)
    s += "".join(f"description.{l}: {descs[l]}\n" for l in LANGS)
    s += f"category: engineering\norder: {order}\nstencils: {', '.join(stencils)}\nactive: {active}\n"
    # (JD51) the register Plan or Verfahrenstechnik (templates/README.md, registers)
    if folder in REGISTERS:
        s += f"registers: {REGISTERS[folder]}\n"
    if starters:
        s += f"starters: {', '.join(starters)}\n"
    return s


class Starter:
    def __init__(self, name_u, names, descs, comment):
        self.head = GEN + "".join(f"# {l}\n" for l in comment.strip().splitlines())
        self.head += f"starter: {name_u}\n"
        self.head += "".join(f"name.{l}: {names[l]}\n" for l in LANGS)
        self.head += "".join(f"description.{l}: {descs[l]}\n" for l in LANGS)
        self.rows = []
        self.points = {}

    def row(self, key, *cells):
        pad = " " * (len(key) + 2)
        lines = [f"{key}: {cells[0]}"] + [pad + c for c in cells[1:]]
        self.rows.append("\n".join(lines))

    def at(self, key, stencil, master, p, pins, *more):
        """a symbol with its pin at p; `pins` its connection points relative to the pin (mm, in
        the order of the master's rows)"""
        self.row(key, f'Stencil = "{stencil}"; Master = "{master}"', length("PinX", p[0]) + "; " + length("PinY", p[1]), *more)
        self.points[key] = [(p[0] + dx, p[1] + dy) for dx, dy in pins]

    def pipe(self, key, stencil, master, a, b, *more):
        """a 1-D master from point a = (shape, k) to b, glued to both (k from 1)"""
        pa = self.points[a[0]][a[1] - 1]
        pb = self.points[b[0]][b[1] - 1]
        self.row(key, f'Stencil = "{stencil}"; Master = "{master}"', length("BeginX", pa[0]) + "; " + length("BeginY", pa[1]),
                 length("EndX", pb[0]) + "; " + length("EndY", pb[1]),
                 f'BeginOn = "{a[0]}"; BeginPoint = {a[1]}; EndOn = "{b[0]}"; EndPoint = {b[1]}', *more)

    def text(self, key, p, w, h, texts):
        self.row(key, 'Stencil = "standard"; Master = "Text box"', length("PinX", p[0]) + "; " + length("PinY", p[1]),
                 length("Width", w) + "; " + length("Height", h), *[f'Text.{l} = "{texts[l]}"' for l in LANGS])

    def tip(self, p, w, h, texts):
        self.row("tip", 'Stencil = "callouts"; Master = "Tip"; Tip = TRUE', length("PinX", p[0]) + "; " + length("PinY", p[1]),
                 length("Width", w) + "; " + length("Height", h), *[f'Text.{l} = "{texts[l]}"' for l in LANGS])

    def render(self):
        return self.head + "\n[Shapes]\n" + "\n".join(self.rows) + "\n"


def texts(t):
    return [f'Text.{l} = "{t[l]}"' for l in LANGS]


# the connection points of the masters relative to their pin (mm), as make_pid.py writes them
VESSEL = [(0, 20), (0, -20), (-10, -10), (10, -10), (-10, 0), (10, 0), (-10, 10), (10, 10)]
COLUMN = [(0, 30), (0, -30)] + [p for y in (-20, -10, 0, 10, 20) for p in ((-10, y), (10, y))]
TANK = [(0, 15), (0, -15), (-20, -5), (20, -5), (-20, 5), (20, 5)]
PUMP = [(-10, 0), (10, 0)]
HX = [(-10, 0), (10, 0), (0, 10), (0, -10)]
VALVE = [(-5, 0), (5, 0)]
CONTROL = [(-5, -5), (5, -5), (0, 10)]
INSTR = [(0, -5), (5, 0), (0, 5), (-5, 0)]
IFACE = [(-15, 0), (15, 0)]

TAG = L5("{}", "{}", "{}", "{}", "{}")


def tag(t):
    return texts(L5(t, t, t, t, t))


def pid_starter():
    st = Starter("sample", L5("Beispiel: R&I-Fließbild", "Sample: P&ID", "Ejemplo: diagrama P&ID", "Esempio: schema P&ID", "Exemple : schéma TI"),
                 L5("Ein Behälter, eine Pumpe, Armaturen, ein Wärmeübertrager und ein Tank mit Füllstandsregelung; zum Abwandeln.",
                    "A vessel, a pump, valves, a heat exchanger and a tank with a level control loop; to adapt.",
                    "Un recipiente, una bomba, válvulas, un intercambiador y un tanque con control de nivel; para adaptar.",
                    "Un recipiente, una pompa, valvole, uno scambiatore e un serbatoio con regolazione di livello; da adattare.",
                    "Un réservoir, une pompe, des robinets, un échangeur et un bac avec régulation de niveau ; à adapter."),
                 "Startdiagramm „Beispiel: R&I-Fließbild“ (VL-42): der Behälter B 101 läuft über die Pumpe P 101, den\n"
                 "Schieber V 101 und das Stellventil LV 101 durch den Wärmeübertrager W 101 in den Tank T 101; LIC 101\n"
                 "regelt den Füllstand über das Stellventil, TI 102 zeigt die Temperatur im Tank.  Die Leitungen kleben\n"
                 "an den Stutzen, die Armaturen sitzen zwischen zwei Leitungen.")
    st.text("title", (140, 192), 250, 10, L5("R&I-Fließbild", "P&ID", "Diagrama P&ID", "Schema P&ID", "Schéma TI"))
    st.at("in", "pid_annotations", "Interface", (35, 160), IFACE,
          *texts(L5("von Anlage 100", "from unit 100", "de la unidad 100", "dall'unità 100", "de l'unité 100")))
    st.at("b1", "pid_vessels", "Vessel", (70, 120), VESSEL, *tag("B 101"))
    st.at("p1", "pid_pumps", "Pump", (100, 70), PUMP, *tag("P 101"))
    st.at("v1", "pid_valves", "Gate valve", (130, 70), VALVE, *tag("V 101"))
    st.at("lv", "pid_valves", "Control valve", (160, 75), CONTROL, *tag("LV 101"))
    st.at("w1", "pid_heat", "Heat exchanger", (200, 70), HX, *tag("W 101"))
    st.at("t1", "pid_vessels", "Tank", (245, 110), TANK, *tag("T 101"))
    st.at("steam", "pid_annotations", "Interface", (165, 105), IFACE,
          *texts(L5("Dampf", "Steam", "Vapor", "Vapore", "Vapeur")))
    st.at("cond", "pid_annotations", "Interface", (240, 40), IFACE,
          *texts(L5("Kondensat", "Condensate", "Condensado", "Condensa", "Condensat")))
    st.at("lic", "pid_instruments", "Instrument", (110, 135), INSTR, 'Actions = "Kind1;Place1"', 'Prop.Letters = "LIC"; Prop.Number = "101"')
    st.at("ti", "pid_instruments", "Instrument", (265, 150), INSTR, 'Prop.Letters = "TI"; Prop.Number = "102"')
    st.pipe("l1", "pid_pipes", "Major pipeline", ("in", 2), ("b1", 1))
    st.pipe("l2", "pid_pipes", "Major pipeline", ("b1", 2), ("p1", 1))
    st.pipe("l3", "pid_pipes", "Major pipeline", ("p1", 2), ("v1", 1), 'Actions = "Flow0"')
    st.pipe("l4", "pid_pipes", "Major pipeline", ("v1", 2), ("lv", 1), 'Actions = "Flow0"')
    st.pipe("l5", "pid_pipes", "Major pipeline", ("lv", 2), ("w1", 1))
    st.pipe("l6", "pid_pipes", "Major pipeline", ("w1", 2), ("t1", 3))
    st.pipe("l7", "pid_pipes", "Minor pipeline", ("steam", 2), ("w1", 3))
    st.pipe("l8", "pid_pipes", "Minor pipeline", ("w1", 4), ("cond", 1))
    st.pipe("s1", "pid_instruments", "Signal line", ("b1", 8), ("lic", 4))
    st.pipe("s2", "pid_instruments", "Electric signal", ("lic", 2), ("lv", 3))
    st.pipe("s3", "pid_instruments", "Signal line", ("t1", 6), ("ti", 1))
    st.tip((60, 30), 100, 30, L5(
        "Tipp: Ziehen Sie Armaturen auf eine Leitung, sie setzen sich hinein. Kennbuchstaben und Nummer einer Messstelle stehen in den Shape-Daten. Diesen Hinweis können Sie löschen.",
        "Tip: Drag valves onto a pipe and they sit in it. An instrument's letters and number are in its shape data. You can delete this note.",
        "Consejo: arrastre válvulas sobre una tubería y se insertan en ella. Las letras y el número de un instrumento están en sus datos de forma. Puede borrar esta nota.",
        "Suggerimento: trascinate le valvole su una tubazione e vi si inseriscono. Lettere e numero di uno strumento sono nei suoi dati della forma. Potete eliminare questa nota.",
        "Astuce : faites glisser des robinets sur une tuyauterie, ils s'y insèrent. Les lettres et le numéro d'un instrument sont dans ses données de forme. Vous pouvez supprimer cette note."))
    return st


def pfd_starter():
    st = Starter("sample", L5("Beispiel: Destillation", "Sample: Distillation", "Ejemplo: destilación", "Esempio: distillazione", "Exemple : distillation"),
                 L5("Zulauf über Pumpe und Vorwärmer in eine Kolonne, Kondensator, Rücklaufbehälter und Destillatpumpe; zum Abwandeln.",
                    "Feed through a pump and a preheater into a column, condenser, reflux drum and distillate pump; to adapt.",
                    "Alimentación por bomba y precalentador a una columna, condensador, depósito de reflujo y bomba de destilado; para adaptar.",
                    "Alimentazione tramite pompa e preriscaldatore in una colonna, condensatore, serbatoio di riflusso e pompa del distillato; da adattare.",
                    "Alimentation par pompe et préchauffeur vers une colonne, condenseur, ballon de reflux et pompe de distillat ; à adapter."),
                 "Startdiagramm „Beispiel: Destillation“ (VL-42, Verfahrensfließbild): Zulauf über P 1 und den Vorwärmer\n"
                 "W 1 in die Kolonne K 1; oben über den Kondensator W 2 in den Behälter B 1, von dort mit P 2 als Destillat\n"
                 "hinaus; unten der Sumpf.  Ohne Messstellen und Armaturen (das Grundfließbild nach ISO 10628-1 kennt sie\n"
                 "nicht).")
    st.text("title", (140, 192), 250, 10, L5("Verfahrensfließbild", "Process flow diagram", "Diagrama de flujo de proceso",
                                              "Schema di flusso di processo", "Schéma de procédé"))
    st.at("feed", "pid_annotations", "Interface", (35, 100), IFACE, *texts(L5("Zulauf", "Feed", "Alimentación", "Alimentazione", "Alimentation")))
    st.at("p1", "pid_pumps", "Pump", (70, 100), PUMP, *tag("P 1"))
    st.at("w1", "pid_heat", "Heat exchanger", (105, 100), HX, *tag("W 1"))
    st.at("k1", "pid_vessels", "Column", (150, 100), COLUMN, *tag("K 1"))
    st.at("w2", "pid_heat", "Heat exchanger", (190, 160), HX, *tag("W 2"))
    st.at("b1", "pid_vessels", "Vessel", (230, 140), VESSEL, 'Actions = "Inside0"', *tag("B 1"))
    st.at("p2", "pid_pumps", "Pump", (230, 90), PUMP, *tag("P 2"))
    st.at("dist", "pid_annotations", "Interface", (255, 60), IFACE,
          *texts(L5("Destillat", "Distillate", "Destilado", "Distillato", "Distillat")))
    st.at("bot", "pid_annotations", "Interface", (175, 40), IFACE,
          *texts(L5("Sumpf", "Bottoms", "Fondo", "Fondo", "Résidu")))
    st.pipe("l1", "pid_pipes", "Major pipeline", ("feed", 2), ("p1", 1))
    st.pipe("l2", "pid_pipes", "Major pipeline", ("p1", 2), ("w1", 1))
    st.pipe("l3", "pid_pipes", "Major pipeline", ("w1", 2), ("k1", 7))
    st.pipe("l4", "pid_pipes", "Major pipeline", ("k1", 1), ("w2", 1))
    st.pipe("l5", "pid_pipes", "Major pipeline", ("w2", 2), ("b1", 7))
    st.pipe("l6", "pid_pipes", "Major pipeline", ("b1", 2), ("p2", 1))
    st.pipe("l7", "pid_pipes", "Major pipeline", ("p2", 2), ("dist", 1))
    st.pipe("l8", "pid_pipes", "Major pipeline", ("k1", 2), ("bot", 1))
    st.tip((60, 40), 90, 26, L5(
        "Tipp: Leitungen kleben an den Stutzen; ziehen Sie ein Gerät, die Leitungen folgen. Diesen Hinweis können Sie löschen.",
        "Tip: Pipes glue to the nozzles; drag a piece of equipment and the pipes follow. You can delete this note.",
        "Consejo: las tuberías se pegan a las tubuladuras; arrastre un equipo y las tuberías lo siguen. Puede borrar esta nota.",
        "Suggerimento: le tubazioni si incollano ai bocchelli; trascinate un'apparecchiatura e le tubazioni la seguono. Potete eliminare questa nota.",
        "Astuce : les tuyauteries se collent aux piquages ; déplacez un équipement et elles suivent. Vous pouvez supprimer cette note."))
    return st


PID_STENCILS = ["pid_vessels", "pid_pumps", "pid_heat", "pid_valves", "pid_instruments", "pid_pipes", "pid_equipment", "pid_annotations"]
PFD_STENCILS = ["pid_vessels", "pid_pumps", "pid_heat", "pid_equipment", "pid_pipes", "pid_valves", "pid_annotations"]


def write(folder, files):
    d = os.path.join(HERE, folder)
    os.makedirs(d, exist_ok=True)
    for name, text in files.items():
        with open(os.path.join(d, name), "w", encoding="utf-8", newline="\n") as f:
            f.write(text)


def main():
    write("pid", {
        "template.txt": template(
            "pid", "Piping and Instrumentation Diagram",
            L5("R&I-Fließbild", "Piping and Instrumentation Diagram", "Diagrama de tuberías e instrumentos", "Schema P&ID",
               "Schéma de tuyauterie et d'instrumentation"),
            L5("Rohrleitungs- und Instrumentenfließbilder nach ISO 10628 und ISA 5.1: Behälter, Pumpen, Wärmeübertrager, Armaturen, Messstellen und Leitungen.",
               "Piping and instrumentation diagrams to ISO 10628 and ISA 5.1: vessels, pumps, heat exchangers, valves, instruments and pipes.",
               "Diagramas de tuberías e instrumentos según ISO 10628 e ISA 5.1: recipientes, bombas, intercambiadores, válvulas, instrumentos y tuberías.",
               "Schemi P&ID secondo ISO 10628 e ISA 5.1: recipienti, pompe, scambiatori, valvole, strumenti e tubazioni.",
               "Schémas de tuyauterie et d'instrumentation selon l'ISO 10628 et l'ISA 5.1 : réservoirs, pompes, échangeurs, robinets, instruments et tuyauteries."),
            110, PID_STENCILS, "pid_vessels", ["sample"],
            "R&I-Fließbild (VL-42, JD38): Rohrleitungs- und Instrumentenfließbilder nach ISO 10628-2 und ISA 5.1 mit\n"
            "allen Verfahrenstechnik-Schablonen, A4 bzw. Letter quer; ein Startdiagramm mit Füllstandsregelung."),
        "sample.starter": pid_starter().render(),
    })
    write("process_flow", {
        "template.txt": template(
            "process_flow", "Process Flow Diagram",
            L5("Verfahrensfließbild", "Process Flow Diagram", "Diagrama de flujo de proceso", "Schema di flusso di processo", "Schéma de procédé"),
            L5("Verfahrensfließbilder nach ISO 10628: Apparate, Maschinen und Hauptleitungen eines Verfahrens.",
               "Process flow diagrams to ISO 10628: the apparatus, machines and main lines of a process.",
               "Diagramas de flujo de proceso según ISO 10628: aparatos, máquinas y líneas principales de un proceso.",
               "Schemi di flusso di processo secondo ISO 10628: apparecchi, macchine e linee principali di un processo.",
               "Schémas de procédé selon l'ISO 10628 : appareils, machines et lignes principales d'un procédé."),
            111, PFD_STENCILS, "pid_vessels", ["sample"],
            "Verfahrensfließbild (VL-42, JD38): Apparate, Maschinen und Hauptleitungen nach ISO 10628-2, A4 bzw.\n"
            "Letter quer; ein Startdiagramm mit einer kleinen Destillation."),
        "sample.starter": pfd_starter().render(),
    })
    print("pid, process_flow")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
# make_svc_templates.py -- (JD44) writes the templates of Pläne und Grundrisse › Haustechnik (VL-62):
# hvac_plan (HLK-Plan), hvac_control (HLK-Steuerungslogik) and plumbing_plan (Sanitär- und
# Rohrleitungsplan), each template.txt and its starter.  Deterministic; run it after a change here and
# commit what it writes:
#
#     python apps/JFDiagrammer/templates/make_svc_templates.py
#
# The two plans take JD31's flat (make_plan_templates.py: the same walls, doors and windows, A3
# landscape at 1:50, US Tabloid at 1/4" = 1'-0", the US plan scaled to fit) and put the building
# services into it: ducts glued to the fittings' points (BeginOn / EndOn), dampers and volume flow
# controllers lying on a duct's axis dock into it when the template is built (diagram_core::plan, as a
# drop in the app); pipes glued to the connections of the sanitary objects, valves between two pipes as
# the app leaves them after a drop on a pipe.  The control diagram is on paper (A3 at 1:1, US Tabloid,
# 25 mm to the inch as the symbols' US measure): the ducts of an air handling unit with their parts
# docked in, the sensors and the I/O module, the heating coil's water with pump and three-way valve.

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import make_plan_templates as PT  # noqa: E402

LANGS = ("de", "en", "es", "it", "fr")
GEN = "# Erzeugt von templates/make_svc_templates.py (JD44) -- nicht von Hand ändern.\n"
PT.GEN = GEN
L5 = PT.L5
n = PT.n


def texts(t):
    return [f'Text.{l} = "{t[l]}"' for l in LANGS]


def tag(t):
    return texts(L5(t, t, t, t, t))


# (JD51) the context register a template brings (VL-04): Plan (building plans), its space plan form,
# Verfahrenstechnik
REGISTERS = {'hvac_plan': 'plan', 'plumbing_plan': 'plan'}


def template(folder, name_u, names, descs, order, stencils, active, starters, comment, page):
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
    s += "\n" + page
    return s


# the control diagram: A3 at 1:1 (US Tabloid), lengths in mm, US at 25 mm to the inch
PAPER = """[PageSheet]
PageWidth = 420 mm
PageHeight = 297 mm
PageWidth.us = 17 in
PageHeight.us = 11 in
PrintPageOrientation = 2
"""


def plen(cell, v):
    return f"{cell} = {n(v)} mm; {cell}.us = {n(v / 25)} in"


class Paper(PT.Starter):
    """a starter on paper (lengths at 25 mm to the inch in the US measure)"""

    def line(self, key, stencil, master, b, e, *more):
        self.row(key, f'Stencil = "{stencil}"; Master = "{master}"', plen("BeginX", b[0]) + "; " + plen("BeginY", b[1]),
                 plen("EndX", e[0]) + "; " + plen("EndY", e[1]), *more)

    def at(self, key, stencil, master, p, *more):
        self.row(key, f'Stencil = "{stencil}"; Master = "{master}"', plen("PinX", p[0]) + "; " + plen("PinY", p[1]), *more)

    def text(self, key, p, w, h, t):
        self.row(key, 'Stencil = "standard"; Master = "Text box"', plen("PinX", p[0]) + "; " + plen("PinY", p[1]),
                 plen("Width", w) + "; " + plen("Height", h), *texts(t))

    def tip(self, p, w, h, t):
        self.row("tip", 'Stencil = "callouts"; Master = "Tip"; Tip = TRUE', plen("PinX", p[0]) + "; " + plen("PinY", p[1]),
                 plen("Width", w) + "; " + plen("Height", h), *texts(t))


def glued(a, ka, b, kb):
    return f'BeginOn = "{a}"; BeginPoint = {ka}; EndOn = "{b}"; EndPoint = {kb}'


X0, Y0, X1, Y1, XI, H = PT.X0, PT.Y0, PT.X1, PT.Y1, PT.XI, PT.H

# ------------------------------------------------------------------------------- HLK-Plan

TIP_HVAC = L5("Tipp: Ziehen Sie Kanäle auf die Seite und ihre Enden an die Punkte der Formstücke; Klappen und Volumenstromregler docken in einen Kanal, auf den Sie sie ziehen. Diesen Hinweis können Sie löschen.",
              "Tip: Drag ducts onto the page and their ends onto the fittings' points; dampers and VAV boxes dock into a duct you drag them onto. You can delete this note.",
              "Consejo: arrastre conductos a la página y sus extremos a los puntos de los accesorios; las compuertas y los reguladores se acoplan al conducto sobre el que los arrastra. Puede eliminar esta nota.",
              "Suggerimento: trascinare i canali sulla pagina e le loro estremità sui punti dei raccordi; serrande e regolatori si agganciano al canale su cui vengono trascinati. È possibile eliminare questa nota.",
              "Astuce : faites glisser des gaines sur la page et leurs extrémités sur les points des raccords ; registres et régulateurs s'insèrent dans la gaine sur laquelle vous les déposez. Vous pouvez supprimer cette note.")


def hvac_starter():
    st = PT.Starter("sample", L5("Beispiel: Lüftung", "Sample: Ventilation", "Ejemplo: ventilación", "Esempio: ventilazione", "Exemple : ventilation"),
                    L5("Die kleine Wohnung mit Zu- und Abluftkanälen, Formstücken, Klappe, Volumenstromregler und Luftdurchlässen im Maßstab 1:50.",
                       "The small flat with supply and extract ducts, fittings, a damper, a VAV box and air terminals at a scale of 1:50.",
                       "La vivienda pequeña con conductos de impulsión y extracción, accesorios, compuerta, regulador y difusores a escala 1:50.",
                       "Il piccolo appartamento con canali di mandata e ripresa, raccordi, serranda, regolatore e diffusori in scala 1:50.",
                       "Le petit appartement avec gaines de soufflage et de reprise, raccords, registre, régulateur et diffuseurs à l'échelle 1:50."),
                    "Startdiagramm „Beispiel: Lüftung“ (VL-62, JD44): die Wohnung aus dem Grundriss (JD31); ein Zuluftkanal von der\n"
                    "Außenwand mit Klappe zum T-Stück, ein Abzweig zum Zuluftdurchlass im Wohnraum, der Durchgang über Volumenstromregler,\n"
                    "Übergang und Bogen zum Durchlass im Büro; ein Abluftkanal zum Abluftdurchlass; Wandgitter in der Innenwand.")
    PT.walls(st)
    L = PT.length
    yd = Y1 - 900
    air2 = 'Actions = "Air2"'

    def size(w, d=None):
        """a duct's or fitting's width (and height) in both measures, the US plan scaled as its walls"""
        return L("Prop.Width", w) + ("; " + L("Prop.Depth", d) if d else "")

    # fittings first (the ducts glue to their points); placed so that their points lie on the axes:
    # the tee (run 800 x 400, branch 300 x 300) turned by 180 degrees has its run's axis 150 above its
    # pin and the branch down; the elbow (250 wide, inner radius 150) turned by 90 degrees is entered at
    # its outlet from the left (200 left of the pin, 75 above) and leaves downwards (75 right of the pin)
    st.at("tee", "hvac_ducts", "Tee", (5250, yd - 150), air2, "Angle = 180 deg", size(400), L("Prop.Length", 800),
          L("Prop.BranchWidth", 250) + "; " + L("Prop.BranchLength", 300))
    st.at("tr", "hvac_ducts", "Duct transition", (6900, yd), air2, size(400), L("Prop.Width2", 250) + "; " + L("Prop.Length", 400))
    st.at("el", "hvac_ducts", "Elbow", (8600, yd - 75), air2, "Angle = 90 deg", size(250), L("Prop.Radius", 150))
    st.at("sd1", "hvac_diffusers", "Supply diffuser", (5250, (Y0 + Y1) / 2 + 500))
    st.at("sd2", "hvac_diffusers", "Supply diffuser", (8675, Y0 + 2500))
    st.at("rd", "hvac_diffusers", "Return diffuser", (10300, Y1 - 1500))
    # ducts
    st.line("d1", "hvac_ducts", "Duct", (X0 + H, yd), (4850, yd), air2, 'EndOn = "tee"; EndPoint = 2', size(400, 200))
    st.line("d2", "hvac_ducts", "Duct", (5250, yd - 500), (5250, 7450), air2, glued("tee", 3, "sd1", 1), size(250, 200))
    st.line("d3", "hvac_ducts", "Duct", (5650, yd), (6700, yd), 'Actions = "Air2;ShowSize"', glued("tee", 1, "tr", 1), size(400, 200))
    st.line("d4", "hvac_ducts", "Duct", (7100, yd), (8400, yd), air2, glued("tr", 2, "el", 2), size(250, 200))
    st.line("d5", "hvac_ducts", "Duct", (8675, yd - 275), (8675, Y0 + 2500), air2, glued("el", 1, "sd2", 1), size(250, 200))
    st.line("d6", "hvac_ducts", "Duct", (X1 - H, Y1 - 1500), (10300, Y1 - 1500), 'Actions = "Air3"', 'EndOn = "rd"; EndPoint = 1',
            size(250, 200))
    # a damper and a volume flow controller on the ducts' axes: they dock in when the template is built
    st.line("dmp", "hvac_ducts", "Damper", (X0 + 350, yd), (X0 + 600, yd))
    st.line("vav", "hvac_ducts", "VAV box", (5800, yd), (6300, yd))
    st.line("wg", "hvac_diffusers", "Wall grille", (XI, Y0 + 1200), (XI, Y0 + 1700))
    PT.title_block(st)
    PT.tip(st, TIP_HVAC)
    st.text("t_living", ((X0 + XI) / 2, Y0 + 1200), 3000, 400, PT.ROOMS["living"])
    st.text("t_office", ((XI + X1) / 2, Y0 + 1200), 3000, 400, PT.ROOMS["office"])
    return st


# ------------------------------------------------------------------------------- HLK-Steuerungslogik

TIP_CONTROL = L5("Tipp: Ziehen Sie Filter, Register, Ventilatoren und Klappen auf einen Kanal: Sie docken hinein und wandern mit ihm. Diesen Hinweis können Sie löschen.",
                 "Tip: Drag filters, coils, fans and dampers onto a duct: they dock into it and move with it. You can delete this note.",
                 "Consejo: arrastre filtros, baterías, ventiladores y compuertas a un conducto: se acoplan y se mueven con él. Puede eliminar esta nota.",
                 "Suggerimento: trascinare filtri, batterie, ventilatori e serrande su un canale: vi si agganciano e si muovono con esso. È possibile eliminare questa nota.",
                 "Astuce : faites glisser filtres, batteries, ventilateurs et registres sur une gaine : ils s'y insèrent et la suivent. Vous pouvez supprimer cette note.")


def control_starter():
    st = Paper("sample", L5("Beispiel: Lüftungsanlage", "Sample: Air handling unit", "Ejemplo: unidad de tratamiento de aire",
                            "Esempio: unità di trattamento aria", "Exemple : centrale de traitement d'air"),
               L5("Eine Lüftungsanlage mit Außen-, Zu-, Ab- und Fortluft, Filter, Registern, Ventilatoren, Fühlern und dem Heizkreis.",
                  "An air handling unit with outdoor, supply, extract and exhaust air, filter, coils, fans, sensors and the heating circuit.",
                  "Una unidad de tratamiento de aire con aire exterior, impulsión, extracción y expulsión, filtro, baterías, ventiladores, sensores y circuito de calefacción.",
                  "Un'unità di trattamento aria con aria esterna, di mandata, di ripresa ed espulsa, filtro, batterie, ventilatori, sensori e circuito di riscaldamento.",
                  "Une centrale de traitement d'air avec air neuf, soufflé, repris et rejeté, filtre, batteries, ventilateurs, sondes et circuit de chauffage."),
               "Startdiagramm „Beispiel: Lüftungsanlage“ (VL-62, JD44): oben Außenluft mit Klappe und Filter, Zuluft mit Erhitzer,\n"
               "Kühler und Ventilator; unten Abluft mit Ventilator und Fortluft mit Klappe (die Teile docken beim Bauen in die\n"
               "Kanäle); Temperatur- und Feuchtefühler an der Zuluft, alle Wirklinien zum E/A-Modul; der Heizkreis des Erhitzers mit\n"
               "Dreiwegeventil und Pumpe.")
    st.text("title", (210, 280), 300, 10, L5("Lüftungsanlage – Regelschema", "Air handling unit – control diagram",
                                             "Unidad de tratamiento de aire – esquema de control", "Unità di trattamento aria – schema di regolazione",
                                             "Centrale de traitement d'air – schéma de régulation"))
    ys, ye = 170, 90
    st.line("aul", "hvac_schematic", "Supply duct", (40, ys), (120, ys), 'Actions = "Air1"')
    st.line("zul", "hvac_schematic", "Supply duct", (120, ys), (380, ys))
    st.line("abl", "hvac_schematic", "Return duct", (380, ye), (200, ye))
    st.line("fol", "hvac_schematic", "Return duct", (200, ye), (40, ye), 'Actions = "Air4"')
    # the kinds of air as labels at the ducts' open ends
    for key, p, t in [("t_aul", (60, ys + 17), L5("Außenluft", "Outdoor air", "Aire exterior", "Aria esterna", "Air neuf")),
                      ("t_zul", (360, ys + 17), L5("Zuluft", "Supply air", "Aire de impulsión", "Aria di mandata", "Air soufflé")),
                      ("t_abl", (360, ye - 17), L5("Abluft", "Extract air", "Aire de extracción", "Aria di ripresa", "Air repris")),
                      ("t_fol", (60, ye - 17), L5("Fortluft", "Exhaust air", "Aire de expulsión", "Aria espulsa", "Air rejeté"))]:
        st.text(key, p, 40, 8, t)
    for key, master, x0, x1, y in [("k1", "Control damper", 60, 80, ys), ("f1", "Air filter", 95, 115, ys), ("h1", "Heating coil", 160, 180, ys),
                                   ("c1", "Cooling coil", 195, 215, ys), ("v1", "AHU fan", 240, 260, ys),
                                   ("v2", "AHU fan", 300, 280, ye), ("f2", "Air filter", 345, 325, ye), ("k2", "Control damper", 80, 60, ye)]:
        st.line(key, "hvac_schematic", master, (x0, y), (x1, y))
    # sensors on the supply air and the I/O module above them
    st.at("te", "hvac_controls", "Temperature sensor", (322.5, 210), 'Prop.Number = "101"')
    st.at("me", "hvac_controls", "Humidity sensor", (362.5, 210), 'Prop.Number = "102"')
    st.at("io", "hvac_controls", "IO module", (342.5, 250))
    st.row("s1", 'Stencil = "hvac_controls"; Master = "HVAC signal line"; From = "te"; To = "zul"')
    st.row("s2", 'Stencil = "hvac_controls"; Master = "HVAC signal line"; From = "me"; To = "zul"')
    st.line("w1", "hvac_controls", "HVAC electric signal", (322.5, 215), (332.5, 250), glued("te", 3, "io", 1))
    st.line("w2", "hvac_controls", "HVAC electric signal", (362.5, 215), (352.5, 250), glued("me", 3, "io", 2))
    # the heating coil's water: coil top -> three-way valve -> pump
    st.at("tv", "hvac_schematic", "HVAC three-way valve", (170, 205), "Angle = 90 deg", *tag("V1"))
    st.at("pu", "hvac_schematic", "HVAC pump", (170, 240), "Angle = 90 deg", *tag("P1"))
    st.line("r1", "hvac_schematic", "HVAC pipe", (170, ys + 10), (170, 200), glued("h1", 3, "tv", 1), 'Actions = "Flow0"')
    st.line("r2", "hvac_schematic", "HVAC pipe", (170, 210), (170, 230), glued("tv", 2, "pu", 1))
    st.tip((95, 250), 110, 25, TIP_CONTROL)
    return st


# ------------------------------------------------------------------------------- Sanitär- und Rohrleitungsplan

TIP_PLUMBING = L5("Tipp: Kleben Sie Rohrleitungen an die Anschlüsse der Objekte und wählen Sie das Medium im Kontextmenü; Ventile setzen sich in die Leitung, auf die Sie sie ziehen. Diesen Hinweis können Sie löschen.",
                  "Tip: Glue pipes to the objects' connections and choose the medium in the context menu; valves sit in the pipe you drag them onto. You can delete this note.",
                  "Consejo: pegue las tuberías a las conexiones de los aparatos y elija el fluido en el menú contextual; las válvulas se insertan en la tubería sobre la que las arrastra. Puede eliminar esta nota.",
                  "Suggerimento: incollare le tubazioni agli attacchi degli apparecchi e scegliere il fluido nel menu contestuale; le valvole si inseriscono nella tubazione su cui vengono trascinate. È possibile eliminare questa nota.",
                  "Astuce : collez les tuyauteries aux raccords des appareils et choisissez le fluide dans le menu contextuel ; les robinets s'insèrent dans la tuyauterie sur laquelle vous les déposez. Vous pouvez supprimer cette note.")


def plumbing_starter():
    st = PT.Starter("sample", L5("Beispiel: Bad und Heizung", "Sample: Bathroom and heating", "Ejemplo: baño y calefacción",
                                 "Esempio: bagno e riscaldamento", "Exemple : salle de bain et chauffage"),
                    L5("Die kleine Wohnung mit Bad, Trinkwasser- und Abwasserleitungen, Absperrventilen und einem Heizkörper im Maßstab 1:50.",
                       "The small flat with a bathroom, drinking water and waste water pipes, shut-off valves and a radiator at a scale of 1:50.",
                       "La vivienda pequeña con baño, tuberías de agua y desagüe, válvulas de cierre y un radiador a escala 1:50.",
                       "Il piccolo appartamento con bagno, tubazioni di acqua e scarico, valvole di intercettazione e un radiatore in scala 1:50.",
                       "Le petit appartement avec salle de bain, conduites d'eau et d'évacuation, robinets d'arrêt et un radiateur à l'échelle 1:50."),
                    "Startdiagramm „Beispiel: Bad und Heizung“ (VL-62, JD44): die Wohnung aus dem Grundriss (JD31); im Büro als Bad\n"
                    "Waschtisch, WC und Dusche an der Wand, Kalt- und Warmwasser von den Absperrventilen an der Innenwand, Abwasser zum\n"
                    "Fallrohr; im Wohnraum ein Heizkörper unter dem Fenster mit Vor- und Rücklauf.")
    PT.walls(st)
    top = Y1 - H
    # the bathroom (the right room): washbasin, WC and shower along the top wall, the shut-off valves for
    # cold and hot water left of them at the inner wall (in from below, out at the top), the waste water
    # stack between WC and shower
    st.at("wb", "sanitary", "Sanitary washbasin", (XI + 1100, top - 240))
    st.at("wc", "sanitary", "Sanitary toilet", (XI + 2050, top - 350))
    st.at("sh", "sanitary", "Sanitary shower tray", (X1 - H - 450, top - 450))
    st.at("vc", "piping_valves1", "Building ball valve", (XI + 250, top - 1600), "Angle = 90 deg")
    st.at("vh", "piping_valves1", "Building ball valve", (XI + 550, top - 1600), "Angle = 90 deg")
    st.at("ws", "piping_pipes1", "Pipe junction", (XI + 2050, top - 1000))
    pwc, pwh, sw = 'Actions = "Medium1;Flow0"', 'Actions = "Medium2;Flow0"', 'Actions = "Medium6"'
    # one label per medium is enough: the other pipes of the same medium hide theirs (ShowLabel)
    pwc_, sw_ = 'Actions = "Medium1;Flow0;ShowLabel"', 'Actions = "Medium6;ShowLabel"'
    st.line("c1", "piping_pipes1", "Building pipe", (XI + 250, top - 1400), (XI + 1160, top), pwc, glued("vc", 2, "wb", 1))
    st.line("c2", "piping_pipes1", "Building pipe", (XI + 250, top - 1400), (XI + 2050, top), pwc_, glued("vc", 2, "wc", 1))
    st.line("c3", "piping_pipes1", "Building pipe", (XI + 250, top - 1400), (X1 - H - 450, top), pwc_, glued("vc", 2, "sh", 1))
    st.line("h1", "piping_pipes1", "Building pipe", (XI + 550, top - 1400), (XI + 1040, top), pwh, glued("vh", 2, "wb", 2))
    st.line("w1", "piping_pipes1", "Building pipe", (XI + 1100, top), (XI + 2000, top - 1000), sw, glued("wb", 3, "ws", 1))
    st.line("w2", "piping_pipes1", "Building pipe", (XI + 2050, top), (XI + 2050, top - 950), sw_, glued("wc", 2, "ws", 3))
    st.line("w3", "piping_pipes1", "Building pipe", (X1 - H - 450, top - 450), (XI + 2100, top - 1000), sw_, glued("sh", 2, "ws", 2))
    # heating: the radiator under the living room's window, flow and return from their valves at the inner wall
    st.at("rad", "sanitary", "Radiator", (X0 + 2500, top - 150))
    st.at("hv", "piping_valves1", "Building ball valve", (XI - 600, top - 1600), "Angle = 90 deg")
    st.at("hr", "piping_valves1", "Building ball valve", (XI - 300, top - 1600), "Angle = 90 deg")
    st.line("f1", "piping_pipes1", "Building pipe", (XI - 600, top - 1400), (X0 + 2000, top - 150), 'Actions = "Medium4;Flow0"',
            glued("hv", 2, "rad", 1))
    st.line("r1", "piping_pipes1", "Building pipe", (X0 + 3000, top - 150), (XI - 300, top - 1400), 'Actions = "Medium5;Flow0"',
            glued("rad", 2, "hr", 2))
    PT.title_block(st)
    PT.tip(st, TIP_PLUMBING)
    st.text("t_living", ((X0 + XI) / 2, (Y0 + Y1) / 2), 3000, 400, PT.ROOMS["living"])
    st.text("t_bath", ((XI + X1) / 2, (Y0 + Y1) / 2), 3000, 400, L5("Bad", "Bathroom", "Baño", "Bagno", "Salle de bain"))
    return st


# ------------------------------------------------------------------------------- the templates

def main():
    PT.write("hvac_plan", {
        "template.txt": template(
            "hvac_plan", "HVAC Plan",
            L5("HLK-Plan", "HVAC Plan", "Plano de climatización", "Pianta HVAC", "Plan CVC"),
            L5("Lüftungs- und Klimapläne im Maßstab 1:50: Kanäle und Formstücke in echter Größe, Klappen und Volumenstromregler docken in den Kanal, Luftdurchlässe mit Luftart und Volumenstrom.",
               "Ventilation and air conditioning plans at a scale of 1:50: ducts and fittings in real size, dampers and VAV boxes dock into the duct, air terminals with kind of air and air flow.",
               "Planos de ventilación y climatización a escala 1:50: conductos y accesorios a tamaño real, compuertas y reguladores acoplados al conducto, difusores con tipo de aire y caudal.",
               "Piante di ventilazione e climatizzazione in scala 1:50: canali e raccordi in grandezza reale, serrande e regolatori agganciati al canale, diffusori con tipo di aria e portata.",
               "Plans de ventilation et de climatisation à l'échelle 1:50 : gaines et raccords en taille réelle, registres et régulateurs insérés dans la gaine, diffuseurs avec type d'air et débit."),
            85, ["hvac_ducts", "hvac_diffusers", "hvac_equipment", "walls", "dimensions", "annotations", "title_blocks"], "hvac_ducts", ["sample"],
            "HLK-Plan (VL-62, JD44): A3 quer 1:50 (US Tabloid, 1/4\" = 1'-0\"), HLK-Kanäle vorn, dazu Luftdurchlässe, HLK-Geräte,\n"
            "Wände, Bemaßung, Anmerkungen und Titelblöcke; ein Startdiagramm mit der Lüftung der Wohnung aus dem Grundriss.",
            PT.PAGE),
        "sample.starter": hvac_starter().render(),
    })
    PT.write("hvac_control", {
        "template.txt": template(
            "hvac_control", "HVAC Control Logic Diagram",
            L5("HLK-Steuerungslogik", "HVAC Control Logic Diagram", "Lógica de control de climatización", "Logica di controllo HVAC",
               "Logique de commande CVC"),
            L5("Regelschemata von Lüftungs- und Klimaanlagen nach DIN EN 12792: Kanäle mit den Bauteilen, die hineindocken, Fühler und Stellglieder der Gebäudeautomation, Wasserseite mit Pumpen und Ventilen.",
               "Control diagrams of ventilation and air conditioning units to EN 12792: ducts with the parts that dock into them, sensors and actuators of building automation, the water side with pumps and valves.",
               "Esquemas de control de unidades de ventilación y climatización según EN 12792: conductos con las piezas acopladas, sensores y actuadores, lado de agua con bombas y válvulas.",
               "Schemi di regolazione di impianti di ventilazione e climatizzazione secondo EN 12792: canali con i componenti agganciati, sensori e attuatori, lato acqua con pompe e valvole.",
               "Schémas de régulation des centrales de ventilation et de climatisation selon l'EN 12792 : gaines avec les éléments insérés, sondes et actionneurs, côté eau avec pompes et vannes."),
            86, ["hvac_schematic", "hvac_controls", "hvac_equipment", "piping_valves2"], "hvac_schematic", ["sample"],
            "HLK-Steuerungslogik (VL-62, JD44): A3 quer 1:1 (US Tabloid), HLK-Anlagenschema vorn, dazu HLK-Regelung, HLK-Geräte und\n"
            "Ventile 2; ein Startdiagramm mit einer Lüftungsanlage.",
            PAPER),
        "sample.starter": control_starter().render(),
    })
    PT.write("plumbing_plan", {
        "template.txt": template(
            "plumbing_plan", "Plumbing and Piping Plan",
            L5("Sanitär- und Rohrleitungsplan", "Plumbing and Piping Plan", "Plano de fontanería y tuberías", "Pianta impianto idrico e tubazioni",
               "Plan de plomberie et de tuyauterie"),
            L5("Sanitär- und Heizungspläne im Maßstab 1:50: Sanitärobjekte und Heizkörper in echter Größe, Rohrleitungen nach Medium, Armaturen, die sich in die Leitung setzen.",
               "Plumbing and heating plans at a scale of 1:50: sanitary objects and radiators in real size, pipes by medium, valves that sit in the pipe.",
               "Planos de fontanería y calefacción a escala 1:50: aparatos sanitarios y radiadores a tamaño real, tuberías por fluido, válvulas que se insertan en la tubería.",
               "Piante idrauliche e di riscaldamento in scala 1:50: sanitari e radiatori in grandezza reale, tubazioni per fluido, valvole che si inseriscono nella tubazione.",
               "Plans de plomberie et de chauffage à l'échelle 1:50 : appareils sanitaires et radiateurs en taille réelle, tuyauteries par fluide, robinets insérés dans la conduite."),
            87, ["sanitary", "piping_pipes1", "piping_pipes2", "piping_valves1", "piping_valves2", "walls", "dimensions", "annotations",
                 "title_blocks"], "sanitary", ["sample"],
            "Sanitär- und Rohrleitungsplan (VL-62, JD44): A3 quer 1:50 (US Tabloid, 1/4\" = 1'-0\"), Sanitär und Heizung vorn, dazu\n"
            "Rohre und Ventile, Wände, Bemaßung, Anmerkungen und Titelblöcke; ein Startdiagramm mit Bad und Heizkörpern.",
            PT.PAGE),
        "sample.starter": plumbing_starter().render(),
    })


if __name__ == "__main__":
    main()

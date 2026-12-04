#!/usr/bin/env python3
# make_escape_plan.py -- (JD34) writes the stencil stencils/escape_plan (SH-E08 Flucht- und
# Rettungspläne).  Deterministic; run it after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_escape_plan.py
#
# The plan follows the system of DIN ISO 23601 (escape and evacuation plan signs): a header with the
# words "Flucht- und Rettungsplan" on safety green (height 7 % of the plan's smaller side, capitals at
# least 60 % of it), the floor plan of JD31 (walls, doors, stairs) with the escape routes in green and
# the direction arrows, the location of the viewer ("Sie sind hier"), the safety equipment, the
# assembly point, an overview plan, a legend, the notices for fire and accidents and the plan's data
# (designer, facility, floor, date and revision, plan number).  Safety signs at least 7 mm on paper
# (here 10 mm, paper size: they keep their size on a page of any scale).
#
# Signs: the user's decision of JD31 holds -- own pictograms, no tracing of the graphics of ISO
# 7010; the shapes and the safety colours after ISO 3864-1 (green: safe condition, red: fire
# equipment), fixed because the colour is the sign's meaning (a justified exception of the style
# rules, like the safety signs of SH-274).  DIN ISO 23601 asks for the signs of ISO 7010 (5 k): a
# plan from these shapes follows the system of the standard, its signs are our own (stencils/README.md).
# The plan's world is fixed too: white ground, black lines, light green routes.

import math

import plans_common
from plans_common import Master, write_stencil, LANGS, q, n, moveto, lineto, ellipse, rect, poly, W, H
from make_net_docs import kw, L, prop5, five_user
from make_signs import part_text, P, R, C, box, rotated

plans_common.TAG = "JD34"
GEN = "make_escape_plan.py"
FOLDER = "escape_plan"

GREEN, RED, BLACK, WHITE = "#237F52", "#C1121C", "#1E1E1E", "#FFFFFF"
ROUTE1, ROUTE2 = "#9FD3AB", "#CFEBD5"
SIGN = 10.0   # mm on paper


def sign(file, name_u, names, prompts, keywords, comment, colour, pieces):
    """a safety sign: the square in the safety colour (the group), the own pictogram in white (part Pictogram)"""
    m = Master(file, name_u, names, prompts, keywords, comment=comment)
    m.cells(Width=L(SIGN, 0.4), Height=L(SIGN, 0.4), FillForegnd=colour, FillBkgnd=colour, FillPattern="1", LinePattern="0",
            ShdwPattern="0", SelectMode="0", DisplayMode="1")
    m.user([("msvShapeCategories", q("EscapePlan;SafetySign"))])
    m.geom(rect("0", "0", "Width", "Height"), noline=True, comment="das Feld in der Sicherheitsfarbe")
    m.connections([("Width*0.5", "Height*0.5")])
    m.part("Pictogram", part_text(WHITE, pieces))
    return m


def prompt(kind, what):
    """the prompt of a sign: kind (safe / fire) and what the pictogram shows"""
    head = {"safe": kw("Rettungszeichen", "Safe condition sign", "Señal de salvamento", "Segnale di salvataggio", "Signal de sauvetage"),
            "fire": kw("Brandschutzzeichen", "Fire equipment sign", "Señal de equipo contra incendios", "Segnale antincendio",
                       "Signal de matériel d'incendie")}[kind]
    tail = {"safe": kw("Grün nach ISO 3864-1, eigenes Piktogramm", "green after ISO 3864-1, own pictogram",
                       "verde según ISO 3864-1, pictograma propio", "verde secondo ISO 3864-1, pittogramma proprio",
                       "vert selon ISO 3864-1, pictogramme propre"),
            "fire": kw("Rot nach ISO 3864-1, eigenes Piktogramm", "red after ISO 3864-1, own pictogram",
                       "rojo según ISO 3864-1, pictograma propio", "rosso secondo ISO 3864-1, pittogramma proprio",
                       "rouge selon ISO 3864-1, pictogramme propre")}[kind]
    return {l: f"{head[l]}: {what[l]}; {tail[l]}." for l in LANGS}


def emergency_exit():
    frame = [(0.52, 0.56), (0.52, 0.86), (0.86, 0.86), (0.86, 0.14), (0.80, 0.14), (0.80, 0.80), (0.58, 0.80), (0.58, 0.56)]
    arrow = [(0.12, 0.40), (0.60, 0.40), (0.60, 0.33), (0.77, 0.46), (0.60, 0.59), (0.60, 0.52), (0.12, 0.52)]
    return sign("emergency_exit", "Emergency exit",
                kw("Notausgang", "Emergency exit", "Salida de emergencia", "Uscita di emergenza", "Sortie de secours"),
                prompt("safe", kw("ein Pfeil in eine Türöffnung", "an arrow into a doorway", "una flecha hacia una puerta",
                                  "una freccia verso una porta", "une flèche vers une porte")),
                kw("Notausgang, Ausgang, Fluchtweg, Rettungsweg, Tür, Rettungszeichen", "emergency exit, exit, escape route, door, safety sign",
                   "salida de emergencia, salida, evacuación, puerta", "uscita di emergenza, uscita, via di fuga, porta",
                   "sortie de secours, sortie, évacuation, porte"),
                "Notausgang (SH-E08): eigenes Piktogramm, ein Pfeil durch die Türzarge in die Öffnung (die linke Zarge mit\n"
                "Fugen um den Schaft); Grün nach ISO 3864-1.", GREEN,
                [(P(frame), "Zarge und Sturz"), (R(0.52, 0.14, 0.58, 0.36), "linke Zarge unten"), (P(arrow), "Pfeil")])


def first_aid():
    cross = [(0.38, 0.16), (0.62, 0.16), (0.62, 0.38), (0.84, 0.38), (0.84, 0.62), (0.62, 0.62), (0.62, 0.84), (0.38, 0.84),
             (0.38, 0.62), (0.16, 0.62), (0.16, 0.38), (0.38, 0.38)]
    return sign("first_aid", "First aid",
                kw("Erste Hilfe", "First aid", "Primeros auxilios", "Pronto soccorso", "Premiers secours"),
                prompt("safe", kw("ein Kreuz", "a cross", "una cruz", "una croce", "une croix")),
                kw("Erste Hilfe, Verbandkasten, Sanitäter, Rettungszeichen", "first aid, first-aid kit, safety sign",
                   "primeros auxilios, botiquín, señal", "pronto soccorso, cassetta, segnale", "premiers secours, trousse, signal"),
                "Erste Hilfe (SH-E08): griechisches Kreuz aus fünf gleichen Quadraten; Grün nach ISO 3864-1.", GREEN,
                [(P(cross), "Kreuz")])


def assembly_point():
    arrow = [(0.10, 0.465), (0.25, 0.465), (0.25, 0.41), (0.36, 0.5), (0.25, 0.59), (0.25, 0.535), (0.10, 0.535)]
    pieces = [(P(rotated(arrow, a)), "vier Pfeile zur Mitte" if a == 0 else None) for a in (0, 90, 180, 270)]
    pieces.append((C(0.5, 0.5, 0.09), "die Mitte"))
    return sign("assembly_point", "Assembly point",
                kw("Sammelstelle", "Assembly point", "Punto de reunión", "Punto di raccolta", "Point de rassemblement"),
                prompt("safe", kw("vier Pfeile zu einem Punkt", "four arrows to a point", "cuatro flechas hacia un punto",
                                  "quattro frecce verso un punto", "quatre flèches vers un point")),
                kw("Sammelstelle, Sammelplatz, Treffpunkt, Evakuierung, Rettungszeichen", "assembly point, muster point, evacuation, safety sign",
                   "punto de reunión, evacuación, señal", "punto di raccolta, evacuazione, segnale", "point de rassemblement, évacuation, signal"),
                "Sammelstelle (SH-E08): eigenes Piktogramm, vier Pfeile von den Seiten zu einer Scheibe; Grün nach ISO 3864-1.",
                GREEN, pieces)


def fire_extinguisher():
    body = [(0.40, 0.14), (0.62, 0.14), (0.62, 0.60), (0.58, 0.66), (0.44, 0.66), (0.40, 0.60)]
    hose = [(0.58, 0.74), (0.80, 0.74), (0.80, 0.36), (0.76, 0.36), (0.76, 0.70), (0.58, 0.70)]
    lever = [(0.44, 0.79), (0.70, 0.85), (0.70, 0.89), (0.44, 0.83)]
    return sign("fire_extinguisher", "Fire extinguisher",
                kw("Feuerlöscher", "Fire extinguisher", "Extintor", "Estintore", "Extincteur"),
                prompt("fire", kw("ein Löscher mit Schlauch", "an extinguisher with its hose", "un extintor con manguera",
                                  "un estintore con tubo", "un extincteur avec son tuyau")),
                kw("Feuerlöscher, Löscher, Brandschutz, Brandschutzzeichen", "fire extinguisher, extinguisher, fire safety, fire sign",
                   "extintor, protección contra incendios, señal", "estintore, antincendio, segnale", "extincteur, incendie, signal"),
                "Feuerlöscher (SH-E08): eigenes Piktogramm, Behälter mit Schild (Loch), Ventil, Hebel, Schlauch und Düse, je\n"
                "mit Fuge; Rot nach ISO 3864-1.", RED,
                [(P(body, [box(0.44, 0.32, 0.58, 0.46)]), "Behälter mit Schild"), (R(0.46, 0.69, 0.56, 0.75), "Ventil"),
                 (P(lever), "Hebel"), (P(hose), "Schlauch"), (R(0.75, 0.24, 0.81, 0.33), "Düse")])


def fire_alarm():
    return sign("fire_alarm", "Fire alarm call point",
                kw("Brandmelder", "Fire alarm call point", "Pulsador de alarma", "Pulsante di allarme", "Déclencheur manuel"),
                prompt("fire", kw("ein Kasten mit Knopf", "a box with a button", "una caja con botón", "una scatola con pulsante",
                                  "un boîtier avec bouton")),
                kw("Brandmelder, Feuermelder, Handfeuermelder, Alarm, Brandschutzzeichen", "fire alarm, call point, manual alarm, fire sign",
                   "pulsador de alarma, alarma de incendio, señal", "pulsante di allarme, allarme incendio, segnale",
                   "déclencheur manuel, alarme incendie, signal"),
                "Brandmelder (SH-E08): eigenes Piktogramm, Kasten (Rahmen) mit rundem Knopf; Rot nach ISO 3864-1.", RED,
                [(P(box(0.18, 0.18, 0.82, 0.82), [box(0.26, 0.26, 0.74, 0.74)]), "Kasten"), (C(0.5, 0.5, 0.14), "Knopf")])


# ------------------------------------------------------------------------------- the plan's elements

def you_are_here():
    m = Master("you_are_here", "You are here",
               kw("Standort", "You are here", "Usted está aquí", "Voi siete qui", "Vous êtes ici"),
               kw("Standort des Betrachters („Sie sind hier“): schwarze Scheibe mit weißem Ring, der Text daneben.",
                  "The viewer's location (“You are here”): a black disc with a white ring, the text beside it.",
                  "Ubicación del observador («Usted está aquí»): disco negro con anillo blanco, el texto al lado.",
                  "Posizione di chi guarda («Voi siete qui»): disco nero con anello bianco, il testo accanto.",
                  "Position de l'observateur (« Vous êtes ici ») : disque noir à anneau blanc, le texte à côté."),
               kw("Standort, Sie sind hier, Position, Fluchtplan", "you are here, location, position, escape plan",
                  "usted está aquí, ubicación, plano de evacuación", "voi siete qui, posizione, piano di evacuazione",
                  "vous êtes ici, position, plan d'évacuation"),
               comment="Standort (SH-E08, DIN ISO 23601 7.3 c): eigene Marke, schwarze Scheibe mit weißem Ring (Teil), der Text\n"
                       "rechts daneben.",
               text=kw("Sie sind hier", "You are here", "Usted está aquí", "Voi siete qui", "Vous êtes ici"))
    m.cells(Width=L(SIGN, 0.4), Height=L(SIGN, 0.4), FillForegnd=BLACK, FillBkgnd=BLACK, FillPattern="1", LinePattern="0",
            ShdwPattern="0", SelectMode="0", DisplayMode="1",
            TxtPinX=("Width+1.5 mm*User.S", "Width+0.06 in*User.S"), TxtPinY="Height*0.5",
            TxtWidth=("40 mm*User.S", "1.6 in*User.S"), TxtHeight="Height",
            TxtLocPinX="0 mm", TxtLocPinY="TxtHeight*0.5", VerticalAlign="1", LeftMargin="0 pt")
    m.user([("S", "ThePage!DrawingScale/ThePage!PageScale", None, "Zeichnungseinheiten je Papiereinheit")])
    m.chars([{"Size": "8 pt", "Style": "1", "Color": BLACK}])
    m.paras([{"HorzAlign": "0"}])
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")], noline=True, comment="die Scheibe")
    m.connections([("Width*0.5", "Height*0.5")])
    m.part("Ring", part_text(WHITE, [([ellipse("Width*0.5", "Height*0.5", "Width*0.34", "Height*0.34"),
                                        ellipse("Width*0.5", "Height*0.5", "Width*0.2", "Height*0.2")], "der weiße Ring")]))
    return m


def escape_arrow():
    m = Master("escape_arrow", "Escape direction",
               kw("Fluchtrichtung", "Escape direction", "Dirección de evacuación", "Direzione di fuga", "Sens d'évacuation"),
               kw("Pfeil der Fluchtrichtung auf dem Rettungsweg, Grün; drehen in die Richtung des Wegs.",
                  "Arrow of the escape direction on the escape route, green; turn it to the route's direction.",
                  "Flecha de la dirección de evacuación sobre la vía, verde; gírela en la dirección de la vía.",
                  "Freccia della direzione di fuga sulla via di fuga, verde; ruotarla nella direzione della via.",
                  "Flèche du sens d'évacuation sur le chemin, verte ; la tourner dans la direction du chemin."),
               kw("Fluchtrichtung, Pfeil, Rettungsweg, Fluchtweg, Richtung", "escape direction, arrow, escape route, direction",
                  "dirección, flecha, vía de evacuación", "direzione, freccia, via di fuga", "sens, flèche, chemin d'évacuation"),
               comment="Fluchtrichtung (SH-E08): gefüllter Pfeil mit rechtwinkliger Spitze (nach der Art D von ISO 3864-3, die\n"
                       "DIN ISO 23601 7.3 b verlangt), eigene Zeichnung; Papiergröße 12 x 9 mm, Grün.")
    m.cells(Width=L(12, 0.48), Height=L(9, 0.36), FillForegnd=GREEN, FillBkgnd=GREEN, FillPattern="1", LinePattern="0", ShdwPattern="0")
    m.user([("msvShapeCategories", q("EscapePlan"))])
    m.geom(poly([("0", H(0.31)), (W(0.55), H(0.31)), (W(0.55), "0"), ("Width", H(0.5)), (W(0.55), "Height"), (W(0.55), H(0.69)),
                 ("0", H(0.69))]), noline=True)
    m.connections([("0", "Height*0.5", 1, 0), ("Width", "Height*0.5", -1, 0)])
    return m


KIND = kw("Erster Rettungsweg;Zweiter Rettungsweg", "First escape route;Second escape route", "Primera vía de evacuación;Segunda vía de evacuación",
          "Prima via di fuga;Seconda via di fuga", "Premier chemin d'évacuation;Second chemin d'évacuation")


def escape_route():
    m = Master("escape_route", "Escape route",
               kw("Rettungsweg", "Escape route", "Vía de evacuación", "Via di fuga", "Chemin d'évacuation"),
               kw("Fläche eines Rettungswegs in echter Größe, Hellgrün; der zweite Rettungsweg heller (Shape-Daten).",
                  "Area of an escape route in real size, light green; the second escape route lighter (shape data).",
                  "Área de una vía de evacuación a tamaño real, verde claro; la segunda más clara (datos).",
                  "Area di una via di fuga in scala reale, verde chiaro; la seconda più chiara (dati).",
                  "Surface d'un chemin d'évacuation en taille réelle, vert clair ; le second plus clair (données)."),
               kw("Rettungsweg, Fluchtweg, Flur, Fläche, Evakuierung", "escape route, evacuation route, corridor, area",
                  "vía de evacuación, pasillo, área", "via di fuga, corridoio, area", "chemin d'évacuation, couloir, surface"),
               comment="Rettungsweg (SH-E08): Fläche in echter Größe (Masterseite 1:50) unter den Wänden; erster Rettungsweg\n"
                       "Hellgrün, zweiter heller (Prop.Kind, Kontextmenü); feste Farben wie die Zeichen.", scale="1:50")
    m.cells(Width=("1500 mm", "60 in"), Height=("6000 mm", "240 in"),
            FillForegnd=f"IF(User.K=1,RGB({int(ROUTE2[1:3], 16)},{int(ROUTE2[3:5], 16)},{int(ROUTE2[5:7], 16)}),"
                        f"RGB({int(ROUTE1[1:3], 16)},{int(ROUTE1[3:5], 16)},{int(ROUTE1[5:7], 16)}))",
            FillBkgnd="FillForegnd", FillPattern="1", LinePattern="0", ShdwPattern="0")
    m.user([("K", "MAX(0,LOOKUP(Prop.Kind,Prop.Kind.Format))", None, "0 erster, 1 zweiter Rettungsweg"),
            ("msvShapeCategories", q("EscapePlan;EscapeRoute"))])
    m.raw("[Property]\n" + prop5("Kind", 1, kw("Art", "Kind", "Tipo", "Tipo", "Type"),
                                 kw("Erster oder zweiter Rettungsweg", "First or second escape route", "Primera o segunda vía",
                                    "Prima o seconda via", "Premier ou second chemin"),
                                 value={l: KIND[l].split(";")[0] for l in LANGS}, fmt=KIND))
    m.geom(rect("0", "0", "Width", "Height"), noline=True)
    acts = [{"name": "Kind", "menu": kw("Art", "Kind", "Tipo", "Tipo", "Type")}]
    for i in range(2):
        acts.append({"name": f"Kind{i}", "action": f'SETF(GETREF(Prop.Kind),"INDEX({i},Prop.Kind.Format)")', "checked": f"User.K={i}",
                     "flyout": True, "menu": {l: KIND[l].split(";")[i] for l in LANGS}})
    m.actions(acts)
    return m


def header():
    m = Master("header", "Escape plan header",
               kw("Plankopf", "Escape plan header", "Cabecera del plano", "Intestazione del piano", "En-tête du plan"),
               kw("Kopf des Plans: „Flucht- und Rettungsplan“ weiß auf Grün; die Schrift wächst mit der Höhe (DIN ISO 23601: "
                  "Höhe 7 % der kürzeren Planseite, Großbuchstaben 60 % davon).",
                  "Header of the plan: “Escape plan” white on green; the lettering grows with the height (ISO 23601: height 7 % of "
                  "the plan's shorter side, capitals 60 % of it).",
                  "Cabecera del plano: «Plano de evacuación» blanco sobre verde; la letra crece con la altura (ISO 23601).",
                  "Intestazione del piano: «Piano di evacuazione» bianco su verde; il testo cresce con l'altezza (ISO 23601).",
                  "En-tête du plan : « Plan d'évacuation » blanc sur vert ; le texte suit la hauteur (ISO 23601)."),
               kw("Plankopf, Kopfzeile, Titel, Flucht- und Rettungsplan, Fluchtplan", "header, title, escape plan, evacuation plan",
                  "cabecera, título, plano de evacuación", "intestazione, titolo, piano di evacuazione", "en-tête, titre, plan d'évacuation"),
               comment="Plankopf (SH-E08, DIN ISO 23601 5 m und 6 b): Band in Sicherheitsgrün, Text weiß und fett, Schriftgröße\n"
                       "86 % der Höhe (Großbuchstaben etwa 60 %); für A3 quer 400 x 21 mm.",
               text=kw("Flucht- und Rettungsplan", "Escape plan", "Plano de evacuación", "Piano di evacuazione", "Plan d'évacuation"))
    m.cells(Width=L(400, 16), Height=L(21, 0.84), FillForegnd=GREEN, FillBkgnd=GREEN, FillPattern="1", LinePattern="0", ShdwPattern="0",
            VerticalAlign="1", LeftMargin="4 mm", TopMargin="0 pt", BottomMargin="0 pt")
    m.user([("S", "ThePage!DrawingScale/ThePage!PageScale", None, "Zeichnungseinheiten je Papiereinheit (Schrift aus der Höhe auf dem Papier)"),
            ("msvShapeCategories", q("EscapePlan;DoNotContain"))])
    m.chars([{"Size": "Height/User.S*0.86", "Style": "1", "Color": WHITE}])
    m.paras([{"HorzAlign": "0"}])
    m.geom(rect("0", "0", "Width", "Height"), noline=True)
    return m


def notice(file, name_u, names, prompts, keywords, comment, colour, title, body):
    m = Master(file, name_u, names, prompts, keywords, comment=comment, text=body)
    m.cells(Width=L(95, 3.75), Height=L(52, 2), FillForegnd=WHITE, FillBkgnd=WHITE, FillPattern="1", LineColor=colour,
            LineWeight="1 pt", LinePattern="1", ShdwPattern="0", DisplayMode="1",
            TxtPinX="Width*0.5", TxtPinY="(Height-User.B)*0.5", TxtWidth="Width", TxtHeight="Height-User.B",
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", VerticalAlign="0", LeftMargin="2.5 mm", RightMargin="2 mm",
            TopMargin="2 mm", BottomMargin="1 mm")
    m.raw("[User]\n# Höhe des Bands in Papiermaß\nB: Value = 8 mm*User.S\n   Value.us = 0.32 in*User.S\n"
          "S: Value = ThePage!DrawingScale/ThePage!PageScale\n" + 'msvShapeCategories: Value = "EscapePlan"\n')
    m.chars([{"Size": "7.5 pt", "Color": BLACK}])
    m.paras([{"HorzAlign": "0", "SpLine": "-120%"}])
    m.geom(rect("0", "0", "Width", "Height"))
    band = "".join(f"text.{l}: {title[l]}\n" for l in LANGS)
    band += ("\n[Shape]\nPinX = GUARD(Sheet.1!Width*0.5)\nPinY = GUARD(Sheet.1!Height-Sheet.1!User.B*0.5)\n"
             "Width = GUARD(Sheet.1!Width)\nHeight = GUARD(Sheet.1!User.B)\nLocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\n"
             f"FillForegnd = {colour}\nFillBkgnd = {colour}\nFillPattern = 1\nLinePattern = 0\nShdwPattern = 0\nVerticalAlign = 1\n"
             "LeftMargin = 2.5 mm\nRightMargin = 2 mm\nTopMargin = 0 pt\nBottomMargin = 0 pt\n"
             f"\n[Character]\nRow  Size = 10 pt; Style = 1; Color = {WHITE}\n\n[Paragraph]\nRow  HorzAlign = 0\n"
             "\n[Geometry]\n" + "".join(rect("0", "0", "Width", "Height")))
    m.part("Band", band)
    return m


def fire_notice():
    return notice("fire_notice", "Fire safety notice",
                  kw("Verhalten im Brandfall", "Fire safety notice", "En caso de incendio", "In caso di incendio", "En cas d'incendie"),
                  kw("Hinweis „Verhalten im Brandfall“: rotes Band, die Schritte als Text zum Anpassen.",
                     "Notice “In case of fire”: red band, the steps as text to adapt.",
                     "Aviso «En caso de incendio»: banda roja, los pasos como texto editable.",
                     "Avviso «In caso di incendio»: fascia rossa, i passi come testo modificabile.",
                     "Consigne « En cas d'incendie » : bandeau rouge, les étapes en texte modifiable."),
                  kw("Verhalten im Brandfall, Brandschutzordnung, Hinweis, Brand, Notruf", "fire safety notice, in case of fire, fire, emergency call",
                     "incendio, aviso, llamada de emergencia", "incendio, avviso, chiamata di emergenza", "incendie, consigne, appel d'urgence"),
                  "Verhalten im Brandfall (SH-E08, DIN ISO 23601 7.4): Gruppe; weiße Fläche mit rotem Rand und den Schritten\n"
                  "(eigene Worte), Teil Band rot mit dem Titel.", RED,
                  kw("Verhalten im Brandfall", "In case of fire", "En caso de incendio", "In caso di incendio", "En cas d'incendie"),
                  kw("1  Ruhe bewahren\\n2  Brand melden: Notruf 112\\n3  Andere warnen, Türen schließen\\n"
                     "4  Den grünen Rettungswegen folgen, keinen Aufzug benutzen\\n5  Zur Sammelstelle gehen\\n"
                     "6  Löschen nur ohne eigene Gefahr",
                     "1  Stay calm\\n2  Report the fire: emergency number\\n3  Warn others, close doors\\n"
                     "4  Follow the green escape routes, do not use lifts\\n5  Go to the assembly point\\n6  Fight the fire only if it is safe",
                     "1  Mantenga la calma\\n2  Avise del incendio: 112\\n3  Avise a los demás, cierre las puertas\\n"
                     "4  Siga las vías verdes, no use el ascensor\\n5  Vaya al punto de reunión\\n6  Extinga solo sin riesgo",
                     "1  Mantenere la calma\\n2  Segnalare l'incendio: 112\\n3  Avvisare gli altri, chiudere le porte\\n"
                     "4  Seguire le vie di fuga verdi, non usare l'ascensore\\n5  Andare al punto di raccolta\\n6  Spegnere solo senza rischi",
                     "1  Garder son calme\\n2  Signaler l'incendie : 112\\n3  Prévenir les autres, fermer les portes\\n"
                     "4  Suivre les chemins verts, ne pas prendre l'ascenseur\\n5  Rejoindre le point de rassemblement\\n"
                     "6  N'éteindre que sans danger"))


def accident_notice():
    return notice("accident_notice", "Emergency safety notice",
                  kw("Verhalten bei Unfällen", "Emergency safety notice", "En caso de accidente", "In caso di infortunio", "En cas d'accident"),
                  kw("Hinweis „Verhalten bei Unfällen“: grünes Band, die Schritte als Text zum Anpassen.",
                     "Notice “In case of an accident”: green band, the steps as text to adapt.",
                     "Aviso «En caso de accidente»: banda verde, los pasos como texto editable.",
                     "Avviso «In caso di infortunio»: fascia verde, i passi come testo modificabile.",
                     "Consigne « En cas d'accident » : bandeau vert, les étapes en texte modifiable."),
                  kw("Verhalten bei Unfällen, Unfall, Erste Hilfe, Hinweis, Notruf", "emergency notice, accident, first aid, emergency call",
                     "accidente, primeros auxilios, aviso", "infortunio, pronto soccorso, avviso", "accident, premiers secours, consigne"),
                  "Verhalten bei Unfällen (SH-E08, DIN ISO 23601 7.4): Gruppe; weiße Fläche mit grünem Rand und den Schritten\n"
                  "(eigene Worte), Teil Band grün mit dem Titel.", GREEN,
                  kw("Verhalten bei Unfällen", "In case of an accident", "En caso de accidente", "In caso di infortunio", "En cas d'accident"),
                  kw("1  Ruhe bewahren\\n2  Unfall melden: Notruf 112\\n3  Erste Hilfe leisten\\n4  Rettungsdienst einweisen",
                     "1  Stay calm\\n2  Report the accident: emergency number\\n3  Give first aid\\n4  Guide the rescue service",
                     "1  Mantenga la calma\\n2  Avise del accidente: 112\\n3  Preste primeros auxilios\\n4  Oriente a los servicios de rescate",
                     "1  Mantenere la calma\\n2  Segnalare l'infortunio: 112\\n3  Prestare il primo soccorso\\n4  Indirizzare i soccorsi",
                     "1  Garder son calme\\n2  Signaler l'accident : 112\\n3  Porter les premiers secours\\n4  Guider les secours"))


def stairs():
    m = Master("stairs", "Stairs",
               kw("Treppe", "Stairs", "Escalera", "Scala", "Escalier"),
               kw("Treppe im Grundriss in echter Größe: Stufen und Lauflinie mit Pfeil nach oben.",
                  "Stairs in the floor plan in real size: treads and the walking line with its arrow upwards.",
                  "Escalera en planta a tamaño real: peldaños y línea de huella con flecha hacia arriba.",
                  "Scala in pianta in scala reale: gradini e linea di passo con freccia verso l'alto.",
                  "Escalier en plan en taille réelle : marches et ligne de foulée avec flèche vers le haut."),
               kw("Treppe, Stufen, Lauflinie, Treppenhaus, Grundriss", "stairs, staircase, treads, walking line, floor plan",
                  "escalera, peldaños, plano", "scala, gradini, pianta", "escalier, marches, plan"),
               comment="Treppe (SH-E08): in echter Größe (Masterseite 1:50), 12 Stufen; Lauflinie mit Kreis am Antritt und Pfeil am\n"
                       "Austritt (DIN 1356-1); feste Linien wie der Plan.", scale="1:50")
    m.cells(Width=("1200 mm", "48 in"), Height=("3360 mm", "132 in"), FillForegnd=WHITE, FillBkgnd=WHITE, FillPattern="1",
            LineColor=BLACK, LineWeight="0.5 pt", LinePattern="1", ShdwPattern="0")
    m.user([("S", "ThePage!DrawingScale/ThePage!PageScale", None, "Zeichnungseinheiten je Papiereinheit (Pfeil in Papiergröße)"),
            ("msvShapeCategories", q("EscapePlan"))])
    m.geom(rect("0", "0", "Width", "Height"), comment="Umriss")
    rows = []
    for k in range(1, 12):
        rows += [moveto("0", H(k / 12)), lineto("Width", H(k / 12))]
    m.geom(rows, nofill=True, comment="Stufen")
    m.geom([moveto("Width*0.5", "Height*0.04+1 mm*User.S"), lineto("Width*0.5", "Height*0.96")], nofill=True, comment="Lauflinie")
    m.geom([ellipse("Width*0.5", "Height*0.04", "1 mm*User.S", "1 mm*User.S")], comment="Antritt")
    m.geom([moveto("Width*0.5-1.2 mm*User.S", "Height*0.96-2.5 mm*User.S"), lineto("Width*0.5", "Height*0.96"),
            lineto("Width*0.5+1.2 mm*User.S", "Height*0.96-2.5 mm*User.S")], nofill=True, comment="Pfeil am Austritt (offen)")
    return m


def plan_info():
    labels = {
        "de": ["Objekt", "Geschoss", "Planersteller", "Stand", "Plan-Nr."],
        "en": ["Facility", "Floor", "Plan designer", "Date", "Plan no."],
        "es": ["Edificio", "Planta", "Autor del plano", "Fecha", "N.º de plano"],
        "it": ["Edificio", "Piano", "Redattore", "Data", "N. piano"],
        "fr": ["Bâtiment", "Étage", "Auteur du plan", "Date", "N° de plan"],
    }
    rev = kw("Revision", "revision", "revisión", "revisione", "révision")
    text = {l: f"{labels[l][0]}: {{fld 0}}\\n{labels[l][1]}: {{fld 1}}\\n{labels[l][2]}: {{fld 2}}\\n"
               f"{labels[l][3]}: {{fld 3}} · {rev[l]} {{fld 4}}\\n{labels[l][4]}: {{fld 5}}" for l in LANGS}
    m = Master("plan_info", "Plan information",
               kw("Planangaben", "Plan information", "Datos del plano", "Dati del piano", "Données du plan"),
               kw("Angaben zum Plan (DIN ISO 23601 7.6): Objekt und Ersteller aus den Dateieigenschaften, Datum der letzten "
                  "Speicherung, Geschoss, Revision und Plannummer aus den Shape-Daten.",
                  "Data of the plan (ISO 23601 7.6): facility and designer from the file properties, the date of the last save, floor, "
                  "revision and plan number from the shape data.",
                  "Datos del plano (ISO 23601 7.6): edificio y autor de las propiedades, fecha, planta, revisión y número.",
                  "Dati del piano (ISO 23601 7.6): edificio e redattore dalle proprietà, data, piano, revisione e numero.",
                  "Données du plan (ISO 23601 7.6) : bâtiment et auteur des propriétés, date, étage, révision et numéro."),
               kw("Planangaben, Schriftfeld, Revision, Plannummer, Ersteller", "plan information, title block, revision, plan number",
                  "datos del plano, revisión, número", "dati del piano, revisione, numero", "données du plan, révision, numéro"),
               comment="Planangaben (SH-E08): ein Shape mit fünf Zeilen aus Feldern (TITLE(), Prop.Floor, CREATOR(), DOCLASTSAVE(),\n"
                       "Prop.Revision, Prop.PlanNo); die App rechnet die Dateifelder nach Datei › Eigenschaften neu.", text=text)
    m.cells(Width=L(95, 3.75), Height=L(28, 1.1), FillForegnd=WHITE, FillBkgnd=WHITE, FillPattern="1", LineColor=BLACK,
            LineWeight="0.75 pt", LinePattern="1", ShdwPattern="0", VerticalAlign="1", LeftMargin="2.5 mm")
    m.user([("msvShapeCategories", q("EscapePlan"))])
    props = prop5("Floor", 0, kw("Geschoss", "Floor", "Planta", "Piano", "Étage"),
                  kw("Geschoss des Plans", "Floor of the plan", "Planta del plano", "Piano del piano", "Étage du plan"),
                  value=kw("Erdgeschoss", "Ground floor", "Planta baja", "Piano terra", "Rez-de-chaussée"))
    props += prop5("Revision", 0, kw("Revision", "Revision", "Revisión", "Revisione", "Révision"),
                   kw("Stand der Überarbeitung", "Revision of the plan", "Revisión del plano", "Revisione del piano", "Révision du plan"),
                   value='"0"')
    props += prop5("PlanNo", 0, kw("Plannummer", "Plan number", "Número de plano", "Numero del piano", "Numéro de plan"),
                   kw("Nummer des Plans", "Number of the plan", "Número del plano", "Numero del piano", "Numéro du plan"), value='""')
    m.raw("[Property]\n" + props)
    m.fields([{"value": "TITLE()", "format": '"@"', "type": 0}, {"value": "Prop.Floor", "format": '"@"', "type": 0},
              {"value": "CREATOR()", "format": '"@"', "type": 0},
              {"value": "DOCLASTSAVE()", "format": '"ddddd"', "type": 5, "unit": "date"},
              {"value": "Prop.Revision", "format": '"@"', "type": 0}, {"value": "Prop.PlanNo", "format": '"@"', "type": 0}])
    m.chars([{"Size": "7.5 pt", "Color": BLACK}])
    m.paras([{"HorzAlign": "0"}])
    m.geom(rect("0", "0", "Width", "Height"))
    return m


def overview_frame():
    m = Master("overview_plan", "Overview plan",
               kw("Übersichtsplan", "Overview plan", "Plano general", "Planimetria generale", "Plan de situation"),
               kw("Rahmen des Übersichtsplans (DIN ISO 23601 7.2): Gelände vereinfacht, der gezeigte Ausschnitt und die Sammelstelle; "
                  "höchstens 10 % der Planfläche.",
                  "Frame of the overview plan (ISO 23601 7.2): the site simplified, the section shown and the assembly point; at most "
                  "10 % of the plan's area.",
                  "Marco del plano general (ISO 23601 7.2): el terreno simplificado, la sección y el punto de reunión.",
                  "Cornice della planimetria generale (ISO 23601 7.2): il sito semplificato, la sezione e il punto di raccolta.",
                  "Cadre du plan de situation (ISO 23601 7.2) : le site simplifié, la partie montrée et le point de rassemblement."),
               kw("Übersichtsplan, Lageplan, Gelände, Sammelstelle, Rahmen", "overview plan, site plan, assembly point, frame",
                  "plano general, emplazamiento, punto de reunión", "planimetria generale, sito, punto di raccolta",
                  "plan de situation, site, point de rassemblement"),
               comment="Übersichtsplan (SH-E08): Container (JD10) mit Titel oben links; die Inhalte zeichnet der Nutzer hinein.",
               text=kw("Übersichtsplan", "Overview plan", "Plano general", "Planimetria generale", "Plan de situation"))
    m.cells(Width=L(95, 3.75), Height=L(55, 2.2), FillForegnd=WHITE, FillBkgnd=WHITE, FillPattern="1", LineColor=BLACK, LineWeight="0.75 pt",
            LinePattern="1", ShdwPattern="0", ObjType="4", TxtPinX="Width*0.5", TxtPinY="Height-User.JFD_HeadingSize*0.5",
            TxtWidth="Width", TxtHeight="User.JFD_HeadingSize", TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", VerticalAlign="1",
            LeftMargin="2 mm")
    m.raw("[User]\n" + 'msvStructureType:  Value = "Container"\nmsvShapeCategories: Value = "EscapePlan;DoNotContain"\n'
          "msvSDContainerMargin: Value = 3 mm*User.S\n                      Value.us = 0.12 in*User.S\nmsvSDContainerResize: Value = 0\n"
          "S: Value = ThePage!DrawingScale/ThePage!PageScale\n"
          'msvSDContainerExcludedCategories: Value = "DoNotContain"\nJFD_HeadingEdge: Value = "Top"\n'
          "JFD_HeadingSize: Value = 6 mm*User.S\n                 Value.us = 0.24 in*User.S\n")
    m.chars([{"Size": "7.5 pt", "Style": "1", "Color": BLACK}])
    m.paras([{"HorzAlign": "0"}])
    m.geom(rect("0", "0", "Width", "Height"))
    return m


HEAD = {
    "stencil": "Escape and Evacuation Plans",
    "file": "escape_plan",
    "name": kw("Flucht- und Rettungspläne", "Escape and Evacuation Plans", "Planos de evacuación", "Piani di evacuazione",
               "Plans d'évacuation"),
    "category": "maps",
    "quick": 6,
    "comment": "Flucht- und Rettungspläne (SH-E08, JD34): nach der Systematik von DIN ISO 23601 -- Plankopf, Rettungswege,\n"
               "Fluchtrichtung, Standort, Zeichen in Form und Farbe nach ISO 3864-1 mit eigenen Piktogrammen, Hinweise,\n"
               "Übersichtsplan, Planangaben.  Erzeugt von make_escape_plan.py.",
}


def masters():
    return [emergency_exit(), escape_arrow(), you_are_here(), first_aid(), fire_extinguisher(), assembly_point(),
            fire_alarm(), escape_route(), stairs(), header(), fire_notice(), accident_notice(), plan_info(), overview_frame()]


if __name__ == "__main__":
    write_stencil(FOLDER, GEN, HEAD, masters())

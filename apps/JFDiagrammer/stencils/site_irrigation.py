# site_irrigation.py -- (JD47) the masters of "Bewässerung" (stencils/site_irrigation, SH-168) for make_site.py, and
# the sprinklers that "Gartenzubehör" (SH-178) shares.  Not a generator itself.
#
# - Sprinklers in real size: the box is the area they water (a circle of Prop.Radius, the sector
#   Prop.Arc in degrees, symmetric about +y; a square sprinkler Prop.Length x Prop.Width), drawn
#   translucent (a justified exception like JD45's camera field: overlapping sprinklers stay readable);
#   the head in paper size in the middle.  Dragging the box or the yellow point sets the radius.  They sit
#   in the line they are dropped on (User.JFD_InLine, ShapeSplit; diagram_core::autoconn::insert_inline):
#   both connection points are the head.  A sector leaves the head out (an annular sector) and draws the
#   head's circle twice, so the head is a ring in the area whatever the arc.
# - Lines, valves, the controller: JD38's machinery (make_pid.Sym) in paper size.  Lines are dynamic
#   connectors that valves and sprinklers split (ShapeSplittable), the main line 2 pt like JD38's main
#   line; the valve and the backflow preventer share JD38's drawings (check valve to ISO 10628-2 / DIN 1988)
#   under NameU of their own.  The drip line's drip points come from a hidden line pattern master of this
#   stencil (LinePattern = USE("Irrigation drip pattern"), as JD38's signal lines).  The water meter sits in
#   the line, the garden tap ends it, the valve box carries its label (Prop.Number) as a text field.

import make_pid as P
from make_pid import Sym, Data, rect as prect, circle as pcircle, line as pline, body as pbody
import make_services  # noqa: F401  -- share(); importing it sets its own tag
import plans_common as pc
from site_common import Real, T, n, q, moveto, lineto, arcto, ellipse, seg, metres, length_row, rect, poly, WATER

pc.TAG = "JD47"

IRR_KW = T("Bewässerung, Beregnung, Garten, Rasen, Bewässerungsplan", "irrigation, sprinkler system, garden, lawn, irrigation plan",
           "riego, aspersión, jardín, césped", "irrigazione, impianto di irrigazione, giardino, prato", "arrosage, irrigation, jardin, pelouse")


def words(de, en, es, it, fr):
    return {l: w + ", " + IRR_KW[l] for l, w in zip(("de", "en", "es", "it", "fr"), (de, en, es, it, fr))}


SITS = T(" Setzt sich in die Leitung, auf die er fällt.", " Sits in the line it is dropped on.", " Se inserta en la tubería sobre la que cae.",
         " Si inserisce nella tubazione su cui cade.", " S'insère dans la conduite sur laquelle il tombe.")

RADIUS = {"label": T("Wurfweite", "Throw radius", "Alcance", "Gittata", "Portée"),
          "prompt": T("Wurfweite des Regners (Radius)", "The sprinkler's throw (radius)", "Alcance del aspersor (radio)",
                      "Gittata dell'irrigatore (raggio)", "Portée de l'arroseur (rayon)")}
ARC = {"label": T("Sektor", "Arc", "Sector", "Settore", "Secteur"),
       "prompt": T("Beregneter Sektor in Grad (30 bis 360), mittig nach oben", "Watered arc in degrees (30 to 360), centred upwards",
                   "Sector regado en grados (30 a 360), centrado hacia arriba", "Settore irrigato in gradi (da 30 a 360), centrato verso l'alto",
                   "Secteur arrosé en degrés (30 à 360), centré vers le haut")}


def head(m, a, marks):
    """the head in paper size: a ring (hole in the watered area) and the marks inside"""
    m.geom([ellipse("Width*0.5", "Height*0.5", a, a)], comment="Kopf (Loch in der Fläche)")
    m.geom(marks, comment="Kopf: Zeichen")


def round_sprinkler(file, name_u, names, prompts, keywords, comment, radius, arc, marks):
    d = 2 * radius
    m = Real(file, name_u, names, {l: prompts[l] + SITS[l] for l in prompts}, keywords, comment, d, d, color=WATER, cap=0.02, paper=True)
    m.cells(Width=("SETATREF(Prop.Radius,SETATREFEVAL(SETATREFEXPR()*0.5+0 m))*2", "SETATREF(Prop.Radius,SETATREFEVAL(SETATREFEXPR()*0.5+0 ft))*2"),
            Height=("SETATREF(Prop.Radius,SETATREFEVAL(SETATREFEXPR()*0.5+0 m))*2", "SETATREF(Prop.Radius,SETATREFEVAL(SETATREFEXPR()*0.5+0 ft))*2"))
    m.cells(FillForegndTrans="65%", FillBkgndTrans="65%", ShapeSplit="1")
    m.prop_rows += [length_row("Radius", RADIUS["label"], RADIUS["prompt"], radius),
                    {"name": "Arc", "label": ARC["label"], "prompt": ARC["prompt"], "type": 2, "format": q("0"), "value": str(arc)}]
    m.user_rows += [("JFD_InLine", "1", None, "sitzt in der Leitung, auf die er fällt (diagram_core::autoconn)"),
                    ("A2", "MIN(MAX(Prop.Arc,30),360)*PI()/360", None, "halber Sektor (Bogenmaß)"),
                    ("R", "Width*0.5", None, "Wurfweite")]
    m.raw("[Connection]\nRow  X = Width*0.5; Y = Height*0.5; DirX = 0; DirY = 0\nRow  X = Width*0.5; Y = Height*0.5; DirX = 0; DirY = 0\n")
    m.raw("[Controls]\nRadius:  X = Width*0.5+User.R*SIN(User.A2*0.5); Y = Height*0.5+User.R*COS(User.A2*0.5)\n"
          "         XDyn = Width*0.5; YDyn = Height*0.5\n         XCon = 2; YCon = 2; CanGlue = FALSE\n"
          + "".join(f"         Tip.{l} = {q({'de': 'Wurfweite ändern', 'en': 'Change the throw', 'es': 'Cambiar el alcance', 'it': 'Cambia la gittata', 'fr': 'Modifier la portée'}[l])}\n"
                    for l in pc.LANGS))
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")], noshow="Prop.Arc<360", comment="beregnete Fläche: Vollkreis")
    a = "1.5 mm*User.S"
    m.geom([moveto(f"Width*0.5+{a}*SIN(User.A2)", f"Height*0.5+{a}*COS(User.A2)"),
            lineto("Width*0.5+User.R*SIN(User.A2)", "Height*0.5+User.R*COS(User.A2)"),
            arcto("Width*0.5-User.R*SIN(User.A2)", "Height*0.5+User.R*COS(User.A2)", "User.R*(1-COS(User.A2))"),
            lineto(f"Width*0.5-{a}*SIN(User.A2)", f"Height*0.5+{a}*COS(User.A2)"),
            arcto(f"Width*0.5+{a}*SIN(User.A2)", f"Height*0.5+{a}*COS(User.A2)", f"-{a}*(1-COS(User.A2))")],
           noshow="Prop.Arc>=360", comment="beregnete Fläche: Sektor ohne den Kopf, mittig nach oben")
    head(m, a, marks)
    m.geom([ellipse("Width*0.5", "Height*0.5", a, a)], noshow="Prop.Arc>=360",
           comment="Kopf beim Sektor ein zweites Mal: auch außerhalb des Sektors ein Ring")
    return m


def rotary_sprinkler():
    a = "0.7 mm*User.S"
    return round_sprinkler("rotary_sprinkler", "Rotary sprinkler",
                           T("Kreisregner variabel", "Rotary sprinkler", "Aspersor rotativo", "Irrigatore rotante", "Arroseur rotatif"),
                           T("Versenk- oder Kreisregner: Wurfweite und Sektor in den Shape-Daten, die Wurfweite auch am gelben Punkt.",
                             "Pop-up rotary sprinkler: throw and arc in the shape data, the throw also at the yellow point.",
                             "Aspersor rotativo emergente: alcance y sector en los datos de forma, el alcance también en el punto amarillo.",
                             "Irrigatore rotante a scomparsa: gittata e settore nei dati della forma, la gittata anche al punto giallo.",
                             "Arroseur rotatif escamotable : portée et secteur dans les données de forme, la portée aussi au point jaune."),
                           words("Regner, Kreisregner, Versenkregner, Getrieberegner, Wurfweite, Sprinkler", "sprinkler, rotor, pop-up sprinkler, throw, gear drive",
                                 "aspersor, difusor, alcance", "irrigatore, irrigatore dinamico, gittata", "arroseur, turbine, portée"),
                           "Kreisregner variabel (SH-168; SH-178 „Gartensprinkler 1“): Wurfweite 6 m, Sektor 360° (Prop.Arc 30 bis 360, mittig nach\n"
                           "oben); Kopf Ø 3 mm auf dem Papier mit einem Punkt.", 6000, 360,
                           [ellipse("Width*0.5", "Height*0.5", a, a)])


# ------------------------------------------------------------------------------- lines

def line_sym(nameu, file, names, desc, keywords, comment, extra_shape=()):
    return Sym(nameu, file, 0, 0, names, desc, keywords, [], [], kind="pipe", choices=[], data=[], categories="Irrigation;Pipe",
               extra_shape=["# ohne Fließpfeil (die Formatvorlage Connector brächte den Pfeil des Designs)", "BeginArrow = 0", "EndArrow = 0"]
               + list(extra_shape), comment=comment)


LINE_TAIL = T(" Kleben Sie die Enden an Regner und Ventile; Regner und Armaturen setzen sich hinein.",
              " Glue its ends to sprinklers and valves; sprinklers and fittings sit in it.",
              " Pegue sus extremos a aspersores y válvulas; aspersores y piezas se insertan en ella.",
              " Incollane le estremità a irrigatori e valvole; irrigatori e raccordi vi si inseriscono.",
              " Collez ses extrémités aux arroseurs et vannes ; arroseurs et raccords s'y insèrent.")


def lateral_line():
    return line_sym("Lateral line", "lateral_line",
                    T("Seitenleitung", "Lateral line", "Tubería lateral", "Linea secondaria", "Conduite secondaire"),
                    {l: v + LINE_TAIL[l] for l, v in T("Dünne Leitung vom Ventil zu den Regnern.", "Thin line from the valve to the sprinklers.",
                                                       "Tubería fina de la válvula a los aspersores.", "Tubo sottile dalla valvola agli irrigatori.",
                                                       "Conduite fine de la vanne aux arroseurs.").items()},
                    words("Leitung, Seitenleitung, Strang, PE-Rohr, Verteilleitung", "line, lateral, pipe, PE pipe, branch",
                          "tubería, lateral, tubo", "tubo, linea, ramo", "conduite, tuyau, antenne"),
                    "Seitenleitung (SH-168): dynamischer Verbinder in der Linienbreite des Designs wie JD38s Nebenleitung, ohne\n"
                    "Fließpfeil; Regner und Ventile teilen sie.")


def main_line():
    return line_sym("Irrigation main line", "main_line",
                    T("Hauptleitung", "Main line", "Tubería principal", "Linea principale", "Conduite principale"),
                    {l: v + LINE_TAIL[l] for l, v in T("Dicke Leitung vom Anschluss zu den Ventilen.", "Thick line from the supply to the valves.",
                                                       "Tubería gruesa de la acometida a las válvulas.", "Tubo spesso dall'allacciamento alle valvole.",
                                                       "Conduite épaisse du raccordement aux vannes.").items()},
                    words("Leitung, Hauptleitung, Zuleitung, Ringleitung, PE-Rohr", "line, main line, supply line, ring main, PE pipe",
                          "tubería principal, acometida", "linea principale, adduzione", "conduite principale, alimentation"),
                    "Hauptleitung (SH-168): dynamischer Verbinder, 2 pt wie JD38s Hauptleitung (begründete Ausnahme: die Breite\n"
                    "unterscheidet Haupt- und Seitenleitung); NameU „Irrigation main line“ neben JD38s „Major pipeline“.",
                    extra_shape=["# Hauptleitung doppelt so breit wie die Seitenleitung, begründete Ausnahme", "LineWeight = 2 pt"])


# ------------------------------------------------------------------------------- valves and devices

def irrigation_valve():
    from make_services import share
    s = share("sym_valves", "Valve", "Irrigation valve", file="irrigation_valve", categories="Irrigation;Valve",
              names=T("Ventil", "Valve", "Válvula", "Valvola", "Vanne"))
    s.desc = T("Magnetventil eines Bewässerungskreises; setzt sich in die Leitung, auf die es fällt.",
               "Solenoid valve of an irrigation zone; sits in the line it is dropped on.",
               "Electroválvula de un sector de riego; se inserta en la tubería sobre la que cae.",
               "Elettrovalvola di un settore di irrigazione; si inserisce nella tubazione su cui cade.",
               "Électrovanne d'un secteur d'arrosage ; s'insère dans la conduite sur laquelle elle tombe.")
    s.keywords = words("Ventil, Magnetventil, Absperrventil, Bewässerungskreis", "valve, solenoid valve, zone valve, shut-off",
                       "válvula, electroválvula", "valvola, elettrovalvola", "vanne, électrovanne")
    s.comment = "Ventil (SH-168): Armatur nach ISO 10628-2 in Papiergröße.\n" + s.comment
    pc.TAG = "JD47"
    return s


def irrigation_controller():
    s = Sym("Irrigation controller", "irrigation_controller", 15, 10,
            T("Steuergerät", "Controller", "Programador", "Centralina", "Programmateur"),
            T("Bewässerungssteuerung (Steuergerät mit Uhr) als Symbol; die Steuerleitungen gehen zu den Ventilen.",
              "Irrigation controller (a timer) as a symbol; the control wires run to the valves.",
              "Programador de riego como símbolo; los cables de control van a las válvulas.",
              "Centralina di irrigazione come simbolo; i cavi di comando vanno alle valvole.",
              "Programmateur d'arrosage en symbole ; les câbles de commande vont aux vannes."),
            words("Steuergerät, Steuerung, Bewässerungscomputer, Zeitschaltuhr, Controller", "controller, timer, irrigation computer, control unit",
                  "programador, controlador, temporizador", "centralina, programmatore, timer", "programmateur, contrôleur, minuterie"),
            [(0, 5, "L"), (15, 5, "R")],
            [prect(0, 0, 15, 10), pcircle(5, 5, 3, kind="line"), pline((5, 5), (5, 7.2)), pline((5, 5), (6.6, 5)),
             prect(10, 3, 13, 7, kind="ink")],
            text="bottom", categories="Irrigation;Controller", objtype=0,
            comment="Steuergerät (SH-168 „Controller“): Kasten 15 x 10 mm auf dem Papier, links die Uhr (Kreis mit Zeigern), rechts die\n"
                    "Anzeige als Fläche; Anschlüsse links und rechts für die Steuerleitungen.")
    return s


def square_sprinkler():
    w, h = 10000, 8000
    m = Real("square_sprinkler", "Square sprinkler",
             T("Viereckregner", "Square sprinkler", "Aspersor oscilante", "Irrigatore oscillante", "Arroseur oscillant"),
             {l: v + SITS[l] for l, v in T("Viereckregner (Schwenkregner): die rechteckige Wurffläche in echter Größe; Länge und Breite in den Shape-Daten.",
                                           "Square (oscillating) sprinkler: the rectangular watered area in real size; length and width in the shape data.",
                                           "Aspersor oscilante: la superficie rectangular regada a tamaño real; longitud y anchura en los datos de forma.",
                                           "Irrigatore oscillante: la superficie rettangolare irrigata in grandezza reale; lunghezza e larghezza nei dati della forma.",
                                           "Arroseur oscillant : la surface rectangulaire arrosée en grandeur réelle ; longueur et largeur dans les données de forme.").items()},
             words("Viereckregner, Schwenkregner, Regner, Rasensprenger, Sprinkler", "square sprinkler, oscillating sprinkler, sprinkler, lawn sprinkler",
                   "aspersor oscilante, aspersor, regador", "irrigatore oscillante, irrigatore", "arroseur oscillant, arroseur"),
             "Viereckregner (SH-168; SH-178 „Gartensprinkler 2“): die beregnete Fläche 10,00 x 8,00 m als Rechteck (Prop.Length x Prop.Width,\n"
             "durchscheinend wie der Kreisregner), der Kopf in der Mitte als Quadrat 3 x 3 mm auf dem Papier (Loch) mit dem Regnerrohr.\n"
             "Beide Verbindungspunkte im Kopf: setzt sich in die Leitung wie der Kreisregner.",
             w, h, size=("Length", "AreaWidth"), color=WATER, cap=0.02, paper=True)
    m.cells(FillForegndTrans="65%", FillBkgndTrans="65%", ShapeSplit="1")
    m.user_rows.append(("JFD_InLine", "1", None, "sitzt in der Leitung, auf die er fällt (diagram_core::autoconn)"))
    m.raw("[Connection]\nRow  X = Width*0.5; Y = Height*0.5; DirX = 0; DirY = 0\nRow  X = Width*0.5; Y = Height*0.5; DirX = 0; DirY = 0\n")
    m.geom(rect("0", "0", "Width", "Height"), comment="beregnete Fläche")
    a, b, c = "1.5 mm*User.S", "1.1 mm*User.S", "0.35 mm*User.S"
    m.geom(rect(f"Width*0.5-{a}", f"Height*0.5-{a}", f"Width*0.5+{a}", f"Height*0.5+{a}"), comment="Kopf (Loch in der Fläche)")
    m.geom(rect(f"Width*0.5-{b}", f"Height*0.5-{c}", f"Width*0.5+{b}", f"Height*0.5+{c}"), comment="Kopf: Regnerrohr")
    return m


def spray_head():
    a = "0.8 mm*User.S"
    return round_sprinkler("spray_head", "Pop-up spray head",
                           T("Versenkregner", "Pop-up spray head", "Difusor emergente", "Irrigatore statico a scomparsa", "Tuyère escamotable"),
                           T("Versenkregner mit Sprühdüse (Wurfweite 2 bis 4 m): Wurfweite und Sektor in den Shape-Daten, die Wurfweite auch am gelben Punkt.",
                             "Pop-up spray head (throw 2 to 4 m): throw and arc in the shape data, the throw also at the yellow point.",
                             "Difusor emergente (alcance de 2 a 4 m): alcance y sector en los datos de forma, el alcance también en el punto amarillo.",
                             "Irrigatore statico a scomparsa (gittata da 2 a 4 m): gittata e settore nei dati della forma, la gittata anche al punto giallo.",
                             "Tuyère escamotable (portée de 2 à 4 m) : portée et secteur dans les données de forme, la portée aussi au point jaune."),
                           words("Versenkregner, Sprühdüse, Sprühregner, Düse, Regner", "pop-up spray head, spray nozzle, spray sprinkler, sprinkler",
                                 "difusor, difusor emergente, tobera", "irrigatore statico, ugello, irrigatore a scomparsa", "tuyère, buse, arroseur escamotable"),
                           "Versenkregner (SH-168, ergänzt; SH-178 „Gartensprinkler 3“): Sprühdüse, Wurfweite 3 m (2 bis 4 m), Sektor 180°\n"
                           "(Prop.Arc 30 bis 360, mittig nach oben); Kopf Ø 3 mm auf dem Papier mit einer Raute.", 3000, 180,
                           poly([("Width*0.5", f"Height*0.5-{a}"), (f"Width*0.5+{a}", "Height*0.5"), ("Width*0.5", f"Height*0.5+{a}"),
                                 (f"Width*0.5-{a}", "Height*0.5")]))


def drip_line():
    pat = Sym("Irrigation drip pattern", "pattern_drip", 5, 4,
              T("Muster Tropfschlauch", "Drip line pattern", "Patrón tubería de goteo", "Motivo ala gocciolante", "Motif goutte-à-goutte"),
              T("Linienmuster", "Line pattern", "Patrón de línea", "Motivo di linea", "Motif de ligne"), None, [],
              [pline((0, 2), (5, 2)), pcircle(2.5, 2, 0.7)], kind="pattern",
              comment="Linienmuster Tropfschlauch: je 5 mm auf dem Papier ein Tropfpunkt Ø 1,4 mm auf der Linie.")
    line = line_sym("Drip line", "drip_line", T("Tropfschlauch", "Drip line", "Tubería de goteo", "Ala gocciolante", "Tuyau goutte-à-goutte"),
                    {l: v + LINE_TAIL[l] for l, v in T("Perl- oder Tropfschlauch: die Leitung mit Tropfpunkten in gleichem Abstand.",
                                                       "Drip line (soaker hose): the line with drip points at even spacing.",
                                                       "Tubería de goteo: la tubería con puntos de goteo a distancias iguales.",
                                                       "Ala gocciolante: la tubazione con punti di gocciolamento a distanza regolare.",
                                                       "Tuyau goutte-à-goutte : la conduite avec des goutteurs à intervalles réguliers.").items()},
                    words("Tropfschlauch, Perlschlauch, Tropfrohr, Tropfbewässerung, Mikrobewässerung", "drip line, soaker hose, drip tube, drip irrigation, micro irrigation",
                          "tubería de goteo, riego por goteo, gotero", "ala gocciolante, irrigazione a goccia, gocciolatore",
                          "goutte-à-goutte, tuyau poreux, micro-irrigation"),
                    "Tropfschlauch (SH-168): dynamischer Verbinder wie die Seitenleitung; die Tropfpunkte kommen aus dem verborgenen Linienmuster\n"
                    "„Irrigation drip pattern“ (LinePattern = USE(...), wie JD38s Wirkungslinien), alle 5 mm auf dem Papier ein Punkt Ø 1,4 mm.",
                    extra_shape=["# die Tropfpunkte aus dem Linienmuster dieser Schablone", 'LinePattern = USE("Irrigation drip pattern")'])
    return [line, pat]


def valve_box():
    num = Data("Number", T("Kennzeichnung", "Label", "Identificación", "Contrassegno", "Repère"),
               T("Nummer des Ventils (Kreises) im Kasten, wie der Kasten sie zeigt", "Number of the valve (zone) in the box, as the box shows it",
                 "Número de la válvula (sector) en la arqueta, como la muestra", "Numero della valvola (settore) nel pozzetto, come lo mostra",
                 "Numéro de la vanne (secteur) dans le regard, tel qu'il l'affiche"),
               '"V1"')
    return Sym("Valve box", "valve_box", 15, 10,
               T("Ventilkasten", "Valve box", "Arqueta de válvulas", "Pozzetto valvole", "Regard de vannes"),
               T("Ventilkasten im Boden mit der Nummer seines Ventils (Shape-Daten) als Kennzeichnung; die Leitungen kleben links und rechts.",
                 "Valve box in the ground with the number of its valve (shape data) as its label; the lines glue left and right.",
                 "Arqueta de válvulas en el suelo con el número de su válvula (datos de forma); las tuberías se pegan a izquierda y derecha.",
                 "Pozzetto valvole interrato con il numero della sua valvola (dati della forma); le tubazioni si incollano a sinistra e a destra.",
                 "Regard de vannes enterré avec le numéro de sa vanne (données de forme) ; les conduites se collent à gauche et à droite."),
               words("Ventilkasten, Ventilbox, Ventilschacht, Magnetventil, Verteiler", "valve box, valve chamber, valve pit, solenoid valve, manifold",
                     "arqueta, caja de válvulas, electroválvula", "pozzetto, scatola valvole, elettrovalvola", "regard, boîte à vannes, électrovanne"),
               [(0, 5, "L"), (15, 5, "R")],
               [prect(0, 0, 15, 10), prect(1, 1, 14, 9, kind="line")],
               text="inside", data=[num], fields=("{fld 0}", ['Value = Prop.Number; Type = 0; Format = "@"']), font=7,
               categories="Irrigation;Valve box", objtype=1,
               comment="Ventilkasten (SH-168): Kasten 15 x 10 mm auf dem Papier mit dem Deckel als Linie 1 mm innen; der Text ist das Feld\n"
                       "Prop.Number (Kennzeichnung, „V1“), Anschlüsse links und rechts für die Leitungen.  Deutung: ein Kasten je Ventil.")


def backflow_preventer():
    from make_services import share
    s = share("sym_valves", "Check valve", "Backflow preventer", file="backflow_preventer", categories="Irrigation;Valve",
              names=T("Rückflussverhinderer", "Backflow preventer", "Dispositivo antirretorno", "Dispositivo antiriflusso", "Dispositif anti-retour"))
    s.desc = T("Rückflussverhinderer zwischen Trinkwasser und Bewässerung (Fließrichtung links nach rechts); setzt sich in die Leitung, auf die er fällt.",
               "Backflow preventer between drinking water and irrigation (flow from left to right); sits in the line it is dropped on.",
               "Dispositivo antirretorno entre el agua potable y el riego (flujo de izquierda a derecha); se inserta en la tubería sobre la que cae.",
               "Dispositivo antiriflusso tra acqua potabile e irrigazione (flusso da sinistra a destra); si inserisce nella tubazione su cui cade.",
               "Dispositif anti-retour entre l'eau potable et l'arrosage (écoulement de gauche à droite) ; s'insère dans la conduite sur laquelle il tombe.")
    s.keywords = words("Rückflussverhinderer, Rückschlagventil, Systemtrenner, Trinkwasserschutz, DIN EN 1717",
                       "backflow preventer, check valve, non-return valve, backflow prevention, EN 1717",
                       "antirretorno, válvula de retención, EN 1717", "antiriflusso, valvola di ritegno, EN 1717",
                       "anti-retour, clapet anti-retour, disconnecteur, EN 1717")
    s.comment = ("Rückflussverhinderer (SH-168): die Rückschlagarmatur nach ISO 10628-2 in Papiergröße (Schutz des Trinkwassers nach\n"
                 "DIN EN 1717); Deutung: ein Rückflussverhinderer allgemein, keine Bauart (BA, CA, EA …).\n" + s.comment)
    pc.TAG = "JD47"
    return s


def water_tap():
    return Sym("Garden tap", "water_tap", 10, 10,
               T("Zapfstelle", "Garden tap", "Grifo de jardín", "Rubinetto da giardino", "Robinet de jardin"),
               T("Zapfstelle (Wasserhahn) im Garten am Ende einer Leitung: Ventil mit Griff und Auslauf; die Leitung klebt links.",
                 "Garden tap (outdoor faucet) at the end of a line: a valve with its handle and spout; the line glues on the left.",
                 "Grifo de jardín al final de una tubería: válvula con maneta y caño; la tubería se pega a la izquierda.",
                 "Rubinetto da giardino alla fine di una tubazione: valvola con maniglia e bocca; la tubazione si incolla a sinistra.",
                 "Robinet de jardin au bout d'une conduite : vanne avec poignée et bec ; la conduite se colle à gauche."),
               words("Zapfstelle, Wasserhahn, Gartenwasserhahn, Auslaufventil, Außenzapfstelle, Schlauchanschluss",
                     "garden tap, outdoor faucet, hose bib, sillcock, spigot, hose connection",
                     "grifo, grifo de jardín, toma de agua", "rubinetto, rubinetto da giardino, presa d'acqua", "robinet, robinet extérieur, puisage"),
               [(0, 5, "L")],
               [pline((0, 5), (2, 5)), pbody((2, 3.5), (5, 5), (2, 6.5)), pbody((8, 3.5), (5, 5), (8, 6.5)),
                pline((8, 5), (9.5, 5), (9.5, 2)), pline((5, 5), (5, 8.5)), pline((3.5, 8.5), (6.5, 8.5))],
               text="bottom", categories="Irrigation;Tap", objtype=1,
               comment="Zapfstelle (SH-168; NameU „Garden tap“, „Tap“ ist vergeben): Deutung des Auslaufventils:\n"
                       "die Armatur in Durchgangsform (ISO 10628-2) mit Griff oben und dem Auslauf rechts nach unten; ein Endstück, die\n"
                       "Leitung klebt links (10 x 10 mm auf dem Papier).")


def water_meter():
    return Sym("Water meter", "water_meter", 10, 10,
               T("Wasserzähler", "Water meter", "Contador de agua", "Contatore dell'acqua", "Compteur d'eau"),
               T("Wasserzähler in der Leitung (am Anschluss der Bewässerung); setzt sich in die Leitung, auf die er fällt.",
                 "Water meter in the line (at the supply of the irrigation); sits in the line it is dropped on.",
                 "Contador de agua en la tubería (en la acometida del riego); se inserta en la tubería sobre la que cae.",
                 "Contatore dell'acqua nella tubazione (all'allacciamento dell'irrigazione); si inserisce nella tubazione su cui cade.",
                 "Compteur d'eau sur la conduite (au raccordement de l'arrosage) ; s'insère dans la conduite sur laquelle il tombe."),
               words("Wasserzähler, Wasseruhr, Gartenwasserzähler, Zähler, Verbrauch", "water meter, meter, garden water meter, consumption",
                     "contador de agua, contador", "contatore dell'acqua, contatore", "compteur d'eau, compteur"),
               [(0, 5, "L"), (10, 5, "R")],
               [pline((0, 5), (2, 5)), pline((8, 5), (10, 5)), prect(2, 2, 8, 8), pcircle(5, 5, 2.2, kind="line"), pline((5, 5), (6.4, 6.4))],
               text="top", kind="inline", categories="Irrigation;Meter", objtype=1,
               comment="Wasserzähler (SH-168; Deutung, kein Normzeichen übernommen): Kasten 6 x 6 mm in der Leitung mit dem Zifferblatt\n"
                       "(Kreis Ø 4,4 mm und Zeiger); die Leitung bis an den Rand des 10 x 10 mm großen Kastens, setzt sich in die Leitung.")

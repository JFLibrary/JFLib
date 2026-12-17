# sym_weld2.py -- (JD41) the further masters of "Schweißsymbole" (stencils/mech_welding, SH-084) for
# make_mech.py, after the probe sheet's sym_weld.py: every elementary symbol of ISO 2553 table 1 as a
# small master of its own (as Fillet weld), the arrow and reference line without a symbol (the basic
# welding symbol), the broken arrow line, an additional arrow line, the supplementary symbols (weld
# surface straight and angled, backing strip, root reinforcement), the joints of ISO 2553:1992 that
# the current edition dropped (inclined, surface, fold) and a text block.  Paper size (annot.py).
#
# Left out (no ISO 2553 counterpart): Visio's "Einfügen" (AWS consumable insert; ISO 2553 gives a
# consumable insert no symbol, it belongs in the tail or the WPS).

from make_pid import T, line, circle, arc, ink, path
from annot import Annot, u, text_part, toggle_action, list_actions, list_prop, bool_prop, text_prop, text_block, low, kw_join, LANGS
from fluid import dashed
from sym_weld import (KINDS, CENTRED, YR, YI, weld_items, contour_items, backing_items, xform, elementary, CONTOURS, BACKINGS,
                      L_CONTOUR, L_BACKING)

SYMBOLS = []


def add(a):
    SYMBOLS.append(a)
    return a


NAMES = {key: name for key, name in KINDS}
ISO = T("Nahtsymbol, Grundsymbol, ISO 2553", "weld symbol, elementary symbol, ISO 2553", "símbolo de soldadura, símbolo elemental, ISO 2553",
        "simbolo di saldatura, simbolo elementare, ISO 2553", "symbole de soudure, symbole élémentaire, ISO 2553")
BUTT = T("Stumpfnaht", "butt weld", "soldadura a tope", "saldatura di testa", "soudure bout à bout")

# key, file, extra keywords, comment (the first words name the symbol; "Visio: ..." follows from `visio`), Visio name
ELEMENTARY = [
    ("square", "square_weld", kw_join(BUTT, T("I-Stoß", "square groove", "bordes rectos", "lembi retti", "bords droits")),
     "I-Naht (ISO 2553:2019 Tabelle 1 Nr. 1): zwei Senkrechte 4 mm hoch, 2,4 mm Abstand.", "Flache Fuge"),
    ("bevel", "bevel_weld", kw_join(BUTT, T("Halb-V-Naht", "bevel groove", "bisel", "smusso", "chanfrein")),
     "HV-Naht (Nr. 4): Senkrechte links, Schräge rechts; die Pfeillinie zeigt auf das angeschrägte Blech (abknickende\n"
     "Pfeillinie, Master Pfeil, abgeknickt).", "HV-Fuge"),
    ("y", "y_weld", kw_join(BUTT, T("Steg, Y-Stoß", "root face, broad root face", "talón", "spalla", "talon")),
     "Y-Naht (Nr. 3, V-Naht mit Steg): V bis 1,8 mm über der Linie, darunter der Steg.", None),
    ("hy", "hy_weld", kw_join(BUTT, T("Steg, Halb-Y", "root face, bevel", "talón, bisel", "spalla, smusso", "talon, chanfrein")),
     "HY-Naht (Nr. 5, HV-Naht mit Steg): Senkrechte, Schräge ab 1,8 mm Höhe.", None),
    ("u", "u_weld", kw_join(BUTT, T("Tulpennaht, U-Fuge", "U groove", "ranura en U", "cianfrino a U", "chanfrein en U")),
     "U-Naht (Nr. 6): Halbkreis r 2,2 mm auf einem Steg.", "U-Fuge"),
    ("hu", "hu_weld", kw_join(BUTT, T("J-Naht, Halb-U, J-Fuge", "J groove, single-J", "ranura en J", "cianfrino a J", "chanfrein en J")),
     "HU-Naht (Nr. 7; bis ISO 2553:2013 J-Naht): Senkrechte, Viertelkreis r 2,2 mm nach rechts oben.", "J-Fuge"),
    ("steep_v", "steep_v_weld", kw_join(BUTT, T("Steilflanke", "steep flank", "flancos rectos", "fianchi ripidi", "flancs raides")),
     "Steilflankennaht (Nr. 17): zwei steile Flanken auf einem Grund 1,4 mm.", None),
    ("steep_hv", "steep_hv_weld", kw_join(BUTT, T("Steilflanke, Halb-Steilflanke", "steep flank, bevel", "flancos rectos, bisel",
                                                  "fianchi ripidi, smusso", "flancs raides, chanfrein")),
     "Halb-Steilflankennaht (Nr. 18): Senkrechte und steile Flanke auf einem Grund 1,2 mm.", None),
    ("flare_v", "flare_v_weld", kw_join(T("Bördel-V-Naht, aufgeweitete Naht, Rohr", "flare V, flare groove, tube", "soldadura abocinada, tubo",
                                          "saldatura svasata, tubo", "soudure évasée, tube")),
     "Aufgeweitete Y-Naht (Nr. 8, flare-V; der deutsche Name nach DIN EN ISO 2553:2019, Abschnitt 5.4.4): zwei Viertelkreise\n"
     "r 2,6 mm Rücken an Rücken, wie die Fuge zwischen zwei Rundungen.", "V-Fuge, Bördel"),
    ("flare_hv", "flare_hv_weld", kw_join(T("Bördel-HV-Naht, aufgeweitete Naht, Rohr", "flare bevel, flare groove, tube",
                                            "soldadura abocinada, tubo", "saldatura svasata, tubo", "soudure évasée, tube")),
     "Aufgeweitete HY-Naht (Nr. 9, flare-bevel): Senkrechte und ein Viertelkreis r 2,6 mm, die Fuge zwischen Blech und\n"
     "Rundung.", "HV-Fuge, Bördel"),
    ("edge", "edge_weld", kw_join(T("Stirnflachnaht, Kantennaht", "edge joint, flange", "canto, borde", "bordo, lembo", "chant, bord")),
     "Stirnnaht (Nr. 19): drei Senkrechte 4 mm unter einem Querstrich (ISO 2553:2013; 1992 noch drei Striche ohne Querstrich).",
     None),
    ("plug", "plug_weld", kw_join(T("Schlitznaht, Langlochnaht, Schlitz/Loch", "slot weld, plug, hole", "soldadura de ranura, agujero",
                                    "saldatura ad asola, foro", "soudure en entaille, trou")),
     "Lochnaht (Nr. 11, in Rund- oder Langlöchern): offenes Rechteck 4,8 x 2,6 mm auf der Linie.", "Schlitz/Loch"),
    ("spot", "spot_weld", kw_join(T("Widerstandspunktschweißung, Punktschweißung", "resistance spot weld, spot", "soldadura por resistencia, puntos",
                                    "saldatura a resistenza, punti", "soudage par résistance, points")),
     "Punktnaht, Widerstand (Nr. 12, System A auch Buckelschweißen): Kreis r 2,2 mm mittig auf der Bezugslinie (ohne Seite);\n"
     "der Master hat die Linie auf halber Höhe.", "Punkt"),
    ("spot_fusion", "fusion_spot_weld", kw_join(T("Punktschweißung, Schmelzschweißung", "fusion spot, spot", "soldadura por fusión, puntos",
                                                  "saldatura per fusione, punti", "soudage par fusion, points")),
     "Schmelzpunktnaht (Nr. 13): Kreis r 2,2 mm auf der Linie (Pfeil- oder Gegenseite).", None),
    ("seam", "seam_weld", kw_join(T("Liniennaht, Widerstand, Widerstandsrollennaht", "seam weld, resistance seam", "soldadura por costura, resistencia",
                                    "saldatura continua, resistenza", "soudage à la molette, résistance")),
     "Rollennaht, Widerstand (Nr. 14): Kreis r 2,2 mm mit zwei Waagrechten 6 mm, mittig auf der Bezugslinie (ohne Seite);\n"
     "der Master hat die Linie auf halber Höhe.", "Widerstand…"),
    ("seam_fusion", "fusion_seam_weld", kw_join(T("Liniennaht, Schmelzschweißung", "seam weld, fusion seam", "soldadura continua, fusión",
                                                  "saldatura continua, fusione", "soudure continue, fusion")),
     "Schmelzliniennaht (Nr. 15): Kreis r 2,2 mm mit zwei Waagrechten auf der Linie (Pfeil- oder Gegenseite).", None),
    ("stud", "stud_weld", kw_join(T("Bolzen, Bolzenschweißverbindung", "stud, stud welding", "espárrago, pernos", "prigioniero, perni",
                                    "goujon, soudage de goujons")),
     "Bolzenschweißung (Nr. 16): Kreis r 2,2 mm mit Kreuz auf der Linie, nach ISO 2553 nur auf der Pfeilseite.", "Bolzen"),
    ("overlay", "overlay_weld", kw_join(T("Auftragsschweißung, Auftragung, Panzerung", "surfacing, overlay, cladding", "recargue, revestimiento",
                                          "riporto, rivestimento", "rechargement, revêtement")),
     "Auftragschweißung (Nr. 21): zwei Halbkreise r 1,6 mm nebeneinander auf der Linie.", "Auftragssch…"),
    ("stake", "stake_weld", kw_join(T("Durchschweißung durch den Gurt, T-Stoß", "stake, T joint, through weld", "unión en T, soldadura pasante",
                                      "giunto a T, saldatura passante", "joint en T, soudure traversante")),
     "Stichnaht (Nr. 22, stake weld: durch den Gurt eines T-Stoßes, meist Laser- oder Elektronenstrahl): schmales Dreieck\n"
     "2 x 4,4 mm mit der Spitze auf der Linie.  Die Namen in es/it/fr sind eigene Übersetzungen.", None),
    ("backing", "backing_run", kw_join(T("Gegenlage, Wurzellage, Gegennaht, Rückwärtsschweißung", "back run, backing weld, back weld",
                                         "pasada de raíz, respaldo", "ripresa, rovescio", "reprise, envers")),
     "Gegenlage (ISO 2553:1992 Tabelle 1 Nr. 9, seit 2013 Zusatzsymbol): Kreisabschnitt 4,8 x 1,8 mm mit Sehne auf der Linie,\n"
     "meist auf der Gegenseite zum Grundsymbol.  Visio „Rückwärtss…“ (Fehlübersetzung von back weld).", "Rückwärtss…"),
]


def desc_of(key):
    n = NAMES[key]
    if key in CENTRED:
        tail = T("setzen Sie es mittig auf eine Bezugslinie", "centre it on a reference line", "céntrelo sobre una línea de referencia",
                 "centralo su una linea di riferimento", "centrez-le sur une ligne de référence")
    else:
        tail = T("setzen Sie es mit der Unterkante auf eine Bezugslinie", "put its lower edge on a reference line",
                 "ponga su borde inferior sobre una línea de referencia", "posa il bordo inferiore su una linea di riferimento",
                 "posez son bord inférieur sur une ligne de référence")
    return T(f"Grundsymbol {n['de']} nach ISO 2553; {tail['de']}.", f"Elementary symbol {low(n['en'])} to ISO 2553; {tail['en']}.",
             f"Símbolo elemental {low(n['es'])} según ISO 2553; {tail['es']}.", f"Simbolo elementare {low(n['it'])} secondo ISO 2553; {tail['it']}.",
             f"Symbole élémentaire {low(n['fr'])} selon l'ISO 2553 ; {tail['fr']}.")


for key, file, extra, comment, visio in ELEMENTARY:
    n = NAMES[key]
    vis = T(visio.replace(", ", " "), "", "", "", "") if visio and "…" not in visio else None
    keywords = kw_join(T(n["de"], low(n["en"]), low(n["es"]), low(n["it"]), low(n["fr"])), extra, vis, ISO)
    add(elementary(n["en"], file, key, n, desc_of(key), keywords, comment + (f"  Visio: {visio}." if visio else "")))

# ---------------------------------------------------------------- flanged weld (butt or corner)
JOINTS = [T("Bördelstumpfstoß", "Flanged butt joint", "Unión a tope con bordes levantados", "Giunto testa a testa a lembi rialzati",
            "Joint bout à bout à bords relevés"),
          T("Bördeleckstoß", "Flanged corner joint", "Unión en esquina con borde levantado", "Giunto d'angolo a lembo rialzato",
            "Joint d'angle à bord relevé")]
L_JOINT = T("Stoß", "Joint", "Unión", "Giunto", "Joint")
fw = Annot(
    "Flanged butt weld", "flanged_weld", NAMES["flanged"],
    T("Grundsymbol Bördelnaht nach ISO 2553 am Bördelstumpf- oder Bördeleckstoß; setzen Sie es mit der Unterkante auf eine Bezugslinie.",
      "Elementary symbol flanged weld to ISO 2553 at a flanged butt or corner joint; put its lower edge on a reference line.",
      "Símbolo elemental de soldadura con bordes levantados según ISO 2553, a tope o en esquina; ponga su borde inferior sobre una línea de referencia.",
      "Simbolo elementare saldatura a lembi rialzati secondo ISO 2553, testa a testa o d'angolo; posa il bordo inferiore su una linea di riferimento.",
      "Symbole élémentaire soudure sur bords relevés selon l'ISO 2553, bout à bout ou d'angle ; posez son bord inférieur sur une ligne de référence."),
    kw_join(T("Bördelnaht, Bördelstoß, Flanschkante, Flanschecke", "flanged butt weld, edge flange, corner flange, flange",
              "bordes levantados, brida, borde", "lembi rialzati, flangia, bordo", "bords relevés, bord tombé, bride"), ISO),
    8, 6,
    "Bördelnaht (ISO 2553:2019 Tabelle 1 Nr. 20, Abschnitt 4.5.6): Bördelstumpfstoß zwei Viertelkreise r 2,4 mm, die in\n"
    "Senkrechte übergehen (beide Bleche gebördelt); Bördeleckstoß (Liste) eine Senkrechte und ein Viertelkreis (ein Blech\n"
    "gebördelt) -- diese Form ist eine Deutung von Tabelle 4 der Norm.  Visio: Flanschkante, Flanschecke.",
)
fw.user = [("J", "MAX(0,LOOKUP(Prop.Joint,Prop.Joint.Format))")]
fw.props = [list_prop("Joint", L_JOINT, T("Beide Bleche gebördelt (Stumpfstoß) oder eines (Eckstoß)", "Both sheets flanged (butt) or one (corner)",
                                          "Ambas chapas levantadas (a tope) o una (esquina)", "Entrambe le lamiere rialzate (testa) o una (angolo)",
                                          "Les deux tôles relevées (bout à bout) ou une seule (angle)"), JOINTS, 0)]
fw.actions = list_actions("Joint", L_JOINT, JOINTS, "J")
fw.items(weld_items("flanged", True), ox=4, oy=0, show="User.J=0")
fw.items(weld_items("flanged_corner", True), ox=4, oy=0, show="User.J=1")
add(fw)

# ---------------------------------------------------------------- arrow and reference line without a symbol
L_TAIL = T("Gabel", "Tail", "Horquilla", "Forcella", "Queue")
L_IDL = T("Kennlinie (gestrichelt)", "Identification line (dashed)", "Línea de identificación (discontinua)", "Linea di identificazione (tratteggiata)",
          "Ligne d'identification (interrompue)")
L_AROUND = T("Ringsum", "All around", "Todo alrededor", "Tutto attorno", "Tout autour")
L_FIELD = T("Baustellennaht", "Field weld", "Soldadura en obra", "Saldatura in cantiere", "Soudure sur chantier")
TIP_ARROW = T("Pfeil an den Stoß ziehen", "Drag the arrow to the joint", "Arrastre la flecha a la unión", "Trascina la freccia al giunto",
              "Faites glisser la flèche sur le joint")


def weld_arrow(nameu, file, names, desc, keywords, comment, broken):
    """the basic welding symbol (ISO 2553 figure 1): reference line 30 mm, arrow line from its left end
    to the yellow handle (with `broken` through a second handle, the knee), tail, identification line,
    all-around circle and field flag as switches, the text in the tail from the shape data"""
    a = Annot(nameu, file, names, desc, keywords, 30, 20, comment)
    fx, fy = ("User.Kx", "User.Ky") if broken else ("0", u(YR))
    a.user = [("Ax", "Controls.Arrow"), ("Ay", "Controls.Arrow.Y")]
    if broken:
        a.user += [("Kx", "Controls.Knee", None, "der Knick der Pfeillinie"), ("Ky", "Controls.Knee.Y")]
    a.user += [("Al", f"MAX(SQRT((User.Ax-{fx})^2+(User.Ay-{fy})^2),0.001*User.U)", None, "Länge des letzten Stücks der Pfeillinie")]
    a.props = [
        text_prop("Info", T("Angabe in der Gabel", "Text in the tail", "Texto en la horquilla", "Testo nella forcella", "Texte dans la queue"),
                  T("Prozess nach ISO 4063, WPS, Bewertungsgruppe ... (hinter der Gabel)", "Process to ISO 4063, WPS, quality level ... (after the tail)",
                    "Proceso según ISO 4063, WPS, nivel de calidad ...", "Processo secondo ISO 4063, WPS, livello di qualità ...",
                    "Procédé selon l'ISO 4063, DMOS, niveau de qualité ..."), ""),
        bool_prop("Tail", L_TAIL, T("Ja: Gabel am rechten Ende der Bezugslinie", "Yes: a tail at the right end of the reference line",
                                    "Sí: horquilla al final de la línea", "Sì: forcella alla fine della linea", "Oui : queue au bout de la ligne"), True),
        bool_prop("IdLine", L_IDL, T("Ja: gestrichelte Kennlinie unter der Bezugslinie (System A, nötig sobald ein Symbol eine Seite hat)",
                                     "Yes: dashed identification line under the reference line (system A, needed once a symbol has a side)",
                                     "Sí: línea discontinua bajo la línea de referencia (sistema A)",
                                     "Sì: linea tratteggiata sotto la linea di riferimento (sistema A)",
                                     "Oui : ligne interrompue sous la ligne de référence (système A)")),
        bool_prop("AllAround", L_AROUND, T("Ja: die Naht läuft rings um das Teil (Kreis am Knick)", "Yes: the weld runs all around (circle at the junction)",
                                           "Sí: la soldadura rodea la pieza", "Sì: la saldatura gira tutto attorno", "Oui : la soudure fait le tour")),
        bool_prop("Field", L_FIELD, T("Ja: auf der Baustelle zu schweißen (Fähnchen)", "Yes: welded on site (flag)", "Sí: se suelda en obra (bandera)",
                                      "Sì: da saldare in cantiere (bandierina)", "Oui : soudée sur chantier (drapeau)")),
    ]
    a.actions = [toggle_action("Tail", L_TAIL), toggle_action("IdLine", L_IDL), toggle_action("AllAround", L_AROUND),
                 toggle_action("Field", L_FIELD)]
    a.controls = []
    if broken:
        a.controls.append({"name": "Knee", "x": "-6*User.U", "y": "3*User.U", "xcon": 0, "ycon": 0,
                           "tip": T("Knick der Pfeillinie", "Bend of the arrow line", "Codo de la línea de flecha", "Piega della linea di freccia",
                                    "Coude de la ligne de flèche")})
        a.controls.append({"name": "Arrow", "x": "-6*User.U", "y": "-5*User.U", "xcon": 0, "ycon": 0, "tip": TIP_ARROW})
    else:
        a.controls.append({"name": "Arrow", "x": "-10*User.U", "y": "-6*User.U", "xcon": 0, "ycon": 0, "tip": TIP_ARROW})
    a.lines([(0, YR), (30, YR)])
    a.items([dashed((0, YI), (30, YI), 2.0, 1.0)], show="Prop.IdLine")
    a.lines([(0, YR)] + ([("User.Kx", "User.Ky")] if broken else []) + [("User.Ax", "User.Ay")])
    a.arrowhead("User.Ax", "User.Ay", f"(User.Ax-{fx})/User.Al", f"(User.Ay-{fy})/User.Al")
    a.lines([(30, YR), (33, YR + 3)], [(30, YR), (33, YR - 3)], show="Prop.Tail")
    a.circle(0, YR, 1.5, show="Prop.AllAround")
    a.lines([(0, YR), (0, YR + 7)], show="Prop.Field")
    a.fill([(0, YR + 7), (4, YR + 5.75), (0, YR + 4.5)], show="Prop.Field")
    a.parts.append(("Info", text_part("Info", "40*Sheet.1!User.U", f"{YR}*Sheet.1!User.U", "14*Sheet.1!User.U", "4.5*Sheet.1!User.U",
                                      [{"value": "Sheet.1!Prop.Info"}], hide="NOT(Sheet.1!Prop.Tail)", halign=0,
                                      comment="die Angabe hinter der Gabel")))
    return a


add(weld_arrow(
    "Weld arrow", "weld_arrow",
    T("Pfeil", "Weld arrow", "Flecha de soldadura", "Freccia di saldatura", "Flèche de soudage"),
    T("Pfeil- und Bezugslinie ohne Nahtsymbol nach ISO 2553 (Grundschweißsymbol); Nahtsymbole darauf setzen.",
      "Arrow and reference line without a weld symbol to ISO 2553 (basic welding symbol); put weld symbols on it.",
      "Línea de flecha y de referencia sin símbolo según ISO 2553 (símbolo básico); ponga encima los símbolos.",
      "Linea di freccia e di riferimento senza simbolo secondo ISO 2553 (simbolo base); posa sopra i simboli.",
      "Ligne de flèche et de référence sans symbole selon l'ISO 2553 (symbole de base) ; posez-y les symboles."),
    kw_join(T("Pfeil, Pfeillinie, Bezugslinie, Grundschweißsymbol, Gabel, ISO 2553", "arrow, arrow line, reference line, basic welding symbol, tail, ISO 2553",
              "flecha, línea de referencia, símbolo básico, horquilla, ISO 2553", "freccia, linea di riferimento, simbolo base, forcella, ISO 2553",
              "flèche, ligne de référence, symbole de base, queue, ISO 2553")),
    "Pfeil (ISO 2553:2019 Bild 1, Grundschweißsymbol): Bezugslinie 30 mm, Pfeillinie vom linken Ende zum gelben Punkt mit\n"
    "voller Pfeilspitze, Gabel (Schalter, ein), Kennlinie gestrichelt 1,5 mm darunter (Schalter, aus: das Grundschweißsymbol\n"
    "braucht sie nicht), Ringsum und Baustelle als Schalter; die Angabe in der Gabel als Feld.  Visio: Pfeil.",
    False,
))
add(weld_arrow(
    "Weld arrow broken", "weld_arrow_broken",
    T("Pfeil, abgeknickt", "Weld arrow, broken", "Flecha de soldadura quebrada", "Freccia di saldatura spezzata", "Flèche de soudage brisée"),
    T("Pfeil- und Bezugslinie mit abknickender Pfeillinie nach ISO 2553, die auf das vorbereitete Blech zeigt.",
      "Arrow and reference line with a broken arrow line to ISO 2553, pointing to the prepared member.",
      "Línea de flecha quebrada y de referencia según ISO 2553, que señala la pieza preparada.",
      "Linea di freccia spezzata e di riferimento secondo ISO 2553, che indica il pezzo preparato.",
      "Ligne de flèche brisée et ligne de référence selon l'ISO 2553, vers la pièce préparée."),
    kw_join(T("Pfeil mit Krümmung, abknickende Pfeillinie, Pfeil, Bezugslinie, HV-Naht, ISO 2553",
              "broken arrow line, bent arrow, arrow, reference line, bevel, ISO 2553",
              "flecha quebrada, línea de referencia, bisel, ISO 2553, soldadura", "freccia spezzata, linea di riferimento, smusso, ISO 2553, saldatura",
              "flèche brisée, ligne de référence, chanfrein, ISO 2553, soudure")),
    "Pfeil, abgeknickt (ISO 2553:2019 Abschnitt 4.6.3, abknickende Pfeillinie): wie Pfeil, die Pfeillinie läuft über einen\n"
    "zweiten gelben Punkt (Knick) zur Spitze; für HV-, HY- und HU-Nähte, deren Pfeil auf das vorbereitete Blech zeigt.\n"
    "Visio: Pfeil mit Krümmung.",
    True,
))

al = Annot(
    "Additional arrow line", "arrow_line_additional",
    T("Zusätzliche Pfeillinie", "Additional arrow line", "Línea de flecha adicional", "Linea di freccia aggiuntiva", "Ligne de flèche supplémentaire"),
    T("Weitere Pfeillinie nach ISO 2553 für dieselbe Schweißangabe; die Mitte an das Ende der Bezugslinie setzen.",
      "Further arrow line to ISO 2553 for the same welding symbol; put its middle on the end of the reference line.",
      "Línea de flecha adicional según ISO 2553 para el mismo símbolo; ponga su centro en el extremo de la línea de referencia.",
      "Linea di freccia aggiuntiva secondo ISO 2553 per lo stesso simbolo; posa il centro all'estremità della linea di riferimento.",
      "Ligne de flèche supplémentaire selon l'ISO 2553 pour le même symbole ; posez son centre au bout de la ligne de référence."),
    kw_join(T("Zusätzlicher Pfeil, mehrere Pfeillinien, Pfeillinie, Pfeil, ISO 2553", "additional arrow, multiple arrow lines, arrow line, arrow, ISO 2553",
              "flecha adicional, varias flechas, línea de flecha, ISO 2553, soldadura", "freccia aggiuntiva, più frecce, linea di freccia, ISO 2553, saldatura",
              "flèche supplémentaire, plusieurs flèches, ligne de flèche, ISO 2553, soudure")),
    2, 2,
    "Zusätzliche Pfeillinie (ISO 2553:2019 Abschnitt 4.6.2, mehrere Pfeillinien): eine Pfeillinie von der Mitte des 2 x 2 mm\n"
    "großen Shapes (an das linke Ende einer Bezugslinie setzen) zum gelben Punkt mit voller Pfeilspitze.\n"
    "Visio: Zusätzlicher Pfeil.",
)
al.user = [("Ax", "Controls.Arrow"), ("Ay", "Controls.Arrow.Y"),
           ("Al", "MAX(SQRT((User.Ax-Width*0.5)^2+(User.Ay-Height*0.5)^2),0.001*User.U)", None, "Länge der Pfeillinie")]
al.controls = [{"name": "Arrow", "x": "-8*User.U", "y": "-7*User.U", "xcon": 0, "ycon": 0, "tip": TIP_ARROW}]
al.lines([("Width*0.5", "Height*0.5"), ("User.Ax", "User.Ay")])
al.arrowhead("User.Ax", "User.Ay", "(User.Ax-Width*0.5)/User.Al", "(User.Ay-Height*0.5)/User.Al")
add(al)

# ---------------------------------------------------------------- supplementary symbols
SURF = CONTOURS[1:]


def contour_master(nameu, file, names, desc, keywords, comment, angled):
    a = Annot(nameu, file, names, desc, keywords, 6, 6 if angled else 3.5, comment)
    a.user = [("C", "MAX(0,LOOKUP(Prop.Surface,Prop.Surface.Format))", None, "0 flach, 1 gewölbt, 2 hohl, 3 kerbfrei")]
    a.props = [list_prop("Surface", L_CONTOUR, T("Form der Nahtoberfläche nach ISO 2553", "Shape of the weld surface to ISO 2553",
                                                 "Forma de la superficie según ISO 2553", "Forma della superficie secondo ISO 2553",
                                                 "Forme de la surface selon l'ISO 2553"), SURF, 0)]
    a.actions = list_actions("Surface", L_CONTOUR, SURF, "C")
    for k in range(len(SURF)):
        items = contour_items(k + 1)
        if angled:
            a.items(xform(items, -45, 3, 3), show=f"User.C={k}")
        else:
            a.items(items, ox=3, oy=0.8, show=f"User.C={k}")
    return a


add(contour_master(
    "Weld surface", "weld_surface",
    T("Nahtoberfläche", "Weld surface", "Superficie del cordón", "Superficie del cordone", "Surface du cordon"),
    T("Zusatzsymbol der Nahtoberfläche nach ISO 2553 (flach, gewölbt, hohl, kerbfrei) über einem Stumpfnahtsymbol.",
      "Supplementary symbol of the weld surface to ISO 2553 (flat, convex, concave, toes blended) above a butt weld symbol.",
      "Símbolo suplementario de la superficie según ISO 2553 (plana, convexa, cóncava, transición suave) sobre un símbolo a tope.",
      "Simbolo supplementare della superficie secondo ISO 2553 (piana, convessa, concava, raccordo dolce) sopra un simbolo di testa.",
      "Symbole supplémentaire de la surface selon l'ISO 2553 (plate, convexe, concave, raccordement) au-dessus d'un symbole bout à bout."),
    kw_join(T("Konturen, Nahtoberfläche, flach, gewölbt, hohl, kerbfrei, Zusatzsymbol, ISO 2553",
              "contour, weld surface, flush, convex, concave, supplementary symbol, ISO 2553",
              "contorno, superficie, plana, convexa, cóncava, ISO 2553", "contorno, superficie, piana, convessa, concava, ISO 2553",
              "contour, surface, plate, convexe, concave, ISO 2553")),
    "Nahtoberfläche (ISO 2553 Zusatzsymbole): flach (Strich 4,8 mm), gewölbt, hohl (Bogen 1 mm Stich), kerbfrei (Mulde mit\n"
    "Stiel, nach ISO 2553:1992 Tabelle 3 d -- die Form ist eine Deutung des Bilds); 1 mm über das Grundsymbol setzen.\n"
    "Die Schweißangabe hat dieselbe Liste.  Visio: Konturen.",
    False,
))
add(contour_master(
    "Weld surface angled", "weld_surface_angled",
    T("Nahtoberfläche, schräg", "Weld surface, angled", "Superficie del cordón, inclinada", "Superficie del cordone, inclinata",
      "Surface du cordon, inclinée"),
    T("Zusatzsymbol der Nahtoberfläche nach ISO 2553 unter 45°, parallel zur Fläche eines Kehlnahtsymbols.",
      "Supplementary symbol of the weld surface to ISO 2553 at 45°, parallel to the face of a fillet weld symbol.",
      "Símbolo suplementario de la superficie según ISO 2553 a 45°, paralelo a la cara del símbolo en ángulo.",
      "Simbolo supplementare della superficie secondo ISO 2553 a 45°, parallelo alla faccia del simbolo d'angolo.",
      "Symbole supplémentaire de la surface selon l'ISO 2553 à 45°, parallèle à la face du symbole d'angle."),
    kw_join(T("Konturen gewinkelt, Nahtoberfläche, Kehlnaht, gewölbt, hohl, ISO 2553", "angled contour, weld surface, fillet weld, convex, concave, ISO 2553",
              "contorno inclinado, superficie, ángulo, ISO 2553, convexa", "contorno inclinato, superficie, angolo, ISO 2553, convessa",
              "contour incliné, surface, angle, ISO 2553, convexe")),
    "Nahtoberfläche, schräg: dieselben vier Zeichen um -45° gedreht in einem Kasten 6 x 6 mm, parallel zur Schräge des\n"
    "Kehlnahtsymbols (ISO 2553:1992 Tabelle 4: hohle Kehlnaht).  Visio: Konturen gewinkelt.",
    True,
))

bs = Annot(
    "Backing strip", "backing_strip",
    T("Schweißbadsicherung", "Backing strip", "Respaldo", "Piatto di sostegno", "Support envers"),
    T("Zusatzsymbol Schweißbadsicherung nach ISO 2553: M bleibend, MR entfernt; auf die Gegenseite des Grundsymbols setzen.",
      "Supplementary symbol backing strip to ISO 2553: M permanent, MR removable; put it opposite the elementary symbol.",
      "Símbolo suplementario de respaldo según ISO 2553: M permanente, MR removible; póngalo opuesto al símbolo.",
      "Simbolo supplementare piatto di sostegno secondo ISO 2553: M permanente, MR rimovibile; posalo opposto al simbolo.",
      "Symbole supplémentaire support envers selon l'ISO 2553 : M permanent, MR amovible ; posez-le à l'opposé du symbole."),
    kw_join(T("Schweißbadsicherung, Unterlage, Badstütze, M, MR, ISO 2553", "backing strip, backing, permanent backing, removable backing, ISO 2553",
              "respaldo, chapa de respaldo, M, MR, ISO 2553", "piatto di sostegno, sostegno, M, MR, ISO 2553",
              "support envers, latte support, M, MR, ISO 2553")),
    8, 4.5,
    "Schweißbadsicherung (ISO 2553 Zusatzsymbole): Rechteck offen zur Linie, 4,6 x 3,6 mm mit M (bleibend) oder 6,6 x 3,6 mm\n"
    "mit MR (entfernt), Strichschrift 2,2 mm; die Schweißangabe hat dieselbe Liste.  Visio: Unterlage/….",
)
bs.user = [("B", "MAX(0,LOOKUP(Prop.Backing,Prop.Backing.Format))")]
bs.props = [list_prop("Backing", L_BACKING, T("M bleibt am Teil, MR wird nach dem Schweißen entfernt", "M stays on the part, MR is removed after welding",
                                              "M permanece, MR se retira tras soldar", "M resta, MR si rimuove dopo la saldatura",
                                              "M reste, MR est retiré après soudage"), BACKINGS[1:], 0)]
bs.actions = list_actions("Backing", L_BACKING, BACKINGS[1:], "B")
bs.items(backing_items(1, 1), ox=4, oy=0, show="User.B=0")
bs.items(backing_items(2, 1), ox=4, oy=0, show="User.B=1")
add(bs)

rr = Annot(
    "Root reinforcement", "root_reinforcement",
    T("Wurzelüberhöhung", "Root reinforcement", "Sobreespesor de raíz", "Sovrametallo al rovescio", "Surépaisseur à la racine"),
    T("Zeichen für die Wurzelüberhöhung einer von einer Seite geschweißten Stumpfnaht (Durchschweißung); auf die Gegenseite setzen.",
      "Symbol of the root reinforcement of a butt weld made from one side (melt-through); put it on the other side.",
      "Símbolo del sobreespesor de raíz de una soldadura a tope hecha por un lado; póngalo en el lado opuesto.",
      "Simbolo del sovrametallo al rovescio di una saldatura di testa eseguita da un lato; posalo sul lato opposto.",
      "Symbole de la surépaisseur à la racine d'une soudure bout à bout faite d'un côté ; posez-le de l'autre côté."),
    kw_join(T("Durchschweißung, Wurzelüberhöhung, Wurzel, Durchschmelzung, ISO 2553", "melt-through, root reinforcement, root, penetration, ISO 2553",
              "penetración, raíz, sobreespesor, ISO 2553, soldadura", "penetrazione, radice, sovrametallo, ISO 2553, saldatura",
              "pénétration, racine, surépaisseur, ISO 2553, soudure")),
    6, 3,
    "Wurzelüberhöhung (ISO 2553:2019 Abschnitt 4.5.5, von einer Seite geschweißte Stumpfnähte): voller Kreisabschnitt\n"
    "4,4 x 1,4 mm mit der Sehne auf der Linie, auf der Gegenseite zum Grundsymbol.  Die Form ist eine Deutung (wie das\n"
    "melt-through-Zeichen von AWS A2.4); die Norm lag nicht vor.  Visio: Durchschm….",
)
rr.items([path([("M", -2.2, 0), ("A", 2.2, 0, 0, 1.4)], kind="ink")], ox=3, oy=0.4)
add(rr)

JOINTS92 = [T("Schrägnaht", "Inclined joint", "Unión inclinada", "Giunto inclinato", "Joint incliné"),
            T("Flächennaht", "Surface joint", "Unión de superficie", "Giunto di superficie", "Joint de surface"),
            T("Falznaht", "Fold joint", "Unión plegada", "Giunto aggraffato", "Joint agrafé")]
L_J92 = T("Stoßart", "Joint type", "Tipo de unión", "Tipo di giunto", "Type de joint")
ij = Annot(
    "Inclined joint", "inclined_joint",
    T("Schrägnaht", "Inclined joint", "Unión inclinada", "Giunto inclinato", "Joint incliné"),
    T("Symbol Schrägnaht, Flächennaht oder Falznaht nach ISO 2553:1992, etwa für Löt- und Klebverbindungen; auf eine Bezugslinie setzen.",
      "Symbol inclined, surface or fold joint to ISO 2553:1992, e.g. for brazed joints; put it on a reference line.",
      "Símbolo de unión inclinada, de superficie o plegada según ISO 2553:1992, p. ej. para soldadura fuerte; póngalo sobre una línea.",
      "Simbolo di giunto inclinato, di superficie o aggraffato secondo ISO 2553:1992, ad es. per brasature; posalo su una linea.",
      "Symbole de joint incliné, de surface ou agrafé selon l'ISO 2553:1992, par ex. pour le brasage ; posez-le sur une ligne."),
    kw_join(T("Überlappt, Schrägstoß, Schrägnaht, Flächennaht, Falznaht, Überlappstoß, ISO 2553", "inclined joint, scarf, surface joint, fold joint, lap joint, ISO 2553",
              "unión inclinada, solape, unión plegada, ISO 2553, soldadura fuerte", "giunto inclinato, sovrapposizione, giunto aggraffato, ISO 2553, brasatura",
              "joint incliné, recouvrement, joint agrafé, ISO 2553, brasage")),
    8, 5,
    "Schrägnaht, Flächennaht, Falznaht (ISO 2553:1992 Tabelle 1 Nr. 19, 18, 20; in ISO 2553:2013/2019 nicht mehr enthalten,\n"
    "für Löt- und Klebverbindungen weiter üblich): zwei Schrägstriche, zwei Waagrechte, ein S-förmiger Falz.  Visio:\n"
    "Überlappt (FEATURES: Schrägstoß; die Überlappung ist die Flächennaht).",
)
ij.user = [("J", "MAX(0,LOOKUP(Prop.JointType,Prop.JointType.Format))")]
ij.props = [list_prop("JointType", L_J92, T("Das Symbol nach ISO 2553:1992", "The symbol to ISO 2553:1992", "El símbolo según ISO 2553:1992",
                                            "Il simbolo secondo ISO 2553:1992", "Le symbole selon l'ISO 2553:1992"), JOINTS92, 0)]
ij.actions = list_actions("JointType", L_J92, JOINTS92, "J")
ij.items([line((2.6, 0.5), (4.2, 4.0)), line((3.8, 0.5), (5.4, 4.0))], show="User.J=0")
ij.items([line((1.8, 1.2), (6.2, 1.2)), line((1.8, 2.6), (6.2, 2.6))], show="User.J=1")
ij.items([path([("M", 6.0, 4.0), ("L", 3.6, 4.0), ("A", 3.6, 2.4, 2.8, 3.2), ("L", 4.4, 2.4), ("A", 4.4, 0.8, 5.2, 1.6), ("L", 2.0, 0.8)])],
         show="User.J=2")
add(ij)

add(text_block(
    "Welding text block", "weld_text_block",
    T("Textblock", "Text block", "Bloque de texto", "Blocco di testo", "Bloc de texte"),
    T("Freier Text in 10 pt für Maße und Angaben an Schweißsymbolen.",
      "Free text of 10 pt for dimensions and notes at welding symbols.",
      "Texto libre de 10 pt para cotas e indicaciones de los símbolos de soldadura.",
      "Testo libero da 10 pt per quote e indicazioni dei simboli di saldatura.",
      "Texte libre de 10 pt pour les cotes et indications des symboles de soudage."),
    T("Textblock, Text, Maß, Angabe, Schweißangabe", "text block, text, dimension, note, welding symbol",
      "bloque de texto, texto, cota, indicación, soldadura", "blocco di testo, testo, quota, indicazione, saldatura",
      "bloc de texte, texte, cote, indication, soudure"),
    "Textblock: der eigene Text des Shapes in 10 pt (wie die Maße der Schweißangabe), links, ohne Ränder, 30 x 7 mm zu Beginn\n"
    "und frei in der Größe.  Visio: Textblock.",
    T("Text", "Text", "Texto", "Testo", "Texte"), w=30, h=7,
))

# sym_weld.py -- (JD41) the masters of "Schweißsymbole" (stencils/mech_welding, SH-084) for make_mech.py,
# first part (probe sheet): the complete welding symbol after ISO 2553 (system A) and the first
# elementary symbols.  Paper size (annot.py).
#
# The welding symbol: a reference line (solid, 40 mm) with the identification line (dashed) 1.5 mm
# below it, an arrow line from its left end to a yellow handle with a filled arrowhead, the weld
# symbol on the reference line (arrow side: above the solid line) or under the dashed line (other
# side), both for a symmetric weld (no dashed line then); left of the symbol the size (a5), right
# of it the length (n x l (e)) as text fields from the shape data; at the right end the tail with
# the process number when there is one; at the junction the all-around circle and the field weld
# flag when chosen.

from make_pid import T, line, circle, arc, ink, path
from annot import Annot, u, text_part, toggle_action, list_actions, list_prop, bool_prop, text_prop, LANGS
from fluid import dashed

SYMBOLS = []


def add(a):
    SYMBOLS.append(a)
    return a


YR = 10.0          # the reference line
YI = 8.5           # the identification line (dashed)
CX = 20.0          # the middle of the symbol


def weld_items(kind, up):
    """the elementary symbol `kind` on a line at y = 0, drawn upwards (`up`) or downwards, its middle
    at x = 0 (paper mm): a list of make_pid items"""
    s = 1 if up else -1
    if kind == "fillet":
        return [line((-2.2, 0), (-2.2, s * 4.4), (2.2, 0))]
    if kind == "square":
        return [line((-1.2, 0), (-1.2, s * 4)), line((1.2, 0), (1.2, s * 4))]
    if kind == "v":
        return [line((-2.6, s * 4.4), (0, 0), (2.6, s * 4.4))]
    if kind == "bevel":
        return [line((-1.4, s * 4.4), (-1.4, 0), (1.8, s * 4.4))]
    if kind == "spot":
        return [circle(0, 0, 2.2, kind="line")]
    raise SystemExit(f"weld: unbekannte Naht {kind}")


KINDS = [
    ("fillet", T("Kehlnaht", "Fillet weld", "Soldadura en ángulo", "Saldatura d'angolo", "Soudure d'angle")),
    ("square", T("I-Naht", "Square butt weld", "Soldadura a tope recta", "Saldatura testa a testa a I", "Soudure bord à bord")),
    ("v", T("V-Naht", "Single-V butt weld", "Soldadura en V", "Saldatura a V", "Soudure en V")),
    ("bevel", T("HV-Naht", "Single-bevel butt weld", "Soldadura en 1/2 V", "Saldatura a 1/2 V", "Soudure en demi-V")),
    ("spot", T("Punktnaht", "Spot weld", "Soldadura por puntos", "Saldatura a punti", "Soudure par points")),
]
SIDES = [T("Pfeilseite", "Arrow side", "Lado de la flecha", "Lato freccia", "Côté flèche"),
         T("Gegenseite", "Other side", "Lado opuesto", "Lato opposto", "Autre côté"),
         T("Beidseitig", "Both sides", "Ambos lados", "Entrambi i lati", "Des deux côtés")]

L_KIND = T("Nahtart", "Weld type", "Tipo de soldadura", "Tipo di saldatura", "Type de soudure")
P_KIND = T("Das Grundsymbol der Naht nach ISO 2553", "The elementary symbol of the weld to ISO 2553",
           "El símbolo elemental de la soldadura según ISO 2553", "Il simbolo elementare della saldatura secondo ISO 2553",
           "Le symbole élémentaire de la soudure selon l'ISO 2553")
L_SIDE = T("Lage", "Side", "Lado", "Lato", "Côté")
P_SIDE = T("Pfeilseite: Symbol an der Volllinie; Gegenseite: an der Strichlinie; beidseitig: symmetrisch ohne Strichlinie",
           "Arrow side: symbol at the solid line; other side: at the dashed line; both: symmetric, no dashed line",
           "Lado de la flecha: símbolo en la línea continua; opuesto: en la discontinua; ambos: simétrica, sin línea discontinua",
           "Lato freccia: simbolo sulla linea continua; opposto: sulla tratteggiata; entrambi: simmetrica, senza tratteggiata",
           "Côté flèche : symbole sur le trait continu ; autre côté : sur le trait interrompu ; les deux : symétrique, sans trait interrompu")


def welding_symbol():
    a = Annot(
        "Welding symbol", "welding_symbol",
        T("Schweißangabe", "Welding symbol", "Símbolo de soldadura", "Simbolo di saldatura", "Symbole de soudage"),
        T("Schweißangabe nach ISO 2553 (System A): Pfeil-, Bezugs- und Kennlinie mit Nahtsymbol, Maßen und Prozess aus den Shape-Daten.",
          "Welding symbol to ISO 2553 (system A): arrow line, reference and identification line with weld symbol, dimensions and process from the shape data.",
          "Símbolo de soldadura según ISO 2553 (sistema A): línea de flecha, de referencia y de identificación con símbolo, cotas y proceso de los datos de forma.",
          "Simbolo di saldatura secondo ISO 2553 (sistema A): linea di freccia, di riferimento e di identificazione con simbolo, quote e processo dai dati forma.",
          "Symbole de soudage selon l'ISO 2553 (système A) : ligne de flèche, de référence et d'identification avec symbole, cotes et procédé tirés des données."),
        T("Schweißangabe, Schweißsymbol, Schweißnaht, Kehlnaht, V-Naht, Bezugslinie, ISO 2553",
          "welding symbol, weld symbol, weld, fillet weld, butt weld, reference line, ISO 2553",
          "símbolo de soldadura, soldadura, cordón, línea de referencia, ISO 2553",
          "simbolo di saldatura, saldatura, cordone, linea di riferimento, ISO 2553",
          "symbole de soudage, soudure, cordon, ligne de référence, ISO 2553"),
        40, 20,
        "Schweißangabe (ISO 2553, System A): Bezugslinie 40 mm bei y 10, Kennlinie gestrichelt 1,5 mm darunter (nicht bei\n"
        "beidseitig), Pfeillinie vom linken Ende zum gelben Punkt; Symbol in der Mitte, Maß links (Feld), Länge rechts\n"
        "(Feld), Gabel mit Prozess rechts, wenn einer eingetragen ist; Ringsum-Kreis und Fähnchen am Knick.\n"
        "Visio: Pfeil, Pfeil mit Krümmung, Zusätzlicher Pfeil (mit den Nahtsymbolen kombiniert).",
    )
    a.user = [
        ("K", "MAX(0,LOOKUP(Prop.WeldType,Prop.WeldType.Format))", None, "Nahtart"),
        ("S", "MAX(0,LOOKUP(Prop.Side,Prop.Side.Format))", None, "0 Pfeilseite, 1 Gegenseite, 2 beidseitig"),
        ("Ax", "Controls.Arrow"), ("Ay", "Controls.Arrow.Y"),
        ("Al", "MAX(SQRT(User.Ax^2+(User.Ay-10*User.U)^2),0.001*User.U)", None, "Länge der Pfeillinie"),
        ("Tail", "LEN(Prop.Process)>0", None, "die Gabel nur mit Prozess"),
    ]
    a.props = [
        list_prop("WeldType", L_KIND, P_KIND, [k[1] for k in KINDS], 0),
        list_prop("Side", L_SIDE, P_SIDE, SIDES, 0),
        text_prop("Size", T("Nahtmaß", "Weld size", "Dimensión", "Dimensione", "Dimension"),
                  T("Maß vor dem Symbol, etwa a5 (Nahtdicke)", "Size before the symbol, e.g. a5 (throat)",
                    "Dimensión antes del símbolo, p. ej. a5", "Dimensione prima del simbolo, ad es. a5", "Dimension avant le symbole, par ex. a5"), "a5"),
        text_prop("Length", T("Nahtlänge", "Weld length", "Longitud", "Lunghezza", "Longueur"),
                  T("Angabe hinter dem Symbol, etwa 100 oder 3×50 (100)", "Text after the symbol, e.g. 100 or 3×50 (100)",
                    "Texto tras el símbolo, p. ej. 100 o 3×50 (100)", "Testo dopo il simbolo, ad es. 100 o 3×50 (100)",
                    "Texte après le symbole, par ex. 100 ou 3×50 (100)"), ""),
        text_prop("Process", T("Prozess", "Process", "Proceso", "Processo", "Procédé"),
                  T("Kennzahl des Schweißprozesses nach ISO 4063, etwa 135 (leer: keine Gabel)",
                    "Welding process number to ISO 4063, e.g. 135 (empty: no tail)",
                    "Número del proceso según ISO 4063, p. ej. 135 (vacío: sin horquilla)",
                    "Numero del processo secondo ISO 4063, ad es. 135 (vuoto: nessuna forcella)",
                    "Numéro du procédé selon l'ISO 4063, par ex. 135 (vide : pas de queue)"), ""),
        bool_prop("AllAround", T("Ringsum", "All around", "Todo alrededor", "Tutto attorno", "Tout autour"),
                  T("Ja: die Naht läuft rings um das Teil (Kreis am Knick)", "Yes: the weld runs all around (circle at the junction)",
                    "Sí: la soldadura rodea la pieza", "Sì: la saldatura gira tutto attorno", "Oui : la soudure fait le tour")),
        bool_prop("Field", T("Baustellennaht", "Field weld", "Soldadura en obra", "Saldatura in cantiere", "Soudure sur chantier"),
                  T("Ja: auf der Baustelle zu schweißen (Fähnchen)", "Yes: welded on site (flag)", "Sí: se suelda en obra (bandera)",
                    "Sì: da saldare in cantiere (bandierina)", "Oui : soudée sur chantier (drapeau)")),
    ]
    a.actions = (list_actions("WeldType", L_KIND, [k[1] for k in KINDS], "K") + list_actions("Side", L_SIDE, SIDES, "S")
                 + [toggle_action("AllAround", T("Ringsum", "All around", "Todo alrededor", "Tutto attorno", "Tout autour")),
                    toggle_action("Field", T("Baustellennaht", "Field weld", "Soldadura en obra", "Saldatura in cantiere", "Soudure sur chantier"))])
    a.controls = [{"name": "Arrow", "x": "-10*User.U", "y": "-6*User.U", "xcon": 0, "ycon": 0,
                   "tip": T("Pfeil an den Stoß ziehen", "Drag the arrow to the joint", "Arrastre la flecha a la unión",
                            "Trascina la freccia al giunto", "Faites glisser la flèche sur le joint")}]
    # reference line, identification line, arrow line
    a.lines([(0, YR), (40, YR)])
    a.items([dashed((0, YI), (40, YI), 2.0, 1.0)], show="User.S<2")
    a.lines([(0, YR), ("User.Ax", "User.Ay")])
    a.arrowhead("User.Ax", "User.Ay", "User.Ax/User.Al", f"(User.Ay-{u(YR)})/User.Al")
    # the symbols: arrow side on the solid line, other side under the dashed line, both: symmetric
    for k, (key, _) in enumerate(KINDS):
        if key == "spot":
            a.items(weld_items(key, True), ox=CX, oy=YR, show=f"User.K={k}")
            continue
        a.items(weld_items(key, True), ox=CX, oy=YR, show=f"AND(User.K={k},OR(User.S=0,User.S=2))")
        a.items(weld_items(key, False), ox=CX, oy=YI, show=f"AND(User.K={k},User.S=1)")
        a.items(weld_items(key, False), ox=CX, oy=YR, show=f"AND(User.K={k},User.S=2)")
    # tail with the process, all around, field weld flag
    a.lines([(40, YR), (43, YR + 3)], [(40, YR), (43, YR - 3)], show="User.Tail")
    a.circle(0, YR, 1.5, show="Prop.AllAround")
    a.lines([(0, YR), (0, YR + 7)], show="Prop.Field")
    a.fill([(0, YR + 7), (4, YR + 5.75), (0, YR + 4.5)], show="Prop.Field")
    # the texts: size left of the symbol, length right of it, process behind the tail
    up = f"IF(Sheet.1!User.S=1,{YI - 3.2}*Sheet.1!User.U,{YR + 2.6}*Sheet.1!User.U)"
    a.parts.append(("Size", text_part("Size", f"{CX - 3.4}*Sheet.1!User.U-Sheet.1!User.U*6", up, "12*Sheet.1!User.U", "4.5*Sheet.1!User.U",
                                      [{"value": "Sheet.1!Prop.Size"}], halign=2, comment="das Nahtmaß links vom Symbol")))
    a.parts.append(("Length", text_part("Length", f"{CX + 3.4}*Sheet.1!User.U+Sheet.1!User.U*7", up, "14*Sheet.1!User.U", "4.5*Sheet.1!User.U",
                                        [{"value": "Sheet.1!Prop.Length"}], halign=0, comment="die Nahtlänge rechts vom Symbol")))
    a.parts.append(("Process", text_part("Process", "50*Sheet.1!User.U", f"{YR}*Sheet.1!User.U", "14*Sheet.1!User.U", "4.5*Sheet.1!User.U",
                                         [{"value": "Sheet.1!Prop.Process"}], halign=0, comment="der Prozess hinter der Gabel")))
    return a


add(welding_symbol())


def elementary(nameu, file, key, names, desc, keywords, comment):
    """an elementary symbol alone, 8 x 6 mm, drawn on its lower edge (put it on a reference line)"""
    a = Annot(nameu, file, names, desc, keywords, 8, 6, comment)
    a.items(weld_items(key, True), ox=4, oy=0)
    return a


add(elementary(
    "Fillet weld", "fillet_weld", "fillet",
    T("Kehlnaht", "Fillet weld", "Soldadura en ángulo", "Saldatura d'angolo", "Soudure d'angle"),
    T("Grundsymbol Kehlnaht nach ISO 2553: ein rechtwinkliges Dreieck; setzen Sie es mit der Unterkante auf eine Bezugslinie.",
      "Elementary symbol fillet weld to ISO 2553: a right triangle; put its lower edge on a reference line.",
      "Símbolo elemental soldadura en ángulo según ISO 2553: un triángulo rectángulo; ponga su borde inferior sobre una línea de referencia.",
      "Simbolo elementare saldatura d'angolo secondo ISO 2553: un triangolo rettangolo; posa il bordo inferiore su una linea di riferimento.",
      "Symbole élémentaire soudure d'angle selon l'ISO 2553 : un triangle rectangle ; posez son bord inférieur sur une ligne de référence."),
    T("Kehlnaht, Nahtsymbol, Schweißsymbol, ISO 2553", "fillet weld, weld symbol, welding symbol, ISO 2553",
      "soldadura en ángulo, símbolo, ISO 2553", "saldatura d'angolo, simbolo, ISO 2553", "soudure d'angle, symbole, ISO 2553"),
    "Kehlnaht (ISO 2553): Dreieck 4,4 mm.  Visio: Aussparung (Fehlübersetzung).",
))
add(elementary(
    "Single-V butt weld", "v_weld", "v",
    T("V-Naht", "Single-V butt weld", "Soldadura en V", "Saldatura a V", "Soudure en V"),
    T("Grundsymbol V-Naht nach ISO 2553; setzen Sie es mit der Spitze auf eine Bezugslinie.",
      "Elementary symbol single-V butt weld to ISO 2553; put its tip on a reference line.",
      "Símbolo elemental soldadura en V según ISO 2553; ponga su vértice sobre una línea de referencia.",
      "Simbolo elementare saldatura a V secondo ISO 2553; posa il vertice su una linea di riferimento.",
      "Symbole élémentaire soudure en V selon l'ISO 2553 ; posez sa pointe sur une ligne de référence."),
    T("V-Naht, Stumpfnaht, Nahtsymbol, ISO 2553", "single-V butt weld, butt weld, weld symbol, ISO 2553",
      "soldadura en V, a tope, ISO 2553", "saldatura a V, testa a testa, ISO 2553", "soudure en V, bout à bout, ISO 2553"),
    "V-Naht (ISO 2553): V mit 60° Öffnung.  Visio: V-Fuge.",
))
fl = Annot(
    "Field weld", "field_weld",
    T("Baustellennaht", "Field weld", "Soldadura en obra", "Saldatura in cantiere", "Soudure sur chantier"),
    T("Zusatzzeichen Baustellennaht nach ISO 2553: Fähnchen am Knick von Pfeil- und Bezugslinie.",
      "Supplementary symbol field weld to ISO 2553: a flag at the junction of arrow and reference line.",
      "Símbolo suplementario soldadura en obra según ISO 2553: bandera en la unión de flecha y línea de referencia.",
      "Simbolo supplementare saldatura in cantiere secondo ISO 2553: bandierina all'incrocio tra freccia e linea di riferimento.",
      "Symbole supplémentaire soudure sur chantier selon l'ISO 2553 : drapeau à la jonction de la flèche et de la ligne de référence."),
    T("Baustellennaht, Montagenaht, Fähnchen, Schweißsymbol, ISO 2553", "field weld, site weld, flag, welding symbol, ISO 2553",
      "soldadura en obra, bandera, ISO 2553", "saldatura in cantiere, bandierina, ISO 2553", "soudure sur chantier, drapeau, ISO 2553"),
    6, 8,
    "Baustellennaht (ISO 2553): Mast 7 mm mit gefülltem Fähnchen.  Visio: Montagesc…",
)
fl.lines([(1, 0), (1, 7)])
fl.fill([(1, 7), (5, 5.75), (1, 4.5)])
add(fl)

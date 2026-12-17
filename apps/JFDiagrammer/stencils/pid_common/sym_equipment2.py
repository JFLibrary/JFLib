# sym_equipment2.py -- (JD38) the masters of "Geräte – Maschinen und Fördertechnik" (stencils/pid_equipment,
# SH-092, Visio's "Zubehör – Allgemein") for make_pid.py, second part (drawing wave): crushers, mills, mixers,
# filters, screens, separators, presses, dryers, conveyors, hoists and tank vehicles after ISO 10628-2, drawn
# anew.  Same look as the first part: housings as tinted bodies, the machine's parts as lines inside, what the
# norm draws solid in ink.  Nozzles on the box edge on the 5 mm grid; feed mostly at the top or on the left,
# discharge at the bottom or on the right.

import math

from make_pid import T, Sym, Choice, line, body, circle, ellipse, path, ink, dashed, arc, arrowhead, zigzag

SYMBOLS = []
CAT = "Process;Equipment;Machine"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def P(x, y):
    return (round(x, 4), round(y, 4))


def polar(cx, cy, r, deg):
    a = math.radians(deg)
    return P(cx + r * math.cos(a), cy + r * math.sin(a))


def along(p0, p1):
    """the unit vector from p0 to p1 and the one to its left"""
    dx, dy = p1[0] - p0[0], p1[1] - p0[1]
    d = math.hypot(dx, dy)
    return (dx / d, dy / d), (-dy / d, dx / d), d


def teeth(p0, p1, count, amp, show=None):
    """a jaw with `count` teeth of height `amp` to the left of the way from p0 to p1"""
    u, nrm, d = along(p0, p1)
    pts = []
    for j in range(2 * count + 1):
        t = d * j / (2 * count)
        o = amp if j % 2 else 0.0
        pts.append(P(p0[0] + u[0] * t + nrm[0] * o, p0[1] + u[1] * t + nrm[1] * o))
    return line(*pts, show=show)


def bar(p0, p1, w, kind="body", show=None):
    """a straight bar of width w from p0 to p1"""
    _, nrm, _ = along(p0, p1)
    h = w / 2
    pts = [P(p0[0] + nrm[0] * h, p0[1] + nrm[1] * h), P(p1[0] + nrm[0] * h, p1[1] + nrm[1] * h),
           P(p1[0] - nrm[0] * h, p1[1] - nrm[1] * h), P(p0[0] - nrm[0] * h, p0[1] - nrm[1] * h)]
    return path([("M",) + pts[0]] + [("L",) + p for p in pts[1:]], kind=kind, show=show)


def capsule(x0, x1, y0, y1, cap, show=None):
    """a lying tank with elliptical ends `cap` mm deep"""
    ym = (y0 + y1) / 2
    ratio = cap / ((y1 - y0) / 2)
    return path([("M", x0 + cap, y0), ("L", x1 - cap, y0), ("E", x1 - cap, y1, x1, ym, ratio), ("L", x0 + cap, y1),
                 ("E", x0 + cap, y0, x0, ym, ratio)], kind="body", show=show)


def box(x0, y0, x1, y1, show=None):
    """a closed rectangle as lines"""
    return line((x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0), show=show)


def vapour(x, y0, y1, show=None):
    """a wavy arrow rising from y0 to y1: vapour leaving the material"""
    m = y0 + (y1 - 2 - y0) / 2
    e = y1 - 1.8
    return [path([("M", x, y0), ("A", x, m, x + 0.8, (y0 + m) / 2), ("A", x, e, x - 0.8, (m + e) / 2)], show=show),
            arrowhead((x, y1), (x, y0), 1.8, 1.4, show=show)]


def kinds(name, prompt, options, default=0):
    return Choice(name, T("Bauart", "Kind", "Tipo", "Tipo", "Type"), prompt, options, default)


# ================================================================ size reduction

CRUSH = kinds(
    "Kind",
    T("Die Bauart des Brechers", "The kind of crusher", "El tipo de trituradora", "Il tipo di frantoio", "Le type de concasseur"),
    [T("Brecher allgemein", "Crusher, general", "Trituradora general", "Frantoio generico", "Concasseur général"),
     T("Backenbrecher", "Jaw crusher", "Trituradora de mandíbulas", "Frantoio a mascelle", "Concasseur à mâchoires"),
     T("Kegelbrecher", "Cone crusher", "Trituradora de cono", "Frantoio a cono", "Concasseur à cône"),
     T("Walzenbrecher", "Roll crusher", "Trituradora de rodillos", "Frantoio a rulli", "Concasseur à cylindres"),
     T("Hammerbrecher", "Hammer crusher", "Trituradora de martillos", "Frantoio a martelli", "Concasseur à marteaux")],
)
crusher_draw = [
    body((0, 30), (30, 30), (30, 10), (20, 0), (10, 0), (0, 10)),
    # general: two toothed jaws closing towards the gap
    teeth((4, 27), (12.5, 6), 4, 2.0, show="User.Kind=0"),
    teeth((17.5, 6), (26, 27), 4, 2.0, show="User.Kind=0"),
    # jaw crusher: the fixed jaw (hatched behind) and the swing jaw on its pivot
    line((7, 27), (12.5, 6), show="User.Kind=1"),
    [line(P(7 + 5.5 * t, 27 - 21 * t), P(7 + 5.5 * t - 2, 27 - 21 * t - 1.2), show="User.Kind=1") for t in (0.2, 0.45, 0.7, 0.95)],
    line((23, 26), (17.5, 6), show="User.Kind=1"),
    circle(23.3, 27.2, 1.2, kind="line", show="User.Kind=1"),
    # cone crusher: the mantle as a funnel, the crushing head as a cone on its spindle
    line((3, 27), (11, 7), show="User.Kind=2"), line((27, 27), (19, 7), show="User.Kind=2"),
    line((15, 21), (11, 10), (19, 10), (15, 21), (15, 28), show="User.Kind=2"),
    # roll crusher: two rolls with a narrow gap
    circle(8.5, 16, 6, kind="line", show="User.Kind=3"), circle(21.5, 16, 6, kind="line", show="User.Kind=3"),
    circle(8.5, 16, 0.8, kind="ink", show="User.Kind=3"), circle(21.5, 16, 0.8, kind="ink", show="User.Kind=3"),
    # hammer crusher: the rotor with four swinging hammers over a grate
    circle(15, 15, 3.5, kind="line", show="User.Kind=4"), circle(15, 15, 0.8, kind="ink", show="User.Kind=4"),
    [line(polar(15, 15, 3.5, a), polar(15, 15, 5.6, a), show="User.Kind=4") for a in (45, 135, 225, 315)],
    [bar(polar(15, 15, 5.4, a), polar(15, 15, 8.6, a), 1.8, kind="ink", show="User.Kind=4") for a in (45, 135, 225, 315)],
    dashed((8, 4.5), (22, 4.5), show="User.Kind=4"),
]
add(Sym(
    "Crusher", "crusher", 30, 30,
    T("Brecher", "Crusher", "Trituradora", "Frantoio", "Concasseur"),
    T("Brecher nach ISO 10628: Aufgabe oben, Austrag unten; Bauart (allgemein, Backen-, Kegel-, Walzen-, Hammerbrecher) im Kontextmenü.",
      "Crusher to ISO 10628: feed at the top, discharge at the bottom; kind (general, jaw, cone, roll, hammer crusher) in the context menu.",
      "Trituradora según ISO 10628: alimentación arriba, descarga abajo; tipo (general, de mandíbulas, de cono, de rodillos, de martillos) en el menú contextual.",
      "Frantoio secondo ISO 10628: alimentazione in alto, scarico in basso; tipo (generico, a mascelle, a cono, a rulli, a martelli) nel menu contestuale.",
      "Concasseur selon l'ISO 10628 : alimentation en haut, décharge en bas ; type (général, à mâchoires, à cône, à cylindres, à marteaux) dans le menu contextuel."),
    T("Brecher, Brechmaschine, Backenbrecher, Kegelbrecher, Walzenbrecher, Hammerbrecher, Zerkleinerung, ISO 10628",
      "crusher, crushing machine, jaw crusher, cone crusher, roll crusher, hammer crusher, size reduction, ISO 10628",
      "trituradora, quebrantadora, mandíbulas, cono, rodillos, martillos, trituración, ISO 10628",
      "frantoio, frantumatore, mascelle, cono, rulli, martelli, frantumazione, ISO 10628",
      "concasseur, broyeur, mâchoires, cône, cylindres, marteaux, concassage, ISO 10628"),
    [(15, 30, "U"), (15, 0, "D")], crusher_draw, text="right", choices=[CRUSH],
    comment="Brecher (ISO 10628-2, Zerkleinerungsmaschinen): Gehäuse 30 x 30 mm, unten zum Austrag verjüngt; Aufgabe oben,\n"
            "Austrag unten in der Mitte.  Bauart im Kontextmenü (alle Deutung): allgemein (zwei gezahnte Backen),\n"
            "Backenbrecher (feste, schraffierte Backe und Schwinge am Drehpunkt), Kegelbrecher (Mantel und Brechkegel),\n"
            "Walzenbrecher (zwei Walzen), Hammerbrecher (Rotor mit vier Hämmern über dem Rost).\n"
            "Visio: Brecher, Brechmaschine, Walzenbrecher, Hammerbrecher, Versch. Brecher 1/2.",
))

MILL = kinds(
    "Kind",
    T("Die Bauart der Mühle", "The kind of mill", "El tipo de molino", "Il tipo di mulino", "Le type de broyeur"),
    [T("Kugelmühle", "Ball mill", "Molino de bolas", "Mulino a sfere", "Broyeur à boulets"),
     T("Stabmühle", "Rod mill", "Molino de barras", "Mulino a barre", "Broyeur à barres"),
     T("Rohrmühle mit Kammern", "Compartment tube mill", "Molino tubular de compartimentos", "Mulino tubolare a camere",
       "Broyeur tubulaire à compartiments")],
)
_balls = [(9.5 + 3 * i, 3.4) for i in range(8)] + [(11 + 3 * i, 5.6) for i in range(7)]
mill_draw = [
    body((0, 8), (3, 8), (7, 2), (33, 2), (37, 8), (40, 8), (40, 12), (37, 12), (33, 18), (7, 18), (3, 12), (0, 12)),
    # the riding rings round the drum
    box(10, 18, 14, 19.5), box(26, 18, 30, 19.5), box(10, 0.5, 14, 2), box(26, 0.5, 30, 2),
    # ball mill: the charge of balls in the lower third
    [circle(x, y, 1.0, kind="ink", show="User.Kind=0") for x, y in _balls],
    # rod mill: rods along the drum
    [line((8, y), (32, y), show="User.Kind=1") for y in (3.4, 5.0, 6.6)],
    # compartment mill: two partition walls, the balls smaller from chamber to chamber
    dashed((16, 2), (16, 18), show="User.Kind=2"), dashed((25, 2), (25, 18), show="User.Kind=2"),
    [circle(x, 3.5, 1.3, kind="ink", show="User.Kind=2") for x in (9.5, 12.5)],
    [circle(x, 6.0, 1.3, kind="ink", show="User.Kind=2") for x in (11, 14)],
    [circle(x, 3.2, 0.95, kind="ink", show="User.Kind=2") for x in (18, 20.5, 23)],
    [circle(x, 5.3, 0.95, kind="ink", show="User.Kind=2") for x in (19.2, 21.8)],
    [circle(x, 3.0, 0.7, kind="ink", show="User.Kind=2") for x in (27, 29, 31)],
    [circle(x, 4.7, 0.7, kind="ink", show="User.Kind=2") for x in (28, 30)],
]
add(Sym(
    "Mill", "mill", 40, 20,
    T("Mühle", "Mill", "Molino", "Mulino", "Broyeur"),
    T("Trommelmühle nach ISO 10628: die liegende Trommel mit Laufringen, Aufgabe links, Austrag rechts auf der Achse; Bauart (Kugel-, Stab-, Rohrmühle mit Kammern) im Kontextmenü.",
      "Tumbling mill to ISO 10628: the lying drum with its riding rings, feed left, discharge right on the axis; kind (ball, rod, compartment mill) in the context menu.",
      "Molino de tambor según ISO 10628: el tambor horizontal con sus aros de rodadura, alimentación a la izquierda, descarga a la derecha en el eje; tipo (de bolas, de barras, de compartimentos) en el menú contextual.",
      "Mulino a tamburo secondo ISO 10628: il tamburo orizzontale con gli anelli di rotolamento, alimentazione a sinistra, scarico a destra sull'asse; tipo (a sfere, a barre, a camere) nel menu contestuale.",
      "Broyeur à tambour selon l'ISO 10628 : le tambour horizontal avec ses bandages, alimentation à gauche, décharge à droite sur l'axe ; type (à boulets, à barres, à compartiments) dans le menu contextuel."),
    T("Mühle, Kugelmühle, Stabmühle, Rohrmühle, Trommelmühle, Mahlen, ISO 10628",
      "mill, ball mill, rod mill, tube mill, tumbling mill, grinding, ISO 10628",
      "molino, molino de bolas, molino de barras, molino tubular, molienda, ISO 10628",
      "mulino, mulino a sfere, mulino a barre, mulino tubolare, macinazione, ISO 10628",
      "broyeur, broyeur à boulets, broyeur à barres, broyeur tubulaire, broyage, ISO 10628"),
    [(0, 10, "L"), (40, 10, "R")], mill_draw, text="bottom", choices=[MILL],
    comment="Mühle (ISO 10628-2, Trommelmühle): Trommel 26 x 16 mm mit kegeligen Böden und Hohlzapfen auf der Achse,\n"
            "zwei Laufringe (Kasten 40 x 20 mm); Aufgabe links, Austrag rechts.  Bauart im Kontextmenü: Kugelmühle\n"
            "(Mahlkugeln im unteren Drittel), Stabmühle (Stäbe), Rohrmühle mit Kammern (zwei Trennwände, die Kugeln\n"
            "von Kammer zu Kammer kleiner); Deutung.  Visio: Kugelmühle, Versch. Mühlen.",
))

# ================================================================ mixers

MIX = kinds(
    "Kind",
    T("Die Bauart des Mischers", "The kind of mixer", "El tipo de mezclador", "Il tipo di miscelatore", "Le type de mélangeur"),
    [T("Paddelmischer", "Paddle mixer", "Mezclador de paletas", "Miscelatore a pale", "Mélangeur à pales"),
     T("Bandmischer", "Ribbon blender", "Mezclador de cintas", "Miscelatore a nastro", "Mélangeur à rubans"),
     T("Doppelkonusmischer", "Double cone blender", "Mezclador de doble cono", "Miscelatore a doppio cono", "Mélangeur à double cône"),
     T("Kneter", "Kneader", "Amasadora", "Impastatrice", "Malaxeur")],
)
TROUGH = "User.Kind<>2"
mixer_draw = [
    # the trough of paddle mixer, ribbon blender and kneader, the discharge in the middle of its bottom
    body((0, 30), (40, 30), (40, 6), (37, 3), (23, 3), (23, 0), (17, 0), (17, 3), (3, 3), (0, 6), show=TROUGH),
    # paddle mixer: the shaft with four paddles
    line((0, 16), (40, 16), show="User.Kind=0"),
    [line((x, 9), (x, 23), show="User.Kind=0") for x in (8, 16, 24, 32)],
    [line((x - 2, y), (x + 2, y), show="User.Kind=0") for x in (8, 16, 24, 32) for y in (9, 23)],
    # ribbon blender: the shaft with the outer and the inner ribbon
    line((0, 16), (40, 16), show="User.Kind=1"),
    zigzag(3, 37, 16, 4, 7.5, show="User.Kind=1"), zigzag(7, 33, 16, 3, -4, show="User.Kind=1"),
    # double cone blender: the double cone turning on its lying axis between two stands
    body((17, 30), (23, 30), (35, 18), (35, 12), (23, 0), (17, 0), (5, 12), (5, 18), show="User.Kind=2"),
    line((2, 15), (5, 15), show="User.Kind=2"), line((35, 15), (38, 15), show="User.Kind=2"),
    line((0, 0), (2, 15), (4, 0), show="User.Kind=2"), line((36, 0), (38, 15), (40, 0), show="User.Kind=2"),
    # kneader: two counter-rotating sigma blades in their troughs
    circle(12, 16, 7, kind="line", show="User.Kind=3"), circle(28, 16, 7, kind="line", show="User.Kind=3"),
    path([("M", 6.5, 16), ("A", 12, 16, 9.25, 18.6), ("A", 17.5, 16, 14.75, 13.4)], show="User.Kind=3"),
    path([("M", 22.5, 16), ("A", 28, 16, 25.25, 13.4), ("A", 33.5, 16, 30.75, 18.6)], show="User.Kind=3"),
    circle(12, 16, 0.8, kind="ink", show="User.Kind=3"), circle(28, 16, 0.8, kind="ink", show="User.Kind=3"),
]
add(Sym(
    "Mixer", "mixer", 40, 30,
    T("Mischer", "Mixer", "Mezclador", "Miscelatore", "Mélangeur"),
    T("Mischer für Feststoffe und Pasten nach ISO 10628: Aufgabe oben, Austrag unten; Bauart (Paddel-, Band-, Doppelkonusmischer, Kneter) im Kontextmenü.",
      "Mixer for solids and pastes to ISO 10628: feed at the top, discharge at the bottom; kind (paddle mixer, ribbon blender, double cone blender, kneader) in the context menu.",
      "Mezclador para sólidos y pastas según ISO 10628: alimentación arriba, descarga abajo; tipo (de paletas, de cintas, de doble cono, amasadora) en el menú contextual.",
      "Miscelatore per solidi e paste secondo ISO 10628: alimentazione in alto, scarico in basso; tipo (a pale, a nastro, a doppio cono, impastatrice) nel menu contestuale.",
      "Mélangeur pour solides et pâtes selon l'ISO 10628 : alimentation en haut, décharge en bas ; type (à pales, à rubans, à double cône, malaxeur) dans le menu contextuel."),
    T("Mischer, Paddelmischer, Bandmischer, Doppelmischer, Doppelkonusmischer, Kneter, Knetmaschine, ISO 10628",
      "mixer, paddle mixer, ribbon blender, double cone blender, tumble blender, kneader, ISO 10628",
      "mezclador, mezclador de paletas, mezclador de cintas, doble cono, amasadora, ISO 10628",
      "miscelatore, miscelatore a pale, a nastro, doppio cono, impastatrice, ISO 10628",
      "mélangeur, mélangeur à pales, mélangeur à rubans, double cône, malaxeur, pétrin, ISO 10628"),
    [(20, 30, "U"), (20, 0, "D")], mixer_draw, text="right", choices=[MIX],
    comment="Mischer (ISO 10628-2): Trog 40 x 27 mm mit dem Austragsstutzen unten in der Mitte (Kasten 40 x 30 mm);\n"
            "Aufgabe oben, Austrag unten.  Bauart im Kontextmenü (Deutung): Paddelmischer (Welle mit vier Paddeln),\n"
            "Bandmischer (Welle mit äußerem und innerem Band), Doppelkonusmischer (Doppelkegel auf der liegenden Achse\n"
            "zwischen zwei Böcken, eigener Umriss), Kneter (zwei Sigma-Schaufeln in ihren Mulden).  Flüssigkeiten\n"
            "mischt das Rührwerk im Behälter.  Visio: Mischer, Versch. Mischer, Bandmischer, Doppelmischer, Kneter,\n"
            "Versch. Kneter.",
))

# ================================================================ separation

FILT = kinds(
    "Kind",
    T("Die Bauart des Filters", "The kind of filter", "El tipo de filtro", "Il tipo di filtro", "Le type de filtre"),
    [T("Filter allgemein", "Filter, general", "Filtro general", "Filtro generico", "Filtre général"),
     T("Kerzenfilter", "Candle filter", "Filtro de bujías", "Filtro a candele", "Filtre à bougies")],
)
add(Sym(
    "Filter", "filter", 20, 30,
    T("Filter", "Filter", "Filtro", "Filtro", "Filtre"),
    T("Filter nach ISO 10628: das Gehäuse mit dem Filtermittel als gestrichelte Linie; Zulauf oben, Filtrat unten; Kerzenfilter im Kontextmenü.",
      "Filter to ISO 10628: the housing with the filter medium as a dashed line; feed at the top, filtrate at the bottom; candle filter in the context menu.",
      "Filtro según ISO 10628: la carcasa con el medio filtrante como línea discontinua; alimentación arriba, filtrado abajo; filtro de bujías en el menú contextual.",
      "Filtro secondo ISO 10628: l'involucro con il mezzo filtrante come linea tratteggiata; alimentazione in alto, filtrato in basso; filtro a candele nel menu contestuale.",
      "Filtre selon l'ISO 10628 : le corps avec le média filtrant en trait interrompu ; alimentation en haut, filtrat en bas ; filtre à bougies dans le menu contextuel."),
    T("Filter, Flüssigkeitsfilter, Kerzenfilter, Filtermittel, Filtration, ISO 10628",
      "filter, liquid filter, candle filter, cartridge filter, filter medium, filtration, ISO 10628",
      "filtro, filtro de líquidos, filtro de bujías, filtro de cartuchos, filtración, ISO 10628",
      "filtro, filtro per liquidi, filtro a candele, filtro a cartucce, filtrazione, ISO 10628",
      "filtre, filtre à liquide, filtre à bougies, filtre à cartouches, filtration, ISO 10628"),
    [(10, 30, "U"), (10, 0, "D")],
    [body((0, 0), (20, 0), (20, 30), (0, 30)),
     dashed((0, 15), (20, 15), show="User.Kind=0"),
     line((0, 6), (20, 6), show="User.Kind=1"),
     [dashed((x, 6), (x, 23), show="User.Kind=1") for x in (3.5, 6.5, 8.5, 11.5, 13.5, 16.5)],
     [dashed((x, 23), (x + 3, 23), dash=1.0, gap=0.5, show="User.Kind=1") for x in (3.5, 8.5, 13.5)]],
    text="right", choices=[FILT],
    comment="Filter (ISO 10628-2): Gehäuse 20 x 30 mm, das Filtermittel als gestrichelte Linie quer zum Durchfluss;\n"
            "Zulauf oben, Filtrat unten.  Kerzenfilter im Kontextmenü: drei gestrichelte Kerzen auf dem Rohrboden\n"
            "(Deutung).  Visio: Filter 1/2.",
))

add(Sym(
    "Rotary drum filter", "rotary_drum_filter", 40, 30,
    T("Trommelfilter", "Rotary drum filter", "Filtro de tambor rotativo", "Filtro a tamburo rotante", "Filtre à tambour rotatif"),
    T("Trommelfilter (Drehfilter) nach ISO 10628: die Filtertrommel taucht in den Trog; Trübe links in den Trog, Filtrat über die Achse nach oben, der Kuchen rechts über den Schaber.",
      "Rotary drum filter to ISO 10628: the filter drum dips into the trough; slurry into the trough on the left, filtrate up through the axis, the cake on the right over the scraper.",
      "Filtro de tambor rotativo según ISO 10628: el tambor filtrante se sumerge en la cuba; suspensión a la izquierda, filtrado por el eje hacia arriba, la torta a la derecha por el rascador.",
      "Filtro a tamburo rotante secondo ISO 10628: il tamburo filtrante pesca nella vasca; torbida a sinistra, filtrato attraverso l'asse verso l'alto, il pannello a destra sul raschiatore.",
      "Filtre à tambour rotatif selon l'ISO 10628 : le tambour filtrant plonge dans l'auge ; boue à gauche, filtrat par l'axe vers le haut, le gâteau à droite par le racleur."),
    T("Trommelfilter, Drehfilter, Vakuumtrommelfilter, Zellenfilter, Filterkuchen, Schaber, ISO 10628",
      "rotary drum filter, rotary filter, vacuum drum filter, filter cake, scraper, ISO 10628",
      "filtro de tambor rotativo, filtro rotatorio, filtro de vacío, torta, rascador, ISO 10628",
      "filtro a tamburo rotante, filtro rotativo, filtro sottovuoto, pannello, raschiatore, ISO 10628",
      "filtre à tambour rotatif, filtre rotatif, filtre sous vide, gâteau, racleur, ISO 10628"),
    [(0, 5, "L"), (20, 30, "U"), (40, 20, "R")],
    [circle(20, 15, 11), circle(20, 15, 9.4, kind="line"), circle(20, 15, 1.3, kind="line"),
     line((20, 16.3), (20, 30)), line(polar(20, 15, 11.2, 18), (40, 20)),
     # the trough in front of the drum: its fill is the slurry in which the drum dips
     path([("M", 0, 13), ("L", 0, 4), ("L", 4, 0), ("L", 36, 0), ("L", 40, 4), ("L", 40, 13)], kind="cover")],
    text="bottom",
    comment="Trommelfilter (ISO 10628-2, Drehfilter): Trommel Ø 22 mm mit dem Filtertuch (innerer Kreis), sie taucht\n"
            "in den Trog (im Teil Cover davor, seine Oberkante ist der Trübespiegel); Kasten 40 x 30 mm.  Trübe links\n"
            "in den Trog, Filtrat über die Achse nach oben, der Kuchen rechts über den Schaber (Deutung).\n"
            "Visio: Drehfilter.",
))

add(Sym(
    "Screen", "screen", 30, 20,
    T("Sieb", "Screen", "Criba", "Vaglio", "Crible"),
    T("Sieb (Siebmaschine) nach ISO 10628: das geneigte Siebdeck als gestrichelte Linie; Aufgabe oben links, Grobgut rechts über dem Deck, Feingut unten.",
      "Screen to ISO 10628: the inclined screen deck as a dashed line; feed top left, oversize on the right above the deck, undersize at the bottom.",
      "Criba según ISO 10628: la superficie de cribado inclinada como línea discontinua; alimentación arriba a la izquierda, rechazo a la derecha sobre la malla, pasante abajo.",
      "Vaglio secondo ISO 10628: il piano vagliante inclinato come linea tratteggiata; alimentazione in alto a sinistra, sopravaglio a destra sopra il piano, sottovaglio in basso.",
      "Crible selon l'ISO 10628 : le tamis incliné en trait interrompu ; alimentation en haut à gauche, refus à droite au-dessus du tamis, passant en bas."),
    T("Sieb, Siebmaschine, Schwingsieb, Siebdeck, Klassieren, Bildschirm, ISO 10628",
      "screen, sieve, vibrating screen, screen deck, screening, ISO 10628",
      "criba, tamiz, criba vibratoria, cribado, clasificación, ISO 10628",
      "vaglio, setaccio, vaglio vibrante, vagliatura, classificazione, ISO 10628",
      "crible, tamis, crible vibrant, criblage, classement, ISO 10628"),
    [(5, 20, "U"), (30, 10, "R"), (20, 0, "D")],
    [body((0, 0), (30, 0), (30, 20), (0, 20)), dashed((0, 15), (30, 5))],
    text=(23, 24),
    comment="Sieb (ISO 10628-2): Gehäuse 30 x 20 mm mit dem geneigten Siebdeck (gestrichelt); Aufgabe oben links,\n"
            "Grobgut rechts über dem Deck, Feingut unten unter dem Deck.  Die Beschriftung oben rechts, neben der\n"
            "Aufgabe.  Visio: Bildschirm (Fehlübersetzung von „Screen“).",
))

add(Sym(
    "Magnetic separator", "magnetic_separator", 30, 30,
    T("Magnetabscheider", "Magnetic separator", "Separador magnético", "Separatore magnetico", "Séparateur magnétique"),
    T("Magnetabscheider (Trommelmagnetscheider) nach ISO 10628: die Trommel mit dem feststehenden Magneten; Aufgabe oben, unmagnetisches Gut links, magnetisches rechts unten.",
      "Magnetic separator (drum type) to ISO 10628: the drum with the fixed magnet; feed at the top, non-magnetic material bottom left, magnetic bottom right.",
      "Separador magnético (de tambor) según ISO 10628: el tambor con el imán fijo; alimentación arriba, material no magnético abajo a la izquierda, magnético abajo a la derecha.",
      "Separatore magnetico (a tamburo) secondo ISO 10628: il tamburo con il magnete fisso; alimentazione in alto, materiale non magnetico in basso a sinistra, magnetico in basso a destra.",
      "Séparateur magnétique (à tambour) selon l'ISO 10628 : le tambour avec l'aimant fixe ; alimentation en haut, produit non magnétique en bas à gauche, magnétique en bas à droite."),
    T("Magnetabscheider, Magnetscheider, Trommelmagnet, Elektromagnet, Eisenabscheider, ISO 10628",
      "magnetic separator, drum magnet, electromagnet, tramp iron separator, ISO 10628",
      "separador magnético, tambor magnético, electroimán, separador de hierro, ISO 10628",
      "separatore magnetico, tamburo magnetico, elettromagnete, deferrizzatore, ISO 10628",
      "séparateur magnétique, tambour magnétique, électroaimant, déferrailleur, ISO 10628"),
    [(15, 30, "U"), (5, 0, "D"), (25, 0, "D")],
    [body((0, 0), (30, 0), (30, 26), (19, 30), (11, 30), (0, 26)),
     circle(15, 16, 8, kind="line"), line((15, 0), (15, 6.5)),
     ink((10.2, 11.5), (10.2, 19.8), (19.8, 19.8), (19.8, 11.5), (18.2, 11.5), (18.2, 18.2), (11.8, 18.2), (11.8, 11.5))],
    text="right",
    comment="Magnetabscheider (ISO 10628-2): Gehäuse 30 x 30 mm, darin die Trommel Ø 16 mm mit dem feststehenden\n"
            "Hufeisenmagneten (voll); unten die Trennwand zwischen den Austrägen (Deutung).  Aufgabe oben, unmagnetisches\n"
            "Gut unten links, magnetisches unten rechts.  Visio: Elektromagnet (Magnetabscheider).",
))

# ================================================================ presses, towers, dryers

add(Sym(
    "Briquetting press", "briquetting_press", 30, 30,
    T("Brikettierpresse", "Briquetting press", "Prensa briquetadora", "Bricchettatrice", "Presse à briquettes"),
    T("Brikettierpresse (Walzenpresse) nach ISO 10628: zwei Walzen mit Formmulden unter dem Aufgabetrichter; Aufgabe oben, die Briketts unten.",
      "Briquetting press (roller press) to ISO 10628: two rolls with pockets below the feed hopper; feed at the top, the briquettes at the bottom.",
      "Prensa briquetadora (de rodillos) según ISO 10628: dos rodillos con cavidades bajo la tolva; alimentación arriba, las briquetas abajo.",
      "Bricchettatrice (pressa a rulli) secondo ISO 10628: due rulli con cavità sotto la tramoggia; alimentazione in alto, i bricchetti in basso.",
      "Presse à briquettes (presse à rouleaux) selon l'ISO 10628 : deux rouleaux à alvéoles sous la trémie ; alimentation en haut, les briquettes en bas."),
    T("Brikettierpresse, Brikettiermaschine, Walzenpresse, Kompaktieren, Briketts, ISO 10628",
      "briquetting press, briquetting machine, roller press, compaction, briquettes, ISO 10628",
      "prensa briquetadora, prensa de rodillos, compactación, briquetas, ISO 10628",
      "bricchettatrice, pressa a rulli, compattazione, bricchetti, ISO 10628",
      "presse à briquettes, presse à rouleaux, compactage, briquettes, ISO 10628"),
    [(15, 30, "U"), (15, 0, "D")],
    [body((6, 30), (24, 30), (18, 23), (12, 23)), circle(8.5, 16, 6.5), circle(21.5, 16, 6.5),
     [circle(*polar(cx, 16, 5.2, a), 0.7, kind="ink") for cx in (8.5, 21.5) for a in range(0, 360, 45)],
     circle(8.5, 16, 0.8, kind="ink"), circle(21.5, 16, 0.8, kind="ink"),
     ellipse(15, 6.2, 1.8, 1.1, kind="ink"), ellipse(15, 2.6, 1.8, 1.1, kind="ink")],
    text="right",
    comment="Brikettierpresse (ISO 10628-2, Walzenpresse): Aufgabetrichter oben, zwei Walzen Ø 13 mm mit Formmulden\n"
            "(Punkte), darunter zwei Briketts (Deutung); Kasten 30 x 30 mm, Aufgabe oben, Austrag unten.\n"
            "Visio: Brikettiermaschine.",
))

add(Sym(
    "Spray tower", "spray_tower", 30, 50,
    T("Sprühturm", "Spray tower", "Torre de pulverización", "Torre di nebulizzazione", "Tour de pulvérisation"),
    T("Sprühturm (Sprühtrockner, Sprühwäscher) nach ISO 10628: der Turm mit der Sprühdüse oben; Flüssigkeit oben, Gas seitlich ein und aus, Produkt unten.",
      "Spray tower (spray dryer, spray scrubber) to ISO 10628: the tower with the spray nozzle at the top; liquid at the top, gas in and out at the sides, product at the bottom.",
      "Torre de pulverización (secador por atomización, lavador) según ISO 10628: la torre con la boquilla arriba; líquido arriba, gas por los lados, producto abajo.",
      "Torre di nebulizzazione (essiccatore a spruzzo, scrubber) secondo ISO 10628: la torre con l'ugello in alto; liquido in alto, gas ai lati, prodotto in basso.",
      "Tour de pulvérisation (sécheur par atomisation, laveur) selon l'ISO 10628 : la tour avec la buse en haut ; liquide en haut, gaz sur les côtés, produit en bas."),
    T("Sprühturm, Spritzturm, Sprühtrockner, Zerstäubungstrockner, Sprühwäscher, Wäscher, ISO 10628",
      "spray tower, spray dryer, spray scrubber, scrubber, atomizer, ISO 10628",
      "torre de pulverización, secador por atomización, lavador, atomizador, ISO 10628",
      "torre di nebulizzazione, essiccatore a spruzzo, scrubber, atomizzatore, ISO 10628",
      "tour de pulvérisation, sécheur par atomisation, atomiseur, laveur, ISO 10628"),
    [(15, 50, "U"), (0, 45, "L"), (30, 20, "R"), (15, 0, "D")],
    [body((0, 50), (30, 50), (30, 18), (18, 4), (12, 4), (0, 18)), line((15, 4), (15, 0)),
     line((15, 50), (15, 47)), ink((13.5, 47), (16.5, 47), (15, 45)),
     [dashed((15, 44.3), end) for end in ((4, 33), (9.5, 32.3), (15, 32), (20.5, 32.3), (26, 33))]],
    text="inside",
    comment="Sprühturm (ISO 10628-2): Turm 30 x 50 mm mit kegeligem Boden, oben die Sprühdüse (volles Dreieck) mit\n"
            "dem Sprühkegel aus fünf gestrichelten Strahlen (Deutung).  Flüssigkeit oben, Gas links oben und rechts\n"
            "unten, Produkt unten; die Beschriftung im Turm unter dem Sprühkegel.  Visio: Spritzturm.",
))

DRY = kinds(
    "Kind",
    T("Die Bauart des Trockners", "The kind of dryer", "El tipo de secador", "Il tipo di essiccatore", "Le type de sécheur"),
    [T("Trockner allgemein", "Dryer, general", "Secador general", "Essiccatore generico", "Sécheur général"),
     T("Trommeltrockner", "Rotary dryer", "Secador rotatorio", "Essiccatore rotativo", "Sécheur rotatif"),
     T("Bandtrockner", "Belt dryer", "Secador de banda", "Essiccatore a nastro", "Sécheur à bande")],
)


def _ring(cx, show):
    """a riding ring round the inclined drum of the rotary dryer, at x = cx on its axis"""
    a0, a1 = (0, 14), (40, 6)
    u, nrm, _ = along(a0, a1)
    c = (cx, 14 - 8 * cx / 40)
    pts = [P(c[0] + su * u[0] * 0.8 + sn * nrm[0] * 6.1, c[1] + su * u[1] * 0.8 + sn * nrm[1] * 6.1)
           for su, sn in ((-1, -1), (1, -1), (1, 1), (-1, 1), (-1, -1))]
    return line(*pts, show=show)


dryer_draw = [
    body((0, 0), (40, 0), (40, 20), (0, 20), show="User.Kind<>1"),
    # general: the product as a layer (dashed) and the vapour rising from it
    dashed((2, 7), (38, 7), show="User.Kind=0"),
    [vapour(x, 9, 16.5, show="User.Kind=0") for x in (14, 20, 26)],
    # rotary dryer: the inclined drum with two riding rings
    body((0, 19), (40, 11), (40, 1), (0, 9), show="User.Kind=1"),
    _ring(13, "User.Kind=1"), _ring(27, "User.Kind=1"),
    line((10, 17), (10, 20), show="User.Kind=1"), line((30, 3), (30, 0), show="User.Kind=1"),
    # belt dryer: the belt through the housing and the vapour rising from it
    circle(5, 5, 2.5, kind="line", show="User.Kind=2"), circle(35, 5, 2.5, kind="line", show="User.Kind=2"),
    line((5, 7.5), (35, 7.5), show="User.Kind=2"), line((5, 2.5), (35, 2.5), show="User.Kind=2"),
    [vapour(x, 9.5, 16.5, show="User.Kind=2") for x in (14, 20, 26)],
]
add(Sym(
    "Dryer", "dryer", 40, 20,
    T("Trockner", "Dryer", "Secador", "Essiccatore", "Sécheur"),
    T("Trockner nach ISO 10628: Gut links ein und rechts aus, Trocknungsgas unten ein und oben aus; Bauart (allgemein, Trommel-, Bandtrockner) im Kontextmenü.",
      "Dryer to ISO 10628: material in on the left and out on the right, drying gas in at the bottom and out at the top; kind (general, rotary, belt dryer) in the context menu.",
      "Secador según ISO 10628: producto entra por la izquierda y sale por la derecha, gas de secado entra abajo y sale arriba; tipo (general, rotatorio, de banda) en el menú contextual.",
      "Essiccatore secondo ISO 10628: prodotto in ingresso a sinistra e in uscita a destra, gas di essiccazione in basso in ingresso e in alto in uscita; tipo (generico, rotativo, a nastro) nel menu contestuale.",
      "Sécheur selon l'ISO 10628 : produit entrant à gauche et sortant à droite, gaz de séchage entrant en bas et sortant en haut ; type (général, rotatif, à bande) dans le menu contextuel."),
    T("Trockner, Trommeltrockner, Drehrohrtrockner, Bandtrockner, Trocknung, Brüden, ISO 10628",
      "dryer, rotary dryer, drum dryer, belt dryer, drying, vapour, ISO 10628",
      "secador, secador rotatorio, secador de tambor, secador de banda, secado, ISO 10628",
      "essiccatore, essiccatore rotativo, essiccatore a tamburo, essiccatore a nastro, essiccazione, ISO 10628",
      "sécheur, séchoir, sécheur rotatif, sécheur à bande, séchage, ISO 10628"),
    [(0, 15, "L"), (40, 5, "R"), (10, 20, "U"), (30, 0, "D")], dryer_draw, text=(28, 24), choices=[DRY],
    comment="Trockner (ISO 10628-2): Kasten 40 x 20 mm; Gut links oben ein und rechts unten aus, Trocknungsgas unten\n"
            "ein und oben aus.  Bauart im Kontextmenü (Deutung): allgemein (Gutschicht gestrichelt, aufsteigende\n"
            "Brüden als Wellenpfeile), Trommeltrockner (geneigte Trommel mit zwei Laufringen, die Gasstutzen als\n"
            "kurze Rohre zum Kasten), Bandtrockner (Band durch das Gehäuse, Brüden darüber).  Die Beschriftung oben\n"
            "rechts neben dem Gasaustritt.  Visio: Trockner.",
))

# ================================================================ conveyors

add(Sym(
    "Scraper conveyor", "scraper_conveyor", 40, 10,
    T("Kratzförderer", "Scraper conveyor", "Transportador de rastras", "Trasportatore a raschiatori", "Convoyeur à raclettes"),
    T("Kratzförderer (Trogkettenförderer) nach ISO 10628: die Kette mit Mitnehmern um zwei Kettenräder über dem Trog; Aufgabe links, Abwurf rechts.",
      "Scraper conveyor (drag chain conveyor) to ISO 10628: the chain with its flights round two sprockets above the trough; loading left, discharge right.",
      "Transportador de rastras (de cadena) según ISO 10628: la cadena con rastras alrededor de dos ruedas dentadas sobre la artesa; carga a la izquierda, descarga a la derecha.",
      "Trasportatore a raschiatori (a catena) secondo ISO 10628: la catena con i raschiatori attorno a due ruote dentate sopra il canale; carico a sinistra, scarico a destra.",
      "Convoyeur à raclettes (à chaîne) selon l'ISO 10628 : la chaîne à raclettes autour de deux pignons au-dessus de l'auge ; chargement à gauche, déchargement à droite."),
    T("Kratzförderer, Kratzband, Trogkettenförderer, Kettenförderer, Redler, Fördertechnik, ISO 10628",
      "scraper conveyor, drag chain conveyor, en-masse conveyor, flight conveyor, chain conveyor, ISO 10628",
      "transportador de rastras, transportador de raspadores, transportador de cadena, redler, ISO 10628",
      "trasportatore a raschiatori, catena raschiante, trasportatore a catena, redler, ISO 10628",
      "convoyeur à raclettes, transporteur à raclettes, transporteur à chaîne, redler, ISO 10628"),
    [(5, 10, "U"), (40, 5, "R")],
    [circle(5, 5, 4, kind="line"), circle(35, 5, 4, kind="line"), line((5, 9), (35, 9)), line((5, 1), (35, 1)),
     line((1, 0), (39, 0)),
     ink((5, 5.8), (5.8, 5), (5, 4.2), (4.2, 5)), ink((35, 5.8), (35.8, 5), (35, 4.2), (34.2, 5)),
     [ink((x - 0.5, 9), (x + 0.5, 9), (x + 0.5, 7.2), (x - 0.5, 7.2)) for x in (10, 15, 20, 25, 30)],
     [ink((x - 0.5, 1), (x + 0.5, 1), (x + 0.5, 2.8), (x - 0.5, 2.8)) for x in (10, 15, 20, 25, 30)]],
    text="bottom",
    comment="Kratzförderer (ISO 10628-2): wie der Bandförderer zwei Kettenräder Ø 8 mm mit der Kette als Tangenten, dazu\n"
            "die Mitnehmer (volle Stege alle 5 mm) und der Trog als Linie darunter (Deutung); Kasten 40 x 10 mm.\n"
            "Visio: Kratzband.",
))

add(Sym(
    "Screw conveyor", "screw_conveyor", 40, 10,
    T("Schneckenförderer", "Screw conveyor", "Transportador de tornillo", "Coclea", "Convoyeur à vis"),
    T("Schneckenförderer nach ISO 10628: die Schnecke im Trog oder Rohr; Aufgabe oben links, Austrag unten rechts.",
      "Screw conveyor to ISO 10628: the screw in its trough or tube; feed top left, discharge bottom right.",
      "Transportador de tornillo según ISO 10628: el tornillo en su artesa o tubo; alimentación arriba a la izquierda, descarga abajo a la derecha.",
      "Coclea secondo ISO 10628: la vite nel suo canale o tubo; alimentazione in alto a sinistra, scarico in basso a destra.",
      "Convoyeur à vis selon l'ISO 10628 : la vis dans son auge ou tube ; alimentation en haut à gauche, décharge en bas à droite."),
    T("Schneckenförderer, Förderschnecke, Schnecke, Dosierschnecke, Fördertechnik, ISO 10628",
      "screw conveyor, auger, worm conveyor, screw feeder, ISO 10628",
      "transportador de tornillo, tornillo sinfín, transportador helicoidal, alimentador de tornillo, ISO 10628",
      "coclea, trasportatore a coclea, vite senza fine, alimentatore a coclea, ISO 10628",
      "convoyeur à vis, vis sans fin, transporteur à vis, vis doseuse, ISO 10628"),
    [(5, 10, "U"), (35, 0, "D")],
    [body((0, 0), (40, 0), (40, 10), (0, 10)), line((0, 5), (40, 5)), zigzag(2, 38, 5, 6, 3.8)],
    text="bottom",
    comment="Schneckenförderer (ISO 10628-2): Trog 40 x 10 mm mit der Welle und der Schnecke als Zickzack (sechs\n"
            "Gänge); Aufgabe oben links, Austrag unten rechts.  Visio: Förderschnecke.",
))

add(Sym(
    "Bucket elevator", "bucket_elevator", 20, 50,
    T("Becherwerk", "Bucket elevator", "Elevador de cangilones", "Elevatore a tazze", "Élévateur à godets"),
    T("Becherwerk (Senkrechtförderer) nach ISO 10628: Gurt oder Kette mit Bechern um zwei Trommeln im Schacht; Aufgabe unten links, Abwurf oben rechts.",
      "Bucket elevator to ISO 10628: belt or chain with buckets round two pulleys in the casing; feed bottom left, discharge top right.",
      "Elevador de cangilones según ISO 10628: banda o cadena con cangilones alrededor de dos tambores en la caja; alimentación abajo a la izquierda, descarga arriba a la derecha.",
      "Elevatore a tazze secondo ISO 10628: nastro o catena con tazze attorno a due tamburi nel cassone; alimentazione in basso a sinistra, scarico in alto a destra.",
      "Élévateur à godets selon l'ISO 10628 : bande ou chaîne à godets autour de deux tambours dans la gaine ; alimentation en bas à gauche, déchargement en haut à droite."),
    T("Becherwerk, Becherelevator, Senkrechtförderer, Aufzug, Hebezeug, Elevator, ISO 10628",
      "bucket elevator, elevator, vertical conveyor, lift, ISO 10628",
      "elevador de cangilones, elevador, noria, transportador vertical, ISO 10628",
      "elevatore a tazze, elevatore, noria, trasportatore verticale, ISO 10628",
      "élévateur à godets, élévateur, noria, transporteur vertical, ISO 10628"),
    [(0, 5, "L"), (20, 45, "R")],
    [body((0, 0), (20, 0), (20, 50), (0, 50)),
     circle(10, 43, 5, kind="line"), circle(10, 7, 5, kind="line"), line((5, 7), (5, 43)), line((15, 7), (15, 43)),
     circle(10, 43, 0.8, kind="ink"), circle(10, 7, 0.8, kind="ink"),
     [ink((5, y), (5, y + 2.2), (2.4, y + 2.2), (3.1, y)) for y in (13, 19, 25, 31, 37)],
     [ink((15, y), (17.6, y), (16.9, y + 2.2), (15, y + 2.2)) for y in (13, 19, 25, 31, 37)]],
    text="right",
    comment="Becherwerk (ISO 10628-2): Schacht 20 x 50 mm, Kopf- und Fußtrommel Ø 10 mm, der Gurt als zwei Linien mit\n"
            "Bechern (voll): links aufwärts offen nach oben, rechts abwärts gekippt.  Aufgabe unten links, Abwurf oben\n"
            "rechts.  Visio: Aufzug/Hebezeug 1/2.",
))

add(Sym(
    "Bucket wheel", "bucket_wheel", 30, 30,
    T("Becherrad", "Bucket wheel", "Rueda de cangilones", "Ruota a tazze", "Roue à godets"),
    T("Becherrad (Schöpfrad) nach ISO 10628: das Rad mit Bechern am Umfang; es schöpft unten und gibt oben ab.",
      "Bucket wheel to ISO 10628: the wheel with buckets round its rim; it picks up at the bottom and delivers at the top.",
      "Rueda de cangilones según ISO 10628: la rueda con cangilones en su periferia; recoge abajo y entrega arriba.",
      "Ruota a tazze secondo ISO 10628: la ruota con tazze sulla periferia; preleva in basso e scarica in alto.",
      "Roue à godets selon l'ISO 10628 : la roue avec des godets à sa périphérie ; elle puise en bas et livre en haut."),
    T("Becherrad, Förderrad, Schöpfrad, Schaufelrad, Fördertechnik, ISO 10628",
      "bucket wheel, conveyor wheel, scoop wheel, bucket, conveying, ISO 10628",
      "rueda de cangilones, noria, rueda transportadora, cangilón, transporte, ISO 10628",
      "ruota a tazze, ruota a pale, ruota elevatrice, tazza, trasporto, ISO 10628",
      "roue à godets, noria, roue élévatrice, godet, manutention, ISO 10628"),
    [(15, 0, "D"), (15, 30, "U")],
    [circle(15, 15, 9), circle(15, 15, 1.5, kind="line"),
     [line(polar(15, 15, 1.5, a), polar(15, 15, 9, a)) for a in (0, 90, 180, 270)],
     [path([("M",) + polar(15, 15, 8.6, a - 8), ("L",) + polar(15, 15, 12.4, a - 12), ("L",) + polar(15, 15, 12.4, a + 12),
            ("L",) + polar(15, 15, 8.6, a + 8)], kind="cover") for a in range(0, 360, 45)]],
    text="right",
    comment="Becherrad (ISO 10628-2, Deutung): Rad Ø 18 mm mit Nabe und vier Speichen, am Umfang acht Becher, nach außen\n"
            "weiter werdend (Teil Cover, sie sitzen auf dem Radkranz; bis Ø 24,8 mm, Kasten 30 x 30 mm).  Es schöpft\n"
            "unten und gibt oben ab.  Visio: Förderrad.",
))

# skip hoist: the track rises from (2, 2) to (28, 34); the skip waits at its foot to be loaded; the
# sheave sits above the track's head, the rope runs parallel to the track to its tangent
_T0, _T1 = (2.0, 2.0), (28.0, 34.0)
_U, _N, _ = along(_T0, _T1)


def _on_track(s, o):
    return P(_T0[0] + _U[0] * s + _N[0] * o, _T0[1] + _U[1] * s + _N[1] * o)


_SHEAVE = P(_T1[0] + _U[0] * 1.0 + _N[0] * 1.8, _T1[1] + _U[1] * 1.0 + _N[1] * 1.8)
_ROPE_END = (_U[0] * (_SHEAVE[0] + _N[0] * 1.6 - _T0[0]) + _U[1] * (_SHEAVE[1] + _N[1] * 1.6 - _T0[1]))


add(Sym(
    "Skip hoist", "skip_hoist", 40, 40,
    T("Kippkübelaufzug", "Skip hoist", "Montacargas de cubeta basculante", "Montacarichi a benna ribaltabile", "Monte-charge à benne basculante"),
    T("Kippkübelaufzug (Schrägaufzug) als Fließbildsymbol im Stil von ISO 10628: der Kübel fährt die schräge Bahn hinauf und kippt oben in die Schurre; Aufgabe unten links, Abwurf oben rechts.",
      "Skip hoist (inclined hoist) as a flow diagram symbol in the style of ISO 10628: the skip runs up the inclined track and tips into the chute at the top; loading bottom left, discharge top right.",
      "Montacargas de cubeta basculante como símbolo de diagrama en el estilo de ISO 10628: la cubeta sube por la vía inclinada y vuelca arriba en el canal; carga abajo a la izquierda, descarga arriba a la derecha.",
      "Montacarichi a benna ribaltabile come simbolo di schema nello stile della ISO 10628: la benna sale lungo la via inclinata e si ribalta in alto nello scivolo; carico in basso a sinistra, scarico in alto a destra.",
      "Monte-charge à benne basculante comme symbole de schéma dans le style de l'ISO 10628 : la benne monte la voie inclinée et bascule en haut dans la goulotte ; chargement en bas à gauche, déchargement en haut à droite."),
    T("Kippkübelaufzug, Schrägaufzug, Kübelaufzug, Skip, Begichtung, Hebezeug, ISO 10628",
      "skip hoist, inclined hoist, skip car, skip, charging, hoist, ISO 10628",
      "montacargas, cubeta basculante, skip, elevador inclinado, ISO 10628",
      "montacarichi, benna ribaltabile, skip, elevatore inclinato, ISO 10628",
      "monte-charge, benne basculante, skip, monte-charge incliné, ISO 10628"),
    [(0, 20, "L"), (40, 25, "R")],
    [path([("M",) + _on_track(6, 6), ("L",) + _on_track(8, 0.8), ("L",) + _on_track(14, 0.8), ("L",) + _on_track(17, 6)],
          kind="body"),
     body((0, 20.9), (3.5, 18.1), (3.5, 16.3), (0, 19.1)), body((29.5, 32.6), (40, 26.1), (40, 23.9), (29.5, 30.4)),
     line(_T0, _T1), line(_T1, (28, 0)), line((13, 15.54), (13, 0)), line((21, 25.38), (21, 0)),
     circle(*_SHEAVE, 1.6, kind="line"),
     line(_on_track(15.6, 3.4), _on_track(_ROPE_END, 3.4)),
     circle(*_on_track(9.5, 0.45), 0.45, kind="ink"), circle(*_on_track(12.5, 0.45), 0.45, kind="ink")],
    text="bottom",
    comment="Kippkübelaufzug (eigene Darstellung im Stil von ISO 10628-2): schräge Bahn auf zwei Stützen und dem Turm,\n"
            "darüber die Seilscheibe, der Kübel (nach oben offen, Fläche) in Ladestellung am Fuß der Bahn, das Seil\n"
            "parallel zur Bahn; Aufgabe links über die Schurre in den Kübel, oben kippt er in die Abwurfschurre nach\n"
            "rechts.  Kasten 40 x 40 mm.  Visio: Kippkübelaufzug.",
))

add(Sym(
    "Overhead conveyor", "overhead_conveyor", 40, 20,
    T("Hängeförderer", "Overhead conveyor", "Transportador aéreo", "Trasportatore aereo", "Convoyeur aérien"),
    T("Hängeförderer (Deckenförderer) als Fließbildsymbol im Stil von ISO 10628: die Schiene unter der Decke mit Laufwagen und hängenden Gehängen; Aufgabe links, Abgabe rechts.",
      "Overhead conveyor as a flow diagram symbol in the style of ISO 10628: the rail under the ceiling with trolleys and hanging carriers; loading left, unloading right.",
      "Transportador aéreo como símbolo de diagrama en el estilo de ISO 10628: el carril bajo el techo con carros y soportes colgantes; carga a la izquierda, descarga a la derecha.",
      "Trasportatore aereo come simbolo di schema nello stile della ISO 10628: la rotaia sotto il soffitto con carrelli e bilancelle; carico a sinistra, scarico a destra.",
      "Convoyeur aérien comme symbole de schéma dans le style de l'ISO 10628 : le rail sous le plafond avec chariots et balancelles ; chargement à gauche, déchargement à droite."),
    T("Hängeförderer, Deckenförderer, Kreisförderer, Hängebahn, Gehänge, Fördertechnik, ISO 10628",
      "overhead conveyor, overhead chain conveyor, monorail, trolley conveyor, carrier, ISO 10628",
      "transportador aéreo, transportador de cadena aéreo, monorraíl, carro, ISO 10628",
      "trasportatore aereo, convogliatore aereo, monorotaia, bilancella, ISO 10628",
      "convoyeur aérien, convoyeur à chaîne aérien, monorail, balancelle, ISO 10628"),
    [(0, 10, "L"), (40, 10, "R")],
    [body((0, 16), (40, 16), (40, 18), (0, 18)),
     [line((x, 18), (x, 20)) for x in (4, 20, 36)],
     [circle(x, 15.2, 0.8, kind="ink") for x in (8, 20, 32)],
     [line((x, 14.4), (x, 8.5)) for x in (8, 20, 32)],
     [body((x - 3, 4), (x + 3, 4), (x + 3, 8.5), (x - 3, 8.5)) for x in (8, 20, 32)]],
    text="bottom",
    comment="Hängeförderer (eigene Darstellung im Stil von ISO 10628-2): Schiene 40 x 2 mm mit drei Aufhängungen zur\n"
            "Decke, drei Laufwagen (Punkte) mit Gehängen; Aufgabe links, Abgabe rechts.  Kasten 40 x 20 mm.\n"
            "Visio: Deckenförderer.",
))

add(Sym(
    "Boom loader", "boom_loader", 50, 30,
    T("Verlader mit Ausleger", "Boom loader", "Cargador con pluma", "Caricatore a braccio", "Chargeur à flèche"),
    T("Verlader mit Ausleger (Schiffsbelader) als Fließbildsymbol im Stil von ISO 10628: Unterbau, abgespannter Ausleger mit Förderband und Teleskopschurre; Aufgabe links, Abgabe unten rechts.",
      "Boom loader (shiploader) as a flow diagram symbol in the style of ISO 10628: base, stayed boom with its belt and telescopic chute; feed left, discharge bottom right.",
      "Cargador con pluma (cargador de barcos) como símbolo de diagrama en el estilo de ISO 10628: base, pluma atirantada con cinta y canal telescópico; alimentación a la izquierda, descarga abajo a la derecha.",
      "Caricatore a braccio (caricatore navi) come simbolo di schema nello stile della ISO 10628: base, braccio strallato con nastro e scivolo telescopico; alimentazione a sinistra, scarico in basso a destra.",
      "Chargeur à flèche (chargeur de navires) comme symbole de schéma dans le style de l'ISO 10628 : socle, flèche haubanée avec bande et goulotte télescopique ; alimentation à gauche, déchargement en bas à droite."),
    T("Verlader, Ladevorrichtung, Ausleger, Schiffsbelader, Absetzer, Bandverlader, ISO 10628",
      "boom loader, loading device, boom, shiploader, stacker, loading conveyor, ISO 10628",
      "cargador con pluma, cargador de barcos, pluma, apilador, ISO 10628",
      "caricatore a braccio, caricatore navi, braccio di carico, stacker, ISO 10628",
      "chargeur à flèche, chargeur de navires, flèche, gerbeur, ISO 10628"),
    [(0, 5, "L"), (45, 0, "D")],
    [body((0, 0), (12, 0), (12, 10), (0, 10)),
     bar((8, 11.5), (45, 27), 2.2),
     circle(45, 27, 1.4, kind="line"), circle(8, 11.5, 0.7, kind="ink"),
     line((6, 10), (6, 28), (40, 26.2)),
     line((45, 25.6), (45, 3)), body((43.5, 3), (46.5, 3), (46, 0), (44, 0))],
    text=(27, 6),
    comment="Verlader mit Ausleger (eigene Darstellung im Stil von ISO 10628-2): Unterbau 12 x 10 mm, der Ausleger als\n"
            "Balken mit Gelenk und Kopftrommel, vom Mast abgespannt, an seiner Spitze die Teleskopschurre bis zum\n"
            "Boden; Aufgabe links in den Unterbau, Abgabe unten an der Schurre.  Kasten 50 x 30 mm, die Beschriftung\n"
            "unter dem Ausleger.  Visio: Ladevorrichtung mit Ausleger.",
))

# ================================================================ hoists and vehicles

add(Sym(
    "Crane", "crane", 30, 30,
    T("Kran", "Crane", "Grúa", "Gru", "Grue"),
    T("Kran mit Hebezeug als Fließbildsymbol im Stil von ISO 10628: Träger auf zwei Stützen, Laufkatze, Seil und Haken.",
      "Crane with hoist as a flow diagram symbol in the style of ISO 10628: girder on two legs, trolley, rope and hook.",
      "Grúa con polipasto como símbolo de diagrama en el estilo de ISO 10628: viga sobre dos patas, carro, cable y gancho.",
      "Gru con paranco come simbolo di schema nello stile della ISO 10628: trave su due gambe, carrello, fune e gancio.",
      "Grue avec palan comme symbole de schéma dans le style de l'ISO 10628 : poutre sur deux pieds, chariot, câble et crochet."),
    T("Kran, Hebezeug, Laufkatze, Portalkran, Brückenkran, Flaschenzug, ISO 10628",
      "crane, hoist, trolley, gantry crane, overhead crane, ISO 10628",
      "grúa, polipasto, carro, grúa pórtico, puente grúa, ISO 10628",
      "gru, paranco, carrello, gru a portale, carroponte, ISO 10628",
      "grue, palan, chariot, portique, pont roulant, ISO 10628"),
    [],
    [body((0, 24), (30, 24), (30, 27), (0, 27)), line((2, 24), (2, 0)), line((28, 24), (28, 0)),
     line((0, 0), (4, 0)), line((26, 0), (30, 0)),
     body((12, 21), (18, 21), (18, 24), (12, 24)),
     line((14, 21), (14, 10)), line((16, 21), (16, 10)),
     body((13, 7), (17, 7), (17, 10), (13, 10)),
     line((15, 7), (15, 5)), arc(15, 5, 13, 5, 14, 4)],
    text="right",
    comment="Kran (eigene Darstellung im Stil von ISO 10628-2): Portalkran, Träger 30 x 3 mm auf zwei Stützen, die\n"
            "Laufkatze darunter, zwei Seile zur Hakenflasche mit Haken; Kasten 30 x 30 mm, ohne Verbindungspunkte.\n"
            "Visio: Hebezeuge.",
))

add(Sym(
    "Road tanker", "road_tanker", 50, 20,
    T("Straßentankwagen", "Road tanker", "Camión cisterna", "Autocisterna", "Camion-citerne"),
    T("Straßentankwagen als Fließbildsymbol im Stil von ISO 10628: Fahrerhaus und liegender Tank auf dem Fahrgestell; Befüllen oben am Dom, Entleeren hinten.",
      "Road tanker as a flow diagram symbol in the style of ISO 10628: cab and lying tank on the chassis; filling at the dome on top, emptying at the rear.",
      "Camión cisterna como símbolo de diagrama en el estilo de ISO 10628: cabina y cisterna horizontal sobre el chasis; llenado arriba por la boca, vaciado atrás.",
      "Autocisterna come simbolo di schema nello stile della ISO 10628: cabina e cisterna orizzontale sul telaio; riempimento in alto dal passo d'uomo, svuotamento posteriore.",
      "Camion-citerne comme symbole de schéma dans le style de l'ISO 10628 : cabine et citerne couchée sur le châssis ; remplissage en haut par le dôme, vidange à l'arrière."),
    T("Straßentankwagen, Tankfahrzeug, Tankwagen, Tanklastzug, Verladung, ISO 10628",
      "road tanker, tank truck, tanker lorry, tank vehicle, loading, ISO 10628",
      "camión cisterna, cisterna, vehículo cisterna, carga, ISO 10628",
      "autocisterna, autobotte, veicolo cisterna, carico, ISO 10628",
      "camion-citerne, citerne routière, véhicule citerne, chargement, ISO 10628"),
    [(30, 20, "U"), (50, 10, "R")],
    [capsule(12, 50, 5, 15, 3), body((28, 15), (32, 15), (32, 17.5), (28, 17.5)), line((30, 17.5), (30, 20)),
     body((0, 4), (10, 4), (10, 15), (4, 15), (0, 9)), line((1.8, 9.5), (4.6, 13.5), (8.5, 13.5), (8.5, 9.5), (1.8, 9.5)),
     line((10, 4), (47, 4)),
     circle(5, 2, 2), circle(34, 2, 2), circle(40, 2, 2)],
    text="bottom",
    comment="Straßentankwagen (eigene Darstellung im Stil von ISO 10628-2): Fahrerhaus mit Fenster, liegender Tank\n"
            "38 x 10 mm mit gewölbten Böden auf dem Fahrgestell, drei Räder; Domstutzen oben, Auslauf hinten auf der\n"
            "Tankachse.  Kasten 50 x 20 mm.  Visio: Tankfahrzeug.",
))

add(Sym(
    "Rail tank car", "rail_tank_car", 50, 20,
    T("Kesselwagen", "Rail tank car", "Vagón cisterna", "Carro cisterna", "Wagon-citerne"),
    T("Kesselwagen als Fließbildsymbol im Stil von ISO 10628: liegender Kessel auf dem Untergestell mit zwei Drehgestellen; Befüllen oben am Dom, Entleeren unten.",
      "Rail tank car as a flow diagram symbol in the style of ISO 10628: lying tank on the underframe with two bogies; filling at the dome on top, emptying at the bottom.",
      "Vagón cisterna como símbolo de diagrama en el estilo de ISO 10628: cisterna horizontal sobre el bastidor con dos bogies; llenado arriba por la boca, vaciado abajo.",
      "Carro cisterna come simbolo di schema nello stile della ISO 10628: cisterna orizzontale sul telaio con due carrelli; riempimento in alto dal passo d'uomo, svuotamento in basso.",
      "Wagon-citerne comme symbole de schéma dans le style de l'ISO 10628 : citerne couchée sur le châssis à deux bogies ; remplissage en haut par le dôme, vidange en bas."),
    T("Kesselwagen, Tankwagen, Eisenbahnkesselwagen, Schienenfahrzeug, Verladung, ISO 10628",
      "rail tank car, tank wagon, railcar, tank car, loading, ISO 10628",
      "vagón cisterna, vagón tanque, ferrocarril, carga, ISO 10628",
      "carro cisterna, ferrocisterna, vagone cisterna, carico, ISO 10628",
      "wagon-citerne, wagon-réservoir, chemin de fer, chargement, ISO 10628"),
    [(25, 20, "U"), (25, 0, "D")],
    [capsule(3, 47, 6, 16, 3), body((23, 16), (27, 16), (27, 18), (23, 18)), line((25, 18), (25, 20)),
     line((25, 6), (25, 0)),
     line((0, 4.6), (50, 4.6)), line((0.4, 3.6), (0.4, 5.6)), line((49.6, 3.6), (49.6, 5.6)),
     line((10, 6), (10, 4.6)), line((40, 6), (40, 4.6)),
     circle(8, 1.8, 1.8), circle(13, 1.8, 1.8), circle(37, 1.8, 1.8), circle(42, 1.8, 1.8)],
    text="right",
    comment="Kesselwagen (eigene Darstellung im Stil von ISO 10628-2): liegender Kessel 44 x 10 mm mit gewölbten Böden,\n"
            "Dom oben, Untergestell mit Puffern und zwei Drehgestellen; Befüllen oben am Dom, Entleeren unten in der\n"
            "Mitte.  Kasten 50 x 20 mm.  Visio: Tankwagen.",
))

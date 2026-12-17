# sym_vessels2.py -- (JD38) the masters of "Geräte – Behälter" (stencils/pid_vessels, SH-085), second
# part (drawing wave): reactor, autoclave, horizontal vessel, clarifier, gas holder, the small
# containers (drum, gas cylinder, bag, transport container) and the parts that go on or into a vessel
# (column tray, liquid level, nozzle, manhole), after ISO 10628-2, drawn anew.  Same grid as the first
# part: boxes in multiples of 10 mm, nozzles on the 5 mm grid.

import math

from make_pid import T, Sym, Choice, line, body, ink, path, rect, circle, dashed, letters
from sym_vessels import CAT, dished

SYMBOLS = []


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def shell(pts, t=1.0):
    """a wall `t` mm thick along the open polyline `pts` (the inside on the left of the way, as the
    open tank of the first part): one closed body, along the outline and back along the inside"""
    segs = []
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        d = math.hypot(x1 - x0, y1 - y0)
        ux, uy = (x1 - x0) / d, (y1 - y0) / d
        segs.append(((x0 - uy * t, y0 + ux * t), (ux, uy)))
    inner = [segs[0][0]]
    for (p, u), (q, v) in zip(segs, segs[1:]):
        # p + s*u = q + r*v
        det = u[0] * (-v[1]) - u[1] * (-v[0])
        s = ((q[0] - p[0]) * (-v[1]) - (q[1] - p[1]) * (-v[0])) / det
        inner.append((p[0] + s * u[0], p[1] + s * u[1]))
    (lx, ly), (lux, luy) = segs[-1]
    x1, y1 = pts[-1]
    inner.append((x1 - luy * t, y1 + lux * t))
    inner = [(round(x, 4), round(y, 4)) for x, y in inner]
    return body(*(list(pts) + inner[::-1]))


def head_y(w, h, head, x, top=True):
    """the height of a dished head (`dished`) at x"""
    a = w / 2
    k = math.sqrt(max(0.0, 1 - ((x - a) / a) ** 2)) * head
    return round(h - head + k, 4) if top else round(head - k, 4)


def motor(cx, cy, show=None):
    """the drive motor of an agitator (ISO 10628-2): circle Ø 8 mm with M, as the agitator of
    Maschinen und Fördertechnik"""
    return [circle(cx, cy, 4, show=show), letters("M", cx, cy - 1.1, 2.2, show=show)]


# ---------------------------------------------------------------- reactor
IMPELLER = Choice(
    "Impeller", T("Rührorgan", "Impeller", "Rodete", "Girante", "Mobile"),
    T("Die Form des Rührorgans", "The form of the impeller", "La forma del rodete", "La forma della girante", "La forme du mobile"),
    [T("Blattrührer", "Paddle", "Paletas", "Pale", "Pales"),
     T("Propellerrührer", "Propeller", "Hélice", "Elica", "Hélice"),
     T("Ankerrührer", "Anchor", "Ancla", "Ancora", "Ancre")],
    0,
)
HEATING = Choice(
    "Heating", T("Beheizung", "Heating", "Calentamiento", "Riscaldamento", "Chauffage"),
    T("Heiz- oder Kühlmantel, Heizschlange oder ohne", "Heating or cooling jacket, coil or none", "Camisa, serpentín o ninguno",
      "Camicia, serpentino o nessuno", "Double enveloppe, serpentin ou aucun"),
    [T("Heizmantel", "Jacket", "Camisa", "Camicia", "Double enveloppe"),
     T("Heizschlange", "Coil", "Serpentín", "Serpentino", "Serpentin"),
     T("Ohne", "None", "Ninguno", "Nessuno", "Aucun")],
    0,
)
TOP_NOZZLES = [(5, 40, "U"), (15, 40, "U")]


def impeller(y, show_prefix="User.Impeller"):
    return [
        line((4, y), (16, y), show=f"{show_prefix}=0"), line((4, y - 2), (4, y + 2), show=f"{show_prefix}=0"),
        line((16, y - 2), (16, y + 2), show=f"{show_prefix}=0"),
        ink((10, y), (4.5, y + 2.5), (4.5, y - 2.5), show=f"{show_prefix}=1"),
        ink((10, y), (15.5, y + 2.5), (15.5, y - 2.5), show=f"{show_prefix}=1"),
        line((4, y + 10), (4, y - 3), (16, y - 3), (16, y + 10), show=f"{show_prefix}=2"),
        line((10, y), (10, y - 3), show=f"{show_prefix}=2"),
    ]


reactor_draw = [
    dished(20, 40, 5),
    motor(10, 45),
    line((10, 41), (10, 10)),
    impeller(10),
    line((2, 6), (2, 30), show="User.Heating=0"),
    line((18, 6), (18, 30), show="User.Heating=0"),
    # the coil as its turns cut along both walls
    [circle(x, y, 0.9, kind="line", show="User.Heating=1") for x in (2.2, 17.8) for y in (12, 16, 20, 24, 28)],
    # the nozzles beside the motor reach up to the grid line
    line((5, head_y(20, 40, 5, 5)), (5, 40)), line((15, head_y(20, 40, 5, 15)), (15, 40)),
]
add(Sym(
    "Reactor", "reactor", 20, 50,
    T("Reaktor", "Reactor", "Reactor", "Reattore", "Réacteur"),
    T("Rührreaktor nach ISO 10628: Behälter mit gewölbten Böden, Rührwerk mit Motor und Heizmantel oder Heizschlange; Rührorgan und Beheizung im Kontextmenü.",
      "Stirred reactor to ISO 10628: vessel with dished heads, agitator with motor and a jacket or coil; impeller and heating in the context menu.",
      "Reactor agitado según ISO 10628: recipiente con fondos abombados, agitador con motor y camisa o serpentín; rodete y calentamiento en el menú contextual.",
      "Reattore agitato secondo ISO 10628: recipiente con fondi bombati, agitatore con motore e camicia o serpentino; girante e riscaldamento nel menu contestuale.",
      "Réacteur agité selon l'ISO 10628 : cuve à fonds bombés, agitateur avec moteur et double enveloppe ou serpentin ; mobile et chauffage dans le menu contextuel."),
    T("Reaktor, Reaktionsbehälter, Rührkessel, Rührbehälter, Rührwerk, Heizmantel, ISO 10628",
      "reactor, reaction vessel, stirred tank, agitator, jacket, CSTR, ISO 10628",
      "reactor, recipiente de reacción, tanque agitado, agitador, camisa, ISO 10628",
      "reattore, recipiente di reazione, serbatoio agitato, agitatore, camicia, ISO 10628",
      "réacteur, cuve de réaction, cuve agitée, agitateur, double enveloppe, ISO 10628"),
    TOP_NOZZLES + [(10, 0, "D"), (0, 10, "L"), (20, 10, "R"), (0, 20, "L"), (20, 20, "R"), (0, 30, "L"), (20, 30, "R")],
    reactor_draw, text=(27, 53), choices=[IMPELLER, HEATING],
    comment="Reaktor, Rührbehälter (ISO 10628-2): Behälter 20 x 40 mm mit gewölbten Böden, darauf der Motor (Kreis\n"
            "Ø 8 mm mit M) und die Welle; Rührorgan Blatt, Propeller oder Anker wie das Rührwerk der Maschinen;\n"
            "Beheizung: Heizmantel als zweite Wand innen (wie im Behälter), Heizschlange als Windungen (kleine\n"
            "Kreise) an beiden Wänden, oder ohne.  Stutzen oben neben dem Motor, unten und an den Seiten.\n"
            "Kasten 20 x 50 mm.  Visio: Reaktionsbehälter.",
))

# ---------------------------------------------------------------- autoclave
AGITATED = Choice(
    "Agitator", T("Rührwerk", "Agitator", "Agitador", "Agitatore", "Agitateur"),
    T("Mit oder ohne Rührwerk", "With or without an agitator", "Con o sin agitador", "Con o senza agitatore", "Avec ou sans agitateur"),
    [T("Mit Rührwerk", "With agitator", "Con agitador", "Con agitatore", "Avec agitateur"),
     T("Ohne Rührwerk", "Without agitator", "Sin agitador", "Senza agitatore", "Sans agitateur")],
    0,
)
autoclave_draw = [
    # the vessel up to the flange, the bolted flange, the dished lid
    path([("M", 0, 30), ("L", 0, 5), ("E", 20, 5, 10, 0, 2.0), ("L", 20, 30)], kind="body"),
    rect(0, 30, 20, 33),
    path([("M", 0, 33), ("E", 20, 33, 10, 38, 2.0)], kind="body"),
    line((0, 31.5), (20, 31.5)),
    [line((x, 30), (x, 33)) for x in (3, 7, 13, 17)],
    motor(10, 45, show="User.Agitator=0"),
    line((10, 41), (10, 10), show="User.Agitator=0"),
    line((4, 10), (16, 10), show="User.Agitator=0"),
    line((4, 8), (4, 12), show="User.Agitator=0"),
    line((16, 8), (16, 12), show="User.Agitator=0"),
    line((5, head_y(20, 38, 5, 5)), (5, 40)), line((15, head_y(20, 38, 5, 15)), (15, 40)),
]
AUTOCLAVE = add(Sym(
    "Autoclave", "autoclave", 20, 50,
    T("Autoklav", "Autoclave", "Autoclave", "Autoclave", "Autoclave"),
    T("Autoklav nach ISO 10628: Druckbehälter mit verschraubtem Deckel und Rührwerk; das Rührwerk im Kontextmenü.",
      "Autoclave to ISO 10628: pressure vessel with a bolted lid and an agitator; the agitator in the context menu.",
      "Autoclave según ISO 10628: recipiente a presión con tapa atornillada y agitador; el agitador en el menú contextual.",
      "Autoclave secondo ISO 10628: recipiente a pressione con coperchio imbullonato e agitatore; l'agitatore nel menu contestuale.",
      "Autoclave selon l'ISO 10628 : appareil à pression à couvercle boulonné et agitateur ; l'agitateur dans le menu contextuel."),
    T("Autoklav, Druckbehälter, Rührautoklav, Deckel, Flansch, Rührwerk, ISO 10628",
      "autoclave, pressure vessel, stirred autoclave, lid, flange, agitator, ISO 10628",
      "autoclave, recipiente a presión, tapa, brida, agitador, ISO 10628",
      "autoclave, recipiente a pressione, coperchio, flangia, agitatore, ISO 10628",
      "autoclave, appareil à pression, couvercle, bride, agitateur, ISO 10628"),
    TOP_NOZZLES + [(10, 0, "D"), (0, 10, "L"), (20, 10, "R"), (0, 20, "L"), (20, 20, "R")],
    autoclave_draw, text=(27, 53), choices=[AGITATED],
    comment="Autoklav (ISO 10628-2, Deutung): Druckbehälter 20 x 38 mm, unten gewölbt, oben ein gewölbter Deckel auf\n"
            "dem verschraubten Flanschpaar (Band mit Trennfuge und Schrauben); Rührwerk mit Motor (Kreis Ø 8 mm mit M)\n"
            "und Blattrührer, abschaltbar.  Kasten 20 x 50 mm.  Visio: Autoklav (auch in Geräte – Wärmeübertrager,\n"
            "dort als Kopie mit gleichem NameU).",
))

# ---------------------------------------------------------------- horizontal vessel
HINSIDE = Choice(
    "Inside", T("Einbauten", "Internals", "Elementos internos", "Elementi interni", "Internes"),
    T("Was im Behälter ist: nichts, ein Wehr oder ein Tropfenabscheider", "What is inside: nothing, a weir or a demister",
      "Lo que hay dentro: nada, un vertedero o un separador de gotas", "Cosa c'è dentro: niente, uno stramazzo o un separatore di gocce",
      "Ce qu'il contient : rien, un déversoir ou un dévésiculeur"),
    [T("Ohne", "None", "Ninguno", "Nessuno", "Aucun"),
     T("Wehr", "Weir", "Vertedero", "Stramazzo", "Déversoir"),
     T("Tropfenabscheider", "Demister", "Separador de gotas", "Separatore di gocce", "Dévésiculeur")],
    0,
)
add(Sym(
    "Horizontal vessel", "horizontal_vessel", 40, 20,
    T("Liegender Behälter", "Horizontal vessel", "Recipiente horizontal", "Recipiente orizzontale", "Réservoir horizontal"),
    T("Liegender Behälter mit gewölbten Böden nach ISO 10628; Einbauten (Wehr, Tropfenabscheider) im Kontextmenü; Stutzen an den Enden, oben und unten.",
      "Horizontal vessel with dished heads to ISO 10628; internals (weir, demister) in the context menu; nozzles at the ends, top and bottom.",
      "Recipiente horizontal con fondos abombados según ISO 10628; elementos internos (vertedero, separador de gotas) en el menú contextual; tubuladuras en los extremos, arriba y abajo.",
      "Recipiente orizzontale con fondi bombati secondo ISO 10628; elementi interni (stramazzo, separatore di gocce) nel menu contestuale; bocchelli alle estremità, in alto e in basso.",
      "Réservoir horizontal à fonds bombés selon l'ISO 10628 ; internes (déversoir, dévésiculeur) dans le menu contextuel ; piquages aux extrémités, en haut et en bas."),
    T("liegender Behälter, Trommel, Abscheider, Vorlage, Sammelbehälter, Wehr, Tropfenabscheider, ISO 10628",
      "horizontal vessel, drum, separator, knock-out drum, accumulator, weir, demister, ISO 10628",
      "recipiente horizontal, tambor, separador, acumulador, vertedero, ISO 10628",
      "recipiente orizzontale, separatore, accumulatore, stramazzo, demister, ISO 10628",
      "réservoir horizontal, ballon, séparateur, accumulateur, déversoir, dévésiculeur, ISO 10628"),
    [(0, 10, "L"), (40, 10, "R"), (10, 20, "U"), (20, 20, "U"), (30, 20, "U"), (10, 0, "D"), (20, 0, "D"), (30, 0, "D")],
    [path([("M", 5, 0), ("L", 35, 0), ("E", 35, 20, 40, 10, 0.5), ("L", 5, 20), ("E", 5, 0, 0, 10, 0.5)], kind="body"),
     line((25, 0), (25, 12), show="User.Inside=1"),
     line((26, 13), (34, 13), (34, 18), (26, 18), (26, 13), show="User.Inside=2"),
     line((26, 13), (34, 18), show="User.Inside=2"), line((26, 18), (34, 13), show="User.Inside=2")],
    text="inside", choices=[HINSIDE],
    comment="Liegender Behälter (ISO 10628-2): 40 x 20 mm, gewölbte Böden 5 mm tief; Wehr (senkrechte Linie vor dem\n"
            "unteren rechten Stutzen) oder Tropfenabscheider (Paket mit Kreuz unter dem oberen rechten Stutzen) im\n"
            "Kontextmenü.  Kein eigenes Visio-Shape: in R&I-Fließbildern üblich (Abscheider, Vorlagen).",
))

# ---------------------------------------------------------------- clarifier
add(Sym(
    "Clarifier", "clarifier", 40, 20,
    T("Klärbehälter", "Clarifier", "Clarificador", "Chiarificatore", "Clarificateur"),
    T("Klärbehälter (Absetzbecken, Eindicker) nach ISO 10628: offenes Becken mit geneigtem Boden, Mittelbauwerk und Räumer; Zulauf oben, Überlauf seitlich, Schlamm unten.",
      "Clarifier (settling tank, thickener) to ISO 10628: open basin with a sloping bottom, centre well and scraper; feed at the top, overflow at the side, sludge at the bottom.",
      "Clarificador (decantador, espesador) según ISO 10628: balsa abierta con fondo inclinado, pozo central y rasqueta; alimentación arriba, rebose lateral, lodo abajo.",
      "Chiarificatore (sedimentatore, ispessitore) secondo ISO 10628: vasca aperta con fondo inclinato, pozzetto centrale e raschiatore; alimentazione in alto, sfioro laterale, fango in basso.",
      "Clarificateur (décanteur, épaississeur) selon l'ISO 10628 : bassin ouvert à fond incliné, puits central et racleur ; alimentation en haut, surverse latérale, boues en bas."),
    T("Klärbehälter, Absetzbecken, Klärbecken, Eindicker, Sedimentation, Räumer, ISO 10628",
      "clarifier, settling tank, thickener, sedimentation, scraper, ISO 10628",
      "clarificador, decantador, espesador, sedimentación, rasqueta, ISO 10628",
      "chiarificatore, sedimentatore, ispessitore, sedimentazione, raschiatore, ISO 10628",
      "clarificateur, décanteur, épaississeur, sédimentation, racleur, ISO 10628"),
    [(20, 20, "U"), (40, 15, "R"), (0, 15, "L"), (20, 0, "D")],
    [shell([(0, 20), (0, 8), (15, 3), (15, 0), (25, 0), (25, 3), (40, 8), (40, 20)]),
     line((16, 9), (16, 19)), line((24, 9), (24, 19)), line((20, 20), (20, 12)),
     line((1, 15), (14.5, 15)), line((25.5, 15), (39, 15)), line((30.5, 17.5), (33.5, 17.5), (32, 15), (30.5, 17.5)),
     line((3, 9.6), (16.5, 5.1)), line((23.5, 5.1), (37, 9.6))],
    text=(46, 23),
    comment="Klärbehälter (ISO 10628-2, Deutung): offenes Becken 40 x 20 mm mit 1 mm Wand, Boden zur Schlammtasse\n"
            "in der Mitte geneigt, der Wasserspiegel (mit Dreieck) auf der Höhe der Überläufe (15 mm); Mittelbauwerk (zwei Linien)\n"
            "mit dem Zulauf von oben, Räumerarme über dem Boden.  Visio: Klärbehälter.",
))

# ---------------------------------------------------------------- gas holder
add(Sym(
    "Gas holder", "gas_holder", 30, 30,
    T("Gasbehälter", "Gas holder", "Gasómetro", "Gasometro", "Gazomètre"),
    T("Gasbehälter (Glockengasbehälter, Gasometer) nach ISO 10628: die Glocke im Wasserbecken; Gas unten, Wasser an den Seiten.",
      "Gas holder (bell gasholder, gasometer) to ISO 10628: the bell in the water tank; gas at the bottom, water at the sides.",
      "Gasómetro de campana según ISO 10628: la campana en el depósito de agua; gas abajo, agua a los lados.",
      "Gasometro a campana secondo ISO 10628: la campana nella vasca d'acqua; gas in basso, acqua ai lati.",
      "Gazomètre à cloche selon l'ISO 10628 : la cloche dans la cuve d'eau ; gaz en bas, eau sur les côtés."),
    T("Gasbehälter, Gasometer, Glockengasbehälter, Gasspeicher, Glocke, ISO 10628",
      "gas holder, gasometer, bell gasholder, gas storage, bell, ISO 10628",
      "gasómetro, depósito de gas, campana, almacenamiento de gas, ISO 10628",
      "gasometro, serbatoio di gas, campana, accumulo di gas, ISO 10628",
      "gazomètre, réservoir de gaz, cloche, stockage de gaz, ISO 10628"),
    [(10, 0, "D"), (20, 0, "D"), (0, 10, "L"), (30, 10, "R")],
    [rect(0, 0, 30, 18),
     path([("M", 3, 6), ("L", 3, 24), ("E", 27, 24, 15, 30, 2.0), ("L", 27, 6)], kind="cover")],
    text=(36, 33),
    comment="Gasbehälter (ISO 10628-2, Deutung): Wasserbecken 30 x 18 mm, darin die Glocke 24 mm breit mit gewölbtem\n"
            "Dach (Teil Cover, über dem Becken).  Visio: Gasbehälter.",
))

# ---------------------------------------------------------------- drum
R_DRUM = (15 ** 2 + 1.5 ** 2) / 3.0  # the circle of the bulging side: chord 30 mm, 1.5 mm deep


def drum_x(y):
    return round(20 - R_DRUM + math.sqrt(R_DRUM ** 2 - (y - 15) ** 2), 4)


add(Sym(
    "Drum", "drum", 20, 30,
    T("Fass", "Drum", "Bidón", "Fusto", "Fût"),
    T("Fass nach ISO 10628: bauchig mit zwei Reifen; Spund oben.",
      "Drum (barrel) to ISO 10628: bulging with two hoops; bung at the top.",
      "Bidón (barril) según ISO 10628: abombado con dos aros; tapón arriba.",
      "Fusto (barile) secondo ISO 10628: bombato con due cerchi; tappo in alto.",
      "Fût (tonneau) selon l'ISO 10628 : bombé avec deux cercles ; bonde en haut."),
    T("Fass, Tonne, Fässer, Gebinde, Spundfass, ISO 10628",
      "drum, barrel, keg, container, ISO 10628",
      "bidón, barril, tonel, envase, ISO 10628",
      "fusto, barile, botte, contenitore, ISO 10628",
      "fût, tonneau, baril, emballage, ISO 10628"),
    [(10, 30, "U")],
    [path([("M", 1.5, 0), ("L", 18.5, 0), ("A", 18.5, 30, 20, 15), ("L", 1.5, 30), ("A", 1.5, 0, 0, 15)], kind="body"),
     line((20 - drum_x(10), 10), (drum_x(10), 10)), line((20 - drum_x(20), 20), (drum_x(20), 20))],
    text="right",
    comment="Fass (ISO 10628-2, Deutung): 20 x 30 mm, die Seiten 1,5 mm bauchig (Kreisbögen), zwei Reifen bei\n"
            "einem und zwei Dritteln der Höhe.  Visio: Fass.",
))

# ---------------------------------------------------------------- gas cylinder
_c = (5.0, 20.0)  # the centre of the shoulder (radius 4)


def _sh(deg):
    a = math.radians(deg)
    return (round(_c[0] + 4 * math.cos(a), 4), round(_c[1] + 4 * math.sin(a), 4))


_neck = math.degrees(math.acos(1 / 4))  # where the neck (2 mm wide) leaves the shoulder
add(Sym(
    "Gas cylinder", "gas_cylinder", 10, 30,
    T("Druckgasflasche", "Gas cylinder", "Botella de gas", "Bombola", "Bouteille de gaz"),
    T("Druckgasflasche nach ISO 10628: stehende Flasche mit gewölbter Schulter und Ventil; Anschluss oben.",
      "Gas cylinder to ISO 10628: standing bottle with a rounded shoulder and a valve; connection at the top.",
      "Botella de gas a presión según ISO 10628: botella vertical con hombro redondeado y válvula; conexión arriba.",
      "Bombola di gas compresso secondo ISO 10628: bombola verticale con spalla arrotondata e valvola; attacco in alto.",
      "Bouteille de gaz comprimé selon l'ISO 10628 : bouteille debout à épaule arrondie et robinet ; raccord en haut."),
    T("Druckgasflasche, Gasflasche, Flasche, Druckgas, Stahlflasche, ISO 10628",
      "gas cylinder, gas bottle, compressed gas, cylinder, ISO 10628",
      "botella de gas, cilindro de gas, gas comprimido, ISO 10628",
      "bombola, bombola di gas, gas compresso, ISO 10628",
      "bouteille de gaz, gaz comprimé, bouteille, ISO 10628"),
    [(5, 30, "U")],
    [path([("M", 1, 0), ("L", 9, 0), ("L", 9, 20), ("A", 6, _sh(_neck)[1]) + _sh((0 + _neck) / 2), ("L", 6, 26), ("L", 4, 26),
           ("L", 4, _sh(180 - _neck)[1]), ("A", 1, 20) + _sh((180 - _neck + 180) / 2)], kind="body"),
     ink((3.5, 26), (6.5, 26), (6.5, 28.5), (3.5, 28.5)), line((5, 28.5), (5, 30))],
    text="right",
    comment="Druckgasflasche (ISO 10628-2, Deutung): Flasche 8 x 24 mm mit runder Schulter, Hals 2 mm, Ventil voll\n"
            "(Teil Ink); Kasten 10 x 30 mm, Anschluss oben.  Visio: Gasflasche.",
))

# ---------------------------------------------------------------- bag
add(Sym(
    "Bag", "bag", 20, 20,
    T("Sack", "Bag", "Saco", "Sacco", "Sac"),
    T("Sack nach ISO 10628: gefüllter, oben abgebundener Sack; Öffnung oben.",
      "Bag (sack) to ISO 10628: a filled bag tied at the top; opening at the top.",
      "Saco según ISO 10628: un saco lleno atado arriba; abertura arriba.",
      "Sacco secondo ISO 10628: un sacco pieno legato in alto; apertura in alto.",
      "Sac selon l'ISO 10628 : un sac rempli noué en haut ; ouverture en haut."),
    T("Sack, Beutel, Big Bag, Gebinde, Schüttgut, ISO 10628",
      "bag, sack, big bag, bulk bag, bulk solids, ISO 10628",
      "saco, bolsa, big bag, sólidos a granel, ISO 10628",
      "sacco, big bag, materiale sfuso, ISO 10628",
      "sac, big bag, vrac, produits en vrac, ISO 10628"),
    [(10, 20, "U")],
    [path([("M", 4, 0), ("L", 16, 0), ("A", 15, 13, 18.5, 6), ("L", 11, 16), ("L", 13, 19), ("L", 12, 20), ("L", 10, 18.5),
           ("L", 8, 20), ("L", 7, 19), ("L", 9, 16), ("L", 5, 13), ("A", 4, 0, 1.5, 6)], kind="body"),
     line((8.5, 16), (11.5, 16))],
    text="right",
    comment="Sack (ISO 10628-2, Deutung): bauchiger Sack 20 x 20 mm, oben abgebunden (Hals, Band und zwei Zipfel).\n"
            "Visio: Sack.",
))

# ---------------------------------------------------------------- transport container
add(Sym(
    "Transport container", "transport_container", 30, 20,
    T("Transportbehälter", "Transport container", "Contenedor de transporte", "Contenitore di trasporto", "Conteneur de transport"),
    T("Transportbehälter nach ISO 10628: fahrbarer Behälter mit Deckel; Füllstutzen oben, Auslauf unten.",
      "Transport container to ISO 10628: mobile container with a lid; filling nozzle at the top, outlet at the bottom.",
      "Contenedor de transporte según ISO 10628: recipiente móvil con tapa; boca de llenado arriba, salida abajo.",
      "Contenitore di trasporto secondo ISO 10628: contenitore mobile con coperchio; bocchello di carico in alto, scarico in basso.",
      "Conteneur de transport selon l'ISO 10628 : récipient mobile à couvercle ; piquage de remplissage en haut, vidange en bas."),
    T("Transportbehälter, Container, IBC, fahrbarer Behälter, Mulde, ISO 10628",
      "transport container, container, IBC, mobile container, tote, ISO 10628",
      "contenedor de transporte, contenedor, IBC, recipiente móvil, ISO 10628",
      "contenitore di trasporto, container, IBC, contenitore mobile, ISO 10628",
      "conteneur de transport, conteneur, GRV, récipient mobile, ISO 10628"),
    [(15, 20, "U"), (15, 5, "D")],
    [rect(0, 5, 30, 20), line((0, 17), (30, 17)), circle(6, 2.5, 2.5), circle(24, 2.5, 2.5)],
    text="right",
    comment="Transportbehälter (ISO 10628-2, Deutung): Behälter 30 x 15 mm mit Deckelfuge auf zwei Rädern Ø 5 mm.\n"
            "Visio: Transportbehälter.",
))

# ---------------------------------------------------------------- column tray
STYLE = Choice(
    "Style", T("Darstellung", "Style", "Estilo", "Stile", "Style"),
    T("Durchgezogen oder gestrichelt", "Solid or dashed", "Continuo o discontinuo", "Continuo o tratteggiato", "Plein ou en pointillés"),
    [T("Durchgezogen", "Solid", "Continuo", "Continuo", "Plein"),
     T("Gestrichelt", "Dashed", "Discontinuo", "Tratteggiato", "En pointillés")],
    0,
)
add(Sym(
    "Column tray", "column_tray", 20, 10,
    T("Kolonnenboden", "Column tray", "Plato de columna", "Piatto di colonna", "Plateau de colonne"),
    T("Kolonnenboden nach ISO 10628: eine Linie quer durch die Kolonne, durchgezogen oder gestrichelt; in eine Kolonne setzen.",
      "Column tray to ISO 10628: a line across the column, solid or dashed; put it into a column.",
      "Plato de columna según ISO 10628: una línea a través de la columna, continua o discontinua; colóquelo en una columna.",
      "Piatto di colonna secondo ISO 10628: una linea attraverso la colonna, continua o tratteggiata; mettetelo in una colonna.",
      "Plateau de colonne selon l'ISO 10628 : une ligne en travers de la colonne, pleine ou en pointillés ; placez-le dans une colonne."),
    T("Kolonnenboden, Boden, Glockenboden, Siebboden, Ventilboden, Kolonne, ISO 10628",
      "column tray, tray, plate, bubble cap tray, sieve tray, valve tray, ISO 10628",
      "plato, plato de columna, plato perforado, plato de campanas, ISO 10628",
      "piatto, piatto di colonna, piatto forato, piatto a campanelle, ISO 10628",
      "plateau, plateau de colonne, plateau perforé, plateau à calottes, ISO 10628"),
    [],
    [line((0, 5), (20, 5), show="User.Style=0"), dashed((0, 5), (20, 5), 1.5, 1.0, show="User.Style=1")],
    text="right", choices=[STYLE], objtype=0,
    comment="Kolonnenboden (ISO 10628-2): eine Linie 20 mm in der Mitte eines Kastens 20 x 10 mm (so liegt sie auf dem\n"
            "Raster), durchgezogen oder gestrichelt (Striche als Geometrie).  Ohne Verbindungspunkte: er liegt in der\n"
            "Kolonne.  Visio: Kolonnenboden (gestr.), Kolonnenboden (mass.).",
))

# ---------------------------------------------------------------- liquid level
add(Sym(
    "Liquid level", "liquid_level", 20, 10,
    T("Flüssigkeitsspiegel", "Liquid level", "Nivel de líquido", "Livello del liquido", "Niveau de liquide"),
    T("Flüssigkeitsspiegel: die Oberfläche mit dem Dreieck darauf und zwei Strichen darunter; in einen Behälter setzen.",
      "Liquid level: the surface with the triangle on it and two strokes below; put it into a vessel.",
      "Nivel de líquido: la superficie con el triángulo encima y dos trazos debajo; colóquelo en un recipiente.",
      "Livello del liquido: la superficie con il triangolo sopra e due tratti sotto; mettetelo in un recipiente.",
      "Niveau de liquide : la surface avec le triangle dessus et deux traits dessous ; placez-le dans un réservoir."),
    T("Flüssigkeitsspiegel, Wasseroberfläche, Füllstand, Wasserspiegel, Pegel, ISO 10628",
      "liquid level, water surface, level, water level, ISO 10628",
      "nivel de líquido, superficie del agua, nivel, nivel del agua, ISO 10628",
      "livello del liquido, superficie dell'acqua, livello, pelo libero, ISO 10628",
      "niveau de liquide, surface de l'eau, niveau, plan d'eau, ISO 10628"),
    [],
    [body((7.5, 9), (12.5, 9), (10, 5)), line((0, 5), (20, 5)), line((7, 3.5), (13, 3.5)), line((8.5, 2), (11.5, 2))],
    text="right", objtype=0,
    comment="Flüssigkeitsspiegel: Linie 20 mm auf halber Höhe eines Kastens 20 x 10 mm, darauf das Dreieck (Spitze auf\n"
            "der Linie), darunter zwei kürzere Striche (übliches Zeichen, Deutung).  Ohne Verbindungspunkte.  Visio:\n"
            "Wasseroberfläche.",
))

# ---------------------------------------------------------------- nozzle
FLANGE = Choice(
    "Flange", T("Flansch", "Flange", "Brida", "Flangia", "Bride"),
    T("Glatter Stutzen oder Flanschstutzen", "Plain or flanged nozzle", "Tubuladura lisa o con brida", "Bocchello liscio o flangiato",
      "Piquage lisse ou à bride"),
    None, 0, T("Mit Flansch", "Flanged", "Con brida", "Flangiato", "À bride"),
)
add(Sym(
    "Nozzle", "nozzle", 10, 10,
    T("Stutzen", "Nozzle", "Tubuladura", "Bocchello", "Piquage"),
    T("Stutzen nach ISO 10628: ein kurzes Rohrstück am Behälter, glatt oder mit Flansch; die Leitung klebt am freien Ende.",
      "Nozzle to ISO 10628: a short piece of pipe on the vessel, plain or flanged; the pipe glues to its free end.",
      "Tubuladura según ISO 10628: un tramo corto de tubo en el recipiente, liso o con brida; la tubería se pega al extremo libre.",
      "Bocchello secondo ISO 10628: un breve tratto di tubo sul recipiente, liscio o flangiato; la tubazione si incolla all'estremità libera.",
      "Piquage selon l'ISO 10628 : un court tronçon de tuyau sur le réservoir, lisse ou à bride ; la tuyauterie se colle à l'extrémité libre."),
    T("Stutzen, Flanschstutzen, Zweigarmatur, Geflanschter Zugang, Anschluss, ISO 10628",
      "nozzle, flanged nozzle, branch, connection, outlet, ISO 10628",
      "tubuladura, tubuladura con brida, conexión, boca, ISO 10628",
      "bocchello, bocchello flangiato, attacco, tronchetto, ISO 10628",
      "piquage, tubulure, piquage à bride, raccord, ISO 10628"),
    [(10, 5, "R")],
    [rect(0, 3.5, 10, 6.5, show="User.Flange=0"),
     rect(0, 3.5, 8.5, 6.5, show="User.Flange=1"), rect(8.5, 1.5, 10, 8.5, show="User.Flange=1")],
    text="top", choices=[FLANGE], objtype=0,
    comment="Stutzen (ISO 10628-2, Deutung): Rohrstück 10 x 3 mm, links am Behälter, der Verbindungspunkt am freien\n"
            "Ende; mit Flansch ein Flanschblatt 1,5 x 7 mm am Ende.  Visio: Zweigarmatur, Geflanschter Zugang.",
))

# ---------------------------------------------------------------- manhole
add(Sym(
    "Manhole", "manhole", 10, 10,
    T("Mannloch", "Manhole", "Boca de hombre", "Passo d'uomo", "Trou d'homme"),
    T("Mannloch nach ISO 10628: weiter Stutzen mit Blinddeckel; an die Behälterwand setzen.",
      "Manhole to ISO 10628: a wide nozzle with a blind cover; put it on the vessel wall.",
      "Boca de hombre según ISO 10628: una tubuladura ancha con tapa ciega; colóquela en la pared del recipiente.",
      "Passo d'uomo secondo ISO 10628: un bocchello largo con coperchio cieco; mettetelo sulla parete del recipiente.",
      "Trou d'homme selon l'ISO 10628 : un piquage large à couvercle plein ; placez-le sur la paroi du réservoir."),
    T("Mannloch, Zugriffspunkt, Einstiegsöffnung, Handloch, Blinddeckel, ISO 10628",
      "manhole, access point, manway, handhole, blind cover, ISO 10628",
      "boca de hombre, boca de acceso, registro, tapa ciega, ISO 10628",
      "passo d'uomo, boccaporto, apertura di ispezione, coperchio cieco, ISO 10628",
      "trou d'homme, trou de visite, regard, couvercle plein, ISO 10628"),
    [],
    [rect(0, 2, 6.5, 8), ink((6.5, 0.5), (8, 0.5), (8, 9.5), (6.5, 9.5)), line((8, 3), (9.5, 3), (9.5, 7), (8, 7))],
    text="top", objtype=0,
    comment="Mannloch (ISO 10628-2, Deutung): weiter Stutzen 6,5 x 6 mm, der Blinddeckel voll (Teil Ink) mit Griff.\n"
            "Ohne Verbindungspunkte: es sitzt auf der Behälterwand.  Visio: Zugriffspunkt.",
))

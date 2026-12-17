# sym_heat.py -- (JD38) the masters of "Geräte – Wärmeübertrager" (stencils/pid_heat, SH-087) for
# make_pid.py, first part (probe sheet): heat exchangers and cooling towers after ISO 10628-2, drawn
# anew.  Two streams: the one through the tubes (left to right), the other one through the shell
# (top and bottom).

from make_pid import T, Sym, Choice, line, body, circle, rect, path, ink

SYMBOLS = []
CAT = "Process;Equipment;Heat exchanger"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def turning_coil(show=None):
    """the coil from the left to the top: in at (0, 10), the zigzag of the general symbol to the
    middle, its last stroke going on straight up and out at (10, 20)"""
    return line((0, 10), (3, 10), (5, 15), (7.5, 5), (10, 10), (10, 20), show=show)


FLOW = Choice(
    "Flow", T("Fließlinien", "Flow lines", "Líneas de flujo", "Linee di flusso", "Lignes d'écoulement"),
    T("Die Fließlinien der beiden Ströme kreuzen sich (Rohrschlange von links nach rechts) oder nicht (von links nach oben)",
      "The flow lines of the two streams cross (coil from left to right) or not (from left to top)",
      "Las líneas de flujo de las dos corrientes se cruzan (serpentín de izquierda a derecha) o no (de izquierda a arriba)",
      "Le linee di flusso delle due correnti si incrociano (serpentina da sinistra a destra) o no (da sinistra verso l'alto)",
      "Les lignes d'écoulement des deux fluides se croisent (serpentin de gauche à droite) ou non (de gauche vers le haut)"),
    [T("Gekreuzt", "Crossing", "Cruzadas", "Incrociate", "Croisées"),
     T("Nicht gekreuzt", "Not crossing", "Sin cruce", "Non incrociate", "Non croisées")],
    0,
)
add(Sym(
    "Heat exchanger", "heat_exchanger", 20, 20,
    T("Wärmeübertrager", "Heat exchanger", "Intercambiador de calor", "Scambiatore di calore", "Échangeur de chaleur"),
    T("Wärmeübertrager allgemein nach ISO 10628: ein Kreis, durch den die Rohrschlange läuft; Fließlinien gekreuzt (links-rechts und oben-unten) oder nicht gekreuzt.",
      "Heat exchanger, general, to ISO 10628: a circle with the coil running through it; flow lines crossing (left-right and top-bottom) or not crossing.",
      "Intercambiador de calor general según ISO 10628: un círculo atravesado por el serpentín; líneas de flujo cruzadas (izquierda-derecha y arriba-abajo) o sin cruce.",
      "Scambiatore di calore generico secondo ISO 10628: un cerchio attraversato dalla serpentina; linee di flusso incrociate (sinistra-destra e alto-basso) o non incrociate.",
      "Échangeur de chaleur général selon l'ISO 10628 : un cercle traversé par le serpentin ; lignes d'écoulement croisées (gauche-droite et haut-bas) ou non croisées."),
    T("Wärmeübertrager, Wärmetauscher, Kühler, Erhitzer, Rohrschlange, Kreuzstrom, ISO 10628",
      "heat exchanger, cooler, heater, coil, crossing flow lines, ISO 10628",
      "intercambiador de calor, enfriador, calentador, serpentín, ISO 10628",
      "scambiatore di calore, refrigerante, riscaldatore, serpentina, ISO 10628",
      "échangeur de chaleur, refroidisseur, réchauffeur, serpentin, ISO 10628"),
    [(0, 10, "L"), (20, 10, "R"), (10, 20, "U"), (10, 0, "D")],
    [circle(10, 10, 10), line((0, 10), (4, 10), (6.5, 15), (10, 5), (13.5, 15), (16, 10), (20, 10), show="User.Flow=0"),
     turning_coil(show="User.Flow=1")],
    text=(24, 22), choices=[FLOW],
    comment="Wärmeübertrager allgemein (ISO 10628-2): Kreis Ø 20 mm mit Zickzack-Rohrschlange von links nach rechts\n"
            "(Fließlinien gekreuzt: der andere Strom oben-unten); nicht gekreuzt: die Rohrschlange von links nach oben,\n"
            "der andere Strom unten-rechts (Deutung).  Visio: Wärmetauscher 1/2.",
))

TUBES = Choice(
    "Kind", T("Bauart", "Kind", "Tipo", "Tipo", "Type"),
    T("Gerade Rohre zwischen festen Rohrböden (Haube an jedem Ende) oder U-Rohre (beide Rohrstutzen an der Vorkammer links)",
      "Straight tubes between fixed tube sheets (a head at each end) or U-tubes (both tube nozzles on the channel on the left)",
      "Tubos rectos entre placas fijas (un cabezal en cada extremo) o tubos en U (ambas tubuladuras en el canal de la izquierda)",
      "Tubi diritti tra piastre fisse (una testata a ogni estremità) o tubi a U (entrambi i bocchelli sulla testata a sinistra)",
      "Tubes droits entre plaques fixes (une boîte à chaque extrémité) ou tubes en U (les deux piquages sur la boîte de gauche)"),
    [T("Feste Rohrböden", "Fixed tube sheets", "Placas fijas", "Piastre fisse", "Plaques fixes"),
     T("U-Rohre", "U-tubes", "Tubos en U", "Tubi a U", "Tubes en U")],
    0,
)
add(Sym(
    "Shell and tube heat exchanger", "shell_tube_exchanger", 40, 20,
    T("Rohrbündel-Wärmeübertrager", "Shell and tube heat exchanger", "Intercambiador de carcasa y tubos", "Scambiatore a fascio tubiero",
      "Échangeur à faisceau tubulaire"),
    T("Rohrbündel-Wärmeübertrager nach ISO 10628: Mantel mit Rohrböden und Rohren, gerade oder als U-Rohre; Rohrseite links und rechts (U-Rohre: links), Mantelseite oben und unten.",
      "Shell and tube heat exchanger to ISO 10628: shell with tube sheets and tubes, straight or U-tubes; tube side left and right (U-tubes: left), shell side top and bottom.",
      "Intercambiador de carcasa y tubos según ISO 10628: carcasa con placas tubulares y tubos, rectos o en U; lado de tubos a izquierda y derecha (en U: izquierda), lado de carcasa arriba y abajo.",
      "Scambiatore a fascio tubiero secondo ISO 10628: mantello con piastre tubiere e tubi, diritti o a U; lato tubi a sinistra e a destra (a U: sinistra), lato mantello in alto e in basso.",
      "Échangeur à faisceau tubulaire selon l'ISO 10628 : calandre avec plaques tubulaires et tubes, droits ou en U ; côté tubes à gauche et à droite (en U : à gauche), côté calandre en haut et en bas."),
    T("Rohrbündel, Rohrbündelwärmeübertrager, Röhren-WA, U-Rohr, Mantel, Rohre, ISO 10628",
      "shell and tube, tube bundle, U-tube, shell, tubes, heat exchanger, ISO 10628",
      "carcasa y tubos, haz tubular, tubos en U, intercambiador, ISO 10628",
      "fascio tubiero, mantello, tubi a U, scambiatore, ISO 10628",
      "faisceau tubulaire, calandre, tubes en U, échangeur, ISO 10628"),
    # the tube nozzles follow the kind: U-tubes have both on the channel on the left
    [("raw", "0", "IF(User.Kind=1,Height*0.25,Height*0.5)", 1, 0),
     ("raw", "IF(User.Kind=1,0,Width)", "IF(User.Kind=1,Height*0.75,Height*0.5)", "IF(User.Kind=1,1,-1)", 0),
     (10, 20, "U"), (30, 0, "D")],
    [rect(5, 2.5, 35, 17.5, show="User.Kind=0"), rect(0, 5, 5, 15, show="User.Kind=0"), rect(35, 5, 40, 15, show="User.Kind=0"),
     path([("M", 5, 2.5), ("L", 32.5, 2.5), ("E", 32.5, 17.5, 40, 10, 1.0), ("L", 5, 17.5)], kind="body", show="User.Kind=1"),
     rect(0, 2.5, 5, 17.5, show="User.Kind=1"),
     line((5, 7.5), (35, 7.5), show="User.Kind=0"), line((5, 12.5), (35, 12.5), show="User.Kind=0"),
     line((10, 17.5), (10, 20)), line((30, 2.5), (30, 0)),
     line((0, 10), (5, 10), show="User.Kind=1"),
     line((5, 7.5), (27.5, 7.5), show="User.Kind=1"), line((5, 12.5), (27.5, 12.5), show="User.Kind=1"),
     path([("M", 27.5, 12.5), ("A", 27.5, 7.5, 30, 10)], show="User.Kind=1")],
    text="top", choices=[TUBES],
    comment="Rohrbündel-Wärmeübertrager (ISO 10628-2): Mantel 30 x 15 mm zwischen zwei Hauben, zwei Rohre;\n"
            "Mantelstutzen oben links und unten rechts (Deutung).  Variante U-Rohre: Vorkammer links mit Trennblech\n"
            "und beiden Rohrstutzen (bei 5 und 15 mm), der Mantel rechts gewölbt.  Visio: Röhren-WA, Rohrbündel 1/2.",
))

add(Sym(
    "Plate heat exchanger", "plate_exchanger", 20, 30,
    T("Plattenwärmeübertrager", "Plate heat exchanger", "Intercambiador de placas", "Scambiatore a piastre", "Échangeur à plaques"),
    T("Plattenwärmeübertrager nach ISO 10628: ein Kasten mit den Platten; vier Stutzen an den Ecken.",
      "Plate heat exchanger to ISO 10628: a box with the plates; four nozzles at the corners.",
      "Intercambiador de placas según ISO 10628: una caja con las placas; cuatro tubuladuras en las esquinas.",
      "Scambiatore a piastre secondo ISO 10628: una scatola con le piastre; quattro bocchelli agli angoli.",
      "Échangeur à plaques selon l'ISO 10628 : un boîtier avec les plaques ; quatre piquages aux coins."),
    T("Plattenwärmeübertrager, Plattenwärmetauscher, Platten-WA, Platten, ISO 10628",
      "plate heat exchanger, plate exchanger, plates, ISO 10628",
      "intercambiador de placas, placas, ISO 10628", "scambiatore a piastre, piastre, ISO 10628",
      "échangeur à plaques, plaques, ISO 10628"),
    [(0, 25, "L"), (20, 25, "R"), (0, 5, "L"), (20, 5, "R")],
    [rect(0, 0, 20, 30)] + [line((x, 2), (x, 28)) for x in (4, 7, 10, 13, 16)],
    text=(26, 33),
    comment="Plattenwärmeübertrager (ISO 10628-2): Kasten 20 x 30 mm mit fünf Platten (Deutung).  Visio: Platten-WA.",
))

DRAFT = Choice(
    "Kind", T("Bauart", "Kind", "Tipo", "Tipo", "Type"),
    T("Naturzug (eingeschnürter Turm), Ventilator oben (saugend) oder Ventilator unten (drückend)",
      "Natural draft (waisted tower), fan at the top (induced draft) or fan at the bottom (forced draft)",
      "Tiro natural (torre estrechada), ventilador arriba (tiro inducido) o ventilador abajo (tiro forzado)",
      "Tiraggio naturale (torre strozzata), ventilatore in alto (tiraggio indotto) o in basso (tiraggio forzato)",
      "Tirage naturel (tour étranglée), ventilateur en haut (tirage induit) ou en bas (tirage forcé)"),
    [T("Naturzug", "Natural draft", "Tiro natural", "Tiraggio naturale", "Tirage naturel"),
     T("Ventilator oben", "Induced draft", "Tiro inducido", "Tiraggio indotto", "Tirage induit"),
     T("Ventilator unten", "Forced draft", "Tiro forzado", "Tiraggio forzato", "Tirage forcé")],
    0,
)


def fan(cx, cy, r, show=None):
    """the fan of ISO 10628-2 as in Pumpen und Verdichter (a circle with two blades meeting in its
    middle), tinted over the casing (part Cover)"""
    a, b = 0.4 * r, 0.6 * r
    return [circle(cx, cy, r, kind="cover", show=show),
            ink((cx, cy), (cx - a, cy + b), (cx + a, cy + b), show=show),
            ink((cx, cy), (cx - a, cy - b), (cx + a, cy - b), show=show)]


def packing(y0, y1, show):
    return [line((0, y0), (30, y0), show=show), line((0, y1), (30, y1), show=show),
            line((0, y0), (30, y1), show=show), line((0, y1), (30, y0), show=show)]


add(Sym(
    "Cooling tower", "cooling_tower", 30, 40,
    T("Kühlturm", "Cooling tower", "Torre de refrigeración", "Torre di raffreddamento", "Tour de refroidissement"),
    T("Kühlturm nach ISO 10628: der eingeschnürte Naturzugturm oder ein Zellenkühler mit Ventilator oben oder unten; Wasser oben herein, unten heraus.",
      "Cooling tower to ISO 10628: the waisted natural draft tower or a mechanical draft cell with the fan at the top or bottom; water in at the top, out at the bottom.",
      "Torre de refrigeración según ISO 10628: la torre de tiro natural estrechada o una celda de tiro mecánico con ventilador arriba o abajo; agua por arriba, salida por abajo.",
      "Torre di raffreddamento secondo ISO 10628: la torre a tiraggio naturale strozzata o una cella a tiraggio meccanico con ventilatore in alto o in basso; acqua in alto, uscita in basso.",
      "Tour de refroidissement selon l'ISO 10628 : la tour à tirage naturel étranglée ou une cellule à tirage mécanique avec ventilateur en haut ou en bas ; eau en haut, sortie en bas."),
    T("Kühlturm, Rückkühlwerk, Nasskühlturm, Naturzug, Zellenkühler, Kühlwasser, ISO 10628",
      "cooling tower, wet cooling tower, natural draft, induced draft, forced draft, cooling water, ISO 10628",
      "torre de refrigeración, tiro natural, tiro inducido, tiro forzado, agua de refrigeración, ISO 10628",
      "torre di raffreddamento, tiraggio naturale, tiraggio indotto, tiraggio forzato, acqua di raffreddamento, ISO 10628",
      "tour de refroidissement, aéroréfrigérant, tirage naturel, tirage induit, tirage forcé, ISO 10628"),
    # the water nozzles sit on the waist of the natural draft tower, on the casing walls of the others
    [("raw", "IF(User.Kind=0,Width*(1/3),0)", "Height*0.625", 1, 0), ("raw", "IF(User.Kind=0,Width*(2/3),Width)", "Height*0.625", -1, 0),
     (15, 0, "D"), (15, 40, "U")],
    [body((0, 0), (30, 0), (20, 25), (25, 40), (5, 40), (10, 25), show="User.Kind=0"), line((5, 8), (25, 8), show="User.Kind=0"),
     # induced draft: the casing, the fan stack on top with the fan
     rect(0, 0, 30, 30, show="User.Kind=1"), rect(7.5, 30, 22.5, 40, show="User.Kind=1"), fan(15, 35, 4, show="User.Kind=1"),
     packing(10, 20, "User.Kind=1"), line((0, 4), (30, 4), show="User.Kind=1"),
     # forced draft: the casing with the fan at the bottom, the outlet on top
     rect(0, 0, 30, 35, show="User.Kind=2"), rect(10, 35, 20, 40, show="User.Kind=2"), fan(15, 7, 4, show="User.Kind=2"),
     packing(15, 25, "User.Kind=2")],
    text=(31, 42), choices=[DRAFT],
    comment="Kühlturm (ISO 10628-2): eingeschnürter Umriss 30 x 40 mm mit der Wasserlinie unten (Deutung).  Varianten\n"
            "(Deutung): Ventilator oben (saugend): Zelle 30 x 30 mm mit Rieseleinbauten (Kreuz) und Kamin 15 mm mit\n"
            "dem Ventilator (Kreis Ø 8 mm, zwei Flügel); Ventilator unten (drückend): Zelle 30 x 35 mm, der Ventilator\n"
            "unten, Austritt 10 mm oben.  Die Wasserstutzen wandern auf die Zellenwand.  Visio: Kühlturm (Naturzug),\n"
            "Kühlturm 1, Kühlturm 2.",
))

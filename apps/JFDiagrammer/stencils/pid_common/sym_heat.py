# sym_heat.py -- (JD38) the masters of "Geräte – Wärmeübertrager" (stencils/pid_heat, SH-087) for
# make_pid.py, first part (probe sheet): heat exchangers and cooling towers after ISO 10628-2, drawn
# anew.  Two streams: the one through the tubes (left to right), the other one through the shell
# (top and bottom).

from make_pid import T, Sym, Choice, line, body, circle, rect

SYMBOLS = []
CAT = "Process;Equipment;Heat exchanger"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


add(Sym(
    "Heat exchanger", "heat_exchanger", 20, 20,
    T("Wärmeübertrager", "Heat exchanger", "Intercambiador de calor", "Scambiatore di calore", "Échangeur de chaleur"),
    T("Wärmeübertrager allgemein nach ISO 10628: ein Kreis, durch den die Rohrschlange läuft; ein Strom links und rechts, der andere oben und unten.",
      "Heat exchanger, general, to ISO 10628: a circle with the coil running through it; one stream left and right, the other top and bottom.",
      "Intercambiador de calor general según ISO 10628: un círculo atravesado por el serpentín; un flujo a izquierda y derecha, el otro arriba y abajo.",
      "Scambiatore di calore generico secondo ISO 10628: un cerchio attraversato dalla serpentina; un flusso a sinistra e a destra, l'altro in alto e in basso.",
      "Échangeur de chaleur général selon l'ISO 10628 : un cercle traversé par le serpentin ; un fluide à gauche et à droite, l'autre en haut et en bas."),
    T("Wärmeübertrager, Wärmetauscher, Kühler, Erhitzer, Rohrschlange, ISO 10628",
      "heat exchanger, cooler, heater, coil, ISO 10628",
      "intercambiador de calor, enfriador, calentador, serpentín, ISO 10628",
      "scambiatore di calore, refrigerante, riscaldatore, serpentina, ISO 10628",
      "échangeur de chaleur, refroidisseur, réchauffeur, serpentin, ISO 10628"),
    [(0, 10, "L"), (20, 10, "R"), (10, 20, "U"), (10, 0, "D")],
    [circle(10, 10, 10), line((0, 10), (4, 10), (6.5, 15), (10, 5), (13.5, 15), (16, 10), (20, 10))],
    text=(24, 22),
    comment="Wärmeübertrager allgemein (ISO 10628-2): Kreis Ø 20 mm mit Zickzack-Rohrschlange von links nach rechts\n"
            "(Deutung).  Visio: Wärmetauscher 1/2.",
))

add(Sym(
    "Shell and tube heat exchanger", "shell_tube_exchanger", 40, 20,
    T("Rohrbündel-Wärmeübertrager", "Shell and tube heat exchanger", "Intercambiador de carcasa y tubos", "Scambiatore a fascio tubiero",
      "Échangeur à faisceau tubulaire"),
    T("Rohrbündel-Wärmeübertrager nach ISO 10628: Mantel mit Rohrböden und Rohren; Rohrseite links und rechts, Mantelseite oben und unten.",
      "Shell and tube heat exchanger to ISO 10628: shell with tube sheets and tubes; tube side left and right, shell side top and bottom.",
      "Intercambiador de carcasa y tubos según ISO 10628: carcasa con placas tubulares y tubos; lado de tubos a izquierda y derecha, lado de carcasa arriba y abajo.",
      "Scambiatore a fascio tubiero secondo ISO 10628: mantello con piastre tubiere e tubi; lato tubi a sinistra e a destra, lato mantello in alto e in basso.",
      "Échangeur à faisceau tubulaire selon l'ISO 10628 : calandre avec plaques tubulaires et tubes ; côté tubes à gauche et à droite, côté calandre en haut et en bas."),
    T("Rohrbündel, Rohrbündelwärmeübertrager, Mantel, Rohre, Röhrenwärmetauscher, ISO 10628",
      "shell and tube, tube bundle, shell, tubes, heat exchanger, ISO 10628",
      "carcasa y tubos, haz tubular, intercambiador, ISO 10628",
      "fascio tubiero, mantello, tubi, scambiatore, ISO 10628",
      "faisceau tubulaire, calandre, tubes, échangeur, ISO 10628"),
    [(0, 10, "L"), (40, 10, "R"), (10, 20, "U"), (30, 0, "D")],
    [rect(5, 2.5, 35, 17.5), rect(0, 5, 5, 15), rect(35, 5, 40, 15),
     line((5, 7.5), (35, 7.5)), line((5, 12.5), (35, 12.5)), line((10, 17.5), (10, 20)), line((30, 2.5), (30, 0))],
    text="top",
    comment="Rohrbündel-Wärmeübertrager (ISO 10628-2): Mantel 30 x 15 mm zwischen zwei Hauben, zwei Rohre;\n"
            "Mantelstutzen oben links und unten rechts (Deutung).  Visio: Röhren-WA, Rohrbündel 1/2.",
))

add(Sym(
    "Plate heat exchanger", "plate_exchanger", 20, 30,
    T("Plattenwärmeübertrager", "Plate heat exchanger", "Intercambiador de placas", "Scambiatore a piastre", "Échangeur à plaques"),
    T("Plattenwärmeübertrager nach ISO 10628: ein Kasten mit den Platten; vier Stutzen an den Ecken.",
      "Plate heat exchanger to ISO 10628: a box with the plates; four nozzles at the corners.",
      "Intercambiador de placas según ISO 10628: una caja con las placas; cuatro tubuladuras en las esquinas.",
      "Scambiatore a piastre secondo ISO 10628: una scatola con le piastre; quattro bocchelli agli angoli.",
      "Échangeur à plaques selon l'ISO 10628 : un boîtier avec les plaques ; quatre piquages aux coins."),
    T("Plattenwärmeübertrager, Plattenwärmetauscher, Platten, ISO 10628",
      "plate heat exchanger, plate exchanger, plates, ISO 10628",
      "intercambiador de placas, placas, ISO 10628", "scambiatore a piastre, piastre, ISO 10628",
      "échangeur à plaques, plaques, ISO 10628"),
    [(0, 25, "L"), (20, 25, "R"), (0, 5, "L"), (20, 5, "R")],
    [rect(0, 0, 20, 30)] + [line((x, 2), (x, 28)) for x in (4, 7, 10, 13, 16)],
    text=(26, 33),
    comment="Plattenwärmeübertrager (ISO 10628-2): Kasten 20 x 30 mm mit fünf Platten (Deutung).  Visio: Platten-WA.",
))

add(Sym(
    "Cooling tower", "cooling_tower", 30, 40,
    T("Kühlturm", "Cooling tower", "Torre de refrigeración", "Torre di raffreddamento", "Tour de refroidissement"),
    T("Kühlturm nach ISO 10628: der eingeschnürte Turm; Wasser oben herein, unten heraus.",
      "Cooling tower to ISO 10628: the waisted tower; water in at the top, out at the bottom.",
      "Torre de refrigeración según ISO 10628: la torre estrechada; agua por arriba, salida por abajo.",
      "Torre di raffreddamento secondo ISO 10628: la torre strozzata; acqua in alto, uscita in basso.",
      "Tour de refroidissement selon l'ISO 10628 : la tour étranglée ; eau en haut, sortie en bas."),
    T("Kühlturm, Rückkühlwerk, Nasskühlturm, Kühlwasser, ISO 10628",
      "cooling tower, wet cooling tower, cooling water, ISO 10628",
      "torre de refrigeración, agua de refrigeración, ISO 10628",
      "torre di raffreddamento, acqua di raffreddamento, ISO 10628",
      "tour de refroidissement, aéroréfrigérant, eau de refroidissement, ISO 10628"),
    [(10, 25, "L"), (20, 25, "R"), (15, 0, "D"), (15, 40, "U")],
    [body((0, 0), (30, 0), (20, 25), (25, 40), (5, 40), (10, 25)), line((5, 8), (25, 8))],
    text=(31, 42),
    comment="Kühlturm (ISO 10628-2): eingeschnürter Umriss 30 x 40 mm mit der Wasserlinie unten (Deutung).\n"
            "Visio: Kühlturm 1/2, Kühlturm.",
))

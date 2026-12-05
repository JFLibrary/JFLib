# sym_pipes.py -- (JD38) the masters of "Rohrleitungen" (stencils/pid_pipes, SH-090) for make_pid.py:
# pipes as dynamic connectors after ISO 10628-2.  The main line is drawn 2 pt (ISO 128: twice the
# secondary line), the secondary line in the design's weight (1 pt in NetLab); the flow arrow is a
# line end (a filled triangle, Visio's 4) chosen in the context menu: none, at the end, at the
# start.  Visio's six masters (Hauptleitung, Hauptleitung R / L, Nebenleitung, Nebenleitung R / L)
# are the two lines with their flow arrow.  Valves split them (ShapeSplittable), their ends glue to
# the nozzles of the equipment.

from make_pid import T, Sym, Choice, Data

SYMBOLS = []
CAT = "Process;Pipe"

FLOW = Choice(
    "Flow", T("Fließrichtung", "Flow direction", "Sentido del flujo", "Direzione del flusso", "Sens d'écoulement"),
    T("Der Pfeil der Fließrichtung: ohne, am Ende oder am Anfang der Leitung",
      "The flow arrow: none, at the end or at the start of the line",
      "La flecha del flujo: ninguna, al final o al principio de la línea",
      "La freccia del flusso: nessuna, alla fine o all'inizio della linea",
      "La flèche d'écoulement : aucune, à la fin ou au début de la ligne"),
    [T("Ohne Pfeil", "No arrow", "Sin flecha", "Senza freccia", "Sans flèche"),
     T("Pfeil am Ende", "Arrow at the end", "Flecha al final", "Freccia alla fine", "Flèche à la fin"),
     T("Pfeil am Anfang", "Arrow at the start", "Flecha al principio", "Freccia all'inizio", "Flèche au début")],
    1,
)

DATA = [
    Data("Description", T("Beschreibung", "Description", "Descripción", "Descrizione", "Description"),
         T("Was die Leitung führt", "What the line carries", "Lo que lleva la línea", "Cosa trasporta la linea", "Ce que la ligne transporte")),
    Data("LineSize", T("Nennweite", "Line size", "Diámetro nominal", "Diametro nominale", "Diamètre nominal"),
         T("Nennweite der Leitung (DN)", "The line's nominal size (DN)", "Diámetro nominal de la línea (DN)",
           "Diametro nominale della linea (DN)", "Diamètre nominal de la ligne (DN)")),
    Data("Material", T("Werkstoff", "Material", "Material", "Materiale", "Matériau"),
         T("Werkstoff der Leitung", "The line's material", "Material de la línea", "Materiale della linea", "Matériau de la ligne")),
]

ARROWS = ["BeginArrow = IF(User.Flow=2,4,0)", "EndArrow = IF(User.Flow=1,4,0)", "BeginArrowSize = 2", "EndArrowSize = 2"]

SYMBOLS.append(Sym(
    "Major pipeline", "major_pipeline", 0, 0,
    T("Hauptleitung", "Major pipeline", "Tubería principal", "Tubazione principale", "Tuyauterie principale"),
    T("Hauptleitung nach ISO 10628: eine breite Rohrleitung als Verbinder; kleben Sie die Enden an die Stutzen, Armaturen setzen sich hinein.",
      "Major pipeline to ISO 10628: a wide pipe as a connector; glue its ends to the nozzles, valves sit in it.",
      "Tubería principal según ISO 10628: una tubería ancha como conector; pegue sus extremos a las tubuladuras, las válvulas se insertan en ella.",
      "Tubazione principale secondo ISO 10628: un tubo largo come connettore; incollane le estremità ai bocchelli, le valvole vi si inseriscono.",
      "Tuyauterie principale selon l'ISO 10628 : un tuyau large comme connecteur ; collez ses extrémités aux piquages, les robinets s'y insèrent."),
    T("Hauptleitung, Rohrleitung, Leitung, Rohr, Hauptfluss, Fließrichtung, ISO 10628",
      "major pipeline, pipeline, pipe, line, main flow, flow direction, ISO 10628",
      "tubería principal, tubería, tubo, línea, flujo principal, sentido del flujo, ISO 10628",
      "tubazione principale, tubazione, tubo, linea, flusso principale, direzione del flusso, ISO 10628",
      "tuyauterie principale, tuyauterie, tuyau, ligne, flux principal, sens d'écoulement, ISO 10628"),
    [], [], kind="pipe", choices=[FLOW], data=DATA, categories=CAT,
    extra_shape=["# Hauptleitung doppelt so breit wie die Nebenleitung (ISO 128: 0,7 zu 0,35 mm), begründete Ausnahme",
                 "LineWeight = 2 pt"] + ARROWS,
    comment="Hauptleitung (ISO 10628-2): dynamischer Verbinder, 2 pt breit (begründete Ausnahme: die Norm\n"
            "unterscheidet Haupt- und Nebenleitungen in der Breite); Fließrichtung als Linienende (Kontextmenü),\n"
            "voreingestellt am Ende.  Deckt Visios Hauptleitung, Hauptleitung R und Hauptleitung L ab.",
))

SYMBOLS.append(Sym(
    "Minor pipeline", "minor_pipeline", 0, 0,
    T("Nebenleitung", "Minor pipeline", "Tubería secundaria", "Tubazione secondaria", "Tuyauterie secondaire"),
    T("Nebenleitung nach ISO 10628: eine schmale Rohrleitung als Verbinder; kleben Sie die Enden an die Stutzen, Armaturen setzen sich hinein.",
      "Minor pipeline to ISO 10628: a narrow pipe as a connector; glue its ends to the nozzles, valves sit in it.",
      "Tubería secundaria según ISO 10628: una tubería estrecha como conector; pegue sus extremos a las tubuladuras, las válvulas se insertan en ella.",
      "Tubazione secondaria secondo ISO 10628: un tubo sottile come connettore; incollane le estremità ai bocchelli, le valvole vi si inseriscono.",
      "Tuyauterie secondaire selon l'ISO 10628 : un tuyau fin comme connecteur ; collez ses extrémités aux piquages, les robinets s'y insèrent."),
    T("Nebenleitung, Rohrleitung, Leitung, Rohr, Nebenfluss, Fließrichtung, ISO 10628",
      "minor pipeline, pipeline, pipe, line, secondary flow, flow direction, ISO 10628",
      "tubería secundaria, tubería, tubo, línea, flujo secundario, sentido del flujo, ISO 10628",
      "tubazione secondaria, tubazione, tubo, linea, flusso secondario, direzione del flusso, ISO 10628",
      "tuyauterie secondaire, tuyauterie, tuyau, ligne, flux secondaire, sens d'écoulement, ISO 10628"),
    [], [], kind="pipe", choices=[FLOW], data=DATA, categories=CAT, extra_shape=ARROWS,
    comment="Nebenleitung (ISO 10628-2): dynamischer Verbinder in der Linienbreite des Designs; Fließrichtung\n"
            "als Linienende (Kontextmenü), voreingestellt am Ende.  Deckt Visios Nebenleitung, Nebenleitung R\n"
            "und Nebenleitung L ab.",
))

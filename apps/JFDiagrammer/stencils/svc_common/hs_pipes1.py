# hs_pipes1.py -- (JD44) the masters of "Rohre und Ventile – Rohre 1" (stencils/piping_pipes1, SH-201)
# for make_services.py, first part (probe sheet): the building's pipe with its medium (pipes.py),
# crossings and junctions after ISO 6412-1 as symbols the pipes glue to, pipe supports after ISO 6412-3
# that sit in the pipe they are dropped on (the pipe runs through them).  Grid and look as JD38's
# symbols: a box of 10 mm, the pipe in its middle, connection points 1 (left) and 2 (right) on it.

from make_pid import T, Sym, line, ink, circle, rect, path
import pipes

SYMBOLS = []
CAT = "Building;Pipe"

SYMBOLS.append(pipes.pipe(
    "Building pipe", "pipe",
    T("Rohrleitung", "Pipe", "Tubería", "Tubazione", "Tuyauterie"),
    T("Rohrleitung als Verbinder: das Medium (Trinkwasser, Heizung, Abwasser, Gas) setzt Farbe, Linienart und Kürzel; Armaturen setzen sich hinein.",
      "Pipe as a connector: the medium (drinking water, heating, waste water, gas) sets colour, line type and code; valves sit in it.",
      "Tubería como conector: el fluido (agua, calefacción, aguas residuales, gas) fija color, tipo de línea y código; las válvulas se insertan en ella.",
      "Tubazione come connettore: il fluido (acqua, riscaldamento, scarico, gas) imposta colore, tipo di linea e codice; le valvole vi si inseriscono.",
      "Tuyauterie comme connecteur : le fluide (eau, chauffage, eaux usées, gaz) fixe couleur, type de ligne et code ; les robinets s'y insèrent."),
    T("Rohrleitung, Leitung, Rohr, Trinkwasser, PWC, PWH, Heizung, Abwasser, Gas, DIN 1988, DIN 1986",
      "pipe, pipeline, line, drinking water, PWC, PWH, heating, waste water, gas",
      "tubería, tubo, agua, calefacción, aguas residuales, gas", "tubazione, tubo, acqua, riscaldamento, scarico, gas",
      "tuyauterie, tuyau, eau, chauffage, eaux usées, gaz"),
    "Rohrleitung (SH-201, JD44): JD38s Verbinder mit dem Medium (Farbe, Linienart, Kürzel und Nennweite als Text).\n"
    "Visio: die Leitungen von Rohre 1 ohne eigene Art.",
))

THROUGH = [(0, 5, "L"), (10, 5, "R")]
PIPE = line((0, 5), (10, 5))


def inline(nameu, file, names, desc, keywords, draw, comment):
    SYMBOLS.append(Sym(nameu, file, 10, 10, names, desc, keywords, THROUGH, [PIPE] + draw, text="top", kind="inline", categories=CAT,
                       comment=comment))


SIT = T(" Setzt sich in die Leitung, auf die es fällt.", " Sits in the pipe it is dropped on.", " Se inserta en la tubería sobre la que cae.",
        " Si inserisce nella tubazione su cui cade.", " S'insère dans la tuyauterie sur laquelle il tombe.")


def d(de, en, es, it, fr):
    return {l: t + SIT[l] for l, t in zip(("de", "en", "es", "it", "fr"), (de, en, es, it, fr))}


inline("Pipe anchor", "anchor",
       T("Festpunkt", "Anchor", "Punto fijo", "Punto fisso", "Point fixe"),
       d("Festpunkt der Rohrleitung nach ISO 6412-3: ein Kreuz über der Leitung.", "Pipe anchor to ISO 6412-3: a cross over the pipe.",
         "Punto fijo de la tubería según ISO 6412-3: una cruz sobre la tubería.", "Punto fisso della tubazione secondo ISO 6412-3: una croce sul tubo.",
         "Point fixe de la tuyauterie selon l'ISO 6412-3 : une croix sur le tuyau."),
       T("Festpunkt, Anker, Rohrhalterung, Lager, ISO 6412", "anchor, fixed point, pipe support, ISO 6412", "punto fijo, anclaje, soporte",
         "punto fisso, ancoraggio, supporto", "point fixe, ancrage, support"),
       [line((2, 2), (8, 8)), line((2, 8), (8, 2))],
       "Festpunkt (SH-201, Visio: Anker): Kreuz 6 x 6 mm über der Leitung (ISO 6412-3, Deutung).")
inline("Pipe guide", "guide",
       T("Rohrführung", "Guide", "Guía", "Guida", "Guide"),
       d("Führungslager der Rohrleitung nach ISO 6412-3: zwei Schienen beidseits der Leitung.", "Pipe guide to ISO 6412-3: two rails on both sides of the pipe.",
         "Guía de tubería según ISO 6412-3: dos carriles a ambos lados.", "Guida della tubazione secondo ISO 6412-3: due binari ai lati.",
         "Guide de tuyauterie selon l'ISO 6412-3 : deux rails de chaque côté."),
       T("Führung, Führungslager, Gleitlager, Rohrhalterung, ISO 6412", "guide, pipe guide, sliding support, ISO 6412", "guía, soporte deslizante",
         "guida, supporto scorrevole", "guide, support glissant"),
       [line((2, 7.5), (8, 7.5)), line((2, 2.5), (8, 2.5)), line((2, 7.5), (2, 6.5)), line((8, 7.5), (8, 6.5)), line((2, 2.5), (2, 3.5)),
        line((8, 2.5), (8, 3.5))],
       "Rohrführung (SH-201, Visio: Führungsschiene 1): zwei Schienen mit Haken beidseits der Leitung (Deutung).")
inline("Expansion joint", "expansion_joint",
       T("Kompensator", "Expansion joint", "Compensador", "Compensatore", "Compensateur"),
       d("Kompensator (Dehnungsausgleicher) nach ISO 6412: die Leitung mit dem Faltenbalg.", "Expansion joint to ISO 6412: the pipe with its bellows.",
         "Compensador de dilatación según ISO 6412: la tubería con su fuelle.", "Compensatore di dilatazione secondo ISO 6412: il tubo con il soffietto.",
         "Compensateur de dilatation selon l'ISO 6412 : le tuyau avec son soufflet."),
       T("Kompensator, Dehnungsausgleicher, Faltenbalg, Axialkompensator, ISO 6412", "expansion joint, bellows, compensator, ISO 6412",
         "compensador, fuelle, junta de dilatación", "compensatore, soffietto, giunto di dilatazione", "compensateur, soufflet, joint de dilatation"),
       [line((2.5, 2.5), (3.75, 7.5), (5, 2.5), (6.25, 7.5), (7.5, 2.5)), line((2.5, 7.5), (3.75, 2.5), (5, 7.5), (6.25, 2.5), (7.5, 7.5)),
        line((2.5, 2.5), (2.5, 7.5)), line((7.5, 2.5), (7.5, 7.5))],
       "Kompensator (SH-201, Visio: Dehnungsausgleicher): Faltenbalg als zwei Zickzacklinien zwischen zwei Flanschstrichen (Deutung).")

# crossings and junctions: symbols the pipes glue to
CROSS = [(0, 5, "L"), (10, 5, "R"), (5, 10, "U"), (5, 0, "D")]
SYMBOLS.append(Sym(
    "Pipe crossing", "crossing", 10, 10,
    T("Kreuzung ohne Verbindung", "Crossing without connection", "Cruce sin conexión", "Incrocio senza collegamento", "Croisement sans raccordement"),
    T("Kreuzung zweier Leitungen ohne Verbindung nach ISO 6412-1: die hintere Leitung ist unterbrochen; vier Enden für die Leitungen.",
      "Two pipes crossing without connection to ISO 6412-1: the pipe behind is interrupted; four ends for the pipes.",
      "Cruce de dos tuberías sin conexión según ISO 6412-1: la tubería de atrás se interrumpe; cuatro extremos.",
      "Incrocio di due tubazioni senza collegamento secondo ISO 6412-1: il tubo dietro è interrotto; quattro estremità.",
      "Croisement de deux tuyauteries sans raccordement selon l'ISO 6412-1 : la conduite arrière est interrompue ; quatre extrémités."),
    T("Kreuzung, Leitungskreuzung, ohne Verbindung, ISO 6412", "crossing, pipe crossing, no connection, ISO 6412", "cruce, sin conexión",
      "incrocio, senza collegamento", "croisement, sans raccordement"),
    CROSS, [line((0, 5), (10, 5)), line((5, 0), (5, 3.5)), line((5, 6.5), (5, 10))], text="top", categories=CAT, objtype=0,
    comment="Kreuzung ohne Verbindung (SH-201, Visio: Kreuzungen): waagrechte Leitung durch, die senkrechte 3 mm unterbrochen (ISO 6412-1).",
))
SYMBOLS.append(Sym(
    "Pipe junction", "junction", 10, 10,
    T("Abzweig", "Junction", "Derivación", "Diramazione", "Piquage"),
    T("Abzweig mit Verbindungspunkt nach ISO 6412-1: drei Enden für die Leitungen.", "Junction with a connection dot to ISO 6412-1: three ends for the pipes.",
      "Derivación con punto de conexión según ISO 6412-1: tres extremos.", "Diramazione con punto di collegamento secondo ISO 6412-1: tre estremità.",
      "Piquage avec point de raccordement selon l'ISO 6412-1 : trois extrémités."),
    T("Abzweig, T-Stück, Verzweigung, Verbindungspunkt, ISO 6412", "junction, tee, branch, connection, ISO 6412", "derivación, te",
      "diramazione, raccordo a T", "piquage, té, dérivation"),
    [(0, 5, "L"), (10, 5, "R"), (5, 10, "U")], [line((0, 5), (10, 5)), line((5, 5), (5, 10)), circle(5, 5, 1.1, kind="ink")], text="top",
    categories=CAT, objtype=0,
    comment="Abzweig (SH-201, Visio: Verzweigung): T mit vollem Punkt Ø 2,2 mm (ISO 6412-1).",
))

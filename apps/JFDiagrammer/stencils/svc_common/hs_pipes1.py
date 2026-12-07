# hs_pipes1.py -- (JD44) the masters of "Rohre und Ventile – Rohre 1" (stencils/piping_pipes1, SH-201)
# for make_services.py, first part (probe sheet): the building's pipe with its medium (pipes.py),
# crossings and junctions after ISO 6412-1 as symbols the pipes glue to, pipe supports after ISO 6412-3
# that sit in the pipe they are dropped on (the pipe runs through them).  Grid and look as JD38's
# symbols: a box of 10 mm, the pipe in its middle, connection points 1 (left) and 2 (right) on it.
# The rest of Visio's list is in hs_pipes1b.py.

from make_pid import T, Sym, Choice, line, ink, circle, rect, path, zigzag
import pipes
from pv_parts import ground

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


def inline(nameu, file, names, desc, keywords, draw, comment, choices=(), pipe=True):
    SYMBOLS.append(Sym(nameu, file, 10, 10, names, desc, keywords, THROUGH, ([PIPE] if pipe else []) + draw, text="top", kind="inline",
                       categories=CAT, choices=choices, comment=comment))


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
GUIDE = Choice(
    "Form", T("Form", "Form", "Forma", "Forma", "Forme"),
    T("Schienen beidseits der Leitung (1) oder Führungsbügel auf einem Auflager (2)",
      "Rails on both sides of the pipe (1) or a guide strap on a support (2)",
      "Carriles a ambos lados (1) o abrazadera de guía sobre un apoyo (2)", "Binari ai lati (1) o staffa di guida su un appoggio (2)",
      "Rails de chaque côté (1) ou étrier de guidage sur un appui (2)"),
    [T("Schienen (1)", "Rails (1)", "Carriles (1)", "Binari (1)", "Rails (1)"),
     T("Bügel (2)", "Strap (2)", "Abrazadera (2)", "Staffa (2)", "Étrier (2)")],
    0,
)
inline("Pipe guide", "guide",
       T("Rohrführung", "Guide", "Guía", "Guida", "Guide"),
       d("Führungslager der Rohrleitung nach ISO 6412-3: zwei Schienen beidseits der Leitung.", "Pipe guide to ISO 6412-3: two rails on both sides of the pipe.",
         "Guía de tubería según ISO 6412-3: dos carriles a ambos lados.", "Guida della tubazione secondo ISO 6412-3: due binari ai lati.",
         "Guide de tuyauterie selon l'ISO 6412-3 : deux rails de chaque côté."),
       T("Führung, Führungslager, Gleitlager, Rohrhalterung, ISO 6412", "guide, pipe guide, sliding support, ISO 6412", "guía, soporte deslizante",
         "guida, supporto scorrevole", "guide, support glissant"),
       [line((2, 7.5), (8, 7.5), show="User.Form=0"), line((2, 2.5), (8, 2.5), show="User.Form=0"),
        line((2, 7.5), (2, 6.5), show="User.Form=0"), line((8, 7.5), (8, 6.5), show="User.Form=0"),
        line((2, 2.5), (2, 3.5), show="User.Form=0"), line((8, 2.5), (8, 3.5), show="User.Form=0"),
        # 2: a strap round the pipe from below, on a support with the ground hatched
        line((3, 7.5), (3, 3), (7, 3), (7, 7.5), show="User.Form=1"), line((5, 3), (5, 1.5), show="User.Form=1")] +
       ground(1.5, 1.5, 8.5, show="User.Form=1"),
       "Rohrführung (SH-201, Visio: Führungsschiene 1 / 2): Form 1 zwei Schienen mit Haken beidseits der Leitung, Form 2\n"
       "ein Führungsbügel um die Leitung auf einem Auflager mit schraffiertem Boden (Deutung).",
       choices=[GUIDE])
EJ = Choice(
    "Kind", T("Bauart", "Kind", "Tipo", "Tipo", "Type"),
    T("Faltenbalg (Axialkompensator aus Metall) oder Gummikompensator", "Metal bellows (axial expansion joint) or rubber expansion joint",
      "Fuelle metálico (compensador axial) o compensador de goma", "Soffietto metallico (compensatore assiale) o compensatore in gomma",
      "Soufflet métallique (compensateur axial) ou compensateur en caoutchouc"),
    [T("Faltenbalg", "Bellows", "Fuelle", "Soffietto", "Soufflet"),
     T("Gummi", "Rubber", "Goma", "Gomma", "Caoutchouc")],
    0,
)
inline("Expansion joint", "expansion_joint",
       T("Kompensator", "Expansion joint", "Compensador", "Compensatore", "Compensateur"),
       d("Kompensator (Dehnungsausgleicher) nach ISO 6412: die Leitung mit dem Faltenbalg.", "Expansion joint to ISO 6412: the pipe with its bellows.",
         "Compensador de dilatación según ISO 6412: la tubería con su fuelle.", "Compensatore di dilatazione secondo ISO 6412: il tubo con il soffietto.",
         "Compensateur de dilatation selon l'ISO 6412 : le tuyau avec son soufflet."),
       T("Kompensator, Dehnungsausgleicher, Faltenbalg, Axialkompensator, ISO 6412", "expansion joint, bellows, compensator, ISO 6412",
         "compensador, fuelle, junta de dilatación", "compensatore, soffietto, giunto di dilatazione", "compensateur, soufflet, joint de dilatation"),
       [line((0, 5), (2.5, 5)), line((7.5, 5), (10, 5)),
        zigzag(2.5, 7.5, 6.75, 3, 0.9, show="User.Kind=0"), zigzag(2.5, 7.5, 3.25, 3, 0.9, show="User.Kind=0"),
        path([("M", 2.5, 6.25), ("A", 7.5, 6.25, 5, 8.5), ("L", 7.5, 3.75), ("A", 2.5, 3.75, 5, 1.5)], kind="body", show="User.Kind=1"),
        line((2.5, 1.5), (2.5, 8.5)), line((7.5, 1.5), (7.5, 8.5))],
       "Kompensator (SH-201; ISO 10628-2, Deutung): zwischen zwei Flanschstrichen 7 mm der Faltenbalg als Zickzack oben\n"
       "und unten (Axialkompensator) oder der Gummibalg als getönte Wölbung (Gummikompensator).\n"
       "Visio: Dehnungsausgleicher und Flexibilitäts… (beide der Kompensator; die Bögen zeigt das Ausgleichsrohr).",
       choices=[EJ], pipe=False)

# crossings and junctions: symbols the pipes glue to
CROSS = [(0, 5, "L"), (10, 5, "R"), (5, 10, "U"), (5, 0, "D")]
CROSSING = Choice(
    "Kind", T("Art", "Kind", "Tipo", "Tipo", "Type"),
    T("Ohne Verbindung (unterbrochen oder mit Bogen) oder mit Verbindung (Punkt)",
      "Without connection (broken or with a hop) or connected (dot)",
      "Sin conexión (interrumpida o con salto) o con conexión (punto)", "Senza collegamento (interrotta o con ponte) o collegata (punto)",
      "Sans raccordement (interrompu ou avec saut) ou raccordé (point)"),
    [T("Ohne Verbindung", "Not connected", "Sin conexión", "Senza collegamento", "Sans raccordement"),
     T("Ohne Verbindung, Bogen", "Not connected, hop", "Sin conexión, salto", "Senza collegamento, ponte", "Sans raccordement, saut"),
     T("Mit Verbindung", "Connected", "Con conexión", "Collegata", "Raccordé")],
    0,
)
SYMBOLS.append(Sym(
    "Pipe crossing", "crossing", 10, 10,
    T("Kreuzung", "Pipe crossing", "Cruce", "Incrocio", "Croisement"),
    T("Kreuzung zweier Leitungen nach ISO 6412-1: ohne Verbindung die hintere Leitung unterbrochen (oder mit Bogen), mit Verbindung ein Punkt; vier Enden für die Leitungen.",
      "Two pipes crossing to ISO 6412-1: without connection the pipe behind is broken (or hops over), connected with a dot; four ends for the pipes.",
      "Cruce de dos tuberías según ISO 6412-1: sin conexión la de atrás se interrumpe (o salta), con conexión un punto; cuatro extremos.",
      "Incrocio di due tubazioni secondo ISO 6412-1: senza collegamento il tubo dietro è interrotto (o fa un ponte), collegate con un punto; quattro estremità.",
      "Croisement de deux tuyauteries selon l'ISO 6412-1 : sans raccordement la conduite arrière est interrompue (ou saute), raccordées par un point ; quatre extrémités."),
    T("Kreuzung, Leitungskreuzung, ohne Verbindung, mit Verbindung, Verbindungspunkt, ISO 6412", "crossing, pipe crossing, no connection, connected, ISO 6412",
      "cruce, sin conexión, con conexión", "incrocio, senza collegamento, collegato", "croisement, sans raccordement, raccordé"),
    CROSS, [line((0, 5), (10, 5)),
            line((5, 0), (5, 3.5), show="User.Kind=0"), line((5, 6.5), (5, 10), show="User.Kind=0"),
            path([("M", 5, 0), ("L", 5, 3), ("A", 5, 7, 7, 5), ("L", 5, 10)], show="User.Kind=1"),
            line((5, 0), (5, 10), show="User.Kind=2"), circle(5, 5, 1.1, kind="ink", show="User.Kind=2")],
    text="top", categories=CAT, objtype=0, choices=[CROSSING],
    comment="Kreuzung (SH-201, ISO 6412-1): waagrechte Leitung durch; ohne Verbindung die senkrechte 3 mm unterbrochen oder\n"
            "mit einem Halbkreis r 2 mm über die waagrechte (Bogen, der ältere Brauch), mit Verbindung beide durch und ein\n"
            "voller Punkt Ø 2,2 mm.  Visio: Kreuzungen (ohne Verbindung), Verbindung… (Kreuzung mit Verbindungspunkt).",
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

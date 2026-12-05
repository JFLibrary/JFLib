# sym_valves3.py -- (JD38) the masters of "Armaturen und Rohrleitungsteile" (stencils/pid_valves,
# SH-091) for make_pid.py, third part: pipe joints, closures and the fittings of Visio's stencil
# (bursting disc, flame arrester, filters, separator, silencers, funnel, bell mouth, exhaust head,
# vent, siphon, hydrant, spectacle blind), drawn anew after ISO 10628-2 in the look of the first part.
#
# What sits in a pipe is kind "inline" (connection point 1 the inlet, 2 the outlet, on the same line
# through the middle of a 10 x 10 mm box; the pipe drawn on to the box edge); a pipe's end piece
# (closure, funnel, bell mouth, exhaust head, vent, hydrant, drain silencer) is kind "symbol" with one
# connection point, where the pipe glues: on the left edge or at the bottom, in the middle.

import math

from make_pid import T, Sym, Choice, line, body, ink, circle, rect, path, dashed, arrow
from sym_valves import THROUGH

SYMBOLS = []
CAT = "Process;Fitting"


def inline(s):
    s.categories = CAT
    s.kind = "inline"
    SYMBOLS.append(s)
    return s


def end(s):
    s.categories = CAT
    s.kind = "symbol"
    SYMBOLS.append(s)
    return s


def r4(x):
    return round(x, 4)


LEFT = [(0, 5, "L")]   # a pipe end from the left
BELOW = [(5, 0, "D")]  # a pipe end from below

# ---------------------------------------------------------------- pipe joint
JOINT = Choice(
    "Kind", T("Art", "Kind", "Tipo", "Tipo", "Type"),
    T("Die Art der Rohrverbindung", "The kind of pipe joint", "El tipo de unión de tubería", "Il tipo di giunzione",
      "Le type de raccord"),
    [T("Allgemein", "General", "General", "Generica", "Générale"),
     T("Stumpfschweißung", "Butt weld", "Soldadura a tope", "Saldatura di testa", "Soudure bout à bout"),
     T("Lötverbindung", "Soldered joint", "Unión soldada con estaño", "Giunzione brasata", "Assemblage brasé"),
     T("Schraubverbindung", "Screwed joint", "Unión roscada", "Giunzione filettata", "Raccord vissé"),
     T("Muffenverbindung", "Socket joint", "Unión de enchufe", "Giunzione a bicchiere", "Assemblage à emboîtement"),
     T("Stemmmuffe", "Caulked socket joint", "Enchufe calafateado", "Bicchiere calafatato", "Emboîtement mâté"),
     T("Schweißmuffe", "Socket weld", "Manguito para soldar", "Manicotto a saldare", "Manchon à souder"),
     T("Drehgelenk", "Swivel joint", "Junta giratoria", "Giunto girevole", "Joint tournant")],
    0,
)
THRU = "OR(User.Kind<4,User.Kind=7)"
SOCK = "AND(User.Kind>=4,User.Kind<=6)"
BELL = [("M", 3.5, 7.5), ("A", 3.5, 2.5, 6, 5)]  # the socket: a half circle r 2.5 open to the inlet
joint = [
    line((0, 5), (10, 5), show=THRU),
    line((0, 5), (5, 5), show=SOCK), line((6, 5), (10, 5), show=SOCK),
    # 0 general: a stroke across
    line((5, 2.5), (5, 7.5), show="User.Kind=0"),
    # 1 butt weld: a solid dot
    circle(5, 5, 1.0, kind="ink", show="User.Kind=1"),
    # 2 soldered: an open circle
    circle(5, 5, 1.1, kind="cover", show="User.Kind=2"),
    # 3 screwed: two short strokes close together
    line((4.4, 3), (4.4, 7), show="User.Kind=3"), line((5.6, 3), (5.6, 7), show="User.Kind=3"),
    # 4 socket, 6 socket weld: the spigot ends in the socket; 5 caulked: the socket filled
    path(BELL, show="OR(User.Kind=4,User.Kind=6)"),
    path(BELL, kind="body", show="User.Kind=5"),
    circle(3.5, 7.5, 0.6, kind="ink", show="User.Kind=6"), circle(3.5, 2.5, 0.6, kind="ink", show="User.Kind=6"),
    # 7 swivel joint: a ring between two strokes
    line((3, 2.5), (3, 7.5), show="User.Kind=7"), line((7, 2.5), (7, 7.5), show="User.Kind=7"),
    circle(5, 5, 1.5, kind="cover", show="User.Kind=7"),
]
inline(Sym(
    "Pipe joint", "pipe_joint", 10, 10,
    T("Rohrverbindung", "Pipe joint", "Unión de tubería", "Giunzione di tubi", "Raccord de tuyauterie"),
    T("Rohrverbindung nach ISO 10628 und ISO 6412: allgemein, geschweißt, gelötet, geschraubt, Muffe, Stemmmuffe, Schweißmuffe oder Drehgelenk; setzt sich in die Leitung.",
      "Pipe joint to ISO 10628 and ISO 6412: general, welded, soldered, screwed, socket, caulked socket, socket weld or swivel; sits in the pipe.",
      "Unión de tubería según ISO 10628 e ISO 6412: general, soldada, con estaño, roscada, enchufe, calafateada, manguito o giratoria; se inserta en la tubería.",
      "Giunzione di tubi secondo ISO 10628 e ISO 6412: generica, saldata, brasata, filettata, a bicchiere, calafatata, a manicotto o girevole; si inserisce nella tubazione.",
      "Raccord de tuyauterie selon l'ISO 10628 et l'ISO 6412 : général, soudé, brasé, vissé, emboîté, mâté, manchon à souder ou tournant ; s'insère dans la tuyauterie."),
    T("Allgemeine Verbindung, Stumpfschweißung, Gelötet, Schraubverbindung, Muffenverbindung, Stemmmuffe, Schweißmuffe, Drehgelenk",
      "pipe joint, general connection, butt weld, soldered, screwed, socket, socket weld, swivel joint",
      "unión de tubería, soldadura a tope, soldada, roscada, enchufe, manguito, junta giratoria",
      "giunzione di tubi, saldatura di testa, brasata, filettata, bicchiere, manicotto, giunto girevole",
      "raccord de tuyauterie, soudure bout à bout, brasé, vissé, emboîtement, manchon, joint tournant"),
    THROUGH, joint, text="top", choices=[JOINT],
    comment="Rohrverbindung (ISO 10628-2, Zeichen der Verbindungsarten nach ISO 6412 und den US-Rohrzeichen; Deutung):\n"
            "allgemein ein Strich quer, Stumpfschweißung ein voller Punkt, Lötverbindung ein offener Kreis,\n"
            "Schraubverbindung zwei kurze Striche, Muffenverbindung die Muffe als Halbkreis r 2,5 mm mit dem\n"
            "Spitzende darin, Stemmmuffe dieselbe gefüllt, Schweißmuffe mit den Schweißpunkten an der Muffe,\n"
            "Drehgelenk ein Ring zwischen zwei Strichen.  Die Flanschverbindung ist ein eigener Master.\n"
            "Visio: Allgemeine Verbindung, Stumpfschweißung, Gelötet, Schraubverbindung, Muffenverbindung,\n"
            "Stemmmuffe, Schweißmuffe, Drehgelenk.",
))

# ---------------------------------------------------------------- pipe closure
CLOSE = Choice(
    "Form", T("Form", "Form", "Forma", "Forma", "Forme"),
    T("Womit die Leitung verschlossen ist", "What closes the pipe", "Con qué se cierra la tubería", "Con cosa è chiusa la tubazione",
      "Ce qui ferme la tuyauterie"),
    [T("Stopfen", "Plug", "Tapón", "Tappo", "Bouchon"),
     T("Kappe", "Cap", "Casquete", "Calotta", "Calotte"),
     T("Blindflansch", "Blind flange", "Brida ciega", "Flangia cieca", "Bride pleine")],
    0,
)
end(Sym(
    "Pipe closure", "pipe_closure", 10, 10,
    T("Rohrverschluss", "Pipe closure", "Cierre de tubería", "Chiusura di tubazione", "Obturation de tuyauterie"),
    T("Verschlossenes Rohrende nach ISO 10628: Stopfen, Kappe oder Blindflansch; die Leitung klebt links am Verbindungspunkt.",
      "Closed pipe end to ISO 10628: plug, cap or blind flange; the pipe glues to the connection point on the left.",
      "Extremo de tubería cerrado según ISO 10628: tapón, casquete o brida ciega; la tubería se pega al punto de conexión a la izquierda.",
      "Estremità di tubazione chiusa secondo ISO 10628: tappo, calotta o flangia cieca; la tubazione si incolla al punto di connessione a sinistra.",
      "Extrémité de tuyauterie fermée selon l'ISO 10628 : bouchon, calotte ou bride pleine ; la tuyauterie se colle au point de connexion à gauche."),
    T("Rohrverschluss, Rohrende, Stopfen, Kappe, Rohrkappe, Blindflansch, ISO 10628",
      "pipe closure, pipe end, plug, cap, pipe cap, blind flange, ISO 10628",
      "cierre de tubería, extremo de tubería, tapón, casquete, brida ciega, ISO 10628",
      "chiusura di tubazione, estremità, tappo, calotta, flangia cieca, ISO 10628",
      "obturation, extrémité de tuyauterie, bouchon, calotte, bride pleine, ISO 10628"),
    LEFT,
    [line((0, 5), (5, 5), show="User.Form<2"), line((0, 5), (4, 5), show="User.Form=2"),
     rect(5, 3.5, 7, 6.5, kind="ink", show="User.Form=0"),
     path([("M", 5, 7.5), ("A", 5, 2.5, 7.5, 5)], kind="body", show="User.Form=1"),
     line((4, 2.5), (4, 7.5), show="User.Form=2"), rect(6, 2.5, 7, 7.5, kind="ink", show="User.Form=2")],
    text="top", choices=[CLOSE],
    comment="Verschlossenes Rohrende (ISO 10628-2; Deutung der drei Formen): Stopfen ein voller Block 2 x 3 mm am\n"
            "Rohrende, Kappe ein getönter Halbkreis r 2,5 mm, Blindflansch ein Flanschstrich und die volle Scheibe\n"
            "1 x 5 mm im Flanschabstand 2 mm.  Ein Endstück: ein Verbindungspunkt links, kein Einsetzen in Leitungen.\n"
            "Visio: Rohrverschluss 1 / 2.",
))

# ---------------------------------------------------------------- bursting disc
inline(Sym(
    "Bursting disc", "bursting_disc", 10, 10,
    T("Berstscheibe", "Bursting disc", "Disco de ruptura", "Disco di rottura", "Disque de rupture"),
    T("Berstscheibe nach ISO 10628: die gewölbte Scheibe zwischen zwei Flanschen, die Wölbung zum Austritt; setzt sich in die Leitung.",
      "Bursting disc to ISO 10628: the domed disc between two flanges, bulging towards the outlet; sits in the pipe.",
      "Disco de ruptura según ISO 10628: el disco abombado entre dos bridas, convexo hacia la salida; se inserta en la tubería.",
      "Disco di rottura secondo ISO 10628: il disco bombato tra due flange, convesso verso l'uscita; si inserisce nella tubazione.",
      "Disque de rupture selon l'ISO 10628 : le disque bombé entre deux brides, convexe vers la sortie ; s'insère dans la tuyauterie."),
    T("Berstscheibe, Berstsicherung, Reißscheibe, Druckentlastung, Überdrucksicherung, ISO 10628",
      "bursting disc, rupture disc, burst disc, pressure relief, overpressure protection, ISO 10628",
      "disco de ruptura, disco de estallido, alivio de presión, sobrepresión, ISO 10628",
      "disco di rottura, disco di scoppio, sfogo di pressione, sovrapressione, ISO 10628",
      "disque de rupture, membrane de rupture, décharge de pression, surpression, ISO 10628"),
    THROUGH,
    [line((0, 5), (3.5, 5)), line((3.5, 2.5), (3.5, 7.5)), path([("M", 4, 7.5), ("A", 4, 2.5, 6, 5)]),
     line((6.5, 2.5), (6.5, 7.5)), line((6.5, 5), (10, 5))],
    text="top",
    comment="Berstscheibe (ISO 10628-2; Deutung): zwei Flanschstriche 5 mm im Abstand 3 mm, dazwischen die Scheibe\n"
            "als Bogen, gewölbt zum Austritt (Fließrichtung links nach rechts).  Visio: Berstscheibe.",
))

# ---------------------------------------------------------------- flame arrester
inline(Sym(
    "Flame arrester", "flame_arrester", 10, 10,
    T("Flammensperre", "Flame arrester", "Apagallamas", "Rompifiamma", "Arrête-flammes"),
    T("Flammendurchschlagsicherung nach ISO 10628: ein Kasten mit gekreuzten Diagonalen in der Leitung; setzt sich in die Leitung.",
      "Flame arrester to ISO 10628: a box with crossed diagonals in the pipe; sits in the pipe.",
      "Apagallamas según ISO 10628: una caja con diagonales cruzadas en la tubería; se inserta en la tubería.",
      "Rompifiamma secondo ISO 10628: una scatola con diagonali incrociate nella tubazione; si inserisce nella tubazione.",
      "Arrête-flammes selon l'ISO 10628 : une boîte à diagonales croisées dans la tuyauterie ; s'insère dans la tuyauterie."),
    T("Flammensperre, Flammendurchschlagsicherung, Flammenrückschlagsicherung, Deflagrationssicherung, Detonationssicherung, ISO 10628",
      "flame arrester, flame arrestor, deflagration arrester, detonation arrester, flame trap, ISO 10628",
      "apagallamas, arrestallamas, parallamas, antideflagración, ISO 10628",
      "rompifiamma, tagliafiamma, arrestatore di fiamma, antideflagrante, ISO 10628",
      "arrête-flammes, pare-flammes, coupe-flammes, anti-déflagration, ISO 10628"),
    THROUGH,
    [rect(2.5, 2.5, 7.5, 7.5), line((0, 5), (2.5, 5)), line((7.5, 5), (10, 5)),
     line((2.5, 2.5), (7.5, 7.5)), line((2.5, 7.5), (7.5, 2.5))],
    text="top",
    comment="Flammendurchschlagsicherung (ISO 10628-2; Deutung): Kasten 5 x 5 mm mit beiden Diagonalen (das\n"
            "Sicherungselement) in der Leitung.  Visio: Flammensperre.",
))

# ---------------------------------------------------------------- pipe filter
inline(Sym(
    "Pipe filter", "pipe_filter", 10, 10,
    T("Rohrfilter", "Pipe filter", "Filtro de tubería", "Filtro di linea", "Filtre de ligne"),
    T("Filter in der Rohrleitung nach ISO 10628: eine Raute mit dem gestrichelten Filterelement quer zur Strömung; setzt sich in die Leitung.",
      "Filter in a pipe to ISO 10628: a diamond with the dashed filter element across the flow; sits in the pipe.",
      "Filtro en la tubería según ISO 10628: un rombo con el elemento filtrante a trazos transversal al flujo; se inserta en la tubería.",
      "Filtro in linea secondo ISO 10628: un rombo con l'elemento filtrante tratteggiato trasversale al flusso; si inserisce nella tubazione.",
      "Filtre de ligne selon l'ISO 10628 : un losange avec l'élément filtrant en tirets en travers de l'écoulement ; s'insère dans la tuyauterie."),
    T("Filter, Rohrfilter, Leitungsfilter, Sieb, Filterelement, ISO 10628",
      "filter, pipe filter, line filter, strainer, filter element, ISO 10628",
      "filtro, filtro de tubería, filtro de línea, colador, ISO 10628",
      "filtro, filtro di linea, filtro in linea, elemento filtrante, ISO 10628",
      "filtre, filtre de ligne, filtre en ligne, crépine, élément filtrant, ISO 10628"),
    THROUGH,
    [body((1.5, 5), (5, 1.5), (8.5, 5), (5, 8.5)), line((0, 5), (1.5, 5)), line((8.5, 5), (10, 5)),
     dashed((5, 1.5), (5, 8.5), dash=1.0, gap=0.7)],
    text="top",
    comment="Filter in der Leitung (ISO 10628-2, Raute wie ISO 1219): Raute 7 x 7 mm, die Ecken auf der Leitung, das\n"
            "Filterelement gestrichelt quer zur Strömung.  Visio: Filter.",
))

# ---------------------------------------------------------------- Y strainer
inline(Sym(
    "Y-strainer", "y_strainer", 10, 10,
    T("Schmutzfänger, Y-Form", "Y-strainer", "Filtro en Y", "Filtro a Y", "Filtre en Y"),
    T("Schmutzfänger in Y-Form nach ISO 10628: der schräge Siebstutzen unter der Leitung mit dem gestrichelten Sieb und dem Deckel; setzt sich in die Leitung.",
      "Y-strainer to ISO 10628: the slanted screen leg below the pipe with the dashed screen and its cover; sits in the pipe.",
      "Filtro en Y según ISO 10628: la rama inclinada bajo la tubería con el tamiz a trazos y la tapa; se inserta en la tubería.",
      "Filtro a Y secondo ISO 10628: il ramo inclinato sotto la tubazione con il cestello tratteggiato e il coperchio; si inserisce nella tubazione.",
      "Filtre en Y selon l'ISO 10628 : la branche oblique sous la tuyauterie avec le tamis en tirets et son couvercle ; s'insère dans la tuyauterie."),
    T("Schmutzfänger, Y-Filter, Y-Schmutzfänger, Siebfilter, Sieb, Filter, ISO 10628",
      "Y-strainer, Y-type strainer, Y filter, strainer, screen, filter, ISO 10628",
      "filtro en Y, filtro colador, colador, tamiz, filtro, ISO 10628",
      "filtro a Y, filtro raccoglitore, raccoglitore di impurità, cestello, filtro, ISO 10628",
      "filtre en Y, filtre à tamis, tamis, crépine, filtre, ISO 10628"),
    THROUGH,
    [body((2, 5), (6, 1), (8.5, 3.5), (7, 5)), line((0, 5), (2, 5)), line((7, 5), (10, 5)),
     line((6, 0), (9.5, 3.5)), dashed((4.9, 4.6), (7, 2.5), dash=0.8, gap=0.5)],
    text="top",
    comment="Schmutzfänger in Y-Form (ISO 10628-2; Deutung): der Siebstutzen 45 Grad schräg nach rechts unten, 3,5 mm\n"
            "breit, an der Leitung offen, sein Deckel als Strich davor, das Sieb gestrichelt in der Mitte.\n"
            "Visio: Y-Filter.",
))

# ---------------------------------------------------------------- separator
inline(Sym(
    "Separator", "separator", 10, 10,
    T("Abscheider", "Separator", "Separador", "Separatore", "Séparateur"),
    T("Abscheider in der Rohrleitung nach ISO 10628: ein Kasten mit Prallwand, unten der Ablauf; setzt sich in die Leitung, der Ablauf an Punkt 3.",
      "Separator in a pipe to ISO 10628: a box with a baffle, the drain below; sits in the pipe, the drain at point 3.",
      "Separador en la tubería según ISO 10628: una caja con deflector y el drenaje abajo; se inserta en la tubería, el drenaje en el punto 3.",
      "Separatore in linea secondo ISO 10628: una scatola con deflettore e lo scarico in basso; si inserisce nella tubazione, lo scarico al punto 3.",
      "Séparateur de ligne selon l'ISO 10628 : une boîte avec chicane et la purge en bas ; s'insère dans la tuyauterie, la purge au point 3."),
    T("Abscheider, Tropfenabscheider, Wasserabscheider, Kondensatabscheider, Ölabscheider, Prallabscheider, ISO 10628",
      "separator, droplet separator, moisture separator, steam separator, oil separator, baffle, ISO 10628",
      "separador, separador de gotas, separador de humedad, separador de condensado, ISO 10628",
      "separatore, separatore di gocce, separatore di condensa, separatore d'olio, ISO 10628",
      "séparateur, séparateur de gouttelettes, sécheur, séparateur de condensat, déshuileur, ISO 10628"),
    THROUGH + BELOW,
    [rect(2, 2, 8, 8), line((0, 5), (2, 5)), line((8, 5), (10, 5)), line((5, 8), (5, 3.5)), line((5, 2), (5, 0))],
    text="top",
    comment="Abscheider in der Leitung (ISO 10628-2; Deutung): Kasten 6 x 6 mm, die Prallwand von oben bis 1,5 mm über\n"
            "dem Boden, der Ablauf unten (Punkt 3).  Visio: Abscheider.",
))

# ---------------------------------------------------------------- silencer
inline(Sym(
    "Silencer", "silencer", 10, 10,
    T("Schalldämpfer", "Silencer", "Silenciador", "Silenziatore", "Silencieux"),
    T("Schalldämpfer in der Rohrleitung nach ISO 10628: ein Kasten mit versetzten Kulissen; setzt sich in die Leitung.",
      "Silencer in a pipe to ISO 10628: a box with staggered baffles; sits in the pipe.",
      "Silenciador en la tubería según ISO 10628: una caja con deflectores alternos; se inserta en la tubería.",
      "Silenziatore in linea secondo ISO 10628: una scatola con setti sfalsati; si inserisce nella tubazione.",
      "Silencieux de ligne selon l'ISO 10628 : une boîte à chicanes décalées ; s'insère dans la tuyauterie."),
    T("Schalldämpfer, Rohrschalldämpfer, Kulissenschalldämpfer, Dämpfer, Lärmschutz, ISO 10628",
      "silencer, muffler, in-line silencer, baffle silencer, noise reduction, ISO 10628",
      "silenciador, silenciador en línea, silenciador de deflectores, amortiguador de ruido, ISO 10628",
      "silenziatore, silenziatore in linea, silenziatore a setti, attenuatore di rumore, ISO 10628",
      "silencieux, silencieux en ligne, silencieux à chicanes, atténuateur de bruit, ISO 10628"),
    THROUGH,
    [rect(2, 2.5, 8, 7.5), line((0, 5), (2, 5)), line((8, 5), (10, 5)),
     line((3.5, 7.5), (3.5, 3.75)), line((5, 2.5), (5, 6.25)), line((6.5, 7.5), (6.5, 3.75))],
    text="top",
    comment="Schalldämpfer in der Leitung (ISO 10628-2; Deutung): Kasten 6 x 5 mm mit drei versetzten Kulissen.\n"
            "Visio: Schalldämpfer.  Am Leitungsende: der Ausblaseschalldämpfer (Abflussdämpfer).",
))

# ---------------------------------------------------------------- drain silencer
end(Sym(
    "Drain silencer", "drain_silencer", 10, 10,
    T("Ausblaseschalldämpfer", "Drain silencer", "Silenciador de descarga", "Silenziatore di scarico", "Silencieux de décharge"),
    T("Ausblaseschalldämpfer nach ISO 10628: der Schalldämpfer am Ende einer Ablass- oder Abblaseleitung, offen nach oben; die Leitung klebt unten am Verbindungspunkt.",
      "Drain silencer to ISO 10628: the silencer at the end of a drain or blow-off line, open at the top; the pipe glues to the connection point at the bottom.",
      "Silenciador de descarga según ISO 10628: el silenciador al final de una línea de purga, abierto arriba; la tubería se pega al punto de conexión abajo.",
      "Silenziatore di scarico secondo ISO 10628: il silenziatore alla fine di una linea di spurgo, aperto in alto; la tubazione si incolla al punto di connessione in basso.",
      "Silencieux de décharge selon l'ISO 10628 : le silencieux au bout d'une ligne de purge, ouvert en haut ; la tuyauterie se colle au point de connexion en bas."),
    T("Ausblaseschalldämpfer, Abflussdämpfer, Abblaseschalldämpfer, Schalldämpfer, Ablass, Abblasen, ISO 10628",
      "drain silencer, discharge silencer, blow-off silencer, vent silencer, silencer, blowdown, ISO 10628",
      "silenciador de descarga, silenciador de purga, silenciador de venteo, silenciador, ISO 10628",
      "silenziatore di scarico, silenziatore di spurgo, silenziatore di sfiato, silenziatore, ISO 10628",
      "silencieux de décharge, silencieux de purge, silencieux d'évent, silencieux, ISO 10628"),
    BELOW,
    [rect(2.5, 2, 7.5, 8.5), line((5, 0), (5, 2)), line((5, 8.5), (5, 10)),
     line((2.5, 3.75), (6, 3.75)), line((4, 5.25), (7.5, 5.25)), line((2.5, 6.75), (6, 6.75))],
    text="right",
    comment="Ausblaseschalldämpfer (ISO 10628-2; Deutung): der Schalldämpfer stehend, Kasten 5 x 6,5 mm mit drei\n"
            "versetzten Kulissen, die Leitung von unten (der Verbindungspunkt), oben der offene Austritt.  Ein\n"
            "Endstück, kein Einsetzen in Leitungen.  Visio: Abflussdämpfer.",
))

# ---------------------------------------------------------------- funnel
end(Sym(
    "Funnel", "funnel", 10, 10,
    T("Trichter", "Funnel", "Embudo", "Imbuto", "Entonnoir"),
    T("Trichter am Rohrende nach ISO 10628: der offene Trichter über dem Ablauf; die Leitung klebt unten am Verbindungspunkt.",
      "Funnel at a pipe end to ISO 10628: the open funnel over the drain; the pipe glues to the connection point at the bottom.",
      "Embudo en el extremo de la tubería según ISO 10628: el embudo abierto sobre el desagüe; la tubería se pega al punto de conexión abajo.",
      "Imbuto all'estremità della tubazione secondo ISO 10628: l'imbuto aperto sopra lo scarico; la tubazione si incolla al punto di connessione in basso.",
      "Entonnoir en bout de tuyauterie selon l'ISO 10628 : l'entonnoir ouvert au-dessus de la vidange ; la tuyauterie se colle au point de connexion en bas."),
    T("Trichter, Ablauftrichter, Einfülltrichter, Tropftrichter, Ablauf, ISO 10628",
      "funnel, drain funnel, tundish, filling funnel, drain, ISO 10628",
      "embudo, embudo de desagüe, embudo de llenado, desagüe, ISO 10628",
      "imbuto, imbuto di scarico, imbuto di riempimento, scarico, ISO 10628",
      "entonnoir, entonnoir de vidange, entonnoir de remplissage, vidange, ISO 10628"),
    BELOW, [line((5, 0), (5, 4.5)), line((1.5, 9.5), (4.25, 6), (4.25, 3.5)), line((8.5, 9.5), (5.75, 6), (5.75, 3.5))],
    text="right",
    comment="Trichter (ISO 10628-2): offener Kegel 7 mm breit mit einem Auslauf 1,5 mm über das Rohrende gesteckt,\n"
            "die Leitung von unten.  Ein Endstück.  Visio: Trichter.",
))

# ---------------------------------------------------------------- bell mouth
R = 6.0  # the flare: arcs of radius 6 mm leaving the pipe end along it


def flare(sign):
    cy = 5 + sign * R
    ex, mx = 9.0, 7.0
    ey = cy - sign * math.sqrt(R * R - (ex - 4) ** 2)
    my = cy - sign * math.sqrt(R * R - (mx - 4) ** 2)
    return path([("M", 4, 5), ("A", ex, r4(ey), mx, r4(my))])


end(Sym(
    "Bell mouth", "bell_mouth", 10, 10,
    T("Glocke", "Bell mouth", "Boca acampanada", "Imbocco a campana", "Pavillon"),
    T("Glockenförmige Erweiterung am Rohrende nach ISO 10628 (Einlaufglocke): das Rohr weitet sich trompetenförmig; die Leitung klebt links am Verbindungspunkt.",
      "Bell mouth at a pipe end to ISO 10628: the pipe widens like a trumpet; the pipe glues to the connection point on the left.",
      "Boca acampanada en el extremo de la tubería según ISO 10628: el tubo se ensancha como una trompeta; la tubería se pega al punto de conexión a la izquierda.",
      "Imbocco a campana all'estremità della tubazione secondo ISO 10628: il tubo si allarga a tromba; la tubazione si incolla al punto di connessione a sinistra.",
      "Pavillon en bout de tuyauterie selon l'ISO 10628 : le tuyau s'évase en trompette ; la tuyauterie se colle au point de connexion à gauche."),
    T("Glocke, Einlaufglocke, glockenförmige Erweiterung, Saugglocke, Rohrende, ISO 10628",
      "bell mouth, bellmouth, bell, flared inlet, suction bell, pipe end, ISO 10628",
      "boca acampanada, campana, entrada abocardada, campana de aspiración, ISO 10628",
      "imbocco a campana, campana, imbocco svasato, campana di aspirazione, ISO 10628",
      "pavillon, entrée évasée, cloche, pavillon d'aspiration, extrémité, ISO 10628"),
    LEFT, [line((0, 5), (4, 5)), flare(1), flare(-1)], text="top",
    comment="Glockenförmige Erweiterung (ISO 10628-2; Deutung): die Leitung bis 4 mm, dann zwei Bögen r 6 mm, die\n"
            "sich bis 9 mm auf 5,4 mm Öffnung weiten.  Ein Endstück, die Leitung von links.  Visio: Glocke.",
))

# ---------------------------------------------------------------- exhaust head
end(Sym(
    "Exhaust head", "exhaust_head", 10, 10,
    T("Abgasstutzen", "Exhaust head", "Cabezal de escape", "Testa di scarico", "Tête d'échappement"),
    T("Abgasstutzen (Auspuffkopf) am Ende einer Abgas- oder Abdampfleitung nach ISO 10628, der Pfeil ins Freie; die Leitung klebt unten am Verbindungspunkt.",
      "Exhaust head at the end of an exhaust or exhaust steam line to ISO 10628, the arrow to atmosphere; the pipe glues to the connection point at the bottom.",
      "Cabezal de escape al final de una línea de escape según ISO 10628, la flecha a la atmósfera; la tubería se pega al punto de conexión abajo.",
      "Testa di scarico alla fine di una linea di scarico secondo ISO 10628, la freccia verso l'atmosfera; la tubazione si incolla al punto di connessione in basso.",
      "Tête d'échappement au bout d'une ligne d'échappement selon l'ISO 10628, la flèche vers l'atmosphère ; la tuyauterie se colle au point de connexion en bas."),
    T("Abgasstutzen, Auspuffstutzen, Auspuffkopf, Abdampfkopf, Abgas, ins Freie, ISO 10628",
      "exhaust head, exhaust outlet, exhaust stack head, exhaust steam, to atmosphere, ISO 10628",
      "cabezal de escape, salida de escape, escape a la atmósfera, vapor de escape, ISO 10628",
      "testa di scarico, uscita di scarico, scarico in atmosfera, vapore di scarico, ISO 10628",
      "tête d'échappement, sortie d'échappement, échappement à l'atmosphère, vapeur d'échappement, ISO 10628"),
    BELOW, [rect(2.5, 3, 7.5, 6.5), line((5, 0), (5, 3)), arrow((5, 6.5), (5, 10), length=2.0, width=1.6)], text="right",
    comment="Abgasstutzen (ISO 10628-2; Deutung): Kopf 5 x 3,5 mm auf der Leitung von unten, darüber der Pfeil ins\n"
            "Freie (Spitze im Teil Ink).  Ein Endstück.  Visio: Auspuffstutzen.",
))

# ---------------------------------------------------------------- open vent
end(Sym(
    "Open vent", "open_vent", 10, 10,
    T("Entlüftung, offen", "Open vent", "Venteo abierto", "Sfiato aperto", "Évent ouvert"),
    T("Offene Entlüftung ins Freie nach ISO 10628: das Rohrende als Bogen nach unten (Schwanenhals); die Leitung klebt unten am Verbindungspunkt.",
      "Open vent to atmosphere to ISO 10628: the pipe end bent downwards (gooseneck); the pipe glues to the connection point at the bottom.",
      "Venteo abierto a la atmósfera según ISO 10628: el extremo del tubo curvado hacia abajo (cuello de cisne); la tubería se pega al punto de conexión abajo.",
      "Sfiato aperto in atmosfera secondo ISO 10628: l'estremità del tubo curvata verso il basso (collo d'oca); la tubazione si incolla al punto di connessione in basso.",
      "Évent ouvert à l'atmosphère selon l'ISO 10628 : l'extrémité du tuyau recourbée vers le bas (col de cygne) ; la tuyauterie se colle au point de connexion en bas."),
    T("Entlüftung, Entlüftung offen, Lüftung, Schwanenhals, ins Freie, Entlüftungsrohr, ISO 10628",
      "open vent, vent, gooseneck, atmospheric vent, vent pipe, to atmosphere, ISO 10628",
      "venteo abierto, venteo, cuello de cisne, respiradero, a la atmósfera, ISO 10628",
      "sfiato aperto, sfiato, collo d'oca, sfiato atmosferico, in atmosfera, ISO 10628",
      "évent ouvert, évent, col de cygne, mise à l'atmosphère, tuyau d'évent, ISO 10628"),
    BELOW, [path([("M", 5, 0), ("L", 5, 7), ("A", 9, 7, 7, 9), ("L", 9, 5)])], text="right",
    comment="Offene Entlüftung (ISO 10628-2): die Leitung von unten bis 7 mm, dann ein Halbkreis r 2 mm nach rechts und\n"
            "2 mm nach unten (Schwanenhals).  Ein Endstück.  Visio: Entlüftung offen.",
))

# ---------------------------------------------------------------- siphon
SIPHON = Choice(
    "Form", T("Form", "Form", "Forma", "Forma", "Forme"),
    T("U-Bogen (Geruchsverschluss) oder Schleife (Wassersackrohr)", "U-bend (trap) or loop (pigtail)",
      "Curva en U (sifón) o bucle (cola de cerdo)", "Curva a U (sifone) o ricciolo", "Coude en U (siphon) ou boucle (queue de cochon)"),
    [T("U-Bogen", "U-bend", "Curva en U", "Curva a U", "Coude en U"),
     T("Schleife", "Loop", "Bucle", "Ricciolo", "Boucle")],
    0,
)
inline(Sym(
    "Siphon", "siphon", 10, 10,
    T("Siphon", "Siphon", "Sifón", "Sifone", "Siphon"),
    T("Siphon nach ISO 10628: die Leitung als U-Bogen (Geruchsverschluss) oder als Schleife (Wassersackrohr vor einem Manometer); setzt sich in die Leitung.",
      "Siphon to ISO 10628: the line as a U-bend (trap) or as a loop (pigtail before a pressure gauge); sits in the pipe.",
      "Sifón según ISO 10628: la línea en curva en U o en bucle (antes de un manómetro); se inserta en la tubería.",
      "Sifone secondo ISO 10628: la linea a curva a U o a ricciolo (prima di un manometro); si inserisce nella tubazione.",
      "Siphon selon l'ISO 10628 : la ligne en coude en U ou en boucle (avant un manomètre) ; s'insère dans la tuyauterie."),
    T("Siphon, Geruchsverschluss, Wassersack, Wassersackrohr, U-Bogen, Syphon, ISO 10628",
      "siphon, syphon, trap, U-bend, pigtail, gauge siphon, ISO 10628",
      "sifón, trampa, curva en U, sifón de manómetro, ISO 10628",
      "sifone, curva a U, ricciolo, sifone per manometro, ISO 10628",
      "siphon, coude en U, queue de cochon, siphon de manomètre, ISO 10628"),
    THROUGH,
    [path([("M", 0, 5), ("L", 2.5, 5), ("L", 2.5, 3), ("A", 7.5, 3, 5, 0.5), ("L", 7.5, 5), ("L", 10, 5)], show="User.Form=0"),
     line((0, 5), (10, 5), show="User.Form=1"),
     path([("M", 5, 5), ("A", 5, 9.5, 2.75, 7.25), ("A", 5, 5, 7.25, 7.25)], show="User.Form=1")],
    text="top", choices=[SIPHON],
    comment="Siphon (ISO 10628-2; Deutung): U-Bogen 5 mm breit, 4,5 mm tief unter der Leitung, oder eine Schleife\n"
            "r 2,25 mm über ihr.  Visio: Siphon.",
))

# ---------------------------------------------------------------- hydrant
end(Sym(
    "Hydrant", "hydrant", 10, 10,
    T("Hydrant", "Hydrant", "Hidrante", "Idrante", "Poteau d'incendie"),
    T("Hydrant (Überflurhydrant) am Ende einer Löschwasserleitung: der Körper mit Haube und zwei Abgängen; die Leitung klebt unten am Verbindungspunkt.",
      "Hydrant (pillar hydrant) at the end of a fire water line: the body with its bonnet and two outlets; the pipe glues to the connection point at the bottom.",
      "Hidrante (de columna) al final de una línea de agua contra incendios: el cuerpo con su sombrerete y dos salidas; la tubería se pega al punto de conexión abajo.",
      "Idrante (soprasuolo) alla fine di una linea antincendio: il corpo con la calotta e due uscite; la tubazione si incolla al punto di connessione in basso.",
      "Poteau d'incendie au bout d'une conduite d'eau d'incendie : le corps avec son chapeau et deux sorties ; la tuyauterie se colle au point de connexion en bas."),
    T("Hydrant, Überflurhydrant, Löschwasser, Feuerlöschhydrant, Wasserentnahme, Brandschutz",
      "hydrant, fire hydrant, pillar hydrant, fire water, standpipe, fire protection",
      "hidrante, hidrante de columna, boca de incendio, agua contra incendios, protección contra incendios",
      "idrante, idrante soprasuolo, colonnina antincendio, acqua antincendio, protezione antincendio",
      "poteau d'incendie, borne d'incendie, hydrant, eau d'incendie, protection incendie"),
    BELOW,
    [path([("M", 3, 1.5), ("L", 7, 1.5), ("L", 7, 6.5), ("A", 3, 6.5, 5, 8.5)], kind="body"),
     line((5, 0), (5, 1.5)), line((1, 4.5), (3, 4.5)), line((7, 4.5), (9, 4.5)),
     line((1, 3.5), (1, 5.5)), line((9, 3.5), (9, 5.5))],
    text="right",
    comment="Hydrant (eigene Darstellung, ISO 10628-2 hat kein Zeichen): Körper 4 x 5 mm mit halbrunder Haube, zwei\n"
            "Abgänge mit Kupplungsstrich, die Leitung von unten.  Ein Endstück.  Visio: Hydrant.",
))

# ---------------------------------------------------------------- spectacle blind
BLIND = Choice(
    "State", T("Stellung", "Position", "Posición", "Posizione", "Position"),
    T("Die volle Scheibe in der Leitung (geschlossen) oder der Ring (offen)",
      "The solid disc in the line (closed) or the ring (open)",
      "El disco lleno en la línea (cerrado) o el anillo (abierto)",
      "Il disco pieno nella linea (chiuso) o l'anello (aperto)",
      "Le disque plein dans la ligne (fermé) ou l'anneau (ouvert)"),
    [T("Geschlossen", "Closed", "Cerrado", "Chiuso", "Fermé"),
     T("Offen", "Open", "Abierto", "Aperto", "Ouvert")],
    0,
)
inline(Sym(
    "Spectacle blind", "spectacle_blind", 10, 10,
    T("Brillensteckscheibe", "Spectacle blind", "Brida en ocho", "Disco a occhiale", "Obturateur à lunette"),
    T("Brillensteckscheibe nach ISO 10628 zwischen zwei Flanschen: geschlossen die volle Scheibe in der Leitung, offen der Ring; setzt sich in die Leitung.",
      "Spectacle blind to ISO 10628 between two flanges: closed with the solid disc in the line, open with the ring; sits in the pipe.",
      "Brida en ocho según ISO 10628 entre dos bridas: cerrada con el disco lleno en la línea, abierta con el anillo; se inserta en la tubería.",
      "Disco a occhiale secondo ISO 10628 tra due flange: chiuso con il disco pieno nella linea, aperto con l'anello; si inserisce nella tubazione.",
      "Obturateur à lunette selon l'ISO 10628 entre deux brides : fermé avec le disque plein dans la ligne, ouvert avec l'anneau ; s'insère dans la tuyauterie."),
    T("Brillensteckscheibe, Steckscheibe, Brille, Blindscheibe, Flüssigkeitsdichtung, Absperrung, ISO 10628",
      "spectacle blind, figure-8 blind, blind, line blind, paddle blind, liquid seal, ISO 10628",
      "brida en ocho, junta ciega, disco ciego, figura 8, ISO 10628",
      "disco a occhiale, disco cieco, otturatore, chiusura a 8, ISO 10628",
      "obturateur à lunette, lunette, joint plein, disque plein, ISO 10628"),
    THROUGH,
    [line((0, 5), (3.25, 5)), line((3.25, 2.5), (3.25, 7.5)), line((6.75, 2.5), (6.75, 7.5)), line((6.75, 5), (10, 5)),
     line((5, 6.2), (5, 7.5)),
     circle(5, 5, 1.2, kind="ink", show="User.State=0"), circle(5, 8.6, 1.1, kind="cover", show="User.State=0"),
     circle(5, 5, 1.2, kind="cover", show="User.State=1"), circle(5, 8.6, 1.1, kind="ink", show="User.State=1")],
    text="top", choices=[BLIND],
    comment="Brillensteckscheibe (ISO 10628-2): zwischen zwei Flanschstrichen 5 mm (Abstand 3,5 mm) die Scheibe Ø 2,4 mm\n"
            "in der Leitung, darüber am Steg der Ring Ø 2,2 mm; geschlossen die Scheibe voll (Teil Ink) und der Ring\n"
            "getönt oben, offen umgekehrt.  Visio: Flüss.-Dicht. offen / geschl. (Steckscheibe offen / geschlossen).",
))

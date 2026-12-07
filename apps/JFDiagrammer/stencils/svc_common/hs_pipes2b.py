# hs_pipes2b.py -- (JD44) the masters of "Rohre und Ventile – Rohre 2" (stencils/piping_pipes2, SH-202) for
# make_services.py, second part: the rest of the pipe joints and pipe parts of Visio's list.  What SH-091
# (JD38's pid_valves) has is shared (same drawing and code, a NameU of its own); new after DIN 2429-2:
# the bell socket and the outlet.  Joints and fittings sit in the pipe they are dropped on, the end
# pieces (outlet, funnel, vent, hydrant, drain silencer) take a pipe end at their connection point.

from make_pid import T, Sym, line, body, ink, arrow
from pv_parts import d, shared

SYMBOLS = []
CAT = "Building;Fitting"


def sh(module, nu, new, file, visio, words="", **kw):
    SYMBOLS.append(shared(module, nu, new, file, CAT, "SH-202", visio, words, **kw))


sh("sym_valves3", "Pipe joint", "Building pipe joint", "pipe_joint",
   "Allgemeine Verbindung, Stumpfgeschweißt, Gelötet, Schraubverbindung, Schweißmuffe, Drehgelenk (die Art der\n"
   "Verbindung im Kontextmenü)",
   words="Allgemeine Verbindung, Stumpfgeschweißt, Gelötet")
sh("sym_valves3", "Bursting disc", "Building bursting disc", "bursting_disc", "Berstscheibe")
sh("sym_valves3", "Flame arrester", "Building flame arrester", "flame_arrester", "Flammensperre")
sh("sym_valves3", "Pipe filter", "Building pipe filter", "pipe_filter", "Filter")
sh("sym_valves3", "Separator", "Building separator", "separator", "Abscheider")
sh("sym_valves3", "Silencer", "Building silencer", "silencer", "Schalldämpfer")
sh("sym_valves3", "Drain silencer", "Building drain silencer", "drain_silencer", "Abflussdämpfer",
   words="Abflussdämpfer")
sh("sym_valves3", "Funnel", "Building funnel", "funnel", "Trichter")
sh("sym_valves3", "Spectacle blind", "Building spectacle blind", "spectacle_blind", "Flüss.-Dicht. offen / geschl. (Stellung im Kontextmenü)",
   words="Flüss.-Dicht. offen, Flüss.-Dicht. geschl.")
sh("sym_valves3", "Open vent", "Building open vent", "open_vent", "Offene Entlüftung",
   words="Offene Entlüftung")
sh("sym_valves3", "Hydrant", "Building hydrant", "hydrant", "Hydrant")

THROUGH = [(0, 5, "L"), (10, 5, "R")]
SYMBOLS.append(Sym(
    "Building bell socket", "bell_socket", 10, 10,
    T("Glockenmuffe", "Bell socket", "Enchufe de campana", "Bicchiere a campana", "Emboîtement à tulipe"),
    d("Glockenmuffe nach DIN 2429-2: das Rohrende weitet sich kegelig zur Muffe, das nächste Rohr steckt darin.",
      "Bell socket to DIN 2429-2: the pipe end widens conically into a socket, the next pipe sits in it.",
      "Enchufe de campana según DIN 2429-2: el extremo del tubo se ensancha en cono hasta el enchufe y el siguiente tubo entra en él.",
      "Bicchiere a campana secondo DIN 2429-2: l'estremità del tubo si allarga a cono nel bicchiere, il tubo successivo vi entra.",
      "Emboîtement à tulipe selon DIN 2429-2 : le bout du tuyau s'évase en cône jusqu'à l'emboîtement, le tuyau suivant y entre."),
    T("Glockenmuffe, Glockenförmige Ausweitung, Muffe, Steckmuffe, Muffenrohr", "bell socket, bell and spigot, bell end, socket",
      "enchufe de campana, campana y espiga", "bicchiere a campana, giunto a bicchiere", "tulipe, emboîtement, bout mâle et femelle"),
    THROUGH,
    [line((0, 5), (2.5, 5)), line((2.5, 5), (4.5, 7.5), (7.5, 7.5)), line((2.5, 5), (4.5, 2.5), (7.5, 2.5)), line((5.5, 5), (10, 5))],
    text="top", kind="inline", categories=CAT,
    comment="Glockenmuffe (SH-202, Visio: Glockenförmige Ausweitung; DIN 2429-2, Deutung): das Rohr von links weitet sich\n"
            "kegelig auf 5 mm und läuft 3 mm parallel weiter (die Muffe), das Spitzende von rechts steckt bis 5,5 mm darin.\n"
            "Zum Unterschied von der Muffe (Klammer) und JD38s Muffenverbindung (Halbkreis).  Die Glocke am Rohrende\n"
            "(Einlaufglocke) ist JD38s, in pid_valves.",
))
SYMBOLS.append(Sym(
    "Building outlet", "outlet", 10, 10,
    T("Auslass", "Outlet", "Salida", "Uscita", "Sortie"),
    T("Auslassöffnung am Ende einer Leitung: die offene Mündung mit dem Pfeil des Austritts; die Leitung klebt links am Verbindungspunkt.",
      "Outlet opening at the end of a pipe: the open mouth with the arrow of the discharge; the pipe glues to the connection point on the left.",
      "Abertura de salida al final de una tubería: la boca abierta con la flecha de descarga; la tubería se pega a la izquierda.",
      "Apertura di uscita alla fine di una tubazione: la bocca aperta con la freccia di scarico; il tubo si incolla a sinistra.",
      "Ouverture de sortie en bout de tuyauterie : la bouche ouverte avec la flèche de sortie ; le tuyau se colle à gauche."),
    T("Auslass, Auslassöffnung, Austritt, Mündung, Ausmündung, Ablauf", "outlet, discharge, outlet opening, open end",
      "salida, descarga, boca", "uscita, scarico, bocca", "sortie, décharge, bouche"),
    [(0, 5, "L")],
    [line((0, 5), (3.5, 5)), body((3.5, 3.75), (6.5, 2.5), (6.5, 7.5), (3.5, 6.25)), arrow((6.5, 5), (10, 5), length=2.0, width=1.6)],
    text="top", kind="symbol", categories=CAT,
    comment="Auslass (SH-202, Visio: Auslassöffnung; Deutung): die Leitung von links (der Punkt), die Mündung als getöntes\n"
            "Trapez, das sich von 2,5 auf 5 mm öffnet, der Pfeil des Austritts (Spitze im Teil Ink).  Ein Endstück.",
))

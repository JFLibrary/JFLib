# hs_pipes2.py -- (JD44) the masters of "Rohre und Ventile – Rohre 2" (stencils/piping_pipes2, SH-202) for
# make_services.py, first part (probe sheet): pipe joints and pipe parts.  Visio's list repeats the
# fittings of SH-091 (JD38's pid_valves): those are shared (same drawing, NameU of its own); the
# sockets are new, after DIN 2429-2.  Joints and fittings sit in the pipe they are dropped on, the closure
# takes a pipe end.  The rest of Visio's list is in hs_pipes2b.py.

from make_pid import T, Sym, line, body, rect
from pv_parts import shared

SYMBOLS = []
CAT = "Building;Fitting"


def sh(module, nu, new, file, visio, words="", **kw):
    SYMBOLS.append(shared(module, nu, new, file, CAT, "SH-202", visio, words, **kw))


sh("sym_valves", "Flanged joint", "Building flanged joint", "flanged_joint",
   "Geflanscht/geschraubt, Elektrisch verbunden, Elektrisch isoliert (im Kontextmenü)",
   words="Geflanscht/geschraubt, Elektrisch verbunden, Elektrisch isoliert")
sh("sym_valves3", "Pipe closure", "Building pipe closure", "pipe_closure",
   "Rohrverschluss 1 (Stopfen), 2 (Blindflansch), Rohrverschluss 3 = Rohrkappe (Kappe); die Form im Kontextmenü",
   words="Rohrverschluss 1, Rohrverschluss 2, Rohrverschluss 3")
sh("sym_valves3", "Y-strainer", "Building Y-strainer", "y_strainer", "Y-Filter",
   words="Y-Filter")
sh("sym_valves3", "Siphon", "Building siphon", "siphon", "Siphon")

THROUGH = [(0, 5, "L"), (10, 5, "R")]
SYMBOLS.append(Sym(
    "Socket", "socket", 10, 10,
    T("Muffe", "Socket", "Manguito", "Manicotto", "Manchon"),
    T("Muffenverbindung nach DIN 2429-2: die Leitung steckt in der Muffe; setzt sich in die Leitung, auf die sie fällt.",
      "Socket joint to DIN 2429-2: the pipe sits in the socket; sits in the pipe it is dropped on.",
      "Unión de manguito según DIN 2429-2: el tubo entra en el manguito; se inserta en la tubería sobre la que cae.",
      "Giunto a manicotto secondo DIN 2429-2: il tubo entra nel manicotto; si inserisce nella tubazione su cui cade.",
      "Raccord à manchon selon DIN 2429-2 : le tuyau entre dans le manchon ; s'insère dans la tuyauterie sur laquelle il tombe."),
    T("Muffe, Muffenverbindung, Steckmuffe, Rohrverbindung, DIN 2429", "socket, socket joint, spigot and socket, pipe joint",
      "manguito, unión de enchufe", "manicotto, giunto a bicchiere", "manchon, emboîtement"),
    THROUGH, [line((0, 5), (10, 5)), line((6, 2), (4, 2), (4, 8), (6, 8))], text="top", kind="inline", categories=CAT,
    comment="Muffe (SH-202, Visio: Muffe): die Leitung, rechts in einer offenen Klammer (Muffe nach DIN 2429-2, Deutung).",
))
SYMBOLS.append(Sym(
    "Sleeve coupling", "sleeve", 10, 10,
    T("Überschiebmuffe", "Sleeve coupling", "Manguito deslizante", "Manicotto scorrevole", "Manchon coulissant"),
    T("Überschiebmuffe nach DIN 2429-2: eine Hülse über beiden Rohrenden; setzt sich in die Leitung, auf die sie fällt.",
      "Sleeve coupling to DIN 2429-2: a sleeve over both pipe ends; sits in the pipe it is dropped on.",
      "Manguito deslizante según DIN 2429-2: un casquillo sobre ambos extremos; se inserta en la tubería sobre la que cae.",
      "Manicotto scorrevole secondo DIN 2429-2: un manicotto sopra entrambe le estremità; si inserisce nella tubazione su cui cade.",
      "Manchon coulissant selon DIN 2429-2 : une douille sur les deux extrémités ; s'insère dans la tuyauterie sur laquelle il tombe."),
    T("Überschiebmuffe, Schiebemuffe, Reparaturmuffe, Rohrverbindung, DIN 2429", "sleeve coupling, slip coupling, repair coupling",
      "manguito deslizante, reparación", "manicotto scorrevole, riparazione", "manchon coulissant, réparation"),
    THROUGH, [line((0, 5), (3, 5)), line((7, 5), (10, 5)), rect(3, 3, 7, 7)], text="top", kind="inline", categories=CAT,
    comment="Überschiebmuffe (SH-202): Hülse 4 x 4 mm über der Stoßstelle (Deutung).",
))

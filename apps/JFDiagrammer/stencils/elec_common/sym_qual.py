# sym_qual.py -- (JD35) the symbols of "Kennzeichen und Schaltgruppen" (stencils/elec_qualifying,
# SH-059) for make_electrical.py, first part (probe sheet): connection qualifiers of windings after
# IEC 60617-6 in its DIN EN form (F14), drawn anew.  Qualifiers stand on their own (no terminals): they
# are laid into or beside another symbol.  Coordinates in mm inside the box (x right, y up).

from make_electrical import T, Sym
from sym_trafo import star, delta, zigzag

SYMBOLS = []
CAT = "Electrical;Qualifier"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def qual(nameu, file, names, desc, keys, draw, comment):
    return add(Sym(nameu, file, 10, 10, names, desc, keys, [], draw, text="right", objtype=0, comment=comment))


qual("Star connection", "star",
     T("Sternschaltung", "Star connection", "Conexión en estrella", "Collegamento a stella", "Couplage en étoile"),
     T("Kennzeichen Sternschaltung (dreiphasig) nach IEC 60617-6, zum Einsetzen in Wicklungen und Transformatoren.",
       "Qualifier star connection (three-phase) to IEC 60617-6, to put into windings and transformers.",
       "Símbolo de conexión en estrella (trifásica) según IEC 60617-6, para devanados y transformadores.",
       "Simbolo di collegamento a stella (trifase) secondo IEC 60617-6, per avvolgimenti e trasformatori.",
       "Symbole du couplage en étoile (triphasé) selon la CEI 60617-6, pour enroulements et transformateurs."),
     T("Stern, Sternschaltung, Y, dreiphasig, 3-Phasen, Schaltgruppe, IEC 60617-6",
       "star, star connection, wye, Y, three-phase, vector group, IEC 60617-6",
       "estrella, conexión en estrella, Y, trifásica, grupo de conexión, IEC 60617-6",
       "stella, collegamento a stella, Y, trifase, gruppo vettoriale, IEC 60617-6",
       "étoile, couplage en étoile, Y, triphasé, couplage, CEI 60617-6"),
     star(5, 4.4, 4.2),
     "Sternschaltung (IEC 60617-6, Schaltungen von Wicklungen): drei Striche aus der Mitte, einer nach oben.\n"
     "Visios „3-Phasen-Stern“.")

qual("Delta connection", "delta",
     T("Dreieckschaltung", "Delta connection", "Conexión en triángulo", "Collegamento a triangolo", "Couplage en triangle"),
     T("Kennzeichen Dreieckschaltung (dreiphasig) nach IEC 60617-6, zum Einsetzen in Wicklungen und Transformatoren.",
       "Qualifier delta connection (three-phase) to IEC 60617-6, to put into windings and transformers.",
       "Símbolo de conexión en triángulo (trifásica) según IEC 60617-6, para devanados y transformadores.",
       "Simbolo di collegamento a triangolo (trifase) secondo IEC 60617-6, per avvolgimenti e trasformatori.",
       "Symbole du couplage en triangle (triphasé) selon la CEI 60617-6, pour enroulements et transformateurs."),
     T("Dreieck, Dreieckschaltung, D, dreiphasig, 3-Phasen, Schaltgruppe, IEC 60617-6",
       "delta, delta connection, triangle, D, three-phase, vector group, IEC 60617-6",
       "triángulo, conexión en triángulo, D, trifásica, grupo de conexión, IEC 60617-6",
       "triangolo, collegamento a triangolo, D, trifase, gruppo vettoriale, IEC 60617-6",
       "triangle, couplage en triangle, D, triphasé, couplage, CEI 60617-6"),
     delta(5, 4.4, 4.6),
     "Dreieckschaltung (IEC 60617-6): ein gleichseitiges Dreieck mit der Spitze nach oben.  Visios\n"
     "„3-Phasen Dreieck 1“; die Varianten 2-4 (gedreht, offen) folgen.")

qual("Zigzag connection", "zigzag",
     T("Zickzackschaltung", "Zigzag connection", "Conexión en zigzag", "Collegamento a zigzag", "Couplage en zigzag"),
     T("Kennzeichen Zickzackschaltung (dreiphasig) nach IEC 60617-6: ein Stern mit geknickten Armen.",
       "Qualifier zigzag (interconnected star) connection to IEC 60617-6: a star with bent arms.",
       "Símbolo de conexión en zigzag según IEC 60617-6: una estrella con brazos doblados.",
       "Simbolo di collegamento a zigzag secondo IEC 60617-6: una stella con bracci piegati.",
       "Symbole du couplage en zigzag selon la CEI 60617-6 : une étoile aux bras coudés."),
     T("Zickzack, Zickzackschaltung, Z, dreiphasig, Schaltgruppe, IEC 60617-6",
       "zigzag, interconnected star, Z, three-phase, vector group, IEC 60617-6",
       "zigzag, conexión en zigzag, Z, trifásica, grupo de conexión, IEC 60617-6",
       "zigzag, collegamento a zigzag, Z, trifase, gruppo vettoriale, IEC 60617-6",
       "zigzag, couplage en zigzag, Z, triphasé, couplage, CEI 60617-6"),
     zigzag(5, 4.4, 4.6),
     "Zickzackschaltung (IEC 60617-6): ein Stern, dessen Arme in der Mitte um 60 Grad abknicken.  Visios\n"
     "„3-Phasen Zickzack“.")

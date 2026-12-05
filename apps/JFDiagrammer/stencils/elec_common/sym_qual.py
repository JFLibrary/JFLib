# sym_qual.py -- (JD35) the symbols of "Kennzeichen und Schaltgruppen" (stencils/elec_qualifying,
# SH-059) for make_electrical.py, first part (probe sheet): connection qualifiers of windings after
# IEC 60617-6 in its DIN EN form (F14), drawn anew.  Qualifiers stand on their own (no terminals): they
# are laid into or beside another symbol.  Coordinates in mm inside the box (x right, y up).
# (JD35, second part) the star got the neutral brought out as a variant, the delta its open forms
# (open delta, V connection) and the centre tap; the other qualifiers are in sym_qual2.py.

import math

from make_electrical import T, Sym, Choice, line
from sym_trafo import star, zigzag

SYMBOLS = []
CAT = "Electrical;Qualifier"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def qual(nameu, file, names, desc, keys, draw, comment, choices=()):
    return add(Sym(nameu, file, 10, 10, names, desc, keys, [], draw, text="right", objtype=0, comment=comment,
                   choices=choices))


def r3(v):
    return round(v, 3)


# ---------------------------------------------------------------- star, neutral brought out (06-02)
NEUTRAL = Choice("Neutral", T("Sternpunkt", "Neutral", "Neutro", "Neutro", "Neutre"),
                 T("Sternpunkt herausgeführt (Dreiphasen-Vierleiter): ein Strich aus der Mitte nach unten",
                   "Neutral brought out (three-phase four-wire): a stroke from the centre downwards",
                   "Neutro accesible (trifásica de cuatro hilos): un trazo desde el centro hacia abajo",
                   "Neutro accessibile (trifase a quattro fili): un tratto dal centro verso il basso",
                   "Neutre sorti (triphasé à quatre fils) : un trait du centre vers le bas"),
                 None, 0,
                 T("Sternpunkt herausgeführt", "Neutral brought out", "Neutro accesible", "Neutro accessibile", "Neutre sorti"))

# ---------------------------------------------------------------- delta and its open forms (06-02)
DX, DY, DR = 5, 4.4, 4.6
_tri = [(r3(DX + DR * math.cos(math.radians(d))), r3(DY + DR * math.sin(math.radians(d)))) for d in (90, 210, 330)]
_top, _bl, _br = _tri
_vb = (5, 1.6)                                     # the V's point, its arms 7.5 mm at 30 degrees off the vertical
_vl, _vr = (r3(5 - 7.5 * 0.5), r3(1.6 + 7.5 * math.sqrt(3) / 2)), (r3(5 + 7.5 * 0.5), r3(1.6 + 7.5 * math.sqrt(3) / 2))
DELTA_FORM = Choice("Form", T("Form", "Form", "Forma", "Forma", "Forme"),
                    T("Geschlossenes Dreieck, offenes Dreieck, V-Schaltung oder Dreieck mit Mittelanzapfung (Vierleiter)",
                      "Closed delta, open delta, V connection or delta with a centre tap (four-wire)",
                      "Triángulo cerrado, triángulo abierto, conexión en V o triángulo con toma central (cuatro hilos)",
                      "Triangolo chiuso, triangolo aperto, collegamento a V o triangolo con presa centrale (quattro fili)",
                      "Triangle fermé, triangle ouvert, couplage en V ou triangle avec prise médiane (quatre fils)"),
                    [T("Geschlossen", "Closed", "Cerrado", "Chiuso", "Fermé"),
                     T("Offenes Dreieck", "Open delta", "Triángulo abierto", "Triangolo aperto", "Triangle ouvert"),
                     T("V-Schaltung", "V connection", "Conexión en V", "Collegamento a V", "Couplage en V"),
                     T("Mit Mittelanzapfung", "With centre tap", "Con toma central", "Con presa centrale", "Avec prise médiane")])
delta_forms = [line(_top, _bl, _br, _top, show="User.Form=0"),
               line((3.9, _bl[1]), _bl, _top, _br, (6.1, _br[1]), show="User.Form=1"),
               line(_vl, _vb, _vr, show="User.Form=2"),
               line(_top, _bl, _br, _top, show="User.Form=3"), line((5, _bl[1]), (5, 0.3), show="User.Form=3")]


qual("Star connection", "star",
     T("Sternschaltung", "Star connection", "Conexión en estrella", "Collegamento a stella", "Couplage en étoile"),
     T("Kennzeichen Sternschaltung (dreiphasig) nach IEC 60617-6, zum Einsetzen in Wicklungen und Transformatoren.",
       "Qualifier star connection (three-phase) to IEC 60617-6, to put into windings and transformers.",
       "Símbolo de conexión en estrella (trifásica) según IEC 60617-6, para devanados y transformadores.",
       "Simbolo di collegamento a stella (trifase) secondo IEC 60617-6, per avvolgimenti e trasformatori.",
       "Symbole du couplage en étoile (triphasé) selon la CEI 60617-6, pour enroulements et transformateurs."),
     T("Stern, Sternschaltung, Y, Sternpunkt, Vierleiter, dreiphasig, Schaltgruppe, IEC 60617-6",
       "star, star connection, wye, neutral, four-wire, three-phase, vector group, IEC 60617-6",
       "estrella, conexión en estrella, Y, neutro, cuatro hilos, trifásica, IEC 60617-6",
       "stella, collegamento a stella, Y, neutro, quattro fili, trifase, IEC 60617-6",
       "étoile, couplage en étoile, Y, neutre, quatre fils, triphasé, CEI 60617-6"),
     star(5, 4.4, 4.2) + [line((5, 4.4), (5, 0.2), show="User.Neutral=1")],
     "Sternschaltung (IEC 60617-6, Schaltungen von Wicklungen): drei Striche aus der Mitte, einer nach oben.\n"
     "Kontextmenü „Sternpunkt herausgeführt“ (Dreiphasen-Vierleiter): ein vierter Strich aus der Mitte nach\n"
     "unten.  Visios „3-Phasen-Stern“ und „3-Phasen 4-Draht“.  Unsicher: die Form des herausgeführten\n"
     "Sternpunkts (eigene Annahme, wie bei der Maschine mit Sternpunkt in sym_rot2.py).",
     choices=[NEUTRAL])

qual("Delta connection", "delta",
     T("Dreieckschaltung", "Delta connection", "Conexión en triángulo", "Collegamento a triangolo", "Couplage en triangle"),
     T("Kennzeichen Dreieckschaltung (dreiphasig) nach IEC 60617-6, zum Einsetzen in Wicklungen und Transformatoren.",
       "Qualifier delta connection (three-phase) to IEC 60617-6, to put into windings and transformers.",
       "Símbolo de conexión en triángulo (trifásica) según IEC 60617-6, para devanados y transformadores.",
       "Simbolo di collegamento a triangolo (trifase) secondo IEC 60617-6, per avvolgimenti e trasformatori.",
       "Symbole du couplage en triangle (triphasé) selon la CEI 60617-6, pour enroulements et transformateurs."),
     T("Dreieck, Dreieckschaltung, offenes Dreieck, V-Schaltung, Mittelanzapfung, dreiphasig, Schaltgruppe, IEC 60617-6",
       "delta, delta connection, open delta, V connection, centre tap, three-phase, vector group, IEC 60617-6",
       "triángulo, conexión en triángulo, triángulo abierto, conexión en V, toma central, trifásica, IEC 60617-6",
       "triangolo, collegamento a triangolo, triangolo aperto, collegamento a V, presa centrale, trifase, IEC 60617-6",
       "triangle, couplage en triangle, triangle ouvert, couplage en V, prise médiane, triphasé, CEI 60617-6"),
     delta_forms,
     "Dreieckschaltung (IEC 60617-6): ein gleichseitiges Dreieck mit der Spitze nach oben.  Form im\n"
     "Kontextmenü: geschlossen; offenes Dreieck (die Grundseite in der Mitte 2,2 mm offen); V-Schaltung (60\n"
     "Grad, die Spitze unten, Schenkel 7,5 mm); mit Mittelanzapfung (Vierleiter-Dreieck, ein Strich aus der\n"
     "Mitte der Grundseite nach unten).  Visios „3-Phasen Dreieck 1“ bis „4“ und „3-Phasen (V)“; Visios\n"
     "geerdete Fassungen (IEEE 315) entfallen, die Erde ist bei IEC ein eigenes Symbol.  Unsicher: ob IEC\n"
     "60617-6 das Dreieck mit Mittelanzapfung als eigenes Kennzeichen führt.",
     choices=[DELTA_FORM])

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

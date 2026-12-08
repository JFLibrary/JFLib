# sym_metro2.py -- (JD48) SH-218 Stadtbahn, second part: the transfer station, the stop callout and the 45-degree
# curve.
#
# The transfer station is a 1-D capsule (as Visio's): its ends sit on the stations of two lines, its thickness the
# diameter of a station, white with the dark ring of the stations.  The stop callout is a 1-D leader: its begin glues
# to a station (a connection point in its middle), the name stands at its end.  The curve is the road's 45-degree curve
# (sym_roads2.curve45) in the variant colour.

from dcommon import kw, junction, junction_user, master, moveto, lineto, arcto, PL, pS, LIGHT, DARK, DOCK_METRO, METRO_KW, more
from sym_roads2 import curve45


def transfer_station():
    m = master("metro_transfer", "Metro transfer station",
               kw("Umsteigestation", "Transfer station", "Estación de transbordo", "Stazione di interscambio", "Station de correspondance"),
               kw("Umsteigestation: eine Kapsel zwischen den Stationen zweier Linien; Anfang und Ende auf die Stationen ziehen.",
                  "Transfer station: a capsule between the stations of two lines; drag its begin and end onto the stations.",
                  "Estación de transbordo: una cápsula entre las estaciones de dos líneas; arrastre inicio y fin sobre ellas.",
                  "Stazione di interscambio: una capsula tra le stazioni di due linee; trascinare inizio e fine sulle stazioni.",
                  "Station de correspondance : une capsule entre les stations de deux lignes ; glisser début et fin sur les stations."),
               more(kw("Umsteigen, Umsteigestation, Knoten, Station", "transfer, interchange, connection, station", "transbordo, correspondencia",
                       "interscambio, coincidenza", "correspondance, échange"), METRO_KW),
               "Umsteigestation (SH-218, JD48): 1D-Kapsel, Dicke 4 mm (der Durchmesser einer Station, Papiergröße), weiß mit dem\n"
               "dunklen Ring der Stationen, die Halbkreise um Anfang und Ende; die Enden kleben an Verbindungspunkte (die Mitte\n"
               "einer Station); der Name neben der Mitte, aufrecht.", text_style="Normal")
    m.cells(BeginX=PL(3), BeginY=PL(3), EndX=PL(3), EndY=PL(11), Height=pS(4, 0.16), FillForegnd=LIGHT, FillBkgnd=LIGHT,
            FillPattern="1", LineColor=DARK, LineWeight="1.25 pt", LinePattern="1", ShdwPattern="0", BeginArrow="0", EndArrow="0",
            TxtPinX="Width*0.5", TxtPinY="-1 mm*User.S", TxtWidth="30 mm*User.S", TxtHeight=pS(4), TxtLocPinX="0 mm",
            TxtLocPinY="TxtHeight*0.5", TxtAngle="-Angle", VerticalAlign="1")
    m.raw("[User]\n# Zeichnungseinheiten je Papiereinheit\nS: Value = ThePage!DrawingScale/ThePage!PageScale\n")
    m.paras([{"HorzAlign": "0"}])
    m.chars([{"Size": "6 pt"}])
    m.geom([moveto("0", "0"), lineto("Width", "0"), arcto("Width", "Height", "Height*0.5"), lineto("0", "Height"),
            arcto("0", "0", "Height*0.5")], comment="die Kapsel: halbe Kreise um Anfang und Ende")
    return m


def stop_callout():
    m = master("metro_callout", "Metro stop callout",
               kw("Haltestellenbeschriftung", "Stop callout", "Rótulo de parada", "Etichetta fermata", "Étiquette d'arrêt"),
               kw("Name einer Haltestelle mit Hinweislinie; den Anfang an eine Station kleben, den Namen ans Ende schieben.",
                  "Name of a stop with a leader; glue its begin to a station, move the name with its end.",
                  "Nombre de una parada con línea de referencia; pegue el inicio a una estación.",
                  "Nome di una fermata con linea di richiamo; incollare l'inizio a una stazione.",
                  "Nom d'un arrêt avec ligne de rappel ; coller le début à une station."),
               more(kw("Beschriftung, Haltestelle, Name, Hinweis", "callout, stop, name, label", "rótulo, parada, nombre",
                       "etichetta, fermata, nome", "étiquette, arrêt, nom"), METRO_KW),
               "Haltestellenbeschriftung (SH-218, JD48): 1D-Hinweislinie, dunkel und dünn, der Name links bzw. rechts vom Ende\n"
               "(je nach Richtung) und immer aufrecht.", line_style="Connector", text_style="Normal",
               text=kw("Haltestelle", "Stop", "Parada", "Fermata", "Arrêt"))
    m.cells(BeginX=PL(0), BeginY=PL(0), EndX=PL(8), EndY=PL(5), Height=pS(4, 0.16), LineColor=DARK, LineWeight="0.5 pt",
            LinePattern="1", BeginArrow="0", EndArrow="0", FillPattern="0", ShdwPattern="0",
            TxtPinX="Width+1 mm*User.S", TxtPinY="Height*0.5", TxtWidth="30 mm*User.S", TxtHeight=pS(4),
            TxtLocPinX="IF(COS(Angle)>=0,0 mm,TxtWidth)", TxtLocPinY="TxtHeight*0.5", TxtAngle="-Angle", VerticalAlign="1")
    m.raw("[User]\n# Zeichnungseinheiten je Papiereinheit\nS: Value = ThePage!DrawingScale/ThePage!PageScale\n")
    m.paras([{"HorzAlign": "IF(COS(Angle)>=0,0,2)"}])
    m.chars([{"Size": "6 pt"}])
    m.geom([moveto("0", "Height*0.5"), lineto("Width", "Height*0.5")], nofill=True, comment="die Hinweislinie")
    return m


def curve_2():
    m = junction("metro_curve_2", "Metro curve 2",
                 kw("Stadtbahnkurve 2", "Metro curve 2", "Curva de metro 2", "Curva metropolitana 2", "Courbe de métro 2"),
                 kw("Kurve einer Linie um 45 Grad; Linien kleben an ihren Enden, die Breite folgt den Shape-Daten.",
                    "45-degree curve of a line; lines glue to its ends, the width follows the shape data.",
                    "Curva de 45 grados; las líneas se pegan a sus extremos.",
                    "Curva a 45 gradi; le linee si incollano alle sue estremità.",
                    "Courbe à 45 degrés ; les lignes se collent à ses extrémités."),
                 kw("Kurve, Bogen, 45 Grad, schräg", "curve, bend, 45 degrees, diagonal", "curva, 45 grados", "curva, 45 gradi",
                    "courbe, 45 degrés"),
                 "Stadtbahnkurve 2 (SH-218, JD48): Achtelkreis wie Kurve 2 der Straßen, in der Variantenfarbe; der Radius folgt\n"
                 "der Höhe.", 5.0, 10, kind=DOCK_METRO, width=2.0, presets=((1.2, 0.05), (2, 0.08), (3, 0.12)))
    junction_user(m, 2)
    curve45(m)
    return m


SYMBOLS = [transfer_station(), stop_callout(), curve_2()]

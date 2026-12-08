# sym_landmarks.py -- (JD48) SH-217 Markante Gebäude, first part (the probe sheet): 3-D symbols for directions maps.
#
# The drawings are own SVGs in the oblique view of JD37 (symbols/draw3d.py: front face true to shape, depth up and
# to the right at 45 degrees, light from the upper left) on the grid 64 x 48, in the five tone colours (screen, top,
# front, side, deep) and the fixed outline (ink); icon3d_common/tones.inc makes the tones of the shape's fill, the
# variant colour of its quick style (colour: 100 buildings, 101 nature and water, 102 traffic, 103 destination,
# 104 public buildings, 105 commerce, 106 industry).  The master is 14 x 10.5 mm (US 0.56 x 0.42 in), its name under
# the symbol, a yellow handle moves the name (as Visio's landmarks).

from draw3d import svg, box, prism, poly, rect, circle, line, path, ellipse
from dcommon import kw, svg_master, text_handle, more

LM_KW = kw("Wegbeschreibung, Karte, Gebäude, Orientierungspunkt", "directions, map, building, landmark", "indicaciones, mapa, edificio",
           "indicazioni, mappa, edificio", "itinéraire, carte, bâtiment, repère")


def landmark(file, name_u, names, what, keywords, comment, body, colour):
    prompts = {"de": f"{names['de']}: {what['de']}; der gelbe Punkt verschiebt den Namen.",
               "en": f"{names['en']}: {what['en']}; the yellow handle moves the name.",
               "es": f"{names['es']}: {what['es']}; el punto amarillo mueve el nombre.",
               "it": f"{names['it']}: {what['it']}; il punto giallo sposta il nome.",
               "fr": f"{names['fr']} : {what['fr']} ; la poignée jaune déplace le nom."}
    m = svg_master(file, name_u, names, prompts, more(keywords, LM_KW), comment, svg(f"{names['en']}, 3-D landmark", body), 14, 10.5,
                   colour=colour, text=names)
    text_handle(m)
    m.cells(BeginArrow="0", EndArrow="0", QuickStyleType="3", QuickStyleFillMatrix="100", QuickStyleFontMatrix="100",
            QuickStyleLineMatrix="100")
    m.connections([("Width*0.5", "0", "0", "1"), ("Width", "Height*0.5", "-1", "0"), ("Width*0.5", "Height", "0", "-1"),
                   ("0", "Height*0.5", "1", "0")])
    return m


def train_station():
    b = box(14, 24, 40, 16, 8)                       # the hall
    b += prism([(14, 24), (34, 12), (54, 24)], 8, faces={0: "top", 1: "top"})   # the gable over it
    b += rect(29, 30, 10, 10, "deep")                 # the gate
    b += rect(18, 29, 6, 5, "screen", width=0.75) + rect(44, 29, 6, 5, "screen", width=0.75)
    b += box(4, 16, 8, 24, 5)                         # the clock tower
    b += circle(8, 21, 2.4, "screen", width=0.75)
    b += line([(8, 21), (8, 19.4)], width=0.75) + line([(8, 21), (9.2, 21)], width=0.75)
    return landmark("lm_train_station", "Map train station",
                    kw("Bahnhof", "Train station", "Estación de tren", "Stazione ferroviaria", "Gare"),
                    kw("Bahnhof mit Halle und Uhrturm", "a station with its hall and clock tower", "estación con nave y torre del reloj",
                       "stazione con atrio e torre dell'orologio", "gare avec halle et tour de l'horloge"),
                    kw("Bahnhof, Zug, Bahn, Station", "train station, railway station, train", "estación, tren", "stazione, treno",
                       "gare, train"),
                    "Bahnhof (SH-217, JD48): Halle mit Giebel und Tor, Uhrturm links (eigene Zeichnung).", b, 102)


def town_hall():
    b = box(8, 24, 44, 16, 8)                         # the wings
    b += box(24, 10, 12, 30, 6)                        # the tower
    b += prism([(24, 10), (30, 3), (36, 10)], 6, faces={0: "top", 1: "top"})   # the tower's roof
    b += rect(27, 32, 6, 8, "deep")
    for x in (11, 17, 40, 46):
        b += rect(x, 28, 3.5, 5, "screen", width=0.6)
    b += circle(30, 16, 2.2, "screen", width=0.6)
    return landmark("lm_town_hall", "Map town hall",
                    kw("Rathaus", "Town hall", "Ayuntamiento", "Municipio", "Mairie"),
                    kw("Rathaus mit Turm", "the town hall with its tower", "el ayuntamiento con su torre", "il municipio con la torre",
                       "la mairie avec sa tour"),
                    kw("Rathaus, Stadtverwaltung, Bürgeramt", "town hall, city hall, council", "ayuntamiento, alcaldía", "municipio, comune",
                       "mairie, hôtel de ville"),
                    "Rathaus (SH-217, JD48): zwei Flügel, Mittelturm mit Uhr und Dach (eigene Zeichnung).", b, 104)


def petrol_station():
    b = box(6, 14, 46, 4, 10, top="top", front="side", side="deep")   # the canopy
    b += rect(10, 18, 3, 22, "front") + rect(45, 18, 3, 22, "front")  # its pillars
    b += box(24, 26, 8, 14, 4)                                      # the pump
    b += rect(26, 28, 4, 4, "screen", width=0.6)
    b += path("M32 32 L36 32 L36 38", "ink", fill=False)            # the hose
    return landmark("lm_petrol_station", "Map petrol station",
                    kw("Tankstelle", "Petrol station", "Gasolinera", "Distributore di benzina", "Station-service"),
                    kw("Tankstelle mit Dach und Zapfsäule", "a filling station with its canopy and a pump",
                       "una gasolinera con marquesina y surtidor", "un distributore con pensilina e colonnina",
                       "une station-service avec auvent et pompe"),
                    kw("Tankstelle, Tanken, Benzin, Zapfsäule", "petrol station, gas station, fuel, pump", "gasolinera, combustible, surtidor",
                       "distributore, benzina, carburante", "station-service, essence, carburant"),
                    "Tankstelle (SH-217, JD48; Visio: Tankstelle): Dach auf zwei Stützen, Zapfsäule mit Schlauch (eigene Zeichnung).", b, 105)


def deciduous_tree():
    b = rect(29, 30, 6, 12, "deep")                                  # the trunk
    b += ellipse(32, 22, 16, 13, "front")                            # the crown
    b += path("M24 17 A9 7 0 0 1 37 12 A12 10 0 0 0 24 17 Z", "top", stroke=False)
    b += path("M38 31 A16 13 0 0 0 47 20 A14 12 0 0 1 38 31 Z", "side", stroke=False)
    return landmark("lm_deciduous_tree", "Map deciduous tree",
                    kw("Laubbaum", "Deciduous tree", "Árbol de hoja caduca", "Latifoglia", "Feuillu"),
                    kw("Laubbaum mit runder Krone", "a tree with a round crown", "un árbol de copa redonda", "un albero con chioma tonda",
                       "un arbre à couronne ronde"),
                    kw("Baum, Laubbaum, Park, Grün", "tree, deciduous, park, green", "árbol, parque", "albero, parco", "arbre, parc"),
                    "Laubbaum (SH-217, JD48): Stamm und runde Krone mit Licht links oben (eigene Zeichnung).", b, 101)


def destination():
    b = box(20, 38, 16, 4, 4)                                        # the base
    b += rect(23, 8, 2.5, 30, "deep")                               # the pole
    sq = 5.0
    for i in range(5):
        for j in range(3):
            role = "deep" if (i + j) % 2 else "screen"
            b += rect(25.5 + i * sq, 8 + j * sq, sq, sq, role, stroke=False)
    b += rect(25.5, 8, 5 * sq, 3 * sq, "top").replace('fill="#D8E1EA"', 'fill="none"')
    return landmark("lm_destination", "Map destination",
                    kw("Ziel", "Destination", "Destino", "Destinazione", "Destination"),
                    kw("Zielflagge: das Ziel der Wegbeschreibung", "a finish flag: the goal of the directions", "bandera de meta: el destino",
                       "bandiera d'arrivo: la meta", "drapeau d'arrivée : le but de l'itinéraire"),
                    kw("Ziel, Flagge, Ankunft, Treffpunkt", "destination, flag, finish, goal, meeting point", "destino, bandera, meta",
                       "destinazione, bandiera, arrivo", "destination, drapeau, arrivée"),
                    "Ziel (SH-217, JD48; nicht in Visios Schablone, für die Wegbeschreibung ergänzt): karierte Fahne auf einem\n"
                    "Mast mit Sockel (eigene Zeichnung).", b, 103)


def north():
    b = poly([(32, 4), (42, 40), (32, 32), (22, 40)], "front")
    b += poly([(32, 4), (32, 32), (22, 40)], "top", stroke=False)
    b += line([(29, 46), (29, 40), (35, 46), (35, 40)], width=1.2)
    m = landmark("lm_north", "Map north arrow",
                 kw("Nord", "North", "Norte", "Nord", "Nord"),
                 kw("Nordpfeil", "a north arrow", "flecha del norte", "freccia del nord", "flèche du nord"),
                 kw("Nord, Nordpfeil, Himmelsrichtung, Kompass", "north, north arrow, compass", "norte, brújula", "nord, bussola",
                    "nord, boussole"),
                 "Nord (SH-217, JD48): Pfeil mit Licht links und dem Buchstaben N (eigene Zeichnung); ohne Namen.", b, 106)
    m.text = None
    return m


SYMBOLS = [train_station(), town_hall(), petrol_station(), deciduous_tree(), destination(), north()]

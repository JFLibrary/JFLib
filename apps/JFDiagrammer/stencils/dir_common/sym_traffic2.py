# sym_traffic2.py -- (JD48) SH-220 Verkehr, second part: the remaining traffic signs, the railway curve, the route arrow
# and the "smart" roads (road class, bends, distance, junctions, offset).
#
# Signs as in the first part (Vienna Convention in the form of the StVO, fixed colours, own angular pictograms, one
# part per colour); the number signs carry their number as the shape's text (bold, on the sign), so it can be changed.
#
# Smart roads (Visio: roads with a road class, bend handles and a handle that glues them to the next piece) are 1-D
# groups and walls of the roads' kind like the plain roads (JFD_DockKind 7): the axis is the group's own geometry, a
# polyline from Begin through the yellow bend points to End (every straight piece takes junctions and openings,
# diagram_core::plan), the free ends join other roads by themselves (no glue handle needed).  The road class (shape
# data and the context menu: motorway, dual carriageway, main, secondary, minor road) sets the width (8 / 6.5 / 5 /
# 3.5 / 2.5 mm on paper) and the marks: a solid light median on motorways, the dashed centre line on dual carriageways
# and main roads, none on the others.  Parts: the band is a thick line with round ends and joins in the road colour
# (as Visio draws its roads: a line as wide as the road), the marks are lines of their own, shortened half a width at
# the free ends (no marks in a junction).

import sym_poi2 as P2
from dcommon import (kw, sign, solid, regular, master, more, centre_line_pattern, prop_row, PL, pS, seg, moveto, lineto, arcto,
                     poly, n, q, LANGS, SIGN_RED, SIGN_BLUE, SIGN_YELLOW, SIGN_GREEN, WHITE, BLACK, DARK, LIGHT, ROAD, MARK, VARIANT,
                     ROAD_KW, DOCK_ROAD, S_CELL)
from sym_traffic import rows_of

Q = 0.29289


def set_chars(m, rows):
    """replace the [Character] section the sign helper wrote"""
    head = "[Character]\n" + "".join("Row  " + "; ".join(f"{k} = {v}" for k, v in r.items()) + "\n" for r in rows)
    for i, s in enumerate(m.sections):
        if s.startswith("[Character]"):
            m.sections[i] = head
            return
    m.raw(head)


def text_on_sign(m, color, x="Width*0.5", w="Width", size="8 pt", text=None):
    """the number or name on the face of a sign (bold, centred), the sign may be widened for a longer text"""
    m.cells(LockAspect="0", TxtPinX=x, TxtPinY="Height*0.5", TxtWidth=w, TxtHeight="Height", TxtLocPinX="TxtWidth*0.5",
            TxtLocPinY="TxtHeight*0.5", VerticalAlign="1", LeftMargin="0 pt", RightMargin="0 pt", TopMargin="0 pt",
            BottomMargin="0 pt")
    set_chars(m, [{"Size": size, "Style": "1", "Color": color}])
    if text:
        m.text = text


def frame_rect(t_x, t_y):
    return P2.rect(t_x, t_y, 1 - t_x, 1 - t_y)


def route_number_1():
    m = sign("route_number_1_sign", "Route number sign 1",
             kw("Straßennummer 1", "Route number 1", "Número de carretera 1", "Numero di strada 1", "Numéro de route 1"),
             kw("Nummer einer Bundes- oder Hauptstraße: gelbes Schild mit schwarzem Rand und schwarzer Zahl (StVO Zeichen 401); Text = Nummer.",
                "Number of a national or main road: yellow plate with a black border and number; the text is the number.",
                "Número de carretera nacional: placa amarilla con borde y número negros; el texto es el número.",
                "Numero di strada statale: targa gialla con bordo e numero neri; il testo è il numero.",
                "Numéro de route nationale : plaque jaune à bord et chiffres noirs ; le texte est le numéro."),
             kw("Straßennummer, Bundesstraße, Nummer, Schild", "route number, road number, national road", "número de carretera, nacional",
                "numero di strada, statale", "numéro de route, nationale"),
             "Straßennummer 1 (SH-220, JD48): Bundesstraße (StVO Zeichen 401): gelbes Rechteck mit schwarzem Rand, die Nummer als\n"
             "Text (fett, schwarz) auf dem Schild.", 12, 5)
    m.part(*solid(BLACK, rows_of([P2.rect(0, 0, 1, 1)]), "Border"))
    m.part(*solid(SIGN_YELLOW, rows_of([frame_rect(0.035, 0.08)]), "Face"))
    text_on_sign(m, BLACK, text=kw("27", "27", "27", "27", "27"))
    return m


def hexagon(t):
    """the long hexagon of the motorway number (t: the inset)"""
    k = 0.12
    return P2.poly([(t * 0.42, 0.5), (k + t * 0.25, 1 - t), (1 - k - t * 0.25, 1 - t), (1 - t * 0.42, 0.5), (1 - k - t * 0.25, t),
                    (k + t * 0.25, t)])


def route_number_2():
    m = sign("route_number_2_sign", "Route number sign 2",
             kw("Straßennummer 2", "Route number 2", "Número de carretera 2", "Numero di strada 2", "Numéro de route 2"),
             kw("Nummer einer Autobahn: blaues langes Sechseck mit weißem Rand und weißer Zahl (StVO Zeichen 405); Text = Nummer.",
                "Number of a motorway: blue long hexagon with a white border and number; the text is the number.",
                "Número de autopista: hexágono alargado azul con borde y número blancos; el texto es el número.",
                "Numero di autostrada: esagono allungato blu con bordo e numero bianchi; il testo è il numero.",
                "Numéro d'autoroute : hexagone allongé bleu à bord et chiffres blancs ; le texte est le numéro."),
             kw("Autobahnnummer, Straßennummer, Autobahn, Nummer", "motorway number, route number, motorway", "número de autopista",
                "numero di autostrada", "numéro d'autoroute"),
             "Straßennummer 2 (SH-220, JD48): Autobahnnummer (StVO Zeichen 405): blaues langes Sechseck mit weißem Rand, die\n"
             "Nummer als Text (fett, weiß).", 12, 5)
    m.part(*solid(WHITE, rows_of([hexagon(0)]), "Border"))
    m.part(*solid(SIGN_BLUE, rows_of([hexagon(0.09)]), "Face"))
    text_on_sign(m, WHITE, text=kw("7", "7", "7", "7", "7"))
    return m


def european_route():
    m = sign("european_route_sign", "European route sign",
             kw("Europastraße", "European route", "Ruta europea", "Strada europea", "Route européenne"),
             kw("Nummer einer Europastraße: grünes Schild mit weißem Rand und weißer Nummer (StVO Zeichen 410); Text = Nummer.",
                "Number of a European route: green plate with a white border and number; the text is the number.",
                "Número de ruta europea: placa verde con borde y número blancos; el texto es el número.",
                "Numero di strada europea: targa verde con bordo e numero bianchi; il testo è il numero.",
                "Numéro de route européenne : plaque verte à bord et chiffres blancs ; le texte est le numéro."),
             kw("Europastraße, E-Nummer, Europa, Straßennummer", "European route, E-road, Europe, route number", "ruta europea, carretera E",
                "strada europea, strada E", "route européenne, route E"),
             "Europastraße (SH-220, JD48; Visio: Europäische Union): grünes Rechteck mit weißem Rand (StVO Zeichen 410), die\n"
             "Nummer als Text (fett, weiß).", 12, 5)
    m.part(*solid(WHITE, rows_of([P2.rect(0, 0, 1, 1)]), "Border"))
    m.part(*solid(SIGN_GREEN, rows_of([frame_rect(0.035, 0.08)]), "Face"))
    text_on_sign(m, WHITE, text=kw("E 45", "E 45", "E 45", "E 45", "E 45"))
    return m


def junction_number():
    m = sign("junction_number_sign", "Junction number sign",
             kw("Anschlussstellennummer", "Junction number", "Número de salida", "Numero di uscita", "Numéro de sortie"),
             kw("Nummer einer Autobahnanschlussstelle: blaues Schild mit weißem Ausfahrtzeichen und Nummer (StVO Zeichen 406); Text = Nummer.",
                "Number of a motorway junction: blue plate with a white exit mark and the number; the text is the number.",
                "Número de salida de autopista: placa azul con símbolo de salida y número blancos.",
                "Numero di uscita autostradale: targa blu con simbolo d'uscita e numero bianchi.",
                "Numéro de sortie d'autoroute : plaque bleue avec symbole de sortie et numéro blancs."),
             kw("Ausfahrt, Anschlussstelle, Nummer, Autobahn", "exit, junction, number, motorway", "salida, enlace, número, autopista",
                "uscita, svincolo, numero, autostrada", "sortie, échangeur, numéro, autoroute"),
             "Anschlussstellennummer (SH-220, JD48; Visio: Autobahnausfahrt): blaues Rechteck mit weißem Rand, links das\n"
             "Ausfahrtzeichen (gerade Fahrbahn, ein Arm schräg nach rechts oben; eigene Zeichnung), rechts die Nummer als Text.", 12, 5)
    m.part(*solid(WHITE, rows_of([P2.rect(0, 0, 1, 1)]), "Border"))
    m.part(*solid(SIGN_BLUE, rows_of([frame_rect(0.035, 0.08)]), "Face"))
    stem = P2.rect(0.1, 0.2, 0.15, 0.8)
    arm = P2.poly([(0.17, 0.42), (0.3, 0.72), (0.3, 0.8), (0.245, 0.8), (0.17, 0.58)])
    m.part(*solid(WHITE, rows_of([stem, arm]), "Exit"))
    text_on_sign(m, WHITE, x="Width*0.66", w="Width*0.62", text=kw("12", "12", "12", "12", "12"))
    return m


def no_parking():
    m = sign("no_parking_sign", "No parking sign",
             kw("Parken verboten", "No parking", "Estacionamiento prohibido", "Divieto di sosta", "Stationnement interdit"),
             kw("Halten und Parken eingeschränkt: blaue Scheibe mit rotem Rand und rotem Schrägbalken (Wiener Übereinkommen, StVO Zeichen 286).",
                "No parking: blue disc with a red border and a red diagonal bar (Vienna Convention).",
                "Estacionamiento prohibido: disco azul con borde rojo y barra diagonal roja (Convención de Viena).",
                "Divieto di sosta: disco blu con bordo rosso e barra diagonale rossa (Convenzione di Vienna).",
                "Stationnement interdit : disque bleu à bord rouge et barre oblique rouge (Convention de Vienne)."),
             kw("Parkverbot, Halteverbot, Parken verboten", "no parking, no waiting, parking ban", "prohibido aparcar", "divieto di sosta",
                "stationnement interdit"),
             "Parken verboten (SH-220, JD48): blaue Scheibe, roter Rand, ein roter Balken von links oben nach rechts unten.")
    m.part(*solid(SIGN_RED, rows_of([P2.disc(0.5, 0.5, 0.5)]), "Ring"))
    m.part(*solid(SIGN_BLUE, rows_of([P2.disc(0.5, 0.5, 0.39)]), "Face"))
    m.part(*solid(SIGN_RED, rows_of([P2.poly(P2.band((0.5, 0.5), -45, 0.44, 0.055))]), "Bar"))
    return m


def prohibition():
    m = sign("prohibition_sign", "Map prohibition sign",
             kw("Verbotsschild", "Prohibition sign", "Señal de prohibición", "Segnale di divieto", "Panneau d'interdiction"),
             kw("Verbot: weiße Scheibe mit rotem Rand und rotem Schrägbalken; darunter lässt sich ein eigenes Zeichen legen.",
                "Prohibition: white disc with a red border and a red diagonal bar; an own symbol can be laid under it.",
                "Prohibición: disco blanco con borde rojo y barra diagonal roja; admite un símbolo propio debajo.",
                "Divieto: disco bianco con bordo rosso e barra diagonale rossa; sotto si può porre un proprio simbolo.",
                "Interdiction : disque blanc à bord rouge et barre oblique rouge ; un symbole propre peut se placer dessous."),
             kw("Verbot, verboten, Verbotsschild", "prohibition, forbidden, ban", "prohibición, prohibido", "divieto, vietato",
                "interdiction, interdit"),
             "Verbotsschild (SH-220, JD48): weiße Scheibe, roter Ring, roter Schrägbalken von links oben nach rechts unten.")
    m.part(*solid(SIGN_RED, rows_of([P2.disc(0.5, 0.5, 0.5)]), "Ring"))
    m.part(*solid(WHITE, rows_of([P2.disc(0.5, 0.5, 0.39)]), "Face"))
    m.part(*solid(SIGN_RED, rows_of([P2.poly(P2.band((0.5, 0.5), -45, 0.44, 0.055))]), "Bar"))
    return m


def blue_square(m):
    m.part(*solid(WHITE, rows_of([P2.rect(0, 0, 1, 1)]), "Border"))
    m.part(*solid(SIGN_BLUE, rows_of([P2.rect(0.05, 0.05, 0.95, 0.95)]), "Face"))


def one_way():
    m = sign("one_way_sign", "One-way sign",
             kw("Einbahnstraße", "One way", "Sentido único", "Senso unico", "Sens unique"),
             kw("Einbahnstraße: blaues Quadrat mit weißem Pfeil in Fahrtrichtung (Wiener Übereinkommen E,5a).",
                "One-way road: blue square with a white arrow in the direction of travel (Vienna Convention).",
                "Calle de sentido único: cuadrado azul con flecha blanca (Convención de Viena).",
                "Senso unico: quadrato blu con freccia bianca (Convenzione di Vienna).",
                "Sens unique : carré bleu avec flèche blanche (Convention de Vienne)."),
             kw("Einbahnstraße, Fahrtrichtung, Pfeil", "one-way, one way street, direction, arrow", "sentido único, dirección, flecha",
                "senso unico, direzione, freccia", "sens unique, direction, flèche"),
             "Einbahnstraße (SH-220, JD48): blaues Quadrat mit weißem Rand, weißer Pfeil nach oben (drehen für die Richtung).")
    blue_square(m)
    arrow = P2.poly([(0.42, 0.15), (0.58, 0.15), (0.58, 0.56), (0.74, 0.56), (0.5, 0.86), (0.26, 0.56), (0.42, 0.56)])
    m.part(*solid(WHITE, rows_of([arrow]), "Arrow"))
    return m


def motorway():
    m = sign("motorway_sign", "Motorway sign",
             kw("Autobahn", "Motorway", "Autopista", "Autostrada", "Autoroute"),
             kw("Autobahn: blaues Quadrat mit weißem Zeichen einer Fahrbahn unter einer Brücke (Wiener Übereinkommen E,6a).",
                "Motorway: blue square with a white road under a bridge (Vienna Convention).",
                "Autopista: cuadrado azul con una calzada blanca bajo un puente (Convención de Viena).",
                "Autostrada: quadrato blu con una carreggiata bianca sotto un ponte (Convenzione di Vienna).",
                "Autoroute : carré bleu avec une chaussée blanche sous un pont (Convention de Vienne)."),
             kw("Autobahn, Schnellstraße, Beginn der Autobahn", "motorway, freeway, highway", "autopista, autovía", "autostrada",
                "autoroute"),
             "Autobahn (SH-220, JD48): blaues Quadrat mit weißem Rand; zwei Fahrbahnen, die nach oben zusammenlaufen, unter einer\n"
             "Brücke auf zwei Pfeilern (eigene Zeichnung).")
    blue_square(m)
    deck = P2.rect(0.14, 0.66, 0.86, 0.75)
    piers = [P2.rect(0.14, 0.5, 0.21, 0.63), P2.rect(0.79, 0.5, 0.86, 0.63)]
    left = P2.poly([(0.24, 0.14), (0.45, 0.14), (0.48, 0.62), (0.42, 0.62)])
    right = P2.poly([(0.55, 0.14), (0.76, 0.14), (0.58, 0.62), (0.52, 0.62)])
    m.part(*solid(WHITE, rows_of([deck] + piers + [left, right]), "Pictogram"))
    return m


def information():
    m = sign("information_sign", "Information sign",
             kw("Information", "Information", "Información", "Informazioni", "Information"),
             kw("Information: blaues Quadrat mit weißem i.",
                "Information: blue square with a white i.",
                "Información: cuadrado azul con una i blanca.",
                "Informazioni: quadrato blu con una i bianca.",
                "Information : carré bleu avec un i blanc."),
             kw("Information, Auskunft, Touristeninformation, i", "information, tourist information, i", "información, turismo",
                "informazioni, turismo", "information, office de tourisme"),
             "Information (SH-220, JD48; Visio: Informationen): blaues Quadrat mit weißem Rand, das eckige i von JD31/JD45.")
    blue_square(m)
    m.part(*solid(WHITE, rows_of(P2.info_i(0.4, 0.2, 1.0)), "Letter"))
    return m


def services():
    m = sign("motorway_services_sign", "Motorway services sign",
             kw("Rastanlage", "Motorway services", "Área de servicio", "Area di servizio", "Aire de service"),
             kw("Rastanlage an der Autobahn: blaues Quadrat mit weißer Zapfsäule und Besteck (Tankstelle und Rasthaus).",
                "Motorway services: blue square with a white petrol pump and cutlery (filling station and restaurant).",
                "Área de servicio: cuadrado azul con surtidor y cubiertos blancos.",
                "Area di servizio: quadrato blu con distributore e posate bianchi.",
                "Aire de service : carré bleu avec pompe à essence et couverts blancs."),
             kw("Rastanlage, Raststätte, Tankstelle, Autohof", "motorway services, service area, rest area, petrol",
                "área de servicio, gasolinera", "area di servizio, autogrill", "aire de service, station-service"),
             "Rastanlage (SH-220, JD48; Visio: Autobahndienste): blaues Quadrat mit weißem Rand; links eine Zapfsäule (Fenster als\n"
             "Loch, Schlauch), rechts Gabel und Messer (eigene Zeichnung).")
    blue_square(m)
    pump = P2.rect(0.14, 0.18, 0.4, 0.74, holes=[[(0.19, 0.5), (0.35, 0.5), (0.35, 0.66), (0.19, 0.66)]])
    hose = P2.stroke([(0.4, 0.64), (0.48, 0.58), (0.48, 0.3), (0.43, 0.26)], 0.035)
    base = P2.rect(0.11, 0.12, 0.43, 0.16)
    fork = P2.poly([(0.585, 0.16), (0.635, 0.16), (0.635, 0.52), (0.67, 0.56), (0.67, 0.82), (0.645, 0.82), (0.645, 0.62), (0.625, 0.62),
                    (0.625, 0.82), (0.595, 0.82), (0.595, 0.62), (0.575, 0.62), (0.575, 0.82), (0.55, 0.82), (0.55, 0.56), (0.585, 0.52)])
    knife = P2.poly([(0.75, 0.16), (0.8, 0.16), (0.8, 0.82), (0.775, 0.82), (0.73, 0.66), (0.73, 0.5), (0.75, 0.48)])
    m.part(*solid(WHITE, rows_of([pump, hose, base, fork, knife]), "Pictogram"))
    return m


def arrow_sign():
    m = sign("arrow_sign", "Direction arrow sign",
             kw("Pfeilwegweiser", "Arrow sign", "Señal de dirección", "Cartello di direzione", "Panneau directionnel"),
             kw("Wegweiser in Pfeilform: gelbes Schild mit schwarzem Rand, Text = Ziel (StVO Zeichen 415); spiegeln für links.",
                "Direction sign in the shape of an arrow: yellow with a black border, the text is the destination; flip for left.",
                "Señal de dirección en forma de flecha: amarilla con borde negro, el texto es el destino.",
                "Cartello di direzione a freccia: giallo con bordo nero, il testo è la destinazione.",
                "Panneau directionnel en flèche : jaune à bord noir, le texte est la destination."),
             kw("Wegweiser, Pfeilwegweiser, Richtung, Ziel", "direction sign, signpost, arrow, destination", "señal de dirección, destino",
                "cartello di direzione, destinazione", "panneau directionnel, destination"),
             "Pfeilwegweiser (SH-220, JD48; Visio: Richtungshinweisschild): gelbes Fünfeck mit Spitze nach rechts und schwarzem\n"
             "Rand, der Zielname als Text (fett, schwarz), das Schild lässt sich verbreitern.", 20, 5)
    m.part(*solid(BLACK, rows_of([P2.poly([(0, 0), (0.86, 0), (1, 0.5), (0.86, 1), (0, 1)])]), "Border"))
    m.part(*solid(SIGN_YELLOW, rows_of([P2.poly([(0.02, 0.08), (0.852, 0.08), (0.965, 0.5), (0.852, 0.92), (0.02, 0.92)])]), "Face"))
    text_on_sign(m, BLACK, x="Width*0.45", w="Width*0.8", size="7 pt", text=kw("Ziel", "Destination", "Destino", "Destinazione", "Destination"))
    return m


def railway_curve():
    m = master("railway_curve", "Map railway curve",
               kw("Schienenkurve", "Railway curve", "Curva de vía", "Curva del binario", "Courbe de voie"),
               kw("Viertelkreis eines Gleises; Schienen kleben an seinen Enden.",
                  "Quarter circle of a track; railways glue to its ends.",
                  "Cuarto de círculo de una vía; las vías se pegan a sus extremos.",
                  "Quarto di cerchio di un binario; i binari si incollano alle sue estremità.",
                  "Quart de cercle d'une voie ; les voies se collent à ses extrémités."),
               more(kw("Schienen, Gleis, Kurve, Eisenbahn", "railway, track, curve, train", "vía, curva, ferrocarril", "binario, curva, ferrovia",
                       "voie ferrée, courbe, train"),
                    kw("Karte, Wegbeschreibung", "map, directions", "mapa, indicaciones", "mappa, indicazioni", "carte, itinéraire")),
               "Schienenkurve (SH-220, JD48): Viertelkreis um die linke untere Ecke mit dem Linienmuster der Schienen, Radius = Breite\n"
               "weniger 1 mm (Papier); ein Verbindungspunkt an jedem Ende.", line_style="Connector", fill_style="Normal",
               text_style="Normal")
    m.cells(Width=PL(20), Height=PL(20), LockAspect="1", LineColor=DARK, LineWeight="0.5 pt", LinePattern='USE("Map railway pattern")',
            QuickStyleType="3", QuickStyleLineMatrix="2", FillPattern="0", BeginArrow="0", EndArrow="0")
    m.user([("R", "MAX(Width-1 mm*User.S,1 mm)", "MAX(Width-0.04 in*User.S,0.04 in)", "der Radius des Gleises"), S_CELL])
    m.connections([("User.R", "0", "0", "1"), ("0", "User.R", "1", "0")])
    m.geom([moveto("User.R", "0"), arcto("0", "User.R", f"User.R*{n(Q)}")], nofill=True, comment="das Gleis (Linienmuster)")
    return m


def route_arrow():
    m = master("route_arrow", "Map route arrow",
               kw("Pfeil", "Arrow", "Flecha", "Freccia", "Flèche"),
               kw("Breiter Pfeil, der den Weg zeigt; Anfang und Ende ziehen, Farbe über die Füllung.",
                  "Broad arrow showing the way; drag its begin and end, colour by the fill.",
                  "Flecha ancha que indica el camino; arrastre inicio y fin, color por el relleno.",
                  "Freccia larga che indica la strada; trascinare inizio e fine, colore dal riempimento.",
                  "Flèche large qui montre le chemin ; tirer début et fin, couleur par le remplissage."),
               more(kw("Pfeil, Weg, Route, Richtung", "arrow, way, route, direction", "flecha, camino, ruta", "freccia, percorso, direzione",
                       "flèche, chemin, itinéraire"),
                    kw("Karte, Wegbeschreibung", "map, directions", "mapa, indicaciones", "mappa, indicazioni", "carte, itinéraire")),
               "Pfeil (SH-220, JD48): 1D-Blockpfeil in der Variantenfarbe (Ziel, 103) ohne Umriss, 4 mm breit (Papier), die\n"
               "Spitze am Ende so lang wie breit.", text_style="Normal")
    m.cells(BeginX=PL(0), BeginY=PL(4), EndX=PL(30), EndY=PL(4), Height=pS(4, 0.16), QuickStyleFillColor="103", QuickStyleLineColor="103",
            FillForegnd=VARIANT, FillBkgnd="FillForegnd", FillPattern="1", LinePattern="0", ShdwPattern="0", BeginArrow="0", EndArrow="0",
            TxtPinX="Width*0.5", TxtPinY="Height+0.5 mm*User.S", TxtWidth="MAX(Width,10 mm*User.S)", TxtHeight=pS(4),
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="0 mm", TxtAngle="IF(ABS(Angle)>90.5 deg,180 deg,0 deg)", VerticalAlign="2")
    m.user([S_CELL])
    m.chars([{"Size": "6 pt"}])
    m.connections([("0", "Height*0.5"), ("Width", "Height*0.5")])
    hl = "MIN(Height,Width*0.5)"
    m.geom(poly([("0", "Height*0.25"), (f"Width-{hl}", "Height*0.25"), (f"Width-{hl}", "0"), ("Width", "Height*0.5"),
                 (f"Width-{hl}", "Height"), (f"Width-{hl}", "Height*0.75"), ("0", "Height*0.75")]), noline=True, comment="der Pfeil")
    return m


# ------------------------------------------------------------------------------- smart roads

CLASSES = kw("Autobahn;Mehrspurige Straße;Landstraße;Verbindungsstraße;Nebenstraße",
             "Motorway;Dual carriageway;Main road;Secondary road;Minor road",
             "Autopista;Autovía;Carretera principal;Carretera secundaria;Camino local",
             "Autostrada;Superstrada;Strada principale;Strada secondaria;Strada locale",
             "Autoroute;Voie express;Route principale;Route secondaire;Route locale")
CLASS_LABEL = kw("Straßenart", "Road class", "Tipo de carretera", "Tipo di strada", "Type de route")
CLASS_W = [(8, 0.32), (6.5, 0.26), (5, 0.2), (3.5, 0.14), (2.5, 0.1)]


def class_width(cls):
    """the width of road class `cls` (a formula giving 0 .. 4) in drawing units, metric and US"""
    def f(unit, i=0):
        w = CLASS_W[i][0 if unit == "mm" else 1]
        if i == len(CLASS_W) - 1:
            return f"{n(w)} {unit}"
        return f"IF({cls}={i},{n(w)} {unit},{f(unit, i + 1)})"
    return f"({f('mm')})*User.S", f"({f('in')})*User.S"


def class_prop(name, label, prompt, default):
    return prop_row(name, 1, label, prompt, value=f"INDEX({default},Prop.{name}.Format)", fmt=CLASSES)


def class_actions(name, menu, begin_group=False):
    acts = [{"name": name, "menu": menu, "begin_group": begin_group}]
    for i in range(5):
        acts.append({"name": f"{name}V{i}", "flyout": True, "action": f'SETF(GETREF(Prop.{name}),"INDEX({i},Prop.{name}.Format)")',
                     "checked": f"User.{name}={i}", "menu": {l: CLASSES[l].split(";")[i] for l in LANGS}})
    return acts


def line_part(name, rows, color, weight, pattern="1", cap="0", noshow=None):
    s = f"\n[Shape]\nLineColor = {color}\nLineWeight = {weight}\nLinePattern = {pattern}\nLineCap = {cap}\nFillPattern = 0\n"
    s += "\n[Geometry]\nNoFill = TRUE\n" + (f"NoShow = {noshow}\n" if noshow else "") + "".join(rows)
    return name, s


def polyline(pts):
    return [moveto(*pts[0])] + [lineto(x, y) for x, y in pts[1:]]


def smart(file, name_u, names, prompts, keywords, comment, inner, controls, length=40.0, default=2, text_at=None):
    """a smart road: 1-D group from Begin through the points `inner` (functions of the prefix p, "" in the group,
    "Sheet.1!" in its parts) to End; controls: the yellow bend handles"""
    m = master(file, name_u, names, prompts, more(keywords, ROAD_KW), comment, text_style="Normal")
    m.cells(BeginX=PL(0), BeginY=PL(10), EndX=PL(length), EndY=PL(10), Height="User.JFD_WallThickness", SelectMode="0", DisplayMode="2",
            FillPattern="0", LinePattern="0", ShdwPattern="0", BeginArrow="0", EndArrow="0", TextBkgnd=ROAD, TextBkgndTrans="0%")
    tx, ty = text_at or (inner("")[0] if inner("") else ("Width*0.5", "Height*0.5"))
    m.cells(TxtPinX=tx, TxtPinY=ty, TxtWidth="Height*6", TxtHeight="Height", TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5",
            TxtAngle="IF(ABS(Angle)>90.5 deg,180 deg,0 deg)", VerticalAlign="1", LeftMargin="0 pt", RightMargin="0 pt", TopMargin="0 pt",
            BottomMargin="0 pt")
    m.chars([{"Size": "6 pt", "Color": MARK}])
    wm, wu = class_width("User.Class")
    first, last = inner("")[0], inner("")[-1]
    m.user([("Class", "MAX(0,LOOKUP(Prop.Class,Prop.Class.Format))", None, "die Straßenart 0 .. 4"),
            ("JFD_WallThickness", wm, wu, "die Breite nach der Straßenart (diagram_core::plan)"),
            ("JFD_WallAxis", "1", None, "Geometry1 ist die Achse"),
            ("JFD_DockKind", str(DOCK_ROAD), None, "7 Straßen (JD48)"), S_CELL,
            ("K1", f"MIN(Height*0.5/MAX(SQRT(({first[0]})^2+({first[1]}-Height*0.5)^2),0.01 mm),0.5)", None,
             "der Anteil des ersten Stücks, um den die Markierung am Anfang zurückbleibt"),
            ("Kn", f"MIN(Height*0.5/MAX(SQRT((Width-{last[0]})^2+({last[1]}-Height*0.5)^2),0.01 mm),0.5)", None, "dasselbe am Ende")])
    m.raw("[Property]\n" + class_prop("Class", CLASS_LABEL, kw("Art der Straße: bestimmt Breite und Markierung", "Kind of road: sets width and marks",
                                                               "Tipo de carretera: fija anchura y marcas", "Tipo di strada: fissa larghezza e segnaletica",
                                                               "Type de route : fixe largeur et marquage"), default))
    m.actions(class_actions("Class", CLASS_LABEL))
    m.controls(controls)
    m.connections([("0", "Height*0.5"), ("Width", "Height*0.5")])
    pts = [("0", "Height*0.5")] + inner("") + [("Width", "Height*0.5")]
    m.geom(polyline(pts), nofill=True, noshow=True, comment="die Achse: von Anfang über die Biegepunkte zum Ende")
    p = "Sheet.1!"
    band = [("0", "Height*0.5")] + inner(p) + [("Width", "Height*0.5")]
    m.part(*line_part("Band", polyline(band), ROAD, f"{p}Height/{p}User.S"))
    f0, fl = inner(p)[0], inner(p)[-1]
    marks = ([(f"({f0[0]})*{p}User.K1", f"Height*0.5+({f0[1]}-Height*0.5)*{p}User.K1")] + inner(p)
             + [(f"Width-(Width-({fl[0]}))*{p}User.Kn", f"Height*0.5+({fl[1]}-Height*0.5)*{p}User.Kn")])
    m.part(*line_part("Centre", polyline(marks), MARK, "0.75 pt", 'USE("Map centre line pattern")', "1",
                      noshow=f"OR({p}User.Class=0,{p}User.Class>2)"))
    m.part(*line_part("Median", polyline(marks), MARK, "0.75 pt", "1", "1", noshow=f"{p}User.Class<>0"))
    m.inner_ = inner
    return m


def bend_control(name, x, tip=None):
    return {"name": name, "x": x, "y": "Height*0.5", "xcon": 0, "ycon": 2,
            "tip": tip or kw("Straße biegen", "Bend the road", "Curvar la carretera", "Curvare la strada", "Courber la route")}


SMART_KW = kw("intelligente Straße, Straßenart, Biegung", "smart road, road class, bend", "carretera inteligente, tipo, curva",
              "strada intelligente, tipo, curva", "route intelligente, type, courbe")


def smart_prompt(k):
    pts = {1: kw("einem Biegepunkt", "one bend point", "un punto de curva", "un punto di curva", "un point de courbure"),
           2: kw("zwei Biegepunkten", "two bend points", "dos puntos de curva", "due punti di curva", "deux points de courbure"),
           3: kw("drei Biegepunkten", "three bend points", "tres puntos de curva", "tre punti di curva", "trois points de courbure")}[k]
    return {"de": f"Straße mit {pts['de']} und Straßenart (Kontextmenü); die Enden fügen sich an Kreuzungen und andere Straßen.",
            "en": f"Road with {pts['en']} and a road class (context menu); its ends join junctions and other roads.",
            "es": f"Carretera con {pts['es']} y tipo de carretera (menú contextual); los extremos se unen a cruces y carreteras.",
            "it": f"Strada con {pts['it']} e tipo di strada (menu contestuale); le estremità si uniscono a incroci e strade.",
            "fr": f"Route avec {pts['fr']} et type de route (menu contextuel) ; les extrémités se joignent aux carrefours et routes."}


def smart_road(k):
    xs = {1: ["0.5"], 2: ["0.333", "0.667"], 3: ["0.25", "0.5", "0.75"]}[k]

    def inner(p):
        return [(f"{p}Controls.B{i + 1}", f"{p}Controls.B{i + 1}.Y") for i in range(k)]
    names = kw(f"Intelligente Straße {k}", f"Smart road {k}", f"Carretera inteligente {k}", f"Strada intelligente {k}", f"Route intelligente {k}")
    m = smart(f"smart_road_{k}", f"Smart road {k}", names, smart_prompt(k), SMART_KW,
              f"Intelligente Straße {k} (SH-220, JD48): 1D-Gruppe, Wand der Straßen (JFD_DockKind 7); Achse und Band als Linienzug\n"
              f"über {k} gelbe Biegepunkte (proportional längs, Abstand von der Mitte quer), die Straßenart setzt Breite und\n"
              "Markierung (Mittelstreifen, gestrichelte Mittellinie oder keine).",
              inner, [bend_control(f"B{i + 1}", f"Width*{x}") for i, x in enumerate(xs)], text_at=inner("")[(k - 1) // 2])
    return m


def ends_prop(name, label):
    fmt = kw("Ohne;Pfeil", "None;Arrow", "Ninguno;Flecha", "Nessuno;Freccia", "Aucun;Flèche")
    return prop_row(name, 1, label, kw("Form des Straßenendes", "Shape of the road's end", "Forma del extremo", "Forma dell'estremità",
                                       "Forme de l'extrémité"), value=f"INDEX(0,Prop.{name}.Format)", fmt=fmt)


def smart_distance():
    def inner(p):
        return [(f"{p}Controls.B1", f"{p}Controls.B1.Y")]
    m = smart("smart_road_distance", "Smart road distance",
              kw("Intelligente Straße (Entfernung)", "Smart road (distance)", "Carretera inteligente (distancia)", "Strada intelligente (distanza)",
                 "Route intelligente (distance)"),
              kw("Straße mit Entfernungsangabe (Text) und wählbaren Enden (ohne, Pfeil); Straßenart im Kontextmenü.",
                 "Road with a distance (its text) and selectable ends (none, arrow); road class in the context menu.",
                 "Carretera con distancia (su texto) y extremos a elegir (ninguno, flecha).",
                 "Strada con distanza (il suo testo) ed estremità a scelta (nessuna, freccia).",
                 "Route avec distance (son texte) et extrémités au choix (aucune, flèche)."),
              more(SMART_KW, kw("Entfernung, Kilometer, Pfeil", "distance, kilometres, arrow", "distancia, kilómetros", "distanza, chilometri",
                                "distance, kilomètres")),
              "Intelligente Straße (Entfernung) (SH-220, JD48): wie Intelligente Straße 1; der Text ist die Entfernung (dunkel auf\n"
              "hellem Grund), Anfang und Ende wahlweise mit Pfeilspitze (Teil Ends, je Ende ein Abschnitt).",
              inner, [bend_control("B1", "Width*0.5")])
    m.text = kw("5 km", "5 km", "5 km", "5 km", "5 km")
    m.cells(TextBkgnd=LIGHT, TxtWidth="Height*3")
    set_chars(m, [{"Size": "6 pt", "Color": DARK}])
    # the ends: begin and end of the shape data, the directions of the first and last piece
    i = [s for s in m.sections if s.startswith("[Property]")][0]
    m.sections[m.sections.index(i)] = i.rstrip("\n") + "\n" + ends_prop("Begin", kw("Anfang", "Begin", "Inicio", "Inizio", "Début")) \
        + ends_prop("End", kw("Ende", "End", "Fin", "Fine", "Fin"))
    u = [s for s in m.sections if s.startswith("[User]")][0]
    m.sections[m.sections.index(u)] = u.rstrip("\n") + (
        "\n# die Enden: 0 ohne, 1 Pfeil; die Richtungen (Einheitsvektoren) des ersten Stücks rückwärts und des letzten vorwärts\n"
        "Begin: Value = MAX(0,LOOKUP(Prop.Begin,Prop.Begin.Format))\nEnd: Value = MAX(0,LOOKUP(Prop.End,Prop.End.Format))\n"
        "Bl: Value = MAX(SQRT(Controls.B1^2+(Controls.B1.Y-Height*0.5)^2),0.01 mm)\n"
        "Bx: Value = -Controls.B1/User.Bl\nBy: Value = (Height*0.5-Controls.B1.Y)/User.Bl\n"
        "El: Value = MAX(SQRT((Width-Controls.B1)^2+(Height*0.5-Controls.B1.Y)^2),0.01 mm)\n"
        "Ex: Value = (Width-Controls.B1)/User.El\nEy: Value = (Height*0.5-Controls.B1.Y)/User.El\n")
    p = "Sheet.1!"

    def head(x0, y0, ux, uy):
        # the tip 1.2 widths beyond the end, the base 0.9 widths to each side
        tip = (f"{x0}+{p}User.{ux}*Height*1.2", f"{y0}+{p}User.{uy}*Height*1.2")
        a = (f"{x0}-{p}User.{uy}*Height*0.9", f"{y0}+{p}User.{ux}*Height*0.9")
        b = (f"{x0}+{p}User.{uy}*Height*0.9", f"{y0}-{p}User.{ux}*Height*0.9")
        return poly([a, tip, b])
    s = f"\n[Shape]\nFillForegnd = {ROAD}\nFillBkgnd = {ROAD}\nFillPattern = 1\nLinePattern = 0\n"
    s += f"\n[Geometry]\nNoLine = TRUE\nNoShow = {p}User.Begin=0\n" + "".join(head("0", "Height*0.5", "Bx", "By"))
    s += f"\n[Geometry]\nNoLine = TRUE\nNoShow = {p}User.End=0\n" + "".join(head("Width", "Height*0.5", "Ex", "Ey"))
    m.part("Ends", s)
    return m


def offset_road():
    def inner(p):
        return [(f"{p}Controls.D", f"{p}Controls.D.Y"), (f"Width-{p}Controls.D", f"Height-{p}Controls.D.Y")]
    m = smart("offset_road", "Offset road",
              kw("Straße mit Versatz", "Offset road", "Carretera con desplazamiento", "Strada con sfalsamento", "Route décalée"),
              kw("Verbindet zwei versetzte Straßen: Anfang und Ende laufen in derselben Richtung aus, der gelbe Punkt setzt sie.",
                 "Joins two offset roads: begin and end run out in the same direction, set by the yellow handle.",
                 "Une dos carreteras desplazadas: inicio y fin salen en la misma dirección, fijada por el punto amarillo.",
                 "Collega due strade sfalsate: inizio e fine escono nella stessa direzione, fissata dal punto giallo.",
                 "Relie deux routes décalées : début et fin partent dans la même direction, fixée par la poignée jaune."),
              more(SMART_KW, kw("Versatz, Ausrichtung, Verschwenkung", "offset, alignment, jog", "desplazamiento, alineación",
                                "sfalsamento, allineamento", "décalage, alignement")),
              "Straße mit Versatz (SH-220, JD48; Visio: Straße m. Ausrichtung): wie die intelligenten Straßen; der Linienzug läuft\n"
              "vom Anfang zum gelben Punkt, dann zum am Mittelpunkt gespiegelten Punkt und zum Ende: beide Enden laufen parallel\n"
              "aus (eine Verschwenkung).", inner,
              [bend_control("D", "Width*0.3", kw("Richtung der Enden", "Direction of the ends", "Dirección de los extremos",
                                                 "Direzione delle estremità", "Direction des extrémités"))],
              text_at=("Width*0.5", "Height*0.5"))
    return m


def smart_junction(k):
    """a main road (Begin to End) with k side roads from a point on its axis (the handle A) to the handles E1 (up)
    and E2 (down)"""
    m = master(f"smart_junction_{k}", f"Smart junction {k}",
               kw(f"Intelligente Kreuzung {k}", f"Smart junction {k}", f"Cruce inteligente {k}", f"Incrocio intelligente {k}",
                  f"Carrefour intelligent {k}"),
               {1: kw("Hauptstraße mit einer abzweigenden Straße; gelbe Punkte setzen Abzweig und Ende des Arms, Straßenarten im Kontextmenü.",
                      "Main road with one branch; yellow handles set where it branches and where the arm ends, road classes in the context menu.",
                      "Carretera principal con un ramal; los puntos amarillos fijan el desvío y el final del brazo.",
                      "Strada principale con una diramazione; i punti gialli fissano diramazione e fine del braccio.",
                      "Route principale avec un embranchement ; les poignées jaunes fixent la bifurcation et la fin du bras."),
                2: kw("Hauptstraße mit Straßen nach beiden Seiten; gelbe Punkte setzen die Kreuzung und die Enden der Arme.",
                      "Main road with roads to both sides; yellow handles set the crossing and the ends of the arms.",
                      "Carretera principal con carreteras a ambos lados; los puntos amarillos fijan el cruce y los brazos.",
                      "Strada principale con strade su entrambi i lati; i punti gialli fissano l'incrocio e i bracci.",
                      "Route principale avec routes des deux côtés ; les poignées jaunes fixent le croisement et les bras.")}[k],
               more(kw("Kreuzung, Abzweig, Einmündung, Straßenart", "junction, branch, crossing, road class", "cruce, desvío, tipo",
                       "incrocio, diramazione, tipo", "carrefour, embranchement, type"), ROAD_KW),
               f"Intelligente Kreuzung {k} (SH-220, JD48): 1D-Gruppe, Wand der Straßen; die Hauptstraße von Anfang bis Ende, "
               f"{'ein Arm' if k == 1 else 'zwei Arme'}\nvom gelben Punkt A auf der Achse zu "
               f"{'E1' if k == 1 else 'E1 und E2'}; Straßenart je Straße (Breite, Markierung); Achse = Hauptstraße und Arme, ein\n"
               "Verbindungspunkt an jedem Ende.", text_style="Normal")
    arm = 15.0
    m.cells(BeginX=PL(0), BeginY=PL(20), EndX=PL(40), EndY=PL(20), Height="User.JFD_WallThickness", SelectMode="0", DisplayMode="2",
            FillPattern="0", LinePattern="0", ShdwPattern="0", BeginArrow="0", EndArrow="0", TextBkgnd=ROAD, TextBkgndTrans="0%",
            TxtPinX="Width*0.25", TxtPinY="Height*0.5", TxtWidth="Height*6", TxtHeight="Height", TxtLocPinX="TxtWidth*0.5",
            TxtLocPinY="TxtHeight*0.5", TxtAngle="IF(ABS(Angle)>90.5 deg,180 deg,0 deg)", VerticalAlign="1", LeftMargin="0 pt",
            RightMargin="0 pt", TopMargin="0 pt", BottomMargin="0 pt")
    m.chars([{"Size": "6 pt", "Color": MARK}])
    rows = [("Class", "MAX(0,LOOKUP(Prop.Class,Prop.Class.Format))", None, "die Art der Hauptstraße"),
            ("Class2", "MAX(0,LOOKUP(Prop.Class2,Prop.Class2.Format))", None, "die Art der zweiten Straße")]
    if k == 2:
        rows.append(("Class3", "MAX(0,LOOKUP(Prop.Class3,Prop.Class3.Format))", None, "die Art der dritten Straße"))
    wm, wu = class_width("User.Class")
    rows.append(("JFD_WallThickness", wm, wu, "die Breite der Hauptstraße (diagram_core::plan)"))
    w2m, w2u = class_width("User.Class2")
    rows.append(("W2", w2m, w2u, "die Breite der zweiten Straße"))
    if k == 2:
        w3m, w3u = class_width("User.Class3")
        rows.append(("W3", w3m, w3u, "die Breite der dritten Straße"))
    rows += [("JFD_WallAxis", "1", None, "Geometry1 ist die Achse"), ("JFD_DockKind", str(DOCK_ROAD), None, "7 Straßen (JD48)"), S_CELL]
    m.user(rows)
    props = class_prop("Class", kw("Hauptstraße", "Main road", "Carretera principal", "Strada principale", "Route principale"),
                       kw("Art der durchgehenden Straße", "Kind of the through road", "Tipo de la carretera principal", "Tipo della strada principale",
                          "Type de la route principale"), 2)
    props += class_prop("Class2", kw("Zweite Straße", "Second road", "Segunda carretera", "Seconda strada", "Deuxième route"),
                        kw("Art des Arms nach oben", "Kind of the arm upwards", "Tipo del brazo superior", "Tipo del braccio superiore",
                           "Type du bras supérieur"), 4)
    if k == 2:
        props += class_prop("Class3", kw("Dritte Straße", "Third road", "Tercera carretera", "Terza strada", "Troisième route"),
                            kw("Art des Arms nach unten", "Kind of the arm downwards", "Tipo del brazo inferior", "Tipo del braccio inferiore",
                               "Type du bras inférieur"), 4)
    m.raw("[Property]\n" + props)
    acts = class_actions("Class", kw("Hauptstraße", "Main road", "Carretera principal", "Strada principale", "Route principale"))
    acts += class_actions("Class2", kw("Zweite Straße", "Second road", "Segunda carretera", "Seconda strada", "Deuxième route"))
    if k == 2:
        acts += class_actions("Class3", kw("Dritte Straße", "Third road", "Tercera carretera", "Terza strada", "Troisième route"))
    m.actions(acts)
    ctl = [{"name": "A", "x": "Width*0.5", "y": "Height*0.5", "xcon": 0, "ycon": 2,
            "tip": kw("Kreuzung verschieben", "Move the junction", "Mover el cruce", "Spostare l'incrocio", "Déplacer le carrefour")},
           {"name": "E1", "x": "Width*0.5", "y": (f"Height*0.5+{n(arm)} mm*User.S", f"Height*0.5+{n(arm / 25)} in*User.S"), "xcon": 0, "ycon": 2,
            "xdyn": "Controls.A", "ydyn": "Height*0.5",
            "tip": kw("Ende des Arms", "End of the arm", "Final del brazo", "Fine del braccio", "Fin du bras")}]
    if k == 2:
        ctl.append({"name": "E2", "x": "Width*0.5", "y": (f"Height*0.5-{n(arm)} mm*User.S", f"Height*0.5-{n(arm / 25)} in*User.S"),
                    "xcon": 0, "ycon": 2, "xdyn": "Controls.A", "ydyn": "Height*0.5",
                    "tip": kw("Ende des zweiten Arms", "End of the second arm", "Final del segundo brazo", "Fine del secondo braccio",
                              "Fin du deuxième bras")})
    m.controls(ctl)
    conns = [("0", "Height*0.5"), ("Width", "Height*0.5"), ("Controls.E1", "Controls.E1.Y")]
    if k == 2:
        conns.append(("Controls.E2", "Controls.E2.Y"))
    m.connections(conns)
    axis = seg("0", "Height*0.5", "Width", "Height*0.5") + seg("Controls.A", "Height*0.5", "Controls.E1", "Controls.E1.Y")
    if k == 2:
        axis += seg("Controls.A", "Height*0.5", "Controls.E2", "Controls.E2.Y")
    m.geom(axis, nofill=True, noshow=True, comment="die Achse: Hauptstraße und Arme")
    p = "Sheet.1!"
    m.part(*line_part("Band", seg("0", "Height*0.5", "Width", "Height*0.5"), ROAD, f"{p}Height/{p}User.S"))
    m.part(*line_part("Arm1", seg(f"{p}Controls.A", "Height*0.5", f"{p}Controls.E1", f"{p}Controls.E1.Y"), ROAD, f"{p}User.W2/{p}User.S"))
    if k == 2:
        m.part(*line_part("Arm2", seg(f"{p}Controls.A", "Height*0.5", f"{p}Controls.E2", f"{p}Controls.E2.Y"), ROAD, f"{p}User.W3/{p}User.S"))
    # the marks of the main road, left and right of the junction (half the arm's width away) and half a width from the ends
    gap = f"MAX({p}User.W2{',' + p + 'User.W3' if k == 2 else ''})*0.5+{p}Height*0.5"
    marks = (seg("Height*0.5", "Height*0.5", f"MAX({p}Controls.A-{gap},Height*0.5)", "Height*0.5")
             + seg(f"MIN({p}Controls.A+{gap},Width-Height*0.5)", "Height*0.5", "Width-Height*0.5", "Height*0.5"))
    m.part(*line_part("Centre", marks, MARK, "0.75 pt", 'USE("Map centre line pattern")', "1", noshow=f"OR({p}User.Class=0,{p}User.Class>2)"))
    m.part(*line_part("Median", marks, MARK, "0.75 pt", "1", "1", noshow=f"{p}User.Class<>0"))
    return m


SYMBOLS = [route_number_1(), no_parking(), one_way(), railway_curve(), motorway(), information(), arrow_sign(), route_arrow(),
           prohibition(), services(), european_route(), route_number_2(), smart_road(1), smart_road(2), smart_road(3), smart_distance(),
           smart_junction(1), smart_junction(2), offset_road(), junction_number(), centre_line_pattern()]

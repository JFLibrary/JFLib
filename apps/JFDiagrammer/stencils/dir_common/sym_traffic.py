# sym_traffic.py -- (JD48) SH-220 Verkehr, first part (the probe sheet): traffic signs, a railway and the town dot.
#
# Traffic signs after the Vienna Convention on Road Signs and Signals (1968) in the form of the German StVO (F2, F14):
# shape and colour are the meaning (red octagon STOP, inverted triangle give way, red disc with a white bar no entry,
# blue square parking ...), so the colours are fixed (a justified exception like the safety signs of ISO 3864-1).
# Letters and pictograms are own angular drawings (no font: the sign looks the same everywhere).  A sign is a group of
# parts, one colour each (parts lying on each other do not cancel out as sections of one shape would), SelectMode 0.
# Paper size 8 mm (US 0.32 in); the shape's own text is a label under the sign.
#
# The railway is a 1-D line drawn with the line pattern "Map railway pattern" (JD38 `line_pattern: tile`: rails and
# sleepers in paper size along the line, also along bends); its ends glue to connection points.

import sym_poi2 as P2
from dcommon import (kw, sign, solid, regular, master, railway_pattern, PL, pS, seg, ellipse, rect, W, H, n, q,
                     SIGN_RED, SIGN_BLUE, SIGN_YELLOW, SIGN_GREEN, WHITE, BLACK, DARK, LIGHT, more)


def rows_of(items):
    """sym_poi2 items (fractions of the box, y up) as lists of geometry rows, one per section (holes in theirs)"""
    out = []
    for rows, _ in P2.pieces(items):
        out.append(rows)
    return out


def octagon(r):
    return P2.poly(regular(0.5, 0.5, r, 8, 22.5))


def stop_letters():
    t = 0.045
    s = P2.stroke([(0.315, 0.605), (0.18, 0.605), (0.18, 0.5), (0.315, 0.5), (0.315, 0.395), (0.18, 0.395)], t)
    tt = P2.poly([(0.345, 0.625), (0.485, 0.625), (0.485, 0.58), (0.4375, 0.58), (0.4375, 0.375), (0.3925, 0.375), (0.3925, 0.58),
                  (0.345, 0.58)])
    o = P2.poly([(0.515, 0.375), (0.655, 0.375), (0.655, 0.625), (0.515, 0.625)], [[(0.56, 0.42), (0.61, 0.42), (0.61, 0.58), (0.56, 0.58)]])
    p = P2.poly([(0.685, 0.375), (0.73, 0.375), (0.73, 0.475), (0.825, 0.475), (0.825, 0.625), (0.685, 0.625)],
                [[(0.73, 0.52), (0.78, 0.52), (0.78, 0.58), (0.73, 0.58)]])
    return [s, tt, o, p]


def stop():
    m = sign("stop_sign", "Stop sign",
             kw("Anhalten", "Stop", "Detención obligatoria", "Fermarsi e dare precedenza", "Arrêt"),
             kw("Halt! Vorfahrt gewähren: rotes Achteck mit weißem STOP (Wiener Übereinkommen, StVO Zeichen 206).",
                "Stop and give way: red octagon with a white STOP (Vienna Convention).",
                "Detención obligatoria: octógono rojo con STOP en blanco (Convención de Viena).",
                "Fermarsi e dare precedenza: ottagono rosso con STOP bianco (Convenzione di Vienna).",
                "Arrêt obligatoire : octogone rouge avec STOP blanc (Convention de Vienne)."),
             kw("Stopp, Halt, Stoppschild, Achteck", "stop, stop sign, octagon", "stop, alto, octógono", "stop, alt, ottagono", "stop, arrêt, octogone"),
             "Anhalten (SH-220, JD48): Achteck rot mit weißem Rand, die Buchstaben STOP als eigene eckige Zeichnung.")
    m.part(*solid(WHITE, rows_of([octagon(0.5)]), "Border"))
    m.part(*solid(SIGN_RED, rows_of([octagon(0.46)]), "Face"))
    m.part(*solid(WHITE, rows_of(stop_letters()), "Letters"))
    return m


def give_way():
    m = sign("give_way_sign", "Give way sign",
             kw("Vorfahrt achten", "Give way", "Ceda el paso", "Dare precedenza", "Cédez le passage"),
             kw("Vorfahrt gewähren: auf der Spitze stehendes Dreieck mit rotem Rand (Wiener Übereinkommen, StVO Zeichen 205).",
                "Give way: triangle on its point with a red border (Vienna Convention).",
                "Ceda el paso: triángulo invertido con borde rojo (Convención de Viena).",
                "Dare precedenza: triangolo capovolto con bordo rosso (Convenzione di Vienna).",
                "Cédez le passage : triangle pointe en bas à bord rouge (Convention de Vienne)."),
             kw("Vorfahrt, Vorfahrt gewähren, Dreieck", "give way, yield, triangle", "ceda el paso, triángulo", "dare precedenza, triangolo",
                "cédez le passage, triangle"),
             "Vorfahrt achten (SH-220, JD48): Dreieck mit der Spitze nach unten, roter Rand, weißes Feld.", 8, 7)
    m.part(*solid(SIGN_RED, rows_of([P2.poly([(0.0, 1.0), (1.0, 1.0), (0.5, 0.0)])]), "Border"))
    m.part(*solid(WHITE, rows_of([P2.poly([(0.17, 0.89), (0.83, 0.89), (0.5, 0.22)])]), "Face"))
    return m


def no_entry():
    m = sign("no_entry_sign", "No entry sign",
             kw("Keine Einfahrt", "No entry", "Dirección prohibida", "Senso vietato", "Sens interdit"),
             kw("Verbot der Einfahrt: rote Scheibe mit weißem Querbalken (Wiener Übereinkommen, StVO Zeichen 267).",
                "No entry: red disc with a white bar (Vienna Convention).",
                "Dirección prohibida: disco rojo con barra blanca (Convención de Viena).",
                "Senso vietato: disco rosso con barra bianca (Convenzione di Vienna).",
                "Sens interdit : disque rouge à barre blanche (Convention de Vienne)."),
             kw("Einfahrt verboten, Verbot, Einbahnstraße", "no entry, prohibition, one-way", "prohibido, dirección prohibida",
                "senso vietato, divieto", "sens interdit, interdiction"),
             "Keine Einfahrt (SH-220, JD48): rote Scheibe mit weißem Rand und weißem Balken.")
    m.part(*solid(WHITE, rows_of([P2.disc(0.5, 0.5, 0.5)]), "Border"))
    m.part(*solid(SIGN_RED, rows_of([P2.disc(0.5, 0.5, 0.465)]), "Face"))
    m.part(*solid(WHITE, rows_of([P2.rect(0.18, 0.42, 0.82, 0.58)]), "Bar"))
    return m


def no_access():
    m = sign("no_vehicles_sign", "No vehicles sign",
             kw("Durchfahrt verboten", "No vehicles", "Circulación prohibida", "Divieto di transito", "Circulation interdite"),
             kw("Verbot für Fahrzeuge aller Art: weiße Scheibe mit rotem Ring (Wiener Übereinkommen, StVO Zeichen 250).",
                "No vehicles: white disc with a red ring (Vienna Convention).",
                "Circulación prohibida: disco blanco con anillo rojo (Convención de Viena).",
                "Divieto di transito: disco bianco con anello rosso (Convenzione di Vienna).",
                "Circulation interdite : disque blanc à anneau rouge (Convention de Vienne)."),
             kw("Durchfahrt verboten, Verbot, Fahrverbot", "no vehicles, prohibition, closed", "prohibido, cerrado", "divieto, chiuso",
                "interdiction, fermé"),
             "Durchfahrt verboten (SH-220, JD48): weiße Scheibe, roter Ring (Breite 1/8 des Durchmessers).")
    m.part(*solid(SIGN_RED, rows_of([P2.disc(0.5, 0.5, 0.5)]), "Ring"))
    m.part(*solid(WHITE, rows_of([P2.disc(0.5, 0.5, 0.375)]), "Face"))
    return m


def parking():
    m = sign("parking_sign", "Parking sign",
             kw("Parkplatz", "Parking", "Aparcamiento", "Parcheggio", "Parking"),
             kw("Parken: blaues Quadrat mit weißem P (Wiener Übereinkommen, StVO Zeichen 314).",
                "Parking: blue square with a white P (Vienna Convention).",
                "Aparcamiento: cuadrado azul con P blanca (Convención de Viena).",
                "Parcheggio: quadrato blu con P bianca (Convenzione di Vienna).",
                "Parking : carré bleu avec un P blanc (Convention de Vienne)."),
             kw("Parkplatz, Parken, P", "parking, car park, P", "aparcamiento, P", "parcheggio, P", "parking, stationnement, P"),
             "Parkplatz (SH-220, JD48): blaues Quadrat mit weißem Rand, das eckige P von JD31/JD45.")
    m.part(*solid(WHITE, rows_of([P2.rect(0.0, 0.0, 1.0, 1.0)]), "Border"))
    m.part(*solid(SIGN_BLUE, rows_of([P2.rect(0.05, 0.05, 0.95, 0.95)]), "Face"))
    m.part(*solid(WHITE, rows_of(P2.xf(P2.P_letter(), s=1.05)), "Letter"))
    return m


def warning():
    m = sign("danger_sign", "Danger sign",
             kw("Warnschild", "Danger", "Peligro", "Pericolo", "Danger"),
             kw("Gefahrstelle: Dreieck mit rotem Rand und Ausrufezeichen (Wiener Übereinkommen, StVO Zeichen 101).",
                "Danger: triangle with a red border and an exclamation mark (Vienna Convention).",
                "Peligro: triángulo con borde rojo y signo de exclamación (Convención de Viena).",
                "Pericolo: triangolo con bordo rosso e punto esclamativo (Convenzione di Vienna).",
                "Danger : triangle à bord rouge avec un point d'exclamation (Convention de Vienne)."),
             kw("Gefahr, Gefahrstelle, Warnung, Dreieck", "danger, warning, hazard, triangle", "peligro, advertencia", "pericolo, avvertimento",
                "danger, avertissement"),
             "Warnschild (SH-220, JD48): Dreieck mit der Spitze nach oben, roter Rand, weißes Feld, schwarzes Ausrufezeichen.", 8, 7)
    m.part(*solid(SIGN_RED, rows_of([P2.poly([(0.0, 0.0), (1.0, 0.0), (0.5, 1.0)])]), "Border"))
    m.part(*solid(WHITE, rows_of([P2.poly([(0.17, 0.11), (0.83, 0.11), (0.5, 0.78)])]), "Face"))
    m.part(*solid(BLACK, rows_of([P2.poly([(0.47, 0.34), (0.53, 0.34), (0.545, 0.62), (0.455, 0.62)]), P2.rect(0.465, 0.2, 0.535, 0.28)]), "Mark"))
    return m


def traffic_light():
    m = sign("traffic_light", "Traffic light",
             kw("Ampel", "Traffic light", "Semáforo", "Semaforo", "Feu tricolore"),
             kw("Lichtzeichenanlage: Gehäuse mit rotem, gelbem und grünem Licht.",
                "Traffic signal: housing with a red, a yellow and a green light.",
                "Semáforo: caja con luz roja, amarilla y verde.",
                "Semaforo: corpo con luce rossa, gialla e verde.",
                "Feu tricolore : boîtier avec feux rouge, jaune et vert."),
             kw("Ampel, Lichtsignal, Kreuzung", "traffic light, signal, junction", "semáforo, señal", "semaforo, segnale", "feu, signal"),
             "Ampel (SH-220, JD48): dunkles Gehäuse, drei Lichter in den Signalfarben (fest).", 4, 9)
    m.cells(LockAspect="1")
    m.part(*solid(BLACK, rows_of([P2.rect(0.0, 0.0, 1.0, 1.0)]), "Housing"))
    m.part(*solid(SIGN_RED, rows_of([P2.disc(0.5, 0.79, 0.3)]), "Red"))
    m.part(*solid(SIGN_YELLOW, rows_of([P2.disc(0.5, 0.5, 0.3)]), "Yellow"))
    m.part(*solid(SIGN_GREEN, rows_of([P2.disc(0.5, 0.21, 0.3)]), "Green"))
    return m


def railway():
    m = master("railway", "Map railway",
               kw("Schienen", "Railway", "Vía férrea", "Binario", "Voie ferrée"),
               kw("Gleis aus Schienen und Schwellen (Linienmuster); die Enden kleben an Verbindungspunkte.",
                  "Track of rails and sleepers (a line pattern); its ends glue to connection points.",
                  "Vía de raíles y traviesas (patrón de línea); los extremos se pegan a puntos de conexión.",
                  "Binario di rotaie e traversine (motivo di linea); le estremità si incollano ai punti di connessione.",
                  "Voie de rails et de traverses (motif de ligne) ; les extrémités se collent aux points de connexion."),
               more(kw("Schienen, Gleis, Eisenbahn, Bahn", "railway, track, rail, train", "vía, ferrocarril, tren", "binario, ferrovia, treno",
                       "voie ferrée, rail, train"),
                    kw("Karte, Wegbeschreibung", "map, directions", "mapa, indicaciones", "mappa, indicazioni", "carte, itinéraire")),
               "Schienen (SH-220, JD48): 1D-Linie mit dem Linienmuster „Map railway pattern“ (Schienen und Schwellen in\n"
               "Papiergröße, auch in Bögen); Linienfarbe dunkel aus dem Design.", line_style="Connector", fill_style="Normal",
               text_style="Normal")
    m.cells(BeginX=PL(0), BeginY=PL(1), EndX=PL(40), EndY=PL(1), Height=PL(2), LineColor=DARK, LineWeight="0.5 pt",
            LinePattern='USE("Map railway pattern")', QuickStyleType="3", QuickStyleLineMatrix="2", BeginArrow="0", EndArrow="0")
    m.connections([("0", "Height*0.5"), ("Width", "Height*0.5")])
    m.geom(seg("0", "Height*0.5", "Width", "Height*0.5"), nofill=True, comment="das Gleis (Linienmuster)")
    return m


def town_dot():
    m = master("town_dot", "Town dot",
               kw("Punkt für Stadt", "Town dot", "Punto de ciudad", "Punto città", "Point de ville"),
               kw("Ortspunkt mit Namen; der gelbe Punkt verschiebt den Namen.",
                  "Dot of a town with its name; the yellow handle moves the name.",
                  "Punto de una ciudad con su nombre; el punto amarillo mueve el nombre.",
                  "Punto di una città con il suo nome; il punto giallo sposta il nome.",
                  "Point d'une ville avec son nom ; la poignée jaune déplace le nom."),
               kw("Ort, Stadt, Ortspunkt, Karte", "town, city, place, map", "ciudad, lugar, mapa", "città, luogo, mappa", "ville, lieu, carte"),
               "Punkt für Stadt (SH-220, JD48): gefüllter Kreis in der dunklen Designfarbe mit hellem Ring, der Name rechts\n"
               "daneben (Steuerpunkt „Text verschieben“ wie bei Visio).",
               text=kw("Ort", "Town", "Ciudad", "Città", "Ville"))
    m.cells(Width=PL(3), Height=PL(3), LockAspect="1", FillForegnd=DARK, FillBkgnd=DARK, FillPattern="1", LineColor=LIGHT,
            LineWeight="0.75 pt", LinePattern="1", ShdwPattern="0", TxtWidth=PL(30), TxtHeight=PL(5), TxtPinX="Controls.TextPos",
            TxtPinY="Controls.TextPos.Y", TxtLocPinX="0 mm", TxtLocPinY="TxtHeight*0.5", VerticalAlign="1")
    m.controls([{"name": "TextPos", "x": ("Width+1 mm", "Width+0.04 in"), "y": "Height*0.5", "xcon": 0, "ycon": 0,
                 "tip": kw("Text verschieben", "Move the text", "Mover el texto", "Sposta il testo", "Déplacer le texte")}])
    m.paras([{"HorzAlign": "0"}])
    m.chars([{"Size": "8 pt"}])
    m.connections([("Width*0.5", "Height*0.5")])
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")])
    return m


SYMBOLS = [stop(), give_way(), no_entry(), no_access(), parking(), warning(), traffic_light(), railway(), town_dot(), railway_pattern()]

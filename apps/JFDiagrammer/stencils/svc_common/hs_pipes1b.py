# hs_pipes1b.py -- (JD44) the masters of "Rohre und Ventile – Rohre 1" (stencils/piping_pipes1, SH-201) for
# make_services.py, second part: the rest of Visio's list.  Fittings the pipes glue to (cross, elbow);
# the kinds of line as connectors with JD38's line patterns (shared under NameUs of their own, the
# hidden pattern masters as well, USE() rewritten); pipe sections, marks and supports that sit in the
# pipe they are dropped on (kind inline: points 1 and 2 on the pipe through the middle of the box); the
# function marks of ISO 10628-2 (spray nozzle, rotation, agitator, foundation) as symbols.  Grid and
# look as JD38's symbols (5 mm grid, boxes of 10 mm, lines from the connector list, bodies tinted).

import math

from make_pid import T, Sym, Choice, line, body, ink, circle, rect, path, dashed, arrowhead, zigzag
from make_services import share
from pv_parts import d, ground

SYMBOLS = []
CAT = "Building;Pipe"
THROUGH = [(0, 5, "L"), (10, 5, "R")]
THROUGH20 = [(0, 5, "L"), (20, 5, "R")]
PIPE = line((0, 5), (10, 5))


def add(nameu, file, names, desc, keywords, pins, draw, comment, w=10, h=10, kind="inline", text="top", choices=(), objtype=1):
    SYMBOLS.append(Sym(nameu, file, w, h, names, desc, keywords, pins, draw, text=text, kind=kind, categories=CAT, choices=choices,
                       objtype=objtype, comment=comment))


def note(sym, text):
    """a shared master with the SH-201 note before JD38's comment"""
    sym.comment = text.rstrip() + "\n" + sym.comment
    return sym


# ---------------------------------------------------------------- fittings the pipes glue to
add("Building cross", "cross",
    T("Kreuzstück", "Cross fitting", "Cruz", "Raccordo a croce", "Croix"),
    T("Kreuzstück (Formstück mit vier Abgängen) nach DIN 2429: die Kreuzung mit den Verbindungsstrichen an den vier Enden; vier Enden für die Leitungen.",
      "Cross fitting (four-way fitting) to DIN 2429: the crossing with the joint strokes at its four ends; four ends for the pipes.",
      "Cruz (accesorio de cuatro vías) según DIN 2429: el cruce con los trazos de unión en sus cuatro extremos; cuatro extremos para las tuberías.",
      "Raccordo a croce (a quattro vie) secondo DIN 2429: l'incrocio con i tratti di giunzione alle quattro estremità; quattro estremità per i tubi.",
      "Croix (raccord à quatre voies) selon DIN 2429 : le croisement avec les traits de raccord à ses quatre extrémités ; quatre extrémités pour les tuyaux."),
    T("Kreuzstück, Kreuz, Formstück, Rohrkreuz, Fitting, DIN 2429", "cross, cross fitting, four-way fitting, fitting, DIN 2429",
      "cruz, accesorio en cruz, accesorio", "raccordo a croce, croce, raccordo", "croix, raccord en croix, raccord"),
    [(0, 5, "L"), (10, 5, "R"), (5, 10, "U"), (5, 0, "D")],
    [line((0, 5), (10, 5)), line((5, 0), (5, 10)), line((1.5, 3.5), (1.5, 6.5)), line((8.5, 3.5), (8.5, 6.5)),
     line((3.5, 1.5), (6.5, 1.5)), line((3.5, 8.5), (6.5, 8.5))],
    "Kreuzstück (SH-201, Visio: Kreuz; DIN 2429-2, Deutung): Kreuz 10 x 10 mm, an jedem Ende 1,5 mm vor dem Rand ein\n"
    "Verbindungsstrich 3 mm (allgemeine Rohrverbindung).  Ein Formstück: die Leitungen kleben an den vier Punkten.",
    kind="symbol", objtype=0)

# the elbow: 90 or 45 degrees, the outlet point follows the angle
R = 3.0
A45 = 5 - (math.sqrt(2) - 1) * R  # where the 45 degree arc starts, so that its end lies on y = x
E45 = (round(A45 + R * math.sqrt(0.5), 4), round(5 + R - R * math.sqrt(0.5), 4))
M45 = (round(A45 + R * math.sin(math.pi / 8), 4), round(5 + R - R * math.cos(math.pi / 8), 4))
M90 = (round(2 + R * math.sqrt(0.5), 4), round(8 - R * math.sqrt(0.5), 4))
ELBOW = Choice(
    "Angle", T("Winkel", "Angle", "Ángulo", "Angolo", "Angle"),
    T("Der Winkel des Rohrbogens", "The angle of the elbow", "El ángulo del codo", "L'angolo della curva", "L'angle du coude"),
    [T("90°", "90°", "90°", "90°", "90°"), T("45°", "45°", "45°", "45°", "45°")],
    0,
)
add("Building elbow", "elbow",
    T("Rohrbogen", "Elbow", "Codo", "Curva", "Coude"),
    T("Rohrbogen (Kniestück) 90° oder 45° nach DIN 2429: der Bogen mit den Verbindungsstrichen an beiden Enden; die Leitungen kleben an den Enden.",
      "Elbow 90° or 45° to DIN 2429: the bend with the joint strokes at both ends; the pipes glue to its ends.",
      "Codo de 90° o 45° según DIN 2429: la curva con los trazos de unión en ambos extremos; las tuberías se pegan a sus extremos.",
      "Curva a 90° o 45° secondo DIN 2429: la curva con i tratti di giunzione alle due estremità; i tubi si incollano alle estremità.",
      "Coude à 90° ou 45° selon DIN 2429 : la courbe avec les traits de raccord aux deux extrémités ; les tuyaux se collent à ses extrémités."),
    T("Rohrbogen, Bogen, Kniestück, Winkel, 90°, 45°, Formstück, DIN 2429", "elbow, bend, 90 degree, 45 degree, fitting, DIN 2429",
      "codo, curva, 90°, 45°, accesorio", "curva, gomito, 90°, 45°, raccordo", "coude, courbe, 90°, 45°, raccord"),
    [(0, 5, "L"), ("raw", "IF(User.Angle=1,Width,Width*0.5)", "Height", "IF(User.Angle=1,-0.7071,0)", "IF(User.Angle=1,-0.7071,-1)")],
    [line((1.5, 3.5), (1.5, 6.5)),
     path([("M", 0, 5), ("L", 2, 5), ("A", 5, 8, *M90), ("L", 5, 10)], show="User.Angle=0"), line((3.5, 8.5), (6.5, 8.5), show="User.Angle=0"),
     path([("M", 0, 5), ("L", round(A45, 4), 5), ("A", *E45, *M45), ("L", 10, 10)], show="User.Angle=1"),
     line((7.4393, 9.5607), (9.5607, 7.4393), show="User.Angle=1")],
    "Rohrbogen (SH-201, Visio: Kniestück 45° / 90°; DIN 2429-2, Deutung): Bogen r 3 mm, gerade Enden, 1,5 mm vor den\n"
    "Enden je ein Verbindungsstrich 3 mm.  90°: Eintritt links, Austritt oben in der Mitte; 45°: Austritt in der Ecke oben\n"
    "rechts (Punkt 2 folgt per Formel, Richtung 45 Grad).  Ein Formstück: die Leitungen kleben an den Punkten.",
    kind="symbol", choices=[ELBOW], objtype=0)

# ---------------------------------------------------------------- kinds of line: JD38's lines with their patterns


def kind_of_line(module, nu, new, file, names, keywords, comment, pattern=None, pipe=False):
    c = share(module, nu, new, file=file, names=names, categories="Building;Pipe" if pipe else "Building;Signal")
    if pattern:
        c.extra_shape = [x.replace(f'USE("PID pattern {pattern}")', f'USE("Building pattern {pattern}")') for x in c.extra_shape]
    if pipe:
        # a pipe with tracing: valves split it as they split the pipe
        c.kind = "pipe"
    c.keywords = {l: c.keywords[l] + ", " + keywords[l] for l in keywords}
    SYMBOLS.append(note(c, comment))


kind_of_line("sym_instruments2", "Traced line", "Building traced pipe", "traced_pipe",
             T("Beheizte oder gekühlte Leitung", "Heated or cooled line", "Línea calefactada o refrigerada", "Linea riscaldata o raffreddata",
               "Ligne chauffée ou refroidie"),
             T("Beheizt/Gekühlt, Begleitleitung", "heated/cooled, traced pipe", "calefactada, refrigerada", "riscaldata, raffreddata",
               "chauffée, refroidie"),
             "Beheizte oder gekühlte Leitung (SH-201, Visio: Beheizt/Gekühlt): eine Rohrleitung (Armaturen setzen sich hinein)\n"
             "mit JD38s Linienmuster „beheizt“ unter eigener NameU.", "traced", pipe=True)
kind_of_line("sym_instruments", "Signal line", "Building signal line", "signal_line",
             T("Signalleitung", "Signal line", "Línea de señal", "Linea di segnale", "Ligne de signal"),
             T("Signalleitung, Wirkungslinie", "signal line, impulse line", "línea de señal", "linea di segnale", "ligne de signal"),
             "Signalleitung (SH-201, Visio: Signalleitung): JD38s Wirkungslinie allgemein.")
kind_of_line("sym_instruments", "Electric signal", "Building electric line", "electric_line",
             T("Elektrische Leitung", "Electric line", "Línea eléctrica", "Linea elettrica", "Ligne électrique"),
             T("Elektrische Leitung, Elektrisch", "electric line, electrical", "línea eléctrica", "linea elettrica", "ligne électrique"),
             "Elektrische Leitung (SH-201, Visio: Elektrische Leitung): JD38s elektrisches Signal (gestrichelt, ISA 5.1).", "electric")
kind_of_line("sym_instruments", "Pneumatic signal", "Building pneumatic line", "pneumatic_line",
             T("Pneumatische Leitung", "Pneumatic line", "Línea neumática", "Linea pneumatica", "Ligne pneumatique"),
             T("Pneumatische Leitung, Pneum. Leitung, Druckluftleitung, Steuerluft", "pneumatic line, air line, instrument air",
               "línea neumática, aire comprimido", "linea pneumatica, aria compressa", "ligne pneumatique, air comprimé"),
             "Pneumatische Leitung (SH-201, Visio: Pneum. Leitung): JD38s pneumatisches Signal (zwei Schrägstriche, ISA 5.1).",
             "pneumatic")
kind_of_line("sym_instruments", "Hydraulic signal", "Building hydraulic line", "hydraulic_line",
             T("Hydraulische Leitung", "Hydraulic line", "Línea hidráulica", "Linea idraulica", "Ligne hydraulique"),
             T("Hydraulische Leitung, Hydraulikleitung", "hydraulic line", "línea hidráulica", "linea idraulica", "ligne hydraulique"),
             "Hydraulische Leitung (SH-201, Visio: Hydraulische Leitung): JD38s hydraulisches Signal (ISA 5.1).", "hydraulic")
kind_of_line("sym_instruments", "Capillary tube", "Building capillary line", "capillary_line",
             T("Kapillarleitung", "Capillary line", "Línea capilar", "Linea capillare", "Ligne capillaire"),
             T("Kapillarleitung, Kapillare", "capillary line, capillary", "línea capilar", "linea capillare", "ligne capillaire"),
             "Kapillarleitung (SH-201, Visio: Kapillarleitung): JD38s Kapillarrohr (X in Abständen, ISA 5.1).", "capillary")
kind_of_line("sym_instruments2", "Radio signal", "Building radiation line", "radiation_line",
             T("Strahlungsleitung", "Radiation line", "Línea de radiación", "Linea di radiazione", "Ligne de rayonnement"),
             T("Strahlungsleitung, Strahlung, Funk, Licht, Wärmestrahlung", "radiation line, radiation, radio, light",
               "radiación, radio, luz", "radiazione, radio, luce", "rayonnement, radio, lumière"),
             "Strahlungsleitung (SH-201, Visio: Strahlungsleitung; Deutung): JD38s elektromagnetisches Signal, nicht geführt\n"
             "(ISA 5.1: Wärme, Funk, Licht, Strahlung durch den Raum).", "em unguided")
kind_of_line("sym_instruments", "Data link", "Building system link", "system_link",
             T("Systemverbindung", "System link", "Enlace del sistema", "Collegamento di sistema", "Liaison système"),
             T("Systemverbindung, Interne Verbindung, Software, Daten", "system link, internal link, software link, data link",
               "enlace interno, datos", "collegamento interno, dati", "liaison interne, données"),
             "Systemverbindung (SH-201, Visio: Interne Verbindung): JD38s Datenverbindung (ISA 5.1: interne Systemverbindung,\n"
             "Software oder Daten).", "data")
kind_of_line("sym_instruments2", "Mechanical link", "Building mechanical link", "mechanical_link",
             T("Mechanische Verbindung", "Mechanical link", "Enlace mecánico", "Collegamento meccanico", "Liaison mécanique"),
             T("Mechanische Verbindung, Gestänge", "mechanical connection, linkage", "conexión mecánica", "collegamento meccanico",
               "liaison mécanique"),
             "Mechanische Verbindung (SH-201, Visio: Mechanische Verbindung): JD38s mechanische Verbindung (ISA 5.1).", "mechanical")
kind_of_line("sym_instruments2", "Electric tracing", "Building electric tracing", "electric_tracing",
             T("Begleitheizung", "Electric tracing", "Traceado eléctrico", "Tracciatura elettrica", "Traçage électrique"),
             T("Begleitheizung, Elektr. Einrichtung, Heizband, Rohrbegleitheizung", "electric tracing, heat tracing, trace heating",
               "traceado eléctrico, cable calefactor", "tracciatura elettrica, cavo scaldante", "traçage électrique, câble chauffant"),
             "Begleitheizung (SH-201, Visio: Elektr. Einrichtung; Deutung): eine Rohrleitung (Armaturen setzen sich hinein) mit\n"
             "JD38s Linienmuster „Begleitheizung“ unter eigener NameU.", "electric tracing", pipe=True)
# the hidden line patterns the lines name in USE(): JD38's tiles under NameUs of their own
for pat in ("traced", "electric", "pneumatic", "hydraulic", "capillary", "em unguided", "data", "mechanical", "electric tracing"):
    mod = "sym_instruments" if pat in ("electric", "pneumatic", "hydraulic", "capillary", "data") else "sym_instruments2"
    SYMBOLS.append(share(mod, f"PID pattern {pat}", f"Building pattern {pat}", file="pattern_" + pat.replace(" ", "_")))

# ---------------------------------------------------------------- pipe sections (20 x 10 mm, in the pipe)
add("Building double-walled pipe", "double_walled",
    T("Doppelwandiges Rohr", "Double-walled pipe", "Tubería de doble pared", "Tubo a doppia parete", "Tuyau à double paroi"),
    d("Doppelwandiges Rohr: die äußere Wand um die Leitung, an beiden Enden auf sie zusammengeführt.",
      "Double-walled pipe: the outer wall round the pipe, closed onto it at both ends.",
      "Tubería de doble pared: la pared exterior alrededor del tubo, cerrada sobre él en ambos extremos.",
      "Tubo a doppia parete: la parete esterna attorno al tubo, chiusa su di esso alle due estremità.",
      "Tuyau à double paroi : la paroi extérieure autour du tuyau, refermée sur lui aux deux extrémités."),
    T("Doppelwandig, Doppelrohr, Rohr im Rohr, doppelwandiges Rohr", "double-walled, double containment, pipe in pipe",
      "doble pared, tubo en tubo", "doppia parete, tubo nel tubo", "double paroi, tube dans tube"),
    THROUGH20,
    [line((0, 5), (20, 5)), line((1.5, 5), (3.5, 7.5), (16.5, 7.5), (18.5, 5), (16.5, 2.5), (3.5, 2.5), (1.5, 5))],
    "Doppelwandiges Rohr (SH-201, Visio: Doppelwandig…; Deutung): Kasten 20 x 10 mm, die Leitung durch, die äußere Wand\n"
    "5 mm hoch, an den Enden schräg auf die Leitung geführt (ungefüllt, zum Unterschied vom Mantelrohr).", w=20)
add("Building insulated pipe", "insulated",
    T("Gedämmte Leitung", "Insulated pipe", "Tubería aislada", "Tubo isolato", "Tuyau isolé"),
    d("Gedämmte (isolierte) Leitung: die Dämmung als Zickzack-Schraffur nach ISO 128 über und unter der Leitung.",
      "Insulated pipe: the insulation as zigzag hatching to ISO 128 above and below the pipe.",
      "Tubería aislada: el aislamiento como rayado en zigzag según ISO 128 encima y debajo del tubo.",
      "Tubo isolato: l'isolamento come tratteggio a zigzag secondo ISO 128 sopra e sotto il tubo.",
      "Tuyau isolé : l'isolant en hachures en zigzag selon l'ISO 128 au-dessus et au-dessous du tuyau."),
    T("Gedämmt, Isoliert, Dämmung, Wärmedämmung, Kältedämmung", "insulated, insulation, thermal insulation, lagging",
      "aislado, aislamiento térmico", "isolato, isolamento termico", "isolé, isolation thermique, calorifuge"),
    THROUGH20,
    [line((0, 5), (20, 5)), line((3, 2.5), (17, 2.5), (17, 7.5), (3, 7.5), (3, 2.5)),
     zigzag(3, 17, 6.5, 7, 0.85), zigzag(3, 17, 3.5, 7, 0.85)],
    "Gedämmte Leitung (SH-201, Visio: Isoliert; Deutung): Kasten 20 x 10 mm, die Leitung durch, die Dämmung 14 x 5 mm\n"
    "umrandet, darin die Zickzack-Schraffur für Dämmstoffe (ISO 128-50) über und unter der Leitung.", w=20)
add("Building jacketed pipe", "jacketed",
    T("Mantelrohr", "Jacketed pipe", "Tubería encamisada", "Tubo incamiciato", "Tuyau à double enveloppe"),
    d("Mantelrohr (Überschiebrohr): ein getöntes Rohr über einem Stück der Leitung, die durch es hindurchläuft.",
      "Jacketed pipe (sleeve): a tinted pipe over a length of the line, which runs through it.",
      "Tubería encamisada (manguito): un tubo tintado sobre un tramo de la línea, que pasa por dentro.",
      "Tubo incamiciato (camicia): un tubo colorato sopra un tratto della linea, che vi passa attraverso.",
      "Tuyau à double enveloppe (fourreau) : un tuyau teinté sur une longueur de la ligne, qui le traverse."),
    T("Mantelrohr, Überschiebrohr, Schutzrohr, Hüllrohr, Heizmantel", "jacketed pipe, sleeve, casing pipe, heating jacket",
      "tubería encamisada, camisa, tubo de protección", "tubo incamiciato, camicia, tubo di protezione", "double enveloppe, fourreau, gaine"),
    THROUGH20,
    [rect(3, 2.5, 17, 7.5), line((0, 5), (20, 5))],
    "Mantelrohr (SH-201, Visio: Überschiebrohr; ISO 10628-2, Deutung): Kasten 20 x 10 mm, das Mantelrohr 14 x 5 mm getönt\n"
    "mit geschlossenen Enden, die Leitung läuft durch.", w=20)

# ---------------------------------------------------------------- marks in the pipe
add("Building flow arrow", "flow_arrow",
    T("Fließrichtungspfeil", "Flow arrow", "Flecha de flujo", "Freccia di flusso", "Flèche d'écoulement"),
    d("Fließrichtung nach ISO 10628-2: ein volles Dreieck auf der Leitung, die Spitze in Fließrichtung.",
      "Flow direction to ISO 10628-2: a solid triangle on the pipe, its tip in the direction of flow.",
      "Sentido del flujo según ISO 10628-2: un triángulo lleno sobre la tubería, la punta en el sentido del flujo.",
      "Direzione del flusso secondo ISO 10628-2: un triangolo pieno sul tubo, la punta nel senso del flusso.",
      "Sens d'écoulement selon l'ISO 10628-2 : un triangle plein sur la tuyauterie, la pointe dans le sens de l'écoulement."),
    T("Fließrichtung, Flussrichtung, Pfeil, Strömungsrichtung, ISO 10628", "flow direction, flow arrow, direction of flow",
      "sentido del flujo, flecha", "direzione del flusso, freccia", "sens d'écoulement, flèche"),
    THROUGH, [PIPE, ink((7.5, 5), (3.5, 6.75), (3.5, 3.25))],
    "Fließrichtungspfeil (SH-201, Visio: Flussrichtung; ISO 10628-2): volles Dreieck 4 x 3,5 mm (Teil Ink) auf der Leitung,\n"
    "Spitze nach rechts (Punkt 2); dreht sich mit der Leitung.")
add("Building size change", "size_change",
    T("Nennweitenwechsel", "Change of pipe size", "Cambio de diámetro", "Cambio di diametro", "Changement de diamètre"),
    d("Wechsel der Nennweite ohne Formstück: der Absatz von der größeren zur kleineren Nennweite.",
      "Change of nominal size without a fitting: the step from the larger to the smaller size.",
      "Cambio de diámetro nominal sin accesorio: el escalón del diámetro mayor al menor.",
      "Cambio di diametro nominale senza raccordo: il gradino dal diametro maggiore al minore.",
      "Changement de diamètre nominal sans raccord : le gradin du grand au petit diamètre."),
    T("Nennweitenwechsel, Nennweitenänderung, Änderung im Rohrdurchmesser, Durchmesser, Absatz", "change of size, diameter change, step",
      "cambio de diámetro, escalón", "cambio di diametro, gradino", "changement de diamètre, gradin"),
    THROUGH, [body((1.5, 3), (5, 3), (5, 4), (8.5, 4), (8.5, 6), (5, 6), (5, 7), (1.5, 7)), line((0, 5), (1.5, 5)), line((8.5, 5), (10, 5))],
    "Nennweitenwechsel (SH-201, Visio: Änderung im Rohrdurchmesser; Deutung): das Rohrstück getönt mit dem Absatz von\n"
    "4 auf 2 mm Höhe in der Mitte (das Reduzierstück zeigt den Kegel).")
SYMBOLS.append(note(share("sym_valves", "Reducer", "Building reducer", file="reducer", categories=CAT),
                    "Reduzierung (SH-201, Visio: Reduzierstück): JD38s Reduzierstück."))
add("Building vibration damper", "vibration_damper",
    T("Schwingungsdämpfer", "Vibration damper", "Amortiguador de vibraciones", "Antivibrante", "Amortisseur de vibrations"),
    d("Schwingungsgedämpfte Auflagerung der Leitung: die Feder zwischen Leitung und Boden.",
      "Vibration-damped support of the pipe: the spring between pipe and ground.",
      "Apoyo amortiguado de la tubería: el muelle entre el tubo y el suelo.",
      "Appoggio antivibrante del tubo: la molla tra il tubo e il suolo.",
      "Appui antivibratile du tuyau : le ressort entre le tuyau et le sol."),
    T("Schwingungsdämpfer, Schwingungsdämpfung, Vibrationsgedämpft, Federlager, Körperschall", "vibration damper, vibration isolator, spring support",
      "amortiguador, antivibratorio", "antivibrante, supporto a molla", "amortisseur, antivibratile, support à ressort"),
    THROUGH, [PIPE, line((5, 5), (5, 4.5), (6.2, 4.0), (3.8, 3.25), (6.2, 2.5), (3.8, 1.75), (5, 1.5))] + ground(1.5, 2, 8),
    "Schwingungsdämpfer (SH-201, Visio: Vibrationsgedämpft; Deutung): die Leitung auf einer Feder (Zickzack) über dem\n"
    "schraffierten Boden.")
add("Building weight load", "weight_load",
    T("Gewichtsbelastung", "Weight load", "Carga de peso", "Carico a peso", "Charge pondérale"),
    d("Gewichtsbelastung der Leitung: das Gewicht hängt an der Leitung.",
      "Weight load on the pipe: the weight hangs from the pipe.",
      "Carga de peso en la tubería: el peso cuelga del tubo.",
      "Carico a peso sul tubo: il peso pende dal tubo.",
      "Charge pondérale sur le tuyau : le poids pend au tuyau."),
    T("Gewichtsbelastung, Gewicht, Gewichtseinrichtung, Belastung, Last", "weight load, weight, weighted, load",
      "carga, peso", "carico, peso", "charge, poids"),
    THROUGH, [PIPE, line((5, 5), (5, 3)), rect(3.5, 0.5, 6.5, 3, kind="ink")],
    "Gewichtsbelastung (SH-201, Visio: Gewichtseinrichtung; Deutung): an einem Stab unter der Leitung ein voller Block\n"
    "3 x 2,5 mm (Teil Ink).")

# ---------------------------------------------------------------- function marks (ISO 10628-2)
add("Building spray nozzle", "spray_nozzle",
    T("Sprühdüse", "Spray nozzle", "Boquilla de pulverización", "Ugello spruzzatore", "Buse de pulvérisation"),
    T("Sprühdüse am Ende einer Leitung nach ISO 10628-2: die volle Düse mit dem gestrichelten Sprühkegel; die Leitung klebt oben am Verbindungspunkt.",
      "Spray nozzle at the end of a pipe to ISO 10628-2: the solid nozzle with the dashed spray cone; the pipe glues to the connection point at the top.",
      "Boquilla de pulverización al final de una tubería según ISO 10628-2: la boquilla llena con el cono a trazos; la tubería se pega arriba.",
      "Ugello spruzzatore alla fine di una tubazione secondo ISO 10628-2: l'ugello pieno con il cono tratteggiato; il tubo si incolla in alto.",
      "Buse de pulvérisation en bout de tuyauterie selon l'ISO 10628-2 : la buse pleine avec le cône en tirets ; le tuyau se colle en haut."),
    T("Sprühdüse, Sprühvorrichtung, Düse, Sprinkler, Sprühkegel, ISO 10628", "spray nozzle, spray device, nozzle, sprinkler",
      "boquilla, pulverizador", "ugello, spruzzatore", "buse, pulvérisateur"),
    [(5, 10, "U")],
    [line((5, 10), (5, 6.5)), ink((3.5, 6.5), (6.5, 6.5), (5, 4.5))] +
    [dashed((5, 4.5), (x, 0.5), dash=0.8, gap=0.5) for x in (1, 3, 5, 7, 9)],
    "Sprühdüse (SH-201, Visio: Sprühvorrichtung; ISO 10628-2, Deutung): die Leitung von oben (Punkt 1), die Düse als volles\n"
    "Dreieck (Teil Ink), der Sprühkegel aus fünf gestrichelten Strahlen wie in JD38s Sprühturm.  Ein Endstück.",
    kind="symbol", text="right")


def turning(cw):
    """an arc of 260 degrees round the middle with its arrowhead: clockwise from the left over the top"""
    s = 1 if cw else -1
    r = 3.5
    end = math.radians(-80 if cw else 260)
    mid = math.radians(-40 if cw else 220)
    p0 = (5 - s * r, 5)
    e = (round(5 + r * math.cos(end), 4), round(5 + r * math.sin(end), 4))
    m = (round(5 + r * math.cos(mid), 4), round(5 + r * math.sin(mid), 4))
    tang = (math.sin(end), -math.cos(end)) if cw else (-math.sin(end), math.cos(end))
    tip = (round(e[0] + 1.4 * tang[0], 4), round(e[1] + 1.4 * tang[1], 4))
    show = f"User.Direction={0 if cw else 1}"
    return [path([("M", *p0), ("A", 5 + s * r, 5, 5, 8.5), ("A", *e, *m)], show=show), arrowhead(tip, e, 2.0, 1.6, show=show)]


TURN = Choice(
    "Direction", T("Drehsinn", "Direction", "Sentido", "Senso", "Sens"),
    T("Im Uhrzeigersinn (rechts) oder gegen ihn (links)", "Clockwise or counter-clockwise", "Horario o antihorario", "Orario o antiorario",
      "Horaire ou antihoraire"),
    [T("Rechts", "Clockwise", "Horario", "Orario", "Horaire"), T("Links", "Counter-clockwise", "Antihorario", "Antiorario", "Antihoraire")],
    0,
)
add("Building rotation", "rotation",
    T("Drehbewegung", "Rotary motion", "Movimiento giratorio", "Moto rotatorio", "Mouvement rotatif"),
    T("Kennzeichen einer Drehbewegung nach ISO 10628-2: ein Kreisbogen mit Pfeilspitze, rechts- oder linksdrehend.",
      "Mark of a rotary motion to ISO 10628-2: a circular arc with an arrowhead, clockwise or counter-clockwise.",
      "Marca de movimiento giratorio según ISO 10628-2: un arco con punta de flecha, horario o antihorario.",
      "Segno di moto rotatorio secondo ISO 10628-2: un arco con punta di freccia, orario o antiorario.",
      "Marque de mouvement rotatif selon l'ISO 10628-2 : un arc avec pointe de flèche, horaire ou antihoraire."),
    T("Drehbewegung, Rotation, Rotationsbewegung, Drehrichtung, Drehsinn", "rotary motion, rotation, direction of rotation",
      "giro, rotación, sentido de giro", "rotazione, senso di rotazione", "rotation, sens de rotation"),
    [], turning(True) + turning(False),
    "Drehbewegung (SH-201, Visio: Rotationsbewegung; ISO 10628-2, Deutung): Kreisbogen r 3,5 mm über 260 Grad mit voller\n"
    "Pfeilspitze, im oder gegen den Uhrzeigersinn.  Ein Kennzeichen ohne Verbindungspunkte.",
    kind="symbol", text="right", choices=[TURN], objtype=1)
SYMBOLS.append(note(share("sym_equipment", "Agitator", "Building agitator", file="agitator", categories=CAT),
                    "Rührwerk (SH-201, Visio: Rühreinr./Gerät): JD38s Rührwerk."))
add("Building foundation", "foundation",
    T("Fundament", "Foundation", "Cimentación", "Fondazione", "Fondation"),
    T("Fundament unter einem Gerät: der getönte Block im Boden, der Boden schraffiert; das Gerät klebt oben am Verbindungspunkt.",
      "Foundation under a machine: the tinted block in the ground, the ground hatched; the machine glues to the connection point at the top.",
      "Cimentación bajo una máquina: el bloque tintado en el suelo, el suelo rayado; la máquina se pega arriba.",
      "Fondazione sotto una macchina: il blocco colorato nel terreno, il terreno tratteggiato; la macchina si incolla in alto.",
      "Fondation sous une machine : le bloc teinté dans le sol, le sol hachuré ; la machine se colle en haut."),
    T("Fundament, Sockel, Maschinenfundament, Betonsockel", "foundation, base, plinth, machine foundation",
      "cimentación, base, zócalo", "fondazione, basamento, zoccolo", "fondation, socle, massif"),
    [(10, 10, "U")],
    [rect(4, 2, 16, 10)] + ground(5, 0, 4) + ground(5, 16, 20),
    "Fundament (SH-201, Visio: Fundament; Deutung): Kasten 20 x 10 mm, der Block 12 x 8 mm getönt, zur Hälfte im Boden;\n"
    "die Bodenlinie links und rechts schraffiert.  Punkt oben in der Mitte für das Gerät.",
    kind="symbol", w=20, text="bottom")

# ---------------------------------------------------------------- supports in the pipe
add("Building pipe stop", "pipe_stop",
    T("Anschlag", "Pipe stop", "Tope", "Arresto", "Butée"),
    d("Anschlag (Axialanschlag) der Rohrleitung: ein Bund auf der Leitung vor festen Anschlägen.",
      "Pipe stop (axial stop): a collar on the pipe in front of fixed stops.",
      "Tope axial de la tubería: un collar sobre el tubo frente a topes fijos.",
      "Arresto assiale del tubo: un collare sul tubo davanti a fermi fissi.",
      "Butée axiale du tuyau : un collier sur le tuyau devant des butées fixes."),
    T("Anschlag, Axialanschlag, Begrenzung, Rohrhalterung", "pipe stop, axial stop, limit stop, pipe support",
      "tope, tope axial", "arresto, fermo assiale", "butée, butée axiale"),
    THROUGH, [rect(3, 3.5, 5, 6.5), PIPE, rect(5.75, 1.5, 6.75, 3.25, kind="ink"), rect(5.75, 6.75, 6.75, 8.5, kind="ink")],
    "Anschlag (SH-201, Visio: Anschlag; Deutung): ein getönter Bund 2 x 3 mm auf der Leitung, rechts davor die festen\n"
    "Anschläge oben und unten (Teil Ink).")
ANCHOR = Choice(
    "Anchor", T("Festpunkt", "Anchor", "Punto fijo", "Punto fisso", "Point fixe"),
    T("Die Stütze als Festpunkt (Kreuz) oder als Gleitlager", "The support as an anchor (cross) or as a sliding support",
      "El soporte como punto fijo (cruz) o deslizante", "Il supporto come punto fisso (croce) o scorrevole",
      "Le support en point fixe (croix) ou glissant"),
    None, 1,
)
add("Building pipe support", "pipe_support",
    T("Rohrstütze", "Pipe support", "Soporte de tubería", "Supporto del tubo", "Support de tuyau"),
    d("Rohrstütze auf dem Boden, als Festpunkt mit dem Kreuz über der Leitung.",
      "Pipe support on the ground, as an anchor with the cross over the pipe.",
      "Soporte de tubería sobre el suelo, como punto fijo con la cruz sobre el tubo.",
      "Supporto del tubo a terra, come punto fisso con la croce sul tubo.",
      "Support de tuyau au sol, en point fixe avec la croix sur le tuyau."),
    T("Rohrstütze, Stütze, Stütze/Anker, Festpunkt, Auflager, Gleitlager", "pipe support, support, anchor, sliding support",
      "soporte, punto fijo", "supporto, punto fisso", "support, point fixe"),
    THROUGH, [PIPE, line((5, 5), (5, 2))] + ground(2, 2, 8) +
    [line((3.5, 3.5), (6.5, 6.5), show="User.Anchor=1"), line((3.5, 6.5), (6.5, 3.5), show="User.Anchor=1")],
    "Rohrstütze (SH-201, Visio: Stütze/Anker; Deutung): Stütze 3 mm auf schraffiertem Boden; Festpunkt (Kreuz 3 x 3 mm wie\n"
    "der Festpunkt) an, abgeschaltet ein Gleitlager.",
    choices=[ANCHOR])
add("Building pipe hanger", "pipe_hanger",
    T("Rohraufhängung", "Pipe hanger", "Colgador de tubería", "Pendino", "Suspente de tuyau"),
    d("Hängelager der Rohrleitung: die Schelle um die Leitung an einer Stange von der Decke.",
      "Pipe hanger: the clamp round the pipe on a rod from the ceiling.",
      "Colgador de tubería: la abrazadera alrededor del tubo en una varilla desde el techo.",
      "Pendino: il collare attorno al tubo su un'asta dal soffitto.",
      "Suspente : le collier autour du tuyau sur une tige depuis le plafond."),
    T("Rohraufhängung, Hängelager, Rohrschelle, Gewindestange, Pendelhänger", "pipe hanger, hanger, clamp, rod hanger",
      "colgador, abrazadera", "pendino, collare", "suspente, collier"),
    THROUGH, [PIPE, circle(5, 5, 1.3, kind="line"), line((5, 6.3), (5, 8.5))] + ground(8.5, 2, 8, up=True),
    "Rohraufhängung (SH-201, Visio: Hängelager; Deutung): Schelle Ø 2,6 mm um die Leitung, Stange bis 8,5 mm, die Decke\n"
    "schraffiert darüber.")
add("Building access point", "access_point",
    T("Revisionsöffnung", "Access point", "Registro", "Ispezione", "Regard"),
    d("Revisions- oder Reinigungsöffnung der Leitung: ein Stutzen mit Deckel (Blindflansch).",
      "Access or cleaning opening of the pipe: a branch with a cover (blind flange).",
      "Registro o abertura de limpieza: una tubuladura con tapa (brida ciega).",
      "Apertura di ispezione o pulizia: un tronchetto con coperchio (flangia cieca).",
      "Regard ou ouverture de nettoyage : une tubulure avec couvercle (bride pleine)."),
    T("Revisionsöffnung, Reinigungsöffnung, Zugriffspunkt, Putzöffnung, Inspektion", "access point, cleanout, inspection opening",
      "registro, limpieza, inspección", "ispezione, pulizia", "regard, trappe de visite, nettoyage"),
    THROUGH, [PIPE, line((5, 5), (5, 7)), line((3.25, 7), (6.75, 7)), rect(3.25, 8, 6.75, 9, kind="ink")],
    "Revisionsöffnung (SH-201, Visio: Zugriffspunkt; Deutung): Stutzen 2 mm nach oben mit Flanschstrich und Deckel als\n"
    "voller Blindflansch 3,5 x 1 mm (wie JD38s Rohrverschluss).")
add("Building flap", "flap",
    T("Klappe", "Flap", "Clapeta", "Clapet", "Clapet"),
    d("Klappe in der Rohrleitung: die Klappe hängt an ihrem Gelenk im Gehäuse zwischen zwei Flanschen.",
      "Flap in the pipe: the flap hangs from its hinge in the body between two flanges.",
      "Clapeta en la tubería: la clapeta cuelga de su bisagra en el cuerpo entre dos bridas.",
      "Clapet nel tubo: il clapet pende dalla sua cerniera nel corpo tra due flange.",
      "Clapet dans la tuyauterie : le clapet pend à sa charnière dans le corps entre deux brides."),
    T("Klappe, Klappen, Pendelklappe, Schwenkklappe", "flap, damper, hinged flap, swing flap",
      "clapeta, compuerta", "clapet, serranda", "clapet, volet"),
    THROUGH, [line((0, 5), (3, 5)), line((7, 5), (10, 5)), line((3, 2.5), (3, 7.5)), line((7, 2.5), (7, 7.5)),
              line((5, 7.5), (6.1, 3)), circle(5, 7.5, 0.6, kind="ink")],
    "Klappe (SH-201, Visio: Klappen; Deutung): zwischen zwei Flanschstrichen 5 mm die Klappe als Strich vom Gelenk oben\n"
    "(voller Punkt) schräg nach unten; die Absperrklappe mit Scheibe ist JD38s, in Ventile 1.")
EJ = Choice(
    "Form", T("Form", "Form", "Forma", "Forma", "Forme"),
    T("U-Bogen oder Lyrabogen", "U-bend or lyre bend", "Curva en U o lira", "Curva a U o lira", "Lyre en U ou en oméga"),
    [T("U-Bogen", "U-bend", "Curva en U", "Curva a U", "Lyre en U"), T("Lyrabogen", "Lyre bend", "Lira", "Lira", "Lyre en oméga")],
    0,
)
add("Building expansion loop", "expansion_loop",
    T("Ausgleichsrohr", "Expansion loop", "Lira de dilatación", "Lira di dilatazione", "Lyre de dilatation"),
    d("Ausgleichsrohr (Dehnungsbogen) nach DIN 2429: die Leitung als U-Bogen oder Lyrabogen über der Achse.",
      "Expansion loop to DIN 2429: the pipe as a U-bend or lyre bend above its axis.",
      "Lira de dilatación según DIN 2429: el tubo en curva en U o lira sobre su eje.",
      "Lira di dilatazione secondo DIN 2429: il tubo a curva a U o lira sopra l'asse.",
      "Lyre de dilatation selon DIN 2429 : le tuyau en U ou en oméga au-dessus de son axe."),
    T("Ausgleichsrohr, Dehnungsbogen, U-Bogen, Lyrabogen, Omegabogen, Dehnungsausgleich", "expansion loop, expansion bend, U-bend, lyre bend",
      "lira, curva de dilatación", "lira, curva di dilatazione", "lyre, boucle de dilatation"),
    THROUGH,
    [path([("M", 0, 5), ("L", 1.5, 5), ("A", 2.5, 6, 2.2071, 5.2929), ("L", 2.5, 8), ("A", 3.5, 9, 2.7929, 8.7071), ("L", 6.5, 9),
           ("A", 7.5, 8, 7.2071, 8.7071), ("L", 7.5, 6), ("A", 8.5, 5, 7.7929, 5.2929), ("L", 10, 5)], show="User.Form=0"),
     path([("M", 0, 5), ("L", 3.5, 5), ("A", 5, 9.5, 2.5, 7), ("A", 6.5, 5, 7.5, 7), ("L", 10, 5)], show="User.Form=1")],
    "Ausgleichsrohr (SH-201, Visio: Ausgleichrohr; DIN 2429-2, Deutung): U-Bogen 5 x 4 mm mit Ecken r 1 mm oder Lyrabogen\n"
    "(Kreis r 2,5 mm über der Leitung) über der Achse.  Die Faltenbälge zeigt der Kompensator.",
    choices=[EJ])
add("Building slip socket", "slip_socket",
    T("Muffenerweiterung", "Slip socket", "Manguito de dilatación", "Manicotto di dilatazione", "Manchon de dilatation"),
    d("Muffenerweiterung (Gleitmuffe): das Rohrende gleitet in einer langen Muffe mit Stopfbuchse und hat Platz zur Dehnung.",
      "Slip socket: the pipe end slides in a long socket with a gland and has room to expand.",
      "Manguito de dilatación: el extremo del tubo se desliza en un manguito largo con prensaestopas y tiene espacio para dilatarse.",
      "Manicotto di dilatazione: l'estremità del tubo scorre in un manicotto lungo con premistoppa e ha spazio per dilatarsi.",
      "Manchon de dilatation : le bout du tuyau glisse dans un long manchon à presse-étoupe et a la place de se dilater."),
    T("Muffenerweiterung, Gleitmuffe, Schiebemuffe, Stopfbuchse, Dehnungsmuffe", "slip socket, slip joint, sliding sleeve, gland",
      "manguito deslizante, prensaestopas", "manicotto scorrevole, premistoppa", "manchon glissant, presse-étoupe"),
    THROUGH, [line((0, 5), (5.5, 5)), line((3, 7), (8, 7), (8, 3), (3, 3)), line((8, 5), (10, 5)),
              rect(3, 6.2, 3.9, 7, kind="ink"), rect(3, 3, 3.9, 3.8, kind="ink")],
    "Muffenerweiterung (SH-201, Visio: Muffenerweiterung; Deutung): eine lange Muffe 5 x 4 mm, links offen mit der\n"
    "Stopfbuchse (zwei volle Packungen), das Rohrende von links bis 5,5 mm (2,5 mm Platz zur Dehnung).")
add("Building hose", "hose",
    T("Schlauch", "Flexible hose", "Manguera", "Tubo flessibile", "Flexible"),
    d("Schlauchleitung (flexibler Schlauch): die Wellenlinie zwischen zwei Anschlüssen.",
      "Flexible hose: the wavy line between two couplings.",
      "Manguera flexible: la línea ondulada entre dos conexiones.",
      "Tubo flessibile: la linea ondulata tra due attacchi.",
      "Flexible : la ligne ondulée entre deux raccords."),
    T("Schlauch, Flexibler Schlauch, Schlauchleitung, flexibel, Wellschlauch", "hose, flexible hose, flexible line, flex connector",
      "manguera, flexible", "tubo flessibile, flessibile", "flexible, tuyau souple"),
    THROUGH, [line((0, 5), (2, 5)), line((8, 5), (10, 5)), line((2, 3.5), (2, 6.5)), line((8, 3.5), (8, 6.5)),
              path([("M", 2, 5), ("A", 4, 5, 3, 6.25), ("A", 6, 5, 5, 3.75), ("A", 8, 5, 7, 6.25)])],
    "Schlauch (SH-201, Visio: Flexibler Schlauch; DIN 2429-2, Deutung): drei Halbwellen 1,25 mm zwischen zwei\n"
    "Anschlussstrichen 3 mm.")
add("Building restrictor", "restrictor",
    T("Drosselscheibe", "Restriction orifice", "Placa de restricción", "Diaframma di strozzamento", "Diaphragme de restriction"),
    d("Drosselscheibe (Drosselblende) zwischen zwei Flanschen: die Scheibe mit der engen Öffnung, durch die die Leitung läuft.",
      "Restriction orifice between two flanges: the plate with its narrow bore through which the pipe runs.",
      "Placa de restricción entre dos bridas: la placa con su orificio estrecho por el que pasa la tubería.",
      "Diaframma di strozzamento tra due flange: la piastra con il foro stretto attraverso cui passa il tubo.",
      "Diaphragme de restriction entre deux brides : la plaque à l'orifice étroit par lequel passe le tuyau."),
    T("Drosselscheibe, Drosselblende, Drosselkörper, Blende, Lochscheibe", "restriction orifice, orifice plate, restrictor, throttle plate",
      "placa de orificio, restrictor", "diaframma, strozzatore", "diaphragme, orifice de restriction"),
    THROUGH, [PIPE, line((3.5, 2.5), (3.5, 7.5)), line((6.5, 2.5), (6.5, 7.5)), line((5, 2.5), (5, 4.2)), line((5, 5.8), (5, 7.5))],
    "Drosselscheibe (SH-201, Visio: Drosselkörper; Deutung): zwei Flanschstriche 5 mm, dazwischen die Scheibe mit einer\n"
    "Öffnung von 1,6 mm um die Leitung (die Messblende ist JD38s Durchflussmesser).")

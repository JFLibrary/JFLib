# sym_instruments2.py -- (JD38) the masters of "Instrumente (EMSR)" (stencils/pid_instruments, SH-088)
# for make_pid.py, second part: local gauges, sensors, flow elements in the pipe, devices, logic and
# interlocks, and the remaining signal lines of ISA 5.1 (with their pattern masters).  Drawn anew; the
# forms marked "Deutung" are not taken from the norm text.
#
# ISA 5.1-2009 draws binary signals like continuous ones (pneumatic, electric), so Visio's "binär" and
# the older second forms of a line ("Pneumatisch 2", "Elektrisch 2/3", "Hydraulisch 2", "Mechanisch 2")
# have no masters of their own (STATUS.md, SH-088).

from make_pid import T, Sym, Choice, Data, line, body, ink, circle, rect, arc, dashed, path, letters, arrow, cells5, LANGS
from sym_instruments import LETTERS, NUMBER, DESC, FIELDS, signal, pattern, Y

SYMBOLS = []
CAT = "Process;Instrument"


def add(s):
    if s.kind not in ("signal", "pattern"):
        s.categories = CAT
    SYMBOLS.append(s)
    return s


# ---------------------------------------------------------------- local gauges
GAUGE = Choice(
    "Seal", T("Anschluss", "Connection", "Conexión", "Attacco", "Raccordement"),
    T("Direkt oder über einen Membran-Druckmittler", "Direct or through a diaphragm seal", "Directa o con separador de membrana",
      "Diretto o con separatore a membrana", "Directe ou par séparateur à membrane"),
    [T("Direkt", "Direct", "Directa", "Diretto", "Directe"),
     T("Membran-Druckmittler", "Diaphragm seal", "Separador de membrana", "Separatore a membrana", "Séparateur à membrane")],
    0,
)
add(Sym(
    "Pressure gauge", "pressure_gauge", 10, 10,
    T("Manometer", "Pressure gauge", "Manómetro", "Manometro", "Manomètre"),
    T("Örtliches Manometer: Zifferblatt mit Zeiger auf einem Rohrstutzen; der Verbindungspunkt unten klebt an Leitung oder Behälter.",
      "Local pressure gauge: a dial with a pointer on a stub; the connection point below glues to a pipe or vessel.",
      "Manómetro local: esfera con aguja sobre una toma; el punto de conexión inferior se pega a la tubería o al recipiente.",
      "Manometro locale: quadrante con lancetta su un attacco; il punto di connessione in basso si incolla a tubazione o recipiente.",
      "Manomètre local : cadran à aiguille sur un piquage ; le point de connexion du bas se colle à la tuyauterie ou au réservoir."),
    T("Manometer, Druckmesser, Druckanzeige, PI, Druckmittler, örtlich, ISA 5.1",
      "pressure gauge, manometer, pressure indicator, PI, diaphragm seal, local, ISA 5.1",
      "manómetro, indicador de presión, PI, separador de membrana, ISA 5.1",
      "manometro, indicatore di pressione, PI, separatore, ISA 5.1",
      "manomètre, indicateur de pression, PI, séparateur, ISA 5.1"),
    [(5, 0, "D")],
    [circle(5, 6, 4), line((5, 2), (5, 0), show="User.Seal=0"), line((5, 2), (5, 1.5), show="User.Seal=1"),
     rect(3, 0, 7, 1.5, show="User.Seal=1"), arrow((5, 6), (7.6, 8.4), 1.4, 1.1)],
    text="right", choices=[GAUGE], objtype=0,
    comment="Manometer (Deutung, nach dem üblichen Bildzeichen): Zifferblatt Ø 8 mm mit Zeiger auf einem Stutzen,\n"
            "Verbindungspunkt unten; Membran-Druckmittler als Variante.  Visio: Druckmesser (Untertypen).",
))

WELL = Choice(
    "Well", T("Schutzrohr", "Thermowell", "Vaina", "Pozzetto", "Doigt de gant"),
    T("Mit oder ohne Schutzrohr", "With or without a thermowell", "Con o sin vaina", "Con o senza pozzetto", "Avec ou sans doigt de gant"),
    None, 0, T("Mit Schutzrohr", "With thermowell", "Con vaina", "Con pozzetto", "Avec doigt de gant"),
)
add(Sym(
    "Thermometer", "thermometer", 10, 10,
    T("Thermometer", "Thermometer", "Termómetro", "Termometro", "Thermomètre"),
    T("Örtliches Thermometer: Fühler mit Skala; der Verbindungspunkt unten klebt an Leitung oder Behälter; Schutzrohr im Kontextmenü.",
      "Local thermometer: a bulb with a scale; the connection point below glues to a pipe or vessel; thermowell in the context menu.",
      "Termómetro local: bulbo con escala; el punto de conexión inferior se pega a la tubería o al recipiente; vaina en el menú contextual.",
      "Termometro locale: bulbo con scala; il punto di connessione in basso si incolla a tubazione o recipiente; pozzetto nel menu contestuale.",
      "Thermomètre local : bulbe avec échelle ; le point de connexion du bas se colle à la tuyauterie ou au réservoir ; doigt de gant dans le menu contextuel."),
    T("Thermometer, Temperaturanzeige, TI, Schutzrohr, Fühler, örtlich, ISA 5.1",
      "thermometer, temperature indicator, TI, thermowell, bulb, local, ISA 5.1",
      "termómetro, indicador de temperatura, TI, vaina, ISA 5.1",
      "termometro, indicatore di temperatura, TI, pozzetto, ISA 5.1",
      "thermomètre, indicateur de température, TI, doigt de gant, ISA 5.1"),
    [(5, 0, "D")],
    [rect(4, 3, 6, 10), circle(5, 2, 1.4, kind="ink"), line((6, 5), (7, 5)), line((6, 7), (7, 7)), line((6, 9), (7, 9)),
     line((3, 4), (3, 0.5), (7, 0.5), (7, 4), show="User.Well=1")],
    text="right", choices=[WELL], objtype=0,
    comment="Thermometer (Deutung): Röhre mit Fühlerkugel und drei Skalenstrichen, Verbindungspunkt unten; Schutzrohr\n"
            "als Variante.  Visio: Thermometer (Untertypen).",
))

add(Sym(
    "Sensor", "sensor", 10, 10,
    T("Messfühler", "Sensor", "Sensor", "Sensore", "Capteur"),
    T("Messfühler (Primärelement): der Fühler an der Messstelle; der Verbindungspunkt unten klebt an Leitung oder Behälter, oben die Wirkungslinie.",
      "Sensor (primary element): the sensing element at the point of measurement; the point below glues to a pipe or vessel, the signal line on top.",
      "Sensor (elemento primario): el elemento sensor en el punto de medida; el punto inferior se pega a la tubería, la línea de señal arriba.",
      "Sensore (elemento primario): l'elemento sensibile nel punto di misura; il punto in basso si incolla alla tubazione, la linea di segnale in alto.",
      "Capteur (élément primaire) : l'élément sensible au point de mesure ; le point du bas se colle à la tuyauterie, la ligne de signal en haut."),
    T("Messfühler, Sensor, Primärelement, Fühler, Dampfsensor, Messwertaufnehmer, ISA 5.1",
      "sensor, primary element, sensing element, probe, transducer, ISA 5.1",
      "sensor, elemento primario, sonda, ISA 5.1", "sensore, elemento primario, sonda, ISA 5.1",
      "capteur, élément primaire, sonde, ISA 5.1"),
    [(5, 0, "D"), (5, 10, "U")],
    [line((5, 0), (5, 4)), circle(5, 7, 3)],
    text="right", objtype=0,
    comment="Messfühler (Deutung): Kreis Ø 6 mm auf einem Stiel, unten an die Messstelle, oben die Wirkungslinie.\n"
            "Visio: Dampfsensor (Fehlübersetzung von „Sensor“).",
))

add(Sym(
    "Pilot light", "pilot_light", 10, 10,
    T("Signalleuchte", "Pilot light", "Piloto luminoso", "Spia luminosa", "Voyant"),
    T("Signalleuchte nach IEC 60617: ein Kreis mit Kreuz; Wirkungslinien links, rechts und unten.",
      "Pilot light to IEC 60617: a circle with a cross; signal lines left, right and below.",
      "Piloto luminoso según IEC 60617: un círculo con una cruz; líneas de señal a izquierda, derecha y abajo.",
      "Spia luminosa secondo IEC 60617: un cerchio con una croce; linee di segnale a sinistra, a destra e in basso.",
      "Voyant selon la CEI 60617 : un cercle avec une croix ; lignes de signal à gauche, à droite et en bas."),
    T("Signalleuchte, Meldeleuchte, Leuchte, Licht, Lampe, Anzeige, IEC 60617",
      "pilot light, indicator light, lamp, light, signal lamp, IEC 60617",
      "piloto, lámpara de señalización, luz, IEC 60617", "spia, lampada di segnalazione, luce, IEC 60617",
      "voyant, lampe de signalisation, lumière, CEI 60617"),
    [(0, 5, "L"), (10, 5, "R"), (5, 0, "D")],
    [circle(5, 5, 4), line((2.17, 2.17), (7.83, 7.83)), line((2.17, 7.83), (7.83, 2.17)), line((0, 5), (1, 5)), line((9, 5), (10, 5)),
     line((5, 0), (5, 1))],
    text="top", objtype=0,
    comment="Signalleuchte (IEC 60617 08-10-01): Kreis Ø 8 mm mit Kreuz.  Visio: Licht.",
))

# ---------------------------------------------------------------- level gauge
LEVEL = Choice(
    "Kind", T("Bauart", "Kind", "Tipo", "Tipo", "Type"),
    T("Schauglas (Flüssigkeitsstand) oder Schwimmer", "Gauge glass (liquid level) or float", "Nivel de vidrio o flotador",
      "Vetro livello o galleggiante", "Niveau à glace ou flotteur"),
    [T("Schauglas", "Gauge glass", "Nivel de vidrio", "Vetro livello", "Niveau à glace"),
     T("Schwimmer", "Float", "Flotador", "Galleggiante", "Flotteur")],
    0,
)
add(Sym(
    "Level gauge", "level_gauge", 10, 30,
    T("Füllstandsanzeiger", "Level gauge", "Indicador de nivel", "Indicatore di livello", "Indicateur de niveau"),
    T("Füllstandsanzeiger am Behälter: ein Standrohr mit zwei Anschlüssen links (oben und unten); Schauglas oder Schwimmer im Kontextmenü.",
      "Level gauge on a vessel: a stand pipe with two connections on the left (top and bottom); gauge glass or float in the context menu.",
      "Indicador de nivel en un recipiente: un tubo con dos conexiones a la izquierda; vidrio o flotador en el menú contextual.",
      "Indicatore di livello su un recipiente: un tubo con due attacchi a sinistra; vetro o galleggiante nel menu contestuale.",
      "Indicateur de niveau sur un réservoir : un tube avec deux raccords à gauche ; glace ou flotteur dans le menu contextuel."),
    T("Füllstand, Füllstandsanzeiger, Schauglas, Standglas, Schwimmer, LG, LI, ISA 5.1",
      "level, level gauge, gauge glass, sight glass, float, LG, LI, ISA 5.1",
      "nivel, indicador de nivel, vidrio, flotador, LG, ISA 5.1", "livello, indicatore di livello, vetro, galleggiante, LG, ISA 5.1",
      "niveau, indicateur de niveau, glace, flotteur, LG, ISA 5.1"),
    [(0, 25, "L"), (0, 5, "L")],
    [rect(4, 3, 8, 27), line((0, 25), (4, 25)), line((0, 5), (4, 5)),
     dashed((4, 15), (8, 15), 1.0, 0.5, show="User.Kind=0"), circle(6, 15, 1.2, kind="ink", show="User.Kind=1")],
    text=(14, 30), choices=[LEVEL], objtype=0,
    comment="Füllstandsanzeiger (Deutung): Standrohr 4 x 24 mm mit Anschlüssen links bei 5 und 25 mm; Schauglas mit\n"
            "Spiegel (gestrichelt) oder Schwimmer.  Visio: Füllstandsmesser (2).",
))

# ---------------------------------------------------------------- flow elements in the pipe
FLOW = Choice(
    "Kind", T("Bauart", "Kind", "Tipo", "Tipo", "Type"),
    T("Die Bauart des Durchflussmessers", "The kind of flow element", "El tipo de caudalímetro", "Il tipo di misuratore di portata",
      "Le type de débitmètre"),
    [T("Allgemein", "General", "General", "Generico", "Général"),
     T("Messblende", "Orifice plate", "Placa de orificio", "Diaframma", "Diaphragme"),
     T("Venturirohr", "Venturi tube", "Tubo Venturi", "Tubo Venturi", "Tube de Venturi"),
     T("Schwebekörper", "Variable area (rotameter)", "Rotámetro", "Rotametro", "Rotamètre"),
     T("Wirbelzähler", "Vortex meter", "Caudalímetro vórtex", "Misuratore a vortice", "Débitmètre à vortex"),
     T("Flügelradzähler", "Turbine meter", "Caudalímetro de turbina", "Misuratore a turbina", "Compteur à turbine"),
     T("Magnetisch-induktiv", "Magnetic", "Electromagnético", "Elettromagnetico", "Électromagnétique")],
    0,
)
flow_draw = [
    # the pipe through it, except for the orifice and the venturi
    line((0, 5), (2, 5), show="AND(User.Kind<>1,User.Kind<>2)"), line((8, 5), (10, 5), show="AND(User.Kind<>1,User.Kind<>2)"),
    rect(2, 2.5, 8, 7.5, show="OR(User.Kind=0,User.Kind=4,User.Kind=5,User.Kind=6)"),
    line((2, 2.5), (8, 7.5), show="User.Kind=0"),
    line((0, 5), (4.5, 5), show="User.Kind=1"), line((5.5, 5), (10, 5), show="User.Kind=1"),
    line((4.5, 2), (4.5, 8), show="User.Kind=1"), line((5.5, 2), (5.5, 8), show="User.Kind=1"),
    line((0, 7.5), (3.5, 6), (6.5, 6), (10, 7.5), show="User.Kind=2"), line((0, 2.5), (3.5, 4), (6.5, 4), (10, 2.5), show="User.Kind=2"),
    line((0, 5), (3.5, 5), show="User.Kind=2"), line((6.5, 5), (10, 5), show="User.Kind=2"),
    body((2, 3.5), (8, 2), (8, 8), (2, 6.5), show="User.Kind=3"),
    ink((4.2, 4.2), (5.4, 4.2), (5.4, 5.8), (4.2, 5.8), show="User.Kind=3"),
    ink((4, 3.5), (4, 6.5), (5.6, 5), show="User.Kind=4"),
    ink((5, 5), (4, 7), (6, 7), show="User.Kind=5"), ink((5, 5), (4, 3), (6, 3), show="User.Kind=5"),
    letters("M", 5, 4, 2.2, show="User.Kind=6"),
]
add(Sym(
    "Flow element", "flow_element", 10, 10,
    T("Durchflussmesser", "Flow element", "Caudalímetro", "Misuratore di portata", "Débitmètre"),
    T("Durchflussmesser in der Leitung (ISA 5.1): allgemein, Messblende, Venturirohr, Schwebekörper, Wirbel-, Flügelradzähler oder magnetisch-induktiv; setzt sich in die Leitung.",
      "Flow element in the pipe (ISA 5.1): general, orifice plate, venturi, variable area, vortex, turbine or magnetic; sits in the pipe.",
      "Caudalímetro en la tubería (ISA 5.1): general, placa de orificio, Venturi, rotámetro, vórtex, turbina o electromagnético; se inserta en la tubería.",
      "Misuratore di portata nella tubazione (ISA 5.1): generico, diaframma, Venturi, rotametro, vortice, turbina o elettromagnetico; si inserisce nella tubazione.",
      "Débitmètre dans la tuyauterie (ISA 5.1) : général, diaphragme, Venturi, rotamètre, vortex, turbine ou électromagnétique ; s'insère dans la tuyauterie."),
    T("Durchfluss, Durchflussmesser, Messblende, Blende, Venturi, Rotameter, Schwebekörper, Wirbelsensor, Propellermesser, Flügelrad, MID, FE",
      "flow, flow element, flowmeter, orifice plate, venturi, rotameter, variable area, vortex, turbine, magnetic, FE",
      "caudal, caudalímetro, placa de orificio, Venturi, rotámetro, vórtex, turbina, FE",
      "portata, misuratore di portata, diaframma, Venturi, rotametro, vortice, turbina, FE",
      "débit, débitmètre, diaphragme, Venturi, rotamètre, vortex, turbine, FE"),
    [(0, 5, "L"), (10, 5, "R"), (5, 10, "U")], flow_draw, text="top", choices=[FLOW], kind="inline",
    comment="Durchflussmesser (ISA 5.1, Deutungen nach den üblichen Formen): in der Leitung 10 x 10 mm; allgemein (Kasten\n"
            "mit Diagonale), Messblende (zwei Striche quer), Venturirohr (Einschnürung), Schwebekörper (konisches Rohr mit\n"
            "Schwebekörper), Wirbelzähler (Staukörper), Flügelradzähler, magnetisch-induktiv (M).  Verbindungspunkt 3 oben\n"
            "für die Wirkungslinie.  Visio: Durchflussmesser (2), Venturi, Rotameter, Wirbelsensor, Propellermesser.",
))

# ---------------------------------------------------------------- double instrument
RIGHT = ("[Part Right]\n" + "".join(f"text.{l}: {{fld 0}}\\n{{fld 1}}\n" for l in LANGS) +
         "\n[Shape]\n"
         "# die zweite Messstelle: ihr Text aus Prop.Letters2 und Prop.Number des Masters\n"
         "PinX = GUARD(Sheet.1!Width*0.75)\nPinY = GUARD(Sheet.1!Height*0.5)\nWidth = GUARD(Sheet.1!Width*0.5)\n"
         "Height = GUARD(Sheet.1!Height)\nLocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\n"
         "TxtWidth = Width*0.9\nTxtHeight = Height*0.8\nTxtPinX = Width*0.5\nTxtPinY = Height*0.5\nTxtLocPinX = TxtWidth*0.5\n"
         "TxtLocPinY = TxtHeight*0.5\nTxtAngle = IF(BITXOR(Sheet.1!FlipX,Sheet.1!FlipY),1,-1)*Sheet.1!Angle\n"
         "LeftMargin = 0 pt\nRightMargin = 0 pt\nTopMargin = 0 pt\nBottomMargin = 0 pt\nVerticalAlign = 1\n"
         "QuickStyleType = 3\nQuickStyleFontMatrix = 1\nLockTextEdit = 1\n"
         "LineColor = Sheet.1!LineColor\nLineWeight = Sheet.1!LineWeight\nLinePattern = Sheet.1!LinePattern\n"
         "FillForegnd = Sheet.1!FillForegnd\nFillBkgnd = Sheet.1!FillForegnd\nFillPattern = Sheet.1!FillPattern\nShdwPattern = 0\n"
                  "\n[Geometry]\nEllipse  X = Width*0.5; Y = Height*0.5; A = Width; B = Height*0.5; C = Width*0.5; D = Height\n"
         "\n[Field]\n"
         'Row  Value = Sheet.1!Prop.Letters2; Type = 0; Format = "@"\n'
         'Row  Value = Sheet.1!Prop.Number; Type = 0; Format = "@"\n'
         "\n[Character]\nRow  Size = 7 pt; Color = Sheet.1!Char.Color\n\n[Paragraph]\nRow  HorzAlign = 1\n")
LETTERS2 = Data("Letters2", T("Kennbuchstaben 2", "Identification letters 2", "Letras de identificación 2", "Lettere di identificazione 2",
                              "Lettres d'identification 2"),
                T("Kennbuchstaben der zweiten Funktion (rechter Kreis)", "Letters of the second function (right circle)",
                  "Letras de la segunda función (círculo derecho)", "Lettere della seconda funzione (cerchio destro)",
                  "Lettres de la seconde fonction (cercle droit)"),
                '"TSH"')
add(Sym(
    "Double instrument", "double_instrument", 20, 10,
    T("Doppelte Messstelle", "Double instrument", "Instrumento doble", "Strumento doppio", "Instrument double"),
    T("Zwei Funktionen einer Messstelle nach ISA 5.1: zwei sich berührende Kreise, Kennbuchstaben beider Funktionen und die gemeinsame Nummer aus den Shape-Daten.",
      "Two functions of one measuring point to ISA 5.1: two touching circles, the letters of both functions and the common number from the shape data.",
      "Dos funciones de un punto de medida según ISA 5.1: dos círculos tangentes, las letras de ambas funciones y el número común de los datos de forma.",
      "Due funzioni di un punto di misura secondo ISA 5.1: due cerchi tangenti, le lettere di entrambe le funzioni e il numero comune dai dati della forma.",
      "Deux fonctions d'un point de mesure selon l'ISA 5.1 : deux cercles tangents, les lettres des deux fonctions et le numéro commun issus des données de forme."),
    T("doppelt, Messstelle, zwei Funktionen, Instrument, ISA 5.1, EMSR",
      "double, instrument, two functions, measuring point, ISA 5.1",
      "doble, instrumento, dos funciones, ISA 5.1", "doppio, strumento, due funzioni, ISA 5.1",
      "double, instrument, deux fonctions, ISA 5.1"),
    [(5, 0, "D"), (15, 0, "D"), (0, 5, "L"), (20, 5, "R"), (5, 10, "U"), (15, 10, "U")],
    [circle(5, 5, 5)],
    text="inside", data=[LETTERS, LETTERS2, NUMBER, DESC], fields=FIELDS, font=7, objtype=1, raw=RIGHT,
    extra_shape=["# der Text der ersten Funktion im linken Kreis",
                 "TxtPinX = Width*0.25", "TxtWidth = Width*0.45"],
    comment="Doppelte Messstelle (ISA 5.1): zwei Kreise Ø 10 mm, die sich berühren; links Prop.Letters über Prop.Number,\n"
            "rechts (Teil Right) Prop.Letters2 über Prop.Number.  Visio: Doppelt.",
))

# ---------------------------------------------------------------- devices, panels, logic
add(Sym(
    "General device", "general_device", 20, 10,
    T("Gerät allgemein", "General device", "Equipo general", "Apparecchio generico", "Appareil général"),
    T("Gerät allgemein (Analysator, Paket, Steuerung): ein Kasten mit Text, Verbindungspunkte an allen Seiten.",
      "General device (analyser, package, controller): a box with text, connection points on every side.",
      "Equipo general (analizador, paquete, controlador): una caja con texto, puntos de conexión en todos los lados.",
      "Apparecchio generico (analizzatore, pacchetto, regolatore): una scatola con testo, punti di connessione su ogni lato.",
      "Appareil général (analyseur, ensemble, régulateur) : une boîte avec texte, points de connexion sur chaque côté."),
    T("Gerät, Einheit, allgemein, Analysator, Paket, Kasten, Allgemeine Einheit",
      "device, unit, general, analyser, package, box",
      "equipo, unidad, general, analizador, caja", "apparecchio, unità, generico, analizzatore, scatola",
      "appareil, unité, général, analyseur, boîte"),
    [(10, 0, "D"), (20, 5, "R"), (10, 10, "U"), (0, 5, "L")],
    [rect(0, 0, 20, 10)], text="inside", font=8, objtype=1,
    comment="Gerät allgemein: Kasten 20 x 10 mm mit Text.  Visio: Allgemeine Einheit.",
))

add(Sym(
    "Operator panel", "operator_panel", 20, 20,
    T("Bedienfeld", "Operator panel", "Panel de operador", "Pannello operatore", "Pupitre opérateur"),
    T("Bedienfeld: Gehäuse mit Anzeige und Tasten; Wirkungslinien an allen Seiten.",
      "Operator panel: a housing with a display and keys; signal lines on every side.",
      "Panel de operador: una caja con pantalla y teclas; líneas de señal en todos los lados.",
      "Pannello operatore: un involucro con display e tasti; linee di segnale su ogni lato.",
      "Pupitre opérateur : un boîtier avec écran et touches ; lignes de signal sur chaque côté."),
    T("Bedienfeld, Bedienerfeld, Bedientafel, HMI, Anzeige, Tasten",
      "operator panel, HMI, control panel, display, keys",
      "panel de operador, HMI, pantalla, teclas", "pannello operatore, HMI, display, tasti",
      "pupitre opérateur, IHM, écran, touches"),
    [(10, 0, "D"), (20, 10, "R"), (10, 20, "U"), (0, 10, "L")],
    [rect(0, 0, 20, 20), rect(3, 9, 17, 17, kind="line"), circle(5, 5, 1.2, kind="line"), circle(10, 5, 1.2, kind="line"),
     circle(15, 5, 1.2, kind="line")],
    text="right", objtype=1,
    comment="Bedienfeld (eigene Darstellung): Kasten 20 x 20 mm mit Anzeige und drei Tasten.  Visio: Bedienerfeld.",
))

LOGIC = Choice(
    "Logic", T("Verknüpfung", "Function", "Función", "Funzione", "Fonction"),
    T("UND, ODER, NICHT oder exklusives ODER (Zeichen nach IEC 60617-12)", "AND, OR, NOT or exclusive OR (signs to IEC 60617-12)",
      "Y, O, NO u O exclusivo (signos según IEC 60617-12)", "AND, OR, NOT o OR esclusivo (segni secondo IEC 60617-12)",
      "ET, OU, NON ou OU exclusif (signes selon la CEI 60617-12)"),
    [T("UND", "AND", "Y", "AND", "ET"), T("ODER", "OR", "O", "OR", "OU"), T("NICHT", "NOT", "NO", "NOT", "NON"),
     T("Exklusives ODER", "Exclusive OR", "O exclusivo", "OR esclusivo", "OU exclusif")],
    0,
)
add(Sym(
    "Logic function", "logic_function", 10, 20,
    T("Verknüpfung", "Logic function", "Función lógica", "Funzione logica", "Fonction logique"),
    T("Binäre Verknüpfung in einer Steuerung: Kasten mit dem Zeichen nach IEC 60617-12 (&, ≥1, 1, =1); Eingänge links, Ausgang rechts.",
      "Binary logic function in a control: a box with the sign to IEC 60617-12 (&, ≥1, 1, =1); inputs left, output right.",
      "Función lógica binaria: una caja con el signo según IEC 60617-12 (&, ≥1, 1, =1); entradas a la izquierda, salida a la derecha.",
      "Funzione logica binaria: una scatola con il segno secondo IEC 60617-12 (&, ≥1, 1, =1); ingressi a sinistra, uscita a destra.",
      "Fonction logique binaire : une boîte avec le signe selon la CEI 60617-12 (&, ≥1, 1, =1) ; entrées à gauche, sortie à droite."),
    T("UND, ODER, NICHT, Verknüpfung, Logik, Verriegelung, UND-Schaltung, ODER-Schaltung, NICHT-Schaltung",
      "AND, OR, NOT, logic, gate, interlock logic, binary",
      "Y, O, NO, lógica, puerta, binario", "AND, OR, NOT, logica, porta, binario",
      "ET, OU, NON, logique, porte, binaire"),
    [(0, 15, "L"), (0, 5, "L"), (10, 10, "R")],
    [rect(0, 0, 10, 20), circle(9, 10, 1, kind="line", show="User.Logic=2")],
    text="inside", choices=[LOGIC], font=8, objtype=1,
    fields=("{fld 0}", ['Value = INDEX(User.Logic,"&;≥1;1;=1"); Type = 0; Format = "@"']),
    comment="Verknüpfung (IEC 60617-12 statt ISAs Schrift „AND“/„OR“, F2): Kasten 10 x 20 mm mit dem Zeichen als\n"
            "Textfeld; NICHT mit dem Negationskreis am Ausgang.  Visio: UND-Schaltung, ODER-Schaltung, NICHT-Schaltung.",
))

add(Sym(
    "Interlock", "interlock", 10, 10,
    T("Verriegelung", "Interlock", "Enclavamiento", "Interblocco", "Verrouillage"),
    T("Verriegelung nach ISA 5.1: eine Raute mit Text (I und Nummer); Wirkungslinien an den Ecken.",
      "Interlock to ISA 5.1: a diamond with text (I and number); signal lines at the corners.",
      "Enclavamiento según ISA 5.1: un rombo con texto (I y número); líneas de señal en los vértices.",
      "Interblocco secondo ISA 5.1: un rombo con testo (I e numero); linee di segnale ai vertici.",
      "Verrouillage selon l'ISA 5.1 : un losange avec texte (I et numéro) ; lignes de signal aux sommets."),
    T("Verriegelung, Raute, Interlock, Schutzfunktion, Logik, ISA 5.1",
      "interlock, diamond, safety function, logic, ISA 5.1",
      "enclavamiento, rombo, lógica, ISA 5.1", "interblocco, rombo, logica, ISA 5.1",
      "verrouillage, losange, logique, ISA 5.1"),
    [(5, 0, "D"), (10, 5, "R"), (5, 10, "U"), (0, 5, "L")],
    [body((5, 0), (10, 5), (5, 10), (0, 5))], text="inside", font=7, objtype=1, fields=("I", []),
    comment="Verriegelung (ISA 5.1): Raute 10 x 10 mm mit Text.  Visio: Raute.",
))

add(Sym(
    "Final control element", "final_control_element", 10, 10,
    T("Stellglied", "Final control element", "Elemento final de control", "Elemento finale di regolazione", "Organe de réglage"),
    T("Stellglied allgemein: ein Kasten mit dem Pfeil des Verstellens; Wirkungslinie oben, Leitung links und rechts.",
      "Final control element, general: a box with the arrow of adjustment; signal line on top, pipe left and right.",
      "Elemento final de control general: una caja con la flecha de ajuste; línea de señal arriba, tubería a los lados.",
      "Elemento finale di regolazione generico: una scatola con la freccia di regolazione; linea di segnale in alto, tubazione ai lati.",
      "Organe de réglage général : une boîte avec la flèche de réglage ; ligne de signal en haut, tuyauterie à gauche et à droite."),
    T("Stellglied, Stellgerät, Korrekturelement, Regelglied, Verstellung",
      "final control element, actuator, correcting element, adjustment",
      "elemento final de control, actuador, ajuste", "elemento finale di regolazione, attuatore",
      "organe de réglage, actionneur, réglage"),
    [(0, 5, "L"), (10, 5, "R"), (5, 10, "U")],
    [rect(1, 1, 9, 9), arrow((2, 2), (8.5, 8.5), 1.6, 1.2)],
    text="right", objtype=1,
    comment="Stellglied allgemein (Deutung): Kasten 8 x 8 mm mit dem Pfeil „einstellbar“ (IEC 60617).  Visio:\n"
            "Korrekturelement (Fehlübersetzung von „Final control element“).",
))

# ---------------------------------------------------------------- more signal lines
pattern("PID pattern em guided", "pattern_em_guided", 10,
        [line((0, Y), (3.5, Y)), path([("M", 3.5, Y), ("A", 5, Y, 4.25, Y + 0.75), ("A", 6.5, Y, 5.75, Y - 0.75)]), line((6.5, Y), (10, Y))],
        T("Muster elektromagnetisch", "Pattern electromagnetic", "Patrón electromagnético", "Motivo elettromagnetico", "Motif électromagnétique"),
        "Linienmuster elektromagnetisches oder Schallsignal, geführt (ISA 5.1): Linie mit einer Welle je 10 mm (Deutung).", SYMBOLS)
pattern("PID pattern em unguided", "pattern_em_unguided", 8,
        [path([("M", 0, Y), ("A", 2, Y, 1, Y + 1), ("A", 4, Y, 3, Y - 1)])],
        T("Muster Funk", "Pattern radio", "Patrón radio", "Motivo radio", "Motif radio"),
        "Linienmuster elektromagnetisches oder Schallsignal, nicht geführt (ISA 5.1): Wellen mit Lücken (Deutung).", SYMBOLS)
pattern("PID pattern mechanical", "pattern_mechanical", 6,
        [line((0, Y), (6, Y)), circle(3, Y, 0.6, kind="ink")],
        T("Muster mechanisch", "Pattern mechanical", "Patrón mecánico", "Motivo meccanico", "Motif mécanique"),
        "Linienmuster mechanische Verbindung (ISA 5.1): je 6 mm ein voller Punkt (Deutung).", SYMBOLS)
pattern("PID pattern traced", "pattern_traced", 4,
        [line((0, Y), (4, Y)), line((0, Y - 1.2), (2.5, Y - 1.2))],
        T("Muster beheizt", "Pattern traced", "Patrón traceado", "Motivo tracciato", "Motif tracé"),
        "Linienmuster beheizt oder gekühlt: die Linie mit einer gestrichelten Begleitlinie darunter (Deutung).", SYMBOLS)
pattern("PID pattern electric tracing", "pattern_electric_tracing", 8,
        [line((0, Y), (8, Y)), line((0, Y - 1.4), (1, Y - 1.4), (2, Y - 2), (3, Y - 0.8), (4, Y - 1.4), (5, Y - 1.4))],
        T("Muster Begleitheizung", "Pattern electric tracing", "Patrón traceado eléctrico", "Motivo tracciatura elettrica",
          "Motif traçage électrique"),
        "Linienmuster elektrische Begleitheizung: die Linie mit einer Zickzack-Begleitlinie darunter (Deutung).", SYMBOLS)

signal("Electromagnetic signal", "em_signal",
       T("Elektromagnetisches Signal", "Electromagnetic signal", "Señal electromagnética", "Segnale elettromagnetico", "Signal électromagnétique"),
       T("Elektromagnetisches oder Schallsignal, geführt (ISA 5.1): die Wirkungslinie mit Wellen.",
         "Guided electromagnetic or sonic signal (ISA 5.1): the signal line with waves.",
         "Señal electromagnética o sónica guiada (ISA 5.1): la línea de señal con ondas.",
         "Segnale elettromagnetico o sonoro guidato (ISA 5.1): la linea di segnale con onde.",
         "Signal électromagnétique ou sonore guidé (ISA 5.1) : la ligne de signal avec des ondes."),
       T("elektromagnetisch, Schall, Welle, Lichtwellenleiter, Wirkungslinie, ISA 5.1", "electromagnetic, sonic, wave, guided, fibre, ISA 5.1",
         "electromagnético, sónico, onda, ISA 5.1", "elettromagnetico, sonoro, onda, ISA 5.1", "électromagnétique, sonore, onde, ISA 5.1"),
       "PID pattern em guided", "Elektromagnetisches Signal, geführt (ISA 5.1): Verbinder mit „PID pattern em guided“.", SYMBOLS)
signal("Radio signal", "radio_signal",
       T("Funksignal", "Radio signal", "Señal de radio", "Segnale radio", "Signal radio"),
       T("Elektromagnetisches oder Schallsignal, nicht geführt (ISA 5.1): nur Wellen, etwa Funk.",
         "Unguided electromagnetic or sonic signal (ISA 5.1): waves only, e.g. radio.",
         "Señal electromagnética o sónica no guiada (ISA 5.1): solo ondas, p. ej. radio.",
         "Segnale elettromagnetico o sonoro non guidato (ISA 5.1): solo onde, ad es. radio.",
         "Signal électromagnétique ou sonore non guidé (ISA 5.1) : ondes seules, p. ex. radio."),
       T("Funk, drahtlos, elektromagnetisch, Schall, Welle, ISA 5.1", "radio, wireless, electromagnetic, sonic, unguided, ISA 5.1",
         "radio, inalámbrico, electromagnético, ISA 5.1", "radio, wireless, elettromagnetico, ISA 5.1", "radio, sans fil, électromagnétique, ISA 5.1"),
       "PID pattern em unguided", "Funksignal (ISA 5.1, nicht geführt): Verbinder mit „PID pattern em unguided“.", SYMBOLS)
signal("Mechanical link", "mechanical_link",
       T("Mechanische Verbindung", "Mechanical link", "Enlace mecánico", "Collegamento meccanico", "Liaison mécanique"),
       T("Mechanische Verbindung nach ISA 5.1: die Wirkungslinie mit vollen Punkten.",
         "Mechanical link to ISA 5.1: the signal line with solid dots.",
         "Enlace mecánico según ISA 5.1: la línea de señal con puntos llenos.",
         "Collegamento meccanico secondo ISA 5.1: la linea di segnale con punti pieni.",
         "Liaison mécanique selon l'ISA 5.1 : la ligne de signal avec des points pleins."),
       T("mechanisch, Gestänge, Verbindung, Wirkungslinie, ISA 5.1", "mechanical, linkage, link, signal line, ISA 5.1",
         "mecánico, varillaje, ISA 5.1", "meccanico, leveraggio, ISA 5.1", "mécanique, tringlerie, ISA 5.1"),
       "PID pattern mechanical", "Mechanische Verbindung (ISA 5.1): Verbinder mit „PID pattern mechanical“.", SYMBOLS)
signal("Traced line", "traced_line",
       T("Beheizt oder gekühlt", "Heat or cool traced", "Traceado calor o frío", "Tracciato caldo o freddo", "Tracé chaud ou froid"),
       T("Beheizte oder gekühlte Leitung: die Leitung mit einer gestrichelten Begleitlinie.",
         "Heat or cool traced line: the line with a dashed tracing line along it.",
         "Línea con traceado de calor o frío: la línea con una línea discontinua paralela.",
         "Linea con tracciatura calda o fredda: la linea con una linea tratteggiata parallela.",
         "Ligne tracée chaud ou froid : la ligne avec une ligne de traçage pointillée."),
       T("beheizt, gekühlt, Begleitheizung, Heizung, Kühlung, Erhitzt/Gekühlt", "heat traced, cool traced, tracing, heating, cooling",
         "traceado, calefacción, refrigeración", "tracciato, riscaldamento, raffreddamento", "traçage, chauffage, refroidissement"),
       "PID pattern traced", "Beheizt oder gekühlt: Verbinder mit „PID pattern traced“.  Visio: Erhitzt/Gekühlt.", SYMBOLS)
signal("Electric tracing", "electric_tracing",
       T("Elektrische Begleitheizung", "Electric tracing", "Traceado eléctrico", "Tracciatura elettrica", "Traçage électrique"),
       T("Elektrisch begleitbeheizte Leitung: die Leitung mit einer Zickzack-Begleitlinie.",
         "Electrically traced line: the line with a zigzag tracing line along it.",
         "Línea con traceado eléctrico: la línea con una línea en zigzag paralela.",
         "Linea con tracciatura elettrica: la linea con una linea a zigzag parallela.",
         "Ligne à traçage électrique : la ligne avec une ligne en zigzag parallèle."),
       T("Begleitheizung, elektrisch, Heizband, Wärmeregulierung", "electric tracing, heat tracing, heating cable",
         "traceado eléctrico, cable calefactor", "tracciatura elettrica, cavo scaldante", "traçage électrique, câble chauffant"),
       "PID pattern electric tracing", "Elektrische Begleitheizung: Verbinder mit „PID pattern electric tracing“.  Visio:\n"
       "Wärmeregulierung (Begleitheizung).", SYMBOLS)

# sym_instruments.py -- (JD38) the masters of "Instrumente (EMSR)" (stencils/pid_instruments, SH-088) for
# make_pid.py, first part (probe sheet): the measuring point after ISA 5.1 (a bubble whose form says
# what kind of device and whose lines say where it sits), the PCE request after IEC 62424 (an oval),
# and signal lines after ISA 5.1 as dynamic connectors whose marks come from line pattern masters
# (LinePattern = USE(...), as Visio's own signal lines do).
#
# The identification letters (TIC) and the loop number (101) are shape data (Prop.Letters,
# Prop.Number) that the bubble shows in text fields: {fld 0} above {fld 1}.  Grid: the bubble is
# 10 x 10 mm, its connection points in the middle of each side (the impulse line from below, the
# signal lines left, right and above).

from make_pid import T, Sym, Choice, Data, line, body, circle, ellipse, rect, dashed
from sym_pipes import FLOW

SYMBOLS = []
CAT = "Process;Instrument"

LETTERS = Data("Letters", T("Kennbuchstaben", "Identification letters", "Letras de identificación", "Lettere di identificazione", "Lettres d'identification"),
               T("Messgröße und Funktion nach ISA 5.1 bzw. IEC 62424, z. B. TIC", "Measured variable and function to ISA 5.1 or IEC 62424, e.g. TIC",
                 "Variable medida y función según ISA 5.1 o IEC 62424, p. ej. TIC", "Grandezza misurata e funzione secondo ISA 5.1 o IEC 62424, ad es. TIC",
                 "Grandeur mesurée et fonction selon l'ISA 5.1 ou la CEI 62424, p. ex. TIC"),
               '"TIC"')
NUMBER = Data("Number", T("Nummer", "Loop number", "Número", "Numero", "Numéro"),
              T("Nummer der Messstelle (des Regelkreises)", "The number of the measuring point (loop)", "Número del punto de medida (lazo)",
                "Numero del punto di misura (anello)", "Numéro du point de mesure (boucle)"),
              '"101"')
DESC = Data("Description", T("Beschreibung", "Description", "Descripción", "Descrizione", "Description"),
            T("Was die Messstelle misst oder regelt", "What the measuring point measures or controls", "Lo que mide o regula el punto de medida",
              "Cosa misura o regola il punto di misura", "Ce que le point de mesure mesure ou régule"))
FIELDS = ("{fld 0}\\n{fld 1}", ['Value = Prop.Letters; Type = 0; Format = "@"', 'Value = Prop.Number; Type = 0; Format = "@"'])

KIND = Choice(
    "Kind", T("Ausführung", "Kind", "Tipo", "Tipo", "Type"),
    T("Einzelgerät (Kreis), Funktion im Leitsystem (Kreis im Quadrat), im Rechner (Sechseck) oder in der SPS (Raute im Quadrat), nach ISA 5.1",
      "Discrete instrument (circle), shared display and control (circle in a square), computer function (hexagon) or PLC (diamond in a square), to ISA 5.1",
      "Instrumento discreto (círculo), sistema de control distribuido (círculo en un cuadrado), ordenador (hexágono) o PLC (rombo en un cuadrado), según ISA 5.1",
      "Strumento discreto (cerchio), sistema di controllo distribuito (cerchio in un quadrato), computer (esagono) o PLC (rombo in un quadrato), secondo ISA 5.1",
      "Instrument discret (cercle), système numérique de contrôle (cercle dans un carré), calculateur (hexagone) ou automate (losange dans un carré), selon l'ISA 5.1"),
    [T("Einzelgerät", "Discrete instrument", "Instrumento discreto", "Strumento discreto", "Instrument discret"),
     T("Leitsystem", "Shared display, control", "Sistema de control", "Sistema di controllo", "Système de contrôle"),
     T("Rechner", "Computer function", "Ordenador", "Computer", "Calculateur"),
     T("SPS", "PLC", "PLC", "PLC", "Automate (API)")],
    0,
)
PLACE = Choice(
    "Place", T("Ort", "Location", "Ubicación", "Posizione", "Emplacement"),
    T("Wo die Messstelle sitzt: im Feld (ohne Linie), in der Leitwarte (Linie), an einer örtlichen Tafel (Doppellinie) oder verdeckt (gestrichelt), nach ISA 5.1",
      "Where it sits: in the field (no line), in the main control room (line), at a local panel (double line) or not accessible (dashed), to ISA 5.1",
      "Dónde está: en campo (sin línea), en la sala de control (línea), en un panel local (doble línea) o no accesible (discontinua), según ISA 5.1",
      "Dove si trova: in campo (senza linea), in sala controllo (linea), su un pannello locale (doppia linea) o non accessibile (tratteggiata), secondo ISA 5.1",
      "Où il se trouve : sur site (sans ligne), en salle de commande (ligne), sur un tableau local (double ligne) ou non accessible (pointillés), selon l'ISA 5.1"),
    [T("Feld", "Field", "Campo", "Campo", "Site"),
     T("Leitwarte", "Control room", "Sala de control", "Sala controllo", "Salle de commande"),
     T("Örtliche Tafel", "Local panel", "Panel local", "Pannello locale", "Tableau local"),
     T("Verdeckt", "Not accessible", "No accesible", "Non accessibile", "Non accessible")],
    0,
)

hexagon = [(0, 5), (2.5, 0.67), (7.5, 0.67), (10, 5), (7.5, 9.33), (2.5, 9.33)]
draw = [
    circle(5, 5, 5, show="User.Kind=0"),
    rect(0, 0, 10, 10, show="OR(User.Kind=1,User.Kind=3)"),
    circle(5, 5, 5, kind="line", show="User.Kind=1"),
    body(*hexagon, show="User.Kind=2"),
    line((5, 0), (10, 5), (5, 10), (0, 5), (5, 0), show="User.Kind=3"),
    line((0, 5), (10, 5), show="User.Place=1"),
    line((0, 4.5), (10, 4.5), show="User.Place=2"),
    line((0, 5.5), (10, 5.5), show="User.Place=2"),
    dashed((0, 5), (10, 5), 1.2, 0.8, show="User.Place=3"),
]
SYMBOLS.append(Sym(
    "Instrument", "instrument", 10, 10,
    T("Messstelle", "Instrument", "Instrumento", "Strumento", "Instrument"),
    T("Messstelle nach ISA 5.1: Kennbuchstaben und Nummer aus den Shape-Daten; Ausführung (Gerät, Leitsystem, Rechner, SPS) und Ort (Feld, Leitwarte, örtliche Tafel, verdeckt).",
      "Instrument to ISA 5.1: identification letters and loop number from the shape data; kind (device, shared control, computer, PLC) and location (field, control room, local panel, not accessible).",
      "Instrumento según ISA 5.1: letras y número de los datos de forma; tipo (instrumento, sistema de control, ordenador, PLC) y ubicación (campo, sala de control, panel local, no accesible).",
      "Strumento secondo ISA 5.1: lettere e numero dai dati della forma; tipo (strumento, sistema di controllo, computer, PLC) e posizione (campo, sala controllo, pannello locale, non accessibile).",
      "Instrument selon l'ISA 5.1 : lettres et numéro issus des données de forme ; type (appareil, contrôle partagé, calculateur, automate) et emplacement (site, salle de commande, tableau local, non accessible)."),
    T("Messstelle, Instrument, Messgerät, Regler, Anzeige, Leitsystem, SPS, Rechner, Kennbuchstaben, ISA 5.1, EMSR",
      "instrument, measuring point, indicator, controller, transmitter, DCS, PLC, computer, tag, ISA 5.1",
      "instrumento, punto de medida, indicador, controlador, transmisor, DCS, PLC, ordenador, ISA 5.1",
      "strumento, punto di misura, indicatore, regolatore, trasmettitore, DCS, PLC, computer, ISA 5.1",
      "instrument, point de mesure, indicateur, régulateur, transmetteur, SNCC, automate, calculateur, ISA 5.1"),
    [(5, 0, "D"), (10, 5, "R"), (5, 10, "U"), (0, 5, "L")], draw, text="inside", choices=[KIND, PLACE],
    data=[LETTERS, NUMBER, DESC], fields=FIELDS, font=7, objtype=1,
    comment="Messstelle (ISA 5.1): Kreis Ø 10 mm (Einzelgerät), Kreis im Quadrat (Leitsystem), Sechseck (Rechner),\n"
            "Raute im Quadrat (SPS); Linie in der Mitte für die Leitwarte, Doppellinie für die örtliche Tafel,\n"
            "gestrichelt für verdeckt.  Text = Felder aus Prop.Letters über Prop.Number (7 pt).  Visio: Indikator,\n"
            "Anzeigemessgerät 2, Bildschirm, SPS, Computer (je 1 und 2), Gestrich. Mittellinie.",
))

# ---------------------------------------------------------------- IEC 62424 PCE request
PLACE2 = Choice(
    "Place", T("Ort", "Location", "Ubicación", "Posizione", "Emplacement"),
    T("Örtlich (ohne Linie) oder in der Leitwarte (Linie), nach IEC 62424", "Local (no line) or in the control room (line), to IEC 62424",
      "Local (sin línea) o en la sala de control (línea), según IEC 62424", "Locale (senza linea) o in sala controllo (linea), secondo IEC 62424",
      "Local (sans ligne) ou en salle de commande (ligne), selon la CEI 62424"),
    [T("Örtlich", "Local", "Local", "Locale", "Local"), T("Leitwarte", "Control room", "Sala de control", "Sala controllo", "Salle de commande")],
    1,
)
SYMBOLS.append(Sym(
    "PCE request", "pce_request", 20, 10,
    T("EMSR-Stelle (IEC 62424)", "PCE request (IEC 62424)", "Solicitud PCE (IEC 62424)", "Richiesta PCE (IEC 62424)", "Demande PCE (CEI 62424)"),
    T("Anforderung an die Prozessleittechnik nach IEC 62424: ein Oval mit Kennbuchstaben und Nummer aus den Shape-Daten; Linie für die Leitwarte.",
      "Process control engineering request to IEC 62424: an oval with letters and number from the shape data; a line for the control room.",
      "Solicitud de control de procesos según IEC 62424: un óvalo con letras y número de los datos de forma; una línea para la sala de control.",
      "Richiesta di controllo di processo secondo IEC 62424: un ovale con lettere e numero dai dati della forma; una linea per la sala controllo.",
      "Demande de contrôle-commande selon la CEI 62424 : un ovale avec lettres et numéro issus des données de forme ; une ligne pour la salle de commande."),
    T("EMSR, PLT-Stelle, PCE, Anforderung, Prozessleittechnik, Kennbuchstaben, IEC 62424",
      "PCE request, process control, measuring point, tag, IEC 62424",
      "solicitud PCE, control de procesos, punto de medida, IEC 62424",
      "richiesta PCE, controllo di processo, punto di misura, IEC 62424",
      "demande PCE, contrôle-commande, point de mesure, CEI 62424"),
    [(10, 0, "D"), (20, 5, "R"), (10, 10, "U"), (0, 5, "L")],
    [ellipse(10, 5, 10, 5), line((0, 5), (20, 5), show="User.Place=1")],
    text="inside", choices=[PLACE2], data=[LETTERS, NUMBER, DESC], fields=FIELDS, font=7, objtype=1,
    comment="EMSR-Stelle (IEC 62424, PCE request): Oval 20 x 10 mm, Linie in der Mitte für die Leitwarte; Text =\n"
            "Felder aus Prop.Letters über Prop.Number.",
))

# ---------------------------------------------------------------- signal lines (ISA 5.1)
# The pattern masters: one tile each, x along the line, the line on y = 2 (Height 4 mm).
def pattern(nameu, file, w, draw, names, comment, into=None):
    (SYMBOLS if into is None else into).append(Sym(nameu, file, w, 4, names,
                       T("Linienmuster", "Line pattern", "Patrón de línea", "Motivo di linea", "Motif de ligne"),
                       None, [], draw, kind="pattern", comment=comment))


Y = 2.0
pattern("PID pattern pneumatic", "pattern_pneumatic", 10,
        [line((0, Y), (10, Y)), line((4.1, Y - 1.3), (4.9, Y + 1.3)), line((5.1, Y - 1.3), (5.9, Y + 1.3))],
        T("Muster pneumatisch", "Pattern pneumatic", "Patrón neumático", "Motivo pneumatico", "Motif pneumatique"),
        "Linienmuster pneumatisches Signal (ISA 5.1): je 10 mm zwei Schrägstriche.")
pattern("PID pattern electric", "pattern_electric", 5,
        [line((0, Y), (3, Y))],
        T("Muster elektrisch", "Pattern electric", "Patrón eléctrico", "Motivo elettrico", "Motif électrique"),
        "Linienmuster elektrisches Signal (ISA 5.1): Striche 3 mm, Lücken 2 mm (Visio zieht die Striche um die Linienenden\n"
        "länger, die Lücke bleibt dort kürzer).")
pattern("PID pattern data", "pattern_data", 6,
        [line((0, Y), (2.4, Y)), circle(3, Y, 0.6, kind="line"), line((3.6, Y), (6, Y))],
        T("Muster Daten", "Pattern data", "Patrón datos", "Motivo dati", "Motif données"),
        "Linienmuster Datenverbindung (ISA 5.1, Software- oder Datenverbindung): je 6 mm ein kleiner Kreis.")
pattern("PID pattern capillary", "pattern_capillary", 10,
        [line((0, Y), (10, Y)), line((4.2, Y - 1), (5.8, Y + 1)), line((4.2, Y + 1), (5.8, Y - 1))],
        T("Muster Kapillar", "Pattern capillary", "Patrón capilar", "Motivo capillare", "Motif capillaire"),
        "Linienmuster Kapillarrohr (ISA 5.1): je 10 mm ein X.")
pattern("PID pattern hydraulic", "pattern_hydraulic", 10,
        [line((0, Y), (10, Y)), line((4.5, Y + 1.4), (4.5, Y - 1.0), (5.6, Y - 1.0))],
        T("Muster hydraulisch", "Pattern hydraulic", "Patrón hidráulico", "Motivo idraulico", "Motif hydraulique"),
        "Linienmuster hydraulisches Signal (ISA 5.1): je 10 mm ein L.")



def signal(nameu, file, names, desc, keywords, pat, comment, into=None):
    ch = Choice(FLOW.name, FLOW.label, FLOW.prompt, FLOW.options, 0)
    extra = ["BeginArrow = IF(User.Flow=2,4,0)", "EndArrow = IF(User.Flow=1,4,0)", "BeginArrowSize = 2", "EndArrowSize = 2"]
    if pat:
        extra = [f'LinePattern = USE("{pat}")'] + extra
    (SYMBOLS if into is None else into).append(Sym(nameu, file, 0, 0, names, desc, keywords, [], [], kind="signal", choices=[ch], extra_shape=extra,
                       categories="Process;Signal", comment=comment))


signal("Signal line", "signal_line",
       T("Wirkungslinie", "Signal line", "Línea de señal", "Linea di segnale", "Ligne de signal"),
       T("Wirkungslinie allgemein nach ISA 5.1 (Anschluss an den Prozess, Geräteverbindung): ein Verbinder, die Enden kleben an Messstellen und Antrieben.",
         "Signal line to ISA 5.1 (process connection, instrument connection): a connector whose ends glue to instruments and actuators.",
         "Línea de señal según ISA 5.1 (conexión al proceso o entre instrumentos): un conector cuyos extremos se pegan a instrumentos y accionamientos.",
         "Linea di segnale secondo ISA 5.1 (collegamento al processo o tra strumenti): un connettore le cui estremità si incollano a strumenti e attuatori.",
         "Ligne de signal selon l'ISA 5.1 (raccordement au procédé ou entre instruments) : un connecteur dont les extrémités se collent aux instruments et actionneurs."),
       T("Wirkungslinie, Signal, Messleitung, Impulsleitung, Verbindung, ISA 5.1",
         "signal line, signal, impulse line, instrument connection, ISA 5.1",
         "línea de señal, señal, línea de impulso, conexión, ISA 5.1",
         "linea di segnale, segnale, linea d'impulso, collegamento, ISA 5.1",
         "ligne de signal, signal, ligne d'impulsion, liaison, ISA 5.1"),
       None, "Wirkungslinie allgemein (ISA 5.1): dynamischer Verbinder, durchgezogen.")
signal("Pneumatic signal", "pneumatic_signal",
       T("Pneumatisches Signal", "Pneumatic signal", "Señal neumática", "Segnale pneumatico", "Signal pneumatique"),
       T("Pneumatisches Signal nach ISA 5.1: die Wirkungslinie mit zwei Schrägstrichen in Abständen.",
         "Pneumatic signal to ISA 5.1: the signal line with two oblique strokes at intervals.",
         "Señal neumática según ISA 5.1: la línea de señal con dos trazos oblicuos a intervalos.",
         "Segnale pneumatico secondo ISA 5.1: la linea di segnale con due tratti obliqui a intervalli.",
         "Signal pneumatique selon l'ISA 5.1 : la ligne de signal avec deux traits obliques à intervalles."),
       T("pneumatisch, Signal, Druckluft, Wirkungslinie, ISA 5.1", "pneumatic, signal, instrument air, signal line, ISA 5.1",
         "neumático, señal, aire de instrumentos, ISA 5.1", "pneumatico, segnale, aria strumenti, ISA 5.1",
         "pneumatique, signal, air instrument, ISA 5.1"),
       "PID pattern pneumatic", "Pneumatisches Signal (ISA 5.1): Verbinder mit Linienmuster „PID pattern pneumatic“.")
signal("Electric signal", "electric_signal",
       T("Elektrisches Signal", "Electric signal", "Señal eléctrica", "Segnale elettrico", "Signal électrique"),
       T("Elektrisches Signal nach ISA 5.1: die Wirkungslinie gestrichelt.",
         "Electric signal to ISA 5.1: the signal line dashed.",
         "Señal eléctrica según ISA 5.1: la línea de señal discontinua.",
         "Segnale elettrico secondo ISA 5.1: la linea di segnale tratteggiata.",
         "Signal électrique selon l'ISA 5.1 : la ligne de signal en tirets."),
       T("elektrisch, Signal, elektronisch, Wirkungslinie, ISA 5.1", "electric, electronic, signal, signal line, ISA 5.1",
         "eléctrico, electrónico, señal, ISA 5.1", "elettrico, elettronico, segnale, ISA 5.1",
         "électrique, électronique, signal, ISA 5.1"),
       "PID pattern electric", "Elektrisches Signal (ISA 5.1): Verbinder mit Linienmuster „PID pattern electric“.")
signal("Data link", "data_link",
       T("Datenverbindung", "Data link", "Enlace de datos", "Collegamento dati", "Liaison de données"),
       T("Software- oder Datenverbindung nach ISA 5.1: die Wirkungslinie mit kleinen Kreisen.",
         "Software or data link to ISA 5.1: the signal line with small circles.",
         "Enlace de software o datos según ISA 5.1: la línea de señal con pequeños círculos.",
         "Collegamento software o dati secondo ISA 5.1: la linea di segnale con piccoli cerchi.",
         "Liaison logicielle ou de données selon l'ISA 5.1 : la ligne de signal avec de petits cercles."),
       T("Daten, Datenverbindung, Software, Bus, Wirkungslinie, ISA 5.1", "data, data link, software link, bus, signal line, ISA 5.1",
         "datos, enlace de datos, software, bus, ISA 5.1", "dati, collegamento dati, software, bus, ISA 5.1",
         "données, liaison de données, logiciel, bus, ISA 5.1"),
       "PID pattern data", "Datenverbindung (ISA 5.1): Verbinder mit Linienmuster „PID pattern data“.")
signal("Capillary tube", "capillary_tube",
       T("Kapillarrohr", "Capillary tube", "Tubo capilar", "Tubo capillare", "Tube capillaire"),
       T("Kapillarrohr nach ISA 5.1: die Wirkungslinie mit X in Abständen.",
         "Capillary tube to ISA 5.1: the signal line with an X at intervals.",
         "Tubo capilar según ISA 5.1: la línea de señal con una X a intervalos.",
         "Tubo capillare secondo ISA 5.1: la linea di segnale con una X a intervalli.",
         "Tube capillaire selon l'ISA 5.1 : la ligne de signal avec un X à intervalles."),
       T("Kapillarrohr, Kapillare, Fernthermometer, Wirkungslinie, ISA 5.1", "capillary tube, capillary, filled system, signal line, ISA 5.1",
         "tubo capilar, capilar, ISA 5.1", "tubo capillare, capillare, ISA 5.1", "tube capillaire, capillaire, ISA 5.1"),
       "PID pattern capillary", "Kapillarrohr (ISA 5.1): Verbinder mit Linienmuster „PID pattern capillary“.")
signal("Hydraulic signal", "hydraulic_signal",
       T("Hydraulisches Signal", "Hydraulic signal", "Señal hidráulica", "Segnale idraulico", "Signal hydraulique"),
       T("Hydraulisches Signal nach ISA 5.1: die Wirkungslinie mit L in Abständen.",
         "Hydraulic signal to ISA 5.1: the signal line with an L at intervals.",
         "Señal hidráulica según ISA 5.1: la línea de señal con una L a intervalos.",
         "Segnale idraulico secondo ISA 5.1: la linea di segnale con una L a intervalli.",
         "Signal hydraulique selon l'ISA 5.1 : la ligne de signal avec un L à intervalles."),
       T("hydraulisch, Signal, Hydraulik, Wirkungslinie, ISA 5.1", "hydraulic, signal, signal line, ISA 5.1",
         "hidráulico, señal, ISA 5.1", "idraulico, segnale, ISA 5.1", "hydraulique, signal, ISA 5.1"),
       "PID pattern hydraulic", "Hydraulisches Signal (ISA 5.1): Verbinder mit Linienmuster „PID pattern hydraulic“.")

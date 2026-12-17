# sym_annotations.py -- (JD38) the masters of "Prozessanmerkungen" (stencils/pid_annotations, SH-089)
# for make_pid.py, first part (probe sheet): the interface (a pipe goes on in another drawing, ISO
# 10628-2), a line label and the lists the app fills from the drawing (valves, instruments, equipment,
# pipes).

from make_pid import T, Sym, Choice, line, body

SYMBOLS = []

# a list: a frame; its heading is the first text line; the text from the top
# left, 8 pt; the app sets the text and the height (legend.rs, lists)
LIST_DRAW = [line((0, 0), (60, 0), (60, 20), (0, 20), (0, 0))]
LIST_TEXT = ["TxtHeight = Height", "TopMargin = 1.5 mm", "LeftMargin = 2 mm", "RightMargin = 2 mm", "VerticalAlign = 0"]
CAT = "Process;Annotation"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


DIR = Choice(
    "Direction", T("Richtung", "Direction", "Sentido", "Direzione", "Sens"),
    T("Die Spitze zeigt in Fließrichtung: nach rechts oder nach links", "The point shows the flow direction: to the right or to the left",
      "La punta indica el sentido del flujo: a la derecha o a la izquierda", "La punta indica la direzione del flusso: a destra o a sinistra",
      "La pointe indique le sens d'écoulement : vers la droite ou vers la gauche"),
    [T("Nach rechts", "To the right", "A la derecha", "A destra", "Vers la droite"), T("Nach links", "To the left", "A la izquierda", "A sinistra", "Vers la gauche")],
    0,
)
add(Sym(
    "Interface", "interface", 30, 10,
    T("Übergabestelle", "Interface", "Interfaz", "Interfaccia", "Interface"),
    T("Übergabestelle nach ISO 10628: eine Fahne mit dem Hinweis, wohin die Leitung weiterläuft; die Leitung klebt an der Spitze bzw. am Ende.",
      "Interface to ISO 10628: a flag saying where the line goes on; the pipe glues to its point or its end.",
      "Interfaz según ISO 10628: una bandera que indica dónde continúa la línea; la tubería se pega a su punta o a su extremo.",
      "Interfaccia secondo ISO 10628: una bandiera che indica dove prosegue la linea; la tubazione si incolla alla punta o all'estremità.",
      "Interface selon l'ISO 10628 : un drapeau indiquant où la ligne continue ; la tuyauterie se colle à sa pointe ou à son extrémité."),
    T("Übergabestelle, Schnittstelle, Blattverweis, Fortsetzung, Anschluss, ISO 10628",
      "interface, off-page connector, continuation, battery limit, ISO 10628",
      "interfaz, conector de página, continuación, límite de batería, ISO 10628",
      "interfaccia, connettore di pagina, continuazione, limite di batteria, ISO 10628",
      "interface, renvoi, continuation, limite de batterie, ISO 10628"),
    [(0, 5, "L"), (30, 5, "R")],
    [body((0, 0), (25, 0), (30, 5), (25, 10), (0, 10), show="User.Direction=0"),
     body((5, 0), (30, 0), (30, 10), (5, 10), (0, 5), show="User.Direction=1")],
    text="inside", choices=[DIR], font=8,
    comment="Übergabestelle (ISO 10628-2): Fahne 30 x 10 mm, Spitze in Fließrichtung, Text darin.\n"
            "Visio: Schnittstelle 1/2.",
))

for kind, nameu, file, names, what in [
    ("Valve", "Valve list", "valve_list",
     T("Armaturenliste", "Valve list", "Lista de válvulas", "Elenco valvole", "Liste des robinets"),
     T("Armaturen", "valves", "válvulas", "valvole", "robinets")),
    ("Instrument", "Instrument list", "instrument_list",
     T("Messstellenliste", "Instrument list", "Lista de instrumentos", "Elenco strumenti", "Liste des instruments"),
     T("Messstellen", "instruments", "instrumentos", "strumenti", "instruments")),
]:
    add(Sym(
        nameu, file, 60, 20, names,
        T(f"Liste aller {what['de']} der Seite mit Kennzeichen und Bezeichnung; JFDiagrammer füllt sie beim Ablegen und Ändern.",
          f"A list of all {what['en']} on the page with tag and name; JFDiagrammer fills it when shapes are dropped or changed.",
          f"Lista de todos los {what['es']} de la página con etiqueta y nombre; JFDiagrammer la rellena.",
          f"Elenco di tutti gli {what['it']} della pagina con sigla e nome; JFDiagrammer lo compila.",
          f"Liste de tous les {what['fr']} de la page avec repère et nom ; JFDiagrammer la remplit."),
        T(f"{names['de']}, Liste, Stückliste, Bericht, {what['de']}", f"{names['en']}, list, bill of materials, report, {what['en']}",
          f"{names['es']}, lista, informe, {what['es']}", f"{names['it']}, elenco, distinta, {what['it']}",
          f"{names['fr']}, liste, nomenclature, {what['fr']}"),
        [], LIST_DRAW, text="inside", objtype=0, extra_shape=LIST_TEXT,
        extra_user=[f'JFD_List:  Value = "{kind}"'], font=8, halign=0, fields=(names, []),
        comment=f"{names['de']}: ein Textfeld, das die App aus den Shapes der Seite füllt (User.JFD_List = \"{kind}\";\n"
                "Zeile je Shape: Kennzeichen, Name des Masters).  Visio zeigt den zuletzt geschriebenen Text.",
    ))

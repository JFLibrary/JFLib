# sym_annotations2.py -- (JD38) the masters of "Prozessanmerkungen" (stencils/pid_annotations, SH-089)
# for make_pid.py, second part: the slope mark, the line label and the note (callouts whose pointer
# the user drags onto the pipe or the item, as the callouts of JD10: User.msvStructureType "Callout",
# Controls.Association), text of a chosen size and the equipment and pipe lists.

from make_pid import T, Sym, Choice, line, body, path, cells5, mm, inch, n

SYMBOLS = []

# a list: a frame and the line under its heading (the first text line); the text from the top
# left, 8 pt; the app sets the text and the height (legend.rs, lists)
LIST_DRAW = [line((0, 0), (60, 0), (60, 20), (0, 20), (0, 0)), line((0, "Height-5.6 mm"), (60, "Height-5.6 mm"))]
LIST_TEXT = ["TxtHeight = Height", "TopMargin = 1.5 mm", "LeftMargin = 2 mm", "RightMargin = 2 mm", "VerticalAlign = 0"]
CAT = "Process;Annotation"


def add(s):
    if s.categories == "Process":
        s.categories = CAT
    SYMBOLS.append(s)
    return s


SIZE = Choice(
    "Size", T("Schriftgröße", "Text size", "Tamaño del texto", "Dimensione del testo", "Taille du texte"),
    T("6, 8 oder 10 pt", "6, 8 or 10 pt", "6, 8 o 10 pt", "6, 8 o 10 pt", "6, 8 ou 10 pt"),
    [T("6 pt", "6 pt", "6 pt", "6 pt", "6 pt"), T("8 pt", "8 pt", "8 pt", "8 pt", "8 pt"), T("10 pt", "10 pt", "10 pt", "10 pt", "10 pt")],
    1,
)
SIZE_PT = "IF(User.Size=0,6 pt,IF(User.Size=1,8 pt,10 pt))"

# ---------------------------------------------------------------- slope
add(Sym(
    "Slope", "slope", 20, 10,
    T("Gefälle", "Slope", "Pendiente", "Pendenza", "Pente"),
    T("Gefällekennzeichen einer Leitung nach ISO 10628: ein Dreieck, das zur tiefen Seite fällt, mit dem Gefälle als Text.",
      "Slope mark of a pipe to ISO 10628: a triangle falling towards the low end, with the slope as text.",
      "Marca de pendiente de una tubería según ISO 10628: un triángulo que cae hacia el extremo bajo, con la pendiente como texto.",
      "Segno di pendenza di una tubazione secondo ISO 10628: un triangolo che scende verso l'estremo basso, con la pendenza come testo.",
      "Marque de pente d'une tuyauterie selon l'ISO 10628 : un triangle qui descend vers le point bas, avec la pente en texte."),
    T("Gefälle, Neigung, Steigung, Entwässerung, Leitung, ISO 10628", "slope, fall, gradient, drainage, pipe, ISO 10628",
      "pendiente, inclinación, drenaje, ISO 10628", "pendenza, inclinazione, drenaggio, ISO 10628", "pente, inclinaison, drainage, ISO 10628"),
    [], [body((0, 6), (20, 2), (20, 6))], text="top", objtype=0, fields=("1:100", []),
    comment="Gefälle (ISO 10628-2, Deutung): flaches Dreieck 20 x 4 mm, die tiefe Seite rechts (spiegeln für links),\n"
            "Text darüber (voreingestellt 1:100).  Visio: Neigung.",
))

# ---------------------------------------------------------------- callouts: line label and note
CALLOUT_USER = [
    'msvStructureType:  Value = "Callout"',
    "msvSDCalloutNoHighlight:  Value = FALSE",
    "# die Spitze des Zeigers und der nächste Punkt des Kastens",
    "Ax:  Value = Controls.Association",
    "Ay:  Value = Controls.Association.Y",
    "Out:  Value = OR(User.Ax<0,User.Ax>Width,User.Ay<0,User.Ay>Height)",
    "Px:  Value = MIN(MAX(User.Ax,0),Width)",
    "Py:  Value = MIN(MAX(User.Ay,0),Height)",
    "Dot:  Value = 0.8 mm",
    "      Value.us = 0.032 in",
]


def pointer_controls(x, y):
    return (f"Association:  X = {mm(x)}; Y = {mm(y)}\n"
            f"        X.us = {inch(x)}; Y.us = {inch(y)}\n"
            "        XDyn = User.Px; YDyn = User.Py\n"
            "        XCon = 2; YCon = 2; CanGlue = FALSE\n" +
            cells5("Tip", T("Zeiger auf das Ziel ziehen", "Drag the pointer onto the target", "Arrastre el puntero al objetivo",
                            "Trascinate il puntatore sul bersaglio", "Faites glisser le pointeur sur la cible")))


def pointer(show=None):
    """the leader from the box to the tip and the dot at the tip (as callouts/callout_box.master)"""
    from make_pid import Item, Path
    cond = "User.Out" if show is None else f"AND(User.Out,{show})"
    return [Item("line", Path([("M", "User.Px", "User.Py"), ("L", "User.Ax", "User.Ay")]), cond),
            Item("body", ("circle", "User.Ax", "User.Ay", "User.Dot"), cond)]


LFORM = Choice(
    "Form", T("Form", "Form", "Forma", "Forma", "Forme"),
    T("Fahne, Kasten oder unterstrichener Text", "Flag, box or underlined text", "Bandera, caja o texto subrayado",
      "Bandiera, riquadro o testo sottolineato", "Drapeau, cadre ou texte souligné"),
    [T("Fahne", "Flag", "Bandera", "Bandiera", "Drapeau"), T("Kasten", "Box", "Caja", "Riquadro", "Cadre"),
     T("Unterstrichen", "Underlined", "Subrayado", "Sottolineato", "Souligné")],
    0,
)
add(Sym(
    "Line label", "line_label", 40, 10,
    T("Leitungsfahne", "Line label", "Etiqueta de línea", "Etichetta di linea", "Étiquette de ligne"),
    T("Beschriftung einer Leitung (Nennweite, Druckstufe, Werkstoff, Leitungsnummer) mit Zeiger: ziehen Sie den gelben Punkt auf die Leitung; Form im Kontextmenü.",
      "Label of a pipe (size, pressure rating, material, line number) with a pointer: drag the yellow point onto the pipe; form in the context menu.",
      "Etiqueta de una tubería (diámetro, presión, material, número de línea) con puntero: arrastre el punto amarillo a la tubería; forma en el menú contextual.",
      "Etichetta di una tubazione (diametro, pressione, materiale, numero di linea) con puntatore: trascinate il punto giallo sulla tubazione; forma nel menu contestuale.",
      "Étiquette d'une tuyauterie (diamètre, pression, matériau, numéro de ligne) avec pointeur : faites glisser le point jaune sur la tuyauterie ; forme dans le menu contextuel."),
    T("Leitungsfahne, Beschriftung, Leitungsnummer, Nennweite, Fahne, Beschriftungsplakette",
      "line label, line number, pipe label, flag, tag, size",
      "etiqueta de línea, número de línea, bandera, ISO 10628", "etichetta di linea, numero di linea, bandiera",
      "étiquette de ligne, numéro de ligne, drapeau"),
    [],
    [body((0, 0), (34, 0), (40, 5), (34, 10), (0, 10), show="User.Form=0"),
     body((0, 0), (40, 0), (40, 10), (0, 10), show="User.Form=1"),
     line((0, 0), (40, 0), show="User.Form=2")] + pointer(),
    text="inside", choices=[LFORM], objtype=0, font=8, fields=("DN 50 - PN 16", []),
    extra_user=CALLOUT_USER, controls=pointer_controls(-10, -8), categories="Callout",
    comment="Leitungsfahne (eigene Darstellung): Fahne, Kasten oder unterstrichener Text 40 x 10 mm mit Zeiger wie\n"
            "die Beschriftungen von JD10 (Controls.Association, msvStructureType Callout).  Visio: Beschriftungsplakette\n"
            "1/2/3.",
))

NFORM = Choice(
    "Form", T("Form", "Form", "Forma", "Forma", "Forme"),
    T("Rechteck, Ellipse, Sechseck, Achteck, Raute oder nur Text", "Rectangle, ellipse, hexagon, octagon, diamond or text only",
      "Rectángulo, elipse, hexágono, octógono, rombo o solo texto", "Rettangolo, ellisse, esagono, ottagono, rombo o solo testo",
      "Rectangle, ellipse, hexagone, octogone, losange ou texte seul"),
    [T("Rechteck", "Rectangle", "Rectángulo", "Rettangolo", "Rectangle"), T("Ellipse", "Ellipse", "Elipse", "Ellisse", "Ellipse"),
     T("Sechseck", "Hexagon", "Hexágono", "Esagono", "Hexagone"), T("Achteck", "Octagon", "Octógono", "Ottagono", "Octogone"),
     T("Raute", "Diamond", "Rombo", "Rombo", "Losange"), T("Nur Text", "Text only", "Solo texto", "Solo testo", "Texte seul")],
    0,
)
from make_pid import ellipse
add(Sym(
    "Note", "note", 40, 20,
    T("Hinweis", "Note", "Nota", "Nota", "Note"),
    T("Hinweisfeld mit Zeiger: ziehen Sie den gelben Punkt auf das Ziel; Form und Schriftgröße im Kontextmenü.",
      "Note with a pointer: drag the yellow point onto the target; form and text size in the context menu.",
      "Nota con puntero: arrastre el punto amarillo al objetivo; forma y tamaño del texto en el menú contextual.",
      "Nota con puntatore: trascinate il punto giallo sul bersaglio; forma e dimensione del testo nel menu contestuale.",
      "Note avec pointeur : faites glisser le point jaune sur la cible ; forme et taille du texte dans le menu contextuel."),
    T("Hinweis, Beschriftung, Anmerkung, Notiz, Zeiger, Text mit Linie, Bezugslinie",
      "note, callout, annotation, comment, pointer, text with leader",
      "nota, anotación, comentario, puntero", "nota, annotazione, commento, puntatore", "note, annotation, commentaire, pointeur"),
    [],
    [body((0, 0), (40, 0), (40, 20), (0, 20), show="User.Form=0"),
     ellipse(20, 10, 20, 10, show="User.Form=1"),
     body((5, 0), (35, 0), (40, 10), (35, 20), (5, 20), (0, 10), show="User.Form=2"),
     body((6, 0), (34, 0), (40, 6), (40, 14), (34, 20), (6, 20), (0, 14), (0, 6), show="User.Form=3"),
     body((20, 0), (40, 10), (20, 20), (0, 10), show="User.Form=4")] + pointer(),
    text="inside", choices=[NFORM, SIZE], objtype=0, font=SIZE_PT, fields=(T("Hinweis", "Note", "Nota", "Nota", "Note"), []),
    extra_user=CALLOUT_USER, controls=pointer_controls(-10, -8), categories="Callout",
    comment="Hinweis (eigene Darstellung): Feld 40 x 20 mm in sechs Formen mit Zeiger (JD10-Beschriftung); Schriftgröße\n"
            "6/8/10 pt.  Visio: Beschriftung 1-6, Text 6/8/10 Pt. mit Linie (Form „Nur Text“).",
))

add(Sym(
    "Text", "text", 40, 10,
    T("Text", "Text", "Texto", "Testo", "Texte"),
    T("Textfeld fester Schriftgröße (6, 8 oder 10 pt im Kontextmenü) für Fließbilder.",
      "Text field of a fixed size (6, 8 or 10 pt in the context menu) for flow diagrams.",
      "Campo de texto de tamaño fijo (6, 8 o 10 pt en el menú contextual) para diagramas.",
      "Campo di testo di dimensione fissa (6, 8 o 10 pt nel menu contestuale) per schemi.",
      "Zone de texte de taille fixe (6, 8 ou 10 pt dans le menu contextuel) pour schémas."),
    T("Text, Textfeld, Beschriftung, 6 pt, 8 pt, 10 pt", "text, text field, label, 6 pt, 8 pt, 10 pt",
      "texto, campo de texto, etiqueta", "testo, campo di testo, etichetta", "texte, zone de texte, étiquette"),
    [], [], text="inside", choices=[SIZE], objtype=0, font=SIZE_PT, fields=(T("Text", "Text", "Texto", "Testo", "Texte"), []),
    comment="Text: ein Textfeld 40 x 10 mm ohne Rahmen, Schriftgröße 6/8/10 pt.  Visio: Text 6 Pt., 8 Pt. Text, 10 Pt. Text.",
))

# ---------------------------------------------------------------- the other lists
for kind, nameu, file, names, what in [
    ("Equipment", "Equipment list", "equipment_list",
     T("Apparateliste", "Equipment list", "Lista de equipos", "Elenco apparecchiature", "Liste des équipements"),
     T("Apparate und Maschinen", "equipment", "equipos", "apparecchiature", "équipements")),
    ("Pipe", "Line list", "line_list",
     T("Rohrleitungsliste", "Line list", "Lista de líneas", "Elenco linee", "Liste des lignes"),
     T("Rohrleitungen", "lines", "líneas", "linee", "lignes")),
]:
    add(Sym(
        nameu, file, 60, 20, names,
        T(f"Liste aller {what['de']} der Seite mit Kennzeichen und Bezeichnung; JFDiagrammer füllt sie beim Ablegen und Ändern.",
          f"A list of all {what['en']} on the page with tag and name; JFDiagrammer fills it when shapes are dropped or changed.",
          f"Lista de todos los {what['es']} de la página con etiqueta y nombre; JFDiagrammer la rellena.",
          f"Elenco di tutte le {what['it']} della pagina con sigla e nome; JFDiagrammer lo compila.",
          f"Liste de tous les {what['fr']} de la page avec repère et nom ; JFDiagrammer la remplit."),
        T(f"{names['de']}, Liste, Stückliste, Bericht, {what['de']}", f"{names['en']}, list, bill of materials, report, {what['en']}",
          f"{names['es']}, lista, informe, {what['es']}", f"{names['it']}, elenco, distinta, {what['it']}",
          f"{names['fr']}, liste, nomenclature, {what['fr']}"),
        [], LIST_DRAW, text="inside", objtype=0, extra_shape=LIST_TEXT,
        extra_user=[f'JFD_List:  Value = "{kind}"'], font=8, halign=0, fields=(names, []),
        comment=f"{names['de']}: ein Textfeld, das die App aus den Shapes der Seite füllt (User.JFD_List = \"{kind}\";\n"
                "Zeile je Shape: Kennzeichen, Name des Masters).  Visio zeigt den zuletzt geschriebenen Text.",
    ))

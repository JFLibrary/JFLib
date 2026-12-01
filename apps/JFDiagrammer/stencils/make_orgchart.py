#!/usr/bin/env python3
# make_orgchart.py -- (JD28) writes the masters of the organization chart stencil
# (stencils/orgchart, SH-049 with the helper shapes of SH-045) from the tables below.
# Deterministic; run it after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_orgchart.py
#
# Do not edit the .master files of orgchart/ by hand (their first line says so); stencil.txt is
# written here as well.  Why a generator: the position cards (executive, manager, position,
# assistant, consultant, vacancy, staff) share their whole ShapeSheet (shape data, text fields,
# card styles, photo slot) and differ in their kind, colour and texts.
#
# What the masters are (stencils/README.md, "Organigramm"):
#
# - A card is a group: the group itself draws the card (style Normal, the design's fill and line
#   in variant colour 7, a neutral one in every design; DisplayMode 1 so its parts lie on top of it) and carries the text, the shape data and the
#   cells the app reads; the part Accent draws the coloured edge of the card in the kind's
#   variant colour (QuickStyleFillColor 100-106), the part Photo the frame and placeholder of a
#   photo (shown with User.JFD_ShowPhoto).
# - The text shows the person: two text fields, Prop.Name (character row 0, bold) over Prop.Title
#   (row 1).  Typing on the card in JFDiagrammer writes the lines back into the shape data
#   (diagram_core::orgchart); the organization chart assistant fills the data.
# - User.JFD_OrgKind is the kind of position (Executive, Manager, Position, Assistant,
#   Consultant, Vacancy, Staff), User.JFD_OrgStyle the card style (1 edge on the left, 2 band
#   at the top); Organigramm > Shapes switches it for all cards of the page.
# - Placeable (ObjType 1): reporting lines route around the cards.

import os

HERE = os.path.dirname(os.path.abspath(__file__))
LANGS = ("de", "en", "es", "it", "fr")
GEN = "# Erzeugt von stencils/make_orgchart.py (JD28) -- nicht von Hand ändern.\n"
FOLDER = "orgchart"


def T(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


def tr(table, key):
    """the five texts of a translation entry as `key.<lang>: text` lines"""
    return "".join(f"{key}.{l}: {table[l]}\n" for l in LANGS)


def cells5(name, table, indent="        "):
    """`Name.de = "..."` ... as continuation lines of a row"""
    out = []
    for l in LANGS:
        v = table[l].replace('"', '""')
        out.append(f'{indent}{name}.{l} = "{v}"\n')
    return "".join(out)


# ------------------------------------------------------------------------------- the shape data
# Row names as in an organization chart's data: the assistant maps the columns of a table onto
# them; Label and Prompt in five languages.

FIELDS = [
    ("Name", T("Name", "Name", "Nombre", "Nome", "Nom"),
     T("Name der Person", "The person's name", "Nombre de la persona", "Nome della persona", "Nom de la personne")),
    ("Title", T("Titel", "Title", "Cargo", "Qualifica", "Fonction"),
     T("Stellen- oder Funktionsbezeichnung", "Job title or function", "Cargo o función", "Qualifica o funzione",
       "Intitulé du poste ou fonction")),
    ("Department", T("Abteilung", "Department", "Departamento", "Reparto", "Service"),
     T("Abteilung oder Bereich", "Department or division", "Departamento o área", "Reparto o area",
       "Service ou direction")),
    ("Telephone", T("Telefon", "Telephone", "Teléfono", "Telefono", "Téléphone"),
     T("Telefonnummer", "Telephone number", "Número de teléfono", "Numero di telefono", "Numéro de téléphone")),
    ("Email", T("E-Mail", "E-mail", "Correo electrónico", "E-mail", "E-mail"),
     T("E-Mail-Adresse", "E-mail address", "Dirección de correo electrónico", "Indirizzo e-mail", "Adresse e-mail")),
]

NAME = T("Name", "Name", "Nombre", "Nome", "Nom")

# ------------------------------------------------------------------------------- the kinds
# file, NameU, kind, variant colour, names, prompts, keywords, the default Name and Title

PROMPT_DROP = T(
    " Legen Sie eine Position darauf ab, um sie unterzuordnen.",
    " Drop a position on it to make it report here.",
    " Suelte un puesto encima para subordinarlo.",
    " Rilascia una posizione su di essa per subordinarla.",
    " Déposez un poste dessus pour le subordonner.",
)

KINDS = [
    dict(file="executive", nameu="Executive", kind="Executive", color=100,
         name=T("Führung", "Executive", "Dirección", "Direzione", "Direction"),
         prompt=T("Oberste Führungsposition einer Organisation.", "The top position of an organization.",
                  "El puesto más alto de una organización.", "La posizione più alta di un'organizzazione.",
                  "Le poste le plus élevé d'une organisation."),
         keywords=T("Führung, Geschäftsführung, Vorstand, Leitung, Organigramm, Person",
                    "executive, chief, director, board, organization chart, person",
                    "dirección, director, gerente, junta, organigrama, persona",
                    "direzione, direttore, amministratore, consiglio, organigramma, persona",
                    "direction, directeur, dirigeant, conseil, organigramme, personne"),
         title=T("Geschäftsführung", "Chief executive", "Dirección general", "Direzione generale", "Direction générale")),
    dict(file="manager", nameu="Manager", kind="Manager", color=101,
         name=T("Leitung", "Manager", "Responsable", "Responsabile", "Responsable"),
         prompt=T("Position mit Untergebenen, etwa eine Abteilungs- oder Teamleitung.",
                  "A position with people reporting to it, such as a head of department or team lead.",
                  "Un puesto con subordinados, como la jefatura de un departamento o equipo.",
                  "Una posizione con sottoposti, ad esempio un responsabile di reparto o di team.",
                  "Un poste avec des subordonnés, par exemple une direction de service ou d'équipe."),
         keywords=T("Leitung, Vorgesetzte, Abteilungsleitung, Teamleitung, Organigramm, Person",
                    "manager, supervisor, head, team lead, organization chart, person",
                    "responsable, jefe, supervisor, jefatura, organigrama, persona",
                    "responsabile, capo, supervisore, team leader, organigramma, persona",
                    "responsable, chef, supérieur, chef d'équipe, organigramme, personne"),
         title=T("Leitung", "Manager", "Responsable", "Responsabile", "Responsable")),
    dict(file="position", nameu="Position", kind="Position", color=105,
         name=T("Position", "Position", "Puesto", "Posizione", "Poste"),
         prompt=T("Eine Stelle ohne Untergebene.", "A position without people reporting to it.",
                  "Un puesto sin subordinados.", "Una posizione senza sottoposti.", "Un poste sans subordonnés."),
         keywords=T("Position, Stelle, Mitarbeiter, Mitarbeiterin, Organigramm, Person",
                    "position, job, employee, staff member, organization chart, person",
                    "puesto, empleo, empleado, empleada, organigrama, persona",
                    "posizione, posto, dipendente, collaboratore, organigramma, persona",
                    "poste, emploi, salarié, collaborateur, organigramme, personne"),
         title=T("Position", "Position", "Puesto", "Posizione", "Poste")),
    dict(file="assistant", nameu="Assistant", kind="Assistant", color=102,
         name=T("Assistenz", "Assistant", "Asistente", "Assistente", "Assistant"),
         prompt=T("Assistenz einer Position; sie steht seitlich unter ihr.",
                  "The assistant of a position; it stands to the side below it.",
                  "El asistente de un puesto; se coloca a un lado, debajo de él.",
                  "L'assistente di una posizione; sta di lato sotto di essa.",
                  "L'assistant d'un poste ; il se place sur le côté, en dessous."),
         keywords=T("Assistenz, Sekretariat, Büro, Stab, Organigramm, Person",
                    "assistant, secretary, office, support, organization chart, person",
                    "asistente, secretaría, oficina, apoyo, organigrama, persona",
                    "assistente, segreteria, ufficio, supporto, organigramma, persona",
                    "assistant, secrétariat, bureau, appui, organigramme, personne"),
         title=T("Assistenz", "Assistant", "Asistente", "Assistente", "Assistant")),
    dict(file="consultant", nameu="Consultant", kind="Consultant", color=104,
         name=T("Beratung", "Consultant", "Consultor", "Consulente", "Consultant"),
         prompt=T("Beratende Stelle oder Stabsstelle.", "An advisory or staff position.",
                  "Un puesto de asesoría o de staff.", "Una posizione di consulenza o di staff.",
                  "Un poste de conseil ou d'état-major."),
         keywords=T("Beratung, Berater, Stabsstelle, extern, Organigramm, Person",
                    "consultant, advisor, staff position, external, organization chart, person",
                    "consultor, asesor, staff, externo, organigrama, persona",
                    "consulente, consigliere, staff, esterno, organigramma, persona",
                    "consultant, conseiller, état-major, externe, organigramme, personne"),
         title=T("Beratung", "Consultant", "Consultor", "Consulente", "Consultant")),
    dict(file="vacancy", nameu="Vacancy", kind="Vacancy", color=103, dashed=True,
         name=T("Freie Stelle", "Vacancy", "Vacante", "Posto vacante", "Poste vacant"),
         prompt=T("Eine unbesetzte Stelle; der Rahmen ist gestrichelt.",
                  "A position nobody fills yet; its outline is dashed.",
                  "Un puesto sin cubrir; su contorno es discontinuo.",
                  "Una posizione non coperta; il contorno è tratteggiato.",
                  "Un poste non pourvu ; son contour est en pointillés."),
         keywords=T("freie Stelle, unbesetzt, offen, Ausschreibung, Organigramm",
                    "vacancy, vacant, open position, to be filled, organization chart",
                    "vacante, sin cubrir, puesto abierto, organigrama",
                    "posto vacante, scoperto, posizione aperta, organigramma",
                    "poste vacant, non pourvu, poste ouvert, organigramme"),
         person=T("(unbesetzt)", "(unfilled)", "(sin cubrir)", "(non coperto)", "(non pourvu)"),
         title=T("Freie Stelle", "Vacancy", "Vacante", "Posto vacante", "Poste vacant")),
    dict(file="staff", nameu="Staff", kind="Staff", color=105, staff=True,
         name=T("Mitarbeitende", "Staff", "Personal", "Personale", "Personnel"),
         prompt=T("Mehrere Personen in einer Karte: eine Zeile je Person unter der Überschrift.",
                  "Several people in one card: a line per person under the heading.",
                  "Varias personas en una tarjeta: una línea por persona bajo el título.",
                  "Più persone in una scheda: una riga per persona sotto il titolo.",
                  "Plusieurs personnes dans une carte : une ligne par personne sous le titre."),
         keywords=T("Mitarbeitende, Team, Gruppe, Liste, Personen, Organigramm",
                    "staff, team, group, list, people, organization chart",
                    "personal, equipo, grupo, lista, personas, organigrama",
                    "personale, team, gruppo, elenco, persone, organigramma",
                    "personnel, équipe, groupe, liste, personnes, organigramme"),
         title=T("Team", "Team", "Equipo", "Team", "Équipe")),
]


def card(k):
    staff = k.get("staff", False)
    prompt = {l: k["prompt"][l] + ("" if k["kind"] == "Vacancy" else PROMPT_DROP[l]) for l in LANGS}
    out = [GEN]
    out.append(f"# {k['name']['de']} (SH-049, JD28): eine Karte im Organigramm, Art {k['kind']}, Randfarbe "
               f"Variantenfarbe {k['color'] - 99}.\n")
    if staff:
        out.append("# Mehrere Personen: die Überschrift (Prop.Title) fett, darunter eine Zeile je Person (Text).\n")
    out.append(f"master: {k['nameu']}\n")
    out.append(tr(k["name"], "name"))
    out.append(tr(prompt, "prompt"))
    out.append(tr(k["keywords"], "keywords"))
    # (the master files write a line break as \n)
    if staff:
        text = {l: "{fld 1}\\n{cp 1}" + "\\n".join([NAME[l]] * 3) for l in LANGS}
    else:
        text = {l: "{fld 0}\\n{cp 1}{fld 1}" for l in LANGS}
    out.append(tr(text, "text"))
    h_mm, h_in = ("30 mm", "1.2 in") if staff else ("20 mm", "0.8 in")
    out.append(f"""
[Shape]
Width = 50 mm
Width.us = 2 in
Height = {h_mm}
Height.us = {h_in}
DisplayMode = 1
ObjType = 1
# die Karte neutral (Variantenfarbe 7: Schiefer, Grau, Anthrazit), die Leiste in der Farbe der Art
QuickStyleFillColor = 106
QuickStyleLineColor = 106
TxtWidth = MAX(Width-User.TL-User.Pad,0.04 in)
TxtHeight = MAX(Height-User.TT-User.Pad*0.5,0.04 in)
TxtPinX = User.TL+TxtWidth*0.5
TxtPinY = User.Pad*0.5+TxtHeight*0.5
TxtLocPinX = TxtWidth*0.5
TxtLocPinY = TxtHeight*0.5
VerticalAlign = {0 if staff else 1}
""")
    if k.get("dashed"):
        out.append("# die freie Stelle: gestrichelter Rahmen (begründete Ausnahme: das Muster ist ihre Bedeutung)\n"
                   "LinePattern = 2\n")
    out.append(f"""
[User]
JFD_OrgKind:  Value = "{k['kind']}"
# die Kartenform: 1 Leiste links, 2 Band oben (Organigramm › Shapes)
JFD_OrgStyle:  Value = 1
# das Foto (Organigramm › Bild): Rahmen und Platzhalter links in der Karte
JFD_ShowPhoto:  Value = FALSE
# Abstand, Breite der Leiste, Höhe des Bands
Pad:  Value = 2 mm
      Value.us = 0.08 in
S:  Value = 3 mm
    Value.us = 0.12 in
B:  Value = 4 mm
    Value.us = 0.16 in
# oben frei (Band), Seite des Fotos, sein linker Rand, der linke Rand des Texts
TT:  Value = IF(User.JFD_OrgStyle=2,User.B+User.Pad*0.5,User.Pad*0.5)
PS:  Value = MAX(Height-User.TT-User.Pad*1.5,0.04 in)
PL:  Value = IF(User.JFD_OrgStyle=2,0,User.S)+User.Pad
TL:  Value = User.PL+IF(User.JFD_ShowPhoto,User.PS+User.Pad,0)

[Property]
""")
    for row, label, pr in FIELDS:
        out.append(f"{row}:  Type = 0\n")
        out.append(cells5("Label", label))
        out.append(cells5("Prompt", pr))
        if row == "Name":
            out.append(cells5("Value", k.get("person", NAME)))
        elif row == "Title":
            out.append(cells5("Value", k["title"]))
        else:
            out.append('        Value = ""\n')
    out.append("""
[Field]
Row  Value = Prop.Name; Type = 0; Format = "@"
Row  Value = Prop.Title; Type = 0; Format = "@"

[Character]
Row  Style = 1; Size = 9 pt
Row  Style = 0; Size = 8 pt; Color = Char.Color; Font = Char.Font

[Paragraph]
Row  HorzAlign = 0

[Connection]
Row  X = Width*0.5; Y = 0; DirX = 0; DirY = 1
Row  X = Width; Y = Height*0.5; DirX = -1; DirY = 0
Row  X = Width*0.5; Y = Height; DirX = 0; DirY = -1
Row  X = 0; Y = Height*0.5; DirX = 1; DirY = 0

# die Karte
[Geometry]
MoveTo  X = 0; Y = 0
LineTo  X = Width; Y = 0
LineTo  X = Width; Y = Height
LineTo  X = 0; Y = Height
LineTo  X = 0; Y = 0
""")
    out.append(f"""
[Part Accent]

[Shape]
QuickStyleFillColor = {k['color']}
QuickStyleLineColor = {k['color']}
# die Variantenfarbe selbst, ohne die Abwandlung der Füllvorlage (die Nummern der Listen
# bedeuten in jedem Design etwas anderes)
FillForegnd = THEMEGUARD(THEMEVAL("FillColor2"))
FillBkgnd = FillForegnd
FillPattern = 1

# die Leiste links (Form 1) oder das Band oben (Form 2)
[Geometry]
NoLine = TRUE
MoveTo  X = 0; Y = IF(Sheet.1!User.JFD_OrgStyle=2,Height-Sheet.1!User.B,0)
LineTo  X = IF(Sheet.1!User.JFD_OrgStyle=2,Width,Sheet.1!User.S); Y = IF(Sheet.1!User.JFD_OrgStyle=2,Height-Sheet.1!User.B,0)
LineTo  X = IF(Sheet.1!User.JFD_OrgStyle=2,Width,Sheet.1!User.S); Y = Height
LineTo  X = 0; Y = Height
LineTo  X = 0; Y = IF(Sheet.1!User.JFD_OrgStyle=2,Height-Sheet.1!User.B,0)

[Part Photo]

[Shape]
# in der Schriftfarbe der Karte (lesbar auf ihr in jedem Design), der Platzhalter gedämpft
# (begründete Durchsicht: er ist kein Inhalt)
LineColor = Sheet.1!Char.Color
LineWeight = 0.75 pt
FillForegnd = Sheet.1!Char.Color
FillBkgnd = FillForegnd
FillPattern = 1
FillForegndTrans = 70%

# der Rahmen des Fotos
[Geometry]
NoShow = NOT(Sheet.1!User.JFD_ShowPhoto)
NoFill = TRUE
MoveTo  X = Sheet.1!User.PL; Y = Sheet.1!User.Pad
LineTo  X = Sheet.1!User.PL+Sheet.1!User.PS; Y = Sheet.1!User.Pad
LineTo  X = Sheet.1!User.PL+Sheet.1!User.PS; Y = Sheet.1!User.Pad+Sheet.1!User.PS
LineTo  X = Sheet.1!User.PL; Y = Sheet.1!User.Pad+Sheet.1!User.PS
LineTo  X = Sheet.1!User.PL; Y = Sheet.1!User.Pad

# der Platzhalter: Kopf
[Geometry]
NoShow = NOT(Sheet.1!User.JFD_ShowPhoto)
NoLine = TRUE
Ellipse  X = Sheet.1!User.PL+Sheet.1!User.PS*0.5; Y = Sheet.1!User.Pad+Sheet.1!User.PS*0.62
        A = Sheet.1!User.PL+Sheet.1!User.PS*0.68; B = Sheet.1!User.Pad+Sheet.1!User.PS*0.62
        C = Sheet.1!User.PL+Sheet.1!User.PS*0.5; D = Sheet.1!User.Pad+Sheet.1!User.PS*0.8

# der Platzhalter: Schultern (ein Trapez)
[Geometry]
NoShow = NOT(Sheet.1!User.JFD_ShowPhoto)
NoLine = TRUE
MoveTo  X = Sheet.1!User.PL+Sheet.1!User.PS*0.16; Y = Sheet.1!User.Pad+Sheet.1!User.PS*0.08
LineTo  X = Sheet.1!User.PL+Sheet.1!User.PS*0.84; Y = Sheet.1!User.Pad+Sheet.1!User.PS*0.08
LineTo  X = Sheet.1!User.PL+Sheet.1!User.PS*0.72; Y = Sheet.1!User.Pad+Sheet.1!User.PS*0.4
LineTo  X = Sheet.1!User.PL+Sheet.1!User.PS*0.28; Y = Sheet.1!User.Pad+Sheet.1!User.PS*0.4
LineTo  X = Sheet.1!User.PL+Sheet.1!User.PS*0.16; Y = Sheet.1!User.Pad+Sheet.1!User.PS*0.08
""")
    return "".join(out)


# ------------------------------------------------------------------------------- the lines

LINES = [
    dict(file="reporting_line", nameu="Reporting line", line="Solid",
         name=T("Berichtslinie", "Reporting line", "Línea jerárquica", "Linea gerarchica", "Lien hiérarchique"),
         prompt=T("Verbindet eine Position mit ihrer vorgesetzten Position: Anfang an der Vorgesetzten, Ende an der Untergebenen.",
                  "Connects a position to the one it reports to: begin at the superior, end at the subordinate.",
                  "Une un puesto con su superior: el inicio en el superior, el final en el subordinado.",
                  "Collega una posizione al suo superiore: inizio sul superiore, fine sul sottoposto.",
                  "Relie un poste à son supérieur : le début au supérieur, la fin au subordonné."),
         keywords=T("Berichtslinie, Verbinder, Vorgesetzte, unterstellt, Hierarchie, Organigramm",
                    "reporting line, connector, superior, reports to, hierarchy, organization chart",
                    "línea jerárquica, conector, superior, depende de, jerarquía, organigrama",
                    "linea gerarchica, connettore, superiore, dipende da, gerarchia, organigramma",
                    "lien hiérarchique, connecteur, supérieur, rattaché à, hiérarchie, organigramme")),
    dict(file="dotted_line_report", nameu="Dotted-line report", line="Dotted", pattern=3,
         name=T("Fachliche Berichtslinie", "Dotted-line report", "Línea funcional", "Linea funzionale", "Lien fonctionnel"),
         prompt=T("Gepunktete Linie zu einer fachlich vorgesetzten Position; sie ändert die Hierarchie nicht.",
                  "A dotted line to a position someone reports to on matters of their work; it does not change the hierarchy.",
                  "Una línea punteada a un superior funcional; no cambia la jerarquía.",
                  "Una linea punteggiata verso un superiore funzionale; non cambia la gerarchia.",
                  "Une ligne pointillée vers un supérieur fonctionnel ; elle ne change pas la hiérarchie."),
         keywords=T("fachlich, gepunktet, Matrix, Berichtslinie, Verbinder, Organigramm",
                    "dotted line, functional, matrix, reporting line, connector, organization chart",
                    "funcional, punteada, matriz, línea jerárquica, conector, organigrama",
                    "funzionale, punteggiata, matrice, linea gerarchica, connettore, organigramma",
                    "fonctionnel, pointillé, matrice, lien hiérarchique, connecteur, organigramme")),
    dict(file="additional_report", nameu="Additional direct report", line="Additional",
         name=T("Zusätzliche Berichtslinie", "Additional direct report", "Línea jerárquica adicional",
                "Linea gerarchica aggiuntiva", "Lien hiérarchique supplémentaire"),
         prompt=T("Eine zweite direkte Berichtslinie zu einer weiteren vorgesetzten Position.",
                  "A second direct reporting line to another superior.",
                  "Una segunda línea jerárquica directa hacia otro superior.",
                  "Una seconda linea gerarchica diretta verso un altro superiore.",
                  "Un second lien hiérarchique direct vers un autre supérieur."),
         keywords=T("zusätzlich, zweite, direkt, Berichtslinie, Verbinder, Organigramm",
                    "additional, second, direct, reporting line, connector, organization chart",
                    "adicional, segunda, directa, línea jerárquica, conector, organigrama",
                    "aggiuntiva, seconda, diretta, linea gerarchica, connettore, organigramma",
                    "supplémentaire, second, direct, lien hiérarchique, connecteur, organigramme")),
]


def line(k):
    out = [GEN]
    out.append(f"# {k['name']['de']} (JD28): ein dynamischer Verbinder ohne Pfeilspitze; der Anfang klebt an der\n"
               f"# vorgesetzten Position, das Ende an der untergebenen.  Verlauf: Routing-Stil der Seite (die\n"
               f"# Vorlage Organigramm setzt den Organigramm-Stil), das Layout des Organigramms setzt ihn je Linie.\n")
    out.append(f"master: {k['nameu']}\n")
    out.append(tr(k["name"], "name"))
    out.append(tr(k["prompt"], "prompt"))
    out.append(tr(k["keywords"], "keywords"))
    out.append("style: Connector\n")
    out.append("""
[Shape]
BeginX = 0 mm
BeginY = 20 mm
BeginY.us = 0.75 in
EndX = 20 mm
EndX.us = 0.75 in
EndY = 0 mm
Width = GUARD(EndX-BeginX)
Height = GUARD(EndY-BeginY)
Angle = GUARD(0DA)
ObjType = 2
GlueType = 2
ShapeRouteStyle = 0
ConLineRouteExt = 0
ConFixedCode = 0
NoAlignBox = TRUE
DynFeedback = 2
QuickStyleType = 3
BeginArrow = 0
EndArrow = 0
TxtWidth = 30 mm
TxtWidth.us = 1.25 in
TxtHeight = 8 mm
TxtHeight.us = 0.3 in
TxtPinX = Controls.TextPosition
TxtPinY = Controls.TextPosition.Y
TxtLocPinX = TxtWidth*0.5
TxtLocPinY = TxtHeight*0.5
""")
    if "pattern" in k:
        out.append(f"# gepunktet (begründete Ausnahme: das Muster ist ihre Bedeutung)\nLinePattern = {k['pattern']}\n")
    out.append(f"""
[User]
JFD_OrgLine:  Value = "{k['line']}"

[Geometry]
NoFill = TRUE
RelMoveTo  X = 0; Y = 0
RelLineTo  X = 0; Y = 0.5
RelLineTo  X = 1; Y = 0.5
RelLineTo  X = 1; Y = 1

[Controls]
TextPosition:  X = Width*0.5; Y = Height*0.5
        XDyn = Controls.TextPosition; YDyn = Controls.TextPosition.Y
        XCon = IF(OR(STRSAME(SHAPETEXT(TheText),""),HideText),5,0); YCon = 0; CanGlue = FALSE
""")
    out.append(cells5("Tip", T("Text verschieben", "Move the text", "Mover el texto", "Sposta il testo", "Déplacer le texte")))
    return "".join(out)


# ------------------------------------------------------------------------------- the stencil

STENCIL = T("Organigramm", "Organization chart", "Organigrama", "Organigramma", "Organigramme")


def main():
    folder = os.path.join(HERE, FOLDER)
    os.makedirs(folder, exist_ok=True)
    files = []
    for k in KINDS:
        files.append(k["file"])
        with open(os.path.join(folder, k["file"] + ".master"), "w", encoding="utf-8", newline="\n") as f:
            f.write(card(k))
    for k in LINES:
        files.append(k["file"])
        with open(os.path.join(folder, k["file"] + ".master"), "w", encoding="utf-8", newline="\n") as f:
            f.write(line(k))
    with open(os.path.join(folder, "stencil.txt"), "w", encoding="utf-8", newline="\n") as f:
        f.write(GEN)
        f.write("# Organigramm (SH-049 Karten mit den Hilfs-Shapes aus SH-045, JD28): Karten für Positionen,\n"
                "# Berichtslinien.  Ablegen auf einer Karte ordnet unter (App, diagram_core::orgchart).\n")
        f.write("stencil: Organization Chart Shapes\n")
        f.write(f"file: {FOLDER}\n")
        f.write(tr(STENCIL, "name"))
        f.write("category: business\n")
        f.write("masters: " + ", ".join(files) + "\n")
        f.write("quick: 6\n")


if __name__ == "__main__":
    main()

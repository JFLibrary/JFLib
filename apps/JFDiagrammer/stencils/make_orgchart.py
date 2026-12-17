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
# card styles, photo slot) and differ in their kind, colour and texts; the helper shapes (team
# frame, titles, the markers Drei Positionen and Mehrere Shapes) draw the same cards and edges.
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
# - Helper shapes (SH-045's, own drawings): Team frame, a container (msvStructureType
#   "Container") whose heading is its text, cards dropped into it become members; Title and
#   Title/Date, a heading with the coloured edge of the cards (Title/Date: a date field below,
#   NOW() in the general date format of the language); Three positions and Multiple shapes,
#   markers (User.JFD_OrgExpand "Three" / "Multiple") the app replaces on the drop by a manager
#   with three positions or by several positions (diagram_core has no code for them yet).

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
        # (Visio counts a text's field marks, it does not read their number: the title's row is 0)
        text = {l: "{fld 0}\\n{cp 1}" + "\\n".join([NAME[l]] * 3) for l in LANGS}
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
# ob die Karte ein Foto hält (Bild einfügen / löschen): dann kein Platzhalter hinter dem Foto
JFD_OrgHasPhoto:  Value = FALSE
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
""")
    out.append(data_sections(k))
    out.append("""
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
# bedeuten in jedem Design etwas anderes); FillColor2 ist in Visio 16 heller (README.md)
FillForegnd = THEMEGUARD(THEMEVAL(QuickStyleFillColor))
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
""")
    out.append(photo_part("Sheet.1!User.PL", "Sheet.1!User.Pad", "Sheet.1!User.PS"))
    return "".join(out)


# ------------------------------------------------------------------------------- shared by every card style
# (JD49: make_orgstyles.py builds the ten other styles of Geschäft › Organigramm from these, so the
# cards of every style have the same shape data, text fields, text rows and connection points)

def data_sections(k):
    """[Property] ... [Connection]: the shape data, the text fields, the character and paragraph
    rows and the four connection points of a card of kind k, whatever it looks like"""
    staff = k.get("staff", False)
    out = ["\n[Property]\n"]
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
    out.append("\n[Field]\n")
    for row in ("Title", "Name") if staff else ("Name", "Title"):
        out.append(f'Row  Value = Prop.{row}; Type = 0; Format = "@"\n')
    out.append("""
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
""")
    return "".join(out)


def placeholder(pl, pb, ps):
    """the placeholder of a photo in the square slot (left pl, bottom pb, side ps: formulas of the
    part): head and shoulders, hidden without the slot and behind a photo"""
    no = "NoShow = OR(NOT(Sheet.1!User.JFD_ShowPhoto),Sheet.1!User.JFD_OrgHasPhoto)\n"
    return f"""
# der Platzhalter: Kopf (nicht hinter einem Foto)
[Geometry]
{no}NoLine = TRUE
Ellipse  X = {pl}+{ps}*0.5; Y = {pb}+{ps}*0.62
        A = {pl}+{ps}*0.68; B = {pb}+{ps}*0.62
        C = {pl}+{ps}*0.5; D = {pb}+{ps}*0.8

# der Platzhalter: Schultern (ein Trapez; nicht hinter einem Foto)
[Geometry]
{no}NoLine = TRUE
MoveTo  X = {pl}+{ps}*0.16; Y = {pb}+{ps}*0.08
LineTo  X = {pl}+{ps}*0.84; Y = {pb}+{ps}*0.08
LineTo  X = {pl}+{ps}*0.72; Y = {pb}+{ps}*0.4
LineTo  X = {pl}+{ps}*0.28; Y = {pb}+{ps}*0.4
LineTo  X = {pl}+{ps}*0.16; Y = {pb}+{ps}*0.08
"""


def photo_part(pl, pb, ps):
    """the part Photo: the frame of the slot (left pl, bottom pb, side ps) and the placeholder in
    the card's text colour"""
    return f"""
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
MoveTo  X = {pl}; Y = {pb}
LineTo  X = {pl}+{ps}; Y = {pb}
LineTo  X = {pl}+{ps}; Y = {pb}+{ps}
LineTo  X = {pl}; Y = {pb}+{ps}
LineTo  X = {pl}; Y = {pb}
""" + placeholder(pl, pb, ps)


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


# ------------------------------------------------------------------------------- helper shapes

def head(nameu, name, prompt, keywords, text=None, style=None):
    out = [f"master: {nameu}\n", tr(name, "name"), tr(prompt, "prompt"), tr(keywords, "keywords")]
    if text:
        out.append(tr(text, "text"))
    if style:
        out.append(f"style: {style}\n")
    return "".join(out)


def rect(x0, y0, x1, y1, extra=""):
    """a closed rectangle as a geometry section (x0 ... formulas)"""
    return (f"[Geometry]\n{extra}"
            f"MoveTo  X = {x0}; Y = {y0}\n"
            f"LineTo  X = {x1}; Y = {y0}\n"
            f"LineTo  X = {x1}; Y = {y1}\n"
            f"LineTo  X = {x0}; Y = {y1}\n"
            f"LineTo  X = {x0}; Y = {y0}\n")


def poly(points, extra=""):
    """a closed polygon as a geometry section"""
    out = [f"[Geometry]\n{extra}", f"MoveTo  X = {points[0][0]}; Y = {points[0][1]}\n"]
    for x, y in points[1:] + points[:1]:
        out.append(f"LineTo  X = {x}; Y = {y}\n")
    return "".join(out)


def w(f):
    return f"Width*{f:g}"


def h(f):
    return f"Height*{f:g}"


# the shape cells of a part filled in a kind's variant colour (as the cards' edge)
def edge_part(name, color):
    return (f"[Part {name}]\n\n[Shape]\n"
            f"QuickStyleFillColor = {color}\n"
            f"QuickStyleLineColor = {color}\n"
            "FillForegnd = THEMEGUARD(THEMEVAL(QuickStyleFillColor))\n"
            "FillBkgnd = FillForegnd\n"
            "FillPattern = 1\n\n")


# the shape cells of a part of neutral cards (as the cards' body: variant colour 7)
def body_part(name):
    return (f"[Part {name}]\n\n[Shape]\n"
            "QuickStyleFillColor = 106\n"
            "QuickStyleLineColor = 106\n\n")


# the shape cells of a part of lines (as the reporting lines: the connector list, variant colour 7)
def lines_part(name):
    return (f"[Part {name}]\nstyle: Connector\n\n[Shape]\n"
            "QuickStyleType = 3\n"
            "QuickStyleLineMatrix = 2\n"
            "QuickStyleLineColor = 106\n"
            "BeginArrow = 0\n"
            "EndArrow = 0\n\n")


TEAM = dict(
    name=T("Teamrahmen", "Team frame", "Marco de equipo", "Cornice del team", "Cadre d'équipe"),
    prompt=T("Rahmen um ein Team: Legen Sie Karten hinein, er wächst mit. Der Name des Teams steht oben links.",
             "A frame around a team: drop cards into it and it grows with them. The team's name is at the top left.",
             "Un marco alrededor de un equipo: coloque tarjetas dentro y crecerá con ellas. El nombre del equipo está arriba a la izquierda.",
             "Una cornice attorno a un team: rilascia le schede al suo interno e cresce con esse. Il nome del team è in alto a sinistra.",
             "Un cadre autour d'une équipe : déposez-y des cartes, il s'agrandit avec elles. Le nom de l'équipe est en haut à gauche."),
    keywords=T("Teamrahmen, Team, Rahmen, Gruppe, Abteilung, Container, Organigramm",
               "team frame, team, frame, group, department, container, organization chart",
               "marco de equipo, equipo, marco, grupo, departamento, contenedor, organigrama",
               "cornice del team, team, cornice, gruppo, reparto, contenitore, organigramma",
               "cadre d'équipe, équipe, cadre, groupe, service, conteneur, organigramme"),
    text=T("Team", "Team", "Equipo", "Team", "Équipe"),
)


def team_frame():
    out = [GEN,
           "# Teamrahmen (SH-045, JD28): ein Container um die Karten eines Teams (die App und Visio machen\n"
           "# hineingelegte Karten zu Mitgliedern, der Rahmen wächst mit).  Ein reines Linien-Shape wie die\n"
           "# Systemgrenze (style Connector, QuickStyleType 3, Linie 2 der Verbinder-Liste in Variantenfarbe 7\n"
           "# wie die Berichtslinien): ohne Fläche, damit die Karten darin die Flächen sind; in Designs ohne\n"
           "# Shape-Linien (Kontrast) bleibt er sichtbar.  Der Name steht fett oben links (Kopfzeile, JD10).\n"
           "# ObjType 4: Berichtslinien laufen über ihn hinweg.\n"]
    out.append(head("Team frame", TEAM["name"], TEAM["prompt"], TEAM["keywords"], TEAM["text"], "Connector"))
    out.append("""
[Shape]
Width = 120 mm
Width.us = 4.75 in
Height = 50 mm
Height.us = 2 in
ObjType = 4
QuickStyleType = 3
QuickStyleLineMatrix = 2
QuickStyleLineColor = 106
BeginArrow = 0
EndArrow = 0
TxtWidth = MAX(Width-User.Pad*2,0.04 in)
TxtHeight = User.JFD_HeadingSize
TxtPinX = Width*0.5
TxtPinY = Height-User.JFD_HeadingSize*0.5
TxtLocPinX = TxtWidth*0.5
TxtLocPinY = TxtHeight*0.5
VerticalAlign = 1

[User]
msvStructureType:                 Value = "Container"
msvShapeCategories:               Value = "OrgChart;Team"
msvSDContainerMargin:             Value = 5 mm
                                  Value.us = 0.2 in
msvSDContainerResize:             Value = 1
msvSDContainerLocked:             Value = FALSE
msvSDContainerNoHighlight:        Value = FALSE
msvSDContainerNoRibbon:           Value = FALSE
msvSDContainerStyle:              Value = 1
msvSDContainerStyleCount:         Value = 1
msvSDHeadingStyle:                Value = 1
msvSDHeadingStyleCount:           Value = 1
msvSDContainerRequiredCategories: Value = ""
msvSDContainerExcludedCategories: Value = "DoNotContain"
JFD_HeadingEdge:                  Value = "Top"
JFD_HeadingSize:                  Value = GUARD(MAX(8 mm,TEXTHEIGHT(TheText,Width)))
                                  Value.us = GUARD(MAX(0.3 in,TEXTHEIGHT(TheText,Width)))
# der Abstand des Namens zum Rahmen
Pad:                              Value = 2 mm
                                  Value.us = 0.08 in

# der Rahmen
[Geometry]
NoFill = TRUE
MoveTo  X = 0; Y = 0
LineTo  X = Width; Y = 0
LineTo  X = Width; Y = Height
LineTo  X = 0; Y = Height
LineTo  X = Geometry1.X1; Y = Geometry1.Y1

[Connection]
Row  X = Width*0.5; Y = 0; DirX = 0; DirY = 1
Row  X = Width; Y = Height*0.5; DirX = -1; DirY = 0
Row  X = Width*0.5; Y = Height; DirX = 0; DirY = -1
Row  X = 0; Y = Height*0.5; DirX = 1; DirY = 0

[Character]
Row  Style = 1; Size = 10 pt

[Paragraph]
Row  HorzAlign = 0
""")
    return "".join(out)


TITLES = [
    dict(file="title_date", nameu="Title/Date", date=True,
         name=T("Titel/Datum", "Title/Date", "Título/fecha", "Titolo/data", "Titre/date"),
         prompt=T("Überschrift des Organigramms mit der farbigen Leiste der Karten, darunter das heutige Datum.",
                  "The heading of the organization chart with the cards' coloured edge, today's date below it.",
                  "El título del organigrama con el borde de color de las tarjetas y la fecha de hoy debajo.",
                  "Il titolo dell'organigramma con il bordo colorato delle schede e la data di oggi sotto.",
                  "Le titre de l'organigramme avec le bord coloré des cartes, la date du jour en dessous."),
         keywords=T("Titel, Datum, Überschrift, Stand, Kopf, Organigramm",
                    "title, date, heading, as of, header, organization chart",
                    "título, fecha, encabezado, a fecha de, cabecera, organigrama",
                    "titolo, data, intestazione, aggiornato al, testata, organigramma",
                    "titre, date, en-tête, à jour au, intitulé, organigramme")),
    dict(file="title", nameu="Title", date=False,
         name=T("Titel", "Title", "Título", "Titolo", "Titre"),
         prompt=T("Überschrift des Organigramms mit der farbigen Leiste der Karten.",
                  "The heading of the organization chart with the cards' coloured edge.",
                  "El título del organigrama con el borde de color de las tarjetas.",
                  "Il titolo dell'organigramma con il bordo colorato delle schede.",
                  "Le titre de l'organigramme avec le bord coloré des cartes."),
         keywords=T("Titel, Überschrift, Kopf, Name, Organigramm",
                    "title, heading, header, name, organization chart",
                    "título, encabezado, cabecera, nombre, organigrama",
                    "titolo, intestazione, testata, nome, organigramma",
                    "titre, en-tête, intitulé, nom, organigramme")),
]

TITLE_TEXT = T("Titel", "Title", "Título", "Titolo", "Titre")


TITLE_USER = """
[User]
# Breite der Leiste, Abstand des Texts zu ihr, der linke Rand des Texts
S:  Value = 3 mm
    Value.us = 0.12 in
Pad:  Value = 3 mm
      Value.us = 0.12 in
TL:  Value = User.S+User.Pad
"""


def title_text(date):
    """the text of a title (Title/Date: the date field in its second line)"""
    return {l: TITLE_TEXT[l] + ("\\n{cp 1}{fld 0}" if date else "") for l in LANGS}


def title(k, what=None, master=None, user=TITLE_USER, mark=None):
    """a title; (JD49) make_orgstyles gives a style's: what (the head comment from "die Überschrift"
    on), master (its head lines), user (its User rows, TL the text's left edge), mark (its parts)"""
    date = k["date"]
    what = what or (f"# {k['name']['de']} (SH-045, JD28): die Überschrift eines Organigramms, Text ohne Rahmen (Text Only)\n"
                    "# mit der Leiste der Karten (Teil Accent, Variantenfarbe 1) links.")
    out = [GEN, what]
    if date:
        out.append("  Darunter ein Datumsfeld: NOW() im\n# allgemeinen Datumsformat der Sprache (beim Bauen steht dort der Bau-Tag 1.1.2026,\n"
                   "# beim Ablegen das heutige Datum).\n")
    else:
        out.append("\n")
    out.append(master or head(k["nameu"], k["name"], k["prompt"], k["keywords"], title_text(date), "Text Only"))
    h_mm, h_in = ("20 mm", "0.8 in") if date else ("12 mm", "0.5 in")
    out.append(f"""
[Shape]
Width = 120 mm
Width.us = 4.75 in
Height = {h_mm}
Height.us = {h_in}
DisplayMode = 1
TxtWidth = MAX(Width-User.TL,0.04 in)
TxtHeight = Height
TxtPinX = User.TL+TxtWidth*0.5
TxtPinY = Height*0.5
TxtLocPinX = TxtWidth*0.5
TxtLocPinY = TxtHeight*0.5
VerticalAlign = 1
""")
    out.append(user)
    if date:
        out.append("""
[Field]
Row  Value = NOW(); Unit = date; Type = 5; Format = "{<200>}"
""")
    out.append("""
[Character]
Row  Style = 1; Size = 16 pt
""")
    if date:
        out.append("Row  Style = 0; Size = 9 pt; Color = Char.Color; Font = Char.Font\n")
    out.append("""
[Paragraph]
Row  HorzAlign = 0

# der Kasten: ohne Linie und Fläche, ein Ziel für den Klick
""")
    out.append(rect("0", "0", "Width", "Height", "NoFill = TRUE\nNoLine = TRUE\n"))
    if mark:
        out.append("\n" + mark)
        return "".join(out).rstrip("\n") + "\n"
    out.append("\n# die Leiste links\n")
    out.append(edge_part("Accent", 100))
    out.append(rect("0", "0", "Sheet.1!User.S", "Height", "NoLine = TRUE\n"))
    return "".join(out)


MARKERS = [
    dict(file="three_positions", nameu="Three positions", expand="Three",
         name=T("Drei Positionen", "Three positions", "Tres puestos", "Tre posizioni", "Trois postes"),
         prompt=T("Legt eine Leitung mit drei Positionen darunter an, verbunden durch Berichtslinien.",
                  "Adds a manager with three positions below it, joined by reporting lines.",
                  "Añade un responsable con tres puestos debajo, unidos por líneas jerárquicas.",
                  "Aggiunge un responsabile con tre posizioni sotto, collegate da linee gerarchiche.",
                  "Ajoute un responsable avec trois postes en dessous, reliés par des liens hiérarchiques."),
         keywords=T("drei Positionen, Leitung, Team, einfügen, Gruppe, Organigramm",
                    "three positions, manager, team, insert, group, organization chart",
                    "tres puestos, responsable, equipo, insertar, grupo, organigrama",
                    "tre posizioni, responsabile, team, inserire, gruppo, organigramma",
                    "trois postes, responsable, équipe, insérer, groupe, organigramme")),
    dict(file="multiple_shapes", nameu="Multiple shapes", expand="Multiple",
         name=T("Mehrere Shapes", "Multiple shapes", "Varias formas", "Più forme", "Plusieurs formes"),
         prompt=T("Legt mehrere Positionen auf einmal an; auf einer Karte abgelegt, werden sie ihr unterstellt.",
                  "Adds several positions at once; dropped on a card, they report to it.",
                  "Añade varios puestos a la vez; si se sueltan sobre una tarjeta, dependen de ella.",
                  "Aggiunge più posizioni in una volta; rilasciate su una scheda, ne dipendono.",
                  "Ajoute plusieurs postes à la fois ; déposés sur une carte, ils lui sont rattachés."),
         keywords=T("mehrere Shapes, Positionen, Stapel, einfügen, Anzahl, Organigramm",
                    "multiple shapes, positions, stack, insert, number, organization chart",
                    "varias formas, puestos, pila, insertar, número, organigrama",
                    "più forme, posizioni, pila, inserire, numero, organigramma",
                    "plusieurs formes, postes, pile, insérer, nombre, organigramme")),
]


# Drei Positionen: the cards (left, bottom, right, top as parts of the box), the manager first
THREE_CARDS = [(0.3, 0.72, 0.7, 1.0)] + [(x, 0.0, x + 0.3, 0.28) for x in (0.0, 0.35, 0.7)]


def three_lines():
    """Drei Positionen: the part with the reporting lines between the cards"""
    return (lines_part("Lines")
            + "# der Stamm von der Leitung zur mittleren Position\n[Geometry]\nNoFill = TRUE\n"
            f"MoveTo  X = {w(0.5)}; Y = {h(0.72)}\nLineTo  X = {w(0.5)}; Y = {h(0.28)}\n\n"
            + "# der Querbalken zu den äußeren Positionen\n[Geometry]\nNoFill = TRUE\n"
            f"MoveTo  X = {w(0.15)}; Y = {h(0.28)}\nLineTo  X = {w(0.15)}; Y = {h(0.5)}\n"
            f"LineTo  X = {w(0.85)}; Y = {h(0.5)}\nLineTo  X = {w(0.85)}; Y = {h(0.28)}\n\n")


def marker_shape(k):
    """a marker's shape cells and its JFD_OrgExpand"""
    three = k["expand"] == "Three"
    w_mm, h_mm, w_in, h_in = ("60 mm", "36 mm", "2.4 in", "1.4 in") if three else ("50 mm", "30 mm", "2 in", "1.2 in")
    return f"""
[Shape]
Width = {w_mm}
Width.us = {w_in}
Height = {h_mm}
Height.us = {h_in}
SelectMode = 0

[User]
JFD_OrgExpand:  Value = "{k['expand']}"

"""


def marker(k):
    three = k["expand"] == "Three"
    out = [GEN, f"# {k['name']['de']} (SH-045, JD28): eine Marke, die die App beim Ablegen ersetzt "
                f"(User.JFD_OrgExpand \"{k['expand']}\")"]
    if three:
        out.append(":\n# eine Leitung und drei Positionen darunter mit Berichtslinien.  Gezeichnet als kleines\n"
                   "# Organigramm aus den Karten (Teile wie die Karten: neutrale Fläche, Leiste in der Farbe der Art).\n")
    else:
        out.append(":\n# mehrere Positionen (Art und Anzahl wählt die App).  Gezeichnet als Stapel aus drei Karten;\n"
                   "# die hinteren sind nur ihr sichtbarer Rand, mit einer Fuge zur vorderen (Kontrast: keine Linien).\n")
    out.append("# Keine Karte (kein JFD_OrgKind); ein Klick nimmt das ganze Shape (SelectMode 0).\n")
    out.append(head(k["nameu"], k["name"], k["prompt"], k["keywords"]))
    out.append(marker_shape(k))
    if three:
        cards = THREE_CARDS
        out.append(three_lines())
        out.append(body_part("Cards"))
        for x0, y0, x1, y1 in cards:
            out.append(rect(w(x0), h(y0), w(x1), h(y1)) + "\n")
        out.append(edge_part("ManagerEdge", 101))
        x0, y0, x1, y1 = cards[0]
        out.append(rect(w(x0), h(y0), w(x0 + 0.025), h(y1), "NoLine = TRUE\n") + "\n")
        out.append(edge_part("PositionEdges", 105))
        for x0, y0, x1, y1 in cards[1:]:
            out.append(rect(w(x0), h(y0), w(x0 + 0.025), h(y1), "NoLine = TRUE\n") + "\n")
    else:
        stack(out)
    return "".join(out).rstrip("\n") + "\n"


def stack(out):
    """Mehrere Shapes (Karten): three cards 0.8 x 0.6 of the box, each 0.1 / 0.2 further up and
    right; the hidden part of a card behind the one in front is left out, with a gap (gx, gy)"""
    gx, gy = 0.02, 0.035
    front = (0.0, 0.0, 0.8, 0.6)
    mid = (0.1, 0.2, 0.9, 0.8)
    back = (0.2, 0.4, 1.0, 1.0)

    def ell(c, f):
        return [(w(c[0]), h(f[3] + gy)), (w(f[2] + gx), h(f[3] + gy)), (w(f[2] + gx), h(c[1])),
                (w(c[2]), h(c[1])), (w(c[2]), h(c[3])), (w(c[0]), h(c[3]))]
    out.append(body_part("Cards"))
    out.append("# die hinterste und die mittlere Karte: was die vordere übrig lässt\n")
    out.append(poly(ell(back, mid)) + "\n")
    out.append(poly(ell(mid, front)) + "\n")
    out.append("# die vordere Karte\n")
    out.append(rect(w(front[0]), h(front[1]), w(front[2]), h(front[3])) + "\n")
    out.append(edge_part("Edges", 105))
    out.append(rect(w(back[0]), h(mid[3] + gy), w(back[0] + 0.04), h(back[3]), "NoLine = TRUE\n") + "\n")
    out.append(rect(w(mid[0]), h(front[3] + gy), w(mid[0] + 0.04), h(mid[3]), "NoLine = TRUE\n") + "\n")
    out.append(rect(w(front[0]), h(front[1]), w(front[0] + 0.04), h(front[3]), "NoLine = TRUE\n") + "\n")


# ------------------------------------------------------------------------------- the stencil

STENCIL = T("Organigramm-Shapes", "Organization Chart Shapes", "Formas de organigrama", "Forme per organigrammi", "Formes d'organigramme")
# (JD49) the style's name before it, as the ten other styles (make_orgstyles.py) have it
CARDS = T("Karten", "Cards", "Tarjetas", "Schede", "Cartes")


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
    # the helper shapes: the team frame, the markers, the titles
    helpers = [("team_frame", team_frame())]
    helpers += [(k["file"], marker(k)) for k in MARKERS]
    helpers += [(k["file"], title(k)) for k in TITLES]
    for name, text in helpers:
        files.append(name)
        with open(os.path.join(folder, name + ".master"), "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
    with open(os.path.join(folder, "stencil.txt"), "w", encoding="utf-8", newline="\n") as f:
        f.write(GEN)
        f.write("# Organigramm (SH-049 Karten mit den Hilfs-Shapes aus SH-045, JD28): Karten für Positionen,\n"
                "# Berichtslinien, Teamrahmen, Marken (Drei Positionen, Mehrere Shapes), Titel.  Ablegen auf\n"
                "# einer Karte ordnet unter (App, diagram_core::orgchart).  Schnell-Shapes: die ersten sechs Karten.\n")
        f.write("stencil: Organization Chart Shapes\n")
        f.write(f"file: {FOLDER}\n")
        f.write(tr({l: f"{CARDS[l]} – {STENCIL[l]}" for l in LANGS}, "name"))
        # (JD49) with the ten other styles in the submenu Geschäft › Organigramm
        f.write("category: orgstyles\n")
        f.write("masters: " + ", ".join(files) + "\n")
        f.write("quick: 6\n")


if __name__ == "__main__":
    main()

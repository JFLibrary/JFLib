# sym_resources.py -- (JD45) SH-200 Ressourcen, first part (the probe sheet): room, boundary, asset, person and
# the room report, for space, inventory and move planning.
#
# Room and boundary are real size (1:50); asset and person paper size with their data as the text.  Each
# carries its kind in User.msvShapeCategories ("Room", "Asset", "Person"); the reports are lists of JD38
# (User.JFD_List, legend.rs `lists`): the app writes a line "text – name" per shape of that kind on the page
# after every drop, paste, delete and text edit.

from common import (kw, more, real, paper, symbol_text_below, props, prop, q, rect, P, R, C, E, F, path, box, W, H, add_user, LIGHT,
                    moveto, lineto, ellipse, PL, LANGS)

RS_KW = kw("Flächenplanung, Raumplan, Belegung, Inventar, Umzug", "space planning, room plan, occupancy, inventory, move",
           "planificación de espacios, inventario, mudanza", "pianificazione degli spazi, inventario, trasloco",
           "planification des espaces, inventaire, déménagement")


def room():
    m = real("space", "Space", kw("Raum", "Space", "Espacio", "Spazio", "Espace"),
             kw("Raumfläche mit Shape-Daten (Name, Nummer, Abteilung, Plätze); der Text zeigt Name, Nummer und Fläche.",
                "Room area with shape data (name, number, department, seats); the text shows name, number and area.",
                "Superficie de una sala con datos (nombre, número, departamento, puestos); el texto muestra nombre, número y superficie.",
                "Superficie di un locale con dati (nome, numero, reparto, posti); il testo mostra nome, numero e superficie.",
                "Surface d'une pièce avec données (nom, numéro, service, postes) ; le texte montre nom, numéro et surface."),
             more(kw("Raum, Fläche, Raumbelegung, Büro, Raumnummer", "space, room, area, occupancy, office, room number", "espacio, sala, superficie",
                     "spazio, locale, superficie", "espace, pièce, surface"), RS_KW),
             "Raum (SH-200): Fläche in echter Größe (4,00 x 3,00 m) mit leichter Schraffur aus dem Design (Muster 22 wie die\n"
             "Fläche aus make_walls.py); der Text: Name, Nummer und Fläche (Feld in m², US ft²).", 4000, 3000, joint=False,
             text=kw("{fld 0}\\n{fld 1}\\n{fld 2}", "{fld 0}\\n{fld 1}\\n{fld 2}", "{fld 0}\\n{fld 1}\\n{fld 2}", "{fld 0}\\n{fld 1}\\n{fld 2}",
                     "{fld 0}\\n{fld 1}\\n{fld 2}"))
    m.cells(FillForegnd='THEMEGUARD(THEMEVAL("LineColor"))', FillBkgnd=LIGHT, FillPattern="22", QuickStyleFontMatrix="1",
            QuickStyleVariation="2")
    add_user(m, [("msvShapeCategories", q("Room"), None, "Raumbericht (legend.rs, lists)")])
    props(m, [prop("Name", 0, kw("Name", "Name", "Nombre", "Nome", "Nom"), kw("Name des Raums", "Name of the room", "Nombre de la sala",
                                                                              "Nome del locale", "Nom de la pièce"),
                   value=kw("Büro", "Office", "Oficina", "Ufficio", "Bureau")),
              prop("Number", 0, kw("Raumnummer", "Room number", "Número", "Numero", "Numéro"),
                   kw("Nummer des Raums", "Number of the room", "Número de la sala", "Numero del locale", "Numéro de la pièce"), value=q("1.01")),
              prop("Department", 0, kw("Abteilung", "Department", "Departamento", "Reparto", "Service"),
                   kw("Abteilung, die den Raum nutzt", "Department using the room", "Departamento que usa la sala", "Reparto che usa il locale",
                      "Service qui occupe la pièce"), value=q("")),
              prop("Seats", 2, kw("Arbeitsplätze", "Workplaces", "Puestos", "Postazioni", "Postes"),
                   kw("Anzahl der Arbeitsplätze", "Number of workplaces", "Número de puestos", "Numero di postazioni", "Nombre de postes"),
                   value="2", fmt=q("0"))])
    m.fields([{"value": "Prop.Name", "type": 0, "format": q("@")}, {"value": "Prop.Number", "type": 0, "format": q("@")},
              {"value": "Width/(1000 mm)*(Height/(1000 mm))", "type": 2, "format": q('0.00 "m²"')}])
    m.sections[-1] = m.sections[-1].rstrip("\n") + "\n     Value.us = Width/(12 in)*(Height/(12 in))\n     Format.us = \"0.0 \"\"ft²\"\"\"\n"
    m.connections([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")])
    m.geom(rect("0", "0", "Width", "Height"))
    return m


def boundary():
    m = real("boundary", "Boundary", kw("Grenze", "Boundary", "Límite", "Confine", "Limite"),
             kw("Gestrichelte Grenze eines Bereichs (Abteilung, Zone) in echter Größe; der Name oben links.",
                "Dashed boundary of an area (department, zone) in real size; the name at the top left.",
                "Límite discontinuo de una zona en tamaño real; el nombre arriba a la izquierda.",
                "Confine tratteggiato di un'area in scala reale; il nome in alto a sinistra.",
                "Limite en tirets d'une zone en taille réelle ; le nom en haut à gauche."),
             more(kw("Grenze, Bereich, Zone, Abteilung", "boundary, area, zone, department", "límite, zona", "confine, area, zona", "limite, zone"), RS_KW),
             "Grenze (SH-200): Rechteck ohne Füllung, gestrichelt (Muster 2), der Name als Text oben links innen.", 8000, 5000, joint=False,
             text=kw("Bereich", "Area", "Zona", "Area", "Zone"))
    m.cells(LinePattern="2", FillPattern="0", TxtPinX="0 mm", TxtPinY="Height", TxtWidth=("40 mm*User.S", "1.6 in*User.S"),
            TxtHeight=("6 mm*User.S", "0.24 in*User.S"), TxtLocPinX="0 mm", TxtLocPinY="TxtHeight", VerticalAlign="0")
    m.paras([{"HorzAlign": "0"}])
    m.connections([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")])
    m.geom(rect("0", "0", "Width", "Height"), nofill=True)
    return m


def asset():
    m = paper("asset", "Asset", kw("Posten", "Asset", "Activo", "Bene", "Bien"),
              kw("Inventarposten: Etikett mit Inventarnummer; Beschreibung, Besitzer und Raum in den Shape-Daten.",
                 "Inventory asset: a tag with the asset number; description, owner and room in the shape data.",
                 "Bien inventariado: etiqueta con número; descripción, responsable y sala en los datos.",
                 "Bene inventariato: etichetta con numero; descrizione, assegnatario e locale nei dati.",
                 "Bien inventorié : étiquette avec numéro ; description, détenteur et pièce dans les données."),
              more(kw("Posten, Inventar, Inventarnummer, Etikett, Anlage", "asset, inventory, asset number, tag", "activo, inventario, etiqueta",
                      "bene, inventario, etichetta", "bien, inventaire, étiquette"), RS_KW),
              "Posten (SH-200): Etikett (Fünfeck mit Loch) in Papiergröße, die Inventarnummer als Text darin.", w=14, h=6,
              text=kw("{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}"),
              points=[("0", "Height*0.5"), ("Width*0.5", "Height*0.5")])
    m.cells(FillForegnd=LIGHT, FillBkgnd=LIGHT, TxtPinX="Width*0.58", TxtPinY="Height*0.5", TxtWidth="Width*0.8", TxtHeight="Height",
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", LeftMargin="0 pt", RightMargin="0 pt", TopMargin="0 pt", BottomMargin="0 pt")
    m.chars([{"Size": "7 pt"}])
    add_user(m, [("msvShapeCategories", q("Asset"), None, "Inventarbericht (legend.rs, lists)")])
    props(m, [prop("AssetNo", 0, kw("Inventarnummer", "Asset number", "N.º de inventario", "N. inventario", "N° d'inventaire"),
                   kw("Nummer des Postens", "Number of the asset", "Número del bien", "Numero del bene", "Numéro du bien"), value=q("INV-0001")),
              prop("Description", 0, kw("Beschreibung", "Description", "Descripción", "Descrizione", "Description"),
                   kw("Was der Posten ist", "What the asset is", "Qué es el bien", "Che cos'è il bene", "Ce qu'est le bien"), value=q("")),
              prop("Owner", 0, kw("Besitzer", "Owner", "Responsable", "Assegnatario", "Détenteur"),
                   kw("Wer den Posten nutzt", "Who uses the asset", "Quién usa el bien", "Chi usa il bene", "Qui utilise le bien"), value=q(""))])
    m.fields([{"value": "Prop.AssetNo", "type": 0, "format": q("@")}])
    m.geom(P([(0.0, 0.5), (0.16, 0.0), (1.0, 0.0), (1.0, 1.0), (0.16, 1.0)], [[(0.08, 0.42), (0.13, 0.42), (0.13, 0.58), (0.08, 0.58)]]),
           comment="Etikett mit Loch (hell gefüllt, Linie aus dem Design)")
    return m


def person():
    m = paper("person", "Person", kw("Person", "Person", "Persona", "Persona", "Personne"),
              kw("Person mit Zuordnung (Name, Abteilung, Telefon in den Shape-Daten); der Name unter dem Symbol.",
                 "Person with assignment (name, department, phone in the shape data); the name under the symbol.",
                 "Persona con asignación (nombre, departamento, teléfono en los datos).",
                 "Persona con assegnazione (nome, reparto, telefono nei dati).",
                 "Personne avec affectation (nom, service, téléphone dans les données)."),
              more(kw("Person, Mitarbeiter, Belegung, Arbeitsplatz", "person, employee, occupant, workplace", "persona, empleado, ocupante",
                      "persona, dipendente, occupante", "personne, employé, occupant"), RS_KW),
              "Person (SH-200): Kopf und Schultern (gefüllt, mit Fuge) in Papiergröße, der Name als Feld darunter.", w=8, h=8,
              text=kw("{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}"), points=[("Width*0.5", "Height*0.5")])
    symbol_text_below(m)
    add_user(m, [("msvShapeCategories", q("Person"), None, "Umzugsliste (legend.rs, lists)")])
    props(m, [prop("Name", 0, kw("Name", "Name", "Nombre", "Nome", "Nom"), kw("Name der Person", "Name of the person", "Nombre de la persona",
                                                                              "Nome della persona", "Nom de la personne"), value=q("N. N.")),
              prop("Department", 0, kw("Abteilung", "Department", "Departamento", "Reparto", "Service"),
                   kw("Abteilung der Person", "Department of the person", "Departamento", "Reparto", "Service"), value=q("")),
              prop("Phone", 0, kw("Telefon", "Phone", "Teléfono", "Telefono", "Téléphone"),
                   kw("Telefonnummer", "Phone number", "Número de teléfono", "Numero di telefono", "Numéro de téléphone"), value=q(""))])
    m.fields([{"value": "Prop.Name", "type": 0, "format": q("@")}])
    m.geom(C(0.5, 0.72, 0.2), comment="Kopf")
    m.geom(P([(0.1, 0.0), (0.9, 0.0), (0.9, 0.3), (0.72, 0.46), (0.28, 0.46), (0.1, 0.3)]), comment="Schultern")
    return m


def report(file, name_u, names, kind, what, comment):
    m = paper(file, name_u, names, {l: f"{names[l]}: {what[l]}" for l in LANGS},
              more(kw(f"{names['de']}, Bericht, Liste", f"{names['en']}, report, list", f"{names['es']}, informe, lista",
                      f"{names['it']}, rapporto, elenco", f"{names['fr']}, rapport, liste"), RS_KW),
              comment, w=60, h=20, text=names, points=[("0", "Height"), ("Width", "Height")])
    m.cells(QuickStyleFillMatrix="1", QuickStyleFillColor="100", FillForegnd="THEMEGUARD(MSOTINT(THEMEVAL(QuickStyleFillColor),85))",
            FillBkgnd="FillForegnd", TxtHeight="Height", TxtWidth="Width*0.9", TxtPinX="Width*0.5", TxtPinY="Height*0.5",
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", TopMargin=PL(1.5), LeftMargin=PL(2), RightMargin=PL(2),
            BottomMargin="0 pt", VerticalAlign="0")
    add_user(m, [("msvShapeCategories", q("Report"), None, None), ("JFD_List", q(kind), None, "die App füllt die Liste (legend.rs, lists)")])
    m.chars([{"Size": "8 pt"}])
    m.paras([{"HorzAlign": "0"}])
    m.geom(rect("0", "0", "Width", "Height"))
    return m


def room_report():
    return report("room_report", "Room report", kw("Raumbericht", "Room report", "Informe de espacios", "Rapporto locali", "Rapport des pièces"), "Room",
                  kw("Liste aller Räume der Seite mit Name, Nummer und Fläche; JFDiagrammer füllt sie beim Ablegen und Ändern.",
                     "a list of all rooms on the page with name, number and area; JFDiagrammer fills it when shapes are dropped or changed.",
                     "lista de todas las salas de la página; JFDiagrammer la rellena.", "elenco di tutti i locali della pagina; JFDiagrammer lo compila.",
                     "liste de toutes les pièces de la page ; JFDiagrammer la remplit."),
                  "Raumbericht (SH-200): Textfeld, das die App aus den Räumen (msvShapeCategories Room) der Seite füllt, eine Zeile je\n"
                  "Raum mit seinem Text (Name, Nummer, Fläche); Visio zeigt den zuletzt geschriebenen Text.")


SYMBOLS = [room(), boundary(), asset(), person(), room_report()]

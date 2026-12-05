#!/usr/bin/env python3
# make_bp_templates.py -- (JD36) writes the templates of the business process stencils: audit (Auditdiagramm,
# VL-33 with the EPC diagram), fault_tree (Fehlerstrukturanalyse, VL-34), itil (ITIL-Diagramm, VL-35),
# six_sigma and tqm (Six Sigma, House of Quality, TQM, VL-36) and value_stream (Wertstromdiagramm, VL-37),
# each template.txt and its starters.  Deterministic; run it after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/templates/make_bp_templates.py
#
# Why a generator: the starters are small diagrams whose coordinates are written once here, metric in mm
# and the US starter the same drawing in inches, scaled to fit Letter and Tabloid (make_plan_templates.US).
# Pages: A4 landscape (US Letter), the value stream A3 landscape (US Tabloid); text 8 pt like the flowchart.

import os

from make_plan_templates import Starter, L5, length, LANGS

HERE = os.path.dirname(os.path.abspath(__file__))
GEN = "# Erzeugt von templates/make_bp_templates.py (JD36) -- nicht von Hand ändern.\n"

PAGE_A4 = """[PageSheet]
PrintPageOrientation = 2

[Style Normal]
Char.Size = 8 pt
"""

PAGE_A3 = """[PageSheet]
PageWidth = 420 mm
PageHeight = 297 mm
PageWidth.us = 17 in
PageHeight.us = 11 in
PrintPageOrientation = 2

[Style Normal]
Char.Size = 8 pt
"""

# fault trees run from top to bottom: the links routed like an organization chart (Visio's
# visLORouteOrgChartNS, as the template orgchart)
PAGE_TREE = PAGE_A4.replace("PrintPageOrientation = 2\n", "PrintPageOrientation = 2\n# Bäume von oben nach unten (Visios visLORouteOrgChartNS)\nRouteStyle = 3\n")


def template(folder, name_u, names, descs, order, stencils, active, starters, page, comment, rules=None, default=None):
    s = GEN + "".join(f"# {l}\n" for l in comment.strip().splitlines())
    s += f"template: {name_u}\nfile: {folder}\n"
    s += "".join(f"name.{l}: {names[l]}\n" for l in LANGS)
    s += "".join(f"description.{l}: {descs[l]}\n" for l in LANGS)
    s += f"category: business\norder: {order}\nstencils: {', '.join(stencils)}\nactive: {active}\n"
    if rules:
        s += f"rules: {rules}\n"
    if starters:
        s += f"starters: {', '.join(starters)}\n"
    if default:
        s += f"default: {default}\n"
    return s + "\n" + page


class St(Starter):
    """a starter with the shorthands of these diagrams"""

    def __init__(self, name_u, names, descs, comment):
        super().__init__(name_u, names, descs, comment)
        self.head = self.head.replace("# Erzeugt von templates/make_plan_templates.py (JD31) -- nicht von Hand ändern.\n", GEN)

    def put(self, key, stencil, master, p, text=None, size=None, more=()):
        cells = []
        if size:
            cells.append(length("Width", size[0]) + "; " + length("Height", size[1]))
        if text:
            cells += [f'Text.{l} = "{text[l]}"' for l in LANGS]
        self.at(key, stencil, master, p, *cells, *more)

    def flow(self, key, a, b, text=None):
        cells = [f'From = "{a}"; To = "{b}"']
        if text:
            cells += [f'Text.{l} = "{text[l]}"' for l in LANGS]
        self.row(key, *cells)

    def link(self, key, stencil, master, a, b):
        self.row(key, f'Stencil = "{stencil}"; Master = "{master}"; From = "{a}"; To = "{b}"')

    def tip(self, p, w, h, text):
        self.row("tip", 'Stencil = "callouts"; Master = "Tip"; Tip = TRUE', length("PinX", p[0]) + "; " + length("PinY", p[1]),
                 length("Width", w) + "; " + length("Height", h), *[f'Text.{l} = "{text[l]}"' for l in LANGS])


YES = L5("ja", "yes", "sí", "sì", "oui")
NO = L5("nein", "no", "no", "no", "non")


def write(folder, files):
    d = os.path.join(HERE, folder)
    os.makedirs(d, exist_ok=True)
    for name, text in files.items():
        with open(os.path.join(d, name), "w", encoding="utf-8", newline="\n") as fh:
            fh.write(text)


# ------------------------------------------------------------------------------- audit (VL-33)

def audit_starter():
    st = St("sample", L5("Beispiel: Rechnungsprüfung", "Sample: Invoice audit", "Ejemplo: revisión de facturas",
                         "Esempio: verifica delle fatture", "Exemple : contrôle des factures"),
            L5("Ein kleiner Prüfablauf mit Prüfmarken, Abgleich, Ablage, Titelblock und Notiz, zum Abwandeln.",
               "A small audit flow with audit marks, comparison, filing, title block and note, to adapt.",
               "Un pequeño flujo de auditoría con marcas, comparación, archivo, bloque de título y nota, para adaptar.",
               "Un piccolo flusso di revisione con segni, confronto, archiviazione, riquadro del titolo e nota, da adattare.",
               "Un petit flux d'audit avec marques, comparaison, classement, cartouche et note, à adapter."),
            "Startdiagramm „Beispiel: Rechnungsprüfung“ (VL-33, Auditdiagramm): Eingangsrechnungen von der Erfassung bis zur\n"
            "Ablage, mit Prüfmarken (geprüft, Hinweis), einem Prüfschritt und einem Abgleich; die Flüsse sind dynamische Verbinder.")
    a = "audit"
    st.put("ev", a, "Event", (40, 170), L5("Rechnung geht ein", "Invoice arrives", "Llega la factura", "Arriva la fattura", "Facture reçue"))
    st.put("s1", a, "Marked document", (40, 135), L5("Rechnung erfassen", "Record invoice", "Registrar factura", "Registrare la fattura",
                                                     "Saisir la facture"))
    st.put("d1", a, "Decision", (40, 95), L5("Bestellung vorhanden?", "Purchase order?", "¿Hay pedido?", "Ordine presente?", "Commande existante ?"))
    st.put("s2", a, "Marked process", (100, 95), L5("Mit Bestellung abgleichen", "Match with order", "Cotejar con el pedido",
                                                    "Confrontare con l'ordine", "Rapprocher de la commande"))
    st.put("cmp", a, "Comparison 1", (130, 128), L5("Abgleich", "Match", "Cotejo", "Confronto", "Rapprochement"))
    st.put("s3", a, "Process", (160, 95), L5("Zahlung freigeben", "Approve payment", "Autorizar pago", "Autorizzare il pagamento",
                                             "Autoriser le paiement"), more=['Actions = "Mark3"'])
    st.put("db", a, "Database", (160, 55), L5("ERP", "ERP", "ERP", "ERP", "ERP"))
    st.put("f", a, "File", (220, 95), L5("Ablage", "File", "Archivo", "Archivio", "Classement"))
    st.put("ck", a, "Audit check 1", (40, 55), L5("Klärung", "Clarify", "Aclarar", "Chiarire", "Clarifier"))
    st.put("xr", a, "Cross-reference", (90, 55), L5("B-12", "B-12", "B-12", "B-12", "B-12"))
    st.put("end", a, "Terminator", (220, 55), L5("Ende", "End", "Fin", "Fine", "Fin"))
    st.put("tb", a, "Title block", (245, 183), size=(80, 30))
    st.put("note", a, "Note", (250, 138), L5("Stichprobe: jede zehnte Rechnung über 5 000 €", "Sample: every tenth invoice above 5,000 €",
                                             "Muestra: una de cada diez facturas de más de 5000 €", "Campione: una fattura su dieci oltre 5.000 €",
                                             "Échantillon : une facture sur dix au-delà de 5 000 €"), size=(60, 26))
    st.flow("c1", "ev", "s1")
    st.flow("c2", "s1", "d1")
    st.flow("c3", "d1", "s2", YES)
    st.flow("c4", "d1", "ck", NO)
    st.flow("c5", "s2", "s3")
    st.flow("c6", "s3", "f")
    st.flow("c7", "s3", "db")
    st.flow("c8", "f", "end")
    st.flow("c9", "s2", "cmp")
    st.flow("c10", "ck", "xr")
    st.tip((150, 22), 110, 14, L5("Tipp: Die Prüfmarke eines Shapes wählen Sie per Rechtsklick › Prüfmarke. Diesen Hinweis können Sie löschen.",
                                 "Tip: Choose a shape's audit mark with a right-click › Audit mark. You can delete this note.",
                                 "Consejo: elija la marca de auditoría con clic derecho › Marca de auditoría. Puede borrar esta nota.",
                                 "Suggerimento: scegli il segno con il tasto destro › Segno di revisione. Puoi eliminare questa nota.",
                                 "Astuce : choisissez la marque d'audit par clic droit › Marque d'audit. Vous pouvez supprimer cette note."))
    return st


# ------------------------------------------------------------------------------- fault tree (VL-34)

def fault_tree_starter():
    st = St("sample", L5("Beispiel: Pumpe fördert nicht", "Sample: Pump does not deliver", "Ejemplo: la bomba no impulsa",
                         "Esempio: la pompa non eroga", "Exemple : la pompe ne débite pas"),
            L5("Ein kleiner Fehlerbaum nach IEC 61025 mit UND-, ODER-, k-aus-n- und Sperrgatter, zum Abwandeln.",
               "A small fault tree after IEC 61025 with AND, OR, voting and inhibit gates, to adapt.",
               "Un pequeño árbol de fallos según IEC 61025 con puertas Y, O, k de n y de inhibición, para adaptar.",
               "Un piccolo albero dei guasti secondo IEC 61025 con porte AND, OR, k su n e di inibizione, da adattare.",
               "Un petit arbre de défaillance selon la CEI 61025 avec portes ET, OU, k parmi n et d'inhibition, à adapter."),
            "Startdiagramm „Beispiel: Pumpe fördert nicht“ (VL-34): Hauptereignis, ODER-Gatter, zwei Zwischenereignisse mit UND und\n"
            "k-aus-n (2 von 3), ein Übertrag und ein Sperrgatter mit Bedingung; die Verbindungen sind Verbinder der Schablone.")
    f = "fault_tree"
    st.put("top", f, "Event", (148, 180), L5("Pumpe fördert nicht", "Pump does not deliver", "La bomba no impulsa", "La pompa non eroga",
                                             "La pompe ne débite pas"))
    st.put("g1", f, "OR gate", (148, 158), L5("G1", "G1", "G1", "G1", "G1"))
    st.put("e1", f, "Event", (80, 130), L5("Keine Energie", "No power", "Sin energía", "Nessuna energia", "Pas d'énergie"))
    st.put("e2", f, "Event", (148, 130), L5("Pumpe defekt", "Pump faulty", "Bomba averiada", "Pompa guasta", "Pompe défaillante"))
    st.put("e3", f, "Event", (216, 130), L5("Leitung blockiert", "Line blocked", "Tubería bloqueada", "Tubazione bloccata", "Conduite bloquée"))
    st.put("g2", f, "AND gate", (80, 108), L5("G2", "G2", "G2", "G2", "G2"))
    st.put("g3", f, "Voting gate", (148, 108), L5("G3", "G3", "G3", "G3", "G3"), more=["Prop.K = 2; Prop.N = 3"])
    st.put("g4", f, "Inhibit gate", (216, 108), L5("G4", "G4", "G4", "G4", "G4"))
    st.put("b1", f, "Basic event", (60, 78), L5("Netz fällt aus", "Mains failure", "Fallo de red", "Mancanza rete", "Panne secteur"))
    st.put("b2", f, "House event", (100, 78), L5("Notstrom in Wartung", "Backup in service", "Respaldo en mantenimiento",
                                                 "Riserva in manutenzione", "Secours en maintenance"))
    st.put("b3", f, "Basic event", (128, 78), L5("Lager 1", "Bearing 1", "Cojinete 1", "Cuscinetto 1", "Palier 1"))
    st.put("b4", f, "Basic event", (148, 78), L5("Lager 2", "Bearing 2", "Cojinete 2", "Cuscinetto 2", "Palier 2"))
    st.put("b5", f, "Undeveloped event", (170, 78), L5("Dichtung", "Seal", "Junta", "Guarnizione", "Joint"))
    st.put("b6", f, "Basic event", (216, 78), L5("Ventil zu", "Valve closed", "Válvula cerrada", "Valvola chiusa", "Vanne fermée"))
    st.put("ce", f, "Conditional event", (256, 108), L5("länger als 5 min", "longer than 5 min", "más de 5 min", "oltre 5 min", "plus de 5 min"))
    st.put("t1", f, "Transfer in", (262, 130), L5("T1", "T1", "T1", "T1", "T1"))
    lk = "Fault tree link"
    st.link("l1", f, lk, "top", "g1")
    for k, e in enumerate(("e1", "e2", "e3"), 2):
        st.link(f"l{k}", f, lk, "g1", e)
    st.link("l5", f, lk, "e1", "g2")
    st.link("l6", f, lk, "e2", "g3")
    st.link("l7", f, lk, "e3", "g4")
    for k, b in enumerate(("b1", "b2"), 8):
        st.link(f"l{k}", f, lk, "g2", b)
    for k, b in enumerate(("b3", "b4", "b5"), 10):
        st.link(f"l{k}", f, lk, "g3", b)
    st.link("l13", f, lk, "g4", "b6")
    st.link("l14", f, lk, "g4", "ce")
    st.link("l15", f, lk, "e3", "t1")
    st.tip((60, 180), 70, 20, L5("Tipp: Die Form der Gatter (Fehlerbaum oder IEC 60617-12) wählen Sie per Rechtsklick › Form. Diesen Hinweis "
                                 "können Sie löschen.",
                                 "Tip: Choose the form of a gate (fault tree or IEC 60617-12) with a right-click › Form. You can delete this note.",
                                 "Consejo: elija la forma de una puerta (árbol de fallos o IEC 60617-12) con clic derecho › Forma. Puede borrar "
                                 "esta nota.",
                                 "Suggerimento: scegli la forma di una porta (albero dei guasti o IEC 60617-12) con il tasto destro › Forma. "
                                 "Puoi eliminare questa nota.",
                                 "Astuce : choisissez la forme d'une porte (arbre de défaillance ou CEI 60617-12) par clic droit › Forme. "
                                 "Vous pouvez supprimer cette note."))
    return st


# ------------------------------------------------------------------------------- ITIL (VL-35)

def itil_starter():
    st = St("sample", L5("Beispiel: Störung bearbeiten", "Sample: Handle an incident", "Ejemplo: gestionar un incidente",
                         "Esempio: gestire un incidente", "Exemple : traiter un incident"),
            L5("Ein Vorfall vom Anwender über den Servicedesk bis zur Änderung, mit Wissensdatenbank, CMDB und Änderungsbeirat.",
               "An incident from the user through the service desk to a change, with knowledge base, CMDB and change advisory board.",
               "Un incidente del usuario al centro de servicio hasta un cambio, con base de conocimientos, CMDB y comité de cambios.",
               "Un incidente dall'utente al service desk fino a una modifica, con knowledge base, CMDB e comitato delle modifiche.",
               "Un incident de l'utilisateur au centre de services jusqu'au changement, avec base de connaissances, CMDB et CAB."),
            "Startdiagramm „Beispiel: Störung bearbeiten“ (VL-35): Anwender, Servicedesk, Vorfall, Wissensdatenbank und CMDB,\n"
            "Änderungsantrag, Gremium, Abteilung und Lieferant; die Flüsse sind dynamische Verbinder mit Text.")
    i = "itil"
    st.put("user", i, "Person", (35, 150), L5("Anwender", "User", "Usuario", "Utente", "Utilisateur"))
    st.put("desk", i, "Service desk", (90, 150), L5("Servicedesk", "Service desk", "Centro de servicio", "Service desk", "Centre de services"))
    st.put("inc", i, "Incident", (145, 150), L5("Störung", "Incident", "Incidente", "Incidente", "Incident"))
    st.put("kb", i, "Knowledge base", (145, 95), L5("Bekannte Fehler", "Known errors", "Errores conocidos", "Errori noti", "Erreurs connues"))
    st.put("cmdb", i, "Configuration management database", (90, 95), L5("CMDB", "CMDB", "CMDB", "CMDB", "CMDB"))
    st.put("rfc", i, "Change request", (200, 150), L5("Änderungsantrag", "Change request", "Solicitud de cambio", "Richiesta di modifica",
                                                      "Demande de changement"))
    st.put("cab", i, "Committee", (255, 150), L5("Änderungsbeirat", "Change advisory board", "Comité de cambios", "Comitato modifiche",
                                                 "Comité des changements"))
    st.put("ops", i, "Department", (255, 95), L5("IT-Betrieb", "IT operations", "Operaciones de TI", "Operazioni IT", "Exploitation"))
    st.put("sup", i, "Supplier", (200, 95), L5("Lieferant", "Supplier", "Proveedor", "Fornitore", "Fournisseur"))
    st.flow("c1", "user", "desk", L5("meldet", "reports", "notifica", "segnala", "signale"))
    st.flow("c2", "desk", "inc", L5("erfasst", "records", "registra", "registra", "enregistre"))
    st.flow("c3", "inc", "kb", L5("sucht", "looks up", "busca", "cerca", "cherche"))
    st.flow("c4", "inc", "cmdb")
    st.flow("c5", "inc", "rfc", L5("Ursache", "root cause", "causa", "causa", "cause"))
    st.flow("c6", "rfc", "cab", L5("prüft", "reviews", "revisa", "esamina", "examine"))
    st.flow("c7", "cab", "ops", L5("genehmigt", "approves", "aprueba", "approva", "approuve"))
    st.flow("c8", "ops", "sup")
    st.tip((230, 40), 80, 20, L5("Tipp: Verbinden Sie die Symbole mit dem Verbinder-Werkzeug; der Text steht am Fluss. Diesen Hinweis können "
                                 "Sie löschen.",
                                 "Tip: Join the symbols with the connector tool; the text goes on the flow. You can delete this note.",
                                 "Consejo: una los símbolos con la herramienta conector; el texto va en el flujo. Puede borrar esta nota.",
                                 "Suggerimento: collega i simboli con lo strumento connettore; il testo va sul flusso. Puoi eliminare questa nota.",
                                 "Astuce : reliez les symboles avec l'outil connecteur ; le texte se place sur le flux. Vous pouvez supprimer "
                                 "cette note."))
    return st


# ------------------------------------------------------------------------------- Six Sigma and TQM (VL-36)

def hoq_starter():
    st = St("house", L5("House of Quality", "House of Quality", "Casa de la calidad", "Casa della qualità", "Maison de la qualité"),
            L5("Ein Qualitätshaus mit fünf Anforderungen und fünf Merkmalen, Dach, Zielwerten und Bedeutung; die Texte tippen Sie in die Zellen.",
               "A house of quality with five requirements and five features, roof, targets and importance; type the texts into the cells.",
               "Una casa de la calidad con cinco requisitos y cinco características, tejado, objetivos e importancia.",
               "Una casa della qualità con cinque requisiti e cinque caratteristiche, tetto, obiettivi e importanza.",
               "Une maison de la qualité avec cinq exigences et cinq caractéristiques, toit, cibles et importance."),
            "Startdiagramm „House of Quality“ (VL-36): das vollständige Qualitätshaus, 5 x 5, Zellen 12 x 9 mm, mit einigen\n"
            "Bewertungen und Korrelationen als Beispiel.")
    q = "house_of_quality"
    # the house: 40 + 10 + 5 x 12 = 110 wide, 2 x 8 + 5 x 9 + 28 + 30 = 119 high, its pin at (148, 100)
    cx, cy, w, h = 148, 100, 110, 119
    st.put("hoq", q, "House of Quality", (cx, cy), size=(w, h))
    x0, cw, rh = cx - w / 2 + 50, 12, 9
    ym = cy - h / 2 + 16 + 5 * rh
    for k, (i, j, kind) in enumerate([(1, 1, 0), (2, 2, 0), (2, 1, 1), (3, 3, 0), (4, 4, 0), (4, 1, 2), (5, 5, 0), (5, 2, 1)]):
        st.put(f"r{k}", q, "Rating", (x0 + (j - 0.5) * cw, ym - (i - 0.5) * rh), more=[f'Actions = "Rating{kind}"'])
    yb = ym + 28
    for k, (a, b, kind) in enumerate([(1, 2, 2), (1, 3, 1), (2, 4, 3), (3, 5, 1)]):
        st.put(f"k{k}", q, "Correlation", (x0 + (a + b - 1) * 0.5 * cw, yb + (b - a) * 0.5 * cw), more=[f'Actions = "Correlation{kind}"'])
    st.tip((250, 40), 70, 24, L5("Tipp: Zeilen und Spalten stellen Sie in den Shape-Daten ein; einen Text ändern Sie nach einem zweiten Klick "
                                 "in die Zelle. Diesen Hinweis können Sie löschen.",
                                 "Tip: Set rows and columns in the shape data; to change a text, click the cell a second time. You can delete "
                                 "this note.",
                                 "Consejo: defina filas y columnas en los datos de la forma; para cambiar un texto, haga un segundo clic en la "
                                 "celda. Puede borrar esta nota.",
                                 "Suggerimento: imposta righe e colonne nei dati della forma; per cambiare un testo, fai un secondo clic sulla "
                                 "cella. Puoi eliminare questa nota.",
                                 "Astuce : réglez lignes et colonnes dans les données de la forme ; pour changer un texte, cliquez une seconde "
                                 "fois dans la cellule. Vous pouvez supprimer cette note."))
    return st


def dmaic_starter():
    st = St("dmaic", L5("Beispiel: DMAIC", "Sample: DMAIC", "Ejemplo: DMAIC", "Esempio: DMAIC", "Exemple : DMAIC"),
            L5("Der Six-Sigma-Zyklus Definieren, Messen, Analysieren, Verbessern, Steuern als Flussdiagramm.",
               "The Six Sigma cycle define, measure, analyze, improve, control as a flowchart.",
               "El ciclo Six Sigma definir, medir, analizar, mejorar, controlar como diagrama de flujo.",
               "Il ciclo Six Sigma definire, misurare, analizzare, migliorare, controllare come diagramma di flusso.",
               "Le cycle Six Sigma définir, mesurer, analyser, améliorer, contrôler sous forme d'organigramme."),
            "Startdiagramm „Beispiel: DMAIC“ (VL-36): die fünf Phasen als Prozesse mit einer Entscheidung, Shapes der Six-Sigma-\n"
            "Flussdiagramm-Schablone (Kopien des Standardflussdiagramms).")
    s = "six_sigma_flow"
    phases = [L5("Definieren", "Define", "Definir", "Definire", "Définir"), L5("Messen", "Measure", "Medir", "Misurare", "Mesurer"),
              L5("Analysieren", "Analyze", "Analizar", "Analizzare", "Analyser"), L5("Verbessern", "Improve", "Mejorar", "Migliorare", "Améliorer"),
              L5("Steuern", "Control", "Controlar", "Controllare", "Contrôler")]
    st.put("start", s, "Start/End", (30, 150), L5("Projekt", "Project", "Proyecto", "Progetto", "Projet"))
    for k, t in enumerate(phases):
        st.put(f"p{k}", s, "Process", (75 + 45 * k, 150), t)
    st.put("ok", s, "Decision", (255, 110), L5("Ziel erreicht?", "Goal reached?", "¿Objetivo logrado?", "Obiettivo raggiunto?", "Objectif atteint ?"))
    st.put("end", s, "Start/End", (255, 70), L5("Abschluss", "Close", "Cierre", "Chiusura", "Clôture"))
    st.flow("c0", "start", "p0")
    for k in range(4):
        st.flow(f"c{k + 1}", f"p{k}", f"p{k + 1}")
    st.flow("c5", "p4", "ok")
    st.flow("c6", "ok", "end", YES)
    st.flow("c7", "ok", "p2", NO)
    st.tip((90, 70), 90, 18, L5("Tipp: Die Shapes sind die des Standardflussdiagramms; ein House of Quality finden Sie in der Schablone daneben. "
                                "Diesen Hinweis können Sie löschen.",
                                "Tip: The shapes are those of the basic flowchart; a house of quality is in the stencil next to it. You can "
                                "delete this note.",
                                "Consejo: las formas son las del diagrama de flujo básico; la casa de la calidad está en la plantilla de al "
                                "lado. Puede borrar esta nota.",
                                "Suggerimento: le forme sono quelle del diagramma di flusso di base; la casa della qualità è nello stencil "
                                "accanto. Puoi eliminare questa nota.",
                                "Astuce : les formes sont celles de l'organigramme de base ; la maison de la qualité est dans le gabarit "
                                "voisin. Vous pouvez supprimer cette note."))
    return st


def tqm_starter():
    st = St("sample", L5("Beispiel: Wareneingang", "Sample: Goods receipt", "Ejemplo: recepción de mercancías", "Esempio: ricevimento merci",
                         "Exemple : réception des marchandises"),
            L5("Ein Arbeitsablauf mit den ASME-Symbolen: Lager, Transport, Prüfung, Vorgang und Verzögerung.",
               "A work flow with the ASME symbols: storage, transport, inspection, operation and delay.",
               "Un flujo de trabajo con los símbolos ASME: almacén, transporte, inspección, operación y demora.",
               "Un flusso di lavoro con i simboli ASME: magazzino, trasporto, ispezione, operazione e attesa.",
               "Un flux de travail avec les symboles ASME : stockage, transport, contrôle, opération et attente."),
            "Startdiagramm „Beispiel: Wareneingang“ (VL-36, TQM): eine Kette der ASME-Arbeitsablaufsymbole von links nach rechts.")
    t = "tqm"
    steps = [("Storage", L5("Rampe", "Dock", "Muelle", "Banchina", "Quai")), ("Transport", L5("zum Prüfplatz", "to inspection", "a inspección",
                                                                                              "al controllo", "vers le contrôle")),
             ("Inspection", L5("Menge prüfen", "Check quantity", "Comprobar cantidad", "Controllare quantità", "Contrôler quantité")),
             ("Operation", L5("Etikettieren", "Label", "Etiquetar", "Etichettare", "Étiqueter")),
             ("Delay", L5("Freigabe abwarten", "Await release", "Esperar liberación", "Attendere rilascio", "Attendre libération")),
             ("Operation/inspection", L5("Einlagern und buchen", "Store and book", "Almacenar y registrar", "Immagazzinare e registrare",
                                         "Stocker et enregistrer")),
             ("Storage", L5("Lager", "Store", "Almacén", "Magazzino", "Magasin"))]
    for k, (m, text) in enumerate(steps):
        st.put(f"s{k}", t, m, (30 + 38 * k, 120), text)
    for k in range(len(steps) - 1):
        st.flow(f"c{k}", f"s{k}", f"s{k + 1}")
    st.tip((150, 70), 100, 18, L5("Tipp: Kreis Vorgang, Quadrat Prüfung, Pfeil Transport, D Verzögerung, Dreieck Lager (ASME). Diesen Hinweis "
                                  "können Sie löschen.",
                                  "Tip: circle operation, square inspection, arrow transport, D delay, triangle storage (ASME). You can delete "
                                  "this note.",
                                  "Consejo: círculo operación, cuadrado inspección, flecha transporte, D demora, triángulo almacén (ASME). "
                                  "Puede borrar esta nota.",
                                  "Suggerimento: cerchio operazione, quadrato ispezione, freccia trasporto, D attesa, triangolo magazzino "
                                  "(ASME). Puoi eliminare questa nota.",
                                  "Astuce : cercle opération, carré contrôle, flèche transport, D attente, triangle stockage (ASME). Vous "
                                  "pouvez supprimer cette note."))
    return st


# ------------------------------------------------------------------------------- value stream (VL-37)

def value_stream_starter():
    st = St("sample", L5("Beispiel: Ist-Zustand", "Sample: Current state", "Ejemplo: estado actual", "Esempio: stato attuale",
                         "Exemple : état actuel"),
            L5("Ein Wertstrom mit Lieferant, drei Prozessen, Beständen, Informationsfluss, Kunde und Zeitlinie, zum Abwandeln.",
               "A value stream with supplier, three processes, inventories, information flow, customer and timeline, to adapt.",
               "Un flujo de valor con proveedor, tres procesos, inventarios, información, cliente y línea de tiempo, para adaptar.",
               "Un flusso del valore con fornitore, tre processi, scorte, informazioni, cliente e linea temporale, da adattare.",
               "Une chaîne de valeur avec fournisseur, trois processus, stocks, flux d'information, client et ligne de temps, à adapter."),
            "Startdiagramm „Beispiel: Ist-Zustand“ (VL-37): Lieferant und Kunde, Produktionssteuerung mit elektronischer und\n"
            "manueller Information, drei Prozesse mit Datenkästen, Bestände, Schiebepfeile, Lieferungen und die Zeitlinie (A3).")
    v = "value_stream"
    st.put("sup", v, "Customer/supplier", (40, 245), L5("Lieferant", "Supplier", "Proveedor", "Fornitore", "Fournisseur"))
    st.put("ctl", v, "Production control", (200, 255), L5("Produktionsplanung", "Production control", "Control de producción",
                                                           "Controllo produzione", "Contrôle de production"))
    st.put("cus", v, "Customer/supplier", (385, 245), L5("Kunde", "Customer", "Cliente", "Cliente", "Client"))
    st.line("i1", v, "Electronic information", (178, 255), (58, 255))
    st.line("i2", v, "Electronic information", (368, 255), (222, 255))
    st.line("a1", v, "Shipment arrow", (40, 233), (40, 180))
    st.line("a2", v, "Shipment arrow", (385, 180), (385, 233))
    st.put("t1", v, "Truck shipment", (64, 208), L5("2 × Woche", "2 × week", "2 × semana", "2 × settimana", "2 × semaine"))
    st.put("t2", v, "Truck shipment", (361, 208), L5("1 × täglich", "1 × daily", "1 × al día", "1 × al giorno", "1 × par jour"))
    names = [L5("Stanzen", "Stamping", "Estampado", "Tranciatura", "Emboutissage"),
             L5("Schweißen", "Welding", "Soldadura", "Saldatura", "Soudage"),
             L5("Montage", "Assembly", "Montaje", "Montaggio", "Montage")]
    data = [(39, 60, 85), (46, 10, 100), (62, 0, 100)]
    for i, name in enumerate(names):
        x = 95 + 100 * i
        st.put(f"p{i}", v, "Process", (x, 160), name, more=[f"Prop.Operators = {i + 1}"])
        ct, co, up = data[i]
        st.put(f"d{i}", v, "Data box", (x, 112), more=[f"Prop.CycleTime = {ct}; Prop.ChangeoverTime = {co}; Prop.Uptime = {up}; Prop.Shifts = 2"])
        st.line(f"m{i}", v, "Manual information", (200, 246), (x, 174))
        st.line(f"push{i}", v, "Push arrow", (x + 18, 140), (x + 82 if i < 2 else 336, 140))
    for i, q in enumerate((4600, 1100, 1600, 2700)):
        st.put(f"inv{i}", v, "Inventory", (45 + 100 * i, 166), more=[f"Prop.Quantity = {q}"])
    for i, (wait, work) in enumerate(((5, 39), (7.6, 46), (1.8, 62), (2.7, 0))):
        st.put(f"tl{i}", v, "Timeline segment", (70 + 100 * i, 62), size=(100, 14), more=[f"Prop.WaitTime = {wait}; Prop.ProcessTime = {work}"])
    st.put("tot", v, "Timeline total", (380, 38), more=["Prop.LeadTime = 17.1; Prop.ProcessTime = 147"])
    st.tip((120, 30), 90, 18, L5("Tipp: Die Zahlen in Datenkästen, Beständen und Zeitlinie stehen in den Shape-Daten. Diesen Hinweis können "
                                 "Sie löschen.",
                                 "Tip: The numbers of data boxes, inventories and timeline are in the shape data. You can delete this note.",
                                 "Consejo: los números de cuadros de datos, inventarios y línea de tiempo están en los datos de la forma. "
                                 "Puede borrar esta nota.",
                                 "Suggerimento: i numeri di riquadri dati, scorte e linea temporale sono nei dati della forma. Puoi eliminare "
                                 "questa nota.",
                                 "Astuce : les nombres des boîtes de données, stocks et ligne de temps sont dans les données de la forme. "
                                 "Vous pouvez supprimer cette note."))
    return st


def main():
    with open(os.path.join(HERE, "flowchart", "rules.txt"), encoding="utf-8") as fh:
        rules = fh.read()
    write("audit", {
        "template.txt": template(
            "audit", "Audit Diagram",
            L5("Auditdiagramm", "Audit Diagram", "Diagrama de auditoría", "Diagramma di revisione", "Diagramme d'audit"),
            L5("Prüfabläufe mit den Flussdiagramm-Symbolen nach ISO 5807, Prüfmarken, Prüf- und Vergleichszeichen, Titelblock und Notiz, mit "
               "Regeln zur Diagrammprüfung.",
               "Audit flows with the flowchart symbols of ISO 5807, audit marks, check and comparison markers, title block and note, with "
               "rules for checking the diagram.",
               "Flujos de auditoría con los símbolos ISO 5807, marcas de auditoría, comprobaciones, bloque de título y nota, con reglas de "
               "comprobación.",
               "Flussi di revisione con i simboli ISO 5807, segni di revisione, verifiche, riquadro del titolo e nota, con regole di verifica.",
               "Flux d'audit avec les symboles ISO 5807, marques d'audit, contrôles, cartouche et note, avec des règles de vérification."),
            76, ["audit", "connectors", "callouts"], "audit", ["sample"], PAGE_A4,
            "Auditdiagramm (VL-33 mit dem EPK-Diagramm, JD36): A4 quer (US: Letter), Text 8 pt, die Auditdiagramm-Shapes vorn,\n"
            "der Regelsatz des Standardflussdiagramms (die Symbole tragen die Kategorie Flowchart).", rules="rules.txt"),
        "rules.txt": GEN + "# Kopie von templates/flowchart/rules.txt (VL-20).\n" + rules,
        "sample.starter": audit_starter().render(),
    })
    write("fault_tree", {
        "template.txt": template(
            "fault_tree", "Fault Tree Analysis",
            L5("Fehlerbaumanalyse", "Fault Tree Analysis", "Análisis de árbol de fallos", "Analisi dell'albero dei guasti",
               "Analyse par arbre de défaillance"),
            L5("Fehlerbäume nach IEC 61025 mit Ereignissen und Logikgattern; die Verbindungen laufen als Baum von oben nach unten.",
               "Fault trees after IEC 61025 with events and logic gates; the links run as a tree from top to bottom.",
               "Árboles de fallos según IEC 61025 con eventos y puertas lógicas; los enlaces van como árbol de arriba abajo.",
               "Alberi dei guasti secondo IEC 61025 con eventi e porte logiche; i collegamenti scendono ad albero dall'alto.",
               "Arbres de défaillance selon la CEI 61025 avec événements et portes logiques ; les liaisons descendent en arbre."),
            77, ["fault_tree", "callouts"], "fault_tree", ["sample"], PAGE_TREE,
            "Fehlerbaumanalyse (VL-34, JD36): A4 quer (US: Letter), Text 8 pt, Verbinder als Baum (RouteStyle 3)."),
        "sample.starter": fault_tree_starter().render(),
    })
    write("itil", {
        "template.txt": template(
            "itil", "ITIL Diagram",
            L5("ITIL-Diagramm", "ITIL Diagram", "Diagrama ITIL", "Diagramma ITIL", "Diagramme ITIL"),
            L5("Abläufe des IT-Service-Managements: Vorfälle, Anfragen, Änderungen, Servicedesk, CMDB und Lieferanten.",
               "IT service management flows: incidents, requests, changes, service desk, CMDB and suppliers.",
               "Flujos de gestión de servicios de TI: incidentes, solicitudes, cambios, centro de servicio, CMDB y proveedores.",
               "Flussi di gestione dei servizi IT: incidenti, richieste, modifiche, service desk, CMDB e fornitori.",
               "Flux de gestion des services informatiques : incidents, demandes, changements, centre de services, CMDB et fournisseurs."),
            78, ["itil", "workflow_diagram", "connectors", "callouts"], "itil", ["sample"], PAGE_A4,
            "ITIL-Diagramm (VL-35, JD36): A4 quer (US: Letter), Text 8 pt, ITIL-Shapes vorn, die Arbeitsflussdiagramm-Shapes dazu."),
        "sample.starter": itil_starter().render(),
    })
    write("six_sigma", {
        "template.txt": template(
            "six_sigma", "Six Sigma",
            L5("Six Sigma", "Six Sigma", "Six Sigma", "Six Sigma", "Six Sigma"),
            L5("Six-Sigma-Projekte: Flussdiagramme, das House of Quality (QFD) und Ursache-Wirkung-Diagramme.",
               "Six Sigma projects: flowcharts, the house of quality (QFD) and cause and effect diagrams.",
               "Proyectos Six Sigma: diagramas de flujo, la casa de la calidad (QFD) y diagramas de causa y efecto.",
               "Progetti Six Sigma: diagrammi di flusso, la casa della qualità (QFD) e diagrammi causa-effetto.",
               "Projets Six Sigma : organigrammes, la maison de la qualité (QFD) et diagrammes de causes et effets."),
            81, ["house_of_quality", "six_sigma_flow", "cause_effect", "connectors", "callouts"], "house_of_quality", ["house", "dmaic"],
            PAGE_A4, "Six Sigma (VL-36, JD36): A4 quer (US: Letter), Text 8 pt, House of Quality vorn; Startdiagramme House of Quality\n"
                     "(vorgewählt) und DMAIC.", default="house"),
        "house.starter": hoq_starter().render(),
        "dmaic.starter": dmaic_starter().render(),
    })
    write("tqm", {
        "template.txt": template(
            "tqm", "TQM Diagram",
            L5("TQM-Diagramm", "TQM Diagram", "Diagrama TQM", "Diagramma TQM", "Diagramme TQM"),
            L5("Qualitätsmanagement: Arbeitsabläufe mit den ASME-Symbolen, Funktionen, Kennzahlen, Ursache und Wirkung.",
               "Quality management: work flows with the ASME symbols, functions, metrics, cause and effect.",
               "Gestión de la calidad: flujos con los símbolos ASME, funciones, métricas, causa y efecto.",
               "Gestione della qualità: flussi con i simboli ASME, funzioni, metriche, causa ed effetto.",
               "Gestion de la qualité : flux avec les symboles ASME, fonctions, indicateurs, causes et effets."),
            82, ["tqm", "connectors", "callouts"], "tqm", ["sample"], PAGE_A4,
            "TQM-Diagramm (VL-36, JD36): A4 quer (US: Letter), Text 8 pt, TQM-Shapes vorn."),
        "sample.starter": tqm_starter().render(),
    })
    write("value_stream", {
        "template.txt": template(
            "value_stream", "Value Stream Map",
            L5("Wertstromdiagramm", "Value Stream Map", "Mapa de flujo de valor", "Mappa del flusso del valore",
               "Cartographie de la chaîne de valeur"),
            L5("Wertstromanalyse (Lean): Prozesse mit Kennzahlen, Bestände, Material- und Informationsfluss, Kanban und Zeitlinie.",
               "Value stream mapping (Lean): processes with figures, inventories, material and information flow, kanban and timeline.",
               "Mapa de flujo de valor (Lean): procesos con indicadores, inventarios, flujo de material e información, kanban y línea de tiempo.",
               "Mappatura del flusso del valore (Lean): processi con indicatori, scorte, flussi di materiale e informazioni, kanban e linea "
               "temporale.",
               "Cartographie de la chaîne de valeur (Lean) : processus avec indicateurs, stocks, flux de matières et d'information, kanban "
               "et ligne de temps."),
            83, ["value_stream", "callouts"], "value_stream", ["sample"], PAGE_A3,
            "Wertstromdiagramm (VL-37, JD36): A3 quer (US: Tabloid), Text 8 pt, Wertstrom-Shapes vorn."),
        "sample.starter": value_stream_starter().render(),
    })
    print("audit, fault_tree, itil, six_sigma, tqm, value_stream")


if __name__ == "__main__":
    main()

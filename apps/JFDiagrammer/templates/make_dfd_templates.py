#!/usr/bin/env python3
# make_dfd_templates.py -- (JD42) writes the template dfd (VL-72 Datenflussdiagramm, Software und
# Datenbank): template.txt, the rule set and the starters "Beispiel: Yourdon" and "Beispiel:
# Gane-Sarson" (the same order processing in both notations).  Deterministic; run it after a change
# here and commit what it writes (python apps/JFDiagrammer/templates/make_dfd_templates.py).
#
# Positions are written once in mm on A4 landscape; the US version on Letter landscape takes x * 0.94
# and y as it is (in inches).  Processes and Gane-Sarson stores get their number and name as shape
# data in five languages (Prop.<row>.<lang>): the stencils show them as fields.  Flows are the
# stencils' connector masters between two shapes (From/To: glued to the whole shapes and routed).

import os

HERE = os.path.dirname(os.path.abspath(__file__))
LANGS = ("de", "en", "es", "it", "fr")
GEN = "make_dfd_templates.py"


def T(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


def n(x):
    s = f"{x:.3f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def q(s):
    return '"' + s.replace('"', '""') + '"'


def at(x, y):
    """PinX/PinY in mm and in (US: x scaled to the narrower Letter page)"""
    return (f"PinX = {n(x)} mm; PinY = {n(y)} mm; PinX.us = {n(x * 0.94 / 25.4)} in; PinY.us = {n(y / 25.4)} in")


def five(key, t, indent):
    return "".join(f"{indent}{key}.{l} = {q(t[l])}\n" for l in LANGS)


class Starter:
    def __init__(self):
        self.rows = []

    def shape(self, name, stencil, master, x, y, text=None, props=None, actions=None, size=None):
        pad = " " * 8
        s = f"{(name + ':').ljust(8)}Stencil = {q(stencil)}; Master = {q(master)}\n{pad}{at(x, y)}\n"
        if size:
            w, h = size
            s += f"{pad}Width = {n(w)} mm; Height = {n(h)} mm; Width.us = {n(w * 0.94 / 25.4)} in; Height.us = {n(h / 25.4)} in\n"
        if text:
            s += five("Text", text, pad)
        for row, v in (props or {}).items():
            if isinstance(v, dict):
                s += five(f"Prop.{row}", v, pad)
            else:
                s += f"{pad}Prop.{row} = {q(v)}\n"
        if actions:
            s += f"{pad}Actions = {q(actions)}\n"
        self.rows.append(s)

    def flow(self, name, stencil, master, a, b, text=None):
        pad = " " * 8
        s = f"{(name + ':').ljust(8)}Stencil = {q(stencil)}; Master = {q(master)}; From = {q(a)}; To = {q(b)}\n"
        if text:
            s += five("Text", text, pad)
        self.rows.append(s)

    def render(self, head):
        return head + "\n[Shapes]\n" + "".join(self.rows)


def write(path, text):
    with open(path, "w", encoding="utf-8", newline="\n") as fh:
        fh.write(f"# Erzeugt von templates/{GEN} (JD42) -- nicht von Hand ändern.\n" + text)


# ------------------------------------------------------------------------------- texts

KUNDE = T("Kunde", "Customer", "Cliente", "Cliente", "Client")
P1 = T("Bestellung prüfen", "Check order", "Comprobar pedido", "Verifica ordine", "Vérifier la commande")
P2 = T("Rechnung erstellen", "Create invoice", "Crear factura", "Crea fattura", "Établir la facture")
P3 = T("Ware versenden", "Ship goods", "Enviar mercancía", "Spedisci merce", "Expédier la marchandise")
KUNDEN = T("Kunden", "Customers", "Clientes", "Clienti", "Clients")
BESTELLUNGEN = T("Bestellungen", "Orders", "Pedidos", "Ordini", "Commandes")
LAGER = T("Lager", "Warehouse", "Almacén", "Magazzino", "Entrepôt")
F_ORDER = T("Bestellung", "Order", "Pedido", "Ordine", "Commande")
F_CUSTOMER = T("Kundendaten", "Customer data", "Datos del cliente", "Dati cliente", "Données client")
F_CHECKED = T("geprüfte Bestellung", "checked order", "pedido comprobado", "ordine verificato", "commande vérifiée")
F_OPEN = T("offene Bestellung", "open order", "pedido pendiente", "ordine aperto", "commande en cours")
F_SLIP = T("Lieferschein", "Delivery note", "Albarán", "Bolla di consegna", "Bon de livraison")
F_INVOICE = T("Rechnung", "Invoice", "Factura", "Fattura", "Facture")
F_PAY = T("Rechnung / Zahlung", "Invoice / payment", "Factura / pago", "Fattura / pagamento", "Facture / paiement")
F_STOCK = T("Bestand", "Stock", "Existencias", "Giacenza", "Stock")
ACCOUNTING = T("Buchhaltung", "Accounting", "Contabilidad", "Contabilità", "Comptabilité")

TIP_Y = T("Tipp: Tippen Sie auf einem Prozess zwei Zeilen, Nummer und Name; beides steht dann in den Shape-Daten. Flüsse kleben an den "
          "Shapes. Diesen Hinweis können Sie löschen.",
          "Tip: On a process, type two lines, number and name; both then go into the shape data. Flows glue to the shapes. You can delete "
          "this note.",
          "Consejo: en un proceso escriba dos líneas, número y nombre; ambos pasan a los datos de forma. Los flujos se pegan a las formas. "
          "Puede eliminar esta nota.",
          "Suggerimento: su un processo digita due righe, numero e nome; entrambi finiscono nei dati della forma. I flussi si incollano alle "
          "forme. È possibile eliminare questa nota.",
          "Astuce : sur un processus, tapez deux lignes, numéro et nom ; les deux vont dans les données de forme. Les flux se collent aux "
          "formes. Vous pouvez supprimer cette note.")
TIP_G = T("Tipp: Die Nummer steht oben im Prozess, der Ort unten (Kontextmenü „Ort zeigen“). Eine Einheit oder ein Speicher, die mehrmals "
          "vorkommen, bekommen im Kontextmenü die Kopie-Marke. Diesen Hinweis können Sie löschen.",
          "Tip: The number is at the top of a process, the location at the bottom (shortcut menu “Show location”). An entity or store that "
          "appears more than once gets the duplicate mark from the shortcut menu. You can delete this note.",
          "Consejo: el número está arriba en el proceso y la ubicación abajo (menú contextual «Mostrar ubicación»). Una entidad o un almacén "
          "que aparece varias veces recibe la marca de duplicado en el menú contextual. Puede eliminar esta nota.",
          "Suggerimento: il numero è in alto nel processo, il luogo in basso (menu di scelta rapida «Mostra luogo»). Un'entità o un archivio "
          "che compare più volte riceve il segno di duplicato dal menu di scelta rapida. È possibile eliminare questa nota.",
          "Astuce : le numéro est en haut du processus, l'emplacement en bas (menu contextuel « Afficher l'emplacement »). Une entité ou un "
          "stockage qui apparaît plusieurs fois reçoit la marque de doublon dans le menu contextuel. Vous pouvez supprimer cette note.")


def title(s, text):
    s.shape("title", "standard", "Text box", 148, 202, text=text, size=(200, 10))


def tip(s, text):
    s.shape("tip", "callouts", "Tip", 60, 28, text=text, size=(90, 32))
    s.rows[-1] = s.rows[-1].replace('Master = "Tip"', 'Master = "Tip"; Tip = TRUE')


def yourdon():
    s = Starter()
    title(s, T("Datenflussdiagramm (Yourdon/DeMarco): Bestellung", "Data flow diagram (Yourdon/DeMarco): order processing",
               "Diagrama de flujo de datos (Yourdon/DeMarco): pedidos", "Diagramma di flusso dei dati (Yourdon/DeMarco): ordini",
               "Diagramme de flux de données (Yourdon/DeMarco) : commandes"))
    s.shape("kunde", "sw_dfd", "DFD external entity", 35, 150, text=KUNDE)
    s.shape("p1", "sw_dfd", "DFD process", 110, 150, props={"Number": "1", "Name": P1})
    s.shape("p2", "sw_dfd", "DFD process", 200, 85, props={"Number": "2", "Name": P2})
    s.shape("p3", "sw_dfd", "DFD multiple process", 262, 85, props={"Number": "3", "Name": P3})
    s.shape("kunden", "sw_dfd", "DFD data store", 110, 186, text=KUNDEN)
    s.shape("bestell", "sw_dfd", "DFD data store", 200, 150, text=BESTELLUNGEN)
    s.shape("lager", "sw_dfd", "DFD object", 200, 32, text=LAGER)
    s.flow("f1", "sw_dfd", "DFD data flow", "kunde", "p1", F_ORDER)
    s.flow("f2", "sw_dfd", "DFD data flow", "kunden", "p1", F_CUSTOMER)
    s.flow("f3", "sw_dfd", "DFD data flow", "p1", "bestell", F_CHECKED)
    s.flow("f4", "sw_dfd", "DFD data flow", "bestell", "p2", F_OPEN)
    s.flow("f5", "sw_dfd", "DFD data flow", "p2", "p3", F_SLIP)
    s.flow("f6", "sw_dfd", "DFD dialog flow", "kunde", "p2", F_PAY)
    s.flow("f7", "sw_dfd", "DFD straight data flow", "lager", "p2", F_STOCK)
    tip(s, TIP_Y)
    head = ("# Startdiagramm „Beispiel: Yourdon“ (VL-72): eine Bestellabwicklung mit Kreisen, Speichern zwischen zwei Linien\n"
            "# und gebogenen Flüssen; Nummer und Name der Prozesse als Shape-Daten.\n"
            "starter: yourdon\n"
            + "".join(f"name.{l}: {v}\n" for l, v in T("Beispiel: Yourdon", "Sample: Yourdon", "Ejemplo: Yourdon", "Esempio: Yourdon",
                                                       "Exemple : Yourdon").items())
            + "".join(f"description.{l}: {v}\n" for l, v in T(
                "Eine Bestellabwicklung nach Yourdon/DeMarco: externe Einheiten, Prozesse mit Nummer und Name, Speicher, gebogene Flüsse.",
                "Order processing after Yourdon/DeMarco: external entities, numbered processes, stores, curved flows.",
                "Gestión de pedidos según Yourdon/DeMarco: entidades externas, procesos numerados, almacenes, flujos curvos.",
                "Gestione ordini secondo Yourdon/DeMarco: entità esterne, processi numerati, archivi, flussi curvi.",
                "Traitement des commandes selon Yourdon/DeMarco : entités externes, processus numérotés, stockages, flux courbes.").items()))
    return s.render(head)


def gane_sarson():
    s = Starter()
    title(s, T("Datenflussdiagramm (Gane-Sarson): Bestellung", "Data flow diagram (Gane-Sarson): order processing",
               "Diagrama de flujo de datos (Gane-Sarson): pedidos", "Diagramma di flusso dei dati (Gane-Sarson): ordini",
               "Diagramme de flux de données (Gane-Sarson) : commandes"))
    s.shape("kunde", "sw_gane_sarson", "Gane-Sarson external entity", 35, 150, text=KUNDE)
    s.shape("p1", "sw_gane_sarson", "Gane-Sarson process", 110, 150, props={"Number": "1", "Name": P1})
    s.shape("p2", "sw_gane_sarson", "Gane-Sarson process", 200, 80, props={"Number": "2", "Name": P2, "Location": ACCOUNTING},
            actions="ShowLocation")
    s.shape("d1", "sw_gane_sarson", "Gane-Sarson data store", 110, 190, props={"Number": "D1", "Name": KUNDEN})
    s.shape("d2", "sw_gane_sarson", "Gane-Sarson data store", 210, 150, props={"Number": "D2", "Name": BESTELLUNGEN})
    s.shape("kunde2", "sw_gane_sarson", "Gane-Sarson external entity", 110, 80, text=KUNDE, actions="Duplicate")
    s.flow("f1", "sw_gane_sarson", "Gane-Sarson data flow", "kunde", "p1", F_ORDER)
    s.flow("f2", "sw_gane_sarson", "Gane-Sarson data flow", "d1", "p1", F_CUSTOMER)
    s.flow("f3", "sw_gane_sarson", "Gane-Sarson data flow", "p1", "d2", F_CHECKED)
    s.flow("f4", "sw_gane_sarson", "Gane-Sarson data flow", "d2", "p2", F_OPEN)
    s.flow("f5", "sw_gane_sarson", "Gane-Sarson data flow", "p2", "kunde2", F_INVOICE)
    tip(s, TIP_G)
    head = ("# Startdiagramm „Beispiel: Gane-Sarson“ (VL-72): dieselbe Bestellabwicklung mit abgerundeten Prozessen (Nummer oben,\n"
            "# Ort unten), offenen Speichern mit Kennung und einer doppelt gezeichneten Einheit (Kopie-Marke).\n"
            "starter: gane_sarson\n"
            + "".join(f"name.{l}: {v}\n" for l, v in T("Beispiel: Gane-Sarson", "Sample: Gane-Sarson", "Ejemplo: Gane-Sarson",
                                                       "Esempio: Gane-Sarson", "Exemple : Gane-Sarson").items())
            + "".join(f"description.{l}: {v}\n" for l, v in T(
                "Dieselbe Bestellabwicklung nach Gane-Sarson: Prozesse mit Nummer und Ort, Speicher D1 und D2, Flüsse mit rechten Winkeln.",
                "The same order processing after Gane-Sarson: processes with number and location, stores D1 and D2, right-angled flows.",
                "La misma gestión de pedidos según Gane-Sarson: procesos con número y ubicación, almacenes D1 y D2, flujos en ángulo recto.",
                "La stessa gestione ordini secondo Gane-Sarson: processi con numero e luogo, archivi D1 e D2, flussi ad angolo retto.",
                "Le même traitement des commandes selon Gane-Sarson : processus avec numéro et emplacement, stockages D1 et D2, flux à angles droits.").items()))
    return s.render(head)


TEMPLATE = """# Datenflussdiagramm (VL-72, JD42): Datenflussdiagramme nach Yourdon/DeMarco und Gane-Sarson, A4 bzw. Letter quer, mit dem
# Regelsatz für Datenflussdiagramme.  Zwei Startdiagramme: dieselbe Bestellabwicklung in beiden Notationen.
template: Data Flow Diagram
file: dfd
name.de: Datenflussdiagramm
name.en: Data flow diagram
name.es: Diagrama de flujo de datos
name.it: Diagramma di flusso dei dati
name.fr: Diagramme de flux de données
description.de: Datenflussdiagramme nach Yourdon/DeMarco oder Gane-Sarson: Prozesse mit Nummer und Name, externe Einheiten, Speicher und Flüsse.
description.en: Data flow diagrams after Yourdon/DeMarco or Gane-Sarson: numbered processes, external entities, stores and flows.
description.es: Diagramas de flujo de datos según Yourdon/DeMarco o Gane-Sarson: procesos numerados, entidades externas, almacenes y flujos.
description.it: Diagrammi di flusso dei dati secondo Yourdon/DeMarco o Gane-Sarson: processi numerati, entità esterne, archivi e flussi.
description.fr: Diagrammes de flux de données selon Yourdon/DeMarco ou Gane-Sarson : processus numérotés, entités externes, stockages et flux.
category: software
order: 92
stencils: sw_dfd, sw_gane_sarson
rules: rules.txt
starters: yourdon, gane_sarson
"""

RULES_HEAD = """# Regelsatz „Datenflussdiagramm“ (VL-72, DA-10): eigene Regeln mit Visios Prüffunktionen.  Die Shapes der Schablonen
# sw_dfd und sw_gane_sarson tragen die Kategorien DFD und Process, External, Store, Flow, Control
# (User.msvShapeCategories).  Ein Prozess ohne Eingang ist ein „Wunder“, einer ohne Ausgang ein „schwarzes Loch“.
ruleset: Data Flow Diagram
name.de: Datenflussdiagramm
name.en: Data flow diagram
name.es: Diagrama de flujo de datos
name.it: Diagramma di flusso dei dati
name.fr: Diagramme de flux de données
description.de: Prüft, ob Prozesse, Speicher und externe Einheiten des Datenflussdiagramms verbunden sind.
description.en: Checks that the processes, stores and external entities of the data flow diagram are connected.
description.es: Comprueba que los procesos, almacenes y entidades externas del diagrama estén conectados.
description.it: Verifica che processi, archivi ed entità esterne del diagramma siano collegati.
description.fr: Vérifie que les processus, stockages et entités externes du diagramme sont connectés.

[Rules]
"""

CONN = T("Verbindungen", "Connectivity", "Conectividad", "Connettività", "Connectivité")
RULES = [
    ("UngluedFlow", 'AND(HASCATEGORY(""DFD""),OR(HASCATEGORY(""Flow""),HASCATEGORY(""Control"")))',
     "AND(AGGCOUNT(GLUEDSHAPES(4))=1,AGGCOUNT(GLUEDSHAPES(5))=1)",
     T("Der Fluss ist nicht an beiden Enden mit einem Shape verbunden.", "The flow is not glued to a shape at both ends.",
       "El flujo no está pegado a una forma en ambos extremos.", "Il flusso non è incollato a una forma a entrambe le estremità.",
       "Le flux n'est pas collé à une forme à ses deux extrémités.")),
    ("ProcessWithoutInput", 'AND(HASCATEGORY(""DFD""),HASCATEGORY(""Process""))', "AGGCOUNT(GLUEDSHAPES(1))>0",
     T("In den Prozess führt kein Fluss (ein Wunder).", "No flow leads into the process (a miracle).",
       "Ningún flujo entra en el proceso (un milagro).", "Nessun flusso entra nel processo (un miracolo).",
       "Aucun flux n'entre dans le processus (un miracle).")),
    ("ProcessWithoutOutput", 'AND(HASCATEGORY(""DFD""),HASCATEGORY(""Process""))', "AGGCOUNT(GLUEDSHAPES(2))>0",
     T("Aus dem Prozess führt kein Fluss (ein schwarzes Loch).", "No flow leaves the process (a black hole).",
       "Ningún flujo sale del proceso (un agujero negro).", "Nessun flusso esce dal processo (un buco nero).",
       "Aucun flux ne sort du processus (un trou noir).")),
    ("StoreUnused", 'AND(HASCATEGORY(""DFD""),HASCATEGORY(""Store""))', "AGGCOUNT(GLUEDSHAPES(0))>0",
     T("Der Speicher ist mit keinem Fluss verbunden.", "The store is not connected to any flow.", "El almacén no está conectado a ningún flujo.",
       "L'archivio non è collegato ad alcun flusso.", "Le stockage n'est relié à aucun flux.")),
    ("ExternalUnused", 'AND(HASCATEGORY(""DFD""),HASCATEGORY(""External""))', "AGGCOUNT(GLUEDSHAPES(0))>0",
     T("Die externe Einheit ist mit keinem Fluss verbunden.", "The external entity is not connected to any flow.",
       "La entidad externa no está conectada a ningún flujo.", "L'entità esterna non è collegata ad alcun flusso.",
       "L'entité externe n'est reliée à aucun flux.")),
]


def rules():
    s = RULES_HEAD
    for name, flt, test, desc in RULES:
        s += f"{name}: Target = 0\n    Filter = \"{flt}\"\n    Test = \"{test}\"\n"
        s += "    " + "; ".join(f"Category.{l} = {q(CONN[l])}" for l in LANGS[:3]) + "\n"
        s += "    " + "; ".join(f"Category.{l} = {q(CONN[l])}" for l in LANGS[3:]) + "\n"
        for l in LANGS:
            s += f"    Description.{l} = {q(desc[l])}\n"
    return s


def main():
    d = os.path.join(HERE, "dfd")
    os.makedirs(d, exist_ok=True)
    write(os.path.join(d, "template.txt"), TEMPLATE)
    write(os.path.join(d, "rules.txt"), rules())
    write(os.path.join(d, "yourdon.starter"), yourdon())
    write(os.path.join(d, "gane_sarson.starter"), gane_sarson())
    print("templates/dfd: template.txt, rules.txt, yourdon.starter, gane_sarson.starter")


if __name__ == "__main__":
    main()

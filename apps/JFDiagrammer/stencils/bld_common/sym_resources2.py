# sym_resources2.py -- (JD45) SH-200 Ressourcen, second part: computer and printer as inventory plan symbols, the
# inventory report and the move list.
#
# Computer and printer are paper size like "Person" (marks filled in the line colour, outlines without fill) with
# the shape data of "Asset" (asset number, description, owner) and its kind in User.msvShapeCategories ("Asset"),
# the asset number as the text under the symbol.  The two lists are JD38 lists (sym_resources.report): the app
# writes a line "text – name" per shape of their kind on the page.

from common import (kw, more, paper, symbol_text_below, props, prop, q, P, R, path, box, add_user, LANGS)
from sym_resources import RS_KW, report

ASSET_NO = kw("Inventarnummer", "Asset number", "N.º de inventario", "N. inventario", "N° d'inventaire")


def inventory(file, name_u, names, what, keywords, comment, number, draw):
    """an inventory plan symbol in paper size: the shape data of Asset, the asset number under the symbol"""
    m = paper(file, name_u, names, {l: f"{names[l]}: {what[l]}" for l in LANGS}, more(keywords, RS_KW), comment, w=8, h=8,
              text=kw("{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}"), points=[("Width*0.5", "Height*0.5")])
    symbol_text_below(m)
    add_user(m, [("msvShapeCategories", q("Asset"), None, "Inventarbericht (legend.rs, lists)")])
    props(m, [prop("AssetNo", 0, ASSET_NO,
                   kw("Nummer des Postens", "Number of the asset", "Número del bien", "Numero del bene", "Numéro du bien"), value=q(number)),
              prop("Description", 0, kw("Beschreibung", "Description", "Descripción", "Descrizione", "Description"),
                   kw("Was der Posten ist", "What the asset is", "Qué es el bien", "Che cos'è il bene", "Ce qu'est le bien"), value=names),
              prop("Owner", 0, kw("Besitzer", "Owner", "Responsable", "Assegnatario", "Détenteur"),
                   kw("Wer den Posten nutzt", "Who uses the asset", "Quién usa el bien", "Chi usa il bene", "Qui utilise le bien"), value=q(""))])
    m.fields([{"value": "Prop.AssetNo", "type": 0, "format": q("@")}])
    draw(m)
    return m


def computer():
    def draw(m):
        m.geom(R(0.0, 0.36, 0.64, 0.92, [box(0.08, 0.44, 0.56, 0.84)]), comment="Bildschirm (Rahmen, das Bild als Loch)")
        m.geom(R(0.22, 0.24, 0.42, 0.31), comment="Fuß")
        m.geom(R(0.72, 0.24, 1.0, 0.92, [box(0.78, 0.76, 0.94, 0.82)]), comment="Rechner (Laufwerk als Loch)")
        m.geom(R(0.0, 0.04, 1.0, 0.17), comment="Tastatur")
    return inventory("computer", "Computer", kw("Computer", "Computer", "Ordenador", "Computer", "Ordinateur"),
                     kw("Arbeitsplatzrechner als Inventarposten; Inventarnummer, Beschreibung und Besitzer in den Shape-Daten, die Nummer unter "
                        "dem Symbol.",
                        "a desktop PC as an inventory asset; asset number, description and owner in the shape data, the number under the symbol.",
                        "equipo de sobremesa como bien inventariado; número, descripción y responsable en los datos.",
                        "postazione di lavoro come bene inventariato; numero, descrizione e assegnatario nei dati.",
                        "poste de travail comme bien inventorié ; numéro, description et détenteur dans les données."),
                     kw("Computer, PC, Rechner", "computer, PC, workstation", "ordenador, PC, equipo",
                        "computer, PC, postazione", "ordinateur, PC, poste de travail"),
                     "Computer (SH-200): Inventar-Plansymbol in Papiergröße (8 x 8 mm): Bildschirm mit Fuß, Rechner daneben und Tastatur\n"
                     "darunter, gefüllt in der Linienfarbe mit Fugen; die Inventarnummer als Feld darunter.", "INV-0002", draw)


def printer():
    def draw(m):
        m.geom(R(0.24, 0.68, 0.76, 1.0), nofill=True, comment="Papier oben (Umriss)")
        m.geom(R(0.0, 0.24, 1.0, 0.62, [box(0.16, 0.32, 0.84, 0.38)]), comment="Gehäuse mit Ausgabeschlitz (Loch)")
        m.geom(R(0.24, 0.0, 0.76, 0.18), nofill=True, comment="gedrucktes Blatt (Umriss)")
        m.geom(path([(0.34, 0.12), (0.66, 0.12)]) + path([(0.34, 0.06), (0.58, 0.06)]), nofill=True, comment="Zeilen auf dem Blatt")
    return inventory("printer", "Printer", kw("Drucker", "Printer", "Impresora", "Stampante", "Imprimante"),
                     kw("Drucker oder Multifunktionsgerät als Inventarposten; Inventarnummer, Beschreibung und Besitzer in den Shape-Daten, die Nummer unter dem Symbol.",
                        "a printer or multifunction device as an inventory asset; asset number, description and owner in the shape data, the number under the symbol.",
                        "impresora o equipo multifunción como bien inventariado; número, descripción y responsable en los datos.",
                        "stampante o multifunzione come bene inventariato; numero, descrizione e assegnatario nei dati.",
                        "imprimante ou appareil multifonction comme bien inventorié ; numéro, description et détenteur dans les données."),
                     kw("Drucker, Laserdrucker, Kopierer", "printer, laser printer, copier",
                        "impresora, fotocopiadora", "stampante, fotocopiatrice", "imprimante, photocopieur"),
                     "Drucker (SH-200): Inventar-Plansymbol in Papiergröße (8 x 8 mm): Gehäuse gefüllt mit Ausgabeschlitz, oben das\n"
                     "Papier, unten ein gedrucktes Blatt (Umrisse); die Inventarnummer als Feld darunter.", "INV-0003", draw)


def asset_report():
    return report("asset_report", "Asset report", kw("Inventarbericht", "Asset report", "Informe de inventario", "Rapporto inventario",
                                                     "Rapport d'inventaire"), "Asset",
                  kw("Liste aller Inventarposten der Seite (Posten, Computer, Drucker) mit Inventarnummer; JFDiagrammer füllt sie beim "
                     "Ablegen und Ändern.",
                     "a list of all assets on the page (asset, computer, printer) with their numbers; JFDiagrammer fills it when shapes are dropped "
                     "or changed.",
                     "lista de todos los bienes de la página; JFDiagrammer la rellena.", "elenco di tutti i beni della pagina; JFDiagrammer lo compila.",
                     "liste de tous les biens de la page ; JFDiagrammer la remplit."),
                  "Inventarbericht (SH-200): Textfeld, das die App aus den Inventarposten (msvShapeCategories Asset: Posten, Computer,\n"
                  "Drucker) der Seite füllt, eine Zeile je Posten mit seinem Text (Inventarnummer) und seinem Namen; Visio zeigt\n"
                  "den zuletzt geschriebenen Text.")


def move_list():
    return report("move_list", "Move list", kw("Umzugsliste", "Move list", "Lista de mudanza", "Elenco trasloco", "Liste de déménagement"),
                  "Person",
                  kw("Liste aller Personen der Seite mit Namen, etwa für einen Umzug; JFDiagrammer füllt sie beim Ablegen und Ändern.",
                     "a list of all persons on the page by name, e.g. for a move; JFDiagrammer fills it when shapes are dropped or changed.",
                     "lista de todas las personas de la página; JFDiagrammer la rellena.",
                     "elenco di tutte le persone della pagina; JFDiagrammer lo compila.",
                     "liste de toutes les personnes de la page ; JFDiagrammer la remplit."),
                  "Umzugsliste (SH-200): Textfeld, das die App aus den Personen (msvShapeCategories Person) der Seite füllt, eine\n"
                  "Zeile je Person mit ihrem Text (Name); auf dem Plan des neuen Stands zeigt sie, wer wohin zieht.  Visio zeigt den\n"
                  "zuletzt geschriebenen Text.")


SYMBOLS = [computer(), printer(), asset_report(), move_list()]

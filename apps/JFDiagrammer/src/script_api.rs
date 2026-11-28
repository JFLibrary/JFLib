// script_api -- (S6) the description of JFDiagrammer's object model for JFScript (script::Api):
// what the editor completes and checks, what the object catalogue shows, how named arguments
// and forms are bound (JFScript's docs/HOST.md); script_host.rs answers for it
//
//   api() -> Api        the globals doc, stencils(), stencil(name) and the types document, page,
//                       shape, cell (a value type), master and stencil with their properties,
//                       methods and events; the texts in the UI language (t(): the catalogue
//                       locales/ui.tsv), so build it again when the language changes
//   TYPES               the host's type names
//
// Names are English (G9.3 of JFScript's RICHTUNG.md), parameters included: they are part of the
// interface with named arguments (p.add_rect(x: 20, y: 30, width: 40, height: 20)).  Lengths are
// millimetres, angles degrees (SCRIPTS.md, "Units").

use script::api::Type;
use script::Api;
use ui::i18n::t;

/// the type names of the host's objects
pub(crate) const TYPES: [&str; 6] = ["document", "page", "shape", "cell", "master", "stencil"];

/// the description of the object model (see the module comment)
pub(crate) fn api() -> Api {
    let added = t("Ein Shape ist dazugekommen; der Handler bekommt es.");
    let deleted = t("Ein Shape wurde gelöscht; der Handler bekommt seine ID, seinen Namen und die Seite.");
    let name_u = t("Der universelle Name (gleich in jeder Sprache).");
    Api::new("JFDiagrammer")
        .doc(t("Die offene Zeichnung von JFDiagrammer: Seiten, Shapes und ihre Zellen. Längen in Millimetern, Winkel in Grad gegen den Uhrzeigersinn, y nach oben vom linken unteren Rand der Seite."))
        .value("doc: document", t("Die offene Zeichnung."))
        .func("stencils(): list<stencil>", t("Die geöffneten Schablonen des Shapes-Bereichs."))
        .func("stencil(name: str): stencil | nil", t("Die geöffnete Schablone dieses Namens."))
        .typ(Type::new("document", t("Eine Zeichnung."))
            .prop("readonly name: str", t("Der Name der Zeichnung ohne Ordner und Endung."))
            .prop("readonly path: str | nil", t("Die Datei der Zeichnung; nil bei einer neuen."))
            .prop("readonly pages: list<page>", t("Alle Seiten in ihrer Reihenfolge, Hintergrundseiten eingeschlossen."))
            .prop("active_page: page", t("Die Seite, die die Zeichenfläche zeigt."))
            .prop("selection: list<shape>", t("Die markierten Shapes der aktiven Seite; eine Zuweisung markiert andere."))
            .prop("readonly masters: list<master>", t("Die Master-Shapes der Zeichnung."))
            .method("page(name: str): page | nil", t("Die Seite dieses Namens (angezeigt oder universell)."))
            .method("cell(name: str): cell", t("Eine Zelle des Formelblatts des Dokuments."))
            .event("selection_changed: page", t("Die Markierung hat sich geändert; der Handler bekommt die Seite."))
            .event("cell_changed: shape | page | document", t("Eine Zelle hat sich geändert; der Handler bekommt den Besitzer der Zelle und ihren Namen."))
            .event("shape_added: shape", added)
            .event("shape_deleted: int", deleted)
            .event("page_changed: page", t("Die Zeichenfläche zeigt eine andere Seite; der Handler bekommt sie und die vorige."))
            .event("saved: str", t("Die Zeichnung wurde gespeichert; der Handler bekommt die Datei.")))
        .typ(Type::new("page", t("Eine Seite der Zeichnung."))
            .prop("readonly id: int", t("Die ID der Seite in der Datei."))
            .prop("name: str", t("Der angezeigte Name."))
            .prop("readonly name_u: str", name_u)
            .prop("readonly background: bool", t("Ob es eine Hintergrundseite ist."))
            .prop("readonly shapes: list<shape>", t("Die Shapes der obersten Ebene, das unterste zuerst."))
            .method("cell(name: str): cell", t("Eine Zelle des Formelblatts der Seite (PageWidth, DrawingScale …)."))
            .method("shape(id: int): shape | nil", t("Das Shape dieser ID, auch in Gruppen."))
            .method("shape(name: str): shape | nil", t("Das erste Shape dieses Namens (angezeigt oder universell), auch in Gruppen."))
            .method("add_rect(x: number, y: number, width: number, height: number): shape", t("Ein neues Rechteck; x und y sind seine Mitte."))
            .method("add_ellipse(x: number, y: number, width: number, height: number): shape", t("Eine neue Ellipse; x und y sind ihre Mitte."))
            .method("add_text(x: number, y: number, text: str, width: number = 40): shape", t("Ein neues Textfeld; x und y sind seine Mitte, seine Höhe folgt dem Text."))
            .method("add_line(x1: number, y1: number, x2: number, y2: number): shape", t("Eine neue Linie von x1, y1 nach x2, y2."))
            .method("drop(master: master, x: number, y: number): shape", t("Ein Shape aus einem Master-Shape, mit seinem Drehpunkt bei x, y."))
            .method("drop(name: str, x: number, y: number): shape", t("Ein Shape aus dem Master-Shape dieses Namens: zuerst aus denen der Zeichnung, dann aus den geöffneten Schablonen."))
            .event("cell_changed: shape | page", t("Eine Zelle der Seite oder eines ihrer Shapes hat sich geändert; der Handler bekommt den Besitzer und den Namen."))
            .event("shape_added: shape", added)
            .event("shape_deleted: int", deleted))
        .typ(Type::new("shape", t("Ein Shape auf einer Seite."))
            .prop("readonly id: int", t("Die ID des Shapes auf seiner Seite."))
            .prop("name: str", t("Der angezeigte Name."))
            .prop("readonly name_u: str", name_u)
            .prop("text: str", t("Der Text ohne Felder; eine Zuweisung ersetzt ihn samt seiner Formatierung."))
            .prop("readonly page: page", t("Die Seite des Shapes."))
            .prop("readonly parent: shape | nil", t("Die Gruppe, zu der es gehört."))
            .prop("readonly shapes: list<shape>", t("Die Shapes der Gruppe."))
            .prop("readonly master: master | nil", t("Das Master-Shape, von dem es stammt."))
            .prop("readonly one_d: bool", t("Ob es ein 1-D-Shape ist (eine Linie, ein Verbinder)."))
            .prop("x: number", t("Wo der Drehpunkt auf der Seite liegt: waagerecht, in mm."))
            .prop("y: number", t("Wo der Drehpunkt auf der Seite liegt: senkrecht nach oben, in mm."))
            .prop("width: number", t("Die Breite in mm."))
            .prop("height: number", t("Die Höhe in mm."))
            .prop("angle: number", t("Der Drehwinkel in Grad, gegen den Uhrzeigersinn."))
            .prop("readonly begin_shape: shape | nil", t("Woran der Anfang eines 1-D-Shapes klebt."))
            .prop("readonly end_shape: shape | nil", t("Woran das Ende eines 1-D-Shapes klebt."))
            .prop("readonly connectors: list<shape>", t("Die 1-D-Shapes, die an diesem Shape kleben."))
            .method("cell(name: str): cell", t("Eine Zelle des Formelblatts: PinX, FillForegnd, User.Name, Prop.Name …"))
            .method("delete(): nil", t("Löscht das Shape mit seinen Mitgliedern und Beschriftungen; Verbinder daran bleiben stehen."))
            .method("connect(to: shape, master?: master): shape", t("Verbindet mit einem anderen Shape: ein dynamischer Verbinder, mit master einer aus diesem Master-Shape."))
            .method("glue(end: str, to: shape | nil, point?: int): nil", t("Klebt den Anfang (\"begin\") oder das Ende (\"end\") eines 1-D-Shapes an ein Shape, mit point an dessen Verbindungspunkt (ab 1); nil löst es."))
            .event("cell_changed: shape", t("Eine Zelle des Shapes hat sich geändert; der Handler bekommt das Shape und den Namen der Zelle.")))
        .typ(Type::new("cell", t("Eine Zelle eines Formelblatts: Formel und Wert. == vergleicht Besitzer und Namen."))
            .value()
            .prop("readonly name: str", t("Der Name der Zelle."))
            .prop("formula: str | nil", t("Die Formel; nil, wenn der Wert eine Konstante ist. Eine Zuweisung geht durch die Formel-Engine (GUARD, Neuberechnung)."))
            .prop("value: number | str | nil", t("Der Wert in der Einheit der Zelle; eine Zuweisung setzt eine Konstante in dieser Einheit."))
            .prop("readonly unit: str", t("Die Einheit, in der die Zelle ihren Wert zeigt (\"MM\", \"DEG\" …; \"\" ohne Einheit)."))
            .prop("readonly internal: number | nil", t("Der gespeicherte Wert in internen Einheiten (Zoll, Bogenmaß, Tage)."))
            .prop("readonly origin: str", t("Woher die Formel kommt: \"local\", \"master\", \"style\", \"default\" oder \"deleted\"."))
            .prop("readonly error: str | nil", t("Der Fehler der Zelle (\"#REF!\" …) oder nil."))
            .method("set(value: number, unit: str): nil", t("Setzt einen Wert in einer Einheit: \"mm\", \"cm\", \"m\", \"in\", \"pt\", \"deg\", \"rad\" …"))
            .method("inherit(): nil", t("Nimmt die eigene Formel weg; die Zelle erbt wieder vom Master-Shape oder der Formatvorlage.")))
        .typ(Type::new("master", t("Ein Master-Shape einer Schablone oder der Zeichnung."))
            .prop("readonly name: str", t("Der angezeigte Name in der Sprache der Oberfläche."))
            .prop("readonly name_u: str", name_u)
            .prop("readonly stencil: stencil | nil", t("Die Schablone; nil für ein Master-Shape der Zeichnung.")))
        .typ(Type::new("stencil", t("Eine geöffnete Schablone."))
            .prop("readonly name: str", t("Der Name der Schablone."))
            .prop("readonly masters: list<master>", t("Ihre Master-Shapes."))
            .method("master(name: str): master | nil", t("Das Master-Shape dieses Namens, in einer der fünf Sprachen oder universell.")))
        .check_calls()
}

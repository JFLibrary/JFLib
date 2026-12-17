#!/usr/bin/env python3
# nt_express.py -- (JD43) the masters of the EXPRESS-G stencil (SH-279, stencils/express_g), written by
# make_notations.py.  EXPRESS-G after ISO 10303-11 Annex D, drawn anew (F2): definition symbols are
# boxes (entity solid; simple types solid with a double line at the right end; defined, select and
# enumeration types dashed, select with the double line at the left end, enumeration at the right),
# relationships are lines with an open circle at the end they point to (normal solid, optional
# dashed, subtype/supertype thick), page references are pills (rounded ends), an entity used or
# referenced from another schema is a box around a pill "schema.definition" (USE solid, REFERENCE
# dashed), a schema a box with a horizontal line.  Marks on the lines (cardinality, inverse, the 1 of
# ONEOF, labels) are texts in the font of the connectors.  A line notation: every line from the
# connector list (nt_common.lined), so solid and dashed stay apart in every design.

import nt_common as c
from nt_common import BM, Part, T, kw, q, n, W, H, arcto, lineto, moveto
import bp_common as bp

FOLDER = "express_g"
D = "1.5 mm"  # the distance of the double line from the end of the box


def box(file, nameu, names, prompts, keys, comment, text, dashed=False, double=None, rounded=False, size=(30, 10, 1.25, 0.4),
        cats="EXPRESS-G;Definition"):
    m = c.lined(file, nameu, names, prompts, keys, comment, text)
    bp.box(m, *size)
    bp.text_block(m, 0.04 if double != "left" else 0.1, 0, 0.96 if double != "right" else 0.9, 1)
    m.cells(ObjType="1")
    if dashed:
        m.cell("LinePattern", "2")
    m.u("msvShapeCategories", q(cats))
    if rounded:
        m.u("R", "MIN(Height*0.5,Width*0.5)", None, "der Halbmesser der runden Enden (eine Pille)")
        m.geom(c.soft_rect())
    else:
        m.geom(c.RECT)
    if double == "right":
        m.geom([moveto(f"Width-{D}", "0"), lineto(f"Width-{D}", "Height")], nofill=True, comment="die Doppellinie rechts")
    elif double == "left":
        m.geom([moveto(D, "0"), lineto(D, "Height")], nofill=True, comment="die Doppellinie links")
    m.conn(bp.conn4())
    return m


KIND_LABEL = T("Art", "Kind", "Tipo", "Tipo", "Type")
KIND_PROMPT = T("Normale, optionale oder Untertyp-Beziehung", "Normal, optional or subtype relationship",
                "Relación normal, opcional o de subtipo", "Relazione normale, opzionale o di sottotipo",
                "Relation normale, optionnelle ou de sous-type")
KINDS = [T("Normal", "Normal", "Normal", "Normale", "Normale"),
         T("Optional", "Optional", "Opcional", "Opzionale", "Optionnelle"),
         T("Untertyp", "Subtype", "Subtipo", "Sottotipo", "Sous-type")]


def relationship(file, nameu, names, prompts, keys, comment, kind):
    m = bp.link(file, nameu, names, prompts, keys, comment, end="41", route=1)
    m.cell("EndArrowSize", "2")
    m.cell("LinePattern", "IF(User.Kind=1,2,1)")
    m.cell("LineWeight", "IF(User.Kind=2,2.25 pt,0.75 pt)")
    m.u("msvShapeCategories", q("EXPRESS-G;Relationship"))
    m.choice("Kind", KIND_LABEL, KIND_PROMPT, KINDS, default=kind)
    return m


def mark(file, nameu, names, prompts, keys, comment, text, size, cats="EXPRESS-G;Label"):
    """a text mark beside a relationship line (cardinality, inverse, ONEOF, label): only its text, in the
    font of the connector list (dark on the page in every design); the box without line and fill is the
    target of a click; ObjType 4, lines run across it"""
    m = BM(file, nameu, names, prompts, keys, comment=comment, text=text, line_style="Connector")
    bp.box(m, *size)
    bp.text_block(m)
    for k, v in bp.OUTSIDE:
        m.cell(k, v)
    m.cells(ObjType="4", VerticalAlign="1", LeftMargin=("0.5 mm", "0.02 in"), RightMargin=("0.5 mm", "0.02 in"), TopMargin=("0 mm", "0 in"),
            BottomMargin=("0 mm", "0 in"))
    m.u("msvShapeCategories", q(cats))
    m.geom(c.RECT, nofill=True, noline=True)
    m.conn([])
    return m


I = "Sheet.1!User.I"  # the inset of the pill in the box of an inter-schema reference


def interschema(file, nameu, names, prompts, keys, comment, dashed):
    """an entity of another schema (USE or REFERENCE): a group of the entity box (part Box, solid) and the
    pill "schema.definition" inside it (part Pill, no fill; solid for USE, dashed for REFERENCE); both lines
    from the connector list as in nt_common.lined, the text of the group in the pill"""
    m = c.lined(file, nameu, names, prompts, keys, comment,
                T("schema.entität", "schema.entity", "esquema.entidad", "schema.entità", "schéma.entité"))
    bp.box(m, 40, 12, 1.5, 0.5)
    bp.text_block(m, 0.08, 0, 0.92, 1)
    m.cells(ObjType="1", SelectMode="0")
    m.u("msvShapeCategories", q("EXPRESS-G;Definition"))
    m.u("I", "MIN(1.5 mm,Height*0.15)", "MIN(0.06 in,Height*0.15)", "der Abstand der Pille vom Kasten")
    lines = [(k, v) for k, v in bp.LINES if k not in ("QuickStyleFontMatrix", "QuickStyleFillMatrix")]
    look = lines + [("QuickStyleFillMatrix", "1"), ("QuickStyleFillColor", "100"), ("QuickStyleFontMatrix", "1"), ("FillForegnd", bp.TINT),
                    ("FillBkgnd", "FillForegnd"), ("FillPattern", "1"), ("BeginArrow", "0"), ("EndArrow", "0")]
    b = Part("Box", line_style="Connector", fill_style="Normal", text_style="Normal").cells(look)
    b.geom(c.RECT)
    p = Part("Pill", line_style="Connector", fill_style="Normal", text_style="Normal").cells(look)
    p.cell("LinePattern", "2" if dashed else "1")
    r = f"(Height*0.5-{I})"
    k = 0.2929  # the bow of a quarter circle: r * (1 - cos 45°)
    p.geom([moveto(f"{I}+{r}", I), lineto(f"Width-{I}-{r}", I), arcto(f"Width-{I}", "Height*0.5", f"{r}*{k}"),
            arcto(f"Width-{I}-{r}", f"Height-{I}", f"{r}*{k}"), lineto(f"{I}+{r}", f"Height-{I}"), arcto(I, "Height*0.5", f"{r}*{k}"),
            arcto(f"{I}+{r}", I, f"{r}*{k}")], nofill=True)
    m.add(b).add(p)
    m.conn(bp.conn4())
    return m


def masters():
    ms = []
    ms.append(box("entity", "EXPRESS-G entity",
                  T("Entität", "Entity", "Entidad", "Entità", "Entité"),
                  T("Eine Entität des Schemas (EXPRESS-G).", "An entity of the schema (EXPRESS-G).", "Una entidad del esquema (EXPRESS-G).",
                    "Un'entità dello schema (EXPRESS-G).", "Une entité du schéma (EXPRESS-G)."),
                  kw("Entität, EXPRESS-G, STEP, Schema, Kasten", "entity, EXPRESS-G, STEP, schema, box", "entidad, EXPRESS-G, STEP, esquema",
                     "entità, EXPRESS-G, STEP, schema", "entité, EXPRESS-G, STEP, schéma"),
                  "Entität (SH-279, EXPRESS-G): ein Kasten mit durchgezogener Linie.",
                  T("Entität", "Entity", "Entidad", "Entità", "Entité")))
    ms.append(box("simple_type", "Simple type",
                  T("Basistyp", "Simple type", "Tipo simple", "Tipo semplice", "Type simple"),
                  T("Ein einfacher Datentyp: BINARY, BOOLEAN, INTEGER, LOGICAL, NUMBER, REAL oder STRING.",
                    "A simple data type: BINARY, BOOLEAN, INTEGER, LOGICAL, NUMBER, REAL or STRING.",
                    "Un tipo de datos simple: BINARY, BOOLEAN, INTEGER, LOGICAL, NUMBER, REAL o STRING.",
                    "Un tipo di dati semplice: BINARY, BOOLEAN, INTEGER, LOGICAL, NUMBER, REAL o STRING.",
                    "Un type de données simple : BINARY, BOOLEAN, INTEGER, LOGICAL, NUMBER, REAL ou STRING."),
                  kw("Basistyp, einfacher Typ, INTEGER, REAL, STRING, BOOLEAN", "simple type, base type, INTEGER, REAL, STRING, BOOLEAN",
                     "tipo simple, INTEGER, REAL, STRING", "tipo semplice, INTEGER, REAL, STRING", "type simple, INTEGER, REAL, STRING"),
                  "Basistyp (SH-279, EXPRESS-G): ein Kasten mit durchgezogener Linie und der Doppellinie am rechten Ende.",
                  c.same("INTEGER"), double="right", size=(25, 10, 1.0, 0.4), cats="EXPRESS-G;Type"))
    ms.append(box("defined_type", "Defined type",
                  T("Definierter Typ", "Defined type", "Tipo definido", "Tipo definito", "Type défini"),
                  T("Ein benannter Typ, der auf einem anderen beruht (TYPE … END_TYPE).", "A named type based on another (TYPE … END_TYPE).",
                    "Un tipo con nombre basado en otro (TYPE … END_TYPE).", "Un tipo con nome basato su un altro (TYPE … END_TYPE).",
                    "Un type nommé fondé sur un autre (TYPE … END_TYPE)."),
                  kw("definierter Typ, TYPE, gestrichelt, EXPRESS-G", "defined type, TYPE, dashed, EXPRESS-G", "tipo definido, TYPE, discontinuo",
                     "tipo definito, TYPE, tratteggiato", "type défini, TYPE, pointillé"),
                  "Definierter Typ (SH-279, EXPRESS-G): ein gestrichelter Kasten.",
                  T("Typ", "Type", "Tipo", "Tipo", "Type"), dashed=True, cats="EXPRESS-G;Type"))
    ms.append(box("select_type", "Select type",
                  T("Gewählter Typ", "Select type", "Tipo de selección", "Tipo di selezione", "Type de sélection"),
                  T("Ein Typ, der einer von mehreren anderen ist (SELECT).", "A type that is one of several others (SELECT).",
                    "Un tipo que es uno de varios otros (SELECT).", "Un tipo che è uno tra diversi altri (SELECT).",
                    "Un type qui est l'un de plusieurs autres (SELECT)."),
                  kw("Auswahltyp, SELECT, gestrichelt, EXPRESS-G", "select type, SELECT, dashed, EXPRESS-G", "tipo de selección, SELECT",
                     "tipo di selezione, SELECT", "type de sélection, SELECT"),
                  "Gewählter Typ (SH-279, EXPRESS-G SELECT): ein gestrichelter Kasten mit der Doppellinie am linken Ende.",
                  T("Auswahl", "Select", "Selección", "Selezione", "Sélection"), dashed=True, double="left", cats="EXPRESS-G;Type"))
    ms.append(box("enumeration_type", "Enumeration type",
                  T("Aufzählungstyp", "Enumeration type", "Tipo enumerado", "Tipo enumerato", "Type énuméré"),
                  T("Ein Typ mit einer festen Liste von Werten (ENUMERATION).", "A type with a fixed list of values (ENUMERATION).",
                    "Un tipo con una lista fija de valores (ENUMERATION).", "Un tipo con un elenco fisso di valori (ENUMERATION).",
                    "Un type avec une liste fixe de valeurs (ENUMERATION)."),
                  kw("Aufzählung, ENUMERATION, Werteliste, gestrichelt, EXPRESS-G", "enumeration, ENUMERATION, value list, dashed, EXPRESS-G",
                     "enumeración, ENUMERATION, lista de valores", "enumerazione, ENUMERATION, elenco di valori",
                     "énumération, ENUMERATION, liste de valeurs"),
                  "Aufzählungstyp (SH-279, EXPRESS-G ENUMERATION): ein gestrichelter Kasten mit der Doppellinie am rechten Ende.",
                  T("Aufzählung", "Enumeration", "Enumeración", "Enumerazione", "Énumération"), dashed=True, double="right",
                  cats="EXPRESS-G;Type"))
    ms.append(relationship("relationship", "EXPRESS-G relationship",
                           T("Normale Beziehung", "Relationship", "Relación", "Relazione", "Relation"),
                           T("Ein Attribut: die Linie vom Besitzer zum Typ, der Kreis am Typ; die Art wählen Sie im Kontextmenü.",
                             "An attribute: the line from the owner to the type, the circle at the type; choose the kind in the context menu.",
                             "Un atributo: la línea del propietario al tipo, el círculo en el tipo; elija el tipo en el menú contextual.",
                             "Un attributo: la linea dal proprietario al tipo, il cerchio sul tipo; scegli il tipo nel menu contestuale.",
                             "Un attribut : la ligne du propriétaire au type, le cercle au type ; choisissez le type dans le menu contextuel."),
                           kw("Beziehung, Attribut, Linie, Kreis, EXPRESS-G", "relationship, attribute, line, circle, EXPRESS-G",
                              "relación, atributo, línea, círculo", "relazione, attributo, linea, cerchio", "relation, attribut, ligne, cercle"),
                           "Normale Beziehung (SH-279, EXPRESS-G): dynamischer Verbinder, der offene Kreis (Linienende 41) am Ende;\n"
                           "die Art (normal durchgezogen, optional gestrichelt, Untertyp dick) im Kontextmenü.  Begründete Ausnahme\n"
                           "von „keine Linienstärken im Master“: die Norm unterscheidet die dicke Untertyp-Linie (2.25 pt) von der\n"
                           "normalen (0.75 pt).", 0))
    ms.append(relationship("optional_relationship", "Optional relationship",
                           T("Optionale Beziehung", "Optional relationship", "Relación opcional", "Relazione opzionale", "Relation optionnelle"),
                           T("Ein optionales Attribut (OPTIONAL): die gestrichelte Linie vom Besitzer zum Typ, der Kreis am Typ.",
                             "An optional attribute (OPTIONAL): the dashed line from the owner to the type, the circle at the type.",
                             "Un atributo opcional (OPTIONAL): la línea discontinua del propietario al tipo, el círculo en el tipo.",
                             "Un attributo opzionale (OPTIONAL): la linea tratteggiata dal proprietario al tipo, il cerchio sul tipo.",
                             "Un attribut optionnel (OPTIONAL) : la ligne pointillée du propriétaire au type, le cercle au type."),
                           kw("optional, Beziehung, Attribut, OPTIONAL, gestrichelt, EXPRESS-G",
                              "optional, relationship, attribute, OPTIONAL, dashed, EXPRESS-G",
                              "opcional, relación, atributo, OPTIONAL, discontinua", "opzionale, relazione, attributo, OPTIONAL, tratteggiata",
                              "optionnelle, relation, attribut, OPTIONAL, pointillée"),
                           "Optionale Beziehung (SH-279, EXPRESS-G): die Beziehung mit der Art optional vorgewählt, gestrichelt mit\n"
                           "dem offenen Kreis am Ende; die Art im Kontextmenü wie bei der normalen Beziehung.", 1))
    ms.append(relationship("subtype_relationship", "Subtype relationship",
                           T("Baumstruktur", "Subtype relationship", "Relación de subtipo", "Relazione di sottotipo", "Relation de sous-type"),
                           T("Die dicke Linie vom Obertyp zum Untertyp, der Kreis am Untertyp.",
                             "The thick line from the supertype to the subtype, the circle at the subtype.",
                             "La línea gruesa del supertipo al subtipo, el círculo en el subtipo.",
                             "La linea spessa dal supertipo al sottotipo, il cerchio sul sottotipo.",
                             "La ligne épaisse du supertype au sous-type, le cercle au sous-type."),
                           kw("Untertyp, Obertyp, Vererbung, Baum, dick, EXPRESS-G", "subtype, supertype, inheritance, tree, thick, EXPRESS-G",
                              "subtipo, supertipo, herencia, árbol", "sottotipo, supertipo, ereditarietà, albero",
                              "sous-type, supertype, héritage, arbre"),
                           "Baumstruktur (SH-279, EXPRESS-G): die Untertyp-Beziehung, eine dicke Linie mit dem offenen Kreis am Untertyp.", 2))
    ms.append(mark("supertype_mark", "Supertype mark",
                   T("Obertyp-Marke (ONEOF)", "Supertype mark (ONEOF)", "Marca de supertipo (ONEOF)", "Marcatore di supertipo (ONEOF)",
                     "Marque de supertype (ONEOF)"),
                   T("Die 1 an der dicken Linie, wo die Untertypen abzweigen: genau einer der Untertypen (ONEOF).",
                     "The 1 at the thick line where the subtypes branch off: exactly one of the subtypes (ONEOF).",
                     "El 1 en la línea gruesa donde se ramifican los subtipos: exactamente uno de los subtipos (ONEOF).",
                     "L'1 sulla linea spessa dove si diramano i sottotipi: esattamente uno dei sottotipi (ONEOF).",
                     "Le 1 sur la ligne épaisse où les sous-types bifurquent : exactement un des sous-types (ONEOF)."),
                   kw("ONEOF, Obertyp, Untertyp, Marke, eins, EXPRESS-G", "ONEOF, supertype, subtype, mark, one, EXPRESS-G",
                      "ONEOF, supertipo, subtipo, marca", "ONEOF, supertipo, sottotipo, marcatore", "ONEOF, supertype, sous-type, marque"),
                   "Obertyp-Marke (SH-279, EXPRESS-G ONEOF; Visio: Untertyp/Obertyp): die Ziffer 1 als Text in der Schrift der\n"
                   "Verbinder, neben die dicke Linie zu setzen, wo die Untertyp-Äste abzweigen.",
                   c.same("1"), (5, 5, 0.2, 0.2)))
    ms.append(mark("cardinality", "Cardinality",
                   T("Kardinalität", "Cardinality", "Cardinalidad", "Cardinalità", "Cardinalité"),
                   T("Die Aggregation eines Attributs an seiner Linie: S (Menge), L (Liste), B (Multimenge) oder A (Feld) mit den Grenzen.",
                     "The aggregation of an attribute on its line: S (set), L (list), B (bag) or A (array) with the bounds.",
                     "La agregación de un atributo en su línea: S (conjunto), L (lista), B (bolsa) o A (matriz) con los límites.",
                     "L'aggregazione di un attributo sulla sua linea: S (insieme), L (lista), B (multinsieme) o A (array) con i limiti.",
                     "L'agrégation d'un attribut sur sa ligne : S (ensemble), L (liste), B (sac) ou A (tableau) avec les bornes."),
                   kw("Kardinalität, Aggregation, SET, LIST, BAG, ARRAY, EXPRESS-G", "cardinality, aggregation, SET, LIST, BAG, ARRAY, EXPRESS-G",
                      "cardinalidad, agregación, SET, LIST", "cardinalità, aggregazione, SET, LIST", "cardinalité, agrégation, SET, LIST"),
                   "Kardinalität (SH-279, EXPRESS-G): die Aggregation als Text in der Schrift der Verbinder, etwa S[1:?],\n"
                   "an die Beziehungslinie zu setzen.",
                   c.same("S[1:?]"), (15, 6, 0.6, 0.25)))
    ms.append(mark("inverse_cardinality", "Inverse cardinality",
                   T("Inverse Kardinalität", "Inverse cardinality", "Cardinalidad inversa", "Cardinalità inversa", "Cardinalité inverse"),
                   T("Ein inverses Attribut an der Linie: (INV), sein Name und seine Aggregation.",
                     "An inverse attribute on the line: (INV), its name and its aggregation.",
                     "Un atributo inverso en la línea: (INV), su nombre y su agregación.",
                     "Un attributo inverso sulla linea: (INV), il suo nome e la sua aggregazione.",
                     "Un attribut inverse sur la ligne : (INV), son nom et son agrégation."),
                   kw("invers, INVERSE, Kardinalität, Attribut, EXPRESS-G", "inverse, INVERSE, cardinality, attribute, EXPRESS-G",
                      "inverso, INVERSE, cardinalidad", "inverso, INVERSE, cardinalità", "inverse, INVERSE, cardinalité"),
                   "Inverse Kardinalität (SH-279, EXPRESS-G): (INV) vor dem Namen des inversen Attributs und seiner Aggregation\n"
                   "als Text in der Schrift der Verbinder, an die Beziehungslinie zu setzen.  Ebenso (DER) für abgeleitete\n"
                   "Attribute und (RT) für neu deklarierte.",
                   c.same("(INV) S[0:?]"), (25, 6, 1.0, 0.25)))
    ms.append(mark("label", "EXPRESS-G label",
                   T("Beschriftung", "Label", "Etiqueta", "Etichetta", "Étiquette"),
                   T("Ein Text an einer Linie, etwa der Name eines Attributs.", "A text on a line, e.g. the name of an attribute.",
                     "Un texto junto a una línea, p. ej. el nombre de un atributo.", "Un testo su una linea, ad es. il nome di un attributo.",
                     "Un texte sur une ligne, p. ex. le nom d'un attribut."),
                   kw("Beschriftung, Text, Attributname, Etikett, EXPRESS-G", "label, text, attribute name, EXPRESS-G",
                      "etiqueta, texto, nombre de atributo", "etichetta, testo, nome di attributo", "étiquette, texte, nom d'attribut"),
                   "Beschriftung (SH-279, EXPRESS-G): ein Text ohne Rahmen in der Schrift der Verbinder, etwa der Attributname an\n"
                   "einer Beziehungslinie.",
                   T("attribut", "attribute", "atributo", "attributo", "attribut"), (25, 6, 1.0, 0.25)))
    ms.append(interschema("used_entity", "Used entity",
                          T("Verwendete Entität", "Used entity", "Entidad usada", "Entità usata", "Entité utilisée"),
                          T("Eine Entität aus einem anderen Schema, übernommen mit USE: Schema und Name in der Pille.",
                            "An entity from another schema, taken over with USE: schema and name in the pill.",
                            "Una entidad de otro esquema, tomada con USE: esquema y nombre en la píldora.",
                            "Un'entità di un altro schema, ripresa con USE: schema e nome nella pillola.",
                            "Une entité d'un autre schéma, reprise avec USE : schéma et nom dans la pilule."),
                          kw("USE, Entität, Schema, Verweis, schemaübergreifend, EXPRESS-G", "USE, entity, schema, reference, inter-schema, EXPRESS-G",
                             "USE, entidad, esquema, referencia", "USE, entità, schema, riferimento", "USE, entité, schéma, renvoi"),
                          "Verwendete Entität (SH-279, EXPRESS-G USE): der Kasten der Entität um eine Pille „schema.definition“,\n"
                          "beide durchgezogen.  Zwei Teile (Kasten, Pille), weil das Linienmuster je Shape gilt.", False))
    ms.append(interschema("referenced_entity", "Referenced entity",
                          T("Referenzierte Entität", "Referenced entity", "Entidad referenciada", "Entità referenziata", "Entité référencée"),
                          T("Eine Entität aus einem anderen Schema, nur verwiesen mit REFERENCE: Schema und Name in der gestrichelten Pille.",
                            "An entity from another schema, only referenced with REFERENCE: schema and name in the dashed pill.",
                            "Una entidad de otro esquema, solo referenciada con REFERENCE: esquema y nombre en la píldora discontinua.",
                            "Un'entità di un altro schema, solo referenziata con REFERENCE: schema e nome nella pillola tratteggiata.",
                            "Une entité d'un autre schéma, seulement référencée avec REFERENCE : schéma et nom dans la pilule pointillée."),
                          kw("REFERENCE, Entität, Schema, Verweis, schemaübergreifend, EXPRESS-G",
                             "REFERENCE, entity, schema, reference, inter-schema, EXPRESS-G",
                             "REFERENCE, entidad, esquema, referencia", "REFERENCE, entità, schema, riferimento", "REFERENCE, entité, schéma, renvoi"),
                          "Referenzierte Entität (SH-279, EXPRESS-G REFERENCE): der Kasten der Entität um eine gestrichelte Pille\n"
                          "„schema.definition“.  Deutung, welche Linie gestrichelt ist: die Pille, der Kasten bleibt der einer Entität.", True))
    ms.append(box("page_reference", "Page reference",
                  T("Verweis auf Seite", "To-page reference", "Referencia a página", "Riferimento a pagina", "Renvoi vers une page"),
                  T("Die Linie geht auf einer anderen Seite weiter: Seite und Nummer des Ziels, dahinter der Name der Definition.",
                    "The line continues on another page: page and number of the target, then the name of the definition.",
                    "La línea continúa en otra página: página y número del destino, después el nombre de la definición.",
                    "La linea continua in un'altra pagina: pagina e numero della destinazione, poi il nome della definizione.",
                    "La ligne continue sur une autre page : page et numéro de la cible, puis le nom de la définition."),
                  kw("Seitenverweis, Referenz, Seite, Verweis, Pille, EXPRESS-G", "page reference, to page, reference, page, pill, EXPRESS-G",
                     "referencia, página, píldora", "riferimento, pagina, pillola", "renvoi, page, pilule"),
                  "Verweis auf Seite (SH-279, EXPRESS-G Seitenverweis; Visio: To-Page-Referenz): eine Pille (runde Enden), darin\n"
                  "„Seite,Nummer Name“: Seite und Nummer des Ziels, dahinter der Name der Definition.",
                  c.same("2,1 Name"), rounded=True, size=(25, 8, 1.0, 0.3), cats="EXPRESS-G;Reference"))
    ms.append(box("from_page_reference", "From-page reference",
                  T("Verweis von Seite", "From-page reference", "Referencia desde página", "Riferimento da pagina", "Renvoi depuis une page"),
                  T("Das Ziel von Verweisen anderer Seiten an der Definition: Seite und Nummer, in Klammern die Seiten, die verweisen.",
                    "The target of references from other pages at the definition: page and number, in parentheses the pages that refer.",
                    "El destino de referencias de otras páginas en la definición: página y número, entre paréntesis las páginas que remiten.",
                    "La destinazione dei riferimenti di altre pagine presso la definizione: pagina e numero, tra parentesi le pagine che rimandano.",
                    "La cible des renvois d'autres pages à la définition : page et numéro, entre parenthèses les pages qui renvoient."),
                  kw("Seitenverweis, Ziel, Referenz, Seite, Pille, EXPRESS-G", "page reference, from page, target, reference, pill, EXPRESS-G",
                     "referencia, destino, página, píldora", "riferimento, destinazione, pagina, pillola", "renvoi, cible, page, pilule"),
                  "Verweis von Seite (SH-279, EXPRESS-G Seitenverweis; Visio: From-Page-Referenz): eine Pille (runde Enden) an\n"
                  "der Definition, darin „Seite,Nummer (Seiten, …)“: die Seiten, von denen verwiesen wird.",
                  c.same("1,1 (2,3)"), rounded=True, size=(25, 8, 1.0, 0.3), cats="EXPRESS-G;Reference"))
    sc = box("schema", "Schema",
             T("Schema", "Schema", "Esquema", "Schema", "Schéma"),
             T("Ein Schema im Schema-Diagramm: der Name oben; USE- und REFERENCE-Linien verbinden die Schemas.",
               "A schema in a schema-level diagram: the name at the top; USE and REFERENCE lines join the schemas.",
               "Un esquema en un diagrama de esquemas: el nombre arriba; las líneas USE y REFERENCE unen los esquemas.",
               "Uno schema in un diagramma di schemi: il nome in alto; le linee USE e REFERENCE collegano gli schemi.",
               "Un schéma dans un diagramme de schémas : le nom en haut ; des lignes USE et REFERENCE relient les schémas."),
             kw("Schema, SCHEMA, Schema-Diagramm, USE, REFERENCE, EXPRESS-G", "schema, SCHEMA, schema-level diagram, USE, REFERENCE, EXPRESS-G",
                "esquema, SCHEMA, diagrama de esquemas", "schema, SCHEMA, diagramma di schemi", "schéma, SCHEMA, diagramme de schémas"),
             "Schema (SH-279, EXPRESS-G): ein Kasten mit einer waagrechten Linie auf halber Höhe, der Name in der oberen\n"
             "Hälfte.",
             T("schema", "schema", "esquema", "schema", "schéma"), size=(40, 20, 1.5, 0.75), cats="EXPRESS-G;Schema")
    bp.text_block(sc, 0.04, 0.5, 0.96, 1)
    sc.geom([moveto("0", "Height*0.5"), lineto("Width", "Height*0.5")], nofill=True, comment="die waagrechte Linie")
    ms.append(sc)
    return ms


ORDER = ["entity", "simple_type", "defined_type", "select_type", "enumeration_type", "relationship", "optional_relationship",
         "subtype_relationship", "supertype_mark", "cardinality", "inverse_cardinality", "label", "used_entity", "referenced_entity",
         "page_reference", "from_page_reference", "schema"]

HEAD = dict(stencil="EXPRESS-G", file=FOLDER, category="software", quick=4,
            name=T("EXPRESS-G", "EXPRESS-G", "EXPRESS-G", "EXPRESS-G", "EXPRESS-G"),
            comment="EXPRESS-G (SH-279, JD43): Schema- und Entitätsdiagramme nach ISO 10303-11 Anhang D, neu gezeichnet;\n"
                    "Linien aus der Verbinder-Liste (gestrichelt und durchgezogen in jedem Design unterscheidbar), Marken an den\n"
                    "Linien als Text in der Schrift der Verbinder.")

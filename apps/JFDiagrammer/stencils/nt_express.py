#!/usr/bin/env python3
# nt_express.py -- (JD43) the masters of the EXPRESS-G stencil (SH-279, stencils/express_g), written by
# make_notations.py.  EXPRESS-G after ISO 10303-11 Annex D, drawn anew (F2): definition symbols are
# boxes (entity solid; simple types solid with a double line at the right end; defined, select and
# enumeration types dashed, select with the double line at the left end, enumeration at the right),
# relationships are lines with an open circle at the end they point to (normal solid, optional
# dashed, subtype/supertype thick), references are rounded boxes.  A line notation: every line from
# the connector list (nt_common.lined), so solid and dashed stay apart in every design.

import nt_common as c
from nt_common import T, kw, q, n, W, H, lineto, moveto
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
        m.u("R", "MIN(Height*0.5,3 mm)", "MIN(Height*0.5,0.12 in)", "der Halbmesser der Ecken")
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


def masters():
    ms = []
    ms.append(box("entity", "Entity",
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
    ms.append(relationship("relationship", "Relationship",
                           T("Normale Beziehung", "Relationship", "Relación", "Relazione", "Relation"),
                           T("Ein Attribut: die Linie vom Besitzer zum Typ, der Kreis am Typ; die Art wählen Sie im Kontextmenü.",
                             "An attribute: the line from the owner to the type, the circle at the type; choose the kind in the context menu.",
                             "Un atributo: la línea del propietario al tipo, el círculo en el tipo; elija el tipo en el menú contextual.",
                             "Un attributo: la linea dal proprietario al tipo, il cerchio sul tipo; scegli il tipo nel menu contestuale.",
                             "Un attribut : la ligne du propriétaire au type, le cercle au type ; choisissez le type dans le menu contextuel."),
                           kw("Beziehung, Attribut, Linie, Kreis, EXPRESS-G", "relationship, attribute, line, circle, EXPRESS-G",
                              "relación, atributo, línea, círculo", "relazione, attributo, linea, cerchio", "relation, attribut, ligne, cercle"),
                           "Normale Beziehung (SH-279, EXPRESS-G): dynamischer Verbinder, der offene Kreis (Linienende 41) am Ende;\n"
                           "die Art (normal durchgezogen, optional gestrichelt, Untertyp dick) im Kontextmenü.", 0))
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
    ms.append(box("page_reference", "Page reference",
                  T("Seitenverweis", "Page reference", "Referencia de página", "Riferimento di pagina", "Renvoi de page"),
                  T("Verweis auf eine Definition auf einer anderen Seite: Seite und Verweisnummer.",
                    "Reference to a definition on another page: page and reference number.",
                    "Referencia a una definición en otra página: página y número de referencia.",
                    "Riferimento a una definizione in un'altra pagina: pagina e numero di riferimento.",
                    "Renvoi vers une définition sur une autre page : page et numéro de renvoi."),
                  kw("Seitenverweis, Referenz, Seite, Verweis, EXPRESS-G", "page reference, reference, page, EXPRESS-G",
                     "referencia, página", "riferimento, pagina", "renvoi, page"),
                  "Seitenverweis (SH-279, EXPRESS-G): ein Kasten mit runden Ecken, darin Seite und Verweisnummer.",
                  c.same("2,1"), rounded=True, size=(20, 8, 0.8, 0.3), cats="EXPRESS-G;Reference"))
    return ms


ORDER = ["entity", "simple_type", "defined_type", "select_type", "enumeration_type", "relationship", "subtype_relationship",
         "page_reference"]

HEAD = dict(stencil="EXPRESS-G", file=FOLDER, category="software", quick=4,
            name=T("EXPRESS-G", "EXPRESS-G", "EXPRESS-G", "EXPRESS-G", "EXPRESS-G"),
            comment="EXPRESS-G (SH-279, JD43): Schema- und Entitätsdiagramme nach ISO 10303-11 Anhang D, neu gezeichnet;\n"
                    "Linien aus der Verbinder-Liste (gestrichelt und durchgezogen in jedem Design unterscheidbar).")

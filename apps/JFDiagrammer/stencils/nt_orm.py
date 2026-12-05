#!/usr/bin/env python3
# nt_orm.py -- (JD43) the masters of the ORM stencil (SH-281, stencils/orm), written by
# make_notations.py.  Object Role Modeling in the ORM 2 notation (Halpin), drawn anew (F2): object
# types are soft rectangles (entity types solid, value types dashed), a fact type is a row of role
# boxes, role connectors run from a role to its object type, constraints are bars over roles
# (internal uniqueness) and small circles with a mark (external constraints).  A line notation:
# every line from the connector list (nt_common.lined).
#
# Fact types are one shape with up to eight role boxes (shape data "Rollen", the boxes are Width/N
# or Height/N each), not a list of role shapes (JD10): Visio drops a list from our stencil without
# its items (JD29), a fact type would arrive empty; the role boxes of one shape arrive whole in both
# programs.  Each role has two connection points (above and below, or left and right).

import nt_common as c
from nt_common import BM, Part, T, kw, q, n, W, H, ellipse, lineto, moveto
import bp_common as bp

FOLDER = "orm"
MAXR = 8


def object_type(file, nameu, names, prompts, keys, comment, text, dashed):
    m = c.lined(file, nameu, names, prompts, keys, comment, text)
    bp.box(m, 25, 12, 1.0, 0.5)
    bp.text_block(m, 0.05, 0.05, 0.95, 0.95)
    m.cells(ObjType="1")
    if dashed:
        m.cell("LinePattern", "2")
    m.u("msvShapeCategories", q("ORM;ObjectType"))
    m.u("R", "MIN(Height*0.3,2.5 mm)", "MIN(Height*0.3,0.1 in)", "der Halbmesser der Ecken")
    m.geom(c.soft_rect())
    m.conn(bp.conn4())
    return m


DIR_LABEL = T("Ausrichtung", "Orientation", "Orientación", "Orientamento", "Orientation")
DIR_PROMPT = T("Rollen nebeneinander oder untereinander", "Roles side by side or one above the other",
               "Roles uno al lado del otro o uno encima del otro", "Ruoli affiancati o uno sopra l'altro",
               "Rôles côte à côte ou l'un au-dessus de l'autre")
DIRS = [T("Waagrecht", "Horizontal", "Horizontal", "Orizzontale", "Horizontale"),
        T("Senkrecht", "Vertical", "Vertical", "Verticale", "Verticale")]


ROLES_MENU = T("Rollen", "Roles", "Roles", "Ruoli", "Rôles")


def fact_type(file, nameu, names, prompts, keys, comment, roles, vertical=False):
    m = c.lined(file, nameu, names, prompts, keys, comment,
                T("… hat …", "… has …", "… tiene …", "… ha …", "… a …"))
    # the size follows the roles: N boxes of RW x RH side by side (or one above the other); dragging
    # the shape larger replaces the formulas by lengths, as in Visio
    m.cell("Width", "IF(User.V=1,User.RH,User.RW*User.N)")
    m.cell("Height", "IF(User.V=1,User.RW*User.N,User.RH)")
    m.size = (f"{n(4 if vertical else 6 * roles)} mm x {n(6 * roles if vertical else 4)} mm",
              f"{n(0.16 if vertical else 0.24 * roles)} in x {n(0.24 * roles if vertical else 0.16)} in")
    m.cells(ObjType="1")
    # the reading below the roles (horizontal) or beside them (vertical), in the font of the connector list
    m.cells(TxtWidth=("30 mm", "1.25 in"), TxtHeight=("6 mm", "0.25 in"), TxtPinX="IF(User.V=1,Width+1 mm,Width*0.5)",
            TxtPinY="IF(User.V=1,Height*0.5,-1 mm)", TxtLocPinX="IF(User.V=1,0,TxtWidth*0.5)", TxtLocPinY="IF(User.V=1,TxtHeight*0.5,TxtHeight)",
            VerticalAlign="IF(User.V=1,1,0)")
    m.raw("[Paragraph]\nRow  HorzAlign = IF(User.V=1,0,1)")
    m.u("msvShapeCategories", q("ORM;FactType"))
    m.u("RW", "6 mm", "0.24 in", "die lange Seite eines Rollenkastens")
    m.u("RH", "4 mm", "0.16 in", "die kurze Seite eines Rollenkastens")
    m.prop(name="Roles", label=T("Rollen", "Roles", "Roles", "Ruoli", "Rôles"),
           prompt=T("Die Zahl der Rollen (1 bis 8)", "The number of roles (1 to 8)", "El número de roles (1 a 8)",
                    "Il numero di ruoli (da 1 a 8)", "Le nombre de rôles (1 à 8)"), type=2, value=str(roles))
    m.u("N", f"MIN(MAX(INT(Prop.Roles),1),{MAXR})", None, "die Zahl der Rollen")
    m.act(name="Roles", menu=ROLES_MENU)
    for k in range(1, 5):
        m.act(name=f"Roles{k}", menu=c.same(str(k)), action=f"SETF(GETREF(Prop.Roles),{k})", checked=f"User.N={k}", flyout=True)
    m.choice("Dir", DIR_LABEL, DIR_PROMPT, DIRS, default=1 if vertical else 0)
    m.u("V", "User.Dir")
    m.geom(c.RECT)
    rows = []
    for k in range(1, MAXR):
        rows += [moveto(f"Width*MIN({k},User.N)/User.N", "0"), lineto(f"Width*MIN({k},User.N)/User.N", "Height")]
    m.geom(rows, nofill=True, noshow="User.V=1", comment="die Trennlinien waagrecht nebeneinander liegender Rollen (über N auf dem Rand)")
    rows = []
    for k in range(1, MAXR):
        rows += [moveto("0", f"Height-Height*MIN({k},User.N)/User.N"), lineto("Width", f"Height-Height*MIN({k},User.N)/User.N")]
    m.geom(rows, nofill=True, noshow="User.V<>1", comment="die Trennlinien untereinander liegender Rollen")
    # the two ends (first role outside, last role outside), then per role the two long sides
    pts = [("IF(User.V=1,Width*0.5,0)", "IF(User.V=1,Height,Height*0.5)", "IF(User.V=1,0,1)", "IF(User.V=1,-1,0)"),
           ("IF(User.V=1,Width*0.5,Width)", "IF(User.V=1,0,Height*0.5)", "IF(User.V=1,0,-1)", "IF(User.V=1,1,0)")]
    for k in range(1, MAXR + 1):
        f = f"(MIN({k},User.N)-0.5)/User.N"
        pts.append((f"IF(User.V=1,0,Width*{f})", f"IF(User.V=1,Height-Height*{f},Height)", "IF(User.V=1,1,0)", "IF(User.V=1,0,-1)"))
        pts.append((f"IF(User.V=1,Width,Width*{f})", f"IF(User.V=1,Height-Height*{f},0)", "IF(User.V=1,-1,0)", "IF(User.V=1,0,1)"))
    m.conn(pts)
    return m


def role_link(file, nameu, names, prompts, keys, comment, mandatory):
    m = bp.link(file, nameu, names, prompts, keys, comment, begin="IF(Prop.Mandatory,42,0)", route=2)
    m.sections = [s for s in m.sections if not s.startswith("[Geometry]")]
    m.geom(["RelMoveTo  X = 0; Y = 0\n", "RelLineTo  X = 1; Y = 1\n"], nofill=True)
    m.cell("BeginArrowSize", "2")
    m.u("msvShapeCategories", q("ORM;RoleConnector"))
    m.switch("Mandatory", T("Pflichtrolle", "Mandatory", "Obligatorio", "Obbligatorio", "Obligatoire"),
             T("Jede Instanz des Objekttyps spielt diese Rolle (Punkt an der Rolle)",
               "Every instance of the object type plays this role (dot at the role)",
               "Toda instancia del tipo de objeto desempeña este rol (punto en el rol)",
               "Ogni istanza del tipo di oggetto svolge questo ruolo (punto sul ruolo)",
               "Chaque instance du type d'objet joue ce rôle (point au rôle)"), default=mandatory)
    return m


def uniqueness(file, nameu, names, prompts, keys, comment, preferred):
    m = c.lined(file, nameu, names, prompts, keys, comment)
    bp.box(m, 6, 2, 0.24, 0.08)
    m.cells(ObjType="4", HideText="TRUE")
    m.u("msvShapeCategories", q("ORM;Constraint"))
    m.switch("Preferred", T("Bevorzugter Bezeichner", "Preferred identifier", "Identificador preferido", "Identificatore preferito",
                            "Identifiant préféré"),
             T("Die Einschränkung identifiziert den Objekttyp (Doppelstrich)", "The constraint identifies the object type (double bar)",
               "La restricción identifica el tipo de objeto (doble barra)", "Il vincolo identifica il tipo di oggetto (doppia barra)",
               "La contrainte identifie le type d'objet (double barre)"), default=preferred)
    m.geom([moveto("0.4 mm", "Height*0.5"), lineto("Width-0.4 mm", "Height*0.5")], nofill=True, noshow="Prop.Preferred",
           comment="der Strich")
    m.geom([moveto("0.4 mm", "Height*0.25"), lineto("Width-0.4 mm", "Height*0.25"), moveto("0.4 mm", "Height*0.75"),
            lineto("Width-0.4 mm", "Height*0.75")], nofill=True, noshow="NOT(Prop.Preferred)", comment="der Doppelstrich")
    m.conn([])
    return m


def external(file, nameu, names, prompts, keys, comment, marks):
    """an external constraint: a circle (6 mm) with its mark (rows, NoFill unless filled)"""
    m = c.lined(file, nameu, names, prompts, keys, comment)
    bp.box(m, 6, 6, 0.24, 0.24)
    m.cells(ObjType="1", HideText="TRUE")
    m.u("msvShapeCategories", q("ORM;Constraint"))
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")])
    for rows, filled in marks:
        m.geom(rows, nofill=not filled)
    m.conn([("Width*0.5", "0", 0, 1), ("Width", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("0", "Height*0.5", 1, 0)])
    return m


def cross(k=0.3):
    a, b = n(0.5 - k), n(0.5 + k)
    return [moveto(f"Width*{a}", f"Height*{a}"), lineto(f"Width*{b}", f"Height*{b}"), moveto(f"Width*{a}", f"Height*{b}"),
            lineto(f"Width*{b}", f"Height*{a}")]


def masters():
    ms = []
    ms.append(object_type("entity_type", "Entity type",
                          T("Entität", "Entity type", "Tipo de entidad", "Tipo di entità", "Type d'entité"),
                          T("Ein Objekttyp, dessen Instanzen über einen Referenzmodus bezeichnet werden.",
                            "An object type whose instances are identified by a reference mode.",
                            "Un tipo de objeto cuyas instancias se identifican mediante un modo de referencia.",
                            "Un tipo di oggetto le cui istanze sono identificate da una modalità di riferimento.",
                            "Un type d'objet dont les instances sont identifiées par un mode de référence."),
                          kw("Entität, Objekttyp, ORM, NIAM, Referenzmodus", "entity type, object type, ORM, NIAM, reference mode",
                             "tipo de entidad, tipo de objeto, ORM", "tipo di entità, tipo di oggetto, ORM", "type d'entité, type d'objet, ORM"),
                          "Entität (SH-281, ORM 2): ein Kasten mit runden Ecken, durchgezogen; darin Name und Referenzmodus.",
                          T("Person\n(.Nr)", "Person\n(.id)", "Persona\n(.id)", "Persona\n(.id)", "Personne\n(.id)"), False))
    ms.append(object_type("value_type", "Value type",
                          T("Wert", "Value type", "Tipo de valor", "Tipo di valore", "Type de valeur"),
                          T("Ein Objekttyp aus Werten, etwa Namen oder Zahlen.", "An object type of values, such as names or numbers.",
                            "Un tipo de objeto de valores, como nombres o números.", "Un tipo di oggetto di valori, come nomi o numeri.",
                            "Un type d'objet fait de valeurs, comme des noms ou des nombres."),
                          kw("Wert, Werttyp, Objekttyp, ORM, gestrichelt", "value type, value, object type, ORM, dashed",
                             "tipo de valor, valor, ORM", "tipo di valore, valore, ORM", "type de valeur, valeur, ORM"),
                          "Wert (SH-281, ORM 2): ein gestrichelter Kasten mit runden Ecken.",
                          T("Name", "Name", "Nombre", "Nome", "Nom"), True))
    keys = kw("Faktentyp, Rolle, Prädikat, ORM, binär", "fact type, role, predicate, ORM, binary", "tipo de hecho, rol, predicado, ORM",
              "tipo di fatto, ruolo, predicato, ORM", "type de fait, rôle, prédicat, ORM")
    ms.append(fact_type("binary", "Binary fact type",
                        T("Binär", "Binary", "Binario", "Binario", "Binaire"),
                        T("Ein Faktentyp mit zwei Rollen; die Zahl der Rollen und die Ausrichtung stehen in den Shape-Daten.",
                          "A fact type with two roles; the number of roles and the orientation are in the shape data.",
                          "Un tipo de hecho con dos roles; el número de roles y la orientación están en los datos de forma.",
                          "Un tipo di fatto con due ruoli; il numero di ruoli e l'orientamento sono nei dati forma.",
                          "Un type de fait à deux rôles ; le nombre de rôles et l'orientation sont dans les données de forme."),
                        keys, "Binär (SH-281, ORM 2): ein Faktentyp aus zwei Rollenkästen; Rollen 1-8 und Ausrichtung in den\n"
                              "Shape-Daten (Rollen 1-4 auch im Kontextmenü), die Größe folgt ihnen; die Lesart darunter.  Verbindungspunkte:\n"
                              "1 und 2 die Enden (vor der ersten, hinter der letzten Rolle), dann je Rolle oben und unten (senkrecht:\n"
                              "links, rechts).",
                        2))
    ms.append(role_link("role_link", "Role connector",
                        T("Rollenverbinder", "Role connector", "Conector de rol", "Connettore di ruolo", "Connecteur de rôle"),
                        T("Die Linie von einer Rolle zu ihrem Objekttyp; Pflichtrolle im Kontextmenü.",
                          "The line from a role to its object type; mandatory in the context menu.",
                          "La línea de un rol a su tipo de objeto; obligatorio en el menú contextual.",
                          "La linea da un ruolo al suo tipo di oggetto; obbligatorio nel menu contestuale.",
                          "La ligne d'un rôle à son type d'objet ; obligatoire dans le menu contextuel."),
                        kw("Rollenverbinder, Rolle, Linie, Pflicht, ORM", "role connector, role, line, mandatory, ORM",
                           "conector de rol, línea, obligatorio", "connettore di ruolo, linea, obbligatorio", "connecteur de rôle, ligne, obligatoire"),
                        "Rollenverbinder (SH-281, ORM 2): gerader dynamischer Verbinder von der Rolle (Anfang) zum Objekttyp (Ende);\n"
                        "Pflichtrolle: der gefüllte Punkt (Linienende 42) an der Rolle (ORM 2, wie NORMA).", False))
    ms.append(uniqueness("uniqueness", "Uniqueness constraint",
                         T("Eindeutigkeitseinschränkung", "Uniqueness constraint", "Restricción de unicidad", "Vincolo di unicità",
                           "Contrainte d'unicité"),
                         T("Der Strich über den Rollen, deren Kombination eindeutig ist; ziehen Sie ihn so breit wie die Rollen.",
                           "The bar over the roles whose combination is unique; stretch it as wide as the roles.",
                           "La barra sobre los roles cuya combinación es única; estírela tan ancha como los roles.",
                           "La barra sopra i ruoli la cui combinazione è unica; allungala quanto i ruoli.",
                           "La barre au-dessus des rôles dont la combinaison est unique ; étirez-la sur la largeur des rôles."),
                         kw("Eindeutigkeit, Einschränkung, Strich, Schlüssel, ORM", "uniqueness, constraint, bar, key, ORM",
                            "unicidad, restricción, barra", "unicità, vincolo, barra", "unicité, contrainte, barre"),
                         "Eindeutigkeitseinschränkung (SH-281, ORM 2): ein Strich über den Rollen (6 mm = eine Rolle); bevorzugter\n"
                         "Bezeichner: der Doppelstrich (Schalter).", False))
    ms.append(external("exclusion", "Exclusion constraint",
                       T("Ausschlusseinschränkung", "Exclusion constraint", "Restricción de exclusión", "Vincolo di esclusione",
                         "Contrainte d'exclusion"),
                       T("Die verbundenen Rollen schließen sich aus (Kreis mit Kreuz).", "The connected roles exclude each other (circle with a cross).",
                         "Los roles conectados se excluyen (círculo con aspa).", "I ruoli collegati si escludono (cerchio con croce).",
                         "Les rôles reliés s'excluent (cercle avec une croix)."),
                       kw("Ausschluss, Einschränkung, Kreis, Kreuz, ORM", "exclusion, constraint, circle, cross, ORM",
                          "exclusión, restricción, círculo", "esclusione, vincolo, cerchio", "exclusion, contrainte, cercle"),
                       "Ausschlusseinschränkung (SH-281, ORM 2): ein Kreis mit Kreuz.", [(cross(), False)]))
    return ms


ORDER = ["entity_type", "value_type", "binary", "role_link", "uniqueness", "exclusion"]

HEAD = dict(stencil="ORM Diagram", file=FOLDER, category="software", quick=4,
            name=T("ORM-Diagramm", "ORM diagram", "Diagrama ORM", "Diagramma ORM", "Diagramme ORM"),
            comment="ORM-Diagramm (SH-281, JD43): konzeptionelle Datenmodelle in der ORM-2-Notation (Halpin), neu gezeichnet:\n"
                    "Objekttypen, Faktentypen aus Rollenkästen, Rollenverbinder und Einschränkungen.")

#!/usr/bin/env python3
# nt_orm.py -- (JD43) the masters of the ORM stencil (SH-281, stencils/orm), written by
# make_notations.py.  Object Role Modeling in the ORM 2 notation (Halpin), drawn anew (F2): object
# types are soft rectangles (entity types solid, value types dashed), a fact type is a row of role
# boxes, role connectors run from a role to its object type, constraints are bars over roles
# (internal uniqueness) and small circles with a mark (external constraints), joined to their roles
# by dotted constraint connectors (subset: dashed, with the arrowhead at the superset end).  A line
# notation: every line from the connector list (nt_common.lined).
#
# Fact types are one shape with up to eight role boxes (shape data "Rollen", the boxes are Width/N
# or Height/N each), not a list of role shapes (JD10): Visio drops a list from our stencil without
# its items (JD29), a fact type would arrive empty; the role boxes of one shape arrive whole in both
# programs.  Each role has two connection points (above and below, or left and right).
#
# Marks of the constraint circles are geometry, not text (⊆ and = as lines): a font could draw them
# otherwise.  Filled dots (inclusive-or, ring constraints) are a part filled in the line colour, the
# group draws its circle behind it (DisplayMode 1).

import math

import nt_common as c
from nt_common import BM, Part, T, kw, q, n, W, H, arcto, ellipse, lineto, moveto
import bp_common as bp

FOLDER = "orm"
MAXR = 8
LIGHT = bp.LIGHT


def kws(de, en, es, it, fr):
    """the keywords of an ORM master: its own words, then ORM"""
    return kw(de + ", ORM", en + ", ORM", es + ", ORM", it + ", ORM", fr + ", ORM")


# ------------------------------------------------------------------------------- object types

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


# ------------------------------------------------------------------------------- fact types

DIR_LABEL = T("Ausrichtung", "Orientation", "Orientación", "Orientamento", "Orientation")
DIR_PROMPT = T("Rollen nebeneinander oder untereinander", "Roles side by side or one above the other",
               "Roles uno al lado del otro o uno encima del otro", "Ruoli affiancati o uno sopra l'altro",
               "Rôles côte à côte ou l'un au-dessus de l'autre")
DIRS = [T("Waagrecht", "Horizontal", "Horizontal", "Orizzontale", "Horizontale"),
        T("Senkrecht", "Vertical", "Vertical", "Verticale", "Verticale")]

ROLES_MENU = T("Rollen", "Roles", "Roles", "Ruoli", "Rôles")
ROLES_PROMPT = T("Die Zahl der Rollen (1 bis 8)", "The number of roles (1 to 8)", "El número de roles (1 a 8)",
                 "Il numero di ruoli (da 1 a 8)", "Le nombre de rôles (1 à 8)")


def roles_rows(m, roles):
    """shape data Rollen (1 .. 8), User.N and the context menu Rollen › 1 .. 4"""
    m.prop(name="Roles", label=ROLES_MENU, prompt=ROLES_PROMPT, type=2, value=str(roles))
    m.u("N", f"MIN(MAX(INT(Prop.Roles),1),{MAXR})", None, "die Zahl der Rollen")
    m.act(name="Roles", menu=ROLES_MENU)
    for k in range(1, 5):
        m.act(name=f"Roles{k}", menu=c.same(str(k)), action=f"SETF(GETREF(Prop.Roles),{k})", checked=f"User.N={k}", flyout=True)


def fact_type(file, nameu, names, prompts, keys, comment, roles, vertical=False, text=None):
    m = c.lined(file, nameu, names, prompts, keys, comment,
                text or T("… hat …", "… has …", "… tiene …", "… ha …", "… a …"))
    # the size follows the roles: N boxes of RW x RH side by side (or one above the other); dragging
    # the shape larger replaces the formulas by lengths, as in Visio
    m.cell("Width", "IF(User.V=1,User.RH,User.RW*User.N)")
    m.cell("Height", "IF(User.V=1,User.RW*User.N,User.RH)")
    m.size = (f"{n(4 if vertical else 6 * roles)} mm x {n(6 * roles if vertical else 4)} mm",
              f"{n(0.16 if vertical else 0.24 * roles)} in x {n(0.24 * roles if vertical else 0.16)} in")
    m.cells(ObjType="1")
    # the reading below the roles (horizontal) or beside them (vertical), in the font of the connector list
    m.cells(TxtWidth=("MAX(50 mm,Width+10 mm)", "MAX(2 in,Width+0.4 in)"), TxtHeight=("6 mm", "0.25 in"), TxtPinX="IF(User.V=1,Width+1 mm,Width*0.5)",
            TxtPinY="IF(User.V=1,Height*0.5,-1 mm)", TxtLocPinX="IF(User.V=1,0,TxtWidth*0.5)", TxtLocPinY="IF(User.V=1,TxtHeight*0.5,TxtHeight)",
            VerticalAlign="IF(User.V=1,1,0)")
    m.raw("[Paragraph]\nRow  HorzAlign = IF(User.V=1,0,1)")
    m.u("msvShapeCategories", q("ORM;FactType"))
    m.u("RW", "6 mm", "0.24 in", "die lange Seite eines Rollenkastens")
    m.u("RH", "4 mm", "0.16 in", "die kurze Seite eines Rollenkastens")
    roles_rows(m, roles)
    m.choice("Dir", DIR_LABEL, DIR_PROMPT, DIRS, default=1 if vertical else 0)
    m.u("V", "User.Dir")
    m.geom(c.RECT)
    # one section per divider, hidden from N on: dividers stacked on the border drew it thicker
    for k in range(1, MAXR):
        m.geom([moveto(f"Width*{k}/User.N", "0"), lineto(f"Width*{k}/User.N", "Height")], nofill=True,
               noshow=f"OR(User.V=1,User.N<={k})", comment=f"die Trennlinie hinter Rolle {k} (waagrecht nebeneinander)" if k == 1 else None)
    for k in range(1, MAXR):
        m.geom([moveto("0", f"Height-Height*{k}/User.N"), lineto("Width", f"Height-Height*{k}/User.N")], nofill=True,
               noshow=f"OR(User.V<>1,User.N<={k})", comment=f"die Trennlinie unter Rolle {k} (untereinander)" if k == 1 else None)
    # the two ends (first role outside, last role outside), then per role the two long sides
    pts = [("IF(User.V=1,Width*0.5,0)", "IF(User.V=1,Height,Height*0.5)", "IF(User.V=1,0,1)", "IF(User.V=1,-1,0)"),
           ("IF(User.V=1,Width*0.5,Width)", "IF(User.V=1,0,Height*0.5)", "IF(User.V=1,0,-1)", "IF(User.V=1,1,0)")]
    for k in range(1, MAXR + 1):
        f = f"(MIN({k},User.N)-0.5)/User.N"
        pts.append((f"IF(User.V=1,0,Width*{f})", f"IF(User.V=1,Height-Height*{f},Height)", "IF(User.V=1,1,0)", "IF(User.V=1,0,-1)"))
        pts.append((f"IF(User.V=1,Width,Width*{f})", f"IF(User.V=1,Height-Height*{f},0)", "IF(User.V=1,-1,0)", "IF(User.V=1,0,1)"))
    m.conn(pts)
    return m


def name_part(text):
    """the name of an objectified fact type above its box: a text in the font of the lined masters
    (dark, as the reading), over an invisible box (the renderer draws the text of a part with geometry)"""
    p = Part("Name", text=text, text_style="Normal")
    p.cells([("QuickStyleType", "3"), ("QuickStyleFontMatrix", "1"), ("TxtPinX", "Width*0.5"), ("TxtPinY", "Height+3 mm"),
             ("TxtWidth", "MAX(40 mm,Width)"), ("TxtHeight", "6 mm"), ("TxtLocPinX", "TxtWidth*0.5"), ("TxtLocPinY", "TxtHeight*0.5"),
             ("VerticalAlign", "2"), ("TopMargin", "0 mm"), ("BottomMargin", "0.5 mm")])
    p.raw("[Paragraph]\nRow  HorzAlign = 1")
    p.geom(bp.poly([("0", "Height"), ("Width", "Height"), ("Width", "Height+6 mm"), ("0", "Height+6 mm")]), nofill=True, noline=True)
    return p


def objectified(file, nameu, names, prompts, keys, comment, roles, name, reading):
    """a nested (objectified) fact type: the role boxes in a soft rectangle, the name in quotes above it
    (part Name), the reading below"""
    m = c.lined(file, nameu, names, prompts, keys, comment, reading)
    m.cell("Width", "User.RW*User.N+User.M*2")
    m.cell("Height", "User.RH+User.M*2")
    m.size = (f"{n(6 * roles + 6)} mm x 10 mm", f"{n(0.24 * roles + 0.24)} in x 0.4 in")
    m.cells(ObjType="1", DisplayMode="1")
    m.cells(TxtWidth=("MAX(50 mm,Width+10 mm)", "MAX(2 in,Width+0.4 in)"), TxtHeight=("6 mm", "0.25 in"), TxtPinX="Width*0.5", TxtPinY="-1 mm",
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight", VerticalAlign="0")
    m.raw("[Paragraph]\nRow  HorzAlign = 1")
    m.u("msvShapeCategories", q("ORM;FactType;ObjectType"))
    m.u("RW", "6 mm", "0.24 in", "die lange Seite eines Rollenkastens")
    m.u("RH", "4 mm", "0.16 in", "die kurze Seite eines Rollenkastens")
    m.u("M", "3 mm", "0.12 in", "der Abstand der Rollen vom runden Kasten")
    m.u("R", "MIN(Height*0.3,2.5 mm)", "MIN(Height*0.3,0.1 in)", "der Halbmesser der Ecken")
    roles_rows(m, roles)
    m.geom(c.soft_rect(), nofill=True, comment="der runde Kasten des objektivierten Faktentyps")
    x0, x1, y0, y1 = "User.M", "Width-User.M", "User.M", "Height-User.M"
    m.geom(bp.poly([(x0, y0), (x1, y0), (x1, y1), (x0, y1)]), comment="die Rollenkästen")
    for k in range(1, MAXR):
        x = f"User.M+(Width-User.M*2)*{k}/User.N"
        m.geom([moveto(x, y0), lineto(x, y1)], nofill=True, noshow=f"User.N<={k}",
               comment="die Trennlinien der Rollen, je ein Abschnitt (ab N verborgen)" if k == 1 else None)
    m.add(name_part(name))
    pts = bp.conn4()
    for k in range(1, MAXR + 1):
        x = f"User.M+(Width-User.M*2)*(MIN({k},User.N)-0.5)/User.N"
        pts.append((x, y0, 0, 1))
        pts.append((x, y1, 0, -1))
    m.conn(pts)
    return m


# ------------------------------------------------------------------------------- connectors

def straight(m):
    """the master's way: one straight segment from Begin to End"""
    m.sections = [s for s in m.sections if not s.startswith("[Geometry]")]
    m.geom(["RelMoveTo  X = 0; Y = 0\n", "RelLineTo  X = 1; Y = 1\n"], nofill=True)
    return m


def role_link(file, nameu, names, prompts, keys, comment, mandatory):
    m = straight(bp.link(file, nameu, names, prompts, keys, comment, begin="IF(Prop.Mandatory,42,0)", route=2))
    m.cell("BeginArrowSize", "2")
    m.u("msvShapeCategories", q("ORM;RoleConnector"))
    m.switch("Mandatory", T("Pflichtrolle", "Mandatory", "Obligatorio", "Obbligatorio", "Obligatoire"),
             T("Jede Instanz des Objekttyps spielt diese Rolle (Punkt an der Rolle)",
               "Every instance of the object type plays this role (dot at the role)",
               "Toda instancia del tipo de objeto desempeña este rol (punto en el rol)",
               "Ogni istanza del tipo di oggetto svolge questo ruolo (punto sul ruolo)",
               "Chaque instance du type d'objet joue ce rôle (point au rôle)"), default=mandatory)
    return m


def line_link(file, nameu, names, prompts, keys, comment, cats, end="0", pattern=None):
    m = straight(bp.link(file, nameu, names, prompts, keys, comment, end=end, pattern=pattern, route=2))
    if end != "0":
        m.cell("EndArrowSize", "2")
    m.u("msvShapeCategories", q(cats))
    return m


# ------------------------------------------------------------------------------- constraints

PREF_LABEL = T("Bevorzugter Bezeichner", "Preferred identifier", "Identificador preferido", "Identificatore preferito", "Identifiant préféré")
PREF_PROMPT = T("Die Einschränkung identifiziert den Objekttyp (Doppelstrich)", "The constraint identifies the object type (double bar)",
                "La restricción identifica el tipo de objeto (doble barra)", "Il vincolo identifica il tipo di oggetto (doppia barra)",
                "La contrainte identifie le type d'objet (double barre)")


def uniqueness(file, nameu, names, prompts, keys, comment, preferred):
    m = c.lined(file, nameu, names, prompts, keys, comment)
    bp.box(m, 6, 2, 0.24, 0.08)
    m.cells(ObjType="4", HideText="TRUE")
    m.u("msvShapeCategories", q("ORM;Constraint"))
    m.switch("Preferred", PREF_LABEL, PREF_PROMPT, default=preferred)
    m.geom([moveto("0.4 mm", "Height*0.5"), lineto("Width-0.4 mm", "Height*0.5")], nofill=True, noshow="Prop.Preferred",
           comment="der Strich")
    m.geom([moveto("0.4 mm", "Height*0.25"), lineto("Width-0.4 mm", "Height*0.25"), moveto("0.4 mm", "Height*0.75"),
            lineto("Width-0.4 mm", "Height*0.75")], nofill=True, noshow="NOT(Prop.Preferred)", comment="der Doppelstrich")
    m.conn([])
    return m


def dot(cx, cy, r):
    """a dot at the fractions cx, cy of the box with radius r (fraction of the width)"""
    return [ellipse(W(cx), H(cy), W(r), W(r))]


def dot_part(name, dots, fill="LineColor"):
    """a part with filled dots: (cx, cy, r, noshow or None) in fractions of the group; the line from the
    connector list, the fill the line colour (or `fill`)"""
    p = Part(name, line_style="Connector").cells(bp.LINES)
    p.cells([("FillForegnd", fill), ("FillBkgnd", "FillForegnd"), ("FillPattern", "1")])
    for cx, cy, r, noshow in dots:
        p.geom(dot(cx, cy, r), noshow=noshow)
    return p


def circle_constraint(file, nameu, names, prompts, keys, comment, marks=(), dots=(), switch=None, text=None):
    """an external constraint: a circle (6 mm) with its mark: marks are (rows, noshow) line sections,
    dots (cx, cy, r, noshow) filled in the line colour (a part); switch: (name, label, prompt, default);
    text: a value in the circle (7 pt) instead of a mark"""
    m = c.lined(file, nameu, names, prompts, keys, comment, text)
    bp.box(m, 6, 6, 0.24, 0.24)
    m.cells(ObjType="1")
    if text:
        m.cells(LeftMargin="0 mm", RightMargin="0 mm", TopMargin="0 mm", BottomMargin="0 mm")
        m.raw("[Character]\nRow  Size = 7 pt")
    else:
        m.cell("HideText", "TRUE")
    m.u("msvShapeCategories", q("ORM;Constraint"))
    if switch:
        name, label, prompt, default = switch
        m.switch(name, label, prompt, default=default)
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")])
    for rows, noshow in marks:
        m.geom(rows, nofill=True, noshow=noshow)
    if dots:
        m.cell("DisplayMode", "1")
        m.add(dot_part("Dot", dots))
    m.conn(c.DIAMOND_CONN)
    return m


def seg(x0, y0, x1, y1):
    return [moveto(W(x0), H(y0)), lineto(W(x1), H(y1))]


def cross(k=0.3536):
    """an X whose arms end on the circle (k = 0.5 * sin 45°)"""
    a, b = 0.5 - k, 0.5 + k
    return seg(a, a, b, b) + seg(a, b, b, a)


def chord(y):
    """a horizontal chord of the circle at the fraction y"""
    h = math.sqrt(max(0.25 - (y - 0.5) ** 2, 0.0))
    return seg(0.5 - h, y, 0.5 + h, y)


def subset_mark():
    """⊆ as lines: an arc open to the right over a bar"""
    return [moveto(W(0.66), H(0.7)), lineto(W(0.48), H(0.7)), arcto(W(0.48), H(0.42), "Height*0.14"), lineto(W(0.66), H(0.42))] + \
        seg(0.34, 0.29, 0.66, 0.29)


def text_constraint(file, nameu, names, prompts, keys, comment, text, size, cats="ORM;Constraint"):
    """a constraint written as a small text (frequency, value constraint): Text Only, dark in every design"""
    m = BM(file, nameu, names, prompts, keys, comment=comment, text=text, style="Text Only")
    bp.box(m, *size)
    m.cells(ObjType="4", VerticalAlign="1", LeftMargin="0.5 mm", RightMargin="0.5 mm", TopMargin="0 mm", BottomMargin="0 mm")
    m.u("msvShapeCategories", q(cats))
    m.raw("[Character]\nRow  Size = 8 pt")
    m.raw("[Paragraph]\nRow  HorzAlign = 1")
    m.geom(c.RECT, nofill=True, noline=True)
    m.conn(bp.conn4())
    return m


RING_LABEL = T("Art", "Kind", "Tipo", "Tipo", "Type")
RING_PROMPT = T("Die Art der Ringeinschränkung", "The kind of ring constraint", "El tipo de restricción de anillo",
                "Il tipo di vincolo ad anello", "Le type de contrainte d'anneau")
RINGS = [T("Irreflexiv", "Irreflexive", "Irreflexiva", "Irriflessivo", "Irréflexive"),
         T("Symmetrisch", "Symmetric", "Simétrica", "Simmetrico", "Symétrique"),
         T("Asymmetrisch", "Asymmetric", "Asimétrica", "Asimmetrico", "Asymétrique"),
         T("Antisymmetrisch", "Antisymmetric", "Antisimétrica", "Antisimmetrico", "Antisymétrique"),
         T("Azyklisch", "Acyclic", "Acíclica", "Aciclico", "Acyclique"),
         T("Intransitiv", "Intransitive", "Intransitiva", "Intransitivo", "Intransitive"),
         T("Transitiv", "Transitive", "Transitiva", "Transitivo", "Transitive")]


def ring(file, nameu, names, prompts, keys, comment):
    """the ring constraint icons of ORM 2: a ring (or a triangle) with dots on it and a stroke for
    "not"; the kind from the context menu"""
    m = c.lined(file, nameu, names, prompts, keys, comment)
    bp.box(m, 6, 6, 0.24, 0.24)
    m.cells(ObjType="1", HideText="TRUE", DisplayMode="1")
    m.u("msvShapeCategories", q("ORM;Constraint;Ring"))
    m.choice("Ring", RING_LABEL, RING_PROMPT, RINGS, default=0)
    r, d = 0.36, 0.085

    def on(a):
        return 0.5 + r * math.cos(math.radians(a)), 0.5 + r * math.sin(math.radians(a))

    tri = [(0.5, 0.88), (0.1, 0.18), (0.9, 0.18)]
    m.geom([ellipse("Width*0.5", "Height*0.5", W(r), H(r))], nofill=True, noshow="User.Ring>=5", comment="der Ring")
    m.geom(bp.fpoly(tri), nofill=True, noshow="User.Ring<5", comment="das Dreieck (intransitiv, transitiv)")
    m.geom(seg(0.5, 0.02, 0.5, 0.28), nofill=True, noshow="NOT(OR(User.Ring=0,User.Ring=2,User.Ring=3,User.Ring=4))",
           comment="der Strich unten am Ring (nicht)")
    m.geom(seg(0.5, 0.04, 0.5, 0.32), nofill=True, noshow="User.Ring<>5", comment="der Strich über der Basis des Dreiecks")
    left, right = on(180), on(0)
    dots = [(left[0], left[1], d, "NOT(OR(Sheet.1!User.Ring=0,Sheet.1!User.Ring=1,Sheet.1!User.Ring=2,Sheet.1!User.Ring=3))"),
            (right[0], right[1], d, "NOT(OR(Sheet.1!User.Ring=1,Sheet.1!User.Ring=2))")]
    for a in (90, 210, 330):
        x, y = on(a)
        dots.append((x, y, d, "Sheet.1!User.Ring<>4"))
    for x, y in tri:
        dots.append((x, y, d, "Sheet.1!User.Ring<5"))
    m.add(dot_part("Dot", dots))
    m.add(dot_part("Hollow", [(right[0], right[1], d, "Sheet.1!User.Ring<>3")], fill=LIGHT))
    m.conn(c.DIAMOND_CONN)
    return m


def note(file, nameu, names, prompts, keys, comment, text):
    """a note: a box with a folded corner, the text left at the top"""
    m = c.lined(file, nameu, names, prompts, keys, comment, text)
    bp.box(m, 30, 15, 1.25, 0.625)
    m.cells(ObjType="4", VerticalAlign="0", LeftMargin=("1.5 mm", "0.06 in"), RightMargin=("4 mm", "0.16 in"),
            TopMargin=("1 mm", "0.04 in"), BottomMargin=("1 mm", "0.04 in"))
    m.raw("[Paragraph]\nRow  HorzAlign = 0")
    m.u("msvShapeCategories", q("ORM;Note"))
    m.u("F", "MIN(3 mm,Height*0.3,Width*0.3)", "MIN(0.12 in,Height*0.3,Width*0.3)", "die Größe der Faltecke")
    m.geom(bp.poly([("0", "0"), ("Width", "0"), ("Width", "Height-User.F"), ("Width-User.F", "Height"), ("0", "Height")]))
    m.geom([moveto("Width-User.F", "Height"), lineto("Width-User.F", "Height-User.F"), lineto("Width", "Height-User.F")], nofill=True,
           comment="die Faltkante")
    m.conn(bp.conn4())
    return m


# ------------------------------------------------------------------------------- the masters

def fact_types():
    out = []
    keys = kws("Faktentyp, Rolle, Prädikat, binär", "fact type, role, predicate, binary", "tipo de hecho, rol, predicado, binario",
               "tipo di fatto, ruolo, predicato, binario", "type de fait, rôle, prédicat, binaire")
    out.append(fact_type("binary", "Binary fact type",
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
    out.append(fact_type("unary", "Unary fact type",
                         T("Unär", "Unary", "Unario", "Unario", "Unaire"),
                         T("Ein Faktentyp mit einer Rolle, etwa „… raucht“; Rollen und Ausrichtung stehen in den Shape-Daten.",
                           "A fact type with one role, such as \"… smokes\"; roles and orientation are in the shape data.",
                           "Un tipo de hecho con un rol, como «… fuma»; los roles y la orientación están en los datos de forma.",
                           "Un tipo di fatto con un ruolo, come «… fuma»; ruoli e orientamento sono nei dati forma.",
                           "Un type de fait à un rôle, comme « … fume » ; les rôles et l'orientation sont dans les données de forme."),
                         kws("Faktentyp, Rolle, unär, Eigenschaft", "fact type, role, unary, property", "tipo de hecho, rol, unario, propiedad",
                             "tipo di fatto, ruolo, unario, proprietà", "type de fait, rôle, unaire, propriété"),
                         "Unär (SH-281, ORM 2): der Faktentyp (wie Binär) mit einem Rollenkasten.", 1,
                         text=T("… raucht", "… smokes", "… fuma", "… fuma", "… fume")))
    out.append(fact_type("vertical_binary", "Vertical binary fact type",
                         T("Vertikal binär", "Vertical binary", "Binario vertical", "Binario verticale", "Binaire vertical"),
                         T("Ein Faktentyp mit zwei Rollen untereinander; die Lesart steht daneben.",
                           "A fact type with two roles one above the other; the reading stands beside it.",
                           "Un tipo de hecho con dos roles uno encima del otro; la lectura va al lado.",
                           "Un tipo di fatto con due ruoli uno sopra l'altro; la lettura sta accanto.",
                           "Un type de fait à deux rôles l'un au-dessus de l'autre ; la lecture figure à côté."),
                         kws("Faktentyp, Rolle, binär, senkrecht, vertikal", "fact type, role, binary, vertical",
                             "tipo de hecho, rol, binario, vertical", "tipo di fatto, ruolo, binario, verticale",
                             "type de fait, rôle, binaire, vertical"),
                         "Vertikal binär (SH-281, ORM 2): der Faktentyp (wie Binär) mit der Ausrichtung Senkrecht: die Rollen\n"
                         "untereinander, die Lesart rechts daneben.", 2, vertical=True))
    out.append(fact_type("ternary", "Ternary fact type",
                         T("Ternär", "Ternary", "Ternario", "Ternario", "Ternaire"),
                         T("Ein Faktentyp mit drei Rollen; Rollen und Ausrichtung stehen in den Shape-Daten.",
                           "A fact type with three roles; roles and orientation are in the shape data.",
                           "Un tipo de hecho con tres roles; los roles y la orientación están en los datos de forma.",
                           "Un tipo di fatto con tre ruoli; ruoli e orientamento sono nei dati forma.",
                           "Un type de fait à trois rôles ; les rôles et l'orientation sont dans les données de forme."),
                         kws("Faktentyp, Rolle, ternär, drei Rollen", "fact type, role, ternary, three roles", "tipo de hecho, rol, ternario, tres roles",
                             "tipo di fatto, ruolo, ternario, tre ruoli", "type de fait, rôle, ternaire, trois rôles"),
                         "Ternär (SH-281, ORM 2): der Faktentyp (wie Binär) mit drei Rollenkästen.", 3,
                         text=T("… liefert … an …", "… supplies … to …", "… suministra … a …", "… fornisce … a …", "… fournit … à …")))
    out.append(fact_type("quaternary", "Quaternary fact type",
                         T("Quaternär", "Quaternary", "Cuaternario", "Quaternario", "Quaternaire"),
                         T("Ein Faktentyp mit vier Rollen; Rollen und Ausrichtung stehen in den Shape-Daten.",
                           "A fact type with four roles; roles and orientation are in the shape data.",
                           "Un tipo de hecho con cuatro roles; los roles y la orientación están en los datos de forma.",
                           "Un tipo di fatto con quattro ruoli; ruoli e orientamento sono nei dati forma.",
                           "Un type de fait à quatre rôles ; les rôles et l'orientation sont dans les données de forme."),
                         kws("Faktentyp, Rolle, quaternär, vier Rollen", "fact type, role, quaternary, four roles",
                             "tipo de hecho, rol, cuaternario, cuatro roles", "tipo di fatto, ruolo, quaternario, quattro ruoli",
                             "type de fait, rôle, quaternaire, quatre rôles"),
                         "Quaternär (SH-281, ORM 2): der Faktentyp (wie Binär) mit vier Rollenkästen.", 4,
                         text=T("… verkaufte … an … im …", "… sold … to … in …", "… vendió … a … en …", "… vendette … a … nel …",
                                "… a vendu … à … en …")))
    out.append(objectified("objectified", "Objectified fact type",
                           T("Objektivierter Faktentyp", "Objectified fact type", "Tipo de hecho objetivado", "Tipo di fatto oggettivato",
                             "Type de fait objectivé"),
                           T("Ein Faktentyp, der selbst Objekttyp ist und Rollen spielt; der Name steht in Anführungszeichen darüber.",
                             "A fact type that is itself an object type and plays roles; its name stands in quotes above it.",
                             "Un tipo de hecho que es a su vez tipo de objeto y desempeña roles; su nombre va entre comillas encima.",
                             "Un tipo di fatto che è esso stesso un tipo di oggetto e svolge ruoli; il nome sta tra virgolette sopra.",
                             "Un type de fait qui est lui-même un type d'objet et joue des rôles ; son nom figure entre guillemets au-dessus."),
                           kws("objektiviert, verschachtelt, Faktentyp, Objekttyp, Nominalisierung",
                               "objectified, nested, fact type, object type, nominalization",
                               "objetivado, anidado, tipo de hecho, tipo de objeto", "oggettivato, annidato, tipo di fatto, tipo di oggetto",
                               "objectivé, imbriqué, type de fait, type d'objet"),
                           "Objektivierter Faktentyp (SH-281, ORM 2): die Rollenkästen in einem Kasten mit runden Ecken (ohne\n"
                           "Fläche), darüber der Name in Anführungszeichen (Teil Name, zweiter Klick zum Ändern), darunter die\n"
                           "Lesart; Rollen 1-8 in den Shape-Daten.  Verbindungspunkte: die vier Seiten des Kastens (der Faktentyp als\n"
                           "Objekttyp), dann je Rolle oben und unten.",
                           2, T('"Belegung"', '"Enrollment"', '"Matrícula"', '"Iscrizione"', '"Inscription"'),
                           T("… belegt …", "… enrolled in …", "… se matriculó en …", "… si è iscritto a …", "… s'est inscrit à …")))
    return out


def connectors():
    out = []
    rk = kws("Rollenverbinder, Rolle, Linie, Pflicht", "role connector, role, line, mandatory", "conector de rol, línea, obligatorio",
             "connettore di ruolo, linea, obbligatorio", "connecteur de rôle, ligne, obligatoire")
    out.append(role_link("role_link", "Role connector",
                         T("Rollenverbinder", "Role connector", "Conector de rol", "Connettore di ruolo", "Connecteur de rôle"),
                         T("Die Linie von einer Rolle zu ihrem Objekttyp; Pflichtrolle im Kontextmenü.",
                           "The line from a role to its object type; mandatory in the context menu.",
                           "La línea de un rol a su tipo de objeto; obligatorio en el menú contextual.",
                           "La linea da un ruolo al suo tipo di oggetto; obbligatorio nel menu contestuale.",
                           "La ligne d'un rôle à son type d'objet ; obligatoire dans le menu contextuel."),
                         rk, "Rollenverbinder (SH-281, ORM 2): gerader dynamischer Verbinder von der Rolle (Anfang) zum Objekttyp (Ende);\n"
                             "Pflichtrolle: der gefüllte Punkt (Linienende 42) an der Rolle (ORM 2, wie NORMA).", False))
    out.append(role_link("mandatory_role_link", "Mandatory role connector",
                         T("Pflicht-Rollenverbinder", "Mandatory role connector", "Conector de rol obligatorio", "Connettore di ruolo obbligatorio",
                           "Connecteur de rôle obligatoire"),
                         T("Die Linie von einer Pflichtrolle zu ihrem Objekttyp, mit dem Punkt an der Rolle; abschaltbar im Kontextmenü.",
                           "The line from a mandatory role to its object type, with the dot at the role; switch it off in the context menu.",
                           "La línea de un rol obligatorio a su tipo de objeto, con el punto en el rol; se desactiva en el menú contextual.",
                           "La linea da un ruolo obbligatorio al suo tipo di oggetto, con il punto sul ruolo; si disattiva nel menu contestuale.",
                           "La ligne d'un rôle obligatoire à son type d'objet, avec le point au rôle ; désactivable dans le menu contextuel."),
                         rk, "Pflicht-Rollenverbinder (SH-281, ORM 2; Visio: Erf. Rollenverbinder): der Rollenverbinder mit dem\n"
                             "Schalter Pflichtrolle eingeschaltet (gefüllter Punkt, Linienende 42, an der Rolle).", True))
    out.append(line_link("subtype_link", "Subtype connector",
                         T("Untertypverbinder", "Subtype connector", "Conector de subtipo", "Connettore di sottotipo", "Connecteur de sous-type"),
                         T("Der Pfeil vom Untertyp zum Obertyp.", "The arrow from the subtype to the supertype.",
                           "La flecha del subtipo al supertipo.", "La freccia dal sottotipo al supertipo.", "La flèche du sous-type au supertype."),
                         kws("Untertyp, Obertyp, Spezialisierung, Vererbung, Pfeil", "subtype, supertype, specialization, inheritance, arrow",
                             "subtipo, supertipo, especialización, herencia, flecha", "sottotipo, supertipo, specializzazione, ereditarietà, freccia",
                             "sous-type, supertype, spécialisation, héritage, flèche"),
                         "Untertypverbinder (SH-281, ORM 2): gerader dynamischer Verbinder, durchgezogen, mit der gefüllten Spitze\n"
                         "(Linienende 13) am Obertyp.", "ORM;SubtypeConnector", end="13"))
    out.append(line_link("constraint_link", "Constraint connector",
                         T("Einschränkungsverbinder", "Constraint connector", "Conector de restricción", "Connettore di vincolo",
                           "Connecteur de contrainte"),
                         T("Die gepunktete Linie von einer Einschränkung zu den Rollen, für die sie gilt.",
                           "The dotted line from a constraint to the roles it applies to.",
                           "La línea de puntos de una restricción a los roles a los que se aplica.",
                           "La linea punteggiata da un vincolo ai ruoli a cui si applica.",
                           "La ligne pointillée d'une contrainte aux rôles auxquels elle s'applique."),
                         kws("Einschränkung, Verbinder, gepunktet, Linie, Rolle", "constraint, connector, dotted, line, role",
                             "restricción, conector, punteado, línea", "vincolo, connettore, punteggiato, linea", "contrainte, connecteur, pointillé, ligne"),
                         "Einschränkungsverbinder (SH-281, ORM 2): gerader dynamischer Verbinder, gepunktet (LinePattern 3), ohne\n"
                         "Spitzen; von einem Einschränkungskreis, einer Häufigkeit oder Wertebeschränkung zur Rolle.",
                         "ORM;ConstraintConnector", pattern=3))
    out.append(line_link("subset_link", "Subset connector",
                         T("Teilmengenverbinder", "Subset connector", "Conector de subconjunto", "Connettore di sottoinsieme",
                           "Connecteur de sous-ensemble"),
                         T("Der gestrichelte Pfeil einer Teilmengeneinschränkung; die Spitze zeigt auf die Obermenge.",
                           "The dashed arrow of a subset constraint; the head points at the superset.",
                           "La flecha discontinua de una restricción de subconjunto; la punta señala el superconjunto.",
                           "La freccia tratteggiata di un vincolo di sottoinsieme; la punta indica il soprainsieme.",
                           "La flèche en tirets d'une contrainte de sous-ensemble ; la pointe désigne le surensemble."),
                         kws("Teilmenge, Subset, Obermenge, gestrichelt, Pfeil", "subset, superset, dashed, arrow, constraint",
                             "subconjunto, superconjunto, discontinua, flecha", "sottoinsieme, soprainsieme, tratteggiata, freccia",
                             "sous-ensemble, surensemble, tirets, flèche"),
                         "Teilmengenverbinder (SH-281, ORM 2): gerader dynamischer Verbinder, gestrichelt (LinePattern 2), mit der\n"
                         "gefüllten Spitze (13) am Ende der Obermenge (vom Teilmengenkreis zu den Rollen der Obermenge).",
                         "ORM;ConstraintConnector", end="13", pattern=2))
    return out


def constraints():
    out = []
    uk = kws("Eindeutigkeit, Einschränkung, Strich, Schlüssel", "uniqueness, constraint, bar, key", "unicidad, restricción, barra, clave",
             "unicità, vincolo, barra, chiave", "unicité, contrainte, barre, clé")
    out.append(uniqueness("uniqueness", "Uniqueness constraint",
                          T("Eindeutigkeitseinschränkung", "Uniqueness constraint", "Restricción de unicidad", "Vincolo di unicità",
                            "Contrainte d'unicité"),
                          T("Der Strich über den Rollen, deren Kombination eindeutig ist; ziehen Sie ihn so breit wie die Rollen.",
                            "The bar over the roles whose combination is unique; stretch it as wide as the roles.",
                            "La barra sobre los roles cuya combinación es única; estírela tan ancha como los roles.",
                            "La barra sopra i ruoli la cui combinazione è unica; allungala quanto i ruoli.",
                            "La barre au-dessus des rôles dont la combinaison est unique ; étirez-la sur la largeur des rôles."),
                          uk, "Eindeutigkeitseinschränkung (SH-281, ORM 2): ein Strich über den Rollen (6 mm = eine Rolle); bevorzugter\n"
                              "Bezeichner: der Doppelstrich (Schalter).", False))
    out.append(uniqueness("preferred_uniqueness", "Preferred uniqueness constraint",
                          T("Bevorzugte Eindeutigkeit", "Preferred uniqueness", "Unicidad preferida", "Unicità preferita", "Unicité préférée"),
                          T("Der Doppelstrich über den Rollen, die den Objekttyp bevorzugt bezeichnen; ziehen Sie ihn so breit wie die Rollen.",
                            "The double bar over the roles that are the preferred identifier; stretch it as wide as the roles.",
                            "La doble barra sobre los roles que forman el identificador preferido; estírela tan ancha como los roles.",
                            "La doppia barra sopra i ruoli che formano l'identificatore preferito; allungala quanto i ruoli.",
                            "La double barre au-dessus des rôles qui forment l'identifiant préféré ; étirez-la sur la largeur des rôles."),
                          kws("bevorzugter Bezeichner, Primärschlüssel, Doppelstrich, Eindeutigkeit",
                              "preferred identifier, primary key, double bar, uniqueness",
                              "identificador preferido, clave primaria, doble barra", "identificatore preferito, chiave primaria, doppia barra",
                              "identifiant préféré, clé primaire, double barre"),
                          "Bevorzugte Eindeutigkeit (SH-281, ORM 2; Visio: P-Einschränkung): die Eindeutigkeitseinschränkung mit dem\n"
                          "Schalter Bevorzugter Bezeichner eingeschaltet (Doppelstrich).", True))
    ek = kws("externe Eindeutigkeit, Einschränkung, Kreis, Strich", "external uniqueness, constraint, circle, bar",
             "unicidad externa, restricción, círculo, barra", "unicità esterna, vincolo, cerchio, barra",
             "unicité externe, contrainte, cercle, barre")
    pref = [(chord(0.5), "Prop.Preferred"), (chord(0.41) + chord(0.59), "NOT(Prop.Preferred)")]
    out.append(circle_constraint("external_uniqueness", "External uniqueness constraint",
                                 T("Externe Eindeutigkeit", "External uniqueness", "Unicidad externa", "Unicità esterna", "Unicité externe"),
                                 T("Die Rollen verschiedener Faktentypen sind zusammen eindeutig (Kreis mit Strich); bevorzugt im Kontextmenü.",
                                   "The roles of several fact types are unique together (circle with a bar); preferred in the context menu.",
                                   "Los roles de varios tipos de hecho son únicos en conjunto (círculo con barra); preferido en el menú contextual.",
                                   "I ruoli di più tipi di fatto sono unici insieme (cerchio con barra); preferito nel menu contestuale.",
                                   "Les rôles de plusieurs types de fait sont uniques ensemble (cercle barré) ; préféré dans le menu contextuel."),
                                 ek, "Externe Eindeutigkeit (SH-281, ORM 2; Visio: Ext. Eindeutigkts.einschränkung): ein Kreis mit einem\n"
                                     "waagrechten Strich von Rand zu Rand; bevorzugter Bezeichner (Schalter): der Doppelstrich.",
                                 marks=pref, switch=("Preferred", PREF_LABEL, PREF_PROMPT, False)))
    out.append(circle_constraint("external_preferred_uniqueness", "External preferred uniqueness constraint",
                                 T("Externe bevorzugte Eindeutigkeit", "External preferred identifier", "Identificador preferido externo",
                                   "Identificatore preferito esterno", "Identifiant préféré externe"),
                                 T("Die Rollen verschiedener Faktentypen bezeichnen den Objekttyp bevorzugt (Kreis mit Doppelstrich).",
                                   "The roles of several fact types are the preferred identifier of the object type (circle with a double bar).",
                                   "Los roles de varios tipos de hecho son el identificador preferido del tipo de objeto (círculo con doble barra).",
                                   "I ruoli di più tipi di fatto sono l'identificatore preferito del tipo di oggetto (cerchio con doppia barra).",
                                   "Les rôles de plusieurs types de fait sont l'identifiant préféré du type d'objet (cercle à double barre)."),
                                 kws("bevorzugter Bezeichner, extern, Doppelstrich, Kreis, Primärschlüssel",
                                     "preferred identifier, external, double bar, circle, primary key",
                                     "identificador preferido, externo, doble barra, círculo", "identificatore preferito, esterno, doppia barra, cerchio",
                                     "identifiant préféré, externe, double barre, cercle"),
                                 "Externe bevorzugte Eindeutigkeit (SH-281, ORM 2; Visio: Ext. P-Einschränkung): die externe Eindeutigkeit\n"
                                 "mit dem Schalter Bevorzugter Bezeichner eingeschaltet (Doppelstrich von Rand zu Rand).",
                                 marks=pref, switch=("Preferred", PREF_LABEL, PREF_PROMPT, True)))
    out.append(circle_constraint("inclusive_or", "Inclusive-or constraint",
                                 T("Inklusives Oder", "Inclusive-or", "O inclusivo", "O inclusivo", "Ou inclusif"),
                                 T("Jede Instanz spielt mindestens eine der verbundenen Rollen (Kreis mit Punkt).",
                                   "Every instance plays at least one of the connected roles (circle with a dot).",
                                   "Toda instancia desempeña al menos uno de los roles conectados (círculo con punto).",
                                   "Ogni istanza svolge almeno uno dei ruoli collegati (cerchio con punto).",
                                   "Chaque instance joue au moins un des rôles reliés (cercle avec un point)."),
                                 kws("inklusives Oder, disjunktive Pflicht, extern, Pflicht, Kreis, Punkt",
                                     "inclusive-or, disjunctive mandatory, external, mandatory, circle, dot",
                                     "o inclusivo, obligatorio disyuntivo, círculo, punto", "o inclusivo, obbligatorio disgiuntivo, cerchio, punto",
                                     "ou inclusif, obligatoire disjonctif, cercle, point"),
                                 "Inklusives Oder (SH-281, ORM 2, disjunktive Pflichtrolle; Visio: Ext. Erforderlichkeitseinschränkung): ein\n"
                                 "Kreis mit gefülltem Punkt in der Mitte (Teil Dot in der Linienfarbe).",
                                 dots=[(0.5, 0.5, 0.15, None)]))
    xk = kws("Ausschluss, Einschränkung, Kreis, Kreuz", "exclusion, constraint, circle, cross", "exclusión, restricción, círculo, aspa",
             "esclusione, vincolo, cerchio, croce", "exclusion, contrainte, cercle, croix")
    out.append(circle_constraint("exclusion", "Exclusion constraint",
                                 T("Ausschlusseinschränkung", "Exclusion constraint", "Restricción de exclusión", "Vincolo di esclusione",
                                   "Contrainte d'exclusion"),
                                 T("Die verbundenen Rollen schließen sich aus (Kreis mit Kreuz).", "The connected roles exclude each other (circle with a cross).",
                                   "Los roles conectados se excluyen (círculo con aspa).", "I ruoli collegati si escludono (cerchio con croce).",
                                   "Les rôles reliés s'excluent (cercle avec une croix)."),
                                 xk, "Ausschlusseinschränkung (SH-281, ORM 2): ein Kreis mit Kreuz, die Arme bis an den Kreis.",
                                 marks=[(cross(), None)]))
    out.append(circle_constraint("exclusive_or", "Exclusive-or constraint",
                                 T("Exklusives Oder", "Exclusive-or", "O exclusivo", "O esclusivo", "Ou exclusif"),
                                 T("Jede Instanz spielt genau eine der verbundenen Rollen (Kreis mit Kreuz und Punkt).",
                                   "Every instance plays exactly one of the connected roles (circle with a cross and a dot).",
                                   "Toda instancia desempeña exactamente uno de los roles conectados (círculo con aspa y punto).",
                                   "Ogni istanza svolge esattamente uno dei ruoli collegati (cerchio con croce e punto).",
                                   "Chaque instance joue exactement un des rôles reliés (cercle avec une croix et un point)."),
                                 kws("exklusives Oder, Ausschluss, Pflicht, Kreis, Kreuz, Punkt", "exclusive-or, exclusion, mandatory, circle, cross, dot",
                                     "o exclusivo, exclusión, obligatorio, círculo", "o esclusivo, esclusione, obbligatorio, cerchio",
                                     "ou exclusif, exclusion, obligatoire, cercle"),
                                 "Exklusives Oder (SH-281, ORM 2): Ausschluss und inklusives Oder zusammen, ein Kreis mit Kreuz und\n"
                                 "gefülltem Punkt über der Kreuzung (Teil Dot).",
                                 marks=[(cross(), None)], dots=[(0.5, 0.5, 0.13, None)]))
    out.append(circle_constraint("equality", "Equality constraint",
                                 T("Gleichheitseinschränkung", "Equality constraint", "Restricción de igualdad", "Vincolo di uguaglianza",
                                   "Contrainte d'égalité"),
                                 T("Die verbundenen Rollen werden von denselben Instanzen gespielt (Kreis mit Gleichheitszeichen).",
                                   "The connected roles are played by the same instances (circle with an equals sign).",
                                   "Los roles conectados los desempeñan las mismas instancias (círculo con signo igual).",
                                   "I ruoli collegati sono svolti dalle stesse istanze (cerchio con segno di uguale).",
                                   "Les rôles reliés sont joués par les mêmes instances (cercle avec un signe égal)."),
                                 kws("Gleichheit, Einschränkung, Kreis, Gleichheitszeichen", "equality, constraint, circle, equals sign",
                                     "igualdad, restricción, círculo, signo igual", "uguaglianza, vincolo, cerchio, segno di uguale",
                                     "égalité, contrainte, cercle, signe égal"),
                                 "Gleichheitseinschränkung (SH-281, ORM 2): ein Kreis mit einem kleinen Gleichheitszeichen (zwei Striche,\n"
                                 "kürzer als der Doppelstrich der externen Eindeutigkeit).",
                                 marks=[(seg(0.3, 0.41, 0.7, 0.41) + seg(0.3, 0.59, 0.7, 0.59), None)]))
    out.append(circle_constraint("subset", "Subset constraint",
                                 T("Teilmengeneinschränkung", "Subset constraint", "Restricción de subconjunto", "Vincolo di sottoinsieme",
                                   "Contrainte de sous-ensemble"),
                                 T("Wer die eine Rolle spielt, spielt auch die andere (Kreis mit Teilmengenzeichen); der Pfeil zeigt zur Obermenge.",
                                   "Whoever plays the one role also plays the other (circle with a subset sign); the arrow points at the superset.",
                                   "Quien desempeña un rol desempeña también el otro (círculo con signo de subconjunto); la flecha señala el superconjunto.",
                                   "Chi svolge un ruolo svolge anche l'altro (cerchio con segno di sottoinsieme); la freccia indica il soprainsieme.",
                                   "Qui joue un rôle joue aussi l'autre (cercle avec un signe de sous-ensemble) ; la flèche désigne le surensemble."),
                                 kws("Teilmenge, Subset, Einschränkung, Kreis", "subset, constraint, circle, inclusion",
                                     "subconjunto, restricción, círculo", "sottoinsieme, vincolo, cerchio", "sous-ensemble, contrainte, cercle"),
                                 "Teilmengeneinschränkung (SH-281, ORM 2; Visio: Subseteinschränkung): ein Kreis mit dem Teilmengenzeichen\n"
                                 "(⊆ als Linien: ein nach rechts offener Bogen über einem Strich); mit dem Teilmengenverbinder zur Obermenge.",
                                 marks=[(subset_mark(), None)]))
    fk = kws("Häufigkeit, Frequenz, Anzahl, Einschränkung", "frequency, occurrence, number, constraint", "frecuencia, número, restricción",
             "frequenza, numero, vincolo", "fréquence, nombre, contrainte")
    out.append(text_constraint("frequency", "Frequency constraint",
                               T("Häufigkeitseinschränkung", "Frequency constraint", "Restricción de frecuencia", "Vincolo di frequenza",
                                 "Contrainte de fréquence"),
                               T("Wie oft eine Instanz die Rolle spielt, etwa 2, ≤ 2 oder 2..5; mit dem Einschränkungsverbinder an die Rolle.",
                                 "How often an instance plays the role, such as 2, ≤ 2 or 2..5; joined to the role with the constraint connector.",
                                 "Cuántas veces una instancia desempeña el rol, como 2, ≤ 2 o 2..5; unida al rol con el conector de restricción.",
                                 "Quante volte un'istanza svolge il ruolo, come 2, ≤ 2 o 2..5; collegato al ruolo con il connettore di vincolo.",
                                 "Combien de fois une instance joue le rôle, comme 2, ≤ 2 ou 2..5 ; relié au rôle par le connecteur de contrainte."),
                               fk, "Häufigkeitseinschränkung (SH-281, ORM 2; Visio: Frequenzeinschränkung): der Wert als kleiner Text\n"
                                   "(Text Only, 8 pt) neben der Rolle, mit dem gepunkteten Einschränkungsverbinder an sie.",
                               c.same("≤ 2"), (8, 5, 0.32, 0.2)))
    out.append(circle_constraint("external_frequency", "External frequency constraint",
                           T("Externe Häufigkeit", "External frequency", "Frecuencia externa", "Frequenza esterna", "Fréquence externe"),
                           T("Wie oft eine Kombination über mehrere Faktentypen vorkommt (umkreister Wert).",
                             "How often a combination across several fact types occurs (circled value).",
                             "Cuántas veces aparece una combinación entre varios tipos de hecho (valor en un círculo).",
                             "Quante volte compare una combinazione tra più tipi di fatto (valore cerchiato).",
                             "Combien de fois une combinaison sur plusieurs types de fait apparaît (valeur encerclée)."),
                           kws("externe Häufigkeit, Frequenz, Kreis, Anzahl", "external frequency, circle, number, constraint",
                               "frecuencia externa, círculo, número", "frequenza esterna, cerchio, numero", "fréquence externe, cercle, nombre"),
                           "Externe Häufigkeit (SH-281, ORM 2; Visio: Ext. Frequ.-Einschränkung): ein Kreis mit dem Wert als Text\n"
                           "(7 pt) darin.", text=c.same("≤ 2")))
    out.append(ring("ring", "Ring constraint",
                    T("Ringeinschränkung", "Ring constraint", "Restricción de anillo", "Vincolo ad anello", "Contrainte d'anneau"),
                    T("Eine Einschränkung über zwei Rollen desselben Objekttyps (irreflexiv, symmetrisch …); die Art wählen Sie im Kontextmenü.",
                      "A constraint over two roles of the same object type (irreflexive, symmetric …); choose the kind in the context menu.",
                      "Una restricción sobre dos roles del mismo tipo de objeto (irreflexiva, simétrica …); elija el tipo en el menú contextual.",
                      "Un vincolo su due ruoli dello stesso tipo di oggetto (irriflessivo, simmetrico …); scegli il tipo nel menu contestuale.",
                      "Une contrainte sur deux rôles du même type d'objet (irréflexive, symétrique …) ; choisissez le type dans le menu contextuel."),
                    kws("Ring, irreflexiv, symmetrisch, azyklisch, transitiv, Einschränkung",
                        "ring, irreflexive, symmetric, acyclic, transitive, constraint",
                        "anillo, irreflexiva, simétrica, acíclica, transitiva", "anello, irriflessivo, simmetrico, aciclico, transitivo",
                        "anneau, irréflexive, symétrique, acyclique, transitive"),
                    "Ringeinschränkung (SH-281, ORM 2): die Bildzeichen der Ringeinschränkungen, Art im Kontextmenü: irreflexiv\n"
                    "(Ring, Punkt links, Strich unten), symmetrisch (Punkte links und rechts), asymmetrisch (dazu der Strich),\n"
                    "antisymmetrisch (wie asymmetrisch, der rechte Punkt hohl), azyklisch (drei Punkte und Strich), intransitiv\n"
                    "(Dreieck mit Eckpunkten, Strich über der Basis), transitiv (Dreieck mit Eckpunkten).  Punkte als Teile Dot\n"
                    "(Linienfarbe) und Hollow (hell).  Kombinationen (azyklisch und intransitiv …) gibt es nicht."))
    out.append(text_constraint("value_constraint", "Value constraint",
                               T("Wertebeschränkung", "Value constraint", "Restricción de valores", "Vincolo di valore", "Contrainte de valeurs"),
                               T("Die erlaubten Werte eines Objekttyps oder einer Rolle in geschweiften Klammern, etwa {'M', 'F'} oder {1..7}.",
                                 "The allowed values of an object type or role in braces, such as {'M', 'F'} or {1..7}.",
                                 "Los valores permitidos de un tipo de objeto o rol entre llaves, como {'M', 'F'} o {1..7}.",
                                 "I valori ammessi di un tipo di oggetto o ruolo tra parentesi graffe, come {'M', 'F'} o {1..7}.",
                                 "Les valeurs admises d'un type d'objet ou d'un rôle entre accolades, comme {'M', 'F'} ou {1..7}."),
                               kws("Wertebeschränkung, Werte, Aufzählung, Bereich, Klammern", "value constraint, values, enumeration, range, braces",
                                   "restricción de valores, valores, enumeración, rango", "vincolo di valore, valori, enumerazione, intervallo",
                                   "contrainte de valeurs, valeurs, énumération, plage"),
                               "Wertebeschränkung (SH-281, ORM 2): die Werte als kleiner Text in geschweiften Klammern (Text Only, 8 pt)\n"
                               "neben dem Objekttyp oder, mit dem Einschränkungsverbinder, an der Rolle.",
                               c.same("{'M', 'F'}"), (20, 5, 0.8, 0.2)))
    return out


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
    ms += fact_types() + connectors() + constraints()
    ms.append(note("note", "Model note",
                   T("Anmerkung", "Note", "Nota", "Nota", "Note"),
                   T("Eine Anmerkung zum Modell, etwa zu einem Index; mit dem Einschränkungsverbinder an das Element.",
                     "A note on the model, such as on an index; joined to the element with the constraint connector.",
                     "Una nota sobre el modelo, como sobre un índice; unida al elemento con el conector de restricción.",
                     "Una nota sul modello, ad esempio su un indice; collegata all'elemento con il connettore di vincolo.",
                     "Une note sur le modèle, par exemple sur un index ; reliée à l'élément par le connecteur de contrainte."),
                   kws("Anmerkung, Notiz, Kommentar, Index, Text", "note, comment, annotation, index, text", "nota, comentario, anotación, índice",
                       "nota, commento, annotazione, indice", "note, commentaire, annotation, index"),
                   "Anmerkung (SH-281; Visio: Index-Anmerkung): eigene Darstellung, ORM 2 hat kein Zeichen dafür: ein Kasten mit\n"
                   "Faltecke oben rechts, der Text links oben; mit dem Einschränkungsverbinder an das Element.",
                   T("Anmerkung", "Note", "Nota", "Nota", "Note")))
    return ms


ORDER = ["entity_type", "value_type", "binary", "role_link", "mandatory_role_link", "unary", "vertical_binary", "ternary", "quaternary",
         "objectified", "subtype_link", "uniqueness", "preferred_uniqueness", "external_uniqueness", "external_preferred_uniqueness",
         "inclusive_or", "exclusion", "exclusive_or", "equality", "subset", "constraint_link", "subset_link", "frequency",
         "external_frequency", "ring", "value_constraint", "note"]

HEAD = dict(stencil="ORM Diagram", file=FOLDER, category="software", quick=4,
            name=T("ORM-Diagramm", "ORM diagram", "Diagrama ORM", "Diagramma ORM", "Diagramme ORM"),
            comment="ORM-Diagramm (SH-281, JD43): konzeptionelle Datenmodelle in der ORM-2-Notation (Halpin), neu gezeichnet:\n"
                    "Objekttypen, Faktentypen aus Rollenkästen, Rollen-, Untertyp- und Einschränkungsverbinder, interne und\n"
                    "externe Einschränkungen (Eindeutigkeit, Pflicht, Ausschluss, Gleichheit, Teilmenge, Häufigkeit, Ring, Werte).")

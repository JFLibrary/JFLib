#!/usr/bin/env python3
# make_furniture.py -- (JD31) writes the stencils stencils/office_furniture (SH-171 Büromöbel) and
# stencils/furniture (SH-192 Möbel): furniture in top view, to scale.  Deterministic; run it after a
# change here and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_furniture.py
#
# Own shapes in the NetLab style (stencils/README.md, Stilregeln): one outline per surface, angular
# with straight edges, arcs only where the thing is round (round and oval tables, plants, the
# piano's body); several surfaces side by side with a joint of 1 mm on paper between them (a seat
# and its back), never on top of each other.  Fill, line and text from the design (Normal).  Sizes
# are real sizes in drawing units, the master pages at 1:50 (scale:); on a page of another scale
# outside Visio's range of eight they keep their size on paper.  Every part is a proportion of
# Width and Height, so the shapes stretch with their box; tables with chairs take the number of
# chairs from their shape data (Prop.Chairs) and draw the chairs beyond it NoShow.
#
# The front (where one sits or stands) points down (-y): backs of seats at the top, the backs of
# chairs at a table outside.  Round and oval tables set their chairs with COS/SIN around the
# table (chair i at i*360°/N, facing the table along the ellipse's normal); the
# modular tables are a row of elements, their number in the shape data (Prop.Tables), the
# trapezoids' box grows with it (Width = number x element, SETATREF like the step chart).
# Cabinets show their top and in front a strip of fronts (doors, drawers) with a joint between.

import math

from plans_common import Master, write_stencil, LANGS, q, n, moveto, lineto, earcto, ellipse, rect, poly, W, H

GEN = "make_furniture.py"

# the joint between surfaces on paper (formula in drawing units)
J = "1 mm*ThePage!DrawingScale/ThePage!PageScale"
J_US = "0.04 in*ThePage!DrawingScale/ThePage!PageScale"

CHAIRS = {
    "label": {"de": "Stühle", "en": "Chairs", "es": "Sillas", "it": "Sedie", "fr": "Chaises"},
    "prompt": {"de": "Anzahl der Stühle am Tisch", "en": "Number of chairs at the table", "es": "Número de sillas en la mesa",
               "it": "Numero di sedie al tavolo", "fr": "Nombre de chaises autour de la table"},
}


def kw(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


def furniture(file, name_u, names, prompts, keywords, comment, w, h):
    m = Master(file, name_u, names, prompts, keywords, comment=comment, scale="1:50")
    m.cells(Width=(f"{n(w)} mm", f"{n(w / 25.4)} in"), Height=(f"{n(h)} mm", f"{n(h / 25.4)} in"))
    return m


def frac_rect(x0, y0, x1, y1):
    """a rectangle in fractions of the box"""
    return rect(W(x0), H(y0), W(x1), H(y1))


def chair_rows(cx, cy, w, d, ang, back=0.25):
    """a chair facing the centre: seat and back as two figures (lists of rows); cx, cy, w, d are
    formulas (centre, width, depth), ang the direction from the table to the chair (a formula in
    degrees as a number of the formula engine, e.g. '90 deg')"""
    c, s = f"COS({ang})", f"SIN({ang})"

    def pt(u, v):
        # u along the direction away from the table, v across
        return (f"{cx}+({u})*{c}-({v})*{s}", f"{cy}+({u})*{s}+({v})*{c}")
    hw, hd = f"({w})*0.5", f"({d})*0.5"
    split = f"{hd}-({d})*{back}"
    seat = poly([pt(f"-{hd}", f"-{hw}"), pt(f"{split}-User.J*0.5", f"-{hw}"), pt(f"{split}-User.J*0.5", hw), pt(f"-{hd}", hw)])
    backr = poly([pt(f"{split}+User.J*0.5", f"-{hw}"), pt(hd, f"-{hw}"), pt(hd, hw), pt(f"{split}+User.J*0.5", hw)])
    return seat, backr


def joint_user(m, extra=()):
    m.user([("J", J, J_US, "Fuge zwischen Flächen, 1 mm auf dem Papier")] + list(extra))


# ---- (JD31, vollständige Schablonen) Helfer der neuen Master

TABLES = {
    "label": {"de": "Tische", "en": "Tables", "es": "Mesas", "it": "Tavoli", "fr": "Tables"},
    "prompt": {"de": "Anzahl der Tische (1 bis 8)", "en": "Number of tables (1 to 8)", "es": "Número de mesas (de 1 a 8)",
               "it": "Numero di tavoli (da 1 a 8)", "fr": "Nombre de tables (de 1 à 8)"},
}


def _jo(base, j):
    """the formula base moved by j joints (User.J)"""
    if not j:
        return base
    t = "User.J" if abs(j) == 1 else f"User.J*{n(abs(j))}"
    if base == "0":
        return t if j > 0 else f"-{t}"
    return f"{base}{'+' if j > 0 else '-'}{t}"


def px(v):
    """x of a point: a fraction of the width, or (fraction, joints)"""
    return _jo(W(v[0]), v[1]) if isinstance(v, tuple) else W(v)


def py(v):
    return _jo(H(v[0]), v[1]) if isinstance(v, tuple) else H(v)


def jrect(x0, y0, x1, y1):
    """a rectangle in fractions of the box, each side moved by joints where given ((f, j))"""
    return rect(px(x0), py(y0), px(x1), py(y1))


def jpoly(pts):
    return poly([(px(x), py(y)) for x, y in pts])


def mm_pts(pts, w, h):
    """points in mm on a box of w x h mm as fractions"""
    return [(round(x / w, 5), round(y / h, 5)) for x, y in pts]


def cabinet_parts(m, k, front, skip=()):
    """a cabinet in top view: its top behind, in front a strip of k fronts (doors or drawers) side by
    side, `front` the strip's depth as a fraction of the height; the fronts in skip stay open"""
    m.geom(jrect(0, (front, .5), 1, 1), comment="Korpus (Deckplatte)")
    first = True
    for i in range(k):
        if i in skip:
            continue
        x0 = (i / k, .5) if i > 0 else 0
        x1 = ((i + 1) / k, -.5) if i < k - 1 else 1
        m.geom(jrect(x0, 0, x1, (front, -.5)), comment="Fronten" if first else None)
        first = False


def sofa_parts(m, seats, arm, back):
    """a sofa or armchair: the back over the whole width, two armrests, `seats` cushions between
    them; arm and back as fractions of width and height"""
    m.geom(jrect(0, (1 - back, .5), 1, 1), comment="Rückenlehne")
    m.geom(jrect(0, 0, (arm, -.5), (1 - back, -.5)), comment="Armlehnen")
    m.geom(jrect((1 - arm, .5), 0, 1, (1 - back, -.5)))
    for i in range(seats):
        x0 = arm + (1 - 2 * arm) * i / seats
        x1 = arm + (1 - 2 * arm) * (i + 1) / seats
        m.geom(jrect((x0, .5), 0, (x1, -.5), (1 - back, -.5)), comment="Sitzkissen" if i == 0 else None)


def bed_parts(m, pillows, right=1):
    """a bed like the double bed: headboard, pillows (fractions of the width), blanket; right the
    bed's right edge (a fraction or (fraction, joints))"""
    m.geom(jrect(0, (0.95, .5), right, 1), comment="Kopfteil")
    for i, (x0, x1) in enumerate(pillows):
        m.geom(jrect(x0, (0.8, .5), x1, (0.95, -.5)), comment="Kissen" if i == 0 else None)
    m.geom(jrect(0, 0, right, (0.8, -.5)), comment="Decke")


def chairs_user(m, lo, hi, default, extra=()):
    """the chairs' cells: User.N (lo to hi), depth and width of a chair, Prop.Chairs"""
    joint_user(m, [("N", f"INT(MAX({lo},MIN({hi},Prop.Chairs)))", None, f"Stühle {lo} bis {hi}")] + list(extra)
               + [("CD", "500 mm", "20 in", "Tiefe eines Stuhls samt Abstand"), ("CW", "450 mm", "18 in")])
    m.props([{"name": "Chairs", "label": CHAIRS["label"], "prompt": CHAIRS["prompt"], "type": 2, "format": q("0"),
              "value": str(default)}])


OFF = "(User.CD*0.5+User.J)"


def chair_at(m, cx, cy, ang, hide, comment=None):
    seat, back = chair_rows(cx, cy, "User.CW", "User.CD*0.8", ang)
    m.geom(seat, noshow=hide, comment=comment)
    m.geom(back, noshow=hide)


def ring_chairs(m, slots):
    """chairs around an elliptic table (the box less User.CD on every side): chair i at the angle
    i*360°/N (the first at the right end: an even number has a chair at both ends of an oval),
    the table's edge point there, facing the table along the ellipse's normal; chairs over N NoShow"""
    a, b = "(Width*0.5-User.CD)", "(Height*0.5-User.CD)"
    for i in range(slots):
        t = f"({i}*360 deg/User.N)"
        ang = f"ATAN2({a}*SIN({t}),{b}*COS({t}))"
        cx = f"Width*0.5+{a}*COS({t})+{OFF}*COS({ang})"
        cy = f"Height*0.5+{b}*SIN({t})+{OFF}*SIN({ang})"
        chair_at(m, cx, cy, ang, f"User.N<{i + 1}", "Stühle ringsum (Winkel i*360°/N)" if i == 0 else None)


def boat_rows(y0, y1, s):
    """the boat table's outline between y0 and y1 (formulas): ends straight, the long sides arcs
    bowing out by s"""
    lo, hi = (f"{y0}+{s}" if y0 != "0" else s), f"{y1}-{s}"
    return [moveto("0", lo), earcto("Width", lo, "Width*0.5", y0), lineto("Width", hi), earcto("0", hi, "Width*0.5", y1),
            lineto("0", lo)]


def lens(cx, cy, ang, r0, r1, w):
    """a leaf: two arcs from the inner tip (r0) to the outer tip (r1) along the angle ang (radians),
    w the half width in the middle; fractions of the box"""
    c, s = math.cos(ang), math.sin(ang)
    rm = (r0 + r1) * 0.5

    def p(r, v):
        return W(cx + r * c - v * s), H(cy + r * s + v * c)
    a, b = p(r0, 0), p(r1, 0)
    return [moveto(*a), earcto(*b, *p(rm, -w)), earcto(*a, *p(rm, w))]


# ------------------------------------------------------------------------------- office (SH-171)

def desk():
    m = furniture("desk", "Desk", kw("Schreibtisch", "Desk", "Escritorio", "Scrivania", "Bureau"),
                  kw("Schreibtisch in Draufsicht, maßstäblich (160 x 80 cm).", "Desk in top view, to scale (160 x 80 cm).",
                     "Escritorio en planta, a escala (160 x 80 cm).", "Scrivania in pianta, in scala (160 x 80 cm).",
                     "Bureau vu de dessus, à l'échelle (160 x 80 cm)."),
                  kw("Schreibtisch, Tisch, Arbeitsplatz, Büro, Möbel", "desk, table, workplace, office, furniture",
                     "escritorio, mesa, puesto de trabajo, oficina, mueble", "scrivania, tavolo, postazione, ufficio, mobile",
                     "bureau, table, poste de travail, mobilier"),
                  "Schreibtisch (SH-171): Platte mit Kabelkanal an der Rückseite (eine Fuge).", 1600, 800)
    joint_user(m)
    m.geom(rect("0", "0", "Width", "Height*0.88-User.J*0.5"))
    m.geom(rect("0", "Height*0.88+User.J*0.5", "Width", "Height"))
    return m


def office_chair():
    m = furniture("office_chair", "Office chair", kw("Bürostuhl", "Office chair", "Silla de oficina", "Sedia da ufficio", "Chaise de bureau"),
                  kw("Drehstuhl in Draufsicht, maßstäblich.", "Swivel chair in top view, to scale.", "Silla giratoria en planta, a escala.",
                     "Sedia girevole in pianta, in scala.", "Chaise pivotante vue de dessus, à l'échelle."),
                  kw("Bürostuhl, Drehstuhl, Stuhl, Büro, Möbel", "office chair, swivel chair, chair, office, furniture",
                     "silla de oficina, silla giratoria, silla, oficina", "sedia da ufficio, sedia girevole, sedia, ufficio",
                     "chaise de bureau, fauteuil pivotant, chaise, bureau"),
                  "Bürostuhl (SH-171): Sitz, Lehne oben, zwei Armlehnen, je eine Fläche mit Fuge.", 600, 600)
    joint_user(m)
    m.geom(rect("Width*0.15+User.J*0.5", "0", "Width*0.85-User.J*0.5", "Height*0.75-User.J*0.5"), comment="Sitz")
    m.geom(rect("Width*0.05", "Height*0.75+User.J*0.5", "Width*0.95", "Height"), comment="Lehne")
    m.geom(rect("0", "Height*0.1", "Width*0.15-User.J*0.5", "Height*0.7"), comment="Armlehnen")
    m.geom(rect("Width*0.85+User.J*0.5", "Height*0.1", "Width", "Height*0.7"))
    return m


def conference_rect():
    m = furniture("conference_table", "Rectangular conference table",
                  kw("Rechteckiger Konferenztisch", "Rectangular conference table", "Mesa de reuniones rectangular",
                     "Tavolo riunioni rettangolare", "Table de conférence rectangulaire"),
                  kw("Konferenztisch mit Stühlen an beiden Langseiten; die Zahl der Stühle steht in den Shape-Daten.",
                     "Conference table with chairs on both long sides; the number of chairs is in the shape data.",
                     "Mesa de reuniones con sillas en ambos lados largos; el número de sillas está en los datos de la forma.",
                     "Tavolo riunioni con sedie sui due lati lunghi; il numero di sedie è nei dati della forma.",
                     "Table de conférence avec chaises sur les deux grands côtés ; le nombre de chaises est dans les données de la forme."),
                  kw("Konferenztisch, Besprechungstisch, Stühle, Büro, Möbel", "conference table, meeting table, chairs, office, furniture",
                     "mesa de reuniones, sillas, oficina, mueble", "tavolo riunioni, sedie, ufficio, mobile",
                     "table de conférence, table de réunion, chaises, bureau"),
                  "Rechteckiger Konferenztisch (SH-171): Tisch in der Mitte, Stühle (45 x 45 cm) oben und unten,\n"
                  "Prop.Chairs 2 bis 12, oben die Hälfte aufgerundet.", 2400, 1000 + 2 * 500)
    joint_user(m, [("N", "INT(MAX(2,MIN(12,Prop.Chairs)))", None, "Stühle 2 bis 12"),
                   ("Top", "INT((User.N+1)/2)"), ("Bot", "User.N-User.Top"),
                   ("CD", "500 mm", "20 in", "Tiefe eines Stuhls samt Abstand"), ("CW", "450 mm", "18 in")])
    m.props([{"name": "Chairs", "label": CHAIRS["label"], "prompt": CHAIRS["prompt"], "type": 2, "format": q("0"), "value": "8"}])
    m.geom(rect("0", "User.CD", "Width", "Height-User.CD"), comment="der Tisch")
    for side, cnt, cy, ang in (("Top", "User.Top", "Height-User.CD*0.5+User.J", "90 deg"), ("Bot", "User.Bot", "User.CD*0.5-User.J", "-90 deg")):
        for i in range(6):
            cx = f"Width*({2 * i + 1})/(2*{cnt})"
            seat, back = chair_rows(cx, cy, "User.CW", "User.CD*0.8", ang)
            hide = f"{cnt}<{i + 1}"
            m.geom(seat, noshow=hide, comment=f"Stuhl {i + 1} {'oben' if side == 'Top' else 'unten'}" if i == 0 else None)
            m.geom(back, noshow=hide)
    return m


def round_table():
    m = furniture("round_table", "Round table", kw("Runder Tisch", "Round table", "Mesa redonda", "Tavolo rotondo", "Table ronde"),
                  kw("Runder Tisch in Draufsicht, maßstäblich.", "Round table in top view, to scale.", "Mesa redonda en planta, a escala.",
                     "Tavolo rotondo in pianta, in scala.", "Table ronde vue de dessus, à l'échelle."),
                  kw("runder Tisch, Rundtisch, Tisch, Büro, Möbel", "round table, table, office, furniture", "mesa redonda, mesa, mueble",
                     "tavolo rotondo, tavolo, mobile", "table ronde, table, mobilier"),
                  "Runder Tisch (SH-171): eine Ellipse im Kasten.", 1000, 1000)
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")])
    return m


def drawer_unit():
    m = furniture("drawer_unit", "Drawer unit", kw("Schubladenelement", "Drawer unit", "Cajonera", "Cassettiera", "Caisson à tiroirs"),
                  kw("Schubladenelement (Rollcontainer) in Draufsicht, maßstäblich (43 x 60 cm).",
                     "Drawer unit (mobile pedestal) in top view, to scale (43 x 60 cm).",
                     "Cajonera (buc con ruedas) en planta, a escala (43 x 60 cm).",
                     "Cassettiera su ruote in pianta, in scala (43 x 60 cm).",
                     "Caisson à tiroirs sur roulettes vu de dessus, à l'échelle (43 x 60 cm)."),
                  kw("Schublade, Schubladenelement, Rollcontainer, Container, Büro, Möbel",
                     "drawer, drawer unit, pedestal, mobile pedestal, office, furniture",
                     "cajón, cajonera, buc, oficina, mueble", "cassetto, cassettiera, contenitore, ufficio, mobile",
                     "tiroir, caisson, caisson à tiroirs, bureau, mobilier"),
                  "Schubladenelement (SH-171, Schublade): Deckplatte, vorn die Schubladenfront (eine Fuge).", 430, 600)
    joint_user(m)
    cabinet_parts(m, 1, 0.16)
    return m


def file_cabinet():
    m = furniture("file_cabinet", "File cabinet", kw("Aktenschrank", "File cabinet", "Armario archivador", "Armadio per archivio",
                                                      "Armoire à dossiers"),
                  kw("Aktenschrank mit zwei Türen in Draufsicht, maßstäblich (80 x 45 cm).",
                     "File cabinet with two doors in top view, to scale (80 x 45 cm).",
                     "Armario archivador de dos puertas en planta, a escala (80 x 45 cm).",
                     "Armadio per archivio a due ante in pianta, in scala (80 x 45 cm).",
                     "Armoire à dossiers à deux portes vue de dessus, à l'échelle (80 x 45 cm)."),
                  kw("Aktenschrank, Archivschrank, Schrank, Ordner, Büro, Möbel",
                     "file cabinet, filing cabinet, cabinet, archive, office, furniture",
                     "archivador, armario, archivo, oficina, mueble", "armadio, archivio, schedario, ufficio, mobile",
                     "armoire, classeur, archives, bureau, mobilier"),
                  "Aktenschrank (SH-171, Archivschrank): Deckplatte, vorn zwei Türen.", 800, 450)
    joint_user(m)
    cabinet_parts(m, 2, 0.2)
    return m


def boat_table():
    m = furniture("boat_table", "Boat-shaped table",
                  kw("Bootförmiger Tisch", "Boat-shaped table", "Mesa en forma de barco", "Tavolo a barca", "Table en forme de bateau"),
                  kw("Tisch in Bootsform (in der Mitte breiter) in Draufsicht, maßstäblich (240 x 110 cm).",
                     "Boat-shaped table (wider in the middle) in top view, to scale (240 x 110 cm).",
                     "Mesa en forma de barco (más ancha en el centro) en planta, a escala (240 x 110 cm).",
                     "Tavolo a barca (più largo al centro) in pianta, in scala (240 x 110 cm).",
                     "Table en forme de bateau (plus large au milieu) vue de dessus, à l'échelle (240 x 110 cm)."),
                  kw("Bootförmiger Tisch, Bootstisch, Konferenztisch, Tisch, Büro, Möbel",
                     "boat-shaped table, boat table, conference table, table, office, furniture",
                     "mesa en forma de barco, mesa de reuniones, mesa, oficina, mueble",
                     "tavolo a barca, tavolo riunioni, tavolo, ufficio, mobile", "table bateau, table de conférence, table, bureau, mobilier"),
                  "Bootförmiger Tisch (SH-171): gerade Enden (70 % der Tiefe), die Langseiten Kreisbögen.", 2400, 1100)
    m.geom(boat_rows("0", "Height", "Height*0.15"))
    return m


def oval_table():
    m = furniture("oval_table", "Oval table", kw("Ovaler Tisch", "Oval table", "Mesa ovalada", "Tavolo ovale", "Table ovale"),
                  kw("Ovaler Tisch in Draufsicht, maßstäblich (200 x 100 cm).", "Oval table in top view, to scale (200 x 100 cm).",
                     "Mesa ovalada en planta, a escala (200 x 100 cm).", "Tavolo ovale in pianta, in scala (200 x 100 cm).",
                     "Table ovale vue de dessus, à l'échelle (200 x 100 cm)."),
                  kw("ovaler Tisch, Oval, Tisch, Besprechungstisch, Büro, Möbel", "oval table, oval, table, meeting table, office, furniture",
                     "mesa ovalada, óvalo, mesa, oficina, mueble", "tavolo ovale, ovale, tavolo, ufficio, mobile",
                     "table ovale, ovale, table, bureau, mobilier"),
                  "Ovaler Tisch (SH-171): eine Ellipse im Kasten.", 2000, 1000)
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")])
    return m


def private_office_chair():
    m = furniture("private_office_chair", "Private office chair",
                  kw("Chefstuhl", "Private office chair", "Silla de despacho", "Sedia direzionale", "Chaise de bureau privé"),
                  kw("Drehstuhl mit hoher, nach hinten breiterer Lehne für das Einzelbüro, in Draufsicht, maßstäblich.",
                     "Swivel chair with a high back widening to the rear for a private office, in top view, to scale.",
                     "Silla giratoria con respaldo alto, más ancho atrás, para un despacho privado, en planta, a escala.",
                     "Sedia girevole con schienale alto, più largo dietro, per un ufficio privato, in pianta, in scala.",
                     "Chaise pivotante à dossier haut, plus large à l'arrière, pour un bureau privé, vue de dessus, à l'échelle."),
                  kw("Chefstuhl, Privater Bürostuhl, Drehstuhl, Bürostuhl, Büro, Möbel",
                     "private office chair, swivel chair, office chair, manager chair, office, furniture",
                     "silla de despacho, silla giratoria, silla de oficina, oficina, mueble",
                     "sedia direzionale, sedia girevole, sedia da ufficio, ufficio, mobile",
                     "chaise de bureau, siège pivotant, chaise de direction, bureau, mobilier"),
                  "Chefstuhl (SH-171, Privater Bürostuhl): Sitz, zwei Armlehnen, Lehne als Trapez (hinten breiter).", 680, 700)
    joint_user(m)
    m.geom(jrect((0.13, .5), 0, (0.87, -.5), (0.72, -.5)), comment="Sitz")
    m.geom(jpoly([(0.14, (0.72, .5)), (0.86, (0.72, .5)), (0.97, 1), (0.03, 1)]), comment="Lehne")
    m.geom(jrect(0, 0.08, (0.13, -.5), 0.64), comment="Armlehnen")
    m.geom(jrect((0.87, .5), 0.08, 1, 0.64))
    return m


def round_conference():
    m = furniture("round_conference_table", "Round conference table",
                  kw("Runder Konferenztisch", "Round conference table", "Mesa de reuniones redonda", "Tavolo riunioni rotondo",
                     "Table de conférence ronde"),
                  kw("Runder Tisch mit Stühlen ringsum; die Zahl der Stühle steht in den Shape-Daten.",
                     "Round table with chairs all around; the number of chairs is in the shape data.",
                     "Mesa redonda con sillas alrededor; el número de sillas está en los datos de la forma.",
                     "Tavolo rotondo con sedie tutt'intorno; il numero di sedie è nei dati della forma.",
                     "Table ronde entourée de chaises ; le nombre de chaises est dans les données de la forme."),
                  kw("Runder Konferenztisch, Rundtisch, Besprechungstisch, Stühle, Büro, Möbel",
                     "round conference table, round table, meeting table, chairs, office, furniture",
                     "mesa de reuniones redonda, mesa redonda, sillas, oficina, mueble",
                     "tavolo riunioni rotondo, tavolo rotondo, sedie, ufficio, mobile",
                     "table de conférence ronde, table ronde, chaises, bureau, mobilier"),
                  "Runder Konferenztisch (SH-171): Tisch Ø 120 cm, Prop.Chairs 2 bis 8 Stühle ringsum.", 1200 + 2 * 500, 1200 + 2 * 500)
    chairs_user(m, 2, 8, 6)
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5-User.CD", "Height*0.5-User.CD")], comment="der Tisch")
    ring_chairs(m, 8)
    return m


def oval_conference():
    m = furniture("oval_conference_table", "Oval conference table",
                  kw("Ovaler Konferenztisch", "Oval conference table", "Mesa de reuniones ovalada", "Tavolo riunioni ovale",
                     "Table de conférence ovale"),
                  kw("Ovaler Tisch mit Stühlen ringsum; die Zahl der Stühle steht in den Shape-Daten.",
                     "Oval table with chairs all around; the number of chairs is in the shape data.",
                     "Mesa ovalada con sillas alrededor; el número de sillas está en los datos de la forma.",
                     "Tavolo ovale con sedie tutt'intorno; il numero di sedie è nei dati della forma.",
                     "Table ovale entourée de chaises ; le nombre de chaises est dans les données de la forme."),
                  kw("Ovaler Konferenztisch, ovaler Tisch, Besprechungstisch, Stühle, Büro, Möbel",
                     "oval conference table, oval table, meeting table, chairs, office, furniture",
                     "mesa de reuniones ovalada, mesa ovalada, sillas, oficina, mueble",
                     "tavolo riunioni ovale, tavolo ovale, sedie, ufficio, mobile",
                     "table de conférence ovale, table ovale, chaises, bureau, mobilier"),
                  "Ovaler Konferenztisch (SH-171): Tisch 240 x 120 cm, Prop.Chairs 2 bis 10 Stühle ringsum.",
                  2400 + 2 * 500, 1200 + 2 * 500)
    chairs_user(m, 2, 10, 8)
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5-User.CD", "Height*0.5-User.CD")], comment="der Tisch")
    ring_chairs(m, 10)
    return m


def boat_conference():
    m = furniture("boat_conference_table", "Boat-shaped conference table",
                  kw("Bootförmiger Konferenztisch", "Boat-shaped conference table", "Mesa de reuniones en forma de barco",
                     "Tavolo riunioni a barca", "Table de conférence en forme de bateau"),
                  kw("Tisch in Bootsform mit Stühlen an beiden Langseiten; die Zahl der Stühle steht in den Shape-Daten.",
                     "Boat-shaped table with chairs on both long sides; the number of chairs is in the shape data.",
                     "Mesa en forma de barco con sillas en ambos lados largos; el número de sillas está en los datos de la forma.",
                     "Tavolo a barca con sedie sui due lati lunghi; il numero di sedie è nei dati della forma.",
                     "Table en forme de bateau avec chaises sur les deux grands côtés ; le nombre de chaises est dans les données de la forme."),
                  kw("Bootförm. Tisch mit Stühlen, Bootstisch, Konferenztisch, Stühle, Büro, Möbel",
                     "boat-shaped conference table, boat table, conference table, chairs, office, furniture",
                     "mesa de reuniones en forma de barco, mesa de reuniones, sillas, oficina, mueble",
                     "tavolo riunioni a barca, tavolo riunioni, sedie, ufficio, mobile",
                     "table de conférence bateau, table de conférence, chaises, bureau, mobilier"),
                  "Bootförmiger Konferenztisch (SH-171): Tisch 300 x 120 cm wie der bootförmige Tisch, Prop.Chairs 2 bis 12,\n"
                  "oben die Hälfte aufgerundet.  Die Stühle stehen über 90 % der Länge auf der Kante (als Parabel durch\n"
                  "dieselben drei Punkte wie der Bogen gerechnet) und sehen senkrecht auf sie.", 3000, 1200 + 2 * 500)
    chairs_user(m, 2, 12, 8, [("Top", "INT((User.N+1)/2)"), ("Bot", "User.N-User.Top")])
    s = "(Height-User.CD*2)*0.15"
    m.geom(boat_rows("User.CD", "Height-User.CD", s), comment="der Tisch")
    for side, cnt in (("Top", "User.Top"), ("Bot", "User.Bot")):
        for i in range(6):
            u = f"(0.05+0.9*{2 * i + 1}/(2*{cnt}))"
            d = f"({u}-0.5)"
            if side == "Top":
                ye, ang = f"Height-User.CD-4*{s}*{d}*{d}", f"ATAN2(Width,8*{s}*{d})"
            else:
                ye, ang = f"User.CD+4*{s}*{d}*{d}", f"ATAN2(-Width,8*{s}*{d})"
            chair_at(m, f"Width*{u}+{OFF}*COS({ang})", f"{ye}+{OFF}*SIN({ang})", ang, f"{cnt}<{i + 1}",
                     f"Stühle {'oben' if side == 'Top' else 'unten'}" if i == 0 else None)
    return m


def trapezoid_conference():
    m = furniture("trapezoid_conference_table", "Trapezoidal conference table",
                  kw("Trapezförmiger Konferenztisch", "Trapezoidal conference table", "Mesa de reuniones trapezoidal",
                     "Tavolo riunioni trapezoidale", "Table de conférence trapézoïdale"),
                  kw("Trapeztisch mit Stühlen an der langen und den schrägen Seiten, die kurze Seite bleibt frei; die Zahl der Stühle steht in den Shape-Daten.",
                     "Trapezoidal table with chairs on the long and the slanted sides, the short side stays free; the number of chairs is in the shape data.",
                     "Mesa trapezoidal con sillas en el lado largo y en los oblicuos, el lado corto queda libre; el número de sillas está en los datos de la forma.",
                     "Tavolo trapezoidale con sedie sul lato lungo e su quelli obliqui, il lato corto resta libero; il numero di sedie è nei dati della forma.",
                     "Table trapézoïdale avec chaises sur le grand côté et les côtés obliques, le petit côté reste libre ; le nombre de chaises est dans les données de la forme."),
                  kw("Trapezförm. Konferenztisch, Trapeztisch, Konferenztisch, Stühle, Büro, Möbel",
                     "trapezoidal conference table, trapezoid table, conference table, chairs, office, furniture",
                     "mesa de reuniones trapezoidal, mesa trapezoidal, sillas, oficina, mueble",
                     "tavolo riunioni trapezoidale, tavolo trapezoidale, sedie, ufficio, mobile",
                     "table de conférence trapézoïdale, table trapézoïdale, chaises, bureau, mobilier"),
                  "Trapezförmiger Konferenztisch (SH-171): Tisch 300/160 x 120 cm, die lange Seite vorn (unten), die kurze\n"
                  "frei (Leinwand); Prop.Chairs 3 bis 10: je Schrägseite INT(N/4), höchstens 2, die übrigen vorn.",
                  3000 + 2 * 300, 500 + 1200 + 100)
    chairs_user(m, 3, 10, 6, [("Side", "MIN(2,INT(User.N/4))"), ("Bot", "User.N-User.Side*2")])
    mg, tp = "User.CD*0.6", "User.CD*0.2"
    dx = f"(Width-{mg}*2)*0.23333"
    dy = f"(Height-{tp}-User.CD)"
    m.geom(poly([(mg, "User.CD"), (f"Width-{mg}", "User.CD"), (f"Width-{mg}-{dx}", f"Height-{tp}"), (f"{mg}+{dx}", f"Height-{tp}")]),
           comment="der Tisch: vorn 300 cm, hinten 160 cm")
    for i in range(6):
        cx = f"{mg}+(Width-{mg}*2)*({2 * i + 1})/(2*User.Bot)"
        chair_at(m, cx, "User.CD*0.5-User.J", "-90 deg", f"User.Bot<{i + 1}", "Stühle vorn" if i == 0 else None)
    for side in ("L", "R"):
        for i in range(2):
            p = f"(0.2+0.65*{2 * i + 1}/(2*User.Side))"
            if side == "L":
                ex, ang = f"{mg}+{p}*{dx}", f"ATAN2({dx},-{dy})"
            else:
                ex, ang = f"Width-{mg}-{p}*{dx}", f"ATAN2({dx},{dy})"
            ey = f"User.CD+{p}*{dy}"
            chair_at(m, f"{ex}+{OFF}*COS({ang})", f"{ey}+{OFF}*SIN({ang})", ang, f"User.Side<{i + 1}",
                     f"Stühle an der {'linken' if side == 'L' else 'rechten'} Schrägseite" if i == 0 else None)
    return m


def office_stool():
    m = furniture("stool", "Stool", kw("Hocker", "Stool", "Taburete", "Sgabello", "Tabouret"),
                  kw("Drehhocker mit Fußring in Draufsicht, maßstäblich (Ø 45 cm).", "Swivel stool with a foot ring in top view, to scale (Ø 45 cm).",
                     "Taburete giratorio con aro reposapiés en planta, a escala (Ø 45 cm).",
                     "Sgabello girevole con poggiapiedi ad anello in pianta, in scala (Ø 45 cm).",
                     "Tabouret pivotant avec repose-pieds circulaire vu de dessus, à l'échelle (Ø 45 cm)."),
                  kw("Hocker, Drehhocker, Bürohocker, Sitz, Büro, Möbel", "stool, swivel stool, office stool, seat, office, furniture",
                     "taburete, taburete giratorio, asiento, oficina, mueble", "sgabello, sgabello girevole, seduta, ufficio, mobile",
                     "tabouret, tabouret pivotant, siège, bureau, mobilier"),
                  "Hocker (SH-171): runder Sitz im Fußring (Ring mit Loch, Fuge dazwischen).", 450, 450)
    joint_user(m)
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5"), ellipse("Width*0.5", "Height*0.5", "Width*0.42", "Height*0.42")],
           comment="Fußring")
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.42-User.J", "Height*0.42-User.J")], comment="Sitz")
    return m


def side_table():
    m = furniture("side_table", "Side table", kw("Beistelltisch", "Side table", "Mesa auxiliar", "Tavolino", "Table d'appoint"),
                  kw("Beistelltisch mit eingelegter Platte in Draufsicht, maßstäblich (55 x 55 cm).",
                     "Side table with an inset top in top view, to scale (55 x 55 cm).",
                     "Mesa auxiliar con tablero encastrado en planta, a escala (55 x 55 cm).",
                     "Tavolino con piano incassato in pianta, in scala (55 x 55 cm).",
                     "Table d'appoint avec plateau encastré vue de dessus, à l'échelle (55 x 55 cm)."),
                  kw("Beistelltisch, Bequemer Tisch, Couchtisch, Tischchen, Lounge, Möbel", "side table, end table, coffee table, lounge, furniture",
                     "mesa auxiliar, mesita, mesa de centro, mueble", "tavolino, tavolino di servizio, tavolino da salotto, mobile",
                     "table d'appoint, bout de canapé, table basse, mobilier"),
                  "Beistelltisch (SH-171, Bequemer Tisch): Rahmen mit Loch, darin die Platte mit Fuge.", 550, 550)
    joint_user(m)
    m.geom(frac_rect(0, 0, 1, 1) + frac_rect(0.12, 0.12, 0.88, 0.88), comment="Rahmen")
    m.geom(jrect((0.12, 1), (0.12, 1), (0.88, -1), (0.88, -1)), comment="Platte")
    return m


def executive_desk():
    m = furniture("executive_desk", "Executive desk", kw("Chefschreibtisch", "Executive desk", "Escritorio de dirección",
                                                          "Scrivania direzionale", "Bureau de direction"),
                  kw("Großer Schreibtisch mit Schreibunterlage und Blende an der Rückseite in Draufsicht, maßstäblich (200 x 100 cm).",
                     "Large desk with a writing pad and a modesty panel at the back in top view, to scale (200 x 100 cm).",
                     "Escritorio grande con vade y faldón trasero en planta, a escala (200 x 100 cm).",
                     "Grande scrivania con sottomano e pannello frontale sul retro in pianta, in scala (200 x 100 cm).",
                     "Grand bureau avec sous-main et voile de fond à l'arrière vu de dessus, à l'échelle (200 x 100 cm)."),
                  kw("Chefschreibtisch, Privater Büroschreibtisch, Schreibtisch, Direktion, Büro, Möbel",
                     "executive desk, private office desk, desk, management, office, furniture",
                     "escritorio de dirección, escritorio, despacho, oficina, mueble",
                     "scrivania direzionale, scrivania, direzione, ufficio, mobile", "bureau de direction, bureau, direction, mobilier"),
                  "Chefschreibtisch (SH-171, Privater Büroschreibtisch): Platte mit Loch für die Schreibunterlage, die Unterlage,\n"
                  "hinten die Blende (je eine Fuge).", 2000, 1000)
    joint_user(m)
    m.geom(jrect(0, 0, 1, (0.9, -.5)) + frac_rect(0.3, 0.1, 0.7, 0.5), comment="Platte")
    m.geom(jrect((0.3, 1), (0.1, 1), (0.7, -1), (0.5, -1)), comment="Schreibunterlage")
    m.geom(jrect(0, (0.9, .5), 1, 1), comment="Blende")
    return m


def sideboard():
    m = furniture("sideboard", "Sideboard", kw("Sideboard", "Sideboard", "Aparador", "Credenza", "Buffet bas"),
                  kw("Sideboard mit vier Fronten in Draufsicht, maßstäblich (180 x 45 cm).",
                     "Sideboard with four fronts in top view, to scale (180 x 45 cm).",
                     "Aparador con cuatro frentes en planta, a escala (180 x 45 cm).",
                     "Credenza con quattro frontali in pianta, in scala (180 x 45 cm).",
                     "Buffet bas à quatre façades vu de dessus, à l'échelle (180 x 45 cm)."),
                  kw("Sideboard, Anrichte, Schrank, Lowboard, Büro, Möbel", "sideboard, credenza, cabinet, lowboard, office, furniture",
                     "aparador, armario bajo, oficina, mueble", "credenza, madia, mobile basso, ufficio", "buffet bas, bahut, meuble bas, bureau, mobilier"),
                  "Sideboard (SH-171): Deckplatte, vorn vier Fronten.", 1800, 450)
    joint_user(m)
    cabinet_parts(m, 4, 0.2)
    return m


def armchair(stencil):
    office = stencil == "office"
    m = furniture("armchair", "Armchair", kw("Sessel", "Armchair", "Sillón", "Poltrona", "Fauteuil"),
                  kw(f"Polstersessel{' für Lounge und Besprechungsecke' if office else ''} in Draufsicht, maßstäblich (85 x 85 cm).",
                     f"Upholstered armchair{' for lounges and meeting corners' if office else ''} in top view, to scale (85 x 85 cm).",
                     f"Sillón tapizado{' para zonas de espera y reuniones' if office else ''} en planta, a escala (85 x 85 cm).",
                     f"Poltrona imbottita{' per lounge e angoli riunione' if office else ''} in pianta, in scala (85 x 85 cm).",
                     f"Fauteuil rembourré{' pour salons et coins de réunion' if office else ''} vu de dessus, à l'échelle (85 x 85 cm)."),
                  kw("Sessel, Wohnzimmersessel, Polstersessel, Lounge, Wohnzimmer, Möbel",
                     "armchair, easy chair, lounge chair, club chair, living room, furniture",
                     "sillón, butaca, sillón tapizado, salón, mueble", "poltrona, poltrona imbottita, salotto, soggiorno, mobile",
                     "fauteuil, fauteuil club, fauteuil rembourré, salon, mobilier"),
                  f"Sessel ({'SH-171' if office else 'SH-192'}, Wohnzimm…): Rückenlehne, zwei Armlehnen, ein Sitzkissen, wie ein Teil des Sofas.",
                  850, 850)
    joint_user(m)
    sofa_parts(m, 1, 0.18, 0.24)
    return m


def corner_desk():
    m = furniture("corner_desk", "Corner desk", kw("Ecktisch", "Corner desk", "Mesa de esquina", "Scrivania angolare", "Bureau d'angle"),
                  kw("Winkelschreibtisch (160 x 160 cm, 80 cm tief) mit schräger Innenecke in Draufsicht, maßstäblich.",
                     "L-shaped corner desk (160 x 160 cm, 80 cm deep) with a bevelled inner corner in top view, to scale.",
                     "Escritorio en L (160 x 160 cm, 80 cm de fondo) con esquina interior achaflanada en planta, a escala.",
                     "Scrivania ad angolo (160 x 160 cm, profonda 80 cm) con angolo interno smussato in pianta, in scala.",
                     "Bureau d'angle en L (160 x 160 cm, 80 cm de profondeur) avec angle intérieur biseauté vu de dessus, à l'échelle."),
                  kw("Ecktisch, Winkelschreibtisch, Eckschreibtisch, Schreibtisch, Büro, Möbel",
                     "corner desk, L-shaped desk, desk, workstation, office, furniture",
                     "mesa de esquina, escritorio en L, escritorio, oficina, mueble",
                     "scrivania angolare, scrivania a L, scrivania, ufficio, mobile", "bureau d'angle, bureau en L, bureau, poste de travail, mobilier"),
                  "Ecktisch (SH-171): L-förmige Platte an Wänden oben und links, die Innenecke unter 45° geschlossen\n"
                  "(man sitzt rechts unten, vor der Ecke).", 1600, 1600)
    m.geom(poly([("0", "0"), (W(0.5), "0"), (W(0.5), H(0.3)), (W(0.7), H(0.5)), ("Width", H(0.5)), ("Width", "Height"), ("0", "Height")]))
    return m


def corner_plate():
    m = furniture("corner_connector", "Corner connector", kw("Eckverbindung", "Corner connector", "Unión de esquina", "Raccordo angolare",
                                                              "Liaison d'angle"),
                  kw("Quadratische Verbindungsplatte (80 x 80 cm) für zwei Tische im rechten Winkel, in Draufsicht, maßstäblich.",
                     "Square connecting top (80 x 80 cm) for two tables at a right angle, in top view, to scale.",
                     "Tablero de unión cuadrado (80 x 80 cm) para dos mesas en ángulo recto, en planta, a escala.",
                     "Piano di raccordo quadrato (80 x 80 cm) per due tavoli ad angolo retto, in pianta, in scala.",
                     "Plateau de liaison carré (80 x 80 cm) pour deux tables à angle droit, vu de dessus, à l'échelle."),
                  kw("Eckfläche, Eckverbindung, Verkettungsplatte, Eckplatte, Tisch, Büro",
                     "corner connector, corner top, linking top, desk connector, table, office",
                     "unión de esquina, tablero de unión, esquinero, mesa, oficina",
                     "raccordo angolare, piano di raccordo, angolare, tavolo, ufficio",
                     "liaison d'angle, plateau d'angle, angle de liaison, table, bureau"),
                  "Eckverbindung (SH-171, Eckfläche): quadratische Platte zwischen zwei Tischen im rechten Winkel.", 800, 800)
    m.geom(frac_rect(0, 0, 1, 1))
    return m


def rounded_corner_plate():
    m = furniture("rounded_corner_connector", "Rounded corner connector",
                  kw("Runde Eckplatte", "Rounded corner connector", "Unión de esquina redondeada", "Raccordo angolare tondo",
                     "Liaison d'angle arrondie"),
                  kw("Viertelkreisplatte (Radius 80 cm) für zwei Tische im rechten Winkel, außen gerundet, in Draufsicht, maßstäblich.",
                     "Quarter-circle top (radius 80 cm) for two tables at a right angle, rounded outside, in top view, to scale.",
                     "Tablero de un cuarto de círculo (radio 80 cm) para dos mesas en ángulo recto, redondeado por fuera, en planta, a escala.",
                     "Piano a quarto di cerchio (raggio 80 cm) per due tavoli ad angolo retto, arrotondato all'esterno, in pianta, in scala.",
                     "Plateau en quart de cercle (rayon 80 cm) pour deux tables à angle droit, arrondi à l'extérieur, vu de dessus, à l'échelle."),
                  kw("Ecke abgerundet, runde Eckplatte, Viertelkreis, Verkettungsplatte, Tisch, Büro",
                     "rounded corner connector, quarter circle, corner top, linking top, table, office",
                     "unión de esquina redondeada, cuarto de círculo, esquinero, mesa, oficina",
                     "raccordo angolare tondo, quarto di cerchio, angolare, tavolo, ufficio",
                     "liaison d'angle arrondie, quart de cercle, plateau d'angle, table, bureau"),
                  "Runde Eckplatte (SH-171, Ecke abgerundet): Viertelkreis um die Ecke rechts unten (dort sitzt man),\n"
                  "die Tische schließen an der unteren und der rechten Kante an.", 800, 800)
    m.geom([moveto("Width", "0"), lineto("0", "0"), earcto("Width", "Height", W(1 - 0.70711), H(0.70711)), lineto("Width", "0")])
    return m


def trapezoid_table():
    m = furniture("trapezoid_table", "Trapezoidal table", kw("Trapeztisch", "Trapezoidal table", "Mesa trapezoidal", "Tavolo trapezoidale",
                                                               "Table trapézoïdale"),
                  kw("Trapeztisch (160/80 x 69 cm, Seiten unter 60°) in Draufsicht, maßstäblich; zwei ergeben ein Sechseck.",
                     "Trapezoidal table (160/80 x 69 cm, sides at 60°) in top view, to scale; two make a hexagon.",
                     "Mesa trapezoidal (160/80 x 69 cm, lados a 60°) en planta, a escala; dos forman un hexágono.",
                     "Tavolo trapezoidale (160/80 x 69 cm, lati a 60°) in pianta, in scala; due formano un esagono.",
                     "Table trapézoïdale (160/80 x 69 cm, côtés à 60°) vue de dessus, à l'échelle ; deux forment un hexagone."),
                  kw("Trapeztisch, Trapezförmiger Tisch, Seminartisch, Tisch, Schulung, Büro",
                     "trapezoidal table, trapezoid table, training table, table, seminar, office",
                     "mesa trapezoidal, mesa de formación, mesa, seminario, oficina",
                     "tavolo trapezoidale, tavolo per formazione, tavolo, seminario, ufficio",
                     "table trapézoïdale, table de formation, table, séminaire, bureau"),
                  "Trapeztisch (SH-171): die lange Seite vorn (unten).", 1600, 693)
    m.geom(poly([("0", "0"), ("Width", "0"), (W(0.75), "Height"), (W(0.25), "Height")]))
    return m


def modular_trapezoid():
    m = furniture("modular_trapezoid_tables", "Modular trapezoidal tables",
                  kw("Trapez-Modultische", "Modular trapezoidal tables", "Mesas trapezoidales modulares", "Tavoli trapezoidali modulari",
                     "Tables trapézoïdales modulaires"),
                  kw("Reihe von Trapeztischen, abwechselnd gedreht; die Zahl der Tische steht in den Shape-Daten.",
                     "Row of trapezoidal tables, alternately turned; the number of tables is in the shape data.",
                     "Fila de mesas trapezoidales, giradas alternadamente; el número de mesas está en los datos de la forma.",
                     "Fila di tavoli trapezoidali, girati alternativamente; il numero di tavoli è nei dati della forma.",
                     "Rangée de tables trapézoïdales, tournées en alternance ; le nombre de tables est dans les données de la forme."),
                  kw("Modulare trapezförmige Tische, Trapeztisch, Modultisch, Tischreihe, Schulung, Büro",
                     "modular trapezoidal tables, trapezoid table, modular table, row of tables, training, office",
                     "mesas trapezoidales modulares, mesa modular, fila de mesas, formación, oficina",
                     "tavoli trapezoidali modulari, tavolo modulare, fila di tavoli, formazione, ufficio",
                     "tables trapézoïdales modulaires, table modulaire, rangée de tables, formation, bureau"),
                  "Trapez-Modultische (SH-171, Modulare trapezförmige Tische): Prop.Tables 1 bis 8 Trapeztische (160/80 x 69 cm),\n"
                  "abwechselnd mit der langen Seite unten und oben; jeder rückt um 1,5 x 80 cm weiter.  Die Breite ist\n"
                  "Tische x 1,5 + 0,5 Raster (User.P); zieht man sie selbst, schickt SETATREF das neue Raster nach User.P.\n"
                  "Die Schrägen bekommen die Fuge waagrecht (0,577 J: senkrecht gemessen eine halbe Fuge).", 4000, 693)
    m.cell("Width", "SETATREF(User.P,SETATREFEVAL(SETATREFEXPR()/User.K))*User.K")
    joint_user(m, [("N", "INT(MAX(1,MIN(8,Prop.Tables)))", None, "Tische 1 bis 8"),
                   ("K", "User.N*1.5+0.5", None, "die Breite in Rastern (halbe lange Seite)"),
                   ("P", "800 mm", f"{n(800 / 25.4)} in", "das Raster, wie Ziehen es setzt")])
    m.props([{"name": "Tables", "label": TABLES["label"], "prompt": TABLES["prompt"], "type": 2, "format": q("0"), "value": "3"}])
    s = "User.J*0.57735"
    for k in range(8):
        x = lambda f: "0" if 1.5 * k + f == 0 else f"Width*{n(1.5 * k + f)}/User.K"
        sl = f"+{s}" if k > 0 else ""
        sr = f"-IF(User.N>{k + 1},{s},0)"
        if k % 2 == 0:
            pts = [(x(0) + sl, "0"), (x(2) + sr, "0"), (x(1.5) + sr, "Height"), (x(0.5) + sl, "Height")]
        else:
            pts = [(x(0.5) + sl, "0"), (x(1.5) + sr, "0"), (x(2) + sr, "Height"), (x(0) + sl, "Height")]
        m.geom(poly(pts), noshow=f"User.N<{k + 1}", comment=f"Tisch {k + 1}" + (" (lange Seite unten)" if k == 0 else " (lange Seite oben)" if k == 1 else ""))
    return m


def modular_round():
    m = furniture("modular_round_tables", "Modular round tables",
                  kw("Rund-Modultische", "Modular round tables", "Mesas modulares redondas", "Tavoli modulari circolari",
                     "Tables modulaires rondes"),
                  kw("Bogentische (je 45°), die sich zu einem Bogen oder Ring fügen; die Zahl der Tische steht in den Shape-Daten.",
                     "Curved tables (45° each) that join into an arc or a ring; the number of tables is in the shape data.",
                     "Mesas curvas (45° cada una) que forman un arco o un anillo; el número de mesas está en los datos de la forma.",
                     "Tavoli curvi (45° ciascuno) che formano un arco o un anello; il numero di tavoli è nei dati della forma.",
                     "Tables courbes (45° chacune) qui forment un arc ou un anneau ; le nombre de tables est dans les données de la forme."),
                  kw("Modulare Rundtische, Bogentisch, Ringtisch, Segment, Konferenz, Büro",
                     "modular round tables, curved table, ring table, segment, conference, office",
                     "mesas modulares redondas, mesa curva, mesa en anillo, segmento, conferencia, oficina",
                     "tavoli modulari circolari, tavolo curvo, tavolo ad anello, segmento, conferenza, ufficio",
                     "tables modulaires rondes, table courbe, table en anneau, segment, conférence, bureau"),
                  "Rund-Modultische (SH-171, Modulare Rundtische): Prop.Tables 1 bis 8 Ringsegmente zu 45° (außen Ø 320 cm,\n"
                  "75 cm tief), der Bogen mittig oben; acht schließen den Ring.  Der Kasten ist der ganze Ring.\n"
                  "Die Fuge liegt quer zum Ring (eine halbe je Seite, tangential verschoben).", 3200, 3200)
    joint_user(m, [("N", "INT(MAX(1,MIN(8,Prop.Tables)))", None, "Tische 1 bis 8")])
    m.props([{"name": "Tables", "label": TABLES["label"], "prompt": TABLES["prompt"], "type": 2, "format": q("0"), "value": "4"}])
    hj = "User.J*0.5"
    ro, ri = ("Width*0.5", "Height*0.5"), ("Width*0.26563", "Height*0.26563")

    def on(r, a, sgn=0):
        x, y = f"Width*0.5+{r[0]}*COS({a})", f"Height*0.5+{r[1]}*SIN({a})"
        if sgn > 0:
            return f"{x}+{hj}*SIN({a})", f"{y}-{hj}*COS({a})"
        if sgn < 0:
            return f"{x}-{hj}*SIN({a})", f"{y}+{hj}*COS({a})"
        return x, y
    for k in range(8):
        a0, a1, am = (f"(90 deg+(User.N*0.5-{n(k + f)})*45 deg)" for f in (0, 1, 0.5))
        so, eo, si, ei = on(ro, a0, 1), on(ro, a1, -1), on(ri, a0, 1), on(ri, a1, -1)
        rows = [moveto(*so), earcto(*eo, *on(ro, am), "0 deg", "Width/Height"), lineto(*ei),
                earcto(*si, *on(ri, am), "0 deg", "Width/Height"), lineto(*so)]
        m.geom(rows, noshow=f"User.N<{k + 1}", comment="Ringsegmente zu 45°, von links nach rechts" if k == 0 else None)
    return m


def reception_desk():
    m = furniture("reception_desk", "Reception desk", kw("Empfangstheke", "Reception desk", "Mostrador de recepción", "Bancone reception",
                                                          "Banque d'accueil"),
                  kw("Empfangstheke mit Arbeitsplatte und erhöhtem Tresen (L-förmig) in Draufsicht, maßstäblich (240 x 110 cm).",
                     "Reception desk with a work top and a raised L-shaped counter in top view, to scale (240 x 110 cm).",
                     "Mostrador de recepción con encimera de trabajo y barra elevada en L en planta, a escala (240 x 110 cm).",
                     "Bancone reception con piano di lavoro e banco rialzato a L in pianta, in scala (240 x 110 cm).",
                     "Banque d'accueil avec plan de travail et comptoir surélevé en L vue de dessus, à l'échelle (240 x 110 cm)."),
                  kw("Empfangstheke, Empfang, Theke, Tresen, Rezeption, Büro, Möbel",
                     "reception desk, reception, counter, front desk, lobby, office, furniture",
                     "mostrador de recepción, recepción, mostrador, oficina, mueble",
                     "bancone reception, reception, bancone, accoglienza, ufficio, mobile",
                     "banque d'accueil, accueil, comptoir, réception, bureau, mobilier"),
                  "Empfangstheke (SH-171): vorn (unten) die Arbeitsplatte der Empfangskraft, hinten und rechts der erhöhte\n"
                  "Tresen für die Besucher als ein L (eine Fuge dazwischen).", 2400, 1100)
    joint_user(m)
    m.geom(jpoly([(0, (0.72, .5)), ((0.86, .5), (0.72, .5)), ((0.86, .5), 0), (1, 0), (1, 1), (0, 1)]), comment="Tresen")
    m.geom(jrect(0, 0, (0.86, -.5), (0.72, -.5)), comment="Arbeitsplatte")
    return m


def executive_chair():
    m = furniture("executive_chair", "Executive chair", kw("Chefsessel", "Executive chair", "Sillón de dirección", "Poltrona direzionale",
                                                            "Fauteuil de direction"),
                  kw("Drehsessel mit gepolsterten Armlehnen, hoher Lehne und Kopfstütze in Draufsicht, maßstäblich.",
                     "Swivel armchair with padded armrests, a high back and a headrest in top view, to scale.",
                     "Sillón giratorio con reposabrazos acolchados, respaldo alto y reposacabezas en planta, a escala.",
                     "Poltrona girevole con braccioli imbottiti, schienale alto e poggiatesta in pianta, in scala.",
                     "Fauteuil pivotant à accoudoirs rembourrés, dossier haut et appui-tête vu de dessus, à l'échelle."),
                  kw("Chefsessel, Drehsessel, Bürosessel, Direktion, Büro, Möbel",
                     "executive chair, swivel armchair, office armchair, management, office, furniture",
                     "sillón de dirección, sillón giratorio, oficina, mueble", "poltrona direzionale, poltrona girevole, ufficio, mobile",
                     "fauteuil de direction, fauteuil pivotant, bureau, mobilier"),
                  "Chefsessel (SH-171): Sitz, breite Armlehnen, Lehne, dahinter die Kopfstütze, je eine Fläche mit Fuge.", 760, 820)
    joint_user(m)
    m.geom(jrect((0.18, .5), 0, (0.82, -.5), (0.68, -.5)), comment="Sitz")
    m.geom(jrect(0, 0.04, (0.18, -.5), (0.68, -.5)), comment="Armlehnen")
    m.geom(jrect((0.82, .5), 0.04, 1, (0.68, -.5)))
    m.geom(jrect(0.04, (0.68, .5), 0.96, (0.9, -.5)), comment="Lehne")
    m.geom(jrect(0.3, (0.9, .5), 0.7, 1), comment="Kopfstütze")
    return m


def sofa_corner():
    m = furniture("sofa_corner", "Sofa corner", kw("Sofa-Eckstück", "Sofa corner", "Esquinero de sofá", "Angolo del divano", "Angle de canapé"),
                  kw("Eckstück mit Lehne an zwei Seiten, das zwei Sofas im rechten Winkel verbindet (Sitz innen), in Draufsicht, maßstäblich.",
                     "Corner piece with a back on two sides that joins two sofas at a right angle (seat inside), in top view, to scale.",
                     "Pieza de esquina con respaldo en dos lados que une dos sofás en ángulo recto (asiento por dentro), en planta, a escala.",
                     "Elemento angolare con schienale su due lati che unisce due divani ad angolo retto (seduta all'interno), in pianta, in scala.",
                     "Élément d'angle avec dossier sur deux côtés qui relie deux canapés à angle droit (assise à l'intérieur), vu de dessus, à l'échelle."),
                  kw("Sofaverbindung nach innen, Sofa-Eckstück, Ecksofa, Sofa, Lounge, Möbel",
                     "sofa corner, corner piece, corner sofa, sofa, lounge, furniture",
                     "esquinero de sofá, sofá rinconero, sofá, mueble", "angolo del divano, divano angolare, divano, mobile",
                     "angle de canapé, canapé d'angle, canapé, mobilier"),
                  "Sofa-Eckstück (SH-171, Sofaverbindung nach innen): die Lehne als L oben und links, der Sitz innen;\n"
                  "rechts schließt ein Sofa an, unten ein um 90° gedrehtes.  Maße wie das Sofa (85 cm tief).", 850, 850)
    joint_user(m)
    m.geom(jpoly([(0, 0), ((0.24, -.5), 0), ((0.24, -.5), (0.76, .5)), (1, (0.76, .5)), (1, 1), (0, 1)]), comment="Lehne (L)")
    m.geom(jrect((0.24, .5), 0, 1, (0.76, -.5)), comment="Sitz")
    return m


def visitor_chair():
    m = furniture("visitor_chair", "Visitor chair", kw("Besucherstuhl", "Visitor chair", "Silla de visita", "Sedia per visitatori", "Chaise visiteur"),
                  kw("Besucherstuhl mit Armlehnen in Draufsicht, maßstäblich (56 x 56 cm).",
                     "Visitor chair with armrests in top view, to scale (56 x 56 cm).",
                     "Silla de visita con reposabrazos en planta, a escala (56 x 56 cm).",
                     "Sedia per visitatori con braccioli in pianta, in scala (56 x 56 cm).",
                     "Chaise visiteur avec accoudoirs vue de dessus, à l'échelle (56 x 56 cm)."),
                  kw("Gästestuhl, Besucherstuhl, Stuhl, Konferenzstuhl, Büro, Möbel",
                     "visitor chair, guest chair, chair, conference chair, office, furniture",
                     "silla de visita, silla de invitados, silla, oficina, mueble", "sedia per visitatori, sedia ospiti, sedia, ufficio, mobile",
                     "chaise visiteur, chaise d'invité, chaise, bureau, mobilier"),
                  "Besucherstuhl (SH-171, Gästestuhl): Sitz, schmale Lehne über die ganze Breite, kurze Armlehnen.", 560, 560)
    joint_user(m)
    m.geom(jrect((0.08, .5), 0, (0.92, -.5), (0.84, -.5)), comment="Sitz")
    m.geom(jrect(0, (0.84, .5), 1, 1), comment="Lehne")
    m.geom(jrect(0, 0.25, (0.08, -.5), 0.72), comment="Armlehnen")
    m.geom(jrect((0.92, .5), 0.25, 1, 0.72))
    return m


def office_sofa():
    m = furniture("sofa", "Sofa", kw("Sofa", "Sofa", "Sofá", "Divano", "Canapé"),
                  kw("Dreisitzer-Sofa für Lounge und Empfang in Draufsicht, maßstäblich (190 x 85 cm); passt zum Sofa-Eckstück.",
                     "Three-seat sofa for lounges and receptions in top view, to scale (190 x 85 cm); fits the sofa corner.",
                     "Sofá de tres plazas para zonas de espera y recepción en planta, a escala (190 x 85 cm); encaja con el esquinero.",
                     "Divano a tre posti per lounge e reception in pianta, in scala (190 x 85 cm); si abbina all'angolo del divano.",
                     "Canapé trois places pour salons et accueil vu de dessus, à l'échelle (190 x 85 cm) ; s'accorde avec l'angle de canapé."),
                  kw("Sofa, Couch, Lounge, Empfang, Büro, Möbel", "sofa, couch, lounge, reception, office, furniture",
                     "sofá, recepción, sala de espera, oficina, mueble", "divano, lounge, reception, ufficio, mobile",
                     "canapé, salon, accueil, bureau, mobilier"),
                  "Sofa (SH-171): Rückenlehne, zwei Armlehnen, drei Sitzkissen; Lehne 24 % wie das Sofa-Eckstück.", 1900, 850)
    joint_user(m)
    sofa_parts(m, 3, 0.07895, 0.24)
    return m


# ------------------------------------------------------------------------------- home (SH-192)

def sofa():
    m = furniture("sofa", "Sofa", kw("Sofa", "Sofa", "Sofá", "Divano", "Canapé"),
                  kw("Dreisitzer-Sofa in Draufsicht, maßstäblich.", "Three-seat sofa in top view, to scale.", "Sofá de tres plazas en planta, a escala.",
                     "Divano a tre posti in pianta, in scala.", "Canapé trois places vu de dessus, à l'échelle."),
                  kw("Sofa, Couch, Wohnzimmer, Möbel", "sofa, couch, living room, furniture", "sofá, salón, mueble", "divano, soggiorno, mobile",
                     "canapé, salon, mobilier"),
                  "Sofa (SH-192): Rückenlehne, zwei Armlehnen, drei Sitzkissen, je eine Fläche mit Fuge.", 2100, 900)
    joint_user(m)
    m.geom(rect("0", "Height*0.75+User.J*0.5", "Width", "Height"), comment="Rückenlehne")
    m.geom(rect("0", "0", "Width*0.1-User.J*0.5", "Height*0.75-User.J*0.5"), comment="Armlehnen")
    m.geom(rect("Width*0.9+User.J*0.5", "0", "Width", "Height*0.75-User.J*0.5"))
    for i in range(3):
        x0 = 0.1 + 0.8 * i / 3
        x1 = 0.1 + 0.8 * (i + 1) / 3
        m.geom(rect(f"Width*{n(x0)}+User.J*0.5", "0", f"Width*{n(x1)}-User.J*0.5", "Height*0.75-User.J*0.5"),
               comment="Sitzkissen" if i == 0 else None)
    return m


def double_bed():
    m = furniture("double_bed", "Double bed", kw("Doppelbett", "Double bed", "Cama doble", "Letto matrimoniale", "Lit double"),
                  kw("Doppelbett (180 x 200 cm) in Draufsicht, maßstäblich.", "Double bed (180 x 200 cm) in top view, to scale.",
                     "Cama doble (180 x 200 cm) en planta, a escala.", "Letto matrimoniale (180 x 200 cm) in pianta, in scala.",
                     "Lit double (180 x 200 cm) vu de dessus, à l'échelle."),
                  kw("Doppelbett, Bett, Schlafzimmer, Möbel", "double bed, bed, bedroom, furniture", "cama doble, cama, dormitorio, mueble",
                     "letto matrimoniale, letto, camera da letto", "lit double, lit, chambre, mobilier"),
                  "Doppelbett (SH-192): Kopfteil oben, zwei Kissen, Decke, je eine Fläche mit Fuge.", 1800, 2100)
    joint_user(m)
    m.geom(rect("0", "Height*0.95+User.J*0.5", "Width", "Height"), comment="Kopfteil")
    m.geom(rect("Width*0.06", "Height*0.8+User.J*0.5", "Width*0.47", "Height*0.95-User.J*0.5"), comment="Kissen")
    m.geom(rect("Width*0.53", "Height*0.8+User.J*0.5", "Width*0.94", "Height*0.95-User.J*0.5"))
    m.geom(rect("0", "0", "Width", "Height*0.8-User.J*0.5"), comment="Decke")
    return m


def dining_table():
    m = furniture("dining_table", "Rectangular dining table",
                  kw("Rechteckiger Esstisch", "Rectangular dining table", "Mesa de comedor rectangular", "Tavolo da pranzo rettangolare",
                     "Table à manger rectangulaire"),
                  kw("Esstisch mit Stühlen an den Langseiten; die Zahl der Stühle steht in den Shape-Daten.",
                     "Dining table with chairs on the long sides; the number of chairs is in the shape data.",
                     "Mesa de comedor con sillas en los lados largos; el número de sillas está en los datos de la forma.",
                     "Tavolo da pranzo con sedie sui lati lunghi; il numero di sedie è nei dati della forma.",
                     "Table à manger avec chaises sur les grands côtés ; le nombre de chaises est dans les données de la forme."),
                  kw("Esstisch, Tisch, Stühle, Esszimmer, Möbel", "dining table, table, chairs, dining room, furniture",
                     "mesa de comedor, mesa, sillas, comedor", "tavolo da pranzo, tavolo, sedie, sala da pranzo",
                     "table à manger, table, chaises, salle à manger"),
                  "Rechteckiger Esstisch (SH-192): wie der Konferenztisch (SH-171), 2 bis 8 Stühle.", 1600, 900 + 2 * 500)
    joint_user(m, [("N", "INT(MAX(2,MIN(8,Prop.Chairs)))", None, "Stühle 2 bis 8"),
                   ("Top", "INT((User.N+1)/2)"), ("Bot", "User.N-User.Top"),
                   ("CD", "500 mm", "20 in"), ("CW", "450 mm", "18 in")])
    m.props([{"name": "Chairs", "label": CHAIRS["label"], "prompt": CHAIRS["prompt"], "type": 2, "format": q("0"), "value": "4"}])
    m.geom(rect("0", "User.CD", "Width", "Height-User.CD"), comment="der Tisch")
    for side, cnt, cy, ang in (("Top", "User.Top", "Height-User.CD*0.5+User.J", "90 deg"), ("Bot", "User.Bot", "User.CD*0.5-User.J", "-90 deg")):
        for i in range(4):
            cx = f"Width*({2 * i + 1})/(2*{cnt})"
            seat, back = chair_rows(cx, cy, "User.CW", "User.CD*0.8", ang)
            hide = f"{cnt}<{i + 1}"
            m.geom(seat, noshow=hide)
            m.geom(back, noshow=hide)
    return m


def palm():
    m = furniture("palm", "Palm", kw("Palme", "Palm", "Palmera", "Palma", "Palmier"),
                  kw("Zimmerpalme in Draufsicht: Topf und Wedel.", "Indoor palm in top view: pot and fronds.",
                     "Palmera de interior en planta: maceta y hojas.", "Palma da interno in pianta: vaso e fronde.",
                     "Palmier d'intérieur vu de dessus : pot et palmes."),
                  kw("Palme, Pflanze, Topfpflanze, Grün, Dekoration", "palm, plant, pot plant, green, decoration",
                     "palmera, planta, maceta, decoración", "palma, pianta, pianta in vaso, decorazione",
                     "palmier, plante, plante en pot, décoration"),
                  "Palme (SH-192): acht spitze Wedel als ein Stern um den runden Topf (Loch in der Mitte).", 900, 900)
    pts = []
    for k in range(16):
        a = math.pi * 2 * k / 16
        r = 0.5 if k % 2 == 0 else 0.2
        pts.append((W(0.5 + r * math.cos(a)), H(0.5 + r * math.sin(a))))
    m.geom(poly(pts) + [ellipse("Width*0.5", "Height*0.5", "Width*0.12", "Height*0.12")], comment="Wedel (Stern) mit dem Topf als Loch")
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.12-0.5 mm*ThePage!DrawingScale/ThePage!PageScale",
                    "Height*0.12-0.5 mm*ThePage!DrawingScale/ThePage!PageScale")], comment="Topf")
    return m


def chair():
    m = furniture("chair", "Chair", kw("Stuhl", "Chair", "Silla", "Sedia", "Chaise"),
                  kw("Stuhl in Draufsicht, maßstäblich (45 x 48 cm).", "Chair in top view, to scale (45 x 48 cm).",
                     "Silla en planta, a escala (45 x 48 cm).", "Sedia in pianta, in scala (45 x 48 cm).",
                     "Chaise vue de dessus, à l'échelle (45 x 48 cm)."),
                  kw("Stuhl, Esszimmerstuhl, Küchenstuhl, Sitz, Möbel", "chair, dining chair, kitchen chair, seat, furniture",
                     "silla, silla de comedor, silla de cocina, asiento, mueble", "sedia, sedia da pranzo, sedia da cucina, seduta, mobile",
                     "chaise, chaise de salle à manger, chaise de cuisine, siège, mobilier"),
                  "Stuhl (SH-192): Sitz und Lehne (oben) wie die Stühle an den Tischen, eine Fuge dazwischen.", 450, 480)
    joint_user(m)
    m.geom(jrect(0, 0, 1, (0.78, -.5)), comment="Sitz")
    m.geom(jrect(0, (0.78, .5), 1, 1), comment="Lehne")
    return m


def oval_dining():
    m = furniture("oval_dining_table", "Oval dining table",
                  kw("Ovaler Esstisch", "Oval dining table", "Mesa de comedor ovalada", "Tavolo da pranzo ovale", "Table à manger ovale"),
                  kw("Ovaler Esstisch mit Stühlen ringsum; die Zahl der Stühle steht in den Shape-Daten.",
                     "Oval dining table with chairs all around; the number of chairs is in the shape data.",
                     "Mesa de comedor ovalada con sillas alrededor; el número de sillas está en los datos de la forma.",
                     "Tavolo da pranzo ovale con sedie tutt'intorno; il numero di sedie è nei dati della forma.",
                     "Table à manger ovale entourée de chaises ; le nombre de chaises est dans les données de la forme."),
                  kw("Ovaler Esstisch, Esstisch, ovaler Tisch, Stühle, Esszimmer, Möbel",
                     "oval dining table, dining table, oval table, chairs, dining room, furniture",
                     "mesa de comedor ovalada, mesa ovalada, sillas, comedor, mueble",
                     "tavolo da pranzo ovale, tavolo ovale, sedie, sala da pranzo, mobile",
                     "table à manger ovale, table ovale, chaises, salle à manger, mobilier"),
                  "Ovaler Esstisch (SH-192): Tisch 180 x 100 cm, Prop.Chairs 2 bis 8 Stühle ringsum.", 1800 + 2 * 500, 1000 + 2 * 500)
    chairs_user(m, 2, 8, 6)
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5-User.CD", "Height*0.5-User.CD")], comment="der Tisch")
    ring_chairs(m, 8)
    return m


def bed(file, name_u, names, prompts, keywords, comment, w, pillows):
    m = furniture(file, name_u, names, prompts, keywords, comment, w, 2100)
    joint_user(m)
    bed_parts(m, pillows)
    return m


def single_bed():
    return bed("single_bed", "Single bed", kw("Einzelbett", "Single bed", "Cama individual", "Letto singolo", "Lit simple"),
               kw("Einzelbett (90 x 200 cm) in Draufsicht, maßstäblich.", "Single bed (90 x 200 cm) in top view, to scale.",
                  "Cama individual (90 x 200 cm) en planta, a escala.", "Letto singolo (90 x 200 cm) in pianta, in scala.",
                  "Lit simple (90 x 200 cm) vu de dessus, à l'échelle."),
               kw("Einzelbett, Bett, Schlafzimmer, Gästezimmer, Möbel", "single bed, bed, bedroom, guest room, furniture",
                  "cama individual, cama, dormitorio, mueble", "letto singolo, letto, camera da letto, mobile",
                  "lit simple, lit, chambre, mobilier"),
               "Einzelbett (SH-192): wie das Doppelbett, ein Kissen.", 900, [(0.12, 0.88)])


def wide_bed():
    return bed("wide_bed", "Wide bed", kw("Breites Bett", "Wide single bed", "Cama ancha", "Letto a una piazza e mezza", "Lit large"),
               kw("Breites Einzelbett (120 x 200 cm) in Draufsicht, maßstäblich.", "Wide single bed (120 x 200 cm) in top view, to scale.",
                  "Cama ancha (120 x 200 cm) en planta, a escala.", "Letto a una piazza e mezza (120 x 200 cm) in pianta, in scala.",
                  "Lit large (120 x 200 cm) vu de dessus, à l'échelle."),
               kw("Breites Bett, Bett 120, Einzelbett, Bett, Schlafzimmer, Möbel", "wide bed, wide single bed, bed, bedroom, furniture",
                  "cama ancha, cama, dormitorio, mueble", "letto a una piazza e mezza, letto, camera da letto, mobile",
                  "lit large, lit, chambre, mobilier"),
               "Breites Bett (SH-192): wie das Doppelbett, 120 cm breit, ein breites Kissen.", 1200, [(0.1, 0.9)])


def french_bed():
    return bed("french_bed", "French bed", kw("Französisches Bett", "Small double bed", "Cama de matrimonio pequeña", "Letto alla francese",
                                              "Lit double 140"),
               kw("Französisches Bett (140 x 200 cm) für zwei in Draufsicht, maßstäblich.",
                  "Small double bed (140 x 200 cm, French bed) in top view, to scale.",
                  "Cama de matrimonio pequeña (140 x 200 cm) en planta, a escala.",
                  "Letto alla francese (140 x 200 cm) in pianta, in scala.", "Lit double de 140 x 200 cm vu de dessus, à l'échelle."),
               kw("Französisches Bett, Bett 140, Doppelbett, Bett, Schlafzimmer, Möbel",
                  "French bed, small double bed, double bed, bed, bedroom, furniture",
                  "cama francesa, cama de matrimonio, cama, dormitorio, mueble",
                  "letto alla francese, letto matrimoniale, letto, camera da letto, mobile",
                  "lit double, lit 140, lit, chambre, mobilier"),
               "Französisches Bett (SH-192): wie das Doppelbett, 140 cm breit, zwei Kissen.", 1400, [(0.06, 0.48), (0.52, 0.94)])


def bunk_bed():
    b = 900 / 1050
    m = furniture("bunk_bed", "Bunk bed", kw("Etagenbett", "Bunk bed", "Litera", "Letto a castello", "Lits superposés"),
                  kw("Etagenbett (90 x 200 cm) mit Leiter in Draufsicht, maßstäblich.", "Bunk bed (90 x 200 cm) with a ladder in top view, to scale.",
                     "Litera (90 x 200 cm) con escalera en planta, a escala.", "Letto a castello (90 x 200 cm) con scaletta in pianta, in scala.",
                     "Lits superposés (90 x 200 cm) avec échelle vus de dessus, à l'échelle."),
                  kw("Etagenbett, Stockbett, Hochbett, Kinderzimmer, Bett, Möbel", "bunk bed, loft bed, children's room, bed, bedroom, furniture",
                     "litera, cama alta, habitación infantil, cama, mueble", "letto a castello, soppalco, cameretta, letto, mobile",
                     "lits superposés, lit mezzanine, chambre d'enfant, lit, mobilier"),
                  "Etagenbett (SH-192): das obere Bett wie das Einzelbett, rechts daneben die eingehängte Leiter mit drei\n"
                  "Sprossenfeldern (Fugen dazwischen).", 1050, 2100)
    joint_user(m)
    bed_parts(m, [(0.12 * b, 0.88 * b)], right=(b, -.5))
    for i, (y0, y1) in enumerate((((0.15), (0.26667, -.5)), ((0.26667, .5), (0.38333, -.5)), ((0.38333, .5), (0.5)))):
        m.geom(jrect((b, .5), y0, 1, y1), comment="Leiter" if i == 0 else None)
    return m


def dresser(file, name_u, names, prompts, keywords, comment, w, h, k):
    m = furniture(file, name_u, names, prompts, keywords, comment, w, h)
    joint_user(m)
    cabinet_parts(m, k, 0.2)
    return m


def dresser_1():
    return dresser("dresser", "Dresser", kw("Kommode", "Dresser", "Cómoda", "Comò", "Commode"),
                   kw("Kommode mit Schubladen übereinander in Draufsicht, maßstäblich (80 x 45 cm).",
                      "Dresser with drawers one above the other in top view, to scale (80 x 45 cm).",
                      "Cómoda con cajones superpuestos en planta, a escala (80 x 45 cm).",
                      "Comò con cassetti sovrapposti in pianta, in scala (80 x 45 cm).",
                      "Commode à tiroirs superposés vue de dessus, à l'échelle (80 x 45 cm)."),
                   kw("Kommode, Schubladen, Schrank, Schlafzimmer, Möbel", "dresser, chest of drawers, drawers, bedroom, furniture",
                      "cómoda, cajonera, cajones, dormitorio, mueble", "comò, cassettiera, cassetti, camera da letto, mobile",
                      "commode, tiroirs, chambre, mobilier"),
                   "Kommode (SH-192): Deckplatte, vorn eine Front (die Schubladen liegen übereinander).", 800, 450, 1)


def dresser_2():
    return dresser("dresser_2_drawers", "Dresser 2 drawers", kw("Kommode, 2 Schubladen", "Dresser, 2 drawers", "Cómoda, 2 cajones",
                                                                 "Comò, 2 cassetti", "Commode, 2 tiroirs"),
                   kw("Kommode mit zwei Schubladen nebeneinander in Draufsicht, maßstäblich (100 x 45 cm).",
                      "Dresser with two drawers side by side in top view, to scale (100 x 45 cm).",
                      "Cómoda con dos cajones uno al lado del otro en planta, a escala (100 x 45 cm).",
                      "Comò con due cassetti affiancati in pianta, in scala (100 x 45 cm).",
                      "Commode à deux tiroirs côte à côte vue de dessus, à l'échelle (100 x 45 cm)."),
                   kw("Kommode 2 Schubl., Kommode, Schubladen, Schlafzimmer, Möbel", "dresser, chest of drawers, two drawers, bedroom, furniture",
                      "cómoda, dos cajones, cajonera, dormitorio, mueble", "comò, due cassetti, cassettiera, camera da letto, mobile",
                      "commode, deux tiroirs, chambre, mobilier"),
                   "Kommode, 2 Schubladen (SH-192): Deckplatte, vorn zwei Schubladenfronten nebeneinander.", 1000, 450, 2)


def dresser_3():
    return dresser("dresser_3_drawers", "Dresser 3 drawers", kw("Kommode, 3 Schubladen", "Dresser, 3 drawers", "Cómoda, 3 cajones",
                                                                 "Comò, 3 cassetti", "Commode, 3 tiroirs"),
                   kw("Kommode mit drei Schubladen nebeneinander in Draufsicht, maßstäblich (140 x 50 cm).",
                      "Dresser with three drawers side by side in top view, to scale (140 x 50 cm).",
                      "Cómoda con tres cajones uno al lado del otro en planta, a escala (140 x 50 cm).",
                      "Comò con tre cassetti affiancati in pianta, in scala (140 x 50 cm).",
                      "Commode à trois tiroirs côte à côte vue de dessus, à l'échelle (140 x 50 cm)."),
                   kw("Kommode 3 Schubl., Kommode, Schubladen, Schlafzimmer, Möbel", "dresser, chest of drawers, three drawers, bedroom, furniture",
                      "cómoda, tres cajones, cajonera, dormitorio, mueble", "comò, tre cassetti, cassettiera, camera da letto, mobile",
                      "commode, trois tiroirs, chambre, mobilier"),
                   "Kommode, 3 Schubladen (SH-192): Deckplatte, vorn drei Schubladenfronten nebeneinander.", 1400, 500, 3)


def loveseat():
    m = furniture("loveseat", "Loveseat", kw("Zweiersofa", "Loveseat", "Sofá de dos plazas", "Divano a due posti", "Canapé deux places"),
                  kw("Zweisitzer-Sofa in Draufsicht, maßstäblich (150 x 90 cm).", "Two-seat sofa in top view, to scale (150 x 90 cm).",
                     "Sofá de dos plazas en planta, a escala (150 x 90 cm).", "Divano a due posti in pianta, in scala (150 x 90 cm).",
                     "Canapé deux places vu de dessus, à l'échelle (150 x 90 cm)."),
                  kw("Zweiersofa, Zweisitzer, Sofa, Couch, Wohnzimmer, Möbel", "loveseat, two-seat sofa, sofa, couch, living room, furniture",
                     "sofá de dos plazas, sofá, salón, mueble", "divano a due posti, divano, soggiorno, mobile",
                     "canapé deux places, canapé, salon, mobilier"),
                  "Zweiersofa (SH-192): wie das Sofa, zwei Sitzkissen.", 1500, 900)
    joint_user(m)
    sofa_parts(m, 2, 0.14, 0.25)
    return m


def footstool():
    m = furniture("footstool", "Footstool", kw("Hocker", "Footstool", "Puf", "Pouf", "Pouf"),
                  kw("Polsterhocker in Draufsicht, maßstäblich (50 x 50 cm).", "Upholstered footstool in top view, to scale (50 x 50 cm).",
                     "Puf tapizado en planta, a escala (50 x 50 cm).", "Pouf imbottito in pianta, in scala (50 x 50 cm).",
                     "Pouf rembourré vu de dessus, à l'échelle (50 x 50 cm)."),
                  kw("Hocker, Polsterhocker, Fußhocker, Pouf, Wohnzimmer, Möbel", "footstool, ottoman, stool, pouf, living room, furniture",
                     "puf, reposapiés, taburete, salón, mueble", "pouf, poggiapiedi, sgabello, soggiorno, mobile",
                     "pouf, repose-pieds, tabouret, salon, mobilier"),
                  "Hocker (SH-192): Polster in vier Feldern (abgesteppt), je eine Fuge.", 500, 500)
    joint_user(m)
    for i, (x0, x1) in enumerate(((0, (0.5, -.5)), ((0.5, .5), 1))):
        for y0, y1 in ((0, (0.5, -.5)), ((0.5, .5), 1)):
            m.geom(jrect(x0, y0, x1, y1), comment="Polsterfelder" if i == 0 and y0 == 0 else None)
    return m


def recliner():
    y = 450 / 1300
    yb = 1100 / 1300
    m = furniture("recliner", "Recliner", kw("Ruhesessel", "Recliner", "Sillón reclinable", "Poltrona reclinabile", "Fauteuil relax"),
                  kw("Ruhesessel mit ausgeklappter Fußstütze in Draufsicht, maßstäblich (80 x 130 cm).",
                     "Recliner with the footrest out in top view, to scale (80 x 130 cm).",
                     "Sillón reclinable con el reposapiés desplegado en planta, a escala (80 x 130 cm).",
                     "Poltrona reclinabile con poggiapiedi aperto in pianta, in scala (80 x 130 cm).",
                     "Fauteuil relax avec repose-pieds déplié vu de dessus, à l'échelle (80 x 130 cm)."),
                  kw("Ruhesessel, Fernsehsessel, Relaxsessel, Sessel, Wohnzimmer, Möbel",
                     "recliner, reclining chair, armchair, TV chair, living room, furniture",
                     "sillón reclinable, sillón relax, sillón, salón, mueble", "poltrona reclinabile, poltrona relax, poltrona, soggiorno, mobile",
                     "fauteuil relax, fauteuil inclinable, fauteuil, salon, mobilier"),
                  "Ruhesessel (SH-192): Lehne, Armlehnen, Sitz und vorn die ausgeklappte Fußstütze, je eine Fuge.", 800, 1300)
    joint_user(m)
    m.geom(jrect(0, (yb, .5), 1, 1), comment="Lehne")
    m.geom(jrect(0, y, (0.1875, -.5), (yb, -.5)), comment="Armlehnen")
    m.geom(jrect((0.8125, .5), y, 1, (yb, -.5)))
    m.geom(jrect((0.1875, .5), y, (0.8125, -.5), (yb, -.5)), comment="Sitz")
    m.geom(jrect(0.22, 0, 0.78, (y, -1)), comment="Fußstütze")
    return m


def round_dining():
    m = furniture("round_dining_table", "Round dining table",
                  kw("Runder Esstisch", "Round dining table", "Mesa de comedor redonda", "Tavolo da pranzo rotondo", "Table à manger ronde"),
                  kw("Runder Esstisch mit Stühlen ringsum; die Zahl der Stühle steht in den Shape-Daten.",
                     "Round dining table with chairs all around; the number of chairs is in the shape data.",
                     "Mesa de comedor redonda con sillas alrededor; el número de sillas está en los datos de la forma.",
                     "Tavolo da pranzo rotondo con sedie tutt'intorno; il numero di sedie è nei dati della forma.",
                     "Table à manger ronde entourée de chaises ; le nombre de chaises est dans les données de la forme."),
                  kw("Kreisförmiger Tisch, runder Esstisch, Rundtisch, Stühle, Esszimmer, Möbel",
                     "round dining table, circular table, round table, chairs, dining room, furniture",
                     "mesa de comedor redonda, mesa redonda, sillas, comedor, mueble",
                     "tavolo da pranzo rotondo, tavolo rotondo, sedie, sala da pranzo, mobile",
                     "table à manger ronde, table ronde, chaises, salle à manger, mobilier"),
                  "Runder Esstisch (SH-192, Kreisförmiger Tisch): Tisch Ø 110 cm, Prop.Chairs 2 bis 6 Stühle ringsum.",
                  1100 + 2 * 500, 1100 + 2 * 500)
    chairs_user(m, 2, 6, 4)
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5-User.CD", "Height*0.5-User.CD")], comment="der Tisch")
    ring_chairs(m, 6)
    return m


def leaf_plant():
    m = furniture("leafy_plant", "Leafy plant", kw("Blattpflanze", "Leafy plant", "Planta de hojas", "Pianta da foglia", "Plante verte"),
                  kw("Topfpflanze mit breiten Blättern in Draufsicht.", "Pot plant with broad leaves in top view.",
                     "Planta en maceta con hojas anchas en planta.", "Pianta in vaso con foglie larghe in pianta.",
                     "Plante en pot à larges feuilles vue de dessus."),
                  kw("Blatt, Blattpflanze, Pflanze, Topfpflanze, Grün, Dekoration", "leaf, leafy plant, plant, pot plant, green, decoration",
                     "hoja, planta de hojas, planta, maceta, decoración", "foglia, pianta da foglia, pianta, pianta in vaso, decorazione",
                     "feuille, plante verte, plante, plante en pot, décoration"),
                  "Blattpflanze (SH-192, Blatt): sieben Blätter (je zwei Kreisbögen) strahlenförmig um den runden Topf,\n"
                  "nebeneinander ohne Überlappung.", 700, 700)
    for k in range(7):
        a = math.pi * 0.5 + 2 * math.pi * k / 7
        m.geom(lens(0.5, 0.5, a, 0.16, 0.5, 0.085), comment="Blätter" if k == 0 else None)
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.12", "Height*0.12")], comment="Topf")
    return m


def table_tennis():
    t0, t1 = 152.5 / 1830, 1 - 152.5 / 1830
    m = furniture("table_tennis_table", "Table tennis table",
                  kw("Tischtennisplatte", "Table tennis table", "Mesa de ping-pong", "Tavolo da ping pong", "Table de ping-pong"),
                  kw("Tischtennisplatte (274 x 152,5 cm) mit Netz in Draufsicht, maßstäblich.",
                     "Table tennis table (274 x 152.5 cm) with its net in top view, to scale.",
                     "Mesa de ping-pong (274 x 152,5 cm) con red en planta, a escala.",
                     "Tavolo da ping pong (274 x 152,5 cm) con rete in pianta, in scala.",
                     "Table de ping-pong (274 x 152,5 cm) avec filet vue de dessus, à l'échelle."),
                  kw("Tischtennisplatte, Tischtennis, Pingpong, Freizeit, Sport, Spiel", "table tennis table, table tennis, ping-pong, leisure, sport, game",
                     "mesa de ping-pong, tenis de mesa, ocio, deporte, juego", "tavolo da ping pong, tennis tavolo, tempo libero, sport, gioco",
                     "table de ping-pong, tennis de table, loisirs, sport, jeu"),
                  "Tischtennisplatte (SH-192): vier Felder (Mittellinie und Netz als Fugen), das Netz als Streifen, der\n"
                  "mit den Pfosten 15,25 cm über die Platte reicht.", 2740, 1830)
    joint_user(m)
    for i, (x0, x1) in enumerate(((0, (0.5, -1.5)), ((0.5, 1.5), 1))):
        m.geom(jrect(x0, t0, x1, (0.5, -.5)), comment="Spielfeld" if i == 0 else None)
        m.geom(jrect(x0, (0.5, .5), x1, t1))
    m.geom(jrect((0.5, -.5), 0, (0.5, .5), 1), comment="Netz mit Pfosten")
    return m


def grand_piano():
    w, h = 1500, 2475
    pts = mm_pts([(0, 600), (75, 600), (75, 800), (1425, 800), (1425, 600), (1500, 600), (1500, 1300)], w, h)
    (bx, by), (ex, ey), (tx, ty), (fx, fy) = mm_pts([(1030, 1611), (750, 2100), (375, 2475), (0, 2100)], w, h)
    m = furniture("grand_piano", "Grand piano", kw("Flügel", "Grand piano", "Piano de cola", "Pianoforte a coda", "Piano à queue"),
                  kw("Flügel mit Klavierbank in Draufsicht, maßstäblich (150 x 190 cm).", "Grand piano with its bench in top view, to scale (150 x 190 cm).",
                     "Piano de cola con banqueta en planta, a escala (150 x 190 cm).",
                     "Pianoforte a coda con panca in pianta, in scala (150 x 190 cm).",
                     "Piano à queue avec banquette vu de dessus, à l'échelle (150 x 190 cm)."),
                  kw("Großes Klavier, Flügel, Konzertflügel, Klavier, Musik, Möbel", "grand piano, piano, baby grand, music, instrument, furniture",
                     "piano de cola, piano, música, instrumento, mueble", "pianoforte a coda, pianoforte, musica, strumento, mobile",
                     "piano à queue, piano, musique, instrument, mobilier"),
                  "Flügel (SH-192, Großes Klavier): Gehäuse mit der Aussparung der Tastatur, rechts die eingezogene Wand\n"
                  "(Kreisbogen), hinten der halbrunde Schwanz; die Tastatur in der Aussparung, davor die Bank.", w, h)
    joint_user(m)
    rows = [moveto(W(pts[0][0]), H(pts[0][1]))] + [lineto(W(x), H(y)) for x, y in pts[1:]]
    rows += [earcto(W(ex), H(ey), W(bx), H(by)), earcto(W(fx), H(fy), W(tx), H(ty)), lineto(W(pts[0][0]), H(pts[0][1]))]
    m.geom(rows, comment="Gehäuse")
    k0, k1 = pts[1][0], pts[3][0]
    m.geom(jrect((k0, 1), pts[1][1], (k1, -1), (pts[2][1], -1)), comment="Tastatur")
    m.geom(frac_rect(0.2, 0, 0.8, round(350 / h, 5)), comment="Bank")
    return m


def upright_piano():
    w, h = 1450, 1100
    pts = mm_pts([(0, 600), (75, 600), (75, 750), (1375, 750), (1375, 600), (1450, 600), (1450, 1100), (0, 1100)], w, h)
    m = furniture("upright_piano", "Upright piano", kw("Klavier", "Upright piano", "Piano vertical", "Pianoforte verticale", "Piano droit"),
                  kw("Klavier (Spinett) mit Bank in Draufsicht, maßstäblich (145 x 35 cm).",
                     "Upright piano (spinet) with its bench in top view, to scale (145 x 35 cm).",
                     "Piano vertical (espineta) con banqueta en planta, a escala (145 x 35 cm).",
                     "Pianoforte verticale (spinetta) con panca in pianta, in scala (145 x 35 cm).",
                     "Piano droit (épinette) avec banquette vu de dessus, à l'échelle (145 x 35 cm)."),
                  kw("Spinettklavier, Klavier, Spinett, Piano, Musik, Möbel", "upright piano, spinet, piano, music, instrument, furniture",
                     "piano vertical, espineta, piano, música, mueble", "pianoforte verticale, spinetta, pianoforte, musica, mobile",
                     "piano droit, épinette, piano, musique, mobilier"),
                  "Klavier (SH-192, Spinettklavier): Gehäuse mit den Backen links und rechts der Tastatur, die Tastatur, davor die Bank.",
                  w, h)
    joint_user(m)
    m.geom(poly([(W(x), H(y)) for x, y in pts]), comment="Gehäuse")
    m.geom(jrect((pts[1][0], 1), pts[1][1], (pts[3][0], -1), (pts[2][1], -1)), comment="Tastatur")
    m.geom(frac_rect(round(350 / w, 5), 0, round(1100 / w, 5), round(350 / h, 5)), comment="Bank")
    return m


def bookcase():
    m = furniture("bookcase", "Bookcase", kw("Bücherregal", "Bookcase", "Librería", "Libreria", "Bibliothèque"),
                  kw("Offenes Bücherregal mit zwei Fächern in Draufsicht, maßstäblich (100 x 35 cm).",
                     "Open bookcase with two bays in top view, to scale (100 x 35 cm).",
                     "Librería abierta con dos huecos en planta, a escala (100 x 35 cm).",
                     "Libreria aperta a due vani in pianta, in scala (100 x 35 cm).",
                     "Bibliothèque ouverte à deux compartiments vue de dessus, à l'échelle (100 x 35 cm)."),
                  kw("Bücherschrank, Bücherregal, Regal, Bücher, Wohnzimmer, Möbel", "bookcase, bookshelf, shelf, books, living room, furniture",
                     "librería, estantería, estante, libros, salón, mueble", "libreria, scaffale, mensola, libri, soggiorno, mobile",
                     "bibliothèque, étagère, rayonnage, livres, salon, mobilier"),
                  "Bücherregal (SH-192, Bücherschrank): Rückwand und drei Seiten als ein Kamm, in den beiden Fächern die\n"
                  "Böden (offen nach vorn), je eine Fuge.", 1000, 350)
    joint_user(m)
    m.geom(poly([(W(x), H(y)) for x, y in [(0, 0), (0.04, 0), (0.04, 0.84), (0.48, 0.84), (0.48, 0), (0.52, 0), (0.52, 0.84),
                                              (0.96, 0.84), (0.96, 0), (1, 0), (1, 1), (0, 1)]]), comment="Korpus")
    m.geom(jrect((0.04, 1), 0, (0.48, -1), (0.84, -1)), comment="Böden")
    m.geom(jrect((0.52, 1), 0, (0.96, -1), (0.84, -1)))
    return m


def nightstand():
    return dresser("nightstand", "Nightstand", kw("Nachttisch", "Nightstand", "Mesita de noche", "Comodino", "Table de chevet"),
                   kw("Nachttisch mit Schublade in Draufsicht, maßstäblich (45 x 40 cm).", "Nightstand with a drawer in top view, to scale (45 x 40 cm).",
                      "Mesita de noche con cajón en planta, a escala (45 x 40 cm).", "Comodino con cassetto in pianta, in scala (45 x 40 cm).",
                      "Table de chevet avec tiroir vue de dessus, à l'échelle (45 x 40 cm)."),
                   kw("Nachttisch, Nachtkästchen, Nachtschrank, Schlafzimmer, Möbel", "nightstand, bedside table, night table, bedroom, furniture",
                      "mesita de noche, mesilla, dormitorio, mueble", "comodino, tavolino da notte, camera da letto, mobile",
                      "table de chevet, chevet, chambre, mobilier"),
                   "Nachttisch (SH-192): Deckplatte, vorn die Schubladenfront.", 450, 400, 1)


def television():
    m = furniture("television", "Television", kw("Fernseher", "Television", "Televisor", "Televisore", "Téléviseur"),
                  kw("Flachbildfernseher auf Standfuß in Draufsicht, maßstäblich (110 cm breit).",
                     "Flat-screen television on its stand in top view, to scale (110 cm wide).",
                     "Televisor de pantalla plana sobre su pie en planta, a escala (110 cm de ancho).",
                     "Televisore a schermo piatto sul suo piede in pianta, in scala (110 cm di larghezza).",
                     "Téléviseur à écran plat sur son pied vu de dessus, à l'échelle (110 cm de large)."),
                  kw("Fernsehgerät, Fernseher, TV, Bildschirm, Wohnzimmer, Gerät", "television, TV, flat screen, screen, living room, appliance",
                     "televisor, televisión, TV, pantalla, salón", "televisore, televisione, TV, schermo, soggiorno",
                     "téléviseur, télévision, TV, écran, salon"),
                  "Fernseher (SH-192, Fernsehgerät): das Gerät hinten (oben), davor der Standfuß, eine Fuge dazwischen;\n"
                  "der Bildschirm sieht nach vorn (unten).", 1100, 300)
    joint_user(m)
    m.geom(jrect(0, (0.75, .5), 1, 1), comment="Gerät")
    m.geom(jrect(0.3, 0, 0.7, (0.75, -.5)), comment="Standfuß")
    return m


def living_room_cabinet():
    m = furniture("living_room_cabinet", "Living room cabinet",
                  kw("Wohnzimmerschrank", "Living room cabinet", "Mueble de salón", "Mobile soggiorno", "Meuble de salon"),
                  kw("Wohnwand mit offener Nische in der Mitte in Draufsicht, maßstäblich (240 x 50 cm).",
                     "Living room wall unit with an open niche in the middle in top view, to scale (240 x 50 cm).",
                     "Mueble de salón con hueco abierto en el centro en planta, a escala (240 x 50 cm).",
                     "Parete attrezzata con nicchia aperta al centro in pianta, in scala (240 x 50 cm).",
                     "Meuble de salon avec niche ouverte au milieu vu de dessus, à l'échelle (240 x 50 cm)."),
                  kw("Wohnzimmerschrank, Wohnwand, Schrank, Anbauwand, Wohnzimmer, Möbel",
                     "living room cabinet, wall unit, cabinet, entertainment unit, living room, furniture",
                     "mueble de salón, mueble modular, armario, salón, mueble", "mobile soggiorno, parete attrezzata, armadio, soggiorno, mobile",
                     "meuble de salon, meuble TV, armoire, salon, mobilier"),
                  "Wohnzimmerschrank (SH-192, Wohnzimm…): Deckplatte, vorn vier Türen und in der Mitte die offene Nische\n"
                  "(dort keine Front).", 2400, 500)
    joint_user(m)
    cabinet_parts(m, 5, 0.18, skip=(2,))
    return m


def flowering_plant():
    m = furniture("flowering_plant", "Flowering plant", kw("Blühpflanze", "Flowering plant", "Planta con flores", "Pianta fiorita", "Plante fleurie"),
                  kw("Blühende Topfpflanze in Draufsicht.", "Flowering pot plant in top view.", "Planta con flores en maceta en planta.",
                     "Pianta fiorita in vaso in pianta.", "Plante fleurie en pot vue de dessus."),
                  kw("Blüte, Blühpflanze, Blume, Pflanze, Topfpflanze, Dekoration", "flower, flowering plant, plant, pot plant, decoration",
                     "flor, planta con flores, planta, maceta, decoración", "fiore, pianta fiorita, pianta, pianta in vaso, decorazione",
                     "fleur, plante fleurie, plante, plante en pot, décoration"),
                  "Blühpflanze (SH-192, Blüte): eine Blüte aus sieben gleichen Kreisen (Mitte und sechs ringsum), je eine Fuge.", 600, 600)
    joint_user(m)
    r = ("Width*0.165-User.J*0.5", "Height*0.165-User.J*0.5")
    m.geom([ellipse("Width*0.5", "Height*0.5", *r)], comment="Mitte")
    for k in range(6):
        a = math.pi * 0.5 + math.pi * k / 3
        m.geom([ellipse(W(0.5 + 0.33 * math.cos(a)), H(0.5 + 0.33 * math.sin(a)), *r)], comment="Blütenblätter" if k == 0 else None)
    return m


def cactus():
    m = furniture("cactus", "Cactus", kw("Kaktus", "Cactus", "Cactus", "Cactus", "Cactus"),
                  kw("Kaktus im Topf in Draufsicht.", "Cactus in a pot in top view.", "Cactus en maceta en planta.",
                     "Cactus in vaso in pianta.", "Cactus en pot vu de dessus."),
                  kw("Kaktuspflanze, Kaktus, Sukkulente, Pflanze, Topfpflanze, Dekoration", "cactus, succulent, plant, pot plant, decoration",
                     "cactus, suculenta, planta, maceta, decoración", "cactus, pianta grassa, pianta, pianta in vaso, decorazione",
                     "cactus, plante grasse, plante, plante en pot, décoration"),
                  "Kaktus (SH-192, Kaktuspflanze): der Topf als Ring, darin der Kaktus mit zwölf Rippen (eckiger Stern), eine Fuge.",
                  400, 400)
    joint_user(m)
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5"), ellipse("Width*0.5", "Height*0.5", "Width*0.42", "Height*0.42")],
           comment="Topf")
    pts = []
    for k in range(24):
        a = math.pi * 0.5 + 2 * math.pi * k / 24
        f = 1 if k % 2 == 0 else 0.86
        pts.append((f"Width*0.5+(Width*0.42-User.J)*{n(f * math.cos(a))}", f"Height*0.5+(Height*0.42-User.J)*{n(f * math.sin(a))}"))
    m.geom(poly(pts), comment="Kaktus")
    return m


def plain_table(file, name_u, names, prompts, keywords, comment, w, h):
    m = furniture(file, name_u, names, prompts, keywords, comment, w, h)
    m.geom(frac_rect(0, 0, 1, 1))
    return m


def table():
    return plain_table("table", "Table", kw("Tisch", "Table", "Mesa", "Tavolo", "Table"),
                       kw("Quadratischer Tisch in Draufsicht, maßstäblich (80 x 80 cm).", "Square table in top view, to scale (80 x 80 cm).",
                          "Mesa cuadrada en planta, a escala (80 x 80 cm).", "Tavolo quadrato in pianta, in scala (80 x 80 cm).",
                          "Table carrée vue de dessus, à l'échelle (80 x 80 cm)."),
                       kw("Tisch, Küchentisch, quadratischer Tisch, Esszimmer, Möbel", "table, kitchen table, square table, dining room, furniture",
                          "mesa, mesa de cocina, mesa cuadrada, comedor, mueble", "tavolo, tavolo da cucina, tavolo quadrato, mobile",
                          "table, table de cuisine, table carrée, mobilier"),
                       "Tisch (SH-192): quadratische Platte.", 800, 800)


def rectangular_table():
    return plain_table("rectangular_table", "Rectangular table",
                       kw("Rechteckiger Tisch", "Rectangular table", "Mesa rectangular", "Tavolo rettangolare", "Table rectangulaire"),
                       kw("Rechteckiger Tisch in Draufsicht, maßstäblich (140 x 80 cm).", "Rectangular table in top view, to scale (140 x 80 cm).",
                          "Mesa rectangular en planta, a escala (140 x 80 cm).", "Tavolo rettangolare in pianta, in scala (140 x 80 cm).",
                          "Table rectangulaire vue de dessus, à l'échelle (140 x 80 cm)."),
                       kw("Rechteck. Tisch, rechteckiger Tisch, Tisch, Esstisch, Möbel", "rectangular table, table, dining table, kitchen table, furniture",
                          "mesa rectangular, mesa, mesa de comedor, mueble", "tavolo rettangolare, tavolo, tavolo da pranzo, mobile",
                          "table rectangulaire, table, table à manger, mobilier"),
                       "Rechteckiger Tisch (SH-192, Rechteck. Tisch): eine Platte ohne Stühle.", 1400, 800)


def minibar():
    m = furniture("minibar", "Minibar", kw("Minibar", "Minibar", "Minibar", "Minibar", "Minibar"),
                  kw("Minibar (kleiner Kühlschrank) in Draufsicht, maßstäblich (50 x 50 cm).", "Minibar (small fridge) in top view, to scale (50 x 50 cm).",
                     "Minibar (nevera pequeña) en planta, a escala (50 x 50 cm).", "Minibar (piccolo frigorifero) in pianta, in scala (50 x 50 cm).",
                     "Minibar (petit réfrigérateur) vu de dessus, à l'échelle (50 x 50 cm)."),
                  kw("Minibar, Kühlschrank, Hotelzimmer, Getränke, Gerät", "minibar, fridge, hotel room, drinks, appliance",
                     "minibar, nevera, habitación de hotel, bebidas", "minibar, frigorifero, camera d'albergo, bevande",
                     "minibar, réfrigérateur, chambre d'hôtel, boissons"),
                  "Minibar (SH-192): vorn die Tür, das Gehäuse, hinten das Kühlgitter, je eine Fuge.", 500, 500)
    joint_user(m)
    m.geom(jrect(0, 0, 1, (0.16, -.5)), comment="Tür")
    m.geom(jrect(0, (0.16, .5), 1, (0.86, -.5)), comment="Gehäuse")
    m.geom(jrect(0, (0.86, .5), 1, 1), comment="Kühlgitter")
    return m


def elliptical_trainer():
    m = furniture("elliptical_trainer", "Elliptical trainer",
                  kw("Crosstrainer", "Elliptical trainer", "Bicicleta elíptica", "Ellittica", "Vélo elliptique"),
                  kw("Crosstrainer (Ellipsentrainer) in Draufsicht, maßstäblich (70 x 180 cm).",
                     "Elliptical cross trainer in top view, to scale (70 x 180 cm).",
                     "Bicicleta elíptica en planta, a escala (70 x 180 cm).", "Ellittica in pianta, in scala (70 x 180 cm).",
                     "Vélo elliptique vu de dessus, à l'échelle (70 x 180 cm)."),
                  kw("Ellipsentrainer, Crosstrainer, Fitness, Sport, Trainingsgerät", "elliptical trainer, cross trainer, fitness, sport, exercise machine",
                     "bicicleta elíptica, elíptica, fitness, deporte, aparato", "ellittica, cross trainer, fitness, sport, attrezzo",
                     "vélo elliptique, elliptique, fitness, sport, appareil"),
                  "Crosstrainer (SH-192, Ellipsentrainer): man steigt hinten (unten) auf und sieht nach oben; Standfuß, Schiene,\n"
                  "zwei Pedale, zwei Griffe, Bedienteil und vorn das Gehäuse des Schwungrads.", 700, 1800)
    joint_user(m)
    m.geom(frac_rect(0.1, 0, 0.9, 0.04), comment="Standfuß")
    m.geom(jrect(0.44, (0.04, 1), 0.56, (0.7, -.5)), comment="Schiene")
    m.geom(frac_rect(0.06, 0.2, 0.36, 0.46), comment="Pedale")
    m.geom(frac_rect(0.64, 0.2, 0.94, 0.46))
    m.geom(frac_rect(0, 0.52, 0.08, 0.86), comment="Griffe")
    m.geom(frac_rect(0.92, 0.52, 1, 0.86))
    m.geom(jrect(0.3, (0.7, .5), 0.7, (0.8, -.5)), comment="Bedienteil")
    m.geom(jrect(0.2, (0.8, .5), 0.8, 1), comment="Gehäuse")
    return m


def treadmill():
    m = furniture("treadmill", "Treadmill", kw("Laufband", "Treadmill", "Cinta de correr", "Tapis roulant", "Tapis de course"),
                  kw("Laufband in Draufsicht, maßstäblich (80 x 190 cm).", "Treadmill in top view, to scale (80 x 190 cm).",
                     "Cinta de correr en planta, a escala (80 x 190 cm).", "Tapis roulant in pianta, in scala (80 x 190 cm).",
                     "Tapis de course vu de dessus, à l'échelle (80 x 190 cm)."),
                  kw("Laufband, Fitness, Sport, Trainingsgerät, Laufen", "treadmill, running machine, fitness, sport, exercise machine",
                     "cinta de correr, fitness, deporte, aparato", "tapis roulant, fitness, sport, attrezzo", "tapis de course, fitness, sport, appareil"),
                  "Laufband (SH-192): das Band zwischen zwei Trittleisten, vorn (oben) Motorhaube und Bedienteil, je eine Fuge.",
                  800, 1900)
    joint_user(m)
    m.geom(jrect((0.12, .5), 0, (0.88, -.5), (0.8, -.5)), comment="Band")
    m.geom(jrect(0, 0, (0.12, -.5), (0.8, -.5)), comment="Trittleisten")
    m.geom(jrect((0.88, .5), 0, 1, (0.8, -.5)))
    m.geom(jrect(0, (0.8, .5), 1, (0.9, -.5)), comment="Motorhaube")
    m.geom(jrect(0.1, (0.9, .5), 0.9, 1), comment="Bedienteil")
    return m


def exercise_bike():
    m = furniture("exercise_bike", "Exercise bike", kw("Heimtrainer", "Exercise bike", "Bicicleta estática", "Cyclette", "Vélo d'appartement"),
                  kw("Heimtrainer (Ergometer) in Draufsicht, maßstäblich (55 x 100 cm).", "Exercise bike in top view, to scale (55 x 100 cm).",
                     "Bicicleta estática en planta, a escala (55 x 100 cm).", "Cyclette in pianta, in scala (55 x 100 cm).",
                     "Vélo d'appartement vu de dessus, à l'échelle (55 x 100 cm)."),
                  kw("Ergometer, Heimtrainer, Fahrradergometer, Fitness, Sport, Trainingsgerät",
                     "exercise bike, stationary bike, ergometer, fitness, sport, exercise machine",
                     "bicicleta estática, ergómetro, fitness, deporte, aparato", "cyclette, ergometro, fitness, sport, attrezzo",
                     "vélo d'appartement, ergomètre, fitness, sport, appareil"),
                  "Heimtrainer (SH-192, Ergometer): man sitzt hinten und sieht nach oben; zwei Standfüße, Sattel, Pedale,\n"
                  "Abdeckung des Schwungrads, Lenker.", 550, 1000)
    m.geom(frac_rect(0.05, 0, 0.95, 0.06), comment="Standfüße")
    m.geom(frac_rect(0.05, 0.94, 0.95, 1))
    m.geom(poly([(W(x), H(y)) for x, y in [(0.28, 0.14), (0.72, 0.14), (0.72, 0.26), (0.56, 0.38), (0.44, 0.38), (0.28, 0.26)]]),
           comment="Sattel")
    m.geom(frac_rect(0, 0.44, 0.2, 0.52), comment="Pedale")
    m.geom(frac_rect(0.8, 0.44, 1, 0.52))
    m.geom(frac_rect(0.36, 0.42, 0.64, 0.72), comment="Schwungrad")
    m.geom(frac_rect(0.06, 0.78, 0.94, 0.86), comment="Lenker")
    return m


OFFICE = {
    "stencil": "Office Furniture",
    "file": "office_furniture",
    "name": {"de": "Büromöbel", "en": "Office Furniture", "es": "Mobiliario de oficina", "it": "Arredamento per ufficio",
             "fr": "Mobilier de bureau"},
    "category": "maps",
    "quick": 4,
    "comment": "Büromöbel (SH-171, JD31): Draufsichten, maßstäblich (Masterseiten 1:50).  Erzeugt von make_furniture.py.\n"
               "Die ersten vier sind die Schnell-Shapes, danach die Tabelle von FEATURES.md in ihrer Reihenfolge.",
}
HOME = {
    "stencil": "Furniture",
    "file": "furniture",
    "name": {"de": "Möbel", "en": "Furniture", "es": "Muebles", "it": "Mobili", "fr": "Meubles"},
    "category": "maps",
    "quick": 4,
    "comment": "Möbel (SH-192, JD31): Wohnmöbel in Draufsicht, maßstäblich (Masterseiten 1:50).  Erzeugt von make_furniture.py.\n"
               "Die ersten vier sind die Schnell-Shapes, danach die Liste aus SH-188 und die neuen von SH-192 in der\n"
               "Reihenfolge von FEATURES.md („Wohnzimm…“ als Wohnzimmerschrank und als Sessel).",
}

if __name__ == "__main__":
    # die ersten vier (Schnell-Shapes) wie beim Probeblatt, danach die Tabelle von FEATURES.md in ihrer Reihenfolge
    write_stencil("office_furniture", GEN, OFFICE, [
        desk(), office_chair(), conference_rect(), round_table(),
        drawer_unit(), file_cabinet(), boat_table(), oval_table(), private_office_chair(), round_conference(), oval_conference(),
        boat_conference(), trapezoid_conference(), office_stool(), side_table(), executive_desk(), sideboard(), armchair("office"),
        corner_desk(), corner_plate(), rounded_corner_plate(), trapezoid_table(), modular_trapezoid(), modular_round(),
        reception_desk(), executive_chair(), sofa_corner(), visitor_chair(), office_sofa()])
    write_stencil("furniture", GEN, HOME, [
        sofa(), double_bed(), dining_table(), palm(),
        chair(), oval_dining(), bunk_bed(), single_bed(), wide_bed(), french_bed(), dresser_1(), loveseat(), footstool(), recliner(),
        round_dining(), leaf_plant(), table_tennis(), grand_piano(), upright_piano(), bookcase(), nightstand(), dresser_2(), dresser_3(),
        television(),
        living_room_cabinet(), armchair("home"), flowering_plant(), cactus(), table(), rectangular_table(), minibar(),
        elliptical_trainer(), treadmill(), exercise_bike()])

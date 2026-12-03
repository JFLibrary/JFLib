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


OFFICE = {
    "stencil": "Office Furniture",
    "file": "office_furniture",
    "name": {"de": "Büromöbel", "en": "Office Furniture", "es": "Mobiliario de oficina", "it": "Arredamento per ufficio",
             "fr": "Mobilier de bureau"},
    "category": "maps",
    "quick": 4,
    "comment": "Büromöbel (SH-171, JD31): Draufsichten, maßstäblich (Masterseiten 1:50).  Erzeugt von make_furniture.py.",
}
HOME = {
    "stencil": "Furniture",
    "file": "furniture",
    "name": {"de": "Möbel", "en": "Furniture", "es": "Muebles", "it": "Mobili", "fr": "Meubles"},
    "category": "maps",
    "quick": 4,
    "comment": "Möbel (SH-192, JD31): Wohnmöbel in Draufsicht, maßstäblich (Masterseiten 1:50).  Erzeugt von make_furniture.py.",
}

if __name__ == "__main__":
    write_stencil("office_furniture", GEN, OFFICE, [desk(), office_chair(), conference_rect(), round_table()])
    write_stencil("furniture", GEN, HOME, [sofa(), double_bed(), dining_table(), palm()])

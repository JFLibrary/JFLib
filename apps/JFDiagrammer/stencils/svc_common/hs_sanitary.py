# hs_sanitary.py -- (JD44) the masters of "Sanitär und Heizung" (stencils/sanitary, SH-205) for
# make_services.py, first part (probe sheet): sanitary objects and radiators in plan view in real sizes
# on a master page of 1:50, drawn like JD31's furniture (make_furniture.py): the design's fill and
# line (formatting Normal), one area per part with joints of 1 mm on paper between them, small inner
# forms (basin, drain) as holes.  The wall is at the top of the box; the connection points for the
# pipes (cold and hot water, waste) sit on that edge, a radiator's flow and return at its ends.
# Plan symbols after DIN 1356-1 as far as known without the norm's text.

from ducts import T, Master, LANGS, moveto, lineto, poly, rect, seg

SYMBOLS = []
CAT = "Building;Sanitary"


def kw(extra):
    base = {"de": "Sanitär, Bad, Grundriss, DIN 1356", "en": "plumbing, bathroom, floor plan", "es": "sanitario, baño, plano",
            "it": "sanitari, bagno, pianta", "fr": "sanitaire, salle de bain, plan"}
    return {l: extra[l] + ", " + base[l] for l in LANGS}


def obj(file, nameu, names, prompts, keywords, comment, w, h, points):
    m = Master(file, nameu, names, prompts, kw(keywords), comment=comment, scale="1:50")
    m.cells(Width=(f"{w[0]} mm", f"{w[1]} in"), Height=(f"{h[0]} mm", f"{h[1]} in"))
    m.raw("[User]\n# Fuge zwischen Flächen, 1 mm auf dem Papier\nJ: Value = 1 mm*ThePage!DrawingScale/ThePage!PageScale\n"
          "   Value.us = 0.04 in*ThePage!DrawingScale/ThePage!PageScale\n"
          f'msvShapeCategories: Value = "{CAT}"\n')
    m.connections(points)
    return m


def ell(cx, cy, rx, ry):
    return [f"Ellipse  X = {cx}; Y = {cy}; A = {cx}+{rx}; B = {cy}; C = {cx}; D = {cy}+{ry}\n"]


WATER = [("Width*0.4", "Height", "0", "-1"), ("Width*0.6", "Height", "0", "-1"), ("Width*0.5", "Height", "0", "-1")]

m = obj("washbasin", "Washbasin",
        T("Waschtisch", "Washbasin", "Lavabo", "Lavabo", "Lavabo"),
        T("Waschtisch in echter Größe (Draufsicht); die Wand oben, dort die Anschlüsse für Kalt-, Warmwasser und Abwasser.",
          "Washbasin in real size (plan view); the wall at the top, with the connections for cold and hot water and waste.",
          "Lavabo a tamaño real (vista en planta); la pared arriba, con las conexiones de agua fría, caliente y desagüe.",
          "Lavabo in grandezza reale (vista in pianta); la parete in alto, con gli attacchi di acqua fredda, calda e scarico.",
          "Lavabo en taille réelle (vue en plan) ; le mur en haut, avec les raccords d'eau froide, chaude et d'évacuation."),
        T("Waschtisch, Waschbecken, Handwaschbecken", "washbasin, wash basin, sink", "lavabo, lavamanos", "lavabo, lavandino", "lavabo, vasque"),
        "Waschtisch (SH-205, Visio: Waschbecken): Platte 600 x 480 mm, das Becken als Loch, die Armatur als Loch.\n"
        "Anschlüsse oben: Kaltwasser, Warmwasser, Abwasser.", (600, 24), (480, 19), WATER)
m.geom(rect("0", "0", "Width", "Height"), comment="Platte")
m.geom(ell("Width*0.5", "Height*0.42", "Width*0.38", "Height*0.32"), comment="Becken (Loch)")
m.geom(rect("Width*0.46", "Height*0.8", "Width*0.54", "Height*0.94"), comment="Armatur (Loch)")
SYMBOLS.append(m)

m = obj("wc", "Toilet",
        T("WC", "Toilet", "Inodoro", "WC", "WC"),
        T("WC mit Spülkasten in echter Größe (Draufsicht); die Wand oben, dort der Anschluss für Kaltwasser und Abwasser.",
          "Toilet with cistern in real size (plan view); the wall at the top, with the connections for cold water and waste.",
          "Inodoro con cisterna a tamaño real (vista en planta); la pared arriba, con conexiones de agua fría y desagüe.",
          "WC con cassetta in grandezza reale (vista in pianta); la parete in alto, con attacchi di acqua fredda e scarico.",
          "WC avec réservoir en taille réelle (vue en plan) ; le mur en haut, avec les raccords d'eau froide et d'évacuation."),
        T("WC, Toilette, Klosett, Spülkasten", "toilet, WC, water closet, cistern", "inodoro, WC, váter", "WC, vaso, gabinetto", "WC, toilettes, cuvette"),
        "WC (SH-205, Visio: Toilette 1): Spülkasten oben als Fläche, Becken als Ellipse darunter (Fuge dazwischen), die\n"
        "Öffnung als Loch.", (400, 16), (700, 28), [("Width*0.4", "Height", "0", "-1"), ("Width*0.5", "Height", "0", "-1")])
m.geom(rect("0", "Height*0.78+User.J*0.5", "Width", "Height"), comment="Spülkasten")
m.geom(ell("Width*0.5", "Height*0.4", "Width*0.44", "Height*0.38-User.J*0.5"), comment="Becken")
m.geom(ell("Width*0.5", "Height*0.38", "Width*0.28", "Height*0.24"), comment="Öffnung (Loch)")
SYMBOLS.append(m)

m = obj("bathtub", "Bathtub",
        T("Badewanne", "Bathtub", "Bañera", "Vasca da bagno", "Baignoire"),
        T("Badewanne in echter Größe (Draufsicht); die Wand oben, dort die Anschlüsse.",
          "Bathtub in real size (plan view); the wall at the top, with the connections.",
          "Bañera a tamaño real (vista en planta); la pared arriba, con las conexiones.",
          "Vasca da bagno in grandezza reale (vista in pianta); la parete in alto, con gli attacchi.",
          "Baignoire en taille réelle (vue en plan) ; le mur en haut, avec les raccords."),
        T("Badewanne, Wanne, Bad", "bathtub, bath, tub", "bañera, baño", "vasca, bagno", "baignoire, bain"),
        "Badewanne (SH-205, Visio: Bad): Wannenrand 1700 x 750 mm, die Wanne als Loch mit runder Kopfseite, der\n"
        "Ablauf als Punkt darin.", (1700, 67), (750, 30), [("Width*0.1", "Height", "0", "-1"), ("Width*0.15", "Height", "0", "-1"),
                                                         ("Width*0.12", "0", "0", "1")])
m.geom(rect("0", "0", "Width", "Height"), comment="Wannenrand")
m.geom([moveto("Width*0.06", "Height*0.12"), lineto("Width*0.75", "Height*0.12"),
        f"EllipticalArcTo  X = Width*0.75; Y = Height*0.88; A = Width*0.95; B = Height*0.5; C = 0 deg; D = Width/Height*0.5263\n",
        lineto("Width*0.06", "Height*0.88"), lineto("Width*0.06", "Height*0.12")], comment="Wanne (Loch)")
m.geom(ell("Width*0.12", "Height*0.5", "Width*0.02", "Width*0.02"), comment="Ablauf (in der Wanne: wieder gefüllt)")
SYMBOLS.append(m)

m = obj("shower", "Shower tray",
        T("Duschwanne", "Shower tray", "Plato de ducha", "Piatto doccia", "Receveur de douche"),
        T("Duschwanne in echter Größe (Draufsicht) mit den Diagonalen; die Wand oben.",
          "Shower tray in real size (plan view) with its diagonals; the wall at the top.",
          "Plato de ducha a tamaño real (vista en planta) con sus diagonales; la pared arriba.",
          "Piatto doccia in grandezza reale (vista in pianta) con le diagonali; la parete in alto.",
          "Receveur de douche en taille réelle (vue en plan) avec ses diagonales ; le mur en haut."),
        T("Dusche, Duschwanne, Brause", "shower, shower tray", "ducha, plato de ducha", "doccia, piatto doccia", "douche, receveur"),
        "Duschwanne (SH-205): Quadrat 900 x 900 mm mit den Diagonalen und dem Ablauf (Deutung nach DIN 1356-1).",
        (900, 36), (900, 36), [("Width*0.5", "Height", "0", "-1"), ("Width*0.5", "Height*0.5", "0", "0")])
m.geom(rect("0", "0", "Width", "Height"), comment="Wanne")
m.geom(seg("0", "0", "Width", "Height") + seg("0", "Height", "Width", "0"), nofill=True, comment="Diagonalen")
m.geom(ell("Width*0.5", "Height*0.5", "Width*0.05", "Width*0.05"), comment="Ablauf (Loch)")
SYMBOLS.append(m)

m = obj("radiator", "Radiator",
        T("Heizkörper", "Radiator", "Radiador", "Radiatore", "Radiateur"),
        T("Heizkörper in echter Größe (Draufsicht) vor der Wand; Vor- und Rücklauf an den Enden. Ziehen Sie die Länge.",
          "Radiator in real size (plan view) in front of the wall; flow and return at its ends. Drag its length.",
          "Radiador a tamaño real (vista en planta) delante de la pared; ida y retorno en los extremos. Arrastre su longitud.",
          "Radiatore in grandezza reale (vista in pianta) davanti alla parete; mandata e ritorno alle estremità. Trascina la lunghezza.",
          "Radiateur en taille réelle (vue en plan) devant le mur ; départ et retour aux extrémités. Faites glisser sa longueur."),
        T("Heizkörper, Radiator, Plattenheizkörper, Heizung", "radiator, panel radiator, heater, heating", "radiador, calefacción",
          "radiatore, termosifone, riscaldamento", "radiateur, chauffage"),
        "Heizkörper (SH-205, Visio: Radiator): Rechteck 1000 x 100 mm mit Lamellen quer (Deutung); Anschlüsse an den Enden\n"
        "unten (Vorlauf links, Rücklauf rechts).", (1000, 40), (100, 4), [("0", "Height*0.5", "1", "0"), ("Width", "Height*0.5", "-1", "0")])
m.geom(rect("0", "0", "Width", "Height"), comment="Heizkörper")
rows = []
for k in range(1, 12):
    rows += seg(f"Width*{k / 12:.4f}", "0", f"Width*{k / 12:.4f}", "Height")
m.geom(rows, nofill=True, comment="Lamellen")
SYMBOLS.append(m)

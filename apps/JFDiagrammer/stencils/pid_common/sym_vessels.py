# sym_vessels.py -- (JD38) the masters of "Geräte – Behälter" (stencils/pid_vessels, SH-085) for
# make_pid.py, first part (probe sheet): vessels, columns and tanks after ISO 10628-2, drawn anew.
# Nozzles (connection points) on the outline at 10 mm steps: top and bottom in the middle, both sides
# from 10 mm above the bottom up; pipes glue there.

from make_pid import T, Sym, Choice, line, body, path, circle, dashed, letters

SYMBOLS = []
CAT = "Process;Equipment;Vessel"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def sides(w, h, step=10, first=10, last=None):
    """nozzles on both sides every `step` mm, from `first` to `last`, then top and bottom"""
    last = h - 10 if last is None else last
    out = [(w / 2, h, "U"), (w / 2, 0, "D")]
    y = first
    while y <= last + 1e-9:
        out += [(0, y, "L"), (w, y, "R")]
        y += step
    return out


def dished(w, h, head):
    """a standing vessel with dished heads `head` mm high, filling the box"""
    r = w / head / 2  # the ellipse's width / height
    return path([("M", 0, head), ("L", 0, h - head), ("E", w, h - head, w / 2, h, w / 2 / head), ("L", w, head),
                 ("E", 0, head, w / 2, 0, w / 2 / head)], kind="body")


INSIDE = Choice(
    "Inside", T("Einbauten", "Internals", "Elementos internos", "Elementi interni", "Internes"),
    T("Was im Behälter ist: nichts, Rührwerk, Füllkörper oder Heizmantel", "What is inside: nothing, an agitator, packing or a jacket",
      "Lo que hay dentro: nada, agitador, relleno o camisa", "Cosa c'è dentro: niente, agitatore, riempimento o camicia",
      "Ce qu'il contient : rien, agitateur, garnissage ou double enveloppe"),
    [T("Ohne", "None", "Ninguno", "Nessuno", "Aucun"),
     T("Rührwerk", "Agitator", "Agitador", "Agitatore", "Agitateur"),
     T("Füllkörper", "Packing", "Relleno", "Riempimento", "Garnissage"),
     T("Heizmantel", "Jacket", "Camisa", "Camicia", "Double enveloppe")],
    0,
)

vessel_draw = [
    dished(20, 40, 5),
    # agitator: shaft from the top and a paddle
    line((10, 40), (10, 12), show="User.Inside=1"),
    line((5, 12), (15, 12), show="User.Inside=1"),
    line((5, 10), (5, 14), show="User.Inside=1"),
    line((15, 10), (15, 14), show="User.Inside=1"),
    # packing: a bed between two lines, crossed
    line((0, 12), (20, 12), show="User.Inside=2"),
    line((0, 28), (20, 28), show="User.Inside=2"),
    line((0, 12), (20, 28), show="User.Inside=2"),
    line((0, 28), (20, 12), show="User.Inside=2"),
    # jacket: a second outline inside along the walls (the heating space)
    line((2, 6), (2, 34), show="User.Inside=3"),
    line((18, 6), (18, 34), show="User.Inside=3"),
]
add(Sym(
    "Vessel", "vessel", 20, 40,
    T("Behälter", "Vessel", "Recipiente", "Recipiente", "Réservoir"),
    T("Stehender Behälter mit gewölbten Böden nach ISO 10628; Einbauten (Rührwerk, Füllkörper, Heizmantel) im Kontextmenü; Stutzen oben, unten und an den Seiten.",
      "Standing vessel with dished heads to ISO 10628; internals (agitator, packing, jacket) in the context menu; nozzles top, bottom and on the sides.",
      "Recipiente vertical con fondos abombados según ISO 10628; elementos internos (agitador, relleno, camisa) en el menú contextual; tubuladuras arriba, abajo y a los lados.",
      "Recipiente verticale con fondi bombati secondo ISO 10628; elementi interni (agitatore, riempimento, camicia) nel menu contestuale; bocchelli in alto, in basso e ai lati.",
      "Réservoir vertical à fonds bombés selon l'ISO 10628 ; internes (agitateur, garnissage, double enveloppe) dans le menu contextuel ; piquages en haut, en bas et sur les côtés."),
    T("Behälter, Druckbehälter, Reaktor, Rührbehälter, Autoklav, gewölbte Böden, ISO 10628",
      "vessel, pressure vessel, reactor, stirred tank, autoclave, dished heads, ISO 10628",
      "recipiente, recipiente a presión, reactor, tanque agitado, autoclave, ISO 10628",
      "recipiente, recipiente a pressione, reattore, serbatoio agitato, autoclave, ISO 10628",
      "réservoir, appareil à pression, réacteur, cuve agitée, autoclave, ISO 10628"),
    sides(20, 40), vessel_draw, text="inside", choices=[INSIDE],
    comment="Behälter, stehend mit gewölbten Böden (ISO 10628-2): 20 x 40 mm, Böden 5 mm hoch.  Einbauten im\n"
            "Kontextmenü: Rührwerk, Füllkörper (Bett mit Kreuz), Heizmantel.  Visio: Behälter, Behälter m.\n"
            "Flüss.kontakt (Füllkörper); Autoklav und Reaktionsbehälter sind eigene Master (sym_vessels2.py).",
))

TRAYS = Choice(
    "Trays", T("Einbauten", "Internals", "Elementos internos", "Elementi interni", "Internes"),
    T("Böden (durchgezogen oder gestrichelt) oder Füllkörper", "Trays (solid or dashed) or packing", "Platos (continuos o discontinuos) o relleno",
      "Piatti (continui o tratteggiati) o riempimento", "Plateaux (pleins ou pointillés) ou garnissage"),
    [T("Böden", "Trays", "Platos", "Piatti", "Plateaux"),
     T("Böden gestrichelt", "Trays, dashed", "Platos discontinuos", "Piatti tratteggiati", "Plateaux en pointillés"),
     T("Füllkörper", "Packing", "Relleno", "Riempimento", "Garnissage"),
     T("Ohne", "None", "Ninguno", "Nessuno", "Aucun")],
    0,
)
col_draw = [dished(20, 60, 5)]
for y in range(15, 50, 5):
    col_draw.append(line((0, y), (20, y), show="User.Trays=0"))
    col_draw.append(dashed((0, y), (20, y), 1.5, 1.0, show="User.Trays=1"))
for y0, y1 in ((12, 28), (32, 48)):
    col_draw += [line((0, y0), (20, y0), show="User.Trays=2"), line((0, y1), (20, y1), show="User.Trays=2"),
                 line((0, y0), (20, y1), show="User.Trays=2"), line((0, y1), (20, y0), show="User.Trays=2")]
add(Sym(
    "Column", "column", 20, 60,
    T("Kolonne", "Column", "Columna", "Colonna", "Colonne"),
    T("Kolonne nach ISO 10628 mit Böden oder Füllkörpern (Kontextmenü); Stutzen oben, unten und alle 10 mm an den Seiten.",
      "Column to ISO 10628 with trays or packing (context menu); nozzles top, bottom and every 10 mm on the sides.",
      "Columna según ISO 10628 con platos o relleno (menú contextual); tubuladuras arriba, abajo y cada 10 mm a los lados.",
      "Colonna secondo ISO 10628 con piatti o riempimento (menu contestuale); bocchelli in alto, in basso e ogni 10 mm ai lati.",
      "Colonne selon l'ISO 10628 avec plateaux ou garnissage (menu contextuel) ; piquages en haut, en bas et tous les 10 mm sur les côtés."),
    T("Kolonne, Bodenkolonne, Etagenkolonne, Füllkörperkolonne, Destillation, Rektifikation, Spalte, ISO 10628",
      "column, tray column, packed column, distillation, tower, ISO 10628",
      "columna, columna de platos, columna de relleno, destilación, torre, ISO 10628",
      "colonna, colonna a piatti, colonna a riempimento, distillazione, torre, ISO 10628",
      "colonne, colonne à plateaux, colonne à garnissage, distillation, tour, ISO 10628"),
    sides(20, 60), col_draw, text=(27, 64), choices=[TRAYS],
    comment="Kolonne (ISO 10628-2): 20 x 60 mm, Böden alle 5 mm (durchgezogen oder gestrichelt) oder zwei\n"
            "Füllkörperbetten.  Visio: Spalte (Fehlübersetzung von Column), Etagenkolonne (Böden); die\n"
            "Kolonnenböden (gestr.)/(mass.) auch als eigener Master Kolonnenboden zum Einsetzen.",
))

ROOF = Choice(
    "Roof", T("Dach", "Roof", "Techo", "Tetto", "Toit"),
    T("Kegeldach, flaches Dach, Schwimmdach oder offen", "Cone roof, flat roof, floating roof or open",
      "Techo cónico, techo plano, techo flotante o abierto", "Tetto conico, tetto piano, tetto galleggiante o aperto",
      "Toit conique, toit plat, toit flottant ou ouvert"),
    [T("Kegeldach", "Cone roof", "Techo cónico", "Tetto conico", "Toit conique"),
     T("Flaches Dach", "Flat roof", "Techo plano", "Tetto piano", "Toit plat"),
     T("Schwimmdach", "Floating roof", "Techo flotante", "Tetto galleggiante", "Toit flottant"),
     T("Offen", "Open", "Abierto", "Aperto", "Ouvert")],
    0,
)
add(Sym(
    "Tank", "tank", 40, 30,
    T("Tank", "Tank", "Tanque", "Serbatoio", "Bac"),
    T("Lagertank nach ISO 10628 mit Kegeldach, flachem Dach, Schwimmdach oder offen (Kontextmenü).",
      "Storage tank to ISO 10628 with cone roof, flat roof, floating roof or open (context menu).",
      "Tanque de almacenamiento según ISO 10628 con techo cónico, plano, flotante o abierto (menú contextual).",
      "Serbatoio di stoccaggio secondo ISO 10628 con tetto conico, piano, galleggiante o aperto (menu contestuale).",
      "Bac de stockage selon l'ISO 10628 à toit conique, plat, flottant ou ouvert (menu contextuel)."),
    T("Tank, Lagertank, Behälter, Kegeldach, Schwimmdach, Becken, offener Tank, ISO 10628",
      "tank, storage tank, cone roof, floating roof, basin, open tank, ISO 10628",
      "tanque, tanque de almacenamiento, techo cónico, techo flotante, balsa, ISO 10628",
      "serbatoio, serbatoio di stoccaggio, tetto conico, tetto galleggiante, vasca, ISO 10628",
      "bac, bac de stockage, toit conique, toit flottant, bassin, ISO 10628"),
    [("raw", "Width*0.5", "IF(User.Roof=0,Height,Height*(5/6))", 0, -1), (20, 0, "D"), (0, 10, "L"), (40, 10, "R"), (0, 20, "L"), (40, 20, "R")],
    [body((0, 0), (40, 0), (40, 25), (20, 30), (0, 25), show="User.Roof=0"),
     body((0, 0), (40, 0), (40, 25), (0, 25), show="OR(User.Roof=1,User.Roof=2)"),
     line((0, 22), (40, 22), show="User.Roof=2"),
     line((5, 20), (5, 22), show="User.Roof=2"),
     line((35, 20), (35, 22), show="User.Roof=2"),
     body((0, 25), (0, 0), (40, 0), (40, 25), (39, 25), (39, 1), (1, 1), (1, 25), show="User.Roof=3")],
    text="inside", choices=[ROOF],
    comment="Tank (ISO 10628-2): 40 x 30 mm, Wand bis 25 mm, Kegeldach bis 30 mm; flaches Dach, Schwimmdach\n"
            "(Linie mit Stützen) oder offen (Becken, nur die Wände).  Visio: Tank, Offener Tank, Geschlossener\n"
            "Tank, Tank mit Deckel.",
))

add(Sym(
    "Sphere", "sphere", 30, 40,
    T("Kugelbehälter", "Sphere", "Esfera", "Sfera", "Sphère"),
    T("Kugelbehälter auf Stützen nach ISO 10628; Stutzen oben und unten.",
      "Spherical tank on legs to ISO 10628; nozzles top and bottom.",
      "Depósito esférico sobre patas según ISO 10628; tubuladuras arriba y abajo.",
      "Serbatoio sferico su gambe secondo ISO 10628; bocchelli in alto e in basso.",
      "Sphère de stockage sur pieds selon l'ISO 10628 ; piquages en haut et en bas."),
    T("Kugelbehälter, Kugeltank, Kugel, Flüssiggas, ISO 10628",
      "sphere, spherical tank, ball tank, LPG, ISO 10628",
      "esfera, depósito esférico, GLP, ISO 10628",
      "sfera, serbatoio sferico, GPL, ISO 10628",
      "sphère, réservoir sphérique, GPL, ISO 10628"),
    [(15, 40, "U"), (15, 10, "D"), (0, 25, "L"), (30, 25, "R")],
    [circle(15, 25, 15), line((5, 13.8), (5, 0)), line((25, 13.8), (25, 0)), line((2, 0), (8, 0)), line((22, 0), (28, 0))],
    text="inside",
    comment="Kugelbehälter (ISO 10628-2): Kugel Ø 30 mm auf zwei Stützen, Kasten 30 x 40 mm.  Visio: Kugelbehälter.",
))

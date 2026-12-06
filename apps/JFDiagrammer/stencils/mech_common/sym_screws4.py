# sym_screws4.py -- (JD41) the masters of "Gewindestifte, Niete, Scheiben" (stencils/mech_screws2,
# SH-083) for make_mech.py, second part (drawing wave): set screws with square head (DIN 479), socket
# (ISO 4026 ... 4029), hexagon head (DIN 561) and knurled head (DIN 653) with their views from above,
# the slotted set screw from above (ISO 4766), solid rivets (DIN 660 / 124, 662, 674, 675, 661 / 302)
# with their closing head on request, chamfered washer (ISO 7090) and spring lock washer (DIN 127),
# taper pin (ISO 2339), clevis pin (ISO 2341) and a ball plunger; to scale from the shape data
# (parts.py), simplified after ISO 6410.  The drawing helpers are those of sym_screws2.py.

from make_pid import T
from parts import Part, table, pick, SIZES, WASH_D1, WASH_D2, WASH_H, KW_PARTS, fill_keywords
from sym_screws import shank
from sym_screws2 import (MID, CX, THREAD_C, listprop, menu_rows, hexagon, square, corners_across, square_across, ext_thread_top,
                         drive_top, centre_cross, socket_set_screw)

SYMBOLS = []


def add(p):
    SYMBOLS.append(p)
    return p


def dog_shank(p, x0):
    """a set screw's shank from x0 with a dog point dp x z at the end (User.DP, User.Z): the thread to
    the head with a run-out of 2 P (the thread end line there), the core thin to the dog"""
    lo3, hi3 = f"{MID}-User.D3*0.5", f"{MID}+User.D3*0.5"
    p.body([(x0, f"{MID}-User.D*0.5"), ("Width-User.Z-User.C", f"{MID}-User.D*0.5"), ("Width-User.Z", lo3), ("Width-User.Z", f"{MID}-User.DP*0.5"),
            ("Width", f"{MID}-User.DP*0.5"), ("Width", f"{MID}+User.DP*0.5"), ("Width-User.Z", f"{MID}+User.DP*0.5"), ("Width-User.Z", hi3),
            ("Width-User.Z-User.C", f"{MID}+User.D*0.5"), (x0, f"{MID}+User.D*0.5")])
    xr = f"{x0}+User.P*2"
    p.lines([(xr, f"{MID}-User.D*0.5"), (xr, f"{MID}+User.D*0.5")])
    p.thin([(xr, lo3), ("Width-User.Z", lo3)], [(xr, hi3), ("Width-User.Z", hi3)])
    p.axis([("-2 mm", MID), ("Width+2 mm", MID)])


# ---------------------------------------------------------------- square head set screw DIN 479
SQ = ["M5", "M6", "M8", "M10", "M12", "M16", "M20", "M24"]
SQ_CELLS = [("K", table([5, 6, 8, 10, 12, 16, 20, 22]), None, "Kopfhöhe k"), ("E", table([6.5, 8, 10, 13, 17, 21, 27, 32]), None, "Eckmaß e"),
            ("S", table([5, 6, 8, 10, 13, 16, 21, 24]), None, "Schlüsselweite s")]
sqs = Part(
    "Square head set screw", "set_screw_square",
    T("Gewindestift mit Vierkant", "Square head set screw", "Prisionero de cabeza cuadrada", "Grano a testa quadra", "Vis à tête carrée à téton"),
    T("Vierkantschraube mit Kernansatz nach DIN 479 in Ansicht über Eck, maßstäblich aus Gewindegröße und Länge.",
      "Square head set screw with short dog point to DIN 479, seen across the corners, to scale from the thread size and the length.",
      "Tornillo de cabeza cuadrada con espiga según DIN 479 visto por las aristas, a escala según métrica y longitud.",
      "Vite a testa quadra con nocciolo secondo DIN 479 vista sugli spigoli, in scala da filettatura e lunghezza.",
      "Vis à tête carrée à téton court selon la DIN 479 vue sur les angles, à l'échelle selon filetage et longueur."),
    T("Gewindestift, Vierkant, Vierkantschraube, Kernansatz, DIN 479, Vierkantge…",
      "square head set screw, square head, dog point, DIN 479, set screw",
      "prisionero, cabeza cuadrada, espiga, DIN 479",
      "grano, testa quadra, nocciolo, DIN 479",
      "vis à tête carrée, téton, DIN 479"),
    "User.K+User.L", "User.E",
    "Gewindestift mit Vierkant als Vierkantschraube mit Kernansatz (DIN 479, M5 bis M24; Deutung: DIN kennt keinen\n"
    "Vierkant-Gewindestift): Vierkant über Eck e mit der Kante in der Mitte, Gewinde bis zum Kopf mit Auslauf 2 P,\n"
    "Kernansatz dp x z1.  Visio: Vierkantge…",
    size=3, sizes=SQ, length=30,
    user=SQ_CELLS + [THREAD_C, ("DP", table([3.5, 4, 5.5, 7, 8.5, 12, 15, 18]), None, "Ansatzdurchmesser dp"),
                     ("Z", table([1.25, 1.5, 2, 2.5, 3, 4, 5, 6]), None, "Ansatzlänge z1")],
)
square_across(sqs, 0, "User.K")
dog_shank(sqs, "User.K")
add(sqs)

sqst = Part(
    "Square head set screw top view", "set_screw_square_top",
    T("Gewindestift mit Vierkant von oben", "Square head set screw, top view", "Prisionero de cabeza cuadrada, vista superior",
      "Grano a testa quadra, vista dall'alto", "Vis à tête carrée, vue de dessus"),
    T("Vierkantkopf nach DIN 479 in der Draufsicht, maßstäblich: Vierkant mit gebrochenen Ecken, Fasenkreis und Mittellinienkreuz.",
      "Square head to DIN 479 seen from above, to scale: the square with chamfered corners, the chamfer circle and centre lines.",
      "Cabeza cuadrada según DIN 479 vista desde arriba, a escala: cuadrado, chaflán y líneas de centro.",
      "Testa quadra secondo DIN 479 vista dall'alto, in scala: quadro, smusso e assi.",
      "Tête carrée selon la DIN 479 vue de dessus, à l'échelle : carré, chanfrein et axes."),
    T("Vierkant, Draufsicht, Gewindestift, DIN 479, Vierkant-GS oben",
      "square head, top view, set screw, DIN 479", "cabeza cuadrada, vista superior, DIN 479", "testa quadra, vista dall'alto, DIN 479",
      "tête carrée, vue de dessus, DIN 479"),
    "User.S", "User.S",
    "Vierkant von oben (DIN 479): Quadrat s mit den Ecken auf das Eckmaß e gebrochen, Fasenkreis 0,95 s, Mittellinien.\n"
    "Visio: Vierkant-GS oben.",
    size=3, sizes=SQ, label="right", user=SQ_CELLS,
)
sqst.body(square())
sqst.circle(CX, MID, "User.S*0.475", fill=False)
centre_cross(sqst)
add(sqst)

# ---------------------------------------------------------------- slotted set screw from above (ISO 4766)
sst = Part(
    "Slotted set screw top view", "set_screw_slotted_top",
    T("Gewindestift mit Schlitz von oben", "Slotted set screw, top view", "Prisionero ranurado, vista superior", "Grano con intaglio, vista dall'alto",
      "Vis sans tête fendue, vue de dessus"),
    T("Gewindestift mit Schlitz nach ISO 4766 von der Schlitzseite, maßstäblich: Gewinde nach ISO 6410, Schlitz und Mittellinienkreuz.",
      "Slotted set screw to ISO 4766 seen from the slotted end, to scale: the thread to ISO 6410, the slot and centre lines.",
      "Prisionero ranurado según ISO 4766 visto desde la ranura, a escala: rosca según ISO 6410, ranura y líneas de centro.",
      "Grano con intaglio secondo ISO 4766 visto dal lato dell'intaglio, in scala: filettatura secondo ISO 6410, intaglio e assi.",
      "Vis sans tête fendue selon l'ISO 4766 vue côté fente, à l'échelle : filetage selon l'ISO 6410, fente et axes."),
    T("Gewindestift, Schlitz, Draufsicht, ISO 4766, DIN 551, GSSchlitz oben",
      "slotted set screw, top view, slot, ISO 4766", "prisionero ranurado, vista superior, ISO 4766",
      "grano con intaglio, vista dall'alto, ISO 4766", "vis sans tête fendue, vue de dessus, ISO 4766"),
    "User.D", "User.D",
    "Gewindestift mit Schlitz von oben (ISO 4766, wie Slotted set screw): Nenndurchmesser als Kante, Kern dünn als\n"
    "Dreiviertelkreis (ISO 6410), Schlitz n = 0,16 d (Näherung der Normtabelle), Mittellinien.  Visio: GSSchlitz oben.",
    size=5, label="right", user=[("N", "User.D*0.16", None, "Schlitzbreite n")],
)
ext_thread_top(sst)
drive_top(sst, True, None, None, r="User.D*0.5")
centre_cross(sst)
add(sst)

# ---------------------------------------------------------------- hexagon socket set screw and from above
add(socket_set_screw())

sct = Part(
    "Hexagon socket set screw top view", "set_screw_socket_top",
    T("Gewindestift mit Innensechskant von oben", "Hexagon socket set screw, top view", "Prisionero de hexágono interior, vista superior",
      "Grano a esagono incassato, vista dall'alto", "Vis sans tête à six pans creux, vue de dessus"),
    T("Gewindestift mit Innensechskant nach ISO 4026 von der Sechskantseite, maßstäblich: Gewinde nach ISO 6410, Innensechskant und Mittellinienkreuz.",
      "Hexagon socket set screw to ISO 4026 seen from the socket end, to scale: the thread to ISO 6410, the socket and centre lines.",
      "Prisionero de hexágono interior según ISO 4026 visto desde el hexágono, a escala: rosca, hexágono y líneas de centro.",
      "Grano a esagono incassato secondo ISO 4026 visto dal lato dell'esagono, in scala: filettatura, esagono e assi.",
      "Vis sans tête à six pans creux selon l'ISO 4026 vue côté empreinte, à l'échelle : filetage, six pans et axes."),
    T("Gewindestift, Innensechskant, Draufsicht, ISO 4026, DIN 913, SechskantGS oben",
      "set screw, hexagon socket, top view, ISO 4026", "prisionero, hexágono interior, vista superior, ISO 4026",
      "grano, esagono incassato, vista dall'alto, ISO 4026", "vis sans tête, six pans creux, vue de dessus, ISO 4026"),
    "User.D", "User.D",
    "Gewindestift mit Innensechskant von oben (ISO 4026 ... 4029, s nach DIN 913): Nenndurchmesser als Kante, Kern dünn\n"
    "(ISO 6410), Innensechskant s mit den Ecken waagrecht als Loch, Mittellinien.  Visio: SechskantGS oben.",
    size=5, label="right",
    user=[("S", table([1.5, 2, 2.5, 3, 4, 5, 6, 8, 10, 12]), None, "Schlüsselweite s"), ("ES", "User.S*1.1547", None, "Eckmaß des Innensechskants")],
)
ext_thread_top(sct)
sct.body(hexagon("User.ES", "User.S"))
centre_cross(sct)
add(sct)

# ---------------------------------------------------------------- knurled thumb screw DIN 653
KN = ["M3", "M4", "M5", "M6", "M8", "M10"]
KN_CELLS = [("DK", table([12, 16, 20, 24, 30, 36]), None, "Kopfdurchmesser dk"), ("K", table([2.5, 3.5, 4, 5, 6, 8]), None, "Kopfhöhe k")]
NK = 9
knr = Part(
    "Knurled thumb screw", "knurled_screw",
    T("Rändelschraube", "Knurled thumb screw", "Tornillo moleteado", "Vite a testa zigrinata", "Vis à tête moletée"),
    T("Rändelschraube niedrige Form nach DIN 653 in Ansicht mit Kreuzrändel, maßstäblich aus Gewindegröße und Länge.",
      "Knurled thumb screw, low type, to DIN 653 in side view with diamond knurl, to scale from the thread size and the length.",
      "Tornillo moleteado bajo según DIN 653 en vista con moleteado cruzado, a escala según métrica y longitud.",
      "Vite a testa zigrinata bassa secondo DIN 653 in vista con zigrinatura incrociata, in scala da filettatura e lunghezza.",
      "Vis à tête moletée basse selon la DIN 653 en vue avec moletage croisé, à l'échelle selon filetage et longueur."),
    T("Rändelschraube, Rändel, Gewindestift, DIN 653, DIN 464, Riffelgew.-S…",
      "knurled thumb screw, knurled screw, thumb screw, knurl, DIN 653",
      "tornillo moleteado, tornillo de mano, moleteado, DIN 653",
      "vite zigrinata, vite a mano, zigrinatura, DIN 653",
      "vis moletée, vis à main, moletage, DIN 653"),
    "User.K+User.L", "User.DK",
    "Gewindestift mit Rändel als Rändelschraube niedrige Form (DIN 653, M3 bis M10; Deutung des Visio-Namens): Kopf\n"
    "dk x k mit Kreuzrändel (dünne Linien unter 30°, DIN 82 RGE als Darstellung), Hals ds über die Länge e, Gewinde bis\n"
    "zum Hals.  Visio: Riffelgew.-S…",
    size=2, sizes=KN, length=12,
    user=KN_CELLS + [THREAD_C, ("DS", table([2.86, 3.82, 4.82, 5.82, 7.78, 9.78]), None, "Halsdurchmesser ds"),
                     ("EN", table([2, 3, 3, 4, 5, 6]), None, "Halslänge e"), ("B", "MAX(User.L-User.EN,User.C)", None, "Gewindelänge"),
                     ("KY", "MIN(User.K*0.577,User.DK*0.3)", None, "Steigung der Rändellinien über die Kopfhöhe")],
)
knr.body([(0, f"{MID}-User.DK*0.5"), ("User.K", f"{MID}-User.DK*0.5"), ("User.K", f"{MID}+User.DK*0.5"), (0, f"{MID}+User.DK*0.5")])
knr.body([("User.K", f"{MID}-User.DS*0.5"), ("User.K+User.EN", f"{MID}-User.DS*0.5"), ("User.K+User.EN", f"{MID}+User.DS*0.5"),
          ("User.K", f"{MID}+User.DS*0.5")])
rl = []
for i in range(NK):
    y0 = f"{MID}-User.DK*0.5+(User.DK-User.KY)*{i / (NK - 1):.4f}"
    rl.append([(0, y0), ("User.K", f"{y0}+User.KY")])
    rl.append([(0, f"{y0}+User.KY"), ("User.K", y0)])
knr.thin(*rl)
shank(knr, "User.K+User.EN", "User.B")
add(knr)

knt = Part(
    "Knurled thumb screw top view", "knurled_screw_top",
    T("Rändelschraube von oben", "Knurled thumb screw, top view", "Tornillo moleteado, vista superior", "Vite a testa zigrinata, vista dall'alto",
      "Vis à tête moletée, vue de dessus"),
    T("Rändelkopf nach DIN 653 in der Draufsicht, maßstäblich: Kopfkreis, Rändeltiefe dünn und Mittellinienkreuz.",
      "Knurled head to DIN 653 seen from above, to scale: head circle, knurl depth thin and centre lines.",
      "Cabeza moleteada según DIN 653 vista desde arriba, a escala: círculo, profundidad del moleteado y líneas de centro.",
      "Testa zigrinata secondo DIN 653 vista dall'alto, in scala: cerchio, profondità della zigrinatura e assi.",
      "Tête moletée selon la DIN 653 vue de dessus, à l'échelle : cercle, profondeur du moletage et axes."),
    T("Rändelschraube, Rändel, Draufsicht, DIN 653, Riffel-GS oben",
      "knurled thumb screw, knurl, top view, DIN 653", "tornillo moleteado, vista superior, DIN 653",
      "vite zigrinata, vista dall'alto, DIN 653", "vis moletée, vue de dessus, DIN 653"),
    "User.DK", "User.DK",
    "Rändelschraube von oben (DIN 653): Kopfkreis dk, der Grund des Rändels als dünner Kreis 0,94 dk, Mittellinien.\n"
    "Visio: Riffel-GS oben.",
    size=2, sizes=KN, label="right", user=KN_CELLS,
)
knt.circle(CX, MID, "User.DK*0.5")
knt.thin_circle(CX, MID, "User.DK*0.47")
centre_cross(knt)
add(knt)

# ---------------------------------------------------------------- hexagon head set screw DIN 561
HX = ["M6", "M8", "M10", "M12", "M16", "M20", "M24"]
HX_CELLS = [("S", table([8, 10, 13, 16, 18, 24, 30]), None, "Schlüsselweite s"),
            ("E", table([8.79, 11.05, 14.38, 17.77, 19.92, 26.75, 33.53]), None, "Eckmaß e")]
hxs = Part(
    "Hexagon head set screw", "set_screw_hex",
    T("Sechskantkopf-Gewindestift", "Hexagon head set screw", "Prisionero de cabeza hexagonal", "Grano a testa esagonale",
      "Vis à tête hexagonale à téton"),
    T("Sechskantschraube mit kleinem Sechskant und Zapfen nach DIN 561 in Ansicht über Eck, maßstäblich aus Gewindegröße und Länge.",
      "Hexagon set screw with small hexagon and full dog point to DIN 561, seen across the corners, to scale from the thread size and the length.",
      "Tornillo de presión hexagonal pequeño con espiga según DIN 561 visto por las aristas, a escala según métrica y longitud.",
      "Vite di pressione a esagono piccolo con nocciolo secondo DIN 561 vista sugli spigoli, in scala da filettatura e lunghezza.",
      "Vis de pression à petit hexagone et téton selon la DIN 561 vue sur les angles, à l'échelle selon filetage et longueur."),
    T("Gewindestift, Sechskant, Stellschraube, Zapfen, DIN 561, Sechskantk…",
      "hexagon head set screw, set screw, dog point, DIN 561",
      "prisionero hexagonal, tornillo de presión, espiga, DIN 561",
      "grano esagonale, vite di pressione, nocciolo, DIN 561",
      "vis de pression hexagonale, téton, DIN 561"),
    "User.K+User.L", "User.E",
    "Sechskantkopf (DIN 561 Sechskantschraube mit kleinem Sechskant und Zapfen, M6 bis M24; Deutung des Visio-Namens\n"
    "\"Sechskantkopf\"): Kopf über Eck e mit den Kanten bei e/4, Gewinde bis zum Kopf mit Auslauf 2 P, Zapfen dp x z.\n"
    "Visio: Sechskantk…",
    size=2, sizes=HX, length=30,
    user=HX_CELLS + [("K", table([5, 6, 7, 9, 11, 14, 17]), None, "Kopfhöhe k"), THREAD_C,
                     ("DP", table([4, 5.5, 7, 8.5, 12, 15, 18]), None, "Zapfendurchmesser dp"), ("Z", table([3, 4, 5, 6, 8, 10, 12]), None, "Zapfenlänge z")],
)
corners_across(hxs, 0, "User.K")
dog_shank(hxs, "User.K")
add(hxs)

hxt = Part(
    "Hexagon head set screw top view", "set_screw_hex_top",
    T("Sechskantkopf-Gewindestift von oben", "Hexagon head set screw, top view", "Prisionero de cabeza hexagonal, vista superior",
      "Grano a testa esagonale, vista dall'alto", "Vis à tête hexagonale à téton, vue de dessus"),
    T("Kleiner Sechskantkopf nach DIN 561 in der Draufsicht, maßstäblich: Sechseck mit Fasenkreis und Mittellinienkreuz.",
      "Small hexagon head to DIN 561 seen from above, to scale: the hexagon with its chamfer circle and centre lines.",
      "Cabeza hexagonal pequeña según DIN 561 vista desde arriba, a escala: hexágono con chaflán y líneas de centro.",
      "Testa esagonale piccola secondo DIN 561 vista dall'alto, in scala: esagono con smusso e assi.",
      "Petite tête hexagonale selon la DIN 561 vue de dessus, à l'échelle : hexagone avec chanfrein et axes."),
    T("Sechskantkopf, Draufsicht, Gewindestift, DIN 561, Sechskantk… oben",
      "hexagon head, top view, set screw, DIN 561", "cabeza hexagonal, vista superior, DIN 561", "testa esagonale, vista dall'alto, DIN 561",
      "tête hexagonale, vue de dessus, DIN 561"),
    "User.E", "User.S",
    "Sechskantkopf von oben (DIN 561): Sechseck über Eck e waagrecht, Fasenkreis 0,95 s, Mittellinien.  Visio: Sechskantk… oben.",
    size=2, sizes=HX, label="right", user=HX_CELLS,
)
hxt.body(hexagon())
hxt.circle(CX, MID, "User.S*0.475", fill=False)
centre_cross(hxt)
add(hxt)

# ---------------------------------------------------------------- solid rivets


def dia(*ds):
    """a list of nominal diameters (de, es, it, fr with a decimal comma)"""
    out = []
    for d in ds:
        a = f"{d:g}".replace(".", ",")
        out.append(T(a, f"{d:g}", a, a, a))
    return out


RIV_TEXT = (T("Nenndurchmesser d1 (mm)", "Nominal diameter d1 (mm)", "Diámetro nominal d1 (mm)", "Diametro nominale d1 (mm)",
              "Diamètre nominal d1 (mm)"),
            T("Schaftdurchmesser des Niets nach der Norm", "Shank diameter of the rivet to the standard", "Diámetro de la caña según la norma",
              "Diametro del gambo secondo la norma", "Diamètre de la tige selon la norme"),
            T("Nenndurchmesser", "Nominal diameter", "Diámetro nominal", "Diametro nominale", "Diamètre nominal"))
RIV_LEN = (T("Schaftlänge l (mm)", "Shank length l (mm)", "Longitud de la caña l (mm)", "Lunghezza del gambo l (mm)", "Longueur de tige l (mm)"),
           T("Länge unter dem Kopf; mit Schließkopf die Klemmlänge", "Length under the head; with the closing head the grip length",
             "Longitud bajo la cabeza; con cabeza de cierre, la longitud de apriete", "Lunghezza sotto la testa; con testa di chiusura, lo spessore serrato",
             "Longueur sous tête ; avec tête de fermeture, l'épaisseur serrée"))
SET = {"name": "Set", "type": 3, "label": T("Schließkopf", "Closing head", "Cabeza de cierre", "Testa di chiusura", "Tête de fermeture"),
       "prompt": T("Ja: der geschlagene Niet mit Schließkopf von der Form des Setzkopfs", "Yes: the set rivet with a closing head of the head's form",
                   "Sí: el remache colocado con cabeza de cierre de la misma forma", "Sì: il rivetto ribadito con testa di chiusura della stessa forma",
                   "Oui : le rivet posé avec une tête de fermeture de la même forme"),
       "value": "FALSE"}
SET_MENU = T("Schließkopf", "Closing head", "Cabeza de cierre", "Testa di chiusura", "Tête de fermeture")


def rivet(nameu, file, names, desc, kw, comment, ds, dk, k, head, size, length, w=None):
    """a solid rivet: shank d1 x l, the set head at the left (x 0 its top, x k its face), on request the
    closing head of the same form at the right; head: "round" (spherical cap), "lens" (rim and dome
    of height w), "csk" (cone from dk to d1)"""
    user = [("DD", table(ds), None, "Schaftdurchmesser d1"), ("DK", table(dk), None, "Kopfdurchmesser dk"), ("K", table(k), None, "Kopfhöhe k"),
            ("SC", "IF(Prop.Set,1,0)", None, "1 mit Schließkopf")]
    if w is not None:
        user.append(("W", table(w), None, "Höhe der Wölbung"))
    p = Part(nameu, file, names, desc, kw, "User.K*(1+User.SC)+User.L", "User.DK", comment, size=size, sizes=dia(*ds), size_text=RIV_TEXT,
             length=length, length_text=RIV_LEN, user=user, props=[SET])
    lo, hi = f"{MID}-User.DK*0.5", f"{MID}+User.DK*0.5"
    if head == "round":
        pts = [("User.K", lo), ("User.K", hi, 0, MID)]
    elif head == "lens":
        pts = [("User.K", lo), ("User.W", lo), ("User.W", hi, 0, MID), ("User.K", hi)]
    else:
        pts = [("User.K", f"{MID}-User.DD*0.5"), (0, lo), (0, hi), ("User.K", f"{MID}+User.DD*0.5")]
    p.body(pts)

    def mirror(x):
        return f"User.K*2+User.L-({x if isinstance(x, str) else repr(x)})"
    p.body([(mirror(q[0]), q[1]) if len(q) == 2 else (mirror(q[0]), q[1], mirror(q[2]), q[3]) for q in pts], show="Prop.Set")
    p.body([("User.K", f"{MID}-User.DD*0.5"), ("User.K+User.L", f"{MID}-User.DD*0.5"), ("User.K+User.L", f"{MID}+User.DD*0.5"),
            ("User.K", f"{MID}+User.DD*0.5")])
    p.axis([("-2 mm", MID), ("Width+2 mm", MID)])
    p.actions.append({"name": "Set", "action": "SETF(GETREF(Prop.Set),NOT(Prop.Set))", "checked": "Prop.Set", "menu": SET_MENU})
    return add(p)


rivet("Round head rivet", "rivet_round",
      T("Halbrundniet", "Round head rivet", "Remache de cabeza redonda", "Rivetto a testa tonda", "Rivet à tête ronde"),
      T("Halbrundniet nach DIN 660 (d1 bis 8 mm) bzw. DIN 124 (ab 10 mm) in Ansicht, auf Wunsch mit Schließkopf; maßstäblich aus Durchmesser und Länge.",
        "Round head rivet to DIN 660 (d1 up to 8 mm) or DIN 124 (from 10 mm) in side view, the closing head on request; to scale from diameter and length.",
        "Remache de cabeza redonda según DIN 660 (hasta 8 mm) o DIN 124 (desde 10 mm) en vista, con cabeza de cierre a petición; a escala.",
        "Rivetto a testa tonda secondo DIN 660 (fino a 8 mm) o DIN 124 (da 10 mm) in vista, a richiesta con testa di chiusura; in scala.",
        "Rivet à tête ronde selon la DIN 660 (jusqu'à 8 mm) ou la DIN 124 (dès 10 mm) en vue, tête de fermeture sur demande ; à l'échelle."),
      T("Halbrundniet, Niet, Vollniet, DIN 660, DIN 124, Schließkopf, Halbrundniet",
        "round head rivet, button head rivet, rivet, solid rivet, DIN 660, DIN 124",
        "remache de cabeza redonda, remache, remache macizo, DIN 660, DIN 124",
        "rivetto a testa tonda, rivetto, rivetto pieno, DIN 660, DIN 124",
        "rivet à tête ronde, rivet, rivet plein, DIN 660, DIN 124"),
      "Halbrundniet (DIN 660 für d1 2 bis 8 mm: dk = 1,75 d, k = 0,6 d; DIN 124 für 10 bis 24 mm: dk und k aus der\n"
      "Normtabelle): Setzkopf als Kugelabschnitt dk x k, Schaft d1 x l; mit Schließkopf (Shape-Daten, Kontextmenü) der\n"
      "geschlagene Niet mit gleich geformtem Schließkopf, l dann die Klemmlänge.  Visio: Halbrundniet.",
      [2, 2.5, 3, 4, 5, 6, 8, 10, 12, 16, 20, 24], [3.5, 4.4, 5.2, 7, 8.8, 10.5, 14, 16, 19, 25, 32, 40],
      [1.2, 1.5, 1.8, 2.4, 3, 3.6, 4.8, 6.5, 7.5, 10, 13, 16], "round", 5, 20)

rivet("Mushroom head rivet", "rivet_mushroom",
      T("Halbrundniet flach", "Mushroom head rivet", "Remache de cabeza de hongo", "Rivetto a testa a fungo", "Rivet à tête champignon"),
      T("Flacher Halbrundniet als Linsenniet nach DIN 662 in Ansicht, auf Wunsch mit Schließkopf; maßstäblich aus Durchmesser und Länge.",
        "Flat round head rivet as mushroom head rivet to DIN 662 in side view, the closing head on request; to scale from diameter and length.",
        "Remache de cabeza redonda plana (de hongo) según DIN 662 en vista, con cabeza de cierre a petición; a escala.",
        "Rivetto a testa tonda piatta (a fungo) secondo DIN 662 in vista, a richiesta con testa di chiusura; in scala.",
        "Rivet à tête ronde plate (champignon) selon la DIN 662 en vue, tête de fermeture sur demande ; à l'échelle."),
      T("Linsenniet, Halbrundniet flach, Niet, DIN 662, Vollniet",
        "mushroom head rivet, flat round head rivet, rivet, DIN 662",
        "remache de cabeza de hongo, remache, DIN 662",
        "rivetto a testa a fungo, rivetto, DIN 662",
        "rivet à tête champignon, rivet, DIN 662"),
      "Halbrundniet flach als Linsenniet (DIN 662, d1 2 bis 6 mm; Deutung des Visio-Namens): Kopf dk = 2 d1 mit\n"
      "zylindrischem Rand und Wölbung w (Normtabelle) als Kreisbogen, Schaft d1 x l, Schließkopf auf Wunsch.\n"
      "Visio: Halbrundniet flach.",
      [2, 2.5, 3, 4, 5, 6], [4, 5, 6, 8, 10, 12], [1, 1.2, 1.5, 2.1, 2.5, 3], "lens", 3, 12, w=[0.7, 0.8, 1, 1.4, 1.7, 2])

FR_DK = [4.5, 5.6, 6.8, 9, 11.2, 13.5]
FR_R = [3.6, 4.2, 5.4, 7.1, 8.8, 10.7]
FR_W = [round(r - (r * r - (d / 2) ** 2) ** 0.5, 3) for r, d in zip(FR_R, FR_DK)]
rivet("Flat round head rivet", "rivet_flat_round",
      T("Flachrundniet", "Flat round head rivet", "Remache de cabeza redonda plana", "Rivetto a testa tonda ribassata", "Rivet à tête ronde plate"),
      T("Flachrundniet nach DIN 674 in Ansicht, auf Wunsch mit Schließkopf; maßstäblich aus Durchmesser und Länge.",
        "Flat round head rivet to DIN 674 in side view, the closing head on request; to scale from diameter and length.",
        "Remache de cabeza redonda plana según DIN 674 en vista, con cabeza de cierre a petición; a escala.",
        "Rivetto a testa tonda ribassata secondo DIN 674 in vista, a richiesta con testa di chiusura; in scala.",
        "Rivet à tête ronde plate selon la DIN 674 en vue, tête de fermeture sur demande ; à l'échelle."),
      T("Flachrundniet, Niet, Vollniet, DIN 674, Flachrundni…",
        "flat round head rivet, truss head rivet, rivet, DIN 674",
        "remache de cabeza redonda plana, remache, DIN 674",
        "rivetto a testa ribassata, rivetto, DIN 674",
        "rivet à tête ronde plate, rivet, DIN 674"),
      "Flachrundniet (DIN 674, d1 2 bis 6 mm): Kopf dk x k mit der Wölbung aus dem Radius r1 der Normtabelle\n"
      "(w = r1 - Wurzel(r1² - dk²/4)) und zylindrischem Rand, Schaft d1 x l, Schließkopf auf Wunsch.  Visio: Flachrundni…",
      [2, 2.5, 3, 4, 5, 6], FR_DK, [1.12, 1.42, 1.62, 2.12, 2.62, 3.15], "lens", 3, 12, w=FR_W)

rivet("Flat countersunk rivet", "rivet_flat_countersunk",
      T("Flachkopfniet", "Flat countersunk head rivet", "Remache de cabeza avellanada plana", "Rivetto a testa svasata piana",
        "Rivet à tête fraisée plate"),
      T("Flachkopfniet als Flachsenkniet nach DIN 675 in Ansicht, auf Wunsch mit Schließkopf; maßstäblich aus Durchmesser und Länge.",
        "Flat head rivet as flat countersunk head rivet to DIN 675 in side view, the closing head on request; to scale from diameter and length.",
        "Remache de cabeza plana avellanada según DIN 675 en vista, con cabeza de cierre a petición; a escala.",
        "Rivetto a testa piana svasata secondo DIN 675 in vista, a richiesta con testa di chiusura; in scala.",
        "Rivet à tête plate fraisée selon la DIN 675 en vue, tête de fermeture sur demande ; à l'échelle."),
      T("Flachkopfniet, Flachsenkniet, Niet, DIN 675, Flachkopfniet",
        "flat head rivet, flat countersunk rivet, rivet, DIN 675",
        "remache de cabeza plana, remache avellanado, DIN 675",
        "rivetto a testa piana, rivetto svasato, DIN 675",
        "rivet à tête plate, rivet fraisé, DIN 675"),
      "Flachkopfniet als Flachsenkniet (DIN 675, d1 3 bis 5 mm; Deutung des Visio-Namens): flacher Senkkopf dk x k als\n"
      "Kegel von dk auf d1, Schaft d1 x l, Schließkopf auf Wunsch.  Visio: Flachkopfniet.",
      [3, 4, 5], [8.3, 11, 13.8], [1, 1.3, 1.6], "csk", 1, 12)

rivet("Countersunk rivet", "rivet_countersunk",
      T("Senkniet", "Countersunk rivet", "Remache de cabeza avellanada", "Rivetto a testa svasata", "Rivet à tête fraisée"),
      T("Senkniet nach DIN 661 (d1 bis 8 mm) bzw. DIN 302 (ab 10 mm) in Ansicht, auf Wunsch geschlagen mit Senk-Schließkopf; maßstäblich aus Durchmesser und Länge.",
        "Countersunk rivet to DIN 661 (d1 up to 8 mm) or DIN 302 (from 10 mm) in side view, on request set with a countersunk closing head; to scale.",
        "Remache de cabeza avellanada según DIN 661 (hasta 8 mm) o DIN 302 (desde 10 mm) en vista, a petición con cabeza de cierre avellanada; a escala.",
        "Rivetto a testa svasata secondo DIN 661 (fino a 8 mm) o DIN 302 (da 10 mm) in vista, a richiesta con testa di chiusura svasata; in scala.",
        "Rivet à tête fraisée selon la DIN 661 (jusqu'à 8 mm) ou la DIN 302 (dès 10 mm) en vue, sur demande posé avec tête fraisée ; à l'échelle."),
      T("Senkniet, Senkkopfniet, Niet, Vollniet, DIN 661, DIN 302, Senkniet 1, Senkniet 2",
        "countersunk rivet, countersunk head rivet, flat head rivet, rivet, DIN 661, DIN 302",
        "remache avellanado, remache de cabeza avellanada, DIN 661, DIN 302",
        "rivetto svasato, rivetto a testa svasata, DIN 661, DIN 302",
        "rivet fraisé, rivet à tête fraisée, DIN 661, DIN 302"),
      "Senkniet (DIN 661 für d1 2 bis 8 mm, DIN 302 für 10 bis 24 mm mit 75° bzw. 60°; dk und k aus den Normtabellen, der\n"
      "Kegel folgt aus ihnen): Senkkopf als Kegel von dk auf d1, Schaft d1 x l; mit Schließkopf der geschlagene Niet mit\n"
      "Senk-Schließkopf (Deutung: Senkniet 1 = Lieferform, Senkniet 2 = geschlagen).  Visio: Senkniet 1, Senkniet 2,\n"
      "Senkkopfniet.",
      [2, 2.5, 3, 4, 5, 6, 8, 10, 12, 16, 20, 24], [3.5, 4.4, 5.2, 7, 8.8, 10.5, 14, 14.5, 18, 26, 31.5, 38],
      [1, 1.2, 1.4, 2, 2.5, 3, 4, 3, 4, 6.5, 10, 12], "csk", 5, 16)

# ---------------------------------------------------------------- chamfered washer ISO 7090
CW = SIZES[2:]
CW_CELLS = [("D1", table(pick(WASH_D1, CW)), None, "Innendurchmesser d1"), ("D2", table(pick(WASH_D2, CW)), None, "Außendurchmesser d2"),
            ("H", table(pick(WASH_H, CW)), None, "Dicke h"), ("AX", "User.H*0.6", None, "axiale Länge der Fase (Rand h/4 bis h/2 bleibt)"),
            ("CR", "MIN(User.AX*1.732,(User.D2-User.D1)*0.3)", None, "radiale Breite der Fase (30° zur Planfläche)")]
cw = Part(
    "Chamfered washer", "washer_chamfered",
    T("Scheibe mit Fase", "Chamfered washer", "Arandela biselada", "Rondella smussata", "Rondelle chanfreinée"),
    T("Flache Scheibe mit Fase nach ISO 7090 in Ansicht, maßstäblich; die Gewindegröße der Schraube in den Shape-Daten.",
      "Plain chamfered washer to ISO 7090, side view, to scale; the thread size of the screw in the shape data.",
      "Arandela plana biselada según ISO 7090 en vista lateral, a escala; la métrica del tornillo en los datos de forma.",
      "Rondella piana smussata secondo ISO 7090 in vista laterale, in scala; la filettatura della vite nei dati forma.",
      "Rondelle plate chanfreinée selon l'ISO 7090 en vue de côté, à l'échelle ; le filetage de la vis dans les données."),
    T("Scheibe, Unterlegscheibe, Fase, ISO 7090, DIN 125-B, U.-Scheibe mit Fase",
      "washer, chamfered washer, plain washer, ISO 7090", "arandela, arandela biselada, ISO 7090",
      "rondella, rondella smussata, ISO 7090", "rondelle, rondelle chanfreinée, ISO 7090"),
    "User.H", "User.D2",
    "Scheibe mit Fase (ISO 7090, M5 bis M24, d1/d2/h wie ISO 7089): Ansicht h x d2 mit der Fase 30° am Außenrand der\n"
    "linken Planfläche (axial 0,6 h: Deutung innerhalb h/4 bis h/2 Restrand), die Fasenkante als Linie quer.\n"
    "Visio: U.-Scheibe mit Fase.",
    size=3, sizes=CW, user=CW_CELLS,
)
cw.body([("User.AX", 0), ("Width", 0), ("Width", "Height"), ("User.AX", "Height"), (0, "Height-User.CR"), (0, "User.CR")])
cw.lines([("User.AX", 0), ("User.AX", "Height")])
cw.axis([("-2 mm", MID), ("Width+2 mm", MID)])
add(cw)

cwt = Part(
    "Chamfered washer top view", "washer_chamfered_top",
    T("Scheibe mit Fase von oben", "Chamfered washer, top view", "Arandela biselada, vista superior", "Rondella smussata, vista dall'alto",
      "Rondelle chanfreinée, vue de dessus"),
    T("Scheibe mit Fase nach ISO 7090 in der Draufsicht auf die Fasenseite, maßstäblich: Ring mit Fasenkante, Bohrung und Mittellinienkreuz.",
      "Chamfered washer to ISO 7090 seen from the chamfered side, to scale: ring with the chamfer edge, hole and centre lines.",
      "Arandela biselada según ISO 7090 vista desde el bisel, a escala: anillo con el bisel, agujero y líneas de centro.",
      "Rondella smussata secondo ISO 7090 vista dal lato dello smusso, in scala: anello con smusso, foro e assi.",
      "Rondelle chanfreinée selon l'ISO 7090 vue côté chanfrein, à l'échelle : anneau, arête du chanfrein, trou et axes."),
    T("Scheibe, Fase, Draufsicht, ISO 7090, U.-Scheibe m. F. ob.",
      "washer, chamfered washer, top view, ISO 7090", "arandela biselada, vista superior, ISO 7090",
      "rondella smussata, vista dall'alto, ISO 7090", "rondelle chanfreinée, vue de dessus, ISO 7090"),
    "User.D2", "User.D2",
    "Scheibe mit Fase von oben (ISO 7090): Kreise d2 und d1 (Loch, gerade-ungerade), die Fasenkante als Kreis\n"
    "d2 - 2 x Fasenbreite, Mittellinien.  Visio: U.-Scheibe m. F. ob.",
    size=3, sizes=CW, label="right", user=CW_CELLS,
)
cwt.circle(CX, MID, "User.D2*0.5")
cwt.circle(CX, MID, "User.D1*0.5")
cwt.circle(CX, MID, "User.D2*0.5-User.CR", fill=False)
centre_cross(cwt)
add(cwt)

# ---------------------------------------------------------------- spring lock washer DIN 127 B
SW_CELLS = [("D1", table([3.1, 4.1, 5.1, 6.1, 8.1, 10.2, 12.2, 16.2, 20.2, 24.5]), None, "Innendurchmesser d1"),
            ("D2", table([6.2, 7.6, 9.2, 11.8, 14.8, 18.1, 21.1, 27.4, 33.6, 40]), None, "Außendurchmesser d2"),
            ("S", table([0.8, 0.9, 1.2, 1.6, 2, 2.2, 2.5, 3.5, 4, 5]), None, "Dicke s"),
            ("HF", table([1.6, 1.8, 2.4, 3.2, 4, 4.4, 5, 7, 8, 10]), None, "Höhe h (ungespannt)"),
            ("RS", "User.HF-User.S", None, "Steigung der Windung")]
spw = Part(
    "Spring lock washer", "spring_washer",
    T("Federring", "Spring lock washer", "Arandela elástica partida", "Rosetta elastica spaccata", "Rondelle Grower"),
    T("Federring Form B (glatte Enden) nach DIN 127 in Ansicht mit dem Schnitt oben, maßstäblich aus der Gewindegröße.",
      "Spring lock washer form B (square ends) to DIN 127 in side view with the split at the top, to scale from the thread size.",
      "Arandela elástica partida forma B según DIN 127 en vista con el corte arriba, a escala según la métrica.",
      "Rosetta elastica spaccata forma B secondo DIN 127 in vista con il taglio in alto, in scala dalla filettatura.",
      "Rondelle Grower forme B selon la DIN 127 en vue, la coupure en haut, à l'échelle selon le filetage."),
    T("Federring, Federscheibe, Sicherung, DIN 127, Federringdi…",
      "spring lock washer, split washer, lock washer, DIN 127",
      "arandela elástica, arandela Grower, DIN 127",
      "rosetta elastica, rosetta Grower, DIN 127",
      "rondelle Grower, rondelle élastique, DIN 127"),
    "User.HF", "User.D2",
    "Federring Form B (DIN 127, zurückgezogen, noch gebräuchlich; M3 bis M24): Ansicht mit dem Schnitt oben: die\n"
    "Windung der Dicke s steigt über den Umfang um h - s; die vordere Hälfte als Band vom Schnitt oben zum unteren\n"
    "Scheitel (Teil Cover), die hintere vom Scheitel zum anderen Ende des Schnitts, oben um h - s versetzt (Deutung:\n"
    "die Sinuslinie der Projektion durch Geraden ersetzt).  Visio: Federringdi…",
    size=5, user=SW_CELLS,
)
# hinten: vom unteren Scheitel zum oberen Ende des Schnitts; vorn (Teil Cover): vom oberen Anfang zum unteren Scheitel
spw.body([("User.RS*0.5", 0), ("User.RS*0.5+User.S", 0), ("Width", "Height"), ("Width-User.S", "Height")])
spw.cover([(0, "Height"), ("User.S", "Height"), ("User.RS*0.5+User.S", 0), ("User.RS*0.5", 0)])
spw.axis([("-2 mm", MID), ("Width+2 mm", MID)])
add(spw)

spt = Part(
    "Spring lock washer top view", "spring_washer_top",
    T("Federring von oben", "Spring lock washer, top view", "Arandela elástica partida, vista superior", "Rosetta elastica spaccata, vista dall'alto",
      "Rondelle Grower, vue de dessus"),
    T("Federring nach DIN 127 in der Draufsicht, maßstäblich: Ring mit dem Schnitt oben und Mittellinienkreuz.",
      "Spring lock washer to DIN 127 seen from above, to scale: the ring with its split at the top and centre lines.",
      "Arandela elástica partida según DIN 127 vista desde arriba, a escala: anillo con el corte arriba y líneas de centro.",
      "Rosetta elastica spaccata secondo DIN 127 vista dall'alto, in scala: anello con il taglio in alto e assi.",
      "Rondelle Grower selon la DIN 127 vue de dessus, à l'échelle : anneau avec la coupure en haut et axes."),
    T("Federring, Draufsicht, DIN 127, Federringdi… oben",
      "spring lock washer, top view, DIN 127", "arandela elástica, vista superior, DIN 127", "rosetta elastica, vista dall'alto, DIN 127",
      "rondelle Grower, vue de dessus, DIN 127"),
    "User.D2", "User.D2",
    "Federring von oben (DIN 127): Ring d2 / d1 als eine Fläche mit dem Schnitt oben wie in der Ansicht (Spalt 0,4 s),\n"
    "Mittellinien.  "
    "Visio: Federringdi… oben.",
    size=5, label="right", user=SW_CELLS + [("G", "MAX(User.S*0.4,0.2 mm)", None, "Spalt")],
)
ro, ri, g = "User.D2*0.5", "User.D1*0.5", "User.G*0.5"
co, ci = f"SQRT(MAX(0,POW({ro},2)-POW({g},2)))", f"SQRT(MAX(0,POW({ri},2)-POW({g},2)))"
spt.body([(f"{CX}-{g}", f"{MID}+{co}"), (f"{CX}+{g}", f"{MID}+{co}", CX, f"{MID}-{ro}"), (f"{CX}+{g}", f"{MID}+{ci}"),
          (f"{CX}-{g}", f"{MID}+{ci}", CX, f"{MID}-{ri}")])
centre_cross(spt)
add(spt)

# ---------------------------------------------------------------- taper pin ISO 2339
tpn = Part(
    "Taper pin", "taper_pin",
    T("Kegelstift", "Taper pin", "Pasador cónico", "Spina conica", "Goupille conique"),
    T("Kegelstift nach ISO 2339 (Kegel 1:50, gewölbte Enden) in Ansicht, maßstäblich aus dem kleinen Durchmesser d und der Länge.",
      "Taper pin to ISO 2339 (taper 1:50, rounded ends) in side view, to scale from the small diameter d and the length.",
      "Pasador cónico según ISO 2339 (conicidad 1:50, extremos abombados) en vista, a escala según el diámetro menor d y la longitud.",
      "Spina conica secondo ISO 2339 (conicità 1:50, estremità bombate) in vista, in scala dal diametro minore d e dalla lunghezza.",
      "Goupille conique selon l'ISO 2339 (conicité 1:50, bouts bombés) en vue, à l'échelle selon le petit diamètre d et la longueur."),
    T("Kegelstift, Stift, Kegel 1:50, ISO 2339, DIN 1, Kegelstift",
      "taper pin, pin, taper 1:50, ISO 2339, dowel", "pasador cónico, pasador, conicidad 1:50, ISO 2339",
      "spina conica, spina, conicità 1:50, ISO 2339", "goupille conique, goupille, conicité 1:50, ISO 2339"),
    "User.L", "User.DL",
    "Kegelstift (ISO 2339 Form A/B, Kegel 1:50): kleiner Durchmesser d links, großer d + l/50 rechts; die Enden als\n"
    "Kugelkappen mit dem Radius des jeweiligen Durchmessers (Deutung: r ≈ d), Mittellinie.  Visio: Kegelstift.",
    size=None, length=40,
    user=[("DS", "MAX(Prop.Diam*1 mm,0.6 mm)", None, "kleiner Durchmesser d"), ("DL", "User.DS+User.L/50", None, "großer Durchmesser"),
          ("A1", "User.DS*0.134", None, "Höhe der Kappe am kleinen Ende"), ("A2", "User.DL*0.134", None, "Höhe der Kappe am großen Ende")],
    props=[{"name": "Diam", "type": 2, "label": T("Durchmesser d (mm)", "Diameter d (mm)", "Diámetro d (mm)", "Diametro d (mm)", "Diamètre d (mm)"),
            "prompt": T("Kleiner Durchmesser nach ISO 2339 (0,6 bis 50 mm)", "Small diameter to ISO 2339 (0.6 to 50 mm)",
                        "Diámetro menor según ISO 2339 (0,6 a 50 mm)", "Diametro minore secondo ISO 2339 (da 0,6 a 50 mm)",
                        "Petit diamètre selon l'ISO 2339 (0,6 à 50 mm)"), "value": "6"}],
)
tpn.body([("User.A1", f"{MID}-User.DS*0.5"), ("Width-User.A2", f"{MID}-User.DL*0.5"), ("Width-User.A2", f"{MID}+User.DL*0.5", "Width", MID),
          ("User.A1", f"{MID}+User.DS*0.5"), ("User.A1", f"{MID}-User.DS*0.5", 0, MID)])
tpn.axis([("-2 mm", MID), ("Width+2 mm", MID)])
add(tpn)

# ---------------------------------------------------------------- clevis pin ISO 2341
CP_D = [3, 4, 5, 6, 8, 10, 12, 16, 20, 24]
FORM_AB = [T("Form A (ohne Splintloch)", "Form A (without hole)", "Forma A (sin agujero)", "Forma A (senza foro)", "Forme A (sans trou)"),
           T("Form B (mit Splintloch)", "Form B (with split pin hole)", "Forma B (con agujero para pasador)", "Forma B (con foro per coppiglia)",
             "Forme B (avec trou de goupille)")]
FORM = T("Form", "Form", "Forma", "Forma", "Forme")
cpn = Part(
    "Clevis pin", "clevis_pin",
    T("Bolzen", "Clevis pin", "Bulón", "Perno", "Axe d'articulation"),
    T("Bolzen mit Kopf nach ISO 2341 in Ansicht, Form A oder B (mit Splintloch), maßstäblich aus Durchmesser und Länge.",
      "Clevis pin with head to ISO 2341 in side view, form A or B (with split pin hole), to scale from diameter and length.",
      "Bulón con cabeza según ISO 2341 en vista, forma A o B (con agujero para pasador), a escala según diámetro y longitud.",
      "Perno con testa secondo ISO 2341 in vista, forma A o B (con foro per coppiglia), in scala da diametro e lunghezza.",
      "Axe d'articulation à tête selon l'ISO 2341 en vue, forme A ou B (avec trou de goupille), à l'échelle selon diamètre et longueur."),
    T("Bolzen, Bolzen mit Kopf, Splintloch, ISO 2341, DIN 1444, Bolzen",
      "clevis pin, headed pin, pin, split pin hole, ISO 2341", "bulón, pasador con cabeza, ISO 2341",
      "perno, perno con testa, foro per coppiglia, ISO 2341", "axe d'articulation, axe à tête, ISO 2341"),
    "User.K+User.L", "User.DK",
    "Bolzen mit Kopf (ISO 2341, d 3 bis 24 mm; dk, k, d1 und le nach der Normtabelle, le gerundet: Handprüfung): Kopf dk x k\n"
    "mit Fase, Schaft d x l mit Fase am Ende; Form B mit dem Splintloch d1 im Abstand le vom Ende, quer zur\n"
    "Zeichenebene als Kreis (Loch).  Visio: Bolzen.",
    size=5, sizes=dia(*CP_D),
    size_text=(T("Durchmesser d (mm)", "Diameter d (mm)", "Diámetro d (mm)", "Diametro d (mm)", "Diamètre d (mm)"),
               T("Nenndurchmesser des Bolzens nach ISO 2341", "Nominal diameter of the pin to ISO 2341", "Diámetro nominal según ISO 2341",
                 "Diametro nominale secondo ISO 2341", "Diamètre nominal selon l'ISO 2341"),
               T("Durchmesser", "Diameter", "Diámetro", "Diametro", "Diamètre")),
    length=40,
    user=[("F", "MAX(0,LOOKUP(Prop.Form,Prop.Form.Format))", None, "0 Form A, 1 Form B"),
          ("DD", table(CP_D), None, "Durchmesser d"), ("DK", table([5, 6, 8, 10, 14, 18, 20, 25, 30, 36]), None, "Kopfdurchmesser dk"),
          ("K", table([1, 1, 1.6, 2, 3, 4, 4, 4.5, 5, 6]), None, "Kopfhöhe k"), ("D1", table([0.8, 1, 1.2, 1.6, 2, 3.2, 3.2, 4, 5, 6.3]), None, "Splintloch d1"),
          ("LE", table([1.6, 2.2, 2.9, 3.2, 3.5, 4.5, 5.5, 6, 8, 9]), None, "Abstand des Splintlochs vom Ende le"),
          ("CH", "User.K*0.2", None, "Fase am Kopf"), ("CE", "User.DD*0.1", None, "Fase am Ende")],
    props=[listprop("Form", FORM, T("Form A ohne, Form B mit Splintloch", "Form A without, form B with split pin hole", "Forma A sin, forma B con agujero",
                                     "Forma A senza, forma B con foro", "Forme A sans, forme B avec trou"), FORM_AB)],
)
cpn.body([(0, f"{MID}-User.DK*0.5+User.CH"), ("User.CH", f"{MID}-User.DK*0.5"), ("User.K", f"{MID}-User.DK*0.5"), ("User.K", f"{MID}+User.DK*0.5"),
          ("User.CH", f"{MID}+User.DK*0.5"), (0, f"{MID}+User.DK*0.5-User.CH")])
cpn.body([("User.K", f"{MID}-User.DD*0.5"), ("Width-User.CE", f"{MID}-User.DD*0.5"), ("Width", f"{MID}-User.DD*0.5+User.CE"),
          ("Width", f"{MID}+User.DD*0.5-User.CE"), ("Width-User.CE", f"{MID}+User.DD*0.5"), ("User.K", f"{MID}+User.DD*0.5")])
cpn.circle("Width-User.LE", MID, "User.D1*0.5", show="User.F=1")
cpn.axis([("-2 mm", MID), ("Width+2 mm", MID)])
cpn.axis([("Width-User.LE", f"{MID}-User.D1*0.5-1 mm"), ("Width-User.LE", f"{MID}+User.D1*0.5+1 mm")], show="User.F=1")
menu_rows(cpn, "Form", FORM, FORM_AB, "F")
add(cpn)

# ---------------------------------------------------------------- ball plunger
BP = SIZES[:8]
bpl = Part(
    "Ball plunger", "ball_plunger",
    T("Kugeldruckstück", "Ball plunger", "Empujador de bola", "Pressore a sfera", "Poussoir à bille"),
    T("Federndes Kugeldruckstück mit Schlitz in Ansicht: Gewindekörper nach ISO 6410, die Kugel ragt am Ende heraus; maßstäblich aus Gewindegröße und Länge.",
      "Spring ball plunger with slot in side view: threaded body to ISO 6410, the ball protrudes at the end; to scale from the thread size and the length.",
      "Empujador de bola con resorte y ranura en vista: cuerpo roscado según ISO 6410, la bola sobresale; a escala según métrica y longitud.",
      "Pressore a sfera molleggiato con intaglio in vista: corpo filettato secondo ISO 6410, la sfera sporge; in scala da filettatura e lunghezza.",
      "Poussoir à bille à ressort fendu en vue : corps fileté selon l'ISO 6410, la bille dépasse ; à l'échelle selon filetage et longueur."),
    T("Kugeldruckstück, Druckstück, Kugel, federnd, Kugelkolben, Arretierung",
      "ball plunger, spring plunger, ball, detent, indexing",
      "empujador de bola, émbolo de bola, bola, retención",
      "pressore a sfera, sfera, molla, arresto",
      "poussoir à bille, piston à bille, bille, indexage"),
    "User.L+User.BP", "User.D",
    "Kugeldruckstück mit Schlitz (keine DIN/ISO-Norm: Maße wie gängige Werknormen, Kugel dk und Überstand 0,3 dk:\n"
    "Deutung, Handprüfung; M3 bis M16): Gewindekörper wie der Gewindestift mit Schlitz (ISO 4766), Bohrung für Kugel\n"
    "und Feder verdeckt (gestrichelt), die Kugel im Teil Cover.  Visio: Kugelkolben.",
    size=4, sizes=BP, length=16,
    user=[THREAD_C, ("N", "User.D*0.16", None, "Schlitzbreite n"), ("T", "User.D*0.35", None, "Schlitztiefe t"),
          ("DB", table([1.5, 2.5, 3, 3.5, 5, 6, 8, 10]), None, "Kugeldurchmesser"), ("BP", "User.DB*0.3", None, "Überstand der Kugel"),
          ("BB", "MIN(User.DB*2.5,User.L-User.T-0.5 mm)", None, "Tiefe der Bohrung für Kugel und Feder")],
)
hi3, lo3 = f"{MID}+User.D3*0.5", f"{MID}-User.D3*0.5"
bpl.body([("User.C", 0), ("User.L-User.C", 0), ("User.L", lo3), ("User.L", hi3), ("User.L-User.C", "Height"), ("User.C", "Height"), (0, hi3),
          (0, f"{MID}+User.N*0.5"), ("User.T", f"{MID}+User.N*0.5"), ("User.T", f"{MID}-User.N*0.5"), (0, f"{MID}-User.N*0.5"), (0, lo3)])
bpl.thin([("User.C", lo3), ("User.L-User.C", lo3)], [("User.C", hi3), ("User.L-User.C", hi3)])
bpl.dashed([("User.L", f"{MID}+User.DB*0.5"), ("User.L-User.BB", f"{MID}+User.DB*0.5"), ("User.L-User.BB", f"{MID}-User.DB*0.5"),
            ("User.L", f"{MID}-User.DB*0.5")])
bpl.cover(circle=("User.L+User.BP-User.DB*0.5", MID, "User.DB*0.5"))
bpl.axis([("-2 mm", MID), ("Width+2 mm", MID)])
add(bpl)
fill_keywords(SYMBOLS, KW_PARTS)

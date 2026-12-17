# sym_screws.py -- (JD41) the masters of "Schrauben und Muttern" (stencils/mech_screws, SH-082) for
# make_mech.py, first part (probe sheet): hexagon head screw, hexagon nut, hexagon head seen from
# above and socket head cap screw, to scale from the thread size and the length, in the simplified
# representation of ISO 6410 (thread root a thin line, thread end a visible line, no chamfer arcs).
#
# Screws lie with their axis along x, the head at the left (x 0), the length l under the head to the
# right; views from above are centred on the axis.  Sizes after ISO 4014/4017 (hexagon head),
# ISO 4032 (nut) and ISO 4762 (socket head), tables in parts.py.

from make_pid import T, Choice
from parts import KW_PARTS, fill_keywords, Part, table, HEX_S, HEX_K, HEX_E, NUT_M, CAP_DK, LANGS

SYMBOLS = []


def add(p):
    SYMBOLS.append(p)
    return p


FULL = {"name": "Full", "type": 3,
        "label": T("Gewinde bis Kopf", "Thread to the head", "Rosca hasta la cabeza", "Filettatura fino alla testa", "Filetage jusqu'à la tête"),
        "prompt": T("Ja: Gewinde bis zum Kopf (ISO 4017), sonst Schaft und Gewindelänge b (ISO 4014)",
                    "Yes: threaded up to the head (ISO 4017), otherwise shank and thread length b (ISO 4014)",
                    "Sí: roscado hasta la cabeza (ISO 4017); si no, caña y longitud roscada b (ISO 4014)",
                    "Sì: filettato fino alla testa (ISO 4017), altrimenti gambo e lunghezza filettata b (ISO 4014)",
                    "Oui : fileté jusqu'à la tête (ISO 4017), sinon tige et longueur filetée b (ISO 4014)"),
        "value": "FALSE"}
FULL_MENU = T("Gewinde bis Kopf", "Thread to the head", "Rosca hasta la cabeza", "Filettatura fino alla testa", "Filetage jusqu'à la tête")

MID = "Height*0.5"


def shank(p, x0, b):
    """the threaded shank of a screw from x0 to Width: face, thread end line at Width-b, thin root
    lines (ISO 6410), the 45° chamfer at its end, the axis"""
    lo, hi = f"{MID}-User.D*0.5", f"{MID}+User.D*0.5"
    rlo, rhi = f"{MID}-User.D3*0.5", f"{MID}+User.D3*0.5"
    p.body([(x0, lo), ("Width-User.C", lo), ("Width", rlo), ("Width", rhi), ("Width-User.C", hi), (x0, hi)])
    p.lines([(f"Width-{b}", lo), (f"Width-{b}", hi)])
    p.thin([(f"Width-{b}", rlo), ("Width-User.C", rlo)], [(f"Width-{b}", rhi), ("Width-User.C", rhi)])
    p.axis([("-2 mm", MID), ("Width+2 mm", MID)])


# ---------------------------------------------------------------- hexagon head screw
hexs = Part(
    "Hexagon head screw", "hex_screw",
    T("Sechskantschraube", "Hexagon head screw", "Tornillo de cabeza hexagonal", "Vite a testa esagonale", "Vis à tête hexagonale"),
    T("Sechskantschraube nach ISO 4014/4017 in Ansicht, maßstäblich: Gewindegröße und Länge in den Shape-Daten, die Größe auch im Kontextmenü.",
      "Hexagon head screw to ISO 4014/4017, side view, to scale: thread size and length in the shape data, the size also in the context menu.",
      "Tornillo de cabeza hexagonal según ISO 4014/4017 en vista lateral, a escala: métrica y longitud en los datos de forma, la métrica también en el menú contextual.",
      "Vite a testa esagonale secondo ISO 4014/4017 in vista laterale, in scala: filettatura e lunghezza nei dati forma, la filettatura anche nel menu contestuale.",
      "Vis à tête hexagonale selon l'ISO 4014/4017 en vue de côté, à l'échelle : filetage et longueur dans les données, le filetage aussi dans le menu contextuel."),
    T("Sechskantschraube, Schraube, Sechskant, ISO 4014, ISO 4017, DIN 931, DIN 933, Normteil",
      "hexagon head screw, hex bolt, screw, bolt, ISO 4014, ISO 4017, standard part",
      "tornillo hexagonal, tornillo, perno, ISO 4014, ISO 4017, pieza normalizada",
      "vite esagonale, vite, bullone, ISO 4014, ISO 4017, parte normalizzata",
      "vis à tête hexagonale, vis, boulon, ISO 4014, ISO 4017, pièce normalisée"),
    "User.K+User.L", "User.E",
    "Sechskantschraube (ISO 4014/4017), Ansicht über Eck: Kopf k x e mit den Kanten bei e/4, Schaft d, Gewindelänge\n"
    "b = 2d + 6 mm (ISO 4014, l bis 125 mm) oder bis zum Kopf (ISO 4017); vereinfacht nach ISO 6410.\n"
    "Visio: Sechskants…",
    size=5, length=40,
    user=[("S", table(HEX_S), None, "Schlüsselweite s"), ("K", table(HEX_K), None, "Kopfhöhe k"), ("E", table(HEX_E), None, "Eckmaß e"),
          ("B", "IF(Prop.Full,User.L,MIN(User.L,2*User.D+6 mm))", None, "Gewindelänge b"),
          ("C", "(User.D-User.D3)*0.5", None, "Fase am Gewindeende")],
    props=[FULL],
)
hexs.body([(0, 0), ("User.K", 0), ("User.K", "Height"), (0, "Height")])
hexs.lines([(0, "Height*0.25"), ("User.K", "Height*0.25")], [(0, "Height*0.75"), ("User.K", "Height*0.75")])
shank(hexs, "User.K", "User.B")
hexs.actions.append({"name": "Full", "action": "SETF(GETREF(Prop.Full),NOT(Prop.Full))", "checked": "Prop.Full", "menu": FULL_MENU})
add(hexs)

# ---------------------------------------------------------------- hexagon nut
nut = Part(
    "Hexagon nut", "hex_nut",
    T("Sechskantmutter", "Hexagon nut", "Tuerca hexagonal", "Dado esagonale", "Écrou hexagonal"),
    T("Sechskantmutter nach ISO 4032 in Ansicht über Eck, maßstäblich; die Gewindegröße in den Shape-Daten.",
      "Hexagon nut to ISO 4032, seen across the corners, to scale; the thread size in the shape data.",
      "Tuerca hexagonal según ISO 4032 vista por las aristas, a escala; la métrica en los datos de forma.",
      "Dado esagonale secondo ISO 4032 visto sugli spigoli, in scala; la filettatura nei dati forma.",
      "Écrou hexagonal selon l'ISO 4032 vu sur les angles, à l'échelle ; le filetage dans les données."),
    T("Sechskantmutter, Mutter, Sechskant, ISO 4032, DIN 934, Normteil",
      "hexagon nut, nut, hex nut, ISO 4032, standard part",
      "tuerca hexagonal, tuerca, ISO 4032, pieza normalizada",
      "dado esagonale, dado, ISO 4032, parte normalizzata",
      "écrou hexagonal, écrou, ISO 4032, pièce normalisée"),
    "User.M", "User.E",
    "Sechskantmutter (ISO 4032), Ansicht über Eck: m x e mit den Kanten bei e/4, die Achse waagrecht.\n"
    "Visio: Sechskant… (Mutter).",
    size=5, user=[("M", table(NUT_M), None, "Mutterhöhe m"), ("E", table(HEX_E), None, "Eckmaß e")],
)
nut.body([(0, 0), ("Width", 0), ("Width", "Height"), (0, "Height")])
nut.lines([(0, "Height*0.25"), ("Width", "Height*0.25")], [(0, "Height*0.75"), ("Width", "Height*0.75")])
nut.axis([("-2 mm", MID), ("Width+2 mm", MID)])
add(nut)

# ---------------------------------------------------------------- hexagon head from above
top = Part(
    "Hexagon head top view", "hex_top",
    T("Sechskant von oben", "Hexagon head, top view", "Cabeza hexagonal, vista superior", "Testa esagonale, vista dall'alto",
      "Tête hexagonale, vue de dessus"),
    T("Sechskantkopf einer Schraube in der Draufsicht nach ISO 4014/4017, maßstäblich: Sechseck mit der Fasenkante und dem Mittellinienkreuz.",
      "Hexagon head of a screw seen from above to ISO 4014/4017, to scale: the hexagon with its chamfer circle and centre lines.",
      "Cabeza hexagonal de un tornillo vista desde arriba según ISO 4014/4017, a escala: hexágono con el chaflán y las líneas de centro.",
      "Testa esagonale di una vite vista dall'alto secondo ISO 4014/4017, in scala: esagono con lo smusso e gli assi.",
      "Tête hexagonale d'une vis vue de dessus selon l'ISO 4014/4017, à l'échelle : hexagone avec le chanfrein et les axes."),
    T("Sechskant, Draufsicht, Schraubenkopf, Schlüsselweite, ISO 4014, Normteil",
      "hexagon, top view, screw head, width across flats, ISO 4014, standard part",
      "hexágono, vista superior, cabeza de tornillo, entrecaras, ISO 4014",
      "esagono, vista dall'alto, testa della vite, chiave, ISO 4014",
      "hexagone, vue de dessus, tête de vis, surplat, ISO 4014"),
    "User.E", "User.S",
    "Sechskant von oben (ISO 4014/4017): Sechseck über Eck e waagrecht, Schlüsselweite s senkrecht, Fasenkreis 0,95 s,\n"
    "Mittellinien 2 mm über den Umriss.  Visio: Sechskant oben.",
    size=5, user=[("S", table(HEX_S), None, "Schlüsselweite s"), ("E", table(HEX_E), None, "Eckmaß e")], label="right",
)
top.body([("Width*0.25", 0), ("Width*0.75", 0), ("Width", "Height*0.5"), ("Width*0.75", "Height"), ("Width*0.25", "Height"), (0, "Height*0.5")])
top.circle("Width*0.5", "Height*0.5", "User.S*0.475", fill=False)
top.axis([("-2 mm", MID), ("Width+2 mm", MID)], [("Width*0.5", "-2 mm"), ("Width*0.5", "Height+2 mm")])
add(top)

# ---------------------------------------------------------------- socket head cap screw
cap = Part(
    "Socket head cap screw", "socket_cap_screw",
    T("Zylinderschraube mit Innensechskant", "Socket head cap screw", "Tornillo cilíndrico con hexágono interior", "Vite a testa cilindrica con esagono incassato",
      "Vis à tête cylindrique à six pans creux"),
    T("Zylinderschraube mit Innensechskant nach ISO 4762 in Ansicht, maßstäblich aus Gewindegröße und Länge.",
      "Socket head cap screw to ISO 4762, side view, to scale from the thread size and the length.",
      "Tornillo cilíndrico con hexágono interior según ISO 4762 en vista lateral, a escala según métrica y longitud.",
      "Vite a testa cilindrica con esagono incassato secondo ISO 4762 in vista laterale, in scala da filettatura e lunghezza.",
      "Vis à tête cylindrique à six pans creux selon l'ISO 4762 en vue de côté, à l'échelle selon filetage et longueur."),
    T("Zylinderschraube, Innensechskant, Inbus, ISO 4762, DIN 912, Schraube, Normteil",
      "socket head cap screw, hexagon socket, Allen screw, ISO 4762, screw, standard part",
      "tornillo Allen, hexágono interior, ISO 4762, tornillo, pieza normalizada",
      "vite a brugola, esagono incassato, ISO 4762, vite, parte normalizzata",
      "vis CHC, six pans creux, ISO 4762, vis, pièce normalisée"),
    "User.D+User.L", "User.DK",
    "Zylinderschraube mit Innensechskant (ISO 4762), Ansicht: Kopf k = d hoch, Durchmesser dk; Gewindelänge\n"
    "b = 2d + 12 mm (ISO 4762), vereinfacht nach ISO 6410.  Visio: Innensechs…",
    size=5, length=40,
    user=[("DK", table(CAP_DK), None, "Kopfdurchmesser dk"), ("B", "MIN(User.L,2*User.D+12 mm)", None, "Gewindelänge b"),
          ("C", "(User.D-User.D3)*0.5", None, "Fase am Gewindeende")],
)
cap.body([(0, 0), ("User.D", 0), ("User.D", "Height"), (0, "Height")])
shank(cap, "User.D", "User.B")
add(cap)
fill_keywords(SYMBOLS, KW_PARTS)

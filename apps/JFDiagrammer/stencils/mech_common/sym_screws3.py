# sym_screws3.py -- (JD41) the masters of "Gewindestifte, Niete, Scheiben" (stencils/mech_screws2,
# SH-083) for make_mech.py, first part (probe sheet): plain washer in side and top view, slotted set
# screw, to scale from the thread size (parts.py).  Washers after ISO 7089, set screws after ISO 4766
# (flat point), simplified after ISO 6410.

from make_pid import T
from parts import KW_PARTS, fill_keywords, Part, table, WASH_D1, WASH_D2, WASH_H

SYMBOLS = []


def add(p):
    SYMBOLS.append(p)
    return p


MID = "Height*0.5"

# ---------------------------------------------------------------- plain washer, side view
w = Part(
    "Plain washer", "washer",
    T("Unterlegscheibe", "Plain washer", "Arandela plana", "Rondella piana", "Rondelle plate"),
    T("Flache Scheibe nach ISO 7089 in Ansicht, maßstäblich; die Gewindegröße der Schraube in den Shape-Daten.",
      "Plain washer to ISO 7089, side view, to scale; the thread size of the screw in the shape data.",
      "Arandela plana según ISO 7089 en vista lateral, a escala; la métrica del tornillo en los datos de forma.",
      "Rondella piana secondo ISO 7089 in vista laterale, in scala; la filettatura della vite nei dati forma.",
      "Rondelle plate selon l'ISO 7089 en vue de côté, à l'échelle ; le filetage de la vis dans les données."),
    T("Scheibe, Unterlegscheibe, U-Scheibe, ISO 7089, DIN 125, Normteil",
      "washer, plain washer, flat washer, ISO 7089, standard part",
      "arandela, arandela plana, ISO 7089, pieza normalizada",
      "rondella, rondella piana, ISO 7089, parte normalizzata",
      "rondelle, rondelle plate, ISO 7089, pièce normalisée"),
    "User.H", "User.D2",
    "Unterlegscheibe (ISO 7089), Ansicht: h x d2, die Achse waagrecht wie die Schrauben.  Visio: Unterlegsch…",
    size=5, user=[("D1", table(WASH_D1), None, "Innendurchmesser d1"), ("D2", table(WASH_D2), None, "Außendurchmesser d2"),
                  ("H", table(WASH_H), None, "Dicke h")],
)
w.body([(0, 0), ("Width", 0), ("Width", "Height"), (0, "Height")])
w.axis([("-2 mm", MID), ("Width+2 mm", MID)])
add(w)

# ---------------------------------------------------------------- plain washer, top view
wt = Part(
    "Plain washer top view", "washer_top",
    T("Unterlegscheibe von oben", "Plain washer, top view", "Arandela plana, vista superior", "Rondella piana, vista dall'alto",
      "Rondelle plate, vue de dessus"),
    T("Flache Scheibe nach ISO 7089 in der Draufsicht, maßstäblich: Ring mit Bohrung und Mittellinienkreuz.",
      "Plain washer to ISO 7089 seen from above, to scale: a ring with its hole and centre lines.",
      "Arandela plana según ISO 7089 vista desde arriba, a escala: anillo con su agujero y líneas de centro.",
      "Rondella piana secondo ISO 7089 vista dall'alto, in scala: anello con il foro e gli assi.",
      "Rondelle plate selon l'ISO 7089 vue de dessus, à l'échelle : anneau avec son trou et les axes."),
    T("Scheibe, Unterlegscheibe, Draufsicht, ISO 7089, Normteil",
      "washer, plain washer, top view, ISO 7089, standard part",
      "arandela, vista superior, ISO 7089", "rondella, vista dall'alto, ISO 7089", "rondelle, vue de dessus, ISO 7089"),
    "User.D2", "User.D2",
    "Unterlegscheibe von oben (ISO 7089): Kreise d2 und d1 (die Bohrung bleibt frei: zwei gefüllte Abschnitte,\n"
    "gerade-ungerade), Mittellinien 2 mm über den Umriss.  Visio: U.-Scheibe oben.",
    size=5, user=[("D1", table(WASH_D1), None, "Innendurchmesser d1"), ("D2", table(WASH_D2), None, "Außendurchmesser d2")],
    label="right",
)
wt.circle("Width*0.5", MID, "User.D2*0.5")
wt.circle("Width*0.5", MID, "User.D1*0.5")
wt.axis([("-2 mm", MID), ("Width+2 mm", MID)], [("Width*0.5", "-2 mm"), ("Width*0.5", "Height+2 mm")])
add(wt)

# ---------------------------------------------------------------- slotted set screw
ss = Part(
    "Slotted set screw", "set_screw_slotted",
    T("Gewindestift mit Schlitz", "Slotted set screw", "Prisionero ranurado", "Grano con intaglio", "Vis sans tête fendue"),
    T("Gewindestift mit Schlitz und Kegelstumpf nach ISO 4766 in Ansicht, maßstäblich aus Gewindegröße und Länge.",
      "Slotted set screw with flat point to ISO 4766, side view, to scale from the thread size and the length.",
      "Prisionero ranurado de punta plana según ISO 4766 en vista lateral, a escala según métrica y longitud.",
      "Grano con intaglio a punta piana secondo ISO 4766 in vista laterale, in scala da filettatura e lunghezza.",
      "Vis sans tête fendue à bout plat selon l'ISO 4766 en vue de côté, à l'échelle selon filetage et longueur."),
    T("Gewindestift, Madenschraube, Schlitz, ISO 4766, DIN 551, Normteil",
      "set screw, grub screw, slotted, ISO 4766, standard part",
      "prisionero, tornillo sin cabeza, ranurado, ISO 4766",
      "grano, vite senza testa, intaglio, ISO 4766",
      "vis sans tête, vis pointeau, fendue, ISO 4766"),
    "User.L", "User.D",
    "Gewindestift mit Schlitz (ISO 4766, Kegelstumpf): Gewinde über die ganze Länge, Fasen an beiden Enden, Schlitz\n"
    "n = 0,16 d breit und t = 0,35 d tief (Näherung der Normtabelle).  Visio: Gew.-Stift (Schlitz).",
    size=5, length=16,
    user=[("C", "(User.D-User.D3)*0.5", None, "Fase"), ("N", "User.D*0.16", None, "Schlitzbreite n"),
          ("T", "User.D*0.35", None, "Schlitztiefe t")],
)
lo, hi, rlo, rhi = "0", "Height", f"{MID}-User.D3*0.5", f"{MID}+User.D3*0.5"
ss.body([("User.C", lo), ("Width-User.C", lo), ("Width", rlo), ("Width", rhi), ("Width-User.C", hi), ("User.C", hi), (0, rhi),
         (0, f"{MID}+User.N*0.5"), ("User.T", f"{MID}+User.N*0.5"), ("User.T", f"{MID}-User.N*0.5"), (0, f"{MID}-User.N*0.5"), (0, rlo)])
ss.thin([("User.C", rlo), ("Width-User.C", rlo)], [("User.C", rhi), ("Width-User.C", rhi)])
ss.axis([("-2 mm", MID), ("Width+2 mm", MID)])
add(ss)
fill_keywords(SYMBOLS, KW_PARTS)

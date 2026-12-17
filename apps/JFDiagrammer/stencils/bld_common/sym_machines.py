# sym_machines.py -- (JD45) SH-199 Fabrik – Maschinen und Einrichtungen (Visio: Produktionsstätte - Maschinen und
# Einrichtungen), first part (the probe sheet): CNC lathe, pillar drill, workbench, compressor and an operator.
# Real size on master pages at 1:50 (common.obj), the operator's side (front) at the bottom (-y).

from common import kw, more, obj, P, R, C, E, F, path, box, seg, W, H, arc_pts

MC_KW = kw("Maschine, Werkstatt, Fabrik, Fertigung, Fabrikplan", "machine, workshop, plant, factory, production, plant layout",
           "máquina, taller, fábrica, producción", "macchina, officina, fabbrica, produzione", "machine, atelier, usine, production")


def cnc_lathe():
    return obj("cnc_lathe", "CNC lathe", kw("CNC-Drehmaschine", "CNC lathe", "Torno CNC", "Tornio CNC", "Tour CN"),
               kw("CNC-Drehmaschine von oben: Verkleidung mit Arbeitsraum, Bedienpult vorn rechts, Späneförderer hinten",
                  "CNC lathe from above: enclosure with the working area, control panel front right, chip conveyor at the back",
                  "Torno CNC visto desde arriba: carenado, panel de control, transportador de virutas",
                  "Tornio CNC visto dall'alto: carenatura, pannello di comando, trasportatore trucioli",
                  "Tour CN vu de dessus : carénage, pupitre, convoyeur de copeaux"),
               more(kw("Drehmaschine, CNC, Drehbank, Werkzeugmaschine", "lathe, CNC, turning machine, machine tool", "torno, CNC, máquina herramienta",
                       "tornio, CNC, macchina utensile", "tour, CN, machine-outil"), MC_KW),
               "CNC-Drehmaschine (SH-199): 3,00 x 1,60 m; Verkleidung mit dem Arbeitsraum (Loch, darin Spindelstock und Futter als\n"
               "Linien), Bedienpult vorn rechts, Späneförderer hinten, je mit Fuge.", 3000, 1600,
               filled=[(R(0.0, 0.14, 0.86, 0.82, [box(0.12, 0.26, 0.7, 0.7)]), "Verkleidung mit Arbeitsraum"),
                       (R(0.88, 0.04, 1.0, 0.4), "Bedienpult"), (R(0.1, 0.85, 0.8, 1.0), "Späneförderer")],
               lines=[(R(0.14, 0.34, 0.3, 0.62), "Spindelstock"), (C(0.34, 0.48, 0.035), "Futter"),
                      (seg(W(0.3), H(0.48), W(0.66), H(0.48)), "Drehachse")])


def pillar_drill():
    return obj("pillar_drill", "Pillar drill", kw("Säulenbohrmaschine", "Pillar drill", "Taladro de columna", "Trapano a colonna", "Perceuse à colonne"),
               kw("Säulenbohrmaschine von oben: Fuß, Säule, Bohrkopf und Tisch", "Pillar drill from above: base, column, drill head and table",
                  "Taladro de columna visto desde arriba", "Trapano a colonna visto dall'alto", "Perceuse à colonne vue de dessus"),
               more(kw("Bohrmaschine, Säulenbohrmaschine, Ständerbohrmaschine", "drill, pillar drill, drill press", "taladro, taladradora",
                       "trapano, trapano a colonna", "perceuse, perceuse à colonne"), MC_KW),
               "Säulenbohrmaschine (SH-199): 0,60 x 0,80 m; vorn der Fuß, hinten der Bohrkopf mit der Säule (Scheibe in einer\n"
               "Aussparung), dazwischen der runde Tisch, je mit Fuge; rechts die Hebel.", 600, 800,
               filled=[(R(0.04, 0.0, 0.96, 0.22), "Fuß (vorn sichtbar)"), (R(0.18, 0.62, 0.82, 1.0, [box(0.4, 0.74, 0.6, 0.88)]), "Bohrkopf"),
                       (C(0.5, 0.81, 0.08), "Säule im Bohrkopf"), (E(0.5, 0.42, 0.34, 0.15), "Tisch")],
               lines=[(path([(0.82, 0.8), (0.98, 0.9)]) + path([(0.82, 0.72), (0.98, 0.62)]), "Hebel")])


def workbench():
    return obj("workbench", "Workbench", kw("Werkbank", "Workbench", "Banco de trabajo", "Banco da lavoro", "Établi"),
               kw("Werkbank mit Schraubstock links vorn", "Workbench with a vice front left", "Banco de trabajo con tornillo de banco",
                  "Banco da lavoro con morsa", "Établi avec étau"),
               more(kw("Werkbank, Arbeitstisch, Schraubstock", "workbench, work table, vice", "banco de trabajo, mesa, tornillo",
                       "banco da lavoro, morsa", "établi, étau"), MC_KW),
               "Werkbank (SH-199): 2,00 x 0,75 m, Platte und Schraubstock (vorn links, über die Kante) nebeneinander mit Fuge.", 2000, 750,
               filled=[(R(0.0, 0.0, 0.1, 1.0), "Platte, links vom Schraubstock"), (R(0.22, 0.0, 1.0, 1.0), "Platte"),
                       (R(0.11, 0.0, 0.21, 0.3), "Schraubstock")])


def compressor():
    return obj("compressor", "Compressor", kw("Kompressor", "Compressor", "Compresor", "Compressore", "Compresseur"),
               kw("Kolbenkompressor mit liegendem Kessel von oben", "Piston compressor with a horizontal tank from above",
                  "Compresor de pistón con calderín horizontal", "Compressore a pistoni con serbatoio orizzontale",
                  "Compresseur à piston avec réservoir horizontal"),
               more(kw("Kompressor, Druckluft, Verdichter, Kessel", "compressor, compressed air, air tank", "compresor, aire comprimido",
                       "compressore, aria compressa", "compresseur, air comprimé"), MC_KW),
               "Kompressor (SH-199): 1,20 x 0,60 m; der Kessel (Achteck) mit zwei Aussparungen, darin Motor und Verdichter\n"
               "mit Fugen ringsum.", 1200, 600,
               filled=[(P([(0.06, 0.0), (0.94, 0.0), (1.0, 0.25), (1.0, 0.75), (0.94, 1.0), (0.06, 1.0), (0.0, 0.75), (0.0, 0.25)],
                          [box(0.2, 0.2, 0.46, 0.8), box(0.54, 0.25, 0.78, 0.75)]), "Kessel mit zwei Aussparungen"),
                       (R(0.23, 0.24, 0.43, 0.76), "Motor"), (R(0.57, 0.29, 0.75, 0.71), "Verdichter")])


def operator():
    return obj("operator", "Operator", kw("Bedienperson", "Operator", "Operario", "Operatore", "Opérateur"),
               kw("Bedienperson von oben (Schultern und Kopf), mit Blick nach oben", "Operator from above (shoulders and head), facing up",
                  "Operario visto desde arriba, mirando hacia arriba", "Operatore visto dall'alto, rivolto verso l'alto",
                  "Opérateur vu de dessus, tourné vers le haut"),
               more(kw("Person, Bediener, Mitarbeiter, Arbeitsplatz", "person, operator, worker, workstation", "persona, operario, trabajador",
                       "persona, operatore, lavoratore", "personne, opérateur, ouvrier"), MC_KW),
               "Bedienperson (SH-199): 0,60 x 0,40 m, zwei Schultern und der Kopf dazwischen mit Fugen, die Nase zeigt die\n"
               "Blickrichtung (oben).", 600, 400,
               filled=[(P([(0.0, 0.3), (0.08, 0.12), (0.3, 0.06), (0.32, 0.3), (0.3, 0.7), (0.08, 0.66), (0.0, 0.5)]), "Schulter links"),
                       (P([(1.0, 0.3), (1.0, 0.5), (0.92, 0.66), (0.7, 0.7), (0.68, 0.3), (0.7, 0.06), (0.92, 0.12)]), "Schulter rechts"),
                       (E(0.5, 0.48, 0.16, 0.36), "Kopf"), (P([(0.46, 0.86), (0.54, 0.86), (0.5, 0.98)]), "Nase (Blickrichtung)")])


SYMBOLS = [cnc_lathe(), pillar_drill(), workbench(), compressor(), operator()]

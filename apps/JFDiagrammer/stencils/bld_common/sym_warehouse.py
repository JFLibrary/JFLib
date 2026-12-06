# sym_warehouse.py -- (JD45) SH-191 Lager – Versand und Warenannahme, first part (the probe sheet): loading
# bay with its dock leveller, a roller shutter door that snaps into a wall, a 20-foot container and an oil
# tank.  Real size on master pages at 1:50 (common.obj), own plain drawings in the furniture style of JD31.

import make_walls as MW
from common import (kw, more, obj, P, R, C, E, F, path, box, seg, rect, moveto, lineto, W, H, add_user, q, Master, S_CELL)

WH_KW = kw("Lager, Logistik, Versand, Warenannahme, Halle", "warehouse, logistics, shipping, receiving, hall",
           "almacén, logística, expedición, recepción", "magazzino, logistica, spedizione, ricevimento",
           "entrepôt, logistique, expédition, réception")


def loading_bay():
    return obj("loading_bay", "Loading bay", kw("Ladebucht", "Loading bay", "Muelle de carga", "Baia di carico", "Quai de chargement"),
               kw("Ladebucht mit Ladebrücke und Anfahrpuffern; die Hallenwand oben", "Loading bay with dock leveller and bumpers; the hall wall at the top",
                  "Muelle de carga con rampa niveladora y topes; la pared arriba", "Baia di carico con rampa di raccordo e respingenti; la parete in alto",
                  "Quai de chargement avec niveleur et butoirs ; le mur en haut"),
               more(kw("Ladebucht, Laderampe, Ladebrücke, Rampe, LKW, Andocken", "loading bay, dock, dock leveller, truck, docking",
                       "muelle de carga, rampa, camión", "baia di carico, banchina, camion", "quai, niveleur, camion"), WH_KW),
               "Ladebucht (SH-191): 3,50 x 4,00 m; die Bucht als Umriss, oben an der Hallenwand die Ladebrücke (2,00 x 2,50 m) mit\n"
               "Vorschubblech, links und rechts die Puffer.", 3500, 4000,
               filled=[(R(0.21, 0.45, 0.79, 0.98), "Ladebrücke"), (R(0.25, 0.36, 0.75, 0.43), "Vorschubblech"),
                       (R(0.06, 0.88, 0.16, 0.98), "Puffer links"), (R(0.84, 0.88, 0.94, 0.98), "Puffer rechts")],
               lines=[(path([(0.0, 1.0), (0.0, 0.0), (1.0, 0.0), (1.0, 1.0)]), "Bucht, zur Halle offen")])


def roller_shutter():
    m = Master("roller_shutter", "Roller shutter door", kw("Rolltor", "Roller shutter door", "Puerta enrollable", "Porta avvolgibile", "Porte à enroulement"),
               kw("Rolltor; rastet in eine Wand ein: der Behang auf der Achse, die Wickelwelle gestrichelt auf der Innenseite.",
                  "Roller shutter door; snaps into a wall: the curtain on the axis, the coil dashed on the inner side.",
                  "Puerta enrollable; encaja en un muro: la cortina en el eje, el rollo discontinuo en el interior.",
                  "Porta avvolgibile; si inserisce in un muro: il telo sull'asse, il rullo tratteggiato all'interno.",
                  "Porte à enroulement ; s'insère dans un mur : le tablier sur l'axe, l'enroulement en tirets à l'intérieur."),
               more(kw("Rolltor, Rollladen, Tor, Hallentor, Öffnung", "roller shutter, roller door, door, gate, opening", "puerta enrollable, persiana, portón",
                       "porta avvolgibile, serranda, portone", "porte à enroulement, rideau, portail"), WH_KW),
               comment="Rolltor (SH-191): 1D quer über die Öffnung (3,00 m) wie die Türen aus make_walls.py; Laibungen, der Behang als\n"
                       "Linie auf der Achse, die Wickelwelle als Kasten (Linien) auf der Innenseite der Wand.",
               scale="1:50")
    MW.opening_base(m, 1, (3000, 118), "1 Tür, 2 Fenster, 3 Öffnung (diagram_core::plan)")
    add_user(m, [("msvShapeCategories", q("Door"), None, "Türenplan"), S_CELL])
    m.geom(rect("0", "0", "Width", "Height"), noline=True, comment="deckt die Wand in der Öffnung ab")
    m.geom(seg("0", "0", "0", "Height") + seg("Width", "0", "Width", "Height"), nofill=True, comment="Laibungen")
    m.geom(seg("0", "Height*0.5", "Width", "Height*0.5"), nofill=True, comment="Behang")
    m.geom(rect("0", "Height", "Width", "Height+250 mm"), nofill=True, comment="Wickelwelle (Kasten innen)")
    return m


def container_20():
    lines = []
    for k in range(1, 12):
        lines += seg(W(k / 12), H(0.12), W(k / 12), H(0.88))
    return obj("container_20", "Shipping container 20 ft", kw("Container 20 Fuß", "Shipping container 20 ft", "Contenedor de 20 pies",
                                                             "Container da 20 piedi", "Conteneur 20 pieds"),
               kw("ISO-Container 20 Fuß von oben (6,06 x 2,44 m), die Türen rechts", "ISO container 20 ft from above (6.06 x 2.44 m), doors on the right",
                  "Contenedor ISO de 20 pies visto desde arriba, puertas a la derecha", "Container ISO da 20 piedi visto dall'alto, porte a destra",
                  "Conteneur ISO 20 pieds vu de dessus, portes à droite"),
               more(kw("Container, Seecontainer, ISO-Container, TEU", "container, shipping container, ISO container, TEU", "contenedor, TEU",
                       "container, TEU", "conteneur, TEU"), WH_KW),
               "Container 20 Fuß (SH-191): 6058 x 2438 mm, Dach mit Sicken (Linien), die vier Eckbeschläge als kleine Flächen.",
               6058, 2438,
               filled=[(R(0.025, 0.06, 0.975, 0.94), "Dach")] + [(R(x, y, x + 0.025, y + 0.06), None) for x in (0.0, 0.975) for y in (0.0, 0.94)],
               lines=[(lines, "Sicken"), (seg(W(0.94), H(0.06), W(0.94), H(0.94)), "Türseite")])


def oil_tank():
    return obj("oil_tank", "Oil tank", kw("Öltank", "Oil tank", "Tanque de aceite", "Serbatoio dell'olio", "Cuve à fioul"),
               kw("Öltank von oben, doppelwandig", "Oil tank from above, double-walled", "Tanque de aceite visto desde arriba, de doble pared",
                  "Serbatoio dell'olio visto dall'alto, a doppia parete", "Cuve à fioul vue de dessus, à double paroi"),
               more(kw("Öltank, Tank, Heizöl, Behälter", "oil tank, tank, fuel oil, vessel", "tanque, depósito, gasóleo", "serbatoio, cisterna, gasolio",
                       "cuve, réservoir, fioul"), WH_KW),
               "Öltank (SH-191): Durchmesser 2,00 m, Außenwand als Ring, darin der Behälter mit dem Domdeckel.", 2000, 2000,
               filled=[(C(0.5, 0.5, 0.5) + C(0.5, 0.5, 0.46), "Außenwand (Ring)"), (C(0.5, 0.5, 0.44), "Behälter")],
               lines=[(C(0.5, 0.5, 0.12), "Domdeckel")])


SYMBOLS = [loading_bay(), roller_shutter(), container_20(), oil_tank()]

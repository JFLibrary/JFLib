# sym_logistics.py -- (JD45) SH-198 Fabrik – Lager und Verteilung (Visio: Produktionsstätte - Lagerhaltung und
# Verteilung), first part (the probe sheet): electric forklift, Euro pallet, pallet rack, roller conveyor and a
# bridge crane.  Real size on master pages at 1:50 (common.obj); the front of a vehicle points to +x.

from common import kw, more, obj, P, R, C, E, F, path, box, seg, W, H, add_user, props, prop, q

LG_KW = kw("Lager, Intralogistik, Fabrik, Halle, Fabrikplan", "warehouse, intralogistics, plant, factory, hall, plant layout",
           "almacén, logística interna, fábrica, nave", "magazzino, logistica interna, fabbrica, capannone",
           "entrepôt, intralogistique, usine, hall")


def forklift():
    return obj("forklift_electric", "Electric forklift", kw("Elektro-Gabelstapler", "Electric forklift", "Carretilla eléctrica", "Carrello elevatore elettrico",
                                                           "Chariot élévateur électrique"),
               kw("Elektro-Gabelstapler von oben, die Gabel rechts", "Electric forklift from above, the forks on the right",
                  "Carretilla elevadora eléctrica vista desde arriba, horquillas a la derecha", "Carrello elevatore elettrico dall'alto, forche a destra",
                  "Chariot élévateur électrique vu de dessus, fourches à droite"),
               more(kw("Gabelstapler, Stapler, Flurförderzeug, Elektrostapler", "forklift, lift truck, industrial truck", "carretilla elevadora, toro",
                       "carrello elevatore, muletto", "chariot élévateur, Fenwick"), LG_KW),
               "Elektro-Gabelstapler (SH-198): 3,30 x 1,10 m mit Gabel (1,15 m); Gegengewicht, Fahrerschutzdach, Hubmast und zwei\n"
               "Zinken nebeneinander mit Fugen.", 3300, 1100,
               filled=[(R(0.0, 0.05, 0.12, 0.95), "Gegengewicht"), (R(0.13, 0.05, 0.6, 0.95, [box(0.2, 0.2, 0.5, 0.8)]), "Fahrerschutzdach"),
                       (R(0.61, 0.02, 0.65, 0.98), "Hubmast"), (R(0.66, 0.18, 1.0, 0.3), "Zinke"), (R(0.66, 0.7, 1.0, 0.82), "Zinke")],
               lines=[(R(0.25, 0.35, 0.42, 0.65), "Sitz")])


def pallet():
    boards = [(0.0, 0.0, 1.0, 0.18), (0.0, 0.26, 1.0, 0.38), (0.0, 0.44, 1.0, 0.56), (0.0, 0.62, 1.0, 0.74), (0.0, 0.82, 1.0, 1.0)]
    return obj("pallet", "Euro pallet", kw("Europalette", "Euro pallet", "Palé europeo", "Pallet EUR", "Palette Europe"),
               kw("Europalette 1200 x 800 mm von oben", "Euro pallet 1200 x 800 mm from above", "Palé europeo 1200 x 800 mm visto desde arriba",
                  "Pallet EUR 1200 x 800 mm visto dall'alto", "Palette Europe 1200 x 800 mm vue de dessus"),
               more(kw("Palette, Europalette, EPAL, Ladungsträger", "pallet, euro pallet, EPAL, load carrier", "palé, palet, europalet",
                       "pallet, bancale, EPAL", "palette, palette Europe, EPAL"), LG_KW),
               "Europalette (SH-198): 1200 x 800 mm, die fünf Deckbretter längs (zwei breite außen, drei schmale) mit Fugen.", 1200, 800,
               filled=[(R(*b), "Deckbretter" if k == 0 else None) for k, b in enumerate(boards)])


def pallet_rack():
    lines = []
    for x0 in (0.035, 0.36, 0.685):
        lines += R(x0, 0.06, x0 + 0.28, 0.94)
    return obj("pallet_rack", "Pallet rack", kw("Palettenregal", "Pallet rack", "Estantería para palés", "Scaffalatura portapallet",
                                               "Rayonnage à palettes"),
               kw("Palettenregal, ein Fach für drei Paletten, von oben", "Pallet rack, one bay for three pallets, from above",
                  "Estantería para palés, un vano para tres palés", "Scaffalatura portapallet, una campata per tre pallet",
                  "Rayonnage à palettes, une travée pour trois palettes"),
               more(kw("Palettenregal, Regal, Hochregal, Fachboden, Lagerplatz", "pallet rack, racking, high-bay rack, storage location",
                       "estantería, rack, almacenaje", "scaffalatura, scaffale, magazzino", "rayonnage, rack, stockage"), LG_KW),
               "Palettenregal (SH-198): 2,70 x 1,10 m; Stützen an den Ecken (Flächen), die beiden Traversen dazwischen, die drei\n"
               "Paletten als Umrisse.", 2700, 1100,
               filled=[(R(x, y, x + 0.035, y + 0.09), "Stützen" if (x, y) == (0.0, 0.0) else None) for x in (0.0, 0.965) for y in (0.0, 0.91)]
               + [(R(0.04, 0.0, 0.96, 0.05), "Traverse vorn"), (R(0.04, 0.95, 0.96, 1.0), "Traverse hinten")],
               lines=[(lines, "Paletten")])


def roller_conveyor():
    rows = []
    for k in range(1, 20):
        rows += seg(W(k / 20), H(0.12), W(k / 20), H(0.88))
    return obj("roller_conveyor", "Roller conveyor", kw("Rollenbahn", "Roller conveyor", "Transportador de rodillos", "Rulliera",
                                                       "Convoyeur à rouleaux"),
               kw("Gerade Rollenbahn von oben, Förderrichtung nach rechts", "Straight roller conveyor from above, conveying to the right",
                  "Transportador de rodillos recto, transporte a la derecha", "Rulliera diritta, trasporto verso destra",
                  "Convoyeur à rouleaux droit, transport vers la droite"),
               more(kw("Rollenbahn, Förderer, Stetigförderer, Fördertechnik", "roller conveyor, conveyor, materials handling", "transportador, rodillos",
                       "rulliera, trasportatore", "convoyeur, rouleaux, manutention"), LG_KW),
               "Rollenbahn (SH-198): 2,00 x 0,60 m, zwei Seitenwangen (Flächen), die Rollen als Linien dazwischen.", 2000, 600,
               filled=[(R(0.0, 0.0, 1.0, 0.1), "Seitenwange"), (R(0.0, 0.9, 1.0, 1.0), "Seitenwange")],
               lines=[(rows, "Rollen")])


def bridge_crane():
    return obj("bridge_crane", "Bridge crane", kw("Brückenkran", "Bridge crane", "Puente grúa", "Carroponte", "Pont roulant"),
               kw("Brückenkran von oben: Kranbahnen links und rechts, Brücke mit Katze und Haken", "Bridge crane from above: runways left and right, bridge with trolley and hook",
                  "Puente grúa visto desde arriba: carriles, puente, carro y gancho", "Carroponte visto dall'alto: vie di corsa, ponte, carrello e gancio",
                  "Pont roulant vu de dessus : chemins de roulement, pont, chariot et crochet"),
               more(kw("Brückenkran, Laufkran, Hallenkran, Kran, Katze", "bridge crane, overhead crane, crane, trolley", "puente grúa, grúa",
                       "carroponte, gru", "pont roulant, grue"), LG_KW),
               "Brückenkran (SH-198): Spannweite 10 m (x), Fahrweg 6 m (y); die Kranbahnen links und rechts gestrichelt (über der\n"
               "Schnittebene; die Striche als Geometrie), die Brücke quer als Fläche, in der Mitte die Katze mit dem Haken (Loch),\n"
               "Brücke und Katze nebeneinander mit Fugen.",
               10000, 6000,
               filled=[(R(0.02, 0.46, 0.44, 0.54), "Brücke links"), (R(0.56, 0.46, 0.98, 0.54), "Brücke rechts"),
                       (R(0.45, 0.4, 0.55, 0.6, [box(0.48, 0.47, 0.52, 0.53)]), "Katze mit Haken (Loch)")],
               lines=[(sum([seg(W(x), H(k / 10 + 0.01), W(x), H(k / 10 + 0.07)) for k in range(10) for x in (0.0, 1.0)], []), "Kranbahnen (Striche)")])


SYMBOLS = [forklift(), pallet(), pallet_rack(), roller_conveyor(), bridge_crane()]

#!/usr/bin/env python3
# make_site.py -- (JD47) writes the outdoor stencils of the building plan, category outdoor
# (Weitere Shapes › Pläne und Grundrisse › Außenanlagen; FEATURES.md 4.2 and 4.8):
#
#     site_exterior     SH-164 Außen (Unfall- und Tatortskizzen im Freien)
#     site_irrigation   SH-168 Bewässerung
#     site_vehicles     SH-176 Fahrzeuge
#     site_garden       SH-178 Gartenzubehör
#     site_parking      SH-194 Parkplätze und Straßen
#     site_plants       SH-196 Pflanzen
#     site_sports       SH-209 Sport- und Freizeitanlagen
#     site_public       SH-214 Öffentliche Plätze
#
# Deterministic; run it after a change here or in site_*.py and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_site.py [--partial] [FOLDER ...]
#
# The masters come from the modules site_vehicles.py, site_plants.py, site_garden.py, site_parking.py,
# site_sports.py, site_public.py, site_irrigation.py and site_exterior.py; helpers in site_common.py
# (stencils/README.md, "Außenanlagen (JD47)").  A master that Visio has in several of these stencils
# is written by the same function into each folder (same NameU).  Masters of other generators (P2
# annotations, title blocks, furniture; JD45's evidence) are copied byte for byte, only the first
# comment line names the copy.  --partial skips functions that do not exist yet (while drawing);
# without it a missing function is an error.

import importlib
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "svc_common"))
sys.path.insert(0, os.path.join(HERE, "pid_common"))

import site_common  # noqa: E402  -- sets the tag JD47
from site_common import GEN  # noqa: E402
import plans_common as pc  # noqa: E402

PARTIAL = False
MISSING = []


class Copy:
    """a master of another generator's stencil folder, copied unchanged"""

    def __init__(self, path):
        self.src = path
        self.file = os.path.basename(path)

    def render(self, gen):
        with open(os.path.join(HERE, self.src + ".master"), encoding="utf-8") as fh:
            text = fh.read().replace("\r\n", "\n")
        first, rest = text.split("\n", 1)
        if not first.startswith("# Erzeugt von stencils/"):
            raise ValueError(f"{self.src}: unerwartete erste Zeile")
        return f"# Erzeugt von stencils/{gen} (JD47): Kopie von stencils/{self.src}.master -- nicht von Hand ändern.\n" + rest


def C(path):
    return ("copy", path)


def F(mod, name, *args):
    return ("fn", mod, name, args)


def build(items):
    out = []
    for it in items:
        if it[0] == "copy":
            out.append(Copy(it[1]))
            continue
        _, mod, name, args = it
        m = importlib.import_module(mod)
        fn = getattr(m, name, None)
        if fn is None:
            MISSING.append(f"{mod}.{name}{args if args else ''}")
            continue
        try:
            r = fn(*args)
        except KeyError:
            # (while drawing) a variant the function does not know yet
            if not PARTIAL:
                raise
            MISSING.append(f"{mod}.{name}{args}")
            continue
        out.extend(r if isinstance(r, list) else [r])
    return out


def T(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


def head(stencil, file, names, sh, comment, quick=4):
    return {"stencil": stencil, "file": file, "name": names, "category": "outdoor", "quick": quick,
            "comment": f"{names['de']} ({sh}, JD47): Draufsichten in echter Größe (Masterseiten 1:100, große Anlagen 1:200).\n"
                       "Erzeugt von make_site.py.\n" + comment}


ORDER = "Die ersten vier sind die Schnell-Shapes, danach FEATURES.md in ihrer Reihenfolge."

EX = "site_exterior"
IR = "site_irrigation"
VE = "site_vehicles"
GA = "site_garden"
PA = "site_parking"
PL = "site_plants"
SP = "site_sports"
PU = "site_public"

STENCILS = {
    "site_exterior": (
        head("Exterior", "site_exterior", T("Außen", "Exterior", "Exterior", "Esterno", "Extérieur"), "SH-164",
             ORDER + "\nFür Unfall- und Tatortskizzen im Freien: Fahrzeuge auch von der Seite, Straßenmarkierungen; die übrigen\n"
                     "Master sind dieselben wie in Fahrzeuge, Pflanzen, Gartenzubehör, Parkplätze und Straßen, Öffentliche Plätze,\n"
                     "dazu Kopien aus Beweismittel (JD45), Anmerkungen, Bemaßung und Titelblöcke (P2)."),
        [F(EX, "police_car"), F(VE, "midsize_car"), F(PA, "straight_road"), C("bld_evidence/reference_point"),
         F(EX, "police_car_side"), F(EX, "two_door_car"), F(VE, "compact_pickup"), F(EX, "van_side"), F(VE, "small_van"),
         F(EX, "suv_side"), F(EX, "suv"), C("title_blocks/title_block_small"), F(PL, "broadleaf_hedge"), C("furniture/cactus"),
         F(PL, "deciduous_shrub", "a"), F(PL, "potted_plant", 1), F(GA, "wooden_fence"), F(GA, "chain_link_fence"),
         F(PU, "street_light"), F(PA, "junction_area"), F(EX, "lane_marking"), F(EX, "lane_divider"), C("bld_evidence/compass"),
         C("annotations/text_8pt"), C("annotations/callout_straight"), C("dimensions/aligned"), C("annotations/scale_bar"),
         C("annotations/drawing_scale")]),
    "site_irrigation": (
        head("Irrigation", "site_irrigation", T("Bewässerung", "Irrigation", "Riego", "Irrigazione", "Arrosage"), "SH-168",
             ORDER + "\nRegner in echter Größe (Wurfweite und Sektor in den Shape-Daten, gelber Punkt), Leitungen und Armaturen\n"
                     "als Symbole auf dem Papier wie die Rohrleitungen von JD38/JD44: Regner und Ventile setzen sich in die\n"
                     "Leitung, auf die sie fallen.  Der Versenkregner ist ergänzt (Gartensprinkler 3 in Gartenzubehör)."),
        [F(IR, "rotary_sprinkler"), F(IR, "lateral_line"), F(IR, "irrigation_valve"), F(IR, "main_line"),
         F(IR, "square_sprinkler"), F(IR, "spray_head"), F(IR, "drip_line"), F(IR, "valve_box"), F(IR, "irrigation_controller"),
         F(IR, "backflow_preventer"), F(IR, "water_tap"), F(IR, "water_meter")]),
    "site_vehicles": (
        head("Vehicles", "site_vehicles", T("Fahrzeuge", "Vehicles", "Vehículos", "Veicoli", "Véhicules"), "SH-176",
             ORDER + "\nFahrzeuge von oben, die Fahrtrichtung nach rechts; Maße europäischer Fahrzeuge (EU 96/53: Breite\n"
                     "höchstens 2,55 m, Sattelzug 16,50 m, Gelenkbus 18,75 m).  Wendekreise als Kreisring aus Shape-Daten."),
        [F(VE, "compact_car"), F(VE, "midsize_car"), F(VE, "truck"), F(VE, "bicycle"),
         F(VE, "large_car"), F(VE, "limousine"), F(VE, "small_van"), F(VE, "large_van"), F(VE, "compact_pickup"), F(VE, "large_pickup"),
         F(VE, "small_semi"), F(VE, "large_semi"), F(VE, "tractor_unit", "large"), F(VE, "tractor_unit", "medium"),
         F(VE, "tractor_unit", "small"), F(VE, "semi_trailer"), F(VE, "city_bus"), F(VE, "articulated_bus"), F(VE, "school_bus"),
         F(VE, "tram"), F(VE, "fire_engine"), F(VE, "ambulance"), F(VE, "motorcycle"),
         F(VE, "turning_circle", "truck"), F(VE, "turning_circle", "bus"), F(VE, "turning_circle", "very_large"),
         F(VE, "turning_circle", "large"), F(VE, "turning_circle", "small")]),
    "site_garden": (
        head("Garden Accessories", "site_garden",
             T("Gartenzubehör", "Garden Accessories", "Accesorios de jardín", "Accessori da giardino", "Accessoires de jardin"), "SH-178",
             ORDER + "\nZäune und Mauern sind Streifen auf ihrer Achse (Tore docken hinein), Beläge Flächen mit ihrem Muster, die\n"
                     "Größe in den Shape-Daten; die Gartensprinkler sind die Regner aus Bewässerung.  Der Gartenweg ist ergänzt."),
        [F(GA, "wooden_fence"), F(GA, "wooden_gate"), F(GA, "concrete_slabs"), F(GA, "lawn"),
         F(GA, "chain_link_fence"), F(GA, "chain_link_gate"), F(GA, "post", "wood"), F(GA, "post", "concrete"), F(GA, "post", "metal"),
         F(GA, "garden_wall"), F(GA, "stone_wall"), F(GA, "brick_paving", 1), F(GA, "brick_paving", 2), F(GA, "brick_paving", 3),
         F(GA, "brick_paving", 4), F(GA, "brick_paving", 5), F(GA, "brick_paving", 6), F(GA, "cobblestones", 1), F(GA, "cobblestones", 2),
         F(GA, "cobblestones", 3), F(GA, "cobblestones", 4), F(GA, "natural_stone"), F(GA, "stepping_stone", "round"),
         F(GA, "stepping_stone", "square"), F(GA, "stepping_stone", "hexagonal"), F(GA, "driveway"), F(GA, "terrace"),
         F(GA, "garden_path"), F(IR, "rotary_sprinkler"), F(IR, "square_sprinkler"), F(IR, "spray_head")]),
    "site_parking": (
        head("Parking and Roads", "site_parking",
             T("Parkplätze und Straßen", "Parking and Roads", "Aparcamientos y calles", "Parcheggi e strade", "Parkings et routes"), "SH-194",
             ORDER + "\nStellplätze nach EAR 05 (2,50 x 5,00 m), die Zahl einer Reihe per Ziehen oder in den Shape-Daten; Straßen\n"
                     "als Streifen auf der Achse (Zebrastreifen docken hinein), Markierungen in echter Breite."),
        [F(PA, "parking_row", 1), F(PA, "parking_space", 1), F(PA, "straight_road"), F(PA, "zebra_crossing"),
         F(PA, "parking_row", 2), F(PA, "radial_parking_row", 1), F(PA, "radial_parking_row", 2), F(PA, "parking_space", 2),
         F(PA, "parking_bay", 1), F(PA, "parking_bay", 2), F(PA, "median_island", 1), F(PA, "median_island", 2), F(PA, "end_island", 1),
         F(PA, "end_island", 2), F(PA, "parking_island"), F(PA, "corner_curb", 1), F(PA, "corner_curb", 2), F(PA, "corner_curb", 3),
         F(PA, "dropped_curb"), F(PA, "curb_ramp"), F(PA, "junction_area"), F(PA, "curved_road"), F(PA, "road_junction", 1),
         F(PA, "road_junction", 2), F(PA, "traffic_island")]),
    "site_plants": (
        head("Plants", "site_plants", T("Pflanzen", "Plants", "Plantas", "Piante", "Plantes"), "SH-196",
             ORDER + "\nBäume und Sträucher mit dem Kronendurchmesser in den Shape-Daten, Hecken als Streifen auf der Achse; der\n"
                     "Kaktus ist die Kopie aus Möbel (P2)."),
        [F(PL, "deciduous_tree", "a"), F(PL, "conifer", "a"), F(PL, "deciduous_shrub", "a"), F(PL, "broadleaf_hedge"),
         F(PL, "conifer", "b"), F(PL, "conifer", "c"), F(PL, "deciduous_tree", "b"), F(PL, "deciduous_tree", "c"),
         F(PL, "conifer_shrub", "a"), F(PL, "conifer_shrub", "b"), F(PL, "conifer_shrub", "c"), F(PL, "deciduous_shrub", "b"),
         F(PL, "deciduous_shrub", "c"), F(PL, "evergreen_tree"), F(PL, "palm_tree"), F(PL, "evergreen_shrub"), F(PL, "conifer_hedge"),
         F(PL, "ground_cover"), F(PL, "perennial_bed"), F(PL, "succulent"), C("furniture/cactus"), F(PL, "ornamental_grass"),
         F(PL, "potted_plant", 1), F(PL, "potted_plant", 2), F(PL, "plant_label")]),
    "site_sports": (
        head("Sports and Recreation", "site_sports",
             T("Sport- und Freizeitanlagen", "Sports and Recreation", "Deportes y ocio", "Sport e tempo libero", "Sports et loisirs"),
             "SH-209",
             ORDER + "\nSpielfelder mit den Linien nach den Regeln der Verbände (Fußball, Tennis …), große Anlagen auf\n"
                     "Masterseiten 1:200; Becken und Spielgeräte in echter Größe."),
        [F(SP, "rectangular_pool"), F(SP, "tennis_court"), F(SP, "swings"), F(SP, "play_equipment"),
         F(SP, "oval_pool"), F(SP, "kidney_pool"), F(SP, "hot_tub"), F(SP, "training_pool"), F(SP, "competition_pool"),
         F(SP, "diving_board", 1), F(SP, "diving_board", 2), F(SP, "football_pitch"), F(SP, "basketball_hoop"),
         F(SP, "basketball_lane"), F(SP, "basketball_three_point"), F(SP, "basketball_court"), F(SP, "badminton_court"),
         F(SP, "volleyball_court"), F(SP, "american_football_field"), F(SP, "baseball_field"), F(SP, "cricket_field"),
         F(SP, "hockey_field"), F(SP, "stadium"), F(SP, "indoor_arena")]),
    "site_public": (
        head("Public Spaces", "site_public",
             T("Öffentliche Plätze", "Public Spaces", "Espacios públicos", "Spazi pubblici", "Espaces publics"), "SH-214",
             ORDER + "\nStadtmobiliar und Außenanlagen in echter Größe."),
        [F(PU, "park_bench"), F(PU, "street_light"), F(PU, "litter_bin"), F(PU, "picnic_table"),
         F(PU, "lamp_post"), F(PU, "area_light", 1), F(PU, "area_light", 2), F(PU, "ground_light"), F(PU, "waste_container"),
         F(PU, "fire_hydrant"), F(PU, "pay_station"), F(PU, "guard_house"), F(PU, "boom_gate"), F(PU, "street_bollard"),
         F(PU, "bicycle_rack"), F(PU, "manhole_cover"), F(PU, "drain_grate"), F(PU, "wheelchair_symbol"), F(PU, "outdoor_bench"),
         F(PU, "garden_chair"), F(PU, "deck_chair"), F(PU, "parasol"), F(PU, "patio_table"), F(PU, "boulder"), F(PU, "bird_bath"),
         F(PU, "barbecue"), F(PU, "speed_bump"), F(PU, "entrance_gate"), F(PU, "traffic_cone"), F(PU, "jetty"),
         F(PU, "pond", 1), F(PU, "pond", 2), F(PU, "stream", 1), F(PU, "stream", 2), F(PU, "footbridge")]),
}


def write_folder(folder, h, masters):
    """stencil.txt and the masters; a make_pid symbol (irrigation) is written by make_pid itself"""
    import make_pid as P
    P.GEN = f"# Erzeugt von stencils/{GEN} (JD47) -- nicht von Hand ändern.\n"
    d = os.path.join(HERE, folder)
    os.makedirs(d, exist_ok=True)
    seen = set()
    listed, hidden = [], []
    for m in masters:
        if m.file in seen:
            raise SystemExit(f"{folder}: zwei Master in {m.file}")
        seen.add(m.file)
        (hidden if getattr(m, "kind", "") == "pattern" or getattr(m, "hidden", False) is True else listed).append(m)
    s = f"# Erzeugt von stencils/{GEN} (JD47) -- nicht von Hand ändern.\n"
    for line in h["comment"].strip("\n").splitlines():
        s += f"# {line}".rstrip() + "\n" if line else "#\n"
    s += f"stencil: {h['stencil']}\nfile: {h['file']}\n"
    for l in pc.LANGS:
        s += f"name.{l}: {h['name'][l]}\n"
    s += f"category: {h['category']}\n"
    s += "masters: " + ", ".join(m.file for m in listed + hidden) + "\n"
    s += f"quick: {min(h['quick'], len(listed))}\n"
    with open(os.path.join(d, "stencil.txt"), "w", encoding="utf-8", newline="\n") as fh:
        fh.write(s)
    for m in masters:
        if isinstance(m, P.Sym):
            P.write_master(folder, m)
        else:
            with open(os.path.join(d, m.file + ".master"), "w", encoding="utf-8", newline="\n") as fh:
                fh.write(m.render(GEN))
    for f in os.listdir(d):
        if f.endswith(".master") and f[:-7] not in seen:
            os.remove(os.path.join(d, f))
    return len(listed), len(hidden)


if __name__ == "__main__":
    args = sys.argv[1:]
    if "--partial" in args:
        PARTIAL = True
        args.remove("--partial")
    bad = [a for a in args if a not in STENCILS]
    if bad:
        sys.exit(f"unbekannte Ordner: {bad}")
    for folder, (h, items) in STENCILS.items():
        if args and folder not in args:
            continue
        MISSING.clear()
        masters = build(items)
        if MISSING and not PARTIAL:
            sys.exit(f"{folder}: fehlende Funktionen {MISSING} (mit --partial übergehen)")
        if MISSING:
            print(f"{folder}: übergangen {len(MISSING)}: {', '.join(MISSING)}")
        if not masters:
            continue
        nl, nh = write_folder(folder, h, masters)
        print(f"{folder}: {nl} Master" + (f" (+{nh} verborgen)" if nh else ""))

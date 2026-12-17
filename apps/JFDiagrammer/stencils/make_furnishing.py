#!/usr/bin/env python3
# make_furnishing.py -- (JD46) writes the furnishing stencils of the building plan, category furnishing
# (Weitere Shapes › Pläne und Grundrisse › Einrichtung):
#
#     interior            SH-188 Innen
#     office_equipment    SH-169 Büroausstattung
#     office_accessories  SH-173 Bürozubehör
#     appliances          SH-182 Haushaltsgeräte
#     cabinets            SH-207 Schränke
#     workspaces          SH-161 Arbeitsbereiche
#     bath_kitchen        SH-165 Bad- und Küchenplan (not in Visio's material: put together from the others)
#
# Deterministic; run it after a change here or in fu_*.py and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_furnishing.py [--partial] [FOLDER ...]
#
# The new masters come from the modules fu_office.py (devices, accessories, people), fu_kitchen.py
# (household appliances, cabinets), fu_media.py (vending machines, media), fu_interior.py (lamps,
# sanitary objects, sinks) and fu_work.py (workstations); helpers in fu_common.py, the look of the P2
# furniture of make_furniture.py.  A master that Visio has in several stencils is written by the same
# function into each folder (same NameU).  Masters of the P2 plan stencils (furniture, walls,
# annotations ...) are copied from their folders byte for byte, only the first comment line names the
# copy.  --partial skips functions that do not exist yet (while drawing); without it a missing function
# is an error.

import importlib
import os
import sys

import fu_common  # sets the tag JD46 for everything written here
from fu_common import GEN
from plans_common import HERE, write_stencil

PARTIAL = False
MISSING = []


class Copy:
    """a master of another stencil folder, copied unchanged"""

    def __init__(self, path):
        self.src = path
        self.file = os.path.basename(path)

    def render(self, gen):
        with open(os.path.join(HERE, self.src + ".master"), encoding="utf-8") as fh:
            text = fh.read().replace("\r\n", "\n")
        first, rest = text.split("\n", 1)
        if not first.startswith("# Erzeugt von stencils/"):
            raise ValueError(f"{self.src}: unerwartete erste Zeile")
        return f"# Erzeugt von stencils/{gen} ({fu_common.pc.TAG}): Kopie von stencils/{self.src}.master -- nicht von Hand ändern.\n" + rest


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
        out.append(fn(*args))
    return out


def head(stencil, file, names, sh, comment):
    return {"stencil": stencil, "file": file, "name": names, "category": "furnishing", "quick": 4,
            "comment": f"{names['de']} ({sh}, JD46): Draufsichten, maßstäblich (Masterseiten 1:50).  Erzeugt von make_furnishing.py.\n"
                       + comment}


def kw(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


ORDER = "Die ersten vier sind die Schnell-Shapes, danach FEATURES.md in ihrer Reihenfolge."

OF = "fu_office"
KI = "fu_kitchen"
ME = "fu_media"
IN = "fu_interior"
WO = "fu_work"

STENCILS = {
    "interior": (
        head("Interior", "interior", kw("Innen", "Interior", "Interior", "Interni", "Intérieur"), "SH-188",
             ORDER + "\nVisios zweite „Wand“ (Wand.127) ist hier der Raum; Kopien der P2-Master aus walls, furniture,\n"
             "office_furniture, annotations, dimensions und title_blocks."),
        [C("walls/wall"), C("walls/door"), C("walls/window"), C("furniture/double_bed"),
         C("walls/room"), C("walls/double_door"), C("walls/room_l"), C("walls/room_t"),
         F(IN, "floor_lamp"), F(IN, "floor_lamp_side"),
         C("furniture/single_bed"), C("furniture/wide_bed"), C("furniture/french_bed"), C("furniture/bunk_bed"),
         C("furniture/nightstand"), C("furniture/dresser"), C("furniture/dresser_2_drawers"), C("furniture/dresser_3_drawers"),
         C("furniture/bookcase"), C("furniture/sofa"), C("furniture/loveseat"), C("furniture/recliner"), F(IN, "lounger"),
         C("furniture/footstool"), C("furniture/chair"), C("furniture/dining_table"), C("furniture/oval_dining_table"),
         C("furniture/round_dining_table"), C("office_furniture/desk"), C("furniture/grand_piano"), C("furniture/upright_piano"),
         C("furniture/table_tennis_table"), C("furniture/palm"), C("furniture/leafy_plant"), C("furniture/television"),
         F(IN, "wall_tv"), F(OF, "telephone"),
         F(IN, "kitchen_sink", 1), F(IN, "kitchen_sink", 2), F(IN, "kitchen_sink", 3), F(IN, "shower"),
         F(IN, "bathtub"), F(IN, "corner_bathtub"), F(IN, "oval_bathtub"), F(IN, "toilet"), F(IN, "wall_hung_toilet"),
         F(IN, "bidet"), F(IN, "pedestal_basin", 1), F(IN, "pedestal_basin", 2), F(IN, "vanity"),
         C("title_blocks/title_block_small"), C("annotations/datum"), C("annotations/north_arrow_1"), C("annotations/text_8pt"),
         C("annotations/callout_straight"), C("dimensions/aligned"), C("annotations/scale_bar"), C("annotations/drawing_scale")]),
    "office_equipment": (
        head("Office Equipment", "office_equipment",
             kw("Büroausstattung", "Office Equipment", "Equipamiento de oficina", "Attrezzature per ufficio", "Équipement de bureau"),
             "SH-169", ORDER + "\n„LSX“ entfällt (Bedeutung unklar); Telefonanschluss, Schalter und Steckdose sind die Schaltzeichen\n"
                               "aus electrical_install (DIN EN 60617-11, Papiermaß)."),
        [F(OF, "desktop_pc"), F(OF, "monitor"), F(OF, "keyboard"), F(OF, "mouse"),
         F(OF, "telephone"), F(OF, "printer"), F(OF, "fax_machine"), F(OF, "scanner"), F(OF, "plotter"), F(OF, "shredder"),
         F(OF, "copier"), F(OF, "terminal"), F(OF, "notebook"), F(OF, "hub"),
         C("electrical_install/outlet_phone"), C("electrical_install/switch"), C("electrical_install/socket"),
         F(OF, "monitor_arm"), F(OF, "pbx"), F(OF, "projection_screen"), F(OF, "projector"), F(OF, "tablet"), F(OF, "tower_pc"),
         F(OF, "overhead_projector")]),
    "office_accessories": (
        head("Office Accessories", "office_accessories",
             kw("Bürozubehör", "Office Accessories", "Accesorios de oficina", "Accessori per ufficio", "Accessoires de bureau"),
             "SH-173", ORDER + "\nPflanzen und Tischtennisplatte sind Kopien aus furniture, Automat und Kaffeemaschine dieselben\n"
                               "Master wie in appliances."),
        [F(OF, "working_man"), F(OF, "walking_woman"), C("furniture/palm"), F(OF, "round_waste_bin"),
         F(OF, "large_palm"), F(OF, "whiteboard"), F(OF, "desk_lamp"), F(OF, "table_lamp"), C("furniture/table_tennis_table"),
         F(OF, "pool_table"), F(OF, "foosball_table"), F(OF, "square_waste_bin"), F(OF, "coat_stand"), F(OF, "pinboard"),
         F(ME, "vending_machine"), F(KI, "coffee_maker"),
         F(OF, "standing_woman"), F(OF, "working_woman"), F(OF, "waiting_woman"), F(OF, "relaxing_woman"),
         F(OF, "walking_man"), F(OF, "standing_man"), F(OF, "waiting_man"), F(OF, "relaxing_man"),
         C("furniture/leafy_plant"), F(OF, "large_leafy_plant"), C("furniture/flowering_plant"), F(OF, "large_flowering_plant"),
         C("furniture/cactus")]),
    "appliances": (
        head("Appliances", "appliances", kw("Haushaltsgeräte", "Appliances", "Electrodomésticos", "Elettrodomestici", "Électroménager"),
             "SH-182", ORDER + "\nDer Fernseher ist die Kopie aus furniture."),
        [F(KI, "refrigerator"), F(KI, "range_cooker"), F(KI, "dishwasher"), F(KI, "washer_dryer"),
         F(KI, "built_in_refrigerator"), F(KI, "chest_freezer"), F(KI, "built_in_oven"), F(KI, "microwave"),
         F(KI, "air_conditioner"), F(KI, "water_heater"), F(KI, "trash_compactor"), F(KI, "coffee_maker"),
         F(ME, "water_dispenser"), F(ME, "snack_machine"), F(ME, "vending_machine"), C("furniture/television"),
         F(ME, "game_console"), F(ME, "media_player"), F(ME, "tower_speaker"), F(ME, "subwoofer"), F(ME, "speaker")]),
    "cabinets": (
        head("Cabinets", "cabinets", kw("Schränke", "Cabinets", "Armarios", "Armadi", "Meubles de rangement"), "SH-207",
             ORDER + "\nWandschränke (WS) und ihre Blenden und Leisten liegen über der Schnittebene: gestrichelt, ohne Füllung."),
        [F(KI, "base_cabinet", 1), F(KI, "base_cabinet", 2), F(KI, "wall_cabinet", 1), F(KI, "wall_cabinet", 2),
         F(KI, "base_end_shelf"), F(KI, "corner_base_cabinet"), F(KI, "corner_base_blind"), F(KI, "angled_base_cabinet"),
         F(KI, "island_end_shelf"), F(KI, "island_base_cabinet", 1), F(KI, "island_base_cabinet", 2), F(KI, "l_base_cabinet"),
         F(KI, "wall_end_shelf"), F(KI, "corner_wall_cabinet"), F(KI, "wall_corner_filler", 1), F(KI, "wall_corner_filler", 2),
         F(KI, "angled_wall_corner"), F(KI, "bridge_wall_cabinet"), F(KI, "island_wall_cabinet"), F(KI, "island_wall_filler"),
         F(KI, "rail_end"), F(KI, "rail_corner"), F(KI, "rail_45"), F(KI, "tray_cabinet"), F(KI, "locker")]),
    "workspaces": (
        head("Workspaces", "workspaces", kw("Arbeitsbereiche", "Workspaces", "Áreas de trabajo", "Aree di lavoro", "Espaces de travail"),
             "SH-161", ORDER + "\nEckplatten, Rollcontainer (Sockel) und Aktenschrank sind Kopien aus office_furniture."),
        [F(WO, "l_workstation"), F(WO, "cubicle"), F(WO, "straight_workstation"), F(WO, "panel"),
         F(WO, "l_workstation_2"), F(WO, "round_workstation"), F(WO, "u_workstation"), F(WO, "compartment"), F(WO, "curved_panel"),
         C("office_furniture/corner_connector"), C("office_furniture/rounded_corner_connector"), F(WO, "work_island"),
         C("office_furniture/drawer_unit"), C("office_furniture/file_cabinet"), F(WO, "open_shelf"), F(WO, "lateral_file")]),
    "bath_kitchen": (
        head("Bath and Kitchen Plan", "bath_kitchen",
             kw("Bad- und Küchenplan", "Bath and Kitchen Plan", "Plano de baño y cocina", "Pianta di bagno e cucina",
                "Plan de salle de bains et de cuisine"),
             "SH-165", "Nicht im Material: zusammengestellt aus den Sanitärobjekten und Spülen von Innen, den Küchenschränken\n"
                       "und den Küchen- und Waschgeräten (dieselben Master).  Die ersten vier sind die Schnell-Shapes,\n"
                       "danach das Bad, dann die Küche."),
        [F(IN, "toilet"), F(IN, "bathtub"), F(KI, "base_cabinet", 1), F(IN, "kitchen_sink", 2),
         F(IN, "wall_hung_toilet"), F(IN, "bidet"), F(IN, "pedestal_basin", 1), F(IN, "pedestal_basin", 2), F(IN, "vanity"),
         F(IN, "shower"), F(IN, "corner_bathtub"), F(IN, "oval_bathtub"), F(KI, "washer_dryer"),
         F(IN, "kitchen_sink", 1), F(IN, "kitchen_sink", 3), F(KI, "base_cabinet", 2), F(KI, "corner_base_cabinet"),
         F(KI, "l_base_cabinet"), F(KI, "angled_base_cabinet"), F(KI, "base_end_shelf"), F(KI, "tray_cabinet"),
         F(KI, "wall_cabinet", 1), F(KI, "wall_cabinet", 2), F(KI, "corner_wall_cabinet"), F(KI, "refrigerator"),
         F(KI, "built_in_refrigerator"), F(KI, "range_cooker"), F(KI, "built_in_oven"), F(KI, "microwave"), F(KI, "dishwasher")]),
}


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
            print(f"{folder}: übergangen {MISSING}")
        write_stencil(folder, GEN, h, masters)

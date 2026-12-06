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
#     python apps/JFDiagrammer/stencils/make_furnishing.py [FOLDER ...]
#
# The masters are written by the modules fu_office.py, fu_kitchen.py, fu_interior.py and fu_work.py
# (helpers in fu_common.py, the look of the P2 furniture of make_furniture.py).  Where Visio has the
# same thing in several stencils, the same function writes the same master into each folder (same
# NameU); masters of the P2 plan stencils (furniture, walls, annotations ...) come from their
# generators unchanged.

import sys

import fu_common  # sets the tag JD46 for everything written here
from fu_common import GEN
from plans_common import write_stencil
import fu_office as office
import fu_kitchen as kitchen
import fu_interior as interior
import fu_work as work


def head(stencil, file, names, sh, comment):
    return {"stencil": stencil, "file": file, "name": names, "category": "furnishing", "quick": 4,
            "comment": f"{names['de']} ({sh}, JD46): Draufsichten, maßstäblich (Masterseiten 1:50).  Erzeugt von make_furnishing.py.\n"
                       + comment}


def kw(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


STENCILS = {
    "interior": (head("Interior", "interior", kw("Innen", "Interior", "Interior", "Interni", "Intérieur"), "SH-188",
                      "Die ersten vier sind die Schnell-Shapes, danach FEATURES.md in ihrer Reihenfolge."),
                 lambda: [interior.bathtub(), interior.toilet(), interior.vanity(), interior.kitchen_sink(2), interior.floor_lamp()]),
    "office_equipment": (head("Office Equipment", "office_equipment",
                              kw("Büroausstattung", "Office Equipment", "Equipamiento de oficina", "Attrezzature per ufficio",
                                 "Équipement de bureau"), "SH-169",
                              "Die ersten vier sind die Schnell-Shapes, danach FEATURES.md in ihrer Reihenfolge."),
                         lambda: [office.desktop_pc(), office.monitor(), office.keyboard(), office.mouse(), office.printer(), office.copier(),
                                  office.notebook(), office.telephone()]),
    "office_accessories": (head("Office Accessories", "office_accessories",
                                kw("Bürozubehör", "Office Accessories", "Accesorios de oficina", "Accessori per ufficio",
                                   "Accessoires de bureau"), "SH-173",
                                "Die ersten vier sind die Schnell-Shapes, danach FEATURES.md in ihrer Reihenfolge."),
                           lambda: [office.working_man(), office.walking_woman(), office.pool_table(), office.foosball_table(),
                                    office.round_bin(), office.desk_lamp()]),
    "appliances": (head("Appliances", "appliances",
                        kw("Haushaltsgeräte", "Appliances", "Electrodomésticos", "Elettrodomestici", "Électroménager"), "SH-182",
                        "Die ersten vier sind die Schnell-Shapes, danach FEATURES.md in ihrer Reihenfolge."),
                   lambda: [kitchen.fridge(), kitchen.range_cooker(), kitchen.dishwasher(), kitchen.washer_dryer(), kitchen.microwave()]),
    "cabinets": (head("Cabinets", "cabinets", kw("Schränke", "Cabinets", "Armarios", "Armadi", "Meubles de rangement"), "SH-207",
                      "Die ersten vier sind die Schnell-Shapes, danach FEATURES.md in ihrer Reihenfolge."),
                 lambda: [kitchen.base_cabinet(1), kitchen.base_cabinet(2), kitchen.corner_base_cabinet(), kitchen.wall_cabinet(2),
                          kitchen.wall_cabinet(1), kitchen.locker()]),
    "workspaces": (head("Workspaces", "workspaces", kw("Arbeitsbereiche", "Workspaces", "Áreas de trabajo", "Aree di lavoro",
                                                       "Espaces de travail"), "SH-161",
                        "Die ersten vier sind die Schnell-Shapes, danach FEATURES.md in ihrer Reihenfolge."),
                   lambda: [work.l_workstation(), work.cubicle(), work.panel(), work.lateral_file()]),
}


if __name__ == "__main__":
    only = sys.argv[1:]
    for folder, (h, masters) in STENCILS.items():
        if only and folder not in only:
            continue
        write_stencil(folder, GEN, h, masters())

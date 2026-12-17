#!/usr/bin/env python3
# make_software.py -- (JD42) writes the stencils of Software und Datenbank › Software (FEATURES 4.2:
# SH-241 to SH-250, SH-259, SH-260; the UML stencils of the same group are JD29's) from the tables in
# sw_*.py.  Deterministic; run it after a change there and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_software.py              every folder
#     python apps/JFDiagrammer/stencils/make_software.py sw_dfd ...   only these folders
#
# Do not edit the .master, stencil.txt and .svg files of the sw_* folders by hand (their first line
# says so).  The looks, the units and the mechanics: sw_common.py and stencils/README.md › "Software
# (JD42)".  Shared with JD39 (make_wireframe.py): wf_common.py (masters, shape data, menus, pixels),
# the drawings of wf_icons_ui.py and wf_icons_media.py, the bars of wf_controls.py.
#
# Each module (sw_icons, sw_dfd, sw_ui, sw_struct, sw_com, sw_memory, sw_enterprise; helpers in sw_parts)
# has masters(folder): the masters it gives a folder
# and their SVG files.  A folder takes the masters of the modules CONTRIB names, in that order.

import importlib
import sys

from sw_common import T, setup, write_stencil, write_common

CAT = "sw"

# folder: (stencil key, names, quick shapes, comment)
HEADS = {
    "sw_symbols": ("Software symbols", T("Allgemeine Symbole (Software)", "General icons (software)", "Iconos generales (software)",
                                         "Icone generali (software)", "Icônes générales (logiciel)"), 0, "SH-241 Allgemeine Symbole (Software)"),
    "sw_com_ole": ("COM and OLE", T("COM und OLE", "COM and OLE", "COM y OLE", "COM e OLE", "COM et OLE"), 0, "SH-242 COM und OLE"),
    "sw_cursors": ("Cursors", T("Cursor", "Cursors", "Cursores", "Cursori", "Curseurs"), 0, "SH-243 Cursor"),
    "sw_dfd": ("Data flow Yourdon DeMarco", T("Datenfluss (Yourdon/DeMarco)", "Data flow (Yourdon/DeMarco)", "Flujo de datos (Yourdon/DeMarco)",
                                              "Flusso di dati (Yourdon/DeMarco)", "Flux de données (Yourdon/DeMarco)"), 4,
               "SH-244 Datenflussdiagramm-Shapes (DFD nach Yourdon/DeMarco)"),
    "sw_dialogs": ("Dialogs", T("Dialoge", "Dialogs", "Cuadros de diálogo", "Finestre di dialogo", "Boîtes de dialogue"), 0, "SH-245 Dialoge"),
    "sw_gane_sarson": ("Data flow Gane Sarson", T("Datenfluss (Gane-Sarson)", "Data flow (Gane-Sarson)", "Flujo de datos (Gane-Sarson)",
                                                  "Flusso di dati (Gane-Sarson)", "Flux de données (Gane-Sarson)"), 4, "SH-246 Gane-Sarson"),
    "sw_memory": ("Memory objects", T("Speicherobjekte", "Memory objects", "Objetos de memoria", "Oggetti di memoria", "Objets mémoire"), 0,
                  "SH-247 Speicherobjekte"),
    "sw_structure": ("Structure chart", T("Strukturdiagramm", "Structure chart", "Diagrama de estructura", "Diagramma di struttura",
                                          "Diagramme de structure"), 0, "SH-248 Sprachebenen-Shapes (Structure Chart nach Yourdon/Constantine)"),
    "sw_controls": ("Controls", T("Steuerelemente", "Controls", "Controles", "Controlli", "Contrôles"), 0, "SH-249 Steuerelemente"),
    "sw_toolbars": ("Toolbars", T("Symbolleisten", "Toolbars", "Barras de herramientas", "Barre degli strumenti", "Barres d'outils"), 0,
                    "SH-250 Symbolleisten"),
    "sw_enterprise": ("Enterprise application", T("Unternehmensanwendung", "Enterprise application", "Aplicación empresarial",
                                                  "Applicazione aziendale", "Application d'entreprise"), 0, "SH-259 Unternehmensanwendung"),
    "sw_media": ("Software web and media icons", T("Web- und Mediensymbole (Software)", "Web and media icons (software)",
                                                   "Iconos web y multimedia (software)", "Icone web e multimediali (software)",
                                                   "Icônes web et multimédias (logiciel)"), 0, "SH-260 Web- und Mediensymbole (Software)"),
}

# folder: the modules that give it masters, in order
CONTRIB = {
    "sw_symbols": ["sw_icons"],
    "sw_com_ole": ["sw_com"],
    "sw_cursors": ["sw_icons"],
    "sw_dfd": ["sw_dfd"],
    "sw_dialogs": ["sw_ui"],
    "sw_gane_sarson": ["sw_dfd"],
    "sw_memory": ["sw_memory"],
    "sw_structure": ["sw_struct"],
    "sw_controls": ["sw_ui"],
    "sw_toolbars": ["sw_ui", "sw_icons"],
    "sw_enterprise": ["sw_enterprise"],
    "sw_media": ["sw_icons"],
}


def collect(folder):
    masters, svgs = [], {}
    for name in CONTRIB[folder]:
        mod = importlib.import_module(name)
        ms, ss = mod.masters(folder)
        masters += ms
        svgs.update(ss)
    return masters, svgs


def main():
    folders = [a for a in sys.argv[1:] if not a.startswith("-")] or list(HEADS)
    unknown = [f for f in folders if f not in HEADS]
    if unknown:
        sys.exit(f"unbekannte Ordner: {unknown} (bekannt: {', '.join(HEADS)})")
    setup()
    write_common()
    importlib.import_module("sw_icons").write_common()
    total = 0
    for folder in folders:
        key, names, quick, comment = HEADS[folder]
        masters, svgs = collect(folder)
        write_stencil(folder, {"stencil": key, "file": folder, "name": names, "category": CAT, "quick": quick, "comment": comment},
                      masters, svgs)
        total += len(masters)
        print(f"{folder}: {len(masters)} Master")
    print(f"{len(folders)} Schablonen, {total} Master")


if __name__ == "__main__":
    main()

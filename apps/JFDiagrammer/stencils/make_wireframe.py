#!/usr/bin/env python3
# make_wireframe.py -- (JD39) writes the wireframe stencils (FEATURES 4.2, Software und Datenbank ›
# Drahtmodell: SH-228 to SH-240) and the website stencils (› Webdiagramm: SH-261, SH-262) from the
# tables in wf_*.py.  Deterministic; run it after a change there and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_wireframe.py              every folder
#     python apps/JFDiagrammer/stencils/make_wireframe.py wf_icons ... only these folders
#
# Do not edit the .master, stencil.txt and .svg files of the wf_* and web_* folders by hand (their
# first line says so).  The look, the units and the mechanics: wf_common.py and stencils/README.md ›
# "Drahtmodelle und Websites (JD39)".
#
# Each module (wf_controls, wf_frames, wf_cards, wf_icons_*, wf_site) has masters(folder): the
# masters it gives a folder and their SVG files.  A folder takes the masters of the modules CONTRIB
# names, in that order; a module is imported only when one of its folders is written (a module
# half done elsewhere does not stop the others).
#
# Mobile and web stencils share masters (Visio: "wie SH-233", "gleiche Shapes wie SH-231"): the same
# function writes the same file into both folders, so the copies have the same NameU and the same
# UniqueID.

import importlib
import sys

from wf_common import T, write_stencil

WF = "wireframe"
WEB = "website"

# folder: (stencil key, names, category, quick shapes, comment)
HEADS = {
    "wf_icons": ("Wireframe UI icons", T("UI-Symbole", "UI icons", "Iconos de interfaz", "Icone di interfaccia", "Icônes d'interface"),
                 WF, 0, "SH-228 Allgemeine Symbole (Drahtmodell)"),
    "wf_pointers": ("Wireframe pointers and gestures", T("Zeiger und Gesten", "Pointers and gestures", "Punteros y gestos", "Puntatori e gesti",
                                                          "Pointeurs et gestes"), WF, 0, "SH-229 Cursor und Gesten"),
    "wf_mobile_containers": ("Wireframe mobile cards and containers", T("Mobile Karten und Container", "Mobile cards and containers",
                                                                        "Tarjetas y contenedores móviles", "Schede e contenitori mobili",
                                                                        "Cartes et conteneurs mobiles"), WF, 2, "SH-230 Mobile Karten und Container"),
    "wf_mobile_media": ("Wireframe mobile media", T("Mobile Medien", "Mobile media", "Multimedia móvil", "Contenuti multimediali mobili",
                                                    "Médias mobiles"), WF, 0, "SH-231 Mobile Medien"),
    "wf_mobile_nav": ("Wireframe mobile navigation", T("Mobile Navigation", "Mobile navigation", "Navegación móvil", "Navigazione mobile",
                                                       "Navigation mobile"), WF, 0, "SH-232 Mobile Navigation"),
    "wf_mobile_controls": ("Wireframe mobile controls", T("Mobile Steuerelemente", "Mobile controls", "Controles móviles", "Controlli mobili",
                                                          "Contrôles mobiles"), WF, 0, "SH-233 Mobile Steuerelemente"),
    "wf_mobile_text": ("Wireframe mobile text and notes", T("Mobiler Text und Anmerkungen", "Mobile text and notes", "Texto y notas móviles",
                                                            "Testo e note mobili", "Texte et notes mobiles"), WF, 0,
                       "SH-234 Mobiler Text und Anmerkungen"),
    "wf_media_icons": ("Wireframe web and media icons", T("Web- und Mediensymbole", "Web and media icons", "Iconos web y multimedia",
                                                          "Icone web e multimediali", "Icônes web et multimédias"), WF, 0,
                       "SH-235 Web- und Mediensymbole (Drahtmodell)"),
    "wf_web_nav": ("Wireframe web navigation", T("Web-Navigation", "Web navigation", "Navegación web", "Navigazione web", "Navigation web"),
                   WF, 0, "SH-236 Web-Navigation"),
    "wf_web_containers": ("Wireframe web containers", T("Webcontainer", "Web containers", "Contenedores web", "Contenitori web", "Conteneurs web"),
                          WF, 2, "SH-237 Webcontainer"),
    "wf_web_media": ("Wireframe web media", T("Webmedien", "Web media", "Multimedia web", "Contenuti multimediali web", "Médias web"),
                     WF, 0, "SH-238 Webmedien"),
    "wf_web_controls": ("Wireframe web controls", T("Websteuerelemente", "Web controls", "Controles web", "Controlli web", "Contrôles web"),
                        WF, 0, "SH-239 Websteuerelemente"),
    "wf_web_text": ("Wireframe web text and notes", T("Webtext und Anmerkungen", "Web text and notes", "Texto y notas web", "Testo e note web",
                                                      "Texte et notes web"), WF, 0, "SH-240 Webtext und -anmerkungen"),
    "web_concept": ("Conceptual web site", T("Konzeptionelle Website", "Conceptual web site", "Sitio web conceptual", "Sito web concettuale",
                                             "Site web conceptuel"), WEB, 4, "SH-261 Konzeptionelle Website-Shapes"),
    "web_sitemap": ("Site map", T("Websiteübersicht", "Site map", "Mapa del sitio", "Mappa del sito", "Plan du site"), WEB, 0,
                    "SH-262 Websiteübersicht-Shapes"),
}

# folder: the modules that give it masters, in order
CONTRIB = {
    "wf_icons": ["wf_icons_ui"],
    "wf_pointers": ["wf_icons_media"],
    "wf_mobile_containers": ["wf_frames", "wf_cards"],
    "wf_mobile_media": ["wf_frames", "wf_media"],
    "wf_mobile_nav": ["wf_controls", "wf_nav"],
    "wf_mobile_controls": ["wf_controls", "wf_controls2"],
    "wf_mobile_text": ["wf_controls", "wf_text"],
    "wf_media_icons": ["wf_icons_media"],
    "wf_web_nav": ["wf_controls", "wf_nav"],
    "wf_web_containers": ["wf_frames", "wf_cards"],
    "wf_web_media": ["wf_frames", "wf_media"],
    "wf_web_controls": ["wf_controls", "wf_controls2"],
    "wf_web_text": ["wf_controls", "wf_text"],
    "web_concept": ["wf_site"],
    "web_sitemap": ["wf_icons_site"],
}

# folder: NameU in the order of the stencil (Visio's order where it makes sense); masters not named
# follow in the order the modules give them
ORDER = {}


def collect(folder):
    """(masters, svgs) of a folder"""
    masters, svgs = [], {}
    for name in CONTRIB[folder]:
        try:
            mod = importlib.import_module(name)
        except ModuleNotFoundError as e:
            if e.name == name:
                continue
            raise
        ms, ss = mod.masters(folder)
        masters += ms
        svgs.update(ss)
    order = ORDER.get(folder)
    if order:
        rank = {nu: k for k, nu in enumerate(order)}
        masters.sort(key=lambda m: rank.get(m.name_u, len(order)))
    return masters, svgs


def main():
    folders = [a for a in sys.argv[1:] if not a.startswith("-")] or list(HEADS)
    unknown = [f for f in folders if f not in HEADS]
    if unknown:
        sys.exit(f"unbekannte Ordner: {unknown} (bekannt: {', '.join(HEADS)})")
    total = 0
    for folder in folders:
        key, names, cat, quick, comment = HEADS[folder]
        masters, svgs = collect(folder)
        write_stencil(folder, {"stencil": key, "file": folder, "name": names, "category": cat, "quick": quick, "comment": comment},
                      masters, svgs)
        total += len(masters)
        print(f"{folder}: {len(masters)} Master")
    print(f"{len(folders)} Schablonen, {total} Master")


if __name__ == "__main__":
    main()

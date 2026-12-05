#!/usr/bin/env python3
# make_wireframe.py -- (JD39) writes the wireframe stencils (FEATURES 4.2, Software und Datenbank ›
# Drahtmodell: SH-228 to SH-240) and the website stencils (› Webdiagramm: SH-261, SH-262) from the
# tables in wf_*.py.  Deterministic; run it after a change there and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_wireframe.py
#
# Do not edit the .master, stencil.txt and .svg files of the wf_* and web_* folders by hand (their
# first line says so).  The look, the units and the mechanics: wf_common.py and stencils/README.md ›
# "Drahtmodelle und Websites (JD39)".
#
# Mobile and web stencils share masters (Visio: "wie SH-233", "gleiche Shapes wie SH-231"): the same
# function writes the same file into both folders, so the copies have the same NameU and the same
# UniqueID.

import sys

import wf_common
from wf_common import T, write_stencil
import wf_icons as icons
import wf_controls as c
import wf_frames as f
import wf_site as s

CATEGORY_WF = "software"
CATEGORY_WEB = "software"


def stencils():
    """(folder, head, masters, svgs) of every stencil"""
    out = []

    def add(folder, key, names, cat, masters, svgs=None, quick=0, comment=""):
        out.append((folder, {"stencil": key, "file": folder, "name": names, "category": cat, "quick": quick, "comment": comment},
                    masters, svgs or {}))

    ui, ui_svg = icons.icons("ui", icons.UI)
    add("wf_icons", "Wireframe UI icons", T("UI-Symbole", "UI icons", "Iconos de interfaz", "Icone di interfaccia", "Icônes d'interface"),
        CATEGORY_WF, ui, ui_svg, comment="SH-228 Allgemeine Symbole (Drahtmodell)")
    pt, pt_svg = icons.icons("pointer", icons.POINTERS)
    ge, ge_svg = icons.icons("gesture", icons.GESTURES)
    add("wf_pointers", "Wireframe pointers and gestures", T("Zeiger und Gesten", "Pointers and gestures", "Punteros y gestos",
                                                            "Puntatori e gesti", "Pointeurs et gestes"),
        CATEGORY_WF, pt + ge, {**pt_svg, **ge_svg}, comment="SH-229 Cursor und Gesten")
    add("wf_mobile_containers", "Wireframe mobile cards and containers",
        T("Mobile Karten und Container", "Mobile cards and containers", "Tarjetas y contenedores móviles", "Schede e contenitori mobili",
          "Cartes et conteneurs mobiles"), CATEGORY_WF,
        [f.mobile_screen(), f.wf_container(), f.list_item_icon(), f.card_image_text()], quick=2, comment="SH-230 Mobile Karten und Container")
    add("wf_mobile_media", "Wireframe mobile media", T("Mobile Medien", "Mobile media", "Multimedia móvil", "Contenuti multimediali mobili",
                                                       "Médias mobiles"), CATEGORY_WF,
        [f.image(), f.carousel(), f.video_player(), f.mobile_phone()], comment="SH-231 Mobile Medien")
    add("wf_mobile_nav", "Wireframe mobile navigation", T("Mobile Navigation", "Mobile navigation", "Navegación móvil", "Navigazione mobile",
                                                          "Navigation mobile"), CATEGORY_WF,
        [c.nav_top(), c.nav_bottom(), c.status_bar(), c.tabs(), c.pagination()], comment="SH-232 Mobile Navigation")
    controls = lambda: [c.button(), c.checkbox(), c.radio_group(), c.toggle(), c.slider(), c.combo_box(), c.search_bar()]
    texts = lambda: [c.title(), c.paragraph(), c.text_field(), c.form_input(), c.text_link(), c.logo(), c.rating()]
    add("wf_mobile_controls", "Wireframe mobile controls", T("Mobile Steuerelemente", "Mobile controls", "Controles móviles", "Controlli mobili",
                                                             "Contrôles mobiles"), CATEGORY_WF, controls(), comment="SH-233 Mobile Steuerelemente")
    add("wf_mobile_text", "Wireframe mobile text and notes", T("Mobiler Text und Anmerkungen", "Mobile text and notes", "Texto y notas móviles",
                                                               "Testo e note mobili", "Texte et notes mobiles"), CATEGORY_WF, texts(),
        comment="SH-234 Mobiler Text und Anmerkungen")
    me, me_svg = icons.icons("ui", icons.MEDIA)
    add("wf_media_icons", "Wireframe web and media icons", T("Web- und Mediensymbole", "Web and media icons", "Iconos web y multimedia",
                                                             "Icone web e multimediali", "Icônes web et multimédias"), CATEGORY_WF, me, me_svg,
        comment="SH-235 Web- und Mediensymbole (Drahtmodell)")
    add("wf_web_nav", "Wireframe web navigation", T("Web-Navigation", "Web navigation", "Navegación web", "Navigazione web", "Navigation web"),
        CATEGORY_WF, [c.nav_horizontal(), c.nav_vertical(), c.breadcrumb(), c.tabs(), c.pagination()], comment="SH-236 Web-Navigation")
    add("wf_web_containers", "Wireframe web containers", T("Webcontainer", "Web containers", "Contenedores web", "Contenitori web",
                                                           "Conteneurs web"), CATEGORY_WF,
        [f.browser(), f.wf_container(), f.window(), f.dialog(), f.footer(), f.video_player()], quick=2, comment="SH-237 Webcontainer")
    add("wf_web_media", "Wireframe web media", T("Webmedien", "Web media", "Multimedia web", "Contenuti multimediali web", "Médias web"),
        CATEGORY_WF, [f.image(), f.carousel(), f.video_player()], comment="SH-238 Webmedien")
    add("wf_web_controls", "Wireframe web controls", T("Websteuerelemente", "Web controls", "Controles web", "Controlli web", "Contrôles web"),
        CATEGORY_WF, controls(), comment="SH-239 Websteuerelemente")
    add("wf_web_text", "Wireframe web text and notes", T("Webtext und Anmerkungen", "Web text and notes", "Texto y notas web", "Testo e note web",
                                                         "Texte et notes web"), CATEGORY_WF, texts(), comment="SH-240 Webtext und -anmerkungen")
    add("web_concept", "Conceptual web site", T("Konzeptionelle Website", "Conceptual web site", "Sitio web conceptual", "Sito web concettuale",
                                                "Site web conceptuel"), CATEGORY_WEB,
        [s.home_page(), s.web_page(), s.page_group(), s.form_page(), s.flow_one_way(), s.flow_two_way()], quick=4,
        comment="SH-261 Konzeptionelle Website-Shapes")
    sm, sm_svg = icons.icons("sitemap", icons.SITEMAP)
    add("web_sitemap", "Site map", T("Websiteübersicht", "Site map", "Mapa del sitio", "Mappa del sito", "Plan du site"), CATEGORY_WEB, sm, sm_svg,
        comment="SH-262 Websiteübersicht-Shapes")
    return out


def probe_clean():
    """(probe only, until the look is decided) a few masters in the clean look, NameU with "(clean)" """
    wf_common.SKETCH = False
    ms = [c.button(), c.checkbox(), c.text_field(), c.tabs(), c.nav_horizontal(), f.card_image_text()]
    for m in ms:
        m.name_u += " (clean)"
        m.file += "_clean"
    wf_common.SKETCH = True
    return ("wf_probe_clean", {"stencil": "Wireframe probe clean", "file": "wf_probe_clean",
                               "name": T("Probe klar", "Probe clean", "Prueba limpia", "Prova pulita", "Essai net"), "category": CATEGORY_WF,
                               "comment": "nur für das Probeblatt JD39: dieselben Master im klaren Look"}, ms, {})


def main():
    out = stencils()
    if "--probe" in sys.argv:
        out.append(probe_clean())
    for folder, head, masters, svgs in out:
        write_stencil(folder, head, masters, svgs)
    print(f"{len(out)} stencils, {sum(len(m) for _, _, m, _ in out)} masters")


if __name__ == "__main__":
    main()

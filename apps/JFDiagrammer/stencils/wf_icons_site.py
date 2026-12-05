#!/usr/bin/env python3
# wf_icons_site.py -- (JD39) the content types of a site map (SH-262 Websiteübersicht-Shapes).  Own drawings of commonly used motifs, nothing from Visio's stencils;
# the grid, the strokes and the helpers: wf_icons.py.  Used by make_wireframe.py (masters(folder)).

from wf_common import T
from wf_icons import svg, g, path, circ, gear, hand, page, icons, STROKE, FILL, OUTLINE, NOFILL, HAND, HAND_LINES

SITEMAP = [
    ("html", "HTML page", T("HTML-Seite", "HTML page", "Página HTML", "Pagina HTML", "Page HTML"),
     T("HTML, Webseite, Seite, Hypertext", "HTML, web page, page, hypertext", "HTML, página web, hipertexto", "HTML, pagina web, ipertesto",
       "HTML, page web, hypertexte"),
     svg(g(page() + path("M10.5 12 L8.5 14.5 L10.5 17 M14.5 12 L16.5 14.5 L14.5 17")))),
    ("bitmap", "Bitmap graphic", T("Rastergrafik", "Bitmap graphic", "Gráfico de mapa de bits", "Grafica bitmap", "Image matricielle"),
     T("Rastergrafik, Bild, Foto, Bitmap, PNG, JPEG", "bitmap, image, photo, raster, PNG, JPEG", "mapa de bits, imagen, foto, PNG, JPEG",
       "bitmap, immagine, foto, raster, PNG, JPEG", "image matricielle, image, photo, bitmap, PNG, JPEG"),
     svg(g(page() + path("M8 11 H17 V19 H8 Z") + path("M8.5 18 L11.5 14.5 L13.5 16.5 L15 15 L16.5 16.5")) + circ(14.8, 12.8, 0.9, FILL))),
    ("stylesheet", "Style sheet", T("Stylesheet", "Style sheet", "Hoja de estilos", "Foglio di stile", "Feuille de style"),
     T("Stylesheet, CSS, Stilvorlage, Gestaltung", "style sheet, CSS, styles, layout", "hoja de estilos, CSS, estilos", "foglio di stile, CSS, stili",
       "feuille de style, CSS, styles"),
     svg(g(page() + path("M10.5 11 C9.3 11 9.3 11.8 9.3 12.8 V13.6 C9.3 14.2 8.9 14.6 8.2 14.6 C8.9 14.6 9.3 15 9.3 15.6 V16.4 C9.3 17.4 9.3 18.2 10.5 18.2")
                    + path("M14.5 11 C15.7 11 15.7 11.8 15.7 12.8 V13.6 C15.7 14.2 16.1 14.6 16.8 14.6 C16.1 14.6 15.7 15 15.7 15.6 V16.4 C15.7 17.4 15.7 18.2 14.5 18.2")))),
    ("database", "Database", T("Datenbank", "Database", "Base de datos", "Database", "Base de données"),
     T("Datenbank, Daten, Speicher, SQL", "database, data, storage, SQL", "base de datos, datos, almacenamiento, SQL", "database, dati, archivio, SQL",
       "base de données, données, stockage, SQL"),
     svg(g(path("M5 6 C5 4.3 8.1 3 12 3 C15.9 3 19 4.3 19 6 C19 7.7 15.9 9 12 9 C8.1 9 5 7.7 5 6 Z")
           + path("M5 6 V18 C5 19.7 8.1 21 12 21 C15.9 21 19 19.7 19 18 V6") + path("M5 12 C5 13.7 8.1 15 12 15 C15.9 15 19 13.7 19 12")))),
    ("website", "Web site", T("Website", "Web site", "Sitio web", "Sito web", "Site web"),
     T("Website, Webauftritt, Internet, Globus, Domäne", "web site, internet, globe, domain", "sitio web, internet, globo, dominio",
       "sito web, internet, globo, dominio", "site web, internet, globe, domaine"),
     svg(g(circ(12, 12, 9) + path("M12 3 C8.5 6 8.5 18 12 21 C15.5 18 15.5 6 12 3 Z") + path("M3.5 9 H20.5 M3.5 15 H20.5")))),
    ("site_search", "Search page", T("Suche", "Search", "Búsqueda", "Ricerca", "Recherche"),
     T("Suche, Suchseite, Suchmaschine, finden", "search, search page, search engine, find", "búsqueda, buscador, encontrar",
       "ricerca, motore di ricerca, trovare", "recherche, moteur de recherche, trouver"),
     svg(g(circ(10.5, 10.5, 6.5) + path("M15.3 15.3 L20.5 20.5")))),
]


def masters(folder):
    if folder == "web_sitemap":
        return icons("sitemap", SITEMAP)
    return [], {}

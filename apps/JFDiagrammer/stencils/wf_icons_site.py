#!/usr/bin/env python3
# wf_icons_site.py -- (JD39) the content types of a site map (SH-262 Websiteübersicht-Shapes).  Own drawings of commonly used motifs, nothing from Visio's stencils;
# the grid, the strokes and the helpers: wf_icons.py.  Used by make_wireframe.py (masters(folder)).
#
# Rows: (file, NameU, names, keywords, svg, Visio's German name, motif in German for the comment).
#
# Family "sitemap": 48 x 48 px (9,6 mm), the name or the address below.  24 grid, 2 units margin,
# strokes 1,5 with round caps (STROKE), small parts filled (FILL, SOLID: filled and rounded by the
# same stroke), white parts with the line grey (WHITE_FILL) where a figure covers another.
#
# - Files are a page with a folded corner (page() of wf_icons) and a sign of their kind on it, drawn
#   in the middle of the page (about x 8..17, y 10..19.5):  HTML „</>“, style sheet „{ }“, text
#   lines, ¶ for a document, a grid for a spreadsheet, a screen on a stand for a presentation, bars
#   of a Gantt chart for a project, two nodes and a line for a diagram, a headline and two columns
#   for a publication, „<x>“ for XML, a zipper for an archive, a gear for a program, a „J“ for Java
#   (no cup, no logo), a note, a play triangle and both for audio, video and multimedia, a picture
#   with a pointer for an image map, an S curve between two nodes for a vector graphic, „?“ for an
#   unknown type, the feed waves for a feed, a house for the start page, a bent arrow for a
#   redirect, code lines with a screen or a server in front of a smaller page for the two scripts.
# - Services and protocols have shapes of their own: globe (web site), cylinder (database), magnifier
#   (search), cloud with a gear (web service), folder with two arrows (FTP), envelope (e-mail), two
#   speech bubbles (newsgroup), terminal with a prompt (Telnet), „?://“ (unknown protocol), puzzle
#   piece (plug-in), folder (directory), rack of three units (server), the arrow out of a box
#   (external link), a broken chain link (broken link), an arrow-shaped tag (off-page reference).
# - The marker (Visio: „Goldener Kreis“, „Lilafarbene Raute“, „Blaues Dreiecke“, „Grünes Quadrat“;
#   the German „Blaues Dreiecke“ is a typo, FEATURES 4.13): one master with the form in the shortcut
#   menu (circle, diamond, triangle, square; triangle by default), grey instead of the four colours.
#   Its own geometry (not SVG), so the form can switch (NoShow).

import math

from wf_common import (T, P, px, n, LANGS, W, H, sec, poly, circle, tri, prop_list, act_list, category, INK, LINE, MID)
from wf_icons import svg, g, path, circ, page, icon_master, FAMILY, FILL, OUTLINE

SOLID = 'fill="#595959" stroke="#595959" stroke-width="1.5" stroke-linecap="round"'      # filled, rounded by the stroke
WHITE_FILL = 'fill="#FFFFFF" stroke="#595959" stroke-width="1.5" stroke-linecap="round"'  # covers what lies under it


# ------------------------------------------------------------------------------- drawing helpers

def f(v):
    """a coordinate: at most two decimals, no trailing zeros"""
    s = f"{v:.2f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def pts(points, close=True):
    """a polyline or polygon as path data"""
    d = "M" + " L".join(f"{f(x)} {f(y)}" for x, y in points)
    return d + (" Z" if close else "")


def rr(x, y, w, h, r, attrs=None):
    """a rounded rectangle"""
    return path(f"M{f(x + r)} {f(y)} H{f(x + w - r)} A{f(r)} {f(r)} 0 0 1 {f(x + w)} {f(y + r)} V{f(y + h - r)} "
                f"A{f(r)} {f(r)} 0 0 1 {f(x + w - r)} {f(y + h)} H{f(x + r)} A{f(r)} {f(r)} 0 0 1 {f(x)} {f(y + h - r)} "
                f"V{f(y + r)} A{f(r)} {f(r)} 0 0 1 {f(x + r)} {f(y)} Z", attrs)


def head(x, y, dx, dy, ln=2.6, w=2.6):
    """an open arrowhead at (x, y) pointing along (dx, dy): length ln, half width w (path data)"""
    k = math.hypot(dx, dy)
    ux, uy = dx / k, dy / k
    bx, by = x - ux * ln, y - uy * ln
    return f"M{f(bx - uy * w)} {f(by + ux * w)} L{f(x)} {f(y)} L{f(bx + uy * w)} {f(by - ux * w)}"


def on_page(sign, extra=""):
    """the page with a sign in STROKE on it; extra (filled parts) after it"""
    return svg(g(page() + sign) + extra)


def small_page():
    """a smaller page in the upper left (the scripts: something beside it at the lower right)"""
    return path("M3.5 2 H10.5 L14 5.5 V17 H3.5 Z") + path("M10.5 2 V5.5 H14")


# the pointer of the image map: the arrow pointer of wf_icons_media (POINTERS) at half size, its tip at (13.5, 13)
_ARROW = [(6, 3), (6, 18.5), (9.8, 15), (12.4, 21), (15, 19.9), (12.4, 14), (17.5, 14)]
POINTER = path(pts([(13.5 + 0.5 * (x - 6), 13 + 0.5 * (y - 3)) for x, y in _ARROW]), OUTLINE)

# a cloud on the 24 grid: a flat bottom and three lobes
CLOUD = "M6 18.5 H18 A3.5 3.5 0 0 0 18.6 11.55 A5.5 5.5 0 0 0 8 11 A4 4 0 0 0 6 18.5 Z"

# a folder: the tab on the left
FOLDER = "M3 5 H9 L11 7.5 H21 V19.5 H3 Z"


def zipper():
    """the teeth of a zipper down the middle of the page and its slider"""
    teeth = []
    for k in range(6):
        y = 2 + 1.5 * k
        x0 = 11.1 if k % 2 == 0 else 12.5
        teeth.append(f"M{f(x0)} {f(y)} H{f(x0 + 1.4)} V{f(y + 1.5)} H{f(x0)} Z")
    return path(" ".join(teeth), FILL) + g(rr(10.7, 11.5, 3.6, 5.5, 0.8) + path("M12.5 13.5 V15"))


def solid_gear(cx, cy, ro, ri, teeth, rh):
    """a filled gear: teeth between radii ri and ro, a hole of radius rh (wound the other way, so the
    hole stays open under the non-zero rule as under Visio's even-odd rule)"""
    pts_ = []
    for k in range(teeth):
        a0 = 2 * math.pi * k / teeth
        da = 2 * math.pi / teeth
        for fr, r in ((0.0, ri), (0.12, ro), (0.38, ro), (0.5, ri)):
            a = a0 + fr * da
            pts_.append((cx + r * math.cos(a), cy + r * math.sin(a)))
    d = pts(pts_)
    d += f" M{f(cx + rh)} {f(cy)} A{f(rh)} {f(rh)} 0 0 0 {f(cx - rh)} {f(cy)} A{f(rh)} {f(rh)} 0 0 0 {f(cx + rh)} {f(cy)} Z"
    return path(d, FILL)


def chain_half(side):
    """half a chain link (side -1: the left half, 1: the right half), lying flat, around (12, 12)"""
    if side < 0:
        return "M10 9.5 H7 A2.5 2.5 0 0 0 7 14.5 H10"
    return "M14 9.5 H17 A2.5 2.5 0 0 1 17 14.5 H14"


def rotated(body, deg):
    return f'<g transform="rotate({deg} 12 12)">\n{body}\n</g>'


def note(x, y, s=1.0):
    """an eighth note: its head at (x, y), the stem up, s its size"""
    hx = x + 1.8 * s
    return (path(f"M{f(hx)} {f(y)} V{f(y - 7 * s)} C{f(hx + 0.5 * s)} {f(y - 5 * s)} {f(hx + 2.5 * s)} {f(y - 5 * s)} {f(hx + 2.5 * s)} {f(y - 3 * s)}"),
            circ(f(x), f(y), f(1.9 * s), FILL))


AUDIO_STEM, AUDIO_HEAD = note(12.7, 17.6)
MM_STEM, MM_HEAD = note(14.2, 18.8, 0.75)


# ------------------------------------------------------------------------------- the table

SITEMAP = [
    ("html", "HTML page", T("HTML-Seite", "HTML page", "Página HTML", "Pagina HTML", "Page HTML"),
     T("HTML, Webseite, Seite, Hypertext", "HTML, web page, page, hypertext", "HTML, página web, página, hipertexto", "HTML, pagina web, pagina, ipertesto",
       "HTML, page web, page, hypertexte"),
     on_page(path("M10.3 11.8 L8 14.6 L10.3 17.4 M14.7 11.8 L17 14.6 L14.7 17.4 M13.3 11.3 L11.7 17.9")),
     "HTML", "Blatt mit spitzen Klammern und Schrägstrich"),
    ("bitmap", "Bitmap graphic", T("Rastergrafik", "Bitmap graphic", "Gráfico de mapa de bits", "Grafica bitmap", "Image matricielle"),
     T("Rastergrafik, Bild, Foto, Bitmap, PNG, JPEG", "bitmap, image, photo, raster, PNG, JPEG", "mapa de bits, imagen, foto, PNG, JPEG",
       "bitmap, immagine, foto, raster, PNG, JPEG", "image matricielle, image, photo, bitmap, PNG, JPEG"),
     on_page(path("M8 11 H17 V19 H8 Z") + path("M8.5 18 L11.5 14.5 L13.5 16.5 L15 15 L16.5 16.5"), circ(14.8, 12.8, 0.9, FILL)),
     "Grafik (Bitmap)", "Blatt mit einem Bild (Berge und Sonne)"),
    ("vector_graphic", "Vector graphic", T("Vektorgrafik", "Vector graphic", "Gráfico vectorial", "Grafica vettoriale", "Image vectorielle"),
     T("Vektorgrafik, Zeichnung, SVG, Kurve, Pfad", "vector graphic, drawing, SVG, curve, path", "gráfico vectorial, dibujo, SVG, curva, trazado",
       "grafica vettoriale, disegno, SVG, curva, tracciato", "image vectorielle, dessin, SVG, courbe, tracé"),
     on_page(path("M8.5 18.5 C8.5 12.5 16.5 16.5 16.5 10.5"), path("M7.3 17.3 H9.7 V19.7 H7.3 Z M15.3 9.3 H17.7 V11.7 H15.3 Z", FILL)),
     "Grafik (Vektor)", "Blatt mit einer geschwungenen Kurve zwischen zwei Knoten"),
    ("text_file", "Text file", T("Textdatei", "Text file", "Archivo de texto", "File di testo", "Fichier texte"),
     T("Textdatei, Text, TXT, reiner Text, Zeilen", "text file, text, TXT, plain text, lines", "archivo de texto, texto, TXT, texto sin formato",
       "file di testo, testo, TXT, testo semplice", "fichier texte, texte, TXT, texte brut"),
     on_page(path("M8.5 10.5 H16.5 M8.5 13.5 H16.5 M8.5 16.5 H16.5 M8.5 19.5 H13")),
     "Text", "Blatt mit vier Textzeilen"),
    ("stylesheet", "Style sheet", T("Stylesheet", "Style sheet", "Hoja de estilos", "Foglio di stile", "Feuille de style"),
     T("Stylesheet, CSS, Stilvorlage, Gestaltung", "style sheet, CSS, styles, layout", "hoja de estilos, CSS, estilos, diseño", "foglio di stile, CSS, stili, layout",
       "feuille de style, CSS, styles, mise en forme"),
     on_page(path("M10.5 11 C9.3 11 9.3 11.8 9.3 12.8 V13.6 C9.3 14.2 8.9 14.6 8.2 14.6 C8.9 14.6 9.3 15 9.3 15.6 V16.4 C9.3 17.4 9.3 18.2 10.5 18.2")
             + path("M14.5 11 C15.7 11 15.7 11.8 15.7 12.8 V13.6 C15.7 14.2 16.1 14.6 16.8 14.6 C16.1 14.6 15.7 15 15.7 15.6 V16.4 C15.7 17.4 15.7 18.2 14.5 18.2")),
     "Stylesheet", "Blatt mit geschweiften Klammern"),
    ("script_client", "Client script", T("Skript (Client)", "Client script", "Script de cliente", "Script client", "Script client"),
     T("Skript, Client, Browser, JavaScript, clientseitig", "script, client, browser, JavaScript, client-side", "script, cliente, navegador, JavaScript",
       "script, client, browser, JavaScript, lato client", "script, client, navigateur, JavaScript, côté client"),
     svg(g(small_page() + path("M5.5 8 H9.5 M7 10.5 H11 M7 13 H10")) + path("M12.5 12.5 H21.5 V18.5 H12.5 Z", WHITE_FILL)
         + g(path("M17 18.5 V21 M14.5 21 H19.5"))),
     "Skript (Client)", "kleines Blatt mit Codezeilen, davor ein Bildschirm"),
    ("script_server", "Server script", T("Skript (Server)", "Server script", "Script de servidor", "Script server", "Script serveur"),
     T("Skript, Server, serverseitig, PHP, Backend", "script, server, server-side, PHP, back end", "script, servidor, lado del servidor, PHP",
       "script, server, lato server, PHP, back-end", "script, serveur, côté serveur, PHP, back-end"),
     svg(g(small_page() + path("M5.5 8 H9.5 M7 10.5 H11 M7 13 H10")) + path("M13.5 10.5 H21 V21.5 H13.5 Z", WHITE_FILL)
         + g(path("M13.5 14.17 H21 M13.5 17.83 H21")) + path("M18.2 11.4 H19.6 V13.2 H18.2 Z M18.2 15.1 H19.6 V16.9 H18.2 Z M18.2 18.8 H19.6 V20.6 H18.2 Z", FILL)),
     "Skript (Server)", "kleines Blatt mit Codezeilen, davor ein Server"),
    ("web_service", "Web service", T("Webdienst", "Web service", "Servicio web", "Servizio web", "Service web"),
     T("Webdienst, Dienst, API, Schnittstelle, REST, SOAP", "web service, service, API, interface, REST, SOAP", "servicio web, servicio, API, interfaz, REST",
       "servizio web, servizio, API, interfaccia, REST", "service web, service, API, interface, REST"),
     svg(g(path(CLOUD)) + solid_gear(12.3, 14.2, 3.8, 2.7, 8, 1.2)),
     "Webdienste", "Wolke mit einem Zahnrad"),
    ("java", "Java program", T("Java-Programm", "Java program", "Programa Java", "Programma Java", "Programme Java"),
     T("Java, Applet, Programm, JAR, Klasse", "Java, applet, program, JAR, class", "Java, applet, programa, JAR, clase", "Java, applet, programma, JAR, classe",
       "Java, applet, programme, JAR, classe"),
     on_page(path("M10.5 10.8 H16 M14.5 10.8 V16.3 C14.5 19.3 10.3 19.6 9.3 17")),
     "Java", "Blatt mit dem Buchstaben J (kein Becher, kein Logo)"),
    ("audio_file", "Audio file", T("Audiodatei", "Audio file", "Archivo de audio", "File audio", "Fichier audio"),
     T("Audio, Ton, Musik, MP3, Klang", "audio, sound, music, MP3, recording", "audio, sonido, música, MP3", "audio, suono, musica, MP3",
       "audio, son, musique, MP3"),
     on_page(AUDIO_STEM, AUDIO_HEAD),
     "Audio", "Blatt mit einer Achtelnote"),
    ("video_file", "Video file", T("Videodatei", "Video file", "Archivo de vídeo", "File video", "Fichier vidéo"),
     T("Video, Film, Clip, MP4, abspielen", "video, movie, clip, MP4, play", "vídeo, película, clip, MP4", "video, filmato, clip, MP4",
       "vidéo, film, clip, MP4"),
     on_page("", path("M10.5 11.3 V18.3 L16.3 14.8 Z", SOLID)),
     "Video", "Blatt mit einem Wiedergabe-Dreieck"),
    ("multimedia", "Multimedia file", T("Multimedia", "Multimedia", "Multimedia", "Multimedia", "Multimédia"),
     T("Multimedia, Medien, Ton und Bild, Animation, Flash", "multimedia, media, sound and video, animation", "multimedia, medios, sonido e imagen, animación",
       "multimedia, media, audio e video, animazione", "multimédia, médias, son et image, animation"),
     on_page(MM_STEM, path("M8.6 10.5 V15.3 L12.6 12.9 Z", SOLID) + MM_HEAD),
     "Multimedia", "Blatt mit Wiedergabe-Dreieck und Note"),
    ("image_map", "Image map", T("Imagemap", "Image map", "Mapa de imagen", "Mappa immagine", "Image réactive"),
     T("Imagemap, verweissensitive Grafik, Klickbereiche, Bild, Hotspot", "image map, clickable image, hotspots, picture, areas",
       "mapa de imagen, imagen con zonas, zonas activas, imagen", "mappa immagine, immagine cliccabile, aree attive, immagine",
       "image réactive, zones cliquables, carte image, image"),
     on_page(path("M8 10.5 H17 V17.5 H8 Z") + path("M8.5 16.8 L11 13.8 L13 15.8"), POINTER),
     "Imagemap", "Blatt mit einem Bild und einem Mauszeiger darauf"),
    ("plug_in", "Plug-in", T("Plug-in", "Plug-in", "Complemento", "Plug-in", "Module d'extension"),
     T("Plug-in, Erweiterung, Browser-Erweiterung, Add-on, Puzzleteil", "plug-in, extension, browser extension, add-on, puzzle piece",
       "complemento, extensión, plug-in, add-on", "plug-in, estensione, componente aggiuntivo, add-on", "module d'extension, extension, plug-in, module"),
     svg(g(path("M4 8 H8 A2.4 2.4 0 1 1 12 8 H16 V12 A2.4 2.4 0 1 1 16 16 V20 H4 Z"))),
     "Plug-In", "Puzzleteil"),
    ("xml_file", "XML file", T("XML-Datei", "XML file", "Archivo XML", "File XML", "Fichier XML"),
     T("XML, Daten, Struktur, Baum, Auszeichnung", "XML, data, structure, tree, markup", "XML, datos, estructura, árbol", "XML, dati, struttura, albero",
       "XML, données, structure, arbre"),
     on_page(path("M10 11.8 L7.7 14.6 L10 17.4 M15 11.8 L17.3 14.6 L15 17.4 M11.4 12.6 L13.6 16.6 M13.6 12.6 L11.4 16.6")),
     "XML", "Blatt mit spitzen Klammern um ein x"),
    ("archive", "Archive file", T("Archiv", "Archive", "Archivo comprimido", "Archivio compresso", "Archive"),
     T("Archiv, ZIP, gepackt, komprimiert, Reißverschluss", "archive, ZIP, compressed, packed, zipper", "archivo comprimido, ZIP, comprimido, empaquetado",
       "archivio compresso, ZIP, compresso, pacchetto", "archive, ZIP, compressé, fichier zip"),
     svg(g(page()) + zipper()),
     "Archiv", "Blatt mit einem Reißverschluss"),
    ("program", "Program file", T("Programm", "Program", "Programa", "Programma", "Programme"),
     T("Programm, Anwendung, ausführbar, EXE, Installation", "program, application, executable, EXE, setup", "programa, aplicación, ejecutable, EXE",
       "programma, applicazione, eseguibile, EXE", "programme, application, exécutable, EXE"),
     on_page("", solid_gear(12.5, 15, 4.6, 3.3, 8, 1.5)),
     "Programm", "Blatt mit einem Zahnrad"),
    ("generic_file", "Generic file", T("Unbekannter Dateityp", "Unknown file type", "Tipo de archivo desconocido", "Tipo di file sconosciuto",
                                       "Type de fichier inconnu"),
     T("unbekannt, generisch, Datei, sonstige, Dateityp", "unknown, generic, file, other, file type", "desconocido, genérico, archivo, otro",
       "sconosciuto, generico, file, altro", "inconnu, générique, fichier, autre"),
     on_page(path("M10 12.6 C10 10.9 11.2 10.1 12.5 10.1 C13.9 10.1 15 11.1 15 12.5 C15 14.5 12.5 14.5 12.5 16.6"), circ(12.5, 19.1, 1.1, FILL)),
     "Generisch", "Blatt mit einem Fragezeichen"),
    ("document_file", "Document file", T("Dokument", "Document", "Documento", "Documento", "Document"),
     T("Dokument, Textverarbeitung, Brief, Bericht, PDF", "document, word processing, letter, report, PDF", "documento, procesador de textos, carta, informe",
       "documento, elaborazione testi, lettera, relazione", "document, traitement de texte, lettre, rapport"),
     on_page(path("M12.3 10.5 V19.5 M15.3 10.5 V19.5 M12.3 10.5 H16.5"), path("M12.3 10.5 V15.5 C10.1 15.5 8.6 14.5 8.6 13 C8.6 11.5 10.1 10.5 12.3 10.5 Z", SOLID)),
     "Dokument", "Blatt mit einer Absatzmarke (¶)"),
    ("spreadsheet_file", "Spreadsheet file", T("Kalkulationstabelle", "Spreadsheet", "Hoja de cálculo", "Foglio di calcolo", "Feuille de calcul"),
     T("Tabelle, Tabellenkalkulation, Kalkulation, Zellen, Zahlen", "spreadsheet, table, worksheet, cells, figures", "hoja de cálculo, tabla, celdas, cifras",
       "foglio di calcolo, tabella, celle, cifre", "feuille de calcul, tableau, cellules, chiffres"),
     on_page(path("M8 10.5 H17 V19.5 H8 Z M8 13.5 H17 M8 16.5 H17 M11.5 10.5 V19.5")),
     "Tabelle", "Blatt mit einem Raster aus Zellen"),
    ("presentation_file", "Presentation file", T("Präsentation", "Presentation", "Presentación", "Presentazione", "Présentation"),
     T("Präsentation, Folien, Vortrag, Bildschirmpräsentation", "presentation, slides, slide show, talk", "presentación, diapositivas, charla, proyección",
       "presentazione, diapositive, relazione, proiezione", "présentation, diapositives, diaporama, exposé"),
     on_page(path("M8 10 H17 V16 H8 Z M12.5 16 V19.8 M10.3 20 L12.5 18 L14.7 20")),
     "Präsentation", "Blatt mit einer Leinwand auf einem Ständer"),
    ("project_file", "Project file", T("Projektplan", "Project plan", "Plan de proyecto", "Piano di progetto", "Plan de projet"),
     T("Projekt, Projektplan, Gantt, Zeitplan, Vorgänge", "project, project plan, Gantt, schedule, tasks", "proyecto, plan de proyecto, Gantt, calendario",
       "progetto, piano di progetto, Gantt, pianificazione", "projet, plan de projet, Gantt, planning"),
     on_page("", path("M8 9.6 H13 V11.8 H8 Z M10.5 13.4 H15.5 V15.6 H10.5 Z M13 17.2 H17 V19.4 H13 Z", FILL)),
     "Projekt", "Blatt mit den versetzten Balken eines Gantt-Diagramms"),
    ("diagram_file", "Diagram file", T("Diagramm", "Diagram", "Diagrama", "Diagramma", "Diagramme"),
     T("Diagramm, Zeichnung, Flussdiagramm, Plan, Schema", "diagram, drawing, flowchart, chart, schema", "diagrama, dibujo, diagrama de flujo, esquema",
       "diagramma, disegno, diagramma di flusso, schema", "diagramme, dessin, organigramme, schéma"),
     on_page(path("M8 10 H11.5 V13.5 H8 Z M11.5 11.75 H15 V15.5") + circ(15, 17.4, 1.9)),
     "Diagramm", "Blatt mit zwei verbundenen Knoten"),
    ("publication_file", "Publication file", T("Publikation", "Publication", "Publicación", "Pubblicazione", "Publication"),
     T("Publikation, Desktop-Publishing, Broschüre, Layout, Flyer", "publication, desktop publishing, brochure, layout, flyer",
       "publicación, autoedición, folleto, maquetación", "pubblicazione, desktop publishing, brochure, impaginazione",
       "publication, PAO, brochure, mise en page"),
     on_page(path("M8.5 14 H10.8 M8.5 16.5 H10.8 M8.5 19 H10.8 M14.2 14 H16.5 M14.2 16.5 H16.5 M14.2 19 H16.5"),
             path("M7.8 9.6 H17.2 V11.6 H7.8 Z", FILL)),
     "Publikation", "Blatt mit Überschrift und zwei Spalten"),
    ("website", "Web site", T("Website", "Web site", "Sitio web", "Sito web", "Site web"),
     T("Website, Webauftritt, Internet, Globus, Domäne", "web site, internet, globe, domain", "sitio web, internet, globo, dominio",
       "sito web, internet, globo, dominio", "site web, internet, globe, domaine"),
     svg(g(circ(12, 12, 9) + path("M12 3 C8.5 6 8.5 18 12 21 C15.5 18 15.5 6 12 3 Z") + path("M3.5 9 H20.5 M3.5 15 H20.5"))),
     "Website", "Globus"),
    ("database", "Database", T("Datenbank", "Database", "Base de datos", "Database", "Base de données"),
     T("Datenbank, Daten, Speicher, SQL", "database, data, storage, SQL", "base de datos, datos, almacenamiento, SQL", "database, dati, archivio, SQL",
       "base de données, données, stockage, SQL"),
     svg(g(path("M5 6 C5 4.3 8.1 3 12 3 C15.9 3 19 4.3 19 6 C19 7.7 15.9 9 12 9 C8.1 9 5 7.7 5 6 Z")
           + path("M5 6 V18 C5 19.7 8.1 21 12 21 C15.9 21 19 19.7 19 18 V6") + path("M5 12 C5 13.7 8.1 15 12 15 C15.9 15 19 13.7 19 12"))),
     "Datenbank", "Zylinder"),
    ("file", "File", T("Datei", "File", "Archivo", "File", "Fichier"),
     T("Datei, Blatt, Download, Dateilink", "file, page, download, file link", "archivo, hoja, descarga, enlace a archivo", "file, foglio, download, link a file",
       "fichier, feuille, téléchargement, lien de fichier"),
     svg(g(page())),
     "Datei", "leeres Blatt mit Eselsohr"),
    ("directory", "Directory", T("Verzeichnis", "Directory", "Directorio", "Directory", "Répertoire"),
     T("Verzeichnis, Ordner, Pfad, Bereich, Unterverzeichnis", "directory, folder, path, section, subdirectory", "directorio, carpeta, ruta, sección",
       "directory, cartella, percorso, sezione", "répertoire, dossier, chemin, section"),
     svg(g(path(FOLDER) + path("M3 10 H21"))),
     "", "Ordner"),
    ("host_server", "Host server", T("Server", "Server", "Servidor", "Server", "Serveur"),
     T("Server, Webserver, Host, Rechner, Hosting", "server, web server, host, machine, hosting", "servidor, servidor web, host, alojamiento",
       "server, server web, host, hosting", "serveur, serveur web, hôte, hébergement"),
     svg(g(path("M4.5 3 H19.5 V21 H4.5 Z M4.5 9 H19.5 M4.5 15 H19.5 M7.5 6 H11.5 M7.5 12 H11.5 M7.5 18 H11.5"))
         + circ(16.5, 6, 1.1, FILL) + circ(16.5, 12, 1.1, FILL) + circ(16.5, 18, 1.1, FILL)),
     "", "Gestell mit drei Einschüben"),
    ("ftp", "FTP link", T("FTP", "FTP", "FTP", "FTP", "FTP"),
     T("FTP, Dateiübertragung, Server, hochladen, herunterladen", "FTP, file transfer, server, upload, download", "FTP, transferencia de archivos, servidor, descarga",
       "FTP, trasferimento file, server, download", "FTP, transfert de fichiers, serveur, téléchargement"),
     svg(g(path(FOLDER) + path("M9.5 17.5 V11 " + head(9.5, 11, 0, -1)) + path("M14.5 11 V17.5 " + head(14.5, 17.5, 0, 1)))),
     "FTP", "Ordner mit einem Pfeil hinauf und einem hinab"),
    ("email_link", "Email link", T("E-Mail", "Email", "Correo electrónico", "E-mail", "E-mail"),
     T("E-Mail, Mail, Adresse, mailto, Nachricht", "email, mail, address, mailto, message", "correo electrónico, correo, dirección, mailto",
       "e-mail, posta, indirizzo, mailto", "e-mail, courriel, adresse, mailto"),
     svg(g(path("M3 5.5 H21 V18.5 H3 Z M3.5 6 L12 12.5 L20.5 6"))),
     "E-Mail", "Briefumschlag"),
    ("newsgroup", "Newsgroup link", T("Newsgroup", "Newsgroup", "Grupo de noticias", "Newsgroup", "Groupe de discussion"),
     T("Newsgroup, Usenet, Forum, Diskussion, News", "newsgroup, Usenet, forum, discussion, news", "grupo de noticias, Usenet, foro, debate",
       "newsgroup, Usenet, forum, discussione", "groupe de discussion, Usenet, forum, news"),
     svg(g(path("M9.5 4 H19.5 A1.5 1.5 0 0 1 21 5.5 V11.5 A1.5 1.5 0 0 1 19.5 13 H18.5 V15.5 L15.5 13 H11"))
         + path("M4.5 8.5 H13.5 A1.5 1.5 0 0 1 15 10 V16 A1.5 1.5 0 0 1 13.5 17.5 H8.5 L5.5 20 V17.5 H4.5 A1.5 1.5 0 0 1 3 16 V10 A1.5 1.5 0 0 1 4.5 8.5 Z",
                WHITE_FILL)),
     "Newsgroup", "zwei Sprechblasen"),
    ("telnet", "Telnet link", T("Telnet", "Telnet", "Telnet", "Telnet", "Telnet"),
     T("Telnet, Terminal, Konsole, Fernzugriff, Befehlszeile", "Telnet, terminal, console, remote access, command line", "Telnet, terminal, consola, acceso remoto",
       "Telnet, terminale, console, accesso remoto", "Telnet, terminal, console, accès à distance"),
     svg(g(rr(2.5, 4, 19, 16, 1.5) + path("M6.5 9.5 L9.5 12 L6.5 14.5 M11.5 15 H16"))),
     "Telnet", "Terminal mit Eingabeaufforderung"),
    ("unknown_protocol", "Unknown protocol", T("Unbekanntes Protokoll", "Unknown protocol", "Protocolo desconocido", "Protocollo sconosciuto",
                                               "Protocole inconnu"),
     T("Protokoll, unbekannt, Schema, Link, URL", "protocol, unknown, scheme, link, URL", "protocolo, desconocido, esquema, enlace",
       "protocollo, sconosciuto, schema, collegamento", "protocole, inconnu, schéma, lien"),
     svg(g(path("M2.5 9.3 C2.5 7.6 3.6 6.8 4.9 6.8 C6.3 6.8 7.4 7.8 7.4 9.2 C7.4 11.2 4.9 11.4 4.9 13.6") + path("M15 6.5 L12 17.5 M20.5 6.5 L17.5 17.5"))
         + circ(4.9, 16.3, 1.1, FILL) + circ(9.8, 10.5, 1.1, FILL) + circ(9.8, 16.3, 1.1, FILL)),
     "", "„?://“: Fragezeichen vor dem Trenner eines Links"),
    ("site_search", "Search page", T("Suche", "Search", "Búsqueda", "Ricerca", "Recherche"),
     T("Suche, Suchseite, Suchmaschine, finden", "search, search page, search engine, find", "búsqueda, página de búsqueda, buscador, encontrar",
       "ricerca, pagina di ricerca, motore di ricerca, trovare", "recherche, page de recherche, moteur de recherche, trouver"),
     svg(g(circ(10.5, 10.5, 6.5) + path("M15.3 15.3 L20.5 20.5"))),
     "Suchen", "Lupe"),
    ("rss_feed", "RSS feed", T("Feed (RSS)", "Feed (RSS)", "Fuente (RSS)", "Feed (RSS)", "Flux (RSS)"),
     T("Feed, RSS, Atom, Abonnement, Neuigkeiten", "feed, RSS, Atom, subscription, news", "fuente, RSS, Atom, suscripción, noticias",
       "feed, RSS, Atom, abbonamento, notizie", "flux, RSS, Atom, abonnement, actualités"),
     on_page(path("M9.5 14 A4 4 0 0 1 13.5 18") + path("M9.5 10.5 A7.5 7.5 0 0 1 17 18"), circ(9.6, 17.9, 1.3, FILL)),
     "RSS", "Blatt mit den Feed-Wellen"),
    ("start_page", "Start page", T("Startseite", "Start page", "Página de inicio", "Pagina iniziale", "Page de démarrage"),
     T("Startseite, Start, Homepage, Einstieg, Index", "start page, start, home page, entry, index", "página de inicio, inicio, portada, índice",
       "pagina iniziale, home page, ingresso, indice", "page de démarrage, accueil, entrée, index"),
     on_page(path("M8 15 L12.5 10.8 L17 15 M9.5 13.7 V19.5 H15.5 V13.7 M11.5 19.5 V16.5 H13.5 V19.5")),
     "Start", "Blatt mit einem Haus"),
    ("off_page_reference", "Site map off-page reference", T("Verweis auf andere Seite", "Off-page reference", "Referencia a otra página",
                                                            "Riferimento ad altra pagina", "Renvoi vers une autre page"),
     T("Seitenverweis, Fortsetzung, andere Zeichenblattseite, Sprung, Verweis", "off-page reference, continued, other drawing page, jump, reference",
       "referencia a otra página, continuación, otra hoja, salto", "riferimento ad altra pagina, continuazione, altro foglio, salto",
       "renvoi, suite, autre page, saut"),
     svg(g(path("M3.5 6 H14.5 L20.5 12 L14.5 18 H3.5 Z") + path("M6.5 12 H13.5 " + head(13.5, 12, 1, 0, 2.4, 2.4)))),
     "Off-Page-V…", "pfeilförmiges Schild mit einem Pfeil"),
    ("redirect", "Redirect", T("Weiterleitung", "Redirect", "Redirección", "Reindirizzamento", "Redirection"),
     T("Weiterleitung, Umleitung, Redirect, 301, 302, verschoben", "redirect, redirection, forward, 301, 302, moved", "redirección, reenvío, 301, 302",
       "reindirizzamento, inoltro, 301, 302", "redirection, renvoi, 301, 302"),
     on_page(path("M9 10.5 V14 C9 16.2 10.3 17 12.5 17 H16.5 " + head(16.5, 17, 1, 0))),
     "", "Blatt mit einem abgeknickten Pfeil"),
    ("external_link", "External link", T("Externer Link", "External link", "Vínculo externo", "Collegamento esterno", "Lien externe"),
     T("externer Link, außerhalb, fremde Website, Verweis, neues Fenster", "external link, outside, other site, reference, new window",
       "vínculo externo, enlace externo, otro sitio, nueva ventana", "collegamento esterno, link esterno, altro sito, nuova finestra",
       "lien externe, autre site, référence, nouvelle fenêtre"),
     svg(g(path("M10.5 5.5 H5.5 V18.5 H18.5 V13.5") + path("M19.5 4.5 L11.5 12.5 " + head(19.5, 4.5, 1, -1, 3.5, 3.5)))),
     "", "Pfeil aus einem Kasten hinaus"),
    ("broken_link", "Broken link", T("Fehlerhafter Link", "Broken link", "Vínculo roto", "Collegamento interrotto", "Lien rompu"),
     T("fehlerhafter Link, defekt, toter Link, 404, nicht gefunden", "broken link, dead link, 404, not found, error", "vínculo roto, enlace roto, 404, no encontrado",
       "collegamento interrotto, link morto, 404, non trovato", "lien rompu, lien mort, 404, introuvable"),
     svg(g(rotated(path(chain_half(-1)) + path(chain_half(1)) + path("M12 4.5 V7 M12 17 V19.5 M9.3 5.6 L10.1 7.4 M14.7 18.4 L13.9 16.6"), -45))),
     "", "zerbrochenes Kettenglied"),
]


# ------------------------------------------------------------------------------- the marker

FORMS = [T("Kreis", "Circle", "Círculo", "Cerchio", "Cercle"), T("Raute", "Diamond", "Rombo", "Rombo", "Losange"),
         T("Dreieck", "Triangle", "Triángulo", "Triangolo", "Triangle"), T("Quadrat", "Square", "Cuadrado", "Quadrato", "Carré")]


def g24(x, y):
    """a point of the 24 grid (y down) as formulas of the box (y up)"""
    return W(x / 24), H((24 - y) / 24)


def marker():
    names = T("Markierung", "Marker", "Marcador", "Indicatore", "Marqueur")
    kw = T("Markierung, Marke, Kreis, Raute, Dreieck, Quadrat, Hervorhebung", "marker, mark, circle, diamond, triangle, square, highlight",
           "marcador, marca, círculo, rombo, triángulo, cuadrado", "indicatore, segno, cerchio, rombo, triangolo, quadrato",
           "marqueur, marque, cercle, losange, triangle, carré")
    m, _ = icon_master("sitemap", ("sitemap_marker", "Site map marker", names, kw, ""))
    m.svg = None
    m.prompts = T("Eine Markierung in einer Websiteübersicht, etwa für neue oder zu prüfende Seiten. Die Form wählen Sie im Kontextmenü.",
                  "A marker in a site map, for example for new pages or pages to review. Choose the form in the shortcut menu.",
                  "Un marcador en un mapa del sitio, por ejemplo para páginas nuevas o por revisar. Elija la forma en el menú contextual.",
                  "Un indicatore in una mappa del sito, ad esempio per pagine nuove o da rivedere. Scegli la forma nel menu di scelta rapida.",
                  "Un marqueur dans un plan du site, par exemple pour les pages nouvelles ou à revoir. Choisissez la forme dans le menu contextuel.")
    m.comment = ("Markierung: Form 48 x 48 px in Grau (Füllung mittelgrau, Linie wie die Symbole: 1,5 Einheiten des Rasters 24 = 0,6 mm),\n"
                 "die Form im Kontextmenü und in den Shape-Daten: Kreis, Raute, Dreieck (Vorgabe), Quadrat; Name oder Notiz darunter.\n"
                 "Visio: „Goldener Kreis“, „Lilafarbene Raute“, „Blaues Dreiecke“, „Grünes Quadrat“ in einem Master (die Farben\n"
                 "werden Grau wie alle Drahtmodelle; „Dreiecke“ ist ein Tippfehler Visios, FEATURES 4.13).")
    m.user("F", "MAX(0,LOOKUP(Prop.Form,Prop.Form.Format))", comment="0 Kreis, 1 Raute, 2 Dreieck, 3 Quadrat")
    label = T("Form", "Form", "Forma", "Forma", "Forme")
    prop_list(m, "Form", label, T("Kreis, Raute, Dreieck oder Quadrat", "Circle, diamond, triangle or square", "Círculo, rombo, triángulo o cuadrado",
                                  "Cerchio, rombo, triangolo o quadrato", "Cercle, losange, triangle ou carré"), FORMS, 2)
    act_list(m, "Form", "Form", label, FORMS, "User.F")
    m.cells(LineColor=LINE, LineWeight="1.7 pt", LinePattern="1", FillForegnd=MID, FillBkgnd=MID, FillPattern="1", LineCap="0", Rounding="0")
    m.geom(circle(W(0.5), H(0.5), W(8.5 / 24), noshow="User.F<>0", comment="Kreis"))
    m.geom(tri([g24(12, 3), g24(21, 12), g24(12, 21), g24(3, 12)], line=True, noshow="User.F<>1", comment="Raute"))
    m.geom(tri([g24(12, 3.8), g24(21, 19.4), g24(3, 19.4)], line=True, noshow="User.F<>2", comment="Dreieck"))
    m.geom(tri([g24(4.5, 4.5), g24(19.5, 4.5), g24(19.5, 19.5), g24(4.5, 19.5)], line=True, noshow="User.F<>3", comment="Quadrat"))
    category(m, "Website;Site map")
    return m


# ------------------------------------------------------------------------------- the masters

def table(rows):
    """the masters of the table and their SVG files; the comment names the motif and Visio's name"""
    ms, svgs = [], {}
    for file, nu, names, keywords, text, visio, motif in rows:
        m, s = icon_master("sitemap", (file, nu, names, keywords, text))
        m.comment = f"{names['de']}: {FAMILY['sitemap'][2]}.\nMotiv: {motif}."
        m.comment += f"\nVisio: „{visio}“." if visio else "\nNicht in Visio: ergänzt (in Websiteübersichten üblich)."
        ms.append(m)
        svgs.update(s)
    return ms, svgs


def masters(folder):
    if folder == "web_sitemap":
        ms, svgs = table(SITEMAP)
        # the marker after the start page (Visio's order: ... RSS, Start, the four markers, Off-Page-Verweis)
        k = next(i for i, m in enumerate(ms) if m.file == "start_page") + 1
        ms.insert(k, marker())
        return ms, svgs
    return [], {}

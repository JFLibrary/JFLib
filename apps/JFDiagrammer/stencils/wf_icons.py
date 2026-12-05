#!/usr/bin/env python3
# wf_icons.py -- (JD39) the icons of the wireframe and website stencils, drawn here as SVG (own
# drawings of commonly used motifs; nothing from Visio's stencils): UI icons (SH-228), media icons
# (SH-235), pointers and gestures (SH-229) and the content types of a site map (SH-262).  Used by
# make_wireframe.py; not a generator itself.
#
# An icon is a line drawing on a 24 x 24 grid in the wireframe grey (#595959, 1.5 units, round
# caps); a few parts are filled (dots, play triangles).  Pointers are white with a dark outline,
# gestures a hand on a 48 x 48 grid with marks for the motion.  The SVG goes next to the master
# (svg:), the build tool makes the geometry (stencils/README.md › "SVG-Grafik").

import math

from wf_common import WM, T, P, px, five, INK

STROKE = 'fill="none" stroke="#595959" stroke-width="1.5" stroke-linecap="round"'
FILL = 'fill="#595959" stroke="none"'
OUTLINE = 'fill="#FFFFFF" stroke="#404040" stroke-width="1.2" stroke-linecap="round"'
NOFILL = 'fill="none"'


def svg(body, vb=24):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {vb} {vb}">\n{body}\n</svg>\n'


def g(body, attrs=STROKE):
    return f'<g {attrs}>\n{body}\n</g>'


def path(d, attrs=None):
    return f'<path d="{d}"/>' if attrs is None else f'<path d="{d}" {attrs}/>'


def circ(cx, cy, r, attrs=None):
    a = f' {attrs}' if attrs else ''
    return f'<circle cx="{cx}" cy="{cy}" r="{r}"{a}/>'


def gear(cx, cy, ro, ri, teeth, rh):
    """a gear: teeth between radii ri and ro, a hole of radius rh"""
    pts = []
    for k in range(teeth):
        a0 = 2 * math.pi * k / teeth
        da = 2 * math.pi / teeth
        for f, r in ((0.0, ri), (0.18, ro), (0.5, ro), (0.68, ri)):
            a = a0 + f * da
            pts.append((cx + r * math.cos(a), cy + r * math.sin(a)))
    d = "M" + " L".join(f"{x:.2f} {y:.2f}" for x, y in pts) + " Z"
    return path(d) + circ(cx, cy, rh)


# the pointing hand on a 24 grid (y down): index finger up, three knuckles, thumb to the left
HAND = ("M9 14.5 V4.2 A1.6 1.6 0 0 1 12.2 4.2 V10.2 A1.5 1.5 0 0 1 15.2 10.2 V11.2 A1.5 1.5 0 0 1 18.2 11.2 V12.2 "
        "A1.45 1.45 0 0 1 21 12.6 V16 C21 19.5 18.8 22 15.5 22 H13 C10.8 22 9.6 21 8.4 19.6 L4.4 15 "
        "A1.5 1.5 0 0 1 6.6 13 L9 14.5 Z")
HAND_LINES = "M12.2 11 V13.6 M15.2 11.2 V13.6 M18.2 12.2 V13.8"


def hand(tx, ty, s):
    """the hand moved to (tx, ty) and scaled by s, white with a dark outline (the fingertip is at
    (10.6, 2.6) of the hand's grid)"""
    lines = path(HAND_LINES, NOFILL)
    return (f'<g transform="translate({tx} {ty}) scale({s})" fill="#FFFFFF" stroke="#404040" stroke-width="{1.1 / s:.3f}" '
            f'stroke-linecap="round">\n{path(HAND)}\n{lines}\n</g>')


def page(fold=True):
    """a page with a folded corner on the 24 grid (the base of the site map icons)"""
    if fold:
        return path("M5.5 2 H14.5 L19.5 7 V22 H5.5 Z") + path("M14.5 2 V7 H19.5")
    return path("M5.5 2 H19.5 V22 H5.5 Z")


# ------------------------------------------------------------------------------- the tables
# (file, NameU, names, keywords, svg) -- the prompt is written from the name and the family

UI = [
    ("back", "Back", T("Zurück", "Back", "Atrás", "Indietro", "Retour"),
     T("Zurück, Pfeil, links, vorherige Seite", "back, arrow, left, previous page", "atrás, flecha, izquierda, página anterior",
       "indietro, freccia, sinistra, pagina precedente", "retour, flèche, gauche, page précédente"),
     svg(g(path("M19 12 H5") + path("M11 6 L5 12 L11 18")))),
    ("search", "Search", T("Suchen", "Search", "Buscar", "Cerca", "Rechercher"),
     T("Suchen, Lupe, Suche, finden", "search, magnifier, find, query", "buscar, lupa, búsqueda, encontrar",
       "cerca, lente, ricerca, trovare", "rechercher, loupe, recherche, trouver"),
     svg(g(circ(10.5, 10.5, 6.5) + path("M15.3 15.3 L20.5 20.5")))),
    ("configure", "Configure", T("Konfigurieren", "Configure", "Configurar", "Configura", "Configurer"),
     T("Konfigurieren, Zahnrad, Einstellungen, Optionen", "configure, gear, settings, options", "configurar, engranaje, ajustes, opciones",
       "configura, ingranaggio, impostazioni, opzioni", "configurer, engrenage, paramètres, options"),
     svg(g(gear(12, 12, 9.2, 6.8, 8, 3)))),
    ("user", "User", T("Benutzer", "User", "Usuario", "Utente", "Utilisateur"),
     T("Benutzer, Person, Konto, Profil", "user, person, account, profile", "usuario, persona, cuenta, perfil",
       "utente, persona, account, profilo", "utilisateur, personne, compte, profil"),
     svg(g(circ(12, 8, 4) + path("M4 21 C4 16.6 7.6 14 12 14 C16.4 14 20 16.6 20 21")))),
    ("shopping_cart", "Shopping cart", T("Einkaufswagen", "Shopping cart", "Carrito", "Carrello", "Panier"),
     T("Einkaufswagen, Warenkorb, Einkauf, Shop", "shopping cart, basket, purchase, shop", "carrito, cesta, compra, tienda",
       "carrello, acquisto, negozio", "panier, chariot, achat, boutique"),
     svg(g(path("M2.5 3.5 H5.5 L8 15 H18.5 L20.5 7 H6.5") + circ(9.5, 19.5, 1.6) + circ(17, 19.5, 1.6)))),
    ("share", "Share", T("Teilen", "Share", "Compartir", "Condividi", "Partager"),
     T("Teilen, weitergeben, verbreiten", "share, pass on, spread", "compartir, difundir", "condividi, diffondere", "partager, diffuser"),
     svg(g(circ(18, 5.5, 2.5) + circ(6, 12, 2.5) + circ(18, 18.5, 2.5) + path("M8.2 10.8 L15.8 6.7 M8.2 13.2 L15.8 17.3")))),
    ("home", "Home", T("Start", "Home", "Inicio", "Home", "Accueil"),
     T("Start, Startseite, Haus, Home", "home, home page, house, start", "inicio, página de inicio, casa", "home, pagina iniziale, casa",
       "accueil, page d'accueil, maison"),
     svg(g(path("M3 11.5 L12 3.5 L21 11.5") + path("M5.5 9.5 V20.5 H10 V14.5 H14 V20.5 H18.5 V9.5")))),
    ("email", "Email", T("E-Mail", "Email", "Correo electrónico", "E-mail", "E-mail"),
     T("E-Mail, Brief, Nachricht, Post", "email, letter, message, mail", "correo electrónico, carta, mensaje", "e-mail, lettera, messaggio, posta",
       "e-mail, courriel, lettre, message"),
     svg(g(path("M3 5.5 H21 V18.5 H3 Z") + path("M3.5 6.5 L12 13 L20.5 6.5")))),
]

MEDIA = [
    ("play", "Play", T("Wiedergabe", "Play", "Reproducir", "Riproduci", "Lecture"),
     T("Wiedergabe, abspielen, Play, starten", "play, start, playback", "reproducir, iniciar, reproducción", "riproduci, avvia, play", "lecture, lire, démarrer"),
     svg(path("M8 5 V19 L19 12 Z", 'fill="#595959" stroke="#595959" stroke-width="1.5" stroke-linecap="round"'))),
    ("volume", "Volume", T("Lautstärke", "Volume", "Volumen", "Volume", "Volume"),
     T("Lautstärke, Ton, Lautsprecher, Audio", "volume, sound, speaker, audio", "volumen, sonido, altavoz, audio", "volume, audio, altoparlante, suono",
       "volume, son, haut-parleur, audio"),
     svg(g(path("M3.5 9.5 H7 L12 5.5 V18.5 L7 14.5 H3.5 Z") + path("M15.5 9 A4 4 0 0 1 15.5 15") + path("M18 6.5 A7.5 7.5 0 0 1 18 17.5")))),
    ("camera", "Camera", T("Kamera", "Camera", "Cámara", "Fotocamera", "Appareil photo"),
     T("Kamera, Foto, Fotoapparat, aufnehmen", "camera, photo, take a picture", "cámara, foto, fotografiar", "fotocamera, foto, scattare",
       "appareil photo, photo, caméra"),
     svg(g(path("M3 8 H7 L9 5 H15 L17 8 H21 V19 H3 Z") + circ(12, 13.5, 3.5)))),
]

POINTERS = [
    ("pointer_select", "Select pointer", T("Auswählen", "Select", "Seleccionar", "Seleziona", "Sélectionner"),
     T("Mauszeiger, Pfeil, Auswahl, Zeiger", "mouse pointer, arrow, selection, cursor", "puntero, flecha, selección, cursor",
       "puntatore, freccia, selezione, cursore", "pointeur, flèche, sélection, curseur"),
     svg(path("M6 3 V18.5 L9.8 15 L12.4 21 L15 19.9 L12.4 14 H17.5 Z", OUTLINE))),
    ("pointer_link", "Link pointer", T("Link auswählen", "Link select", "Seleccionar vínculo", "Seleziona collegamento", "Sélection de lien"),
     T("Mauszeiger, Hand, Link, Verknüpfung, klicken", "mouse pointer, hand, link, click", "puntero, mano, vínculo, hacer clic",
       "puntatore, mano, collegamento, clic", "pointeur, main, lien, cliquer"),
     svg(hand(0, 0, 1.0))),
]

GESTURES = [
    ("tap", "Tap", T("Tippen", "Tap", "Tocar", "Tocco", "Appuyer"),
     T("Tippen, Geste, Finger, berühren, Touch", "tap, gesture, finger, touch", "tocar, gesto, dedo, táctil", "tocco, gesto, dito, touch",
       "appuyer, geste, doigt, toucher"),
     svg(g(circ(26.5, 17.5, 5) + circ(26.5, 17.5, 8.5), STROKE.replace('1.5', '1.3')) + hand(10.6, 14, 1.5), 48)),
    ("swipe_left", "Swipe left", T("Nach links wischen", "Swipe left", "Deslizar a la izquierda", "Scorri a sinistra", "Balayer vers la gauche"),
     T("Wischen, links, Geste, Finger, blättern", "swipe, left, gesture, finger, page", "deslizar, izquierda, gesto, dedo", "scorrere, sinistra, gesto, dito",
       "balayer, gauche, geste, doigt"),
     svg(g(path("M36 8 H8") + path("M14 3 L8 8 L14 13")) + hand(14, 14, 1.5), 48)),
]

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


# ------------------------------------------------------------------------------- the masters

FAMILY = {
    # family: (size in px, prompt template, comment, text below)
    "ui": (32, T("Symbol „{}“ für Drahtmodelle. Die Beschriftung darunter ist leer, bis Sie tippen.",
                 "“{}” icon for wireframes. The label below stays empty until you type.",
                 "Icono «{}» para esquemas de página. La etiqueta de abajo queda vacía hasta que escriba.",
                 "Icona «{}» per wireframe. L'etichetta sotto resta vuota finché non si digita.",
                 "Icône « {} » pour les maquettes fonctionnelles. L'étiquette dessous reste vide jusqu'à la saisie."),
           "Symbol 32 x 32 px (6,4 mm, US 0,256 in), eigene Zeichnung im Raster 24"),
    "pointer": (32, T("Mauszeiger „{}“ für Bildschirmentwürfe.", "“{}” mouse pointer for screen mock-ups.",
                      "Puntero «{}» para maquetas de pantalla.", "Puntatore «{}» per bozze di schermate.",
                      "Pointeur « {} » pour les maquettes d'écran."),
                "Mauszeiger 32 x 32 px, weiß mit dunklem Umriss"),
    "gesture": (64, T("Touch-Geste „{}“ für mobile Drahtmodelle.", "“{}” touch gesture for mobile wireframes.",
                      "Gesto táctil «{}» para esquemas móviles.", "Gesto touch «{}» per wireframe mobili.",
                      "Geste tactile « {} » pour les maquettes mobiles."),
                "Geste 64 x 64 px: die Hand und Marken für die Bewegung"),
    "sitemap": (48, T("„{}“ in einer Websiteübersicht. Schreiben Sie den Namen oder die Adresse darunter.",
                      "“{}” in a site map. Type the name or the address below it.",
                      "«{}» en un mapa del sitio. Escriba el nombre o la dirección debajo.",
                      "«{}» in una mappa del sito. Scrivi il nome o l'indirizzo sotto.",
                      "« {} » dans un plan du site. Tapez le nom ou l'adresse dessous."),
                "Inhaltsart einer Websiteübersicht 48 x 48 px, Name oder Adresse darunter"),
}


def icon_master(family, row, visio=None):
    """the master of an icon row; returns (master, {svg file: text})"""
    file, nu, names, keywords, text = row
    size, prompt, comment = FAMILY[family]
    prompts = {l: prompt[l].format(names[l]) for l in prompt}
    kw = {l: keywords[l] for l in keywords}
    com = f"{names['de']}: {comment}."
    if visio:
        com += f"\nVisio: „{visio}“."
    m = WM(file, nu, names, prompts, kw, com, size, size, svg=f"{file}.svg")
    m.cells(LockAspect="1", LockThemeColors="1", LockThemeEffects="1", ShdwPattern="0")
    # the label: centred below the icon, its own lettering (dark grey, 7 pt)
    m.cell("TxtWidth", "Width*3")
    m.cell("TxtHeight", P(16))
    m.cell("TxtPinX", "Width*0.5")
    m.cell("TxtPinY", "0")
    m.cell("TxtLocPinX", "TxtWidth*0.5")
    m.cell("TxtLocPinY", "TxtHeight")
    m.cell("VerticalAlign", "0")
    for c in ("LeftMargin", "RightMargin", "TopMargin", "BottomMargin"):
        m.cell(c, "0")
    m.char(Color=INK, Size="7 pt", Style="0")
    m.para(HorzAlign="1", SpBefore="0 pt", SpAfter="0 pt")
    m.conn("Width*0.5", "0", 0, 1).conn("Width", "Height*0.5", -1, 0).conn("Width*0.5", "Height", 0, -1).conn("0", "Height*0.5", 1, 0)
    return m, {f"{file}.svg": text}


def icons(family, rows):
    """the masters of a table and their SVG files"""
    ms, svgs = [], {}
    for r in rows:
        m, s = icon_master(family, r)
        ms.append(m)
        svgs.update(s)
    return ms, svgs

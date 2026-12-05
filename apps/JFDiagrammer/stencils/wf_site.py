#!/usr/bin/env python3
# wf_site.py -- (JD39) the conceptual website shapes (SH-261): pages, page groups, forms and the data
# flows between them, in the grey of the wireframes.  Used by make_wireframe.py; not a generator
# itself.  Pages are 150 x 100 px (30 x 20 mm, US 1.2 x 0.8 in), placeable (ObjType 1: connectors
# route around them); flows are dynamic connectors with fixed line ends (Visio's numbers).

from wf_common import (WM, WPart, T, P, px, q, n, LANGS, plus, minus, box, stroke, strokes, circle, pill, tri, chevron, cross,
                       sec, poly, moveto, lineto, arcto, rgb, four_points, category, cells5, control, container, prop_list, act_list,
                       hide_or,
                       INK, LINE, MID, SOFT, PALE, WHITE, DARK)

PAGE_W, PAGE_H = 150, 100
BAND = 18


def page_master(file, nu, names, prompts, keywords, comment, text, bold=False):
    m = WM(file, nu, names, prompts, keywords, comment, PAGE_W, PAGE_H, text=text)
    m.look(bold=bold)
    m.cell("ObjType", "1")
    m.text_box("Width*0.5", minus("Height*0.5", P(BAND * 0.5)), "Width", minus("Height", P(BAND)), margin=4)
    four_points(m)
    category(m, "Website;Page")
    return m


def band(m, seed=0):
    """the page and its header band"""
    m.geom(box("0", "0", "Width", "Height", seed=seed))
    m.geom(stroke("0", minus("Height", P(BAND)), "Width", minus("Height", P(BAND)), comment="das Kopfband"))


def web_page():
    m = page_master("web_page", "Site page", T("Webseite", "Web page", "Página web", "Pagina web", "Page web"),
                    T("Eine Seite der geplanten Website.", "A page of the planned web site.", "Una página del sitio web previsto.",
                      "Una pagina del sito web previsto.", "Une page du site web prévu."),
                    T("Webseite, Seite, Website, Sitemap, Struktur", "web page, page, web site, site map, structure", "página web, página, sitio, mapa del sitio",
                      "pagina web, pagina, sito, mappa del sito", "page web, page, site, plan du site"),
                    "Webseite 150 x 100 px mit Kopfband, der Name mittig darunter.  Visio: „Webseite“ (SH-261).",
                    T("Webseite", "Web page", "Página web", "Pagina web", "Page web"))
    band(m)
    m.geom(*[circle(P(8 + 7 * k), minus("Height", P(BAND * 0.5)), P(2), fill=False) for k in range(3)])
    return m


def home_page():
    m = page_master("home_page", "Home page", T("Startseite", "Home page", "Página de inicio", "Home page", "Page d'accueil"),
                    T("Die Startseite der geplanten Website.", "The home page of the planned web site.", "La página de inicio del sitio previsto.",
                      "La home page del sito previsto.", "La page d'accueil du site prévu."),
                    T("Startseite, Homepage, Einstieg, Haus, Website", "home page, home, start, house, web site", "página de inicio, inicio, casa",
                      "home page, pagina iniziale, casa", "page d'accueil, accueil, maison"),
                    "Startseite 150 x 100 px: Webseite mit Haus im Kopfband, Name fett.  Visio: „Start“, „Homepage“ (SH-261) in einem Master.",
                    T("Startseite", "Home page", "Inicio", "Home page", "Accueil"), bold=True)
    band(m, seed=1)
    y = minus("Height", P(BAND * 0.5))
    m.geom(sec(poly([(P(6), minus(y, P(0.5))), (P(13), plus(y, P(5.5))), (P(20), minus(y, P(0.5)))], close=False), nofill=True, comment="das Haus"))
    m.geom(sec(poly([(P(8.5), minus(y, P(1.5))), (P(8.5), minus(y, P(6))), (P(17.5), minus(y, P(6))), (P(17.5), minus(y, P(1.5)))], close=False),
               nofill=True))
    return m


def page_group():
    m = WM("page_group", "Page group", T("Seitengruppe", "Page group", "Grupo de páginas", "Gruppo di pagine", "Groupe de pages"),
           T("Mehrere gleichartige Seiten, etwa alle Produktseiten.", "Several pages of the same kind, such as all product pages.",
             "Varias páginas del mismo tipo, como todas las páginas de producto.", "Più pagine dello stesso tipo, ad esempio tutte le pagine prodotto.",
             "Plusieurs pages du même type, par exemple toutes les pages produit."),
           T("Seitengruppe, Seiten, Stapel, Website, Bereich", "page group, pages, stack, web site, section", "grupo de páginas, páginas, pila",
             "gruppo di pagine, pagine, pila", "groupe de pages, pages, pile"),
           "Seitengruppe 162 x 112 px: drei Seiten versetzt, die vordere mit Kopfband und Name.  Visio: „Seitengruppe“ (SH-261).",
           PAGE_W + 12, PAGE_H + 12, text=T("Seitengruppe", "Page group", "Grupo de páginas", "Gruppo di pagine", "Groupe de pages"))
    m.look()
    m.cell("ObjType", "1")
    x1, y1 = minus("Width", P(12)), minus("Height", P(12))
    for d in (12, 6):
        pts = [(P(d), plus(y1, P(d - 6))), (P(d), plus(y1, P(d))), (plus(x1, P(d)), plus(y1, P(d))), (plus(x1, P(d)), P(d)),
               (plus(x1, P(d - 6)), P(d))]
        m.geom(sec(poly(pts, close=False), nofill=True, comment=f"die Seite dahinter ({d} px versetzt)"))
    m.geom(box("0", "0", x1, y1, seed=2))
    m.geom(stroke("0", minus(y1, P(BAND)), x1, minus(y1, P(BAND))))
    m.text_box(f"({x1})*0.5", f"({y1}-User.P*{BAND})*0.5", x1, minus(y1, P(BAND)), margin=4)
    m.conn(f"({x1})*0.5", "0", 0, 1).conn("Width", "Height*0.5", -1, 0).conn("Width*0.5", "Height", 0, -1).conn("0", f"({y1})*0.5", 1, 0)
    category(m, "Website;Page")
    return m


def form_page():
    m = page_master("form_page", "Form page", T("Formular", "Form", "Formulario", "Modulo", "Formulaire"),
                    T("Eine Seite mit Formular, auf der Besucher Daten eingeben.", "A page with a form where visitors enter data.",
                      "Una página con formulario en la que los visitantes introducen datos.", "Una pagina con un modulo in cui i visitatori inseriscono dati.",
                      "Une page avec formulaire où les visiteurs saisissent des données."),
                    T("Formular, Eingabe, Kontaktformular, Seite, Daten", "form, input, contact form, page, data", "formulario, entrada, contacto, datos",
                      "modulo, input, contatto, dati", "formulaire, saisie, contact, données"),
                    "Formular 150 x 100 px: Webseite mit zwei Feldern und einem Knopf im Kopfband.  Visio: „Formular“ (SH-261).",
                    T("Formular", "Form", "Formulario", "Modulo", "Formulaire"))
    band(m, seed=3)
    y = minus("Height", P(BAND * 0.5))
    for k in range(2):
        x0 = P(6 + 24 * k)
        m.geom(sec(poly([(x0, minus(y, P(3))), (plus(x0, P(20)), minus(y, P(3))), (plus(x0, P(20)), plus(y, P(3))), (x0, plus(y, P(3)))]),
                   nofill=True, comment=f"Feld {k + 1}"))
    return m


# ------------------------------------------------------------------------------- flows

def flow_master(file, nu, names, prompts, keywords, comment, two_way):
    m = WM(file, nu, names, prompts, keywords, comment, None, None)
    m.style = "Connector"
    m.cells(BeginX="0 mm", BeginY="0 mm", EndX=("40 mm", "1.5 in"), EndY=("20 mm", "0.75 in"), Width="GUARD(EndX-BeginX)",
            Height="GUARD(EndY-BeginY)", Angle="GUARD(0DA)", ObjType="2", ShapeSplittable="1", GlueType="2", ShapeRouteStyle="0",
            ConLineRouteExt="0", ConFixedCode="0", NoAlignBox="TRUE", DynFeedback="2")
    m.cells(TxtWidth=("30 mm", "1.25 in"), TxtHeight=("8 mm", "0.3 in"), TxtPinX="Controls.TextPosition", TxtPinY="Controls.TextPosition.Y",
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5")
    m.cells(QuickStyleType="3", LineColor=LINE, LineWeight="1 pt", LinePattern="2", LockThemeColors="1", LockThemeEffects="1",
            EndArrow="13", BeginArrow="13" if two_way else "0", BeginArrowSize="2", EndArrowSize="2")
    m.char(Color=INK, Size="7 pt", Style="0")
    control(m, "TextPosition", "Width*0.5", "Height*0.5", T("Text verschieben", "Move the text", "Mover el texto", "Sposta il testo",
                                                          "Déplacer le texte"),
            xcon='IF(OR(STRSAME(SHAPETEXT(TheText),""),HideText),5,0)', ycon=0)
    category(m, "Website;Flow")
    m.geom(sec(["RelMoveTo  X = 0; Y = 0\n", "RelLineTo  X = 0.5; Y = 0\n", "RelLineTo  X = 0.5; Y = 1\n", "RelLineTo  X = 1; Y = 1\n"],
               nofill=True))
    # the 1-D master has no pixel unit of its own
    m.users = [u for u in m.users if u[0] != "P"]
    return m


def flow_one_way():
    return flow_master("flow_one_way", "One-way data flow", T("Datenfluss in eine Richtung", "One-way data flow", "Flujo de datos unidireccional",
                                                              "Flusso di dati unidirezionale", "Flux de données unidirectionnel"),
                       T("Daten fließen von einer Seite oder einem System zum anderen; kleben Sie die Enden an die Shapes.",
                         "Data flows from one page or system to another; glue the ends to the shapes.",
                         "Los datos fluyen de una página o sistema a otro; pegue los extremos a las formas.",
                         "I dati fluiscono da una pagina o sistema a un altro; incolla le estremità alle forme.",
                         "Les données circulent d'une page ou d'un système à l'autre ; collez les extrémités aux formes."),
                       T("Datenfluss, Fluss, Pfeil, Verbindung, eine Richtung", "data flow, flow, arrow, connection, one way",
                         "flujo de datos, flecha, conexión", "flusso di dati, freccia, collegamento", "flux de données, flèche, liaison"),
                       "Datenfluss in eine Richtung: dynamischer Verbinder, gestrichelt, Pfeil am Ende (Visio 13).\n"
                       "Visio: „1-Weg-Datenfluss“ (SH-261).", False)


def flow_two_way():
    return flow_master("flow_two_way", "Two-way data flow", T("Datenfluss in beide Richtungen", "Two-way data flow", "Flujo de datos bidireccional",
                                                              "Flusso di dati bidirezionale", "Flux de données bidirectionnel"),
                       T("Daten fließen in beide Richtungen; kleben Sie die Enden an die Shapes.",
                         "Data flows both ways; glue the ends to the shapes.", "Los datos fluyen en ambos sentidos; pegue los extremos a las formas.",
                         "I dati fluiscono in entrambe le direzioni; incolla le estremità alle forme.",
                         "Les données circulent dans les deux sens ; collez les extrémités aux formes."),
                       T("Datenfluss, Fluss, Pfeil, Verbindung, beide Richtungen", "data flow, flow, arrow, connection, two way",
                         "flujo de datos, flecha, conexión, bidireccional", "flusso di dati, freccia, collegamento, bidirezionale",
                         "flux de données, flèche, liaison, bidirectionnel"),
                       "Datenfluss in beide Richtungen: dynamischer Verbinder, gestrichelt, Pfeile an beiden Enden (Visio 13).\n"
                       "Visio: „2-Wege-Datenfluss“ (SH-261).", True)


# ------------------------------------------------------------------------------- more of SH-261

def group_frame():
    m = WM("site_group", "Site group", T("Gruppe", "Group", "Grupo", "Gruppo", "Groupe"),
           T("Ein gestrichelter Rahmen um zusammengehörige Seiten; was Sie hineinlegen, gehört dazu, und er wächst mit.",
             "A dashed frame around pages that belong together; what you drop into it belongs to it, and it grows with it.",
             "Un marco discontinuo alrededor de páginas relacionadas; lo que coloque dentro le pertenece y crece con ello.",
             "Una cornice tratteggiata attorno a pagine correlate; ciò che vi rilasci ne fa parte e cresce con esso.",
             "Un cadre en pointillés autour de pages qui vont ensemble ; ce que vous y déposez lui appartient, et il s'agrandit avec."),
           T("Gruppe, Bereich, Rahmen, Website, Abschnitt", "group, area, frame, web site, section", "grupo, área, marco, sección",
             "gruppo, area, cornice, sezione", "groupe, zone, cadre, section"),
           "Gruppe 400 x 280 px: gestrichelter Rahmen ohne Fläche, die Überschrift oben links (Kopf 24 px).  Ein Container, der\n"
           "mitwächst.  Visio: „Gruppe“ (SH-261).", 400, 280, text=T("Bereich", "Area", "Área", "Area", "Zone"))
    m.look(nofill=True, bold=True)
    m.cell("LinePattern", "2")
    container(m, heading_edge="Top", heading=P(24), margin=12, resize=1, categories="Website;Group")
    m.geom(sec(poly([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")]), nofill=True))
    m.text_box(P(10), minus("Height", P(12)), minus("Width", P(20)), P(24), locx="0", halign=0)
    four_points(m)
    return m


def main_object():
    m = page_master("main_object", "Main object", T("Hauptobjekt", "Main object", "Objeto principal", "Oggetto principale", "Objet principal"),
                    T("Das wichtigste Objekt oder die Hauptseite eines Bereichs, doppelt umrandet.",
                      "The most important object or the main page of an area, with a double border.",
                      "El objeto más importante o la página principal de un área, con doble borde.",
                      "L'oggetto più importante o la pagina principale di un'area, con doppio bordo.",
                      "L'objet le plus important ou la page principale d'une zone, à double bordure."),
                    T("Hauptobjekt, Hauptseite, Einstieg, wichtig", "main object, main page, entry, key page", "objeto principal, página principal",
                      "oggetto principale, pagina principale", "objet principal, page principale"),
                    "Hauptobjekt 180 x 120 px: doppelter Rahmen, Name fett.  Visio: „Hauptobjekt“ (SH-261).",
                    T("Hauptobjekt", "Main object", "Objeto principal", "Oggetto principale", "Objet principal"), bold=True)
    m.cell("Width", *px(180))
    m.cell("Height", *px(120))
    m.text_box("Width*0.5", "Height*0.5", minus("Width", P(16)), minus("Height", P(16)), margin=4)
    m.geom(box("0", "0", "Width", "Height", seed=0))
    m.geom(box(P(5), P(5), minus("Width", P(5)), minus("Height", P(5)), seed=2, fill=False))
    return m


KINDS = [T("Text", "Text", "Texto", "Testo", "Texte"), T("Bild", "Image", "Imagen", "Immagine", "Image"),
         T("Formular", "Form", "Formulario", "Modulo", "Formulaire"), T("Video", "Video", "Vídeo", "Video", "Vidéo"),
         T("Navigation", "Navigation", "Navegación", "Navigazione", "Navigation"), T("Liste", "List", "Lista", "Elenco", "Liste")]


def page_element():
    m = WM("page_element", "Page element", T("Seitenelement", "Page element", "Elemento de página", "Elemento di pagina", "Élément de page"),
           T("Ein Element einer Seite: Text, Bild, Formular, Video, Navigation oder Liste; die Art wählen Sie im Kontextmenü.",
             "An element of a page: text, image, form, video, navigation or list; choose the kind from the shortcut menu.",
             "Un elemento de una página: texto, imagen, formulario, vídeo, navegación o lista; elija el tipo en el menú contextual.",
             "Un elemento di una pagina: testo, immagine, modulo, video, navigazione o elenco; scegli il tipo dal menu di scelta rapida.",
             "Un élément d'une page : texte, image, formulaire, vidéo, navigation ou liste ; choisissez le type dans le menu contextuel."),
           T("Seitenelement, Element, Baustein, Inhalt, Komponente", "page element, element, block, content, component",
             "elemento de página, bloque, contenido", "elemento di pagina, blocco, contenuto", "élément de page, bloc, contenu"),
           "Seitenelement 140 x 40 px: Kasten mit dem Zeichen der Art links (Prop.Kind, Kontextmenü), Name rechts daneben.\n"
           "Visio: „Seitenelement“ (zwei Shapes, SH-261) in einem Master.", 140, 40, text=T("Element", "Element", "Elemento", "Elemento", "Élément"))
    m.user("K", "MAX(0,LOOKUP(Prop.Kind,Prop.Kind.Format))", comment="die Art: 0 Text, 1 Bild, 2 Formular, 3 Video, 4 Navigation, 5 Liste")
    kind_l = T("Art", "Kind", "Tipo", "Tipo", "Type")
    prop_list(m, "Kind", kind_l, T("Was das Element zeigt", "What the element shows", "Lo que muestra el elemento", "Cosa mostra l'elemento",
                                   "Ce que montre l'élément"), KINDS, 0)
    act_list(m, "Kind", "Kind", kind_l, KINDS, "User.K")
    m.look(fill=PALE)
    m.cell("ObjType", "1")
    m.geom(box("0", "0", "Width", "Height", seed=1))
    x0, x1, cy = P(8), P(28), "Height*0.5"
    hide = lambda k: f"User.K<>{k}"
    m.geom(strokes([(x0, plus(cy, P(6)), x1, plus(cy, P(6))), (x0, cy, x1, cy), (x0, minus(cy, P(6)), P(20), minus(cy, P(6)))], noshow=hide(0), comment="Text"))
    m.geom(sec(poly([(x0, minus(cy, P(7))), (x1, minus(cy, P(7))), (x1, plus(cy, P(7))), (x0, plus(cy, P(7)))]), nofill=True, noshow=hide(1)),
           strokes([(x0, minus(cy, P(7)), x1, plus(cy, P(7))), (x0, plus(cy, P(7)), x1, minus(cy, P(7)))], noshow=hide(1), comment="Bild"))
    m.geom(sec(poly([(x0, plus(cy, P(3))), (x1, plus(cy, P(3))), (x1, plus(cy, P(8))), (x0, plus(cy, P(8)))]), nofill=True, noshow=hide(2)),
           sec(poly([(x0, minus(cy, P(8))), (P(20), minus(cy, P(8))), (P(20), minus(cy, P(2))), (x0, minus(cy, P(2)))]), nofill=True, noshow=hide(2),
               comment="Formular"))
    m.geom(sec(poly([(x0, minus(cy, P(7))), (x1, minus(cy, P(7))), (x1, plus(cy, P(7))), (x0, plus(cy, P(7)))]), nofill=True, noshow=hide(3)),
           sec(poly([(P(15), minus(cy, P(4))), (P(23), cy), (P(15), plus(cy, P(4)))]), nofill=True, noshow=hide(3), comment="Video"))
    m.geom(sec(poly([(x0, plus(cy, P(2))), (x1, plus(cy, P(2))), (x1, plus(cy, P(8))), (x0, plus(cy, P(8)))]), nofill=True, noshow=hide(4)),
           strokes([(P(14), plus(cy, P(2)), P(14), plus(cy, P(8))), (P(21), plus(cy, P(2)), P(21), plus(cy, P(8))),
                    (x0, minus(cy, P(5)), x1, minus(cy, P(5)))], noshow=hide(4), comment="Navigation"))
    m.geom(strokes([(P(13), plus(cy, P(6)), x1, plus(cy, P(6))), (P(13), cy, x1, cy), (P(13), minus(cy, P(6)), x1, minus(cy, P(6))),
                    (x0, plus(cy, P(6)), P(10), plus(cy, P(6))), (x0, cy, P(10), cy), (x0, minus(cy, P(6)), P(10), minus(cy, P(6)))],
                   noshow=hide(5), comment="Liste"))
    m.text_box(P(36), cy, minus("Width", P(42)), "Height", locx="0", halign=0)
    four_points(m)
    category(m, "Website;Element")
    return m


def popup():
    m = WM("popup", "Pop-up", T("Popup", "Pop-up", "Ventana emergente", "Finestra pop-up", "Fenêtre surgissante"),
           T("Ein Fenster, das sich über der Seite öffnet.", "A window that opens over the page.", "Una ventana que se abre sobre la página.",
             "Una finestra che si apre sopra la pagina.", "Une fenêtre qui s'ouvre au-dessus de la page."),
           T("Popup, Overlay, Fenster, Dialog, Hinweis", "pop-up, overlay, window, dialog, notice", "ventana emergente, superposición, diálogo",
             "pop-up, sovrapposizione, finestra, dialogo", "fenêtre surgissante, superposition, dialogue"),
           "Popup 140 x 96 px: kleines Fenster mit Titelleiste und Schließen, dahinter versetzt die Seite.  Visio: „Popup“ (SH-261).",
           140, 96, text=T("Popup", "Pop-up", "Emergente", "Pop-up", "Surgissante"))
    m.look()
    m.cell("ObjType", "1")
    x1, y0 = minus("Width", P(8)), P(8)
    m.geom(sec(poly([(P(8), y0), (P(8), "0"), ("Width", "0"), ("Width", minus("Height", P(8))), (x1, minus("Height", P(8)))], close=False),
               nofill=True, comment="die Seite dahinter"))
    m.geom(box("0", y0, x1, "Height", seed=3))
    m.geom(stroke("0", minus("Height", P(16)), x1, minus("Height", P(16)), comment="die Titelleiste"))
    y = minus("Height", P(8))
    m.geom(strokes([(minus(x1, P(11)), minus(y, P(3)), minus(x1, P(5)), plus(y, P(3))), (minus(x1, P(11)), plus(y, P(3)), minus(x1, P(5)), minus(y, P(3)))],
                   comment="schließen"))
    m.text_box("(Width-User.P*8)*0.5", "(Height+User.P*8-User.P*16)*0.5", minus("Width", P(16)), minus("Height", P(32)), margin=4)
    four_points(m)
    category(m, "Website;Page")
    return m


FRAME_SIZES = [T("Klein", "Small", "Pequeño", "Piccolo", "Petit"), T("Groß", "Large", "Grande", "Grande", "Grand")]


def sitemap_frame():
    m = WM("sitemap_frame", "Site map frame", T("Siteübersichtsrahmen", "Site map frame", "Marco del mapa del sitio", "Cornice della mappa del sito",
                                                "Cadre du plan du site"),
           T("Ein Rahmen mit Titel für eine Websiteübersicht; was Sie hineinlegen, gehört dazu, und er wächst mit. Klein oder groß im Kontextmenü.",
             "A frame with a title for a site map; what you drop into it belongs to it, and it grows with it. Small or large in the shortcut menu.",
             "Un marco con título para un mapa del sitio; lo que coloque dentro le pertenece y crece con ello. Pequeño o grande en el menú contextual.",
             "Una cornice con titolo per una mappa del sito; ciò che vi rilasci ne fa parte e cresce con esso. Piccola o grande nel menu di scelta rapida.",
             "Un cadre avec titre pour un plan du site ; ce que vous y déposez lui appartient, et il s'agrandit avec. Petit ou grand dans le menu contextuel."),
           T("Rahmen, Websiteübersicht, Sitemap, Titel, Bereich", "frame, site map, sitemap, title, area", "marco, mapa del sitio, título",
             "cornice, mappa del sito, titolo", "cadre, plan du site, titre"),
           "Siteübersichtsrahmen 800 x 560 px (klein) oder 1200 x 840 px (groß, Kontextmenü), Titelband 32 px oben.  Ein\n"
           "Container, der mitwächst.  Visio: „Kleiner Siteübersichtsrahmen“, „Großer Siteübersichtsrahmen“ (SH-261) in einem Master.",
           800, 560, text=T("Websiteübersicht", "Site map", "Mapa del sitio", "Mappa del sito", "Plan du site"))
    m.look(bold=True, size=10)
    container(m, heading_edge="Top", heading=P(32), margin=16, resize=1, categories="Website;Frame")
    pad = " " * 9
    a = "Size:  Action = 0\n" + cells5("Menu", T("Größe", "Size", "Tamaño", "Dimensione", "Taille"), pad)
    for k, ((w, h), lab) in enumerate(zip(((800, 560), (1200, 840)), FRAME_SIZES)):
        r = f"Size{k}"
        p = " " * (len(r) + 3)
        a += f"{r}:  Action = SETF(GETREF(Width),\"User.P*{w}\")+SETF(GETREF(Height),\"User.P*{h}\")\n"
        a += f"{p}Checked = AND(ABS(Width/User.P-{w})<0.5,ABS(Height/User.P-{h})<0.5); FlyoutChild = TRUE\n"
        a += cells5("Menu", lab, p)
    m.action(a)
    m.geom(box("0", "0", "Width", "Height", seed=1))
    m.geom(stroke("0", minus("Height", P(32)), "Width", minus("Height", P(32)), comment="unter dem Titelband"))
    m.text_box(P(12), minus("Height", P(16)), minus("Width", P(24)), P(32), locx="0", halign=0)
    four_points(m)
    return m


def gateway():
    m = WM("gateway", "Gateway", T("Gateway", "Gateway", "Pasarela", "Gateway", "Passerelle"),
           T("Der Übergang zu einem anderen System, etwa einem Zahlungsdienst.", "The passage to another system, such as a payment service.",
             "El paso a otro sistema, por ejemplo un servicio de pago.", "Il passaggio a un altro sistema, ad esempio un servizio di pagamento.",
             "Le passage vers un autre système, par exemple un service de paiement."),
           T("Gateway, Übergang, Schnittstelle, externes System, Weiterleitung", "gateway, passage, interface, external system, redirect",
             "pasarela, paso, interfaz, sistema externo", "gateway, passaggio, interfaccia, sistema esterno", "passerelle, passage, interface, système externe"),
           "Gateway 120 x 80 px: Kasten mit Doppelstrich rechts und Pfeil hindurch.  Visio: „Gateway“ (SH-261).", 120, 80,
           text=T("Gateway", "Gateway", "Pasarela", "Gateway", "Passerelle"))
    m.look()
    m.cell("ObjType", "1")
    m.geom(box("0", "0", minus("Width", P(16)), "Height", seed=2))
    m.geom(strokes([(minus("Width", P(22)), P(6), minus("Width", P(22)), minus("Height", P(6))),
                    (minus("Width", P(28)), P(6), minus("Width", P(28)), minus("Height", P(6)))], comment="das Tor"))
    m.geom(stroke(minus("Width", P(40)), P(16), "Width", P(16), comment="der Pfeil"))
    m.geom(sec(poly([(minus("Width", P(6)), P(20)), ("Width", P(16)), (minus("Width", P(6)), P(12))], close=False), nofill=True))
    m.text_box("(Width-User.P*44)*0.5", plus("Height*0.5", P(6)), minus("Width", P(52)), minus("Height", P(28)), margin=2)
    four_points(m)
    category(m, "Website;Page")
    return m


def jump():
    m = WM("jump", "Jump", T("Sprung", "Jump", "Salto", "Salto", "Saut"),
           T("Ein Sprung an eine andere Stelle der Übersicht oder auf eine andere Seite.", "A jump to another place of the map or to another page.",
             "Un salto a otro lugar del mapa o a otra página.", "Un salto in un altro punto della mappa o a un'altra pagina.",
             "Un saut vers un autre endroit du plan ou une autre page."),
           T("Sprung, Verweis, Seitenverweis, weiter, Link", "jump, reference, off-page reference, continue, link", "salto, referencia, vínculo",
             "salto, riferimento, collegamento", "saut, renvoi, lien"),
           "Sprung 48 x 48 px: Kreis mit Bogenpfeil, der Name darunter.  Visio: „Jump“ (SH-261).", 48, 48,
           text=T("Sprung", "Jump", "Salto", "Salto", "Saut"))
    m.look(size=7)
    m.cell("LockAspect", "1")
    m.cell("ObjType", "1")
    m.geom(circle("Width*0.5", "Height*0.5", "Width*0.5"))
    m.geom(sec([moveto("Width*0.25", "Height*0.35"), arcto("Width*0.72", "Height*0.42", "-Height*0.22")], nofill=True, comment="der Bogenpfeil"))
    m.geom(sec(poly([("Width*0.6", "Height*0.36"), ("Width*0.72", "Height*0.42"), ("Width*0.74", "Height*0.3")], close=False), nofill=True))
    m.text_box("Width*0.5", "0", "Width*3", P(16), locy="TxtHeight", valign=0)
    four_points(m)
    category(m, "Website;Page")
    return m


def cloud():
    m = WM("cloud", "Web cloud", T("Cloud", "Cloud", "Nube", "Cloud", "Nuage"),
           T("Eine Wolke für das Internet oder einen Dienst in der Cloud.", "A cloud for the internet or a service in the cloud.",
             "Una nube para Internet o un servicio en la nube.", "Una nuvola per Internet o un servizio nel cloud.",
             "Un nuage pour Internet ou un service dans le cloud."),
           T("Cloud, Wolke, Internet, Dienst, extern", "cloud, internet, service, external", "nube, Internet, servicio",
             "cloud, nuvola, Internet, servizio", "nuage, cloud, Internet, service"),
           "Cloud 160 x 100 px: Wolkenumriss aus Bögen, der Text in der Mitte.  Visio: „Cloud“ (SH-261).", 160, 100,
           text=T("Internet", "Internet", "Internet", "Internet", "Internet"))
    m.look()
    m.cell("ObjType", "1")
    pts = [(0.18, 0.18), (0.5, 0.1), (0.84, 0.18), (0.94, 0.5), (0.76, 0.84), (0.46, 0.9), (0.16, 0.74), (0.06, 0.44)]
    bows = [0.1, 0.1, 0.14, 0.16, 0.16, 0.16, 0.14, 0.12]
    rows = [moveto(f"Width*{n(pts[0][0])}", f"Height*{n(pts[0][1])}")]
    for k in range(len(pts)):
        x, y = pts[(k + 1) % len(pts)]
        rows.append(arcto(f"Width*{n(x)}", f"Height*{n(y)}", f"Height*{n(bows[k])}"))
    m.geom(sec(rows, comment="die Wolke"))
    m.text_box("Width*0.5", "Height*0.5", "Width*0.6", "Height*0.5")
    four_points(m)
    category(m, "Website;Page")
    return m


# ------------------------------------------------------------------------------- per folder

def masters(folder):
    """the masters this module gives the folder, in order"""
    if folder == "web_concept":
        return [home_page(), web_page(), page_group(), form_page(), flow_one_way(), flow_two_way(), main_object(), page_element(), popup(),
                group_frame(), sitemap_frame(), gateway(), jump(), cloud()], {}
    return [], {}

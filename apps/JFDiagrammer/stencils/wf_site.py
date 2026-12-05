#!/usr/bin/env python3
# wf_site.py -- (JD39) the conceptual website shapes (SH-261): pages, page groups, forms and the data
# flows between them, in the grey of the wireframes.  Used by make_wireframe.py; not a generator
# itself.  Pages are 150 x 100 px (30 x 20 mm, US 1.2 x 0.8 in), placeable (ObjType 1: connectors
# route around them); flows are dynamic connectors with fixed line ends (Visio's numbers).

from wf_common import (WM, WPart, T, P, px, q, n, LANGS, plus, minus, box, stroke, strokes, circle, pill, tri, chevron, cross,
                       sec, poly, moveto, lineto, arcto, rgb, four_points, category, cells5, control,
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


# ------------------------------------------------------------------------------- per folder

def masters(folder):
    """the masters this module gives the folder, in order"""
    if folder == "web_concept":
        return [home_page(), web_page(), page_group(), form_page(), flow_one_way(), flow_two_way()], {}
    return [], {}

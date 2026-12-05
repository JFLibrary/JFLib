#!/usr/bin/env python3
# make_web_templates.py -- (JD39) writes the templates of the wireframes and web sites with their starter
# diagrams: Web-Drahtmodell (templates/wireframe_web) and App-Drahtmodell (templates/wireframe_mobile),
# VL-73; Websiteübersicht (templates/website_map) and Konzeptionelle Website (templates/website_concept),
# VL-74.  Deterministic; run it after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/templates/make_web_templates.py
#
# Why a generator: every text is in five languages and every place has its US form; the shapes of the
# wireframes are measured in pixels (1 px = 0.2 mm, US 0.008 in, stencils/wf_common.py), so a place
# inside a frame is written once in pixels and turned into both measures here.

import os

HERE = os.path.dirname(os.path.abspath(__file__))
LANGS = ("de", "en", "es", "it", "fr")
GEN = "# Erzeugt von templates/make_web_templates.py (JD39) -- nicht von Hand ändern.\n"
PX_MM = 0.2
PX_IN = 0.008


def T(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


def tr(table, key):
    return "".join(f"{key}.{l}: {table[l]}\n" for l in LANGS)


def num(x):
    s = f"{x:.4f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def texts(table):
    q = {l: table[l].replace('"', '""') for l in LANGS}
    return ("        " + "; ".join(f'Text.{l} = "{q[l]}"' for l in LANGS[:3]) + "\n        "
            + "; ".join(f'Text.{l} = "{q[l]}"' for l in LANGS[3:]) + "\n")


class Frame:
    """a place on the page given in both measures: (x mm, y mm) and (x in, y in) of the frame's top left
    corner inside; px() turns pixels from there into PinX/PinY lines"""

    def __init__(self, mm, inch):
        self.mm, self.inch = mm, inch

    def pin(self, x, y):
        return (f"PinX = {num(self.mm[0] + x * PX_MM)} mm; PinY = {num(self.mm[1] - y * PX_MM)} mm; "
                f"PinX.us = {num(self.inch[0] + x * PX_IN)} in; PinY.us = {num(self.inch[1] - y * PX_IN)} in")


def size(w, h=None):
    """a size in pixels as Width/Height lines (h None: only the width)"""
    s = f"Width = {num(w * PX_MM)} mm; Width.us = {num(w * PX_IN)} in"
    if h is not None:
        s += f"; Height = {num(h * PX_MM)} mm; Height.us = {num(h * PX_IN)} in"
    return s


def at(mm, inch):
    return f"PinX = {num(mm[0])} mm; PinY = {num(mm[1])} mm; PinX.us = {num(inch[0])} in; PinY.us = {num(inch[1])} in"


def shape(key, stencil, master, place, text=None, extra=()):
    out = f'{(key + ":").ljust(8)} Stencil = "{stencil}"; Master = "{master}"\n'
    out += f"         {place}\n"
    for e in extra:
        out += f"         {e}\n"
    if text:
        out += texts(text)
    return out


def link(key, a, b, text=None, stencil=None, master=None):
    if master:
        out = f'{(key + ":").ljust(8)} Stencil = "{stencil}"; Master = "{master}"; From = "{a}"; To = "{b}"\n'
    else:
        out = f'{(key + ":").ljust(8)} From = "{a}"; To = "{b}"\n'
    if text:
        out += texts(text)
    return out


def tip(key, mm, inch, text, w=(70, 2.75), h=(18, 0.7)):
    return (f'{(key + ":").ljust(8)} Stencil = "callouts"; Master = "Tip"; Tip = TRUE\n'
            f"         {at(mm, inch)}\n"
            f"         Width = {w[0]} mm; Height = {h[0]} mm; Width.us = {w[1]} in; Height.us = {h[1]} in\n" + texts(text))


def template_txt(key, file, comment, names, desc, order, stencils, starters, page=None, active=None):
    out = GEN + "".join(f"# {l}\n" for l in comment.strip("\n").splitlines())
    out += f"template: {key}\nfile: {file}\n" + tr(names, "name") + tr(desc, "description")
    out += f"category: software\norder: {order}\nstencils: {', '.join(stencils)}\n"
    if active:
        out += f"active: {active}\n"
    out += "starters: " + ", ".join(s[0] for s in starters) + "\n"
    if page:
        out += "\n[PageSheet]\n" + page
    return out


def starter_txt(key, names, desc, shapes):
    return GEN + f"starter: {key}\n" + tr(names, "name") + tr(desc, "description") + "\n[Shapes]\n" + shapes


WEB_STENCILS = ["wf_web_containers", "wf_web_nav", "wf_web_controls", "wf_web_text", "wf_web_media", "wf_icons", "wf_media_icons", "wf_pointers"]
MOBILE_STENCILS = ["wf_mobile_containers", "wf_mobile_nav", "wf_mobile_controls", "wf_mobile_text", "wf_mobile_media", "wf_icons", "wf_media_icons",
                   "wf_pointers"]

# ---------------------------------------------------------------- Web-Drahtmodell (VL-73)

# the browser: 1280 x 800 px, centred on A4 (297 x 210 mm) and Letter (11 x 8.5 in) landscape, its top 18 mm (0.7 in) below the paper's
B_MM = (148.5, 192.0 - 80.0)
B_IN = (5.5, 7.8 - 3.2)
# the inside: below the browser's bar of 76 px
WEB = Frame((148.5 - 128.0, 192.0 - 76 * PX_MM), (5.5 - 5.12, 7.8 - 76 * PX_IN))
W = "wf_web_containers"


def web_shapes():
    s = shape("browser", W, "Web browser", at(B_MM, B_IN),
              T("https://www.beispiel.de/kontakt", "https://www.example.com/contact", "https://www.ejemplo.es/contacto", "https://www.esempio.it/contatti",
                "https://www.exemple.fr/contact"))
    inside = ['In = "browser"']
    s += shape("logo", "wf_web_text", "Logo", WEB.pin(84, 40), T("Muster", "Sample", "Ejemplo", "Esempio", "Exemple"), inside)
    s += shape("nav", "wf_web_nav", "Horizontal navigation", WEB.pin(960, 40), None, inside + ['Actions = "Active5"'])
    s += shape("crumbs", "wf_web_nav", "Breadcrumb", WEB.pin(264, 100), None, inside)
    s += shape("side", "wf_web_nav", "Vertical navigation", WEB.pin(124, 128), None, inside)
    s += shape("title", "wf_web_text", "Title", WEB.pin(416, 140), T("Kontakt", "Contact", "Contacto", "Contatti", "Contact"), inside)
    s += shape("intro", "wf_web_text", "Paragraph", WEB.pin(416, 200),
               T("Schreiben Sie uns. Wir antworten in der Regel innerhalb eines Werktags.",
                 "Write to us. We usually reply within one working day.", "Escríbanos. Normalmente respondemos en un día laborable.",
                 "Scriveteci. Di solito rispondiamo entro un giorno lavorativo.", "Écrivez-nous. Nous répondons en général sous un jour ouvré."), inside)
    s += shape("l_name", "wf_web_text", "Text label", WEB.pin(356, 222), T("Name", "Name", "Nombre", "Nome", "Nom"), inside)
    s += shape("f_name", "wf_web_text", "Text field", WEB.pin(376, 252), T("Ihr Name", "Your name", "Su nombre", "Il vostro nome", "Votre nom"), inside)
    s += shape("l_mail", "wf_web_text", "Text label", WEB.pin(356, 288), T("E-Mail", "Email", "Correo electrónico", "E-mail", "E-mail"), inside)
    s += shape("f_mail", "wf_web_text", "Text field", WEB.pin(376, 318),
               T("name@beispiel.de", "name@example.com", "nombre@ejemplo.es", "nome@esempio.it", "nom@exemple.fr"), inside)
    s += shape("l_msg", "wf_web_text", "Text label", WEB.pin(356, 354), T("Nachricht", "Message", "Mensaje", "Messaggio", "Message"), inside)
    s += shape("f_msg", "wf_web_text", "Text editor", WEB.pin(416, 424), None, inside + [size(320, 120)])
    s += shape("agree", "wf_web_controls", "Check box", WEB.pin(416, 504),
               T("Ich stimme der Datenschutzerklärung zu", "I agree to the privacy policy", "Acepto la política de privacidad",
                 "Accetto l'informativa sulla privacy", "J'accepte la politique de confidentialité"), inside + [size(320, 24)])
    s += shape("send", "wf_web_controls", "Button", WEB.pin(316, 546), T("Senden", "Send", "Enviar", "Invia", "Envoyer"), inside + ['Actions = "Look1"'])
    s += shape("card", "wf_mobile_containers", "Image and text card", WEB.pin(920, 300), None, inside)
    s += shape("footer", W, "Footer", WEB.pin(640, 664), None, inside)
    s += tip("tip", (243.0, 16.0), (9.2, 0.6),
             T("Tipp: Legen Sie Shapes auf den Browser, sie gehören dann zu ihm. Zustände ändern Sie im Kontextmenü. Diesen Hinweis können Sie löschen.",
               "Tip: Drop shapes onto the browser; they then belong to it. Change states from the shortcut menu. You can delete this note.",
               "Consejo: coloque formas sobre el explorador; entonces le pertenecen. Cambie los estados en el menú contextual. Puede eliminar esta nota.",
               "Suggerimento: rilasciare le forme sul browser; ne fanno così parte. Gli stati si cambiano dal menu di scelta rapida. È possibile eliminare questa nota.",
               "Conseil : déposez des formes sur le navigateur ; elles lui appartiennent alors. Changez les états dans le menu contextuel. Vous pouvez supprimer cette note."),
             w=(90, 3.5), h=(16, 0.6))
    return s


WEB_STARTER = ("contact", T("Beispiel: Kontaktseite", "Sample: contact page", "Ejemplo: página de contacto", "Esempio: pagina contatti",
                            "Exemple : page de contact"),
               T("Ein Browser mit Logo, Menü, Brotkrumen, Seitenmenü, Formular, Karte und Fußzeile, zum Abwandeln.",
                 "A browser with logo, menu, breadcrumbs, side menu, form, card and footer, to adapt.",
                 "Un explorador con logotipo, menú, ruta de navegación, menú lateral, formulario, tarjeta y pie de página, para adaptar.",
                 "Un browser con logo, menu, percorso, menu laterale, modulo, scheda e piè di pagina, da adattare.",
                 "Un navigateur avec logo, menu, fil d'Ariane, menu latéral, formulaire, carte et pied de page, à adapter."), web_shapes())

# ---------------------------------------------------------------- App-Drahtmodell (VL-73)

M = "wf_mobile_containers"
# three screens of 360 x 640 px side by side; their tops 24 mm (0.9 in) below the paper's
SCREENS_MM = [20.5, 112.5, 204.5]
SCREENS_IN = [0.58, 4.06, 7.54]
TOP_MM, TOP_IN = 186.0, 7.6


def screen(k):
    return Frame((SCREENS_MM[k], TOP_MM), (SCREENS_IN[k], TOP_IN))


def mobile_shapes():
    s = ""
    titles = [T("Einkaufsliste", "Shopping list", "Lista de la compra", "Lista della spesa", "Liste de courses"),
              T("Anmelden", "Sign in", "Iniciar sesión", "Accedi", "Connexion"),
              T("Produkt", "Product", "Producto", "Prodotto", "Produit")]
    for k in range(3):
        f = screen(k)
        s += shape(f"screen{k + 1}", M, "Mobile screen", f.pin(180, 320), titles[k])
    a, b, c = screen(0), screen(1), screen(2)
    i1, i2, i3 = ['In = "screen1"'], ['In = "screen2"'], ['In = "screen3"']
    # 1: a list
    s += shape("bar1", "wf_mobile_nav", "Status bar", a.pin(180, 12), None, i1)
    s += shape("top1", "wf_mobile_nav", "Top app bar", a.pin(180, 52), T("Einkauf", "Shopping", "Compra", "Spesa", "Courses"), i1)
    s += shape("search", "wf_mobile_controls", "Search bar", a.pin(180, 108), None, i1 + [size(328, 40)])
    for j in range(4):
        s += shape(f"item{j + 1}", M, "List item with icon", a.pin(180, 164 + 56 * j), None, i1)
    s += shape("tabs1", "wf_mobile_nav", "Bottom navigation", a.pin(180, 612), None, i1)
    s += shape("tap", "wf_pointers", "Tap", a.pin(300, 196))
    # 2: a form
    s += shape("bar2", "wf_mobile_nav", "Status bar", b.pin(180, 12), None, i2)
    s += shape("head2", "wf_mobile_text", "Title", b.pin(180, 72), T("Anmelden", "Sign in", "Iniciar sesión", "Accedi", "Connexion"), i2)
    s += shape("l_mail", "wf_mobile_text", "Text label", b.pin(120, 128), T("E-Mail", "Email", "Correo electrónico", "E-mail", "E-mail"), i2)
    s += shape("f_mail", "wf_mobile_text", "Text field", b.pin(180, 158),
               T("name@beispiel.de", "name@example.com", "nombre@ejemplo.es", "nome@esempio.it", "nom@exemple.fr"), i2 + [size(320, 40)])
    s += shape("l_pw", "wf_mobile_text", "Text label", b.pin(120, 208), T("Kennwort", "Password", "Contraseña", "Password", "Mot de passe"), i2)
    s += shape("f_pw", "wf_mobile_text", "Password field", b.pin(180, 238), None, i2 + [size(320, 40)])
    s += shape("stay", "wf_mobile_controls", "Toggle switch", b.pin(42, 296),
               T("Angemeldet bleiben", "Stay signed in", "Mantener la sesión", "Resta connesso", "Rester connecté"), i2)
    s += shape("go", "wf_mobile_controls", "Button", b.pin(180, 352), T("Anmelden", "Sign in", "Iniciar sesión", "Accedi", "Connexion"),
               i2 + [size(320, 44), 'Actions = "Look1"'])
    s += shape("forgot", "wf_mobile_text", "Text link", b.pin(100, 404),
               T("Kennwort vergessen?", "Forgot your password?", "¿Ha olvidado la contraseña?", "Password dimenticata?", "Mot de passe oublié ?"),
               i2 + [size(160, 20)])
    # 3: a product
    s += shape("bar3", "wf_mobile_nav", "Status bar", c.pin(180, 12), None, i3)
    s += shape("top3", "wf_mobile_nav", "Top app bar", c.pin(180, 52), T("Schuhe", "Shoes", "Zapatos", "Scarpe", "Chaussures"), i3)
    s += shape("photos", "wf_mobile_media", "Carousel", c.pin(180, 180), None, i3)
    s += shape("name", "wf_mobile_text", "Title", c.pin(180, 304), T("Wanderschuh", "Hiking boot", "Bota de montaña", "Scarpone", "Chaussure de randonnée"),
               i3 + [size(320, 40)])
    s += shape("stars", "wf_mobile_text", "Rating", c.pin(80, 340), None, i3)
    s += shape("about", "wf_mobile_text", "Paragraph", c.pin(180, 404), None, i3 + [size(320, 80)])
    s += shape("buy", "wf_mobile_controls", "Button", c.pin(180, 480),
               T("In den Warenkorb", "Add to basket", "Añadir a la cesta", "Aggiungi al carrello", "Ajouter au panier"), i3 + [size(320, 44), 'Actions = "Look1"'])
    s += shape("tabs3", "wf_mobile_nav", "Bottom navigation", c.pin(180, 612), None, i3)
    s += tip("tip", (148.5, 24.0), (5.5, 0.9),
             T("Tipp: Was Sie auf einen Bildschirm legen, gehört zu ihm. Die Größe des Bildschirms wählen Sie im Kontextmenü. Diesen Hinweis können Sie löschen.",
               "Tip: What you drop on a screen belongs to it. Choose the screen size from the shortcut menu. You can delete this note.",
               "Consejo: lo que coloque en una pantalla le pertenece. Elija el tamaño de la pantalla en el menú contextual. Puede eliminar esta nota.",
               "Suggerimento: ciò che rilasci su uno schermo ne fa parte. Le dimensioni dello schermo si scelgono dal menu di scelta rapida. È possibile eliminare questa nota.",
               "Conseil : ce que vous déposez sur un écran lui appartient. Choisissez la taille de l'écran dans le menu contextuel. Vous pouvez supprimer cette note."),
             w=(110, 4.3), h=(14, 0.55))
    return s


MOBILE_STARTER = ("app", T("Beispiel: App", "Sample: app", "Ejemplo: aplicación", "Esempio: app", "Exemple : application"),
                  T("Drei Bildschirme einer Einkaufs-App: Liste, Anmeldung und Produkt, zum Abwandeln.",
                    "Three screens of a shopping app: list, sign-in and product, to adapt.",
                    "Tres pantallas de una aplicación de compras: lista, inicio de sesión y producto, para adaptar.",
                    "Tre schermate di un'app per lo shopping: elenco, accesso e prodotto, da adattare.",
                    "Trois écrans d'une application d'achat : liste, connexion et produit, à adapter."), mobile_shapes())

# ---------------------------------------------------------------- Websiteübersicht (VL-74)

C = "web_concept"
S = "web_sitemap"


def mm_in(x, y):
    """a place in mm on A4 landscape and the same on Letter landscape (inches, scaled to the width)"""
    return at((x, y), (x / 297 * 11, y / 210 * 8.5))


def map_shapes():
    s = shape("home", C, "Home page", mm_in(148.5, 168), None)
    level2 = [("prod", "Page group", 48.5, T("Produkte", "Products", "Productos", "Prodotti", "Produits")),
              ("svc", "Site page", 115, T("Service", "Service", "Servicio", "Assistenza", "Service")),
              ("about", "Site page", 181.5, T("Über uns", "About us", "Quiénes somos", "Chi siamo", "À propos")),
              ("contact", "Form page", 248, T("Kontakt", "Contact", "Contacto", "Contatti", "Contact"))]
    for key, master, x, text in level2:
        s += shape(key, C, master, mm_in(x, 125), text)
    for key, x, text in (("faq", 98, T("FAQ", "FAQ", "Preguntas", "FAQ", "FAQ")), ("dl", 132, T("Downloads", "Downloads", "Descargas", "Download",
                                                                                               "Téléchargements"))):
        s += shape(key, C, "Site page", mm_in(x, 80), text)
    # under the page group's bottom point (6 px left of its middle: the pages behind it stand out to the right)
    s += shape("catalog", S, "Database", mm_in(47.3, 80), T("Katalog", "Catalogue", "Catálogo", "Catalogo", "Catalogue"))
    s += shape("customers", S, "Database", mm_in(248, 80), T("Kunden", "Customers", "Clientes", "Clienti", "Clients"))
    for key, a, b in (("l1", "home", "prod"), ("l2", "home", "svc"), ("l3", "home", "about"), ("l4", "home", "contact"), ("l5", "svc", "faq"),
                      ("l6", "svc", "dl")):
        s += link(key, a, b)
    s += link("f1", "catalog", "prod", None, C, "One-way data flow")
    s += link("f2", "contact", "customers", None, C, "Two-way data flow")
    for k, (master, text) in enumerate((("HTML page", "index.html"), ("Style sheet", "style.css"), ("Bitmap graphic", "logo.png"),
                                        ("Search page", "suche"))):
        s += shape(f"file{k + 1}", S, master, mm_in(30 + 28 * k, 32), {l: text for l in LANGS})
    s += tip("tip", (225.0, 30.0), (8.35, 1.2),
             T("Tipp: Verbinden Sie Seiten mit Verbindern; Datenflüsse zeigen, woher die Inhalte kommen. Diesen Hinweis können Sie löschen.",
               "Tip: Connect pages with connectors; data flows show where the content comes from. You can delete this note.",
               "Consejo: conecte las páginas con conectores; los flujos de datos muestran de dónde viene el contenido. Puede eliminar esta nota.",
               "Suggerimento: collegare le pagine con i connettori; i flussi di dati mostrano da dove viene il contenuto. È possibile eliminare questa nota.",
               "Conseil : reliez les pages par des connecteurs ; les flux de données montrent d'où vient le contenu. Vous pouvez supprimer cette note."),
             w=(80, 3.1), h=(18, 0.7))
    return s


MAP_STARTER = ("sample", T("Beispiel: Firmenwebsite", "Sample: company web site", "Ejemplo: sitio de empresa", "Esempio: sito aziendale",
                           "Exemple : site d'entreprise"),
               T("Die Seiten einer Firmenwebsite als Baum, mit Datenquellen und Dateien, zum Abwandeln.",
                 "The pages of a company web site as a tree, with data sources and files, to adapt.",
                 "Las páginas de un sitio de empresa como árbol, con fuentes de datos y archivos, para adaptar.",
                 "Le pagine di un sito aziendale come albero, con fonti di dati e file, da adattare.",
                 "Les pages d'un site d'entreprise en arbre, avec sources de données et fichiers, à adapter."), map_shapes())

# ---------------------------------------------------------------- Konzeptionelle Website (VL-74)


def concept_shapes():
    s = shape("net", C, "Web cloud", mm_in(35, 150), None)
    s += shape("home", C, "Home page", mm_in(90, 150), None)
    s += shape("news", C, "Pop-up", mm_in(90, 105), T("Newsletter", "Newsletter", "Boletín", "Newsletter", "Newsletter"))
    s += shape("shop", C, "Site group", mm_in(185, 130), T("Shop", "Shop", "Tienda", "Negozio", "Boutique"),
               ["Width = 120 mm; Height = 90 mm; Width.us = 4.7 in; Height.us = 3.55 in"])
    s += shape("prod", C, "Page group", mm_in(155, 145), T("Produkte", "Products", "Productos", "Prodotti", "Produits"), ['In = "shop"'])
    s += shape("cart", C, "Site page", mm_in(215, 145), T("Warenkorb", "Basket", "Cesta", "Carrello", "Panier"), ['In = "shop"'])
    s += shape("pay", C, "Form page", mm_in(215, 105), T("Kasse", "Checkout", "Caja", "Cassa", "Caisse"), ['In = "shop"'])
    s += shape("psp", C, "Gateway", mm_in(275, 60), T("Zahlungsdienst", "Payment service", "Servicio de pago", "Servizio di pagamento",
                                                       "Service de paiement"))
    s += shape("legal", C, "Jump", mm_in(35, 60), T("Impressum", "Legal notice", "Aviso legal", "Note legali", "Mentions légales"))
    s += link("f1", "net", "home", None, C, "One-way data flow")
    s += link("f2", "home", "prod", None, C, "One-way data flow")
    s += link("f3", "prod", "cart", None, C, "One-way data flow")
    s += link("f4", "cart", "pay", None, C, "One-way data flow")
    s += link("f5", "pay", "psp", None, C, "Two-way data flow")
    s += link("f6", "home", "news", None, C, "One-way data flow")
    s += tip("tip", (120.0, 30.0), (4.45, 1.2),
             T("Tipp: Legen Sie Seiten in die Gruppe, sie wächst mit. Seitenelemente zeigen, was auf einer Seite steht. Diesen Hinweis können Sie löschen.",
               "Tip: Drop pages into the group; it grows with them. Page elements show what is on a page. You can delete this note.",
               "Consejo: coloque páginas en el grupo; crece con ellas. Los elementos de página muestran lo que hay en una página. Puede eliminar esta nota.",
               "Suggerimento: rilasciare le pagine nel gruppo; cresce con esse. Gli elementi di pagina mostrano cosa c'è in una pagina. È possibile eliminare questa nota.",
               "Conseil : déposez des pages dans le groupe ; il s'agrandit avec elles. Les éléments de page montrent ce qu'une page contient. Vous pouvez supprimer cette note."),
             w=(90, 3.5), h=(18, 0.7))
    return s


CONCEPT_STARTER = ("sample", T("Beispiel: Onlineshop", "Sample: online shop", "Ejemplo: tienda en línea", "Esempio: negozio online",
                               "Exemple : boutique en ligne"),
                   T("Der Weg durch einen Onlineshop bis zum Zahlungsdienst, als Seiten und Datenflüsse, zum Abwandeln.",
                     "The way through an online shop to the payment service, as pages and data flows, to adapt.",
                     "El recorrido por una tienda en línea hasta el servicio de pago, como páginas y flujos de datos, para adaptar.",
                     "Il percorso in un negozio online fino al servizio di pagamento, come pagine e flussi di dati, da adattare.",
                     "Le parcours d'une boutique en ligne jusqu'au service de paiement, en pages et flux de données, à adapter."), concept_shapes())

# ---------------------------------------------------------------- the templates

TEMPLATES = [
    ("wireframe_web", template_txt(
        "Web Wireframe", "wireframe_web",
        "Web-Drahtmodell (JD39, VL-73): Seiten einer Website als Drahtmodell mit den Web-Schablonen, A4 bzw. Letter quer.\n"
        "Startdiagramm: eine Kontaktseite im Browser.  Quellformat: ../README.md",
        T("Web-Drahtmodell", "Web wireframe", "Esquema de página web", "Wireframe web", "Maquette web"),
        T("Seiten einer Website als Drahtmodell: Browser, Navigation, Steuerelemente, Text und Medien in Graustufen.",
          "Pages of a web site as a wireframe: browser, navigation, controls, text and media in greyscale.",
          "Páginas de un sitio web como esquema: explorador, navegación, controles, texto y multimedia en escala de grises.",
          "Pagine di un sito come wireframe: browser, navigazione, controlli, testo e media in scala di grigi.",
          "Pages d'un site web en maquette : navigateur, navigation, contrôles, texte et médias en niveaux de gris."),
        94, WEB_STENCILS, [WEB_STARTER]), [WEB_STARTER]),
    ("wireframe_mobile", template_txt(
        "Mobile Wireframe", "wireframe_mobile",
        "App-Drahtmodell (JD39, VL-73): Bildschirme einer App als Drahtmodell mit den Mobil-Schablonen, A4 bzw. Letter quer.\n"
        "Startdiagramm: drei Bildschirme einer Einkaufs-App.  Quellformat: ../README.md",
        T("App-Drahtmodell", "Mobile wireframe", "Esquema de aplicación móvil", "Wireframe mobile", "Maquette mobile"),
        T("Bildschirme einer App als Drahtmodell: Telefon- und Tablet-Rahmen, Navigation, Steuerelemente, Text und Medien in Graustufen.",
          "Screens of an app as a wireframe: phone and tablet frames, navigation, controls, text and media in greyscale.",
          "Pantallas de una aplicación como esquema: marcos de teléfono y tableta, navegación, controles, texto y multimedia en escala de grises.",
          "Schermate di un'app come wireframe: cornici di telefono e tablet, navigazione, controlli, testo e media in scala di grigi.",
          "Écrans d'une application en maquette : cadres de téléphone et de tablette, navigation, contrôles, texte et médias en niveaux de gris."),
        95, MOBILE_STENCILS, [MOBILE_STARTER]), [MOBILE_STARTER]),
    ("website_map", template_txt(
        "Web Site Map", "website_map",
        "Websiteübersicht (JD39, VL-74): die Seiten und Inhalte einer Website als Baum, A4 bzw. Letter quer, Verbinder wie im\n"
        "Organigramm (RouteStyle 3).  Startdiagramm: eine Firmenwebsite.  Quellformat: ../README.md",
        T("Websiteübersicht", "Web site map", "Mapa del sitio web", "Mappa del sito web", "Plan du site web"),
        T("Die Seiten und Inhalte einer Website als Baum: Seiten, Dateien, Datenbanken und Dienste.",
          "The pages and contents of a web site as a tree: pages, files, databases and services.",
          "Las páginas y contenidos de un sitio web como árbol: páginas, archivos, bases de datos y servicios.",
          "Le pagine e i contenuti di un sito web come albero: pagine, file, database e servizi.",
          "Les pages et contenus d'un site web en arbre : pages, fichiers, bases de données et services."),
        96, ["web_sitemap", "web_concept", "connectors"], [MAP_STARTER], page="RouteStyle = 3\n", active="web_concept"), [MAP_STARTER]),
    ("website_concept", template_txt(
        "Conceptual Web Site", "website_concept",
        "Konzeptionelle Website (JD39, VL-74): Aufbau und Datenflüsse einer geplanten Website, A4 bzw. Letter quer.\n"
        "Startdiagramm: ein Onlineshop.  Quellformat: ../README.md",
        T("Konzeptionelle Website", "Conceptual web site", "Sitio web conceptual", "Sito web concettuale", "Site web conceptuel"),
        T("Aufbau und Datenflüsse einer geplanten Website: Seiten, Gruppen, Formulare, Übergänge zu anderen Systemen.",
          "Structure and data flows of a planned web site: pages, groups, forms, passages to other systems.",
          "Estructura y flujos de datos de un sitio web previsto: páginas, grupos, formularios, pasos a otros sistemas.",
          "Struttura e flussi di dati di un sito previsto: pagine, gruppi, moduli, passaggi verso altri sistemi.",
          "Structure et flux de données d'un site web prévu : pages, groupes, formulaires, passages vers d'autres systèmes."),
        97, ["web_concept", "web_sitemap"], [CONCEPT_STARTER]), [CONCEPT_STARTER]),
]


def main():
    for folder, tpl, starters in TEMPLATES:
        d = os.path.join(HERE, folder)
        os.makedirs(d, exist_ok=True)
        files = {"template.txt": tpl}
        for key, names, desc, shapes in starters:
            files[f"{key}.starter"] = starter_txt(key, names, desc, shapes)
        for name, body in files.items():
            with open(os.path.join(d, name), "w", encoding="utf-8", newline="\n") as f:
                f.write(body)
        for name in os.listdir(d):
            if name.endswith(".starter") and name not in files:
                os.remove(os.path.join(d, name))
        print(f"wrote {len(files)} files to templates/{folder}")


if __name__ == "__main__":
    main()

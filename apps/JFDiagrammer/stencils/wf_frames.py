#!/usr/bin/env python3
# wf_frames.py -- (JD39) frames, containers, cards and media of the wireframe stencils (SH-230,
# SH-231, SH-237, SH-238).  Used by make_wireframe.py; not a generator itself.  The look and the
# units: wf_common.py.
#
# Device and browser frames are JD10 containers of a fixed size (msvSDContainerResize 0): a shape
# dropped onto the screen belongs to it and moves with it.  Their size is one of the usual screen
# sizes, chosen in the context menu (Bildschirmgröße): the rows write Width and Height as formulas
# of User.P (SETF, both measures alike); Querformat swaps them.  Containers, windows and dialogs
# grow with their members (resize 1).  Cards are groups whose image, title and text are parts: a
# second click edits a text.

from wf_common import (WM, WPart, T, P, px, q, n, LANGS, plus, minus, box, stroke, strokes, circle, pill, tri, chevron, cross,
                       sec, poly, moveto, lineto, arcto, hide_or, rgb, pick, prop_list, prop_bool, prop_num, act_list,
                       act_numbers, act_toggle, control, four_points, category, container, cells5,
                       INK, LINE, MID, SOFT, PALE, WHITE, DARK)
from wf_controls import text_only


SIZE_L = T("Bildschirmgröße", "Screen size", "Tamaño de pantalla", "Dimensioni schermo", "Taille d'écran")
LANDSCAPE_L = T("Querformat", "Landscape", "Horizontal", "Orizzontale", "Paysage")

PHONES = [(320, 480), (320, 533), (360, 640), (360, 800), (375, 667), (390, 844), (412, 915)]
TABLETS = [(600, 960), (768, 1024), (800, 1280), (834, 1194)]
DESKTOPS = [(1024, 768), (1280, 800), (1366, 768), (1440, 900), (1920, 1080)]


def sizes_menu(m, sizes, portrait=True):
    """the context menu Bildschirmgröße › w × h (Checked at that size, either orientation) and
    Querformat (swaps width and height)"""
    pad = " " * 9
    s = "Size:  Action = 0\n" + cells5("Menu", SIZE_L, pad)
    for k, (w, h) in enumerate(sizes):
        r = f"Size{k}"
        p = " " * (len(r) + 3)
        a, b = (w, h) if portrait else (w, h)
        s += (f"{r}:  Action = IF(Width>Height,SETF(GETREF(Width),\"User.P*{b}\")+SETF(GETREF(Height),\"User.P*{a}\"),"
              f"SETF(GETREF(Width),\"User.P*{a}\")+SETF(GETREF(Height),\"User.P*{b}\"))\n")
        s += (f"{p}Checked = OR(AND(ABS(Width/User.P-{a})<0.5,ABS(Height/User.P-{b})<0.5),"
              f"AND(ABS(Width/User.P-{b})<0.5,ABS(Height/User.P-{a})<0.5)); FlyoutChild = TRUE\n")
        s += cells5("Menu", {l: f"{w} × {h}" for l in LANGS}, p)
    s += "Landscape:  Action = SETF(GETREF(Width),\"User.P*\"&User.Hpx)+SETF(GETREF(Height),\"User.P*\"&User.Wpx)\n"
    s += "            Checked = Width>Height\n"
    s += cells5("Menu", LANDSCAPE_L, " " * 12)
    m.action(s)
    m.user("Wpx", "ROUND(Width/User.P,0)", comment="die Größe in Pixeln (Bildschirmgröße)")
    m.user("Hpx", "ROUND(Height/User.P,0)")


def caption_above(m, size=8):
    """the text above the frame: the name of the screen"""
    m.text_box("0", plus("Height", P(6)), "Width", P(22), locx="0", locy="0", valign=2, halign=0)
    m.char_rows = [{"Color": INK, "Size": f"{size} pt", "Style": "1"}]


# ------------------------------------------------------------------------------- frames

def mobile_screen():
    m = WM("mobile_screen", "Mobile screen", T("Mobiler Bildschirm", "Mobile screen", "Pantalla móvil", "Schermo mobile", "Écran mobile"),
           T("Der Bildschirm eines Telefons in einer üblichen Größe; was Sie darauf ablegen, gehört dazu. Größe und Querformat im Kontextmenü.",
             "A phone screen in a usual size; what you drop on it belongs to it. Size and landscape are in the shortcut menu.",
             "La pantalla de un teléfono en un tamaño habitual; lo que coloque encima le pertenece. Tamaño y horizontal en el menú contextual.",
             "Lo schermo di un telefono in una dimensione consueta; ciò che vi rilasci ne fa parte. Dimensioni e orizzontale nel menu di scelta rapida.",
             "L'écran d'un téléphone dans une taille usuelle ; ce que vous y déposez lui appartient. Taille et paysage dans le menu contextuel."),
           T("Bildschirm, Rahmen, Telefon, Smartphone, mobil, App, Screen", "screen, frame, phone, smartphone, mobile, app",
             "pantalla, marco, teléfono, móvil, aplicación", "schermo, cornice, telefono, smartphone, mobile, app",
             "écran, cadre, téléphone, smartphone, mobile, application"),
           "Bildschirm eines Telefons 360 x 640 px (72 x 128 mm); Größen im Kontextmenü (320 × 480 bis 412 × 915),\n"
           "Querformat tauscht die Seiten.  Ein Container fester Größe; der Name des Bildschirms steht darüber.\n"
           "Visio: „Rahmen 320*480“, „Rahmen 320*533“, „Rahmen 360*640“ (SH-230) in einem Master.", 360, 640,
           text=T("Startseite", "Home screen", "Pantalla de inicio", "Schermata iniziale", "Écran d'accueil"))
    m.look()
    container(m, heading_edge="None", margin=0, resize=0, categories="Wireframe;Frame")
    sizes_menu(m, PHONES)
    m.geom(box("0", "0", "Width", "Height", seed=1))
    caption_above(m)
    four_points(m)
    return m


def browser():
    m = WM("browser", "Web browser", T("Internetbrowser", "Web browser", "Explorador web", "Browser web", "Navigateur web"),
           T("Ein Browserfenster mit Registerkarte und Adressleiste in einer üblichen Größe; was Sie darauf ablegen, gehört dazu. Die Adresse ist sein Text.",
             "A browser window with a tab and an address bar in a usual size; what you drop on it belongs to it. The address is its text.",
             "Una ventana de explorador con pestaña y barra de direcciones en un tamaño habitual; lo que coloque encima le pertenece. La dirección es su texto.",
             "Una finestra del browser con scheda e barra degli indirizzi in una dimensione consueta; ciò che vi rilasci ne fa parte. L'indirizzo è il suo testo.",
             "Une fenêtre de navigateur avec onglet et barre d'adresse dans une taille usuelle ; ce que vous y déposez lui appartient. L'adresse est son texte."),
           T("Browser, Internetbrowser, Webseite, Fenster, Adressleiste, Rahmen", "browser, web browser, web page, window, address bar, frame",
             "explorador, navegador, página web, ventana, barra de direcciones", "browser, pagina web, finestra, barra degli indirizzi",
             "navigateur, page web, fenêtre, barre d'adresse, cadre"),
           "Browserfenster 1280 x 800 px (256 x 160 mm): Registerkarte (Teil Tab, ihr Text ist der Seitentitel), Adressleiste\n"
           "mit Zurück, Vor, Neu laden (Teil Ink); der Text des Shapes ist die Adresse.  Ein Container fester Größe, sein\n"
           "Kopf (76 px) ist die Leiste.  Größen im Kontextmenü (1024 × 768 bis 1920 × 1080).  Visio: „Internetbrowser“ (SH-237).",
           1280, 800, text=T("https://www.beispiel.de", "https://www.example.com", "https://www.ejemplo.es", "https://www.esempio.it",
                             "https://www.exemple.fr"))
    m.look()
    container(m, heading_edge="Top", heading=P(76), margin=8, resize=0, categories="Wireframe;Frame")
    sizes_menu(m, DESKTOPS)
    m.geom(box("0", "0", "Width", "Height", seed=0))
    m.geom(stroke("0", minus("Height", P(76)), "Width", minus("Height", P(76)), comment="unter der Adressleiste"))
    m.geom(pill(P(112), minus("Height", P(70)), minus("Width", P(56)), minus("Height", P(42)), fill=False, comment="die Adresse"))
    m.text_box(P(126), minus("Height", P(56)), minus("Width", P(196)), P(28), locx="0", halign=0)
    m.char_rows = [{"Color": INK, "Size": "8 pt", "Style": "0"}]
    four_points(m)
    s = WPart("Strip")
    s.place("Sheet.1!Width*0.5", "Sheet.1!Height-Sheet.1!User.P*18", "Sheet.1!Width", "Sheet.1!User.P*36")
    s.look(fill=PALE, noline=True)
    s.geom(sec(poly([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")]), noline=True, comment="die Leiste der Registerkarten"))
    m.part(s)
    t = WPart("Tab", text=T("Seitentitel", "Page title", "Título de la página", "Titolo pagina", "Titre de la page"))
    t.place("Sheet.1!User.P*122", "Sheet.1!Height-Sheet.1!User.P*20", "Sheet.1!User.P*220", "Sheet.1!User.P*32")
    t.look()
    t.geom(box("0", "0", "Width", "Height", seed=2))
    t.geom(strokes([(minus("Width", P(20)), plus("Height*0.5", P(4)), minus("Width", P(12)), minus("Height*0.5", P(4))),
                    (minus("Width", P(20)), minus("Height*0.5", P(4)), minus("Width", P(12)), plus("Height*0.5", P(4)))], comment="schließen"))
    t.text_box(P(12), "Height*0.5", minus("Width", P(36)), "Height", locx="0", halign=0)
    t.char_rows = [{"Color": INK, "Size": "7 pt", "Style": "0"}]
    m.part(t)
    k = WPart("Ink")
    k.look(nofill=True, line=LINE, weight=1.25)
    y = minus("Height", P(56))
    k.geom(chevron(P(22), y, P(6), "left", comment="zurück"))
    k.geom(chevron(P(50), y, P(6), "right", comment="vor"))
    # neu laden: drei Viertel eines Kreises (gegen den Uhrzeigersinn, Bögen nach außen) und eine Spitze nach oben
    k.geom(sec([moveto(P(84), plus(y, P(6))), arcto(P(78), y, P(6 * 0.2929)), arcto(P(84), minus(y, P(6)), P(6 * 0.2929)),
                arcto(P(90), y, P(6 * 0.2929))], nofill=True, comment="neu laden"))
    k.geom(sec([moveto(P(87.2), minus(y, P(1.2))), lineto(P(90), plus(y, P(1.6))), lineto(P(92.8), minus(y, P(1.2)))], nofill=True))
    m.part(k)
    return m


def window():
    m = WM("window", "Wireframe window", T("Fenster", "Window", "Ventana", "Finestra", "Fenêtre"),
           T("Ein Fenster mit Titelleiste; was Sie darin ablegen, gehört dazu, und es wächst mit.",
             "A window with a title bar; what you drop into it belongs to it, and it grows with it.",
             "Una ventana con barra de título; lo que coloque dentro le pertenece y crece con ello.",
             "Una finestra con barra del titolo; ciò che vi rilasci ne fa parte e cresce con esso.",
             "Une fenêtre avec barre de titre ; ce que vous y déposez lui appartient, et elle s'agrandit avec."),
           T("Fenster, Titelleiste, Anwendung, Rahmen", "window, title bar, application, frame", "ventana, barra de título, aplicación",
             "finestra, barra del titolo, applicazione", "fenêtre, barre de titre, application"),
           "Fenster 480 x 320 px: Titelleiste 32 px (Text = Titel, links), Minimieren, Maximieren, Schließen (Teil Ink).\n"
           "Ein Container, der mitwächst.  Visio: „Fenster“ (SH-237).", 480, 320,
           text=T("Fenstertitel", "Window title", "Título de la ventana", "Titolo finestra", "Titre de la fenêtre"))
    m.look()
    container(m, heading_edge="Top", heading=P(32), margin=8, resize=1)
    m.geom(box("0", "0", "Width", "Height", seed=3))
    m.geom(stroke("0", minus("Height", P(32)), "Width", minus("Height", P(32)), comment="unter der Titelleiste"))
    m.text_box(P(12), minus("Height", P(16)), minus("Width", P(110)), P(32), locx="0", halign=0)
    m.char_rows = [{"Color": INK, "Size": "8 pt", "Style": "1"}]
    four_points(m)
    k = WPart("Ink")
    k.look(nofill=True, weight=1)
    y = minus("Height", P(16))
    k.geom(strokes([(minus("Width", P(90)), minus(y, P(4)), minus("Width", P(78)), minus(y, P(4)))], comment="minimieren"))
    k.geom(sec(poly([(minus("Width", P(62)), minus(y, P(5))), (minus("Width", P(52)), minus(y, P(5))), (minus("Width", P(52)), plus(y, P(5))),
                     (minus("Width", P(62)), plus(y, P(5)))]), nofill=True, comment="maximieren"))
    k.geom(strokes([(minus("Width", P(26)), minus(y, P(5)), minus("Width", P(16)), plus(y, P(5))),
                    (minus("Width", P(26)), plus(y, P(5)), minus("Width", P(16)), minus(y, P(5)))], comment="schließen"))
    m.part(k)
    return m


def dialog():
    m = WM("dialog", "Dialog box", T("Dialogfeld", "Dialog box", "Cuadro de diálogo", "Finestra di dialogo", "Boîte de dialogue"),
           T("Ein Dialog mit Titel, Meldung und zwei Schaltflächen; Texte ändern Sie mit einem zweiten Klick.",
             "A dialog with a title, a message and two buttons; click twice to change a text.",
             "Un cuadro de diálogo con título, mensaje y dos botones; haga clic dos veces para cambiar un texto.",
             "Una finestra di dialogo con titolo, messaggio e due pulsanti; fai clic due volte per cambiare un testo.",
             "Une boîte de dialogue avec titre, message et deux boutons ; cliquez deux fois pour modifier un texte."),
           T("Dialog, Dialogfeld, Meldung, Rückfrage, Fenster", "dialog, dialog box, message, prompt, window", "diálogo, mensaje, ventana",
             "finestra di dialogo, messaggio, conferma", "boîte de dialogue, message, confirmation"),
           "Dialogfeld 400 x 240 px: Titelleiste 32 px mit Schließen, Meldung (Teil Message), OK und Abbrechen unten rechts\n"
           "(Teile Ok, Cancel).  Ein Container, der mitwächst.  Visio: „Dialogfeld“ (SH-237).", 400, 240,
           text=T("Änderungen speichern?", "Save changes?", "¿Guardar los cambios?", "Salvare le modifiche?", "Enregistrer les modifications ?"))
    m.look()
    container(m, heading_edge="Top", heading=P(32), margin=8, resize=1)
    m.geom(box("0", "0", "Width", "Height", seed=2))
    m.geom(stroke("0", minus("Height", P(32)), "Width", minus("Height", P(32))))
    m.text_box(P(12), minus("Height", P(16)), minus("Width", P(48)), P(32), locx="0", halign=0)
    m.char_rows = [{"Color": INK, "Size": "8 pt", "Style": "1"}]
    four_points(m)
    g = WPart("Message", text=T("Möchten Sie die Änderungen am Dokument speichern, bevor Sie es schließen?",
                                "Do you want to save the changes to the document before you close it?",
                                "¿Desea guardar los cambios del documento antes de cerrarlo?",
                                "Salvare le modifiche al documento prima di chiuderlo?",
                                "Voulez-vous enregistrer les modifications du document avant de le fermer ?"))
    g.place("Sheet.1!Width*0.5", "Sheet.1!Height-Sheet.1!User.P*44", "Sheet.1!Width-Sheet.1!User.P*24", "Sheet.1!User.P*60", locy="Height")
    g.look(nofill=True, noline=True)
    g.text_box("0", "Height", "Width", "Height", locx="0", locy="TxtHeight", valign=0, halign=0)
    g.geom(sec(poly([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")]), nofill=True, noline=True))
    m.part(g)
    for name, label, x, primary in (("Ok", T("OK", "OK", "Aceptar", "OK", "OK"), 72, True),
                                    ("Cancel", T("Abbrechen", "Cancel", "Cancelar", "Annulla", "Annuler"), 184, False)):
        b = WPart(name, text=label)
        b.place(f"Sheet.1!Width-Sheet.1!User.P*{x}", "Sheet.1!User.P*28", "Sheet.1!User.P*100", "Sheet.1!User.P*32")
        b.look(fill=DARK if primary else WHITE, text=WHITE if primary else INK)
        b.geom(box("0", "0", "Width", "Height", seed=3 if primary else 1))
        b.text_box("Width*0.5", "Height*0.5", "Width", "Height")
        m.part(b)
    k = WPart("Ink")
    k.look(nofill=True, weight=1)
    y = minus("Height", P(16))
    k.geom(strokes([(minus("Width", P(26)), minus(y, P(5)), minus("Width", P(16)), plus(y, P(5))),
                    (minus("Width", P(26)), plus(y, P(5)), minus("Width", P(16)), minus(y, P(5)))], comment="schließen"))
    m.part(k)
    return m


def footer():
    m = WM("footer", "Footer", T("Fußzeile", "Footer", "Pie de página", "Piè di pagina", "Pied de page"),
           T("Der Fuß einer Webseite mit Linkspalten und Rechtehinweis.", "The foot of a web page with columns of links and a copyright line.",
             "El pie de una página web con columnas de vínculos y aviso de derechos.", "Il piè di pagina di un sito con colonne di link e nota di copyright.",
             "Le pied d'une page web avec colonnes de liens et mention de droits."),
           T("Fußzeile, Fuß, Footer, Impressum, Links", "footer, foot, imprint, links", "pie de página, aviso legal, vínculos",
             "piè di pagina, note legali, link", "pied de page, mentions légales, liens"),
           "Fußzeile 1280 x 120 px: drei Linkspalten (Teile Col1 bis Col3) und unten der Rechtehinweis (Text).\n"
           "Visio: „Fußzeile“ (SH-237).", 1280, 120,
           text=T("© 2026 Firmenname · Impressum · Datenschutz", "© 2026 Company name · Legal notice · Privacy",
                  "© 2026 Empresa · Aviso legal · Privacidad", "© 2026 Azienda · Note legali · Privacy",
                  "© 2026 Entreprise · Mentions légales · Confidentialité"))
    m.look(fill=PALE, size=7)
    m.cell("DisplayMode", "1")
    m.geom(box("0", "0", "Width", "Height", seed=1))
    m.text_box(P(24), P(16), minus("Width", P(48)), P(20), locx="0", halign=0)
    four_points(m)
    cols = [T("Unternehmen\nÜber uns\nKarriere\nPresse", "Company\nAbout us\nCareers\nPress", "Empresa\nQuiénes somos\nEmpleo\nPrensa",
              "Azienda\nChi siamo\nLavora con noi\nStampa", "Entreprise\nÀ propos\nCarrières\nPresse"),
            T("Hilfe\nKontakt\nVersand\nFragen", "Help\nContact\nShipping\nFAQ", "Ayuda\nContacto\nEnvíos\nPreguntas",
              "Aiuto\nContatti\nSpedizioni\nDomande", "Aide\nContact\nLivraison\nQuestions"),
            T("Folgen Sie uns\nNewsletter\nBlog", "Follow us\nNewsletter\nBlog", "Síguenos\nBoletín\nBlog", "Seguici\nNewsletter\nBlog",
              "Suivez-nous\nNewsletter\nBlog")]
    for k, c in enumerate(cols):
        p = WPart(f"Col{k + 1}", text=c)
        p.place(f"Sheet.1!User.P*{24 + 200 * k}", "Sheet.1!Height-Sheet.1!User.P*14", "Sheet.1!User.P*180", "Sheet.1!User.P*72",
                locx="0", locy="Height")
        p.look(nofill=True, noline=True, size=7)
        p.text_box("0", "Height", "Width", "Height", locx="0", locy="TxtHeight", valign=0, halign=0)
        p.geom(sec(poly([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")]), nofill=True, noline=True))
        m.part(p)
    return m


def wf_container():
    m = WM("container", "Wireframe container", T("Container", "Container", "Contenedor", "Contenitore", "Conteneur"),
           T("Ein Bereich mit Überschrift; was Sie darin ablegen, gehört dazu, und er wächst mit.",
             "An area with a heading; what you drop into it belongs to it, and it grows with it.",
             "Un área con título; lo que coloque dentro le pertenece y crece con ello.",
             "Un'area con titolo; ciò che vi rilasci ne fa parte e cresce con esso.",
             "Une zone avec titre ; ce que vous y déposez lui appartient, et elle s'agrandit avec."),
           T("Container, Bereich, Gruppe, Abschnitt, Rahmen", "container, area, group, section, frame", "contenedor, área, grupo, sección",
             "contenitore, area, gruppo, sezione", "conteneur, zone, groupe, section"),
           "Bereich 320 x 240 px, die Überschrift (Text) oben links in einem Kopf von 28 px.  Ein Container, der\n"
           "mitwächst.  Visio: „Container“ (SH-230, SH-237).", 320, 240,
           text=T("Bereich", "Section", "Sección", "Sezione", "Section"))
    m.look()
    container(m, heading_edge="Top", heading=P(28), margin=8, resize=1)
    m.geom(box("0", "0", "Width", "Height", seed=2))
    m.text_box(P(10), minus("Height", P(14)), minus("Width", P(20)), P(28), locx="0", halign=0)
    m.char_rows = [{"Color": INK, "Size": "8 pt", "Style": "1"}]
    four_points(m)
    return m


# ------------------------------------------------------------------------------- cards and lists

def card_image_text():
    m = WM("card_image_text", "Image and text card", T("Bild- und Textkarte", "Image and text card", "Tarjeta de imagen y texto",
                                                       "Scheda immagine e testo", "Carte image et texte"),
           T("Eine Karte mit Bild, Überschrift und Text; die Texte ändern Sie mit einem zweiten Klick.",
             "A card with an image, a heading and text; click twice to change a text.",
             "Una tarjeta con imagen, título y texto; haga clic dos veces para cambiar un texto.",
             "Una scheda con immagine, titolo e testo; fai clic due volte per cambiare un testo.",
             "Une carte avec image, titre et texte ; cliquez deux fois pour modifier un texte."),
           T("Karte, Kachel, Bild, Text, Beitrag, Card", "card, tile, image, text, post", "tarjeta, imagen, texto, publicación",
             "scheda, card, immagine, testo, articolo", "carte, tuile, image, texte, article"),
           "Karte 320 x 300 px: Bild oben (Teil Image, 160 px), Überschrift (Teil Heading) und Text (Teil Body).\n"
           "Visio: „Bild- und Textkarte 1“ (SH-230).", 320, 300)
    m.look()
    m.cell("DisplayMode", "1")
    m.geom(box("0", "0", "Width", "Height", seed=0))
    text_only(m)
    four_points(m)
    category(m, "Wireframe;Card")
    i = WPart("Image")
    i.place("Sheet.1!Width*0.5", "Sheet.1!Height-Sheet.1!User.P*80", "Sheet.1!Width", "Sheet.1!User.P*160")
    i.look(fill=SOFT)
    i.geom(box("0", "0", "Width", "Height", seed=1))
    i.geom(cross("0", "0", "Width", "Height"))
    m.part(i)
    h = WPart("Heading", text=T("Überschrift", "Heading", "Título", "Titolo", "Titre"))
    h.place("Sheet.1!Width*0.5", "Sheet.1!Height-Sheet.1!User.P*184", "Sheet.1!Width-Sheet.1!User.P*24", "Sheet.1!User.P*28")
    h.look(nofill=True, noline=True, size=10, bold=True)
    h.text_box("0", "Height*0.5", "Width", "Height", locx="0", halign=0)
    h.geom(sec(poly([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")]), nofill=True, noline=True))
    m.part(h)
    b = WPart("Body", text=T("Ein kurzer Text beschreibt, was die Karte zeigt.", "A short text says what the card shows.",
                             "Un texto breve explica lo que muestra la tarjeta.", "Un breve testo descrive ciò che mostra la scheda.",
                             "Un court texte décrit ce que montre la carte."))
    b.place("Sheet.1!Width*0.5", "Sheet.1!Height-Sheet.1!User.P*204", "Sheet.1!Width-Sheet.1!User.P*24", "Sheet.1!Height-Sheet.1!User.P*216",
            locy="Height")
    b.look(nofill=True, noline=True)
    b.text_box("0", "Height", "Width", "Height", locx="0", locy="TxtHeight", valign=0, halign=0)
    b.geom(sec(poly([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")]), nofill=True, noline=True))
    m.part(b)
    return m


def list_item_icon():
    m = WM("list_item_icon", "List item with icon", T("Listeneintrag mit Symbol", "List item with icon", "Elemento de lista con icono",
                                                      "Voce di elenco con icona", "Élément de liste avec icône"),
           T("Eine Listenzeile mit Symbol, Titel und Untertitel; stapeln Sie mehrere untereinander.",
             "A list row with an icon, a title and a subtitle; stack several of them.",
             "Una fila de lista con icono, título y subtítulo; apile varias.",
             "Una riga di elenco con icona, titolo e sottotitolo; impilane diverse.",
             "Une ligne de liste avec icône, titre et sous-titre ; empilez-en plusieurs."),
           T("Liste, Listeneintrag, Zeile, Element, Symbol", "list, list item, row, item, icon", "lista, elemento, fila, icono",
             "elenco, voce, riga, icona", "liste, élément, ligne, icône"),
           "Listenzeile 360 x 56 px: runder Symbolplatz links (Teil Icon), zwei Zeilen Text, Pfeil rechts, Trennlinie\n"
           "unten.  Visio: „Listenelement mit Symbol“ (SH-230).", 360, 56,
           text=T("Listeneintrag\n{cp 1}Untertitel", "List item\n{cp 1}Subtitle", "Elemento de lista\n{cp 1}Subtítulo",
                  "Voce di elenco\n{cp 1}Sottotitolo", "Élément de liste\n{cp 1}Sous-titre"))
    m.look(nofill=True)
    m.cell("DisplayMode", "1")
    m.text_box(P(72), "Height*0.5", minus("Width", P(108)), "Height", locx="0", halign=0)
    m.char_rows = [{"Color": INK, "Size": "8 pt", "Style": "1"}, {"Color": MID, "Size": "7 pt", "Style": "0"}]
    m.geom(sec(poly([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")]), nofill=True, noline=True))
    m.geom(stroke(P(16), "0", minus("Width", P(16)), "0", comment="die Trennlinie"))
    m.geom(chevron(minus("Width", P(24)), "Height*0.5", P(5), "right"))
    four_points(m)
    category(m, "Wireframe;List")
    i = WPart("Icon")
    i.look(fill=SOFT)
    i.geom(circle(P(36), "Height*0.5", P(20)))
    m.part(i)
    return m


# ------------------------------------------------------------------------------- media

def image():
    m = WM("image", "Image placeholder", T("Bild", "Image", "Imagen", "Immagine", "Image"),
           T("Platzhalter für ein Bild.", "A placeholder for an image.", "Marcador de posición para una imagen.", "Segnaposto per un'immagine.",
             "Espace réservé pour une image."),
           T("Bild, Foto, Grafik, Platzhalter", "image, picture, photo, placeholder", "imagen, foto, marcador de posición",
             "immagine, foto, segnaposto", "image, photo, espace réservé"),
           "Bildplatzhalter 240 x 160 px: grau mit Kreuz.  Visio: „Bild“ (SH-231, SH-238).", 240, 160)
    m.look(fill=SOFT)
    m.geom(box("0", "0", "Width", "Height", seed=3))
    m.geom(cross("0", "0", "Width", "Height"))
    four_points(m)
    category(m, "Wireframe;Media")
    return m


def carousel():
    m = WM("carousel", "Carousel", T("Karussell", "Carousel", "Carrusel", "Carosello", "Carrousel"),
           T("Ein Bildkarussell mit Pfeilen und Punkten für die Bilder.", "An image carousel with arrows and dots for the images.",
             "Un carrusel de imágenes con flechas y puntos.", "Un carosello di immagini con frecce e punti.",
             "Un carrousel d'images avec flèches et points."),
           T("Karussell, Diashow, Slider, Bilder, Galerie", "carousel, slide show, slider, images, gallery", "carrusel, presentación, imágenes, galería",
             "carosello, presentazione, immagini, galleria", "carrousel, diaporama, images, galerie"),
           "Karussell 360 x 200 px: Bildplatzhalter, Pfeile links und rechts (Teil Nav), fünf Punkte (Teil Dots).\n"
           "Visio: „Karussell“ (SH-231, SH-238).", 360, 200)
    m.look(fill=SOFT)
    m.cell("DisplayMode", "1")
    m.geom(box("0", "0", "Width", "Height", seed=1))
    m.geom(cross("0", "0", "Width", "Height"))
    four_points(m)
    category(m, "Wireframe;Media")
    v = WPart("Nav")
    v.look(fill=WHITE)
    for x, d in (("User.P*24", "left"), ("Width-User.P*24", "right")):
        v.geom(circle(x, "Height*0.5", P(14)))
        v.geom(chevron(plus(x, P(-1.5 if d == "right" else 1.5)), "Height*0.5", P(5), d))
    m.part(v)
    d = WPart("Dots")
    d.look(fill=DARK)
    for k in range(5):
        x = plus("Width*0.5", P((k - 2) * 14))
        d.geom(circle(x, P(14), P(4), fill=(k == 0)))
    m.part(d)
    return m


def video_player():
    m = WM("video_player", "Video player", T("Videoplayer", "Video player", "Reproductor de vídeo", "Lettore video", "Lecteur vidéo"),
           T("Ein Videoplayer mit Wiedergabeknopf und Steuerleiste.", "A video player with a play button and a control bar.",
             "Un reproductor de vídeo con botón de reproducción y barra de control.", "Un lettore video con pulsante di riproduzione e barra di controllo.",
             "Un lecteur vidéo avec bouton de lecture et barre de contrôle."),
           T("Video, Videoplayer, Film, abspielen, Medien", "video, video player, movie, play, media", "vídeo, reproductor, película, reproducir",
             "video, lettore, filmato, riprodurre", "vidéo, lecteur, film, lire"),
           "Videoplayer 320 x 180 px: Fläche, Wiedergabeknopf in der Mitte (Teil Play), Steuerleiste unten mit\n"
           "Fortschritt und Zeit (Teil Bar).  Visio: „Videoplayer“ (SH-231, SH-237, SH-238).", 320, 180)
    m.look(fill=SOFT)
    m.cell("DisplayMode", "1")
    m.geom(box("0", "0", "Width", "Height", seed=2))
    four_points(m)
    category(m, "Wireframe;Media")
    p = WPart("Play")
    p.look(fill=DARK)
    c = plus("Height*0.5", P(12))
    p.geom(circle("Width*0.5", c, P(22), fill=False))
    p.geom(tri([(minus("Width*0.5", P(7)), plus(c, P(11))), (plus("Width*0.5", P(11)), c), (minus("Width*0.5", P(7)), minus(c, P(11)))]))
    m.part(p)
    b = WPart("Bar", text=T("0:42 / 3:15", "0:42 / 3:15", "0:42 / 3:15", "0:42 / 3:15", "0:42 / 3:15"))
    b.place("Sheet.1!Width*0.5", "Sheet.1!User.P*14", "Sheet.1!Width", "Sheet.1!User.P*28")
    b.look(fill=PALE, size=7)
    b.geom(sec(poly([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")]), noline=True))
    b.geom(tri([(P(12), minus("Height*0.5", P(6))), (P(22), "Height*0.5"), (P(12), plus("Height*0.5", P(6)))], fill=False, line=True))
    b.geom(stroke(P(36), "Height*0.5", minus("Width", P(84)), "Height*0.5", comment="der Fortschritt"))
    b.geom(circle(plus(P(36), "(Width-User.P*120)*0.25"), "Height*0.5", P(4)))
    b.text_box(minus("Width", P(8)), "Height*0.5", P(72), "Height", locx="TxtWidth", halign=2)
    m.part(b)
    return m


def mobile_phone():
    m = WM("mobile_phone", "Mobile phone", T("Mobiltelefon", "Mobile phone", "Teléfono móvil", "Telefono cellulare", "Téléphone mobile"),
           T("Ein Telefon mit Bildschirm 360 × 640; was Sie auf dem Bildschirm ablegen, gehört dazu.",
             "A phone with a 360 × 640 screen; what you drop on the screen belongs to it.",
             "Un teléfono con pantalla de 360 × 640; lo que coloque en la pantalla le pertenece.",
             "Un telefono con schermo 360 × 640; ciò che rilasci sullo schermo ne fa parte.",
             "Un téléphone avec écran 360 × 640 ; ce que vous déposez sur l'écran lui appartient."),
           T("Telefon, Smartphone, Handy, Gerät, mobil, Rahmen", "phone, smartphone, mobile, device, frame", "teléfono, móvil, dispositivo, marco",
             "telefono, smartphone, cellulare, dispositivo", "téléphone, smartphone, mobile, appareil"),
           "Telefon 392 x 780 px: Gehäuse mit runden Ecken, Bildschirm 360 x 640 px (16 px Rand, 70 px oben und unten),\n"
           "Lautsprecher und Leiste.  Ein Container fester Größe; der Name darüber.  Visio: „Mobiltelefon“ (SH-231).", 392, 780,
           text=T("Telefon", "Phone", "Teléfono", "Telefono", "Téléphone"))
    m.look()
    container(m, heading_edge="Top", heading=P(70), margin=16, resize=0, categories="Wireframe;Frame")
    m.geom(pill("0", "0", "Width", "Height", r=P(48)))
    m.geom(box(P(16), P(70), minus("Width", P(16)), minus("Height", P(70)), seed=1, fill=False, comment="der Bildschirm"))
    m.geom(stroke(minus("Width*0.5", P(28)), minus("Height", P(36)), plus("Width*0.5", P(28)), minus("Height", P(36)), comment="der Lautsprecher"))
    m.geom(stroke(minus("Width*0.5", P(48)), P(34), plus("Width*0.5", P(48)), P(34), comment="die Leiste"))
    caption_above(m)
    four_points(m)
    return m

#!/usr/bin/env python3
# wf_text.py -- (JD39) the text and annotation shapes of the wireframe stencils beyond wf_controls.py
# (SH-234 Mobiler Text und Anmerkungen, SH-240 Webtext und -anmerkungen: the same without the password
# field and the second context menu).  Used by make_wireframe.py (masters(folder)); not a generator
# itself.  The look and the units: wf_common.py.

from wf_common import (WM, WPart, T, P, px, q, n, LANGS, plus, minus, box, stroke, strokes, circle, pill, tri, chevron, cross,
                       sec, poly, moveto, lineto, arcto, hide_or, rgb, pick, prop_list, prop_bool, prop_num, act_list,
                       act_numbers, act_toggle, control, four_points, category, cells5,
                       INK, LINE, MID, SOFT, PALE, WHITE, DARK)
from wf_controls import text_only, bar, COUNT_L, ACTIVE_L
from wf_controls2 import rect_rows, plain


def separator_text():
    m = WM("separator_text", "Separator with text", T("Trennzeichen", "Separator with text", "Separador con texto", "Separatore con testo",
                                                      "Séparateur avec texte"),
           T("Eine Linie mit einem kurzen Text in der Mitte, etwa „oder“ zwischen zwei Anmeldewegen.",
             "A line with a short text in its middle, such as “or” between two ways to sign in.",
             "Una línea con un texto breve en el centro, como «o» entre dos formas de iniciar sesión.",
             "Una linea con un breve testo al centro, ad esempio «oppure» tra due modi di accedere.",
             "Une ligne avec un court texte au milieu, par exemple « ou » entre deux façons de se connecter."),
           T("Trennzeichen, Trenner, oder, Linie, Abschnitt", "separator, divider, or, line, section", "separador, o, línea",
             "separatore, oppure, linea", "séparateur, ou, ligne"),
           "Trennzeichen 320 x 20 px: zwei Linien, dazwischen 48 px für den Text.  Visio: „Trennzeichen“ (SH-234, SH-240).", 320, 20,
           text=T("oder", "or", "o", "oppure", "ou"))
    m.look(nofill=True, text=MID, size=7)
    m.geom(sec(rect_rows("0", "0", "Width", "Height"), nofill=True, noline=True))
    m.geom(strokes([("0", "Height*0.5", minus("Width*0.5", P(28)), "Height*0.5"), (plus("Width*0.5", P(28)), "Height*0.5", "Width", "Height*0.5")]))
    m.text_box("Width*0.5", "Height*0.5", P(56), "Height")
    m.conn("0", "Height*0.5", 1, 0).conn("Width", "Height*0.5", -1, 0)
    category(m, "Wireframe;Text")
    return m


CHIPS = [T("Alle", "All", "Todo", "Tutti", "Tout"), T("Neu", "New", "Nuevo", "Novità", "Nouveau"), T("Angebote", "Offers", "Ofertas", "Offerte", "Offres"),
         T("Damen", "Women", "Mujer", "Donna", "Femme"), T("Herren", "Men", "Hombre", "Uomo", "Homme"), T("Kinder", "Kids", "Niños", "Bambini", "Enfants"),
         T("Sport", "Sport", "Deporte", "Sport", "Sport"), T("Outdoor", "Outdoor", "Exterior", "Outdoor", "Plein air")]


def category_list():
    m = WM("category_list", "Category chips", T("Kategorienliste", "Category chips", "Lista de categorías", "Elenco di categorie", "Liste de catégories"),
           T("Kategorien als Chips nebeneinander, die gewählte dunkel. Anzahl und Auswahl in den Shape-Daten und im Kontextmenü.",
             "Categories as chips side by side, the chosen one dark. Count and choice are in the shape data and the shortcut menu.",
             "Categorías como chips en fila, la elegida oscura. Número y elección en los datos de forma y el menú contextual.",
             "Categorie come chip affiancati, quella scelta scura. Numero e scelta nei dati forma e nel menu di scelta rapida.",
             "Catégories en puces côte à côte, la choisie foncée. Nombre et choix dans les données de forme et le menu contextuel."),
           T("Kategorien, Chips, Filter, Schlagworte, Tags", "categories, chips, filter, tags, keywords", "categorías, chips, filtro, etiquetas",
             "categorie, chip, filtro, tag", "catégories, puces, filtre, étiquettes"),
           "Kategorienliste: 2 bis 8 Chips zu 88 px (Teile), 32 px hoch, der gewählte dunkel.  Visio: „Kategorienliste“ (SH-234, SH-240).",
           None, 32)
    m.look(nofill=True, noline=True)

    def draw(p, k, act, hide):
        p.look(fill=pick(act, DARK, WHITE))
        p.char_rows = [{"Color": f"IF({act},{rgb(WHITE)},{rgb(INK)})", "Size": "7 pt", "Style": "0"}]
        p.geom(pill(P(4), P(4), minus("Width", P(4)), minus("Height", P(4)), noshow=hide))
        p.text_box("Width*0.5", "Height*0.5", minus("Width", P(8)), "Height")

    bar(m, vertical=False, nmin=2, nmax=8, ndef=5, adef=1, size=88, labels=CHIPS, draw=draw,
        active_menu=T("Gewählte Kategorie", "Chosen category", "Categoría elegida", "Categoria scelta", "Catégorie choisie"))
    text_only(m)
    four_points(m)
    category(m, "Wireframe;Text")
    return m


def bullet_list():
    m = WM("bullet_list", "Bulleted list", T("Aufzählung", "Bulleted list", "Lista con viñetas", "Elenco puntato", "Liste à puces"),
           T("Eine Aufzählung mit Punkten; jede Zeile ist ein Punkt.", "A list with bullets; every line is an item.",
             "Una lista con viñetas; cada línea es un elemento.", "Un elenco puntato; ogni riga è una voce.", "Une liste à puces ; chaque ligne est un élément."),
           T("Aufzählung, Liste, Punkte, Stichpunkte", "bulleted list, list, bullets, items", "lista, viñetas, puntos", "elenco, punti, voci",
             "liste, puces, éléments"),
           "Aufzählung 240 x 72 px, drei Zeilen mit Punkt.  Visio: „Aufzählung“ (SH-234, SH-240).", 240, 72,
           text=T("•  Erster Punkt\n•  Zweiter Punkt\n•  Dritter Punkt", "•  First item\n•  Second item\n•  Third item",
                  "•  Primer punto\n•  Segundo punto\n•  Tercer punto", "•  Primo punto\n•  Secondo punto\n•  Terzo punto",
                  "•  Premier point\n•  Deuxième point\n•  Troisième point"))
    m.look(nofill=True, noline=True)
    m.text_box("0", "Height", "Width", "Height", locx="0", locy="TxtHeight", valign=0, halign=0)
    m.para_rows = [{"HorzAlign": "0", "SpLine": "-140%", "SpBefore": "0 pt", "SpAfter": "0 pt"}]
    text_only(m)
    category(m, "Wireframe;Text")
    return m


def text_editor():
    m = WM("text_editor", "Text editor", T("Text-Editor", "Text editor", "Editor de texto", "Editor di testo", "Éditeur de texte"),
           T("Ein Textbereich mit Werkzeugleiste für Fett, Kursiv, Unterstrichen, Listen und Links.",
             "A text area with a toolbar for bold, italic, underline, lists and links.",
             "Un área de texto con barra de herramientas para negrita, cursiva, subrayado, listas y vínculos.",
             "Un'area di testo con barra degli strumenti per grassetto, corsivo, sottolineato, elenchi e collegamenti.",
             "Une zone de texte avec barre d'outils pour gras, italique, souligné, listes et liens."),
           T("Text-Editor, Textbereich, Rich Text, Werkzeugleiste, Eingabe", "text editor, text area, rich text, toolbar, input",
             "editor de texto, área de texto, barra de herramientas", "editor di testo, area di testo, barra degli strumenti",
             "éditeur de texte, zone de texte, barre d'outils"),
           "Text-Editor 320 x 160 px: Werkzeugleiste 32 px (Teile Bold, Italic, Underline; Listen- und Linksymbole), darunter\n"
           "der Text.  Visio: „Text-Editor“ (SH-234, SH-240).", 320, 160,
           text=T("Schreiben Sie hier Ihren Text …", "Write your text here …", "Escriba aquí su texto …", "Scrivi qui il tuo testo …",
                  "Écrivez votre texte ici …"))
    m.look(text=MID)
    m.cell("DisplayMode", "1")
    m.geom(box("0", "0", "Width", "Height", seed=0))
    m.geom(stroke("0", minus("Height", P(32)), "Width", minus("Height", P(32)), comment="unter der Werkzeugleiste"))
    y = minus("Height", P(16))
    lines = []
    for x in (112, 152):
        for d in (-4, 0, 4):
            lines.append((P(x + 6), f"{y}+User.P*{d}", P(x + 18), f"{y}+User.P*{d}"))
    m.geom(strokes(lines, comment="Listen"))
    m.geom(sec([f"Ellipse  X = User.P*{x}; Y = {y}+User.P*{d}; A = User.P*{x + 1}; B = {y}+User.P*{d}; C = User.P*{x}; D = {y}+User.P*{d + 1}\n"
                for x, d in ((114, 4), (114, 0), (114, -4))], comment="die Punkte der Aufzählung"))
    m.geom(sec([moveto(P(196), y), arcto(P(204), plus(y, P(3)), P(-2)), lineto(P(208), plus(y, P(3))), moveto(P(202), minus(y, P(3))),
                lineto(P(198), minus(y, P(3))), arcto(P(194), y, P(-2))], nofill=True, comment="Link"))
    m.text_box(P(12), minus("Height", P(40)), minus("Width", P(24)), minus("Height", P(48)), locx="0", locy="TxtHeight", valign=0, halign=0)
    four_points(m)
    category(m, "Wireframe;Text")
    for k, (name, t, style) in enumerate((("Bold", "B", 1), ("Italic", "I", 2), ("Underline", "U", 4))):
        p = WPart(name, text={l: t for l in LANGS})
        p.place(f"Sheet.1!User.P*{20 + 28 * k}", "Sheet.1!Height-Sheet.1!User.P*16", "Sheet.1!User.P*24", "Sheet.1!User.P*24")
        p.look(nofill=True, noline=True, size=9)
        p.char_rows = [{"Color": INK, "Size": "9 pt", "Style": str(style)}]
        p.text_box("Width*0.5", "Height*0.5", "Width", "Height")
        plain(p)
        m.part(p)
    return m


def sticky_note():
    m = WM("sticky_note", "Sticky note", T("Notiz", "Sticky note", "Nota adhesiva", "Nota adesiva", "Note adhésive"),
           T("Ein Notizzettel für Anmerkungen im Entwurf.", "A sticky note for remarks on the design.", "Una nota adhesiva para comentarios sobre el diseño.",
             "Una nota adesiva per osservazioni sul progetto.", "Une note adhésive pour des remarques sur la maquette."),
           T("Notiz, Anmerkung, Zettel, Kommentar, Hinweis", "note, sticky note, annotation, comment, remark", "nota, anotación, comentario",
             "nota, annotazione, commento", "note, annotation, commentaire, remarque"),
           "Notiz 160 x 120 px: Zettel mit umgeknickter Ecke unten rechts.  Visio: „Notiz“ (SH-234, SH-240).", 160, 120,
           text=T("Notiz", "Note", "Nota", "Nota", "Note"))
    m.look(fill=SOFT)
    f = P(20)
    m.geom(sec(poly([("0", "0"), (minus("Width", f), "0"), ("Width", f), ("Width", "Height"), ("0", "Height")]), comment="der Zettel"))
    m.geom(sec(poly([(minus("Width", f), "0"), (minus("Width", f), f), ("Width", f)], close=False), nofill=True, comment="die Ecke"))
    m.text_box(P(10), minus("Height", P(10)), minus("Width", P(20)), minus("Height", P(30)), locx="0", locy="TxtHeight", valign=0, halign=0)
    four_points(m)
    category(m, "Wireframe;Text")
    return m


def tooltip():
    m = WM("tooltip", "Tooltip", T("QuickInfo", "Tooltip", "Información sobre herramientas", "Descrizione comando", "Info-bulle"),
           T("Ein kurzer Hinweis über einem Element, mit Spitze nach unten.", "A short hint above an element, its tip pointing down.",
             "Una breve indicación sobre un elemento, con la punta hacia abajo.", "Un breve suggerimento sopra un elemento, con la punta verso il basso.",
             "Une courte indication au-dessus d'un élément, pointe vers le bas."),
           T("QuickInfo, Tooltip, Hinweis, Hilfe, Info", "tooltip, hint, help, info, popover", "información, sugerencia, ayuda",
             "descrizione, suggerimento, aiuto", "info-bulle, indication, aide"),
           "QuickInfo 160 x 40 px: dunkler Kasten mit Spitze unten (8 px), weiße Schrift.  Visio: „QuickInfo“ (SH-234, SH-240).", 160, 40,
           text=T("Hinweis zum Element", "A hint for the element", "Indicación del elemento", "Suggerimento per l'elemento", "Indication sur l'élément"))
    m.look(fill=DARK, text=WHITE, size=7)
    m.geom(sec(poly([("0", P(8)), (minus("Width*0.5", P(8)), P(8)), ("Width*0.5", "0"), (plus("Width*0.5", P(8)), P(8)), ("Width", P(8)),
                     ("Width", "Height"), ("0", "Height")])))
    m.text_box("Width*0.5", plus("Height*0.5", P(4)), "Width", minus("Height", P(8)), margin=6)
    m.conn("Width*0.5", "0", 0, 1)
    category(m, "Wireframe;Text")
    return m


FONTS = T("Serifenlos\nMit Serifen\nSchreibmaschine", "Sans serif\nSerif\nMonospace", "Sin serifa\nCon serifa\nMonoespaciada",
          "Senza grazie\nCon grazie\nMonospaziato", "Sans empattement\nAvec empattement\nChasse fixe")


def font_picker():
    m = WM("font_picker", "Font picker", T("Schriftauswahl", "Font picker", "Selector de fuente", "Selettore carattere", "Sélecteur de police"),
           T("Eine Auswahl für Schriftart und Größe; aufgeklappt zeigt sie Schriftarten. Aufklappen im Kontextmenü.",
             "A picker for typeface and size; opened, it shows typefaces. Open it from the shortcut menu.",
             "Un selector de fuente y tamaño; abierto muestra fuentes. Ábralo en el menú contextual.",
             "Un selettore di carattere e dimensione; aperto mostra i caratteri. Aprilo dal menu di scelta rapida.",
             "Un sélecteur de police et de taille ; ouvert, il montre des polices. Ouvrez-le dans le menu contextuel."),
           T("Schrift, Schriftart, Font, Schriftgrad, Auswahl", "font, typeface, font size, picker", "fuente, tipo de letra, tamaño",
             "carattere, tipo di carattere, dimensione", "police, caractères, taille"),
           "Schriftauswahl 240 x 40 px: Feld mit Schriftart und Pfeil, Größe rechts (Teil Size); aufgeklappt (Prop.Open) die\n"
           "Liste darunter (Teil List).  Visio: „Schriftartauswahl“ (SH-234, SH-240).", 240, 40,
           text=T("Serifenlos", "Sans serif", "Sin serifa", "Senza grazie", "Sans empattement"))
    prop_bool(m, "Open", T("Aufgeklappt", "Open", "Abierto", "Aperto", "Ouvert"), T("Ob die Liste aufgeklappt ist", "Whether the list is open",
                                                                                   "Si la lista está abierta", "Se l'elenco è aperto",
                                                                                   "Si la liste est ouverte"))
    act_toggle(m, "Open", "Open", T("Aufgeklappt", "Open", "Abierto", "Aperto", "Ouvert"))
    m.look()
    m.cell("DisplayMode", "1")
    m.geom(box("0", "0", minus("Width", P(64)), "Height", seed=1))
    m.geom(chevron(minus("Width", P(80)), "Height*0.5", P(5), "down"))
    m.text_box(P(10), "Height*0.5", minus("Width", P(100)), "Height", locx="0", halign=0)
    four_points(m)
    category(m, "Wireframe;Text")
    s = WPart("Size", text={l: "11" for l in LANGS})
    s.place("Sheet.1!Width-Sheet.1!User.P*28", "Sheet.1!Height*0.5", "Sheet.1!User.P*56", "Sheet.1!Height")
    s.look()
    s.geom(box("0", "0", "Width", "Height", seed=2))
    s.geom(chevron(minus("Width", P(14)), "Height*0.5", P(4), "down"))
    s.text_box(P(8), "Height*0.5", minus("Width", P(24)), "Height", locx="0", halign=0)
    m.part(s)
    p = WPart("List", text=FONTS)
    p.place("(Sheet.1!Width-Sheet.1!User.P*64)*0.5", "-Sheet.1!User.P*50", "Sheet.1!Width-Sheet.1!User.P*64", "Sheet.1!User.P*96")
    p.look()
    hide = "NOT(Sheet.1!Prop.Open)"
    p.cell("HideText", hide)
    p.geom(box("0", "0", "Width", "Height", seed=3, noshow=hide))
    p.text_box("Width*0.5", "Height*0.5", "Width", "Height", halign=0, margin=10)
    p.para_rows = [{"HorzAlign": "0", "SpLine": "-150%", "SpBefore": "0 pt", "SpAfter": "0 pt"}]
    m.part(p)
    return m


MENU = [T("Ausschneiden", "Cut", "Cortar", "Taglia", "Couper"), T("Kopieren", "Copy", "Copiar", "Copia", "Copier"),
        T("Einfügen", "Paste", "Pegar", "Incolla", "Coller"), T("Löschen", "Delete", "Eliminar", "Elimina", "Supprimer"),
        T("Umbenennen", "Rename", "Cambiar nombre", "Rinomina", "Renommer"), T("Teilen", "Share", "Compartir", "Condividi", "Partager"),
        T("Drucken", "Print", "Imprimir", "Stampa", "Imprimer"), T("Eigenschaften", "Properties", "Propiedades", "Proprietà", "Propriétés")]


def context_menu(pointer=False):
    if pointer:
        file, nu = "context_menu_pointer", "Context menu with pointer"
        names = T("Kontextmenü mit Zeiger", "Context menu with pointer", "Menú contextual con puntero", "Menu contestuale con puntatore",
                  "Menu contextuel avec pointeur")
        extra = ("Der Mauszeiger oben links zeigt, wo geklickt wurde.", "The mouse pointer at the top left shows where the click was.",
                 "El puntero arriba a la izquierda muestra dónde se hizo clic.", "Il puntatore in alto a sinistra mostra dove si è fatto clic.",
                 "Le pointeur en haut à gauche montre où le clic a eu lieu.")
        comment = ("Kontextmenü mit Zeiger: wie das Kontextmenü, dazu ein Mauszeiger oben links (Teil Pointer, außerhalb).\n"
                   "Visio: „Kontextmenü (rechts klicken)“ (SH-234).")
    else:
        file, nu = "context_menu", "Context menu"
        names = T("Kontextmenü", "Context menu", "Menú contextual", "Menu contestuale", "Menu contextuel")
        extra = ("", "", "", "", "")
        comment = "Kontextmenü: 3 bis 8 Einträge zu 28 px (Teile), 180 px breit, der markierte blass.  Visio: „Kontextmenü“ (SH-234, SH-240)."
    base = T("Ein Kontextmenü; Anzahl und markierter Eintrag in den Shape-Daten und im Kontextmenü.",
             "A context menu; count and highlighted item are in the shape data and the shortcut menu.",
             "Un menú contextual; número y elemento resaltado en los datos de forma y el menú contextual.",
             "Un menu contestuale; numero e voce evidenziata nei dati forma e nel menu di scelta rapida.",
             "Un menu contextuel ; nombre et entrée en surbrillance dans les données de forme et le menu contextuel.")
    prompts = {l: (base[l] + (" " + e if e else "")) for l, e in zip(LANGS, extra)}
    m = WM(file, nu, names, prompts,
           T("Kontextmenü, Menü, Rechtsklick, Befehle", "context menu, shortcut menu, right-click, commands", "menú contextual, clic derecho, comandos",
             "menu contestuale, clic destro, comandi", "menu contextuel, clic droit, commandes"), comment, 180, None)
    m.look()

    def draw(p, k, act, hide):
        p.look(fill=PALE, noline=True)
        p.char_rows = [{"Color": INK, "Size": "8 pt", "Style": "0"}]
        p.geom(sec(rect_rows(P(2), P(1), minus("Width", P(2)), minus("Height", P(1))), noline=True, noshow=hide_or(hide, f"NOT({act})")))
        p.text_box(P(14), "Height*0.5", minus("Width", P(20)), "Height", locx="0", halign=0)

    bar(m, vertical=True, nmin=3, nmax=8, ndef=5, adef=2, size=28, labels=MENU, draw=draw, extra=(4, 4),
        active_menu=T("Markierter Eintrag", "Highlighted item", "Elemento resaltado", "Voce evidenziata", "Entrée en surbrillance"))
    m.geom(box("0", "0", "Width", "Height", seed=1))
    four_points(m)
    category(m, "Wireframe;Text")
    if pointer:
        p = WPart("Pointer")
        p.place("-Sheet.1!User.P*4", "Sheet.1!Height+Sheet.1!User.P*6", "Sheet.1!User.P*16", "Sheet.1!User.P*22")
        p.look(fill=WHITE, line=INK)
        p.geom(sec(poly([("0", "Height"), ("0", P(4)), (P(4.5), P(8.5)), (P(7.5), "0"), (P(10.5), P(1.5)), (P(7.5), P(9.5)), (P(13.5), P(9.5))]),
                   comment="der Mauszeiger"))
        m.part(p)
    return m


def subtitle():
    m = WM("subtitle", "Subtitle", T("Untertitel", "Subtitle", "Subtítulo", "Sottotitolo", "Sous-titre"),
           T("Eine Unterüberschrift.", "A subheading.", "Un subtítulo.", "Un sottotitolo.", "Un sous-titre."),
           T("Untertitel, Unterüberschrift, Zwischentitel", "subtitle, subheading", "subtítulo, encabezado", "sottotitolo, sottotitolo di sezione",
             "sous-titre, intertitre"),
           "Untertitel 320 x 24 px, 11 pt, linksbündig.  Visio: „Untertitel“ (SH-234, SH-240).", 320, 24,
           text=T("Untertitel", "Subtitle", "Subtítulo", "Sottotitolo", "Sous-titre"))
    m.look(nofill=True, noline=True, size=11)
    m.text_box("0", "Height*0.5", "Width", "Height", locx="0", halign=0)
    text_only(m)
    category(m, "Wireframe;Text")
    return m


def body_text():
    m = WM("body_text", "Text label", T("Text", "Text", "Texto", "Testo", "Texte"),
           T("Eine Zeile Text.", "A line of text.", "Una línea de texto.", "Una riga di testo.", "Une ligne de texte."),
           T("Text, Beschriftung, Zeile, Label", "text, label, line, caption", "texto, etiqueta, línea", "testo, etichetta, riga", "texte, libellé, ligne"),
           "Text 200 x 20 px, 8 pt, linksbündig.  Visio: „Text“ (SH-234, SH-240).", 200, 20, text=T("Text", "Text", "Texto", "Testo", "Texte"))
    m.look(nofill=True, noline=True)
    m.text_box("0", "Height*0.5", "Width", "Height", locx="0", halign=0)
    text_only(m)
    category(m, "Wireframe;Text")
    return m


def password():
    m = WM("password", "Password field", T("Kennwort", "Password field", "Campo de contraseña", "Campo password", "Champ de mot de passe"),
           T("Ein Kennwortfeld mit Punkten und einem Auge zum Anzeigen; das Auge im Kontextmenü.",
             "A password field with dots and an eye to show it; the eye in the shortcut menu.",
             "Un campo de contraseña con puntos y un ojo para mostrarla; el ojo en el menú contextual.",
             "Un campo password con punti e un occhio per mostrarla; l'occhio nel menu di scelta rapida.",
             "Un champ de mot de passe avec des points et un œil pour l'afficher ; l'œil dans le menu contextuel."),
           T("Kennwort, Passwort, Anmeldung, Feld, geheim", "password, sign-in, field, secret", "contraseña, inicio de sesión, campo",
             "password, accesso, campo", "mot de passe, connexion, champ"),
           "Kennwortfeld 240 x 40 px: Punkte als Text, rechts ein Auge, durchgestrichen solange verborgen (Prop.Shown).\n"
           "Visio: „Kennwort“ (SH-234).", 240, 40, text={l: "••••••••" for l in LANGS})
    prop_bool(m, "Shown", T("Angezeigt", "Shown", "Mostrada", "Mostrata", "Affiché"),
              T("Ob das Kennwort lesbar angezeigt wird", "Whether the password is shown readably", "Si la contraseña se muestra legible",
                "Se la password è mostrata in chiaro", "Si le mot de passe est affiché en clair"))
    act_toggle(m, "Shown", "Shown", T("Anzeigen", "Show", "Mostrar", "Mostra", "Afficher"))
    m.look()
    m.geom(box("0", "0", "Width", "Height", seed=3))
    x, y = minus("Width", P(22)), "Height*0.5"
    m.geom(sec([moveto(minus(x, P(9)), y), arcto(plus(x, P(9)), y, P(-6)), arcto(minus(x, P(9)), y, P(-6))], nofill=True, comment="das Auge"))
    m.geom(circle(x, y, P(2.5), fill=False))
    m.geom(stroke(minus(x, P(8)), minus(y, P(7)), plus(x, P(8)), plus(y, P(7)), noshow="Prop.Shown", comment="durchgestrichen: verborgen"))
    m.text_box(P(10), y, minus("Width", P(48)), "Height", locx="0", halign=0)
    four_points(m)
    category(m, "Wireframe;Control")
    return m


def masters(folder):
    """the masters this module gives the folder, in order"""
    if folder == "wf_mobile_text":
        return [separator_text(), category_list(), bullet_list(), text_editor(), sticky_note(), tooltip(), font_picker(),
                context_menu(pointer=True), context_menu(), subtitle(), body_text(), password()], {}
    if folder == "wf_web_text":
        return [separator_text(), category_list(), bullet_list(), text_editor(), sticky_note(), tooltip(), font_picker(), context_menu(),
                subtitle(), body_text()], {}
    return [], {}

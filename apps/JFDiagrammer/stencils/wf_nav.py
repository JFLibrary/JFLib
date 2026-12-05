#!/usr/bin/env python3
# wf_nav.py -- (JD39) the navigation shapes of the wireframe stencils beyond the bars of
# wf_controls.py (SH-232 Mobile Navigation, SH-236 Web-Navigation): page dots, divider, scroll bar,
# spinner, accordion, wizard steps, section header, a menu with two rows.  Used by make_wireframe.py
# (masters(folder)); not a generator itself.  The look and the units: wf_common.py.

import math

from wf_common import (WM, WPart, T, P, px, q, n, LANGS, plus, minus, box, stroke, strokes, circle, pill, tri, chevron, cross,
                       sec, poly, moveto, lineto, arcto, hide_or, rgb, pick, prop_list, prop_bool, prop_num, act_list,
                       act_numbers, act_toggle, control, four_points, category,
                       INK, LINE, MID, SOFT, PALE, WHITE, DARK)
from wf_controls import text_only, bar, NAV, COUNT_L, ACTIVE_L
import wf_controls as c


def page_dots():
    m = WM("page_dots", "Page dots", T("Seitenpunkte", "Page dots", "Puntos de página", "Punti pagina", "Points de page"),
           T("Punkte für die Seiten einer Folge, der aktuelle gefüllt. Anzahl und aktuelle Seite in den Shape-Daten und im Kontextmenü.",
             "Dots for the pages of a sequence, the current one filled. Count and current page are in the shape data and the shortcut menu.",
             "Puntos para las páginas de una secuencia, el actual relleno. Número y página actual en los datos de forma y el menú contextual.",
             "Punti per le pagine di una sequenza, quello corrente pieno. Numero e pagina corrente nei dati forma e nel menu di scelta rapida.",
             "Points pour les pages d'une suite, l'actuel plein. Nombre et page actuelle dans les données de forme et le menu contextuel."),
           T("Seitenpunkte, Punkte, Paginierung, Karussell, Seiten", "page dots, dots, pagination, carousel, pages",
             "puntos de página, paginación, carrusel", "punti pagina, paginazione, carosello", "points de page, pagination, carrousel"),
           "Seitenpunkte: 2 bis 9 Punkte zu 16 px, der aktuelle gefüllt.  Visio: „Paginierung1“ (SH-232, SH-236).", None, 16)
    m.look(nofill=True, noline=True)

    def draw(p, k, act, hide):
        p.look(fill=DARK)
        p.geom(circle("Width*0.5", "Height*0.5", P(4), fill=False, noshow=hide_or(hide, act)))
        p.geom(circle("Width*0.5", "Height*0.5", P(4), noshow=hide_or(hide, f"NOT({act})")))

    bar(m, vertical=False, nmin=2, nmax=9, ndef=5, adef=1, size=16, labels=[None] * 9, draw=draw,
        active_menu=T("Aktuelle Seite", "Current page", "Página actual", "Pagina corrente", "Page actuelle"))
    text_only(m)
    four_points(m)
    category(m, "Wireframe;Navigation")
    return m


def divider():
    m = WM("divider", "Divider", T("Trennlinie", "Divider", "Divisor", "Divisore", "Séparateur"),
           T("Eine waagrechte Linie zwischen Bereichen.", "A horizontal line between sections.", "Una línea horizontal entre secciones.",
             "Una linea orizzontale tra sezioni.", "Une ligne horizontale entre des sections."),
           T("Trennlinie, Linie, Trenner, waagrecht", "divider, line, separator, horizontal rule", "divisor, línea, separador",
             "divisore, linea, separatore", "séparateur, ligne, filet"),
           "Trennlinie 320 x 8 px (die Linie in der Mitte).  Visio: „Trennlinie (horizontal)“ (SH-232, SH-236).", 320, 8)
    m.look(nofill=True)
    m.geom(sec(poly([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")]), nofill=True, noline=True))
    m.geom(stroke("0", "Height*0.5", "Width", "Height*0.5"))
    m.conn("0", "Height*0.5", 1, 0).conn("Width", "Height*0.5", -1, 0)
    category(m, "Wireframe;Navigation")
    return m


def scrollbar():
    m = WM("scrollbar", "Scroll bar", T("Bildlaufleiste", "Scroll bar", "Barra de desplazamiento", "Barra di scorrimento", "Barre de défilement"),
           T("Eine senkrechte Bildlaufleiste. Ziehen Sie den gelben Steuerpunkt; Lage und Größe des Griffs stehen in den Shape-Daten.",
             "A vertical scroll bar. Drag the yellow control handle; position and size of the thumb are in the shape data.",
             "Una barra de desplazamiento vertical. Arrastre el controlador amarillo; posición y tamaño del cuadro en los datos de forma.",
             "Una barra di scorrimento verticale. Trascina la maniglia gialla; posizione e dimensione del cursore nei dati forma.",
             "Une barre de défilement verticale. Faites glisser la poignée jaune ; position et taille du curseur dans les données de forme."),
           T("Bildlaufleiste, Scrollleiste, Scrollbar, blättern", "scroll bar, scrollbar, scroll", "barra de desplazamiento, desplazar",
             "barra di scorrimento, scorrere", "barre de défilement, défiler"),
           "Bildlaufleiste 12 x 200 px: Bahn und Griff (Teil Thumb); Lage 0 bis 100 % (Prop.Position, Steuerpunkt) und Größe\n"
           "(Prop.Size).  Visio: „Scrollleiste“ (SH-232, SH-236).", 12, 200)
    prop_num(m, "Position", T("Lage", "Position", "Posición", "Posizione", "Position"),
             T("Lage des Griffs von 0 (oben) bis 100 (unten)", "Position of the thumb from 0 (top) to 100 (bottom)",
               "Posición del cuadro de 0 (arriba) a 100 (abajo)", "Posizione del cursore da 0 (alto) a 100 (basso)",
               "Position du curseur de 0 (haut) à 100 (bas)"), 20)
    prop_num(m, "Size", T("Größe", "Size", "Tamaño", "Dimensione", "Taille"),
             T("Größe des Griffs in Prozent der Bahn (10 bis 100)", "Size of the thumb in per cent of the track (10 to 100)",
               "Tamaño del cuadro en porcentaje de la barra (10 a 100)", "Dimensione del cursore in percentuale (da 10 a 100)",
               "Taille du curseur en pourcentage de la barre (10 à 100)"), 30)
    m.user("TH", "(Height-User.P*4)*MIN(MAX(Prop.Size,10),100)/100", comment="die Länge des Griffs")
    m.user("Y", "Height-User.P*2-User.TH*0.5-(Height-User.P*4-User.TH)*MIN(MAX(Prop.Position,0),100)/100", comment="die Mitte des Griffs")
    m.look(fill=PALE)
    m.cell("DisplayMode", "1")
    m.geom(pill("0", "0", "Width", "Height", r="Width*0.5"))
    control(m, "Position", "Width*0.5",
            "Height-User.P*2-User.TH*0.5-(Height-User.P*4-User.TH)*SETATREF(Prop.Position,SETATREFEVAL(MIN(MAX(ROUND((Height-User.P*2-User.TH*0.5-SETATREFEXPR())/(Height-User.P*4-User.TH)*100,0),0),100)))/100",
            T("Griff verschieben", "Move the thumb", "Mover el cuadro", "Sposta il cursore", "Déplacer le curseur"), xcon=1, ycon=0)
    four_points(m)
    category(m, "Wireframe;Navigation")
    t = WPart("Thumb")
    t.look(fill=MID, noline=True)
    t.geom(pill(P(2), "Sheet.1!User.Y-Sheet.1!User.TH*0.5", minus("Width", P(2)), "Sheet.1!User.Y+Sheet.1!User.TH*0.5", r="(Width-User.P*4)*0.5",
                line=False))
    m.part(t)
    return m


def spinner():
    m = WM("spinner", "Spinner", T("Wartekreisel", "Spinner", "Indicador de carga", "Indicatore di caricamento", "Indicateur de chargement"),
           T("Zeigt an, dass etwas lädt.", "Shows that something is loading.", "Indica que algo se está cargando.", "Indica che qualcosa si sta caricando.",
             "Indique qu'un chargement est en cours."),
           T("Wartekreisel, Laden, Ladeanzeige, Spinner, warten", "spinner, loading, busy, wait", "cargando, indicador, esperar",
             "caricamento, indicatore, attendere", "chargement, indicateur, attendre"),
           "Wartekreisel 32 x 32 px: blasser Ring, darüber ein dunkler Bogen (Teil Arc).  Visio: „Wartekreisel“ (SH-232, SH-236).", 32, 32)
    m.look(nofill=True, line=SOFT, weight=2.25)
    m.cell("LockAspect", "1")
    m.cell("DisplayMode", "1")
    m.geom(circle("Width*0.5", "Height*0.5", minus("Width*0.5", P(3)), fill=False))
    four_points(m)
    category(m, "Wireframe;Navigation")
    a = WPart("Arc")
    a.look(nofill=True, line=DARK, weight=2.25)
    r = "(Width*0.5-User.P*3)"
    a.geom(sec([moveto("Width*0.5", plus("Height*0.5", r)), arcto(plus("Width*0.5", r), "Height*0.5", f"-{r}*0.29289"),
                arcto("Width*0.5", minus("Height*0.5", r), f"-{r}*0.29289")], nofill=True, comment="ein halber Kreis"))
    m.part(a)
    return m


SECTIONS = [T(f"Abschnitt {k}", f"Section {k}", f"Sección {k}", f"Sezione {k}", f"Section {k}") for k in range(1, 9)]
MARKER = [T("Pfeil", "Arrow", "Flecha", "Freccia", "Flèche"), T("Plus und Minus", "Plus and minus", "Más y menos", "Più e meno", "Plus et moins")]


def accordion():
    m = WM("accordion", "Accordion", T("Akkordeon", "Accordion", "Acordeón", "Fisarmonica", "Accordéon"),
           T("Aufklappbare Abschnitte untereinander, einer geöffnet. Anzahl, geöffneter Abschnitt und Marke im Kontextmenü und in den Shape-Daten.",
             "Collapsible sections in a column, one of them open. Count, open section and marker are in the shortcut menu and the shape data.",
             "Secciones plegables en columna, una abierta. Número, sección abierta y marca en el menú contextual y los datos de forma.",
             "Sezioni comprimibili in colonna, una aperta. Numero, sezione aperta e simbolo nel menu di scelta rapida e nei dati forma.",
             "Sections repliables en colonne, une ouverte. Nombre, section ouverte et marque dans le menu contextuel et les données de forme."),
           T("Akkordeon, Leporello, aufklappen, Abschnitte, ausklappen", "accordion, collapsible, expand, sections, disclosure",
             "acordeón, plegable, expandir, secciones", "fisarmonica, comprimibile, espandere, sezioni", "accordéon, repliable, déplier, sections"),
           "Akkordeon: 2 bis 8 Abschnitte (Kopf 40 px, Teile Item1 bis Item8), der geöffnete zeigt darunter seinen Inhalt\n"
           "(Teil Content, 96 px); Marke Pfeil oder Plus/Minus.  Visio: „Akkordeon 1“, „Akkordeon 2“ (SH-232) in einem\n"
           "Master, „Leporello“ (SH-236).", 320, None)
    m.user("N", "MIN(MAX(ROUND(Prop.Count,0),2),8)", comment="die Zahl der Abschnitte")
    m.user("O", "MIN(MAX(ROUND(Prop.Open,0),0),User.N)", comment="der geöffnete Abschnitt (0: keiner)")
    m.user("HH", *px(40), comment="die Höhe eines Kopfs; Strecken ändert sie (SETATREF)")
    m.user("CH", *px(96), comment="die Höhe des Inhalts")
    m.user("C", "IF(User.O>0,User.CH,0)")
    m.user("M", "MAX(0,LOOKUP(Prop.Marker,Prop.Marker.Format))", comment="0 Pfeil, 1 Plus und Minus")
    m.cell("Height", "SETATREF(User.HH,SETATREFEVAL((SETATREFEXPR()-User.C)/User.N))*User.N+User.C")
    m.cell("LocPinY", "Height")
    m.cell("PinY", *px(4 * 40 + 96))
    m.cell("DisplayMode", "1")
    prop_num(m, "Count", COUNT_L, T("Zahl der Abschnitte (2 bis 8)", "Number of sections (2 to 8)", "Número de secciones (de 2 a 8)",
                                    "Numero di sezioni (da 2 a 8)", "Nombre de sections (2 à 8)"), 4)
    open_l = T("Geöffnet", "Open", "Abierta", "Aperta", "Ouverte")
    prop_num(m, "Open", open_l, T("Nummer des geöffneten Abschnitts (0: keiner)", "Number of the open section (0: none)",
                                  "Número de la sección abierta (0: ninguna)", "Numero della sezione aperta (0: nessuna)",
                                  "Numéro de la section ouverte (0 : aucune)"), 1)
    prop_list(m, "Marker", T("Marke", "Marker", "Marca", "Simbolo", "Marque"), T("Pfeil oder Plus und Minus am Kopf", "Arrow or plus and minus on the header",
                                                                               "Flecha o más y menos en el encabezado", "Freccia o più e meno sull'intestazione",
                                                                               "Flèche ou plus et moins sur l'en-tête"), MARKER, 0)
    act_numbers(m, "Open", "Open", T("Geöffneter Abschnitt", "Open section", "Sección abierta", "Sezione aperta", "Section ouverte"), 8, "User.O",
                limit="User.N", start=0, labels=[T("Keiner", "None", "Ninguna", "Nessuna", "Aucune")] + [{l: str(k) for l in LANGS} for k in range(1, 9)])
    act_list(m, "Marker", "Marker", T("Marke", "Marker", "Marca", "Simbolo", "Marque"), MARKER, "User.M", begin_group=True)
    m.look()
    m.geom(box("0", "0", "Width", "Height", seed=1))
    text_only(m)
    four_points(m)
    category(m, "Wireframe;Navigation")
    for k in range(1, 9):
        top = f"Sheet.1!User.HH*(MIN({k},Sheet.1!User.N)-1)+IF(Sheet.1!User.O>0,IF({k}>Sheet.1!User.O,Sheet.1!User.CH,0),0)"
        p = WPart(f"Item{k}", text=SECTIONS[k - 1])
        p.place("Sheet.1!Width*0.5", f"Sheet.1!Height-({top})-Sheet.1!User.HH*0.5", "Sheet.1!Width", "Sheet.1!User.HH")
        hide = f"Sheet.1!User.N<{k}"
        opened = f"Sheet.1!User.O={k}"
        p.cell("HideText", hide)
        p.look(fill=PALE)
        p.char_rows = [{"Color": INK, "Size": "8 pt", "Style": f"IF({opened},1,0)"}]
        p.text_box(P(12), "Height*0.5", minus("Width", P(48)), "Height", locx="0", halign=0)
        p.geom(sec(poly([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")]), noshow=hide, comment="der Kopf"))
        cx = minus("Width", P(20))
        p.geom(chevron(cx, "Height*0.5", P(5), "down", noshow=hide_or(hide, f"OR(NOT({opened}),Sheet.1!User.M=1)"), comment="Pfeil: offen"))
        p.geom(chevron(cx, "Height*0.5", P(5), "right", noshow=hide_or(hide, f"OR({opened},Sheet.1!User.M=1)"), comment="Pfeil: zu"))
        p.geom(strokes([(minus(cx, P(5)), "Height*0.5", plus(cx, P(5)), "Height*0.5")], noshow=hide_or(hide, "Sheet.1!User.M=0"), comment="Minus"))
        p.geom(strokes([(cx, minus("Height*0.5", P(5)), cx, plus("Height*0.5", P(5)))], noshow=hide_or(hide, f"OR({opened},Sheet.1!User.M=0)"),
                       comment="Plus: der senkrechte Strich"))
        m.part(p)
    ct = WPart("Content", text=T("Der Inhalt des geöffneten Abschnitts.", "The content of the open section.", "El contenido de la sección abierta.",
                                 "Il contenuto della sezione aperta.", "Le contenu de la section ouverte."))
    ct.place("Sheet.1!Width*0.5", "Sheet.1!Height-Sheet.1!User.HH*MAX(Sheet.1!User.O,1)-Sheet.1!User.CH*0.5", "Sheet.1!Width",
             "Sheet.1!User.CH")
    hide = "Sheet.1!User.O=0"
    ct.cell("HideText", hide)
    ct.look(nofill=True, noline=True)
    ct.text_box(P(12), minus("Height", P(10)), minus("Width", P(24)), minus("Height", P(20)), locx="0", locy="TxtHeight", valign=0, halign=0)
    ct.geom(sec(poly([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")]), nofill=True, noline=True))
    m.part(ct)
    return m


STEPS = [T("Warenkorb", "Basket", "Cesta", "Carrello", "Panier"), T("Adresse", "Address", "Dirección", "Indirizzo", "Adresse"),
         T("Versand", "Shipping", "Envío", "Spedizione", "Livraison"), T("Zahlung", "Payment", "Pago", "Pagamento", "Paiement"),
         T("Prüfen", "Review", "Revisar", "Verifica", "Vérification"), T("Fertig", "Done", "Listo", "Fatto", "Terminé"),
         T("Schritt 7", "Step 7", "Paso 7", "Passo 7", "Étape 7"), T("Schritt 8", "Step 8", "Paso 8", "Passo 8", "Étape 8")]


def wizard():
    m = WM("wizard", "Wizard steps", T("Assistent", "Wizard steps", "Pasos del asistente", "Passaggi della procedura", "Étapes de l'assistant"),
           T("Die Schritte eines Ablaufs: erledigte gefüllt, der aktuelle als Ring. Anzahl und aktueller Schritt im Kontextmenü und in den Shape-Daten.",
             "The steps of a process: done ones filled, the current one a ring. Count and current step are in the shortcut menu and the shape data.",
             "Los pasos de un proceso: los hechos rellenos, el actual un anillo. Número y paso actual en el menú contextual y los datos de forma.",
             "I passi di una procedura: quelli fatti pieni, quello corrente un anello. Numero e passo corrente nel menu di scelta rapida e nei dati forma.",
             "Les étapes d'un processus : faites pleines, l'actuelle en anneau. Nombre et étape actuelle dans le menu contextuel et les données de forme."),
           T("Assistent, Schritte, Fortschritt, Ablauf, Stepper", "wizard, steps, progress, process, stepper", "asistente, pasos, progreso, proceso",
             "procedura guidata, passi, avanzamento, processo", "assistant, étapes, progression, processus"),
           "Assistent: 2 bis 8 Schritte zu 100 px, 56 px hoch; Kreis und Beschriftung je Schritt (Teile), eine Linie\n"
           "verbindet sie.  Visio: „Assistent“ (SH-232, SH-236).", None, 56)
    m.look(nofill=True)

    def draw(p, k, act, hide):
        done = f"Sheet.1!User.A>{k}"
        future = f"Sheet.1!User.A<{k}"
        p.look(fill=pick(done, DARK, WHITE), line=pick(future, MID, LINE))
        p.cell("LineWeight", f"IF({act},2 pt,0.75 pt)")
        p.char_rows = [{"Color": f"IF({future},{rgb(MID)},{rgb(INK)})", "Size": "7 pt", "Style": f"IF({act},1,0)"}]
        p.geom(circle("Width*0.5", minus("Height", P(16)), P(10), noshow=hide))
        p.text_box("Width*0.5", P(12), "Width", P(22))

    bar(m, vertical=False, nmin=2, nmax=8, ndef=4, adef=2, size=100, labels=STEPS, draw=draw,
        active_menu=T("Aktueller Schritt", "Current step", "Paso actual", "Passo corrente", "Étape actuelle"))
    m.geom(stroke("User.S1*0.5", minus("Height", P(16)), "Width-User.S1*0.5", minus("Height", P(16)), comment="die Linie durch die Kreise"))
    text_only(m)
    four_points(m)
    category(m, "Wireframe;Navigation")
    return m


def section_header():
    m = WM("section_header", "Section header", T("Abschnittstrenner", "Section header", "Encabezado de sección", "Intestazione di sezione",
                                                 "En-tête de section"),
           T("Ein Band mit der Überschrift eines Abschnitts in einer Liste.", "A band with the heading of a section in a list.",
             "Una banda con el título de una sección de una lista.", "Una fascia con il titolo di una sezione in un elenco.",
             "Un bandeau avec le titre d'une section dans une liste."),
           T("Abschnitt, Trenner, Kopf, Gruppe, Liste", "section, header, separator, group, list", "sección, encabezado, grupo, lista",
             "sezione, intestazione, gruppo, elenco", "section, en-tête, groupe, liste"),
           "Abschnittstrenner 360 x 32 px: blasses Band, die Überschrift links (7 pt fett).  Visio: „Abschnittstrenner“ (SH-232).", 360, 32,
           text=T("ABSCHNITT", "SECTION", "SECCIÓN", "SEZIONE", "SECTION"))
    m.look(fill=PALE, noline=True, size=7, bold=True)
    m.geom(sec(poly([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")]), noline=True))
    m.text_box(P(16), "Height*0.5", minus("Width", P(32)), "Height", locx="0", halign=0)
    four_points(m)
    category(m, "Wireframe;Navigation")
    return m


SUBNAV = [T("Neuheiten", "New", "Novedades", "Novità", "Nouveautés"), T("Bestseller", "Bestsellers", "Más vendidos", "Più venduti", "Meilleures ventes"),
          T("Angebote", "Offers", "Ofertas", "Offerte", "Offres"), T("Zubehör", "Accessories", "Accesorios", "Accessori", "Accessoires"),
          T("Marken", "Brands", "Marcas", "Marchi", "Marques"), T("Outlet", "Outlet", "Outlet", "Outlet", "Déstockage"),
          T("Gutscheine", "Vouchers", "Vales", "Buoni", "Bons"), T("Hilfe", "Help", "Ayuda", "Aiuto", "Aide")]


def nav_two_rows():
    m = WM("nav_two_rows", "Two-row navigation", T("Navigation mit zwei Reihen", "Two-row navigation", "Navegación de dos filas",
                                                   "Navigazione a due righe", "Navigation sur deux lignes"),
           T("Hauptmenü oben, darunter die Einträge des aktiven Bereichs. Anzahl und aktive Einträge beider Reihen in den Shape-Daten und im Kontextmenü.",
             "A main menu on top, below it the items of the active area. Counts and active items of both rows are in the shape data and the shortcut menu.",
             "Menú principal arriba y debajo los elementos del área activa. Números y elementos activos en los datos de forma y el menú contextual.",
             "Menu principale in alto e sotto le voci dell'area attiva. Numeri e voci attive nei dati forma e nel menu di scelta rapida.",
             "Menu principal en haut et, dessous, les entrées de la zone active. Nombres et entrées actives dans les données de forme et le menu contextuel."),
           T("Navigation, Menüleiste, Untermenü, zwei Reihen, Hauptmenü", "navigation, menu bar, submenu, two rows, main menu",
             "navegación, barra de menú, submenú, dos filas", "navigazione, barra dei menu, sottomenu, due righe",
             "navigation, barre de menus, sous-menu, deux lignes"),
           "Menü mit zwei Reihen: oben 2 bis 8 Einträge zu 100 px (40 px hoch, Teile Item1 bis Item8, der aktive dunkel),\n"
           "darunter 2 bis 8 Untereinträge (32 px, Teile Sub1 bis Sub8, der aktive unterstrichen).\n"
           "Visio: „Navigationsleiste mit zwei Reihen“ (SH-236).", None, 72)
    m.look(fill=PALE)

    def draw(p, k, act, hide):
        p.look(fill=DARK, noline=True)
        p.char_rows = [{"Color": f"IF({act},{rgb(WHITE)},{rgb(INK)})", "Size": "8 pt", "Style": "0"}]
        p.text_box("Width*0.5", "Height*0.5", "Width", "Height", margin=4)
        p.geom(sec(poly([(P(2), P(4)), (minus("Width", P(2)), P(4)), (minus("Width", P(2)), minus("Height", P(4))), (P(2), minus("Height", P(4)))]),
                   noline=True, noshow=hide_or(hide, f"NOT({act})"), comment="der aktive Eintrag"))

    bar(m, vertical=False, nmin=2, nmax=8, ndef=5, adef=2, size=100, labels=NAV, draw=draw,
        active_menu=T("Aktiver Eintrag", "Active item", "Elemento activo", "Voce attiva", "Entrée active"))
    # the parts of the first row: the upper 40 px
    for p in m.parts:
        p.cell("PinY", "GUARD(Sheet.1!Height-Sheet.1!User.P*20)")
        p.cell("Height", "GUARD(Sheet.1!User.P*40)")
    m.user("SN", "MIN(MAX(ROUND(Prop.SubCount,0),2),8)", comment="die Zahl der Untereinträge")
    m.user("SA", "MIN(MAX(ROUND(Prop.SubActive,0),1),User.SN)", comment="der aktive Untereintrag")
    prop_num(m, "SubCount", T("Untereinträge", "Subitems", "Subelementos", "Sottovoci", "Sous-entrées"),
             T("Zahl der Untereinträge (2 bis 8)", "Number of subitems (2 to 8)", "Número de subelementos (de 2 a 8)", "Numero di sottovoci (da 2 a 8)",
               "Nombre de sous-entrées (2 à 8)"), 4)
    prop_num(m, "SubActive", T("Aktiver Untereintrag", "Active subitem", "Subelemento activo", "Sottovoce attiva", "Sous-entrée active"),
             T("Nummer des aktiven Untereintrags", "Number of the active subitem", "Número del subelemento activo", "Numero della sottovoce attiva",
               "Numéro de la sous-entrée active"), 1)
    act_numbers(m, "SubActive", "SubActive", T("Aktiver Untereintrag", "Active subitem", "Subelemento activo", "Sottovoce attiva", "Sous-entrée active"),
                8, "User.SA", limit="User.SN", begin_group=True)
    m.geom(box("0", "0", "Width", "Height", seed=0))
    m.geom(stroke("0", P(32), "Width", P(32), comment="unter dem Hauptmenü"))
    for k in range(1, 9):
        p = WPart(f"Sub{k}", text=SUBNAV[k - 1])
        w = "Sheet.1!Width/Sheet.1!User.SN"
        p.place(f"{w}*(MIN({k},Sheet.1!User.SN)-0.5)", "Sheet.1!User.P*16", w, "Sheet.1!User.P*32")
        hide = f"Sheet.1!User.SN<{k}"
        act = f"Sheet.1!User.SA={k}"
        p.cell("HideText", hide)
        p.look(nofill=True, noline=True)
        p.char_rows = [{"Color": INK, "Size": "7 pt", "Style": f"IF({act},5,0)"}]
        p.text_box("Width*0.5", "Height*0.5", "Width", "Height", margin=4)
        p.geom(sec(poly([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")]), nofill=True, noline=True, noshow=hide))
        m.part(p)
    four_points(m)
    category(m, "Wireframe;Navigation")
    return m


def masters(folder):
    """the masters this module gives the folder, in order"""
    if folder == "wf_mobile_nav":
        return [c.breadcrumb(), page_dots(), divider(), scrollbar(), spinner(), accordion(), c.nav_horizontal(), wizard(), section_header()], {}
    if folder == "wf_web_nav":
        return [page_dots(), divider(), scrollbar(), spinner(), wizard(), nav_two_rows(), accordion()], {}
    return [], {}

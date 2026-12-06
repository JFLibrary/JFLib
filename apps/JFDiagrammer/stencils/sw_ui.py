#!/usr/bin/env python3
# sw_ui.py -- (JD42) the Windows-like screens of Software und Datenbank › Software: SH-245 Dialoge,
# SH-249 Steuerelemente, SH-250 Symbolleisten (menus; the command icons are sw_icons.py).  Used by
# make_software.py; not a generator itself.
#
# The older, Windows-like form of what JD39 draws for wireframes: the same units (1 px = 0.2 mm,
# User.P), the same mechanics (bars of parts with Prop.Count and Prop.Active, states as shape data and
# context menu rows, values over control handles, containers), clean edges instead of the hand
# (wf_common.SKETCH False, sw_common.setup()).  Look (stencils/README.md › "Software (JD42)"): fixed greys
# locked against designs like the wireframes -- the face of dialogs and bars (FACE), buttons (BUTTON),
# white fields with grey edges -- and one accent in the design's variant colour: the title bar, the
# selected row and item, the default button's edge, the filled part of progress and slider.  Where the
# motif is JD39's (check box, option button, text field, combo box) the master is JD39's under our own
# name, the dark fills turned into the accent (accent_fills()).

import wf_common as wc
import wf_controls as wfc
import wf_controls2 as wfc2
from sw_common import (WM, WPart, T, P, px, q, n, LANGS, five, plus, minus, sec, poly, moveto, lineto, ellipse_row, prop_list,
                       prop_bool, prop_num, act_list, act_toggle, control, four_points, category, rgb, retarget, accent_cells,
                       ACCENT, INK, LINE, MID, SOFT, PALE, WHITE, DARK, FACE, BUTTON, EDGE)
from wf_common import circle, tri, strokes, stroke, chevron, container, act_numbers, hide_or, cells5

# the accent inside a formula (THEMEGUARD only stands alone)
ACC = "THEMEVAL(QuickStyleFillColor,RGB(31,95,168))"


def rect(x0, y0, x1, y1, fill=True, line=True, noshow=None, comment=None):
    return sec(poly([(x0, y0), (x1, y0), (x1, y1), (x0, y1)]), nofill=not fill, noline=not line, noshow=noshow, comment=comment)


def accent_fills(m):
    """JD39's dark fills (the primary button, the dot of an option, a slider's filled part) become the
    accent: in every sheet of m, FillForegnd and FillBkgnd #595959 and RGB(89,89,89) in their formulas"""
    for sh in [m] + m.parts:
        hit = False
        cells = []
        for name, val, us in sh.shape:
            if name in ("FillForegnd", "FillBkgnd"):
                if val == DARK:
                    val, hit = ACCENT, True
                elif "RGB(89,89,89)" in val:
                    val, hit = val.replace("RGB(89,89,89)", ACC), True
            cells.append((name, val, us))
        sh.shape = cells
        if hit:
            sh.cell("QuickStyleFillColor", "100")
    return m


def face_look(sh, fill=FACE, line=LINE, text=INK, size=8, bold=False, nofill=False, noline=False, weight=0.75):
    """the fixed greys (JD39's look(), locked against designs)"""
    sh.look(fill=fill, line=line, weight=weight, text=text, size=size, bold=bold, nofill=nofill, noline=noline)
    return sh


def accent_look(sh, text=WHITE, size=8, bold=True, line=True):
    accent_cells(sh)
    sh.char_rows = [{"Color": text, "Size": f"{n(size)} pt", "Style": "1" if bold else "0"}]
    if not line:
        sh.cell("LinePattern", "0")
    return sh


def cat(m, kind):
    category(m, f"Software;{kind}")


# ------------------------------------------------------------------------------- SH-245 Dialoge

def title_bar(m, height, buttons):
    """the title bar of a form: a part in the accent, the group's text (the title) white on it;
    buttons: "close" or "min,max,close" (part Caption, white strokes)"""
    t = WPart("TitleBar", comment="die Titelleiste in der Akzentfarbe")
    t.place("Sheet.1!Width*0.5", f"Sheet.1!Height-Sheet.1!User.P*{n(height / 2)}", "Sheet.1!Width", f"Sheet.1!User.P*{n(height)}")
    accent_look(t)
    t.cell("LockTextEdit", "1")
    t.geom(rect("0", "0", "Width", "Height"))
    m.part(t)
    k = WPart("Caption", comment="die Knöpfe der Titelleiste (weiß)")
    k.look(nofill=True, line=WHITE, weight=1)
    y = minus("Height", P(height / 2))
    rows = []
    x = 18
    if "close" in buttons:
        rows += [(minus("Width", P(x + 5)), minus(y, P(5)), minus("Width", P(x - 5)), plus(y, P(5))),
                 (minus("Width", P(x + 5)), plus(y, P(5)), minus("Width", P(x - 5)), minus(y, P(5)))]
        x += 30
    if "max" in buttons:
        k.geom(rect(minus("Width", P(x + 5)), minus(y, P(5)), minus("Width", P(x - 5)), plus(y, P(5)), fill=False, comment="maximieren"))
        x += 30
    if "min" in buttons:
        rows += [(minus("Width", P(x + 5)), minus(y, P(4)), minus("Width", P(x - 5)), minus(y, P(4)))]
    k.geom(strokes(rows, comment="schließen, minimieren"))
    m.part(k)


def form(m, face, buttons, right):
    """a window: the group carries the title (white, in front of its parts: DisplayMode 2) and the
    container cells; the parts are the face (fixed grey or white with its edge), the title bar in the
    accent and its buttons"""
    face_look(m, nofill=True, noline=True)
    m.char_rows = [{"Color": WHITE, "Size": "8 pt", "Style": "1"}]
    container(m, heading_edge="Top", heading=P(30), margin=10, resize=1, categories="Software;Container")
    m.cell("DisplayMode", "2")
    m.geom(rect("0", "0", "Width", "Height", fill=False, line=False, comment="der Kasten (unsichtbar)"))
    m.text_box(P(10), minus("Height", P(15)), minus("Width", P(right)), P(30), locx="0", halign=0)
    four_points(m)
    f = WPart("Face", comment="die Fläche des Fensters und sein Rand")
    face_look(f, fill=face)
    f.cell("LockTextEdit", "1")
    f.geom(rect("0", "0", "Width", "Height"))
    m.part(f)
    title_bar(m, 30, buttons)


FORM_NOTE = ("Ein Container (JD10), der mitwächst: was Sie darin ablegen, gehört dazu.  Titelleiste in der Akzentfarbe\n"
             "(Variantenfarbe des Designs), Fläche und Rand fest (gegen Designs gesperrt).")


def dialog_form():
    m = WM("dialog_form", "Dialog form", T("Dialogfeld", "Dialog form", "Formulario de diálogo", "Modulo di dialogo", "Formulaire de dialogue"),
           T("Ein Dialogfenster mit Titelleiste und Schließen-Knopf; was Sie darin ablegen, gehört dazu, und es wächst mit.",
             "A dialog window with a title bar and a close button; what you drop into it belongs to it, and it grows with it.",
             "Una ventana de diálogo con barra de título y botón de cerrar; lo que coloque dentro le pertenece y crece con ello.",
             "Una finestra di dialogo con barra del titolo e pulsante di chiusura; ciò che vi rilasci ne fa parte e cresce con esso.",
             "Une fenêtre de dialogue avec barre de titre et bouton de fermeture ; ce que vous y déposez lui appartient, et elle s'agrandit avec."),
           T("Dialogfeld, Dialog, Fenster, Formular, Windows, Titelleiste", "dialog, dialog box, window, form, Windows, title bar",
             "diálogo, ventana, formulario, Windows", "finestra di dialogo, finestra, modulo, Windows", "boîte de dialogue, fenêtre, formulaire, Windows"),
           "Dialogfeld 400 x 300 px: Titelleiste 30 px (Text = Titel, weiß), Schließen.\n" + FORM_NOTE + "\nVisio: „Dialogfeldformular“.",
           400, 300, text=T("Optionen", "Options", "Opciones", "Opzioni", "Options"))
    form(m, FACE, "close", 50)
    return m


def app_form():
    m = WM("app_form", "Application form", T("Anwendungsfenster", "Application form", "Formulario de aplicación", "Modulo dell'applicazione",
                                             "Formulaire d'application"),
           T("Ein Anwendungsfenster mit Titelleiste, Minimieren, Maximieren und Schließen; es nimmt Menü, Symbolleiste und Steuerelemente auf.",
             "An application window with a title bar, minimize, maximize and close; it takes menus, toolbars and controls.",
             "Una ventana de aplicación con barra de título, minimizar, maximizar y cerrar; admite menús, barras y controles.",
             "Una finestra dell'applicazione con barra del titolo, riduci, ingrandisci e chiudi; accoglie menu, barre e controlli.",
             "Une fenêtre d'application avec barre de titre, réduire, agrandir et fermer ; elle reçoit menus, barres d'outils et contrôles."),
           T("Anwendungsfenster, Fenster, Programm, Windows, Titelleiste", "application window, window, program, Windows, title bar",
             "ventana de aplicación, programa, Windows", "finestra dell'applicazione, programma, Windows", "fenêtre d'application, programme, Windows"),
           "Anwendungsfenster 640 x 400 px: Titelleiste 30 px mit Minimieren, Maximieren, Schließen, Fläche weiß.\n" + FORM_NOTE
           + "\nVisio: „Anwendungsformular“.", 640, 400, text=T("Anwendung", "Application", "Aplicación", "Applicazione", "Application"))
    form(m, WHITE, "min,max,close", 110)
    return m


STATUS = [T("Bereit", "Ready", "Listo", "Pronto", "Prêt"), T("Zeile 1", "Line 1", "Línea 1", "Riga 1", "Ligne 1"),
          T("100 %", "100%", "100 %", "100%", "100 %"), T("DE", "EN", "ES", "IT", "FR"), T("Feld 5", "Field 5", "Campo 5", "Campo 5", "Champ 5"),
          T("Feld 6", "Field 6", "Campo 6", "Campo 6", "Champ 6")]


def status_bar():
    m = WM("status_bar", "Windows status bar", T("Statusleiste", "Status bar", "Barra de estado", "Barra di stato", "Barre d'état"),
           T("Eine Statusleiste mit Feldern; die Anzahl steht in den Shape-Daten, der gelbe Punkt rechts fügt Felder hinzu.",
             "A status bar with panes; the count is in the shape data, the yellow handle on the right adds panes.",
             "Una barra de estado con paneles; el número está en los datos de forma, el controlador amarillo de la derecha añade paneles.",
             "Una barra di stato con riquadri; il numero è nei dati forma, la maniglia gialla a destra aggiunge riquadri.",
             "Une barre d'état avec des volets ; le nombre est dans les données de forme, la poignée jaune à droite ajoute des volets."),
           T("Statusleiste, Status, Leiste, Fenster, Windows", "status bar, status, bar, window, Windows", "barra de estado, estado, Windows",
             "barra di stato, stato, Windows", "barre d'état, état, Windows"),
           "Statusleiste: 1 bis 6 Felder zu 120 px, 24 px hoch, jedes vertieft (Rand oben und links dunkler), Text links;\n"
           "Mechanik der Leisten aus JD39 (wf_controls.bar).  Visio: „Statusleiste“ (vier Fassungen: hier Felder über die Anzahl).",
           None, 24)
    face_look(m)

    def draw(p, k, act, hide):
        face_look(p, nofill=True, line=EDGE)
        p.text_box(P(6), "Height*0.5", minus("Width", P(10)), "Height", locx="0", halign=0)
        p.geom(rect(P(2), P(3), minus("Width", P(2)), minus("Height", P(3)), fill=False, noshow=hide, comment="das vertiefte Feld"))

    wfc.bar(m, vertical=False, nmin=1, nmax=6, ndef=3, adef=1, size=120, labels=STATUS, draw=draw, active=False)
    m.geom(rect("0", "0", "Width", "Height", line=False))
    m.geom(stroke("0", "Height", "Width", "Height", comment="die Linie oben"))
    four_points(m)
    cat(m, "Bar")
    return m


TABS = [T("Allgemein", "General", "General", "Generale", "Général"), T("Ansicht", "View", "Vista", "Visualizza", "Affichage"),
        T("Speichern", "Save", "Guardar", "Salva", "Enregistrement"), T("Erweitert", "Advanced", "Avanzado", "Avanzate", "Avancé"),
        T("Sicherheit", "Security", "Seguridad", "Sicurezza", "Sécurité"), T("Sprache", "Language", "Idioma", "Lingua", "Langue"),
        T("Drucken", "Print", "Imprimir", "Stampa", "Impression"), T("Info", "About", "Acerca de", "Informazioni", "À propos")]


def tab_bar():
    m = WM("tab_bar", "Tab bar", T("Registerkarten", "Tab bar", "Barra de pestañas", "Barra delle schede", "Barre d'onglets"),
           T("Registerkarten wie in Windows-Dialogen; die aktive steht vorn. Anzahl und aktive Karte in den Shape-Daten und im Kontextmenü.",
             "Tabs as in Windows dialogs; the active one is in front. Count and active tab in the shape data and the shortcut menu.",
             "Pestañas como en los diálogos de Windows; la activa está delante. Número y pestaña activa en los datos de forma y el menú contextual.",
             "Schede come nelle finestre di Windows; quella attiva è davanti. Numero e scheda attiva nei dati forma e nel menu di scelta rapida.",
             "Onglets comme dans les boîtes de dialogue Windows ; l'actif est devant. Nombre et onglet actif dans les données de forme et le menu contextuel."),
           T("Registerkarten, Reiter, Tabs, Register, Dialog, Windows", "tabs, tab bar, tab strip, dialog, Windows", "pestañas, fichas, diálogo, Windows",
             "schede, tab, finestra di dialogo, Windows", "onglets, barre d'onglets, boîte de dialogue, Windows"),
           "Registerkarten: 2 bis 8 Karten zu 90 px, 28 px hoch; die aktive in der Farbe der Fläche und 3 px höher, die\n"
           "übrigen grau; die Grundlinie außer unter der aktiven.  Mechanik wie JD39 (wf_controls.bar).  Visio: „Registerkarten“.",
           None, 28)
    face_look(m, nofill=True, noline=True)

    def draw(p, k, act, hide):
        face_look(p, fill=f"IF({act},{rgb(FACE)},{rgb(BUTTON)})")
        p.cell("FillBkgnd", "FillForegnd")
        p.char_rows = [{"Color": INK, "Size": "8 pt", "Style": "0"}]
        p.text_box("Width*0.5", f"IF({act},Height*0.5,Height*0.5-User.P*1.5)", "Width", "Height", margin=2)
        top = f"IF({act},Height,Height-User.P*3)"
        p.geom(sec(poly([("0", "0"), ("0", top), ("Width", top), ("Width", "0")], close=False), noshow=hide, comment="die Karte, unten offen"))
        p.geom(rect("0", "0", "Width", top, line=False, noshow=hide, comment="ihre Fläche"))
        p.geom(sec([moveto("0", "0"), lineto("Width", "0")], nofill=True, noshow=hide_or_act(hide, act), comment="die Grundlinie"))

    wfc.bar(m, vertical=False, nmin=2, nmax=8, ndef=3, adef=1, size=90, labels=TABS, draw=draw,
            active_menu=T("Aktive Registerkarte", "Active tab", "Pestaña activa", "Scheda attiva", "Onglet actif"))
    m.geom(rect("0", "0", "Width", "Height", fill=False, line=False))
    four_points(m)
    cat(m, "Bar")
    return m


def hide_or_act(hide, act):
    return f"OR({hide},{act})"


# message icons: (file, NameU, names, keywords, fixed fill or None for the accent, Visio's name, the mark)
ICONS = [
    ("error_icon", "Error icon", T("Fehlersymbol", "Error icon", "Icono de error", "Icona di errore", "Icône d'erreur"),
     T("Fehler, Fehlersymbol, Meldung, Kreuz, Stopp", "error, error icon, message, cross, stop", "error, icono de error, mensaje, cruz",
       "errore, icona di errore, messaggio, croce", "erreur, icône d'erreur, message, croix"), "#B03A2E", "Fehlersymbol", "x"),
    ("warning_icon", "Warning icon", T("Warnsymbol", "Warning icon", "Icono de advertencia", "Icona di avviso", "Icône d'avertissement"),
     T("Warnung, Warnsymbol, Achtung, Dreieck, Ausrufezeichen", "warning, warning icon, caution, triangle, exclamation mark",
       "advertencia, icono, precaución, triángulo", "avviso, icona, attenzione, triangolo", "avertissement, icône, attention, triangle"),
     "#E3A21A", "Warnungssymbol", "!"),
    ("information_icon", "Information icon", T("Informationssymbol", "Information icon", "Icono de información", "Icona di informazione",
                                               "Icône d'information"),
     T("Information, Info, Hinweis, Meldung, i", "information, info, note, message, i", "información, info, aviso, mensaje",
       "informazione, info, nota, messaggio", "information, info, note, message"), None, "Informationssymbol", "i"),
    ("question_icon", "Question icon", T("Fragesymbol", "Question icon", "Icono de pregunta", "Icona di domanda", "Icône de question"),
     T("Frage, Fragezeichen, Rückfrage, Meldung, Hilfe", "question, question mark, prompt, message, help", "pregunta, signo de interrogación, mensaje",
       "domanda, punto interrogativo, messaggio", "question, point d'interrogation, message"), None, "Fragesymbol", "?"),
]

ICON_PROMPT = T("„{}“ für Meldungen in Dialogentwürfen.", "“{}” for messages in dialog mock-ups.", "«{}» para mensajes en maquetas de diálogos.",
                "«{}» per i messaggi nelle bozze di finestre di dialogo.", "« {} » pour les messages dans les maquettes de boîtes de dialogue.")


def message_icon(row):
    file, nu, names, kw, fill, visio, mark = row
    m = WM(file, nu, names, {l: ICON_PROMPT[l].format(names[l]) for l in LANGS}, kw,
           f"{names['de']}: 32 x 32 px, " + ("feste Farbe (Bedeutung: Fehler rot, Warnung gelb)" if fill else "in der Akzentfarbe")
           + f", Zeichen weiß bzw. dunkel (Teil Mark).\nVisio: „{visio}“.", 32, 32)
    if fill:
        face_look(m, fill=fill, line=fill)
    else:
        accent_look(m)
    m.cell("LockAspect", "1")
    m.cell("DisplayMode", "1")
    if mark == "!":
        m.geom(sec(poly([("Width*0.5", "Height*0.97"), ("Width*0.98", "Height*0.1"), ("Width*0.02", "Height*0.1")]), comment="das Dreieck"))
    else:
        m.geom(sec([ellipse_row("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")], comment="der Kreis"))
    four_points(m)
    cat(m, "Icon")
    k = WPart("Mark")
    ink = INK if mark == "!" else WHITE
    k.look(fill=ink, line=ink, weight=2.25)
    k.cell("LineCap", "1")
    if mark == "x":
        k.geom(strokes([(P(10), P(10), P(22), P(22)), (P(10), P(22), P(22), P(10))], comment="das Kreuz"))
    elif mark == "!":
        k.geom(strokes([(P(16), P(18), P(16), P(11))], comment="der Strich"))
        k.geom(circle(P(16), P(6.5), P(1.6), line=False, comment="der Punkt"))
    elif mark == "i":
        k.geom(strokes([(P(16), P(8), P(16), P(18))], comment="der Strich"))
        k.geom(circle(P(16), P(23.5), P(1.6), line=False, comment="der Punkt"))
    else:
        k.geom(sec([moveto(P(12), P(21)), "EllipticalArcTo  X = User.P*20; Y = User.P*21; A = User.P*16; B = User.P*25; C = 0 deg; D = 1\n",
                    lineto(P(16), P(16)), lineto(P(16), P(13))], nofill=True, comment="der Bogen"))
        k.geom(circle(P(16), P(7.5), P(1.6), line=False, comment="der Punkt"))
    m.part(k)
    return m


def group_box():
    m = WM("group_box", "Group box", T("Gruppenfeld", "Group box", "Cuadro de grupo", "Casella di gruppo", "Zone de groupe"),
           T("Ein Gruppenfeld mit dem Titel im oberen Rand, das zusammengehörige Steuerelemente umrahmt; was Sie darin ablegen, gehört dazu, und es wächst mit.",
             "A group box with its title in the top edge that frames related controls; what you drop into it belongs to it, and it grows with it.",
             "Un cuadro de grupo con el título en el borde superior que enmarca controles relacionados; lo que coloque dentro le pertenece y crece con ello.",
             "Una casella di gruppo con il titolo nel bordo superiore che racchiude controlli correlati; ciò che vi rilasci ne fa parte e cresce con esso.",
             "Une zone de groupe avec son titre dans le bord supérieur qui encadre des contrôles liés ; ce que vous y déposez lui appartient, et elle s'agrandit avec."),
           T("Gruppenfeld, Tafel, Rahmen, Gruppe, Panel, Windows", "group box, panel, frame, group, Windows", "cuadro de grupo, panel, marco, grupo, Windows",
             "casella di gruppo, pannello, cornice, gruppo, Windows", "zone de groupe, panneau, cadre, groupe, Windows"),
           "Gruppenfeld 240 x 120 px: ein grauer Rahmen (fest, MID), oben 8 px unter der Kante; der Text ist der Titel und\n"
           "unterbricht den oberen Rand (die Lücke folgt TEXTWIDTH mit 5 % Spiel, ohne Text keine).  Durchsichtig wie in Windows: es liegt\n"
           "auf der Fläche eines Dialogs.  Ein Container (JD10), der mitwächst, Kopf 16 px oben.  Visio: „Tafel“.", 240, 120,
           text=T("Gruppe", "Group", "Grupo", "Gruppo", "Groupe"))
    face_look(m, nofill=True, line=MID)
    container(m, heading_edge="Top", heading=P(16), margin=10, resize=1, categories="Software;Container")
    m.user("G", 'IF(STRSAME(SHAPETEXT(TheText),""),User.P*6,MIN(User.P*12+TEXTWIDTH(TheText)*1.05,Width))',
           comment="das Ende der Lücke für den Titel im oberen Rand")
    ty = minus("Height", P(8))
    m.geom(rect("0", "0", "Width", "Height", fill=False, line=False, comment="der Kasten (unsichtbar)"))
    m.geom(sec([moveto(P(6), ty), lineto("0", ty), lineto("0", "0"), lineto("Width", "0"), lineto("Width", ty), lineto("User.G", ty)],
               nofill=True, comment="der Rahmen, oben für den Titel offen"))
    m.text_box(P(8), ty, minus("Width", P(16)), P(16), locx="0", halign=0)
    four_points(m)
    return m


TB_KINDS = [T("Schließen", "Close", "Cerrar", "Chiudi", "Fermer"), T("Minimieren", "Minimize", "Minimizar", "Riduci a icona", "Réduire"),
            T("Maximieren", "Maximize", "Maximizar", "Ingrandisci", "Agrandir"),
            T("Wiederherstellen", "Restore", "Restaurar", "Ripristina", "Restaurer"), T("Hilfe", "Help", "Ayuda", "Guida", "Aide")]
KIND_L = T("Art", "Kind", "Tipo", "Tipo", "Type")


def title_bar_button():
    m = WM("title_bar_button", "Title bar button", T("Titelleistenknopf", "Title bar button", "Botón de barra de título",
                                                     "Pulsante della barra del titolo", "Bouton de barre de titre"),
           T("Ein Knopf der Titelleiste: Schließen, Minimieren, Maximieren, Wiederherstellen oder Hilfe; die Art wählen Sie im Kontextmenü.",
             "A title bar button: close, minimize, maximize, restore or help; choose the kind from the shortcut menu.",
             "Un botón de la barra de título: cerrar, minimizar, maximizar, restaurar o ayuda; elija el tipo en el menú contextual.",
             "Un pulsante della barra del titolo: chiudi, riduci a icona, ingrandisci, ripristina o guida; scegli il tipo dal menu di scelta rapida.",
             "Un bouton de barre de titre : fermer, réduire, agrandir, restaurer ou aide ; choisissez le type dans le menu contextuel."),
           T("Titelleistenknopf, Schließen, Minimieren, Maximieren, Hilfe, Fenster, Windows",
             "title bar button, close, minimize, maximize, help, window, Windows", "botón, cerrar, minimizar, maximizar, ayuda, Windows",
             "pulsante, chiudi, riduci a icona, ingrandisci, guida, Windows", "bouton, fermer, réduire, agrandir, aide, Windows"),
           "Titelleistenknopf 24 x 20 px: graue Schaltfläche (fest) mit dunklem Zeichen (Teil Glyph): Kreuz, Strich,\n"
           "Fenster, zwei Fenster oder Fragezeichen; die Art über Shape-Daten und Kontextmenü (Prop.Kind).  Grau wie die\n"
           "klassischen Knöpfe, damit er auf der Titelleiste in der Akzentfarbe wie auf grauer Fläche steht.\n"
           "Visio: „Dialogfeld-Schaltfläche“.", 24, 20)
    m.user("K", "MAX(0,LOOKUP(Prop.Kind,Prop.Kind.Format))", comment="0 Schließen, 1 Minimieren, 2 Maximieren, 3 Wiederherstellen, 4 Hilfe")
    prop_list(m, "Kind", KIND_L, T("Schließen, Minimieren, Maximieren, Wiederherstellen oder Hilfe", "Close, minimize, maximize, restore or help",
                                   "Cerrar, minimizar, maximizar, restaurar o ayuda", "Chiudi, riduci a icona, ingrandisci, ripristina o guida",
                                   "Fermer, réduire, agrandir, restaurer ou aide"), TB_KINDS, 0)
    act_list(m, "Kind", "Kind", KIND_L, TB_KINDS, "User.K")
    face_look(m, fill=BUTTON, line=EDGE)
    m.cell("DisplayMode", "1")
    m.geom(rect("0", "0", "Width", "Height"))
    four_points(m)
    cat(m, "Control")
    g = WPart("Glyph", comment="das Zeichen der Art (dunkel)")
    g.look(fill=INK, line=INK, weight=1.25)
    cx, cy = "Width*0.5", "Height*0.5"
    X = lambda d: plus(cx, P(d)) if d >= 0 else minus(cx, P(-d))
    Y = lambda d: plus(cy, P(d)) if d >= 0 else minus(cy, P(-d))
    g.geom(strokes([(X(-4), Y(-4), X(4), Y(4)), (X(-4), Y(4), X(4), Y(-4))], noshow="Sheet.1!User.K<>0", comment="Schließen: das Kreuz"))
    g.geom(strokes([(X(-4), Y(-3.5), X(4), Y(-3.5))], noshow="Sheet.1!User.K<>1", comment="Minimieren: der Strich unten"))
    g.geom(rect(X(-4), Y(-4), X(4), Y(4), fill=False, noshow="Sheet.1!User.K<>2", comment="Maximieren: das Fenster"))
    g.geom(strokes([(X(-4), Y(3), X(4), Y(3))], noshow="Sheet.1!User.K<>2", comment="Maximieren: seine Titelleiste"))
    g.geom(rect(X(-4), Y(-4), X(2), Y(2), fill=False, noshow="Sheet.1!User.K<>3", comment="Wiederherstellen: das vordere Fenster"))
    g.geom(sec([moveto(X(-2), Y(2)), lineto(X(-2), Y(4)), lineto(X(4), Y(4)), lineto(X(4), Y(-2)), lineto(X(2), Y(-2))], nofill=True,
               noshow="Sheet.1!User.K<>3", comment="Wiederherstellen: das hintere Fenster"))
    g.geom(sec([moveto(X(-2.4), Y(2.4)), f"EllipticalArcTo  X = {X(2.4)}; Y = {Y(2.4)}; A = {cx}; B = {Y(4.8)}; C = 0 deg; D = 1\n",
                lineto(cx, Y(-0.4)), lineto(cx, Y(-2))], nofill=True, noshow="Sheet.1!User.K<>4", comment="Hilfe: der Bogen des Fragezeichens"))
    g.geom(circle(cx, Y(-4.6), P(1), line=False, noshow="Sheet.1!User.K<>4", comment="Hilfe: der Punkt"))
    m.part(g)
    return m


def status_bar_progress():
    m = WM("status_bar_progress", "Status bar with progress", T("Statusleiste mit Fortschritt", "Status bar with progress",
                                                                "Barra de estado con progreso", "Barra di stato con avanzamento",
                                                                "Barre d'état avec progression"),
           T("Eine Statusleiste mit Meldung und Fortschrittsanzeige; ziehen Sie den gelben Steuerpunkt oder ändern Sie den Prozentwert in den Shape-Daten.",
             "A status bar with a message and a progress bar; drag the yellow control handle or change the percentage in the shape data.",
             "Una barra de estado con un mensaje y una barra de progreso; arrastre el controlador amarillo o cambie el porcentaje en los datos de forma.",
             "Una barra di stato con un messaggio e una barra di avanzamento; trascina la maniglia gialla o modifica la percentuale nei dati forma.",
             "Une barre d'état avec un message et une barre de progression ; faites glisser la poignée jaune ou modifiez le pourcentage dans les données de forme."),
           T("Statusleiste, Fortschritt, Verlauf, Laden, Status, Windows", "status bar, progress, loading, status, Windows",
             "barra de estado, progreso, carga, Windows", "barra di stato, avanzamento, caricamento, Windows",
             "barre d'état, progression, chargement, Windows"),
           "Statusleiste mit Fortschritt 400 x 24 px: links ein vertieftes Feld mit dem Text (der Text des Shapes, Teil Field),\n"
           "rechts eine Fortschrittsanzeige 120 px (Teile Track und Bar, gefüllter Teil in der Akzentfarbe bis Prop.Percent,\n"
           "Steuerpunkt wie JD39: wf_controls2.value_handle).  Visio: „Statusleiste“ (die Fassung mit Verlauf).", 400, 24,
           text=T("Wird gespeichert …", "Saving…", "Guardando…", "Salvataggio…", "Enregistrement…"))
    prop_num(m, "Percent", T("Prozent", "Percent", "Porcentaje", "Percentuale", "Pourcentage"),
             T("Fortschritt von 0 bis 100", "Progress from 0 to 100", "Progreso de 0 a 100", "Avanzamento da 0 a 100", "Progression de 0 à 100"), 40)
    m.user("X0", "Width-User.P*124", comment="der linke Rand der Fortschrittsanzeige (120 px, 4 px vor dem rechten Rand)")
    m.user("X", "User.X0+User.P*2+User.P*116*MIN(MAX(Prop.Percent,0),100)/100", comment="das Ende des gefüllten Teils")
    face_look(m)
    m.cell("DisplayMode", "1")
    m.geom(rect("0", "0", "Width", "Height", line=False))
    m.geom(stroke("0", "Height", "Width", "Height", comment="die Linie oben"))
    m.text_box(P(8), "Height*0.5", minus("User.X0", P(16)), "Height", locx="0", halign=0)
    wfc2.value_handle(m, "Percent", "Percent", "(User.X0+User.P*2)", P(116), "Height*0.5",
                 T("Fortschritt einstellen", "Set the progress", "Ajustar el progreso", "Imposta l'avanzamento", "Régler la progression"))
    four_points(m)
    cat(m, "Bar")
    f = WPart("Field", comment="das vertiefte Feld um den Text")
    face_look(f, nofill=True, line=EDGE)
    f.geom(rect(P(2), P(3), minus("Sheet.1!User.X0", P(6)), minus("Height", P(3)), fill=False))
    m.part(f)
    t = WPart("Track", comment="die Bahn der Fortschrittsanzeige")
    face_look(t, fill=PALE, line=EDGE)
    t.geom(rect("Sheet.1!User.X0", P(5), minus("Width", P(4)), minus("Height", P(5))))
    m.part(t)
    b = WPart("Bar", comment="der gefüllte Teil in der Akzentfarbe")
    accent_look(b, line=False)
    b.geom(rect(plus("Sheet.1!User.X0", P(2)), P(7), "MAX(Sheet.1!User.X,Sheet.1!User.X0+User.P*2.5)", minus("Height", P(7)), line=False))
    m.part(b)
    return m


def single_tab(bottom):
    if bottom:
        file, nu, names, visio = "tab_bottom", "Bottom tab", T("Registerkarte unten", "Bottom tab", "Pestaña inferior", "Scheda in basso",
                                                               "Onglet inférieur"), "Unteres Registerkart…"
    else:
        file, nu, names, visio = "tab_top", "Top tab", T("Registerkarte oben", "Top tab", "Pestaña superior", "Scheda in alto",
                                                         "Onglet supérieur"), "Oberes Registerkart…"
    side = T("unten", "bottom", "inferior", "in basso", "inférieure") if bottom else T("oben", "top", "superior", "in alto", "supérieure")
    m = WM(file, nu, names,
           T(f"Eine einzelne Registerkarte, die {'unten an einem Bereich hängt' if bottom else 'oben auf einem Bereich steht'}; aktiv oder nicht wählen Sie im Kontextmenü.",
             f"A single tab {'hanging below an area' if bottom else 'standing on top of an area'}; choose active or not from the shortcut menu.",
             f"Una sola pestaña {'colgada debajo de un área' if bottom else 'sobre un área'}; elija activa o no en el menú contextual.",
             f"Una singola scheda {'appesa sotto un' + chr(39) + 'area' if bottom else 'posata sopra un' + chr(39) + 'area'}; scegli attiva o no dal menu di scelta rapida.",
             f"Un seul onglet {'accroché sous une zone' if bottom else 'posé sur une zone'} ; choisissez actif ou non dans le menu contextuel."),
           T(f"Registerkarte, Reiter, Tab, {side['de']}, Windows", f"tab, {side['en']} tab, tab item, Windows", f"pestaña, ficha, {side['es']}, Windows",
             f"scheda, tab, {side['it']}, Windows", f"onglet, onglet {'inférieur' if bottom else 'supérieur'}, intercalaire, Windows"),
           f"Registerkarte {side['de']} 90 x 28 px: aktiv in der Farbe der Fläche und volle Höhe, sonst grau, 3 px niedriger und mit\n"
           f"der Grundlinie {'oben' if bottom else 'unten'}; {'unten' if not bottom else 'oben'} offen wie in der Leiste Registerkarten"
           f"{' (gespiegelt)' if bottom else ''}.  Prop.Active, Kontextmenü.\nVisio: „{visio}“.", 90, 28, text=TABS[0])
    act_l = T("Aktiv", "Active", "Activa", "Attiva", "Actif")
    prop_bool(m, "Active", act_l, T("Ob die Registerkarte vorn steht", "Whether the tab is in front", "Si la pestaña está delante",
                                    "Se la scheda è in primo piano", "Si l'onglet est au premier plan"), "TRUE")
    act_toggle(m, "Active", "Active", act_l)
    act = "Prop.Active"
    face_look(m, fill=f"IF({act},{rgb(FACE)},{rgb(BUTTON)})")
    m.cell("FillBkgnd", "FillForegnd")
    if bottom:
        edge = f"IF({act},0,User.P*3)"
        m.geom(sec(poly([("0", "Height"), ("0", edge), ("Width", edge), ("Width", "Height")], close=False), nofill=True,
                   comment="die Karte, oben offen"))
        m.geom(rect("0", edge, "Width", "Height", line=False, comment="ihre Fläche"))
        m.geom(sec([moveto("0", "Height"), lineto("Width", "Height")], nofill=True, noshow=act, comment="die Grundlinie"))
        m.text_box("Width*0.5", f"IF({act},Height*0.5,Height*0.5+User.P*1.5)", "Width", "Height", margin=2)
    else:
        edge = f"IF({act},Height,Height-User.P*3)"
        m.geom(sec(poly([("0", "0"), ("0", edge), ("Width", edge), ("Width", "0")], close=False), nofill=True, comment="die Karte, unten offen"))
        m.geom(rect("0", "0", "Width", edge, line=False, comment="ihre Fläche"))
        m.geom(sec([moveto("0", "0"), lineto("Width", "0")], nofill=True, noshow=act, comment="die Grundlinie"))
        m.text_box("Width*0.5", f"IF({act},Height*0.5,Height*0.5-User.P*1.5)", "Width", "Height", margin=2)
    four_points(m)
    cat(m, "Control")
    return m


def scroll_bar(vertical):
    if vertical:
        file, nu = "scroll_bar_vertical", "Vertical scroll bar"
        names = T("Senkrechte Bildlaufleiste", "Vertical scroll bar", "Barra de desplazamiento vertical", "Barra di scorrimento verticale",
                  "Barre de défilement verticale")
        w, h, dims = 17, 200, "17 x 200 px"
    else:
        file, nu = "scroll_bar_horizontal", "Horizontal scroll bar"
        names = T("Waagrechte Bildlaufleiste", "Horizontal scroll bar", "Barra de desplazamiento horizontal", "Barra di scorrimento orizzontale",
                  "Barre de défilement horizontale")
        w, h, dims = 200, 17, "200 x 17 px"
    d = T("senkrechte", "vertical", "vertical", "verticale", "verticale") if vertical else T("waagrechte", "horizontal", "horizontal", "orizzontale",
                                                                                            "horizontale")
    m = WM(file, nu, names,
           T(f"Eine {d['de']} Bildlaufleiste wie in Windows mit Pfeilknöpfen und Schieber; ziehen Sie den gelben Steuerpunkt, Lage und Größe des Schiebers stehen in den Shape-Daten.",
             f"A {d['en']} scroll bar as in Windows with arrow buttons and a thumb; drag the yellow control handle, position and size of the thumb are in the shape data.",
             f"Una barra de desplazamiento {d['es']} como en Windows con botones de flecha y cuadro; arrastre el controlador amarillo, posición y tamaño del cuadro en los datos de forma.",
             f"Una barra di scorrimento {d['it']} come in Windows con pulsanti freccia e cursore; trascina la maniglia gialla, posizione e dimensione del cursore nei dati forma.",
             f"Une barre de défilement {d['fr']} comme sous Windows avec boutons fléchés et curseur ; faites glisser la poignée jaune, position et taille du curseur dans les données de forme."),
           T(f"Bildlaufleiste, Scrollleiste, Scrollbar, blättern, {d['de']}, Windows", f"scroll bar, scrollbar, scroll, {d['en']}, Windows",
             f"barra de desplazamiento, desplazar, {d['es']}, Windows", f"barra di scorrimento, scorrere, {d['it']}, Windows",
             f"barre de défilement, défiler, {d['fr']}, Windows"),
           f"{names['de']} {dims}: Bahn blass, an den Enden quadratische Pfeilknöpfe, dazwischen der Schieber (Teil Buttons,\n"
           f"grau; Pfeile Teil Arrows).  Lage 0 bis 100 % (Prop.Position, Steuerpunkt auf dem Schieber, SETATREF) und Größe\n"
           f"in Prozent der Bahn (Prop.Size); Mechanik wie JD39 (wf_nav.scrollbar).  Visio: „Scrollleiste“ (hier zwei Master).", w, h)
    prop_num(m, "Position", T("Lage", "Position", "Posición", "Posizione", "Position"),
             T("Lage des Schiebers von 0 (oben) bis 100 (unten)", "Position of the thumb from 0 (top) to 100 (bottom)",
               "Posición del cuadro de 0 (arriba) a 100 (abajo)", "Posizione del cursore da 0 (alto) a 100 (basso)",
               "Position du curseur de 0 (haut) à 100 (bas)") if vertical else
             T("Lage des Schiebers von 0 (links) bis 100 (rechts)", "Position of the thumb from 0 (left) to 100 (right)",
               "Posición del cuadro de 0 (izquierda) a 100 (derecha)", "Posizione del cursore da 0 (sinistra) a 100 (destra)",
               "Position du curseur de 0 (gauche) à 100 (droite)"), 0)
    prop_num(m, "Size", T("Größe", "Size", "Tamaño", "Dimensione", "Taille"),
             T("Größe des Schiebers in Prozent der Bahn (10 bis 100)", "Size of the thumb in per cent of the track (10 to 100)",
               "Tamaño del cuadro en porcentaje de la barra (10 a 100)", "Dimensione del cursore in percentuale (da 10 a 100)",
               "Taille du curseur en pourcentage de la barre (10 à 100)"), 30)
    along, across = ("Height", "Width") if vertical else ("Width", "Height")
    m.user("B", across, comment="die Seite der quadratischen Pfeilknöpfe")
    m.user("L", f"{along}-User.B*2", comment="die Bahn zwischen den Knöpfen")
    m.user("TH", "MAX(User.P*8,User.L*MIN(MAX(Prop.Size,10),100)/100)", comment="die Länge des Schiebers")
    m.user("F", "MAX(User.L-User.TH,User.P*0.01)", comment="der Weg des Schiebers")
    pos = "MIN(MAX(Prop.Position,0),100)/100"
    if vertical:
        m.user("C", f"Height-User.B-User.TH*0.5-(User.L-User.TH)*{pos}", comment="die Mitte des Schiebers")
        control(m, "Position", "Width*0.5",
                "Height-User.B-User.TH*0.5-(User.L-User.TH)*SETATREF(Prop.Position,SETATREFEVAL(MIN(MAX(ROUND((Height-User.B-User.TH*0.5-SETATREFEXPR())/User.F*100,0),0),100)))/100",
                T("Schieber verschieben", "Move the thumb", "Mover el cuadro", "Sposta il cursore", "Déplacer le curseur"), xcon=1, ycon=0)
    else:
        m.user("C", f"User.B+User.TH*0.5+(User.L-User.TH)*{pos}", comment="die Mitte des Schiebers")
        control(m, "Position",
                "User.B+User.TH*0.5+(User.L-User.TH)*SETATREF(Prop.Position,SETATREFEVAL(MIN(MAX(ROUND((SETATREFEXPR()-User.B-User.TH*0.5)/User.F*100,0),0),100)))/100",
                "Height*0.5", T("Schieber verschieben", "Move the thumb", "Mover el cuadro", "Sposta il cursore", "Déplacer le curseur"), xcon=0, ycon=1)
    face_look(m, fill=PALE, line=SOFT)
    m.cell("DisplayMode", "1")
    m.geom(rect("0", "0", "Width", "Height"))
    four_points(m)
    cat(m, "Control")
    b = WPart("Buttons", comment="die Pfeilknöpfe und der Schieber (grau)")
    face_look(b, fill=BUTTON, line=EDGE)
    B, C, TH = "Sheet.1!User.B", "Sheet.1!User.C", "Sheet.1!User.TH"
    if vertical:
        b.geom(rect("0", minus("Height", B), "Width", "Height", comment="der Knopf oben"))
        b.geom(rect("0", "0", "Width", B, comment="der Knopf unten"))
        b.geom(rect(P(1), f"{C}-{TH}*0.5", minus("Width", P(1)), f"{C}+{TH}*0.5", comment="der Schieber"))
    else:
        b.geom(rect("0", "0", B, "Height", comment="der Knopf links"))
        b.geom(rect(minus("Width", B), "0", "Width", "Height", comment="der Knopf rechts"))
        b.geom(rect(f"{C}-{TH}*0.5", P(1), f"{C}+{TH}*0.5", minus("Height", P(1)), comment="der Schieber"))
    m.part(b)
    a = WPart("Arrows", comment="die Pfeile auf den Knöpfen (dunkel)")
    face_look(a, fill=INK, noline=True)
    if vertical:
        for cy, s, cm in ((f"Height-{B}*0.5", 1, "nach oben"), (f"{B}*0.5", -1, "nach unten")):
            a.geom(tri([(minus("Width*0.5", P(3.5)), minus(cy, P(2 * s))), (plus("Width*0.5", P(3.5)), minus(cy, P(2 * s))),
                        ("Width*0.5", plus(cy, P(2 * s)))], comment=cm))
    else:
        for cx, s, cm in ((f"{B}*0.5", -1, "nach links"), (f"Width-{B}*0.5", 1, "nach rechts")):
            a.geom(tri([(minus(cx, P(2 * s)), plus("Height*0.5", P(3.5))), (minus(cx, P(2 * s)), minus("Height*0.5", P(3.5))),
                        (plus(cx, P(2 * s)), "Height*0.5")], comment=cm))
    m.part(a)
    return m


def size_grip():
    m = WM("size_grip", "Size grip", T("Größenziehpunkt", "Size grip", "Control de tamaño", "Maniglia di ridimensionamento", "Poignée de redimensionnement"),
           T("Die Punkte in der rechten unteren Ecke eines Fensters, an denen man seine Größe zieht.",
             "The dots in the lower right corner of a window where you drag its size.",
             "Los puntos de la esquina inferior derecha de una ventana desde los que se cambia su tamaño.",
             "I punti nell'angolo inferiore destro di una finestra da cui se ne trascinano le dimensioni.",
             "Les points dans le coin inférieur droit d'une fenêtre, par lesquels on en tire la taille."),
           T("Größenziehpunkt, Größe ändern, Ecke, Griff, Fenster, Windows", "size grip, resize, corner, grip, window, Windows",
             "control de tamaño, redimensionar, esquina, Windows", "maniglia, ridimensionare, angolo, Windows",
             "poignée, redimensionner, coin, Windows"),
           "Größenziehpunkt 16 x 16 px: sechs Punkte 2 x 2 px als Dreieck in der rechten unteren Ecke (fest, EDGE), am\n"
           "rechten unteren Rand verankert.  Visio: „Größenziehpunkt“.", 16, 16)
    face_look(m, fill=EDGE, noline=True)
    m.cell("LockAspect", "1")
    m.geom(rect("0", "0", "Width", "Height", fill=False, line=False, comment="der Kasten (unsichtbar)"))
    for dx, dy in ((3, 3), (7, 3), (11, 3), (3, 7), (7, 7), (3, 11)):
        m.geom(rect(minus("Width", P(dx + 1)), P(dy - 1), minus("Width", P(dx - 1)), P(dy + 1), line=False))
    four_points(m)
    cat(m, "Control")
    return m


NOTE_KINDS = [T("Information", "Information", "Información", "Informazione", "Information"), T("Warnung", "Warning", "Advertencia", "Avviso", "Avertissement"),
              T("Fehler", "Error", "Error", "Errore", "Erreur")]
# the colour of a kind: the accent, the warning's and the error's fixed colours (as the message icons)
NOTE_COLOR = f"IF(Sheet.1!User.K=0,{ACC},IF(Sheet.1!User.K=1,RGB(227,162,26),RGB(176,58,46)))"


def notification_bar():
    m = WM("notification_bar", "Notification bar", T("Benachrichtigungsleiste", "Notification bar", "Barra de notificación", "Barra di notifica",
                                                     "Barre de notification"),
           T("Eine Leiste über die Breite eines Fensters mit Symbol, Meldung und Schließen-Kreuz; Information, Warnung oder Fehler wählen Sie im Kontextmenü.",
             "A bar across a window with an icon, a message and a close cross; choose information, warning or error from the shortcut menu.",
             "Una barra a lo ancho de una ventana con icono, mensaje y aspa de cierre; elija información, advertencia o error en el menú contextual.",
             "Una barra lungo la finestra con icona, messaggio e croce di chiusura; scegli informazione, avviso o errore dal menu di scelta rapida.",
             "Une barre sur la largeur d'une fenêtre avec icône, message et croix de fermeture ; choisissez information, avertissement ou erreur dans le menu contextuel."),
           T("Benachrichtigungsleiste, Infoleiste, Hinweis, Warnung, Fehler, Meldung, Windows",
             "notification bar, info bar, message bar, warning, error, Windows", "barra de notificación, aviso, advertencia, error, Windows",
             "barra di notifica, avviso, errore, messaggio, Windows", "barre de notification, avertissement, erreur, message, Windows"),
           "Benachrichtigungsleiste 400 x 32 px: Fläche hell getönt (MSOTINT 85 %) und Rand in der Farbe der Art, links ein\n"
           "Symbol 16 px (Teile Icon und Mark, wie die Meldungssymbole), der Text ist die Meldung, rechts ein Schließen-Kreuz\n"
           "(Teil Close).  Art über Shape-Daten und Kontextmenü (Prop.Kind): Information in der Akzentfarbe, Warnung und\n"
           "Fehler fest wie die Meldungssymbole (#E3A21A, #B03A2E).  Visio: „Benachrichtigungsleiste“.", 400, 32,
           text=T("Eine neuere Version ist verfügbar.", "A newer version is available.", "Hay una versión más reciente.",
                  "È disponibile una versione più recente.", "Une version plus récente est disponible."))
    m.user("K", "MAX(0,LOOKUP(Prop.Kind,Prop.Kind.Format))", comment="0 Information, 1 Warnung, 2 Fehler")
    prop_list(m, "Kind", KIND_L, T("Information, Warnung oder Fehler", "Information, warning or error", "Información, advertencia o error",
                                   "Informazione, avviso o errore", "Information, avertissement ou erreur"), NOTE_KINDS, 0)
    act_list(m, "Kind", "Kind", KIND_L, NOTE_KINDS, "User.K")
    face_look(m, fill=WHITE, line=EDGE)
    m.cell("FillForegnd", f"IF(User.K=0,MSOTINT({ACC},85),IF(User.K=1,MSOTINT(RGB(227,162,26),80),MSOTINT(RGB(176,58,46),85)))")
    m.cell("FillBkgnd", "FillForegnd")
    m.cell("LineColor", NOTE_COLOR.replace("Sheet.1!", ""))
    m.cell("QuickStyleFillColor", "100")
    m.cell("DisplayMode", "1")
    m.geom(rect("0", "0", "Width", "Height"))
    m.text_box(P(34), "Height*0.5", minus("Width", P(66)), "Height", locx="0", halign=0)
    four_points(m)
    cat(m, "Bar")
    cx, cy = P(18), "Height*0.5"
    Y = lambda d: plus(cy, P(d)) if d >= 0 else minus(cy, P(-d))
    i = WPart("Icon", comment="das Symbol: Kreis (Information, Fehler) oder Dreieck (Warnung)")
    face_look(i, fill=WHITE, line=WHITE)
    i.cell("FillForegnd", NOTE_COLOR)
    i.cell("FillBkgnd", "FillForegnd")
    i.cell("LineColor", "FillForegnd")
    i.cell("QuickStyleFillColor", "100")
    i.geom(circle(cx, cy, P(8), noshow="Sheet.1!User.K=1", comment="der Kreis"))
    i.geom(tri([(cx, Y(7.5)), (P(26), Y(-6.4)), (P(10), Y(-6.4))], line=True, noshow="Sheet.1!User.K<>1", comment="das Dreieck"))
    m.part(i)
    k = WPart("Mark", comment="das Zeichen: weiß, auf der Warnung dunkel")
    ink = f"IF(Sheet.1!User.K=1,{rgb(INK)},{rgb(WHITE)})"
    face_look(k, fill=WHITE, line=WHITE, weight=1.5)
    k.cell("FillForegnd", ink)
    k.cell("FillBkgnd", "FillForegnd")
    k.cell("LineColor", ink)
    k.geom(sec([moveto(cx, Y(-4.5)), lineto(cx, Y(1))], nofill=True, noshow="Sheet.1!User.K<>0", comment="Information: der Strich"))
    k.geom(circle(cx, Y(3.8), P(1), line=False, noshow="Sheet.1!User.K<>0", comment="Information: der Punkt"))
    k.geom(sec([moveto(cx, Y(1.5)), lineto(cx, Y(-2))], nofill=True, noshow="Sheet.1!User.K<>1", comment="Warnung: der Strich"))
    k.geom(circle(cx, Y(-4.3), P(0.9), line=False, noshow="Sheet.1!User.K<>1", comment="Warnung: der Punkt"))
    k.geom(strokes([(P(15), Y(-3), P(21), Y(3)), (P(15), Y(3), P(21), Y(-3))], noshow="Sheet.1!User.K<>2", comment="Fehler: das Kreuz"))
    m.part(k)
    c = WPart("Close", comment="das Schließen-Kreuz rechts (dunkel)")
    face_look(c, nofill=True, line=INK, weight=1)
    c.geom(strokes([(minus("Width", P(20)), Y(-4), minus("Width", P(12)), Y(4)), (minus("Width", P(20)), Y(4), minus("Width", P(12)), Y(-4))]))
    m.part(c)
    return m


# ------------------------------------------------------------------------------- SH-249 Steuerelemente

LOOK3 = [T("Standard", "Default", "Estándar", "Standard", "Standard"), T("Standardschaltfläche", "Default button", "Botón predeterminado",
                                                                       "Pulsante predefinito", "Bouton par défaut"),
         T("Deaktiviert", "Disabled", "Desactivado", "Disattivato", "Désactivé")]
LOOK_L = T("Darstellung", "Appearance", "Apariencia", "Aspetto", "Apparence")


def button():
    m = WM("button", "Command button", T("Schaltfläche", "Button", "Botón", "Pulsante", "Bouton"),
           T("Eine Schaltfläche wie in Windows. Standard, Standardschaltfläche (Rand in der Akzentfarbe) oder deaktiviert wählen Sie im Kontextmenü.",
             "A button as in Windows. Choose default, default button (edge in the accent colour) or disabled from the shortcut menu.",
             "Un botón como en Windows. Elija estándar, botón predeterminado (borde en el color de acento) o desactivado en el menú contextual.",
             "Un pulsante come in Windows. Scegli standard, pulsante predefinito (bordo nel colore d'accento) o disattivato dal menu di scelta rapida.",
             "Un bouton comme sous Windows. Choisissez standard, bouton par défaut (bord dans la couleur d'accent) ou désactivé dans le menu contextuel."),
           T("Schaltfläche, Knopf, Button, OK, Abbrechen, Windows", "button, command button, push button, OK, Cancel, Windows",
             "botón, aceptar, cancelar, Windows", "pulsante, OK, annulla, Windows", "bouton, OK, annuler, Windows"),
           "Schaltfläche 100 x 28 px: graue Fläche, Rand grau, als Standardschaltfläche in der Akzentfarbe und 1,5 pt;\n"
           "deaktiviert blass.  Darstellung über Shape-Daten und Kontextmenü wie JD39.  Visio: „Schaltfläche“.", 100, 28,
           text=T("OK", "OK", "Aceptar", "OK", "OK"))
    m.user("S", "MAX(0,LOOKUP(Prop.Look,Prop.Look.Format))", comment="0 Standard, 1 Standardschaltfläche, 2 Deaktiviert")
    face_look(m, fill=BUTTON, line=EDGE)
    m.cell("FillForegnd", f"IF(User.S=2,{rgb(PALE)},{rgb(BUTTON)})")
    m.cell("FillBkgnd", "FillForegnd")
    m.cell("QuickStyleFillColor", "100")
    m.cell("LineColor", f"IF(User.S=1,{ACC},IF(User.S=2,{rgb(SOFT)},{rgb(EDGE)}))")
    m.cell("LineWeight", "IF(User.S=1,1.5 pt,0.75 pt)")
    m.char_rows = [{"Color": f"IF(User.S=2,{rgb(MID)},{rgb(INK)})", "Size": "8 pt", "Style": "0"}]
    prop_list(m, "Look", LOOK_L, T("Standard, Standardschaltfläche oder deaktiviert", "Default, default button or disabled",
                                   "Estándar, botón predeterminado o desactivado", "Standard, pulsante predefinito o disattivato",
                                   "Standard, bouton par défaut ou désactivé"), LOOK3, 0)
    act_list(m, "Look", "Look", LOOK_L, LOOK3, "User.S")
    m.geom(rect("0", "0", "Width", "Height"))
    m.text_box("Width*0.5", "Height*0.5", "Width", "Height", margin=4)
    four_points(m)
    cat(m, "Control")
    return m


def label():
    m = WM("label", "Label", T("Beschriftung", "Label", "Etiqueta", "Etichetta", "Étiquette"),
           T("Eine Beschriftung für ein Feld oder eine Gruppe; der Text steht links.", "A label for a field or group; the text is on the left.",
             "Una etiqueta para un campo o grupo; el texto está a la izquierda.", "Un'etichetta per un campo o un gruppo; il testo è a sinistra.",
             "Une étiquette pour un champ ou un groupe ; le texte est à gauche."),
           T("Beschriftung, Bezeichnung, Label, Text, Feldname", "label, caption, text, field name", "etiqueta, texto, rótulo",
             "etichetta, testo, didascalia", "étiquette, libellé, texte"),
           "Beschriftung 120 x 20 px: Text links, ohne Rahmen.  Visio: „Beschriftung“.", 120, 20,
           text=T("Name:", "Name:", "Nombre:", "Nome:", "Nom :"))
    face_look(m, nofill=True, noline=True)
    m.geom(rect("0", "0", "Width", "Height", fill=False, line=False))
    m.text_box("0", "Height*0.5", "Width", "Height", locx="0", halign=0)
    four_points(m)
    cat(m, "Control")
    return m


def from_jd39(fn, file, nu, names, prompts, keywords, comment):
    """a JD39 master under our name, clean edges, dark fills as the accent"""
    m = fn()
    retarget(m, file, nu, names, prompts, keywords, comment)
    accent_fills(m)
    cats = [u for u in m.users if u[0] == "msvShapeCategories"]
    if cats:
        cat(m, "Control")
    return m


def check_box():
    return from_jd39(wfc.checkbox, "check_box", "Windows check box",
                     T("Kontrollkästchen", "Check box", "Casilla", "Casella di controllo", "Case à cocher"),
                     T("Ein Kontrollkästchen mit Beschriftung wie in Windows; den Zustand wählen Sie im Kontextmenü.",
                       "A check box with its label as in Windows; choose the state from the shortcut menu.",
                       "Una casilla con su etiqueta como en Windows; elija el estado en el menú contextual.",
                       "Una casella di controllo con etichetta come in Windows; scegli lo stato dal menu di scelta rapida.",
                       "Une case à cocher avec son libellé comme sous Windows ; choisissez l'état dans le menu contextuel."),
                     T("Kontrollkästchen, Häkchen, ankreuzen, Checkbox, Windows", "check box, checkbox, tick, Windows", "casilla, marcar, Windows",
                       "casella di controllo, spunta, Windows", "case à cocher, cocher, Windows"),
                     "Kontrollkästchen: JD39s Kontrollkästchen (wf_controls.checkbox, Kasten 16 px, Zustand im Kontextmenü) mit\n"
                     "klaren Kanten.  Visio: „Kontrollkästchen“.")


def option_button():
    return from_jd39(wfc2.radio_single, "option_button", "Windows option button",
                     T("Optionsfeld", "Option button", "Botón de opción", "Pulsante di opzione", "Case d'option"),
                     T("Ein Optionsfeld mit Beschriftung wie in Windows, gewählt oder nicht (Kontextmenü).",
                       "An option button with its label as in Windows, chosen or not (shortcut menu).",
                       "Un botón de opción con su etiqueta como en Windows, elegido o no (menú contextual).",
                       "Un pulsante di opzione con etichetta come in Windows, scelto o no (menu di scelta rapida).",
                       "Une case d'option avec son libellé comme sous Windows, choisie ou non (menu contextuel)."),
                     T("Optionsfeld, Radiobutton, Auswahl, Option, Windows", "option button, radio button, choice, Windows", "botón de opción, radio, Windows",
                       "pulsante di opzione, radio, Windows", "case d'option, bouton radio, Windows"),
                     "Optionsfeld: JD39s Optionsfeld (wf_controls2.radio_single) mit klaren Kanten, der Punkt in der Akzentfarbe.\n"
                     "Visio: „Optionsfeld“.")


def text_box():
    m = from_jd39(wfc.text_field, "text_box", "Windows text box",
                  T("Textfeld", "Text box", "Cuadro de texto", "Casella di testo", "Zone de texte"),
                  T("Ein Eingabefeld wie in Windows; Zustand (normal, Fokus, deaktiviert) und Platzhalter im Kontextmenü.",
                    "An input box as in Windows; state (normal, focus, disabled) and placeholder in the shortcut menu.",
                    "Un cuadro de entrada como en Windows; estado (normal, foco, desactivado) y marcador en el menú contextual.",
                    "Una casella di immissione come in Windows; stato (normale, focus, disattivato) e segnaposto nel menu di scelta rapida.",
                    "Une zone de saisie comme sous Windows ; état (normal, focus, désactivé) et espace réservé dans le menu contextuel."),
                  T("Textfeld, Eingabefeld, Eingabe, Feld, Windows", "text box, input box, entry, field, Windows", "cuadro de texto, entrada, Windows",
                    "casella di testo, immissione, Windows", "zone de texte, saisie, Windows"),
                  "Textfeld: JD39s Textfeld (wf_controls.text_field) 200 x 24 px mit klaren Kanten, mit Fokus Rand in der\n"
                  "Akzentfarbe.  Visio: „Textfeld“.")
    m.cell("Width", *px(200))
    m.cell("Height", *px(24))
    m.cell("LineColor", f"IF(User.F=1,{ACC},IF(User.F=2,{rgb(SOFT)},{rgb(EDGE)}))")
    m.cell("LineWeight", "IF(User.F=1,1.5 pt,0.75 pt)")
    m.cell("QuickStyleFillColor", "100")
    m.cell("TxtPinX", P(6))
    m.cell("TxtWidth", minus("Width", P(12)))
    return m


def drop_down():
    m = from_jd39(wfc.combo_box, "drop_down", "Windows drop-down",
                  T("Dropdown", "Drop-down", "Lista desplegable", "Elenco a discesa", "Liste déroulante"),
                  T("Ein Kombinationsfeld wie in Windows mit Pfeil; aufgeklappt zeigt es seine Einträge (Kontextmenü).",
                    "A combo box as in Windows with its arrow; opened, it shows its entries (shortcut menu).",
                    "Un cuadro combinado como en Windows con flecha; abierto muestra sus entradas (menú contextual).",
                    "Una casella combinata come in Windows con freccia; aperta mostra le voci (menu di scelta rapida).",
                    "Une zone de liste déroulante comme sous Windows avec sa flèche ; ouverte, elle montre ses entrées (menu contextuel)."),
                  T("Dropdown, Kombinationsfeld, Auswahlliste, Liste, Windows", "drop-down, combo box, select, list, Windows",
                    "lista desplegable, cuadro combinado, Windows", "elenco a discesa, casella combinata, Windows",
                    "liste déroulante, zone de liste, Windows"),
                  "Dropdown: JD39s Kombinationsfeld (wf_controls.combo_box) 200 x 24 px mit klaren Kanten.  Visio: „Dropdown“.")
    m.cell("Width", *px(200))
    m.cell("Height", *px(24))
    m.cell("LineColor", EDGE)
    return m


ITEMS = [T(f"Eintrag {k}", f"Item {k}", f"Elemento {k}", f"Voce {k}", f"Élément {k}") for k in range(1, 11)]


def list_box():
    m = WM("list_box", "List box", T("Listenfeld", "List box", "Cuadro de lista", "Casella di riepilogo", "Zone de liste"),
           T("Ein Listenfeld mit Einträgen, einer gewählt. Anzahl und Wahl in den Shape-Daten und im Kontextmenü.",
             "A list box with items, one of them selected. Count and selection in the shape data and the shortcut menu.",
             "Un cuadro de lista con elementos, uno seleccionado. Número y selección en los datos de forma y el menú contextual.",
             "Una casella di riepilogo con voci, una selezionata. Numero e selezione nei dati forma e nel menu di scelta rapida.",
             "Une zone de liste avec des éléments, l'un sélectionné. Nombre et sélection dans les données de forme et le menu contextuel."),
           T("Listenfeld, Liste, Auswahl, Einträge, Windows", "list box, list, selection, items, Windows", "cuadro de lista, lista, selección, Windows",
             "casella di riepilogo, elenco, selezione, Windows", "zone de liste, liste, sélection, Windows"),
           "Listenfeld 160 px breit: 2 bis 10 Einträge zu 20 px untereinander (Teile, wächst nach unten), der gewählte in der\n"
           "Akzentfarbe mit weißer Schrift (0: keiner).  Mechanik wie JD39 (wf_controls.bar).  Visio: „Listenfeld“.", 160, None)
    face_look(m, fill=WHITE, line=EDGE)

    def draw(p, k, act, hide):
        p.look(fill=WHITE, noline=True)
        p.cell("FillForegnd", f"IF({act},{ACC},{rgb(WHITE)})")
        p.cell("FillBkgnd", "FillForegnd")
        p.cell("QuickStyleFillColor", "100")
        p.char_rows = [{"Color": f"IF({act},{rgb(WHITE)},{rgb(INK)})", "Size": "8 pt", "Style": "0"}]
        p.text_box(P(6), "Height*0.5", minus("Width", P(8)), "Height", locx="0", halign=0)
        p.geom(rect(P(2), "0", minus("Width", P(2)), "Height", line=False, noshow=hide_or_act(hide, f"NOT({act})"), comment="die Auswahl"))

    wfc.bar(m, vertical=True, nmin=2, nmax=10, ndef=5, adef=2, size=20, labels=ITEMS, draw=draw, extra=(2, 2), amin=0,
            active_menu=T("Gewählter Eintrag", "Selected item", "Elemento seleccionado", "Voce selezionata", "Élément sélectionné"),
            active_prompt=T("Nummer des gewählten Eintrags (0: keiner)", "Number of the selected item (0: none)",
                            "Número del elemento seleccionado (0: ninguno)", "Numero della voce selezionata (0: nessuna)",
                            "Numéro de l'élément sélectionné (0 : aucun)"))
    m.geom(rect("0", "0", "Width", "Height"))
    four_points(m)
    cat(m, "Control")
    return m


def slider():
    m = WM("slider", "Track bar", T("Schieberegler", "Track bar", "Barra de seguimiento", "Barra di scorrimento", "Barre de suivi"),
           T("Ein Schieberegler wie in Windows mit Wert von 0 bis 100; ziehen Sie den gelben Steuerpunkt oder ändern Sie den Wert in den Shape-Daten.",
             "A track bar as in Windows with a value from 0 to 100; drag the yellow control handle or change the value in the shape data.",
             "Una barra de seguimiento como en Windows con valor de 0 a 100; arrastre el controlador amarillo o cambie el valor en los datos de forma.",
             "Una barra di scorrimento come in Windows con valore da 0 a 100; trascina la maniglia gialla o modifica il valore nei dati forma.",
             "Une barre de suivi comme sous Windows avec une valeur de 0 à 100 ; faites glisser la poignée jaune ou modifiez la valeur dans les données de forme."),
           T("Schieberegler, Regler, Slider, Wert, Windows", "track bar, slider, value, adjust, Windows", "barra de seguimiento, control deslizante, Windows",
             "barra di scorrimento, cursore, Windows", "barre de suivi, curseur, Windows"),
           "Schieberegler 200 x 28 px: vertiefte Rille, Skalenstriche darunter, Regler 10 x 20 px in der Akzentfarbe beim Wert\n"
           "(Prop.Value, Steuerpunkt wie JD39: wf_controls2.value_handle).  Visio: „Schieberegler“.", 200, 28)
    prop_num(m, "Value", T("Wert", "Value", "Valor", "Valore", "Valeur"), T("Wert von 0 bis 100", "Value from 0 to 100", "Valor de 0 a 100",
                                                                          "Valore da 0 a 100", "Valeur de 0 à 100"), 40)
    m.user("X", "User.P*8+(Width-User.P*16)*MIN(MAX(Prop.Value,0),100)/100", comment="die Mitte des Reglers")
    face_look(m, fill=PALE, line=EDGE)
    m.cell("DisplayMode", "1")
    cy = minus("Height", P(10))
    m.geom(rect(P(8), minus(cy, P(2)), minus("Width", P(8)), plus(cy, P(2)), comment="die Rille"))
    m.geom(strokes([(f"User.P*8+(Width-User.P*16)*{k / 10:g}", P(1), f"User.P*8+(Width-User.P*16)*{k / 10:g}", P(4)) for k in range(11)],
                   comment="die Skalenstriche"))
    wfc2.value_handle(m, "Value", "Value", P(8), minus("Width", P(16)), cy,
                      T("Wert einstellen", "Set the value", "Ajustar el valor", "Imposta il valore", "Régler la valeur"))
    four_points(m)
    cat(m, "Control")
    k = WPart("Thumb")
    accent_look(k)
    k.geom(rect(minus("Sheet.1!User.X", P(5)), minus(cy, P(10)), plus("Sheet.1!User.X", P(5)), plus(cy, P(10))))
    m.part(k)
    return m


def progress():
    m = WM("progress", "Windows progress bar", T("Statusanzeige", "Progress bar", "Barra de progreso", "Barra di avanzamento", "Barre de progression"),
           T("Ein Fortschrittsbalken wie in Windows; ziehen Sie den gelben Steuerpunkt oder ändern Sie den Prozentwert in den Shape-Daten.",
             "A progress bar as in Windows; drag the yellow control handle or change the percentage in the shape data.",
             "Una barra de progreso como en Windows; arrastre el controlador amarillo o cambie el porcentaje en los datos de forma.",
             "Una barra di avanzamento come in Windows; trascina la maniglia gialla o modifica la percentuale nei dati forma.",
             "Une barre de progression comme sous Windows ; faites glisser la poignée jaune ou modifiez le pourcentage dans les données de forme."),
           T("Statusanzeige, Fortschritt, Fortschrittsbalken, Laden, Windows", "progress bar, progress, loading, percent, Windows",
             "barra de progreso, progreso, Windows", "barra di avanzamento, avanzamento, Windows", "barre de progression, progression, Windows"),
           "Statusanzeige 200 x 18 px: Rahmen, gefüllter Teil in der Akzentfarbe bis Prop.Percent (Steuerpunkt wie JD39).\n"
           "Visio: „Statusanzeige“.", 200, 18)
    prop_num(m, "Percent", T("Prozent", "Percent", "Porcentaje", "Percentuale", "Pourcentage"),
             T("Fortschritt von 0 bis 100", "Progress from 0 to 100", "Progreso de 0 a 100", "Avanzamento da 0 a 100", "Progression de 0 à 100"), 60)
    m.user("X", "User.P*2+(Width-User.P*4)*MIN(MAX(Prop.Percent,0),100)/100", comment="das Ende des gefüllten Teils")
    face_look(m, fill=PALE, line=EDGE)
    m.cell("DisplayMode", "1")
    m.geom(rect("0", "0", "Width", "Height"))
    wfc2.value_handle(m, "Percent", "Percent", P(2), minus("Width", P(4)), "Height*0.5",
                      T("Fortschritt einstellen", "Set the progress", "Ajustar el progreso", "Imposta l'avanzamento", "Régler la progression"))
    four_points(m)
    cat(m, "Control")
    f = WPart("Bar")
    accent_look(f, line=False)
    f.geom(rect(P(2), P(2), "MAX(Sheet.1!User.X,User.P*2.5)", minus("Height", P(2)), line=False))
    m.part(f)
    return m


def link_label():
    m = from_jd39(wfc.text_link, "link_label", "Link label", T("Link", "Link", "Vínculo", "Collegamento", "Lien"),
                  T("Ein Link in einem Dialog: unterstrichener Text in der Akzentfarbe.", "A link in a dialog: underlined text in the accent colour.",
                    "Un vínculo en un diálogo: texto subrayado en el color de acento.", "Un collegamento in una finestra di dialogo: testo sottolineato nel colore d'accento.",
                    "Un lien dans une boîte de dialogue : texte souligné dans la couleur d'accent."),
                  T("Link, Hyperlink, Verknüpfung, unterstrichen, Windows", "link, hyperlink, link label, underlined, Windows",
                    "vínculo, hipervínculo, subrayado, Windows", "collegamento, link, sottolineato, Windows", "lien, hyperlien, souligné, Windows"),
                  "Link: JD39s Textlink (wf_controls.text_link, 120 x 20 px, unterstrichen) mit der Schrift in der Akzentfarbe\n"
                  "(Variantenfarbe des Designs).  Visio: „Link“.")
    m.char_rows = [{"Color": ACC, "Size": "8 pt", "Style": "4"}]
    m.cell("QuickStyleFillColor", "100")
    return m


SEL_L = T("Gewählt", "Selected", "Seleccionado", "Selezionato", "Sélectionné")


def list_box_item():
    m = WM("list_box_item", "List box item", T("Listenfeldeintrag", "List box item", "Elemento de cuadro de lista", "Voce di casella di riepilogo",
                                               "Élément de zone de liste"),
           T("Eine einzelne Zeile eines Listenfelds; gewählt (in der Akzentfarbe) oder nicht schalten Sie im Kontextmenü.",
             "A single row of a list box; switch it selected (in the accent colour) or not from the shortcut menu.",
             "Una sola fila de un cuadro de lista; márquela como seleccionada (en el color de acento) o no en el menú contextual.",
             "Una singola riga di una casella di riepilogo; selezionala (nel colore d'accento) o no dal menu di scelta rapida.",
             "Une seule ligne d'une zone de liste ; sélectionnez-la (dans la couleur d'accent) ou non dans le menu contextuel."),
           T("Listenfeldeintrag, Listeneintrag, Zeile, Eintrag, Auswahl, Windows", "list box item, list item, row, entry, selection, Windows",
             "elemento de lista, fila, entrada, selección, Windows", "voce di elenco, riga, selezione, Windows", "élément de liste, ligne, sélection, Windows"),
           "Listenfeldeintrag 160 x 20 px: eine Zeile wie im Listenfeld, ohne Rand; gewählt (Prop.Selected, Kontextmenü) in\n"
           "der Akzentfarbe mit weißer Schrift, sonst weiß.  Visio: „Listenfeldelement“.", 160, 20,
           text=T("Eintrag", "Item", "Elemento", "Voce", "Élément"))
    prop_bool(m, "Selected", SEL_L, T("Ob der Eintrag gewählt ist", "Whether the item is selected", "Si el elemento está seleccionado",
                                      "Se la voce è selezionata", "Si l'élément est sélectionné"))
    act_toggle(m, "Selected", "Selected", SEL_L)
    face_look(m, fill=WHITE, noline=True)
    m.cell("FillForegnd", f"IF(Prop.Selected,{ACC},{rgb(WHITE)})")
    m.cell("FillBkgnd", "FillForegnd")
    m.cell("QuickStyleFillColor", "100")
    m.char_rows = [{"Color": f"IF(Prop.Selected,{rgb(WHITE)},{rgb(INK)})", "Size": "8 pt", "Style": "0"}]
    m.geom(rect("0", "0", "Width", "Height", line=False))
    m.text_box(P(6), "Height*0.5", minus("Width", P(8)), "Height", locx="0", halign=0)
    four_points(m)
    cat(m, "Control")
    return m


def spin_box():
    m = WM("spin_box", "Spin box", T("Drehfeld", "Spin box", "Cuadro de número con flechas", "Casella numerica con frecce", "Zone numérique à flèches"),
           T("Ein Zahlenfeld mit zwei kleinen Pfeilknöpfen wie in Windows; der Wert steht in den Shape-Daten, Plus und Minus im Kontextmenü.",
             "A number box with two small arrow buttons as in Windows; the value is in the shape data, plus and minus in the shortcut menu.",
             "Un cuadro numérico con dos pequeños botones de flecha como en Windows; el valor está en los datos de forma, más y menos en el menú contextual.",
             "Una casella numerica con due piccoli pulsanti freccia come in Windows; il valore è nei dati forma, più e meno nel menu di scelta rapida.",
             "Une zone numérique avec deux petits boutons fléchés comme sous Windows ; la valeur est dans les données de forme, plus et moins dans le menu contextuel."),
           T("Drehfeld, Zahlenfeld, Zahl, Pfeile, Wert, Spin, Windows", "spin box, up-down control, number, arrows, value, Windows",
             "cuadro de número, flechas, valor, Windows", "casella numerica, frecce, valore, Windows", "zone numérique, flèches, valeur, Windows"),
           "Drehfeld 80 x 24 px: weißes Feld mit dem Wert (Prop.Value als Textfeld), rechts zwei Pfeilknöpfe übereinander\n"
           "(Teile Buttons und Arrows); Plus 1 und Minus 1 im Kontextmenü wie JD39 (wf_controls2.number_input).\n"
           "Visio: „Wartekreisel“ (das Drehfeld, nicht der Ladekreis).", 80, 24, text={l: "{fld 0}" for l in LANGS})
    prop_num(m, "Value", T("Wert", "Value", "Valor", "Valore", "Valeur"), T("Die angezeigte Zahl", "The number shown", "El número mostrado",
                                                                          "Il numero mostrato", "Le nombre affiché"), 10)
    m.field("Prop.Value", fmt='"0"', typ=2)
    for row, d, menu in (("Plus", "+1", T("Plus 1", "Plus 1", "Más 1", "Più 1", "Plus 1")), ("Minus", "-1", T("Minus 1", "Minus 1", "Menos 1", "Meno 1", "Moins 1"))):
        m.action(f"{row}:  Action = SETF(GETREF(Prop.Value),Prop.Value{d})\n" + cells5("Menu", menu, " " * (len(row) + 3)))
    face_look(m, fill=WHITE, line=EDGE)
    m.cell("DisplayMode", "1")
    m.geom(rect("0", "0", "Width", "Height"))
    m.text_box(P(6), "Height*0.5", minus("Width", P(26)), "Height", locx="0", halign=0)
    four_points(m)
    cat(m, "Control")
    b = WPart("Buttons", comment="die beiden Pfeilknöpfe (grau)")
    face_look(b, fill=BUTTON, line=EDGE)
    b.geom(rect(minus("Width", P(17)), "Height*0.5", minus("Width", P(1)), minus("Height", P(1)), comment="oben"))
    b.geom(rect(minus("Width", P(17)), P(1), minus("Width", P(1)), "Height*0.5", comment="unten"))
    m.part(b)
    a = WPart("Arrows", comment="die Pfeile (dunkel)")
    face_look(a, fill=INK, noline=True)
    cx = minus("Width", P(9))
    for cy, s, cm in (("Height*0.75", 1, "nach oben"), ("Height*0.25", -1, "nach unten")):
        a.geom(tri([(minus(cx, P(3)), minus(cy, P(1.5 * s))), (plus(cx, P(3)), minus(cy, P(1.5 * s))), (cx, plus(cy, P(1.5 * s)))], comment=cm))
    m.part(a)
    return m


ROW_L = T("Zeile", "Row", "Fila", "Riga", "Ligne")


def tree_view():
    m = WM("tree_view", "Tree view", T("Strukturansicht", "Tree view", "Vista de árbol", "Visualizzazione ad albero", "Arborescence"),
           T("Eine Baumansicht wie in Windows mit Linien und Plus-/Minus-Kästchen, ein Eintrag gewählt. Anzahl, Ebenen und zugeklappte Knoten in den Shape-Daten und im Kontextmenü.",
             "A tree view as in Windows with lines and plus/minus boxes, one item selected. Count, levels and collapsed nodes are in the shape data and the shortcut menu.",
             "Una vista de árbol como en Windows con líneas y casillas de más y menos, un elemento seleccionado. Número, niveles y nodos contraídos en los datos de forma y el menú contextual.",
             "Una visualizzazione ad albero come in Windows con linee e caselle più/meno, una voce selezionata. Numero, livelli e nodi compressi nei dati forma e nel menu di scelta rapida.",
             "Une arborescence comme sous Windows avec lignes et cases plus/moins, un élément sélectionné. Nombre, niveaux et nœuds réduits dans les données de forme et le menu contextuel."),
           T("Strukturansicht, Baum, Baumansicht, Ordner, Hierarchie, Explorer, Windows", "tree view, tree, folders, hierarchy, explorer, Windows",
             "vista de árbol, árbol, carpetas, jerarquía, Windows", "albero, cartelle, gerarchia, Windows", "arborescence, arbre, dossiers, hiérarchie, Windows"),
           "Strukturansicht 200 px breit: 2 bis 8 Zeilen zu 20 px (Teile Item1 bis Item8, wächst nach unten), je mit Ebene 0\n"
           "bis 3 (Prop.L1 bis L8, 16 px Einzug).  Linien wie in Windows: jede Zeile zeichnet die senkrechten Linien ihrer\n"
           "Vorfahren, die noch Geschwister unter ihr haben, ihren eigenen Ast und den Stich zum Text.  Ein Kästchen (Teile\n"
           "Box1 bis Box8) mit Minus, wenn die nächste Zeile tiefer liegt, mit Plus, wenn die Zeile zugeklappt ist (Prop.C1\n"
           "bis C8, Kontextmenü); die gewählte Zeile (Prop.Active, 0: keine) vom Text bis zum rechten Rand in der Akzentfarbe\n"
           "(so bleibt der Text bei jeder Schriftbreite darauf).  Mechanik wie JD39 (wf_controls2.tree_list).\n"
           "Visio: „Strukturste…“ (die Baumansicht).", 200, None)
    level_l = T("Ebene", "Level", "Nivel", "Livello", "Niveau")
    closed_l = T("Zugeklappt", "Collapsed", "Contraído", "Compresso", "Réduit")
    for k in range(1, 9):
        prop_num(m, f"L{k}", {l: f"{level_l[l]} {k}" for l in LANGS},
                 T(f"Einrückung der Zeile {k} (0 bis 3)", f"Indent of row {k} (0 to 3)", f"Sangría de la fila {k} (0 a 3)",
                   f"Rientro della riga {k} (da 0 a 3)", f"Retrait de la ligne {k} (0 à 3)"), wfc2.LEVELS[k - 1], invisible=f"User.N<{k}")
    for k in range(1, 9):
        prop_bool(m, f"C{k}", {l: f"{closed_l[l]} {k}" for l in LANGS},
                  T(f"Ob Zeile {k} ein zugeklappter Knoten ist (Plus)", f"Whether row {k} is a collapsed node (plus)",
                    f"Si la fila {k} es un nodo contraído (más)", f"Se la riga {k} è un nodo compresso (più)",
                    f"Si la ligne {k} est un nœud réduit (plus)"), "TRUE" if k in (5, 7, 8) else "FALSE", invisible=f"User.N<{k}")
    for k in range(1, 9):
        m.user(f"V{k}", f"IF(User.N<{k},-1,MIN(MAX(ROUND(Prop.L{k},0),0),3))", comment=f"die Ebene der Zeile {k} (-1: nicht sichtbar)")
    for k in range(1, 9):
        m.user(f"E{k}", f"User.V{k + 1}>User.V{k}" if k < 8 else "FALSE", comment=f"Zeile {k} ist aufgeklappt (die nächste liegt tiefer)")
    for k in range(1, 9):
        m.user(f"B{k}", f"AND(User.V{k}>=0,OR(User.E{k},Prop.C{k}))", comment=f"Zeile {k} hat ein Kästchen")
    face_look(m, fill=WHITE, line=EDGE)

    def x_of(level):
        return f"User.P*(9+16*{level})"

    def draw(p, k, act, hide):
        V = f"Sheet.1!User.V{k}"
        face_look(p, fill=WHITE, line=MID)
        p.cell("FillForegnd", f"IF({act},{ACC},{rgb(WHITE)})")
        p.cell("FillBkgnd", "FillForegnd")
        p.cell("QuickStyleFillColor", "100")
        p.char_rows = [{"Color": f"IF({act},{rgb(WHITE)},{rgb(INK)})", "Size": "8 pt", "Style": "0"}]
        # C0..C3: a later row of level m follows before a row above m (the line of level m goes on below this row)
        for lev in range(4):
            terms = []
            for j in range(k + 1, 9):
                conds = [f"Sheet.1!User.V{j}={lev}"] + [f"Sheet.1!User.V{i}>{lev}" for i in range(k + 1, j)]
                terms.append(conds[0] if len(conds) == 1 else f"AND({','.join(conds)})")
            p.user(f"C{lev}", "FALSE" if not terms else (terms[0] if len(terms) == 1 else f"OR({','.join(terms)})"),
                   comment=f"die Linie der Ebene {lev} geht unter dieser Zeile weiter")
        p.user("CV", f"IF({V}=0,User.C0,IF({V}=1,User.C1,IF({V}=2,User.C2,User.C3)))", comment="der eigene Ast geht weiter")
        xv = x_of(V)
        x0 = f"User.P*(24+16*{V})"
        p.geom(rect(minus(x0, P(2)), P(1), minus("Width", P(2)), minus("Height", P(1)), line=False,
                    noshow=hide_or(hide, f"NOT({act})"), comment="die Auswahl vom Text bis zum rechten Rand"))
        for lev in range(3):
            p.geom(strokes([(P(9 + 16 * lev), "0", P(9 + 16 * lev), "Height")], noshow=hide_or(hide, f"NOT(AND({V}>{lev},User.C{lev}))"),
                           comment=f"die Linie der Ebene {lev} (ein Vorfahr hat noch Geschwister)"))
        if k > 1:
            p.geom(strokes([(xv, "Height", xv, "Height*0.5")], noshow=hide, comment="der Ast von oben"))
        p.geom(strokes([(xv, "Height*0.5", xv, "0")], noshow=hide_or(hide, "NOT(User.CV)"), comment="der Ast nach unten"))
        p.geom(strokes([(xv, "Height*0.5", plus(xv, P(10)), "Height*0.5")], noshow=hide, comment="der Stich zum Text"))
        p.text_box(x0, "Height*0.5", f"Width-User.P*(28+16*{V})", "Height", locx="0", halign=0)

    wfc.bar(m, vertical=True, nmin=2, nmax=8, ndef=8, adef=3, size=20, labels=wfc2.TREE, draw=draw, extra=(2, 2), amin=0,
            active_menu=T("Gewählte Zeile", "Selected row", "Fila seleccionada", "Riga selezionata", "Ligne sélectionnée"),
            active_prompt=T("Nummer der gewählten Zeile (0: keine)", "Number of the selected row (0: none)", "Número de la fila seleccionada (0: ninguna)",
                            "Numero della riga selezionata (0: nessuna)", "Numéro de la ligne sélectionnée (0 : aucune)"))
    s = "Closed:  Action = 0\n         BeginGroup = TRUE\n" + cells5("Menu", T("Zugeklappte Knoten", "Collapsed nodes", "Nodos contraídos",
                                                                            "Nodi compressi", "Nœuds réduits"), " " * 9)
    for k in range(1, 9):
        r = f"Closed{k}"
        pad = " " * (len(r) + 3)
        s += f"{r}:  Action = SETF(GETREF(Prop.C{k}),NOT(Prop.C{k}))\n"
        s += f"{pad}Checked = Prop.C{k}; FlyoutChild = TRUE\n{pad}Disabled = OR(User.N<{k},User.E{k})\n"
        s += cells5("Menu", {l: f"{ROW_L[l]} {k}" for l in LANGS}, pad)
    m.action(s)
    m.geom(rect("0", "0", "Width", "Height"))
    four_points(m)
    cat(m, "Control")
    for k in range(1, 9):
        b = WPart(f"Box{k}", comment=f"das Kästchen der Zeile {k}: Minus, wenn aufgeklappt, sonst Plus")
        b.place("Sheet.1!Width*0.5", f"Sheet.1!Height-Sheet.1!User.E0-Sheet.1!User.S1*(MIN({k},Sheet.1!User.N)-0.5)", "Sheet.1!Width",
                "Sheet.1!User.S1")
        face_look(b, fill=WHITE, line=LINE)
        xv = x_of(f"Sheet.1!User.V{k}")
        off = f"NOT(Sheet.1!User.B{k})"
        b.geom(rect(minus(xv, P(4)), minus("Height*0.5", P(4)), plus(xv, P(4)), plus("Height*0.5", P(4)), noshow=off, comment="das Kästchen"))
        b.geom(strokes([(minus(xv, P(2)), "Height*0.5", plus(xv, P(2)), "Height*0.5")], noshow=off, comment="Minus"))
        b.geom(strokes([(xv, minus("Height*0.5", P(2)), xv, plus("Height*0.5", P(2)))], noshow=f"OR({off},Sheet.1!User.E{k})",
                       comment="Plus: der senkrechte Strich"))
        m.part(b)
    return m


NODE3 = [T("Aufgeklappt", "Expanded", "Expandido", "Espanso", "Développé"), T("Zugeklappt", "Collapsed", "Contraído", "Compresso", "Réduit"),
         T("Ohne Unterknoten", "No child nodes", "Sin nodos secundarios", "Senza nodi figli", "Sans nœuds enfants")]
NODE_L = T("Knoten", "Node", "Nodo", "Nodo", "Nœud")


def tree_node():
    m = WM("tree_node", "Tree node", T("Strukturknoten", "Tree node", "Nodo de árbol", "Nodo dell'albero", "Nœud d'arborescence"),
           T("Ein einzelner Knoten einer Baumansicht mit Plus-/Minus-Kästchen, Platz für ein Symbol und Text; aufgeklappt, zugeklappt und gewählt im Kontextmenü.",
             "A single node of a tree view with a plus/minus box, a place for an icon and text; expanded, collapsed and selected in the shortcut menu.",
             "Un solo nodo de una vista de árbol con casilla de más y menos, espacio para un icono y texto; expandido, contraído y seleccionado en el menú contextual.",
             "Un singolo nodo di un albero con casella più/meno, spazio per un'icona e testo; espanso, compresso e selezionato nel menu di scelta rapida.",
             "Un seul nœud d'une arborescence avec case plus/moins, place pour une icône et texte ; développé, réduit et sélectionné dans le menu contextuel."),
           T("Strukturknoten, Knoten, Baum, Ordner, aufklappen, Windows", "tree node, node, tree, folder, expand, Windows",
             "nodo de árbol, nodo, árbol, carpeta, expandir, Windows", "nodo, albero, cartella, espandere, Windows",
             "nœud, arborescence, dossier, développer, Windows"),
           "Strukturknoten 160 x 20 px: Kästchen 8 px mit Minus oder Plus (Teil Box; ohne bei „Ohne Unterknoten“), ein Stich zum\n"
           "Symbolplatz 16 x 16 px (Teil Icon, blass zum Belegen mit einem Symbol), dann der Text; gewählt vom Text bis zum rechten Rand in\n"
           "der Akzentfarbe.  Prop.Node und Prop.Selected, Kontextmenü.  Visio: „Strukturste…“ (der Knoten).", 160, 20,
           text=T("Ordner", "Folder", "Carpeta", "Cartella", "Dossier"))
    m.user("S", "MAX(0,LOOKUP(Prop.Node,Prop.Node.Format))", comment="0 aufgeklappt (Minus), 1 zugeklappt (Plus), 2 ohne Unterknoten")
    prop_list(m, "Node", NODE_L, T("Aufgeklappt, zugeklappt oder ohne Unterknoten", "Expanded, collapsed or without child nodes",
                                   "Expandido, contraído o sin nodos secundarios", "Espanso, compresso o senza nodi figli",
                                   "Développé, réduit ou sans nœuds enfants"), NODE3, 0)
    prop_bool(m, "Selected", SEL_L, T("Ob der Knoten gewählt ist", "Whether the node is selected", "Si el nodo está seleccionado",
                                      "Se il nodo è selezionato", "Si le nœud est sélectionné"))
    act_list(m, "Node", "Node", NODE_L, NODE3, "User.S")
    act_toggle(m, "Selected", "Selected", SEL_L, begin_group=True)
    face_look(m, fill=WHITE, line=MID)
    m.cell("FillForegnd", ACCENT)
    m.cell("FillBkgnd", "FillForegnd")
    m.cell("QuickStyleFillColor", "100")
    m.char_rows = [{"Color": f"IF(Prop.Selected,{rgb(WHITE)},{rgb(INK)})", "Size": "8 pt", "Style": "0"}]
    m.cell("DisplayMode", "1")
    m.geom(rect("0", "0", "Width", "Height", fill=False, line=False, comment="der Kasten (unsichtbar)"))
    m.geom(rect(P(40), P(1), minus("Width", P(2)), minus("Height", P(1)), line=False, noshow="NOT(Prop.Selected)",
                comment="die Auswahl vom Text bis zum rechten Rand (Akzentfarbe)"))
    m.geom(strokes([(P(9), "Height*0.5", P(22), "Height*0.5")], comment="der Stich zum Symbol"))
    m.text_box(P(42), "Height*0.5", minus("Width", P(44)), "Height", locx="0", halign=0)
    four_points(m)
    cat(m, "Control")
    b = WPart("Box", comment="das Kästchen: Minus (aufgeklappt) oder Plus (zugeklappt)")
    face_look(b, fill=WHITE, line=LINE)
    b.geom(rect(P(5), minus("Height*0.5", P(4)), P(13), plus("Height*0.5", P(4)), noshow="Sheet.1!User.S=2", comment="das Kästchen"))
    b.geom(strokes([(P(7), "Height*0.5", P(11), "Height*0.5")], noshow="Sheet.1!User.S=2", comment="Minus"))
    b.geom(strokes([(P(9), minus("Height*0.5", P(2)), P(9), plus("Height*0.5", P(2)))], noshow="Sheet.1!User.S<>1", comment="Plus: der senkrechte Strich"))
    m.part(b)
    i = WPart("Icon", comment="der Symbolplatz")
    face_look(i, fill=PALE, line=MID)
    i.geom(rect(P(22), minus("Height*0.5", P(8)), P(38), plus("Height*0.5", P(8))))
    m.part(i)
    return m


MONTH = T("Dezember 2026", "December 2026", "diciembre de 2026", "dicembre 2026", "décembre 2026")
# six weeks from Monday, 30 November 2026 to Sunday, 10 January 2027; the days of the other months in grey ({cp 1})
CAL_ROWS = [[30] + list(range(1, 7))] + [list(range(s, s + 7)) for s in (7, 14, 21)] + [[28, 29, 30, 31, 1, 2, 3], list(range(4, 11))]


def cal_days():
    rows = ["\t".join(str(d) for d in r) for r in CAL_ROWS]
    # (Visio-Gegenprobe) one Character row per run in the order of the text: Visio 16 gives a row that two runs
    # name to one of them only (the grey of 30 and 31 moved); grey, ink, grey
    rows[0] = "{cp 0}30\t{cp 1}" + rows[0][3:]
    rows[4] = "28\t29\t30\t31\t{cp 2}1\t2\t3"
    return "\n".join(rows)


def month_calendar():
    m = WM("month_calendar", "Month calendar", T("Monatskalender", "Month calendar", "Calendario mensual", "Calendario mensile", "Calendrier mensuel"),
           T("Ein Monatskalender wie in Windows mit Monat, Pfeilen, Wochentagen und sechs Wochen; den gewählten Tag (in der Akzentfarbe) stellen Sie in den Shape-Daten ein.",
             "A month calendar as in Windows with month, arrows, weekdays and six weeks; set the selected day (in the accent colour) in the shape data.",
             "Un calendario mensual como en Windows con mes, flechas, días de la semana y seis semanas; ajuste el día seleccionado (en el color de acento) en los datos de forma.",
             "Un calendario mensile come in Windows con mese, frecce, giorni della settimana e sei settimane; imposta il giorno selezionato (nel colore d'accento) nei dati forma.",
             "Un calendrier mensuel comme sous Windows avec mois, flèches, jours de la semaine et six semaines ; réglez le jour sélectionné (dans la couleur d'accent) dans les données de forme."),
           T("Kalender, Monatskalender, Datum, Monat, Tag, Windows", "calendar, month calendar, date, month, day, Windows",
             "calendario, fecha, mes, día, Windows", "calendario, data, mese, giorno, Windows", "calendrier, date, mois, jour, Windows"),
           "Monatskalender 224 x 166 px: Kopf 30 px mit Monat und Jahr (der Text) zwischen zwei Pfeilen (Teil Arrows), die\n"
           "Wochentage (Teil Weekdays), eine Linie, sechs Wochen zu 18 px (Teil Days); Spalten 30 px als Text mit Tabulatoren\n"
           "(DefaultTabStop, wie JD39s Kalender), die Tage der Nachbarmonate grau ({cp 0} und {cp 2}).  Der gewählte Tag (Prop.Day,\n"
           "1 bis 31 im Dezember 2026) hell in der Akzentfarbe mit Rand in der Akzentfarbe (Teil Selected).\n"
           "Visio: „Kalender“.", 224, 166, text=MONTH)
    prop_num(m, "Day", T("Tag", "Day", "Día", "Giorno", "Jour"), T("Der gewählte Tag (1 bis 31)", "The selected day (1 to 31)",
                                                                  "El día seleccionado (1 a 31)", "Il giorno selezionato (da 1 a 31)",
                                                                  "Le jour sélectionné (1 à 31)"), 5)
    m.user("D", "MIN(MAX(ROUND(Prop.Day,0),1),31)", comment="der gewählte Tag; Index im Raster ab dem 30. November")
    m.user("R", "INT(User.D/7)", comment="seine Woche (Zeile 0 bis 4)")
    m.user("C", "User.D-User.R*7", comment="sein Wochentag (Spalte 0 bis 6)")
    face_look(m, fill=WHITE, line=EDGE, bold=True)
    m.cell("DisplayMode", "1")
    m.geom(rect("0", "0", "Width", "Height"))
    m.geom(strokes([(P(7), minus("Height", P(52)), minus("Width", P(7)), minus("Height", P(52)))], comment="die Linie unter den Wochentagen"))
    m.text_box("Width*0.5", minus("Height", P(15)), minus("Width", P(60)), P(30))
    four_points(m)
    cat(m, "Control")
    s = WPart("Selected", comment="der gewählte Tag")
    s.place("Sheet.1!User.P*(22+30*Sheet.1!User.C)", "Sheet.1!Height-Sheet.1!User.P*(63+18*Sheet.1!User.R)", "Sheet.1!User.P*26", "Sheet.1!User.P*16")
    face_look(s, fill=WHITE, line=WHITE)
    s.cell("FillForegnd", f"MSOTINT({ACC},75)")
    s.cell("FillBkgnd", "FillForegnd")
    s.cell("LineColor", ACC)
    s.cell("QuickStyleFillColor", "100")
    s.geom(rect("0", "0", "Width", "Height"))
    m.part(s)
    for name, text, top, rows, bold in (("Weekdays", wfc2.WEEK, 30, 1, False), ("Days", {l: cal_days() for l in LANGS}, 54, 6, False)):
        p = WPart(name, text=text)
        hh = 20 if rows == 1 else 18 * rows
        p.place("Sheet.1!Width*0.5", f"Sheet.1!Height-Sheet.1!User.P*{n(top + hh / 2)}", "Sheet.1!Width", f"Sheet.1!User.P*{hh}")
        face_look(p, nofill=True, noline=True)
        # (Visio-Gegenprobe) a second Character row only where the text marks it with {cp 1}: Visio 16 drew the
        # weekdays (no marks, two rows) huge and over each other
        p.char_rows = [{"Color": INK, "Size": "8 pt", "Style": "0"}]
        if rows > 1:
            p.char_rows = [{"Color": c, "Size": "8 pt", "Style": "0"} for c in (MID, INK, MID)]
        if rows == 1:
            p.text_box("0", "Height*0.5", "Width", "Height", locx="0", halign=0)
        else:
            p.text_box("0", "Height", "Width", "Height", locx="0", locy="TxtHeight", valign=0, halign=0)
            p.para_rows = [{"HorzAlign": "0", "SpLine": "User.P*18", "SpBefore": "0 pt", "SpAfter": "0 pt"}]
        p.cell("LeftMargin", P(15))
        p.cell("DefaultTabStop", P(30))
        p.geom(rect("0", "0", "Width", "Height", fill=False, line=False))
        m.part(p)
    a = WPart("Arrows", comment="vorheriger und nächster Monat")
    face_look(a, fill=INK, noline=True)
    cy = minus("Height", P(15))
    a.geom(tri([(P(17.5), plus(cy, P(4))), (P(17.5), minus(cy, P(4))), (P(12.5), cy)], comment="zurück"))
    a.geom(tri([(minus("Width", P(17.5)), plus(cy, P(4))), (minus("Width", P(17.5)), minus(cy, P(4))), (minus("Width", P(12.5)), cy)],
               comment="weiter"))
    m.part(a)
    return m


DIRS = [T("Rechts", "Right", "Derecha", "Destra", "Droite"), T("Links", "Left", "Izquierda", "Sinistra", "Gauche"),
        T("Unten", "Down", "Abajo", "Giù", "Bas"), T("Oben", "Up", "Arriba", "Su", "Haut")]
DIR_L = T("Richtung", "Direction", "Dirección", "Direzione", "Direction")


def chevron_button():
    m = WM("chevron_button", "Chevron button", T("Aufklappknopf", "Chevron button", "Botón de cheurón", "Pulsante chevron", "Bouton chevron"),
           T("Ein kleiner Knopf mit Doppelpfeil, der mehr zeigt oder verbirgt; die Richtung wählen Sie im Kontextmenü.",
             "A small button with a double arrow that shows or hides more; choose the direction from the shortcut menu.",
             "Un pequeño botón con doble flecha que muestra u oculta más; elija la dirección en el menú contextual.",
             "Un piccolo pulsante con doppia freccia che mostra o nasconde altro; scegli la direzione dal menu di scelta rapida.",
             "Un petit bouton à double flèche qui affiche ou masque davantage ; choisissez la direction dans le menu contextuel."),
           T("Aufklappknopf, Chevron, Doppelpfeil, aufklappen, zuklappen, mehr, Windows", "chevron, chevron button, expand, collapse, more, Windows",
             "cheurón, botón, expandir, contraer, Windows", "chevron, pulsante, espandere, comprimere, Windows",
             "chevron, bouton, développer, réduire, Windows"),
           "Aufklappknopf 20 x 20 px: graue Schaltfläche (fest) mit doppeltem Winkel (Teil Glyph): » rechts, « links,\n"
           "unten oder oben; die Richtung über Shape-Daten und Kontextmenü (Prop.Direction).  Visio: „Chevron“.", 20, 20)
    m.user("D", "MAX(0,LOOKUP(Prop.Direction,Prop.Direction.Format))", comment="0 rechts, 1 links, 2 unten, 3 oben")
    prop_list(m, "Direction", DIR_L, T("Rechts (aufklappen), links (zuklappen), unten oder oben", "Right (expand), left (collapse), down or up",
                                       "Derecha (expandir), izquierda (contraer), abajo o arriba", "Destra (espandere), sinistra (comprimere), giù o su",
                                       "Droite (développer), gauche (réduire), bas ou haut"), DIRS, 0)
    act_list(m, "Direction", "Direction", DIR_L, DIRS, "User.D")
    face_look(m, fill=BUTTON, line=EDGE)
    m.cell("DisplayMode", "1")
    m.geom(rect("0", "0", "Width", "Height"))
    four_points(m)
    cat(m, "Control")
    g = WPart("Glyph", comment="der doppelte Winkel (dunkel)")
    face_look(g, nofill=True, line=INK, weight=1.25)
    cx, cy = "Width*0.5", "Height*0.5"
    for k, d in enumerate(("right", "left", "down", "up")):
        for off in (-2.5, 2.5):
            if d in ("right", "left"):
                x, y = (plus(cx, P(off)) if off > 0 else minus(cx, P(-off))), cy
            else:
                x, y = cx, (plus(cy, P(off)) if off > 0 else minus(cy, P(-off)))
            g.geom(chevron(x, y, P(3.5), d, noshow=f"Sheet.1!User.D<>{k}"))
    m.part(g)
    return m


# ------------------------------------------------------------------------------- SH-250 menus

MENUS = [T("Datei", "File", "Archivo", "File", "Fichier"), T("Bearbeiten", "Edit", "Edición", "Modifica", "Édition"),
         T("Ansicht", "View", "Ver", "Visualizza", "Affichage"), T("Einfügen", "Insert", "Insertar", "Inserisci", "Insertion"),
         T("Format", "Format", "Formato", "Formato", "Format"), T("Extras", "Tools", "Herramientas", "Strumenti", "Outils"),
         T("Fenster", "Window", "Ventana", "Finestra", "Fenêtre"), T("Hilfe", "Help", "Ayuda", "Guida", "Aide")]
NONE_L = T("Keiner", "None", "Ninguno", "Nessuno", "Aucun")


def menu_bar(opened):
    if opened:
        file, nu, names = "menu_bar_item", "Menu bar with item", T("Menüleiste mit Eintrag", "Menu bar with item", "Barra de menús con elemento",
                                                                    "Barra dei menu con voce", "Barre de menus avec élément")
        visio = "Menüleiste mit Eintrag"
    else:
        file, nu, names = "menu_bar", "Menu bar", T("Menüleiste", "Menu bar", "Barra de menús", "Barra dei menu", "Barre de menus")
        visio = "Menüleiste"
    m = WM(file, nu, names,
           T("Eine Menüleiste wie in Windows; der gewählte Eintrag ist hervorgehoben. Anzahl und Eintrag in den Shape-Daten und im Kontextmenü.",
             "A menu bar as in Windows; the chosen item is highlighted. Count and item in the shape data and the shortcut menu.",
             "Una barra de menús como en Windows; el elemento elegido se resalta. Número y elemento en los datos de forma y el menú contextual.",
             "Una barra dei menu come in Windows; la voce scelta è evidenziata. Numero e voce nei dati forma e nel menu di scelta rapida.",
             "Une barre de menus comme sous Windows ; l'élément choisi est mis en évidence. Nombre et élément dans les données de forme et le menu contextuel."),
           T("Menüleiste, Menü, Datei, Bearbeiten, Windows", "menu bar, menu, File, Edit, Windows", "barra de menús, menú, Windows",
             "barra dei menu, menu, Windows", "barre de menus, menu, Windows"),
           f"Menüleiste: 2 bis 8 Einträge zu 84 px, 24 px hoch, Fläche grau; der gewählte (Prop.Active, 0: keiner) in der\n"
           f"Akzentfarbe.  Mechanik wie JD39 (wf_controls.bar).  Visio: „{visio}“.", None, 24)
    face_look(m)

    def draw(p, k, act, hide):
        p.look(fill=WHITE, noline=True)
        p.cell("FillForegnd", f"IF({act},{ACC},{rgb(FACE)})")
        p.cell("FillBkgnd", "FillForegnd")
        p.cell("QuickStyleFillColor", "100")
        p.char_rows = [{"Color": f"IF({act},{rgb(WHITE)},{rgb(INK)})", "Size": "8 pt", "Style": "0"}]
        p.text_box("Width*0.5", "Height*0.5", "Width", "Height", margin=2)
        p.geom(rect(P(1), P(2), minus("Width", P(1)), minus("Height", P(2)), line=False, noshow=hide_or_act(hide, f"NOT({act})"),
                    comment="die Hervorhebung"))

    wfc.bar(m, vertical=False, nmin=2, nmax=8, ndef=5, adef=2 if opened else 0, size=84, labels=MENUS, draw=draw, amin=0,
            active_menu=T("Gewählter Eintrag", "Chosen item", "Elemento elegido", "Voce scelta", "Élément choisi"),
            active_prompt=T("Nummer des gewählten Eintrags (0: keiner)", "Number of the chosen item (0: none)",
                            "Número del elemento elegido (0: ninguno)", "Numero della voce scelta (0: nessuna)", "Numéro de l'élément choisi (0 : aucun)"))
    m.geom(rect("0", "0", "Width", "Height", line=False))
    m.geom(stroke("0", "0", "Width", "0", comment="die Linie unten"))
    four_points(m)
    cat(m, "Bar")
    return m


COMMANDS = [T("Neu", "New", "Nuevo", "Nuovo", "Nouveau"), T("Öffnen …", "Open…", "Abrir…", "Apri…", "Ouvrir…"),
            T("Speichern", "Save", "Guardar", "Salva", "Enregistrer"), T("Speichern unter …", "Save as…", "Guardar como…", "Salva con nome…",
                                                                         "Enregistrer sous…"),
            T("Drucken …", "Print…", "Imprimir…", "Stampa…", "Imprimer…"), T("Seitenansicht", "Print preview", "Vista previa", "Anteprima di stampa",
                                                                         "Aperçu avant impression"),
            T("Eigenschaften", "Properties", "Propiedades", "Proprietà", "Propriétés"), T("Senden an", "Send to", "Enviar a", "Invia a", "Envoyer vers"),
            T("Schließen", "Close", "Cerrar", "Chiudi", "Fermer"), T("Beenden", "Exit", "Salir", "Esci", "Quitter")]


def dropdown_menu():
    m = WM("dropdown_menu", "Drop-down menu", T("Dropdownmenü", "Drop-down menu", "Menú desplegable", "Menu a discesa", "Menu déroulant"),
           T("Ein aufgeklapptes Menü wie in Windows; der gewählte Befehl ist hervorgehoben. Anzahl und Befehl in den Shape-Daten und im Kontextmenü.",
             "An opened menu as in Windows; the chosen command is highlighted. Count and command in the shape data and the shortcut menu.",
             "Un menú abierto como en Windows; el comando elegido se resalta. Número y comando en los datos de forma y el menú contextual.",
             "Un menu aperto come in Windows; il comando scelto è evidenziato. Numero e comando nei dati forma e nel menu di scelta rapida.",
             "Un menu ouvert comme sous Windows ; la commande choisie est mise en évidence. Nombre et commande dans les données de forme et le menu contextuel."),
           T("Dropdownmenü, Menü, Befehle, aufgeklappt, Windows", "drop-down menu, menu, commands, opened, Windows", "menú desplegable, menú, Windows",
             "menu a discesa, menu, Windows", "menu déroulant, menu, Windows"),
           "Dropdownmenü 180 px breit: 2 bis 10 Befehle zu 22 px untereinander (wächst nach unten), der gewählte\n"
           "(Prop.Active, 0: keiner) in der Akzentfarbe, Rand grau.  Mechanik wie JD39.  Visio: „Dropdownmenü“.",
           180, None)
    face_look(m, fill=WHITE, line=EDGE)

    def draw(p, k, act, hide):
        p.look(fill=WHITE, noline=True)
        p.cell("FillForegnd", f"IF({act},{ACC},{rgb(WHITE)})")
        p.cell("FillBkgnd", "FillForegnd")
        p.cell("QuickStyleFillColor", "100")
        p.char_rows = [{"Color": f"IF({act},{rgb(WHITE)},{rgb(INK)})", "Size": "8 pt", "Style": "0"}]
        p.text_box(P(28), "Height*0.5", minus("Width", P(32)), "Height", locx="0", halign=0)
        p.geom(rect(P(3), P(1), minus("Width", P(3)), minus("Height", P(1)), line=False, noshow=hide_or_act(hide, f"NOT({act})"),
                    comment="die Hervorhebung"))

    wfc.bar(m, vertical=True, nmin=2, nmax=10, ndef=6, adef=2, size=22, labels=COMMANDS, draw=draw, extra=(3, 3), amin=0,
            active_menu=T("Gewählter Befehl", "Chosen command", "Comando elegido", "Comando scelto", "Commande choisie"),
            active_prompt=T("Nummer des gewählten Befehls (0: keiner)", "Number of the chosen command (0: none)",
                            "Número del comando elegido (0: ninguno)", "Numero del comando scelto (0: nessuno)", "Numéro de la commande choisie (0 : aucune)"))
    m.geom(rect("0", "0", "Width", "Height"))
    four_points(m)
    cat(m, "Menu")
    return m


def menu_item():
    m = WM("menu_item", "Menu item", T("Menübefehl", "Menu item", "Elemento de menú", "Voce di menu", "Élément de menu"),
           T("Eine Zeile eines Menüs mit Befehl und Tastenkürzel; Häkchen, Untermenü-Pfeil, hervorgehoben und deaktiviert schalten Sie im Kontextmenü.",
             "One row of a menu with a command and its shortcut key; switch the check mark, submenu arrow, highlight and disabled from the shortcut menu.",
             "Una fila de un menú con un comando y su método abreviado; active la marca, la flecha de submenú, el resaltado y desactivado en el menú contextual.",
             "Una riga di un menu con un comando e la sua scelta rapida; attiva segno di spunta, freccia del sottomenu, evidenziazione e disattivato dal menu di scelta rapida.",
             "Une ligne d'un menu avec une commande et son raccourci ; activez la coche, la flèche de sous-menu, la mise en évidence et désactivé dans le menu contextuel."),
           T("Menübefehl, Menüeintrag, Menü, Befehl, Tastenkürzel, Untermenü, Windows", "menu item, menu command, menu, command, shortcut, submenu, Windows",
             "elemento de menú, comando, menú, método abreviado, Windows", "voce di menu, comando, menu, scelta rapida, Windows",
             "élément de menu, commande, menu, raccourci, Windows"),
           "Menübefehl 180 x 22 px wie eine Zeile des Dropdownmenüs: Text ab 28 px, rechts das Tastenkürzel (Teil Shortcut,\n"
           "eigener Text, rechtsbündig), links ein Häkchen und rechts ein Untermenü-Pfeil (Teil Glyphs; der Pfeil ersetzt das\n"
           "Kürzel); hervorgehoben in der Akzentfarbe mit weißer Schrift, deaktiviert grau.  Shape-Daten Shortcut, Check,\n"
           "Submenu, Highlight, Disabled, je eine Zeile im Kontextmenü.  Visio: „Menüelement“.", 180, 22,
           text=T("Speichern", "Save", "Guardar", "Salva", "Enregistrer"))
    toggles = [("Shortcut", T("Tastenkürzel", "Shortcut key", "Método abreviado", "Scelta rapida", "Raccourci"), "TRUE",
                T("Ob rechts ein Tastenkürzel steht", "Whether a shortcut key shows on the right", "Si se muestra un método abreviado a la derecha",
                  "Se a destra compare una scelta rapida", "Si un raccourci s'affiche à droite")),
               ("Check", T("Häkchen", "Check mark", "Marca de verificación", "Segno di spunta", "Coche"), "FALSE",
                T("Ob links ein Häkchen steht", "Whether a check mark shows on the left", "Si se muestra una marca a la izquierda",
                  "Se a sinistra compare un segno di spunta", "Si une coche s'affiche à gauche")),
               ("Submenu", T("Untermenü", "Submenu", "Submenú", "Sottomenu", "Sous-menu"), "FALSE",
                T("Ob der Befehl ein Untermenü öffnet (Pfeil rechts)", "Whether the command opens a submenu (arrow on the right)",
                  "Si el comando abre un submenú (flecha a la derecha)", "Se il comando apre un sottomenu (freccia a destra)",
                  "Si la commande ouvre un sous-menu (flèche à droite)")),
               ("Highlight", T("Hervorgehoben", "Highlighted", "Resaltado", "Evidenziato", "Mis en évidence"), "FALSE",
                T("Ob die Zeile hervorgehoben ist (Akzentfarbe)", "Whether the row is highlighted (accent colour)", "Si la fila está resaltada (color de acento)",
                  "Se la riga è evidenziata (colore d'accento)", "Si la ligne est mise en évidence (couleur d'accent)")),
               ("Disabled", T("Deaktiviert", "Disabled", "Desactivado", "Disattivato", "Désactivé"), "FALSE",
                T("Ob der Befehl grau (nicht verfügbar) ist", "Whether the command is grey (not available)", "Si el comando está en gris (no disponible)",
                  "Se il comando è grigio (non disponibile)", "Si la commande est grisée (non disponible)"))]
    for row, label_, value, prompt in toggles:
        prop_bool(m, row, label_, prompt, value)
    for row, label_, value, prompt in toggles:
        act_toggle(m, row, row, label_)
    ink = f"IF(Prop.Highlight,{rgb(WHITE)},IF(Prop.Disabled,{rgb(MID)},{rgb(INK)}))"
    face_look(m, fill=WHITE, noline=True)
    m.cell("FillForegnd", f"IF(Prop.Highlight,{ACC},{rgb(WHITE)})")
    m.cell("FillBkgnd", "FillForegnd")
    m.cell("QuickStyleFillColor", "100")
    m.char_rows = [{"Color": ink, "Size": "8 pt", "Style": "0"}]
    m.cell("DisplayMode", "1")
    m.geom(rect("0", "0", "Width", "Height", line=False))
    m.text_box(P(28), "Height*0.5", minus("Width", P(52)), "Height", locx="0", halign=0)
    four_points(m)
    cat(m, "Menu")
    s = WPart("Shortcut", text=T("Strg+S", "Ctrl+S", "Ctrl+G", "Ctrl+S", "Ctrl+S"), comment="das Tastenkürzel (rechtsbündig)")
    s.place("Sheet.1!Width-Sheet.1!User.P*48", "Sheet.1!Height*0.5", "Sheet.1!User.P*72", "Sheet.1!Height")
    face_look(s, nofill=True, noline=True)
    s.char_rows = [{"Color": ink.replace("Prop.", "Sheet.1!Prop."), "Size": "8 pt", "Style": "0"}]
    s.cell("HideText", "OR(NOT(Sheet.1!Prop.Shortcut),Sheet.1!Prop.Submenu)")
    s.text_box("Width*0.5", "Height*0.5", "Width", "Height", halign=2)
    s.geom(rect("0", "0", "Width", "Height", fill=False, line=False))
    m.part(s)
    g = WPart("Glyphs", comment="Häkchen links, Untermenü-Pfeil rechts (in der Farbe der Schrift)")
    face_look(g, fill=INK, line=INK, weight=1.25)
    g.cell("FillForegnd", ink.replace("Prop.", "Sheet.1!Prop."))
    g.cell("FillBkgnd", "FillForegnd")
    g.cell("LineColor", "FillForegnd")
    cy = "Height*0.5"
    g.geom(sec(poly([(P(9.5), plus(cy, P(0.5))), (P(12.5), minus(cy, P(3.5))), (P(18.5), plus(cy, P(4)))], close=False), nofill=True,
               noshow="NOT(Sheet.1!Prop.Check)", comment="das Häkchen"))
    g.geom(tri([(minus("Width", P(13)), plus(cy, P(4))), (minus("Width", P(13)), minus(cy, P(4))), (minus("Width", P(9)), cy)],
               noshow="NOT(Sheet.1!Prop.Submenu)", comment="der Untermenü-Pfeil"))
    m.part(g)
    return m


def menu_separator():
    m = WM("menu_separator", "Menu separator", T("Menütrennlinie", "Menu separator", "Separador de menú", "Separatore di menu", "Séparateur de menu"),
           T("Die Trennlinie zwischen Gruppen von Menübefehlen.", "The line between groups of menu commands.",
             "La línea entre grupos de comandos de menú.", "La linea tra gruppi di comandi di menu.", "La ligne entre des groupes de commandes de menu."),
           T("Menütrennlinie, Trennlinie, Trenner, Menü, Linie, Windows", "menu separator, separator, divider, menu, line, Windows",
             "separador de menú, separador, menú, línea, Windows", "separatore di menu, separatore, menu, linea, Windows",
             "séparateur de menu, séparateur, menu, ligne, Windows"),
           "Menütrennlinie 180 x 8 px: weiß wie das Menü, die Linie (fest, SOFT) in der Mitte ab 26 px wie der Text der\n"
           "Menübefehle.  Visio: „Menüeleme…“ (die Trennlinie).", 180, 8)
    face_look(m, fill=WHITE, line=SOFT)
    m.geom(rect("0", "0", "Width", "Height", line=False))
    m.geom(strokes([(P(26), "Height*0.5", minus("Width", P(3)), "Height*0.5")], comment="die Linie"))
    four_points(m)
    cat(m, "Menu")
    return m


# ------------------------------------------------------------------------------- folders

def masters(folder, probe=False):
    if folder == "sw_dialogs":
        return [dialog_form(), app_form(), group_box(), title_bar_button(), status_bar(), status_bar_progress(), tab_bar(), single_tab(False),
                single_tab(True), scroll_bar(True), scroll_bar(False), size_grip(), notification_bar()] + [message_icon(r) for r in ICONS], {}
    if folder == "sw_controls":
        return [label(), text_box(), link_label(), button(), list_box(), list_box_item(), drop_down(), spin_box(), check_box(), option_button(),
                tree_view(), tree_node(), slider(), progress(), month_calendar(), chevron_button()], {}
    if folder == "sw_toolbars":
        return [menu_bar(False), menu_bar(True), dropdown_menu(), menu_item(), menu_separator()], {}
    return [], {}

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
from wf_common import circle, tri, strokes, stroke, chevron, container, act_numbers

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
    m = WM("status_bar", "Status bar", T("Statusleiste", "Status bar", "Barra de estado", "Barra di stato", "Barre d'état"),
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
    m = WM("progress", "Progress bar", T("Statusanzeige", "Progress bar", "Barra de progreso", "Barra di avanzamento", "Barre de progression"),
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


# ------------------------------------------------------------------------------- folders

def masters(folder, probe=False):
    if folder == "sw_dialogs":
        return [dialog_form(), app_form(), status_bar(), tab_bar()] + [message_icon(r) for r in ICONS], {}
    if folder == "sw_controls":
        return [label(), text_box(), button(), list_box(), drop_down(), check_box(), option_button(), slider(), progress()], {}
    if folder == "sw_toolbars":
        return [menu_bar(False), menu_bar(True), dropdown_menu()], {}
    return [], {}

#!/usr/bin/env python3
# sw_icons.py -- (JD42) the icons of Software und Datenbank › Software: SH-241 Allgemeine Symbole
# (Software), SH-260 Web- und Mediensymbole (Software), SH-243 Cursor and the command icons of SH-250
# Symbolleisten.  Used by make_software.py; not a generator itself.
#
# The motifs are JD39's (wf_icons_ui.py, wf_icons_media.py: the same drawings on the 24 grid); here
# they are software icons: 10 x 10 mm, the lines in the variant colour of the design (sw_common/
# icon.inc: [SvgColors] turns JD39's grey #595959 into the group's accent), the label below in the
# lettering of the connectors (dark on the page).  The pointers keep JD39's look (white with a dark
# outline, 32 px).  Drawings of motifs JD39 does not have are here (NEW), own work like JD39's.
#
# NameU and file differ from JD39's ("Back symbol", "Cursor select"): FEATURES 4.11 wants unique
# internal names; the display names are the motif's.

from sw_common import SM, T, mm, LANGS, five, write_inc, retarget
from wf_icons import svg, g, path, circ, icon_master, FILL, OUTLINE
import wf_icons_ui as ui
import wf_icons_media as media

# ------------------------------------------------------------------------------- the master

ICON_INC = """# Software-Symbole (JD42): die Zeichnung aus JD39 (Raster 24, Striche 1,5) in der Variantenfarbe des
# Designs.  Die Gruppe trägt die Farbe (THEMEVAL(QuickStyleFillColor), ohne Design NetLab-Blau); JD39s Grau
# #595959 wird zu GUARD(Sheet.1!FillForegnd), so färbt auch eine Füllfarbe von Hand das ganze Symbol.
# Schnellformattyp 3: die Beschriftung unter dem Symbol in der Schrift der Verbinder (dunkel auf der Seite,
# auch in Kontrast).
[Shape]
FillForegnd = THEMEGUARD(THEMEVAL(QuickStyleFillColor,RGB(31,95,168)))
FillBkgnd = FillForegnd
QuickStyleFillColor = 100
QuickStyleType = 3
QuickStyleFillMatrix = 100
QuickStyleFontMatrix = 100
QuickStyleLineMatrix = 100
BeginArrow = 0
EndArrow = 0
LockAspect = 1

[SvgColors]
Row  Color = #595959; Value = GUARD(Sheet.1!FillForegnd)
"""

PROMPT = T("Symbol „{}“ für Oberflächen und Softwarebilder, in der Farbe des Designs. Die Beschriftung darunter ist leer, bis Sie tippen.",
           "“{}” icon for user interfaces and software diagrams, in the theme's colour. The label below stays empty until you type.",
           "Icono «{}» para interfaces y diagramas de software, en el color del tema. La etiqueta de abajo queda vacía hasta que escriba.",
           "Icona «{}» per interfacce e diagrammi software, nel colore del tema. L'etichetta sotto resta vuota finché non si digita.",
           "Icône « {} » pour interfaces et schémas logiciels, dans la couleur du thème. L'étiquette dessous reste vide jusqu'à la saisie.")

CMD_PROMPT = T("Befehlssymbol „{}“ für Symbolleisten in Oberflächenentwürfen, in der Farbe des Designs.",
               "“{}” command icon for toolbars in screen mock-ups, in the theme's colour.",
               "Icono de comando «{}» para barras de herramientas en maquetas de pantalla, en el color del tema.",
               "Icona di comando «{}» per barre degli strumenti nelle bozze di schermate, nel colore del tema.",
               "Icône de commande « {} » pour barres d'outils dans les maquettes d'écran, dans la couleur du thème.")


def write_common():
    write_inc("sw_common", "icon.inc", ICON_INC)


def icon(file, nu, names, keywords, art, motif, visio, size=(10, 0.4), prompt=PROMPT, note=""):
    """a software icon: size mm square (US in), the drawing art (SVG text), the label below"""
    names = five(names)
    prompts = {l: prompt[l].format(names[l]) for l in LANGS}
    s, us = size
    com = (f"{names['de']}: {motif}.\nSymbol {s:g} x {s:g} mm (US {us:g} in), Zeichnung im Raster 24 in der Variantenfarbe"
           f" (sw_common/icon.inc){note}.\nVisio: „{visio}“.")
    m = SM(file, nu, names, prompts, keywords, com, mm(s, us), mm(s, us), svg=f"{file}.svg", include="../sw_common/icon.inc")
    m.cell("TxtWidth", "Width*3")
    m.cell("TxtHeight", "5 mm", "0.2 in")
    m.cell("TxtPinX", "Width*0.5")
    m.cell("TxtPinY", "0")
    m.cell("TxtLocPinX", "TxtWidth*0.5")
    m.cell("TxtLocPinY", "TxtHeight")
    m.cell("VerticalAlign", "0")
    for c in ("LeftMargin", "RightMargin", "TopMargin", "BottomMargin"):
        m.cell(c, "0")
    m.char(Size="7 pt")
    m.para(HorzAlign="1", SpBefore="0 pt", SpAfter="0 pt")
    m.conn("Width*0.5", "0", 0, 1).conn("Width", "Height*0.5", -1, 0).conn("Width*0.5", "Height", 0, -1).conn("0", "Height*0.5", 1, 0)
    return m, {f"{file}.svg": art}


# ------------------------------------------------------------------------------- JD39's motifs

UI_ROW = {r[0]: r for r in ui.UI}          # file: (file, NameU, names, keywords, motif, visio)
MEDIA_ROW = {r[0]: r for r in media.MEDIA}  # file: (file, NameU, names, keywords, svg, visio, motif)
POINTER_ROW = {r[0]: r for r in media.POINTERS}


def from_jd39(src, file, names=None, keywords=None, visio=None):
    """(names, keywords, art, motif, visio) of JD39's icon src ("ui:back", "media:play")"""
    kind, key = src.split(":")
    if kind == "ui":
        _, _, nm, kw, motif, vis = UI_ROW[key]
        art = ui.ART[key]
    else:
        _, _, nm, kw, art, vis, motif = MEDIA_ROW[key]
    return (names or nm, keywords or kw, art, f"{motif} (JD39 {key})", visio or vis.partition("|")[0])


# ------------------------------------------------------------------------------- new drawings (24 grid)

PAGE = "M5.5 2.5 H14.5 L19 7 V21.5 H5.5 Z"
FOLD = "M14.5 2.5 V7 H19"


def octagon(cx, cy, r):
    import math
    pts = [(cx + r * math.cos(math.radians(22.5 + 45 * k)), cy + r * math.sin(math.radians(22.5 + 45 * k))) for k in range(8)]
    return "M" + " L".join(f"{x:.2f} {y:.2f}" for x, y in pts) + " Z"


def heads4():
    """the four arrowheads of a move icon (open, at 3 and 21)"""
    return path("M9 6 L12 3 L15 6 M9 18 L12 21 L15 18 M6 9 L3 12 L6 15 M18 9 L21 12 L18 15")


NEW = {
    "new_document": svg(g(path(PAGE) + path(FOLD) + path("M12 11 V17 M9 14 H15"))),
    "open": svg(g(path("M3 19.5 V4.5 H9.5 L11.5 7 H19 V10") + path("M3 19.5 L6.2 10 H21.5 L18.3 19.5 Z"))),
    "print_preview": svg(g(path("M14 21.5 H4.5 V2.5 H13 L17.5 7 V9.5") + path("M13 2.5 V7 H17.5") + circ(14.5, 15.5, 4)
                           + path("M17.4 18.4 L21 22"))),
    "move": svg(g(path("M12 3 V21 M3 12 H21") + heads4())),
    "view_options": svg(g(path("M9 6 H20.5 M9 12 H20.5 M9 18 H20.5")) + circ(5, 6, 1.6, FILL) + circ(5, 12, 1.6, FILL)
                        + circ(5, 18, 1.6, FILL)),
    "discussion": svg(g(path("M2.5 3.5 H14.5 V12.5 H8 L4.8 15.5 V12.5 H2.5 Z") + path("M17 8.5 H21.5 V17.5 H19.2 V20.5 L16 17.5 H9.5 V15"))),
    "cancel_web": svg(g(path(octagon(12, 12, 9.6)) + path("M8.5 8.5 L15.5 15.5 M15.5 8.5 L8.5 15.5"))),
}


# ------------------------------------------------------------------------------- SH-241

# (file, NameU, source, names or None, Visio's name)
SH241 = [
    ("back", "Back symbol", "ui:back", None, "Zurück"),
    ("forward", "Forward symbol", "ui:forward", T("Weiter", "Forward", "Adelante", "Avanti", "Suivant"), "Weiterleiten"),
    ("expand", "Expand symbol", "ui:expand", None, "Erweitern"),
    ("collapse", "Collapse symbol", "ui:collapse", None, "Reduzieren"),
    ("add", "Add symbol", "ui:add", None, "Hinzufügen"),
    ("remove", "Remove symbol", "ui:remove", None, "Entfernen"),
    ("zoom_in", "Zoom in symbol", "ui:zoom_in", None, "Vergrößern"),
    ("zoom_out", "Zoom out symbol", "ui:zoom_out", None, "Verkleinern"),
    ("lock", "Lock symbol", "ui:lock", T("Sperren", "Lock", "Bloquear", "Blocca", "Verrouiller"), "Sperren"),
    ("permission", "Permission symbol", "ui:permission", None, "Berechtigung"),
    ("sort", "Sort symbol", "ui:sort", None, "Sortieren"),
    ("filter", "Filter symbol", "ui:filter", T("Filtern", "Filter", "Filtrar", "Filtra", "Filtrer"), "Filtern"),
    ("tools", "Tools symbol", "ui:tools", None, "Tools"),
    ("configure", "Configure symbol", "ui:configure", None, "Konfigurieren"),
    ("wizard", "Wizard symbol", "ui:wizard_icon", None, "Assistent"),
    ("properties", "Properties symbol", "ui:properties", None, "Eigenschaften"),
    ("calendar", "Calendar symbol", "ui:calendar", None, "Kalender"),
    ("document", "Document symbol", "ui:document", None, "Dokument"),
    ("database", "Database symbol", "ui:database_icon", None, "Datenbank"),
    ("hard_disk", "Hard disk symbol", "ui:hard_disk", None, "Festplatte"),
    ("user", "User symbol", "ui:user", None, "Benutzer"),
    ("network", "Network symbol", "ui:network", None, "Netzwerk"),
]

# ------------------------------------------------------------------------------- SH-260

SH260 = [
    ("search", "Search symbol", "ui:search", None, "Suchen"),
    ("favorite", "Favorite symbol", "ui:favorite", None, "Favorit"),
    ("shopping_cart", "Shopping cart symbol", "ui:shopping_cart", None, "Einkaufswagen"),
    ("rss", "RSS symbol", "ui:rss", None, "RSS"),
    ("email", "Email symbol", "ui:email", T("Post", "Mail", "Correo", "Posta", "Courrier"), "Post"),
    ("find", "Find symbol", "ui:find", None, "Finden"),
    ("attachment", "Attachment symbol", "ui:attachment", T("Anlage", "Attachment", "Adjunto", "Allegato", "Pièce jointe"), "Anlage"),
    ("contact", "Contact symbol", "ui:contact", None, "Kontakt"),
    ("chat", "Chat symbol", "ui:chat", None, "Chat"),
    ("history", "History symbol", "ui:history", None, "Verlauf"),
    ("internet", "Internet symbol", "ui:internet", None, "Internet"),
    ("link", "Link symbol", "ui:link", None, "Link"),
    ("refresh", "Refresh symbol", "ui:refresh", None, "Aktualisieren"),
    ("script", "Script symbol", "ui:script", None, "Skript"),
    ("user", "User symbol", "ui:user", None, "Benutzer"),
    ("power", "Power symbol", "media:power", None, "Ein/Aus"),
    ("play", "Play symbol", "media:play", None, "Wiedergabe"),
    ("pause", "Pause symbol", "media:pause", None, "Pause"),
    ("stop", "Stop symbol", "media:stop_playback", None, "Stopp"),
    ("rewind", "Rewind symbol", "media:rewind", None, "Zurückspulen"),
    ("fast_forward", "Fast forward symbol", "media:fast_forward", T("Vorlauf", "Fast forward", "Avance rápido", "Avanti veloce", "Avance rapide"),
     "Vorlauf"),
    ("previous", "Previous symbol", "media:previous_track", None, "Zurück"),
    ("next", "Next symbol", "media:next_track", None, "Weiter"),
    ("shuffle", "Shuffle symbol", "media:shuffle", None, "Zufällige Wiedergabe"),
    ("volume_up", "Volume up symbol", "media:volume", T("Lauter", "Volume up", "Subir volumen", "Alza volume", "Plus fort"), "Lauter"),
    ("mute", "Mute symbol", "media:mute", None, "Ton aus"),
    ("cd", "CD symbol", "media:cd", None, "CD"),
    ("video", "Video symbol", "media:video_clip", None, "Video"),
    ("music", "Music symbol", "media:music", None, "Musik"),
    ("photos", "Photos symbol", "media:album", T("Fotos", "Photos", "Fotos", "Foto", "Photos"), "Fotos"),
    ("crop", "Crop symbol", "media:crop", None, "Zuschneiden"),
    ("rotate_left", "Rotate left symbol", "media:rotate_left", None, "Nach links drehen"),
    ("rotate_right", "Rotate right symbol", "media:rotate_right", None, "Nach rechts drehen"),
    ("homepage", "Homepage symbol", "ui:home", T("Startseite", "Home page", "Página principal", "Pagina iniziale", "Page d'accueil"), "Homepage"),
]

# new motifs: (file, NameU, names, keywords, art key, motif, Visio's name)
SH260_NEW = [
    ("discussion", "Discussion symbol", T("Diskussion", "Discussion", "Debate", "Discussione", "Discussion"),
     T("Diskussion, Gespräch, Sprechblasen, Forum, Kommentare", "discussion, conversation, speech bubbles, forum, comments",
       "debate, conversación, bocadillos, foro, comentarios", "discussione, conversazione, fumetti, forum, commenti",
       "discussion, conversation, bulles, forum, commentaires"),
     "discussion", "zwei Sprechblasen, die hintere halb verdeckt", "Diskussion"),
    ("cancel", "Cancel symbol", T("Abbrechen", "Cancel", "Cancelar", "Annulla", "Annuler"),
     T("Abbrechen, Stopp, Laden abbrechen, Achteck, Kreuz", "cancel, stop, stop loading, octagon, cross",
       "cancelar, detener, detener carga, octógono, cruz", "annulla, stop, interrompi caricamento, ottagono, croce",
       "annuler, arrêt, arrêter le chargement, octogone, croix"),
     "cancel_web", "Achteck mit Kreuz (Laden abbrechen)", "Abbrechen (Internet)"),
]


def table(rows, new=()):
    ms, svgs = [], {}
    for file, nu, src, names, visio in rows:
        nm, kw, art, motif, vis = from_jd39(src, file, names)
        m, s = icon(file, nu, nm, kw, art, motif, visio)
        ms.append(m)
        svgs.update(s)
    for file, nu, names, kw, art, motif, visio in new:
        m, s = icon(file, nu, names, kw, NEW[art], motif, visio)
        ms.append(m)
        svgs.update(s)
    return ms, svgs


# ------------------------------------------------------------------------------- SH-243

CURSORS = [
    ("cursor_select", "Cursor select", "pointer_select", "Auswählen"),
    ("cursor_move", "Cursor move", "pointer_move", "Verschieben"),
    ("cursor_busy", "Cursor busy", "pointer_busy", "Ausgelastet"),
    ("cursor_link", "Cursor link select", "pointer_link", "Hyperlinkauswahl"),
    ("cursor_resize_v", "Cursor vertical resize", "pointer_resize_v", "Vertikal skalieren"),
    ("cursor_resize_h", "Cursor horizontal resize", "pointer_resize_h", "Horizontal skalieren"),
    ("cursor_resize_d1", "Cursor diagonal resize 1", "pointer_resize_d1", "Diagonal skalieren 1"),
    ("cursor_resize_d2", "Cursor diagonal resize 2", "pointer_resize_d2", "Diagonal skalieren 2"),
    ("cursor_text", "Cursor text select", "pointer_text", "Text auswählen"),
    ("cursor_precision", "Cursor precision select", "pointer_precision", "Genauigkeitsauswahl"),
    ("cursor_background", "Cursor working in background", "pointer_background", "Hintergrundaktivität"),
    ("cursor_unavailable", "Cursor unavailable", "pointer_unavailable", "Nicht verfügbar"),
    ("cursor_help", "Cursor help select", "pointer_help", "Hilfeauswahl"),
]

CURSOR_PROMPT = T("Mauszeiger „{}“ für Bildschirmentwürfe im Windows-Stil, 32 px wie die Steuerelemente.",
                  "“{}” mouse pointer for Windows-style screen mock-ups, 32 px like the controls.",
                  "Puntero «{}» para maquetas de pantalla de estilo Windows, 32 px como los controles.",
                  "Puntatore «{}» per bozze di schermate in stile Windows, 32 px come i controlli.",
                  "Pointeur « {} » pour maquettes d'écran de style Windows, 32 px comme les contrôles.")

QUICKINFO = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 24">\n'
    + path("M14.5 12.5 H46.5 V22.5 H14.5 Z", 'fill="#F2F2F2" stroke="#404040" stroke-width="1"')
    + path("M18 16 H40 M18 19.5 H33", 'fill="none" stroke="#595959" stroke-width="1.2" stroke-linecap="round"')
    + path("M3 1.5 L3 14 L5.8 11.4 L7.7 15.8 L9.6 15 L7.7 10.6 L11.5 10.6 Z", OUTLINE)
    + "\n</svg>\n")


def cursors():
    ms, svgs = [], {}
    for file, nu, src, visio in CURSORS:
        row = POINTER_ROW[src]
        _, _, names, kw, art, _, motif = row
        m, s = icon_master("pointer", (file, nu, names, kw, art))
        prompts = {l: CURSOR_PROMPT[l].format(names[l]) for l in LANGS}
        retarget(m, file, nu, names, prompts, kw,
                 f"{names['de']}: {motif} (Zeichnung aus JD39 {src}).\nMauszeiger 32 x 32 px, weiß mit dunklem Umriss, gegen Designs "
                 f"gesperrt wie JD39s Zeiger.\nVisio: „{visio}“.")
        m.svg = f"{file}.svg"
        ms.append(m)
        svgs[f"{file}.svg"] = art
    names = T("QuickInfo", "ScreenTip", "Información en pantalla", "Descrizione comando", "Info-bulle")
    m, _ = icon_master("pointer", ("cursor_quickinfo", "Cursor screen tip", names,
                                   T("Mauszeiger, QuickInfo, Tooltip, Hinweis, Pfeil", "mouse pointer, screen tip, tooltip, hint, arrow",
                                     "puntero, información en pantalla, sugerencia, flecha", "puntatore, descrizione comando, suggerimento, freccia",
                                     "pointeur, info-bulle, astuce, flèche"), QUICKINFO))
    m.prompts = five({l: CURSOR_PROMPT[l].format(names[l]) for l in LANGS})
    m.comment = ("QuickInfo: Pfeilzeiger mit einem Hinweiskästchen rechts unten (zwei Textzeilen), eigene Zeichnung.\n"
                 "64 x 32 px (Raster 48 x 24), weiß mit dunklem Umriss.\nVisio: „QuickInfo“.")
    from wf_common import px
    m.cell("Width", *px(64))
    m.cell("Height", *px(32))
    m.cell("TxtWidth", "Width*1.5")
    ms.append(m)
    svgs["cursor_quickinfo.svg"] = QUICKINFO
    return ms, svgs


# ------------------------------------------------------------------------------- SH-250 commands

# (file, NameU, source or new art key, names or None, motif when new, Visio's name)
COMMANDS = [
    ("cmd_cut", "Cut command", "ui:cut", None, None, "Ausschneiden"),
    ("cmd_copy", "Copy command", "ui:copy", None, None, "Kopieren"),
    ("cmd_paste", "Paste command", "ui:paste", None, None, "Einfügen"),
    ("cmd_delete", "Delete command", "ui:delete", None, None, "Löschen"),
    ("cmd_new", "New command", "new:new_document", T("Neu", "New", "Nuevo", "Nuovo", "Nouveau"), "Blatt mit Eselsohr und Plus", "Neu"),
    ("cmd_open", "Open command", "new:open", T("Öffnen", "Open", "Abrir", "Apri", "Ouvrir"), "geöffneter Ordner", "Öffnen"),
    ("cmd_save", "Save command", "ui:save", None, None, "Speichern"),
    ("cmd_print", "Print command", "ui:print", None, None, "Drucken"),
    ("cmd_preview", "Print preview command", "new:print_preview", T("Seitenansicht", "Print preview", "Vista previa", "Anteprima di stampa",
                                                                     "Aperçu avant impression"), "Blatt mit Lupe", "Seitenansicht"),
    ("cmd_edit", "Edit command", "ui:edit", None, None, "Bearbeiten"),
    ("cmd_undo", "Undo command", "ui:undo", None, None, "Rückgängig"),
    ("cmd_redo", "Redo command", "ui:redo", None, None, "Wiederholen"),
    ("cmd_move", "Move command", "new:move", T("Verschieben", "Move", "Mover", "Sposta", "Déplacer"), "Kreuz aus vier Pfeilen", "Verschieben"),
    ("cmd_view", "View options command", "new:view_options", T("Ansichtsoptionen", "View options", "Opciones de vista", "Opzioni di visualizzazione",
                                                               "Options d'affichage"), "Liste mit Punkten", "Ansichtsoptionen"),
]

CMD_KW = {
    "cmd_new": T("Neu, neues Dokument, anlegen, Datei", "new, new document, create, file", "nuevo, documento nuevo, crear, archivo",
                 "nuovo, nuovo documento, crea, file", "nouveau, nouveau document, créer, fichier"),
    "cmd_open": T("Öffnen, Ordner, Datei öffnen, laden", "open, folder, open file, load", "abrir, carpeta, abrir archivo, cargar",
                  "apri, cartella, apri file, carica", "ouvrir, dossier, ouvrir un fichier, charger"),
    "cmd_preview": T("Seitenansicht, Druckvorschau, Vorschau, Lupe", "print preview, preview, magnifier", "vista previa, lupa, impresión",
                     "anteprima di stampa, anteprima, lente", "aperçu avant impression, aperçu, loupe"),
    "cmd_move": T("Verschieben, Vierfachpfeil, bewegen, Befehl", "move, four-headed arrow, drag, command", "mover, flecha de cuatro puntas, comando",
                  "sposta, freccia a quattro punte, comando", "déplacer, flèche à quatre pointes, commande"),
    "cmd_view": T("Ansichtsoptionen, Ansicht, Liste, Darstellung", "view options, view, list, display", "opciones de vista, vista, lista",
                  "opzioni di visualizzazione, vista, elenco", "options d'affichage, affichage, liste"),
}


def commands():
    """the command icons of SH-250: 24 px (4.8 mm, US 0.192 in), they fit a toolbar's 32 px buttons"""
    ms, svgs = [], {}
    for file, nu, src, names, motif, visio in COMMANDS:
        if src.startswith("new:"):
            key = src[4:]
            nm, kw, art, mot = names, CMD_KW[file], NEW[key], motif
        else:
            nm, kw, art, mot, _ = from_jd39(src, file, names)
        m, s = icon(file, nu, nm, kw, art, mot, visio, size=(4.8, 0.192), prompt=CMD_PROMPT,
                    note=", 24 px wie die Befehle einer Symbolleiste")
        m.cell("TxtWidth", "Width*4")
        ms.append(m)
        svgs.update(s)
    return ms, svgs


def masters(folder):
    if folder == "sw_symbols":
        return table(SH241)
    if folder == "sw_media":
        return table(SH260, SH260_NEW)
    if folder == "sw_cursors":
        return cursors()
    if folder == "sw_toolbars":
        return commands()
    return [], {}

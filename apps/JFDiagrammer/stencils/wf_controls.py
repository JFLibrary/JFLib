#!/usr/bin/env python3
# wf_controls.py -- (JD39) controls, navigation and text of the wireframe stencils (SH-232, SH-233,
# SH-234, SH-236, SH-239, SH-240).  Used by make_wireframe.py; not a generator itself.  The look and
# the units: wf_common.py.
#
# States are shape data and context menu rows (JD27): a list (Prop.<X>, Format in five languages,
# Value INDEX(k, Format)) and an [Actions] row per entry under a parent row (FlyoutChild, Checked).
# Bars of items (tabs, menus, breadcrumbs, pages, options) are groups: Prop.Count says how many
# items show, Prop.Active which one is current; each item is a part with its own text (JD26:
# parts over the count lie on the last one without line and text); a horizontal bar grows with the
# count (SETATREF sends a stretch into the item width), its yellow handle on the right edge adds
# or removes items.

import math

from wf_common import (WM, WPart, T, P, px, q, n, LANGS, plus, minus, box, stroke, strokes, circle, pill, tri, chevron,
                       sec, poly, moveto, lineto, arcto, hide_or, rgb, pick, prop_list, prop_bool, prop_num, act_list,
                       act_numbers, act_toggle, control, four_points, category,
                       INK, LINE, MID, SOFT, PALE, WHITE, DARK)


# ------------------------------------------------------------------------------- shared texts

COUNT_L = T("Anzahl", "Count", "Número", "Numero", "Nombre")
ACTIVE_L = T("Aktiv", "Active", "Activo", "Attivo", "Actif")


def nums(a, b):
    return [{l: str(k) for l in LANGS} for k in range(a, b + 1)]


NAV = [T("Start", "Home", "Inicio", "Home", "Accueil"), T("Produkte", "Products", "Productos", "Prodotti", "Produits"),
       T("Service", "Service", "Servicio", "Assistenza", "Service"), T("Über uns", "About us", "Quiénes somos", "Chi siamo", "À propos"),
       T("Kontakt", "Contact", "Contacto", "Contatti", "Contact"), T("Blog", "Blog", "Blog", "Blog", "Blog"),
       T("Karriere", "Careers", "Empleo", "Lavora con noi", "Carrières"), T("Presse", "Press", "Prensa", "Stampa", "Presse")]

TABS = [T("Übersicht", "Overview", "Resumen", "Panoramica", "Aperçu"), T("Details", "Details", "Detalles", "Dettagli", "Détails"),
        T("Bewertungen", "Reviews", "Opiniones", "Recensioni", "Avis"), T("Fragen", "Questions", "Preguntas", "Domande", "Questions"),
        T("Zubehör", "Accessories", "Accesorios", "Accessori", "Accessoires"), T("Downloads", "Downloads", "Descargas", "Download", "Téléchargements"),
        T("Hinweise", "Notes", "Notas", "Note", "Remarques"), T("Hilfe", "Help", "Ayuda", "Guida", "Aide")]

CRUMBS = [T("Start", "Home", "Inicio", "Home", "Accueil"), T("Kategorie", "Category", "Categoría", "Categoria", "Catégorie"),
          T("Unterkategorie", "Subcategory", "Subcategoría", "Sottocategoria", "Sous-catégorie"),
          T("Produkt", "Product", "Producto", "Prodotto", "Produit"), T("Details", "Details", "Detalles", "Dettagli", "Détails"),
          T("Seite", "Page", "Página", "Pagina", "Page")]

OPTIONS = [T(f"Option {k}", f"Option {k}", f"Opción {k}", f"Opzione {k}", f"Option {k}") for k in range(1, 9)]

APPBAR = [T("Start", "Home", "Inicio", "Home", "Accueil"), T("Suchen", "Search", "Buscar", "Cerca", "Rechercher"),
          T("Favoriten", "Favourites", "Favoritos", "Preferiti", "Favoris"), T("Profil", "Profile", "Perfil", "Profilo", "Profil"),
          T("Mehr", "More", "Más", "Altro", "Plus")]


def text_only(m):
    """an invisible box (text shapes stay clickable)"""
    m.geom(sec(poly([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")]), nofill=True, noline=True))


# ------------------------------------------------------------------------------- bars of items

def bar(m, *, vertical, nmin, nmax, ndef, adef, size, labels, draw, extra=(0, 0), active=True, active_menu=None,
        count_prompt=None, active_prompt=None, handle=True, amin=1):
    """N item parts in a row (vertical: a column, top down).  size: an item's width (height) in px;
    extra: fixed px before and after the items (arrows); draw(part, k, act, hide) draws item k"""
    e0, e1 = extra
    m.user("N", f"MIN(MAX(ROUND(Prop.Count,0),{nmin}),{nmax})", comment=f"die Zahl der Elemente ({nmin} bis {nmax}, Shape-Daten)")
    if active:
        m.user("A", f"MIN(MAX(ROUND(Prop.Active,0),{amin}),User.N)", comment="das aktive Element")
    m.user("IS", *px(size), comment="die Größe eines Elements; Strecken ändert sie (SETATREF)")
    m.user("E0", P(e0), comment="fester Rand vor den Elementen")
    m.user("E", P(e0 + e1), comment="feste Ränder zusammen")
    dim = "Height" if vertical else "Width"
    m.user("S1", f"({dim}-User.E)/User.N", comment="die gezeichnete Größe eines Elements")
    m.cell(dim, f"SETATREF(User.IS,SETATREFEVAL((SETATREFEXPR()-User.E)/User.N))*User.N+User.E")
    m.cell("DisplayMode", "1")
    if vertical:
        # a column grows downwards: the pin sits at the top
        m.cell("LocPinY", "Height")
        m.cell("PinY", *px(ndef * size + e0 + e1))
    prop_num(m, "Count", COUNT_L, count_prompt or T(f"Zahl der Elemente ({nmin} bis {nmax})", f"Number of items ({nmin} to {nmax})",
                                                     f"Número de elementos (de {nmin} a {nmax})", f"Numero di elementi (da {nmin} a {nmax})",
                                                     f"Nombre d'éléments ({nmin} à {nmax})"), ndef)
    if active:
        prop_num(m, "Active", ACTIVE_L, active_prompt or T("Nummer des aktiven Elements", "Number of the active item", "Número del elemento activo",
                                                           "Numero dell'elemento attivo", "Numéro de l'élément actif"), adef)
        act_numbers(m, "Active", "Active", active_menu or ACTIVE_L, nmax, "User.A", limit="User.N", start=amin)
    if handle and not vertical:
        control(m, "Count", f"SETATREF(Prop.Count,SETATREFEVAL(MIN(MAX(ROUND((SETATREFEXPR()-User.E)/User.IS,0),{nmin}),{nmax})))*User.IS+User.E",
                "Height", T("Elemente hinzufügen oder entfernen", "Add or remove items", "Agregar o quitar elementos",
                            "Aggiungi o togli elementi", "Ajouter ou supprimer des éléments"), xcon=0, ycon=1)
    for k in range(1, nmax + 1):
        p = WPart(f"Item{k}", text=labels[k - 1])
        if vertical:
            p.place("Sheet.1!Width*0.5", f"Sheet.1!Height-Sheet.1!User.E0-Sheet.1!User.S1*(MIN({k},Sheet.1!User.N)-0.5)",
                    "Sheet.1!Width", "Sheet.1!User.S1")
        else:
            p.place(f"Sheet.1!User.E0+Sheet.1!User.S1*(MIN({k},Sheet.1!User.N)-0.5)", "Sheet.1!Height*0.5",
                    "Sheet.1!User.S1", "Sheet.1!Height")
        hide = f"Sheet.1!User.N<{k}"
        act = f"Sheet.1!User.A={k}" if active else "FALSE"
        p.cell("HideText", hide)
        draw(p, k, act, hide)
        m.part(p)


def size_of(w, h):
    return f"{n(w * 0.2)} mm x {n(h * 0.2)} mm", f"{n(w * 0.008)} in x {n(h * 0.008)} in"


# ------------------------------------------------------------------------------- SH-233 / SH-239

STYLE3 = [T("Standard", "Default", "Estándar", "Standard", "Standard"), T("Primär", "Primary", "Principal", "Primario", "Principal"),
          T("Deaktiviert", "Disabled", "Desactivado", "Disattivato", "Désactivé")]
LOOK_L = T("Darstellung", "Appearance", "Apariencia", "Aspetto", "Apparence")


def button():
    m = WM("button", "Button", T("Schaltfläche", "Button", "Botón", "Pulsante", "Bouton"),
           T("Schaltfläche für Drahtmodelle. Standard, primär oder deaktiviert wählen Sie im Kontextmenü.",
             "A button for wireframes. Choose default, primary or disabled from the shortcut menu.",
             "Botón para esquemas de página. Elija estándar, principal o desactivado en el menú contextual.",
             "Pulsante per wireframe. Scegli standard, primario o disattivato dal menu di scelta rapida.",
             "Bouton pour maquettes fonctionnelles. Choisissez standard, principal ou désactivé dans le menu contextuel."),
           T("Schaltfläche, Knopf, Button, Aktion, klicken", "button, push button, action, click", "botón, acción, hacer clic",
             "pulsante, bottone, azione, clic", "bouton, action, cliquer"),
           "Schaltfläche 120 x 40 px; Darstellung über Shape-Daten und Kontextmenü (Standard, Primär: dunkel mit\n"
           "weißer Schrift, Deaktiviert: blass).  Visio: „Schaltfläche“ (SH-233, SH-239).", 120, 40,
           text=T("Schaltfläche", "Button", "Botón", "Pulsante", "Bouton"))
    m.user("S", "MAX(0,LOOKUP(Prop.Look,Prop.Look.Format))", comment="0 Standard, 1 Primär, 2 Deaktiviert")
    m.look(fill=f"IF(User.S=1,{rgb(DARK)},IF(User.S=2,{rgb(PALE)},{rgb(WHITE)}))", line=f"IF(User.S=2,{rgb(MID)},{rgb(LINE)})")
    m.char_rows = [{"Color": f"IF(User.S=1,{rgb(WHITE)},IF(User.S=2,{rgb(MID)},{rgb(INK)}))", "Size": "8 pt", "Style": "IF(User.S=1,1,0)"}]
    prop_list(m, "Look", LOOK_L, T("Standard, primär (hervorgehoben) oder deaktiviert", "Default, primary (emphasised) or disabled",
                                   "Estándar, principal (resaltado) o desactivado", "Standard, primario (evidenziato) o disattivato",
                                   "Standard, principal (mis en avant) ou désactivé"), STYLE3, 0)
    act_list(m, "Look", "Look", LOOK_L, STYLE3, "User.S")
    m.geom(box("0", "0", "Width", "Height", seed=0))
    m.text_box("Width*0.5", "Height*0.5", "Width", "Height", margin=4)
    four_points(m)
    category(m, "Wireframe;Control")
    return m


STATE3 = [T("Nicht aktiviert", "Cleared", "Desactivada", "Non selezionata", "Décochée"), T("Aktiviert", "Selected", "Activada", "Selezionata", "Cochée"),
          T("Teilweise", "Indeterminate", "Indeterminada", "Indeterminata", "Indéterminée")]
STATE_L = T("Zustand", "State", "Estado", "Stato", "État")


def check_mark(p, cy, x0, show_check, show_dash):
    """the check mark and the dash of a box of 16 px whose left edge is x0"""
    p.look(nofill=True, line=INK, weight=1.5)
    p.geom(sec(poly([(plus(x0, P(3.5)), plus(cy, P(0.5))), (plus(x0, P(6.5)), minus(cy, P(3.5))), (plus(x0, P(12.5)), plus(cy, P(4)))],
                    close=False), nofill=True, noshow=f"NOT({show_check})", comment="das Häkchen"))
    p.geom(sec([moveto(plus(x0, P(4)), cy), lineto(plus(x0, P(12)), cy)], nofill=True, noshow=f"NOT({show_dash})", comment="der Strich (teilweise)"))


def checkbox():
    m = WM("checkbox", "Check box", T("Kontrollkästchen", "Check box", "Casilla", "Casella di controllo", "Case à cocher"),
           T("Kontrollkästchen mit Beschriftung. Den Zustand (aktiviert, nicht aktiviert, teilweise) wählen Sie im Kontextmenü.",
             "A check box with its label. Choose the state (selected, cleared, indeterminate) from the shortcut menu.",
             "Casilla con su etiqueta. Elija el estado (activada, desactivada, indeterminada) en el menú contextual.",
             "Casella di controllo con etichetta. Scegli lo stato (selezionata, non selezionata, indeterminata) dal menu di scelta rapida.",
             "Case à cocher avec son libellé. Choisissez l'état (cochée, décochée, indéterminée) dans le menu contextuel."),
           T("Kontrollkästchen, Häkchen, ankreuzen, Checkbox, Auswahl", "check box, checkbox, tick, select, option",
             "casilla, casilla de verificación, marcar, opción", "casella di controllo, spunta, checkbox, opzione",
             "case à cocher, coche, cocher, option"),
           "Kontrollkästchen 160 x 24 px: Kasten 16 px links, Beschriftung rechts daneben; Zustand über Shape-Daten\n"
           "und Kontextmenü (Häkchen und Strich im Teil Mark).  Visio: „Kontrollkästchen“ (SH-233, SH-239).", 160, 24,
           text=T("Kontrollkästchen", "Check box", "Casilla", "Casella di controllo", "Case à cocher"))
    m.user("S", "MAX(0,LOOKUP(Prop.State,Prop.State.Format))", comment="0 nicht aktiviert, 1 aktiviert, 2 teilweise")
    m.look()
    m.cell("DisplayMode", "1")
    prop_list(m, "State", STATE_L, T("Aktiviert, nicht aktiviert oder teilweise", "Selected, cleared or indeterminate", "Activada, desactivada o indeterminada",
                                     "Selezionata, non selezionata o indeterminata", "Cochée, décochée ou indéterminée"), STATE3, 1)
    act_list(m, "State", "State", STATE_L, STATE3, "User.S")
    cy = "Height*0.5"
    m.geom(box("0", minus(cy, P(8)), P(16), plus(cy, P(8)), seed=1, comment="der Kasten"))
    m.text_box(P(24), cy, minus("Width", P(24)), "Height", locx="0", halign=0)
    m.conn("0", cy, 1, 0)
    category(m, "Wireframe;Control")
    p = WPart("Mark")
    check_mark(p, "Height*0.5", "0", "Sheet.1!User.S=1", "Sheet.1!User.S=2")
    m.part(p)
    return m


def radio_group():
    m = WM("radio_group", "Option button group", T("Optionsfeldgruppe", "Option button group", "Grupo de botones de opción",
                                                   "Gruppo di pulsanti di opzione", "Groupe de cases d'option"),
           T("Optionsfelder untereinander, eines gewählt. Anzahl und Wahl stehen in den Shape-Daten und im Kontextmenü.",
             "Option buttons in a column, one of them chosen. Count and choice are in the shape data and the shortcut menu.",
             "Botones de opción en columna, uno elegido. Número y elección en los datos de forma y el menú contextual.",
             "Pulsanti di opzione in colonna, uno scelto. Numero e scelta nei dati forma e nel menu di scelta rapida.",
             "Cases d'option en colonne, une choisie. Nombre et choix dans les données de forme et le menu contextuel."),
           T("Optionsfeld, Radiobutton, Auswahl, Option, Gruppe", "option button, radio button, choice, option, group",
             "botón de opción, radio, elección, grupo", "pulsante di opzione, radio, scelta, gruppo",
             "case d'option, bouton radio, choix, groupe"),
           "Optionsfeldgruppe: 2 bis 8 Optionen untereinander (je 160 x 28 px), eine gewählt (Kreis mit Punkt).\n"
           "Anzahl und Wahl über Shape-Daten und Kontextmenü.  Visio: „Optionsfeldgruppe“ (SH-233, SH-239).", 160, None)
    m.look(nofill=True, noline=True)

    def draw(p, k, act, hide):
        p.look(fill=DARK)
        cy = "Height*0.5"
        p.geom(circle(P(8), cy, P(8), fill=False, noshow=hide, comment="der Kreis"))
        p.geom(circle(P(8), cy, P(4), line=False, noshow=hide_or(hide, f"NOT({act})"), comment="der Punkt der gewählten Option"))
        p.text_box(P(24), cy, minus("Width", P(24)), "Height", locx="0", halign=0)
        p.char_rows = [{"Color": INK, "Size": "8 pt", "Style": "0"}]

    bar(m, vertical=True, nmin=2, nmax=8, ndef=3, adef=1, size=28, labels=OPTIONS, draw=draw,
        active_menu=T("Gewählte Option", "Chosen option", "Opción elegida", "Opzione scelta", "Option choisie"),
        active_prompt=T("Nummer der gewählten Option", "Number of the chosen option", "Número de la opción elegida",
                        "Numero dell'opzione scelta", "Numéro de l'option choisie"))
    text_only(m)
    category(m, "Wireframe;Control")
    return m


def toggle():
    m = WM("toggle", "Toggle switch", T("Umschalter", "Toggle switch", "Interruptor", "Interruttore", "Interrupteur"),
           T("Umschalter ein oder aus; schalten Sie ihn im Kontextmenü. Eine Beschriftung steht rechts daneben, sobald Sie tippen.",
             "A toggle switch, on or off; switch it from the shortcut menu. A label appears to its right once you type.",
             "Interruptor encendido o apagado; cámbielo en el menú contextual. La etiqueta aparece a su derecha al escribir.",
             "Interruttore acceso o spento; cambialo dal menu di scelta rapida. L'etichetta compare a destra quando digiti.",
             "Interrupteur activé ou désactivé ; basculez-le dans le menu contextuel. Un libellé apparaît à droite dès la saisie."),
           T("Umschalter, Schalter, ein, aus, Toggle", "toggle, switch, on, off", "interruptor, conmutador, encendido, apagado",
             "interruttore, levetta, acceso, spento", "interrupteur, bascule, activé, désactivé"),
           "Umschalter 44 x 24 px: die Bahn (dunkel, wenn ein) und der Knopf (Teil Knob, rechts, wenn ein); die\n"
           "Beschriftung rechts außerhalb.  Visio: „Umschalten“ (SH-233, SH-239).", 44, 24)
    prop_bool(m, "On", T("Ein", "On", "Encendido", "Acceso", "Activé"), T("Ob der Schalter eingeschaltet ist", "Whether the switch is on",
                                                                          "Si el interruptor está encendido", "Se l'interruttore è acceso",
                                                                          "Si l'interrupteur est activé"), "TRUE")
    act_toggle(m, "On", "On", T("Ein", "On", "Encendido", "Acceso", "Activé"))
    m.look(fill=pick("Prop.On", DARK, PALE))
    m.cell("DisplayMode", "1")
    m.geom(pill("0", "0", "Width", "Height"))
    m.text_box(plus("Width", P(8)), "Height*0.5", P(160), "Height", locx="0", halign=0)
    category(m, "Wireframe;Control")
    p = WPart("Knob")
    p.look(fill=WHITE)
    p.geom(circle("IF(Sheet.1!Prop.On,Width-Height*0.5,Height*0.5)", "Height*0.5", minus("Height*0.5", P(3))))
    m.part(p)
    return m


def slider():
    m = WM("slider", "Slider", T("Schieberegler", "Slider", "Control deslizante", "Dispositivo di scorrimento", "Curseur"),
           T("Schieberegler mit Wert von 0 bis 100. Ziehen Sie den gelben Steuerpunkt oder ändern Sie den Wert in den Shape-Daten.",
             "A slider with a value from 0 to 100. Drag the yellow control handle or change the value in the shape data.",
             "Control deslizante con un valor de 0 a 100. Arrastre el controlador amarillo o cambie el valor en los datos de forma.",
             "Dispositivo di scorrimento con un valore da 0 a 100. Trascina la maniglia gialla o modifica il valore nei dati forma.",
             "Curseur avec une valeur de 0 à 100. Faites glisser la poignée jaune ou modifiez la valeur dans les données de forme."),
           T("Schieberegler, Regler, Slider, Wert, einstellen", "slider, track bar, value, adjust", "control deslizante, regulador, valor, ajustar",
             "dispositivo di scorrimento, cursore, valore, regolare", "curseur, glissière, valeur, régler"),
           "Schieberegler 240 x 24 px: Bahn, gefüllter Teil (Fill) und Knopf (Knob) beim Wert (Prop.Value, 0 bis 100);\n"
           "der Steuerpunkt auf dem Knopf schreibt den Wert (SETATREF).  Visio: „Schieberegler“ (SH-233, SH-239).", 240, 24)
    prop_num(m, "Value", T("Wert", "Value", "Valor", "Valore", "Valeur"), T("Wert von 0 bis 100", "Value from 0 to 100", "Valor de 0 a 100",
                                                                          "Valore da 0 a 100", "Valeur de 0 à 100"), 60)
    m.user("V", "MIN(MAX(Prop.Value,0),100)/100", comment="der Wert als Anteil")
    m.user("X", "User.P*8+(Width-User.P*16)*User.V", comment="die Mitte des Knopfs")
    m.look(fill=PALE)
    m.cell("DisplayMode", "1")
    cy = "Height*0.5"
    m.geom(box(P(8), minus(cy, P(2)), minus("Width", P(8)), plus(cy, P(2)), seed=2, comment="die Bahn"))
    control(m, "Value", "SETATREF(Prop.Value,SETATREFEVAL(MIN(MAX(ROUND((SETATREFEXPR()-User.P*8)/(Width-User.P*16)*100,0),0),100)))/100*(Width-User.P*16)+User.P*8",
            cy, T("Wert einstellen", "Set the value", "Ajustar el valor", "Imposta il valore", "Régler la valeur"), xcon=0, ycon=1)
    text_only(m)
    category(m, "Wireframe;Control")
    f = WPart("Fill")
    f.look(fill=DARK, noline=True)
    f.geom(sec(poly([(P(8), minus(cy, P(2))), ("Sheet.1!User.X", minus(cy, P(2))), ("Sheet.1!User.X", plus(cy, P(2))), (P(8), plus(cy, P(2)))]),
               noline=True, comment="der gefüllte Teil bis zum Wert"))
    m.part(f)
    k = WPart("Knob")
    k.look(fill=WHITE)
    k.geom(circle("Sheet.1!User.X", cy, P(8)))
    m.part(k)
    return m


def combo_box():
    m = WM("combo_box", "Combo box", T("Kombinationsfeld", "Combo box", "Cuadro combinado", "Casella combinata", "Zone de liste déroulante"),
           T("Kombinationsfeld mit Pfeil; aufgeklappt zeigt es seine Einträge. Aufklappen im Kontextmenü.",
             "A combo box with its arrow; opened, it shows its entries. Open it from the shortcut menu.",
             "Cuadro combinado con flecha; abierto muestra sus entradas. Ábralo en el menú contextual.",
             "Casella combinata con freccia; aperta mostra le voci. Aprila dal menu di scelta rapida.",
             "Zone de liste déroulante avec sa flèche ; ouverte, elle montre ses entrées. Ouvrez-la dans le menu contextuel."),
           T("Kombinationsfeld, Dropdown, Auswahlliste, Liste, Menü", "combo box, drop-down, select, list, menu",
             "cuadro combinado, desplegable, lista, selección", "casella combinata, elenco a discesa, lista, selezione",
             "zone de liste déroulante, liste, sélection, menu"),
           "Kombinationsfeld 200 x 40 px: Feld mit Pfeil; aufgeklappt (Prop.Open) die Liste darunter (Teil List,\n"
           "außerhalb des Kastens, Einträge als Text).  Visio: „Kombinationsfeld“ (SH-233, SH-239).", 200, 40,
           text=T("Auswahl", "Select", "Seleccionar", "Seleziona", "Sélection"))
    prop_bool(m, "Open", T("Aufgeklappt", "Open", "Abierto", "Aperto", "Ouvert"),
              T("Ob die Liste aufgeklappt ist", "Whether the list is open", "Si la lista está abierta", "Se l'elenco è aperto",
                "Si la liste est ouverte"))
    act_toggle(m, "Open", "Open", T("Aufgeklappt", "Open", "Abierto", "Aperto", "Ouvert"))
    m.look()
    m.cell("DisplayMode", "1")
    m.geom(box("0", "0", "Width", "Height", seed=3))
    m.geom(stroke(minus("Width", P(32)), P(6), minus("Width", P(32)), minus("Height", P(6)), comment="die Trennlinie"))
    m.geom(chevron(minus("Width", P(16)), "Height*0.5", P(5), "down", comment="der Pfeil"))
    m.text_box(P(10), "Height*0.5", minus("Width", P(42)), "Height", locx="0", halign=0)
    four_points(m)
    category(m, "Wireframe;Control")
    p = WPart("List", text=T("Eintrag 1\nEintrag 2\nEintrag 3", "Entry 1\nEntry 2\nEntry 3", "Entrada 1\nEntrada 2\nEntrada 3",
                             "Voce 1\nVoce 2\nVoce 3", "Entrée 1\nEntrée 2\nEntrée 3"))
    p.place("Sheet.1!Width*0.5", "-Sheet.1!User.P*50", "Sheet.1!Width", "Sheet.1!User.P*96")
    p.look()
    hide = "NOT(Sheet.1!Prop.Open)"
    p.cell("HideText", hide)
    p.geom(box("0", "0", "Width", "Height", seed=1, noshow=hide))
    p.text_box("Width*0.5", "Height*0.5", "Width", "Height", valign=1, halign=0, margin=10)
    p.para_rows = [{"HorzAlign": "0", "SpLine": "-150%", "SpBefore": "0 pt", "SpAfter": "0 pt"}]
    m.part(p)
    return m


# ------------------------------------------------------------------------------- SH-234 / SH-240

def title():
    m = WM("title", "Title", T("Titel", "Title", "Título", "Titolo", "Titre"),
           T("Überschrift einer Seite oder eines Bereichs.", "The heading of a page or a section.", "El título de una página o sección.",
             "Il titolo di una pagina o di una sezione.", "Le titre d'une page ou d'une section."),
           T("Titel, Überschrift, Kopf, Headline", "title, heading, headline", "título, encabezado", "titolo, intestazione", "titre, en-tête"),
           "Überschrift 320 x 40 px (eine Zeile 16 pt passt ganz hinein), 16 pt fett, linksbündig.\n"
           "Visio: „Titel“ (SH-234, SH-240).", 320, 40,
           text=T("Titel", "Title", "Título", "Titolo", "Titre"))
    m.look(nofill=True, noline=True, size=16, bold=True)
    m.text_box("0", "Height*0.5", "Width", "Height", locx="0", halign=0)
    text_only(m)
    category(m, "Wireframe;Text")
    return m


def paragraph():
    m = WM("paragraph", "Paragraph", T("Absatztext", "Paragraph", "Párrafo", "Paragrafo", "Paragraphe"),
           T("Ein Absatz Fließtext als Platzhalter; überschreiben Sie ihn mit Ihrem Text.", "A paragraph of body text as a placeholder; type over it.",
             "Un párrafo de texto como marcador de posición; escriba encima.", "Un paragrafo di testo segnaposto; scrivici sopra.",
             "Un paragraphe de texte d'espace réservé ; tapez par-dessus."),
           T("Absatz, Text, Fließtext, Platzhalter", "paragraph, text, body text, placeholder", "párrafo, texto, marcador de posición",
             "paragrafo, testo, segnaposto", "paragraphe, texte, espace réservé"),
           "Absatz 320 x 80 px, 8 pt, links oben.  Visio: „Absatztext“ (SH-234, SH-240).", 320, 80,
           text=T("Hier steht ein Absatz. Er beschreibt kurz, worum es in diesem Bereich der Seite geht, und lädt zum Weiterlesen ein.",
                  "This is a paragraph. It briefly says what this part of the page is about and invites the reader to read on.",
                  "Aquí va un párrafo. Explica brevemente de qué trata esta parte de la página e invita a seguir leyendo.",
                  "Qui c'è un paragrafo. Descrive brevemente di cosa tratta questa parte della pagina e invita a continuare a leggere.",
                  "Voici un paragraphe. Il décrit brièvement le sujet de cette partie de la page et invite à poursuivre la lecture."))
    m.look(nofill=True, noline=True)
    m.text_box("0", "Height", "Width", "Height", locx="0", locy="TxtHeight", valign=0, halign=0)
    text_only(m)
    category(m, "Wireframe;Text")
    return m


FIELD3 = [T("Normal", "Normal", "Normal", "Normale", "Normal"), T("Fokus", "Focus", "Foco", "Focus", "Focus"),
          T("Deaktiviert", "Disabled", "Desactivado", "Disattivato", "Désactivé")]


def field_look(m, k=""):
    """the look of an input field (User.F: 0 normal, 1 focus, 2 disabled; Prop.Placeholder: grey text)"""
    m.look(fill=pick("User.F=2", PALE, WHITE), weight=0.75)
    m.cell("LineWeight", "IF(User.F=1,1.5 pt,0.75 pt)")
    m.char_rows = [{"Color": f"IF(OR(Prop.Placeholder,User.F=2),{rgb(MID)},{rgb(INK)})", "Size": "8 pt", "Style": "0"}]


def field_state(m):
    m.user("F", "MAX(0,LOOKUP(Prop.Field,Prop.Field.Format))", comment="0 normal, 1 Fokus, 2 deaktiviert")
    prop_list(m, "Field", STATE_L, T("Normal, mit Fokus oder deaktiviert", "Normal, focused or disabled", "Normal, con foco o desactivado",
                                     "Normale, con focus o disattivato", "Normal, avec focus ou désactivé"), FIELD3, 0)
    prop_bool(m, "Placeholder", T("Platzhalter", "Placeholder", "Marcador de posición", "Segnaposto", "Espace réservé"),
              T("Grauer Platzhaltertext statt einer Eingabe", "Grey placeholder text instead of an entry", "Texto gris en lugar de una entrada",
                "Testo grigio al posto di un valore", "Texte gris au lieu d'une saisie"), "TRUE")
    act_list(m, "Field", "Field", STATE_L, FIELD3, "User.F")
    act_toggle(m, "Placeholder", "Placeholder", T("Platzhalter", "Placeholder", "Marcador de posición", "Segnaposto", "Espace réservé"),
               begin_group=True)


def text_field():
    m = WM("text_field", "Text field", T("Textfeld", "Text field", "Campo de texto", "Campo di testo", "Champ de texte"),
           T("Eingabefeld mit Platzhaltertext. Zustand (normal, Fokus, deaktiviert) im Kontextmenü.",
             "An input field with placeholder text. Choose the state (normal, focus, disabled) from the shortcut menu.",
             "Campo de entrada con texto de marcador. Elija el estado (normal, foco, desactivado) en el menú contextual.",
             "Campo di immissione con testo segnaposto. Scegli lo stato (normale, focus, disattivato) dal menu di scelta rapida.",
             "Champ de saisie avec texte d'espace réservé. Choisissez l'état (normal, focus, désactivé) dans le menu contextuel."),
           T("Textfeld, Eingabefeld, Eingabe, Formular, Feld", "text field, input, text box, form, field", "campo de texto, entrada, formulario",
             "campo di testo, input, modulo, campo", "champ de texte, saisie, formulaire, champ"),
           "Textfeld 240 x 40 px; Zustand und Platzhalter (grauer Text) über Shape-Daten und Kontextmenü.\n"
           "Visio: „Textfeld“ (SH-234, SH-240).", 240, 40, text=T("Text eingeben", "Enter text", "Escriba texto", "Inserisci testo", "Saisir du texte"))
    field_state(m)
    field_look(m)
    m.geom(box("0", "0", "Width", "Height", seed=2))
    m.text_box(P(10), "Height*0.5", minus("Width", P(20)), "Height", locx="0", halign=0)
    four_points(m)
    category(m, "Wireframe;Control")
    return m


def form_input():
    m = WM("form_input", "Form field", T("Formulareingabe", "Form field", "Campo de formulario", "Campo modulo", "Champ de formulaire"),
           T("Formularfeld mit Bezeichnung darüber. Die Bezeichnung ändern Sie mit einem zweiten Klick.",
             "A form field with its label above. Click twice to change the label.",
             "Campo de formulario con su etiqueta encima. Haga clic dos veces para cambiar la etiqueta.",
             "Campo modulo con l'etichetta sopra. Fai clic due volte per cambiare l'etichetta.",
             "Champ de formulaire avec son libellé au-dessus. Cliquez deux fois pour modifier le libellé."),
           T("Formular, Formularfeld, Eingabe, Bezeichnung, Feld", "form, form field, input, label, field", "formulario, campo, entrada, etiqueta",
             "modulo, campo, input, etichetta", "formulaire, champ, saisie, libellé"),
           "Formularfeld 240 x 64 px: Bezeichnung (Teil Label) über dem Feld (40 px); Zustand und Platzhalter wie\n"
           "beim Textfeld.  Visio: „Formulareingabe“ (SH-234, SH-240).", 240, 64,
           text=T("Text eingeben", "Enter text", "Escriba texto", "Inserisci testo", "Saisir du texte"))
    field_state(m)
    field_look(m)
    m.cell("DisplayMode", "1")
    m.geom(box("0", "0", "Width", minus("Height", P(24)), seed=0))
    mid = "(Height-User.P*24)*0.5"
    m.text_box(P(10), mid, minus("Width", P(20)), minus("Height", P(24)), locx="0", halign=0)
    m.conn("Width*0.5", "0", 0, 1).conn("Width", mid, -1, 0).conn("0", mid, 1, 0)
    category(m, "Wireframe;Control")
    p = WPart("Label", text=T("Bezeichnung", "Label", "Etiqueta", "Etichetta", "Libellé"))
    p.place("Sheet.1!Width*0.5", "Sheet.1!Height-Sheet.1!User.P*10", "Sheet.1!Width", "Sheet.1!User.P*20")
    p.look(nofill=True, noline=True, size=8, bold=True)
    p.text_box("0", "Height*0.5", "Width", "Height", locx="0", halign=0)
    p.geom(sec(poly([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")]), nofill=True, noline=True))
    m.part(p)
    return m


def search_bar():
    m = WM("search_bar", "Search bar", T("Suchleiste", "Search bar", "Barra de búsqueda", "Barra di ricerca", "Barre de recherche"),
           T("Suchfeld mit Lupe und Platzhaltertext.", "A search field with a magnifier and placeholder text.",
             "Campo de búsqueda con lupa y texto de marcador.", "Campo di ricerca con lente e testo segnaposto.",
             "Champ de recherche avec loupe et texte d'espace réservé."),
           T("Suche, Suchfeld, Suchleiste, Lupe, finden", "search, search box, search bar, magnifier, find", "búsqueda, buscador, lupa, encontrar",
             "ricerca, casella di ricerca, lente, trovare", "recherche, champ de recherche, loupe, trouver"),
           "Suchleiste 280 x 40 px mit runden Enden, Lupe links, grauer Platzhalter.  Visio: „Suchleiste“ (SH-233, SH-239).", 280, 40,
           text=T("Suchen", "Search", "Buscar", "Cerca", "Rechercher"))
    m.look(fill=PALE, text=MID)
    m.geom(pill("0", "0", "Width", "Height"))
    m.geom(circle(P(19), plus("Height*0.5", P(1.5)), P(6), fill=False, comment="die Lupe"))
    m.geom(stroke(P(23.5), minus("Height*0.5", P(3)), P(28), minus("Height*0.5", P(7.5))))
    m.text_box(P(36), "Height*0.5", minus("Width", P(48)), "Height", locx="0", halign=0)
    four_points(m)
    category(m, "Wireframe;Control")
    return m


def rating():
    m = WM("rating", "Rating", T("Bewertung", "Rating", "Valoración", "Valutazione", "Évaluation"),
           T("Bewertung mit fünf Sternen; wie viele gefüllt sind, wählen Sie im Kontextmenü.",
             "A rating of five stars; choose how many are filled from the shortcut menu.",
             "Valoración de cinco estrellas; elija cuántas están rellenas en el menú contextual.",
             "Valutazione a cinque stelle; scegli quante sono piene dal menu di scelta rapida.",
             "Évaluation à cinq étoiles ; choisissez combien sont pleines dans le menu contextuel."),
           T("Bewertung, Sterne, Rezension, Punkte", "rating, stars, review, score", "valoración, estrellas, reseña, puntuación",
             "valutazione, stelle, recensione, punteggio", "évaluation, étoiles, avis, note"),
           "Bewertung 120 x 24 px: fünf Sterne (Umriss), gefüllt bis Prop.Stars (0 bis 5).  Visio: „Bewertung“ (SH-234, SH-240).", 120, 24)
    prop_num(m, "Stars", T("Sterne", "Stars", "Estrellas", "Stelle", "Étoiles"), T("Gefüllte Sterne (0 bis 5)", "Filled stars (0 to 5)",
                                                                                   "Estrellas rellenas (0 a 5)", "Stelle piene (da 0 a 5)",
                                                                                   "Étoiles pleines (0 à 5)"), 3)
    m.user("R", "MIN(MAX(ROUND(Prop.Stars,0),0),5)")
    act_numbers(m, "Stars", "Stars", T("Sterne", "Stars", "Estrellas", "Stelle", "Étoiles"), 5, "User.R", start=0)
    m.look(fill=DARK)
    for k in range(5):
        cx = (k + 0.5) / 5
        pts = []
        for j in range(10):
            a = math.pi / 2 + j * math.pi / 5
            r = 10 if j % 2 == 0 else 4.2
            pts.append((f"Width*{n(cx)}+User.P*{n(r * math.cos(a))}", f"Height*0.5+User.P*{n(r * math.sin(a) - 0.6)}"))
        m.geom(sec(poly(pts), nofill=True, comment=f"Stern {k + 1}: Umriss"))
        m.geom(sec(poly(pts), noline=True, noshow=f"User.R<{k + 1}", comment=f"Stern {k + 1}: gefüllt"))
    category(m, "Wireframe;Control")
    return m


def text_link():
    m = WM("text_link", "Text link", T("Textlink", "Text link", "Vínculo de texto", "Collegamento di testo", "Lien texte"),
           T("Ein unterstrichener Link im Text.", "An underlined link in the text.", "Un vínculo subrayado en el texto.",
             "Un collegamento sottolineato nel testo.", "Un lien souligné dans le texte."),
           T("Link, Hyperlink, Verknüpfung, unterstrichen", "link, hyperlink, underlined", "vínculo, hipervínculo, subrayado",
             "collegamento, link, sottolineato", "lien, hyperlien, souligné"),
           "Textlink 120 x 20 px, unterstrichen.  Visio: „Textlink“ (SH-234, SH-240).", 120, 20,
           text=T("Mehr erfahren", "Learn more", "Más información", "Scopri di più", "En savoir plus"))
    m.look(nofill=True, noline=True)
    m.char_rows = [{"Color": INK, "Size": "8 pt", "Style": "4"}]
    m.text_box("0", "Height*0.5", "Width", "Height", locx="0", halign=0)
    text_only(m)
    category(m, "Wireframe;Text")
    return m


def logo():
    m = WM("logo", "Logo", T("Logo", "Logo", "Logotipo", "Logo", "Logo"),
           T("Platzhalter für ein Logo.", "A placeholder for a logo.", "Marcador de posición para un logotipo.", "Segnaposto per un logo.",
             "Espace réservé pour un logo."),
           T("Logo, Marke, Firmenzeichen, Platzhalter", "logo, brand, trademark, placeholder", "logotipo, marca, marcador",
             "logo, marchio, segnaposto", "logo, marque, espace réservé"),
           "Logo-Platzhalter 120 x 48 px: Kasten mit Kreis und Text.  Visio: „Logo“ (SH-234, SH-240).", 120, 48,
           text=T("LOGO", "LOGO", "LOGO", "LOGO", "LOGO"))
    m.look(fill=PALE, size=10, bold=True)
    m.geom(box("0", "0", "Width", "Height", seed=1))
    m.geom(circle(P(24), "Height*0.5", P(13), fill=False, comment="das Zeichen"))
    m.text_box(plus("Width*0.5", P(20)), "Height*0.5", minus("Width", P(48)), "Height")
    four_points(m)
    category(m, "Wireframe;Text")
    return m


# ------------------------------------------------------------------------------- SH-232 / SH-236

def tabs():
    m = WM("tabs", "Tabs", T("Registerkarten", "Tabs", "Pestañas", "Schede", "Onglets"),
           T("Registerkarten nebeneinander, die aktive unterstrichen. Anzahl und aktive Karte stehen in den Shape-Daten und im Kontextmenü.",
             "Tabs side by side, the active one underlined. Count and active tab are in the shape data and the shortcut menu.",
             "Pestañas una al lado de otra, la activa subrayada. Número y pestaña activa en los datos de forma y el menú contextual.",
             "Schede affiancate, quella attiva sottolineata. Numero e scheda attiva nei dati forma e nel menu di scelta rapida.",
             "Onglets côte à côte, l'actif souligné. Nombre et onglet actif dans les données de forme et le menu contextuel."),
           T("Registerkarten, Reiter, Tabs, Register, Navigation", "tabs, tab bar, tab strip, navigation", "pestañas, fichas, navegación",
             "schede, tab, navigazione", "onglets, barre d'onglets, navigation"),
           "Registerkarten: 2 bis 8 Karten zu 100 px, 40 px hoch, die aktive fett mit einem Balken darunter; eine\n"
           "Grundlinie über die ganze Breite.  Visio: „Registerkarte“ (SH-232, SH-236).", None, 40)
    m.look(nofill=True)

    def draw(p, k, act, hide):
        p.look(fill=DARK, noline=True)
        p.char_rows = [{"Color": f"IF({act},{rgb(INK)},{rgb(MID)})", "Size": "8 pt", "Style": f"IF({act},1,0)"}]
        p.text_box("Width*0.5", "Height*0.5", "Width", "Height", margin=4)
        p.geom(sec(poly([(P(4), "0"), (minus("Width", P(4)), "0"), (minus("Width", P(4)), P(3)), (P(4), P(3))]), noline=True,
                   noshow=hide_or(hide, f"NOT({act})"), comment="der Balken unter der aktiven Karte"))

    bar(m, vertical=False, nmin=2, nmax=8, ndef=4, adef=1, size=100, labels=TABS, draw=draw,
        active_menu=T("Aktive Registerkarte", "Active tab", "Pestaña activa", "Scheda attiva", "Onglet actif"))
    m.geom(stroke("0", "0", "Width", "0", comment="die Grundlinie"))
    four_points(m)
    category(m, "Wireframe;Navigation")
    return m


def nav_horizontal():
    m = WM("nav_horizontal", "Horizontal navigation", T("Horizontale Navigation", "Horizontal navigation", "Navegación horizontal",
                                                        "Navigazione orizzontale", "Navigation horizontale"),
           T("Menüleiste mit Einträgen nebeneinander, der aktive dunkel. Anzahl und aktiver Eintrag in den Shape-Daten und im Kontextmenü.",
             "A menu bar with items side by side, the active one dark. Count and active item are in the shape data and the shortcut menu.",
             "Barra de menú con elementos en fila, el activo oscuro. Número y elemento activo en los datos de forma y el menú contextual.",
             "Barra dei menu con voci affiancate, quella attiva scura. Numero e voce attiva nei dati forma e nel menu di scelta rapida.",
             "Barre de menus avec des entrées côte à côte, l'active foncée. Nombre et entrée active dans les données de forme et le menu contextuel."),
           T("Navigation, Menüleiste, Menü, Hauptmenü, Navigationsleiste", "navigation, menu bar, menu, main menu, nav bar",
             "navegación, barra de menú, menú principal", "navigazione, barra dei menu, menu principale", "navigation, barre de menus, menu principal"),
           "Menüleiste: 2 bis 8 Einträge zu 100 px, 40 px hoch, der aktive dunkel mit weißer Schrift.\n"
           "Visio: „Horizontale Navigation“ (SH-232, SH-236).", None, 40)
    m.look(fill=PALE)

    def draw(p, k, act, hide):
        p.look(fill=DARK, noline=True)
        p.char_rows = [{"Color": f"IF({act},{rgb(WHITE)},{rgb(INK)})", "Size": "8 pt", "Style": "0"}]
        p.text_box("Width*0.5", "Height*0.5", "Width", "Height", margin=4)
        p.geom(sec(poly([(P(2), P(4)), (minus("Width", P(2)), P(4)), (minus("Width", P(2)), minus("Height", P(4))), (P(2), minus("Height", P(4)))]),
                   noline=True, noshow=hide_or(hide, f"NOT({act})"), comment="der aktive Eintrag"))

    bar(m, vertical=False, nmin=2, nmax=8, ndef=5, adef=1, size=100, labels=NAV, draw=draw,
        active_menu=T("Aktiver Eintrag", "Active item", "Elemento activo", "Voce attiva", "Entrée active"))
    m.geom(box("0", "0", "Width", "Height", seed=0))
    four_points(m)
    category(m, "Wireframe;Navigation")
    return m


def nav_vertical():
    m = WM("nav_vertical", "Vertical navigation", T("Vertikale Navigation", "Vertical navigation", "Navegación vertical",
                                                    "Navigazione verticale", "Navigation verticale"),
           T("Menü mit Einträgen untereinander, der aktive dunkel. Anzahl und aktiver Eintrag in den Shape-Daten und im Kontextmenü.",
             "A menu with items in a column, the active one dark. Count and active item are in the shape data and the shortcut menu.",
             "Menú con elementos en columna, el activo oscuro. Número y elemento activo en los datos de forma y el menú contextual.",
             "Menu con voci in colonna, quella attiva scura. Numero e voce attiva nei dati forma e nel menu di scelta rapida.",
             "Menu avec des entrées en colonne, l'active foncée. Nombre et entrée active dans les données de forme et le menu contextuel."),
           T("Navigation, Seitenleiste, Menü, Seitenmenü, Sidebar", "navigation, sidebar, menu, side menu", "navegación, barra lateral, menú",
             "navigazione, barra laterale, menu", "navigation, barre latérale, menu"),
           "Seitenmenü: 2 bis 8 Einträge zu 40 px untereinander, 200 px breit, der aktive dunkel.\n"
           "Visio: „Vertikale Navigation“ (SH-236).", 200, None)
    m.look(fill=WHITE)

    def draw(p, k, act, hide):
        p.look(fill=DARK, noline=True)
        p.char_rows = [{"Color": f"IF({act},{rgb(WHITE)},{rgb(INK)})", "Size": "8 pt", "Style": "0"}]
        p.text_box(P(12), "Height*0.5", minus("Width", P(16)), "Height", locx="0", halign=0)
        p.geom(sec(poly([(P(4), P(2)), (minus("Width", P(4)), P(2)), (minus("Width", P(4)), minus("Height", P(2))), (P(4), minus("Height", P(2)))]),
                   noline=True, noshow=hide_or(hide, f"NOT({act})"), comment="der aktive Eintrag"))

    bar(m, vertical=True, nmin=2, nmax=8, ndef=5, adef=1, size=40, labels=NAV, draw=draw, extra=(4, 4),
        active_menu=T("Aktiver Eintrag", "Active item", "Elemento activo", "Voce attiva", "Entrée active"))
    m.geom(box("0", "0", "Width", "Height", seed=2))
    four_points(m)
    category(m, "Wireframe;Navigation")
    return m


def breadcrumb():
    m = WM("breadcrumb", "Breadcrumb", T("Brotkrumen", "Breadcrumb", "Ruta de navegación", "Percorso di navigazione", "Fil d'Ariane"),
           T("Pfad von der Startseite zur aktuellen Seite. Die Zahl der Stufen steht in den Shape-Daten.",
             "The path from the home page to the current page. The number of levels is in the shape data.",
             "La ruta desde la página de inicio hasta la actual. El número de niveles está en los datos de forma.",
             "Il percorso dalla home page alla pagina corrente. Il numero di livelli è nei dati forma.",
             "Le chemin de la page d'accueil à la page actuelle. Le nombre de niveaux est dans les données de forme."),
           T("Brotkrumen, Pfad, Breadcrumb, Navigation, Ebene", "breadcrumb, path, trail, navigation, level", "ruta de navegación, migas de pan, ruta",
             "percorso, briciole di pane, breadcrumb, navigazione", "fil d'Ariane, chemin, navigation, niveau"),
           "Brotkrumen: 2 bis 6 Stufen zu 120 px, getrennt durch einen Winkel, die letzte (aktuelle) fett.\n"
           "Visio: „Breadcrumb“ (SH-232, SH-236).", None, 24)
    m.look(nofill=True, noline=True)

    def draw(p, k, act, hide):
        last = f"Sheet.1!User.N={k}"
        p.look(nofill=True)
        p.char_rows = [{"Color": INK, "Size": "8 pt", "Style": f"IF({last},1,4)"}]
        p.text_box("0", "Height*0.5", minus("Width", P(16)), "Height", locx="0", halign=0)
        p.geom(chevron(minus("Width", P(8)), "Height*0.5", P(4), "right", noshow=hide_or(hide, last), comment="der Winkel zur nächsten Stufe"))

    bar(m, vertical=False, nmin=2, nmax=6, ndef=4, adef=1, size=120, labels=CRUMBS, draw=draw, active=False,
        count_prompt=T("Zahl der Stufen (2 bis 6)", "Number of levels (2 to 6)", "Número de niveles (de 2 a 6)", "Numero di livelli (da 2 a 6)",
                       "Nombre de niveaux (2 à 6)"))
    text_only(m)
    category(m, "Wireframe;Navigation")
    return m


def pagination():
    m = WM("pagination", "Pagination", T("Seitenzahlen", "Pagination", "Paginación", "Paginazione", "Pagination"),
           T("Seitenzahlen mit Pfeilen, die aktuelle Seite dunkel. Seitenzahl und aktuelle Seite in den Shape-Daten und im Kontextmenü.",
             "Page numbers with arrows, the current page dark. Number of pages and current page are in the shape data and the shortcut menu.",
             "Números de página con flechas, la actual oscura. Páginas y página actual en los datos de forma y el menú contextual.",
             "Numeri di pagina con frecce, la corrente scura. Pagine e pagina corrente nei dati forma e nel menu di scelta rapida.",
             "Numéros de page avec flèches, la page actuelle foncée. Pages et page actuelle dans les données de forme et le menu contextuel."),
           T("Seitenzahlen, Paginierung, Seiten, blättern, weiter", "pagination, page numbers, pages, paging, next",
             "paginación, números de página, páginas, siguiente", "paginazione, numeri di pagina, pagine, successiva",
             "pagination, numéros de page, pages, suivant"),
           "Seitenzahlen: 3 bis 9 Felder zu 32 px zwischen zwei Pfeilen (je 32 px), die aktuelle Seite dunkel.\n"
           "Visio: „Paginierung“ (SH-232, SH-236).", None, 32)
    m.look(nofill=True)

    def draw(p, k, act, hide):
        p.look(fill=pick(act, DARK, WHITE))
        p.char_rows = [{"Color": f"IF({act},{rgb(WHITE)},{rgb(INK)})", "Size": "8 pt", "Style": "0"}]
        p.text_box("Width*0.5", "Height*0.5", "Width", "Height")
        p.geom(box(P(3), P(3), minus("Width", P(3)), minus("Height", P(3)), seed=k, noshow=hide))

    bar(m, vertical=False, nmin=3, nmax=9, ndef=5, adef=2, size=32, labels=nums(1, 9), draw=draw, extra=(32, 32),
        active_menu=T("Aktuelle Seite", "Current page", "Página actual", "Pagina corrente", "Page actuelle"),
        count_prompt=T("Zahl der Seiten (3 bis 9)", "Number of pages (3 to 9)", "Número de páginas (de 3 a 9)", "Numero di pagine (da 3 a 9)",
                       "Nombre de pages (3 à 9)"))
    m.geom(chevron(P(16), "Height*0.5", P(5), "left", comment="zurück"))
    m.geom(chevron(minus("Width", P(16)), "Height*0.5", P(5), "right", comment="weiter"))
    text_only(m)
    category(m, "Wireframe;Navigation")
    return m


def nav_top():
    m = WM("nav_top", "Top app bar", T("Navigationsleiste oben", "Top app bar", "Barra superior", "Barra superiore", "Barre supérieure"),
           T("Leiste oben in einer App: Zurück, Titel und Menü.", "The bar at the top of an app: back, title and menu.",
             "La barra superior de una aplicación: atrás, título y menú.", "La barra in alto di un'app: indietro, titolo e menu.",
             "La barre en haut d'une application : retour, titre et menu."),
           T("Navigationsleiste, Titelleiste, App-Leiste, oben, Kopf", "app bar, top bar, title bar, header, navigation",
             "barra superior, barra de título, encabezado", "barra superiore, barra del titolo, intestazione", "barre supérieure, barre de titre, en-tête"),
           "Leiste oben 360 x 56 px: Pfeil zurück links, Titel in der Mitte, drei Punkte rechts (Teil Ink).\n"
           "Visio: „Navigationsleiste oben“ (SH-232).", 360, 56, text=T("Titel", "Title", "Título", "Titolo", "Titre"))
    m.look(fill=PALE, size=9, bold=True)
    m.cell("DisplayMode", "1")
    m.geom(box("0", "0", "Width", "Height", seed=3))
    m.text_box("Width*0.5", "Height*0.5", minus("Width", P(112)), "Height")
    four_points(m)
    category(m, "Wireframe;Navigation")
    p = WPart("Ink")
    p.look(fill=LINE, line=LINE, weight=1.25)
    p.geom(sec([moveto(P(30), "Height*0.5"), lineto(P(16), "Height*0.5")] + [moveto(P(22), plus("Height*0.5", P(6))), lineto(P(16), "Height*0.5"),
               lineto(P(22), minus("Height*0.5", P(6)))], nofill=True, comment="zurück"))
    for d in (-6, 0, 6):
        p.geom(circle(minus("Width", P(20)), plus("Height*0.5", P(d)), P(1.6), line=False))
    m.part(p)
    return m


def status_bar():
    m = WM("status_bar", "Status bar", T("Statusleiste", "Status bar", "Barra de estado", "Barra di stato", "Barre d'état"),
           T("Statusleiste eines Telefons: Uhrzeit, Empfang, WLAN und Akku.", "A phone's status bar: time, signal, Wi-Fi and battery.",
             "La barra de estado de un teléfono: hora, señal, wifi y batería.", "La barra di stato di un telefono: ora, segnale, Wi-Fi e batteria.",
             "La barre d'état d'un téléphone : heure, réseau, Wi-Fi et batterie."),
           T("Statusleiste, Uhrzeit, Akku, Empfang, Telefon", "status bar, time, battery, signal, phone", "barra de estado, hora, batería, señal",
             "barra di stato, ora, batteria, segnale", "barre d'état, heure, batterie, réseau"),
           "Statusleiste 360 x 24 px: Uhrzeit links (Text), Empfang, WLAN und Akku rechts (Teil Ink).\n"
           "Visio: „Statusleiste“ (SH-232).", 360, 24, text=T("9:41", "9:41", "9:41", "9:41", "9:41"))
    m.look(nofill=True, noline=True, size=7, bold=True)
    m.cell("DisplayMode", "1")
    m.text_box(P(16), "Height*0.5", P(80), "Height", locx="0", halign=0)
    text_only(m)
    category(m, "Wireframe;Navigation")
    p = WPart("Ink")
    p.look(fill=LINE, weight=1)
    x = 76
    for k in range(4):
        h = 3 + 2 * k
        x0 = f"Width-User.P*{n(x - 4 * k)}"
        p.geom(sec(poly([(x0, minus("Height*0.5", P(5))), (plus(x0, P(2.6)), minus("Height*0.5", P(5))),
                        (plus(x0, P(2.6)), plus(minus("Height*0.5", P(5)), P(h))), (x0, plus(minus("Height*0.5", P(5)), P(h)))]), noline=True))
    for r in (2.5, 5.5, 8.5):
        p.geom(sec([moveto(minus("Width", P(48 + r * 0.7071)), plus(minus("Height*0.5", P(5)), P(r * 0.7071))),
                    arcto(minus("Width", P(48 - r * 0.7071)), plus(minus("Height*0.5", P(5)), P(r * 0.7071)), P(-r * (1 - 0.7071)))],
                   nofill=True))
    p.geom(sec(poly([(minus("Width", P(36)), minus("Height*0.5", P(5))), (minus("Width", P(16)), minus("Height*0.5", P(5))),
                     (minus("Width", P(16)), plus("Height*0.5", P(5))), (minus("Width", P(36)), plus("Height*0.5", P(5)))]), nofill=True,
               comment="der Akku"))
    p.geom(sec(poly([(minus("Width", P(34)), minus("Height*0.5", P(3))), (minus("Width", P(22)), minus("Height*0.5", P(3))),
                     (minus("Width", P(22)), plus("Height*0.5", P(3))), (minus("Width", P(34)), plus("Height*0.5", P(3)))]), noline=True))
    m.part(p)
    return m


def nav_bottom():
    m = WM("nav_bottom", "Bottom navigation", T("Navigationsleiste unten", "Bottom navigation", "Barra de navegación inferior",
                                                "Barra di navigazione inferiore", "Barre de navigation inférieure"),
           T("Leiste unten in einer App: Symbole mit Beschriftung, das aktive dunkel. Anzahl und aktives Ziel in den Shape-Daten und im Kontextmenü.",
             "The bar at the bottom of an app: icons with labels, the active one dark. Count and active destination are in the shape data and the shortcut menu.",
             "La barra inferior de una aplicación: iconos con etiqueta, el activo oscuro. Número y destino activo en los datos de forma y el menú contextual.",
             "La barra in basso di un'app: icone con etichetta, quella attiva scura. Numero e destinazione attiva nei dati forma e nel menu di scelta rapida.",
             "La barre en bas d'une application : icônes avec libellé, l'active foncée. Nombre et destination active dans les données de forme et le menu contextuel."),
           T("Navigationsleiste, Tab-Leiste, unten, App, Ziele", "bottom navigation, tab bar, bottom bar, app, destinations",
             "barra inferior, barra de pestañas, aplicación", "barra inferiore, barra delle schede, app", "barre inférieure, barre d'onglets, application"),
           "Leiste unten: 3 bis 5 Ziele zu 72 px, 56 px hoch; je ein Symbolplatz und eine Beschriftung, das aktive\n"
           "gefüllt und fett.  Visio: „Navigationsleiste unten“ (SH-232).", None, 56)
    m.look(fill=PALE)

    def draw(p, k, act, hide):
        p.look(fill=DARK, weight=1)
        p.char_rows = [{"Color": f"IF({act},{rgb(INK)},{rgb(MID)})", "Size": "7 pt", "Style": f"IF({act},1,0)"}]
        p.text_box("Width*0.5", P(12), "Width", P(18))
        y0, y1 = minus("Height", P(30)), minus("Height", P(10))
        x0, x1 = minus("Width*0.5", P(10)), plus("Width*0.5", P(10))
        p.geom(sec(poly([(x0, y0), (x1, y0), (x1, y1), (x0, y1)]), nofill=True, noshow=hide_or(hide, act), comment="das Symbol"))
        p.geom(sec(poly([(x0, y0), (x1, y0), (x1, y1), (x0, y1)]), noshow=hide_or(hide, f"NOT({act})"), comment="das Symbol des aktiven Ziels"))

    bar(m, vertical=False, nmin=3, nmax=5, ndef=4, adef=1, size=90, labels=APPBAR, draw=draw,
        active_menu=T("Aktives Ziel", "Active destination", "Destino activo", "Destinazione attiva", "Destination active"))
    m.geom(box("0", "0", "Width", "Height", seed=1))
    four_points(m)
    category(m, "Wireframe;Navigation")
    return m


# ------------------------------------------------------------------------------- per folder

def masters(folder):
    """the masters this module gives the folder, in order (mobile and web share their copies)"""
    controls = lambda: [button(), checkbox(), radio_group(), toggle(), slider(), combo_box(), search_bar()]
    texts = lambda: [title(), paragraph(), text_field(), form_input(), text_link(), logo(), rating()]
    if folder == "wf_mobile_nav":
        return [nav_top(), nav_bottom(), status_bar(), tabs(), pagination()], {}
    if folder == "wf_web_nav":
        return [nav_horizontal(), nav_vertical(), breadcrumb(), tabs(), pagination()], {}
    if folder in ("wf_mobile_controls", "wf_web_controls"):
        return controls(), {}
    if folder in ("wf_mobile_text", "wf_web_text"):
        return texts(), {}
    return [], {}

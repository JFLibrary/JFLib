#!/usr/bin/env python3
# wf_controls2.py -- (JD39) the controls of the wireframe stencils beyond wf_controls.py (SH-233 Mobile
# Steuerelemente, SH-239 Websteuerelemente): colour, date and time pickers, captcha, check box group,
# single option button, number input, progress bar, hamburger button and menu, on-screen keyboard,
# range sliders, a percent slider and a tree list.  Used by make_wireframe.py (masters(folder)); not a
# generator itself.  The look, the units and the mechanics: wf_common.py, wf_controls.py.
#
# Columns of text (calendar days, keyboard rows) are one text with tabs: DefaultTabStop is the width
# of a column, so the tabs line the entries up in Visio and in JFDiagrammer alike.

from wf_common import (WM, WPart, T, P, px, q, n, LANGS, plus, minus, box, stroke, strokes, circle, pill, tri, chevron, cross,
                       sec, poly, moveto, lineto, arcto, hide_or, rgb, pick, prop_list, prop_bool, prop_num, act_list,
                       act_numbers, act_toggle, control, four_points, category, cells5,
                       INK, LINE, MID, SOFT, PALE, WHITE, DARK)
from wf_controls import text_only, bar, OPTIONS, COUNT_L, ACTIVE_L
import wf_controls as c

OPEN_L = T("Aufgeklappt", "Open", "Abierto", "Aperto", "Ouvert")
OPEN_P = T("Ob die Auswahl aufgeklappt ist", "Whether the picker is open", "Si el selector está abierto", "Se il selettore è aperto",
           "Si le sélecteur est ouvert")


def rect_rows(x0, y0, x1, y1):
    return poly([(x0, y0), (x1, y0), (x1, y1), (x0, y1)])


def plain(p):
    """an invisible box (a part that only carries text)"""
    p.geom(sec(rect_rows("0", "0", "Width", "Height"), nofill=True, noline=True))


def open_part(m, name, text, x, y, w, h, look=None):
    """a part shown while Prop.Open is on (the opened list or panel below a field)"""
    p = WPart(name, text=text)
    p.place(x, y, w, h)
    (look or (lambda q: q.look()))(p)
    p.cell("HideText", "NOT(Sheet.1!Prop.Open)")
    m.part(p)
    return p, "NOT(Sheet.1!Prop.Open)"


def field_master(m, icon):
    """the field of a picker: box, text on the left, an icon section on the right, Prop.Open"""
    prop_bool(m, "Open", OPEN_L, OPEN_P)
    act_toggle(m, "Open", "Open", OPEN_L)
    m.look()
    m.cell("DisplayMode", "1")
    m.geom(box("0", "0", "Width", "Height", seed=2))
    m.geom(*icon)
    m.text_box(P(10), "Height*0.5", minus("Width", P(46)), "Height", locx="0", halign=0)
    four_points(m)
    category(m, "Wireframe;Control")


# ------------------------------------------------------------------------------- pickers

def color_picker():
    m = WM("color_picker", "Colour picker", T("Farbauswahl", "Colour picker", "Selector de color", "Selettore colore", "Sélecteur de couleur"),
           T("Ein Feld mit Farbfeld und Wert; aufgeklappt zeigt es eine Farbpalette. Aufklappen im Kontextmenü.",
             "A field with a swatch and a value; opened, it shows a palette. Open it from the shortcut menu.",
             "Un campo con muestra y valor; abierto muestra una paleta. Ábralo en el menú contextual.",
             "Un campo con campione e valore; aperto mostra una tavolozza. Aprilo dal menu di scelta rapida.",
             "Un champ avec échantillon et valeur ; ouvert, il montre une palette. Ouvrez-le dans le menu contextuel."),
           T("Farbe, Farbauswahl, Palette, Farbwähler", "colour, color picker, palette, swatch", "color, selector, paleta",
             "colore, selettore, tavolozza", "couleur, sélecteur, palette"),
           "Farbauswahl 200 x 40 px: Farbfeld (Teil Swatch), Wert, Pfeil; aufgeklappt (Prop.Open) eine Palette aus vier\n"
           "Graustufen-Reihen darunter (Teile Panel, Row1 bis Row4).  Visio: „Farbauswahl“ (SH-233, SH-239).", 200, 40,
           text=T("#7F7F7F", "#7F7F7F", "#7F7F7F", "#7F7F7F", "#7F7F7F"))
    field_master(m, [chevron(minus("Width", P(16)), "Height*0.5", P(5), "down")])
    m.text_box(P(40), "Height*0.5", minus("Width", P(76)), "Height", locx="0", halign=0)
    s = WPart("Swatch")
    s.look(fill=MID)
    s.geom(box(P(8), minus("Height*0.5", P(12)), P(32), plus("Height*0.5", P(12)), seed=1))
    m.part(s)
    pw, ph = 6 * 28 + 16, 4 * 28 + 16
    pnl, hide = open_part(m, "Panel", None, f"Sheet.1!User.P*{pw / 2}", f"-Sheet.1!User.P*{ph / 2 + 4}", f"Sheet.1!User.P*{pw}",
                          f"Sheet.1!User.P*{ph}")
    pnl.geom(box("0", "0", "Width", "Height", seed=3, noshow=hide))
    for r, fill in enumerate((PALE, SOFT, MID, DARK)):
        row = WPart(f"Row{r + 1}")
        row.place(f"Sheet.1!User.P*{pw / 2}", f"-Sheet.1!User.P*{4 + 8 + 14 + 28 * r}", f"Sheet.1!User.P*{pw - 16}", "Sheet.1!User.P*28")
        row.look(fill=fill, line=LINE if r < 3 else DARK)
        for k in range(6):
            row.geom(sec(rect_rows(f"Width*{n(k / 6)}+User.P*2", P(2), f"Width*{n((k + 1) / 6)}-User.P*2", minus("Height", P(2))), noshow=hide))
        m.part(row)
    return m


DATE = T("05.12.2026", "5 Dec 2026", "05/12/2026", "05/12/2026", "05/12/2026")
MONTH = T("Dezember 2026", "December 2026", "Diciembre 2026", "Dicembre 2026", "Décembre 2026")
WEEK = T("Mo\tDi\tMi\tDo\tFr\tSa\tSo", "Mo\tTu\tWe\tTh\tFr\tSa\tSu", "Lu\tMa\tMi\tJu\tVi\tSá\tDo", "Lu\tMa\tMe\tGi\tVe\tSa\tDo",
         "Lu\tMa\tMe\tJe\tVe\tSa\tDi")
# December 2026 starts on a Tuesday: the first row begins with 30 November, the last ends with 3 January
# (a text must not begin with a tab: the source format trims its values)
DAYS = "\n".join("\t".join(str(d) for d in row) for row in
                 [[30] + list(range(1, 7))] + [list(range(s, s + 7)) for s in (7, 14, 21)] + [[28, 29, 30, 31, 1, 2, 3]])


def date_picker():
    m = WM("date_picker", "Date picker", T("Datumsauswahl", "Date picker", "Selector de fecha", "Selettore data", "Sélecteur de date"),
           T("Ein Datumsfeld; aufgeklappt zeigt es einen Monatskalender. Aufklappen im Kontextmenü.",
             "A date field; opened, it shows a month calendar. Open it from the shortcut menu.",
             "Un campo de fecha; abierto muestra un calendario mensual. Ábralo en el menú contextual.",
             "Un campo data; aperto mostra un calendario mensile. Aprilo dal menu di scelta rapida.",
             "Un champ de date ; ouvert, il montre un calendrier du mois. Ouvrez-le dans le menu contextuel."),
           T("Datum, Datumsauswahl, Kalender, Tag", "date, date picker, calendar, day", "fecha, selector, calendario, día",
             "data, selettore, calendario, giorno", "date, sélecteur, calendrier, jour"),
           "Datumsauswahl 200 x 40 px mit Kalendersymbol; aufgeklappt (Prop.Open) ein Monat darunter: Kopf mit Pfeilen\n"
           "(Teil Calendar), Wochentage und Tage als Text mit Tabulatoren (Teile Weekdays, Days, Spalten 32 px), der\n"
           "gewählte Tag mit Ring (Teil Ring).  Visio: „Datumsauswahl“ (SH-233, SH-239).", 200, 40, text=DATE)
    x = minus("Width", P(20))
    y = "Height*0.5"
    field_master(m, [sec(rect_rows(minus(x, P(8)), minus(y, P(7)), plus(x, P(8)), plus(y, P(6))), nofill=True, comment="das Kalendersymbol"),
                     strokes([(minus(x, P(8)), plus(y, P(2)), plus(x, P(8)), plus(y, P(2))), (minus(x, P(4)), plus(y, P(4)), minus(x, P(4)), plus(y, P(9))),
                              (plus(x, P(4)), plus(y, P(4)), plus(x, P(4)), plus(y, P(9)))])])
    w, h = 7 * 32 + 16, 236
    cal, hide = open_part(m, "Calendar", MONTH, f"Sheet.1!User.P*{w / 2}", f"-Sheet.1!User.P*{h / 2 + 4}", f"Sheet.1!User.P*{w}",
                          f"Sheet.1!User.P*{h}", look=lambda p: p.look(bold=True))
    cal.geom(box("0", "0", "Width", "Height", seed=1, noshow=hide))
    cal.geom(chevron(P(20), minus("Height", P(20)), P(5), "left", noshow=hide), chevron(minus("Width", P(20)), minus("Height", P(20)), P(5), "right", noshow=hide))
    cal.text_box("Width*0.5", minus("Height", P(20)), minus("Width", P(64)), P(28))
    for name, text, top, rows, bold in (("Weekdays", WEEK, 44, 1, True), ("Days", {l: DAYS for l in LANGS}, 72, 5, False)):
        p = WPart(name, text=text)
        hh = rows * 28
        p.place(f"Sheet.1!User.P*{w / 2}", f"-Sheet.1!User.P*{4 + top + hh / 2}", f"Sheet.1!User.P*{w}", f"Sheet.1!User.P*{hh}")
        p.look(nofill=True, noline=True, size=7, bold=bold, text=MID if bold else INK)
        p.cell("HideText", hide)
        p.text_box("0", "Height", "Width", "Height", locx="0", locy="TxtHeight", valign=0, halign=0)
        p.cell("LeftMargin", P(18))
        p.cell("DefaultTabStop", P(32))
        p.para_rows = [{"HorzAlign": "0", "SpLine": "-200%", "SpBefore": "0 pt", "SpAfter": "0 pt"}]
        plain(p)
        m.part(p)
    r = WPart("Ring")
    r.place(f"Sheet.1!User.P*{8 + 32 * 5 + 14}", f"-Sheet.1!User.P*{4 + 72 + 10}", "Sheet.1!User.P*24", "Sheet.1!User.P*24")
    r.look(nofill=True, line=DARK, weight=1.5)
    r.geom(circle("Width*0.5", "Height*0.5", "Width*0.5", fill=False, noshow=hide, comment="der gewählte Tag (5.)"))
    m.part(r)
    return m


def time_picker():
    m = WM("time_picker", "Time picker", T("Zeitauswahl", "Time picker", "Selector de hora", "Selettore ora", "Sélecteur d'heure"),
           T("Ein Zeitfeld; aufgeklappt zeigt es Räder für Stunden und Minuten. Aufklappen im Kontextmenü.",
             "A time field; opened, it shows wheels for hours and minutes. Open it from the shortcut menu.",
             "Un campo de hora; abierto muestra ruedas de horas y minutos. Ábralo en el menú contextual.",
             "Un campo ora; aperto mostra le rotelle di ore e minuti. Aprilo dal menu di scelta rapida.",
             "Un champ d'heure ; ouvert, il montre des roues pour les heures et les minutes. Ouvrez-le dans le menu contextuel."),
           T("Uhrzeit, Zeit, Zeitauswahl, Uhr, Stunde", "time, time picker, clock, hour", "hora, selector, reloj", "ora, selettore, orologio",
             "heure, sélecteur, horloge"),
           "Zeitauswahl 160 x 40 px mit Uhrsymbol; aufgeklappt (Prop.Open) zwei Räder darunter (Teile Wheel, Band,\n"
           "Hours, Minutes).  Visio: „Zeitauswahl“ (SH-233, SH-239).", 160, 40, text=T("14:30", "2:30 pm", "14:30", "14:30", "14:30"))
    x, y = minus("Width", P(20)), "Height*0.5"
    field_master(m, [circle(x, y, P(8), fill=False, comment="das Uhrsymbol"), strokes([(x, y, x, plus(y, P(5))), (x, y, plus(x, P(4)), y)])])
    w, h = 160, 120
    wh, hide = open_part(m, "Wheel", None, f"Sheet.1!User.P*{w / 2}", f"-Sheet.1!User.P*{h / 2 + 4}", f"Sheet.1!User.P*{w}", f"Sheet.1!User.P*{h}")
    wh.geom(box("0", "0", "Width", "Height", seed=2, noshow=hide))
    b = WPart("Band")
    b.place(f"Sheet.1!User.P*{w / 2}", f"-Sheet.1!User.P*{h / 2 + 4}", f"Sheet.1!User.P*{w - 16}", "Sheet.1!User.P*28")
    b.look(fill=PALE, noline=True)
    b.geom(sec(rect_rows("0", "0", "Width", "Height"), noline=True, noshow=hide))
    m.part(b)
    for name, text, cx in (("Hours", T("13\n14\n15", "1\n2\n3", "13\n14\n15", "13\n14\n15", "13\n14\n15"), 44),
                           ("Minutes", {l: "29\n30\n31" for l in LANGS}, 116)):
        p = WPart(name, text=text)
        p.place(f"Sheet.1!User.P*{cx}", f"-Sheet.1!User.P*{h / 2 + 4}", "Sheet.1!User.P*48", f"Sheet.1!User.P*{h - 16}")
        p.look(nofill=True, noline=True, size=9)
        p.cell("HideText", hide)
        p.text_box("Width*0.5", "Height*0.5", "Width", "Height")
        p.para_rows = [{"HorzAlign": "1", "SpLine": "-230%", "SpBefore": "0 pt", "SpAfter": "0 pt"}]
        plain(p)
        m.part(p)
    return m


def captcha():
    m = WM("captcha", "Captcha", T("Captcha", "Captcha", "Captcha", "Captcha", "Captcha"),
           T("Ein Captcha: verzerrte Zeichen, neu laden und ein Feld für die Eingabe.", "A captcha: distorted characters, reload and a field to type them.",
             "Un captcha: caracteres distorsionados, recargar y un campo para escribirlos.", "Un captcha: caratteri distorti, ricarica e un campo per digitarli.",
             "Un captcha : caractères déformés, recharger et un champ pour les saisir."),
           T("Captcha, Sicherheit, Prüfung, Roboter, Zeichen", "captcha, security, check, robot, characters", "captcha, seguridad, robot, caracteres",
             "captcha, sicurezza, robot, caratteri", "captcha, sécurité, robot, caractères"),
           "Captcha 240 x 112 px: Bild mit verzerrten Zeichen (Teil Image), Neu-laden-Pfeil, Eingabefeld (Teil Field).\n"
           "Kein Logo eines Dienstes.  Visio: „Captcha“ (SH-233, SH-239).", 240, 112)
    m.look(fill=PALE)
    m.cell("DisplayMode", "1")
    m.geom(box("0", "0", "Width", "Height", seed=1))
    x, y = minus("Width", P(28)), minus("Height", P(32))
    r = 8
    m.geom(sec([moveto(x, plus(y, P(r))), arcto(minus(x, P(r)), y, P(r * 0.2929)), arcto(x, minus(y, P(r)), P(r * 0.2929)),
                arcto(plus(x, P(r)), y, P(r * 0.2929))], nofill=True, comment="neu laden: drei Viertel eines Kreises"))
    m.geom(sec(poly([(plus(x, P(r - 3.5)), minus(y, P(1.5))), (plus(x, P(r)), plus(y, P(2.5))), (plus(x, P(r + 3.5)), minus(y, P(1.5)))], close=False),
               nofill=True, comment="die Spitze"))
    text_only(m)
    four_points(m)
    category(m, "Wireframe;Control")
    i = WPart("Image", text={l: "x7Kp2" for l in LANGS})
    i.place("Sheet.1!User.P*88", "Sheet.1!Height-Sheet.1!User.P*32", "Sheet.1!User.P*160", "Sheet.1!User.P*48")
    i.look(fill=SOFT, size=14, bold=True)
    i.char_rows = [{"Color": INK, "Size": "14 pt", "Style": "3"}]
    i.geom(box("0", "0", "Width", "Height", seed=2))
    i.geom(sec([moveto(P(6), "Height*0.4"), arcto("Width*0.35", "Height*0.6", P(-6)), arcto("Width*0.7", "Height*0.35", P(6)),
                arcto(minus("Width", P(6)), "Height*0.65", P(-6))], nofill=True, comment="eine Störlinie"))
    i.text_box("Width*0.5", "Height*0.5", "Width", "Height")
    m.part(i)
    f = WPart("Field", text=T("Zeichen eingeben", "Type the characters", "Escriba los caracteres", "Digita i caratteri", "Saisissez les caractères"))
    f.place("Sheet.1!Width*0.5", "Sheet.1!User.P*24", "Sheet.1!Width-Sheet.1!User.P*16", "Sheet.1!User.P*32")
    f.look(text=MID)
    f.geom(box("0", "0", "Width", "Height", seed=0))
    f.text_box(P(10), "Height*0.5", minus("Width", P(20)), "Height", locx="0", halign=0)
    m.part(f)
    return m


# ------------------------------------------------------------------------------- options and values

CHECK = [(2.8, 0.6), (6.4, -3.4), (13.0, 3.4), (11.8, 4.6), (6.4, -1.0), (4.0, 1.8)]


def check_poly(x0, cy, noshow):
    """a filled check mark in a box of 16 px whose left edge is x0"""
    return sec(poly([(plus(x0, P(dx)), plus(cy, P(dy))) for dx, dy in CHECK]), noline=True, noshow=noshow, comment="das Häkchen")


def checkbox_group():
    m = WM("checkbox_group", "Check box group", T("Kontrollkästchengruppe", "Check box group", "Grupo de casillas", "Gruppo di caselle di controllo",
                                                  "Groupe de cases à cocher"),
           T("Kontrollkästchen untereinander, jedes für sich an oder aus. Anzahl in den Shape-Daten, Haken im Kontextmenü.",
             "Check boxes in a column, each on or off. Count in the shape data, ticks in the shortcut menu.",
             "Casillas en columna, cada una activada o no. Número en los datos de forma, marcas en el menú contextual.",
             "Caselle in colonna, ciascuna attiva o no. Numero nei dati forma, spunte nel menu di scelta rapida.",
             "Cases à cocher en colonne, chacune cochée ou non. Nombre dans les données de forme, coches dans le menu contextuel."),
           T("Kontrollkästchen, Gruppe, Mehrfachauswahl, Checkbox, Liste", "check boxes, group, multiple choice, checklist",
             "casillas, grupo, selección múltiple", "caselle, gruppo, scelta multipla", "cases à cocher, groupe, choix multiple"),
           "Kontrollkästchengruppe: 2 bis 8 Kästchen untereinander (je 160 x 28 px), jedes mit eigenem Haken (Prop.C1 bis C8,\n"
           "Kontextmenü).  Visio: „Kontrollkästchen“ (die Gruppe, SH-233, SH-239).", 160, None)
    m.look(nofill=True, noline=True)
    for k in range(1, 9):
        prop_bool(m, f"C{k}", OPTIONS[k - 1], T(f"Ob Option {k} angekreuzt ist", f"Whether option {k} is ticked", f"Si la opción {k} está marcada",
                                                 f"Se l'opzione {k} è spuntata", f"Si l'option {k} est cochée"),
                  "TRUE" if k in (1, 3) else "FALSE", invisible=f"User.N<{k}")

    def draw(p, k, act, hide):
        p.look(fill=DARK)
        cy = "Height*0.5"
        p.geom(box("0", minus(cy, P(8)), P(16), plus(cy, P(8)), seed=k, fill=False, noshow=hide))
        p.geom(check_poly("0", cy, hide_or(hide, f"NOT(Sheet.1!Prop.C{k})")))
        p.text_box(P(24), cy, minus("Width", P(24)), "Height", locx="0", halign=0)
        p.char_rows = [{"Color": INK, "Size": "8 pt", "Style": "0"}]

    bar(m, vertical=True, nmin=2, nmax=8, ndef=3, adef=1, size=28, labels=OPTIONS, draw=draw, active=False)
    for k in range(1, 9):
        act_toggle(m, f"C{k}", f"C{k}", OPTIONS[k - 1], disabled=f"User.N<{k}")
    text_only(m)
    category(m, "Wireframe;Control")
    return m


def radio_single():
    m = WM("radio", "Option button", T("Optionsfeld", "Option button", "Botón de opción", "Pulsante di opzione", "Case d'option"),
           T("Ein Optionsfeld mit Beschriftung, gewählt oder nicht (Kontextmenü).", "An option button with its label, chosen or not (shortcut menu).",
             "Un botón de opción con su etiqueta, elegido o no (menú contextual).", "Un pulsante di opzione con etichetta, scelto o no (menu di scelta rapida).",
             "Une case d'option avec son libellé, choisie ou non (menu contextuel)."),
           T("Optionsfeld, Radiobutton, Auswahl, Option", "option button, radio button, choice, option", "botón de opción, radio, elección",
             "pulsante di opzione, radio, scelta", "case d'option, bouton radio, choix"),
           "Optionsfeld 160 x 24 px: Kreis 16 px, Punkt wenn gewählt (Prop.Selected), Beschriftung rechts.\n"
           "Visio: „Optionsfeld“ (SH-233, SH-239).", 160, 24, text=T("Option", "Option", "Opción", "Opzione", "Option"))
    prop_bool(m, "Selected", T("Gewählt", "Chosen", "Elegido", "Scelto", "Choisie"),
              T("Ob die Option gewählt ist", "Whether the option is chosen", "Si la opción está elegida", "Se l'opzione è scelta", "Si l'option est choisie"),
              "TRUE")
    act_toggle(m, "Selected", "Selected", T("Gewählt", "Chosen", "Elegido", "Scelto", "Choisie"))
    m.look(fill=DARK)
    cy = "Height*0.5"
    m.geom(circle(P(8), cy, P(8), fill=False))
    m.geom(circle(P(8), cy, P(4), line=False, noshow="NOT(Prop.Selected)"))
    m.text_box(P(24), cy, minus("Width", P(24)), "Height", locx="0", halign=0)
    m.char_rows = [{"Color": INK, "Size": "8 pt", "Style": "0"}]
    m.conn("0", cy, 1, 0)
    category(m, "Wireframe;Control")
    return m


def number_input():
    m = WM("number_input", "Number input", T("Zahleneingabe", "Number input", "Entrada numérica", "Input numerico", "Saisie numérique"),
           T("Ein Zahlenfeld mit Minus und Plus; der Wert steht in den Shape-Daten, Plus und Minus im Kontextmenü.",
             "A number field with minus and plus; the value is in the shape data, plus and minus in the shortcut menu.",
             "Un campo numérico con menos y más; el valor está en los datos de forma, más y menos en el menú contextual.",
             "Un campo numerico con meno e più; il valore è nei dati forma, più e meno nel menu di scelta rapida.",
             "Un champ numérique avec moins et plus ; la valeur est dans les données de forme, plus et moins dans le menu contextuel."),
           T("Zahl, Zahleneingabe, Menge, Stepper, Plus, Minus", "number, number input, quantity, stepper, plus, minus",
             "número, cantidad, más, menos", "numero, quantità, più, meno", "nombre, quantité, plus, moins"),
           "Zahleneingabe 160 x 40 px: Minus links, Plus rechts, der Wert (Prop.Value) als Feld in der Mitte.\n"
           "Visio: „Zahleneingabe“ (SH-233, SH-239).", 160, 40, text={l: "{fld 0}" for l in LANGS})
    prop_num(m, "Value", T("Wert", "Value", "Valor", "Valore", "Valeur"), T("Die angezeigte Zahl", "The number shown", "El número mostrado",
                                                                          "Il numero mostrato", "Le nombre affiché"), 1)
    m.field("Prop.Value", fmt='"0"', typ=2)
    for row, d, menu in (("Plus", "+1", T("Plus 1", "Plus 1", "Más 1", "Più 1", "Plus 1")), ("Minus", "-1", T("Minus 1", "Minus 1", "Menos 1", "Meno 1", "Moins 1"))):
        pad = " " * (len(row) + 3)
        m.action(f"{row}:  Action = SETF(GETREF(Prop.Value),Prop.Value{d})\n" + cells5("Menu", menu, pad))
    m.look()
    m.geom(box("0", "0", "Width", "Height", seed=1))
    m.geom(strokes([(P(40), P(6), P(40), minus("Height", P(6))), (minus("Width", P(40)), P(6), minus("Width", P(40)), minus("Height", P(6))),
                    (P(14), "Height*0.5", P(26), "Height*0.5"), (minus("Width", P(26)), "Height*0.5", minus("Width", P(14)), "Height*0.5"),
                    (minus("Width", P(20)), minus("Height*0.5", P(6)), minus("Width", P(20)), plus("Height*0.5", P(6)))], comment="Teiler, Minus, Plus"))
    m.text_box("Width*0.5", "Height*0.5", minus("Width", P(80)), "Height")
    four_points(m)
    category(m, "Wireframe;Control")
    return m


def track(m, x0, x1, cy, low, high, fill_noshow=None):
    """a slider track from x0 to x1 (pale) and the dark part from low to high (formulas)"""
    m.geom(box(x0, minus(cy, P(2)), x1, plus(cy, P(2)), seed=2, comment="die Bahn"))
    f = WPart("Fill")
    f.look(fill=DARK, noline=True)
    f.geom(sec(poly([(low, minus(cy, P(2))), (high, minus(cy, P(2))), (high, plus(cy, P(2))), (low, plus(cy, P(2)))]), noline=True, noshow=fill_noshow,
               comment="der gefüllte Teil"))
    m.part(f)


def knob(m, name, x, cy):
    k = WPart(name)
    k.look(fill=WHITE)
    k.geom(circle(x, cy, P(8)))
    m.part(k)


def value_handle(m, row, prop, x0, span, cy, tip):
    """a control handle that writes Prop.<prop> (0 .. 100) from its x between x0 and x0 + span"""
    control(m, row, f"SETATREF(Prop.{prop},SETATREFEVAL(MIN(MAX(ROUND((SETATREFEXPR()-{x0})/({span})*100,0),0),100)))/100*({span})+{x0}", cy,
            tip, xcon=0, ycon=1)


def progress():
    m = WM("progress", "Progress bar", T("Statusanzeige", "Progress bar", "Barra de progreso", "Barra di avanzamento", "Barre de progression"),
           T("Ein Fortschrittsbalken mit Prozentwert; ziehen Sie den gelben Steuerpunkt oder ändern Sie den Wert in den Shape-Daten.",
             "A progress bar with its percentage; drag the yellow control handle or change the value in the shape data.",
             "Una barra de progreso con su porcentaje; arrastre el controlador amarillo o cambie el valor en los datos de forma.",
             "Una barra di avanzamento con la percentuale; trascina la maniglia gialla o modifica il valore nei dati forma.",
             "Une barre de progression avec son pourcentage ; faites glisser la poignée jaune ou modifiez la valeur dans les données de forme."),
           T("Fortschritt, Fortschrittsbalken, Statusanzeige, Laden, Prozent", "progress, progress bar, loading, percent",
             "progreso, barra de progreso, carga, porcentaje", "avanzamento, barra, caricamento, percentuale", "progression, barre, chargement, pourcentage"),
           "Statusanzeige 240 x 16 px: Bahn, gefüllter Teil bis Prop.Percent (Steuerpunkt), Prozentwert rechts daneben (Feld).\n"
           "Visio: „Statusanzeige“ (SH-233, SH-239).", 240, 16, text={l: "{fld 0} %" for l in LANGS})
    prop_num(m, "Percent", T("Prozent", "Percent", "Porcentaje", "Percentuale", "Pourcentage"),
             T("Fortschritt von 0 bis 100", "Progress from 0 to 100", "Progreso de 0 a 100", "Avanzamento da 0 a 100", "Progression de 0 à 100"), 60)
    m.field("Prop.Percent", fmt='"0"', typ=2)
    m.user("X", "Width*MIN(MAX(Prop.Percent,0),100)/100", comment="das Ende des gefüllten Teils")
    m.look(fill=PALE, size=7)
    m.cell("DisplayMode", "1")
    m.geom(pill("0", minus("Height*0.5", P(4)), "Width", plus("Height*0.5", P(4))))
    m.text_box(plus("Width", P(8)), "Height*0.5", P(48), "Height", locx="0", halign=0)
    value_handle(m, "Percent", "Percent", "0", "Width", "Height*0.5", T("Fortschritt einstellen", "Set the progress", "Ajustar el progreso",
                                                                         "Imposta l'avanzamento", "Régler la progression"))
    f = WPart("Fill")
    f.look(fill=DARK, noline=True)
    f.geom(pill("0", minus("Height*0.5", P(4)), "MAX(Sheet.1!User.X,User.P*8)", plus("Height*0.5", P(4)), line=False))
    m.part(f)
    category(m, "Wireframe;Control")
    return m


def range_slider(numbers=False):
    if numbers:
        m = WM("range_slider_numbers", "Number range slider", T("Zahlenbereichsregler", "Number range slider", "Control de rango numérico",
                                                                "Selettore di intervallo numerico", "Curseur de plage numérique"),
               T("Ein Bereichsregler mit zwei Griffen, Grenzen und den gewählten Zahlen; ziehen Sie die gelben Steuerpunkte.",
                 "A range slider with two thumbs, its limits and the chosen numbers; drag the yellow control handles.",
                 "Un control de rango con dos cuadros, sus límites y los números elegidos; arrastre los controladores amarillos.",
                 "Un selettore di intervallo con due cursori, i limiti e i numeri scelti; trascina le maniglie gialle.",
                 "Un curseur de plage à deux poignées, ses limites et les nombres choisis ; faites glisser les poignées jaunes."),
               T("Bereich, Bereichsregler, von bis, Zahlen, Filter, Preis", "range, range slider, from to, numbers, filter, price",
                 "rango, control deslizante, desde hasta, números, filtro", "intervallo, da a, numeri, filtro, prezzo", "plage, de à, nombres, filtre, prix"),
               "Zahlenbereichsregler 240 x 48 px: Bahn oben, zwei Griffe (Prop.Low, Prop.High, Steuerpunkte), darunter 0 und\n"
               "100 (Teile Min, Max) und die Werte als Feld.  Visio: „Bereichsschieberegler 2“ (SH-233), „Zahlen-Bereichs…“ (SH-239).",
               240, 48, text={l: "{fld 0} – {fld 1}" for l in LANGS})
        cy = minus("Height", P(12))
    else:
        m = WM("range_slider", "Range slider", T("Bereichsregler", "Range slider", "Control de rango", "Selettore di intervallo", "Curseur de plage"),
               T("Ein Bereichsregler mit zwei Griffen; ziehen Sie die gelben Steuerpunkte oder ändern Sie die Werte in den Shape-Daten.",
                 "A range slider with two thumbs; drag the yellow control handles or change the values in the shape data.",
                 "Un control de rango con dos cuadros; arrastre los controladores amarillos o cambie los valores en los datos de forma.",
                 "Un selettore di intervallo con due cursori; trascina le maniglie gialle o modifica i valori nei dati forma.",
                 "Un curseur de plage à deux poignées ; faites glisser les poignées jaunes ou modifiez les valeurs dans les données de forme."),
               T("Bereich, Bereichsregler, von bis, Schieberegler, Filter", "range, range slider, from to, slider, filter", "rango, control, desde hasta",
                 "intervallo, cursore, da a", "plage, curseur, de à"),
               "Bereichsregler 240 x 24 px: Bahn, gefüllter Teil zwischen den Griffen (Prop.Low, Prop.High, je ein Steuerpunkt).\n"
               "Visio: „Bereichsschieberegler 1“ (SH-233).", 240, 24)
        cy = "Height*0.5"
    for row, label, v in (("Low", T("Von", "From", "Desde", "Da", "De"), 20), ("High", T("Bis", "To", "Hasta", "A", "À"), 70)):
        prop_num(m, row, label, T("Wert von 0 bis 100", "Value from 0 to 100", "Valor de 0 a 100", "Valore da 0 a 100", "Valeur de 0 à 100"), v)
    m.user("Sp", "Width-User.P*16", comment="die Länge der Bahn zwischen den Griffmitten")
    m.user("XL", "User.P*8+User.Sp*MIN(MAX(Prop.Low,0),100)/100")
    m.user("XH", "User.P*8+User.Sp*MIN(MAX(Prop.High,0),100)/100")
    m.look(fill=PALE, size=7)
    m.cell("DisplayMode", "1")
    track(m, P(8), minus("Width", P(8)), cy, "Sheet.1!User.XL", "Sheet.1!User.XH")
    knob(m, "KnobLow", "Sheet.1!User.XL", cy)
    knob(m, "KnobHigh", "Sheet.1!User.XH", cy)
    value_handle(m, "Low", "Low", "User.P*8", "User.Sp", cy, T("Untere Grenze", "Lower limit", "Límite inferior", "Limite inferiore", "Limite inférieure"))
    value_handle(m, "High", "High", "User.P*8", "User.Sp", cy, T("Obere Grenze", "Upper limit", "Límite superior", "Limite superiore", "Limite supérieure"))
    if numbers:
        m.field("Prop.Low", fmt='"0"', typ=2)
        m.field("Prop.High", fmt='"0"', typ=2)
        m.text_box("Width*0.5", P(10), minus("Width", P(80)), P(20))
        for name, t, x, al in (("Min", "0", "Sheet.1!User.P*24", 0), ("Max", "100", "Sheet.1!Width-Sheet.1!User.P*24", 2)):
            p = WPart(name, text={l: t for l in LANGS})
            p.place(x, "Sheet.1!User.P*10", "Sheet.1!User.P*40", "Sheet.1!User.P*20")
            p.look(nofill=True, noline=True, size=7, text=MID)
            p.text_box("Width*0.5", "Height*0.5", "Width", "Height", halign=al)
            plain(p)
            m.part(p)
    else:
        text_only(m)
    m.conn("0", cy, 1, 0).conn("Width", cy, -1, 0)
    category(m, "Wireframe;Control")
    return m


def slider_percent():
    m = WM("slider_percent", "Percent slider", T("Prozentregler", "Percent slider", "Control de porcentaje", "Cursore percentuale", "Curseur de pourcentage"),
           T("Ein Schieberegler mit dem Prozentwert rechts daneben; ziehen Sie den gelben Steuerpunkt.",
             "A slider with its percentage to its right; drag the yellow control handle.",
             "Un control deslizante con el porcentaje a la derecha; arrastre el controlador amarillo.",
             "Un cursore con la percentuale a destra; trascina la maniglia gialla.",
             "Un curseur avec son pourcentage à droite ; faites glisser la poignée jaune."),
           T("Schieberegler, Prozent, Regler, Wert, Lautstärke", "slider, percent, value, volume", "control deslizante, porcentaje, valor",
             "cursore, percentuale, valore", "curseur, pourcentage, valeur"),
           "Prozentregler 280 x 24 px: Bahn (240 px), gefüllter Teil und Griff beim Wert (Prop.Value, Steuerpunkt), rechts der\n"
           "Wert in Prozent (Feld).  Visio: „Prozentsatz-Schieberegler“ (SH-239).", 280, 24, text={l: "{fld 0} %" for l in LANGS})
    prop_num(m, "Value", T("Wert", "Value", "Valor", "Valore", "Valeur"), T("Wert von 0 bis 100", "Value from 0 to 100", "Valor de 0 a 100",
                                                                          "Valore da 0 a 100", "Valeur de 0 à 100"), 40)
    m.field("Prop.Value", fmt='"0"', typ=2)
    m.user("Sp", "Width-User.P*64", comment="die Bahn zwischen den Griffmitten")
    m.user("X", "User.P*8+User.Sp*MIN(MAX(Prop.Value,0),100)/100")
    m.look(fill=PALE, size=7)
    m.cell("DisplayMode", "1")
    cy = "Height*0.5"
    track(m, P(8), minus("Width", P(56)), cy, P(8), "Sheet.1!User.X")
    knob(m, "Knob", "Sheet.1!User.X", cy)
    value_handle(m, "Value", "Value", "User.P*8", "User.Sp", cy, T("Wert einstellen", "Set the value", "Ajustar el valor", "Imposta il valore",
                                                                   "Régler la valeur"))
    m.text_box(minus("Width", P(44)), cy, P(44), "Height", locx="0", halign=0)
    category(m, "Wireframe;Control")
    return m


# ------------------------------------------------------------------------------- menus and keyboard

def hamburger():
    m = WM("hamburger", "Menu button", T("Menüknopf", "Menu button", "Botón de menú", "Pulsante menu", "Bouton de menu"),
           T("Der Knopf mit drei Strichen, der ein Menü öffnet.", "The button with three lines that opens a menu.",
             "El botón de tres líneas que abre un menú.", "Il pulsante con tre linee che apre un menu.", "Le bouton à trois traits qui ouvre un menu."),
           T("Menü, Hamburger, Menüknopf, drei Striche, Navigation", "menu, hamburger, menu button, three lines, navigation",
             "menú, hamburguesa, botón de menú, navegación", "menu, hamburger, pulsante menu, navigazione", "menu, hamburger, bouton de menu, navigation"),
           "Menüknopf 40 x 40 px: drei Striche.  Visio: „Hamburger…“ (SH-233, SH-239).", 40, 40)
    m.look(nofill=True, weight=1.5)
    m.cell("LockAspect", "1")
    m.geom(sec(rect_rows("0", "0", "Width", "Height"), nofill=True, noline=True))
    m.geom(strokes([(P(10), f"Height*0.5+User.P*{d}", minus("Width", P(10)), f"Height*0.5+User.P*{d}") for d in (7, 0, -7)]))
    four_points(m)
    category(m, "Wireframe;Control")
    return m


def hamburger_menu():
    m = WM("hamburger_menu", "Menu panel", T("Menü", "Menu panel", "Panel de menú", "Pannello menu", "Panneau de menu"),
           T("Das geöffnete Menü hinter dem Menüknopf, der aktive Eintrag dunkel. Anzahl und aktiver Eintrag in den Shape-Daten und im Kontextmenü.",
             "The open menu behind the menu button, the active item dark. Count and active item are in the shape data and the shortcut menu.",
             "El menú abierto tras el botón de menú, el elemento activo oscuro. Número y elemento activo en los datos de forma y el menú contextual.",
             "Il menu aperto dietro il pulsante menu, la voce attiva scura. Numero e voce attiva nei dati forma e nel menu di scelta rapida.",
             "Le menu ouvert derrière le bouton de menu, l'entrée active foncée. Nombre et entrée active dans les données de forme et le menu contextuel."),
           T("Menü, Hamburger, Seitenmenü, Navigation, Schublade", "menu, hamburger, side menu, navigation, drawer", "menú, hamburguesa, navegación",
             "menu, hamburger, navigazione", "menu, hamburger, navigation, tiroir"),
           "Menü 240 px breit: Kopf 48 px mit Menüknopf und Titel (Text), 2 bis 8 Einträge zu 40 px (Teile), der aktive\n"
           "dunkel.  Visio: „Hamburger…“ (das geöffnete Menü, SH-233, SH-239).", 240, None,
           text=T("Menü", "Menu", "Menú", "Menu", "Menu"))
    m.look(size=9, bold=True)

    def draw(p, k, act, hide):
        p.look(fill=DARK, noline=True)
        p.char_rows = [{"Color": f"IF({act},{rgb(WHITE)},{rgb(INK)})", "Size": "8 pt", "Style": "0"}]
        p.text_box(P(16), "Height*0.5", minus("Width", P(24)), "Height", locx="0", halign=0)
        p.geom(sec(rect_rows(P(4), P(2), minus("Width", P(4)), minus("Height", P(2))), noline=True, noshow=hide_or(hide, f"NOT({act})")))

    bar(m, vertical=True, nmin=2, nmax=8, ndef=5, adef=1, size=40, labels=c.NAV, draw=draw, extra=(48, 8),
        active_menu=T("Aktiver Eintrag", "Active item", "Elemento activo", "Voce attiva", "Entrée active"))
    m.geom(box("0", "0", "Width", "Height", seed=3))
    m.geom(stroke("0", minus("Height", P(48)), "Width", minus("Height", P(48)), comment="unter dem Kopf"))
    m.geom(strokes([(P(14), f"Height-User.P*{24 + d}", P(32), f"Height-User.P*{24 + d}") for d in (-6, 0, 6)], comment="der Menüknopf"))
    m.text_box(P(44), minus("Height", P(24)), minus("Width", P(52)), P(48), locx="0", halign=0)
    four_points(m)
    category(m, "Wireframe;Navigation")
    return m


ROWS = {"de": ("Q\tW\tE\tR\tT\tZ\tU\tI\tO\tP", "A\tS\tD\tF\tG\tH\tJ\tK\tL", "Y\tX\tC\tV\tB\tN\tM"),
        "en": ("Q\tW\tE\tR\tT\tY\tU\tI\tO\tP", "A\tS\tD\tF\tG\tH\tJ\tK\tL", "Z\tX\tC\tV\tB\tN\tM"),
        "fr": ("A\tZ\tE\tR\tT\tY\tU\tI\tO\tP", "Q\tS\tD\tF\tG\tH\tJ\tK\tL", "W\tX\tC\tV\tB\tN\tM")}
ROWS["es"] = ROWS["en"]
ROWS["it"] = ROWS["en"]


def keyboard():
    m = WM("keyboard", "On-screen keyboard", T("Bildschirmtastatur", "On-screen keyboard", "Teclado en pantalla", "Tastiera su schermo",
                                               "Clavier à l'écran"),
           T("Die Tastatur eines Telefons, im Tastenbild der Sprache.", "A phone's keyboard, in the key layout of the language.",
             "El teclado de un teléfono, con la distribución del idioma.", "La tastiera di un telefono, nella disposizione della lingua.",
             "Le clavier d'un téléphone, dans la disposition de la langue."),
           T("Tastatur, Bildschirmtastatur, Tasten, Eingabe, Keyboard", "keyboard, on-screen keyboard, keys, input", "teclado, teclas, entrada",
             "tastiera, tasti, input", "clavier, touches, saisie"),
           "Bildschirmtastatur 360 x 216 px: vier Tastenreihen (Teil Keys, Tasten 32 x 42 px im Abstand 36 px), die Buchstaben\n"
           "als Text mit Tabulatoren (Teile Row1 bis Row3; QWERTZ, QWERTY, AZERTY je Sprache), 123 und Leertaste.\n"
           "Visio: „Bildschirmtastatur“ (SH-233).", 360, 216)
    m.look(fill=PALE)
    m.cell("DisplayMode", "1")
    m.geom(box("0", "0", "Width", "Height", seed=1))
    text_only(m)
    four_points(m)
    category(m, "Wireframe;Control")
    k = WPart("Keys")
    k.look(fill=WHITE, weight=0.5)
    # everything in parts of the keyboard's size (360 x 216 px), so that the keys follow when it is stretched
    X = lambda v: f"Width*{n(v / 360)}"
    Y = lambda v: f"Height*{n(1 - v / 216)}"

    def key(x0, top, w):
        return sec(rect_rows(X(x0), Y(top + 42), X(x0 + w), Y(top)))

    for i in range(10):
        k.geom(key(2 + 36 * i, 8, 32))
    for i in range(9):
        k.geom(key(20 + 36 * i, 58, 32))
    k.geom(key(2, 108, 50))
    for i in range(7):
        k.geom(key(56 + 36 * i, 108, 32))
    k.geom(key(308, 108, 50))
    k.geom(key(2, 158, 68), key(74, 158, 212), key(290, 158, 68))
    k.geom(sec(poly([(X(27), Y(120)), (X(19), Y(129)), (X(23), Y(129)), (X(23), Y(137)), (X(31), Y(137)), (X(31), Y(129)), (X(35), Y(129))]),
               nofill=True, comment="Umschalttaste"))
    k.geom(sec(poly([(X(322), Y(129)), (X(328), Y(123)), (X(344), Y(123)), (X(344), Y(135)), (X(328), Y(135))]), nofill=True, comment="Rücktaste"))
    k.geom(sec(poly([(X(336), Y(172)), (X(336), Y(184)), (X(310), Y(184))], close=False), nofill=True),
           sec(poly([(X(315), Y(179)), (X(310), Y(184)), (X(315), Y(189))], close=False), nofill=True, comment="Eingabetaste"))
    m.part(k)
    W = lambda v: f"Sheet.1!Width*{n(v / 360)}"
    H = lambda v: f"Sheet.1!Height*{n(v / 216)}"
    for r, (x0, top) in enumerate(((2, 8), (20, 58), (56, 108))):
        p = WPart(f"Row{r + 1}", text={l: ROWS[l][r] for l in LANGS})
        n_keys = (10, 9, 7)[r]
        w = 36 * n_keys
        p.place(W(x0 + w / 2), f"Sheet.1!Height-{H(top + 21)}", W(w), H(42))
        p.look(nofill=True, noline=True, size=9)
        p.text_box("0", "Height*0.5", "Width", "Height", locx="0", halign=0)
        p.cell("LeftMargin", f"Sheet.1!Width*{n(12.5 / 360)}")
        p.cell("DefaultTabStop", "Sheet.1!Width*0.1")
        plain(p)
        m.part(p)
    for name, text, x0, w in (("Numbers", {l: "123" for l in LANGS}, 2, 68),
                              ("Space", T("Leerzeichen", "space", "espacio", "spazio", "espace"), 74, 212)):
        p = WPart(name, text=text)
        p.place(W(x0 + w / 2), f"Sheet.1!Height-{H(179)}", W(w), H(42))
        p.look(nofill=True, noline=True, size=8)
        p.text_box("Width*0.5", "Height*0.5", "Width", "Height")
        plain(p)
        m.part(p)
    return m


TREE = [T("Dokumente", "Documents", "Documentos", "Documenti", "Documents"), T("Projekte", "Projects", "Proyectos", "Progetti", "Projets"),
        T("Angebot.pdf", "Offer.pdf", "Oferta.pdf", "Offerta.pdf", "Offre.pdf"), T("Planung.xlsx", "Plan.xlsx", "Plan.xlsx", "Piano.xlsx", "Plan.xlsx"),
        T("Bilder", "Pictures", "Imágenes", "Immagini", "Images"), T("Archiv", "Archive", "Archivo", "Archivio", "Archives"),
        T("2025", "2025", "2025", "2025", "2025"), T("Vorlagen", "Templates", "Plantillas", "Modelli", "Modèles")]
LEVELS = [0, 1, 2, 2, 1, 0, 1, 0]


def tree_list():
    m = WM("tree_list", "Tree list", T("Strukturliste", "Tree list", "Lista en árbol", "Elenco ad albero", "Liste arborescente"),
           T("Eine Baumliste mit eingerückten Ebenen, der gewählte Eintrag hinterlegt. Anzahl, Ebenen und Auswahl in den Shape-Daten.",
             "A tree list with indented levels, the chosen item shaded. Count, levels and choice are in the shape data.",
             "Una lista en árbol con niveles sangrados, el elemento elegido sombreado. Número, niveles y elección en los datos de forma.",
             "Un elenco ad albero con livelli rientrati, la voce scelta evidenziata. Numero, livelli e scelta nei dati forma.",
             "Une liste arborescente aux niveaux en retrait, l'entrée choisie ombrée. Nombre, niveaux et choix dans les données de forme."),
           T("Baum, Strukturliste, Ordner, Hierarchie, Explorer", "tree, tree view, folders, hierarchy, explorer", "árbol, carpetas, jerarquía",
             "albero, cartelle, gerarchia", "arbre, dossiers, hiérarchie"),
           "Strukturliste 240 px breit: 2 bis 8 Zeilen zu 28 px (Teile), je mit Ebene 0 bis 3 (Prop.L1 bis L8, 16 px Einzug);\n"
           "ein Pfeil, wenn die nächste Zeile tiefer liegt, sonst ein Punkt; die gewählte Zeile blass hinterlegt.\n"
           "Visio: „Strukturliste“ (SH-239).", 240, None)
    level_l = T("Ebene", "Level", "Nivel", "Livello", "Niveau")
    for k in range(1, 9):
        prop_num(m, f"L{k}", {l: f"{level_l[l]} {k}" for l in LANGS},
                 T(f"Einrückung der Zeile {k} (0 bis 3)", f"Indent of row {k} (0 to 3)", f"Sangría de la fila {k} (0 a 3)",
                   f"Rientro della riga {k} (da 0 a 3)", f"Retrait de la ligne {k} (0 à 3)"), LEVELS[k - 1], invisible=f"User.N<{k}")
    m.look()

    def lv(k):
        return f"MIN(MAX(ROUND(Sheet.1!Prop.L{k},0),0),3)"

    def draw(p, k, act, hide):
        p.look(fill=PALE)
        p.char_rows = [{"Color": INK, "Size": "8 pt", "Style": f"IF({act},1,0)"}]
        ind = f"User.P*16*{lv(k)}"
        p.geom(sec(rect_rows(P(2), P(1), minus("Width", P(2)), minus("Height", P(1))), noline=True, noshow=hide_or(hide, f"NOT({act})")))
        deeper = f"AND(Sheet.1!User.N>{k},{lv(k + 1)}>{lv(k)})" if k < 8 else "FALSE"
        p.geom(chevron(f"User.P*14+{ind}", "Height*0.5", P(4), "down", noshow=hide_or(hide, f"NOT({deeper})"), comment="aufgeklappt"))
        p.geom(circle(f"User.P*14+{ind}", "Height*0.5", P(1.5), fill=False, noshow=hide_or(hide, deeper), comment="ein Blatt"))
        p.text_box(f"User.P*26+{ind}", "Height*0.5", f"Width-User.P*30-{ind}", "Height", locx="0", halign=0)

    bar(m, vertical=True, nmin=2, nmax=8, ndef=8, adef=3, size=28, labels=TREE, draw=draw, extra=(4, 4),
        active_menu=T("Gewählte Zeile", "Chosen row", "Fila elegida", "Riga scelta", "Ligne choisie"))
    m.geom(box("0", "0", "Width", "Height", seed=2))
    four_points(m)
    category(m, "Wireframe;Control")
    return m


def masters(folder):
    """the masters this module gives the folder, in order"""
    if folder == "wf_mobile_controls":
        return [color_picker(), range_slider(), range_slider(numbers=True), captcha(), date_picker(), time_picker(), checkbox_group(),
                radio_single(), number_input(), progress(), hamburger(), hamburger_menu(), keyboard()], {}
    if folder == "wf_web_controls":
        return [color_picker(), captcha(), date_picker(), time_picker(), radio_single(), checkbox_group(), number_input(), progress(),
                hamburger(), hamburger_menu(), slider_percent(), range_slider(numbers=True), tree_list()], {}
    return [], {}

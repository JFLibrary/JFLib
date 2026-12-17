#!/usr/bin/env python3
# wf_cards.py -- (JD39) cards, tiles and list rows of the wireframe stencils (SH-230 Mobile Karten und
# Container, the cards of SH-237 Webcontainer).  Used by make_wireframe.py (masters(folder)); not a
# generator itself.  The look and the units: wf_common.py.
#
# A card is a group: its own box (DisplayMode 1, behind the parts) and parts for the image, the
# heading, the text, fields and buttons; a second click edits a part's text.  Lengths are pixels:
# across, a part keeps its margins (a wider card has wider texts); down, a part keeps its distance
# from the top or the bottom edge in pixels, and the text between them takes the rest.  A card made
# lower than its own height shrinks all of that alike (User.K, User.Q), so nothing leaves the box.
#
# A list row is one shape: its text in runs ({cp 1}: the second [Character] row, grey and smaller),
# the divider at the bottom, the extras (button, time, picture) as parts.  The tile grid draws 1 to
# 4 x 1 to 4 tiles from shape data like the bars of wf_controls (JD26: tiles over the count lie on
# the last one without line and text).
#
# Icons inside the cards (heart, speech bubble, share, phone, envelope, pin, warning sign) are drawn
# here as geometry on the 24 grid's idea (a few strokes, round caps not needed at this size); no
# logos (FEATURES 4.13).

import math

from wf_common import (WM, WPart, T, P, px, n, LANGS, plus, minus, box, stroke, circle, pill, tri, chevron, cross,
                       sec, poly, moveto, lineto, arcto, prop_num, act_numbers, control, four_points, category,
                       INK, LINE, MID, SOFT, PALE, WHITE, DARK)


# ------------------------------------------------------------------------------- shared texts

HEADING = T("Überschrift", "Heading", "Título", "Titolo", "Titre")
BODY = T("Ein kurzer Text beschreibt, was die Karte zeigt.", "A short text says what the card shows.",
         "Un texto breve explica lo que muestra la tarjeta.", "Un breve testo descrive ciò che mostra la scheda.",
         "Un court texte décrit ce que montre la carte.")
BODY_VIDEO = T("Ein kurzer Text beschreibt, was das Video zeigt.", "A short text says what the video shows.",
               "Un texto breve explica lo que muestra el vídeo.", "Un breve testo descrive ciò che mostra il video.",
               "Un court texte décrit ce que montre la vidéo.")
PERSON = T("Max Mustermann", "John Doe", "Juan Pérez", "Mario Rossi", "Jean Dupont")
PHONE = T("+49 30 1234567", "+44 20 7946 0000", "+34 912 345 678", "+39 06 1234 5678", "+33 1 23 45 67 89")
MAIL = T("info@beispiel.de", "info@example.com", "info@ejemplo.es", "info@esempio.it", "info@exemple.fr")
ADDRESS = T("Musterstraße 1\n12345 Musterstadt", "1 Sample Street\nSample Town 12345", "Calle Ejemplo 1\n12345 Ciudad",
            "Via Esempio 1\n12345 Città", "1 rue de l'Exemple\n12345 Ville")
DURATION = T("3:15", "3:15", "3:15", "3:15", "3:15")

TWICE = T("Texte ändern Sie mit einem zweiten Klick.", "Click twice to change a text.", "Haga clic dos veces para cambiar un texto.",
          "Fai clic due volte per cambiare un testo.", "Cliquez deux fois pour modifier un texte.")


def prompt(what):
    """one sentence what it is, one how to change its texts"""
    return {l: f"{what[l]} {TWICE[l]}" for l in LANGS}


# ------------------------------------------------------------------------------- placing parts
# A part's box from two specs, across (x) and down (y): (pin, size, locpin or None) in the group's
# terms.  Across in pixels (User.P), down in shrinking pixels (User.Q).

S = "Sheet.1!"


def gp(k):
    return "0" if k == 0 else f"{S}User.P*{n(k)}"


def gq(k):
    return "0" if k == 0 else f"{S}User.Q*{n(k)}"


def L(l, w):
    """w px wide, l px from the left edge"""
    return (gp(l + w / 2), gp(w), None)


def R(r, w):
    """w px wide, r px from the right edge"""
    return (minus(f"{S}Width", gp(r + w / 2)), gp(w), None)


def SPAN(l, r):
    """from l px after the left edge to r px before the right edge"""
    return (gp(l), minus(f"{S}Width", gp(l + r)), "0")


def SPANF(x0, r):
    """from the formula x0 to r px before the right edge"""
    return (x0, f"MAX(0,{S}Width-({x0})-{gp(r)})", "0")


def CX(w):
    return (f"{S}Width*0.5", gp(w), None)


ALLX = (f"{S}Width*0.5", f"{S}Width", None)


def TOP(t, h):
    """h px high, t px below the top edge"""
    return (minus(f"{S}Height", gq(t + h / 2)), gq(h), None)


def BOT(b, h):
    """h px high, b px above the bottom edge"""
    return (gq(b + h / 2), gq(h), None)


def FILL(t, b):
    """from t px below the top edge to b px above the bottom edge"""
    return (minus(f"{S}Height", gq(t)), f"MAX(0,{minus(f'{S}Height', gq(t + b))})", "Height")


ALLY = (f"{S}Height*0.5", f"{S}Height", None)


def at(p, xs, ys):
    p.place(xs[0], ys[0], xs[1], ys[1], locx=xs[2], locy=ys[2])
    return p


def card_base(m, h0, fill=WHITE, seed=0, cat="Wireframe;Card"):
    """the card's own box (behind its parts) and its scale down (User.K, User.Q)"""
    m.look(fill=fill)
    m.cell("DisplayMode", "1")
    m.user("K", f"MIN(1,Height/(User.P*{n(h0)}))", comment=f"niedriger als {n(h0)} px: die senkrechten Maße schrumpfen mit")
    m.user("Q", "User.P*User.K", comment="ein Pixel senkrecht (schrumpft mit K)")
    m.geom(box("0", "0", "Width", "Height", seed=seed))
    four_points(m)
    category(m, cat)


def invisible():
    return sec(poly([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")]), nofill=True, noline=True)


def text_part(name, text, xs, ys, size=8, bold=False, color=INK, halign=0, valign=1, style=None):
    """a part that is only text, its text block its box"""
    p = at(WPart(name, text=text), xs, ys)
    p.look(nofill=True, noline=True, size=size, bold=bold, text=color)
    if style is not None:
        p.char_rows[0]["Style"] = style
    p.text_box("Width*0.5", "Height*0.5", "Width", "Height", valign=valign, halign=halign)
    p.geom(invisible())
    return p


def image_part(name, xs, ys, seed=1, x=True):
    """a grey image placeholder (with its cross)"""
    p = at(WPart(name), xs, ys)
    p.look(fill=SOFT)
    p.geom(box("0", "0", "Width", "Height", seed=seed))
    if x:
        p.geom(cross("0", "0", "Width", "Height"))
    return p


def field_part(name, text, xs, ys, seed=2, right=0):
    """an input field with grey placeholder text (right: px kept free for a symbol)"""
    p = at(WPart(name, text=text), xs, ys)
    p.look(fill=WHITE, text=MID)
    p.geom(box("0", "0", "Width", "Height", seed=seed))
    p.text_box(P(10), "Height*0.5", minus("Width", P(20 + right)), "Height", locx="0", halign=0)
    return p


def button_part(name, text, xs, ys, primary=True, seed=3, size=8):
    """a button: primary dark with white bold text, else white"""
    p = at(WPart(name, text=text), xs, ys)
    p.look(fill=DARK if primary else WHITE, text=WHITE if primary else INK, bold=primary, size=size)
    p.geom(box("0", "0", "Width", "Height", seed=seed))
    p.text_box("Width*0.5", "Height*0.5", "Width", "Height", margin=4)
    return p


def avatar(p, cx, cy, r):
    """a round picture of a person: grey circle, head and shoulders as strokes (formulas)"""
    p.geom(circle(cx, cy, r, comment="das Bild"))
    p.geom(circle(cx, f"{cy}+({r})*0.3", f"({r})*0.3", fill=False, comment="Kopf"))
    y = f"{cy}-({r})*0.58"
    p.geom(sec([moveto(f"{cx}-({r})*0.58", y), arcto(f"{cx}+({r})*0.58", y, f"-({r})*0.4")], nofill=True, comment="Schultern"))


def avatar_part(name, cx, cy, r):
    """the round picture as a part in the group's coordinates"""
    p = WPart(name)
    p.look(fill=SOFT)
    avatar(p, cx, cy, r)
    return p


# ------------------------------------------------------------------------------- small icons
# Pixel offsets around a centre (formulas); y up.

def pt(cx, cy, x, y):
    return (plus(cx, P(round(x, 3))), plus(cy, P(round(y, 3))))


def bow(p1, p2, c, r, via):
    """the bow (ArcTo A) of the arc of circle (c, r) from p1 to p2 that passes the side of via"""
    mx, my = (p1[0] + p2[0]) / 2, (p1[1] + p2[1]) / 2
    dx, dy = p2[0] - p1[0], p2[1] - p1[1]
    d = math.hypot(dx, dy)
    nx, ny = dy / d, -dx / d                      # right of the chord
    side = (via[0] - mx) * nx + (via[1] - my) * ny
    u = 1 if side > 0 else -1
    m = (c[0] + u * r * nx, c[1] + u * r * ny)
    return (m[0] - mx) * nx + (m[1] - my) * ny


def tangent(t, c, r, left):
    """the point where a line from t touches circle (c, r) (left: the one with the smaller x)"""
    dx, dy = c[0] - t[0], c[1] - t[1]
    d = math.hypot(dx, dy)
    phi = math.atan2(-dy, -dx)                    # from the centre towards t
    a = math.acos(r / d)
    ps = [(c[0] + r * math.cos(phi + s * a), c[1] + r * math.sin(phi + s * a)) for s in (1, -1)]
    return min(ps) if left else max(ps)


# the heart: two lobes and the tip below
_HA, _HB, _HR, _HT = 3.3, 2.4, 3.5, (0.0, -6.5)
_HM = (0.0, _HB + math.sqrt(_HR ** 2 - _HA ** 2))
_HL = tangent(_HT, (-_HA, _HB), _HR, True)
_HRT = tangent(_HT, (_HA, _HB), _HR, False)


def ic_heart(cx, cy):
    b1 = bow(_HL, _HM, (-_HA, _HB), _HR, (-_HA, _HB + _HR))
    b2 = bow(_HM, _HRT, (_HA, _HB), _HR, (_HA, _HB + _HR))
    rows = [moveto(*pt(cx, cy, *_HT)), lineto(*pt(cx, cy, *_HL)), arcto(*pt(cx, cy, *_HM), P(round(b1, 3))),
            arcto(*pt(cx, cy, *_HRT), P(round(b2, 3))), lineto(*pt(cx, cy, *_HT))]
    return [sec(rows, nofill=True, comment="Gefällt mir: ein Herz")]


def ic_bubble(cx, cy):
    pts = [(-8, 6.5), (8, 6.5), (8, -4), (-1, -4), (-6, -8), (-5, -4), (-8, -4)]
    return [sec(poly([pt(cx, cy, x, y) for x, y in pts]), nofill=True, comment="Kommentar: eine Sprechblase")]


def ic_share(cx, cy):
    a, b, c, r = (-5.0, 0.0), (5.0, 6.0), (5.0, -6.0), 2.4
    out = [circle(*pt(cx, cy, *q), P(r), fill=False) for q in (a, b, c)]
    lines = []
    for q in (b, c):
        dx, dy = q[0] - a[0], q[1] - a[1]
        d = math.hypot(dx, dy)
        lines += [moveto(*pt(cx, cy, a[0] + dx / d * r, a[1] + dy / d * r)), lineto(*pt(cx, cy, q[0] - dx / d * r, q[1] - dy / d * r))]
    out.append(sec(lines, nofill=True, comment="Teilen: drei verbundene Punkte"))
    return out


def ic_phone(cx, cy):
    x0, y0 = pt(cx, cy, -5, -8)
    x1, y1 = pt(cx, cy, 5, 8)
    return [pill(x0, y0, x1, y1, r=P(2), fill=False, comment="Telefon"),
            sec([moveto(*pt(cx, cy, -1.5, -5.5)), lineto(*pt(cx, cy, 1.5, -5.5))], nofill=True)]


def ic_mail(cx, cy):
    rect = [pt(cx, cy, x, y) for x, y in ((-8, -6), (8, -6), (8, 6), (-8, 6))]
    return [sec(poly(rect), nofill=True, comment="E-Mail: ein Umschlag"),
            sec(poly([pt(cx, cy, -8, 6), pt(cx, cy, 0, 0), pt(cx, cy, 8, 6)], close=False), nofill=True)]


def ic_pin(cx, cy):
    c, r, tip = (0.0, 2.5), 5.5, (0.0, -8.0)
    lt = tangent(tip, c, r, True)
    rt = tangent(tip, c, r, False)
    rows = [moveto(*pt(cx, cy, *tip)), lineto(*pt(cx, cy, *lt)), arcto(*pt(cx, cy, *rt), P(round(bow(lt, rt, c, r, (0, c[1] + r)), 3))),
            lineto(*pt(cx, cy, *tip))]
    return [sec(rows, nofill=True, comment="Adresse: eine Stecknadel"), circle(*pt(cx, cy, *c), P(2), fill=False)]


def ic_card(cx, cy):
    rect = [pt(cx, cy, x, y) for x, y in ((-10, -7), (10, -7), (10, 7), (-10, 7))]
    return [sec(poly(rect), nofill=True, comment="eine Zahlkarte"),
            sec([moveto(*pt(cx, cy, -10, 3)), lineto(*pt(cx, cy, 10, 3)), moveto(*pt(cx, cy, -6, -3)), lineto(*pt(cx, cy, -1, -3))], nofill=True)]


def ic_dots(cx, cy):
    """three dots side by side (more); the part's fill draws them"""
    return [circle(*pt(cx, cy, d, 0), P(1.6), line=False, comment="mehr" if d < 0 else None) for d in (-6, 0, 6)]


def ic_warning(cx, cy):
    """a warning sign: triangle, bar and dot (the part's fill draws the dot)"""
    tri_pts = [pt(cx, cy, x, y) for x, y in ((0, 12), (-14, -12), (14, -12))]
    return [sec(poly(tri_pts), nofill=True, comment="Warnzeichen"),
            sec([moveto(*pt(cx, cy, 0, 4)), lineto(*pt(cx, cy, 0, -3))], nofill=True),
            circle(*pt(cx, cy, 0, -7.2), P(1.5), line=False)]


def ic_play(cx, cy, r):
    """a play button: circle and triangle (formulas; the part's fill draws the triangle)"""
    return [circle(cx, cy, r, fill=False, comment="Wiedergabe"),
            tri([(f"{cx}-({r})*0.3", f"{cy}+({r})*0.48"), (f"{cx}+({r})*0.52", cy), (f"{cx}-({r})*0.3", f"{cy}-({r})*0.48")])]


def star_pts(cx, cy, r):
    pts = []
    for j in range(10):
        a = math.pi / 2 + j * math.pi / 5
        rr = r if j % 2 == 0 else r * 0.42
        pts.append(pt(cx, cy, rr * math.cos(a), rr * math.sin(a) - r * 0.06))
    return pts


# ------------------------------------------------------------------------------- list rows

def row_base(m, cat="Wireframe;List"):
    """a list row's own sheet: transparent, divider at the bottom"""
    m.geom(invisible())
    m.geom(stroke(P(16), "0", minus("Width", P(16)), "0", comment="die Trennlinie"))
    four_points(m)
    category(m, cat)


def two_runs(m):
    m.char_rows = [{"Color": INK, "Size": "8 pt", "Style": "1"}, {"Color": MID, "Size": "7 pt", "Style": "0"}]


ITEM2 = T("Listeneintrag\n{cp 1}Untertitel", "List item\n{cp 1}Subtitle", "Elemento de lista\n{cp 1}Subtítulo",
          "Voce di elenco\n{cp 1}Sottotitolo", "Élément de liste\n{cp 1}Sous-titre")


def list_item():
    m = WM("list_item", "List item", T("Listeneintrag", "List item", "Elemento de lista", "Voce di elenco", "Élément de liste"),
           T("Eine schlichte Listenzeile mit Text; stapeln Sie mehrere untereinander.", "A plain list row with text; stack several of them.",
             "Una fila de lista sencilla con texto; apile varias.", "Una semplice riga di elenco con testo; impilane diverse.",
             "Une ligne de liste simple avec du texte ; empilez-en plusieurs."),
           T("Liste, Listeneintrag, Zeile, Element, Eintrag", "list, list item, row, item, entry", "lista, elemento, fila, entrada",
             "elenco, voce, riga, elemento", "liste, élément, ligne, entrée"),
           "Listenzeile 360 x 56 px: eine Zeile Text links (16 px Rand), Trennlinie unten.\n"
           "Visio: „Listenelement“ (SH-230).", 360, 56,
           text=T("Listeneintrag", "List item", "Elemento de lista", "Voce di elenco", "Élément de liste"))
    m.look(nofill=True)
    m.text_box(P(16), "Height*0.5", minus("Width", P(32)), "Height", locx="0", halign=0)
    row_base(m)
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
           "unten.  Visio: „Listenelement mit Symbol“ (SH-230).", 360, 56, text=ITEM2)
    m.look(nofill=True)
    m.cell("DisplayMode", "1")
    m.text_box(P(72), "Height*0.5", minus("Width", P(108)), "Height", locx="0", halign=0)
    two_runs(m)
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


def list_item_button():
    m = WM("list_item_button", "List item with button", T("Listeneintrag mit Schaltfläche", "List item with button", "Elemento de lista con botón",
                                                          "Voce di elenco con pulsante", "Élément de liste avec bouton"),
           prompt(T("Eine Listenzeile mit Titel, Untertitel und einer Schaltfläche rechts.", "A list row with a title, a subtitle and a button on the right.",
                    "Una fila de lista con título, subtítulo y un botón a la derecha.", "Una riga di elenco con titolo, sottotitolo e un pulsante a destra.",
                    "Une ligne de liste avec titre, sous-titre et un bouton à droite.")),
           T("Liste, Listeneintrag, Zeile, Schaltfläche, Knopf, Aktion", "list, list item, row, button, action", "lista, elemento, fila, botón, acción",
             "elenco, voce, riga, pulsante, azione", "liste, élément, ligne, bouton, action"),
           "Listenzeile 360 x 56 px: zwei Zeilen Text links, rechts eine Schaltfläche 80 x 32 px (Teil Button, primär),\n"
           "Trennlinie unten.  Visio: „Listenelement mit Schaltfläche“ (SH-230).", 360, 56, text=ITEM2)
    m.look(nofill=True)
    m.cell("DisplayMode", "1")
    m.text_box(P(16), "Height*0.5", minus("Width", P(124)), "Height", locx="0", halign=0)
    two_runs(m)
    row_base(m)
    m.part(button_part("Button", T("Öffnen", "Open", "Abrir", "Apri", "Ouvrir"), R(16, 80), (f"{S}Height*0.5", gp(32), None)))
    return m


def list_item_email():
    m = WM("list_item_email", "Email list item", T("E-Mail-Listeneintrag", "Email list item", "Elemento de lista de correo",
                                                  "Voce di elenco e-mail", "Élément de liste d'e-mails"),
           prompt(T("Eine Zeile einer Postfachliste: Absender, Betreff, Vorschau und Uhrzeit.", "A row of an inbox: sender, subject, preview and time.",
                    "Una fila de una bandeja de entrada: remitente, asunto, vista previa y hora.",
                    "Una riga di una casella di posta: mittente, oggetto, anteprima e ora.",
                    "Une ligne d'une boîte de réception : expéditeur, objet, aperçu et heure.")),
           T("E-Mail, Posteingang, Nachricht, Liste, Absender, Betreff", "email, inbox, message, list, sender, subject",
             "correo, bandeja de entrada, mensaje, lista, remitente, asunto", "e-mail, posta in arrivo, messaggio, elenco, mittente, oggetto",
             "e-mail, boîte de réception, message, liste, expéditeur, objet"),
           "Listenzeile 360 x 76 px: Absender fett, Betreff und Vorschau (grau, 7 pt) als drei Zeilen des Texts, oben\n"
           "angeschlagen; die Uhrzeit oben rechts (Teil Time); Trennlinie unten.  Visio: „E-Mail-Listenelement“ (SH-230).", 360, 76,
           text=T("Max Mustermann\n{cp 1}Treffen am Montag\n{cp 2}Anbei die Unterlagen für …",
                  "John Doe\n{cp 1}Meeting on Monday\n{cp 2}Here are the documents for …",
                  "Juan Pérez\n{cp 1}Reunión del lunes\n{cp 2}Os envío los documentos …",
                  "Mario Rossi\n{cp 1}Riunione di lunedì\n{cp 2}Ecco i documenti per …",
                  "Jean Dupont\n{cp 1}Réunion de lundi\n{cp 2}Voici les documents pour …"))
    m.look(nofill=True)
    m.cell("DisplayMode", "1")
    m.text_box(P(16), minus("Height", P(10)), minus("Width", P(88)), minus("Height", P(20)), locx="0", locy="TxtHeight", valign=0, halign=0)
    m.char_rows = [{"Color": INK, "Size": "8 pt", "Style": "1"}, {"Color": INK, "Size": "8 pt", "Style": "0"},
                   {"Color": MID, "Size": "7 pt", "Style": "0"}]
    row_base(m)
    m.part(text_part("Time", T("10:24", "10:24", "10:24", "10:24", "10:24"), R(16, 56), (minus(f"{S}Height", gp(19)), gp(18), None),
                     size=7, color=MID, halign=2))
    return m


def list_item_contact():
    m = WM("list_item_contact", "Contact list item", T("Kontaktlisteneintrag", "Contact list item", "Elemento de lista de contactos",
                                                      "Voce di elenco contatti", "Élément de liste de contacts"),
           T("Eine Zeile einer Kontaktliste: Bild, Name und Telefonnummer; stapeln Sie mehrere untereinander.",
             "A row of a contact list: picture, name and phone number; stack several of them.",
             "Una fila de una lista de contactos: imagen, nombre y teléfono; apile varias.",
             "Una riga di un elenco contatti: immagine, nome e numero di telefono; impilane diverse.",
             "Une ligne d'une liste de contacts : image, nom et numéro de téléphone ; empilez-en plusieurs."),
           T("Kontakt, Kontaktliste, Adressbuch, Person, Telefon, Liste", "contact, contact list, address book, person, phone, list",
             "contacto, lista de contactos, agenda, persona, teléfono", "contatto, rubrica, persona, telefono, elenco",
             "contact, liste de contacts, carnet d'adresses, personne, téléphone"),
           "Listenzeile 360 x 56 px: rundes Personenbild links (Teil Avatar), Name fett und Telefonnummer grau als zwei\n"
           "Zeilen des Texts, rechts ein Telefon (Teil Ink); Trennlinie unten.  Visio: „Kontaktlistenelement“ (SH-230).", 360, 56,
           text={l: f"{PERSON[l]}\n{{cp 1}}{PHONE[l]}" for l in LANGS})
    m.look(nofill=True)
    m.cell("DisplayMode", "1")
    m.text_box(P(72), "Height*0.5", minus("Width", P(116)), "Height", locx="0", halign=0)
    two_runs(m)
    row_base(m)
    m.part(avatar_part("Avatar", P(36), "Height*0.5", P(20)))
    k = WPart("Ink")
    k.look(nofill=True, weight=1)
    k.geom(ic_phone(minus("Width", P(28)), "Height*0.5"))
    m.part(k)
    return m


# ------------------------------------------------------------------------------- tiles

def tile_grid():
    m = WM("tile_grid", "Tile grid", T("Kachelraster", "Tile grid", "Cuadrícula de mosaicos", "Griglia di riquadri", "Grille de vignettes"),
           T("Ein Raster aus Kacheln; Spalten und Zeilen (je 1 bis 4) wählen Sie im Kontextmenü oder ziehen die gelben Punkte.",
             "A grid of tiles; choose columns and rows (1 to 4 each) from the shortcut menu or drag the yellow handles.",
             "Una cuadrícula de mosaicos; elija columnas y filas (de 1 a 4) en el menú contextual o arrastre los controladores amarillos.",
             "Una griglia di riquadri; scegli colonne e righe (da 1 a 4) dal menu di scelta rapida o trascina le maniglie gialle.",
             "Une grille de vignettes ; choisissez colonnes et lignes (1 à 4) dans le menu contextuel ou faites glisser les poignées jaunes."),
           T("Gitter, Raster, Kacheln, Kachelraster, Galerie, Grid", "grid, tiles, tile grid, gallery, layout", "cuadrícula, mosaicos, galería, rejilla",
             "griglia, riquadri, galleria, layout", "grille, vignettes, galerie, mosaïque"),
           "Kachelraster: 1 bis 4 Spalten und Zeilen (Prop.Columns, Prop.Rows) aus Kacheln 96 x 96 px mit 8 px Abstand,\n"
           "jede Kachel ein Teil mit Text (Tile11 bis Tile44); Kacheln über der Zahl liegen ohne Linie und Text auf der\n"
           "letzten (JD26).  Die Größe ist Zahl x Kachel; Strecken ändert die Kachelgröße, die gelben Punkte rechts und\n"
           "unten die Zahl.  Visio: „Gitter“ (SH-230).", None, None)
    m.look(nofill=True, noline=True)
    m.cell("DisplayMode", "1")
    m.user("C", "MIN(MAX(ROUND(Prop.Columns,0),1),4)", comment="die Zahl der Spalten (1 bis 4, Shape-Daten)")
    m.user("R", "MIN(MAX(ROUND(Prop.Rows,0),1),4)", comment="die Zahl der Zeilen (1 bis 4, Shape-Daten)")
    m.user("TW", *px(96), comment="die Breite einer Kachel; Strecken ändert sie (SETATREF)")
    m.user("TH", *px(96), comment="die Höhe einer Kachel")
    m.user("G", P(8), comment="der Abstand zwischen den Kacheln")
    m.user("SW", "(Width-User.G*(User.C-1))/User.C", comment="die gezeichnete Breite einer Kachel")
    m.user("SH", "(Height-User.G*(User.R-1))/User.R", comment="die gezeichnete Höhe einer Kachel")
    m.cell("Width", "SETATREF(User.TW,SETATREFEVAL((SETATREFEXPR()-User.G*(User.C-1))/User.C))*User.C+User.G*(User.C-1)")
    m.cell("Height", "SETATREF(User.TH,SETATREFEVAL((SETATREFEXPR()-User.G*(User.R-1))/User.R))*User.R+User.G*(User.R-1)")
    # the grid grows downwards: the pin sits at the top
    m.cell("LocPinY", "Height")
    m.cell("PinY", *px(3 * 96 + 2 * 8))
    cols_l = T("Spalten", "Columns", "Columnas", "Colonne", "Colonnes")
    rows_l = T("Zeilen", "Rows", "Filas", "Righe", "Lignes")
    prop_num(m, "Columns", cols_l, T("Zahl der Spalten (1 bis 4)", "Number of columns (1 to 4)", "Número de columnas (de 1 a 4)",
                                     "Numero di colonne (da 1 a 4)", "Nombre de colonnes (1 à 4)"), 3)
    prop_num(m, "Rows", rows_l, T("Zahl der Zeilen (1 bis 4)", "Number of rows (1 to 4)", "Número de filas (de 1 a 4)",
                                  "Numero di righe (da 1 a 4)", "Nombre de lignes (1 à 4)"), 3)
    act_numbers(m, "Columns", "Columns", cols_l, 4, "User.C")
    act_numbers(m, "Rows", "Rows", rows_l, 4, "User.R")
    control(m, "Columns", "SETATREF(Prop.Columns,SETATREFEVAL(MIN(MAX(ROUND((SETATREFEXPR()+User.G)/(User.TW+User.G),0),1),4)))*(User.TW+User.G)-User.G",
            "Height*0.5", T("Spalten hinzufügen oder entfernen", "Add or remove columns", "Agregar o quitar columnas", "Aggiungi o togli colonne",
                            "Ajouter ou supprimer des colonnes"), xcon=0, ycon=1)
    control(m, "Rows", "Width*0.5",
            "Height-SETATREF(Prop.Rows,SETATREFEVAL(MIN(MAX(ROUND((Height-SETATREFEXPR()+User.G)/(User.TH+User.G),0),1),4)))*(User.TH+User.G)+User.G",
            T("Zeilen hinzufügen oder entfernen", "Add or remove rows", "Agregar o quitar filas", "Aggiungi o togli righe",
              "Ajouter ou supprimer des lignes"), xcon=1, ycon=0)
    m.geom(invisible())
    four_points(m)
    category(m, "Wireframe;Card")
    label = T("Kachel", "Tile", "Mosaico", "Riquadro", "Vignette")
    for r in range(1, 5):
        for c in range(1, 5):
            p = WPart(f"Tile{r}{c}", text=label)
            cm, rm = f"MIN({c},{S}User.C)", f"MIN({r},{S}User.R)"
            p.place(f"{S}User.SW*({cm}-0.5)+{S}User.G*({cm}-1)", f"{S}Height-{S}User.SH*({rm}-0.5)-{S}User.G*({rm}-1)",
                    f"{S}User.SW", f"{S}User.SH")
            hide = f"OR({S}User.C<{c},{S}User.R<{r})"
            p.cell("HideText", hide)
            p.look(fill=PALE)
            p.geom(box("0", "0", "Width", "Height", seed=(r + c) % 4, noshow=hide))
            p.text_box("Width*0.5", "Height*0.5", "Width", "Height", margin=4)
            m.part(p)
    return m


def text_tile():
    m = WM("text_tile", "Text tile", T("Textkachel", "Text tile", "Mosaico de texto", "Riquadro di testo", "Vignette de texte"),
           prompt(T("Eine Kachel mit Überschrift und Text.", "A tile with a heading and text.", "Un mosaico con título y texto.",
                    "Un riquadro con titolo e testo.", "Une vignette avec titre et texte.")),
           T("Kachel, Textkachel, Text, Überschrift, Tile", "tile, text tile, text, heading", "mosaico, mosaico de texto, texto, título",
             "riquadro, riquadro di testo, testo, titolo", "vignette, tuile, texte, titre"),
           "Kachel 156 x 156 px (zwei nebeneinander passen auf einen Bildschirm von 360 px), hellgrau: Überschrift\n"
           "(Teil Heading) und Text (Teil Body).  Visio: „Textkachel“ (SH-230).", 156, 156)
    card_base(m, 156, fill=PALE)
    m.part(text_part("Heading", HEADING, SPAN(12, 12), TOP(12, 24), size=10, bold=True))
    m.part(text_part("Body", T("Ein kurzer Text zur Kachel.", "A short text for the tile.", "Un texto breve del mosaico.",
                               "Un breve testo del riquadro.", "Un court texte pour la vignette."), SPAN(12, 12), FILL(40, 12), valign=0))
    return m


def media_tile():
    m = WM("media_tile", "Media tile", T("Medienkachel", "Media tile", "Mosaico multimedia", "Riquadro multimediale", "Vignette multimédia"),
           prompt(T("Eine Kachel mit Bild und Bildtitel.", "A tile with an image and its title.", "Un mosaico con imagen y título.",
                    "Un riquadro con immagine e titolo.", "Une vignette avec image et titre.")),
           T("Kachel, Medienkachel, Bild, Foto, Galerie, Tile", "tile, media tile, image, photo, gallery", "mosaico, imagen, foto, galería",
             "riquadro, immagine, foto, galleria", "vignette, image, photo, galerie"),
           "Kachel 156 x 156 px: Bildplatzhalter oben (Teil Image, 120 px), Bildtitel darunter (Teil Caption).\n"
           "Visio: „Medienkachel“ (SH-230).", 156, 156)
    card_base(m, 156, seed=2)
    m.part(image_part("Image", ALLX, TOP(0, 120), seed=3))
    m.part(text_part("Caption", T("Bildtitel", "Image title", "Título de la imagen", "Titolo immagine", "Titre de l'image"),
                     SPAN(10, 10), BOT(0, 36)))
    return m


# ------------------------------------------------------------------------------- cards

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
    card_base(m, 300)
    m.part(image_part("Image", ALLX, TOP(0, 160)))
    m.part(text_part("Heading", HEADING, SPAN(12, 12), TOP(170, 28), size=10, bold=True))
    m.part(text_part("Body", BODY, SPAN(12, 12), FILL(204, 12), valign=0))
    return m


def side_media(m, w, h0):
    """User.IW: the width of the picture on the left of a landscape card (w px, less when narrow)"""
    m.user("IW", f"MIN(User.Q*{n(w)},Width*0.45)", comment=f"die Breite des Bilds links ({n(w)} px)")
    return (f"{S}User.IW*0.5", f"{S}User.IW", None), f"{S}User.IW+{S}User.P*16"


def card_image_text_h():
    m = WM("card_image_text_h", "Horizontal image and text card", T("Bild- und Textkarte quer", "Horizontal image and text card",
                                                                    "Tarjeta horizontal de imagen y texto", "Scheda orizzontale immagine e testo",
                                                                    "Carte horizontale image et texte"),
           prompt(T("Eine Karte im Querformat: Bild links, Überschrift und Text rechts.", "A landscape card: image on the left, heading and text on the right.",
                    "Una tarjeta horizontal: imagen a la izquierda, título y texto a la derecha.",
                    "Una scheda orizzontale: immagine a sinistra, titolo e testo a destra.",
                    "Une carte horizontale : image à gauche, titre et texte à droite.")),
           T("Karte, quer, Bild, Text, Container, Teaser", "card, horizontal, landscape, image, text, container", "tarjeta, horizontal, imagen, texto, contenedor",
             "scheda, orizzontale, immagine, testo, contenitore", "carte, horizontale, image, texte, conteneur"),
           "Karte 360 x 120 px: Bild links (Teil Image, 120 px breit, höchstens 45 % der Breite), Überschrift (Teil Heading)\n"
           "und Text (Teil Body) rechts.  Visio: „Bild- und Textkarte 2“ (SH-230), „Bild- und Textcontainer“ (SH-237).", 360, 120)
    card_base(m, 120, seed=1)
    ix, x0 = side_media(m, 120, 120)
    m.part(image_part("Image", ix, ALLY, seed=2))
    m.part(text_part("Heading", HEADING, SPANF(x0, 16), TOP(12, 26), size=10, bold=True))
    m.part(text_part("Body", BODY, SPANF(x0, 16), FILL(42, 12), valign=0))
    return m


def video_bits(m, cx, cy, r, badge_x, badge_y):
    """the parts of a video card after its texts: play button and duration"""
    p = WPart("Play")
    p.look(fill=DARK, weight=1.25)
    p.geom(ic_play(cx, cy, r))
    m.part(p)
    b = at(WPart("Duration", text=DURATION), badge_x, badge_y)
    b.look(fill=DARK, text=WHITE, size=7)
    b.geom(box("0", "0", "Width", "Height", seed=1))
    b.text_box("Width*0.5", "Height*0.5", "Width", "Height")
    m.part(b)


def card_video_text():
    m = WM("card_video_text", "Video and text card", T("Video- und Textkarte", "Video and text card", "Tarjeta de vídeo y texto",
                                                       "Scheda video e testo", "Carte vidéo et texte"),
           prompt(T("Eine Karte mit Video, Überschrift und Text.", "A card with a video, a heading and text.", "Una tarjeta con vídeo, título y texto.",
                    "Una scheda con video, titolo e testo.", "Une carte avec vidéo, titre et texte.")),
           T("Karte, Video, Film, Clip, Text, Videoclip", "card, video, movie, clip, text, video clip", "tarjeta, vídeo, clip, texto",
             "scheda, video, filmato, clip, testo", "carte, vidéo, film, clip, texte"),
           "Karte 320 x 300 px: Videofläche oben (Teil Video, 160 px) mit Wiedergabeknopf (Teil Play) und Dauer (Teil\n"
           "Duration), Überschrift (Teil Heading) und Text (Teil Body).  Visio: „Video- und Textkarte 1“ (SH-230),\n"
           "„Videoclipcontainer 1“ (SH-237).", 320, 300)
    card_base(m, 300, seed=2)
    m.part(image_part("Video", ALLX, TOP(0, 160), seed=0, x=False))
    m.part(text_part("Heading", HEADING, SPAN(12, 12), TOP(170, 28), size=10, bold=True))
    m.part(text_part("Body", BODY_VIDEO, SPAN(12, 12), FILL(204, 12), valign=0))
    video_bits(m, "Width*0.5", "Height-Sheet.1!User.Q*80", "Sheet.1!User.Q*24", R(8, 40), TOP(132, 20))
    return m


def card_video_text_h():
    m = WM("card_video_text_h", "Horizontal video and text card", T("Video- und Textkarte quer", "Horizontal video and text card",
                                                                    "Tarjeta horizontal de vídeo y texto", "Scheda orizzontale video e testo",
                                                                    "Carte horizontale vidéo et texte"),
           prompt(T("Eine Karte im Querformat: Video links, Überschrift und Text rechts.", "A landscape card: video on the left, heading and text on the right.",
                    "Una tarjeta horizontal: vídeo a la izquierda, título y texto a la derecha.",
                    "Una scheda orizzontale: video a sinistra, titolo e testo a destra.",
                    "Une carte horizontale : vidéo à gauche, titre et texte à droite.")),
           T("Karte, quer, Video, Clip, Text, Videoclip", "card, horizontal, landscape, video, clip, text", "tarjeta, horizontal, vídeo, clip, texto",
             "scheda, orizzontale, video, clip, testo", "carte, horizontale, vidéo, clip, texte"),
           "Karte 360 x 120 px: Videofläche links (Teil Video, 160 px breit, höchstens 45 % der Breite) mit\n"
           "Wiedergabeknopf (Teil Play) und Dauer (Teil Duration), Überschrift und Text rechts.\n"
           "Visio: „Video- und Textkarte 2“ (SH-230), „Videoclipcontainer 2“ (SH-237).", 360, 120)
    card_base(m, 120, seed=3)
    ix, x0 = side_media(m, 160, 120)
    m.part(image_part("Video", ix, ALLY, seed=0, x=False))
    m.part(text_part("Heading", HEADING, SPANF(x0, 16), TOP(12, 26), size=10, bold=True))
    m.part(text_part("Body", BODY_VIDEO, SPANF(x0, 16), FILL(42, 12), valign=0))
    video_bits(m, "Sheet.1!User.IW*0.5", "Height*0.5", "Sheet.1!User.Q*20",
               (f"{S}User.IW-{S}User.P*28", gp(40), None), BOT(8, 20))
    return m


ROLE = T("Produktdesigner", "Product designer", "Diseñador de producto", "Designer di prodotto", "Designer produit")
BIO = T("Gestaltet Oberflächen für Apps und Websites.", "Designs interfaces for apps and websites.",
        "Diseña interfaces para apps y sitios web.", "Progetta interfacce per app e siti web.",
        "Conçoit des interfaces pour applis et sites web.")


def profile_card():
    m = WM("profile_card", "Profile card", T("Profilkarte", "Profile card", "Tarjeta de perfil", "Scheda profilo", "Carte de profil"),
           prompt(T("Eine Profilkarte: Bild in der Mitte oben, Name, Rolle, kurzer Text und eine Schaltfläche.",
                    "A profile card: picture centred at the top, name, role, a short text and a button.",
                    "Una tarjeta de perfil: imagen centrada arriba, nombre, cargo, un texto breve y un botón.",
                    "Una scheda profilo: immagine al centro in alto, nome, ruolo, un breve testo e un pulsante.",
                    "Une carte de profil : image centrée en haut, nom, fonction, un court texte et un bouton.")),
           T("Profil, Profilkarte, Person, Benutzer, Avatar, Visitenkarte", "profile, profile card, person, user, avatar",
             "perfil, tarjeta de perfil, persona, usuario, avatar", "profilo, scheda profilo, persona, utente, avatar",
             "profil, carte de profil, personne, utilisateur, avatar"),
           "Karte 320 x 288 px: rundes Personenbild 80 px in der Mitte oben (Teil Avatar), Name (Teil Name), Rolle (Teil\n"
           "Role), kurzer Text (Teil Bio), Schaltfläche unten (Teil Button, primär).  Visio: „Profilkarte 1“ (SH-230).", 320, 288)
    card_base(m, 288, seed=1)
    m.part(avatar_part("Avatar", "Width*0.5", "Height-Sheet.1!User.Q*64", "Sheet.1!User.Q*40"))
    m.part(text_part("Name", PERSON, SPAN(16, 16), TOP(114, 24), size=10, bold=True, halign=1))
    m.part(text_part("Role", ROLE, SPAN(16, 16), TOP(138, 20), color=MID, halign=1))
    m.part(text_part("Bio", BIO, SPAN(24, 24), FILL(166, 72), halign=1, valign=0))
    m.part(button_part("Button", T("Folgen", "Follow", "Seguir", "Segui", "Suivre"), CX(120), BOT(24, 36)))
    return m


def profile_card_h():
    m = WM("profile_card_h", "Horizontal profile card", T("Profilkarte quer", "Horizontal profile card", "Tarjeta de perfil horizontal",
                                                          "Scheda profilo orizzontale", "Carte de profil horizontale"),
           prompt(T("Eine Profilkarte im Querformat: Bild links, Name, Rolle und kurzer Text rechts.",
                    "A landscape profile card: picture on the left, name, role and a short text on the right.",
                    "Una tarjeta de perfil horizontal: imagen a la izquierda, nombre, cargo y un texto breve a la derecha.",
                    "Una scheda profilo orizzontale: immagine a sinistra, nome, ruolo e un breve testo a destra.",
                    "Une carte de profil horizontale : image à gauche, nom, fonction et un court texte à droite.")),
           T("Profil, Profilkarte, quer, Person, Benutzer, Avatar", "profile, profile card, horizontal, person, user, avatar",
             "perfil, tarjeta de perfil, horizontal, persona, usuario", "profilo, scheda profilo, orizzontale, persona, utente",
             "profil, carte de profil, horizontale, personne, utilisateur"),
           "Karte 360 x 120 px: rundes Personenbild 80 px links (Teil Avatar), Name, Rolle und kurzer Text rechts (Teile\n"
           "Name, Role, Bio).  Visio: „Profilkarte 2“ (SH-230).", 360, 120)
    card_base(m, 120, seed=2)
    m.part(avatar_part("Avatar", "Sheet.1!User.P*16+Sheet.1!User.Q*40", "Height*0.5", "Sheet.1!User.Q*40"))
    x0 = f"{S}User.P*32+{S}User.Q*80"
    m.part(text_part("Name", PERSON, SPANF(x0, 16), TOP(16, 24), size=10, bold=True))
    m.part(text_part("Role", ROLE, SPANF(x0, 16), TOP(40, 18), color=MID))
    m.part(text_part("Bio", BIO, SPANF(x0, 16), FILL(62, 10), valign=0))
    return m


def contact_details():
    m = WM("contact_details", "Contact details", T("Kontaktdaten", "Contact details", "Datos de contacto", "Dati di contatto", "Coordonnées"),
           prompt(T("Kontaktdaten mit Telefon, E-Mail und Adresse, je mit Symbol.", "Contact details with phone, email and address, each with an icon.",
                    "Datos de contacto con teléfono, correo y dirección, cada uno con icono.",
                    "Dati di contatto con telefono, e-mail e indirizzo, ciascuno con icona.",
                    "Coordonnées avec téléphone, e-mail et adresse, chacun avec une icône.")),
           T("Kontakt, Kontaktinformationen, Kontaktdetails, Telefon, E-Mail, Adresse", "contact, contact information, phone, email, address",
             "contacto, información de contacto, teléfono, correo, dirección", "contatti, informazioni di contatto, telefono, e-mail, indirizzo",
             "contact, coordonnées, téléphone, e-mail, adresse"),
           "Karte 320 x 184 px: Überschrift (Teil Heading), Telefon, E-Mail und Adresse (Teile Phone, Mail, Address, die\n"
           "Adresse zweizeilig) mit Symbolen links (Teil Ink).  Visio: „Kontaktinformationen“ (SH-230), „Kontaktdetails“ (SH-237).",
           320, 184)
    card_base(m, 184, seed=3)
    m.part(text_part("Heading", T("Kontakt", "Contact", "Contacto", "Contatti", "Contact"), SPAN(16, 16), TOP(14, 26), size=10, bold=True))
    m.part(text_part("Phone", PHONE, SPAN(48, 16), TOP(52, 28)))
    m.part(text_part("Mail", MAIL, SPAN(48, 16), TOP(88, 28)))
    m.part(text_part("Address", ADDRESS, SPAN(48, 16), TOP(124, 40)))
    k = WPart("Ink")
    k.look(nofill=True, weight=1)
    k.geom(ic_phone(P(28), "Height-Sheet.1!User.Q*66"))
    k.geom(ic_mail(P(28), "Height-Sheet.1!User.Q*102"))
    k.geom(ic_pin(P(28), "Height-Sheet.1!User.Q*144"))
    m.part(k)
    return m


def payment_form():
    m = WM("payment_form", "Payment form", T("Bezahlformular", "Payment form", "Formulario de pago", "Modulo di pagamento", "Formulaire de paiement"),
           prompt(T("Ein Bezahlformular: Kartennummer, Ablaufdatum, Prüfnummer und die Schaltfläche Bezahlen.",
                    "A payment form: card number, expiry date, security code and the Pay button.",
                    "Un formulario de pago: número de tarjeta, caducidad, código de seguridad y el botón Pagar.",
                    "Un modulo di pagamento: numero della carta, scadenza, codice di sicurezza e il pulsante Paga.",
                    "Un formulaire de paiement : numéro de carte, date d'expiration, cryptogramme et le bouton Payer.")),
           T("Bezahlung, Zahlung, Kreditkarte, Kasse, Formular, bezahlen", "payment, credit card, checkout, form, pay",
             "pago, tarjeta de crédito, caja, formulario, pagar", "pagamento, carta di credito, cassa, modulo, pagare",
             "paiement, carte bancaire, caisse, formulaire, payer"),
           "Karte 320 x 216 px: Überschrift (Teil Heading), Feld Kartennummer mit Kartensymbol (Teil Number), Ablauf und\n"
           "Prüfnummer nebeneinander (Teile Expiry, Code), Schaltfläche Bezahlen (Teil Pay, primär); Felder mit grauem\n"
           "Platzhalter.  Visio: „Bezahlungskarte“ (SH-230), „Bezahlung“ (SH-237).", 320, 216)
    card_base(m, 216, seed=0)
    m.part(text_part("Heading", T("Bezahlung", "Payment", "Pago", "Pagamento", "Paiement"), SPAN(16, 16), TOP(14, 26), size=10, bold=True))
    f = field_part("Number", T("Kartennummer", "Card number", "Número de tarjeta", "Numero della carta", "Numéro de carte"),
                   SPAN(16, 16), TOP(52, 40), seed=1, right=32)
    f.geom(ic_card(minus("Width", P(24)), "Height*0.5"))
    m.part(f)
    half = f"({S}Width-{S}User.P*44)*0.5"
    m.part(field_part("Expiry", T("MM/JJ", "MM/YY", "MM/AA", "MM/AA", "MM/AA"), (gp(16), half, "0"), TOP(104, 40), seed=2))
    m.part(field_part("Code", T("Prüfnummer", "Security code", "Código CVV", "Codice CVV", "Cryptogramme"),
                      (f"{S}Width-{S}User.P*16", half, "Width"), TOP(104, 40), seed=3))
    m.part(button_part("Pay", T("Bezahlen", "Pay", "Pagar", "Paga", "Payer"), SPAN(16, 16), TOP(160, 40), seed=0))
    return m


def sign_in_card():
    m = WM("sign_in_card", "Sign-in card", T("Anmeldekarte", "Sign-in card", "Tarjeta de inicio de sesión", "Scheda di accesso", "Carte de connexion"),
           prompt(T("Eine Anmeldekarte: E-Mail-Adresse, Kennwort, Schaltfläche Anmelden und ein Link für ein vergessenes Kennwort.",
                    "A sign-in card: email address, password, the Sign in button and a link for a forgotten password.",
                    "Una tarjeta de inicio de sesión: correo, contraseña, el botón Iniciar sesión y un vínculo para la contraseña olvidada.",
                    "Una scheda di accesso: e-mail, password, il pulsante Accedi e un link per la password dimenticata.",
                    "Une carte de connexion : adresse e-mail, mot de passe, le bouton Se connecter et un lien pour le mot de passe oublié.")),
           T("Anmeldung, Login, Anmelden, Kennwort, Formular, Konto", "sign in, log in, login, password, form, account",
             "inicio de sesión, acceso, contraseña, formulario, cuenta", "accesso, login, password, modulo, account",
             "connexion, identification, mot de passe, formulaire, compte"),
           "Karte 320 x 248 px: Überschrift (Teil Heading), Felder E-Mail-Adresse und Kennwort (Teile Email, Password),\n"
           "Schaltfläche Anmelden (Teil Button, primär) und Link (Teil Link).  Visio: „Anmeldekarte“ (SH-230),\n"
           "„Anmeldung“ (SH-237).", 320, 248)
    card_base(m, 248, seed=1)
    m.part(text_part("Heading", T("Anmelden", "Sign in", "Iniciar sesión", "Accedi", "Se connecter"), SPAN(16, 16), TOP(14, 26), size=10, bold=True))
    m.part(field_part("Email", T("E-Mail-Adresse", "Email address", "Correo electrónico", "Indirizzo e-mail", "Adresse e-mail"),
                      SPAN(16, 16), TOP(52, 40), seed=2))
    m.part(field_part("Password", T("Kennwort", "Password", "Contraseña", "Password", "Mot de passe"), SPAN(16, 16), TOP(104, 40), seed=3))
    m.part(button_part("Button", T("Anmelden", "Sign in", "Iniciar sesión", "Accedi", "Se connecter"), SPAN(16, 16), TOP(160, 40), seed=1))
    m.part(text_part("Link", T("Kennwort vergessen?", "Forgot your password?", "¿Olvidó su contraseña?", "Password dimenticata?",
                               "Mot de passe oublié ?"), SPAN(16, 16), TOP(210, 22), halign=1, style="4"))
    return m


def social_post():
    m = WM("social_post", "Social media post", T("Beitrag in sozialem Netzwerk", "Social media post", "Publicación en red social",
                                                 "Post sui social", "Publication sur un réseau social"),
           prompt(T("Ein Beitrag in einem sozialen Netzwerk: Profilbild, Name, Zeit, Text, Bild und die Aktionen Gefällt mir, Kommentar und Teilen.",
                    "A social network post: profile picture, name, time, text, image and the actions like, comment and share.",
                    "Una publicación en una red social: foto de perfil, nombre, hora, texto, imagen y las acciones me gusta, comentar y compartir.",
                    "Un post sui social: foto profilo, nome, ora, testo, immagine e le azioni mi piace, commenta e condividi.",
                    "Une publication sur un réseau social : photo de profil, nom, heure, texte, image et les actions j'aime, commenter et partager.")),
           T("soziales Netzwerk, Beitrag, Post, Feed, Gefällt mir, Teilen, Kommentar", "social network, social media, post, feed, like, share, comment",
             "red social, publicación, post, me gusta, compartir, comentar", "social network, social, post, feed, mi piace, condividi, commento",
             "réseau social, publication, post, fil, j'aime, partager, commentaire"),
           "Karte 320 x 344 px: Profilbild (Teil Avatar), Name und Zeit (Teile Name, Time), mehr (drei Punkte, Teil Ink),\n"
           "Text (Teil Body), Bild (Teil Image, nimmt beim Strecken die Höhe auf) und die Aktionen Gefällt mir, Kommentar,\n"
           "Teilen (Teile Like, Comment, Share: Herz, Sprechblase, drei verbundene Punkte; kein Logo).\n"
           "Visio: „Soziale Medien-Karte“ (SH-230), „Beitrag in sozialem Netzwerk“ (SH-237).", 320, 344)
    card_base(m, 344, seed=2)
    m.part(avatar_part("Avatar", P(36), "Height-Sheet.1!User.Q*36", "Sheet.1!User.Q*20"))
    m.part(text_part("Name", PERSON, SPAN(68, 48), TOP(17, 19), bold=True))
    m.part(text_part("Time", T("vor 2 Stunden", "2 hours ago", "hace 2 horas", "2 ore fa", "il y a 2 heures"), SPAN(68, 48), TOP(36, 17),
                     size=7, color=MID))
    k = WPart("Ink")
    k.look(fill=LINE, noline=True)
    k.geom(ic_dots(minus("Width", P(26)), "Height-Sheet.1!User.Q*36"))
    m.part(k)
    m.part(text_part("Body", T("Heute ein neues Projekt gestartet – bald gibt es mehr zu sehen!", "Started a new project today – more to see soon!",
                               "Hoy empezamos un proyecto nuevo: ¡pronto habrá más que ver!",
                               "Oggi è iniziato un nuovo progetto: presto ci sarà altro da vedere!",
                               "Nouveau projet lancé aujourd'hui – plus de détails bientôt !"), SPAN(16, 16), TOP(64, 44), valign=0))
    m.part(image_part("Image", ALLX, FILL(116, 48), seed=1))
    actions = [("Like", T("Gefällt mir", "Like", "Me gusta", "Mi piace", "J'aime"), ic_heart),
               ("Comment", T("Kommentar", "Comment", "Comentar", "Commenta", "Commenter"), ic_bubble),
               ("Share", T("Teilen", "Share", "Compartir", "Condividi", "Partager"), ic_share)]
    for k, (name, label, icon) in enumerate(actions):
        p = at(WPart(name, text=label), (f"{S}Width*{n((k + 0.5) / 3)}", f"{S}Width/3", None), BOT(0, 48))
        p.look(nofill=True, weight=1, size=7)
        p.geom(icon(P(22), "Height*0.5"))
        p.text_box(P(36), "Height*0.5", minus("Width", P(38)), "Height", locx="0", halign=0)
        m.part(p)
    return m


def alert_box():
    m = WM("alert_box", "Alert box", T("Warnmeldung", "Alert box", "Cuadro de advertencia", "Riquadro di avviso", "Boîte d'avertissement"),
           prompt(T("Eine Warnmeldung mit Warnzeichen, Titel, Meldung und OK.", "An alert with a warning sign, a title, a message and OK.",
                    "Una advertencia con señal, título, mensaje y Aceptar.", "Un avviso con segnale, titolo, messaggio e OK.",
                    "Un avertissement avec signal, titre, message et OK.")),
           T("Warnung, Warnfeld, Meldung, Hinweis, Fehler, Alert", "alert, warning, message, notice, error",
             "advertencia, aviso, mensaje, error, alerta", "avviso, avvertenza, messaggio, errore, allerta",
             "avertissement, alerte, message, erreur, avis"),
           "Meldung 400 x 152 px, hellgrau: Warnzeichen links (Teil Ink), Titel fett (Teil Title), Meldung (Teil Message),\n"
           "OK unten rechts (Teil Ok, primär).  Visio: „Warnfeld“ (SH-237).", 400, 152)
    card_base(m, 152, fill=PALE, seed=1)
    k = WPart("Ink")
    k.look(fill=LINE, weight=1.5)
    k.geom(ic_warning(P(40), "Height-Sheet.1!User.Q*36"))
    m.part(k)
    m.part(text_part("Title", T("Achtung", "Warning", "Advertencia", "Attenzione", "Attention"), SPAN(72, 16), TOP(18, 26), size=10, bold=True))
    m.part(text_part("Message", T("Die Datei konnte nicht gespeichert werden.", "The file could not be saved.",
                                  "No se pudo guardar el archivo.", "Impossibile salvare il file.", "Le fichier n'a pas pu être enregistré."),
                     SPAN(72, 16), FILL(46, 56), valign=0))
    m.part(button_part("Ok", T("OK", "OK", "Aceptar", "OK", "OK"), R(16, 88), BOT(16, 32), seed=2))
    return m


def product_description():
    m = WM("product_description", "Product description", T("Produktbeschreibung", "Product description", "Descripción de producto",
                                                           "Descrizione del prodotto", "Description de produit"),
           prompt(T("Ein Produkt mit Bild, Name, Bewertung, Preis, kurzem Text und der Schaltfläche In den Warenkorb.",
                    "A product with image, name, rating, price, a short text and the Add to cart button.",
                    "Un producto con imagen, nombre, valoración, precio, un texto breve y el botón Añadir al carrito.",
                    "Un prodotto con immagine, nome, valutazione, prezzo, un breve testo e il pulsante Aggiungi al carrello.",
                    "Un produit avec image, nom, évaluation, prix, un court texte et le bouton Ajouter au panier.")),
           T("Produkt, Artikel, Shop, Preis, Warenkorb, Bewertung", "product, item, shop, price, cart, rating",
             "producto, artículo, tienda, precio, carrito, valoración", "prodotto, articolo, negozio, prezzo, carrello, valutazione",
             "produit, article, boutique, prix, panier, évaluation"),
           "Karte 520 x 216 px: Bild links (Teil Image, 184 x 184 px, höchstens 36 % der Breite), rechts Name (Teil Name),\n"
           "fünf Sterne, vier gefüllt (feste Zeichnung, Teil Rating, mit der Zahl der Bewertungen), Preis 12 pt fett (Teil\n"
           "Price), kurzer Text (Teil Description) und In den Warenkorb (Teil Button, primär).\n"
           "Visio: „Produktbeschreibung“ (SH-237).", 520, 216)
    card_base(m, 216, seed=3)
    m.user("IW", "MIN(User.Q*184,Width*0.36)", comment="die Breite des Bilds (184 px, schmaler in einer schmalen Karte)")
    x0 = f"{S}User.P*32+{S}User.IW"
    m.part(image_part("Image", (f"{S}User.P*16+{S}User.IW*0.5", f"{S}User.IW", None), TOP(16, 184), seed=2))
    m.part(text_part("Name", T("Wanderschuh", "Hiking boot", "Bota de montaña", "Scarpone da trekking", "Chaussure de randonnée"),
                     SPANF(x0, 16), TOP(14, 26), size=10, bold=True))
    r = at(WPart("Rating", text=T("(128)", "(128)", "(128)", "(128)", "(128)")), SPANF(x0, 16), TOP(42, 18))
    r.look(fill=DARK, weight=0.75, size=7, text=MID)
    for k in range(5):
        pts = star_pts(P(8 + 17 * k), "Height*0.5", 7.5)
        r.geom(sec(poly(pts), nofill=True, comment=f"Stern {k + 1}"))
        if k < 4:
            r.geom(sec(poly(pts), noline=True))
    r.text_box(P(92), "Height*0.5", minus("Width", P(92)), "Height", locx="0", halign=0)
    m.part(r)
    m.part(text_part("Price", T("89,90 €", "$89.90", "89,90 €", "89,90 €", "89,90 €"), SPANF(x0, 16), TOP(62, 30), size=12, bold=True))
    m.part(text_part("Description", T("Leichter, wasserdichter Schuh für lange Touren.", "Light, waterproof boot for long hikes.",
                                      "Bota ligera e impermeable para rutas largas.", "Scarpone leggero e impermeabile per lunghe escursioni.",
                                      "Chaussure légère et imperméable pour les longues randonnées."), SPANF(x0, 16), FILL(96, 64), valign=0))
    m.part(button_part("Button", T("In den Warenkorb", "Add to cart", "Añadir al carrito", "Aggiungi al carrello", "Ajouter au panier"),
                       (x0, f"MIN({S}User.P*176,MAX(0,{S}Width-({x0})-{S}User.P*16))", "0"), BOT(16, 40), seed=1))
    return m


# ------------------------------------------------------------------------------- per folder

def masters(folder):
    """the masters this module gives the folder, in order (mobile and web share their copies)"""
    if folder == "wf_mobile_containers":
        return [list_item(), list_item_icon(), list_item_button(), list_item_email(), list_item_contact(), tile_grid(), text_tile(),
                media_tile(), card_image_text(), card_image_text_h(), card_video_text(), card_video_text_h(), profile_card(),
                profile_card_h(), contact_details(), payment_form(), sign_in_card(), social_post()], {}
    if folder == "wf_web_containers":
        return [alert_box(), social_post(), card_video_text(), card_video_text_h(), sign_in_card(), product_description(),
                contact_details(), card_image_text_h(), payment_form()], {}
    return [], {}

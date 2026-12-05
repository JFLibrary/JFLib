#!/usr/bin/env python3
# wf_cards.py -- (JD39) cards, tiles and list rows of the wireframe stencils (SH-230 Mobile Karten und
# Container, the cards of SH-237 Webcontainer).  Used by make_wireframe.py (masters(folder)); not a
# generator itself.  The look and the units: wf_common.py.
#
# A card is a group: its own box (DisplayMode 1, behind the parts) and parts for the image, the
# heading and the text; a second click edits a part's text.

from wf_common import (WM, WPart, T, P, px, q, n, LANGS, plus, minus, box, stroke, strokes, circle, pill, tri, chevron, cross,
                       sec, poly, moveto, lineto, arcto, hide_or, rgb, pick, prop_list, prop_bool, prop_num, act_list,
                       act_numbers, act_toggle, control, four_points, category, container, cells5,
                       INK, LINE, MID, SOFT, PALE, WHITE, DARK)
from wf_controls import text_only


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



def masters(folder):
    """the masters this module gives the folder, in order"""
    if folder == "wf_mobile_containers":
        return [list_item_icon(), card_image_text()], {}
    if folder == "wf_web_containers":
        return [], {}
    return [], {}

#!/usr/bin/env python3
# sw_memory.py -- (JD42) SH-247 Speicherobjekte.  Used by make_software.py; not a generator itself; shared helpers in
# sw_parts.py, looks and units in sw_common.py.

import os
import re

import wf_controls as wfc
from sw_common import (WM, WPart, SM, SPart, T, P, px, mm, q, n, LANGS, five, sec, poly, moveto, lineto, ellipse_row, plus, minus,
                       prop_text, prop_bool, prop_num, prop_list, act_toggle, act_list, control, four_points, category, text_block,
                       rect_rows, flow, line_part, HERE)
from sw_dfd import cloud_rows, cloud_points
from sw_parts import cat, line1d, lollipop, cells_bar, composite, SYMBOLS, IFACE_PROMPT, IFACE_KW

# ------------------------------------------------------------------------------- SH-247 Speicherobjekte

def array():
    m = WM("array", "Array", T("Array", "Array", "Matriz", "Array", "Tableau"),
           T("Array: Zellen nebeneinander; Anzahl in den Shape-Daten, der gelbe Punkt rechts fügt Zellen hinzu, Werte per zweitem Klick.",
             "Array: cells side by side; count in the shape data, the yellow handle on the right adds cells, values with a second click.",
             "Matriz: celdas una al lado de otra; número en los datos de forma, el controlador amarillo añade celdas, valores con un segundo clic.",
             "Array: celle affiancate; numero nei dati forma, la maniglia gialla a destra aggiunge celle, valori con un secondo clic.",
             "Tableau : cellules côte à côte ; nombre dans les données de forme, la poignée jaune à droite ajoute des cellules, valeurs par un second clic."),
           T("Array, Feld, Vektor, Zellen, Speicher, Datenstruktur", "array, vector, cells, memory, data structure", "matriz, vector, celdas, memoria",
             "array, vettore, celle, memoria", "tableau, vecteur, cellules, mémoire"),
           "Array: 1 bis 16 Zellen zu 40 x 40 px (8 mm), Teile mit eigenem Text (Vorgabe der Index), 2 px Fuge; Mechanik der\n"
           "Leisten aus JD39 (wf_controls.bar).  Visio: „Array“.", None, 40)
    cells_bar(m, False, 1, 16, 8, 40, [{l: str(k) for l in LANGS} for k in range(16)])
    m.geom(sec(rect_rows("0", "0", "Width", "Height"), nofill=True, noline=True))
    four_points(m)
    cat(m, "Memory;Array")
    return m


STACK = [T(f"Element {k}", f"Item {k}", f"Elemento {k}", f"Elemento {k}", f"Élément {k}") for k in range(1, 13)]


def stack():
    m = WM("stack", "Stack", T("Stapel oder Heap", "Stack or heap", "Pila o montón", "Stack o heap", "Pile ou tas"),
           T("Stapel: Elemente übereinander, das oberste zuerst; Anzahl in den Shape-Daten, Werte per zweitem Klick.",
             "Stack: items on top of each other, the top one first; count in the shape data, values with a second click.",
             "Pila: elementos uno sobre otro, el superior primero; número en los datos de forma, valores con un segundo clic.",
             "Stack: elementi uno sopra l'altro, quello in cima per primo; numero nei dati forma, valori con un secondo clic.",
             "Pile : éléments empilés, celui du dessus en premier ; nombre dans les données de forme, valeurs par un second clic."),
           T("Stapel, Stack, Heap, Speicher, LIFO, Datenstruktur", "stack, heap, memory, LIFO, data structure", "pila, montón, memoria, LIFO",
             "stack, heap, memoria, LIFO", "pile, tas, mémoire, LIFO"),
           "Stapel 150 px breit: 1 bis 12 Elemente zu 30 px untereinander (wächst nach unten), 2 px Fuge.\n"
           "Visio: „Stapel oder Heap“.", 150, None)
    cells_bar(m, True, 1, 12, 5, 30, STACK)
    m.geom(sec(rect_rows("0", "0", "Width", "Height"), nofill=True, noline=True))
    four_points(m)
    cat(m, "Memory;Stack")
    return m


def list_node(double):
    if double:
        file, nu, names = "node_double", "Doubly linked list node", T("Knoten doppelt verkettet", "Doubly linked node", "Nodo doblemente enlazado",
                                                                     "Nodo a doppio collegamento", "Nœud doublement chaîné")
        visio = "Knoten dopp. verk. Liste"
    else:
        file, nu, names = "node_single", "Singly linked list node", T("Knoten einfach verkettet", "Singly linked node", "Nodo enlazado simple",
                                                                     "Nodo a collegamento singolo", "Nœud simplement chaîné")
        visio = "Knoten einf. verk. Liste"
    m = SM(file, nu, names,
           T("Knoten einer verketteten Liste: die Daten und " + ("je ein Zeiger auf den vorigen und den nächsten Knoten." if double else
                                                                 "ein Zeiger auf den nächsten Knoten."),
             "Node of a linked list: the data and " + ("a pointer each to the previous and the next node." if double else "a pointer to the next node."),
             "Nodo de una lista enlazada: los datos y " + ("un puntero al nodo anterior y otro al siguiente." if double else "un puntero al nodo siguiente."),
             "Nodo di una lista collegata: i dati e " + ("un puntatore al nodo precedente e uno al successivo." if double else
                                                         "un puntatore al nodo successivo."),
             "Nœud d'une liste chaînée : les données et " + ("un pointeur vers le nœud précédent et un vers le suivant." if double else
                                                             "un pointeur vers le nœud suivant.")),
           T("Knoten, Liste, verkettet, Zeiger, Datenstruktur", "node, list, linked, pointer, data structure", "nodo, lista, enlazada, puntero",
             "nodo, lista, collegata, puntatore", "nœud, liste, chaînée, pointeur"),
           ("Knoten 35 x 10 mm: Zeigerfeld links und rechts je 7,5 mm" if double else "Knoten 25 x 10 mm: Zeigerfeld rechts 7,5 mm")
           + ", Punkt in der Linienfarbe, 1 mm Fuge zum\nDatenfeld (Teile).  Visio: „" + visio + "“.",
           mm(35 if double else 25, 1.4 if double else 1), mm(10, 0.4))
    m.user("Z", "7.5 mm", "0.3 in", comment="die Breite eines Zeigerfelds")
    m.cell("LockTextEdit", "1")
    four_points(m)
    m.cell("ObjType", "1")
    cat(m, "Memory;Node")
    left = "Sheet.1!User.Z" if double else "0"
    d = SPart("Data", text=T("Daten", "Data", "Datos", "Dati", "Données"))
    d.place(f"({left}+Sheet.1!Width-Sheet.1!User.Z)*0.5", "Sheet.1!Height*0.5", f"Sheet.1!Width-Sheet.1!User.Z-{left}-1 mm" if not double
            else "Sheet.1!Width-Sheet.1!User.Z*2-2 mm", "Sheet.1!Height")
    d.geom(sec(rect_rows("0", "0", "Width", "Height")))
    m.part(d)
    for name, x in (("Next", "Sheet.1!Width-Sheet.1!User.Z*0.5"),) + ((("Prev", "Sheet.1!User.Z*0.5"),) if double else ()):
        p = SPart(name)
        p.place(x, "Sheet.1!Height*0.5", "Sheet.1!User.Z", "Sheet.1!Height")
        p.cell("LockTextEdit", "1")
        p.geom(sec(rect_rows("0", "0", "Width", "Height")))
        m.part(p)
        dot = SPart(name + "Dot", comment="der Punkt des Zeigers (Linienfarbe, in Kontrast die Schrift)")
        dot.place(x, "Sheet.1!Height*0.5", "2 mm", "2 mm")
        dot.cells(FillForegnd="GUARD(IF(Sheet.1!LinePattern=0,Sheet.1!Char.Color,Sheet.1!LineColor))", FillBkgnd="FillForegnd", LinePattern="0",
                  LockTextEdit="1")
        dot.geom(sec([ellipse_row("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")], noline=True))
        m.part(dot)
    return m


def pointer():
    return line1d("pointer_line", "Pointer arrow", T("Zeiger (1-D)", "Pointer (1-D)", "Puntero (1-D)", "Puntatore (1-D)", "Pointeur (1-D)"),
                  T("Zeiger: ein Pfeil, der mit einem Punkt beginnt; legen Sie ihn vom Zeigerfeld zum Ziel.",
                    "Pointer: an arrow that starts with a dot; lay it from the pointer field to the target.",
                    "Puntero: una flecha que empieza con un punto; trácela del campo del puntero al destino.",
                    "Puntatore: una freccia che inizia con un punto; tracciala dal campo del puntatore alla destinazione.",
                    "Pointeur : une flèche qui commence par un point ; tracez-la du champ du pointeur à la cible."),
                  T("Zeiger, Pointer, Pfeil, Verweis, Speicher", "pointer, arrow, reference, memory", "puntero, flecha, referencia, memoria",
                    "puntatore, freccia, riferimento, memoria", "pointeur, flèche, référence, mémoire"),
                  "Zeiger (1-D): 1D-Linie 20 mm, Linienende 10 (Punkt) am Anfang, 13 am Ende.  Visio: „Zeiger (1-D)“.", 20, 10, 13,
                  categories="Memory;Pointer")


# ------------------------------------------------------------------------------- helpers of this module

def text_cells(s, x, y, w, h, halign=1, margin="1 mm"):
    """the six text block cells, margins and alignment of a part (formulas in its own box)"""
    s.cells(TxtPinX=x, TxtPinY=y, TxtWidth=w, TxtHeight=h, TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", VerticalAlign="1")
    for c in ("LeftMargin", "RightMargin", "TopMargin", "BottomMargin"):
        s.cell(c, margin)
    if halign != 1:
        s.para_rows = [{"HorzAlign": str(halign)}]
    return s


def label_part(name, text, x, y, w, h, halign, comment):
    """a text beside the group on the page: a part without geometry whose text comes from the connector list (like the
    text of sw_parts.line1d), readable in Kontrast too, where the text of Normal is white for full fills"""
    p = SPart(name, text=text, comment=comment, style="Connector")
    p.place(x, y, w, h)
    p.cells(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", BeginArrow="0", EndArrow="0")
    text_cells(p, "Width*0.5", "Height*0.5", "Width", "Height", halign=halign, margin="0.5 mm")
    return p


def dot_part(name):
    """the dot of a pointer field (as in list_node): the line colour, in Kontrast the text colour"""
    dot = SPart(name, comment="der Punkt des Zeigers (Linienfarbe, in Kontrast die Schrift)")
    dot.place("Sheet.1!Width*0.5", "Sheet.1!Height*0.5", "2 mm", "2 mm")
    dot.cells(FillForegnd="GUARD(IF(Sheet.1!LinePattern=0,Sheet.1!Char.Color,Sheet.1!LineColor))", FillBkgnd="FillForegnd", LinePattern="0",
              LockTextEdit="1")
    dot.geom(sec([ellipse_row("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")], noline=True))
    return dot


# ------------------------------------------------------------------------------- SH-247: the masters of JD42 wave 1

TOP_L = T("Deckfläche", "Top face", "Cara superior", "Faccia superiore", "Face supérieure")
TOP_PROMPT = T("Die Deckfläche zeigen (das oberste Element des Stapels)", "Show the top face (the topmost item of the stack)",
               "Mostrar la cara superior (el elemento superior de la pila)", "Mostra la faccia superiore (l'elemento in cima allo stack)",
               "Afficher la face supérieure (l'élément du haut de la pile)")
TOP_MENU = T("Deckfläche zeigen", "Show top face", "Mostrar cara superior", "Mostra faccia superiore", "Afficher la face supérieure")


def stack3d(top):
    if top:
        file, nu, visio = "stack3d_top", "3-D stack top", "3D-Stapel oben"
        names = T("3D-Stapel oben", "3-D stack top", "Pila 3D superior", "Stack 3D superiore", "Haut de pile 3D")
        what = T("3D-Stapel oben: das oberste Element eines räumlichen Stapels, mit Deckfläche; legen Sie 3D-Stapelelemente darunter.",
                 "3-D stack top: the topmost item of a stack drawn in 3-D, with its top face; put 3-D stack items below it.",
                 "Pila 3D superior: el elemento superior de una pila en 3D, con su cara superior; coloque elementos de pila 3D debajo.",
                 "Stack 3D superiore: l'elemento in cima a uno stack in 3D, con la faccia superiore; metti elementi di stack 3D sotto.",
                 "Haut de pile 3D : l'élément du haut d'une pile en 3D, avec sa face supérieure ; placez des éléments de pile 3D dessous.")
    else:
        file, nu, visio = "stack3d_item", "3-D stack item", "3D-Stapelelement"
        names = T("3D-Stapelelement", "3-D stack item", "Elemento de pila 3D", "Elemento di stack 3D", "Élément de pile 3D")
        what = T("3D-Stapelelement: ein Element eines räumlichen Stapels, Vorder- und Seitenfläche; stapeln Sie die Elemente untereinander.",
                 "3-D stack item: an item of a stack drawn in 3-D, front and side face; stack the items one below the other.",
                 "Elemento de pila 3D: un elemento de una pila en 3D, cara frontal y lateral; apile los elementos uno debajo de otro.",
                 "Elemento di stack 3D: un elemento di uno stack in 3D, faccia frontale e laterale; impila gli elementi uno sotto l'altro.",
                 "Élément de pile 3D : un élément d'une pile en 3D, face avant et côté ; empilez les éléments les uns sous les autres.")
    menu = T(" Die Deckfläche schaltet das Kontextmenü.", " The shortcut menu switches the top face.",
             " El menú contextual activa la cara superior.", " Il menu di scelta rapida attiva la faccia superiore.",
             " Le menu contextuel affiche la face supérieure.")
    m = SM(file, nu, names, {l: what[l] + menu[l] for l in LANGS},
           T("Stapel, 3D, Element, Stack, Speicher, räumlich", "stack, 3-D, item, memory, three-dimensional, layer", "pila, 3D, elemento, memoria",
             "stack, 3D, elemento, memoria", "pile, 3D, élément, mémoire"),
           f"{names['de']}: Scheibe 35 x 15 mm (US 1,4 x 0,6 in): vorn die Fläche der Gruppe (Text), rechts die Seite (Teil Side,\n"
           "SHADE 50), oben die Deckfläche (Teil Top, TINT 40), beide um die Tiefe 5 mm schräg nach rechts oben (45°).  Die\n"
           "Deckfläche zeigt Prop.Top (Kontextmenü); " + ("das Oberteil hat sie, " if top else "das Element hat sie nicht, ") +
           "sonst sind beide Master gleich.  Zum Stapeln liegt\n"
           "die Unterkante eines Elements auf der Oberkante der Vorderseite des nächsten (10 mm Versatz, Kästen im 5-mm-Raster).\n"
           "Rounding 0 an allen drei Flächen (begründete Ausnahme wie JD26s 3D-Feld: sonst rundet ein Design jede Fläche einzeln).\n"
           f"Visio: „{visio}“.", mm(35, 1.4), mm(15, 0.6), text=T("Element", "Item", "Elemento", "Elemento", "Élément"))
    m.user("D", "MIN(5 mm,Width*0.3,Height*0.45)", "MIN(0.2 in,Width*0.3,Height*0.45)", comment="die Tiefe (schräg nach rechts oben)")
    prop_bool(m, "Top", TOP_L, TOP_PROMPT, "TRUE" if top else "FALSE")
    act_toggle(m, "Top", "Top", TOP_MENU)
    m.geom(sec(rect_rows("0", "0", "Width-User.D", "Height-User.D"), comment="die Vorderseite"))
    text_block(m, x="(Width-User.D)*0.5", y="(Height-User.D)*0.5", w="Width-User.D", h="Height-User.D")
    m.conn("(Width-User.D)*0.5", "0", 0, 1).conn("Width", "Height*0.5", -1, 0)
    m.conn("IF(Prop.Top,(Width+User.D)*0.5,(Width-User.D)*0.5)", "IF(Prop.Top,Height,Height-User.D)", 0, -1).conn("0", "(Height-User.D)*0.5", 1, 0)
    m.cells(ObjType="1", DisplayMode="1", Rounding="0 mm")
    cat(m, "Memory;Stack")
    d = "Sheet.1!User.D"
    side = SPart("Side", comment="die Seite (dunkler)")
    side.cells(LockTextEdit="1", FillForegnd='THEMEGUARD(SHADE(THEMEVAL("FillColor"),50))', FillBkgnd="FillForegnd", Rounding="0 mm")
    side.geom(sec(poly([(f"Width-{d}", "0"), ("Width", d), ("Width", "Height"), (f"Width-{d}", f"Height-{d}")])))
    m.part(side)
    tp = SPart("Top", comment="die Deckfläche (heller), nur mit Prop.Top")
    tp.cells(LockTextEdit="1", FillForegnd='THEMEGUARD(TINT(THEMEVAL("FillColor"),40))', FillBkgnd="FillForegnd", Rounding="0 mm")
    tp.geom(sec(poly([("0", f"Height-{d}"), (f"Width-{d}", f"Height-{d}"), ("Width", "Height"), (d, "Height")]), noshow="NOT(Sheet.1!Prop.Top)"))
    m.part(tp)
    return m


def stack_pointer():
    m = line1d("stack_pointer", "Stack pointer", T("Stapelzeiger", "Stack pointer", "Puntero de pila", "Puntatore dello stack", "Pointeur de pile"),
               T("Stapelzeiger: ein Pfeil mit „SP“, der auf das oberste Element eines Stapels zeigt.",
                 "Stack pointer: an arrow labelled “SP” that points to the top item of a stack.",
                 "Puntero de pila: una flecha con «SP» que señala el elemento superior de una pila.",
                 "Puntatore dello stack: una freccia con «SP» che punta all'elemento in cima allo stack.",
                 "Pointeur de pile : une flèche marquée « SP » qui pointe vers l'élément du haut d'une pile."),
               T("Stapelzeiger, SP, Zeiger, Stapel, Pfeil, Speicher", "stack pointer, SP, pointer, stack, arrow, memory",
                 "puntero de pila, SP, puntero, pila, flecha", "puntatore dello stack, SP, puntatore, stack, freccia",
                 "pointeur de pile, SP, pointeur, pile, flèche"),
               "Stapelzeiger: 1D-Linie 15 mm der Verbinder-Liste, Linienende 13 am Ende; der Text („SP“) vor dem Anfang (Block 10 x 5 mm,\n"
               "Mitte 6 mm vor dem Anfang, bleibt beim Drehen waagrecht).  Visio: „Stapelzeiger“.", 15, 0, 13,
               text=T("SP", "SP", "SP", "SP", "SP"), categories="Memory;Pointer")
    m.cells(TxtWidth=("10 mm", "0.4 in"), TxtPinX=("-6 mm", "-0.24 in"), TxtPinY="Height*0.5")
    return m


def pointer_cell():
    m = SM("pointer_cell", "Pointer cell", T("Zeiger", "Pointer", "Puntero", "Puntatore", "Pointeur"),
           T("Zeiger: eine Speicherzelle mit einem Punkt, an dem ein Zeigerpfeil beginnt; ihr Name steht links, per zweitem Klick.",
             "Pointer: a memory cell with a dot where a pointer arrow starts; its name is on the left, with a second click.",
             "Puntero: una celda de memoria con un punto donde empieza una flecha de puntero; su nombre a la izquierda, con un segundo clic.",
             "Puntatore: una cella di memoria con un punto da cui parte una freccia; il nome è a sinistra, con un secondo clic.",
             "Pointeur : une cellule mémoire avec un point d'où part une flèche ; son nom est à gauche, par un second clic."),
           T("Zeiger, Pointer, Zelle, Adresse, Speicher, Referenz", "pointer, cell, address, memory, reference", "puntero, celda, dirección, memoria",
             "puntatore, cella, indirizzo, memoria", "pointeur, cellule, adresse, mémoire"),
           "Zeiger: Zelle 10 x 10 mm (US 0,4 x 0,4 in), Punkt 2 mm in der Mitte wie bei den Knoten (Linienfarbe, in Kontrast die\n"
           "Schrift); der Name links als Teil Name (Text der Verbinder-Liste, auch in Kontrast lesbar), die Zelle selbst ohne Text\n"
           "(LockTextEdit); fünfter Verbindungspunkt auf dem Punkt für den Anfang von „Zeiger (1-D)“.  Visio: „Zeiger“.",
           mm(10, 0.4), mm(10, 0.4))
    m.cell("LockTextEdit", "1")
    m.geom(sec(rect_rows("0", "0", "Width", "Height")))
    four_points(m)
    m.conn("Width*0.5", "Height*0.5", 0, 0)
    m.cells(ObjType="1", DisplayMode="1")
    cat(m, "Memory;Pointer")
    m.part(dot_part("Dot"))
    m.part(label_part("Name", T("Zeiger", "Pointer", "Puntero", "Puntatore", "Pointeur"), "-13 mm", "Sheet.1!Height*0.5", "25 mm", "5 mm", 2,
                      "der Name links neben der Zelle"))
    return m


def section_boundary():
    m = line1d("section_boundary", "Memory section boundary",
               T("Abschnittsgrenze", "Section boundary", "Límite de sección", "Limite di sezione", "Limite de section"),
               T("Abschnittsgrenze: eine gestrichelte Linie quer über einen Speicherbereich, wo ein Abschnitt endet; der Text ist die Adresse.",
                 "Section boundary: a dashed line across a memory area where a section ends; the text is the address.",
                 "Límite de sección: una línea discontinua a través de un área de memoria donde termina una sección; el texto es la dirección.",
                 "Limite di sezione: una linea tratteggiata attraverso un'area di memoria dove finisce una sezione; il testo è l'indirizzo.",
                 "Limite de section : une ligne en tirets à travers une zone mémoire où une section se termine ; le texte est l'adresse."),
               T("Abschnittsgrenze, Grenze, Adresse, Speicher, gestrichelt, Linie", "section boundary, boundary, address, memory, dashed, line",
                 "límite de sección, dirección, memoria, discontinua", "limite di sezione, indirizzo, memoria, tratteggiata",
                 "limite de section, adresse, mémoire, tirets"),
               "Abschnittsgrenze: gerade 1D-Linie 40 mm der Verbinder-Liste, gestrichelt (LinePattern 2), ohne Linienenden; der Text\n"
               "(die Adresse) links über der Linie, ab dem Anfang (Block 25 x 5 mm, bleibt beim Drehen waagrecht).\n"
               "Visio: „Abschnittsbegrenzung“.", 40, 0, 0, pattern=2, text=T("0x1000", "0x1000", "0x1000", "0x1000", "0x1000"),
               categories="Memory;Boundary")
    m.cells(TxtPinX="0", TxtLocPinX="0")
    m.para_rows = [{"HorzAlign": "0"}]
    return m


def data_block():
    m = SM("data_block", "Memory data block", T("Datenblock", "Data block", "Bloque de datos", "Blocco di dati", "Bloc de données"),
           T("Datenblock: ein Block im Speicher, oben links seine Adresse (zweiter Klick), in der Mitte der Inhalt.",
             "Data block: a block in memory, its address at the top left (second click), the content in the middle.",
             "Bloque de datos: un bloque en memoria, su dirección arriba a la izquierda (segundo clic), el contenido en el centro.",
             "Blocco di dati: un blocco in memoria, l'indirizzo in alto a sinistra (secondo clic), il contenuto al centro.",
             "Bloc de données : un bloc en mémoire, son adresse en haut à gauche (second clic), le contenu au milieu."),
           T("Datenblock, Block, Speicher, Adresse, Puffer, Daten", "data block, block, memory, address, buffer, data", "bloque de datos, memoria, dirección, búfer",
             "blocco di dati, memoria, indirizzo, buffer", "bloc de données, mémoire, adresse, tampon"),
           "Datenblock: hoher Kasten 25 x 35 mm (US 1 x 1,5 in), Text der Gruppe (Inhalt) mittig darunter; oben links die Adresse\n"
           "als Teil Address ohne Geometrie (Zeile 5 mm, eigener Text, liegt auf der Fläche).  Visio: „Datenblock“.", mm(25, 1), mm(35, 1.5),
           text=T("Daten", "Data", "Datos", "Dati", "Données"))
    m.user("A", "MIN(5 mm,Height*0.3)", "MIN(0.2 in,Height*0.3)", comment="die Höhe der Adresszeile")
    m.geom(sec(rect_rows("0", "0", "Width", "Height")))
    text_block(m, y="(Height-User.A)*0.5", h="Height-User.A")
    four_points(m)
    m.cells(ObjType="1", DisplayMode="1")
    cat(m, "Memory;Block")
    a = SPart("Address", text=T("0x0000", "0x0000", "0x0000", "0x0000", "0x0000"), comment="die Adresse oben links (nur Text)")
    a.place("Sheet.1!Width*0.5", "Sheet.1!Height-Sheet.1!User.A*0.5", "Sheet.1!Width", "Sheet.1!User.A")
    text_cells(a, "Width*0.5", "Height*0.5", "Width", "Height", halign=0, margin="1 mm")
    m.part(a)
    return m


def memory_section():
    m = SM("memory_section", "Memory section", T("Speicherabschnitt", "Memory section", "Sección de memoria", "Sezione di memoria", "Section mémoire"),
           T("Speicherabschnitt: eine Klammer neben Zellen, die zusammen einen Abschnitt bilden (Stapelrahmen, Segment); der Text ist sein Name.",
             "Memory section: a bracket beside cells that form a section together (stack frame, segment); the text is its name.",
             "Sección de memoria: un corchete junto a celdas que forman juntas una sección (marco de pila, segmento); el texto es su nombre.",
             "Sezione di memoria: una parentesi accanto a celle che insieme formano una sezione (frame dello stack, segmento); il testo è il nome.",
             "Section mémoire : un crochet à côté de cellules formant ensemble une section (cadre de pile, segment) ; le texte est son nom."),
           T("Speicherabschnitt, Abschnitt, Klammer, Segment, Stapelrahmen, Speicher", "memory section, section, bracket, segment, stack frame, memory",
             "sección de memoria, corchete, segmento, marco de pila", "sezione di memoria, parentesi, segmento, frame dello stack",
             "section mémoire, crochet, segment, cadre de pile"),
           "Speicherabschnitt: 25 x 30 mm (US 1 x 1,25 in), ein reines Linien-Shape der Verbinder-Liste: links eine eckige Klammer\n"
           "über die ganze Höhe (2,5 mm tief, offen nach links zu den Zellen), in der Mitte ein Zapfen 2 mm, rechts daneben der\n"
           "Name.  Deutung: Klammer mit seitlicher Beschriftung (markiert Zellen eines Stapels oder Arrays); ein Bereich mit\n"
           "Kopf wäre ein Kasten wie der Datenblock.  Visio: „Speicherabschnitt“.", mm(25, 1), mm(30, 1.25), style="Connector",
           text=T("Abschnitt", "Section", "Sección", "Sezione", "Section"))
    m.cells(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", BeginArrow="0", EndArrow="0")
    m.user("K", "MIN(2.5 mm,Width*0.2)", "MIN(0.1 in,Width*0.2)", comment="die Tiefe der Klammer")
    m.user("Z", "MIN(2 mm,Width*0.15)", "MIN(0.08 in,Width*0.15)", comment="die Länge des Zapfens")
    m.geom(sec([moveto("0", "0"), lineto("User.K", "0"), lineto("User.K", "Height"), lineto("0", "Height"),
                moveto("User.K", "Height*0.5"), lineto("User.K+User.Z", "Height*0.5")], nofill=True, comment="die Klammer und ihr Zapfen"))
    text_block(m, x="(Width+User.K+User.Z+1 mm)*0.5", w="Width-User.K-User.Z-1 mm", halign=0)
    cat(m, "Memory;Section")
    return m


def memory_area():
    m = WM("memory_area", "Memory area", T("Speicherbereich", "Memory area", "Área de memoria", "Area di memoria", "Zone mémoire"),
           T("Speicherbereich: eine Folge von Zellen mit einer Auslassung „…“ vor der letzten; die Zahl der Zellen steht in den Shape-Daten, "
             "Werte per zweitem Klick.",
             "Memory area: a run of cells with an ellipsis “…” before the last one; the number of cells is in the shape data, values with "
             "a second click.",
             "Área de memoria: una serie de celdas con puntos suspensivos «…» antes de la última; el número de celdas está en los datos de "
             "forma, valores con un segundo clic.",
             "Area di memoria: una serie di celle con puntini «…» prima dell'ultima; il numero di celle è nei dati forma, valori con un "
             "secondo clic.",
             "Zone mémoire : une suite de cellules avec des points de suspension « … » avant la dernière ; le nombre de cellules est dans "
             "les données de forme, valeurs par un second clic."),
           T("Speicherbereich, Speicher, Zellen, Auslassung, Heap, Puffer", "memory area, memory, cells, ellipsis, heap, buffer",
             "área de memoria, memoria, celdas, montón", "area di memoria, memoria, celle, heap", "zone mémoire, mémoire, cellules, tas"),
           "Speicherbereich 150 px breit: 2 bis 12 Zellen zu 30 px (Teile, 2 px Fuge, leer: Werte per zweitem Klick), die\n"
           "letzte unten, die übrigen oben, dazwischen die Lücke 40 px (Fläche der Gruppe, Seiten gestrichelt, ihr Text „…“);\n"
           "wächst nach unten.  Mechanik der Leisten aus JD39 (wf_controls.bar, extra = Lücke; die letzte Zelle setzt draw()\n"
           "nach unten).  Deutung: ein Bereich, dessen Mitte ausgelassen ist.  Visio: „Datenspeicher“.", 150, None,
           text=T("…", "…", "…", "…", "…"))

    def draw(p, k, act, hide):
        p.place("Sheet.1!Width*0.5", f"IF(Sheet.1!User.N<={k},Sheet.1!User.S1*0.5,Sheet.1!Height-Sheet.1!User.S1*{n(k - 0.5)})", "Sheet.1!Width",
                "Sheet.1!User.S1")
        p.geom(sec(rect_rows("0", "User.P", "Width", "Height-User.P"), noshow=hide))
        p.text_box("Width*0.5", "Height*0.5", "Width", "Height")
        p.char_rows = []

    wfc.bar(m, vertical=True, nmin=2, nmax=12, ndef=4, adef=1, size=30, labels=[None] * 12, draw=draw, extra=(0, 40), active=False,
            count_prompt=T("Zahl der Zellen (2 bis 12)", "Number of cells (2 to 12)", "Número de celdas (de 2 a 12)", "Numero di celle (da 2 a 12)",
                           "Nombre de cellules (2 à 12)"))
    m.cell("LinePattern", "2")
    m.geom(sec(rect_rows("0", "User.S1", "Width", "User.S1+User.E"), noline=True, comment="die Lücke"))
    m.geom(sec([moveto("0", "User.S1"), lineto("0", "User.S1+User.E"), moveto("Width", "User.S1"), lineto("Width", "User.S1+User.E")],
               nofill=True, comment="ihre Seiten (gestrichelt)"))
    text_block(m, y="User.S1+User.E*0.5", h="User.E")
    four_points(m)
    m.cell("ObjType", "1")
    cat(m, "Memory;Area")
    return m


def byte_variable():
    m = SM("byte_variable", "Byte or variable", T("Byte oder Variable", "Byte or variable", "Byte o variable", "Byte o variabile", "Octet ou variable"),
           T("Byte oder Variable: eine einzelne Speicherzelle mit ihrem Wert; der Name steht links, per zweitem Klick.",
             "Byte or variable: a single memory cell with its value; the name is on the left, with a second click.",
             "Byte o variable: una sola celda de memoria con su valor; el nombre está a la izquierda, con un segundo clic.",
             "Byte o variabile: una singola cella di memoria con il suo valore; il nome è a sinistra, con un secondo clic.",
             "Octet ou variable : une seule cellule mémoire avec sa valeur ; le nom est à gauche, par un second clic."),
           T("Byte, Variable, Zelle, Wert, Speicher", "byte, variable, cell, value, memory", "byte, variable, celda, valor, memoria",
             "byte, variabile, cella, valore, memoria", "octet, variable, cellule, valeur, mémoire"),
           "Byte oder Variable: Zelle 10 x 10 mm (US 0,4 x 0,4 in), ihr Text der Wert; der Name links als Teil Name (Text der\n"
           "Verbinder-Liste, auch in Kontrast lesbar).  Visio: „Byte oder Variable“.", mm(10, 0.4), mm(10, 0.4),
           text=T("42", "42", "42", "42", "42"))
    m.geom(sec(rect_rows("0", "0", "Width", "Height")))
    text_block(m)
    four_points(m)
    m.cells(ObjType="1", DisplayMode="1")
    cat(m, "Memory;Variable")
    m.part(label_part("Name", T("Variable", "Variable", "Variable", "Variabile", "Variable"), "-13 mm", "Sheet.1!Height*0.5", "25 mm", "5 mm", 2,
                      "der Name links neben der Zelle"))
    return m


def memory(probe=False):
    return [stack3d(True), stack3d(False), stack(), stack_pointer(), array(), pointer_cell(), pointer(), section_boundary(), data_block(),
            memory_section(), memory_area(), byte_variable(), list_node(False), list_node(True)]



def masters(folder, probe=False):
    if folder == "sw_memory":
        return memory(probe), {}
    return [], {}

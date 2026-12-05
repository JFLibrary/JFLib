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
    m.cell("DisplayMode", "1")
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


def memory(probe=False):
    return [stack(), array(), list_node(False), list_node(True), pointer()]



def masters(folder, probe=False):
    if folder == "sw_memory":
        return memory(probe), {}
    return [], {}

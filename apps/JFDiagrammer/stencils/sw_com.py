#!/usr/bin/env python3
# sw_com.py -- (JD42) SH-242 COM und OLE.  Used by make_software.py; not a generator itself; shared helpers in
# sw_parts.py, looks and units in sw_common.py.

import os
import re

import wf_controls as wfc
from sw_common import (WM, WPart, SM, SPart, T, P, px, mm, q, n, LANGS, five, sec, poly, moveto, lineto, ellipse_row, plus, minus,
                       prop_text, prop_bool, prop_num, prop_list, act_toggle, act_list, control, four_points, category, text_block,
                       rect_rows, flow, line_part, HERE)
from sw_dfd import cloud_rows, cloud_points
from sw_parts import cat, line1d, lollipop, cells_bar, composite, SYMBOLS, IFACE_PROMPT, IFACE_KW

# ------------------------------------------------------------------------------- SH-242 COM und OLE

def com_object():
    m = SM("com_object", "COM object", T("COM-Objekt", "COM object", "Objeto COM", "Oggetto COM", "Objet COM"),
           T("COM-Objekt: ein Kasten mit Schnittstellen als Lollipops, IUnknown oben, weitere links.",
             "COM object: a box with interfaces as lollipops, IUnknown at the top, others on the left.",
             "Objeto COM: un cuadro con interfaces como piruletas, IUnknown arriba y otras a la izquierda.",
             "Oggetto COM: un riquadro con interfacce a lecca-lecca, IUnknown in alto, altre a sinistra.",
             "Objet COM : une boîte avec des interfaces en sucettes, IUnknown en haut, les autres à gauche."),
           T("COM, Objekt, Komponente, Schnittstelle, IUnknown, Lollipop", "COM, object, component, interface, IUnknown, lollipop",
             "COM, objeto, componente, interfaz", "COM, oggetto, componente, interfaccia", "COM, objet, composant, interface"),
           "COM-Objekt: Kasten 30 x 20 mm (US 1,25 x 0,75 in), Schnittstellen als Lollipops außerhalb (Teil Pops, Linien aus der\n"
           "Verbinder-Liste): eine oben (IUnknown), zwei links.  Visio: „COM-Objekt“.", mm(30, 1.25), mm(20, 0.75),
           text=T("Objekt", "Object", "Objeto", "Oggetto", "Objet"))
    m.geom(sec(rect_rows("0", "0", "Width", "Height")))
    text_block(m)
    four_points(m)
    m.cell("ObjType", "1")
    cat(m, "COM;Object")
    p = SPart("Pops", comment="die Lollipops: Stiel 6 mm, Kreis 3 mm", line_style="Connector", fill_style="Normal", text_style="Normal")
    p.cells(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", QuickStyleFillMatrix="100", BeginArrow="0", EndArrow="0",
            LockTextEdit="1")
    rows = [moveto("Width*0.5", "Height"), lineto("Width*0.5", "Height+4.5 mm"), moveto("0", "Height*0.7"), lineto("-4.5 mm", "Height*0.7"),
            moveto("0", "Height*0.3"), lineto("-4.5 mm", "Height*0.3")]
    p.geom(sec(rows, nofill=True, comment="die Stiele"))
    for cx, cy in (("Width*0.5", "Height+6 mm"), ("-6 mm", "Height*0.7"), ("-6 mm", "Height*0.3")):
        p.geom(sec([ellipse_row(cx, cy, "1.5 mm", "1.5 mm")], nofill=True))
    m.part(p)
    return m



def com_interface():
    return lollipop("com_interface", "COM interface", T("Schnittstelle", "Interface", "Interfaz", "Interfaccia", "Interface"), IFACE_PROMPT,
                    IFACE_KW, "Schnittstelle: 1D-Lollipop 12 mm, Kreis 5 mm am Ende.  Visio: „Schnittstelle“.", "COM;Interface")


def references():
    kw = T("Referenz, Verweis, Zeiger, Pfeil, COM", "reference, pointer, arrow, COM", "referencia, puntero, flecha, COM",
           "riferimento, puntatore, freccia, COM", "référence, pointeur, flèche, COM")
    return [flow("reference", "COM reference", T("Referenz", "Reference", "Referencia", "Riferimento", "Référence"),
                 T("Referenz: ein Pfeil von einem Objekt zu einem, auf das es verweist.", "Reference: an arrow from an object to one it refers to.",
                   "Referencia: una flecha de un objeto a otro al que hace referencia.", "Riferimento: una freccia da un oggetto a quello a cui fa riferimento.",
                   "Référence : une flèche d'un objet vers celui auquel il fait référence."), kw,
                 "Referenz: dynamischer Verbinder, gerade, Pfeil 13.  Visio: „Referenz“.", end=13, straight=True, categories="COM;Reference"),
            flow("weak_reference", "COM weak reference", T("Schwache Referenz", "Weak reference", "Referencia débil", "Riferimento debole",
                                                          "Référence faible"),
                 T("Schwache Referenz: ein gestrichelter Pfeil für einen Verweis ohne Besitz.", "Weak reference: a dashed arrow for a reference without ownership.",
                   "Referencia débil: una flecha discontinua para una referencia sin propiedad.",
                   "Riferimento debole: una freccia tratteggiata per un riferimento senza possesso.",
                   "Référence faible : une flèche en tirets pour une référence sans possession."), kw,
                 "Schwache Referenz: wie Referenz, gestrichelt (LinePattern 2).  Visio: „Schwache Referenz“.", end=13, pattern=2, straight=True,
                 categories="COM;Reference")]


VTABLE = [T("QueryInterface", "QueryInterface", "QueryInterface", "QueryInterface", "QueryInterface"),
          T("AddRef", "AddRef", "AddRef", "AddRef", "AddRef"), T("Release", "Release", "Release", "Release", "Release")] + \
         [T(f"Methode {k}", f"Method {k}", f"Método {k}", f"Metodo {k}", f"Méthode {k}") for k in range(1, 10)]



def vtable():
    m = WM("vtable", "V-table", T("V-Tabelle", "V-table", "Tabla V", "Tabella V", "Table V"),
           T("V-Tabelle: die Zeiger auf die Methoden einer Schnittstelle untereinander; die Anzahl steht in den Shape-Daten.",
             "V-table: the pointers to the methods of an interface in a column; the count is in the shape data.",
             "Tabla V: los punteros a los métodos de una interfaz en columna; el número está en los datos de forma.",
             "Tabella V: i puntatori ai metodi di un'interfaccia in colonna; il numero è nei dati forma.",
             "Table V : les pointeurs vers les méthodes d'une interface en colonne ; le nombre est dans les données de forme."),
           T("V-Tabelle, vtable, Methodentabelle, Zeiger, COM", "v-table, vtable, method table, pointers, COM", "tabla V, métodos, punteros, COM",
             "tabella V, metodi, puntatori, COM", "table V, méthodes, pointeurs, COM"),
           "V-Tabelle 150 px breit: 1 bis 12 Zeilen zu 30 px (Teile mit eigenem Text, 2 px Fuge), wächst nach unten;\n"
           "Mechanik der Leisten aus JD39 (wf_controls.bar), Fläche und Schrift aus dem Design.  Visio: „V-Tabelle“.", 150, None)
    cells_bar(m, True, 1, 12, 4, 30, VTABLE, halign=0)
    m.geom(sec(rect_rows("0", "0", "Width", "Height"), nofill=True, noline=True))
    four_points(m)
    cat(m, "COM;VTable")
    return m


def com_ole(probe=False):
    return [com_object(), com_interface()] + references() + [vtable()]



def masters(folder, probe=False):
    if folder == "sw_com_ole":
        return com_ole(probe), {}
    return [], {}

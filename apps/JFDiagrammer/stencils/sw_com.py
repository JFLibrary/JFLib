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
from sw_common import retarget
import sw_enterprise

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


# ------------------------------------------------------------------------------- helpers of this module

def shaded(p, k):
    """a part filled with the design's fill colour k steps darker (README › Stilregeln, JD26: several colours in one shape)"""
    p.cells(FillForegnd=f'THEMEGUARD(SHADE(THEMEVAL("FillColor"),{k}))', FillBkgnd="FillForegnd")
    return p


def text_cells(s, x, y, w, h, halign=1, margin="1 mm"):
    """the six text block cells, margins and alignment of a part (formulas in its own box)"""
    s.cells(TxtPinX=x, TxtPinY=y, TxtWidth=w, TxtHeight=h, TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", VerticalAlign="1")
    for c in ("LeftMargin", "RightMargin", "TopMargin", "BottomMargin"):
        s.cell(c, margin)
    if halign != 1:
        s.para_rows = [{"HorzAlign": str(halign)}]
    return s


def page_rows(f):
    """a sheet of paper with its top right corner cut off by f (a formula)"""
    return poly([("0", "0"), ("Width", "0"), ("Width", minus("Height", f)), (minus("Width", f), "Height"), ("0", "Height")])


def fold_part(name, f, shade=40):
    """the dog-ear of a sheet: the triangle under the cut corner, darker (a part over the sheet)"""
    p = SPart(name, comment=f"das Eselsohr (SHADE {shade}: in Kontrast ohne Linien sichtbar)")
    p.cell("LockTextEdit", "1")
    shaded(p, shade)
    p.geom(sec(poly([(minus("Width", f), "Height"), (minus("Width", f), minus("Height", f)), ("Width", minus("Height", f))])))
    return p


def page_lines(name, comment):
    """a part that draws lines on the page between the boxes of its group: Linie 2 of the connector list in the
    variant colour (sw_parts.line1d), visible in Kontrast too (unlike line_part, which is white there)"""
    p = SPart(name, comment=comment, line_style="Connector", fill_style="Normal", text_style="Normal")
    p.cells(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", QuickStyleFillMatrix="100", QuickStyleFontMatrix="100",
            BeginArrow="0", EndArrow="0", LockTextEdit="1")
    return p


# ------------------------------------------------------------------------------- SH-242: the masters of JD42 wave 1

def process_boundary():
    m = line1d("process_boundary", "Process boundary",
               T("Prozessgrenze", "Process boundary", "Límite de proceso", "Confine di processo", "Limite de processus"),
               T("Prozessgrenze: eine kräftig gestrichelte Linie zwischen den Objekten zweier Prozesse; der Text nennt die Grenze.",
                 "Process boundary: a bold dashed line between the objects of two processes; the text names the boundary.",
                 "Límite de proceso: una línea de trazos largos entre los objetos de dos procesos; el texto nombra el límite.",
                 "Confine di processo: una linea a tratti lunghi tra gli oggetti di due processi; il testo nomina il confine.",
                 "Limite de processus : une ligne en longs tirets entre les objets de deux processus ; le texte nomme la limite."),
               T("Prozessgrenze, Grenze, Prozess, Trennlinie, gestrichelt, COM", "process boundary, boundary, process, dividing line, dashed, COM",
                 "límite de proceso, límite, proceso, línea divisoria, discontinua, COM",
                 "confine di processo, confine, processo, linea di separazione, tratteggiata, COM",
                 "limite de processus, limite, processus, ligne de séparation, tirets, COM"),
               "Prozessgrenze: gerade 1D-Linie 60 mm der Verbinder-Liste, gestrichelt (LinePattern 2), ohne Linienenden; der Text\n"
               "über der Mitte (Block 40 x 5 mm, bleibt beim Drehen waagrecht).  Begründete Ausnahme: LineWeight 2 pt (wie der\n"
               "Tipp), denn die Designs geben allen Linien der Verbinder-Liste dieselbe Stärke, die Grenze soll sich aber von\n"
               "Referenzen und Verbindern abheben (die Striche wachsen mit der Stärke).  Visio: „Prozessgrenze“.",
               60, 0, 0, pattern=2, text=T("Prozessgrenze", "Process boundary", "Límite de proceso", "Confine di processo", "Limite de processus"),
               categories="COM;Boundary")
    m.cell("TxtWidth", "40 mm", "1.5 in")
    m.cell("LineWeight", "2 pt")
    return m


def ole_server():
    m = SM("ole_server", "OLE server application", T("OLE-Server", "OLE server", "Servidor OLE", "Server OLE", "Serveur OLE"),
           T("OLE-Server: eine Anwendung, die anderen Objekte bereitstellt, als Fenster mit Titelband; der Text ist ihr Name.",
             "OLE server: an application that provides objects to others, as a window with a title band; the text is its name.",
             "Servidor OLE: una aplicación que proporciona objetos a otras, como ventana con banda de título; el texto es su nombre.",
             "Server OLE: un'applicazione che fornisce oggetti ad altre, come finestra con banda del titolo; il testo è il suo nome.",
             "Serveur OLE : une application qui fournit des objets à d'autres, en fenêtre avec bandeau de titre ; le texte est son nom."),
           T("OLE, Server, Anwendung, Fenster, Programm, COM", "OLE, server, application, window, program, COM",
             "OLE, servidor, aplicación, ventana, programa, COM", "OLE, server, applicazione, finestra, programma, COM",
             "OLE, serveur, application, fenêtre, programme, COM"),
           "OLE-Server: Fenster 40 x 30 mm (US 1,5 x 1,125 in).  Die Fläche der Gruppe trägt den Namen der Anwendung; oben das\n"
           "Titelband 6 mm (Teil Band, SHADE 40, eigener Text „Server“ per zweitem Klick) mit drei Fensterknöpfen rechts als\n"
           "Löchern (je ein Abschnitt, Visio füllt gerade-ungerade: die Fläche darunter scheint durch).  Deutung: eine\n"
           "Server-Anwendung als Fenster mit Titelband „Server“.  Visio: „OLE-Server/Anwendung“.", mm(40, 1.5), mm(30, 1.125),
           text=T("Anwendung", "Application", "Aplicación", "Applicazione", "Application"))
    m.user("B", "MIN(6 mm,Height*0.4)", "MIN(0.25 in,Height*0.4)", comment="die Höhe des Titelbands")
    m.geom(sec(rect_rows("0", "0", "Width", "Height")))
    text_block(m, y="(Height-User.B)*0.5", h="Height-User.B")
    four_points(m)
    m.cells(ObjType="1", DisplayMode="1")
    cat(m, "COM;Server")
    b = SPart("Band", text=T("Server", "Server", "Servidor", "Server", "Serveur"),
              comment="das Titelband: Fläche dunkler, drei Knöpfe als Löcher (Knopf 0,4 x Bandhöhe, Fuge 0,2)")
    b.place("Sheet.1!Width*0.5", "Sheet.1!Height-Sheet.1!User.B*0.5", "Sheet.1!Width", "Sheet.1!User.B")
    shaded(b, 40)
    b.geom(sec(rect_rows("0", "0", "Width", "Height")))
    for k in range(3):
        b.geom(sec(rect_rows(f"Width-Height*{n(0.65 + 0.6 * k)}", "Height*0.3", f"Width-Height*{n(0.25 + 0.6 * k)}", "Height*0.7")))
    text_cells(b, "(Width-Height*2)*0.5", "Height*0.5", "Width-Height*2", "Height", halign=0, margin="1.5 mm")
    m.part(b)
    return m


HIER_KIDS = [T(f"Objekt {k}", f"Object {k}", f"Objeto {k}", f"Oggetto {k}", f"Objet {k}") for k in range(1, 5)]


def object_hierarchy():
    m = WM("object_hierarchy", "Object hierarchy",
           T("Objekthierarchie", "Object hierarchy", "Jerarquía de objetos", "Gerarchia di oggetti", "Hiérarchie d'objets"),
           T("Objekthierarchie: ein Objekt und die Objekte darunter als Baum; die Zahl der Unterobjekte (2 bis 4) steht in den "
             "Shape-Daten, der gelbe Punkt rechts oben fügt welche hinzu, ihre Namen per zweitem Klick.",
             "Object hierarchy: an object and the objects below it as a tree; the number of child objects (2 to 4) is in the shape "
             "data, the yellow handle at the top right adds some, their names with a second click.",
             "Jerarquía de objetos: un objeto y los objetos que dependen de él como árbol; el número de subobjetos (2 a 4) está en "
             "los datos de forma, el controlador amarillo arriba a la derecha añade más, sus nombres con un segundo clic.",
             "Gerarchia di oggetti: un oggetto e gli oggetti sotto di esso ad albero; il numero di sottooggetti (da 2 a 4) è nei dati "
             "forma, la maniglia gialla in alto a destra ne aggiunge, i nomi con un secondo clic.",
             "Hiérarchie d'objets : un objet et les objets qui en dépendent en arbre ; le nombre de sous-objets (2 à 4) est dans les "
             "données de forme, la poignée jaune en haut à droite en ajoute, leurs noms par un second clic."),
           T("Objekthierarchie, Baum, Objekt, Unterobjekt, Hierarchie, COM, OLE", "object hierarchy, tree, object, child object, hierarchy, COM, OLE",
             "jerarquía de objetos, árbol, objeto, subobjeto, COM, OLE", "gerarchia di oggetti, albero, oggetto, sottooggetto, COM, OLE",
             "hiérarchie d'objets, arbre, objet, sous-objet, COM, OLE"),
           "Objekthierarchie 150 px hoch: oben die Wurzel 150 x 40 px (Fläche der Gruppe, ihr Text), unten 2 bis 4 Unterobjekte\n"
           "zu 125 px je Platz (Kasten 115 x 40 px, Teile mit eigenem Text), die Gruppe ist Zahl x 125 px breit; flacher als\n"
           "150 px werden die Kästen niedriger (höchstens 0,3 x Höhe).  Mechanik der Leisten aus JD39 (wf_controls.bar:\n"
           "Prop.Count, Strecken ändert die Platzbreite, Punkt rechts oben fügt Unterobjekte hinzu); die Linien Stamm,\n"
           "Querbalken und je Unterobjekt ein Ast im Teil Lines (Verbinder-Liste, Äste über der Zahl mit NoShow).\n"
           "Visio: „Objekthierarchie“.", None, 150, text=T("Anwendung", "Application", "Aplicación", "Applicazione", "Application"))
    m.user("CH", "MIN(User.P*40,Height*0.3)", comment="die Höhe der Kästen (Wurzel und Unterobjekte)")
    m.user("RW", "MIN(User.P*150,Width)", comment="die Breite der Wurzel")

    def draw(p, k, act, hide):
        p.place(f"Sheet.1!User.S1*(MIN({k},Sheet.1!User.N)-0.5)", "Sheet.1!User.CH*0.5", "Sheet.1!User.S1-Sheet.1!User.P*10", "Sheet.1!User.CH")
        p.geom(sec(rect_rows("0", "0", "Width", "Height"), noshow=hide))
        p.text_box("Width*0.5", "Height*0.5", "Width", "Height", margin=2)
        p.char_rows = []

    wfc.bar(m, vertical=False, nmin=2, nmax=4, ndef=3, adef=1, size=125, labels=HIER_KIDS, draw=draw, active=False,
            count_prompt=T("Zahl der Unterobjekte (2 bis 4)", "Number of child objects (2 to 4)", "Número de subobjetos (de 2 a 4)",
                           "Numero di sottooggetti (da 2 a 4)", "Nombre de sous-objets (2 à 4)"))
    m.geom(sec(rect_rows("Width*0.5-User.RW*0.5", "Height-User.CH", "Width*0.5+User.RW*0.5", "Height"), comment="die Wurzel"))
    text_block(m, x="Width*0.5", y="Height-User.CH*0.5", w="User.RW", h="User.CH")
    four_points(m)
    m.cell("ObjType", "1")
    cat(m, "COM;Hierarchy")
    s1, ch = "Sheet.1!User.S1", "Sheet.1!User.CH"
    lines = page_lines("Lines", "die Linien von der Wurzel zu den Unterobjekten (auf der Seite: Verbinder-Liste)")
    rows = [moveto("Width*0.5", f"Height-{ch}"), lineto("Width*0.5", "Height*0.5"),
            moveto(f"{s1}*0.5", "Height*0.5"), lineto(f"{s1}*(Sheet.1!User.N-0.5)", "Height*0.5")]
    for k in (1, 2):
        rows += [moveto(f"{s1}*{n(k - 0.5)}", "Height*0.5"), lineto(f"{s1}*{n(k - 0.5)}", ch)]
    lines.geom(sec(rows, nofill=True, comment="Stamm, Querbalken und die Äste der ersten beiden"))
    for k in (3, 4):
        lines.geom(sec([moveto(f"{s1}*{n(k - 0.5)}", "Height*0.5"), lineto(f"{s1}*{n(k - 0.5)}", ch)], nofill=True,
                       noshow=f"Sheet.1!User.N<{k}"))
    m.part(lines)
    return m


MEMBERS = [T(f"Unterobjekt {k}", f"Child object {k}", f"Subobjeto {k}", f"Sottooggetto {k}", f"Sous-objet {k}") for k in range(1, 9)]


def object_model():
    m = WM("object_model", "Object model", T("Objektmodell", "Object model", "Modelo de objetos", "Modello a oggetti", "Modèle objet"),
           T("Objektmodell: ein Objekt (Kopf) mit den Objekten und Auflistungen, die es bereitstellt; ihre Zahl steht in den "
             "Shape-Daten, die Namen per zweitem Klick.",
             "Object model: an object (head) with the objects and collections it provides; their number is in the shape data, "
             "the names with a second click.",
             "Modelo de objetos: un objeto (cabecera) con los objetos y colecciones que proporciona; su número está en los datos "
             "de forma, los nombres con un segundo clic.",
             "Modello a oggetti: un oggetto (intestazione) con gli oggetti e le raccolte che fornisce; il numero è nei dati forma, "
             "i nomi con un secondo clic.",
             "Modèle objet : un objet (en-tête) avec les objets et collections qu'il fournit ; leur nombre est dans les données de "
             "forme, les noms par un second clic."),
           T("Objektmodell, Objekt, Auflistung, Unterobjekt, Automatisierung, COM, OLE",
             "object model, object, collection, child object, automation, COM, OLE", "modelo de objetos, objeto, colección, automatización, COM",
             "modello a oggetti, oggetto, raccolta, automazione, COM", "modèle objet, objet, collection, automatisation, COM"),
           "Objektmodell 150 px breit: Kopf 40 px (Fläche der Gruppe, SHADE 40, ihr Text der Name des Objekts), darunter 1 bis 8\n"
           "Zeilen zu 30 px (Teile mit eigenem Text, 2 px Fuge), wächst nach unten; Mechanik der Leisten aus JD39\n"
           "(wf_controls.bar, extra = Kopf).  Deutung: ein Objekt mit Kopf und den Objekten, die es bereitstellt, wie die\n"
           "Objektmodelle der Automatisierung (Anwendung › Dokumente, Fenster …): jede Zeile kann Ziel eines Pfeils sein; ein\n"
           "Kasten mit eingebetteten Kästen sagte dasselbe wie die Objekthierarchie.  Visio: „Objektmodell“.", 150, None,
           text=T("Objekt", "Object", "Objeto", "Oggetto", "Objet"))

    def draw(p, k, act, hide):
        p.geom(sec(rect_rows("0", "User.P", "Width", "Height-User.P"), noshow=hide))
        p.text_box(P(6), "Height*0.5", minus("Width", P(8)), "Height", locx="0", halign=0)
        p.char_rows = []

    wfc.bar(m, vertical=True, nmin=1, nmax=8, ndef=3, adef=1, size=30, labels=MEMBERS, draw=draw, extra=(40, 0), active=False,
            count_prompt=T("Zahl der Zeilen (1 bis 8)", "Number of rows (1 to 8)", "Número de filas (de 1 a 8)", "Numero di righe (da 1 a 8)",
                           "Nombre de lignes (1 à 8)"))
    m.cells(FillForegnd='THEMEGUARD(SHADE(THEMEVAL("FillColor"),40))', FillBkgnd="FillForegnd")
    m.geom(sec(rect_rows("0", "Height-User.E0+User.P", "Width", "Height"), comment="der Kopf"))
    text_block(m, y="Height-(User.E0-User.P)*0.5", h="User.E0-User.P")
    four_points(m)
    m.cell("ObjType", "1")
    cat(m, "COM;ObjectModel")
    return m


def com_connector():
    return flow("com_connector", "COM connector", T("Verbinder", "Connector", "Conector", "Connettore", "Connecteur"),
                T("Verbinder: eine Linie ohne Spitze zwischen zwei Shapes; kleben Sie die Enden an die Shapes.",
                  "Connector: a line without arrowheads between two shapes; glue the ends to the shapes.",
                  "Conector: una línea sin puntas entre dos formas; pegue los extremos a las formas.",
                  "Connettore: una linea senza punte tra due forme; incolla le estremità alle forme.",
                  "Connecteur : une ligne sans pointes entre deux formes ; collez les extrémités aux formes."),
                T("Verbinder, Linie, Verbindung, verbinden, COM", "connector, line, connection, connect, COM", "conector, línea, conexión, COM",
                  "connettore, linea, collegamento, COM", "connecteur, ligne, liaison, COM"),
                "Verbinder: dynamischer Verbinder (rechte Winkel, verlegt von der App), ohne Linienenden (BeginArrow und EndArrow 0).\n"
                "Visio: „Verbinder“.", begin=0, end=0, categories="COM;Connector")


def document():
    m = SM("ole_document", "OLE document", T("Dokument oder Datei", "Document or file", "Documento o archivo", "Documento o file",
                                             "Document ou fichier"),
           T("Dokument oder Datei: ein Blatt mit Eselsohr; der Text ist ihr Name.", "Document or file: a sheet with a dog-ear; the text is its name.",
             "Documento o archivo: una hoja con la esquina doblada; el texto es su nombre.",
             "Documento o file: un foglio con l'orecchia; il testo è il suo nome.",
             "Document ou fichier : une feuille avec un coin corné ; le texte est son nom."),
           T("Dokument, Datei, Blatt, Eselsohr, OLE, COM", "document, file, sheet, dog-ear, OLE, COM", "documento, archivo, hoja, OLE, COM",
             "documento, file, foglio, OLE, COM", "document, fichier, feuille, OLE, COM"),
           "Dokument oder Datei: Blatt 20 x 25 mm (US 0,75 x 1 in), Ecke oben rechts 5 mm abgeschnitten (Fläche der Gruppe), das\n"
           "Eselsohr darüber als Teil (dunkler, SHADE 40); Text unter dem Eselsohr.  Visio: „Dokument/Datei“.", mm(20, 0.75), mm(25, 1),
           text=T("Datei", "File", "Archivo", "File", "Fichier"))
    m.user("F", "MIN(5 mm,Width*0.4,Height*0.4)", "MIN(0.2 in,Width*0.4,Height*0.4)", comment="die Größe des Eselsohrs")
    m.geom(sec(page_rows("User.F")))
    text_block(m, y="(Height-User.F)*0.5", h="Height-User.F")
    four_points(m)
    m.cells(ObjType="1", DisplayMode="1")
    cat(m, "COM;Document")
    m.part(fold_part("Fold", "Sheet.1!User.F"))
    return m


def embedded_document():
    m = SM("embedded_document", "OLE embedded document",
           T("Eingebettetes Dokument", "Embedded document", "Documento incrustado", "Documento incorporato", "Document incorporé"),
           T("Eingebettetes Dokument: ein Dokument, in dem ein Objekt aus einem anderen Programm sitzt; Name des Objekts per zweitem Klick.",
             "Embedded document: a document holding an object from another program; the object's name with a second click.",
             "Documento incrustado: un documento que contiene un objeto de otro programa; el nombre del objeto con un segundo clic.",
             "Documento incorporato: un documento che contiene un oggetto di un altro programma; il nome dell'oggetto con un secondo clic.",
             "Document incorporé : un document contenant un objet d'un autre programme ; le nom de l'objet par un second clic."),
           T("eingebettet, Dokument, Objekt, Verbunddokument, OLE, COM", "embedded, document, object, compound document, OLE, COM",
             "incrustado, documento, objeto, documento compuesto, OLE", "incorporato, documento, oggetto, documento composito, OLE",
             "incorporé, document, objet, document composite, OLE"),
           "Eingebettetes Dokument: Blatt 30 x 35 mm (US 1,25 x 1,5 in), Ecke 6 mm, sein Name oben links vom Eselsohr; unten\n"
           "mittig das eingebettete Blatt (0,6 x Breite, 0,5 x Höhe, 3 mm über dem Rand) als Teil Embedded mit eigenem Text,\n"
           "dunkler (SHADE 25), sein Eselsohr SHADE 60; die Flächen liegen übereinander, deshalb Teile.\n"
           "Visio: „Eingebettetes Dokument“.",
           mm(30, 1.25), mm(35, 1.5), text=T("Dokument", "Document", "Documento", "Documento", "Document"))
    m.user("F", "MIN(6 mm,Width*0.3,Height*0.3)", "MIN(0.25 in,Width*0.3,Height*0.3)", comment="die Größe des Eselsohrs")
    m.user("IW", "Width*0.6", comment="die Breite des eingebetteten Blatts")
    m.user("IH", "Height*0.5", comment="seine Höhe")
    m.user("IB", "MIN(3 mm,Height*0.1)", "MIN(0.125 in,Height*0.1)", comment="sein Abstand zum unteren Rand")
    m.geom(sec(page_rows("User.F")))
    text_block(m, x="(Width-User.F)*0.5", y="(User.IB+User.IH+Height)*0.5", w="Width-User.F", h="Height-User.IB-User.IH")
    four_points(m)
    m.cells(ObjType="1", DisplayMode="1")
    cat(m, "COM;Document")
    m.part(fold_part("Fold", "Sheet.1!User.F"))
    box = ("Sheet.1!Width*0.5", "Sheet.1!User.IB+Sheet.1!User.IH*0.5", "Sheet.1!User.IW", "Sheet.1!User.IH")
    inner = SPart("Embedded", text=T("Objekt", "Object", "Objeto", "Oggetto", "Objet"), comment="das eingebettete Blatt (dunkler: SHADE 25)")
    inner.place(*box)
    shaded(inner, 25)
    inner.geom(sec(page_rows("Sheet.1!User.F*0.6")))
    text_cells(inner, "Width*0.5", "(Height-Sheet.1!User.F*0.6)*0.5", "Width", "Height-Sheet.1!User.F*0.6")
    m.part(inner)
    fold = fold_part("EmbeddedFold", "Sheet.1!User.F*0.6", shade=60)
    fold.place(*box)
    m.part(fold)
    return m


def folder(opened):
    if opened:
        file, nu, names, visio = "ole_folder_open", "OLE open folder", T("Ordner geöffnet", "Open folder", "Carpeta abierta", "Cartella aperta",
                                                                          "Dossier ouvert"), "Ordner öffnen"
        what = T("Ordner geöffnet: ein offener Ordner mit vorgeklappter Vorderseite; der Text ist sein Name.",
                 "Open folder: an open folder with its front flap tilted forward; the text is its name.",
                 "Carpeta abierta: una carpeta abierta con la tapa delantera inclinada; el texto es su nombre.",
                 "Cartella aperta: una cartella aperta con il lembo anteriore inclinato; il testo è il suo nome.",
                 "Dossier ouvert : un dossier ouvert, rabat avant incliné ; le texte est son nom.")
        how = ("Ordner geöffnet: 30 x 25 mm (US 1,25 x 1 in), keine Fläche der Gruppe; Teil Back (Rückwand mit Reiter 4 mm, um die\n"
               "Schräge 4 mm schmaler, SHADE 30), Teil Front (Klappe als Parallelogramm, oben 4 mm nach rechts, 4 mm unter der\n"
               "Rückwand); der Text der Gruppe steht vorn auf der Klappe (DisplayMode nicht gesetzt).  Visio: „Ordner öffnen“.")
    else:
        file, nu, names, visio = "ole_folder", "OLE folder", T("Ordner", "Folder", "Carpeta", "Cartella", "Dossier"), "Ordner"
        what = T("Ordner: ein geschlossener Ordner mit Reiter; der Text ist sein Name.", "Folder: a closed folder with a tab; the text is its name.",
                 "Carpeta: una carpeta cerrada con pestaña; el texto es su nombre.", "Cartella: una cartella chiusa con linguetta; il testo è il suo nome.",
                 "Dossier : un dossier fermé avec onglet ; le texte est son nom.")
        how = ("Ordner: 30 x 25 mm (US 1,25 x 1 in), keine Fläche der Gruppe; Teil Back (Rückwand mit Reiter 4 mm, SHADE 30) und Teil\n"
               "Front (Vorderseite 1,5 mm unter der Rückwand); der Text der Gruppe steht vorn (DisplayMode nicht gesetzt).\n"
               "Visio: „Ordner“.")
    m = SM(file, nu, names, what,
           T("Ordner, Verzeichnis, Dateien, Ablage, OLE, COM", "folder, directory, files, storage, OLE, COM", "carpeta, directorio, archivos, OLE, COM",
             "cartella, directory, file, OLE, COM", "dossier, répertoire, fichiers, OLE, COM"),
           how, mm(30, 1.25), mm(25, 1), text=T("Ordner", "Folder", "Carpeta", "Cartella", "Dossier"))
    m.user("T", "MIN(4 mm,Height*0.25)", "MIN(0.16 in,Height*0.25)", comment="die Höhe des Reiters")
    if opened:
        m.user("S", "MIN(4 mm,Width*0.15)", "MIN(0.16 in,Width*0.15)", comment="die Schräge der Klappe")
        m.user("HF", "Height-User.T-MIN(4 mm,Height*0.2)", "Height-User.T-MIN(0.16 in,Height*0.2)", comment="die Höhe der Klappe")
    else:
        m.user("S", "0", comment="ohne Schräge")
        m.user("HF", "Height-User.T-MIN(1.5 mm,Height*0.1)", "Height-User.T-MIN(0.06 in,Height*0.1)", comment="die Höhe der Vorderseite")
    text_block(m, y="User.HF*0.5", w="Width-User.S*2", h="User.HF")
    four_points(m)
    m.cell("ObjType", "1")
    cat(m, "COM;Folder")
    back = SPart("Back", comment="die Rückwand mit dem Reiter (dunkler: SHADE 30)")
    back.cell("LockTextEdit", "1")
    shaded(back, 30)
    back.geom(sec(poly([("0", "0"), ("Width-Sheet.1!User.S", "0"), ("Width-Sheet.1!User.S", "Height-Sheet.1!User.T"),
                        ("Width*0.35+Sheet.1!User.T", "Height-Sheet.1!User.T"), ("Width*0.35", "Height"), ("0", "Height")])))
    m.part(back)
    front = SPart("Front", comment="die Vorderseite" + (" (Parallelogramm)" if opened else ""))
    front.cell("LockTextEdit", "1")
    front.geom(sec(poly([("0", "0"), ("Width-Sheet.1!User.S", "0"), ("Width", "Sheet.1!User.HF"), ("Sheet.1!User.S", "Sheet.1!User.HF")])))
    m.part(front)
    return m


def com_data_store():
    m = sw_enterprise.data_store_cylinder()
    retarget(m, "com_data_store", "COM data store", T("Datenspeicher", "Data store", "Almacén de datos", "Archivio dati", "Stockage de données"),
             T("Datenspeicher: ein stehender Zylinder für eine Datenbank oder einen Speicher, den Objekte nutzen.",
               "Data store: an upright cylinder for a database or a store that objects use.",
               "Almacén de datos: un cilindro vertical para una base de datos o un almacén que usan los objetos.",
               "Archivio dati: un cilindro verticale per un database o un archivio usato dagli oggetti.",
               "Stockage de données : un cylindre debout pour une base de données ou un stockage utilisé par les objets."),
             T("Datenspeicher, Datenbank, Zylinder, Speicher, COM", "data store, database, cylinder, storage, COM",
               "almacén de datos, base de datos, cilindro, COM", "archivio dati, database, cilindro, COM",
               "stockage de données, base de données, cylindre, COM"),
             "Datenspeicher: dieselbe Zeichnung wie sw_enterprise/app_data_store (Funktion sw_enterprise.data_store_cylinder,\n"
             "umbenannt mit sw_common.retarget): stehender Zylinder 20 x 25 mm, Deckel 4 mm tief.  Visio: „Datenspeicher“.")
    cat(m, "COM;DataStore")
    return m


def com_boundary():
    m = sw_enterprise.boundary()
    retarget(m, "com_boundary", "COM boundary", T("Grenze", "Boundary", "Límite", "Confine", "Limite"),
             T("Grenze: ein gestrichelter Rahmen um die Objekte eines Prozesses oder Rechners; was Sie darin ablegen, gehört dazu.",
               "Boundary: a dashed frame around the objects of a process or computer; what you drop into it belongs to it.",
               "Límite: un marco discontinuo alrededor de los objetos de un proceso o equipo; lo que coloque dentro le pertenece.",
               "Confine: una cornice tratteggiata intorno agli oggetti di un processo o computer; ciò che vi rilasci ne fa parte.",
               "Limite : un cadre en tirets autour des objets d'un processus ou ordinateur ; ce que vous y déposez lui appartient."),
             T("Grenze, Rahmen, Prozess, Container, gestrichelt, COM", "boundary, frame, process, container, dashed, COM",
               "límite, marco, proceso, contenedor, COM", "confine, cornice, processo, contenitore, COM", "limite, cadre, processus, conteneur, COM"),
             "Grenze: dieselbe Zeichnung wie sw_enterprise/boundary (Funktion sw_enterprise.boundary, umbenannt mit\n"
             "sw_common.retarget): Container (JD10) 120 x 80 mm, reines Linien-Shape (Linie 2 der Verbinder-Liste, gestrichelt), der\n"
             "Name oben links (Vorgabe „Prozess“).  Visio: „Grenze“.")
    m.text = five(T("Prozess", "Process", "Proceso", "Processo", "Processus"))
    m.user("msvShapeCategories", q("COM;Boundary"))
    return m


def com_ole(probe=False):
    return [com_object(), com_interface()] + references() + [vtable(), process_boundary(), ole_server(), object_hierarchy(), object_model(),
                                                             com_connector(), document(), embedded_document(), folder(False), folder(True),
                                                             com_data_store(), com_boundary()]



def masters(folder, probe=False):
    if folder == "sw_com_ole":
        return com_ole(probe), {}
    return [], {}

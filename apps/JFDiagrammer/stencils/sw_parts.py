#!/usr/bin/env python3
# sw_parts.py -- (JD42) the diagram shapes of Software und Datenbank › Software: SH-248 Sprachebenen-
# Shapes (structure chart after Yourdon/Constantine), SH-242 COM und OLE, SH-247 Speicherobjekte,
# SH-259 Unternehmensanwendung.  Used by make_software.py; not a generator itself.
#
# NetLab style: style Normal (fill, line and type from the design), lines on the page from the
# connector list; sizes on the 5 mm grid (structure chart, COM, enterprise) or, where cells repeat
# (arrays, stacks, v-tables), in JD39's pixels (1 px = 0.2 mm) with JD39's bars of parts (Prop.Count).
# Calls, references and couples are flows or 1D lines (sw_common.flow, line ends by Visio's numbers:
# 13 filled arrow, 10 dot, 20 hollow circle, 22 hollow diamond).  The computers of SH-259 are the
# shared network symbols (symbols/network, JD13): one machine as it is, several as three copies.

import os
import re

import wf_controls as wfc
from sw_common import (WM, WPart, SM, SPart, T, P, px, mm, q, n, LANGS, five, sec, poly, moveto, lineto, ellipse_row, plus, minus,
                       prop_text, prop_bool, act_toggle, four_points, category, text_block, rect_rows, flow, line_part, HERE)
from sw_dfd import cloud_rows, cloud_points

SYMBOLS = os.path.join(HERE, "..", "symbols", "network")


def cat(m, kind):
    category(m, kind)


# ------------------------------------------------------------------------------- 1D lines (couples, pointers)

def line1d(file, nu, names, prompts, keywords, comment, length, begin, end, pattern=1, text=None, categories=None):
    """a straight 1D line of the connector list with fixed line ends (not routed, not glued)"""
    m = SM(file, nu, names, prompts, keywords, comment, None, None, style="Connector", text=text)
    m.cells(BeginX=("0 mm", "0 in"), BeginY=("2.5 mm", "0.1 in"), EndX=mm(length, length / 25), EndY=("2.5 mm", "0.1 in"))
    m.cell("Height", "0 mm", "0 in")
    m.cells(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", BeginArrow=str(begin), EndArrow=str(end),
            LinePattern=str(pattern))
    m.geom(sec([moveto("0", "Height*0.5"), lineto("Width", "Height*0.5")], nofill=True))
    m.cells(TxtWidth=("25 mm", "1 in"), TxtHeight=("5 mm", "0.2 in"), TxtPinX="Width*0.5", TxtPinY=("Height*0.5+3 mm", "Height*0.5+0.12 in"),
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", TxtAngle="IF(BITXOR(FlipX,FlipY),1,-1)*Angle")
    if categories:
        cat(m, categories)
    return m


# ------------------------------------------------------------------------------- SH-248 structure chart

def module():
    m = SM("module", "Module", T("Modul", "Module", "Módulo", "Modulo", "Module"),
           T("Modul (Strukturdiagramm nach Yourdon/Constantine): eine Funktion oder Prozedur; der Text ist ihr Name.",
             "Module (structure chart after Yourdon/Constantine): a function or procedure; the text is its name.",
             "Módulo (diagrama de estructura según Yourdon/Constantine): una función o procedimiento; el texto es su nombre.",
             "Modulo (diagramma di struttura secondo Yourdon/Constantine): una funzione o procedura; il testo è il suo nome.",
             "Module (diagramme de structure selon Yourdon/Constantine) : une fonction ou procédure ; le texte est son nom."),
           T("Modul, Funktion, Prozedur, Unterprogramm, Strukturdiagramm", "module, function, procedure, subroutine, structure chart",
             "módulo, función, procedimiento, subrutina", "modulo, funzione, procedura, subroutine", "module, fonction, procédure, sous-programme"),
           "Modul: Rechteck 30 x 15 mm (US 1,25 x 0,6 in).  Visio: „Funktion/Subroutine“.", mm(30, 1.25), mm(15, 0.6),
           text=T("Modul", "Module", "Módulo", "Modulo", "Module"))
    m.geom(sec(rect_rows("0", "0", "Width", "Height")))
    text_block(m)
    four_points(m)
    m.cell("ObjType", "1")
    cat(m, "StructureChart;Module")
    return m


def library_module():
    m = SM("library_module", "Library module", T("Bibliotheksmodul", "Library module", "Módulo de biblioteca", "Modulo di libreria",
                                                 "Module de bibliothèque"),
           T("Bibliotheksmodul: ein vorhandenes Modul (Bibliothek, Systemaufruf), seitlich mit doppelten Linien.",
             "Library module: an existing module (library, system call), with double lines at the sides.",
             "Módulo de biblioteca: un módulo existente (biblioteca, llamada al sistema), con líneas dobles a los lados.",
             "Modulo di libreria: un modulo esistente (libreria, chiamata di sistema), con linee doppie ai lati.",
             "Module de bibliothèque : un module existant (bibliothèque, appel système), avec doubles lignes sur les côtés."),
           T("Bibliotheksmodul, vordefiniert, Bibliothek, Modul, Strukturdiagramm", "library module, predefined, library, module, structure chart",
             "módulo de biblioteca, predefinido, biblioteca", "modulo di libreria, predefinito, libreria", "module de bibliothèque, prédéfini, bibliothèque"),
           "Bibliotheksmodul (vordefiniertes Modul): Rechteck 30 x 15 mm, innen 2,5 mm von den Seiten je eine senkrechte Linie\n"
           "(Teil Sides, Verbinder-Liste: weiß in Kontrast).  Visio: „Funktion mit Aufruf“.", mm(30, 1.25), mm(15, 0.6),
           text=T("Bibliothek", "Library", "Biblioteca", "Libreria", "Bibliothèque"))
    m.geom(sec(rect_rows("0", "0", "Width", "Height")))
    text_block(m, w="Width-5 mm")
    four_points(m)
    m.cell("ObjType", "1")
    cat(m, "StructureChart;Module")
    m.part(line_part("Sides", [moveto("2.5 mm", "0"), lineto("2.5 mm", "Height"), moveto("Width-2.5 mm", "0"), lineto("Width-2.5 mm", "Height")],
                     comment="die inneren senkrechten Linien"))
    return m


def sc_cloud():
    m = SM("sc_cloud", "Structure chart cloud", T("Wolke", "Cloud", "Nube", "Nuvola", "Nuage"),
           T("Wolke: ein Teil des Programms, der noch nicht ausgearbeitet ist.", "Cloud: a part of the program not yet worked out.",
             "Nube: una parte del programa aún no elaborada.", "Nuvola: una parte del programma non ancora elaborata.",
             "Nuage : une partie du programme pas encore élaborée."),
           T("Wolke, offen, unbestimmt, Strukturdiagramm", "cloud, open, undefined, structure chart", "nube, indefinido, diagrama de estructura",
             "nuvola, indefinito, diagramma di struttura", "nuage, indéfini, diagramme de structure"),
           "Wolke 30 x 20 mm aus acht Bögen (wie sw_dfd.cloud_rows).  Visio: „Cloud“.", mm(30, 1.25), mm(20, 0.75),
           text=T("Offen", "Open", "Abierto", "Aperto", "Ouvert"))
    m.geom(sec(cloud_rows()))
    text_block(m, w="Width*0.7", h="Height*0.6")
    cloud_points(m)
    cat(m, "StructureChart;Cloud")
    return m


def calls():
    out = [flow("call", "Call", T("Aufruf", "Call", "Llamada", "Chiamata", "Appel"),
                T("Aufruf: ein Pfeil vom aufrufenden zum aufgerufenen Modul. Kleben Sie die Enden an die Module.",
                  "Call: an arrow from the calling to the called module. Glue the ends to the modules.",
                  "Llamada: una flecha del módulo que llama al módulo llamado. Pegue los extremos a los módulos.",
                  "Chiamata: una freccia dal modulo chiamante al modulo chiamato. Incolla le estremità ai moduli.",
                  "Appel : une flèche du module appelant au module appelé. Collez les extrémités aux modules."),
                T("Aufruf, Pfeil, Modul, Strukturdiagramm, Verbinder", "call, arrow, module, structure chart, connector", "llamada, flecha, módulo",
                  "chiamata, freccia, modulo", "appel, flèche, module"),
                "Aufruf: dynamischer Verbinder (rechte Winkel), Pfeil 13 am aufgerufenen Modul.  Visio: „Aufruf“.", end=13,
                categories="StructureChart;Call"),
           flow("conditional_call", "Conditional call", T("Bedingter Aufruf", "Conditional call", "Llamada condicional", "Chiamata condizionale",
                                                          "Appel conditionnel"),
                T("Bedingter Aufruf: ein Aufruf mit einer Raute am aufrufenden Modul; er geschieht nur unter einer Bedingung.",
                  "Conditional call: a call with a diamond at the calling module; it happens only under a condition.",
                  "Llamada condicional: una llamada con un rombo en el módulo que llama; solo ocurre bajo una condición.",
                  "Chiamata condizionale: una chiamata con un rombo al modulo chiamante; avviene solo a una condizione.",
                  "Appel conditionnel : un appel avec un losange au module appelant ; il n'a lieu que sous une condition."),
                T("bedingter Aufruf, Bedingung, Raute, Auswahl, Strukturdiagramm", "conditional call, condition, diamond, selection, structure chart",
                  "llamada condicional, condición, rombo", "chiamata condizionale, condizione, rombo", "appel conditionnel, condition, losange"),
                "Bedingter Aufruf: wie Aufruf, am Anfang Linienende 22 (hohle Raute).  Visio: „Bedingter Aufruf“.", begin=22, end=13,
                categories="StructureChart;Call")]
    return out


def iteration():
    m = SM("iteration", "Iteration", T("Wiederholung", "Iteration", "Iteración", "Iterazione", "Itération"),
           T("Wiederholung: ein Bogen mit Pfeil über den Aufrufen, die ein Modul in einer Schleife macht.",
             "Iteration: an arc with an arrow across the calls a module makes in a loop.",
             "Iteración: un arco con flecha sobre las llamadas que un módulo hace en un bucle.",
             "Iterazione: un arco con freccia sulle chiamate che un modulo fa in un ciclo.",
             "Itération : un arc avec flèche sur les appels qu'un module fait dans une boucle."),
           T("Wiederholung, Schleife, Iteration, Bogen, Strukturdiagramm", "iteration, loop, repetition, arc, structure chart",
             "iteración, bucle, arco", "iterazione, ciclo, arco", "itération, boucle, arc"),
           "Wiederholung: 1D-Bogen 25 mm, 6 mm tief, Pfeil 13 am Ende; quer über die Aufrufe unter dem Modul legen.\n"
           "Visio: „Klammer“.", None, None, style="Connector")
    m.cells(BeginX=("0 mm", "0 in"), BeginY=("3 mm", "0.12 in"), EndX=("25 mm", "1 in"), EndY=("3 mm", "0.12 in"))
    m.cell("Height", "6 mm", "0.24 in")
    m.cells(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", BeginArrow="0", EndArrow="13")
    m.geom(sec([moveto("0", "Height"), "EllipticalArcTo  X = Width; Y = Height; A = Width*0.5; B = 0; C = 0 deg; D = 1\n"], nofill=True))
    cat(m, "StructureChart;Iteration")
    return m


COUPLE_KW = T("Koppel, Parameter, Übergabe, Strukturdiagramm", "couple, parameter, passing, structure chart", "acoplamiento, parámetro, paso",
              "accoppiamento, parametro, passaggio", "couple, paramètre, passage")


def couples():
    return [
        line1d("data_couple", "Data couple", T("Datenkoppel", "Data couple", "Acoplamiento de datos", "Accoppiamento di dati", "Couple de données"),
               T("Datenkoppel: ein kurzer Pfeil mit offenem Kreis für Daten, die ein Aufruf übergibt; der Text ist ihr Name.",
                 "Data couple: a short arrow with an open circle for data a call passes; the text is its name.",
                 "Acoplamiento de datos: una flecha corta con círculo abierto para los datos que pasa una llamada; el texto es su nombre.",
                 "Accoppiamento di dati: una freccia corta con cerchio aperto per i dati passati da una chiamata; il testo è il loro nome.",
                 "Couple de données : une courte flèche avec cercle ouvert pour les données qu'un appel transmet ; le texte est leur nom."),
               COUPLE_KW, "Datenkoppel: 1D-Linie 12 mm, Linienende 20 (hohler Kreis) am Anfang, 13 am Ende.  Visio: „Datenfluss“.", 12, 20, 13,
               text=T("Daten", "Data", "Datos", "Dati", "Données"), categories="StructureChart;Couple"),
        line1d("control_couple", "Control couple", T("Steuerkoppel", "Control couple", "Acoplamiento de control", "Accoppiamento di controllo",
                                                     "Couple de contrôle"),
               T("Steuerkoppel: ein kurzer Pfeil mit gefülltem Kreis für ein Kennzeichen (Flag), das ein Aufruf übergibt.",
                 "Control couple: a short arrow with a filled circle for a flag a call passes.",
                 "Acoplamiento de control: una flecha corta con círculo relleno para un indicador que pasa una llamada.",
                 "Accoppiamento di controllo: una freccia corta con cerchio pieno per un flag passato da una chiamata.",
                 "Couple de contrôle : une courte flèche avec cercle plein pour un indicateur qu'un appel transmet."),
               COUPLE_KW, "Steuerkoppel: 1D-Linie 12 mm, Linienende 10 (Punkt) am Anfang, 13 am Ende.  Visio: „Flagfluss“.", 12, 10, 13,
               text=T("Ende", "Done", "Fin", "Fine", "Fin"), categories="StructureChart;Couple"),
    ]


def structure_chart(probe=False):
    return [module(), library_module(), sc_cloud()] + calls() + [iteration()] + couples()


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


def lollipop(file, nu, names, prompts, keywords, comment, categories):
    """an interface as a 1D lollipop: the stem from the begin, the circle at the end"""
    m = SM(file, nu, names, prompts, keywords, comment, None, None, style="Connector",
           text=T("Schnittstelle", "Interface", "Interfaz", "Interfaccia", "Interface"))
    m.cells(BeginX=("0 mm", "0 in"), BeginY=("2.5 mm", "0.1 in"), EndX=("12 mm", "0.5 in"), EndY=("2.5 mm", "0.1 in"))
    m.cell("Height", "5 mm", "0.2 in")
    m.cells(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", QuickStyleFillMatrix="100", BeginArrow="0", EndArrow="0")
    m.geom(sec([moveto("0", "Height*0.5"), lineto("Width-Height*0.5", "Height*0.5")], nofill=True, comment="der Stiel"))
    m.geom(sec([ellipse_row("Width-Height*0.5", "Height*0.5", "Height*0.5", "Height*0.5")], nofill=True, comment="der Kreis"))
    m.cells(TxtWidth=("25 mm", "1 in"), TxtHeight=("5 mm", "0.2 in"), TxtPinX="Width-Height*0.5", TxtPinY=("Height+2.5 mm", "Height+0.1 in"),
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", TxtAngle="IF(BITXOR(FlipX,FlipY),1,-1)*Angle")
    m.cell("GlueType", "2")
    cat(m, categories)
    return m


IFACE_PROMPT = T("Schnittstelle als Lollipop: kleben Sie den Anfang an ein Objekt; der Text ist ihr Name.",
                 "Interface as a lollipop: glue the begin to an object; the text is its name.",
                 "Interfaz como piruleta: pegue el inicio a un objeto; el texto es su nombre.",
                 "Interfaccia a lecca-lecca: incolla l'inizio a un oggetto; il testo è il suo nome.",
                 "Interface en sucette : collez le début à un objet ; le texte est son nom.")
IFACE_KW = T("Schnittstelle, Interface, Lollipop, COM, Komponente", "interface, lollipop, COM, component", "interfaz, piruleta, COM",
             "interfaccia, lecca-lecca, COM", "interface, sucette, COM")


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


def cells_bar(m, vertical, nmin, nmax, ndef, size, labels, halign=1):
    """JD39's bar of parts for cells in the design's style: each cell a box with a gap of 2 px (a
    seam that shows in Kontrast too), its own text"""

    def draw(p, k, act, hide):
        if vertical:
            p.geom(sec(rect_rows("0", "User.P", "Width", "Height-User.P"), noshow=hide))
            p.text_box(P(6) if halign == 0 else "Width*0.5", "Height*0.5", minus("Width", P(8)), "Height", locx="0" if halign == 0 else None,
                       halign=halign)
        else:
            p.geom(sec(rect_rows("User.P", "0", "Width-User.P", "Height"), noshow=hide))
            p.text_box("Width*0.5", "Height*0.5", "Width", "Height", halign=halign)
        p.char_rows = []

    wfc.bar(m, vertical=vertical, nmin=nmin, nmax=nmax, ndef=ndef, adef=1, size=size, labels=labels, draw=draw, active=False)
    m.cell("DisplayMode", "1")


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


# ------------------------------------------------------------------------------- SH-259 Unternehmensanwendung

def composite(src, copies=3):
    """an SVG with `copies` copies of the shared symbol src (symbols/network), back to front: several
    machines; returns the SVG text"""
    with open(os.path.join(SYMBOLS, src + ".svg"), encoding="utf-8") as fh:
        text = fh.read()
    head = re.search(r"<svg\b([^>]*)>", text)
    attrs = head.group(1)
    attrs = re.sub(r'\s(xmlns|viewBox|width|height)="[^"]*"', "", attrs).strip()
    body = text[head.end():text.rindex("</svg>")]
    s = 0.74
    out = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 48">\n'
    for k in range(copies - 1, -1, -1):
        dx, dy = 1 + 7.5 * k, 48 * (1 - s) - 6 * k
        out += f'<g transform="translate({dx:.2f} {dy:.2f}) scale({s})" {attrs}>{body}</g>\n'
    out += "</svg>\n"
    return out


MACHINES = [
    # (file, NameU, names, keywords, symbol, copies, Visio's name)
    ("server", "Application server", T("Server", "Server", "Servidor", "Server", "Serveur"),
     T("Server, Anwendungsserver, Rechner, Dienst", "server, application server, computer, service", "servidor, aplicación, equipo",
       "server, applicazione, computer", "serveur, application, ordinateur"), "server_tower", 1, "Server"),
    ("servers", "Application servers", T("Server (mehrere)", "Servers", "Servidores", "Server (più)", "Serveurs"),
     T("Server, mehrere, Cluster, Farm, Rechner", "servers, several, cluster, farm, computers", "servidores, varios, clúster",
       "server, più, cluster", "serveurs, plusieurs, grappe"), "server_tower", 3, "Server.7"),
    ("mainframe", "Mainframe computer", T("Großrechner", "Mainframe", "Ordenador central", "Mainframe", "Ordinateur central"),
     T("Großrechner, Mainframe, Host, Rechenzentrum", "mainframe, host, data centre, computer", "ordenador central, mainframe, host",
       "mainframe, host, centro dati", "ordinateur central, mainframe, hôte"), "mainframe", 1, "Mainframe"),
    ("mainframes", "Mainframe computers", T("Großrechner (mehrere)", "Mainframes", "Ordenadores centrales", "Mainframe (più)",
                                            "Ordinateurs centraux"),
     T("Großrechner, mehrere, Mainframes, Host", "mainframes, several, hosts", "ordenadores centrales, varios", "mainframe, più, host",
       "ordinateurs centraux, plusieurs"), "mainframe", 3, "Mainframes"),
    ("workstation", "Workstation computer", T("Arbeitsstation", "Workstation", "Estación de trabajo", "Workstation", "Poste de travail"),
     T("Arbeitsstation, PC, Arbeitsplatz, Client, Rechner", "workstation, PC, desktop, client, computer", "estación de trabajo, PC, cliente",
       "workstation, PC, client", "poste de travail, PC, client"), "pc", 1, "Arbeitsstation"),
    ("workstations", "Workstation computers", T("Arbeitsstationen", "Workstations", "Estaciones de trabajo", "Workstation (più)",
                                                "Postes de travail"),
     T("Arbeitsstationen, mehrere, PCs, Clients", "workstations, several, PCs, clients", "estaciones de trabajo, varias, PC",
       "workstation, più, PC", "postes de travail, plusieurs, PC"), "pc", 3, "Arbeitsstationen"),
    ("laptop", "Laptop computer", T("Laptop", "Laptop", "Portátil", "Portatile", "Ordinateur portable"),
     T("Laptop, Notebook, tragbar, Client", "laptop, notebook, portable, client", "portátil, notebook, cliente", "portatile, notebook, client",
       "ordinateur portable, client"), "laptop", 1, "Laptop"),
    ("laptops", "Laptop computers", T("Laptops", "Laptops", "Portátiles", "Portatili", "Ordinateurs portables"),
     T("Laptops, mehrere, Notebooks, Clients", "laptops, several, notebooks, clients", "portátiles, varios", "portatili, più",
       "ordinateurs portables, plusieurs"), "laptop", 3, "Laptops"),
    ("user", "Application user", T("Benutzer", "User", "Usuario", "Utente", "Utilisateur"),
     T("Benutzer, Person, Anwender, Akteur", "user, person, actor", "usuario, persona, actor", "utente, persona, attore",
       "utilisateur, personne, acteur"), "user", 1, "Benutzer"),
]

MACHINE_PROMPT = T("„{}“ in einem Architekturbild einer Anwendung; der Name steht darunter.",
                   "“{}” in an architecture picture of an application; the name is below.",
                   "«{}» en un esquema de arquitectura de una aplicación; el nombre está debajo.",
                   "«{}» in uno schema dell'architettura di un'applicazione; il nome è sotto.",
                   "« {} » dans un schéma d'architecture d'une application ; le nom est dessous.")


def machine(row):
    file, nu, names, kw, sym, copies, visio = row
    if copies == 1:
        svg = f"../../symbols/network/{sym}.svg"
        files = {}
        how = f"das gemeinsame Netzwerksymbol symbols/network/{sym}.svg (JD13)"
    else:
        svg = f"{file}.svg"
        files = {svg: composite(sym, copies)}
        how = f"drei Kopien des Netzwerksymbols symbols/network/{sym}.svg, hintereinander (geschrieben von sw_parts.composite)"
    m = SM(file, nu, names, {l: MACHINE_PROMPT[l].format(names[l]) for l in LANGS}, kw,
           f"{names['de']}: {how}; Größe und Text wie die Netzwerksymbole (net_common/symbol.inc).\nVisio: „{visio}“.", None, None,
           svg=svg, include="../net_common/symbol.inc", text=names)
    cat(m, "Enterprise;Computer")
    return m, files


def boundary():
    m = SM("boundary", "Application boundary", T("Grenze", "Boundary", "Límite", "Confine", "Limite"),
           T("Grenze: ein gestrichelter Rahmen um die Teile eines Systems; was Sie darin ablegen, gehört dazu.",
             "Boundary: a dashed frame around the parts of a system; what you drop into it belongs to it.",
             "Límite: un marco discontinuo alrededor de las partes de un sistema; lo que coloque dentro le pertenece.",
             "Confine: una cornice tratteggiata intorno alle parti di un sistema; ciò che vi rilasci ne fa parte.",
             "Limite : un cadre en tirets autour des parties d'un système ; ce que vous y déposez lui appartient."),
           T("Grenze, Systemgrenze, Rahmen, Container, gestrichelt", "boundary, system boundary, frame, container, dashed",
             "límite, marco, contenedor", "confine, cornice, contenitore", "limite, cadre, conteneur"),
           "Grenze: Container (JD10) 120 x 80 mm, ein reines Linien-Shape (Linie 2 der Verbinder-Liste, gestrichelt), der Name oben\n"
           "links.  Visio: „Grenze“.", mm(120, 4.75), mm(80, 3.25), style="Connector",
           text=T("System", "System", "Sistema", "Sistema", "Système"))
    m.cells(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="106", QuickStyleFontMatrix="1", QuickStyleVariation="2",
            BeginArrow="0", EndArrow="0", LinePattern="2")
    m.geom(sec(rect_rows("0", "0", "Width", "Height"), nofill=True))
    text_block(m, x="Width*0.5", y="Height-4 mm", h="8 mm", halign=0, margin="2 mm")
    from wf_common import container
    container(m, heading_edge="Top", heading="8 mm", margin=4, resize=1, categories="Enterprise;Boundary")
    m.users = [(u[0], "5 mm" if u[0] == "msvSDContainerMargin" else u[1], "0.2 in" if u[0] == "msvSDContainerMargin" else u[2], u[3])
               for u in m.users]
    return m


def data_store_cylinder():
    m = SM("app_data_store", "Application data store", T("Datenspeicher", "Data store", "Almacén de datos", "Archivio dati", "Stockage de données"),
           T("Datenspeicher: ein stehender Zylinder für eine Datenbank oder einen Speicher.",
             "Data store: an upright cylinder for a database or a store.", "Almacén de datos: un cilindro vertical para una base de datos.",
             "Archivio dati: un cilindro verticale per un database o un archivio.", "Stockage de données : un cylindre debout pour une base de données."),
           T("Datenspeicher, Datenbank, Zylinder, Speicher", "data store, database, cylinder, storage", "almacén de datos, base de datos, cilindro",
             "archivio dati, database, cilindro", "stockage de données, base de données, cylindre"),
           "Datenspeicher: stehender Zylinder 20 x 25 mm (US 0,75 x 1 in), Deckel 4 mm tief; zweiter Abschnitt ohne Füllung für\n"
           "den Rand des Deckels (wie flowchart/database).  Visio: „Datenspeicher“.", mm(20, 0.75), mm(25, 1),
           text=T("Daten", "Data", "Datos", "Dati", "Données"))
    m.user("E", "MIN(4 mm,Height*0.25)", "MIN(0.16 in,Height*0.25)", comment="die halbe Tiefe des Deckels")
    m.user("Ratio", "User.E*2/Width", comment="das Verhältnis der Ellipse")
    m.geom(sec([moveto("0", "Height-User.E"), lineto("0", "User.E"),
                "EllipticalArcTo  X = Width; Y = User.E; A = Width*0.5; B = 0; C = 0 deg; D = 1/User.Ratio\n",
                lineto("Width", "Height-User.E"),
                "EllipticalArcTo  X = 0; Y = Height-User.E; A = Width*0.5; B = Height; C = 0 deg; D = 1/User.Ratio\n"], comment="der Zylinder"))
    m.geom(sec([moveto("0", "Height-User.E"),
                "EllipticalArcTo  X = Width; Y = Height-User.E; A = Width*0.5; B = Height-User.E*2; C = 0 deg; D = 1/User.Ratio\n"],
               nofill=True, comment="der vordere Rand des Deckels"))
    text_block(m, y="(Height-User.E*2)*0.5", h="Height-User.E*2")
    four_points(m)
    m.cell("ObjType", "1")
    cat(m, "Enterprise;DataStore")
    return m


def component():
    m = SM("app_component", "Application component", T("Komponente", "Component", "Componente", "Componente", "Composant"),
           T("Komponente: ein Kasten mit zwei kleinen Laschen links, ein austauschbarer Teil der Anwendung.",
             "Component: a box with two small tabs on the left, a replaceable part of the application.",
             "Componente: un cuadro con dos pestañas a la izquierda, una parte reemplazable de la aplicación.",
             "Componente: un riquadro con due linguette a sinistra, una parte sostituibile dell'applicazione.",
             "Composant : une boîte avec deux languettes à gauche, une partie remplaçable de l'application."),
           T("Komponente, Modul, Baustein, Bibliothek", "component, module, building block, library", "componente, módulo, biblioteca",
             "componente, modulo, libreria", "composant, module, bibliothèque"),
           "Komponente: Kasten 30 x 20 mm, links zwei Laschen 6 x 4 mm halb über dem Rand (Teil Tabs vor dem Kasten, sonst\n"
           "spart Visio die Überdeckung aus).  Visio: „Komponente“.", mm(30, 1.25), mm(20, 0.75),
           text=T("Komponente", "Component", "Componente", "Componente", "Composant"))
    m.geom(sec(rect_rows("0", "0", "Width", "Height")))
    text_block(m, x="Width*0.5+1.5 mm", w="Width-6 mm")
    four_points(m)
    m.cell("ObjType", "1")
    cat(m, "Enterprise;Component")
    p = SPart("Tabs")
    p.cell("LockTextEdit", "1")
    for y in ("Height*0.7", "Height*0.3"):
        p.geom(sec(rect_rows("-3 mm", f"{y}-2 mm", "3 mm", f"{y}+2 mm")))
    m.part(p)
    return m


def enterprise_interface():
    return lollipop("app_interface", "Application interface", T("Schnittstelle", "Interface", "Interfaz", "Interfaccia", "Interface"), IFACE_PROMPT,
                    IFACE_KW, "Schnittstelle: 1D-Lollipop wie COM (sw_parts.lollipop).  Visio: „Schnittstelle“.", "Enterprise;Interface")


def enterprise(probe=False):
    ms, files = [], {}
    for row in MACHINES:
        m, f = machine(row)
        ms.append(m)
        files.update(f)
    ms += [boundary(), data_store_cylinder(), component(), enterprise_interface()]
    return ms, files


def masters(folder, probe=False):
    if folder == "sw_structure":
        return structure_chart(probe), {}
    if folder == "sw_com_ole":
        return com_ole(probe), {}
    if folder == "sw_memory":
        return memory(probe), {}
    if folder == "sw_enterprise":
        return enterprise(probe)
    return [], {}

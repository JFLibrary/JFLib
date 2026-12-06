#!/usr/bin/env python3
# sw_struct.py -- (JD42) SH-248 Sprachebenen-Shapes: structure chart after Yourdon/Constantine.  Used by make_software.py; not a generator itself; shared helpers in
# sw_parts.py, looks and units in sw_common.py.
#
# Drawn to the notation (F2: Yourdon/Constantine, "Structured Design"; Page-Jones, "The Practical Guide
# to Structured Systems Design"): modules are boxes, calls arrows from the boss down, couples short
# arrows with a circle, the loop an arc across the calls.  Added beyond Visio's list where the notation
# has a symbol of its own: the transaction center (one diamond at the boss for a choice among several
# calls), the information cluster (entry points over hidden data), the lexically included module (a box
# on the edge of the one that includes it), the jump into a module (a pathological connection, its tip
# inside the target) and a comment brace.  Left out: Visio's "Programmstruktur" (a ready-made sample
# chart) and "Flussdiagramm-Symbole" (the flowchart stencil's symbols): no symbols of the notation.

import os
import re

import wf_controls as wfc
from sw_common import (WM, WPart, SM, SPart, T, P, px, mm, q, n, LANGS, five, sec, poly, moveto, lineto, arcto, ellipse_row, plus,
                       minus, prop_text, prop_bool, prop_num, prop_list, act_toggle, act_list, control, four_points, category,
                       text_block, rect_rows, flow, line_part, HERE)
from sw_dfd import cloud_rows, cloud_points
from sw_parts import cat, line1d, lollipop, cells_bar, composite, SYMBOLS, IFACE_PROMPT, IFACE_KW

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
           "(Teil Sides, Verbinder-Liste: weiß in Kontrast); die Gruppe liegt hinter dem Teil (DisplayMode 1), sonst deckt ihr\n"
           "Kasten die Linien zu.  Visio: „Funktion mit Aufruf“.", mm(30, 1.25), mm(15, 0.6),
           text=T("Bibliothek", "Library", "Biblioteca", "Libreria", "Bibliothèque"))
    m.geom(sec(rect_rows("0", "0", "Width", "Height")))
    text_block(m, w="Width-5 mm")
    four_points(m)
    m.cell("ObjType", "1")
    m.cell("DisplayMode", "1")
    cat(m, "StructureChart;Module")
    m.part(line_part("Sides", [moveto("2.5 mm", "0"), lineto("2.5 mm", "Height"), moveto("Width-2.5 mm", "0"), lineto("Width-2.5 mm", "Height")],
                     comment="die inneren senkrechten Linien"))
    return m


def transaction_center():
    m = SM("transaction_center", "Transaction center", T("Transaktionszentrum", "Transaction center", "Centro de transacción",
                                                         "Centro di transazione", "Centre de transaction"),
           T("Transaktionszentrum: ein Modul, das je nach Art der Eingabe genau eines von mehreren Modulen aufruft; die Raute unten ist "
             "die Auswahl. Kleben Sie die Aufrufe an die Spitzen der Raute.",
             "Transaction center: a module that calls exactly one of several modules depending on the kind of input; the diamond below is "
             "the selection. Glue the calls to the points of the diamond.",
             "Centro de transacción: un módulo que llama exactamente a uno de varios módulos según el tipo de entrada; el rombo inferior es "
             "la selección. Pegue las llamadas a las puntas del rombo.",
             "Centro di transazione: un modulo che chiama esattamente uno di più moduli secondo il tipo di input; il rombo in basso è la "
             "selezione. Incolla le chiamate alle punte del rombo.",
             "Centre de transaction : un module qui appelle exactement un module parmi plusieurs selon le type d'entrée ; le losange en bas "
             "est la sélection. Collez les appels aux pointes du losange."),
           T("Transaktionszentrum, Transaktion, Auswahl, Verteiler, Raute, Modul, Strukturdiagramm",
             "transaction center, transaction, selection, dispatcher, diamond, module, structure chart",
             "centro de transacción, transacción, selección, rombo, módulo", "centro di transazione, transazione, selezione, rombo, modulo",
             "centre de transaction, transaction, sélection, losange, module"),
           "Transaktionszentrum: Modulkasten 30 x 15 mm über einer Raute 8 x 5 mm, deren obere Spitze die Unterkante berührt (ein\n"
           "Shape, zwei Flächen nebeneinander, 30 x 20 mm); Verbindungspunkte an den drei freien Spitzen der Raute für die Aufrufe.\n"
           "Deutung: Yourdon/Constantine und Page-Jones zeichnen die Auswahl unter mehreren Aufrufen als eine Raute am Boss, von der\n"
           "die Aufrufe ausgehen; der Bedingte Aufruf (Raute an einem Aufruf) bleibt für einen einzelnen Aufruf.\n"
           "Visio: kein Gegenstück (Ergänzung nach der Norm).", mm(30, 1.25), mm(20, 0.75),
           text=T("Verteilen", "Dispatch", "Despachar", "Smistare", "Répartir"))
    m.user("D", "5 mm", "0.2 in", comment="die Höhe der Raute unter dem Kasten")
    m.user("DW", "4 mm", "0.15 in", comment="die halbe Breite der Raute")
    m.geom(sec(rect_rows("0", "User.D", "Width", "Height"), comment="der Modulkasten"))
    m.geom(sec(poly([("Width*0.5", "0"), ("Width*0.5+User.DW", "User.D*0.5"), ("Width*0.5", "User.D"), ("Width*0.5-User.DW", "User.D*0.5")]),
               comment="die Raute der Auswahl"))
    text_block(m, y="(Height+User.D)*0.5", h="Height-User.D")
    m.conn("Width*0.5", "0", 0, 1).conn("Width", "(Height+User.D)*0.5", -1, 0).conn("Width*0.5", "Height", 0, -1)
    m.conn("0", "(Height+User.D)*0.5", 1, 0)
    m.conn("Width*0.5+User.DW", "User.D*0.5", -1, 0).conn("Width*0.5-User.DW", "User.D*0.5", 1, 0)
    m.cell("ObjType", "1")
    cat(m, "StructureChart;Module")
    return m


ENTRIES = [T("Anlegen", "Create", "Crear", "Crea", "Créer"), T("Lesen", "Read", "Leer", "Leggi", "Lire"),
           T("Ändern", "Update", "Modificar", "Modifica", "Modifier"), T("Löschen", "Delete", "Borrar", "Elimina", "Supprimer"),
           T("Suchen", "Find", "Buscar", "Cerca", "Chercher"), T("Prüfen", "Check", "Comprobar", "Verifica", "Vérifier")]


def information_cluster():
    m = WM("information_cluster", "Information cluster", T("Informationscluster", "Information cluster", "Clúster de información",
                                                           "Cluster informativo", "Grappe d'information"),
           T("Informationscluster: Module mit eigenen Eintrittspunkten, die gemeinsame Daten verbergen; die Daten stehen unten. Die Zahl "
             "der Eintrittspunkte steht in den Shape-Daten, der gelbe Punkt rechts fügt welche hinzu, Namen per zweitem Klick.",
             "Information cluster: modules with their own entry points that hide shared data; the data is at the bottom. The number of "
             "entry points is in the shape data, the yellow handle on the right adds some, names with a second click.",
             "Clúster de información: módulos con sus propios puntos de entrada que ocultan datos comunes; los datos están abajo. El número "
             "de puntos de entrada está en los datos de forma, el controlador amarillo de la derecha añade más, nombres con un segundo clic.",
             "Cluster informativo: moduli con propri punti di ingresso che nascondono dati comuni; i dati sono in basso. Il numero di punti "
             "di ingresso è nei dati forma, la maniglia gialla a destra ne aggiunge, nomi con un secondo clic.",
             "Grappe d'information : des modules avec leurs propres points d'entrée qui cachent des données communes ; les données sont en "
             "bas. Le nombre de points d'entrée est dans les données de forme, la poignée jaune à droite en ajoute, noms par un second clic."),
           T("Informationscluster, Datenmodul, Eintrittspunkt, Kapselung, Geheimnisprinzip, Strukturdiagramm",
             "information cluster, data module, entry point, encapsulation, information hiding, structure chart",
             "clúster de información, módulo de datos, punto de entrada, encapsulación, ocultación",
             "cluster informativo, modulo dati, punto di ingresso, incapsulamento, occultamento",
             "grappe d'information, module de données, point d'entrée, encapsulation, masquage"),
           "Informationscluster (Page-Jones; bei Yourdon/Constantine ein Modul mit mehreren Eintrittspunkten): 2 bis 6\n"
           "Eintrittspunkte zu 100 px (20 mm) nebeneinander (Teile mit eigenem Text, 2 px Fuge) über dem Datenkasten der Gruppe\n"
           "(45 px = 9 mm hoch, ihr Text: die verborgenen Daten); 25 mm hoch.  Mechanik der Leisten aus JD39 (sw_parts.cells_bar,\n"
           "Prop.Count, gelber Punkt rechts); die Gruppe liegt hinter den Teilen, die ihren Text nicht verdecken.  Verbindungspunkte\n"
           "unten, rechts, oben, links und oben auf jedem Eintrittspunkt.  Visio: kein Gegenstück (Ergänzung nach der Norm).",
           None, 125, text=T("Daten", "Data", "Datos", "Dati", "Données"))
    cells_bar(m, False, 2, 6, 3, 100, ENTRIES)
    m.user("DH", P(45), comment="die Höhe des Datenkastens")
    for p in m.parts:
        # the entry points stand on the data box: the bar's parts take the height above it
        p.cell("PinY", "GUARD((Sheet.1!Height+Sheet.1!User.DH+Sheet.1!User.P*2)*0.5)")
        p.cell("Height", "GUARD(Sheet.1!Height-Sheet.1!User.DH-Sheet.1!User.P*2)")
    m.geom(sec(rect_rows("User.P", "0", "Width-User.P", "User.DH"), comment="der Datenkasten"))
    m.text_box("Width*0.5", "User.DH*0.5", "Width-User.P*2", "User.DH", margin=4)
    four_points(m)
    for k in range(1, 7):
        m.conn(f"User.E0+User.S1*(MIN({k},User.N)-0.5)", "Height", 0, -1)
    m.cell("ObjType", "1")
    cat(m, "StructureChart;Module")
    return m


def lexical_inclusion():
    m = SM("lexical_inclusion", "Lexically included module", T("Eingebettetes Modul", "Lexically included module", "Módulo incluido",
                                                               "Modulo incluso", "Module inclus"),
           T("Eingebettetes Modul: ein Modul, dessen Code im aufrufenden Modul steht (lexikalische Inklusion); es sitzt auf dessen "
             "Unterkante. Den Namen des inneren Moduls ändern Sie per zweitem Klick.",
             "Lexically included module: a module whose code lies inside the calling module (lexical inclusion); it sits on that "
             "module's bottom edge. Change the inner module's name with a second click.",
             "Módulo incluido: un módulo cuyo código está dentro del módulo que lo llama (inclusión léxica); se asienta en su borde "
             "inferior. Cambie el nombre del módulo interior con un segundo clic.",
             "Modulo incluso: un modulo il cui codice si trova nel modulo chiamante (inclusione lessicale); siede sul suo bordo inferiore. "
             "Cambia il nome del modulo interno con un secondo clic.",
             "Module inclus : un module dont le code se trouve dans le module appelant (inclusion lexicale) ; il est posé sur son bord "
             "inférieur. Modifiez le nom du module intérieur par un second clic."),
           T("eingebettet, lexikalische Inklusion, inline, Makro, Modul, Strukturdiagramm",
             "lexical inclusion, included module, inline, macro, module, structure chart", "inclusión léxica, módulo incluido, en línea, macro",
             "inclusione lessicale, modulo incluso, inline, macro", "inclusion lexicale, module inclus, en ligne, macro"),
           "Eingebettetes Modul: Modulkasten 30 x 15 mm (Gruppe, oben) und das eingeschlossene Modul 22,5 x 10 mm (Teil Included,\n"
           "Text „Inline“), das mittig auf seiner Unterkante sitzt, halb innen; sein Rand aus der Verbinder-Liste, weiß in Kontrast, wo\n"
           "er es von der Fläche des äußeren trennt; zusammen 30 x 20 mm, alles in Anteilen der Größe.  Die Gruppe liegt hinter\n"
           "dem Teil (DisplayMode 1), ihr Text in der freien oberen Hälfte.  Deutung: das lexikalisch eingeschlossene Modul auf dem\n"
           "Rand des einschließenden (Yourdon/Constantine); ein Aufrufpfeil entfällt.  Verbindungspunkte unten (am eingeschlossenen\n"
           "Modul), rechts, oben, links und auf der Unterkante des äußeren links und rechts vom inneren.\n"
           "Visio: „Lexikalische Inklusion“.", mm(30, 1.25), mm(20, 0.75),
           text=T("Modul", "Module", "Módulo", "Modulo", "Module"))
    m.cell("DisplayMode", "1")
    m.geom(sec(rect_rows("0", "Height*0.25", "Width", "Height"), comment="das einschließende Modul"))
    text_block(m, y="Height*0.75", h="Height*0.5")
    m.conn("Width*0.5", "0", 0, 1).conn("Width", "Height*0.625", -1, 0).conn("Width*0.5", "Height", 0, -1).conn("0", "Height*0.625", 1, 0)
    m.conn("Width*0.0625", "Height*0.25", 0, 1).conn("Width*0.9375", "Height*0.25", 0, 1)
    m.cell("ObjType", "1")
    cat(m, "StructureChart;Module")
    p = SPart("Included", text=T("Inline", "Inline", "En línea", "Inline", "En ligne"), comment="das eingeschlossene Modul")
    p.place("Sheet.1!Width*0.5", "Sheet.1!Height*0.25", "Sheet.1!Width*0.75", "Sheet.1!Height*0.5")
    p.geom(sec(rect_rows("0", "0", "Width", "Height")))
    text_block(p)
    m.part(p)
    m.part(line_part("Edge", rect_rows("Width*0.125", "0", "Width*0.875", "Height*0.5"),
                     comment="sein Rand noch einmal aus der Verbinder-Liste: in Kontrast weiß, dort trennt er es von der Fläche des\n"
                             "äußeren Moduls"))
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
           "Visio hat keinen eigenen Master (seine „Klammer“ ist die Kommentarklammer).", None, None, style="Connector")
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


def jump():
    return line1d("jump", "Structure chart jump", T("Sprung in ein Modul", "Jump into a module", "Salto a un módulo", "Salto in un modulo",
                                                    "Saut dans un module"),
                  T("Sprung: eine Verbindung mitten in ein anderes Modul statt an seinen Eingang (pathologische Verbindung). Ziehen Sie "
                    "die Spitze in den Kasten des Ziels.",
                    "Jump: a connection into the middle of another module instead of to its entry (pathological connection). Drag the "
                    "tip into the target's box.",
                    "Salto: una conexión al interior de otro módulo en lugar de a su entrada (conexión patológica). Arrastre la punta "
                    "dentro del cuadro del destino.",
                    "Salto: un collegamento all'interno di un altro modulo invece che al suo ingresso (connessione patologica). Trascina "
                    "la punta nel riquadro della destinazione.",
                    "Saut : une connexion vers l'intérieur d'un autre module au lieu de son entrée (connexion pathologique). Faites "
                    "glisser la pointe dans le cadre de la cible."),
                  T("Sprung, pathologische Verbindung, GOTO, Aufruf, Strukturdiagramm", "jump, pathological connection, goto, call, structure chart",
                    "salto, conexión patológica, goto, llamada", "salto, connessione patologica, goto, chiamata",
                    "saut, connexion pathologique, goto, appel"),
                  "Sprung: gerade 1D-Linie 20 mm, Pfeil 13 am Ende, nicht verlegt, damit die Spitze im Inneren des Ziels liegen kann\n"
                  "(Yourdon/Constantine: eine pathologische Verbindung endet im Kasten, nicht an seinem Rand).  Deutung von Visios\n"
                  "„Aufruf mit Sprung“ (FEATURES: Aufruf mit Rücksprung): ein gewöhnlicher Aufruf kehrt immer zurück (Aufruf), als\n"
                  "Besonderheit kennt die Norm nur den Sprung in ein Modul hinein.  Visio: „Aufruf mit Sprung“.", 20, 0, 13,
                  categories="StructureChart;Jump")


def comment_brace():
    m = SM("comment_brace", "Comment brace", T("Kommentarklammer", "Comment brace", "Llave de comentario", "Graffa di commento",
                                               "Accolade de commentaire"),
           T("Kommentarklammer: eine geschweifte Klammer, die mehrere Shapes umfasst, mit einem Kommentar daneben. Strecken Sie sie auf "
             "die Höhe der Shapes.",
             "Comment brace: a curly brace that spans several shapes, with a comment beside it. Stretch it to the height of the shapes.",
             "Llave de comentario: una llave que abarca varias formas, con un comentario al lado. Estírela hasta la altura de las formas.",
             "Graffa di commento: una parentesi graffa che abbraccia più forme, con un commento accanto. Allungala fino all'altezza "
             "delle forme.",
             "Accolade de commentaire : une accolade qui englobe plusieurs formes, avec un commentaire à côté. Étirez-la à la hauteur "
             "des formes."),
           T("Klammer, geschweifte Klammer, Kommentar, Anmerkung, Gruppe, Strukturdiagramm", "brace, curly brace, comment, annotation, group, "
             "structure chart", "llave, comentario, anotación, grupo", "graffa, parentesi graffa, commento, annotazione",
             "accolade, commentaire, annotation, groupe"),
           "Kommentarklammer: 30 x 30 mm, links eine geschweifte Klammer 4 mm tief über die ganze Höhe (Viertelkreise mit Radius\n"
           "2 mm, Spitze in der Mitte nach rechts), rechts daneben der Kommentar, links bündig.  Ein reines Linien-Shape (Linie 2 der\n"
           "Verbinder-Liste in der Variantenfarbe, Text in Schriftstil 1 wie Text außerhalb einer Fläche).  Deutung von Visios\n"
           "„Klammer“ als Kommentar zu mehreren Shapes (die Schleife ist die Wiederholung).  Visio: „Klammer“.",
           mm(30, 1.25), mm(30, 1.25), style="Connector", text=T("Kommentar", "Comment", "Comentario", "Commento", "Commentaire"))
    m.cells(QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", QuickStyleFontMatrix="1", QuickStyleVariation="2",
            BeginArrow="0", EndArrow="0")
    m.user("R", "MIN(2 mm,Height*0.25)", "MIN(0.08 in,Height*0.25)", comment="der Radius der Bögen; die Klammer ist 2 R tief")
    k = "User.R*0.29289"
    m.geom(sec([moveto("0", "Height"), arcto("User.R", "Height-User.R", "-" + k), lineto("User.R", "Height*0.5+User.R"),
                arcto("User.R*2", "Height*0.5", k), arcto("User.R", "Height*0.5-User.R", k), lineto("User.R", "User.R"),
                arcto("0", "0", "-" + k)], nofill=True, comment="die Klammer"))
    text_block(m, x="(Width+User.R*2)*0.5+0.5 mm", w="Width-User.R*2-1 mm", halign=0)
    cat(m, "StructureChart;Comment")
    return m


def structure_chart(probe=False):
    return ([module(), library_module(), transaction_center(), information_cluster(), sc_cloud(), lexical_inclusion()] + calls()
            + [jump()] + couples() + [iteration(), comment_brace()])



def masters(folder, probe=False):
    if folder == "sw_structure":
        return structure_chart(probe), {}
    return [], {}

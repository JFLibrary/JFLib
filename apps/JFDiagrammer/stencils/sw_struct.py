#!/usr/bin/env python3
# sw_struct.py -- (JD42) SH-248 Sprachebenen-Shapes: structure chart after Yourdon/Constantine.  Used by make_software.py; not a generator itself; shared helpers in
# sw_parts.py, looks and units in sw_common.py.

import os
import re

import wf_controls as wfc
from sw_common import (WM, WPart, SM, SPart, T, P, px, mm, q, n, LANGS, five, sec, poly, moveto, lineto, ellipse_row, plus, minus,
                       prop_text, prop_bool, prop_num, prop_list, act_toggle, act_list, control, four_points, category, text_block,
                       rect_rows, flow, line_part, HERE)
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



def masters(folder, probe=False):
    if folder == "sw_structure":
        return structure_chart(probe), {}
    return [], {}

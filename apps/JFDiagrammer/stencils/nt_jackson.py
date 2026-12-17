#!/usr/bin/env python3
# nt_jackson.py -- (JD43) the masters of the Jackson stencil (SH-280, stencils/jackson), written by
# make_notations.py.  JSP (Jackson Structured Programming): structure trees of components, each a
# box; the kind of a component is a mark in its upper right corner: none for a sequence part, * for
# an iteration, o for a selection; the tree lines run from the bottom of the parent to the tops of its
# children.  JSD (Jackson System Development): system specification diagrams of processes (boxes),
# data streams (circles) and state vectors (diamonds).  Drawn anew after the notation (F2).

import nt_common as c
from nt_common import BM, Part, T, kw, q, n, W, H, ellipse, lineto, moveto
import bp_common as bp

FOLDER = "jackson"

KIND_LABEL = T("Art", "Kind", "Tipo", "Tipo", "Type")
KIND_PROMPT = T("Folge, Wiederholung (*) oder Auswahl (o)", "Sequence, iteration (*) or selection (o)",
                "Secuencia, iteración (*) o selección (o)", "Sequenza, iterazione (*) o selezione (o)",
                "Séquence, itération (*) ou sélection (o)")
KINDS = [T("Folge", "Sequence", "Secuencia", "Sequenza", "Séquence"),
         T("Wiederholung", "Iteration", "Iteración", "Iterazione", "Itération"),
         T("Auswahl", "Selection", "Selección", "Selezione", "Sélection")]


def component(file, nameu, names, prompts, keys, comment, text, kind):
    m = BM(file, nameu, names, prompts, keys, comment=comment, text=text)
    bp.box(m, 35, 15, 1.5, 0.625)
    bp.text_block(m, 0.03, 0.05, 0.87, 0.95)
    m.cells(SelectMode="0", ObjType="1", ShapeSplit="1")
    m.u("msvShapeCategories", q("JSP;Component"))
    m.u("M", "MIN(3.5 mm,Height*0.3)", "MIN(0.14 in,Height*0.3)", "die Größe der Marke oben rechts")
    m.choice("Kind", KIND_LABEL, KIND_PROMPT, KINDS, default=kind)
    body = Part("Body")
    body.geom(c.RECT)
    m.add(body)
    ink = Part("Ink").cells(bp.INK)
    cx, cy, r = "Width-Sheet.1!User.M*0.9", "Height-Sheet.1!User.M*0.9", "Sheet.1!User.M*0.5"
    star = []
    for a in (90, 30, -30):
        star += [moveto(f"{cx}+{r}*COS({a} deg)", f"{cy}+{r}*SIN({a} deg)"), lineto(f"{cx}-{r}*COS({a} deg)", f"{cy}-{r}*SIN({a} deg)")]
    ink.geom(star, nofill=True, noshow="Sheet.1!User.Kind<>1", comment="Wiederholung: *")
    ink.geom([ellipse(cx, cy, f"{r}*0.8", f"{r}*0.8")], nofill=True, noshow="Sheet.1!User.Kind<>2", comment="Auswahl: o")
    m.add(ink)
    m.conn([("Width*0.5", "0", 0, 1), ("Width", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("0", "Height*0.5", 1, 0)])
    return m


def masters():
    ms = []
    keys = kw("JSP, Jackson, Komponente, Struktur, Baum, Folge, Wiederholung, Auswahl",
              "JSP, Jackson, component, structure, tree, sequence, iteration, selection",
              "JSP, Jackson, componente, estructura, árbol, secuencia, iteración, selección",
              "JSP, Jackson, componente, struttura, albero, sequenza, iterazione, selezione",
              "JSP, Jackson, composant, structure, arbre, séquence, itération, sélection")
    ms.append(component("component", "JSP component",
                        T("Komponente", "Component", "Componente", "Componente", "Composant"),
                        T("Ein Knoten im JSP-Strukturbaum; die Art (Folge, Wiederholung, Auswahl) wählen Sie im Kontextmenü.",
                          "A node of the JSP structure tree; choose its kind (sequence, iteration, selection) in the context menu.",
                          "Un nodo del árbol de estructura JSP; elija su tipo (secuencia, iteración, selección) en el menú contextual.",
                          "Un nodo dell'albero di struttura JSP; scegli il tipo (sequenza, iterazione, selezione) nel menu contestuale.",
                          "Un nœud de l'arbre de structure JSP ; choisissez son type (séquence, itération, sélection) dans le menu contextuel."),
                        keys,
                        "Komponente (SH-280, JSP): ein Kasten; die Art steht oben rechts: keine Marke (Teil einer Folge), * (Wiederholung),\n"
                        "o (Auswahl), gezeichnet im Teil Ink in der Linienfarbe von Body.",
                        T("Komponente", "Component", "Componente", "Componente", "Composant"), 0))
    ms.append(component("iteration", "JSP iteration",
                        T("Wiederholung", "Iteration", "Iteración", "Iterazione", "Itération"),
                        T("Eine Komponente, die sich wiederholt (*); die Art wählen Sie im Kontextmenü.",
                          "A component that repeats (*); choose the kind in the context menu.",
                          "Un componente que se repite (*); elija el tipo en el menú contextual.",
                          "Un componente che si ripete (*); scegli il tipo nel menu contestuale.",
                          "Un composant qui se répète (*) ; choisissez le type dans le menu contextuel."),
                        keys, "Wiederholung (SH-280, JSP): die Komponente mit dem Stern *.",
                        T("Wiederholung", "Iteration", "Iteración", "Iterazione", "Itération"), 1))
    ms.append(component("selection", "JSP selection",
                        T("Auswahl", "Selection", "Selección", "Selezione", "Sélection"),
                        T("Eine von mehreren möglichen Komponenten (o); die Art wählen Sie im Kontextmenü.",
                          "One of several possible components (o); choose the kind in the context menu.",
                          "Uno de varios componentes posibles (o); elija el tipo en el menú contextual.",
                          "Uno di più componenti possibili (o); scegli il tipo nel menu contestuale.",
                          "Un composant parmi plusieurs possibles (o) ; choisissez le type dans le menu contextuel."),
                        keys, "Auswahl (SH-280, JSP): die Komponente mit dem Kreis o.",
                        T("Auswahl", "Selection", "Selección", "Selezione", "Sélection"), 2))

    sl = bp.link("structure_link", "Structure link",
                 T("Strukturverbinder", "Structure link", "Conector de estructura", "Connettore di struttura", "Lien de structure"),
                 T("Die Linie vom Elternknoten zu seinen Kindern; sie läuft als Baum von unten nach oben.",
                   "The line from a parent to its children; it runs as a tree from the bottom to the tops.",
                   "La línea del nodo padre a sus hijos; va en forma de árbol de abajo arriba.",
                   "La linea dal nodo padre ai figli; corre ad albero dal basso verso l'alto.",
                   "La ligne du parent à ses enfants ; elle court en arbre du bas vers le haut."),
                 kw("Strukturverbinder, Baum, Linie, Eltern, Kind, JSP", "structure link, tree, line, parent, child, JSP",
                    "conector, árbol, línea, padre, hijo, JSP", "connettore, albero, linea, padre, figlio, JSP",
                    "lien, arbre, ligne, parent, enfant, JSP"),
                 "Strukturverbinder (SH-280, JSP): dynamischer Verbinder ohne Spitzen, verlegt wie ein Organigramm von\n"
                 "oben nach unten (ShapeRouteStyle 3): vom unteren Punkt des Elternknotens zum oberen des Kinds.",
                 route=3)
    sl.u("msvShapeCategories", q("JSP;Structure"))
    ms.append(sl)

    ms.append(c.sym("process", "JSD process",
                    T("Prozess", "Process", "Proceso", "Processo", "Processus"),
                    T("Ein Prozess im JSD-Systemspezifikationsdiagramm.", "A process in a JSD system specification diagram.",
                      "Un proceso en un diagrama de especificación del sistema JSD.", "Un processo in un diagramma di specifica del sistema JSD.",
                      "Un processus dans un diagramme de spécification du système JSD."),
                    kw("Prozess, JSD, System, Spezifikation, Kasten", "process, JSD, system, specification, box",
                       "proceso, JSD, sistema, especificación", "processo, JSD, sistema, specifica", "processus, JSD, système, spécification"),
                    "Prozess (SH-280, JSD): ein Kasten im Systemspezifikationsdiagramm.",
                    T("Prozess", "Process", "Proceso", "Processo", "Processus"), [c.RECT], size=(30, 15, 1.25, 0.625), cats="JSD;Process"))
    ms.append(c.sym("data_stream", "Data stream",
                    T("Datenstrom", "Data stream", "Flujo de datos", "Flusso di dati", "Flux de données"),
                    T("Ein Datenstrom zwischen zwei Prozessen im JSD-Systemspezifikationsdiagramm: der eine schreibt, der andere liest.",
                      "A data stream between two processes in a JSD system specification diagram: one writes, the other reads.",
                      "Un flujo de datos entre dos procesos en un diagrama de especificación del sistema JSD: uno escribe, el otro lee.",
                      "Un flusso di dati tra due processi in un diagramma di specifica del sistema JSD: uno scrive, l'altro legge.",
                      "Un flux de données entre deux processus dans un diagramme de spécification du système JSD : l'un écrit, l'autre lit."),
                    kw("Datenstrom, JSD, Kreis, Nachricht, Puffer", "data stream, JSD, circle, message, buffer",
                       "flujo de datos, JSD, círculo, mensaje", "flusso di dati, JSD, cerchio, messaggio", "flux de données, JSD, cercle, message"),
                    "Datenstrom (SH-280, JSD): ein kleiner Kreis (15 mm) mit dem Namen des Stroms zwischen zwei Prozessen.",
                    c.same("D"), [[ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")]], size=(15, 15, 0.625, 0.625),
                    txt=(0.1, 0.1, 0.9, 0.9), cats="JSD;DataStream"))
    ms.append(c.sym("state_vector", "State vector",
                    T("Zustandsvektor", "State vector", "Vector de estado", "Vettore di stato", "Vecteur d'état"),
                    T("Ein Zustandsvektor im JSD-Systemspezifikationsdiagramm: ein Prozess liest den inneren Zustand eines anderen.",
                      "A state vector in a JSD system specification diagram: one process reads the inner state of another.",
                      "Un vector de estado en un diagrama de especificación del sistema JSD: un proceso lee el estado interno de otro.",
                      "Un vettore di stato in un diagramma di specifica del sistema JSD: un processo legge lo stato interno di un altro.",
                      "Un vecteur d'état dans un diagramme de spécification du système JSD : un processus lit l'état interne d'un autre."),
                    kw("Zustandsvektor, JSD, Raute, Zustand, Inspektion", "state vector, JSD, diamond, state, inspection",
                       "vector de estado, JSD, rombo, estado", "vettore di stato, JSD, rombo, stato", "vecteur d'état, JSD, losange, état"),
                    "Zustandsvektor (SH-280, JSD): eine kleine Raute (15 mm) mit dem Namen des Vektors; Verbindungspunkte an den\n"
                    "Ecken.",
                    c.same("SV"), [c.DIAMOND], size=(15, 15, 0.625, 0.625), txt=(0.2, 0.2, 0.8, 0.8), conn=c.DIAMOND_CONN,
                    cats="JSD;StateVector"))

    ll = bp.link("logical_link", "Logical link",
                 T("Logischer Verbinder", "Logical link", "Conector lógico", "Connettore logico", "Lien logique"),
                 T("Eine Verbindung zwischen Prozessen über einen Datenstrom oder Zustandsvektor (JSD).",
                   "A connection between processes through a data stream or state vector (JSD).",
                   "Una conexión entre procesos mediante un flujo de datos o un vector de estado (JSD).",
                   "Un collegamento tra processi tramite un flusso di dati o un vettore di stato (JSD).",
                   "Une liaison entre processus par un flux de données ou un vecteur d'état (JSD)."),
                 kw("Verbinder, logisch, JSD, Datenstrom, Zustandsvektor", "link, logical, JSD, data stream, state vector",
                    "conector, lógico, JSD, flujo de datos", "connettore, logico, JSD, flusso di dati", "lien, logique, JSD, flux de données"),
                 "Logischer Verbinder (SH-280, JSD): dynamischer Verbinder ohne Spitzen, gerade (ShapeRouteStyle 2).",
                 route=2)
    ll.sections = [s for s in ll.sections if not s.startswith("[Geometry]")]
    ll.geom(["RelMoveTo  X = 0; Y = 0\n", "RelLineTo  X = 1; Y = 1\n"], nofill=True)
    ll.u("msvShapeCategories", q("JSD;Link"))
    ms.append(ll)
    return ms


ORDER = ["component", "iteration", "selection", "structure_link", "process", "data_stream", "state_vector", "logical_link"]

HEAD = dict(stencil="Jackson", file=FOLDER, category="software", quick=4,
            name=T("Jackson", "Jackson", "Jackson", "Jackson", "Jackson"),
            comment="Jackson (SH-280, JD43): JSP-Strukturbäume (Komponenten mit Folge, Wiederholung, Auswahl) und\n"
                    "JSD-Systemspezifikationsdiagramme (Prozesse, Datenströme, Zustandsvektoren), neu nach der Notation gezeichnet.")

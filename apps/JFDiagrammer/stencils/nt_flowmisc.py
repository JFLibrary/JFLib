#!/usr/bin/env python3
# nt_flowmisc.py -- (JD43) the masters of "Verschiedene Flussdiagramm-Shapes" (SH-022,
# stencils/flowchart_misc), written by make_notations.py.  Norm forms (F2): the ISO 5807 symbols
# (copies of the audit and flowchart masters where they exist, same NameU), the classic data
# processing symbols of ANSI X3.5 (sort, collate, merge, extract, offline storage, card deck, delay)
# and the summing and OR junctions; the rest generic in the NetLab style.  36 x 24 mm like the
# flowchart shapes, circles 15 x 15 mm like the page references.

import nt_common as c
from nt_common import T, kw, q, n, W, H, ellipse, lineto, moveto
import bp_common as bp

FOLDER = "flowchart_misc"


def tri_down():
    return bp.fpoly([(0, 1), (1, 1), (0.5, 0)])


def tri_up():
    return bp.fpoly([(0, 0), (1, 0), (0.5, 1)])


def masters():
    ms = []
    ms.append(bp.Copy("audit", "marked_process", "Visio: Markierter Vorgang"))
    ms.append(bp.Copy("audit", "magnetic_tape", "Visio: Magnetband"))

    ms.append(c.sym(
        "delay", "Delay",
        T("Verzögerung", "Delay", "Retraso", "Ritardo", "Délai"),
        T("Eine Wartezeit im Ablauf.", "A waiting time in the flow.", "Un tiempo de espera en el flujo.",
          "Un tempo di attesa nel flusso.", "Un temps d'attente dans le flux."),
        kw("Verzögerung, Warten, Wartezeit, D-Form, Pause", "delay, wait, waiting time, D shape, pause",
           "retraso, espera, forma D, pausa", "ritardo, attesa, forma D, pausa", "délai, attente, forme D, pause"),
        "Verzögerung (SH-022): die D-Form (links eckig, rechts ein Halbkreis über die ganze Höhe).",
        T("Verzögerung", "Delay", "Retraso", "Ritardo", "Délai"),
        [[moveto("0", "0"), lineto("Width-User.R", "0"),
          c.earcto("Width-User.R", "Height", "Width", "Height*0.5", "0 deg", "User.R*2/Height"),
          lineto("0", "Height"), lineto("0", "0")]],
        user=[("R", "MIN(Height*0.5,Width*0.5)", None, "der Halbmesser des Bogens rechts")],
        txt=(0.04, 0, 0.85, 1)))

    sort = c.inked(
        "sort", "Sort",
        T("Sortieren", "Sort", "Ordenar", "Ordinamento", "Tri"),
        T("Daten in eine Reihenfolge bringen (ANSI X3.5).", "Putting data in order (ANSI X3.5).",
          "Poner los datos en orden (ANSI X3.5).", "Mettere i dati in ordine (ANSI X3.5).",
          "Mettre les données en ordre (ANSI X3.5)."),
        kw("Sortieren, Ordnen, Reihenfolge, Raute", "sort, order, sequence, diamond", "ordenar, secuencia, rombo",
           "ordinare, sequenza, rombo", "trier, ordre, losange"),
        "Sortieren (SH-022, ANSI X3.5): die Raute mit der waagrechten Linie durch die Mitte (Ink).",
        T("Sortieren", "Sort", "Ordenar", "Ordina", "Trier"),
        [c.DIAMOND], [c.sec([moveto("0", "Height*0.5"), lineto("Width", "Height*0.5")], nofill=True)],
        txt=(0.2, 0.5, 0.8, 0.85), conn=c.DIAMOND_CONN)
    ms.append(sort)

    ms.append(c.sym(
        "collate", "Collate",
        T("Mischen", "Collate", "Intercalar", "Fusione ordinata", "Interclassement"),
        T("Zwei oder mehr Datenbestände zu einem mischen und wieder trennen (ANSI X3.5).",
          "Merging two or more sets of data into one and separating them again (ANSI X3.5).",
          "Intercalar dos o más conjuntos de datos y volver a separarlos (ANSI X3.5).",
          "Fondere due o più insiemi di dati e separarli di nuovo (ANSI X3.5).",
          "Interclasser deux ensembles de données ou plus et les séparer à nouveau (ANSI X3.5)."),
        kw("Mischen, Sanduhr, Zusammenführen, Trennen", "collate, hourglass, merge, separate", "intercalar, reloj de arena",
           "fusione, clessidra", "interclassement, sablier"),
        "Mischen (SH-022, ANSI X3.5 „collate“; Visio: Sortierer): zwei Dreiecke Spitze an Spitze (Sanduhr), ein Umriss.",
        None, [bp.fpoly([(0, 1), (1, 1), (0.5, 0.5), (1, 0), (0, 0), (0.5, 0.5)])], size=(24, 24, 1.0, 1.0),
        conn=[("Width*0.5", "0", 0, 1), ("Width*0.75", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("Width*0.25", "Height*0.5", 1, 0)]))

    ms.append(c.sym(
        "merge", "Merge",
        T("Zusammenführen", "Merge", "Combinar", "Unione", "Fusion"),
        T("Zwei oder mehr Datenbestände zu einem zusammenführen (ANSI X3.5).", "Combining two or more sets of data into one (ANSI X3.5).",
          "Combinar dos o más conjuntos de datos en uno (ANSI X3.5).", "Unire due o più insiemi di dati in uno (ANSI X3.5).",
          "Réunir deux ensembles de données ou plus en un seul (ANSI X3.5)."),
        kw("Zusammenführen, Dreieck, Vereinigen, Mischen", "merge, triangle, combine, join", "combinar, triángulo, unir",
           "unire, triangolo, combinare", "fusionner, triangle, réunir"),
        "Zusammenführen (SH-022, ANSI X3.5): ein Dreieck mit der Spitze nach unten.",
        None,
        [tri_down()], size=(30, 24, 1.25, 1.0), txt=(0.15, 0.5, 0.85, 0.95),
        conn=[("Width*0.5", "0", 0, 1), ("Width*0.75", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("Width*0.25", "Height*0.5", 1, 0)]))

    ms.append(c.sym(
        "extract", "Extract",
        T("Trennen", "Extract", "Extraer", "Estrazione", "Extraction"),
        T("Einen Teil der Daten aus einem Bestand herausnehmen (ANSI X3.5).", "Taking part of the data out of a set (ANSI X3.5).",
          "Extraer una parte de los datos de un conjunto (ANSI X3.5).", "Estrarre una parte dei dati da un insieme (ANSI X3.5).",
          "Extraire une partie des données d'un ensemble (ANSI X3.5)."),
        kw("Trennen, Herausnehmen, Dreieck, Aufteilen", "extract, take out, triangle, split", "extraer, triángulo, dividir",
           "estrarre, triangolo, dividere", "extraire, triangle, diviser"),
        "Trennen (SH-022, ANSI X3.5 „extract“): ein Dreieck mit der Spitze nach oben.",
        None,
        [tri_up()], size=(30, 24, 1.25, 1.0), txt=(0.15, 0.05, 0.85, 0.5),
        conn=[("Width*0.5", "0", 0, 1), ("Width*0.75", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("Width*0.25", "Height*0.5", 1, 0)]))

    ms.append(c.inked(
        "offline_storage", "Offline storage",
        T("Offlinespeicher", "Offline storage", "Almacenamiento sin conexión", "Archivio offline", "Stockage hors ligne"),
        T("Daten, die außerhalb des Systems abgelegt sind (ANSI X3.5).", "Data stored outside the system (ANSI X3.5).",
          "Datos almacenados fuera del sistema (ANSI X3.5).", "Dati archiviati fuori dal sistema (ANSI X3.5).",
          "Données stockées hors du système (ANSI X3.5)."),
        kw("Offline, Ablage, Archiv, Speicher, Dreieck", "offline, storage, archive, file, triangle", "sin conexión, archivo, triángulo",
           "offline, archivio, triangolo", "hors ligne, archive, triangle"),
        "Offlinespeicher (SH-022, ANSI X3.5): das Dreieck mit der Spitze nach unten und dem Querstrich nahe der Spitze (Ink).",
        T("Ablage", "Storage", "Archivo", "Archivio", "Archive"),
        [tri_down()], [c.sec([moveto("Width*0.4", "Height*0.2"), lineto("Width*0.6", "Height*0.2")], nofill=True)],
        size=(30, 24, 1.25, 1.0), txt=(0.15, 0.5, 0.85, 0.95),
        conn=[("Width*0.5", "0", 0, 1), ("Width*0.75", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("Width*0.25", "Height*0.5", 1, 0)]))

    # card deck: three punched cards (corner cut top left), the two behind as the strips that show
    card = [("0", "0"), ("Width-2*User.D", "0"), ("Width-2*User.D", "Height-2*User.D"), ("User.C", "Height-2*User.D"),
            ("0", "Height-2*User.D-User.C")]
    ms.append(c.sym(
        "card_deck", "Card deck",
        T("Kartenstapel", "Card deck", "Mazo de tarjetas", "Pacco di schede", "Paquet de cartes"),
        T("Ein Stapel Lochkarten (ANSI X3.5).", "A deck of punched cards (ANSI X3.5).", "Un mazo de tarjetas perforadas (ANSI X3.5).",
          "Un pacco di schede perforate (ANSI X3.5).", "Un paquet de cartes perforées (ANSI X3.5)."),
        kw("Kartenstapel, Lochkarte, Karte, Stapel, Datenträger", "card deck, punched card, card, deck, medium",
           "mazo, tarjeta perforada, soporte", "pacco, scheda perforata, supporto", "paquet, carte perforée, support"),
        "Kartenstapel (SH-022, ANSI X3.5): drei Lochkarten (Ecke oben links abgeschnitten) versetzt hintereinander; die\n"
        "hinteren nur als sichtbare Streifen mit Fuge (Designs ohne Shape-Linien), ein Umriss je Fläche.",
        T("Karten", "Cards", "Tarjetas", "Schede", "Cartes"),
        [bp.poly([("2*User.D+User.C", "Height"), ("Width", "Height"), ("Width", "2*User.D"), ("Width-User.D+User.G", "2*User.D"),
                  ("Width-User.D+User.G", "Height-User.D+User.G"), ("User.D+User.C+User.G*0.5", "Height-User.D+User.G")]),
         bp.poly([("User.D+User.C", "Height-User.D"), ("Width-User.D", "Height-User.D"), ("Width-User.D", "User.D"),
                  ("Width-2*User.D+User.G", "User.D"), ("Width-2*User.D+User.G", "Height-2*User.D+User.G"),
                  ("User.C+User.G*0.5", "Height-2*User.D+User.G")]),
         bp.poly(card)],
        user=[("D", "MIN(3 mm,Height*0.12)", "MIN(0.12 in,Height*0.12)", "der Versatz der Karten"),
              ("C", "MIN(5 mm,Height*0.25)", "MIN(0.2 in,Height*0.25)", "die abgeschnittene Ecke"),
              ("G", "0.8 mm", "0.03 in", "die Fuge")],
        txt=(0, 0, 0.85, 0.75)))

    def junction(file, nameu, names, prompts, keys, comment, angle):
        arm = [c.sec([moveto(f"Width*0.5+Width*0.5*COS({angle})", f"Height*0.5+Height*0.5*SIN({angle})"),
                      lineto(f"Width*0.5-Width*0.5*COS({angle})", f"Height*0.5-Height*0.5*SIN({angle})"),
                      moveto(f"Width*0.5-Width*0.5*SIN({angle})", f"Height*0.5+Height*0.5*COS({angle})"),
                      lineto(f"Width*0.5+Width*0.5*SIN({angle})", f"Height*0.5-Height*0.5*COS({angle})")], nofill=True)]
        m = c.inked(file, nameu, names, prompts, keys, comment, None,
                    [[ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")]], arm, size=(15, 15, 0.625, 0.625))
        m.cell("HideText", "TRUE")
        return m

    ms.append(junction(
        "summing_junction", "Summing junction",
        T("Summierverbindung", "Summing junction", "Unión de suma", "Giunzione di somma", "Jonction de sommation"),
        T("Mehrere Zweige laufen zusammen (Kreis mit Kreuz).", "Several branches come together (circle with a cross).",
          "Varias ramas se unen (círculo con aspa).", "Più rami si uniscono (cerchio con croce).",
          "Plusieurs branches se rejoignent (cercle avec une croix)."),
        kw("Summieren, Verbindung, Zusammenfluss, Kreis, Kreuz", "summing, junction, confluence, circle, cross",
           "suma, unión, círculo, aspa", "somma, giunzione, cerchio, croce", "sommation, jonction, cercle, croix"),
        "Summierverbindung (SH-022): ein Kreis mit einem Schrägkreuz (×) bis an den Rand (Ink).", "45 deg"))
    ms.append(junction(
        "or_junction", "Or",
        T("Oder", "Or", "O", "Oppure", "Ou"),
        T("Eine Oder-Verknüpfung von Zweigen (Kreis mit Plus).", "An OR of branches (circle with a plus).",
          "Una O de ramas (círculo con signo más).", "Un OR di rami (cerchio con più).", "Un OU de branches (cercle avec un plus)."),
        kw("Oder, Verknüpfung, Kreis, Plus, Logik", "or, junction, circle, plus, logic", "o, unión, círculo, más, lógica",
           "oppure, giunzione, cerchio, più, logica", "ou, jonction, cercle, plus, logique"),
        "Oder (SH-022): ein Kreis mit einem Kreuz (+) bis an den Rand (Ink).", "0 deg"))
    return ms


ORDER = ["marked_process", "magnetic_tape", "delay", "sort", "collate", "merge", "extract", "offline_storage", "card_deck",
         "summing_junction", "or_junction"]

HEAD = dict(stencil="Miscellaneous Flowchart Shapes", file=FOLDER, category="flowchart", quick=0,
            name=T("Verschiedene Flussdiagramm-Shapes", "Miscellaneous flowchart shapes", "Formas varias de diagrama de flujo",
                   "Forme varie per diagrammi di flusso", "Formes diverses de diagramme de flux"),
            comment="Verschiedene Flussdiagramm-Shapes (SH-022, JD43): weitere Symbole nach ISO 5807 (Kopien aus audit und\n"
                    "flowchart, gleicher NameU), die klassischen Datenverarbeitungssymbole nach ANSI X3.5 und Verknüpfungen;\n"
                    "der Rest generisch im NetLab-Stil.")

#!/usr/bin/env python3
# make_tqm.py -- (JD36) writes the masters and stencil.txt of the TQM diagram stencil (SH-043,
# stencils/tqm).  Deterministic; run it after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_tqm.py
#
# Do not edit the .master files of tqm/ by hand.  What the stencil is (stencils/README.md,
# "Geschäftsprozess (JD36)"):
#
# - The process chart symbols of ASME (operation ○, inspection □, transport ⇨, delay D, storage ▽) in their
#   norm form (FEATURES.md F2), with the combined operation/inspection and the black variants (manufacturing,
#   move, inspection) of the work flow charts; small symbols (14 mm) with their text below in the font of the
#   connector list.
# - The rest is generic: the flowchart and function shapes of TQM charts, cause and effect pieces, force field,
#   cross-functional grids and connectors, own drawings in the NetLab style.

import bp_common as bp
from bp_common import BM, DARK, Part, T, ellipse, lineto, moveto, n, q

GEN = "make_tqm.py"
FOLDER = "tqm"

SMALL = (14, 14, 0.56, 0.56)


def kw(de, en, es, it, fr):
    return T(de, en, es, it, fr)


def small(file, nameu, names, prompts, keywords, comment, text, rows, size=SMALL, black=False, conn=None, cats="TQM"):
    """a small symbol with its text below: rows its form (sections); black: filled in the design's Dark"""
    m = BM(file, nameu, names, prompts, keywords, comment=comment, text=text, line_style="Connector")
    bp.box(m, *size)
    bp.text_below(m)
    m.cells(ObjType="1")
    m.u("msvShapeCategories", q(cats))
    if black:
        m.cells(QuickStyleLineMatrix="2", QuickStyleLineColor="100", LinePattern="0", FillForegnd=DARK, FillBkgnd="FillForegnd",
                FillPattern="1")
        for sec in rows:
            m.geom(sec)
    else:
        m.cells(QuickStyleLineMatrix="100", SelectMode="0")
        b = Part("Body")
        for sec in rows:
            b.geom(sec)
        m.add(b)
    m.conn(conn or bp.conn4())
    return m


CIRCLE = [ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")]
SQUARE = bp.rect("0", "0", "Width", "Height")
TRI_DOWN = bp.fpoly([(0.5, 0), (1, 1), (0, 1)])
ARROW = bp.fpoly([(0, 0.3), (0.55, 0.3), (0.55, 0.05), (1, 0.5), (0.55, 0.95), (0.55, 0.7), (0, 0.7)])
DELAY = [moveto("0", "0"), lineto("Width*0.5", "0"), bp.arcto("Width*0.5", "Height", "Width*0.5"), lineto("0", "Height"), lineto("0", "0")]


def masters():
    ms = []
    ms.append(small("operation", "Operation",
                    T("Vorgang", "Operation", "Operación", "Operazione", "Opération"),
                    T("Ein Arbeitsgang, der das Werkstück oder die Information verändert (ASME-Symbol).",
                      "A work step that changes the part or the information (ASME symbol).",
                      "Un paso de trabajo que cambia la pieza o la información (símbolo ASME).",
                      "Una fase di lavoro che cambia il pezzo o l'informazione (simbolo ASME).",
                      "Une étape de travail qui modifie la pièce ou l'information (symbole ASME)."),
                    kw("Vorgang, Arbeitsgang, Bearbeitung, Kreis, ASME, TQM", "operation, work step, processing, circle, ASME, TQM",
                       "operación, paso, círculo, ASME", "operazione, fase, cerchio, ASME", "opération, étape, cercle, ASME"),
                    "Vorgang (SH-043): der Kreis der ASME-Arbeitsablaufsymbole, Text darunter.",
                    T("Vorgang", "Operation", "Operación", "Operazione", "Opération"), [CIRCLE]))
    ms.append(small("inspection", "Inspection",
                    T("Prüfung", "Inspection", "Inspección", "Ispezione", "Contrôle"),
                    T("Eine Prüfung von Menge oder Qualität (ASME-Symbol).", "A check of quantity or quality (ASME symbol).",
                      "Una inspección de cantidad o calidad (símbolo ASME).", "Un controllo di quantità o qualità (simbolo ASME).",
                      "Un contrôle de quantité ou de qualité (symbole ASME)."),
                    kw("Prüfung, Kontrolle, Qualität, Quadrat, ASME, TQM", "inspection, check, quality, square, ASME, TQM",
                       "inspección, control, calidad, cuadrado", "ispezione, controllo, qualità, quadrato", "contrôle, inspection, qualité, carré"),
                    "Prüfung (SH-043): das Quadrat der ASME-Arbeitsablaufsymbole, Text darunter.",
                    T("Prüfung", "Inspection", "Inspección", "Ispezione", "Contrôle"), [SQUARE]))
    ms.append(small("transport", "Transport",
                    T("Transport", "Transport", "Transporte", "Trasporto", "Transport"),
                    T("Ein Transport von einem Ort zum anderen (ASME-Symbol).", "A move from one place to another (ASME symbol).",
                      "Un traslado de un lugar a otro (símbolo ASME).", "Uno spostamento da un luogo all'altro (simbolo ASME).",
                      "Un déplacement d'un lieu à un autre (symbole ASME)."),
                    kw("Transport, Verkehr, Bewegung, Pfeil, ASME, TQM", "transport, move, movement, arrow, ASME, TQM",
                       "transporte, movimiento, flecha", "trasporto, movimento, freccia", "transport, déplacement, flèche"),
                    "Transport (SH-043, in Visio „Verkehr“): der Blockpfeil der ASME-Arbeitsablaufsymbole, Text darunter.",
                    T("Transport", "Transport", "Transporte", "Trasporto", "Transport"), [ARROW], size=(18, 12, 0.72, 0.48)))
    ms.append(small("delay", "Delay",
                    T("Verzögerung", "Delay", "Demora", "Attesa", "Attente"),
                    T("Eine Wartezeit, bevor es weitergeht (ASME-Symbol).", "A wait before the work goes on (ASME symbol).",
                      "Una espera antes de continuar (símbolo ASME).", "Un'attesa prima di proseguire (simbolo ASME).",
                      "Une attente avant de continuer (symbole ASME)."),
                    kw("Verzögerung, Wartezeit, Liegezeit, D, ASME, TQM", "delay, waiting, wait time, D, ASME, TQM",
                       "demora, espera, D, ASME", "attesa, ritardo, D, ASME", "attente, retard, D, ASME"),
                    "Verzögerung (SH-043): das D der ASME-Arbeitsablaufsymbole, Text darunter.",
                    T("Verzögerung", "Delay", "Demora", "Attesa", "Attente"), [DELAY]))
    ms.append(small("storage", "Storage",
                    T("Lagerung", "Storage", "Almacenamiento", "Immagazzinamento", "Stockage"),
                    T("Ein geplantes Lager, aus dem nur gegen Beleg entnommen wird (ASME-Symbol).",
                      "A planned store from which only a document releases goods (ASME symbol).",
                      "Un almacén previsto del que solo se retira con documento (símbolo ASME).",
                      "Un magazzino previsto da cui si preleva solo con documento (simbolo ASME).",
                      "Un stockage prévu dont on ne sort que sur document (symbole ASME)."),
                    kw("Lager, Lagerung, Speicher, Dreieck, ASME, TQM", "storage, store, warehouse, triangle, ASME, TQM",
                       "almacén, almacenamiento, triángulo", "magazzino, immagazzinamento, triangolo", "stockage, magasin, triangle"),
                    "Lagerung (SH-043, in Visio „Speicher“): das Dreieck mit der Spitze nach unten der ASME-Arbeitsablaufsymbole.",
                    T("Lager", "Storage", "Almacén", "Magazzino", "Stock"), [TRI_DOWN],
                    conn=[("Width*0.5", "0", 0, 1), ("Width*0.75", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("Width*0.25", "Height*0.5", 1, 0)]))
    ms.append(small("operation_inspection", "Operation/inspection",
                    T("Vorgang mit Prüfung", "Operation/inspection", "Operación con inspección", "Operazione con ispezione", "Opération avec contrôle"),
                    T("Ein Arbeitsgang, der zugleich prüft (kombiniertes ASME-Symbol).", "An operation that checks at the same time (combined ASME symbol).",
                      "Una operación que a la vez inspecciona (símbolo ASME combinado).", "Un'operazione che allo stesso tempo controlla (simbolo ASME combinato).",
                      "Une opération qui contrôle en même temps (symbole ASME combiné)."),
                    kw("Vorgang, Prüfung, kombiniert, ASME, TQM", "operation, inspection, combined, ASME, TQM", "operación, inspección, combinado",
                       "operazione, ispezione, combinato", "opération, contrôle, combiné"),
                    "Vorgang mit Prüfung (SH-043): der Kreis im Quadrat; der Kreis ist ein Loch (Gerade-Ungerade-Regel) mit einem\n"
                    "kleineren Kreis darin, so bleiben beide Formen auch in Designs ohne Shape-Linien zu sehen.",
                    T("Vorgang/Prüfung", "Operation/inspection", "Operación/inspección", "Operazione/ispezione", "Opération/contrôle"),
                    [SQUARE, [ellipse("Width*0.5", "Height*0.5", "Width*0.42", "Height*0.42")],
                     [ellipse("Width*0.5", "Height*0.5", "Width*0.34", "Height*0.34")]]))
    ms.append(small("manufacturing", "Manufacturing",
                    T("Fertigung", "Manufacturing", "Fabricación", "Fabbricazione", "Fabrication"),
                    T("Ein wertschöpfender Fertigungsschritt, als schwarzer Kreis.", "A value-adding manufacturing step, as a black circle.",
                      "Un paso de fabricación que añade valor, como círculo negro.", "Una fase di fabbricazione a valore aggiunto, come cerchio nero.",
                      "Une étape de fabrication à valeur ajoutée, en cercle noir."),
                    kw("Fertigung, Herstellung, wertschöpfend, Kreis, schwarz, TQM", "manufacturing, production, value adding, circle, black, TQM",
                       "fabricación, producción, círculo, negro", "fabbricazione, produzione, cerchio, nero", "fabrication, production, cercle, noir"),
                    "Fertigung (SH-043): ein schwarzer Kreis (Dark des Designs), Text darunter.",
                    T("Fertigung", "Manufacturing", "Fabricación", "Fabbricazione", "Fabrication"), [CIRCLE], size=(10, 10, 0.4, 0.4), black=True))
    ms.append(small("move", "Move",
                    T("Verschieben", "Move", "Traslado", "Spostamento", "Déplacement"),
                    T("Ein Weitergeben ohne Wertschöpfung, als schwarzes Dreieck nach unten.", "Passing on without adding value, as a black triangle pointing down.",
                      "Un traslado sin valor añadido, como triángulo negro hacia abajo.", "Un passaggio senza valore aggiunto, come triangolo nero verso il basso.",
                      "Un passage sans valeur ajoutée, en triangle noir pointe en bas."),
                    kw("Verschieben, Weitergabe, Dreieck, schwarz, TQM", "move, hand over, triangle, black, TQM", "traslado, triángulo, negro",
                       "spostamento, triangolo, nero", "déplacement, triangle, noir"),
                    "Verschieben (SH-043): ein schwarzes Dreieck mit der Spitze nach unten (Dark des Designs), Text darunter.",
                    T("Verschieben", "Move", "Traslado", "Spostamento", "Déplacement"), [TRI_DOWN], size=(10, 10, 0.4, 0.4), black=True))
    return ms


ORDER = ["operation", "inspection", "transport", "delay", "storage", "operation_inspection", "manufacturing", "move"]

HEAD = dict(stencil="TQM Diagram Shapes", file=FOLDER, category="business", quick=6,
            name=T("TQM-Diagramm-Shapes", "TQM diagram shapes", "Formas de diagrama TQM", "Forme per diagrammi TQM", "Formes de diagramme TQM"),
            comment="TQM-Diagramm-Shapes (SH-043, JD36): die Arbeitsablaufsymbole nach ASME in Normform (F2) und die übrigen Shapes\n"
                    "von TQM-Diagrammen in eigener Zeichnung.")


def main():
    by = {m.file: m for m in masters()}
    missing = [f for f in ORDER if f not in by] + [f for f in by if f not in ORDER]
    if missing:
        raise SystemExit(f"make_tqm.py: ORDER und Master passen nicht: {missing}")
    bp.write(FOLDER, GEN, HEAD, [by[f] for f in ORDER])


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
# make_fault_tree.py -- (JD36) writes the masters and stencil.txt of the fault tree stencil (SH-037,
# stencils/fault_tree).  Deterministic; run it after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_fault_tree.py
#
# Do not edit the .master files of fault_tree/ by hand.  What the stencil is (stencils/README.md,
# "Geschäftsprozess (JD36)"):
#
# - Events and gates of fault tree analysis after IEC 61025 in the usual form (FEATURES.md F2): AND with a
#   round top, OR as a shield, exclusive OR with a second base line, priority AND with a bar across the
#   base, k-out-of-n (voting) as OR with k/n inside, inhibit as a hexagon; basic event a circle,
#   undeveloped event a diamond, house event a house, conditional event an oval, the event a rectangle,
#   transfer in and out triangles.
# - AND, OR, exclusive OR and voting can also be drawn as IEC 60617-12 boxes (& ≥1 =1 ≥k): context menu
#   "Form" (shape data), the symbol inside is the part Q.
# - Gates are groups (SelectMode 0): Body draws the form in the design, Ink bars and lines in Body's line
#   colour (JD27).  The gate's own text (an identifier like G1) stands to its right, the text of the small
#   events below them, both in the font of the connector list.
# - Connection points: the output on top, the inputs at the bottom (all inputs meet in one point; the tree
#   routing of the template draws them as a bus), the condition of the inhibit gate on its right.

import bp_common as bp
from bp_common import BM, Part, T, arcto, earcto, ellipse, fpoly, lineto, moveto, n, q

GEN = "make_fault_tree.py"
FOLDER = "fault_tree"

FORM_LABEL = T("Form", "Form", "Forma", "Forma", "Forme")
FORM_PROMPT = T("Fehlerbaum-Form oder Rechteck nach IEC 60617-12", "Fault tree form or IEC 60617-12 box",
                "Forma de árbol de fallos o rectángulo IEC 60617-12", "Forma dell'albero dei guasti o rettangolo IEC 60617-12",
                "Forme d'arbre de défaillance ou rectangle CEI 60617-12")
FORMS = [T("Fehlerbaum", "Fault tree", "Árbol de fallos", "Albero dei guasti", "Arbre de défaillance"),
         T("IEC 60617-12", "IEC 60617-12", "IEC 60617-12", "IEC 60617-12", "CEI 60617-12")]
PROB = dict(name="Probability", type=2,
            label=T("Wahrscheinlichkeit", "Probability", "Probabilidad", "Probabilità", "Probabilité"),
            prompt=T("Eintrittswahrscheinlichkeit des Ereignisses", "Probability of the event", "Probabilidad del evento",
                     "Probabilità dell'evento", "Probabilité de l'événement"))


def kw(de, en, es, it, fr):
    return T(de, en, es, it, fr)


# ------------------------------------------------------------------------------- forms (rows)

AND = [moveto("0", "0"), lineto("Width", "0"), lineto("Width", "Height*0.5"),
       earcto("0", "Height*0.5", "Width*0.5", "Height", "0 deg", "Width/Height"), lineto("0", "0")]


def shield(y0="0"):
    """the OR form: two arcs from the base corners up to the tip and a hollow base; y0 the base"""
    return [moveto("0", y0), arcto("Width*0.5", "Height", "-Width*0.16"), arcto("Width", y0, "-Width*0.16"),
            arcto("0", y0, f"(Height-{y0})*0.18")]


OR = shield()
BOX = bp.rect("0", "0", "Width", "Height")
HEXAGON = fpoly([(0.5, 0), (1, 0.25), (1, 0.75), (0.5, 1), (0, 0.75), (0, 0.25)])


def gate(file, nameu, names, prompts, keywords, comment, classic, form=None, qualifier=None, ink=(), parts=(),
         size=(16, 16, 0.64, 0.64), bottom="0", extra_conn=(), label_left=False):
    """a gate: classic the sections of its fault tree form; form: the IEC 60617-12 box is offered (context
    menu Form) with `qualifier` (a text, may hold {fld 0} on Prop.K) in the part Q"""
    m = BM(file, nameu, names, prompts, keywords, comment=comment, line_style="Connector")
    bp.box(m, *size)
    m.cell("TxtWidth", "30 mm", "1.2 in").cell("TxtHeight", "8 mm", "0.32 in")
    if label_left:
        # the condition glues on the right: the identifier stands on the left
        m.cell("TxtPinX", "-1 mm", "-0.04 in")
        m.cells(TxtPinY="Height*0.5", TxtLocPinX="TxtWidth", TxtLocPinY="TxtHeight*0.5")
    else:
        m.cell("TxtPinX", "Width+1 mm", "Width+0.04 in")
        m.cells(TxtPinY="Height*0.5", TxtLocPinX="0", TxtLocPinY="TxtHeight*0.5")
    for k, v in bp.OUTSIDE:
        m.cell(k, v)
    m.cells(SelectMode="0", ObjType="1")
    m.raw("[Paragraph]\nRow  HorzAlign = " + ("2" if label_left else "0"))
    m.u("msvShapeCategories", q("FaultTree;Gate"))
    hide = None
    if form:
        m.choice("Form", FORM_LABEL, FORM_PROMPT, FORMS)
        hide = "Sheet.1!User.Form=1"
    b = Part("Body")
    for sec in classic:
        b.geom(sec, noshow=hide)
    if form:
        b.geom(BOX, noshow="Sheet.1!User.Form=0", comment="das Rechteck nach IEC 60617-12")
    m.add(b)
    if ink:
        p = Part("Ink").cells(bp.INK)
        for sec in ink:
            p.geom(sec, noshow=hide)
        m.add(p)
    for part in parts:
        m.add(part)
    if form:
        qp = Part("Q", text=bp.same(qualifier))
        qp.cells([("HideText", "Sheet.1!User.Form=0"), ("TxtPinX", "Width*0.5"), ("TxtPinY", "Height*0.62"),
                  ("TxtWidth", "Width"), ("TxtHeight", "Height*0.5"), ("TxtLocPinX", "TxtWidth*0.5"), ("TxtLocPinY", "TxtHeight*0.5")])
        if "{fld" in qualifier:
            qp.fields([{"value": "Sheet.1!User.K", "format": '"0"', "type": 2}])
        m.add(qp)
    m.conn([("Width*0.5", "Height", 0, -1), ("Width*0.5", bottom, 0, 1)] + list(extra_conn))
    return m


def event(file, nameu, names, prompts, keywords, comment, text, rows, size, below=True, conn=None, prob=True,
          cats="FaultTree;Event", line_rows=None):
    """an event: rows its form (sections); below: the text under it (connector list), else inside"""
    m = BM(file, nameu, names, prompts, keywords, comment=comment, text=text,
           line_style="Connector" if below else None)
    bp.box(m, *size)
    if below:
        bp.text_below(m)
        m.cell("QuickStyleLineMatrix", "100")
    else:
        bp.text_block(m, 0.08, 0.05, 0.92, 0.95)
    m.cell("ObjType", "1")
    m.u("msvShapeCategories", q(cats))
    if prob:
        m.prop(**PROB)
    if below:
        # the form in a part with style Normal (its line and fill from the design), the text on the group
        m.cell("SelectMode", "0")
        b = Part("Body")
        for sec in rows:
            b.geom(sec)
        m.add(b)
        if line_rows:
            p = Part("Ink").cells(bp.INK)
            p.geom(line_rows)
            m.add(p)
    else:
        for sec in rows:
            m.geom(sec)
    m.conn(conn or [("Width*0.5", "Height", 0, -1), ("Width*0.5", "0", 0, 1)])
    return m


def masters():
    ms = []
    k_rows = T("{fld 0}/{fld 1}", "{fld 0}/{fld 1}", "{fld 0}/{fld 1}", "{fld 0}/{fld 1}", "{fld 0}/{fld 1}")

    ms.append(gate("and_gate", "AND gate",
                   T("UND-Gatter", "AND gate", "Puerta Y", "Porta AND", "Porte ET"),
                   T("Das Ereignis darüber tritt ein, wenn alle Eingangsereignisse eintreten (IEC 61025).",
                     "The event above occurs when all input events occur (IEC 61025).",
                     "El evento superior ocurre cuando ocurren todos los eventos de entrada (IEC 61025).",
                     "L'evento superiore si verifica quando si verificano tutti gli eventi di ingresso (IEC 61025).",
                     "L'événement supérieur survient lorsque tous les événements d'entrée surviennent (CEI 61025)."),
                   kw("UND, Gatter, Fehlerbaum, alle, Verknüpfung", "AND, gate, fault tree, all, logic",
                      "Y, puerta, árbol de fallos, todos", "AND, porta, albero dei guasti, tutti", "ET, porte, arbre de défaillance, tous"),
                   "UND-Gatter (SH-037): unten gerade, oben ein Halbkreis (IEC 61025); als Rechteck nach IEC 60617-12 mit &.",
                   [AND], form=True, qualifier="&"))
    ms.append(gate("or_gate", "OR gate",
                   T("ODER-Gatter", "OR gate", "Puerta O", "Porta OR", "Porte OU"),
                   T("Das Ereignis darüber tritt ein, wenn mindestens ein Eingangsereignis eintritt (IEC 61025).",
                     "The event above occurs when at least one input event occurs (IEC 61025).",
                     "El evento superior ocurre cuando ocurre al menos un evento de entrada (IEC 61025).",
                     "L'evento superiore si verifica quando si verifica almeno un evento di ingresso (IEC 61025).",
                     "L'événement supérieur survient lorsqu'au moins un événement d'entrée survient (CEI 61025)."),
                   kw("ODER, Gatter, Fehlerbaum, mindestens eines", "OR, gate, fault tree, at least one",
                      "O, puerta, árbol de fallos", "OR, porta, albero dei guasti", "OU, porte, arbre de défaillance"),
                   "ODER-Gatter (SH-037): ein Schild aus zwei Bögen mit hohler Grundlinie (IEC 61025); als Rechteck mit ≥1.",
                   [OR], form=True, qualifier="≥1", bottom="Height*0.18"))
    ms.append(event(
        "basic_event", "Basic event",
        T("Basisereignis", "Basic event", "Evento básico", "Evento base", "Événement de base"),
        T("Ein Ereignis, das nicht weiter zerlegt wird, etwa ein Bauteilausfall (IEC 61025).",
          "An event that is not developed further, such as a component failure (IEC 61025).",
          "Un evento que no se desarrolla más, como el fallo de un componente (IEC 61025).",
          "Un evento che non viene sviluppato oltre, come il guasto di un componente (IEC 61025).",
          "Un événement qui n'est pas développé davantage, comme la défaillance d'un composant (CEI 61025)."),
        kw("Basisereignis, Grundereignis, Ausfall, Kreis, Fehlerbaum", "basic event, primary event, failure, circle, fault tree",
           "evento básico, fallo, círculo", "evento base, guasto, cerchio", "événement de base, défaillance, cercle"),
        "Basisereignis (SH-037): ein Kreis (IEC 61025), der Text darunter.",
        T("Basisereignis", "Basic event", "Evento básico", "Evento base", "Événement de base"),
        [[ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")]], (14, 14, 0.55, 0.55)))
    ms.append(event(
        "event", "Event",
        T("Ereignis", "Event", "Evento", "Evento", "Événement"),
        T("Ein Ereignis, das ein Gatter aus anderen zusammensetzt; oben das Hauptereignis (IEC 61025).",
          "An event that a gate builds from others; the top event at the top (IEC 61025).",
          "Un evento que una puerta compone a partir de otros; arriba el evento principal (IEC 61025).",
          "Un evento che una porta compone da altri; in cima l'evento principale (IEC 61025).",
          "Un événement qu'une porte construit à partir d'autres ; en haut l'événement de tête (CEI 61025)."),
        kw("Ereignis, Hauptereignis, Top-Ereignis, Rechteck, Fehlerbaum", "event, top event, intermediate event, rectangle, fault tree",
           "evento, evento principal, rectángulo", "evento, evento principale, rettangolo", "événement, événement de tête, rectangle"),
        "Ereignis (SH-037): ein Rechteck mit der Beschreibung darin (IEC 61025); oben klebt es am Gatter darüber,\n"
        "unten an dem darunter.",
        T("Ereignis", "Event", "Evento", "Evento", "Événement"),
        [BOX], (36, 18, 1.5, 0.75), below=False, prob=False,
        conn=[("Width*0.5", "Height", 0, -1), ("Width*0.5", "0", 0, 1), ("Width", "Height*0.5", -1, 0), ("0", "Height*0.5", 1, 0)]))
    ms.append(event(
        "undeveloped_event", "Undeveloped event",
        T("Nicht entwickeltes Ereignis", "Undeveloped event", "Evento no desarrollado", "Evento non sviluppato", "Événement non développé"),
        T("Ein Ereignis, das mangels Bedeutung oder Wissen nicht weiter untersucht wird (IEC 61025).",
          "An event not examined further for lack of importance or information (IEC 61025).",
          "Un evento que no se analiza más por falta de importancia o de información (IEC 61025).",
          "Un evento non approfondito per mancanza di importanza o di informazioni (IEC 61025).",
          "Un événement non approfondi faute d'importance ou d'informations (CEI 61025)."),
        kw("nicht entwickelt, sekundär, Raute, Fehlerbaum", "undeveloped, secondary, diamond, fault tree",
           "no desarrollado, secundario, rombo", "non sviluppato, secondario, rombo", "non développé, secondaire, losange"),
        "Nicht entwickeltes Ereignis (SH-037, in Visio „Sekundäres Ereignis“): eine Raute (IEC 61025), der Text darunter.",
        T("Nicht entwickelt", "Undeveloped", "No desarrollado", "Non sviluppato", "Non développé"),
        [fpoly([(0.5, 0), (1, 0.5), (0.5, 1), (0, 0.5)])], (18, 12, 0.72, 0.48)))
    ms.append(gate("inhibit_gate", "Inhibit gate",
                   T("Sperrgatter", "Inhibit gate", "Puerta de inhibición", "Porta di inibizione", "Porte d'inhibition"),
                   T("Das Ereignis darüber tritt ein, wenn das Eingangsereignis eintritt und die Bedingung rechts erfüllt ist (IEC 61025).",
                     "The event above occurs when the input event occurs and the condition on the right holds (IEC 61025).",
                     "El evento superior ocurre cuando ocurre el evento de entrada y se cumple la condición de la derecha (IEC 61025).",
                     "L'evento superiore si verifica quando si verifica l'evento di ingresso ed è soddisfatta la condizione a destra (IEC 61025).",
                     "L'événement supérieur survient lorsque l'événement d'entrée survient et que la condition à droite est remplie (CEI 61025)."),
                   kw("Sperrgatter, Bedingung, Sechseck, Fehlerbaum", "inhibit gate, condition, hexagon, fault tree",
                      "inhibición, condición, hexágono", "inibizione, condizione, esagono", "inhibition, condition, hexagone"),
                   "Sperrgatter (SH-037): ein Sechseck mit Spitzen oben und unten (IEC 61025); die Bedingung (Bedingtes Ereignis)\n"
                   "klebt am Verbindungspunkt rechts.",
                   [HEXAGON], size=(14, 16, 0.56, 0.64), extra_conn=[("Width", "Height*0.5", -1, 0)], label_left=True))
    pr_bar = bp.poly([("Width*0.08", "Height*0.16"), ("Width*0.92", "Height*0.16"), ("Width*0.92", "Height*0.16+0.8 mm"),
                      ("Width*0.08", "Height*0.16+0.8 mm")])
    ms.append(gate("priority_and_gate", "Priority AND gate",
                   T("Prioritäts-UND-Gatter", "Priority AND gate", "Puerta Y con prioridad", "Porta AND con priorità", "Porte ET prioritaire"),
                   T("Wie UND, aber die Eingangsereignisse müssen in der Reihenfolge von links nach rechts eintreten.",
                     "Like AND, but the input events must occur in order from left to right.",
                     "Como Y, pero los eventos de entrada deben ocurrir en orden de izquierda a derecha.",
                     "Come AND, ma gli eventi di ingresso devono verificarsi in ordine da sinistra a destra.",
                     "Comme ET, mais les événements d'entrée doivent survenir dans l'ordre de gauche à droite."),
                   kw("Priorität, UND, Reihenfolge, Gatter, Fehlerbaum", "priority, AND, sequence, gate, fault tree",
                      "prioridad, Y, secuencia, puerta", "priorità, AND, sequenza, porta", "priorité, ET, séquence, porte"),
                   "Prioritäts-UND-Gatter (SH-037): das UND-Gatter mit einem Balken über der Grundlinie (Teil Ink).",
                   [AND], ink=[pr_bar]))
    # exclusive OR: the shield raised, a second base below it as a narrow band
    xor_band = [moveto("0", "0"), arcto("Width", "0", "-Height*0.155"), lineto("Width", "0.9 mm"),
                arcto("0", "0.9 mm", "Height*0.155"), lineto("0", "0")]
    ms.append(gate("xor_gate", "Exclusive OR gate",
                   T("Exklusiv-ODER-Gatter", "Exclusive OR gate", "Puerta O exclusiva", "Porta OR esclusivo", "Porte OU exclusif"),
                   T("Das Ereignis darüber tritt ein, wenn genau eines der Eingangsereignisse eintritt.",
                     "The event above occurs when exactly one of the input events occurs.",
                     "El evento superior ocurre cuando ocurre exactamente uno de los eventos de entrada.",
                     "L'evento superiore si verifica quando si verifica esattamente uno degli eventi di ingresso.",
                     "L'événement supérieur survient lorsqu'exactement un des événements d'entrée survient."),
                   kw("exklusiv, ODER, XOR, genau eines, Gatter", "exclusive, OR, XOR, exactly one, gate",
                      "exclusiva, O, XOR, exactamente uno", "esclusivo, OR, XOR, esattamente uno", "exclusif, OU, XOR, exactement un"),
                   "Exklusiv-ODER-Gatter (SH-037): das ODER-Schild mit einer zweiten Grundlinie darunter (ein schmales Band,\n"
                   "damit es in Designs ohne Shape-Linien bleibt); als Rechteck mit =1.",
                   [shield("Height*0.14"), xor_band], form=True, qualifier="=1", bottom="Height*0.155"))
    vote = Part("Ratio", text=k_rows)
    vote.cells([("HideText", "Sheet.1!User.Form=1"), ("TxtPinX", "Width*0.5"), ("TxtPinY", "Height*0.42"), ("TxtWidth", "Width"),
                ("TxtHeight", "Height*0.36"), ("TxtLocPinX", "TxtWidth*0.5"), ("TxtLocPinY", "TxtHeight*0.5")])
    vote.raw("[Character]\nRow  Size = 7 pt")
    vote.fields([{"value": "Sheet.1!User.K", "format": '"0"', "type": 2}, {"value": "Sheet.1!User.N", "format": '"0"', "type": 2}])
    vg = gate("voting_gate", "Voting gate",
              T("k-aus-n-Gatter", "Voting gate", "Puerta k de n", "Porta k su n", "Porte k parmi n"),
              T("Das Ereignis darüber tritt ein, wenn mindestens k von n Eingangsereignissen eintreten; k und n stehen in den Shape-Daten.",
                "The event above occurs when at least k of n input events occur; k and n are in the shape data.",
                "El evento superior ocurre cuando ocurren al menos k de n eventos de entrada; k y n están en los datos de la forma.",
                "L'evento superiore si verifica quando si verificano almeno k di n eventi di ingresso; k e n sono nei dati della forma.",
                "L'événement supérieur survient lorsqu'au moins k des n événements d'entrée surviennent ; k et n sont dans les données."),
              kw("k aus n, Mehrheit, Schwellwert, Votierung, Gatter", "k out of n, voting, majority, threshold, gate",
                 "k de n, votación, umbral, puerta", "k su n, votazione, soglia, porta", "k parmi n, vote, seuil, porte"),
              "k-aus-n-Gatter (SH-037, in Visio „Schwellwertgatter“): das ODER-Schild mit k/n darin (Teil Ratio, Felder aus den\n"
              "Shape-Daten); als Rechteck mit ≥k.",
              [OR], form=True, qualifier="≥{fld 0}", parts=[vote], bottom="Height*0.18")
    vg.prop(name="K", type=2, format='"0"', value="2",
            label=T("k (mindestens)", "k (at least)", "k (al menos)", "k (almeno)", "k (au moins)"),
            prompt=T("Wie viele Eingangsereignisse mindestens eintreten müssen", "How many input events must occur at least",
                     "Cuántos eventos de entrada deben ocurrir como mínimo", "Quanti eventi di ingresso devono verificarsi almeno",
                     "Combien d'événements d'entrée doivent survenir au moins"))
    vg.prop(name="N", type=2, format='"0"', value="3",
            label=T("n (Eingänge)", "n (inputs)", "n (entradas)", "n (ingressi)", "n (entrées)"),
            prompt=T("Anzahl der Eingangsereignisse", "Number of input events", "Número de eventos de entrada",
                     "Numero di eventi di ingresso", "Nombre d'événements d'entrée"))
    vg.u("K", "MAX(1,ROUND(Prop.K,0))").u("N", "MAX(User.K,ROUND(Prop.N,0))")
    ms.append(vg)
    ms.append(event(
        "house_event", "House event",
        T("Hausereignis", "House event", "Evento casa", "Evento casa", "Événement maison"),
        T("Ein Ereignis, das im Betrieb normalerweise eintritt oder bewusst gesetzt wird (IEC 61025).",
          "An event that normally occurs in operation or is set on purpose (IEC 61025).",
          "Un evento que ocurre normalmente en funcionamiento o se fija a propósito (IEC 61025).",
          "Un evento che si verifica normalmente in esercizio o viene impostato di proposito (IEC 61025).",
          "Un événement qui survient normalement en service ou qui est fixé volontairement (CEI 61025)."),
        kw("Hausereignis, normal, Schalter, Fehlerbaum", "house event, normal, switch, fault tree", "evento casa, normal",
           "evento casa, normale", "événement maison, normal"),
        "Hausereignis (SH-037): ein Haus aus Fünfeck (IEC 61025), der Text darunter.",
        T("Hausereignis", "House event", "Evento casa", "Evento casa", "Événement maison"),
        [fpoly([(0, 0), (1, 0), (1, 0.62), (0.5, 1), (0, 0.62)])], (14, 14, 0.55, 0.55)))
    ms.append(event(
        "conditional_event", "Conditional event",
        T("Bedingtes Ereignis", "Conditional event", "Evento condicional", "Evento condizionale", "Événement conditionnel"),
        T("Die Bedingung eines Sperrgatters oder eines Prioritäts-UND-Gatters (IEC 61025).",
          "The condition of an inhibit gate or a priority AND gate (IEC 61025).",
          "La condición de una puerta de inhibición o de una puerta Y con prioridad (IEC 61025).",
          "La condizione di una porta di inibizione o di una porta AND con priorità (IEC 61025).",
          "La condition d'une porte d'inhibition ou d'une porte ET prioritaire (CEI 61025)."),
        kw("Bedingung, bedingt, Ellipse, Sperrgatter", "condition, conditional, oval, inhibit", "condición, elipse",
           "condizione, ellisse", "condition, ellipse"),
        "Bedingtes Ereignis (SH-037): ein Oval mit der Bedingung darin (IEC 61025).",
        T("Bedingung", "Condition", "Condición", "Condizione", "Condition"),
        [[ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")]], (28, 14, 1.1, 0.55), below=False,
        conn=[("Width*0.5", "Height", 0, -1), ("Width*0.5", "0", 0, 1), ("Width", "Height*0.5", -1, 0), ("0", "Height*0.5", 1, 0)]))
    ms.append(event(
        "transfer_in", "Transfer in",
        T("Übertrag (Eingang)", "Transfer in", "Transferencia (entrada)", "Trasferimento (ingresso)", "Transfert (entrée)"),
        T("Hier geht der Baum an einer anderen Stelle weiter; die Nummer nennt den Übertrag (IEC 61025).",
          "The tree continues elsewhere here; the number names the transfer (IEC 61025).",
          "Aquí el árbol continúa en otro lugar; el número nombra la transferencia (IEC 61025).",
          "Qui l'albero prosegue altrove; il numero indica il trasferimento (IEC 61025).",
          "Ici l'arbre se poursuit ailleurs ; le numéro désigne le transfert (CEI 61025)."),
        kw("Übertrag, Transfer, Verweis, Dreieck, Teilbaum", "transfer, reference, triangle, subtree", "transferencia, triángulo, subárbol",
           "trasferimento, triangolo, sottoalbero", "transfert, triangle, sous-arbre"),
        "Übertrag, Eingang (SH-037): ein Dreieck, an der Spitze klebt es am Gatter darüber (IEC 61025).",
        T("T1", "T1", "T1", "T1", "T1"),
        [fpoly([(0, 0), (1, 0), (0.5, 1)])], (14, 12, 0.55, 0.48), prob=False, cats="FaultTree;Transfer"))
    ms.append(event(
        "transfer_out", "Transfer out",
        T("Übertrag (Ausgang)", "Transfer out", "Transferencia (salida)", "Trasferimento (uscita)", "Transfert (sortie)"),
        T("Dieser Teilbaum wird an anderer Stelle verwendet; die Linie rechts klebt am Ereignis oder Gatter.",
          "This subtree is used elsewhere; the line on the right glues to the event or gate.",
          "Este subárbol se usa en otro lugar; la línea de la derecha se pega al evento o puerta.",
          "Questo sottoalbero è usato altrove; la linea a destra si incolla all'evento o alla porta.",
          "Ce sous-arbre est utilisé ailleurs ; la ligne de droite se colle à l'événement ou à la porte."),
        kw("Übertrag, Transfer, Ausgang, Dreieck, Teilbaum", "transfer, out, triangle, subtree", "transferencia, salida, triángulo",
           "trasferimento, uscita, triangolo", "transfert, sortie, triangle"),
        "Übertrag, Ausgang (SH-037): ein Dreieck mit einer Linie von der rechten Flanke (IEC 61025); die Linie ist ein\n"
        "schmaler Streifen (Teil Ink), ihr Ende der Verbindungspunkt.",
        T("T1", "T1", "T1", "T1", "T1"),
        [fpoly([(0, 0), (0.7, 0), (0.35, 1)])], (20, 12, 0.8, 0.48), prob=False, cats="FaultTree;Transfer",
        line_rows=bp.poly([("Width*0.525", "Height*0.5-0.45 mm"), ("Width", "Height*0.5-0.45 mm"), ("Width", "Height*0.5+0.45 mm"),
                           ("Width*0.525", "Height*0.5+0.45 mm")]),
        conn=[("Width", "Height*0.5", -1, 0), ("Width*0.35", "Height", 0, -1)]))
    ms[-1].cell("TxtPinX", "Width*0.35")
    ms.append(bp.link("link", "Fault tree link",
                      T("Verbindung", "Link", "Enlace", "Collegamento", "Liaison"),
                      T("Verbindet ein Gatter mit seinen Eingangsereignissen; die Enden kleben an den Verbindungspunkten.",
                        "Joins a gate to its input events; the ends glue to the connection points.",
                        "Une una puerta con sus eventos de entrada; los extremos se pegan a los puntos de conexión.",
                        "Collega una porta ai suoi eventi di ingresso; le estremità si incollano ai punti di connessione.",
                        "Relie une porte à ses événements d'entrée ; les extrémités se collent aux points de connexion."),
                      kw("Verbindung, Linie, Verbinder, Fehlerbaum", "link, line, connector, fault tree", "enlace, línea, conector",
                         "collegamento, linea, connettore", "liaison, ligne, connecteur"),
                      "Verbindung (SH-037): ein dynamischer Verbinder ohne Spitzen; die Vorlage verlegt ihn als Baum von oben nach unten."))
    return ms


ORDER = ["and_gate", "or_gate", "basic_event", "event", "undeveloped_event", "inhibit_gate", "priority_and_gate", "xor_gate",
         "voting_gate", "house_event", "conditional_event", "transfer_in", "transfer_out", "link"]

HEAD = dict(stencil="Fault Tree Analysis Shapes", file=FOLDER, category="business", quick=6,
            name=T("Fehlerbaum-Shapes", "Fault tree analysis shapes", "Formas de análisis de árbol de fallos",
                   "Forme per l'analisi dell'albero dei guasti", "Formes d'analyse par arbre de défaillance"),
            comment="Fehlerbaum-Shapes (SH-037, JD36): Ereignisse und Gatter der Fehlerbaumanalyse nach IEC 61025 (Normform, F2);\n"
                    "UND, ODER, Exklusiv-ODER und k-aus-n auch als Rechteck nach IEC 60617-12 (Kontextmenü Form).")


def main():
    by = {m.file: m for m in masters()}
    missing = [f for f in ORDER if f not in by] + [f for f in by if f not in ORDER]
    if missing:
        raise SystemExit(f"make_fault_tree.py: ORDER und Master passen nicht: {missing}")
    bp.write(FOLDER, GEN, HEAD, [by[f] for f in ORDER])


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
# nt_sdl.py -- (JD43) the masters of the SDL stencil (SH-020, stencils/sdl), written by
# make_notations.py.  SDL after ITU-T Z.100 (graphical representation), drawn anew (F2): flow
# symbols 2:1 (30 x 15 mm, US 1.25 x 0.625 in), connected by flow lines without arrowheads from the
# bottom of one symbol to the top of the next.
#
# - start: a stadium; state and nextstate: a box whose sides are shallow outward arcs; stop: a cross
# - input: the box with a V notch in its right side; output: the box with a point on its right side;
#   both also mirrored (notch, point on the left), as Z.100 allows; priority input: the input with a
#   second notch inside (an interpretation, no sure source)
# - save: a parallelogram; task: a box; decision: a flat diamond (2:1), the answers in parentheses on
#   the flow lines; transition option: an isosceles triangle, apex up (after SDL-RT, an
#   interpretation); procedure call: double vertical sides; create request: double horizontal sides;
#   procedure start: the stadium with a vertical line where each semicircle begins; return: a circle
#   with a cross; connector (in and out): a circle
# - continuous signal and enabling condition: the same form, two outward angles < > without top and
#   bottom edge; the continuous signal hangs below a state (instead of an input), the enabling
#   condition follows an input
# - text symbol: a sheet with the upper right corner folded; comment: an open bracket joined to its
#   symbol by a dashed line; text extension: the same bracket with a solid line
# - structure: block (a box), process reference (a box with 45° chamfers at every corner), channel (a
#   line with a filled arrowhead per direction at its ends; delaying channels with the heads in the
#   middle of the line cannot be drawn with line ends and are left out), the diagram frame (a
#   container with the heading at the top left inside)
# - ISO 5807 forms that SDL sheets use as well: copies (same NameU) of the flowchart and audit masters
# Inner lines are Ink (nt_common.inked): the norm look in NetLab, visible in Kontrast.

import nt_common as c
from nt_common import BM, Part, T, kw, q, n, W, H, arcto, ellipse, lineto, moveto
import bp_common as bp

FOLDER = "sdl"
FLOW = (30, 15, 1.25, 0.625)
CATS = "SDL;Flowchart"


def stadium():
    r = "MIN(Height*0.5,Width*0.5)"
    return [moveto(r, "0"), lineto(f"Width-{r}", "0"), arcto(f"Width-{r}", "Height", r), lineto(r, "Height"), arcto(r, "0", r)]


def kws(*extra):
    """the keywords of an SDL symbol: its own words, then SDL and Z.100"""
    de, en, es, it, fr = extra
    return kw(de + ", SDL, Z.100", en + ", SDL, Z.100", es + ", SDL, Z.100", it + ", SDL, Z.100", fr + ", SDL, Z.100")


SIGNAL = T("Signal", "Signal", "Señal", "Segnale", "Signal")


def notch(d="User.D", mirrored=False):
    """the input symbol: the box with a V notch of depth d in its right side (mirrored: the left)"""
    if mirrored:
        return [moveto("0", "0"), lineto("Width", "0"), lineto("Width", "Height"), lineto("0", "Height"), lineto(d, "Height*0.5"),
                lineto("0", "0")]
    return [moveto("0", "0"), lineto("Width", "0"), lineto(f"Width-{d}", "Height*0.5"), lineto("Width", "Height"), lineto("0", "Height"),
            lineto("0", "0")]


def chevrons(file, nameu, names, prompts, keys, comment, cat):
    """continuous signal and enabling condition: the two outward angles < > (Ink) without top and bottom
    edge; Body fills the hexagon between them without a line, so the text stays on a surface in every design"""
    d = "Sheet.1!User.D"
    hexagon = [moveto(d, "0"), lineto(f"Width-{d}", "0"), lineto("Width", "Height*0.5"), lineto(f"Width-{d}", "Height"), lineto(d, "Height"),
               lineto("0", "Height*0.5"), lineto(d, "0")]
    angles = [moveto(d, "Height"), lineto("0", "Height*0.5"), lineto(d, "0"), moveto(f"Width-{d}", "Height"), lineto("Width", "Height*0.5"),
              lineto(f"Width-{d}", "0")]
    return c.inked(file, nameu, names, prompts, keys, comment, T("Bedingung", "Condition", "Condición", "Condizione", "Condition"),
                   [c.sec(hexagon, noline=True)], [c.sec(angles, nofill=True)], size=FLOW, txt=(0.08, 0, 0.92, 1),
                   user=[("D", "MIN(Height*0.4,Width*0.25)", None, "wie weit die Winkel nach außen reichen")],
                   conn=[("Width*0.5", "0", 0, 1), ("Width", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("0", "Height*0.5", 1, 0)],
                   cats=CATS + ";" + cat)


def bracket(file, nameu, names, prompts, keys, comment, text, pattern, cat):
    """comment and text extension: the bracket on the shape, the line to the symbol a part (its own line
    pattern: 2 dashed, 1 solid) from the middle of the bracket to the control handle Tip"""
    cm = BM(file, nameu, names, prompts, keys, comment=comment, text=text, style="Connector")
    bp.box(cm, 30, 12, 1.25, 0.5)
    for k2, v in c.CONN_LINES:
        cm.cell(k2, v)
    cm.cells(ObjType="4", VerticalAlign="1", TxtWidth="Width-2 mm", TxtHeight="Height", TxtPinX="Width*0.5+1 mm", TxtPinY="Height*0.5",
             TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5")
    cm.raw("[Paragraph]\nRow  HorzAlign = 0")
    cm.u("msvShapeCategories", q(CATS + ";" + cat))
    cm.geom([moveto("2 mm", "0"), lineto("0", "0"), lineto("0", "Height"), lineto("2 mm", "Height")], nofill=True, comment="die Klammer")
    cm.controls([dict(name="Tip", x=("-10 mm", "-0.4 in"), y="Height*0.5",
                      tip=T("Auf das Symbol ziehen", "Drag onto the symbol", "Arrastrar sobre el símbolo", "Trascina sul simbolo",
                            "Faire glisser sur le symbole"))])
    link = Part("Link", style="Connector")
    link.cells([(k2, v) for k2, v in c.CONN_LINES] + [("LinePattern", str(pattern)), ("BeginArrow", "0"), ("EndArrow", "0")])
    link.geom([moveto("0", "Sheet.1!Height*0.5"), lineto("Sheet.1!Controls.Tip", "Sheet.1!Controls.Tip.Y")], nofill=True)
    cm.add(link)
    cm.conn([])
    return cm


def masters():
    ms = []
    ms.append(c.sym(
        "start", "SDL start",
        T("Start", "Start", "Inicio", "Avvio", "Départ"),
        T("Der Anfang des Prozesses: der erste Übergang beginnt hier.", "The start of the process: the first transition begins here.",
          "El inicio del proceso: aquí empieza la primera transición.", "L'avvio del processo: qui inizia la prima transizione.",
          "Le départ du processus : la première transition commence ici."),
        kws("Start, Anfang, Beginn", "start, begin", "inicio, comienzo", "avvio, inizio", "départ, début"),
        "Start (SH-020, Z.100): ein Stadion (Halbkreise links und rechts), ohne Text.",
        None, [stadium()], size=(24, 12, 1.0, 0.5), cats=CATS + ";Terminator"))
    ms.append(c.sym(
        "state", "SDL state",
        T("Zustand", "State", "Estado", "Stato", "État"),
        T("Ein Zustand, in dem der Prozess auf ein Signal wartet; am Ende eines Übergangs der Folgezustand.",
          "A state in which the process waits for a signal; at the end of a transition the next state.",
          "Un estado en el que el proceso espera una señal; al final de una transición, el estado siguiente.",
          "Uno stato in cui il processo attende un segnale; alla fine di una transizione lo stato successivo.",
          "Un état dans lequel le processus attend un signal ; à la fin d'une transition, l'état suivant."),
        kws("Zustand, Folgezustand, warten", "state, nextstate, wait", "estado, estado siguiente, espera", "stato, stato successivo, attesa",
            "état, état suivant, attente"),
        "Zustand (SH-020, Z.100): ein Kasten, dessen Seiten flache Bögen nach außen sind (Tiefe User.A).",
        T("Zustand", "State", "Estado", "Stato", "État"),
        [[moveto("User.A", "0"), lineto("Width-User.A", "0"), arcto("Width-User.A", "Height", "User.A"), lineto("User.A", "Height"),
          arcto("User.A", "0", "User.A")]],
        size=FLOW, txt=(0.08, 0, 0.92, 1), user=[("A", "MIN(Height*0.15,Width*0.1)", None, "wie weit die flachen Bögen der Seiten ausschlagen")],
        cats=CATS + ";State"))
    ms.append(c.sym(
        "input", "SDL input",
        T("Eingang", "Input", "Entrada", "Ingresso", "Entrée"),
        T("Ein Signal, das der Prozess im Zustand darüber annimmt; der Übergang folgt darunter.",
          "A signal the process consumes in the state above; the transition follows below.",
          "Una señal que el proceso consume en el estado superior; la transición sigue debajo.",
          "Un segnale che il processo consuma nello stato sopra; la transizione segue sotto.",
          "Un signal que le processus consomme dans l'état au-dessus ; la transition suit en dessous."),
        kws("Eingang, Signal, empfangen, Nachricht", "input, signal, receive, message", "entrada, señal, recibir, mensaje",
            "ingresso, segnale, ricevere, messaggio", "entrée, signal, recevoir, message"),
        "Eingang (SH-020, Z.100): der Kasten mit einer V-Kerbe in der rechten Seite (Tiefe User.D, Spitze auf halber Höhe).",
        T("Signal", "Signal", "Señal", "Segnale", "Signal"),
        [[moveto("0", "0"), lineto("Width", "0"), lineto("Width-User.D", "Height*0.5"), lineto("Width", "Height"), lineto("0", "Height"),
          lineto("0", "0")]],
        size=FLOW, txt=(0.03, 0, 0.8, 1), user=[("D", "MIN(Height*0.5,Width*0.3)", None, "die Tiefe der Kerbe")],
        conn=[("Width*0.5", "0", 0, 1), ("Width-User.D", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("0", "Height*0.5", 1, 0)],
        cats=CATS + ";Input"))
    ms.append(c.sym(
        "output", "SDL output",
        T("Ausgang", "Output", "Salida", "Uscita", "Sortie"),
        T("Ein Signal, das der Prozess sendet.", "A signal the process sends.", "Una señal que envía el proceso.",
          "Un segnale che il processo invia.", "Un signal que le processus envoie."),
        kws("Ausgang, Signal, senden, Nachricht", "output, signal, send, message", "salida, señal, enviar, mensaje",
            "uscita, segnale, inviare, messaggio", "sortie, signal, envoyer, message"),
        "Ausgang (SH-020, Z.100): der Kasten mit einer Spitze an der rechten Seite (Tiefe User.D).",
        T("Signal", "Signal", "Señal", "Segnale", "Signal"),
        [[moveto("0", "0"), lineto("Width-User.D", "0"), lineto("Width", "Height*0.5"), lineto("Width-User.D", "Height"), lineto("0", "Height"),
          lineto("0", "0")]],
        size=FLOW, txt=(0.03, 0, 0.8, 1), user=[("D", "MIN(Height*0.5,Width*0.3)", None, "die Tiefe der Spitze")],
        cats=CATS + ";Output"))
    ms.append(c.sym(
        "save", "SDL save",
        T("Sichern", "Save", "Guardar", "Salvataggio", "Sauvegarde"),
        T("Signale, die im Zustand darüber nicht verarbeitet, sondern für später aufbewahrt werden.",
          "Signals that are not handled in the state above but kept for later.",
          "Señales que no se tratan en el estado superior sino que se guardan para después.",
          "Segnali che non vengono trattati nello stato sopra ma conservati per dopo.",
          "Signaux qui ne sont pas traités dans l'état au-dessus mais gardés pour plus tard."),
        kws("Sichern, aufbewahren, Signal, Parallelogramm", "save, keep, signal, parallelogram", "guardar, señal, paralelogramo",
            "salvataggio, segnale, parallelogramma", "sauvegarde, signal, parallélogramme"),
        "Sichern (SH-020, Z.100 „save“; Visio: Speichern): ein Parallelogramm, die obere Kante nach rechts versetzt.",
        T("Signal", "Signal", "Señal", "Segnale", "Signal"),
        [[moveto("0", "0"), lineto("Width-User.S", "0"), lineto("Width", "Height"), lineto("User.S", "Height"), lineto("0", "0")]],
        size=FLOW, txt=(0.12, 0, 0.88, 1), user=[("S", "MIN(Height*0.5,Width*0.25)", None, "der Versatz der oberen Kante")],
        conn=[("Width*0.5", "0", 0, 1), ("Width-User.S*0.5", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("User.S*0.5", "Height*0.5", 1, 0)],
        cats=CATS + ";Save"))
    ms.append(c.sym(
        "task", "SDL task",
        T("Task", "Task", "Tarea", "Compito", "Tâche"),
        T("Eine Handlung im Übergang: Zuweisungen, Timer setzen und zurücksetzen, informeller Text.",
          "An action in the transition: assignments, setting and resetting timers, informal text.",
          "Una acción en la transición: asignaciones, poner y reiniciar temporizadores, texto informal.",
          "Un'azione nella transizione: assegnazioni, impostare e azzerare timer, testo informale.",
          "Une action dans la transition : affectations, armer et désarmer des temporisateurs, texte informel."),
        kws("Task, Aufgabe, Zuweisung, Handlung, Timer", "task, assignment, action, timer", "tarea, asignación, acción, temporizador",
            "compito, assegnazione, azione, timer", "tâche, affectation, action, temporisateur"),
        "Task (SH-020, Z.100): ein Kasten.",
        None, [c.RECT], size=FLOW, cats=CATS + ";Task"))
    ms.append(c.sym(
        "decision", "SDL decision",
        T("Entscheidung", "Decision", "Decisión", "Decisione", "Décision"),
        T("Eine Verzweigung nach einer Frage; die Antworten stehen in Klammern an den Flusslinien, etwa (true).",
          "A branch on a question; the answers stand in parentheses on the flow lines, e.g. (true).",
          "Una bifurcación según una pregunta; las respuestas van entre paréntesis en las líneas de flujo, p. ej. (true).",
          "Una diramazione secondo una domanda; le risposte stanno tra parentesi sulle linee di flusso, ad es. (true).",
          "Un branchement selon une question ; les réponses figurent entre parenthèses sur les lignes de flux, p. ex. (true)."),
        kws("Entscheidung, Frage, Verzweigung, Raute", "decision, question, branch, diamond", "decisión, pregunta, bifurcación, rombo",
            "decisione, domanda, diramazione, rombo", "décision, question, branchement, losange"),
        "Entscheidung (SH-020, Z.100): eine flache Raute (2:1), Ausgänge an der linken, rechten und unteren Ecke.",
        None, [c.DIAMOND], size=FLOW, txt=(0.2, 0.2, 0.8, 0.8), conn=c.DIAMOND_CONN, cats=CATS + ";Decision"))

    inner_v = [moveto("Width*0.1", "0"), lineto("Width*0.1", "Height"), moveto("Width*0.9", "0"), lineto("Width*0.9", "Height")]
    ms.append(c.inked(
        "procedure_call", "Procedure call",
        T("Prozeduraufruf", "Procedure call", "Llamada a procedimiento", "Chiamata di procedura", "Appel de procédure"),
        T("Der Aufruf einer Prozedur mit ihren Parametern.", "The call of a procedure with its parameters.",
          "La llamada a un procedimiento con sus parámetros.", "La chiamata di una procedura con i suoi parametri.",
          "L'appel d'une procédure avec ses paramètres."),
        kws("Prozedur, Aufruf, Unterprogramm", "procedure, call, subroutine", "procedimiento, llamada, subrutina",
            "procedura, chiamata, sottoprogramma", "procédure, appel, sous-programme"),
        "Prozeduraufruf (SH-020, Z.100): der Kasten mit doppelten senkrechten Seiten (Innenlinien bei einem Zehntel, Ink).",
        None, [c.RECT], [c.sec(inner_v, nofill=True)], size=FLOW, txt=(0.1, 0, 0.9, 1), cats=CATS + ";Procedure"))
    inner_h = [moveto("0", "Height*0.15"), lineto("Width", "Height*0.15"), moveto("0", "Height*0.85"), lineto("Width", "Height*0.85")]
    ms.append(c.inked(
        "create_request", "Create request",
        T("Erzeugen", "Create request", "Petición de creación", "Richiesta di creazione", "Demande de création"),
        T("Erzeugt eine neue Instanz eines Prozesses.", "Creates a new instance of a process.", "Crea una nueva instancia de un proceso.",
          "Crea una nuova istanza di un processo.", "Crée une nouvelle instance d'un processus."),
        kws("Erzeugen, Instanz, Prozess, anlegen", "create, instance, process, spawn", "crear, instancia, proceso",
            "creare, istanza, processo", "créer, instance, processus"),
        "Erzeugen (SH-020, Z.100 „create request“; Visio: Anfrage erstellen): der Kasten mit doppelten waagrechten Seiten\n"
        "(Innenlinien bei 15 % der Höhe, Ink).",
        None, [c.RECT], [c.sec(inner_h, nofill=True)], size=FLOW, txt=(0, 0.15, 1, 0.85), cats=CATS + ";Create"))
    r = "MIN(Height*0.5,Width*0.5)"
    ms.append(c.inked(
        "procedure_start", "Procedure start",
        T("Prozedurstart", "Procedure start", "Inicio de procedimiento", "Avvio di procedura", "Départ de procédure"),
        T("Der Anfang einer Prozedur.", "The start of a procedure.", "El inicio de un procedimiento.", "L'avvio di una procedura.",
          "Le départ d'une procédure."),
        kws("Prozedur, Start, Anfang", "procedure, start, begin", "procedimiento, inicio", "procedura, avvio", "procédure, départ"),
        "Prozedurstart (SH-020, Z.100): das Stadion des Starts mit je einer senkrechten Linie, wo die Halbkreise beginnen (Ink).",
        None, [stadium()], [c.sec([moveto(r, "0"), lineto(r, "Height"), moveto(f"Width-{r}", "0"), lineto(f"Width-{r}", "Height")], nofill=True)],
        size=(24, 12, 1.0, 0.5), cats=CATS + ";Terminator"))

    circle = [ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")]
    k = 0.3536  # cos 45 * 0.5: the cross reaches the circle
    cross = [moveto(f"Width*{n(0.5 - k)}", f"Height*{n(0.5 - k)}"), lineto(f"Width*{n(0.5 + k)}", f"Height*{n(0.5 + k)}"),
             moveto(f"Width*{n(0.5 - k)}", f"Height*{n(0.5 + k)}"), lineto(f"Width*{n(0.5 + k)}", f"Height*{n(0.5 - k)}")]
    rt = c.inked(
        "return", "Return",
        T("Rückkehr", "Return", "Retorno", "Ritorno", "Retour"),
        T("Das Ende einer Prozedur: der Ablauf kehrt zum Aufrufer zurück.", "The end of a procedure: the flow returns to the caller.",
          "El final de un procedimiento: el flujo vuelve al llamador.", "La fine di una procedura: il flusso torna al chiamante.",
          "La fin d'une procédure : le flux revient à l'appelant."),
        kws("Rückkehr, Ende, Prozedur, Kreis, Kreuz", "return, end, procedure, circle, cross", "retorno, fin, procedimiento, círculo",
            "ritorno, fine, procedura, cerchio", "retour, fin, procédure, cercle"),
        "Rückkehr (SH-020, Z.100 „return“; Visio: Zurück): ein Kreis mit einem Schrägkreuz bis an den Rand (Ink).",
        None, [circle], [c.sec(cross, nofill=True)], size=(10, 10, 0.4, 0.4), cats=CATS + ";Terminator")
    rt.cell("HideText", "TRUE")
    ms.append(rt)
    ms.append(c.sym(
        "connector", "Connector",
        T("Konnektor", "Connector", "Conector", "Connettore", "Connecteur"),
        T("Ein Sprung: der Fluss geht beim Konnektor gleichen Namens weiter (Ein- und Ausgangskonnektor).",
          "A jump: the flow continues at the connector of the same name (in- and out-connector).",
          "Un salto: el flujo continúa en el conector del mismo nombre (conector de entrada y de salida).",
          "Un salto: il flusso prosegue al connettore con lo stesso nome (connettore di ingresso e di uscita).",
          "Un saut : le flux continue au connecteur du même nom (connecteur d'entrée et de sortie)."),
        kws("Konnektor, Sprung, Marke, Kreis, Verbinder", "connector, jump, label, join, circle", "conector, salto, etiqueta, círculo",
            "connettore, salto, etichetta, cerchio", "connecteur, saut, étiquette, cercle"),
        "Konnektor (SH-020, Z.100 „in-connector“, „out-connector“): ein Kreis mit dem Namen darin.",
        T("A", "A", "A", "A", "A"), [circle], size=(10, 10, 0.4, 0.4), cats=CATS + ";Connector"))

    st = BM("stop", "Stop",
            T("Stopp", "Stop", "Parada", "Arresto", "Arrêt"),
            T("Der Prozess endet hier.", "The process ends here.", "El proceso termina aquí.", "Il processo termina qui.",
              "Le processus s'arrête ici."),
            kws("Stopp, Ende, beenden, Kreuz", "stop, end, terminate, cross", "parada, fin, terminar, aspa", "arresto, fine, terminare, croce",
                "arrêt, fin, terminer, croix"),
            comment="Stopp (SH-020, Z.100): ein Schrägkreuz am Ende der Flusslinie, reine Linien aus der Verbinder-Liste\n"
                    "in der Farbe der Flusslinien (sichtbar in jedem Design).", style="Connector")
    bp.box(st, 8, 8, 0.32, 0.32)
    for k2, v in c.CONN_LINES:
        st.cell(k2, v)
    st.cells(ObjType="1", HideText="TRUE")
    st.u("msvShapeCategories", q(CATS + ";Terminator"))
    st.geom([moveto("0", "0"), lineto("Width", "Height"), moveto("0", "Height"), lineto("Width", "0")], nofill=True)
    st.conn([("Width*0.5", "Height*0.5", 0, 0)])
    ms.append(st)

    ms.append(c.inked(
        "text", "SDL text",
        T("Text", "Text", "Texto", "Testo", "Texte"),
        T("Deklarationen des Prozesses: Variablen, Signale, Timer.", "Declarations of the process: variables, signals, timers.",
          "Declaraciones del proceso: variables, señales, temporizadores.", "Dichiarazioni del processo: variabili, segnali, timer.",
          "Déclarations du processus : variables, signaux, temporisateurs."),
        kws("Text, Deklaration, Variable, DCL", "text, declaration, variable, DCL", "texto, declaración, variable",
            "testo, dichiarazione, variabile", "texte, déclaration, variable"),
        "Text (SH-020, Z.100 „text symbol“): ein Blatt mit umgeknickter Ecke oben rechts (Knick als Ink-Linie), Text links oben.",
        None,
        [[moveto("0", "0"), lineto("Width", "0"), lineto("Width", "Height-Sheet.1!User.F"), lineto("Width-Sheet.1!User.F", "Height"),
          lineto("0", "Height"), lineto("0", "0")]],
        [c.sec([moveto("Width-Sheet.1!User.F", "Height"), lineto("Width-Sheet.1!User.F", "Height-Sheet.1!User.F"),
                lineto("Width", "Height-Sheet.1!User.F")], nofill=True)],
        size=(40, 20, 1.5, 0.75), txt=(0.03, 0.05, 0.85, 0.95), user=[("F", "MIN(4 mm,Height*0.3)", "MIN(0.16 in,Height*0.3)", "die Ecke")],
        cells=[("VerticalAlign", "0")], cats=CATS + ";Text", obj=None, split=False))
    ms[-1].raw("[Paragraph]\nRow  HorzAlign = 0")

    ms.append(bracket(
        "comment", "SDL comment",
        T("Kommentar", "Comment", "Comentario", "Commento", "Commentaire"),
        T("Ein Kommentar zu einem Symbol: die eckige Klammer am Text, die gestrichelte Linie zum Symbol (gelber Steuerpunkt).",
          "A comment on a symbol: the bracket at the text, the dashed line to the symbol (yellow control handle).",
          "Un comentario sobre un símbolo: el corchete junto al texto, la línea discontinua hasta el símbolo (controlador amarillo).",
          "Un commento su un simbolo: la parentesi quadra al testo, la linea tratteggiata al simbolo (maniglia gialla).",
          "Un commentaire sur un symbole : le crochet au texte, la ligne pointillée vers le symbole (poignée jaune)."),
        kws("Kommentar, Anmerkung, Klammer", "comment, note, bracket", "comentario, nota, corchete", "commento, nota, parentesi",
            "commentaire, note, crochet"),
        "Kommentar (SH-020, Z.100): eine offene eckige Klammer links am Text, von ihrer Mitte eine gestrichelte Linie\n"
        "zum Steuerpunkt Tip (auf das kommentierte Symbol ziehen); Linien aus der Verbinder-Liste.  Die Linie ist das\n"
        "Teil Link mit eigenem Linienmuster.",
        T("Kommentar", "Comment", "Comentario", "Commento", "Commentaire"), 2, "Comment"))
    ms.append(bracket(
        "text_extension", "Text extension",
        T("Texterweiterung", "Text extension", "Extensión de texto", "Estensione di testo", "Extension de texte"),
        T("Setzt den Text eines Symbols fort, der darin keinen Platz hat: die Klammer am Text, die durchgezogene Linie zum Symbol (gelber Steuerpunkt).",
          "Continues the text of a symbol that does not fit in it: the bracket at the text, the solid line to the symbol (yellow control handle).",
          "Continúa el texto de un símbolo que no cabe en él: el corchete junto al texto, la línea continua hasta el símbolo (controlador amarillo).",
          "Prosegue il testo di un simbolo che non vi entra: la parentesi quadra al testo, la linea continua al simbolo (maniglia gialla).",
          "Prolonge le texte d'un symbole qui n'y tient pas : le crochet au texte, la ligne continue vers le symbole (poignée jaune)."),
        kws("Texterweiterung, Fortsetzung, Klammer, Text", "text extension, continuation, bracket, text", "extensión de texto, continuación, corchete",
            "estensione di testo, continuazione, parentesi", "extension de texte, suite, crochet"),
        "Texterweiterung (SH-020, Z.100 „text extension symbol“): die Klammer des Kommentars, die Linie zum Steuerpunkt\n"
        "Tip aber durchgezogen; Linien aus der Verbinder-Liste.",
        T("Text", "Text", "Texto", "Testo", "Texte"), 1, "TextExtension"))

    fl = bp.link("flow_line", "Flow line",
                 T("Flusslinie", "Flow line", "Línea de flujo", "Linea di flusso", "Ligne de flux"),
                 T("Verbindet die Symbole eines Übergangs von oben nach unten; an einer Entscheidung steht die Antwort in Klammern daran.",
                   "Connects the symbols of a transition from top to bottom; at a decision the answer stands on it in parentheses.",
                   "Une los símbolos de una transición de arriba abajo; en una decisión lleva la respuesta entre paréntesis.",
                   "Collega i simboli di una transizione dall'alto in basso; a una decisione porta la risposta tra parentesi.",
                   "Relie les symboles d'une transition de haut en bas ; à une décision elle porte la réponse entre parenthèses."),
                 kws("Flusslinie, Verbinder, Linie, Übergang", "flow line, connector, line, transition", "línea de flujo, conector, transición",
                     "linea di flusso, connettore, transizione", "ligne de flux, connecteur, transition"),
                 "Flusslinie (SH-020, Z.100): dynamischer Verbinder mit rechten Winkeln, ohne Pfeilspitzen (die Richtung ist\n"
                 "von oben nach unten).", route=1)
    fl.u("msvShapeCategories", q("SDL;Flow"))
    ms.append(fl)
    ms += more_flow() + structure()
    ms += [bp.Copy("flowchart", "on_page_reference", "die Verbindungsstelle nach ISO 5807"),
           bp.Copy("flowchart", "off_page_reference", "der Seitenverweis"),
           bp.Copy("flowchart", "document", "das Dokument nach ISO 5807"),
           bp.Copy("audit", "multiple_documents", "mehrere Dokumente"),
           bp.Copy("audit", "divided_process", "der geteilte Vorgang"),
           bp.Copy("audit", "divided_event", "das geteilte Ereignis"),
           bp.Copy("audit", "terminator", "die Grenzstelle nach ISO 5807 (deutsch: Ende)")]
    return ms


def more_flow():
    """the flow symbols beyond the first sixteen (JD43, second round)"""
    ms = []
    ms.append(c.sym(
        "input_mirrored", "SDL input, mirrored",
        T("Eingang (gespiegelt)", "Input, mirrored", "Entrada (reflejada)", "Ingresso (speculare)", "Entrée (en miroir)"),
        T("Ein Signal, das der Prozess annimmt, mit der Kerbe links, etwa für Signale von links.",
          "A signal the process consumes, with the notch on the left, e.g. for signals from the left.",
          "Una señal que el proceso consume, con la muesca a la izquierda, p. ej. para señales desde la izquierda.",
          "Un segnale che il processo consuma, con la tacca a sinistra, ad es. per segnali da sinistra.",
          "Un signal que le processus consomme, l'encoche à gauche, p. ex. pour des signaux venant de la gauche."),
        kws("Eingang, gespiegelt, Signal, empfangen", "input, mirrored, signal, receive", "entrada, reflejada, señal, recibir",
            "ingresso, speculare, segnale, ricevere", "entrée, miroir, signal, recevoir"),
        "Eingang, gespiegelt (SH-020, Z.100 erlaubt die Spiegelung): der Kasten mit der V-Kerbe in der linken Seite\n"
        "(Tiefe User.D).  Auch in SH-022 (Kopie mit gleichem NameU).",
        SIGNAL, [notch(mirrored=True)],
        size=FLOW, txt=(0.2, 0, 0.97, 1), user=[("D", "MIN(Height*0.5,Width*0.3)", None, "die Tiefe der Kerbe")],
        conn=[("Width*0.5", "0", 0, 1), ("Width", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("User.D", "Height*0.5", 1, 0)],
        cats=CATS + ";Input"))
    ms.append(c.sym(
        "output_mirrored", "SDL output, mirrored",
        T("Ausgang (gespiegelt)", "Output, mirrored", "Salida (reflejada)", "Uscita (speculare)", "Sortie (en miroir)"),
        T("Ein Signal, das der Prozess sendet, mit der Spitze links, etwa für Signale nach links.",
          "A signal the process sends, with the point on the left, e.g. for signals to the left.",
          "Una señal que envía el proceso, con la punta a la izquierda, p. ej. para señales hacia la izquierda.",
          "Un segnale che il processo invia, con la punta a sinistra, ad es. per segnali verso sinistra.",
          "Un signal que le processus envoie, la pointe à gauche, p. ex. pour des signaux vers la gauche."),
        kws("Ausgang, gespiegelt, Signal, senden", "output, mirrored, signal, send", "salida, reflejada, señal, enviar",
            "uscita, speculare, segnale, inviare", "sortie, miroir, signal, envoyer"),
        "Ausgang, gespiegelt (SH-020, Z.100 erlaubt die Spiegelung): der Kasten mit der Spitze an der linken Seite\n"
        "(Tiefe User.D).  Auch in SH-022 (Kopie mit gleichem NameU).",
        SIGNAL,
        [[moveto("User.D", "0"), lineto("Width", "0"), lineto("Width", "Height"), lineto("User.D", "Height"), lineto("0", "Height*0.5"),
          lineto("User.D", "0")]],
        size=FLOW, txt=(0.2, 0, 0.97, 1), user=[("D", "MIN(Height*0.5,Width*0.3)", None, "die Tiefe der Spitze")],
        cats=CATS + ";Output"))
    ms.append(c.inked(
        "priority_input", "Priority input",
        T("Vorrangiger Eingang", "Priority input", "Entrada prioritaria", "Ingresso prioritario", "Entrée prioritaire"),
        T("Ein Signal, das der Prozess vor allen anderen des Zustands annimmt.",
          "A signal the process consumes before all others of the state.",
          "Una señal que el proceso consume antes que todas las demás del estado.",
          "Un segnale che il processo consuma prima di tutti gli altri dello stato.",
          "Un signal que le processus consomme avant tous les autres de l'état."),
        kws("vorrangig, Priorität, Eingang, Signal", "priority, input, signal, receive", "prioritaria, prioridad, entrada, señal",
            "prioritario, priorità, ingresso, segnale", "prioritaire, priorité, entrée, signal"),
        "Vorrangiger Eingang (SH-020, Z.100 „priority input“): Deutung, die Form ist nicht sicher belegt: der Eingang mit\n"
        "einer zweiten V-Kerbe innen, parallel zur ersten im Abstand User.G (Ink).",
        SIGNAL, [notch("Sheet.1!User.D")],
        [c.sec([moveto("Width-Sheet.1!User.G", "0"), lineto("Width-Sheet.1!User.D-Sheet.1!User.G", "Height*0.5"),
                lineto("Width-Sheet.1!User.G", "Height")], nofill=True)],
        size=FLOW, txt=(0.03, 0, 0.72, 1),
        user=[("D", "MIN(Height*0.5,Width*0.3)", None, "die Tiefe der Kerbe"),
              ("G", "MIN(2 mm,Width*0.1)", "MIN(0.08 in,Width*0.1)", "der Abstand der zweiten Kerbe")],
        conn=[("Width*0.5", "0", 0, 1), ("Width-User.D", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("0", "Height*0.5", 1, 0)],
        cats=CATS + ";Input"))
    ms.append(chevrons(
        "continuous_signal", "Continuous signal",
        T("Stetiges Signal", "Continuous signal", "Señal continua", "Segnale continuo", "Signal continu"),
        T("Eine Bedingung, die im Zustand darüber ohne Signal einen Übergang auslöst, sobald sie wahr ist.",
          "A condition that triggers a transition in the state above without a signal as soon as it is true.",
          "Una condición que dispara una transición en el estado superior sin señal en cuanto es verdadera.",
          "Una condizione che avvia una transizione nello stato sopra senza segnale non appena è vera.",
          "Une condition qui déclenche une transition dans l'état au-dessus sans signal dès qu'elle est vraie."),
        kws("stetiges Signal, Bedingung, Zustand, Übergang", "continuous signal, condition, state, transition",
            "señal continua, condición, estado, transición", "segnale continuo, condizione, stato, transizione",
            "signal continu, condition, état, transition"),
        "Stetiges Signal (SH-020, Z.100 „continuous signal“): zwei nach außen gerichtete Winkel < > ohne obere und untere\n"
        "Kante (Ink), die Fläche dazwischen ohne Linie.  Hängt unter einem Zustand statt eines Eingangs; dieselbe Form wie\n"
        "die Freigabebedingung, die einem Eingang folgt.",
        "ContinuousSignal"))
    ms.append(chevrons(
        "enabling_condition", "Enabling condition",
        T("Freigabebedingung", "Enabling condition", "Condición de habilitación", "Condizione di abilitazione", "Condition de validation"),
        T("Eine Bedingung unter einem Eingang: das Signal wird nur angenommen, wenn sie wahr ist.",
          "A condition below an input: the signal is consumed only when it is true.",
          "Una condición bajo una entrada: la señal solo se consume si es verdadera.",
          "Una condizione sotto un ingresso: il segnale viene consumato solo se è vera.",
          "Une condition sous une entrée : le signal n'est consommé que si elle est vraie."),
        kws("Freigabebedingung, Bedingung, Eingang, Wächter", "enabling condition, condition, input, guard",
            "condición de habilitación, condición, entrada", "condizione di abilitazione, condizione, ingresso",
            "condition de validation, condition, entrée"),
        "Freigabebedingung (SH-020, Z.100 „enabling condition“): zwei nach außen gerichtete Winkel < > ohne obere und\n"
        "untere Kante (Ink), die Fläche dazwischen ohne Linie.  Folgt einem Eingang; dieselbe Form wie das stetige\n"
        "Signal, das unter einem Zustand hängt.",
        "EnablingCondition"))
    ms.append(c.sym(
        "transition_option", "Transition option",
        T("Transitionsoption", "Transition option", "Opción de transición", "Opzione di transizione", "Option de transition"),
        T("Eine Verzweigung, die schon beim Übersetzen entschieden wird; die Antworten stehen in Klammern an den Flusslinien.",
          "A branch decided when the specification is translated; the answers stand in parentheses on the flow lines.",
          "Una bifurcación que se decide al traducir la especificación; las respuestas van entre paréntesis en las líneas de flujo.",
          "Una diramazione decisa alla traduzione della specifica; le risposte stanno tra parentesi sulle linee di flusso.",
          "Un branchement décidé à la traduction de la spécification ; les réponses figurent entre parenthèses sur les lignes de flux."),
        kws("Transitionsoption, Option, Alternative, Dreieck", "transition option, option, alternative, triangle",
            "opción de transición, alternativa, triángulo", "opzione di transizione, alternativa, triangolo",
            "option de transition, alternative, triangle"),
        "Transitionsoption (SH-020, Z.100 „transition option“; Visio: Alternative): Deutung nach SDL-RT, ein\n"
        "gleichschenkliges Dreieck mit der Spitze oben; der Fluss kommt oben an, die Antworten gehen unten ab.",
        None, [bp.fpoly([(0, 0), (1, 0), (0.5, 1)])], size=FLOW, txt=(0.25, 0.05, 0.75, 0.6),
        conn=[("Width*0.5", "0", 0, 1), ("Width*0.75", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("Width*0.25", "Height*0.5", 1, 0)],
        cats=CATS + ";Option"))
    return ms


DIR_LABEL = T("Richtung", "Direction", "Dirección", "Direzione", "Direction")
DIR_PROMPT = T("Signale in eine oder in beide Richtungen", "Signals in one or in both directions", "Señales en una o en ambas direcciones",
               "Segnali in una o in entrambe le direzioni", "Signaux dans un sens ou dans les deux")
DIRS = [T("Einseitig", "Unidirectional", "Unidireccional", "Unidirezionale", "Unidirectionnel"),
        T("Zweiseitig", "Bidirectional", "Bidireccional", "Bidirezionale", "Bidirectionnel")]


def structure():
    """block and process reference, channel, the diagram frame"""
    ms = []
    ms.append(c.sym(
        "block", "SDL block",
        T("Block", "Block", "Bloque", "Blocco", "Bloc"),
        T("Ein Block im System- oder Blockdiagramm; er enthält Prozesse oder weitere Blöcke.",
          "A block in a system or block diagram; it contains processes or further blocks.",
          "Un bloque en un diagrama de sistema o de bloques; contiene procesos u otros bloques.",
          "Un blocco in un diagramma di sistema o di blocchi; contiene processi o altri blocchi.",
          "Un bloc dans un diagramme de système ou de blocs ; il contient des processus ou d'autres blocs."),
        kws("Block, Agent, System, Struktur", "block, agent, system, structure", "bloque, agente, sistema, estructura",
            "blocco, agente, sistema, struttura", "bloc, agent, système, structure"),
        "Block (SH-020, Z.100 „block reference“): ein Kasten mit dem Namen.",
        T("Block", "Block", "Bloque", "Blocco", "Bloc"), [c.RECT], size=(40, 25, 1.5, 1.0), cats="SDL;Block"))
    ch = "User.C"
    ms.append(c.sym(
        "process_reference", "Process reference",
        T("Prozessreferenz", "Process reference", "Referencia de proceso", "Riferimento a processo", "Référence de processus"),
        T("Ein Prozess (Agent) in einem Blockdiagramm; sein Verhalten steht in einem eigenen Prozessdiagramm.",
          "A process (agent) in a block diagram; its behaviour is in its own process diagram.",
          "Un proceso (agente) en un diagrama de bloques; su comportamiento está en un diagrama de proceso propio.",
          "Un processo (agente) in un diagramma di blocchi; il suo comportamento è in un diagramma di processo proprio.",
          "Un processus (agent) dans un diagramme de blocs ; son comportement figure dans un diagramme de processus à part."),
        kws("Prozess, Agent, Referenz, Achteck", "process, agent, reference, octagon", "proceso, agente, referencia, octógono",
            "processo, agente, riferimento, ottagono", "processus, agent, référence, octogone"),
        "Prozessreferenz (SH-020, Z.100 „process reference“, ein Agent): ein Kasten mit 45°-Fasen an allen vier Ecken\n"
        "(ein Achteck, Fase User.C).",
        T("Prozess", "Process", "Proceso", "Processo", "Processus"),
        [[moveto(ch, "0"), lineto(f"Width-{ch}", "0"), lineto("Width", ch), lineto("Width", f"Height-{ch}"), lineto(f"Width-{ch}", "Height"),
          lineto(ch, "Height"), lineto("0", f"Height-{ch}"), lineto("0", ch), lineto(ch, "0")]],
        size=(40, 20, 1.5, 0.75), txt=(0.05, 0, 0.95, 1), user=[("C", "MIN(Height,Width)*0.2", None, "die Fase an den Ecken")],
        cats="SDL;Process"))

    chl = bp.link("channel", "Channel",
                  T("Kanal", "Channel", "Canal", "Canale", "Canal"),
                  T("Ein Kanal zwischen Blöcken, Prozessen und dem Rahmen; die Signalliste steht daran. Ein- oder zweiseitig im Kontextmenü.",
                    "A channel between blocks, processes and the frame; the signal list stands on it. One-way or two-way in the context menu.",
                    "Un canal entre bloques, procesos y el marco; la lista de señales va en él. Uni- o bidireccional en el menú contextual.",
                    "Un canale tra blocchi, processi e la cornice; l'elenco dei segnali sta su di esso. Uni- o bidirezionale nel menu contestuale.",
                    "Un canal entre blocs, processus et le cadre ; la liste des signaux y figure. Uni- ou bidirectionnel dans le menu contextuel."),
                  kws("Kanal, Signalweg, Verbindung, Signalliste", "channel, signal route, connection, signal list", "canal, ruta de señales, conexión",
                      "canale, percorso dei segnali, collegamento", "canal, route de signaux, connexion"),
                  "Kanal (SH-020, Z.100 „channel“): dynamischer Verbinder mit rechten Winkeln und einer gefüllten Spitze (13) je\n"
                  "Richtung an den Enden; einseitig nur am Ende, zweiseitig an beiden (Kontextmenü Richtung).  Verzögernde Kanäle\n"
                  "(Spitzen in der Mitte der Linie, SDL-92) gehen mit Linienenden nicht und fehlen.",
                  begin="IF(User.Dir=1,13,0)", end="13", route=1)
    chl.u("msvShapeCategories", q("SDL;Channel"))
    chl.choice("Dir", DIR_LABEL, DIR_PROMPT, DIRS, default=1)
    ms.append(chl)

    fr = BM("diagram_frame", "Diagram frame",
            T("Diagrammrahmen", "Diagram frame", "Marco de diagrama", "Cornice del diagramma", "Cadre de diagramme"),
            T("Der Rahmen um ein SDL-Diagramm mit der Überschrift links oben, etwa PROCESS und der Name. Legen Sie die Symbole hinein, er wächst mit.",
              "The frame around an SDL diagram with the heading at the top left, e.g. PROCESS and the name. Drop the symbols into it and it grows with them.",
              "El marco alrededor de un diagrama SDL con el encabezado arriba a la izquierda, p. ej. PROCESS y el nombre. Coloque los símbolos dentro y crece con ellos.",
              "La cornice attorno a un diagramma SDL con l'intestazione in alto a sinistra, ad es. PROCESS e il nome. Rilascia i simboli al suo interno e cresce con essi.",
              "Le cadre autour d'un diagramme SDL avec l'en-tête en haut à gauche, p. ex. PROCESS et le nom. Déposez-y les symboles, il s'agrandit avec eux."),
            kws("Rahmen, Diagrammrahmen, Prozess, Block, System, Container", "frame, diagram frame, process, block, system, container",
                "marco, marco de diagrama, proceso, bloque, contenedor", "cornice, cornice del diagramma, processo, blocco, contenitore",
                "cadre, cadre de diagramme, processus, bloc, conteneur"),
            comment="Diagrammrahmen (SH-020, Z.100 „frame symbol“): ein Rechteck ohne Fläche um das ganze Diagramm, die Überschrift\n"
                    "(Art und Name, etwa PROCESS Name) links oben innen.  Ein Container (JD10) ohne Kopfzeile (JFD_HeadingEdge\n"
                    "\"None\"), der mit seinen Symbolen wächst; ein reines Linien-Shape aus der Verbinder-Liste (sichtbar in jedem\n"
                    "Design), die Überschrift in der Schrift der Verbinder, fett.  ObjType 4: Verbinder laufen durch.",
            text=T("PROCESS Name", "PROCESS Name", "PROCESS Nombre", "PROCESS Nome", "PROCESS Nom"), style="Connector")
    bp.box(fr, 180, 250, 7, 10)
    for k2, v in c.CONN_LINES:
        fr.cell(k2, v)
    fr.cells(ObjType="4", VerticalAlign="0", TxtWidth="Width", TxtHeight=("10 mm", "0.4 in"), TxtPinX="Width*0.5", TxtPinY="Height-TxtHeight*0.5",
             TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", LeftMargin=("2.5 mm", "0.1 in"), RightMargin=("2.5 mm", "0.1 in"),
             TopMargin=("2 mm", "0.08 in"), BottomMargin=("0 mm", "0 in"))
    for name, value, us in (("msvStructureType", q("Container"), None), ("msvShapeCategories", q("SDL;Frame"), None),
                            ("msvSDContainerMargin", "5 mm", "0.2 in"), ("msvSDContainerResize", "1", None),
                            ("msvSDContainerLocked", "FALSE", None), ("msvSDContainerNoHighlight", "FALSE", None),
                            ("msvSDContainerNoRibbon", "FALSE", None), ("msvSDContainerStyle", "1", None),
                            ("msvSDContainerStyleCount", "1", None), ("msvSDHeadingStyle", "1", None), ("msvSDHeadingStyleCount", "1", None),
                            ("msvSDContainerRequiredCategories", q(""), None), ("msvSDContainerExcludedCategories", q("DoNotContain"), None),
                            ("JFD_HeadingEdge", q("None"), None), ("JFD_HeadingSize", "0 mm", "0 in")):
        fr.u(name, value, us)
    fr.raw("[Character]\nRow  Style = 1")
    fr.raw("[Paragraph]\nRow  HorzAlign = 0")
    fr.geom(c.RECT, nofill=True, comment="der Rahmen")
    fr.conn([])
    ms.append(fr)
    return ms


ORDER = ["start", "state", "input", "output", "task", "decision", "transition_option", "save", "input_mirrored", "output_mirrored",
         "priority_input", "continuous_signal", "enabling_condition", "procedure_call", "create_request", "procedure_start", "return",
         "connector", "stop", "text", "comment", "text_extension", "flow_line", "block", "process_reference", "channel", "diagram_frame",
         "terminator", "document", "multiple_documents", "divided_process", "divided_event", "on_page_reference", "off_page_reference"]

HEAD = dict(stencil="SDL Diagram Shapes", file=FOLDER, category="flowchart", quick=6,
            name=T("SDL-Diagramm-Shapes", "SDL diagram shapes", "Formas de diagrama SDL", "Forme per diagrammi SDL", "Formes de diagramme SDL"),
            comment="SDL-Diagramm-Shapes (SH-020, JD43): Prozess- und Blockdiagramme in der Specification and Description Language\n"
                    "nach ITU-T Z.100 (Normform, F2): Start, Zustand, Eingang und Ausgang (auch gespiegelt), vorrangiger Eingang,\n"
                    "Sichern, Task, Entscheidung, Transitionsoption, stetiges Signal, Freigabebedingung, Prozeduren, Erzeugen,\n"
                    "Konnektor, Stopp, Text, Kommentar, Texterweiterung, Flusslinie, Block, Prozessreferenz, Kanal und\n"
                    "Diagrammrahmen; dazu die ISO-5807-Formen Ende, Dokument, mehrere Dokumente, geteilter Vorgang, geteiltes\n"
                    "Ereignis und die Seitenverweise (Kopien, gleicher NameU).")

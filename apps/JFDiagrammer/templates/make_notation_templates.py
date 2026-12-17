#!/usr/bin/env python3
# make_notation_templates.py -- (JD43) writes the templates of the flowchart norms: idef0 (VL-24, IDEF0
# diagram after FIPS 183) and sdl (VL-25, SDL diagram after ITU-T Z.100), each template.txt and its
# starter.  Deterministic; run it after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/templates/make_notation_templates.py
#
# Why a generator: the starters are laid out once in mm; the US starter takes the same plan at 25 mm to
# the inch (the masters' US measure), the IDEF0 form its own pin on Letter.  The IDEF0 arrows glue to
# the connection points of the ICOM sides (BeginOn / EndOn: 1-3 inputs, 4-6 controls, 7-9 outputs, 10-12
# mechanisms; glue routes them), boundary arrows have a free end.  The SDL flow lines are connector masters
# between two shapes (From / To).

import os

HERE = os.path.dirname(os.path.abspath(__file__))
LANGS = ("de", "en", "es", "it", "fr")
GEN = "# Erzeugt von templates/make_notation_templates.py (JD43) -- nicht von Hand ändern.\n"


def n(x):
    s = f"{x:.4f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def L5(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


def length(cell, v, us=None):
    """a cell with a length in both measures (US: 25 mm to the inch, or `us` inches)"""
    return f"{cell} = {n(v)} mm; {cell}.us = {n(v / 25 if us is None else us)} in"


def texts(cell, t):
    return [f'{cell}.{l} = "{t[l]}"' for l in LANGS]


def template(folder, name_u, names, descs, order, stencils, starters, comment, page=None, styles=""):
    s = GEN + "".join(f"# {l}\n" for l in comment.strip().splitlines())
    s += f"template: {name_u}\nfile: {folder}\n"
    s += "".join(f"name.{l}: {names[l]}\n" for l in LANGS)
    s += "".join(f"description.{l}: {descs[l]}\n" for l in LANGS)
    s += f"category: flowchart\norder: {order}\nstencils: {', '.join(stencils)}\nactive: {stencils[0]}\n"
    if starters:
        s += f"starters: {', '.join(starters)}\n"
    if page:
        s += "\n[PageSheet]\n" + page
    if styles:
        s += "\n" + styles
    return s


class Starter:
    def __init__(self, name_u, names, descs, comment):
        self.head = GEN + "".join(f"# {l}\n" for l in comment.strip().splitlines())
        self.head += f"starter: {name_u}\n"
        self.head += "".join(f"name.{l}: {names[l]}\n" for l in LANGS)
        self.head += "".join(f"description.{l}: {descs[l]}\n" for l in LANGS)
        self.rows = []
        self.points = {}

    def row(self, key, *cells):
        pad = " " * (len(key) + 2)
        lines = [f"{key}: {cells[0]}"] + [pad + c for c in cells[1:]]
        self.rows.append("\n".join(lines))

    def at(self, key, stencil, master, p, *more, pins=(), us=None):
        self.row(key, f'Stencil = "{stencil}"; Master = "{master}"',
                 length("PinX", p[0], us and us[0]) + "; " + length("PinY", p[1], us and us[1]), *more)
        self.points[key] = [(p[0] + dx, p[1] + dy) for dx, dy in pins]

    def arrow(self, key, stencil, master, a, b, text=None):
        """a 1-D master from a to b: (shape, point from 1) glued, or (x, y) mm free"""
        def end(e):
            return self.points[e[0]][e[1] - 1] if isinstance(e[0], str) else e
        pa, pb = end(a), end(b)
        cells = [f'Stencil = "{stencil}"; Master = "{master}"', length("BeginX", pa[0]) + "; " + length("BeginY", pa[1]),
                 length("EndX", pb[0]) + "; " + length("EndY", pb[1])]
        glue = []
        if isinstance(a[0], str):
            glue.append(f'BeginOn = "{a[0]}"; BeginPoint = {a[1]}')
        if isinstance(b[0], str):
            glue.append(f'EndOn = "{b[0]}"; EndPoint = {b[1]}')
        if glue:
            cells.append("; ".join(glue))
        if text:
            cells += texts("Text", text)
        self.row(key, *cells)

    def link(self, key, stencil, master, a, b, text=None):
        cells = [f'Stencil = "{stencil}"; Master = "{master}"; From = "{a}"; To = "{b}"']
        if text:
            cells += texts("Text", text)
        self.row(key, *cells)

    def tip(self, p, w, h, t):
        self.row("tip", 'Stencil = "callouts"; Master = "Tip"; Tip = TRUE', length("PinX", p[0]) + "; " + length("PinY", p[1]),
                 length("Width", w) + "; " + length("Height", h), *texts("Text", t))

    def render(self):
        return self.head + "\n[Shapes]\n" + "\n".join(self.rows) + "\n"


# the connection points of an IDEF0 activity of w x h relative to its pin: I1-I3, C1-C3, O1-O3, M1-M3
def icom(w, h):
    a, b = w / 2, h / 2
    return ([(-a, b * 0.5), (-a, 0), (-a, -b * 0.5)] + [(-a * 0.5, b), (0, b), (a * 0.5, b)] +
            [(a, b * 0.5), (a, 0), (a, -b * 0.5)] + [(-a * 0.5, -b), (0, -b), (a * 0.5, -b)])


I1, I2, I3, C1, C2, C3, O1, O2, O3, M1, M2, M3 = range(1, 13)


def idef0_starter():
    st = Starter("sample", L5("Beispiel: Auftrag abwickeln", "Sample: Process an order", "Ejemplo: tramitar un pedido",
                              "Esempio: evadere un ordine", "Exemple : traiter une commande"),
                 L5("Ein A0-Diagramm mit drei Aktivitäten, ihren Eingaben, Steuerungen, Ausgaben und Mechanismen im Formblatt.",
                    "An A0 diagram with three activities, their inputs, controls, outputs and mechanisms on the form.",
                    "Un diagrama A0 con tres actividades, sus entradas, controles, salidas y mecanismos en el formulario.",
                    "Un diagramma A0 con tre attività, i loro input, controlli, output e meccanismi nel modulo.",
                    "Un diagramme A0 avec trois activités, leurs entrées, contrôles, sorties et mécanismes sur le formulaire."),
                 "IDEF0-Startdiagramm (VL-24): das Formblatt (A0, Titel), drei Aktivitäten als Treppe von links oben nach rechts\n"
                 "unten, die Pfeile an den Punkten ihrer ICOM-Seiten, eine Rückmeldung von A3 an die Steuerung von A1.")
    f = "idef0"
    st.at("form", f, "IDEF0 form", (148.5, 105), *texts("Prop.Title", L5("Auftrag abwickeln", "Process an order", "Tramitar un pedido",
                                                                               "Evadere un ordine", "Traiter une commande")),
          'Prop.Node = "A0"; Prop.Number = "JD43-001"', us=(5.5, 4.25))
    w, h = 45, 28
    size = [length("Width", w, 1.75) + "; " + length("Height", h, 1.125)]
    for key, p, num, t in [("a1", (85, 135), "1", L5("Auftrag prüfen", "Check the order", "Comprobar el pedido", "Verificare l'ordine",
                                                      "Vérifier la commande")),
                           ("a2", (150, 100), "2", L5("Ware kommissionieren", "Pick the goods", "Preparar la mercancía", "Prelevare la merce",
                                                       "Préparer la marchandise")),
                           ("a3", (215, 65), "3", L5("Ware versenden", "Ship the goods", "Enviar la mercancía", "Spedire la merce",
                                                     "Expédier la marchandise"))]:
        st.at(key, f, "Activity", p, *size, *texts("Text", t), f'Prop.Number = "{num}"', pins=icom(w, h))
    A = "IDEF0 arrow"
    st.arrow("i1", f, A, (30, 135), ("a1", I2), L5("Bestellung", "Order", "Pedido", "Ordine", "Commande"))
    st.arrow("c1", f, A, (85, 168), ("a1", C2), L5("Lieferbedingungen", "Terms of delivery", "Condiciones de entrega", "Condizioni di consegna",
                                                   "Conditions de livraison"))
    st.arrow("m1", f, A, (85, 25), ("a1", M2), L5("Vertrieb", "Sales", "Ventas", "Vendite", "Ventes"))
    st.arrow("o1", f, A, ("a1", O2), ("a2", I2), L5("Auftrag", "Job", "Encargo", "Commessa", "Ordre"))
    st.arrow("m2", f, A, (150, 25), ("a2", M2), L5("Lager", "Warehouse", "Almacén", "Magazzino", "Entrepôt"))
    st.arrow("o2", f, A, ("a2", O2), ("a3", I2), L5("Packstück", "Parcel", "Bulto", "Collo", "Colis"))
    st.arrow("c3", f, A, (215, 168), ("a3", C2), L5("Versandregeln", "Shipping rules", "Reglas de envío", "Regole di spedizione",
                                                    "Règles d'expédition"))
    st.arrow("m3", f, A, (215, 25), ("a3", M2), L5("Spedition", "Carrier", "Transportista", "Spedizioniere", "Transporteur"))
    st.arrow("o3", f, A, ("a3", O2), (275, 65), L5("Lieferung", "Delivery", "Entrega", "Consegna", "Livraison"))
    st.arrow("fb", f, A, ("a3", O1), ("a1", C3), L5("Lieferschein", "Delivery note", "Albarán", "Bolla", "Bon de livraison"))
    st.tip((250, 38), 56, 26, L5(
        "Tipp: Aktivitäten als Treppe von links oben nach rechts unten. Pfeile an die Punkte der Seiten kleben: links Eingaben, oben "
        "Steuerungen, rechts Ausgaben, unten Mechanismen. Diesen Tipp löschen.",
        "Tip: Activities as a staircase from top left to bottom right. Glue arrows to the points of the sides: inputs left, controls on "
        "top, outputs right, mechanisms below. Delete this tip.",
        "Consejo: actividades en escalera de arriba a la izquierda a abajo a la derecha. Pegue las flechas a los puntos de los lados: entradas "
        "a la izquierda, controles arriba, salidas a la derecha, mecanismos abajo. Elimine esta sugerencia.",
        "Suggerimento: attività a scala dall'alto a sinistra al basso a destra. Incolla le frecce ai punti dei lati: input a sinistra, controlli in "
        "alto, output a destra, meccanismi in basso. Elimina questo suggerimento.",
        "Astuce : activités en escalier du haut à gauche au bas à droite. Collez les flèches aux points des côtés : entrées à gauche, contrôles "
        "en haut, sorties à droite, mécanismes en bas. Supprimez cette astuce."))
    return st


def sdl_starter():
    st = Starter("sample", L5("Beispiel: Zähler", "Sample: Counter", "Ejemplo: contador", "Esempio: contatore", "Exemple : compteur"),
                 L5("Ein SDL-Prozess mit Start, Zustand, Eingängen, Task, Entscheidung, Ausgang und Prozeduraufruf.",
                    "An SDL process with start, state, inputs, task, decision, output and procedure call.",
                    "Un proceso SDL con inicio, estado, entradas, tarea, decisión, salida y llamada a procedimiento.",
                    "Un processo SDL con avvio, stato, ingressi, compito, decisione, uscita e chiamata di procedura.",
                    "Un processus SDL avec départ, état, entrées, tâche, décision, sortie et appel de procédure."),
                 "SDL-Startdiagramm (VL-25): der Rahmen PROCESS Zähler, die Deklaration im Textsymbol, ein Übergang je Eingang:\n"
                 "Zählen erhöht n und meldet bei n > 9 Voll, Rücksetzen ruft die Prozedur Löschen; Flusslinien von Symbol zu Symbol.")
    f = "sdl"
    st.at("frame", f, "Diagram frame", (105, 150), length("Width", 190, 7.5) + "; " + length("Height", 270, 10.5),
          *texts("Text", L5("PROCESS Zähler", "PROCESS Counter", "PROCESS Contador", "PROCESS Contatore", "PROCESS Compteur")))
    st.at("dcl", f, "SDL text", (160, 258), length("Width", 50, 2) + "; " + length("Height", 16, 0.65),
          *texts("Text", L5("DCL n Integer := 0;", "DCL n Integer := 0;", "DCL n Integer := 0;", "DCL n Integer := 0;", "DCL n Integer := 0;")))
    x1, x2 = 60, 140
    st.at("start", f, "SDL start", (100, 255))
    st.at("ready", f, "SDL state", (100, 230), *texts("Text", L5("Bereit", "Ready", "Listo", "Pronto", "Prêt")))
    st.at("count", f, "SDL input", (x1, 200), *texts("Text", L5("Zählen", "Count", "Contar", "Conta", "Compter")))
    st.at("reset", f, "SDL input", (x2, 200), *texts("Text", L5("Rücksetzen", "Reset", "Reiniciar", "Azzera", "Réinitialiser")))
    st.at("inc", f, "SDL task", (x1, 175), *texts("Text", L5("n := n + 1", "n := n + 1", "n := n + 1", "n := n + 1", "n := n + 1")))
    st.at("full", f, "SDL decision", (x1, 148), *texts("Text", L5("n > 9", "n > 9", "n > 9", "n > 9", "n > 9")))
    st.at("out", f, "SDL output", (x1, 118), *texts("Text", L5("Voll", "Full", "Lleno", "Pieno", "Plein")))
    st.at("next1", f, "SDL state", (x1, 90), *texts("Text", L5("Bereit", "Ready", "Listo", "Pronto", "Prêt")))
    st.at("next2", f, "SDL state", (x1 + 40, 118), *texts("Text", L5("Bereit", "Ready", "Listo", "Pronto", "Prêt")))
    st.at("clear", f, "Procedure call", (x2, 175), *texts("Text", L5("Löschen", "Clear", "Borrar", "Cancella", "Effacer")))
    st.at("next3", f, "SDL state", (x2, 148), *texts("Text", L5("Bereit", "Ready", "Listo", "Pronto", "Prêt")))
    F = "Flow line"
    for k, (a, b) in enumerate([("start", "ready"), ("ready", "count"), ("ready", "reset"), ("count", "inc"), ("inc", "full"),
                                ("out", "next1"), ("reset", "clear"), ("clear", "next3")]):
        st.link(f"f{k + 1}", f, F, a, b)
    st.link("yes", f, F, "full", "out", L5("(true)", "(true)", "(true)", "(true)", "(true)"))
    st.link("no", f, F, "full", "next2", L5("(false)", "(false)", "(false)", "(false)", "(false)"))
    st.tip((150, 70), 60, 26, L5(
        "Tipp: ein Übergang je Eingang, von oben nach unten; Antworten der Entscheidung in Klammern an den Flusslinien. Diesen Tipp löschen.",
        "Tip: one transition per input, from top to bottom; the decision's answers in parentheses on the flow lines. Delete this tip.",
        "Consejo: una transición por entrada, de arriba abajo; las respuestas de la decisión entre paréntesis en las líneas. Elimine esta sugerencia.",
        "Suggerimento: una transizione per ingresso, dall'alto in basso; le risposte della decisione tra parentesi sulle linee. Elimina questo suggerimento.",
        "Astuce : une transition par entrée, de haut en bas ; les réponses de la décision entre parenthèses sur les lignes. Supprimez cette astuce."))
    return st


def write(folder, files):
    d = os.path.join(HERE, folder)
    os.makedirs(d, exist_ok=True)
    for name, text in files.items():
        with open(os.path.join(d, name), "w", encoding="utf-8", newline="\n") as fh:
            fh.write(text)


def main():
    write("idef0", {
        "template.txt": template(
            "idef0", "IDEF0 Diagram",
            L5("IDEF0-Diagramm", "IDEF0 Diagram", "Diagrama IDEF0", "Diagramma IDEF0", "Diagramme IDEF0"),
            L5("Funktionsmodelle nach IDEF0 (FIPS 183): Aktivitäten mit Eingaben, Steuerungen, Ausgaben und Mechanismen im Formblatt.",
               "Function models in IDEF0 (FIPS 183): activities with inputs, controls, outputs and mechanisms on the diagram form.",
               "Modelos funcionales IDEF0 (FIPS 183): actividades con entradas, controles, salidas y mecanismos en el formulario.",
               "Modelli funzionali IDEF0 (FIPS 183): attività con input, controlli, output e meccanismi nel modulo.",
               "Modèles fonctionnels IDEF0 (FIPS 183) : activités avec entrées, contrôles, sorties et mécanismes sur le formulaire."),
            46, ["idef0"], ["sample"],
            "IDEF0-Diagramm (VL-24, JD43): die IDEF0-Shapes, A4 bzw. Letter quer, Text 8 pt; ein Startdiagramm im Formblatt.",
            page="PrintPageOrientation = 2\n", styles="[Style Normal]\nChar.Size = 8 pt\n\n[Style Connector]\nChar.Size = 8 pt\n"),
        "sample.starter": idef0_starter().render(),
    })
    write("sdl", {
        "template.txt": template(
            "sdl", "SDL Diagram",
            L5("SDL-Diagramm", "SDL Diagram", "Diagrama SDL", "Diagramma SDL", "Diagramme SDL"),
            L5("Prozesse in der Specification and Description Language (ITU-T Z.100): Zustände, Signale und Übergänge.",
               "Processes in the Specification and Description Language (ITU-T Z.100): states, signals and transitions.",
               "Procesos en el lenguaje SDL (UIT-T Z.100): estados, señales y transiciones.",
               "Processi nel linguaggio SDL (ITU-T Z.100): stati, segnali e transizioni.",
               "Processus en langage SDL (UIT-T Z.100) : états, signaux et transitions."),
            47, ["sdl", "flowchart_misc"], ["sample"],
            "SDL-Diagramm (VL-25, JD43): die SDL-Shapes und die verschiedenen Flussdiagramm-Shapes, A4 bzw. Letter hoch, Text 8 pt;\n"
            "ein Startdiagramm mit einem Prozess.",
            page="PageWidth = 210 mm\nPageWidth.us = 8.5 in\nPageHeight = 297 mm\nPageHeight.us = 11 in\nPrintPageOrientation = 1\n",
            styles="[Style Normal]\nChar.Size = 8 pt\n\n[Style Connector]\nChar.Size = 8 pt\n"),
        "sample.starter": sdl_starter().render(),
    })
    print("idef0, sdl")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
# make_electrical_templates.py -- (JD35) writes the three P3 forms of VL-40 next to JD30's Grundlagen
# Elektrotechnik (templates/electrical): electrical_circuits (Schaltkreise und Logik),
# electrical_control (Industriesteuerungen) and electrical_systems (Elektrische Systeme), each
# template.txt and a starter with a small circuit whose wires are glued to the terminals.  Deterministic;
# run it after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/templates/make_electrical_templates.py
#
# Why a generator: the wires need the places of the terminals they glue to; they are computed here from
# the symbols' places (PINS: the terminals of each master relative to its middle, in mm, the master
# unturned).  Metric in mm on A4 landscape, the US starter the same drawing at 25 mm to the inch (as the
# stencils' US measure, so the terminals stay on the 0.2 in grid) on Letter landscape.

import math
import os

HERE = os.path.dirname(os.path.abspath(__file__))
LANGS = ("de", "en", "es", "it", "fr")
GEN = "# Erzeugt von templates/make_electrical_templates.py (JD35) -- nicht von Hand ändern.\n"
US = 0.04


def T(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


def n(x):
    s = f"{x:.4f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


# the terminals of the masters the starters use: (stencil, NameU) -> [(dx, dy) mm from the middle]
PINS = {
    ("elec_basic", "DC source"): [(-10, 0), (10, 0)],
    ("elec_basic", "Ground"): [(0, 5)],
    ("elec_basic", "Junction"): [(0, 0)],
    ("elec_basic", "Resistor"): [(-10, 0), (10, 0), (-10, 0)],
    ("elec_basic", "Fuse"): [(-10, 0), (10, 0)],
    ("elec_basic", "Capacitor"): [(-10, 0), (10, 0)],
    ("elec_basic", "Antenna"): [(0, -10)],
    ("elec_basic", "Loudspeaker"): [(-10, 0), (10, 0)],
    ("elec_semi", "Photodiode"): [(-10, 0), (10, 0)],
    ("elec_logic", "Logic gate"): [(-10, 5), (-10, -5)] + [(-10, -5)] * 6 + [(10, 0)],
    ("elec_logic", "Flip-flop"): [(-15, 10), (-15, 0), (-15, -10), (15, 10), (15, -10)],
    ("elec_logic", "Clock"): [(10, 0)],
    ("elec_connectors", "Terminal"): [(0, 0)],
    ("elec_switches", "Push-button"): [(5, 10), (5, -10)],
    ("elec_switches", "Make contact"): [(0, 10), (0, -10)],
    ("elec_switches", "Circuit-breaker"): [(0, 10), (0, -10)],
    ("elec_switches", "Relay coil"): [(0, 10), (0, -10)],
    ("elec_rotating", "Machine"): [(0, 10), (0, 10), (0, 10)],  # single-line: all three on the middle
    ("elec_transformers", "Transformer"): [(-10, 10), (-10, -10), (10, 10), (10, -10)],
    ("elec_assemblies", "Amplifier"): [(-10, 0), (10, 0)],
    ("elec_assemblies", "Bridge rectifier"): [(0, 10), (0, -10), (-10, 0), (10, 0)],
    ("elec_telecom", "Filter"): [(-10, 0), (10, 0)],
}


def L(name, mm):
    return f"{name} = {n(mm)} mm"


def LU(name, mm):
    return f"{name}.us = {n(mm * US)} in"


def texts(t):
    if isinstance(t, str):
        t = T(t, t, t, t, t)
    return "; ".join(f'Text.{l} = "{t[l]}"' for l in LANGS)


class Starter:
    def __init__(self, name_u, names, descs, comment):
        self.head = GEN + "".join(f"# {l}\n" for l in comment.strip().splitlines())
        self.head += f"starter: {name_u}\n" + "".join(f"name.{l}: {names[l]}\n" for l in LANGS)
        self.head += "".join(f"description.{l}: {descs[l]}\n" for l in LANGS)
        self.rows = []
        self.at = {}
        self.nwire = 0

    def row(self, rid, *lines):
        self.rows.append(f"{rid + ':':<8}{lines[0]}\n" + "".join(f"        {l}\n" for l in lines[1:]))

    def shape(self, rid, stencil, master, x, y, angle=0, text=None, actions=None):
        lines = [f'Stencil = "{stencil}"; Master = "{master}"',
                 f"{L('PinX', x)}; {L('PinY', y)}" + (f"; Angle = {angle} deg" if angle else ""),
                 f"{LU('PinX', x)}; {LU('PinY', y)}"]
        if text is not None:
            lines.append(texts(text))
        if actions:
            lines.append(f'Actions = "{actions}"')
        self.row(rid, *lines)
        self.at[rid] = (stencil, master, x, y, angle)

    def pin(self, rid, k):
        stencil, master, x, y, angle = self.at[rid]
        dx, dy = PINS[(stencil, master)][k - 1]
        a = math.radians(angle)
        return (round(x + dx * math.cos(a) - dy * math.sin(a), 3), round(y + dx * math.sin(a) + dy * math.cos(a), 3))

    def wire(self, a, pa, b, pb, stencil="elec_basic", master="Wire", rid=None, actions=None):
        self.nwire += 1
        p, q = self.pin(a, pa), self.pin(b, pb)
        lines = [f'Stencil = "{stencil}"; Master = "{master}"',
                 f"{L('BeginX', p[0])}; {L('BeginY', p[1])}; {L('EndX', q[0])}; {L('EndY', q[1])}",
                 f"{LU('BeginX', p[0])}; {LU('BeginY', p[1])}; {LU('EndX', q[0])}; {LU('EndY', q[1])}",
                 f'BeginOn = "{a}"; BeginPoint = {pa}; EndOn = "{b}"; EndPoint = {pb}']
        if actions:
            lines.append(f'Actions = "{actions}"')
        self.row(rid or f"wire{self.nwire}", *lines)

    def text_box(self, rid, x, y, w, h, t):
        self.row(rid, 'Stencil = "standard"; Master = "Text box"',
                 f"{L('PinX', x)}; {L('PinY', y)}; {L('Width', w)}; {L('Height', h)}",
                 f"{LU('PinX', x)}; {LU('PinY', y)}; {LU('Width', w)}; {LU('Height', h)}",
                 texts(t))

    def tip(self, x, y, w, h, t):
        self.row("tip", 'Stencil = "callouts"; Master = "Tip"; Tip = TRUE',
                 f"{L('PinX', x)}; {L('PinY', y)}; {L('Width', w)}; {L('Height', h)}",
                 f"{LU('PinX', x)}; {LU('PinY', y)}; {LU('Width', w)}; {LU('Height', h)}",
                 texts(t))

    def text(self):
        return self.head + "\n[Shapes]\n" + "".join(self.rows)


def template(folder, name_u, names, descs, order, stencils, active, starter, comment):
    s = GEN + "".join(f"# {l}\n" for l in comment.strip().splitlines())
    s += f"template: {name_u}\nfile: {folder}\n"
    s += "".join(f"name.{l}: {names[l]}\n" for l in LANGS)
    s += "".join(f"description.{l}: {descs[l]}\n" for l in LANGS)
    s += f"category: engineering\norder: {order}\nstencils: {', '.join(stencils)}\nactive: {active}\nstarters: {starter}\n"
    return s


def write(folder, name, text):
    d = os.path.join(HERE, folder)
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, name), "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


TIP = T("Tipp: Ziehen Sie Symbole aus den Schablonen links auf die Seite und verbinden Sie die Anschlüsse mit der Leitung. Varianten finden Sie im Kontextmenü. Diesen Hinweis können Sie löschen.",
        "Tip: Drag symbols from the stencils on the left onto the page and connect their terminals with the wire. Variants are in the context menu. You can delete this note.",
        "Consejo: arrastre símbolos desde las colecciones de formas de la izquierda a la página y conecte sus terminales con el conductor. Las variantes están en el menú contextual. Puede eliminar esta nota.",
        "Suggerimento: trascinare i simboli dalle raccolte di forme a sinistra sulla pagina e collegarne i terminali con il conduttore. Le varianti sono nel menu contestuale. È possibile eliminare questa nota.",
        "Conseil : faites glisser des symboles depuis les gabarits de gauche sur la page et reliez leurs bornes avec le conducteur. Les variantes se trouvent dans le menu contextuel. Vous pouvez supprimer cette note.")


# ------------------------------------------------------------------------------- Schaltkreise und Logik
def circuits():
    st = Starter("counter", T("Beispiel: Torschaltung mit Kippglied", "Sample: gate with flip-flop", "Ejemplo: puerta con biestable",
                              "Esempio: porta con flip-flop", "Exemple : porte avec bascule"),
                 T("Ein UND-Glied setzt ein D-Kippglied im Takt, das eine Leuchtdiode schaltet; die Leitungen kleben an den Anschlüssen.",
                   "An AND gate sets a D flip-flop on the clock, which switches an LED; the wires are glued to the terminals.",
                   "Una puerta AND activa un biestable D al ritmo del reloj, que conmuta un LED; los conductores están pegados a los terminales.",
                   "Una porta AND imposta un flip-flop D al clock, che commuta un LED; i conduttori sono incollati ai terminali.",
                   "Une porte ET positionne une bascule D au rythme de l'horloge, qui commute une LED ; les conducteurs sont collés aux bornes."),
                 "Startdiagramm „Beispiel: Torschaltung mit Kippglied“ der Vorlage Schaltkreise und Logik (VL-40, JD35):\n"
                 "zwei Eingangsklemmen, ein UND-Glied, ein Taktgeber, ein D-Kippglied, Vorwiderstand, Leuchtdiode und Erde.")
    st.text_box("title", 135, 175, 200, 12, T("UND-Glied mit D-Kippglied", "AND gate with D flip-flop", "Puerta AND con biestable D",
                                                "Porta AND con flip-flop D", "Porte ET avec bascule D"))
    st.shape("x1", "elec_connectors", "Terminal", 50, 125, text="A")
    st.shape("x2", "elec_connectors", "Terminal", 50, 115, text="B")
    st.shape("d1", "elec_logic", "Logic gate", 80, 120, text="D1")
    st.shape("g1", "elec_logic", "Clock", 100, 90, text="G1")
    st.shape("d2", "elec_logic", "Flip-flop", 135, 105, text="D2")
    st.shape("r1", "elec_basic", "Resistor", 170, 115, text=T("R1\\n470 Ω", "R1\\n470 Ω", "R1\\n470 Ω", "R1\\n470 Ω", "R1\\n470 Ω"))
    st.shape("v1", "elec_semi", "Photodiode", 200, 115, text="V1", actions="Light1")
    st.shape("e1", "elec_basic", "Ground", 225, 95)
    st.wire("x1", 1, "d1", 1)
    st.wire("x2", 1, "d1", 2)
    st.wire("d1", 9, "d2", 1)
    st.wire("g1", 1, "d2", 2)
    st.wire("d2", 4, "r1", 1)
    st.wire("r1", 2, "v1", 1)
    st.wire("v1", 2, "e1", 1)
    st.tip(225, 50, 90, 34, TIP)
    write("electrical_circuits", "counter.starter", st.text())
    write("electrical_circuits", "template.txt", template(
        "electrical_circuits", "Circuits and Logic",
        T("Schaltkreise und Logik", "Circuits and Logic", "Circuitos y lógica", "Circuiti e logica", "Circuits et logique"),
        T("Digitale und analoge Schaltungen mit Verknüpfungs- und Kippgliedern, Bausteinen und Operationsverstärkern nach IEC 60617.",
          "Digital and analogue circuits with logic gates, flip-flops, integrated circuits and operational amplifiers to IEC 60617.",
          "Circuitos digitales y analógicos con puertas, biestables, circuitos integrados y amplificadores operacionales según IEC 60617.",
          "Circuiti digitali e analogici con porte, flip-flop, circuiti integrati e amplificatori operazionali secondo IEC 60617.",
          "Circuits numériques et analogiques avec portes, bascules, circuits intégrés et amplificateurs opérationnels selon la CEI 60617."),
        101, ["elec_logic", "elec_ic", "elec_basic", "elec_semi", "elec_connectors", "elec_paths"], "elec_logic", "counter",
        "Schaltkreise und Logik (VL-40, JD35): Logik- und Analogschaltungen nach IEC 60617 in der DIN-EN-Fassung\n"
        "(F14) mit den Schablonen Analoge und digitale Logik, Integrierte Schaltkreise, Grundlegende Elemente,\n"
        "Halbleiter, Stecker und Klemmen, Leitungen; A4 bzw. Letter quer.  Quellformat: ../README.md"))


# ------------------------------------------------------------------------------- Industriesteuerungen
def control():
    st = Starter("self_holding", T("Beispiel: Selbsthaltung", "Sample: latching circuit", "Ejemplo: circuito de autorretención",
                                   "Esempio: circuito di autoritenuta", "Exemple : circuit d'auto-maintien"),
                 T("Ein Schütz hält sich über seinen Schließer selbst und schaltet einen Drehstrommotor; Steuer- und Hauptstromkreis.",
                   "A contactor holds itself in through its make contact and switches a three-phase motor; control and main circuit.",
                   "Un contactor se autorretiene con su contacto de cierre y conmuta un motor trifásico; circuito de mando y principal.",
                   "Un contattore si autoritiene con il suo contatto di chiusura e commuta un motore trifase; circuito di comando e principale.",
                   "Un contacteur s'auto-maintient par son contact à fermeture et commute un moteur triphasé ; circuit de commande et principal."),
                 "Startdiagramm „Beispiel: Selbsthaltung“ der Vorlage Industriesteuerungen (VL-40, JD35): links der\n"
                 "Hauptstromkreis einpolig (Leistungsschalter, Schütz, Motor, verbunden mit Leitergruppen zu 3 Leitern),\n"
                 "rechts der Steuerstromkreis (Sicherung, Aus- und Ein-Taster, Selbsthaltekontakt, Schützspule).")
    st.text_box("title", 135, 195, 200, 12, T("Selbsthaltung eines Schützes", "Latching of a contactor", "Autorretención de un contactor",
                                                "Autoritenuta di un contattore", "Auto-maintien d'un contacteur"))
    # main circuit, single-line
    st.shape("x3", "elec_connectors", "Terminal", 50, 180, text="L1 L2 L3")
    st.shape("q1", "elec_switches", "Circuit-breaker", 50, 155, text="Q1")
    st.shape("k1m", "elec_switches", "Make contact", 50, 120, text="K1")
    st.shape("m1", "elec_rotating", "Machine", 50, 80, text="M1", actions="Single")
    st.wire("x3", 1, "q1", 1, "elec_paths", "Group of conductors")
    st.wire("q1", 2, "k1m", 1, "elec_paths", "Group of conductors")
    st.wire("k1m", 2, "m1", 2, "elec_paths", "Group of conductors")
    # control circuit
    st.shape("x1", "elec_connectors", "Terminal", 130, 180, text="L")
    st.shape("f1", "elec_basic", "Fuse", 130, 160, angle=90, text="F1")
    st.shape("s1", "elec_switches", "Push-button", 125, 135, text="S1", actions="Contact1")
    st.shape("j1", "elec_basic", "Junction", 130, 120)
    st.shape("s2", "elec_switches", "Push-button", 125, 105, text="S2")
    st.shape("k1", "elec_switches", "Make contact", 155, 105, text="K1")
    st.shape("j2", "elec_basic", "Junction", 130, 90)
    st.shape("k1c", "elec_switches", "Relay coil", 130, 70, text="K1")
    st.shape("x2", "elec_connectors", "Terminal", 130, 45, text="N")
    st.wire("x1", 1, "f1", 2)
    st.wire("f1", 1, "s1", 1)
    st.wire("s1", 2, "j1", 1)
    st.wire("j1", 1, "s2", 1)
    st.wire("j1", 1, "k1", 1)
    st.wire("s2", 2, "j2", 1)
    st.wire("k1", 2, "j2", 1)
    st.wire("j2", 1, "k1c", 1)
    st.wire("k1c", 2, "x2", 1)
    st.tip(225, 60, 90, 34, TIP)
    write("electrical_control", "self_holding.starter", st.text())
    write("electrical_control", "template.txt", template(
        "electrical_control", "Industrial Control Systems",
        T("Industriesteuerungen", "Industrial Control Systems", "Sistemas de control industrial", "Sistemi di controllo industriale",
          "Systèmes de commande industriels"),
        T("Stromlaufpläne für Steuerungen mit Schaltern, Tastern, Relais, Schützen, Motoren und Transformatoren nach IEC 60617.",
          "Circuit diagrams for controls with switches, push-buttons, relays, contactors, motors and transformers to IEC 60617.",
          "Esquemas de mando con interruptores, pulsadores, relés, contactores, motores y transformadores según IEC 60617.",
          "Schemi di comando con interruttori, pulsanti, relè, contattori, motori e trasformatori secondo IEC 60617.",
          "Schémas de commande avec interrupteurs, boutons-poussoirs, relais, contacteurs, moteurs et transformateurs selon la CEI 60617."),
        102, ["elec_switches", "elec_rotating", "elec_transformers", "elec_basic", "elec_connectors", "elec_qualifying", "elec_paths"],
        "elec_switches", "self_holding",
        "Industriesteuerungen (VL-40, JD35): Stromlaufpläne von Steuerungen nach IEC 60617 in der DIN-EN-Fassung\n"
        "(F14) mit den Schablonen Schalter und Relais, Maschinen, Transformatoren, Grundlegende Elemente, Stecker\n"
        "und Klemmen, Kennzeichen, Leitungen; A4 bzw. Letter quer.  Quellformat: ../README.md"))


# ------------------------------------------------------------------------------- Elektrische Systeme
def systems():
    st = Starter("receiver", T("Beispiel: Empfänger mit Netzteil", "Sample: receiver with power supply", "Ejemplo: receptor con fuente de alimentación",
                               "Esempio: ricevitore con alimentatore", "Exemple : récepteur avec alimentation"),
                 T("Übersichtsschaltplan: Antenne, Bandpass, Verstärker und Lautsprecher, gespeist von Transformator und Brückengleichrichter.",
                   "Overview diagram: antenna, band-pass, amplifier and loudspeaker, fed by a transformer and a bridge rectifier.",
                   "Esquema de conjunto: antena, paso banda, amplificador y altavoz, alimentados por transformador y puente rectificador.",
                   "Schema d'insieme: antenna, passa-banda, amplificatore e altoparlante, alimentati da trasformatore e ponte raddrizzatore.",
                   "Schéma d'ensemble : antenne, passe-bande, amplificateur et haut-parleur, alimentés par transformateur et pont redresseur."),
                 "Startdiagramm „Beispiel: Empfänger mit Netzteil“ der Vorlage Elektrische Systeme (VL-40, JD35): oben die\n"
                 "Signalkette (Antenne, Bandpass, Verstärker, Lautsprecher), unten das Netzteil (Netzklemmen, Transformator,\n"
                 "Brückengleichrichter, Glättungskondensator, Erde).")
    st.text_box("title", 135, 185, 200, 12, T("Empfänger mit Netzteil", "Receiver with power supply", "Receptor con fuente de alimentación",
                                                "Ricevitore con alimentatore", "Récepteur avec alimentation"))
    st.shape("w1", "elec_basic", "Antenna", 40, 140, text="W1")
    st.shape("z1", "elec_telecom", "Filter", 75, 120, text="Z1", actions="Type3")
    st.shape("a1", "elec_assemblies", "Amplifier", 110, 120, text="A1")
    st.shape("b1", "elec_basic", "Loudspeaker", 150, 120, text="B1")
    st.wire("w1", 1, "z1", 1)
    st.wire("z1", 2, "a1", 1)
    st.wire("a1", 2, "b1", 1)
    st.shape("x1", "elec_connectors", "Terminal", 40, 70, text="L")
    st.shape("x2", "elec_connectors", "Terminal", 40, 50, text="N")
    st.shape("t1", "elec_transformers", "Transformer", 70, 60, text=T("T1\\n230/12 V", "T1\\n230/12 V", "T1\\n230/12 V", "T1\\n230/12 V", "T1\\n230/12 V"))
    st.shape("v1", "elec_assemblies", "Bridge rectifier", 105, 60, text="V1")
    st.shape("c1", "elec_basic", "Capacitor", 140, 60, angle=90, text=T("C1\\n1000 µF", "C1\\n1000 µF", "C1\\n1000 µF", "C1\\n1000 µF", "C1\\n1000 µF"),
             actions="Type1")
    st.shape("j1", "elec_basic", "Junction", 95, 35)
    st.shape("e1", "elec_basic", "Ground", 95, 20)
    st.wire("x1", 1, "t1", 1)
    st.wire("x2", 1, "t1", 2)
    st.wire("t1", 3, "v1", 1)
    st.wire("t1", 4, "v1", 2)
    st.wire("v1", 4, "c1", 2)
    st.wire("v1", 3, "j1", 1)
    st.wire("c1", 1, "j1", 1)
    st.wire("j1", 1, "e1", 1)
    st.tip(225, 60, 90, 34, TIP)
    write("electrical_systems", "receiver.starter", st.text())
    write("electrical_systems", "template.txt", template(
        "electrical_systems", "Electrical Systems",
        T("Elektrische Systeme", "Electrical Systems", "Sistemas eléctricos", "Sistemi elettrici", "Systèmes électriques"),
        T("Übersichts- und Funktionspläne von Nachrichten-, Hochfrequenz- und Energiesystemen mit Baugruppen und Kraftwerken nach IEC 60617.",
          "Overview and function diagrams of communication, radio-frequency and power systems with assemblies and power stations to IEC 60617.",
          "Esquemas de conjunto y funcionales de sistemas de comunicación, alta frecuencia y energía con conjuntos y centrales según IEC 60617.",
          "Schemi d'insieme e funzionali di sistemi di comunicazione, alta frequenza ed energia con gruppi e centrali secondo IEC 60617.",
          "Schémas d'ensemble et fonctionnels de systèmes de communication, haute fréquence et énergie avec ensembles et centrales selon la CEI 60617."),
        103, ["elec_assemblies", "elec_telecom", "elec_rf", "elec_maintenance", "elec_maps", "elec_transformers", "elec_basic", "elec_paths"],
        "elec_assemblies", "receiver",
        "Elektrische Systeme (VL-40, JD35): Übersichtspläne von Nachrichten-, Hochfrequenz- und Energiesystemen nach\n"
        "IEC 60617 in der DIN-EN-Fassung (F14) mit den Schablonen Baugruppen, Vermittlung und Peripherie,\n"
        "Hochfrequenz, Wartungssymbole, Kraftwerke, Transformatoren, Grundlegende Elemente, Leitungen; A4 bzw.\n"
        "Letter quer.  Quellformat: ../README.md"))


if __name__ == "__main__":
    circuits()
    control()
    systems()
    print("electrical_circuits, electrical_control, electrical_systems geschrieben")

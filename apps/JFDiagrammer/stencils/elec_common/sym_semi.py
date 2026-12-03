# sym_semi.py -- (JD30) the symbols of "Halbleiter" (stencils/elec_semi, SH-063) for
# make_electrical.py: IEC 60617-5 in its DIN EN form (F14), drawn anew.  Coordinates in mm inside
# the box (x right, y up); boxes multiples of 10 mm, terminals on the 5 mm grid.

from make_electrical import (T, Sym, Choice, envelope, line, rect, circle, body, ink, arrow, arrowhead, plus, minus, arc, path)

SYMBOLS = []
CAT = "Electrical;Semiconductor"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


# a diode on the line y of a box w wide: the triangle (base at x0, 5.2 mm long, 6 mm high) and the
# bar; the line runs through
def diode(y=5, x0=7, w=20, show=None):
    tip = x0 + 5.2
    return [body((x0, y - 3), (x0, y + 3), (tip, y), show=show), line((tip, y - 3), (tip, y + 3), show=show)]


def through(y=5, w=20):
    return [line((0, y), (w, y))]


TWO = [(0, 5, "L"), (20, 5, "R")]
TWO10 = [(0, 10, "L"), (20, 10, "R")]
ENV_T = envelope(1)

# ---------------------------------------------------------------- bipolar transistor (05-05-01)
BJT = Choice("Type", T("Typ", "Type", "Tipo", "Tipo", "Type"),
             T("NPN- oder PNP-Transistor", "NPN or PNP transistor", "Transistor NPN o PNP", "Transistor NPN o PNP", "Transistor NPN ou PNP"),
             [T("NPN", "NPN", "NPN", "NPN", "NPN"), T("PNP", "PNP", "PNP", "PNP", "PNP")])
add(Sym(
    "Bipolar transistor", "bipolar", 20, 20,
    T("Bipolartransistor", "Bipolar transistor", "Transistor bipolar", "Transistor bipolare", "Transistor bipolaire"),
    T("Bipolartransistor nach IEC 60617: Basis links, Kollektor oben, Emitter unten mit Pfeil (NPN oder PNP).",
      "Bipolar transistor to IEC 60617: base on the left, collector at the top, emitter at the bottom with its arrow (NPN or PNP).",
      "Transistor bipolar según IEC 60617: base a la izquierda, colector arriba, emisor abajo con flecha (NPN o PNP).",
      "Transistor bipolare secondo IEC 60617: base a sinistra, collettore in alto, emettitore in basso con freccia (NPN o PNP).",
      "Transistor bipolaire selon la CEI 60617 : base à gauche, collecteur en haut, émetteur en bas avec flèche (NPN ou PNP)."),
    T("Transistor, Bipolartransistor, NPN, PNP, Basis, Kollektor, Emitter, IEC 60617",
      "transistor, bipolar transistor, BJT, NPN, PNP, base, collector, emitter, IEC 60617",
      "transistor, transistor bipolar, NPN, PNP, base, colector, emisor, IEC 60617",
      "transistor, transistor bipolare, NPN, PNP, base, collettore, emettitore, IEC 60617",
      "transistor, transistor bipolaire, NPN, PNP, base, collecteur, émetteur, CEI 60617"),
    [(0, 10, "L"), (15, 20, "U"), (15, 0, "D")],
    [circle(10.5, 10, 7.5, show="User.Envelope=1"),
     line((0, 10), (7, 10)), line((7, 6), (7, 14)),
     line((7, 12), (15, 16), (15, 20)), line((7, 8), (15, 4), (15, 0)),
     arrowhead((12.6, 5.2), (7, 8), show="User.Type=0"), arrowhead((9.4, 6.8), (15, 4), show="User.Type=1")],
    text="right", choices=[BJT, ENV_T],
    comment="Bipolartransistor (IEC 60617 05-05-01, -02): Basis links, Kollektor oben, Emitter unten, der\n"
            "Pfeil auf dem Emitter zeigt beim NPN nach außen, beim PNP zur Basis (Typ im Kontextmenü); der Kreis\n"
            "(Gehäuse) lässt sich ausblenden.",
))

# ---------------------------------------------------------------- MOSFET N (05-05-12, -15)
MODE = Choice("Mode", T("Betriebsart", "Mode", "Modo", "Modo", "Mode"),
              T("Anreicherungs- (selbstsperrend) oder Verarmungstyp (selbstleitend)", "Enhancement (normally off) or depletion type (normally on)",
                "Tipo de acumulación (normalmente apagado) o de deplexión (normalmente encendido)",
                "Tipo ad arricchimento (normalmente spento) o a svuotamento (normalmente acceso)",
                "Type à enrichissement (normalement bloqué) ou à appauvrissement (normalement passant)"),
              [T("Anreicherung", "Enhancement", "Acumulación", "Arricchimento", "Enrichissement"),
               T("Verarmung", "Depletion", "Deplexión", "Svuotamento", "Appauvrissement")])


def mosfet(nch):
    tip = ((8.1, 10), (15, 10)) if nch else ((14.4, 10), (7.5, 10))
    return [circle(10.5, 10, 7.5, show="User.Envelope=1"),
            line((0, 10), (5.5, 10)), line((5.5, 6), (5.5, 14)),
            line((7.5, 5), (7.5, 7.5), show="User.Mode=0"), line((7.5, 8.75), (7.5, 11.25), show="User.Mode=0"), line((7.5, 12.5), (7.5, 15), show="User.Mode=0"),
            line((7.5, 5), (7.5, 15), show="User.Mode=1"),
            line((7.5, 13.75), (15, 13.75), (15, 20)), line((7.5, 6.25), (15, 6.25), (15, 0)),
            line((7.5, 10), (15, 10), (15, 6.25)),
            arrowhead(tip[0], tip[1])]


add(Sym(
    "MOSFET N-channel", "mosfet_n", 20, 20,
    T("MOSFET N-Kanal", "MOSFET N-channel", "MOSFET de canal N", "MOSFET a canale N", "MOSFET canal N"),
    T("Isolierschicht-Feldeffekttransistor (MOSFET) mit N-Kanal nach IEC 60617: Gate links, Drain oben, Source unten.",
      "Insulated-gate field-effect transistor (MOSFET) with an N channel to IEC 60617: gate on the left, drain at the top, source at the bottom.",
      "Transistor de efecto de campo de puerta aislada (MOSFET) de canal N según IEC 60617: puerta a la izquierda, drenador arriba, fuente abajo.",
      "Transistor a effetto di campo a gate isolato (MOSFET) a canale N secondo IEC 60617: gate a sinistra, drain in alto, source in basso.",
      "Transistor à effet de champ à grille isolée (MOSFET) canal N selon la CEI 60617 : grille à gauche, drain en haut, source en bas."),
    T("MOSFET, IGFET, Feldeffekttransistor, N-Kanal, Gate, Drain, Source, Anreicherung, Verarmung, IEC 60617",
      "MOSFET, IGFET, field-effect transistor, FET, N-channel, gate, drain, source, enhancement, depletion, IEC 60617",
      "MOSFET, IGFET, transistor de efecto de campo, canal N, puerta, drenador, fuente, acumulación, deplexión, IEC 60617",
      "MOSFET, IGFET, transistor a effetto di campo, canale N, gate, drain, source, arricchimento, svuotamento, IEC 60617",
      "MOSFET, IGFET, transistor à effet de champ, canal N, grille, drain, source, enrichissement, appauvrissement, CEI 60617"),
    [(0, 10, "L"), (15, 20, "U"), (15, 0, "D")],
    mosfet(True),
    text="right", choices=[MODE, ENV_T],
    comment="MOSFET N-Kanal (IEC 60617 05-05-12 Anreicherung, 05-05-15 Verarmung): Gate links, der Kanal\n"
            "unterbrochen (Anreicherung) oder durchgezogen (Verarmung, Kontextmenü), Drain oben, Source unten,\n"
            "das Substrat mit dem Pfeil zum Kanal ist innen mit Source verbunden.",
))

# ---------------------------------------------------------------- diodes (05-03-01, -06; 05-06-02)
add(Sym(
    "Diode", "diode", 20, 10,
    T("Diode", "Diode", "Diodo", "Diodo", "Diode"),
    T("Halbleiterdiode nach IEC 60617: Dreieck in Durchlassrichtung, Strich an der Kathode.",
      "Semiconductor diode to IEC 60617: a triangle in the forward direction, a bar at the cathode.",
      "Diodo semiconductor según IEC 60617: triángulo en sentido directo, barra en el cátodo.",
      "Diodo a semiconduttore secondo IEC 60617: triangolo nel verso di conduzione, barra sul catodo.",
      "Diode à semi-conducteur selon la CEI 60617 : triangle dans le sens passant, barre à la cathode."),
    T("Diode, Gleichrichter, Halbleiterdiode, Anode, Kathode, IEC 60617",
      "diode, rectifier, semiconductor diode, anode, cathode, IEC 60617",
      "diodo, rectificador, diodo semiconductor, ánodo, cátodo, IEC 60617",
      "diodo, raddrizzatore, diodo a semiconduttore, anodo, catodo, IEC 60617",
      "diode, redresseur, diode à semi-conducteur, anode, cathode, CEI 60617"),
    TWO, [diode(), through()],
    comment="Diode (IEC 60617 05-03-01): Dreieck 5,2 x 6 mm, Strich an der Kathode, die Leitung läuft durch.",
))

add(Sym(
    "Zener diode", "zener_diode", 20, 10,
    T("Z-Diode", "Zener diode", "Diodo Zener", "Diodo Zener", "Diode Zener"),
    T("Z-Diode (Durchbruchdiode) nach IEC 60617: der Kathodenstrich mit einem Haken.",
      "Zener diode (breakdown diode) to IEC 60617: the cathode bar with a hook.",
      "Diodo Zener (de ruptura) según IEC 60617: la barra del cátodo con un gancho.",
      "Diodo Zener (a valanga) secondo IEC 60617: la barra del catodo con un gancio.",
      "Diode Zener (à avalanche) selon la CEI 60617 : la barre de cathode avec un crochet."),
    T("Z-Diode, Zenerdiode, Durchbruchdiode, Spannungsbegrenzung, Referenz, IEC 60617",
      "Zener diode, breakdown diode, avalanche, voltage reference, clamp, IEC 60617",
      "diodo Zener, diodo de ruptura, avalancha, referencia de tensión, IEC 60617",
      "diodo Zener, diodo a valanga, riferimento di tensione, IEC 60617",
      "diode Zener, diode à avalanche, référence de tension, CEI 60617"),
    TWO, [diode(), through(), line((11.2, 8), (12.2, 8))],
    comment="Z-Diode (IEC 60617 05-03-06): wie die Diode, am oberen Ende des Kathodenstrichs ein Haken 1 mm.",
))

LIGHT = Choice("Light", T("Licht", "Light", "Luz", "Luce", "Lumière"),
               T("Lichtempfindlich (Fotodiode) oder lichtemittierend (Leuchtdiode)", "Light-sensitive (photodiode) or light-emitting (LED)",
                 "Fotosensible (fotodiodo) o emisor de luz (LED)", "Fotosensibile (fotodiodo) o a emissione di luce (LED)",
                 "Photosensible (photodiode) ou électroluminescente (LED)"),
               [T("Fotodiode", "Photodiode", "Fotodiodo", "Fotodiodo", "Photodiode"),
                T("Leuchtdiode", "Light-emitting diode", "Diodo emisor de luz", "Diodo a emissione di luce", "Diode électroluminescente")])


def rays(inward):
    out = []
    for (a, b) in [((14.5, 19), (11, 15.5)), ((17.5, 19), (14, 15.5))]:
        frm, tip = (a, b) if inward else (b, a)
        out += arrow(frm, tip, 1.8, 1.3, show=f"User.Light={0 if inward else 1}")
    return out


add(Sym(
    "Photodiode", "photodiode", 20, 20,
    T("Fotodiode", "Photodiode", "Fotodiodo", "Fotodiodo", "Photodiode"),
    T("Fotodiode nach IEC 60617: Diode mit zwei Pfeilen, die auf sie zeigen; als Leuchtdiode zeigen sie weg.",
      "Photodiode to IEC 60617: a diode with two arrows pointing at it; as a light-emitting diode they point away.",
      "Fotodiodo según IEC 60617: un diodo con dos flechas hacia él; como diodo emisor de luz apuntan hacia fuera.",
      "Fotodiodo secondo IEC 60617: un diodo con due frecce verso di esso; come diodo a emissione di luce puntano all'esterno.",
      "Photodiode selon la CEI 60617 : une diode avec deux flèches vers elle ; en diode électroluminescente elles s'en éloignent."),
    T("Fotodiode, Photodiode, Leuchtdiode, LED, Licht, Sensor, optisch, IEC 60617",
      "photodiode, light-emitting diode, LED, light, sensor, optical, IEC 60617",
      "fotodiodo, diodo emisor de luz, LED, luz, sensor, óptico, IEC 60617",
      "fotodiodo, diodo a emissione di luce, LED, luce, sensore, ottico, IEC 60617",
      "photodiode, diode électroluminescente, LED, lumière, capteur, optique, CEI 60617"),
    TWO10, [diode(10), through(10), rays(True), rays(False)],
    choices=[LIGHT],
    comment="Fotodiode (IEC 60617 05-06-02): Diode mit zwei Pfeilen schräg von oben rechts; als Leuchtdiode\n"
            "(05-03-02, Kontextmenü) zeigen die Pfeile vom Dreieck weg.",
))

# ---------------------------------------------------------------- thyristor (05-04-04, -05, -06)
GATE = Choice("Gate", T("Gate", "Gate", "Puerta", "Gate", "Gâchette"),
              T("Gate nicht angegeben, an der Kathode (P-Gate) oder an der Anode (N-Gate)",
                "Gate not specified, at the cathode (P gate) or at the anode (N gate)",
                "Puerta no especificada, en el cátodo (puerta P) o en el ánodo (puerta N)",
                "Gate non specificato, sul catodo (gate P) o sull'anodo (gate N)",
                "Gâchette non précisée, côté cathode (gâchette P) ou côté anode (gâchette N)"),
              [T("Nicht angegeben", "Not specified", "No especificada", "Non specificato", "Non précisée"),
               T("P-Gate (Kathode)", "P gate (cathode)", "Puerta P (cátodo)", "Gate P (catodo)", "Gâchette P (cathode)"),
               T("N-Gate (Anode)", "N gate (anode)", "Puerta N (ánodo)", "Gate N (anodo)", "Gâchette N (anode)")], 1)
add(Sym(
    "Thyristor", "thyristor", 20, 20,
    T("Thyristor", "Thyristor", "Tiristor", "Tiristore", "Thyristor"),
    T("Thyristor (gesteuerter Gleichrichter) nach IEC 60617: Diode mit Gate-Anschluss unten.",
      "Thyristor (controlled rectifier) to IEC 60617: a diode with its gate terminal at the bottom.",
      "Tiristor (rectificador controlado) según IEC 60617: un diodo con el terminal de puerta abajo.",
      "Tiristore (raddrizzatore controllato) secondo IEC 60617: un diodo con il terminale di gate in basso.",
      "Thyristor (redresseur commandé) selon la CEI 60617 : une diode avec la gâchette en bas."),
    T("Thyristor, SCR, gesteuerter Gleichrichter, Gate, P-Gate, N-Gate, IEC 60617",
      "thyristor, SCR, controlled rectifier, gate, P gate, N gate, IEC 60617",
      "tiristor, SCR, rectificador controlado, puerta, IEC 60617",
      "tiristore, SCR, raddrizzatore controllato, gate, IEC 60617",
      "thyristor, SCR, redresseur commandé, gâchette, CEI 60617"),
    TWO10 + [("raw", "IF(User.Gate=1,Width*0.75,IF(User.Gate=2,Width*0.25,Width*0.5))", "0", "0", "1")],
    [diode(10), through(10),
     line((10, 8.73), (10, 0), show="User.Gate=0"),
     line((12.2, 8.5), (15, 5.7), (15, 0), show="User.Gate=1"),
     line((8.2, 7.69), (5, 4.5), (5, 0), show="User.Gate=2")],
    text="top", choices=[GATE],
    comment="Thyristor, rückwärts sperrende Triode (IEC 60617 05-04-04 Gate nicht angegeben, -06 P-Gate an\n"
            "der Kathode, -05 N-Gate an der Anode; im Kontextmenü); der Gate-Anschluss unten folgt der Wahl.",
))

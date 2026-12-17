# sym_assy2.py -- (JD35) more symbols of "Baugruppen (Elektro)" (stencils/elec_assemblies, SH-058) for
# make_electrical.py: the power converters of IEC 60617-6 (rectifier, converter, inverter, DC converter,
# frequency converter), the two-way amplifier and the modulator/demodulator and phase shifter of
# IEC 60617-10, the heating element (IEC 60617) and the proximity sensor of IEC 60617-7, DIN EN form (F14),
# drawn anew; no IEEE 315 forms.  All flow from left to right (input left, output right).  Coordinates in mm
# inside the box (x right, y up); boxes multiples of 10 mm, terminals on the 5 mm grid.  Marks inside the
# symbols (~, =, ≈, f1, φ) are lines (strokes.py), so the shape's text stays free for the designation.
#
# Visio's shapes that go into one master: "Gleichrichter" and "Gesteuerter Gleichrichter" -> "Rectifier";
# "Konverter" and "Zerhacker" -> "Converter" (general, inverter, DC converter, frequency converter);
# "2-Weg-Repeater" (two variants) and "2-Weg-Repeater 4-Draht" -> "Two-way amplifier"; "Demodulator" ->
# "Modulator" (kind demodulator).  "1-Weg-Repeater", "A. veränd. Verstärker" and "Verstärker mit Umgehung"
# are the probe's "Amplifier" (sym_assy.py, with the choices Variable and Bypass).
#
# Left out (no counterpart in IEC 60617, the user's decision of 2026-12-05): "Gyrometer" 1/2, "Positions-
# anzeiger Synchro" and "Spule", "Desynn-Positionsanzeiger", "Positionsgeber Spule", "Feuerlöschkontakt"
# 1/2.  Further left out: "NLT-Verstärker" (no IEC symbol for an amplifier with a non-linear characteristic),
# "Gleichrichtergruppe" and "Netznieders…" (names cut off, no clear IEC counterpart), "Magnetverstärker"
# (in IEC 60617-6 the transductor, already in "Transformatoren und Wicklungen" as "Transductor").

from make_electrical import T, Sym, Choice, line, rect, body, path, arrow
from strokes import text

SYMBOLS = []
CAT = "Electrical;Assembly"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def r3(v):
    return round(v, 3)


def tilde(cx, cy, half=2.4, h=1.3, show=None):
    """the sign of alternating current (two arcs) centred on (cx, cy)"""
    return path([("M", r3(cx - half), cy), ("A", cx, cy, r3(cx - half / 2), r3(cy + h)), ("A", r3(cx + half), cy, r3(cx + half / 2), r3(cy - h))],
                show=show)


def hf(cx, cy, show=None):
    """high frequency (IEC 60617-2): two AC signs one above the other (as in sym_tele2.py)"""
    return [tilde(cx, r3(cy + 0.7), 1.6, 0.8, show=show), tilde(cx, r3(cy - 0.7), 1.6, 0.8, show=show)]


def dc(cx, cy, half=2.3, gap=0.8, show=None):
    """the sign of direct current as two lines (=) centred on (cx, cy)"""
    return [line((r3(cx - half), r3(cy + gap)), (r3(cx + half), r3(cy + gap)), show=show),
            line((r3(cx - half), r3(cy - gap)), (r3(cx + half), r3(cy - gap)), show=show)]


def f_index(k, cx, cy, show=None):
    """f with the index k (f1, f2) centred on (cx, cy)"""
    return text("f", r3(cx - 0.7), cy, 3.2, show=show) + text(str(k), r3(cx + 0.35), r3(cy - 1.0), 2.0, "l", show=show)


# ---------------------------------------------------------------- converter box (IEC 60617-6)
# a square 16 x 16 mm in a box 20 x 20, the diagonal from the bottom left to the top right; the input's
# kind of current in the upper left triangle, the output's in the lower right one
UL = (6.5, 13.4)    # the middle of the mark in the upper left triangle
LR = (13.5, 6.6)    # ... in the lower right one


def converter_box():
    return [rect(2, 2, 18, 18), line((2, 2), (18, 18)), line((0, 10), (2, 10)), line((18, 10), (20, 10))]


# ---------------------------------------------------------------- rectifier (IEC 60617-6)
add(Sym(
    "Rectifier", "rectifier", 20, 20,
    T("Gleichrichter", "Rectifier", "Rectificador", "Raddrizzatore", "Redresseur"),
    T("Gleichrichter nach IEC 60617-6: der Umrichterkasten mit Diagonale, ~ am Eingang und = am Ausgang; auch gesteuert mit Steueranschluss.",
      "Rectifier to IEC 60617-6: the converter box with its diagonal, ~ at the input and = at the output; also controlled, with a control terminal.",
      "Rectificador según IEC 60617-6: el cuadro del convertidor con su diagonal, ~ a la entrada y = a la salida; también controlado, con borne de control.",
      "Raddrizzatore secondo IEC 60617-6: il quadrato del convertitore con la diagonale, ~ all'ingresso e = all'uscita; anche controllato, con morsetto di comando.",
      "Redresseur selon la CEI 60617-6 : le carré du convertisseur avec sa diagonale, ~ à l'entrée et = à la sortie ; aussi commandé, avec une borne de commande."),
    T("Gleichrichter, Stromrichter, gesteuerter Gleichrichter, Netzgerät, AC/DC, Umrichter, IEC 60617-6",
      "rectifier, AC/DC converter, controlled rectifier, thyristor rectifier, power converter, power supply, IEC 60617-6",
      "rectificador, convertidor CA/CC, rectificador controlado, convertidor de potencia, fuente de alimentación, IEC 60617-6",
      "raddrizzatore, convertitore CA/CC, raddrizzatore controllato, convertitore di potenza, alimentatore, IEC 60617-6",
      "redresseur, convertisseur alternatif-continu, redresseur commandé, convertisseur de puissance, alimentation, CEI 60617-6"),
    # the control terminal lies on the input while the rectifier is not controlled
    [(0, 10, "L"), (20, 10, "R"),
     ("raw", "IF(User.Controlled=1,Width*0.5,0)", "IF(User.Controlled=1,0,Height*0.5)", "IF(User.Controlled=1,0,1)",
      "IF(User.Controlled=1,1,0)")],
    [converter_box(), tilde(*UL), dc(*LR), line((10, 0), (10, 2), show="User.Controlled=1")],
    choices=[Choice("Controlled", T("Gesteuert", "Controlled", "Controlado", "Controllato", "Commandé"),
                    T("Gesteuerter Gleichrichter mit Steueranschluss unten", "Controlled rectifier with a control terminal at the bottom",
                      "Rectificador controlado con borne de control abajo", "Raddrizzatore controllato con morsetto di comando in basso",
                      "Redresseur commandé avec borne de commande en bas"),
                    None, 0, T("Gesteuert", "Controlled", "Controlado", "Controllato", "Commandé"))],
    comment="Gleichrichter (IEC 60617-6, Umrichter): Quadrat 16 x 16 mm mit der Diagonale von links unten nach rechts\n"
            "oben, ~ (Wechselstrom) im oberen linken, = (Gleichstrom) im unteren rechten Dreieck; Eingang links, Ausgang\n"
            "rechts.  Gesteuert (Kontextmenü): ein Steueranschluss unten in der Mitte (ohne liegt sein Punkt auf dem\n"
            "Eingang).  Visios „Gleichrichter“ und „Gesteuerter Gleichrichter“.  Unsicher: die Darstellung des\n"
            "gesteuerten Gleichrichters (IEC 60617-6 hat dafür kein eigenes Zeichen; hier mit Steueranschluss).",
))

# ---------------------------------------------------------------- converter (IEC 60617-6)
CONVERTERS = [T("Allgemein", "General", "General", "Generale", "Général"),
              T("Wechselrichter", "Inverter", "Inversor", "Invertitore", "Onduleur"),
              T("Gleichstromumrichter", "DC converter", "Convertidor CC/CC", "Convertitore CC/CC", "Convertisseur continu-continu"),
              T("Frequenzumrichter", "Frequency converter", "Convertidor de frecuencia", "Convertitore di frequenza",
                "Convertisseur de fréquence")]
add(Sym(
    "Converter", "converter", 20, 20,
    T("Umrichter", "Converter", "Convertidor", "Convertitore", "Convertisseur"),
    T("Umrichter nach IEC 60617-6: ein Quadrat mit Diagonale; als Wechselrichter, Gleichstromumrichter (Zerhacker) oder Frequenzumrichter mit den Kennzeichen von Ein- und Ausgang.",
      "Converter to IEC 60617-6: a square with a diagonal; as an inverter, DC converter (chopper) or frequency converter with the marks of input and output.",
      "Convertidor según IEC 60617-6: un cuadrado con diagonal; como inversor, convertidor CC/CC (troceador) o convertidor de frecuencia con las marcas de entrada y salida.",
      "Convertitore secondo IEC 60617-6: un quadrato con diagonale; come invertitore, convertitore CC/CC (chopper) o convertitore di frequenza con i segni di ingresso e uscita.",
      "Convertisseur selon la CEI 60617-6 : un carré avec diagonale ; en onduleur, convertisseur continu-continu (hacheur) ou convertisseur de fréquence avec les signes d'entrée et de sortie."),
    T("Umrichter, Umformer, Konverter, Wechselrichter, Zerhacker, Gleichstromsteller, Frequenzumrichter, IEC 60617-6",
      "converter, inverter, chopper, DC converter, DC/DC, frequency converter, power converter, IEC 60617-6",
      "convertidor, inversor, troceador, convertidor CC/CC, convertidor de frecuencia, convertidor de potencia, IEC 60617-6",
      "convertitore, invertitore, inverter, chopper, convertitore CC/CC, convertitore di frequenza, IEC 60617-6",
      "convertisseur, onduleur, hacheur, convertisseur continu-continu, convertisseur de fréquence, CEI 60617-6"),
    [(0, 10, "L"), (20, 10, "R")],
    [converter_box(),
     dc(*UL, show="OR(User.Kind=1,User.Kind=2)"), tilde(*LR, show="User.Kind=1"), dc(*LR, show="User.Kind=2"),
     f_index(1, *UL, show="User.Kind=3"), f_index(2, *LR, show="User.Kind=3")],
    choices=[Choice("Kind", T("Art", "Kind", "Tipo", "Tipo", "Type"),
                    T("Allgemein, Wechselrichter, Gleichstromumrichter (Zerhacker) oder Frequenzumrichter",
                      "General, inverter, DC converter (chopper) or frequency converter",
                      "General, inversor, convertidor CC/CC (troceador) o convertidor de frecuencia",
                      "Generale, invertitore, convertitore CC/CC (chopper) o convertitore di frequenza",
                      "Général, onduleur, convertisseur continu-continu (hacheur) ou convertisseur de fréquence"),
                    CONVERTERS)],
    comment="Umrichter (IEC 60617-6): Quadrat 16 x 16 mm mit der Diagonale von links unten nach rechts oben, Eingang\n"
            "links, Ausgang rechts.  Art im Kontextmenü: allgemein (nur die Diagonale), Wechselrichter (= oben links,\n"
            "~ unten rechts), Gleichstromumrichter (= und =), Frequenzumrichter (f1 und f2).  Visios „Konverter“ und\n"
            "„Zerhacker“ (ein Zerhacker ist ein Wechselrichter oder Gleichstromsteller).  Unsicher: f1/f2 für den\n"
            "Frequenzumrichter (IEC 60617-10 kennt sie beim Frequenzumsetzer).",
))

# ---------------------------------------------------------------- two-way amplifier (IEC 60617-10)
W4 = "User.Wires=1"
W2 = "User.Wires=0"
add(Sym(
    "Two-way amplifier", "two_way_amplifier", 20, 20,
    T("Zweiwegverstärker", "Two-way amplifier", "Amplificador bidireccional", "Amplificatore bidirezionale", "Amplificateur bidirectionnel"),
    T("Zweiwegverstärker (Zweiweg-Repeater) nach IEC 60617-10: zwei Verstärker gegenläufig; Zweidraht (gemeinsame Anschlüsse) oder Vierdraht (je Richtung ein Paar).",
      "Two-way amplifier (two-way repeater) to IEC 60617-10: two amplifiers in opposite directions; two-wire (common terminals) or four-wire (one pair per direction).",
      "Amplificador bidireccional (repetidor bidireccional) según IEC 60617-10: dos amplificadores en sentidos opuestos; a dos hilos (bornes comunes) o a cuatro hilos (un par por sentido).",
      "Amplificatore bidirezionale (ripetitore bidirezionale) secondo IEC 60617-10: due amplificatori in versi opposti; a due fili (morsetti comuni) o a quattro fili (una coppia per verso).",
      "Amplificateur bidirectionnel (répéteur bidirectionnel) selon la CEI 60617-10 : deux amplificateurs en sens opposés ; à deux fils (bornes communes) ou à quatre fils (une paire par sens)."),
    T("Zweiwegverstärker, Repeater, Zwischenverstärker, Zweidraht, Vierdraht, Leitungsverstärker, IEC 60617-10",
      "two-way amplifier, two-way repeater, repeater, two-wire, four-wire, line amplifier, IEC 60617-10",
      "amplificador bidireccional, repetidor, dos hilos, cuatro hilos, amplificador de línea, IEC 60617-10",
      "amplificatore bidirezionale, ripetitore, due fili, quattro fili, amplificatore di linea, IEC 60617-10",
      "amplificateur bidirectionnel, répéteur, deux fils, quatre fils, amplificateur de ligne, CEI 60617-10"),
    # top left, top right, bottom left, bottom right; two-wire: all four on the middle of their side
    [("raw", "0", "IF(User.Wires=1,Height*0.75,Height*0.5)", "1", "0"),
     ("raw", "Width", "IF(User.Wires=1,Height*0.75,Height*0.5)", "-1", "0"),
     ("raw", "0", "IF(User.Wires=1,Height*0.25,Height*0.5)", "1", "0"),
     ("raw", "Width", "IF(User.Wires=1,Height*0.25,Height*0.5)", "-1", "0")],
    [body((6, 11.5), (14, 15), (6, 18.5)), body((14, 1.5), (6, 5), (14, 8.5)),
     line((3, 15), (6, 15)), line((3, 5), (6, 5)), line((14, 15), (17, 15)), line((14, 5), (17, 5)),
     # two-wire: both directions join on each side
     line((3, 5), (3, 15), show=W2), line((0, 10), (3, 10), show=W2), line((17, 5), (17, 15), show=W2), line((17, 10), (20, 10), show=W2),
     # four-wire: a pair per direction
     line((0, 15), (3, 15), show=W4), line((0, 5), (3, 5), show=W4), line((17, 15), (20, 15), show=W4), line((17, 5), (20, 5), show=W4)],
    choices=[Choice("Wires", T("Leitung", "Line", "Línea", "Linea", "Ligne"),
                    T("Zweidrahtleitung (beide Richtungen auf einem Paar) oder Vierdrahtleitung (je Richtung ein Paar)",
                      "Two-wire line (both directions on one pair) or four-wire line (one pair per direction)",
                      "Línea a dos hilos (ambos sentidos en un par) o a cuatro hilos (un par por sentido)",
                      "Linea a due fili (entrambi i versi su una coppia) o a quattro fili (una coppia per verso)",
                      "Ligne à deux fils (les deux sens sur une paire) ou à quatre fils (une paire par sens)"),
                    [T("Zweidraht", "Two-wire", "Dos hilos", "Due fili", "Deux fils"),
                     T("Vierdraht", "Four-wire", "Cuatro hilos", "Quattro fili", "Quatre fils")])],
    comment="Zweiwegverstärker (IEC 60617-10, Verstärker in beiden Richtungen): Kasten 20 x 20 mm, oben ein Verstärker\n"
            "nach rechts, unten einer nach links (Dreiecke 8 x 7 mm).  Leitung im Kontextmenü: Zweidraht (beide Seiten\n"
            "auf einen Anschluss in der Mitte zusammengeführt; die vier Punkte liegen dort) oder Vierdraht (je Richtung\n"
            "ein Paar, Anschlüsse bei y 5 und 15).  Visios „2-Weg-Repeater“ (zwei Varianten) und „2-Weg-Repeater\n"
            "4-Draht“.  Unsicher: die Zweidrahtform (IEC zeichnet die Gabelschaltung auch als eigenes Zeichen).",
))

# ---------------------------------------------------------------- modulator, demodulator (IEC 60617-10)
add(Sym(
    "Modulator", "modulator", 20, 20,
    T("Modulator, Demodulator", "Modulator, demodulator", "Modulador, demodulador", "Modulatore, demodulatore", "Modulateur, démodulateur"),
    T("Modulator oder Demodulator nach IEC 60617-10: ein Quadrat mit Diagonale, das Signal (~) und die modulierte Hochfrequenz (≈) zu beiden Seiten, der Träger von unten.",
      "Modulator or demodulator to IEC 60617-10: a square with a diagonal, the signal (~) and the modulated high frequency (≈) on either side, the carrier from below.",
      "Modulador o demodulador según IEC 60617-10: un cuadrado con una diagonal, la señal (~) y la alta frecuencia modulada (≈) a cada lado, la portadora desde abajo.",
      "Modulatore o demodulatore secondo IEC 60617-10: un quadrato con una diagonale, il segnale (~) e l'alta frequenza modulata (≈) ai due lati, la portante dal basso.",
      "Modulateur ou démodulateur selon la CEI 60617-10 : un carré avec une diagonale, le signal (~) et la haute fréquence modulée (≈) de part et d'autre, la porteuse par le bas."),
    T("Modulator, Demodulator, Träger, Trägerfrequenz, Modulation, Demodulation, IEC 60617-10",
      "modulator, demodulator, carrier, carrier frequency, modulation, demodulation, IEC 60617-10",
      "modulador, demodulador, portadora, frecuencia portadora, modulación, demodulación, IEC 60617-10",
      "modulatore, demodulatore, portante, frequenza portante, modulazione, demodulazione, IEC 60617-10",
      "modulateur, démodulateur, porteuse, fréquence porteuse, modulation, démodulation, CEI 60617-10"),
    [(0, 10, "L"), (20, 10, "R"), (10, 0, "D")],
    # (JD35) drawn as the modulator of "Vermittlung und Peripherie" (sym_tele2.py), so both stencils agree
    [rect(5, 5, 15, 15), line((5, 5), (15, 15)), line((0, 10), (5, 10)), line((15, 10), (20, 10)), line((10, 0), (10, 5)),
     tilde(8, 12.2, 1.6, 0.8, show="User.Kind=0"), hf(12, 7.8, show="User.Kind=0"),
     hf(8, 12.2, show="User.Kind=1"), tilde(12, 7.8, 1.6, 0.8, show="User.Kind=1")],
    choices=[Choice("Kind", T("Art", "Kind", "Tipo", "Tipo", "Type"),
                    T("Modulator oder Demodulator", "Modulator or demodulator", "Modulador o demodulador", "Modulatore o demodulatore",
                      "Modulateur ou démodulateur"),
                    [T("Modulator", "Modulator", "Modulador", "Modulatore", "Modulateur"),
                     T("Demodulator", "Demodulator", "Demodulador", "Demodulatore", "Démodulateur")])],
    comment="Modulator, Demodulator (IEC 60617-10): ein Quadrat 10 mm mit Diagonale im Kasten 20 x 20 mm wie der\n"
            "Umsetzer, Eingang links, Ausgang rechts, der Träger von unten.  Modulator: das Signal (~) links oben, die\n"
            "Hochfrequenz (≈, IEC 60617-2) rechts unten; Demodulator umgekehrt (Kontextmenü).  Gleich gezeichnet wie\n"
            "der Modulator in „Vermittlung und Peripherie“.  Visios „Demodulator“.  Unsicher: die Form (Umsetzer mit\n"
            "Kennzeichen).",
))

# ---------------------------------------------------------------- phase shifter (IEC 60617-10)
add(Sym(
    "Phase shifter", "phase_shifter", 20, 10,
    T("Phasenschieber", "Phase shifter", "Desfasador", "Sfasatore", "Déphaseur"),
    T("Phasenschieber nach IEC 60617-10: ein Rechteck mit φ; auch einstellbar.",
      "Phase shifter to IEC 60617-10: a rectangle with φ; also variable.",
      "Desfasador según IEC 60617-10: un rectángulo con φ; también ajustable.",
      "Sfasatore secondo IEC 60617-10: un rettangolo con φ; anche regolabile.",
      "Déphaseur selon la CEI 60617-10 : un rectangle avec φ ; aussi réglable."),
    T("Phasenschieber, Phasendrehglied, Phase, Phasenverschiebung, einstellbar, φ, IEC 60617-10",
      "phase shifter, phase-shifting network, phase, phase shift, variable, φ, IEC 60617-10",
      "desfasador, red desfasadora, fase, desfase, ajustable, φ, IEC 60617-10",
      "sfasatore, rete sfasatrice, fase, sfasamento, regolabile, φ, IEC 60617-10",
      "déphaseur, réseau déphaseur, phase, déphasage, réglable, φ, CEI 60617-10"),
    [(0, 5, "L"), (20, 5, "R")],
    # (JD35) the same proportions as the phase shifter of "Hochfrequenz und Wellenleiter" (sym_rf2.py)
    [rect(5, 1.5, 15, 8.5), line((0, 5), (5, 5)), line((15, 5), (20, 5)), text("φ", 10, 5, 4.4),
     arrow((4.4, 0.6), (15.4, 9.6), 1.8, 1.3, show="User.Variable=1")],
    choices=[Choice("Variable", T("Einstellbar", "Variable", "Ajustable", "Regolabile", "Réglable"),
                    T("Phasenverschiebung einstellbar (Pfeil schräg durch)", "Adjustable phase shift (an arrow across)",
                      "Desfase ajustable (flecha oblicua)", "Sfasamento regolabile (freccia obliqua)", "Déphasage réglable (flèche oblique)"),
                    None, 0, T("Einstellbar", "Variable", "Ajustable", "Regolabile", "Réglable"))],
    comment="Phasenschieber (IEC 60617-10): Rechteck 10 x 7 mm mit φ, Eingang links, Ausgang rechts; einstellbar\n"
            "(Kontextmenü) mit dem Pfeil der Einstellbarkeit (IEC 60617-2) schräg durch.  Gleich gezeichnet wie der\n"
            "Phasenschieber in „Hochfrequenz und Wellenleiter“.  Visios „Phasenschieber“.",
))

# ---------------------------------------------------------------- heating element (IEC 60617)
add(Sym(
    "Heating element", "heating_element", 20, 10,
    T("Heizelement", "Heating element", "Elemento calefactor", "Elemento riscaldante", "Élément chauffant"),
    T("Heizelement nach IEC 60617: das Widerstandsrechteck, durch Querstriche unterteilt.",
      "Heating element to IEC 60617: the resistor rectangle divided by cross strokes.",
      "Elemento calefactor según IEC 60617: el rectángulo de resistencia dividido por trazos transversales.",
      "Elemento riscaldante secondo IEC 60617: il rettangolo del resistore diviso da tratti trasversali.",
      "Élément chauffant selon la CEI 60617 : le rectangle de résistance divisé par des traits transversaux."),
    T("Heizelement, Heizwiderstand, Heizung, Wärmequelle, Heizstab, Heizleiter, IEC 60617",
      "heating element, heater, heating resistor, heat source, heating rod, IEC 60617",
      "elemento calefactor, calefactor, resistencia calefactora, fuente de calor, IEC 60617",
      "elemento riscaldante, riscaldatore, resistenza riscaldante, fonte di calore, IEC 60617",
      "élément chauffant, chauffage, résistance chauffante, source de chaleur, CEI 60617"),
    [(0, 5, "L"), (20, 5, "R")],
    [rect(5, 3, 15, 7), line((0, 5), (5, 5)), line((15, 5), (20, 5)),
     line((7.5, 3), (7.5, 7)), line((10, 3), (10, 7)), line((12.5, 3), (12.5, 7))],
    comment="Heizelement (IEC 60617): das Widerstandsrechteck 10 x 4 mm, durch drei Querstriche in vier Felder\n"
            "geteilt.  Visios „Wärmequelle“.  Unsicher: die Zahl der Querstriche.",
))

# ---------------------------------------------------------------- proximity sensor (IEC 60617-7)
add(Sym(
    "Proximity sensor", "proximity_sensor", 20, 10,
    T("Näherungssensor", "Proximity sensor", "Sensor de proximidad", "Sensore di prossimità", "Capteur de proximité"),
    T("Näherungssensor nach IEC 60617-7: ein Kasten mit der Raute der Annäherung.",
      "Proximity sensor to IEC 60617-7: a box with the rhombus of proximity.",
      "Sensor de proximidad según IEC 60617-7: un recuadro con el rombo de proximidad.",
      "Sensore di prossimità secondo IEC 60617-7: un riquadro con il rombo della prossimità.",
      "Capteur de proximité selon la CEI 60617-7 : un cadre avec le losange de proximité."),
    T("Näherungssensor, Näherungsinitiator, Initiator, berührungslos, induktiv, kapazitiv, Sensor, IEC 60617-7",
      "proximity sensor, proximity detector, non-contact, inductive, capacitive, sensor, IEC 60617-7",
      "sensor de proximidad, detector de proximidad, sin contacto, inductivo, capacitivo, sensor, IEC 60617-7",
      "sensore di prossimità, rilevatore di prossimità, senza contatto, induttivo, capacitivo, sensore, IEC 60617-7",
      "capteur de proximité, détecteur de proximité, sans contact, inductif, capacitif, capteur, CEI 60617-7"),
    [(0, 5, "L"), (20, 5, "R")],
    [rect(5, 1, 15, 9), line((0, 5), (5, 5)), line((15, 5), (20, 5)),
     line((10, 8.2), (13.2, 5), (10, 1.8), (6.8, 5), (10, 8.2))],
    comment="Näherungssensor (IEC 60617-7): Rechteck 10 x 8 mm mit der Raute der Annäherung (wie bei den\n"
            "Näherungsschaltern in Schalter und Relais), Anschlüsse links und rechts.  Visios „Näherungssensor“.\n"
            "Unsicher: die Lage der Raute im Kasten.",
))

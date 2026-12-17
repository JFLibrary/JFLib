# sym_assy.py -- (JD35) the symbols of "Baugruppen (Elektro)" (stencils/elec_assemblies, SH-058) for
# make_electrical.py, first part (probe sheet): amplifier after IEC 60617-10 and the bridge rectifier
# after IEC 60617-6 in their DIN EN form (F14), drawn anew; no IEEE 315 forms.  Coordinates in mm inside
# the box (x right, y up); boxes multiples of 10 mm, terminals on the 5 mm grid.

from make_electrical import T, Sym, Choice, line, rect, body
from strokes import text

SYMBOLS = []
CAT = "Electrical;Assembly"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


# ---------------------------------------------------------------- amplifier (10-15-01)
add(Sym(
    "Amplifier", "amplifier", 20, 10,
    T("Verstärker", "Amplifier", "Amplificador", "Amplificatore", "Amplificateur"),
    T("Verstärker (Ein-Weg-Verstärker) nach IEC 60617-10: ein Dreieck, die Spitze in Signalrichtung; auch einstellbar oder mit Umgehung.",
      "Amplifier (one-way repeater) to IEC 60617-10: a triangle, its point in the direction of the signal; also variable or with a bypass.",
      "Amplificador (repetidor unidireccional) según IEC 60617-10: un triángulo con la punta en el sentido de la señal; también ajustable o con derivación.",
      "Amplificatore (ripetitore unidirezionale) secondo IEC 60617-10: un triangolo con la punta nel verso del segnale; anche regolabile o con bypass.",
      "Amplificateur (répéteur unidirectionnel) selon la CEI 60617-10 : un triangle, la pointe dans le sens du signal ; aussi réglable ou avec dérivation."),
    T("Verstärker, Repeater, Ein-Weg-Verstärker, Dreieck, einstellbar, Umgehung, IEC 60617-10",
      "amplifier, repeater, one-way repeater, triangle, variable gain, bypass, IEC 60617-10",
      "amplificador, repetidor, repetidor unidireccional, triángulo, ganancia ajustable, derivación, IEC 60617-10",
      "amplificatore, ripetitore, ripetitore unidirezionale, triangolo, guadagno regolabile, bypass, IEC 60617-10",
      "amplificateur, répéteur, répéteur unidirectionnel, triangle, gain réglable, dérivation, CEI 60617-10"),
    [(0, 5, "L"), (20, 5, "R")],
    [body((5, 0.8), (15, 5), (5, 9.2)), line((0, 5), (5, 5)), line((15, 5), (20, 5)),
     line((4.5, 0.6), (13.6, 9.4), show="User.Variable=1"), line((12.2, 9.6), (13.6, 9.4), (13.4, 8.0), show="User.Variable=1"),
     # (JD35) the bypass: from the input lead down to the bottom edge, under the triangle, up to the output lead
     line((2.5, 5), (2.5, 0), (17.5, 0), (17.5, 5), show="User.Bypass=1")],
    choices=[Choice("Variable", T("Einstellbar", "Variable", "Ajustable", "Regolabile", "Réglable"),
                    T("Verstärkung einstellbar (Pfeil schräg durch)", "Adjustable gain (an arrow across)", "Ganancia ajustable (flecha oblicua)",
                      "Guadagno regolabile (freccia obliqua)", "Gain réglable (flèche oblique)"),
                    None, 0, T("Einstellbar", "Variable", "Ajustable", "Regolabile", "Réglable")),
             Choice("Bypass", T("Umgehung", "Bypass", "Derivación", "Bypass", "Dérivation"),
                    T("Mit Umgehungsweg (Leitung um den Verstärker herum)", "With a bypass path (a line around the amplifier)",
                      "Con vía de derivación (una línea alrededor del amplificador)", "Con percorso di bypass (una linea intorno all'amplificatore)",
                      "Avec voie de dérivation (une ligne autour de l'amplificateur)"),
                    None, 0, T("Umgehung", "Bypass", "Derivación", "Bypass", "Dérivation"))],
    comment="Verstärker (IEC 60617-10, Übertragungstechnik): Dreieck 10 x 8,4 mm, die Spitze in Signalrichtung;\n"
            "einstellbar (Kontextmenü) mit dem Pfeil schräg durch; mit Umgehung (Kontextmenü, JD35) läuft eine\n"
            "Leitung vom Eingang unter dem Dreieck zum Ausgang.  Visios „Verstärker“, „A. veränd. Verstärker“,\n"
            "„1-Weg-Repeater“ (der Verstärker ist der Ein-Weg-Verstärker) und „Verstärker mit Umgehung“.  Unsicher:\n"
            "die Umgehung (in IEC 60617-10 aus Verstärker und Leitung zusammengesetzt, kein eigenes Zeichen).",
))

# ---------------------------------------------------------------- bridge rectifier (06-14-07)
add(Sym(
    "Bridge rectifier", "bridge_rectifier", 20, 20,
    T("Brückengleichrichter", "Bridge rectifier", "Puente rectificador", "Ponte raddrizzatore", "Pont redresseur"),
    T("Gleichrichter in Brückenschaltung nach IEC 60617-6: eine Raute mit der Diode; Wechselstrom oben und unten, Gleichstrom links (−) und rechts (+).",
      "Rectifier in bridge connection to IEC 60617-6: a diamond with the diode; AC at the top and bottom, DC on the left (−) and right (+).",
      "Rectificador en puente según IEC 60617-6: un rombo con el diodo; alterna arriba y abajo, continua a la izquierda (−) y a la derecha (+).",
      "Raddrizzatore a ponte secondo IEC 60617-6: un rombo con il diodo; alternata in alto e in basso, continua a sinistra (−) e a destra (+).",
      "Redresseur en pont selon la CEI 60617-6 : un losange avec la diode ; alternatif en haut et en bas, continu à gauche (−) et à droite (+)."),
    T("Brückengleichrichter, Gleichrichter, Graetz-Brücke, Brückenschaltung, Gleichrichterbrücke, IEC 60617-6",
      "bridge rectifier, rectifier, Graetz bridge, full-wave, diode bridge, IEC 60617-6",
      "puente rectificador, rectificador, puente de Graetz, onda completa, IEC 60617-6",
      "ponte raddrizzatore, raddrizzatore, ponte di Graetz, onda intera, IEC 60617-6",
      "pont redresseur, redresseur, pont de Graetz, double alternance, CEI 60617-6"),
    # the corners without a direction: a wire may come from any side (the diamond has no edge there)
    [(10, 20, "C"), (10, 0, "C"), (0, 10, "C"), (20, 10, "C")],
    [body((10, 19), (19, 10), (10, 1), (1, 10)),
     # the diode only as an outline: a second filled figure inside the diamond would be a hole (Visio
     # fills the sections of a shape together, even-odd)
     line((7.4, 7), (7.4, 13), (12.6, 10), (7.4, 7)), line((12.6, 7), (12.6, 13)), line((1, 10), (7.4, 10)), line((12.6, 10), (19, 10)),
     line((10, 20), (10, 19)), line((10, 0), (10, 1)), line((0, 10), (1, 10)), line((19, 10), (20, 10))],
    comment="Gleichrichter in Brückenschaltung (IEC 60617-6, Umrichter): eine Raute 18 x 18 mm mit dem Diodenzeichen\n"
            "in Durchlassrichtung nach rechts; Wechselstromanschlüsse oben und unten, Gleichstrom links (−) und\n"
            "rechts (+).  Visios „Brückengleichrichter“.",
))

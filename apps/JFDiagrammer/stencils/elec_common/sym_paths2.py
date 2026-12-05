# sym_paths2.py -- (JD35) the symbols of "Leitungen und Übertragungswege" (stencils/elec_paths, SH-075)
# for make_electrical.py, second part: kinds of conductors after IEC 60617-3 and the marking of neutral
# and protective conductors after IEC 60617-11, DIN EN form (F14), drawn anew, as straight 1D lines
# (kind "line1d", as sym_paths.py): the ends glue to terminals, the marks sit in the middle of the line
# and keep their size when the line grows.  Visio's SH-075 has no material; the list follows IEC.
#
# Left out: underground and overhead lines of IEC 60617-11 (the forms are not certain enough to draw).

from make_electrical import T, Sym, Choice, Item, Path, line, circle, ink, path, n
from strokes import text
from blocks import LANG_NUM
from sym_paths import mid, conductor, stroke, H, Y

SYMBOLS = []
CAT = "Electrical;Conductor"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def r3(v):
    return round(v, 3)


def broken(a, show=None):
    """the conductor with a gap of 2a mm in its middle (the mark fills it)"""
    return [Item("line", Path([("M", 0, Y), ("L", f"Width*0.5-Height*{n(a / H)}", Y)]), show),
            Item("line", Path([("M", f"Width*0.5+Height*{n(a / H)}", Y), ("L", "Width", Y)]), show)]


# ---------------------------------------------------------------- conductor (IEC 60617-3, planned: IEC 60617-11)
add(Sym(
    "Conductor", "conductor", 20, H,
    T("Leiter", "Conductor", "Conductor", "Conduttore", "Conducteur"),
    T("Leiter (Leitung) nach IEC 60617-3 als gerade Linie zwischen zwei Anschlüssen; geplant gestrichelt (IEC 60617-11).",
      "Conductor (line) to IEC 60617-3 as a straight line between two terminals; dashed when planned (IEC 60617-11).",
      "Conductor (línea) según IEC 60617-3 como línea recta entre dos terminales; discontinuo si está previsto (IEC 60617-11).",
      "Conduttore (linea) secondo IEC 60617-3 come linea retta tra due terminali; tratteggiato se previsto (IEC 60617-11).",
      "Conducteur (ligne) selon la CEI 60617-3 en ligne droite entre deux bornes ; en tirets s'il est prévu (CEI 60617-11)."),
    T("Leiter, Leitung, Verbindung, gerade, geplant, künftig, gestrichelt, IEC 60617-3",
      "conductor, line, connection, straight, planned, future, dashed, IEC 60617-3",
      "conductor, línea, conexión, recta, prevista, futura, IEC 60617-3",
      "conduttore, linea, collegamento, diritta, prevista, futura, IEC 60617-3",
      "conducteur, ligne, liaison, droite, prévue, future, CEI 60617-3"),
    [], [conductor()], kind="line1d", objtype=0,
    choices=[Choice("Status", T("Zustand", "Status", "Estado", "Stato", "État"),
                    T("Vorhanden oder geplant (künftig, gestrichelt)", "Existing or planned (future, dashed)",
                      "Existente o prevista (futura, discontinua)", "Esistente o prevista (futura, tratteggiata)",
                      "Existante ou prévue (future, en tirets)"),
                    [T("Vorhanden", "Existing", "Existente", "Esistente", "Existante"),
                     T("Geplant", "Planned", "Prevista", "Prevista", "Prévue")])],
    extra_shape=["# geplant (künftig): gestrichelt", "LinePattern = IF(User.Status=1,2,1)"],
    comment="Leiter (IEC 60617-3): eine gerade Linie (1D, die Enden kleben an Anschlüssen), ohne Kennzeichen.  Zustand\n"
            "im Kontextmenü: vorhanden oder geplant (künftige Leitung, IEC 60617-11: gestrichelt, LinePattern 2).",
))

# ---------------------------------------------------------------- twisted conductors (IEC 60617-3)
twist = broken(4) + mid([path([("M", -4, Y), ("A", 0, Y, -2, Y + 1.6), ("A", 4, Y, 2, Y - 1.6)]),
                         path([("M", -4, Y), ("A", 0, Y, -2, Y - 1.6), ("A", 4, Y, 2, Y + 1.6)])])
add(Sym(
    "Twisted conductors", "twisted_conductors", 20, H,
    T("Verdrillte Leiter", "Twisted conductors", "Conductores trenzados", "Conduttori cordati", "Conducteurs torsadés"),
    T("Verdrillte Leiter nach IEC 60617-3: zwei Adern, die sich in der Mitte der Linie umeinander winden; die Enden kleben an Anschlüssen.",
      "Twisted conductors to IEC 60617-3: two cores winding round each other in the middle of the line; the ends glue to terminals.",
      "Conductores trenzados según IEC 60617-3: dos hilos que se enrollan uno en otro en el centro de la línea; los extremos se pegan a los terminales.",
      "Conduttori cordati secondo IEC 60617-3: due anime avvolte l'una sull'altra al centro della linea; le estremità si incollano ai terminali.",
      "Conducteurs torsadés selon la CEI 60617-3 : deux âmes enroulées l'une sur l'autre au milieu de la ligne ; les extrémités se collent aux bornes."),
    T("verdrillt, verdrillte Leitung, Twisted Pair, Paar, Adernpaar, IEC 60617-3",
      "twisted, twisted pair, twisted conductors, pair, IEC 60617-3",
      "trenzado, par trenzado, conductores trenzados, par, IEC 60617-3",
      "cordato, doppino, coppia ritorta, conduttori cordati, IEC 60617-3",
      "torsadé, paire torsadée, conducteurs torsadés, paire, CEI 60617-3"),
    [], twist, kind="line1d", objtype=0,
    comment="Verdrillte Leiter (IEC 60617-3): die Linie mit zwei Adern, die sich in der Mitte auf 8 mm zweimal\n"
            "kreuzen (Bögen 1,6 mm hoch); dort ist die Linie unterbrochen.  Unsicher: die genaue Normform.",
))

# ---------------------------------------------------------------- conductors in a cable (IEC 60617-3)
CX = -3.0   # the strokes of the number of conductors left of the middle, the cable's loop right of it
LX = 3.0
cable = [conductor()]
for k in range(2, 10):
    if k <= 5:
        for j in range(k):
            cable.append(stroke(r3(CX + (j - (k - 1) / 2) * 1.6), show=f"AND(User.Form=0,User.N={k})"))
    cable += text(str(k), CX + 2.1, Y + 1.75, 2.2, "l", show=f"AND(OR(User.Form=1,User.N>5),User.N={k})")
cable.append(stroke(CX, show="OR(User.Form=1,User.N>5)"))
# the loop: an oval 2.2 x 5 mm round the line
cable.append(path([("M", LX - 1.1, Y - 1.4), ("L", LX - 1.1, Y + 1.4), ("A", LX + 1.1, Y + 1.4, LX, Y + 2.5),
                   ("L", LX + 1.1, Y - 1.4), ("A", LX - 1.1, Y - 1.4, LX, Y - 2.5)]))
add(Sym(
    "Conductors in a cable", "cable_conductors", 20, H,
    T("Leiter in einem Kabel", "Conductors in a cable", "Conductores en un cable", "Conduttori in un cavo", "Conducteurs dans un câble"),
    T("Leiter in einem Kabel nach IEC 60617-3: die Schlaufe des Kabels um die Linie und die Zahl der Leiter als Striche oder Zahl.",
      "Conductors in a cable to IEC 60617-3: the cable's loop round the line and the number of conductors as strokes or a number.",
      "Conductores en un cable según IEC 60617-3: el lazo del cable alrededor de la línea y el número de conductores en trazos o cifra.",
      "Conduttori in un cavo secondo IEC 60617-3: l'anello del cavo intorno alla linea e il numero di conduttori come tratti o cifra.",
      "Conducteurs dans un câble selon la CEI 60617-3 : la boucle du câble autour de la ligne et le nombre de conducteurs en traits ou en chiffre."),
    T("Kabel, Leiter in einem Kabel, mehradrig, Adern, Kabel mit n Leitern, IEC 60617-3",
      "cable, conductors in a cable, multicore, cores, multi-conductor cable, IEC 60617-3",
      "cable, conductores en un cable, multipolar, hilos, IEC 60617-3",
      "cavo, conduttori in un cavo, multipolare, anime, IEC 60617-3",
      "câble, conducteurs dans un câble, multiconducteur, âmes, CEI 60617-3"),
    [], [cable[0]] + mid(cable[1:]), kind="line1d", objtype=0,
    choices=[Choice("Conductors", T("Leiter", "Conductors", "Conductores", "Conduttori", "Conducteurs"),
                    T("Anzahl der Leiter im Kabel", "Number of conductors in the cable", "Número de conductores en el cable",
                      "Numero di conduttori nel cavo", "Nombre de conducteurs dans le câble"),
                    [LANG_NUM(str(v)) for v in range(2, 10)], 1),
             Choice("Form", T("Darstellung", "Form", "Representación", "Rappresentazione", "Représentation"),
                    T("Je Leiter ein Strich (bis 5) oder ein Strich mit der Zahl", "A stroke per conductor (up to 5) or one stroke with the number",
                      "Un trazo por conductor (hasta 5) o un trazo con el número", "Un tratto per conduttore (fino a 5) o un tratto con il numero",
                      "Un trait par conducteur (jusqu'à 5) ou un trait avec le nombre"),
                    [T("Striche", "Strokes", "Trazos", "Tratti", "Traits"), T("Zahl", "Number", "Número", "Numero", "Nombre")])],
    extra_user=["N:  Value = User.Conductors+2"],
    comment="Leiter in einem Kabel (IEC 60617-3, einpolig): die Linie mit der Schlaufe des Kabels (Oval 2,2 x 5 mm)\n"
            "rechts der Mitte und links davon die Leiterzahl wie bei der Leitergruppe (Schrägstriche bis 5, sonst ein\n"
            "Strich mit der Zahl).  Leiterzahl 2-9 und Darstellung im Kontextmenü, voreingestellt 3 Striche.  Unsicher:\n"
            "die Schlaufe in einpoliger Darstellung (IEC zeigt sie um mehrere Linien).",
))

# ---------------------------------------------------------------- coaxial pair (IEC 60617-3)
add(Sym(
    "Coaxial pair", "coaxial_pair", 20, H,
    T("Koaxialleitung", "Coaxial pair", "Par coaxial", "Coppia coassiale", "Paire coaxiale"),
    T("Koaxialleitung nach IEC 60617-3: der Innenleiter durch den Kreis des Außenleiters, der Außenleiter als Tangente.",
      "Coaxial pair to IEC 60617-3: the inner conductor through the circle of the outer conductor, the outer conductor as a tangent.",
      "Par coaxial según IEC 60617-3: el conductor interior a través del círculo del exterior, el exterior como tangente.",
      "Coppia coassiale secondo IEC 60617-3: il conduttore interno attraverso il cerchio dell'esterno, l'esterno come tangente.",
      "Paire coaxiale selon la CEI 60617-3 : le conducteur intérieur à travers le cercle du conducteur extérieur, celui-ci en tangente."),
    T("Koaxialleitung, Koaxialkabel, Koax, Außenleiter, Innenleiter, HF-Leitung, IEC 60617-3",
      "coaxial pair, coaxial cable, coax, outer conductor, inner conductor, RF line, IEC 60617-3",
      "par coaxial, cable coaxial, coaxial, conductor exterior, línea RF, IEC 60617-3",
      "coppia coassiale, cavo coassiale, coassiale, conduttore esterno, linea RF, IEC 60617-3",
      "paire coaxiale, câble coaxial, coaxial, conducteur extérieur, ligne HF, CEI 60617-3"),
    [], [conductor()] + mid([circle(0, Y, 2.0, kind="line"),
                             line((0, Y - 2), (4.5, Y - 2), show="User.Outer=0"),
                             line((-4.5, Y - 2), (4.5, Y - 2), show="User.Outer=1")]),
    kind="line1d", objtype=0,
    choices=[Choice("Outer", T("Außenleiter", "Outer conductor", "Conductor exterior", "Conduttore esterno", "Conducteur extérieur"),
                    T("Tangente des Außenleiters nach einer Seite oder nach beiden", "The outer conductor's tangent to one side or to both",
                      "La tangente del conductor exterior hacia un lado o hacia ambos", "La tangente del conduttore esterno verso un lato o entrambi",
                      "La tangente du conducteur extérieur d'un côté ou des deux"),
                    [T("Einseitig", "One side", "Un lado", "Un lato", "Un côté"),
                     T("Beidseitig", "Both sides", "Ambos lados", "Entrambi i lati", "Deux côtés")], 1)],
    comment="Koaxialleitung, Koaxialpaar (IEC 60617-3): die Linie (Innenleiter) durch einen Kreis 4 mm, der Außenleiter\n"
            "als Tangente unten am Kreis, 4,5 mm nach beiden Seiten (voreingestellt) oder nur nach rechts\n"
            "(Kontextmenü).",
))

# ---------------------------------------------------------------- flexible conductor (IEC 60617-3)
wave = broken(4) + mid([path([("M", -4, Y), ("A", -2, Y, -3, Y + 1), ("A", 0, Y, -1, Y - 1), ("A", 2, Y, 1, Y + 1),
                              ("A", 4, Y, 3, Y - 1)])])
add(Sym(
    "Flexible conductor", "flexible_conductor", 20, H,
    T("Flexible Leitung", "Flexible conductor", "Conductor flexible", "Conduttore flessibile", "Conducteur souple"),
    T("Flexible (bewegliche) Leitung nach IEC 60617-3: die Linie mit einer Welle in der Mitte; die Enden kleben an Anschlüssen.",
      "Flexible conductor to IEC 60617-3: the line with a wave in its middle; the ends glue to terminals.",
      "Conductor flexible según IEC 60617-3: la línea con una onda en el centro; los extremos se pegan a los terminales.",
      "Conduttore flessibile secondo IEC 60617-3: la linea con un'onda al centro; le estremità si incollano ai terminali.",
      "Conducteur souple selon la CEI 60617-3 : la ligne avec une onde au milieu ; les extrémités se collent aux bornes."),
    T("flexibel, flexible Leitung, bewegliche Leitung, Litze, Anschlussleitung, IEC 60617-3",
      "flexible, flexible conductor, flexible lead, cord, stranded, IEC 60617-3",
      "flexible, conductor flexible, cordón, cable flexible, IEC 60617-3",
      "flessibile, conduttore flessibile, cordone, cavo flessibile, IEC 60617-3",
      "souple, conducteur souple, cordon, câble souple, CEI 60617-3"),
    [], wave, kind="line1d", objtype=0,
    comment="Flexible Leitung (IEC 60617-3): die Linie mit einer Welle (vier Halbkreise 2 mm) in der Mitte, dort\n"
            "unterbrochen.  Unsicher: die genaue Normform.",
))

# ---------------------------------------------------------------- busbar
add(Sym(
    "Busbar", "busbar", 20, H,
    T("Sammelschiene", "Busbar", "Barra colectora", "Sbarra collettrice", "Jeu de barres"),
    T("Sammelschiene: ein voller, breiter Strich in der Linienfarbe; die Enden kleben an Anschlüssen.",
      "Busbar: a solid, wide bar in the line colour; the ends glue to terminals.",
      "Barra colectora: una barra ancha y llena del color de la línea; los extremos se pegan a los terminales.",
      "Sbarra collettrice: una barra larga e piena nel colore della linea; le estremità si incollano ai terminali.",
      "Jeu de barres : une barre large et pleine dans la couleur du trait ; les extrémités se collent aux bornes."),
    T("Sammelschiene, Schiene, Stromschiene, Verteilung, Schaltanlage, einpolig",
      "busbar, bus, bus bar, distribution, switchgear, single-line",
      "barra colectora, barra, embarrado, distribución, aparamenta",
      "sbarra collettrice, sbarra, distribuzione, quadro, unifilare",
      "jeu de barres, barre, distribution, appareillage, unifilaire"),
    [], [conductor(), ink((0, 2.3), ("Width", 2.3), ("Width", 3.7), (0, 3.7))], kind="line1d", objtype=0,
    comment="Sammelschiene: ein voller Balken 1,4 mm breit über die ganze Länge (Teil Ink, in der Linienfarbe), wie in\n"
            "einpoligen Übersichtsschaltplänen üblich.  Unsicher: eine eigene Form in IEC 60617 (dort wird die\n"
            "Sammelschiene meist als breite Linie gezeichnet).",
))


# ---------------------------------------------------------------- conductor marking N, PE, PEN (IEC 60617-11)
def mark(kind, dx, show):
    """the mark of one conductor across the line at dx: "L" a stroke, "N" with a small circle at its top
    end, "PE" with a cross bar at its top end, "PEN" with both (the circle on the stroke below the bar)"""
    out = [stroke(dx, show=show)]
    top = (dx + 0.9, Y + 1.8)
    u = (0.4472, 0.8944)
    v = (-0.8944, 0.4472)
    if kind in ("N",):
        out.append(circle(r3(top[0] + 0.5 * u[0]), r3(top[1] + 0.5 * u[1]), 0.5, kind="line", show=show))
    if kind in ("PE", "PEN"):
        out.append(line((r3(top[0] - 0.7 * v[0]), r3(top[1] - 0.7 * v[1])), (r3(top[0] + 0.7 * v[0]), r3(top[1] + 0.7 * v[1])), show=show))
    if kind == "PEN":
        out.append(circle(r3(top[0] - 0.95 * u[0]), r3(top[1] - 0.95 * u[1]), 0.45, kind="line", show=show))
    return out


KINDS = [[], ["N"], ["PE"], ["N", "PE"], ["PEN"]]
marks = []
for p in range(4):
    for k, extra in enumerate(KINDS):
        seq = ["L"] * p + extra
        m = len(seq)
        for j, kind in enumerate(seq):
            marks += mark(kind, r3((j - (m - 1) / 2) * 1.8), f"AND(User.Phases={p},User.Kind={k})")
add(Sym(
    "Conductor marking", "conductor_marking", 20, H,
    T("Leiterkennzeichnung (N, PE)", "Conductor marking (N, PE)", "Marcado de conductores (N, PE)", "Marcatura dei conduttori (N, PE)",
      "Repérage des conducteurs (N, PE)"),
    T("Leitung mit Außen-, Neutral- und Schutzleiter nach IEC 60617-11: Striche für die Außenleiter, N mit Kreis, PE mit Querstrich, PEN mit beidem.",
      "Line with phase, neutral and protective conductors to IEC 60617-11: strokes for the phases, N with a circle, PE with a cross bar, PEN with both.",
      "Línea con conductores de fase, neutro y protección según IEC 60617-11: trazos para las fases, N con círculo, PE con travesaño, PEN con ambos.",
      "Linea con conduttori di fase, neutro e protezione secondo IEC 60617-11: tratti per le fasi, N con cerchio, PE con traversino, PEN con entrambi.",
      "Ligne avec conducteurs de phase, neutre et de protection selon la CEI 60617-11 : traits pour les phases, N avec cercle, PE avec barre, PEN avec les deux."),
    T("Neutralleiter, Schutzleiter, PEN, N, PE, Außenleiter, Installationsleitung, IEC 60617-11",
      "neutral conductor, protective conductor, PEN, N, PE, phase conductor, wiring, IEC 60617-11",
      "neutro, conductor de protección, PEN, N, PE, fase, IEC 60617-11",
      "neutro, conduttore di protezione, PEN, N, PE, fase, IEC 60617-11",
      "neutre, conducteur de protection, PEN, N, PE, phase, CEI 60617-11"),
    [], [conductor()] + mid(marks), kind="line1d", objtype=0,
    choices=[Choice("Phases", T("Außenleiter", "Phases", "Fases", "Fasi", "Phases"),
                    T("Anzahl der Außenleiter (L1-L3)", "Number of phase conductors (L1-L3)", "Número de conductores de fase (L1-L3)",
                      "Numero di conduttori di fase (L1-L3)", "Nombre de conducteurs de phase (L1-L3)"),
                    [LANG_NUM(str(v)) for v in range(0, 4)], 1),
             Choice("Kind", T("N und PE", "N and PE", "N y PE", "N e PE", "N et PE"),
                    T("Neutral- und Schutzleiter: keiner, N, PE, N und PE getrennt oder PEN", "Neutral and protective conductor: none, N, PE, N and PE separate, or PEN",
                      "Neutro y protección: ninguno, N, PE, N y PE separados o PEN", "Neutro e protezione: nessuno, N, PE, N e PE separati o PEN",
                      "Neutre et protection : aucun, N, PE, N et PE séparés ou PEN"),
                    [T("Keiner", "None", "Ninguno", "Nessuno", "Aucun"), LANG_NUM("N"), LANG_NUM("PE"),
                     T("N und PE", "N and PE", "N y PE", "N e PE", "N et PE"), LANG_NUM("PEN")], 3)],
    comment="Leiterkennzeichnung (IEC 60617-11, Installationspläne): die Linie mit je einem Schrägstrich für jeden\n"
            "Leiter, 1,8 mm auseinander in der Mitte; der Neutralleiter mit einem kleinen Kreis am oberen Ende, der\n"
            "Schutzleiter mit einem Querstrich, PEN mit Querstrich und Kreis darunter.  Außenleiter 0-3 und N/PE im\n"
            "Kontextmenü, voreingestellt L, N, PE.  Unsicher: die Form des PEN-Zeichens.",
))

# ---------------------------------------------------------------- change of phase sequence (IEC 60617-3)
swap = broken(3) + mid([line((-3, Y), (-2, Y + 1.2), (2, Y - 1.2), (3, Y)), line((-3, Y), (-2, Y - 1.2), (2, Y + 1.2), (3, Y))])
add(Sym(
    "Phase sequence change", "phase_sequence_change", 20, H,
    T("Vertauschung der Phasenfolge", "Phase sequence change", "Cambio de secuencia de fases", "Inversione della sequenza delle fasi",
      "Inversion de l'ordre des phases"),
    T("Vertauschung von Leitern (Änderung der Phasenfolge) nach IEC 60617-3: zwei Leiter kreuzen sich in der Mitte der Linie.",
      "Interchange of conductors (change of phase sequence) to IEC 60617-3: two conductors cross in the middle of the line.",
      "Intercambio de conductores (cambio de secuencia de fases) según IEC 60617-3: dos conductores se cruzan en el centro de la línea.",
      "Scambio di conduttori (cambio della sequenza delle fasi) secondo IEC 60617-3: due conduttori si incrociano al centro della linea.",
      "Permutation de conducteurs (changement de l'ordre des phases) selon la CEI 60617-3 : deux conducteurs se croisent au milieu de la ligne."),
    T("Phasenfolge, Phasentausch, Leitervertauschung, Drehfeld, Drehrichtung, IEC 60617-3",
      "phase sequence, phase swap, interchange of conductors, rotating field, direction of rotation, IEC 60617-3",
      "secuencia de fases, intercambio de fases, intercambio de conductores, campo giratorio, IEC 60617-3",
      "sequenza delle fasi, scambio delle fasi, scambio dei conduttori, campo rotante, IEC 60617-3",
      "ordre des phases, permutation, champ tournant, sens de rotation, CEI 60617-3"),
    [], swap, kind="line1d", objtype=0,
    comment="Vertauschung von Leitern, Änderung der Phasenfolge (IEC 60617-3): die Linie teilt sich in der Mitte auf\n"
            "6 mm in zwei Leiter, die sich kreuzen.  Unsicher: die einpolige Normform.",
))

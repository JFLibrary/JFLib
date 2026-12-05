# sym_trafo2.py -- (JD35) the symbols of "Transformatoren und Wicklungen" (stencils/elec_transformers,
# SH-072) for make_electrical.py, second part: core, winding, reactor, transductor, three-winding
# transformer, autotransformer, variable transformer and current transformer after IEC 60617-6 (cores
# and windings IEC 60617-4) in its DIN EN form (F14), drawn anew.  Where IEC 60617-6 has a circle form
# (form 1, single-line) and a winding form (form 2), both are a choice of one master; both stand upright
# like the probe's "Transformer (circles)": the primary at the top, the secondary at the bottom, the
# windings of form 2 bulge towards the core between them.  Connection points that only form 2 has lie on
# the terminals of form 1 while the circles are shown.  Coordinates in mm inside the box (x right, y up);
# boxes multiples of 10 mm, terminals on the 5 mm grid.
#
# Left out (no counterpart in IEC 60617): Visio's "Koaxiale Drossel", "Außenspule" and "Linearkoppler"
# (a linear coupler is an air-core transformer: "Transformer" without its core).  A voltage transformer
# is drawn as a transformer in IEC 60617-6: "Transformer", "Transformer (circles)" and, with three
# windings, "Transformer (three windings)".

from make_electrical import T, Sym, Choice, line, circle, path, arrow, humps
from sym_trafo import vhumps, r3

SYMBOLS = []
CAT = "Electrical;Transformer"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


FORM_LABEL = T("Darstellung", "Form", "Representación", "Rappresentazione", "Représentation")
FORM_PROMPT = T("Kreisform (Form 1, einpolig) oder Wicklungsform (Form 2)", "Circle form (form 1, single-line) or winding form (form 2)",
                "Forma de círculos (forma 1, unifilar) o de devanados (forma 2)", "Forma a cerchi (forma 1, unifilare) o ad avvolgimenti (forma 2)",
                "Forme à cercles (forme 1, unifilaire) ou à enroulements (forme 2)")
CIRCLES = T("Kreisform", "Circles", "Círculos", "Cerchi", "Cercles")
WINDINGS = T("Wicklungsform", "Windings", "Devanados", "Avvolgimenti", "Enroulements")


def form(default=0):
    return Choice("Form", FORM_LABEL, FORM_PROMPT, [CIRCLES, WINDINGS], default)


C0 = "User.Form=0"
C1 = "User.Form=1"
VARIABLE = Choice("Variable", T("Einstellbar", "Variable", "Variable", "Regolabile", "Variable"),
                  T("Einstellbar (der Pfeil schräg durch)", "Variable (the arrow across)", "Variable (la flecha oblicua)",
                    "Regolabile (la freccia obliqua)", "Variable (la flèche oblique)"),
                  None, 0, T("Einstellbar", "Variable", "Variable", "Regolabile", "Variable"))


def upright_pins(w=20, h=20):
    """four points of a two-winding symbol: form 2 at x 5 and 15 on top and bottom, form 1 both on the
    middle"""
    q, q3 = 5 / w, 15 / w
    out = []
    for y, dy in (("Height", -1), ("0", 1)):
        for f in (q, q3):
            out.append(("raw", f"IF(User.Form=0,Width*0.5,Width*{r3(f)})", y, "0", str(dy)))
    return out


def circles2(show):
    """form 1 of a two-winding transformer: two circles 9 mm, 6 mm apart, the leads up and down"""
    return [circle(10, 13, 4.5, kind="line", show=show), circle(10, 7, 4.5, kind="line", show=show),
            line((10, 20), (10, 17.5), show=show), line((10, 0), (10, 2.5), show=show)]


def windings2(show, core=(4, 16)):
    """form 2 upright: the primary at y 14 bulging down, the core as two lines, the secondary at y 6
    bulging up; leads to x 5 and 15 on the top and bottom edge"""
    return [line((5, 20), (5, 14), show=show), line((15, 20), (15, 14), show=show), humps(5, 15, 14, 4, up=False, show=show),
            line((core[0], 10.7), (core[1], 10.7), show=show), line((core[0], 9.3), (core[1], 9.3), show=show),
            humps(5, 15, 6, 4, up=True, show=show), line((5, 0), (5, 6), show=show), line((15, 0), (15, 6), show=show)]


# ---------------------------------------------------------------- magnetic core (IEC 60617-4)
core = []
for nl, ys in ((0, (5,)), (1, (4.3, 5.7))):
    for y in ys:
        core.append(line((4, y), (16, y), show=f"AND(User.Lines={nl},User.AirGap=0)"))
        core.append(line((4, y), (9.25, y), show=f"AND(User.Lines={nl},User.AirGap=1)"))
        core.append(line((10.75, y), (16, y), show=f"AND(User.Lines={nl},User.AirGap=1)"))
add(Sym(
    "Magnetic core", "magnetic_core", 20, 10,
    T("Magnetkern", "Magnetic core", "Núcleo magnético", "Nucleo magnetico", "Noyau magnétique"),
    T("Magnetkern nach IEC 60617-4: ein Strich (oder zwei wie im Transformator) zum Anlegen an Wicklungen; auch mit Luftspalt.",
      "Magnetic core to IEC 60617-4: a line (or two as in the transformer) to place at windings; also with an air gap.",
      "Núcleo magnético según IEC 60617-4: una línea (o dos como en el transformador) para colocar junto a devanados; también con entrehierro.",
      "Nucleo magnetico secondo IEC 60617-4: una linea (o due come nel trasformatore) da accostare agli avvolgimenti; anche con traferro.",
      "Noyau magnétique selon la CEI 60617-4 : un trait (ou deux comme dans le transformateur) à placer contre les enroulements ; aussi avec entrefer."),
    T("Magnetkern, Eisenkern, Kern, Blechpaket, Luftspalt, IEC 60617-4",
      "magnetic core, iron core, core, laminated core, air gap, IEC 60617-4",
      "núcleo magnético, núcleo de hierro, núcleo, entrehierro, IEC 60617-4",
      "nucleo magnetico, nucleo di ferro, nucleo, traferro, IEC 60617-4",
      "noyau magnétique, noyau de fer, noyau, entrefer, CEI 60617-4"),
    [], core,
    text="top",
    choices=[Choice("Lines", T("Linien", "Lines", "Líneas", "Linee", "Traits"),
                    T("Ein Strich oder zwei Striche", "One line or two lines", "Una línea o dos líneas", "Una linea o due linee",
                      "Un trait ou deux traits"),
                    [T("Ein Strich", "One line", "Una línea", "Una linea", "Un trait"),
                     T("Zwei Striche", "Two lines", "Dos líneas", "Due linee", "Deux traits")]),
             Choice("AirGap", T("Luftspalt", "Air gap", "Entrehierro", "Traferro", "Entrefer"),
                    T("Kern mit Luftspalt", "Core with an air gap", "Núcleo con entrehierro", "Nucleo con traferro", "Noyau avec entrefer"),
                    None, 0, T("Luftspalt", "Air gap", "Entrehierro", "Traferro", "Entrefer"))],
    comment="Magnetkern (IEC 60617-4): ein Strich 12 mm, im Kontextmenü auch zwei Striche 1,4 mm auseinander (wie\n"
            "der Kern im Transformator) und mit Luftspalt (1,5 mm Lücke).  Kasten 20 x 10 mm, ohne Anschlüsse; zum\n"
            "Anlegen an Wicklungen.  Visios „Magnetkern“.",
))

# ---------------------------------------------------------------- winding (IEC 60617-4)
add(Sym(
    "Winding", "winding", 20, 10,
    T("Wicklung", "Winding", "Devanado", "Avvolgimento", "Enroulement"),
    T("Wicklung (Spule) nach IEC 60617-4: vier Bögen; mit Kern oder Luftspalt, Mittelanzapfung und einstellbar (Variometer).",
      "Winding (coil) to IEC 60617-4: four arcs; with a core or an air gap, a centre tap, and variable (variometer).",
      "Devanado (bobina) según IEC 60617-4: cuatro arcos; con núcleo o entrehierro, toma central y variable (variómetro).",
      "Avvolgimento (bobina) secondo IEC 60617-4: quattro archi; con nucleo o traferro, presa centrale e regolabile (variometro).",
      "Enroulement (bobine) selon la CEI 60617-4 : quatre arcs ; avec noyau ou entrefer, prise médiane et variable (variomètre)."),
    T("Wicklung, Spule, Induktivität, Anzapfung, Variometer, einstellbar, IEC 60617-4",
      "winding, coil, inductor, centre tap, variometer, variable inductance, IEC 60617-4",
      "devanado, bobina, inductancia, toma central, variómetro, IEC 60617-4",
      "avvolgimento, bobina, induttanza, presa centrale, variometro, IEC 60617-4",
      "enroulement, bobine, inductance, prise médiane, variomètre, CEI 60617-4"),
    [(0, 5, "L"), (20, 5, "R"),
     ("raw", "IF(User.Tap=1,Width*0.5,0)", "IF(User.Tap=1,0,Height*0.5)", "IF(User.Tap=1,0,1)", "IF(User.Tap=1,1,0)")],
    [line((0, 5), (4, 5)), line((16, 5), (20, 5)), humps(4, 16, 5, 4),
     line((4, 8), (16, 8), show="User.Core=1"),
     line((4, 8), (9.25, 8), show="User.Core=2"), line((10.75, 8), (16, 8), show="User.Core=2"),
     line((10, 5), (10, 0), show="User.Tap=1"),
     arrow((5.5, 0.5), (14.5, 9.5), show="User.Variable=1")],
    text="top",
    choices=[Choice("Core", T("Kern", "Core", "Núcleo", "Nucleo", "Noyau"),
                    T("Ohne Kern, mit Magnetkern oder mit Luftspalt im Kern", "Without a core, with a magnetic core or a core with an air gap",
                      "Sin núcleo, con núcleo magnético o con entrehierro", "Senza nucleo, con nucleo magnetico o con traferro",
                      "Sans noyau, avec noyau magnétique ou avec entrefer"),
                    [T("Ohne Kern", "Air core", "Sin núcleo", "Senza nucleo", "Sans noyau"),
                     T("Magnetkern", "Magnetic core", "Núcleo magnético", "Nucleo magnetico", "Noyau magnétique"),
                     T("Kern mit Luftspalt", "Core with air gap", "Núcleo con entrehierro", "Nucleo con traferro", "Noyau avec entrefer")]),
             Choice("Tap", T("Anzapfung", "Tap", "Toma", "Presa", "Prise"),
                    T("Mit Mittelanzapfung (Anschluss unten)", "With a centre tap (terminal at the bottom)", "Con toma central (terminal abajo)",
                      "Con presa centrale (terminale in basso)", "Avec prise médiane (borne en bas)"),
                    None, 0, T("Mittelanzapfung", "Centre tap", "Toma central", "Presa centrale", "Prise médiane")),
             VARIABLE],
    comment="Wicklung, Spule (IEC 60617-4): vier Halbkreise je 3 mm wie die Spule der Grundelemente, Kasten 20 x 10 mm,\n"
            "Anschlüsse links und rechts.  Im Kontextmenü: Kern (Magnetkern als Strich über der Wicklung, mit Luftspalt\n"
            "unterbrochen), Mittelanzapfung (Anschluss unten in der Mitte; ohne sie liegt ihr Punkt auf dem linken\n"
            "Anschluss) und einstellbar (Pfeil schräg durch).  Visios „Spule“ und „Variometer“.",
))

# ---------------------------------------------------------------- reactor (IEC 60617-6)
add(Sym(
    "Reactor", "reactor", 10, 20,
    T("Drosselspule", "Reactor", "Reactancia", "Reattore", "Réactance"),
    T("Drosselspule nach IEC 60617-6: in Kreisform (einpolig) der Dreiviertelkreis an der Leitung, in Wicklungsform die Wicklung mit Kern.",
      "Reactor to IEC 60617-6: in the circle form (single-line) the three-quarter circle on the line, in the winding form the winding with its core.",
      "Reactancia según IEC 60617-6: en forma de círculo (unifilar) el círculo de tres cuartos en la línea, en forma de devanado el devanado con su núcleo.",
      "Reattore secondo IEC 60617-6: in forma a cerchio (unifilare) il cerchio di tre quarti sulla linea, in forma ad avvolgimento l'avvolgimento con il nucleo.",
      "Réactance selon la CEI 60617-6 : en forme à cercle (unifilaire) le cercle aux trois quarts sur la ligne, en forme à enroulement l'enroulement avec son noyau."),
    T("Drosselspule, Drossel, Kurzschlussstrombegrenzung, Glättungsdrossel, Induktivität, IEC 60617-6",
      "reactor, choke, current-limiting reactor, smoothing reactor, inductance, IEC 60617-6",
      "reactancia, bobina de choque, reactancia limitadora, inductancia, IEC 60617-6",
      "reattore, induttore, bobina di arresto, reattanza limitatrice, IEC 60617-6",
      "réactance, bobine d'inductance, self de lissage, inductance, CEI 60617-6"),
    [(5, 20, "U"), (5, 0, "D")],
    [path([("M", 5, 20), ("L", 5, 13.5), ("A", 5, 6.5, 1.5, 10), ("A", 8.5, 10, 7.475, 7.525), ("L", 5, 10), ("L", 5, 0)], show=C0),
     line((5, 20), (5, 16), show=C1), vhumps(5, 4, 16, 4, True, show=C1), line((5, 4), (5, 0), show=C1),
     line((8.3, 4), (8.3, 16), show=C1)],
    text="right",
    choices=[form()],
    comment="Drosselspule (IEC 60617-6): Kasten 10 x 20 mm, Anschlüsse oben und unten.  Kreisform (einpolig): die\n"
            "Leitung von oben in einen Dreiviertelkreis (Radius 3,5 mm), der über links und unten nach rechts läuft,\n"
            "von dort zur Mitte und weiter nach unten.  Wicklungsform: Wicklung (vier Halbkreise 3 mm) mit dem Kern\n"
            "als Strich daneben.  Darstellung im Kontextmenü.  Visios „Drossel“.  Unsicher: die genaue Kreisform.",
))


# ---------------------------------------------------------------- transductor (IEC 60617-6)
def hysteresis(cx, cy, w=2.0, h=2.2, t=0.8, show=None):
    """the sign of a rectangular hysteresis loop (as IEC 60617-12 for threshold elements) for the
    saturable core: the loop with a tail out at the bottom left and the top right"""
    x0, x1, y0, y1 = r3(cx - w / 2), r3(cx + w / 2), r3(cy - h / 2), r3(cy + h / 2)
    return [line((r3(x0 - t), y0), (x1, y0), (x1, y1), show=show), line((r3(x1 + t), y1), (x0, y1), (x0, y0), show=show)]


add(Sym(
    "Transductor", "transductor", 20, 20,
    T("Transduktor", "Transductor", "Transductor", "Trasduttore magnetico", "Transducteur magnétique"),
    T("Transduktor (Transformator mit Sättigungskern) nach IEC 60617-6: Arbeits- und Steuerwicklung mit dem Zeichen des sättigbaren Kerns; Kreis- oder Wicklungsform.",
      "Transductor (saturable-core transformer) to IEC 60617-6: working and control winding with the sign of the saturable core; circle or winding form.",
      "Transductor (transformador de núcleo saturable) según IEC 60617-6: devanado de trabajo y de control con el signo del núcleo saturable; forma de círculos o de devanados.",
      "Trasduttore magnetico (trasformatore a nucleo saturabile) secondo IEC 60617-6: avvolgimento di lavoro e di comando con il segno del nucleo saturabile; forma a cerchi o ad avvolgimenti.",
      "Transducteur magnétique (transformateur à noyau saturable) selon la CEI 60617-6 : enroulement de travail et de commande avec le signe du noyau saturable ; forme à cercles ou à enroulements."),
    T("Transduktor, Magnetverstärker, Sättigungskern, sättigbar, Sättigungsdrossel, IEC 60617-6",
      "transductor, magnetic amplifier, saturable core, saturable reactor, saturable transformer, IEC 60617-6",
      "transductor, amplificador magnético, núcleo saturable, reactancia saturable, IEC 60617-6",
      "trasduttore magnetico, amplificatore magnetico, nucleo saturabile, reattore saturabile, IEC 60617-6",
      "transducteur magnétique, amplificateur magnétique, noyau saturable, inductance saturable, CEI 60617-6"),
    upright_pins(),
    circles2(C0) + windings2(C1, core=(3, 15)) + hysteresis(17.8, 10),
    text="right", choices=[form(1)],
    comment="Transduktor, Transformator mit Sättigungskern (IEC 60617-6): Kasten 20 x 20 mm, aufrecht wie die\n"
            "Kreisform des Transformators.  Wicklungsform (voreingestellt): Arbeitswicklung oben, Steuerwicklung unten\n"
            "(je vier Halbkreise 2,5 mm), dazwischen der Kern als zwei Striche; Kreisform: zwei Kreise 9 mm.  Rechts\n"
            "neben dem Kern das Zeichen der rechteckigen Hystereseschleife (sättigbarer Kern).  Visios „Transduktor“\n"
            "und „Gesättigt. Transf.“.  Unsicher: das Kennzeichen des Sättigungskerns in IEC 60617-6.",
))

# ---------------------------------------------------------------- three-winding transformer (IEC 60617-6)
three = [circle(20, 13, 5.5, kind="line", show=C0), circle(15, 7, 5.5, kind="line", show=C0), circle(25, 7, 5.5, kind="line", show=C0),
         line((20, 20), (20, 18.5), show=C0), line((15, 0), (15, 1.5), show=C0), line((25, 0), (25, 1.5), show=C0),
         line((15, 20), (15, 14.5), show=C1), line((25, 20), (25, 14.5), show=C1), humps(15, 25, 14.5, 4, up=False, show=C1),
         line((3, 10.7), (37, 10.7), show=C1), line((3, 9.3), (37, 9.3), show=C1),
         humps(5, 15, 5.5, 4, up=True, show=C1), humps(25, 35, 5.5, 4, up=True, show=C1)]
for x in (5, 15, 25, 35):
    three.append(line((x, 0), (x, 5.5), show=C1))
add(Sym(
    "Transformer (three windings)", "transformer_three_windings", 40, 20,
    T("Transformator mit drei Wicklungen", "Transformer (three windings)", "Transformador de tres devanados", "Trasformatore a tre avvolgimenti",
      "Transformateur à trois enroulements"),
    T("Transformator mit drei Wicklungen nach IEC 60617-6: oben die Primärwicklung, unten zwei Sekundärwicklungen; Kreis- oder Wicklungsform.",
      "Transformer with three windings to IEC 60617-6: the primary at the top, two secondaries at the bottom; circle or winding form.",
      "Transformador de tres devanados según IEC 60617-6: arriba el primario, abajo dos secundarios; forma de círculos o de devanados.",
      "Trasformatore a tre avvolgimenti secondo IEC 60617-6: in alto il primario, in basso due secondari; forma a cerchi o ad avvolgimenti.",
      "Transformateur à trois enroulements selon la CEI 60617-6 : en haut le primaire, en bas deux secondaires ; forme à cercles ou à enroulements."),
    T("Dreiwicklungstransformator, Transformator, Spannungswandler, Tertiärwicklung, zwei Sekundärwicklungen, IEC 60617-6",
      "three-winding transformer, transformer, voltage transformer, tertiary winding, two secondaries, IEC 60617-6",
      "transformador de tres devanados, transformador, transformador de tensión, devanado terciario, IEC 60617-6",
      "trasformatore a tre avvolgimenti, trasformatore, trasformatore di tensione, avvolgimento terziario, IEC 60617-6",
      "transformateur à trois enroulements, transformateur, transformateur de tension, enroulement tertiaire, CEI 60617-6"),
    [("raw", "IF(User.Form=0,Width*0.5,Width*0.375)", "Height", "0", "-1"),
     ("raw", "IF(User.Form=0,Width*0.5,Width*0.625)", "Height", "0", "-1"),
     ("raw", "IF(User.Form=0,Width*0.375,Width*0.125)", "0", "0", "1"),
     (15, 0, "D"), (25, 0, "D"),
     ("raw", "IF(User.Form=0,Width*0.625,Width*0.875)", "0", "0", "1")],
    three,
    text="right", choices=[form()],
    comment="Transformator mit drei Wicklungen (IEC 60617-6): Kasten 40 x 20 mm, Primärwicklung oben, zwei\n"
            "Sekundärwicklungen unten links und rechts.  Kreisform: drei Kreise 11 mm, die sich in der Mitte\n"
            "überschneiden; Wicklungsform: die Wicklungen (je vier Halbkreise 2,5 mm) beiderseits des Kerns (zwei\n"
            "Striche), Anschlüsse bei x 15/25 oben und 5/15, 25/35 unten.  Darstellung im Kontextmenü.  Auch der\n"
            "Spannungswandler mit drei Wicklungen (Visios „Pot.-Trans. 3 Wicklungen“).",
))

# ---------------------------------------------------------------- autotransformer (IEC 60617-6)
# form 1: the whole winding a circle 9 mm (centre y 8), the series part the cap of a smaller circle
# (radius 3, centre y 13.5) on top of it, from where the two circles cross
_d, _r1, _r2 = 5.5, 4.5, 3.0
_a = (_r1 * _r1 - _r2 * _r2 + _d * _d) / (2 * _d)
_h = (_r1 * _r1 - _a * _a) ** 0.5
auto = [circle(10, 8, 4.5, kind="line", show=C0),
        path([("M", r3(10 - _h), r3(8 + _a)), ("A", r3(10 + _h), r3(8 + _a), 10, 16.5)], show=C0),
        line((10, 20), (10, 16.5), show=C0), line((10, 0), (10, 3.5), show=C0),
        arrow((4.5, 3), (15.5, 17), show=f"AND({C0},User.Variable=1)"),
        line((5, 0), (5, 20), show=C1), humps(5, 15, 10, 4, up=True, show=C1),
        line((15, 10), (15, 20), show=C1), line((10, 10), (10, 0), show=C1),
        arrow((3.5, 3.5), (16.5, 16.5), show=f"AND({C1},User.Variable=1)")]
add(Sym(
    "Autotransformer", "autotransformer", 20, 20,
    T("Spartransformator", "Autotransformer", "Autotransformador", "Autotrasformatore", "Autotransformateur"),
    T("Spartransformator nach IEC 60617-6: eine Wicklung mit Anzapfung; Kreis- oder Wicklungsform, auch einstellbar (Stelltransformator).",
      "Autotransformer to IEC 60617-6: one winding with a tap; circle or winding form, also variable.",
      "Autotransformador según IEC 60617-6: un devanado con toma; forma de círculos o de devanados, también variable.",
      "Autotrasformatore secondo IEC 60617-6: un avvolgimento con presa; forma a cerchi o ad avvolgimenti, anche regolabile.",
      "Autotransformateur selon la CEI 60617-6 : un enroulement avec prise ; forme à cercles ou à enroulements, aussi variable."),
    T("Spartransformator, Spartrafo, Stelltransformator, Ringkernstelltrafo, Anzapfung, IEC 60617-6",
      "autotransformer, variable autotransformer, variac, tap, IEC 60617-6",
      "autotransformador, autotransformador variable, variac, toma, IEC 60617-6",
      "autotrasformatore, autotrasformatore variabile, variac, presa, IEC 60617-6",
      "autotransformateur, autotransformateur variable, alternostat, prise, CEI 60617-6"),
    [("raw", "IF(User.Form=0,Width*0.5,Width*0.25)", "Height", "0", "-1"),
     ("raw", "IF(User.Form=0,Width*0.5,Width*0.75)", "Height", "0", "-1"),
     ("raw", "IF(User.Form=0,Width*0.5,Width*0.25)", "0", "0", "1"),
     (10, 0, "D")],
    auto,
    text="right", choices=[form(), VARIABLE],
    comment="Spartransformator (IEC 60617-6): Kasten 20 x 20 mm.  Kreisform: ein Kreis 9 mm (die ganze Wicklung) mit\n"
            "dem Bogen eines kleineren (6 mm) darauf (der Reihenteil), Anschlüsse oben und unten.  Wicklungsform: eine Wicklung\n"
            "(vier Halbkreise 2,5 mm), oben über die ganze Wicklung (x 5 und 15), unten über die Hälfte (x 5 und die\n"
            "Anzapfung bei x 10).  Darstellung und einstellbar (Pfeil schräg durch: Stelltransformator) im Kontextmenü.\n"
            "Unsicher: die Kreisform des Spartransformators.",
))

# ---------------------------------------------------------------- variable transformer (IEC 60617-6)
add(Sym(
    "Variable transformer", "variable_transformer", 20, 20,
    T("Stelltransformator", "Variable transformer", "Transformador regulable", "Trasformatore regolabile", "Transformateur réglable"),
    T("Stelltransformator (Regeltransformator) nach IEC 60617-6: Transformator mit dem Pfeil der Einstellbarkeit; Kreis- oder Wicklungsform.",
      "Variable (regulating) transformer to IEC 60617-6: a transformer with the arrow of variability; circle or winding form.",
      "Transformador regulable según IEC 60617-6: transformador con la flecha de variabilidad; forma de círculos o de devanados.",
      "Trasformatore regolabile secondo IEC 60617-6: trasformatore con la freccia di regolazione; forma a cerchi o ad avvolgimenti.",
      "Transformateur réglable selon la CEI 60617-6 : transformateur avec la flèche de variabilité ; forme à cercles ou à enroulements."),
    T("Stelltransformator, Regeltransformator, Stufenschalter, Induktionsregler, einstellbar, IEC 60617-6",
      "variable transformer, regulating transformer, tap changer, induction regulator, adjustable, IEC 60617-6",
      "transformador regulable, regulador, cambiador de tomas, regulador de inducción, IEC 60617-6",
      "trasformatore regolabile, variatore, commutatore di prese, regolatore a induzione, IEC 60617-6",
      "transformateur réglable, transformateur variable, régleur en charge, régulateur à induction, CEI 60617-6"),
    upright_pins(),
    circles2(C0) + [arrow((4.5, 2.5), (15.5, 17.5), show=C0)] + windings2(C1) + [arrow((3, 2.5), (17, 17.5), show=C1)],
    text="right", choices=[form()],
    comment="Stelltransformator, Regeltransformator (IEC 60617-6): der Transformator mit zwei Wicklungen und dem Pfeil\n"
            "der Einstellbarkeit (IEC 60617-2) schräg durch.  Kasten 20 x 20 mm, Kreisform (zwei Kreise 9 mm) oder\n"
            "Wicklungsform (aufrecht, Kern als zwei Striche) im Kontextmenü.  Visios „Regeltransformator“ (zwei\n"
            "Formen) und „1-Phasen-Induktionsspannungsregler“ (IEC 60617-6 zeichnet den Induktionsregler als stufenlos\n"
            "einstellbaren Transformator).",
))

# ---------------------------------------------------------------- current transformer (IEC 60617-6)
CT_FORM = Choice("Form", FORM_LABEL,
                 T("Kreisform, Wicklungsform oder zwei Kerne (Kreisform)", "Circle form, winding form or two cores (circle form)",
                   "Forma de círculo, de devanado o dos núcleos (círculos)", "Forma a cerchio, ad avvolgimento o due nuclei (cerchi)",
                   "Forme à cercle, à enroulement ou deux noyaux (cercles)"),
                 [CIRCLES, WINDINGS, T("Zwei Kerne", "Two cores", "Dos núcleos", "Due nuclei", "Deux noyaux")])
add(Sym(
    "Current transformer", "current_transformer", 20, 20,
    T("Stromwandler", "Current transformer", "Transformador de corriente", "Trasformatore di corrente", "Transformateur de courant"),
    T("Stromwandler nach IEC 60617-6: der Primärleiter gerade durch, die Sekundärseite nach rechts; Kreisform, Wicklungsform oder mit zwei Kernen.",
      "Current transformer to IEC 60617-6: the primary conductor straight through, the secondary to the right; circle form, winding form or with two cores.",
      "Transformador de corriente según IEC 60617-6: el conductor primario recto, el secundario a la derecha; forma de círculo, de devanado o con dos núcleos.",
      "Trasformatore di corrente secondo IEC 60617-6: il conduttore primario diritto, il secondario a destra; forma a cerchio, ad avvolgimento o con due nuclei.",
      "Transformateur de courant selon la CEI 60617-6 : le conducteur primaire droit, le secondaire à droite ; forme à cercle, à enroulement ou à deux noyaux."),
    T("Stromwandler, Messwandler, Wandler, Durchsteckwandler, Schutzwandler, IEC 60617-6",
      "current transformer, CT, instrument transformer, bushing transformer, protection CT, IEC 60617-6",
      "transformador de corriente, TC, transformador de medida, transformador de protección, IEC 60617-6",
      "trasformatore di corrente, TA, trasformatore di misura, trasformatore di protezione, IEC 60617-6",
      "transformateur de courant, TC, transformateur de mesure, tore, CEI 60617-6"),
    [(10, 20, "U"), (10, 0, "D"),
     ("raw", "Width", "IF(User.Form=0,Height*0.5,Height*0.75)", "-1", "0"),
     ("raw", "Width", "IF(User.Form=0,Height*0.5,Height*0.25)", "-1", "0")],
    [line((10, 20), (10, 0)),
     circle(10, 10, 3, kind="line", show="User.Form=0"), line((13, 10), (20, 10), show="User.Form=0"),
     line((12.3, 5), (12.3, 15), show="User.Form=1"), vhumps(15, 6, 14, 3, False, show="User.Form=1"),
     line((15, 14), (15, 15), (20, 15), show="User.Form=1"), line((15, 6), (15, 5), (20, 5), show="User.Form=1"),
     circle(10, 15, 2.8, kind="line", show="User.Form=2"), circle(10, 5, 2.8, kind="line", show="User.Form=2"),
     line((12.8, 15), (20, 15), show="User.Form=2"), line((12.8, 5), (20, 5), show="User.Form=2")],
    text="left", choices=[CT_FORM],
    comment="Stromwandler (IEC 60617-6): Kasten 20 x 20 mm, der Primärleiter senkrecht durch (Anschlüsse oben und unten).\n"
            "Kreisform: ein Kreis 6 mm auf dem Leiter, die Sekundärleitung nach rechts; Wicklungsform: Kern als Strich\n"
            "neben dem Leiter, die Sekundärwicklung (drei Halbkreise) mit zwei Anschlüssen rechts; zwei Kerne: zwei\n"
            "Kreise mit je einer Sekundärleitung.  Darstellung im Kontextmenü; in der Kreisform liegen beide\n"
            "Sekundärpunkte in der Mitte.  Visios „Aktueller Transformator (3)“ (Fehlübersetzung von „current\n"
            "transformer“), die drei Formen als Wahl.",
))

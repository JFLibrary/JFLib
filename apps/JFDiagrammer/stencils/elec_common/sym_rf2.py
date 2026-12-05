# sym_rf2.py -- (JD35) more symbols of "Hochfrequenz und Wellenleiter" (stencils/elec_rf, SH-073) for
# make_electrical.py: the discontinuity with its ten kinds, tuning screw, E-H tuner, step transformer,
# directional coupler, mode filter, rotary joint, isolator, phase shifter, gyrator, polarization rotator,
# cavity resonator, balun, frequency filter, ferrite bead, waveguide section and laser/maser.  IEC 60617-10
# (and -2 for the marks of adjustability, rotation and radiation) in its DIN EN form (F14), drawn anew; no
# IEEE 315 forms.  Two-ports lie on the transmission path through the middle of a 20 x 10 mm box (terminals
# left and right); coordinates in mm inside the box (x right, y up); terminals on the 5 mm grid.
#
# Visio's single shapes that go into one master here: "Diskontinuität", "Scheinwiderstand", "Kapazitiver
# BW", "Induktiv. BW", "Widerstand", "Serienschwingkreis", "Scheinleitwert", "Kapazitiver BLW", "Induktiv.
# BLW" and "Wirkleitwert" (Discontinuity, kind); "Modusfilter" and "Modusfilter 2" (Mode filter, kind);
# "Phasenschieber" and "Phasensch. (abgestimmt)" (Phase shifter, adjustable); "Zirkulator umschaltb." is a
# variant of the circulator in sym_rf.py.  Left out (no IEC 60617 counterpart): "Amplituden… feldpol." (the
# field-polarization amplitude modulator of IEEE 315) and "Rubinlaser" (IEC has no symbol for a kind of
# laser; the laser itself is "Laser, maser").

import math

from make_electrical import T, Sym, Choice, line, rect, circle, body, path, arrowhead, humps
from strokes import text
from blocks import KIND
from sym_tele import tilde, cross, FILTERS
from sym_tele2 import ring, arr, ell_pts

SYMBOLS = []
CAT = "Electrical;RF"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def r3(v):
    return round(v, 3)


LR = [(0, 5, "L"), (20, 5, "R")]   # a two-port on the transmission path


def on_path(x0, x1, y0=1.5, y1=8.5, kind="body", show=None):
    """a rectangle from x0 to x1 on the path through the middle, the path up to it from both sides"""
    return [rect(x0, y0, x1, y1, kind=kind, show=show), line((0, 5), (x0, 5), show=show), line((x1, 5), (20, 5), show=show)]


def plates(x, h=2.4, show=None):
    """the plates of a capacitor across the path at x and x + 1.2"""
    return [line((x, 5 - h), (x, 5 + h), show=show), line((r3(x + 1.2), 5 - h), (r3(x + 1.2), 5 + h), show=show)]


# ---------------------------------------------------------------- discontinuity (IEC 60617-10)
def k(n):
    return f"User.Type={n}"


SHUNT = "OR(User.Type=7,User.Type=8,User.Type=9)"
_disc = [on_path(4, 16, 1, 9),
         text("Z", 10, 5, 4, show=k(1)), text("Y", 10, 5, 4, show=k(6)),
         # series elements in the path
         line((4, 5), (9.4, 5), show=k(2)), plates(9.4, show=k(2)), line((10.6, 5), (16, 5), show=k(2)),
         line((4, 5), (7, 5), show=k(3)), humps(7, 13, 5, 3, show=k(3)), line((13, 5), (16, 5), show=k(3)),
         line((4, 5), (7.5, 5), show=k(4)), rect(7.5, 4, 12.5, 6, kind="line", show=k(4)), line((12.5, 5), (16, 5), show=k(4)),
         line((4, 5), (5.4, 5), show=k(5)), humps(5.4, 9.8, 5, 2, show=k(5)), line((9.8, 5), (11.2, 5), show=k(5)),
         plates(11.2, 2, show=k(5)), line((12.4, 5), (16, 5), show=k(5)),
         # shunt elements from the path to the return (the bottom edge)
         line((4, 5), (16, 5), show=SHUNT),
         line((10, 5), (10, 3.6), show=k(7)), line((8.2, 3.6), (11.8, 3.6), show=k(7)), line((8.2, 2.6), (11.8, 2.6), show=k(7)),
         line((10, 2.6), (10, 1), show=k(7)),
         line((10, 5), (10, 4.4), show=k(8)), path([("M", 10, 4.4), ("A", 10, 3.0, 10.7, 3.7), ("A", 10, 1.6, 10.7, 2.3)], show=k(8)),
         line((10, 1.6), (10, 1), show=k(8)),
         line((10, 5), (10, 4.2), show=k(9)), rect(9.3, 1.8, 10.7, 4.2, kind="line", show=k(9)), line((10, 1.8), (10, 1), show=k(9))]
add(Sym(
    "Discontinuity", "discontinuity", 20, 10,
    T("Stoßstelle", "Discontinuity", "Discontinuidad", "Discontinuità", "Discontinuité"),
    T("Stoßstelle in einem Wellenleiter nach IEC 60617-10: ein Rechteck auf dem Übertragungsweg mit dem Kennzeichen der Ersatzschaltung (Reihenelement im Weg, Querelement zur Rückleitung).",
      "Discontinuity in a waveguide to IEC 60617-10: a rectangle on the transmission path with the qualifier of its equivalent circuit (series element in the path, shunt element to the return).",
      "Discontinuidad en una guía de onda según IEC 60617-10: un rectángulo sobre la vía de transmisión con el símbolo de su circuito equivalente (elemento serie en la vía, elemento en derivación hacia el retorno).",
      "Discontinuità in una guida d'onda secondo IEC 60617-10: un rettangolo sulla via di trasmissione con il simbolo del circuito equivalente (elemento in serie nella via, elemento in derivazione verso il ritorno).",
      "Discontinuité dans un guide d'ondes selon la CEI 60617-10 : un rectangle sur la voie de transmission avec le symbole de son circuit équivalent (élément série dans la voie, élément en dérivation vers le retour)."),
    T("Stoßstelle, Diskontinuität, Impedanz, Blindwiderstand, Admittanz, Blindleitwert, Wellenleiter, IEC 60617-10",
      "discontinuity, impedance, reactance, admittance, susceptance, conductance, waveguide, IEC 60617-10",
      "discontinuidad, impedancia, reactancia, admitancia, susceptancia, conductancia, guía de onda, IEC 60617-10",
      "discontinuità, impedenza, reattanza, ammettenza, suscettanza, conduttanza, guida d'onda, IEC 60617-10",
      "discontinuité, impédance, réactance, admittance, susceptance, conductance, guide d'ondes, CEI 60617-10"),
    LR, _disc, text="top",
    choices=[Choice("Type", KIND,
                    T("Allgemein; Reihenelemente: Impedanz, kapazitiver und induktiver Blindwiderstand, Wirkwiderstand, Serienschwingkreis; Querelemente: Admittanz, kapazitiver und induktiver Blindleitwert, Wirkleitwert",
                      "General; series elements: impedance, capacitive and inductive reactance, resistance, series resonant circuit; shunt elements: admittance, capacitive and inductive susceptance, conductance",
                      "General; elementos serie: impedancia, reactancia capacitiva e inductiva, resistencia, circuito resonante serie; elementos en derivación: admitancia, susceptancia capacitiva e inductiva, conductancia",
                      "Generale; elementi in serie: impedenza, reattanza capacitiva e induttiva, resistenza, circuito risonante serie; elementi in derivazione: ammettenza, suscettanza capacitiva e induttiva, conduttanza",
                      "Général ; éléments série : impédance, réactance capacitive et inductive, résistance, circuit résonant série ; éléments en dérivation : admittance, susceptance capacitive et inductive, conductance"),
                    [T("Allgemein", "General", "General", "Generale", "Général"),
                     T("Impedanz (Scheinwiderstand)", "Impedance", "Impedancia", "Impedenza", "Impédance"),
                     T("Kapazitiver Blindwiderstand", "Capacitive reactance", "Reactancia capacitiva", "Reattanza capacitiva", "Réactance capacitive"),
                     T("Induktiver Blindwiderstand", "Inductive reactance", "Reactancia inductiva", "Reattanza induttiva", "Réactance inductive"),
                     T("Wirkwiderstand", "Resistance", "Resistencia", "Resistenza", "Résistance"),
                     T("Serienschwingkreis", "Series resonant circuit", "Circuito resonante serie", "Circuito risonante serie", "Circuit résonant série"),
                     T("Admittanz (Scheinleitwert)", "Admittance", "Admitancia", "Ammettenza", "Admittance"),
                     T("Kapazitiver Blindleitwert", "Capacitive susceptance", "Susceptancia capacitiva", "Suscettanza capacitiva", "Susceptance capacitive"),
                     T("Induktiver Blindleitwert", "Inductive susceptance", "Susceptancia inductiva", "Suscettanza induttiva", "Susceptance inductive"),
                     T("Wirkleitwert", "Conductance", "Conductancia", "Conduttanza", "Conductance")])],
    comment="Stoßstelle (IEC 60617-10, Stoßstellen in Wellenleitern): ein Rechteck 12 x 8 mm auf dem Übertragungsweg,\n"
            "waagrecht 20 x 10 mm.  Art im Kontextmenü: allgemein (leer); Impedanz Z; die Reihenelemente im Weg\n"
            "(Kondensator, Wicklung, Widerstand, Serienschwingkreis aus Wicklung und Kondensator); Admittanz Y; die\n"
            "Querelemente vom durchgehenden Weg zur Unterkante (Rückleitung): Kondensator, Wicklung, Widerstand.\n"
            "Visios zehn Shapes „Diskontinui…“, „Scheinwide…“, „Kapazitiver BW“, „Induktiv. BW“, „Widerstand“,\n"
            "„Serienschwi…“, „Scheinleitw…“, „Kapazitiver BLW“, „Induktiv. BLW“ und „Wirkleitwert“ in einem Master.\n"
            "Unsicher: die Darstellung der Querelemente (eigene Annahme).",
))

# ---------------------------------------------------------------- tuning screw
add(Sym(
    "Tuning screw", "tuning_screw", 20, 10,
    T("Abstimmstift, verstellbar", "Tuning screw, adjustable", "Tornillo de sintonía ajustable", "Vite di sintonia regolabile",
      "Vis d'accord réglable"),
    T("Verstellbarer Abstimmstift in einem Wellenleiter: ein Stift, der von oben in den Übertragungsweg ragt, mit dem Pfeil der Einstellbarkeit (IEC 60617-2).",
      "Adjustable tuning screw in a waveguide: a post reaching into the transmission path from above, with the arrow of adjustability (IEC 60617-2).",
      "Tornillo de sintonía ajustable en una guía de onda: un vástago que penetra desde arriba en la vía de transmisión, con la flecha de ajuste (IEC 60617-2).",
      "Vite di sintonia regolabile in una guida d'onda: un perno che penetra dall'alto nella via di trasmissione, con la freccia di regolazione (IEC 60617-2).",
      "Vis d'accord réglable dans un guide d'ondes : une tige qui pénètre par le haut dans la voie de transmission, avec la flèche de réglage (CEI 60617-2)."),
    T("Abstimmstift, Abstimmschraube, Tauchtrimmer, Abstimmung, Wellenleiter, verstellbar, Hochfrequenz",
      "tuning screw, tuning post, plunger, tuning, waveguide, adjustable, microwave",
      "tornillo de sintonía, sintonización, guía de onda, ajustable, microondas",
      "vite di sintonia, sintonizzazione, guida d'onda, regolabile, microonde",
      "vis d'accord, accord, guide d'ondes, réglable, hyperfréquence"),
    LR,
    [line((0, 5), (20, 5)), line((10, 8.6), (10, 5.8)), line((8.8, 8.6), (11.2, 8.6)), arr((7.2, 5.6), (12.9, 9.8), 1.6, 1.2)],
    text="top",
    comment="Verstellbarer Abstimmstift: der Übertragungsweg durch die Mitte des Kastens 20 x 10 mm, von oben ragt ein\n"
            "Stift (Strich mit Kopf, 2,8 mm lang) bis 0,8 mm an den Weg, schräg durch ihn der Pfeil der\n"
            "Einstellbarkeit (IEC 60617-2).  Visios „Versch. Tauchtrim…“.  Unsicher: die Form (eigene Zusammensetzung).",
))

# ---------------------------------------------------------------- E-H tuner
add(Sym(
    "E-H tuner", "eh_tuner", 20, 20,
    T("E-H-Abstimmglied", "E-H tuner", "Sintonizador E-H", "Sintonizzatore E-H", "Adaptateur E-H"),
    T("E-H-Abstimmglied: ein Wellenleiter mit einem E- und einem H-Arm, jeder mit verstellbarem Kurzschluss.",
      "E-H tuner: a waveguide with an E arm and an H arm, each with an adjustable short circuit.",
      "Sintonizador E-H: una guía de onda con un brazo E y un brazo H, cada uno con un cortocircuito ajustable.",
      "Sintonizzatore E-H: una guida d'onda con un braccio E e un braccio H, ciascuno con un cortocircuito regolabile.",
      "Adaptateur E-H : un guide d'ondes avec un bras E et un bras H, chacun avec un court-circuit réglable."),
    T("E-H-Tuner, Abstimmglied, Anpassung, T-Verzweigung, Kurzschlussschieber, Wellenleiter, Hochfrequenz",
      "E-H tuner, tuner, matching, magic tee, sliding short, waveguide, microwave",
      "sintonizador E-H, adaptación, T mágica, cortocircuito móvil, guía de onda, microondas",
      "sintonizzatore E-H, adattamento, T magico, cortocircuito mobile, guida d'onda, microonde",
      "adaptateur E-H, adaptation, té magique, court-circuit mobile, guide d'ondes, hyperfréquence"),
    [(0, 10, "L"), (20, 10, "R")],
    [line((0, 10), (20, 10)),
     line((10, 10), (10, 16)), line((8, 16), (12, 16)), arr((7.6, 13.6), (12.8, 18.8), 1.6, 1.2), text("E", 5.6, 16, 2.4),
     line((10, 10), (10, 4)), line((8, 4), (12, 4)), arr((7.6, 1.2), (12.8, 6.4), 1.6, 1.2), text("H", 5.6, 4, 2.4)],
    text="right",
    comment="E-H-Abstimmglied: der Wellenleiter waagrecht durch die Mitte des Kastens 20 x 20 mm, nach oben der E-Arm,\n"
            "nach unten der H-Arm (je 6 mm), jeder endet im Kurzschluss (Querstrich) mit dem schrägen Pfeil der\n"
            "Einstellbarkeit (IEC 60617-2); Kennbuchstaben E und H links.  Visios „E-H-Tuner“.  Unsicher: die Form\n"
            "(eigene Zusammensetzung aus Verzweigung und verstellbarem Kurzschluss).",
))

# ---------------------------------------------------------------- step transformer
STEP, TAPER = "User.Form=0", "User.Form=1"
add(Sym(
    "Step transformer", "step_transformer", 20, 10,
    T("Stufentransformator", "Step transformer", "Transformador escalonado", "Trasformatore a gradini", "Transformateur à gradins"),
    T("Impedanztransformator in einem Wellenleiter: der Querschnitt wächst in Stufen oder stetig (Taper) von einem Tor zum anderen.",
      "Impedance transformer in a waveguide: the cross-section grows in steps or continuously (taper) from one port to the other.",
      "Transformador de impedancia en una guía de onda: la sección crece por escalones o de forma continua (taper) de un puerto al otro.",
      "Trasformatore di impedenza in una guida d'onda: la sezione cresce a gradini o con continuità (taper) da una porta all'altra.",
      "Transformateur d'impédance dans un guide d'ondes : la section croît par gradins ou de façon continue (taper) d'un accès à l'autre."),
    T("Stufentransformator, Impedanztransformator, Übergang, Taper, Anpassung, Wellenleiter, Hochfrequenz",
      "step transformer, impedance transformer, transition, taper, matching, waveguide, microwave",
      "transformador escalonado, transformador de impedancia, transición, taper, adaptación, guía de onda",
      "trasformatore a gradini, trasformatore di impedenza, transizione, taper, adattamento, guida d'onda",
      "transformateur à gradins, transformateur d'impédance, transition, taper, adaptation, guide d'ondes"),
    LR,
    [line((0, 5), (4, 5)), line((16, 5), (20, 5)),
     body((4, 3.5), (8, 3.5), (8, 2.5), (12, 2.5), (12, 1.5), (16, 1.5), (16, 8.5), (12, 8.5), (12, 7.5), (8, 7.5), (8, 6.5), (4, 6.5),
          show=STEP),
     body((4, 3.5), (16, 1.5), (16, 8.5), (4, 6.5), show=TAPER)],
    text="top",
    choices=[Choice("Form", T("Form", "Form", "Forma", "Forma", "Forme"),
                    T("Querschnitt in Stufen oder stetig (Taper)", "Cross-section in steps or continuous (taper)",
                      "Sección por escalones o continua (taper)", "Sezione a gradini o continua (taper)",
                      "Section par gradins ou continue (taper)"),
                    [T("Gestuft", "Stepped", "Escalonado", "A gradini", "À gradins"),
                     T("Stetig (Taper)", "Tapered", "Continuo (taper)", "Continuo (taper)", "Progressif (taper)")])],
    comment="Stufentransformator, Übergang im Wellenleiter: waagrecht 20 x 10 mm, zwischen den Anschlüssen ein Körper, der\n"
            "von 3 mm links in drei Stufen auf 7 mm rechts wächst, oder stetig als Trapez (Taper, Kontextmenü).\n"
            "Visios „Stufentransf.“.  Unsicher: die Form (eigene Annahme).",
))

# ---------------------------------------------------------------- directional coupler (IEC 60617-10)
add(Sym(
    "Directional coupler", "directional_coupler", 20, 20,
    T("Richtkoppler", "Directional coupler", "Acoplador direccional", "Accoppiatore direzionale", "Coupleur directif"),
    T("Richtkoppler nach IEC 60617-10: Hauptleitung oben, gekoppelte Leitung unten, der schräge Pfeil zeigt die Richtung der Kopplung.",
      "Directional coupler to IEC 60617-10: main line at the top, coupled line at the bottom, the oblique arrow shows the direction of coupling.",
      "Acoplador direccional según IEC 60617-10: línea principal arriba, línea acoplada abajo, la flecha oblicua indica el sentido del acoplamiento.",
      "Accoppiatore direzionale secondo IEC 60617-10: linea principale in alto, linea accoppiata in basso, la freccia obliqua indica il verso dell'accoppiamento.",
      "Coupleur directif selon la CEI 60617-10 : ligne principale en haut, ligne couplée en bas, la flèche oblique indique le sens du couplage."),
    T("Richtkoppler, Koppler, Richtungskoppler, Kopplung, Messkoppler, Wellenleiter, IEC 60617-10",
      "directional coupler, coupler, coupling, sampling, waveguide, microwave, IEC 60617-10",
      "acoplador direccional, acoplador, acoplamiento, guía de onda, microondas, IEC 60617-10",
      "accoppiatore direzionale, accoppiatore, accoppiamento, guida d'onda, microonde, IEC 60617-10",
      "coupleur directif, coupleur, couplage, guide d'ondes, hyperfréquence, CEI 60617-10"),
    [(0, 15, "L"), (20, 15, "R"), (0, 5, "L"), (20, 5, "R")],
    [line((0, 15), (20, 15)), line((0, 5), (20, 5)), arr((7, 13.6), (13, 6.4), 1.6, 1.2),
     arr((13, 13.6), (7, 6.4), 1.6, 1.2, show="User.Direction=1")],
    text="top",
    choices=[Choice("Direction", T("Kopplung", "Coupling", "Acoplamiento", "Accoppiamento", "Couplage"),
                    T("Kopplung in Vorwärtsrichtung oder in beiden Richtungen", "Coupling in the forward direction or in both directions",
                      "Acoplamiento hacia delante o en ambos sentidos", "Accoppiamento in avanti o in entrambi i versi",
                      "Couplage vers l'avant ou dans les deux sens"),
                    [T("Vorwärts", "Forward", "Hacia delante", "In avanti", "Vers l'avant"),
                     T("Beide Richtungen", "Both directions", "Ambos sentidos", "Entrambi i versi", "Deux sens")])],
    comment="Richtkoppler (IEC 60617-10): Kasten 20 x 20 mm, die Hauptleitung oben (Tore 1 und 2 links und rechts bei\n"
            "15 mm), die gekoppelte Leitung unten (Tore 3 und 4 bei 5 mm), dazwischen der schräge Pfeil der\n"
            "Kopplungsrichtung (vorwärts zum Tor rechts unten); in beiden Richtungen mit einem zweiten, gekreuzten\n"
            "Pfeil (Kontextmenü).  Visios „Richtkoppler“.  Unsicher: die Form (eigene Annahme).",
))

# ---------------------------------------------------------------- mode filter
add(Sym(
    "Mode filter", "mode_filter", 20, 10,
    T("Wellentypfilter", "Mode filter", "Filtro de modos", "Filtro di modo", "Filtre de mode"),
    T("Wellentypfilter: lässt einen Wellentyp (TEmn) durch oder unterdrückt ihn (durchgestrichen).",
      "Mode filter: passes a mode (TEmn) or suppresses it (struck through).",
      "Filtro de modos: deja pasar un modo (TEmn) o lo suprime (tachado).",
      "Filtro di modo: lascia passare un modo (TEmn) o lo sopprime (barrato).",
      "Filtre de mode : laisse passer un mode (TEmn) ou le supprime (barré)."),
    T("Wellentypfilter, Modenfilter, Wellentyp, Mode, Modensperre, TE, TM, Wellenleiter",
      "mode filter, mode suppressor, mode, TE, TM, waveguide, microwave",
      "filtro de modos, supresor de modos, modo, TE, TM, guía de onda",
      "filtro di modo, soppressore di modo, modo, TE, TM, guida d'onda",
      "filtre de mode, suppresseur de mode, mode, TE, TM, guide d'ondes"),
    LR,
    [on_path(4, 16, 1, 9), text("TE", 8.4, 5.6, 2.8), text("mn", 10.6, 4.4, 1.9, "l"),
     line((6.2, 2.2), (13.8, 7.8), show="User.Type=1")],
    text="top",
    choices=[Choice("Type", KIND,
                    T("Wellentyp durchlassen (Filter) oder unterdrücken (Sperre)", "Pass the mode (filter) or suppress it (suppressor)",
                      "Dejar pasar el modo (filtro) o suprimirlo (supresor)", "Lasciar passare il modo (filtro) o sopprimerlo (soppressore)",
                      "Laisser passer le mode (filtre) ou le supprimer (suppresseur)"),
                    [T("Filter (durchlassen)", "Filter (pass)", "Filtro (pasa)", "Filtro (passa)", "Filtre (passe)"),
                     T("Sperre (unterdrücken)", "Suppressor", "Supresor", "Soppressore", "Suppresseur")])],
    comment="Wellentypfilter: ein Rechteck 12 x 8 mm auf dem Übertragungsweg (waagrecht 20 x 10 mm) mit dem Wellentyp\n"
            "TEmn; als Sperre (Kontextmenü) schräg durchgestrichen.  Visios „Modusfilter“ und „Modusfilter 2“.\n"
            "Unsicher: die Form (eigene Annahme, Wellentyp als Kennzeichen im Rechteck).",
))

# ---------------------------------------------------------------- rotary joint
RJ = (10, 5)


def P(r, a):
    return (r3(RJ[0] + r * math.cos(math.radians(a))), r3(RJ[1] + r * math.sin(math.radians(a))))


add(Sym(
    "Rotary joint", "rotary_joint", 20, 10,
    T("Drehkupplung", "Rotary joint", "Junta giratoria", "Giunto rotante", "Joint tournant"),
    T("Drehkupplung eines Wellenleiters: zwei Flansche auf dem Übertragungsweg, darüber der Pfeil der Drehbewegung (IEC 60617-2).",
      "Rotary joint of a waveguide: two flanges on the transmission path, above them the arrow of rotation (IEC 60617-2).",
      "Junta giratoria de una guía de onda: dos bridas sobre la vía de transmisión, encima la flecha de rotación (IEC 60617-2).",
      "Giunto rotante di una guida d'onda: due flange sulla via di trasmissione, sopra la freccia di rotazione (IEC 60617-2).",
      "Joint tournant d'un guide d'ondes : deux brides sur la voie de transmission, au-dessus la flèche de rotation (CEI 60617-2)."),
    T("Drehkupplung, Drehverbindung, Drehgelenk, Radar, Antenne, Wellenleiter, Hochfrequenz",
      "rotary joint, rotating joint, swivel, radar, antenna, waveguide, microwave",
      "junta giratoria, junta rotativa, radar, antena, guía de onda, microondas",
      "giunto rotante, giunto girevole, radar, antenna, guida d'onda, microonde",
      "joint tournant, joint rotatif, radar, antenne, guide d'ondes, hyperfréquence"),
    LR,
    [line((0, 5), (8.8, 5)), line((8.8, 2.4), (8.8, 7.6)), line((11.2, 2.4), (11.2, 7.6)), line((11.2, 5), (20, 5)),
     ring(RJ[0], RJ[1], 3.8, 40, 150), arrowhead(P(3.8, 34), P(3.8, 62), 1.6, 1.3)],
    text="top",
    comment="Drehkupplung: waagrecht 20 x 10 mm, der Übertragungsweg mit zwei Flanschen (Querstriche 5,2 mm, 2,4 mm\n"
            "Abstand) in der Mitte, darüber ein Bogen (Radius 3,8 mm) mit der Spitze der Drehbewegung (IEC 60617-2).\n"
            "Visios „Drehverbin…“.  Unsicher: die Form (eigene Zusammensetzung).",
))

# ---------------------------------------------------------------- isolator, gyrator, phase shifter, polarization rotator
add(Sym(
    "Isolator", "isolator", 20, 10,
    T("Richtungsleitung (Isolator)", "Isolator", "Aislador", "Isolatore", "Isolateur"),
    T("Richtungsleitung (Isolator) nach IEC 60617-10: ein Rechteck auf dem Übertragungsweg mit dem Pfeil der Durchlassrichtung; die Gegenrichtung wird gedämpft.",
      "Isolator to IEC 60617-10: a rectangle on the transmission path with the arrow of the forward direction; the reverse direction is attenuated.",
      "Aislador según IEC 60617-10: un rectángulo sobre la vía de transmisión con la flecha del sentido directo; el sentido inverso se atenúa.",
      "Isolatore secondo IEC 60617-10: un rettangolo sulla via di trasmissione con la freccia del verso diretto; il verso inverso è attenuato.",
      "Isolateur selon la CEI 60617-10 : un rectangle sur la voie de transmission avec la flèche du sens direct ; le sens inverse est atténué."),
    T("Richtungsleitung, Isolator, Einwegleitung, Ferrit, nicht reziprok, Wellenleiter, IEC 60617-10",
      "isolator, one-way, ferrite, non-reciprocal, waveguide, microwave, IEC 60617-10",
      "aislador, unidireccional, ferrita, no recíproco, guía de onda, IEC 60617-10",
      "isolatore, unidirezionale, ferrite, non reciproco, guida d'onda, IEC 60617-10",
      "isolateur, unidirectionnel, ferrite, non réciproque, guide d'ondes, CEI 60617-10"),
    LR, [on_path(5, 15), arr((6.8, 5), (13.2, 5), 1.8, 1.4)], text="top",
    comment="Richtungsleitung, Isolator (IEC 60617-10, nicht reziproke Bauelemente wie der Zirkulator): ein Rechteck\n"
            "10 x 7 mm auf dem Übertragungsweg, waagrecht 20 x 10 mm, darin der Pfeil der Durchlassrichtung.  Visios\n"
            "„Isolator“.  Unsicher: die Form (eigene Annahme).",
))

add(Sym(
    "Phase shifter", "phase_shifter", 20, 10,
    T("Phasenschieber", "Phase shifter", "Desfasador", "Sfasatore", "Déphaseur"),
    T("Phasenschieber nach IEC 60617-10: ein Rechteck mit φ auf dem Übertragungsweg, wahlweise einstellbar (abgestimmt) mit dem schrägen Pfeil.",
      "Phase shifter to IEC 60617-10: a rectangle with φ on the transmission path, optionally adjustable (tuned) with the oblique arrow.",
      "Desfasador según IEC 60617-10: un rectángulo con φ sobre la vía de transmisión, opcionalmente ajustable con la flecha oblicua.",
      "Sfasatore secondo IEC 60617-10: un rettangolo con φ sulla via di trasmissione, a scelta regolabile con la freccia obliqua.",
      "Déphaseur selon la CEI 60617-10 : un rectangle avec φ sur la voie de transmission, au choix réglable avec la flèche oblique."),
    T("Phasenschieber, Phase, Phasendrehung, einstellbar, abgestimmt, Wellenleiter, IEC 60617-10",
      "phase shifter, phase, phase changer, adjustable, tuned, waveguide, IEC 60617-10",
      "desfasador, fase, ajustable, guía de onda, microondas, IEC 60617-10",
      "sfasatore, fase, regolabile, guida d'onda, microonde, IEC 60617-10",
      "déphaseur, phase, réglable, guide d'ondes, hyperfréquence, CEI 60617-10"),
    LR, [on_path(5, 15), text("φ", 10, 5, 4.4), arr((4.4, 0.6), (15.4, 9.6), 1.8, 1.3, show="User.Variable=1")], text="top",
    choices=[Choice("Variable", T("Einstellbar", "Variable", "Ajustable", "Regolabile", "Réglable"),
                    T("Phasenschiebung einstellbar, abgestimmt (Pfeil schräg durch)", "Adjustable, tuned phase shift (an arrow across)",
                      "Desfase ajustable (flecha oblicua)", "Sfasamento regolabile (freccia obliqua)", "Déphasage réglable (flèche oblique)"),
                    None, 0, T("Einstellbar", "Variable", "Ajustable", "Regolabile", "Réglable"))],
    comment="Phasenschieber (IEC 60617-10): ein Rechteck 10 x 7 mm mit φ auf dem Übertragungsweg, waagrecht 20 x 10 mm;\n"
            "einstellbar (Kontextmenü) mit dem schrägen Pfeil (IEC 60617-2) durch das Rechteck.  Visios „Phasenschi…“\n"
            "und „Phasensch. (abgestimmt)“.",
))

add(Sym(
    "Gyrator", "gyrator", 20, 10,
    T("Gyrator", "Gyrator", "Girador", "Giratore", "Gyrateur"),
    T("Gyrator nach IEC 60617-10: ein Rechteck mit Pfeil und π; in Pfeilrichtung keine Phasendrehung, in Gegenrichtung π.",
      "Gyrator to IEC 60617-10: a rectangle with an arrow and π; no phase shift in the direction of the arrow, π in the opposite direction.",
      "Girador según IEC 60617-10: un rectángulo con una flecha y π; sin desfase en el sentido de la flecha, π en el sentido opuesto.",
      "Giratore secondo IEC 60617-10: un rettangolo con una freccia e π; nessuno sfasamento nel verso della freccia, π nel verso opposto.",
      "Gyrateur selon la CEI 60617-10 : un rectangle avec une flèche et π ; pas de déphasage dans le sens de la flèche, π dans le sens opposé."),
    T("Gyrator, Ferrit, nicht reziprok, Phasendrehung, Wellenleiter, IEC 60617-10",
      "gyrator, ferrite, non-reciprocal, phase shift, waveguide, IEC 60617-10",
      "girador, ferrita, no recíproco, desfase, guía de onda, IEC 60617-10",
      "giratore, ferrite, non reciproco, sfasamento, guida d'onda, IEC 60617-10",
      "gyrateur, ferrite, non réciproque, déphasage, guide d'ondes, CEI 60617-10"),
    LR,
    [on_path(5, 15), arr((6.8, 3.4), (13.2, 3.4), 1.6, 1.3),
     # pi drawn as lines (the stroke font has only the capital)
     line((8.4, 7.4), (11.6, 7.4)), line((9.3, 7.4), (9.1, 5.2)), line((10.7, 7.4), (10.7, 5.6), (11.2, 5.2))],
    text="top",
    comment="Gyrator (IEC 60617-10, nicht reziproke Bauelemente): ein Rechteck 10 x 7 mm auf dem Übertragungsweg,\n"
            "waagrecht 20 x 10 mm, darin der Pfeil der Richtung ohne Phasendrehung und darüber π (Phasendrehung in\n"
            "Gegenrichtung).  Visios „Gyrator“.  Unsicher: die Form (eigene Annahme).",
))

add(Sym(
    "Polarization rotator", "polarization_rotator", 20, 10,
    T("Polarisationsdreher", "Polarization rotator", "Rotador de polarización", "Rotatore di polarizzazione", "Rotateur de polarisation"),
    T("Polarisationsdreher: ein Rechteck auf dem Übertragungsweg mit dem Bogenpfeil der Drehung der Polarisationsebene.",
      "Polarization rotator: a rectangle on the transmission path with the curved arrow of the rotation of the plane of polarization.",
      "Rotador de polarización: un rectángulo sobre la vía de transmisión con la flecha curva del giro del plano de polarización.",
      "Rotatore di polarizzazione: un rettangolo sulla via di trasmissione con la freccia curva della rotazione del piano di polarizzazione.",
      "Rotateur de polarisation : un rectangle sur la voie de transmission avec la flèche courbe de la rotation du plan de polarisation."),
    T("Polarisationsdreher, Polarisation, Faraday-Dreher, Drehfeld, Ferrit, Wellenleiter",
      "polarization rotator, polarization, Faraday rotator, field rotation, ferrite, waveguide",
      "rotador de polarización, polarización, rotador de Faraday, ferrita, guía de onda",
      "rotatore di polarizzazione, polarizzazione, rotatore di Faraday, ferrite, guida d'onda",
      "rotateur de polarisation, polarisation, rotateur de Faraday, ferrite, guide d'ondes"),
    LR,
    [on_path(5, 15), ring(10, 5, 2.3, -60, 200),
     arrowhead((r3(10 + 2.3 * math.cos(math.radians(208))), r3(5 + 2.3 * math.sin(math.radians(208)))),
               (r3(10 + 2.3 * math.cos(math.radians(180))), r3(5 + 2.3 * math.sin(math.radians(180)))), 1.5, 1.2),
     line((8.4, 3.4), (11.6, 6.6))],
    text="top",
    comment="Polarisationsdreher: ein Rechteck 10 x 7 mm auf dem Übertragungsweg, waagrecht 20 x 10 mm, darin ein\n"
            "Bogenpfeil (Radius 2,3 mm) um einen schrägen Strich (die gedrehte Polarisationsebene).  Visios „Polaris.\n"
            "Drehfeld“.  Unsicher: die Form (eigene Annahme).",
))

# ---------------------------------------------------------------- cavity resonator
TWO = "User.Ports=0"
add(Sym(
    "Cavity resonator", "cavity_resonator", 20, 10,
    T("Hohlraumresonator", "Cavity resonator", "Resonador de cavidad", "Risonatore a cavità", "Résonateur à cavité"),
    T("Hohlraumresonator: ein Rechteck mit doppelter Wand, als Durchgangsresonator mit zwei Toren oder als Reaktionsresonator mit einem.",
      "Cavity resonator: a rectangle with a double wall, as a transmission resonator with two ports or as a reaction resonator with one.",
      "Resonador de cavidad: un rectángulo de doble pared, como resonador de transmisión con dos puertos o de reacción con uno.",
      "Risonatore a cavità: un rettangolo a doppia parete, come risonatore di trasmissione con due porte o di reazione con una.",
      "Résonateur à cavité : un rectangle à double paroi, en résonateur de transmission à deux accès ou de réaction à un accès."),
    T("Hohlraumresonator, Resonator, Topfkreis, Hohlraum, Schwingkreis, Wellenleiter, Hochfrequenz",
      "cavity resonator, resonator, cavity, resonant circuit, waveguide, microwave",
      "resonador de cavidad, resonador, cavidad, circuito resonante, guía de onda, microondas",
      "risonatore a cavità, risonatore, cavità, circuito risonante, guida d'onda, microonde",
      "résonateur à cavité, résonateur, cavité, circuit résonant, guide d'ondes, hyperfréquence"),
    [(0, 5, "L"),
     # with one port the second point lies on the first
     ("raw", f"IF({TWO},Width,0)", "Height*0.5", f"IF({TWO},-1,1)", "0")],
    [rect(5, 1, 15, 9), rect(6.4, 2.4, 13.6, 7.6, kind="line"), line((0, 5), (5, 5)), line((15, 5), (20, 5), show=TWO)],
    text="top",
    choices=[Choice("Ports", T("Tore", "Ports", "Puertos", "Porte", "Accès"),
                    T("Durchgangsresonator (zwei Tore) oder Reaktionsresonator (ein Tor)", "Transmission resonator (two ports) or reaction resonator (one port)",
                      "Resonador de transmisión (dos puertos) o de reacción (un puerto)", "Risonatore di trasmissione (due porte) o di reazione (una porta)",
                      "Résonateur de transmission (deux accès) ou de réaction (un accès)"),
                    [T("Zwei", "Two", "Dos", "Due", "Deux"), T("Eins", "One", "Uno", "Una", "Un")])],
    comment="Hohlraumresonator: ein Rechteck 10 x 8 mm mit doppelter Wand (innen 7,2 x 5,2 mm) auf dem Übertragungsweg,\n"
            "waagrecht 20 x 10 mm; zwei Tore (Durchgang) oder nur das linke (Reaktion, Kontextmenü; dann liegt der\n"
            "zweite Punkt auf dem ersten).  Visios „Resonator“.  Unsicher: die Form (eigene Annahme).",
))

# ---------------------------------------------------------------- balun
add(Sym(
    "Balun", "balun", 20, 20,
    T("Symmetrierglied (Balun)", "Balun", "Balun (simetrizador)", "Balun (simmetrizzatore)", "Symétriseur (balun)"),
    T("Symmetrierglied (Balun) als Umsetzer nach IEC 60617-2: von der unsymmetrischen Koaxialseite (links) auf die symmetrische Zweidrahtseite (rechts).",
      "Balun as a converter to IEC 60617-2: from the unbalanced coaxial side (left) to the balanced two-wire side (right).",
      "Balun como convertidor según IEC 60617-2: del lado coaxial asimétrico (izquierda) al lado simétrico de dos hilos (derecha).",
      "Balun come convertitore secondo IEC 60617-2: dal lato coassiale sbilanciato (sinistra) al lato bilanciato a due fili (destra).",
      "Symétriseur en convertisseur selon la CEI 60617-2 : du côté coaxial asymétrique (gauche) au côté symétrique bifilaire (droite)."),
    T("Symmetrierglied, Balun, Symmetrierübertrager, unsymmetrisch, symmetrisch, Koaxial, Antenne",
      "balun, balanced, unbalanced, balun transformer, coaxial, antenna, matching",
      "balun, simetrizador, simétrico, asimétrico, coaxial, antena",
      "balun, simmetrizzatore, bilanciato, sbilanciato, coassiale, antenna",
      "balun, symétriseur, symétrique, asymétrique, coaxial, antenne"),
    [(0, 10, "L"), (20, 15, "R"), (20, 5, "R")],
    [rect(4, 4, 16, 16), line((4, 4), (16, 16)), line((0, 10), (4, 10)), line((16, 15), (20, 15)), line((16, 5), (20, 5)),
     circle(7.2, 12.8, 1.6, kind="line"), line((5.4, 11.2), (9, 11.2)),
     line((10.8, 8.2), (14.2, 8.2)), line((10.8, 6.6), (14.2, 6.6))],
    text="top",
    comment="Symmetrierglied (Balun): der Umsetzer nach IEC 60617-2 (Quadrat 12 mm mit Diagonale) im Kasten 20 x 20 mm,\n"
            "links oben das Kennzeichen der Koaxialleitung (IEC 60617-3: Kreis mit Tangente), rechts unten zwei\n"
            "parallele Striche (symmetrische Zweidrahtleitung); ein Anschluss links auf halber Höhe, zwei rechts je\n"
            "5 mm über und unter der Mitte.  Visios „Balun“.  Unsicher: die Form (eigene Zusammensetzung).",
))

# ---------------------------------------------------------------- frequency filter (as the filter of elec_telecom)
add(Sym(
    "Frequency filter", "frequency_filter", 20, 10,
    T("Frequenzfilter", "Frequency filter", "Filtro de frecuencia", "Filtro di frequenza", "Filtre de fréquence"),
    T("Frequenzfilter nach IEC 60617-10: ein Kasten mit drei Wechselstromzeichen für die Frequenzbänder; gesperrte Bänder durchgestrichen.",
      "Frequency filter to IEC 60617-10: a box with three AC signs for the frequency bands; bands that are stopped struck through.",
      "Filtro de frecuencia según IEC 60617-10: un rectángulo con tres signos de alterna para las bandas de frecuencia; las bandas suprimidas tachadas.",
      "Filtro di frequenza secondo IEC 60617-10: un rettangolo con tre segni di alternata per le bande di frequenza; le bande soppresse barrate.",
      "Filtre de fréquence selon la CEI 60617-10 : un rectangle avec trois signes alternatifs pour les bandes de fréquence ; les bandes arrêtées barrées."),
    T("Frequenzfilter, Filter, Tiefpass, Hochpass, Bandpass, Bandsperre, Hochfrequenz, IEC 60617-10",
      "frequency filter, filter, low-pass, high-pass, band-pass, band-stop, radio frequency, IEC 60617-10",
      "filtro de frecuencia, filtro, paso bajo, paso alto, paso banda, banda eliminada, IEC 60617-10",
      "filtro di frequenza, filtro, passa-basso, passa-alto, passa-banda, elimina-banda, IEC 60617-10",
      "filtre de fréquence, filtre, passe-bas, passe-haut, passe-bande, coupe-bande, CEI 60617-10"),
    LR,
    [rect(5, 0.5, 15, 9.5), line((0, 5), (5, 5)), line((15, 5), (20, 5)),
     tilde(10, 7.6), tilde(10, 5), tilde(10, 2.4),
     cross(10, 7.6, show="OR(User.Type=1,User.Type=3)"), cross(10, 2.4, show="OR(User.Type=2,User.Type=3)"),
     cross(10, 5, show="User.Type=4")],
    text="top",
    choices=[Choice("Type", KIND,
                    T("Allgemein, Tiefpass, Hochpass, Bandpass oder Bandsperre", "General, low-pass, high-pass, band-pass or band-stop",
                      "General, paso bajo, paso alto, paso banda o banda eliminada", "Generale, passa-basso, passa-alto, passa-banda o elimina-banda",
                      "Général, passe-bas, passe-haut, passe-bande ou coupe-bande"),
                    FILTERS)],
    comment="Frequenzfilter (IEC 60617-10): dieselbe Zeichnung wie „Filter“ in elec_telecom (sym_tele.py), Rechteck\n"
            "10 x 9 mm mit drei Wechselstromzeichen, Art im Kontextmenü.  Visios „Frequenzfilter“.",
))

# ---------------------------------------------------------------- ferrite bead
_u = (math.cos(math.radians(65)), math.sin(math.radians(65)))
_v = (-_u[1], _u[0])


def _c(a, b):
    return (r3(10 + _u[0] * a + _v[0] * b), r3(5 + _u[1] * a + _v[1] * b))


add(Sym(
    "Ferrite bead", "ferrite_bead", 20, 10,
    T("Ferritperle", "Ferrite bead", "Perla de ferrita", "Perla di ferrite", "Perle de ferrite"),
    T("Ferritperle auf einem Leiter: ein kleiner schräger Körper, durch den der Leiter läuft; dämpft Hochfrequenz.",
      "Ferrite bead on a conductor: a small oblique body the conductor passes through; damps high frequency.",
      "Perla de ferrita sobre un conductor: un pequeño cuerpo oblicuo atravesado por el conductor; amortigua la alta frecuencia.",
      "Perla di ferrite su un conduttore: un piccolo corpo obliquo attraversato dal conduttore; smorza l'alta frequenza.",
      "Perle de ferrite sur un conducteur : un petit corps oblique traversé par le conducteur ; amortit la haute fréquence."),
    T("Ferritperle, Ferrit, Ferritkern, Entstörung, Drossel, EMV, Hochfrequenz",
      "ferrite bead, ferrite, ferrite core, suppression, choke, EMC, high frequency",
      "perla de ferrita, ferrita, supresión, choque, CEM, alta frecuencia",
      "perla di ferrite, ferrite, soppressione, impedenza, EMC, alta frequenza",
      "perle de ferrite, ferrite, antiparasitage, self, CEM, haute fréquence"),
    LR,
    [body(_c(-3.2, -1.1), _c(3.2, -1.1), _c(3.2, 1.1), _c(-3.2, 1.1)), line((0, 5), (20, 5))],
    text="top",
    comment="Ferritperle (IEC 60617-6, Ferritkern auf einem Leiter): der Leiter waagrecht durch den Kasten 20 x 10 mm,\n"
            "in der Mitte ein schräger Körper 6,4 x 2,2 mm (65 Grad), durch den er läuft.  Visios „Ferritperlen…“.\n"
            "Unsicher: die Form (eigene Annahme).",
))

# ---------------------------------------------------------------- waveguide section (IEC 60617-10)
SEC = "User.Section"
add(Sym(
    "Waveguide", "waveguide", 20, 10,
    T("Hohlleiter", "Waveguide", "Guía de onda", "Guida d'onda", "Guide d'ondes"),
    T("Hohlleiter, Wellenleiterabschnitt nach IEC 60617-10: der Übertragungsweg mit dem Kennzeichen des Querschnitts (rechteckig, rund, elliptisch, Steghohlleiter).",
      "Waveguide section to IEC 60617-10: the transmission path with the qualifier of its cross-section (rectangular, circular, elliptical, ridged).",
      "Tramo de guía de onda según IEC 60617-10: la vía de transmisión con el símbolo de su sección (rectangular, circular, elíptica, con resaltes).",
      "Tratto di guida d'onda secondo IEC 60617-10: la via di trasmissione con il simbolo della sezione (rettangolare, circolare, ellittica, a cresta).",
      "Tronçon de guide d'ondes selon la CEI 60617-10 : la voie de transmission avec le symbole de sa section (rectangulaire, circulaire, elliptique, à moulures)."),
    T("Hohlleiter, Wellenleiter, Rechteckhohlleiter, Rundhohlleiter, elliptisch, Steghohlleiter, IEC 60617-10",
      "waveguide, rectangular waveguide, circular waveguide, elliptical, ridged waveguide, microwave, IEC 60617-10",
      "guía de onda, guía rectangular, guía circular, elíptica, guía con resaltes, IEC 60617-10",
      "guida d'onda, guida rettangolare, guida circolare, ellittica, guida a cresta, IEC 60617-10",
      "guide d'ondes, guide rectangulaire, guide circulaire, elliptique, guide à moulures, CEI 60617-10"),
    LR,
    [line((0, 5), (7, 5), show=f"{SEC}<>1"), line((13, 5), (20, 5), show=f"{SEC}<>1"),
     rect(7, 3.2, 13, 6.8, show=f"{SEC}=0"),
     line((0, 5), (8, 5), show=f"{SEC}=1"), circle(10, 5, 2, show=f"{SEC}=1"), line((12, 5), (20, 5), show=f"{SEC}=1"),
     body(*ell_pts(10, 5, 3, 1.8)[:-1], show=f"{SEC}=2"),
     body((7, 3), (9.2, 3), (9.2, 4), (10.8, 4), (10.8, 3), (13, 3), (13, 7), (10.8, 7), (10.8, 6), (9.2, 6), (9.2, 7), (7, 7),
          show=f"{SEC}=3")],
    text="top",
    choices=[Choice("Section", T("Querschnitt", "Cross-section", "Sección", "Sezione", "Section"),
                    T("Rechteckig, rund, elliptisch oder Steghohlleiter", "Rectangular, circular, elliptical or ridged",
                      "Rectangular, circular, elíptica o con resaltes", "Rettangolare, circolare, ellittica o a cresta",
                      "Rectangulaire, circulaire, elliptique ou à moulures"),
                    [T("Rechteckig", "Rectangular", "Rectangular", "Rettangolare", "Rectangulaire"),
                     T("Rund", "Circular", "Circular", "Circolare", "Circulaire"),
                     T("Elliptisch", "Elliptical", "Elíptica", "Ellittica", "Elliptique"),
                     T("Steghohlleiter", "Ridged", "Con resaltes", "A cresta", "À moulures")])],
    comment="Hohlleiter, Wellenleiterabschnitt (IEC 60617-10, Hohlleiter): der Übertragungsweg waagrecht durch den Kasten\n"
            "20 x 10 mm, in der Mitte das Kennzeichen des Querschnitts: Rechteck 6 x 3,6 mm, Kreis 4 mm, Ellipse\n"
            "6 x 3,6 mm oder das Rechteck mit zwei Stegen (Kontextmenü).  Visios „Wellenstrec…“.",
))

# ---------------------------------------------------------------- laser, maser
add(Sym(
    "Laser, maser", "laser", 20, 10,
    T("Laser, Maser", "Laser, maser", "Láser, máser", "Laser, maser", "Laser, maser"),
    T("Laser bzw. Maser als Funktionsblock: ein Rechteck mit LASER oder MASER, rechts die Pfeile der austretenden Strahlung (IEC 60617-2), links die Anregung.",
      "Laser or maser as a function block: a rectangle with LASER or MASER, on the right the arrows of the emitted radiation (IEC 60617-2), on the left the pump.",
      "Láser o máser como bloque funcional: un rectángulo con LASER o MASER, a la derecha las flechas de la radiación emitida (IEC 60617-2), a la izquierda el bombeo.",
      "Laser o maser come blocco funzionale: un rettangolo con LASER o MASER, a destra le frecce della radiazione emessa (IEC 60617-2), a sinistra il pompaggio.",
      "Laser ou maser en bloc fonctionnel : un rectangle avec LASER ou MASER, à droite les flèches du rayonnement émis (CEI 60617-2), à gauche le pompage."),
    T("Laser, Maser, kohärente Strahlung, Lichtquelle, Mikrowelle, Strahlung, optisch",
      "laser, maser, coherent radiation, light source, microwave, radiation, optical",
      "láser, máser, radiación coherente, fuente de luz, microondas, radiación",
      "laser, maser, radiazione coerente, sorgente di luce, microonde, radiazione",
      "laser, maser, rayonnement cohérent, source lumineuse, hyperfréquence, rayonnement"),
    [(0, 5, "L")],
    [rect(3, 1.5, 15, 8.5), line((0, 5), (3, 5)),
     text("LASER", 9, 5, 2.2, show="User.Type=0"), text("MASER", 9, 5, 2.2, show="User.Type=1"),
     arr((15.4, 6.2), (19.6, 8.4), 1.5, 1.1), arr((15.4, 3.4), (19.6, 5.6), 1.5, 1.1)],
    text="top",
    choices=[Choice("Type", KIND,
                    T("Laser (Licht) oder Maser (Mikrowellen)", "Laser (light) or maser (microwaves)", "Láser (luz) o máser (microondas)",
                      "Laser (luce) o maser (microonde)", "Laser (lumière) ou maser (hyperfréquences)"),
                    [T("Laser", "Laser", "Láser", "Laser", "Laser"), T("Maser", "Maser", "Máser", "Maser", "Maser")])],
    comment="Laser bzw. Maser als Funktionsblock (IEC 60617-2, Objekt mit Kennzeichen): ein Rechteck 12 x 7 mm mit LASER\n"
            "oder MASER (Kontextmenü), rechts zwei parallele Pfeile der austretenden Strahlung, links der Anschluss der\n"
            "Anregung (Pumpe); Kasten 20 x 10 mm.  Visios „Laser/ Maser“; „Rubinlaser“ entfällt (IEC kennt keine\n"
            "Laserarten als Symbol).  Unsicher: die Form (eigene Zusammensetzung).",
))

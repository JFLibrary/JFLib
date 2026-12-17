# sym_qual2.py -- (JD35) more symbols of "Kennzeichen und Schaltgruppen" (stencils/elec_qualifying,
# SH-059) for make_electrical.py: the connections of windings of IEC 60617-6 (two-, four- and six-phase,
# T connection, separate windings), and the general qualifiers of IEC 60617-2 (number of phases,
# radiation, polarity, neutral and mid-wire, coaxial, electret), in their DIN EN form (F14), drawn anew;
# no IEEE 315 forms.  Like the probe's star, delta and zigzag (sym_qual.py) they stand on their own in a
# 10 x 10 mm box without terminals and are laid into or beside another symbol.  Coordinates in mm inside
# the box (x right, y up).

import math

from make_electrical import T, Sym, Choice, line, rect, circle, arrow, plus, minus
from strokes import text

SYMBOLS = []
CAT = "Electrical;Qualifier"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def r3(v):
    return round(v, 3)


def qual(nameu, file, names, desc, keys, draw, comment, choices=()):
    return add(Sym(nameu, file, 10, 10, names, desc, keys, [], draw, text="right", objtype=0, comment=comment,
                   choices=choices))


def pol(cx, cy, r, deg):
    a = math.radians(deg)
    return (r3(cx + r * math.cos(a)), r3(cy + r * math.sin(a)))


KIND = T("Art", "Kind", "Tipo", "Tipo", "Type")

# ---------------------------------------------------------------- two-phase (06-02)
CONDUCTORS = Choice("Conductors", T("Leiter", "Conductors", "Conductores", "Conduttori", "Conducteurs"),
                    T("Dreileiter (die Wicklungen verkettet) oder Vierleiter (zwei getrennte Wicklungen)",
                      "Three-wire (the windings joined) or four-wire (two separate windings)",
                      "Tres hilos (devanados unidos) o cuatro hilos (dos devanados separados)",
                      "Tre fili (avvolgimenti uniti) o quattro fili (due avvolgimenti separati)",
                      "Trois fils (enroulements reliés) ou quatre fils (deux enroulements séparés)"),
                    [T("Dreileiter", "Three-wire", "Tres hilos", "Tre fili", "Trois fils"),
                     T("Vierleiter", "Four-wire", "Cuatro hilos", "Quattro fili", "Quatre fils")])
qual("Two-phase connection", "two_phase",
     T("Zweiphasenschaltung", "Two-phase connection", "Conexión bifásica", "Collegamento bifase", "Couplage diphasé"),
     T("Kennzeichen Zweiphasenwicklung nach IEC 60617-6: zwei Striche im rechten Winkel, verkettet (Dreileiter) oder getrennt (Vierleiter).",
       "Qualifier two-phase winding to IEC 60617-6: two strokes at a right angle, joined (three-wire) or separate (four-wire).",
       "Símbolo de devanado bifásico según IEC 60617-6: dos trazos en ángulo recto, unidos (tres hilos) o separados (cuatro hilos).",
       "Simbolo di avvolgimento bifase secondo IEC 60617-6: due tratti ad angolo retto, uniti (tre fili) o separati (quattro fili).",
       "Symbole d'enroulement diphasé selon la CEI 60617-6 : deux traits à angle droit, reliés (trois fils) ou séparés (quatre fils)."),
     T("Zweiphasen, zweiphasig, Zweiphasenwicklung, Dreileiter, Vierleiter, Schaltgruppe, IEC 60617-6",
       "two-phase, two-phase winding, quarter-phase, three-wire, four-wire, vector group, IEC 60617-6",
       "bifásico, devanado bifásico, tres hilos, cuatro hilos, grupo de conexión, IEC 60617-6",
       "bifase, avvolgimento bifase, tre fili, quattro fili, gruppo vettoriale, IEC 60617-6",
       "diphasé, enroulement diphasé, trois fils, quatre fils, couplage, CEI 60617-6"),
     [line((1.75, 8.25), (1.75, 1.75), (8.25, 1.75), show="User.Conductors=0"),
      line((1.75, 8.25), (1.75, 3.15), show="User.Conductors=1"), line((3.15, 1.75), (8.25, 1.75), show="User.Conductors=1")],
     "Zweiphasenwicklung (IEC 60617-6, Schaltungen von Wicklungen): zwei Striche 6,5 mm im rechten Winkel.\n"
     "Leiter im Kontextmenü: Dreileiter (in der Ecke verkettet) oder Vierleiter (zwei getrennte Wicklungen, die\n"
     "Ecke 1,4 mm offen).  Visios „2-Phasen 3-Draht“ und „2-Phasen 4-Draht“.  Unsicher: die Form des\n"
     "Vierleiter-Kennzeichens (eigene Annahme).",
     choices=[CONDUCTORS])

# ---------------------------------------------------------------- four-phase (06-02)
qual("Four-phase connection", "four_phase",
     T("Vierphasenschaltung", "Four-phase connection", "Conexión tetrafásica", "Collegamento tetrafase", "Couplage tétraphasé"),
     T("Kennzeichen Vierphasenwicklung nach IEC 60617-6: ein Kreuz aus vier Strichen mit gemeinsamem Mittelpunkt.",
       "Qualifier four-phase winding to IEC 60617-6: a cross of four strokes with a common centre.",
       "Símbolo de devanado tetrafásico según IEC 60617-6: una cruz de cuatro trazos con centro común.",
       "Simbolo di avvolgimento tetrafase secondo IEC 60617-6: una croce di quattro tratti con centro comune.",
       "Symbole d'enroulement tétraphasé selon la CEI 60617-6 : une croix de quatre traits à centre commun."),
     T("Vierphasen, vierphasig, Vierphasenwicklung, Kreuz, Mittelpunkt, Schaltgruppe, IEC 60617-6",
       "four-phase, four-phase winding, cross, centre point, neutral, vector group, IEC 60617-6",
       "tetrafásico, devanado tetrafásico, cruz, punto central, grupo de conexión, IEC 60617-6",
       "tetrafase, avvolgimento tetrafase, croce, centro, gruppo vettoriale, IEC 60617-6",
       "tétraphasé, enroulement tétraphasé, croix, point milieu, couplage, CEI 60617-6"),
     [line((0.8, 5), (9.2, 5)), line((5, 0.8), (5, 9.2))],
     "Vierphasenwicklung mit herausgeführtem Mittelpunkt (IEC 60617-6): ein Kreuz aus zwei Strichen 8,4 mm.\n"
     "Visios „4-Phasen“.")

# ---------------------------------------------------------------- T connection (06-02)
qual("T connection", "t_connection",
     T("T-Schaltung", "T connection", "Conexión en T", "Collegamento a T", "Couplage en T"),
     T("Kennzeichen Dreiphasenwicklung in T-Schaltung (Scott-Schaltung) nach IEC 60617-6.",
       "Qualifier three-phase winding in T connection (Scott connection) to IEC 60617-6.",
       "Símbolo de devanado trifásico en conexión en T (conexión Scott) según IEC 60617-6.",
       "Simbolo di avvolgimento trifase con collegamento a T (collegamento Scott) secondo IEC 60617-6.",
       "Symbole d'enroulement triphasé en couplage en T (couplage Scott) selon la CEI 60617-6."),
     T("T-Schaltung, Scott-Schaltung, dreiphasig, Wicklung, Schaltgruppe, IEC 60617-6",
       "T connection, Scott connection, Scott-T, three-phase, winding, vector group, IEC 60617-6",
       "conexión en T, conexión Scott, trifásica, devanado, IEC 60617-6",
       "collegamento a T, collegamento Scott, trifase, avvolgimento, IEC 60617-6",
       "couplage en T, couplage Scott, triphasé, enroulement, CEI 60617-6"),
     [line((1.2, 8), (8.8, 8)), line((5, 8), (5, 1.4))],
     "Dreiphasenwicklung in T-Schaltung (IEC 60617-6): ein Querstrich 7,6 mm, aus seiner Mitte ein Strich\n"
     "6,6 mm nach unten.  Visios „3-Phasen (T)“.")

# ---------------------------------------------------------------- six-phase (06-02)
SIX = Choice("Kind", KIND,
             T("Doppelstern, Doppeldreieck, Sechseck (Polygon), Sechsphasenstern oder Gabelschaltung",
               "Double star, double delta, hexagon (polygon), six-phase star or fork connection",
               "Doble estrella, doble triángulo, hexágono (polígono), estrella hexafásica o conexión en horquilla",
               "Doppia stella, doppio triangolo, esagono (poligono), stella esafase o collegamento a forcella",
               "Double étoile, double triangle, hexagone (polygone), étoile hexaphasée ou couplage en fourche"),
             [T("Doppelstern", "Double star", "Doble estrella", "Doppia stella", "Double étoile"),
              T("Doppeldreieck", "Double delta", "Doble triángulo", "Doppio triangolo", "Double triangle"),
              T("Sechseck (Polygon)", "Hexagon (polygon)", "Hexágono (polígono)", "Esagono (poligono)", "Hexagone (polygone)"),
              T("Sechsphasenstern", "Six-phase star", "Estrella hexafásica", "Stella esafase", "Étoile hexaphasée"),
              T("Gabelschaltung", "Fork connection", "Conexión en horquilla", "Collegamento a forcella", "Couplage en fourche")])


def _star(cx, cy, r, degs, show):
    return [line((cx, cy), pol(cx, cy, r, d), show=show) for d in degs]


_six = []
# double star: an upright star on the left, a turned one on the right (two neutrals)
_six += _star(2.85, 5.5, 2.1, (90, 210, 330), "User.Kind=0") + _star(7.15, 4.5, 2.1, (270, 30, 150), "User.Kind=0")
# double delta: two triangles, one point up, one point down
_six += [line(*([pol(5, 5, 4.2, d) for d in (90, 210, 330, 90)]), show="User.Kind=1"),
         line(*([pol(5, 5, 4.2, d) for d in (270, 30, 150, 270)]), show="User.Kind=1")]
# hexagon (polygon)
_six += [line(*([pol(5, 5, 4.2, d) for d in range(0, 361, 60)]), show="User.Kind=2")]
# six-phase star
_six += _star(5, 5, 4.2, range(90, 450, 60), "User.Kind=3")
# fork: three arms, each forking into two
for d in (90, 210, 330):
    m = pol(5, 5, 2.4, d)
    _six += [line((5, 5), m, show="User.Kind=4"),
             line(pol(m[0], m[1], 2.0, d + 35), m, pol(m[0], m[1], 2.0, d - 35), show="User.Kind=4")]
qual("Six-phase connection", "six_phase",
     T("Sechsphasenschaltung", "Six-phase connection", "Conexión hexafásica", "Collegamento esafase", "Couplage hexaphasé"),
     T("Kennzeichen Sechsphasenwicklung nach IEC 60617-6: Doppelstern, Doppeldreieck, Sechseck, Sechsphasenstern oder Gabelschaltung.",
       "Qualifier six-phase winding to IEC 60617-6: double star, double delta, hexagon, six-phase star or fork connection.",
       "Símbolo de devanado hexafásico según IEC 60617-6: doble estrella, doble triángulo, hexágono, estrella o horquilla.",
       "Simbolo di avvolgimento esafase secondo IEC 60617-6: doppia stella, doppio triangolo, esagono, stella o forcella.",
       "Symbole d'enroulement hexaphasé selon la CEI 60617-6 : double étoile, double triangle, hexagone, étoile ou fourche."),
     T("Sechsphasen, Doppelstern, Doppeldreieck, Sechseck, Gabelschaltung, Stromrichtertransformator, IEC 60617-6",
       "six-phase, double star, double delta, hexagon, fork connection, rectifier transformer, IEC 60617-6",
       "hexafásico, doble estrella, doble triángulo, hexágono, horquilla, transformador rectificador, IEC 60617-6",
       "esafase, doppia stella, doppio triangolo, esagono, forcella, trasformatore raddrizzatore, IEC 60617-6",
       "hexaphasé, double étoile, double triangle, hexagone, fourche, transformateur redresseur, CEI 60617-6"),
     _six,
     "Sechsphasenwicklung (IEC 60617-6): Art im Kontextmenü: Doppelstern (zwei Sterne 2,1 mm, der rechte\n"
     "gedreht, getrennte Sternpunkte), Doppeldreieck (zwei Dreiecke, Spitze oben und unten), Sechseck\n"
     "(Polygonschaltung), Sechsphasenstern (sechs Striche aus der Mitte), Gabelschaltung (drei Arme, jeder\n"
     "gabelt sich in zwei).  Ein Master für Visios „6-Phasen Doppelstern“, „6-Phasen Doppeldreieck“, „6-Phasen-\n"
     "Hexagonal“ und „6-Phasen Aufspaltung“.  Unsicher: Doppelstern und Doppeldreieck nebeneinander bzw.\n"
     "ineinander (eigene Annahme).",
     choices=[SIX])

# ---------------------------------------------------------------- separate windings (06-02)
qual("Separate windings", "separate_windings",
     T("Drei getrennte Wicklungen", "Three separate windings", "Tres devanados separados", "Tre avvolgimenti separati",
       "Trois enroulements séparés"),
     T("Kennzeichen Dreiphasenwicklung, Phasen nicht verkettet, nach IEC 60617-6: drei getrennte Striche.",
       "Qualifier three-phase winding, phases not interconnected, to IEC 60617-6: three separate strokes.",
       "Símbolo de devanado trifásico con fases no conectadas según IEC 60617-6: tres trazos separados.",
       "Simbolo di avvolgimento trifase a fasi non collegate secondo IEC 60617-6: tre tratti separati.",
       "Symbole d'enroulement triphasé à phases non reliées selon la CEI 60617-6 : trois traits séparés."),
     T("getrennte Wicklungen, nicht verkettet, offene Wicklungen, dreiphasig, Sechsleiter, IEC 60617-6",
       "separate windings, not interconnected, open windings, three-phase, six-wire, IEC 60617-6",
       "devanados separados, no conectados, trifásico, seis hilos, IEC 60617-6",
       "avvolgimenti separati, non collegati, trifase, sei fili, IEC 60617-6",
       "enroulements séparés, non reliés, triphasé, six fils, CEI 60617-6"),
     [line((x, 1.8), (x, 8.2)) for x in (2.8, 5, 7.2)],
     "Dreiphasenwicklung, Phasen nicht verkettet (IEC 60617-6): drei getrennte senkrechte Striche 6,4 mm im\n"
     "Abstand 2,2 mm.  Visios „3 separate Wicklungen“.  Unsicher: die Form (eigene Annahme).")

# ---------------------------------------------------------------- number of phases (02-02)
PHASES = [("m~", T("m~ (m Phasen)", "m~ (m phases)", "m~ (m fases)", "m~ (m fasi)", "m~ (m phases)")),
          ("2~", T("2~ (zweiphasig)", "2~ (two-phase)", "2~ (bifásica)", "2~ (bifase)", "2~ (diphasé)")),
          ("3~", T("3~ (dreiphasig)", "3~ (three-phase)", "3~ (trifásica)", "3~ (trifase)", "3~ (triphasé)")),
          ("3N~", T("3N~ (mit Neutralleiter)", "3N~ (with neutral)", "3N~ (con neutro)", "3N~ (con neutro)", "3N~ (avec neutre)"))]
qual("Polyphase", "polyphase",
     T("Mehrphasen-Wechselstrom", "Polyphase", "Corriente polifásica", "Corrente polifase", "Courant polyphasé"),
     T("Kennzeichen Mehrphasen-Wechselstrom nach IEC 60617-2: die Zahl der Phasen vor dem Wechselstromzeichen (m~, 3~, 3N~).",
       "Qualifier polyphase alternating current to IEC 60617-2: the number of phases before the AC sign (m~, 3~, 3N~).",
       "Símbolo de corriente alterna polifásica según IEC 60617-2: el número de fases delante del signo de alterna (m~, 3~, 3N~).",
       "Simbolo di corrente alternata polifase secondo IEC 60617-2: il numero di fasi davanti al segno di alternata (m~, 3~, 3N~).",
       "Symbole de courant alternatif polyphasé selon la CEI 60617-2 : le nombre de phases devant le signe alternatif (m~, 3~, 3N~)."),
     T("Mehrphasen, Wechselstrom, Drehstrom, Phasenzahl, 3~, 3N~, Stromart, IEC 60617-2",
       "polyphase, alternating current, three-phase, number of phases, 3~, 3N~, kind of current, IEC 60617-2",
       "polifásica, corriente alterna, trifásica, número de fases, 3N~, IEC 60617-2",
       "polifase, corrente alternata, trifase, numero di fasi, 3N~, IEC 60617-2",
       "polyphasé, courant alternatif, triphasé, nombre de phases, 3N~, CEI 60617-2"),
     [text(s, 5, 5, 4.0, show=f"User.Phases={k}") for k, (s, _) in enumerate(PHASES)],
     "Mehrphasen-Wechselstrom (IEC 60617-2, Stromarten): die Phasenzahl vor dem Wechselstromzeichen in\n"
     "Strichschrift 4 mm.  Phasenzahl im Kontextmenü: m~ (allgemein), 2~, 3~, 3N~ (mit Neutralleiter).\n"
     "Visios „Mehrfachphase“.",
     choices=[Choice("Phases", T("Phasen", "Phases", "Fases", "Fasi", "Phases"),
                     T("Die Zahl der Phasen: allgemein m, zwei, drei oder drei mit Neutralleiter",
                       "The number of phases: m in general, two, three or three with neutral",
                       "El número de fases: m en general, dos, tres o tres con neutro",
                       "Il numero di fasi: m in generale, due, tre o tre con neutro",
                       "Le nombre de phases : m en général, deux, trois ou trois avec neutre"),
                     [p[1] for p in PHASES])])

# ---------------------------------------------------------------- radiation (02-09)
RAD_DIR = (math.cos(math.radians(-45)), math.sin(math.radians(-45)))
RAD_N = (-RAD_DIR[1], RAD_DIR[0])        # across the arrows


def _ray(off, kind):
    """an arrow 6.2 mm long pointing down to the right, `off` mm across the middle of the box"""
    cx, cy = 5 + RAD_N[0] * off, 5 + RAD_N[1] * off
    frm = (r3(cx - RAD_DIR[0] * 3.1), r3(cy - RAD_DIR[1] * 3.1))
    tip = (r3(cx + RAD_DIR[0] * 3.1), r3(cy + RAD_DIR[1] * 3.1))
    show = f"User.Kind={kind}"
    if kind == 0:
        return arrow(frm, tip, 1.8, 1.4, show=show)
    # ionizing: a small circle at the tail, the shaft from its edge
    r = 0.6
    start = (r3(frm[0] + RAD_DIR[0] * r), r3(frm[1] + RAD_DIR[1] * r))
    return [circle(frm[0], frm[1], r, kind="line", show=show)] + arrow(start, tip, 1.8, 1.4, show=show)


qual("Radiation", "radiation",
     T("Strahlung", "Radiation", "Radiación", "Radiazione", "Rayonnement"),
     T("Kennzeichen Strahlung nach IEC 60617-2: zwei parallele Pfeile, nicht ionisierend (Licht, Funk) oder ionisierend.",
       "Qualifier radiation to IEC 60617-2: two parallel arrows, non-ionizing (light, radio) or ionizing.",
       "Símbolo de radiación según IEC 60617-2: dos flechas paralelas, no ionizante (luz, radio) o ionizante.",
       "Simbolo di radiazione secondo IEC 60617-2: due frecce parallele, non ionizzante (luce, radio) o ionizzante.",
       "Symbole de rayonnement selon la CEI 60617-2 : deux flèches parallèles, non ionisant (lumière, radio) ou ionisant."),
     T("Strahlung, Licht, Lichtstrahlung, ionisierend, nicht ionisierend, Strahlungspfeile, optisch, IEC 60617-2",
       "radiation, light, ionizing, non-ionizing, radiation arrows, optical, photosensitive, IEC 60617-2",
       "radiación, luz, ionizante, no ionizante, flechas, óptico, IEC 60617-2",
       "radiazione, luce, ionizzante, non ionizzante, frecce, ottico, IEC 60617-2",
       "rayonnement, lumière, ionisant, non ionisant, flèches, optique, CEI 60617-2"),
     [_ray(off, k) for k in (0, 1) for off in (-1.4, 1.4)],
     "Strahlung (IEC 60617-2, Strahlung): zwei parallele Pfeile 6,2 mm im Abstand 2,8 mm, schräg nach rechts\n"
     "unten (drehen oder spiegeln für die Richtung).  Art im Kontextmenü: nicht ionisierend (elektromagnetisch,\n"
     "Licht, Funk) oder ionisierend (ein kleiner Kreis am Ende jedes Pfeils).  Visios „Strahlung“.  Unsicher:\n"
     "die Form der ionisierenden Strahlung (eigene Annahme); die kohärente Strahlung fehlt (Form nicht\n"
     "sicher bekannt).",
     choices=[Choice("Kind", KIND,
                     T("Nicht ionisierende (Licht, Funk) oder ionisierende Strahlung",
                       "Non-ionizing (light, radio) or ionizing radiation",
                       "Radiación no ionizante (luz, radio) o ionizante", "Radiazione non ionizzante (luce, radio) o ionizzante",
                       "Rayonnement non ionisant (lumière, radio) ou ionisant"),
                     [T("Nicht ionisierend", "Non-ionizing", "No ionizante", "Non ionizzante", "Non ionisant"),
                      T("Ionisierend", "Ionizing", "Ionizante", "Ionizzante", "Ionisant")])])

# ---------------------------------------------------------------- polarity (02-02)
qual("Polarity", "polarity",
     T("Polarität", "Polarity", "Polaridad", "Polarità", "Polarité"),
     T("Kennzeichen Polarität nach IEC 60617-2: Pluszeichen (positiv) oder Minuszeichen (negativ).",
       "Qualifier polarity to IEC 60617-2: plus sign (positive) or minus sign (negative).",
       "Símbolo de polaridad según IEC 60617-2: signo más (positiva) o signo menos (negativa).",
       "Simbolo di polarità secondo IEC 60617-2: segno più (positiva) o segno meno (negativa).",
       "Symbole de polarité selon la CEI 60617-2 : signe plus (positive) ou signe moins (négative)."),
     T("Polarität, positiv, negativ, Plus, Minus, Pluspol, Minuspol, IEC 60617-2",
       "polarity, positive, negative, plus, minus, positive pole, negative pole, IEC 60617-2",
       "polaridad, positiva, negativa, más, menos, polo, IEC 60617-2",
       "polarità, positiva, negativa, più, meno, polo, IEC 60617-2",
       "polarité, positive, négative, plus, moins, pôle, CEI 60617-2"),
     plus(5, 5, 2.4, show="User.Polarity=0") + minus(5, 5, 2.4, show="User.Polarity=1"),
     "Polarität (IEC 60617-2): Pluszeichen 4,8 mm (positiv) oder Minuszeichen (negativ), im Kontextmenü.  Ein\n"
     "Master für Visios „Positive Polarität“ und „Negative Polarität“.",
     choices=[Choice("Polarity", T("Polarität", "Polarity", "Polaridad", "Polarità", "Polarité"),
                     T("Positive oder negative Polarität", "Positive or negative polarity", "Polaridad positiva o negativa",
                       "Polarità positiva o negativa", "Polarité positive ou négative"),
                     [T("Positiv (+)", "Positive (+)", "Positiva (+)", "Positiva (+)", "Positive (+)"),
                      T("Negativ (−)", "Negative (−)", "Negativa (−)", "Negativa (−)", "Négative (−)")])])

# ---------------------------------------------------------------- neutral and mid-wire (02-02)
qual("Neutral", "neutral",
     T("Neutralleiter (N)", "Neutral (N)", "Neutro (N)", "Neutro (N)", "Neutre (N)"),
     T("Kennzeichen Neutralleiter N oder Mittelleiter M nach IEC 60617-2.",
       "Qualifier neutral conductor N or mid-wire M to IEC 60617-2.",
       "Símbolo de conductor neutro N o conductor medio M según IEC 60617-2.",
       "Simbolo di conduttore neutro N o conduttore mediano M secondo IEC 60617-2.",
       "Symbole de conducteur neutre N ou conducteur médian M selon la CEI 60617-2."),
     T("Neutralleiter, Nullleiter, N, Mittelleiter, M, Sternpunktleiter, IEC 60617-2",
       "neutral, neutral conductor, N, mid-wire, M, middle conductor, IEC 60617-2",
       "neutro, conductor neutro, N, conductor medio, M, IEC 60617-2",
       "neutro, conduttore neutro, N, conduttore mediano, M, IEC 60617-2",
       "neutre, conducteur neutre, N, conducteur médian, M, CEI 60617-2"),
     text("N", 5, 5, 4.6, show="User.Conductor=0") + text("M", 5, 5, 4.6, show="User.Conductor=1"),
     "Neutralleiter (IEC 60617-2): der Buchstabe N in Strichschrift 4,6 mm; im Kontextmenü der Mittelleiter\n"
     "M (Gleichstrom-Dreileiternetz).  Visios „Nullleitersymbol“.",
     choices=[Choice("Conductor", T("Leiter", "Conductor", "Conductor", "Conduttore", "Conducteur"),
                     T("Neutralleiter (N) oder Mittelleiter (M)", "Neutral (N) or mid-wire (M)", "Neutro (N) o conductor medio (M)",
                       "Neutro (N) o conduttore mediano (M)", "Neutre (N) ou conducteur médian (M)"),
                     [T("Neutralleiter (N)", "Neutral (N)", "Neutro (N)", "Neutro (N)", "Neutre (N)"),
                      T("Mittelleiter (M)", "Mid-wire (M)", "Conductor medio (M)", "Conduttore mediano (M)", "Conducteur médian (M)")])])

# ---------------------------------------------------------------- coaxial (IEC 60617-3)
qual("Coaxial", "coaxial",
     T("Koaxial-Kennzeichen", "Coaxial", "Coaxial", "Coassiale", "Coaxial"),
     T("Kennzeichen koaxial nach IEC 60617: ein Kreis (Außenleiter) mit der Tangente nach beiden Seiten, wie bei Koaxialleitung und -steckverbinder.",
       "Qualifier coaxial to IEC 60617: a circle (outer conductor) with its tangent to both sides, as on coaxial pair and connector.",
       "Símbolo coaxial según IEC 60617: un círculo (conductor exterior) con su tangente a ambos lados, como en el par y el conector coaxial.",
       "Simbolo coassiale secondo IEC 60617: un cerchio (conduttore esterno) con la tangente su entrambi i lati, come per coppia e connettore coassiale.",
       "Symbole coaxial selon la CEI 60617 : un cercle (conducteur extérieur) avec sa tangente des deux côtés, comme la paire et le connecteur coaxiaux."),
     T("koaxial, Koax, Koaxialkabel, Außenleiter, Schirm, HF, IEC 60617-3",
       "coaxial, coax, coaxial cable, outer conductor, screen, RF, IEC 60617-3",
       "coaxial, cable coaxial, conductor exterior, pantalla, RF, IEC 60617-3",
       "coassiale, cavo coassiale, conduttore esterno, schermo, RF, IEC 60617-3",
       "coaxial, câble coaxial, conducteur extérieur, écran, HF, CEI 60617-3"),
     [circle(5, 5.6, 2.4, kind="line"), line((1, 3.2), (9, 3.2))],
     "Koaxial (IEC 60617-3): ein Kreis 4,8 mm für den Außenleiter mit der Tangente unten, 4 mm nach beiden\n"
     "Seiten, wie bei Koaxialleitung (sym_paths2.py) und Koaxial-Steckverbindung (sym_conn2.py).  Visios\n"
     "„Koaxialsymbol“.")

# ---------------------------------------------------------------- electret (02-?? kinds of material)
qual("Electret", "electret",
     T("Elektret", "Electret", "Electreto", "Elettrete", "Électret"),
     T("Kennzeichen Elektret nach IEC 60617-2: ein Rechteck (Material), oben Plus-, unten Minuszeichen (dauerhaft polarisiert).",
       "Qualifier electret to IEC 60617-2: a rectangle (material) with plus signs at the top and minus signs below (permanently polarized).",
       "Símbolo de electreto según IEC 60617-2: un rectángulo (material) con signos más arriba y menos abajo (polarizado permanentemente).",
       "Simbolo di elettrete secondo IEC 60617-2: un rettangolo (materiale) con segni più in alto e meno in basso (polarizzato in modo permanente).",
       "Symbole d'électret selon la CEI 60617-2 : un rectangle (matériau) avec des signes plus en haut et moins en bas (polarisé en permanence)."),
     T("Elektret, Elektretmikrofon, polarisiert, Material, Dielektrikum, IEC 60617-2",
       "electret, electret microphone, polarized, material, dielectric, IEC 60617-2",
       "electreto, micrófono de electreto, polarizado, material, dieléctrico, IEC 60617-2",
       "elettrete, microfono a elettrete, polarizzato, materiale, dielettrico, IEC 60617-2",
       "électret, microphone à électret, polarisé, matériau, diélectrique, CEI 60617-2"),
     [rect(1.5, 2, 8.5, 8)] + [plus(x, 6.2, 0.7) for x in (2.9, 5, 7.1)] + [minus(x, 3.8, 0.7) for x in (2.9, 5, 7.1)],
     "Elektret (IEC 60617-2, Materialarten): Rechteck 7 x 6 mm, darin oben drei Plus-, unten drei\n"
     "Minuszeichen, das gleiche Kennzeichen wie „Material: Elektret“ in elec_basic (sym_basic3.py), hier ohne\n"
     "Anschlüsse.  Visios „Elektret“.  Unsicher: die Form (dort wie hier eigene Annahme).")

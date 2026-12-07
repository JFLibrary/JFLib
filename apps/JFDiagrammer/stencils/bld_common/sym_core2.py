# sym_core2.py -- (JD45) SH-180 Gebäudekern, second part: further stairs (curved, U-shaped with landing, corner
# landing, walking line, escalator), lifts, loading ramp, handrails and guard rail, sanitary objects, cubicles
# and two washroom layouts.  Real size on master pages at 1:50 like the first part (sym_core.py); stairs after
# DIN 1356-1 (treads as lines, walking line from a circle at the first step to an arrow at the last).

import math

from common import (Master, LANGS, q, n, moveto, lineto, arcto, earcto, ellipse, rect, poly, seg, W, H, kw, more, RL, PL, pS, real, obj,
                    add_user, prop, props, P, R, C, E, F, path, box, arc_pts, S_CELL, J_CELL)
from sym_core import STAIR_KW, STEP_TEXT, MAX_STEPS, steps_data, walking_line

SAN_KW = kw("Sanitär, Bad, WC-Anlage, Gebäudekern, DIN 18022", "sanitary, bathroom, washroom, building core", "sanitario, baño, aseos",
            "sanitario, bagno, servizi", "sanitaire, salle de bains, toilettes")
LIFT_KW = kw("Aufzug, Fahrstuhl, Schacht, Gebäudekern, DIN 1356", "lift, elevator, shaft, building core", "ascensor, hueco, núcleo",
             "ascensore, vano, nucleo", "ascenseur, gaine, noyau")


def arrow_at(x1, y1, dx, dy):
    """an open arrow (paper size) at (x1, y1) pointing along (dx, dy) (numbers, unit vector)"""
    a = "1.6 mm*User.S"
    nx, ny = -dy, dx
    return [moveto(f"{x1}-{a}*({n(dx)})+{a}*0.45*({n(nx)})", f"{y1}-{a}*({n(dy)})+{a}*0.45*({n(ny)})"), lineto(x1, y1),
            lineto(f"{x1}-{a}*({n(dx)})-{a}*0.45*({n(nx)})", f"{y1}-{a}*({n(dy)})-{a}*0.45*({n(ny)})")]


# ------------------------------------------------------------------------------- stairs

def curved_stair():
    m = real("stair_curved", "Curved stair",
             kw("Bogentreppe", "Curved stair", "Escalera curva", "Scala curva", "Escalier courbe"),
             kw("Bogentreppe (Viertelkreis) nach DIN 1356 in echter Größe: Stufen strahlenförmig, Lauflinie im Bogen; Steigungen in den Shape-Daten.",
                "Curved stair (quarter circle) after DIN 1356 in real size: radial treads, walking line in an arc; risers in the shape data.",
                "Escalera curva (cuarto de círculo) según DIN 1356 a tamaño real; contrahuellas en los datos.",
                "Scala curva (quarto di cerchio) secondo DIN 1356 in scala reale; alzate nei dati.",
                "Escalier courbe (quart de cercle) selon DIN 1356 en taille réelle ; contremarches dans les données."),
             more(kw("Bogentreppe, Ziertreppe, gewendelt, geschwungen", "curved stair, sweeping stair, winding", "escalera curva",
                     "scala curva, scala elicoidale", "escalier courbe, escalier balancé"), STAIR_KW),
             "Bogentreppe (SH-180; Visio: „Ziertreppe“): ein Viertelkreisring um die linke untere Ecke (Innenradius 45 % der\n"
             "Breite, außen die volle Breite), N Stufen strahlenförmig (über N deckungsgleich), Lauflinie auf der Mitte des Laufs.",
             2600, 2600, text=STEP_TEXT)
    m.cells(TxtPinX="Width*0.25", TxtPinY="Height*0.25", TxtWidth=("30 mm*User.S", "1.2 in*User.S"), TxtHeight=("4 mm*User.S", "0.16 in*User.S"),
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", TxtAngle="45 deg")
    steps_data(m, steps=12, going="PI()*Width*0.725/2/User.N")
    m.chars([{"Size": "6 pt"}])
    m.connections([("Width*0.45", "0"), ("Width", "0"), ("0", "Height*0.45"), ("0", "Height")])
    ro, ri = 1.0, 0.45
    outer = arc_pts(0, 0, ro, ro, 0, 90, 12)
    inner = arc_pts(0, 0, ri, ri, 90, 0, 8)
    m.geom(P(outer + inner), comment="Lauf (Viertelkreisring)")
    rows = []
    for k in range(1, MAX_STEPS):
        a = f"(90*MIN({k},User.N-1)/User.N)*PI()/180"
        rows += [moveto(f"Width*{ri}*COS({a})", f"Height*{ri}*SIN({a})"), lineto(f"Width*COS({a})", f"Height*SIN({a})")]
    m.geom(rows, nofill=True, comment="Stufenlinien")
    rm = (ro + ri) / 2
    a0, a1 = "(45/User.N)", "(90-45/User.N)"
    pts = [(f"Width*{rm}*COS(({a0}+({a1}-{a0})*{n(i / 16)})*PI()/180)", f"Height*{rm}*SIN(({a0}+({a1}-{a0})*{n(i / 16)})*PI()/180)") for i in range(17)]
    rr = "0.8 mm*User.S"
    m.geom([moveto(*pts[0])] + [lineto(*p) for p in pts[1:]], nofill=True, comment="Lauflinie")
    m.geom([ellipse(pts[0][0], pts[0][1], rr, rr)], nofill=True, comment="Antritt")
    e = f"{a1}*PI()/180"
    ax, ay = pts[-1]
    a = "1.6 mm*User.S"
    m.geom([moveto(f"{ax}+{a}*SIN({e})+{a}*0.45*COS({e})", f"{ay}-{a}*COS({e})+{a}*0.45*SIN({e})"), lineto(ax, ay),
            lineto(f"{ax}+{a}*SIN({e})-{a}*0.45*COS({e})", f"{ay}-{a}*COS({e})-{a}*0.45*SIN({e})")], nofill=True, comment="Austritt")
    return m


def u_stair():
    m = real("stair_u", "U-shaped stair",
             kw("Zweiläufige Treppe", "U-shaped stair", "Escalera de dos tramos", "Scala a due rampe", "Escalier à deux volées"),
             kw("Zweiläufige gegenläufige Treppe mit Zwischenpodest nach DIN 1356 in echter Größe; Steigungen in den Shape-Daten.",
                "Two-flight stair turning back at a half landing after DIN 1356 in real size; risers in the shape data.",
                "Escalera de dos tramos con descansillo según DIN 1356 a tamaño real.",
                "Scala a due rampe con pianerottolo intermedio secondo DIN 1356 in scala reale.",
                "Escalier à deux volées avec palier intermédiaire selon DIN 1356 en taille réelle."),
             more(kw("zweiläufig, gegenläufig, Podesttreppe, Zwischenpodest, Doppelgang", "U-shaped, dog-leg, half landing, two flights",
                     "dos tramos, en U, descansillo", "due rampe, a U, pianerottolo", "deux volées, en U, palier"), STAIR_KW),
             "Zweiläufige Treppe (SH-180; Visio: „Doppelgan…“): 2,40 x 4,20 m; zwei Läufe zu je 1,10 m mit 20 cm Treppenauge, oben\n"
             "das Podest (1,20 m); je Lauf die halbe Zahl der Steigungen, Lauflinie links hinauf, über das Podest, rechts hinab.",
             2400, 4200, text=STEP_TEXT)
    m.cells(TxtPinX="Width*0.5", TxtPinY="-1 mm*User.S", TxtWidth=("30 mm*User.S", "1.2 in*User.S"), TxtHeight=("4 mm*User.S", "0.16 in*User.S"),
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight")
    steps_data(m, steps=18, going="Height*0.7143/MAX(INT(User.N/2),1)")
    add_user(m, [("L", "Height*0.7143", None, "Länge der Läufe bis zum Podest (das Podest 2/7 der Höhe, 1,20 m bei 4,20 m)"), ("K", "MAX(INT(User.N/2),1)", None, "Stufen je Lauf")])
    m.chars([{"Size": "6 pt"}])
    m.connections([("Width*0.23", "0"), ("Width*0.77", "0"), ("Width*0.5", "Height")])
    m.geom(rect("0", "0", "Width*0.4583", "User.L"), comment="Lauf links")
    m.geom(rect("Width*0.5417", "0", "Width", "User.L"), comment="Lauf rechts")
    m.geom(rect("0", "User.L+User.J", "Width", "Height"), comment="Podest (mit Fuge)")
    rows = []
    for k in range(1, MAX_STEPS // 2):
        y = f"User.L*MIN({k},User.K-1)/User.K"
        rows += [moveto("0", y), lineto("Width*0.4583", y), moveto("Width*0.5417", y), lineto("Width", y)]
    m.geom(rows, nofill=True, comment="Stufenlinien beider Läufe")
    xl, xr, yt = "Width*0.229", "Width*0.771", "User.L+(Height-User.L)*0.5"
    rr = "0.8 mm*User.S"
    m.geom([moveto(xl, f"User.L*0.5/User.K+{rr}"), lineto(xl, yt), lineto(xr, yt), lineto(xr, "User.L*0.5/User.K")], nofill=True,
           comment="Lauflinie")
    m.geom([ellipse(xl, "User.L*0.5/User.K", rr, rr)], nofill=True, comment="Antritt")
    m.geom(arrow_at(xr, "User.L*0.5/User.K", 0, -1), nofill=True, comment="Austritt (hinab gezeichnet: der zweite Lauf führt weiter hinauf)")
    return m


def corner_landing():
    m = real("landing_corner", "Corner landing",
             kw("Eckpodest", "Corner landing", "Rellano de esquina", "Pianerottolo d'angolo", "Palier d'angle"),
             kw("Viertelpodest für eine Treppe mit Richtungswechsel um 90°; die Lauflinie biegt darauf ab.",
                "Quarter landing for a stair turning by 90°; the walking line turns on it.",
                "Rellano de esquina para una escalera que gira 90°.", "Pianerottolo d'angolo per una scala che gira di 90°.",
                "Palier d'angle pour un escalier tournant à 90°."),
             more(kw("Eckpodest, Viertelpodest, Eckabsatz, Podest", "corner landing, quarter landing, landing", "rellano, descansillo",
                     "pianerottolo, ripiano", "palier, palier d'angle"), STAIR_KW),
             "Eckpodest (SH-180; Visio: „Eckabsatz“): 1,20 x 1,20 m, Umriss und die Lauflinie von unten nach rechts im Viertelkreis.",
             1200, 1200)
    m.connections([("Width*0.5", "0"), ("Width", "Height*0.5"), ("Width*0.5", "Height"), ("0", "Height*0.5")])
    m.geom(rect("0", "0", "Width", "Height"), comment="Podest")
    m.geom(path(arc_pts(1.0, 0.0, 0.5, 0.5, 180, 90, 10)), nofill=True, comment="Lauflinie im Viertelkreis")
    return m


def walking_line_master():
    m = Master("walking_line", "Walking line", kw("Lauflinie", "Walking line", "Línea de huella", "Linea di passo", "Ligne de foulée"),
               kw("Lauflinie einer Treppe nach DIN 1356: Kreis am Antritt, Pfeil am Austritt (nach oben); ziehen Sie die Enden.",
                  "Walking line of a stair after DIN 1356: circle at the first step, arrow at the last (upwards); drag the ends.",
                  "Línea de huella según DIN 1356: círculo al inicio, flecha al final.", "Linea di passo secondo DIN 1356: cerchio all'inizio, freccia alla fine.",
                  "Ligne de foulée selon DIN 1356 : cercle au départ, flèche à l'arrivée."),
               more(kw("Lauflinie, Laufrichtung, Treppenrichtung, Pfeil", "walking line, direction of travel, stair arrow", "línea de huella, dirección",
                       "linea di passo, direzione", "ligne de foulée, sens de montée"), STAIR_KW),
               comment="Lauflinie (SH-180; Visio: „Treppenric…“): 1D-Linie in echter Länge, am Anfang ein Kreis, am Ende ein offener Pfeil in\n"
                       "Papiergröße (User.S); Linie aus der Verbinder-Liste wie die Plansymbole.",
               scale="1:50", line_style="Connector", fill_style="Normal", text_style="Normal")
    m.cells(BeginX=("120 mm", "6 in"), BeginY=("200 mm", "8 in"), EndX=("3120 mm", "126 in"), EndY=("200 mm", "8 in"), Height="0 mm",
            QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100", QuickStyleFillMatrix="100", QuickStyleFontMatrix="1")
    m.user([S_CELL])
    rr = "0.8 mm*User.S"
    m.geom([moveto(rr, "0"), lineto("Width", "0")], nofill=True, comment="Linie")
    m.geom([ellipse("0", "0", rr, rr)], nofill=True, comment="Antritt")
    m.geom(arrow_at("Width", "0", 1, 0), nofill=True, comment="Austritt")
    return m


def escalator():
    m = real("escalator", "Escalator", kw("Fahrtreppe", "Escalator", "Escalera mecánica", "Scala mobile", "Escalier mécanique"),
             kw("Fahrtreppe in echter Größe: Balustraden, Stufenband, Kammplatten; der Pfeil zeigt die Fahrrichtung (Shape-Daten).",
                "Escalator in real size: balustrades, step band, comb plates; the arrow shows the direction (shape data).",
                "Escalera mecánica a tamaño real; la flecha indica el sentido.", "Scala mobile in scala reale; la freccia indica il verso.",
                "Escalier mécanique en taille réelle ; la flèche indique le sens."),
             more(kw("Fahrtreppe, Rolltreppe, Rolltreppe aufwärts", "escalator, moving stairs", "escalera mecánica", "scala mobile",
                     "escalier mécanique, escalator"), STAIR_KW),
             "Fahrtreppe (SH-180; Visio: „Rolltreppe“): 1,60 x 7,50 m; Balustraden links und rechts (Flächen), dazwischen das\n"
             "Stufenband mit Stufenlinien (40 cm), oben und unten die Kammplatten; Pfeil hinauf oder hinab nach Prop.Direction.",
             1600, 7500)
    dirs = kw("Aufwärts;Abwärts", "Up;Down", "Subida;Bajada", "Salita;Discesa", "Montée;Descente")
    props(m, [prop("Direction", 1, kw("Fahrrichtung", "Direction", "Sentido", "Verso", "Sens"),
                   kw("Fahrrichtung, bezogen auf den unteren Rand", "Direction of travel, seen from the bottom edge", "Sentido de marcha",
                      "Verso di marcia", "Sens de marche"), value={l: dirs[l].split(";")[0] for l in LANGS}, fmt=dirs)])
    from common import list_prop_actions
    m.actions(list_prop_actions(m, "Direction", kw("Fahrrichtung", "Direction", "Sentido", "Verso", "Sens"), dirs, "Dn"))
    add_user(m, [("Dn", "MAX(0,LOOKUP(Prop.Direction,Prop.Direction.Format))", None, "0 aufwärts, 1 abwärts")])
    m.connections([("Width*0.5", "0"), ("Width*0.5", "Height")])
    m.geom(R(0.0, 0.0, 0.14, 1.0), comment="Balustrade links")
    m.geom(R(0.86, 0.0, 1.0, 1.0), comment="Balustrade rechts")
    m.geom(R(0.16, 0.0, 0.84, 0.12), comment="Kammplatte unten")
    m.geom(R(0.16, 0.88, 0.84, 1.0), comment="Kammplatte oben")
    rows = []
    for k in range(1, 17):
        y = 0.13 + 0.74 * k / 17
        rows += seg(W(0.16), H(y), W(0.84), H(y))
    m.geom(rows, nofill=True, comment="Stufenband")
    a = "2.4 mm*User.S"
    y0, y1 = "Height*0.25", "Height*0.75"
    m.geom([moveto("Width*0.5", y0), lineto("Width*0.5", y1)], nofill=True, comment="Pfeilschaft")
    m.geom([moveto(f"Width*0.5-{a}*0.5", f"{y1}-{a}"), lineto("Width*0.5", y1), lineto(f"Width*0.5+{a}*0.5", f"{y1}-{a}")], nofill=True,
           noshow="User.Dn=1", comment="Pfeil aufwärts")
    m.geom([moveto(f"Width*0.5-{a}*0.5", f"{y0}+{a}"), lineto("Width*0.5", y0), lineto(f"Width*0.5+{a}*0.5", f"{y0}+{a}")], nofill=True,
           noshow="User.Dn=0", comment="Pfeil abwärts")
    return m


# ------------------------------------------------------------------------------- lifts and ramps

def lift_like(file, name_u, names, prompts, keywords, comment, w, h, round_=False, text=None):
    m = real(file, name_u, names, prompts, more(keywords, LIFT_KW), comment, w, h, text=text)
    m.connections([("Width*0.5", "0"), ("Width", "Height*0.5"), ("Width*0.5", "Height"), ("0", "Height*0.5")])
    if round_:
        m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")], comment="Schacht (rund, verglast)")
        d = "0.35355"
        m.geom(seg(f"Width*(0.5-{d})", f"Height*(0.5-{d})", f"Width*(0.5+{d})", f"Height*(0.5+{d})")
               + seg(f"Width*(0.5-{d})", f"Height*(0.5+{d})", f"Width*(0.5+{d})", f"Height*(0.5-{d})"), nofill=True, comment="Kreuz im Kreis")
        m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.36", "Height*0.36")], nofill=True, comment="Kabine")
    else:
        m.geom(rect("0", "0", "Width", "Height"), comment="Schacht")
        m.geom(seg("0", "0", "Width", "Height") + seg("0", "Height", "Width", "0"), nofill=True, comment="Diagonalen")
        m.geom([moveto("Width*0.3", "Height*0.1"), lineto("Width*0.1", "Height*0.1"), lineto("Width*0.1", "Height*0.86"),
                lineto("Width*0.9", "Height*0.86"), lineto("Width*0.9", "Height*0.1"), lineto("Width*0.7", "Height*0.1")], nofill=True,
               comment="Kabine, die Tür unten offen")
        m.geom(seg("Width*0.25", "0", "Width*0.75", "0"), nofill=True, comment="Schachttür")
    return m


def freight_lift():
    m = lift_like("lift_freight", "Freight lift", kw("Lastenaufzug", "Freight lift", "Montacargas", "Montacarichi", "Monte-charge"),
                  kw("Lastenaufzug nach DIN 1356 in echter Größe: Schacht mit Diagonalen, große Kabine; die Nutzlast als Text (Shape-Daten).",
                     "Freight lift after DIN 1356 in real size: shaft with diagonals, large car; the load as text (shape data).",
                     "Montacargas según DIN 1356 a tamaño real; la carga como texto.", "Montacarichi secondo DIN 1356 in scala reale; il carico come testo.",
                     "Monte-charge selon DIN 1356 en taille réelle ; la charge en texte."),
                  kw("Lastenaufzug, Güteraufzug, Warenaufzug", "freight lift, goods lift, service lift", "montacargas", "montacarichi",
                     "monte-charge"),
                  "Lastenaufzug (SH-180): Schacht 2,70 x 3,30 m (Kabine 2,00 x 2,80 m), gezeichnet wie der Aufzug; Text „2000 kg“ aus\n"
                  "Prop.Load in der Kabine.", 2700, 3300,
                  text=kw("{fld 0} kg", "{fld 0} kg", "{fld 0} kg", "{fld 0} kg", "{fld 0} kg"))
    m.cells(TxtPinX="Width*0.5", TxtPinY="Height*0.3", TxtWidth=("20 mm*User.S", "0.8 in*User.S"), TxtHeight=("4 mm*User.S", "0.16 in*User.S"),
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5")
    m.chars([{"Size": "6 pt"}])
    props(m, [prop("Load", 2, kw("Nutzlast", "Load", "Carga", "Portata", "Charge"),
                   kw("Nutzlast in Kilogramm", "Rated load in kilograms", "Carga nominal en kg", "Portata in kg", "Charge nominale en kg"),
                   value="2000", fmt=q("0"))])
    m.fields([{"value": "Prop.Load", "type": 2, "format": q("0")}])
    return m


def panorama_lift():
    return lift_like("lift_panorama", "Panoramic lift", kw("Panoramaaufzug", "Panoramic lift", "Ascensor panorámico", "Ascensore panoramico",
                                                          "Ascenseur panoramique"),
                     kw("Runder Panoramaaufzug in echter Größe: Glasschacht (Kreis) mit Kreuz, runde Kabine.",
                        "Round panoramic lift in real size: glass shaft (circle) with a cross, round car.",
                        "Ascensor panorámico redondo a tamaño real.", "Ascensore panoramico rotondo in scala reale.",
                        "Ascenseur panoramique rond en taille réelle."),
                     kw("Panoramaaufzug, Glasaufzug, runder Aufzug", "panoramic lift, glass lift, round lift", "ascensor panorámico, de vidrio",
                        "ascensore panoramico, in vetro", "ascenseur panoramique, vitré"),
                     "Panoramaaufzug (SH-180; Visio: „Runder Panoramaa…“): Durchmesser 2,00 m, Schacht als Kreis mit dem Kreuz der\n"
                     "Diagonalen (DIN 1356-1, Deutung für runde Schächte), die Kabine als Kreis.", 2000, 2000, round_=True)


def loading_ramp():
    m = real("loading_ramp", "Loading ramp", kw("Laderampe", "Loading ramp", "Rampa de carga", "Rampa di carico", "Rampe de chargement"),
             kw("Laderampe in echter Größe: Rampe mit Steigungspfeil (Prozent in den Shape-Daten) und seitlichen Schrammborden.",
                "Loading ramp in real size: ramp with an arrow and its gradient (percent in the shape data), curbs at the sides.",
                "Rampa de carga a tamaño real con flecha y pendiente.", "Rampa di carico in scala reale con freccia e pendenza.",
                "Rampe de chargement en taille réelle avec flèche et pente."),
             kw("Laderampe, Rampe, Anlieferung, Steigung", "loading ramp, ramp, delivery, gradient", "rampa de carga, rampa", "rampa di carico, rampa",
                "rampe de chargement, rampe"),
             "Laderampe (SH-180): 3,00 x 8,00 m; links und rechts Schrammborde (Flächen 20 cm), dazwischen die Fahrbahn mit\n"
             "Pfeil hinauf und dem Text „10 %“ aus Prop.Gradient.", 3000, 8000,
             text=kw("{fld 0} %", "{fld 0} %", "{fld 0} %", "{fld 0} %", "{fld 0} %"))
    m.cells(TxtPinX="Width*0.5", TxtPinY="Height*0.5", TxtWidth=("20 mm*User.S", "0.8 in*User.S"), TxtHeight=("4 mm*User.S", "0.16 in*User.S"),
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", TxtAngle="90 deg")
    props(m, [prop("Gradient", 2, kw("Steigung", "Gradient", "Pendiente", "Pendenza", "Pente"),
                   kw("Steigung in Prozent", "Gradient in percent", "Pendiente en porcentaje", "Pendenza in percentuale", "Pente en pourcentage"),
                   value="10", fmt=q("0.#"))])
    m.fields([{"value": "Prop.Gradient", "type": 2, "format": q("0.#")}])
    m.chars([{"Size": "6 pt"}])
    m.connections([("Width*0.5", "0"), ("Width*0.5", "Height")])
    m.geom(R(0.0, 0.0, 0.067, 1.0), comment="Schrammbord links")
    m.geom(R(0.933, 0.0, 1.0, 1.0), comment="Schrammbord rechts")
    m.geom(R(0.08, 0.0, 0.92, 1.0), comment="Fahrbahn")
    a = "2 mm*User.S"
    m.geom([moveto("Width*0.5", "Height*0.05"), lineto("Width*0.5", "Height*0.4")], nofill=True, comment="Pfeil, unterer Teil")
    m.geom([moveto("Width*0.5", "Height*0.6"), lineto("Width*0.5", "Height*0.95"), moveto(f"Width*0.5-{a}*0.45", f"Height*0.95-{a}"),
            lineto("Width*0.5", "Height*0.95"), lineto(f"Width*0.5+{a}*0.45", f"Height*0.95-{a}")], nofill=True, comment="Pfeil hinauf")
    return m


def rail_1d(file, name_u, names, prompts, keywords, comment, posts):
    m = Master(file, name_u, names, prompts, keywords, comment=comment, scale="1:50")
    m.cells(BeginX=("120 mm", "6 in"), BeginY=("200 mm", "8 in"), EndX=("3120 mm", "126 in"), EndY=("200 mm", "8 in"), Height=RL(60))
    m.user([S_CELL] + ([("N", "MIN(MAX(INT(Width/(1000 mm)),1),40)", "MIN(MAX(INT(Width/(40 in)),1),40)", "Felder zwischen den Pfosten (etwa 1 m)")]
                       if posts else []))
    if posts:
        m.geom(rect("0", "Height*0.35", "Width", "Height*0.65"), comment="Holm")
        rows = []
        for k in range(0, 41):
            x = f"Width*MIN({k},User.N)/User.N"
            rows += rect(f"{x}-Height*0.5", "0", f"{x}+Height*0.5", "Height")
        m.geom(rows, nofill=True, comment="Pfosten (über N deckungsgleich mit dem letzten)")
    else:
        m.geom(rect("0", "Height*0.25", "Width", "Height*0.75"), comment="Handlauf")
        m.geom([ellipse("0", "Height*0.5", "Height*0.5", "Height*0.5"), ellipse("Width", "Height*0.5", "Height*0.5", "Height*0.5")], nofill=True,
               comment="Enden (Halter)")
    return m


def handrail():
    return rail_1d("handrail", "Handrail", kw("Handlauf", "Handrail", "Pasamanos", "Corrimano", "Main courante"),
                   kw("Handlauf in echter Größe (Ø 40 mm); ziehen Sie die Enden an die Treppe.", "Handrail in real size (Ø 40 mm); drag the ends to the stair.",
                      "Pasamanos a tamaño real; arrastre los extremos.", "Corrimano in scala reale; trascinare le estremità.",
                      "Main courante en taille réelle ; faites glisser les extrémités."),
                   more(kw("Handlauf, Geländer, Treppe", "handrail, rail, stair", "pasamanos, barandilla", "corrimano, ringhiera", "main courante, rampe"),
                        STAIR_KW),
                   "Handlauf (SH-180): 1D, 6 cm breit gezeichnet (Höhe = Dicke im Grundriss), die Enden als Kreise (Halter).", False)


def guard_rail():
    return rail_1d("guard_rail", "Guard rail", kw("Geländer", "Guard rail", "Barandilla", "Parapetto", "Garde-corps"),
                   kw("Geländer in echter Größe: Holm mit Pfosten etwa alle 1 m; ziehen Sie die Enden.",
                      "Guard rail in real size: rail with posts about every metre; drag the ends.",
                      "Barandilla a tamaño real con postes cada metro.", "Parapetto in scala reale con montanti ogni metro.",
                      "Garde-corps en taille réelle avec poteaux tous les mètres."),
                   more(kw("Geländer, Schutzgeländer, Brüstung, Absturzsicherung", "guard rail, balustrade, railing", "barandilla, antepecho",
                           "parapetto, ringhiera", "garde-corps, balustrade"), STAIR_KW),
                   "Geländer (SH-180; Visio: „Schutzgelä…“): 1D, Holm als Fläche, Pfosten (6 x 6 cm, Linien) an den Enden und etwa alle\n"
                   "1 m (Zahl aus der Länge, höchstens 40 Felder).", True)


def corner_handrail():
    t = 0.05
    return obj("handrail_corner", "Corner handrail", kw("Eckhandlauf", "Corner handrail", "Pasamanos de esquina", "Corrimano d'angolo",
                                                       "Main courante d'angle"),
               kw("Handlauf um eine Ecke (90°)", "Handrail round a corner (90°)", "Pasamanos en esquina (90°)", "Corrimano ad angolo (90°)",
                  "Main courante en angle (90°)"),
               more(kw("Eckhandlauf, Handlauf, Ecke", "corner handrail, handrail, corner", "pasamanos, esquina", "corrimano, angolo",
                       "main courante, angle"), STAIR_KW),
               "Eckhandlauf (SH-180): 1,20 x 1,20 m, ein L aus dem Handlauf (6 cm), die Enden als Kreise.", 1200, 1200,
               filled=[(P([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (1 - t, 1.0), (1 - t, t), (0.0, t)]), "Handlauf")],
               lines=[(C(0.0, t / 2, t / 2) + C(1 - t / 2, 1.0, t / 2), "Enden")])


# ------------------------------------------------------------------------------- sanitary

def sanitary(file, name_u, names, what, keywords, comment, w, h, filled=(), lines=()):
    return obj(file, name_u, names, what, more(keywords, SAN_KW), comment, w, h, filled=filled, lines=lines,
               points=[("Width*0.5", "Height", "0", "-1"), ("Width*0.5", "Height*0.5")])


def sink():
    return sanitary("sink", "Sink", kw("Ausgussbecken", "Sink", "Vertedero", "Lavello", "Évier"),
                    kw("Ausgussbecken (Spülbecken) an der Wand (oben)", "Utility sink at the wall (top)", "Vertedero junto a la pared",
                       "Lavello a parete", "Évier contre le mur"),
                    kw("Ausgussbecken, Spülbecken, Becken, Putzraum", "sink, utility sink, slop sink, cleaner's room", "vertedero, fregadero",
                       "lavello, vuotatoio", "évier, vidoir"),
                    "Ausgussbecken (SH-180; Visio: „Spülbecken“): 50 x 40 cm, Becken mit tiefer Wanne (Loch) und Ablauf.", 500, 400,
                    filled=[(R(0.0, 0.0, 1.0, 1.0, [box(0.12, 0.12, 0.88, 0.8)]), "Becken mit Wanne")],
                    lines=[(C(0.5, 0.4, 0.05), "Ablauf"), (C(0.5, 0.9, 0.04), "Armatur")])


def vanity():
    return sanitary("vanity", "Vanity unit", kw("Waschtisch mit Unterschrank", "Vanity unit", "Mueble de lavabo", "Mobile lavabo", "Meuble vasque"),
                    kw("Waschtisch mit Unterschrank an der Wand (oben)", "Vanity unit at the wall (top)", "Mueble de lavabo junto a la pared",
                       "Mobile lavabo a parete", "Meuble vasque contre le mur"),
                    kw("Waschtisch, Unterschrank, Waschbecken, Bad", "vanity, washbasin cabinet, basin, bathroom", "mueble de lavabo, lavabo",
                       "mobile lavabo, lavabo", "meuble vasque, lavabo"),
                    "Waschtisch mit Unterschrank (SH-180; Visio: „Unterbausp…“): 80 x 50 cm, Platte mit Becken (Loch, darin der Ablauf\n"
                    "als Linie), vorn der Unterschrank als Streifen mit Fuge.", 800, 500,
                    filled=[(R(0.0, 0.12, 1.0, 1.0, [[(0.22, 0.3), (0.78, 0.3), (0.82, 0.55), (0.78, 0.8), (0.22, 0.8), (0.18, 0.55)]]), "Platte mit Becken"),
                            (R(0.04, 0.0, 0.96, 0.09), "Unterschrank (Front)")],
                    lines=[(C(0.5, 0.55, 0.03), "Ablauf"), (C(0.5, 0.9, 0.03), "Armatur")])


def bathtub():
    return sanitary("bathtub", "Bathtub", kw("Badewanne", "Bathtub", "Bañera", "Vasca da bagno", "Baignoire"),
                    kw("Badewanne nach DIN 18022 (170 x 75 cm), die Wand oben", "Bathtub after DIN 18022 (170 x 75 cm), wall at the top",
                       "Bañera según DIN 18022 (170 x 75 cm)", "Vasca da bagno secondo DIN 18022 (170 x 75 cm)", "Baignoire selon DIN 18022 (170 x 75 cm)"),
                    kw("Badewanne, Wanne, Bad", "bathtub, bath, tub, bathroom", "bañera, baño", "vasca, bagno", "baignoire, bain"),
                    "Badewanne (SH-180): 170 x 75 cm, Wannenrand mit der Wanne als Loch (Kopfende gerundet aus Geraden), Ablauf am\n"
                    "Fußende, Armatur an der Wand.", 1700, 750,
                    filled=[(P(box(0.0, 0.0, 1.0, 1.0), [[(0.06, 0.15), (0.72, 0.15), (0.86, 0.25), (0.92, 0.5), (0.86, 0.75), (0.72, 0.85), (0.06, 0.85)]]),
                             "Wannenrand mit Wanne")],
                    lines=[(C(0.12, 0.5, 0.02), "Ablauf"), (C(0.04, 0.92, 0.012), "Armatur")])


def shower():
    return sanitary("shower", "Shower", kw("Dusche", "Shower", "Ducha", "Doccia", "Douche"),
                    kw("Duschtasse 90 x 90 cm mit Ablauf in der Mitte", "Shower tray 90 x 90 cm with the drain in the middle",
                       "Plato de ducha 90 x 90 cm", "Piatto doccia 90 x 90 cm", "Receveur de douche 90 x 90 cm"),
                    kw("Dusche, Duschtasse, Duschraum, Bad", "shower, shower tray, bathroom", "ducha, plato de ducha", "doccia, piatto doccia",
                       "douche, receveur"),
                    "Dusche (SH-180; Visio: „Duschraum“): 90 x 90 cm, Duschtasse (Rand mit Fläche als Loch), Diagonalen zum Ablauf\n"
                    "(Gefälle) und der Ablauf.", 900, 900,
                    filled=[(P(box(0.0, 0.0, 1.0, 1.0), [box(0.06, 0.06, 0.94, 0.94)]), "Rand")],
                    lines=[(seg(W(0.06), H(0.06), W(0.94), H(0.94)) + seg(W(0.06), H(0.94), W(0.94), H(0.06)), "Gefälle"), (C(0.5, 0.5, 0.06), "Ablauf")])


def cubicles():
    m = real("cubicles", "Toilet cubicles", kw("WC-Kabinen", "Toilet cubicles", "Cabinas de aseo", "Box WC", "Cabines WC"),
             kw("Reihe von WC-Kabinen in echter Größe mit Trennwänden, Türen und WCs; die Zahl der Kabinen in den Shape-Daten.",
                "Row of toilet cubicles in real size with partitions, doors and toilets; the number of cubicles in the shape data.",
                "Fila de cabinas de aseo a tamaño real; número de cabinas en los datos.", "Fila di box WC in scala reale; numero di box nei dati.",
                "Rangée de cabines WC en taille réelle ; nombre de cabines dans les données."),
             more(kw("WC-Kabinen, Kabine, Trennwand, Toilettenanlage", "toilet cubicles, cubicle, partition, washroom", "cabinas, aseos",
                     "box WC, servizi", "cabines WC, sanitaires"), SAN_KW),
             "WC-Kabinen (SH-180; Visio: „Kabinen“): Reihe von N Kabinen (Prop.Count, 1 bis 8) über die Breite, je 90 x 150 cm: Trennwände\n"
             "(Linien), vorn je eine Tür mit Viertelkreis nach außen, hinten an der Wand ein WC (Becken und Spülkasten); überzählige\n"
             "Teile deckungsgleich mit der letzten Kabine.", 2700, 1500)
    props(m, [prop("Count", 2, kw("Kabinen", "Cubicles", "Cabinas", "Box", "Cabines"),
                   kw("Anzahl der Kabinen (1 bis 8)", "Number of cubicles (1 to 8)", "Número de cabinas (1 a 8)", "Numero di box (da 1 a 8)",
                      "Nombre de cabines (1 à 8)"), value="3", fmt=q("0"))])
    add_user(m, [("N", "MIN(MAX(INT(Prop.Count),1),8)", None, "Kabinen, begrenzt")])
    m.connections([("Width*0.5", "Height", "0", "-1"), ("Width*0.5", "0")])
    m.geom(rect("0", "0", "Width", "Height"), nofill=True, comment="Umriss")
    rows = []
    for k in range(1, 8):
        x = f"Width*MIN({k},User.N-1)/User.N"
        rows += seg(x, "0", x, "Height")
    m.geom(rows, nofill=True, comment="Trennwände")
    doors = []
    wcs = []
    for k in range(8):
        x0 = f"Width*MIN({k},User.N-1)/User.N"
        cw = "Width/User.N"
        hx = f"{x0}+{cw}*0.15"
        r = f"{cw}*0.7"
        doors += [moveto(hx, "0"), lineto(hx, f"-{r}"), earcto(f"{hx}+{r}", "0", f"{hx}+{r}*0.70711", f"-{r}*0.70711")]
        cx = f"{x0}+{cw}*0.5"
        wcs += [ellipse(cx, "Height*0.73", f"{cw}*0.2", "Height*0.12")]
    m.geom(doors, nofill=True, comment="Türen nach außen")
    m.geom(wcs, nofill=True, comment="WC-Becken")
    tanks = []
    for k in range(8):
        x0 = f"Width*MIN({k},User.N-1)/User.N"
        cw = "Width/User.N"
        tanks += rect(f"{x0}+{cw}*0.25", "Height*0.88", f"{x0}+{cw}*0.75", "Height*0.98")
    m.geom(tanks, nofill=True, comment="Spülkästen an der Wand")
    return m


def washroom(file, name_u, names, comment, layout):
    """a washroom in real size: walls as outline, fixtures as lines (one shape, outlines only)"""
    m = real(file, name_u, names, kw("Waschraum-Grundriss in echter Größe mit Kabinen, WCs, Urinalen und Waschtischen.",
                                     "Washroom layout in real size with cubicles, toilets, urinals and washbasins.",
                                     "Planta de aseos a tamaño real con cabinas, inodoros, urinarios y lavabos.",
                                     "Pianta dei servizi in scala reale con box, WC, orinatoi e lavabi.",
                                     "Plan de sanitaires en taille réelle avec cabines, WC, urinoirs et lavabos."),
             more(kw("Waschraum, Toilettenanlage, WC-Anlage, Sanitärraum", "washroom, restroom, toilets, sanitary room", "aseos, servicios",
                     "servizi igienici, bagni", "sanitaires, toilettes"), SAN_KW),
             comment, 4000, 3000)
    m.connections([("Width*0.5", "0"), ("Width", "Height*0.5"), ("Width*0.5", "Height"), ("0", "Height*0.5")])
    m.geom(rect("0", "0", "Width", "Height"), nofill=True, comment="Raum (Umriss)")
    lines = []
    fixtures = []
    if layout == 1:
        # three cubicles at the top, three basins at the bottom
        for k in range(3):
            x0, x1 = k / 3, (k + 1) / 3
            if k:
                lines += seg(W(x0), H(0.5), W(x0), H(1.0))
            hx = W(x0 + 0.04)
            lines += [moveto(hx, H(0.5)), lineto(hx, H(0.5 - 0.27)), earcto(W(x0 + 0.04 + 0.2), H(0.5), W(x0 + 0.04 + 0.2 * 0.70711), H(0.5 - 0.27 * 0.70711))]
            fixtures += [ellipse(W((x0 + x1) / 2), H(0.82), W(0.06), H(0.09))] + rect(W((x0 + x1) / 2 - 0.08), H(0.93), W((x0 + x1) / 2 + 0.08), H(0.99))
        lines += seg(W(0.27), H(0.5), W(1.0), H(0.5))
        for k in range(3):
            cx = 0.25 + 0.25 * k
            fixtures += rect(W(cx - 0.08), H(0.0), W(cx + 0.08), H(0.15)) + [ellipse(W(cx), H(0.07), W(0.05), H(0.05))]
    else:
        # two cubicles left, three urinals at the top right, two basins at the bottom
        for k in range(2):
            x0, x1 = k * 0.25, (k + 1) * 0.25
            lines += seg(W(x1), H(0.5), W(x1), H(1.0))
            hx = W(x0 + 0.03)
            lines += [moveto(hx, H(0.5)), lineto(hx, H(0.5 - 0.25)), earcto(W(x0 + 0.03 + 0.19), H(0.5), W(x0 + 0.03 + 0.19 * 0.70711), H(0.5 - 0.25 * 0.70711))]
            fixtures += [ellipse(W((x0 + x1) / 2), H(0.82), W(0.06), H(0.09))] + rect(W((x0 + x1) / 2 - 0.08), H(0.93), W((x0 + x1) / 2 + 0.08), H(0.99))
        lines += seg(W(0.0), H(0.5), W(0.03), H(0.5))
        for k in range(3):
            cx = 0.6 + 0.13 * k
            fixtures += poly([(W(cx - 0.05), H(1.0)), (W(cx + 0.05), H(1.0)), (W(cx + 0.05), H(0.94)), (W(cx + 0.03), H(0.89)), (W(cx - 0.03), H(0.89)),
                              (W(cx - 0.05), H(0.94))])
            if k < 2:
                lines += seg(W(cx + 0.065), H(1.0), W(cx + 0.065), H(0.86))
        for k in range(2):
            cx = 0.55 + 0.25 * k
            fixtures += rect(W(cx - 0.08), H(0.0), W(cx + 0.08), H(0.15)) + [ellipse(W(cx), H(0.07), W(0.05), H(0.05))]
    m.geom(lines, nofill=True, comment="Trennwände und Türen")
    m.geom(fixtures, nofill=True, comment="WCs, Urinale, Waschtische (Umrisse)")
    return m


def washroom_1():
    return washroom("washroom_1", "Washroom 1", kw("Waschraum 1", "Washroom 1", "Aseos 1", "Servizi 1", "Sanitaires 1"),
                    "Waschraum 1 (SH-180): 4,00 x 3,00 m; oben drei Kabinen mit WC (Türen nach innen in den Raum), unten drei Waschtische;\n"
                    "alles als Umrisse in einem Shape.", 1)


def washroom_2():
    return washroom("washroom_2", "Washroom 2", kw("Waschraum 2", "Washroom 2", "Aseos 2", "Servizi 2", "Sanitaires 2"),
                    "Waschraum 2 (SH-180): 4,00 x 3,00 m; links zwei Kabinen mit WC, oben rechts drei Urinale mit Schamwänden, unten zwei\n"
                    "Waschtische; alles als Umrisse in einem Shape.", 2)


SYMBOLS = [curved_stair(), u_stair(), corner_landing(), walking_line_master(), escalator(), freight_lift(), panorama_lift(), loading_ramp(),
           handrail(), corner_handrail(), guard_rail(), sink(), vanity(), cubicles(), washroom_1(), washroom_2(), bathtub(), shower()]

# sym_core.py -- (JD45) SH-180 Gebäudekern, first part (the probe sheet): stairs, lift, shaft, ramp after
# DIN 1356-1 and sanitary objects, all in real size on master pages at 1:50.
#
# Stairs (DIN 1356-1): the treads as lines, the walking line (Lauflinie) in the middle from a small circle at
# the first step (Antritt) to an arrow at the last (Austritt), pointing up; the number of risers is shape
# data (Prop.Steps, 2 to 30): the tread lines beyond the number lie on the last one (one section, the
# extra lines drawn twice).  The text gives "n Stg. h/a" (risers, riser height and going in cm).  A lift
# is its shaft with both diagonals (DIN 1356-1: opening through the floors) and the car; a shaft only the
# crossed rectangle.  Sanitary objects after the sizes of DIN 18022 in plain outlines, fill from the design.

import math

from common import (Master, LANGS, q, n, moveto, lineto, arcto, ellipse, rect, poly, seg, W, H, kw, more, RL, pS, real, add_user,
                    prop, props, P, R, C, E, F, path)

STAIR_KW = kw("Treppe, Stufen, Lauflinie, Treppenhaus, Gebäudekern, DIN 1356", "stairs, staircase, steps, walking line, building core",
              "escalera, peldaños, línea de huella, núcleo", "scala, gradini, linea di passo, nucleo", "escalier, marches, ligne de foulée, noyau")

MAX_STEPS = 30

STEP_TEXT = kw("{fld 0} Stg. {fld 1}/{fld 2}", "{fld 0} risers {fld 1}/{fld 2}", "{fld 0} peld. {fld 1}/{fld 2}",
               "{fld 0} alz. {fld 1}/{fld 2}", "{fld 0} marches {fld 1}/{fld 2}")


def steps_data(m, going, steps=16, riser="175 mm", riser_us="7 in"):
    """the risers and their height in the shape data; the text's fields: N, riser, going (a formula of the
    box, not a User length: Visio reads a stored User length as a number, JD31)"""
    props(m, [prop("Steps", 2, kw("Steigungen", "Risers", "Contrahuellas", "Alzate", "Contremarches"),
                   kw("Anzahl der Steigungen (2 bis 30)", "Number of risers (2 to 30)", "Número de contrahuellas (2 a 30)",
                      "Numero di alzate (da 2 a 30)", "Nombre de contremarches (2 à 30)"), value=str(steps), fmt=q("0")),
              prop("Riser", 2, kw("Steigungshöhe", "Riser height", "Altura de contrahuella", "Altezza dell'alzata", "Hauteur de marche"),
                   kw("Höhe einer Steigung", "Height of one riser", "Altura de una contrahuella", "Altezza di un'alzata",
                      "Hauteur d'une contremarche"), value=riser, value_us=riser_us, fmt=q("0.0 u"))])
    add_user(m, [("N", f"MIN(MAX(INT(Prop.Steps),2),{MAX_STEPS})", None, "Steigungen, begrenzt")])
    m.fields([{"value": "User.N", "type": 2, "format": q("0")},
              {"value": "Prop.Riser", "unit": "cm", "unit_us": "in", "type": 2, "format": q("0.#")},
              {"value": going, "unit": "cm", "unit_us": "in", "type": 2, "format": q("0.#")}])


def walking_line(m, x0, y0, x1, y1, comment="Lauflinie"):
    """the walking line from (x0, y0) to (x1, y1) (formulas): circle at the start, open arrow at the end, paper size"""
    r = "0.8 mm*User.S"
    m.geom([moveto(x0, f"{y0}+{r}"), lineto(x1, y1)], nofill=True, comment=comment)
    m.geom([ellipse(x0, y0, r, r)], nofill=True, comment="Antritt (Kreis)")
    a = "1.6 mm*User.S"
    m.geom([moveto(f"{x1}-{a}*0.45", f"{y1}-{a}"), lineto(x1, y1), lineto(f"{x1}+{a}*0.45", f"{y1}-{a}")], nofill=True,
           comment="Austritt (Pfeil)")


def straight_stair():
    m = real("stair_straight", "Straight stair",
             kw("Gerade Treppe", "Straight stair", "Escalera recta", "Scala a rampa unica", "Escalier droit"),
             kw("Gerade (einläufige) Treppe nach DIN 1356 in echter Größe: Stufen, Lauflinie nach oben; die Zahl der Steigungen in den Shape-Daten.",
                "Straight (single-flight) stair after DIN 1356 in real size: treads, walking line upwards; the number of risers in the shape data.",
                "Escalera recta según DIN 1356 a tamaño real: peldaños, línea de huella hacia arriba; contrahuellas en los datos.",
                "Scala a rampa unica secondo DIN 1356 in scala reale: gradini, linea di passo verso l'alto; alzate nei dati.",
                "Escalier droit selon DIN 1356 en taille réelle : marches, ligne de foulée vers le haut ; contremarches dans les données."),
             more(kw("gerade Treppe, einläufig", "straight stair, single flight", "escalera recta", "scala diritta", "escalier droit"), STAIR_KW),
             "Gerade Treppe (SH-180): 1,00 x 4,20 m, 16 Steigungen; der Lauf nach oben (+y), die Stufenlinien teilen die Länge in N\n"
             "gleiche Teile (Linien über N-1 liegen auf der letzten), Lauflinie in der Mitte, Text „N Stg. h/a“ neben dem Lauf.",
             1000, 4200, text=STEP_TEXT)
    m.cells(TxtPinX="Width+1 mm*User.S", TxtPinY="Height*0.5", TxtWidth=("30 mm*User.S", "1.2 in*User.S"), TxtHeight=("4 mm*User.S", "0.16 in*User.S"),
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight", TxtAngle="90 deg")
    steps_data(m, going="Height/User.N")
    m.chars([{"Size": "6 pt"}])
    m.connections([("Width*0.5", "0"), ("Width*0.5", "Height"), ("0", "Height*0.5"), ("Width", "Height*0.5")])
    m.geom(rect("0", "0", "Width", "Height"), comment="Lauf (Umriss)")
    rows = []
    for k in range(1, MAX_STEPS):
        y = f"Height*MIN({k},User.N-1)/User.N"
        rows += [moveto("0", y), lineto("Width", y)]
    m.geom(rows, nofill=True, comment="Stufenlinien (über N-1 deckungsgleich mit der letzten)")
    walking_line(m, "Width*0.5", "Height*0.5/User.N", "Width*0.5", "Height-Height*0.5/User.N")
    return m


def spiral_stair():
    m = real("stair_spiral", "Spiral stair",
             kw("Wendeltreppe", "Spiral stair", "Escalera de caracol", "Scala a chiocciola", "Escalier hélicoïdal"),
             kw("Wendeltreppe nach DIN 1356 in echter Größe: Spindel, Stufen strahlenförmig, Lauflinie im Bogen gegen den Uhrzeigersinn nach oben.",
                "Spiral stair after DIN 1356 in real size: newel, radial treads, walking line in an arc counter-clockwise upwards.",
                "Escalera de caracol según DIN 1356 a tamaño real: núcleo, peldaños radiales, línea de huella en arco.",
                "Scala a chiocciola secondo DIN 1356 in scala reale: anima, gradini radiali, linea di passo ad arco.",
                "Escalier hélicoïdal selon DIN 1356 en taille réelle : noyau, marches rayonnantes, ligne de foulée en arc."),
             more(kw("Wendeltreppe, Spindeltreppe, Spirale", "spiral stair, helical stair, newel", "escalera de caracol", "scala a chiocciola",
                     "escalier hélicoïdal, colimaçon"), STAIR_KW),
             "Wendeltreppe (SH-180): Durchmesser 1,80 m, Spindel 20 cm; N Stufen über 330° (der Rest ist der Austritt),\n"
             "strahlenförmige Stufenlinien (über N deckungsgleich), Lauflinie als Bogen auf 60 % des Radius.",
             1800, 1800, text=STEP_TEXT)
    m.cells(TxtPinX="Width*0.5", TxtPinY="-1 mm*User.S", TxtWidth=("30 mm*User.S", "1.2 in*User.S"),
            TxtHeight=("4 mm*User.S", "0.16 in*User.S"), TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight")
    steps_data(m, steps=14, going="PI()*Width*0.6*(330/360)/User.N")
    m.chars([{"Size": "6 pt"}])
    m.connections([("Width*0.5", "0"), ("Width", "Height*0.5"), ("Width*0.5", "Height"), ("0", "Height*0.5")])
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")], comment="Treppenauge (Umriss)")
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.055", "Height*0.055")], nofill=True, comment="Spindel")
    rows = []
    for k in range(0, MAX_STEPS + 1):
        a = f"(-90+330*MIN({k},User.N)/User.N)*PI()/180"
        rows += [moveto(f"Width*0.5+Width*0.055*COS({a})", f"Height*0.5+Height*0.055*SIN({a})"),
                 lineto(f"Width*0.5+Width*0.5*COS({a})", f"Height*0.5+Height*0.5*SIN({a})")]
    m.geom(rows, nofill=True, comment="Stufenlinien (über N deckungsgleich mit der letzten)")
    # walking line: an arc from -90°+half a step to 240°-half a step on 60 % of the radius, as a polyline of 24 pieces
    r = 0.3
    a0 = "(-90+165/User.N)"
    a1 = "(240-165/User.N)"
    pts = []
    for i in range(25):
        a = f"({a0}+({a1}-{a0})*{n(i / 24)})*PI()/180"
        pts.append((f"Width*0.5+Width*{r}*COS({a})", f"Height*0.5+Height*{r}*SIN({a})"))
    rr = "0.8 mm*User.S"
    m.geom([moveto(*pts[0])] + [lineto(*p) for p in pts[1:]], nofill=True, comment="Lauflinie (Bogen)")
    m.geom([ellipse(pts[0][0], pts[0][1], rr, rr)], nofill=True, comment="Antritt (Kreis)")
    e = f"{a1}*PI()/180"
    ax, ay = pts[-1]
    tx, ty = f"(-SIN({e}))", f"COS({e})"          # the direction of the walking line at its end
    nx, ny = f"COS({e})", f"SIN({e})"
    a = "1.6 mm*User.S"
    m.geom([moveto(f"{ax}-{a}*{tx}+{a}*0.45*{nx}", f"{ay}-{a}*{ty}+{a}*0.45*{ny}"), lineto(ax, ay),
            lineto(f"{ax}-{a}*{tx}-{a}*0.45*{nx}", f"{ay}-{a}*{ty}-{a}*0.45*{ny}")], nofill=True, comment="Austritt (Pfeil)")
    return m


def landing():
    m = real("landing", "Landing",
             kw("Podest", "Landing", "Rellano", "Pianerottolo", "Palier"),
             kw("Treppenpodest in echter Größe; an Treppenläufe anlegen.", "Stair landing in real size; place it at stair flights.",
                "Rellano a tamaño real; colóquelo junto a los tramos.", "Pianerottolo in scala reale; da affiancare alle rampe.",
                "Palier en taille réelle ; à placer contre les volées."),
             more(kw("Podest, Treppenabsatz, Zwischenpodest", "landing, half landing, stair", "rellano, descansillo", "pianerottolo, ripiano",
                     "palier, palier intermédiaire"), STAIR_KW),
             "Podest (SH-180): 2,10 x 1,20 m, ein Umriss.", 2100, 1200)
    m.connections([("Width*0.5", "0"), ("Width", "Height*0.5"), ("Width*0.5", "Height"), ("0", "Height*0.5")])
    m.geom(rect("0", "0", "Width", "Height"))
    return m


def lift():
    m = real("lift", "Lift",
             kw("Aufzug", "Lift", "Ascensor", "Ascensore", "Ascenseur"),
             kw("Aufzug nach DIN 1356 in echter Größe: der Schacht mit beiden Diagonalen, darin die Kabine; die Tür unten.",
                "Lift after DIN 1356 in real size: the shaft with both diagonals, the car inside; the door at the bottom.",
                "Ascensor según DIN 1356 a tamaño real: el hueco con ambas diagonales y la cabina; la puerta abajo.",
                "Ascensore secondo DIN 1356 in scala reale: il vano con le due diagonali e la cabina; la porta in basso.",
                "Ascenseur selon DIN 1356 en taille réelle : la gaine avec ses deux diagonales, la cabine ; la porte en bas."),
             kw("Aufzug, Fahrstuhl, Lift, Aufzugsschacht, Gebäudekern, DIN 1356", "lift, elevator, lift shaft, building core",
                "ascensor, elevador, hueco, núcleo", "ascensore, elevatore, vano corsa, nucleo", "ascenseur, gaine, noyau"),
             "Aufzug (SH-180): Schacht 1,60 x 2,10 m (Kabine 1,10 x 1,40 m für 8 Personen); der Schacht als Umriss mit beiden\n"
             "Diagonalen (DIN 1356-1: Öffnung durch die Geschosse), die Kabine mit Fugen davor, die Tür unten als Lücke.",
             1600, 2100)
    m.connections([("Width*0.5", "0"), ("Width", "Height*0.5"), ("Width*0.5", "Height"), ("0", "Height*0.5")])
    m.geom(rect("0", "0", "Width", "Height"), comment="Schacht")
    m.geom(seg("0", "0", "Width", "Height") + seg("0", "Height", "Width", "0"), nofill=True, comment="Diagonalen")
    m.geom([moveto("Width*0.34", "Height*0.12"), lineto("Width*0.16", "Height*0.12"), lineto("Width*0.16", "Height*0.79"),
            lineto("Width*0.84", "Height*0.79"), lineto("Width*0.84", "Height*0.12"), lineto("Width*0.66", "Height*0.12")],
           nofill=True, comment="Kabine, die Tür unten offen")
    m.geom(seg("Width*0.3", "0", "Width*0.7", "0"), nofill=True, comment="Schachttür")
    return m


def shaft():
    m = real("shaft", "Shaft",
             kw("Schacht", "Shaft", "Patinillo", "Cavedio", "Gaine technique"),
             kw("Installationsschacht nach DIN 1356: Rechteck mit beiden Diagonalen (Öffnung durch die Decken).",
                "Service shaft after DIN 1356: rectangle with both diagonals (opening through the floors).",
                "Patinillo de instalaciones según DIN 1356: rectángulo con ambas diagonales.",
                "Cavedio impianti secondo DIN 1356: rettangolo con le due diagonali.",
                "Gaine technique selon DIN 1356 : rectangle avec ses deux diagonales."),
             kw("Schacht, Installationsschacht, Deckendurchbruch, Steigschacht, DIN 1356", "shaft, service shaft, riser, floor opening",
                "patinillo, hueco, apertura", "cavedio, cavedio impianti, foro", "gaine, gaine technique, trémie"),
             "Schacht (SH-180): 60 x 60 cm, Umriss mit beiden Diagonalen.", 600, 600)
    m.connections([("Width*0.5", "0"), ("Width", "Height*0.5"), ("Width*0.5", "Height"), ("0", "Height*0.5")])
    m.geom(rect("0", "0", "Width", "Height"), comment="Schacht")
    m.geom(seg("0", "0", "Width", "Height") + seg("0", "Height", "Width", "0"), nofill=True, comment="Diagonalen")
    return m


def ramp():
    m = real("ramp", "Ramp",
             kw("Rampe", "Ramp", "Rampa", "Rampa", "Rampe"),
             kw("Rampe nach DIN 1356 in echter Größe: der Pfeil zeigt nach oben, der Text die Steigung in Prozent (Shape-Daten).",
                "Ramp after DIN 1356 in real size: the arrow points up, the text gives the gradient in percent (shape data).",
                "Rampa según DIN 1356 a tamaño real: la flecha indica la subida, el texto la pendiente en porcentaje.",
                "Rampa secondo DIN 1356 in scala reale: la freccia indica la salita, il testo la pendenza in percentuale.",
                "Rampe selon DIN 1356 en taille réelle : la flèche monte, le texte donne la pente en pourcentage."),
             kw("Rampe, Steigung, barrierefrei, Zugang, Gebäudekern", "ramp, gradient, slope, accessible, access", "rampa, pendiente, accesible",
                "rampa, pendenza, accessibile", "rampe, pente, accessible"),
             "Rampe (SH-180): 1,20 x 6,00 m; Umriss, Lauflinie mit Pfeil nach oben, Text „6 %“ aus Prop.Gradient.",
             1200, 6000, text=kw("{fld 0} %", "{fld 0} %", "{fld 0} %", "{fld 0} %", "{fld 0} %"))
    m.cells(TxtPinX="Width*0.5", TxtPinY="Height*0.5", TxtWidth=("20 mm*User.S", "0.8 in*User.S"), TxtHeight=("4 mm*User.S", "0.16 in*User.S"),
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", TxtAngle="90 deg")
    props(m, [prop("Gradient", 2, kw("Steigung", "Gradient", "Pendiente", "Pendenza", "Pente"),
                   kw("Steigung in Prozent", "Gradient in percent", "Pendiente en porcentaje", "Pendenza in percentuale", "Pente en pourcentage"),
                   value="6", fmt=q("0.#"))])
    m.fields([{"value": "Prop.Gradient", "type": 2, "format": q("0.#")}])
    m.chars([{"Size": "6 pt"}])
    m.connections([("Width*0.5", "0"), ("Width", "Height*0.5"), ("Width*0.5", "Height"), ("0", "Height*0.5")])
    m.geom(rect("0", "0", "Width", "Height"), comment="Rampe")
    a = "2 mm*User.S"
    m.geom([moveto("Width*0.5", "Height*0.05"), lineto("Width*0.5", "Height*0.42")], nofill=True, comment="Pfeil, unterer Teil")
    m.geom([moveto("Width*0.5", "Height*0.58"), lineto("Width*0.5", "Height*0.95"),
            moveto(f"Width*0.5-{a}*0.45", f"Height*0.95-{a}"), lineto("Width*0.5", "Height*0.95"), lineto(f"Width*0.5+{a}*0.45", f"Height*0.95-{a}")],
           nofill=True, comment="Pfeil nach oben")
    return m


def sanitary(file, name_u, names, prompts, keywords, comment, w, h, draw):
    m = real(file, name_u, names, prompts, keywords, comment, w, h)
    m.connections([("Width*0.5", "Height", "0", "-1"), ("Width*0.5", "Height*0.5")])
    draw(m)
    return m


def toilet():
    def draw(m):
        m.geom(R(0.05, 0.72, 0.95, 1.0), comment="Spülkasten an der Wand (oben)")
        m.geom(E(0.5, 0.36, 0.42, 0.34), comment="Becken")
        m.geom(E(0.5, 0.33, 0.27, 0.22), nofill=True, comment="Öffnung")
    return sanitary("toilet", "Toilet", kw("WC", "Toilet", "Inodoro", "WC", "WC"),
                    kw("WC nach DIN 18022 in echter Größe (40 x 60 cm); die Wand oben.", "Toilet after DIN 18022 in real size (40 x 60 cm); wall at the top.",
                       "Inodoro según DIN 18022 a tamaño real (40 x 60 cm); la pared arriba.", "WC secondo DIN 18022 in scala reale (40 x 60 cm); parete in alto.",
                       "WC selon DIN 18022 en taille réelle (40 x 60 cm) ; le mur en haut."),
                    kw("WC, Toilette, Klosett, Sanitär, Bad", "toilet, WC, lavatory, sanitary, bathroom", "inodoro, váter, sanitario, baño",
                       "WC, vaso, sanitario, bagno", "WC, toilettes, cuvette, sanitaire"),
                    "WC (SH-180): 40 x 60 cm, Spülkasten an der Wand (oben), Becken und Öffnung als Ellipsen; die Wand oben, der\n"
                    "Verbindungspunkt 1 auf der Wandseite.", 400, 600, draw)


def washbasin():
    def draw(m):
        m.geom(R(0.0, 0.0, 1.0, 1.0), comment="Waschtisch")
        m.geom(E(0.5, 0.45, 0.36, 0.33), nofill=True, comment="Becken")
        m.geom(C(0.5, 0.88, 0.04), nofill=True, comment="Armatur")
    return sanitary("washbasin", "Washbasin", kw("Waschtisch", "Washbasin", "Lavabo", "Lavabo", "Lavabo"),
                    kw("Waschtisch nach DIN 18022 in echter Größe (60 x 50 cm); die Wand oben.", "Washbasin after DIN 18022 in real size (60 x 50 cm); wall at the top.",
                       "Lavabo según DIN 18022 a tamaño real (60 x 50 cm); la pared arriba.", "Lavabo secondo DIN 18022 in scala reale (60 x 50 cm); parete in alto.",
                       "Lavabo selon DIN 18022 en taille réelle (60 x 50 cm) ; le mur en haut."),
                    kw("Waschtisch, Waschbecken, Lavabo, Sanitär, Bad", "washbasin, sink, basin, sanitary, bathroom", "lavabo, lavamanos, sanitario",
                       "lavabo, lavandino, sanitario", "lavabo, vasque, sanitaire"),
                    "Waschtisch (SH-180): 60 x 50 cm, Platte, Becken (Ellipse) und Armatur (Kreis) an der Wand.", 600, 500, draw)


def urinal():
    def draw(m):
        m.geom(P([(0.0, 1.0), (1.0, 1.0), (1.0, 0.55), (0.8, 0.12), (0.2, 0.12), (0.0, 0.55)]), comment="Urinal")
        m.geom(P([(0.18, 0.86), (0.82, 0.86), (0.82, 0.58), (0.66, 0.28), (0.34, 0.28), (0.18, 0.58)]), nofill=True, comment="Schale")
    return sanitary("urinal", "Urinal", kw("Urinal", "Urinal", "Urinario", "Orinatoio", "Urinoir"),
                    kw("Urinal nach DIN 18022 in echter Größe (40 x 35 cm); die Wand oben.", "Urinal after DIN 18022 in real size (40 x 35 cm); wall at the top.",
                       "Urinario según DIN 18022 a tamaño real (40 x 35 cm); la pared arriba.", "Orinatoio secondo DIN 18022 in scala reale (40 x 35 cm); parete in alto.",
                       "Urinoir selon DIN 18022 en taille réelle (40 x 35 cm) ; le mur en haut."),
                    kw("Urinal, Pissoir, Sanitär, WC", "urinal, sanitary, toilet, WC", "urinario, sanitario, aseo", "orinatoio, sanitario, bagno",
                       "urinoir, sanitaire, WC"),
                    "Urinal (SH-180): 40 x 35 cm, eckige Schale an der Wand (oben).", 400, 350, draw)


SYMBOLS = [straight_stair(), spiral_stair(), lift(), ramp(), landing(), shaft(), toilet(), washbasin(), urinal()]

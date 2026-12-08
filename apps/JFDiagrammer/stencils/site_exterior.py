# site_exterior.py -- (JD47) the masters of "Außen" (stencils/site_exterior, SH-164) for make_site.py that no other
# outdoor stencil has: vehicles of an accident sketch (police car from above and from the side, SUV, van and
# coupé) and road markings.  Not a generator itself.
#
# From above like the vehicles of site_vehicles.py (front to the right, real size at 1:100); side views
# with the ground at y = 0: body outline with the wheel arches as arcs, the windows as holes, wheels as
# discs with the hub as a hole, each a section of its own.  Road markings are strips on their axis like a
# road (site_common.strip) of a kind of their own (KIND_MARK): white with a thin outline in the asphalt
# colour, the width of the line in real size in the shape data.

from site_common import Real, T, n, moveto, lineto, arcto, ellipse, rect, strip, finish_strip, length_row, ASPHALT, LIGHT, KIND_MARK  # noqa: F401
import site_vehicles as V


def police_car():
    L, B = 4700, 1820
    m = Real("police_car", "Police car", T("Polizeiwagen (von oben)", "Police car (top view)", "Coche de policía (vista superior)",
                                           "Auto della polizia (vista dall'alto)", "Voiture de police (vue de dessus)"),
             V.tell("Streifenwagen mit Lichtbalken auf dem Dach.", "Patrol car with a light bar on the roof.",
                    "Coche patrulla con barra de luces en el techo.", "Auto di pattuglia con barra luminosa sul tetto.",
                    "Voiture de patrouille avec rampe lumineuse sur le toit.", (L, B)),
             V.words("Polizei, Streifenwagen, Einsatzfahrzeug, Unfallskizze, Pkw", "police, patrol car, emergency vehicle, accident sketch, car",
                     "policía, coche patrulla, croquis de accidente", "polizia, auto di pattuglia, schizzo dell'incidente",
                     "police, voiture de patrouille, croquis d'accident"),
             "Polizeiwagen von oben (SH-164 „Polizeiwagen (von oben)“): Pkw 4,70 x 1,82 m wie der Mittelgroße Pkw, der Lichtbalken\n"
             "quer über das Dach als Loch mit dem Balken darin.", L, B + 2 * V.MIRROR, cap=0.04)
    y0, y1 = V.MIRROR, V.MIRROR + B
    bar = m.rect(L * 0.43, y0 + B * 0.18, L * 0.49, y1 - B * 0.18)
    V.car_body(m, L, B, roof_hole=bar)
    m.area(m.rect((L * 0.43, 1), (y0 + B * 0.18, 1), (L * 0.49, -1), (y1 - B * 0.18, -1)), comment="Lichtbalken")
    return m


def wheel(m, x, r):
    """a wheel standing on the ground (y = 0) at x: tyre and hub (hole)"""
    m.area(m.ell(x, r, r), comment="Rad")
    m.area(m.ell(x, r, r * 0.45), comment="Felge (Loch)")


def side_body(m, pts, wheels, arch):
    """a side outline from the points (mm, counter-clockwise from the rear bottom), its bottom edge with the
    wheel arches (radius `arch`) around the wheels' centres"""
    x0, yb = pts[0]
    rows = [moveto(*m.P(x0, yb))]
    for wx in sorted(wheels):
        rows.append(lineto(*m.P(wx - arch, yb)))
        rows.append(arcto(*m.P(wx + arch, yb), f"-Width*{n(arch / m.w)}"))
    for p in pts[1:]:
        rows.append(lineto(*m.P(*p)))
    rows.append(lineto(*m.P(x0, yb)))
    return rows


def police_car_side():
    L, Hh, r = 4700, 1600, 330
    m = Real("police_car_side", "Police car side view", T("Polizeiwagen", "Police car", "Coche de policía", "Auto della polizia",
                                                          "Voiture de police"),
             {"de": "Streifenwagen von der Seite (4,70 m lang), die Fahrtrichtung nach rechts.",
              "en": "Patrol car from the side (4.70 m long), driving to the right.",
              "es": "Coche patrulla de lado (4,70 m de largo), hacia la derecha.",
              "it": "Auto di pattuglia di lato (4,70 m), verso destra.",
              "fr": "Voiture de patrouille de profil (4,70 m), vers la droite."},
             V.words("Polizei, Streifenwagen, Seitenansicht, Unfallskizze", "police, patrol car, side view, accident sketch",
                     "policía, coche patrulla, vista lateral", "polizia, auto di pattuglia, vista laterale", "police, voiture de patrouille, vue de côté"),
             "Polizeiwagen von der Seite (SH-164 „Polizeiwagen“): 4,70 x 1,60 m mit Lichtbalken; Karosserie mit zwei Radläufen\n"
             "(Bögen), zwei Seitenfenster als Löcher, Räder Ø 66 cm mit Felge als Loch, der Lichtbalken mit Fuge auf dem Dach.",
             L, Hh, cap=0.04)
    pts = [(40, 280), (4660, 280), (4700, 420), (4700, 760), (3950, 900), (3300, 1380), (1350, 1380), (700, 1000), (0, 960), (0, 420)]
    m.area(side_body(m, pts, (900, 3800), 420), comment="Karosserie mit Radläufen")
    m.area(m.poly([(1450, 980), (2300, 980), (2300, 1300), (1500, 1300)]), comment="Seitenfenster hinten (Loch)")
    m.area(m.poly([(2380, 980), (3550, 980), (3200, 1300), (2380, 1300)]), comment="Seitenfenster vorn (Loch)")
    m.box(1900, (1380, 1), 2700, Hh, comment="Lichtbalken")
    wheel(m, 900, r)
    wheel(m, 3800, r)
    return m


# ------------------------------------------------------------------------------- (JD47) more vehicles of a sketch

def side_view(file, name_u, names, prompts, keywords, comment, L, Hh, pts, wheels, r, arch, windows):
    """a vehicle from the side: body with the wheel arches, side windows as holes, the wheels"""
    m = Real(file, name_u, names, prompts, keywords, comment, L, Hh, cap=0.04)
    m.area(side_body(m, pts, wheels, arch), comment="Karosserie mit Radläufen")
    for k, w in enumerate(windows):
        m.area(m.poly(w), comment="Seitenfenster (Löcher)" if k == 0 else None)
    for x in wheels:
        wheel(m, x, r)
    return m


def two_door_car():
    return V.car("two_door_car", "Two-door car",
                 T("Mittelgroßer Zweitürer", "Two-door car", "Cupé de dos puertas", "Coupé a due porte", "Coupé deux portes"),
                 ("Coupé mit zwei Türen, langer Haube und flachem Heck.", "Two-door coupé with a long bonnet and a sloping rear.",
                  "Cupé de dos puertas con capó largo y zaga inclinada.", "Coupé a due porte con cofano lungo e coda spiovente.",
                  "Coupé deux portes au long capot et à l'arrière fuyant."),
                 V.words("Pkw, Coupé, Zweitürer, Sportwagen, Unfallskizze", "car, coupé, two-door, sports car, accident sketch",
                         "turismo, cupé, dos puertas, croquis de accidente", "auto, coupé, due porte, schizzo dell'incidente",
                         "voiture, coupé, deux portes, croquis d'accident"),
                 "Mittelgroßer Zweitürer (SH-164; Visio: „Mittelgroßer Zweitürer…“): Coupé 4,40 x 1,80 m; lange Haube, die\n"
                 "Frontscheibe weit hinten, kurzes Dach, die flache Heckscheibe lang.", 4400, 1800, rear=240, front=400,
                 screen=(0.56, 0.67), back=(0.17, 0.34), mirror_x=0.60)


def suv():
    L, B = 4700, 1900
    m = Real("suv", "SUV", T("Geländewagen (von oben)", "SUV (top view)", "Todoterreno (vista superior)", "SUV (vista dall'alto)",
                             "SUV (vue de dessus)"),
             V.tell("Geländewagen (SUV) mit Dachreling.", "SUV with roof rails.", "Todoterreno (SUV) con barras de techo.",
                    "SUV con mancorrenti sul tetto.", "SUV avec barres de toit.", (L, B)),
             V.words("Geländewagen, SUV, Allrad, Pkw, Unfallskizze", "SUV, off-road vehicle, four-wheel drive, car, accident sketch",
                     "todoterreno, SUV, 4x4, croquis de accidente", "fuoristrada, SUV, 4x4, schizzo dell'incidente",
                     "tout-terrain, SUV, 4x4, croquis d'accident"),
             "Geländewagen von oben (SH-164 „Geländewagen (von oben)“): SUV 4,70 x 1,90 m; kantig (kleinere Schrägen an den Ecken),\n"
             "steile Heckklappe, die Dachreling als zwei Fugen längs des Dachs.", L, B + 2 * V.MIRROR, cap=0.04)
    y0, y1 = V.MIRROR, V.MIRROR + B
    V.car_body(m, L, B, rear=200, front=330, screen=(0.62, 0.72), back=(0.035, 0.10), mirror_x=0.645)
    V.slot(m, L * 0.15, L * 0.58, y0 + B * 0.10, comment="Dachreling (Fugen)")
    m.area(m.rect(L * 0.15, (y1 - B * 0.10, -1), L * 0.58, y1 - B * 0.10))
    return m


def van_side():
    L, Hh = 4900, 2000
    pts = [(40, 300), (4860, 300), (4900, 420), (4900, 820), (4760, 960), (4250, 1080), (3750, 1850), (3550, 1980), (100, 1980),
           (0, 1900), (0, 420)]
    windows = [[(3560, 1150), (4060, 1150), (3700, 1780), (3560, 1780)]]
    m = side_view("van_side", "Small van side view",
                  T("Kleintransporter", "Small van", "Furgoneta pequeña", "Furgone piccolo", "Petite fourgonnette"),
                  {"de": "Kleintransporter (Kastenwagen) von der Seite (4,90 m lang), die Fahrtrichtung nach rechts.",
                   "en": "Small panel van from the side (4.90 m long), driving to the right.",
                   "es": "Furgoneta pequeña de lado (4,90 m de largo), hacia la derecha.",
                   "it": "Furgone piccolo di lato (4,90 m), verso destra.",
                   "fr": "Petite fourgonnette de profil (4,90 m), vers la droite."},
                  V.words("Kleintransporter, Lieferwagen, Kastenwagen, Seitenansicht, Unfallskizze",
                          "van, delivery van, panel van, side view, accident sketch", "furgoneta, furgón, vista lateral, croquis de accidente",
                          "furgone, furgoncino, vista laterale, schizzo dell'incidente", "fourgonnette, utilitaire, vue de côté, croquis d'accident"),
                  "Kleintransporter von der Seite (SH-164 „Kleintransporter“): Kastenwagen 4,90 x 2,00 m wie der Kleine Lieferwagen;\n"
                  "Karosserie mit zwei Radläufen (Bögen), kurze Haube, das Fenster der Fahrertür als Loch, die Kanten von Fahrer-\n"
                  "und Schiebetür als Fugen, Räder Ø 64 cm mit Felge als Loch.", L, Hh, pts, (850, 3900), 320, 420, windows)
    for k, x in enumerate((2200, 3400)):
        m.area(m.rect(x, 600, (x, 1), 1850), comment="Türkanten (Fugen)" if k == 0 else None)
    return m


def suv_side():
    L, Hh = 4700, 1700
    pts = [(40, 420), (4660, 420), (4700, 560), (4700, 950), (4560, 1060), (3750, 1150), (3250, 1560), (160, 1560), (60, 1480),
           (0, 1150), (0, 560)]
    windows = [[(330, 1200), (950, 1200), (950, 1500), (390, 1500)],
               [(1030, 1200), (2150, 1200), (2150, 1500), (1030, 1500)],
               [(2230, 1200), (3590, 1200), (3225, 1500), (2230, 1500)]]
    m = side_view("suv_side", "SUV side view",
                  T("Geländewagen", "SUV", "Todoterreno", "SUV", "SUV"),
                  {"de": "Geländewagen (SUV) von der Seite (4,70 m lang), die Fahrtrichtung nach rechts.",
                   "en": "SUV from the side (4.70 m long), driving to the right.",
                   "es": "Todoterreno (SUV) de lado (4,70 m de largo), hacia la derecha.",
                   "it": "SUV di lato (4,70 m), verso destra.",
                   "fr": "SUV de profil (4,70 m), vers la droite."},
                  V.words("Geländewagen, SUV, Allrad, Seitenansicht, Unfallskizze", "SUV, off-road vehicle, four-wheel drive, side view, accident sketch",
                          "todoterreno, SUV, 4x4, vista lateral, croquis de accidente", "fuoristrada, SUV, 4x4, vista laterale, schizzo dell'incidente",
                          "tout-terrain, SUV, 4x4, vue de côté, croquis d'accident"),
                  "Geländewagen von der Seite (SH-164 „Geländewagen“): SUV 4,70 x 1,70 m mit Dachreling; hohe Karosserie mit zwei\n"
                  "Radläufen (Bögen), drei Seitenfenster als Löcher, die Dachreling mit Fuge auf dem Dach, Räder Ø 74 cm mit Felge als\n"
                  "Loch.", L, Hh, pts, (900, 3700), 370, 450, windows)
    m.box(700, (1560, 1), 2900, Hh, comment="Dachreling")
    return m


# ---- road markings: 1-D on their axis like a road, the width of the line in real size

MARK_KW = T("Fahrbahnmarkierung, Markierung, Straße, Unfallskizze", "road marking, lane line, road, accident sketch",
            "marca vial, calzada, croquis de accidente", "segnaletica orizzontale, carreggiata, schizzo dell'incidente",
            "marquage au sol, chaussée, croquis d'accident")
LINE_W = T("Strichbreite", "Line width", "Anchura de la línea", "Larghezza della linea", "Largeur de la ligne")
LINE_P = T("Breite des Strichs (Schmalstrich 0,12 m, Breitstrich 0,25 m)", "Width of the line (narrow 0.12 m, wide 0.25 m)",
           "Anchura de la línea (estrecha 0,12 m, ancha 0,25 m)", "Larghezza della linea (stretta 0,12 m, larga 0,25 m)",
           "Largeur de la ligne (étroite 0,12 m, large 0,25 m)")


def marking(file, name_u, names, prompts, words, comment, length_mm):
    """a white line on its axis (KIND_MARK): white fill, a thin outline of 12 % of its width (at most 1 pt) in the
    asphalt colour, so it shows on white paper and on asphalt alike"""
    kw = {l: words[l] + ", " + MARK_KW[l] for l in words}
    m = strip(file, name_u, names, prompts, kw, comment, 120, length_mm, KIND_MARK, ASPHALT, wlabel=LINE_W, wprompt=LINE_P)
    m.cells(FillForegnd=LIGHT, FillBkgnd=LIGHT, FillPattern="1", LineWeight="MIN(1 pt,Height/User.S*0.12)")
    return m


MARK_NOTE = ("Weiß (die helle Farbe des Designs) mit einem dünnen Umriss in der Asphaltfarbe (Variantenfarbe 7): sichtbar\n"
             "auf weißem Papier und auf der Fahrbahn; begründete Linienstärke: 12 % der Strichbreite auf dem Papier, höchstens\n"
             "1 pt, damit der Strich auch bei 1:200 weiß bleibt.  Art KIND_MARK (5): Markierungen verbinden sich Ende an Ende,\n"
             "nichts dockt in sie ein, keine Verbindung mit Straßen.")


def lane_marking():
    m = marking("lane_marking", "Lane edge line",
                T("Fahrstreifenbegrenzung", "Solid lane line", "Línea continua", "Linea continua", "Ligne continue"),
                T("Durchgezogene Linie (Fahrstreifenbegrenzung) auf ihrer Achse: ziehen Sie die Enden, die Strichbreite steht in den Shape-Daten.",
                  "Solid lane line on its axis: drag its ends, the line width is in the shape data.",
                  "Línea continua sobre su eje: arrastre los extremos, la anchura está en los datos de forma.",
                  "Linea continua sul suo asse: trascinarne le estremità, la larghezza è nei dati della forma.",
                  "Ligne continue sur son axe : faites glisser ses extrémités, la largeur est dans les données de forme."),
                T("Fahrstreifenbegrenzung, durchgezogene Linie, Sperrlinie, Trennzeichen", "solid line, continuous line, no overtaking",
                  "línea continua, línea de carril", "linea continua, linea di corsia", "ligne continue, ligne de voie"),
                "Fahrstreifenbegrenzung (SH-164; Visio: „Trennzeich…“): Deutung: durchgezogene Linie (Zeichen 295 StVO),\n"
                "Schmalstrich 0,12 m (Prop.Width), 1D auf der Achse wie die Gerade Straße, 10 m lang voreingestellt.\n" + MARK_NOTE,
                10000)
    finish_strip(m)
    m.geom(rect("0", "0", "Width", "Height"), comment="der Strich")
    return m


DASHES = 60   # dashes drawn at most (540 m at 3 m + 6 m), as site_parking.straight_road


def lane_divider():
    m = marking("lane_divider", "Lane divider line",
                T("Leitlinie", "Broken lane line", "Línea discontinua", "Linea tratteggiata", "Ligne discontinue"),
                T("Unterbrochene Linie (Leitlinie) auf ihrer Achse: ziehen Sie die Enden; Strichbreite, Strich- und Lückenlänge stehen in den Shape-Daten.",
                  "Broken lane line on its axis: drag its ends; line width, dash and gap length are in the shape data.",
                  "Línea discontinua sobre su eje: arrastre los extremos; anchura, trazo y hueco en los datos de forma.",
                  "Linea tratteggiata sul suo asse: trascinarne le estremità; larghezza, tratto e intervallo nei dati della forma.",
                  "Ligne discontinue sur son axe : faites glisser ses extrémités ; largeur, trait et intervalle dans les données de forme."),
                T("Leitlinie, unterbrochene Linie, gestrichelt, Trennlinie", "broken line, dashed line, lane divider, centre line",
                  "línea discontinua, línea central", "linea tratteggiata, linea di mezzeria", "ligne discontinue, ligne médiane"),
                "Leitlinie (SH-164; Visio: „Trennlinie“): unterbrochene Linie (Zeichen 340 StVO), Schmalstrich 0,12 m, Strich 3 m und\n"
                f"Lücke 6 m wie innerorts und in der Geraden Straße (außerorts 6 m / 12 m: Prop.Dash, Prop.Gap); bis {DASHES} Striche,\n"
                "jeder ein Abschnitt, der erste am Anfang, der letzte am Ende gekürzt; 12 m lang voreingestellt.\n" + MARK_NOTE,
                12000)
    finish_strip(m, user=[("D", "MAX(Prop.Dash,10 mm)", None, "Strichlänge"), ("P", "User.D+MAX(Prop.Gap,10 mm)", None, "Strich und Lücke")],
                 props=[length_row("Dash", T("Strichlänge", "Dash length", "Longitud del trazo", "Lunghezza del tratto", "Longueur du trait"),
                                   T("Länge eines Strichs (innerorts 3 m, außerorts 6 m)", "Length of one dash (3 m in town, 6 m outside)",
                                     "Longitud de un trazo (3 m en ciudad, 6 m fuera)", "Lunghezza di un tratto (3 m in città, 6 m fuori)",
                                     "Longueur d'un trait (3 m en ville, 6 m hors agglomération)"), 3000),
                        length_row("Gap", T("Lückenlänge", "Gap length", "Longitud del hueco", "Lunghezza dell'intervallo", "Longueur de l'intervalle"),
                                   T("Länge einer Lücke (innerorts 6 m, außerorts 12 m)", "Length of one gap (6 m in town, 12 m outside)",
                                     "Longitud de un hueco (6 m en ciudad, 12 m fuera)", "Lunghezza di un intervallo (6 m in città, 12 m fuori)",
                                     "Longueur d'un intervalle (6 m en ville, 12 m hors agglomération)"), 6000)])
    for i in range(DASHES):
        x0 = "0" if i == 0 else f"User.P*{i}"
        m.geom(rect(x0, "0", f"MIN(Width,{x0}+User.D)", "Height"), noshow=None if i == 0 else f"Width<=User.P*{i}",
               comment="Striche: jeder ein Abschnitt; die hinter dem Ende sind verborgen" if i == 0 else None)
    return m

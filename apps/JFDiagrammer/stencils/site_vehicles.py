# site_vehicles.py -- (JD47) the masters of "Fahrzeuge" (stencils/site_vehicles, SH-176) for make_site.py, and the
# vehicles that "Außen" (SH-164) shares.  Not a generator itself.
#
# Vehicles in top view, real size on master pages of 1:100, the front to the right (+x), the length along
# x.  Sizes of European vehicles (EU directive 96/53: width at most 2.55 m, articulated vehicle 16.50 m,
# articulated bus 18.75 m); a vehicle's size is what it is: fixed Width and Height, no shape data.
# The body is one outline with cut corners (the front rounder than the back), the windscreen and the
# rear window are holes (each a section of its own: Visio fills the figures of a section as one), the
# mirrors stand beside the body with a joint.  Turning circles: a ring between the outer and the inner
# diameter from the shape data.
#
# Lorries and buses: cab, body, trailer and the sections of an articulated bus or a tram side by side with
# a joint (bellows narrower, their sides folded in a zigzag); what sits on the roof (light bar, air
# conditioning, high roof, school bus sign, ladder) is a hole with the thing in it a joint smaller; doors
# on the right side and beads are holes one joint wide.  The fifth wheel of a tractor unit is a disc with
# its V-shaped slot open to the rear in a hole of the frame.

import math

from site_common import Real, T, paper, n, q, ellipse, seg, metres, moveto, lineto, arcto  # noqa: F401

VEHICLE_KW = T("Fahrzeug, Draufsicht, Verkehr, Lageplan, maßstäblich", "vehicle, top view, traffic, site plan, to scale",
               "vehículo, vista superior, tráfico, plano de situación, a escala", "veicolo, vista dall'alto, traffico, planimetria, in scala",
               "véhicule, vue de dessus, circulation, plan de masse, à l'échelle")


def words(de, en, es, it, fr):
    """keywords: the vehicle's own words before the common ones"""
    return {l: w + ", " + VEHICLE_KW[l] for l, w in zip(("de", "en", "es", "it", "fr"), (de, en, es, it, fr))}


def tell(de, en, es, it, fr, size):
    """a QuickInfo: what it is, then its size (length x width in m)"""
    l, b = size
    tail = {"de": f" Von oben, maßstäblich ({n(l / 1000).replace('.', ',')} x {n(b / 1000).replace('.', ',')} m), die Fahrtrichtung nach rechts.",
            "en": f" Top view, to scale ({n(l / 1000)} x {n(b / 1000)} m), driving to the right.",
            "es": f" Vista superior, a escala ({n(l / 1000).replace('.', ',')} x {n(b / 1000).replace('.', ',')} m), hacia la derecha.",
            "it": f" Vista dall'alto, in scala ({n(l / 1000).replace('.', ',')} x {n(b / 1000).replace('.', ',')} m), verso destra.",
            "fr": f" Vue de dessus, à l'échelle ({n(l / 1000).replace('.', ',')} x {n(b / 1000).replace('.', ',')} m), vers la droite."}
    return {k: v + tail[k] for k, v in zip(("de", "en", "es", "it", "fr"), (de, en, es, it, fr))}


MIRROR = 110   # a mirror stands this far out beside the body (mm)


def car_body(m, L, B, rear=250, front=420, screen=(0.60, 0.72), back=(0.20, 0.30), mirror_x=0.64, roof_hole=None):
    """a passenger car: body (cut corners), windscreen and rear window as holes, two mirrors; the body lies
    between y = MIRROR and MIRROR + B in a box of L x (B + 2 MIRROR)"""
    y0, y1 = MIRROR, MIRROR + B
    m.area(m.octagon(0, y0, L, y1, rear, front), comment="Karosserie")
    s0, s1 = screen
    m.area(m.poly([(L * s0, y0 + B * 0.15), (L * s1, y0 + B * 0.08), (L * s1, y1 - B * 0.08), (L * s0, y1 - B * 0.15)]),
           comment="Windschutzscheibe (Loch)")
    if back:
        b0, b1 = back
        m.area(m.poly([(L * b0, y0 + B * 0.11), (L * b1, y0 + B * 0.15), (L * b1, y1 - B * 0.15), (L * b0, y1 - B * 0.11)]),
               comment="Heckscheibe (Loch)")
    if roof_hole:
        m.area(roof_hole, comment="Dachaufbau (Loch)")
    mx = L * mirror_x
    m.box(mx, 0, mx + 120, (y0, -1), comment="Spiegel")
    m.box(mx, (y1, 1), mx + 120, y1 + MIRROR)


def car(file, name_u, names, prompts, keywords, comment, L, B, **kw):
    m = Real(file, name_u, names, tell(*prompts, (L, B)), keywords, comment, L, B + 2 * MIRROR, cap=0.04)
    car_body(m, L, B, **kw)
    return m


def compact_car():
    return car("compact_car", "Compact car", T("Kompakter Pkw", "Compact car", "Turismo compacto", "Auto compatta", "Voiture compacte"),
               ("Kleinwagen bzw. Kompaktklasse.", "Small or compact car.", "Turismo pequeño o compacto.", "Utilitaria o auto compatta.",
                "Petite voiture ou citadine."),
               words("Pkw, Auto, Kleinwagen, Kompaktwagen, Parkplatz", "car, automobile, small car, compact, parking",
                     "turismo, coche, utilitario, compacto, aparcamiento", "auto, automobile, utilitaria, compatta, parcheggio",
                     "voiture, automobile, citadine, compacte, parking"),
               "Kompakter Pkw (SH-176): 4,00 x 1,75 m.", 4000, 1750, rear=220, front=380)


def midsize_car():
    return car("midsize_car", "Midsize car", T("Mittelgroßer Pkw", "Midsize car", "Turismo mediano", "Auto media", "Voiture moyenne"),
               ("Pkw der Mittelklasse.", "Midsize passenger car.", "Turismo de gama media.", "Auto di classe media.",
                "Voiture de gamme moyenne."),
               words("Pkw, Auto, Mittelklasse, Limousine, Kombi, Parkplatz", "car, automobile, midsize, saloon, estate, parking",
                     "turismo, coche, gama media, berlina, aparcamiento", "auto, automobile, classe media, berlina, parcheggio",
                     "voiture, automobile, gamme moyenne, berline, parking"),
               "Mittelgroßer Pkw (SH-176; SH-164 „Mittelgroßer Pkw (von oben)“): 4,60 x 1,80 m.", 4600, 1800)


def small_van():
    L, B = 4900, 1950
    m = Real("small_van", "Small delivery van",
             T("Kleiner Lieferwagen", "Small delivery van", "Furgoneta pequeña", "Furgone piccolo", "Petite fourgonnette"),
             tell("Kleintransporter mit kurzer Haube und Kastenaufbau.", "Small van with a short bonnet and a box body.",
                  "Furgoneta con capó corto y caja.", "Furgone con cofano corto e cassone.", "Fourgonnette à capot court et caisse.", (L, B)),
             words("Lieferwagen, Kleintransporter, Transporter, Kastenwagen, Bus", "delivery van, van, minibus, panel van, transporter",
                   "furgoneta, furgón, reparto, transporte", "furgone, furgoncino, consegne, trasporto",
                   "fourgonnette, camionnette, utilitaire, livraison"),
             "Kleiner Lieferwagen (SH-176; SH-164 „Kleintransporter (von oben)“): 4,90 x 1,95 m, kurze Haube, die Frontscheibe\n"
             "weit vorn, Dach mit zwei Fugen (Sicken).", L, B + 2 * MIRROR, cap=0.04)
    y0, y1 = MIRROR, MIRROR + B
    m.area(m.octagon(0, y0, L, y1, 120, 380), comment="Karosserie")
    m.area(m.poly([(L * 0.80, y0 + B * 0.10), (L * 0.89, y0 + B * 0.07), (L * 0.89, y1 - B * 0.07), (L * 0.80, y1 - B * 0.10)]),
           comment="Windschutzscheibe (Loch)")
    for x in (0.30, 0.55):
        m.area(m.rect(L * x, y0 + B * 0.12, (L * x, 1), y1 - B * 0.12), comment="Sicke im Dach (Fuge)" if x == 0.30 else None)
    mx = L * 0.80
    m.box(mx, 0, mx + 130, (y0, -1), comment="Spiegel")
    m.box(mx, (y1, 1), mx + 130, y1 + MIRROR)
    return m


def truck():
    L, B, cab = 10000, 2550, 2300
    m = Real("truck", "Truck", T("Lkw", "Truck", "Camión", "Autocarro", "Camion porteur"),
             tell("Lastkraftwagen (Solofahrzeug) mit Fahrerhaus und Kofferaufbau.", "Rigid truck with cab and box body.",
                  "Camión rígido con cabina y caja.", "Autocarro con cabina e cassone.", "Camion porteur avec cabine et caisse.", (L, B)),
             words("Lkw, Lastwagen, Lastkraftwagen, Koffer, Anlieferung, Ladezone", "truck, lorry, rigid truck, box body, delivery, loading",
                   "camión, carga, reparto, caja", "autocarro, camion, carico, consegna", "camion, poids lourd, livraison, caisse"),
             "Lkw (SH-176): Solo-Lkw 10,00 x 2,55 m, Fahrerhaus 2,30 m mit Spiegeln, Aufbau mit Fuge davor.", L, B + 2 * MIRROR,
             cap=0.03)
    y0, y1 = MIRROR, MIRROR + B
    m.area(m.rect(0, y0, (L - cab - 150, -0.5), y1), comment="Kofferaufbau")
    m.area(m.octagon((L - cab - 150, 0.5), y0, L, y1, 60, 160), comment="Fahrerhaus")
    m.area(m.rect(L - 700, y0 + 300, L - 250, y1 - 300), comment="Dachluke (Loch)")
    mx = L - 900
    m.box(mx, 0, mx + 200, (y0, -1), comment="Spiegel")
    m.box(mx, (y1, 1), mx + 200, y1 + MIRROR)
    return m


def bicycle():
    L, B = 1800, 600
    m = Real("bicycle", "Bicycle top view", T("Fahrrad", "Bicycle", "Bicicleta", "Bicicletta", "Vélo"),
             tell("Fahrrad mit Lenker, Sattel und Rädern.", "Bicycle with handlebar, saddle and wheels.",
                  "Bicicleta con manillar, sillín y ruedas.", "Bicicletta con manubrio, sella e ruote.", "Vélo avec guidon, selle et roues.",
                  (L, B)),
             words("Fahrrad, Rad, Radweg, Fahrradstellplatz, Velo", "bicycle, bike, cycle, cycle path, bike parking",
                   "bicicleta, bici, carril bici", "bicicletta, bici, pista ciclabile", "vélo, bicyclette, piste cyclable"),
             "Fahrrad (SH-176): 1,80 x 0,60 m (Lenkerbreite); Hinterrad, Sattel, Rahmen, Vorderrad und der Lenker in zwei\n"
             "Hälften neben dem Rad, je mit Fuge.  NameU „Bicycle top view“: „Bicycle“ ist das Piktogramm der Symbole (JD31).",
             L, B, cap=0.03)
    c0, c1 = 270, 330
    m.box(0, c0, (560, -0.5), c1, comment="Hinterrad")
    m.box((560, 0.5), 200, (820, -0.5), 400, comment="Sattel")
    m.box((820, 0.5), 285, (1100, -0.5), 315, comment="Rahmen")
    m.box((1100, 0.5), c0, 1800, c1, comment="Vorderrad")
    m.box(1230, 0, 1290, (c0, -1), comment="Lenker")
    m.box(1230, (c1, 1), 1290, 600)
    return m


# ------------------------------------------------------------------------------- (JD47) more vehicles

def mirrors(m, x, y0, y1, w=120, out=MIRROR):
    """two mirrors beside the body (y0 .. y1) at x, w mm long, `out` mm out, a joint off the body"""
    m.box(x, y0 - out, x + w, (y0, -1), comment="Spiegel")
    m.box(x, (y1, 1), x + w, y1 + out)


def on_roof(m, x0, y0, x1, y1, what):
    """a thing on the roof (light bar, air conditioning, sign): a hole in the body, the thing in it a joint smaller"""
    m.area(m.rect(x0, y0, x1, y1), comment=f"{what}: Loch im Dach")
    m.area(m.rect((x0, 1), (y0, 1), (x1, -1), (y1, -1)), comment=what)


def slot(m, x0, x1, y, comment=None):
    """a hole one joint wide along x (the edge of a door, a roof rail, a bead in the roof)"""
    m.area(m.rect(x0, y, x1, (y, 1)), comment=comment)


def hull(m, x0, x1, y0, y1, c0=0, c1=0, comment=None):
    """a body between x0 and x1 (mm or (mm, joints)), the rear corners cut by c0 mm, the front ones by c1 (0: square)"""
    def add(v, d):
        return (v[0] + d, v[1]) if isinstance(v, tuple) else v + d
    pts = [(add(x0, c0), y0)] if c0 else [(x0, y0)]
    pts += [(add(x1, -c1), y0), (x1, y0 + c1), (x1, y1 - c1), (add(x1, -c1), y1)] if c1 else [(x1, y0), (x1, y1)]
    pts += [(add(x0, c0), y1), (x0, y1 - c0), (x0, y0 + c0)] if c0 else [(x0, y1)]
    m.area(m.poly(pts), comment=comment)


def bellows(m, x0, x1, y0, y1, folds, amp, comment="Faltenbalg des Gelenks"):
    """the bellows of a joint between two sections (x0 .. x1 mm, a joint off both): the sides folded in a zigzag"""
    k = 2 * folds

    def x(i):
        return (x0, 0.5) if i == 0 else (x1, -0.5) if i == k else x0 + (x1 - x0) * i / k
    low = [(x(i), y0 + (amp if i % 2 else 0)) for i in range(k + 1)]
    high = [(x(i), y1 - (amp if i % 2 else 0)) for i in reversed(range(k + 1))]
    m.area(m.poly(low + high), comment=comment)


def cab(m, x0, L, y0, y1, comment="Fahrerhaus"):
    """a lorry's cab from x0 (a joint behind it) to the front L: cut corners, a roof hatch, mirrors"""
    m.area(m.octagon((x0, 0.5), y0, L, y1, 60, 160), comment=comment)
    m.area(m.rect(L - 700, y0 + 300, L - 250, y1 - 300), comment="Dachluke (Loch)")
    mirrors(m, L - 900, y0, y1, w=200)


def large_car():
    return car("large_car", "Large car", T("Großer Pkw", "Large car", "Turismo grande", "Auto grande", "Grande voiture"),
               ("Großer Pkw (obere Mittel- oder Oberklasse) als Kombi.", "Large estate car (upper mid-size or luxury class).",
                "Turismo grande familiar (gama media alta o alta).", "Auto grande station wagon (classe medio-alta o superiore).",
                "Grande voiture break (haut de gamme)."),
               words("Pkw, Auto, Oberklasse, Kombi, Parkplatz", "car, automobile, large car, estate car, parking",
                     "turismo, coche, familiar, gama alta, aparcamiento", "auto, automobile, station wagon, classe superiore, parcheggio",
                     "voiture, automobile, break, haut de gamme, parking"),
               "Großer Pkw (SH-176): Oberklasse-Kombi 4,95 x 1,87 m; lange Haube, das Dach bis ans Heck, die steile Heckscheibe\n"
               "von oben schmal am Heck.", 4950, 1870, rear=240, front=450, screen=(0.61, 0.71), back=(0.035, 0.10), mirror_x=0.635)


def limousine():
    return car("limousine", "Limousine", T("Limousine", "Limousine", "Limusina", "Limousine", "Limousine"),
               ("Lange Oberklasse-Limousine.", "Long luxury saloon.", "Berlina de lujo larga.", "Berlina di lusso lunga.",
                "Grande berline de luxe."),
               words("Limousine, Oberklasse, Langversion, Chauffeur, Pkw", "limousine, luxury car, long wheelbase, chauffeur, car",
                     "limusina, berlina de lujo, chófer, turismo", "limousine, berlina di lusso, autista, auto",
                     "limousine, berline de luxe, chauffeur, voiture"),
               "Limousine (SH-176): Deutung: lange Oberklasse-Limousine (Langversion), 5,30 x 1,95 m; lange Haube, langes Dach,\n"
               "Stufenheck mit Kofferraumdeckel.", 5300, 1950, rear=300, front=480, screen=(0.62, 0.72), back=(0.17, 0.26), mirror_x=0.64)


def large_van():
    L, B = 6000, 2050
    m = Real("large_van", "Large van", T("Großer Lieferwagen", "Large delivery van", "Furgoneta grande", "Furgone grande", "Grand fourgon"),
             tell("Kastenwagen bis 3,5 t mit Hochdach.", "Panel van up to 3.5 t with a high roof.", "Furgón de hasta 3,5 t con techo alto.",
                  "Furgone fino a 3,5 t con tetto alto.", "Fourgon jusqu'à 3,5 t avec toit surélevé.", (L, B)),
             words("Lieferwagen, Transporter, Kastenwagen, Hochdach, Paketdienst", "delivery van, van, panel van, high roof, parcel service",
                   "furgoneta, furgón, techo alto, reparto", "furgone, tetto alto, consegne, trasporto",
                   "fourgon, utilitaire, toit surélevé, livraison"),
             "Großer Lieferwagen (SH-176): Kastenwagen 3,5 t, 6,00 x 2,05 m; kurze Haube, die Frontscheibe weit vorn; das Hochdach\n"
             "als Feld im Dach (Loch mit dem Dach darin, Fuge ringsum) mit vier Sicken.", L, B + 2 * MIRROR, cap=0.04)
    y0, y1 = MIRROR, MIRROR + B
    m.area(m.octagon(0, y0, L, y1, 120, 420), comment="Karosserie")
    m.area(m.poly([(4950, y0 + B * 0.09), (5330, y0 + B * 0.06), (5330, y1 - B * 0.06), (4950, y1 - B * 0.09)]),
           comment="Windschutzscheibe (Loch)")
    on_roof(m, 150, y0 + B * 0.05, 4850, y1 - B * 0.05, "Hochdach")
    for k, x in enumerate((1100, 2050, 3000, 3950)):
        m.area(m.rect(x, y0 + B * 0.14, (x, 1), y1 - B * 0.14), comment="Sicke im Hochdach (Fuge)" if k == 0 else None)
    mirrors(m, 4850, y0, y1, w=150)
    return m


def pickup(file, name_u, names, prompts, keywords, comment, L, B, bed, screen, mirror_x):
    """a pick-up: the open bed behind (walls around a hole), cab and bonnet in front with a joint"""
    m = Real(file, name_u, names, tell(*prompts, (L, B)), keywords, comment, L, B + 2 * MIRROR, cap=0.04)
    y0, y1 = MIRROR, MIRROR + B
    m.area(m.rect(0, y0, (bed, -0.5), y1), comment="Ladefläche: Bordwände")
    m.area(m.rect(90, y0 + 90, bed - 90, y1 - 90), comment="Ladefläche, oben offen (Loch)")
    m.area(m.octagon((bed, 0.5), y0, L, y1, 70, 400), comment="Kabine mit Haube")
    m.area(m.rect(bed + 130, y0 + B * 0.16, bed + 230, y1 - B * 0.16), comment="Heckscheibe der Kabine (Loch)")
    s0, s1 = screen
    m.area(m.poly([(s0, y0 + B * 0.14), (s1, y0 + B * 0.08), (s1, y1 - B * 0.08), (s0, y1 - B * 0.14)]), comment="Windschutzscheibe (Loch)")
    mirrors(m, mirror_x, y0, y1)
    return m


PICKUP_KW = ("Pickup, Pritsche, Ladefläche, Geländewagen", "pickup, pickup truck, cargo bed, utility vehicle",
             "pick-up, camioneta, caja de carga", "pick-up, cassone, fuoristrada", "pick-up, benne, plateau")


def compact_pickup():
    return pickup("compact_pickup", "Compact pickup",
                  T("Kompakter Pickup", "Compact pickup", "Pick-up compacta", "Pick-up compatto", "Pick-up compact"),
                  ("Pickup mit Einzelkabine und langer, offener Ladefläche.", "Pickup with a single cab and a long open bed.",
                   "Pick-up de cabina simple con caja abierta larga.", "Pick-up a cabina singola con cassone lungo.",
                   "Pick-up à cabine simple avec longue benne ouverte."),
                  words(*PICKUP_KW), "Kompakter Pickup (SH-176; SH-164 „Kleiner Pickup“): 5,10 x 1,85 m, Einzelkabine; Ladefläche 2,00 m\n"
                  "hinten mit Bordwänden (oben offen: Loch), Kabine mit Haube mit Fuge davor.", 5100, 1850, 2000, (3550, 3950), 3480)


def large_pickup():
    return pickup("large_pickup", "Large pickup",
                  T("Großer Pickup", "Large pickup", "Pick-up grande", "Pick-up grande", "Grand pick-up"),
                  ("Großer Pickup mit Doppelkabine und offener Ladefläche.", "Large pickup with a double cab and an open bed.",
                   "Pick-up grande de doble cabina con caja abierta.", "Pick-up grande a doppia cabina con cassone.",
                   "Grand pick-up à double cabine avec benne ouverte."),
                  words(*PICKUP_KW), "Großer Pickup (SH-176): 5,90 x 2,05 m, Doppelkabine (langes Dach); Ladefläche 1,75 m hinten mit\n"
                  "Bordwänden (oben offen: Loch), Kabine mit Haube mit Fuge davor.", 5900, 2050, 1750, (4300, 4720), 4230)


LORRY_KW = ("Sattelzug, Sattelzugmaschine, Auflieger, Lkw, Spedition", "articulated lorry, semi-trailer truck, tractor unit, semi-trailer, haulage",
            "camión articulado, cabeza tractora, semirremolque", "autoarticolato, trattore stradale, semirimorchio",
            "semi-remorque, tracteur routier, poids lourd")


def semi(file, name_u, names, prompts, comment, L, trailer, gap):
    """a tractor unit with its semi-trailer: the trailer behind, between it and the cab the frame, the cab in front"""
    B = 2550
    m = Real(file, name_u, names, tell(*prompts, (L, B)), words(*LORRY_KW), comment, L, B + 2 * MIRROR, cap=0.03)
    y0, y1 = MIRROR, MIRROR + B
    ym = y0 + B / 2
    m.area(m.rect(0, y0, (trailer, -0.5), y1), comment="Auflieger")
    m.area(m.rect((trailer, 0.5), ym - 550, (trailer + gap, -0.5), ym + 550), comment="Rahmen der Zugmaschine vor dem Auflieger")
    cab(m, trailer + gap, L, y0, y1)
    return m


def small_semi():
    return semi("small_semi", "Small semi-trailer truck",
                T("Kleiner Sattelzug", "Small semi-trailer truck", "Vehículo articulado pequeño", "Autoarticolato piccolo",
                  "Petit véhicule articulé"),
                ("Sattelzug für die Stadt: kurze Zugmaschine mit kurzem Auflieger.", "City articulated lorry: short tractor unit with a short semi-trailer.",
                 "Vehículo articulado urbano: cabeza tractora corta con semirremolque corto.",
                 "Autoarticolato urbano: trattore corto con semirimorchio corto.", "Véhicule articulé urbain : tracteur court et semi-remorque courte."),
                "Kleiner Sattelzug (SH-176; Visio: „Kl. Sattelschlep…“): Deutung: Stadt-Sattelzug, 12,00 x 2,55 m; Auflieger 9,40 m,\n"
                "dazwischen 0,50 m Rahmen der Zugmaschine, Verteiler-Fahrerhaus 2,10 m mit Spiegeln.", 12000, 9400, 500)


def large_semi():
    return semi("large_semi", "Large semi-trailer truck",
                T("Großer Sattelzug", "Large semi-trailer truck", "Vehículo articulado grande", "Autoarticolato grande", "Grand véhicule articulé"),
                ("Sattelzug in der größten zulässigen Länge.", "Articulated lorry at the largest permitted length.",
                 "Vehículo articulado con la longitud máxima permitida.", "Autoarticolato della massima lunghezza consentita.",
                 "Véhicule articulé à la longueur maximale autorisée."),
                "Großer Sattelzug (SH-176; Visio: „Gr. Sattelschlep…“): 16,50 x 2,55 m (EU 96/53); Auflieger 13,60 m, dazwischen\n"
                "0,60 m Rahmen der Zugmaschine, Fernverkehrs-Fahrerhaus 2,30 m mit Spiegeln.", 16500, 13600, 600)


TRACTORS = {
    # key: (names, length, cab, rear axles (x from the back), fifth wheel (x), what)
    "large": (T("Große Zugmaschine", "Large tractor unit", "Cabeza tractora grande", "Trattore stradale grande", "Grand tracteur routier"),
              6900, 2400, (1050, 2400), 1750, "6,90 x 2,55 m, dreiachsig (6x2) mit Doppelachse hinten, Fernverkehrs-Fahrerhaus 2,40 m"),
    "medium": (T("Mittelgroße Zugmaschine", "Medium tractor unit", "Cabeza tractora mediana", "Trattore stradale medio",
                 "Tracteur routier moyen"), 6000, 2300, (1350,), 1750, "6,00 x 2,55 m, zweiachsig (4x2), Fahrerhaus 2,30 m"),
    "small": (T("Kleine Zugmaschine", "Small tractor unit", "Cabeza tractora pequeña", "Trattore stradale piccolo", "Petit tracteur routier"),
              5600, 2000, (1250,), 1600, "5,60 x 2,55 m, zweiachsig (4x2), kurzes Verteiler-Fahrerhaus 2,00 m"),
}


def fifth_wheel(m, cx, cy, r):
    """the coupling plate in a hole of radius r mm: a disc a joint smaller, its V-shaped slot open to the rear"""
    a = math.radians(26)
    ca, sa = math.cos(a), math.sin(a)
    k = 1 - math.cos((math.pi - a) / 2)          # the bow of each of the two arcs per radius
    bow = f"Width*{n(r * k / m.w)}-User.J*{n(k)}"
    p1 = (m.X((cx - r * ca, ca)), m.Y((cy - r * sa, sa)))
    p2 = (m.X((cx - r * ca, ca)), m.Y((cy + r * sa, -sa)))
    s = r * 0.12
    rows = [moveto(*p1), arcto(m.X((cx + r, -1)), m.Y(cy), bow), arcto(*p2, bow)]
    rows += [lineto(*m.P(x, y)) for x, y in ((cx - r * 0.45, cy + s), (cx + r * 0.05, cy + s), (cx + r * 0.05, cy - s), (cx - r * 0.45, cy - s))]
    rows.append(lineto(*p1))
    m.area(m.ell(cx, cy, r), comment="Sattelkupplung: Loch im Rahmen")
    m.area(rows, comment="Sattelkupplung: Platte mit dem Einfahrtrichter nach hinten")


def tractor_unit(kind):
    names, L, cab_l, axles, fw, what = TRACTORS[kind]
    B = 2550
    m = Real(f"tractor_unit_{kind}", names["en"], names,
             tell("Sattelzugmaschine ohne Auflieger, die Sattelkupplung hinten sichtbar.", "Tractor unit without a trailer, the fifth wheel visible.",
                  "Cabeza tractora sin semirremolque, con la quinta rueda visible.", "Trattore stradale senza semirimorchio, ralla visibile.",
                  "Tracteur routier sans semi-remorque, sellette visible.", (L, B)),
             words("Zugmaschine, Sattelzugmaschine, Sattelkupplung, Lkw, Spedition", "tractor unit, truck tractor, fifth wheel, lorry, haulage",
                   "cabeza tractora, quinta rueda, camión", "trattore stradale, ralla, camion", "tracteur routier, sellette, poids lourd"),
             f"{names['de']} (SH-176): {what}.  Rahmen 1,10 m breit mit der Sattelkupplung (Platte Ø 0,90 m mit\n"
             "Einfahrtrichter, in einem Loch des Rahmens), Kotflügel über den Hinterachsen beiderseits mit Fuge, das Fahrerhaus mit\n"
             "Fuge davor.", L, B + 2 * MIRROR, cap=0.03)
    y0, y1 = MIRROR, MIRROR + B
    ym = y0 + B / 2
    m.area(m.rect(0, ym - 550, (L - cab_l, -0.5), ym + 550), comment="Rahmen")
    xa, xb = min(axles) - 650, max(axles) + 650
    m.box(xa, y0, xb, (ym - 550, -1), comment="Kotflügel über den Hinterrädern")
    m.box(xa, (ym + 550, 1), xb, y1)
    fifth_wheel(m, fw, ym, 450)
    cab(m, L - cab_l, L, y0, y1)
    return m


def semi_trailer():
    L, B = 13600, 2550
    m = Real("semi_trailer", "Semi-trailer", T("Sattelauflieger", "Semi-trailer", "Semirremolque", "Semirimorchio", "Semi-remorque"),
             tell("Sattelauflieger mit dem Königszapfen vorn.", "Semi-trailer with its kingpin at the front.", "Semirremolque con el pivote delante.",
                  "Semirimorchio con il perno di traino davanti.", "Semi-remorque avec le pivot d'attelage à l'avant.", (L, B)),
             words("Auflieger, Sattelauflieger, Trailer, Königszapfen, Spedition", "semi-trailer, trailer, kingpin, haulage, lorry",
                   "semirremolque, remolque, pivote", "semirimorchio, rimorchio, perno di traino", "semi-remorque, remorque, pivot d'attelage"),
             "Sattelauflieger (SH-176; Visio: „Sattelauflie…“): 13,60 x 2,55 m (EU 96/53); der Königszapfen 1,60 m hinter der\n"
             "Stirnwand als Loch mit dem Zapfen darin.", L, B, cap=0.03)
    m.area(m.rect(0, 0, L, B), comment="Aufbau")
    m.area(m.ell(L - 1600, B / 2, 250), comment="Königszapfen: Loch")
    m.area(m.ell(L - 1600, B / 2, 250, j=1), comment="Königszapfen")
    return m


BUS_OUT = 200   # a bus' mirrors stand this far out (mm)
BUS_KW = ("Bus, Omnibus, Linienbus, ÖPNV, Haltestelle", "bus, coach, public transport, bus stop, transit",
          "autobús, transporte público, parada", "autobus, trasporto pubblico, fermata", "autobus, transport public, arrêt")


def bus_roof(m, L, y0, y1, doors, units=(), hatches=()):
    """the windscreen at the front (a band, hole), doors on the right (y0) as joints along the edge, air conditioning on
    the roof, roof hatches as holes"""
    ym = (y0 + y1) / 2
    B = y1 - y0
    m.area(m.poly([(L - 560, y0 + B * 0.10), (L - 330, y0 + B * 0.07), (L - 330, y1 - B * 0.07), (L - 560, y1 - B * 0.10)]),
           comment="Frontscheibe (Loch)")
    for k, (a, b) in enumerate(doors):
        slot(m, a, b, y0 + 90, comment="Türen rechts: Fugen am Rand" if k == 0 else None)
    for a, b in units:
        on_roof(m, a, y0 + (y1 - y0) * 0.2, b, y1 - (y1 - y0) * 0.2, "Klimaanlage")
    for k, (a, b) in enumerate(hatches):
        m.area(m.rect(a, ym - 300, b, ym + 300), comment="Dachluke (Loch)" if k == 0 else None)


def city_bus():
    L, B = 12000, 2550
    m = Real("city_bus", "City bus", T("Stadtbus", "City bus", "Autobús urbano", "Autobus urbano", "Autobus urbain"),
             tell("Linienbus mit drei Türen rechts.", "City bus with three doors on the right.", "Autobús urbano con tres puertas a la derecha.",
                  "Autobus urbano con tre porte a destra.", "Autobus urbain avec trois portes à droite.", (L, B)),
             words(*BUS_KW), "Stadtbus (SH-176; Visio: „Schienenbus“): Deutung: Linienbus (NameU „City bus“, „Bus“ ist vergeben),\n"
             "12,00 x 2,55 m; drei Türen rechts als Fugen am Rand, die Frontscheibe als Band, Klimaanlage und zwei Dachluken, Spiegel vorn.", L, B + 2 * BUS_OUT, cap=0.03)
    y0, y1 = BUS_OUT, BUS_OUT + B
    m.area(m.octagon(0, y0, L, y1, 150, 260), comment="Karosserie")
    bus_roof(m, L, y0, y1, [(1500, 2700), (5400, 6600), (9900, 11100)], units=[(6900, 9100)], hatches=[(3200, 3800), (10000, 10600)])
    mirrors(m, L - 450, y0, y1, w=150, out=BUS_OUT)
    return m


def articulated_bus():
    L, B = 18750, 2550
    m = Real("articulated_bus", "Articulated bus", T("Gelenkbus", "Articulated bus", "Autobús articulado", "Autobus snodato", "Autobus articulé"),
             tell("Gelenkbus mit Faltenbalg und vier Türen rechts.", "Articulated bus with bellows and four doors on the right.",
                  "Autobús articulado con fuelle y cuatro puertas a la derecha.", "Autobus snodato con soffietto e quattro porte a destra.",
                  "Autobus articulé avec soufflet et quatre portes à droite.", (L, B)),
             words("Gelenkbus, Bus, Linienbus, ÖPNV, Haltestelle", "articulated bus, bendy bus, bus, public transport, bus stop",
                   "autobús articulado, transporte público, parada", "autobus snodato, trasporto pubblico, fermata",
                   "autobus articulé, bus, transport public, arrêt"),
             "Gelenkbus (SH-176; Visio: „Schienenbus mit Gelenk“, Deutung: Gelenkbus): 18,75 x 2,55 m (EU 96/53); Vorderwagen 11,20 m, Gelenk 1,00 m\n"
             "als Faltenbalg (schmaler, Seiten im Zickzack), Nachläufer 6,55 m; vier Türen rechts als Fugen am Rand, Klimaanlage\n"
             "und Dachluken.", L, B + 2 * BUS_OUT, cap=0.03)
    y0, y1 = BUS_OUT, BUS_OUT + B
    hull(m, 0, (6550, -0.5), y0, y1, c0=150, comment="Nachläufer")
    bellows(m, 6550, 7550, y0 + 120, y1 - 120, 5, 90)
    hull(m, (7550, 0.5), L, y0, y1, c1=260, comment="Vorderwagen")
    bus_roof(m, L, y0, y1, [(1000, 2200), (4800, 6000), (12300, 13500), (16650, 17850)], units=[(13800, 16000)],
             hatches=[(2800, 3400), (9000, 9600)])
    mirrors(m, L - 450, y0, y1, w=150, out=BUS_OUT)
    return m


def school_bus():
    L, B = 11000, 2550
    m = Real("school_bus", "School bus", T("Schulbus", "School bus", "Autobús escolar", "Scuolabus", "Bus scolaire"),
             tell("Schulbus mit dem Schulbus-Schild vorn und hinten.", "School bus with the school bus sign at the front and rear.",
                  "Autobús escolar con la señal de transporte escolar delante y detrás.", "Scuolabus con il cartello di trasporto scolastico davanti e dietro.",
                  "Bus scolaire avec le panneau de transport scolaire à l'avant et à l'arrière.", (L, B)),
             words("Schulbus, Bus, Schülerbeförderung, Haltestelle, Schule", "school bus, bus, school transport, bus stop, school",
                   "autobús escolar, transporte escolar, parada", "scuolabus, trasporto scolastico, fermata",
                   "bus scolaire, transport scolaire, arrêt"),
             "Schulbus (SH-176): europäischer Überlandbus 11,00 x 2,55 m (F14, kein US-Schulbus): die Kennung als Schildfläche\n"
             "0,60 x 0,60 m vorn und hinten auf dem Dach (Loch mit dem Schild darin, ohne Schrift); zwei Türen rechts als Fugen\n"
             "am Rand, die Frontscheibe als Band.", L, B + 2 * BUS_OUT, cap=0.03)
    y0, y1 = BUS_OUT, BUS_OUT + B
    ym = y0 + B / 2
    m.area(m.octagon(0, y0, L, y1, 150, 260), comment="Karosserie")
    bus_roof(m, L, y0, y1, [(4800, 6000), (9000, 10100)])
    on_roof(m, L - 1300, ym - 300, L - 700, ym + 300, "Schulbus-Schild vorn")
    on_roof(m, 350, ym - 300, 950, ym + 300, "Schulbus-Schild hinten")
    mirrors(m, L - 450, y0, y1, w=150, out=BUS_OUT)
    return m


def tram():
    L, B = 30000, 2650
    m = Real("tram", "Tram", T("Straßenbahn", "Tram", "Tranvía", "Tram", "Tramway"),
             tell("Niederflur-Straßenbahn aus drei Wagenteilen mit zwei Gelenken, Stromabnehmer auf dem Mittelteil.",
                  "Three-section low-floor tram with two joints, pantograph on the middle section.",
                  "Tranvía de piso bajo de tres módulos con dos articulaciones y pantógrafo en el módulo central.",
                  "Tram a pianale ribassato in tre casse con due snodi, pantografo sulla cassa centrale.",
                  "Tramway à plancher bas en trois caisses avec deux articulations, pantographe sur la caisse centrale.", (L, B)),
             words("Straßenbahn, Niederflur, Stromabnehmer, ÖPNV, Gleis", "tram, streetcar, light rail, pantograph, public transport",
                   "tranvía, metro ligero, pantógrafo, transporte público", "tram, tranvia, pantografo, trasporto pubblico",
                   "tramway, tram, pantographe, transport public"),
             "Straßenbahn (SH-176): Niederflur-Zweirichtungswagen 30,00 x 2,65 m (BOStrab, nicht EU 96/53); drei Wagenteile 10,00 /\n"
             "9,00 / 10,00 m mit verjüngten Köpfen und Frontscheiben an beiden Enden, zwei Gelenke 0,50 m als Faltenbalg, der\n"
             "Stromabnehmer auf dem Mittelteil als Raute (Loch) mit der Schleifleiste quer darin.", L, B, cap=0.03)
    y0, y1, ym = 0, B, B / 2
    hull(m, 0, (10000, -0.5), y0, y1, c0=700, comment="Wagenteil hinten (Kopf)")
    bellows(m, 10000, 10500, y0 + 150, y1 - 150, 2, 80)
    hull(m, (10500, 0.5), (19500, -0.5), y0, y1, comment="Mittelteil")
    bellows(m, 19500, 20000, y0 + 150, y1 - 150, 2, 80, comment=None)
    hull(m, (20000, 0.5), L, y0, y1, c1=700, comment="Wagenteil vorn (Kopf)")
    m.area(m.poly([(L - 1350, y0 + B * 0.13), (L - 950, y0 + B * 0.09), (L - 950, y1 - B * 0.09), (L - 1350, y1 - B * 0.13)]),
           comment="Frontscheiben (Löcher)")
    m.area(m.poly([(1350, y0 + B * 0.13), (950, y0 + B * 0.09), (950, y1 - B * 0.09), (1350, y1 - B * 0.13)]))
    cx = 15000
    m.area(m.poly([(cx - 900, ym), (cx, ym - 700), (cx + 900, ym), (cx, ym + 700)]), comment="Stromabnehmer: Raute (Loch)")
    m.area(m.rect(cx - 130, ym - 480, cx + 130, ym + 480), comment="Schleifleiste")
    return m


def fire_engine():
    L, B = 8000, 2550
    m = Real("fire_engine", "Fire engine", T("Löschfahrzeug", "Fire engine", "Camión de bomberos", "Autopompa", "Camion de pompiers"),
             tell("Hilfeleistungslöschfahrzeug mit Mannschaftskabine, Blaulichtbalken und Steckleiter auf dem Dach.",
                  "Fire engine with crew cab, light bar and a ladder on the roof.", "Camión de bomberos con cabina, barra de luces y escalera en el techo.",
                  "Autopompa con cabina, barra luminosa e scala sul tetto.", "Camion de pompiers avec cabine, rampe lumineuse et échelle sur le toit.",
                  (L, B)),
             words("Feuerwehr, Löschfahrzeug, HLF, Einsatzfahrzeug, Feuerwehrzufahrt", "fire engine, fire truck, fire brigade, emergency vehicle, fire access",
                   "bomberos, camión de bomberos, vehículo de emergencia", "vigili del fuoco, autopompa, mezzo di soccorso",
                   "pompiers, camion de pompiers, véhicule d'intervention"),
             "Löschfahrzeug (SH-176; Visio: „Löschfahrze…“): HLF 8,00 x 2,55 m; Aufbau 4,95 m mit der Steckleiter auf dem Dach\n"
             "(Loch, darin die Leiter mit Fuge, die Felder zwischen den Sprossen Löcher), Mannschaftskabine 3,05 m mit Fuge davor,\n"
             "der Blaulichtbalken quer über ihr Dach wie beim Polizeiwagen.", L, B + 2 * MIRROR, cap=0.03)
    y0, y1 = MIRROR, MIRROR + B
    ym = y0 + B / 2
    m.area(m.rect(0, y0, (4950, -0.5), y1), comment="Aufbau mit Geräteräumen")
    on_roof(m, 300, ym - 330, 4650, ym + 330, "Steckleiter")
    k, rung = 12, 70
    step = (4470 - 480 + rung) / k
    for i in range(k):
        a = 480 + i * step
        m.area(m.rect(a, ym - 140, a + step - rung, ym + 140), comment="zwischen den Sprossen (Löcher)" if i == 0 else None)
    m.area(m.octagon((4950, 0.5), y0, L, y1, 60, 180), comment="Mannschaftskabine")
    on_roof(m, L - 950, y0 + B * 0.12, L - 700, y1 - B * 0.12, "Blaulichtbalken")
    mirrors(m, L - 1250, y0, y1, w=200)
    return m


def ambulance():
    L, B, box = 6500, 2200, 4300
    m = Real("ambulance", "Ambulance", T("Krankenwagen", "Ambulance", "Ambulancia", "Ambulanza", "Ambulance"),
             tell("Rettungswagen (RTW) mit Kofferaufbau und Blaulichtbalken.", "Ambulance with a box body and a light bar.",
                  "Ambulancia con caja y barra de luces.", "Ambulanza con cellula sanitaria e barra luminosa.",
                  "Ambulance avec cellule sanitaire et rampe lumineuse.", (L, B)),
             words("Rettungswagen, Krankenwagen, RTW, Rettungsdienst, Einsatzfahrzeug", "ambulance, rescue vehicle, paramedic, emergency vehicle",
                   "ambulancia, vehículo de emergencia, rescate", "ambulanza, soccorso, mezzo di emergenza", "ambulance, secours, véhicule d'urgence"),
             "Krankenwagen (SH-176; Visio: „Krankenwa…“): RTW 6,50 x 2,20 m; Kofferaufbau 4,30 m mit Dachluke, das schmalere\n"
             "Fahrerhaus (2,00 m) mit Haube und Frontscheibe mit Fuge davor, der Blaulichtbalken quer über sein Dach wie beim\n"
             "Polizeiwagen.", L, B + 2 * MIRROR, cap=0.04)
    y0, y1 = MIRROR, MIRROR + B
    ym = y0 + B / 2
    m.area(m.rect(0, y0, (box, -0.5), y1), comment="Kofferaufbau")
    m.area(m.rect(1500, ym - 350, 2200, ym + 350), comment="Dachluke (Loch)")
    c0, c1 = y0 + 100, y1 - 100
    m.area(m.octagon((box, 0.5), c0, L, c1, 80, 380), comment="Fahrerhaus mit Haube")
    on_roof(m, 4550, c0 + 200, 4800, c1 - 200, "Blaulichtbalken")
    m.area(m.poly([(5300, c0 + 260), (5700, c0 + 150), (5700, c1 - 150), (5300, c1 - 260)]), comment="Windschutzscheibe (Loch)")
    mirrors(m, 5200, c0, c1, w=140, out=c0)
    return m


def motorcycle():
    L, B = 2150, 850
    c = B / 2
    m = Real("motorcycle", "Motorcycle", T("Motorrad", "Motorcycle", "Motocicleta", "Motocicletta", "Moto"),
             tell("Motorrad mit Lenker, Tank, Sitzbank und Auspuff rechts.", "Motorcycle with handlebar, tank, seat and exhaust on the right.",
                  "Motocicleta con manillar, depósito, asiento y escape a la derecha.", "Motocicletta con manubrio, serbatoio, sella e scarico a destra.",
                  "Moto avec guidon, réservoir, selle et échappement à droite.", (L, B)),
             words("Motorrad, Krad, Zweirad, Motorradstellplatz", "motorcycle, motorbike, two-wheeler, motorcycle parking",
                   "motocicleta, moto, dos ruedas", "motocicletta, moto, due ruote", "moto, motocyclette, deux-roues"),
             "Motorrad (SH-176): 2,15 x 0,85 m (Lenkerbreite); Hinterrad, Sitzbank, Tank und Vorderrad hintereinander, der Lenker in\n"
             "zwei Hälften neben dem Tank, der Auspuff rechts neben dem Hinterrad, je mit Fuge.", L, B, cap=0.03)
    m.box(0, c - 90, (650, -0.5), c + 90, comment="Hinterrad")
    m.area(m.poly([((650, 0.5), c - 130), ((1250, -0.5), c - 170), ((1250, -0.5), c + 170), ((650, 0.5), c + 130)]), comment="Sitzbank")
    m.area(m.poly([((1250, 0.5), c - 200), (1450, c - 210), ((1560, -0.5), c - 140), ((1560, -0.5), c + 140), (1450, c + 210),
                   ((1250, 0.5), c + 200)]), comment="Tank")
    m.box((1560, 0.5), c - 65, L, c + 65, comment="Vorderrad")
    m.box(1440, 0, 1500, (c - 210, -1), comment="Lenker")
    m.box(1440, (c + 210, 1), 1500, B)
    m.box(200, c - 290, 880, (c - 150, -1), comment="Auspuff")
    return m


TURNING = {
    # key: (file, NameU, names, outer, inner, comment)
    "small": ("turning_circle_small", "Turning circle small",
              T("Wendekreis klein", "Turning circle small", "Círculo de giro pequeño", "Cerchio di sterzata piccolo",
                "Cercle de braquage petit"), 11000, 5800, "Pkw (übliche Werte: Wendekreis 11 m)"),
    # (JD47) the inner diameter: the circle the inner rear wheel leaves free, 2 x (sqrt(R² - a²) - b) with R the outer
    # radius, a the wheelbase (front axle to the middle of the rear axles), b the width over the rear wheels
    "large": ("turning_circle_large", "Turning circle large",
              T("Wendekreis groß", "Turning circle large", "Círculo de giro grande", "Cerchio di sterzata grande", "Cercle de braquage grand"),
              13000, 6800, "großer Pkw und Transporter bis 3,5 t (Wendekreis 13 m)",
              "Begründung: Transporter 3,5 t mit langem Radstand und große Pkw wenden in etwa 13 m (Wand zu Wand); innen\n"
              "2 x (√(6,5² − 3,6²) − 2,0) = 6,8 m mit Radstand 3,6 m und 2,0 m Breite über den Hinterrädern."),
    "truck": ("turning_circle_truck", "Turning circle truck",
              T("Wendekreis Lkw", "Turning circle truck", "Círculo de giro camión", "Cerchio di sterzata autocarro", "Cercle de braquage camion"),
              21000, 13000, "Lkw (dreiachsiger Solo-Lkw um 10 m, z. B. Müllfahrzeug: Wendekreis 21 m)",
              "Begründung: dreiachsige Solo-Lkw um 10 m (Müllfahrzeug, das Bemessungsfahrzeug der Wendeanlagen in Wohnstraßen)\n"
              "wenden in etwa 21 m; innen 2 x (√(10,5² − 5,3²) − 2,55) = 13,0 m mit Radstand bis Mitte Doppelachse 5,3 m und\n"
              "2,55 m Breite.  Beides liegt im Kreisring der EU-Richtlinie 96/53 (Wendekreis sehr groß)."),
    "bus": ("turning_circle_bus", "Turning circle bus",
            T("Wendekreis Bus", "Turning circle bus", "Círculo de giro autobús", "Cerchio di sterzata autobus", "Cercle de braquage bus"),
            22000, 13300, "Bus (zweiachsiger Linienbus 12 m: Wendekreis 22 m)",
            "Begründung: zweiachsige Linien- und Reisebusse von 12 m wenden in etwa 22 m (Wand zu Wand, mit dem vorderen Überhang);\n"
            "innen 2 x (√(11² − 6,0²) − 2,55) = 13,3 m mit Radstand 6,0 m und 2,55 m Breite.  Beides liegt im Kreisring der\n"
            "EU-Richtlinie 96/53 (Wendekreis sehr groß)."),
    "very_large": ("turning_circle_very_large", "Turning circle very large",
                   T("Wendekreis sehr groß", "Turning circle very large", "Círculo de giro muy grande", "Cerchio di sterzata molto grande",
                     "Cercle de braquage très grand"),
                   25000, 10600, "Sattelzug, Lastzug, Gelenkbus (Kreisring der EU-Richtlinie 96/53: Wendekreis 25 m)",
                   "Begründung: der Kreisring, in dem nach EU-Richtlinie 96/53 (Anhang I, 1.5; § 32d StVZO) jedes Kraftfahrzeug\n"
                   "und jeder Zug wenden können muss: außen Radius 12,50 m, innen 5,30 m.  Sattelzüge (16,50 m), Lastzüge und\n"
                   "Gelenkbusse (18,75 m) nutzen ihn fast ganz; er ist die Grenze für alles, was ohne Ausnahmegenehmigung fährt."),
}


def turning_circle(kind):
    file, nu, names, outer, inner, what, *why = TURNING[kind]
    m = Real(file, nu, names,
             {"de": f"Wendekreis als Kreisring: außen der Wendekreis, innen der Kreis, den die Räder frei lassen; voreingestellt {what}. "
                    "Beide Durchmesser stehen in den Shape-Daten.",
              "en": "Turning circle as a ring: outside the turning circle, inside the circle the wheels leave free; both diameters "
                    "are in the shape data.",
              "es": "Círculo de giro como anillo: fuera el círculo de giro, dentro el círculo libre; ambos diámetros en los datos de forma.",
              "it": "Cerchio di sterzata come anello: fuori il cerchio di sterzata, dentro quello libero; entrambi i diametri nei dati della forma.",
              "fr": "Cercle de braquage en anneau : à l'extérieur le cercle de braquage, à l'intérieur le cercle libre ; les deux diamètres "
                    "sont dans les données de forme."},
             T("Wendekreis, Schleppkurve, Kurvenradius, Bemessungsfahrzeug, Wendeanlage, Wendehammer",
               "turning circle, swept path, turning radius, design vehicle, turning area",
               "círculo de giro, radio de giro, vehículo de diseño, zona de giro",
               "cerchio di sterzata, raggio di curvatura, veicolo di progetto, area di manovra",
               "cercle de braquage, rayon de braquage, véhicule type, aire de retournement"),
             f"Wendekreis (SH-176, Visio: Wendekreis …): Kreisring zwischen Prop.Diameter (außen, {n(outer / 1000)} m) und\n"
             f"Prop.InnerDiameter (innen, {n(inner / 1000)} m), durchscheinend (begründet: Bordsteine und Stellplätze darunter\n"
             f"bleiben sichtbar); Mittelkreuz und der Durchmesser als Text.  Voreinstellung: {what}." + "".join("\n" + w for w in why),
             outer, outer, size="Diameter", cap=0.02, paper=True)
    m.prop_rows.append({"name": "InnerDiameter", "label": T("Innendurchmesser", "Inner diameter", "Diámetro interior", "Diametro interno",
                                                            "Diamètre intérieur"),
                        "prompt": T("Durchmesser des Kreises, den die Räder frei lassen", "Diameter of the circle the wheels leave free",
                                    "Diámetro del círculo que las ruedas dejan libre", "Diametro del cerchio lasciato libero dalle ruote",
                                    "Diamètre du cercle laissé libre par les roues"),
                        "type": 2, "format": q("0.## u"), "format_us": q("0.# u"), "value": metres(inner)[0], "value_us": metres(inner)[1]})
    m.cells(FillForegndTrans="40%", FillBkgndTrans="40%")
    ri = "MIN(Prop.InnerDiameter,Width)*0.5"
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")], comment="außen")
    m.geom([ellipse("Width*0.5", "Height*0.5", ri, ri)], comment="innen (Loch)")
    a = paper(3)
    m.geom(seg(f"Width*0.5-{a[0]}", "Height*0.5", f"Width*0.5+{a[0]}", "Height*0.5")
           + seg("Width*0.5", f"Height*0.5-{a[0]}", "Width*0.5", f"Height*0.5+{a[0]}"), nofill=True, comment="Mittelkreuz")
    return m

# sym_heat2.py -- (JD38) the masters of "Geräte – Wärmeübertrager" (stencils/pid_heat, SH-087), second
# part (drawing wave): kettle reboiler, condensers and air coolers, finned tube and double pipe
# exchangers, boiler, burner and fired heater, evaporators, refrigeration unit, oil separator, exhaust
# hood, tube cleaning and the autoclave (a copy of Geräte – Behälter), after ISO 10628-2, drawn anew.

import copy
import math

from make_pid import T, Sym, Choice, line, body, ink, path, rect, circle, dashed, zigzag
from sym_heat import CAT
from sym_vessels import dished, sides
import sym_vessels2

SYMBOLS = []


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def coil(x0, x1, y, count, amp, lead=4, show=None):
    """a coil from (x0, y) to (x1, y): straight `lead` mm at both ends, a zigzag between"""
    return [line((x0, y), (x0 + lead, y), show=show), zigzag(x0 + lead, x1 - lead, y, count, amp, show=show),
            line((x1 - lead, y), (x1, y), show=show)]


def flame(cx, y0, h, w, up=True, show=None):
    """a flame (solid, part Ink): a drop with its round base at (cx, y0) and its tip `h` away, `w`
    wide, with a smaller drop cut out of it (the even-odd rule of one section); pointing up, or to the
    right (up=False, then cx/y0 is the base on the left)"""
    d = (0.0, 1.0) if up else (1.0, 0.0)

    def P(u, v):
        return (round(cx + d[0] * u - d[1] * v, 4), round(y0 + d[1] * u + d[0] * v, 4))

    def drop(u0, hh, rr):
        tip = P(u0 + hh, 0)
        ln = math.hypot(hh - rr, rr)
        k = 0.24 * rr
        mu = (2 * u0 + hh + rr) / 2 + k * rr / ln
        mv = rr / 2 + k * (hh - rr) / ln
        return [("M",) + tip, ("A",) + P(u0 + rr, rr) + P(mu, mv), ("A",) + P(u0 + rr, -rr) + P(u0, 0),
                ("A",) + tip + P(mu, -mv)]

    return path(drop(0, h, w / 2) + drop(0.2 * h, 0.45 * h, 0.2 * w), kind="ink", show=show)


def fan(cx, cy, r, kind="body", show=None):
    """the fan of ISO 10628-2 as in Pumpen und Verdichter: a circle with two blades meeting in its
    middle"""
    a, b = 0.4 * r, 0.6 * r
    return [circle(cx, cy, r, kind=kind, show=show),
            ink((cx, cy), (cx - a, cy + b), (cx + a, cy + b), show=show),
            ink((cx, cy), (cx - a, cy - b), (cx + a, cy - b), show=show)]


# ---------------------------------------------------------------- kettle reboiler
add(Sym(
    "Kettle reboiler", "kettle_reboiler", 50, 30,
    T("Kesselverdampfer", "Kettle reboiler", "Rehervidor de caldera", "Ribollitore a kettle", "Rebouilleur à kettle"),
    T("Kesselverdampfer (Kettle-Reboiler) nach ISO 10628: U-Rohrbündel im erweiterten Mantel mit Wehr; Heizmittel links, Zulauf unten, Dampf oben, Sumpf hinter dem Wehr.",
      "Kettle reboiler to ISO 10628: U-tube bundle in an enlarged shell with a weir; heating medium left, feed at the bottom, vapour at the top, liquid behind the weir.",
      "Rehervidor de caldera (kettle) según ISO 10628: haz de tubos en U en una carcasa ampliada con vertedero; fluido calefactor a la izquierda, alimentación abajo, vapor arriba, líquido tras el vertedero.",
      "Ribollitore a kettle secondo ISO 10628: fascio a U in un mantello allargato con stramazzo; fluido riscaldante a sinistra, alimentazione in basso, vapore in alto, liquido dietro lo stramazzo.",
      "Rebouilleur à kettle selon l'ISO 10628 : faisceau en U dans une calandre élargie avec déversoir ; fluide chauffant à gauche, alimentation en bas, vapeur en haut, liquide derrière le déversoir."),
    T("Kesselverdampfer, Kettle-Reboiler, Kessel-WA, Verdampfer, Aufkocher, U-Rohr, ISO 10628",
      "kettle reboiler, kettle, reboiler, evaporator, U-tube, ISO 10628",
      "rehervidor, rehervidor de caldera, kettle, evaporador, tubos en U, ISO 10628",
      "ribollitore, ribollitore a kettle, evaporatore, tubi a U, ISO 10628",
      "rebouilleur, rebouilleur à kettle, évaporateur, tubes en U, ISO 10628"),
    [(0, 5, "L"), (0, 15, "L"), (20, 0, "D"), (30, 30, "U"), (45, 0, "D")],
    [rect(0, 2.5, 5, 17.5),
     path([("M", 5, 2.5), ("L", 45, 2.5), ("E", 45, 27.5, 50, 15, 0.4), ("L", 15, 27.5), ("L", 10, 17.5), ("L", 5, 17.5)], kind="body"),
     line((0, 10), (5, 10)),
     line((5, 5), (30, 5)), line((5, 15), (30, 15)), path([("M", 30, 15), ("A", 30, 5, 35, 10)]),
     line((40, 2.5), (40, 17.5)),
     line((30, 27.5), (30, 30)), line((20, 2.5), (20, 0)), line((45, 2.5), (45, 0))],
    text=(56, 33),
    comment="Kesselverdampfer (ISO 10628-2, Deutung): Vorkammer 5 x 15 mm mit Trennblech, Mantel unten bündig und\n"
            "über einen Kegel auf 25 mm erweitert, U-Rohrbündel, Wehr vor dem Sumpfstutzen.  Kasten 50 x 30 mm.\n"
            "Visio: Kessel-WA.",
))

# ---------------------------------------------------------------- condenser
add(Sym(
    "Condenser", "condenser", 40, 30,
    T("Kondensator", "Condenser", "Condensador", "Condensatore", "Condenseur"),
    T("Kondensator nach ISO 10628: liegender Mantel mit Kühlrohr und Kondensatsammler; Dampf oben, Kühlwasser an den Enden, Kondensat unten.",
      "Condenser to ISO 10628: horizontal shell with cooling tubes and a hotwell; vapour at the top, cooling water at the ends, condensate at the bottom.",
      "Condensador según ISO 10628: carcasa horizontal con tubos de refrigeración y colector de condensado; vapor arriba, agua de refrigeración en los extremos, condensado abajo.",
      "Condensatore secondo ISO 10628: mantello orizzontale con tubi di raffreddamento e pozzo caldo; vapore in alto, acqua di raffreddamento alle estremità, condensa in basso.",
      "Condenseur selon l'ISO 10628 : calandre horizontale avec tubes de refroidissement et puits de condensat ; vapeur en haut, eau de refroidissement aux extrémités, condensat en bas."),
    T("Kondensator, Verflüssiger, Oberflächenkondensator, Kondensat, Kühlwasser, ISO 10628",
      "condenser, surface condenser, hotwell, condensate, cooling water, ISO 10628",
      "condensador, condensador de superficie, condensado, agua de refrigeración, ISO 10628",
      "condensatore, condensatore a superficie, condensa, acqua di raffreddamento, ISO 10628",
      "condenseur, condenseur à surface, condensat, eau de refroidissement, ISO 10628"),
    [(0, 15, "L"), (40, 15, "R"), (20, 30, "U"), (20, 0, "D")],
    [path([("M", 5, 5), ("L", 35, 5), ("E", 35, 25, 40, 15, 0.5), ("L", 5, 25), ("E", 5, 5, 0, 15, 0.5)], kind="body"),
     rect(15, 0, 25, 5),
     coil(0, 40, 15, 4, 4, lead=6), line((20, 25), (20, 30))],
    text=(46, 33),
    comment="Kondensator (ISO 10628-2, Deutung): liegender Mantel 40 x 20 mm mit gewölbten Böden, das Kühlrohr als\n"
            "Zickzack von Ende zu Ende, darunter der Kondensatsammler 10 x 5 mm.  Kasten 40 x 30 mm.  Visio:\n"
            "Kondensator.",
))

# ---------------------------------------------------------------- air cooler
FAN = Choice(
    "Fan", T("Ventilator", "Fan", "Ventilador", "Ventilatore", "Ventilateur"),
    T("Ventilator unter dem Bündel (drückend) oder darüber (saugend)", "Fan below the bundle (forced draft) or above it (induced draft)",
      "Ventilador bajo el haz (tiro forzado) o encima (tiro inducido)", "Ventilatore sotto il fascio (tiraggio forzato) o sopra (tiraggio indotto)",
      "Ventilateur sous le faisceau (tirage forcé) ou au-dessus (tirage induit)"),
    [T("Unten (drückend)", "Below (forced draft)", "Abajo (tiro forzado)", "Sotto (tiraggio forzato)", "Dessous (tirage forcé)"),
     T("Oben (saugend)", "Above (induced draft)", "Arriba (tiro inducido)", "Sopra (tiraggio indotto)", "Dessus (tirage induit)")],
    0,
)
add(Sym(
    "Air cooler", "air_cooler", 40, 30,
    T("Luftkühler", "Air cooler", "Aerorrefrigerante", "Refrigerante ad aria", "Aéroréfrigérant"),
    T("Luftkühler (luftgekühlter Wärmeübertrager, Luftkondensator) nach ISO 10628: Rohrbündel mit Ventilator; Produkt links und rechts.",
      "Air cooler (air-cooled heat exchanger, air-cooled condenser) to ISO 10628: tube bundle with a fan; product left and right.",
      "Aerorrefrigerante (intercambiador enfriado por aire, condensador de aire) según ISO 10628: haz de tubos con ventilador; producto a izquierda y derecha.",
      "Refrigerante ad aria (scambiatore raffreddato ad aria, condensatore ad aria) secondo ISO 10628: fascio tubiero con ventilatore; prodotto a sinistra e a destra.",
      "Aéroréfrigérant (échangeur refroidi par air, aérocondenseur) selon l'ISO 10628 : faisceau de tubes avec ventilateur ; produit à gauche et à droite."),
    T("Luftkühler, Luftkondensator, Kondensator luftgekühlt, Rückkühler, Ventilator, ISO 10628",
      "air cooler, air-cooled condenser, air-cooled heat exchanger, fin fan, fan, ISO 10628",
      "aerorrefrigerante, condensador de aire, intercambiador de aire, ventilador, ISO 10628",
      "refrigerante ad aria, condensatore ad aria, air cooler, ventilatore, ISO 10628",
      "aéroréfrigérant, aérocondenseur, échangeur à air, ventilateur, ISO 10628"),
    [(0, 15, "L"), (40, 15, "R")],
    [rect(0, 10, 40, 20), coil(0, 40, 15, 6, 3),
     fan(20, 5, 5, show="User.Fan=0"), fan(20, 25, 5, show="User.Fan=1")],
    text=(46, 33), choices=[FAN],
    comment="Luftkühler (ISO 10628-2, Deutung): Rohrbündel 40 x 10 mm mit dem Rohr als Zickzack, der Ventilator\n"
            "(Kreis Ø 10 mm mit zwei Flügeln wie in Pumpen und Verdichter) darunter oder darüber.  Kasten 40 x 30 mm.\n"
            "Visio: Luftkühler, Kondensator (luftgekühlt).",
))

# ---------------------------------------------------------------- finned tube
add(Sym(
    "Finned tube heat exchanger", "finned_tube_exchanger", 40, 20,
    T("Rippenrohr-Wärmeübertrager", "Finned tube heat exchanger", "Intercambiador de tubos aleteados", "Scambiatore a tubi alettati",
      "Échangeur à tubes à ailettes"),
    T("Rippenrohr-Wärmeübertrager nach ISO 10628: ein Rippenrohr quer durch den Gas- oder Luftkanal; Rohr links und rechts, Gas unten und oben.",
      "Finned tube heat exchanger to ISO 10628: a finned tube across the gas or air duct; tube left and right, gas at the bottom and top.",
      "Intercambiador de tubos aleteados según ISO 10628: un tubo aleteado a través del conducto de gas o aire; tubo a izquierda y derecha, gas abajo y arriba.",
      "Scambiatore a tubi alettati secondo ISO 10628: un tubo alettato attraverso il condotto del gas o dell'aria; tubo a sinistra e a destra, gas in basso e in alto.",
      "Échangeur à tubes à ailettes selon l'ISO 10628 : un tube à ailettes à travers la gaine de gaz ou d'air ; tube à gauche et à droite, gaz en bas et en haut."),
    T("Rippenrohr, Rippenrohr-WA, Lamellen, Lufterhitzer, Economiser, ISO 10628",
      "finned tube, fin tube exchanger, fins, air heater, economiser, ISO 10628",
      "tubo aleteado, aletas, calentador de aire, economizador, ISO 10628",
      "tubo alettato, alette, riscaldatore d'aria, economizzatore, ISO 10628",
      "tube à ailettes, ailettes, réchauffeur d'air, économiseur, ISO 10628"),
    [(0, 10, "L"), (40, 10, "R"), (20, 0, "D"), (20, 20, "U")],
    [rect(5, 0, 35, 20), line((0, 10), (40, 10)), [line((x, 7), (x, 13)) for x in range(8, 33, 2)]],
    text=(46, 23),
    comment="Rippenrohr-Wärmeübertrager (ISO 10628-2, Deutung): Kanal 30 x 20 mm, das Rohr quer hindurch mit 13 Rippen\n"
            "(Striche 6 mm).  Visio: Rippenrohr-WA.",
))

# ---------------------------------------------------------------- double pipe
add(Sym(
    "Double pipe heat exchanger", "double_pipe_exchanger", 40, 20,
    T("Doppelrohr-Wärmeübertrager", "Double pipe heat exchanger", "Intercambiador de doble tubo", "Scambiatore a doppio tubo",
      "Échangeur double tube"),
    T("Doppelrohr-Wärmeübertrager nach ISO 10628: das Innenrohr im Mantelrohr; Innenrohr links und rechts, Mantelrohr oben und unten.",
      "Double pipe heat exchanger to ISO 10628: the inner pipe inside the outer pipe; inner pipe left and right, outer pipe top and bottom.",
      "Intercambiador de doble tubo según ISO 10628: el tubo interior dentro del tubo exterior; tubo interior a izquierda y derecha, exterior arriba y abajo.",
      "Scambiatore a doppio tubo secondo ISO 10628: il tubo interno nel tubo esterno; tubo interno a sinistra e a destra, esterno in alto e in basso.",
      "Échangeur double tube selon l'ISO 10628 : le tube intérieur dans le tube extérieur ; tube intérieur à gauche et à droite, extérieur en haut et en bas."),
    T("Doppelrohr, Doppelrohr-WA, Rohr-in-Rohr, Haarnadel, Mantelrohr, ISO 10628",
      "double pipe, double pipe exchanger, pipe in pipe, hairpin, jacketed pipe, ISO 10628",
      "doble tubo, tubo en tubo, horquilla, intercambiador, ISO 10628",
      "doppio tubo, tubo in tubo, forcina, scambiatore, ISO 10628",
      "double tube, tube dans tube, épingle, échangeur, ISO 10628"),
    [(0, 10, "L"), (40, 10, "R"), (10, 20, "U"), (30, 0, "D")],
    [rect(5, 5, 35, 15), rect(0, 8, 5, 12), rect(35, 8, 40, 12),
     line((5, 8), (35, 8)), line((5, 12), (35, 12)), line((10, 15), (10, 20)), line((30, 5), (30, 0))],
    text="top",
    comment="Doppelrohr-Wärmeübertrager (ISO 10628-2, Deutung): Mantelrohr 30 x 10 mm, das Innenrohr 4 mm hindurch und\n"
            "an beiden Enden heraus; Stutzen des Mantelrohrs oben links und unten rechts wie beim Rohrbündel.\n"
            "Visio: Doppelrohr-WA.",
))

# ---------------------------------------------------------------- boiler
add(Sym(
    "Boiler", "boiler", 30, 40,
    T("Kessel", "Boiler", "Caldera", "Caldaia", "Chaudière"),
    T("Dampfkessel nach ISO 10628: Feuerraum mit Brenner und Rohren, darüber die Dampftrommel; Speisewasser links, Brennstoff unten, Abgas rechts, Dampf oben.",
      "Steam boiler to ISO 10628: furnace with burner and tubes, the steam drum above; feed water left, fuel at the bottom, flue gas right, steam at the top.",
      "Caldera de vapor según ISO 10628: hogar con quemador y tubos, encima el calderín; agua de alimentación a la izquierda, combustible abajo, humos a la derecha, vapor arriba.",
      "Caldaia a vapore secondo ISO 10628: focolare con bruciatore e tubi, sopra il corpo cilindrico; acqua di alimento a sinistra, combustibile in basso, fumi a destra, vapore in alto.",
      "Chaudière à vapeur selon l'ISO 10628 : foyer avec brûleur et tubes, le ballon au-dessus ; eau d'alimentation à gauche, combustible en bas, fumées à droite, vapeur en haut."),
    T("Kessel, Dampfkessel, Boiler, Dampferzeuger, Dampftrommel, Wasserrohrkessel, ISO 10628",
      "boiler, steam boiler, steam generator, steam drum, water-tube boiler, ISO 10628",
      "caldera, caldera de vapor, generador de vapor, calderín, ISO 10628",
      "caldaia, caldaia a vapore, generatore di vapore, corpo cilindrico, ISO 10628",
      "chaudière, chaudière à vapeur, générateur de vapeur, ballon, ISO 10628"),
    [(0, 35, "L"), (15, 0, "D"), (30, 15, "R"), (15, 40, "U")],
    [rect(0, 0, 30, 26),
     path([("M", 9, 30), ("L", 21, 30), ("A", 21, 38, 25, 34), ("L", 9, 38), ("A", 9, 30, 5, 34)], kind="body"),
     line((10, 30), (10, 12), (20, 12), (20, 30)),
     line((0, 35), (round(9 - math.sqrt(15), 4), 35)), line((15, 38), (15, 40)), line((15, 0), (15, 2)),
     flame(15, 2, 8, 6)],
    text=(36, 43),
    comment="Kessel (ISO 10628-2, Deutung): Feuerraum 30 x 26 mm mit der Flamme (Teil Ink) und zwei Rohren hinauf zur\n"
            "Dampftrommel 20 x 8 mm.  Visio: Boiler.",
))

# ---------------------------------------------------------------- burner
add(Sym(
    "Burner", "burner", 20, 10,
    T("Brenner", "Burner", "Quemador", "Bruciatore", "Brûleur"),
    T("Brenner nach ISO 10628: die Brennerdüse mit der Flamme; Brennstoff links, Luft unten.",
      "Burner to ISO 10628: the burner nozzle with the flame; fuel left, air at the bottom.",
      "Quemador según ISO 10628: la boquilla del quemador con la llama; combustible a la izquierda, aire abajo.",
      "Bruciatore secondo ISO 10628: l'ugello del bruciatore con la fiamma; combustibile a sinistra, aria in basso.",
      "Brûleur selon l'ISO 10628 : la buse du brûleur avec la flamme ; combustible à gauche, air en bas."),
    T("Brenner, Ölbrenner, Gasbrenner, Flamme, Feuerung, ISO 10628",
      "burner, oil burner, gas burner, flame, firing, ISO 10628",
      "quemador, quemador de gasóleo, quemador de gas, llama, ISO 10628",
      "bruciatore, bruciatore a gasolio, bruciatore a gas, fiamma, ISO 10628",
      "brûleur, brûleur à fioul, brûleur à gaz, flamme, ISO 10628"),
    [(0, 5, "L"), (5, 0, "D")],
    [body((0, 3.5), (6, 3.5), (9, 1.5), (9, 8.5), (6, 6.5), (0, 6.5)), line((5, 3.5), (5, 0)), flame(10, 5, 10, 6, up=False)],
    text="top",
    comment="Brenner (ISO 10628-2, Deutung): Düse 9 x 7 mm, die Flamme 10 mm voll (Teil Ink) nach rechts; Luft von\n"
            "unten.  Visio: Ölbrenner.",
))

# ---------------------------------------------------------------- fired heater
add(Sym(
    "Fired heater", "fired_heater", 30, 40,
    T("Röhrenofen", "Fired heater", "Horno de proceso", "Forno di processo", "Four tubulaire"),
    T("Röhrenofen nach ISO 10628: Strahlungsraum mit Rohrschlange und Brennern, darüber Konvektionsteil und Kamin; Produkt links und rechts, Brennstoff unten.",
      "Fired heater to ISO 10628: radiant section with the coil and burners, convection section and stack above; product left and right, fuel at the bottom.",
      "Horno de proceso según ISO 10628: zona de radiación con serpentín y quemadores, encima convección y chimenea; producto a izquierda y derecha, combustible abajo.",
      "Forno di processo secondo ISO 10628: zona radiante con serpentino e bruciatori, sopra convezione e camino; prodotto a sinistra e a destra, combustibile in basso.",
      "Four tubulaire selon l'ISO 10628 : zone de radiation avec serpentin et brûleurs, convection et cheminée au-dessus ; produit à gauche et à droite, combustible en bas."),
    T("Röhrenofen, Befeuerter Heizer, Ofen, Prozessofen, Erhitzer, Kamin, ISO 10628",
      "fired heater, furnace, process heater, tube furnace, stack, ISO 10628",
      "horno de proceso, horno tubular, calentador a fuego, chimenea, ISO 10628",
      "forno di processo, forno tubolare, riscaldatore a fiamma, camino, ISO 10628",
      "four tubulaire, four de procédé, réchauffeur, cheminée, ISO 10628"),
    [(0, 15, "L"), (30, 15, "R"), (15, 0, "D"), (15, 40, "U")],
    [rect(0, 0, 30, 25), body((0, 25), (30, 25), (20, 32), (10, 32)), rect(12.5, 32, 17.5, 40),
     coil(0, 30, 15, 4, 4), flame(9, 1, 7, 4), flame(21, 1, 7, 4)],
    text=(36, 43),
    comment="Röhrenofen (ISO 10628-2, Deutung): Strahlungsraum 30 x 25 mm mit der Rohrschlange und zwei Brennerflammen\n"
            "(Teil Ink), Konvektionsteil als Trapez, Kamin 5 mm breit.  Visio: Befeuerter Heizer.",
))

# ---------------------------------------------------------------- automatic tube cleaning
cleaner = add(Sym(
    "Automatic tube cleaning", "tube_cleaning", 20, 20,
    T("Rohrreinigungsanlage", "Automatic tube cleaning", "Limpieza automática de tubos", "Pulizia automatica dei tubi",
      "Nettoyage automatique des tubes"),
    T("Automatische Rohrreinigung (Kugelumlauf) nach ISO 10628: Kugelfangsieb in der Kühlwasserleitung, die Kugeln zurück unten; setzt sich in die Leitung.",
      "Automatic tube cleaning (ball circulation) to ISO 10628: ball strainer in the cooling water line, the balls back at the bottom; sits in the pipe.",
      "Limpieza automática de tubos (circulación de bolas) según ISO 10628: filtro de bolas en la línea de agua de refrigeración, retorno de bolas abajo; se inserta en la tubería.",
      "Pulizia automatica dei tubi (circolazione di sfere) secondo ISO 10628: filtro raccogli-sfere nella linea dell'acqua di raffreddamento, ritorno delle sfere in basso; si inserisce nella tubazione.",
      "Nettoyage automatique des tubes (circulation de billes) selon l'ISO 10628 : filtre à billes dans la conduite d'eau de refroidissement, retour des billes en bas ; s'insère dans la tuyauterie."),
    T("Rohrreinigung, Kugelumlauf, Kugelfangsieb, Taprogge, Reinigungskugeln, ISO 10628",
      "tube cleaning, ball cleaning system, ball strainer, sponge balls, ISO 10628",
      "limpieza de tubos, bolas de limpieza, filtro de bolas, ISO 10628",
      "pulizia dei tubi, sfere di pulizia, filtro raccogli-sfere, ISO 10628",
      "nettoyage des tubes, billes de nettoyage, filtre à billes, ISO 10628"),
    [(0, 10, "L"), (20, 10, "R"), (10, 0, "D")],
    [rect(0, 5, 20, 15), dashed((2, 14.5), (10, 5.5), 1.2, 0.8), dashed((18, 14.5), (10, 5.5), 1.2, 0.8),
     circle(10, 8.8, 1, kind="line"), circle(8, 12.2, 1, kind="line"), circle(12, 12.2, 1, kind="line"), line((10, 5), (10, 0))],
    text="top",
    comment="Automatische Rohrreinigung (ISO 10628-2, Deutung): Gehäuse 20 x 10 mm in der Leitung mit dem V-förmigen\n"
            "Kugelfangsieb (gestrichelt) und drei Kugeln; der Kugelaustritt unten.  Setzt sich in die Leitung (Eintritt\n"
            "links, Austritt rechts).  Visio: Autom. Rohrbeschickung/-reinigung.",
))
cleaner.kind = "inline"


# ---------------------------------------------------------------- refrigeration unit
def snowflake(cx, cy, r):
    out = []
    for deg in (90, 30, 150):
        a = math.radians(deg)
        dx, dy = r * math.cos(a), r * math.sin(a)
        out.append(line((round(cx - dx, 4), round(cy - dy, 4)), (round(cx + dx, 4), round(cy + dy, 4))))
    for deg in range(30, 390, 60):
        a = math.radians(deg)
        mx, my = cx + 0.6 * r * math.cos(a), cy + 0.6 * r * math.sin(a)
        for side in (-1, 1):
            b = a + side * math.radians(40)
            out.append(line((round(mx, 4), round(my, 4)), (round(mx + 0.35 * r * math.cos(b), 4), round(my + 0.35 * r * math.sin(b), 4))))
    return out


add(Sym(
    "Refrigeration unit", "refrigeration_unit", 20, 20,
    T("Kühlaggregat", "Refrigeration unit", "Unidad de refrigeración", "Gruppo frigorifero", "Groupe frigorifique"),
    T("Kühlaggregat (Kältemaschine) nach ISO 10628: ein Gehäuse mit dem Kältezeichen; Kaltwasser links, Rückkühlung rechts.",
      "Refrigeration unit (chiller) to ISO 10628: a housing with the cold sign; chilled water left, heat rejection right.",
      "Unidad de refrigeración (enfriadora) según ISO 10628: una carcasa con el signo de frío; agua fría a la izquierda, disipación a la derecha.",
      "Gruppo frigorifero (refrigeratore) secondo ISO 10628: un involucro con il segno del freddo; acqua refrigerata a sinistra, smaltimento a destra.",
      "Groupe frigorifique (refroidisseur) selon l'ISO 10628 : un boîtier avec le signe du froid ; eau glacée à gauche, rejet de chaleur à droite."),
    T("Kühlaggregat, Kältemaschine, Kälteanlage, Kühlschränke, Kaltwasser, Chiller, ISO 10628",
      "refrigeration unit, chiller, refrigerating machine, cooling unit, chilled water, ISO 10628",
      "unidad de refrigeración, enfriadora, máquina frigorífica, agua fría, ISO 10628",
      "gruppo frigorifero, refrigeratore, macchina frigorifera, acqua refrigerata, ISO 10628",
      "groupe frigorifique, refroidisseur, machine frigorifique, eau glacée, ISO 10628"),
    [(0, 5, "L"), (0, 15, "L"), (20, 5, "R"), (20, 15, "R")],
    [rect(0, 0, 20, 20), snowflake(10, 10, 7)],
    text=(26, 23),
    comment="Kühlaggregat (Deutung, eigene Darstellung): Gehäuse 20 x 20 mm mit einem Eiskristall (drei Linien, je zwei\n"
            "Zweige an den Enden); je zwei Stutzen links und rechts.  Visio: Kühlschränke (Fehlübersetzung).",
))

# ---------------------------------------------------------------- evaporator
add(Sym(
    "Evaporator", "evaporator", 20, 40,
    T("Verdampfer", "Evaporator", "Evaporador", "Evaporatore", "Évaporateur"),
    T("Verdampfer nach ISO 10628: stehender Behälter mit dem Heizrohrbündel zwischen zwei Rohrböden; Brüden oben, Konzentrat unten, Heizmittel an den Seiten.",
      "Evaporator to ISO 10628: standing vessel with the heating tube bundle between two tube sheets; vapour at the top, concentrate at the bottom, heating medium on the sides.",
      "Evaporador según ISO 10628: recipiente vertical con el haz calefactor entre dos placas tubulares; vapor arriba, concentrado abajo, fluido calefactor a los lados.",
      "Evaporatore secondo ISO 10628: recipiente verticale con il fascio riscaldante tra due piastre tubiere; vapore in alto, concentrato in basso, fluido riscaldante ai lati.",
      "Évaporateur selon l'ISO 10628 : réservoir vertical avec le faisceau chauffant entre deux plaques tubulaires ; buées en haut, concentré en bas, fluide chauffant sur les côtés."),
    T("Verdampfer, Eindampfer, Umlaufverdampfer, Robert-Verdampfer, Heizrohrbündel, Brüden, ISO 10628",
      "evaporator, calandria, natural circulation evaporator, short tube evaporator, vapour, ISO 10628",
      "evaporador, calandria, evaporador de circulación natural, concentrador, ISO 10628",
      "evaporatore, calandria, evaporatore a circolazione naturale, concentratore, ISO 10628",
      "évaporateur, calandre, évaporateur à circulation naturelle, concentrateur, ISO 10628"),
    sides(20, 40),
    [dished(20, 40, 5), line((0, 8), (20, 8)), line((0, 22), (20, 22)), [line((x, 8), (x, 22)) for x in (5, 10, 15)]],
    text=(10, 30),
    comment="Verdampfer (ISO 10628-2, Deutung): stehender Behälter 20 x 40 mm mit gewölbten Böden, darin das\n"
            "Heizrohrbündel (drei Rohre zwischen Rohrböden bei 8 und 22 mm); die Beschriftung im Brüdenraum.\n"
            "Visio: Verdampfer.",
))

# ---------------------------------------------------------------- vaporizer (water or air heated)
HEAT = Choice(
    "Heating", T("Beheizung", "Heating", "Calentamiento", "Riscaldamento", "Chauffage"),
    T("Im Wasserbad oder mit der Umgebungsluft beheizt", "Heated in a water bath or by the ambient air",
      "Calentado en baño de agua o por el aire ambiente", "Riscaldato a bagno d'acqua o dall'aria ambiente",
      "Chauffé au bain d'eau ou par l'air ambiant"),
    [T("Wasser", "Water", "Agua", "Acqua", "Eau"),
     T("Luft", "Air", "Aire", "Aria", "Air")],
    0,
)
add(Sym(
    "Vaporizer", "vaporizer", 30, 30,
    T("Verdampfer, Wasser/Luft", "Vaporizer, water/air", "Vaporizador, agua/aire", "Vaporizzatore, acqua/aria", "Vaporiseur, eau/air"),
    T("Verdampfer für verflüssigte Gase nach ISO 10628: Rohrschlange im Wasserbad oder berippte Rohre in der Umgebungsluft (Kontextmenü); Flüssigkeit links, Gas rechts.",
      "Vaporizer for liquefied gases to ISO 10628: coil in a water bath or finned tubes in the ambient air (context menu); liquid left, gas right.",
      "Vaporizador de gases licuados según ISO 10628: serpentín en baño de agua o tubos aleteados al aire ambiente (menú contextual); líquido a la izquierda, gas a la derecha.",
      "Vaporizzatore per gas liquefatti secondo ISO 10628: serpentino a bagno d'acqua o tubi alettati all'aria ambiente (menu contestuale); liquido a sinistra, gas a destra.",
      "Vaporiseur de gaz liquéfiés selon l'ISO 10628 : serpentin au bain d'eau ou tubes à ailettes à l'air ambiant (menu contextuel) ; liquide à gauche, gaz à droite."),
    T("Verdampfer, Wasserbadverdampfer, Luftverdampfer, Verdampfer Wasser, Verdampfer Luft, Flüssiggas, ISO 10628",
      "vaporizer, water bath vaporizer, ambient air vaporizer, LNG, liquefied gas, ISO 10628",
      "vaporizador, vaporizador de baño de agua, vaporizador atmosférico, GNL, ISO 10628",
      "vaporizzatore, vaporizzatore a bagno d'acqua, vaporizzatore atmosferico, GNL, ISO 10628",
      "vaporiseur, vaporiseur à bain d'eau, vaporiseur atmosphérique, GNL, ISO 10628"),
    [(0, 10, "L"), (30, 10, "R")],
    [rect(0, 0, 30, 30, show="User.Heating=0"),
     line((0, 24), (30, 24), show="User.Heating=0"), line((20, 27.5), (24, 27.5), (22, 24), (20, 27.5), show="User.Heating=0"),
     coil(0, 30, 10, 4, 4, show="User.Heating=0"),
     line((0, 10), (10, 10), (10, 27), (20, 27), (20, 10), (30, 10), show="User.Heating=1"),
     [line((x - 3, y), (x + 3, y), show="User.Heating=1") for x in (10, 20) for y in range(13, 26, 3)]],
    text=(36, 33), choices=[HEAT],
    comment="Verdampfer für verflüssigte Gase (Deutung): Wasserbad 30 x 30 mm mit Wasserspiegel und Rohrschlange, oder\n"
            "ein Rohr in U-Form mit Rippen (Striche 6 mm) in der Umgebungsluft.  Visio: Verdampfer, Wasser;\n"
            "Verdampfer, Luft.",
))

# ---------------------------------------------------------------- oil separator
add(Sym(
    "Oil separator", "oil_separator", 20, 30,
    T("Ölabscheider", "Oil separator", "Separador de aceite", "Separatore d'olio", "Séparateur d'huile"),
    T("Ölabscheider nach ISO 10628: Behälter mit Tauchrohr und Abscheidepaket; Eintritt links, Gas oben, Öl unten.",
      "Oil separator to ISO 10628: vessel with a dip pipe and a separating pack; inlet left, gas at the top, oil at the bottom.",
      "Separador de aceite según ISO 10628: recipiente con tubo buzo y paquete separador; entrada a la izquierda, gas arriba, aceite abajo.",
      "Separatore d'olio secondo ISO 10628: recipiente con tubo pescante e pacco separatore; ingresso a sinistra, gas in alto, olio in basso.",
      "Séparateur d'huile selon l'ISO 10628 : réservoir avec tube plongeur et matelas séparateur ; entrée à gauche, gaz en haut, huile en bas."),
    T("Ölabscheider, Abscheider, Kältemittel, Ölrückführung, Tropfenabscheider, ISO 10628",
      "oil separator, separator, refrigerant, oil return, demister, ISO 10628",
      "separador de aceite, separador, refrigerante, retorno de aceite, ISO 10628",
      "separatore d'olio, separatore, refrigerante, ritorno dell'olio, ISO 10628",
      "séparateur d'huile, séparateur, frigorigène, retour d'huile, ISO 10628"),
    [(0, 15, "L"), (10, 30, "U"), (10, 0, "D"), (20, 10, "R")],
    [dished(20, 30, 5), line((0, 15), (10, 15), (10, 9)),
     line((0, 18), (20, 18)), line((0, 23), (20, 23)), line((0, 18), (20, 23)), line((0, 23), (20, 18)),
     line((0, 6), (20, 6)), line((13.5, 8.5), (16.5, 8.5), (15, 6), (13.5, 8.5))],
    text=(27, 33),
    comment="Ölabscheider (ISO 10628-2, Deutung): stehender Behälter 20 x 30 mm, Eintritt über ein Tauchrohr, darüber\n"
            "das Abscheidepaket (Kreuz wie Füllkörper), unten der Ölspiegel mit Dreieck.  Visio: Ölabscheider.",
))

# ---------------------------------------------------------------- exhaust hood
add(Sym(
    "Exhaust hood", "exhaust_hood", 30, 20,
    T("Abzugshaube", "Exhaust hood", "Campana extractora", "Cappa aspirante", "Hotte d'aspiration"),
    T("Abzugshaube nach ISO 10628: Haube über der Quelle mit Abluftstutzen oben.",
      "Exhaust hood to ISO 10628: hood over the source with the exhaust nozzle at the top.",
      "Campana extractora según ISO 10628: campana sobre la fuente con la salida de aire arriba.",
      "Cappa aspirante secondo ISO 10628: cappa sopra la sorgente con l'uscita dell'aria in alto.",
      "Hotte d'aspiration selon l'ISO 10628 : hotte au-dessus de la source avec la sortie d'air en haut."),
    T("Abzugshaube, Abziehhaube, Absaughaube, Haube, Abluft, ISO 10628",
      "exhaust hood, extraction hood, fume hood, hood, exhaust air, ISO 10628",
      "campana extractora, campana de aspiración, campana, aire de escape, ISO 10628",
      "cappa aspirante, cappa di aspirazione, cappa, aria di scarico, ISO 10628",
      "hotte d'aspiration, hotte, captage, air extrait, ISO 10628"),
    [(15, 20, "U")],
    [body((0, 0), (30, 0), (30, 3), (20, 12), (20, 20), (10, 20), (10, 12), (0, 3))],
    text="right",
    comment="Abzugshaube (Deutung, eigene Darstellung): Haube 30 mm breit mit 3 mm Schürze, zum Abluftstutzen 10 mm\n"
            "verjüngt.  Visio: Abziehhaube.",
))

# ---------------------------------------------------------------- autoclave (copy of Geräte – Behälter)
add(copy.copy(sym_vessels2.AUTOCLAVE))

# sym_fluid_equipment2.py -- (JD41) the masters of "Fluidtechnik – Geräte" (stencils/fluid_equipment,
# SH-079) for make_mech.py, second part: compressor, semi-rotary actuator, drive, the other cylinders
# (through rod, telescopic, rodless), intensifiers, accumulator, air receiver, closed tank, the
# conditioning devices (water separator, dryer, lubricator, heat exchanger) and the measuring devices
# (thermometer, flow meter, tachometer, pressure switch, pulse counter), the shock absorber, after
# ISO 1219-1, drawn anew.
#
# Grid and rules as in the first part: boxes of multiples of 10 mm, ports on the 5 mm grid of the box
# edge.  Cylinders lie with the rod to the right, the ports at the bottom.  Devices that sit in a line
# (separator, dryer, lubricator, heat exchanger, flow meter, air receiver, intensifier) are kind
# "inline": point 1 inlet left, point 2 outlet right on the middle line.  Hollow energy triangles inside
# a body are outlines (no second fill: Visio fills one shape's figures by the even-odd rule), solid ones
# lie in the part Ink.

from make_pid import T, Sym, Choice, line, rect, circle, path
from fluid import (MEDIUM, flow, spring_zz, spring_v, dashed, adjustable, inline_pins, arrowhead, digits, energy_mark,
                   triangle_line, triangle_to)
from sym_fluid_equipment import diamond, box, CUSHION, MAGNET
from sym_fluid_valves import throttle

SYMBOLS = []


def add(s):
    SYMBOLS.append(s)
    return s


def yes_no(name, label, prompt, default=0):
    return Choice(name, label, prompt, None, default, label)


def cyl_extras(px, y0, y1, ports):
    """cushioning and magnetic piston of a cylinder whose piston is at x = px between y0 and y1:
    cushion plungers beside the piston (fixed or adjustable: an arrow across each port at x in
    `ports`), the magnet as solid marks at the piston's ends"""
    ym = (y0 + y1) / 2
    out = []
    for cond in ("User.Cushion=1", "User.Cushion=2"):
        out += [box(px, ym - 2, px + 3, ym + 2, show=cond), box(px - 3, ym - 2, px, ym + 2, show=cond)]
    for x in ports:
        out.append(adjustable(x - 3, 1, x + 3, 7.5, show="User.Cushion=2"))
    out += [rect(px - 0.8, y0, px + 0.8, y0 + 2.5, kind="ink", show="User.Magnet=1"),
            rect(px - 0.8, y1 - 2.5, px + 0.8, y1, kind="ink", show="User.Magnet=1")]
    return out


# ---------------------------------------------------------------- compressor
add(Sym(
    "Compressor", "compressor", 30, 20,
    T("Verdichter", "Compressor", "Compresor", "Compressore", "Compresseur"),
    T("Verdichter (Luftkompressor) nach ISO 1219-1: Kreis mit hohlem Energiedreieck am Austritt oben, Antriebswelle links.",
      "Compressor (air compressor) to ISO 1219-1: a circle with the hollow energy triangle at the outlet at the top, the drive shaft on the left.",
      "Compresor (de aire) según ISO 1219-1: círculo con el triángulo de energía hueco en la salida superior, el eje a la izquierda.",
      "Compressore (d'aria) secondo ISO 1219-1: cerchio con il triangolo dell'energia vuoto all'uscita in alto, l'albero a sinistra.",
      "Compresseur (d'air) selon l'ISO 1219-1 : cercle avec le triangle d'énergie creux à la sortie en haut, l'arbre à gauche."),
    T("Verdichter, Kompressor, Luftkompressor, Drucklufterzeugung, Druckluft, Pneumatik, ISO 1219",
      "compressor, air compressor, compressed air supply, compressed air, pneumatics, ISO 1219",
      "compresor, compresor de aire, aire comprimido, neumática, ISO 1219",
      "compressore, compressore d'aria, aria compressa, pneumatica, ISO 1219",
      "compresseur, compresseur d'air, air comprimé, pneumatique, ISO 1219"),
    [(20, 0, "D"), (20, 20, "U")],
    [circle(20, 10, 10), line((0, 9.2), (10, 9.2)), line((0, 10.8), (10, 10.8)), triangle_line((20, 20), (20, 15.4), 5.2)],
    text="right", categories="Fluid;Source",
    comment="Verdichter (ISO 1219-1): Kreis Ø 20 mm, hohles Energiedreieck am Austritt (oben, nach außen), Antriebswelle als\n"
            "Doppellinie nach links; Ansaugung unten (Punkt 1), Austritt oben (Punkt 2).  Zeichnet wie „Pumpe oder Motor“\n"
            "pneumatisch, eigener Master zum Finden.  Visio: Luftkompre…",
))

# ---------------------------------------------------------------- semi-rotary actuator
add(Sym(
    "Semi-rotary actuator", "semi_rotary", 20, 20,
    T("Schwenkantrieb", "Semi-rotary actuator", "Actuador de giro limitado", "Attuatore rotante a settore", "Vérin rotatif"),
    T("Schwenkantrieb (Schwenkmotor) nach ISO 1219-1: Halbkreis für begrenzten Drehwinkel, doppelt wirkend mit zwei Anschlüssen unten, die Welle oben.",
      "Semi-rotary actuator to ISO 1219-1: a half circle for a limited angle of rotation, double-acting with two ports at the bottom, the shaft at the top.",
      "Actuador de giro limitado según ISO 1219-1: semicírculo para un ángulo de giro limitado, de doble efecto con dos conexiones abajo, el eje arriba.",
      "Attuatore rotante a settore secondo ISO 1219-1: semicerchio per un angolo di rotazione limitato, a doppio effetto con due connessioni in basso, l'albero in alto.",
      "Vérin rotatif selon l'ISO 1219-1 : demi-cercle pour un angle de rotation limité, double effet avec deux orifices en bas, l'arbre en haut."),
    T("Schwenkantrieb, Schwenkmotor, Drehantrieb, Stellglied halbdrehend, Drehzylinder, ISO 1219",
      "semi-rotary actuator, rotary actuator, limited rotation, swivel drive, oscillating motor, ISO 1219",
      "actuador de giro, actuador rotativo, giro limitado, motor oscilante, ISO 1219",
      "attuatore rotante, cilindro rotante, rotazione limitata, motore oscillante, ISO 1219",
      "vérin rotatif, actionneur rotatif, rotation limitée, moteur oscillant, ISO 1219"),
    [(5, 0, "D"), (15, 0, "D"), (10, 20, "U")],
    [path([("M", 0, 5), ("A", 20, 5, 10, 15)], kind="body"), line((5, 0), (5, 5)), line((15, 0), (15, 5)),
     energy_mark((5, 9.2), (5, 5.6), 3.6), energy_mark((15, 9.2), (15, 5.6), 3.6),
     line((9.2, 14.96), (9.2, 20)), line((10.8, 14.96), (10.8, 20))],
    text="right", choices=[MEDIUM], categories="Fluid;Actuator",
    comment="Schwenkantrieb (ISO 1219-1): Halbkreis Ø 20 mm (begrenzter Drehwinkel), Anschlüsse unten mit Energiedreiecken\n"
            "nach innen (hohl pneumatisch, voll hydraulisch; Kontextmenü), Welle als Doppellinie oben (Punkt 3).\n"
            "Visio: Stellglied (halbdr.).",
))

# ---------------------------------------------------------------- drive
DRIVE = Choice("Kind", T("Art", "Kind", "Tipo", "Tipo", "Type"),
               T("Elektromotor (Kreis) oder Verbrennungsmotor (Quadrat), ISO 1219-1",
                 "Electric motor (circle) or combustion engine (square), ISO 1219-1",
                 "Motor eléctrico (círculo) o motor de combustión (cuadrado), ISO 1219-1",
                 "Motore elettrico (cerchio) o motore a combustione (quadrato), ISO 1219-1",
                 "Moteur électrique (cercle) ou moteur thermique (carré), ISO 1219-1"),
               [T("Elektromotor", "Electric motor", "Motor eléctrico", "Motore elettrico", "Moteur électrique"),
                T("Verbrennungsmotor", "Combustion engine", "Motor de combustión", "Motore a combustione", "Moteur thermique")], 0)
add(Sym(
    "Drive", "drive", 30, 20,
    T("Antrieb", "Drive", "Accionamiento", "Motore di comando", "Entraînement"),
    T("Antriebsmaschine nach ISO 1219-1: Elektromotor oder Verbrennungsmotor mit Welle nach rechts, etwa für eine Pumpe.",
      "Prime mover to ISO 1219-1: an electric motor or a combustion engine with its shaft to the right, e.g. for a pump.",
      "Máquina motriz según ISO 1219-1: motor eléctrico o de combustión con el eje a la derecha, p. ej. para una bomba.",
      "Motore primo secondo ISO 1219-1: motore elettrico o a combustione con l'albero a destra, ad es. per una pompa.",
      "Machine motrice selon l'ISO 1219-1 : moteur électrique ou thermique avec l'arbre à droite, par ex. pour une pompe."),
    T("Antrieb, Elektromotor, Verbrennungsmotor, Motor, Antriebsmaschine, Dieselmotor, ISO 1219",
      "drive, electric motor, combustion engine, motor, prime mover, diesel engine, ISO 1219",
      "accionamiento, motor eléctrico, motor de combustión, máquina motriz, ISO 1219",
      "azionamento, motore elettrico, motore a combustione, motore primo, ISO 1219",
      "entraînement, moteur électrique, moteur thermique, machine motrice, ISO 1219"),
    [(30, 10, "R")],
    [circle(10, 10, 10, show="User.Kind=0"), rect(0, 0, 20, 20, show="User.Kind=1"), digits("M", 10, 10, 8, align="c"),
     line((20, 9.2), (30, 9.2)), line((20, 10.8), (30, 10.8))],
    text="top", choices=[DRIVE], categories="Fluid;Drive",
    comment="Antrieb (ISO 1219-1): Elektromotor als Kreis Ø 20 mm mit M, Verbrennungsmotor (Wärmekraftmaschine) als Quadrat\n"
            "20 mm mit M (Kontextmenü); Welle als Doppellinie nach rechts mit Verbindungspunkt am Ende.  Visio: Antrieb.",
))

# ---------------------------------------------------------------- cylinder with through rod
add(Sym(
    "Double-rod cylinder", "cylinder_through_rod", 60, 20,
    T("Zylinder mit durchgehender Kolbenstange", "Double-rod cylinder", "Cilindro de doble vástago", "Cilindro a doppio stelo",
      "Vérin à double tige"),
    T("Doppelt wirkender Zylinder mit durchgehender Kolbenstange (Gleichgangzylinder) nach ISO 1219-1: Anschlüsse A und B unten.",
      "Double-acting cylinder with a through rod (equal areas) to ISO 1219-1: ports A and B at the bottom.",
      "Cilindro de doble efecto con vástago pasante (áreas iguales) según ISO 1219-1: conexiones A y B abajo.",
      "Cilindro a doppio effetto con stelo passante (aree uguali) secondo ISO 1219-1: connessioni A e B in basso.",
      "Vérin double effet à tige traversante (sections égales) selon l'ISO 1219-1 : orifices A et B en bas."),
    T("Zylinder, durchgehende Kolbenstange, Gleichgangzylinder, doppelt wirkend, Doppelstange, ISO 1219",
      "cylinder, through rod, double-rod cylinder, synchronous cylinder, double-acting, ISO 1219",
      "cilindro, vástago pasante, doble vástago, cilindro síncrono, doble efecto, ISO 1219",
      "cilindro, stelo passante, doppio stelo, cilindro sincrono, doppio effetto, ISO 1219",
      "vérin, tige traversante, double tige, vérin synchrone, double effet, ISO 1219"),
    [(15, 0, "D"), (45, 0, "D")],
    [rect(10, 5, 50, 20), line((30, 5), (30, 20)), line((0, 12.5), (60, 12.5)), line((15, 0), (15, 5)), line((45, 0), (45, 5))]
    + cyl_extras(30, 5, 20, (15, 45)),
    text="top", choices=[CUSHION, MAGNET], categories="Fluid;Actuator",
    comment="Zylinder mit durchgehender Kolbenstange (ISO 1219-1): Rohr 40 x 15 mm, Kolben in der Mitte, Stange beidseits\n"
            "10 mm heraus; Anschlüsse A (x 15) und B (x 45) unten; Dämpfung und Magnetkolben wie der doppelt wirkende\n"
            "Zylinder.  Visio: Doppelend…",
))

# ---------------------------------------------------------------- telescopic cylinder
add(Sym(
    "Telescopic cylinder", "cylinder_telescopic", 60, 20,
    T("Teleskopzylinder", "Telescopic cylinder", "Cilindro telescópico", "Cilindro telescopico", "Vérin télescopique"),
    T("Einfach wirkender Teleskopzylinder nach ISO 1219-1: ineinander geschobene Stufen, der Anschluss unten.",
      "Single-acting telescopic cylinder to ISO 1219-1: nested stages, the port at the bottom.",
      "Cilindro telescópico de simple efecto según ISO 1219-1: etapas encajadas, la conexión abajo.",
      "Cilindro telescopico a semplice effetto secondo ISO 1219-1: stadi inseriti l'uno nell'altro, la connessione in basso.",
      "Vérin télescopique simple effet selon l'ISO 1219-1 : étages emboîtés, l'orifice en bas."),
    T("Teleskopzylinder, Teleskop, Mehrstufenzylinder, Kippzylinder, einfach wirkend, ISO 1219",
      "telescopic cylinder, telescope, multi-stage cylinder, tipping cylinder, single-acting, ISO 1219",
      "cilindro telescópico, telescópico, cilindro de varias etapas, volquete, ISO 1219",
      "cilindro telescopico, telescopico, cilindro multistadio, ribaltabile, ISO 1219",
      "vérin télescopique, télescopique, vérin à plusieurs étages, benne, ISO 1219"),
    [(5, 0, "D")],
    # the barrel and the first stage outside it as one outline (no overlap); inside the stage walls
    [path([("M", 0, 5), ("L", 35, 5), ("L", 35, 8.5), ("L", 50, 8.5), ("L", 50, 16.5), ("L", 35, 16.5), ("L", 35, 20),
           ("L", 0, 20)], kind="body"),
     line((10, 5), (10, 20)), line((10, 8.5), (35, 8.5)), line((10, 16.5), (35, 16.5)),
     line((15, 8.5), (15, 16.5)), line((15, 12.5), (60, 12.5)), line((5, 0), (5, 5))],
    text="top", categories="Fluid;Actuator",
    comment="Teleskopzylinder (ISO 1219-1), einfach wirkend: Rohr 35 x 15 mm, erste Stufe 8 mm hoch bis x 50 heraus, zweite\n"
            "Stufe als Stange bis x 60; Anschluss unten am Kolbenraum.  Visio: Teleskop.",
))

# ---------------------------------------------------------------- rodless cylinder (linear drive)
add(Sym(
    "Rodless cylinder", "cylinder_rodless", 50, 20,
    T("Kolbenstangenloser Zylinder", "Rodless cylinder", "Cilindro sin vástago", "Cilindro senza stelo", "Vérin sans tige"),
    T("Kolbenstangenloser Zylinder (Linearantrieb) nach ISO 1219-1: der Schlitten oben läuft mit dem Kolben, Anschlüsse an beiden Enden unten.",
      "Rodless cylinder (linear drive) to ISO 1219-1: the slide on top moves with the piston, ports at both ends at the bottom.",
      "Cilindro sin vástago (actuador lineal) según ISO 1219-1: el carro superior se mueve con el émbolo, conexiones en ambos extremos abajo.",
      "Cilindro senza stelo (attuatore lineare) secondo ISO 1219-1: il carrello in alto si muove con il pistone, connessioni alle due estremità in basso.",
      "Vérin sans tige (actionneur linéaire) selon l'ISO 1219-1 : le chariot en haut suit le piston, orifices aux deux extrémités en bas."),
    T("kolbenstangenloser Zylinder, Linearantrieb, Stellglied, Bandzylinder, Schlitten, ISO 1219",
      "rodless cylinder, linear drive, linear actuator, band cylinder, slide, ISO 1219",
      "cilindro sin vástago, actuador lineal, accionamiento lineal, carro, ISO 1219",
      "cilindro senza stelo, attuatore lineare, azionamento lineare, carrello, ISO 1219",
      "vérin sans tige, actionneur linéaire, entraînement linéaire, chariot, ISO 1219"),
    [(5, 0, "D"), (45, 0, "D")],
    [rect(0, 5, 50, 15), rect(18, 15, 32, 19.5), line((25, 5), (25, 19.5)), line((5, 0), (5, 5)), line((45, 0), (45, 5))]
    + cyl_extras(25, 5, 15, (5, 45)),
    text="top", choices=[CUSHION, MAGNET], categories="Fluid;Actuator",
    comment="Kolbenstangenloser Zylinder (ISO 1219-1; die Norm zeigt keine eigene Form, Deutung): Rohr 50 x 10 mm, Kolben in der\n"
            "Mitte, mit ihm verbunden der Schlitten oben; Anschlüsse an beiden Enden unten; Dämpfung und Magnetkolben im\n"
            "Kontextmenü.  Visio: Stellglied (Linearantrieb).",
))

# ---------------------------------------------------------------- pressure intensifier
MEDIA = Choice("Medium", T("Medium", "Medium", "Fluido", "Fluido", "Fluide"),
               T("Medium am Eingang und am Ausgang: hohles Dreieck pneumatisch, volles hydraulisch (ISO 1219-1)",
                 "Medium at the inlet and at the outlet: hollow triangle pneumatic, solid hydraulic (ISO 1219-1)",
                 "Fluido en la entrada y en la salida: triángulo hueco neumático, lleno hidráulico (ISO 1219-1)",
                 "Fluido all'ingresso e all'uscita: triangolo vuoto pneumatico, pieno idraulico (ISO 1219-1)",
                 "Fluide à l'entrée et à la sortie : triangle creux pneumatique, plein hydraulique (ISO 1219-1)"),
               [T("Pneumatisch", "Pneumatic", "Neumático", "Pneumatico", "Pneumatique"),
                T("Hydraulisch", "Hydraulic", "Hidráulico", "Idraulico", "Hydraulique"),
                T("Luft auf Öl", "Air to oil", "Aire-aceite", "Aria-olio", "Air-huile")], 0)
add(Sym(
    "Pressure intensifier", "intensifier", 50, 20,
    T("Druckübersetzer", "Pressure intensifier", "Multiplicador de presión", "Moltiplicatore di pressione", "Multiplicateur de pression"),
    T("Druckübersetzer nach ISO 1219-1: großer und kleiner Kolben auf einer Stange, der Druck links wird rechts im Verhältnis der Flächen erhöht; setzt sich in die Leitung.",
      "Pressure intensifier to ISO 1219-1: a large and a small piston on one rod, the pressure on the left is raised on the right by the ratio of the areas; sits in the line.",
      "Multiplicador de presión según ISO 1219-1: émbolo grande y pequeño en un vástago, la presión de la izquierda se eleva a la derecha según la relación de áreas; se inserta en la línea.",
      "Moltiplicatore di pressione secondo ISO 1219-1: pistone grande e piccolo su uno stelo, la pressione a sinistra è aumentata a destra secondo il rapporto delle aree; si inserisce nella linea.",
      "Multiplicateur de pression selon l'ISO 1219-1 : grand et petit piston sur une tige, la pression à gauche est augmentée à droite selon le rapport des surfaces ; s'insère dans la ligne."),
    T("Druckübersetzer, Druckverstärker, Übersetzer, Druckmittelwandler, Luft-Öl, Verstärker, ISO 1219",
      "pressure intensifier, booster, intensifier, air-oil converter, air over oil, ISO 1219",
      "multiplicador de presión, intensificador, amplificador, aire-aceite, ISO 1219",
      "moltiplicatore di pressione, intensificatore, booster, aria-olio, ISO 1219",
      "multiplicateur de pression, surpresseur, intensificateur, air-huile, ISO 1219"),
    inline_pins(50, 20),
    [rect(0, 0, 30, 20), rect(30, 5, 50, 15), line((10, 0), (10, 20)), line((10, 10), (40, 10)), line((40, 5), (40, 15)),
     # inlet: hollow for compressed air (pneumatic, air to oil), solid for oil; outlet: hollow only pneumatic
     triangle_line((6.4, 10), (2, 10), 4.4, show="OR(User.Medium=0,User.Medium=2)"),
     triangle_to((6.4, 10), (2, 10), 4.4, solid=True, show="User.Medium=1"),
     triangle_line((47.4, 10), (43, 10), 4.4, show="User.Medium=0"),
     triangle_to((47.4, 10), (43, 10), 4.4, solid=True, show="User.Medium>0")],
    text="top", choices=[MEDIA], kind="inline", categories="Fluid;Actuator",
    comment="Druckübersetzer (ISO 1219-1): großer Raum 30 x 20 mm und kleiner 20 x 10 mm, die Kolben auf einer Stange; Eingang 1\n"
            "links, Ausgang 2 rechts mit Energiedreiecken in Strömungsrichtung (pneumatisch, hydraulisch oder Luft auf Öl,\n"
            "Kontextmenü; die Dreiecke sind Deutung).  Visio: Verstärker.",
))

add(Sym(
    "Cylinder with intensifier", "cylinder_intensifier", 80, 20,
    T("Zylinder mit Druckübersetzer", "Cylinder with intensifier", "Cilindro con multiplicador", "Cilindro con moltiplicatore",
      "Vérin avec multiplicateur"),
    T("Antrieb mit Druckübersetzer nach ISO 1219-1: ein Übersetzer drückt mit seinem Tauchkolben auf den Arbeitszylinder rechts (Kraftpaket).",
      "Actuator with intensifier to ISO 1219-1: an intensifier pushes with its plunger onto the working cylinder on the right (power package).",
      "Accionamiento con multiplicador según ISO 1219-1: un multiplicador empuja con su émbolo buzo sobre el cilindro de trabajo de la derecha.",
      "Attuatore con moltiplicatore secondo ISO 1219-1: un moltiplicatore spinge con il suo pistone tuffante sul cilindro di lavoro a destra.",
      "Actionneur avec multiplicateur selon l'ISO 1219-1 : un multiplicateur pousse avec son plongeur sur le vérin de travail à droite."),
    T("Druckübersetzer, Kraftpaket, Zylinder, Stellglied, Verstärker, Luft-Öl, ISO 1219",
      "intensifier, power package, cylinder, actuator, booster, air-oil, ISO 1219",
      "multiplicador, cilindro, accionamiento, aire-aceite, ISO 1219",
      "moltiplicatore, cilindro, attuatore, aria-olio, ISO 1219",
      "multiplicateur, vérin, actionneur, air-huile, ISO 1219"),
    [(5, 0, "D"), (15, 0, "D"), (60, 0, "D")],
    [rect(0, 0, 25, 20), rect(25, 6, 40, 14), rect(40, 2.5, 70, 17.5),
     line((8, 0), (8, 20)), line((8, 10), (33, 10)), line((33, 6), (33, 14)),
     line((52, 2.5), (52, 17.5)), line((52, 10), (80, 10)), line((60, 0), (60, 2.5))],
    text="top", categories="Fluid;Actuator",
    comment="Zylinder mit Druckübersetzer (ISO 1219-1, Deutung von Visios „Stellglied/Verstärker“): Übersetzer (Raum 25 x 20 mm,\n"
            "Tauchkolben in einer Bohrung 15 x 8 mm) vor dem Arbeitszylinder 30 x 15 mm mit Stange nach rechts; Anschlüsse unten:\n"
            "Übersetzer vor und hinter dem Kolben (x 5, 15), Arbeitszylinder Stangenseite (x 60).  Visio: Stellglied/Verstärker.",
))

# ---------------------------------------------------------------- accumulator
ACC = Choice("Kind", T("Bauart", "Type", "Tipo", "Tipo", "Type"),
             T("Wie der Speicher Gas und Öl trennt oder vorspannt (ISO 1219-1)", "How the accumulator separates or preloads gas and oil (ISO 1219-1)",
               "Cómo el acumulador separa o precarga gas y aceite (ISO 1219-1)", "Come l'accumulatore separa o precarica gas e olio (ISO 1219-1)",
               "Comment l'accumulateur sépare ou précharge gaz et huile (ISO 1219-1)"),
             [T("Blasenspeicher", "Bladder", "De vejiga", "A sacca", "À vessie"),
              T("Membranspeicher", "Diaphragm", "De membrana", "A membrana", "À membrane"),
              T("Kolbenspeicher", "Piston", "De pistón", "A pistone", "À piston"),
              T("Federspeicher", "Spring-loaded", "De resorte", "A molla", "À ressort"),
              T("Gasflasche", "Gas bottle", "Botella de gas", "Bombola di gas", "Bouteille de gaz")], 0)


def gas(y, show):
    """the gas mark: a small hollow triangle pointing down, its tip at y"""
    return triangle_line((10, y), (10, y + 2.4), 2.8, show=show)


add(Sym(
    "Accumulator", "accumulator", 20, 30,
    T("Hydrospeicher", "Accumulator", "Acumulador hidráulico", "Accumulatore idraulico", "Accumulateur hydraulique"),
    T("Hydrospeicher (Druckspeicher) nach ISO 1219-1: Kapsel mit Trennelement und Gasvorspannung, der Anschluss unten.",
      "Hydraulic accumulator to ISO 1219-1: a capsule with its separating element and gas preload, the port at the bottom.",
      "Acumulador hidráulico según ISO 1219-1: cápsula con elemento separador y precarga de gas, la conexión abajo.",
      "Accumulatore idraulico secondo ISO 1219-1: capsula con elemento separatore e precarica di gas, la connessione in basso.",
      "Accumulateur hydraulique selon l'ISO 1219-1 : capsule avec élément séparateur et précharge de gaz, l'orifice en bas."),
    T("Hydrospeicher, Druckspeicher, Druckbehälter, Blasenspeicher, Membranspeicher, Kolbenspeicher, ISO 1219",
      "accumulator, hydraulic accumulator, pressure vessel, bladder, diaphragm, piston accumulator, ISO 1219",
      "acumulador, acumulador hidráulico, recipiente a presión, vejiga, membrana, pistón, ISO 1219",
      "accumulatore, accumulatore idraulico, recipiente in pressione, sacca, membrana, pistone, ISO 1219",
      "accumulateur, accumulateur hydraulique, réservoir sous pression, vessie, membrane, piston, ISO 1219"),
    [(10, 0, "D")],
    [path([("M", 4, 9), ("L", 4, 23), ("A", 16, 23, 10, 29), ("L", 16, 9), ("A", 4, 9, 10, 3)], kind="body"),
     line((10, 0), (10, 3)),
     path([("M", 4, 17), ("A", 16, 17, 10, 12.5)], show="User.Kind=0"), gas(19.4, "User.Kind=0"),
     line((4, 16), (16, 16), show="User.Kind=1"), gas(19.4, "User.Kind=1"),
     line((4, 15), (16, 15), show="User.Kind=2"), line((4, 17), (16, 17), show="User.Kind=2"), gas(20, "User.Kind=2"),
     line((4, 13), (16, 13), show="User.Kind=3"), spring_v(10, 13, 27, 3.0, 3, show="User.Kind=3"),
     gas(15, "User.Kind=4")],
    text="right", choices=[ACC], categories="Fluid;Tank",
    comment="Hydrospeicher (ISO 1219-1): senkrechte Kapsel 12 x 26 mm, Anschluss unten; Bauart im Kontextmenü: Blase (Bogen),\n"
            "Membran (Linie), Kolben (Doppellinie), je mit dem Gaszeichen (hohles Dreieck), Feder (Kolben mit Feder) oder\n"
            "Gasflasche (nur Gaszeichen).  Visio: Druckbehäl… (Druckspeicher).",
))

# ---------------------------------------------------------------- air receiver
DRAIN = yes_no("Drain", T("Kondensatablass", "Drain", "Purga de condensado", "Scarico condensa", "Purge de condensat"),
               T("Ja: unten ein Ablass für das Kondensat", "Yes: a drain for the condensate at the bottom",
                 "Sí: una purga del condensado abajo", "Sì: uno scarico della condensa in basso",
                 "Oui : une purge du condensat en bas"))
add(Sym(
    "Air receiver", "air_receiver", 30, 20,
    T("Druckluftbehälter", "Air receiver", "Depósito de aire comprimido", "Serbatoio d'aria compressa", "Réservoir d'air comprimé"),
    T("Druckluftbehälter (Windkessel) nach ISO 1219-1: liegende Kapsel zwischen Verdichter und Netz; setzt sich in die Leitung, auf die er fällt.",
      "Air receiver to ISO 1219-1: a horizontal capsule between compressor and network; sits in the line it is dropped on.",
      "Depósito de aire comprimido según ISO 1219-1: cápsula horizontal entre compresor y red; se inserta en la línea sobre la que cae.",
      "Serbatoio d'aria compressa secondo ISO 1219-1: capsula orizzontale tra compressore e rete; si inserisce nella linea su cui cade.",
      "Réservoir d'air comprimé selon l'ISO 1219-1 : capsule horizontale entre compresseur et réseau ; s'insère dans la ligne où il est déposé."),
    T("Druckluftbehälter, Luftbehälter, Windkessel, Druckbehälter, Druckluftspeicher, ISO 1219",
      "air receiver, air tank, compressed air tank, pressure vessel, receiver, ISO 1219",
      "depósito de aire, calderín, recipiente a presión, ISO 1219",
      "serbatoio d'aria, polmone, recipiente in pressione, ISO 1219",
      "réservoir d'air, ballon d'air, réservoir sous pression, ISO 1219"),
    inline_pins(30, 20),
    [path([("M", 6, 6), ("L", 24, 6), ("A", 24, 14, 28, 10), ("L", 6, 14), ("A", 6, 6, 2, 10)], kind="body"),
     line((0, 10), (2, 10)), line((28, 10), (30, 10)), line((15, 6), (15, 2), show="User.Drain=1")],
    text="top", choices=[DRAIN], kind="inline", categories="Fluid;Tank",
    comment="Druckluftbehälter (ISO 1219-1): liegende Kapsel 26 x 8 mm, Anschlüsse an den Enden, auf Wunsch Kondensatablass unten\n"
            "(Kontextmenü).  Visio: Luftbehälter.",
))

# ---------------------------------------------------------------- closed tank
MOUTH = Choice("Mouth", T("Leitungsende", "Line end", "Extremo de la línea", "Estremità della linea", "Extrémité de la conduite"),
               T("Ob die Leitung unter oder über dem Flüssigkeitsspiegel endet (ISO 1219-1)",
                 "Whether the line ends below or above the fluid level (ISO 1219-1)",
                 "Si la línea termina por debajo o por encima del nivel (ISO 1219-1)",
                 "Se la linea termina sotto o sopra il livello (ISO 1219-1)",
                 "Si la conduite se termine sous ou au-dessus du niveau (ISO 1219-1)"),
               [T("Unter dem Spiegel", "Below the level", "Bajo el nivel", "Sotto il livello", "Sous le niveau"),
                T("Über dem Spiegel", "Above the level", "Sobre el nivel", "Sopra il livello", "Au-dessus du niveau")], 0)
add(Sym(
    "Closed tank", "tank_closed", 20, 10,
    T("Behälter, geschlossen", "Closed tank", "Depósito cerrado", "Serbatoio chiuso", "Réservoir fermé"),
    T("Geschlossener Behälter nach ISO 1219-1 (unter Druck oder dicht), die Leitung kommt von oben.",
      "Closed tank to ISO 1219-1 (pressurized or sealed), the line enters from above.",
      "Depósito cerrado según ISO 1219-1 (presurizado o estanco), la línea entra por arriba.",
      "Serbatoio chiuso secondo ISO 1219-1 (in pressione o stagno), la linea entra dall'alto.",
      "Réservoir fermé selon l'ISO 1219-1 (sous pression ou étanche), la conduite entre par le haut."),
    T("Behälter, geschlossen, dichter Behälter, Druckbehälter, Tank, Hydraulik, ISO 1219",
      "closed tank, sealed tank, pressurized reservoir, tank, hydraulics, ISO 1219",
      "depósito cerrado, depósito estanco, depósito presurizado, hidráulica, ISO 1219",
      "serbatoio chiuso, serbatoio stagno, serbatoio pressurizzato, oleodinamica, ISO 1219",
      "réservoir fermé, réservoir étanche, réservoir pressurisé, hydraulique, ISO 1219"),
    [(10, 10, "U")],
    [rect(0, 0, 20, 8), line((10, 10), (10, 2), show="User.Mouth=0"), line((10, 10), (10, 6), show="User.Mouth=1")],
    text="right", choices=[MOUTH], categories="Fluid;Tank",
    comment="Behälter geschlossen (ISO 1219-1): geschlossenes Rechteck 20 x 8 mm, Leitung von oben, endet unter oder über dem\n"
            "Flüssigkeitsspiegel (Kontextmenü).  Visio: Dichter Behälter.",
))

# ---------------------------------------------------------------- water separator
SEP_DRAIN = Choice("Drain", T("Ablass", "Drain", "Purga", "Scarico", "Purge"),
                   T("Kondensat von Hand oder automatisch ablassen (ISO 1219-1)", "Drain the condensate by hand or automatically (ISO 1219-1)",
                     "Purgar el condensado a mano o automáticamente (ISO 1219-1)", "Scaricare la condensa a mano o automaticamente (ISO 1219-1)",
                     "Purger le condensat à la main ou automatiquement (ISO 1219-1)"),
                   [T("Handablass", "Manual drain", "Purga manual", "Scarico manuale", "Purge manuelle"),
                    T("Automatischer Ablass", "Automatic drain", "Purga automática", "Scarico automatico", "Purge automatique")], 0)
WITH_FILTER = yes_no("Filter", T("Mit Filter", "With filter", "Con filtro", "Con filtro", "Avec filtre"),
                     T("Ja: Filter und Wasserabscheider in einem Gerät (Filtereinsatz gestrichelt)",
                       "Yes: filter and water separator in one device (filter element dashed)",
                       "Sí: filtro y separador de agua en un aparato (elemento filtrante discontinuo)",
                       "Sì: filtro e separatore d'acqua in un apparecchio (elemento filtrante tratteggiato)",
                       "Oui : filtre et séparateur d'eau en un appareil (élément filtrant en tirets)"))
add(Sym(
    "Water separator", "water_separator", 20, 30,
    T("Wasserabscheider", "Water separator", "Separador de agua", "Separatore d'acqua", "Séparateur d'eau"),
    T("Wasserabscheider nach ISO 1219-1: scheidet Kondensat aus der Druckluft ab, unten der Ablass; setzt sich in die Leitung, auf die er fällt.",
      "Water separator to ISO 1219-1: it separates condensate from the compressed air, the drain at the bottom; sits in the line it is dropped on.",
      "Separador de agua según ISO 1219-1: separa el condensado del aire comprimido, la purga abajo; se inserta en la línea sobre la que cae.",
      "Separatore d'acqua secondo ISO 1219-1: separa la condensa dall'aria compressa, lo scarico in basso; si inserisce nella linea su cui cade.",
      "Séparateur d'eau selon l'ISO 1219-1 : il sépare le condensat de l'air comprimé, la purge en bas ; s'insère dans la ligne où il est déposé."),
    T("Wasserabscheider, Abscheider, Kondensatabscheider, Kondensatablass, Filter, Aufbereitung, ISO 1219",
      "water separator, separator, condensate separator, drain, filter, air preparation, ISO 1219",
      "separador de agua, separador, condensado, purga, filtro, ISO 1219",
      "separatore d'acqua, separatore, condensa, scarico, filtro, ISO 1219",
      "séparateur d'eau, séparateur, condensat, purge, filtre, ISO 1219"),
    inline_pins(20, 30),
    [diamond(10, 15, 10), line((4, 11), (16, 11)), line((10, 5), (10, 2)),
     line((7, 11), (10, 8), (13, 11), show="User.Drain=1"),
     dashed((10, 25), (10, 11.6), 1.0, 0.8, show="User.Filter=1")],
    text="top", choices=[SEP_DRAIN, WITH_FILTER], kind="inline", categories="Fluid;Conditioning",
    comment="Wasserabscheider (ISO 1219-1): Raute 20 x 20 mm, Kondensatspiegel als Querlinie in der unteren Hälfte, Ablass als\n"
            "Stich unten; automatischer Ablass mit innerem V (Schwimmer), auf Wunsch mit Filtereinsatz (Kontextmenü).\n"
            "Visio: Trennzeichen (Fehlübersetzung von Separator).",
))

# ---------------------------------------------------------------- dryer
add(Sym(
    "Dryer", "dryer", 20, 30,
    T("Trockner", "Dryer", "Secador", "Essiccatore", "Sécheur"),
    T("Drucklufttrockner nach ISO 1219-1: entzieht der Druckluft Feuchtigkeit; setzt sich in die Leitung, auf die er fällt.",
      "Air dryer to ISO 1219-1: it removes moisture from the compressed air; sits in the line it is dropped on.",
      "Secador de aire según ISO 1219-1: elimina la humedad del aire comprimido; se inserta en la línea sobre la que cae.",
      "Essiccatore d'aria secondo ISO 1219-1: toglie l'umidità all'aria compressa; si inserisce nella linea su cui cade.",
      "Sécheur d'air selon l'ISO 1219-1 : il retire l'humidité de l'air comprimé ; s'insère dans la ligne où il est déposé."),
    T("Trockner, Lufttrockner, Drucklufttrockner, Kältetrockner, Adsorptionstrockner, Aufbereitung, ISO 1219",
      "dryer, air dryer, compressed air dryer, refrigeration dryer, desiccant dryer, ISO 1219",
      "secador, secador de aire, secador frigorífico, secador de adsorción, ISO 1219",
      "essiccatore, essiccatore d'aria, essiccatore a refrigerazione, ad adsorbimento, ISO 1219",
      "sécheur, sécheur d'air, sécheur frigorifique, sécheur par adsorption, ISO 1219"),
    inline_pins(20, 30),
    [diamond(10, 15, 10), line((5, 20), (15, 20)), line((5, 10), (15, 10)), line((10, 5), (10, 2))],
    text="top", kind="inline", categories="Fluid;Conditioning",
    comment="Trockner (ISO 1219-1, Form nach der Fassung 1991): Raute 20 x 20 mm mit zwei Querlinien, Ablass als Stich unten.\n"
            "Visio: Trockner/Öler (Trockner).",
))

# ---------------------------------------------------------------- lubricator
add(Sym(
    "Lubricator", "lubricator", 20, 20,
    T("Öler", "Lubricator", "Lubricador", "Lubrificatore", "Lubrificateur"),
    T("Druckluftöler nach ISO 1219-1: gibt der Druckluft Öl bei; setzt sich in die Leitung, auf die er fällt.",
      "Lubricator to ISO 1219-1: it adds oil to the compressed air; sits in the line it is dropped on.",
      "Lubricador según ISO 1219-1: añade aceite al aire comprimido; se inserta en la línea sobre la que cae.",
      "Lubrificatore secondo ISO 1219-1: aggiunge olio all'aria compressa; si inserisce nella linea su cui cade.",
      "Lubrificateur selon l'ISO 1219-1 : il ajoute de l'huile à l'air comprimé ; s'insère dans la ligne où il est déposé."),
    T("Öler, Druckluftöler, Nebelöler, Schmierung, Aufbereitung, Wartungseinheit, ISO 1219",
      "lubricator, air lubricator, oil mist, lubrication, air preparation, FRL, ISO 1219",
      "lubricador, lubricador de aire, niebla de aceite, lubricación, ISO 1219",
      "lubrificatore, lubrificatore d'aria, nebbia d'olio, lubrificazione, ISO 1219",
      "lubrificateur, huileur, brouillard d'huile, lubrification, ISO 1219"),
    inline_pins(20, 20),
    [diamond(10, 10, 10), line((10, 20), (10, 13))],
    text="top", kind="inline", categories="Fluid;Conditioning",
    comment="Öler (ISO 1219-1, Form nach der Fassung 1991): Raute 20 x 20 mm mit Strich von der oberen Ecke zur Mitte (das\n"
            "Steigrohr).  Die Wartungseinheit des Probeblatts zeichnet ihren Öler mit Strich und Spitze.  Visio: Trockner/Öler (Öler).",
))

# ---------------------------------------------------------------- heat exchanger
HEAT = Choice("Kind", T("Art", "Kind", "Tipo", "Tipo", "Type"),
              T("Kühler (Wärme heraus), Erhitzer (Wärme hinein) oder Temperiergerät (beides), ISO 1219-1",
                "Cooler (heat out), heater (heat in) or temperature controller (both), ISO 1219-1",
                "Enfriador (calor fuera), calentador (calor dentro) o termorregulador (ambos), ISO 1219-1",
                "Raffreddatore (calore fuori), riscaldatore (calore dentro) o termoregolatore (entrambi), ISO 1219-1",
                "Refroidisseur (chaleur sortante), réchauffeur (chaleur entrante) ou thermorégulateur (les deux), ISO 1219-1"),
              [T("Kühler", "Cooler", "Enfriador", "Raffreddatore", "Refroidisseur"),
               T("Erhitzer", "Heater", "Calentador", "Riscaldatore", "Réchauffeur"),
               T("Temperiergerät", "Temperature controller", "Termorregulador", "Termoregolatore", "Thermorégulateur")], 0)
COOLANT = yes_no("Coolant", T("Mit Kühlmittelleitungen", "With coolant lines", "Con líneas de refrigerante", "Con linee del refrigerante",
                              "Avec conduites de fluide caloporteur"),
                 T("Ja: unten Zu- und Ablauf des Kühl- oder Heizmittels", "Yes: inflow and outflow of the coolant or heating medium at the bottom",
                   "Sí: entrada y salida del refrigerante o fluido calefactor abajo", "Sì: ingresso e uscita del refrigerante o fluido riscaldante in basso",
                   "Oui : arrivée et sortie du fluide caloporteur en bas"))
add(Sym(
    "Heat exchanger", "heat_exchanger", 20, 30,
    T("Wärmeübertrager", "Heat exchanger", "Intercambiador de calor", "Scambiatore di calore", "Échangeur de chaleur"),
    T("Wärmeübertrager nach ISO 1219-1: Kühler oder Erhitzer für das Druckmittel, die Pfeile zeigen den Wärmefluss; setzt sich in die Leitung.",
      "Heat exchanger to ISO 1219-1: a cooler or heater for the fluid, the arrows show the heat flow; sits in the line.",
      "Intercambiador de calor según ISO 1219-1: enfriador o calentador del fluido, las flechas indican el flujo de calor; se inserta en la línea.",
      "Scambiatore di calore secondo ISO 1219-1: raffreddatore o riscaldatore del fluido, le frecce indicano il flusso di calore; si inserisce nella linea.",
      "Échangeur de chaleur selon l'ISO 1219-1 : refroidisseur ou réchauffeur du fluide, les flèches montrent le flux de chaleur ; s'insère dans la ligne."),
    T("Wärmeübertrager, Wärmetauscher, Kühler, Ölkühler, Erhitzer, Temperiergerät, ISO 1219",
      "heat exchanger, cooler, oil cooler, heater, temperature controller, ISO 1219",
      "intercambiador de calor, enfriador, enfriador de aceite, calentador, ISO 1219",
      "scambiatore di calore, raffreddatore, radiatore dell'olio, riscaldatore, ISO 1219",
      "échangeur de chaleur, refroidisseur, refroidisseur d'huile, réchauffeur, ISO 1219"),
    inline_pins(20, 30),
    [diamond(10, 15, 10), line((0, 15), (20, 15)),
     # cooler: the heat leaves at both corners
     line((10, 7.6), (10, 22.4), show="User.Kind=0"),
     arrowhead((10, 25), (10, 20), show="User.Kind=0"), arrowhead((10, 5), (10, 10), show="User.Kind=0"),
     # heater: the heat comes in from both corners
     line((10, 5), (10, 12.6), show="User.Kind=1"), line((10, 17.4), (10, 25), show="User.Kind=1"),
     arrowhead((10, 15.2), (10, 20), show="User.Kind=1"), arrowhead((10, 14.8), (10, 10), show="User.Kind=1"),
     # temperature controller: in from below, out at the top
     line((10, 5), (10, 12.6), show="User.Kind=2"), line((10, 15), (10, 22.4), show="User.Kind=2"),
     arrowhead((10, 25), (10, 20), show="User.Kind=2"), arrowhead((10, 14.8), (10, 10), show="User.Kind=2"),
     # coolant lines: out on the left, in on the right
     line((5, 10), (5, 2.6), show="User.Coolant=1"), arrowhead((5, 0), (5, 4), show="User.Coolant=1"),
     line((15, 10), (15, 0), show="User.Coolant=1"), arrowhead((15, 3.2), (15, 0), show="User.Coolant=1")],
    text="top", choices=[HEAT, COOLANT], kind="inline", categories="Fluid;Conditioning",
    comment="Wärmeübertrager (ISO 1219-1, liegend): Raute 20 x 20 mm, die Leitung durch, der Wärmefluss als senkrechter Pfeil:\n"
            "Kühler Spitzen nach außen, Erhitzer nach innen, Temperiergerät unten hinein und oben hinaus (Deutung); auf Wunsch\n"
            "Kühlmittelleitungen unten (Kontextmenü).  Visio: Wärmetaus…",
))

# ---------------------------------------------------------------- thermometer
add(Sym(
    "Thermometer", "thermometer", 10, 10,
    T("Thermometer", "Thermometer", "Termómetro", "Termometro", "Thermomètre"),
    T("Thermometer nach ISO 1219-1: Kreis mit dem Temperaturzeichen, der Anschluss unten.",
      "Thermometer to ISO 1219-1: a circle with the temperature mark, the port at the bottom.",
      "Termómetro según ISO 1219-1: círculo con la marca de temperatura, la conexión abajo.",
      "Termometro secondo ISO 1219-1: cerchio con il segno di temperatura, la connessione in basso.",
      "Thermomètre selon l'ISO 1219-1 : cercle avec la marque de température, l'orifice en bas."),
    T("Thermometer, Temperaturanzeige, Temperatur, Messgerät, Öltemperatur, ISO 1219",
      "thermometer, temperature indicator, temperature, gauge, oil temperature, ISO 1219",
      "termómetro, indicador de temperatura, temperatura, instrumento, ISO 1219",
      "termometro, indicatore di temperatura, temperatura, strumento, ISO 1219",
      "thermomètre, indicateur de température, température, instrument, ISO 1219"),
    [(5, 0, "D")],
    [line((5, 0), (5, 2)), circle(5, 6, 4), line((5, 10), (5, 6)), circle(5, 6, 0.8, kind="ink")],
    text="right", categories="Fluid;Measuring",
    comment="Thermometer (ISO 1219-1): Kreis Ø 8 mm, darin Strich von oben zur Mitte mit vollem Punkt, Anschluss unten.\n"
            "Visio: Thermomet…",
))

# ---------------------------------------------------------------- flow meter
FLOW_KIND = Choice("Kind", T("Art", "Kind", "Tipo", "Tipo", "Type"),
                   T("Messgerät (Volumenstrom) oder Anzeige mit Zeiger", "Meter (volume flow) or indicator with a pointer",
                     "Medidor (caudal) o indicador con aguja", "Misuratore (portata) o indicatore con lancetta",
                     "Débitmètre ou indicateur à aiguille"),
                   [T("Durchflussmesser", "Flow meter", "Caudalímetro", "Misuratore di portata", "Débitmètre"),
                    T("Durchflussanzeige", "Flow indicator", "Indicador de caudal", "Indicatore di portata", "Indicateur de débit")], 0)
add(Sym(
    "Flow meter", "flow_meter", 20, 20,
    T("Durchflussmesser", "Flow meter", "Caudalímetro", "Misuratore di portata", "Débitmètre"),
    T("Durchflussmesser (Volumenstrom) nach ISO 1219-1, als Anzeige mit Zeiger; setzt sich in die Leitung, auf die er fällt.",
      "Flow meter (volume flow) to ISO 1219-1, as an indicator with a pointer; sits in the line it is dropped on.",
      "Caudalímetro según ISO 1219-1, como indicador con aguja; se inserta en la línea sobre la que cae.",
      "Misuratore di portata secondo ISO 1219-1, come indicatore con lancetta; si inserisce nella linea su cui cade.",
      "Débitmètre selon l'ISO 1219-1, en indicateur à aiguille ; s'insère dans la ligne où il est déposé."),
    T("Durchflussmesser, Durchflussanzeige, Volumenstrom, Flussmessgerät, Messgerät, ISO 1219",
      "flow meter, flow indicator, volume flow, flowmeter, gauge, ISO 1219",
      "caudalímetro, indicador de caudal, caudal, medidor, ISO 1219",
      "misuratore di portata, indicatore di portata, flussometro, strumento, ISO 1219",
      "débitmètre, indicateur de débit, débit, instrument, ISO 1219"),
    inline_pins(20, 20),
    [circle(10, 10, 7), line((0, 10), (3, 10)), line((17, 10), (20, 10)),
     path([("M", 3.94, 13.5), ("A", 16.06, 13.5, 10, 11.8)]), path([("M", 3.94, 6.5), ("A", 16.06, 6.5, 10, 8.2)]),
     flow((5.6, 5.6), (14.4, 14.4), show="User.Kind=1")],
    text="top", choices=[FLOW_KIND], kind="inline", categories="Fluid;Measuring",
    comment="Durchflussmesser (ISO 1219-1, Volumenstrommessgerät): Kreis Ø 14 mm in der Leitung mit zwei Bögen; Durchflussanzeige\n"
            "zusätzlich mit Zeigerpfeil wie das Manometer (Deutung; Kontextmenü).  Visio: Flussmessg…, Flussanzeige.",
))

# ---------------------------------------------------------------- tachometer
add(Sym(
    "Tachometer", "tachometer", 20, 10,
    T("Drehzahlmesser", "Tachometer", "Tacómetro", "Contagiri", "Compte-tours"),
    T("Drehzahlmesser nach ISO 1219-1: Messgerät mit Zeiger an einer Welle links.",
      "Tachometer to ISO 1219-1: a gauge with a pointer on a shaft on the left.",
      "Tacómetro según ISO 1219-1: instrumento con aguja sobre un eje a la izquierda.",
      "Contagiri secondo ISO 1219-1: strumento con lancetta su un albero a sinistra.",
      "Compte-tours selon l'ISO 1219-1 : instrument à aiguille sur un arbre à gauche."),
    T("Drehzahlmesser, Tachometer, Drehzahl, Drehzahlanzeige, Messgerät, ISO 1219",
      "tachometer, speed, rotational speed, revolution counter, gauge, ISO 1219",
      "tacómetro, velocidad de giro, cuentarrevoluciones, instrumento, ISO 1219",
      "contagiri, tachimetro, velocità di rotazione, strumento, ISO 1219",
      "compte-tours, tachymètre, vitesse de rotation, instrument, ISO 1219"),
    [(0, 5, "L")],
    [circle(15, 5, 4.5), line((0, 4.2), (10.6, 4.2)), line((0, 5.8), (10.6, 5.8)), flow((12.4, 2.4), (17.6, 7.6))],
    text="top", categories="Fluid;Measuring",
    comment="Drehzahlmesser (ISO 1219-1; Deutung): Kreis Ø 9 mm mit Zeigerpfeil wie das Manometer an einer Welle (Doppellinie)\n"
            "von links, Verbindungspunkt am Wellenende.  Visio: Drehzahlme…",
))

# ---------------------------------------------------------------- pressure switch
SWITCH = Choice("Kind", T("Art", "Kind", "Tipo", "Tipo", "Type"),
                T("Druckschalter mechanisch (Feder), elektronisch oder Messumformer mit analogem Signal (ISO 1219-1)",
                  "Pressure switch mechanical (spring), electronic, or transducer with an analogue signal (ISO 1219-1)",
                  "Presostato mecánico (resorte), electrónico o transductor con señal analógica (ISO 1219-1)",
                  "Pressostato meccanico (molla), elettronico o trasduttore con segnale analogico (ISO 1219-1)",
                  "Pressostat mécanique (ressort), électronique ou capteur à signal analogique (ISO 1219-1)"),
                [T("Druckschalter, mechanisch", "Pressure switch, mechanical", "Presostato mecánico", "Pressostato meccanico",
                   "Pressostat mécanique"),
                 T("Druckschalter, elektronisch", "Pressure switch, electronic", "Presostato electrónico", "Pressostato elettronico",
                   "Pressostat électronique"),
                 T("Drucksensor, analog", "Pressure transducer, analogue", "Transductor de presión analógico",
                   "Trasduttore di pressione analogico", "Capteur de pression analogique")], 0)
add(Sym(
    "Pressure switch", "pressure_switch", 30, 20,
    T("Druckschalter", "Pressure switch", "Presostato", "Pressostato", "Pressostat"),
    T("Druckschalter nach ISO 1219-1: schaltet einen elektrischen Kontakt, wenn der Druck am Anschluss links den Sollwert erreicht; als Messumformer mit Analogsignal.",
      "Pressure switch to ISO 1219-1: it switches an electric contact when the pressure at the port on the left reaches the set value; as a transducer with an analogue signal.",
      "Presostato según ISO 1219-1: conmuta un contacto eléctrico cuando la presión en la conexión izquierda alcanza el valor ajustado; como transductor con señal analógica.",
      "Pressostato secondo ISO 1219-1: commuta un contatto elettrico quando la pressione alla connessione a sinistra raggiunge il valore impostato; come trasduttore con segnale analogico.",
      "Pressostat selon l'ISO 1219-1 : il commute un contact électrique quand la pression à l'orifice de gauche atteint la consigne ; en capteur à signal analogique."),
    T("Druckschalter, Druckwächter, Druck-Elektro-Wandler, Messumformer, Drucksensor, ISO 1219",
      "pressure switch, pressure monitor, pressure-electric converter, transducer, pressure sensor, ISO 1219",
      "presostato, interruptor de presión, convertidor, transductor, sensor de presión, ISO 1219",
      "pressostato, interruttore a pressione, convertitore, trasduttore, sensore di pressione, ISO 1219",
      "pressostat, contacteur de pression, convertisseur, capteur de pression, ISO 1219"),
    [(0, 10, "L")],
    [line((0, 10), (5, 10)),
     # mechanical: housing, switch contact, adjustable spring
     rect(5, 5, 20, 15, show="User.Kind=0"),
     line((7.5, 10), (10.5, 10), show="User.Kind=0"), line((10.5, 10), (14.5, 12.8), show="User.Kind=0"),
     line((14.5, 10), (17.5, 10), show="User.Kind=0"),
     spring_zz(20, 28, 10, 2.0, 3, show="User.Kind=0"), adjustable(21, 5, 28, 15, show="User.Kind=0"),
     # electronic: the converter square with its diagonal, P for pressure, a contact or the analogue sign
     rect(5, 2.5, 20, 17.5, show="User.Kind>0"), line((5, 17.5), (20, 2.5), show="User.Kind>0"),
     digits("P", 9.3, 6.8, 3.6, align="c", show="User.Kind>0"),
     line((12, 13.6), (13.8, 13.6), (16.2, 15.4), show="User.Kind=1"), line((16, 13.6), (18, 13.6), show="User.Kind=1"),
     digits("∩", 15.6, 13.4, 3.2, align="c", show="User.Kind=2")],
    text="top", choices=[SWITCH], categories="Fluid;Measuring",
    comment="Druckschalter (ISO 1219-1): Druckanschluss links; mechanisch als Gehäuse mit Schaltkontakt und einstellbarer Feder,\n"
            "elektronisch als Wandlerquadrat mit Diagonale, P und Schaltkontakt, Messumformer mit Analogzeichen (Kontextmenü).\n"
            "Visio: Schalter/Messgröße…",
))

# ---------------------------------------------------------------- pulse counter
RESET = Choice("Reset", T("Rückstellung", "Reset", "Puesta a cero", "Azzeramento", "Remise à zéro"),
               T("Wie der Zähler zurückgestellt wird: von Hand (Knopf rechts) oder pneumatisch (Steuereingang rechts)",
                 "How the counter is reset: by hand (button on the right) or pneumatically (pilot input on the right)",
                 "Cómo se pone a cero el contador: a mano (botón a la derecha) o neumáticamente (entrada de pilotaje a la derecha)",
                 "Come si azzera il contatore: a mano (pulsante a destra) o pneumaticamente (ingresso di pilotaggio a destra)",
                 "Comment le compteur est remis à zéro : à la main (bouton à droite) ou pneumatiquement (entrée de pilotage à droite)"),
               [T("Von Hand", "Manual", "Manual", "Manuale", "Manuelle"),
                T("Pneumatisch", "Pneumatic", "Neumática", "Pneumatico", "Pneumatique")], 0)
add(Sym(
    "Pulse counter", "pulse_counter", 30, 20,
    T("Impulszähler", "Pulse counter", "Contador de impulsos", "Contaimpulsi", "Compteur d'impulsions"),
    T("Pneumatischer Impulszähler: zählt die Druckimpulse am Eingang links, rechts die Rückstellung.",
      "Pneumatic pulse counter: it counts the pressure pulses at the input on the left, the reset on the right.",
      "Contador neumático de impulsos: cuenta los impulsos de presión en la entrada izquierda, la puesta a cero a la derecha.",
      "Contaimpulsi pneumatico: conta gli impulsi di pressione all'ingresso a sinistra, l'azzeramento a destra.",
      "Compteur d'impulsions pneumatique : il compte les impulsions de pression à l'entrée de gauche, la remise à zéro à droite."),
    T("Impulszähler, Zähler, Vorwahlzähler, Zählwerk, Pneumatik, Steuerung",
      "pulse counter, counter, preset counter, totalizer, pneumatics, control",
      "contador de impulsos, contador, contador de preselección, neumática, mando",
      "contaimpulsi, contatore, contatore a preselezione, pneumatica, comando",
      "compteur d'impulsions, compteur, compteur à présélection, pneumatique, commande"),
    [(0, 10, "L"), (30, 10, "R")],
    [rect(5, 5, 25, 15), line((0, 10), (5, 10)), triangle_line((8, 10), (5.6, 10), 3.2), digits("123", 15, 10, 4, align="c"),
     line((25, 10), (28, 10), show="User.Reset=0"), path([("M", 28, 7), ("A", 28, 13, 29.6, 10)], show="User.Reset=0"),
     dashed((25, 10), (30, 10), 1.2, 0.8, show="User.Reset=1"), triangle_line((22, 10), (24.4, 10), 3.2, show="User.Reset=1")],
    text="top", choices=[RESET], categories="Fluid;Measuring",
    comment="Impulszähler (Deutung; ISO 1219-1 kennt keinen eigenen Zähler): Gehäuse 20 x 10 mm mit Zählwerk 123, Zähleingang\n"
            "links mit Steuerdreieck, Rückstellung rechts von Hand (Knopf) oder pneumatisch (Steuereingang, Kontextmenü).\n"
            "Visio: Impulszähler 1, Impulszähler 2.",
))

# ---------------------------------------------------------------- shock absorber
DAMP_ADJ = yes_no("Adjustable", T("Einstellbar", "Adjustable", "Regulable", "Regolabile", "Réglable"),
                  T("Ja: die Dämpfung ist einstellbar (Pfeil quer über die Drossel)", "Yes: the damping is adjustable (an arrow across the throttle)",
                    "Sí: la amortiguación es regulable (flecha sobre el estrangulador)", "Sì: lo smorzamento è regolabile (freccia sullo strozzatore)",
                    "Oui : l'amortissement est réglable (flèche sur l'étrangleur)"))
add(Sym(
    "Shock absorber", "shock_absorber", 50, 20,
    T("Stoßdämpfer", "Shock absorber", "Amortiguador", "Ammortizzatore", "Amortisseur"),
    T("Hydraulischer Stoßdämpfer: Kolben mit Rückstellfeder, das Öl strömt über eine Drossel, die Stange rechts nimmt den Stoß auf.",
      "Hydraulic shock absorber: a piston with a return spring, the oil flows through a throttle, the rod on the right takes the impact.",
      "Amortiguador hidráulico: émbolo con resorte de retorno, el aceite pasa por un estrangulador, el vástago derecho recibe el choque.",
      "Ammortizzatore idraulico: pistone con molla di ritorno, l'olio passa da uno strozzatore, lo stelo a destra riceve l'urto.",
      "Amortisseur hydraulique : piston avec ressort de rappel, l'huile passe par un étrangleur, la tige à droite reçoit le choc."),
    T("Stoßdämpfer, Dämpfer, Industriestoßdämpfer, Endlagendämpfung, Drossel, ISO 1219",
      "shock absorber, damper, industrial shock absorber, end position damping, throttle, ISO 1219",
      "amortiguador, amortiguador industrial, amortiguación, estrangulador, ISO 1219",
      "ammortizzatore, ammortizzatore industriale, smorzamento, strozzatore, ISO 1219",
      "amortisseur, amortisseur industriel, amortissement, étrangleur, ISO 1219"),
    [(50, 10, "R")],
    [rect(0, 6, 40, 14), line((25, 6), (25, 14)), line((25, 10), (50, 10)), spring_zz(0.6, 24.4, 10, 2.2, 5),
     line((5, 6), (5, 2.5), (32, 2.5), (32, 6))] + throttle(18.5, 2.5)
    + [adjustable(14, 0.2, 23.5, 6.8, show="User.Adjustable=1")],
    text="top", choices=[DAMP_ADJ], categories="Fluid;Actuator",
    comment="Stoßdämpfer (Deutung aus Zylinder, Feder und Drossel nach ISO 1219-1): Rohr 40 x 10 mm, Kolben mit Rückstellfeder,\n"
            "Stange nach rechts (Verbindungspunkt am Ende), Umströmleitung unten mit Drossel, einstellbar mit Schrägpfeil\n"
            "(Kontextmenü).  Visio: Dämpfer.",
))

# sym_fluid_equipment.py -- (JD41) the masters of "Fluidtechnik – Geräte" (stencils/fluid_equipment,
# SH-079) for make_mech.py, first part (probe sheet): energy sources, the service unit, cylinders,
# pumps and motors, filter, silencer, gauge and tank after ISO 1219-1, drawn anew.
#
# Grid: boxes of multiples of 10 mm, ports (connection points) on the 5 mm grid of the box edge,
# their direction into the symbol.  Cylinders lie with the rod to the right, the ports at the
# bottom (A at the head end, B at the rod end).  Parts that sit in a line (filter, service unit) are
# kind "inline": point 1 inlet left, point 2 outlet right on the middle line.

from make_pid import T, Sym, Choice, line, body, ink, rect, circle, path, arc
from fluid import (MEDIUM, flow, spring_zz, dashed, dashdot_rect, triangle, triangle_to, adjustable, inline_pins,
                   arrowhead)

SYMBOLS = []


def add(s):
    SYMBOLS.append(s)
    return s


# ---------------------------------------------------------------- pressure source
add(Sym(
    "Pressure source", "pressure_source", 10, 10,
    T("Druckquelle", "Pressure source", "Fuente de presión", "Fonte di pressione", "Source de pression"),
    T("Druckquelle nach ISO 1219-1: Kreis mit Energiedreieck, hohl für Druckluft, voll für Hydraulik (Kontextmenü); der Anschluss oben.",
      "Pressure source to ISO 1219-1: circle with the energy triangle, hollow for compressed air, solid for hydraulics (context menu); the port at the top.",
      "Fuente de presión según ISO 1219-1: círculo con el triángulo de energía, hueco para aire comprimido, lleno para hidráulica (menú contextual); la conexión arriba.",
      "Fonte di pressione secondo ISO 1219-1: cerchio con il triangolo dell'energia, vuoto per aria compressa, pieno per oleodinamica (menu contestuale); la connessione in alto.",
      "Source de pression selon l'ISO 1219-1 : cercle avec le triangle d'énergie, creux pour l'air comprimé, plein pour l'hydraulique (menu contextuel) ; l'orifice en haut."),
    T("Druckquelle, Druckluftquelle, Energiequelle, Druckluftversorgung, Hydraulikquelle, ISO 1219",
      "pressure source, compressed air supply, energy source, air supply, hydraulic source, ISO 1219",
      "fuente de presión, alimentación de aire comprimido, fuente de energía, ISO 1219",
      "fonte di pressione, alimentazione aria compressa, fonte di energia, ISO 1219",
      "source de pression, alimentation en air comprimé, source d'énergie, ISO 1219"),
    [(5, 10, "U")],
    [circle(5, 4, 4), triangle(5, 3.7, 4.0, show="User.Medium=0"), triangle(5, 3.7, 4.0, solid=True, show="User.Medium=1"),
     line((5, 8), (5, 10))],
    text="right", choices=[MEDIUM], categories="Fluid;Source",
    comment="Druckquelle (ISO 1219-1): Kreis Ø 8 mm, Energiedreieck 4 mm, hohl = pneumatisch, voll = hydraulisch.\n"
            "Visio: Energiequelle 1 / 2.",
))

# ---------------------------------------------------------------- service unit
LUB = Choice("Lubricator", T("Öler", "Lubricator", "Lubricador", "Lubrificatore", "Lubrificateur"),
             T("Ja: die Wartungseinheit hat einen Öler", "Yes: the service unit has a lubricator",
               "Sí: la unidad de mantenimiento tiene lubricador", "Sì: il gruppo trattamento aria ha un lubrificatore",
               "Oui : l'unité de conditionnement a un lubrificateur"),
             None, 0, T("Mit Öler", "With lubricator", "Con lubricador", "Con lubrificatore", "Avec lubrificateur"))


def diamond(cx, cy, r, show=None):
    """the diamond of conditioning devices (filter, lubricator, dryer, cooler), half diagonal r"""
    return body((cx - r, cy), (cx, cy + r), (cx + r, cy), (cx, cy - r), show=show)


def filter_(cx, cy, r, show=None):
    """a filter: the diamond with the filter element across the flow (dashed)"""
    return [diamond(cx, cy, r, show), dashed((cx, cy - r), (cx, cy + r), 1.0, 0.8, show=show)]


add(Sym(
    "Service unit", "service_unit", 70, 30,
    T("Wartungseinheit", "Service unit", "Unidad de mantenimiento", "Gruppo trattamento aria", "Unité de conditionnement"),
    T("Wartungseinheit nach ISO 1219-1: Filter mit Wasserabscheider, Druckregelventil mit Manometer, auf Wunsch Öler; setzt sich in die Leitung.",
      "Service unit to ISO 1219-1: filter with water separator, pressure regulator with gauge, a lubricator if chosen; sits in the line.",
      "Unidad de mantenimiento según ISO 1219-1: filtro con separador de agua, regulador de presión con manómetro y, si se desea, lubricador; se inserta en la línea.",
      "Gruppo trattamento aria secondo ISO 1219-1: filtro con separatore d'acqua, regolatore di pressione con manometro, a scelta lubrificatore; si inserisce nella linea.",
      "Unité de conditionnement selon l'ISO 1219-1 : filtre avec séparateur d'eau, régulateur de pression avec manomètre, lubrificateur au choix ; s'insère dans la ligne."),
    T("Wartungseinheit, Aufbereitung, Filterregler, Filter, Druckregler, Öler, Druckluftaufbereitung, ISO 1219",
      "service unit, air preparation, filter regulator, FRL, filter, regulator, lubricator, ISO 1219",
      "unidad de mantenimiento, tratamiento de aire, filtro regulador, lubricador, ISO 1219",
      "gruppo trattamento aria, filtro regolatore, FRL, lubrificatore, ISO 1219",
      "unité de conditionnement, traitement de l'air, filtre-régulateur, FRL, lubrificateur, ISO 1219"),
    inline_pins(70, 30),
    [
        # the line through the unit
        line((0, 15), (7, 15)), line((19, 15), (25, 15)), line((45, 15), (51, 15), show="User.Lubricator=1"),
        line((45, 15), (70, 15), show="User.Lubricator=0"), line((63, 15), (70, 15), show="User.Lubricator=1"),
        # filter with water separator (the drain below)
        filter_(13, 15, 6), line((8.5, 12), (17.5, 12)), line((13, 9), (13, 7)), triangle_to((13, 4.5), (13, 7), 3.0),
        # pressure regulator: square, arrow through, spring above (adjustable), pilot from the outlet below
        rect(25, 7, 45, 23), flow((25, 15), (45, 15)),
        line((35, 23), (35, 23.6)), path([("M", 35, 23.6), ("L", 33.4, 24.4), ("L", 36.6, 25.2), ("L", 33.4, 26), ("L", 36.6, 26.8), ("L", 35, 27.6)]),
        adjustable(31, 22.5, 39.5, 29),
        dashed((41, 15), (41, 9), 1.2, 0.8), dashed((41, 9), (35, 9), 1.2, 0.8), line((35, 9), (35, 7)),
        # gauge on the outlet
        line((47.5, 15), (47.5, 21)), circle(47.5, 24, 3), flow((45.6, 22.1), (49.4, 25.9)),
        # lubricator
        diamond(57, 15, 6, show="User.Lubricator=1"), line((57, 10), (57, 20), show="User.Lubricator=1"),
        line((55.5, 18.2), (57, 20), (58.5, 18.2), show="User.Lubricator=1"),
        # the dash-dot outline of the assembly
        dashdot_rect(3, 2, 67, 29.5),
    ],
    text="top", choices=[LUB], kind="inline", categories="Fluid;Conditioning",
    comment="Wartungseinheit (ISO 1219-1, ausführliche Darstellung, Deutung der Anordnung): Filter mit Wasserabscheider\n"
            "und Handablass, Druckregelventil mit Feder (einstellbar) und Steuerleitung vom Ausgang, Manometer, Öler\n"
            "(Kontextmenü); strichpunktierte Baugruppengrenze.  Visio: keine eigene Zeile (Filter, Trockner/Öler).",
))

# ---------------------------------------------------------------- double-acting cylinder
CUSHION = Choice("Cushion", T("Endlagendämpfung", "Cushioning", "Amortiguación", "Ammortizzamento", "Amortissement"),
                 T("Dämpfung in den Endlagen: keine, fest oder einstellbar (ISO 1219-1)",
                   "Cushioning at the end positions: none, fixed or adjustable (ISO 1219-1)",
                   "Amortiguación en los finales de carrera: ninguna, fija o regulable (ISO 1219-1)",
                   "Ammortizzamento di fine corsa: nessuno, fisso o regolabile (ISO 1219-1)",
                   "Amortissement de fin de course : aucun, fixe ou réglable (ISO 1219-1)"),
                 [T("Keine", "None", "Ninguna", "Nessuno", "Aucun"),
                  T("Fest", "Fixed", "Fija", "Fisso", "Fixe"),
                  T("Einstellbar", "Adjustable", "Regulable", "Regolabile", "Réglable")], 0)
MAGNET = Choice("Magnet", T("Magnetkolben", "Magnetic piston", "Émbolo magnético", "Pistone magnetico", "Piston magnétique"),
                T("Ja: der Kolben trägt einen Magneten für Näherungsschalter", "Yes: the piston carries a magnet for proximity switches",
                  "Sí: el émbolo lleva un imán para detectores", "Sì: il pistone porta un magnete per sensori",
                  "Oui : le piston porte un aimant pour détecteurs"),
                None, 0, T("Magnetkolben", "Magnetic piston", "Émbolo magnético", "Pistone magnetico", "Piston magnétique"))


def cylinder_body(rod_both=False):
    """the barrel 40 x 15 mm on y 5 .. 20, the piston at x 10, the rod to x 50 (and to x 0 when
    through), the ports A (x 5) and B (x 35) at the bottom"""
    out = [rect(0, 5, 40, 20), line((10, 5), (10, 20)), line((10, 12.5), (50, 12.5)),
           line((5, 0), (5, 5)), line((35, 0), (35, 5))]
    if rod_both:
        out.append(line((-0.0, 12.5), (10, 12.5)))
    return out


def box(x0, y0, x1, y1, show=None):
    """a rectangle as lines (no fill)"""
    return line((x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0), show=show)


def cushions(show_fixed, show_adj):
    """cushion plungers on both sides of the piston; adjustable: an arrow across each port"""
    out = []
    for cond in (show_fixed, show_adj):
        out += [box(10, 10.5, 13, 14.5, show=cond), box(7, 10.5, 10, 14.5, show=cond)]
    out += [adjustable(2, 1, 8, 7.5, show=show_adj), adjustable(32, 1, 38, 7.5, show=show_adj)]
    return out


add(Sym(
    "Double-acting cylinder", "cylinder_double", 50, 20,
    T("Doppelt wirkender Zylinder", "Double-acting cylinder", "Cilindro de doble efecto", "Cilindro a doppio effetto", "Vérin double effet"),
    T("Doppelt wirkender Zylinder nach ISO 1219-1: Anschlüsse A und B unten; Endlagendämpfung und Magnetkolben wählen Sie im Kontextmenü.",
      "Double-acting cylinder to ISO 1219-1: ports A and B at the bottom; cushioning and magnetic piston are chosen in the context menu.",
      "Cilindro de doble efecto según ISO 1219-1: conexiones A y B abajo; la amortiguación y el émbolo magnético se eligen en el menú contextual.",
      "Cilindro a doppio effetto secondo ISO 1219-1: connessioni A e B in basso; ammortizzamento e pistone magnetico si scelgono nel menu contestuale.",
      "Vérin double effet selon l'ISO 1219-1 : orifices A et B en bas ; l'amortissement et le piston magnétique se choisissent dans le menu contextuel."),
    T("Zylinder, doppelt wirkend, Pneumatikzylinder, Hydraulikzylinder, Kolben, Kolbenstange, Antrieb, ISO 1219",
      "cylinder, double-acting, pneumatic cylinder, hydraulic cylinder, piston, rod, actuator, ISO 1219",
      "cilindro, doble efecto, cilindro neumático, cilindro hidráulico, émbolo, vástago, ISO 1219",
      "cilindro, doppio effetto, cilindro pneumatico, cilindro idraulico, pistone, stelo, ISO 1219",
      "vérin, double effet, vérin pneumatique, vérin hydraulique, piston, tige, ISO 1219"),
    [(5, 0, "D"), (35, 0, "D")],
    cylinder_body() + cushions("User.Cushion=1", "User.Cushion=2")
    + [rect(9.2, 5, 10.8, 7.5, kind="ink", show="User.Magnet=1"), rect(9.2, 17.5, 10.8, 20, kind="ink", show="User.Magnet=1")],
    text="top", choices=[CUSHION, MAGNET], categories="Fluid;Actuator",
    comment="Doppelt wirkender Zylinder (ISO 1219-1): Rohr 40 x 15 mm, Kolben bei x 10, Stange bis x 50; Anschlüsse A (x 5) und\n"
            "B (x 35) unten.  Dämpfung: Dämpfungskolben beidseits, einstellbar mit Pfeil über den Anschlüssen; Magnetkolben\n"
            "als volle Marken an den Kolbenenden (Deutung).  Visio: Doppelt wirkend, Dop.wirk. magn.",
))

# ---------------------------------------------------------------- single-acting cylinder
add(Sym(
    "Single-acting cylinder", "cylinder_single", 50, 20,
    T("Einfach wirkender Zylinder", "Single-acting cylinder", "Cilindro de simple efecto", "Cilindro a semplice effetto", "Vérin simple effet"),
    T("Einfach wirkender Zylinder nach ISO 1219-1 mit Federrückstellung: der Anschluss unten am Kolbenraum, die Feder im Stangenraum.",
      "Single-acting cylinder to ISO 1219-1 with spring return: the port at the bottom of the piston side, the spring on the rod side.",
      "Cilindro de simple efecto según ISO 1219-1 con retorno por resorte: la conexión abajo en la cámara del émbolo, el resorte en la del vástago.",
      "Cilindro a semplice effetto secondo ISO 1219-1 con ritorno a molla: la connessione in basso sulla camera del pistone, la molla sul lato stelo.",
      "Vérin simple effet selon l'ISO 1219-1 avec rappel par ressort : l'orifice en bas côté piston, le ressort côté tige."),
    T("Zylinder, einfach wirkend, Federrückstellung, Pneumatikzylinder, Kolben, ISO 1219",
      "cylinder, single-acting, spring return, pneumatic cylinder, piston, ISO 1219",
      "cilindro, simple efecto, retorno por resorte, cilindro neumático, ISO 1219",
      "cilindro, semplice effetto, ritorno a molla, cilindro pneumatico, ISO 1219",
      "vérin, simple effet, rappel par ressort, vérin pneumatique, ISO 1219"),
    [(5, 0, "D")],
    [rect(0, 5, 40, 20), line((10, 5), (10, 20)), line((10, 12.5), (50, 12.5)), line((5, 0), (5, 5)),
     spring_zz(10.5, 39.5, 16.5, 2.2, 5)],
    text="top", categories="Fluid;Actuator",
    comment="Einfach wirkender Zylinder (ISO 1219-1) mit Federrückstellung: Feder im Stangenraum über der Stange.\n"
            "Visio: Einfach wirkend.",
))

# ---------------------------------------------------------------- pump and motor
KIND = Choice("Kind", T("Art", "Kind", "Tipo", "Tipo", "Type"),
              T("Pumpe (Dreieck zeigt nach außen) oder Motor (Dreieck zeigt nach innen)",
                "Pump (the triangle points out) or motor (the triangle points in)",
                "Bomba (el triángulo apunta hacia fuera) o motor (apunta hacia dentro)",
                "Pompa (il triangolo punta verso l'esterno) o motore (verso l'interno)",
                "Pompe (le triangle pointe vers l'extérieur) ou moteur (vers l'intérieur)"),
              [T("Pumpe", "Pump", "Bomba", "Pompa", "Pompe"), T("Motor", "Motor", "Motor", "Motore", "Moteur")], 0)
VAR = Choice("Variable", T("Verstellbar", "Variable", "Variable", "Variabile", "Variable"),
             T("Ja: verstellbares Verdrängungsvolumen (Pfeil quer)", "Yes: variable displacement (an arrow across)",
               "Sí: cilindrada variable (flecha transversal)", "Sì: cilindrata variabile (freccia trasversale)",
               "Oui : cylindrée variable (flèche transversale)"),
             None, 0, T("Verstellbar", "Variable", "Variable", "Variabile", "Variable"))
BOTH = Choice("BothWays", T("Zwei Stromrichtungen", "Two flow directions", "Dos sentidos de flujo", "Due direzioni di flusso",
                            "Deux sens de débit"),
              T("Ja: Förderung in beide Richtungen (zwei Dreiecke)", "Yes: delivery in both directions (two triangles)",
                "Sí: caudal en ambos sentidos (dos triángulos)", "Sì: mandata nei due sensi (due triangoli)",
                "Oui : débit dans les deux sens (deux triangles)"),
              None, 0, T("Zwei Stromrichtungen", "Two flow directions", "Dos sentidos de flujo", "Due direzioni di flusso", "Deux sens de débit"))
MEDIUM_H = Choice(MEDIUM.name, MEDIUM.label, MEDIUM.prompt, MEDIUM.options, 1)


def energy(cx, cy, tip, base, w, show):
    return [triangle_to(tip, base, w, show=f"AND({show},User.Medium=0)"), triangle_to(tip, base, w, solid=True, show=f"AND({show},User.Medium=1)")]


add(Sym(
    "Pump or motor", "pump_motor", 30, 20,
    T("Pumpe oder Motor", "Pump or motor", "Bomba o motor", "Pompa o motore", "Pompe ou moteur"),
    T("Pumpe oder Motor nach ISO 1219-1 mit Antriebswelle: Art, Medium, Verstellbarkeit und Stromrichtungen im Kontextmenü.",
      "Pump or motor to ISO 1219-1 with drive shaft: kind, medium, variable displacement and flow directions in the context menu.",
      "Bomba o motor según ISO 1219-1 con eje: tipo, fluido, cilindrada variable y sentidos de flujo en el menú contextual.",
      "Pompa o motore secondo ISO 1219-1 con albero: tipo, fluido, cilindrata variabile e direzioni di flusso nel menu contestuale.",
      "Pompe ou moteur selon l'ISO 1219-1 avec arbre : type, fluide, cylindrée variable et sens de débit dans le menu contextuel."),
    T("Pumpe, Hydropumpe, Motor, Hydromotor, Druckluftmotor, Verdichter, Konstantpumpe, Verstellpumpe, ISO 1219",
      "pump, hydraulic pump, motor, hydraulic motor, air motor, compressor, fixed pump, variable pump, ISO 1219",
      "bomba, bomba hidráulica, motor, motor hidráulico, motor neumático, compresor, ISO 1219",
      "pompa, pompa idraulica, motore, motore idraulico, motore pneumatico, compressore, ISO 1219",
      "pompe, pompe hydraulique, moteur, moteur hydraulique, moteur pneumatique, compresseur, ISO 1219"),
    [(20, 0, "D"), (20, 20, "U")],
    [circle(20, 10, 10), line((0, 9.2), (10, 9.2)), line((0, 10.8), (10, 10.8)),
     energy(0, 0, (20, 20), (20, 15.4), 5.2, "User.Kind=0"), energy(0, 0, (20, 14.8), (20, 19.4), 5.2, "User.Kind=1"),
     energy(0, 0, (20, 0), (20, 4.6), 5.2, "AND(User.Kind=0,User.BothWays=1)"), energy(0, 0, (20, 5.2), (20, 0.6), 5.2, "AND(User.Kind=1,User.BothWays=1)"),
     adjustable(12, 2, 28.5, 18.5, show="User.Variable=1")],
    text="right", choices=[KIND, MEDIUM_H, VAR, BOTH], categories="Fluid;Pump",
    comment="Pumpe oder Motor (ISO 1219-1): Kreis Ø 20 mm, Energiedreieck am Rand (Pumpe nach außen, Motor nach innen),\n"
            "Antriebswelle als Doppellinie nach links, Anschlüsse oben und unten.  Visio: Pumpe/Mo… (einfach), Pumpe/Motor 1 / 2,\n"
            "Luftkompre… (Pumpe pneumatisch).",
))

# ---------------------------------------------------------------- filter
add(Sym(
    "Filter", "filter", 20, 20,
    T("Filter", "Filter", "Filtro", "Filtro", "Filtre"),
    T("Filter nach ISO 1219-1: Raute mit dem Filtereinsatz quer zur Strömung; setzt sich in die Leitung, auf die er fällt.",
      "Filter to ISO 1219-1: a diamond with the filter element across the flow; sits in the line it is dropped on.",
      "Filtro según ISO 1219-1: rombo con el elemento filtrante transversal al flujo; se inserta en la línea sobre la que cae.",
      "Filtro secondo ISO 1219-1: rombo con l'elemento filtrante trasversale al flusso; si inserisce nella linea su cui cade.",
      "Filtre selon l'ISO 1219-1 : losange avec l'élément filtrant en travers du flux ; s'insère dans la ligne où il est déposé."),
    T("Filter, Druckluftfilter, Ölfilter, Sieb, Aufbereitung, ISO 1219",
      "filter, air filter, oil filter, strainer, conditioning, ISO 1219",
      "filtro, filtro de aire, filtro de aceite, tamiz, ISO 1219",
      "filtro, filtro aria, filtro olio, setaccio, ISO 1219",
      "filtre, filtre à air, filtre à huile, crépine, ISO 1219"),
    inline_pins(20, 20), filter_(10, 10, 10), text="top", kind="inline", categories="Fluid;Conditioning",
    comment="Filter (ISO 1219-1): Raute 20 x 20 mm, Filtereinsatz gestrichelt quer zur Strömung.  Visio: Filter.",
))

# ---------------------------------------------------------------- silencer
add(Sym(
    "Silencer", "silencer", 10, 10,
    T("Schalldämpfer", "Silencer", "Silenciador", "Silenziatore", "Silencieux"),
    T("Schalldämpfer nach ISO 1219-1 an einer Entlüftung: der Anschluss oben.",
      "Silencer to ISO 1219-1 at an exhaust port: the port at the top.",
      "Silenciador según ISO 1219-1 en un escape: la conexión arriba.",
      "Silenziatore secondo ISO 1219-1 su uno scarico: la connessione in alto.",
      "Silencieux selon l'ISO 1219-1 sur un échappement : l'orifice en haut."),
    T("Schalldämpfer, Abluft, Entlüftung, Auslass, Pneumatik, ISO 1219",
      "silencer, muffler, exhaust, vent, pneumatics, ISO 1219",
      "silenciador, escape, purga, neumática, ISO 1219",
      "silenziatore, scarico, sfiato, pneumatica, ISO 1219",
      "silencieux, échappement, purge, pneumatique, ISO 1219"),
    [(5, 10, "U")],
    [line((5, 10), (5, 7)), rect(2, 1, 8, 7), line((2.8, 5.4), (7.2, 5.4)), line((2.8, 4), (7.2, 4)), line((2.8, 2.6), (7.2, 2.6))],
    text="right", categories="Fluid;Conditioning",
    comment="Schalldämpfer (ISO 1219-1): Rechteck 6 x 6 mm am Anschluss mit drei Querstrichen (Deutung).\n"
            "Visio: Belüftungss…",
))

# ---------------------------------------------------------------- pressure gauge
add(Sym(
    "Pressure gauge", "pressure_gauge", 10, 10,
    T("Manometer", "Pressure gauge", "Manómetro", "Manometro", "Manomètre"),
    T("Manometer (Druckanzeige) nach ISO 1219-1: Kreis mit Zeigerpfeil, der Anschluss unten.",
      "Pressure gauge to ISO 1219-1: a circle with the pointer arrow, the port at the bottom.",
      "Manómetro según ISO 1219-1: círculo con la flecha indicadora, la conexión abajo.",
      "Manometro secondo ISO 1219-1: cerchio con la freccia indicatrice, la connessione in basso.",
      "Manomètre selon l'ISO 1219-1 : cercle avec la flèche indicatrice, l'orifice en bas."),
    T("Manometer, Druckanzeige, Druckmesser, Messgerät, ISO 1219",
      "pressure gauge, manometer, pressure indicator, gauge, ISO 1219",
      "manómetro, indicador de presión, instrumento, ISO 1219",
      "manometro, indicatore di pressione, strumento, ISO 1219",
      "manomètre, indicateur de pression, instrument, ISO 1219"),
    [(5, 0, "D")],
    [line((5, 0), (5, 2)), circle(5, 6, 4), flow((2.6, 3.6), (7.4, 8.4))],
    text="right", categories="Fluid;Measuring",
    comment="Manometer (ISO 1219-1): Kreis Ø 8 mm mit Pfeil schräg, Anschluss unten.  Visio: Druckmess…",
))

# ---------------------------------------------------------------- tank
add(Sym(
    "Tank", "tank", 20, 10,
    T("Behälter, belüftet", "Vented tank", "Depósito abierto", "Serbatoio aperto", "Réservoir à l'air libre"),
    T("Hydraulikbehälter mit Atmosphärendruck nach ISO 1219-1: die Leitung kommt von oben.",
      "Hydraulic tank at atmospheric pressure to ISO 1219-1: the line enters from above.",
      "Depósito hidráulico a presión atmosférica según ISO 1219-1: la línea entra por arriba.",
      "Serbatoio idraulico a pressione atmosferica secondo ISO 1219-1: la linea entra dall'alto.",
      "Réservoir hydraulique à la pression atmosphérique selon l'ISO 1219-1 : la ligne entre par le haut."),
    T("Behälter, Tank, Ölbehälter, Rücklauf, Hydraulik, ISO 1219",
      "tank, reservoir, oil tank, return, hydraulics, ISO 1219",
      "depósito, tanque, retorno, hidráulica, ISO 1219",
      "serbatoio, tanica, ritorno, oleodinamica, ISO 1219",
      "réservoir, bâche, retour, hydraulique, ISO 1219"),
    [(10, 10, "U")],
    [path([("M", 0, 8), ("L", 0, 0), ("L", 20, 0), ("L", 20, 8)]), line((10, 10), (10, 2))],
    text="right", categories="Fluid;Tank",
    comment="Behälter belüftet (ISO 1219-1): offenes Rechteck 20 x 8 mm, die Leitung endet unter dem Spiegel.\n"
            "Visio: Belüfteter Behälter, Abfluss.",
))

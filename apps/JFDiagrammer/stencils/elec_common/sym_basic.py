# sym_basic.py -- (JD30) the symbols of "Grundlegende Elemente (Elektro)" (stencils/elec_basic,
# SH-061) for make_electrical.py: IEC 60617 in its DIN EN form (F14), drawn anew.  Coordinates in
# mm inside the box (x right, y up); boxes multiples of 10 mm, terminals on the 5 mm grid.
# Reference numbers are the IEC 60617 (DIN EN 60617) symbol numbers the drawing follows.

from make_electrical import (T, Sym, Choice, line, rect, circle, ink, arrow, arrowhead, plus, minus, arc, humps, path)

SYMBOLS = []


def add(s):
    SYMBOLS.append(s)
    return s


# leads of a two-terminal symbol on the line y=5 of a 20 x 10 box, from the edges to x0 and x1
def leads(x0, x1, y=5, w=20):
    return [line((0, y), (x0, y)), line((x1, y), (w, y))]


TWO = [(0, 5, "L"), (20, 5, "R")]

# ---------------------------------------------------------------- resistor (04-01-01, -03, -07, -04)
add(Sym(
    "Resistor", "resistor", 20, 10,
    T("Widerstand", "Resistor", "Resistencia", "Resistore", "Résistance"),
    T("Widerstand nach IEC 60617: ein Rechteck zwischen zwei Anschlüssen; auch einstellbar, als Potentiometer oder Trimmer.",
      "Resistor to IEC 60617: a rectangle between two terminals; also variable, as a potentiometer or a preset.",
      "Resistencia según IEC 60617: un rectángulo entre dos terminales; también variable, potenciómetro o ajustable.",
      "Resistore secondo IEC 60617: un rettangolo tra due terminali; anche variabile, potenziometro o trimmer.",
      "Résistance selon la CEI 60617 : un rectangle entre deux bornes ; aussi variable, potentiomètre ou ajustable."),
    T("Widerstand, Festwiderstand, Potentiometer, Trimmer, einstellbar, Ohm, IEC 60617",
      "resistor, fixed resistor, potentiometer, preset, trimmer, variable, ohm, IEC 60617",
      "resistencia, resistor, potenciómetro, ajustable, trimmer, variable, ohmio, IEC 60617",
      "resistore, resistenza, potenziometro, trimmer, variabile, ohm, IEC 60617",
      "résistance, résistor, potentiomètre, ajustable, variable, ohm, CEI 60617"),
    TWO + [("raw", "IF(User.Type=2,Width*0.5,0)", "IF(User.Type=2,Height,Height*0.5)", "IF(User.Type=2,0,1)", "IF(User.Type=2,-1,0)")],
    [leads(5, 15), rect(5, 3, 15, 7),
     arrow((5.5, 0.5), (14.5, 9.5), show="User.Type=1"),
     arrow((10, 10), (10, 7), show="User.Type=2"),
     line((6.5, 1.5), (13.5, 8.5), show="User.Type=3"), line((12.65, 9.35), (14.35, 7.65), show="User.Type=3")],
    choices=[Choice("Type", T("Art", "Kind", "Tipo", "Tipo", "Type"),
                    T("Fest, einstellbar, Potentiometer (mit Schleifer) oder Trimmer", "Fixed, variable, potentiometer (with a wiper) or preset",
                      "Fija, variable, potenciómetro (con cursor) o ajustable", "Fissa, variabile, potenziometro (con cursore) o trimmer",
                      "Fixe, variable, potentiomètre (avec curseur) ou ajustable"),
                    [T("Festwiderstand", "Fixed", "Fija", "Fissa", "Fixe"),
                     T("Einstellbar", "Variable", "Variable", "Variabile", "Variable"),
                     T("Potentiometer", "Potentiometer", "Potenciómetro", "Potenziometro", "Potentiomètre"),
                     T("Trimmer", "Preset", "Ajustable", "Trimmer", "Ajustable")])],
    comment="Widerstand (IEC 60617 04-01-01): Rechteck 10 x 4 mm mit Anschlüssen links und rechts.  Art im\n"
            "Kontextmenü: einstellbar (Pfeil schräg durch, 04-01-03), Potentiometer (Schleifer von oben, 04-01-07;\n"
            "sein dritter Verbindungspunkt oben, sonst auf dem linken Anschluss), Trimmer (schräg mit Querstrich,\n"
            "04-01-04).",
))

# ---------------------------------------------------------------- capacitor (04-02-01, -05, -07)
add(Sym(
    "Capacitor", "capacitor", 20, 10,
    T("Kondensator", "Capacitor", "Condensador", "Condensatore", "Condensateur"),
    T("Kondensator nach IEC 60617: zwei parallele Platten; auch gepolt (Elektrolyt) oder einstellbar.",
      "Capacitor to IEC 60617: two parallel plates; also polarized (electrolytic) or variable.",
      "Condensador según IEC 60617: dos placas paralelas; también polarizado (electrolítico) o variable.",
      "Condensatore secondo IEC 60617: due armature parallele; anche polarizzato (elettrolitico) o variabile.",
      "Condensateur selon la CEI 60617 : deux armatures parallèles ; aussi polarisé (électrolytique) ou variable."),
    T("Kondensator, Kapazität, Elko, gepolt, Elektrolytkondensator, Drehkondensator, Farad, IEC 60617",
      "capacitor, capacitance, electrolytic, polarized, variable capacitor, farad, IEC 60617",
      "condensador, capacitancia, electrolítico, polarizado, variable, faradio, IEC 60617",
      "condensatore, capacità, elettrolitico, polarizzato, variabile, farad, IEC 60617",
      "condensateur, capacité, électrolytique, polarisé, variable, farad, CEI 60617"),
    TWO,
    [line((0, 5), (9, 5)), line((9, 1.5), (9, 8.5)),
     line((11, 5), (20, 5), show="User.Type<>1"), line((11, 1.5), (11, 8.5), show="User.Type<>1"),
     rect(11, 1.5, 12.25, 8.5, show="User.Type=1"), line((12.25, 5), (20, 5), show="User.Type=1"),
     plus(6.5, 8, 0.9, show="User.Type=1"),
     arrow((5, 0.5), (15, 9.5), show="User.Type=2")],
    choices=[Choice("Type", T("Art", "Kind", "Tipo", "Tipo", "Type"),
                    T("Fest, gepolt (Elektrolyt) oder einstellbar", "Fixed, polarized (electrolytic) or variable",
                      "Fijo, polarizado (electrolítico) o variable", "Fisso, polarizzato (elettrolitico) o variabile",
                      "Fixe, polarisé (électrolytique) ou variable"),
                    [T("Fest", "Fixed", "Fijo", "Fisso", "Fixe"),
                     T("Gepolt", "Polarized", "Polarizado", "Polarizzato", "Polarisé"),
                     T("Einstellbar", "Variable", "Variable", "Variabile", "Variable")])],
    comment="Kondensator (IEC 60617 04-02-01): zwei Platten 7 mm, Abstand 2 mm.  Art im Kontextmenü: gepolt\n"
            "(04-02-05, Pluszeichen an der positiven Platte, die negative als schmales Rechteck) und einstellbar\n"
            "(Pfeil schräg durch, 04-02-07).",
))

# ---------------------------------------------------------------- inductor (04-03-01, -02, -03)
add(Sym(
    "Inductor", "inductor", 20, 10,
    T("Spule", "Inductor", "Bobina", "Induttore", "Bobine"),
    T("Spule (Induktivität, Wicklung) nach IEC 60617: vier Bögen; auch mit Magnetkern oder Kern mit Luftspalt.",
      "Inductor (winding, choke) to IEC 60617: four arcs; also with a magnetic core or a core with an air gap.",
      "Bobina (inductancia, devanado) según IEC 60617: cuatro arcos; también con núcleo magnético o con entrehierro.",
      "Induttore (avvolgimento, bobina) secondo IEC 60617: quattro archi; anche con nucleo magnetico o con traferro.",
      "Bobine (inductance, enroulement) selon la CEI 60617 : quatre arcs ; aussi avec noyau magnétique ou entrefer."),
    T("Spule, Induktivität, Wicklung, Drossel, Magnetkern, Eisenkern, Luftspalt, Henry, IEC 60617",
      "inductor, inductance, winding, coil, choke, magnetic core, iron core, air gap, henry, IEC 60617",
      "bobina, inductancia, inductor, devanado, núcleo magnético, entrehierro, henrio, IEC 60617",
      "induttore, induttanza, bobina, avvolgimento, nucleo magnetico, traferro, henry, IEC 60617",
      "bobine, inductance, inductance propre, enroulement, self, noyau magnétique, entrefer, henry, CEI 60617"),
    TWO,
    [leads(4, 16), humps(4, 16, 5, 4),
     line((4, 8), (16, 8), show="User.Core=1"),
     line((4, 8), (9.25, 8), show="User.Core=2"), line((10.75, 8), (16, 8), show="User.Core=2")],
    choices=[Choice("Core", T("Kern", "Core", "Núcleo", "Nucleo", "Noyau"),
                    T("Ohne Kern, mit Magnetkern oder mit Luftspalt im Kern", "Without a core, with a magnetic core or a core with an air gap",
                      "Sin núcleo, con núcleo magnético o con entrehierro", "Senza nucleo, con nucleo magnetico o con traferro",
                      "Sans noyau, avec noyau magnétique ou avec entrefer"),
                    [T("Ohne Kern", "Air core", "Sin núcleo", "Senza nucleo", "Sans noyau"),
                     T("Magnetkern", "Magnetic core", "Núcleo magnético", "Nucleo magnetico", "Noyau magnétique"),
                     T("Kern mit Luftspalt", "Core with air gap", "Núcleo con entrehierro", "Nucleo con traferro", "Noyau avec entrefer")])],
    comment="Spule (IEC 60617 04-03-01): vier Halbkreise je 3 mm.  Kern im Kontextmenü: Magnetkern als Linie\n"
            "über der Wicklung (04-03-02), mit Luftspalt unterbrochen (04-03-03).",
))

# ---------------------------------------------------------------- sources (02-16-01, -02)
SRC = T("Quelle", "Source", "Fuente", "Sorgente", "Source")
add(Sym(
    "AC source", "ac_source", 20, 10,
    T("Wechselspannungsquelle", "AC source", "Fuente de corriente alterna", "Sorgente in corrente alternata", "Source de courant alternatif"),
    T("Wechselspannungsquelle: ein Kreis mit Sinuslinie (IEC 60617).", "AC source: a circle with a sine line (IEC 60617).",
      "Fuente de corriente alterna: un círculo con una línea sinusoidal (IEC 60617).",
      "Sorgente in corrente alternata: un cerchio con una sinusoide (IEC 60617).",
      "Source de courant alternatif : un cercle avec une sinusoïde (CEI 60617)."),
    T("Wechselspannung, Wechselstrom, Quelle, Generator, Sinus, AC, IEC 60617",
      "alternating current, AC, source, generator, sine, voltage, IEC 60617",
      "corriente alterna, CA, fuente, generador, seno, tensión, IEC 60617",
      "corrente alternata, CA, sorgente, generatore, sinusoide, tensione, IEC 60617",
      "courant alternatif, CA, source, générateur, sinus, tension, CEI 60617"),
    TWO,
    [circle(10, 5, 4), leads(6, 14), path([("M", 7.6, 5), ("A", 10, 5, 8.8, 6.3), ("A", 12.4, 5, 11.2, 3.7)])],
    comment="Wechselspannungsquelle: Kreis 8 mm mit der Sinuslinie (Wechselstrom, IEC 60617 02-02-04) innen.",
))

add(Sym(
    "DC source", "dc_source", 20, 10,
    T("Gleichspannungsquelle", "DC source", "Fuente de corriente continua", "Sorgente in corrente continua", "Source de courant continu"),
    T("Gleichspannungsquelle: ein Kreis, das Pluszeichen am positiven Pol (IEC 60617).", "DC source: a circle, the plus sign at the positive pole (IEC 60617).",
      "Fuente de corriente continua: un círculo, el signo más en el polo positivo (IEC 60617).",
      "Sorgente in corrente continua: un cerchio, il segno più sul polo positivo (IEC 60617).",
      "Source de courant continu : un cercle, le signe plus au pôle positif (CEI 60617)."),
    T("Gleichspannung, Gleichstrom, Quelle, Spannungsquelle, Netzteil, DC, Polarität, IEC 60617",
      "direct current, DC, source, voltage source, power supply, polarity, IEC 60617",
      "corriente continua, CC, fuente, fuente de tensión, alimentación, polaridad, IEC 60617",
      "corrente continua, CC, sorgente, sorgente di tensione, alimentatore, polarità, IEC 60617",
      "courant continu, CC, source, source de tension, alimentation, polarité, CEI 60617"),
    TWO,
    [circle(10, 5, 4), leads(6, 14), plus(8, 5, 1.1)],
    comment="Gleichspannungsquelle: Kreis 8 mm, innen das Pluszeichen am positiven (linken) Pol\n"
            "(Polarität, IEC 60617 02-02-07); ein Minuszeichen stünde im gedrehten Symbol als Strich da.",
))

add(Sym(
    "Ideal source", "ideal_source", 20, 10,
    T("Ideale Quelle", "Ideal source", "Fuente ideal", "Sorgente ideale", "Source idéale"),
    T("Ideale Spannungsquelle (Strich durch den Kreis) oder ideale Stromquelle (Strich quer) nach IEC 60617.",
      "Ideal voltage source (line through the circle) or ideal current source (line across) to IEC 60617.",
      "Fuente ideal de tensión (línea a través del círculo) o de corriente (línea transversal) según IEC 60617.",
      "Sorgente ideale di tensione (linea attraverso il cerchio) o di corrente (linea trasversale) secondo IEC 60617.",
      "Source idéale de tension (trait à travers le cercle) ou de courant (trait en travers) selon la CEI 60617."),
    T("ideale Quelle, Spannungsquelle, Stromquelle, Ersatzschaltbild, IEC 60617",
      "ideal source, voltage source, current source, equivalent circuit, IEC 60617",
      "fuente ideal, fuente de tensión, fuente de corriente, circuito equivalente, IEC 60617",
      "sorgente ideale, sorgente di tensione, sorgente di corrente, circuito equivalente, IEC 60617",
      "source idéale, source de tension, source de courant, schéma équivalent, CEI 60617"),
    TWO,
    [circle(10, 5, 4), leads(6, 14), line((6, 5), (14, 5), show="User.Type=0"), line((10, 1), (10, 9), show="User.Type=1")],
    choices=[Choice("Type", T("Art", "Kind", "Tipo", "Tipo", "Type"),
                    T("Spannungsquelle oder Stromquelle", "Voltage source or current source", "Fuente de tensión o de corriente",
                      "Sorgente di tensione o di corrente", "Source de tension ou de courant"),
                    [T("Spannungsquelle", "Voltage source", "Fuente de tensión", "Sorgente di tensione", "Source de tension"),
                     T("Stromquelle", "Current source", "Fuente de corriente", "Sorgente di corrente", "Source de courant")])],
    comment="Ideale Quelle: Spannungsquelle (IEC 60617 02-16-02, Leitung durch den Kreis) oder Stromquelle\n"
            "(02-16-01, Strich quer zur Leitung), wählbar im Kontextmenü.",
))

# ---------------------------------------------------------------- ground (02-15-01)
add(Sym(
    "Ground", "ground", 10, 10,
    T("Erde", "Earth", "Tierra", "Terra", "Terre"),
    T("Erde (Erdung) nach IEC 60617: drei kürzer werdende Striche.", "Earth (ground) to IEC 60617: three bars getting shorter.",
      "Tierra (puesta a tierra) según IEC 60617: tres barras cada vez más cortas.",
      "Terra (messa a terra) secondo IEC 60617: tre barre sempre più corte.",
      "Terre (mise à la terre) selon la CEI 60617 : trois barres de plus en plus courtes."),
    T("Erde, Erdung, Masse, Bezugspotential, Ground, IEC 60617",
      "earth, ground, grounding, reference potential, IEC 60617",
      "tierra, puesta a tierra, masa, potencial de referencia, IEC 60617",
      "terra, messa a terra, massa, potenziale di riferimento, IEC 60617",
      "terre, mise à la terre, masse, potentiel de référence, CEI 60617"),
    [(5, 10, "U")],
    [line((5, 10), (5, 5)), line((1, 5), (9, 5)), line((2.5, 3.5), (7.5, 3.5)), line((4, 2), (6, 2))],
    text="right",
    comment="Erde (IEC 60617 02-15-01): Anschluss oben, drei Striche 8, 5 und 2 mm.",
))

# ---------------------------------------------------------------- cell (06-15-01)
POL = Choice("Polarity", T("Polarität", "Polarity", "Polaridad", "Polarità", "Polarité"),
             T("Pluszeichen am positiven Pol", "Plus sign at the positive pole", "Signo más en el polo positivo",
               "Segno più sul polo positivo", "Signe plus au pôle positif"),
             None, 0, T("Polarität anzeigen", "Show polarity", "Mostrar polaridad", "Mostra polarità", "Afficher la polarité"))
add(Sym(
    "Accumulator", "accumulator", 20, 10,
    T("Akkumulator", "Accumulator", "Acumulador", "Accumulatore", "Accumulateur"),
    T("Galvanische Zelle (Akkumulator) nach IEC 60617: lange Platte positiv, kurze dicke Platte negativ.",
      "Galvanic cell (accumulator) to IEC 60617: long plate positive, short thick plate negative.",
      "Célula galvánica (acumulador) según IEC 60617: placa larga positiva, placa corta y gruesa negativa.",
      "Cella galvanica (accumulatore) secondo IEC 60617: armatura lunga positiva, corta e spessa negativa.",
      "Élément galvanique (accumulateur) selon la CEI 60617 : plaque longue positive, plaque courte et épaisse négative."),
    T("Akkumulator, Akku, Zelle, Batterie, galvanisches Element, Primärzelle, IEC 60617",
      "accumulator, cell, battery, galvanic cell, primary cell, secondary cell, IEC 60617",
      "acumulador, célula, pila, batería, elemento galvánico, IEC 60617",
      "accumulatore, cella, pila, batteria, elemento galvanico, IEC 60617",
      "accumulateur, élément, pile, batterie, élément galvanique, CEI 60617"),
    TWO,
    [line((0, 5), (9, 5)), line((9, 1), (9, 9)), ink((10.6, 3), (11.4, 3), (11.4, 7), (10.6, 7)), line((11.4, 5), (20, 5)),
     plus(6.5, 8, 0.9, show="User.Polarity=1")],
    choices=[POL],
    comment="Akkumulator, galvanische Zelle (IEC 60617 06-15-01): lange dünne Platte (positiv), kurze dicke\n"
            "Platte (negativ, im Teil Ink).  Polarität (Pluszeichen) im Kontextmenü.",
))

# ---------------------------------------------------------------- lamp (08-10-01)
add(Sym(
    "Lamp", "lamp", 20, 10,
    T("Lampe", "Lamp", "Lámpara", "Lampada", "Lampe"),
    T("Lampe, Leuchtmelder nach IEC 60617: ein Kreis mit Kreuz.", "Lamp, signal lamp to IEC 60617: a circle with a cross.",
      "Lámpara, piloto de señalización según IEC 60617: un círculo con una cruz.",
      "Lampada, spia di segnalazione secondo IEC 60617: un cerchio con una croce.",
      "Lampe, voyant selon la CEI 60617 : un cercle avec une croix."),
    T("Lampe, Leuchte, Glühlampe, Leuchtmelder, Signallampe, Licht, IEC 60617",
      "lamp, light, bulb, signal lamp, indicator lamp, IEC 60617",
      "lámpara, luz, bombilla, piloto, lámpara de señalización, IEC 60617",
      "lampada, luce, lampadina, spia, lampada di segnalazione, IEC 60617",
      "lampe, lumière, ampoule, voyant, lampe de signalisation, CEI 60617"),
    TWO,
    [circle(10, 5, 4), leads(6, 14), line((7.17, 2.17), (12.83, 7.83)), line((7.17, 7.83), (12.83, 2.17))],
    comment="Lampe (IEC 60617 08-10-01): Kreis 8 mm mit Kreuz unter 45 Grad.",
))

# ---------------------------------------------------------------- fuse (07-21-01)
add(Sym(
    "Fuse", "fuse", 20, 10,
    T("Sicherung", "Fuse", "Fusible", "Fusibile", "Fusible"),
    T("Schmelzsicherung nach IEC 60617: ein Rechteck, durch das die Leitung führt.", "Fuse to IEC 60617: a rectangle with the line passing through.",
      "Fusible según IEC 60617: un rectángulo atravesado por la línea.", "Fusibile secondo IEC 60617: un rettangolo attraversato dalla linea.",
      "Fusible selon la CEI 60617 : un rectangle traversé par la ligne."),
    T("Sicherung, Schmelzsicherung, Feinsicherung, Überstromschutz, IEC 60617",
      "fuse, fuse link, overcurrent protection, cartridge fuse, IEC 60617",
      "fusible, cartucho fusible, protección contra sobrecorriente, IEC 60617",
      "fusibile, cartuccia fusibile, protezione da sovracorrente, IEC 60617",
      "fusible, cartouche fusible, protection contre les surintensités, CEI 60617"),
    TWO,
    [rect(5, 3, 15, 7), line((0, 5), (20, 5))],
    comment="Sicherung (IEC 60617 07-21-01): Rechteck 10 x 4 mm, die Leitung läuft durch.",
))

# ---------------------------------------------------------------- antenna (10-04-01)
add(Sym(
    "Antenna", "antenna", 10, 20,
    T("Antenne", "Antenna", "Antena", "Antenna", "Antenne"),
    T("Antenne nach IEC 60617: ein senkrechter Strich mit zwei schrägen Armen.", "Antenna to IEC 60617: a vertical line with two slanted arms.",
      "Antena según IEC 60617: una línea vertical con dos brazos inclinados.", "Antenna secondo IEC 60617: una linea verticale con due bracci inclinati.",
      "Antenne selon la CEI 60617 : un trait vertical avec deux bras inclinés."),
    T("Antenne, Funk, Empfang, Sender, Stabantenne, IEC 60617",
      "antenna, aerial, radio, receiver, transmitter, IEC 60617",
      "antena, radio, recepción, emisor, IEC 60617",
      "antenna, radio, ricezione, trasmettitore, IEC 60617",
      "antenne, radio, réception, émetteur, CEI 60617"),
    [(5, 0, "D")],
    [line((5, 0), (5, 20)), line((1, 20), (5, 12), (9, 20))],
    text="right",
    comment="Antenne (IEC 60617 10-04-01): Anschluss unten, oben zwei Arme.",
))

# ---------------------------------------------------------------- wire and junction (own additions)
add(Sym(
    "Wire", "wire", 20, 10,
    T("Leitung", "Wire", "Conductor", "Conduttore", "Conducteur"),
    T("Leitung: ein Verbinder ohne Pfeilspitzen; kleben Sie die Enden an die Anschlüsse der Symbole.",
      "Wire: a connector without arrowheads; glue its ends to the symbols' terminals.",
      "Conductor: un conector sin puntas de flecha; pegue sus extremos a los terminales de los símbolos.",
      "Conduttore: un connettore senza punte di freccia; incollane le estremità ai terminali dei simboli.",
      "Conducteur : un connecteur sans pointes de flèche ; collez ses extrémités aux bornes des symboles."),
    T("Leitung, Draht, Verbindung, Verbinder, Kabel, Schaltplan",
      "wire, conductor, connection, connector, cable, schematic",
      "conductor, hilo, conexión, conector, cable, esquema",
      "conduttore, filo, collegamento, connettore, cavo, schema",
      "conducteur, fil, liaison, connecteur, câble, schéma"),
    [], [], kind="wire", objtype=0,
    comment="Leitung (eigene Ergänzung): ein dynamischer Verbinder wie der aus Verbinder, aber ohne\n"
            "Linienenden und in der Linie der Symbole (Verbinder-Liste, Stil 2, Variantenfarbe).",
))

add(Sym(
    "Junction", "junction", 10, 10,
    T("Verbindungsstelle", "Junction", "Unión", "Giunzione", "Jonction"),
    T("Verbindungsstelle (Abzweig) nach IEC 60617: ein Punkt, an dem Leitungen enden.",
      "Junction (branch) to IEC 60617: a dot where wires end.",
      "Unión (derivación) según IEC 60617: un punto en el que terminan los conductores.",
      "Giunzione (derivazione) secondo IEC 60617: un punto in cui terminano i conduttori.",
      "Jonction (dérivation) selon la CEI 60617 : un point où aboutissent les conducteurs."),
    T("Verbindungsstelle, Abzweig, Knoten, Punkt, Verbindung, IEC 60617",
      "junction, branch, node, dot, connection, IEC 60617",
      "unión, derivación, nodo, punto, conexión, IEC 60617",
      "giunzione, derivazione, nodo, punto, collegamento, IEC 60617",
      "jonction, dérivation, nœud, point, connexion, CEI 60617"),
    [(5, 5, "C")],
    [circle(5, 5, 0.9)],
    kind="junction", objtype=0, text="right",
    comment="Verbindungsstelle (IEC 60617 03-02-02, eigene Ergänzung der Schablone): ein Punkt 1,8 mm in\n"
            "der Linienfarbe mitten im Kasten 10 x 10 mm, ein Verbindungspunkt in der Mitte.",
))

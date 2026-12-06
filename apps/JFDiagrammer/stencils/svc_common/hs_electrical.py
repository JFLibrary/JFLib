# hs_electrical.py -- (JD44) the installation symbols of Visio's "Elektrik und Telekommunikation" (SH-175)
# that Elektro-Hausinstallation (SH-E03, make_install.py, JD31) does not have yet, drawn with
# make_install's helpers and rules: sizes on paper, the wall at the bottom of the box (connection
# point "Wand" in the middle of the bottom edge), pure line symbols in the design's line colour.
# First part (probe sheet).  The forms after DIN EN 60617-11 as far as known without the norm's
# text; each comment says "Deutung" where the form is an interpretation.

import math

from make_install import symbol, kw, more_kw, path, fpoly, pt, dot, tube, lever, LIGHT_MORE_KW
from plans_common import ellipse, rect, seg, moveto, lineto

SYMBOLS = []

INSTALL_KW = kw("Elektro, Installation, Installationsplan, DIN EN 60617-11", "electrical, installation, installation plan",
                "eléctrico, instalación, plano de instalación", "elettrico, impianto, schema di installazione",
                "électrique, installation, plan d'installation")


def recessed_light():
    m = symbol("recessed_light", "Recessed luminaire",
               kw("Einbauleuchte", "Recessed luminaire", "Luminaria empotrada", "Apparecchio da incasso", "Luminaire encastré"),
               kw("Einbauleuchte (Deckeneinbau): die Leuchte im Quadrat, nach DIN EN 60617-11.",
                  "Recessed luminaire (ceiling): the luminaire in a square, after DIN EN 60617-11.",
                  "Luminaria empotrada (techo): la luminaria en un cuadrado, según DIN EN 60617-11.",
                  "Apparecchio da incasso (soffitto): l'apparecchio in un quadrato, secondo DIN EN 60617-11.",
                  "Luminaire encastré (plafond) : le luminaire dans un carré, selon DIN EN 60617-11."),
               more_kw(kw("Einbauleuchte, Downlight, Deckenleuchte", "recessed luminaire, downlight, ceiling light", "empotrada, downlight",
                          "incasso, downlight", "encastré, downlight"), LIGHT_MORE_KW),
               "Einbauleuchte (SH-175, Visio: Eingelassene Deckenleuchte): Kreis mit Kreuz im Quadrat (Deutung).", w=8, h=8)
    m.geom(rect("0", "0", "Width", "Height"), nofill=True, comment="Quadrat")
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.36", "Height*0.36")], nofill=True, comment="Kreis")
    d = "0.2546"
    m.geom(seg(f"Width*(0.5-{d})", f"Height*(0.5-{d})", f"Width*(0.5+{d})", f"Height*(0.5+{d})")
           + seg(f"Width*(0.5-{d})", f"Height*(0.5+{d})", f"Width*(0.5+{d})", f"Height*(0.5-{d})"), nofill=True, comment="Kreuz")
    return m


def light_strip():
    m = symbol("light_strip", "Light strip",
               kw("Lichtband", "Light strip", "Línea de luz", "Linea luminosa", "Ligne lumineuse"),
               kw("Lichtband aus drei Leuchten für Leuchtstofflampen nach DIN EN 60617-11.",
                  "Light strip of three fluorescent luminaires after DIN EN 60617-11.",
                  "Línea de luz de tres luminarias fluorescentes según DIN EN 60617-11.",
                  "Linea luminosa di tre apparecchi fluorescenti secondo DIN EN 60617-11.",
                  "Ligne lumineuse de trois luminaires fluorescents selon DIN EN 60617-11."),
               more_kw(kw("Lichtband, Lichtleiste, Langfeldleuchte, Leuchtstofflampe", "light strip, light line, batten, fluorescent",
                          "línea de luz, fluorescente", "linea luminosa, fluorescente", "ligne lumineuse, fluorescent"), LIGHT_MORE_KW),
               "Lichtband (SH-175, Visio: Lichtleiste): drei Leuchtstofflampen-Striche hintereinander, 48 x 4 mm.", w=48, h=4)
    rows = seg("0", "Height*0.5", "Width", "Height*0.5")
    for k in range(4):
        x = f"Width*{k / 3:.4f}".replace("*0.0000", "*0")
        rows += seg(x, "Height*0.1", x, "Height*0.9")
    m.geom(rows, nofill=True, comment="drei Röhren mit Endstrichen")
    return m


def thermostat():
    m = symbol("room_thermostat", "Room thermostat",
               kw("Raumthermostat", "Room thermostat", "Termostato de ambiente", "Termostato ambiente", "Thermostat d'ambiance"),
               kw("Raumtemperaturregler (Thermostat) nach DIN EN 60617-11: Kreis mit Theta.",
                  "Room thermostat after DIN EN 60617-11: circle with theta.",
                  "Termostato de ambiente según DIN EN 60617-11: círculo con theta.",
                  "Termostato ambiente secondo DIN EN 60617-11: cerchio con theta.",
                  "Thermostat d'ambiance selon DIN EN 60617-11 : cercle avec thêta."),
               more_kw(kw("Thermostat, Raumthermostat, Temperaturregler, Heizung", "thermostat, room thermostat, temperature controller, heating",
                          "termostato, calefacción", "termostato, riscaldamento", "thermostat, chauffage"), INSTALL_KW),
               "Raumthermostat (SH-175, Visio: Thermostat): Kreis, darin ein Theta als Ellipse mit Querstrich (Deutung).")
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.45", "Height*0.45")], nofill=True, comment="Kreis")
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.14", "Height*0.25")] + seg("Width*0.36", "Height*0.5", "Width*0.64", "Height*0.5"),
           nofill=True, comment="Theta")
    return m


def ceiling_fan():
    m = symbol("ceiling_fan", "Ceiling fan",
               kw("Deckenventilator", "Ceiling fan", "Ventilador de techo", "Ventilatore a soffitto", "Ventilateur de plafond"),
               kw("Ventilator (Deckenventilator) nach DIN EN 60617-11: Kreis mit drei Flügeln.",
                  "Fan (ceiling fan) after DIN EN 60617-11: circle with three blades.",
                  "Ventilador (de techo) según DIN EN 60617-11: círculo con tres aspas.",
                  "Ventilatore (a soffitto) secondo DIN EN 60617-11: cerchio con tre pale.",
                  "Ventilateur (de plafond) selon DIN EN 60617-11 : cercle avec trois pales."),
               more_kw(kw("Ventilator, Deckenventilator, Lüfter", "fan, ceiling fan, ventilator", "ventilador", "ventilatore", "ventilateur"), INSTALL_KW),
               "Deckenventilator (SH-175, Visio: Deckenventilator): Kreis mit drei Flügeln als Dreiecke (Deutung).", w=8, h=8)
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")], nofill=True, comment="Kreis")
    for k in range(3):
        a = math.radians(90 + 120 * k)
        b1, b2 = a - math.radians(14), a + math.radians(14)
        p0 = (0.5, 0.5)
        p1 = (0.5 + 0.42 * math.cos(b1), 0.5 + 0.42 * math.sin(b1))
        p2 = (0.5 + 0.42 * math.cos(b2), 0.5 + 0.42 * math.sin(b2))
        m.geom(fpoly([p0, (round(p1[0], 4), round(p1[1], 4)), (round(p2[0], 4), round(p2[1], 4))]), comment="Flügel" if k == 0 else None)
    m.cells(FillForegnd="LineColor")
    return m


def pull_switch():
    m = symbol("pull_switch", "Pull switch",
               kw("Zugschalter", "Pull switch", "Interruptor de tirador", "Interruttore a tirante", "Interrupteur à tirette"),
               kw("Zugschalter einpolig nach DIN EN 60617-11: der Ausschalter mit der Zugschnur.",
                  "Pull-cord switch, single-pole, after DIN EN 60617-11: the switch with its cord.",
                  "Interruptor de tirador unipolar según DIN EN 60617-11: el interruptor con su cordón.",
                  "Interruttore a tirante unipolare secondo DIN EN 60617-11: l'interruttore con il cordone.",
                  "Interrupteur à tirette unipolaire selon DIN EN 60617-11 : l'interrupteur avec son cordon."),
               more_kw(kw("Zugschalter, Schnurschalter, Schalter", "pull switch, cord switch, switch", "interruptor de tirador",
                          "interruttore a tirante", "interrupteur à tirette"), INSTALL_KW),
               "Zugschalter (SH-175, Visio: Schnurschalter): Ausschalter, vom Hebel eine Zugschnur senkrecht nach unten mit\n"
               "kleinem Kreis (Deutung).")
    dot(m)
    m.geom(lever(45), nofill=True, comment="Hebel mit Querstrich")
    m.geom(path([(0.88, 0.88), (0.88, 0.25)]), nofill=True, comment="Zugschnur")
    m.geom([ellipse("Width*0.88", "Height*0.18", "Width*0.07", "Height*0.07")], nofill=True, comment="Griff")
    return m


def call_point():
    m = symbol("manual_call_point", "Manual call point",
               kw("Brandmeldetaster", "Manual call point", "Pulsador de alarma", "Pulsante di allarme", "Déclencheur manuel"),
               kw("Handfeuermelder (Druckknopfmelder): Quadrat mit Druckknopf, nach DIN EN 60617-11 und DIN 14034-6.",
                  "Manual call point: square with push button, after DIN EN 60617-11 and DIN 14034-6.",
                  "Pulsador de alarma de incendio: cuadrado con pulsador, según DIN EN 60617-11 y DIN 14034-6.",
                  "Pulsante manuale d'allarme incendio: quadrato con pulsante, secondo DIN EN 60617-11 e DIN 14034-6.",
                  "Déclencheur manuel d'alarme incendie : carré avec bouton, selon DIN EN 60617-11 et DIN 14034-6."),
               more_kw(kw("Brandmelder, Handfeuermelder, Druckknopfmelder, Feueralarm, Brandschutz", "manual call point, fire alarm, break glass",
                          "pulsador, alarma de incendio", "pulsante, allarme incendio", "déclencheur manuel, alarme incendie"), INSTALL_KW),
               "Brandmeldetaster (SH-175, Visio: Feueralarm): Quadrat mit vollem Kreis (Druckknopf) -- Deutung.")
    m.geom(rect("0", "0", "Width", "Height"), nofill=True, comment="Quadrat")
    dot(m, r=0.2, comment="Druckknopf")
    return m


SYMBOLS += [recessed_light(), light_strip(), thermostat(), ceiling_fan(), pull_switch(), call_point()]

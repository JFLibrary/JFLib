# hs_controls2.py -- (JD44) the masters of "HLK-Regelung" (stencils/hvac_controls, SH-186) for
# make_services.py, second part: the remaining sensors as measuring points after ISA 5.1 (JD38's bubble,
# each master with the letters of its measured variable), then the actuator, the power supply, the I/O
# module, JD38's signal lines and JD38's note.
#
# The letters follow ISA 5.1-2009, table 4.1 (first letter: the measured variable; succeeding letter E
# a sensor / primary element, S a switch).  IEC 62424 (DIN EN 62424) uses the same first letters with
# one exception: position is G there (Z in ISA 5.1); the limit switch says so.  Where neither norm has
# a letter of its own, the comment of the master says "Deutung":
#   Enthalpie   UE   U = Mehrgrößen (die Enthalpie wird aus Temperatur und Feuchte gebildet)
#   Rauch       ASH  A = Analyse (Rauchdichte, wie bei Trübungsmessern), S = Schalter, H = bei hohem Wert
#                    (ein Rauchmelder meldet binär; nicht AS, das in ISA 5.1 die Luftversorgung ist)
#   Licht       RE   R = Strahlung (das sichtbare Licht, die Beleuchtungsstärke)
#   Ein/Aus     YS   Y = Ereignis, Zustand, Anwesenheit; S = Schalter (eine Zustandsmeldung)
#   Allgemein   XE   X = nicht klassifiziert (die Bedeutung steht in der Legende der Zeichnung)
#   Zeitgeber   KS   K = Zeit, Zeitprogramm; S = Schalter (Schaltuhr)
# Geschwindigkeit and Drehzahl are both S (speed, frequency) in ISA 5.1; they stay two masters because
# they are different devices (a velocity probe in the duct, a speed sensor at the shaft).

from make_pid import T, Sym, Choice, Data, line, body, circle, rect, path, letters
from make_services import share
from hs_controls import sensor, kw, what, CAT

SYMBOLS = []


def shared(module, nameu, new_nameu, comment, **kw_):
    """share() with a comment of its own before the note on the shared drawing"""
    x = share(module, nameu, new_nameu, **kw_)
    x.comment = comment + "\n" + x.comment
    return x


def s(nameu, file, lt, names, w, words, comment):
    sensor(nameu, file, lt, names, w, kw(words), comment, into=SYMBOLS)


# ---------------------------------------------------------------- electrical quantities
s("Voltage sensor", "voltage", "EE", T("Spannungsfühler", "Voltage sensor", "Sensor de tensión", "Sensore di tensione", "Capteur de tension"),
  what("Spannungsfühler (Spannungsmessung) als Messstelle nach ISA 5.1 (EE, E = Spannung).",
       "Voltage sensor as an ISA 5.1 instrument (EE, E = voltage).",
       "Sensor de tensión como instrumento ISA 5.1 (EE, E = tensión).",
       "Sensore di tensione come strumento ISA 5.1 (EE, E = tensione).",
       "Capteur de tension comme instrument ISA 5.1 (EE, E = tension)."),
  T("Spannung, Spannungsmessung, EE", "voltage, voltage measurement, EE", "tensión, EE", "tensione, EE", "tension, EE"),
  "Spannungsfühler (SH-186, Visio: Spannung): Messstelle mit EE (ISA 5.1: E = Spannung, E = Messfühler).")
s("Current sensor", "current", "IE", T("Stromfühler", "Current sensor", "Sensor de corriente", "Sensore di corrente", "Capteur de courant"),
  what("Stromfühler (Strommessung, Stromwandler) als Messstelle nach ISA 5.1 (IE, I = Strom).",
       "Current sensor (current transformer) as an ISA 5.1 instrument (IE, I = current).",
       "Sensor de corriente (transformador de corriente) como instrumento ISA 5.1 (IE, I = corriente).",
       "Sensore di corrente (trasformatore di corrente) come strumento ISA 5.1 (IE, I = corrente).",
       "Capteur de courant (transformateur de courant) comme instrument ISA 5.1 (IE, I = courant)."),
  T("Strom, Strommessung, Stromwandler, IE", "current, current measurement, current transformer, IE", "corriente, IE",
    "corrente, IE", "courant, IE"),
  "Stromfühler (SH-186, Visio: Strom): Messstelle mit IE (ISA 5.1: I = Strom).")

# ---------------------------------------------------------------- speed, level, air
s("Velocity sensor", "velocity", "SE", T("Geschwindigkeitsfühler", "Velocity sensor", "Sensor de velocidad", "Sensore di velocità",
                                         "Capteur de vitesse"),
  what("Fühler der Strömungsgeschwindigkeit (Luftgeschwindigkeit im Kanal) als Messstelle nach ISA 5.1 (SE, S = Geschwindigkeit).",
       "Velocity sensor (air velocity in the duct) as an ISA 5.1 instrument (SE, S = speed).",
       "Sensor de velocidad (velocidad del aire en el conducto) como instrumento ISA 5.1 (SE, S = velocidad).",
       "Sensore di velocità (velocità dell'aria nel canale) come strumento ISA 5.1 (SE, S = velocità).",
       "Capteur de vitesse (vitesse de l'air dans la gaine) comme instrument ISA 5.1 (SE, S = vitesse)."),
  T("Geschwindigkeit, Luftgeschwindigkeit, Strömungsgeschwindigkeit, SE", "velocity, air velocity, speed, SE", "velocidad, SE",
    "velocità, SE", "vitesse, SE"),
  "Geschwindigkeitsfühler (SH-186, Visio: Geschwindigkeit): Messstelle mit SE.  Deutung: ISA 5.1 S = Geschwindigkeit,\n"
  "Drehzahl, Frequenz -- dieselben Buchstaben wie der Drehzahlfühler, ein anderes Gerät (Sonde im Kanal).")
s("Speed sensor", "speed", "SE", T("Drehzahlfühler", "Speed sensor", "Sensor de velocidad de giro", "Sensore di giri", "Capteur de vitesse de rotation"),
  what("Drehzahlfühler (an Ventilator, Pumpe oder Motor) als Messstelle nach ISA 5.1 (SE, S = Drehzahl).",
       "Rotational speed sensor (at a fan, pump or motor) as an ISA 5.1 instrument (SE, S = speed).",
       "Sensor de velocidad de giro (en ventilador, bomba o motor) como instrumento ISA 5.1 (SE).",
       "Sensore di giri (su ventilatore, pompa o motore) come strumento ISA 5.1 (SE).",
       "Capteur de vitesse de rotation (sur ventilateur, pompe ou moteur) comme instrument ISA 5.1 (SE)."),
  T("Drehzahl, Drehung, Umdrehung, Tacho, SE", "speed, rotation, rpm, tachometer, SE", "velocidad de giro, rotación, SE",
    "giri, rotazione, SE", "vitesse de rotation, tours, SE"),
  "Drehzahlfühler (SH-186, Visio: Drehung): Messstelle mit SE (ISA 5.1: S = Geschwindigkeit, Drehzahl, Frequenz).")
s("Level sensor", "level", "LE", T("Füllstandsfühler", "Level sensor", "Sensor de nivel", "Sensore di livello", "Capteur de niveau"),
  what("Füllstandsfühler als Messstelle nach ISA 5.1 (LE, L = Füllstand).", "Level sensor as an ISA 5.1 instrument (LE, L = level).",
       "Sensor de nivel como instrumento ISA 5.1 (LE, L = nivel).", "Sensore di livello come strumento ISA 5.1 (LE, L = livello).",
       "Capteur de niveau comme instrument ISA 5.1 (LE, L = niveau)."),
  T("Füllstand, Niveau, Ebene, Pegel, LE", "level, liquid level, LE", "nivel, LE", "livello, LE", "niveau, LE"),
  "Füllstandsfühler (SH-186, Visio: Ebene -- eine Fehlübersetzung von „Level“): Messstelle mit LE.")
s("Enthalpy sensor", "enthalpy", "UE", T("Enthalpiefühler", "Enthalpy sensor", "Sensor de entalpía", "Sensore di entalpia", "Capteur d'enthalpie"),
  what("Enthalpiefühler (Temperatur und Feuchte, daraus die Enthalpie) als Messstelle nach ISA 5.1 (UE, U = Mehrgrößen).",
       "Enthalpy sensor (temperature and humidity, giving the enthalpy) as an ISA 5.1 instrument (UE, U = multivariable).",
       "Sensor de entalpía (temperatura y humedad) como instrumento ISA 5.1 (UE, U = multivariable).",
       "Sensore di entalpia (temperatura e umidità) come strumento ISA 5.1 (UE, U = multivariabile).",
       "Capteur d'enthalpie (température et humidité) comme instrument ISA 5.1 (UE, U = multivariable)."),
  T("Enthalpie, Wärmeinhalt, Mehrgrößen, UE", "enthalpy, heat content, multivariable, UE", "entalpía, UE", "entalpia, UE",
    "enthalpie, UE"),
  "Enthalpiefühler (SH-186, Visio: Enthalpie): Messstelle mit UE.  Deutung: weder ISA 5.1 noch IEC 62424 haben einen\n"
  "Buchstaben für die Enthalpie; U = Mehrgrößen, weil sie aus Temperatur und Feuchte gebildet wird.")
s("HVAC air quality sensor", "air_quality", "AE", T("Luftqualitätsfühler", "Air quality sensor", "Sensor de calidad del aire",
                                                     "Sensore di qualità dell'aria", "Capteur de qualité d'air"),
  what("Luftqualitätsfühler (CO₂, VOC, Mischgas) als Messstelle nach ISA 5.1 (AE, A = Analyse).",
       "Air quality sensor (CO₂, VOC, mixed gas) as an ISA 5.1 instrument (AE, A = analysis).",
       "Sensor de calidad del aire (CO₂, COV) como instrumento ISA 5.1 (AE, A = análisis).",
       "Sensore di qualità dell'aria (CO₂, COV) come strumento ISA 5.1 (AE, A = analisi).",
       "Capteur de qualité d'air (CO₂, COV) comme instrument ISA 5.1 (AE, A = analyse)."),
  T("Luftqualität, Luftgüte, CO2, VOC, Mischgas, AE", "air quality, CO2, VOC, mixed gas, AE", "calidad del aire, CO2, AE",
    "qualità dell'aria, CO2, AE", "qualité d'air, CO2, AE"),
  "Luftqualitätsfühler (SH-186, Visio: Luftqualität): Messstelle mit AE (ISA 5.1: A = Analyse; der Stoff steht\n"
  "neben der Messstelle, etwa CO₂).")
s("Smoke sensor", "smoke", "ASH", T("Rauchfühler", "Smoke sensor", "Detector de humo en conducto", "Rilevatore di fumo da canale",
                                    "Détecteur de fumée de gaine"),
  what("Rauchmelder im Luftkanal als Messstelle nach ISA 5.1 (ASH: Analyse, Schalter bei hohem Wert).",
       "Duct smoke detector as an ISA 5.1 instrument (ASH: analysis switch, high).",
       "Detector de humo en conducto como instrumento ISA 5.1 (ASH: interruptor de análisis, alto).",
       "Rilevatore di fumo da canale come strumento ISA 5.1 (ASH: interruttore di analisi, alto).",
       "Détecteur de fumée de gaine comme instrument ISA 5.1 (ASH : interrupteur d'analyse, haut)."),
  T("Rauch, Rauchmelder, Kanalrauchmelder, Brandschutz, ASH", "smoke, smoke detector, duct detector, fire, ASH",
    "humo, detector de humo, ASH", "fumo, rilevatore di fumo, ASH", "fumée, détecteur de fumée, ASH"),
  "Rauchfühler (SH-186, Visio: Rauch): Messstelle mit ASH.  Deutung: ISA 5.1 hat keinen Buchstaben für Rauch; A =\n"
  "Analyse (Rauchdichte wie bei Trübungsmessern), S = Schalter (der Melder meldet binär), H = bei hohem Wert; nicht\n"
  "AS, das in ISA 5.1 die Luftversorgung bezeichnet.")
s("Light sensor", "light", "RE", T("Lichtfühler", "Light sensor", "Sensor de luz", "Sensore di luce", "Capteur de luminosité"),
  what("Lichtfühler (Helligkeit, Beleuchtungsstärke) als Messstelle nach ISA 5.1 (RE, R = Strahlung).",
       "Light sensor (brightness, illuminance) as an ISA 5.1 instrument (RE, R = radiation).",
       "Sensor de luz (iluminancia) como instrumento ISA 5.1 (RE, R = radiación).",
       "Sensore di luce (illuminamento) come strumento ISA 5.1 (RE, R = radiazione).",
       "Capteur de luminosité (éclairement) comme instrument ISA 5.1 (RE, R = rayonnement)."),
  T("Licht, Helligkeit, Beleuchtungsstärke, Lux, RE", "light, brightness, illuminance, lux, RE", "luz, iluminancia, RE",
    "luce, illuminamento, RE", "lumière, éclairement, RE"),
  "Lichtfühler (SH-186, Visio: Licht): Messstelle mit RE.  Deutung: ISA 5.1 und IEC 62424 haben keinen Buchstaben für\n"
  "Licht; R = Strahlung (das sichtbare Licht, die Beleuchtungsstärke).")
s("Vibration sensor", "vibration", "VE", T("Schwingungsfühler", "Vibration sensor", "Sensor de vibración", "Sensore di vibrazione",
                                           "Capteur de vibration"),
  what("Schwingungsfühler (an Ventilator oder Pumpe) als Messstelle nach ISA 5.1 (VE, V = Schwingung).",
       "Vibration sensor (at a fan or pump) as an ISA 5.1 instrument (VE, V = vibration).",
       "Sensor de vibración como instrumento ISA 5.1 (VE, V = vibración).",
       "Sensore di vibrazione come strumento ISA 5.1 (VE, V = vibrazione).",
       "Capteur de vibration comme instrument ISA 5.1 (VE, V = vibration)."),
  T("Schwingung, Vibration, Erschütterung, VE", "vibration, oscillation, VE", "vibración, VE", "vibrazione, VE", "vibration, VE"),
  "Schwingungsfühler (SH-186, Visio: Vibration): Messstelle mit VE (ISA 5.1: V = Schwingung, Maschinenüberwachung).")
s("General sensor", "general", "XE", T("Fühler allgemein", "General sensor", "Sensor general", "Sensore generico", "Capteur général"),
  what("Fühler allgemein als Messstelle nach ISA 5.1 (XE, X = nicht klassifiziert, in der Legende erklärt).",
       "General sensor as an ISA 5.1 instrument (XE, X = unclassified, explained in the legend).",
       "Sensor general como instrumento ISA 5.1 (XE, X = sin clasificar, explicado en la leyenda).",
       "Sensore generico come strumento ISA 5.1 (XE, X = non classificato, spiegato in legenda).",
       "Capteur général comme instrument ISA 5.1 (XE, X = non classé, expliqué dans la légende)."),
  T("allgemein, Fühler allgemein, Messwert, XE", "general, unclassified, measured value, XE", "general, XE", "generico, XE",
    "général, XE"),
  "Fühler allgemein (SH-186, Visio: Allgemein): Messstelle mit XE.  Deutung: X = nicht klassifiziert (ISA 5.1); die\n"
  "Bedeutung steht in der Legende der Zeichnung.")
s("Status sensor", "on_off", "YS", T("Schaltzustandsmelder", "On/off status", "Estado marcha/paro", "Stato acceso/spento", "État marche/arrêt"),
  what("Meldung des Schaltzustands (Ein/Aus, Betrieb, Störung) als Messstelle nach ISA 5.1 (YS, Y = Zustand, S = Schalter).",
       "On/off status (running, fault) as an ISA 5.1 instrument (YS, Y = state, S = switch).",
       "Estado marcha/paro (funcionamiento, avería) como instrumento ISA 5.1 (YS, Y = estado).",
       "Stato acceso/spento (funzionamento, guasto) come strumento ISA 5.1 (YS, Y = stato).",
       "État marche/arrêt (fonctionnement, défaut) comme instrument ISA 5.1 (YS, Y = état)."),
  T("Ein/Aus, Schaltzustand, Betriebsmeldung, Störmeldung, YS", "on/off, status, run status, fault, YS", "marcha/paro, estado, YS",
    "acceso/spento, stato, YS", "marche/arrêt, état, YS"),
  "Schaltzustandsmelder (SH-186, Visio: Ein/Aus): Messstelle mit YS.  Deutung: Y = Ereignis, Zustand, Anwesenheit\n"
  "(ISA 5.1), S = Schalter -- eine binäre Zustandsmeldung.")
s("HVAC limit switch", "limit_switch", "ZS", T("Endschalter", "Limit switch", "Final de carrera", "Finecorsa", "Fin de course"),
  what("Endschalter (Stellung einer Klappe oder eines Ventils) als Messstelle nach ISA 5.1 (ZS, Z = Stellung, S = Schalter; IEC 62424: GS).",
       "Limit switch (position of a damper or valve) as an ISA 5.1 instrument (ZS, Z = position, S = switch; IEC 62424: GS).",
       "Final de carrera (posición de una compuerta o válvula) como instrumento ISA 5.1 (ZS; IEC 62424: GS).",
       "Finecorsa (posizione di una serranda o valvola) come strumento ISA 5.1 (ZS; IEC 62424: GS).",
       "Fin de course (position d'un registre ou d'une vanne) comme instrument ISA 5.1 (ZS ; CEI 62424 : GS)."),
  T("Endschalter, Stellung, Klappenstellung, Positionsschalter, ZS", "limit switch, position, damper position, ZS",
    "final de carrera, posición, ZS", "finecorsa, posizione, ZS", "fin de course, position, ZS"),
  "Endschalter (SH-186, Visio: Endschalter): Messstelle mit ZS (ISA 5.1: Z = Stellung, S = Schalter; IEC 62424\n"
  "schreibt die Stellung G, also GS -- in den Shape-Daten änderbar).")
s("HVAC timer", "timer", "KS", T("Zeitschaltung", "Timer", "Temporizador", "Temporizzatore", "Programmateur horaire"),
  what("Zeitschaltung (Schaltuhr, Zeitprogramm) als Messstelle nach ISA 5.1 (KS, K = Zeit, S = Schalter).",
       "Timer (time switch, schedule) as an ISA 5.1 instrument (KS, K = time, S = switch).",
       "Temporizador (reloj, programa horario) como instrumento ISA 5.1 (KS, K = tiempo).",
       "Temporizzatore (orologio, programma orario) come strumento ISA 5.1 (KS, K = tempo).",
       "Programmateur horaire (horloge, programme) comme instrument ISA 5.1 (KS, K = temps)."),
  T("Zeitgeber, Zeitschaltung, Schaltuhr, Zeitprogramm, KS", "timer, time switch, schedule, time program, KS", "temporizador, reloj, KS",
    "temporizzatore, orologio, KS", "programmateur, horloge, KS"),
  "Zeitschaltung (SH-186, Visio: Zeitgeber): Messstelle mit KS.  Deutung: K = Zeit, Zeitprogramm (ISA 5.1), S = Schalter\n"
  "(eine Schaltuhr).")

# ---------------------------------------------------------------- actuator (ISA 5.1, the forms of JD38's control valve)
ACT = Choice(
    "Actuator", T("Antrieb", "Actuator", "Accionamiento", "Attuatore", "Actionneur"),
    T("Elektromotorisch (M), Magnet (S), pneumatisch mit Membran oder Kolben, nach ISA 5.1",
      "Electric motor (M), solenoid (S), pneumatic diaphragm or piston, to ISA 5.1",
      "Motor eléctrico (M), solenoide (S), neumático de membrana o pistón, según ISA 5.1",
      "Motore elettrico (M), solenoide (S), pneumatico a membrana o a pistone, secondo ISA 5.1",
      "Moteur électrique (M), solénoïde (S), pneumatique à membrane ou à piston, selon l'ISA 5.1"),
    [T("Motor", "Motor", "Motor", "Motore", "Moteur"), T("Magnet", "Solenoid", "Solenoide", "Solenoide", "Solénoïde"),
     T("Membran", "Diaphragm", "Membrana", "Membrana", "Membrane"), T("Kolben", "Piston", "Pistón", "Pistone", "Piston")],
    0,
)
SYMBOLS.append(Sym(
    "HVAC actuator", "actuator", 10, 10,
    T("Stellantrieb", "Actuator", "Actuador", "Attuatore", "Servomoteur"),
    T("Stellantrieb einer Klappe oder eines Ventils nach ISA 5.1; unten die Wirkverbindung zum Stellglied, an den Seiten und oben die Wirklinien; Antriebsart im Kontextmenü.",
      "Actuator of a damper or valve to ISA 5.1; below the link to the final control element, signal lines at the sides and on top; kind of drive in the context menu.",
      "Actuador de una compuerta o válvula según ISA 5.1; abajo la unión con el elemento final, líneas de señal a los lados y arriba.",
      "Attuatore di una serranda o valvola secondo ISA 5.1; in basso il collegamento all'organo di regolazione, linee di segnale ai lati e in alto.",
      "Servomoteur d'un registre ou d'une vanne selon l'ISA 5.1 ; en bas la liaison à l'organe de réglage, lignes de signal sur les côtés et en haut."),
    T("Stellantrieb, Stellglied, Klappenantrieb, Ventilantrieb, Stellmotor, Antrieb, ISA 5.1",
      "actuator, damper actuator, valve actuator, drive, motor, ISA 5.1",
      "actuador, servomotor, accionamiento, ISA 5.1", "attuatore, servomotore, azionamento, ISA 5.1",
      "servomoteur, actionneur, entraînement, ISA 5.1"),
    [(5, 0, "D"), (10, 5, "R"), (5, 10, "U"), (0, 5, "L")],
    [line((5, 0), (5, 1.5), show="User.Actuator=0"),
     circle(5, 5, 3.5, show="User.Actuator=0"),
     letters("M", 5, 3.7, 2.6, show="User.Actuator=0"),
     line((5, 0), (5, 2), show="User.Actuator=1"),
     rect(2, 2, 8, 8, show="User.Actuator=1"),
     letters("S", 5, 3.7, 2.6, show="User.Actuator=1"),
     line((5, 0), (5, 3), show="User.Actuator=2"),
     path([("M", 0.5, 3), ("L", 9.5, 3), ("A", 0.5, 3, 5, 7.5)], kind="body", show="User.Actuator=2"),
     line((5, 0), (5, 2.5), show="User.Actuator=3"),
     rect(2, 2.5, 8, 7.5, show="User.Actuator=3"),
     line((2, 5), (8, 5), show="User.Actuator=3")],
    text="right", choices=[ACT], categories=CAT,
    comment="Stellantrieb (SH-186, Visio: Stellglied): Antrieb allein, ohne Ventilkörper, Kasten 10 x 10 mm; die Formen\n"
            "wie die Antriebe am Regelventil von JD38 (ISA 5.1): Motor (Kreis mit M), Magnet (Quadrat mit S), Membran\n"
            "(Halbkreis), Kolben (Rechteck mit Querstrich); unten der Stiel zur Klappe oder zum Ventil.",
))

# ---------------------------------------------------------------- power supply (ISA 5.1 instrument supply)
SUPPLY = Data("Supply", T("Versorgung", "Supply", "Alimentación", "Alimentazione", "Alimentation"),
              T("Art der Versorgung nach ISA 5.1: ES elektrisch, AS Luft, HS hydraulisch", "Kind of supply to ISA 5.1: ES electric, AS air, HS hydraulic",
                "Tipo de alimentación según ISA 5.1: ES eléctrica, AS aire, HS hidráulica", "Tipo di alimentazione secondo ISA 5.1: ES elettrica, AS aria, HS idraulica",
                "Type d'alimentation selon l'ISA 5.1 : ES électrique, AS air, HS hydraulique"),
              '"ES"')
VOLT = Data("Voltage", T("Spannung", "Voltage", "Tensión", "Tensione", "Tension"),
            T("Spannung oder Druck der Versorgung, z. B. 24 V AC", "Voltage or pressure of the supply, e.g. 24 V AC",
              "Tensión o presión de la alimentación, p. ej. 24 V CA", "Tensione o pressione dell'alimentazione, ad es. 24 V CA",
              "Tension ou pression de l'alimentation, p. ex. 24 V CA"),
            '"230 V"')
SYMBOLS.append(Sym(
    "HVAC power supply", "power_supply", 20, 10,
    T("Stromanschluss", "Power supply", "Alimentación eléctrica", "Alimentazione elettrica", "Alimentation électrique"),
    T("Stromanschluss eines Feldgeräts: Anschlussstelle mit der Versorgung nach ISA 5.1 (ES) und der Spannung aus den Shape-Daten; die Leitung klebt rechts.",
      "Power supply of a field device: a terminal with the supply to ISA 5.1 (ES) and the voltage from the shape data; the wiring glues on the right.",
      "Alimentación de un aparato de campo: borne con la alimentación según ISA 5.1 (ES) y la tensión de los datos de forma; la línea se pega a la derecha.",
      "Alimentazione di un apparecchio di campo: morsetto con l'alimentazione secondo ISA 5.1 (ES) e la tensione dai dati della forma; la linea si incolla a destra.",
      "Alimentation d'un appareil de terrain : borne avec l'alimentation selon l'ISA 5.1 (ES) et la tension des données de forme ; la ligne se colle à droite."),
    T("Stromanschluss, Stromversorgung, Spannungsversorgung, Netzanschluss, ES, 230 V, 24 V",
      "power supply, power connection, electric supply, mains, ES, 24 V", "alimentación, conexión eléctrica, ES",
      "alimentazione, allacciamento elettrico, ES", "alimentation, raccordement électrique, ES"),
    [(20, 5, "R")],
    [circle(15, 5, 1.2, kind="line"), line((16.2, 5), (20, 5))],
    text="inside", data=[SUPPLY, VOLT], font=7, categories="HVAC;Power",
    fields=("{fld 0}\\n{fld 1}", ['Value = Prop.Supply; Type = 0; Format = "@"', 'Value = Prop.Voltage; Type = 0; Format = "@"']),
    extra_shape=["TxtWidth = Width*0.65", "TxtPinX = Width*0.33"],
    comment="Stromanschluss (SH-186, Visio: Stromanschluss), Kasten 20 x 10 mm: die Anschlussstelle (offener Kreis nach\n"
            "IEC 60617) mit dem Leitungsstück nach rechts, links daneben die Versorgung nach ISA 5.1 („ES“, elektrisch)\n"
            "über der Spannung, beides Felder aus den Shape-Daten.  Deutung: ISA 5.1 schreibt die Versorgung an das\n"
            "Leitungsende, ein eigenes Zeichen hat sie nicht.",
))

# ---------------------------------------------------------------- I/O module, signal lines, note
# an input/output module: a box with E/A, terminals left and right
SYMBOLS.append(Sym(
    "IO module", "io_module", 20, 10,
    T("E/A-Modul", "I/O module", "Módulo E/S", "Modulo I/O", "Module E/S"),
    T("Ein-/Ausgabemodul der Gebäudeautomation: hier enden die Wirklinien der Fühler und Stellglieder.",
      "Input/output module of building automation: the signal lines of sensors and actuators end here.",
      "Módulo de entrada/salida de la automatización: aquí terminan las líneas de señal de sensores y actuadores.",
      "Modulo di ingresso/uscita dell'automazione: qui terminano le linee di segnale di sensori e attuatori.",
      "Module d'entrées/sorties de la GTB : les lignes de signal des sondes et actionneurs y aboutissent."),
    T("E/A-Modul, Ein-/Ausgabe, DDC, Automationsstation, Regler, GA", "I/O module, input, output, DDC, controller, BMS",
      "módulo E/S, controlador, DDC", "modulo I/O, regolatore, DDC", "module E/S, automate, DDC"),
    [(0, 5, "L"), (20, 5, "R"), (5, 0, "D"), (10, 0, "D"), (15, 0, "D"), (5, 10, "U"), (10, 10, "U"), (15, 10, "U")],
    [rect(0, 0, 20, 10)], text="inside", font=7, categories=CAT, objtype=1,
    fields=(T("E/A", "I/O", "E/S", "I/O", "E/S"), []),
    comment="E/A-Modul (SH-186, Visio: Ein-/Ausgabemodul): Kasten 20 x 10 mm mit Text, Anschlüsse rundum.",
))

SYMBOLS.append(shared("sym_instruments", "Signal line", "HVAC signal line", "Wirklinie (SH-186, Visio: Verbindung): JD38s Wirkungslinie.",
                      file="signal_line", categories="HVAC;Signal",
                      names=T("Wirklinie", "Signal line", "Línea de señal", "Linea di segnale", "Ligne de signal")))
_el = shared("sym_instruments", "Electric signal", "HVAC electric signal",
             "Elektrisches Signal (SH-186, Visio: Verkabelung): JD38s elektrisches Signal, gestrichelt.", file="wiring",
             categories="HVAC;Signal", names=T("Elektrisches Signal", "Electric signal", "Señal eléctrica", "Segnale elettrico", "Signal électrique"))
# its line pattern master under a NameU of its own (unique over all stencils), the same tile
_el.extra_shape = [c.replace('USE("PID pattern electric")', 'USE("HVAC pattern electric")') for c in _el.extra_shape]
SYMBOLS.append(_el)

SYMBOLS.append(shared("sym_annotations2", "Note", "HVAC note",
                      "Hinweis (SH-186, Visio: Beschriftung): JD38s Hinweisfeld mit Zeiger, Form und Schriftgröße im\n"
                      "Kontextmenü.  Name nicht „Beschriftung“ (ein Knopf der App-Tests heißt so).", file="note",
                      keywords=T("Hinweis, Beschriftung, Anmerkung, Notiz, Zeiger, Bezugslinie",
                                 "note, label, callout, annotation, comment, pointer, leader",
                                 "nota, etiqueta, anotación, comentario, puntero", "nota, etichetta, annotazione, commento, puntatore",
                                 "note, étiquette, annotation, commentaire, pointeur")))

# the line pattern of the electric signal (hidden; the line names it in USE())
SYMBOLS.append(share("sym_instruments", "PID pattern electric", "HVAC pattern electric", file="pattern_electric"))

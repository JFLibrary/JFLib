# hs_controls.py -- (JD44) the masters of "HLK-Regelung" (stencils/hvac_controls, SH-186) for
# make_services.py, first part (probe sheet): the sensors and actuators of building automation as
# measuring points after ISA 5.1 / IEC 62424 (JD38's instrument bubble: Kind and Place in the context
# menu, letters and number from the shape data), each master with the letters of its measured
# variable; the signal lines are JD38's.  Visio draws these as hexagons with a letter (an ASHRAE
# habit); F14 asks for the DIN EN/IEC form.

import copy

from make_pid import T, Sym, Data, rect, line
import sym_instruments as I
from make_services import share

SYMBOLS = []
CAT = "HVAC;Instrument"


def sensor(nameu, file, letters, names, what, keywords, comment):
    base = next(s for s in I.SYMBOLS if s.nameu == "Instrument")
    s = copy.copy(base)
    s.nameu, s.file, s.names = nameu, file, names
    s.categories = CAT
    s.data = [Data("Letters", I.LETTERS.label, I.LETTERS.prompt, f'"{letters}"'), I.NUMBER, I.DESC]
    s.desc = {l: what[l] for l in what}
    s.keywords = keywords
    s.comment = comment + "\nZeichnung geteilt mit JD38 (sym_instruments: Instrument)."
    SYMBOLS.append(s)


def kw(word):
    return {l: word[l] + {"de": ", Fühler, Sensor, Gebäudeautomation, GA, Regelung, HLK, ISA 5.1",
                          "en": ", sensor, building automation, BMS, controls, HVAC, ISA 5.1",
                          "es": ", sensor, automatización de edificios, control, climatización",
                          "it": ", sensore, automazione edifici, regolazione, HVAC",
                          "fr": ", sonde, capteur, GTB, régulation, CVC"}[l] for l in word}


def what(de, en, es, it, fr):
    tail = T(" Kennbuchstaben, Nummer, Ausführung und Ort in den Shape-Daten und im Kontextmenü.",
             " Letters, number, kind and location in the shape data and the context menu.",
             " Letras, número, tipo y ubicación en los datos de forma y en el menú contextual.",
             " Lettere, numero, tipo e posizione nei dati della forma e nel menu contestuale.",
             " Lettres, numéro, type et emplacement dans les données de forme et le menu contextuel.")
    return {l: t + tail[l] for l, t in zip(("de", "en", "es", "it", "fr"), (de, en, es, it, fr))}


sensor("Temperature sensor", "temperature", "TE", T("Temperaturfühler", "Temperature sensor", "Sensor de temperatura", "Sensore di temperatura", "Sonde de température"),
       what("Temperaturfühler als Messstelle nach ISA 5.1 (TE).", "Temperature sensor as an ISA 5.1 instrument (TE).",
            "Sensor de temperatura como instrumento ISA 5.1 (TE).", "Sensore di temperatura come strumento ISA 5.1 (TE).",
            "Sonde de température comme instrument ISA 5.1 (TE)."),
       kw(T("Temperatur, Temperaturfühler, TE", "temperature, temperature sensor, TE", "temperatura, TE", "temperatura, TE", "température, TE")),
       "Temperaturfühler (SH-186, Visio: Temperatur): Messstelle mit TE.")
sensor("Humidity sensor", "humidity", "ME", T("Feuchtefühler", "Humidity sensor", "Sensor de humedad", "Sensore di umidità", "Sonde d'humidité"),
       what("Feuchtefühler als Messstelle nach ISA 5.1 (ME, M = Feuchte).", "Humidity sensor as an ISA 5.1 instrument (ME, M = moisture).",
            "Sensor de humedad como instrumento ISA 5.1 (ME).", "Sensore di umidità come strumento ISA 5.1 (ME).",
            "Sonde d'humidité comme instrument ISA 5.1 (ME)."),
       kw(T("Feuchte, Luftfeuchte, Feuchtefühler, ME", "humidity, moisture, humidity sensor, ME", "humedad, ME", "umidità, ME", "humidité, ME")),
       "Feuchtefühler (SH-186, Visio: Feuchtigkeit): Messstelle mit ME.")
sensor("Pressure sensor", "pressure", "PE", T("Druckfühler", "Pressure sensor", "Sensor de presión", "Sensore di pressione", "Sonde de pression"),
       what("Druckfühler als Messstelle nach ISA 5.1 (PE).", "Pressure sensor as an ISA 5.1 instrument (PE).",
            "Sensor de presión como instrumento ISA 5.1 (PE).", "Sensore di pressione come strumento ISA 5.1 (PE).",
            "Sonde de pression comme instrument ISA 5.1 (PE)."),
       kw(T("Druck, Druckfühler, Differenzdruck, PE", "pressure, pressure sensor, differential pressure, PE", "presión, PE", "pressione, PE", "pression, PE")),
       "Druckfühler (SH-186, Visio: Druck): Messstelle mit PE.")
sensor("Flow sensor", "flow", "FE", T("Strömungsfühler", "Flow sensor", "Sensor de caudal", "Sensore di portata", "Sonde de débit"),
       what("Strömungs- bzw. Durchflussfühler als Messstelle nach ISA 5.1 (FE).", "Flow sensor as an ISA 5.1 instrument (FE).",
            "Sensor de caudal como instrumento ISA 5.1 (FE).", "Sensore di portata come strumento ISA 5.1 (FE).",
            "Sonde de débit comme instrument ISA 5.1 (FE)."),
       kw(T("Strömung, Durchfluss, Volumenstrom, FE", "flow, flow rate, air flow, FE", "caudal, FE", "portata, FE", "débit, FE")),
       "Strömungsfühler (SH-186, Visio: Fluss): Messstelle mit FE.")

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

SYMBOLS.append(share("sym_instruments", "Signal line", "HVAC signal line", file="signal_line", categories="HVAC;Signal",
                     names=T("Wirklinie", "Signal line", "Línea de señal", "Linea di segnale", "Ligne de signal")))
_el = share("sym_instruments", "Electric signal", "HVAC electric signal", file="wiring", categories="HVAC;Signal",
            names=T("Elektrisches Signal", "Electric signal", "Señal eléctrica", "Segnale elettrico", "Signal électrique"))
# its line pattern master under a NameU of its own (unique over all stencils), the same tile
_el.extra_shape = [c.replace('USE("PID pattern electric")', 'USE("HVAC pattern electric")') for c in _el.extra_shape]
SYMBOLS.append(_el)
# the line pattern of the electric signal (hidden; the line names it in USE())
SYMBOLS.append(share("sym_instruments", "PID pattern electric", "HVAC pattern electric", file="pattern_electric"))

# hs_schematic.py -- (JD44) the masters of "HLK-Anlagenschema" (stencils/hvac_schematic, SH-187) for
# make_services.py, first part (probe sheet): the air ducts of a control diagram (20 mm on paper)
# and the parts of an air handling unit that dock into them (svc_common/air.py, 20 mm long: dropped
# on a duct they take its width and move with it); the water side with JD38's pump and three-way
# valve, which sit in the pipe they are dropped on.

from ducts import T, duct, in_duct, choice_rows
import air
from make_services import share

SYMBOLS = []
CAT = "HVAC;Controls"

SUP = 2
ETA = 3


def sduct(file, nameu, names, prompts, air_kind, comment):
    SYMBOLS.append(duct(file, nameu, names, prompts,
                        T("Kanal, Luftkanal, Anlagenschema, Regelschema, RLT, Lüftungsanlage, HLK, DIN EN 12792",
                          "duct, air duct, control diagram, air handling unit, AHU, HVAC",
                          "conducto, esquema, unidad de tratamiento de aire, climatización",
                          "canale, schema, unità di trattamento aria, UTA, HVAC",
                          "gaine, schéma, centrale de traitement d'air, CTA, CVC"),
                        comment, plan=False, air=air_kind, width=(20, 0.8), depth=(20, 0.8), length=(80, 3.2), show_size=False))


sduct("supply_duct", "Supply duct",
      T("Zuluftkanal", "Supply duct", "Conducto de impulsión", "Canale di mandata", "Gaine de soufflage"),
      T("Zuluftkanal im Anlagenschema (20 mm breit): Filter, Register, Ventilator und Klappen docken hinein; ziehen Sie die Enden.",
        "Supply duct of a control diagram (20 mm wide): filters, coils, fans and dampers dock into it; drag its ends.",
        "Conducto de impulsión del esquema (20 mm de ancho): filtros, baterías, ventiladores y compuertas se acoplan en él; arrastre sus extremos.",
        "Canale di mandata dello schema (largo 20 mm): filtri, batterie, ventilatori e serrande vi si agganciano; trascina le estremità.",
        "Gaine de soufflage du schéma (20 mm de large) : filtres, batteries, ventilateurs et registres s'y insèrent ; faites glisser ses extrémités."),
      SUP, "Zuluftkanal (SH-187, Visio: Zulaufkanal): wie der Luftkanal (1D, Andocken), auf dem Papier 20 mm, Luftart Zuluft.")
sduct("return_duct", "Return duct",
      T("Abluftkanal", "Return duct", "Conducto de retorno", "Canale di ripresa", "Gaine de reprise"),
      T("Abluftkanal im Anlagenschema (20 mm breit): Bauteile docken hinein; ziehen Sie die Enden.",
        "Return duct of a control diagram (20 mm wide): parts dock into it; drag its ends.",
        "Conducto de retorno del esquema (20 mm de ancho): las piezas se acoplan en él; arrastre sus extremos.",
        "Canale di ripresa dello schema (largo 20 mm): i componenti vi si agganciano; trascina le estremità.",
        "Gaine de reprise du schéma (20 mm de large) : les éléments s'y insèrent ; faites glisser ses extrémités."),
      ETA, "Abluftkanal (SH-187, Visio: Rücklaufkanal): wie der Zuluftkanal, Luftart Abluft.")


def part(file, nameu, names, prompts, keywords, drawing, comment, length=(20, 0.8), user="", props="", actions="", points=(), into=None):
    """a part of an air handling unit that docks into a duct of the diagram (20 mm wide on paper);
    into: the list it goes to (SYMBOLS of this module by default)"""
    (SYMBOLS if into is None else into).append(
        in_duct(file, nameu, names, prompts, keywords, comment, plan=False, length=length, width=(20, 0.8), draw=drawing,
                user=f'msvShapeCategories: Value = "{CAT}"\n' + user, props=props, actions=actions, points=points))


DOCK = T(" Auf einen Kanal gezogen dockt es hinein und nimmt seine Breite an.", " Dragged onto a duct it docks into it and takes its width.",
         " Arrastrado sobre un conducto se acopla y toma su ancho.", " Trascinato su un canale vi si aggancia e ne prende la larghezza.",
         " Glissé sur une gaine, il s'y insère et prend sa largeur.")


def p(de, en, es, it, fr):
    return {l: t + DOCK[l] for l, t in zip(("de", "en", "es", "it", "fr"), (de, en, es, it, fr))}


part("filter", "Air filter",
     T("Filter", "Filter", "Filtro", "Filtro", "Filtre"),
     p("Luftfilter nach DIN EN 12792.", "Air filter to EN 12792.", "Filtro de aire según EN 12792.", "Filtro dell'aria secondo EN 12792.",
       "Filtre à air selon l'EN 12792."),
     T("Filter, Luftfilter, Taschenfilter, RLT, HLK", "filter, air filter, bag filter, AHU, HVAC", "filtro, filtro de aire, climatización",
       "filtro, filtro aria, HVAC", "filtre, filtre à air, CVC"),
     air.filt(), "Filter (SH-187): Kasten mit den Falten als Zickzack quer zum Kanal (Deutung nach DIN EN 12792).")
part("heating_coil", "Heating coil",
     T("Lufterhitzer", "Heating coil", "Batería de calor", "Batteria di riscaldamento", "Batterie chaude"),
     p("Lufterhitzer (Heizregister) nach DIN EN 12792: Kasten mit Diagonale und Plus.", "Heating coil to EN 12792: box with a diagonal and a plus.",
       "Batería de calor según EN 12792: caja con diagonal y signo más.", "Batteria di riscaldamento secondo EN 12792: riquadro con diagonale e più.",
       "Batterie chaude selon l'EN 12792 : boîte avec diagonale et plus."),
     T("Lufterhitzer, Heizregister, Erhitzer, Wärmetauscher, RLT, HLK", "heating coil, heater, air heater, AHU, HVAC",
       "batería de calor, calentador, climatización", "batteria calda, riscaldatore, HVAC", "batterie chaude, réchauffeur, CVC"),
     air.coil("+"), "Lufterhitzer (SH-187, Visio: Thermoblock): Kasten, Diagonale, Plus oben links (DIN EN 12792, Deutung).")
part("cooling_coil", "Cooling coil",
     T("Luftkühler", "Cooling coil", "Batería de frío", "Batteria di raffreddamento", "Batterie froide"),
     p("Luftkühler (Kühlregister) nach DIN EN 12792: Kasten mit Diagonale und Minus.", "Cooling coil to EN 12792: box with a diagonal and a minus.",
       "Batería de frío según EN 12792: caja con diagonal y signo menos.", "Batteria di raffreddamento secondo EN 12792: riquadro con diagonale e meno.",
       "Batterie froide selon l'EN 12792 : boîte avec diagonale et moins."),
     T("Luftkühler, Kühlregister, Kühler, RLT, HLK", "cooling coil, cooler, air cooler, AHU, HVAC",
       "batería de frío, enfriador, climatización", "batteria fredda, raffreddatore, HVAC", "batterie froide, refroidisseur, CVC"),
     air.coil("-"), "Luftkühler (SH-187): Kasten, Diagonale, Minus oben links (DIN EN 12792, Deutung).")
FAN_L = T("Bauart", "Kind", "Tipo", "Tipo", "Type")
FAN_P = T("Ventilator allgemein, Radial-, Propeller- oder Axialventilator mit Leitschaufeln", "Fan in general, centrifugal, propeller or vane axial fan",
          "Ventilador en general, centrífugo, helicoidal o axial con álabes directores", "Ventilatore generico, centrifugo, elicoidale o assiale con palette direttrici",
          "Ventilateur en général, centrifuge, hélicoïde ou axial à aubes directrices")
FAN_O = T("Allgemein;Radialventilator;Propellerventilator;Axialventilator mit Leitschaufeln",
          "General;Centrifugal fan;Propeller fan;Vane axial fan", "General;Ventilador centrífugo;Ventilador helicoidal;Ventilador axial con álabes",
          "Generico;Ventilatore centrifugo;Ventilatore elicoidale;Ventilatore assiale con palette", "Général;Ventilateur centrifuge;Ventilateur hélicoïde;Ventilateur axial à aubes")
fu, fp, fa = choice_rows("Kind", FAN_L, FAN_P, FAN_O, 0)
part("fan", "AHU fan",
     T("Ventilator", "Fan", "Ventilador", "Ventilatore", "Ventilateur"),
     p("Ventilator nach DIN EN 12792: Kreis, die Spitze in Strömungsrichtung; Radial-, Propeller- oder Axialventilator mit Leitschaufeln im Kontextmenü.",
       "Fan to EN 12792: a circle, the point in the direction of flow; centrifugal, propeller or vane axial fan in the context menu.",
       "Ventilador según EN 12792: un círculo, la punta en el sentido del flujo; centrífugo, helicoidal o axial con álabes en el menú contextual.",
       "Ventilatore secondo EN 12792: un cerchio, la punta nel senso del flusso; centrifugo, elicoidale o assiale con palette nel menu contestuale.",
       "Ventilateur selon l'EN 12792 : un cercle, la pointe dans le sens de l'écoulement ; centrifuge, hélicoïde ou axial à aubes dans le menu contextuel."),
     T("Ventilator, Lüfter, Gebläse, Radialventilator, Propellerventilator, Axialventilator, Leitschaufeln, Zentrifugalgebläse, RLT, HLK",
       "fan, blower, centrifugal fan, propeller fan, vane axial fan, guide vanes, supply fan, AHU, HVAC",
       "ventilador, soplante, centrífugo, helicoidal, axial, climatización", "ventilatore, centrifugo, elicoidale, assiale, HVAC",
       "ventilateur, centrifuge, hélicoïde, axial, aubes directrices, CVC"),
     air.fan_kinds(),
     "Ventilator (SH-187; Visio: Zentrifugalgebläse, Propellergebläse, Schaufelaxialgebläse als Bauart im Kontextmenü):\n"
     "Kreis 0,9 x Kanalbreite; allgemein mit zwei Linien zur Spitze rechts, Radialventilator mit Laufrad und acht\n"
     "rückwärts gekrümmten Schaufeln, Propellerventilator mit drei Flügeln in Achsrichtung, Axialventilator mit dem Rad\n"
     "von der Seite und drei Leitschaufeln dahinter (alles Deutung nach DIN EN 12792; die Innenteile als Umriss: eine\n"
     "Fläche im gefüllten Kreis gäbe ein Loch).",
     user=fu, props=fp, actions=fa)
part("damper", "Control damper",
     T("Klappe", "Damper", "Compuerta", "Serranda", "Registre"),
     p("Luftklappe nach DIN EN 12792: das Blatt quer im Kanal mit dem Drehpunkt.", "Damper to EN 12792: the blade across the duct with its pivot.",
       "Compuerta según EN 12792: la lama transversal con su eje.", "Serranda secondo EN 12792: la lama trasversale con il perno.",
       "Registre selon l'EN 12792 : la lame en travers avec son axe."),
     T("Klappe, Luftklappe, Jalousieklappe, Regelklappe, RLT, HLK", "damper, air damper, louvre damper, AHU, HVAC",
       "compuerta, registro, climatización", "serranda, HVAC", "registre, volet, CVC"),
     air.damper(), "Klappe (SH-187): Blatt schräg mit Drehpunkt (Deutung).")
part("humidifier", "Humidifier",
     T("Befeuchter", "Humidifier", "Humidificador", "Umidificatore", "Humidificateur"),
     p("Luftbefeuchter nach DIN EN 12792: Kasten, Diagonale und Sprühstriche.", "Humidifier to EN 12792: box, diagonal and spray strokes.",
       "Humidificador según EN 12792: caja, diagonal y trazos de pulverización.", "Umidificatore secondo EN 12792: riquadro, diagonale e tratti di spruzzo.",
       "Humidificateur selon l'EN 12792 : boîte, diagonale et traits de pulvérisation."),
     T("Befeuchter, Luftbefeuchter, Dampfbefeuchter, RLT, HLK", "humidifier, steam humidifier, AHU, HVAC",
       "humidificador, climatización", "umidificatore, HVAC", "humidificateur, CVC"),
     air.humidifier(), "Befeuchter (SH-187): Kasten, Diagonale, Sprühstriche unter ihr (Deutung).")

# ---------------------------------------------------------------- the water side (JD38's drawings)
def noted(c, note):
    """a shared JD38 drawing with a note of our own before JD38's comment"""
    c.comment = note + "\n" + c.comment
    return c


SYMBOLS.append(noted(share("sym_pumps", "Pump", "HVAC pump", file="pump", categories="HVAC;Equipment",
                           names=T("Pumpe", "Pump", "Bomba", "Pompa", "Pompe")), "Pumpe (SH-187, Visio: Pumpe)."))
SYMBOLS.append(noted(share("sym_valves", "Three-way valve", "HVAC three-way valve", file="three_way_valve", categories="HVAC;Valve"),
                     "Dreiwegearmatur (SH-187, zu Visio: Ventil; das Zweiwegeventil ist ein eigener Master)."))
SYMBOLS.append(noted(share("sym_pipes", "Minor pipeline", "HVAC pipe", file="pipe", categories="HVAC;Pipe",
                           names=T("Rohrleitung", "Pipe", "Tubería", "Tubazione", "Tuyauterie")),
                     "Rohrleitung (SH-187, Visio: Rohrleitung / Rohrleitung mit Pfeil: die Fließrichtung im Kontextmenü)."))

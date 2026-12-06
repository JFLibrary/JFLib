# hs_equipment.py -- (JD44) the masters of "HLK-Geräte" (stencils/hvac_equipment, SH-184) for
# make_services.py, first part (probe sheet): pumps and fans with JD38's drawings (ISO 10628-2, each
# master dropped as the variant Visio has as its own master), the air parts as symbols with the
# drawings of the control diagram's parts (svc_common/air.py, DIN EN 12792).

from make_pid import T
from make_services import share
import air

SYMBOLS = []
CAT = "HVAC;Equipment"

SYMBOLS.append(share("sym_pumps", "Pump", "HVAC equipment pump", file="pump", categories=CAT,
                     names=T("Pumpe", "Pump", "Bomba", "Pompa", "Pompe")))
SYMBOLS.append(share("sym_pumps", "Pump", "HVAC rotary lobe pump", file="rotary_pump", categories=CAT, defaults={"Kind": 6},
                     names=T("Drehkolbenpumpe", "Rotary lobe pump", "Bomba de lóbulos", "Pompa a lobi", "Pompe à lobes")))
SYMBOLS.append(share("sym_pumps", "Fan", "HVAC centrifugal fan", file="centrifugal_fan", categories=CAT, defaults={"Kind": 1},
                     names=T("Radialventilator", "Centrifugal fan", "Ventilador centrífugo", "Ventilatore centrifugo", "Ventilateur centrifuge")))
SYMBOLS.append(share("sym_pumps", "Fan", "HVAC axial fan", file="axial_fan", categories=CAT, defaults={"Kind": 2},
                     names=T("Axialventilator", "Axial fan", "Ventilador axial", "Ventilatore assiale", "Ventilateur axial")))

SYMBOLS.append(air.symbol(
    "air_filter", "HVAC air filter",
    T("Luftfilter", "Air filter", "Filtro de aire", "Filtro dell'aria", "Filtre à air"),
    T("Luftfilter nach DIN EN 12792 als Symbol; Anschlüsse links und rechts.", "Air filter to EN 12792 as a symbol; connections left and right.",
      "Filtro de aire según EN 12792 como símbolo; conexiones a izquierda y derecha.", "Filtro dell'aria secondo EN 12792 come simbolo; attacchi a sinistra e a destra.",
      "Filtre à air selon l'EN 12792 comme symbole ; raccords à gauche et à droite."),
    T("Luftfilter, Filter, Lüftung, HLK", "air filter, filter, ventilation, HVAC", "filtro de aire, filtro", "filtro aria, filtro", "filtre à air, filtre"),
    "Luftfilter (SH-184, Visio: Luftfilter): Zeichnung wie der Filter im Anlagenschema (Deutung).", air.filt()))
SYMBOLS.append(air.symbol(
    "coil", "HVAC coil",
    T("Heiz-/Kühlregister", "Coil", "Batería", "Batteria", "Batterie"),
    T("Heiz- und Kühlregister (Rohrschlange) nach DIN EN 12792 als Symbol.", "Heating and cooling coil to EN 12792 as a symbol.",
      "Batería de calor y frío según EN 12792 como símbolo.", "Batteria di riscaldamento e raffreddamento secondo EN 12792 come simbolo.",
      "Batterie chaude et froide selon l'EN 12792 comme symbole."),
    T("Register, Heizregister, Kühlregister, Rohrschlange, HLK", "coil, heating coil, cooling coil, HVAC", "batería", "batteria", "batterie"),
    "Heiz-/Kühlregister (SH-184, Visio: Rohrschlange): Kasten, Diagonale, Plus und Minus (Deutung).", air.heat_cool()))
SYMBOLS.append(air.symbol(
    "silencer", "HVAC silencer",
    T("Schalldämpfer", "Silencer", "Silenciador", "Silenziatore", "Silencieux"),
    T("Schalldämpfer im Luftkanal nach DIN EN 12792 als Symbol.", "Duct silencer to EN 12792 as a symbol.",
      "Silenciador de conducto según EN 12792 como símbolo.", "Silenziatore da canale secondo EN 12792 come simbolo.",
      "Silencieux de gaine selon l'EN 12792 comme symbole."),
    T("Schalldämpfer, Kulissenschalldämpfer, Lüftung, HLK", "silencer, sound attenuator, ventilation, HVAC", "silenciador", "silenziatore", "silencieux"),
    "Schalldämpfer (SH-184, Visio: Dämpfer): Kasten mit drei Wellen längs (Kulissen, Deutung).", air.silencer(), size=(30, 20)))

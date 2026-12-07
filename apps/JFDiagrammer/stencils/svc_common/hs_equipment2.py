# hs_equipment2.py -- (JD44) the masters of "HLK-Geräte" (stencils/hvac_equipment, SH-184) for
# make_services.py, second part (drawing wave): the rest of Visio's stencil as symbols on paper on the
# 5 mm grid (JD38's look: boxes multiples of 10 mm, connection points on the 5 mm grid, lines from the
# connector list, bodies tinted, solid marks in the part Ink).  Where JD38 has the same drawing it is
# shared under a NameU of its own (make_services.share, dropped as the variant Visio has as a master);
# the refrigeration parts after ISO 10628-2 / DIN EN 1861 as far as known, the air parts after
# DIN EN 12792 (svc_common/air.py); what is not taken from a norm's figure is marked "Deutung".

from make_pid import T, Sym, line, body, circle, rect, path, zigzag, dashed
from make_services import share
from sym_pumps import on
from sym_pumps2 import blade
import air

SYMBOLS = []
CAT = "HVAC;Equipment"


def shared(module, nameu, new_nameu, note, **kw):
    """share() with a note of our own before JD38's comment (which share() writes last)"""
    c = share(module, nameu, new_nameu, **kw)
    c.comment = note + "\n" + c.comment
    return c


# ---------------------------------------------------------------- reciprocating pump (JD38's pump, piston)
SYMBOLS.append(shared("sym_pumps", "Pump", "HVAC reciprocating pump", "Hubkolbenpumpe (SH-184, Visio: Hubkolbenpumpe): die Pumpe als Kolbenpumpe.",
                     file="reciprocating_pump", categories=CAT, defaults={"Kind": 5},
                     names=T("Hubkolbenpumpe", "Reciprocating pump", "Bomba alternativa", "Pompa alternativa", "Pompe alternative")))

# ---------------------------------------------------------------- screw compressor
SYMBOLS.append(Sym(
    "HVAC screw compressor", "screw_compressor", 20, 20,
    T("Schraubenverdichter", "Screw compressor", "Compresor de tornillo", "Compressore a vite", "Compresseur à vis"),
    T("Schraubenverdichter (Kältemittel- oder Luftverdichter) nach ISO 10628: Kreis mit den zur Druckseite enger werdenden Linien und zwei Schraubenläufern; Saugseite links, Druckseite rechts.",
      "Screw compressor (refrigerant or air) to ISO 10628: a circle with the lines narrowing towards the discharge and two screw rotors; suction left, discharge right.",
      "Compresor de tornillo (de refrigerante o de aire) según ISO 10628: un círculo con las líneas que se estrechan hacia la impulsión y dos rotores de tornillo; aspiración a la izquierda, impulsión a la derecha.",
      "Compressore a vite (di refrigerante o d'aria) secondo ISO 10628: un cerchio con le linee che si restringono verso la mandata e due rotori a vite; aspirazione a sinistra, mandata a destra.",
      "Compresseur à vis (frigorigène ou d'air) selon l'ISO 10628 : un cercle avec les lignes qui se resserrent vers le refoulement et deux rotors à vis ; aspiration à gauche, refoulement à droite."),
    T("Schraubenverdichter, Schraubenkompressor, Verdichter, Kompressor, Kältemittelverdichter, Kälteanlage, HLK",
      "screw compressor, rotary screw compressor, compressor, refrigerant compressor, refrigeration, HVAC",
      "compresor de tornillo, compresor, compresor frigorífico, refrigeración", "compressore a vite, compressore, compressore frigorifero, refrigerazione",
      "compresseur à vis, compresseur, compresseur frigorifique, froid"),
    [(0, 10, "L"), (20, 10, "R")],
    [circle(10, 10, 10), line(on(145), on(20)), line(on(215), on(340)), zigzag(4, 15, 12.2, 4, 1.1), zigzag(4, 15, 7.8, 4, 1.1)],
    text="bottom", categories=CAT,
    comment="Schraubenverdichter (SH-184, Visio: Schraubens…): Verdichter nach ISO 10628-2 (Kreis Ø 20 mm, zwei\n"
            "zur Druckseite rechts enger werdende Linien, wie JD38) mit zwei Schraubenläufern als Zickzack zwischen den\n"
            "Linien (Deutung).",
))

# ---------------------------------------------------------------- fan wheel (JD38)
SYMBOLS.append(shared("sym_pumps2", "Fan wheel", "HVAC fan wheel", "Lüfterrad (SH-184, Visio: Gebläseflügel).", file="fan_wheel", categories=CAT))

# ---------------------------------------------------------------- propeller fan
SYMBOLS.append(Sym(
    "HVAC propeller fan", "propeller_fan", 20, 20,
    T("Propellerventilator", "Propeller fan", "Ventilador helicoidal", "Ventilatore elicoidale", "Ventilateur hélicoïde"),
    T("Propellerventilator (Axialventilator ohne Gehäuse, etwa in der Wand) nach DIN EN 12792: der Ring mit dem Flügelrad in Achsrichtung; Eintritt links, Austritt rechts.",
      "Propeller fan (an axial fan without casing, e.g. in a wall) to EN 12792: the ring with the impeller seen along its axis; inlet left, outlet right.",
      "Ventilador helicoidal (axial sin carcasa, p. ej. en una pared) según EN 12792: el anillo con la hélice vista en el eje; entrada a la izquierda, salida a la derecha.",
      "Ventilatore elicoidale (assiale senza involucro, ad es. a parete) secondo EN 12792: l'anello con l'elica vista lungo l'asse; ingresso a sinistra, uscita a destra.",
      "Ventilateur hélicoïde (axial sans enveloppe, p. ex. mural) selon l'EN 12792 : l'anneau avec l'hélice vue dans l'axe ; entrée à gauche, sortie à droite."),
    T("Propellerventilator, Propellergebläse, Wandventilator, Axialventilator, Lüfter, Ventilator, HLK",
      "propeller fan, wall fan, axial fan, fan, HVAC", "ventilador helicoidal, ventilador de pared, ventilador axial",
      "ventilatore elicoidale, ventilatore a parete, ventilatore assiale", "ventilateur hélicoïde, ventilateur mural, ventilateur axial"),
    [(0, 10, "L"), (20, 10, "R")],
    [circle(10, 10, 10), circle(10, 10, 1.8, kind="line"), [blade(a, 1.8, 8.2, 2.4, 1.0) for a in (90, 210, 330)]],
    text="bottom", categories=CAT,
    comment="Propellerventilator (SH-184, Visio: Propellergebläse): Ring Ø 20 mm (Wandring), darin das Flügelrad in\n"
            "Achsrichtung mit Nabe und drei vollen Flügeln (wie JD38s Lüfterrad; Deutung).  Der Axialventilator zeigt das Rad\n"
            "von der Seite.",
))

# ---------------------------------------------------------------- dehumidifier
SYMBOLS.append(air.symbol(
    "dehumidifier", "HVAC dehumidifier",
    T("Luftentfeuchter", "Dehumidifier", "Deshumidificador", "Deumidificatore", "Déshumidificateur"),
    T("Luftentfeuchter nach DIN EN 12792 als Symbol: Kasten mit Diagonale, Minus (Kühlen) und Kondensattropfen.",
      "Dehumidifier to EN 12792 as a symbol: a box with a diagonal, minus (cooling) and drops of condensate.",
      "Deshumidificador según EN 12792 como símbolo: caja con diagonal, signo menos (frío) y gotas de condensado.",
      "Deumidificatore secondo EN 12792 come simbolo: riquadro con diagonale, segno meno (raffreddamento) e gocce di condensa.",
      "Déshumidificateur selon l'EN 12792 comme symbole : boîte avec diagonale, signe moins (refroidissement) et gouttes de condensat."),
    T("Luftentfeuchter, Entfeuchter, Entfeuchtung, Kondensat, Lüftung, HLK", "dehumidifier, dehumidification, condensate, ventilation, HVAC",
      "deshumidificador, deshumidificación, condensado", "deumidificatore, deumidificazione, condensa", "déshumidificateur, déshumidification, condensat"),
    "Luftentfeuchter (SH-184, Visio: Entfeuchter): Kasten 20 x 20 mm, Diagonale, Minus oben links wie der Luftkühler und\n"
    "drei Tropfen unter der Diagonale (Deutung nach DIN EN 12792).", air.dehumidifier()))

# ---------------------------------------------------------------- condensers (JD38's air cooler and condenser)
SYMBOLS.append(shared(
    "sym_heat2", "Air cooler", "HVAC air-cooled condenser",
    "Verflüssiger luftgekühlt (SH-184, Visio: Kondensator 1; Deutung: Kondensator 1 luft-, 2 wassergekühlt).", file="air_cooled_condenser", categories=CAT,
    names=T("Verflüssiger luftgekühlt", "Air-cooled condenser", "Condensador por aire", "Condensatore ad aria", "Condenseur à air"),
    desc=T("Luftgekühlter Verflüssiger (Kondensator) der Kälteanlage nach ISO 10628: Rohrbündel mit Ventilator darunter oder darüber; Kältemittel links und rechts.",
           "Air-cooled condenser of a refrigeration plant to ISO 10628: tube bundle with the fan below or above it; refrigerant left and right.",
           "Condensador enfriado por aire de la instalación frigorífica según ISO 10628: haz de tubos con el ventilador debajo o encima; refrigerante a izquierda y derecha.",
           "Condensatore raffreddato ad aria dell'impianto frigorifero secondo ISO 10628: fascio tubiero con il ventilatore sotto o sopra; refrigerante a sinistra e a destra.",
           "Condenseur à air de l'installation frigorifique selon l'ISO 10628 : faisceau de tubes avec le ventilateur dessous ou dessus ; frigorigène à gauche et à droite."),
    keywords=T("Verflüssiger, Kondensator, Kondensator 1, luftgekühlt, Rückkühler, Kälteanlage, HLK",
               "condenser, air-cooled condenser, condenser 1, refrigeration, HVAC", "condensador, condensador por aire, refrigeración",
               "condensatore, condensatore ad aria, refrigerazione", "condenseur, condenseur à air, froid"),
))
SYMBOLS.append(shared(
    "sym_heat2", "Condenser", "HVAC water-cooled condenser", "Verflüssiger wassergekühlt (SH-184, Visio: Kondensator 2).", file="water_cooled_condenser", categories=CAT,
    names=T("Verflüssiger wassergekühlt", "Water-cooled condenser", "Condensador por agua", "Condensatore ad acqua", "Condenseur à eau"),
    desc=T("Wassergekühlter Verflüssiger (Kondensator) der Kälteanlage nach ISO 10628: liegender Mantel mit Kühlrohr und Sammler; Kühlwasser an den Enden, Kältemittel oben ein, unten aus.",
           "Water-cooled condenser of a refrigeration plant to ISO 10628: horizontal shell with cooling tube and receiver; cooling water at the ends, refrigerant in at the top, out at the bottom.",
           "Condensador enfriado por agua según ISO 10628: carcasa horizontal con tubo de refrigeración y colector; agua en los extremos, refrigerante entra arriba y sale abajo.",
           "Condensatore raffreddato ad acqua secondo ISO 10628: mantello orizzontale con tubo di raffreddamento e collettore; acqua alle estremità, refrigerante entra in alto ed esce in basso.",
           "Condenseur à eau selon l'ISO 10628 : calandre horizontale avec tube de refroidissement et réservoir ; eau aux extrémités, frigorigène entrant en haut et sortant en bas."),
    keywords=T("Verflüssiger, Kondensator, Kondensator 2, wassergekühlt, Kühlwasser, Kälteanlage, HLK",
               "condenser, water-cooled condenser, condenser 2, cooling water, refrigeration, HVAC", "condensador, condensador por agua, refrigeración",
               "condensatore, condensatore ad acqua, refrigerazione", "condenseur, condenseur à eau, froid"),
))

# ---------------------------------------------------------------- air dryer
granules = []
for j, y in enumerate((9, 12.5, 16, 19.5)):
    for x in ((4, 8, 12, 16) if j % 2 == 0 else (6, 10, 14)):
        granules.append(circle(x, y, 1.0, kind="line"))
SYMBOLS.append(Sym(
    "HVAC air dryer", "air_dryer", 20, 30,
    T("Lufttrockner", "Air dryer", "Secador de aire", "Essiccatore d'aria", "Sécheur d'air"),
    T("Lufttrockner (Adsorptionstrockner) als Behälter mit dem Trockenmittel zwischen zwei Siebböden; Luft unten ein, oben aus.",
      "Air dryer (adsorption dryer) as a vessel with the desiccant between two screen plates; air in at the bottom, out at the top.",
      "Secador de aire (de adsorción) como recipiente con el desecante entre dos placas de tamiz; aire entra abajo y sale arriba.",
      "Essiccatore d'aria (ad adsorbimento) come recipiente con l'essiccante tra due piatti a setaccio; aria in basso in ingresso, in alto in uscita.",
      "Sécheur d'air (à adsorption) comme réservoir avec le dessiccant entre deux tamis ; air entrant en bas, sortant en haut."),
    T("Lufttrockner, Trockner, Adsorptionstrockner, Trockenmittel, Druckluft, HLK", "air dryer, dryer, adsorption dryer, desiccant, compressed air, HVAC",
      "secador de aire, secador, adsorción, desecante", "essiccatore d'aria, essiccatore, adsorbimento, essiccante",
      "sécheur d'air, sécheur, adsorption, dessiccant"),
    [(10, 0, "D"), (10, 30, "U")],
    [rect(0, 0, 20, 30), dashed((0, 6), (20, 6)), dashed((0, 24), (20, 24)), granules],
    text="right", categories=CAT,
    comment="Lufttrockner (SH-184, Visio: Trockner): Behälter 20 x 30 mm, zwei Siebböden gestrichelt, dazwischen das\n"
            "Trockenmittel als Kugeln (Deutung, ISO 10628-2 Füllkörper); Luft unten ein, oben aus.",
))

# ---------------------------------------------------------------- refrigerant receiver
SYMBOLS.append(Sym(
    "HVAC refrigerant receiver", "refrigerant_receiver", 40, 20,
    T("Kältemittelsammler", "Refrigerant receiver", "Recipiente de refrigerante", "Ricevitore di liquido", "Réservoir de liquide"),
    T("Kältemittelsammler (Flüssigkeitsbehälter) nach ISO 10628 und DIN EN 1861: liegender Behälter mit Flüssigkeitsstand; Kältemittel oben ein, unten aus.",
      "Refrigerant receiver (liquid receiver) to ISO 10628 and EN 1861: horizontal vessel with its liquid level; refrigerant in at the top, out at the bottom.",
      "Recipiente de refrigerante (de líquido) según ISO 10628 y EN 1861: recipiente horizontal con nivel de líquido; refrigerante entra arriba y sale abajo.",
      "Ricevitore di liquido refrigerante secondo ISO 10628 ed EN 1861: recipiente orizzontale con il livello; refrigerante entra in alto ed esce in basso.",
      "Réservoir de liquide frigorigène selon l'ISO 10628 et l'EN 1861 : réservoir horizontal avec niveau de liquide ; frigorigène entrant en haut, sortant en bas."),
    T("Kältemittelsammler, Kältemittelbehälter, Kühlmittelbehälter, Sammler, Flüssigkeitssammler, Kälteanlage, HLK",
      "refrigerant receiver, liquid receiver, coolant tank, receiver, refrigeration, HVAC", "recipiente de refrigerante, recipiente de líquido, refrigeración",
      "ricevitore di liquido, serbatoio refrigerante, refrigerazione", "réservoir de liquide, bouteille accumulatrice, froid"),
    [(10, 20, "U"), (30, 0, "D"), (0, 10, "L"), (40, 10, "R")],
    [path([("M", 5, 0), ("L", 35, 0), ("E", 35, 20, 40, 10, 0.5), ("L", 5, 20), ("E", 5, 0, 0, 10, 0.5)], kind="body"),
     line((0.23, 7), (39.77, 7)), line((18.5, 9), (21.5, 9), (20, 7), (18.5, 9))],
    text="top", categories=CAT,
    comment="Kältemittelsammler (SH-184, Visio: Kühlmittelbehälter): liegender Behälter 40 x 20 mm mit gewölbten Böden\n"
            "(wie JD38s liegender Behälter), der Flüssigkeitsstand als Linie mit dem Dreieck darüber (ISO 10628-2; Deutung).",
))

# ---------------------------------------------------------------- chiller (JD38's refrigeration unit)
SYMBOLS.append(shared(
    "sym_heat2", "Refrigeration unit", "HVAC equipment chiller", "Kältemaschine (SH-184, Visio: Kühler).", file="chiller", categories=CAT,
    names=T("Kältemaschine", "Chiller", "Enfriadora", "Refrigeratore", "Groupe froid"),
    keywords=T("Kältemaschine, Kühler, Kaltwassersatz, Kühlaggregat, Chiller, Kaltwasser, HLK", "chiller, refrigeration unit, water chiller, chilled water, HVAC",
               "enfriadora, unidad de refrigeración, agua fría", "refrigeratore, gruppo frigorifero, acqua refrigerata",
               "groupe froid, groupe frigorifique, eau glacée"),
))

# ---------------------------------------------------------------- access door
SYMBOLS.append(Sym(
    "HVAC access door", "access_door", 20, 10,
    T("Revisionsöffnung", "Access door", "Puerta de registro", "Portello d'ispezione", "Trappe de visite"),
    T("Revisionsöffnung (Revisionstür) im Luftkanal oder Gerät: das Türblatt mit dem Öffnungsdreieck nach DIN 1356, die Spitze an der Bandseite.",
      "Access door in a duct or unit: the door leaf with the opening triangle to DIN 1356, its apex on the hinge side.",
      "Puerta de registro en un conducto o equipo: la hoja con el triángulo de apertura según DIN 1356, el vértice en el lado de las bisagras.",
      "Portello d'ispezione in un canale o apparecchio: l'anta con il triangolo di apertura secondo DIN 1356, il vertice sul lato delle cerniere.",
      "Trappe de visite dans une gaine ou un appareil : le vantail avec le triangle d'ouverture selon la DIN 1356, la pointe côté charnières."),
    T("Revisionsöffnung, Revisionstür, Zugangstür, Inspektionsöffnung, Wartungsöffnung, Luftkanal, HLK",
      "access door, access panel, inspection door, duct, HVAC", "puerta de registro, registro, inspección, conducto",
      "portello d'ispezione, botola, canale", "trappe de visite, porte d'accès, gaine"),
    [],
    [rect(0, 0, 20, 10), line((20, 0), (0, 5), (20, 10))],
    text="top", categories=CAT, objtype=0,
    comment="Revisionsöffnung (SH-184, Visio: Zugangstür): Türblatt 20 x 10 mm, das Öffnungsdreieck der Ansicht nach\n"
            "DIN 1356-1 mit der Spitze an der Bandseite links (Deutung).  Ohne Verbindungspunkte und ObjType: sie liegt auf\n"
            "einem Kanal oder Gerät.",
))

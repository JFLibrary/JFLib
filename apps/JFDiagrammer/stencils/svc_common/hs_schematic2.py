# hs_schematic2.py -- (JD44) the masters of "HLK-Anlagenschema" (stencils/hvac_schematic, SH-187) for
# make_services.py, second part (drawing wave): the rest of Visio's stencil.  The air side docks into
# the ducts of the diagram (20 mm wide on paper; hs_schematic.part, ducts.in_duct): mixing chamber,
# volume flow controller, fan housing, heating/cooling coil, flow measuring section, heat recovery,
# silencer (svc_common/air.py, DIN EN 12792).  The water side are symbols on paper in JD38's look:
# valves and in-line parts sit in the pipe they are dropped on (kind "inline"), the plant (chiller,
# cooling tower, converter, heat exchanger, general device) is JD38's drawing under a NameU of its own;
# boiler, flow switch, motor starter, actuator, pipe connection and flow arrow are drawn here.  What is
# not taken from a norm's figure is marked "Deutung".

from make_pid import T, Sym, Choice, line, body, ink, circle, rect, path, dashed, letters, zigzag
from make_services import share
from ducts import choice_rows
from hs_schematic import part, p
from sym_heat2 import flame
import air

SYMBOLS = []
EQ = "HVAC;Equipment"
VALVE = "HVAC;Valve"
THROUGH = [(0, 5, "L"), (10, 5, "R")]


def shared(module, nameu, new_nameu, note, **kw):
    """share() with a note of our own before JD38's comment (which share() writes last)"""
    c = share(module, nameu, new_nameu, **kw)
    c.comment = note + "\n" + c.comment
    return c


def kw(de, en, es, it, fr):
    return T(de + ", Anlagenschema, RLT, HLK", en + ", control diagram, AHU, HVAC", es + ", esquema, climatización", it + ", schema, HVAC",
             fr + ", schéma, CVC")


# ================================================================ the air side (docks into a duct)

part("mixing_chamber", "AHU mixing chamber",
     T("Mischkammer", "Mixing box", "Caja de mezcla", "Camera di miscela", "Caisson de mélange"),
     p("Mischkammer nach DIN EN 12792: Außen- und Umluft treffen sich; der zweite Luftstrom klebt oben oder unten.",
       "Mixing box to EN 12792: outdoor and recirculation air meet; the second air stream glues at the top or bottom.",
       "Caja de mezcla según EN 12792: el aire exterior y el recirculado se encuentran; la segunda corriente se pega arriba o abajo.",
       "Camera di miscela secondo EN 12792: aria esterna e di ricircolo si incontrano; il secondo flusso si incolla in alto o in basso.",
       "Caisson de mélange selon l'EN 12792 : l'air neuf et l'air recyclé se rejoignent ; le second flux se colle en haut ou en bas."),
     kw("Mischkammer, Mischteil, Mischluft, Mehrfachgebläse, Umluft, Außenluft", "mixing box, mixing chamber, mixing section, recirculation",
        "caja de mezcla, cámara de mezcla, recirculación", "camera di miscela, ricircolo", "caisson de mélange, chambre de mélange, recyclage"),
     air.mixing(),
     "Mischkammer (SH-187, Visio: Mehrfachgebläse): Kasten, zwei Linien von den linken Ecken treffen sich und laufen\n"
     "weiter (Deutung); Punkte auch oben und unten für den zweiten Kanal.",
     points=[("Width*0.5", "0", "0", "1")], into=SYMBOLS)

VAV_L = T("Bauart", "Kind", "Tipo", "Tipo", "Type")
VAV_P = T("Einkanal- oder Zweikanal-Volumenstromregler (Warm- und Kaltluft)", "Single or dual duct VAV box (warm and cold air)",
          "Regulador de caudal de uno o dos conductos (aire caliente y frío)", "Regolatore di portata a uno o due canali (aria calda e fredda)",
          "Régulateur de débit simple ou double gaine (air chaud et froid)")
VAV_O = T("Einkanal;Zweikanal", "Single duct;Dual duct", "Un conducto;Dos conductos", "Un canale;Due canali", "Simple gaine;Double gaine")
vu, vp, va = choice_rows("Kind", VAV_L, VAV_P, VAV_O, 0)
part("vav_box", "AHU VAV box",
     T("Volumenstromregler", "VAV box", "Regulador de caudal", "Regolatore di portata", "Régulateur de débit"),
     p("Volumenstromregler nach DIN EN 12792: Kasten mit dem Pfeil der Verstellbarkeit; Einkanal oder Zweikanal im Kontextmenü.",
       "Variable air volume box to EN 12792: a box with the arrow of adjustability; single or dual duct in the context menu.",
       "Regulador de caudal variable según EN 12792: caja con la flecha de regulación; uno o dos conductos en el menú contextual.",
       "Regolatore di portata variabile secondo EN 12792: riquadro con la freccia di regolazione; uno o due canali nel menu contestuale.",
       "Régulateur de débit variable selon l'EN 12792 : boîte avec la flèche de réglage ; simple ou double gaine dans le menu contextuel."),
     kw("Volumenstromregler, VVS, VAV, VAV-Box, DD-VAV-Box, Zweikanal, Regler", "VAV box, variable air volume, dual duct, DD VAV box, controller",
        "regulador de caudal, VAV, doble conducto", "regolatore di portata, VAV, doppio canale", "régulateur de débit, VAV, double gaine"),
     air.vav(),
     "Volumenstromregler (SH-187, Visio: VAV-Box / DD-VAV-Box als Bauart Einkanal / Zweikanal): Kasten mit dem Pfeil der\n"
     "Verstellbarkeit über die Mitte, die Spitze als Umriss; Zweikanal: der Eintritt durch eine Linie geteilt (Deutung).",
     user=vu, props=vp, actions=va, into=SYMBOLS)

part("fan_housing", "AHU fan housing",
     T("Ventilatorgehäuse", "Fan housing", "Carcasa del ventilador", "Coclea del ventilatore", "Volute de ventilateur"),
     p("Spiralgehäuse eines Radialventilators mit Laufrad und Austritt.", "Spiral casing of a centrifugal fan with impeller and outlet.",
       "Carcasa espiral de un ventilador centrífugo con rodete y salida.", "Coclea di un ventilatore centrifugo con girante e uscita.",
       "Volute d'un ventilateur centrifuge avec roue et sortie."),
     kw("Ventilatorgehäuse, Gebläsegehäuse, Spiralgehäuse, Radialventilator, Laufrad", "fan housing, fan scroll, spiral casing, centrifugal fan",
        "carcasa del ventilador, voluta, ventilador centrífugo", "coclea, chiocciola, ventilatore centrifugo", "volute, carter de ventilateur, ventilateur centrifuge"),
     air.fan_housing(),
     "Ventilatorgehäuse (SH-187, Visio: Gebläsegehäuse): das Spiralgehäuse als eine Fläche, die Wand von der Zunge oben\n"
     "rechts im Uhrzeigersinn einmal herum (0,62 bis 0,95 des Kreises), der Austritt oben nach rechts bis an das Ende\n"
     "des Teils; darin das Laufrad mit Nabe (Deutung).", into=SYMBOLS)

part("heating_cooling_coil", "AHU heating cooling coil",
     T("Heiz-/Kühlregister", "Heating/cooling coil", "Batería de calor y frío", "Batteria calda e fredda", "Batterie chaude et froide"),
     p("Kombiniertes Heiz- und Kühlregister nach DIN EN 12792: Kasten mit Diagonale, Plus und Minus.",
       "Combined heating and cooling coil to EN 12792: a box with a diagonal, plus and minus.",
       "Batería combinada de calor y frío según EN 12792: caja con diagonal, más y menos.",
       "Batteria combinata calda e fredda secondo EN 12792: riquadro con diagonale, più e meno.",
       "Batterie combinée chaude et froide selon l'EN 12792 : boîte avec diagonale, plus et moins."),
     kw("Heiz-/Kühlregister, Heizregister, Kühlregister, Change-over, Register", "heating/cooling coil, change-over coil, coil",
        "batería de calor y frío, batería reversible", "batteria calda e fredda, batteria reversibile", "batterie chaude et froide, batterie réversible"),
     air.heat_cool(),
     "Heiz-/Kühlregister (SH-187, Visio: Heiz-/Kühlschlange): Kasten, Diagonale, Plus oben links, Minus unten rechts\n"
     "(DIN EN 12792, Deutung).", into=SYMBOLS)

part("flow_measuring", "AHU flow measuring station",
     T("Volumenstrommessung", "Air flow measuring station", "Medición de caudal", "Misura di portata", "Mesure de débit"),
     p("Messstrecke für den Volumenstrom: Kasten mit dem Messgitter (Linie mit drei Messpunkten).",
       "Air flow measuring station: a box with the measuring grid (a line with three measuring points).",
       "Tramo de medición de caudal: caja con la rejilla de medición (línea con tres puntos de medida).",
       "Tratto di misura della portata: riquadro con la griglia di misura (linea con tre punti di misura).",
       "Station de mesure de débit : boîte avec la grille de mesure (ligne avec trois points de mesure)."),
     kw("Volumenstrommessung, Luftstromstation, Messgitter, Messkreuz, Durchflussmessung", "air flow measuring station, flow grid, measuring cross",
        "medición de caudal, estación de caudal, rejilla de medición", "misura di portata, griglia di misura", "mesure de débit, grille de mesure"),
     air.flow_measure(),
     "Volumenstrommessung (SH-187, Visio: Luftstromstation): Kasten mit dem Messgitter quer zum Kanal, drei Messpunkte als\n"
     "Kreise auf der Linie (Deutung).", into=SYMBOLS)

HR_L = T("Bauart", "Kind", "Tipo", "Tipo", "Type")
HR_P = T("Plattenwärmeübertrager (Kreuzstrom) oder Rotationswärmeübertrager", "Plate heat exchanger (cross flow) or rotary heat exchanger",
         "Recuperador de placas (flujo cruzado) o rotativo", "Recuperatore a piastre (flusso incrociato) o rotativo",
         "Échangeur à plaques (flux croisés) ou roue rotative")
HR_O = T("Plattenwärmeübertrager;Rotationswärmeübertrager", "Plate heat exchanger;Rotary wheel", "Recuperador de placas;Rueda rotativa",
         "Recuperatore a piastre;Ruota rotativa", "Échangeur à plaques;Roue rotative")
hu, hp, ha = choice_rows("Kind", HR_L, HR_P, HR_O, 0)
part("heat_recovery", "AHU heat recovery",
     T("Wärmerückgewinnung", "Heat recovery", "Recuperación de calor", "Recupero di calore", "Récupération de chaleur"),
     p("Wärmerückgewinnung nach DIN EN 12792, in Zuluft- und Abluftkanal je einmal: Plattenwärmeübertrager oder Rotationswärmeübertrager im Kontextmenü.",
       "Heat recovery to EN 12792, once in the supply and once in the extract duct: plate exchanger or rotary wheel in the context menu.",
       "Recuperación de calor según EN 12792, una vez en impulsión y otra en extracción: de placas o rotativa en el menú contextual.",
       "Recupero di calore secondo EN 12792, una volta in mandata e una in ripresa: a piastre o rotativo nel menu contestuale.",
       "Récupération de chaleur selon l'EN 12792, une fois dans le soufflage et une fois dans la reprise : à plaques ou roue dans le menu contextuel."),
     kw("Wärmerückgewinnung, WRG, Wärmetauscher, Plattenwärmeübertrager, Kreuzstrom, Rotationswärmeübertrager, Wärmerad",
        "heat recovery, heat exchanger, plate heat exchanger, cross flow, rotary wheel, thermal wheel",
        "recuperación de calor, recuperador, intercambiador de placas, rueda", "recupero di calore, recuperatore, scambiatore a piastre, ruota",
        "récupération de chaleur, récupérateur, échangeur à plaques, roue"),
     air.heat_recovery(),
     "Wärmerückgewinnung (SH-187, zu Visio: Wärmetauscher): Kasten; Plattenwärmeübertrager mit beiden Diagonalen\n"
     "(Kreuzstrom), Rotationswärmeübertrager mit dem Rad von der Seite (schmale Ellipse) auf seiner Welle (Deutung nach\n"
     "DIN EN 12792).  Liegt einmal im Zuluft- und einmal im Abluftkanal; der Wärmetauscher der Wasserseite ist ein\n"
     "eigener Master.",
     user=hu, props=hp, actions=ha, into=SYMBOLS)

part("silencer", "AHU silencer",
     T("Schalldämpfer", "Silencer", "Silenciador", "Silenziatore", "Silencieux"),
     p("Schalldämpfer nach DIN EN 12792: Kasten mit den Kulissen als Wellen.", "Silencer to EN 12792: a box with the baffles as waves.",
       "Silenciador según EN 12792: caja con los bafles como ondas.", "Silenziatore secondo EN 12792: riquadro con i setti come onde.",
       "Silencieux selon l'EN 12792 : boîte avec les baffles en ondes."),
     kw("Schalldämpfer, Kulissenschalldämpfer, Dämpfer", "silencer, sound attenuator, splitter silencer", "silenciador, atenuador",
        "silenziatore, attenuatore", "silencieux, atténuateur"),
     air.silencer(),
     "Schalldämpfer (SH-187, kein eigenes Visio-Shape im Anlagenschema; wie Schalldämpfer in HLK-Geräte): 30 mm lang, drei\n"
     "Wellen längs (Deutung).", length=(30, 1.2), into=SYMBOLS)

# ================================================================ the water side

SYMBOLS.append(shared(
    "sym_valves", "Control valve", "HVAC two-way valve", "Zweiwegeventil (SH-187, Visio: Ventil): das Stellventil, abgelegt mit Elektroantrieb.",
    file="two_way_valve", categories=VALVE, defaults={"Actuator": 1},
    names=T("Zweiwegeventil", "Two-way valve", "Válvula de dos vías", "Valvola a due vie", "Vanne deux voies")))

SYMBOLS.append(Sym(
    "HVAC flow switch", "flow_switch", 10, 20,
    T("Strömungswächter", "Flow switch", "Interruptor de flujo", "Flussostato", "Contrôleur de débit"),
    T("Strömungswächter (Paddelschalter) in der Wasserleitung: das Paddel in der Strömung, darüber der Schließer; setzt sich in die Leitung, die Wirklinie klebt oben.",
      "Flow switch (paddle switch) in a water pipe: the paddle in the flow, the make contact above it; sits in the pipe, the signal line glues at the top.",
      "Interruptor de flujo (de paleta) en la tubería de agua: la paleta en el flujo, encima el contacto; se inserta en la tubería, la línea de señal se pega arriba.",
      "Flussostato (a paletta) nella tubazione dell'acqua: la paletta nel flusso, sopra il contatto; si inserisce nella tubazione, la linea di segnale si incolla in alto.",
      "Contrôleur de débit (à palette) dans la conduite d'eau : la palette dans l'écoulement, le contact au-dessus ; s'insère dans la conduite, la ligne de signal se colle en haut."),
    T("Strömungswächter, Strömungsschalter, Paddelschalter, Durchflusswächter, Wasserflussschalter, Anlagenschema, HLK",
      "flow switch, paddle switch, water flow switch, control diagram, HVAC", "interruptor de flujo, de paleta, esquema",
      "flussostato, interruttore a paletta, schema", "contrôleur de débit, débitmètre à palette, schéma"),
    THROUGH + [(5, 20, "U")],
    [line((0, 5), (10, 5)), line((5, 5), (5, 1.8)), ink((4.2, 0.6), (5.8, 0.6), (5.8, 1.8), (4.2, 1.8)),
     dashed((5, 5.6), (5, 10), dash=1.0, gap=0.8), rect(0, 10, 10, 20),
     line((5, 10), (5, 12.5)), line((5, 12.5), (7.6, 16.8)), line((5, 16.4), (5, 20))],
    text="left", kind="inline", categories=VALVE,
    comment="Strömungswächter (SH-187, Visio: Wasserflussschalter): Kasten 10 x 20 mm, unten die Leitung mit dem Paddel\n"
            "(Teil Ink) in der Strömung, gestrichelt die Verbindung zum Schalter, im Kasten darüber ein Schließer nach\n"
            "IEC 60617 (Deutung); setzt sich in die Leitung (Punkte 1/2), Punkt 3 oben für die Wirklinie.",
))

SYMBOLS.append(shared(
    "sym_heat2", "Refrigeration unit", "HVAC chiller", "Kältemaschine (SH-187, Visio: Kühler).", file="chiller", categories=EQ,
    names=T("Kältemaschine", "Chiller", "Enfriadora", "Refrigeratore", "Groupe froid"),
    keywords=T("Kältemaschine, Kühler, Kaltwassersatz, Kühlaggregat, Chiller, Kaltwasser, HLK", "chiller, water chiller, refrigeration unit, chilled water, HVAC",
               "enfriadora, unidad de refrigeración, agua fría", "refrigeratore, gruppo frigorifero, acqua refrigerata",
               "groupe froid, groupe frigorifique, eau glacée")))

SYMBOLS.append(shared(
    "sym_heat", "Cooling tower", "HVAC cooling tower", "Kühlturm (SH-187, Visio: Kühlturm): abgelegt als Zelle mit Ventilator oben.",
    file="cooling_tower", categories=EQ, defaults={"Kind": 1}))

SYMBOLS.append(shared(
    "sym_heat", "Shell and tube heat exchanger", "HVAC converter",
    "Umformer (SH-187, Visio: Konverter): Deutung als Dampf-Wasser- bzw. Wasser-Wasser-Umformer (engl. converter), also ein\n"
    "Rohrbündel-Wärmeübertrager.",
    file="converter", categories=EQ,
    names=T("Umformer", "Converter", "Intercambiador vapor-agua", "Scambiatore vapore-acqua", "Échangeur vapeur-eau"),
    desc=T("Umformer (Dampf-Wasser- oder Wasser-Wasser-Wärmeübertrager der Heizzentrale) nach ISO 10628: Rohrbündel im Mantel; Rohrseite links und rechts, Mantelseite oben und unten.",
           "Converter (steam-to-water or water-to-water heat exchanger of a plant room) to ISO 10628: tube bundle in a shell; tube side left and right, shell side top and bottom.",
           "Intercambiador vapor-agua o agua-agua de la central según ISO 10628: haz de tubos en carcasa; lado de tubos a izquierda y derecha, carcasa arriba y abajo.",
           "Scambiatore vapore-acqua o acqua-acqua della centrale secondo ISO 10628: fascio tubiero nel mantello; lato tubi a sinistra e a destra, mantello in alto e in basso.",
           "Échangeur vapeur-eau ou eau-eau de la chaufferie selon l'ISO 10628 : faisceau de tubes dans une calandre ; côté tubes à gauche et à droite, calandre en haut et en bas."),
    keywords=T("Umformer, Konverter, Dampf-Wasser-Umformer, Wärmeübertrager, Rohrbündel, Fernwärme, HLK",
               "converter, steam-to-water converter, heat exchanger, shell and tube, district heating, HVAC",
               "intercambiador vapor-agua, convertidor, haz tubular", "scambiatore vapore-acqua, convertitore, fascio tubiero",
               "échangeur vapeur-eau, convertisseur, faisceau tubulaire")))

SYMBOLS.append(shared(
    "sym_heat", "Heat exchanger", "HVAC heat exchanger", "Wärmetauscher (SH-187, Visio: Wärmetauscher): Wasserseite; die Wärmerückgewinnung der\n"
    "Luftseite ist ein eigener Master.", file="heat_exchanger", categories=EQ,
    names=T("Wärmetauscher", "Heat exchanger", "Intercambiador de calor", "Scambiatore di calore", "Échangeur de chaleur")))

SYMBOLS.append(Sym(
    "HVAC boiler", "boiler", 20, 30,
    T("Heizkessel", "Boiler", "Caldera", "Caldaia", "Chaudière"),
    T("Heizkessel (Warmwasserkessel): Kessel mit der Flamme und dem Heizwasser darüber; Rücklauf links, Vorlauf rechts, Abgas oben.",
      "Heating boiler (hot water boiler): the boiler with the flame and the heating water above it; return left, flow right, flue gas at the top.",
      "Caldera de calefacción (de agua caliente): la caldera con la llama y el agua encima; retorno a la izquierda, impulsión a la derecha, humos arriba.",
      "Caldaia per riscaldamento (ad acqua calda): la caldaia con la fiamma e l'acqua sopra; ritorno a sinistra, mandata a destra, fumi in alto.",
      "Chaudière de chauffage (à eau chaude) : la chaudière avec la flamme et l'eau au-dessus ; retour à gauche, départ à droite, fumées en haut."),
    T("Heizkessel, Kessel, Boiler, Wärmeerzeuger, Brenner, Vorlauf, Rücklauf, Anlagenschema, HLK",
      "boiler, heating boiler, hot water boiler, heat generator, burner, control diagram, HVAC", "caldera, caldera de calefacción, generador de calor, quemador",
      "caldaia, generatore di calore, bruciatore", "chaudière, générateur de chaleur, brûleur"),
    [(0, 20, "L"), (20, 20, "R"), (10, 30, "U")],
    [rect(0, 0, 20, 30), line((0, 20), (3, 20)), zigzag(3, 17, 20, 3, 2.5), line((17, 20), (20, 20)), flame(10, 3, 9, 6)],
    text="bottom", categories=EQ,
    comment="Heizkessel (SH-187, Visio: Boiler): Kessel 20 x 30 mm, unten die Flamme (Teil Ink, wie JD38s Kessel), darüber\n"
            "das Heizwasser als Rohrschlange von Rücklauf (links) zu Vorlauf (rechts), Abgas oben (Deutung; JD38s Kessel ist\n"
            "ein Dampfkessel mit Trommel).",
))

SYMBOLS.append(shared(
    "sym_instruments2", "General device", "HVAC general device", "Gerät allgemein (SH-187, Visio: Geräte).", file="general_device",
    categories=EQ))

MS = Choice("Kind", T("Anlauf", "Starting", "Arranque", "Avviamento", "Démarrage"),
            T("Direktanlauf (Schütz), Stern-Dreieck-Anlauf oder Frequenzumrichter", "Direct-on-line (contactor), star-delta or frequency converter",
              "Arranque directo (contactor), estrella-triángulo o variador de frecuencia", "Avviamento diretto (contattore), stella-triangolo o inverter",
              "Démarrage direct (contacteur), étoile-triangle ou variateur de fréquence"),
            [T("Direktanlauf", "Direct-on-line", "Arranque directo", "Avviamento diretto", "Démarrage direct"),
             T("Stern-Dreieck", "Star-delta", "Estrella-triángulo", "Stella-triangolo", "Étoile-triangle"),
             T("Frequenzumrichter", "Frequency converter", "Variador de frecuencia", "Inverter", "Variateur de fréquence")], 0)
tilde = lambda x, y, show: path([("M", x - 2, y), ("A", x, y, x - 1, y + 0.9), ("A", x + 2, y, x + 1, y - 0.9)], show=show)
SYMBOLS.append(Sym(
    "HVAC motor starter", "motor_starter", 20, 10,
    T("Motorstarter", "Motor starter", "Arrancador de motor", "Avviatore del motore", "Démarreur de moteur"),
    T("Motorstarter (Anlasser) nach IEC 60617: Kasten mit Schließer (Direktanlauf), Stern und Dreieck oder dem Umrichter; Netz links, Motor rechts, Steuerung oben.",
      "Motor starter to IEC 60617: a box with a make contact (direct-on-line), star and delta or the converter; supply left, motor right, control at the top.",
      "Arrancador de motor según IEC 60617: caja con contacto (arranque directo), estrella y triángulo o el variador; red a la izquierda, motor a la derecha, mando arriba.",
      "Avviatore del motore secondo IEC 60617: riquadro con contatto (avviamento diretto), stella e triangolo o l'inverter; rete a sinistra, motore a destra, comando in alto.",
      "Démarreur de moteur selon l'IEC 60617 : boîte avec contact (démarrage direct), étoile et triangle ou le variateur ; réseau à gauche, moteur à droite, commande en haut."),
    T("Motorstarter, Anlasser, Schütz, Stern-Dreieck, Frequenzumrichter, Sanftanlauf, Anlagenschema, HLK",
      "motor starter, starter, contactor, star-delta, frequency converter, VFD, control diagram, HVAC",
      "arrancador, contactor, estrella-triángulo, variador de frecuencia", "avviatore, contattore, stella-triangolo, inverter",
      "démarreur, contacteur, étoile-triangle, variateur de fréquence"),
    [(0, 5, "L"), (20, 5, "R"), (10, 10, "U"), (10, 0, "D")],
    [rect(0, 0, 20, 10),
     line((3, 5), (8, 5), show="User.Kind=0"), line((8, 5), (12.4, 7.6), show="User.Kind=0"), line((12, 5), (17, 5), show="User.Kind=0"),
     line((4, 7.5), (6, 5.5), (8, 7.5), show="User.Kind=1"), line((6, 5.5), (6, 2.5), show="User.Kind=1"),
     line((12, 2.5), (16, 2.5), (14, 7.5), (12, 2.5), show="User.Kind=1"),
     line((0, 0), (20, 10), show="User.Kind=2"), tilde(5, 7.2, "User.Kind=2"), tilde(15, 2.8, "User.Kind=2")],
    text=(28, 13), choices=[MS], categories=EQ,
    comment="Motorstarter (SH-187, Visio: Anlasser): Kasten 20 x 10 mm (IEC 60617 Anlasser allgemein, Deutung) mit der Art\n"
            "im Kontextmenü: Direktanlauf (Schließer), Stern-Dreieck (Stern und Dreieck), Frequenzumrichter (Umrichter-Diagonale\n"
            "mit Wechselstrom ein- und ausgangsseitig).",
))

ACT = Choice("Actuator", T("Antrieb", "Actuator", "Accionamiento", "Attuatore", "Actionneur"),
             T("Elektromotorisch, pneumatisch (Membran), Magnet oder thermisch", "Electric motor, pneumatic (diaphragm), solenoid or thermal",
               "Motor eléctrico, neumático (membrana), solenoide o térmico", "Motore elettrico, pneumatico (membrana), solenoide o termico",
               "Moteur électrique, pneumatique (membrane), solénoïde ou thermique"),
             [T("Elektromotor", "Electric motor", "Motor eléctrico", "Motore elettrico", "Moteur électrique"),
              T("Membran", "Diaphragm", "Membrana", "Membrana", "Membrane"),
              T("Magnet", "Solenoid", "Solenoide", "Solenoide", "Solénoïde"),
              T("Thermisch", "Thermal", "Térmico", "Termico", "Thermique")], 0)
SYMBOLS.append(Sym(
    "HVAC schematic actuator", "actuator", 10, 20,
    T("Stellantrieb", "Actuator", "Actuador", "Attuatore", "Servomoteur"),
    T("Stellantrieb für Klappe oder Ventil nach ISA 5.1: unten die Stange zum Stellglied, oben der Antrieb (Motor, Membran, Magnet, thermisch); die Wirklinie klebt oben.",
      "Actuator for a damper or valve to ISA 5.1: the stem to the final element below, the drive above (motor, diaphragm, solenoid, thermal); the signal line glues at the top.",
      "Actuador para compuerta o válvula según ISA 5.1: abajo el vástago, arriba el accionamiento (motor, membrana, solenoide, térmico); la línea de señal se pega arriba.",
      "Attuatore per serranda o valvola secondo ISA 5.1: sotto lo stelo, sopra l'azionamento (motore, membrana, solenoide, termico); la linea di segnale si incolla in alto.",
      "Servomoteur de registre ou de vanne selon l'ISA 5.1 : la tige en bas, l'entraînement en haut (moteur, membrane, solénoïde, thermique) ; la ligne de signal se colle en haut."),
    T("Stellantrieb, Regelantrieb, Klappenantrieb, Ventilantrieb, Stellmotor, Stellglied, Anlagenschema, HLK",
      "actuator, damper actuator, valve actuator, motor actuator, control diagram, HVAC", "actuador, servomotor, accionamiento de compuerta",
      "attuatore, servomotore, azionamento serranda", "servomoteur, actionneur, moteur de registre"),
    [(5, 0, "D"), (5, 20, "U")],
    [line((5, 0), (5, 10), show="User.Actuator=0"), circle(5, 15, 5, show="User.Actuator=0"), letters("M", 5, 13.6, 2.8, show="User.Actuator=0"),
     line((5, 0), (5, 15), show="User.Actuator=1"), path([("M", 0, 15), ("L", 10, 15), ("A", 0, 15, 5, 20)], kind="body", show="User.Actuator=1"),
     line((5, 0), (5, 12), show="User.Actuator>=2"), rect(1.5, 12, 8.5, 20, show="User.Actuator>=2"),
     letters("S", 5, 14.6, 2.8, show="User.Actuator=2"), letters("T", 5, 14.6, 2.8, show="User.Actuator=3")],
    text="right", choices=[ACT], categories=VALVE,
    comment="Stellantrieb (SH-187, Visio: Regelantrieb): Kasten 10 x 20 mm, die Stange von unten (Punkt 1 klebt an Klappe oder\n"
            "Ventil) zum Antrieb nach ISA 5.1 wie im Stellventil von JD38: Elektromotor (Kreis mit M), Membran (Kuppel), Magnet\n"
            "(Kasten mit S), thermisch (Kasten mit T, Deutung); Punkt 2 oben für die Wirklinie.",
))

PC = Choice("Kind", T("Richtung", "Direction", "Dirección", "Direzione", "Direction"),
            T("Die Rohre verlassen den Anschluss zur Seite und nach unten, zu beiden Seiten oder nach oben und unten",
              "The pipes leave the connection to the side and down, to both sides or up and down",
              "Los tubos salen de la conexión hacia el lado y abajo, a ambos lados o arriba y abajo",
              "I tubi lasciano l'attacco di lato e in basso, ai due lati o in alto e in basso",
              "Les tubes quittent le raccord sur le côté et vers le bas, des deux côtés ou en haut et en bas"),
            [T("Seite/Unten", "Side/bottom", "Lado/abajo", "Lato/basso", "Côté/bas"),
             T("Seite/Seite", "Side/side", "Lado/lado", "Lato/lato", "Côté/côté"),
             T("Oben/Unten", "Top/bottom", "Arriba/abajo", "Alto/basso", "Haut/bas")], 0)
SYMBOLS.append(Sym(
    "HVAC pipe connection", "pipe_connection", 20, 20,
    T("Rohranschluss", "Pipe connection", "Conexión de tubería", "Attacco tubazione", "Raccordement de tuyauterie"),
    T("Rohranschluss an Register oder Gerät: der Anschlusskasten mit zwei Rohren, zur Seite und nach unten, zu beiden Seiten oder nach oben und unten (Kontextmenü); die Leitungen kleben an den Enden.",
      "Pipe connection at a coil or unit: the connection box with two pipes, to the side and down, to both sides or up and down (context menu); the pipes glue to the ends.",
      "Conexión de tubería en batería o equipo: la caja de conexión con dos tubos, al lado y abajo, a ambos lados o arriba y abajo (menú contextual); las tuberías se pegan a los extremos.",
      "Attacco tubazione a batteria o apparecchio: la scatola di attacco con due tubi, di lato e in basso, ai due lati o in alto e in basso (menu contestuale); le tubazioni si incollano alle estremità.",
      "Raccordement à une batterie ou un appareil : le boîtier avec deux tubes, sur le côté et vers le bas, des deux côtés ou en haut et en bas (menu contextuel) ; les conduites se collent aux extrémités."),
    T("Rohranschluss, Rohrverbindung, Anschluss seitlich, Anschluss unten, Vorlauf, Rücklauf, Anlagenschema, HLK",
      "pipe connection, side connection, bottom connection, top connection, flow, return, control diagram, HVAC",
      "conexión de tubería, conexión lateral, conexión inferior", "attacco tubazione, attacco laterale, attacco inferiore",
      "raccordement, raccord latéral, raccord inférieur"),
    [("raw", "IF(User.Kind=2,Width*0.5,0)", "IF(User.Kind=2,Height,Height*0.5)", "IF(User.Kind=2,0,1)", "IF(User.Kind=2,-1,0)"),
     ("raw", "IF(User.Kind=1,Width,Width*0.5)", "IF(User.Kind=1,Height*0.5,0)", "IF(User.Kind=1,-1,0)", "IF(User.Kind=1,0,1)")],
    [rect(6, 6, 14, 14),
     line((0, 10), (6, 10), show="User.Kind<>2"), line((10, 6), (10, 0), show="User.Kind<>1"),
     line((14, 10), (20, 10), show="User.Kind=1"), line((10, 14), (10, 20), show="User.Kind=2")],
    text=(26, 23), choices=[PC], categories=VALVE,
    comment="Rohranschluss (SH-187, Visio: Seite/Unterseite-, Seite/Seite-, Oben/Unten-Rohrverbindung als Richtung im\n"
            "Kontextmenü): Anschlusskasten 8 x 8 mm in der Mitte mit zwei Rohrstutzen bis an den Rand; die beiden\n"
            "Verbindungspunkte wandern mit der Richtung (Formeln).  Deutung.",
))

SYMBOLS.append(Sym(
    "HVAC flow arrow", "flow_arrow", 10, 10,
    T("Fließrichtungspfeil", "Flow arrow", "Flecha de sentido de flujo", "Freccia del senso di flusso", "Flèche de sens d'écoulement"),
    T("Fließrichtungspfeil nach ISO 10628 in der Rohrleitung: ein volles Dreieck; setzt sich in die Leitung, auf die es fällt.",
      "Flow direction arrow to ISO 10628 in a pipe: a solid triangle; sits in the pipe it is dropped on.",
      "Flecha de sentido de flujo según ISO 10628 en la tubería: un triángulo lleno; se inserta en la tubería.",
      "Freccia del senso di flusso secondo ISO 10628 nella tubazione: un triangolo pieno; si inserisce nella tubazione.",
      "Flèche de sens d'écoulement selon l'ISO 10628 dans la conduite : un triangle plein ; s'insère dans la conduite."),
    T("Fließrichtung, Flussrichtung, Pfeil, Strömungsrichtung, Rohrleitung, Anlagenschema, HLK",
      "flow direction, flow arrow, direction arrow, pipe, control diagram, HVAC", "sentido de flujo, flecha, tubería",
      "senso di flusso, freccia, tubazione", "sens d'écoulement, flèche, conduite"),
    THROUGH, [line((0, 5), (10, 5)), ink((7.5, 5), (2.5, 7.5), (2.5, 2.5))],
    text="top", kind="inline", categories=VALVE,
    comment="Fließrichtungspfeil (SH-187, Visio: Flussrichtung f. Rohre): Kasten 10 x 10 mm, die Leitung durch, darauf das volle\n"
            "Dreieck 5 x 5 mm (Teil Ink, ISO 10628-2); setzt sich in die Leitung (Punkte 1/2).",
))

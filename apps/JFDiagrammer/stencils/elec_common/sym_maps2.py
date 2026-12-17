# sym_maps2.py -- (JD35) more symbols of "Kraftwerke und Stationen" (stencils/elec_maps, SH-066) for
# make_electrical.py: radio stations (IEC 60617-10 and -11) and telecommunication stations (telephone,
# telegraphy) for site and network plans, after the system of IEC 60617 in its DIN EN form (F14), drawn
# anew.  Like the probe's stations (sym_maps.py) a 10 x 10 mm box, the station a circle 8 mm (tinted),
# inside the mark of the kind; the marks are an own plain drawing built from the antenna of IEC 60617-10
# (a stem with two arms) and simple pictures (dish, vehicle, satellite), the norm text was not at hand.
# Coordinates in mm inside the box (x right, y up); a connection point in the middle of each side.

import math

from make_electrical import T, Sym, Choice, line, rect, circle, ink, path

SYMBOLS = []
CAT = "Electrical;Map"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def r3(v):
    return round(v, 3)


SIDES = [(5, 0, "D"), (10, 5, "R"), (5, 10, "U"), (0, 5, "L")]
KIND = T("Art", "Kind", "Tipo", "Tipo", "Type")


def antenna(x, y0, y1, show):
    """the antenna of IEC 60617-10 small: a stem from y0 to y1, two arms from 2.2 mm below its top"""
    return [line((x, y0), (x, y1), show=show), line((x - 1.4, y1), (x, y1 - 2.2), (x + 1.4, y1), show=show)]


def dish(vx, vy, deg, show, r=2.0, span=50):
    """a dish antenna: an arc of radius r through its vertex (vx, vy), open towards the angle deg"""
    cx, cy = vx + r * math.cos(math.radians(deg)), vy + r * math.sin(math.radians(deg))
    p = lambda a: (r3(cx + r * math.cos(math.radians(a))), r3(cy + r * math.sin(math.radians(a))))  # noqa: E731
    back = deg + 180
    return path([("M",) + p(back - span), ("A",) + p(back) + p(back - span / 2), ("A",) + p(back + span) + p(back + span / 2)],
                show=show)


# ---------------------------------------------------------------- radio station
RADIO = [T("Ortsfest, Form 1", "Fixed, form 1", "Fija, forma 1", "Fissa, forma 1", "Fixe, forme 1"),
         T("Ortsfest, Form 2 (Mast)", "Fixed, form 2 (mast)", "Fija, forma 2 (mástil)", "Fissa, forma 2 (traliccio)", "Fixe, forme 2 (mât)"),
         T("Tragbar", "Portable", "Portátil", "Portatile", "Portable"),
         T("Beweglich (Fahrzeug)", "Mobile (vehicle)", "Móvil (vehículo)", "Mobile (veicolo)", "Mobile (véhicule)"),
         T("Peilfunkstelle", "Direction-finding station", "Estación radiogoniométrica", "Stazione radiogoniometrica",
           "Station radiogoniométrique"),
         T("Funkleitstelle", "Control station", "Estación de control", "Stazione di controllo", "Station de contrôle"),
         T("Endstelle", "Terminal station", "Estación terminal", "Stazione terminale", "Station terminale"),
         T("Relaisfunkstelle", "Relay station", "Estación repetidora", "Stazione ripetitrice", "Station relais"),
         T("Teilnehmerstelle", "Subscriber station", "Estación de abonado", "Stazione d'utente", "Station d'abonné"),
         T("Passiver Umsetzer", "Passive relay", "Repetidor pasivo", "Ripetitore passivo", "Relais passif"),
         T("Raumfunkstelle", "Space station", "Estación espacial", "Stazione spaziale", "Station spatiale"),
         T("Erdfunkstelle", "Earth station", "Estación terrena", "Stazione terrena", "Station terrienne")]


def k(i):
    return f"User.Kind={i}"


radio = [circle(5, 5, 4, show="User.Kind<>1")]
radio += antenna(5, 2.0, 7.6, k(0))                                                       # fixed, form 1
radio += [circle(5, 3.0, 2.2, show=k(1))] + antenna(5, 5.2, 9.4, k(1))                    # fixed, form 2: a mast
radio += [rect(3.7, 2.0, 6.3, 4.8, kind="line", show=k(2))] + antenna(5, 4.8, 7.8, k(2))  # portable: a set
radio += [rect(2.6, 2.8, 7.4, 4.4, kind="line", show=k(3)),                               # mobile: a vehicle
          circle(3.6, 2.25, 0.55, kind="line", show=k(3)), circle(6.4, 2.25, 0.55, kind="line", show=k(3))] + antenna(5, 4.4, 7.6, k(3))
radio += [line((5, 2.0), (5, 4.6), show=k(4)), rect(3.6, 4.6, 6.4, 7.4, kind="line", show=k(4))]   # direction finding: a loop
radio += [circle(5, 5, 3.3, kind="line", show=k(5))] + antenna(5, 2.4, 7.2, k(5))           # control station: a double ring
radio += [line((5, 2.0), (5, 6.0), show=k(6)), dish(5, 6.0, 0, k(6))]                     # terminal: one dish
radio += [line((5, 2.0), (5, 6.0), show=k(7)), line((4.5, 6.0), (5.5, 6.0), show=k(7)),
          dish(5.5, 6.0, 0, k(7)), dish(4.5, 6.0, 180, k(7))]                               # relay: two dishes back to back
radio += [line((3.4, 2.0), (6.6, 2.0), (6.6, 4.2), (5, 5.4), (3.4, 4.2), (3.4, 2.0), show=k(8))] + antenna(5, 5.4, 8.0, k(8))  # subscriber: a house
radio += [line((1.6, 5), (5, 5), (5, 1.6), show=k(9)),                                     # passive relay: a reflector
          ink((3.4, 6.6), (6.6, 3.4), (7.02, 3.82), (3.82, 7.02), show=k(9))]
radio += [rect(4.2, 4.2, 5.8, 5.8, kind="line", show=k(10)),                              # space station: a satellite
          rect(1.8, 4.5, 3.8, 5.5, kind="line", show=k(10)), rect(6.2, 4.5, 8.2, 5.5, kind="line", show=k(10)),
          line((3.8, 5), (4.2, 5), show=k(10)), line((5.8, 5), (6.2, 5), show=k(10))]
radio += [line((3.4, 2.2), (5.8, 2.2), show=k(11)), line((4.6, 2.2), (4.6, 4.4), show=k(11)),  # earth station: a dish to the sky
          dish(4.6, 4.4, 45, k(11)), line((4.6, 4.4), (5.73, 5.53), show=k(11))]

add(Sym(
    "Radio station", "radio_station", 10, 10,
    T("Funkstelle", "Radio station", "Estación de radio", "Stazione radio", "Station radioélectrique"),
    T("Funkstelle für Lage- und Netzpläne nach der Systematik von IEC 60617-10/-11: ein Kreis, innen das Kennzeichen der Art (ortsfest, tragbar, beweglich, Peil-, Leit-, End-, Relais-, Teilnehmer-, Raum- oder Erdfunkstelle).",
      "Radio station for site and network plans after the system of IEC 60617-10/-11: a circle, inside the mark of the kind (fixed, portable, mobile, direction-finding, control, terminal, relay, subscriber, space or earth station).",
      "Estación de radio para planos de situación y de red según el sistema de IEC 60617-10/-11: un círculo con la marca del tipo (fija, portátil, móvil, radiogoniométrica, de control, terminal, repetidora, de abonado, espacial o terrena).",
      "Stazione radio per planimetrie e schemi di rete secondo il sistema di IEC 60617-10/-11: un cerchio con il segno del tipo (fissa, portatile, mobile, radiogoniometrica, di controllo, terminale, ripetitrice, d'utente, spaziale o terrena).",
      "Station radioélectrique pour plans de situation et de réseau selon le système de la CEI 60617-10/-11 : un cercle avec la marque du type (fixe, portable, mobile, radiogoniométrique, de contrôle, terminale, relais, d'abonné, spatiale ou terrienne)."),
    T("Funkstelle, Funkstation, Sender, Relaisfunkstelle, Richtfunk, Erdfunkstelle, Satellit, IEC 60617-11",
      "radio station, transmitter, relay station, radio link, earth station, satellite, space station, IEC 60617-11",
      "estación de radio, emisora, repetidora, radioenlace, estación terrena, satélite, IEC 60617-11",
      "stazione radio, trasmettitore, ripetitore, ponte radio, stazione terrena, satellite, IEC 60617-11",
      "station radioélectrique, émetteur, relais, faisceau hertzien, station terrienne, satellite, CEI 60617-11"),
    SIDES, radio, text="right",
    choices=[Choice("Kind", KIND,
                    T("Die Art der Funkstelle", "The kind of radio station", "El tipo de estación de radio", "Il tipo di stazione radio",
                      "Le type de station radioélectrique"), RADIO)],
    comment="Funkstelle (Systematik von IEC 60617-10/-11): Kreis 8 mm, darin das Kennzeichen der Art (Kontextmenü), eigene\n"
            "schlichte Zeichnung aus der Antenne (Stiel mit zwei Armen, IEC 60617-10) und einfachen Bildern: ortsfest\n"
            "Form 1 (Antenne im Kreis), Form 2 (Antenne als Mast auf einem kleinen Kreis), tragbar (Gerät mit\n"
            "Antenne), beweglich (Fahrzeug mit Rädern), Peilfunkstelle (Rahmenantenne), Funkleitstelle (Doppelring),\n"
            "Endstelle (ein Richtstrahler), Relaisfunkstelle (zwei Richtstrahler Rücken an Rücken), Teilnehmerstelle\n"
            "(Haus mit Antenne), passiver Umsetzer (Spiegel), Raumfunkstelle (Satellit), Erdfunkstelle (Parabolspiegel\n"
            "zum Himmel).  Ein Master für Visios Funkstation 1/2, tragbare und mobile Funkstation, Funkpeilung,\n"
            "Funkleitstation, Endstation, Funkrelaisstation, Teilnehmerstation, passives Relais, Raumstation und\n"
            "Erdfunkstation.  Unsicher: alle Innenkennzeichen (eigene Zeichnung, Normform nicht zur Hand).",
))

# ---------------------------------------------------------------- telecommunication station (telephone, telegraphy)
TELE_KIND = [T("Fernsprechen", "Telephony", "Telefonía", "Telefonia", "Téléphonie"),
             T("Telegrafie", "Telegraphy", "Telegrafía", "Telegrafia", "Télégraphie")]
TELE_FORM = [T("Stelle (Kreis)", "Station (circle)", "Estación (círculo)", "Stazione (cerchio)", "Poste (cercle)"),
             T("Gerät (Kasten)", "Set (box)", "Aparato (caja)", "Apparecchio (riquadro)", "Appareil (boîte)")]
tele = [circle(5, 5, 4, show="User.Form=0"), rect(1, 2, 9, 8, show="User.Form=1")]
# telephone: a handset over the set
tele += [path([("M", 3.0, 5.0), ("A", 7.0, 5.0, 5, 6.4)], show="User.Kind=0"),
         ink((2.2, 4.0), (3.6, 4.0), (3.6, 5.0), (2.2, 5.0), show="User.Kind=0"),
         ink((6.4, 4.0), (7.8, 4.0), (7.8, 5.0), (6.4, 5.0), show="User.Kind=0"),
         line((2.6, 2.6), (7.4, 2.6), (6.6, 3.6), (3.4, 3.6), (2.6, 2.6), show="User.Kind=0")]
# telegraphy: a Morse sign, dash dot dash
tele += [line((2.3, 5), (4.1, 5), show="User.Kind=1"), circle(5, 5, 0.4, kind="ink", show="User.Kind=1"),
         line((5.9, 5), (7.7, 5), show="User.Kind=1")]
add(Sym(
    "Telecommunication station", "telecom_station", 10, 10,
    T("Fernmeldestelle", "Telecommunication station", "Estación de telecomunicación", "Stazione di telecomunicazione",
      "Poste de télécommunication"),
    T("Fernsprech- oder Telegrafiestelle für Lage- und Netzpläne: ein Kreis (Stelle) oder Kasten (Gerät) mit dem Kennzeichen Hörer oder Morsezeichen.",
      "Telephone or telegraph station for site and network plans: a circle (station) or box (set) with a handset or a Morse sign.",
      "Estación telefónica o telegráfica para planos de situación y de red: un círculo (estación) o caja (aparato) con un auricular o un signo Morse.",
      "Stazione telefonica o telegrafica per planimetrie e schemi di rete: un cerchio (stazione) o riquadro (apparecchio) con una cornetta o un segno Morse.",
      "Poste téléphonique ou télégraphique pour plans de situation et de réseau : un cercle (poste) ou une boîte (appareil) avec un combiné ou un signe Morse."),
    T("Fernsprechstelle, Telefon, Telegrafiestelle, Telegrafiegerät, Fernschreiber, Fernmeldestelle, IEC 60617-9",
      "telephone station, telephone, telegraph station, telegraph set, teleprinter, IEC 60617-9",
      "estación telefónica, teléfono, estación telegráfica, telégrafo, teletipo, IEC 60617-9",
      "stazione telefonica, telefono, stazione telegrafica, telegrafo, telescrivente, IEC 60617-9",
      "poste téléphonique, téléphone, poste télégraphique, télégraphe, téléimprimeur, CEI 60617-9"),
    SIDES, tele, text="right",
    choices=[Choice("Kind", KIND,
                    T("Fernsprechen (Hörer) oder Telegrafie (Morsezeichen)", "Telephony (handset) or telegraphy (Morse sign)",
                      "Telefonía (auricular) o telegrafía (signo Morse)", "Telefonia (cornetta) o telegrafia (segno Morse)",
                      "Téléphonie (combiné) ou télégraphie (signe Morse)"), TELE_KIND),
             Choice("Form", T("Form", "Form", "Forma", "Forma", "Forme"),
                    T("Stelle (Kreis) oder Gerät (Kasten)", "Station (circle) or set (box)", "Estación (círculo) o aparato (caja)",
                      "Stazione (cerchio) o apparecchio (riquadro)", "Poste (cercle) ou appareil (boîte)"), TELE_FORM)],
    comment="Fernmeldestelle für Lage- und Netzpläne: Kreis 8 mm (Stelle) oder Kasten 8 x 6 mm (Gerät), darin das\n"
            "Kennzeichen: Fernsprechen ein Hörer über dem Apparat, Telegrafie das Morsezeichen „−·−“; Art und Form\n"
            "im Kontextmenü.  Ein Master für Visios „Telefon“, „Telegrafiestelle“ (2) und „Telegrafiegerät“ (2).\n"
            "Unsicher: beide Kennzeichen (eigene Zeichnung; IEC 60617-9 führt Fernsprech- und Telegrafengeräte,\n"
            "deren Normform war nicht zur Hand).",
))

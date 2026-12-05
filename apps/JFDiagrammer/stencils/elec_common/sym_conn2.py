# sym_conn2.py -- (JD35) the symbols of "Stecker und Klemmen" (stencils/elec_connectors, SH-070) for
# make_electrical.py, second part: multipole plug and socket, telephone-type jack, coaxial plug and
# socket, adapter, cable sealing end and connecting link after IEC 60617-3, socket outlets after
# IEC 60617-11 (instead of Visio's US outlet faces), and two plain pictograms of our own for connectors
# that no norm draws (D-sub, appliance coupler).  DIN EN form (F14), drawn anew; no IEEE 315 forms.
# Coordinates in mm inside the box (x right, y up); boxes multiples of 10 mm, terminals on the 5 mm grid.
#
# Visio's "Mittelleiter-Kontakt" (centre conductor contact) is left out: IEC 60617 has no symbol of its
# own for it (the coaxial plug and socket shows the inner conductor's contact).

import math

from make_electrical import T, Sym, Choice, Item, Path, line, circle, body, ink, path
from blocks import yt, LANG_NUM

SYMBOLS = []
CAT = "Electrical;Connector"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def r3(v):
    return round(v, 3)


PAIR = T("Steckverbindung", "Plug and socket", "Clavija y base", "Spina e presa", "Fiche et socle")
SOCKET = T("Buchse", "Socket", "Base", "Presa", "Socle")
PLUG = T("Stecker", "Plug", "Clavija", "Spina", "Fiche")
PART_LABEL = T("Teil", "Part", "Parte", "Parte", "Partie")


def part_choice(prompt):
    return Choice("Part", PART_LABEL, prompt, [PAIR, SOCKET, PLUG])


# ---------------------------------------------------------------- multipole plug and socket (IEC 60617-3)
# box 20 mm wide; the poles 5 mm apart from the top as in the terminal strip (they line up with it);
# per pole the socket's arc (radius 2 mm) on the left and the plug's solid bar on the right; the height
# follows the number of poles (2-12).  The screen (IEC 60617-2/-3, a dashed line around) is a choice,
# its terminal at the bottom.
W = 20


def d(depth):
    """a y `depth` mm below the top edge (the box grows downwards)"""
    return yt(W, depth)


multi = []
pins = []
for k in range(1, 13):
    vis = None if k <= 2 else f"User.N>={k}"

    def both(cond, vis=vis):
        return cond if vis is None else f"AND({vis},{cond})"
    y = d(5 * k)
    multi.append(line((0, y), (7.5, y), show=both("User.Part<>2")))
    multi.append(path([("M", 9.5, d(5 * k - 2)), ("A", 9.5, d(5 * k + 2), 7.5, y)], show=both("User.Part<>2")))
    multi.append(ink((8.6, d(5 * k - 0.6)), (12, d(5 * k - 0.6)), (12, d(5 * k + 0.6)), (8.6, d(5 * k + 0.6)), show=both("User.Part<>1")))
    multi.append(line((12, y), (20, y), show=both("User.Part<>1")))
    py = y if k <= 2 else f"Height-Width*0.25*MIN({k},User.N)"
    pins.append((0, py, "L"))
    pins.append((20, py, "R"))
# the screen: a dashed rectangle from x 5 to 15, 2 mm below the top to 3 mm below the last pole; the
# sides in dashes of 1.5 mm every 2.5 mm (the last one shortened to the corner), top and bottom in five
# dashes of 1.4 mm
BOTTOM = "Height-Width*(0.25*User.N+0.15)"
for x in (5, 15):
    for i in range(0, 25):
        top_, end = 2 + 2.5 * i, 3.5 + 2.5 * i
        need = i // 2 + 1  # a full dash while N > i/2
        full = f"AND(User.Screen=1,User.N>={need})" if need > 2 else "User.Screen=1"
        if need <= 12:
            multi.append(line((x, d(top_)), (x, d(end)), show=full))
        if i % 2 == 0 and 2 <= i // 2 <= 12:
            # N = i/2: the last dash, from 5N+2 down to the corner at 5N+3
            multi.append(line((x, d(top_)), (x, BOTTOM), show=f"AND(User.Screen=1,User.N={i // 2})"))
for j in range(5):
    x0 = 5 + j * 2.15
    multi.append(line((r3(x0), d(2)), (r3(x0 + 1.4), d(2)), show="User.Screen=1"))
    multi.append(line((r3(x0), BOTTOM), (r3(x0 + 1.4), BOTTOM), show="User.Screen=1"))
multi.append(line((10, BOTTOM), (10, 0), show="User.Screen=1"))
pins.append(("raw", "IF(User.Screen=1,Width*0.5,0)", "IF(User.Screen=1,0,Height-Width*0.25)",
             "IF(User.Screen=1,0,1)", "IF(User.Screen=1,1,0)"))

add(Sym(
    "Multipole plug and socket", "multipole_plug_socket", W, 20,
    T("Mehrpolige Steckverbindung", "Multipole plug and socket", "Conector multipolar", "Connettore multipolare",
      "Connecteur multipolaire"),
    T("Mehrpolige Steckverbindung nach IEC 60617-3 in mehrpoliger Darstellung: je Pol Buchse und Stecker untereinander; Polzahl, Teil und Schirm wählbar.",
      "Multipole plug and socket to IEC 60617-3 in multi-line form: socket and plug of each pole one below the other; number of poles, part and screen to choose.",
      "Conector multipolar según IEC 60617-3 en representación multifilar: base y clavija de cada polo una debajo de otra; número de polos, parte y pantalla a elegir.",
      "Connettore multipolare secondo IEC 60617-3 in rappresentazione multifilare: presa e spina di ogni polo una sotto l'altra; numero di poli, parte e schermo a scelta.",
      "Connecteur multipolaire selon la CEI 60617-3 en représentation multifilaire : socle et fiche de chaque pôle les uns sous les autres ; nombre de pôles, partie et écran au choix."),
    T("Steckverbindung, mehrpolig, Stecker, Buchse, Steckverbinder, geschirmt, X1, IEC 60617-3",
      "plug and socket, multipole, connector, plug, socket, screened, X1, IEC 60617-3",
      "conector, multipolar, clavija, base, hembra, apantallado, X1, IEC 60617-3",
      "connettore, multipolare, spina, presa, schermato, X1, IEC 60617-3",
      "connecteur, multipolaire, fiche, socle, prise, blindé, X1, CEI 60617-3"),
    pins, multi,
    text="top",
    choices=[Choice("Poles", T("Pole", "Poles", "Polos", "Poli", "Pôles"),
                    T("Anzahl der Pole (die Steckverbindung wächst mit)", "Number of poles (the connector grows with it)",
                      "Número de polos (el conector crece con ellos)", "Numero di poli (il connettore cresce con essi)",
                      "Nombre de pôles (le connecteur grandit avec eux)"),
                    [LANG_NUM(str(v)) for v in range(2, 13)], 1),
             part_choice(T("Steckverbindung, nur die Buchsen oder nur die Stecker", "Plug and socket, the sockets only or the plugs only",
                           "Conector completo, solo las bases o solo las clavijas", "Connettore completo, solo le prese o solo le spine",
                           "Connecteur complet, les socles seuls ou les fiches seules")),
             Choice("Screen", T("Schirm", "Screen", "Pantalla", "Schermo", "Écran"),
                    T("Geschirmt: gestrichelter Schirm um die Pole, sein Anschluss unten", "Screened: a dashed screen around the poles, its terminal at the bottom",
                      "Apantallado: pantalla discontinua alrededor de los polos, su terminal abajo",
                      "Schermato: schermo tratteggiato intorno ai poli, il suo terminale in basso",
                      "Blindé : écran en tirets autour des pôles, sa borne en bas"),
                    None, 0, T("Geschirmt", "Screened", "Apantallado", "Schermato", "Blindé"))],
    extra_user=["N:  Value = User.Poles+2"],
    height="Width*0.5*INT((User.N+2)/2)",
    comment="Mehrpolige Steckverbindung (IEC 60617-3, mehrpolige Darstellung): je Pol die Buchse als Bogen\n"
            "(Radius 2 mm, Anschluss links) und der Stecker als volles Rechteck (Teil Ink, Anschluss rechts), die Pole\n"
            "5 mm untereinander wie in der Klemmleiste.  Kasten 20 mm breit, die Höhe wächst mit der Polzahl (2-12,\n"
            "voreingestellt 3); Punkte nicht gezeigter Pole liegen auf dem letzten.  Teil (Steckverbindung, nur Buchsen,\n"
            "nur Stecker) und Schirm im Kontextmenü; der Schirm ist ein gestrichelter Rahmen mit Anschluss unten in der\n"
            "Mitte (ohne Schirm liegt sein Punkt auf Pol 1 links).  Visios „Buchse mit 2 Leitern“, „3polige Buchse“,\n"
            "„Stecker mit 2 Leitern“, „3poliger Stecker“ und „Abgeschirmte Buchse“ gehen darin auf.  Unsicher: die\n"
            "Form des Schirms um eine Steckverbindung.",
))

# ---------------------------------------------------------------- telephone-type jack and plug (IEC 60617-3)
# box 20 x 20: the jack on the left (its springs from the terminals at x 0), the plug from the right; tip
# at y 15, ring at y 10 (three-pole only), sleeve at y 5.  A spring ends in a small hump the plug's tip
# (a solid point) slides under; the sleeve ends in a solid bar.
JACK = "User.Part<>2"
JPLUG = "User.Part<>1"
jack = []
for y, show in ((15, None), (10, "User.Poles=1")):
    def w(c, show=show):
        return c if show is None else f"AND({show},{c})"
    jack.append(line((0, y), (9, y), (10.2, y + 1.6), (11.4, y), show=w(JACK)))
    jack.append(ink((10.2, y), (11.9, y + 0.65), (11.9, y - 0.65), show=w(JPLUG)))
    jack.append(line((11.9, y), (20, y), show=w(JPLUG)))
jack += [line((0, 5), (12, 5), show=JACK), ink((12, 2.8), (13.2, 2.8), (13.2, 7.2), (12, 7.2), show=JACK),
         line((13.2, 5), (20, 5), show=JPLUG), line((13.2, 3.8), (13.2, 6.2), show="User.Part=2")]
add(Sym(
    "Jack", "jack", 20, 20,
    T("Klinkensteckverbindung", "Jack and plug", "Jack y clavija", "Jack e spina", "Jack et fiche"),
    T("Klinkenbuchse und Klinkenstecker (Telefonklinke) nach IEC 60617-3: Federn der Buchse mit Rast, Spitze des Steckers; zwei- oder dreipolig, auch einzeln.",
      "Telephone-type jack and plug to IEC 60617-3: the jack's springs with their catch, the plug's tip; two- or three-pole, also on their own.",
      "Jack y clavija tipo telefónico según IEC 60617-3: muelles del jack con su retén, punta de la clavija; de dos o tres polos, también por separado.",
      "Jack e spina di tipo telefonico secondo IEC 60617-3: molle del jack con il fermo, punta della spina; a due o tre poli, anche separati.",
      "Jack et fiche de type téléphonique selon la CEI 60617-3 : ressorts du jack avec leur cran, pointe de la fiche ; bipolaire ou tripolaire, aussi séparés."),
    T("Klinkenbuchse, Klinkenstecker, Klinke, Kopfhörer, Audio, Stereo, IEC 60617-3",
      "jack, phone jack, phone plug, audio jack, headphones, TRS, stereo, IEC 60617-3",
      "jack, conector jack, clavija jack, audio, auriculares, estéreo, IEC 60617-3",
      "jack, presa jack, spina jack, audio, cuffie, stereo, IEC 60617-3",
      "jack, prise jack, fiche jack, audio, casque, stéréo, CEI 60617-3"),
    [(0, 15, "L"), ("raw", "0", "IF(User.Poles=1,Height*0.5,Height*0.75)", "1", "0"), (0, 5, "L"),
     (20, 15, "R"), ("raw", "Width", "IF(User.Poles=1,Height*0.5,Height*0.75)", "-1", "0"), (20, 5, "R")],
    jack,
    text="top",
    choices=[Choice("Poles", T("Pole", "Poles", "Polos", "Poli", "Pôles"),
                    T("Zweipolig (Spitze, Hülse) oder dreipolig (mit Ring)", "Two-pole (tip, sleeve) or three-pole (with a ring)",
                      "Dos polos (punta, manguito) o tres polos (con anillo)", "Due poli (punta, manicotto) o tre poli (con anello)",
                      "Bipolaire (pointe, manchon) ou tripolaire (avec bague)"),
                    [T("Zweipolig", "Two-pole", "Dos polos", "Due poli", "Bipolaire"),
                     T("Dreipolig", "Three-pole", "Tres polos", "Tre poli", "Tripolaire")], 1),
             part_choice(T("Buchse und Stecker, nur die Buchse oder nur der Stecker", "Jack and plug, the jack only or the plug only",
                           "Jack y clavija, solo el jack o solo la clavija", "Jack e spina, solo il jack o solo la spina",
                           "Jack et fiche, le jack seul ou la fiche seule"))],
    comment="Klinkenbuchse und Klinkenstecker (IEC 60617-3, Telefonklinke): Kasten 20 x 20 mm, die Buchse links\n"
            "(Spitze y 15, Ring y 10, Hülse y 5), der Stecker von rechts.  Die Federn der Buchse enden in einer\n"
            "kleinen Rast, unter die die volle Spitze des Steckers greift; die Hülse der Buchse ist ein voller Balken\n"
            "(Teil Ink).  Pole (zwei- oder dreipolig; zweipolig liegt der Ring-Punkt auf der Spitze) und Teil im\n"
            "Kontextmenü.  Visios „Klinkenbuchse (2)“.  Unsicher: die genaue Form von Feder und Steckerspitze.",
))

# ---------------------------------------------------------------- coaxial plug and socket (IEC 60617-3)
coax = [path([("M", 9.5, 7.5), ("A", 9.5, 2.5, 7.0, 5.0)], show="User.Part<>2"),
        line((0, 5), (7.0, 5), show="User.Part<>2"),
        ink((8.6, 4.4), (12, 4.4), (12, 5.6), (8.6, 5.6), show="User.Part<>1"),
        line((12, 5), (20, 5), show="User.Part<>1"),
        circle(10, 5, 5, kind="line"),
        line((0, 0), (10, 0), show="User.Part<>2"), line((10, 0), (20, 0), show="User.Part<>1")]
add(Sym(
    "Coaxial plug and socket", "coaxial_plug_socket", 20, 10,
    T("Koaxial-Steckverbindung", "Coaxial plug and socket", "Conector coaxial", "Connettore coassiale", "Connecteur coaxial"),
    T("Koaxial-Steckverbindung nach IEC 60617-3: Buchse und Stecker des Innenleiters im Kreis des Außenleiters, der Außenleiter als Tangente; auch einzeln.",
      "Coaxial plug and socket to IEC 60617-3: socket and plug of the inner conductor in the circle of the outer conductor, the outer conductor as a tangent; also on their own.",
      "Conector coaxial según IEC 60617-3: base y clavija del conductor interior en el círculo del exterior, el conductor exterior como tangente; también por separado.",
      "Connettore coassiale secondo IEC 60617-3: presa e spina del conduttore interno nel cerchio del conduttore esterno, l'esterno come tangente; anche separate.",
      "Connecteur coaxial selon la CEI 60617-3 : socle et fiche du conducteur intérieur dans le cercle du conducteur extérieur, celui-ci en tangente ; aussi séparés."),
    T("Koaxial, Koaxialbuchse, Koaxialstecker, BNC, Antennenbuchse, HF-Steckverbinder, geschirmt, IEC 60617-3",
      "coaxial, coaxial socket, coaxial plug, BNC, RF connector, antenna socket, screened, IEC 60617-3",
      "coaxial, base coaxial, clavija coaxial, BNC, conector RF, antena, IEC 60617-3",
      "coassiale, presa coassiale, spina coassiale, BNC, connettore RF, antenna, IEC 60617-3",
      "coaxial, socle coaxial, fiche coaxiale, BNC, connecteur HF, antenne, CEI 60617-3"),
    [(0, 5, "L"), (20, 5, "R"), (0, 0, "L"), (20, 0, "R")],
    coax,
    text="top",
    choices=[part_choice(T("Steckverbindung, nur die Buchse oder nur der Stecker", "Plug and socket, the socket only or the plug only",
                           "Conector completo, solo la base o solo la clavija", "Connettore completo, solo la presa o solo la spina",
                           "Connecteur complet, le socle seul ou la fiche seule"))],
    comment="Koaxial-Steckverbindung (IEC 60617-3): die Steckverbindung des Innenleiters wie „Plug and socket“\n"
            "(Buchse als Bogen, Stecker als volles Rechteck), darum der Kreis des Außenleiters (10 mm), der Außenleiter\n"
            "als Tangente unten zu den Anschlüssen in den unteren Ecken.  Kasten 20 x 10 mm; Teil im Kontextmenü\n"
            "(Steckverbindung, nur Buchse, nur Stecker).  Visios „Schirmung - Koaxialverbindung“ und „Koaxial-Buchse“.",
))

# ---------------------------------------------------------------- adapter (plug and socket in one)
add(Sym(
    "Adapter", "adapter", 20, 10,
    T("Zwischenstecker", "Adapter", "Adaptador", "Adattatore", "Adaptateur"),
    T("Zwischenstecker aus den Teilen nach IEC 60617-3: links der Stecker (in eine Buchse), rechts die Buchse (für einen Stecker).",
      "Adapter built from the parts of IEC 60617-3: the plug on the left (into a socket), the socket on the right (for a plug).",
      "Adaptador formado con las partes de IEC 60617-3: la clavija a la izquierda (en una base), la base a la derecha (para una clavija).",
      "Adattatore composto dalle parti di IEC 60617-3: a sinistra la spina (in una presa), a destra la presa (per una spina).",
      "Adaptateur formé des parties de la CEI 60617-3 : la fiche à gauche (dans un socle), le socle à droite (pour une fiche)."),
    T("Zwischenstecker, Adapter, Übergangsstecker, Stecker, Buchse, Steckverbindung, IEC 60617-3",
      "adapter, adaptor, plug adapter, plug, socket, plug and socket, IEC 60617-3",
      "adaptador, clavija, base, conector, IEC 60617-3",
      "adattatore, spina, presa, connettore, IEC 60617-3",
      "adaptateur, fiche, socle, connecteur, CEI 60617-3"),
    [(0, 5, "L"), (20, 5, "R")],
    [ink((0, 4.4), (3.4, 4.4), (3.4, 5.6), (0, 5.6)), line((3.4, 5), (15, 5)),
     path([("M", 17.5, 7.5), ("A", 17.5, 2.5, 15, 5)])],
    text="top",
    comment="Zwischenstecker aus Stecker und Buchse nach IEC 60617-3 zusammengesetzt (IEC 60617 hat kein eigenes\n"
            "Zeichen): links der Stecker als volles Rechteck, seine Spitze auf dem linken Rand, rechts die Buchse als\n"
            "Bogen (5 mm), offen nach rechts.  Kasten 20 x 10 mm, Verbindungspunkte an den Steckseiten.  Visios\n"
            "„Adapter“.",
))

# ---------------------------------------------------------------- cable sealing end (IEC 60617-3)
CORES = Choice("Cores", T("Adern", "Cores", "Conductores", "Anime", "Conducteurs"),
               T("Endverschluss eines Einleiter- oder eines Dreileiterkabels", "Sealing end of a single-core or a three-core cable",
                 "Terminal de un cable unipolar o tripolar", "Terminale di un cavo unipolare o tripolare",
                 "Extrémité d'un câble unipolaire ou tripolaire"),
               [T("Einleiterkabel", "Single-core", "Unipolar", "Unipolare", "Unipolaire"),
                T("Dreileiterkabel", "Three-core", "Tripolar", "Tripolare", "Tripolaire")])
seal = [line((0, 10), (7, 10)), body((7, 10), (13, 14), (13, 6)), line((13, 10), (20, 10)),
        line((13, 12.7), (15.3, 15), (20, 15), show="User.Cores=1"),
        line((13, 7.3), (15.3, 5), (20, 5), show="User.Cores=1")]
for dx in (-1.6, 0, 1.6):
    seal.append(line((r3(3.5 + dx - 0.9), 8.2), (r3(3.5 + dx + 0.9), 11.8), show="User.Cores=1"))
add(Sym(
    "Cable sealing end", "cable_sealing_end", 20, 20,
    T("Kabelendverschluss", "Cable sealing end", "Terminal de cable", "Terminale di cavo", "Extrémité de câble"),
    T("Kabelendverschluss nach IEC 60617-3: das Kabel in der Spitze des Dreiecks, die Leiter aus seiner Grundseite; für Einleiter- oder Dreileiterkabel.",
      "Cable sealing end to IEC 60617-3: the cable at the triangle's point, the conductors out of its base; for a single-core or a three-core cable.",
      "Terminal de cable según IEC 60617-3: el cable en el vértice del triángulo, los conductores salen de su base; para cable unipolar o tripolar.",
      "Terminale di cavo secondo IEC 60617-3: il cavo nel vertice del triangolo, i conduttori escono dalla base; per cavo unipolare o tripolare.",
      "Extrémité de câble selon la CEI 60617-3 : le câble à la pointe du triangle, les conducteurs sortent de sa base ; pour câble unipolaire ou tripolaire."),
    T("Kabelendverschluss, Endverschluss, Kabelabschluss, Kabelende, Kabel, Mittelspannung, IEC 60617-3",
      "cable sealing end, cable termination, pothead, cable end, cable, medium voltage, IEC 60617-3",
      "terminal de cable, terminación de cable, extremo de cable, cable, media tensión, IEC 60617-3",
      "terminale di cavo, terminazione, testa di cavo, cavo, media tensione, IEC 60617-3",
      "extrémité de câble, terminaison, boîte d'extrémité, câble, moyenne tension, CEI 60617-3"),
    [(0, 10, "L"), (20, 10, "R"),
     ("raw", "Width", "IF(User.Cores=1,Height*0.75,Height*0.5)", "-1", "0"),
     ("raw", "Width", "IF(User.Cores=1,Height*0.25,Height*0.5)", "-1", "0")],
    seal,
    text="top", choices=[CORES],
    comment="Kabelendverschluss (IEC 60617-3): Kasten 20 x 20 mm, das Kabel von links in die Spitze eines Dreiecks\n"
            "(6 x 8 mm, getönt), die Leiter aus seiner Grundseite nach rechts.  Adern im Kontextmenü: Einleiterkabel\n"
            "oder Dreileiterkabel (drei Leiter nach rechts oben, Mitte, unten; drei Striche auf dem Kabel); beim\n"
            "Einleiterkabel liegen die beiden äußeren Punkte auf dem mittleren.  Visios „Kabelabschluss“.",
))

# ---------------------------------------------------------------- connecting link (IEC 60617-3)
add(Sym(
    "Connecting link", "connecting_link", 20, 10,
    T("Trennlasche", "Connecting link", "Puente de conexión", "Ponticello di sezionamento", "Barrette de sectionnement"),
    T("Trennlasche (Trennklemme) nach IEC 60617-3: zwei Klemmen mit der Lasche dazwischen, geschlossen oder geöffnet.",
      "Connecting link (disconnect terminal) to IEC 60617-3: two terminals with the link between them, closed or open.",
      "Puente de conexión (borne seccionable) según IEC 60617-3: dos bornes con el puente entre ellos, cerrado o abierto.",
      "Ponticello di sezionamento (morsetto sezionabile) secondo IEC 60617-3: due morsetti con il ponticello tra loro, chiuso o aperto.",
      "Barrette de sectionnement (borne sectionnable) selon la CEI 60617-3 : deux bornes reliées par la barrette, fermée ou ouverte."),
    T("Trennlasche, Trennklemme, Messtrennklemme, Lasche, Brücke, Klemme, IEC 60617-3",
      "connecting link, disconnect terminal, test terminal, link, bridge, terminal, IEC 60617-3",
      "puente de conexión, borne seccionable, puente, borne, IEC 60617-3",
      "ponticello, morsetto sezionabile, ponte, morsetto, IEC 60617-3",
      "barrette de sectionnement, borne sectionnable, barrette, pont, borne, CEI 60617-3"),
    [(0, 5, "L"), (20, 5, "R")],
    [line((0, 5), (3.8, 5)), circle(5, 5, 1.2), circle(15, 5, 1.2), line((16.2, 5), (20, 5)),
     line((6.2, 5), (13.8, 5), show="User.State=0"),
     line((6.04, 5.6), (r3(5 + 8.8 * math.cos(math.radians(30))), r3(5 + 8.8 * math.sin(math.radians(30)))), show="User.State=1")],
    text="top",
    choices=[Choice("State", T("Lasche", "Link", "Puente", "Ponticello", "Barrette"),
                    T("Lasche geschlossen oder geöffnet", "Link closed or open", "Puente cerrado o abierto",
                      "Ponticello chiuso o aperto", "Barrette fermée ou ouverte"),
                    [T("Geschlossen", "Closed", "Cerrado", "Chiuso", "Fermée"),
                     T("Geöffnet", "Open", "Abierto", "Aperto", "Ouverte")])],
    comment="Trennlasche, Trennklemme (IEC 60617-3, Verbindungslasche): Kasten 20 x 10 mm, zwei Klemmen (Kreise\n"
            "2,4 mm, getönt) bei x 5 und 15, dazwischen die Lasche; geöffnet steht sie unter 30 Grad von der linken\n"
            "Klemme ab (Kontextmenü).  Kein Visio-Gegenstück.  Unsicher: die Normzeichnung der geöffneten Lasche.",
))

# ---------------------------------------------------------------- socket outlet (IEC 60617-11)
# as in the installation plans of JD31 (stencils/electrical_install): a semicircle, its round side away
# from the terminal, the chord is the protective contact, strokes on the lead for a multiple outlet, a
# lever with a cross stroke for the switch
SC, SY, SR = 5.0, 4.0, 3.5
sock = [path([("M", SC - SR, SY), ("A", SC + SR, SY, SC, SY + SR)]),
        line((SC - SR, SY), (SC + SR, SY), show="User.Earth=1"),
        line((SC, 0), (SC, SY))]
OFFS = {1: [-1.2, 1.2], 2: [-2, 0, 2], 3: [-3, -1, 1, 3]}
for k, offs in OFFS.items():
    for o in offs:
        sock.append(line((r3(SC + o - 0.6), 0.8), (r3(SC + o + 0.6), 2.8), show=f"User.Count={k}"))
a = math.radians(60)
s0 = (SC + SR * math.cos(a), SY + SR * math.sin(a))
e0 = (s0[0] + 2.2 * math.cos(a), s0[1] + 2.2 * math.sin(a))
b0 = (e0[0] - 0.9 * math.sin(a), e0[1] + 0.9 * math.cos(a))
sock.append(line((r3(s0[0]), r3(s0[1])), (r3(e0[0]), r3(e0[1])), (r3(b0[0]), r3(b0[1])), show="User.Switch=1"))
add(Sym(
    "Socket outlet", "socket_outlet", 10, 10,
    T("Steckdose", "Socket outlet", "Toma de corriente", "Presa di corrente", "Prise de courant"),
    T("Steckdose nach IEC 60617-11: ein Halbkreis, mit Schutzkontakt als Sehne; auch mehrfach und mit Schalter.",
      "Socket outlet to IEC 60617-11: a semicircle, with the protective contact as its chord; also multiple and with a switch.",
      "Toma de corriente según IEC 60617-11: un semicírculo, con el contacto de protección como cuerda; también múltiple y con interruptor.",
      "Presa di corrente secondo IEC 60617-11: un semicerchio, con il contatto di terra come corda; anche multipla e con interruttore.",
      "Prise de courant selon la CEI 60617-11 : un demi-cercle, avec le contact de terre en corde ; aussi multiple et avec interrupteur."),
    T("Steckdose, Schutzkontakt, Schuko, Mehrfachsteckdose, Doppelsteckdose, abschaltbar, Wechselspannung, IEC 60617-11",
      "socket outlet, receptacle, protective contact, earthed, multiple outlet, switched, AC outlet, IEC 60617-11",
      "toma de corriente, enchufe, contacto de protección, toma múltiple, con interruptor, IEC 60617-11",
      "presa di corrente, presa, contatto di terra, presa multipla, con interruttore, IEC 60617-11",
      "prise de courant, prise, contact de terre, prise multiple, commandée, CEI 60617-11"),
    [(5, 0, "D")],
    sock,
    text="right",
    choices=[Choice("Earth", T("Schutzkontakt", "Protective contact", "Contacto de protección", "Contatto di terra", "Contact de terre"),
                    T("Mit Schutzkontakt (die Sehne des Halbkreises)", "With a protective contact (the semicircle's chord)",
                      "Con contacto de protección (la cuerda del semicírculo)", "Con contatto di terra (la corda del semicerchio)",
                      "Avec contact de terre (la corde du demi-cercle)"),
                    None, 1, T("Schutzkontakt", "Protective contact", "Contacto de protección", "Contatto di terra", "Contact de terre")),
             Choice("Count", T("Anzahl", "Outlets", "Tomas", "Prese", "Prises"),
                    T("Einfach- oder Mehrfachsteckdose (Striche am Anschluss)", "Single or multiple outlet (strokes on the lead)",
                      "Toma simple o múltiple (trazos en el conductor)", "Presa singola o multipla (tratti sul conduttore)",
                      "Prise simple ou multiple (traits sur le conducteur)"),
                    [LANG_NUM(str(v)) for v in range(1, 5)]),
             Choice("Switch", T("Schalter", "Switch", "Interruptor", "Interruttore", "Interrupteur"),
                    T("Mit Schalter (abschaltbare Steckdose)", "With a switch (switched socket outlet)", "Con interruptor (toma conmutada)",
                      "Con interruttore (presa interrotta)", "Avec interrupteur (prise commandée)"),
                    None, 0, T("Mit Schalter", "With switch", "Con interruptor", "Con interruttore", "Avec interrupteur"))],
    comment="Steckdose (IEC 60617-11): Kasten 10 x 10 mm, Anschluss unten; ein Halbkreis (Radius 3,5 mm) über dem\n"
            "Anschlussstrich, die Sehne ist der Schutzkontakt; Form wie die Steckdosen der Elektro-Hausinstallation (JD31).\n"
            "Im Kontextmenü: Schutzkontakt (voreingestellt), Anzahl 1-4 (Striche am Anschlussstrich), Schalter (Hebel\n"
            "mit Querstrich unter 60 Grad).  Statt Visios US-Steckdosengesichtern „Bu./St. 2 Pole (1)-(3)“, „3 Pole\n"
            "(1)-(5)“ und „Wechselspannungs-Ausgang“.",
))

# ---------------------------------------------------------------- D-sub connector (own pictogram)
DSUB = [9, 15, 25, 37]
PITCH = {9: 3.2, 15: 2.6, 25: 1.75, 37: 1.25}
dsub = []
for k, nn in enumerate(DSUB):
    n1, n2 = (nn + 1) // 2, nn // 2
    p = PITCH[nn]
    span = (n1 - 1) * p
    ht = span / 2 + 2.6
    hb = ht - 1.8
    dsub.append(body((r3(15 - ht), 8.6), (r3(15 + ht), 8.6), (r3(15 + hb), 1.4), (r3(15 - hb), 1.4), show=f"User.Pins={k}"))
    for j in range(n1):
        cx = r3(15 - span / 2 + j * p)
        dsub.append(circle(cx, 6.3, 0.45, kind="ink", show=f"AND(User.Pins={k},User.Part=0)"))
        dsub.append(circle(cx, 6.3, 0.45, kind="line", show=f"AND(User.Pins={k},User.Part=1)"))
    for j in range(n2):
        cx = r3(15 - span / 2 + (j + 0.5) * p)
        dsub.append(circle(cx, 3.7, 0.45, kind="ink", show=f"AND(User.Pins={k},User.Part=0)"))
        dsub.append(circle(cx, 3.7, 0.45, kind="line", show=f"AND(User.Pins={k},User.Part=1)"))
add(Sym(
    "D-sub connector", "dsub_connector", 30, 10,
    T("D-Sub-Steckverbinder", "D-sub connector", "Conector D-sub", "Connettore D-sub", "Connecteur D-sub"),
    T("D-Sub-Steckverbinder in Vorderansicht (eigene Darstellung): das Trapez mit den Kontakten in zwei Reihen; Polzahl und Stecker oder Buchse wählbar.",
      "D-sub connector seen from the front (own pictogram): the trapezoid with the contacts in two rows; number of pins and plug or socket to choose.",
      "Conector D-sub visto de frente (pictograma propio): el trapecio con los contactos en dos filas; número de contactos y macho o hembra a elegir.",
      "Connettore D-sub visto di fronte (pittogramma proprio): il trapezio con i contatti in due file; numero di poli e maschio o femmina a scelta.",
      "Connecteur D-sub vu de face (pictogramme propre) : le trapèze avec les contacts sur deux rangées ; nombre de broches et mâle ou femelle au choix."),
    T("D-Sub, Sub-D, DE-9, DB-25, seriell, RS-232, Stecker, Buchse",
      "D-sub, DE-9, DB-9, DB-25, DC-37, serial, RS-232, connector",
      "D-sub, DE-9, DB-25, serie, RS-232, conector, macho, hembra",
      "D-sub, DE-9, DB-25, seriale, RS-232, connettore, maschio, femmina",
      "D-sub, DE-9, DB-25, série, RS-232, connecteur, mâle, femelle"),
    [(0, 5, "L"), (30, 5, "R")],
    dsub,
    text="top",
    choices=[Choice("Pins", T("Pole", "Pins", "Contactos", "Poli", "Broches"),
                    T("Polzahl: 9 (klein) bis 37 (groß)", "Number of pins: 9 (small) to 37 (large)", "Número de contactos: 9 (pequeño) a 37 (grande)",
                      "Numero di poli: 9 (piccolo) fino a 37 (grande)", "Nombre de broches : 9 (petit) à 37 (grand)"),
                    [LANG_NUM(str(v)) for v in DSUB]),
             Choice("Part", PART_LABEL,
                    T("Stecker (Stifte voll) oder Buchse (Kontakte offen)", "Plug (solid pins) or socket (open contacts)",
                      "Macho (contactos llenos) o hembra (contactos abiertos)", "Maschio (contatti pieni) o femmina (contatti aperti)",
                      "Mâle (broches pleines) ou femelle (contacts ouverts)"),
                    [PLUG, SOCKET])],
    comment="D-Sub-Steckverbinder, eigene Darstellung (keine Norm zeichnet ihn): Vorderansicht als getöntes Trapez,\n"
            "die Kontakte in zwei Reihen (versetzt), beim Stecker voll (Teil Ink), bei der Buchse offen.  Kasten\n"
            "30 x 10 mm, Verbindungspunkte links und rechts in der Mitte.  Polzahl 9/15/25/37 (das Trapez wächst mit)\n"
            "und Teil im Kontextmenü.  Visios „Sub D - groß“ und „Kleiner D-Verbinder“.",
))

# ---------------------------------------------------------------- appliance coupler (own pictogram)


def union_outline(circles):
    """the outline of overlapping circles (two, or three round a centre) as a closed path of arcs"""
    gx = sum(c[0] for c in circles) / len(circles)
    gy = sum(c[1] for c in circles) / len(circles)

    def outer(c1, c2):
        (x1, y1, r1), (x2, y2, r2) = c1, c2
        dd = math.hypot(x2 - x1, y2 - y1)
        aa = (r1 * r1 - r2 * r2 + dd * dd) / (2 * dd)
        h = math.sqrt(r1 * r1 - aa * aa)
        mx, my = x1 + aa * (x2 - x1) / dd, y1 + aa * (y2 - y1) / dd
        p = (mx + h * (y2 - y1) / dd, my - h * (x2 - x1) / dd)
        q = (mx - h * (y2 - y1) / dd, my + h * (x2 - x1) / dd)
        return p, q

    def far(c):
        dx, dy = c[0] - gx, c[1] - gy
        dd = math.hypot(dx, dy)
        return (r3(c[0] + c[2] * dx / dd), r3(c[1] + c[2] * dy / dd))
    if len(circles) == 2:
        p, q = outer(circles[0], circles[1])
        return [("M", r3(p[0]), r3(p[1])), ("A", r3(q[0]), r3(q[1])) + far(circles[0]), ("A", r3(p[0]), r3(p[1])) + far(circles[1])]
    pts = []
    n_ = len(circles)
    for i in range(n_):
        p, q = outer(circles[i], circles[(i + 1) % n_])
        pts.append(max((p, q), key=lambda t: math.hypot(t[0] - gx, t[1] - gy)))
    segs = [("M", r3(pts[-1][0]), r3(pts[-1][1]))]
    for i in range(n_):
        segs.append(("A", r3(pts[i][0]), r3(pts[i][1])) + far(circles[i]))
    return segs


def slot(x0, y0, x1, y1, show):
    return [ink((x0, y0), (x1, y0), (x1, y1), (x0, y1), show=f"AND({show},User.Part=0)"),
            Item("line", Path([("M", x0, y0), ("L", x1, y0), ("L", x1, y1), ("L", x0, y1)], True), f"AND({show},User.Part=1)")]


coup = [body((2, 4.5), (18, 4.5), (18, 12.5), (15, 15.5), (5, 15.5), (2, 12.5), show="User.Type=0")]
coup += slot(9.4, 11, 10.6, 14, "User.Type=0") + slot(5.4, 6.5, 6.6, 9.5, "User.Type=0") + slot(13.4, 6.5, 14.6, 9.5, "User.Type=0")
CLOVER = [(10, 12.6, 3.8), (13.4, 7.6, 3.8), (6.6, 7.6, 3.8)]
coup.append(path(union_outline(CLOVER), show="User.Type=1", kind="body"))
EIGHT = [(6.5, 10, 3.8), (13.5, 10, 3.8)]
coup.append(path(union_outline(EIGHT), show="User.Type=2", kind="body"))
for k, cs in ((1, CLOVER), (2, EIGHT)):
    for (cx, cy, _) in cs:
        coup.append(circle(cx, cy, 0.8, kind="ink", show=f"AND(User.Type={k},User.Part=0)"))
        coup.append(circle(cx, cy, 0.8, kind="line", show=f"AND(User.Type={k},User.Part=1)"))
add(Sym(
    "Appliance coupler", "appliance_coupler", 20, 20,
    T("Kaltgerätesteckverbinder", "Appliance coupler", "Conector de aparato", "Connettore per apparecchi", "Connecteur d'appareil"),
    T("Gerätesteckverbinder nach IEC 60320 in Vorderansicht (eigene Darstellung): Kaltgeräte-, Kleeblatt- oder Achterform; Gerätestecker oder Kupplung.",
      "Appliance coupler to IEC 60320 seen from the front (own pictogram): C13/C14, cloverleaf or figure-eight form; appliance inlet or connector.",
      "Conector de aparato IEC 60320 visto de frente (pictograma propio): forma C13/C14, trébol u ocho; base de aparato o conector.",
      "Connettore per apparecchi IEC 60320 visto di fronte (pittogramma proprio): forma C13/C14, a trifoglio o a otto; spina d'apparecchio o connettore.",
      "Connecteur d'appareil CEI 60320 vu de face (pictogramme propre) : forme C13/C14, trèfle ou huit ; socle de connecteur ou prise mobile."),
    T("Kaltgerätestecker, Kaltgerätebuchse, C13, C14, Kleeblatt, Achterstecker, IEC 60320",
      "appliance coupler, IEC connector, C13, C14, cloverleaf, figure-8, IEC 60320",
      "conector IEC, C13, C14, trébol, C5, ocho, C7, IEC 60320",
      "connettore IEC, C13, C14, trifoglio, C5, a otto, C7, IEC 60320",
      "connecteur CEI, C13, C14, trèfle, C5, en huit, C7, CEI 60320"),
    [(0, 10, "L"), (20, 10, "R")],
    coup,
    text="top",
    choices=[Choice("Type", T("Form", "Type", "Tipo", "Tipo", "Type"),
                    T("Kaltgeräteform (C13/C14), Kleeblatt (C5/C6) oder Achterform (C7/C8)", "Cold form (C13/C14), cloverleaf (C5/C6) or figure-eight (C7/C8)",
                      "Forma C13/C14, trébol (C5/C6) u ocho (C7/C8)", "Forma C13/C14, trifoglio (C5/C6) o a otto (C7/C8)",
                      "Forme C13/C14, trèfle (C5/C6) ou huit (C7/C8)"),
                    [LANG_NUM("C13/C14"), LANG_NUM("C5/C6"), LANG_NUM("C7/C8")]),
             Choice("Part", PART_LABEL,
                    T("Gerätestecker (Stifte voll) oder Kupplung (Kontakte offen)", "Appliance inlet (solid pins) or connector (open contacts)",
                      "Base de aparato (contactos llenos) o conector (contactos abiertos)",
                      "Spina d'apparecchio (contatti pieni) o connettore (contatti aperti)",
                      "Socle de connecteur (broches pleines) ou prise mobile (contacts ouverts)"),
                    [T("Gerätestecker", "Inlet", "Base de aparato", "Spina d'apparecchio", "Socle de connecteur"),
                     T("Kupplung", "Connector", "Conector", "Connettore", "Prise mobile")])],
    comment="Gerätesteckverbinder nach IEC 60320 (Kaltgerätestecker), eigene Darstellung (IEC 60617 hat keins):\n"
            "Vorderansicht als getönter Umriss mit den Kontakten, beim Gerätestecker voll (Teil Ink), bei der Kupplung\n"
            "offen.  Kasten 20 x 20 mm, Verbindungspunkte links und rechts.  Form im Kontextmenü: Kaltgeräteform\n"
            "C13/C14 (Ecken oben abgeschrägt, Schutzkontakt oben), Kleeblatt C5/C6, Achterform C7/C8.  Visios\n"
            "„C-Stecker“.",
))

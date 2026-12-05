# sym_conn.py -- (JD35) the symbols of "Stecker und Klemmen" (stencils/elec_connectors, SH-070) for
# make_electrical.py, first part (probe sheet): terminals, terminal strip and plug-and-socket after
# IEC 60617-3 in its DIN EN form (F14), drawn anew; no IEEE 315 forms.  Coordinates in mm inside the box
# (x right, y up); boxes multiples of 10 mm, terminals on the 5 mm grid.

from make_electrical import T, Sym, Choice, line, rect, circle, body, ink, path, Item, Path
from strokes import text
from blocks import yb, yt, LANG_NUM

SYMBOLS = []
CAT = "Electrical;Connector"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


# ---------------------------------------------------------------- terminal (03-02-01)
add(Sym(
    "Terminal", "terminal", 10, 10,
    T("Klemme", "Terminal", "Borne", "Morsetto", "Borne"),
    T("Anschlussstelle (Klemme) nach IEC 60617-3: ein kleiner Kreis; Leitungen kleben in seiner Mitte.",
      "Terminal to IEC 60617-3: a small circle; wires glue in its middle.",
      "Borne según IEC 60617-3: un círculo pequeño; los conductores se pegan en su centro.",
      "Morsetto secondo IEC 60617-3: un piccolo cerchio; i conduttori si incollano al suo centro.",
      "Borne selon la CEI 60617-3 : un petit cercle ; les conducteurs se collent en son centre."),
    T("Klemme, Anschluss, Anschlussstelle, Anschlusspunkt, Klemmstelle, IEC 60617-3",
      "terminal, connection point, binding post, clamp, IEC 60617-3",
      "borne, terminal, punto de conexión, IEC 60617-3",
      "morsetto, terminale, punto di connessione, IEC 60617-3",
      "borne, point de connexion, serre-fil, CEI 60617-3"),
    [(5, 5, "C")],
    [circle(5, 5, 1.2)],
    text="right_up", objtype=0,
    comment="Klemme, Anschlussstelle (IEC 60617-3): ein Kreis 2,4 mm mitten im Kasten 10 x 10 mm, ein\n"
            "Verbindungspunkt in der Mitte; getönt wie die Körper der übrigen Symbole.  Die Beschriftung rechts oben,\n"
            "frei von einer Leitung durch die Klemme.  Visios „Schaltkreisanschluss“.",
))

# ---------------------------------------------------------------- terminal strip (03-02-03)
# box 10 mm wide; the terminals 5 mm apart from the top (5, 10 ... mm below the top edge), a cell of
# 5 mm around each with its number; the height follows the number of terminals (2-12)
W = 10
strip = [Item("body", Path([("M", 2.5, yt(W, 2.5)), ("L", 7.5, yt(W, 2.5)), ("L", 7.5, "Height-Width*0.25-Width*0.5*User.N"),
                           ("L", 2.5, "Height-Width*0.25-Width*0.5*User.N")], True))]
pins = []
for k in range(1, 13):
    y = f"Height-Width*{0.5 * min(k, 12)}" if k <= 2 else f"Height-Width*0.5*MIN({k},User.N)"
    show = None if k <= 2 else f"User.N>={k}"
    strip.append(Item("line", Path([("M", 0, y), ("L", 2.5, y)]), show))
    strip.append(Item("line", Path([("M", 7.5, y), ("L", 10, y)]), show))
    if k < 12:
        sep = f"Height-Width*{0.5 * k + 0.25}"
        strip.append(Item("line", Path([("M", 2.5, sep), ("L", 7.5, sep)]), f"User.N>{k}"))
    for it in text(str(k), 5, 0, 2.2 if k < 10 else 1.9):
        # the number in its cell: y in the box drawn for k terminals, fixed to the top edge
        f = it.fig
        segs = []
        if isinstance(f, tuple):
            _, cx, cy, r = f
            strip.append(Item("line", ("circle", cx, f"Height-Width*{round((5 * k - cy) / W, 4)}", r), show))
            continue
        for sg in f.segs:
            if sg[0] in ("M", "L"):
                segs.append((sg[0], sg[1], f"Height-Width*{round((5 * k - sg[2]) / W, 4)}"))
            else:
                segs.append(("A", sg[1], f"Height-Width*{round((5 * k - sg[2]) / W, 4)}", sg[3], f"Height-Width*{round((5 * k - sg[4]) / W, 4)}"))
        strip.append(Item("line", Path(segs), show))
    pins.append((0, y, "L"))
    pins.append((10, y, "R"))

add(Sym(
    "Terminal strip", "terminal_strip", W, 20,
    T("Klemmleiste", "Terminal strip", "Regleta de bornes", "Morsettiera", "Bornier"),
    T("Klemmleiste nach IEC 60617-3: Klemmen mit ihren Nummern untereinander, Leitungen links und rechts; Zahl der Klemmen wählbar.",
      "Terminal strip to IEC 60617-3: numbered terminals one below the other, wires on the left and right; number of terminals to choose.",
      "Regleta de bornes según IEC 60617-3: bornes numerados uno debajo de otro, conductores a izquierda y derecha; número de bornes a elegir.",
      "Morsettiera secondo IEC 60617-3: morsetti numerati uno sotto l'altro, conduttori a sinistra e a destra; numero di morsetti a scelta.",
      "Bornier selon la CEI 60617-3 : bornes numérotées les unes sous les autres, conducteurs à gauche et à droite ; nombre de bornes au choix."),
    T("Klemmleiste, Klemmenleiste, Klemmbrett, Reihenklemmen, X1, Klemmen, IEC 60617-3",
      "terminal strip, terminal block, terminal board, terminals, X1, IEC 60617-3",
      "regleta de bornes, bornero, bornes, X1, IEC 60617-3",
      "morsettiera, morsetti, blocco morsetti, X1, IEC 60617-3",
      "bornier, réglette, borne, X1, CEI 60617-3"),
    pins, strip,
    choices=[Choice("Terminals", T("Klemmen", "Terminals", "Bornes", "Morsetti", "Bornes"),
                    T("Anzahl der Klemmen (die Leiste wächst mit)", "Number of terminals (the strip grows with it)",
                      "Número de bornes (la regleta crece con ellos)", "Numero di morsetti (la morsettiera cresce con essi)",
                      "Nombre de bornes (le bornier grandit avec elles)"),
                    [LANG_NUM(str(v)) for v in range(2, 13)])],
    extra_user=["N:  Value = User.Terminals+2"],
    height="Width*INT((User.N+2)/2)",
    comment="Klemmleiste (IEC 60617-3): Zellen 5 x 5 mm untereinander mit der Klemmennummer (1, 2 ...), je\n"
            "Klemme ein Verbindungspunkt links und rechts auf dem 5-mm-Raster.  Zahl der Klemmen 2-12 im\n"
            "Kontextmenü, die Höhe wächst mit (Vielfache von 10 mm); Punkte nicht gezeigter Klemmen liegen auf der\n"
            "letzten.  Visios „Klemmbrett“.",
))

# ---------------------------------------------------------------- plug and socket (03-03-01, -03, -05)
PART = Choice("Part", T("Teil", "Part", "Parte", "Parte", "Partie"),
              T("Steckverbindung, nur die Buchse oder nur der Stecker", "Plug and socket, the socket only or the plug only",
                "Clavija y base, solo la base o solo la clavija", "Spina e presa, solo la presa o solo la spina",
                "Fiche et socle, le socle seul ou la fiche seule"),
              [T("Steckverbindung", "Plug and socket", "Clavija y base", "Spina e presa", "Fiche et socle"),
               T("Buchse", "Socket", "Base", "Presa", "Socle"),
               T("Stecker", "Plug", "Clavija", "Spina", "Fiche")])
add(Sym(
    "Plug and socket", "plug_socket", 20, 10,
    T("Steckverbindung", "Plug and socket", "Clavija y base", "Spina e presa", "Fiche et socle"),
    T("Steckverbindung nach IEC 60617-3: die Buchse als Bogen, der Stecker als volles Rechteck; auch einzeln.",
      "Plug and socket to IEC 60617-3: the socket as an arc, the plug as a solid rectangle; also on its own.",
      "Clavija y base según IEC 60617-3: la base como un arco, la clavija como un rectángulo lleno; también por separado.",
      "Spina e presa secondo IEC 60617-3: la presa come un arco, la spina come un rettangolo pieno; anche separate.",
      "Fiche et socle selon la CEI 60617-3 : le socle en arc, la fiche en rectangle plein ; aussi séparément."),
    T("Steckverbindung, Stecker, Buchse, Steckdose, Kupplung, Kontakt, IEC 60617-3",
      "plug and socket, plug, socket, connector, jack, contact, IEC 60617-3",
      "clavija, base, conector, enchufe, contacto, IEC 60617-3",
      "spina, presa, connettore, contatto, IEC 60617-3",
      "fiche, socle, prise, connecteur, contact, CEI 60617-3"),
    [(0, 5, "L"), (20, 5, "R")],
    [path([("M", 9.5, 7.5), ("A", 9.5, 2.5, 7.0, 5.0)], show="User.Part<>2"),
     line((0, 5), (7.0, 5), show="User.Part<>2"),
     ink((8.6, 4.4), (12, 4.4), (12, 5.6), (8.6, 5.6), show="User.Part<>1"),
     line((12, 5), (20, 5), show="User.Part<>1")],
    text="top", choices=[PART],
    comment="Steckverbindung (IEC 60617-3): Buchse als Halbkreis 5 mm, offen nach rechts, der Stecker als volles\n"
            "Rechteck (Teil Ink) darin.  Teil im Kontextmenü: Steckverbindung, nur Buchse, nur Stecker.  Visios\n"
            "„St./Bu.-Kontakt“, „Buchse/Stecker mit 2 Leitern“ als Stichworte.",
))

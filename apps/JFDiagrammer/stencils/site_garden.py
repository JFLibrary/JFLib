# site_garden.py -- (JD47) the masters of "Gartenzubehör" (stencils/site_garden, SH-178) for make_site.py, and the
# fences that "Außen" (SH-164) shares.  Not a generator itself.
#
# - Fences and garden walls are strips on their axis (site_common.strip, KIND_FENCE): ends of fences join
#   end to end, gates dock into them as doors into walls (User.JFD_Opening 1, diagram_core::plan).  A
#   fence is a line with its posts at a spacing from the shape data (Prop.PostSpacing, real length,
#   evenly over the length, at most POSTS of them), the posts' marks on paper (User.S).  A garden wall is
#   tinted stronger and outlined, its joints lines in real length (User.P, at most WALL_K / STONE_K units,
#   a longer wall spreads them).
# - Pavings, lawn and terrace are areas: Length and Width in the shape data (SETATREF both ways), the
#   laying pattern a fixed number of stones that stretches with the area (a swatch of the material),
#   stones side by side with a joint (User.J), each stone a section of its own.  Patterns that are not a
#   grid (herringbone, turned bonds, arcs, random stones) are polygons in mm cut to the area (lay(): no
#   joint on the area's border); the 45° patterns run on a grid whose corners lie on the border, so cut
#   stones are halves or quarters, never splinters.
# - Posts and stepping stones are things of fixed size in real size (Real without shape data).
# - Driveway and garden path are strips of the ways' kind (KIND_WAY): filled without an outline, so ways
#   that meet run into each other; the path with round ends.
# Colours: wood ochre (WOOD), stone and concrete slate (STONE), brick (BRICK), lawn olive (PLANT).

import math
import random

import make_walls as MW
from site_common import (Real, T, n, q, strip, finish_strip, opening, paper, moveto, lineto, arcto, earcto, ellipse, rect, seg,
                         KIND_FENCE, KIND_WAY, WOOD, STONE, BRICK, PLANT, LIGHT, MID_FILL, length_row)

GARDEN_KW = T("Garten, Gartenplan, Außenanlage, Lageplan", "garden, garden plan, landscaping, site plan",
              "jardín, plano de jardín, exteriores, plano de situación", "giardino, progetto del giardino, esterni, planimetria",
              "jardin, plan de jardin, aménagement extérieur, plan de masse")


def words(de, en, es, it, fr):
    return {l: w + ", " + GARDEN_KW[l] for l, w in zip(("de", "en", "es", "it", "fr"), (de, en, es, it, fr))}


# ------------------------------------------------------------------------------- fences

POSTS = 40   # posts drawn at most; a longer fence spreads them wider

SPACING = {"label": T("Pfostenabstand", "Post spacing", "Distancia entre postes", "Interasse dei pali", "Entraxe des poteaux"),
           "prompt": T("Abstand der Pfosten (sie verteilen sich gleichmäßig über die Länge)",
                       "Distance between the posts (they spread evenly over the length)",
                       "Distancia entre los postes (se reparten por igual a lo largo)",
                       "Distanza tra i pali (si distribuiscono uniformemente sulla lunghezza)",
                       "Distance entre les poteaux (ils se répartissent régulièrement sur la longueur)")}

THICK_L = T("Dicke", "Thickness", "Espesor", "Spessore", "Épaisseur")
THICK_P = T("Dicke des Zauns (ein Tor darin nimmt sie an)", "Thickness of the fence (a gate in it takes it)",
            "Espesor de la valla (una puerta en ella lo toma)", "Spessore della recinzione (un cancello lo assume)",
            "Épaisseur de la clôture (un portail l'adopte)")


def post_x(i):
    return "0" if i == 0 else f"Width*MIN({i},User.N)/User.N"


def square_marks(a):
    """the posts as squares of 2a on paper (lines): post i at post_x(i), the ones past User.N on the last"""
    rows = []
    for i in range(POSTS + 1):
        x = post_x(i)
        rows += [moveto(f"{x}-{a}", f"Height*0.5-{a}"), lineto(f"{x}+{a}", f"Height*0.5-{a}"), lineto(f"{x}+{a}", f"Height*0.5+{a}"),
                 lineto(f"{x}-{a}", f"Height*0.5+{a}"), lineto(f"{x}-{a}", f"Height*0.5-{a}")]
    return rows


def circle_marks(a):
    return [ellipse(post_x(i), "Height*0.5", a, a) for i in range(POSTS + 1)]


def cross_marks(a):
    """an x halfway between posts (the mesh)"""
    rows = []
    for i in range(POSTS):
        x = f"Width*(MIN({i},User.N)+0.5*({i}<User.N))/User.N"
        rows += [moveto(f"{x}-{a}", f"Height*0.5-{a}"), lineto(f"{x}+{a}", f"Height*0.5+{a}"),
                 moveto(f"{x}-{a}", f"Height*0.5+{a}"), lineto(f"{x}+{a}", f"Height*0.5-{a}")]
    return rows


def fence(file, name_u, names, prompts, keywords, comment, spacing, color, marks):
    m = strip(file, name_u, names, prompts, keywords, comment, 100, 10000, KIND_FENCE, color, wlabel=THICK_L, wprompt=THICK_P)
    finish_strip(m, user=[("N", f"MAX(1,MIN({POSTS},ROUND(Width/Prop.PostSpacing,0)))", None, f"Felder zwischen den Pfosten (1 bis {POSTS})")],
                 props=[length_row("PostSpacing", SPACING["label"], SPACING["prompt"], spacing)])
    m.geom(seg("0", "Height*0.5", "Width", "Height*0.5"), nofill=True, comment="der Zaun")
    m.geom(marks, nofill=True, comment="die Pfosten (Papiermaß); die über User.N liegen auf dem letzten")
    return m


def wooden_fence():
    a = paper(0.7)[0]
    return fence("wooden_fence", "Wooden fence", T("Holzzaun", "Wooden fence", "Valla de madera", "Recinzione in legno", "Clôture en bois"),
                 T("Holzzaun auf seiner Achse: ziehen Sie die Enden; Pfostenabstand in den Shape-Daten, Tore rasten ein.",
                   "Wooden fence on its axis: drag its ends; post spacing in the shape data, gates snap in.",
                   "Valla de madera sobre su eje: arrastre los extremos; distancia entre postes en los datos de forma, las puertas encajan.",
                   "Recinzione in legno sul suo asse: trascinarne le estremità; interasse dei pali nei dati della forma, i cancelli si inseriscono.",
                   "Clôture en bois sur son axe : faites glisser ses extrémités ; entraxe des poteaux dans les données de forme, les portails s'insèrent."),
                 words("Zaun, Holzzaun, Lattenzaun, Gartenzaun, Einfriedung, Grenze", "fence, wooden fence, picket fence, garden fence, boundary",
                       "valla, cerca, madera, linde", "recinzione, staccionata, legno, confine", "clôture, palissade, bois, limite"),
                 "Holzzaun (SH-178; SH-164): Linie mit quadratischen Pfosten (1,4 mm auf dem Papier), Pfostenabstand 2,00 m.",
                 2000, WOOD, square_marks(a))


def chain_link_fence():
    a = paper(0.6)[0]
    return fence("chain_link_fence", "Chain-link fence",
                 T("Maschendrahtzaun", "Chain-link fence", "Valla de malla", "Recinzione a rete", "Clôture grillagée"),
                 T("Maschendrahtzaun auf seiner Achse: ziehen Sie die Enden; Pfostenabstand in den Shape-Daten, Tore rasten ein.",
                   "Chain-link fence on its axis: drag its ends; post spacing in the shape data, gates snap in.",
                   "Valla de malla sobre su eje: arrastre los extremos; distancia entre postes en los datos de forma, las puertas encajan.",
                   "Recinzione a rete sul suo asse: trascinarne le estremità; interasse dei pali nei dati della forma, i cancelli si inseriscono.",
                   "Clôture grillagée sur son axe : faites glisser ses extrémités ; entraxe des poteaux dans les données de forme, les portails s'insèrent."),
                 words("Zaun, Maschendraht, Drahtzaun, Metallzaun, Einfriedung", "fence, chain-link, wire fence, mesh fence, boundary",
                       "valla, malla, alambrada, linde", "recinzione, rete metallica, confine", "clôture, grillage, treillis, limite"),
                 "Maschendrahtzaun (SH-178; SH-164 „Maschendraht“): Linie mit runden Pfosten und einem Kreuz (Masche) in jedem\n"
                 "Feld, Pfostenabstand 2,50 m.", 2500, STONE, circle_marks(a) + cross_marks(paper(0.8)[0]))


def gate(file, name_u, names, prompts, keywords, comment, width, color, round_posts=False):
    m = opening(file, name_u, names, prompts, keywords, comment, width, KIND_FENCE, 1, 100, color)
    m.user(m.open_user + [
        ("M", "MAX(Height*0.5,1 mm*User.S)", "MAX(Height*0.5,0.04 in*User.S)", "halbe Höhe der Abdeckung über der Zaunlinie"),
        ("Hx", "IF(Prop.HingeRight,Width,0)", None, "Bänder am Ende (rechts) oder am Anfang"),
        ("Sx", "IF(Prop.HingeRight,-1,1)"),
        ("D", "IF(Prop.OtherSide,-1,1)", None, "Aufschlag zur einen oder anderen Seite")])
    MW.swing_parts(m, hinge=True)
    a = paper(0.6 if round_posts else 0.7)[0]
    m.cells(FillForegnd=LIGHT, FillBkgnd=LIGHT, FillPattern="1")
    m.geom(rect("0", "Height*0.5-User.M", "Width", "Height*0.5+User.M"), noline=True, comment="deckt den Zaun im Tor ab")
    if round_posts:
        m.geom([ellipse(x, "Height*0.5", a, a) for x in ("0", "Width")], nofill=True, comment="Torpfosten (rund wie die des Zauns)")
    else:
        m.geom(sum(([moveto(f"{x}-{a}", f"Height*0.5-{a}"), lineto(f"{x}+{a}", f"Height*0.5-{a}"), lineto(f"{x}+{a}", f"Height*0.5+{a}"),
                       lineto(f"{x}-{a}", f"Height*0.5+{a}"), lineto(f"{x}-{a}", f"Height*0.5-{a}")] for x in ("0", "Width")), []),
               nofill=True, comment="Torpfosten")
    m.geom([moveto("User.Hx", "Height*0.5"), lineto("User.Hx", "Height*0.5+User.D*Width"),
            earcto("Width-User.Hx", "Height*0.5", "User.Hx+User.Sx*Width*0.70711", "Height*0.5+User.D*Width*0.70711")],
           nofill=True, comment="Flügel und Aufschlag (Viertelkreis)")
    return m


def wooden_gate():
    return gate("wooden_gate", "Wooden fence gate",
                T("Holzzauntor", "Wooden fence gate", "Puerta de valla de madera", "Cancello in legno", "Portillon en bois"),
                T("Gartentor im Holzzaun: rastet in einen Zaun ein; Anschlag und Aufschlagseite im Kontextmenü.",
                  "Garden gate in a wooden fence: snaps into a fence; hinges and swing side in the context menu.",
                  "Puerta de jardín en una valla de madera: encaja en una valla; bisagras y lado de apertura en el menú contextual.",
                  "Cancello da giardino in una recinzione di legno: si inserisce in una recinzione; cerniere e lato di apertura nel menu contestuale.",
                  "Portillon dans une clôture en bois : s'insère dans une clôture ; charnières et côté d'ouverture dans le menu contextuel."),
                words("Tor, Gartentor, Pforte, Zauntor, Holztor, Eingang", "gate, garden gate, wicket, fence gate, entrance",
                      "puerta, cancela, entrada", "cancello, cancelletto, ingresso", "portail, portillon, entrée"),
                "Holzzauntor (SH-178): 1D längs im Zaun (User.JFD_Opening 1, Art Zaun), 1,00 m breit; deckt den Zaun ab, Torpfosten\n"
                "an beiden Enden, Flügel mit Viertelkreis wie die Tür von JD31; Anschlag und Seite im Kontextmenü.", 1000, WOOD)


def chain_link_gate():
    return gate("chain_link_gate", "Chain-link fence gate",
                T("Maschendrahttor", "Chain-link fence gate", "Puerta de valla de malla", "Cancello a rete", "Portillon grillagé"),
                T("Gartentor im Maschendrahtzaun: rastet in einen Zaun ein; Anschlag und Aufschlagseite im Kontextmenü.",
                  "Garden gate in a chain-link fence: snaps into a fence; hinges and swing side in the context menu.",
                  "Puerta de jardín en una valla de malla: encaja en una valla; bisagras y lado de apertura en el menú contextual.",
                  "Cancello da giardino in una recinzione a rete: si inserisce in una recinzione; cerniere e lato di apertura nel menu contestuale.",
                  "Portillon dans une clôture grillagée : s'insère dans une clôture ; charnières et côté d'ouverture dans le menu contextuel."),
                words("Tor, Gartentor, Zauntor, Maschendraht, Drahttor, Eingang", "gate, garden gate, fence gate, chain-link, wire gate, entrance",
                      "puerta, cancela, malla, entrada", "cancello, rete metallica, ingresso", "portail, portillon, grillage, entrée"),
                "Maschendrahttor (SH-178, Visio: „Maschendr… (Tor)“): 1D längs im Zaun (User.JFD_Opening 1, Art Zaun), 1,00 m breit;\n"
                "wie das Holzzauntor, die Torpfosten rund wie die des Maschendrahtzauns.", 1000, STONE, round_posts=True)


# ------------------------------------------------------------------------------- posts

POSTS_OF = {
    "wood": ("wooden_post", "Wooden post", T("Holzpfosten", "Wooden post", "Poste de madera", "Palo in legno", "Poteau en bois"),
             T("Holzpfosten von oben (12 x 12 cm), in echter Größe.", "Wooden post from above (12 x 12 cm), in real size.",
               "Poste de madera visto desde arriba (12 x 12 cm), a tamaño real.", "Palo in legno visto dall'alto (12 x 12 cm), in grandezza reale.",
               "Poteau en bois vu de dessus (12 x 12 cm), en grandeur réelle."),
             words("Pfosten, Holzpfosten, Zaunpfosten, Kantholz, Pfahl", "post, wooden post, fence post, timber post, stake",
                   "poste, poste de madera, poste de valla", "palo, palo in legno, paletto", "poteau, poteau en bois, piquet"),
             "Holzpfosten (SH-178): Kantholz 120 x 120 mm, eine Fläche.", 120, WOOD),
    "concrete": ("concrete_post", "Concrete post",
                 T("Betonpfosten", "Concrete post", "Poste de hormigón", "Palo in calcestruzzo", "Poteau en béton"),
                 T("Betonpfosten von oben (10 x 10 cm, Kanten gefast), in echter Größe.",
                   "Concrete post from above (10 x 10 cm, chamfered edges), in real size.",
                   "Poste de hormigón visto desde arriba (10 x 10 cm, cantos achaflanados), a tamaño real.",
                   "Palo in calcestruzzo visto dall'alto (10 x 10 cm, spigoli smussati), in grandezza reale.",
                   "Poteau en béton vu de dessus (10 x 10 cm, arêtes chanfreinées), en grandeur réelle."),
                 words("Pfosten, Betonpfosten, Zaunpfosten, Betonpfahl, Stütze", "post, concrete post, fence post, concrete stake",
                       "poste, poste de hormigón, poste de valla", "palo, palo in calcestruzzo, paletto", "poteau, poteau en béton, piquet"),
                 "Betonpfosten (SH-178): 100 x 100 mm, die Kanten 15 mm gefast (Achteck), eine Fläche.", 100, STONE),
    "metal": ("metal_post", "Metal post", T("Metallpfosten", "Metal post", "Poste metálico", "Palo metallico", "Poteau métallique"),
              T("Metallpfosten von oben (Rohr Ø 6 cm), in echter Größe.", "Metal post from above (tube Ø 6 cm), in real size.",
                "Poste metálico visto desde arriba (tubo Ø 6 cm), a tamaño real.", "Palo metallico visto dall'alto (tubo Ø 6 cm), in grandezza reale.",
                "Poteau métallique vu de dessus (tube Ø 6 cm), en grandeur réelle."),
              words("Pfosten, Metallpfosten, Rohrpfosten, Zaunpfosten, Stahlpfosten", "post, metal post, tube post, fence post, steel post",
                    "poste, poste metálico, poste de valla, tubo", "palo, palo metallico, paletto, tubo", "poteau, poteau métallique, piquet, tube"),
              "Metallpfosten (SH-178, Visio: „Metallpfost…“): Rohr Ø 60 mm als Ring (Wand 6 mm, die Öffnung ein Loch).", 60, STONE),
}


def post(kind):
    file, name_u, names, prompts, keywords, comment, d, color = POSTS_OF[kind]
    m = Real(file, name_u, names, prompts, keywords, comment, d, d, color=color, cap=0.05)
    if kind == "wood":
        m.box(0, 0, d, d, comment="Pfosten")
    elif kind == "concrete":
        m.area(m.octagon(0, 0, d, d, 15), comment="Pfosten (Kanten gefast)")
    else:
        m.area(m.ell(d / 2, d / 2, d / 2), comment="Rohr")
        m.area(m.ell(d / 2, d / 2, d / 2 - 6), comment="Rohr innen (Loch)")
    return m


# ------------------------------------------------------------------------------- garden walls

WALL_P = T("Dicke der Mauer (ein Tor darin nimmt sie an)", "Thickness of the wall (a gate in it takes it)",
           "Espesor del muro (una puerta en él lo toma)", "Spessore del muro (un cancello lo assume)",
           "Épaisseur du mur (un portail l'adopte)")
WALL_K = 80   # bricks per row drawn at most (20 m); a longer wall spreads them wider
STONE_K = 30  # modules of the stone wall drawn at most (36 m)


def wall_strip(file, name_u, names, prompts, keywords, comment, width, pitch, k, color):
    """a wall: a strip of the fences' kind (gates dock into it), tinted stronger than a hedge and outlined; User.N
    units of `pitch` mm over the length (1 to k; a longer wall spreads them)"""
    m = strip(file, name_u, names, prompts, keywords, comment, width, 6000, KIND_FENCE, color, wlabel=THICK_L, wprompt=WALL_P,
              fill=MID_FILL)
    finish_strip(m, user=[("P", f"{pitch} mm", f"{n(pitch / 25.4)} in", "Länge eines Steins bzw. Abschnitts (echte Länge)"),
                          ("N", f"MAX(1,MIN({k},ROUND(Width/User.P,0)))", None,
                           f"Steine bzw. Abschnitte über die Länge (1 bis {k}); die über User.N liegen auf dem Ende")])
    # half the thickness past each end, as JD31's walls: two walls joined over a corner close it
    m.geom(rect("-Height*0.5", "0", "Width+Height*0.5", "Height"), comment="die Mauer (an jedem Ende um die halbe Dicke länger)")
    return m


def xm(i, f):
    """x of the fraction f of unit i of a wall (units past User.N on the end)"""
    v = n(i + f)
    return "0" if v == "0" else f"Width*MIN({v},User.N)/User.N"


def garden_wall():
    m = wall_strip("garden_wall", "Garden wall", T("Gartenmauer", "Garden wall", "Muro de jardín", "Muro da giardino", "Mur de jardin"),
                   T("Gemauerte Gartenmauer auf ihrer Achse: ziehen Sie die Enden; Dicke in den Shape-Daten, Tore rasten ein.",
                     "Brick garden wall on its axis: drag its ends; thickness in the shape data, gates snap in.",
                     "Muro de jardín de ladrillo sobre su eje: arrastre los extremos; espesor en los datos de forma, las puertas encajan.",
                     "Muro da giardino in mattoni sul suo asse: trascinarne le estremità; spessore nei dati della forma, i cancelli si inseriscono.",
                     "Mur de jardin en briques sur son axe : faites glisser ses extrémités ; épaisseur dans les données de forme, les portails s'insèrent."),
                   words("Mauer, Gartenmauer, Ziegelmauer, Einfriedung, Grenze, Mauerwerk", "wall, garden wall, brick wall, boundary wall, masonry",
                         "muro, tapia, ladrillo, linde", "muro, muretto, mattoni, confine", "mur, muret, briques, clôture, maçonnerie"),
                   "Gartenmauer (SH-178, Visio: „Mauer“): Streifen der Zäune (KIND_FENCE, Tore docken hinein), 240 mm dick, kräftiger\n"
                   "getönt mit Umriss; obenauf eine Läuferschicht aus zwei Reihen Ziegeln (Fuge längs in der Mitte, Stoßfugen alle 25 cm\n"
                   "in echter Länge, die zweite Reihe um einen halben Stein versetzt; bis 20 m, darüber weiter verteilt).",
                   240, 250, WALL_K, BRICK)
    rows = seg("0", "Height*0.5", "Width", "Height*0.5")
    for i in range(1, WALL_K + 1):
        rows += seg(xm(i, 0), "0", xm(i, 0), "Height*0.5")
    for i in range(WALL_K):
        rows += seg(xm(i, 0.5), "Height*0.5", xm(i, 0.5), "Height")
    m.geom(rows, nofill=True, comment="Fugen der Läuferschicht (Stoßfugen über User.N liegen auf dem Ende)")
    return m


# the joints of a stone wall in one unit (fractions of its length along, of the thickness across): the bed joint
# through the middle, the cross joints of the two courses
STONE_MID = [(0.0, 0.5), (0.16, 0.4), (0.38, 0.6), (0.6, 0.43), (0.82, 0.59), (1.0, 0.5)]
STONE_LOW = [(0.1, 0.14), (0.3, 0.26), (0.5, 0.55), (0.74, 0.7)]
STONE_HIGH = [(0.2, 0.23), (0.46, 0.42), (0.68, 0.72), (0.91, 0.88)]


def stone_mid(f):
    for (x0, y0), (x1, y1) in zip(STONE_MID, STONE_MID[1:]):
        if x0 <= f <= x1:
            return y0 + (y1 - y0) * (f - x0) / (x1 - x0)
    return 0.5


def stone_wall():
    m = wall_strip("stone_wall", "Stone wall", T("Natursteinmauer", "Stone wall", "Muro de piedra", "Muro in pietra", "Mur en pierre"),
                   T("Natursteinmauer (Bruchstein) auf ihrer Achse: ziehen Sie die Enden; Dicke in den Shape-Daten, Tore rasten ein.",
                     "Natural stone wall (rubble) on its axis: drag its ends; thickness in the shape data, gates snap in.",
                     "Muro de piedra natural (mampostería) sobre su eje: arrastre los extremos; espesor en los datos de forma, las puertas encajan.",
                     "Muro in pietra naturale sul suo asse: trascinarne le estremità; spessore nei dati della forma, i cancelli si inseriscono.",
                     "Mur en pierre naturelle (moellons) sur son axe : faites glisser ses extrémités ; épaisseur dans les données de forme, les portails s'insèrent."),
                   words("Mauer, Natursteinmauer, Steinmauer, Bruchsteinmauer, Trockenmauer, Einfriedung", "wall, stone wall, rubble wall, dry stone wall, boundary",
                         "muro, muro de piedra, mampostería, piedra seca", "muro, muro in pietra, muro a secco", "mur, mur en pierre, moellons, pierre sèche"),
                   "Natursteinmauer (SH-178, Visio: „Steinmauer“): Streifen der Zäune (KIND_FENCE, Tore docken hinein), 400 mm dick,\n"
                   "kräftiger getönt mit Umriss; unregelmäßige Steinfugen: eine geknickte Lagerfuge in der Mitte und schräge Stoßfugen\n"
                   "in zwei Lagen, je Abschnitt von 1,20 m in echter Länge gleich (bis 36 m, darüber weiter verteilt).",
                   400, 1200, STONE_K, STONE)
    rows = [moveto("0", "Height*0.5")]
    for i in range(STONE_K):
        rows += [lineto(xm(i, f), f"Height*{n(y)}") for f, y in STONE_MID[1:]]
    for i in range(STONE_K):
        for a, b in STONE_LOW:
            rows += seg(xm(i, a), "0", xm(i, b), f"Height*{n(round(stone_mid(b), 4))}")
        for a, b in STONE_HIGH:
            rows += seg(xm(i, a), f"Height*{n(round(stone_mid(a), 4))}", xm(i, b), "Height")
    m.geom(rows, nofill=True, comment="Steinfugen (Abschnitte über User.N liegen auf dem Ende)")
    return m


# ------------------------------------------------------------------------------- areas

def area_master(file, name_u, names, prompts, keywords, comment, w, h, color, cap=0.02, paper=False):
    return Real(file, name_u, names, prompts, keywords, comment, w, h, size=("Length", "AreaWidth"), color=color, cap=cap, paper=paper)


def area_tail(w, h):
    return {"de": f" Länge und Breite ({n(w / 1000).replace('.', ',')} x {n(h / 1000).replace('.', ',')} m) in den Shape-Daten; das Muster dehnt sich mit.",
            "en": f" Length and width ({n(w / 1000)} x {n(h / 1000)} m) in the shape data; the pattern stretches with it.",
            "es": f" Longitud y anchura ({n(w / 1000).replace('.', ',')} x {n(h / 1000).replace('.', ',')} m) en los datos de forma; el dibujo se estira.",
            "it": f" Lunghezza e larghezza ({n(w / 1000).replace('.', ',')} x {n(h / 1000).replace('.', ',')} m) nei dati della forma; il motivo si adatta.",
            "fr": f" Longueur et largeur ({n(w / 1000).replace('.', ',')} x {n(h / 1000).replace('.', ',')} m) dans les données de forme ; le motif s'étire."}


def told(d, w, h):
    t = area_tail(w, h)
    return {l: d[l] + t[l] for l in d}


def grid(m, nx, ny, w, h, offset_rows=False, comment=None):
    """stones in nx columns and ny rows over w x h mm, a joint between; offset_rows: every other row by
    half a stone (running bond), the halves at the ends"""
    first = True
    for r in range(ny):
        y0, y1 = h * r / ny, h * (r + 1) / ny
        ya = (y0, 0.5) if r > 0 else y0
        yb = (y1, -0.5) if r < ny - 1 else y1
        cuts = [w * i / nx for i in range(nx + 1)]
        if offset_rows and r % 2 == 1:
            cuts = [0.0] + [w * (i + 0.5) / nx for i in range(nx)] + [w]
        for i in range(len(cuts) - 1):
            xa = (cuts[i], 0.5) if i > 0 else cuts[i]
            xb = (cuts[i + 1], -0.5) if i < len(cuts) - 2 else cuts[i + 1]
            m.box(xa, ya, xb, yb, comment=comment if first else None)
            first = False


def concrete_slabs():
    w, h = 3000, 1800
    m = area_master("concrete_slabs", "Concrete slabs", T("Betonplatten", "Concrete slabs", "Losas de hormigón", "Lastre di calcestruzzo",
                                                          "Dalles en béton"),
                    told(T("Fläche aus Betonplatten (Gehwegplatten) im Kreuzfugenverband.", "Area of concrete slabs (paving slabs) in a grid.",
                           "Superficie de losas de hormigón en cuadrícula.", "Superficie di lastre di calcestruzzo a griglia.",
                           "Surface de dalles en béton en quadrillage."), w, h),
                    words("Betonplatten, Gehwegplatten, Terrassenplatten, Pflaster, Belag, Fläche", "concrete slabs, paving slabs, patio slabs, paving, surface",
                          "losas, baldosas, pavimento", "lastre, piastrelle, pavimentazione", "dalles, pavage, revêtement"),
                    "Betonplatten (SH-178): 5 x 3 Platten mit Fuge (Muster dehnt sich mit), 3,00 x 1,80 m.", w, h, STONE)
    grid(m, 5, 3, w, h, comment="Platten")
    return m


# ---- laying patterns: stones as polygons in mm on the nominal area, cut to it, each a section, joints between
# (on the area's border no joint)

EPS = 0.01
R2 = math.sqrt(2.0)


def _clip(pts, a, b, c):
    """the polygon pts cut to the half-plane a*x + b*y <= c (Sutherland-Hodgman)"""
    out = []
    k = len(pts)
    for i in range(k):
        p, r = pts[i], pts[(i + 1) % k]
        fp = a * p[0] + b * p[1] - c
        fr = a * r[0] + b * r[1] - c
        if fp <= EPS:
            out.append(p)
        if (fp <= EPS) != (fr <= EPS):
            t = fp / (fp - fr)
            out.append((p[0] + (r[0] - p[0]) * t, p[1] + (r[1] - p[1]) * t))
    return out


def _same(p, r, tol=EPS):
    return abs(p[0] - r[0]) <= tol and abs(p[1] - r[1]) <= tol


def _clean(pts):
    """without repeated corners and corners on a straight line"""
    out = []
    for p in pts:
        if not out or not _same(p, out[-1]):
            out.append(p)
    while len(out) > 1 and _same(out[0], out[-1]):
        out.pop()
    changed = True
    while changed and len(out) >= 3:
        changed = False
        for i in range(len(out)):
            a, b, c = out[i - 1], out[i], out[(i + 1) % len(out)]
            ux, uy, vx, vy = b[0] - a[0], b[1] - a[1], c[0] - b[0], c[1] - b[1]
            if abs(ux * vy - uy * vx) <= 1e-6 * math.hypot(ux, uy) * math.hypot(vx, vy) and ux * vx + uy * vy > 0:
                del out[i]
                changed = True
                break
    return out if len(out) >= 3 else []


def _area(pts):
    return 0.5 * sum(pts[i - 1][0] * pts[i][1] - pts[i][0] * pts[i - 1][1] for i in range(len(pts)))


def cut(pts, w, h):
    """a polygon cut to the area 0..w x 0..h"""
    for a, b, c in ((-1, 0, 0), (1, 0, w), (0, -1, 0), (0, 1, h)):
        pts = _clip(pts, a, b, c)
        if len(pts) < 3:
            return []
    return _clean(pts)


def _border(p, r, w, h):
    return any(abs(p[i] - v) <= EPS and abs(r[i] - v) <= EPS for v, i in ((0, 0), (w, 0), (0, 1), (h, 1)))


def jointed(pts, w, h):
    """the corners of a stone (mm, counter-clockwise) moved in by half a joint (User.J) from each edge that is not on
    the area's border: (mm, joints) pairs for Real.poly"""
    k = len(pts)
    nrm, ds = [], []
    for i in range(k):
        p, r = pts[i], pts[(i + 1) % k]
        dx, dy = r[0] - p[0], r[1] - p[1]
        ln = math.hypot(dx, dy)
        nrm.append((-dy / ln, dx / ln))
        ds.append(0.0 if _border(p, r, w, h) else 0.5)
    out = []
    for i in range(k):
        (ax, ay), da = nrm[i - 1], ds[i - 1]
        (bx, by), db = nrm[i], ds[i]
        det = ax * by - ay * bx
        if abs(det) < 1e-3:
            vx, vy = ax * da, ay * da
        else:
            vx, vy = (da * by - ay * db) / det, (ax * db - da * bx) / det
        x, y = pts[i]
        out.append(((x, round(vx, 4)) if abs(vx) > 1e-4 else x, (y, round(vy, 4)) if abs(vy) > 1e-4 else y))
    return out


MIN_PIECE = 0.01   # pieces smaller than this share of the area's mean stone are left out (none in the patterns here)


def lay(m, stones, w, h, comment):
    """stones (polygons in mm) cut to the area, each a section; returns the number of pieces"""
    pieces = []
    for pts in stones:
        pts = cut(pts, w, h)
        if pts:
            a = _area(pts)
            pieces.append(pts if a > 0 else pts[::-1])
    if not pieces:
        return 0
    mean = sum(_area(p) for p in pieces) / len(pieces)
    pieces = [p for p in pieces if _area(p) >= mean * MIN_PIECE]
    pieces.sort(key=lambda p: (round(min(y for _, y in p), 3), round(min(x for x, _ in p), 3)))
    for i, pts in enumerate(pieces):
        m.area(m.poly(jointed(pts, w, h)), comment=comment if i == 0 else None)
    return len(pieces)


def box_pts(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def turned(pts, g):
    """corners (u, v) in units of a stone grid turned by 45°: x = g (u - v), y = g (u + v); g the grid's step along
    the area's sides (the grid's cell side divided by the square root of 2)"""
    return [(g * (u - v), g * (u + v)) for u, v in pts]


def herringbone(u, w, h, turn=False):
    """herringbone of stones 2 x 1 (in u): H_k = [k, k+2] x [k, k+1], V_k = [k, k+1] x [k+1, k+3], the band repeated
    by (0, 4); turn: the same turned by 45° (u then the step along the sides)"""
    out = []
    span = int((w + h) / u) + 6
    for j in range(-span, span):
        for k in range(-span, span):
            for pts in (box_pts(k, k + 4 * j, k + 2, k + 1 + 4 * j), box_pts(k, k + 1 + 4 * j, k + 1, k + 3 + 4 * j)):
                out.append(turned(pts, u) if turn else [(x * u, y * u) for x, y in pts])
    return out


def basket(b, w, h):
    """basket weave: blocks of b x b, two stones each, along and across in turn"""
    out = []
    for j in range(int(h / b + 0.5)):
        for i in range(int(w / b + 0.5)):
            x, y = i * b, j * b
            if (i + j) % 2 == 0:
                out += [box_pts(x, y, x + b, y + b / 2), box_pts(x, y + b / 2, x + b, y + b)]
            else:
                out += [box_pts(x, y, x + b / 2, y + b), box_pts(x + b / 2, y, x + b, y + b)]
    return out


def english_bond(t, w, h):
    """rows of stretchers (2t x t) and of headers (t x 2t) in turn, the joints of every stretcher row in line"""
    out, y, r = [], 0.0, 0
    while y < h - EPS:
        if r % 2 == 0:
            out += [box_pts(x, y, x + 2 * t, y + t) for x in range(0, int(w), int(2 * t))]
            y += t
        else:
            out += [box_pts(x, y, x + t, y + 2 * t) for x in range(0, int(w), int(t))]
            y += 2 * t
        r += 1
    return out


def diagonal_bond(g, w, h):
    """running bond of stones 2 x 1 turned by 45° (g the grid's step along the sides)"""
    out = []
    span = int((w + h) / g) + 6
    for r in range(-span, span):
        for i in range(-span, span):
            u0 = 2 * i + (r % 2)
            out.append(turned(box_pts(u0, r, u0 + 2, r + 1), g))
    return out


# the laying patterns of the brick pavings: the bond in the name (short) and in the QuickInfo (a phrase), how the comment
# describes the pattern
BRICK_NAMES = {
    1: (T("Läuferverband", "running bond", "a soga", "a correre", "joints décalés"),
        T("im Läuferverband", "in running bond", "aparejo a soga", "a correre", "à joints décalés"),
        "Läuferverband, 4 Steine je Reihe, 6 Reihen, jede zweite um einen halben Stein versetzt"),
    2: (T("Fischgrät 90°", "herringbone 90°", "espiga 90°", "spina di pesce 90°", "chevrons 90°"),
        T("im Fischgrätverband (90° zu den Rändern)", "in herringbone bond (at 90° to the edges)", "en espiga (a 90° de los bordes)",
          "a spina di pesce (a 90° rispetto ai bordi)", "à chevrons (à 90° des bords)"),
        "Fischgrätverband 90°: Steine 0,40 x 0,20 m parallel zu den Rändern, je einer längs an das Ende eines queren\n"
        "(Treppe schräg über die Fläche); am Rand geschnittene Steine sind halbe oder ganze Raster"),
    3: (T("Fischgrät 45°", "herringbone 45°", "espiga 45°", "spina di pesce 45°", "chevrons 45°"),
        T("im Fischgrätverband (45° zu den Rändern)", "in herringbone bond (at 45° to the edges)", "en espiga (a 45° de los bordes)",
          "a spina di pesce (a 45° rispetto ai bordi)", "à chevrons (à 45° des bords)"),
        "Fischgrätverband 45°: derselbe Verband um 45° gedreht (Steine 0,38 x 0,19 m, die Spitzen der Gräten längs der Fläche);\n"
        "die Ränder laufen durch die Ecken des Rasters, geschnittene Steine sind halbe Raster (Dreiecke)"),
    4: (T("Parkettverband", "basket weave", "cesta", "intreccio", "vannerie"),
        T("im Parkettverband (Korbgeflecht)", "in basket weave", "en aparejo de cesta", "a intreccio (a cesto)", "en vannerie"),
        "Parkettverband (Korbgeflecht): Felder 0,40 x 0,40 m aus je zwei Steinen, abwechselnd längs und quer, 5 x 3 Felder"),
    5: (T("Blockverband", "English bond", "aparejo inglés", "all'inglese", "appareil anglais"),
        T("im Blockverband (Reihen längs und quer im Wechsel)", "in English bond (rows along and across in turn)",
          "en aparejo inglés (hiladas a lo largo y a lo ancho alternas)", "all'inglese (file alternate per lungo e per largo)",
          "en appareil anglais (rangs en long et en travers alternés)"),
        "Blockverband: Läuferreihen (Steine 0,40 x 0,20 m längs) und Binderreihen (dieselben Steine quer) im Wechsel, die Fugen\n"
        "der Läuferreihen übereinander.  Deutung: der Mauerwerksverband (Läufer- und Binderschichten) als Pflaster"),
    6: (T("Diagonalverband", "diagonal bond", "aparejo diagonal", "diagonale", "diagonale"),
        T("im Diagonalverband (Läuferverband unter 45°)", "in diagonal bond (running bond at 45°)", "en aparejo diagonal (a soga a 45°)",
          "in diagonale (a correre a 45°)", "en diagonale (joints décalés à 45°)"),
        "Diagonalverband: Läuferverband unter 45° zu den Rändern (Steine 0,38 x 0,19 m, jede Reihe um einen halben Stein\n"
        "versetzt); die Ränder laufen durch die Ecken des Rasters"),
}

# the brick pavings: area 2.00 x 1.20 m; the 90° herringbone on cells of 1/15 of the length (133.3 mm), the 45°
# patterns on a grid of 100 mm along the sides (cells of 141.4 mm); the net of the cobblestones on 1/15 of the length
BRICK_U = 2000 / 15
BRICK_G = 100


def brick_paving(k):
    w, h = 2000, 1200
    short, phrase, desc = BRICK_NAMES[k]
    m = area_master(f"brick_paving_{k}", f"Brick paving {k}",
                    T(f"Ziegelpflaster {k} ({short['de']})", f"Brick paving {k} ({short['en']})", f"Pavimento de ladrillo {k} ({short['es']})",
                      f"Pavimentazione in mattoni {k} ({short['it']})", f"Pavé de briques {k} ({short['fr']})"),
                    told(T(f"Klinkerpflaster {phrase['de']}.", f"Brick paving {phrase['en']}.", f"Pavimento de ladrillo {phrase['es']}.",
                           f"Pavimentazione in mattoni {phrase['it']}.", f"Pavé de briques {phrase['fr']}."), w, h),
                    words("Pflaster, Klinker, Ziegelpflaster, Verband, Belag, Fläche", "paving, brick, clinker, bond, surface",
                          "pavimento, ladrillo, adoquín, aparejo", "pavimentazione, mattoni, clinker", "pavage, briques, appareil"),
                    f"Ziegelpflaster {k} (SH-178): {desc}\n(Muster dehnt sich mit), 2,00 x 1,20 m.", w, h, BRICK)
    if k == 1:
        grid(m, 4, 6, w, h, offset_rows=True, comment="Steine")
    elif k == 2:
        lay(m, herringbone(BRICK_U, w, h), w, h, "Steine")
    elif k == 3:
        lay(m, herringbone(BRICK_G, w, h, turn=True), w, h, "Steine")
    elif k == 4:
        lay(m, basket(400, w, h), w, h, "Steine")
    elif k == 5:
        lay(m, english_bond(200, w, h), w, h, "Steine")
    else:
        lay(m, diagonal_bond(BRICK_G, w, h), w, h, "Steine")
    return m


# ---- cobblestones and natural stone

COBBLE_NAMES = {
    1: (T("Reihenpflaster", "rows", "en hileras", "a file", "en rangées"),
        T("Pflaster aus Natursteinwürfeln in Reihen mit versetzten Stoßfugen (Reihenpflaster).",
          "Cobblestone paving in rows with staggered joints.", "Adoquinado de piedra en hileras con juntas desplazadas.",
          "Pavimentazione in cubetti di pietra a file con giunti sfalsati.", "Pavés de pierre en rangées à joints décalés."),
        "Reihenpflaster: 6 Reihen von 0,20 m, Steine 0,16 bis 0,24 m lang (fest gewürfelt), keine Stoßfuge näher als 5 cm an\n"
        "einer der Nachbarreihe"),
    2: (T("Segmentbogen", "segmental arcs", "en arcos", "ad archi", "en arcs"),
        T("Pflaster aus Natursteinwürfeln in Segmentbögen (Segmentbogenpflaster).", "Cobblestone paving laid in segmental arcs.",
          "Adoquinado de piedra en arcos segmentales.", "Pavimentazione in cubetti di pietra ad archi contrastanti.",
          "Pavés de pierre posés en arcs segmentaires."),
        "Segmentbogenpflaster: je Reihe zwei Bögen (Sehne 1,00 m, Stich 0,10 m, Radius 1,30 m), Reihen von 0,20 m, fünf\n"
        "Steine je Bogen, jede zweite Reihe um einen halben Stein versetzt; die Steine sind Vierecke mit geraden Kanten (die Bögen\n"
        "entstehen aus ihren Fugen); die Ränder liegen zwischen den Bögen, die Randsteine sind 5 bis 15 cm hoch"),
    3: (T("Netzpflaster", "diagonal net", "en diagonal", "in diagonale", "en diagonale"),
        T("Pflaster aus quadratischen Steinen über Eck im Netz (Diagonal- oder Netzpflaster).",
          "Paving of square stones set diagonally in a net.", "Adoquinado de piedras cuadradas en diagonal formando una red.",
          "Pavimentazione di pietre quadrate posate in diagonale a rete.", "Pavés carrés posés en diagonale, en réseau."),
        "Netzpflaster (Diagonalpflaster): Quadrate 0,19 m über Eck (45°) mit durchgehenden Fugen in beide Richtungen; die\n"
        "Ränder laufen durch die Ecken des Rasters, geschnittene Steine sind halbe oder Viertelquadrate"),
    4: (T("Wildpflaster", "random", "irregular", "irregolare", "opus incertum"),
        T("Wildpflaster aus unregelmäßigen Natursteinen ohne Reihen.", "Random paving of irregular natural stones without rows.",
          "Adoquinado irregular de piedras naturales sin hileras.", "Pavimentazione irregolare di pietre naturali senza file.",
          "Pavage en opus incertum de pierres naturelles irrégulières, sans rangées."),
        "Wildpflaster: 60 unregelmäßige Steine um 0,20 m (Voronoi-Zellen eines zufällig verrückten Rasters, fester Startwert;\n"
        "nahe Ecken zusammengelegt)"),
}


def rows_of_stones(w, h, t, lo, hi, seed, gap=50):
    """rows of height t, stones lo..hi long (a fixed random sequence), no joint closer than gap to one of the row below"""
    rnd = random.Random(seed)
    out, below = [], []
    y = 0.0
    while y < h - EPS:
        y1 = min(h, y + t)
        x, joints = 0.0, []
        while w - x > hi:
            for _ in range(40):
                s = lo + (hi - lo) * rnd.random()
                if w - (x + s) >= lo and all(abs(x + s - b) >= gap for b in below):
                    break
            out.append(box_pts(x, y, x + s, y1))
            x += s
            joints.append(x)
        out.append(box_pts(x, y, w, y1))
        below = joints
        y = y1
    return out


def segment_arcs(w, h, chord, t, sag, stones):
    """rows of segmental arcs: curve k is y = k*t - t/4 + f(x), f an arc of each chord sagging by `sag` (= t/2: the
    area's edges at y 0 and k*t lie between the arcs); stones between curve k and k+1 with straight edges, `stones` per
    arc, every other row offset by half a stone"""
    r = (chord * chord / 4 + sag * sag) / (2 * sag)
    al = math.asin(chord / 2 / r)

    def f(x):
        # the arc whose chord holds x (at a joint of two arcs both give 0)
        c = (math.floor(x / chord) + 0.5) * chord
        return (r - sag) - math.sqrt(max(r * r - (x - c) ** 2, 0.0))

    out = []
    for k in range(-1, int(h / t) + 1):
        y0 = k * t - t / 4
        th = [-al + 2 * al * (i - (0.5 if k % 2 else 0)) / stones for i in range(stones + 2)]
        th = [-al] + [a for a in th if -al + 1e-9 < a < al - 1e-9] + [al]
        for j in range(int(math.ceil(w / chord))):
            c = (j + 0.5) * chord
            xs = [c + r * math.sin(a) for a in th]
            for xa, xb in zip(xs, xs[1:]):
                out.append([(xa, y0 + f(xa)), (xb, y0 + f(xb)), (xb, y0 + t + f(xb)), (xa, y0 + t + f(xa))])
    return out


def net(g, w, h):
    """squares over the corner (45°) in a net, g the grid's step along the sides"""
    out = []
    span = int((w + h) / g) + 6
    for j in range(-span, span):
        for i in range(-span, span):
            out.append(turned(box_pts(i, j, i + 1, j + 1), g))
    return out


def voronoi(seeds, w, h, snap):
    """the Voronoi cells of the seeds in the area; corners closer than `snap` are laid together (corners on the area's
    border stay on it)"""
    cells = []
    for i, (sx, sy) in enumerate(seeds):
        pts = box_pts(0, 0, w, h)
        for j, (tx, ty) in enumerate(seeds):
            if i != j:
                pts = _clip(pts, tx - sx, ty - sy, (tx * tx + ty * ty - sx * sx - sy * sy) / 2)
                if len(pts) < 3:
                    break
        pts = _clean(pts)
        if pts:
            cells.append(pts)
    groups = []
    for c in cells:
        for p in c:
            for g in groups:
                if _same(p, g[0], snap):
                    g[1].append(p)
                    break
            else:
                groups.append((p, [p]))

    def rep(ps):
        x = sum(p[0] for p in ps) / len(ps)
        y = sum(p[1] for p in ps) / len(ps)
        for p in ps:
            if abs(p[0]) <= EPS or abs(p[0] - w) <= EPS:
                x = p[0]
            if abs(p[1]) <= EPS or abs(p[1] - h) <= EPS:
                y = p[1]
        return (x, y)
    reps = [(g[0], rep(g[1])) for g in groups]
    out = []
    for c in cells:
        q = [next(r for p0, r in reps if _same(p, p0, snap)) for p in c]
        q = _clean(q)
        if q:
            out.append(q)
    return out


def jittered(nx, ny, w, h, jit, seed, offset=False):
    """seeds on a grid of nx x ny cells, each moved by up to jit of its cell (a fixed random sequence); offset: every
    other row by half a cell"""
    rnd = random.Random(seed)
    sx, sy = w / nx, h / ny
    out = []
    for j in range(ny):
        for i in range(nx + (1 if offset and j % 2 else 0)):
            x = (i + 0.5 - (0.5 if offset and j % 2 else 0)) * sx + (rnd.random() - 0.5) * 2 * jit * sx
            y = (j + 0.5) * sy + (rnd.random() - 0.5) * 2 * jit * sy
            out.append((min(max(x, sx * 0.15), w - sx * 0.15), min(max(y, sy * 0.15), h - sy * 0.15)))
    return out


def cobblestones(k):
    w, h = 2000, 1200
    short, what, desc = COBBLE_NAMES[k]
    m = area_master(f"cobblestones_{k}", f"Cobblestones {k}",
                    T(f"Kopfsteinpflaster {k} ({short['de']})", f"Cobblestones {k} ({short['en']})", f"Adoquinado {k} ({short['es']})",
                      f"Pavimentazione in cubetti {k} ({short['it']})", f"Pavés {k} ({short['fr']})"),
                    told(what, w, h),
                    words("Pflaster, Kopfsteinpflaster, Natursteinpflaster, Granit, Basalt, Belag", "paving, cobblestones, setts, granite, natural stone",
                          "adoquinado, adoquines, granito, piedra natural", "cubetti, selciato, porfido, pietra naturale",
                          "pavés, pavage, granit, pierre naturelle"),
                    f"Kopfsteinpflaster {k} (SH-178, Visio: „Kopfsteinpf… {k}“): {desc}\n(Muster dehnt sich mit), 2,00 x 1,20 m.",
                    w, h, STONE)
    if k == 1:
        lay(m, rows_of_stones(w, h, 200, 160, 240, 4711), w, h, "Steine")
    elif k == 2:
        lay(m, segment_arcs(w, h, 1000, 200, 100, 5), w, h, "Steine")
    elif k == 3:
        lay(m, net(BRICK_U, w, h), w, h, "Steine")
    else:
        lay(m, voronoi(jittered(10, 6, w, h, 0.32, 1309), w, h, 28), w, h, "Steine")
    return m


def natural_stone():
    w, h = 3000, 1800
    m = area_master("natural_stone", "Natural stone paving",
                    T("Polygonalplatten", "Natural stone paving", "Pavimento de piedra natural", "Pavimentazione in pietra naturale",
                      "Dallage en pierre naturelle"),
                    told(T("Belag aus unregelmäßigen Natursteinplatten (Polygonalplatten).", "Paving of irregular natural stone slabs (crazy paving).",
                           "Pavimento de losas irregulares de piedra natural.", "Pavimentazione in lastre irregolari di pietra naturale (opus incertum).",
                           "Dallage en dalles irrégulières de pierre naturelle (opus incertum)."), w, h),
                    words("Natursteinplatten, Polygonalplatten, Bruchsteinplatten, Naturstein, Terrasse, Belag",
                          "natural stone, crazy paving, flagstones, slabs, patio, paving",
                          "piedra natural, losas irregulares, enlosado, terraza", "pietra naturale, lastre irregolari, opus incertum, terrazza",
                          "pierre naturelle, opus incertum, dalles, terrasse, dallage"),
                    "Polygonalplatten (SH-178, Visio: „Natursteinpf…“): 24 unregelmäßige Platten um 0,50 m (Voronoi-Zellen eines\n"
                    "zufällig verrückten, reihenweise versetzten Rasters, fester Startwert; nahe Ecken zusammengelegt), 3,00 x 1,80 m.\n"
                    "Deutung: Natursteinbelag aus Polygonalplatten (größer und eckiger als das Wildpflaster).", w, h, STONE)
    lay(m, voronoi(jittered(6, 4, w, h, 0.3, 2718, offset=True), w, h, 45), w, h, "Platten")
    return m


STEPS = {
    "round": ("round_stepping_stone", "Round stepping stone",
              T("Trittplatte rund", "Round stepping stone", "Pasadera redonda", "Lastra da passo rotonda", "Pas japonais rond"),
              "Trittplatte rund (SH-178, Visio: „Runde Platten“): Ø 0,40 m, eine Fläche.", 400, 400),
    "square": ("square_stepping_stone", "Square stepping stone",
               T("Trittplatte quadratisch", "Square stepping stone", "Pasadera cuadrada", "Lastra da passo quadrata", "Pas japonais carré"),
               "Trittplatte quadratisch (SH-178, Visio: „Quadr. Platten“): 0,40 x 0,40 m, eine Fläche.", 400, 400),
    "hexagonal": ("hexagonal_stepping_stone", "Hexagonal stepping stone",
                  T("Trittplatte sechseckig", "Hexagonal stepping stone", "Pasadera hexagonal", "Lastra da passo esagonale",
                    "Pas japonais hexagonal"),
                  "Trittplatte sechseckig (SH-178, Visio: „Sechseckige Platten“): regelmäßiges Sechseck, 0,40 m über die Ecken\n"
                  "(0,35 m über die Seiten), Ecken links und rechts, eine Fläche.", 400, 346.41),
}


def stepping_stone(kind):
    file, name_u, names, comment, w, h = STEPS[kind]
    what = {"round": T("runde", "round", "redonda", "rotonda", "ronde"), "square": T("quadratische", "square", "cuadrada", "quadrata", "carrée"),
            "hexagonal": T("sechseckige", "hexagonal", "hexagonal", "esagonale", "hexagonale")}[kind]
    m = Real(file, name_u, names,
             T(f"Einzelne {what['de']} Trittplatte (Schrittplatte) im Rasen, 40 cm, in echter Größe.",
               f"Single {what['en']} stepping stone in the lawn, 40 cm, in real size.",
               f"Pasadera {what['es']} suelta en el césped, 40 cm, a tamaño real.",
               f"Singola lastra da passo {what['it']} nel prato, 40 cm, in grandezza reale.",
               f"Pas japonais {what['fr']} isolé dans la pelouse, 40 cm, en grandeur réelle."),
             words("Trittplatte, Schrittplatte, Trittstein, Gartenweg, Rasen, Platte", "stepping stone, step stone, garden path, lawn, slab",
                   "pasadera, losa, camino de jardín, césped", "lastra da passo, passo giapponese, vialetto, prato",
                   "pas japonais, dalle, allée de jardin, pelouse"),
             comment, w, h, color=STONE, cap=0.05)
    if kind == "round":
        m.area(m.ell(w / 2, h / 2, w / 2), comment="Platte")
    elif kind == "square":
        m.box(0, 0, w, h, comment="Platte")
    else:
        m.area(m.poly([(0, h / 2), (w / 4, 0), (3 * w / 4, 0), (w, h / 2), (3 * w / 4, h), (w / 4, h)]), comment="Platte")
    return m


# the butt joints of the terrace's boards: where each row of boards is split (fraction of the length)
DECK_SPLITS = [0.62, 0.28, 0.81, 0.45, 0.16, 0.7, 0.36, 0.9, 0.54, 0.22, 0.76, 0.4, 0.66, 0.3, 0.85]


def terrace():
    w, h = 4000, 3000
    m = area_master("terrace", "Terrace", T("Holzterrasse", "Wooden terrace", "Terraza de madera", "Terrazza in legno", "Terrasse en bois"),
                    told(T("Holzterrasse aus Dielen mit versetzten Stößen.", "Wooden terrace of deck boards with staggered butt joints.",
                           "Terraza de tablas de madera con juntas a tope desplazadas.", "Terrazza di doghe in legno con giunti sfalsati.",
                           "Terrasse en lames de bois à joints décalés."), w, h),
                    words("Terrasse, Holzterrasse, Dielen, Terrassendielen, Deck, Holzdeck", "terrace, deck, decking, deck boards, timber deck, patio",
                          "terraza, tarima, tablas, madera", "terrazza, decking, doghe, legno", "terrasse, terrasse bois, lames, platelage"),
                    "Holzterrasse (SH-178, Visio: „Terrasse“): 15 Dielen längs (je 0,20 m), jede an einer anderen Stelle gestoßen,\n"
                    "alle mit Fuge (Muster dehnt sich mit), 4,00 x 3,00 m.  Deutung: Holzterrasse mit Dielen (unterscheidbar von den\n"
                    "Betonplatten).", w, h, WOOD)
    k = len(DECK_SPLITS)
    for r, s in enumerate(DECK_SPLITS):
        ya = (h * r / k, 0.5) if r > 0 else 0
        yb = (h * (r + 1) / k, -0.5) if r < k - 1 else h
        m.box(0, ya, (w * s, -0.5), yb, comment="Dielen" if r == 0 else None)
        m.box((w * s, 0.5), ya, w, yb)
    return m


def lawn():
    w, h = 5000, 4000
    m = area_master("lawn", "Lawn", T("Rasen", "Lawn", "Césped", "Prato", "Pelouse"),
                    told(T("Rasenfläche mit Grasbüscheln.", "Lawn with tufts of grass.", "Césped con matas de hierba.", "Prato con ciuffi d'erba.",
                           "Pelouse avec touffes d'herbe."), w, h),
                    words("Rasen, Wiese, Grünfläche, Gras, Liegewiese", "lawn, grass, meadow, green space, turf",
                          "césped, hierba, pradera, zona verde", "prato, erba, area verde", "pelouse, gazon, herbe, espace vert"),
                    "Rasen (SH-178): Fläche, darin zwölf Grasbüschel als Linien (drei Halme), 5,00 x 4,00 m.", w, h, PLANT, paper=True)
    m.area(m.rect(0, 0, w, h), comment="Rasenfläche")
    rows = []
    a = "1.2 mm*User.S"
    for fx, fy in ((0.12, 0.2), (0.3, 0.55), (0.18, 0.82), (0.45, 0.25), (0.55, 0.7), (0.72, 0.4), (0.85, 0.15), (0.88, 0.78),
                   (0.38, 0.9), (0.65, 0.12), (0.08, 0.5), (0.95, 0.5)):
        x, y = f"Width*{n(fx)}", f"Height*{n(fy)}"
        rows += [moveto(f"{x}-{a}*0.6", f"{y}+{a}"), lineto(x, y), lineto(x, f"{y}+{a}*1.2"), moveto(x, y), lineto(f"{x}+{a}*0.6", f"{y}+{a}")]
    m.geom(rows, nofill=True, comment="Grasbüschel (Papiermaß)")
    return m


# ------------------------------------------------------------------------------- ways

def way(file, name_u, names, prompts, keywords, comment, width, color, round_ends=False, edges=False):
    m = strip(file, name_u, names, prompts, keywords, comment, width, 8000, KIND_WAY, color,
              wprompt=T("Breite des Wegs", "Width of the way", "Anchura del camino", "Larghezza del percorso", "Largeur du chemin"))
    finish_strip(m)
    if round_ends:
        m.geom([moveto("0", "0"), lineto("Width", "0"), arcto("Width", "Height", "Height*0.5"), lineto("0", "Height"),
                arcto("0", "0", "Height*0.5")], noline=True, comment="der Weg mit runden Enden (Wege laufen ineinander)")
    else:
        m.geom(rect("0", "0", "Width", "Height"), noline=True, comment="die Fläche")
    if edges:
        m.geom(seg("0", "0", "Width", "0") + seg("0", "Height", "Width", "Height"), nofill=True, comment="Kanten (Bord)")
    return m


def driveway():
    return way("driveway", "Driveway", T("Einfahrt", "Driveway", "Entrada de vehículos", "Passo carrabile", "Allée carrossable"),
               T("Zufahrt auf ihrer Achse: ziehen Sie die Enden, die Breite steht in den Shape-Daten; Wege verbinden sich Ende an Ende.",
                 "Driveway on its axis: drag its ends, the width is in the shape data; ways join end to end.",
                 "Entrada de vehículos sobre su eje: arrastre los extremos, la anchura está en los datos de forma.",
                 "Passo carrabile sul suo asse: trascinarne le estremità, la larghezza è nei dati della forma.",
                 "Allée carrossable sur son axe : faites glisser ses extrémités, la largeur est dans les données de forme."),
               words("Einfahrt, Zufahrt, Auffahrt, Garagenzufahrt, Weg, Belag", "driveway, access, drive, garage access, way",
                     "entrada, acceso, camino", "passo carrabile, accesso, vialetto", "allée, accès, entrée de garage"),
               "Einfahrt (SH-178): Streifen der Wege (KIND_WAY), 3,00 m breit, getönt ohne Umriss, die Kanten als Linien.",
               3000, STONE, edges=True)


def garden_path():
    return way("garden_path", "Garden path", T("Gartenweg", "Garden path", "Sendero de jardín", "Vialetto", "Allée de jardin"),
               T("Gartenweg auf seiner Achse mit runden Enden: ziehen Sie die Enden, die Breite steht in den Shape-Daten; Wege laufen ineinander.",
                 "Garden path on its axis with round ends: drag its ends, the width is in the shape data; paths run into each other.",
                 "Sendero de jardín sobre su eje con extremos redondos: arrastre los extremos, la anchura está en los datos de forma.",
                 "Vialetto sul suo asse con estremità arrotondate: trascinarne le estremità, la larghezza è nei dati della forma.",
                 "Allée de jardin sur son axe aux extrémités arrondies : faites glisser ses extrémités, la largeur est dans les données de forme."),
               words("Weg, Gartenweg, Fußweg, Kiesweg, Pfad", "path, garden path, footpath, gravel path, walkway",
                     "sendero, camino, paseo", "vialetto, sentiero, camminamento", "allée, chemin, sentier"),
               "Gartenweg (ergänzt; Visio hat keinen): Streifen der Wege (KIND_WAY), 1,20 m breit, runde Enden, getönt ohne Umriss\n"
               "(ockerfarben wie Kies): Wege, die Ende an Ende oder schräg aufeinander treffen, laufen ineinander.",
               1200, WOOD, round_ends=True)

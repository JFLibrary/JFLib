# sym_evidence2.py -- (JD45) SH-167 Beweismittel (Visio: Beweis), second part: more weapons and tools, cartridge
# case and bullet holes, women's and single footprints, a small blood pool and a blood trail, a body lying on its
# side and body parts to put together, the north arrow and the reference point.
#
# Same style as the first part (sym_evidence.py, the probe sheet): things in real size (obj, master pages 1:50),
# own plain silhouettes without weapon details: one surface per part (barrel, stock, cylinder ...) side by side
# with a joint of a few millimetres, the trigger guard as a hole; bodies and body parts only as an outline line
# like body_outline.  The north arrow and the reference point are plan symbols in paper size (paper: lines from
# the design, marks filled in the line colour).
#
# The figures are drawn in real millimetres (x to the right, y up) and fitted into their box by `thing`: the
# box is the extent of the drawing, every point a fraction of it, so the master stretches.

import math

from common import (kw, more, obj, paper, symbol_text_below, props, prop, q, P, E, path, arc_pts, W, H, ellipse, LANGS)
from sym_evidence import sole

# 5-8 keywords per language: the master's own words and these two
EV_SHORT = kw("Tatort, Beweismittel", "crime scene, evidence", "escena del crimen, pruebas", "scena del crimine, prove", "scène de crime, preuves")
BODY_KW = kw("Körperumriss, Leiche, Opfer", "body outline, body, victim", "silueta, cuerpo, víctima", "sagoma, corpo, vittima",
             "silhouette, corps, victime")


# ------------------------------------------------------------------------------- drawing in millimetres

def poly(pts, holes=(), com=None):
    """a filled surface (points in mm) with holes"""
    return ("p", pts, holes, com)


def oval(cx, cy, rx, ry, com=None):
    """a filled ellipse (mm)"""
    return ("e", cx, cy, rx, ry, com)


def line(pts, com=None, closed=False):
    """an outline (mm), closed or open"""
    return ("l", pts + ([pts[0]] if closed else []), com)


def line_oval(cx, cy, rx, ry, com=None):
    return ("o", cx, cy, rx, ry, com)


def extent(items):
    xs, ys = [], []
    for it in items:
        if it[0] in ("p", "l"):
            xs += [x for x, _ in it[1]]
            ys += [y for _, y in it[1]]
        else:
            _, cx, cy, rx, ry, _ = it
            xs += [cx - rx, cx + rx]
            ys += [cy - ry, cy + ry]
    return min(xs), min(ys), max(xs), max(ys)


def size_text(w, h):
    """the size for the comment: millimetres below 10 cm, else centimetres (German decimal comma)"""
    if max(w, h) < 100:
        return f"{round(w):d} x {round(h):d} mm"

    def cm(v):
        s = f"{v / 10:.1f}".rstrip("0").rstrip(".")
        return s.replace(".", ",")
    return f"{cm(w)} x {cm(h)} cm"


def thing(file, name_u, names, what, keywords, comment, items):
    """a thing in real size from items drawn in mm: the box is their extent (rounded to whole mm); the comment's
    {size} becomes the size"""
    x0, y0, x1, y1 = extent(items)
    w, h = x1 - x0, y1 - y0
    fx = lambda x: (x - x0) / w  # noqa: E731
    fy = lambda y: (y - y0) / h  # noqa: E731
    fr = lambda pts: [(fx(x), fy(y)) for x, y in pts]  # noqa: E731
    filled, lines = [], []
    for it in items:
        if it[0] == "p":
            filled.append((P(fr(it[1]), [fr(hl) for hl in it[2]]), it[3]))
        elif it[0] == "e":
            _, cx, cy, rx, ry, com = it
            filled.append((E(fx(cx), fy(cy), rx / w, ry / h), com))
        elif it[0] == "l":
            lines.append((path(fr(it[1])), it[2]))
        else:
            _, cx, cy, rx, ry, com = it
            lines.append((E(fx(cx), fy(cy), rx / w, ry / h), com))
    W_, H_ = round(w), round(h)
    return obj(file, name_u, names, what, keywords, comment.replace("{size}", size_text(W_, H_)), W_, H_, filled=filled, lines=lines)


def boxp(x0, y0, x1, y1, c=0.0):
    """a rectangle (mm), corners cut by c"""
    if not c:
        return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
    return [(x0 + c, y0), (x1 - c, y0), (x1, y0 + c), (x1, y1 - c), (x1 - c, y1), (x0 + c, y1), (x0, y1 - c), (x0, y0 + c)]


def arc(cx, cy, rx, ry, a0, a1, k=12):
    return arc_pts(cx, cy, rx, ry, a0, a1, k)


def turned(pts, deg, origin):
    """points turned by deg about (0, 0) and moved to origin"""
    a = math.radians(deg)
    c, s = math.cos(a), math.sin(a)
    return [(origin[0] + x * c - y * s, origin[1] + x * s + y * c) for x, y in pts]


def thick(centre, halves):
    """a bar along a centre line (mm) with a half width per point: the left side forward, the right side back"""
    left, right = [], []
    for i, (x, y) in enumerate(centre):
        if i == 0:
            dx, dy = centre[1][0] - x, centre[1][1] - y
        elif i == len(centre) - 1:
            dx, dy = x - centre[i - 1][0], y - centre[i - 1][1]
        else:
            ax, ay = x - centre[i - 1][0], y - centre[i - 1][1]
            bx, by = centre[i + 1][0] - x, centre[i + 1][1] - y
            la, lb = math.hypot(ax, ay), math.hypot(bx, by)
            dx, dy = ax / la + bx / lb, ay / la + by / lb
        ln = math.hypot(dx, dy)
        nx, ny = -dy / ln, dx / ln
        hw = halves[i]
        left.append((x + nx * hw, y + ny * hw))
        right.append((x - nx * hw, y - ny * hw))
    return left + right[::-1]


def ev(de, en, es, it, fr):
    """keywords of a piece of evidence (its own words and the crime scene words)"""
    return more(kw(de, en, es, it, fr), EV_SHORT)


# ------------------------------------------------------------------------------- firearms

def rifle():
    stock = [(0, 10), (280, 82), (345, 90), (350, 58), (432, 58), (438, 96), (800, 96), (830, 108), (830, 128), (310, 128), (250, 140),
             (0, 150)]
    return thing("rifle", "Rifle", kw("Gewehr", "Rifle", "Fusil", "Fucile", "Fusil"),
                 kw("Gewehr von der Seite (Umriss)", "Rifle from the side (outline)", "Fusil de lado (silueta)", "Fucile di lato (sagoma)",
                    "Fusil de profil (silhouette)"),
                 ev("Gewehr, Büchse, Langwaffe, Schusswaffe, Waffe", "rifle, long gun, firearm, gun, weapon", "fusil, rifle, arma larga, arma de fuego",
                    "fucile, carabina, arma lunga, arma da fuoco", "fusil, carabine, arme d'épaule, arme à feu"),
                 "Gewehr (SH-167): {size}, von der Seite, Mündung rechts: Schaft mit Abzugsbügel (Loch), Verschlussgehäuse darüber,\n"
                 "Lauf und Kastenmagazin, jedes eine Fläche mit Fuge.",
                 [poly(stock, [boxp(366, 66, 420, 84)], "Schaft mit Abzugsbügel"),
                  poly(boxp(316, 134, 560, 166), com="Verschlussgehäuse"),
                  poly(boxp(566, 138, 1100, 156), com="Lauf"),
                  poly([(448, 48), (506, 48), (510, 90), (448, 90)], com="Magazin")])


def shotgun_parts(stock, dx, barrel_end, fore):
    """a double barrelled shotgun (barrels one above the other) from the side: stock, action with the trigger
    guard (a hole), two barrels and the fore-end; dx moves the action, fore = (x0, x1) of the fore-end"""
    action = [(328, 70), (345, 70), (350, 40), (418, 40), (424, 70), (440, 70), (440, 152), (328, 152)]
    guard = boxp(362, 47, 410, 63)
    mv = lambda pts: [(x + dx, y) for x, y in pts]  # noqa: E731
    return [poly(stock, com="Schaft"),
            poly(mv(action), [mv(guard)], "Basküle mit Abzugsbügel"),
            poly(boxp(446 + dx, 129, barrel_end, 152), com="oberer Lauf"),
            poly(boxp(446 + dx, 103, barrel_end, 125), com="unterer Lauf"),
            poly([(fore[0], 72), (fore[1] - 10, 72), (fore[1], 85), (fore[1], 98), (fore[0], 98)], com="Vorderschaft")]


def shotgun():
    stock = [(0, 8), (230, 70), (322, 92), (322, 146), (230, 140), (0, 128)]
    return thing("shotgun", "Shotgun", kw("Schrotflinte", "Shotgun", "Escopeta", "Fucile da caccia", "Fusil de chasse"),
                 kw("Doppelläufige Schrotflinte von der Seite (Umriss)", "Double barrelled shotgun from the side (outline)",
                    "Escopeta de dos cañones de lado (silueta)", "Doppietta di lato (sagoma)", "Fusil de chasse à deux canons de profil (silhouette)"),
                 ev("Schrotflinte, Flinte, Doppelflinte, Langwaffe, Schusswaffe", "shotgun, double barrel, long gun, firearm",
                    "escopeta, arma larga, arma de fuego", "fucile da caccia, doppietta, arma lunga, arma da fuoco",
                    "fusil de chasse, fusil superposé, arme d'épaule, arme à feu"),
                 "Schrotflinte (SH-167): {size}, von der Seite, Mündung rechts: Schaft, Basküle mit Abzugsbügel (Loch), zwei Läufe\n"
                 "übereinander und Vorderschaft, jedes eine Fläche mit Fuge.  Deutung: die Bockdoppelflinte, damit sie sich vom\n"
                 "Gewehr (ein Lauf, Magazin) unterscheidet.",
                 shotgun_parts(stock, 0, 1120, (520, 800)))


def sawed_off():
    stock = [(152, 60), (230, 80), (322, 92), (322, 146), (230, 140), (152, 136)]
    return thing("sawed_off_shotgun", "Sawed-off shotgun", kw("Abgesägte Schrotflinte", "Sawed-off shotgun", "Escopeta recortada",
                                                              "Fucile a canne mozze", "Fusil à canon scié"),
                 kw("Schrotflinte mit gekürzten Läufen und abgesägtem Schaft (Umriss)", "Shotgun with cut down barrels and stock (outline)",
                    "Escopeta con cañones y culata recortados (silueta)", "Fucile con canne e calcio mozzati (sagoma)",
                    "Fusil aux canons et à la crosse sciés (silhouette)"),
                 ev("abgesägte Schrotflinte, Flinte, gekürzt, Schusswaffe", "sawed-off shotgun, sawn-off shotgun, shotgun, firearm",
                    "escopeta recortada, escopeta, arma de fuego", "fucile a canne mozze, lupara, arma da fuoco",
                    "fusil à canon scié, fusil, arme à feu"),
                 "Abgesägte Schrotflinte (SH-167): {size}, wie die Schrotflinte, die Läufe kurz hinter dem Vorderschaft und der Schaft\n"
                 "hinter dem Griff gerade abgeschnitten.",
                 shotgun_parts(stock, 0, 640, (500, 620)))


def revolver():
    frame = [(66, 138), (154, 138), (154, 84), (126, 84), (122, 52), (80, 52), (76, 64), (68, 30), (64, 0), (24, 0), (28, 40), (42, 92),
             (58, 128)]
    return thing("revolver", "Revolver", kw("Revolver", "Revolver", "Revólver", "Revolver", "Revolver"),
                 kw("Revolver von der Seite (Umriss)", "Revolver from the side (outline)", "Revólver de lado (silueta)", "Revolver di lato (sagoma)",
                    "Revolver de profil (silhouette)"),
                 ev("Revolver, Trommelrevolver, Faustfeuerwaffe, Schusswaffe", "revolver, handgun, six-shooter, firearm", "revólver, arma corta, arma de fuego",
                    "revolver, pistola a tamburo, arma corta", "revolver, arme de poing, arme à feu"),
                 "Revolver (SH-167): {size}, von der Seite, Mündung rechts: Rahmen mit Griff, Abzugsbügel (Loch) und dem Fenster der\n"
                 "Trommel (Loch), darin die Trommel, vorn der Lauf mit Korn; jedes eine Fläche mit Fuge.",
                 [poly(frame, [boxp(98, 90, 150, 134), boxp(86, 58, 116, 76)], "Rahmen mit Griff, Trommelfenster und Abzugsbügel"),
                  poly(boxp(102, 94, 146, 130, 3), com="Trommel (im Fenster des Rahmens)"),
                  poly([(158, 104), (250, 104), (250, 126), (246, 126), (246, 132), (238, 132), (238, 126), (158, 126)], com="Lauf mit Korn")])


def magazine():
    return thing("magazine", "Magazine", kw("Magazin", "Magazine", "Cargador", "Caricatore", "Chargeur"),
                 kw("Pistolenmagazin von der Seite mit der obersten Patrone", "Pistol magazine from the side with the top round",
                    "Cargador de pistola de lado con el cartucho superior", "Caricatore di pistola di lato con la cartuccia superiore",
                    "Chargeur de pistolet de profil avec la cartouche du dessus"),
                 ev("Magazin, Pistolenmagazin, Pistolenclip, Munition", "magazine, pistol magazine, clip, ammunition", "cargador, peine, munición",
                    "caricatore, munizioni, pistola", "chargeur, munitions, pistolet"),
                 "Magazin (SH-167; Visio: Pistolenclip): {size}, von der Seite: Bodenplatte, schräger Körper und die oberste\n"
                 "Patrone, jedes eine Fläche mit Fuge.",
                 [poly(boxp(2, 0, 44, 5), com="Bodenplatte"),
                  poly([(6, 10), (40, 10), (56, 118), (22, 118)], com="Körper"),
                  poly([(24, 123), (48, 123), (56, 128), (48, 133), (24, 133)], com="oberste Patrone")])


def cartridge_case():
    return thing("cartridge_case", "Cartridge case", kw("Patronenhülse", "Cartridge case", "Casquillo", "Bossolo", "Douille"),
                 kw("Leere Patronenhülse von der Seite (Mündung oben)", "Empty cartridge case from the side (mouth up)",
                    "Casquillo vacío de lado (boca arriba)", "Bossolo vuoto di lato (bocca in alto)", "Douille vide de profil (embouchure en haut)"),
                 ev("Patronenhülse, Hülse, Munition, Schuss", "cartridge case, shell casing, casing, ammunition", "casquillo, vaina, munición",
                    "bossolo, munizione, cartuccia", "douille, munition, cartouche"),
                 "Patronenhülse (SH-167): {size} (Pistole 9 mm), von der Seite: Rand, Rille und Körper als eine Fläche.",
                 [poly([(0, 0), (10, 0), (10, 1.4), (9.3, 1.4), (9.3, 2.6), (9.8, 3.2), (9.6, 20), (0.4, 20), (0.2, 3.2), (0.7, 2.6), (0.7, 1.4),
                        (0, 1.4)], com="Hülse")])


def bullet_entry():
    return thing("bullet_hole_entry", "Bullet hole entry", kw("Einschussloch", "Bullet hole entry", "Orificio de entrada", "Foro d'entrata",
                                                              "Orifice d'entrée"),
                 kw("Einschussloch: rundes Loch mit Abstreifring", "Bullet entry hole: a round hole with its ring",
                    "Orificio de entrada de bala: agujero redondo con su anillo", "Foro d'entrata del proiettile: foro rotondo con l'anello",
                    "Orifice d'entrée de balle : trou rond avec son anneau"),
                 ev("Einschuss, Einschussloch, Schuss, Loch", "bullet hole, entry hole, entry, shot", "orificio de entrada, disparo, agujero",
                    "foro d'entrata, sparo, foro", "orifice d'entrée, impact, tir, trou"),
                 "Einschussloch (SH-167): {size}, runder Ring (Abstreifring) um das Loch, zwei Kreise.",
                 [oval(6, 6, 6, 6, "Ring"), oval(6, 6, 3, 3, "Loch")])


def bullet_exit():
    radii = (10, 8.9, 9.5, 8.4, 9.9, 9.0, 9.3, 8.2, 10, 8.8, 9.6, 8.5, 9.8, 9.1, 9.0, 8.3, 9.7, 8.7, 9.4, 8.2, 9.9, 8.9, 9.2, 8.6)
    jitter = (0, 2, -2, 3, 0, -2, 2, 0, -2, 2, 1, -3, 0, 2, -2, 2, 0, -2, 1, 3, -1, 0, 2, -2)
    star = [(10 + r * math.cos(math.radians(90 + i * 15 + j)), 10 + r * math.sin(math.radians(90 + i * 15 + j)))
            for i, (r, j) in enumerate(zip(radii, jitter))]
    hole = [(10 + r * math.cos(math.radians(a)), 10 + r * math.sin(math.radians(a)))
            for a, r in ((90, 4.6), (130, 3.8), (175, 4.8), (215, 3.9), (260, 4.4), (300, 3.6), (340, 4.7), (20, 3.9), (55, 4.2))]
    return thing("bullet_hole_exit", "Bullet hole exit", kw("Austrittsloch", "Bullet hole exit", "Orificio de salida", "Foro d'uscita",
                                                            "Orifice de sortie"),
                 kw("Ausschussloch: größeres Loch mit ausgefranstem Rand", "Bullet exit hole: a larger hole with a torn edge",
                    "Orificio de salida de bala: agujero mayor de borde desgarrado", "Foro d'uscita del proiettile: foro più grande dal bordo lacerato",
                    "Orifice de sortie de balle : trou plus grand au bord déchiré"),
                 ev("Ausschuss, Austrittsloch, Ausschussloch, Schuss, Loch", "bullet hole, exit hole, exit, shot", "orificio de salida, disparo, agujero",
                    "foro d'uscita, sparo, foro", "orifice de sortie, tir, trou"),
                 "Austrittsloch (SH-167): {size}, ausgefranster Rand (unregelmäßig gezackt) um ein unregelmäßiges Loch, größer als\n"
                 "das Einschussloch.",
                 [poly(star, [hole], "ausgefranster Rand mit Loch")])


# ------------------------------------------------------------------------------- tools and edged weapons

def screwdriver():
    return thing("screwdriver", "Screwdriver", kw("Schraubendreher", "Screwdriver", "Destornillador", "Cacciavite", "Tournevis"),
                 kw("Schraubendreher (Griff und Klinge)", "Screwdriver (handle and blade)", "Destornillador (mango y hoja)", "Cacciavite (manico e lama)",
                    "Tournevis (manche et lame)"),
                 ev("Schraubendreher, Schraubenzieher, Werkzeug, Einbruch", "screwdriver, tool, burglary tool, break-in", "destornillador, herramienta, robo",
                    "cacciavite, attrezzo, scasso", "tournevis, outil, effraction"),
                 "Schraubendreher (SH-167): {size}, Griff mit Kragen und flache Klinge, nebeneinander mit Fuge.",
                 [poly([(0, 6), (6, 0), (84, 0), (84, 32), (6, 32), (0, 26)], com="Griff"),
                  poly([(90, 4), (102, 8), (102, 24), (90, 28)], com="Kragen"),
                  poly([(108, 12.5), (232, 12.5), (240, 11), (250, 12), (250, 20), (240, 21), (232, 19.5), (108, 19.5)], com="Klinge")])


def claw_hammer():
    head = [(288, 0), (338, 0), (338, 45), (328, 55), (328, 100), (318, 122), (295, 136), (258, 140), (222, 124), (226, 114), (260, 118),
            (282, 106), (290, 95), (290, 55), (285, 45)]
    return thing("claw_hammer", "Claw hammer", kw("Klauenhammer", "Claw hammer", "Martillo de carpintero", "Martello da carpentiere",
                                                  "Marteau arrache-clou"),
                 kw("Klauenhammer von der Seite (Stiel und Kopf)", "Claw hammer from the side (handle and head)", "Martillo de carpintero de lado",
                    "Martello da carpentiere di lato", "Marteau arrache-clou de profil"),
                 ev("Hammer, Klauenhammer, Schlagwerkzeug, Werkzeug", "hammer, claw hammer, tool, blunt weapon", "martillo, herramienta, arma",
                    "martello, attrezzo, arma", "marteau, outil, arme"),
                 "Klauenhammer (SH-167): {size}, Stiel waagrecht, Kopf rechts quer: Bahn unten, Klaue oben zum Stiel gebogen;\n"
                 "zwei Flächen mit Fuge.",
                 [poly([(0, 52), (282, 58), (282, 84), (0, 88)], com="Stiel"), poly(head, com="Kopf mit Bahn und Klaue")])


def crowbar():
    centre = [(0, 22), (40, 22), (300, 22), (520, 22)] + arc(520, 62, 40, 40, -90, 90, 10)[1:] + [(470, 102)]
    halves = [5, 11, 11, 11] + [11] * 10 + [6]
    return thing("crowbar", "Crowbar", kw("Brechstange", "Crowbar", "Palanca", "Piede di porco", "Pied-de-biche"),
                 kw("Brechstange mit Meißelende und Kuhfuß (Umriss)", "Crowbar with a chisel end and a hooked claw (outline)",
                    "Palanca con punta plana y uña curva", "Piede di porco con punta piatta e unghia curva", "Pied-de-biche avec bout plat et griffe"),
                 ev("Brechstange, Brecheisen, Kuhfuß, Einbruch, Werkzeug", "crowbar, pry bar, wrecking bar, break-in, tool", "palanca, pata de cabra, robo",
                    "piede di porco, palanchino, scasso", "pied-de-biche, pince-monseigneur, effraction"),
                 "Brechstange (SH-167): {size}, Stange mit flachem Ende links und dem Kuhfuß rechts im Bogen zurück, eine Fläche.",
                 [poly(thick(centre, halves), com="Stange")])


def baseball_bat():
    top = [(0, 24), (12, 24), (18, 13), (290, 14), (560, 30), (806, 34)]
    cap = arc(806, 0, 34, 34, 90, -90, 10)[1:-1]
    pts = top + cap + [(x, -y) for x, y in reversed(top)]
    return thing("baseball_bat", "Baseball bat", kw("Baseballschläger", "Baseball bat", "Bate de béisbol", "Mazza da baseball", "Batte de baseball"),
                 kw("Baseballschläger (Umriss)", "Baseball bat (outline)", "Bate de béisbol (silueta)", "Mazza da baseball (sagoma)",
                    "Batte de baseball (silhouette)"),
                 ev("Baseballschläger, Schläger, Schlagwaffe, Waffe", "baseball bat, bat, club, blunt weapon", "bate, bate de béisbol, arma",
                    "mazza, mazza da baseball, arma", "batte, batte de baseball, arme"),
                 "Baseballschläger (SH-167): {size}, Knauf links, dünner Griff, dicker Schlag mit rundem Ende rechts, eine Fläche.",
                 [poly(pts, com="Schläger")])


def ice_pick():
    return thing("ice_pick", "Ice pick", kw("Eispickel", "Ice pick", "Picahielo", "Rompighiaccio", "Pic à glace"),
                 kw("Eispickel (Eisdorn): Griff mit langem Dorn", "Ice pick: a handle with a long spike", "Picahielo: mango con una púa larga",
                    "Rompighiaccio: manico con una lunga punta", "Pic à glace : manche avec une longue pointe"),
                 ev("Eispickel, Eisdorn, Eispfriem, Stichwaffe, Dorn", "ice pick, spike, awl, stabbing weapon", "picahielo, punzón, púa",
                    "rompighiaccio, punteruolo, arma", "pic à glace, poinçon, pointe"),
                 "Eispickel (SH-167): {size}, ovaler Griff, Zwinge und langer spitzer Dorn, nebeneinander mit Fuge.  Deutung:\n"
                 "Visios „Ice pick“, der Eisdorn zum Zerkleinern von Eis (kein Bergsteigerpickel); der Name bleibt Eispickel.",
                 [oval(52, 16, 52, 16, "Griff"), poly(boxp(108, 10, 118, 22), com="Zwinge"), poly([(124, 12.5), (230, 16), (124, 19.5)], com="Dorn")])


def nunchaku():
    stick = boxp(0, -16, 300, 16, 4)
    a = math.radians(15)
    start = (300, 16)
    links = []
    for k in range(3):
        d0 = 6 + k * 25
        links.append(poly(turned(boxp(d0, -4.5, d0 + 20, 4.5), 15, start), com="Kette (drei Glieder)" if k == 0 else None))
    end = (start[0] + 82 * math.cos(a), start[1] + 82 * math.sin(a))
    return thing("nunchaku", "Nunchaku", kw("Würgehölzer (Nunchaku)", "Nunchaku", "Nunchaku", "Nunchaku", "Nunchaku"),
                 kw("Würgehölzer (Nunchaku): zwei Hölzer, mit einer kurzen Kette verbunden", "Nunchaku: two sticks joined by a short chain",
                    "Nunchaku: dos palos unidos por una cadena corta", "Nunchaku: due bastoni uniti da una catena corta",
                    "Nunchaku : deux bâtons reliés par une courte chaîne"),
                 ev("Würgehölzer, Nunchaku, Schlagholz, Schlagwaffe", "nunchaku, nunchucks, flail, weapon", "nunchaku, arma, artes marciales",
                    "nunchaku, arma, arti marziali", "nunchaku, fléau, arme"),
                 "Würgehölzer (SH-167; Nunchaku): {size}, zwei Hölzer (30 cm) im Winkel, dazwischen drei Kettenglieder, jedes eine\n"
                 "Fläche mit Fuge.",
                 [poly([(x, y + 16) for x, y in stick], com="linkes Holz")] + links +
                 [poly(turned(stick, 30, end), com="rechtes Holz")])


def axe():
    edge = arc(630, 298.4, 298.4, 298.4, -74.8, -105.2, 6)
    head = [(600, 215), (665, 215), (665, 150), (660, 100)] + edge + [(600, 100)]
    return thing("axe", "Axe", kw("Axt", "Axe", "Hacha", "Ascia", "Hache"),
                 kw("Axt von der Seite (Stiel und Kopf)", "Axe from the side (handle and head)", "Hacha de lado (mango y cabeza)",
                    "Ascia di lato (manico e testa)", "Hache de profil (manche et fer)"),
                 ev("Axt, Beil, Hiebwaffe, Werkzeug", "axe, ax, hatchet, weapon", "hacha, herramienta, arma", "ascia, scure, arma", "hache, cognée, arme"),
                 "Axt (SH-167): {size}, Stiel waagrecht, Kopf rechts quer: Nacken oben, Blatt nach unten mit gebogener Schneide;\n"
                 "zwei Flächen mit Fuge.",
                 [poly([(0, 125), (40, 128), (590, 135), (590, 165), (40, 170), (0, 172)], com="Stiel"), poly(head, com="Kopf")])


def chain():
    items = []
    x = 0
    for k in range(6):
        items.append(poly(boxp(x, 0, x + 64, 40, 10), [boxp(x + 12, 13, x + 52, 27, 5)], "Glieder flach (mit Loch)" if k == 0 else None))
        x += 64 + 5
        if k < 5:
            items.append(poly(boxp(x, 14, x + 34, 26), com="Glieder hochkant" if k == 0 else None))
            x += 34 + 5
    return thing("chain", "Chain", kw("Kette", "Chain", "Cadena", "Catena", "Chaîne"),
                 kw("Stück einer Gliederkette", "Piece of a link chain", "Trozo de cadena", "Pezzo di catena", "Morceau de chaîne"),
                 ev("Kette, Gliederkette, Schlagwaffe", "chain, link chain, weapon", "cadena, eslabones, arma", "catena, maglie, arma", "chaîne, maillons, arme"),
                 "Kette (SH-167): {size}, sechs flache Glieder mit Loch und fünf hochkant stehende dazwischen, jedes eine Fläche\n"
                 "mit Fuge.",
                 items)


def long_knife():
    return thing("long_knife", "Long knife", kw("Langes Messer", "Long knife", "Cuchillo largo", "Coltello lungo", "Couteau long"),
                 kw("Langes Messer mit schmaler Klinge (Griff und Klinge)", "Long knife with a narrow blade (handle and blade)",
                    "Cuchillo largo de hoja estrecha", "Coltello lungo a lama stretta", "Couteau long à lame étroite"),
                 ev("Messer, langes Messer, Fleischmesser, Klinge, Stichwaffe", "knife, long knife, carving knife, blade, edged weapon",
                    "cuchillo, cuchillo largo, hoja, arma blanca", "coltello, coltello lungo, lama, arma bianca", "couteau, couteau long, lame, arme blanche"),
                 "Langes Messer (SH-167): {size}, Griff und schmale Klinge nebeneinander mit Fuge, die Spitze oben rechts.",
                 [poly(boxp(0, 4, 120, 22, 3), com="Griff"), poly([(126, 1), (262, 1), (300, 8), (325, 26), (126, 26)], com="Klinge")])


def short_knife():
    return thing("short_knife", "Short knife", kw("Kurzes Messer", "Short knife", "Cuchillo corto", "Coltello corto", "Couteau court"),
                 kw("Kurzes Messer (Griff und Klinge)", "Short knife (handle and blade)", "Cuchillo corto (mango y hoja)",
                    "Coltello corto (manico e lama)", "Couteau court (manche et lame)"),
                 ev("Messer, kurzes Messer, Taschenmesser, Klinge, Stichwaffe", "knife, short knife, pocket knife, blade, edged weapon",
                    "cuchillo, navaja, hoja, arma blanca", "coltello, coltellino, lama, arma bianca", "couteau, couteau court, canif, lame"),
                 "Kurzes Messer (SH-167): {size}, Griff und kurze Klinge nebeneinander mit Fuge, die Spitze oben rechts.",
                 [poly(boxp(0, 2, 92, 16, 2), com="Griff"), poly([(97, 0), (138, 0), (165, 18), (97, 18)], com="Klinge")])


def cleaver():
    hole = arc(278, 82, 7, 7, 0, 360, 12)[:-1]
    return thing("cleaver", "Cleaver", kw("Hackbeil", "Cleaver", "Cuchilla de carnicero", "Mannaia", "Couperet"),
                 kw("Hackbeil mit breitem Blatt (Griff und Blatt)", "Cleaver with a broad blade (handle and blade)", "Cuchilla de carnicero de hoja ancha",
                    "Mannaia a lama larga", "Couperet à lame large"),
                 ev("Hackbeil, Fleischerbeil, Hackmesser, Klinge", "cleaver, meat cleaver, chopper, blade", "cuchilla, macheta, hoja",
                    "mannaia, coltellaccio, lama", "couperet, hachoir, lame"),
                 "Hackbeil (SH-167): {size}, Griff oben am rechteckigen Blatt, im Blatt das Aufhängeloch; zwei Flächen mit Fuge.",
                 [poly(boxp(0, 68, 118, 92, 4), com="Griff"), poly([(124, 0), (300, 0), (300, 100), (124, 100)], [hole], "Blatt mit Loch")])


# ------------------------------------------------------------------------------- traces

def lady_sole(x0, y0, x1, y1, left):
    """a woman's shoe print in the box (toe up): narrow pointed forefoot and a small heel with a wide gap"""
    w, h = x1 - x0, y1 - y0

    def pt(u, v):
        u = u if left else 1 - u
        return (x0 + u * w, y0 + v * h)
    fore = [pt(0.2, 0.42), pt(0.78, 0.42), pt(0.92, 0.52), pt(1.0, 0.68), pt(0.92, 0.86), pt(0.74, 0.97), pt(0.54, 1.0), pt(0.34, 0.95),
            pt(0.14, 0.82), pt(0.02, 0.64), pt(0.06, 0.5)]
    heel = [pt(0.36, 0.0), pt(0.64, 0.0), pt(0.7, 0.05), pt(0.7, 0.17), pt(0.3, 0.17), pt(0.3, 0.05)]
    return [poly(fore), poly(heel)]


FOOT_KW = kw("Schuhspur, Fußspur, Abdruck", "footprint, shoe print, track", "huella, pisada, rastro", "impronta, orma, traccia",
             "empreinte, trace de pas")
WOMAN_KW = kw("Frau, Damenschuh", "woman, women's shoe", "mujer, tacón", "donna, tacco", "femme, talon")
MAN_KW = kw("Mann, Herrenschuh", "man, men's shoe", "hombre", "uomo", "homme")


def women_footprints():
    items = lady_sole(0, 0, 90, 250, True) + lady_sole(190, 80, 280, 330, False)
    items[0] = poly(items[0][1], com="linker Schuh: Sohle und Absatz")
    items[2] = poly(items[2][1], com="rechter Schuh, einen halben Schritt voraus")
    return thing("female_footprints", "Female footprints", kw("Schuhspuren Frau", "Female footprints", "Huellas de mujer", "Impronte da donna",
                                                              "Empreintes de femme"),
                 kw("Schuhspuren einer Frau, ein Paar (Spitze oben)", "Footprints of a woman's shoes, a pair (toe up)",
                    "Huellas de zapatos de mujer, un par", "Impronte di scarpe da donna, un paio", "Empreintes de chaussures de femme, une paire"),
                 more(more(FOOT_KW, WOMAN_KW), EV_SHORT),
                 "Schuhspuren Frau (SH-167): {size}, zwei schmale spitze Sohlen mit kleinem Absatz und weiter Lücke, die rechte einen\n"
                 "halben Schritt voraus.",
                 items)


def single_print(file, name_u, names, what, man, left):
    side = kw("links", "left", "izquierda", "sinistra", "gauche") if left else kw("rechts", "right", "derecha", "destra", "droite")
    keywords = more(more(FOOT_KW, MAN_KW if man else WOMAN_KW), more(side, EV_SHORT))
    if man:
        # one sole of the pair of sym_evidence (11 x 29 cm there), the same figure filling the box
        (fore, _), (heel, _) = sole(0.0, 0.0, 1.0, 1.0, left)
        return obj(file, name_u, names, what, keywords,
                   f"{names['de']} (SH-167): 11 x 29 cm, eine Sohle aus Ballen und Absatz wie die Schuhspuren Mann, Spitze oben.", 110, 290,
                   filled=[(fore, "Ballen"), (heel, "Absatz")])
    pieces = lady_sole(0, 0, 90, 250, left)
    return thing(file, name_u, names, what, keywords,
                 f"{names['de']} (SH-167): {{size}}, eine schmale spitze Sohle mit kleinem Absatz wie die Schuhspuren Frau, Spitze oben.",
                 [poly(pieces[0][1], com="Sohle"), poly(pieces[1][1], com="Absatz")])


def female_left():
    return single_print("female_footprint_left", "Female footprint left",
                        kw("Schuhspur Frau links", "Female footprint left", "Huella de mujer izquierda", "Impronta da donna sinistra",
                           "Empreinte de femme gauche"),
                        kw("Abdruck eines linken Damenschuhs (Spitze oben)", "Print of a woman's left shoe (toe up)", "Huella de un zapato izquierdo de mujer",
                           "Impronta di una scarpa sinistra da donna", "Empreinte d'une chaussure gauche de femme"), False, True)


def female_right():
    return single_print("female_footprint_right", "Female footprint right",
                        kw("Schuhspur Frau rechts", "Female footprint right", "Huella de mujer derecha", "Impronta da donna destra",
                           "Empreinte de femme droite"),
                        kw("Abdruck eines rechten Damenschuhs (Spitze oben)", "Print of a woman's right shoe (toe up)", "Huella de un zapato derecho de mujer",
                           "Impronta di una scarpa destra da donna", "Empreinte d'une chaussure droite de femme"), False, False)


def male_left():
    return single_print("male_footprint_left", "Male footprint left",
                        kw("Schuhspur Mann links", "Male footprint left", "Huella de hombre izquierda", "Impronta da uomo sinistra",
                           "Empreinte d'homme gauche"),
                        kw("Abdruck eines linken Herrenschuhs (Spitze oben)", "Print of a man's left shoe (toe up)", "Huella de un zapato izquierdo de hombre",
                           "Impronta di una scarpa sinistra da uomo", "Empreinte d'une chaussure gauche d'homme"), True, True)


def male_right():
    return single_print("male_footprint_right", "Male footprint right",
                        kw("Schuhspur Mann rechts", "Male footprint right", "Huella de hombre derecha", "Impronta da uomo destra",
                           "Empreinte d'homme droite"),
                        kw("Abdruck eines rechten Herrenschuhs (Spitze oben)", "Print of a man's right shoe (toe up)", "Huella de un zapato derecho de hombre",
                           "Impronta di una scarpa destra da uomo", "Empreinte d'une chaussure droite d'homme"), True, False)


def blood_pool_small():
    pts = [(95, 0), (140, 8), (176, 30), (200, 62), (186, 98), (160, 126), (118, 140), (78, 132), (60, 112), (30, 104), (6, 80), (0, 48),
           (22, 18), (56, 4)]
    return thing("blood_pool_small", "Small blood pool", kw("Blutlache klein", "Small blood pool", "Charco de sangre pequeño",
                                                            "Pozza di sangue piccola", "Petite flaque de sang"),
                 kw("Kleine Blutlache (Fläche)", "Small blood pool (area)", "Charco de sangre pequeño (superficie)", "Pozza di sangue piccola (superficie)",
                    "Petite flaque de sang (surface)"),
                 ev("Blut, Blutlache, Blutfleck, Fleck, klein", "blood, blood pool, bloodstain, stain, small", "sangre, charco, mancha de sangre",
                    "sangue, pozza, macchia di sangue", "sang, flaque, tache de sang"),
                 "Blutlache klein (SH-167): {size}, unregelmäßige Fläche in der Füllung des Designs.",
                 [poly(pts, com="Lache")])


def blood_trail():
    items = []
    x = 14
    for k, (r, dy) in enumerate(((14, 0), (11, 5), (12, -4), (9, 3), (10, -5), (7, 2), (8, -2), (6, 4))):
        pts = arc(x, 20 + dy, r, r, 70, 290, 10) + [(x + 2.4 * r, 20 + dy)]
        items.append(poly(pts, com="Tropfen, die Spitze in Laufrichtung" if k == 0 else None))
        x += 2.4 * r + 52
    return thing("blood_trail", "Blood trail", kw("Blutspur", "Blood trail", "Rastro de sangre", "Scia di sangue", "Traînée de sang"),
                 kw("Blutspur: Tropfen in einer Reihe, die Spitzen zeigen die Laufrichtung", "Blood trail: drops in a row, the tips show the direction",
                    "Rastro de sangre: gotas en fila, las puntas indican la dirección", "Scia di sangue: gocce in fila, le punte indicano la direzione",
                    "Traînée de sang : gouttes en ligne, les pointes indiquent la direction"),
                 ev("Blut, Blutspur, Tropfen, Tropfspur, Blutstropfen", "blood, blood trail, drops, drip trail, blood drops", "sangre, gotas, rastro de sangre",
                    "sangue, gocce, scia di sangue", "sang, gouttes, traînée de sang"),
                 "Blutspur (SH-167): {size}, acht Tropfen in einer Reihe, abnehmend, jeder rund mit einer Spitze nach rechts\n"
                 "(Laufrichtung).",
                 items)


# ------------------------------------------------------------------------------- bodies

def body_side():
    pts = [(1495, 505), (1400, 595), (1150, 620), (950, 578), (800, 640), (690, 600), (610, 470), (500, 300), (330, 345), (150, 345), (80, 330),
           (30, 300), (55, 262), (200, 265), (380, 225), (570, 128), (640, 160), (770, 300), (900, 360), (1060, 345), (1180, 360), (1120, 170),
           (1150, 110), (1450, 95), (1540, 90), (1580, 120), (1540, 150), (1440, 160), (1215, 185), (1330, 380), (1495, 395)]
    return thing("body_outline_side", "Body outline side", kw("Körperumriss seitlich", "Body outline side", "Silueta del cuerpo de lado",
                                                              "Sagoma del corpo di lato", "Silhouette du corps de côté"),
                 kw("Umriss einer auf der Seite liegenden Person (Linie)", "Outline of a person lying on the side (line)",
                    "Silueta de una persona tendida de lado", "Sagoma di una persona distesa su un fianco", "Silhouette d'une personne couchée sur le côté"),
                 more(more(kw("seitlich, Seitenlage", "side, lying on the side", "de lado", "di lato, su un fianco", "de côté"), BODY_KW), EV_SHORT),
                 "Körperumriss seitlich (SH-167): {size}, Person auf der Seite liegend (Kopf rechts, Rücken oben, Beine angewinkelt,\n"
                 "die Arme vor der Brust), nur die Umrisslinie wie mit Kreide, der Kopf als Ellipse.",
                 [line(pts, "Umriss", closed=True), line_oval(1600, 450, 105, 120, "Kopf")])


def arm():
    pts = [(0, 125), (300, 110), (520, 100), (560, 108), (720, 100), (742, 75), (720, 45), (640, 40), (600, 34), (622, 6), (598, 0), (548, 30),
           (520, 45), (300, 35), (0, 15)]
    return thing("arm", "Arm", kw("Arm", "Arm", "Brazo", "Braccio", "Bras"),
                 kw("Umriss eines Arms (Linie), Schulter links, Hand rechts", "Outline of an arm (line), shoulder left, hand right",
                    "Silueta de un brazo (línea)", "Sagoma di un braccio (linea)", "Silhouette d'un bras (ligne)"),
                 more(more(kw("Arm, Körperteil", "arm, body part", "brazo, parte del cuerpo", "braccio, parte del corpo", "bras, partie du corps"),
                           BODY_KW), EV_SHORT),
                 "Arm (SH-167): {size}, Oberarm, Ellbogen, Unterarm und Hand mit Daumen als eine Umrisslinie; zum Zusammensetzen mit\n"
                 "Oberkörper, Kopf und Beinen.",
                 [line(pts, "Umriss", closed=True)])


def leg():
    pts = [(0, 190), (420, 150), (520, 150), (600, 160), (840, 125), (856, 170), (862, 228), (900, 245), (935, 222), (948, 120), (930, 50),
           (840, 55), (600, 40), (420, 45), (0, 0)]
    return thing("leg", "Leg", kw("Bein", "Leg", "Pierna", "Gamba", "Jambe"),
                 kw("Umriss eines Beins (Linie), Hüfte links, Fuß rechts", "Outline of a leg (line), hip left, foot right",
                    "Silueta de una pierna (línea)", "Sagoma di una gamba (linea)", "Silhouette d'une jambe (ligne)"),
                 more(more(kw("Bein, Körperteil", "leg, body part", "pierna, parte del cuerpo", "gamba, parte del corpo", "jambe, partie du corps"),
                           BODY_KW), EV_SHORT),
                 "Bein (SH-167): {size}, Oberschenkel, Knie, Unterschenkel und der nach oben gedrehte Fuß als eine Umrisslinie; zum\n"
                 "Zusammensetzen.",
                 [line(pts, "Umriss", closed=True)])


def torso():
    pts = [(0, 30), (280, 70), (420, 40), (560, 0), (606, 24), (622, 150), (690, 165), (690, 285), (622, 300), (606, 426), (560, 450), (420, 410),
           (280, 380), (0, 420)]
    return thing("torso", "Torso", kw("Oberkörper", "Torso", "Torso", "Busto", "Torse"),
                 kw("Umriss eines Oberkörpers (Linie), Hüfte links, Hals rechts", "Outline of a torso (line), hips left, neck right",
                    "Silueta de un torso (línea)", "Sagoma di un busto (linea)", "Silhouette d'un torse (ligne)"),
                 more(more(kw("Oberkörper, Rumpf, Körperteil", "torso, trunk, body part", "torso, tronco", "busto, tronco", "torse, tronc"),
                           BODY_KW), EV_SHORT),
                 "Oberkörper (SH-167): {size}, Rumpf von der Hüfte (links, gerade) über Taille und Schultern bis zum Hals (rechts) als\n"
                 "eine Umrisslinie; Arme, Beine und Kopf setzen an.",
                 [line(pts, "Umriss", closed=True)])


def head():
    cx, cy, rx, ry = 170, 80, 100, 80
    a0 = math.degrees(math.asin(48 / ry))
    p = lambda a: (cx + rx * math.cos(math.radians(a)), cy + ry * math.sin(math.radians(a)))  # noqa: E731
    pts = arc(cx, cy, rx, ry, 180 + a0, 262, 6)
    pts += [(cx - 12, cy - ry - 16), (cx + 14, cy - ry - 16)]
    pts += arc(cx, cy, rx, ry, 278, 442, 14)
    pts += [(cx + 14, cy + ry + 16), (cx - 12, cy + ry + 16)]
    pts += arc(cx, cy, rx, ry, 98, 180 - a0, 6)
    neck_x = 0
    pts += [(neck_x, cy + 48), (neck_x, cy - 48)]
    assert p(180 + a0)[0] > neck_x
    return thing("head", "Head", kw("Kopf", "Head", "Cabeza", "Testa", "Tête"),
                 kw("Umriss eines Kopfs mit Hals (Linie), von oben", "Outline of a head with the neck (line), from above",
                    "Silueta de una cabeza con el cuello", "Sagoma di una testa con il collo", "Silhouette d'une tête avec le cou"),
                 more(more(kw("Kopf, Körperteil", "head, body part", "cabeza, parte del cuerpo", "testa, parte del corpo", "tête, partie du corps"),
                           BODY_KW), EV_SHORT),
                 "Kopf (SH-167): {size}, Kopf von oben (Oval mit Ohren) und der Hals links als eine Umrisslinie; zum Zusammensetzen.",
                 [line(pts, "Umriss", closed=True)])


# ------------------------------------------------------------------------------- plan symbols in paper size

def compass():
    m = paper("compass", "Compass", kw("Kompass", "Compass", "Brújula", "Bussola", "Boussole"),
              kw("Nordpfeil: so drehen, dass er auf der Skizze nach Norden zeigt; in Papiergröße.",
                 "North arrow: turn it to point north on the sketch; in paper size.",
                 "Flecha del norte: girarla para que apunte al norte en el croquis; a tamaño de papel.",
                 "Freccia del nord: ruotarla verso il nord dello schizzo; in dimensione carta.",
                 "Flèche du nord : la tourner vers le nord du croquis ; en taille papier."),
              more(kw("Kompass, Nordpfeil, Norden, Himmelsrichtung, Orientierung", "compass, north arrow, north, orientation",
                      "brújula, flecha del norte, norte, orientación", "bussola, freccia del nord, nord, orientamento",
                      "boussole, flèche du nord, nord, orientation"), EV_SHORT),
              "Kompass (SH-167): Nordpfeil in Papiergröße (10 x 14 mm): Kreis, Pfeil nach oben, die linke Hälfte gefüllt, die\n"
              "rechte als Umriss; darüber „N“.", w=10, h=14, text=kw("N", "N", "N", "N", "N"),
              points=[("Width*0.5", "Height*0.3571")])
    m.cells(TxtPinX="Width*0.5", TxtPinY="Height", TxtWidth="Width", TxtHeight="Height*0.22", TxtLocPinX="TxtWidth*0.5",
            TxtLocPinY="TxtHeight", VerticalAlign="1", LeftMargin="0 pt", RightMargin="0 pt", TopMargin="0 pt", BottomMargin="0 pt")
    m.chars([{"Size": "8 pt", "Style": "1"}])
    m.paras([{"HorzAlign": "1"}])
    f = lambda x, y: (x / 10, y / 14)  # noqa: E731
    m.geom([ellipse(W(0.5), H(5 / 14), W(0.45), H(4.5 / 14))], nofill=True, comment="Kreis")
    m.geom(P([f(5, 10.6), f(2.8, 0.6), f(5, 2.4)]), comment="Pfeil, linke Hälfte (gefüllt)")
    m.geom(path([f(5, 10.6), f(5, 2.4), f(7.2, 0.6), f(5, 10.6)]), nofill=True, comment="Pfeil, rechte Hälfte (Umriss)")
    return m


def reference_point():
    m = paper("reference_point", "Reference point", kw("Bezugspunkt", "Reference point", "Punto de referencia", "Punto di riferimento",
                                                       "Point de référence"),
              kw("Fester Messpunkt, von dem aus die Lage der Spuren gemessen wird; die Kennung in den Shape-Daten; in Papiergröße.",
                 "Fixed point from which the positions of the traces are measured; its label in the shape data; in paper size.",
                 "Punto fijo desde el que se miden las posiciones; su identificador en los datos; a tamaño de papel.",
                 "Punto fisso da cui si misurano le posizioni; la sigla nei dati; in dimensione carta.",
                 "Point fixe d'où l'on mesure les positions des traces ; son repère dans les données ; en taille papier."),
              more(kw("Bezugspunkt, Messpunkt, Festpunkt, Vermessung, Maß", "reference point, measuring point, fixed point, measurement",
                      "punto de referencia, punto de medición, medida", "punto di riferimento, punto di misura, misura",
                      "point de référence, point de mesure, mesure"), EV_SHORT),
              "Bezugspunkt (SH-167): Messpunkt in Papiergröße (6 x 6 mm): Kreis mit Fadenkreuz, zwei gegenüberliegende Viertel\n"
              "gefüllt; die Kennung (Prop.Number) darunter.  Deutung: Buchstaben (A, B …) statt Zahlen, damit Bezugspunkte\n"
              "nicht mit den Spurenmarken verwechselt werden.", w=6, h=6, text=kw("{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}"),
              points=[("Width*0.5", "Height*0.5")])
    symbol_text_below(m)
    props(m, [prop("Number", 0, kw("Kennung", "Label", "Identificador", "Sigla", "Repère"),
                   kw("Nummer oder Buchstabe des Bezugspunkts", "Number or letter of the reference point", "Número o letra del punto de referencia",
                      "Numero o lettera del punto di riferimento", "Numéro ou lettre du point de référence"), value=q("A"))])
    m.fields([{"value": "Prop.Number", "type": 0, "format": q("@")}])
    m.geom([ellipse(W(0.5), H(0.5), W(0.38), H(0.38))], nofill=True, comment="Kreis")
    for k, (a0, a1) in enumerate(((0, 90), (180, 270))):
        m.geom(P([(0.5, 0.5)] + arc(0.5, 0.5, 0.38, 0.38, a0, a1, 6)), comment="zwei Viertel gefüllt" if k == 0 else None)
    m.geom(path([(0.0, 0.5), (1.0, 0.5)]) + path([(0.5, 0.0), (0.5, 1.0)]), nofill=True, comment="Fadenkreuz")
    return m


SYMBOLS = [rifle(), shotgun(), sawed_off(), revolver(), magazine(), cartridge_case(), bullet_entry(), bullet_exit(), screwdriver(), claw_hammer(),
           crowbar(), baseball_bat(), ice_pick(), nunchaku(), axe(), chain(), long_knife(), short_knife(), cleaver(), women_footprints(),
           female_left(), female_right(), male_left(), male_right(), blood_pool_small(), blood_trail(), body_side(), arm(), leg(), torso(), head(),
           compass(), reference_point()]

assert all(set(m.names) == set(LANGS) for m in SYMBOLS)

# (JD45) the outlines of bodies are lines only: their line from the connector list (visible in Kontrast)
from common import line_only  # noqa: E402
for _m in SYMBOLS:
    if _m.name_u in ("Body outline side", "Arm", "Leg", "Torso", "Head"):
        line_only(_m)

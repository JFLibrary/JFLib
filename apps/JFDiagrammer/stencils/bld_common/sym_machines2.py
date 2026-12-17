# sym_machines2.py -- (JD45) SH-199 Fabrik – Maschinen und Einrichtungen (Visio: Produktionsstätte - Maschinen und
# Einrichtungen), second part: machine tools (engine lathe, band saws, circular saw, three milling machines, surface
# grinder, shaper), sheet metal machines (press brake, guillotine shear, slip roll), a bench drill, two welders, a
# generator, platform truck, tool trolley, workshop cabinet and a fire extinguisher.  Real size on master pages at
# 1:50 (common.obj), the operator's side (front) at the bottom (-y); the trucks are pushed to +x.  The tables give
# the pieces in real millimetres (class G), which turns them into fractions of the box.

import math

from common import kw, more, obj, P, C, F, W, H, path, seg, poly, moveto, lineto, earcto, n
from sym_machines import MC_KW


# ------------------------------------------------------------------------------- helpers

class G:
    """the pieces of a w x h master in real millimetres (y up, the front at y = 0) as rows in fractions of the box"""

    def __init__(self, w, h):
        self.w, self.h = float(w), float(h)

    def f(self, x, y):
        return (x / self.w, y / self.h)

    def P(self, pts, holes=()):
        """a filled figure; holes are rows (box, ring)"""
        rows = P([self.f(x, y) for x, y in pts])
        for hole in holes:
            rows += hole
        return rows

    def R(self, x0, y0, x1, y1, holes=()):
        return self.P([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], holes)

    def box(self, x0, y0, x1, y1):
        """a rectangular hole"""
        return poly([F(*self.f(x, y)) for x, y in ((x0, y0), (x1, y0), (x1, y1), (x0, y1))])

    def ring(self, cx, cy, r):
        """a round path (a hole, or with a second one a disc with a hole): two half arcs through the top and
        bottom point, round at the master's size and an ellipse when the box is stretched"""
        fx, fy, rx, ry = cx / self.w, cy / self.h, r / self.w, r / self.h
        d = f"Width/Height*{n(self.h / self.w)}"
        return [moveto(W(fx + rx), H(fy)), earcto(W(fx - rx), H(fy), W(fx), H(fy + ry), "0 deg", d),
                earcto(W(fx + rx), H(fy), W(fx), H(fy - ry), "0 deg", d)]

    def outline(self, start, steps):
        """a closed outline of lines and round arcs from `start`: a step (x, y) is a line, (x, y, ax, ay) an arc
        through (ax, ay); the last step ends at `start`"""
        d = f"Width/Height*{n(self.h / self.w)}"
        rows = [moveto(*F(*self.f(*start)))]
        for s in steps:
            if len(s) == 2:
                rows.append(lineto(*F(*self.f(*s))))
            else:
                rows.append(earcto(*F(*self.f(s[0], s[1])), *F(*self.f(s[2], s[3])), "0 deg", d))
        return rows

    def C(self, cx, cy, r):
        """a disc (Ellipse row, a section of its own)"""
        return C(cx / self.w, cy / self.h, r / self.w)

    def seg(self, x0, y0, x1, y1):
        return seg(W(x0 / self.w), H(y0 / self.h), W(x1 / self.w), H(y1 / self.h))

    def path(self, pts):
        return path([self.f(x, y) for x, y in pts])

    def dashed(self, x0, y0, x1, y1, k, on=0.6):
        """an open line as k dashes (hidden edges)"""
        rows = []
        for i in range(k):
            a, b = i / k, (i + on) / k
            rows += self.seg(x0 + (x1 - x0) * a, y0 + (y1 - y0) * a, x0 + (x1 - x0) * b, y0 + (y1 - y0) * b)
        return rows


def t_slots(g, x0, x1, ys):
    """T-slots of a machine table as lines along x"""
    rows = []
    for y in ys:
        rows += g.seg(x0, y, x1, y)
    return rows


def u_handle(g, x1, y0, y1, t):
    """a U-shaped push handle from x = 0 to x1 between y0 and y1, open to the right (bar thickness t)"""
    return g.P([(0, y0), (x1, y0), (x1, y0 + t), (t, y0 + t), (t, y1 - t), (x1, y1 - t), (x1, y1), (0, y1)])


SAW_KW = kw("Säge, Sägemaschine, Zuschnitt", "saw, sawing machine, cutting", "sierra, aserradora, corte", "sega, segatrice, taglio",
            "scie, machine à scier, débit")
MILL_KW = kw("Fräsmaschine, Fräsen, Werkzeugmaschine", "milling machine, milling, machine tool", "fresadora, fresado, máquina herramienta",
             "fresatrice, fresatura, macchina utensile", "fraiseuse, fraisage, machine-outil")
SHEET_KW = kw("Blechbearbeitung, Blech", "sheet metal, sheet metal working", "chapa, trabajo de chapa", "lamiera, lavorazione lamiera",
              "tôlerie, tôle")
WELD_KW = kw("Schweißgerät, Schweißen, Schutzgas, Gasflasche", "welder, welding, shielding gas, gas cylinder", "soldadura, gas de protección, botella de gas",
             "saldatura, gas di protezione, bombola", "soudage, gaz de protection, bouteille de gaz")


# ------------------------------------------------------------------------------- machine tools

def engine_lathe():
    g = G(2500, 1000)
    return obj("engine_lathe", "Engine lathe", kw("Leit- und Zugspindeldrehmaschine", "Engine lathe", "Torno paralelo", "Tornio parallelo",
                                                  "Tour parallèle"),
               kw("Leit- und Zugspindeldrehmaschine von oben: Spindelstock mit Futter links, Bett mit Bettschlitten, Reitstock rechts, Leit- und Zugspindel vorn",
                  "Engine lathe from above: headstock with chuck on the left, bed with carriage, tailstock on the right, lead screw and feed rod at the front",
                  "Torno paralelo visto desde arriba: cabezal con plato, bancada con carro, contrapunto, husillo y barra de cilindrar delante",
                  "Tornio parallelo visto dall'alto: testa con mandrino, bancale con carro, contropunta, vite madre e barra al fronte",
                  "Tour parallèle vu de dessus : poupée avec mandrin, banc avec chariot, contre-poupée, vis-mère et barre de chariotage devant"),
               more(kw("Drehmaschine, Spitzendrehmaschine, Drehbank, Leitspindel", "lathe, centre lathe, engine lathe, lead screw",
                       "torno, torno paralelo, husillo", "tornio, tornio parallelo, vite madre", "tour, tour parallèle, vis-mère"), MC_KW),
               "Leit- und Zugspindeldrehmaschine (SH-199; Visio: „Spitzendrehmaschine“): 2,50 x 1,00 m; Spindelstock mit dem\n"
               "Vorschubgetriebe davor, Futter, Bett links und rechts vom Bettschlitten, der Bettschlitten mit Schürze und dem Stahlhalter\n"
               "in einer Aussparung, Reitstock mit Pinole und Lagerbock, nebeneinander mit Fugen; Leit- und Zugspindel als Linien vorn.",
               2500, 1000,
               filled=[(g.R(0, 380, 560, 960), "Spindelstock"), (g.R(0, 130, 560, 340), "Vorschubgetriebe"), (g.R(600, 515, 720, 765), "Futter"),
                       (g.R(760, 450, 1180, 830), "Bett, links vom Schlitten"),
                       (g.P([(1180, 120), (1540, 120), (1540, 380), (1500, 380), (1500, 880), (1220, 880), (1220, 380), (1180, 380)],
                            [g.box(1280, 560, 1440, 720)]), "Bettschlitten mit Schürze, Aussparung für den Stahlhalter"),
                       (g.R(1310, 590, 1410, 690), "Stahlhalter"), (g.R(1540, 450, 2140, 830), "Bett, rechts vom Schlitten"),
                       (g.P([(2180, 600), (2260, 600), (2260, 480), (2460, 480), (2460, 800), (2260, 800), (2260, 680), (2180, 680)]),
                        "Reitstock mit Pinole"),
                       (g.R(2400, 130, 2500, 340), "Lagerbock")],
               lines=[(g.seg(560, 200, 2400, 200) + g.seg(560, 270, 2400, 270), "Leit- und Zugspindel")])


def horizontal_band_saw():
    g = G(1800, 800)
    rollers = []
    for x in (80, 200, 320, 440, 560, 1540, 1660):
        rollers += g.seg(x, 300, x, 500)
    return obj("horizontal_band_saw", "Horizontal band saw", kw("Horizontal-Bandsäge", "Horizontal band saw", "Sierra de cinta horizontal",
                                                                "Segatrice a nastro orizzontale", "Scie à ruban horizontale"),
               kw("Horizontal-Bandsäge von oben: das Material läuft von links nach rechts, der Sägebügel mit den Bandrädern quer darüber",
                  "Horizontal band saw from above: the stock runs from left to right, the saw frame with the band wheels across it",
                  "Sierra de cinta horizontal vista desde arriba: el material pasa de izquierda a derecha bajo el arco",
                  "Segatrice a nastro orizzontale vista dall'alto: il materiale scorre da sinistra a destra sotto l'arco",
                  "Scie à ruban horizontale vue de dessus : la barre passe de gauche à droite sous l'archet"),
               more(kw("Bandsäge, Metallbandsäge, Bandsägeautomat", "band saw, metal band saw, bandsaw", "sierra de cinta, sierra para metal",
                       "segatrice a nastro, sega per metalli", "scie à ruban, scie à métaux"), MC_KW),
               "Horizontal-Bandsäge (SH-199): 1,80 x 0,80 m; das Material läuft von links nach rechts: Zuführrollgang, Schraubstock (zwei\n"
               "Backen, Spindel als Linie), der Sägebügel quer darüber (eine Fläche in C-Form: Radgehäuse vorn und hinten, Steg rechts;\n"
               "die Bandräder Ø 210 mm als runde Löcher, das Sägeband vom einen Rad zum anderen als Linie), Auslauftisch, Bedienpult und\n"
               "Antrieb; nebeneinander mit Fugen, die Rollen als Linien. Deutung: Bügel quer zum Material wie bei Bandsägeautomaten.",
               1800, 800,
               filled=[(g.R(0, 300, 660, 500), "Zuführrollgang"), (g.R(700, 160, 920, 290), "Spannbacke vorn"), (g.R(700, 510, 920, 640), "Spannbacke hinten"),
                       (g.P([(960, 0), (1400, 0), (1400, 800), (960, 800), (960, 530), (1250, 530), (1250, 270), (960, 270)],
                            [g.ring(1130, 135, 105), g.ring(1130, 665, 105)]), "Sägebügel mit den Bandrädern (Löcher)"),
                       (g.R(1440, 0, 1640, 220), "Bedienpult"), (g.R(1440, 300, 1800, 500), "Auslauftisch"), (g.R(1440, 580, 1680, 800), "Antrieb")],
               lines=[(rollers, "Rollen"), (g.seg(810, 160, 810, 40), "Spindel des Schraubstocks"), (g.seg(1025, 135, 1025, 665), "Sägeband")])


def vertical_band_saw():
    g = G(1000, 800)
    return obj("vertical_band_saw", "Vertical band saw", kw("Vertikal-Bandsäge", "Vertical band saw", "Sierra de cinta vertical",
                                                            "Segatrice a nastro verticale", "Scie à ruban verticale"),
               kw("Vertikal-Bandsäge von oben: oberes Radgehäuse quer über dem Tisch, Untergestell und Motor links",
                  "Vertical band saw from above: upper wheel housing across the table, stand and motor on the left",
                  "Sierra de cinta vertical vista desde arriba: carcasa del volante superior sobre la mesa, bastidor y motor",
                  "Segatrice a nastro verticale vista dall'alto: carter del volano superiore sopra il piano, basamento e motore",
                  "Scie à ruban verticale vue de dessus : carter du volant supérieur au-dessus de la table, bâti et moteur"),
               more(kw("Bandsäge, Vertikalbandsäge, Konturensäge", "band saw, vertical band saw, contour saw", "sierra de cinta, sierra vertical",
                       "sega a nastro, segatrice verticale", "scie à ruban, scie verticale"), MC_KW),
               "Vertikal-Bandsäge (SH-199): 1,00 x 0,80 m; das obere Radgehäuse quer über dem Tisch (die Räder stehen in seiner Ebene,\n"
               "das Band darin gestrichelt, verdeckt; die Führungssäule über der Schnittstelle als Loch), der Tisch (0,60 x 0,60 m) um\n"
               "das Gehäuse herum (eine Fläche in C-Form, der Tischschlitz als Linie in der Flucht des Bands), Untergestell vorn und Motor\n"
               "hinten links; nebeneinander mit Fugen.",
               1000, 800,
               filled=[(g.R(0, 320, 800, 520, [g.box(680, 395, 730, 445)]), "Oberes Radgehäuse mit Führungssäule (Loch)"),
                       (g.P([(400, 100), (1000, 100), (1000, 700), (400, 700), (400, 550), (830, 550), (830, 290), (400, 290)]), "Tisch"),
                       (g.R(60, 100, 360, 280), "Untergestell"), (g.R(60, 560, 360, 780), "Motor")],
               lines=[(g.dashed(100, 420, 680, 420, 7), "Sägeband im Gehäuse (verdeckt, gestrichelt)"), (g.seg(830, 420, 1000, 420), "Tischschlitz")])


def circular_saw():
    g = G(1400, 1000)
    return obj("circular_saw", "Circular saw", kw("Kreissäge", "Circular saw", "Sierra circular", "Sega circolare", "Scie circulaire"),
               kw("Tischkreissäge von oben: Schiebetisch links, Tisch mit Sägeblatt, Parallelanschlag, Vorschub nach hinten",
                  "Circular saw bench from above: sliding table on the left, table with the blade, rip fence, feed to the back",
                  "Sierra circular de mesa vista desde arriba: carro lateral, mesa con disco, guía paralela",
                  "Sega circolare da banco vista dall'alto: carro scorrevole, piano con lama, guida parallela",
                  "Scie circulaire sur table vue de dessus : chariot, table avec lame, guide parallèle"),
               more(kw("Kreissäge, Tischkreissäge, Formatkreissäge, Sägemaschine", "circular saw, table saw, panel saw, saw bench",
                       "sierra circular, sierra de mesa, escuadradora", "sega circolare, squadratrice, sega da banco",
                       "scie circulaire, scie sur table, scie à format"), MC_KW),
               "Kreissäge (SH-199; Visio: „Sägemaschine“; Deutung: Tischkreissäge mit Schiebetisch): 1,40 x 1,00 m; Schiebetisch links,\n"
               "der Tisch mit der Tischeinlage (Loch, darin das Sägeblatt als Linie), Parallelanschlag und Tischverbreiterung, vorn die\n"
               "Anschlagschiene; nebeneinander mit Fugen. Vorschub von vorn nach hinten.",
               1400, 1000,
               filled=[(g.R(0, 0, 300, 1000), "Schiebetisch"), (g.R(330, 100, 830, 900, [g.box(550, 260, 610, 740)]), "Tisch mit Tischeinlage"),
                       (g.R(860, 100, 920, 900), "Parallelanschlag"), (g.R(950, 100, 1400, 900), "Tischverbreiterung"),
                       (g.R(330, 0, 1400, 70), "Anschlagschiene")],
               lines=[(g.seg(580, 280, 580, 720), "Sägeblatt")])


def turret_mill():
    g = G(1800, 1700)
    return obj("turret_mill", "Turret milling machine", kw("Revolverkopf-Fräsmaschine", "Turret milling machine", "Fresadora de torreta",
                                                           "Fresatrice a torretta", "Fraiseuse à tourelle"),
               kw("Revolverkopf-Fräsmaschine von oben: Ständer mit dem runden Revolverkopf hinten, Stößel und Fräskopf über dem Tisch, Konsole vorn",
                  "Turret milling machine from above: column with the round turret at the back, ram and head above the table, knee at the front",
                  "Fresadora de torreta vista desde arriba: columna con torreta, carnero y cabezal sobre la mesa, consola delante",
                  "Fresatrice a torretta vista dall'alto: montante con torretta, slittone e testa sopra la tavola, mensola davanti",
                  "Fraiseuse à tourelle vue de dessus : bâti avec tourelle, coulant et tête au-dessus de la table, console devant"),
               more(kw("Revolverkopffräsmaschine, Konsolfräsmaschine, Fräskopf", "turret mill, knee mill, milling head", "fresadora de torreta, cabezal",
                       "fresatrice a torretta, testa", "fraiseuse à tourelle, tête de fraisage"), MILL_KW),
               "Revolverkopf-Fräsmaschine (SH-199; Visio: „Revolv.kopf-Fräsmasch.“): 1,80 x 1,70 m; der Ständer hinten mit dem\n"
               "Revolverkopf (Scheibe in einer runden Aussparung), Stößel, Fräskopf (Motor als Kreis), der Tisch links und rechts vom\n"
               "Fräskopf (T-Nuten als Linien) und die Konsole vorn; nebeneinander mit Fugen.",
               1800, 1700,
               filled=[(g.R(500, 1100, 1300, 1700, [g.ring(900, 1400, 240)]), "Ständer mit runder Aussparung"), (g.C(900, 1400, 200), "Revolverkopf"),
                       (g.R(800, 700, 1000, 1060), "Stößel"), (g.R(760, 360, 1040, 660), "Fräskopf"),
                       (g.R(0, 420, 720, 620), "Tisch links"), (g.R(1080, 420, 1800, 620), "Tisch rechts"), (g.R(650, 80, 1150, 320), "Konsole")],
               lines=[(t_slots(g, 20, 700, (490, 550)) + t_slots(g, 1100, 1780, (490, 550)), "T-Nuten"), (g.C(900, 510, 100), "Motor")])


def vertical_mill():
    g = G(2200, 1900)
    return obj("vertical_mill", "Vertical milling machine", kw("Senkrecht-Fräsmaschine", "Vertical milling machine", "Fresadora vertical",
                                                               "Fresatrice verticale", "Fraiseuse verticale"),
               kw("Senkrecht-Fräsmaschine von oben: Ständer hinten mit Schaltschrank, Fräskopf mit senkrechter Spindel über dem Tisch, Konsole vorn",
                  "Vertical milling machine from above: column at the back with control cabinet, head with vertical spindle above the table, knee at the front",
                  "Fresadora vertical vista desde arriba: columna con armario eléctrico, cabezal vertical sobre la mesa, consola",
                  "Fresatrice verticale vista dall'alto: montante con quadro elettrico, testa verticale sopra la tavola, mensola",
                  "Fraiseuse verticale vue de dessus : bâti avec armoire électrique, tête verticale au-dessus de la table, console"),
               more(kw("Senkrechtfräsmaschine, Vertikalfräsmaschine, Konsolfräsmaschine", "vertical mill, knee-type mill, vertical spindle",
                       "fresadora vertical, husillo vertical", "fresatrice verticale, mandrino verticale", "fraiseuse verticale, broche verticale"), MILL_KW),
               "Senkrecht-Fräsmaschine (SH-199): 2,20 x 1,90 m; Ständer hinten mit dem Schaltschrank rechts, davor der Fräskopf mit der\n"
               "senkrechten Spindel (Loch), der Tisch links und rechts vom Fräskopf (T-Nuten als Linien) und die Konsole vorn; nebeneinander\n"
               "mit Fugen.",
               2200, 1900,
               filled=[(g.R(650, 1150, 1550, 1900), "Ständer"), (g.R(1600, 1350, 2050, 1900), "Schaltschrank"),
                       (g.R(800, 650, 1400, 1110, [g.ring(1100, 880, 120)]), "Fräskopf mit Spindel (Loch)"),
                       (g.R(0, 700, 760, 950), "Tisch links"), (g.R(1440, 700, 2200, 950), "Tisch rechts"), (g.R(750, 150, 1450, 610), "Konsole")],
               lines=[(t_slots(g, 20, 740, (790, 860)) + t_slots(g, 1460, 2180, (790, 860)), "T-Nuten")])


def horizontal_mill():
    g = G(2200, 1900)
    return obj("horizontal_mill", "Horizontal milling machine", kw("Waagerecht-Fräsmaschine", "Horizontal milling machine", "Fresadora horizontal",
                                                                   "Fresatrice orizzontale", "Fraiseuse horizontale"),
               kw("Waagerecht-Fräsmaschine von oben: Ständer hinten, Gegenhalter mit Gegenlager nach vorn, darunter Fräsdorn und Scheibenfräser über dem Tisch",
                  "Horizontal milling machine from above: column at the back, overarm with arbor support to the front, arbor and side mill below it above the table",
                  "Fresadora horizontal vista desde arriba: columna, brazo con soporte, árbol y fresa de disco sobre la mesa",
                  "Fresatrice orizzontale vista dall'alto: montante, braccio con supporto, albero e fresa a disco sopra la tavola",
                  "Fraiseuse horizontale vue de dessus : bâti, bras support avec lunette, arbre et fraise disque au-dessus de la table"),
               more(kw("Waagerechtfräsmaschine, Horizontalfräsmaschine, Fräsdorn, Scheibenfräser", "horizontal mill, arbor, overarm, side and face cutter",
                       "fresadora horizontal, árbol portafresas", "fresatrice orizzontale, albero portafrese", "fraiseuse horizontale, arbre porte-fraise"),
                    MILL_KW),
               "Waagerecht-Fräsmaschine (SH-199): 2,20 x 1,90 m; Ständer hinten, der Gegenhalter nach vorn mit dem Gegenlager am Ende, der\n"
               "Fräsdorn darunter gestrichelt (verdeckt), der Scheibenfräser (Ø 360 mm) links und rechts neben dem Gegenhalter sichtbar, der\n"
               "Tisch links und rechts davon (T-Nuten als Linien) und die Konsole vorn; nebeneinander mit Fugen.",
               2200, 1900,
               filled=[(g.R(650, 1250, 1550, 1900), "Ständer"), (g.R(1020, 650, 1180, 1210), "Gegenhalter"), (g.R(920, 440, 1280, 610), "Gegenlager"),
                       (g.R(920, 870, 980, 930), "Scheibenfräser"), (g.R(1220, 870, 1280, 930), None),
                       (g.R(0, 760, 880, 1040), "Tisch links"), (g.R(1320, 760, 2200, 1040), "Tisch rechts"), (g.R(700, 100, 1500, 400), "Konsole")],
               lines=[(g.dashed(1100, 1250, 1100, 525, 8), "Fräsdorn (verdeckt, gestrichelt)"),
                      (t_slots(g, 20, 860, (850, 950)) + t_slots(g, 1340, 2180, (850, 950)), "T-Nuten")])


def surface_grinder():
    g = G(2400, 1600)
    poles = []
    for x in list(range(600, 931, 60)) + list(range(1500, 1831, 60)):
        poles += g.seg(x, 540, x, 760)
    return obj("surface_grinder", "Surface grinder", kw("Flachschleifmaschine", "Surface grinder", "Rectificadora plana", "Rettificatrice tangenziale",
                                                        "Rectifieuse plane"),
               kw("Flachschleifmaschine von oben: Ständer und Schleifspindelkopf hinten, Schutzhaube über dem langen Tisch mit Magnetspannplatte, Bett vorn",
                  "Surface grinder from above: column and wheelhead at the back, wheel guard above the long table with magnetic chuck, base at the front",
                  "Rectificadora plana vista desde arriba: columna, cabezal, protector de la muela sobre la mesa con plato magnético",
                  "Rettificatrice tangenziale vista dall'alto: montante, testa, carter della mola sopra la tavola con piano magnetico",
                  "Rectifieuse plane vue de dessus : montant, tête porte-meule, carter au-dessus de la table avec plateau magnétique"),
               more(kw("Schleifmaschine, Flachschleifen, Planschleifmaschine, Schleifscheibe", "grinder, surface grinding, grinding wheel, magnetic chuck",
                       "rectificadora, muela, plato magnético", "rettificatrice, mola, piano magnetico", "rectifieuse, meule, plateau magnétique"), MC_KW),
               "Flachschleifmaschine (SH-199): 2,40 x 1,60 m; Ständer und Schleifspindelkopf hinten, die Schutzhaube der Schleifscheibe\n"
               "über dem Tisch, der Tisch links und rechts davon (die Pole der Magnetspannplatte als Linien), vorn das Bett mit dem Handrad\n"
               "(Kreis) und das Bedienpult; nebeneinander mit Fugen.",
               2400, 1600,
               filled=[(g.R(900, 1150, 1500, 1600), "Ständer"), (g.R(1020, 790, 1380, 1110), "Schleifspindelkopf"), (g.R(990, 560, 1410, 750), "Schutzhaube"),
                       (g.R(0, 500, 950, 800), "Tisch links"), (g.R(1450, 500, 2400, 800), "Tisch rechts"), (g.R(700, 80, 1700, 460), "Bett"),
                       (g.R(1800, 80, 2100, 400), "Bedienpult")],
               lines=[(poles, "Magnetspannplatte"), (g.C(1200, 250, 90), "Handrad")])


def shaper():
    g = G(1300, 1900)
    return obj("shaper", "Shaping machine", kw("Kurzhobelmaschine", "Shaping machine", "Limadora", "Limatrice", "Étau-limeur"),
               kw("Kurzhobelmaschine (Shaping-Maschine) von oben: Ständer mit Motor hinten, der Stößel nach vorn mit dem Meißelhalter über dem Tisch",
                  "Shaping machine from above: column with motor at the back, the ram to the front with the tool head above the table",
                  "Limadora vista desde arriba: cuerpo con motor, carnero hacia delante con portaherramientas sobre la mesa",
                  "Limatrice vista dall'alto: corpo con motore, slittone in avanti con portautensili sopra la tavola",
                  "Étau-limeur vu de dessus : bâti avec moteur, coulisseau vers l'avant avec porte-outil au-dessus de la table"),
               more(kw("Kurzhobler, Shaping-Maschine, Waagerecht-Stoßmaschine, Hobeln", "shaper, shaping machine, planing", "limadora, cepillado",
                       "limatrice, piallatura", "étau-limeur, rabotage"), MC_KW),
               "Kurzhobelmaschine (SH-199; Shaping-Maschine): 1,30 x 1,90 m; der Stößel (Hub nach vorn und hinten) auf dem Ständer, dieser\n"
               "links und rechts vom Stößel sichtbar, vorn der Meißelhalter, darunter der Kastentisch links und rechts, hinten der Motor;\n"
               "nebeneinander mit Fugen.",
               1300, 1900,
               filled=[(g.R(80, 0, 470, 640), "Tisch links"), (g.R(830, 0, 1220, 640), "Tisch rechts"), (g.R(510, 80, 790, 220), "Meißelhalter"),
                       (g.R(550, 260, 750, 1600), "Stößel"), (g.R(200, 690, 510, 1640), "Ständer links"), (g.R(790, 690, 1100, 1640), "Ständer rechts"),
                       (g.R(450, 1680, 850, 1900), "Motor")])


# ------------------------------------------------------------------------------- sheet metal

def press_brake():
    g = G(3200, 1600)
    return obj("press_brake", "Press brake", kw("Abkantpresse", "Press brake", "Plegadora", "Pressa piegatrice", "Presse plieuse"),
               kw("Abkantpresse von oben: zwei Seitenständer mit den Hydraulikzylindern, die Oberwange dazwischen, Hinteranschlag, vorn Auflagearme und Fußschalter",
                  "Press brake from above: two side frames with the hydraulic cylinders, the ram between, back gauge, front support arms and foot switch",
                  "Plegadora vista desde arriba: dos bastidores con cilindros, viga superior, tope trasero, brazos de apoyo y pedal",
                  "Pressa piegatrice vista dall'alto: due spalle con cilindri, trave superiore, registro posteriore, bracci di appoggio e pedale",
                  "Presse plieuse vue de dessus : deux flasques avec vérins, tablier, butée arrière, bras support et pédale"),
               more(kw("Abkantpresse, Kantbank, Biegepresse, Falzmaschine", "press brake, brake press, bending press, folding machine",
                       "plegadora, prensa plegadora", "pressa piegatrice, piegatrice", "presse plieuse, plieuse"), SHEET_KW),
               "Abkantpresse (SH-199; Visio: „Falzmaschine“): 3,20 x 1,60 m; zwei Seitenständer mit den Hydraulikzylindern (runde Löcher),\n"
               "dazwischen die Oberwange (das Werkzeug als Linie), dahinter Hinteranschlag und Hydraulikaggregat, vorn zwei Auflagearme,\n"
               "der Fußschalter und das Bedienpult rechts; nebeneinander mit Fugen.",
               3200, 1600,
               filled=[(g.R(0, 250, 300, 1550, [g.ring(150, 875, 100)]), "Seitenständer mit Zylinder"),
                       (g.R(2900, 250, 3200, 1550, [g.ring(3050, 875, 100)]), None), (g.R(350, 700, 2850, 1050), "Oberwange"),
                       (g.R(600, 1150, 2600, 1220), "Hinteranschlag"), (g.R(1250, 1300, 1950, 1550), "Hydraulikaggregat"),
                       (g.R(800, 230, 960, 650), "Auflagearme"), (g.R(2240, 230, 2400, 650), None), (g.R(1500, 20, 1700, 200), "Fußschalter"),
                       (g.R(2950, 0, 3200, 200), "Bedienpult")],
               lines=[(g.seg(350, 875, 2850, 875), "Werkzeug (Biegelinie)")])


def guillotine_shear():
    g = G(3000, 1600)
    return obj("guillotine_shear", "Guillotine shear", kw("Tafelschere", "Guillotine shear", "Cizalla de guillotina", "Cesoia a ghigliottina",
                                                          "Cisaille guillotine"),
               kw("Tafelschere von oben: Seitenständer, Messerbalken, der Tisch mit der Reihe der Niederhalter, vorn Winkelanschlag und Auflagearme",
                  "Guillotine shear from above: side frames, blade beam, the table with the row of hold-downs, square arm and support arms at the front",
                  "Cizalla de guillotina vista desde arriba: bastidores, viga de cuchilla, mesa con pisadores, escuadra y brazos",
                  "Cesoia a ghigliottina vista dall'alto: spalle, trave portalama, tavola con premilamiera, squadra e bracci",
                  "Cisaille guillotine vue de dessus : flasques, porte-lame, table avec presse-tôles, équerre et bras"),
               more(kw("Tafelschere, Blechschere, Schlagschere, Schermaschine", "guillotine shear, plate shear, squaring shear, shearing machine",
                       "cizalla, cizalla de guillotina", "cesoia, cesoia a ghigliottina", "cisaille, cisaille guillotine"), SHEET_KW),
               "Tafelschere (SH-199; Visio: „Schermaschine“): 3,00 x 1,60 m; zwei Seitenständer, der Messerbalken, davor der Tisch mit der\n"
               "Reihe der Niederhalter (elf runde Löcher), hinten der Anschlag, vorn Winkelanschlag (links) und zwei Auflagearme, Fußschalter\n"
               "und Bedienpult; nebeneinander mit Fugen.",
               3000, 1600,
               filled=[(g.R(0, 500, 260, 1550), "Seitenständer"), (g.R(2740, 500, 3000, 1550), None), (g.R(310, 1000, 2690, 1300), "Messerbalken"),
                       (g.R(310, 560, 2690, 950, [g.ring(x, 880, 28) for x in range(450, 2600, 210)]), "Tisch mit Niederhaltern (Löcher)"),
                       (g.R(600, 1350, 2400, 1410), "Hinteranschlag"), (g.R(310, 0, 430, 510), "Winkelanschlag"),
                       (g.R(900, 0, 1060, 510), "Auflagearme"), (g.R(1940, 0, 2100, 510), None), (g.R(1400, 60, 1600, 240), "Fußschalter"),
                       (g.R(2740, 250, 3000, 450), "Bedienpult")])


def slip_roll():
    g = G(1600, 600)
    return obj("slip_roll", "Slip roll machine", kw("Rundbiegemaschine", "Slip roll machine", "Curvadora de chapa", "Calandra per lamiera", "Rouleuse"),
               kw("Rundbiegemaschine (Handwalze) von oben: drei Walzen zwischen den Seitenständern, die Handkurbel rechts",
                  "Slip roll machine (hand-operated) from above: three rolls between the end frames, the hand crank on the right",
                  "Curvadora de chapa manual vista desde arriba: tres rodillos entre los bastidores, manivela a la derecha",
                  "Calandra manuale per lamiera vista dall'alto: tre rulli tra le spalle, manovella a destra",
                  "Rouleuse manuelle vue de dessus : trois rouleaux entre les flasques, manivelle à droite"),
               more(kw("Rundbiegemaschine, Handwalze, Blechbiegewalze, Walzen", "slip roll, plate rolls, bending rolls, roller",
                       "curvadora, cilindradora, rodillos", "calandra, curvatrice, rulli", "rouleuse, cintreuse, rouleaux"), SHEET_KW),
               "Rundbiegemaschine (SH-199; Visio: „Handwalze…“): 1,60 x 0,60 m, Arbeitsbreite 1,02 m; zwei Seitenständer mit den\n"
               "Stellschrauben (Löcher), dazwischen die drei Walzen (vorn, Oberwalze, Biegewalze hinten), nebeneinander mit Fugen;\n"
               "rechts die Handkurbel (Welle, Arm und Griff als eine Fläche, mit Fuge zum Ständer).",
               1600, 600,
               filled=[(g.R(0, 40, 170, 560, [g.ring(85, 420, 35)]), "Seitenständer mit Stellschraube"), (g.R(200, 140, 1220, 220), "Walze vorn"),
                       (g.R(200, 250, 1220, 350), "Oberwalze"), (g.R(200, 380, 1220, 460), "Biegewalze"),
                       (g.R(1250, 40, 1450, 560, [g.ring(1350, 420, 35)]), "Seitenständer mit Getriebe"),
                       (g.P([(1480, 280), (1535, 280), (1535, 110), (1500, 110), (1500, 40), (1600, 40), (1600, 110), (1565, 110), (1565, 320),
                             (1480, 320)]), "Handkurbel")])


# ------------------------------------------------------------------------------- workshop

def bench_drill():
    g = G(450, 700)
    return obj("bench_drill", "Bench drill", kw("Tischbohrmaschine", "Bench drill", "Taladro de banco", "Trapano da banco", "Perceuse d'établi"),
               kw("Tischbohrmaschine von oben: Fuß vorn, Tisch mit Mittelloch, Bohrkopf mit Säule und Motor hinten, Hebelkreuz rechts",
                  "Bench drill from above: base at the front, table with centre hole, head with column and motor at the back, feed handles on the right",
                  "Taladro de banco visto desde arriba: base, mesa con agujero, cabezal con columna y motor, palancas",
                  "Trapano da banco visto dall'alto: base, tavola con foro, testa con colonna e motore, leve",
                  "Perceuse d'établi vue de dessus : socle, table avec trou central, tête avec colonne et moteur, leviers"),
               more(kw("Tischbohrmaschine, Bohrmaschine, Bohren", "bench drill, drill press, drilling", "taladro de banco, taladradora",
                       "trapano da banco, foratura", "perceuse d'établi, perçage"), MC_KW),
               "Tischbohrmaschine (SH-199; Visio: „Bohrmaschine“): 0,45 x 0,70 m; vorn der Fuß, der Tisch mit dem Mittelloch, hinten der\n"
               "Bohrkopf mit der Säule (Scheibe in einer Aussparung) und der Motor, je mit Fuge; rechts das Hebelkreuz als Linien.",
               450, 700,
               filled=[(g.R(30, 0, 420, 130), "Fuß (vorn sichtbar)"), (g.R(90, 160, 360, 400, [g.ring(225, 280, 35)]), "Tisch mit Mittelloch"),
                       (g.R(100, 430, 350, 600, [g.box(180, 470, 270, 560)]), "Bohrkopf"), (g.C(225, 515, 28), "Säule im Bohrkopf"),
                       (g.R(150, 625, 300, 700), "Motor")],
               lines=[(g.path([(350, 515), (440, 600)]) + g.path([(350, 515), (440, 515)]) + g.path([(350, 515), (440, 430)]), "Hebelkreuz")])


def tig_welder():
    g = G(500, 900)
    return obj("tig_welder", "TIG welder", kw("WIG-Schweißgerät", "TIG welder", "Equipo de soldadura TIG", "Saldatrice TIG", "Poste à souder TIG"),
               kw("WIG-Schweißgerät auf dem Fahrwagen von oben: Stromquelle vorn, Gasflasche hinten, Brenner mit Schlauchpaket und Fußregler vorn",
                  "TIG welder on its cart from above: power source at the front, gas cylinder at the back, torch with hose and foot pedal at the front",
                  "Equipo TIG en carro visto desde arriba: fuente de corriente, botella de gas, antorcha y pedal",
                  "Saldatrice TIG su carrello vista dall'alto: generatore, bombola, torcia e pedale",
                  "Poste TIG sur chariot vu de dessus : générateur, bouteille de gaz, torche et pédale"),
               more(kw("WIG, WIG-Schweißen, Wolfram-Inertgas, Fußregler", "TIG, GTAW, tungsten inert gas, foot pedal", "TIG, GTAW, pedal",
                       "TIG, GTAW, pedale", "TIG, GTAW, pédale"), WELD_KW),
               "WIG-Schweißgerät (SH-199): 0,50 x 0,90 m mit Zubehör; die Stromquelle auf dem Fahrwagen, hinten die Gasflasche (Ø 230 mm,\n"
               "das Ventil als Loch) zwischen den Rädern, vorn der Brenner (Schlauchpaket als Linie) und der Fußregler (Kabel als Linie);\n"
               "nebeneinander mit Fugen.",
               500, 900,
               filled=[(g.R(50, 150, 450, 600), "Stromquelle"), (g.ring(250, 770, 115) + g.ring(250, 770, 35), "Gasflasche mit Ventil (Loch)"),
                       (g.R(0, 680, 40, 860), "Räder"), (g.R(460, 680, 500, 860), None), (g.R(60, 0, 180, 40), "Brenner"),
                       (g.R(300, 0, 450, 110), "Fußregler")],
               lines=[(g.seg(120, 150, 120, 40), "Schlauchpaket"), (g.seg(375, 110, 375, 150), "Kabel des Fußreglers")])


def mig_welder():
    g = G(500, 1000)
    return obj("mig_welder", "MIG/MAG welder", kw("MIG/MAG-Schweißgerät", "MIG/MAG welder", "Equipo de soldadura MIG/MAG", "Saldatrice MIG/MAG",
                                                   "Poste à souder MIG/MAG"),
               kw("MIG/MAG-Schweißgerät auf dem Fahrwagen von oben: Stromquelle vorn, Drahtvorschub mit Drahtspule, Gasflasche hinten, Brenner",
                  "MIG/MAG welder on its cart from above: power source at the front, wire feeder with wire spool, gas cylinder at the back, torch",
                  "Equipo MIG/MAG en carro visto desde arriba: fuente, devanadora con bobina de hilo, botella de gas, antorcha",
                  "Saldatrice MIG/MAG su carrello vista dall'alto: generatore, trainafilo con bobina, bombola, torcia",
                  "Poste MIG/MAG sur chariot vu de dessus : générateur, dévidoir avec bobine de fil, bouteille de gaz, torche"),
               more(kw("MIG, MAG, Schutzgasschweißen, Drahtvorschub", "MIG, MAG, GMAW, wire feeder", "MIG, MAG, GMAW, devanadora",
                       "MIG, MAG, GMAW, trainafilo", "MIG, MAG, GMAW, dévidoir"), WELD_KW),
               "MIG/MAG-Schweißgerät (SH-199): 0,50 x 1,00 m; vorn die Stromquelle, darauf der Drahtvorschubkoffer mit der Drahtspule\n"
               "(Scheibe mit Nabe in einer runden Aussparung), hinten die Gasflasche (Ø 220 mm, Ventil als Loch) zwischen den Rädern, der\n"
               "Brenner vorn links mit dem Schlauchpaket als Linie; nebeneinander mit Fugen.",
               500, 1000,
               filled=[(g.R(50, 130, 450, 420), "Stromquelle"), (g.R(70, 450, 430, 740, [g.ring(250, 595, 115)]), "Drahtvorschubkoffer"),
                       (g.ring(250, 595, 90) + g.ring(250, 595, 25), "Drahtspule"), (g.ring(250, 880, 110) + g.ring(250, 880, 35), "Gasflasche mit Ventil (Loch)"),
                       (g.R(0, 790, 40, 970), "Räder"), (g.R(460, 790, 500, 970), None), (g.R(40, 0, 220, 50), "Brenner")],
               lines=[(g.path([(110, 450), (20, 400), (20, 90), (60, 50)]), "Schlauchpaket")])


def generator():
    g = G(1800, 800)
    fins = []
    for x in (100, 170, 240):
        fins += g.seg(x, 150, x, 650)
    return obj("generator", "Generator", kw("Stromerzeuger", "Generator", "Grupo electrógeno", "Gruppo elettrogeno", "Groupe électrogène"),
               kw("Stromerzeuger (Dieselaggregat) von oben: Kühler, Motor, Generator und Schaltkasten auf dem Grundrahmen",
                  "Generator set (diesel) from above: radiator, engine, alternator and control box on the base frame",
                  "Grupo electrógeno diésel visto desde arriba: radiador, motor, alternador y cuadro sobre el bastidor",
                  "Gruppo elettrogeno diesel visto dall'alto: radiatore, motore, alternatore e quadro sul basamento",
                  "Groupe électrogène diesel vu de dessus : radiateur, moteur, alternateur et coffret sur le châssis"),
               more(kw("Stromerzeuger, Generator, Notstromaggregat, Dieselaggregat", "generator, generator set, genset, emergency power",
                       "grupo electrógeno, generador", "gruppo elettrogeno, generatore", "groupe électrogène, générateur"), MC_KW),
               "Stromerzeuger (SH-199; Visio: „Generator“; Deutung: Dieselaggregat auf Grundrahmen): 1,80 x 0,80 m; vorn und hinten die\n"
               "Holme des Grundrahmens, darauf Kühler (Lamellen als Linien), Motor mit dem Auspuff (Loch), Generator und Schaltkasten;\n"
               "nebeneinander mit Fugen.",
               1800, 800,
               filled=[(g.R(0, 0, 1800, 70), "Grundrahmen"), (g.R(0, 730, 1800, 800), None), (g.R(40, 110, 300, 690), "Kühler"),
                       (g.R(340, 140, 1100, 660, [g.ring(950, 400, 60)]), "Motor mit Auspuff (Loch)"), (g.R(1140, 180, 1560, 620), "Generator"),
                       (g.R(1600, 150, 1760, 650), "Schaltkasten")],
               lines=[(fins, "Kühlerlamellen")])


def platform_truck():
    g = G(1400, 800)
    planks = []
    for y in (160, 320, 480, 640):
        planks += g.seg(190, y, 1400, y)
    return obj("platform_truck", "Platform truck", kw("Plattformwagen", "Platform truck", "Carro de plataforma", "Carrello a piattaforma",
                                                      "Chariot à plateau"),
               kw("Plattformwagen von oben: Ladefläche mit Schiebebügel links, geschoben nach rechts",
                  "Platform truck from above: load platform with the push handle on the left, pushed to the right",
                  "Carro de plataforma visto desde arriba: plataforma con asa de empuje a la izquierda",
                  "Carrello a piattaforma visto dall'alto: pianale con maniglione di spinta a sinistra",
                  "Chariot à plateau vu de dessus : plateau avec poignée de poussée à gauche"),
               more(kw("Plattformwagen, Transportwagen, Bühnenwagen, Rollwagen", "platform truck, platform trolley, hand truck, cart",
                       "carro, carretilla de plataforma", "carrello, carrello di trasporto", "chariot, chariot de manutention"), MC_KW),
               "Plattformwagen (SH-199; Visio: „Bühnenwagen“): 1,40 x 0,80 m, Ladefläche 1,21 x 0,80 m; der Schiebebügel (U-Form) links und\n"
               "die Ladefläche mit Fuge, die Bretter als Linien; die Lenkrollen liegen darunter (nicht gezeichnet).",
               1400, 800,
               filled=[(u_handle(g, 160, 40, 760, 40), "Schiebebügel"), (g.R(190, 0, 1400, 800), "Ladefläche")],
               lines=[(planks, "Bretter")])


def tool_trolley():
    g = G(900, 500)
    return obj("tool_trolley", "Tool trolley", kw("Werkzeugwagen", "Tool trolley", "Carro de herramientas", "Carrello portautensili", "Servante d'atelier"),
               kw("Werkzeugwagen von oben: Deckplatte mit Rand (Ablagewanne), vorn die Schubladenfronten, Schiebegriff links",
                  "Tool trolley from above: top with a raised edge (tray), drawer fronts at the front, push handle on the left",
                  "Carro de herramientas visto desde arriba: tapa con borde, frentes de cajones, asa a la izquierda",
                  "Carrello portautensili visto dall'alto: piano con bordo, frontali dei cassetti, maniglia a sinistra",
                  "Servante d'atelier vue de dessus : plateau à rebord, façades des tiroirs, poignée à gauche"),
               more(kw("Werkzeugwagen, Werkstattwagen, Fahrbarer Werkzeugschrank, Schubladen", "tool trolley, tool cart, mobile tool cabinet, roller cabinet",
                       "carro de herramientas, carro de taller", "carrello portautensili, carrello da officina", "servante, chariot d'atelier"), MC_KW),
               "Werkzeugwagen (SH-199; Visio: „Fahrbarer Werkzeugschrank“): 0,90 x 0,50 m; die Deckplatte mit Rand (die Ablagewanne als\n"
               "Loch), vorn die Schubladenfronten (übereinander, eine Front), links der Schiebegriff, nebeneinander mit Fugen; die Rollen\n"
               "liegen darunter.",
               900, 500,
               filled=[(u_handle(g, 120, 90, 410, 30), "Schiebegriff"), (g.R(145, 100, 900, 500, [g.box(185, 140, 860, 460)]), "Deckplatte mit Ablagewanne"),
                       (g.R(145, 0, 900, 75), "Schubladenfronten")])


def workshop_cabinet():
    g = G(1000, 500)
    return obj("workshop_cabinet", "Workshop cabinet", kw("Werkstattschrank", "Workshop cabinet", "Armario de taller", "Armadio da officina",
                                                          "Armoire d'atelier"),
               kw("Werkstattschrank (Stahlschrank mit zwei Türen) von oben: Deckplatte, vorn die Türen",
                  "Workshop cabinet (steel cabinet with two doors) from above: top, the doors at the front",
                  "Armario de taller metálico de dos puertas visto desde arriba", "Armadio da officina metallico a due ante visto dall'alto",
                  "Armoire d'atelier métallique à deux portes vue de dessus"),
               more(kw("Werkstattschrank, Stahlschrank, Standardschrank, Materialschrank", "workshop cabinet, steel cabinet, storage cabinet, locker",
                       "armario de taller, armario metálico", "armadio da officina, armadio metallico", "armoire d'atelier, armoire métallique"), MC_KW),
               "Werkstattschrank (SH-199; Visio: „Standardschrank“): 1,00 x 0,50 m; Deckplatte, vorn zwei Türen, nebeneinander mit Fugen\n"
               "wie die Schränke von JD31.",
               1000, 500,
               filled=[(g.R(0, 120, 1000, 500), "Korpus (Deckplatte)"), (g.R(0, 0, 480, 80), "Türen"), (g.R(520, 0, 1000, 80), None)])


def fire_extinguisher():
    g = G(190, 190)
    cx, cy, r, rh, b, xe, j = 105, 105, 80, 24, 11, 160, 10    # bottle, valve head, half the lever, its end, the joint
    rk, s = rh + j, b + j
    xh, xk = cx + math.sqrt(rh * rh - b * b), cx + math.sqrt(rk * rk - s * s)
    bottle = g.ring(cx, cy, r) + g.outline((xk, cy + s), [(xe + j, cy + s), (xe + j, cy - s), (xk, cy - s), (xk, cy + s, cx - rk, cy)])
    head = g.outline((xh, cy + b), [(xe, cy + b), (xe, cy - b), (xh, cy - b), (xh, cy + b, cx - rh, cy)])
    return obj("fire_extinguisher", "Fire extinguisher", kw("Feuerlöscher", "Fire extinguisher", "Extintor", "Estintore", "Extincteur"),
               kw("Feuerlöscher auf dem Boden von oben: Flasche, Ventilkopf mit Griff, Schlauch mit Löschpistole",
                  "Fire extinguisher standing on the floor, from above: cylinder, valve head with handle, hose with nozzle",
                  "Extintor de pie visto desde arriba: botella, cabezal con maneta, manguera con boquilla",
                  "Estintore a terra visto dall'alto: bombola, valvola con maniglia, tubo con erogatore",
                  "Extincteur posé au sol vu de dessus : corps, tête avec poignée, tuyau avec lance"),
               more(kw("Feuerlöscher, Handfeuerlöscher, Brandschutz", "fire extinguisher, portable extinguisher, fire protection", "extintor, protección contra incendios",
                       "estintore, antincendio", "extincteur, protection incendie"), MC_KW),
               "Feuerlöscher (SH-199): 6-kg-Löscher, Flasche Ø 160 mm, von oben auf dem Boden stehend (Feld 0,19 x 0,19 m); der runde\n"
               "Ventilkopf (Ø 48 mm) mit Griff und Hebel nach rechts in einer Aussparung der Flasche in Schlüssellochform (Fuge 1 cm),\n"
               "vorn links die Löschpistole in der Halterung, der Schlauch als Linie; Farben aus dem Design (kein festes Rot: ein Ding in\n"
               "echter Größe, kein Plansymbol). Deutung: Griff und Hebel innerhalb der Flasche (in Wirklichkeit ragen sie etwas über).",
               190, 190,
               filled=[(bottle, "Flasche mit Aussparung"), (head, "Ventilkopf mit Griff und Hebel"), (g.R(0, 0, 40, 40), "Löschpistole")],
               lines=[(g.path([(88, 88), (50, 70), (30, 40)]), "Schlauch")])


SYMBOLS = [engine_lathe(), horizontal_band_saw(), vertical_band_saw(), circular_saw(), turret_mill(), vertical_mill(), horizontal_mill(),
           surface_grinder(), shaper(), press_brake(), guillotine_shear(), slip_roll(), bench_drill(), tig_welder(), mig_welder(), generator(),
           platform_truck(), tool_trolley(), workshop_cabinet(), fire_extinguisher()]

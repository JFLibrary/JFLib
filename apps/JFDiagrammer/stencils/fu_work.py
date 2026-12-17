#!/usr/bin/env python3
# fu_work.py -- (JD46) workspaces (SH-161 Arbeitsbereiche): workstations with panels, panels, storage, in top
# view, real size; written by make_furnishing.py.  Own drawings in the look of the P2 furniture
# (fu_common.py); corner tops, pedestal and file cabinet are copies of the P2 office furniture.
#
# Panels are 60 mm thick surfaces; desks inside a workstation keep a joint to the panels.

from fu_common import Piece, fronts
from fu_interior import at, arc
from make_furniture import kw
from plans_common import moveto, lineto

P = 60  # panel thickness (mm)


def l_workstation():
    m = Piece("l_workstation", "L-shaped workstation",
              kw("L-förmiger Arbeitsplatz", "L-shaped workstation", "Puesto de trabajo en L", "Postazione a L", "Poste de travail en L"),
              kw("Arbeitsplatz mit Winkeltisch und Stellwänden hinten und links in Draufsicht, maßstäblich; die Größe steht in den Shape-Daten.",
                 "Workstation with an L-shaped desk and panels behind and on the left in top view, to scale; the size is in the shape data.",
                 "Puesto de trabajo con mesa en L y paneles detrás y a la izquierda en planta, a escala; el tamaño está en los datos de la forma.",
                 "Postazione con scrivania a L e pannelli dietro e a sinistra in pianta, in scala; le dimensioni sono nei dati della forma.",
                 "Poste de travail avec bureau en L et cloisons derrière et à gauche vu de dessus, à l'échelle ; la taille est dans les données de la forme."),
              kw("L-förmiger Arbeitsplatz, Arbeitsplatz, Winkeltisch, Stellwand, Büro", "L-shaped workstation, workstation, L desk, panel, office",
                 "puesto de trabajo en L, mesa en L, panel, oficina", "postazione a L, scrivania a L, pannello, ufficio",
                 "poste de travail en L, bureau en L, cloison, bureau"),
              "L-förmiger Arbeitsplatz (SH-161): Stellwände hinten und links (60 mm), darin der Winkeltisch (80 cm tief hinten,\n"
              "70 cm links), je eine Fuge.", 1700, 1600)
    m.box(0, (1600 - P, .5), 1700, 1600, comment="Stellwände")
    m.box(0, 0, P, (1600 - P, -.5))
    m.area(m.poly([((P, 1), 0), (760, 0), (760, 740), (1700, 740), (1700, (1600 - P, -1)), ((P, 1), (1600 - P, -1))]), comment="Winkeltisch")
    return m


def cubicle():
    m = Piece("cubicle", "Cubicle", kw("Würfelförmiger Arbeitsplatz", "Cubicle", "Cubículo", "Postazione a box", "Box de travail"),
              kw("Arbeitsplatz mit Stellwänden ringsum und Eingang vorn rechts, darin ein Winkeltisch; in Draufsicht, maßstäblich.",
                 "Workstation with panels all around and the entrance front right, an L-shaped desk inside; in top view, to scale.",
                 "Puesto de trabajo con paneles alrededor y la entrada delante a la derecha, dentro una mesa en L; en planta, a escala.",
                 "Postazione con pannelli tutt'intorno e l'ingresso davanti a destra, dentro una scrivania a L; in pianta, in scala.",
                 "Poste de travail entouré de cloisons, l'entrée devant à droite, un bureau en L à l'intérieur ; vu de dessus, à l'échelle."),
              kw("Würfelförmiger Arbeitsplatz, Kabine, Box, Arbeitsplatz, Stellwand, Großraumbüro", "cubicle, workstation, panel, open-plan office, office",
                 "cubículo, puesto de trabajo, panel, oficina abierta", "postazione a box, cubicolo, pannello, open space",
                 "box de travail, poste de travail, cloison, open space"),
              "Würfelförmiger Arbeitsplatz (SH-161): Stellwände hinten, links, rechts und vorn links (Eingang vorn rechts, 90 cm),\n"
              "darin der Winkeltisch an der Rückwand und links, je eine Fuge.", 1800, 1800)
    m.box(0, (1800 - P, .5), 1800, 1800, comment="Stellwände")
    m.box(0, 0, P, (1800 - P, -.5))
    m.box(1800 - P, 0, 1800, (1800 - P, -.5))
    m.box((P, .5), 0, 840, P)
    m.area(m.poly([((P, 1), (P, 1)), (760, (P, 1)), (760, 1000), ((1800 - P, -1), 1000), ((1800 - P, -1), (1800 - P, -1)),
                   ((P, 1), (1800 - P, -1))]), comment="Winkeltisch")
    return m


def panel():
    m = Piece("panel", "Panel", kw("Trennwand", "Panel", "Panel divisorio", "Pannello divisorio", "Cloison"),
              kw("Gerade Stellwand (60 mm) in Draufsicht, maßstäblich; Länge und Dicke stehen in den Shape-Daten.",
                 "Straight office panel (60 mm) in top view, to scale; length and thickness are in the shape data.",
                 "Panel divisorio recto (60 mm) en planta, a escala; longitud y espesor están en los datos de la forma.",
                 "Pannello divisorio diritto (60 mm) in pianta, in scala; lunghezza e spessore sono nei dati della forma.",
                 "Cloison droite (60 mm) vue de dessus, à l'échelle ; longueur et épaisseur sont dans les données de la forme."),
              kw("Trennwand, Stellwand, Raumteiler, Paneel, Büro", "panel, partition, screen, divider, office",
                 "panel, mampara, separador, oficina", "pannello, divisorio, separè, ufficio", "cloison, panneau, séparation, bureau"),
              "Trennwand (SH-161): eine Fläche, Länge = Width, Dicke = Height.", 1200, P, size=("Length", "Thickness"))
    m.box(0, 0, 1200, P)
    return m


def lateral_file():
    m = Piece("lateral_file", "Lateral file", kw("Breite Hängeablage", "Lateral file", "Archivador lateral", "Classificatore orizzontale",
                                                  "Classeur à tiroirs latéraux"),
              kw("Breiter Hängeregisterschrank in Draufsicht, maßstäblich: Deckplatte, vorn die Schubladenfront.",
                 "Lateral file cabinet in top view, to scale: top, the drawer front in front.",
                 "Archivador lateral en planta, a escala: tapa, delante el frente del cajón.",
                 "Classificatore orizzontale in pianta, in scala: piano, davanti il frontale del cassetto.",
                 "Classeur à tiroirs latéraux vu de dessus, à l'échelle : dessus, devant la façade du tiroir."),
              kw("Breite Hängeablage, Hängeregister, Aktenschrank, Ablage, Büro", "lateral file, file cabinet, hanging files, storage, office",
                 "archivador lateral, archivador, carpetas colgantes, oficina", "classificatore, cartelle sospese, archivio, ufficio",
                 "classeur, dossiers suspendus, rangement, bureau"),
              "Breite Hängeablage (SH-161): Deckplatte, vorn die Schubladenfront (eine Fuge).", 1000, 500)
    m.box(0, (90, .5), 1000, 500, comment="Deckplatte")
    m.box(0, 0, 1000, (90, -.5), comment="Schubladenfront")
    return m


def straight_workstation():
    m = Piece("straight_workstation", "Straight workstation",
              kw("Gerader Arbeitsplatz", "Straight workstation", "Puesto de trabajo recto", "Postazione lineare", "Poste de travail droit"),
              kw("Arbeitsplatz mit geradem Tisch und Stellwänden hinten und links in Draufsicht, maßstäblich; die Größe steht in den Shape-Daten.",
                 "Workstation with a straight desk and panels behind and on the left in top view, to scale; the size is in the shape data.",
                 "Puesto de trabajo con mesa recta y paneles detrás y a la izquierda en planta, a escala; el tamaño está en los datos de la forma.",
                 "Postazione con scrivania diritta e pannelli dietro e a sinistra in pianta, in scala; le dimensioni sono nei dati della forma.",
                 "Poste de travail avec bureau droit et cloisons derrière et à gauche vu de dessus, à l'échelle ; la taille est dans les données de la forme."),
              kw("Gerader Arbeitsplatz, Arbeitsplatz, Schreibtisch, Stellwand, Großraumbüro, Büro",
                 "straight workstation, workstation, desk, panel, open-plan office, office",
                 "puesto de trabajo recto, puesto de trabajo, escritorio, panel, oficina",
                 "postazione lineare, postazione, scrivania, pannello, ufficio",
                 "poste de travail droit, poste de travail, bureau, cloison, open space"),
              "Gerader Arbeitsplatz (SH-161): Stellwände hinten und links (60 mm), davor der gerade Tisch, je eine Fuge.", 1600, 900)
    m.box(0, (900 - P, .5), 1600, 900, comment="Stellwände")
    m.box(0, 0, P, (900 - P, -.5))
    m.box((P, 1), 0, 1600, (900 - P, -1), comment="Tisch")
    return m


def l_workstation_2():
    m = Piece("l_workstation_2", "L-shaped workstation 2",
              kw("L-förmiger Arbeitsplatz 2", "L-shaped workstation 2", "Puesto de trabajo en L 2", "Postazione a L 2", "Poste de travail en L 2"),
              kw("Arbeitsplatz mit Winkeltisch und Stellwänden hinten und rechts (gespiegelt) in Draufsicht, maßstäblich; die Größe steht in den Shape-Daten.",
                 "Workstation with an L-shaped desk and panels behind and on the right (mirrored) in top view, to scale; the size is in the shape data.",
                 "Puesto de trabajo con mesa en L y paneles detrás y a la derecha (en espejo) en planta, a escala; el tamaño está en los datos de la forma.",
                 "Postazione con scrivania a L e pannelli dietro e a destra (speculare) in pianta, in scala; le dimensioni sono nei dati della forma.",
                 "Poste de travail avec bureau en L et cloisons derrière et à droite (en miroir) vu de dessus, à l'échelle ; la taille est dans les données de la forme."),
              kw("L-förmiger Arbeitsplatz, Arbeitsplatz, Winkeltisch, Stellwand, gespiegelt, Büro",
                 "L-shaped workstation, workstation, L desk, panel, mirrored, office",
                 "puesto de trabajo en L, mesa en L, panel, en espejo, oficina", "postazione a L, scrivania a L, pannello, speculare, ufficio",
                 "poste de travail en L, bureau en L, cloison, en miroir, bureau"),
              "L-förmiger Arbeitsplatz 2 (SH-161, Visio: „L-förmiger Arbeitsplatz (2)“): der erste gespiegelt, Stellwände hinten\n"
              "und rechts (60 mm), darin der Winkeltisch (80 cm tief hinten, 70 cm rechts), je eine Fuge.", 1700, 1600)
    m.box(0, (1600 - P, .5), 1700, 1600, comment="Stellwände")
    m.box(1700 - P, 0, 1700, (1600 - P, -.5))
    m.area(m.poly([((1700 - P, -1), 0), (940, 0), (940, 740), (0, 740), (0, (1600 - P, -1)), ((1700 - P, -1), (1600 - P, -1))]),
           comment="Winkeltisch")
    return m


def round_workstation():
    m = Piece("round_workstation", "Curved workstation",
              kw("Runder Arbeitsplatz", "Curved workstation", "Puesto de trabajo curvo", "Postazione curva", "Poste de travail arrondi"),
              kw("Arbeitsplatz mit gebogenem Tisch (Viertelkreis) und gebogener Stellwand dahinter in Draufsicht, maßstäblich; man sitzt rechts unten; die Größe steht in den Shape-Daten.",
                 "Workstation with a curved desk (a quarter circle) and a curved panel behind it in top view, to scale; one sits at the bottom right; the size is in the shape data.",
                 "Puesto de trabajo con mesa curva (un cuarto de círculo) y panel curvo detrás en planta, a escala; se sienta abajo a la derecha; el tamaño está en los datos de la forma.",
                 "Postazione con scrivania curva (un quarto di cerchio) e pannello curvo dietro in pianta, in scala; si siede in basso a destra; le dimensioni sono nei dati della forma.",
                 "Poste de travail avec bureau courbe (un quart de cercle) et cloison courbe derrière vu de dessus, à l'échelle ; on s'assoit en bas à droite ; la taille est dans les données de la forme."),
              kw("Kreisförmiger Arbeitsplatz, runder Arbeitsplatz, Bogentisch, gebogene Stellwand, Arbeitsplatz, Büro",
                 "curved workstation, round workstation, circular workstation, curved desk, curved panel, office",
                 "puesto de trabajo curvo, puesto circular, mesa curva, panel curvo, oficina",
                 "postazione curva, postazione circolare, scrivania curva, pannello curvo, ufficio",
                 "poste de travail arrondi, poste circulaire, bureau courbe, cloison courbe, bureau"),
              "Runder Arbeitsplatz (SH-161, Visio: „Kreisförmiger Arbeitsplatz“; Deutung: Viertelkreis um die Ecke rechts unten,\n"
              "dort sitzt man, wie die runde Eckplatte): außen die gebogene Stellwand (60 mm), innen der gebogene Tisch\n"
              "(Radien 80 bis 154 cm), eine Fuge.", 1600, 1600)
    o = (1600, 0)
    m.area([moveto(*m.P(0, 0)), lineto(*m.P(P, 0))] + arc(m, *o, 1600 - P, 1600 - P, 180, 90)
           + [lineto(*m.P(1600, 1600))] + arc(m, *o, 1600, 1600, 90, 180), comment="Stellwand")
    m.area([moveto(*at(m, *o, 800, 800, 180)), lineto(*at(m, *o, 1600 - P, 1600 - P, 180, -1))]
           + arc(m, *o, 1600 - P, 1600 - P, 180, 90, -1) + [lineto(*at(m, *o, 800, 800, 90))] + arc(m, *o, 800, 800, 90, 180),
           comment="Tisch")
    return m


def u_workstation():
    m = Piece("u_workstation", "U-shaped workstation",
              kw("U-förmiger Arbeitsplatz", "U-shaped workstation", "Puesto de trabajo en U", "Postazione a U", "Poste de travail en U"),
              kw("Arbeitsplatz mit U-förmigem Tisch und Stellwänden an drei Seiten in Draufsicht, maßstäblich; die Größe steht in den Shape-Daten.",
                 "Workstation with a U-shaped desk and panels on three sides in top view, to scale; the size is in the shape data.",
                 "Puesto de trabajo con mesa en U y paneles en tres lados en planta, a escala; el tamaño está en los datos de la forma.",
                 "Postazione con scrivania a U e pannelli su tre lati in pianta, in scala; le dimensioni sono nei dati della forma.",
                 "Poste de travail avec bureau en U et cloisons sur trois côtés vu de dessus, à l'échelle ; la taille est dans les données de la forme."),
              kw("U-förmiger Arbeitsplatz, Arbeitsplatz, U-Tisch, Stellwand, Großraumbüro, Büro",
                 "U-shaped workstation, workstation, U desk, panel, open-plan office, office",
                 "puesto de trabajo en U, mesa en U, panel, oficina abierta, oficina",
                 "postazione a U, scrivania a U, pannello, open space, ufficio",
                 "poste de travail en U, bureau en U, cloison, open space, bureau"),
              "U-förmiger Arbeitsplatz (SH-161): Stellwände hinten, links und rechts (60 mm), darin der U-Tisch (hinten 74 cm\n"
              "tief, die Schenkel 60 cm, innen 68 cm frei), je eine Fuge.", 2000, 1800)
    m.box(0, (1800 - P, .5), 2000, 1800, comment="Stellwände")
    m.box(0, 0, P, (1800 - P, -.5))
    m.box(2000 - P, 0, 2000, (1800 - P, -.5))
    m.area(m.poly([((P, 1), 0), (660, 0), (660, 1000), (1340, 1000), (1340, 0), ((2000 - P, -1), 0), ((2000 - P, -1), (1800 - P, -1)),
                   ((P, 1), (1800 - P, -1))]), comment="U-Tisch")
    return m


def compartment():
    m = Piece("compartment", "Compartment", kw("Abteil", "Compartment", "Compartimento", "Scomparto", "Compartiment"),
              kw("Abteil aus Stellwänden ringsum mit dem Eingang vorn in der Mitte, ohne Möbel, in Draufsicht, maßstäblich; die Größe steht in den Shape-Daten.",
                 "Compartment of panels all around with the entrance in the middle of the front, without furniture, in top view, to scale; the size is in the shape data.",
                 "Compartimento de paneles alrededor con la entrada en el centro del frente, sin muebles, en planta, a escala; el tamaño está en los datos de la forma.",
                 "Scomparto di pannelli tutt'intorno con l'ingresso al centro del lato anteriore, senza mobili, in pianta, in scala; le dimensioni sono nei dati della forma.",
                 "Compartiment de cloisons tout autour avec l'entrée au milieu de la façade, sans mobilier, vu de dessus, à l'échelle ; la taille est dans les données de la forme."),
              kw("Abteil, Arbeitsabteil, Kabine, Stellwände, Großraumbüro, Büro",
                 "compartment, enclosure, booth, panels, open-plan office, office",
                 "compartimento, cabina, recinto, paneles, oficina abierta, oficina",
                 "scomparto, box, cabina, pannelli, open space, ufficio",
                 "compartiment, cabine, enceinte, cloisons, open space, bureau"),
              "Abteil (SH-161; Deutung: Stellwände ringsum ohne Möbel, zum Einrichten): Stellwände (60 mm) hinten, links und\n"
              "rechts, vorn zwei Stücke mit dem Eingang (90 cm) in der Mitte, je eine Fuge.", 2400, 2400)
    m.box(0, (2400 - P, .5), 2400, 2400, comment="Stellwände")
    m.box(0, 0, P, (2400 - P, -.5))
    m.box(2400 - P, 0, 2400, (2400 - P, -.5))
    m.box((P, .5), 0, 750, P)
    m.box(1650, 0, (2400 - P, -.5), P)
    return m


def curved_panel():
    m = Piece("curved_panel", "Curved panel",
              kw("Trennwand, gebogen", "Curved panel", "Panel divisorio curvo", "Pannello divisorio curvo", "Cloison courbe"),
              kw("Gebogene Stellwand (Viertelkreis, innen 60 cm Radius, 60 mm dick) in Draufsicht, maßstäblich.",
                 "Curved office panel (a quarter circle, 60 cm inner radius, 60 mm thick) in top view, to scale.",
                 "Panel divisorio curvo (un cuarto de círculo, radio interior 60 cm, 60 mm de espesor) en planta, a escala.",
                 "Pannello divisorio curvo (un quarto di cerchio, raggio interno 60 cm, spessore 60 mm) in pianta, in scala.",
                 "Cloison courbe (un quart de cercle, rayon intérieur 60 cm, 60 mm d'épaisseur) vue de dessus, à l'échelle."),
              kw("Trennwand, gebogene Trennwand, Stellwand, Bogenwand, Raumteiler, Büro",
                 "curved panel, panel, partition, curved screen, divider, office",
                 "panel curvo, panel, mampara, separador, oficina", "pannello curvo, pannello, divisorio, separè, ufficio",
                 "cloison courbe, cloison, panneau, séparation, bureau"),
              "Trennwand, gebogen (SH-161): ein Viertelring (innen Radius 60 cm, 60 mm dick) um die Ecke rechts unten wie\n"
              "beim runden Arbeitsplatz; feste Größe.", 600 + P, 600 + P, size=None)
    o = (600 + P, 0)
    m.area([moveto(*m.P(0, 0)), lineto(*m.P(P, 0))] + arc(m, *o, 600, 600, 180, 90)
           + [lineto(*m.P(600 + P, 600 + P))] + arc(m, *o, 600 + P, 600 + P, 90, 180))
    return m


def work_island():
    c0, c1 = 1600 - P / 2, 1600 + P / 2
    m = Piece("work_island", "Workstation cluster",
              kw("Arbeitsinsel", "Workstation cluster", "Isla de trabajo", "Isola di lavoro", "Îlot de travail"),
              kw("Vier Arbeitsplätze um ein Kreuz aus Stellwänden in Draufsicht, maßstäblich: ein Winkeltisch in jedem Viertel, man sitzt außen in der Ecke; die Größe steht in den Shape-Daten.",
                 "Four workstations around a cross of panels in top view, to scale: an L-shaped desk in each quarter, one sits in the outer corner; the size is in the shape data.",
                 "Cuatro puestos de trabajo alrededor de una cruz de paneles en planta, a escala: una mesa en L en cada cuarto, se sienta en la esquina exterior; el tamaño está en los datos de la forma.",
                 "Quattro postazioni intorno a una croce di pannelli in pianta, in scala: una scrivania a L in ogni quarto, ci si siede nell'angolo esterno; le dimensioni sono nei dati della forma.",
                 "Quatre postes de travail autour d'une croix de cloisons vus de dessus, à l'échelle : un bureau en L dans chaque quart, on s'assoit dans le coin extérieur ; la taille est dans les données de la forme."),
              kw("Arbeitsinsel, Arbeitsplatzgruppe, Vierergruppe, Stellwand, Großraumbüro, Büro",
                 "workstation cluster, work island, pod, desk cluster, panel, open-plan office",
                 "isla de trabajo, grupo de puestos, panel, oficina abierta, oficina",
                 "isola di lavoro, gruppo di postazioni, pannello, open space, ufficio",
                 "îlot de travail, groupe de postes, cloison, open space, bureau"),
              "Arbeitsinsel (SH-161): Kreuz aus Stellwänden (60 mm, die waagrechte durchgehend), in jedem Viertel ein Winkeltisch\n"
              "(80 cm tief an der waagrechten, 70 cm an der senkrechten Wand), man sitzt außen in der Ecke, je eine Fuge.", 3200, 3200)
    m.box(0, c0, 3200, c1, comment="Stellwand-Kreuz")
    m.box(c0, (c1, 1), c1, 3200)
    m.box(c0, 0, c1, (c0, -1))
    def mirror(v, s):
        if s > 0:
            return v
        return (3200 - v[0], -v[1]) if isinstance(v, tuple) else 3200 - v
    desk = [((c1, 1), (c1, 1)), (3200, (c1, 1)), (3200, c1 + 800), (c1 + 700, c1 + 800), (c1 + 700, 3200), ((c1, 1), 3200)]
    for i, (sx, sy) in enumerate(((1, 1), (-1, 1), (-1, -1), (1, -1))):
        m.area(m.poly([(mirror(x, sx), mirror(y, sy)) for x, y in desk]), comment="Winkeltische" if i == 0 else None)
    return m


def open_shelf():
    w, d, s, b = 800, 400, 30, 50  # width, depth, sides, back
    xs = [s + (w - 4 * s) / 3 * i + s * i for i in range(4)]  # the left edges of the bays (and of the right side)
    m = Piece("open_shelf", "Open shelf", kw("Offenes Regal", "Open shelf", "Estantería abierta", "Scaffale aperto", "Étagère ouverte"),
              kw("Offenes Regal mit drei Fächern in Draufsicht, maßstäblich: Korpus mit Rückwand und Seiten, in den Fächern die Böden, offen nach vorn; die Größe steht in den Shape-Daten.",
                 "Open shelving with three bays in top view, to scale: carcass with back and sides, the shelves in the bays, open to the front; the size is in the shape data.",
                 "Estantería abierta de tres huecos en planta, a escala: cuerpo con trasera y laterales, en los huecos los estantes, abiertos por delante; el tamaño está en los datos de la forma.",
                 "Scaffale aperto a tre vani in pianta, in scala: struttura con schienale e fianchi, nei vani i ripiani, aperti davanti; le dimensioni sono nei dati della forma.",
                 "Étagère ouverte à trois compartiments vue de dessus, à l'échelle : caisson avec fond et côtés, dans les compartiments les tablettes, ouvertes vers l'avant ; la taille est dans les données de la forme."),
              kw("Offenes Regal, Regal, Bücherregal, Aktenregal, Ablage, Büro",
                 "open shelf, open shelving, shelf, bookshelf, storage, office",
                 "estantería abierta, estantería, estante, archivo, oficina", "scaffale aperto, scaffale, libreria, archivio, ufficio",
                 "étagère ouverte, étagère, rayonnage, rangement, bureau"),
              "Offenes Regal (SH-161): Rückwand und vier Seiten als ein Kamm, in den drei Fächern die Böden (offen nach vorn),\n"
              "je eine Fuge.", w, d)
    comb = [(0, 0)]
    for x in xs[:3]:
        comb += [(x, 0), (x, d - b), (x + (w - 4 * s) / 3, d - b), (x + (w - 4 * s) / 3, 0)]
    comb += [(w, 0), (w, d), (0, d)]
    m.area(m.poly(comb), comment="Korpus")
    for i, x in enumerate(xs[:3]):
        m.box((x, 1), 0, (x + (w - 4 * s) / 3, -1), (d - b, -1), comment="Böden" if i == 0 else None)
    return m

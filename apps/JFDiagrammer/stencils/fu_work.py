#!/usr/bin/env python3
# fu_work.py -- (JD46) workspaces (SH-161 Arbeitsbereiche): workstations with panels, panels, storage, in top
# view, real size; written by make_furnishing.py.  Own drawings in the look of the P2 furniture
# (fu_common.py); corner tops, pedestal and file cabinet are copies of the P2 office furniture.
#
# Panels are 60 mm thick surfaces; desks inside a workstation keep a joint to the panels.

from fu_common import Piece, fronts
from make_furniture import kw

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

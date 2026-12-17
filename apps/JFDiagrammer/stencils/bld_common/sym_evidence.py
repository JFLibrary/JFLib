# sym_evidence.py -- (JD45) SH-167 Beweismittel (Visio: Beweis), first part (the probe sheet): the numbered
# evidence marker, a pistol, a knife, footprints, a body outline, a blood pool and the camera position, for
# crime scene sketches.  Things in real size (master pages 1:50: on a sketch of 1:50 a pistol is 4 mm long,
# as it is); the marker and the camera position in paper size, so they stay readable.  Own plain
# silhouettes (no weapon in detail): one surface each, holes for openings (the trigger guard).

from common import (kw, more, obj, paper, real, symbol_text_below, props, prop, q, P, R, C, E, F, path, box, mirrored, rotated, arc_pts,
                    ellipse, moveto, lineto, W, H, add_user, part_fill, LIGHT)

EV_KW = kw("Tatort, Tatortskizze, Spurensicherung, Beweis, Beweismittel", "crime scene, crime scene sketch, forensics, evidence",
           "escena del crimen, croquis, pruebas, policía científica", "scena del crimine, schizzo, prove, rilievi",
           "scène de crime, croquis, preuves, police scientifique")


def marker():
    m = paper("evidence_marker", "Evidence marker", kw("Spurenmarke", "Evidence marker", "Marcador de prueba", "Segnaprove", "Cavalier de preuve"),
              kw("Nummerierte Spurenmarke (Aufsteller): die Nummer in den Shape-Daten; in Papiergröße.",
                 "Numbered evidence marker (tent): the number in the shape data; in paper size.",
                 "Marcador de prueba numerado: el número en los datos; a tamaño de papel.",
                 "Segnaprove numerato: il numero nei dati; in dimensione carta.",
                 "Cavalier de preuve numéroté : le numéro dans les données ; en taille papier."),
              more(kw("Spurenmarke, Nummer, Aufsteller, Markierung", "evidence marker, number, tent, marker", "marcador, número", "segnaprove, numero",
                      "cavalier, numéro, repère"), EV_KW),
              "Spurenmarke (SH-167): Aufsteller von vorn (Trapez) in der Variantenfarbe, die Nummer als Feld darin.", w=7, h=7,
              text=kw("{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}"),
              points=[("Width*0.5", "0"), ("Width*0.5", "Height*0.5")])
    m.cells(QuickStyleFillColor="100", FillForegnd="THEMEGUARD(THEMEVAL(QuickStyleFillColor))", FillBkgnd="FillForegnd",
            QuickStyleFontMatrix="100", TxtPinX="Width*0.5", TxtPinY="Height*0.42", TxtWidth="Width", TxtHeight="Height*0.6",
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", VerticalAlign="1",
            LeftMargin="0 pt", RightMargin="0 pt", TopMargin="0 pt", BottomMargin="0 pt")
    m.chars([{"Size": "8 pt", "Style": "1", "Color": LIGHT}])
    m.paras([{"HorzAlign": "1"}])
    props(m, [prop("Number", 0, kw("Nummer", "Number", "Número", "Numero", "Numéro"),
                   kw("Nummer der Spur", "Number of the trace", "Número de la prueba", "Numero della prova", "Numéro de la trace"), value=q("1"))])
    m.fields([{"value": "Prop.Number", "type": 0, "format": q("@")}])
    m.geom(P([(0.0, 0.0), (1.0, 0.0), (0.8, 0.86), (0.2, 0.86)]), comment="Aufsteller")
    return m


def pistol():
    body = [(0.0, 0.98), (1.0, 0.98), (1.0, 0.64), (0.9, 0.64), (0.96, 0.06), (0.7, 0.02), (0.66, 0.42), (0.52, 0.42), (0.48, 0.64),
            (0.0, 0.64)]
    return obj("pistol", "Pistol", kw("Pistole", "Pistol", "Pistola", "Pistola", "Pistolet"),
               kw("Pistole von der Seite (Umriss)", "Pistol from the side (outline)", "Pistola de lado (silueta)", "Pistola di lato (sagoma)",
                  "Pistolet de profil (silhouette)"),
               more(kw("Pistole, Schusswaffe, Waffe", "pistol, handgun, firearm, weapon", "pistola, arma de fuego, arma", "pistola, arma da fuoco",
                       "pistolet, arme à feu, arme"), EV_KW),
               "Pistole (SH-167): 20 x 14 cm, Umriss als eine Fläche mit dem Abzugsbügel als Loch.", 200, 140,
               filled=[(P(body, [box(0.55, 0.47, 0.64, 0.6)]), "Pistole mit Abzugsbügel")])


def knife():
    return obj("knife", "Knife", kw("Großes Messer", "Large knife", "Cuchillo grande", "Coltello grande", "Grand couteau"),
               kw("Großes Messer mit breiter Klinge (Griff und Klinge)", "Large knife with a broad blade (handle and blade)",
                  "Cuchillo grande de hoja ancha (mango y hoja)", "Coltello grande a lama larga (manico e lama)",
                  "Grand couteau à lame large (manche et lame)"),
               more(kw("großes Messer, Messer, Stichwaffe", "large knife, knife, blade, edged weapon", "cuchillo grande, cuchillo, hoja, arma blanca",
                       "coltello grande, coltello, lama, arma bianca", "grand couteau, couteau, lame, arme blanche"), EV_KW),
               "Großes Messer (SH-167): 25 x 3 cm, Griff und Klinge nebeneinander mit Fuge, die Klinge mit Spitze oben rechts.", 250, 30,
               filled=[(R(0.0, 0.15, 0.38, 0.85), "Griff"), (P([(0.4, 0.15), (0.84, 0.15), (1.0, 0.85), (0.4, 0.85)]), "Klinge")])


def sole(x0, y0, x1, y1, left):
    """a shoe print in the box x0..x1, y0..y1 (toe up): forefoot and heel with a gap"""
    w, h = x1 - x0, y1 - y0

    def pt(u, v):
        u = u if left else 1 - u
        return (x0 + u * w, y0 + v * h)
    fore = [pt(0.1, 0.42), pt(0.9, 0.42), pt(1.0, 0.7), pt(0.85, 0.96), pt(0.4, 1.0), pt(0.08, 0.82), pt(0.0, 0.6)]
    heel = [pt(0.2, 0.0), pt(0.8, 0.0), pt(0.9, 0.12), pt(0.88, 0.34), pt(0.16, 0.34), pt(0.1, 0.12)]
    return [(P(fore), None), (P(heel), None)]


def footprints():
    pieces = sole(0.0, 0.0, 0.36, 0.78, True) + sole(0.64, 0.22, 1.0, 1.0, False)
    pieces[0] = (pieces[0][0], "linker Schuh: Ballen und Absatz")
    pieces[2] = (pieces[2][0], "rechter Schuh, einen halben Schritt voraus")
    return obj("footprints", "Footprints", kw("Schuhspuren Mann", "Male footprints", "Huellas de hombre", "Impronte da uomo", "Empreintes d'homme"),
               kw("Schuhspuren eines Mannes, ein Paar (Spitze oben)", "Footprints of a man's shoes, a pair (toe up)",
                  "Huellas de zapatos de hombre, un par", "Impronte di scarpe da uomo, un paio", "Empreintes de chaussures d'homme, une paire"),
               more(kw("Schuhspur, Fußspur, Abdruck, Herrenschuh", "footprint, shoe print, track, men's shoe",
                       "huella, pisada, rastro, hombre", "impronta, orma, traccia, uomo", "empreinte, trace de pas, homme"), EV_KW),
               "Schuhspuren Mann (SH-167): 30 x 37 cm, zwei Sohlen aus Ballen und Absatz, die rechte einen halben Schritt voraus.", 300, 370,
               filled=pieces)


def body_outline():
    # lying along x (head at the right, y across): neck, the raised arm, the side, a leg, the other leg, the
    # side with the arm along it, back to the neck
    pts = [(0.865, 0.56), (0.83, 0.66), (0.78, 0.7), (0.7, 0.86), (0.64, 0.94), (0.6, 0.93), (0.62, 0.86), (0.7, 0.68), (0.68, 0.64),
           (0.56, 0.62), (0.5, 0.64), (0.3, 0.68), (0.06, 0.7), (0.02, 0.64), (0.05, 0.58), (0.3, 0.56), (0.47, 0.51),
           (0.3, 0.46), (0.07, 0.42), (0.03, 0.36), (0.07, 0.31), (0.3, 0.33), (0.5, 0.36), (0.56, 0.38), (0.6, 0.27), (0.52, 0.22),
           (0.55, 0.17), (0.65, 0.23), (0.7, 0.33), (0.78, 0.3), (0.83, 0.34), (0.865, 0.44)]
    rows = path(pts + [pts[0]])
    return obj("body_outline", "Body outline", kw("Körperumriss", "Body outline", "Silueta del cuerpo", "Sagoma del corpo", "Silhouette du corps"),
               kw("Umriss einer liegenden Person (Linie)", "Outline of a lying person (line)", "Silueta de una persona tendida", "Sagoma di una persona distesa",
                  "Silhouette d'une personne allongée"),
               more(kw("Körperumriss, Umriss, Person, Leiche, Opfer", "body outline, outline, person, body, victim", "silueta, cuerpo, víctima",
                       "sagoma, corpo, vittima", "silhouette, corps, victime"), EV_KW),
               "Körperumriss (SH-167): 1,80 x 0,90 m, liegend (Kopf rechts, ein Arm neben dem Kopf, einer am Körper), nur die\n"
               "Umrisslinie wie mit Kreide, der Kopf als Ellipse.",
               1800, 900, lines=[(rows, "Umriss"), (E(0.92, 0.5, 0.055, 0.11), "Kopf")])


def blood_pool():
    pts = [(0.5, 0.0), (0.72, 0.06), (0.9, 0.2), (1.0, 0.45), (0.92, 0.7), (0.78, 0.92), (0.52, 1.0), (0.3, 0.9), (0.1, 0.78), (0.0, 0.52),
           (0.08, 0.26), (0.26, 0.08)]
    return obj("blood_pool", "Blood pool", kw("Blutlache", "Blood pool", "Charco de sangre", "Pozza di sangue", "Flaque de sang"),
               kw("Blutlache (Fläche)", "Blood pool (area)", "Charco de sangre (superficie)", "Pozza di sangue (superficie)", "Flaque de sang (surface)"),
               more(kw("Blut, Blutlache, Blutspur, Fleck", "blood, blood pool, stain", "sangre, charco, mancha", "sangue, pozza, macchia",
                       "sang, flaque, tache"), EV_KW),
               "Blutlache (SH-167): 60 x 40 cm, unregelmäßige Fläche in der Füllung des Designs.", 600, 400,
               filled=[(P(pts), "Lache")])


def camera_position():
    m = paper("camera_position", "Camera position", kw("Kamerastandort", "Camera position", "Posición de la cámara", "Posizione della fotocamera",
                                                      "Position de l'appareil"),
              kw("Standort und Richtung einer Aufnahme: der Pfeil zeigt in die Aufnahmerichtung; die Bildnummer in den Shape-Daten.",
                 "Where and in which direction a photo was taken: the arrow shows the direction; the photo number in the shape data.",
                 "Dónde y hacia dónde se tomó una foto; el número en los datos.", "Dove e in quale direzione è stata scattata una foto; il numero nei dati.",
                 "Où et dans quelle direction une photo a été prise ; le numéro dans les données."),
              more(kw("Kamera, Foto, Aufnahme, Standort, Lichtbild", "camera, photo, shot, position", "cámara, foto, posición", "fotocamera, foto, posizione",
                      "appareil photo, photo, position"), EV_KW),
              "Kamerastandort (SH-167): Kamera von der Seite (Gehäuse mit Objektiv, Sucher), ein Pfeil nach rechts in die\n"
              "Aufnahmerichtung, die Bildnummer darunter.", w=10, h=6, text=kw("{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}"),
              points=[("Width*0.3", "Height*0.5")])
    symbol_text_below(m)
    props(m, [prop("Photo", 0, kw("Bild-Nr.", "Photo no.", "N.º de foto", "N. foto", "N° de photo"),
                   kw("Nummer der Aufnahme", "Number of the photo", "Número de la foto", "Numero della foto", "Numéro de la photo"), value=q("1"))])
    m.fields([{"value": "Prop.Photo", "type": 0, "format": q("@")}])
    m.geom(R(0.0, 0.1, 0.5, 0.75, [box(0.18, 0.25, 0.32, 0.6)]), comment="Gehäuse mit Objektiv (Loch)")
    m.geom(R(0.08, 0.8, 0.26, 0.95), comment="Sucher")
    m.geom(path([(0.56, 0.42), (0.98, 0.42)]) + path([(0.86, 0.56), (0.98, 0.42), (0.86, 0.28)]), nofill=True, comment="Aufnahmerichtung")
    return m


from common import line_only  # noqa: E402

SYMBOLS = [marker(), camera_position(), footprints(), line_only(body_outline()), blood_pool(), pistol(), knife()]

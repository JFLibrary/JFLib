# sym_fire2.py -- (JD45) SH-163 Brandmelder und Feuerwehr, the rest after the probe sheet (sym_fire.py):
# multi-sensor, beam and aspirating detectors, signal devices, the fire brigade's facilities (FBF, FAT, FSD,
# FSE, RWA), sprinklers and the door holder.
#
# Red on white like the first part (common.fire), the forms an interpretation (Deutung) in the manner of
# DIN 14034-6 (the standard was not at hand): automatic detectors a circle with the sign of what they sense
# (sym_fire.detector, with the location list), signal devices and the door holder a square field with their
# sign (like the sounder), facilities with an abbreviation a rectangle with an inner border and the
# abbreviation (sym_fire.panel), sprinklers with an own pictogram.  Red marks lie in parts (sym_fire.marks,
# common.part_fill) on the white ground of the group.
#
# The beam smoke detector is one 1D master in real length (master page 1:50): its ends are the walls where
# transmitter and receiver hang, the devices in paper size (User.S) at the ends, the beam between them dashed
# as geometry.  One master rather than two: the beam's course and length are what the detector watches, the
# two devices are one detector (one number, one zone) and stay aligned when the beam is moved or turned.
# The light barrier of SH-211 (sym_video2.py) is built the same way.

import math

from common import (kw, more, fire, props, prop, q, moveto, lineto, ellipse, P, R, C, path, box, arc_pts, rotated, W, H,
                    part_fill, LANGS, RED, WHITE, S_CELL, PC)
from sym_fire import detector, marks, panel, FIRE_KW, NAME, NAME_TIP

Master = PC.Master

TEXT = kw("{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}")


# ------------------------------------------------------------------------------- shared pieces

def plume(x, y0=0.26, y1=0.72, s=1.0):
    """a smoke plume as in sym_fire.smoke_detector, at x, from y0 to y1, s its width"""
    k = (y1 - y0) / 0.46
    base = [(-0.03, 0.26), (0.03, 0.26), (0.07, 0.42), (0.0, 0.56), (0.06, 0.72), (0.0, 0.72), (-0.06, 0.56), (0.01, 0.42)]
    return P([(x + dx * s, y0 + (y - 0.26) * k) for dx, y in base])


def unit(pts, x0, y0, sx, sy):
    """points of a pictogram drawn in the unit square, put at (x0, y0) with the size (sx, sy) in fractions"""
    return [(x0 + u * sx, y0 + v * sy) for u, v in pts]


def disc(cx, cy, rx, ry, k=16):
    """a closed polygon round a centre (for holes and pictograms in a box that is not square)"""
    return [(cx + rx * math.cos(2 * math.pi * i / k), cy + ry * math.sin(2 * math.pi * i / k)) for i in range(k)]


def band(cx, cy, r0, r1, a0, a1, k=10, ry=None):
    """an arc band (filled) between the radii r0 and r1 from a0 to a1 degrees; ry/rx ratio for boxes that are not square"""
    f = ry if ry is not None else 1.0
    out = [(cx + r1 * math.cos(math.radians(a0 + (a1 - a0) * i / k)), cy + r1 * f * math.sin(math.radians(a0 + (a1 - a0) * i / k)))
           for i in range(k + 1)]
    inn = [(cx + r0 * math.cos(math.radians(a1 - (a1 - a0) * i / k)), cy + r0 * f * math.sin(math.radians(a1 - (a1 - a0) * i / k)))
           for i in range(k + 1)]
    return P(out + inn)


def ray(cx, cy, a, r0, r1, w):
    """a ray (thin filled bar) from radius r0 to r1 in the direction a (degrees), w its width"""
    return P(rotated([(cx + r0, cy - w / 2), (cx + r1, cy - w / 2), (cx + r1, cy + w / 2), (cx + r0, cy + w / 2)], a, (cx, cy)))


SPRINKLER = {
    # a pendent sprinkler from the side: thread, yoke, two arms and the deflector in one figure, the window between the
    # arms a hole with the glass bulb in it, three drops under the deflector
    "frame": [(0.42, 0.94), (0.58, 0.94), (0.58, 0.8), (0.66, 0.8), (0.66, 0.42), (0.8, 0.42), (0.8, 0.33), (0.2, 0.33),
              (0.2, 0.42), (0.34, 0.42), (0.34, 0.8), (0.42, 0.8)],
    "window": [(0.43, 0.42), (0.57, 0.42), (0.57, 0.73), (0.43, 0.73)],
    "bulb": (0.5, 0.575, 0.035, 0.1),
    "drops": [(0.3, 0.17), (0.5, 0.12), (0.7, 0.17)],
}


def sprinkler_pieces(x0, y0, sx, sy):
    """the sprinkler pictogram as (rows, comment) pieces, the unit square put at (x0, y0) with the size (sx, sy)"""
    sp = SPRINKLER
    cx, cy, rx, ry = sp["bulb"]
    pieces = [(P(unit(sp["frame"], x0, y0, sx, sy), [unit(sp["window"], x0, y0, sx, sy)]), "Sprinkler: Gewinde, Bügel und Sprühteller"),
              (P(unit(disc(cx, cy, rx, ry), x0, y0, sx, sy)), "Glasfass (im Fenster des Bügels)")]
    for i, (u, v) in enumerate(sp["drops"]):
        pieces.append((P(unit(disc(u, v, 0.05, 0.05, 12), x0, y0, sx, sy)), "drei Tropfen" if i == 0 else None))
    return pieces


def dashes(xa, xb, y, n=60, pd="User.Pd", ratio=0.5):
    """a dashed line as geometry from xa to xb (formulas) at y: n dashes with the period `pd`; dashes past xb
    shrink to nothing at xb (the period grows with the length once n periods do not reach)"""
    rows = []
    for k in range(n):
        rows.append(moveto(f"MIN({xa}+{pd}*{k},{xb})", y))
        rows.append(lineto(f"MIN({xa}+{pd}*{k + ratio:g},{xb})", y))
    return rows


def beam_text(m, color=None):
    """the name under the middle of a 1D beam, upright (the master page is 1:50: lengths times User.S)"""
    m.cells(TxtPinX="Width*0.5", TxtPinY=("Height*0.5-2.5 mm*User.S", "Height*0.5-0.1 in*User.S"), TxtWidth=("24 mm*User.S", "0.96 in*User.S"),
            TxtHeight=("4 mm*User.S", "0.16 in*User.S"), TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", VerticalAlign="1",
            TxtAngle="IF(BITXOR(FlipX,FlipY),1,-1)*Angle")
    m.chars([{"Size": "6 pt", "Color": color} if color else {"Size": "6 pt"}])


BEAM_ENDS = dict(BeginX=("250 mm", "10 in"), BeginY=("250 mm", "10 in"), EndX=("6250 mm", "250 in"), EndY=("250 mm", "10 in"),
                 Height="GUARD(User.R*2)", LockHeight="1")


def field(m):
    m.geom(R(0.0, 0.0, 1.0, 1.0), comment="Feld (weiß, roter Rand)")


# ------------------------------------------------------------------------------- detectors

def multi_sensor_detector():
    def sign(m):
        marks(m, [plume(0.31, 0.27, 0.73, 0.9), plume(0.47, 0.27, 0.73, 0.9), R(0.62, 0.44, 0.7, 0.76), C(0.66, 0.335, 0.095)],
              "zwei Rauchfahnen und ein Thermometer (Säule und Kugel mit Fuge)")
    return detector("multi_sensor_detector", "Multi-sensor detector",
                    kw("Mehrkriterienmelder", "Multi-sensor detector", "Detector multisensor", "Rivelatore multicriterio", "Détecteur multicapteur"),
                    kw("automatischer Brandmelder für Rauch und Wärme zusammen (O/T); Einbauort in den Shape-Daten.",
                       "automatic fire detector for smoke and heat together (O/T); location in the shape data.",
                       "detector automático de humo y calor (O/T); ubicación en los datos.",
                       "rivelatore automatico di fumo e calore (O/T); posizione nei dati.",
                       "détecteur automatique de fumée et de chaleur (O/T) ; emplacement dans les données."),
                    kw("Mehrkriterienmelder, Multisensormelder, O/T-Melder, Rauch, Wärme", "multi-sensor detector, multi-criteria detector, smoke, heat",
                       "detector multisensor, multicriterio, humo, calor", "rivelatore multicriterio, multisensore, fumo, calore",
                       "détecteur multicapteur, multicritère, fumée, chaleur"),
                    "Mehrkriterienmelder (SH-163, Deutung nach der Art von DIN 14034-6): roter Kreis, darin zwei Rauchfahnen (wie\n"
                    "beim Rauchmelder) und ein Thermometer (wie beim Wärmemelder): die Zeichen der beiden Kenngrößen nebeneinander.", sign)


def beam_smoke_detector():
    names = kw("Linienförmiger Rauchmelder", "Beam smoke detector", "Detector lineal de humo", "Rivelatore lineare di fumo",
               "Détecteur linéaire de fumée")
    what = kw("Sender und Empfänger mit dem Lichtstrahl in echter Länge; ziehen Sie die Enden an die beiden Wände.",
              "transmitter and receiver with the light beam in real length; drag the ends to the two walls.",
              "emisor y receptor con el haz a longitud real; arrastre los extremos a las dos paredes.",
              "trasmettitore e ricevitore con il raggio in lunghezza reale; trascinare le estremità sulle due pareti.",
              "émetteur et récepteur avec le faisceau en longueur réelle ; tirez les extrémités sur les deux murs.")
    keys = kw("linienförmiger Rauchmelder, Linienmelder, Lichtstrahlrauchmelder, Sender, Empfänger",
              "beam smoke detector, linear smoke detector, optical beam, transmitter, receiver",
              "detector lineal de humo, detector de haz, emisor, receptor", "rivelatore lineare di fumo, barriera, trasmettitore, ricevitore",
              "détecteur linéaire de fumée, barrière, émetteur, récepteur")
    m = Master("beam_smoke_detector", "Beam smoke detector", names, {l: f"{names[l]}: {what[l]}" for l in LANGS}, more(keys, FIRE_KW),
               comment="Linienförmiger Rauchmelder (SH-163, Deutung nach der Art von DIN 14034-6): 1D-Master in echter Länge (Masterseite\n"
                       "1:50, 6 m), die Enden an den Wänden; Sender und Empfänger in Papiergröße (Kreise 6 mm, User.S) innen an den\n"
                       "Enden, der Sender mit einem Dreieck zum Empfänger, der Empfänger mit einer zum Strahl offenen Klammer (Teile in\n"
                       "Rot); dazwischen der Strahl gestrichelt als Geometrie (Striche 1,25 mm alle 2,5 mm auf dem Papier, auf langen\n"
                       "Strahlen länger).  Warum ein Master statt zwei: siehe Kopf von sym_fire2.py.",
               text=TEXT, scale="1:50")
    m.kind = "fire"
    m.cells(**BEAM_ENDS)
    m.cells(LineColor=RED, LineWeight="0.5 pt", LinePattern="1", FillForegnd=WHITE, FillBkgnd=WHITE, FillPattern="1", ShdwPattern="0",
            DisplayMode="1", SelectMode="0")
    beam_text(m, RED)
    m.user([S_CELL, ("R", "3 mm*User.S", "0.12 in*User.S", "Halbmesser der Geräte auf dem Papier"),
            ("Pd", "MAX(2.5 mm*User.S,(Width-User.R*4)/60)", "MAX(0.1 in*User.S,(Width-User.R*4)/60)",
             "Strichabstand: 2,5 mm auf dem Papier, auf langen Strahlen ein Sechzigstel")])
    props(m, [prop("Name", 0, NAME, NAME_TIP, value=q("1/1"))])
    m.fields([{"value": "Prop.Name", "type": 0, "format": q("@")}])
    m.geom([ellipse("User.R", "Height*0.5", "User.R", "User.R")], comment="Sender (Kreis, weiß gefüllt)")
    m.geom([ellipse("Width-User.R", "Height*0.5", "User.R", "User.R")], comment="Empfänger (Kreis, weiß gefüllt)")
    m.geom(dashes("User.R*2", "Width-User.R*2", "Height*0.5"), nofill=True, comment="Strahl: Striche als Geometrie")
    end = {"PinY": "GUARD(Sheet.1!Height*0.5)", "Width": "GUARD(Sheet.1!User.R*2)", "Height": "GUARD(Sheet.1!User.R*2)",
           "LocPinX": "GUARD(Width*0.5)", "LocPinY": "GUARD(Height*0.5)"}
    part_fill(m, "Transmitter", RED, [(P([(0.3, 0.26), (0.78, 0.5), (0.3, 0.74)]), "Sender: Dreieck zum Empfänger")],
              transform={"PinX": "GUARD(Sheet.1!User.R)", **end})
    part_fill(m, "Receiver", RED, [(P([(0.26, 0.26), (0.72, 0.26), (0.72, 0.74), (0.26, 0.74), (0.26, 0.62), (0.58, 0.62), (0.58, 0.38),
                                       (0.26, 0.38)]), "Empfänger: Klammer, zum Strahl offen")],
              transform={"PinX": "GUARD(Sheet.1!Width-Sheet.1!User.R)", **end})
    return m


def aspirating_detector():
    def sign(m):
        pieces = [R(0.19, 0.28, 0.36, 0.37), R(0.42, 0.28, 0.58, 0.37), R(0.64, 0.28, 0.81, 0.37)]
        pieces += [plume(0.39, 0.43, 0.77, 0.85), plume(0.61, 0.43, 0.77, 0.85)]
        marks(m, pieces, "Ansaugrohr mit zwei Ansaugöffnungen (Fugen), darüber zwei Rauchfahnen, die in die Öffnungen ziehen")
    return detector("aspirating_detector", "Aspirating smoke detector",
                    kw("Ansaugrauchmelder", "Aspirating smoke detector", "Detector de humo por aspiración", "Rivelatore di fumo ad aspirazione",
                       "Détecteur de fumée par aspiration"),
                    kw("Rauchansaugsystem: saugt Luft durch ein Rohrnetz an und prüft sie auf Rauch; Einbauort in den Shape-Daten.",
                       "aspirating system: draws air through a pipe network and checks it for smoke; location in the shape data.",
                       "aspira el aire por una red de tubos y detecta el humo; ubicación en los datos.",
                       "aspira l'aria attraverso una rete di tubi e rileva il fumo; posizione nei dati.",
                       "aspire l'air par un réseau de tubes et y détecte la fumée ; emplacement dans les données."),
                    kw("Ansaugrauchmelder, Rauchansaugsystem, RAS, Ansaugrohr", "aspirating smoke detector, ASD, air sampling, sampling pipe",
                       "detector por aspiración, ASD, muestreo de aire", "rivelatore ad aspirazione, ASD, campionamento d'aria",
                       "détecteur par aspiration, ASD, prélèvement d'air"),
                    "Ansaugrauchmelder (SH-163, Deutung nach der Art von DIN 14034-6): roter Kreis, unten das Ansaugrohr mit zwei\n"
                    "Öffnungen (Fugen zwischen drei Rohrstücken), darüber zwei Rauchfahnen über den Öffnungen.", sign)


# ------------------------------------------------------------------------------- signal devices (a square field like the sounder)

def signal(file, name_u, names, what, keywords, comment, pieces):
    m = fire(file, name_u, names, {l: f"{names[l]}: {what[l]}" for l in LANGS}, more(keywords, FIRE_KW), comment)
    field(m)
    part_fill(m, "Sign", RED, pieces)
    return m


def lamp_pieces(cx, y0, r, rays, r0, r1, w):
    """a lamp: base bar, dome above it (a half disc), rays round the dome"""
    cy = y0 + r * 0.45
    dome = arc_pts(cx, cy, r, r, 0, 180, 10)
    pieces = [(R(cx - r * 1.2, y0, cx + r * 1.2, y0 + r * 0.3), "Sockel"), (P(dome), "Leuchte (Halbkugel)")]
    for i, a in enumerate(rays):
        pieces.append((ray(cx, cy, a, r0, r1, w), "Strahlen" if i == 0 else None))
    return pieces


def visual_alarm():
    return signal("visual_alarm", "Visual alarm device",
                  kw("Optischer Signalgeber", "Visual alarm device", "Señalizador óptico", "Segnalatore ottico", "Diffuseur lumineux"),
                  kw("Blitzleuchte der Brandmeldeanlage (für Räume, in denen man die Sirene nicht hört).",
                     "flashing beacon of the fire alarm system (for rooms where the sounder cannot be heard).",
                     "luz destellante del sistema de incendios.", "lampeggiante dell'impianto antincendio.",
                     "flash lumineux du système de détection incendie."),
                  kw("optischer Signalgeber, Blitzleuchte, Blitz, Warnleuchte", "visual alarm device, VAD, beacon, strobe, flasher",
                     "señalizador óptico, baliza, flash", "segnalatore ottico, lampeggiante, flash", "diffuseur lumineux, flash, feu à éclats"),
                  "Optischer Signalgeber (SH-163, Deutung nach der Art von DIN 14034-6): rotes Quadrat (Rand), darin eine Leuchte\n"
                  "(Sockel, Halbkugel) mit fünf Strahlen.",
                  lamp_pieces(0.5, 0.18, 0.2, (20, 55, 90, 125, 160), 0.27, 0.45, 0.06))


def horn(x0, y0, s):
    """the sounder's horn (sym_fire.sounder) scaled into (x0, y0, s)"""
    pts = [(0.2, 0.38), (0.36, 0.38), (0.64, 0.14), (0.64, 0.86), (0.36, 0.62), (0.2, 0.62)]
    return P([(x0 + (x - 0.2) * s, y0 + (y - 0.14) * s) for x, y in pts])


def sounder_beacon():
    pieces = [(horn(0.08, 0.26, 0.75), "Trichter (wie beim akustischen Signalgeber)")]
    pieces += lamp_pieces(0.72, 0.36, 0.12, (30, 90, 150), 0.17, 0.28, 0.05)
    return signal("sounder_beacon", "Sounder beacon",
                  kw("Kombinierter Signalgeber", "Sounder beacon", "Señalizador óptico-acústico", "Segnalatore ottico-acustico",
                     "Diffuseur sonore et lumineux"),
                  kw("Sirene und Blitzleuchte in einem Gerät.", "sounder and flashing beacon in one device.", "sirena y luz destellante en un equipo.",
                     "sirena e lampeggiante in un dispositivo.", "sirène et flash dans un même appareil."),
                  kw("kombinierter Signalgeber, Blitzsirene, Sirene, Blitzleuchte", "sounder beacon, combined sounder, siren strobe",
                     "señalizador óptico-acústico, sirena con flash", "segnalatore ottico-acustico, sirena con lampeggiante",
                     "diffuseur sonore et lumineux, sirène flash"),
                  "Kombinierter Signalgeber (SH-163, Deutung nach der Art von DIN 14034-6): rotes Quadrat (Rand), links der Trichter\n"
                  "des akustischen Signalgebers, rechts die Leuchte des optischen mit drei Strahlen.", pieces)


def voice_alarm_speaker():
    pieces = [(R(0.12, 0.38, 0.26, 0.62), "Magnet"), (P([(0.3, 0.38), (0.5, 0.18), (0.5, 0.82), (0.3, 0.62)]), "Membran"),
              (band(0.5, 0.5, 0.12, 0.17, -45, 45), "Schallwellen (zwei Bögen)"), (band(0.5, 0.5, 0.25, 0.3, -45, 45), None)]
    return signal("voice_alarm_speaker", "Voice alarm loudspeaker",
                  kw("Lautsprecher (Sprachalarm)", "Voice alarm loudspeaker", "Altavoz de evacuación", "Altoparlante EVAC", "Haut-parleur d'évacuation"),
                  kw("Lautsprecher der Sprachalarmanlage (SAA) für Durchsagen und Alarmtexte.",
                     "loudspeaker of the voice alarm system for announcements and alarm messages.",
                     "altavoz del sistema de evacuación por voz.", "altoparlante del sistema di evacuazione vocale (EVAC).",
                     "haut-parleur du système d'alarme vocale."),
                  kw("Lautsprecher, Sprachalarm, SAA, ELA, Durchsage", "loudspeaker, voice alarm, VACIE, public address, evacuation",
                     "altavoz, evacuación por voz, megafonía", "altoparlante, EVAC, diffusione sonora", "haut-parleur, alarme vocale, sonorisation"),
                  "Lautsprecher (SH-163, Sprachalarm; Deutung nach der Art von DIN 14034-6): rotes Quadrat (Rand), darin Magnet und\n"
                  "Membran nebeneinander mit Fuge und zwei Schallbögen (unterscheidet ihn vom Trichter des akustischen Signalgebers).",
                  pieces)


# ------------------------------------------------------------------------------- the fire brigade's facilities

def fire_brigade_panel():
    return panel("fire_brigade_panel", "Fire brigade panel",
                 kw("Feuerwehr-Bedienfeld", "Fire brigade operating panel", "Panel de mando de bomberos", "Pannello di comando VVF",
                    "Tableau de commande pompiers"),
                 kw("FBF", "FBF", "FBF", "FBF", "FBF"),
                 kw("hier bedient die Feuerwehr die Brandmeldeanlage (Abschalten, Rückstellen).",
                    "where the fire brigade operates the fire alarm system (silence, reset).",
                    "donde los bomberos manejan el sistema (silenciar, rearmar).", "dove i vigili del fuoco comandano l'impianto (tacitare, ripristinare).",
                    "où les pompiers commandent le système (arrêt, réarmement)."),
                 kw("Feuerwehr-Bedienfeld, FBF, Bedienfeld, DIN 14661", "fire brigade operating panel, FBF, control panel",
                    "panel de mando, bomberos", "pannello di comando, vigili del fuoco", "tableau de commande, pompiers"),
                 "Feuerwehr-Bedienfeld (SH-163, Deutung nach der Art von DIN 14034-6): Rechteck mit innerem Rand und der Abkürzung\n"
                 "FBF in allen Sprachen (deutscher Feuerwehrbegriff ohne eingeführte Entsprechung).")


def fire_brigade_indicator():
    return panel("fire_brigade_indicator", "Fire brigade indicator panel",
                 kw("Feuerwehr-Anzeigetableau", "Fire brigade indicator panel", "Panel repetidor de bomberos", "Pannello ripetitore VVF",
                    "Tableau répétiteur pompiers"),
                 kw("FAT", "FAT", "FAT", "FAT", "FAT"),
                 kw("zeigt der Feuerwehr, welche Meldergruppe ausgelöst hat.", "shows the fire brigade which zone has triggered.",
                    "indica a los bomberos qué zona se ha activado.", "indica ai vigili del fuoco quale zona è in allarme.",
                    "indique aux pompiers la zone déclenchée."),
                 kw("Feuerwehr-Anzeigetableau, FAT, Anzeige, DIN 14662", "fire brigade indicator panel, FAT, repeater panel",
                    "panel repetidor, bomberos", "pannello ripetitore, vigili del fuoco", "tableau répétiteur, pompiers"),
                 "Feuerwehr-Anzeigetableau (SH-163, Deutung nach der Art von DIN 14034-6): Rechteck mit innerem Rand und der\n"
                 "Abkürzung FAT in allen Sprachen (deutscher Feuerwehrbegriff).")


def key_safe():
    return panel("key_safe", "Fire brigade key safe",
                 kw("Feuerwehr-Schlüsseldepot", "Fire brigade key safe", "Caja de llaves de bomberos", "Cassetta chiavi VVF", "Coffre à clés pompiers"),
                 kw("FSD", "FSD", "FSD", "FSD", "FSD"),
                 kw("verwahrt die Objektschlüssel für die Feuerwehr; öffnet nach Auslösen der Brandmeldeanlage.",
                    "keeps the building keys for the fire brigade; opens once the fire alarm system has triggered.",
                    "guarda las llaves del edificio para los bomberos.", "custodisce le chiavi dell'edificio per i vigili del fuoco.",
                    "conserve les clés du bâtiment pour les pompiers."),
                 kw("Feuerwehr-Schlüsseldepot, FSD, Schlüsseldepot, Schlüsselkasten", "fire brigade key safe, FSD, key depot, key box",
                    "caja de llaves, bomberos", "cassetta chiavi, vigili del fuoco", "coffre à clés, boîte à clés, pompiers"),
                 "Feuerwehr-Schlüsseldepot (SH-163, Deutung nach der Art von DIN 14034-6): Rechteck mit innerem Rand und der\n"
                 "Abkürzung FSD in allen Sprachen (deutscher Feuerwehrbegriff).")


def release_switch():
    return panel("release_switch", "Fire brigade release switch",
                 kw("Freischaltelement", "Fire brigade release switch", "Interruptor de desbloqueo de bomberos", "Interruttore di sblocco VVF",
                    "Commande de déverrouillage pompiers"),
                 kw("FSE", "FSE", "FSE", "FSE", "FSE"),
                 kw("Schlüsselschalter außen, mit dem die Feuerwehr die Brandmeldeanlage auslöst und das Schlüsseldepot freigibt.",
                    "key switch outside with which the fire brigade triggers the fire alarm system and releases the key safe.",
                    "interruptor de llave exterior que activa el sistema y libera la caja de llaves.",
                    "interruttore a chiave esterno che attiva l'impianto e sblocca la cassetta chiavi.",
                    "interrupteur à clé extérieur qui déclenche le système et libère le coffre à clés."),
                 kw("Freischaltelement, FSE, Schlüsselschalter, Schlüsseldepot", "release switch, FSE, key switch, key safe",
                    "interruptor de llave, bomberos", "interruttore a chiave, vigili del fuoco", "interrupteur à clé, pompiers"),
                 "Freischaltelement (SH-163, Deutung nach der Art von DIN 14034-6): Rechteck mit innerem Rand und der Abkürzung FSE\n"
                 "in allen Sprachen (deutscher Feuerwehrbegriff).")


def smoke_vent_control():
    return panel("smoke_vent_control", "Smoke vent control point",
                 kw("RWA-Bedienstelle", "Smoke vent control point", "Mando de control de humos", "Comando evacuazione fumo e calore",
                    "Commande de désenfumage"),
                 kw("RWA", "SHEV", "SCTEH", "SENFC", "DENFC"),
                 kw("Taster, der den Rauch- und Wärmeabzug öffnet (Rauchabzug).", "button that opens the smoke and heat exhaust ventilation.",
                    "pulsador que abre la evacuación de humos y calor.", "pulsante che apre l'evacuazione di fumo e calore.",
                    "bouton qui ouvre le désenfumage."),
                 kw("RWA, Rauchabzug, Rauch- und Wärmeabzug, RWA-Taster, Bedienstelle", "smoke vent, SHEV, smoke and heat exhaust, control point",
                    "control de humos, SCTEH, evacuación de humos", "evacuazione fumo e calore, SENFC, comando", "désenfumage, DENFC, commande"),
                 "RWA-Bedienstelle (SH-163, Rauchabzug; Deutung nach der Art von DIN 14034-6): Rechteck mit innerem Rand und der\n"
                 "Abkürzung der Anlage: RWA, englisch SHEV (EN 12101), spanisch SCTEH, italienisch SENFC (UNI 9494), französisch DENFC.")


# ------------------------------------------------------------------------------- sprinklers and the door holder

def sprinkler_head():
    m = fire("sprinkler_head", "Sprinkler head",
             kw("Sprinklerkopf", "Sprinkler head", "Rociador", "Testina sprinkler", "Tête de sprinkler"),
             kw("Sprinklerkopf: Sprinkler der Löschanlage mit Glasfass, öffnet bei Hitze.", "Sprinkler head: sprinkler of the extinguishing system with a glass bulb, opens with heat.",
                "Rociador: se abre con el calor (ampolla de vidrio).", "Testina sprinkler: si apre con il calore (bulbo di vetro).",
                "Tête de sprinkler : s'ouvre à la chaleur (ampoule de verre)."),
             more(kw("Sprinkler, Sprinklerkopf, Sprinkleranlage, Löschanlage", "sprinkler, sprinkler head, sprinkler system, extinguishing",
                     "rociador, sprinkler, extinción", "sprinkler, testina, impianto di spegnimento", "sprinkler, tête, extinction automatique"), FIRE_KW),
             "Sprinklerkopf (SH-163, Deutung nach der Art von DIN 14034-6): roter Kreis wie die Melder, darin ein hängender\n"
             "Sprinkler von der Seite (Gewinde, Bügel und Sprühteller als eine Figur, das Glasfass im Fenster des Bügels) mit drei\n"
             "Tropfen.")
    m.geom([ellipse(W(0.5), H(0.5), W(0.42), H(0.42))], comment="Kreis (weiß gefüllt)")
    part_fill(m, "Sign", RED, sprinkler_pieces(0.12, 0.11, 0.76, 0.76))
    return m


def sprinkler_station():
    m = fire("sprinkler_station", "Sprinkler valve station",
             kw("Sprinklerzentrale", "Sprinkler valve station", "Puesto de control de rociadores", "Stazione di controllo sprinkler",
                "Poste de contrôle sprinkler"),
             kw("Sprinklerzentrale: Ventilstation der Sprinkleranlage mit Alarmventil.", "Sprinkler valve station with the alarm valve of the sprinkler system.",
                "Puesto de control con la válvula de alarma de los rociadores.", "Stazione di controllo con la valvola d'allarme dello sprinkler.",
                "Poste de contrôle avec le clapet d'alarme du sprinkler."),
             more(kw("Sprinklerzentrale, Ventilstation, Alarmventil, Sprinkleranlage", "sprinkler valve station, alarm valve, control valve, sprinkler system",
                     "puesto de control, válvula de alarma, rociadores", "stazione di controllo, valvola d'allarme, sprinkler",
                     "poste de contrôle, clapet d'alarme, sprinkler"), FIRE_KW),
             "Sprinklerzentrale (SH-163, Deutung nach der Art von DIN 14034-6): Rechteck mit innerem Rand wie die Einrichtungen\n"
             "(12 x 8 mm), statt einer Abkürzung (keine eingeführte) links ein Ventil (zwei Dreiecke an der Spitze mit Fuge),\n"
             "rechts der Sprinkler des Sprinklerkopfs.", w=12, h=8)
    field(m)
    m.geom(R(0.06, 0.1, 0.94, 0.9), nofill=True, comment="innerer Rand")
    k = 8 / 12
    valve = [(P([(0.14, 0.3), (0.3, 0.47), (0.3, 0.53), (0.14, 0.7)]), "Ventil: zwei Dreiecke"),
             (P([(0.46, 0.3), (0.46, 0.7), (0.33, 0.53), (0.33, 0.47)]), None)]
    part_fill(m, "Sign", RED, valve + sprinkler_pieces(0.52, 0.15, 0.7 * k, 0.7))
    return m


def door_holder():
    u = [(0.24, 0.6), (0.38, 0.6), (0.38, 0.3), (0.62, 0.3), (0.62, 0.6), (0.76, 0.6), (0.76, 0.14), (0.24, 0.14)]
    pieces = [(P(u), "Haftmagnet (Hufeisen, zur Tür offen)"), (R(0.18, 0.7, 0.82, 0.8), "Ankerplatte an der Tür")]
    return signal("door_holder", "Door holder",
                  kw("Feststellanlage", "Door holder", "Retenedor electromagnético", "Elettromagnete fermaporta", "Ventouse électromagnétique"),
                  kw("Türhaltemagnet: hält die Brandschutztür offen und lässt sie bei Alarm zufallen.",
                     "hold-open magnet: keeps the fire door open and releases it on alarm.",
                     "mantiene abierta la puerta cortafuegos y la suelta en caso de alarma.",
                     "tiene aperta la porta tagliafuoco e la rilascia in caso di allarme.",
                     "maintient la porte coupe-feu ouverte et la libère en cas d'alarme."),
                  kw("Feststellanlage, Türhaltemagnet, Haftmagnet, FSA, Brandschutztür", "door holder, hold-open device, door magnet, fire door",
                     "retenedor, electroimán, puerta cortafuegos", "fermaporta, elettromagnete, porta tagliafuoco", "ventouse, électroaimant, porte coupe-feu"),
                  "Feststellanlage (SH-163, Türhaltemagnet; Deutung nach der Art von DIN 14034-6): rotes Quadrat (Rand), unten an der\n"
                  "Wand der Haftmagnet als Hufeisen, zur Tür offen, darüber mit Fuge die Ankerplatte der Tür.", pieces)


SYMBOLS = [multi_sensor_detector(), beam_smoke_detector(), aspirating_detector(), visual_alarm(), sounder_beacon(), voice_alarm_speaker(),
           fire_brigade_panel(), fire_brigade_indicator(), key_safe(), release_switch(), smoke_vent_control(), sprinkler_head(),
           sprinkler_station(), door_holder()]

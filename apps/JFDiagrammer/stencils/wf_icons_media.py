#!/usr/bin/env python3
# wf_icons_media.py -- (JD39) the web and media icons (SH-235) and the pointers and gestures (SH-229) of the wireframes.  Own drawings of commonly used motifs, nothing from Visio's stencils;
# the grid, the strokes and the helpers: wf_icons.py.  Used by make_wireframe.py (masters(folder)).
#
# Rows: (file, NameU, names, keywords, svg, Visio's German name, motif in German for the comment).
#
# - Media icons (family "ui", 32 px): 24 grid, strokes 1.5 with round caps; the transport symbols
#   (play, pause, stop, spooling, tracks) are filled with the same rounded stroke (SOLID).
# - Pointers (family "pointer", 32 px): white with a dark outline (OUTLINE); a sign drawn on a pointer
#   (the slash of "unavailable", the question mark of "help") is dark (DARK_LINE).
# - Gestures (family "gesture", 64 px): 48 grid, the hand of wf_icons (hand()) or the two-finger hand
#   below (hand2()) at scale 1.4, marks for the motion in STROKE:
#     tap: one ring around the fingertip; double tap: two rings; press and hold: a filled spot under
#     the fingertip and a ring; hold and drag: the filled spot and a bent arrow away from it;
#     scroll: an arrow with two heads (the finger moves back and forth); swipe (wischen, quick and
#     sideways): a short arrow with speed lines behind it; flick (streichen, up or down): a long arrow
#     with one head beside the finger; rotate: two fingers and an arc arrow around them; pinch / spread:
#     two fingers and two arrows on the line through the fingertips, pointing in / out.
#   Two filled figures of one format never overlap (Visio fills a shape even-odd): the hand is white,
#   the spot grey, so they land in different sub-shapes.

import math

from wf_common import T
from wf_icons import svg, g, path, circ, hand, icon_master, FAMILY, FILL, OUTLINE, NOFILL, HAND_LINES

SOLID = 'fill="#595959" stroke="#595959" stroke-width="1.5" stroke-linecap="round"'   # filled, rounded by the stroke
DARK_LINE = 'fill="none" stroke="#404040" stroke-width="2" stroke-linecap="round"'      # a sign on a pointer
DARK_FILL = 'fill="#404040" stroke="none"'


def f(v):
    """a coordinate: at most two decimals, no trailing zeros"""
    s = f"{v:.2f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def pts(points, close=True):
    """a polyline or polygon as path data"""
    d = "M" + " L".join(f"{f(x)} {f(y)}" for x, y in points)
    return d + (" Z" if close else "")


def rr(x, y, w, h, r, attrs=None):
    """a rounded rectangle"""
    return path(f"M{f(x + r)} {f(y)} H{f(x + w - r)} A{f(r)} {f(r)} 0 0 1 {f(x + w)} {f(y + r)} V{f(y + h - r)} "
                f"A{f(r)} {f(r)} 0 0 1 {f(x + w - r)} {f(y + h)} H{f(x + r)} A{f(r)} {f(r)} 0 0 1 {f(x)} {f(y + h - r)} "
                f"V{f(y + r)} A{f(r)} {f(r)} 0 0 1 {f(x + r)} {f(y)} Z", attrs)


def head(x, y, dx, dy, ln, w):
    """an open arrowhead at (x, y) pointing along (dx, dy): length ln, half width w"""
    k = math.hypot(dx, dy)
    ux, uy = dx / k, dy / k
    bx, by = x - ux * ln, y - uy * ln
    return f"M{f(bx - uy * w)} {f(by + ux * w)} L{f(x)} {f(y)} L{f(bx + uy * w)} {f(by - ux * w)}"


def arrow(x0, y0, x1, y1, ln=3.0, w=3.0, both=False):
    """a line from (x0, y0) to (x1, y1) with an open head at the end (both: at both ends)"""
    d = f"M{f(x0)} {f(y0)} L{f(x1)} {f(y1)} " + head(x1, y1, x1 - x0, y1 - y0, ln, w)
    if both:
        d += " " + head(x0, y0, x0 - x1, y0 - y1, ln, w)
    return path(d)


def arc_arrow(cx, cy, r, a0, a1, ln=3.0, w=3.0):
    """an arc around (cx, cy) from angle a0 to a1 (degrees, y down: positive is clockwise on screen)
    with an open head at a1"""
    p0 = (cx + r * math.cos(math.radians(a0)), cy + r * math.sin(math.radians(a0)))
    p1 = (cx + r * math.cos(math.radians(a1)), cy + r * math.sin(math.radians(a1)))
    sweep = 1 if a1 > a0 else 0
    large = 1 if abs(a1 - a0) > 180 else 0
    t = math.radians(a1)
    s = 1 if sweep else -1
    tx, ty = -math.sin(t) * s, math.cos(t) * s          # the direction of travel at the end
    return path(f"M{f(p0[0])} {f(p0[1])} A{f(r)} {f(r)} 0 {large} {sweep} {f(p1[0])} {f(p1[1])} "
                + head(p1[0], p1[1], tx, ty, ln, w))


def mirror(body, vb=24):
    """the body mirrored left to right"""
    return f'<g transform="matrix(-1 0 0 1 {vb} 0)">\n{body}\n</g>'


# ------------------------------------------------------------------------------- SH-235 media icons

SPEAKER = "M3.5 9.5 H7 L12 5.5 V18.5 L7 14.5 H3.5 Z"
# a picture with a quarter arc arrow above and left of it (counterclockwise)
ROTATE_L = g(arc_arrow(16, 15, 10, -90, -180, 2.6, 2.6) + rr(11, 10, 9, 9.5, 1))

MEDIA = [
    ("power", "Power", T("Ein/Aus", "Power", "Encendido/apagado", "Accensione/spegnimento", "Marche/Arrêt"),
     T("Ein/Aus, Netzschalter, einschalten, ausschalten, Strom", "power, on/off, power button, switch on, shut down",
       "encendido, apagado, botón de encendido, encender, apagar", "accensione, spegnimento, pulsante di accensione, on/off",
       "marche, arrêt, bouton d'alimentation, allumer, éteindre"),
     svg(g(path("M16.82 7.25 A7.5 7.5 0 1 1 7.18 7.25") + path("M12 3.5 V12"))),
     "Ein/Aus", "Netzschalter: ein oben offener Kreis mit einem senkrechten Strich"),
    ("play", "Play", T("Wiedergabe", "Play", "Reproducir", "Riproduci", "Lecture"),
     T("Wiedergabe, abspielen, Play, starten", "play, start, playback, media", "reproducir, iniciar, reproducción, multimedia",
       "riproduci, avvia, play, riproduzione", "lecture, lire, démarrer, média"),
     svg(path("M8 5 V19 L19 12 Z", SOLID)),
     "Wiedergabe", "gefülltes Dreieck nach rechts"),
    ("pause", "Pause", T("Pause", "Pause", "Pausa", "Pausa", "Pause"),
     T("Pause, anhalten, unterbrechen, Wiedergabe", "pause, hold, interrupt, playback", "pausa, detener, interrumpir, reproducción",
       "pausa, sospendi, interrompi, riproduzione", "pause, suspendre, interrompre, lecture"),
     svg(path("M7 5 H10 V19 H7 Z M14 5 H17 V19 H14 Z", SOLID)),
     "Pause", "zwei gefüllte Balken"),
    ("stop_playback", "Stop playback", T("Stopp", "Stop", "Detener", "Stop", "Arrêt"),
     T("Stopp, beenden, Wiedergabe beenden, Quadrat", "stop, end, stop playback, square", "detener, parar, finalizar, cuadrado",
       "stop, ferma, termina, quadrato", "arrêt, stop, arrêter la lecture, carré"),
     svg(path("M6 6 H18 V18 H6 Z", SOLID)),
     "Stopp", "gefülltes Quadrat"),
    ("rewind", "Rewind", T("Zurückspulen", "Rewind", "Retroceder", "Riavvolgi", "Retour rapide"),
     T("Zurückspulen, Rücklauf, schnell zurück, spulen", "rewind, fast backward, reverse, skip back", "retroceder, rebobinar, atrás rápido, retroceso",
       "riavvolgi, indietro veloce, riavvolgimento, indietro", "retour rapide, rembobiner, reculer, retour"),
     svg(path("M11 6.5 V17.5 L3.5 12 Z M20.5 6.5 V17.5 L13 12 Z", SOLID)),
     "Zurückspulen", "zwei gefüllte Dreiecke nach links"),
    ("fast_forward", "Fast forward", T("Schnellvorlauf", "Fast forward", "Avance rápido", "Avanti veloce", "Avance rapide"),
     T("Schnellvorlauf, vorspulen, schnell vor, spulen", "fast forward, skip ahead, forward, wind", "avance rápido, adelantar, avanzar, rápido",
       "avanti veloce, avanzamento rapido, avanti, veloce", "avance rapide, avancer, défilement rapide, avance"),
     svg(path("M3.5 6.5 V17.5 L11 12 Z M13 6.5 V17.5 L20.5 12 Z", SOLID)),
     "Schnellvorlauf", "zwei gefüllte Dreiecke nach rechts"),
    ("previous_track", "Previous track", T("Zurück", "Previous", "Anterior", "Precedente", "Précédent"),
     T("Zurück, vorheriger Titel, vorheriges Stück, Titelwechsel", "previous, previous track, skip back, last song",
       "anterior, pista anterior, canción anterior, retroceder", "precedente, brano precedente, traccia precedente, indietro",
       "précédent, piste précédente, titre précédent, retour"),
     svg(path("M5 6 H6.5 V18 H5 Z M18.5 6 V18 L9 12 Z", SOLID)),
     "Zurück", "Balken und gefülltes Dreieck nach links"),
    ("next_track", "Next track", T("Weiter", "Next", "Siguiente", "Successivo", "Suivant"),
     T("Weiter, nächster Titel, nächstes Stück, überspringen", "next, next track, skip, next song", "siguiente, pista siguiente, saltar, canción siguiente",
       "successivo, brano successivo, salta, avanti", "suivant, piste suivante, passer, titre suivant"),
     svg(path("M17.5 6 H19 V18 H17.5 Z M5.5 6 V18 L15 12 Z", SOLID)),
     "Weiter", "gefülltes Dreieck nach rechts und Balken"),
    ("shuffle", "Shuffle", T("Zufällige Wiedergabe", "Shuffle", "Reproducción aleatoria", "Riproduzione casuale", "Lecture aléatoire"),
     T("Zufällige Wiedergabe, Zufall, mischen, Shuffle", "shuffle, random, mix, random order", "reproducción aleatoria, aleatorio, mezclar, orden aleatorio",
       "riproduzione casuale, casuale, mescola, ordine casuale", "lecture aléatoire, aléatoire, mélanger, ordre aléatoire"),
     svg(g(path("M3 7.5 H6 C10.5 7.5 13.5 16.5 18 16.5 H20.5") + path("M3 16.5 H6 C10.5 16.5 13.5 7.5 18 7.5 H20.5")
           + path("M18 5 L20.5 7.5 L18 10") + path("M18 14 L20.5 16.5 L18 19"))),
     "Zufällige Wiedergabe", "zwei gekreuzte Pfeile nach rechts"),
    ("volume", "Volume", T("Lautstärke", "Volume", "Volumen", "Volume", "Volume"),
     T("Lautstärke, Ton, Lautsprecher, Audio", "volume, sound, speaker, audio", "volumen, sonido, altavoz, audio", "volume, audio, altoparlante, suono",
       "volume, son, haut-parleur, audio"),
     svg(g(path(SPEAKER) + path("M15.5 9 A4 4 0 0 1 15.5 15") + path("M18 6.5 A7.5 7.5 0 0 1 18 17.5"))),
     "Lautstärke", "Lautsprecher mit zwei Schallbögen"),
    ("mute", "Mute", T("Ton aus", "Mute", "Silenciar", "Disattiva audio", "Muet"),
     T("Ton aus, stumm, stummschalten, Lautsprecher", "mute, silent, sound off, speaker", "silenciar, sin sonido, silencio, altavoz",
       "disattiva audio, muto, silenzioso, altoparlante", "muet, son coupé, silence, haut-parleur"),
     svg(g(path(SPEAKER) + path("M15.5 9.5 L20.5 14.5 M20.5 9.5 L15.5 14.5"))),
     "Ton aus", "Lautsprecher mit einem Kreuz"),
    ("video_clip", "Video clip", T("Video", "Video", "Vídeo", "Video", "Vidéo"),
     T("Video, Film, Videokamera, Clip, Aufnahme", "video, movie, video camera, clip, recording", "vídeo, película, videocámara, clip",
       "video, filmato, videocamera, clip", "vidéo, film, caméscope, clip"),
     svg(g(rr(3, 6.5, 12.5, 11, 1.5) + path("M15.5 10.5 L20.5 7.5 V16.5 L15.5 13.5"))),
     "Video", "Videokamera: Gehäuse mit Objektiv als Trichter"),
    ("music", "Music", T("Musik", "Music", "Música", "Musica", "Musique"),
     T("Musik, Noten, Audio, Lied, Titel", "music, notes, audio, song, track", "música, notas, audio, canción",
       "musica, note, audio, brano, canzone", "musique, notes, audio, chanson, morceau"),
     svg(g(path("M9.5 17.5 V7 M19.5 15.5 V4.5")) + path("M9.5 6.5 L19.5 3.5 V6 L9.5 9 Z", SOLID)
         + circ(7, 17.5, 2.6, FILL) + circ(17, 15.5, 2.6, FILL)),
     "Musik", "zwei Achtelnoten mit Balken"),
    ("photo", "Photo", T("Foto", "Photo", "Foto", "Foto", "Photo"),
     T("Foto, Bild, Landschaft, Aufnahme", "photo, picture, image, landscape", "foto, imagen, fotografía, paisaje",
       "foto, immagine, fotografia, paesaggio", "photo, image, photographie, paysage"),
     svg(g(rr(3, 4.5, 18, 15, 1.5) + path("M3.8 17.5 L9 12.5 L13 16.5 L15.5 14 L20.2 18.5")) + circ(16, 9, 1.7, FILL)),
     "Foto", "Bild mit Bergen und Sonne"),
    ("album", "Album", T("Album", "Album", "Álbum", "Album", "Album"),
     T("Album, Fotoalbum, Galerie, Bildersammlung, Sammlung", "album, photo album, gallery, collection, pictures",
       "álbum, álbum de fotos, galería, colección", "album, album fotografico, galleria, raccolta", "album, album photo, galerie, collection"),
     svg(g(path("M7 4 H19.5 A1.5 1.5 0 0 1 21 5.5 V16.5") + rr(3, 7.5, 14.5, 13, 1.5)
           + path("M3.8 18.5 L8 14.5 L11 17.5 L13 15.5 L16.8 19.2")) + circ(13, 11.5, 1.4, FILL)),
     "Album", "zwei gestapelte Bilder"),
    ("crop", "Crop", T("Zuschneiden", "Crop", "Recortar", "Ritaglia", "Rogner"),
     T("Zuschneiden, beschneiden, Ausschnitt, Bildbearbeitung", "crop, trim, cut out, image editing", "recortar, recorte, encuadre, edición de imágenes",
       "ritaglia, ritaglio, inquadratura, modifica immagine", "rogner, recadrer, recadrage, retouche d'image"),
     svg(g(path("M6.5 2.5 V17.5 H21.5") + path("M2.5 6.5 H17.5 V21.5"))),
     "Zuschneiden", "zwei verschränkte Winkel"),
    ("rotate_left", "Rotate left", T("Nach links drehen", "Rotate left", "Girar a la izquierda", "Ruota a sinistra", "Faire pivoter à gauche"),
     T("Nach links drehen, drehen, gegen den Uhrzeigersinn, Bildbearbeitung", "rotate left, rotate, counterclockwise, image editing",
       "girar a la izquierda, girar, sentido antihorario, edición de imágenes", "ruota a sinistra, ruotare, senso antiorario, modifica immagine",
       "faire pivoter à gauche, pivoter, sens antihoraire, retouche d'image"),
     svg(ROTATE_L),
     "Nach links drehen", "Bild mit einem Viertelbogenpfeil gegen den Uhrzeigersinn"),
    ("rotate_right", "Rotate right", T("Nach rechts drehen", "Rotate right", "Girar a la derecha", "Ruota a destra", "Faire pivoter à droite"),
     T("Nach rechts drehen, drehen, im Uhrzeigersinn, Bildbearbeitung", "rotate right, rotate, clockwise, image editing",
       "girar a la derecha, girar, sentido horario, edición de imágenes", "ruota a destra, ruotare, senso orario, modifica immagine",
       "faire pivoter à droite, pivoter, sens horaire, retouche d'image"),
     svg(mirror(ROTATE_L)),
     "Nach rechts drehen", "Bild mit einem Viertelbogenpfeil im Uhrzeigersinn"),
    ("cd", "CD", T("CD", "CD", "CD", "CD", "CD"),
     T("CD, Compact Disc, Scheibe, Musik, Datenträger", "CD, compact disc, disc, music, media", "CD, disco compacto, disco, música",
       "CD, compact disc, disco, musica", "CD, disque compact, disque, musique"),
     svg(g(circ(12, 12, 9) + circ(12, 12, 2.5) + path("M12 6 A6 6 0 0 0 6 12"))),
     "CD", "Scheibe mit Loch und Glanzbogen"),
    ("phone_call", "Phone call", T("Anruf", "Call", "Llamada", "Chiamata", "Appel"),
     T("Anruf, Telefon, Hörer, anrufen, telefonieren", "call, phone, handset, ring, telephone", "llamada, teléfono, auricular, llamar",
       "chiamata, telefono, cornetta, chiamare", "appel, téléphone, combiné, appeler"),
     svg(g(path("M6.2 3.5 H9.2 L10.8 8 L8.6 9.8 C9.6 12.2 11.8 14.4 14.2 15.4 L16 13.2 L20.5 14.8 V17.8 "
                "C20.5 19.4 19.4 20.5 17.8 20.5 C10 20 4 14 3.5 6.2 C3.5 4.6 4.6 3.5 6.2 3.5 Z"))),
     "Anruf", "Telefonhörer"),
    ("camera", "Camera", T("Kamera", "Camera", "Cámara", "Fotocamera", "Appareil photo"),
     T("Kamera, Foto, Fotoapparat, aufnehmen", "camera, photo, take a picture, snapshot", "cámara, foto, fotografiar, instantánea",
       "fotocamera, foto, scattare, istantanea", "appareil photo, photo, caméra, prise de vue"),
     svg(g(path("M3 8 H7 L9 5 H15 L17 8 H21 V19 H3 Z") + circ(12, 13.5, 3.5))),
     "Kamera", "Fotoapparat mit Objektiv"),
    ("webcam", "Webcam", T("Webcam", "Webcam", "Cámara web", "Webcam", "Webcam"),
     T("Webcam, Kamera, Videoanruf, Videokonferenz", "webcam, camera, video call, video conference", "cámara web, cámara, videollamada, videoconferencia",
       "webcam, videocamera, videochiamata, videoconferenza", "webcam, caméra, appel vidéo, visioconférence"),
     svg(g(circ(12, 10, 7) + circ(12, 10, 2.8) + path("M12 17 V20.5 M7.5 20.5 H16.5"))),
     "Webcam", "runde Kamera auf einem Fuß"),
    ("microphone", "Microphone", T("Mikrofon", "Microphone", "Micrófono", "Microfono", "Microphone"),
     T("Mikrofon, Aufnahme, Sprache, Audio, Diktat", "microphone, mic, recording, voice, audio", "micrófono, grabación, voz, audio",
       "microfono, registrazione, voce, audio", "microphone, micro, enregistrement, voix, audio"),
     svg(g(path("M9 6.5 A3 3 0 0 1 15 6.5 V11.5 A3 3 0 0 1 9 11.5 Z") + path("M5.5 11.5 A6.5 6.5 0 0 0 18.5 11.5")
           + path("M12 18 V21 M8.5 21 H15.5"))),
     "Mikrofon", "Mikrofonkapsel im Bügel auf einem Fuß"),
    ("headphones", "Headphones", T("Kopfhörer", "Headphones", "Auriculares", "Cuffie", "Casque audio"),
     T("Kopfhörer, Headset, Audio, Musik, hören", "headphones, headset, audio, music, listen", "auriculares, cascos, audio, música, escuchar",
       "cuffie, auricolari, audio, musica, ascoltare", "casque audio, écouteurs, audio, musique, écouter"),
     svg(g(path("M4.5 14 V11.5 A7.5 7.5 0 0 1 19.5 11.5 V14")) + rr(3.5, 13.5, 3.5, 6.5, 1, SOLID) + rr(17, 13.5, 3.5, 6.5, 1, SOLID)),
     "Kopfhörer", "Bügel mit zwei gefüllten Hörmuscheln"),
    ("speaker", "Speaker", T("Lautsprecher", "Speaker", "Altavoz", "Altoparlante", "Haut-parleur"),
     T("Lautsprecher, Box, Audio, Ton, Musik", "speaker, loudspeaker, audio, sound, music", "altavoz, bafle, audio, sonido",
       "altoparlante, cassa, audio, suono", "haut-parleur, enceinte, audio, son"),
     svg(g(rr(5.5, 2.5, 13, 19, 1.5) + circ(12, 7.5, 1.8) + circ(12, 15, 4)) + circ(12, 15, 1.1, FILL)),
     "Lautsprecher", "Lautsprecherbox mit Hoch- und Tieftöner"),
    ("full_screen", "Full screen", T("Vollbild", "Full screen", "Pantalla completa", "Schermo intero", "Plein écran"),
     T("Vollbild, maximieren, vergrößern, Bildschirm", "full screen, maximize, enlarge, screen", "pantalla completa, maximizar, ampliar, pantalla",
       "schermo intero, massimizza, ingrandisci, schermo", "plein écran, agrandir, maximiser, écran"),
     svg(g(path("M3.5 8.5 V3.5 H8.5 M15.5 3.5 H20.5 V8.5 M20.5 15.5 V20.5 H15.5 M8.5 20.5 H3.5 V15.5"))),
     "Vollbild", "vier Ecken"),
]


# ------------------------------------------------------------------------------- SH-229 pointers

ARROW = [(6, 3), (6, 18.5), (9.8, 15), (12.4, 21), (15, 19.9), (12.4, 14), (17.5, 14)]
# the arrow at 0.85 with its tip at (3.5, 2.5): room for a sign at the lower right
SMALL_ARROW = path(pts([(3.5 + 0.85 * (x - 6), 2.5 + 0.85 * (y - 3)) for x, y in ARROW]), OUTLINE)


def resize(length):
    """a double-headed arrow, upright, tips at 12 +- length"""
    a, b = 12 - length, 12 + length
    return pts([(12, a), (16, a + 4.5), (13.2, a + 4.5), (13.2, b - 4.5), (16, b - 4.5), (12, b), (8, b - 4.5),
                (10.8, b - 4.5), (10.8, a + 4.5), (8, a + 4.5)])


def turned(d, deg):
    return f'<path d="{d}" transform="rotate({deg} 12 12)" {OUTLINE}/>'


HOURGLASS = ("M7 3 H17 V5.5 H16 C16 9 13.2 10.5 13.2 12 C13.2 13.5 16 15 16 18.5 H17 V21 H7 V18.5 H8 C8 15 10.8 13.5 10.8 12 "
             "C10.8 10.5 8 9 8 5.5 H7 Z")
SAND = "M9.6 7.5 H14.4 C14 9 12.6 9.8 12 10.6 C11.4 9.8 10 9 9.6 7.5 Z M9.3 18.5 C9.6 16.5 11 15.6 12 15.2 C13 15.6 14.4 16.5 14.7 18.5 Z"
SMALL_HOURGLASS = ("M15 11.5 H21 V12.9 H20.4 C20.4 14.9 18.8 15.8 18.8 16.6 C18.8 17.4 20.4 18.3 20.4 20.3 H21 V21.5 H15 V20.3 H15.6 "
                   "C15.6 18.3 17.2 17.4 17.2 16.6 C17.2 15.8 15.6 14.9 15.6 12.9 H15 Z")
SMALL_SAND = "M16.7 13.8 H19.3 C19.1 14.7 18.3 15.2 18 15.6 C17.7 15.2 16.9 14.7 16.7 13.8 Z M16.6 20.3 C16.8 19.1 17.5 18.6 18 18.3 C18.5 18.6 19.2 19.1 19.4 20.3 Z"

PK = ("Mauszeiger", "mouse pointer", "puntero", "puntatore", "pointeur")


def pkw(de, en, es, it, fr):
    """pointer keywords: 'Mauszeiger' etc. first"""
    return T(f"{PK[0]}, {de}", f"{PK[1]}, {en}", f"{PK[2]}, {es}", f"{PK[3]}, {it}", f"{PK[4]}, {fr}")


POINTERS = [
    ("pointer_select", "Select pointer", T("Auswählen", "Select", "Seleccionar", "Seleziona", "Sélectionner"),
     T("Mauszeiger, Pfeil, Auswahl, Zeiger", "mouse pointer, arrow, selection, cursor", "puntero, flecha, selección, cursor",
       "puntatore, freccia, selezione, cursore", "pointeur, flèche, sélection, curseur"),
     svg(path(pts(ARROW), OUTLINE)),
     "Auswählen", "Pfeilzeiger"),
    ("pointer_move", "Move pointer", T("Verschieben", "Move", "Mover", "Sposta", "Déplacer"),
     pkw("Verschieben, Vierfachpfeil, bewegen", "move, four-headed arrow, drag", "mover, flecha de cuatro puntas, desplazar",
         "sposta, freccia a quattro punte, trascinare", "déplacer, flèche à quatre pointes, glisser"),
     svg(path(pts([(12, 2.5), (15, 6.5), (13, 6.5), (13, 11), (17.5, 11), (17.5, 9), (21.5, 12), (17.5, 15), (17.5, 13), (13, 13),
                   (13, 17.5), (15, 17.5), (12, 21.5), (9, 17.5), (11, 17.5), (11, 13), (6.5, 13), (6.5, 15), (2.5, 12), (6.5, 9),
                   (6.5, 11), (11, 11), (11, 6.5), (9, 6.5)]), OUTLINE)),
     "Verschieben", "Vierfachpfeil"),
    ("pointer_busy", "Busy pointer", T("Beschäftigt", "Busy", "Ocupado", "Occupato", "Occupé"),
     pkw("Sanduhr, beschäftigt, ausgelastet, warten", "hourglass, busy, wait, loading", "reloj de arena, ocupado, esperar, cargando",
         "clessidra, occupato, attendere, caricamento", "sablier, occupé, attendre, chargement"),
     svg(path(HOURGLASS, OUTLINE) + path(SAND, FILL)),
     "Ausgelastet", "Sanduhr mit Sand oben und unten"),
    ("pointer_link", "Link pointer", T("Link auswählen", "Link select", "Seleccionar vínculo", "Seleziona collegamento", "Sélection de lien"),
     T("Mauszeiger, Hand, Link, Verknüpfung, klicken", "mouse pointer, hand, link, click", "puntero, mano, vínculo, hacer clic",
       "puntatore, mano, collegamento, clic", "pointeur, main, lien, cliquer"),
     svg(hand(0, 0, 1.0)),
     "Linkauswahl", "Hand mit ausgestrecktem Zeigefinger"),
    ("pointer_resize_v", "Vertical resize pointer", T("Vertikal skalieren", "Vertical resize", "Cambiar tamaño vertical",
                                                       "Ridimensionamento verticale", "Redimensionnement vertical"),
     pkw("vertikal skalieren, Größe ändern, Doppelpfeil, senkrecht", "vertical resize, resize, double arrow, up and down",
         "cambiar tamaño vertical, cambiar tamaño, flecha doble, vertical", "ridimensionamento verticale, ridimensiona, freccia doppia, verticale",
         "redimensionnement vertical, redimensionner, double flèche, vertical"),
     svg(path(resize(9.5), OUTLINE)),
     "Vertikal skalieren", "senkrechter Doppelpfeil"),
    ("pointer_resize_h", "Horizontal resize pointer", T("Horizontal skalieren", "Horizontal resize", "Cambiar tamaño horizontal",
                                                         "Ridimensionamento orizzontale", "Redimensionnement horizontal"),
     pkw("horizontal skalieren, Größe ändern, Doppelpfeil, waagrecht", "horizontal resize, resize, double arrow, left and right",
         "cambiar tamaño horizontal, cambiar tamaño, flecha doble, horizontal", "ridimensionamento orizzontale, ridimensiona, freccia doppia, orizzontale",
         "redimensionnement horizontal, redimensionner, double flèche, horizontal"),
     svg(turned(resize(9.5), 90)),
     "Horizontal skalieren", "waagrechter Doppelpfeil"),
    ("pointer_resize_d1", "Diagonal resize pointer 1", T("Diagonal skalieren 1", "Diagonal resize 1", "Cambiar tamaño diagonal 1",
                                                          "Ridimensionamento diagonale 1", "Redimensionnement diagonal 1"),
     pkw("diagonal skalieren, Größe ändern, Doppelpfeil, links oben, rechts unten", "diagonal resize, resize, double arrow, top left, bottom right",
         "cambiar tamaño diagonal, flecha doble, arriba a la izquierda, abajo a la derecha",
         "ridimensionamento diagonale, freccia doppia, in alto a sinistra, in basso a destra",
         "redimensionnement diagonal, double flèche, en haut à gauche, en bas à droite"),
     svg(turned(resize(10.5), -45)),
     "Diagonal skalieren 1", "Doppelpfeil von links oben nach rechts unten"),
    ("pointer_resize_d2", "Diagonal resize pointer 2", T("Diagonal skalieren 2", "Diagonal resize 2", "Cambiar tamaño diagonal 2",
                                                          "Ridimensionamento diagonale 2", "Redimensionnement diagonal 2"),
     pkw("diagonal skalieren, Größe ändern, Doppelpfeil, rechts oben, links unten", "diagonal resize, resize, double arrow, top right, bottom left",
         "cambiar tamaño diagonal, flecha doble, arriba a la derecha, abajo a la izquierda",
         "ridimensionamento diagonale, freccia doppia, in alto a destra, in basso a sinistra",
         "redimensionnement diagonal, double flèche, en haut à droite, en bas à gauche"),
     svg(turned(resize(10.5), 45)),
     "Diagonal skalieren 2", "Doppelpfeil von rechts oben nach links unten"),
    ("pointer_text", "Text pointer", T("Textcursor", "Text select", "Selección de texto", "Selezione testo", "Sélection de texte"),
     pkw("Textcursor, Textbalken, Text auswählen, Einfügemarke", "text select, I-beam, text cursor, insertion point",
         "selección de texto, cursor de texto, barra en I, punto de inserción", "selezione testo, cursore di testo, barra a I, punto di inserimento",
         "sélection de texte, curseur de texte, barre en I, point d'insertion"),
     svg(path(pts([(8.5, 3), (15.5, 3), (15.5, 5), (13, 5), (13, 19), (15.5, 19), (15.5, 21), (8.5, 21), (8.5, 19), (11, 19), (11, 5),
                   (8.5, 5)]), OUTLINE)),
     "Textcursor", "Textbalken (I)"),
    ("pointer_precision", "Precision pointer", T("Präzisionsauswahl", "Precision select", "Selección de precisión", "Selezione di precisione",
                                                  "Sélection de précision"),
     pkw("Präzisionsauswahl, Genauigkeit, Fadenkreuz, genau zeigen", "precision select, crosshair, precise, accuracy",
         "selección de precisión, cruz, precisión, preciso", "selezione di precisione, mirino, precisione, preciso",
         "sélection de précision, réticule, précision, précis"),
     svg(path("M11 2.5 H13 V9 H11 Z M11 15 H13 V21.5 H11 Z M2.5 11 H9 V13 H2.5 Z M15 11 H21.5 V13 H15 Z", OUTLINE)),
     "Genauigkeit", "Fadenkreuz aus vier Armen"),
    ("pointer_background", "Working in background pointer", T("Arbeiten im Hintergrund", "Working in background", "Trabajando en segundo plano",
                                                               "Elaborazione in background", "Travail en arrière-plan"),
     pkw("Arbeiten im Hintergrund, Hintergrund, Pfeil mit Sanduhr, warten", "working in background, background, arrow with hourglass, wait",
         "trabajando en segundo plano, segundo plano, flecha con reloj de arena, esperar",
         "elaborazione in background, background, freccia con clessidra, attendere",
         "travail en arrière-plan, arrière-plan, flèche avec sablier, attendre"),
     svg(SMALL_ARROW + path(SMALL_HOURGLASS, OUTLINE) + path(SMALL_SAND, FILL)),
     "Hintergrund", "Pfeilzeiger mit kleiner Sanduhr"),
    ("pointer_unavailable", "Unavailable pointer", T("Nicht verfügbar", "Unavailable", "No disponible", "Non disponibile", "Non disponible"),
     pkw("nicht verfügbar, Verbotskreis, nicht erlaubt, gesperrt", "unavailable, not allowed, no symbol, blocked",
         "no disponible, no permitido, prohibido, bloqueado", "non disponibile, non consentito, divieto, bloccato",
         "non disponible, interdit, non autorisé, bloqué"),
     svg(circ(12, 12, 9.5, OUTLINE) + g(circ(12, 12, 6.2) + path("M7.6 7.6 L16.4 16.4"), DARK_LINE)),
     "Nicht verfügbar", "Verbotskreis: Kreis mit Schrägstrich"),
    ("pointer_help", "Help pointer", T("Hilfe", "Help select", "Selección de ayuda", "Selezione guida", "Sélection d'aide"),
     pkw("Hilfe, Pfeil mit Fragezeichen, Frage, Hilfeauswahl", "help select, help, arrow with question mark, question",
         "ayuda, selección de ayuda, flecha con signo de interrogación, pregunta", "guida, aiuto, freccia con punto interrogativo, domanda",
         "aide, sélection d'aide, flèche avec point d'interrogation, question"),
     svg(SMALL_ARROW + path("M15.2 13.2 C15.2 11.6 16.4 10.8 17.7 10.8 C19.1 10.8 20.2 11.8 20.2 13.1 C20.2 14.9 17.8 15 17.8 17", DARK_LINE)
         + circ(17.8, 19.9, 1.15, DARK_FILL)),
     "Hilfe", "Pfeilzeiger mit Fragezeichen"),
]


# ------------------------------------------------------------------------------- SH-229 gestures

S = 1.4   # the hand on the 48 grid

# the hand with thumb and index finger spread (pinch, spread, rotate): the knuckles of HAND, the thumb
# long and up to the left; the index tip at (10.6, 2.6), the thumb tip at about (2.95, 7.45)
HAND2 = ("M9 14.7 V4.2 A1.6 1.6 0 0 1 12.2 4.2 V10.2 A1.5 1.5 0 0 1 15.2 10.2 V11.2 A1.5 1.5 0 0 1 18.2 11.2 V12.2 "
         "A1.45 1.45 0 0 1 21 12.6 V16 C21 19.5 18.8 22 15.5 22 H13 C10.8 22 9.6 21 8.4 19.6 L2.4 9.5 "
         "A1.5 1.5 0 0 1 5 8 L9 14.7 Z")
TIP = (10.6, 4.2)       # where the index finger touches (the centre of its tip)
THUMB = (3.7, 8.75)     # the centre of the thumb tip of HAND2


def hand2(tx, ty, s):
    """HAND2 moved to (tx, ty) and scaled by s, like hand()"""
    lines = path(HAND_LINES, NOFILL)
    return (f'<g transform="translate({f(tx)} {f(ty)}) scale({s})" fill="#FFFFFF" stroke="#404040" stroke-width="{1.1 / s:.3f}" '
            f'stroke-linecap="round">\n{path(HAND2)}\n{lines}\n</g>')


def one(cx, cy, marks, behind=""):
    """the hand with its fingertip at (cx, cy) on the 48 grid: marks in STROKE above it, behind (drawn
    first, under the hand) for a filled spot"""
    return svg(behind + g(marks) + hand(cx - TIP[0] * S, cy - TIP[1] * S, S), 48)


def two(tx, ty, marks):
    """the two-finger hand at (tx, ty) on the 48 grid, marks in STROKE above it"""
    return svg(g(marks) + hand2(tx, ty, S), 48)


def at(tx, ty, p):
    return (tx + p[0] * S, ty + p[1] * S)


def two_finger(kind):
    """pinch (arrows in), spread (arrows out) or rotate (an arc arrow over both tips)"""
    tx, ty = 12.5, 10.5
    i = at(tx, ty, TIP)
    t = at(tx, ty, THUMB)
    dx, dy = i[0] - t[0], i[1] - t[1]
    k = math.hypot(dx, dy)
    ux, uy = dx / k, dy / k
    if kind == "rotate":
        # an arc above both tips, clockwise, its head beside the index finger
        mx, my = (i[0] + t[0]) / 2, (i[1] + t[1]) / 2 - 2.5
        marks = arc_arrow(mx, my, k / 2 + 3.5, 185, 360, 3.5, 3.2)
    else:
        near, far = 4.5, 12
        a0 = (i[0] + ux * near, i[1] + uy * near)
        a1 = (i[0] + ux * far, i[1] + uy * far)
        b0 = (t[0] - ux * near, t[1] - uy * near)
        b1 = (t[0] - ux * far, t[1] - uy * far)
        if kind == "pinch":
            marks = arrow(*a1, *a0, 3.5, 3.2) + arrow(*b1, *b0, 3.5, 3.2)
        else:
            marks = arrow(*a0, *a1, 3.5, 3.2) + arrow(*b0, *b1, 3.5, 3.2)
    return two(tx, ty, marks)


def speed(x, y, side):
    """three speed lines behind a moving finger, side -1: to the left of x, 1: to the right"""
    return path(" ".join(f"M{f(x + side * a)} {f(y + dy)} H{f(x + side * b)}" for dy, a, b in ((-3.5, 1, 6), (0, 0, 8), (3.5, 1, 6))))


def gkw(de, en, es, it, fr):
    """gesture keywords: 'Geste, Touch' etc. last"""
    return T(f"{de}, Geste, Touch", f"{en}, gesture, touch", f"{es}, gesto, táctil", f"{it}, gesto, touch", f"{fr}, geste, tactile")


GESTURES = [
    ("tap", "Tap", T("Tippen", "Tap", "Tocar", "Tocco", "Appuyer"),
     T("Tippen, Geste, Finger, berühren, Touch", "tap, gesture, finger, touch", "tocar, gesto, dedo, táctil", "tocco, gesto, dito, touch",
       "appuyer, geste, doigt, toucher"),
     one(21, 14.5, circ(21, 14.5, 6.5)),
     "Tippen", "Hand, ein Ring um die Fingerspitze"),
    ("double_tap", "Double tap", T("Doppeltippen", "Double tap", "Doble toque", "Doppio tocco", "Double appui"),
     gkw("Doppeltippen, zweimal tippen, Finger", "double tap, tap twice, finger", "doble toque, tocar dos veces, dedo",
         "doppio tocco, toccare due volte, dito", "double appui, appuyer deux fois, doigt"),
     one(21, 16, circ(21, 16, 5.5) + circ(21, 16, 9.5)),
     "Doppeltippen", "Hand, zwei Ringe um die Fingerspitze"),
    ("press_hold", "Press and hold", T("Drücken und halten", "Press and hold", "Mantener pulsado", "Tieni premuto", "Appui long"),
     gkw("Drücken und halten, langer Druck, gedrückt halten", "press and hold, long press, touch and hold",
         "mantener pulsado, pulsación larga, dedo", "tieni premuto, pressione prolungata, dito", "appui long, maintenir appuyé, doigt"),
     one(21, 16, circ(21, 16, 9.5), circ(21, 16, 5.5, FILL)),
     "Drücken und halten", "Hand, ein gefüllter Fleck unter der Fingerspitze und ein Ring"),
    ("scroll_vertical", "Vertical scroll", T("Vertikal scrollen", "Scroll vertically", "Desplazamiento vertical", "Scorrimento verticale",
                                             "Défilement vertical"),
     gkw("vertikal scrollen, blättern, Bildlauf, senkrecht", "scroll, vertical, up and down", "desplazar, vertical, arriba y abajo",
         "scorrere, verticale, su e giù", "défiler, vertical, haut et bas"),
     one(25, 17, arrow(13, 8, 13, 28, 3.5, 3.2, both=True)),
     "Vertikales Scrollen", "Hand, senkrechter Pfeil mit zwei Spitzen neben dem Finger"),
    ("scroll_horizontal", "Horizontal scroll", T("Horizontal scrollen", "Scroll horizontally", "Desplazamiento horizontal",
                                                 "Scorrimento orizzontale", "Défilement horizontal"),
     gkw("horizontal scrollen, blättern, Bildlauf, waagrecht", "scroll, horizontal, left and right", "desplazar, horizontal, izquierda y derecha",
         "scorrere, orizzontale, sinistra e destra", "défiler, horizontal, gauche et droite"),
     one(22, 18.5, arrow(11, 8, 33, 8, 3.5, 3.2, both=True)),
     "Horizontales Scrollen", "Hand, waagrechter Pfeil mit zwei Spitzen über dem Finger"),
    ("hold_drag", "Hold and drag", T("Halten und ziehen", "Hold and drag", "Mantener y arrastrar", "Tieni premuto e trascina",
                                     "Maintenir et faire glisser"),
     gkw("halten und ziehen, ziehen, verschieben, Drag and Drop", "hold and drag, drag, move, drag and drop",
         "mantener y arrastrar, arrastrar, mover", "tieni premuto e trascina, trascinare, spostare", "maintenir et faire glisser, glisser, déplacer"),
     one(19, 19.5, path("M22.5 13.5 C24 8.5 30 6.5 37 7.5 " + head(37, 7.5, 1, 0.14, 3.5, 3.2)), circ(19, 19.5, 4, FILL)),
     "Halten und ziehen", "Hand, gefüllter Fleck unter der Fingerspitze und ein gebogener Pfeil davon weg"),
    ("swipe_left", "Swipe left", T("Nach links wischen", "Swipe left", "Deslizar a la izquierda", "Scorri a sinistra", "Balayer vers la gauche"),
     T("Wischen, links, Geste, Finger, blättern", "swipe, left, gesture, finger, page", "deslizar, izquierda, gesto, dedo", "scorrere, sinistra, gesto, dito",
       "balayer, gauche, geste, doigt"),
     one(24, 18, arrow(22, 8, 10, 8, 3.5, 3.2) + speed(26, 8, 1)),
     "Nach links wischen", "Hand, kurzer Pfeil nach links mit drei Tempostrichen dahinter"),
    ("swipe_right", "Swipe right", T("Nach rechts wischen", "Swipe right", "Deslizar a la derecha", "Scorri a destra", "Balayer vers la droite"),
     gkw("wischen, rechts, Finger, blättern", "swipe, right, finger, page", "deslizar, derecha, dedo, pasar página",
         "scorrere, destra, dito, sfogliare", "balayer, droite, doigt, feuilleter"),
     one(22, 18, arrow(24, 8, 36, 8, 3.5, 3.2) + speed(20, 8, -1)),
     "Nach rechts wischen", "Hand, kurzer Pfeil nach rechts mit drei Tempostrichen dahinter"),
    ("flick_down", "Flick down", T("Nach unten streichen", "Flick down", "Deslizar rápido hacia abajo", "Scorrimento rapido in basso",
                                   "Effleurer vers le bas"),
     gkw("nach unten streichen, streichen, abwärts, Finger", "flick down, flick, downward, finger", "deslizar hacia abajo, abajo, dedo, rápido",
         "scorrimento rapido, in basso, giù, dito", "effleurer, vers le bas, bas, doigt"),
     one(25, 15, arrow(13, 5, 13, 31, 3.5, 3.2)),
     "Nach unten streichen", "Hand, langer Pfeil nach unten neben dem Finger"),
    ("flick_up", "Flick up", T("Nach oben streichen", "Flick up", "Deslizar rápido hacia arriba", "Scorrimento rapido in alto",
                               "Effleurer vers le haut"),
     gkw("nach oben streichen, streichen, aufwärts, Finger", "flick up, flick, upward, finger", "deslizar hacia arriba, arriba, dedo, rápido",
         "scorrimento rapido, in alto, su, dito", "effleurer, vers le haut, haut, doigt"),
     one(25, 15, arrow(13, 31, 13, 5, 3.5, 3.2)),
     "Nach oben streichen", "Hand, langer Pfeil nach oben neben dem Finger"),
    ("rotate", "Rotate", T("Drehen", "Rotate", "Girar", "Ruota", "Pivoter"),
     gkw("drehen, Drehung, zwei Finger", "rotate, rotation, turn, two fingers", "girar, rotación, dos dedos",
         "ruotare, rotazione, due dita", "pivoter, rotation, deux doigts"),
     two_finger("rotate"),
     "Drehen", "Hand mit Daumen und Zeigefinger, Bogenpfeil um beide Fingerspitzen"),
    ("pinch", "Pinch", T("Zusammenziehen", "Pinch", "Pellizcar", "Avvicina le dita", "Pincer"),
     gkw("zusammenziehen, Finger zusammen, verkleinern, zwei Finger", "pinch, pinch in, zoom out, two fingers",
         "pellizcar, juntar los dedos, alejar, dos dedos", "avvicinare le dita, pizzico, rimpicciolire, due dita",
         "pincer, rapprocher les doigts, zoom arrière, deux doigts"),
     two_finger("pinch"),
     "Zwei-Finger…", "Hand mit Daumen und Zeigefinger, zwei Pfeile zu den Fingerspitzen hin"),
    ("spread", "Spread", T("Spreizen", "Spread", "Separar los dedos", "Allontana le dita", "Écarter"),
     gkw("spreizen, Finger auseinander, vergrößern, zwei Finger", "spread, pinch out, zoom in, two fingers",
         "separar los dedos, ampliar, acercar, dos dedos", "allontanare le dita, ingrandire, zoom, due dita",
         "écarter les doigts, agrandir, zoom avant, deux doigts"),
     two_finger("spread"),
     "Überfüllen|eine Fehlübersetzung", "Hand mit Daumen und Zeigefinger, zwei Pfeile von den Fingerspitzen weg"),
]


# ------------------------------------------------------------------------------- the masters

def table(family, rows):
    """the masters of a table and their SVG files; the comment names the motif and Visio's name"""
    ms, svgs = [], {}
    for file, nu, names, keywords, text, visio, motif in rows:
        m, s = icon_master(family, (file, nu, names, keywords, text))
        visio, _, note = visio.partition("|")
        m.comment = (f"{names['de']}: {FAMILY[family][2]}.\nMotiv: {motif}.\nVisio: „{visio}“"
                     + (f" ({note})." if note else "."))
        ms.append(m)
        svgs.update(s)
    return ms, svgs


def masters(folder):
    if folder == "wf_media_icons":
        return table("ui", MEDIA)
    if folder == "wf_pointers":
        pm, ps = table("pointer", POINTERS)
        gm, gs = table("gesture", GESTURES)
        return pm + gm, {**ps, **gs}
    return [], {}

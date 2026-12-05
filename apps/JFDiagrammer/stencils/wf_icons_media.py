#!/usr/bin/env python3
# wf_icons_media.py -- (JD39) the web and media icons (SH-235) and the pointers and gestures (SH-229) of the wireframes.  Own drawings of commonly used motifs, nothing from Visio's stencils;
# the grid, the strokes and the helpers: wf_icons.py.  Used by make_wireframe.py (masters(folder)).

from wf_common import T
from wf_icons import svg, g, path, circ, gear, hand, page, icons, STROKE, FILL, OUTLINE, NOFILL, HAND, HAND_LINES

MEDIA = [
    ("play", "Play", T("Wiedergabe", "Play", "Reproducir", "Riproduci", "Lecture"),
     T("Wiedergabe, abspielen, Play, starten", "play, start, playback", "reproducir, iniciar, reproducción", "riproduci, avvia, play", "lecture, lire, démarrer"),
     svg(path("M8 5 V19 L19 12 Z", 'fill="#595959" stroke="#595959" stroke-width="1.5" stroke-linecap="round"'))),
    ("volume", "Volume", T("Lautstärke", "Volume", "Volumen", "Volume", "Volume"),
     T("Lautstärke, Ton, Lautsprecher, Audio", "volume, sound, speaker, audio", "volumen, sonido, altavoz, audio", "volume, audio, altoparlante, suono",
       "volume, son, haut-parleur, audio"),
     svg(g(path("M3.5 9.5 H7 L12 5.5 V18.5 L7 14.5 H3.5 Z") + path("M15.5 9 A4 4 0 0 1 15.5 15") + path("M18 6.5 A7.5 7.5 0 0 1 18 17.5")))),
    ("camera", "Camera", T("Kamera", "Camera", "Cámara", "Fotocamera", "Appareil photo"),
     T("Kamera, Foto, Fotoapparat, aufnehmen", "camera, photo, take a picture", "cámara, foto, fotografiar", "fotocamera, foto, scattare",
       "appareil photo, photo, caméra"),
     svg(g(path("M3 8 H7 L9 5 H15 L17 8 H21 V19 H3 Z") + circ(12, 13.5, 3.5)))),
]


POINTERS = [
    ("pointer_select", "Select pointer", T("Auswählen", "Select", "Seleccionar", "Seleziona", "Sélectionner"),
     T("Mauszeiger, Pfeil, Auswahl, Zeiger", "mouse pointer, arrow, selection, cursor", "puntero, flecha, selección, cursor",
       "puntatore, freccia, selezione, cursore", "pointeur, flèche, sélection, curseur"),
     svg(path("M6 3 V18.5 L9.8 15 L12.4 21 L15 19.9 L12.4 14 H17.5 Z", OUTLINE))),
    ("pointer_link", "Link pointer", T("Link auswählen", "Link select", "Seleccionar vínculo", "Seleziona collegamento", "Sélection de lien"),
     T("Mauszeiger, Hand, Link, Verknüpfung, klicken", "mouse pointer, hand, link, click", "puntero, mano, vínculo, hacer clic",
       "puntatore, mano, collegamento, clic", "pointeur, main, lien, cliquer"),
     svg(hand(0, 0, 1.0))),
]


GESTURES = [
    ("tap", "Tap", T("Tippen", "Tap", "Tocar", "Tocco", "Appuyer"),
     T("Tippen, Geste, Finger, berühren, Touch", "tap, gesture, finger, touch", "tocar, gesto, dedo, táctil", "tocco, gesto, dito, touch",
       "appuyer, geste, doigt, toucher"),
     svg(g(circ(26.5, 17.5, 5) + circ(26.5, 17.5, 8.5), STROKE.replace('1.5', '1.3')) + hand(10.6, 14, 1.5), 48)),
    ("swipe_left", "Swipe left", T("Nach links wischen", "Swipe left", "Deslizar a la izquierda", "Scorri a sinistra", "Balayer vers la gauche"),
     T("Wischen, links, Geste, Finger, blättern", "swipe, left, gesture, finger, page", "deslizar, izquierda, gesto, dedo", "scorrere, sinistra, gesto, dito",
       "balayer, gauche, geste, doigt"),
     svg(g(path("M36 8 H8") + path("M14 3 L8 8 L14 13")) + hand(14, 14, 1.5), 48)),
]


def masters(folder):
    if folder == "wf_media_icons":
        return icons("ui", MEDIA)
    if folder == "wf_pointers":
        pm, ps = icons("pointer", POINTERS)
        gm, gs = icons("gesture", GESTURES)
        return pm + gm, {**ps, **gs}
    return [], {}

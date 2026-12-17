#!/usr/bin/env python3
# wf_media.py -- (JD39) the media placeholders of the wireframe stencils beyond image, carousel and
# video player (SH-231 Mobile Medien, SH-238 Webmedien: the same shapes without the phone).  Used by
# make_wireframe.py (masters(folder)); not a generator itself.  The look and the units: wf_common.py.

import math

from wf_common import (WM, WPart, T, P, px, q, n, LANGS, plus, minus, box, stroke, strokes, circle, pill, tri, chevron, cross,
                       sec, poly, moveto, lineto, arcto, hide_or, rgb, pick, four_points, category,
                       INK, LINE, MID, SOFT, PALE, WHITE, DARK)
from wf_controls import text_only


def round_cross(cx, cy, r):
    """the diagonals of a circle (a round placeholder)"""
    d = f"({r})*0.7071"
    return strokes([(minus(cx, d), minus(cy, d), plus(cx, d), plus(cy, d)), (minus(cx, d), plus(cy, d), plus(cx, d), minus(cy, d))],
                   comment="das Kreuz des Platzhalters")


def icon_placeholder():
    m = WM("icon_placeholder", "Icon placeholder", T("Symbol", "Icon", "Icono", "Icona", "Icône"),
           T("Runder Platzhalter für ein Symbol oder ein App-Icon.", "A round placeholder for an icon or an app icon.",
             "Marcador redondo para un icono o el icono de una aplicación.", "Segnaposto rotondo per un'icona o l'icona di un'app.",
             "Espace réservé rond pour une icône ou l'icône d'une application."),
           T("Symbol, Icon, Platzhalter, App-Icon, rund", "icon, placeholder, app icon, round", "icono, marcador de posición, redondo",
             "icona, segnaposto, rotondo", "icône, espace réservé, rond"),
           "Symbolplatz 48 x 48 px: grauer Kreis mit Kreuz.  Visio: „Symbol“ (SH-231, SH-238).", 48, 48)
    m.look(fill=SOFT)
    m.cell("LockAspect", "1")
    m.geom(circle("Width*0.5", "Height*0.5", "Width*0.5"))
    m.geom(round_cross("Width*0.5", "Height*0.5", "Width*0.5"))
    four_points(m)
    category(m, "Wireframe;Media")
    return m


def image_round():
    m = WM("image_round", "Round image", T("Rundes Bild", "Round image", "Imagen redonda", "Immagine rotonda", "Image ronde"),
           T("Runder Bildplatzhalter, etwa für ein Profilbild.", "A round image placeholder, for a profile picture for example.",
             "Marcador de imagen redondo, por ejemplo para una foto de perfil.", "Segnaposto per immagine rotondo, ad esempio per una foto profilo.",
             "Espace réservé d'image rond, par exemple pour une photo de profil."),
           T("Bild, rund, Profilbild, Avatar, Foto", "image, round, profile picture, avatar, photo", "imagen, redonda, foto de perfil, avatar",
             "immagine, rotonda, foto profilo, avatar", "image, ronde, photo de profil, avatar"),
           "Rundes Bild 120 x 120 px: grauer Kreis mit Kreuz.  Visio: „Kreisförmiges Bild“ (SH-231, SH-238).", 120, 120)
    m.look(fill=SOFT)
    m.geom(sec([f"Ellipse  X = Width*0.5; Y = Height*0.5; A = Width; B = Height*0.5; C = Width*0.5; D = Height\n"]))
    d = 0.5 * (1 - 0.7071)
    m.geom(strokes([(f"Width*{n(d)}", f"Height*{n(d)}", f"Width*{n(1 - d)}", f"Height*{n(1 - d)}"),
                    (f"Width*{n(d)}", f"Height*{n(1 - d)}", f"Width*{n(1 - d)}", f"Height*{n(d)}")], comment="das Kreuz"))
    four_points(m)
    category(m, "Wireframe;Media")
    return m


def banner():
    m = WM("banner", "Banner", T("Banner", "Banner", "Banner", "Banner", "Bannière"),
           T("Ein Werbe- oder Hinweisbanner mit Überschrift, Bild und Knopf; Texte mit einem zweiten Klick.",
             "An advertising or notice banner with a heading, an image and a button; click twice to change a text.",
             "Un banner publicitario o informativo con título, imagen y botón; haga clic dos veces para cambiar un texto.",
             "Un banner pubblicitario o informativo con titolo, immagine e pulsante; fai clic due volte per cambiare un testo.",
             "Une bannière publicitaire ou d'information avec titre, image et bouton ; cliquez deux fois pour modifier un texte."),
           T("Banner, Werbung, Anzeige, Aktion, Hinweis", "banner, advertisement, ad, promotion, notice", "banner, publicidad, anuncio, promoción",
             "banner, pubblicità, annuncio, promozione", "bannière, publicité, annonce, promotion"),
           "Banner 360 x 120 px: blasse Fläche, Überschrift (Text), Bildplatz rechts (Teil Image), Knopf (Teil Button).\n"
           "Visio: „Banner“ (SH-231, SH-238).", 360, 120,
           text=T("Sommerangebot\n{cp 1}Nur diese Woche", "Summer offer\n{cp 1}This week only", "Oferta de verano\n{cp 1}Solo esta semana",
                  "Offerta estiva\n{cp 1}Solo questa settimana", "Offre d'été\n{cp 1}Cette semaine seulement"))
    m.look(fill=PALE)
    m.cell("DisplayMode", "1")
    m.char_rows = [{"Color": INK, "Size": "11 pt", "Style": "1"}, {"Color": INK, "Size": "8 pt", "Style": "0"}]
    m.geom(box("0", "0", "Width", "Height", seed=2))
    m.text_box(P(16), plus("Height*0.5", P(14)), minus("Width", P(150)), minus("Height", P(44)), locx="0", valign=1, halign=0)
    four_points(m)
    category(m, "Wireframe;Media")
    i = WPart("Image")
    i.place("Sheet.1!Width-Sheet.1!User.P*64", "Sheet.1!Height*0.5", "Sheet.1!User.P*104", "Sheet.1!Height-Sheet.1!User.P*24")
    i.look(fill=SOFT)
    i.geom(box("0", "0", "Width", "Height", seed=1))
    i.geom(cross("0", "0", "Width", "Height"))
    m.part(i)
    b = WPart("Button", text=T("Mehr", "More", "Más", "Altro", "Plus"))
    b.place("Sheet.1!User.P*56", "Sheet.1!User.P*24", "Sheet.1!User.P*80", "Sheet.1!User.P*28")
    b.look(fill=DARK, text=WHITE, size=7)
    b.geom(box("0", "0", "Width", "Height", seed=3))
    b.text_box("Width*0.5", "Height*0.5", "Width", "Height")
    m.part(b)
    return m


def audio_player():
    m = WM("audio_player", "Audio player", T("Audioplayer", "Audio player", "Reproductor de audio", "Lettore audio", "Lecteur audio"),
           T("Ein Audioplayer mit Wiedergabe, Fortschritt, Zeit und Lautstärke.", "An audio player with play, progress, time and volume.",
             "Un reproductor de audio con reproducción, progreso, tiempo y volumen.", "Un lettore audio con riproduzione, avanzamento, tempo e volume.",
             "Un lecteur audio avec lecture, progression, durée et volume."),
           T("Audio, Audioplayer, Musik, Podcast, abspielen", "audio, audio player, music, podcast, play", "audio, reproductor, música, podcast",
             "audio, lettore, musica, podcast", "audio, lecteur, musique, podcast"),
           "Audioplayer 320 x 56 px: Wiedergabe, Fortschritt mit Knopf, Zeit (Text) und Lautsprecher (Teil Ink).\n"
           "Visio: „Audioplayer“ (SH-231, SH-238).", 320, 56, text=T("1:24", "1:24", "1:24", "1:24", "1:24"))
    m.look(fill=PALE, size=7)
    m.cell("DisplayMode", "1")
    m.geom(pill("0", "0", "Width", "Height"))
    m.geom(stroke(P(56), "Height*0.5", minus("Width", P(96)), "Height*0.5", comment="der Fortschritt"))
    m.text_box(minus("Width", P(92)), "Height*0.5", P(40), "Height", locx="0", halign=0)
    four_points(m)
    category(m, "Wireframe;Media")
    k = WPart("Ink")
    k.look(fill=DARK, weight=1)
    k.geom(tri([(P(24), minus("Height*0.5", P(8))), (P(38), "Height*0.5"), (P(24), plus("Height*0.5", P(8)))], comment="Wiedergabe"))
    k.geom(circle(plus(P(56), "(Width-User.P*152)*0.35"), "Height*0.5", P(5), comment="der Knopf"))
    x = minus("Width", P(40))
    k.geom(sec(poly([(x, minus("Height*0.5", P(3))), (plus(x, P(4)), minus("Height*0.5", P(3))), (plus(x, P(9)), minus("Height*0.5", P(7))),
                     (plus(x, P(9)), plus("Height*0.5", P(7))), (plus(x, P(4)), plus("Height*0.5", P(3))), (x, plus("Height*0.5", P(3)))]),
               comment="der Lautsprecher"))
    k.geom(sec([moveto(plus(x, P(13)), minus("Height*0.5", P(4))), arcto(plus(x, P(13)), plus("Height*0.5", P(4)), P(-2.5))], nofill=True))
    m.part(k)
    return m


def map_view():
    m = WM("map", "Map", T("Karte", "Map", "Mapa", "Mappa", "Carte"),
           T("Ein Kartenausschnitt mit Straßen und einer Ortsmarke.", "A map section with streets and a location pin.",
             "Un fragmento de mapa con calles y un marcador de ubicación.", "Un estratto di mappa con strade e un segnaposto.",
             "Un extrait de carte avec des rues et un repère."),
           T("Karte, Landkarte, Stadtplan, Ort, Standort, Navigation", "map, street map, location, place, navigation",
             "mapa, plano, ubicación, lugar, navegación", "mappa, cartina, posizione, luogo, navigazione",
             "carte, plan, emplacement, lieu, navigation"),
           "Karte 320 x 200 px: blasse Fläche, Straßen (Teil Roads), Ortsmarke in der Mitte (Teil Pin).\n"
           "Visio: „Karte“ (SH-231, SH-238).", 320, 200)
    m.look(fill=PALE)
    m.cell("DisplayMode", "1")
    m.geom(box("0", "0", "Width", "Height", seed=0))
    four_points(m)
    category(m, "Wireframe;Media")
    r = WPart("Roads")
    r.look(nofill=True, line=SOFT, weight=4)
    r.geom(strokes([("0", "Height*0.62", "Width", "Height*0.48"), ("Width*0.3", "0", "Width*0.42", "Height"),
                    ("Width*0.68", "0", "Width*0.6", "Height*0.55"), ("Width*0.6", "Height*0.55", "Width", "Height*0.85")], comment="die Straßen"))
    m.part(r)
    p = WPart("Pin")
    p.look(fill=DARK)
    cx, cy = "Width*0.5", plus("Height*0.5", P(10))
    p.geom(sec([moveto(cx, minus(cy, P(20))), arcto(minus(cx, P(9)), cy, P(-4)), arcto(plus(cx, P(9)), cy, P(-9)),
                arcto(cx, minus(cy, P(20)), P(-4))], noline=True, comment="die Ortsmarke"))
    m.part(p)
    w = WPart("Hole")
    w.look(fill=WHITE, noline=True)
    w.geom(circle(cx, cy, P(3.5), line=False))
    m.part(w)
    return m


def webcam_feed():
    m = WM("webcam_feed", "Webcam feed", T("Kamerabild", "Webcam feed", "Imagen de la cámara", "Immagine della webcam", "Image de la webcam"),
           T("Das Bild einer Kamera mit einer Person und der Marke „Live“.", "A camera picture with a person and the mark “Live”.",
             "La imagen de una cámara con una persona y la marca «En directo».", "L'immagine di una telecamera con una persona e il segno «Live».",
             "L'image d'une caméra avec une personne et la marque « En direct »."),
           T("Kamera, Webcam, Live, Videoanruf, Übertragung", "camera, webcam, live, video call, stream", "cámara, webcam, en directo, videollamada",
             "telecamera, webcam, diretta, videochiamata", "caméra, webcam, direct, appel vidéo"),
           "Kamerabild 320 x 240 px: graue Fläche, Person (Teil Person), Marke Live oben links (Teil Live).\n"
           "Visio: „Webcamfeed“ (SH-231, SH-238).", 320, 240)
    m.look(fill=SOFT)
    m.cell("DisplayMode", "1")
    m.geom(box("0", "0", "Width", "Height", seed=3))
    four_points(m)
    category(m, "Wireframe;Media")
    p = WPart("Person")
    p.look(fill=MID, noline=True)
    p.geom(circle("Width*0.5", "Height*0.62", "Height*0.14", line=False))
    p.geom(sec([moveto("Width*0.27", "0"), arcto("Width*0.73", "0", "-Height*0.3"), lineto("Width*0.27", "0")], noline=True))
    m.part(p)
    v = WPart("Live", text=T("Live", "Live", "En directo", "Live", "En direct"))
    v.place("Sheet.1!User.P*44", "Sheet.1!Height-Sheet.1!User.P*20", "Sheet.1!User.P*72", "Sheet.1!User.P*20")
    v.look(fill=DARK, text=WHITE, size=7, bold=True)
    v.geom(sec(poly([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")]), noline=True))
    v.text_box(plus("Width*0.5", P(6)), "Height*0.5", minus("Width", P(14)), "Height")
    v.geom(circle(P(10), "Height*0.5", P(3), line=False))
    m.part(v)
    return m


def chart():
    m = WM("chart", "Chart placeholder", T("Diagramm", "Chart", "Gráfico", "Grafico", "Graphique"),
           T("Platzhalter für ein Diagramm mit Achsen und Balken.", "A placeholder for a chart with axes and bars.",
             "Marcador de posición para un gráfico con ejes y barras.", "Segnaposto per un grafico con assi e barre.",
             "Espace réservé pour un graphique avec axes et barres."),
           T("Diagramm, Grafik, Balken, Statistik, Chart", "chart, graph, bars, statistics", "gráfico, barras, estadística",
             "grafico, barre, statistica", "graphique, barres, statistiques"),
           "Diagramm 320 x 200 px: Achsen und fünf Balken (Teil Bars).  Visio: „Diagramme“ (SH-231, SH-238).", 320, 200)
    m.look()
    m.cell("DisplayMode", "1")
    m.geom(box("0", "0", "Width", "Height", seed=1))
    m.geom(strokes([(P(24), P(20), P(24), minus("Height", P(16))), (P(24), P(20), minus("Width", P(16)), P(20))], comment="die Achsen"))
    four_points(m)
    category(m, "Wireframe;Media")
    b = WPart("Bars")
    b.look(fill=SOFT)
    for k, h in enumerate((0.35, 0.6, 0.45, 0.8, 0.55)):
        x0 = f"User.P*36+(Width-User.P*64)*{n(k / 5)}"
        x1 = f"User.P*36+(Width-User.P*64)*{n((k + 0.7) / 5)}"
        b.geom(box(x0, P(20), x1, f"User.P*20+(Height-User.P*48)*{n(h)}", seed=k))
    m.part(b)
    return m


def video():
    m = WM("video", "Video placeholder", T("Video", "Video", "Vídeo", "Video", "Vidéo"),
           T("Platzhalter für ein Video mit Wiedergabeknopf.", "A placeholder for a video with a play button.",
             "Marcador de posición para un vídeo con botón de reproducción.", "Segnaposto per un video con pulsante di riproduzione.",
             "Espace réservé pour une vidéo avec bouton de lecture."),
           T("Video, Film, Platzhalter, abspielen", "video, film, placeholder, play", "vídeo, película, marcador de posición",
             "video, filmato, segnaposto", "vidéo, film, espace réservé"),
           "Video 320 x 180 px: graue Fläche mit Wiedergabeknopf (Teil Play), ohne Steuerleiste.  Visio: „Video“ (SH-231, SH-238).",
           320, 180)
    m.look(fill=SOFT)
    m.cell("DisplayMode", "1")
    m.geom(box("0", "0", "Width", "Height", seed=0))
    four_points(m)
    category(m, "Wireframe;Media")
    p = WPart("Play")
    p.look(fill=DARK)
    p.geom(circle("Width*0.5", "Height*0.5", P(22), fill=False))
    p.geom(tri([(minus("Width*0.5", P(7)), plus("Height*0.5", P(11))), (plus("Width*0.5", P(11)), "Height*0.5"),
                (minus("Width*0.5", P(7)), minus("Height*0.5", P(11)))]))
    m.part(p)
    return m


def background():
    m = WM("background", "Background area", T("Hintergrund", "Background", "Fondo", "Sfondo", "Arrière-plan"),
           T("Eine blasse Fläche für den Hintergrund eines Bereichs; legen Sie sie nach hinten.",
             "A pale area for the background of a section; send it to the back.",
             "Un área pálida para el fondo de una sección; envíela al fondo.", "Un'area chiara per lo sfondo di una sezione; portala in secondo piano.",
             "Une zone pâle pour l'arrière-plan d'une section ; mettez-la à l'arrière."),
           T("Hintergrund, Fläche, Hintergrundfläche, Bereich", "background, area, backdrop, section", "fondo, área, sección",
             "sfondo, area, sezione", "arrière-plan, fond, zone, section"),
           "Hintergrund 360 x 640 px: blasse Fläche ohne Linie.  Visio: „Hintergrund“ (SH-231, SH-238).", 360, 640)
    m.look(fill=PALE, noline=True)
    m.geom(sec(poly([("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height")]), noline=True))
    four_points(m)
    category(m, "Wireframe;Media")
    return m


def masters(folder):
    """the masters this module gives the folder, in order"""
    if folder in ("wf_mobile_media", "wf_web_media"):
        return [icon_placeholder(), image_round(), banner(), audio_player(), map_view(), webcam_feed(), chart(), video(), background()], {}
    return [], {}

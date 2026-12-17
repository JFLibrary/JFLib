#!/usr/bin/env python3
# make_escape_plan.py -- (JD34) writes the stencil stencils/escape_plan (SH-E08 Flucht- und
# Rettungspläne).  Deterministic; run it after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_escape_plan.py
#
# The plan follows the system of DIN ISO 23601 (escape and evacuation plan signs): a header with the
# words "Flucht- und Rettungsplan" on safety green (height 7 % of the plan's smaller side, capitals at
# least 60 % of it), the floor plan of JD31 (walls, doors, stairs) with the escape routes in green and
# the direction arrows, the location of the viewer ("Sie sind hier"), the safety equipment, the
# assembly point, an overview plan, a legend, the notices for fire and accidents and the plan's data
# (designer, facility, floor, date and revision, plan number).  Safety signs at least 7 mm on paper
# (here 10 mm, paper size: they keep their size on a page of any scale).
#
# Signs: the user's decision of JD31 holds -- own pictograms, no tracing of the graphics of ISO
# 7010; the shapes and the safety colours after ISO 3864-1 (green: safe condition, red: fire
# equipment), fixed because the colour is the sign's meaning (a justified exception of the style
# rules, like the safety signs of SH-274).  DIN ISO 23601 asks for the signs of ISO 7010 (5 k): a
# plan from these shapes follows the system of the standard, its signs are our own (stencils/README.md).
# The plan's world is fixed too: white ground, black lines, light green routes.
#
# (JD34b) The whole list, in the stencil's order: the six quick shapes (emergency exit, escape direction,
# you are here, first aid, fire extinguisher, assembly point); the other safe-condition signs (emergency
# exit window, direction sign -- its arrow turns in steps of 45° on the upright field --, emergency
# telephone, defibrillator, eye wash, safety shower, stretcher, evacuation aid for people with
# disabilities); the fire equipment signs (fire alarm call point, fire hose reel, fire ladder, fire
# emergency telephone, fire-fighting equipment, fire blanket, dry riser); the plan's elements (escape
# route, stairs and lift in real size, header, legend frame and legend text, overview plan and the plan
# section in it, the two notices, the plan's data).  Pictograms in the JD31 sign style
# (stencils/make_signs.py): plain, angular, every surface a figure of its own beside the others with
# gaps (Visio fills even-odd), small inner forms as holes, arcs only for round things (discs, the hose's
# coils).

import math

import plans_common
from plans_common import Master, write_stencil, LANGS, q, n, moveto, lineto, ellipse, rect, poly, W, H
from make_net_docs import kw, L, prop5, five_user
from make_signs import part_text, P, R, C, box, rotated

plans_common.TAG = "JD34"
GEN = "make_escape_plan.py"
FOLDER = "escape_plan"

GREEN, RED, BLACK, WHITE = "#237F52", "#C1121C", "#1E1E1E", "#FFFFFF"
ROUTE1, ROUTE2 = "#9FD3AB", "#CFEBD5"
SIGN = 10.0   # mm on paper


def sign(file, name_u, names, prompts, keywords, comment, colour, pieces):
    """a safety sign: the square in the safety colour (the group), the own pictogram in white (part Pictogram)"""
    m = Master(file, name_u, names, prompts, keywords, comment=comment)
    m.cells(Width=L(SIGN, 0.4), Height=L(SIGN, 0.4), FillForegnd=colour, FillBkgnd=colour, FillPattern="1", LinePattern="0",
            ShdwPattern="0", SelectMode="0", DisplayMode="1")
    m.user([("msvShapeCategories", q("EscapePlan;SafetySign"))])
    m.geom(rect("0", "0", "Width", "Height"), noline=True, comment="das Feld in der Sicherheitsfarbe")
    m.connections([("Width*0.5", "Height*0.5")])
    m.part("Pictogram", part_text(WHITE, pieces))
    return m


def prompt(kind, what):
    """the prompt of a sign: kind (safe / fire) and what the pictogram shows"""
    head = {"safe": kw("Rettungszeichen", "Safe condition sign", "Señal de salvamento", "Segnale di salvataggio", "Signal de sauvetage"),
            "fire": kw("Brandschutzzeichen", "Fire equipment sign", "Señal de equipo contra incendios", "Segnale antincendio",
                       "Signal de matériel d'incendie")}[kind]
    tail = {"safe": kw("Grün nach ISO 3864-1, eigenes Piktogramm", "green after ISO 3864-1, own pictogram",
                       "verde según ISO 3864-1, pictograma propio", "verde secondo ISO 3864-1, pittogramma proprio",
                       "vert selon ISO 3864-1, pictogramme propre"),
            "fire": kw("Rot nach ISO 3864-1, eigenes Piktogramm", "red after ISO 3864-1, own pictogram",
                       "rojo según ISO 3864-1, pictograma propio", "rosso secondo ISO 3864-1, pittogramma proprio",
                       "rouge selon ISO 3864-1, pictogramme propre")}[kind]
    return {l: f"{head[l]}: {what[l]}; {tail[l]}." for l in LANGS}


def emergency_exit():
    frame = [(0.52, 0.56), (0.52, 0.86), (0.86, 0.86), (0.86, 0.14), (0.80, 0.14), (0.80, 0.80), (0.58, 0.80), (0.58, 0.56)]
    arrow = [(0.12, 0.40), (0.60, 0.40), (0.60, 0.33), (0.77, 0.46), (0.60, 0.59), (0.60, 0.52), (0.12, 0.52)]
    return sign("emergency_exit", "Emergency exit",
                kw("Notausgang", "Emergency exit", "Salida de emergencia", "Uscita di emergenza", "Sortie de secours"),
                prompt("safe", kw("ein Pfeil in eine Türöffnung", "an arrow into a doorway", "una flecha hacia una puerta",
                                  "una freccia verso una porta", "une flèche vers une porte")),
                kw("Notausgang, Ausgang, Fluchtweg, Rettungsweg, Tür, Rettungszeichen", "emergency exit, exit, escape route, door, safety sign",
                   "salida de emergencia, salida, evacuación, vía de evacuación, puerta, señal",
                   "uscita di emergenza, uscita, via di fuga, evacuazione, porta, segnale",
                   "sortie de secours, sortie, évacuation, chemin d'évacuation, porte, signal"),
                "Notausgang (SH-E08): eigenes Piktogramm, ein Pfeil durch die Türzarge in die Öffnung (die linke Zarge mit\n"
                "Fugen um den Schaft); Grün nach ISO 3864-1.", GREEN,
                [(P(frame), "Zarge und Sturz"), (R(0.52, 0.14, 0.58, 0.36), "linke Zarge unten"), (P(arrow), "Pfeil")])


def first_aid():
    cross = [(0.38, 0.16), (0.62, 0.16), (0.62, 0.38), (0.84, 0.38), (0.84, 0.62), (0.62, 0.62), (0.62, 0.84), (0.38, 0.84),
             (0.38, 0.62), (0.16, 0.62), (0.16, 0.38), (0.38, 0.38)]
    return sign("first_aid", "First aid",
                kw("Erste Hilfe", "First aid", "Primeros auxilios", "Pronto soccorso", "Premiers secours"),
                prompt("safe", kw("ein Kreuz", "a cross", "una cruz", "una croce", "une croix")),
                kw("Erste Hilfe, Verbandkasten, Sanitäter, Sanitätsraum, Kreuz, Rettungszeichen",
                   "first aid, first-aid kit, first-aider, first-aid room, cross, safety sign",
                   "primeros auxilios, botiquín, socorrista, enfermería, cruz, señal",
                   "pronto soccorso, cassetta di pronto soccorso, soccorritore, infermeria, croce, segnale",
                   "premiers secours, trousse de secours, secouriste, infirmerie, croix, signal"),
                "Erste Hilfe (SH-E08): griechisches Kreuz aus fünf gleichen Quadraten; Grün nach ISO 3864-1.", GREEN,
                [(P(cross), "Kreuz")])


def assembly_point():
    arrow = [(0.10, 0.465), (0.25, 0.465), (0.25, 0.41), (0.36, 0.5), (0.25, 0.59), (0.25, 0.535), (0.10, 0.535)]
    pieces = [(P(rotated(arrow, a)), "vier Pfeile zur Mitte" if a == 0 else None) for a in (0, 90, 180, 270)]
    pieces.append((C(0.5, 0.5, 0.09), "die Mitte"))
    return sign("assembly_point", "Assembly point",
                kw("Sammelstelle", "Assembly point", "Punto de reunión", "Punto di raccolta", "Point de rassemblement"),
                prompt("safe", kw("vier Pfeile zu einem Punkt", "four arrows to a point", "cuatro flechas hacia un punto",
                                  "quattro frecce verso un punto", "quatre flèches vers un point")),
                kw("Sammelstelle, Sammelplatz, Treffpunkt, Evakuierung, Rettungszeichen",
                   "assembly point, muster point, meeting point, evacuation, safety sign",
                   "punto de reunión, punto de encuentro, lugar de reunión, evacuación, señal",
                   "punto di raccolta, punto di ritrovo, luogo sicuro, evacuazione, segnale",
                   "point de rassemblement, point de ralliement, lieu de rassemblement, évacuation, signal"),
                "Sammelstelle (SH-E08): eigenes Piktogramm, vier Pfeile von den Seiten zu einer Scheibe; Grün nach ISO 3864-1.",
                GREEN, pieces)


def fire_extinguisher():
    body = [(0.40, 0.14), (0.62, 0.14), (0.62, 0.60), (0.58, 0.66), (0.44, 0.66), (0.40, 0.60)]
    hose = [(0.58, 0.74), (0.80, 0.74), (0.80, 0.36), (0.76, 0.36), (0.76, 0.70), (0.58, 0.70)]
    lever = [(0.44, 0.79), (0.70, 0.85), (0.70, 0.89), (0.44, 0.83)]
    return sign("fire_extinguisher", "Fire extinguisher",
                kw("Feuerlöscher", "Fire extinguisher", "Extintor", "Estintore", "Extincteur"),
                prompt("fire", kw("ein Löscher mit Schlauch", "an extinguisher with its hose", "un extintor con manguera",
                                  "un estintore con tubo", "un extincteur avec son tuyau")),
                kw("Feuerlöscher, Löscher, Handfeuerlöscher, Brandschutz, Löschen, Brandschutzzeichen",
                   "fire extinguisher, extinguisher, portable extinguisher, fire safety, extinguishing, fire sign",
                   "extintor, extintor portátil, protección contra incendios, extinción, señal",
                   "estintore, estintore portatile, antincendio, spegnimento, segnale",
                   "extincteur, extincteur portatif, incendie, extinction, signal"),
                "Feuerlöscher (SH-E08): eigenes Piktogramm, Behälter mit Schild (Loch), Ventil, Hebel, Schlauch und Düse, je\n"
                "mit Fuge; Rot nach ISO 3864-1.", RED,
                [(P(body, [box(0.44, 0.32, 0.58, 0.46)]), "Behälter mit Schild"), (R(0.46, 0.69, 0.56, 0.75), "Ventil"),
                 (P(lever), "Hebel"), (P(hose), "Schlauch"), (R(0.75, 0.24, 0.81, 0.33), "Düse")])


def fire_alarm():
    return sign("fire_alarm", "Fire alarm call point",
                kw("Brandmelder", "Fire alarm call point", "Pulsador de alarma", "Pulsante di allarme", "Déclencheur manuel"),
                prompt("fire", kw("ein Kasten mit Knopf", "a box with a button", "una caja con botón", "una scatola con pulsante",
                                  "un boîtier avec bouton")),
                kw("Brandmelder, Feuermelder, Handfeuermelder, Alarm, Brandschutzzeichen",
                   "fire alarm, call point, manual call point, manual alarm, fire sign",
                   "pulsador de alarma, pulsador manual, alarma de incendio, alarma, señal",
                   "pulsante di allarme, pulsante manuale, allarme incendio, allarme, segnale",
                   "déclencheur manuel, bouton d'alarme, alarme incendie, alarme, signal"),
                "Brandmelder (SH-E08): eigenes Piktogramm, Kasten (Rahmen) mit rundem Knopf; Rot nach ISO 3864-1.", RED,
                [(P(box(0.18, 0.18, 0.82, 0.82), [box(0.26, 0.26, 0.74, 0.74)]), "Kasten"), (C(0.5, 0.5, 0.14), "Knopf")])


# ------------------------------------------------------------------------------- further signs (JD34b)

def arrow_pts(x0, x1, cy, shaft, head, head_len):
    """a filled arrow to the right from x0 to x1 on the height cy: half thickness of the shaft, half height and
    length of the head"""
    xb = x1 - head_len
    return [(x0, cy - shaft), (xb, cy - shaft), (xb, cy - head), (x1, cy), (xb, cy + head), (xb, cy + shaft), (x0, cy + shaft)]


def fit(pts, s, cx, cy):
    """points scaled by s about the middle of the field and moved so that the middle comes to cx, cy"""
    return [(cx + s * (x - 0.5), cy + s * (y - 0.5)) for x, y in pts]


def emergency_exit_window():
    panes = [box(0.17, 0.59, 0.31, 0.72), box(0.37, 0.59, 0.51, 0.72), box(0.17, 0.4, 0.31, 0.53), box(0.37, 0.4, 0.51, 0.53)]
    frame = P(box(0.11, 0.34, 0.57, 0.78), panes)
    return sign("emergency_exit_window", "Emergency exit window",
                kw("Notausstieg", "Emergency exit window", "Ventana de evacuación", "Finestra di emergenza", "Fenêtre de secours"),
                prompt("safe", kw("ein Pfeil aus einem Fenster", "an arrow out of a window", "una flecha que sale por una ventana",
                                  "una freccia che esce da una finestra", "une flèche qui sort par une fenêtre")),
                kw("Notausstieg, Rettungsausstieg, Fenster, Ausstieg, Rettungsweg, Rettungszeichen",
                   "emergency exit window, rescue window, window, exit, escape route, safety sign",
                   "ventana de evacuación, ventana de rescate, ventana, salida, evacuación, señal",
                   "finestra di emergenza, finestra di soccorso, finestra, uscita, via di fuga, segnale",
                   "fenêtre de secours, fenêtre d'évacuation, fenêtre, sortie, évacuation, signal"),
                "Notausstieg (SH-E08): eigenes Piktogramm, ein Fenster mit Fensterbank (Rahmen eine Fläche, die rechte Laibung\n"
                "mit Fugen um den Schaft), der Pfeil aus der Öffnung nach draußen; Grün nach ISO 3864-1.", GREEN,
                [(frame, "Fensterrahmen mit Kreuz, die vier Scheiben Löcher"), (R(0.07, 0.23, 0.61, 0.29), "Fensterbank"),
                 (P(arrow_pts(0.61, 0.9, 0.56, 0.05, 0.13, 0.14)), "Pfeil auf der Höhe des Kämpfers")])


DIRS = kw("Rechts;Rechts oben;Oben;Links oben;Links;Links unten;Unten;Rechts unten",
          "Right;Up right;Up;Up left;Left;Down left;Down;Down right",
          "Derecha;Arriba a la derecha;Arriba;Arriba a la izquierda;Izquierda;Abajo a la izquierda;Abajo;Abajo a la derecha",
          "Destra;In alto a destra;In alto;In alto a sinistra;Sinistra;In basso a sinistra;In basso;In basso a destra",
          "Droite;En haut à droite;Haut;En haut à gauche;Gauche;En bas à gauche;Bas;En bas à droite")


def term(k, var):
    """+k*var as a formula piece (empty for 0)"""
    if abs(k) < 1e-9:
        return ""
    return f"+{n(k)}*{var}" if k > 0 else f"-{n(-k)}*{var}"


def turned(dx, dy):
    """a point dx, dy (fractions of the side) from the middle, turned by the direction of the group (User.C, User.Sn)"""
    return (f"Width*(0.5{term(dx, 'Sheet.1!User.C')}{term(-dy, 'Sheet.1!User.Sn')})",
            f"Height*(0.5{term(dx, 'Sheet.1!User.Sn')}{term(dy, 'Sheet.1!User.C')})")


def direction_sign():
    m = Master("direction_sign", "Direction sign",
               kw("Richtungsangabe", "Direction sign", "Señal de dirección", "Segnale di direzione", "Indication de direction"),
               kw("Rettungszeichen Richtungsangabe: weißer Pfeil auf Grün (ISO 3864-1); die Richtung in 45°-Schritten in den Shape-Daten "
                  "und im Kontextmenü, das Feld bleibt gerade.",
                  "Safe condition sign direction: a white arrow on green (ISO 3864-1); the direction in steps of 45° in the shape data "
                  "and the context menu, the field stays upright.",
                  "Señal de salvamento de dirección: flecha blanca sobre verde (ISO 3864-1); la dirección en pasos de 45° en los datos "
                  "y el menú contextual.",
                  "Segnale di salvataggio di direzione: freccia bianca su verde (ISO 3864-1); la direzione a passi di 45° nei dati "
                  "e nel menu contestuale.",
                  "Signal de sauvetage de direction : flèche blanche sur vert (ISO 3864-1) ; la direction par pas de 45° dans les "
                  "données et le menu contextuel."),
               kw("Richtungsangabe, Richtungspfeil, Pfeil, Fluchtrichtung, Rettungsweg, Zusatzzeichen, Rettungszeichen",
                  "direction sign, direction arrow, arrow, escape direction, escape route, supplementary sign, safety sign",
                  "señal de dirección, flecha, dirección de evacuación, vía de evacuación, señal adicional, señal",
                  "segnale di direzione, freccia, direzione di fuga, via di fuga, segnale supplementare, segnale",
                  "indication de direction, flèche, sens d'évacuation, chemin d'évacuation, panneau additionnel, signal"),
               comment="Richtungsangabe (SH-E08, DIN ISO 23601 7.3 b): Zusatzzeichen, weißer Pfeil mit rechtwinkliger Spitze (nach\n"
                       "der Art von ISO 3864-3, eigene Maße: Spitze halb so lang wie hoch, Schaft 0,16 der Seite) auf dem grünen\n"
                       "Quadrat; die Richtung (Prop.Direction, Kontextmenü) dreht nur den Pfeil, in 45°-Schritten (User.C, User.Sn).")
    m.cells(Width=L(SIGN, 0.4), Height=L(SIGN, 0.4), FillForegnd=GREEN, FillBkgnd=GREEN, FillPattern="1", LinePattern="0",
            ShdwPattern="0", SelectMode="0", DisplayMode="1")
    m.user([("D", "MAX(0,LOOKUP(Prop.Direction,Prop.Direction.Format))", None, "Richtung: 0 rechts, je 45° gegen den Uhrzeigersinn"),
            ("C", "COS(User.D*0.785398163)"), ("Sn", "SIN(User.D*0.785398163)"),
            ("msvShapeCategories", q("EscapePlan;SafetySign"))])
    m.raw("[Property]\n" + prop5("Direction", 1, kw("Richtung", "Direction", "Dirección", "Direzione", "Direction"),
                                 kw("Richtung des Pfeils", "Direction of the arrow", "Dirección de la flecha", "Direzione della freccia",
                                    "Direction de la flèche"),
                                 value={l: DIRS[l].split(";")[0] for l in LANGS}, fmt=DIRS))
    m.geom(rect("0", "0", "Width", "Height"), noline=True, comment="das Feld in der Sicherheitsfarbe")
    m.connections([("Width*0.5", "Height*0.5")])
    acts = [{"name": "Direction", "menu": kw("Richtung", "Direction", "Dirección", "Direzione", "Direction")}]
    for i in range(8):
        acts.append({"name": f"Direction{i}", "action": f'SETF(GETREF(Prop.Direction),"INDEX({i},Prop.Direction.Format)")',
                     "checked": f"User.D={i}", "flyout": True, "menu": {l: DIRS[l].split(";")[i] for l in LANGS}})
    m.actions(acts)
    arrow = [(-0.36, -0.08), (0.1, -0.08), (0.1, -0.26), (0.36, 0), (0.1, 0.26), (0.1, 0.08), (-0.36, 0.08)]
    m.part("Pictogram", part_text(WHITE, [(poly([turned(x, y) for x, y in arrow]), "Pfeil, gedreht um die Mitte")]))
    return m


# the telephone handset (upright, the cups to the right; turned by the signs that use it)
HANDSET = [(0.34, 0.86), (0.58, 0.86), (0.65, 0.76), (0.65, 0.24), (0.58, 0.14), (0.34, 0.14), (0.34, 0.3), (0.5, 0.33),
           (0.5, 0.67), (0.34, 0.7)]


def emergency_phone():
    c = (0.43, 0.43)
    hs = rotated(fit(HANDSET, 0.8, *c), 45, c)
    waves = [rotated([(c[0] + d, c[1] - h), (c[0] + d + 0.045, c[1] - h), (c[0] + d + 0.045, c[1] + h), (c[0] + d, c[1] + h)], 45, c)
             for d, h in ((0.22, 0.07), (0.3, 0.11), (0.38, 0.15))]
    return sign("emergency_phone", "Emergency telephone",
                kw("Notruftelefon", "Emergency telephone", "Teléfono de emergencia", "Telefono di emergenza", "Téléphone d'urgence"),
                prompt("safe", kw("ein Telefonhörer, der klingelt", "a ringing telephone handset", "un auricular que suena",
                                  "una cornetta che squilla", "un combiné qui sonne")),
                kw("Notruftelefon, Notruf, Telefon, Telefonhörer, Hilfe rufen, Rettungszeichen",
                   "emergency telephone, emergency call, telephone, handset, call for help, safety sign",
                   "teléfono de emergencia, llamada de emergencia, teléfono, auricular, señal",
                   "telefono di emergenza, chiamata di emergenza, telefono, cornetta, segnale",
                   "téléphone d'urgence, appel d'urgence, téléphone, combiné, signal"),
                "Notruftelefon (SH-E08): eigenes Piktogramm, eckiger Hörer (eine Fläche), schräg, daneben drei kurze Striche\n"
                "für das Klingeln, je mit Fuge; Grün nach ISO 3864-1.", GREEN,
                [(P(hs), "Hörer")] + [(P(w), "Klingeln" if i == 0 else None) for i, w in enumerate(waves)])


def defibrillator():
    heart = [(0.5, 0.15), (0.85, 0.5), (0.85, 0.67), (0.73, 0.8), (0.61, 0.8), (0.5, 0.69), (0.39, 0.8), (0.27, 0.8), (0.15, 0.67),
             (0.15, 0.5)]
    bolt = [(0.53, 0.68), (0.62, 0.68), (0.54, 0.53), (0.61, 0.53), (0.45, 0.29), (0.5, 0.46), (0.42, 0.46)]
    return sign("defibrillator", "Defibrillator",
                kw("Defibrillator (AED)", "Defibrillator", "Desfibrilador (DEA)", "Defibrillatore (DAE)", "Défibrillateur (DAE)"),
                prompt("safe", kw("ein Herz mit einem Blitz", "a heart with a lightning bolt", "un corazón con un rayo",
                                  "un cuore con un fulmine", "un cœur avec un éclair")),
                kw("Defibrillator, AED, Herz, Wiederbelebung, Erste Hilfe, Rettungszeichen",
                   "defibrillator, AED, heart, resuscitation, first aid, safety sign",
                   "desfibrilador, DEA, corazón, reanimación, primeros auxilios, señal",
                   "defibrillatore, DAE, cuore, rianimazione, pronto soccorso, segnale",
                   "défibrillateur, DAE, cœur, réanimation, premiers secours, signal"),
                "Defibrillator (SH-E08): eigenes Piktogramm, eckiges Herz mit einem Blitz als Loch; Grün nach ISO 3864-1.", GREEN,
                [(P(heart, [bolt]), "Herz mit Blitz")])


def eye_wash():
    eye = [(0.14, 0.67), (0.32, 0.84), (0.68, 0.84), (0.86, 0.67), (0.68, 0.5), (0.32, 0.5)]
    lid = [(0.23, 0.67), (0.36, 0.79), (0.64, 0.79), (0.77, 0.67), (0.64, 0.55), (0.36, 0.55)]
    jet = [(0.3, 0.29), (0.35, 0.29), (0.47, 0.45), (0.44, 0.46)]
    bowl = [(0.22, 0.25), (0.78, 0.25), (0.7, 0.14), (0.3, 0.14)]
    return sign("eye_wash", "Eye wash station",
                kw("Augenspüleinrichtung", "Eye wash station", "Lavaojos", "Lavaocchi", "Douche oculaire"),
                prompt("safe", kw("ein Auge über zwei Wasserstrahlen", "an eye above two jets of water", "un ojo sobre dos chorros de agua",
                                  "un occhio sopra due getti d'acqua", "un œil au-dessus de deux jets d'eau")),
                kw("Augenspüleinrichtung, Augendusche, Augenspülung, Auge, Wasser, Erste Hilfe, Rettungszeichen",
                   "eye wash station, eye wash, eye shower, eye, water, first aid, safety sign",
                   "lavaojos, ducha ocular, ojo, agua, primeros auxilios, señal",
                   "lavaocchi, doccia oculare, occhio, acqua, pronto soccorso, segnale",
                   "douche oculaire, lave-œil, œil, eau, premiers secours, signal"),
                "Augenspüleinrichtung (SH-E08): eigenes Piktogramm, eckiges Auge (Umriss mit Loch, die Pupille darin), darunter\n"
                "zwei Wasserstrahlen aus einem Becken, je mit Fuge; Grün nach ISO 3864-1.", GREEN,
                [(P(eye, [lid]), "Auge"), (C(0.5, 0.67, 0.07), "Pupille im Loch"), (P(jet), "Strahlen"),
                 (P([(1 - x, y) for x, y in jet]), None), (P(bowl), "Becken")])


def safety_shower():
    pipe = [(0.12, 0.86), (0.6, 0.86), (0.6, 0.74), (0.54, 0.74), (0.54, 0.8), (0.12, 0.8)]
    head = [(0.4, 0.64), (0.74, 0.64), (0.64, 0.71), (0.5, 0.71)]
    drops = [[(x, 0.52), (x + 0.035, 0.52), (x + 0.035 + d, 0.6), (x + d, 0.6)] for x, d in ((0.41, -0.03), (0.555, 0.0), (0.7, 0.03))]
    body = [(0.47, 0.36), (0.67, 0.36), (0.67, 0.24), (0.63, 0.24), (0.63, 0.12), (0.585, 0.12), (0.585, 0.24), (0.555, 0.24),
            (0.555, 0.12), (0.51, 0.12), (0.51, 0.24), (0.47, 0.24)]
    return sign("safety_shower", "Safety shower",
                kw("Notdusche", "Safety shower", "Ducha de emergencia", "Doccia di emergenza", "Douche de sécurité"),
                prompt("safe", kw("eine Person unter einer Dusche", "a person under a shower", "una persona bajo una ducha",
                                  "una persona sotto una doccia", "une personne sous une douche")),
                kw("Notdusche, Körperdusche, Sicherheitsdusche, Dusche, Wasser, Erste Hilfe, Rettungszeichen",
                   "safety shower, emergency shower, body shower, shower, water, first aid, safety sign",
                   "ducha de emergencia, ducha de seguridad, ducha, agua, primeros auxilios, señal",
                   "doccia di emergenza, doccia di sicurezza, doccia, acqua, pronto soccorso, segnale",
                   "douche de sécurité, douche d'urgence, douche, eau, premiers secours, signal"),
                "Notdusche (SH-E08): eigenes Piktogramm, Rohr und Brausekopf, drei Wasserstriche, darunter eine eckige Figur, je\n"
                "mit Fuge; Grün nach ISO 3864-1.", GREEN,
                [(P(pipe), "Rohr"), (P(head), "Brausekopf")] + [(P(d), "Wasser" if i == 0 else None) for i, d in enumerate(drops)]
                + [(C(0.57, 0.44, 0.05), "Kopf"), (P(body), "Rumpf und Beine")])


def stretcher():
    bed = [(0.08, 0.44), (0.16, 0.44), (0.16, 0.41), (0.84, 0.41), (0.84, 0.44), (0.92, 0.44), (0.92, 0.49), (0.84, 0.49),
           (0.84, 0.52), (0.16, 0.52), (0.16, 0.49), (0.08, 0.49)]
    body = [(0.33, 0.56), (0.84, 0.56), (0.84, 0.63), (0.6, 0.63), (0.56, 0.67), (0.33, 0.67)]
    return sign("stretcher", "Stretcher",
                kw("Krankentrage", "Stretcher", "Camilla", "Barella", "Civière"),
                prompt("safe", kw("eine liegende Person auf einer Trage", "a person lying on a stretcher",
                                  "una persona tumbada en una camilla", "una persona sdraiata su una barella",
                                  "une personne allongée sur une civière")),
                kw("Krankentrage, Trage, Rettungstrage, Krankentransport, Erste Hilfe, Rettungszeichen",
                   "stretcher, litter, rescue stretcher, patient transport, first aid, safety sign",
                   "camilla, camilla de rescate, transporte de heridos, primeros auxilios, señal",
                   "barella, barella di soccorso, trasporto feriti, pronto soccorso, segnale",
                   "civière, brancard, transport de blessés, premiers secours, signal"),
                "Krankentrage (SH-E08): eigenes Piktogramm, Trage von der Seite (Liegefläche mit Griffen, zwei Füße), darauf\n"
                "eine liegende eckige Figur, je mit Fuge; Grün nach ISO 3864-1.", GREEN,
                [(P(bed), "Trage mit Griffen"), (R(0.24, 0.29, 0.3, 0.38), "Füße"), (R(0.7, 0.29, 0.76, 0.38), None),
                 (C(0.24, 0.62, 0.055), "Kopf"), (P(body), "Körper")])


def evacuation_aid():
    # die Treppe fällt nach rechts (Stufen 0,2 breit, 0,08 hoch); die Raupe liegt mit Fuge über den Stufenkanten
    # (Linie L), Stuhl und Figur aufrecht darüber
    steps = [(0.1, 0.12), (0.9, 0.12), (0.9, 0.18), (0.7, 0.18), (0.7, 0.26), (0.5, 0.26), (0.5, 0.34), (0.3, 0.34), (0.3, 0.42),
             (0.1, 0.42)]

    def edge(x):
        return 0.42 - 0.4 * (x - 0.3)
    track = [(0.24, edge(0.24) + 0.03), (0.76, edge(0.76) + 0.03), (0.76, edge(0.76) + 0.08), (0.24, edge(0.24) + 0.08)]
    chair = [(0.2, 0.86), (0.35, 0.86), (0.35, 0.58), (0.63, 0.58), (0.63, 0.4), (0.58, 0.4), (0.58, 0.53), (0.3, 0.53), (0.3, 0.81),
             (0.2, 0.81)]
    person = [(0.38, 0.61), (0.66, 0.61), (0.66, 0.4), (0.78, 0.4), (0.78, 0.44), (0.72, 0.44), (0.72, 0.67), (0.5, 0.67), (0.5, 0.76),
              (0.38, 0.76)]
    pieces = [(P(steps), "Treppe"), (P(track), "Raupe"), (P(chair), "Stuhl mit Schiebegriff"), (P(person), "sitzende Figur"),
              (C(0.44, 0.835, 0.045), "Kopf")]
    return sign("evacuation_aid", "Evacuation aid",
                kw("Evakuierungshilfe", "Evacuation aid", "Ayuda de evacuación", "Ausilio di evacuazione", "Aide à l'évacuation"),
                prompt("safe", kw("eine sitzende Person in einem Evakuierungsstuhl auf einer Treppe",
                                  "a seated person in an evacuation chair on a stair", "una persona sentada en una silla de evacuación en una escalera",
                                  "una persona seduta su una sedia di evacuazione su una scala",
                                  "une personne assise dans une chaise d'évacuation dans un escalier")),
                kw("Evakuierungshilfe, Evakuierungsstuhl, Rettungsstuhl, Treppe, Behinderung, Barrierefrei, Rettungszeichen",
                   "evacuation aid, evacuation chair, stair chair, stairs, disability, accessible, safety sign",
                   "ayuda de evacuación, silla de evacuación, escalera, discapacidad, accesible, señal",
                   "ausilio di evacuazione, sedia di evacuazione, scala, disabilità, accessibile, segnale",
                   "aide à l'évacuation, chaise d'évacuation, escalier, handicap, accessible, signal"),
                "Evakuierungshilfe (SH-E08, DIN ISO 23601 7.3 e, für Menschen mit Behinderung): eigenes Piktogramm, ein\n"
                "Evakuierungsstuhl mit Schiebegriff und sitzender eckiger Figur, schräg auf einer Treppe, je mit Fuge; Grün nach\n"
                "ISO 3864-1.", GREEN, pieces)


# ------------------------------------------------------------------------------- further fire equipment signs (JD34b)

def flame(x0, y0, s):
    """an own angular flame: base x0 .. x0+s, from y0 up (three tongues, the middle one highest)"""
    pts = [(0, 0), (1, 0), (1, 0.45), (0.82, 0.8), (0.76, 0.5), (0.6, 0.75), (0.5, 1.15), (0.38, 0.72), (0.24, 0.52), (0.18, 0.78),
           (0, 0.42)]
    return [(x0 + s * x, y0 + s * y) for x, y in pts]


def fire_hose():
    cx, cy = 0.4, 0.56
    pieces = [([ellipse(W(cx), H(cy), W(r), W(r))], "Schlauchwindungen: abwechselnd gefüllte Ringe (gerade-ungerade)" if r == 0.3 else None)
              for r in (0.3, 0.24, 0.18, 0.12, 0.06)]
    hose = [(cx, cy - 0.3), (0.7, cy - 0.3), (0.7, cy - 0.36), (cx, cy - 0.36)]
    nozzle = [(0.73, cy - 0.37), (0.73, cy - 0.29), (0.88, cy - 0.31), (0.88, cy - 0.35)]
    pieces += [(P(hose), "Schlauch"), (P(nozzle), "Strahlrohr")]
    return sign("fire_hose", "Fire hose reel",
                kw("Löschschlauch", "Fire hose reel", "Manguera contra incendios", "Naspo antincendio", "Robinet d'incendie armé"),
                prompt("fire", kw("eine Schlauchtrommel mit Strahlrohr", "a hose reel with its nozzle", "una devanadera con lanza",
                                  "un naspo con lancia", "un dévidoir avec sa lance")),
                kw("Löschschlauch, Wandhydrant, Schlauchtrommel, Schlauch, Brandschutz, Brandschutzzeichen",
                   "fire hose reel, hose reel, fire hose, hydrant, fire safety, fire sign",
                   "manguera contra incendios, boca de incendio, devanadera, manguera, señal",
                   "naspo antincendio, idrante a muro, manichetta, tubo, segnale",
                   "robinet d'incendie armé, RIA, dévidoir, tuyau d'incendie, signal"),
                "Löschschlauch (SH-E08): eigenes Piktogramm, die Trommel als Ringe um eine Nabe (fünf Kreise, je ein Abschnitt,\n"
                "gerade-ungerade gefüllt), der Schlauch unten tangential heraus, das Strahlrohr mit Fuge; Rot nach ISO 3864-1.", RED,
                pieces)


def fire_ladder():
    rungs = [0.2, 0.36, 0.52, 0.68]
    t = 0.055
    outer = [(0.28, 0.12), (0.37, 0.12), (0.37, rungs[0]), (0.63, rungs[0]), (0.63, 0.12), (0.72, 0.12), (0.72, 0.88), (0.63, 0.88),
             (0.63, rungs[-1] + t), (0.37, rungs[-1] + t), (0.37, 0.88), (0.28, 0.88)]
    holes = [box(0.37, a + t, 0.63, b) for a, b in zip(rungs, rungs[1:])]
    return sign("fire_ladder", "Fire ladder",
                kw("Feuerleiter", "Fire ladder", "Escalera de incendios", "Scala antincendio", "Échelle d'incendie"),
                prompt("fire", kw("eine Leiter", "a ladder", "una escalera de mano", "una scala a pioli", "une échelle")),
                kw("Feuerleiter, Leiter, Notleiter, Rettungsleiter, Brandschutz, Brandschutzzeichen",
                   "fire ladder, ladder, escape ladder, rescue ladder, fire safety, fire sign",
                   "escalera de incendios, escalera, escalera de emergencia, protección contra incendios, señal",
                   "scala antincendio, scala, scala di emergenza, antincendio, segnale",
                   "échelle d'incendie, échelle, échelle de secours, incendie, signal"),
                "Feuerleiter (SH-E08): eigenes Piktogramm, Leiter aus zwei Holmen und vier Sprossen, eine Fläche, die Felder\n"
                "dazwischen Löcher (je ein Abschnitt); Rot nach ISO 3864-1.", RED,
                [(P(outer, holes), "Leiter")])


def fire_phone():
    c = (0.43, 0.43)
    hs = rotated(fit(HANDSET, 0.8, *c), 45, c)
    return sign("fire_phone", "Fire emergency telephone",
                kw("Brandmeldetelefon", "Fire emergency telephone", "Teléfono de emergencia contra incendios",
                   "Telefono di emergenza antincendio", "Téléphone d'urgence incendie"),
                prompt("fire", kw("ein Telefonhörer und eine Flamme", "a telephone handset and a flame", "un auricular y una llama",
                                  "una cornetta e una fiamma", "un combiné et une flamme")),
                kw("Brandmeldetelefon, Feuerwehrtelefon, Brandmeldung, Telefon, Notruf, Brandschutzzeichen",
                   "fire emergency telephone, fire telephone, fire call, telephone, emergency call, fire sign",
                   "teléfono de emergencia contra incendios, teléfono de bomberos, aviso de incendio, señal",
                   "telefono di emergenza antincendio, telefono dei vigili del fuoco, allarme incendio, segnale",
                   "téléphone d'urgence incendie, téléphone pompiers, alarme incendie, signal"),
                "Brandmeldetelefon (SH-E08): eigenes Piktogramm, der eckige Hörer des Notruftelefons und daneben eine eigene\n"
                "eckige Flamme, mit Fuge; Rot nach ISO 3864-1.", RED,
                [(P(hs), "Hörer"), (P(flame(0.6, 0.6, 0.26)), "Flamme")])


def fire_equipment():
    body = [(0.16, 0.14), (0.36, 0.14), (0.36, 0.56), (0.32, 0.62), (0.2, 0.62), (0.16, 0.56)]
    lever = [(0.2, 0.74), (0.4, 0.8), (0.4, 0.84), (0.2, 0.78)]
    bucket = [(0.5, 0.14), (0.8, 0.14), (0.86, 0.5), (0.44, 0.5)]
    bail = [(0.47, 0.53), (0.53, 0.53), (0.6, 0.66), (0.7, 0.66), (0.77, 0.53), (0.83, 0.53), (0.73, 0.72), (0.57, 0.72)]
    return sign("fire_equipment", "Fire-fighting equipment",
                kw("Mittel und Geräte zur Brandbekämpfung", "Fire-fighting equipment", "Equipos de lucha contra incendios",
                   "Attrezzature antincendio", "Matériel de lutte contre l'incendie"),
                prompt("fire", kw("ein Feuerlöscher und ein Löscheimer", "an extinguisher and a fire bucket", "un extintor y un cubo",
                                  "un estintore e un secchio", "un extincteur et un seau")),
                kw("Mittel und Geräte zur Brandbekämpfung, Löschgeräte, Feuerlöscher, Löscheimer, Brandschutz, Brandschutzzeichen",
                   "fire-fighting equipment, extinguishing equipment, extinguisher, fire bucket, fire safety, fire sign",
                   "equipos de lucha contra incendios, extintor, cubo, protección contra incendios, señal",
                   "attrezzature antincendio, estintore, secchio, antincendio, segnale",
                   "matériel de lutte contre l'incendie, extincteur, seau, incendie, signal"),
                "Mittel und Geräte zur Brandbekämpfung (SH-E08): eigenes Piktogramm, ein schmaler Löscher (Behälter, Ventil,\n"
                "Hebel) und ein Löscheimer mit Bügel, je mit Fuge; Rot nach ISO 3864-1.", RED,
                [(P(body), "Löscher"), (R(0.22, 0.65, 0.3, 0.71), "Ventil"), (P(lever), "Hebel"), (P(bucket), "Eimer"),
                 (P(bail), "Bügel")])


def fire_blanket():
    pouch = [(0.18, 0.74), (0.82, 0.74), (0.82, 0.86), (0.18, 0.86)]
    blanket = [(0.26, 0.6), (0.74, 0.6), (0.74, 0.2), (0.66, 0.14), (0.58, 0.2), (0.5, 0.14), (0.42, 0.2), (0.34, 0.14), (0.26, 0.2)]
    folds = [box(0.395, 0.28, 0.425, 0.54), box(0.575, 0.28, 0.605, 0.54)]
    return sign("fire_blanket", "Fire blanket",
                kw("Löschdecke", "Fire blanket", "Manta ignífuga", "Coperta antifiamma", "Couverture anti-feu"),
                prompt("fire", kw("eine Decke, aus ihrer Tasche gezogen", "a blanket pulled from its pouch", "una manta sacada de su funda",
                                  "una coperta estratta dalla custodia", "une couverture tirée de sa housse")),
                kw("Löschdecke, Feuerlöschdecke, Branddecke, Decke, Brandschutz, Brandschutzzeichen",
                   "fire blanket, extinguishing blanket, blanket, fire safety, fire sign",
                   "manta ignífuga, manta apagafuegos, manta, protección contra incendios, señal",
                   "coperta antifiamma, coperta antincendio, coperta, antincendio, segnale",
                   "couverture anti-feu, couverture d'extinction, couverture, incendie, signal"),
                "Löschdecke (SH-E08): eigenes Piktogramm, die Tasche oben, an zwei Bändern darunter die herausgezogene Decke\n"
                "mit gezacktem Saum und zwei Falten (Löcher), je mit Fuge; Rot nach ISO 3864-1.", RED,
                [(R(*pouch[0], *pouch[2]), "Tasche"), (R(0.3, 0.63, 0.35, 0.71), "Zugbänder"), (R(0.65, 0.63, 0.7, 0.71), None),
                 (P(blanket, folds), "Decke mit Falten")])


def dry_riser():
    pipe = [(0.3, 0.18), (0.55, 0.18), (0.55, 0.34), (0.68, 0.34), (0.68, 0.41), (0.55, 0.41), (0.55, 0.52), (0.68, 0.52),
            (0.68, 0.59), (0.55, 0.59), (0.55, 0.68), (0.64, 0.68), (0.5, 0.86), (0.36, 0.68), (0.45, 0.68), (0.45, 0.28), (0.3, 0.28)]
    pipe = [(x + 0.03, y) for x, y in pipe]
    pieces = [(P(pipe), "Steigrohr mit Pfeilspitze, die Einspeisung links unten und zwei Abgänge rechts"),
              (R(0.18, 0.13, 0.3, 0.33), "Kupplung der Einspeisung"), (R(0.74, 0.31, 0.83, 0.44), "Ventile der Abgänge"),
              (R(0.74, 0.49, 0.83, 0.62), None)]
    return sign("dry_riser", "Dry riser",
                kw("Steigleitung trocken", "Dry riser", "Columna seca", "Colonna a secco", "Colonne sèche"),
                prompt("fire", kw("ein Steigrohr mit Einspeisung und Abgängen", "a riser pipe with its inlet and outlets",
                                  "una tubería ascendente con entrada y salidas", "un tubo montante con attacco e uscite",
                                  "une colonne montante avec son raccord et ses prises")),
                kw("Steigleitung trocken, Steigleitung, Einspeisung, Feuerwehr, Löschwasser, Brandschutzzeichen",
                   "dry riser, riser, inlet, fire brigade, fire water, fire sign",
                   "columna seca, columna, toma de alimentación, bomberos, agua, señal",
                   "colonna a secco, colonna montante, attacco, vigili del fuoco, acqua, segnale",
                   "colonne sèche, colonne, raccord d'alimentation, pompiers, eau, signal"),
                "Steigleitung trocken (SH-E08): eigenes Piktogramm, ein Steigrohr mit Pfeilspitze nach oben, die Einspeisung\n"
                "links unten mit Kupplung, zwei Abgänge rechts mit Ventilen, je mit Fuge; Rot nach ISO 3864-1.", RED, pieces)


# ------------------------------------------------------------------------------- the plan's elements

def you_are_here():
    m = Master("you_are_here", "You are here",
               kw("Standort", "You are here", "Usted está aquí", "Voi siete qui", "Vous êtes ici"),
               kw("Standort des Betrachters („Sie sind hier“): schwarze Scheibe mit weißem Ring, der Text daneben.",
                  "The viewer's location (“You are here”): a black disc with a white ring, the text beside it.",
                  "Ubicación del observador («Usted está aquí»): disco negro con anillo blanco, el texto al lado.",
                  "Posizione di chi guarda («Voi siete qui»): disco nero con anello bianco, il testo accanto.",
                  "Position de l'observateur (« Vous êtes ici ») : disque noir à anneau blanc, le texte à côté."),
               kw("Standort, Sie sind hier, Position, Betrachter, Fluchtplan", "you are here, location, position, viewer, escape plan",
                  "usted está aquí, ubicación, posición, observador, plano de evacuación",
                  "voi siete qui, posizione, ubicazione, osservatore, piano di evacuazione",
                  "vous êtes ici, position, emplacement, observateur, plan d'évacuation"),
               comment="Standort (SH-E08, DIN ISO 23601 7.3 c): eigene Marke, schwarze Scheibe mit weißem Ring (Teil), der Text\n"
                       "rechts daneben.",
               text=kw("Sie sind hier", "You are here", "Usted está aquí", "Voi siete qui", "Vous êtes ici"))
    m.cells(Width=L(SIGN, 0.4), Height=L(SIGN, 0.4), FillForegnd=BLACK, FillBkgnd=BLACK, FillPattern="1", LinePattern="0",
            ShdwPattern="0", SelectMode="0", DisplayMode="1",
            TxtPinX=("Width+1.5 mm*User.S", "Width+0.06 in*User.S"), TxtPinY="Height*0.5",
            TxtWidth=("40 mm*User.S", "1.6 in*User.S"), TxtHeight="Height",
            TxtLocPinX="0 mm", TxtLocPinY="TxtHeight*0.5", VerticalAlign="1", LeftMargin="0 pt")
    m.user([("S", "ThePage!DrawingScale/ThePage!PageScale", None, "Zeichnungseinheiten je Papiereinheit")])
    m.chars([{"Size": "8 pt", "Style": "1", "Color": BLACK}])
    m.paras([{"HorzAlign": "0"}])
    m.geom([ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5")], noline=True, comment="die Scheibe")
    m.connections([("Width*0.5", "Height*0.5")])
    m.part("Ring", part_text(WHITE, [([ellipse("Width*0.5", "Height*0.5", "Width*0.34", "Height*0.34"),
                                        ellipse("Width*0.5", "Height*0.5", "Width*0.2", "Height*0.2")], "der weiße Ring")]))
    return m


def escape_arrow():
    m = Master("escape_arrow", "Escape direction",
               kw("Fluchtrichtung", "Escape direction", "Dirección de evacuación", "Direzione di fuga", "Sens d'évacuation"),
               kw("Pfeil der Fluchtrichtung auf dem Rettungsweg, Grün; drehen in die Richtung des Wegs.",
                  "Arrow of the escape direction on the escape route, green; turn it to the route's direction.",
                  "Flecha de la dirección de evacuación sobre la vía, verde; gírela en la dirección de la vía.",
                  "Freccia della direzione di fuga sulla via di fuga, verde; ruotarla nella direzione della via.",
                  "Flèche du sens d'évacuation sur le chemin, verte ; la tourner dans la direction du chemin."),
               kw("Fluchtrichtung, Pfeil, Rettungsweg, Fluchtweg, Richtung", "escape direction, arrow, escape route, evacuation route, direction",
                  "dirección de evacuación, flecha, vía de evacuación, salida, dirección",
                  "direzione di fuga, freccia, via di fuga, uscita, direzione",
                  "sens d'évacuation, flèche, chemin d'évacuation, sortie, direction"),
               comment="Fluchtrichtung (SH-E08): gefüllter Pfeil mit rechtwinkliger Spitze (nach der Art D von ISO 3864-3, die\n"
                       "DIN ISO 23601 7.3 b verlangt), eigene Zeichnung; Papiergröße 12 x 9 mm, Grün.")
    m.cells(Width=L(12, 0.48), Height=L(9, 0.36), FillForegnd=GREEN, FillBkgnd=GREEN, FillPattern="1", LinePattern="0", ShdwPattern="0")
    m.user([("msvShapeCategories", q("EscapePlan"))])
    m.geom(poly([("0", H(0.31)), (W(0.55), H(0.31)), (W(0.55), "0"), ("Width", H(0.5)), (W(0.55), "Height"), (W(0.55), H(0.69)),
                 ("0", H(0.69))]), noline=True)
    m.connections([("0", "Height*0.5", 1, 0), ("Width", "Height*0.5", -1, 0)])
    return m


KIND = kw("Erster Rettungsweg;Zweiter Rettungsweg", "First escape route;Second escape route", "Primera vía de evacuación;Segunda vía de evacuación",
          "Prima via di fuga;Seconda via di fuga", "Premier chemin d'évacuation;Second chemin d'évacuation")


def escape_route():
    m = Master("escape_route", "Escape route",
               kw("Rettungsweg", "Escape route", "Vía de evacuación", "Via di fuga", "Chemin d'évacuation"),
               kw("Fläche eines Rettungswegs in echter Größe, Hellgrün; der zweite Rettungsweg heller (Shape-Daten).",
                  "Area of an escape route in real size, light green; the second escape route lighter (shape data).",
                  "Área de una vía de evacuación a tamaño real, verde claro; la segunda más clara (datos).",
                  "Area di una via di fuga in scala reale, verde chiaro; la seconda più chiara (dati).",
                  "Surface d'un chemin d'évacuation en taille réelle, vert clair ; le second plus clair (données)."),
               kw("Rettungsweg, Fluchtweg, Flur, Fläche, Evakuierung", "escape route, evacuation route, corridor, area, evacuation",
                  "vía de evacuación, recorrido de evacuación, pasillo, área, evacuación",
                  "via di fuga, percorso di esodo, corridoio, area, evacuazione",
                  "chemin d'évacuation, dégagement, couloir, surface, évacuation"),
               comment="Rettungsweg (SH-E08): Fläche in echter Größe (Masterseite 1:50) unter den Wänden; erster Rettungsweg\n"
                       "Hellgrün, zweiter heller (Prop.Kind, Kontextmenü); feste Farben wie die Zeichen.", scale="1:50")
    m.cells(Width=("1500 mm", "60 in"), Height=("6000 mm", "240 in"),
            FillForegnd=f"IF(User.K=1,RGB({int(ROUTE2[1:3], 16)},{int(ROUTE2[3:5], 16)},{int(ROUTE2[5:7], 16)}),"
                        f"RGB({int(ROUTE1[1:3], 16)},{int(ROUTE1[3:5], 16)},{int(ROUTE1[5:7], 16)}))",
            FillBkgnd="FillForegnd", FillPattern="1", LinePattern="0", ShdwPattern="0")
    m.user([("K", "MAX(0,LOOKUP(Prop.Kind,Prop.Kind.Format))", None, "0 erster, 1 zweiter Rettungsweg"),
            ("msvShapeCategories", q("EscapePlan;EscapeRoute"))])
    m.raw("[Property]\n" + prop5("Kind", 1, kw("Art", "Kind", "Tipo", "Tipo", "Type"),
                                 kw("Erster oder zweiter Rettungsweg", "First or second escape route", "Primera o segunda vía",
                                    "Prima o seconda via", "Premier ou second chemin"),
                                 value={l: KIND[l].split(";")[0] for l in LANGS}, fmt=KIND))
    m.geom(rect("0", "0", "Width", "Height"), noline=True)
    acts = [{"name": "Kind", "menu": kw("Art", "Kind", "Tipo", "Tipo", "Type")}]
    for i in range(2):
        acts.append({"name": f"Kind{i}", "action": f'SETF(GETREF(Prop.Kind),"INDEX({i},Prop.Kind.Format)")', "checked": f"User.K={i}",
                     "flyout": True, "menu": {l: KIND[l].split(";")[i] for l in LANGS}})
    m.actions(acts)
    return m


def header():
    m = Master("header", "Escape plan header",
               kw("Plankopf", "Escape plan header", "Cabecera del plano", "Intestazione del piano", "En-tête du plan"),
               kw("Kopf des Plans: „Flucht- und Rettungsplan“ weiß auf Grün; die Schrift wächst mit der Höhe (DIN ISO 23601: "
                  "Höhe 7 % der kürzeren Planseite, Großbuchstaben 60 % davon).",
                  "Header of the plan: “Escape plan” white on green; the lettering grows with the height (ISO 23601: height 7 % of "
                  "the plan's shorter side, capitals 60 % of it).",
                  "Cabecera del plano: «Plano de evacuación» blanco sobre verde; la letra crece con la altura (ISO 23601).",
                  "Intestazione del piano: «Piano di evacuazione» bianco su verde; il testo cresce con l'altezza (ISO 23601).",
                  "En-tête du plan : « Plan d'évacuation » blanc sur vert ; le texte suit la hauteur (ISO 23601)."),
               kw("Plankopf, Kopfzeile, Titel, Flucht- und Rettungsplan, Fluchtplan", "header, heading, title, escape plan, evacuation plan",
                  "cabecera, encabezado, título, plano de evacuación, plano de emergencia",
                  "intestazione, testata, titolo, piano di evacuazione, piano di emergenza",
                  "en-tête, bandeau, titre, plan d'évacuation, plan d'intervention"),
               comment="Plankopf (SH-E08, DIN ISO 23601 5 m und 6 b): Band in Sicherheitsgrün, Text weiß und fett, Schriftgröße\n"
                       "86 % der Höhe (Großbuchstaben etwa 60 %); für A3 quer 400 x 21 mm.",
               text=kw("Flucht- und Rettungsplan", "Escape plan", "Plano de evacuación", "Piano di evacuazione", "Plan d'évacuation"))
    m.cells(Width=L(400, 16), Height=L(21, 0.84), FillForegnd=GREEN, FillBkgnd=GREEN, FillPattern="1", LinePattern="0", ShdwPattern="0",
            VerticalAlign="1", LeftMargin="4 mm", TopMargin="0 pt", BottomMargin="0 pt")
    m.user([("S", "ThePage!DrawingScale/ThePage!PageScale", None, "Zeichnungseinheiten je Papiereinheit (Schrift aus der Höhe auf dem Papier)"),
            ("msvShapeCategories", q("EscapePlan;DoNotContain"))])
    m.chars([{"Size": "Height/User.S*0.86", "Style": "1", "Color": WHITE}])
    m.paras([{"HorzAlign": "0"}])
    m.geom(rect("0", "0", "Width", "Height"), noline=True)
    return m


def notice(file, name_u, names, prompts, keywords, comment, colour, title, body):
    m = Master(file, name_u, names, prompts, keywords, comment=comment, text=body)
    m.cells(Width=L(95, 3.75), Height=L(52, 2), FillForegnd=WHITE, FillBkgnd=WHITE, FillPattern="1", LineColor=colour,
            LineWeight="1 pt", LinePattern="1", ShdwPattern="0", DisplayMode="1",
            TxtPinX="Width*0.5", TxtPinY="(Height-User.B)*0.5", TxtWidth="Width", TxtHeight="Height-User.B",
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", VerticalAlign="0", LeftMargin="2.5 mm", RightMargin="2 mm",
            TopMargin="2 mm", BottomMargin="1 mm")
    m.raw("[User]\n# Höhe des Bands in Papiermaß\nB: Value = 8 mm*User.S\n   Value.us = 0.32 in*User.S\n"
          "S: Value = ThePage!DrawingScale/ThePage!PageScale\n" + 'msvShapeCategories: Value = "EscapePlan"\n')
    m.chars([{"Size": "7.5 pt", "Color": BLACK}])
    m.paras([{"HorzAlign": "0", "SpLine": "-120%"}])
    m.geom(rect("0", "0", "Width", "Height"))
    band = "".join(f"text.{l}: {title[l]}\n" for l in LANGS)
    band += ("\n[Shape]\nPinX = GUARD(Sheet.1!Width*0.5)\nPinY = GUARD(Sheet.1!Height-Sheet.1!User.B*0.5)\n"
             "Width = GUARD(Sheet.1!Width)\nHeight = GUARD(Sheet.1!User.B)\nLocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\n"
             f"FillForegnd = {colour}\nFillBkgnd = {colour}\nFillPattern = 1\nLinePattern = 0\nShdwPattern = 0\nVerticalAlign = 1\n"
             "LeftMargin = 2.5 mm\nRightMargin = 2 mm\nTopMargin = 0 pt\nBottomMargin = 0 pt\n"
             f"\n[Character]\nRow  Size = 10 pt; Style = 1; Color = {WHITE}\n\n[Paragraph]\nRow  HorzAlign = 0\n"
             "\n[Geometry]\n" + "".join(rect("0", "0", "Width", "Height")))
    m.part("Band", band)
    return m


def fire_notice():
    return notice("fire_notice", "Fire safety notice",
                  kw("Verhalten im Brandfall", "Fire safety notice", "En caso de incendio", "In caso di incendio", "En cas d'incendie"),
                  kw("Hinweis „Verhalten im Brandfall“: rotes Band, die Schritte als Text zum Anpassen.",
                     "Notice “In case of fire”: red band, the steps as text to adapt.",
                     "Aviso «En caso de incendio»: banda roja, los pasos como texto editable.",
                     "Avviso «In caso di incendio»: fascia rossa, i passi come testo modificabile.",
                     "Consigne « En cas d'incendie » : bandeau rouge, les étapes en texte modifiable."),
                  kw("Verhalten im Brandfall, Brandschutzordnung, Hinweis, Brand, Notruf",
                     "fire safety notice, in case of fire, fire instructions, fire, emergency call",
                     "en caso de incendio, instrucciones, aviso, incendio, llamada de emergencia",
                     "in caso di incendio, istruzioni, avviso, incendio, chiamata di emergenza",
                     "en cas d'incendie, consignes, consigne, incendie, appel d'urgence"),
                  "Verhalten im Brandfall (SH-E08, DIN ISO 23601 7.4): Gruppe; weiße Fläche mit rotem Rand und den Schritten\n"
                  "(eigene Worte), Teil Band rot mit dem Titel.", RED,
                  kw("Verhalten im Brandfall", "In case of fire", "En caso de incendio", "In caso di incendio", "En cas d'incendie"),
                  kw("1  Ruhe bewahren\\n2  Brand melden: Notruf 112\\n3  Andere warnen, Türen schließen\\n"
                     "4  Den grünen Rettungswegen folgen, keinen Aufzug benutzen\\n5  Zur Sammelstelle gehen\\n"
                     "6  Löschen nur ohne eigene Gefahr",
                     "1  Stay calm\\n2  Report the fire: emergency number\\n3  Warn others, close doors\\n"
                     "4  Follow the green escape routes, do not use lifts\\n5  Go to the assembly point\\n6  Fight the fire only if it is safe",
                     "1  Mantenga la calma\\n2  Avise del incendio: 112\\n3  Avise a los demás, cierre las puertas\\n"
                     "4  Siga las vías verdes, no use el ascensor\\n5  Vaya al punto de reunión\\n6  Extinga solo sin riesgo",
                     "1  Mantenere la calma\\n2  Segnalare l'incendio: 112\\n3  Avvisare gli altri, chiudere le porte\\n"
                     "4  Seguire le vie di fuga verdi, non usare l'ascensore\\n5  Andare al punto di raccolta\\n6  Spegnere solo senza rischi",
                     "1  Garder son calme\\n2  Signaler l'incendie : 112\\n3  Prévenir les autres, fermer les portes\\n"
                     "4  Suivre les chemins verts, ne pas prendre l'ascenseur\\n5  Rejoindre le point de rassemblement\\n"
                     "6  N'éteindre que sans danger"))


def accident_notice():
    return notice("accident_notice", "Emergency safety notice",
                  kw("Verhalten bei Unfällen", "Emergency safety notice", "En caso de accidente", "In caso di infortunio", "En cas d'accident"),
                  kw("Hinweis „Verhalten bei Unfällen“: grünes Band, die Schritte als Text zum Anpassen.",
                     "Notice “In case of an accident”: green band, the steps as text to adapt.",
                     "Aviso «En caso de accidente»: banda verde, los pasos como texto editable.",
                     "Avviso «In caso di infortunio»: fascia verde, i passi come testo modificabile.",
                     "Consigne « En cas d'accident » : bandeau vert, les étapes en texte modifiable."),
                  kw("Verhalten bei Unfällen, Unfall, Erste Hilfe, Hinweis, Notruf",
                     "emergency notice, in case of an accident, accident, first aid, emergency call",
                     "en caso de accidente, accidente, primeros auxilios, aviso, llamada de emergencia",
                     "in caso di infortunio, infortunio, pronto soccorso, avviso, chiamata di emergenza",
                     "en cas d'accident, accident, premiers secours, consigne, appel d'urgence"),
                  "Verhalten bei Unfällen (SH-E08, DIN ISO 23601 7.4): Gruppe; weiße Fläche mit grünem Rand und den Schritten\n"
                  "(eigene Worte), Teil Band grün mit dem Titel.", GREEN,
                  kw("Verhalten bei Unfällen", "In case of an accident", "En caso de accidente", "In caso di infortunio", "En cas d'accident"),
                  kw("1  Ruhe bewahren\\n2  Unfall melden: Notruf 112\\n3  Erste Hilfe leisten\\n4  Rettungsdienst einweisen",
                     "1  Stay calm\\n2  Report the accident: emergency number\\n3  Give first aid\\n4  Guide the rescue service",
                     "1  Mantenga la calma\\n2  Avise del accidente: 112\\n3  Preste primeros auxilios\\n4  Oriente a los servicios de rescate",
                     "1  Mantenere la calma\\n2  Segnalare l'infortunio: 112\\n3  Prestare il primo soccorso\\n4  Indirizzare i soccorsi",
                     "1  Garder son calme\\n2  Signaler l'accident : 112\\n3  Porter les premiers secours\\n4  Guider les secours"))


def stairs():
    m = Master("stairs", "Stairs",
               kw("Treppe", "Stairs", "Escalera", "Scala", "Escalier"),
               kw("Treppe im Grundriss in echter Größe: Stufen und Lauflinie mit Pfeil nach oben.",
                  "Stairs in the floor plan in real size: treads and the walking line with its arrow upwards.",
                  "Escalera en planta a tamaño real: peldaños y línea de huella con flecha hacia arriba.",
                  "Scala in pianta in scala reale: gradini e linea di passo con freccia verso l'alto.",
                  "Escalier en plan en taille réelle : marches et ligne de foulée avec flèche vers le haut."),
               kw("Treppe, Stufen, Lauflinie, Treppenhaus, Grundriss", "stairs, staircase, treads, walking line, floor plan",
                  "escalera, peldaños, línea de huella, caja de escalera, plano",
                  "scala, gradini, linea di passo, vano scala, pianta",
                  "escalier, marches, ligne de foulée, cage d'escalier, plan"),
               comment="Treppe (SH-E08): in echter Größe (Masterseite 1:50), 12 Stufen; Lauflinie mit Kreis am Antritt und Pfeil am\n"
                       "Austritt (DIN 1356-1); feste Linien wie der Plan.", scale="1:50")
    m.cells(Width=("1200 mm", "48 in"), Height=("3360 mm", "132 in"), FillForegnd=WHITE, FillBkgnd=WHITE, FillPattern="1",
            LineColor=BLACK, LineWeight="0.5 pt", LinePattern="1", ShdwPattern="0")
    m.user([("S", "ThePage!DrawingScale/ThePage!PageScale", None, "Zeichnungseinheiten je Papiereinheit (Pfeil in Papiergröße)"),
            ("msvShapeCategories", q("EscapePlan"))])
    m.geom(rect("0", "0", "Width", "Height"), comment="Umriss")
    rows = []
    for k in range(1, 12):
        rows += [moveto("0", H(k / 12)), lineto("Width", H(k / 12))]
    m.geom(rows, nofill=True, comment="Stufen")
    m.geom([moveto("Width*0.5", "Height*0.04+1 mm*User.S"), lineto("Width*0.5", "Height*0.96")], nofill=True, comment="Lauflinie")
    m.geom([ellipse("Width*0.5", "Height*0.04", "1 mm*User.S", "1 mm*User.S")], comment="Antritt")
    m.geom([moveto("Width*0.5-1.2 mm*User.S", "Height*0.96-2.5 mm*User.S"), lineto("Width*0.5", "Height*0.96"),
            lineto("Width*0.5+1.2 mm*User.S", "Height*0.96-2.5 mm*User.S")], nofill=True, comment="Pfeil am Austritt (offen)")
    return m


def lift():
    m = Master("lift", "Lift",
               kw("Aufzug", "Lift", "Ascensor", "Ascensore", "Ascenseur"),
               kw("Aufzug im Grundriss in echter Größe: Schacht, Kabine und Gegengewicht, in der Kabine die Zeichen auf und ab.",
                  "Lift in the floor plan in real size: shaft, car and counterweight, in the car the marks up and down.",
                  "Ascensor en planta a tamaño real: hueco, cabina y contrapeso, en la cabina las marcas de subida y bajada.",
                  "Ascensore in pianta in scala reale: vano, cabina e contrappeso, nella cabina i segni di salita e discesa.",
                  "Ascenseur en plan en taille réelle : gaine, cabine et contrepoids, dans la cabine les repères de montée et descente."),
               kw("Aufzug, Fahrstuhl, Lift, Aufzugsschacht, Kabine, Grundriss", "lift, elevator, lift shaft, car, floor plan",
                  "ascensor, elevador, hueco del ascensor, cabina, plano", "ascensore, elevatore, vano ascensore, cabina, pianta",
                  "ascenseur, élévateur, gaine d'ascenseur, cabine, plan"),
               comment="Aufzug (SH-E08): Gruppe in echter Größe (Masterseite 1:50), Schacht 1600 x 2100 mm (Kabine 1100 x 1400 mm,\n"
                       "8 Personen); Schacht weiß mit schwarzem Umriss, Kabine und Gegengewicht als Linien, Teil Marks: die Dreiecke\n"
                       "auf und ab schwarz gefüllt (halbe Breite User.K aus der kürzeren Seite); feste Farben wie die Treppe.",
               scale="1:50")
    m.cells(Width=("1600 mm", "64 in"), Height=("2100 mm", "84 in"), FillForegnd=WHITE, FillBkgnd=WHITE, FillPattern="1",
            LineColor=BLACK, LineWeight="0.5 pt", LinePattern="1", ShdwPattern="0", SelectMode="0", DisplayMode="1")
    m.user([("K", "MIN(Width,Height)*0.11", None, "halbe Breite der Dreiecke"), ("msvShapeCategories", q("EscapePlan"))])
    m.geom(rect("0", "0", "Width", "Height"), comment="Schacht")
    m.geom(rect(W(0.16), H(0.08), W(0.84), H(0.75)), nofill=True, comment="Kabine (die Tür unten)")
    m.geom(rect(W(0.3), H(0.82), W(0.7), H(0.92)), nofill=True, comment="Gegengewicht hinten")
    m.connections([("Width*0.5", "0"), ("Width", "Height*0.5"), ("Width*0.5", "Height"), ("0", "Height*0.5")])
    k, cy = "Sheet.1!User.K", "Height*0.415"
    up = poly([(f"Width*0.5-{k}", f"{cy}+{k}*0.3"), (f"Width*0.5+{k}", f"{cy}+{k}*0.3"), ("Width*0.5", f"{cy}+{k}*1.6")])
    down = poly([(f"Width*0.5-{k}", f"{cy}-{k}*0.3"), ("Width*0.5", f"{cy}-{k}*1.6"), (f"Width*0.5+{k}", f"{cy}-{k}*0.3")])
    m.part("Marks", part_text(BLACK, [(up, "auf"), (down, "ab")]))
    return m


def plan_info():
    labels = {
        "de": ["Objekt", "Geschoss", "Planersteller", "Stand", "Plan-Nr."],
        "en": ["Facility", "Floor", "Plan designer", "Date", "Plan no."],
        "es": ["Edificio", "Planta", "Autor del plano", "Fecha", "N.º de plano"],
        "it": ["Edificio", "Piano", "Redattore", "Data", "N. piano"],
        "fr": ["Bâtiment", "Étage", "Auteur du plan", "Date", "N° de plan"],
    }
    rev = kw("Revision", "revision", "revisión", "revisione", "révision")
    text = {l: f"{labels[l][0]}: {{fld 0}}\\n{labels[l][1]}: {{fld 1}}\\n{labels[l][2]}: {{fld 2}}\\n"
               f"{labels[l][3]}: {{fld 3}} · {rev[l]} {{fld 4}}\\n{labels[l][4]}: {{fld 5}}" for l in LANGS}
    m = Master("plan_info", "Plan information",
               kw("Planangaben", "Plan information", "Datos del plano", "Dati del piano", "Données du plan"),
               kw("Angaben zum Plan (DIN ISO 23601 7.6): Objekt und Ersteller aus den Dateieigenschaften, Datum der letzten "
                  "Speicherung, Geschoss, Revision und Plannummer aus den Shape-Daten.",
                  "Data of the plan (ISO 23601 7.6): facility and designer from the file properties, the date of the last save, floor, "
                  "revision and plan number from the shape data.",
                  "Datos del plano (ISO 23601 7.6): edificio y autor de las propiedades, fecha, planta, revisión y número.",
                  "Dati del piano (ISO 23601 7.6): edificio e redattore dalle proprietà, data, piano, revisione e numero.",
                  "Données du plan (ISO 23601 7.6) : bâtiment et auteur des propriétés, date, étage, révision et numéro."),
               kw("Planangaben, Schriftfeld, Revision, Plannummer, Ersteller", "plan information, title block, revision, plan number, designer",
                  "datos del plano, cajetín, revisión, número de plano, autor",
                  "dati del piano, cartiglio, revisione, numero del piano, redattore",
                  "données du plan, cartouche, révision, numéro de plan, auteur"),
               comment="Planangaben (SH-E08): ein Shape mit fünf Zeilen aus Feldern (TITLE(), Prop.Floor, CREATOR(), DOCLASTSAVE(),\n"
                       "Prop.Revision, Prop.PlanNo); die App rechnet die Dateifelder nach Datei › Eigenschaften neu.", text=text)
    m.cells(Width=L(95, 3.75), Height=L(28, 1.1), FillForegnd=WHITE, FillBkgnd=WHITE, FillPattern="1", LineColor=BLACK,
            LineWeight="0.75 pt", LinePattern="1", ShdwPattern="0", VerticalAlign="1", LeftMargin="2.5 mm")
    m.user([("msvShapeCategories", q("EscapePlan"))])
    props = prop5("Floor", 0, kw("Geschoss", "Floor", "Planta", "Piano", "Étage"),
                  kw("Geschoss des Plans", "Floor of the plan", "Planta del plano", "Piano del piano", "Étage du plan"),
                  value=kw("Erdgeschoss", "Ground floor", "Planta baja", "Piano terra", "Rez-de-chaussée"))
    props += prop5("Revision", 0, kw("Revision", "Revision", "Revisión", "Revisione", "Révision"),
                   kw("Stand der Überarbeitung", "Revision of the plan", "Revisión del plano", "Revisione del piano", "Révision du plan"),
                   value='"0"')
    props += prop5("PlanNo", 0, kw("Plannummer", "Plan number", "Número de plano", "Numero del piano", "Numéro de plan"),
                   kw("Nummer des Plans", "Number of the plan", "Número del plano", "Numero del piano", "Numéro du plan"), value='""')
    m.raw("[Property]\n" + props)
    m.fields([{"value": "TITLE()", "format": '"@"', "type": 0}, {"value": "Prop.Floor", "format": '"@"', "type": 0},
              {"value": "CREATOR()", "format": '"@"', "type": 0},
              {"value": "DOCLASTSAVE()", "format": '"ddddd"', "type": 5, "unit": "date"},
              {"value": "Prop.Revision", "format": '"@"', "type": 0}, {"value": "Prop.PlanNo", "format": '"@"', "type": 0}])
    m.chars([{"Size": "7.5 pt", "Color": BLACK}])
    m.paras([{"HorzAlign": "0"}])
    m.geom(rect("0", "0", "Width", "Height"))
    return m


def frame(file, name_u, names, prompts, keywords, comment, text, size, resize):
    """a paper-size container (JD10) with its title top left: the overview plan, the legend"""
    m = Master(file, name_u, names, prompts, keywords, comment=comment, text=text)
    m.cells(Width=L(*size[0]), Height=L(*size[1]), FillForegnd=WHITE, FillBkgnd=WHITE, FillPattern="1", LineColor=BLACK, LineWeight="0.75 pt",
            LinePattern="1", ShdwPattern="0", ObjType="4", TxtPinX="Width*0.5", TxtPinY="Height-User.JFD_HeadingSize*0.5",
            TxtWidth="Width", TxtHeight="User.JFD_HeadingSize", TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5", VerticalAlign="1",
            LeftMargin="2 mm")
    m.raw("[User]\n" + 'msvStructureType:  Value = "Container"\nmsvShapeCategories: Value = "EscapePlan;DoNotContain"\n'
          f"msvSDContainerMargin: Value = 3 mm*User.S\n                      Value.us = 0.12 in*User.S\nmsvSDContainerResize: Value = {resize}\n"
          "S: Value = ThePage!DrawingScale/ThePage!PageScale\n"
          'msvSDContainerExcludedCategories: Value = "DoNotContain"\nJFD_HeadingEdge: Value = "Top"\n'
          "JFD_HeadingSize: Value = 6 mm*User.S\n                 Value.us = 0.24 in*User.S\n")
    m.chars([{"Size": "7.5 pt", "Style": "1", "Color": BLACK}])
    m.paras([{"HorzAlign": "0"}])
    m.geom(rect("0", "0", "Width", "Height"))
    return m


def overview_frame():
    return frame("overview_plan", "Overview plan",
                 kw("Übersichtsplan", "Overview plan", "Plano general", "Planimetria generale", "Plan de situation"),
                 kw("Rahmen des Übersichtsplans (DIN ISO 23601 7.2): Gelände vereinfacht, der gezeigte Ausschnitt und die Sammelstelle; "
                    "höchstens 10 % der Planfläche.",
                    "Frame of the overview plan (ISO 23601 7.2): the site simplified, the section shown and the assembly point; at most "
                    "10 % of the plan's area.",
                    "Marco del plano general (ISO 23601 7.2): el terreno simplificado, la sección y el punto de reunión.",
                    "Cornice della planimetria generale (ISO 23601 7.2): il sito semplificato, la sezione e il punto di raccolta.",
                    "Cadre du plan de situation (ISO 23601 7.2) : le site simplifié, la partie montrée et le point de rassemblement."),
                 kw("Übersichtsplan, Lageplan, Gelände, Sammelstelle, Rahmen, Planausschnitt",
                    "overview plan, site plan, site, assembly point, frame, plan section",
                    "plano general, plano de situación, emplazamiento, punto de reunión, marco",
                    "planimetria generale, planimetria, sito, punto di raccolta, cornice",
                    "plan de situation, plan de masse, site, point de rassemblement, cadre"),
                 "Übersichtsplan (SH-E08): Container (JD10) mit Titel oben links; die Inhalte zeichnet der Nutzer hinein, den\n"
                 "gezeigten Ausschnitt mit dem Planausschnitt.",
                 kw("Übersichtsplan", "Overview plan", "Plano general", "Planimetria generale", "Plan de situation"),
                 ((95, 3.75), (55, 2.2)), 0)


def legend():
    # (JD34) „Legendenrahmen“, nicht „Legende“: die Netzwerk-Schablonen haben schon eine Legende (zählt Geräte), zwei
    # Master gleichen Namens wären in der Shape-Suche nicht zu unterscheiden
    return frame("legend", "Legend frame",
                 kw("Legendenrahmen", "Legend frame", "Marco de leyenda", "Cornice della legenda", "Cadre de légende"),
                 kw("Rahmen der Legende (DIN ISO 23601): die Zeichen des Plans hineinlegen, je mit einem Legendentext daneben; "
                    "wächst nach Bedarf.",
                    "Frame of the legend (ISO 23601): drop the plan's signs into it, each with a legend text beside it; grows as "
                    "needed.",
                    "Marco de la leyenda (ISO 23601): coloque dentro las señales del plano, cada una con un texto de leyenda al lado.",
                    "Cornice della legenda (ISO 23601): inserire i segnali del piano, ciascuno con un testo di legenda accanto.",
                    "Cadre de la légende (ISO 23601) : y déposer les signaux du plan, chacun avec un texte de légende à côté."),
                 kw("Legende, Zeichenerklärung, Erklärung, Fluchtplan, Rahmen", "legend, key, explanation of signs, escape plan, frame",
                    "leyenda, explicación de señales, clave, plano de evacuación, marco",
                    "legenda, spiegazione dei segnali, chiave, piano di evacuazione, cornice",
                    "légende, explication des signes, clé, plan d'évacuation, cadre"),
                 "Legende (SH-E08, DIN ISO 23601): Container (JD10) wie der Übersichtsplan, Titel „Legende“ oben links;\n"
                 "Zeichen und Legendentexte legt der Nutzer hinein, der Rahmen erweitert sich nach Bedarf (Resize 1).",
                 kw("Legende", "Legend", "Leyenda", "Legenda", "Légende"),
                 ((95, 3.75), (70, 2.75)), 1)


def legend_text():
    m = Master("legend_text", "Legend text",
               kw("Legendentext", "Legend text", "Texto de leyenda", "Testo della legenda", "Texte de légende"),
               kw("Text ohne Rahmen in 8 Punkt, links, für die Bedeutung neben einem Zeichen in der Legende.",
                  "Text without a frame in 8 points, left-aligned, for the meaning beside a sign in the legend.",
                  "Texto sin marco de 8 puntos, alineado a la izquierda, para el significado junto a una señal de la leyenda.",
                  "Testo senza cornice a 8 punti, allineato a sinistra, per il significato accanto a un segnale della legenda.",
                  "Texte sans cadre en 8 points, aligné à gauche, pour la signification à côté d'un signal de la légende."),
               kw("Legendentext, Legende, Text, Bedeutung, Beschriftung, Fluchtplan", "legend text, legend, text, meaning, label, escape plan",
                  "texto de leyenda, leyenda, texto, significado, rótulo, plano de evacuación",
                  "testo della legenda, legenda, testo, significato, etichetta, piano di evacuazione",
                  "texte de légende, légende, texte, signification, étiquette, plan d'évacuation"),
               comment="Legendentext (SH-E08): Text Only in Papiergröße, 8 pt schwarz (die feste Welt des Plans), links, mittig in\n"
                       "der Höhe eines Zeichens (10 mm), 1 mm Abstand links.",
               text=kw("Bedeutung", "Meaning", "Significado", "Significato", "Signification"), style="Text Only")
    m.cells(Width=L(40, 1.6), Height=L(SIGN, 0.4), VerticalAlign="1", LeftMargin=("1 mm", "0.04 in"), RightMargin="0 pt",
            TopMargin="0 pt", BottomMargin="0 pt")
    m.user([("msvShapeCategories", q("EscapePlan"))])
    m.chars([{"Size": "8 pt", "Color": BLACK}])
    m.paras([{"HorzAlign": "0"}])
    return m


def plan_section():
    m = Master("plan_section", "Plan section",
               kw("Planausschnitt", "Plan section", "Sección del plano", "Sezione del piano", "Partie du plan"),
               kw("Markiert im Übersichtsplan den Ausschnitt, den der Flucht- und Rettungsplan zeigt: leichte Schraffur, gestrichelter Rand.",
                  "Marks the section of the escape plan in the overview plan: a light hatch, a dashed border.",
                  "Marca en el plano general la sección que muestra el plano de evacuación: rayado ligero, borde discontinuo.",
                  "Segna nella planimetria generale la sezione mostrata dal piano di evacuazione: tratteggio leggero, bordo tratteggiato.",
                  "Marque dans le plan de situation la partie montrée par le plan d'évacuation : hachure légère, bord en tirets."),
               kw("Planausschnitt, Ausschnitt, Übersichtsplan, Markierung, Schraffur, Fluchtplan",
                  "plan section, section, overview plan, marking, hatch, escape plan",
                  "sección del plano, sección, plano general, marca, rayado, plano de evacuación",
                  "sezione del piano, sezione, planimetria generale, evidenziazione, tratteggio, piano di evacuazione",
                  "partie du plan, extrait, plan de situation, repère, hachure, plan d'évacuation"),
               comment="Planausschnitt (SH-E08, DIN ISO 23601 7.2): Rechteck in Papiergröße mit Schraffur 45° (Muster 2) in Grau,\n"
                       "der Grund durchsichtig (der Grundriss darunter bleibt sichtbar), Rand schwarz gestrichelt 1 pt; feste\n"
                       "neutrale Farben wie die Welt des Plans.")
    m.cells(Width=L(25, 1), Height=L(15, 0.6), FillForegnd="#808080", FillBkgnd=WHITE, FillBkgndTrans="100%", FillPattern="2",
            LineColor=BLACK, LineWeight="1 pt", LinePattern="2", ShdwPattern="0")
    m.user([("msvShapeCategories", q("EscapePlan"))])
    m.chars([{"Size": "7.5 pt", "Color": BLACK}])
    m.geom(rect("0", "0", "Width", "Height"))
    m.connections([("Width*0.5", "0"), ("Width", "Height*0.5"), ("Width*0.5", "Height"), ("0", "Height*0.5")])
    return m


HEAD = {
    "stencil": "Escape and Evacuation Plans",
    "file": "escape_plan",
    "name": kw("Flucht- und Rettungspläne", "Escape and Evacuation Plans", "Planos de evacuación", "Piani di evacuazione",
               "Plans d'évacuation"),
    "category": "maps",
    "quick": 6,
    "comment": "Flucht- und Rettungspläne (SH-E08, JD34): nach der Systematik von DIN ISO 23601 -- Plankopf, Rettungswege,\n"
               "Fluchtrichtung, Standort, Zeichen in Form und Farbe nach ISO 3864-1 mit eigenen Piktogrammen (Rettungszeichen\n"
               "grün, Brandschutzzeichen rot), Treppe und Aufzug, Legende, Übersichtsplan mit Planausschnitt, Hinweise,\n"
               "Planangaben.  Erzeugt von make_escape_plan.py.",
}


def masters():
    return [emergency_exit(), escape_arrow(), you_are_here(), first_aid(), fire_extinguisher(), assembly_point(),
            emergency_exit_window(), direction_sign(), emergency_phone(), defibrillator(), eye_wash(), safety_shower(), stretcher(),
            evacuation_aid(),
            fire_alarm(), fire_hose(), fire_ladder(), fire_phone(), fire_equipment(), fire_blanket(), dry_riser(),
            escape_route(), stairs(), lift(), header(), legend(), legend_text(), overview_frame(), plan_section(), fire_notice(),
            accident_notice(), plan_info()]


if __name__ == "__main__":
    write_stencil(FOLDER, GEN, HEAD, masters())

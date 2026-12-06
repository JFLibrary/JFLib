# sym_fire.py -- (JD45) SH-163 Brandmelder und Feuerwehr (Visio: Auslöser und Melder, not in the material),
# first part (the probe sheet): detectors, the manual call point, the fire alarm panel and a sounder.
#
# Plan symbols in paper size (common.fire), red on white: plans of the fire brigade (DIN 14095) draw the
# fire protection in red with the symbols of DIN 14034-6.  The standard was not at hand: the forms are an
# interpretation (Deutung) in its manner -- automatic detectors a circle with the sign of what they sense,
# the manual call point a square with its button, the panels of the fire brigade rectangles with their
# usual abbreviation (BMZ, FBF, FAT, FSD) -- and stand in the hand check for the user's judgement.  Where a
# detector sits (room, false ceiling, raised floor) is shape data: a dashed ring for the ceiling void, a
# bar under it for the floor void (Deutung).

from common import (kw, more, fire, symbol_text_below, props, prop, q, n, moveto, lineto, arcto, ellipse, P, R, C, E, F, path, box,
                    arc_pts, W, H, seg, add_user, list_prop_actions, RED, WHITE)

FIRE_KW = kw("Brandmeldeanlage, BMA, Brandschutz, Feuerwehrplan, DIN 14034-6", "fire alarm system, fire detection, fire safety, fire brigade plan",
             "sistema de detección de incendios, protección contra incendios", "impianto rivelazione incendi, antincendio",
             "système de détection incendie, sécurité incendie")

NAME = kw("Melder-Nr.", "Detector no.", "N.º de detector", "N. rivelatore", "N° de détecteur")
NAME_TIP = kw("Meldergruppe und Melder (z. B. 12/3), der Text unter dem Symbol", "Zone and detector (e.g. 12/3), the text under the symbol",
              "Zona y detector (p. ej. 12/3)", "Zona e rivelatore (es. 12/3)", "Zone et détecteur (p. ex. 12/3)")
PLACE = kw("Einbauort", "Location", "Ubicación", "Posizione", "Emplacement")
PLACE_TIP = kw("Wo der Melder sitzt: im Raum, in der Zwischendecke oder im Doppelboden", "Where the detector sits: in the room, in the false ceiling or in the raised floor",
               "Dónde está el detector: en la sala, en el falso techo o en el suelo técnico", "Dove si trova: nell'ambiente, nel controsoffitto o nel pavimento flottante",
               "Où se trouve le détecteur : dans la pièce, dans le faux plafond ou dans le faux plancher")
PLACES = kw("Raum;Zwischendecke;Doppelboden", "Room;False ceiling;Raised floor", "Sala;Falso techo;Suelo técnico",
            "Ambiente;Controsoffitto;Pavimento flottante", "Pièce;Faux plafond;Faux plancher")


def detector(file, name_u, names, what, keywords, comment, sign, tag="1/1"):
    """an automatic detector: red circle, the sign of what it senses inside (pieces in the part-less shape)"""
    prompts = {l: f"{names[l]}: {what[l]}" for l in names}
    m = fire(file, name_u, names, prompts, more(keywords, FIRE_KW), comment, text=kw("{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}"),
             users=[("Place", "MAX(0,LOOKUP(Prop.Place,Prop.Place.Format))", None, "0 Raum, 1 Zwischendecke, 2 Doppelboden")])
    symbol_text_below(m, color=RED)
    props(m, [prop("Name", 0, NAME, NAME_TIP, value=q(tag)),
              prop("Place", 1, PLACE, PLACE_TIP, value="INDEX(0,Prop.Place.Format)", fmt=PLACES)])
    m.actions(list_prop_actions(m, "Place", PLACE, PLACES, "Place"))
    m.fields([{"value": "Prop.Name", "type": 0, "format": q("@")}])
    m.geom([ellipse(W(0.5), H(0.5), W(0.42), H(0.42))], comment="Melder (Kreis, weiß gefüllt)")
    ring = []
    for i in range(12):
        ring += path(arc_pts(0.5, 0.5, 0.52, 0.52, i * 30, i * 30 + 18, 3))
    m.geom(ring, nofill=True, noshow="User.Place<>1", comment="gestrichelter Ring (Striche als Geometrie): in der Zwischendecke")
    m.geom(seg(W(0.1), H(-0.08), W(0.9), H(-0.08)), nofill=True, noshow="User.Place<>2", comment="Strich darunter: im Doppelboden")
    sign(m)
    return m


def marks(m, pieces, comment):
    """filled marks in red on the white ground (a part: the shape's own fill is white)"""
    from common import part_fill
    part_fill(m, "Sign", RED, [(rows, comment if k == 0 else None) for k, rows in enumerate(pieces)])


def smoke_detector():
    def sign(m):
        pieces = []
        for x in (0.34, 0.5, 0.66):
            pts = [(x - 0.03, 0.26), (x + 0.03, 0.26), (x + 0.07, 0.42), (x + 0.0, 0.56), (x + 0.06, 0.72), (x + 0.0, 0.72),
                   (x - 0.06, 0.56), (x + 0.01, 0.42)]
            pieces.append(P(pts))
        marks(m, pieces, "drei Rauchfahnen")
    return detector("smoke_detector", "Smoke detector", kw("Rauchmelder", "Smoke detector", "Detector de humo", "Rivelatore di fumo", "Détecteur de fumée"),
                    kw("automatischer Brandmelder für Rauch (optisch); Einbauort in den Shape-Daten.",
                       "automatic fire detector for smoke (optical); location in the shape data.",
                       "detector automático de humo (óptico); ubicación en los datos.", "rivelatore automatico di fumo (ottico); posizione nei dati.",
                       "détecteur automatique de fumée (optique) ; emplacement dans les données."),
                    kw("Rauchmelder, optischer Melder, automatischer Melder", "smoke detector, optical detector, automatic detector", "detector de humo",
                       "rivelatore di fumo", "détecteur de fumée"),
                    "Rauchmelder (SH-163, Deutung nach der Art von DIN 14034-6): roter Kreis, drei Rauchfahnen.", sign)


def heat_detector():
    def sign(m):
        marks(m, [R(0.46, 0.4, 0.54, 0.76), C(0.5, 0.33, 0.1)], "Thermometer")
    return detector("heat_detector", "Heat detector", kw("Wärmemelder", "Heat detector", "Detector térmico", "Rivelatore di calore", "Détecteur de chaleur"),
                    kw("automatischer Brandmelder für Wärme; Einbauort in den Shape-Daten.", "automatic fire detector for heat; location in the shape data.",
                       "detector automático de calor.", "rivelatore automatico di calore.", "détecteur automatique de chaleur."),
                    kw("Wärmemelder, Thermomelder, Hitzemelder, automatischer Melder", "heat detector, thermal detector, automatic detector",
                       "detector térmico, detector de calor", "rivelatore di calore, termico", "détecteur de chaleur, thermique"),
                    "Wärmemelder (SH-163, Deutung): roter Kreis, ein Thermometer (Säule und Kugel nebeneinander mit Fuge).", sign)


def flame_detector():
    def sign(m):
        flame = [(0.5, 0.8), (0.62, 0.6), (0.66, 0.42), (0.6, 0.28), (0.5, 0.22), (0.4, 0.28), (0.34, 0.42), (0.38, 0.6)]
        marks(m, [P(flame, [[(0.5, 0.3), (0.56, 0.38), (0.5, 0.52), (0.44, 0.38)]])], "Flamme mit Kern")
    return detector("flame_detector", "Flame detector", kw("Flammenmelder", "Flame detector", "Detector de llama", "Rivelatore di fiamma",
                                                          "Détecteur de flamme"),
                    kw("automatischer Brandmelder für Flammen (UV/IR); Einbauort in den Shape-Daten.", "automatic fire detector for flames (UV/IR).",
                       "detector automático de llama (UV/IR).", "rivelatore automatico di fiamma (UV/IR).", "détecteur automatique de flamme (UV/IR)."),
                    kw("Flammenmelder, UV, IR, automatischer Melder", "flame detector, UV, IR, automatic detector", "detector de llama, UV, IR",
                       "rivelatore di fiamma, UV, IR", "détecteur de flamme, UV, IR"),
                    "Flammenmelder (SH-163, Deutung): roter Kreis, eine Flamme mit Kern (Loch).", sign)


def manual_call_point():
    m = fire("manual_call_point", "Manual call point", kw("Handfeuermelder", "Manual call point", "Pulsador manual", "Pulsante manuale",
                                                         "Déclencheur manuel"),
             kw("Handfeuermelder (Druckknopfmelder): roter Kasten mit Knopf.", "Manual call point: red box with its button.",
                "Pulsador manual de alarma: caja roja con botón.", "Pulsante manuale d'allarme: scatola rossa con pulsante.",
                "Déclencheur manuel : boîtier rouge avec bouton."),
             more(kw("Handfeuermelder, Druckknopfmelder, Feuermelder, Alarm", "manual call point, break glass, fire alarm button",
                     "pulsador manual, pulsador de alarma", "pulsante manuale, pulsante d'allarme", "déclencheur manuel, bris de glace"), FIRE_KW),
             "Handfeuermelder (SH-163, Deutung): rotes Quadrat (gefüllt) mit weißem Knopf; die Wand unten.",
             text=kw("{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}", "{fld 0}"))
    m.cells(FillForegnd=RED, FillBkgnd=RED)
    symbol_text_below(m, color=RED)
    props(m, [prop("Name", 0, NAME, NAME_TIP, value=q("1/1"))])
    m.fields([{"value": "Prop.Name", "type": 0, "format": q("@")}])
    m.geom(R(0.1, 0.1, 0.9, 0.9), comment="Kasten (rot)")
    from common import part_fill
    part_fill(m, "Button", WHITE, [(C(0.5, 0.5, 0.2), "Knopf (weiß)")])
    return m


def panel(file, name_u, names, abbr, what, keywords, comment, w=12, h=8):
    prompts = {l: f"{names[l]} ({abbr[l]}): {what[l]}" for l in names}
    m = fire(file, name_u, names, prompts, more(keywords, FIRE_KW), comment, w=w, h=h, text=abbr)
    m.cells(TxtPinX="Width*0.5", TxtPinY="Height*0.5", TxtWidth="Width", TxtHeight="Height", TxtLocPinX="TxtWidth*0.5",
            TxtLocPinY="TxtHeight*0.5", VerticalAlign="1", LeftMargin="0 pt", RightMargin="0 pt", TopMargin="0 pt", BottomMargin="0 pt")
    m.chars([{"Size": "7 pt", "Style": "1", "Color": RED}])
    m.paras([{"HorzAlign": "1"}])
    m.geom(R(0.0, 0.0, 1.0, 1.0), comment="Feld (weiß, roter Rand)")
    m.geom(R(0.06, 0.1, 0.94, 0.9), nofill=True, comment="innerer Rand")
    return m


def fire_panel():
    return panel("fire_panel", "Fire alarm panel", kw("Brandmelderzentrale", "Fire alarm panel", "Central de incendios", "Centrale antincendio",
                                                     "Centrale incendie"),
                 kw("BMZ", "FACP", "CDI", "CRI", "CDI"),
                 kw("hier laufen die Meldungen zusammen.", "where the detectors report to.", "donde se reciben las alarmas.", "dove arrivano gli allarmi.",
                    "où arrivent les alarmes."),
                 kw("Brandmelderzentrale, BMZ, Zentrale", "fire alarm panel, control panel, FACP", "central de incendios, central",
                    "centrale antincendio, centrale", "centrale incendie, ECS"),
                 "Brandmelderzentrale (SH-163, Deutung): rotes Rechteck mit innerem Rand und der Abkürzung (BMZ) als Text.")


def sounder():
    def draw(m):
        from common import part_fill
        part_fill(m, "Sign", RED, [(P([(0.2, 0.38), (0.36, 0.38), (0.64, 0.14), (0.64, 0.86), (0.36, 0.62), (0.2, 0.62)]), "Trichter"),
                                   (R(0.72, 0.46, 0.84, 0.54), "Schall")])
    m = fire("sounder", "Sounder", kw("Akustischer Signalgeber", "Sounder", "Sirena", "Sirena", "Sirène"),
             kw("Akustischer Signalgeber (Sirene, Hupe) der Brandmeldeanlage.", "Sounder (siren, horn) of the fire alarm system.",
                "Sirena del sistema de incendios.", "Sirena dell'impianto antincendio.", "Sirène du système de détection incendie."),
             more(kw("Signalgeber, Sirene, Hupe, Alarm", "sounder, siren, horn, alarm", "sirena, alarma", "sirena, allarme", "sirène, alarme"), FIRE_KW),
             "Akustischer Signalgeber (SH-163, Deutung): rotes Quadrat (Rand), darin ein Trichter mit Schall.")
    m.geom(R(0.0, 0.0, 1.0, 1.0), comment="Feld")
    draw(m)
    return m


SYMBOLS = [smoke_detector(), heat_detector(), manual_call_point(), fire_panel(), flame_detector(), sounder()]

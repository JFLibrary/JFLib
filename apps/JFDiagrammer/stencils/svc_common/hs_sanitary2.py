# hs_sanitary2.py -- (JD44) the masters of "Sanitär und Heizung" (stencils/sanitary, SH-205) for
# make_services.py, second part: the further sanitary objects (sink, shower head, towel rail) and the
# heating objects (storage water heater, convector, radiant panel, unit heater/cooler, coil, pipe coil,
# tank) in real sizes on a master page of 1:50 like the first part (hs_sanitary.San: formatting Normal,
# areas with joints, small inner forms as holes, the wall at the top, the pipes' connection points on
# it); signs that the plan shows in paper size (the circulating pump in the pipe, the water level mark)
# as symbols of JD38's kind (make_pid.Sym).
#
# Details that must show in every design (also those without shape lines) are holes: slots of 0.6 mm on
# paper (the coil's tubes, the grooves of the drainer), the plus and minus of heating and cooling
# (DIN EN 12792); lines inside an area (the diagonal of a coil, the rays of a radiant panel) only
# complete them.  The pipe coil is a pure line object (line from the connector list).

import math

from hs_sanitary import (San, T, LANGS, kw, heat_kw, X, Y, P, R, ell, up, down, plus_hole, minus_hole, slot_x, VIEW, PLAN,
                         moveto, lineto, seg, rect, poly)
import make_pid as MP

SYMBOLS = []
HEAT = "Building;Heating"


def band(pts, t="User.J*0.3"):
    """the outline of a rectilinear polyline (points in shares) widened by t on each side: a slot as
    one closed figure"""
    def d(a, b):
        return (0 if abs(b[0] - a[0]) < 1e-9 else (1 if b[0] > a[0] else -1), 0 if abs(b[1] - a[1]) < 1e-9 else (1 if b[1] > a[1] else -1))
    segs = [d(pts[i], pts[i + 1]) for i in range(len(pts) - 1)]
    left = []
    for i, p in enumerate(pts):
        ns = []
        if i > 0:
            ns.append((-segs[i - 1][1], segs[i - 1][0]))
        if i < len(segs):
            ns.append((-segs[i][1], segs[i][0]))
        ox = sum(v[0] for v in ns) if len(ns) == 2 and ns[0] != ns[1] else ns[0][0]
        oy = sum(v[1] for v in ns) if len(ns) == 2 and ns[0] != ns[1] else ns[0][1]
        left.append((p, ox, oy))

    def at(p, ox, oy, k):
        def c(base, o):
            o *= k
            return base if o == 0 else f"{base}{'+' if o > 0 else '-'}{t}"
        return (c(X(p[0]), ox), c(Y(p[1]), oy))
    out = [at(p, ox, oy, 1) for p, ox, oy in left] + [at(p, ox, oy, -1) for p, ox, oy in reversed(left)]
    return poly(out)


def meander(x0, x1, runs, lo, hi, ends=1.0):
    """a meander of `runs` runs between x0 and x1 (shares), turning at lo and hi; it starts and ends at
    `ends` (the top edge) when runs is even"""
    xs = [x0 + (x1 - x0) * k / (runs - 1) for k in range(runs)]
    pts = [(xs[0], ends)]
    for k, x in enumerate(xs):
        y = lo if k % 2 == 0 else hi
        if k == runs - 1:
            y = ends
        if k > 0:
            pts.append((x, pts[-1][1]))
        pts.append((x, y))
    return pts


MODE = T("Betrieb", "Mode", "Modo", "Modo", "Mode")
MODE_PROMPT = T("Heizen (+), Kühlen (−) oder beides, Zeichen nach DIN EN 12792", "Heating (+), cooling (−) or both, signs to EN 12792",
                "Calefacción (+), refrigeración (−) o ambas, signos según EN 12792", "Riscaldamento (+), raffreddamento (−) o entrambi, segni secondo EN 12792",
                "Chauffage (+), refroidissement (−) ou les deux, signes selon l'EN 12792")
MODES = [T("Heizen", "Heating", "Calefacción", "Riscaldamento", "Chauffage"), T("Kühlen", "Cooling", "Refrigeración", "Raffreddamento", "Refroidissement"),
         T("Heizen und Kühlen", "Heating and cooling", "Calefacción y refrigeración", "Riscaldamento e raffreddamento", "Chauffage et refroidissement")]
FLOW_RETURN = T("Vorlauf, Rücklauf", "flow, return", "ida, retorno", "mandata, ritorno", "départ, retour")


# ------------------------------------------------------------------------------- kitchen sink
s = San("sink", "Kitchen sink",
        T("Spüle", "Kitchen sink", "Fregadero", "Lavello", "Évier"),
        T("Einbauspüle in echter Größe (Draufsicht) mit Becken und Abtropffläche; Anschlüsse an der Wand (oben) über dem Becken, von vorn gesehen: links Warmwasser, in der Mitte Abwasser, rechts Kaltwasser.",
          "Built-in kitchen sink in real size (plan view) with bowl and drainer; connections at the wall (top) behind the bowl, seen from the front: hot water left, waste in the middle, cold water right.",
          "Fregadero empotrado a tamaño real (vista en planta) con seno y escurridor; conexiones en la pared (arriba): agua caliente a la izquierda, desagüe en el centro, agua fría a la derecha.",
          "Lavello da incasso in grandezza reale (vista in pianta) con vasca e gocciolatoio; attacchi alla parete (in alto): acqua calda a sinistra, scarico al centro, acqua fredda a destra.",
          "Évier encastré en taille réelle (vue en plan) avec bac et égouttoir ; raccords au mur (en haut) : eau chaude à gauche, évacuation au milieu, eau froide à droite."),
        kw(T("Spüle, Spülbecken, Küchenspüle, Abtropffläche, Küche", "kitchen sink, sink, drainer, kitchen", "fregadero, escurridor, cocina",
             "lavello, gocciolatoio, cucina", "évier, égouttoir, cuisine")),
        "Spüle (SH-205, Visio: Spülbecken): Einbauspüle 1000 x 500 mm, das Becken links als Loch mit dem Ablauf (wieder\n"
        "gefüllt), die Armatur dahinter als Loch, die Abtropffläche rechts mit vier Rillen (Schlitze).  Anschlüsse:\n"
        "1 Kaltwasser, 2 Warmwasser, 3 Abwasser über dem Becken.",
        (1000, 40), (500, 20),
        [("Width*0.3", "Height", "0", "-1"), ("Width*0.22", "Height", "0", "-1"), ("Width*0.26", "Height", "0", "-1")])
s.geom(R(0, 0, 1, 1), "Platte")
s.geom(R(0.06, 0.14, 0.46, 0.84), "Becken (Loch)")
s.geom(ell(0.26, 0.49, "Width*0.025", "Width*0.025"), "Ablauf (im Becken: wieder gefüllt)")
s.geom(R(0.24, 0.87, 0.28, 0.95), "Armatur (Loch)")
for k, y in enumerate((0.3, 0.42, 0.54, 0.66)):
    s.geom(slot_x(0.54, 0.92, y), "Rillen der Abtropffläche (Schlitze)" if k == 0 else None)
s.done(SYMBOLS)

# ------------------------------------------------------------------------------- shower head
s = San("shower_head", "Shower head",
        T("Brause", "Shower head", "Rociador de ducha", "Soffione doccia", "Pomme de douche"),
        T("Kopfbrause mit Wandarm in echter Größe (Draufsicht); der Anschluss (Mischwasser) an der Wand oben.",
          "Shower head with wall arm in real size (plan view); the connection (mixed water) at the wall on top.",
          "Rociador con brazo de pared a tamaño real (vista en planta); la conexión (agua mezclada) en la pared arriba.",
          "Soffione con braccio a muro in grandezza reale (vista in pianta); l'attacco (acqua miscelata) alla parete in alto.",
          "Pomme de douche avec bras mural en taille réelle (vue en plan) ; le raccord (eau mitigée) au mur en haut."),
        kw(T("Brause, Duschkopf, Kopfbrause, Dusche, Regenbrause", "shower head, overhead shower, rain shower, shower", "rociador, ducha",
             "soffione, doccia", "pomme de douche, douche")),
        "Brause (SH-205, Visio: Duschkopf): Kopfbrause Ø 300 mm mit Wandarm, Kasten 300 x 450 mm; die Strahlscheibe als\n"
        "Loch, die Mitte wieder gefüllt; ein Anschluss (Mischwasser von der Armatur) an der Wand.",
        (300, 12), (450, 18), [("Width*0.5", "Height", "0", "-1")])
s.geom(R(0.45, up(0.6667), 0.55, 1), "Wandarm")
s.geom(ell(0.5, 0.3333, "Width*0.5", "Width*0.5"), "Brausekopf")
s.geom(ell(0.5, 0.3333, "Width*0.36", "Width*0.36"), "Strahlscheibe (Loch)")
s.geom(ell(0.5, 0.3333, "Width*0.08", "Width*0.08"), "Mitte (wieder gefüllt)")
s.done(SYMBOLS)

# ------------------------------------------------------------------------------- towel rail
s = San("towel_rail", "Towel rail",
        T("Handtuchhalter", "Towel rail", "Toallero", "Portasciugamani", "Porte-serviettes"),
        T("Handtuchhalter in echter Größe (Draufsicht): Stange mit zwei Wandhaltern; die Wand oben.",
          "Towel rail in real size (plan view): a bar on two wall brackets; the wall at the top.",
          "Toallero a tamaño real (vista en planta): barra con dos soportes de pared; la pared arriba.",
          "Portasciugamani in grandezza reale (vista in pianta): barra con due supporti a muro; la parete in alto.",
          "Porte-serviettes en taille réelle (vue en plan) : barre sur deux supports muraux ; le mur en haut."),
        kw(T("Handtuchhalter, Handtuchstange, Handtuchhaken, Zubehör", "towel rail, towel bar, accessory", "toallero, accesorio",
             "portasciugamani, accessorio", "porte-serviettes, accessoire")),
        "Handtuchhalter (SH-205, Visio: Handtuchhalter): Stange 600 x 30 mm vorn, zwei Wandhalter mit Fuge dahinter\n"
        "(Kasten 600 x 100 mm).", (600, 24), (100, 4))
s.geom(R(0, 0, 1, 0.3), "Stange")
s.geom(R(0.03, up(0.3), 0.09, 1), "Wandhalter")
s.geom(R(0.91, up(0.3), 0.97, 1), None)
s.done(SYMBOLS)

# ------------------------------------------------------------------------------- storage water heater
s = San("water_heater", "Storage water heater",
        T("Warmwasserspeicher", "Storage water heater", "Acumulador de agua caliente", "Bollitore ad accumulo", "Ballon d'eau chaude"),
        T("Stehender Warmwasserspeicher (Trinkwassererwärmer) in echter Größe (Draufsicht); an der Wand Kaltwasser, Warmwasser, Zirkulation und der Heizwasser-Vor- und Rücklauf.",
          "Standing storage water heater in real size (plan view); at the wall cold water, hot water, circulation and the heating flow and return.",
          "Acumulador de agua caliente vertical a tamaño real (vista en planta); en la pared agua fría, caliente, recirculación e ida y retorno de calefacción.",
          "Bollitore ad accumulo verticale in grandezza reale (vista in pianta); alla parete acqua fredda, calda, ricircolo e mandata e ritorno del riscaldamento.",
          "Ballon d'eau chaude vertical en taille réelle (vue en plan) ; au mur eau froide, eau chaude, bouclage et départ et retour de chauffage."),
        heat_kw(T("Warmwasserspeicher, Speicher, Boiler, Trinkwassererwärmer, Warmwasser", "storage water heater, hot water cylinder, boiler, calorifier",
                  "acumulador, termo, agua caliente", "bollitore, accumulo, acqua calda", "ballon, chauffe-eau, eau chaude")),
        "Warmwasserspeicher (SH-205, Visio: Boiler -- ein Warmwasserspeicher, kein Heizkessel): stehender Speicher Ø 600 mm\n"
        "(Kasten 600 x 600 mm), oben die drei Stutzen als Löcher.  Anschlüsse an der Wand: 1 Kaltwasser, 2 Warmwasser,\n"
        "3 Zirkulation, 4 Heizung Vorlauf, 5 Heizung Rücklauf (Rohrschlange des indirekt beheizten Speichers).",
        (600, 24), (600, 24),
        [("Width*0.65", "Height", "0", "-1"), ("Width*0.35", "Height", "0", "-1"), ("Width*0.5", "Height", "0", "-1"),
         ("Width*0.15", "Height", "0", "-1"), ("Width*0.85", "Height", "0", "-1")], cat=HEAT)
s.geom(ell(0.5, 0.5, "Width*0.5", "Height*0.5"), "Speicher")
for k, (x, y) in enumerate(((0.35, 0.72), (0.5, 0.78), (0.65, 0.72))):
    s.geom(ell(x, y, "Width*0.05", "Width*0.05"), "Stutzen (Löcher): Warmwasser, Zirkulation, Kaltwasser" if k == 0 else None)
s.done(SYMBOLS)

# ------------------------------------------------------------------------------- circulating pump (paper symbol in the pipe)
def on(deg, r=5.0, c=(10.0, 5.0)):
    a = math.radians(deg)
    return (round(c[0] + r * math.cos(a), 4), round(c[1] + r * math.sin(a), 4))


SYMBOLS.append(MP.Sym(
    "Circulating pump", "circulating_pump", 20, 10,
    T("Umwälzpumpe", "Circulating pump", "Bomba de circulación", "Pompa di circolazione", "Circulateur"),
    T("Umwälzpumpe (Heizung, Zirkulation) als Symbol nach ISO 10628 in Papiergröße; auf eine Rohrleitung gezogen setzt sie sich hinein, Förderrichtung nach rechts.",
      "Circulating pump (heating, circulation) as an ISO 10628 symbol in paper size; dragged onto a pipe it sits in it, delivering to the right.",
      "Bomba de circulación (calefacción, recirculación) como símbolo ISO 10628 en tamaño de papel; arrastrada sobre una tubería se inserta en ella.",
      "Pompa di circolazione (riscaldamento, ricircolo) come simbolo ISO 10628 in formato carta; trascinata su una tubazione vi si inserisce.",
      "Circulateur (chauffage, bouclage) comme symbole ISO 10628 au format papier ; glissé sur une tuyauterie, il s'y insère."),
    T("Umwälzpumpe, Heizungspumpe, Zirkulationspumpe, Pumpe, Kreiselpumpe, ISO 10628",
      "circulating pump, circulator, heating pump, circulation pump, pump, ISO 10628",
      "bomba de circulación, circulador, bomba, ISO 10628", "pompa di circolazione, circolatore, pompa, ISO 10628",
      "circulateur, pompe de circulation, pompe, ISO 10628"),
    [(0, 5, "L"), (20, 5, "R")],
    [MP.circle(10, 5, 5), MP.line((0, 5), (5, 5)), MP.line((15, 5), (20, 5)), MP.line(on(120), (15, 5), on(240))],
    text="bottom", kind="inline", categories="Building;Equipment",
    comment="Umwälzpumpe (SH-205, Visio: Pumpe): Kreiselpumpe nach ISO 10628-2 wie JD38s Inlinepumpe, halb so groß (Kreis\n"
            "Ø 10 mm, je 5 mm Stutzen, Kasten 20 x 10 mm), Papiersymbol: Begründung -- eine Umwälzpumpe ist rund 180 mm\n"
            "lang, im Plan 1:50 also 3,6 mm; Heizungs- und Sanitärpläne zeigen sie als Symbol in der Leitung, und als\n"
            "Symbol der Art inline setzt sie sich in die Rohrleitung, auf die sie fällt (Punkt 1 Saug-, Punkt 2\n"
            "Druckseite).",
))

# ------------------------------------------------------------------------------- convector
s = San("convector", "Convector",
        T("Konvektor", "Convector", "Convector", "Convettore", "Convecteur"),
        T("Konvektor (Wand- oder Unterflurkonvektor) in echter Größe (Draufsicht): Gehäuse mit Lamellengitter; Vor- und Rücklauf an den Enden.",
          "Convector (wall or trench convector) in real size (plan view): casing with a slatted grille; flow and return at its ends.",
          "Convector (de pared o de suelo) a tamaño real (vista en planta): carcasa con rejilla; ida y retorno en los extremos.",
          "Convettore (a parete o a pavimento) in grandezza reale (vista in pianta): involucro con griglia; mandata e ritorno alle estremità.",
          "Convecteur (mural ou en caniveau) en taille réelle (vue en plan) : caisson avec grille ; départ et retour aux extrémités."),
        heat_kw(T("Konvektor, Unterflurkonvektor, Bodenkonvektor, Heizkörper", "convector, trench convector, floor convector, heater",
                  "convector, convector de suelo", "convettore, convettore a pavimento", "convecteur, convecteur en caniveau")),
        "Konvektor (SH-205, Visio: Konvektor): Gehäuse 1200 x 200 mm, darin die Öffnung über dem Rippenrohr (Loch) mit\n"
        "zwölf Lamellen quer (wieder gefüllt) -- Deutung; anders als der Heizkörper (Rechteck mit Gliedern).\n"
        "Anschlüsse an den Enden: 1 Vorlauf links, 2 Rücklauf rechts.",
        (1200, 48), (200, 8), [("0", "Height*0.5", "1", "0"), ("Width", "Height*0.5", "-1", "0")], cat=HEAT)
s.geom(R(0, 0, 1, 1), "Gehäuse")
s.geom(R(0.04, 0.25, 0.96, 0.75), "Öffnung (Loch)")
for k in range(12):
    x = 0.04 + (k + 0.5) * 0.92 / 12
    s.geom(rect(f"{X(x)}-User.J*0.3", Y(0.25), f"{X(x)}+User.J*0.3", Y(0.75)), "Lamellen (wieder gefüllt)" if k == 0 else None)
s.done(SYMBOLS)

# ------------------------------------------------------------------------------- radiant panel
s = San("radiant_panel", "Radiant panel",
        T("Strahlungsheizung", "Radiant panel", "Panel radiante", "Pannello radiante", "Panneau rayonnant"),
        T("Deckenstrahlplatte (Strahlungsheizung) in echter Größe, Draufsicht mit den Registerrohren oder Vorderansicht mit der Wärmestrahlung; Vor- und Rücklauf an einem Ende.",
          "Ceiling radiant panel in real size, plan view with its register tubes or front view with the heat radiation; flow and return at one end.",
          "Panel radiante de techo a tamaño real, en planta con los tubos o de frente con la radiación; ida y retorno en un extremo.",
          "Pannello radiante a soffitto in grandezza reale, in pianta con i tubi o di fronte con l'irraggiamento; mandata e ritorno a un'estremità.",
          "Panneau rayonnant de plafond en taille réelle, en plan avec ses tubes ou de face avec le rayonnement ; départ et retour à une extrémité."),
        heat_kw(T("Strahlungsheizung, Deckenstrahlplatte, Strahlplatte, Deckenheizung, Strahlungsheizung oben, vorn",
                  "radiant panel, ceiling radiant panel, radiant heating, top view, front view", "panel radiante, calefacción radiante",
                  "pannello radiante, riscaldamento radiante", "panneau rayonnant, chauffage rayonnant")),
        "Strahlungsheizung (SH-205, Visio: Strahlungsheizung (ob.), Strahlungsheizung (vo.)): Deckenstrahlplatte;\n"
        "Draufsicht 1500 x 600 mm mit vier Registerrohren längs (Schlitze), Vorderansicht 1500 x 400 mm: die Platte\n"
        "(60 mm) unter der Decke, darunter fünf Wellen der Wärmestrahlung mit Pfeilspitzen (Deutung).  Anschlüsse am\n"
        "linken Ende: 1 Vorlauf, 2 Rücklauf.",
        (1500, 60), (600, 24),
        [("0", "IF(User.View=1,Height*0.9,Height*0.35)", "1", "0"), ("0", "IF(User.View=1,Height*0.95,Height*0.65)", "1", "0")], cat=HEAT)
s.choice("View", VIEW, T("Draufsicht (von oben) oder Vorderansicht (von vorn)", "Plan view (from above) or front view",
                         "Vista en planta (desde arriba) o vista frontal", "Vista in pianta (dall'alto) o vista frontale",
                         "Vue en plan (de dessus) ou vue de face"),
         [PLAN, T("Vorderansicht", "Front view", "Vista frontal", "Vista frontale", "Vue de face")], 0, resize=True)
s.size("User.View", [((1500, 60), (600, 24)), ((1500, 60), (400, 16))])
s.geom(R(0, 0, 1, 1), "Draufsicht: Platte", "User.View=0")
for k, y in enumerate((0.2, 0.4, 0.6, 0.8)):
    s.geom(slot_x(0.04, 0.96, y), "Registerrohre (Schlitze)" if k == 0 else None, "User.View=0")
s.geom(R(0, 0.85, 1, 1), "Vorderansicht: Platte", "User.View=1")
waves = []
for x in (0.1, 0.3, 0.5, 0.7, 0.9):
    pts = [(X(x), Y(0.8))]
    for k in range(1, 6):
        pts.append((f"{X(x)}{'+' if k % 2 else '-'}User.J*0.8", Y(0.8 - k * 0.1)))
    pts.append((X(x), Y(0.24)))
    waves += [moveto(*pts[0])] + [lineto(*p) for p in pts[1:]]
s.geom(waves, "Wärmestrahlung (Wellen)", "User.View=1", nofill=True)
for k, x in enumerate((0.1, 0.3, 0.5, 0.7, 0.9)):
    s.geom(poly([(X(x), Y(0.08)), (f"{X(x)}-User.J*1.1", Y(0.24)), (f"{X(x)}+User.J*1.1", Y(0.24))]),
           "Pfeilspitzen" if k == 0 else None, "User.View=1")
s.done(SYMBOLS)

# ------------------------------------------------------------------------------- unit heater / cooler
s = San("heater_cooler", "Heating and cooling unit",
        T("Heiz-/Kühlgerät", "Heater/cooler unit", "Unidad de calefacción y refrigeración", "Unità di riscaldamento e raffreddamento",
          "Unité de chauffage et refroidissement"),
        T("Heiz- oder Kühlgerät mit Ventilator (Ventilatorkonvektor, Luftheizer) in echter Größe (Draufsicht): Register und Ventilator nebeneinander; Vor- und Rücklauf an der Wand.",
          "Heating or cooling unit with a fan (fan coil, unit heater) in real size (plan view): coil and fan side by side; flow and return at the wall.",
          "Unidad de calefacción o refrigeración con ventilador (fancoil, aerotermo) a tamaño real (vista en planta): batería y ventilador; ida y retorno en la pared.",
          "Unità di riscaldamento o raffreddamento con ventilatore (ventilconvettore, aerotermo) in grandezza reale (vista in pianta): batteria e ventilatore; mandata e ritorno alla parete.",
          "Unité de chauffage ou de refroidissement à ventilateur (ventilo-convecteur, aérotherme) en taille réelle (vue en plan) : batterie et ventilateur ; départ et retour au mur."),
        heat_kw(T("Heizgerät, Kühlgerät, Heizer, Kühler, Ventilatorkonvektor, Fan-Coil, Luftheizer, Truhengerät",
                  "heater, cooler, fan coil unit, unit heater, cabinet unit", "fancoil, aerotermo, unidad", "ventilconvettore, aerotermo, unità",
                  "ventilo-convecteur, aérotherme, unité")),
        "Heiz-/Kühlgerät (SH-205, Visio: Heizer/Kühler): Truhengerät 1000 x 250 mm, links das Register (Diagonale, Plus und\n"
        "Minus als Löcher nach DIN EN 12792), mit Fuge rechts der Ventilator (Kreis als Loch, die Nabe wieder gefüllt);\n"
        "Betrieb Heizen/Kühlen/beides im Kontextmenü.  Anschlüsse an der Wand: 1 Vorlauf, 2 Rücklauf.",
        (1000, 40), (250, 10), [("Width*0.1", "Height", "0", "-1"), ("Width*0.2", "Height", "0", "-1")], cat=HEAT)
s.choice("Mode", MODE, MODE_PROMPT, MODES, 2)
s.geom(rect("0", "0", "Width*0.6-User.J*0.5", "Height"), "Register")
s.geom(rect("Width*0.6+User.J*0.5", "0", "Width", "Height"), "Ventilator")
s.geom(seg("0", "0", "Width*0.6-User.J*0.5", "Height"), "Diagonale des Registers", nofill=True)
s.geom(plus_hole(0.14, 0.65, "Height*0.2"), "Plus (Loch): Heizen", "User.Mode<>1")
s.geom(minus_hole(0.46, 0.35, "Height*0.2"), "Minus (Loch): Kühlen", "User.Mode<>0")
s.geom(ell(0.8, 0.5, "Height*0.36", "Height*0.36"), "Ventilatorrad (Loch)")
s.geom(ell(0.8, 0.5, "Height*0.1", "Height*0.1"), "Nabe (wieder gefüllt)")
s.done(SYMBOLS)

# ------------------------------------------------------------------------------- heating / cooling coil
s = San("coil", "Heating and cooling coil",
        T("Heiz-/Kühlschlange", "Heating/cooling coil", "Serpentín de calefacción/refrigeración", "Serpentina di riscaldamento/raffreddamento",
          "Serpentin de chauffage/refroidissement"),
        T("Heiz- oder Kühlschlange (Lamellenregister) in echter Größe (Draufsicht): Gehäuse mit der Rohrschlange; Vor- und Rücklauf an der Wand.",
          "Heating or cooling coil (finned register) in real size (plan view): casing with the tube coil; flow and return at the wall.",
          "Serpentín de calefacción o refrigeración (batería de aletas) a tamaño real (vista en planta); ida y retorno en la pared.",
          "Serpentina di riscaldamento o raffreddamento (batteria alettata) in grandezza reale (vista in pianta); mandata e ritorno alla parete.",
          "Serpentin de chauffage ou de refroidissement (batterie à ailettes) en taille réelle (vue en plan) ; départ et retour au mur."),
        heat_kw(T("Heizschlange, Kühlschlange, Heizregister, Kühlregister, Lamellenregister", "heating coil, cooling coil, finned coil, register",
                  "serpentín, batería", "serpentina, batteria", "serpentin, batterie")),
        "Heiz-/Kühlschlange (SH-205, Visio: Heiz-/Kühlschlange): Gehäuse 1000 x 400 mm, darin die Rohrschlange aus sechs\n"
        "Läufen als Schlitz (0,6 mm auf dem Papier), rechts Plus und Minus als Löcher (DIN EN 12792); Betrieb\n"
        "Heizen/Kühlen/beides im Kontextmenü.  Anschlüsse oben, wo die Schlange die Wand erreicht: 1 Vorlauf, 2 Rücklauf.",
        (1000, 40), (400, 16), [("Width*0.1", "Height", "0", "-1"), ("Width*0.7", "Height", "0", "-1")], cat=HEAT)
s.choice("Mode", MODE, MODE_PROMPT, MODES, 2)
s.geom(R(0, 0, 1, 1), "Gehäuse")
s.geom(band(meander(0.1, 0.7, 6, 0.15, 0.8)), "Rohrschlange (Schlitz)")
s.geom(plus_hole(0.87, 0.68, "Height*0.12"), "Plus (Loch): Heizen", "User.Mode<>1")
s.geom(minus_hole(0.87, 0.32, "Height*0.12"), "Minus (Loch): Kühlen", "User.Mode<>0")
s.done(SYMBOLS)

# ------------------------------------------------------------------------------- pipe coil (lines)
s = San("pipe_coil", "Pipe coil",
        T("Rohrschlange", "Pipe coil", "Serpentín de tubo", "Serpentina di tubo", "Serpentin de tuyau"),
        T("Rohrschlange (Heizkreis einer Flächenheizung, Heizschlange) in echter Größe als Linie (Draufsicht); Anfang und Ende an der Wand oben.",
          "Pipe coil (circuit of a surface heating, heating coil) in real size as a line (plan view); start and end at the wall on top.",
          "Serpentín de tubo (circuito de suelo radiante) a tamaño real como línea (vista en planta); inicio y fin en la pared arriba.",
          "Serpentina di tubo (circuito di riscaldamento a pavimento) in grandezza reale come linea (vista in pianta); inizio e fine alla parete in alto.",
          "Serpentin de tuyau (circuit de plancher chauffant) en taille réelle comme ligne (vue en plan) ; début et fin au mur en haut."),
        heat_kw(T("Rohrschlange, Heizschlange, Fußbodenheizung, Flächenheizung, Heizkreis, Mäander", "pipe coil, heating coil, underfloor heating, circuit, meander",
                  "serpentín, suelo radiante", "serpentina, pavimento radiante", "serpentin, plancher chauffant")),
        "Rohrschlange (SH-205, Visio: Rohrschlange): ein reines Linien-Shape (Linie aus der Verbinder-Liste, Stilregeln):\n"
        "Mäander aus sechs Läufen in 1200 x 800 mm; Anfang und Ende oben an der Wand: 1 Vorlauf, 2 Rücklauf.",
        (1200, 48), (800, 32), [("Width*0.06", "Height", "0", "-1"), ("Width*0.94", "Height", "0", "-1")], cat=HEAT, lines=True)
pts = meander(0.06, 0.94, 6, 0.06, 0.88)
s.geom([moveto(X(pts[0][0]), Y(pts[0][1]))] + [lineto(X(x), Y(y)) for x, y in pts[1:]], "Rohrschlange", nofill=True)
s.done(SYMBOLS)

# ------------------------------------------------------------------------------- tank
s = San("tank", "Plumbing tank",
        T("Behälter", "Tank", "Depósito", "Serbatoio", "Réservoir"),
        T("Behälter (Speicher, Ausdehnungsgefäß) in echter Größe als Ansicht, offen oder geschlossen, mit dem Wasser; Zulauf links, Ablauf unten, Überlauf rechts.",
          "Tank (storage tank, expansion vessel) in real size as an elevation, open or closed, with its water; inlet left, outlet below, overflow right.",
          "Depósito (acumulador, vaso de expansión) a tamaño real en alzado, abierto o cerrado, con el agua; entrada a la izquierda, salida abajo.",
          "Serbatoio (accumulo, vaso di espansione) in grandezza reale in prospetto, aperto o chiuso, con l'acqua; ingresso a sinistra, uscita in basso.",
          "Réservoir (stockage, vase d'expansion) en taille réelle en élévation, ouvert ou fermé, avec l'eau ; arrivée à gauche, sortie en bas."),
        heat_kw(T("Behälter, Tank, Tank offen, Tank geschlossen, Ausdehnungsgefäß, Wasserbehälter", "tank, open tank, closed tank, expansion vessel, water tank",
                  "depósito, tanque, vaso de expansión", "serbatoio, vasca, vaso di espansione", "réservoir, cuve, vase d'expansion")),
        "Behälter (SH-205, Visio: Tank offen, Tank geschlossen): Ansicht 1000 x 1200 mm, die Wand 1,5 mm auf dem Papier;\n"
        "offen ohne Deckel (U-Form), geschlossen als Rahmen; darin mit Fuge das Wasser bis 70 % der Höhe.  Anschlüsse:\n"
        "1 Zulauf links, 2 Ablauf unten, 3 Überlauf rechts.",
        (1000, 40), (1200, 48), [("0", "Height*0.85", "1", "0"), ("Width*0.5", "0", "0", "1"), ("Width", "Height*0.8", "-1", "0")], cat=HEAT)
s.choice("Kind", T("Bauart", "Type", "Tipo", "Tipo", "Type"), T("Offen (ohne Deckel) oder geschlossen", "Open (no lid) or closed",
                                                               "Abierto (sin tapa) o cerrado", "Aperto (senza coperchio) o chiuso",
                                                               "Ouvert (sans couvercle) ou fermé"),
         [T("Offen", "Open", "Abierto", "Aperto", "Ouvert"), T("Geschlossen", "Closed", "Cerrado", "Chiuso", "Fermé")], 0)
t = "User.J*1.5"
s.geom(poly([("0", "0"), ("Width", "0"), ("Width", "Height"), (f"Width-{t}", "Height"), (f"Width-{t}", t), (t, t), (t, "Height"), ("0", "Height")]),
       "offen: Wand und Boden (U-Form)", "User.Kind=0")
s.geom(R(0, 0, 1, 1), "geschlossen: Außenkante", "User.Kind=1")
s.geom(rect(t, t, f"Width-{t}", f"Height-{t}"), "Innenraum (Loch)", "User.Kind=1")
s.geom(rect(f"{t}+User.J", f"{t}+User.J", f"Width-{t}-User.J", "Height*0.7"), "Wasser (mit Fuge zur Wand)")
s.done(SYMBOLS)

# ------------------------------------------------------------------------------- water level mark (paper symbol)
SYMBOLS.append(MP.Sym(
    "Water level mark", "water_level", 20, 10,
    T("Wasserspiegel", "Water level", "Nivel del agua", "Livello dell'acqua", "Niveau d'eau"),
    T("Zeichen für den Wasserspiegel in Papiergröße: das auf der Wasserlinie stehende Dreieck mit zwei kürzer werdenden Strichen darunter; die Höhe als Beschriftung.",
      "Water level mark in paper size: the triangle standing on the water line with two shortening strokes below; the level as its label.",
      "Marca del nivel del agua en tamaño de papel: el triángulo sobre la línea de agua con dos trazos debajo; la cota como etiqueta.",
      "Segno del livello dell'acqua in formato carta: il triangolo sulla linea dell'acqua con due tratti sotto; la quota come etichetta.",
      "Repère du niveau d'eau au format papier : le triangle sur la ligne d'eau avec deux traits dessous ; la cote comme étiquette."),
    T("Wasserspiegel, Wasseroberfläche, Wasserstand, Pegel, Niveau, Höhenkote", "water level, water surface, level mark, gauge",
      "nivel del agua, superficie del agua, cota", "livello dell'acqua, superficie, quota", "niveau d'eau, surface de l'eau, cote"),
    [],
    [MP.line((0, 5), (20, 5)), MP.body((7.5, 9.5), (12.5, 9.5), (10, 5)), MP.line((7, 3.5), (13, 3.5)), MP.line((8.5, 2), (11.5, 2))],
    text="right", objtype=0, categories="Building;Annotation",
    comment="Wasserspiegel (SH-205, Visio: Wasseroberfläche): Papierzeichen 20 x 10 mm -- die Wasserlinie, darauf mit der\n"
            "Spitze ein Dreieck (getönt), darunter zwei kürzer werdende Striche (Deutung nach dem üblichen Zeichen für\n"
            "den Wasserstand).  Papiergröße wie eine Höhenkote: auf jedem Maßstab gleich groß; der Wert als Beschriftung.",
))

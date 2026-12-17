# sym_springs.py -- (JD41) the masters of "Federn und Lager" (stencils/mech_springs, SH-077) for
# make_mech.py, first part (probe sheet): deep groove ball bearing (ISO 8826), compression spring
# (ISO 2162-1), spur gear seen from the front (ISO 2203) and tapped hole seen from the end (ISO 6410),
# to scale from the shape data (parts.py).
#
# Bearings are drawn in section, both halves about the axis (horizontal), with the representation
# in the context menu: the section with rings and rolling element, or simplified after ISO 8826-1
# (a free-standing upright cross in each half).  Springs lie along x.

from make_pid import T
from parts import KW_FORMS, fill_keywords, Part, table, D, P

SYMBOLS = []


def add(p):
    SYMBOLS.append(p)
    return p


MID = "Height*0.5"


def num(name, label, prompt, value):
    """a number of the shape data (mm or a count)"""
    return {"name": name, "type": 2, "label": label, "prompt": prompt, "value": value}


VIEW = {"name": "View", "type": 1,
        "label": T("Darstellung", "Representation", "Representación", "Rappresentazione", "Représentation"),
        "prompt": T("Schnitt mit Ringen und Wälzkörper, oder vereinfacht nach ISO 8826-1 (Kreuz)",
                    "Section with rings and rolling element, or simplified to ISO 8826-1 (cross)",
                    "Sección con anillos y elemento rodante, o simplificada según ISO 8826-1 (cruz)",
                    "Sezione con anelli e corpo volvente, o semplificata secondo ISO 8826-1 (croce)",
                    "Coupe avec bagues et élément roulant, ou simplifiée selon l'ISO 8826-1 (croix)"),
        "format": T("Schnitt;Vereinfacht (ISO 8826-1)", "Section;Simplified (ISO 8826-1)", "Sección;Simplificada (ISO 8826-1)",
                    "Sezione;Semplificata (ISO 8826-1)", "Coupe;Simplifiée (ISO 8826-1)"),
        "value": "INDEX(0,Prop.View.Format)"}
VIEW_MENU = T("Darstellung", "Representation", "Representación", "Rappresentazione", "Représentation")
VIEW_OPTS = [T("Schnitt", "Section", "Sección", "Sezione", "Coupe"),
             T("Vereinfacht (ISO 8826-1)", "Simplified (ISO 8826-1)", "Simplificada (ISO 8826-1)", "Semplificata (ISO 8826-1)",
               "Simplifiée (ISO 8826-1)")]


def view_actions(p):
    p.actions.append({"name": "View", "menu": VIEW_MENU})
    for k, opt in enumerate(VIEW_OPTS):
        p.actions.append({"name": f"View{k}", "action": f'SETF(GETREF(Prop.View),"INDEX({k},Prop.View.Format)")',
                          "checked": f"User.V={k}", "flyout": True, "menu": opt})


# ---------------------------------------------------------------- deep groove ball bearing
b = Part(
    "Deep groove ball bearing", "ball_bearing",
    T("Rillenkugellager", "Deep groove ball bearing", "Rodamiento rígido de bolas", "Cuscinetto radiale a sfere", "Roulement à billes"),
    T("Rillenkugellager im Schnitt, beide Hälften um die Achse, maßstäblich aus Bohrung d, Außendurchmesser D und Breite B.",
      "Deep groove ball bearing in section, both halves about the axis, to scale from bore d, outside diameter D and width B.",
      "Rodamiento rígido de bolas en sección, ambas mitades respecto al eje, a escala según agujero d, diámetro exterior D y anchura B.",
      "Cuscinetto radiale a sfere in sezione, entrambe le metà attorno all'asse, in scala da foro d, diametro esterno D e larghezza B.",
      "Roulement à billes en coupe, les deux moitiés autour de l'axe, à l'échelle selon alésage d, diamètre extérieur D et largeur B."),
    T("Rillenkugellager, Kugellager, Wälzlager, Lager, ISO 8826, DIN 625, 6205, Normteil",
      "deep groove ball bearing, ball bearing, rolling bearing, bearing, ISO 8826, 6205, standard part",
      "rodamiento de bolas, rodamiento, cojinete, ISO 8826, pieza normalizada",
      "cuscinetto a sfere, cuscinetto volvente, ISO 8826, parte normalizzata",
      "roulement à billes, roulement, palier, ISO 8826, pièce normalisée"),
    "User.B", "User.DA",
    "Rillenkugellager (ISO 8826, Maße wie DIN 625 Reihe 62: 6205 = 25 x 52 x 15 voreingestellt): Ringe je 0,28 der\n"
    "Querschnittshöhe, Kugel Ø 0,5 der Höhe im Teil Cover; vereinfacht nach ISO 8826-1 ein freistehendes Kreuz je Hälfte.\n"
    "Visio: Rillenkugell…",
    size=None,
    user=[("V", "MAX(0,LOOKUP(Prop.View,Prop.View.Format))", None, "0 Schnitt, 1 vereinfacht"),
          ("DI", "Prop.Bore*1 mm", None, "Bohrung d"), ("DA", "Prop.Outer*1 mm", None, "Außendurchmesser D"),
          ("B", "Prop.BWidth*1 mm", None, "Breite B"), ("H", "(User.DA-User.DI)*0.5", None, "Querschnittshöhe"),
          ("T", "User.H*0.28", None, "Ringdicke")],
    props=[num("Bore", T("Bohrung d (mm)", "Bore d (mm)", "Agujero d (mm)", "Foro d (mm)", "Alésage d (mm)"),
               T("Innendurchmesser", "Inside diameter", "Diámetro interior", "Diametro interno", "Diamètre intérieur"), "25"),
           num("Outer", T("Außendurchmesser D (mm)", "Outside diameter D (mm)", "Diámetro exterior D (mm)", "Diametro esterno D (mm)",
                          "Diamètre extérieur D (mm)"),
               T("Außendurchmesser", "Outside diameter", "Diámetro exterior", "Diametro esterno", "Diamètre extérieur"), "52"),
           num("BWidth", T("Breite B (mm)", "Width B (mm)", "Anchura B (mm)", "Larghezza B (mm)", "Largeur B (mm)"),
               T("Breite des Lagers", "Width of the bearing", "Anchura del rodamiento", "Larghezza del cuscinetto", "Largeur du roulement"), "15"),
           VIEW],
)
for lo in ("0", f"{MID}+User.DI*0.5"):
    hi = f"{lo}+User.H" if lo != "0" else "User.H"
    # the two rings of this half
    b.body([(0, lo), ("Width", lo), ("Width", f"{lo}+User.T"), (0, f"{lo}+User.T")], show="User.V=0")
    b.body([(0, f"{hi}-User.T"), ("Width", f"{hi}-User.T"), ("Width", hi), (0, hi)], show="User.V=0")
    b.cover(circle=("Width*0.5", f"{lo}+User.H*0.5", "MIN(User.H*0.25,Width*0.4)"), show="User.V=0")
    # simplified: the outline of the half with a free-standing upright cross
    b.body([(0, lo), ("Width", lo), ("Width", hi), (0, hi)], show="User.V=1")
    b.lines([("Width*0.5", f"{lo}+User.H*0.2"), ("Width*0.5", f"{lo}+User.H*0.8")],
            [("Width*0.5-MIN(User.H,Width)*0.3", f"{lo}+User.H*0.5"), ("Width*0.5+MIN(User.H,Width)*0.3", f"{lo}+User.H*0.5")], show="User.V=1")
b.axis([("-2 mm", MID), ("Width+2 mm", MID)])
view_actions(b)
add(b)

# ---------------------------------------------------------------- compression spring
NMAX = 20
sp = Part(
    "Compression spring", "compression_spring",
    T("Schraubendruckfeder", "Compression spring", "Resorte de compresión", "Molla di compressione", "Ressort de compression"),
    T("Zylindrische Schraubendruckfeder nach ISO 2162-1 in Ansicht oder vereinfacht, maßstäblich aus Außendurchmesser, Länge und Windungszahl.",
      "Cylindrical helical compression spring to ISO 2162-1 in view or simplified, to scale from outside diameter, length and number of coils.",
      "Resorte helicoidal de compresión según ISO 2162-1 en vista o simplificado, a escala según diámetro exterior, longitud y número de espiras.",
      "Molla elicoidale di compressione secondo ISO 2162-1 in vista o semplificata, in scala da diametro esterno, lunghezza e numero di spire.",
      "Ressort hélicoïdal de compression selon l'ISO 2162-1 en vue ou simplifié, à l'échelle selon diamètre extérieur, longueur et nombre de spires."),
    T("Druckfeder, Schraubenfeder, Feder, Spiralfeder, ISO 2162, DIN 2095",
      "compression spring, helical spring, coil spring, spring, ISO 2162",
      "resorte de compresión, resorte helicoidal, muelle, ISO 2162",
      "molla di compressione, molla elicoidale, molla, ISO 2162",
      "ressort de compression, ressort hélicoïdal, ressort, ISO 2162"),
    "User.L", "User.DA",
    "Schraubendruckfeder (ISO 2162-1): Ansicht = je Windung die sichtbare Schräge vom unteren zum oberen Umriss,\n"
    "vereinfacht = Zickzack auf der Achse; bis 20 Windungen (die übrigen fallen ans Ende).  Visio: Schraubenf…",
    size=None,
    user=[("V", "MAX(0,LOOKUP(Prop.View,Prop.View.Format))", None, "0 Ansicht, 1 vereinfacht"),
          ("L", "Prop.Length*1 mm", None, "Länge L0"), ("DA", "Prop.Outer*1 mm", None, "Außendurchmesser"),
          ("N", f"MAX(1,MIN({NMAX},INT(Prop.Coils)))", None, "Windungen (1 bis 20)"), ("PT", "User.L/User.N", None, "Steigung")],
    props=[num("Length", T("Länge L0 (mm)", "Length L0 (mm)", "Longitud L0 (mm)", "Lunghezza L0 (mm)", "Longueur L0 (mm)"),
               T("Ungespannte Länge", "Free length", "Longitud libre", "Lunghezza libera", "Longueur libre"), "50"),
           num("Outer", T("Außendurchmesser (mm)", "Outside diameter (mm)", "Diámetro exterior (mm)", "Diametro esterno (mm)", "Diamètre extérieur (mm)"),
               T("Außendurchmesser der Feder", "Outside diameter of the spring", "Diámetro exterior del resorte", "Diametro esterno della molla",
                 "Diamètre extérieur du ressort"), "16"),
           num("Coils", T("Windungen", "Coils", "Espiras", "Spire", "Spires"),
               T("Zahl der Windungen (1 bis 20)", "Number of coils (1 to 20)", "Número de espiras (1 a 20)", "Numero di spire (da 1 a 20)",
                 "Nombre de spires (1 à 20)"), "8"),
           dict(VIEW, format=T("Ansicht;Vereinfacht", "View;Simplified", "Vista;Simplificada", "Vista;Semplificata", "Vue;Simplifiée"))],
)
# view: the end coils as upright lines, each coil a slant from the lower to the upper outline
segs = [[(0, 0), (0, "Height")], [("Width", 0), ("Width", "Height")]]
for k in range(NMAX):
    x0 = f"MIN({k},User.N)*User.PT"
    x1 = f"MIN({k}+0.5,User.N)*User.PT"
    segs.append([(x0, 0), (x1, "Height")])
    x2 = f"MIN({k}+1,User.N)*User.PT"
    segs.append([(x1, "Height"), (x2, 0)])
sp.lines(*segs[:2], show="User.V=0")
sp.lines(*[sg for i, sg in enumerate(segs[2:]) if i % 2 == 0], show="User.V=0")
sp.thin(*[sg for i, sg in enumerate(segs[2:]) if i % 2 == 1], show="User.V=0")
# simplified: a zigzag on the axis
zz = [(0, MID)]
for k in range(NMAX):
    zz.append((f"MIN({k}+0.25,User.N)*User.PT", f"IF({k}<User.N,Height,{MID})"))
    zz.append((f"MIN({k}+0.75,User.N)*User.PT", f"IF({k}<User.N,0,{MID})"))
zz.append(("Width", MID))
sp.lines(zz, show="User.V=1")
sp.axis([("-2 mm", MID), ("Width+2 mm", MID)])
sp.actions.append({"name": "View", "menu": VIEW_MENU})
for k, opt in enumerate([T("Ansicht", "View", "Vista", "Vista", "Vue"), T("Vereinfacht", "Simplified", "Simplificada", "Semplificata", "Simplifiée")]):
    sp.actions.append({"name": f"View{k}", "action": f'SETF(GETREF(Prop.View),"INDEX({k},Prop.View.Format)")',
                       "checked": f"User.V={k}", "flyout": True, "menu": opt})
add(sp)

# ---------------------------------------------------------------- spur gear
g = Part(
    "Spur gear", "spur_gear",
    T("Stirnrad", "Spur gear", "Rueda dentada recta", "Ruota dentata cilindrica", "Roue dentée droite"),
    T("Stirnrad in der Ansicht in Achsrichtung nach ISO 2203: Kopfkreis, Teilkreis strichpunktiert, Bohrung; maßstäblich aus Modul, Zähnezahl und Bohrung.",
      "Spur gear seen along its axis to ISO 2203: tip circle, pitch circle dash-dot, bore; to scale from module, number of teeth and bore.",
      "Rueda dentada vista según su eje según ISO 2203: círculo de cabeza, primitivo en trazo y punto, agujero; a escala según módulo, dientes y agujero.",
      "Ruota dentata vista lungo l'asse secondo ISO 2203: circonferenza di testa, primitiva a tratto e punto, foro; in scala da modulo, denti e foro.",
      "Roue dentée vue suivant son axe selon l'ISO 2203 : cercle de tête, cercle primitif en trait mixte, alésage ; à l'échelle selon module, dents et alésage."),
    T("Zahnrad, Stirnrad, Getriebe, Teilkreis, Modul, ISO 2203",
      "gear, spur gear, gearwheel, pitch circle, module, ISO 2203",
      "engranaje, rueda dentada, piñón, círculo primitivo, módulo, ISO 2203",
      "ingranaggio, ruota dentata, circonferenza primitiva, modulo, ISO 2203",
      "engrenage, roue dentée, pignon, cercle primitif, module, ISO 2203"),
    "User.DA", "User.DA",
    "Stirnrad (ISO 2203, vereinfacht): Kopfkreis da = m (z + 2) voll, Teilkreis d = m z strichpunktiert, Fußkreis\n"
    "df = m (z - 2,5) dünn, Bohrung; Mittellinien.  Visio: Getriebe.",
    size=None, label="right",
    user=[("M", "Prop.Module*1 mm", None, "Modul m"), ("Z", "MAX(6,INT(Prop.Teeth))", None, "Zähnezahl z"),
          ("DA", "User.M*(User.Z+2)", None, "Kopfkreis"), ("DP", "User.M*User.Z", None, "Teilkreis"),
          ("DF", "User.M*(User.Z-2.5)", None, "Fußkreis"), ("DB", "MIN(Prop.Bore*1 mm,User.DF*0.8)", None, "Bohrung")],
    props=[num("Module", T("Modul m (mm)", "Module m (mm)", "Módulo m (mm)", "Modulo m (mm)", "Module m (mm)"),
               T("Modul der Verzahnung", "Module of the toothing", "Módulo del dentado", "Modulo della dentatura", "Module de la denture"), "1.5"),
           num("Teeth", T("Zähnezahl z", "Number of teeth z", "Número de dientes z", "Numero di denti z", "Nombre de dents z"),
               T("Zahl der Zähne", "Number of teeth", "Número de dientes", "Numero di denti", "Nombre de dents"), "24"),
           num("Bore", T("Bohrung (mm)", "Bore (mm)", "Agujero (mm)", "Foro (mm)", "Alésage (mm)"),
               T("Durchmesser der Bohrung", "Diameter of the bore", "Diámetro del agujero", "Diametro del foro", "Diamètre de l'alésage"), "20")],
)
g.circle("Width*0.5", MID, "User.DA*0.5")
g.circle("Width*0.5", MID, "User.DB*0.5")
g.axis_circle("Width*0.5", MID, "User.DP*0.5")
g.thin_circle("Width*0.5", MID, "User.DF*0.5")
g.axis([("-2 mm", MID), ("Width+2 mm", MID)], [("Width*0.5", "-2 mm"), ("Width*0.5", "Height+2 mm")])
add(g)

# ---------------------------------------------------------------- tapped hole, end view
th = Part(
    "Tapped hole end view", "tapped_hole_top",
    T("Gewindebohrung von oben", "Tapped hole, end view", "Agujero roscado, vista frontal", "Foro filettato, vista frontale",
      "Trou taraudé, vue de bout"),
    T("Gewindebohrung in der Draufsicht nach ISO 6410: Kernloch als voller Kreis, Nenndurchmesser als dünner Dreiviertelkreis; maßstäblich aus der Gewindegröße.",
      "Tapped hole seen from the end to ISO 6410: core hole as a full circle, nominal diameter as a thin three-quarter circle; to scale from the thread size.",
      "Agujero roscado visto de frente según ISO 6410: agujero de núcleo como círculo completo, diámetro nominal como tres cuartos de círculo fino; a escala.",
      "Foro filettato visto di fronte secondo ISO 6410: foro di nocciolo come cerchio intero, diametro nominale come tre quarti di cerchio sottile; in scala.",
      "Trou taraudé vu de bout selon l'ISO 6410 : avant-trou en cercle plein, diamètre nominal en trois quarts de cercle fin ; à l'échelle."),
    T("Gewindebohrung, Innengewinde, Gewinde, Bohrung, Draufsicht, ISO 6410",
      "tapped hole, internal thread, thread, hole, end view, ISO 6410",
      "agujero roscado, rosca interior, rosca, agujero, ISO 6410",
      "foro filettato, filettatura interna, filettatura, foro, ISO 6410",
      "trou taraudé, filetage intérieur, taraudage, trou, ISO 6410"),
    "User.D", "User.D",
    "Gewindebohrung von oben (ISO 6410): Kernloch d3 als sichtbare Kante, Nenndurchmesser d als dünner Dreiviertelkreis\n"
    "(offen oben rechts), Mittellinien.  Visio: Gewindebo… 1.",
    size=5, label="right",
)
th.circle("Width*0.5", MID, "User.D3*0.5", fill=False)
r = "User.D*0.5"
th.thin_arc("Width*0.5", f"{MID}+{r}", "Width*0.5+User.D*0.5", MID, f"Width*0.5-{r}*0.7071", f"{MID}-{r}*0.7071")
th.axis([("-2 mm", MID), ("Width+2 mm", MID)], [("Width*0.5", "-2 mm"), ("Width*0.5", "Height+2 mm")])
add(th)
fill_keywords(SYMBOLS, KW_FORMS)

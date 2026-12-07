# hs_diffusers.py -- (JD44) the masters of "Luftdurchlässe und Gitter" (stencils/hvac_diffusers, SH-206)
# for make_services.py, first part (probe sheet): air terminals in real sizes on a master page of 1:50
# (Visio: Schieber, Gitter und Diffusoren -- "Schieber" translates "Registers").  The kind of air tints
# them as the ducts (ducts.py) and turns their arrows out (supply, outdoor, recirculation) or in
# (extract, exhaust); the volume flow from the shape data stands below them (250 m³/h).  The wall
# grille sits in a wall as a door does (JD31, User.JFD_Opening), the others lie in the ceiling.

from ducts import (T, Master, LANGS, LOOK, TINT, air_fill, choice_rows, length_prop, number_prop, q, moveto, lineto, poly, rect, seg,
                   AIR_LABEL, AIR_PROMPT, AIR_NAMES)

SYMBOLS = []
CAT = "HVAC;Terminal"

FLOW_L = T("Volumenstrom", "Air flow", "Caudal", "Portata", "Débit")
FLOW_P = T("Volumenstrom in m³/h (0: kein Text)", "Air flow in m³/h (0: no text)", "Caudal en m³/h (0: sin texto)", "Portata in m³/h (0: nessun testo)",
           "Débit en m³/h (0 : pas de texte)")
OUT = "OR(User.Air=1,User.Air=2,User.Air=5)"
IN = "OR(User.Air=3,User.Air=4)"


def terminal(file, nameu, names, prompts, keywords, comment, size, air, draw, flow=250, user=""):
    """size: ((w mm, w in), (h mm, h in)) from Prop.Length and Prop.Depth; user: User rows of its own"""
    (wm, wu), (hm, hu) = size
    m = Master(file, nameu, names, prompts, keywords, comment=comment, scale="1:50", line_style="Connector", fill_style="Normal",
               text_style="Normal", text={l: "{fld 0} m³/h" for l in LANGS})
    m.cells(Width="GUARD(Prop.Length)", Height="GUARD(Prop.Depth)", LockWidth="1", LockHeight="1", **LOOK)
    m.cells(FillForegnd=air_fill(), FillBkgnd="FillForegnd", HideText="Prop.Flow<=0")
    m.cells(TxtWidth="30 mm*User.S", TxtHeight="4 mm*User.S", TxtPinX="Width*0.5", TxtPinY="-1 mm*User.S", TxtLocPinX="TxtWidth*0.5",
            TxtLocPinY="TxtHeight", LeftMargin="0 pt", RightMargin="0 pt", TopMargin="0 pt", BottomMargin="0 pt", VerticalAlign="0")
    au, ap, aa = choice_rows("Air", AIR_LABEL, AIR_PROMPT, AIR_NAMES, air)
    m.raw("[User]\n# Papiermaß je Zeichnungseinheit der Seite\nS: Value = ThePage!DrawingScale/ThePage!PageScale\n"
          f'msvShapeCategories: Value = "{CAT}"\n' + au + user)
    m.raw("[Property]\n" + length_prop("Length", T("Länge", "Length", "Longitud", "Lunghezza", "Longueur"),
                                       T("Länge des Durchlasses", "Length of the terminal", "Longitud del difusor", "Lunghezza del diffusore",
                                         "Longueur du diffuseur"), f"{wm} mm", f"{wu} in")
          + length_prop("Depth", T("Breite", "Width", "Ancho", "Larghezza", "Largeur"),
                        T("Breite des Durchlasses", "Width of the terminal", "Ancho del difusor", "Larghezza del diffusore", "Largeur du diffuseur"),
                        f"{hm} mm", f"{hu} in")
          + ap + number_prop("Flow", FLOW_L, FLOW_P, str(flow)))
    m.raw("[Actions]\n" + aa)
    m.raw('[Field]\nRow  Value = Prop.Flow; Type = 2; Format = "0"\n')
    m.chars([{"Size": "7 pt"}])
    m.paras([{"HorzAlign": "1"}])
    m.connections([("Width*0.5", "Height*0.5", "0", "0")])
    for rows, kw in draw:
        m.geom(rows, **kw)
    return m


def vee(tip, back, half=0.06):
    """an open arrowhead: two strokes from the tip back along -> rows (fractions of the box)"""
    dx, dy = tip[0] - back[0], tip[1] - back[1]
    ln = (dx * dx + dy * dy) ** 0.5
    ux, uy = dx / ln, dy / ln
    b = (tip[0] - ux * 0.1, tip[1] - uy * 0.1)
    p1 = (b[0] - uy * half, b[1] + ux * half)
    p2 = (b[0] + uy * half, b[1] - ux * half)
    f = lambda v: f"{v:.4f}".rstrip("0").rstrip(".")
    return [moveto(f"Width*{f(p1[0])}", f"Height*{f(p1[1])}"), lineto(f"Width*{f(tip[0])}", f"Height*{f(tip[1])}"),
            lineto(f"Width*{f(p2[0])}", f"Height*{f(p2[1])}")]


def ceiling_draw():
    out = [(rect("0", "0", "Width", "Height"), {}),
           (rect("Width*0.3", "Height*0.3", "Width*0.7", "Height*0.7"), {"nofill": True}),
           (seg("0", "0", "Width*0.3", "Height*0.3") + seg("Width", "0", "Width*0.7", "Height*0.3") + seg("Width", "Height", "Width*0.7", "Height*0.7")
            + seg("0", "Height", "Width*0.3", "Height*0.7"), {"nofill": True})]
    outw, inw = [], []
    for c, i in (((0.06, 0.06), (0.24, 0.24)), ((0.94, 0.06), (0.76, 0.24)), ((0.94, 0.94), (0.76, 0.76)), ((0.06, 0.94), (0.24, 0.76))):
        outw += vee(c, i)
        inw += vee(i, c)
    out.append((outw, {"nofill": True, "noshow": f"NOT({OUT})", "comment": "Pfeile nach außen (Zuluft)"}))
    out.append((inw, {"nofill": True, "noshow": f"NOT({IN})", "comment": "Pfeile nach innen (Abluft)"}))
    return out


KW = T("Luftdurchlass, Deckenluftdurchlass, Diffusor, Zuluft, Abluft, Lüftung, HLK", "air terminal, ceiling diffuser, diffuser, supply, extract, HVAC",
       "difusor, rejilla, impulsión, extracción, climatización", "diffusore, bocchetta, mandata, ripresa, HVAC",
       "diffuseur, bouche, soufflage, reprise, CVC")

SYMBOLS.append(terminal(
    "supply_diffuser", "Supply diffuser",
    T("Zuluftdurchlass", "Supply diffuser", "Difusor de impulsión", "Diffusore di mandata", "Diffuseur de soufflage"),
    T("Deckenluftdurchlass für Zuluft in echter Größe: Größe, Luftart und Volumenstrom in den Shape-Daten.",
      "Ceiling diffuser for supply air in real size: size, kind of air and air flow in the shape data.",
      "Difusor de techo de impulsión a tamaño real: tamaño, tipo de aire y caudal en los datos de forma.",
      "Diffusore a soffitto di mandata in grandezza reale: dimensione, tipo di aria e portata nei dati della forma.",
      "Diffuseur plafonnier de soufflage en taille réelle : taille, type d'air et débit dans les données de forme."),
    KW, "Zuluftdurchlass (SH-206, Visio: Zulaufdiffusor): Quadrat 600 mm, inneres Quadrat, Diagonalen, Pfeile nach außen\n"
        "(Deutung nach DIN EN 12792); Volumenstrom darunter.", ((600, 24), (600, 24)), 2, ceiling_draw()))
SYMBOLS.append(terminal(
    "return_diffuser", "Return diffuser",
    T("Abluftdurchlass", "Return diffuser", "Difusor de retorno", "Diffusore di ripresa", "Diffuseur de reprise"),
    T("Deckenluftdurchlass für Abluft in echter Größe: Größe, Luftart und Volumenstrom in den Shape-Daten.",
      "Ceiling diffuser for extract air in real size: size, kind of air and air flow in the shape data.",
      "Difusor de techo de extracción a tamaño real: tamaño, tipo de aire y caudal en los datos de forma.",
      "Diffusore a soffitto di ripresa in grandezza reale: dimensione, tipo di aria e portata nei dati della forma.",
      "Diffuseur plafonnier de reprise en taille réelle : taille, type d'air et débit dans les données de forme."),
    KW, "Abluftdurchlass (SH-206, Visio: Rücklaufdiffusor): wie der Zuluftdurchlass, Luftart Abluft, Pfeile nach innen.",
    ((600, 24), (600, 24)), 3, ceiling_draw()))

slats = []
for k in range(1, 10):
    slats += seg(f"Width*{k / 10:.1f}", "Height*0.15", f"Width*{k / 10:.1f}", "Height*0.85")
SYMBOLS.append(terminal(
    "grille", "Grille",
    T("Gitter-Luftdurchlass", "Grille", "Rejilla", "Griglia", "Grille"),
    T("Gitter-Luftdurchlass in echter Größe mit seinen Lamellen; Größe, Luftart und Volumenstrom in den Shape-Daten.",
      "Grille in real size with its blades; size, kind of air and air flow in the shape data.",
      "Rejilla a tamaño real con sus lamas; tamaño, tipo de aire y caudal en los datos de forma.",
      "Griglia in grandezza reale con le alette; dimensione, tipo di aria e portata nei dati della forma.",
      "Grille en taille réelle avec ses lames ; taille, type d'air et débit dans les données de forme."),
    KW, "Gitter-Luftdurchlass (SH-206, Visio: Gitterdiffusor): Rechteck 625 x 225 mm mit neun Lamellen (Deutung).",
    ((625, 25), (225, 9)), 2, [(rect("0", "0", "Width", "Height"), {}), (slats, {"nofill": True})]))
SYMBOLS.append(terminal(
    "linear_diffuser", "Linear diffuser",
    T("Schlitzdurchlass", "Linear diffuser", "Difusor lineal", "Diffusore lineare", "Diffuseur linéaire"),
    T("Schlitzdurchlass in echter Größe mit zwei Schlitzen; Länge, Luftart und Volumenstrom in den Shape-Daten.",
      "Linear slot diffuser in real size with two slots; length, kind of air and air flow in the shape data.",
      "Difusor lineal de ranuras a tamaño real con dos ranuras; longitud, tipo de aire y caudal en los datos de forma.",
      "Diffusore lineare a feritoie in grandezza reale con due feritoie; lunghezza, tipo di aria e portata nei dati della forma.",
      "Diffuseur linéaire à fentes en taille réelle avec deux fentes ; longueur, type d'air et débit dans les données de forme."),
    KW, "Schlitzdurchlass (SH-206, Visio: Linearer Diffusor): Rechteck 1200 x 100 mm mit zwei Schlitzen längs.",
    ((1200, 48), (100, 4)), 2, [(rect("0", "0", "Width", "Height"), {}),
                                (seg("Width*0.03", "Height*0.35", "Width*0.97", "Height*0.35")
                                 + seg("Width*0.03", "Height*0.65", "Width*0.97", "Height*0.65"), {"nofill": True})], flow=300))

# the wall grille: an opening in a wall (JD31's mechanism), the blades across the wall
m = Master("wall_grille", "Wall grille",
           T("Wandgitter", "Wall grille", "Rejilla de pared", "Griglia a parete", "Grille murale"),
           T("Lüftungsgitter in der Wand: auf eine Wand gezogen rastet es ein wie eine Tür und nimmt die Wanddicke an.",
             "Ventilation grille in a wall: dragged onto a wall it snaps in like a door and takes the wall's thickness.",
             "Rejilla de ventilación en la pared: arrastrada sobre un muro encaja como una puerta y toma su espesor.",
             "Griglia di ventilazione nella parete: trascinata su un muro si inserisce come una porta e ne prende lo spessore.",
             "Grille de ventilation murale : glissée sur un mur, elle s'insère comme une porte et prend l'épaisseur du mur."),
           T("Wandgitter, Lüftungsgitter, Überströmgitter, Wanddurchlass, Lüftung", "wall grille, ventilation grille, transfer grille, HVAC",
             "rejilla de pared, rejilla de ventilación", "griglia a parete, griglia di ventilazione", "grille murale, grille de ventilation"),
           comment="Wandgitter (SH-206, Visio: Gitter seitl.): 1D quer über die Öffnung wie die Tür (JD31, User.JFD_Opening 3),\n"
                   "Height = Wanddicke; Laibung hell, die Lamellen quer zur Wand (Deutung).",
           scale="1:50", line_style="Connector", fill_style="Normal", text_style="Normal")
m.cells(BeginX=("120 mm", "6 in"), BeginY=("1200 mm", "48 in"), EndX=("620 mm", "26 in"), EndY=("1200 mm", "48 in"),
        Height=("240 mm", "6 in"), **LOOK)
m.cells(FillForegnd='THEMEGUARD(THEMEVAL("Light"))', FillBkgnd="FillForegnd")
m.raw(f'[User]\n# rastet in eine Wand ein wie eine Öffnung (diagram_core::plan)\nJFD_Opening: Value = 3\nmsvShapeCategories: Value = "{CAT}"\n')
m.geom(rect("0", "0", "Width", "Height"), comment="Laibung")
rows = []
for k in range(1, 8):
    rows += seg(f"Width*{k / 8:.3f}", "0", f"Width*{k / 8:.3f}", "Height")
m.geom(rows, nofill=True, comment="Lamellen")
SYMBOLS.append(m)

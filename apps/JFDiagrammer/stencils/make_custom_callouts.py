#!/usr/bin/env python3
# make_custom_callouts.py -- (JD31, SH-272) writes the three configurable callouts of stencils/callouts
# (custom_callout_1..3.master) and puts them into its stencil.txt after auto_dimension.  Only these
# three files are written; the other callouts are written by hand (JD10, JD13).  Run it after a
# change here and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_custom_callouts.py
#
# A configurable callout (Visio's "Benutzerdefinierte Beschriftung"): the look is chosen in the shape
# data and the context menu instead of in a dialog -- the frame (box, underline, none), the leader
# (straight, angled, curved) and its end (arrow, dot, none).  The three masters differ only in their
# defaults.  The tip is Controls.Association as in every callout (msvStructureType "Callout"); the
# leader starts at the middle of the side nearer to the tip (the end of the underline).

import os

from plans_common import Master, LANGS, q, moveto, lineto, arcto, ellipse, rect, seg

HERE = os.path.dirname(os.path.abspath(__file__))
GEN = "make_custom_callouts.py"


def L5(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


FRAME = L5("Rahmen;Unterstrich;Ohne", "Box;Underline;None", "Marco;Subrayado;Ninguno", "Riquadro;Sottolineatura;Nessuno",
           "Cadre;Soulignement;Aucun")
LEADER = L5("Gerade;Gewinkelt;Gebogen", "Straight;Angled;Curved", "Recta;Angulada;Curva", "Diritta;Angolata;Curva",
            "Droite;Coudée;Courbe")
END = L5("Pfeil;Punkt;Ohne", "Arrow;Dot;None", "Flecha;Punto;Ninguno", "Freccia;Punto;Nessuno", "Flèche;Point;Aucune")
CHOICES = [
    ("Frame", L5("Rahmen", "Frame", "Marco", "Cornice", "Cadre"), FRAME,
     L5("Wie der Text eingefasst ist", "How the text is framed", "Cómo se enmarca el texto", "Come è incorniciato il testo",
        "Comment le texte est encadré")),
    ("Leader", L5("Zeigerlinie", "Leader", "Línea guía", "Linea guida", "Ligne de repère"), LEADER,
     L5("Form der Linie zum Ziel", "Shape of the line to the target", "Forma de la línea hacia el destino",
        "Forma della linea verso la destinazione", "Forme de la ligne vers la cible")),
    ("LeaderEnd", L5("Linienende", "Leader end", "Extremo", "Estremità", "Extrémité"), END,
     L5("Was an der Spitze steht", "What sits at the tip", "Qué hay en la punta", "Cosa c'è sulla punta", "Ce qui se trouve à la pointe")),
]


def custom(k, defaults):
    names = L5(f"Benutzerdefinierte Beschriftung {k}", f"Custom callout {k}", f"Llamada personalizada {k}",
               f"Richiamo personalizzato {k}", f"Bulle personnalisée {k}")
    m = Master(f"custom_callout_{k}", f"Custom callout {k}", names,
               L5("Beschriftung, deren Rahmen, Zeigerlinie und Linienende Sie im Kontextmenü wählen. Ziehen Sie den gelben Punkt auf das Ziel.",
                  "Callout whose frame, leader and leader end you choose in the context menu. Drag the yellow handle onto the target.",
                  "Llamada cuyo marco, línea guía y extremo se eligen en el menú contextual. Arrastre el punto amarillo hasta el destino.",
                  "Richiamo di cui si scelgono cornice, linea guida ed estremità nel menu contestuale. Trascina il punto giallo sulla destinazione.",
                  "Bulle dont le cadre, la ligne de repère et l'extrémité se choisissent dans le menu contextuel. Faites glisser la poignée jaune sur la cible."),
               L5("Beschriftung, benutzerdefiniert, einstellbar, Zeiger, Hinweis, Benutzerdef. Beschriftung",
                  "callout, custom, configurable, pointer, note, annotation",
                  "llamada, personalizada, configurable, puntero, nota",
                  "richiamo, personalizzato, configurabile, puntatore, nota",
                  "bulle, personnalisée, configurable, pointeur, note"),
               comment=f"Benutzerdefinierte Beschriftung {k} (SH-272, JD31): Rahmen, Zeigerlinie und Linienende in den\n"
                       "Shape-Daten und im Kontextmenü (Untermenüs); die drei Master unterscheiden sich nur in den Vorgaben.",
               text=L5("Text", "Text", "Texto", "Testo", "Texte"))
    m.cells(Width=("40 mm", "1.5 in"), Height=("12 mm", "0.5 in"), FillPattern="IF(User.F=0,1,0)",
            QuickStyleFontMatrix="IF(User.F=0,100,1)", QuickStyleVariation="IF(User.F=0,0,2)")
    m.user([("msvStructureType", q("Callout")), ("msvShapeCategories", q("Callout")), ("msvSDCalloutNoHighlight", "FALSE"),
            ("F", "MAX(0,LOOKUP(Prop.Frame,Prop.Frame.Format))", None, "0 Rahmen, 1 Unterstrich, 2 ohne"),
            ("L", "MAX(0,LOOKUP(Prop.Leader,Prop.Leader.Format))", None, "0 gerade, 1 gewinkelt, 2 gebogen"),
            ("E", "MAX(0,LOOKUP(Prop.LeaderEnd,Prop.LeaderEnd.Format))", None, "0 Pfeil, 1 Punkt, 2 ohne"),
            ("Ax", "Controls.Association"), ("Ay", "Controls.Association.Y"),
            ("Out", "OR(User.Ax<0,User.Ax>Width,User.Ay<0,User.Ay>Height)"),
            ("Left", "User.Ax<Width*0.5"),
            ("Sx", "IF(User.Left,0,Width)", None, "wo die Linie beginnt: Mitte der näheren Seite, beim Unterstrich dessen Ende"),
            ("Sy", "IF(User.F=1,0,Height*0.5)"),
            ("K", "IF(User.Left,-1,1)*4 mm*ThePage!DrawingScale/ThePage!PageScale", "IF(User.Left,-1,1)*0.16 in*ThePage!DrawingScale/ThePage!PageScale",
             "das waagerechte Stück der gewinkelten Linie"),
            ("Bx", "IF(User.L=1,User.Sx+User.K,User.Sx)", None, "der Punkt vor der Spitze (Knick)"),
            ("By", "User.Sy"),
            ("D", "SQRT((User.Ax-User.Bx)^2+(User.Ay-User.By)^2)"),
            ("Ux", "IF(User.D>0,(User.Ax-User.Bx)/User.D,1)"), ("Uy", "IF(User.D>0,(User.Ay-User.By)/User.D,0)"),
            ("A", "2.5 mm*ThePage!DrawingScale/ThePage!PageScale", "0.1 in*ThePage!DrawingScale/ThePage!PageScale"),
            ("Aw", "0.8 mm*ThePage!DrawingScale/ThePage!PageScale", "0.03 in*ThePage!DrawingScale/ThePage!PageScale"),
            ("Dot", "0.8 mm*ThePage!DrawingScale/ThePage!PageScale", "0.03 in*ThePage!DrawingScale/ThePage!PageScale")])
    props, acts = [], []
    for (name, label, items, prompt), d in zip(CHOICES, defaults):
        props.append({"name": name, "label": label, "prompt": prompt, "type": 1, "format": items, "value": f"INDEX({d},Prop.{name}.Format)"})
        acts.append({"name": name, "menu": label, "action": "0"})
        for i in range(3):
            key = {"Frame": "F", "Leader": "L", "LeaderEnd": "E"}[name]
            acts.append({"name": f"{name}{i}", "action": f'SETF(GETREF(Prop.{name}),"INDEX({i},Prop.{name}.Format)")',
                         "checked": f"User.{key}={i}", "flyout": True, "menu": {l: items[l].split(";")[i] for l in LANGS}})
    m.props(props)
    m.actions(acts)
    m.paras([{"HorzAlign": "IF(User.F=1,IF(User.Left,0,2),1)"}])
    m.cell("VerticalAlign", "IF(User.F=1,2,1)")
    m.geom(rect("0", "0", "Width", "Height"), noshow="User.F<>0", comment="der Rahmen")
    m.geom(seg("0", "0", "Width", "0"), nofill=True, noshow="User.F<>1", comment="der Unterstrich")
    m.geom([moveto("User.Sx", "User.Sy"), lineto("User.Bx", "User.By"), lineto("User.Ax", "User.Ay")], nofill=True,
           noshow="OR(NOT(User.Out),User.L=2)", comment="gerade oder gewinkelte Zeigerlinie")
    m.geom([moveto("User.Sx", "User.Sy"), arcto("User.Ax", "User.Ay", "User.D*0.2*IF(User.Left,1,-1)")], nofill=True,
           noshow="OR(NOT(User.Out),User.L<>2)", comment="gebogene Zeigerlinie")
    tip = ("User.Ax", "User.Ay")
    m.geom([moveto("User.Ax-User.Ux*User.A-User.Uy*User.Aw", "User.Ay-User.Uy*User.A+User.Ux*User.Aw"), lineto(*tip),
            lineto("User.Ax-User.Ux*User.A+User.Uy*User.Aw", "User.Ay-User.Uy*User.A-User.Ux*User.Aw")], nofill=True,
           noshow="OR(NOT(User.Out),User.E<>0)", comment="Pfeil (offen, in der Linienfarbe)")
    m.geom([ellipse("User.Ax", "User.Ay", "User.Dot", "User.Dot")], noshow="OR(NOT(User.Out),User.E<>1)", comment="Punkt")
    m.controls([{"name": "Association", "x": ("-12 mm", "-0.5 in"), "y": ("-10 mm", "-0.4 in"), "xdyn": "User.Sx", "ydyn": "User.Sy",
                 "xcon": 2, "ycon": 2,
                 "tip": L5("Zeiger auf das Ziel ziehen", "Drag the pointer onto the target", "Arrastre el puntero hasta el destino",
                           "Trascina il puntatore sulla destinazione", "Faites glisser le pointeur sur la cible")}])
    return m


def main():
    d = os.path.join(HERE, "callouts")
    files = []
    for k, defaults in [(1, (0, 0, 0)), (2, (1, 1, 1)), (3, (2, 2, 2))]:
        m = custom(k, defaults)
        with open(os.path.join(d, m.file + ".master"), "w", encoding="utf-8", newline="\n") as fh:
            fh.write(m.render(GEN))
        files.append(m.file)
    p = os.path.join(d, "stencil.txt")
    with open(p, encoding="utf-8") as fh:
        s = fh.read()
    lines = s.split("\n")
    for i, line in enumerate(lines):
        if line.startswith("masters:"):
            names = [x.strip() for x in line[len("masters:"):].split(",") if x.strip() and x.strip() not in files]
            at = names.index("auto_dimension") + 1
            names[at:at] = files
            lines[i] = "masters: " + ", ".join(names)
    with open(p, "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(lines))


if __name__ == "__main__":
    main()

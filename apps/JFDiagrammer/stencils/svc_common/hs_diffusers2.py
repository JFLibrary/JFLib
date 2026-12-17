# hs_diffusers2.py -- (JD44) the masters of "Luftdurchlässe und Gitter" (stencils/hvac_diffusers, SH-206)
# for make_services.py, second part (drawing wave): the strip diffuser, the one air terminal of Visio's
# stencil the probe sheet did not have.  In real size on a master page of 1:50 as the first part
# (hs_diffusers.terminal: size, kind of air and air flow in the shape data).

from ducts import T, rect, seg
from hs_diffusers import terminal, KW

SYMBOLS = []

# the guide vanes of the strip: one every User.P (a real length, the range of eight scales it), slanting
# across the slot; those past the end lie on the right edge (drawn there anyway), so the strip may be as
# long as it likes (up to 50 vanes)
vanes = []
for k in range(1, 51):
    past = f"User.P*{k + 0.5:g}>Width*0.97"
    vanes += seg(f"IF({past},Width,User.P*{k})", f"IF({past},0,Height*0.25)",
                 f"IF({past},Width,User.P*{k + 0.5:g})", f"IF({past},Height,Height*0.75)")
SYMBOLS.append(terminal(
    "strip_diffuser", "Strip diffuser",
    T("Bandluftdurchlass", "Strip diffuser", "Difusor de banda", "Diffusore a nastro", "Diffuseur en bande"),
    T("Bandluftdurchlass (Lineardurchlass als durchgehendes Band) in echter Größe mit seinem Schlitz und den schrägen Leitlamellen; Länge, Breite, Luftart und Volumenstrom in den Shape-Daten.",
      "Strip diffuser (a linear diffuser as a continuous band) in real size with its slot and slanted guide vanes; length, width, kind of air and air flow in the shape data.",
      "Difusor de banda (difusor lineal continuo) a tamaño real con su ranura y lamas inclinadas; longitud, ancho, tipo de aire y caudal en los datos de forma.",
      "Diffusore a nastro (diffusore lineare continuo) in grandezza reale con la feritoia e le alette inclinate; lunghezza, larghezza, tipo di aria e portata nei dati della forma.",
      "Diffuseur en bande (diffuseur linéaire continu) en taille réelle avec sa fente et ses ailettes inclinées ; longueur, largeur, type d'air et débit dans les données de forme."),
    {l: KW[l] + {"de": ", Bandluftdurchlass, Banddiffusor, bandförmiger Diffusor, Lineardurchlass, Leitlamellen",
                 "en": ", strip diffuser, band diffuser, ribbon diffuser, linear diffuser, guide vanes",
                 "es": ", difusor de banda, difusor lineal, lamas", "it": ", diffusore a nastro, diffusore lineare, alette",
                 "fr": ", diffuseur en bande, diffuseur linéaire, ailettes"}[l] for l in KW},
    "Bandluftdurchlass (SH-206, Visio: Bandförmiger Diffusor): Rechteck 1500 x 150 mm, ein Schlitz über die ganze Länge\n"
    "(3 % Rand) mit schrägen Leitlamellen alle 75 mm (User.P, echtes Maß; Deutung): sie bleiben beim Strecken gleich dicht;\n"
    "Lamellen hinter dem Ende fallen auf die rechte Kante.  Volumenstrom darunter.",
    ((1500, 60), (150, 6)), 2,
    [(rect("0", "0", "Width", "Height"), {}),
     (rect("Width*0.03", "Height*0.2", "Width*0.97", "Height*0.8"), {"nofill": True, "comment": "der Schlitz"}),
     (vanes, {"nofill": True, "comment": "Leitlamellen"})],
    flow=300,
    user="# Abstand der Leitlamellen (echtes Maß)\nP: Value = 75 mm\n   Value.us = 3 in\n",
))

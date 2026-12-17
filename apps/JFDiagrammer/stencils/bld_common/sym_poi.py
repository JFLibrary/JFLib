# sym_poi.py -- (JD45) SH-189 Interessante Punkte, first part (the probe sheet): map pins with own pictograms.
#
# A pin is a square tile (10 mm on paper) on a short pointer whose tip is the location (LocPin at the tip):
# the tile in the variant colour of the design, the pictogram in the design's light colour as the part
# Pictogram (90 % of the tile).  Pins of safety equipment take the safety colours of ISO 3864-1 (green for
# first aid and escape, red for fire equipment; fixed, the colour is the meaning).  The pictograms are the
# own ones of JD31 (make_signs.py, SH-274) and JD34 (make_escape_plan.py, SH-E08) -- the user's decision: own
# pictograms, no tracing of ISO 7001/7010 -- taken from those masters; new motives are drawn here in the
# same style (plain, angular, every surface beside the others with a gap, holes for small inner forms).

import make_escape_plan as EP
import make_signs as SG
from common import (kw, more, Master, q, n, PL, P, R, C, E, F, path, box, mirrored, rotated, W, H, part_cells, pieces_text, LIGHT, WHITE,
                    GREEN, RED, BLACK, LANGS)

POI_KW = kw("Interessanter Punkt, Pin, Kartenmarke, Lageplan, Wegweiser", "point of interest, POI, pin, map marker, site plan",
            "punto de interés, pin, marcador, plano", "punto di interesse, pin, segnaposto, mappa", "point d'intérêt, épingle, repère, plan")

TILE = 10.0       # mm on paper
POINTER = 3.0     # mm on paper
TY = POINTER / (TILE + POINTER)   # the tile's bottom as a fraction of the height

VARIANT = "THEMEGUARD(THEMEVAL(QuickStyleFillColor))"


def pin(file, name_u, names, what, keywords, comment, picto, colour=None):
    """a pin: `picto` the part text after its [Shape] head lines (geometry sections), `colour` a fixed safety
    colour or None (the variant colour)"""
    prompts = {l: f"{names[l]}: {what[l]}; die Spitze zeigt den Ort." if l == "de" else f"{names[l]}: {what[l]}." for l in LANGS}
    prompts.update({"en": f"{names['en']}: {what['en']}; the tip marks the place.", "es": f"{names['es']}: {what['es']}; la punta marca el lugar.",
                    "it": f"{names['it']}: {what['it']}; la punta indica il luogo.", "fr": f"{names['fr']} : {what['fr']} ; la pointe marque le lieu."})
    m = Master(file, name_u, names, prompts, more(keywords, POI_KW), comment=comment)
    fill = colour or VARIANT
    m.cells(Width=PL(TILE), Height=PL(TILE + POINTER), LocPinX="Width*0.5", LocPinY="0 mm", LinePattern="0", FillPattern="1",
            FillForegnd=fill, FillBkgnd="FillForegnd", ShdwPattern="0", SelectMode="0", DisplayMode="1",
            TxtPinX="Width*0.5", TxtPinY="-0.5 mm", TxtWidth=PL(24), TxtHeight=PL(4), TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight",
            VerticalAlign="0")
    if colour is None:
        m.cells(QuickStyleFillColor="100", QuickStyleLineColor="100")
    m.user([("msvShapeCategories", q("PointOfInterest"))])
    m.chars([{"Size": "6 pt"}])
    m.connections([("Width*0.5", "0")])
    m.geom(P([(0.0, TY), (0.38, TY), (0.5, 0.0), (0.62, TY), (1.0, TY), (1.0, 1.0), (0.0, 1.0)]), noline=True,
           comment="Kachel mit Spitze (die Spitze ist der Ort)")
    cy = (TY + 1.0) * 0.5
    t = {"PinX": "GUARD(Sheet.1!Width*0.5)", "PinY": f"GUARD(Sheet.1!Height*{n(cy)})", "Width": "GUARD(Sheet.1!Width*0.9)",
         "Height": f"GUARD(Sheet.1!Height*{n((1 - TY) * 0.9)})", "LocPinX": "GUARD(Width*0.5)", "LocPinY": "GUARD(Height*0.5)"}
    for k, (pname, body, pcol) in enumerate(picto):
        tt = dict(t)
        if isinstance(body, tuple):          # (sections, x offset of the part's middle as a fraction of the tile, scale)
            body, dx, sc = body
            tt["PinX"] = f"GUARD(Sheet.1!Width*{n(0.5 + dx)})"
            tt["Width"] = f"GUARD(Sheet.1!Width*{n(0.9 * sc)})"
            tt["Height"] = f"GUARD(Sheet.1!Height*{n((1 - TY) * 0.9 * sc)})"
        m.part(pname, part_cells(fill=pcol or (WHITE if colour else LIGHT), transform=tt) + body)
    return m


def sections_of(master):
    """the geometry of a pictogram master's first part (make_signs / make_escape_plan): the part text after its
    [Shape] head (FillForegnd, FillPattern, LinePattern)"""
    p = master.parts[0]
    lines = p.split("\n")
    # "[Part Name]", "", "[Shape]", "FillForegnd = ..", "FillPattern = 1", "LinePattern = 0", then the sections
    k = lines.index("LinePattern = 0")
    return "\n".join(lines[k + 1:]).rstrip("\n") + "\n"


def from_master(src):
    return [("Pictogram", sections_of(src), None)]


def you_are_here():
    ring = [(C(0.5, 0.5, 0.36) + C(0.5, 0.5, 0.24), "Ring"), (C(0.5, 0.5, 0.13), "Punkt")]
    return pin("poi_you_are_here", "You are here", kw("Standort", "You are here", "Usted está aquí", "Voi siete qui", "Vous êtes ici"),
               kw("Standort des Betrachters", "the viewer's location", "la ubicación del observador", "la posizione di chi guarda",
                  "la position de l'observateur"),
               kw("Standort, Sie sind hier, Position", "you are here, location, position", "usted está aquí, ubicación",
                  "voi siete qui, posizione", "vous êtes ici, position"),
               "Standort (SH-189): Kachel in der Variantenfarbe, darin ein heller Ring mit Punkt (eigenes Zeichen).",
               [("Pictogram", pieces_text(ring), None)])


def toilets():
    men = pieces_text(SG.person("men"))
    women = pieces_text(SG.person("women"))
    return pin("poi_toilets", "Toilets", kw("Toiletten", "Toilets", "Aseos", "Bagni", "Toilettes"),
               kw("Toiletten für Damen und Herren", "toilets for women and men", "aseos de señoras y caballeros", "bagni donne e uomini",
                  "toilettes dames et hommes"),
               kw("Toiletten, WC, Damen, Herren, Sanitär", "toilets, WC, restrooms, ladies, gentlemen", "aseos, servicios, WC", "bagni, toilette, WC",
                  "toilettes, WC, sanitaires"),
               "Toiletten (SH-189): Herr und Dame aus den Piktogrammen von SH-274 (make_signs.person) nebeneinander.",
               [("Men", (men, -0.2, 1.0), None), ("Women", (women, 0.2, 1.0), None)])


def from_signs(file, name_u, fn, comment, colour=None, src_mod=SG):
    src = getattr(src_mod, fn)()
    return pin(file, name_u, src.names, {l: _what(src, l) for l in LANGS}, src.keywords or src.names, comment, from_master(src), colour)


def _what(src, l):
    """the prompt of the source pictogram, shortened to what it shows"""
    t = src.prompts[l]
    for sep in (": ", " : "):
        if sep in t:
            t = t.split(sep, 1)[1]
            break
    return t.split(";")[0].split(" auf ")[0].split(" on a ")[0].rstrip(".")


SYMBOLS = [
    you_are_here(),
    toilets(),
    from_signs("poi_men", "Toilets, men", "men", "Toiletten, Herren (SH-189): Piktogramm „Herren“ aus SH-274 auf der Pin-Kachel."),
    from_signs("poi_women", "Toilets, women", "women", "Toiletten, Damen (SH-189): Piktogramm „Frauen“ aus SH-274 auf der Pin-Kachel."),
    from_signs("poi_accessible", "Accessible", "accessible", "Barrierefrei (SH-189): Piktogramm aus SH-274 auf der Pin-Kachel."),
    from_signs("poi_escape_route", "Escape route", "emergency_exit", "Fluchtweg (SH-189): Piktogramm „Notausgang“ aus SH-E08, Kachel grün\n"
               "nach ISO 3864-1.", GREEN, EP),
    from_signs("poi_first_aid", "First aid", "first_aid", "Erste Hilfe (SH-189): Piktogramm aus SH-E08, Kachel grün nach ISO 3864-1.", GREEN, EP),
    from_signs("poi_fire_extinguisher", "Fire extinguisher", "fire_extinguisher", "Feuerlöscher (SH-189): Piktogramm aus SH-E08, Kachel rot nach\n"
               "ISO 3864-1.", RED, EP),
    from_signs("poi_information", "Information", "information", "Information (SH-189): Piktogramm aus SH-274 auf der Pin-Kachel."),
    from_signs("poi_restaurant", "Restaurant", "restaurant", "Restaurant (SH-189): Piktogramm aus SH-274 auf der Pin-Kachel."),
    from_signs("poi_coffee", "Coffee", "coffee", "Kaffee (SH-189): Piktogramm aus SH-274 auf der Pin-Kachel."),
    from_signs("poi_parking", "Parking", "parking", "Parken (SH-189): Piktogramm aus SH-274 auf der Pin-Kachel."),
    from_signs("poi_telephone", "Telephone", "telephone", "Telefon (SH-189): Piktogramm aus SH-274 auf der Pin-Kachel."),
    from_signs("poi_post", "Post", "post", "Post (SH-189): Piktogramm aus SH-274 auf der Pin-Kachel."),
]

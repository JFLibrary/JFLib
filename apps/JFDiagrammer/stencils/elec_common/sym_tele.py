# sym_tele.py -- (JD35) the symbols of "Vermittlung und Peripherie" (stencils/elec_telecom, SH-071) for
# make_electrical.py, first part (probe sheet): the filter after IEC 60617-10 in its DIN EN form (F14),
# drawn anew.  Coordinates in mm inside the box (x right, y up); boxes multiples of 10 mm, terminals on
# the 5 mm grid.

from make_electrical import T, Sym, Choice, line, rect, path

SYMBOLS = []
CAT = "Electrical;Telecom"


def add(s):
    s.categories = CAT
    SYMBOLS.append(s)
    return s


def tilde(cx, cy, half=2.2, h=1.1, show=None):
    """the sign of alternating current (two arcs) centred on (cx, cy)"""
    return path([("M", cx - half, cy), ("A", cx, cy, cx - half / 2, cy + h), ("A", cx + half, cy, cx + half / 2, cy - h)], show=show)


def cross(cx, cy, show=None):
    """the stroke that bars a frequency band (the band is not passed)"""
    return line((cx - 0.9, cy - 1.4), (cx + 0.9, cy + 1.4), show=show)


FILTERS = [T("Allgemein", "General", "General", "Generale", "Général"),
           T("Tiefpass", "Low-pass", "Paso bajo", "Passa-basso", "Passe-bas"),
           T("Hochpass", "High-pass", "Paso alto", "Passa-alto", "Passe-haut"),
           T("Bandpass", "Band-pass", "Paso banda", "Passa-banda", "Passe-bande"),
           T("Bandsperre", "Band-stop", "Banda eliminada", "Elimina-banda", "Coupe-bande")]
add(Sym(
    "Filter", "filter", 20, 10,
    T("Filter", "Filter", "Filtro", "Filtro", "Filtre"),
    T("Filter nach IEC 60617-10: ein Kasten mit drei Wechselstromzeichen für die Frequenzbänder; gesperrte Bänder durchgestrichen.",
      "Filter to IEC 60617-10: a box with three AC signs for the frequency bands; bands that are stopped struck through.",
      "Filtro según IEC 60617-10: un rectángulo con tres signos de alterna para las bandas de frecuencia; las bandas suprimidas tachadas.",
      "Filtro secondo IEC 60617-10: un rettangolo con tre segni di alternata per le bande di frequenza; le bande soppresse barrate.",
      "Filtre selon la CEI 60617-10 : un rectangle avec trois signes alternatifs pour les bandes de fréquence ; les bandes arrêtées barrées."),
    T("Filter, Tiefpass, Hochpass, Bandpass, Bandsperre, Frequenz, IEC 60617-10",
      "filter, low-pass, high-pass, band-pass, band-stop, frequency, IEC 60617-10",
      "filtro, paso bajo, paso alto, paso banda, banda eliminada, frecuencia, IEC 60617-10",
      "filtro, passa-basso, passa-alto, passa-banda, elimina-banda, frequenza, IEC 60617-10",
      "filtre, passe-bas, passe-haut, passe-bande, coupe-bande, fréquence, CEI 60617-10"),
    [(0, 5, "L"), (20, 5, "R")],
    [rect(5, 0.5, 15, 9.5), line((0, 5), (5, 5)), line((15, 5), (20, 5)),
     tilde(10, 7.6), tilde(10, 5), tilde(10, 2.4),
     # the high band at the top: a low-pass bars it, a high-pass the low band, a band-pass both, a band-stop the middle
     cross(10, 7.6, show="OR(User.Type=1,User.Type=3)"), cross(10, 2.4, show="OR(User.Type=2,User.Type=3)"),
     cross(10, 5, show="User.Type=4")],
    choices=[Choice("Type", T("Art", "Kind", "Tipo", "Tipo", "Type"),
                    T("Allgemein, Tiefpass, Hochpass, Bandpass oder Bandsperre", "General, low-pass, high-pass, band-pass or band-stop",
                      "General, paso bajo, paso alto, paso banda o banda eliminada", "Generale, passa-basso, passa-alto, passa-banda o elimina-banda",
                      "Général, passe-bas, passe-haut, passe-bande ou coupe-bande"),
                    FILTERS)],
    comment="Filter (IEC 60617-10): Rechteck 10 x 9 mm mit drei Wechselstromzeichen (oben hohe, unten tiefe\n"
            "Frequenzen); Art im Kontextmenü: Tiefpass streicht das obere, Hochpass das untere, Bandpass beide\n"
            "äußeren, Bandsperre das mittlere durch.",
))

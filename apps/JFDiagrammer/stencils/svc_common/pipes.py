# pipes.py -- (JD44) the pipe of the building's water, heating and drainage lines for make_services.py
# (piping_pipes1, sanitary plans): JD38's pipe (a dynamic connector that valves split, its ends glued to
# the connections, the flow arrow a line end) with the medium as shape data and context menu.  The
# medium gives the line its colour, its pattern and its code before the nominal size (PWC DN 20):
# drinking water after DIN EN 806-1 / DIN 1988 (PWC cold, PWH warm, PWH-C circulation), heating flow
# and return, drainage after DIN EN 12056 / DIN 1986-100 (waste water solid, rain water dashed),
# gas.  The colours are the usual ones of building services drawings (a fixed colour is the meaning
# here); without a medium the pipe takes the design's line.  The label (code and size) can be switched
# off (ShowLabel, HideText) where labels would crowd a dense plan.  Not a generator itself.

import make_pid as P
from make_pid import T, Sym, Choice, Data, cells5
from sym_pipes import FLOW

MEDIUM = Choice(
    "Medium", T("Medium", "Medium", "Fluido", "Fluido", "Fluide"),
    T("Was die Leitung führt: Farbe, Linienart und Kürzel", "What the line carries: colour, line type and code",
      "Lo que lleva la línea: color, tipo de línea y código", "Cosa trasporta la linea: colore, tipo di linea e codice",
      "Ce que la ligne transporte : couleur, type de ligne et code"),
    [T("Keines", "None", "Ninguno", "Nessuno", "Aucun"),
     T("Trinkwasser kalt", "Cold drinking water", "Agua fría de consumo", "Acqua fredda potabile", "Eau froide sanitaire"),
     T("Trinkwasser warm", "Hot drinking water", "Agua caliente sanitaria", "Acqua calda sanitaria", "Eau chaude sanitaire"),
     T("Zirkulation", "Circulation", "Recirculación", "Ricircolo", "Bouclage"),
     T("Heizung Vorlauf", "Heating flow", "Calefacción ida", "Riscaldamento mandata", "Chauffage départ"),
     T("Heizung Rücklauf", "Heating return", "Calefacción retorno", "Riscaldamento ritorno", "Chauffage retour"),
     T("Schmutzwasser", "Waste water", "Aguas residuales", "Acque reflue", "Eaux usées"),
     T("Regenwasser", "Rain water", "Aguas pluviales", "Acque piovane", "Eaux pluviales"),
     T("Gas", "Gas", "Gas", "Gas", "Gaz")],
    0,
)
CODES = T(";PWC;PWH;PWH-C;HVL;HRL;SW;RW;G", ";PWC;PWH;PWH-C;HF;HR;WW;RW;G", ";PWC;PWH;PWH-C;IC;RC;AR;AP;G",
          ";PWC;PWH;PWH-C;MR;RR;AR;AP;G", ";PWC;PWH;PWH-C;DC;RC;EU;EP;G")
COLORS = ["RGB(46,139,87)", "RGB(200,16,46)", "RGB(142,68,173)", "RGB(200,16,46)", "RGB(31,95,191)", "RGB(122,82,48)", "RGB(31,95,191)",
          "RGB(204,153,0)"]
# 1 solid, 2 dashed, 4 dash-dot
PATTERNS = [1, 1, 4, 1, 2, 1, 2, 1]


def _nested(values, default):
    f = default
    for k in range(len(values), 0, -1):
        f = f"IF(User.Medium={k},{values[k - 1]},{f})"
    return f


LINESIZE = Data("LineSize", T("Nennweite", "Nominal size", "Diámetro nominal", "Diametro nominale", "Diamètre nominal"),
                T("Nennweite der Leitung, z. B. DN 20", "The line's nominal size, e.g. DN 20", "Diámetro nominal, p. ej. DN 20",
                  "Diametro nominale, ad es. DN 20", "Diamètre nominal, p. ex. DN 20"), '""')


SHOW_L = T("Beschriftung anzeigen", "Show label", "Mostrar etiqueta", "Mostra etichetta", "Afficher l'étiquette")
SHOW_P = T("Kürzel des Mediums und Nennweite als Text an der Leitung", "The medium's code and the nominal size as text on the line",
           "Código del fluido y diámetro nominal como texto en la línea", "Codice del fluido e diametro nominale come testo sulla linea",
           "Code du fluide et diamètre nominal en texte sur la ligne")
SHOW = Data("ShowLabel", SHOW_L, SHOW_P, "TRUE", typ=3)


class LabelledPipe:
    """the pipe as make_pid writes it (write_pipe), with the context menu row ShowLabel (a yes/no with a
    tick, as ducts.toggle_rows) that write_pipe has no place for: make_services writes what render()
    returns (a master that is not a make_pid.Sym)"""

    def __init__(self, sym):
        self.sym = sym
        self.file = sym.file
        self.name_u = sym.nameu
        self.kind = sym.kind

    def render(self, _tag):
        got = []
        keep = P._write
        P._write = lambda _folder, _file, text: got.append(text)
        try:
            P.write_pipe("", self.sym)
        finally:
            P._write = keep
        row = ("ShowLabel:  Action = SETF(GETREF(Prop.ShowLabel),NOT(Prop.ShowLabel))\n"
               "        Checked = User.ShowLabel=1\n" + cells5("Menu", SHOW_L))
        text = got[0]
        assert "\n[Actions]\n" in text
        return text.replace("\n[Actions]\n", "\n[Actions]\n" + row, 1)


def pipe(nameu, file, names, desc, keywords, comment, medium=0, categories="Building;Pipe"):
    ch = MEDIUM if medium == 0 else Choice(MEDIUM.name, MEDIUM.label, MEDIUM.prompt, MEDIUM.options, medium)
    codes = "".join(f'        Value.{l} = "{CODES[l]}"\n' if i else f'Codes:  Value.{l} = "{CODES[l]}"\n' for i, l in enumerate(("de", "en", "es", "it", "fr")))
    return LabelledPipe(Sym(
        nameu, file, 0, 0, names, desc, keywords, [], [], kind="pipe", choices=[ch, FLOW], data=[LINESIZE, SHOW], categories=categories,
        extra_user=[codes.rstrip("\n"), "ShowLabel:  Value = IF(Prop.ShowLabel,1,0)"],
        extra_shape=["# die Farbe und Linienart des Mediums (feste Farben = Bedeutung), sonst die des Designs",
                     "LineColor = THEMEGUARD(" + _nested(COLORS, 'THEMEVAL("LineColor")') + ")",
                     "LinePattern = " + _nested([str(p) for p in PATTERNS], "1"),
                     "BeginArrow = IF(User.Flow=2,4,0)", "EndArrow = IF(User.Flow=1,4,0)", "BeginArrowSize = 2", "EndArrowSize = 2",
                     "# die Beschriftung abschaltbar (Shape-Daten und Kontextmenü: ShowLabel)",
                     "HideText = User.ShowLabel=0"],
        fields=({l: "{fld 0}" for l in ("de", "en", "es", "it", "fr")},
                ['Value = TRIM(IF(User.Medium=0,"",INDEX(User.Medium,User.Codes))&" "&Prop.LineSize); Type = 0; Format = "@"']),
        comment=comment.rstrip() + "\nBeschriftung anzeigen (ShowLabel, Ja/Nein, Kontextmenü mit Haken): blendet den Text per HideText aus."))

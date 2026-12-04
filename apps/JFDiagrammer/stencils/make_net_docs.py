#!/usr/bin/env python3
# make_net_docs.py -- (JD34) writes the stencil stencils/net_docs (SH-E13 Netzwerk-Dokumentation im
# JFNetworker-Stil).  Deterministic; run it after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_net_docs.py
#
# Own drawings in the style of the shared symbol set (symbols/README.md: the roles ink, body, shade,
# port, ok and the category tints are fixed colours there, so the devices here take them too).  The
# model:
#
# - Port strips (patch panel, fibre panel, switch): a group.  The master shape draws the face, the part
#   Ears the 19-inch ears; per port a part P<k> (the jack, the port number as a field over it and the
#   port's shape data) and a part L<k> (the label: a field showing the port's Prop.Target, turned 90°,
#   and a small bar in the colour of the port's status).  The labels lie above or below the face
#   (Prop.Labels): a panel shows them above and a switch below by default, so the patch cables between
#   a panel and the switch under it cross no text.  Prop.Ports hides the ports over the count
#   (NoShow, HideText) and narrows the face; ports come in groups of six with a gap, at the same pitch
#   in panel and switch, so a switch under a panel lines its ports up with the panel's.  The jack is an
#   RJ45 jack, an SFP cage or (fibre panel) an LC duplex coupler (strip_master(jack=...)).
# - List values are text in the language they were entered in (Visio does not translate them; a start
#   drawing writes "Belegt" also into an English drawing): the indices that drive the drawing (status,
#   label side, cable kind) look the value up in the list of the current language and in the lists of
#   all five languages (any_index), so the status bar shows in every language.
# - A single port (Port) to set on any device symbol: jack, status bar, PoE bolt, name and destination
#   under it; the data outlet (two jacks A and B) and the PoE tag in paper size for floor plans
#   (constants scale with the page by the rule of eight, everything else is a fraction of the box).
# - The parts' shape data cannot carry language-suffixed cells (stencils/README.md, "Gruppen aus
#   Teilen"): their labels, prompts and list entries are formulas on User cells of the master shape,
#   which carry the five languages (User.L..., User.P..., User.F...).  On dropping, the app gives the
#   master shape the current language and the parts' labels follow.
# - One connection point per port on the group, at the jack, pointing into the face from the side
#   away from the labels: cables glue to a port.
# - Cables are dynamic connectors whose kind (Prop.Kind, list and context menu) sets colour, pattern
#   and weight as JFNetworker draws its cables (src/workspace/canvas/paint.rs, cable_style): fixed
#   colours, because the colour says the kind (a justified exception like the safety colours).
# - VLAN, subnet and network zone areas are containers (JD10) with a heading band (part Heading) in the
#   variant colour Prop.Color and a light tint of it inside; the band shows the shape data (VLAN: ID,
#   name and subnet; subnet, dashed: network/prefix, name and gateway; zone: kind and name).
# - The PoE injector is a symbol of the shared set (symbols/network/poe_injector.svg) with JD13's
#   net_common/symbol.inc and asset.inc, like the devices of net_symbols.
# - The WLAN coverage is drawn in real size (master page 1:50): three translucent discs (strong,
#   good, weak signal) of the radius Prop.Radius around a small access-point mark in paper size.

import plans_common
from plans_common import Master, write_stencil, LANGS, q, n, moveto, lineto, ellipse, rect, poly, W, H

plans_common.TAG = "JD34"
GEN = "make_net_docs.py"
FOLDER = "net_docs"

# the roles of the shared symbol set (symbols/README.md)
INK, BODY, SHADE, PORT, OK = "#2E343B", "#F7F8FA", "#DCDFE3", "#4F555D", "#3C9A5F"
NET, AMBER, ALERT, RADIO = "#4F7396", "#A0703C", "#A65A4A", "#3E8A86"


def kw(de, en, es, it, fr):
    return {"de": de, "en": en, "es": es, "it": it, "fr": fr}


def rgb(h):
    """a colour #RRGGBB as RGB() for formulas"""
    return f"RGB({int(h[1:3], 16)},{int(h[3:5], 16)},{int(h[5:7], 16)})"


def L(mm_, us=None):
    """a length: (metric, US) with US = mm / 25 inches unless given"""
    if us is None:
        us = mm_ / 25.0
    return (f"{n(mm_)} mm", f"{n(us)} in")


def lines(name, v):
    """`name = v` (and `name.us = ...` for a tuple)"""
    if isinstance(v, tuple):
        return f"{name} = {v[0]}\n{name}.us = {v[1]}\n"
    return f"{name} = {v}\n"


def five_user(name, texts, comment=None):
    """a [User] row with a text in five languages"""
    pad = " " * (len(name) + 2)
    s = f"# {comment}\n" if comment else ""
    s += f"{name}: Value.de = {q(texts['de'])}\n"
    for l in LANGS[1:]:
        s += f"{pad}Value.{l} = {q(texts[l])}\n"
    return s


def prop5(name, typ, label, prompt, value=None, fmt=None, extra=""):
    """a [Property] row of the master shape: label, prompt (and a list's format) in five languages"""
    pad = " " * (len(name) + 2)
    s = f"{name}: Type = {typ}\n"
    for l in LANGS:
        s += f"{pad}Label.{l} = {q(label[l])}\n"
    for l in LANGS:
        s += f"{pad}Prompt.{l} = {q(prompt[l])}\n"
    if fmt is not None:
        if isinstance(fmt, dict):
            for l in LANGS:
                s += f"{pad}Format.{l} = {q(fmt[l])}\n"
        else:
            s += f"{pad}Format = {fmt}\n"
    if value is not None:
        if isinstance(value, dict):
            for l in LANGS:
                s += f"{pad}Value.{l} = {q(value[l])}\n"
        elif isinstance(value, tuple):
            s += f"{pad}Value = {value[0]}\n{pad}Value.us = {value[1]}\n"
        else:
            s += f"{pad}Value = {value}\n"
    s += extra
    return s


# ------------------------------------------------------------------------------- port strips

PITCH, EAR, GAP, FACE, ZONE = 10.0, 9.0, 3.0, 18.0, 30.0
MAXP = 24
SFP_GAP = 6.0

PORT_LABELS = {
    "Target": (kw("Ziel", "Destination", "Destino", "Destinazione", "Destination"),
               kw("Wohin der Port führt: Dose, Gerät oder Port am anderen Ende",
                  "Where the port leads: outlet, device or the port at the other end",
                  "Adónde lleva el puerto: toma, dispositivo o puerto del otro extremo",
                  "Dove porta la porta: presa, dispositivo o porta all'altro capo",
                  "Où mène le port : prise, appareil ou port à l'autre bout")),
    "Room": (kw("Raum", "Room", "Sala", "Stanza", "Salle"),
             kw("Raum der Dose", "Room of the outlet", "Sala de la toma", "Stanza della presa", "Salle de la prise")),
    "Cable": (kw("Kabel", "Cable", "Cable", "Cavo", "Câble"),
              kw("Nummer des Verlegekabels", "Number of the installation cable", "Número del cable de instalación",
                 "Numero del cavo di installazione", "Numéro du câble d'installation")),
    "VLAN": (kw("VLAN", "VLAN", "VLAN", "VLAN", "VLAN"),
             kw("VLAN des Ports (ungetaggt) oder die getaggten VLANs", "VLAN of the port (untagged) or the tagged VLANs",
                "VLAN del puerto (sin etiquetar) o las VLAN etiquetadas", "VLAN della porta (senza tag) o le VLAN con tag",
                "VLAN du port (non étiqueté) ou les VLAN étiquetés")),
    "PoE": (kw("PoE", "PoE", "PoE", "PoE", "PoE"),
            kw("Stromversorgung über das Netzwerkkabel", "Power over the network cable", "Alimentación por el cable de red",
               "Alimentazione tramite il cavo di rete", "Alimentation par le câble réseau")),
    "Status": (kw("Status", "Status", "Estado", "Stato", "État"),
               kw("Frei, belegt, reserviert oder defekt", "Free, in use, reserved or faulty", "Libre, ocupado, reservado o averiado",
                  "Libera, occupata, riservata o guasta", "Libre, occupé, réservé ou défectueux")),
    "Fibre": (kw("Faser", "Fibre", "Fibra", "Fibra", "Fibre"),
              kw("Fasernummern des Duplex-Ports im Verlegekabel, z. B. 1/2", "Fibre numbers of the duplex port in the installation cable, e.g. 1/2",
                 "Números de fibra del puerto dúplex en el cable de instalación, p. ej. 1/2",
                 "Numeri delle fibre della porta duplex nel cavo di installazione, ad es. 1/2",
                 "Numéros des fibres du port duplex dans le câble d'installation, p. ex. 1/2")),
    "Name": (kw("Name", "Name", "Nombre", "Nome", "Nom"),
             kw("Bezeichnung des Ports am Gerät, z. B. Gi1/0/1", "Name of the port on the device, e.g. Gi1/0/1",
                "Nombre del puerto en el dispositivo, p. ej. Gi1/0/1", "Nome della porta sul dispositivo, ad es. Gi1/0/1",
                "Nom du port sur l'appareil, p. ex. Gi1/0/1")),
}
STATUS = kw("Frei;Belegt;Reserviert;Defekt", "Free;In use;Reserved;Faulty", "Libre;Ocupado;Reservado;Averiado",
            "Libera;Occupata;Riservata;Guasta", "Libre;Occupé;Réservé;Défectueux")
POE = kw("–;PoE (15 W);PoE+ (30 W);PoE++ (60 W);PoE++ (90 W)", "–;PoE (15 W);PoE+ (30 W);PoE++ (60 W);PoE++ (90 W)",
         "–;PoE (15 W);PoE+ (30 W);PoE++ (60 W);PoE++ (90 W)", "–;PoE (15 W);PoE+ (30 W);PoE++ (60 W);PoE++ (90 W)",
         "–;PoE (15 W);PoE+ (30 W);PoE++ (60 W);PoE++ (90 W)")
SIDE = kw("Oben;Unten", "Above;Below", "Arriba;Abajo", "Sopra;Sotto", "Au-dessus;En dessous")


def any_index(value, fmt, lists):
    """the index of a list value: in the list of the current language (fmt, the row's Format), else in
    the lists of all five languages (a value entered in another language); -1 if none has it"""
    terms = [f"LOOKUP({value},{fmt})"]
    for l in LANGS:
        t = f"LOOKUP({value},{q(lists[l])})"
        if t not in terms:
            terms.append(t)
    return f"MAX({','.join(terms)})"


def port_x(k):
    """the middle of port k (1-based) from the left edge, mm"""
    return EAR + (k - 0.5) * PITCH + ((k - 1) // 6) * GAP


def xk(k):
    return L(port_x(k))


def strip_users(ports, sfp, poe, rows=None):
    """the master shape's [User]: count, label side, the parts' texts (rows: the ports' shape data rows,
    by default port_rows(poe))"""
    s = "[User]\n"
    s += f"# die Zahl der sichtbaren Ports (Prop.Ports, 1 bis {MAXP})\n"
    s += f"N: Value = MAX(1,MIN({MAXP},ROUND(Prop.Ports,0)))\n"
    s += "# 1: Beschriftungen über der Front (Prop.Labels, in jeder der fünf Sprachen), sonst darunter\n"
    s += f"Up: Value = IF({any_index('Prop.Labels', 'Prop.Labels.Format', SIDE)}=0,1,0)\n"
    s += "# Unterkante der Front und der Beschriftungszone\n"
    s += f"F0: Value = IF(User.Up,0 mm,{n(ZONE)} mm)\n       Value.us = IF(User.Up,0 in,{n(ZONE / 25)} in)\n"
    s += f"L0: Value = IF(User.Up,{n(FACE)} mm,0 mm)\n       Value.us = IF(User.Up,{n(FACE / 25)} in,0 in)\n"
    if poe:
        s += "# die Leistung aller PoE-Ports (W)\n"
        terms = [f"Sheet.{part_sheet(k)}!User.W" for k in range(1, ports + 1)]
        s += f"PoEUsed: Value = {'+'.join(terms)}\n"
    for row in (rows or port_rows(poe)):
        s += five_user(f"L{row}", PORT_LABELS[row][0], "Bezeichnung der Shape-Daten der Ports" if row == "Target" else None)
        s += five_user(f"P{row}", PORT_LABELS[row][1])
    s += five_user("FStatus", STATUS, "Listen der Ports")
    if poe:
        s += five_user("FPoE", POE)
    return s


def port_rows(poe):
    return ["Target", "VLAN", "PoE", "Status"] if poe else ["Target", "Room", "Cable", "Status"]


def part_sheet(k):
    """Sheet.N of port part P<k> (Sheet.1 the group, Sheet.2 the ears, then P1, L1, P2, L2 ...)"""
    return 2 * k + 1


# Inside a port part (10 x 18 mm) the jack lies towards the cables and the number towards the labels:
# labels above (User.Up), the jack low (middle 7 mm) and the number high (14.8 mm); labels below, the jack
# high (11 mm) and the number low (3.2 mm).  So no cable crosses a number.
JACK_Y = (7.0, 11.0)
NUMBER_Y = (14.8, 3.2)


def Y(up, down):
    """a height in the part by the side of the labels (mm from the part's bottom)"""
    return f"Height*IF(Sheet.1!User.Up,{n(up / FACE)},{n(down / FACE)})"


def shape_at(cx, cys, pts):
    return poly([(W((cx + x) / PITCH), Y(cys[0] + y, cys[1] + y)) for x, y in pts])


def jack(cx, cys):
    """an RJ45 jack seen from the front around (cx, cy), the latch's tab towards the bottom"""
    return shape_at(cx, cys, [(-3.5, 3), (3.5, 3), (3.5, -2), (1.5, -2), (1.5, -3), (-1.5, -3), (-1.5, -2), (-3.5, -2)])


def cage(cx, cys):
    """an SFP cage seen from the front (a frame: the opening is a hole)"""
    return (shape_at(cx, cys, [(-4, 2.5), (4, 2.5), (4, -2.5), (-4, -2.5)]) +
            shape_at(cx, cys, [(-3, 1.2), (3, 1.2), (3, -1.5), (-3, -1.5)]))


def lc_parts(cx, cys):
    """an LC duplex coupler seen from the front: the housing, two openings (holes) and a ferrule in
    each; one figure a geometry section (Visio fills a section as one figure, all sections together
    even-odd: the openings are holes, the ferrules filled again)"""
    figs = [shape_at(cx, cys, [(-4, 2.5), (4, 2.5), (4, -2.5), (-4, -2.5)])]
    for ox in (-1.9, 1.9):
        figs.append(shape_at(cx, cys, [(ox - 1.4, 1.6), (ox + 1.4, 1.6), (ox + 1.4, -1.6), (ox - 1.4, -1.6)]))
    for ox in (-1.9, 1.9):
        figs.append(shape_at(cx, cys, [(ox - 0.5, 0.5), (ox + 0.5, 0.5), (ox + 0.5, -0.5), (ox - 0.5, -0.5)]))
    return figs


def bolt(cx, cys):
    """a small lightning bolt (PoE) around (cx, cy)"""
    return shape_at(cx, cys, [(0.4, 2.2), (-0.9, -0.1), (0.0, -0.1), (-0.5, -2.2), (0.9, 0.4), (0.0, 0.4)])


# the shape data rows of the ports of a fibre panel
FIBRE_ROWS = ["Target", "Fibre", "Cable", "Status"]


def port_part(k, number, x, poe, sfp, hide, rows, kind=None):
    """the part of a port: jack (or cage, or with kind "lc" an LC duplex coupler), its number over it,
    its shape data"""
    s = f"[Part P{k}]\n" + "".join(f"text.{l}: {{fld 0}}\n" for l in LANGS)
    s += "\n[Shape]\n"
    s += lines("PinX", x)
    s += lines("PinY", (f"GUARD(Sheet.1!User.F0+{n(FACE / 2)} mm)", f"GUARD(Sheet.1!User.F0+{n(FACE / 50)} in)"))
    s += lines("Width", (f"GUARD({n(PITCH)} mm)", f"GUARD({n(PITCH / 25)} in)"))
    s += lines("Height", (f"GUARD({n(FACE)} mm)", f"GUARD({n(FACE / 25)} in)"))
    s += "LocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\n"
    s += f"FillForegnd = {PORT}\nFillBkgnd = {PORT}\nFillPattern = 1\nLinePattern = 0\nShdwPattern = 0\n"
    s += f"HideText = {hide}\n"
    s += f"TxtPinX = Width*0.5\nTxtPinY = {Y(*NUMBER_Y)}\nTxtWidth = Width\nTxtHeight = Height*0.28\n"
    s += "TxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\nVerticalAlign = 1\n"
    s += "LeftMargin = 0 pt\nRightMargin = 0 pt\nTopMargin = 0 pt\nBottomMargin = 0 pt\n"
    s += "\n[User]\n# Index des Status (0 frei ... 3 defekt, -1 leer), in jeder der fünf Sprachen eingetragen\n"
    s += f"St: Value = {any_index('Prop.Status', 'Prop.Status.Format', STATUS)}\n"
    if poe:
        s += "# Leistung des Ports in W nach Prop.PoE\n"
        s += "W: Value = IF(User.Pw=1,15.4,IF(User.Pw=2,30,IF(User.Pw=3,60,IF(User.Pw=4,90,0))))\n"
        s += "Pw: Value = MAX(0,LOOKUP(Prop.PoE,Prop.PoE.Format))\n"
    s += "\n[Character]\n"
    s += f"Row  Size = 6 pt; Color = {INK}\n"
    s += "\n[Paragraph]\nRow  HorzAlign = 1\n"
    s += "\n[Field]\n"
    s += f"Row  Value = {number}; Format = \"0\"; Type = 2\n"
    s += "\n[Property]\n"
    for row in rows:
        pad = " " * (len(row) + 2)
        typ = 1 if row in ("Status", "PoE") else 0
        s += f"{row}: Type = {typ}; Label = Sheet.1!User.L{row}; Prompt = Sheet.1!User.P{row}\n"
        if row == "Status":
            s += f"{pad}Format = Sheet.1!User.FStatus\n"
        if row == "PoE":
            s += f"{pad}Format = Sheet.1!User.FPoE\n"
        s += f"{pad}Value = \"\"\n"
    if kind == "lc":
        for i, fig in enumerate(lc_parts(PITCH / 2, JACK_Y)):
            what = ("die LC-Duplex-Kupplung", "Öffnung links", "Öffnung rechts", "Ferrule links", "Ferrule rechts")[i]
            s += f"\n# {what}\n[Geometry]\nNoLine = TRUE\nNoShow = {hide}\n" + "".join(fig)
    else:
        s += f"\n# {'der SFP-Schacht' if sfp else 'die Buchse'}\n[Geometry]\nNoLine = TRUE\nNoShow = {hide}\n"
        s += "".join(cage(PITCH / 2, JACK_Y) if sfp else jack(PITCH / 2, JACK_Y))
    if poe and not sfp:
        s += f"\n# PoE: ein Blitz rechts neben der Nummer\n[Geometry]\nNoLine = TRUE\nNoShow = OR({hide},User.Pw=0)\n"
        s += "".join(bolt(8.6, NUMBER_Y))
    return s


def label_part(k, x, psheet, hide):
    """the label of port k: the port's Prop.Target turned 90 degrees, a bar in its status colour"""
    st = f"Sheet.{psheet}!User.St"
    s = f"[Part L{k}]\n" + "".join(f"text.{l}: {{fld 0}}\n" for l in LANGS)
    s += "\n[Shape]\n"
    s += lines("PinX", x)
    s += lines("PinY", (f"GUARD(Sheet.1!User.L0+{n(ZONE / 2)} mm)", f"GUARD(Sheet.1!User.L0+{n(ZONE / 50)} in)"))
    s += lines("Width", (f"GUARD({n(PITCH)} mm)", f"GUARD({n(PITCH / 25)} in)"))
    s += lines("Height", (f"GUARD({n(ZONE)} mm)", f"GUARD({n(ZONE / 25)} in)"))
    s += "LocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\n"
    s += (f"FillForegnd = IF({st}=1,{rgb(NET)},IF({st}=2,{rgb(AMBER)},{rgb(ALERT)}))\n"
          "FillBkgnd = FillForegnd\nFillPattern = 1\nLinePattern = 0\nShdwPattern = 0\n")
    s += f"HideText = {hide}\n"
    s += "TxtAngle = 90 deg\nTxtPinX = Width*0.5\nTxtPinY = IF(Sheet.1!User.Up,Height*0.57,Height*0.43)\n"
    s += "TxtWidth = Height*0.8\nTxtHeight = Width\nTxtLocPinX = TxtWidth*0.5\nTxtLocPinY = TxtHeight*0.5\nVerticalAlign = 1\n"
    s += "LeftMargin = 0 pt\nRightMargin = 0 pt\nTopMargin = 0 pt\nBottomMargin = 0 pt\n"
    s += f"\n[Character]\nRow  Size = 6 pt; Color = {INK}\n"
    s += "\n# zur Front hin bündig: über der Front unten beginnend, darunter oben endend\n[Paragraph]\n"
    s += "Row  HorzAlign = IF(Sheet.1!User.Up,0,2)\n"
    s += f"\n[Field]\nRow  Value = Sheet.{psheet}!Prop.Target; Format = \"@\"; Type = 0\n"
    s += f"\n# der Status als Balken an der Front\n[Geometry]\nNoLine = TRUE\nNoShow = OR({hide},{st}<1)\n"
    y0 = f"IF(Sheet.1!User.Up,Height*{n(1.0 / ZONE)},Height*{n(1 - 2.6 / ZONE)})"
    y1 = f"IF(Sheet.1!User.Up,Height*{n(2.6 / ZONE)},Height*{n(1 - 1.0 / ZONE)})"
    s += "".join(poly([("Width*0.2", y0), ("Width*0.8", y0), ("Width*0.8", y1), ("Width*0.2", y1)]))
    return s


def ears_part():
    s = "[Part Ears]\n\n[Shape]\n"
    s += f"FillForegnd = {SHADE}\nFillBkgnd = {SHADE}\nFillPattern = 1\nLineColor = {INK}\nLineWeight = 0.75 pt\nLinePattern = 1\nShdwPattern = 0\n"
    y0, y1 = "Sheet.1!User.F0", "Sheet.1!User.F0+Sheet.1!User.FH"
    for side, (x0, x1, cx) in (("linkes", ("0", "User.E", "User.E*0.5")), ("rechtes", ("Width-User.E", "Width", "Width-User.E*0.5"))):
        s += f"\n# {side} Ohr mit Langloch\n[Geometry]\n"
        s += "".join(poly([(x0, y0), (x1, y0), (x1, y1), (x0, y1)]))
        sl = [(f"{cx}-User.E*0.14", f"{y0}+Sheet.1!User.FH*0.36"), (f"{cx}+User.E*0.14", f"{y0}+Sheet.1!User.FH*0.36"),
              (f"{cx}+User.E*0.14", f"{y0}+Sheet.1!User.FH*0.64"), (f"{cx}-User.E*0.14", f"{y0}+Sheet.1!User.FH*0.64")]
        s += "".join(poly(sl))
    s += f"\n[User]\nE: Value = {n(EAR)} mm\n   Value.us = {n(EAR / 25)} in\n"
    return s


def strip_master(file, name_u, names, prompts, keywords, comment, text, ports_default, labels_default, poe=False, sfp=0,
                 jack="rj45", rows=None):
    """a port strip; jack: "rj45" (RJ45 jacks) or "lc" (LC duplex couplers); rows: the ports' shape data
    rows (by default port_rows(poe))"""
    rows = rows or port_rows(poe)
    m = Master(file, name_u, names, prompts, keywords, comment=comment, text=text)
    width = f"{n(EAR * 2)} mm+User.N*{n(PITCH)} mm+INT((User.N-1)/6)*{n(GAP)} mm"
    width_us = f"{n(EAR * 2 / 25)} in+User.N*{n(PITCH / 25)} in+INT((User.N-1)/6)*{n(GAP / 25)} in"
    if sfp:
        width += f"+{n(SFP_GAP)} mm+{sfp}*{n(PITCH)} mm"
        width_us += f"+{n(SFP_GAP / 25)} in+{sfp}*{n(PITCH / 25)} in"
    m.cells(Width=(f"GUARD({width})", f"GUARD({width_us})"), Height=L(FACE + ZONE))
    m.cells(LockWidth="1", LockHeight="1", DisplayMode="1", FillForegnd=BODY, FillBkgnd=BODY, FillPattern="1",
            LineColor=INK, LineWeight="0.75 pt", LinePattern="1", ShdwPattern="0")
    # the name over (labels below) or under the face (labels above), left
    m.cells(TxtPinX=L(-2), TxtPinY="User.F0+User.FH*0.5", TxtWidth=L(40, 1.6), TxtHeight="User.FH", TxtLocPinX="TxtWidth",
            TxtLocPinY="TxtHeight*0.5", VerticalAlign="1", LeftMargin="0 pt", RightMargin="0 pt", TopMargin="0 pt", BottomMargin="0 pt")
    users = strip_users(ports_default, sfp, poe, rows)
    users += f"FH: Value = {n(FACE)} mm\n    Value.us = {n(FACE / 25)} in\n"
    m.raw(users)
    props = prop5("Ports", 2, kw("Ports", "Ports", "Puertos", "Porte", "Ports"),
                  kw(f"Anzahl der Ports (1 bis {MAXP})", f"Number of ports (1 to {MAXP})", f"Número de puertos (1 a {MAXP})",
                     f"Numero di porte (da 1 a {MAXP})", f"Nombre de ports (1 à {MAXP})"), value=str(ports_default), fmt='"0"')
    props += prop5("FirstPort", 2, kw("Erster Port", "First port", "Primer puerto", "Prima porta", "Premier port"),
                   kw("Nummer des ersten Ports; die übrigen zählen weiter", "Number of the first port; the others count on",
                      "Número del primer puerto; los demás siguen contando", "Numero della prima porta; le altre proseguono",
                      "Numéro du premier port ; les autres suivent"), value="1", fmt='"0"')
    props += prop5("Labels", 1, kw("Beschriftung", "Labels", "Rótulos", "Etichette", "Étiquettes"),
                   kw("Ob die Beschriftungen der Ports über oder unter der Front stehen",
                      "Whether the port labels stand above or below the face",
                      "Si los rótulos de los puertos van encima o debajo del frontal",
                      "Se le etichette delle porte stanno sopra o sotto il frontale",
                      "Si les étiquettes des ports se trouvent au-dessus ou en dessous de la face"),
                   value={l: SIDE[l].split(";")[0 if labels_default == "above" else 1] for l in LANGS}, fmt=SIDE)
    if poe:
        props += prop5("PoEBudget", 2, kw("PoE-Budget", "PoE budget", "Presupuesto PoE", "Budget PoE", "Budget PoE"),
                       kw("Leistung, die der Switch über PoE abgeben kann (W)", "Power the switch can supply over PoE (W)",
                          "Potencia que el switch puede entregar por PoE (W)", "Potenza che lo switch può erogare via PoE (W)",
                          "Puissance que le commutateur peut fournir en PoE (W)"), value="370", fmt='"0"')
        props += prop5("IPAddress", 0, kw("IP-Adresse", "IP address", "Dirección IP", "Indirizzo IP", "Adresse IP"),
                       kw("Verwaltungsadresse des Switches", "Management address of the switch", "Dirección de gestión del switch",
                          "Indirizzo di gestione dello switch", "Adresse d'administration du commutateur"), value='""')
    else:
        props += prop5("Rack", 0, kw("Schrank", "Rack", "Armario", "Armadio", "Baie"),
                       kw("Schrank und Höheneinheit, in dem das Patchfeld sitzt", "Rack and rack unit the patch panel sits in",
                          "Armario y unidad de altura donde está el panel", "Armadio e unità in cui si trova il pannello",
                          "Baie et unité de hauteur du panneau"), value='""')
        props += prop5("Category", 0, kw("Kategorie", "Category", "Categoría", "Categoria", "Catégorie"),
                       kw("Kategorie der Verkabelung (Cat6A, OM4 …)", "Category of the cabling (Cat6A, OM4 …)",
                          "Categoría del cableado (Cat6A, OM4 …)", "Categoria del cablaggio (Cat6A, OM4 …)",
                          "Catégorie du câblage (Cat6A, OM4 …)"), value='""')
    m.raw("[Property]\n" + props)
    m.geom([moveto("0", "User.F0"), lineto("Width", "User.F0"), lineto("Width", "User.F0+User.FH"), lineto("0", "User.F0+User.FH"),
            lineto("0", "User.F0")], comment="die Front")
    # connection points at the jacks
    out = "[Connection]\n"
    # the jack's edge towards the cables: RJ45 6 mm high, the LC coupler 5 mm
    y0, y1 = (4.5, 13.5) if jack == "lc" else (4.0, 14.0)
    for k in range(1, MAXP + 1):
        xm, xu = xk(k)
        last = f"{n(EAR)} mm+(User.N-0.5)*{n(PITCH)} mm+INT((User.N-1)/6)*{n(GAP)} mm"
        last_us = f"{n(EAR / 25)} in+(User.N-0.5)*{n(PITCH / 25)} in+INT((User.N-1)/6)*{n(GAP / 25)} in"
        out += f"Row  X = IF(User.N<{k},{last},{xm}); Y = User.F0+IF(User.Up,{n(y0)} mm,{n(y1)} mm); DirX = 0; DirY = IF(User.Up,1,-1)\n"
        out += f"     X.us = IF(User.N<{k},{last_us},{xu})\n     Y.us = User.F0+IF(User.Up,{n(y0 / 25)} in,{n(y1 / 25)} in)\n"
    for j in range(1, sfp + 1):
        xm, xu = sfp_x(j)
        out += f"Row  X = {xm}; Y = User.F0+IF(User.Up,4.5 mm,13.5 mm); DirX = 0; DirY = IF(User.Up,1,-1)\n"
        out += f"     X.us = {xu}\n     Y.us = User.F0+IF(User.Up,0.18 in,0.54 in)\n"
    m.raw(out)
    m.chars([{"Size": "8 pt", "Style": "1", "Color": INK}])
    m.paras([{"HorzAlign": "2"}])
    if poe:
        m.fields([{"value": "User.PoEUsed", "format": '"0"', "type": 2}, {"value": "Prop.PoEBudget", "format": '"0"', "type": 2}])
    m.part("Ears", ears_part().split("\n", 1)[1])
    for k in range(1, MAXP + 1):
        hide = f"Sheet.1!User.N<{k}"
        x = (f"GUARD({xk(k)[0]})", f"GUARD({xk(k)[1]})")
        p = port_part(k, f"Sheet.1!Prop.FirstPort+{k - 1}", x, poe, False, hide, rows, kind=jack)
        m.part(f"P{k}", p.split("\n", 1)[1])
        lab = label_part(k, x, part_sheet(k), hide)
        m.part(f"L{k}", lab.split("\n", 1)[1])
    for j in range(1, sfp + 1):
        k = MAXP + j
        x = (f"GUARD({sfp_x(j)[0]})", f"GUARD({sfp_x(j)[1]})")
        p = port_part(k, f"Sheet.1!Prop.FirstPort+User.N0+{j - 1}", x, False, True, "FALSE", ["Target", "VLAN", "Status"])
        p = p.replace("User.N0", "Sheet.1!User.N")
        m.part(f"P{k}", p.split("\n", 1)[1])
        lab = label_part(k, x, part_sheet(k), "FALSE")
        m.part(f"L{k}", lab.split("\n", 1)[1])
    return m


def sfp_x(j):
    """the middle of SFP cage j after the ports, as formulas of User.N"""
    base = f"{n(EAR)} mm+Sheet.1!User.N*{n(PITCH)} mm+INT((Sheet.1!User.N-1)/6)*{n(GAP)} mm+{n(SFP_GAP)} mm+{n((j - 0.5) * PITCH)} mm"
    base_us = (f"{n(EAR / 25)} in+Sheet.1!User.N*{n(PITCH / 25)} in+INT((Sheet.1!User.N-1)/6)*{n(GAP / 25)} in+"
               f"{n(SFP_GAP / 25)} in+{n((j - 0.5) * PITCH / 25)} in")
    return base, base_us


def patch_panel():
    return strip_master(
        "patch_panel", "Patch panel",
        kw("Patchfeld", "Patch panel", "Panel de parcheo", "Pannello di permutazione", "Panneau de brassage"),
        kw("Patchfeld mit bis zu 24 Ports und ihrer Belegung: Ziel, Raum, Kabel und Status je Port in den Shape-Daten des Ports "
           "(zweiter Klick); die Beschriftung zeigt das Ziel.",
           "Patch panel with up to 24 ports and their assignment: destination, room, cable and status of each port in the port's "
           "shape data (second click); the label shows the destination.",
           "Panel de parcheo con hasta 24 puertos y su asignación: destino, sala, cable y estado en los datos del puerto "
           "(segundo clic); el rótulo muestra el destino.",
           "Pannello di permutazione con fino a 24 porte e la loro assegnazione: destinazione, stanza, cavo e stato nei dati della "
           "porta (secondo clic); l'etichetta mostra la destinazione.",
           "Panneau de brassage jusqu'à 24 ports et leur affectation : destination, salle, câble et état dans les données du port "
           "(deuxième clic) ; l'étiquette montre la destination."),
        kw("Patchfeld, Patchpanel, Rangierfeld, Portbelegung, Verkabelung, Netzwerkdose, RJ45",
           "patch panel, patch field, port assignment, cabling, network outlet, RJ45",
           "panel de parcheo, patch panel, asignación de puertos, cableado, toma de red, RJ45",
           "pannello di permutazione, patch panel, assegnazione porte, cablaggio, presa di rete, RJ45",
           "panneau de brassage, patch panel, affectation des ports, câblage, prise réseau, RJ45"),
        "Patchfeld (SH-E13): Gruppe; Front, Ohren, je Port ein Teil mit Buchse, Nummer und Shape-Daten und ein Teil mit der\n"
        "Beschriftung (Ziel, um 90° gedreht) und dem Status-Balken.  Beschriftung standardmäßig über der Front.",
        kw("Patchfeld", "Patch panel", "Panel de parcheo", "Pannello", "Panneau de brassage"), 24, "above")


def access_switch():
    m = strip_master(
        "access_switch", "Access switch",
        kw("Access-Switch", "Access switch", "Switch de acceso", "Switch di accesso", "Commutateur d'accès"),
        kw("Switch mit bis zu 24 Ports und vier SFP-Schächten: Ziel, VLAN, PoE und Status je Port in den Shape-Daten des Ports "
           "(zweiter Klick); ein Blitz zeigt PoE, der Text die PoE-Leistung und das Budget.",
           "Switch with up to 24 ports and four SFP cages: destination, VLAN, PoE and status of each port in the port's shape data "
           "(second click); a bolt shows PoE, the text the PoE power and the budget.",
           "Switch con hasta 24 puertos y cuatro ranuras SFP: destino, VLAN, PoE y estado en los datos del puerto (segundo clic); "
           "un rayo indica PoE, el texto la potencia PoE y el presupuesto.",
           "Switch con fino a 24 porte e quattro slot SFP: destinazione, VLAN, PoE e stato nei dati della porta (secondo clic); "
           "un fulmine indica il PoE, il testo la potenza PoE e il budget.",
           "Commutateur jusqu'à 24 ports et quatre cages SFP : destination, VLAN, PoE et état dans les données du port "
           "(deuxième clic) ; un éclair indique le PoE, le texte la puissance PoE et le budget."),
        kw("Switch, Access-Switch, PoE, Portbelegung, VLAN, SFP", "switch, access switch, PoE, port assignment, VLAN, SFP",
           "switch, conmutador, PoE, asignación de puertos, VLAN, SFP", "switch, switch di accesso, PoE, assegnazione porte, VLAN, SFP",
           "commutateur, switch, PoE, affectation des ports, VLAN, SFP"),
        "Access-Switch (SH-E13): wie das Patchfeld, dazu PoE je Port (Blitz, Leistung in User.W) und vier SFP-Schächte;\n"
        "der Text zeigt die Summe der PoE-Leistung und das Budget.  Beschriftung standardmäßig unter der Front.",
        {l: f"Switch\\nPoE {{fld 0}} W / {{fld 1}} W" for l in LANGS}, 24, "below", poe=True, sfp=4)
    return m


def fiber_panel():
    return strip_master(
        "fiber_panel", "Fibre patch panel",
        kw("LWL-Patchfeld", "Fibre patch panel", "Panel de fibra óptica", "Pannello in fibra ottica", "Panneau de brassage optique"),
        kw("LWL-Patchfeld mit bis zu 24 LC-Duplex-Kupplungen: Ziel, Fasern, Kabel und Status je Port in den Shape-Daten des Ports "
           "(zweiter Klick); die Beschriftung zeigt das Ziel.",
           "Fibre patch panel with up to 24 LC duplex couplers: destination, fibres, cable and status of each port in the port's "
           "shape data (second click); the label shows the destination.",
           "Panel de fibra óptica con hasta 24 acopladores LC dúplex: destino, fibras, cable y estado en los datos del puerto "
           "(segundo clic); el rótulo muestra el destino.",
           "Pannello in fibra ottica con fino a 24 accoppiatori LC duplex: destinazione, fibre, cavo e stato nei dati della porta "
           "(secondo clic); l'etichetta mostra la destinazione.",
           "Panneau de brassage optique jusqu'à 24 traversées LC duplex : destination, fibres, câble et état dans les données du "
           "port (deuxième clic) ; l'étiquette montre la destination."),
        kw("LWL-Patchfeld, Glasfaser, Spleißbox, LC-Duplex, Faser, Portbelegung, Verkabelung",
           "fibre patch panel, fiber, optical, splice box, LC duplex, port assignment, cabling",
           "panel de fibra, fibra óptica, caja de empalmes, LC dúplex, asignación de puertos, cableado",
           "pannello in fibra, fibra ottica, cassetto ottico, LC duplex, assegnazione porte, cablaggio",
           "panneau optique, fibre optique, tiroir optique, LC duplex, affectation des ports, câblage"),
        "LWL-Patchfeld (SH-E13): wie das Patchfeld, je Port eine LC-Duplex-Kupplung (Gehäuse, zwei Öffnungen als Löcher,\n"
        "je eine Ferrule); Shape-Daten Ziel, Faser (z. B. 1/2), Kabel und Status.  Standardmäßig 12 Ports, Beschriftung\n"
        "über der Front.",
        kw("LWL-Patchfeld", "Fibre panel", "Panel de fibra", "Pannello fibra", "Panneau optique"), 12, "above",
        jack="lc", rows=FIBRE_ROWS)


# ------------------------------------------------------------------------------- cables

KINDS = [
    # (key, colour, pattern, weight pt, names)
    ("copper", "#5A6169", 1, 1.5, kw("Kupfer", "Copper", "Cobre", "Rame", "Cuivre")),
    ("cross", "#5A6169", 2, 1.5, kw("Kupfer, gekreuzt", "Copper, crossover", "Cobre, cruzado", "Rame, incrociato", "Cuivre, croisé")),
    ("mm", "#B5681F", 1, 1.5, kw("Glasfaser Multimode", "Fibre, multimode", "Fibra multimodo", "Fibra multimodale", "Fibre multimode")),
    ("sm", "#B5681F", 4, 1.5, kw("Glasfaser Singlemode", "Fibre, single-mode", "Fibra monomodo", "Fibra monomodale", "Fibre monomode")),
    ("dac", "#8A6A2A", 1, 1.75, kw("Direktkabel (DAC)", "Direct attach (DAC)", "Cable directo (DAC)", "Cavo diretto (DAC)", "Câble direct (DAC)")),
    ("aoc", "#B5681F", 2, 2.25, kw("Aktives Glasfaserkabel (AOC)", "Active optical (AOC)", "Óptico activo (AOC)", "Ottico attivo (AOC)",
                                    "Optique actif (AOC)")),
    ("coax", "#6F5A48", 1, 2.5, kw("Koaxialkabel", "Coaxial", "Coaxial", "Coassiale", "Coaxial")),
    ("phone", "#7B5EA7", 5, 1.25, kw("Telefonkabel (RJ11)", "Telephone (RJ11)", "Telefónico (RJ11)", "Telefonico (RJ11)", "Téléphone (RJ11)")),
    ("console", "#4F86C6", 3, 1.25, kw("Konsolenkabel", "Console", "Consola", "Console", "Console")),
    ("serial", "#B0453F", 1, 1.5, kw("Seriell", "Serial", "Serie", "Seriale", "Série")),
    ("wan", "#5A6169", 1, 1.0, kw("WAN-Leitung", "WAN line", "Línea WAN", "Linea WAN", "Liaison WAN")),
    ("radio", "#3D8C84", 3, 1.0, kw("Funk", "Wireless", "Radio", "Radio", "Radio")),
]
GRADES = ";Cat5e;Cat6;Cat6A;Cat7;Cat8;OM3;OM4;OS2"


def nested_if(values, fallback):
    """IF(User.K=0,v0,IF(User.K=1,v1,...)) over the kinds"""
    s = fallback
    for k in range(len(values) - 1, -1, -1):
        s = f"IF(User.K={k},{values[k]},{s})"
    return s


def cable(file, name_u, kind, grade, names, prompt_kind, extra_kw=None):
    """a cable master of the kind `kind` (a key of KINDS); extra_kw: further keywords (five languages)"""
    keys = [k[0] for k in KINDS]
    ki = keys.index(kind)
    names_fmt = {l: ";".join(k[4][l] for k in KINDS) for l in LANGS}
    more = {l: (", " + extra_kw[l]) if extra_kw else "" for l in LANGS}
    m = Master(file, name_u, names,
               {l: prompt_kind[l] for l in LANGS},
               kw("Kabel, Kabelart, Verbinder, Verkabelung, " + names["de"] + more["de"],
                  "cable, cable kind, connector, cabling, " + names["en"] + more["en"],
                  "cable, tipo de cable, conector, cableado, " + names["es"] + more["es"],
                  "cavo, tipo di cavo, connettore, cablaggio, " + names["it"] + more["it"],
                  "câble, type de câble, connecteur, câblage, " + names["fr"] + more["fr"]),
               comment=f"{names['de']} (SH-E13): dynamischer Verbinder; die Art (Prop.Kind, Kontextmenü) setzt Farbe, Muster und\n"
                       "Stärke wie JFNetworker (paint.rs, cable_style); feste Farben, weil die Farbe die Art nennt.",
               text={l: "{fld 0}" for l in LANGS}, style="Connector")
    m.cells(BeginX="0 mm", BeginY="0 mm", EndX=L(40, 1.5), EndY=L(20, 0.75), Width="GUARD(EndX-BeginX)", Height="GUARD(EndY-BeginY)",
            Angle="GUARD(0DA)", ObjType="2", GlueType="2", ShapeRouteStyle="0", ConLineRouteExt="1", ConFixedCode="0",
            NoAlignBox="TRUE", DynFeedback="2", QuickStyleType="3", QuickStyleLineMatrix="2", QuickStyleLineColor="100",
            QuickStyleFontMatrix="1", BeginArrow="0", EndArrow="0")
    m.cells(LineColor=nested_if([rgb(k[1]) for k in KINDS], rgb(KINDS[0][1])),
            LinePattern=nested_if([str(k[2]) for k in KINDS], "1"),
            LineWeight=nested_if([f"{n(k[3])} pt" for k in KINDS], "1.5 pt"))
    m.cells(TxtWidth=L(34, 1.4), TxtHeight=L(5, 0.2), TxtPinX="Controls.TextPosition", TxtPinY="Controls.TextPosition.Y",
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5")
    kinds = any_index("Prop.Kind", "Prop.Kind.Format", names_fmt)
    m.user([("K", f"MAX(0,{kinds})", None, "die Kabelart (0 Kupfer ... 11 Funk), Prop.Kind in jeder der fünf Sprachen eingetragen")])
    props = prop5("Kind", 1, kw("Kabelart", "Cable kind", "Tipo de cable", "Tipo di cavo", "Type de câble"),
                  kw("Art des Kabels; bestimmt Farbe und Linienmuster", "Kind of the cable; sets colour and line pattern",
                     "Tipo del cable; fija el color y el trazo", "Tipo del cavo; determina colore e tratto",
                     "Type du câble ; fixe la couleur et le trait"),
                  value={l: KINDS[ki][4][l] for l in LANGS}, fmt=names_fmt)
    props += prop5("Grade", 1, kw("Kategorie", "Category", "Categoría", "Categoria", "Catégorie"),
                   kw("Kategorie: Cat5e bis Cat8, OM3, OM4, OS2", "Category: Cat5e to Cat8, OM3, OM4, OS2", "Categoría: Cat5e a Cat8, OM3, OM4, OS2",
                      "Categoria: da Cat5e a Cat8, OM3, OM4, OS2", "Catégorie : Cat5e à Cat8, OM3, OM4, OS2"),
                   value=q(grade), fmt=q(GRADES))
    props += prop5("Length", 2, kw("Länge", "Length", "Longitud", "Lunghezza", "Longueur"),
                   kw("Länge des Kabels", "Length of the cable", "Longitud del cable", "Lunghezza del cavo", "Longueur du câble"),
                   value=("0 m", "0 ft"), fmt='"0.# u"')
    props += prop5("CableId", 0, kw("Kabelnummer", "Cable number", "Número de cable", "Numero del cavo", "Numéro de câble"),
                   kw("Bezeichnung des Kabels, steht am Kabel", "Name of the cable, shown on it", "Nombre del cable, se muestra en él",
                      "Nome del cavo, mostrato su di esso", "Nom du câble, affiché dessus"), value='""')
    m.raw("[Property]\n" + props)
    m.fields([{"value": 'IF(STRSAME(Prop.CableId,""),"",Prop.CableId&IF(STRSAME(Prop.Grade,""),""," · "&Prop.Grade))', "format": '"@"', "type": 0}])
    m.geom(["RelMoveTo  X = 0; Y = 0\n", "RelLineTo  X = 0.5; Y = 0\n", "RelLineTo  X = 0.5; Y = 1\n", "RelLineTo  X = 1; Y = 1\n"],
           nofill=True)
    m.controls([{"name": "TextPosition", "x": "Width*0.5", "y": "Height*0.5",
                 "xcon": 'IF(OR(STRSAME(SHAPETEXT(TheText),""),HideText),5,0)', "ycon": "0",
                 "tip": kw("Text verschieben", "Move the text", "Mover el texto", "Sposta il testo", "Déplacer le texte")}])
    acts = [{"name": "Kind", "menu": kw("Kabelart", "Cable kind", "Tipo de cable", "Tipo di cavo", "Type de câble")}]
    for i, k in enumerate(KINDS):
        acts.append({"name": f"Kind{i}", "action": f'SETF(GETREF(Prop.Kind),"INDEX({i},Prop.Kind.Format)")', "checked": f"User.K={i}",
                     "flyout": True, "menu": k[4]})
    m.actions(acts)
    return m


def cables():
    """the quick cables (copper, single-mode fibre)"""
    return [
        cable("cable_copper", "Copper cable", "copper", "Cat6A",
              kw("Kupferkabel", "Copper cable", "Cable de cobre", "Cavo in rame", "Câble cuivre"),
              kw("Kupferkabel (Twisted Pair), grau; Art, Kategorie, Länge und Nummer in den Shape-Daten.",
                 "Copper cable (twisted pair), grey; kind, category, length and number in the shape data.",
                 "Cable de cobre (par trenzado), gris; tipo, categoría, longitud y número en los datos.",
                 "Cavo in rame (doppino), grigio; tipo, categoria, lunghezza e numero nei dati.",
                 "Câble cuivre (paire torsadée), gris ; type, catégorie, longueur et numéro dans les données."),
              kw("Twisted Pair, Patchkabel, RJ45", "twisted pair, patch cable, RJ45", "par trenzado, latiguillo, RJ45",
                 "doppino, cavo patch, RJ45", "paire torsadée, cordon de brassage, RJ45")),
        cable("cable_fiber_sm", "Fibre cable single-mode", "sm", "OS2",
              kw("Glasfaser Singlemode", "Fibre cable single-mode", "Fibra monomodo", "Fibra monomodale", "Fibre monomode"),
              kw("Glasfaserkabel Singlemode, ocker strichpunktiert; Art, Kategorie, Länge und Nummer in den Shape-Daten.",
                 "Single-mode fibre cable, ochre dash-dot; kind, category, length and number in the shape data.",
                 "Cable de fibra monomodo, ocre en trazo y punto; tipo, categoría, longitud y número en los datos.",
                 "Cavo in fibra monomodale, ocra tratto-punto; tipo, categoria, lunghezza e numero nei dati.",
                 "Câble fibre monomode, ocre en trait-point ; type, catégorie, longueur et numéro dans les données."),
              kw("LWL, OS2, Lichtwellenleiter", "fiber, OS2, optical", "fibra óptica, OS2", "fibra ottica, OS2", "fibre optique, OS2")),
    ]


def more_cables():
    """the other cable kinds, one master each (same list and context menu as the quick ones)"""
    return [
        cable("cable_fiber_mm", "Fibre cable multimode", "mm", "OM4",
              kw("Glasfaser Multimode", "Fibre cable multimode", "Fibra multimodo", "Fibra multimodale", "Fibre multimode"),
              kw("Glasfaserkabel Multimode, ocker durchgezogen; Art, Kategorie, Länge und Nummer in den Shape-Daten.",
                 "Multimode fibre cable, solid ochre; kind, category, length and number in the shape data.",
                 "Cable de fibra multimodo, ocre continuo; tipo, categoría, longitud y número en los datos.",
                 "Cavo in fibra multimodale, ocra continuo; tipo, categoria, lunghezza e numero nei dati.",
                 "Câble fibre multimode, ocre continu ; type, catégorie, longueur et numéro dans les données."),
              kw("LWL, OM3, OM4", "fiber, OM3, OM4", "fibra óptica, OM4", "fibra ottica, OM4", "fibre optique, OM4")),
        cable("cable_dac", "DAC cable", "dac", "",
              kw("Direktkabel (DAC)", "DAC cable", "Cable DAC", "Cavo DAC", "Câble DAC"),
              kw("Direktkabel (DAC) zwischen SFP-Schächten, braun; Art, Länge und Nummer in den Shape-Daten.",
                 "Direct attach cable (DAC) between SFP cages, brown; kind, length and number in the shape data.",
                 "Cable de conexión directa (DAC) entre ranuras SFP, marrón; tipo, longitud y número en los datos.",
                 "Cavo a collegamento diretto (DAC) tra slot SFP, marrone; tipo, lunghezza e numero nei dati.",
                 "Câble à connexion directe (DAC) entre cages SFP, brun ; type, longueur et numéro dans les données."),
              kw("Twinax, SFP+, Direct Attach", "twinax, SFP+, direct attach", "twinax, SFP+", "twinax, SFP+", "twinax, SFP+")),
        cable("cable_aoc", "AOC cable", "aoc", "",
              kw("Aktives Glasfaserkabel (AOC)", "AOC cable", "Cable AOC", "Cavo AOC", "Câble AOC"),
              kw("Aktives Glasfaserkabel (AOC) mit festen Transceivern, ocker gestrichelt und kräftig; Art, Länge und Nummer in den "
                 "Shape-Daten.",
                 "Active optical cable (AOC) with fixed transceivers, ochre, dashed and bold; kind, length and number in the shape data.",
                 "Cable óptico activo (AOC) con transceptores fijos, ocre, discontinuo y grueso; tipo, longitud y número en los datos.",
                 "Cavo ottico attivo (AOC) con transceiver fissi, ocra, tratteggiato e spesso; tipo, lunghezza e numero nei dati.",
                 "Câble optique actif (AOC) à émetteurs-récepteurs fixes, ocre, tireté et épais ; type, longueur et numéro dans les "
                 "données."),
              kw("Active Optical Cable, SFP+, QSFP", "active optical cable, SFP+, QSFP", "cable óptico activo, QSFP",
                 "cavo ottico attivo, QSFP", "câble optique actif, QSFP")),
        cable("cable_coax", "Coaxial cable", "coax", "",
              kw("Koaxialkabel", "Coaxial cable", "Cable coaxial", "Cavo coassiale", "Câble coaxial"),
              kw("Koaxialkabel (Antenne, Kabelanschluss), dunkelbraun und dick; Art, Länge und Nummer in den Shape-Daten.",
                 "Coaxial cable (antenna, cable TV), dark brown and thick; kind, length and number in the shape data.",
                 "Cable coaxial (antena, televisión por cable), marrón oscuro y grueso; tipo, longitud y número en los datos.",
                 "Cavo coassiale (antenna, TV via cavo), marrone scuro e spesso; tipo, lunghezza e numero nei dati.",
                 "Câble coaxial (antenne, câble TV), brun foncé et épais ; type, longueur et numéro dans les données."),
              kw("Koax, Antennenkabel, DOCSIS", "coax, antenna cable, DOCSIS", "coaxial, cable de antena", "coassiale, cavo d'antenna",
                 "coaxial, câble d'antenne")),
        cable("cable_phone", "Telephone cable", "phone", "",
              kw("Telefonkabel", "Telephone cable", "Cable telefónico", "Cavo telefonico", "Câble téléphonique"),
              kw("Telefonkabel (RJ11, TAE, DSL), violett strich-punkt-punktiert; Art, Länge und Nummer in den Shape-Daten.",
                 "Telephone cable (RJ11, DSL), violet dash-dot-dot; kind, length and number in the shape data.",
                 "Cable telefónico (RJ11, DSL), violeta en trazo y dos puntos; tipo, longitud y número en los datos.",
                 "Cavo telefonico (RJ11, DSL), viola tratto-punto-punto; tipo, lunghezza e numero nei dati.",
                 "Câble téléphonique (RJ11, DSL), violet en trait-point-point ; type, longueur et numéro dans les données."),
              kw("Telefon, RJ11, DSL", "telephone, RJ11, DSL", "teléfono, RJ11, DSL", "telefono, RJ11, DSL",
                 "téléphone, RJ11, DSL")),
        cable("cable_console", "Console cable", "console", "",
              kw("Konsolenkabel", "Console cable", "Cable de consola", "Cavo console", "Câble console"),
              kw("Konsolenkabel zur Verwaltung eines Geräts (Rollover, USB-seriell), hellblau gepunktet; Art, Länge und Nummer in "
                 "den Shape-Daten.",
                 "Console cable for managing a device (rollover, USB serial), light blue dotted; kind, length and number in the "
                 "shape data.",
                 "Cable de consola para gestionar un dispositivo (rollover, USB serie), azul claro punteado; tipo, longitud y número "
                 "en los datos.",
                 "Cavo console per la gestione di un dispositivo (rollover, USB seriale), azzurro punteggiato; tipo, lunghezza e "
                 "numero nei dati.",
                 "Câble console pour administrer un appareil (rollover, USB série), bleu clair pointillé ; type, longueur et numéro "
                 "dans les données."),
              kw("Konsole, Rollover, seriell", "console, rollover, serial", "consola, rollover, serie",
                 "console, rollover, seriale", "console, rollover, série")),
        cable("cable_wan", "WAN line", "wan", "",
              kw("WAN-Leitung", "WAN line", "Línea WAN", "Linea WAN", "Liaison WAN"),
              kw("WAN-Leitung zum Anbieter oder zwischen Standorten, grau und dünn; Art, Länge und Nummer in den Shape-Daten.",
                 "WAN line to the provider or between sites, grey and thin; kind, length and number in the shape data.",
                 "Línea WAN al proveedor o entre sedes, gris y fina; tipo, longitud y número en los datos.",
                 "Linea WAN verso il fornitore o tra sedi, grigia e sottile; tipo, lunghezza e numero nei dati.",
                 "Liaison WAN vers l'opérateur ou entre sites, grise et fine ; type, longueur et numéro dans les données."),
              kw("WAN, Standleitung, Internetanschluss", "WAN, leased line, internet access",
                 "WAN, línea dedicada, acceso a internet", "WAN, linea dedicata, accesso a internet", "WAN, ligne louée, accès internet")),
        cable("wireless_link", "Wireless link", "radio", "",
              kw("Funkstrecke", "Wireless link", "Enlace inalámbrico", "Collegamento radio", "Liaison radio"),
              kw("Funkstrecke (WLAN, Richtfunk), petrol gepunktet; Art, Länge und Nummer in den Shape-Daten.",
                 "Wireless link (Wi-Fi, point-to-point radio), teal dotted; kind, length and number in the shape data.",
                 "Enlace inalámbrico (Wi-Fi, radioenlace), verde azulado punteado; tipo, longitud y número en los datos.",
                 "Collegamento radio (Wi-Fi, ponte radio), verde petrolio punteggiato; tipo, lunghezza e numero nei dati.",
                 "Liaison radio (Wi-Fi, faisceau hertzien), bleu canard pointillé ; type, longueur et numéro dans les données."),
              kw("Funk, WLAN, Richtfunk", "wireless, Wi-Fi, radio", "Wi-Fi, radioenlace, inalámbrico",
                 "Wi-Fi, ponte radio, senza fili", "Wi-Fi, faisceau hertzien, sans fil")),
    ]


# ------------------------------------------------------------------------------- VLAN and subnet areas

def area_master(file, name_u, names, prompts, keywords, comment, heading, props, dashed=False, cats="Network", extra_users="",
                size=((120, 4.75), (70, 2.75)), color=1):
    m = Master(file, name_u, names, prompts, keywords, comment=comment)
    m.cells(Width=L(*size[0]), Height=L(*size[1]), DisplayMode="1", ObjType="4",
            QuickStyleFillColor="99+User.C", QuickStyleLineColor="99+User.C",
            FillForegnd="THEMEGUARD(MSOTINT(THEMEVAL(QuickStyleFillColor),85))", FillBkgnd="FillForegnd", FillPattern="1",
            LineColor="THEMEGUARD(THEMEVAL(QuickStyleLineColor))", LineWeight="1 pt", LinePattern="2" if dashed else "1",
            ShdwPattern="0", HideText="TRUE")
    users = "[User]\n"
    users += "# die Variantenfarbe des Designs (Prop.Color, 1 bis 7)\nC: Value = MAX(1,MIN(7,ROUND(Prop.Color,0)))\n"
    users += ('msvStructureType:                 Value = "Container"\n'
              f'msvShapeCategories:               Value = "{cats};{name_u.replace(" ", "")}"\n'
              "msvSDContainerMargin:             Value = 5 mm*User.S\n                                  Value.us = 0.2 in*User.S\n"
              "msvSDContainerResize:             Value = 1\n"
              "msvSDContainerLocked:             Value = FALSE\n"
              "msvSDContainerNoHighlight:        Value = FALSE\n"
              "msvSDContainerNoRibbon:           Value = FALSE\n"
              "msvSDContainerStyle:              Value = 1\n"
              "msvSDContainerStyleCount:         Value = 1\n"
              "msvSDHeadingStyle:                Value = 1\n"
              "msvSDHeadingStyleCount:           Value = 1\n"
              'msvSDContainerRequiredCategories: Value = ""\n'
              'msvSDContainerExcludedCategories: Value = "DoNotContain"\n'
              'JFD_HeadingEdge:                  Value = "Top"\n'
              "JFD_HeadingSize:                  Value = 7 mm*User.S\n                                  Value.us = 0.28 in*User.S\n"
              "# Zeichnungseinheiten je Papiereinheit: Band und Rand in Papiermaß auch auf einem Grundriss\n"
              "S:                                Value = ThePage!DrawingScale/ThePage!PageScale\n")
    m.raw(users + extra_users)
    m.raw("[Property]\n" + props + prop5(
        "Color", 2, kw("Farbe", "Colour", "Color", "Colore", "Couleur"),
        kw("Variantenfarbe des Designs, 1 bis 7", "Variant colour of the design, 1 to 7", "Color de variante del tema, 1 a 7",
           "Colore di variante del tema, da 1 a 7", "Couleur de variante du thème, 1 à 7"), value=str(color), fmt='"0"'))
    m.geom(rect("0", "0", "Width", "Height"), comment="die Fläche")
    m.connections([("Width*0.5", "0", 0, 1), ("Width", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("0", "Height*0.5", 1, 0)])
    band = "".join(f"text.{l}: {{fld 0}}\n" for l in LANGS)
    band += ("\n[Shape]\nPinX = GUARD(Sheet.1!Width*0.5)\nPinY = GUARD(Sheet.1!Height-Sheet.1!User.JFD_HeadingSize*0.5)\n"
             "Width = GUARD(Sheet.1!Width)\nHeight = GUARD(Sheet.1!User.JFD_HeadingSize)\nLocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\n"
             "FillForegnd = THEMEGUARD(THEMEVAL(Sheet.1!QuickStyleFillColor))\nFillBkgnd = FillForegnd\nFillPattern = 1\n"
             "LineColor = THEMEGUARD(THEMEVAL(Sheet.1!QuickStyleLineColor))\nLineWeight = 1 pt\n"
             f"LinePattern = {'2' if dashed else '1'}\nShdwPattern = 0\nVerticalAlign = 1\n"
             "LeftMargin = 2 mm\nRightMargin = 2 mm\nTopMargin = 0 pt\nBottomMargin = 0 pt\n"
             '\n[Character]\nRow  Size = 8 pt; Style = 1; Color = THEMEGUARD(THEMEVAL("Light"))\n'
             "\n[Paragraph]\nRow  HorzAlign = 0\n"
             f"\n[Field]\nRow  Value = {heading}; Format = \"@\"; Type = 0\n"
             "\n[Geometry]\n" + "".join(rect("0", "0", "Width", "Height")))
    m.part("Heading", band)
    return m


def sep(prop):
    return f'IF(STRSAME(Sheet.1!Prop.{prop},""),""," · "&Sheet.1!Prop.{prop})'


def vlan():
    props = prop5("VlanId", 2, kw("VLAN-ID", "VLAN ID", "ID de VLAN", "ID VLAN", "ID de VLAN"),
                  kw("Nummer des VLANs (1 bis 4094)", "Number of the VLAN (1 to 4094)", "Número de la VLAN (1 a 4094)",
                     "Numero della VLAN (da 1 a 4094)", "Numéro du VLAN (1 à 4094)"), value="10", fmt='"0"')
    props += prop5("VlanName", 0, kw("Name", "Name", "Nombre", "Nome", "Nom"),
                   kw("Name des VLANs", "Name of the VLAN", "Nombre de la VLAN", "Nome della VLAN", "Nom du VLAN"),
                   value=kw("Büro", "Office", "Oficina", "Ufficio", "Bureau"))
    props += prop5("Subnet", 0, kw("Subnetz", "Subnet", "Subred", "Sottorete", "Sous-réseau"),
                   kw("Subnetz des VLANs, z. B. 10.0.10.0/24", "Subnet of the VLAN, e.g. 10.0.10.0/24", "Subred de la VLAN, p. ej. 10.0.10.0/24",
                      "Sottorete della VLAN, ad es. 10.0.10.0/24", "Sous-réseau du VLAN, p. ex. 10.0.10.0/24"), value='"10.0.10.0/24"')
    props += prop5("Gateway", 0, kw("Gateway", "Gateway", "Puerta de enlace", "Gateway", "Passerelle"),
                   kw("Standard-Gateway im VLAN", "Default gateway in the VLAN", "Puerta de enlace predeterminada de la VLAN",
                      "Gateway predefinito della VLAN", "Passerelle par défaut du VLAN"), value='""')
    heading = f'"VLAN "&FORMAT(Sheet.1!Prop.VlanId,"0")&{sep("VlanName")}&{sep("Subnet")}'
    return area_master("vlan", "VLAN",
                       kw("VLAN", "VLAN", "VLAN", "VLAN", "VLAN"),
                       kw("VLAN-Bereich: ein Container in der Variantenfarbe Prop.Color; das Band zeigt ID, Name und Subnetz aus den Shape-Daten.",
                          "VLAN area: a container in the variant colour Prop.Color; the band shows ID, name and subnet from the shape data.",
                          "Área de VLAN: un contenedor en el color de variante Prop.Color; la banda muestra ID, nombre y subred.",
                          "Area VLAN: un contenitore nel colore di variante Prop.Color; la fascia mostra ID, nome e sottorete.",
                          "Zone VLAN : un conteneur dans la couleur de variante Prop.Color ; le bandeau montre ID, nom et sous-réseau."),
                       kw("VLAN, virtuelles LAN, Bereich, Container, Netzsegment, 802.1Q",
                          "VLAN, virtual LAN, area, container, segment, 802.1Q",
                          "VLAN, LAN virtual, área, contenedor, segmento, 802.1Q",
                          "VLAN, LAN virtuale, area, contenitore, segmento, 802.1Q",
                          "VLAN, réseau virtuel, zone, conteneur, segment, 802.1Q"),
                       "VLAN (SH-E13): Container (JD10) als Gruppe: Fläche in MSOTINT 85 der Variantenfarbe, Teil Heading mit dem\n"
                       "Band in der Variantenfarbe und ID, Name und Subnetz als Feld.", heading, props)


def subnet():
    props = prop5("Network", 0, kw("Netzadresse", "Network address", "Dirección de red", "Indirizzo di rete", "Adresse réseau"),
                  kw("Adresse des Netzes ohne Präfix, z. B. 10.0.20.0 oder 2001:db8:20::",
                     "Address of the network without the prefix, e.g. 10.0.20.0 or 2001:db8:20::",
                     "Dirección de la red sin el prefijo, p. ej. 10.0.20.0 o 2001:db8:20::",
                     "Indirizzo della rete senza prefisso, ad es. 10.0.20.0 o 2001:db8:20::",
                     "Adresse du réseau sans le préfixe, p. ex. 10.0.20.0 ou 2001:db8:20::"), value='"10.0.20.0"')
    props += prop5("Prefix", 2, kw("Präfixlänge", "Prefix length", "Longitud de prefijo", "Lunghezza del prefisso", "Longueur du préfixe"),
                   kw("Länge des Präfixes in Bit (IPv4 0 bis 32, IPv6 bis 128)", "Length of the prefix in bits (IPv4 0 to 32, IPv6 up to 128)",
                      "Longitud del prefijo en bits (IPv4 0 a 32, IPv6 hasta 128)", "Lunghezza del prefisso in bit (IPv4 da 0 a 32, IPv6 fino a 128)",
                      "Longueur du préfixe en bits (IPv4 0 à 32, IPv6 jusqu'à 128)"), value="24", fmt='"0"')
    props += prop5("SubnetName", 0, kw("Name", "Name", "Nombre", "Nome", "Nom"),
                   kw("Name des Subnetzes", "Name of the subnet", "Nombre de la subred", "Nome della sottorete", "Nom du sous-réseau"),
                   value=kw("Server", "Servers", "Servidores", "Server", "Serveurs"))
    props += prop5("Gateway", 0, kw("Gateway", "Gateway", "Puerta de enlace", "Gateway", "Passerelle"),
                   kw("Standard-Gateway im Subnetz", "Default gateway in the subnet", "Puerta de enlace predeterminada de la subred",
                      "Gateway predefinito della sottorete", "Passerelle par défaut du sous-réseau"), value='"10.0.20.1"')
    users = five_user("GWord", kw("Gateway", "Gateway", "Puerta", "Gateway", "Passerelle"), "das Wort vor dem Gateway im Band")
    gw = 'IF(STRSAME(Sheet.1!Prop.Gateway,""),""," · "&Sheet.1!User.GWord&" "&Sheet.1!Prop.Gateway)'
    heading = f'Sheet.1!Prop.Network&"/"&FORMAT(Sheet.1!Prop.Prefix,"0")&{sep("SubnetName")}&{gw}'
    return area_master("subnet", "Subnet",
                       kw("Subnetz", "Subnet", "Subred", "Sottorete", "Sous-réseau"),
                       kw("Subnetz-Bereich: ein gestrichelter Container in der Variantenfarbe Prop.Color; das Band zeigt Netz mit "
                          "Präfix, Name und Gateway aus den Shape-Daten.",
                          "Subnet area: a dashed container in the variant colour Prop.Color; the band shows network with prefix, name "
                          "and gateway from the shape data.",
                          "Área de subred: un contenedor discontinuo en el color de variante Prop.Color; la banda muestra red con "
                          "prefijo, nombre y puerta de enlace.",
                          "Area di sottorete: un contenitore tratteggiato nel colore di variante Prop.Color; la fascia mostra rete con "
                          "prefisso, nome e gateway.",
                          "Zone de sous-réseau : un conteneur tireté dans la couleur de variante Prop.Color ; le bandeau montre réseau "
                          "avec préfixe, nom et passerelle."),
                       kw("Subnetz, IP-Netz, Präfix, CIDR, Bereich, Container, Gateway",
                          "subnet, IP network, prefix, CIDR, area, container, gateway",
                          "subred, red IP, prefijo, CIDR, área, contenedor, puerta de enlace",
                          "sottorete, rete IP, prefisso, CIDR, area, contenitore, gateway",
                          "sous-réseau, réseau IP, préfixe, CIDR, zone, conteneur, passerelle"),
                       "Subnetz (SH-E13): Container wie das VLAN, gestrichelt, in Variantenfarbe 2; das Band zeigt\n"
                       "„10.0.20.0/24 · Name · Gateway 10.0.20.1“ (Präfix als Zahl, damit IPv6 geht).", heading, props,
                       dashed=True, extra_users=users, color=2)


ZONES = kw("DMZ;Intern;Gäste;Verwaltung;Server;IoT;Extern", "DMZ;Internal;Guest;Management;Servers;IoT;External",
           "DMZ;Interna;Invitados;Gestión;Servidores;IoT;Externa", "DMZ;Interna;Ospiti;Gestione;Server;IoT;Esterna",
           "DMZ;Interne;Invités;Administration;Serveurs;IoT;Externe")


def network_zone():
    props = prop5("ZoneKind", 1, kw("Art", "Kind", "Tipo", "Tipo", "Type"),
                  kw("Art der Zone: DMZ, intern, Gäste, Verwaltung, Server, IoT oder extern",
                     "Kind of the zone: DMZ, internal, guest, management, servers, IoT or external",
                     "Tipo de zona: DMZ, interna, invitados, gestión, servidores, IoT o externa",
                     "Tipo di zona: DMZ, interna, ospiti, gestione, server, IoT o esterna",
                     "Type de zone : DMZ, interne, invités, administration, serveurs, IoT ou externe"),
                  value={l: ZONES[l].split(";")[0] for l in LANGS}, fmt=ZONES)
    props += prop5("ZoneName", 0, kw("Name", "Name", "Nombre", "Nome", "Nom"),
                   kw("Name der Zone", "Name of the zone", "Nombre de la zona", "Nome della zona", "Nom de la zone"),
                   value=kw("Webdienste", "Web services", "Servicios web", "Servizi web", "Services web"))
    heading = f'Sheet.1!Prop.ZoneKind&{sep("ZoneName")}'
    return area_master("network_zone", "Network zone",
                       kw("Netzzone", "Network zone", "Zona de red", "Zona di rete", "Zone réseau"),
                       kw("Netzzone (DMZ, Gäste, Verwaltung …): ein Container in der Variantenfarbe Prop.Color; das Band zeigt Art "
                          "und Name aus den Shape-Daten.",
                          "Network zone (DMZ, guest, management …): a container in the variant colour Prop.Color; the band shows "
                          "kind and name from the shape data.",
                          "Zona de red (DMZ, invitados, gestión …): un contenedor en el color de variante Prop.Color; la banda "
                          "muestra tipo y nombre.",
                          "Zona di rete (DMZ, ospiti, gestione …): un contenitore nel colore di variante Prop.Color; la fascia mostra "
                          "tipo e nome.",
                          "Zone réseau (DMZ, invités, administration …) : un conteneur dans la couleur de variante Prop.Color ; le "
                          "bandeau montre type et nom."),
                       kw("Netzzone, Sicherheitszone, DMZ, Gästenetz, Verwaltungsnetz, Container, Firewall",
                          "network zone, security zone, DMZ, guest network, management network, container, firewall",
                          "zona de red, zona de seguridad, DMZ, red de invitados, red de gestión, contenedor, cortafuegos",
                          "zona di rete, zona di sicurezza, DMZ, rete ospiti, rete di gestione, contenitore, firewall",
                          "zone réseau, zone de sécurité, DMZ, réseau invités, réseau d'administration, conteneur, pare-feu"),
                       "Netzzone (SH-E13): Container wie das VLAN in Variantenfarbe 4 (NetLab: Ziegelrot, wie Sicherheit im\n"
                       "Symbolsatz); das Band zeigt Art (Liste) und Name.", heading, props, size=((160, 6.25), (90, 3.5)), color=4)


# ------------------------------------------------------------------------------- WLAN coverage

def wlan_coverage():
    m = Master("wlan_coverage", "WLAN coverage",
               kw("WLAN-Ausleuchtung", "WLAN coverage", "Cobertura WLAN", "Copertura WLAN", "Couverture WLAN"),
               kw("Ausleuchtung eines Access Points in echter Größe: drei Ringe (stark, gut, schwach) mit dem Radius Prop.Radius; "
                  "auf einen Grundriss legen.",
                  "Coverage of an access point in real size: three rings (strong, good, weak) of the radius Prop.Radius; "
                  "place it on a floor plan.",
                  "Cobertura de un punto de acceso a tamaño real: tres anillos (fuerte, buena, débil) de radio Prop.Radius.",
                  "Copertura di un access point in scala reale: tre anelli (forte, buona, debole) di raggio Prop.Radius.",
                  "Couverture d'un point d'accès en taille réelle : trois anneaux (fort, bon, faible) de rayon Prop.Radius."),
               kw("WLAN, Ausleuchtung, Funkabdeckung, Access Point, Reichweite, Heatmap", "WLAN, Wi-Fi, coverage, access point, range, heat map",
                  "WLAN, Wi-Fi, cobertura, punto de acceso, alcance", "WLAN, Wi-Fi, copertura, access point, portata",
                  "WLAN, Wi-Fi, couverture, point d'accès, portée"),
               comment="WLAN-Ausleuchtung (SH-E13): Gruppe in echter Größe (Masterseite 1:50); drei durchscheinende Scheiben\n"
                       "(Radius 100 %, 70 %, 45 %) im Funk-Farbton des Symbolsatzes, die Marke des Access Points in Papiergröße\n"
                       "(User.S).  Der Radius kommt aus den Shape-Daten.",
               text={l: "{fld 0}\\n{fld 1} · r = {fld 2}" for l in LANGS}, scale="1:50")
    m.cells(Width=("GUARD(Prop.Radius*2)", "GUARD(Prop.Radius*2)"), Height=("GUARD(Prop.Radius*2)", "GUARD(Prop.Radius*2)"),
            LockWidth="1", LockHeight="1", DisplayMode="1", FillPattern="0", LinePattern="0", ShdwPattern="0",
            TxtPinX="Width*0.5", TxtPinY="Height*0.5-4 mm*User.S", TxtWidth="40 mm*User.S", TxtHeight="8 mm*User.S",
            TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight", VerticalAlign="0")
    m.user([("S", "ThePage!DrawingScale/ThePage!PageScale", None, "Zeichnungseinheiten je Papiereinheit (Marke in Papiergröße)")])
    props = prop5("Name", 0, kw("Name", "Name", "Nombre", "Nome", "Nom"),
                  kw("Name des Access Points", "Name of the access point", "Nombre del punto de acceso", "Nome dell'access point",
                     "Nom du point d'accès"), value='"AP-01"')
    props += prop5("Band", 1, kw("Frequenzband", "Band", "Banda", "Banda", "Bande"),
                   kw("Frequenzband der Ausleuchtung", "Frequency band of the coverage", "Banda de frecuencia", "Banda di frequenza",
                      "Bande de fréquence"), value=kw("5 GHz", "5 GHz", "5 GHz", "5 GHz", "5 GHz"),
                   fmt=kw("2,4 GHz;5 GHz;6 GHz", "2.4 GHz;5 GHz;6 GHz", "2,4 GHz;5 GHz;6 GHz", "2,4 GHz;5 GHz;6 GHz", "2,4 GHz;5 GHz;6 GHz"))
    props += prop5("Channel", 0, kw("Kanal", "Channel", "Canal", "Canale", "Canal"),
                   kw("Funkkanal", "Radio channel", "Canal de radio", "Canale radio", "Canal radio"), value='""')
    props += prop5("Radius", 2, kw("Radius", "Radius", "Radio", "Raggio", "Rayon"),
                   kw("Reichweite bis zum schwachen Signal", "Range up to the weak signal", "Alcance hasta la señal débil",
                      "Portata fino al segnale debole", "Portée jusqu'au signal faible"), value=("8 m", "25 ft"), fmt='"0.# u"')
    m.raw("[Property]\n" + props)
    m.fields([{"value": "Prop.Name", "format": '"@"', "type": 0}, {"value": "Prop.Band", "format": '"@"', "type": 0},
              {"value": "Prop.Radius", "format": '"0.# u"', "type": 2, "unit": "m", "unit_us": "ft"}])
    m.chars([{"Size": "7 pt", "Color": INK}])
    m.paras([{"HorzAlign": "1"}])
    m.connections([("Width*0.5", "Height*0.5")])
    for name, f, trans, dash in (("Weak", 1.0, "80%", "2"), ("Good", 0.7, "75%", "2"), ("Strong", 0.45, "70%", "1")):
        t = (f"\n[Shape]\nPinX = GUARD(Sheet.1!Width*0.5)\nPinY = GUARD(Sheet.1!Height*0.5)\n"
             f"Width = GUARD(Sheet.1!Width*{n(f)})\nHeight = GUARD(Sheet.1!Height*{n(f)})\nLocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\n"
             f"FillForegnd = {RADIO}\nFillBkgnd = {RADIO}\nFillPattern = 1\nFillForegndTrans = {trans}\nFillBkgndTrans = {trans}\n"
             f"LineColor = {RADIO}\nLineWeight = 0.5 pt\nLinePattern = {dash}\nShdwPattern = 0\n"
             "\n[Geometry]\n" + ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5"))
        m.part(name, t)
    mark = (f"\n[Shape]\nPinX = GUARD(Sheet.1!Width*0.5)\nPinY = GUARD(Sheet.1!Height*0.5)\n"
            "Width = GUARD(5 mm*Sheet.1!User.S)\nHeight = GUARD(5 mm*Sheet.1!User.S)\nLocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\n"
            f"FillForegnd = {BODY}\nFillBkgnd = {BODY}\nFillPattern = 1\nLineColor = {RADIO}\nLineWeight = 1 pt\nLinePattern = 1\nShdwPattern = 0\n"
            "\n# die Marke des Access Points: Scheibe mit Punkt\n[Geometry]\n" + ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5"))
    m.part("Mark", mark)
    dot = (f"\n[Shape]\nPinX = GUARD(Sheet.1!Width*0.5)\nPinY = GUARD(Sheet.1!Height*0.5)\n"
           "Width = GUARD(2 mm*Sheet.1!User.S)\nHeight = GUARD(2 mm*Sheet.1!User.S)\nLocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\n"
           f"FillForegnd = {RADIO}\nFillBkgnd = {RADIO}\nFillPattern = 1\nLinePattern = 0\nShdwPattern = 0\n"
           "\n[Geometry]\n" + ellipse("Width*0.5", "Height*0.5", "Width*0.5", "Height*0.5"))
    m.part("Dot", dot)
    return m


# ------------------------------------------------------------------------------- port, outlet, PoE

def at_mm(pts, cx, cy, w, h, f=1.0):
    """points (mm around (cx, cy), scaled by f) as fractions of a box of w x h mm"""
    return [(W((cx + x * f) / w), H((cy + y * f) / h)) for x, y in pts]


RJ45 = [(-3.5, 3), (3.5, 3), (3.5, -2), (1.5, -2), (1.5, -3), (-1.5, -3), (-1.5, -2), (-3.5, -2)]
BOLT = [(0.4, 2.2), (-0.9, -0.1), (0.0, -0.1), (-0.5, -2.2), (0.9, 0.4), (0.0, 0.4)]


def status_fill(st):
    return f"IF({st}=1,{rgb(NET)},IF({st}=2,{rgb(AMBER)},{rgb(ALERT)}))"


# the port: 8 x 7 mm, the jack (5 x 4.3 mm) around (3.3, 4.3), the bolt right of it, the status bar under it
PW, PH, PJX, PJY = 8.0, 7.0, 3.3, 4.3


def port():
    m = Master("port", "Port", kw("Port", "Port", "Puerto", "Porta", "Port"),
               kw("Ein Port zum Setzen auf ein Gerätesymbol: Name, Ziel, VLAN, PoE und Status in den Shape-Daten; darunter Name "
                  "und Ziel, der Balken zeigt den Status, der Blitz PoE.",
                  "A port to set on a device symbol: name, destination, VLAN, PoE and status in the shape data; under it name and "
                  "destination, the bar shows the status, the bolt PoE.",
                  "Un puerto para colocar sobre un símbolo de dispositivo: nombre, destino, VLAN, PoE y estado en los datos; debajo "
                  "nombre y destino, la barra indica el estado, el rayo PoE.",
                  "Una porta da posare su un simbolo di dispositivo: nome, destinazione, VLAN, PoE e stato nei dati; sotto nome e "
                  "destinazione, la barra indica lo stato, il fulmine il PoE.",
                  "Un port à poser sur un symbole d'appareil : nom, destination, VLAN, PoE et état dans les données ; dessous nom et "
                  "destination, la barre montre l'état, l'éclair le PoE."),
               kw("Port, Anschluss, Buchse, RJ45, Schnittstelle, Portbelegung, PoE",
                  "port, connector, jack, RJ45, interface, port assignment, PoE",
                  "puerto, conector, toma, RJ45, interfaz, asignación de puertos, PoE",
                  "porta, connettore, presa, RJ45, interfaccia, assegnazione porte, PoE",
                  "port, connecteur, prise, RJ45, interface, affectation des ports, PoE"),
               comment="Port (SH-E13): Gruppe in Papiergröße (8 x 7 mm).  Das Master-Shape zeichnet die Buchse und den Blitz (PoE, sichtbar\n"
                       "mit Prop.PoE) und trägt Shape-Daten und Text (Name fett, Ziel darunter); das Teil Bar zeigt den Status in den\n"
                       "Farben der Portleisten.  Ein Verbindungspunkt in der Buchse; ein Klick nimmt den ganzen Port (SelectMode 0).",
               text={l: "{fld 0}\\n{cp 1}{fld 1}" for l in LANGS})
    m.cells(Width=L(PW, 0.32), Height=L(PH, 0.28), DisplayMode="1", SelectMode="0", FillForegnd=PORT, FillBkgnd=PORT, FillPattern="1",
            LinePattern="0", ShdwPattern="0",
            TxtPinX=W(PJX / PW), TxtPinY="0", TxtWidth="Width*3", TxtHeight="Height*1.1", TxtLocPinX="TxtWidth*0.5",
            TxtLocPinY="TxtHeight", VerticalAlign="0", LeftMargin="0 pt", RightMargin="0 pt", TopMargin="0 pt", BottomMargin="0 pt")
    m.raw("[User]\n# Index des Status (0 frei ... 3 defekt, -1 leer), in jeder der fünf Sprachen eingetragen\n"
          f"St: Value = {any_index('Prop.Status', 'Prop.Status.Format', STATUS)}\n"
          "# Index der PoE-Klasse (0 ohne)\n"
          "Pw: Value = MAX(0,LOOKUP(Prop.PoE,Prop.PoE.Format))\n")
    props = prop5("Name", 0, *PORT_LABELS["Name"], value='"Gi1/0/1"')
    props += prop5("Target", 0, *PORT_LABELS["Target"], value='""')
    props += prop5("VLAN", 0, *PORT_LABELS["VLAN"], value='""')
    props += prop5("PoE", 1, *PORT_LABELS["PoE"], value='""', fmt=POE)
    props += prop5("Status", 1, *PORT_LABELS["Status"], value='""', fmt=STATUS)
    m.raw("[Property]\n" + props)
    m.fields([{"value": "Prop.Name", "format": '"@"', "type": 0}, {"value": "Prop.Target", "format": '"@"', "type": 0}])
    m.chars([{"Size": "6 pt", "Style": "1", "Color": INK}, {"Size": "6 pt", "Color": INK}])
    m.paras([{"HorzAlign": "1"}])
    m.connections([(W(PJX / PW), H(PJY / PH))])
    m.geom(poly(at_mm(RJ45, PJX, PJY, PW, PH, 5.0 / 7.0)), noline=True, comment="die Buchse, die Rastnase unten")
    m.geom(poly(at_mm(BOLT, PJX + 3.6, PJY, PW, PH)), noline=True, noshow="User.Pw=0", comment="PoE: ein Blitz rechts der Buchse")
    bar = ("\n[Shape]\n"
           f"PinX = GUARD(Sheet.1!Width*{n(PJX / PW)})\nPinY = GUARD(Sheet.1!Height*{n(0.9 / PH)})\n"
           f"Width = GUARD(Sheet.1!Width*{n(4.0 / PW)})\nHeight = GUARD(Sheet.1!Height*{n(0.8 / PH)})\n"
           "LocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\n"
           f"FillForegnd = {status_fill('Sheet.1!User.St')}\nFillBkgnd = FillForegnd\nFillPattern = 1\nLinePattern = 0\nShdwPattern = 0\n"
           "\n# der Status als Balken unter der Buchse (frei oder leer: keiner)\n[Geometry]\nNoLine = TRUE\nNoShow = Sheet.1!User.St<1\n"
           + "".join(rect("0", "0", "Width", "Height")))
    m.part("Bar", bar)
    return m


# the data outlet: 14 x 9 mm, the jacks A (left) and B (right) low, the label window high
OW, OH, OJY = 14.0, 9.0, 2.9
OJX = (4.0, 10.0)


def data_outlet():
    m = Master("data_outlet", "Data outlet", kw("Datendose", "Data outlet", "Toma de datos", "Presa dati", "Prise réseau"),
               kw("Datendose in Papiergröße für Grundrisse mit zwei Buchsen A (links) und B (rechts): der Text zeigt die Dosennummer, "
                  "Raum und Belegung der Buchsen stehen in den Shape-Daten.",
                  "Data outlet in paper size for floor plans with two jacks A (left) and B (right): the text shows the outlet "
                  "number, room and the jacks' assignment are in the shape data.",
                  "Toma de datos a tamaño de papel para planos con dos conectores A (izquierda) y B (derecha): el texto muestra el "
                  "número de la toma, la sala y la asignación están en los datos.",
                  "Presa dati in formato carta per planimetrie con due prese A (sinistra) e B (destra): il testo mostra il numero "
                  "della presa, stanza e assegnazione sono nei dati.",
                  "Prise réseau au format papier pour les plans avec deux prises A (gauche) et B (droite) : le texte montre le "
                  "numéro de la prise, la salle et l'affectation sont dans les données."),
               kw("Datendose, Netzwerkdose, Anschlussdose, RJ45, Grundriss, Portbelegung, Verkabelung",
                  "data outlet, network outlet, wall outlet, RJ45, floor plan, port assignment, cabling",
                  "toma de datos, toma de red, RJ45, plano, asignación de puertos, cableado",
                  "presa dati, presa di rete, RJ45, planimetria, assegnazione porte, cablaggio",
                  "prise réseau, prise RJ45, prise murale, plan, affectation des ports, câblage"),
               comment="Datendose (SH-E13): Gruppe in Papiergröße (14 x 9 mm; Masterseite 1:1, auf einem Grundriss per Achterregel\n"
                       "gleich groß auf dem Papier, alles andere Anteile des Kastens).  Das Master-Shape zeichnet die Platte und das\n"
                       "Beschriftungsfeld (Prop.Outlet), das Teil Jacks die Buchsen A und B; je Buchse ein Verbindungspunkt.",
               text={l: "{fld 0}" for l in LANGS})
    m.cells(Width=L(OW, 0.56), Height=L(OH, 0.36), DisplayMode="1", SelectMode="0", FillForegnd=BODY, FillBkgnd=BODY,
            FillPattern="1", LineColor=INK, LineWeight="0.75 pt", LinePattern="1", ShdwPattern="0",
            TxtPinX="Width*0.5", TxtPinY=H(6.7 / OH), TxtWidth=W(10 / OW), TxtHeight=H(2.6 / OH), TxtLocPinX="TxtWidth*0.5",
            TxtLocPinY="TxtHeight*0.5", VerticalAlign="1", LeftMargin="0 pt", RightMargin="0 pt", TopMargin="0 pt", BottomMargin="0 pt")
    props = prop5("Outlet", 0, kw("Dose", "Outlet", "Toma", "Presa", "Prise"),
                  kw("Nummer der Dose, steht auf der Dose", "Number of the outlet, shown on it", "Número de la toma, se muestra en ella",
                     "Numero della presa, mostrato su di essa", "Numéro de la prise, affiché dessus"), value='"1.01"')
    props += prop5("Room", 0, kw("Raum", "Room", "Sala", "Stanza", "Salle"),
                   kw("Raum der Dose", "Room of the outlet", "Sala de la toma", "Stanza della presa", "Salle de la prise"), value='""')
    for j in ("A", "B"):
        side = kw("links", "left", "izquierda", "sinistra", "gauche") if j == "A" else kw("rechts", "right", "derecha", "destra", "droite")
        props += prop5(f"Port{j}", 0, kw(f"Buchse {j}", f"Jack {j}", f"Conector {j}", f"Presa {j}", f"Prise {j}"),
                       kw(f"Wohin Buchse {j} ({side['de']}) gepatcht ist, z. B. PP-A 13",
                          f"Where jack {j} ({side['en']}) is patched to, e.g. PP-A 13",
                          f"Adónde está parcheado el conector {j} ({side['es']}), p. ej. PP-A 13",
                          f"Dove è permutata la presa {j} ({side['it']}), ad es. PP-A 13",
                          f"Où est brassée la prise {j} ({side['fr']}), p. ex. PP-A 13"), value='""')
    m.raw("[Property]\n" + props)
    m.fields([{"value": "Prop.Outlet", "format": '"@"', "type": 0}])
    m.chars([{"Size": "6 pt", "Style": "1", "Color": INK}])
    m.paras([{"HorzAlign": "1"}])
    m.connections([(W(x / OW), H(OJY / OH)) for x in OJX])
    m.geom(rect("0", "0", "Width", "Height"), comment="die Platte")
    m.geom(rect(W(2 / OW), H(5.4 / OH), W(12 / OW), H(8 / OH)), nofill=True, comment="das Beschriftungsfeld")
    jacks = ("\n[Shape]\n"
             f"FillForegnd = {PORT}\nFillBkgnd = {PORT}\nFillPattern = 1\nLinePattern = 0\nShdwPattern = 0\n")
    for j, x in zip(("A", "B"), OJX):
        jacks += f"\n# Buchse {j}\n[Geometry]\nNoLine = TRUE\n" + "".join(poly(at_mm(RJ45, x, OJY, OW, OH, 0.6)))
    m.part("Jacks", jacks)
    return m


POE_CLASSES = "PoE 15 W;PoE+ 30 W;PoE++ 60 W;PoE++ 90 W"
TW, TH = 20.0, 5.0


def poe_tag():
    m = Master("poe_tag", "PoE tag", kw("PoE-Kennzeichnung", "PoE tag", "Etiqueta PoE", "Etichetta PoE", "Étiquette PoE"),
               kw("Kleine Marke für ein Gerät oder Kabel mit PoE: der Text zeigt die Klasse (802.3af, at, bt) aus der Liste der "
                  "Shape-Daten oder dem Kontextmenü.",
                  "Small tag for a device or cable with PoE: the text shows the class (802.3af, at, bt) from the list in the shape "
                  "data or the context menu.",
                  "Pequeña etiqueta para un dispositivo o cable con PoE: el texto muestra la clase (802.3af, at, bt) de la lista de "
                  "los datos o del menú contextual.",
                  "Piccola etichetta per un dispositivo o cavo con PoE: il testo mostra la classe (802.3af, at, bt) dall'elenco dei "
                  "dati o dal menu contestuale.",
                  "Petite étiquette pour un appareil ou câble PoE : le texte montre la classe (802.3af, at, bt) de la liste des "
                  "données ou du menu contextuel."),
               kw("PoE, Power over Ethernet, PoE+, PoE++, Stromversorgung, Kennzeichnung, 802.3bt",
                  "PoE, Power over Ethernet, PoE+, PoE++, power supply, tag, 802.3bt",
                  "PoE, alimentación por Ethernet, PoE+, PoE++, etiqueta, 802.3bt",
                  "PoE, alimentazione via Ethernet, PoE+, PoE++, etichetta, 802.3bt",
                  "PoE, alimentation par Ethernet, PoE+, PoE++, étiquette, 802.3bt"),
               comment="PoE-Kennzeichnung (SH-E13): Gruppe in Papiergröße (20 x 5 mm).  Das Master-Shape ist das Schild mit der\n"
                       "Klasse als Feld (die Einheit steht im Listeneintrag, nicht im Formatbild), das Teil Mark das Feld im\n"
                       "Netzwerk-Farbton mit dem Blitz als Loch.  Klasse per Shape-Daten und Kontextmenü.",
               text={l: "{fld 0}" for l in LANGS})
    m.cells(Width=L(TW, 0.8), Height=L(TH, 0.2), DisplayMode="1", SelectMode="0", FillForegnd=BODY, FillBkgnd=BODY,
            FillPattern="1", LineColor=INK, LineWeight="0.75 pt", LinePattern="1", ShdwPattern="0",
            TxtPinX="(Width+Height)*0.5", TxtPinY="Height*0.5", TxtWidth="Width-Height", TxtHeight="Height", TxtLocPinX="TxtWidth*0.5",
            TxtLocPinY="TxtHeight*0.5", VerticalAlign="1", LeftMargin="1 pt", RightMargin="1 pt", TopMargin="0 pt", BottomMargin="0 pt")
    m.user([("K", f"MAX(0,{any_index('Prop.Class', 'Prop.Class.Format', {l: POE_CLASSES for l in LANGS})})", None,
             "Index der Klasse (0 PoE 15 W ... 3 PoE++ 90 W)")])
    m.raw("[Property]\n" + prop5("Class", 1, kw("Klasse", "Class", "Clase", "Classe", "Classe"),
                                 kw("PoE-Klasse: PoE (802.3af) 15 W, PoE+ (802.3at) 30 W, PoE++ (802.3bt) 60 oder 90 W",
                                    "PoE class: PoE (802.3af) 15 W, PoE+ (802.3at) 30 W, PoE++ (802.3bt) 60 or 90 W",
                                    "Clase PoE: PoE (802.3af) 15 W, PoE+ (802.3at) 30 W, PoE++ (802.3bt) 60 o 90 W",
                                    "Classe PoE: PoE (802.3af) 15 W, PoE+ (802.3at) 30 W, PoE++ (802.3bt) 60 o 90 W",
                                    "Classe PoE : PoE (802.3af) 15 W, PoE+ (802.3at) 30 W, PoE++ (802.3bt) 60 ou 90 W"),
                                 value=q("PoE+ 30 W"), fmt=q(POE_CLASSES)))
    m.fields([{"value": "Prop.Class", "format": '"@"', "type": 0}])
    m.chars([{"Size": "6 pt", "Style": "1", "Color": INK}])
    m.paras([{"HorzAlign": "1"}])
    m.connections([("Width*0.5", "0", 0, 1), ("Width", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("0", "Height*0.5", 1, 0)])
    acts = [{"name": "Class", "menu": kw("PoE-Klasse", "PoE class", "Clase PoE", "Classe PoE", "Classe PoE")}]
    for i, c in enumerate(POE_CLASSES.split(";")):
        acts.append({"name": f"Class{i}", "action": f'SETF(GETREF(Prop.Class),"INDEX({i},Prop.Class.Format)")', "checked": f"User.K={i}",
                     "flyout": True, "menu": {l: c for l in LANGS}})
    m.actions(acts)
    m.geom(rect("0", "0", "Width", "Height"), comment="das Schild")
    mark = ("\n[Shape]\nPinX = GUARD(Sheet.1!Height*0.5)\nPinY = GUARD(Sheet.1!Height*0.5)\n"
            "Width = GUARD(Sheet.1!Height)\nHeight = GUARD(Sheet.1!Height)\nLocPinX = GUARD(Width*0.5)\nLocPinY = GUARD(Height*0.5)\n"
            f"FillForegnd = {NET}\nFillBkgnd = {NET}\nFillPattern = 1\nLineColor = {INK}\nLineWeight = 0.75 pt\nLinePattern = 1\nShdwPattern = 0\n"
            "\n# das Feld\n[Geometry]\n" + "".join(rect("0", "0", "Width", "Height")) +
            "\n# der Blitz, ein Loch im Feld (das helle Schild scheint durch)\n[Geometry]\nNoLine = TRUE\n"
            + "".join(poly(at_mm(BOLT, TH / 2, TH / 2, TH, TH, 0.85))))
    m.part("Mark", mark)
    return m


def poe_injector():
    m = Master("poe_injector", "PoE injector",
               kw("PoE-Injektor", "PoE injector", "Inyector PoE", "Iniettore PoE", "Injecteur PoE"),
               kw("PoE-Injektor: speist Strom in ein Netzwerkkabel ein, zwischen Switch ohne PoE und Endgerät (Daten rein, PoE raus).",
                  "PoE injector: feeds power into a network cable, between a switch without PoE and the device (data in, PoE out).",
                  "Inyector PoE: alimenta un cable de red entre un switch sin PoE y el dispositivo (datos entran, PoE sale).",
                  "Iniettore PoE: immette alimentazione in un cavo di rete tra uno switch senza PoE e il dispositivo (dati in, PoE out).",
                  "Injecteur PoE : alimente un câble réseau entre un commutateur sans PoE et l'appareil (données entrée, PoE sortie)."),
               kw("PoE-Injektor, Injektor, PoE, Power over Ethernet, Netzteil, Stromversorgung",
                  "PoE injector, injector, PoE, Power over Ethernet, power supply, midspan",
                  "inyector PoE, inyector, PoE, alimentación por Ethernet, fuente de alimentación",
                  "iniettore PoE, iniettore, PoE, alimentazione via Ethernet, alimentatore",
                  "injecteur PoE, injecteur, PoE, alimentation par Ethernet, bloc d'alimentation"),
               comment="PoE-Injektor (SH-E13, eigene Grafik im Stil des gemeinsamen Symbolsatzes): Kasten mit Netzkabel, Blitz im\n"
                       "Netzwerk-Farbton, zwei RJ45 (Daten rein, PoE raus); Größe, Text und Inventar wie die Geräte von JD13.",
               svg="../../symbols/network/poe_injector.svg", include="../net_common/symbol.inc, ../net_common/asset.inc")
    types = ("ShapeType: Type = 0; Invisible = TRUE; Label = \"ShapeType\"\n"
             + "".join(f"    Value.{l} = {v}\n" for l, v in kw("Netzwerk", "Network", "Red", "Rete", "Réseau").items())
             + "SubShapeType: Type = 0; Invisible = TRUE; Label = \"SubShapeType\"\n"
             + "".join(f"    Value.{l} = {v}\n" for l, v in kw("PoE-Injektor", "PoE injector", "Inyector PoE", "Iniettore PoE",
                                                                  "Injecteur PoE").items()))
    m.raw("[Property]\n" + types + prop5(
        "PoE", 1, kw("PoE-Klasse", "PoE class", "Clase PoE", "Classe PoE", "Classe PoE"),
        kw("Leistung, die der Injektor einspeist", "Power the injector feeds in", "Potencia que entrega el inyector",
           "Potenza che l'iniettore immette", "Puissance que l'injecteur fournit"), value=q("PoE+ 30 W"), fmt=q(POE_CLASSES)))
    return m


HEAD = {
    "stencil": "Network Documentation",
    "file": "net_docs",
    "name": kw("Netzwerk-Dokumentation", "Network Documentation", "Documentación de red", "Documentazione di rete", "Documentation réseau"),
    "category": "network",
    "quick": 6,
    "comment": "Netzwerk-Dokumentation (SH-E13, JD34): Patchfelder (Kupfer, LWL) und Switch mit Portbelegung, einzelner Port,\n"
               "Datendose, VLAN-, Subnetz- und Zonen-Bereiche, Kabelarten als Verbinder, WLAN-Ausleuchtung, PoE-Injektor und\n"
               "PoE-Kennzeichnung; im Stil des gemeinsamen Symbolsatzes.  Erzeugt von make_net_docs.py.",
}


def masters():
    # Schnell-Shapes: die ersten sechs
    return ([patch_panel(), access_switch(), vlan()] + cables() + [wlan_coverage()] +
            [fiber_panel(), port(), data_outlet(), subnet(), network_zone()] + more_cables() + [poe_injector(), poe_tag()])


if __name__ == "__main__":
    write_stencil(FOLDER, GEN, HEAD, masters())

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
# - Port strips (patch panel, switch): a group.  The master shape draws the face, the part Ears the
#   19-inch ears; per port a part P<k> (the jack, the port number as a field over it and the port's
#   shape data) and a part L<k> (the label: a field showing the port's Prop.Target, turned 90°, and a
#   small bar in the colour of the port's status).  The labels lie above or below the face
#   (Prop.Labels): a panel shows them above and a switch below by default, so the patch cables between
#   a panel and the switch under it cross no text.  Prop.Ports hides the ports over the count
#   (NoShow, HideText) and narrows the face; ports come in groups of six with a gap, at the same pitch
#   in panel and switch, so a switch under a panel lines its ports up with the panel's.
# - The parts' shape data cannot carry language-suffixed cells (stencils/README.md, "Gruppen aus
#   Teilen"): their labels, prompts and list entries are formulas on User cells of the master shape,
#   which carry the five languages (User.L..., User.P..., User.F...).  On dropping, the app gives the
#   master shape the current language and the parts' labels follow.
# - One connection point per port on the group, at the jack, pointing into the face from the side
#   away from the labels: cables glue to a port.
# - Cables are dynamic connectors whose kind (Prop.Kind, list and context menu) sets colour, pattern
#   and weight as JFNetworker draws its cables (src/workspace/canvas/paint.rs, cable_style): fixed
#   colours, because the colour says the kind (a justified exception like the safety colours).
# - VLAN and subnet areas are containers (JD10) with a heading band (part Heading) in the variant
#   colour Prop.Color and a light tint of it inside; the band shows ID, name and subnet from the shape
#   data.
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
}
STATUS = kw("Frei;Belegt;Reserviert;Defekt", "Free;In use;Reserved;Faulty", "Libre;Ocupado;Reservado;Averiado",
            "Libera;Occupata;Riservata;Guasta", "Libre;Occupé;Réservé;Défectueux")
POE = kw("–;PoE (15 W);PoE+ (30 W);PoE++ (60 W);PoE++ (90 W)", "–;PoE (15 W);PoE+ (30 W);PoE++ (60 W);PoE++ (90 W)",
         "–;PoE (15 W);PoE+ (30 W);PoE++ (60 W);PoE++ (90 W)", "–;PoE (15 W);PoE+ (30 W);PoE++ (60 W);PoE++ (90 W)",
         "–;PoE (15 W);PoE+ (30 W);PoE++ (60 W);PoE++ (90 W)")
SIDE = kw("Oben;Unten", "Above;Below", "Arriba;Abajo", "Sopra;Sotto", "Au-dessus;En dessous")


def port_x(k):
    """the middle of port k (1-based) from the left edge, mm"""
    return EAR + (k - 0.5) * PITCH + ((k - 1) // 6) * GAP


def xk(k):
    return L(port_x(k))


def strip_users(ports, sfp, poe):
    """the master shape's [User]: count, label side, the parts' texts"""
    s = "[User]\n"
    s += f"# die Zahl der sichtbaren Ports (Prop.Ports, 1 bis {MAXP})\n"
    s += f"N: Value = MAX(1,MIN({MAXP},ROUND(Prop.Ports,0)))\n"
    s += "# 1: Beschriftungen über der Front (Prop.Labels), sonst darunter\n"
    s += "Up: Value = IF(LOOKUP(Prop.Labels,Prop.Labels.Format)=0,1,0)\n"
    s += "# Unterkante der Front und der Beschriftungszone\n"
    s += f"F0: Value = IF(User.Up,0 mm,{n(ZONE)} mm)\n       Value.us = IF(User.Up,0 in,{n(ZONE / 25)} in)\n"
    s += f"L0: Value = IF(User.Up,{n(FACE)} mm,0 mm)\n       Value.us = IF(User.Up,{n(FACE / 25)} in,0 in)\n"
    if poe:
        s += "# die Leistung aller PoE-Ports (W)\n"
        terms = [f"Sheet.{part_sheet(k)}!User.W" for k in range(1, ports + 1)]
        s += f"PoEUsed: Value = {'+'.join(terms)}\n"
    for row in port_rows(poe):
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


def bolt(cx, cys):
    """a small lightning bolt (PoE) around (cx, cy)"""
    return shape_at(cx, cys, [(0.4, 2.2), (-0.9, -0.1), (0.0, -0.1), (-0.5, -2.2), (0.9, 0.4), (0.0, 0.4)])


def port_part(k, number, x, poe, sfp, hide, rows):
    """the part of a port: jack (or cage), its number over it, its shape data"""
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
    s += "\n[User]\n# Index des Status (0 frei ... 3 defekt, -1 leer)\n"
    s += "St: Value = LOOKUP(Prop.Status,Prop.Status.Format)\n"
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


def strip_master(file, name_u, names, prompts, keywords, comment, text, ports_default, labels_default, poe=False, sfp=0):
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
    users = strip_users(ports_default, sfp, poe)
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
    total = ports_default + sfp
    for k in range(1, MAXP + 1):
        xm, xu = xk(k)
        last = f"{n(EAR)} mm+(User.N-0.5)*{n(PITCH)} mm+INT((User.N-1)/6)*{n(GAP)} mm"
        last_us = f"{n(EAR / 25)} in+(User.N-0.5)*{n(PITCH / 25)} in+INT((User.N-1)/6)*{n(GAP / 25)} in"
        out += f"Row  X = IF(User.N<{k},{last},{xm}); Y = User.F0+IF(User.Up,4 mm,14 mm); DirX = 0; DirY = IF(User.Up,1,-1)\n"
        out += f"     X.us = IF(User.N<{k},{last_us},{xu})\n     Y.us = User.F0+IF(User.Up,0.16 in,0.56 in)\n"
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
        p = port_part(k, f"Sheet.1!Prop.FirstPort+{k - 1}", x, poe, False, hide, port_rows(poe))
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
        kw("Patchfeld, Patchpanel, Rangierfeld, Portbelegung, Verkabelung, Netzwerkdose", "patch panel, port assignment, cabling, outlet",
           "panel de parcheo, asignación de puertos, cableado", "pannello di permutazione, patch panel, porte, cablaggio",
           "panneau de brassage, affectation des ports, câblage"),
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
           "switch, conmutador, PoE, asignación de puertos, VLAN", "switch, PoE, assegnazione porte, VLAN",
           "commutateur, switch, PoE, affectation des ports, VLAN"),
        "Access-Switch (SH-E13): wie das Patchfeld, dazu PoE je Port (Blitz, Leistung in User.W) und vier SFP-Schächte;\n"
        "der Text zeigt die Summe der PoE-Leistung und das Budget.  Beschriftung standardmäßig unter der Front.",
        {l: f"Switch\\nPoE {{fld 0}} W / {{fld 1}} W" for l in LANGS}, 24, "below", poe=True, sfp=4)
    return m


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


def cable(file, name_u, kind, grade, names, prompt_kind):
    keys = [k[0] for k in KINDS]
    ki = keys.index(kind)
    names_fmt = {l: ";".join(k[4][l] for k in KINDS) for l in LANGS}
    m = Master(file, name_u, names,
               {l: prompt_kind[l] for l in LANGS},
               kw("Kabel, Kabelart, Verbinder, Verkabelung, " + names["de"], "cable, cable kind, connector, cabling, " + names["en"],
                  "cable, tipo de cable, conector, cableado, " + names["es"], "cavo, tipo di cavo, connettore, cablaggio, " + names["it"],
                  "câble, type de câble, connecteur, câblage, " + names["fr"]),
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
    m.user([("K", "MAX(0,LOOKUP(Prop.Kind,Prop.Kind.Format))", None, "die Kabelart (0 Kupfer ... 11 Funk), Prop.Kind in der Sprache der Liste")])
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
    return [
        cable("cable_copper", "Copper cable", "copper", "Cat6A",
              kw("Kupferkabel", "Copper cable", "Cable de cobre", "Cavo in rame", "Câble cuivre"),
              kw("Kupferkabel (Twisted Pair), grau; Art, Kategorie, Länge und Nummer in den Shape-Daten.",
                 "Copper cable (twisted pair), grey; kind, category, length and number in the shape data.",
                 "Cable de cobre (par trenzado), gris; tipo, categoría, longitud y número en los datos.",
                 "Cavo in rame (doppino), grigio; tipo, categoria, lunghezza e numero nei dati.",
                 "Câble cuivre (paire torsadée), gris ; type, catégorie, longueur et numéro dans les données.")),
        cable("cable_fiber_sm", "Fibre cable single-mode", "sm", "OS2",
              kw("Glasfaser Singlemode", "Fibre cable single-mode", "Fibra monomodo", "Fibra monomodale", "Fibre monomode"),
              kw("Glasfaserkabel Singlemode, ocker strichpunktiert; Art, Kategorie, Länge und Nummer in den Shape-Daten.",
                 "Single-mode fibre cable, ochre dash-dot; kind, category, length and number in the shape data.",
                 "Cable de fibra monomodo, ocre en trazo y punto; tipo, categoría, longitud y número en los datos.",
                 "Cavo in fibra monomodale, ocra tratto-punto; tipo, categoria, lunghezza e numero nei dati.",
                 "Câble fibre monomode, ocre en trait-point ; type, catégorie, longueur et numéro dans les données.")),
        cable("cable_dac", "DAC cable", "dac", "",
              kw("Direktkabel (DAC)", "DAC cable", "Cable DAC", "Cavo DAC", "Câble DAC"),
              kw("Direktkabel (DAC) zwischen SFP-Schächten, braun; Art, Länge und Nummer in den Shape-Daten.",
                 "Direct attach cable (DAC) between SFP cages, brown; kind, length and number in the shape data.",
                 "Cable de conexión directa (DAC) entre ranuras SFP, marrón; tipo, longitud y número en los datos.",
                 "Cavo a collegamento diretto (DAC) tra slot SFP, marrone; tipo, lunghezza e numero nei dati.",
                 "Câble à connexion directe (DAC) entre cages SFP, brun ; type, longueur et numéro dans les données.")),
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
                       kw("VLAN, virtuelles LAN, Bereich, Container, Netzsegment", "VLAN, virtual LAN, area, container, segment",
                          "VLAN, LAN virtual, área, contenedor", "VLAN, LAN virtuale, area, contenitore", "VLAN, réseau virtuel, zone, conteneur"),
                       "VLAN (SH-E13): Container (JD10) als Gruppe: Fläche in MSOTINT 85 der Variantenfarbe, Teil Heading mit dem\n"
                       "Band in der Variantenfarbe und ID, Name und Subnetz als Feld.", heading, props)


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


HEAD = {
    "stencil": "Network Documentation",
    "file": "net_docs",
    "name": kw("Netzwerk-Dokumentation", "Network Documentation", "Documentación de red", "Documentazione di rete", "Documentation réseau"),
    "category": "network",
    "quick": 4,
    "comment": "Netzwerk-Dokumentation (SH-E13, JD34): Patchfeld und Switch mit Portbelegung, VLAN- und Subnetz-Bereiche,\n"
               "Kabelarten als Verbinder, WLAN-Ausleuchtung; im Stil des gemeinsamen Symbolsatzes.  Erzeugt von\n"
               "make_net_docs.py.",
}


def masters():
    return [patch_panel(), access_switch(), vlan()] + cables() + [wlan_coverage()]


if __name__ == "__main__":
    write_stencil(FOLDER, GEN, HEAD, masters())

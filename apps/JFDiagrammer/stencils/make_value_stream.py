#!/usr/bin/env python3
# make_value_stream.py -- (JD36) writes the masters and stencil.txt of the value stream map stencil
# (SH-044, Lean, stencils/value_stream).  Deterministic; run it after a change here and commit what it
# writes:
#
#     python apps/JFDiagrammer/stencils/make_value_stream.py
#
# Do not edit the .master files of value_stream/ by hand.  What the stencil is (stencils/README.md,
# "Geschäftsprozess (JD36)"):
#
# - The symbols of the value stream notation as it is used (Lean, de facto; FEATURES.md F2): process box,
#   data box, inventory triangle, supplier and customer as a factory, truck, push, shipment and pull
#   arrows, information flows (manual straight, electronic as a lightning), kanban cards, supermarket,
#   kaizen burst, timeline.  Own drawings in the NetLab style.
# - Numbers are shape data shown as fields: operators, cycle and changeover time, uptime and shifts in
#   the data box, quantity at the inventory, waiting and processing time in the timeline.
# - Colours: variant colours with a meaning across the stencil (process 1, inventory 3 ochre, kaizen 4
#   brick, kanban 2 petrol, outside companies and transport 7 slate).

import bp_common as bp
from bp_common import BM, DARK, Part, T, earcto, ellipse, lineto, moveto, n, q

GEN = "make_value_stream.py"
FOLDER = "value_stream"


def kw(de, en, es, it, fr):
    return T(de, en, es, it, fr)


def num_prop(name, label, prompt, fmt='"0"', value="0"):
    return dict(name=name, type=2, label=label, prompt=prompt, format=fmt, value=value)


def lines_shape(m, fill=True):
    """outline in the connector list's line (variant colour 1), a light tint, dark text: alike in every design"""
    if m.line_style != "Connector" and m.style != "Connector":
        m.line_style = "Connector"
    for k, v in bp.LINES:
        m.cell(k, v)
    m.cells(BeginArrow="0", EndArrow="0")
    if fill:
        m.cells(FillForegnd=bp.TINT, FillBkgnd="FillForegnd", FillPattern="1")
    return m


def process():
    m = BM("process", "Process",
           T("Prozess", "Process", "Proceso", "Processo", "Processus"),
           T("Ein Prozessschritt mit seinem Namen; unten die Zahl der Bediener (Shape-Daten).",
             "A process step with its name; below it the number of operators (shape data).",
             "Un paso del proceso con su nombre; abajo el número de operarios (datos de la forma).",
             "Una fase del processo con il suo nome; sotto il numero di operatori (dati della forma).",
             "Une étape du processus avec son nom ; en bas le nombre d'opérateurs (données de la forme)."),
           kw("Prozess, Wertstrom, Fertigung, Bediener, Lean", "process, value stream, production, operators, lean",
              "proceso, flujo de valor, producción, operarios", "processo, flusso del valore, produzione, operatori",
              "processus, chaîne de valeur, production, opérateurs"),
           comment="Prozess (SH-044): ein Kasten mit dem Namen oben und unten einer Person mit der Zahl der Bediener\n"
                   "(Prop.Operators, Feld); Kopf und Fuß als zwei Flächen mit Fuge.  Die Person nimmt die Linienfarbe (Teil Ink).",
           text=T("Prozess", "Process", "Proceso", "Processo", "Processus"))
    bp.box(m, 32, 24, 1.25, 1.0)
    bp.text_block(m, 0, 0.5, 1, 1)
    m.cells(ObjType="1", SelectMode="0")
    m.u("msvShapeCategories", q("ValueStream;Process"))
    m.prop(**num_prop("Operators", T("Bediener", "Operators", "Operarios", "Operatori", "Opérateurs"),
                      T("Zahl der Bediener des Prozesses", "Number of operators of the process", "Número de operarios del proceso",
                        "Numero di operatori del processo", "Nombre d'opérateurs du processus"), value="1"))
    b = Part("Body")
    b.geom(bp.poly([("0", "Height*0.5+0.5 mm"), ("Width", "Height*0.5+0.5 mm"), ("Width", "Height"), ("0", "Height")]))
    b.geom(bp.poly([("0", "0"), ("Width", "0"), ("Width", "Height*0.5-0.5 mm"), ("0", "Height*0.5-0.5 mm")]))
    m.add(b)
    ink = Part("Ink", text=bp.same("{fld 0}"))
    ink.cells(bp.INK)
    ink.cells([("HideText", "Sheet.1!Prop.Operators<=0"), ("TxtPinX", "Width*0.62"),
               ("TxtPinY", "Height*0.25"), ("TxtWidth", "Width*0.3"), ("TxtHeight", "Height*0.4"), ("TxtLocPinX", "TxtWidth*0.5"),
               ("TxtLocPinY", "TxtHeight*0.5")])
    ink.fields([{"value": "Sheet.1!Prop.Operators", "format": '"0"', "type": 2}])
    ink.raw("[Paragraph]\nRow  HorzAlign = 0")
    ink.geom([ellipse("Width*0.4", "Height*0.34", "Height*0.07", "Height*0.07")], noshow="Sheet.1!Prop.Operators<=0", comment="die Person")
    ink.geom([moveto("Width*0.4-Height*0.13", "Height*0.08"), lineto("Width*0.4+Height*0.13", "Height*0.08"),
              bp.arcto("Width*0.4-Height*0.13", "Height*0.08", "Height*0.13")],
             noshow="Sheet.1!Prop.Operators<=0")
    m.add(ink)
    m.conn(bp.conn4())
    return m


def data_box():
    m = BM("data_box", "Data box",
           T("Datenkasten", "Data box", "Cuadro de datos", "Riquadro dati", "Boîte de données"),
           T("Kennzahlen eines Prozesses: Zykluszeit, Rüstzeit, Verfügbarkeit und Schichten aus den Shape-Daten.",
             "Figures of a process: cycle time, changeover time, uptime and shifts from the shape data.",
             "Indicadores de un proceso: tiempo de ciclo, de preparación, disponibilidad y turnos de los datos de la forma.",
             "Indicatori di un processo: tempo ciclo, di setup, disponibilità e turni dai dati della forma.",
             "Indicateurs d'un processus : temps de cycle, de changement, disponibilité et équipes des données."),
           kw("Datenkasten, Kennzahlen, Zykluszeit, Rüstzeit, Verfügbarkeit, Wertstrom", "data box, figures, cycle time, changeover, uptime, value stream",
              "cuadro de datos, tiempo de ciclo, preparación, disponibilidad", "riquadro dati, tempo ciclo, setup, disponibilità",
              "boîte de données, temps de cycle, changement, disponibilité"),
           comment="Datenkasten (SH-044): vier Zeilen aus Feldern auf die Shape-Daten (CycleTime s, ChangeoverTime min, Uptime %, Shifts);\n"
                   "Umriss und Schrift aus der Verbinder-Liste, helle Tönung.",
           text=T("ZZ = {fld 0} s\nRZ = {fld 1} min\nVerfügb. = {fld 2} %\n{fld 3} Schichten",
                  "C/T = {fld 0} s\nC/O = {fld 1} min\nUptime = {fld 2} %\n{fld 3} shifts",
                  "TC = {fld 0} s\nTP = {fld 1} min\nDisp. = {fld 2} %\n{fld 3} turnos",
                  "TC = {fld 0} s\nTS = {fld 1} min\nDisp. = {fld 2} %\n{fld 3} turni",
                  "TC = {fld 0} s\nTCh = {fld 1} min\nDispo. = {fld 2} %\n{fld 3} équipes"))
    bp.box(m, 36, 24, 1.4, 0.96)
    lines_shape(m)
    bp.text_block(m, 0.06, 0, 1, 1)
    m.cell("ObjType", "4")
    m.raw("[Paragraph]\nRow  HorzAlign = 0")
    m.u("msvShapeCategories", q("ValueStream;Data"))
    for name, lab, pr, fmt in (("CycleTime", T("Zykluszeit (s)", "Cycle time (s)", "Tiempo de ciclo (s)", "Tempo ciclo (s)", "Temps de cycle (s)"),
                                T("Zeit je Teil in Sekunden", "Time per part in seconds", "Tiempo por pieza en segundos", "Tempo per pezzo in secondi",
                                  "Temps par pièce en secondes"), '"0"'),
                               ("ChangeoverTime", T("Rüstzeit (min)", "Changeover time (min)", "Tiempo de preparación (min)", "Tempo di setup (min)",
                                                    "Temps de changement (min)"),
                                T("Zeit für einen Wechsel in Minuten", "Time for a changeover in minutes", "Tiempo de un cambio en minutos",
                                  "Tempo di un cambio in minuti", "Temps d'un changement en minutes"), '"0"'),
                               ("Uptime", T("Verfügbarkeit (%)", "Uptime (%)", "Disponibilidad (%)", "Disponibilità (%)", "Disponibilité (%)"),
                                T("Anteil der Zeit, in der die Anlage läuft", "Share of the time the equipment runs", "Parte del tiempo que funciona el equipo",
                                  "Quota del tempo in cui l'impianto funziona", "Part du temps où l'équipement fonctionne"), '"0"'),
                               ("Shifts", T("Schichten", "Shifts", "Turnos", "Turni", "Équipes"),
                                T("Zahl der Schichten am Tag", "Number of shifts per day", "Número de turnos al día", "Numero di turni al giorno",
                                  "Nombre d'équipes par jour"), '"0"')):
        m.prop(**num_prop(name, lab, pr, fmt))
    m.fields([{"value": f"Prop.{x}", "format": '"0"', "type": 2} for x in ("CycleTime", "ChangeoverTime", "Uptime", "Shifts")])
    m.geom(bp.rect("0", "0", "Width", "Height"))
    m.conn(bp.conn4())
    return m


def inventory():
    m = BM("inventory", "Inventory",
           T("Bestand", "Inventory", "Inventario", "Scorte", "Stock"),
           T("Bestand zwischen zwei Prozessen; darunter die Menge aus den Shape-Daten.",
             "Inventory between two processes; below it the quantity from the shape data.",
             "Inventario entre dos procesos; debajo la cantidad de los datos de la forma.",
             "Scorte tra due processi; sotto la quantità dai dati della forma.",
             "Stock entre deux processus ; en dessous la quantité des données de la forme."),
           kw("Bestand, Lager, Puffer, Menge, Wertstrom", "inventory, stock, buffer, quantity, value stream", "inventario, existencias, cantidad",
              "scorte, magazzino, quantità", "stock, inventaire, quantité"),
           comment="Bestand (SH-044): ein Dreieck in Ocker (Variantenfarbe 3) mit einem I (Teil Ink), die Menge darunter (Feld).",
           text=T("{fld 0} Stück", "{fld 0} pcs", "{fld 0} uds.", "{fld 0} pz.", "{fld 0} pcs"), line_style="Connector")
    bp.box(m, 14, 12, 0.56, 0.48)
    bp.text_below(m)
    m.cells(QuickStyleLineMatrix="100", ObjType="1", SelectMode="0")
    m.u("msvShapeCategories", q("ValueStream;Inventory"))
    m.prop(**num_prop("Quantity", T("Menge", "Quantity", "Cantidad", "Quantità", "Quantité"),
                      T("Teile im Bestand", "Parts in stock", "Piezas en inventario", "Pezzi in scorta", "Pièces en stock")))
    m.fields([{"value": "Prop.Quantity", "format": '"0"', "type": 2}])
    b = Part("Body").cells([("QuickStyleFillColor", "102"), ("QuickStyleLineColor", "102")])
    b.geom(bp.fpoly([(0, 0), (1, 0), (0.5, 1)]))
    ink = Part("Ink").cells(bp.INK)
    ink.geom(bp.fpoly([(0.45, 0.16), (0.55, 0.16), (0.55, 0.62), (0.45, 0.62)]))
    m.add(b).add(ink)
    m.conn([("Width*0.5", "0", 0, 1), ("Width*0.75", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("Width*0.25", "Height*0.5", 1, 0)])
    return m


def factory():
    m = BM("customer_supplier", "Customer/supplier",
           T("Kunde/Lieferant", "Customer/supplier", "Cliente/proveedor", "Cliente/fornitore", "Client/fournisseur"),
           T("Ein Unternehmen außerhalb des Wertstroms: Lieferant links, Kunde rechts.",
             "A company outside the value stream: supplier on the left, customer on the right.",
             "Una empresa fuera del flujo de valor: proveedor a la izquierda, cliente a la derecha.",
             "Un'azienda fuori dal flusso del valore: fornitore a sinistra, cliente a destra.",
             "Une entreprise hors de la chaîne de valeur : fournisseur à gauche, client à droite."),
           kw("Kunde, Lieferant, Fabrik, Unternehmen, Wertstrom", "customer, supplier, factory, company, value stream",
              "cliente, proveedor, fábrica", "cliente, fornitore, fabbrica", "client, fournisseur, usine"),
           comment="Kunde/Lieferant (SH-044): ein Werk mit Sheddach (drei Zacken) in Schiefer (Variantenfarbe 7), der Name darin.",
           text=T("Lieferant", "Supplier", "Proveedor", "Fornitore", "Fournisseur"))
    bp.box(m, 32, 20, 1.25, 0.8)
    m.cells(QuickStyleFillColor="106", QuickStyleLineColor="106", ObjType="1")
    bp.text_block(m, 0, 0, 1, 0.6)
    m.u("msvShapeCategories", q("ValueStream;Outside"))
    m.geom(bp.fpoly([(0, 0), (1, 0), (1, 0.6), (0.667, 1), (0.667, 0.6), (0.333, 1), (0.333, 0.6), (0, 1)]))
    m.conn([("Width*0.5", "0", 0, 1), ("Width", "Height*0.3", -1, 0), ("Width*0.5", "Height*0.6", 0, -1), ("0", "Height*0.3", 1, 0)])
    return m


def control():
    m = BM("production_control", "Production control",
           T("Produktionssteuerung", "Production control", "Control de producción", "Controllo della produzione", "Contrôle de production"),
           T("Die Planung und Steuerung der Produktion; Informationen laufen von hier zu den Prozessen.",
             "Planning and control of production; information flows from here to the processes.",
             "Planificación y control de la producción; la información fluye desde aquí a los procesos.",
             "Pianificazione e controllo della produzione; le informazioni vanno da qui ai processi.",
             "Planification et contrôle de la production ; l'information part d'ici vers les processus."),
           kw("Produktionssteuerung, Planung, PPS, ERP, Wertstrom", "production control, planning, MRP, ERP, value stream",
              "control de producción, planificación", "controllo della produzione, pianificazione", "contrôle de production, planification"),
           comment="Produktionssteuerung (SH-044): ein Kasten (Formatvorlage Normal) mit dem Namen.",
           text=T("Produktionssteuerung", "Production control", "Control de producción", "Controllo produzione", "Contrôle de production"))
    bp.box(m, 45, 16, 1.8, 0.64)
    m.cells(ObjType="1")
    bp.text_block(m)
    m.u("msvShapeCategories", q("ValueStream;Control"))
    m.geom(bp.rect("0", "0", "Width", "Height"))
    m.conn(bp.conn4())
    return m


def one_d(m, length=(30, 1.2), thick=(8, 0.32)):
    """a straight 1-D master from (0, t/2) to (length, t/2), t thick"""
    L, Lu = length
    t, tu = thick
    # the ends half the thickness above 0 (at least 2.5 mm: a line needs a page that is not empty)
    y, yu = max(t / 2, 2.5), max(tu / 2, 0.1)
    m.cell("BeginX", "0 mm", "0 in").cell("BeginY", f"{n(y)} mm", f"{n(yu)} in")
    m.cell("EndX", f"{n(L)} mm", f"{n(Lu)} in").cell("EndY", f"{n(y)} mm", f"{n(yu)} in")
    m.cell("Height", f"{n(t)} mm", f"{n(tu)} in")
    return m


def info_arrow(file, nameu, names, prompts, keywords, comment, zigzag):
    m = BM(file, nameu, names, prompts, keywords, comment=comment, style="Connector")
    one_d(m, (40, 1.6), (8, 0.32) if zigzag else (0, 0))
    for k, v in bp.LINES:
        m.cell(k, v)
    m.cells(BeginArrow="0", EndArrow="13", ObjType="4")
    m.cell("TxtWidth", "30 mm", "1.2 in").cell("TxtHeight", "8 mm", "0.32 in")
    m.cells(TxtPinX="Width*0.5", TxtPinY="Height*0.5+4 mm", TxtLocPinX="TxtWidth*0.5", TxtLocPinY="TxtHeight*0.5")
    if zigzag:
        m.geom([moveto("0", "Height*0.5"), lineto("Width*0.42", "Height*0.5"), lineto("Width*0.5", "Height"),
                lineto("Width*0.5", "0"), lineto("Width*0.58", "Height*0.5"), lineto("Width", "Height*0.5")], nofill=True)
    else:
        m.geom([moveto("0", "Height*0.5"), lineto("Width", "Height*0.5")], nofill=True)
    return m


def push_arrow():
    m = BM("push_arrow", "Push arrow",
           T("Schiebepfeil", "Push arrow", "Flecha de empuje", "Freccia di spinta", "Flèche de poussée"),
           T("Material, das der Prozess weiterschiebt, ohne Bedarf des nächsten (Push); die Enden ziehen.",
             "Material the process pushes on without demand from the next one (push); drag the ends.",
             "Material que el proceso empuja sin demanda del siguiente (push); arrastre los extremos.",
             "Materiale che il processo spinge senza richiesta del successivo (push); trascina le estremità.",
             "Matériel que le processus pousse sans demande du suivant (push) ; faites glisser les extrémités."),
           kw("Schiebepfeil, Push, Materialfluss, gestreift, Wertstrom", "push arrow, push, material flow, striped, value stream",
              "flecha de empuje, push, flujo de material", "freccia di spinta, push, flusso di materiale", "flèche de poussée, push, flux de matières"),
           comment="Schiebepfeil (SH-044): ein breiter Pfeil in Dark des Designs, der Schaft gestreift: die hellen Streifen sind Löcher\n"
                   "(Gerade-Ungerade-Regel), so ist er in jedem Design schwarz-weiß.  Die Streifen sind gleich breit (etwa 2 mm),\n"
                   "ihre Zahl folgt der Länge (bis 30; die übrigen Abschnitte NoShow).")
    one_d(m, (40, 1.6), (8, 0.32))
    m.cells(LinePattern="0", FillForegnd=DARK, FillBkgnd="FillForegnd", FillPattern="1", ObjType="4")
    m.u("HL", "MIN(Width*0.4,Height*0.9)", None, "die Länge der Spitze, die Zahl der hellen Streifen und ihre Breite (der Schaft\n"
        "# endet mit einem dunklen Streifen)")
    m.u("K", "MAX(1,MIN(30,INT((Width-User.HL)/(4 mm))))", "MAX(1,MIN(30,INT((Width-User.HL)/(0.16 in))))")
    m.u("S", "(Width-User.HL)/(2*User.K+1)")
    m.geom(bp.poly([("0", "Height*0.22"), ("Width-User.HL", "Height*0.22"), ("Width-User.HL", "0"), ("Width", "Height*0.5"),
                    ("Width-User.HL", "Height"), ("Width-User.HL", "Height*0.78"), ("0", "Height*0.78")]))
    for k in range(30):
        a, b = f"User.S*{2 * k + 1}", f"User.S*{2 * k + 2}"
        m.geom(bp.poly([(a, "Height*0.22"), (b, "Height*0.22"), (b, "Height*0.78"), (a, "Height*0.78")]),
               noshow=f"{k}>=User.K" if k else None)
    return m


def shipment_arrow():
    m = BM("shipment_arrow", "Shipment arrow",
           T("Versandpfeil", "Shipment arrow", "Flecha de envío", "Freccia di spedizione", "Flèche d'expédition"),
           T("Lieferung von Rohmaterial oder Fertigware von oder zu einem Unternehmen; die Enden ziehen.",
             "Delivery of raw material or finished goods from or to a company; drag the ends.",
             "Entrega de materia prima o producto terminado desde o hacia una empresa; arrastre los extremos.",
             "Consegna di materia prima o prodotti finiti da o verso un'azienda; trascina le estremità.",
             "Livraison de matière première ou de produits finis depuis ou vers une entreprise ; faites glisser les extrémités."),
           kw("Versandpfeil, Lieferung, Versand, Wareneingang, Wertstrom", "shipment arrow, delivery, shipping, receiving, value stream",
              "flecha de envío, entrega, expedición", "freccia di spedizione, consegna, spedizione", "flèche d'expédition, livraison, expédition"),
           comment="Versandpfeil (SH-044): ein breiter hohler Pfeil, Umriss aus der Verbinder-Liste, helle Tönung.",
           line_style="Connector")
    one_d(m, (40, 1.6), (10, 0.4))
    lines_shape(m)
    m.cell("ObjType", "4")
    m.u("HL", "MIN(Width*0.4,Height*1.1)", None, "die Länge der Spitze")
    m.geom(bp.poly([("0", "Height*0.25"), ("Width-User.HL", "Height*0.25"), ("Width-User.HL", "0"), ("Width", "Height*0.5"),
                    ("Width-User.HL", "Height"), ("Width-User.HL", "Height*0.75"), ("0", "Height*0.75")]))
    return m


def truck():
    m = BM("truck", "Truck shipment",
           T("Lkw-Lieferung", "Truck shipment", "Envío en camión", "Spedizione su camion", "Livraison par camion"),
           T("Lieferung per Lkw; darunter, wie oft geliefert wird.", "Delivery by truck; below it how often.",
             "Entrega en camión; debajo, con qué frecuencia.", "Consegna su camion; sotto, con quale frequenza.",
             "Livraison par camion ; en dessous, à quelle fréquence."),
           kw("Lkw, Lieferung, Transport, Häufigkeit, Wertstrom", "truck, delivery, transport, frequency, value stream",
              "camión, entrega, transporte", "camion, consegna, trasporto", "camion, livraison, transport"),
           comment="Lkw-Lieferung (SH-044): Koffer und Fahrerhaus in Schiefer (Variantenfarbe 7), Fenster und Räder als Löcher;\n"
                   "der Text (die Häufigkeit) darunter.",
           text=T("1 × täglich", "1 × daily", "1 × al día", "1 × al giorno", "1 × par jour"), line_style="Connector")
    bp.box(m, 20, 12, 0.8, 0.48)
    bp.text_below(m)
    m.cells(QuickStyleLineMatrix="100", ObjType="1", SelectMode="0")
    m.u("msvShapeCategories", q("ValueStream;Transport"))
    b = Part("Body").cells([("QuickStyleFillColor", "106"), ("QuickStyleLineColor", "106")])
    b.geom(bp.fpoly([(0, 0.3), (0.64, 0.3), (0.64, 1), (0, 1)]), comment="der Koffer")
    b.geom(bp.fpoly([(0.68, 0.3), (1, 0.3), (1, 0.55), (0.9, 0.76), (0.68, 0.76)]), comment="das Fahrerhaus")
    b.geom(bp.fpoly([(0.74, 0.52), (0.9, 0.52), (0.86, 0.66), (0.74, 0.66)]), comment="das Fenster (Loch)")
    b.geom([ellipse("Width*0.18", "Height*0.14", "Height*0.14", "Height*0.14")], comment="die Räder")
    b.geom([ellipse("Width*0.82", "Height*0.14", "Height*0.14", "Height*0.14")])
    m.add(b)
    m.conn(bp.conn4())
    return m


def supermarket():
    m = BM("supermarket", "Supermarket",
           T("Supermarkt", "Supermarket", "Supermercado", "Supermercato", "Supermarché"),
           T("Ein kleiner Bestand mit festem Platz, aus dem der nächste Prozess entnimmt (Ziehen).",
             "A small stock with a fixed place from which the next process takes (pull).",
             "Un pequeño inventario con lugar fijo del que toma el proceso siguiente (pull).",
             "Una piccola scorta con posto fisso da cui preleva il processo successivo (pull).",
             "Un petit stock à emplacement fixe dans lequel le processus suivant prélève (pull)."),
           kw("Supermarkt, Pufferlager, Ziehen, Pull, Kanban, Wertstrom", "supermarket, buffer, pull, kanban, value stream",
              "supermercado, almacén, pull, kanban", "supermercato, buffer, pull, kanban", "supermarché, tampon, pull, kanban"),
           comment="Supermarkt (SH-044): ein Regal mit drei Fächern, nach links offen, in Dark des Designs.",
           text=T("Supermarkt", "Supermarket", "Supermercado", "Supermercato", "Supermarché"), line_style="Connector")
    bp.box(m, 14, 14, 0.56, 0.56)
    bp.text_below(m)
    m.cells(LinePattern="0", FillForegnd=DARK, FillBkgnd="FillForegnd", FillPattern="1", ObjType="1")
    m.u("msvShapeCategories", q("ValueStream;Supermarket"))
    t = "1.2 mm"
    pts = [("0", "0"), ("Width", "0"), ("Width", "Height"), ("0", "Height"), ("0", f"Height-{t}"), (f"Width-{t}", f"Height-{t}"),
           (f"Width-{t}", f"Height*0.6667+{t}*0.5"), ("0", f"Height*0.6667+{t}*0.5"), ("0", f"Height*0.6667-{t}*0.5"),
           (f"Width-{t}", f"Height*0.6667-{t}*0.5"), (f"Width-{t}", f"Height*0.3333+{t}*0.5"), ("0", f"Height*0.3333+{t}*0.5"),
           ("0", f"Height*0.3333-{t}*0.5"), (f"Width-{t}", f"Height*0.3333-{t}*0.5"), (f"Width-{t}", t), ("0", t)]
    m.geom(bp.poly(pts))
    m.conn(bp.conn4())
    return m


def kaizen():
    import math
    m = BM("kaizen_burst", "Kaizen burst",
           T("Kaizen-Blitz", "Kaizen burst", "Explosión kaizen", "Esplosione kaizen", "Éclair kaizen"),
           T("Markiert, wo der Wertstrom verbessert werden soll; die Maßnahme steht darin.",
             "Marks where the value stream is to be improved; the measure goes inside.",
             "Marca dónde mejorar el flujo de valor; la medida va dentro.",
             "Segna dove migliorare il flusso del valore; la misura va all'interno.",
             "Marque où améliorer la chaîne de valeur ; la mesure figure à l'intérieur."),
           kw("Kaizen, Verbesserung, Blitz, Stern, Maßnahme, Wertstrom", "kaizen, improvement, burst, star, measure, value stream",
              "kaizen, mejora, explosión", "kaizen, miglioramento, esplosione", "kaizen, amélioration, éclair"),
           comment="Kaizen-Blitz (SH-044): ein Stern mit zwölf unregelmäßigen Zacken in Ziegelrot (Variantenfarbe 4), der Text darin.",
           text=T("Kaizen", "Kaizen", "Kaizen", "Kaizen", "Kaizen"))
    bp.box(m, 30, 20, 1.2, 0.8)
    m.cells(QuickStyleFillColor="103", QuickStyleLineColor="103", ObjType="1")
    bp.text_block(m, 0.22, 0.25, 0.78, 0.75)
    pts = []
    outer = [1.0, 0.86, 0.97, 0.9, 1.0, 0.84, 0.95, 0.88, 1.0, 0.86, 0.94, 0.9]
    for k in range(24):
        a = math.pi / 2 + 2 * math.pi * k / 24
        r = outer[k // 2] if k % 2 == 0 else 0.66
        pts.append((0.5 + 0.5 * r * math.cos(a), 0.5 + 0.5 * r * math.sin(a)))
    m.geom(bp.fpoly(pts))
    m.conn(bp.conn4())
    return m


def kanban(file, nameu, names, prompts, keywords, comment, text, extra=None, colour="101", stacked=False):
    """a kanban card with its upper right corner cut off, in variant colour `colour` (production 2 petrol,
    withdrawal 3 ochre); stacked: a second card behind it (a batch), shown as the strip that shows with a
    gap (designs without shape lines)"""
    m = BM(file, nameu, names, prompts, keywords, comment=comment, text=text)
    bp.box(m, 24 if not stacked else 27, 12 if not stacked else 15, 0.96 if not stacked else 1.08, 0.48 if not stacked else 0.6)
    m.cells(QuickStyleFillColor=colour, QuickStyleLineColor=colour, ObjType="1")
    m.u("msvShapeCategories", q("ValueStream;Kanban"))
    if stacked:
        m.u("D", "3 mm", "0.12 in", "der Versatz der Karte dahinter und die Fuge")
        m.u("G", "0.8 mm", "0.03 in")
        w, h = "(Width-User.D)", "(Height-User.D)"
        m.cells(TxtWidth=f"{w}*0.84", TxtHeight=h, TxtPinX=f"{w}*0.42", TxtPinY=f"{h}*0.5", TxtLocPinX="TxtWidth*0.5",
                TxtLocPinY="TxtHeight*0.5")
        m.geom(bp.poly([(f"{w}+User.G", "User.D"), ("Width", "User.D"), ("Width", f"User.D+{h}*0.62"), (f"Width-{w}*0.2", "Height"),
                        ("User.D", "Height"), ("User.D", f"{h}+User.G"), (f"{w}*0.8+User.G", f"{h}+User.G"),
                        (f"{w}+User.G", f"{h}*0.62+User.G")]), comment="die Karte dahinter: der Streifen, der zu sehen ist")
        m.geom(bp.poly([("0", "0"), (w, "0"), (w, f"{h}*0.62"), (f"{w}*0.8", h), ("0", h)]), comment="die Karte vorn")
    else:
        bp.text_block(m, 0, 0, 0.9, 1)
        m.geom(bp.fpoly([(0, 0), (1, 0), (1, 0.62), (0.84, 1), (0, 1)]))
    if extra:
        extra(m)
    m.conn(bp.conn4())
    return m


def kanbans():
    """the kanban cards: production and withdrawal, single and for batches, and the signal kanban"""
    ms = []
    wd = dict(colour="102")
    ms.append(kanban("withdrawal_kanban", "Withdrawal kanban",
                     T("Entnahmekanban", "Withdrawal kanban", "Kanban de retirada", "Kanban di prelievo", "Kanban de retrait"),
                     T("Eine Karte, mit der ein Prozess Material aus dem Supermarkt holt.",
                       "A card with which a process takes material from the supermarket.",
                       "Una tarjeta con la que un proceso retira material del supermercado.",
                       "Una scheda con cui un processo preleva materiale dal supermercato.",
                       "Une carte avec laquelle un processus retire du matériel du supermarché."),
                     kw("Kanban, Entnahme, Karte, Ziehen, Wertstrom", "kanban, withdrawal, card, pull, value stream", "kanban, retirada, tarjeta",
                        "kanban, prelievo, scheda", "kanban, retrait, carte"),
                     "Entnahmekanban (SH-044): eine Karte mit abgeschrägter Ecke in Ocker (Variantenfarbe 3).",
                     T("Entnahme", "Withdrawal", "Retirada", "Prelievo", "Retrait"), **wd))
    ms.append(kanban("batch_kanban", "Batch kanban",
                     T("Produktionskanban (Los)", "Batch production kanban", "Kanban de producción por lotes", "Kanban di produzione a lotti",
                       "Kanban de production par lots"),
                     T("Kanbankarten, die gesammelt ein Los auslösen.", "Kanban cards that trigger a batch when collected.",
                       "Tarjetas kanban que lanzan un lote al juntarse.", "Schede kanban che avviano un lotto quando raccolte.",
                       "Cartes kanban qui déclenchent un lot une fois réunies."),
                     kw("Kanban, Los, Batch, Produktion, Wertstrom", "kanban, batch, lot, production, value stream", "kanban, lote, producción",
                        "kanban, lotto, produzione", "kanban, lot, production"),
                     "Produktionskanban für Lose (SH-044, in Visio „Batchkanban“): zwei Karten in Petrol hintereinander, die hintere\n"
                     "als sichtbarer Streifen mit Fuge.",
                     T("Los", "Batch", "Lote", "Lotto", "Lot"), stacked=True))
    ms.append(kanban("batch_withdrawal", "Batch withdrawal kanban",
                     T("Entnahmekanban (Los)", "Batch withdrawal kanban", "Kanban de retirada por lotes", "Kanban di prelievo a lotti",
                       "Kanban de retrait par lots"),
                     T("Entnahmekarten, die gesammelt ein Los holen.", "Withdrawal cards that fetch a batch when collected.",
                       "Tarjetas de retirada que recogen un lote al juntarse.", "Schede di prelievo che prelevano un lotto quando raccolte.",
                       "Cartes de retrait qui retirent un lot une fois réunies."),
                     kw("Kanban, Entnahme, Los, Batch, Wertstrom", "kanban, withdrawal, batch, lot, value stream", "kanban, retirada, lote",
                        "kanban, prelievo, lotto", "kanban, retrait, lot"),
                     "Entnahmekanban für Lose (SH-044, in Visio „Batchentnahme“): zwei Karten in Ocker hintereinander.",
                     T("Los", "Batch", "Lote", "Lotto", "Lot"), stacked=True, **wd))
    m = BM("signal_kanban", "Signal kanban",
           T("Signalkanban", "Signal kanban", "Kanban de señal", "Kanban di segnale", "Kanban signal"),
           T("Ein Signal, das ein Los auslöst, wenn der Bestand den Meldepunkt erreicht.",
             "A signal that triggers a batch when the stock reaches the reorder point.",
             "Una señal que lanza un lote cuando el inventario llega al punto de pedido.",
             "Un segnale che avvia un lotto quando la scorta raggiunge il punto di riordino.",
             "Un signal qui déclenche un lot quand le stock atteint le point de commande."),
           kw("Signalkanban, Dreieck, Meldepunkt, Los, Wertstrom", "signal kanban, triangle, reorder point, batch, value stream",
              "kanban de señal, triángulo, punto de pedido", "kanban di segnale, triangolo, punto di riordino",
              "kanban signal, triangle, point de commande"),
           comment="Signalkanban (SH-044): ein Dreieck mit der Spitze nach unten in Ziegelrot (Variantenfarbe 4), der Text darin.",
           text=T("Signal", "Signal", "Señal", "Segnale", "Signal"))
    bp.box(m, 22, 15, 0.88, 0.6)
    m.cells(QuickStyleFillColor="103", QuickStyleLineColor="103", ObjType="1")
    bp.text_block(m, 0.1, 0.5, 0.9, 1)
    m.u("msvShapeCategories", q("ValueStream;Kanban"))
    m.geom(bp.fpoly([(0, 1), (1, 1), (0.5, 0)]))
    m.conn([("Width*0.5", "0", 0, 1), ("Width*0.75", "Height*0.5", -1, 0), ("Width*0.5", "Height", 0, -1), ("Width*0.25", "Height*0.5", 1, 0)])
    ms.append(m)
    return ms


def kanban_post():
    m = BM("kanban_post", "Kanban post",
           T("Kanbanpost", "Kanban post", "Buzón kanban", "Cassetta kanban", "Boîte aux lettres kanban"),
           T("Die Sammelstelle, an der Kanbankarten abgegeben und abgeholt werden.", "The place where kanban cards are dropped and collected.",
             "El lugar donde se dejan y recogen las tarjetas kanban.", "Il punto in cui le schede kanban vengono depositate e ritirate.",
             "L'endroit où les cartes kanban sont déposées et relevées."),
           kw("Kanbanpost, Sammelstelle, Briefkasten, Karten, Wertstrom", "kanban post, collection point, mailbox, cards, value stream",
              "buzón, kanban, tarjetas", "cassetta, kanban, schede", "boîte, kanban, cartes"),
           comment="Kanbanpost (SH-044): ein Kasten mit Einwurfschlitz (Loch) auf einem Pfosten, Text darunter (eigene Darstellung).",
           text=T("Kanbanpost", "Kanban post", "Buzón kanban", "Cassetta kanban", "Boîte kanban"), line_style="Connector")
    bp.box(m, 14, 16, 0.56, 0.64)
    bp.text_below(m)
    m.cells(QuickStyleLineMatrix="100", ObjType="1")
    m.u("msvShapeCategories", q("ValueStream;Kanban"))
    m.geom(bp.fpoly([(0.42, 0), (0.58, 0), (0.58, 0.45), (1, 0.45), (1, 1), (0, 1), (0, 0.45), (0.42, 0.45)]))
    m.geom(bp.fpoly([(0.2, 0.72), (0.8, 0.72), (0.8, 0.8), (0.2, 0.8)]), comment="der Schlitz (Loch)")
    m.conn(bp.conn4())
    return m


def leveling_box():
    m = BM("load_leveling_box", "Load leveling box",
           T("Ausgleichskasten", "Load leveling box", "Caja de nivelación", "Scatola di livellamento", "Boîte de lissage"),
           T("Der Kasten, der Kanbankarten nach Menge und Sorte über die Zeit verteilt (Heijunka).",
             "The box that spreads kanban cards over time by volume and mix (heijunka).",
             "La caja que reparte las tarjetas kanban en el tiempo por volumen y tipo (heijunka).",
             "La scatola che distribuisce le schede kanban nel tempo per volume e mix (heijunka).",
             "La boîte qui répartit les cartes kanban dans le temps par volume et mix (heijunka)."),
           kw("Heijunka, Ausgleich, Nivellierung, Kanban, Wertstrom", "heijunka, leveling, load leveling, kanban, value stream",
              "heijunka, nivelación, kanban", "heijunka, livellamento, kanban", "heijunka, lissage, kanban"),
           comment="Ausgleichskasten (SH-044, Heijunka): ein Kasten mit zwei Reihen zu vier Fächern (Löcher), Text darunter.",
           text=T("Ausgleich", "Leveling", "Nivelación", "Livellamento", "Lissage"), line_style="Connector")
    bp.box(m, 24, 14, 0.96, 0.56)
    bp.text_below(m)
    m.cells(QuickStyleLineMatrix="100", ObjType="1")
    m.u("msvShapeCategories", q("ValueStream;Kanban"))
    m.geom(bp.rect("0", "0", "Width", "Height"))
    for r in range(2):
        for c in range(4):
            x0, y0 = 0.06 + c * 0.23, 0.12 + r * 0.42
            m.geom(bp.fpoly([(x0, y0), (x0 + 0.19, y0), (x0 + 0.19, y0 + 0.34), (x0, y0 + 0.34)]))
    m.conn(bp.conn4())
    return m


def fifo():
    m = BM("fifo_lane", "FIFO lane",
           T("FIFO-Strecke", "FIFO lane", "Carril FIFO", "Corsia FIFO", "Couloir FIFO"),
           T("Eine Strecke, auf der Teile in der Reihenfolge laufen, in der sie kommen (zuerst rein, zuerst raus); darunter die Höchstmenge.",
             "A lane on which parts run in the order they come (first in, first out); below it the maximum quantity.",
             "Un carril en el que las piezas avanzan en el orden de llegada (primero en entrar, primero en salir); debajo la cantidad máxima.",
             "Una corsia in cui i pezzi scorrono nell'ordine di arrivo (primo dentro, primo fuori); sotto la quantità massima.",
             "Un couloir où les pièces avancent dans leur ordre d'arrivée (premier entré, premier sorti) ; en dessous la quantité maximale."),
           kw("FIFO, Strecke, Reihenfolge, Puffer, Wertstrom", "FIFO, lane, sequence, buffer, value stream", "FIFO, carril, secuencia",
              "FIFO, corsia, sequenza", "FIFO, couloir, séquence"),
           comment="FIFO-Strecke (SH-044): zwei Schienen (Verbinder-Liste) mit FIFO dazwischen; die Höchstmenge darunter im Teil Max\n"
                   "(Feld aus Prop.MaxQuantity).  Ein Klick nimmt das ganze Shape.",
           text=bp.same("FIFO"), line_style="Connector")
    bp.box(m, 36, 8, 1.4, 0.32)
    for k, v in bp.LINES:
        m.cell(k, v)
    m.cells(BeginArrow="0", EndArrow="0", ObjType="4", SelectMode="0")
    bp.text_block(m)
    m.u("msvShapeCategories", q("ValueStream;FIFO"))
    m.prop(**num_prop("MaxQuantity", T("Höchstmenge", "Maximum quantity", "Cantidad máxima", "Quantità massima", "Quantité maximale"),
                      T("Höchstens so viele Teile auf der Strecke", "At most this many parts in the lane", "Como máximo tantas piezas",
                        "Al massimo tanti pezzi", "Au plus autant de pièces"), value="20"))
    m.geom([moveto("0", "Height"), lineto("Width", "Height"), moveto("0", "0"), lineto("Width", "0")], nofill=True)
    p = Part("Max", text=T("max. {fld 0}", "max. {fld 0}", "máx. {fld 0}", "max. {fld 0}", "max. {fld 0}"), line_style="Connector")
    p.cells(bp.OUTSIDE).cells([("BeginArrow", "0"), ("EndArrow", "0"), ("TxtPinX", "Width*0.5"), ("TxtPinY", "-0.5 mm"),
                               ("TxtWidth", "Width"), ("TxtHeight", "6 mm"), ("TxtLocPinX", "TxtWidth*0.5"), ("TxtLocPinY", "TxtHeight"),
                               ("VerticalAlign", "0")])
    p.fields([{"value": "Sheet.1!Prop.MaxQuantity", "format": '"0"', "type": 2}])
    m.add(p)
    m.conn([("0", "Height*0.5", 1, 0), ("Width", "Height*0.5", -1, 0)])
    return m


def pull_arrow(k, comment, rows, dashed=True, upright=False):
    names = T(f"Ziehpfeil {k}", f"Pull arrow {k}", f"Flecha de arrastre {k}", f"Freccia di prelievo {k}", f"Flèche de tirage {k}")
    m = BM(f"pull_arrow_{k}", f"Pull arrow {k}", names,
           T("Material, das der nächste Prozess abholt (Ziehen); die Enden ziehen.", "Material the next process fetches (pull); drag the ends.",
             "Material que el proceso siguiente recoge (pull); arrastre los extremos.",
             "Materiale che il processo successivo preleva (pull); trascina le estremità.",
             "Matériel que le processus suivant vient chercher (pull) ; faites glisser les extrémités."),
           kw("Ziehpfeil, Pull, Ziehen, Kanban, Wertstrom", "pull arrow, pull, kanban, material flow, value stream", "flecha, pull, kanban",
              "freccia, pull, kanban", "flèche, pull, kanban"),
           comment=comment, style="Connector")
    if upright:
        m.cell("BeginX", "0 mm", "0 in").cell("BeginY", "20 mm", "0.8 in").cell("EndX", "30 mm", "1.2 in").cell("EndY", "0 mm", "0 in")
        m.cells(Width="GUARD(EndX-BeginX)", Height="GUARD(EndY-BeginY)", Angle="GUARD(0DA)")
    else:
        one_d(m, (40, 1.6), (12, 0.48))
    for kk, v in bp.LINES:
        m.cell(kk, v)
    m.cells(BeginArrow="0", EndArrow="13", ObjType="4")
    if dashed:
        m.cell("LinePattern", "2")
    m.u("msvShapeCategories", q("ValueStream;Pull"))
    m.geom(rows, nofill=True)
    return m


def physical_pull():
    m = BM("physical_pull", "Physical pull",
           T("Physisches Ziehen", "Physical pull", "Arrastre físico", "Prelievo fisico", "Tirage physique"),
           T("Der nächste Prozess holt das Material selbst aus dem Supermarkt.", "The next process fetches the material itself from the supermarket.",
             "El proceso siguiente recoge él mismo el material del supermercado.", "Il processo successivo preleva da sé il materiale dal supermercato.",
             "Le processus suivant va chercher lui-même le matériel au supermarché."),
           kw("Ziehen, Pull, Kreis, Pfeil, Supermarkt, Wertstrom", "pull, physical pull, circle, arrow, supermarket, value stream",
              "arrastre, pull, círculo, flecha", "prelievo, pull, cerchio, freccia", "tirage, pull, cercle, flèche"),
           comment="Physisches Ziehen (SH-044): ein Dreiviertelkreis als Band mit Pfeilspitze in Dark des Designs (das übliche\n"
                   "Pull-Zeichen), ein Umriss.")
    bp.box(m, 14, 14, 0.56, 0.56)
    m.cells(LinePattern="0", FillForegnd=DARK, FillBkgnd="FillForegnd", FillPattern="1", ObjType="1", LockAspect="1")
    m.u("msvShapeCategories", q("ValueStream;Pull"))
    # the band from 90 deg (top) counter-clockwise round to 0 deg (right), radii 0.42 and 0.28 of the box;
    # at the right end the head points up into the open quarter (one outline: no even-odd holes)
    def arc(x, y, ax, ay):
        return earcto(f"Width*{n(x)}", f"Height*{n(y)}", f"Width*{n(ax)}", f"Height*{n(ay)}", "0 deg", "Width/Height")
    m.geom([moveto("Width*0.5", "Height*0.92"), arc(0.08, 0.5, 0.203, 0.797), arc(0.5, 0.08, 0.203, 0.203), arc(0.92, 0.5, 0.797, 0.203),
            lineto("Width*0.98", "Height*0.5"), lineto("Width*0.85", "Height*0.76"), lineto("Width*0.72", "Height*0.5"),
            lineto("Width*0.78", "Height*0.5"), arc(0.5, 0.22, 0.698, 0.302), arc(0.22, 0.5, 0.302, 0.302), arc(0.5, 0.78, 0.302, 0.698),
            lineto("Width*0.5", "Height*0.92")])
    m.conn(bp.conn4())
    return m


def pull_ball():
    m = BM("sequenced_pull_ball", "Sequenced pull ball",
           T("Zugkugel", "Sequenced pull ball", "Bola de secuencia", "Sfera di sequenza", "Boule de séquence"),
           T("Ein Zeichen, das den nächsten Auftrag in fester Reihenfolge zieht.", "A sign that pulls the next order in a fixed sequence.",
             "Una señal que tira del siguiente pedido en orden fijo.", "Un segnale che preleva il prossimo ordine in sequenza fissa.",
             "Un signal qui tire la commande suivante dans un ordre fixe."),
           kw("Zugkugel, Sequenz, Reihenfolge, Ziehen, Wertstrom", "pull ball, sequence, order, pull, value stream", "bola, secuencia, pull",
              "sfera, sequenza, pull", "boule, séquence, pull"),
           comment="Zugkugel (SH-044, in Visio „Sequenzierte Zugkugel“): eine Kugel mit Ring und Punkt (Löcher und Fläche nach der\n"
                   "Gerade-Ungerade-Regel), Text darunter.",
           text=T("Sequenz", "Sequence", "Secuencia", "Sequenza", "Séquence"), line_style="Connector")
    bp.box(m, 12, 12, 0.48, 0.48)
    bp.text_below(m)
    m.cells(QuickStyleLineMatrix="100", ObjType="1", LockAspect="1")
    m.u("msvShapeCategories", q("ValueStream;Pull"))
    for r in (0.5, 0.36, 0.18):
        m.geom([ellipse("Width*0.5", "Height*0.5", f"Width*{n(r)}", f"Height*{n(r)}")])
    m.conn(bp.conn4())
    return m


def load_leveling():
    m = BM("load_leveling", "Load leveling",
           T("Belastungsausgleich", "Load leveling", "Nivelación de carga", "Livellamento del carico", "Lissage de charge"),
           T("Das Glätten von Menge und Sorte über die Zeit (OXOX).", "Smoothing volume and mix over time (OXOX).",
             "Suavizar volumen y tipo en el tiempo (OXOX).", "Livellare volume e mix nel tempo (OXOX).", "Lisser volume et mix dans le temps (OXOX)."),
           kw("Belastungsausgleich, Nivellierung, Heijunka, OXOX, Wertstrom", "load leveling, leveling, heijunka, OXOX, value stream",
              "nivelación, heijunka, OXOX", "livellamento, heijunka, OXOX", "lissage, heijunka, OXOX"),
           comment="Belastungsausgleich (SH-044): ein Kasten mit Kreis, Kreuz, Kreis, Kreuz (OXOX; Teil Ink in der Linienfarbe).")
    bp.box(m, 24, 10, 0.96, 0.4)
    m.cells(ObjType="1", SelectMode="0", HideText="TRUE")
    m.u("msvShapeCategories", q("ValueStream;Leveling"))
    b = Part("Body")
    b.geom(bp.rect("0", "0", "Width", "Height"))
    ink = Part("Ink").cells(bp.INK)
    for k in range(4):
        cx = 0.125 + 0.25 * k
        if k % 2 == 0:
            ink.geom([ellipse(f"Width*{n(cx)}", "Height*0.5", "Height*0.26", "Height*0.26")])
            ink.geom([ellipse(f"Width*{n(cx)}", "Height*0.5", "Height*0.17", "Height*0.17")])
        else:
            ink.geom(bp.cross_mark(f"Width*{n(cx)}-Height*0.26", "Height*0.24", "Height*0.52", 0.07))
    m.add(b).add(ink)
    m.conn(bp.conn4())
    return m


def timeline_segment():
    m = BM("timeline_segment", "Timeline segment",
           T("Zeitlinienabschnitt", "Timeline segment", "Segmento de línea de tiempo", "Segmento della linea temporale", "Segment de ligne de temps"),
           T("Ein Stück der Zeitlinie unter dem Wertstrom: oben die Liegezeit (Tage), unten die Bearbeitungszeit (s), aus den Shape-Daten.",
             "A piece of the timeline under the value stream: waiting time above (days), processing time below (s), from the shape data.",
             "Un tramo de la línea de tiempo: arriba el tiempo de espera (días), abajo el de proceso (s), de los datos de la forma.",
             "Un tratto della linea temporale: sopra il tempo di attesa (giorni), sotto quello di lavorazione (s), dai dati.",
             "Un tronçon de la ligne de temps : en haut le temps d'attente (jours), en bas le temps de traitement (s), des données."),
           kw("Zeitlinie, Durchlaufzeit, Liegezeit, Bearbeitungszeit, Wertstrom", "timeline, lead time, waiting time, processing time, value stream",
              "línea de tiempo, plazo, tiempo de espera", "linea temporale, attesa, lavorazione", "ligne de temps, délai, attente, traitement"),
           comment="Zeitlinienabschnitt (SH-044): eine Stufenlinie (Verbinder-Liste), oben links die Liegezeit unter dem Bestand, unten\n"
                   "rechts die Bearbeitungszeit unter dem Prozess; die Zahlen als Felder in den Teilen Wait und Work.",
           line_style="Connector")
    bp.box(m, 64, 14, 2.5, 0.56)
    for k, v in bp.LINES:
        m.cell(k, v)
    m.cells(BeginArrow="0", EndArrow="0", ObjType="4", SelectMode="0", HideText="TRUE")
    m.u("msvShapeCategories", q("ValueStream;Timeline"))
    m.prop(**num_prop("WaitTime", T("Liegezeit (Tage)", "Waiting time (days)", "Tiempo de espera (días)", "Tempo di attesa (giorni)",
                                    "Temps d'attente (jours)"),
                      T("Wie lange das Material im Bestand liegt", "How long the material waits in stock", "Cuánto espera el material",
                        "Quanto attende il materiale", "Combien de temps le matériel attend"), fmt='"0.0"'))
    m.prop(**num_prop("ProcessTime", T("Bearbeitungszeit (s)", "Processing time (s)", "Tiempo de proceso (s)", "Tempo di lavorazione (s)",
                                       "Temps de traitement (s)"),
                      T("Wertschöpfende Zeit des Prozesses", "Value-adding time of the process", "Tiempo que añade valor",
                        "Tempo a valore aggiunto", "Temps à valeur ajoutée")))
    m.geom([moveto("0", "Height*0.62"), lineto("Width*0.5", "Height*0.62"), lineto("Width*0.5", "Height*0.38"),
            lineto("Width", "Height*0.38"), lineto("Width", "Height*0.62")], nofill=True)
    for name, text, fld, fmt, y in (("Wait", T("{fld 0} Tage", "{fld 0} days", "{fld 0} días", "{fld 0} giorni", "{fld 0} jours"),
                                     "Sheet.1!Prop.WaitTime", '"0.0"', 0.81),
                                    ("Work", T("{fld 0} s", "{fld 0} s", "{fld 0} s", "{fld 0} s", "{fld 0} s"), "Sheet.1!Prop.ProcessTime", '"0"', 0.19)):
        p = Part(name, text=text, line_style="Connector")
        p.cells(bp.OUTSIDE).cells([("BeginArrow", "0"), ("EndArrow", "0"),
                                   ("TxtPinX", "Width*0.25" if name == "Wait" else "Width*0.75"), ("TxtPinY", f"Height*{n(y)}"),
                                   ("TxtWidth", "Width*0.5"), ("TxtHeight", "Height*0.38"), ("TxtLocPinX", "TxtWidth*0.5"),
                                   ("TxtLocPinY", "TxtHeight*0.5")])
        p.fields([{"value": fld, "format": fmt, "type": 2}])
        if name == "Work":
            # a segment without processing (the finished goods) shows no time below
            p.cell("HideText", "Sheet.1!Prop.ProcessTime<=0")
        m.add(p)
    m.conn([("0", "Height*0.62", 1, 0), ("Width", "Height*0.62", -1, 0)])
    return m


def timeline_total():
    m = BM("timeline_total", "Timeline total",
           T("Zeitlinie gesamt", "Timeline total", "Total de la línea de tiempo", "Totale della linea temporale", "Total de la ligne de temps"),
           T("Summen am Ende der Zeitlinie: Durchlaufzeit (Tage) und Bearbeitungszeit (s), aus den Shape-Daten.",
             "Totals at the end of the timeline: lead time (days) and processing time (s), from the shape data.",
             "Totales al final: plazo de entrega (días) y tiempo de proceso (s), de los datos de la forma.",
             "Totali alla fine: tempo di attraversamento (giorni) e di lavorazione (s), dai dati della forma.",
             "Totaux à la fin : délai (jours) et temps de traitement (s), des données de la forme."),
           kw("Zeitlinie, Summe, Durchlaufzeit, Bearbeitungszeit, Wertstrom", "timeline, total, lead time, processing time, value stream",
              "línea de tiempo, total, plazo", "linea temporale, totale, attraversamento", "ligne de temps, total, délai"),
           comment="Zeitlinie gesamt (SH-044): ein Kasten mit zwei Feldern (Prop.LeadTime, Prop.ProcessTime).",
           text=T("Durchlaufzeit = {fld 0} Tage\nBearbeitungszeit = {fld 1} s", "Lead time = {fld 0} days\nProcessing time = {fld 1} s",
                  "Plazo = {fld 0} días\nTiempo de proceso = {fld 1} s", "Attraversamento = {fld 0} giorni\nLavorazione = {fld 1} s",
                  "Délai = {fld 0} jours\nTraitement = {fld 1} s"), line_style="Connector")
    bp.box(m, 58, 14, 2.3, 0.56)
    lines_shape(m)
    bp.text_block(m, 0.04, 0, 1, 1)
    m.raw("[Paragraph]\nRow  HorzAlign = 0")
    m.cell("ObjType", "4")
    m.u("msvShapeCategories", q("ValueStream;Timeline"))
    m.prop(**num_prop("LeadTime", T("Durchlaufzeit (Tage)", "Lead time (days)", "Plazo (días)", "Attraversamento (giorni)", "Délai (jours)"),
                      T("Summe der Liegezeiten", "Sum of the waiting times", "Suma de los tiempos de espera", "Somma dei tempi di attesa",
                        "Somme des temps d'attente"), fmt='"0.0"'))
    m.prop(**num_prop("ProcessTime", T("Bearbeitungszeit (s)", "Processing time (s)", "Tiempo de proceso (s)", "Tempo di lavorazione (s)",
                                       "Temps de traitement (s)"),
                      T("Summe der Bearbeitungszeiten", "Sum of the processing times", "Suma de los tiempos de proceso",
                        "Somma dei tempi di lavorazione", "Somme des temps de traitement")))
    m.fields([{"value": "Prop.LeadTime", "format": '"0.0"', "type": 2}, {"value": "Prop.ProcessTime", "format": '"0"', "type": 2}])
    m.geom(bp.rect("0", "0", "Width", "Height"))
    m.conn([("0", "Height*0.5", 1, 0)])
    return m


def masters():
    ms = [process(), data_box(), inventory(), factory(), control()]
    ms.append(info_arrow("manual_information", "Manual information",
                         T("Manuelle Information", "Manual information", "Información manual", "Informazione manuale", "Information manuelle"),
                         T("Information, die persönlich oder auf Papier weitergegeben wird.", "Information passed on in person or on paper.",
                           "Información transmitida en persona o en papel.", "Informazione trasmessa di persona o su carta.",
                           "Information transmise en personne ou sur papier."),
                         kw("Information, manuell, Papier, Anweisung, Wertstrom", "information, manual, paper, instruction, value stream",
                            "información, manual, papel", "informazione, manuale, carta", "information, manuelle, papier"),
                         "Manuelle Information (SH-044): eine gerade Linie mit Spitze (Verbinder-Liste); die Enden ziehen.", False))
    ms.append(info_arrow("electronic_information", "Electronic information",
                         T("Elektronische Information", "Electronic information", "Información electrónica", "Informazione elettronica",
                           "Information électronique"),
                         T("Information, die elektronisch fließt (EDV, E-Mail, EDI).", "Information flowing electronically (IT, e-mail, EDI).",
                           "Información que fluye electrónicamente (informática, correo, EDI).", "Informazione che passa elettronicamente (IT, e-mail, EDI).",
                           "Information circulant électroniquement (informatique, e-mail, EDI)."),
                         kw("Information, elektronisch, EDI, E-Mail, Blitz, Wertstrom", "information, electronic, EDI, e-mail, lightning, value stream",
                            "información, electrónica, EDI, rayo", "informazione, elettronica, EDI, fulmine", "information, électronique, EDI, éclair"),
                         "Elektronische Information (SH-044): eine Linie mit Blitz in der Mitte und Spitze (Verbinder-Liste).", True))
    ms += [push_arrow(), shipment_arrow(), truck(), supermarket(), kaizen()]
    ms += kanbans() + [kanban_post(), leveling_box(), fifo()]
    ms.append(pull_arrow(1, "Ziehpfeil 1 (SH-044): eine gerade gestrichelte Linie mit Spitze (Verbinder-Liste): Material wird geholt.",
                         [moveto("0", "Height*0.5"), lineto("Width", "Height*0.5")]))
    ms.append(pull_arrow(2, "Ziehpfeil 2 (SH-044): gestrichelt, rechtwinklig über eine Ecke (aufrechter Kasten, die Enden ziehbar).",
                         ["RelMoveTo  X = 0; Y = 0\n", "RelLineTo  X = 1; Y = 0\n", "RelLineTo  X = 1; Y = 1\n"], upright=True))
    ms.append(pull_arrow(3, "Ziehpfeil 3 (SH-044): gestrichelt, ein Bogen über die Mitte.",
                         [moveto("0", "Height*0.5"), earcto("Width", "Height*0.5", "Width*0.5", "Height", "0 deg", "Width/Height")]))
    ms.append(pull_arrow(4, "Ziehpfeil 4 (SH-044): durchgezogen, ein Bogen über die Mitte (Material, das ein Mitarbeiter holt).",
                         [moveto("0", "Height*0.5"), earcto("Width", "Height*0.5", "Width*0.5", "Height", "0 deg", "Width/Height")], dashed=False))
    ms += [physical_pull(), pull_ball(), load_leveling()]
    ms.append(kanban("production_kanban", "Production kanban",
                     T("Produktionskanban", "Production kanban", "Kanban de producción", "Kanban di produzione", "Kanban de production"),
                     T("Eine Karte, die die Fertigung einer Menge auslöst.", "A card that triggers the production of a quantity.",
                       "Una tarjeta que lanza la producción de una cantidad.", "Una scheda che avvia la produzione di una quantità.",
                       "Une carte qui déclenche la production d'une quantité."),
                     kw("Kanban, Produktion, Karte, Ziehen, Wertstrom", "kanban, production, card, pull, value stream", "kanban, producción, tarjeta",
                        "kanban, produzione, scheda", "kanban, production, carte"),
                     "Produktionskanban (SH-044): eine Karte mit abgeschrägter Ecke in Petrol (Variantenfarbe 2).",
                     T("Kanban", "Kanban", "Kanban", "Kanban", "Kanban")))
    ms += [timeline_segment(), timeline_total()]
    return ms


ORDER = ["process", "data_box", "inventory", "customer_supplier", "push_arrow", "shipment_arrow", "truck", "production_control",
         "manual_information", "electronic_information", "production_kanban", "withdrawal_kanban", "batch_kanban", "batch_withdrawal",
         "signal_kanban", "kanban_post", "supermarket", "load_leveling_box", "fifo_lane", "pull_arrow_1", "pull_arrow_2", "pull_arrow_3",
         "pull_arrow_4", "physical_pull", "sequenced_pull_ball", "load_leveling", "kaizen_burst", "timeline_segment", "timeline_total"]

HEAD = dict(stencil="Value Stream Map Shapes", file=FOLDER, category="business", quick=6,
            name=T("Wertstrom-Shapes", "Value stream map shapes", "Formas de mapa de flujo de valor", "Forme per mappe del flusso del valore",
                   "Formes de cartographie de la chaîne de valeur"),
            comment="Wertstrom-Shapes (SH-044, JD36): die Symbole der Wertstromanalyse (Lean, de facto, F2) in eigener Zeichnung,\n"
                    "Zahlen aus Shape-Daten als Felder.")


def main():
    by = {m.file: m for m in masters()}
    missing = [f for f in ORDER if f not in by] + [f for f in by if f not in ORDER]
    if missing:
        raise SystemExit(f"make_value_stream.py: ORDER und Master passen nicht: {missing}")
    bp.write(FOLDER, GEN, HEAD, [by[f] for f in ORDER])


if __name__ == "__main__":
    main()

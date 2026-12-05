#!/usr/bin/env python3
# make_3d_templates.py -- (JD37) writes the 3-D templates: block_perspective (Blockdiagramm mit
# Perspektive, VL-12), block_3d (3D-Blockdiagramm, VL-12), workflow_3d (Arbeitsflussdiagramm 3D,
# VL-23) and network_detailed_3d (Detailliertes Netzwerk 3D, VL-51), each template.txt and its
# starter.  Deterministic; run it after a change here and commit what it writes:
#
#     python apps/JFDiagrammer/templates/make_3d_templates.py
#
# A4 landscape (US Letter landscape: the same drawing in inches, scaled by 0.9 like
# make_plan_templates.US).  The perspective blocks of the starter glue their vanishing point to the
# vanishing point shape (Controls.VanishingPoint.On, templates/README.md), so that moving it changes
# the perspective of all of them.

from make_plan_templates import Starter, L5, length, write, LANGS

GEN = "# Erzeugt von templates/make_3d_templates.py (JD37) -- nicht von Hand ändern.\n"

PAGE = """[PageSheet]
PrintPageOrientation = 2
"""


def template(folder, file, name_u, names, descs, category, order, stencils, active, starters, comment, extra=""):
    s = GEN + "".join(f"# {l}\n" for l in comment.strip().splitlines())
    s += f"template: {name_u}\nfile: {file}\n"
    s += "".join(f"name.{l}: {names[l]}\n" for l in LANGS)
    s += "".join(f"description.{l}: {descs[l]}\n" for l in LANGS)
    s += f"category: {category}\norder: {order}\nstencils: {', '.join(stencils)}\nactive: {active}\n"
    s += f"starters: {', '.join(starters)}\n"
    s += "\n" + PAGE + extra
    return s


def starter(name_u, names, descs, comment):
    st = Starter(name_u, names, descs, comment)
    st.head = st.head.replace("# Erzeugt von templates/make_plan_templates.py (JD31) -- nicht von Hand ändern.\n", GEN)
    return st


def sized(w, h):
    return length("Width", w) + "; " + length("Height", h)


def texts(t):
    return [f'Text.{l} = "{t[l]}"' for l in LANGS]


def tip(st, p, w, h, t):
    st.row("tip", 'Stencil = "callouts"; Master = "Tip"; Tip = TRUE', length("PinX", p[0]) + "; " + length("PinY", p[1]), sized(w, h), *texts(t))


SAMPLE = L5("Beispiel", "Sample", "Ejemplo", "Esempio", "Exemple")


# ------------------------------------------------------------------------------- perspective blocks

def block_perspective():
    st = starter("sample", L5("Beispiel: Strategie", "Sample: Strategy", "Ejemplo: estrategia", "Esempio: strategia", "Exemple : stratégie"),
                 L5("Drei Blöcke mit Pfeilen auf einer Plattform, alle auf einen gemeinsamen Fluchtpunkt ausgerichtet.",
                    "Three blocks with arrows on a platform, all aligned to one vanishing point.",
                    "Tres bloques con flechas sobre una plataforma, todos alineados a un punto de fuga común.",
                    "Tre blocchi con frecce su una piattaforma, tutti allineati a un unico punto di fuga.",
                    "Trois blocs avec des flèches sur une plateforme, tous alignés sur un point de fuite commun."),
                 """Startdiagramm „Beispiel: Strategie“ (VL-12, Blockdiagramm mit Perspektive): der Fluchtpunkt oben in der
Mitte, drei Blöcke mit Pfeilen und eine Plattform; jeder Block klebt mit seinem Fluchtpunkt-Steuerpunkt am
Fluchtpunkt, ein Tipp sagt, wie man die Perspektive ändert.""")
    st.text("title", (148, 196), 200, 10, L5("Strategie in drei Schritten", "Strategy in three steps", "Estrategia en tres pasos",
                                              "Strategia in tre passi", "Stratégie en trois étapes"))
    st.at("vp", "blocks_perspective", "Vanishing point", (148, 176))
    glue = 'Controls.VanishingPoint.On = "vp"'
    for key, x, t in (("b1", 62, L5("Analyse", "Analysis", "Análisis", "Analisi", "Analyse")),
                      ("b2", 148, L5("Planung", "Planning", "Planificación", "Pianificazione", "Planification")),
                      ("b3", 234, L5("Umsetzung", "Implementation", "Implementación", "Attuazione", "Mise en œuvre"))):
        st.at(key, "blocks_perspective", "Block", (x, 108), sized(48, 28), *texts(t), glue)
    for key, x in (("a1", 105), ("a2", 191)):
        st.at(key, "blocks_perspective", "Arrow right", (x, 108), sized(26, 14), glue)
    st.at("base", "blocks_perspective", "Flat block", (148, 66), sized(236, 8),
          *texts(L5("Gemeinsame Grundlage", "Common foundation", "Base común", "Base comune", "Fondation commune")), glue)
    tip(st, (230, 30), 110, 26, L5(
        "Tipp: Jeder Block klebt mit seinem gelben Fluchtpunkt-Steuerpunkt am Fluchtpunkt (Kreuz oben). Verschieben Sie den Fluchtpunkt, ändert sich die Perspektive aller Blöcke. Diesen Hinweis können Sie löschen.",
        "Tip: Each block's yellow vanishing point handle is glued to the vanishing point (the cross at the top). Move the vanishing point to change the perspective of all blocks. You can delete this note.",
        "Consejo: el controlador amarillo de punto de fuga de cada bloque está pegado al punto de fuga (la cruz de arriba). Mueva el punto de fuga para cambiar la perspectiva de todos los bloques. Puede eliminar esta nota.",
        "Suggerimento: la maniglia gialla del punto di fuga di ogni blocco è incollata al punto di fuga (la croce in alto). Sposti il punto di fuga per cambiare la prospettiva di tutti i blocchi. È possibile eliminare questa nota.",
        "Astuce : la poignée jaune de point de fuite de chaque bloc est collée au point de fuite (la croix en haut). Déplacez le point de fuite pour changer la perspective de tous les blocs. Vous pouvez supprimer cette note."))
    write("block_perspective", {
        "template.txt": template("block_perspective", "block_perspective", "Block Diagram with Perspective",
                                 L5("Blockdiagramm mit Perspektive", "Block Diagram with Perspective", "Diagrama de bloques con perspectiva",
                                    "Diagramma a blocchi con prospettiva", "Diagramme de blocs en perspective"),
                                 L5("Blöcke in Zentralperspektive, die alle auf einen gemeinsamen Fluchtpunkt zeigen; der Fluchtpunkt steuert die Perspektive.",
                                    "Blocks in one-point perspective that all point to one vanishing point; the vanishing point steers the perspective.",
                                    "Bloques en perspectiva central que apuntan a un punto de fuga común; el punto de fuga dirige la perspectiva.",
                                    "Blocchi in prospettiva centrale che puntano tutti a un unico punto di fuga; il punto di fuga guida la prospettiva.",
                                    "Blocs en perspective centrale qui pointent tous vers un point de fuite commun ; le point de fuite pilote la perspective."),
                                 "general", 26, ["blocks_perspective", "blocks", "arrows", "standard"], "blocks_perspective", ["sample"],
                                 "Blockdiagramm mit Perspektive (VL-12, JD37): Perspektivische Blöcke (SH-005) mit Fluchtpunkt, dazu Blöcke,\nPfeile und Grundformen; A4 bzw. Letter quer.  Quellformat: ../README.md"),
        "sample.starter": st.render(),
    })


# ------------------------------------------------------------------------------- 3-D blocks

def block_3d():
    st = starter("sample", L5("Beispiel: Systemaufbau", "Sample: System layers", "Ejemplo: capas del sistema", "Esempio: livelli del sistema", "Exemple : couches du système"),
                 L5("Drei Blöcke mit offenen Pfeilen auf einer Basis, zum Abwandeln.",
                    "Three blocks with open arrows on a base, to adapt.",
                    "Tres bloques con flechas abiertas sobre una base, para adaptar.",
                    "Tre blocchi con frecce aperte su una base, da adattare.",
                    "Trois blocs avec des flèches ouvertes sur une base, à adapter."),
                 """Startdiagramm „Beispiel: Systemaufbau“ (VL-12, 3D-Blockdiagramm): drei 3D-Blöcke mit offenen Pfeilen, eine
Basis als waagrechter Balken und eine Säule, ein Tipp zum Steuerpunkt für Tiefe und Richtung.""")
    st.text("title", (148, 190), 200, 10, L5("Systemaufbau", "System layers", "Capas del sistema", "Livelli del sistema", "Couches du système"))
    for key, x, t in (("b1", 60, L5("Daten", "Data", "Datos", "Dati", "Données")),
                      ("b2", 148, L5("Logik", "Logic", "Lógica", "Logica", "Logique")),
                      ("b3", 236, L5("Oberfläche", "Interface", "Interfaz", "Interfaccia", "Interface"))):
        st.at(key, "blocks_3d", "Square block", (x, 128), sized(44, 38), *texts(t))
    for key, x in (("a1", 104), ("a2", 192)):
        st.at(key, "blocks_3d", "Arrow right, open", (x, 125), sized(34, 20))
    st.at("base", "blocks_3d", "Horizontal bar", (148, 84), sized(232, 16),
          *texts(L5("Plattform", "Platform", "Plataforma", "Piattaforma", "Plateforme")))
    tip(st, (230, 40), 110, 26, L5(
        "Tipp: Der gelbe Steuerpunkt in der Mitte eines Blocks ändert Tiefe und Richtung; ziehen Sie ihn nach links oder unten, zeigt der Block die andere Seite. Diesen Hinweis können Sie löschen.",
        "Tip: The yellow control handle in the middle of a block changes its depth and direction; drag it to the left or down to show the other side. You can delete this note.",
        "Consejo: el controlador amarillo en el centro de un bloque cambia la profundidad y la dirección; arrástrelo a la izquierda o hacia abajo para mostrar el otro lado. Puede eliminar esta nota.",
        "Suggerimento: la maniglia gialla al centro di un blocco cambia profondità e direzione; trascinarla a sinistra o in basso per mostrare l'altro lato. È possibile eliminare questa nota.",
        "Astuce : la poignée jaune au centre d'un bloc modifie la profondeur et la direction ; faites-la glisser vers la gauche ou vers le bas pour montrer l'autre côté. Vous pouvez supprimer cette note."))
    write("block_3d", {
        "template.txt": template("block_3d", "block_3d", "3-D Block Diagram",
                                 L5("3D-Blockdiagramm", "3-D Block Diagram", "Diagrama de bloques 3D", "Diagramma a blocchi 3D", "Diagramme de blocs 3D"),
                                 L5("Blöcke, Balken und Pfeile mit Tiefe für plakative Übersichten; Tiefe und Richtung am Steuerpunkt.",
                                    "Blocks, bars and arrows with depth for striking overviews; depth and direction at the control handle.",
                                    "Bloques, barras y flechas con profundidad para vistas generales llamativas; profundidad y dirección en el controlador.",
                                    "Blocchi, barre e frecce con profondità per panoramiche d'impatto; profondità e direzione dalla maniglia.",
                                    "Blocs, barres et flèches en relief pour des vues d'ensemble frappantes ; profondeur et direction à la poignée."),
                                 "general", 27, ["blocks_3d", "blocks", "arrows", "standard"], "blocks_3d", ["sample"],
                                 "3D-Blockdiagramm (VL-12, JD37): 3D-Blöcke (SH-001), dazu Blöcke, Pfeile und Grundformen; A4 bzw. Letter quer.\nQuellformat: ../README.md"),
        "sample.starter": st.render(),
    })


# ------------------------------------------------------------------------------- work flow 3-D

def workflow_3d():
    st = starter("sample", L5("Beispiel: Rechnung bezahlen", "Sample: Paying an invoice", "Ejemplo: pagar una factura", "Esempio: pagare una fattura", "Exemple : payer une facture"),
                 L5("Ein kleiner Ablauf von der Rechnung bis zur Überweisung in 3D, zum Abwandeln.",
                    "A small workflow from the invoice to the transfer in 3-D, to adapt.",
                    "Un pequeño flujo desde la factura hasta la transferencia en 3D, para adaptar.",
                    "Un piccolo flusso dalla fattura al bonifico in 3D, da adattare.",
                    "Un petit flux de la facture au virement en 3D, à adapter."),
                 """Startdiagramm „Beispiel: Rechnung bezahlen“ (VL-23, 3D): Lieferant, Rechnung, Buchhaltung, Freigabe und Bank
als 3D-Symbole, mit dynamischen Verbindern verbunden.""")
    items = [
        ("sup", "workflow_objects_3d", "Supplier 3-D", 30, L5("Lieferant", "Supplier", "Proveedor", "Fornitore", "Fournisseur")),
        ("bill", "workflow_objects_3d", "Document 3-D", 85, L5("Rechnung", "Invoice", "Factura", "Fattura", "Facture")),
        ("acc", "departments_3d", "Accounting 3-D", 140, None),
        ("ok", "workflow_steps_3d", "Approve 3-D", 195, L5("Freigeben", "Approve", "Aprobar", "Approvare", "Approuver")),
        ("bank", "departments_3d", "Bank 3-D", 250, L5("Überweisen", "Transfer", "Transferir", "Bonificare", "Virer")),
    ]
    for key, stencil, master, x, t in items:
        st.at(key, stencil, master, (x, 120), sized(36, 27), *(texts(t) if t else []))
    for i in range(len(items) - 1):
        st.row(f"c{i + 1}", f'From = "{items[i][0]}"; To = "{items[i + 1][0]}"')
    tip(st, (230, 180), 100, 22, L5(
        "Tipp: Ziehen Sie Abteilungen, Objekte und Schritte aus den 3D-Schablonen links auf die Seite und verbinden Sie sie mit Pfeilen. Diesen Hinweis können Sie löschen.",
        "Tip: Drag departments, objects and steps from the 3-D stencils on the left onto the page and connect them with arrows. You can delete this note.",
        "Consejo: arrastre departamentos, objetos y pasos desde las colecciones de formas 3D de la izquierda a la página y conéctelos con flechas. Puede eliminar esta nota.",
        "Suggerimento: trascinare reparti, oggetti e passi dalle raccolte di forme 3D a sinistra sulla pagina e collegarli con frecce. È possibile eliminare questa nota.",
        "Astuce : faites glisser des services, des objets et des étapes des bibliothèques de formes 3D à gauche sur la page et reliez-les par des flèches. Vous pouvez supprimer cette note."))
    write("workflow_3d", {
        "template.txt": template("workflow_3d", "workflow_3d", "Work Flow Diagram 3-D",
                                 L5("Arbeitsflussdiagramm 3D", "Work Flow Diagram 3-D", "Diagrama de flujo de trabajo 3D", "Diagramma del flusso di lavoro 3D", "Diagramme de flux de travail 3D"),
                                 L5("Abläufe zwischen Abteilungen, Personen und Dokumenten als räumliche Symbole mit Pfeilen.",
                                    "Workflows between departments, people and documents as three-dimensional symbols with arrows.",
                                    "Flujos de trabajo entre departamentos, personas y documentos como símbolos tridimensionales con flechas.",
                                    "Flussi di lavoro tra reparti, persone e documenti come simboli tridimensionali con frecce.",
                                    "Flux de travail entre services, personnes et documents sous forme de symboles en relief avec des flèches."),
                                 "flowchart", 49, ["departments_3d", "workflow_objects_3d", "workflow_steps_3d", "arrows", "connectors", "callouts"],
                                 "departments_3d", ["sample"],
                                 "Arbeitsflussdiagramm 3D (VL-23, JD37): Abteilungen 3D (SH-010), Arbeitsfluss-Objekte 3D (SH-024) und -Schritte\n3D (SH-026); A4 bzw. Letter quer.  Quellformat: ../README.md"),
        "sample.starter": st.render(),
    })


# ------------------------------------------------------------------------------- detailed network 3-D

def network_detailed_3d():
    st = starter("sample", L5("Beispiel: Büronetz", "Sample: Office network", "Ejemplo: red de oficina", "Esempio: rete d'ufficio", "Exemple : réseau de bureau"),
                 L5("Internet, Firewall, Router, Switch, Server und Arbeitsplätze in 3D, zum Abwandeln.",
                    "Internet, firewall, router, switch, servers and workstations in 3-D, to adapt.",
                    "Internet, cortafuegos, enrutador, conmutador, servidores y puestos de trabajo en 3D, para adaptar.",
                    "Internet, firewall, router, switch, server e postazioni in 3D, da adattare.",
                    "Internet, pare-feu, routeur, commutateur, serveurs et postes de travail en 3D, à adapter."),
                 """Startdiagramm „Beispiel: Büronetz“ (VL-51, 3D): Internet, Firewall, Router und Switch untereinander, zwei Server
links, drei Arbeitsplätze unten, verbunden mit Verbindern ohne Spitzen; ein Tipp.""")
    shapes = [
        ("net", "net_locations_3d", "Cloud 3-D", (148, 182), L5("Internet", "Internet", "Internet", "Internet", "Internet")),
        ("fw", "net_peripherals_3d", "Firewall 3-D", (148, 150), None),
        ("rt", "net_peripherals_3d", "Router 3-D", (148, 118), None),
        ("sw", "net_peripherals_3d", "Switch 3-D", (148, 86), None),
        ("web", "net_servers_3d", "Web server 3-D", (60, 118), None),
        ("file", "net_servers_3d", "File server 3-D", (60, 70), None),
        ("pc1", "net_computers_3d", "PC 3-D", (110, 36), L5("PC-01", "PC-01", "PC-01", "PC-01", "PC-01")),
        ("pc2", "net_computers_3d", "PC 3-D", (160, 36), L5("PC-02", "PC-02", "PC-02", "PC-02", "PC-02")),
        ("nb", "net_computers_3d", "Laptop 3-D", (210, 36), L5("Laptop-03", "Laptop-03", "Laptop-03", "Laptop-03", "Laptop-03")),
    ]
    for key, stencil, master, p, t in shapes:
        st.at(key, stencil, master, p, sized(32, 24), *(texts(t) if t else []))
    for i, (a, b) in enumerate((("net", "fw"), ("fw", "rt"), ("rt", "sw"), ("rt", "web"), ("sw", "file"), ("sw", "pc1"), ("sw", "pc2"), ("sw", "nb"))):
        st.row(f"c{i + 1}", f'From = "{a}"; To = "{b}"')
    tip(st, (240, 160), 90, 26, L5(
        "Tipp: Die 3D-Symbole haben dieselben Shape-Daten wie die 2D-Symbole; die Netzwerkberichte zählen sie mit. Diesen Hinweis können Sie löschen.",
        "Tip: The 3-D symbols have the same shape data as the 2-D symbols; the network reports count them too. You can delete this note.",
        "Consejo: los símbolos 3D tienen los mismos datos de forma que los 2D; los informes de red también los cuentan. Puede eliminar esta nota.",
        "Suggerimento: i simboli 3D hanno gli stessi dati forma dei simboli 2D; i report di rete li contano anch'essi. È possibile eliminare questa nota.",
        "Astuce : les symboles 3D ont les mêmes données de forme que les symboles 2D ; les rapports réseau les comptent aussi. Vous pouvez supprimer cette note."))
    write("network_detailed_3d", {
        "template.txt": template("network_detailed_3d", "netdetailed_3d", "Detailed Network Diagram 3-D",
                                 L5("Detailliertes Netzwerk 3D", "Detailed Network Diagram 3-D", "Diagrama de red detallado 3D", "Schema di rete dettagliato 3D", "Diagramme réseau détaillé 3D"),
                                 L5("Ausführliche Netzwerkpläne mit räumlichen Geräten, Servern, Standorten und Raumelementen.",
                                    "Detailed network plans with three-dimensional devices, servers, sites and room elements.",
                                    "Planos de red detallados con dispositivos, servidores, ubicaciones y elementos de sala en 3D.",
                                    "Schemi di rete dettagliati con dispositivi, server, sedi ed elementi della sala in 3D.",
                                    "Plans réseau détaillés avec appareils, serveurs, sites et éléments de salle en 3D."),
                                 "network", 52, ["net_peripherals_3d", "net_computers_3d", "net_servers_3d", "net_symbols_3d", "net_detailed_3d",
                                                 "net_locations_3d", "rack_servers_3d", "net_room"], "net_peripherals_3d", ["sample"],
                                 "Detailliertes Netzwerk 3D (VL-51, JD37): die 3D-Netzwerkschablonen (SH-141, SH-143, SH-148, SH-152, SH-154,\nSH-157, SH-159) und die Netzwerkraumelemente (SH-155), Verbinder ohne Pfeilspitzen; A4 bzw. Letter quer.\nQuellformat: ../README.md",
                                 extra="\n[Style Connector]\nEndArrow = 0\nBeginArrow = 0\n"),
        "sample.starter": st.render(),
    })


def main():
    block_perspective()
    block_3d()
    workflow_3d()
    network_detailed_3d()
    print("block_perspective, block_3d, workflow_3d, network_detailed_3d")


if __name__ == "__main__":
    main()

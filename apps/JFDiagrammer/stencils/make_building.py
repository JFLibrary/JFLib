#!/usr/bin/env python3
# make_building.py -- (JD45) writes the masters of the building, security and factory stencils (Weitere
# Shapes › Pläne und Grundrisse › Gebäude und Sicherheit, category `building`; FEATURES.md 4.2 and 4.8:
# SH-160, SH-163, SH-167, SH-180, SH-189, SH-191, SH-198, SH-199, SH-200, SH-211, SH-212) from the
# tables in bld_common/sym_*.py.  Deterministic; run it after a change there and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_building.py [MODULE ...]
#
# Do not edit the .master files of the bld_* folders by hand (their first line says so); stencil.txt is
# written here as well.  With module names only their masters (and stencil.txt) are written.  The kinds
# of masters and their rules are in bld_common/common.py and stencils/README.md, "Gebäude, Sicherheit
# und Fabrik (JD45)".  SH-181 and SH-190 (the "Visio 2013" versions of SH-180 and SH-189) are not built:
# their content is the same as the newer stencils (STATUS.md).

import importlib
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "bld_common"))

import common as C  # noqa: E402

LANGS = C.LANGS
T = C.kw

# NameU unique over all stencils (a drawing may hold masters of several stencils; the check stencils/bld/names): the
# copies of JD31's walls, doors and windows take " (structure)", every pin " pin", and these names that other stencils
# use already get a term of their own (folder, the tables' NameU) -> NameU
STRUCTURE_COPIES = {"Wall", "Door", "Window", "Room", "L-shaped room", "T-shaped room", "Curved wall", "Double door", "Opening", "Pillar",
                    "Corner pillar", "Dimension", "Room dimensions"}
RENAME = {
    ("bld_structure", "Double-acting door"): "Double-acting door (structure)",
    ("bld_warehouse", "Double-acting door"): "Swing door, single",
    ("bld_warehouse", "Double-acting double door"): "Swing door, double",
    ("bld_access", "Revolving door"): "Access revolving door",
    ("bld_access", "Biometric reader"): "Biometric access reader",
    ("bld_logistics", "Belt conveyor"): "Conveyor belt",
    ("bld_video", "Camera"): "Surveillance camera",
    ("bld_video", "Monitor"): "Video monitor",
    ("bld_video", "Motion detector"): "Intruder motion detector",
    ("bld_machines", "Compressor"): "Air compressor",
    ("bld_machines", "Fire extinguisher"): "Portable fire extinguisher",
    ("bld_evidence", "Head"): "Head outline",
    ("bld_evidence", "Arm"): "Arm outline",
    ("bld_evidence", "Leg"): "Leg outline",
    ("bld_evidence", "Torso"): "Torso outline",
    ("bld_resources", "Person"): "Occupant",
    ("bld_resources", "Printer"): "Printer asset",
    ("bld_resources", "Computer"): "Computer asset",
    ("bld_core", "Lift"): "Passenger lift",
    ("bld_core", "Shaft"): "Service shaft",
    # the plain sanitary names stay with JD46's furnishing, JD44's sanitary takes "Sanitary ..."
    ("bld_core", "Toilet"): "Water closet",
    ("bld_core", "Washbasin"): "Hand basin",
    ("bld_core", "Bathtub"): "Built-in bath",
    ("bld_core", "Vanity unit"): "Vanity basin",
    ("bld_core", "Shower"): "Square shower tray",
    ("bld_core", "Sink"): "Cleaner's sink",
    ("bld_core", "Urinal"): "Wall urinal",
    ("bld_fire", "Smoke detector"): "Point smoke detector",
    ("bld_fire", "Manual call point"): "Manual fire alarm button",
}


def unique_name(folder, name_u):
    """the NameU a master of `folder` gets (see RENAME)"""
    if folder == "bld_poi":
        return name_u + " pin"
    if folder == "bld_structure" and name_u in STRUCTURE_COPIES:
        return name_u + " (structure)"
    return RENAME.get((folder, name_u), name_u)

STENCILS = [
    {"folder": "bld_structure", "stencil": "Walls, Shell and Structure", "id": "SH-212",
     "names": T("Wände, Rohbau und Tragwerk", "Walls, Shell and Structure", "Muros, obra gruesa y estructura",
                "Muri, rustico e struttura", "Murs, gros œuvre et structure"),
     "modules": ["sym_structure", "sym_structure2"], "quick": 4,
     "comment": "Wände, Rohbau und Tragwerk (SH-212, JD45; Visio: Wände, Rohbau und Strukturen): Wände, Räume, Türen und Fenster\n"
                "nach DIN 1356-1 (die Grundteile aus make_walls.py als Kopien), Stützen, Unterzüge, Rasterachsen, Türen- und\n"
                "Fensterplan.  Geschrieben von make_building.py aus bld_common/sym_structure*.py."},
    {"folder": "bld_core", "stencil": "Building Core", "id": "SH-180",
     "names": T("Gebäudekern", "Building Core", "Núcleo del edificio", "Nucleo dell'edificio", "Noyau du bâtiment"),
     "modules": ["sym_core", "sym_core2"], "quick": 4,
     "comment": "Gebäudekern (SH-180, JD45): Treppen, Rampen, Aufzüge und Schächte nach DIN 1356-1 in echter Größe, Stufenzahl\n"
                "aus den Shape-Daten; Sanitärobjekte und Kabinen.  Geschrieben von make_building.py aus bld_common/sym_core*.py."},
    {"folder": "bld_access", "stencil": "Alarm and Access Control", "id": "SH-160",
     "names": T("Alarm und Zutrittskontrolle", "Alarm and Access Control", "Alarma y control de acceso", "Allarme e controllo accessi",
                "Alarme et contrôle d'accès"),
     "modules": ["sym_access", "sym_access2"], "quick": 4,
     "comment": "Alarm und Zutrittskontrolle (SH-160, JD45): Leser, Tastenfelder, Sperren und Schlösser als eigene Plansymbole in\n"
                "Papiergröße.  Geschrieben von make_building.py aus bld_common/sym_access*.py."},
    {"folder": "bld_fire", "stencil": "Fire Detection", "id": "SH-163",
     "names": T("Brandmelder und Feuerwehr", "Fire Detection and Fire Brigade", "Detección de incendios y bomberos",
                "Rivelazione incendi e vigili del fuoco", "Détection incendie et pompiers"),
     "modules": ["sym_fire", "sym_fire2"], "quick": 4,
     "comment": "Brandmelder und Feuerwehr (SH-163, JD45; Visio: Auslöser und Melder, nicht im Material): Melder, Signalgeber\n"
                "und Einrichtungen für die Feuerwehr als Plansymbole in Rot nach der Art von DIN 14034-6 (Deutung, siehe\n"
                "sym_fire.py).  Geschrieben von make_building.py aus bld_common/sym_fire*.py."},
    {"folder": "bld_video", "stencil": "Video Surveillance", "id": "SH-211",
     "names": T("Videoüberwachung", "Video Surveillance", "Videovigilancia", "Videosorveglianza", "Vidéosurveillance"),
     "modules": ["sym_video", "sym_video2"], "quick": 4,
     "comment": "Videoüberwachung (SH-211, JD45): Kameras mit Blickfeld in echter Größe, Melder und Videotechnik als eigene\n"
                "Plansymbole.  Geschrieben von make_building.py aus bld_common/sym_video*.py."},
    {"folder": "bld_evidence", "stencil": "Evidence", "id": "SH-167",
     "names": T("Beweismittel", "Evidence", "Pruebas", "Prove", "Pièces à conviction"),
     "modules": ["sym_evidence", "sym_evidence2"], "quick": 4,
     "comment": "Beweismittel (SH-167, JD45; Visio: Beweis): Spurenmarken, Gegenstände, Spuren und Körperumrisse für\n"
                "Tatortskizzen in echter Größe.  Geschrieben von make_building.py aus bld_common/sym_evidence*.py."},
    {"folder": "bld_warehouse", "stencil": "Warehouse - Shipping and Receiving", "id": "SH-191",
     "names": T("Lager – Versand und Warenannahme", "Warehouse – Shipping and Receiving", "Almacén – Expedición y recepción",
                "Magazzino – Spedizione e ricevimento", "Entrepôt – Expédition et réception"),
     "modules": ["sym_warehouse", "sym_warehouse2"], "quick": 4,
     "comment": "Lager – Versand und Warenannahme (SH-191, JD45): Ladebuchten, Tore, Rampen, Behälter und Krane in echter\n"
                "Größe.  Geschrieben von make_building.py aus bld_common/sym_warehouse*.py."},
    {"folder": "bld_logistics", "stencil": "Plant - Storage and Distribution", "id": "SH-198",
     "names": T("Fabrik – Lager und Verteilung", "Plant – Storage and Distribution", "Planta – Almacenamiento y distribución",
                "Stabilimento – Stoccaggio e distribuzione", "Usine – Stockage et distribution"),
     "modules": ["sym_logistics", "sym_logistics2"], "quick": 4,
     "comment": "Fabrik – Lager und Verteilung (SH-198, JD45; Visio: Produktionsstätte - Lagerhaltung und Verteilung):\n"
                "Flurförderzeuge, Förderer, Krane und Regale in echter Größe.  Geschrieben von make_building.py aus\n"
                "bld_common/sym_logistics*.py."},
    {"folder": "bld_machines", "stencil": "Plant - Machines and Equipment", "id": "SH-199",
     "names": T("Fabrik – Maschinen und Einrichtungen", "Plant – Machines and Equipment", "Planta – Máquinas y equipos",
                "Stabilimento – Macchine e attrezzature", "Usine – Machines et équipements"),
     "modules": ["sym_machines", "sym_machines2"], "quick": 4,
     "comment": "Fabrik – Maschinen und Einrichtungen (SH-199, JD45; Visio: Produktionsstätte - Maschinen und Einrichtungen):\n"
                "Werkzeugmaschinen und Werkstatteinrichtung in echter Größe.  Geschrieben von make_building.py aus\n"
                "bld_common/sym_machines*.py."},
    {"folder": "bld_resources", "stencil": "Resources", "id": "SH-200",
     "names": T("Ressourcen", "Resources", "Recursos", "Risorse", "Ressources"),
     "modules": ["sym_resources", "sym_resources2"], "quick": 4,
     "comment": "Ressourcen (SH-200, JD45): Räume, Grenzen, Inventar und Personen mit Shape-Daten für Flächen-, Inventar- und\n"
                "Umzugsplanung, Berichte als Listen.  Geschrieben von make_building.py aus bld_common/sym_resources*.py."},
    {"folder": "bld_poi", "stencil": "Points of Interest", "id": "SH-189",
     "names": T("Interessante Punkte", "Points of Interest", "Puntos de interés", "Punti di interesse", "Points d'intérêt"),
     "modules": ["sym_poi", "sym_poi2"], "quick": 4,
     "comment": "Interessante Punkte (SH-189, JD45): Karten-Pins mit eigenen Piktogrammen für Gebäude-, Messe- und\n"
                "Lagepläne.  Geschrieben von make_building.py aus bld_common/sym_poi*.py."},
]


def symbols_of(st):
    """the masters of a stencil's modules in order (mod, master) pairs; a module that is not there yet is
    left out with a note, one that does not load stops the run with a message (exit 1)"""
    out = []
    ok = True
    for mod in st["modules"]:
        if not os.path.exists(os.path.join(HERE, "bld_common", mod + ".py")):
            print(f"{st['folder']}: Modul {mod} fehlt")
            ok = False
            continue
        try:
            m = importlib.import_module(mod)
        except Exception as e:  # noqa: BLE001 -- report and stop at the end
            print(f"{st['folder']}: Modul {mod} laedt nicht: {e!r}")
            ok = False
            continue
        out.extend((mod, x) for x in m.SYMBOLS)
    return out, ok


def main():
    only = set(sys.argv[1:])
    bad = False
    for st in STENCILS:
        if only and not (only & set(st["modules"])):
            continue
        folder = st["folder"]
        d = os.path.join(HERE, folder)
        pairs, complete = symbols_of(st)
        C.PC.TAG = "JD45"       # the generators of JD31/JD34 imported by the tables set their own
        bad |= not complete and not only
        masters = [x for _, x in pairs]
        if not masters:
            continue
        for m in masters:
            m.name_u = unique_name(folder, m.name_u)
        os.makedirs(d, exist_ok=True)
        seen_f, seen_n = set(), set()
        for m in masters:
            if m.file in seen_f or m.name_u in seen_n:
                raise SystemExit(f"{folder}: doppelt {m.file} / {m.name_u}")
            seen_f.add(m.file)
            seen_n.add(m.name_u)
        if not only:
            for f in os.listdir(d):
                if f.endswith(".master") and f[:-7] not in seen_f:
                    os.remove(os.path.join(d, f))
        for mod, m in pairs:
            if only and mod not in only:
                continue
            with open(os.path.join(d, m.file + ".master"), "w", encoding="utf-8", newline="\n") as fh:
                fh.write(m.render(C.GEN))
        head = f"# Erzeugt von stencils/{C.GEN} (JD45) -- nicht von Hand ändern.\n"
        head += "".join(f"# {l}\n" for l in st["comment"].splitlines())
        head += f"stencil: {st['stencil']}\nfile: {folder}\n"
        head += "".join(f"name.{l}: {st['names'][l]}\n" for l in LANGS)
        head += "category: building\n"
        listed = [m for m in masters if not m.hidden]
        hidden = [m for m in masters if m.hidden]
        head += "masters: " + ", ".join(m.file for m in listed + hidden) + "\n"
        head += f"quick: {min(st['quick'], len(listed))}\n"
        with open(os.path.join(d, "stencil.txt"), "w", encoding="utf-8", newline="\n") as fh:
            fh.write(head)
        print(f"{folder}: {len(listed)} masters" + (f" (+{len(hidden)} verborgen)" if hidden else ""))
    if bad:
        print("(unvollständig: fehlende Module oben)")


if __name__ == "__main__":
    main()

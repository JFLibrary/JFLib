#!/usr/bin/env python3
# make_directions.py -- (JD48) writes the masters of the map stencils (Weitere Shapes › Pläne und Grundrisse › Karte,
# category `directions`; FEATURES.md 4.2 and 4.8: SH-216 to SH-221) from the tables in dir_common/sym_*.py.
# Deterministic; run it after a change there and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_directions.py [MODULE ...]
#
# Do not edit the .master and .svg files of the map_* folders by hand (their first line says so); stencil.txt is
# written here as well.  With module names only their masters (and stencil.txt) are written.  The kinds of masters
# and their rules are in dir_common/dcommon.py and stencils/README.md, "Karte und Wegbeschreibung (JD48)".
#
# NameU are unique over all stencils (a drawing may hold masters of several stencils, and Visio puts a master of the
# same NameU in a drawing in place of another): the masters of these stencils take terms of their own ("Map ...",
# "3-D ...", "... sign"); copies of the same master in two of them have the same name and QuickInfo.  Check:
# diagramiotest --check --only stencils/directions/names.

import importlib
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "dir_common"))

import dcommon as C  # noqa: E402  (dir_common/dcommon.py)

LANGS = C.LANGS
T = C.kw

STENCILS = [
    {"folder": "map_recreation", "stencil": "Recreation Shapes", "id": "SH-216",
     "names": T("Freizeitanlagen", "Recreation Facilities", "Instalaciones recreativas", "Strutture ricreative", "Équipements de loisirs"),
     "modules": ["sym_recreation", "sym_recreation2"], "quick": 4,
     "comment": "Freizeitanlagen (SH-216, JD48; Visio: Freizeitanlagen-Shapes): eigene Piktogramme auf Kacheln für Freizeit- und\n"
                "Wanderkarten.  Geschrieben von make_directions.py aus dir_common/sym_recreation*.py."},
    {"folder": "map_landmarks", "stencil": "Landmark Shapes", "id": "SH-217",
     "names": T("Markante Gebäude", "Landmarks", "Lugares destacados", "Luoghi di riferimento", "Points de repère"),
     "modules": ["sym_landmarks", "sym_landmarks2"], "quick": 4,
     "comment": "Markante Gebäude (SH-217, JD48; Visio: Shapes für markante Gebäude o.ä.): Verkehrsknoten, Gebäude, Bäume,\n"
                "Gewässer, Nordpfeil und Maßstab als 3D-Symbole (JD37) für Wegbeschreibungen.  Geschrieben von\n"
                "make_directions.py aus dir_common/sym_landmarks*.py."},
    {"folder": "map_metro", "stencil": "Metro Shapes", "id": "SH-218",
     "names": T("Stadtbahn", "Metro", "Metro", "Metropolitana", "Métro"),
     "modules": ["sym_metro", "sym_metro2"], "quick": 4,
     "comment": "Stadtbahn (SH-218, JD48; Visio: Stadtbahn-Shapes): Linien, Kurven und Stationen für Liniennetzpläne; Linien\n"
                "verbinden sich, Stationen rasten in die Linie ein.  Geschrieben von make_directions.py aus\n"
                "dir_common/sym_metro*.py."},
    {"folder": "map_roads", "stencil": "Road Shapes", "id": "SH-219",
     "names": T("Straßen", "Roads", "Carreteras", "Strade", "Routes"),
     "modules": ["sym_roads", "sym_roads2"], "quick": 4,
     "comment": "Straßen (SH-219, JD48; Visio: Straßen-Shapes): Straßen, Kurven, Kreuzungen und Anschlussstellen für\n"
                "Wegbeschreibungen; Straßen fügen sich an Kreuzungen und aneinander.  Geschrieben von make_directions.py aus\n"
                "dir_common/sym_roads*.py."},
    {"folder": "map_transport", "stencil": "Transportation Shapes", "id": "SH-220",
     "names": T("Verkehr", "Transportation", "Transporte", "Trasporti", "Transports"),
     "modules": ["sym_traffic", "sym_traffic2"], "quick": 4,
     "comment": "Verkehr (SH-220, JD48; Visio: Verkehrs-Shapes): Verkehrszeichen nach dem Wiener Übereinkommen (StVO-ähnlich),\n"
                "Gleise, Straßen mit Straßenart, Kreuzungen und Ortspunkt.  Geschrieben von make_directions.py aus\n"
                "dir_common/sym_traffic*.py."},
    {"folder": "map_directions_3d", "stencil": "Directional Map Shapes 3-D", "id": "SH-221",
     "names": T("Wegbeschreibung 3D", "Directional map 3-D", "Mapa de indicaciones 3D", "Mappa stradale 3D", "Plan d'accès 3D"),
     "modules": ["sym_3d", "sym_3d2"], "quick": 4,
     "comment": "Wegbeschreibung 3D (SH-221, JD48; Visio: Wegbeschreibungs-Shapes 3D): isometrische Kacheln (Straßen, Kreuzungen,\n"
                "Brücke, Fluss), Gebäude, Fahrzeuge und Bäume für Anfahrtsskizzen.  Geschrieben von make_directions.py aus\n"
                "dir_common/sym_3d*.py."},
]


def symbols_of(st):
    """the masters of a stencil's modules in order (mod, master) pairs; a module that is not there yet is left out
    with a note, one that does not load stops the run with a message (exit 1)"""
    out = []
    ok = True
    for mod in st["modules"]:
        if not os.path.exists(os.path.join(HERE, "dir_common", mod + ".py")):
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
        C.PC.TAG = "JD48"
        bad |= not complete and not only
        masters = [x for _, x in pairs]
        if not masters:
            continue
        os.makedirs(d, exist_ok=True)
        seen_f, seen_n = set(), set()
        for m in masters:
            if m.file in seen_f or m.name_u in seen_n:
                raise SystemExit(f"{folder}: doppelt {m.file} / {m.name_u}")
            seen_f.add(m.file)
            seen_n.add(m.name_u)
        if not only:
            for f in os.listdir(d):
                if (f.endswith(".master") and f[:-7] not in seen_f) or (f.endswith(".svg") and f[:-4] not in seen_f):
                    os.remove(os.path.join(d, f))
        for mod, m in pairs:
            if only and mod not in only:
                continue
            with open(os.path.join(d, m.file + ".master"), "w", encoding="utf-8", newline="\n") as fh:
                fh.write(m.render(C.GEN))
            if getattr(m, "svg_text", None):
                with open(os.path.join(d, m.file + ".svg"), "w", encoding="utf-8", newline="\n") as fh:
                    fh.write(m.svg_text)
        head = f"# Erzeugt von stencils/{C.GEN} (JD48) -- nicht von Hand ändern.\n"
        head += "".join(f"# {l}\n" for l in st["comment"].splitlines())
        head += f"stencil: {st['stencil']}\nfile: {folder}\n"
        head += "".join(f"name.{l}: {st['names'][l]}\n" for l in LANGS)
        head += "category: directions\n"
        head += "masters: " + ", ".join(m.file for m in masters) + "\n"
        head += f"quick: {st['quick']}\n"
        with open(os.path.join(d, "stencil.txt"), "w", encoding="utf-8", newline="\n") as fh:
            fh.write(head)
        print(f"{folder}: {len(masters)} Master")
    if bad:
        raise SystemExit(1)


if __name__ == "__main__":
    main()

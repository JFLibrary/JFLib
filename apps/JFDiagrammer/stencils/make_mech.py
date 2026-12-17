#!/usr/bin/env python3
# make_mech.py -- (JD41) writes the masters of the mechanical engineering stencils (Weitere Shapes ›
# Konstruktion › Maschinenbau, FEATURES.md 4.6, SH-077 to SH-084) from the tables in
# mech_common/sym_*.py.  Deterministic; run it after a change there and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_mech.py [MODULE ...]
#
# Do not edit the .master files of the fluid_* and mech_* folders by hand (their first line says so);
# stencil.txt is written here as well.  With module names only their masters (and stencil.txt) are
# written.  The rules every master follows are in stencils/README.md, "Maschinenbau (JD41)".
#
# Three families, each with its own helpers in mech_common/:
#
# - Fluid power after ISO 1219-1 (fluid.py; stencils fluid_equipment, fluid_valve_kit,
#   fluid_valves): symbols as the process engineering ones of JD38 (make_pid.Sym, written by
#   make_pid.write_master): drawn on the 5 mm grid in a box of multiples of 10 mm, the ports
#   (connection points) on the grid, lines from the connector list, bodies tinted, solid marks in the
#   part Ink, variants in the shape data and the context menu.  Lines are dynamic connectors
#   (working, pilot, drain and electric lines; the dashes are pattern masters as JD38's signal
#   lines) whose ends glue to the ports; valves and other inline parts set in a line split it and
#   sit in it (ShapeSplit, User.JFD_InLine, diagram_core::autoconn::insert_inline).  A directional
#   control valve is generated from its switching positions (fluid.valve): boxes of 20 mm, flow
#   paths, blocked ports, the actuators of both ends and the port numbers of ISO 5599-3.
# - Standard parts after ISO 128 and ISO 6410 (parts.py; stencils mech_springs, mech_screws,
#   mech_screws2): drawn to scale in real sizes from shape data (thread size, length, bearing
#   dimensions), visible edges in the design's line, thin lines (thread roots) in the part Thin,
#   centre lines dash-dot in the part Axis.  The size is a list in the shape data and a submenu.
# - Annotation symbols on paper (annot.py; stencils mech_tolerances, mech_welding): geometrical
#   tolerances after ISO 1101, datums after ISO 5459, surface texture after ISO 1302 / ISO 21920-1,
#   welding symbols after ISO 2553 (system A); sizes in paper millimetres (User.U, 1 mm, or 0.04 in in
#   the US measure, times the page's scale), frames and fields from shape data, leaders with
#   filled arrowheads as the callouts of JD31.

import importlib
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "mech_common"))
sys.path.insert(0, os.path.join(HERE, "elec_common"))

import make_pid as P  # noqa: E402
import plans_common as PC  # noqa: E402

GEN = "# Erzeugt von stencils/make_mech.py (JD41) -- nicht von Hand ändern.\n"
# the writers of make_pid and plans_common put their own head line: ours
P.GEN = GEN
PC.TAG = "JD41"

T = P.T
LANGS = P.LANGS

STENCILS = [
    {
        "folder": "fluid_equipment",
        "stencil": "Fluid Power - Equipment",
        "names": T("Fluidtechnik – Geräte", "Fluid Power – Equipment", "Neumática e hidráulica – Equipos",
                   "Oleodinamica e pneumatica – Apparecchi", "Hydraulique et pneumatique – Appareils"),
        "modules": ["sym_fluid_equipment", "sym_fluid_equipment2"],
        "quick": 4,
        "comment": "Fluidtechnik – Geräte (SH-079, JD41; Visio: Pneumatik/Hydraulik - Geräte): Druckquellen, Pumpen,\n"
                   "Motoren, Zylinder, Behälter, Aufbereitung und Messgeräte nach ISO 1219-1, neu gezeichnet.\n"
                   "Geschrieben von make_mech.py aus mech_common/sym_fluid_equipment*.py.",
    },
    {
        "folder": "fluid_valve_kit",
        "stencil": "Fluid Power - Valve Assembly",
        "names": T("Fluidtechnik – Ventilbaukasten", "Fluid Power – Valve Kit", "Neumática e hidráulica – Kit de válvulas",
                   "Oleodinamica e pneumatica – Kit valvole", "Hydraulique et pneumatique – Kit de distributeurs"),
        "modules": ["sym_fluid_kit", "sym_fluid_kit2"],
        "quick": 4,
        "comment": "Fluidtechnik – Ventilbaukasten (SH-080, JD41; Visio: Pneumatik/Hydraulik - Ventilanordnung): Leitungen,\n"
                   "Ventilkörper, Schaltfelder, Feldeinsätze und Betätigungen nach ISO 1219-1, neu gezeichnet.\n"
                   "Geschrieben von make_mech.py aus mech_common/sym_fluid_kit*.py.",
    },
    {
        "folder": "fluid_valves",
        "stencil": "Fluid Power - Valves",
        "names": T("Fluidtechnik – Ventile", "Fluid Power – Valves", "Neumática e hidráulica – Válvulas",
                   "Oleodinamica e pneumatica – Valvole", "Hydraulique et pneumatique – Distributeurs et valves"),
        "modules": ["sym_fluid_valves", "sym_fluid_valves2"],
        "quick": 4,
        "comment": "Fluidtechnik – Ventile (SH-081, JD41; Visio: Pneumatik/Hydraulik - Ventile): Wege-, Sperr-, Druck-\n"
                   "und Stromventile nach ISO 1219-1, neu gezeichnet; Betätigungen und Schaltstellungen im Kontextmenü.\n"
                   "Geschrieben von make_mech.py aus mech_common/sym_fluid_valves*.py.",
    },
    {
        "folder": "mech_springs",
        "stencil": "Springs and Bearings",
        "names": T("Federn und Lager", "Springs and Bearings", "Resortes y rodamientos", "Molle e cuscinetti",
                   "Ressorts et roulements"),
        "modules": ["sym_springs", "sym_springs2"],
        "quick": 4,
        "comment": "Federn und Lager (SH-077, JD41): Wälzlager (ISO 8826), Federn (ISO 2162), Zahnrad (ISO 2203) und\n"
                   "Formelemente an Wellen und Bohrungen (ISO 128, ISO 6410, ISO 6411), maßstäblich aus den Shape-Daten.\n"
                   "Geschrieben von make_mech.py aus mech_common/sym_springs*.py.",
    },
    {
        "folder": "mech_tolerances",
        "stencil": "Geometric Dimensioning and Tolerancing",
        "names": T("Form- und Lagetoleranzen", "Geometrical Tolerancing", "Tolerancias geométricas", "Tolleranze geometriche",
                   "Tolérancement géométrique"),
        "modules": ["sym_gdt", "sym_gdt2"],
        "quick": 4,
        "comment": "Form- und Lagetoleranzen (SH-078, JD41; Visio: Geometrische Bemaßungen und Toleranzen):\n"
                   "Toleranzrahmen (ISO 1101), Bezüge (ISO 5459), Oberflächenangaben (ISO 1302) und Maßzeichen.\n"
                   "Geschrieben von make_mech.py aus mech_common/sym_gdt*.py.",
    },
    {
        "folder": "mech_screws",
        "stencil": "Fasteners 1",
        "names": T("Schrauben und Muttern", "Bolts, Screws and Nuts", "Tornillos y tuercas", "Viti e dadi", "Vis et écrous"),
        "modules": ["sym_screws", "sym_screws2"],
        "quick": 4,
        "comment": "Schrauben und Muttern (SH-082, JD41; Visio: Schrauben 1): Schrauben und Muttern in Ansicht und\n"
                   "Draufsicht, maßstäblich aus Gewindegröße und Länge (ISO 4014/4017, 4032, 4762 ...), vereinfacht\n"
                   "nach ISO 6410.  Geschrieben von make_mech.py aus mech_common/sym_screws*.py.",
    },
    {
        "folder": "mech_screws2",
        "stencil": "Fasteners 2",
        "names": T("Gewindestifte, Niete, Scheiben", "Set Screws, Rivets, Washers", "Prisioneros, remaches, arandelas",
                   "Grani, rivetti, rondelle", "Vis sans tête, rivets, rondelles"),
        "modules": ["sym_screws3", "sym_screws4"],
        "quick": 4,
        "comment": "Gewindestifte, Niete, Scheiben (SH-083, JD41; Visio: Schrauben 2): Gewindestifte, Niete, Scheiben,\n"
                   "Stifte und Bolzen, maßstäblich aus den Shape-Daten.  Geschrieben von make_mech.py aus\n"
                   "mech_common/sym_screws3.py und sym_screws4.py.",
    },
    {
        "folder": "mech_welding",
        "stencil": "Welding Symbols",
        "names": T("Schweißsymbole", "Welding Symbols", "Símbolos de soldadura", "Simboli di saldatura", "Symboles de soudage"),
        "modules": ["sym_weld", "sym_weld2"],
        "quick": 4,
        "comment": "Schweißsymbole (SH-084, JD41): Schweißangaben nach ISO 2553 (System A) mit Pfeil-, Bezugs- und\n"
                   "Kennlinie, Nahtsymbole und Zusatzzeichen.  Geschrieben von make_mech.py aus mech_common/sym_weld*.py.",
    },
]


def symbols_of(st):
    """the symbols of a stencil's modules in order (mod, sym) pairs; a module that is not there yet is
    left out with a note, one that does not load stops the run with a message (exit 1)"""
    out = []
    ok = True
    for mod in st["modules"]:
        if not os.path.exists(os.path.join(HERE, "mech_common", mod + ".py")):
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


def file_of(s):
    return s.file


def nameu_of(s):
    return s.nameu if isinstance(s, P.Sym) else s.name_u


def write(folder, s):
    if isinstance(s, P.Sym):
        P.write_master(folder, s)
    else:
        os.makedirs(os.path.join(HERE, folder), exist_ok=True)
        with open(os.path.join(HERE, folder, s.file + ".master"), "w", encoding="utf-8", newline="\n") as f:
            f.write(s.render("make_mech.py"))


def main():
    only = set(sys.argv[1:])
    bad = False
    for st in STENCILS:
        if only and not (only & set(st["modules"])):
            continue
        folder = st["folder"]
        d = os.path.join(HERE, folder)
        pairs, complete = symbols_of(st)
        bad |= not complete and not only
        syms = [x for _, x in pairs]
        if not syms:
            continue
        os.makedirs(d, exist_ok=True)
        seen = set()
        for s in syms:
            if file_of(s) in seen or nameu_of(s) in seen:
                raise SystemExit(f"{folder}: doppelt {file_of(s)} / {nameu_of(s)}")
            seen.add(file_of(s))
            seen.add(nameu_of(s))
        if not only:
            for f in os.listdir(d):
                if f.endswith(".master") and f[:-7] not in seen:
                    os.remove(os.path.join(d, f))
        for mod, s in pairs:
            if only and mod not in only:
                continue
            write(folder, s)
        head = GEN + "".join(f"# {l}\n" for l in st["comment"].splitlines())
        head += f"stencil: {st['stencil']}\nfile: {folder}\n" + P.tr5("name", st["names"])
        head += "category: mechanical\n"
        listed = [s for s in syms if not getattr(s, "hidden", False) and getattr(s, "kind", "") != "pattern"]
        hidden = [s for s in syms if s not in listed]
        head += "masters: " + ", ".join(file_of(s) for s in listed + hidden) + "\n"
        head += f"quick: {min(st['quick'], len(listed))}\n"
        with open(os.path.join(d, "stencil.txt"), "w", encoding="utf-8", newline="\n") as f:
            f.write(head)
        print(f"{folder}: {len(listed)} masters" + (f" (+{len(hidden)} verborgen)" if hidden else ""))
    if bad:
        sys.exit(1)


if __name__ == "__main__":
    main()

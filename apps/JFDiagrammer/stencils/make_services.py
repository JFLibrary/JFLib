#!/usr/bin/env python3
# make_services.py -- (JD44) writes the masters of the building services stencils (Pläne und
# Grundrisse › Haustechnik, FEATURES.md 4.8: SH-175, SH-184 to SH-187, SH-201 to SH-206) from the
# tables in svc_common/hs_*.py.  Deterministic; run it after a change there and commit what it
# writes:
#
#     python apps/JFDiagrammer/stencils/make_services.py [MODULE ...]
#
# Do not edit the .master files of these folders by hand (their first line says so); stencil.txt is
# written here as well.  With module names only their masters (and stencil.txt) are written.  The
# rules every master follows are in stencils/README.md, "Haustechnik (JD44)".
#
# Three families:
#
# - Symbols on paper (equipment, sensors, valves, pipe parts, installation symbols): make_pid.Sym
#   written by make_pid.write_master, as the process engineering symbols of JD38 -- the 5 mm grid,
#   lines from the connector list, bodies tinted, solid marks in the part Ink, variants in the shape
#   data and the context menu.  Valves and pipe parts sit in the pipe they are dropped on
#   (ShapeSplit, User.JFD_InLine, diagram_core::autoconn::insert_inline).  Where a JD38 symbol is
#   the same, its drawing and code are shared (share() below) under a NameU of its own.
# - The air side (svc_common/ducts.py): ducts as 1-D shapes on their axis like JD31's walls, in a plan
#   in real sizes (master page 1:50), in a control diagram 20 mm on paper; dampers, volume flow
#   controllers and the parts of an air handling unit dock into them (User.JFD_DockKind 1,
#   diagram_core::plan); fittings and air terminals in real sizes from their shape data.  The kind
#   of air tints them in the colours of DIN EN 16798-3.
# - Sanitary objects and radiators in real sizes on a master page of 1:50 like JD31's furniture
#   (plans_common Master, flat areas with joints).
#
# Pipes are dynamic connectors (JD38's pipes, with the medium of a building's water and heating
# lines); signal lines are JD38's.

import copy
import importlib
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "svc_common"))
sys.path.insert(0, os.path.join(HERE, "pid_common"))
sys.path.insert(0, os.path.join(HERE, "elec_common"))

import make_pid as P  # noqa: E402
import plans_common as PC  # noqa: E402

GEN = "# Erzeugt von stencils/make_services.py (JD44) -- nicht von Hand ändern.\n"
P.GEN = GEN
PC.TAG = "JD44"

T = P.T
LANGS = P.LANGS


def share(module, nameu, new_nameu, file=None, categories=None, defaults=None, **changes):
    """a symbol of JD38's tables (pid_common/<module>.py) under a NameU of its own: the same drawing
    and code, kept apart from the process engineering master in a drawing that has both; defaults:
    {choice name: index} the variant it is dropped as (Visio's own master for that variant).  A
    hidden line pattern master keeps its NameU (the signal lines name it in USE())"""
    m = importlib.import_module(module)
    for s in m.SYMBOLS:
        if s.nameu == nameu:
            c = copy.copy(s)
            c.nameu = new_nameu
            if file:
                c.file = file
            if categories:
                c.categories = categories
            if defaults:
                chs = []
                for ch in c.choices:
                    if ch.name in defaults:
                        ch = copy.copy(ch)
                        ch.default = defaults[ch.name]
                    chs.append(ch)
                c.choices = chs
            for k, v in changes.items():
                setattr(c, k, v)
            c.comment = (s.comment.rstrip() + "\n" if s.comment else "") + f"Zeichnung geteilt mit JD38 ({module}: {nameu})."
            return c
    raise SystemExit(f"share: {module} hat kein {nameu}")


STENCILS = [
    {
        "folder": "svc_electrical",
        "stencil": "Electrical and Telecom",
        "names": T("Elektrik und Telekommunikation", "Electrical and Telecom", "Electricidad y telecomunicaciones",
                   "Elettricità e telecomunicazioni", "Électricité et télécommunications"),
        "modules": ["hs_electrical"],
        "quick": 4,
        "comment": "Elektrik und Telekommunikation (SH-175, JD44): Installationsschaltzeichen nach DIN EN 60617-11, die\n"
                   "es in Elektro-Hausinstallation (SH-E03) nicht gibt; dieselbe Zeichnung wie dort.\n"
                   "Geschrieben von make_services.py aus svc_common/hs_electrical*.py.",
    },
    {
        "folder": "hvac_equipment",
        "stencil": "HVAC Equipment",
        "names": T("HLK-Geräte", "HVAC Equipment", "Equipos de climatización", "Apparecchiature HVAC", "Équipements CVC"),
        "modules": ["hs_equipment"],
        "quick": 4,
        "comment": "HLK-Geräte (SH-184, JD44; Visio: HKL-Elemente): Pumpen, Ventilatoren, Verdichter und Geräte der\n"
                   "Lüftungs- und Klimatechnik als Symbole (ISO 10628-2, DIN EN 12792).\n"
                   "Geschrieben von make_services.py aus svc_common/hs_equipment*.py.",
    },
    {
        "folder": "hvac_ducts",
        "stencil": "HVAC Ductwork",
        "names": T("HLK-Kanäle", "HVAC Ductwork", "Conductos de climatización", "Canali HVAC", "Gaines CVC"),
        "modules": ["hs_ducts"],
        "quick": 4,
        "comment": "HLK-Kanäle (SH-185, JD44; Visio: HKL-Rohre): Luftkanäle und Formstücke in echten Maßen (Seite 1:50);\n"
                   "Klappen und Volumenstromregler docken in den Kanal.  Geschrieben von make_services.py aus\n"
                   "svc_common/hs_ducts*.py.",
    },
    {
        "folder": "hvac_controls",
        "stencil": "HVAC Controls",
        "names": T("HLK-Regelung", "HVAC Controls", "Control de climatización", "Regolazione HVAC", "Régulation CVC"),
        "modules": ["hs_controls"],
        "quick": 4,
        "comment": "HLK-Regelung (SH-186, JD44; Visio: HKL-Steuerungen): Fühler, Stellglieder und Wirklinien der\n"
                   "Gebäudeautomation als Messstellen nach ISA 5.1 / IEC 62424.  Geschrieben von make_services.py aus\n"
                   "svc_common/hs_controls*.py.",
    },
    {
        "folder": "hvac_schematic",
        "stencil": "HVAC Controls Equipment",
        "names": T("HLK-Anlagenschema", "HVAC Controls Equipment", "Esquema de climatización", "Schema impianto HVAC",
                   "Schéma d'installation CVC"),
        "modules": ["hs_schematic"],
        "quick": 4,
        "comment": "HLK-Anlagenschema (SH-187, JD44; Visio: HKL-Steuerungszubehör): Kanäle und Bauteile einer\n"
                   "Lüftungsanlage nach DIN EN 12792, die in den Kanal docken; Wasserseite mit Pumpen und Ventilen.\n"
                   "Geschrieben von make_services.py aus svc_common/hs_schematic*.py.",
    },
    {
        "folder": "piping_pipes1",
        "stencil": "Pipes and Valves - Pipes 1",
        "names": T("Rohre und Ventile – Rohre 1", "Pipes and Valves – Pipes 1", "Tuberías y válvulas – Tuberías 1",
                   "Tubi e valvole – Tubi 1", "Tuyaux et robinets – Tuyaux 1"),
        "modules": ["hs_pipes1"],
        "quick": 4,
        "comment": "Rohre und Ventile – Rohre 1 (SH-201, JD44): Rohrleitungen nach Medium, Leitungsarten, Kreuzungen,\n"
                   "Abzweige und Rohrhalterungen (ISO 6412, ISO 10628).  Geschrieben von make_services.py aus\n"
                   "svc_common/hs_pipes1*.py.",
    },
    {
        "folder": "piping_pipes2",
        "stencil": "Pipes and Valves - Pipes 2",
        "names": T("Rohre und Ventile – Rohre 2", "Pipes and Valves – Pipes 2", "Tuberías y válvulas – Tuberías 2",
                   "Tubi e valvole – Tubi 2", "Tuyaux et robinets – Tuyaux 2"),
        "modules": ["hs_pipes2"],
        "quick": 4,
        "comment": "Rohre und Ventile – Rohre 2 (SH-202, JD44): Rohrverbindungen und Rohrleitungsteile (DIN 2429,\n"
                   "ISO 6412).  Geschrieben von make_services.py aus svc_common/hs_pipes2*.py.",
    },
    {
        "folder": "piping_valves1",
        "stencil": "Pipes and Valves - Valves 1",
        "names": T("Rohre und Ventile – Ventile 1", "Pipes and Valves – Valves 1", "Tuberías y válvulas – Válvulas 1",
                   "Tubi e valvole – Valvole 1", "Tuyaux et robinets – Robinets 1"),
        "modules": ["hs_valves1"],
        "quick": 4,
        "comment": "Rohre und Ventile – Ventile 1 (SH-203, JD44): Armaturen nach ISO 10628 und DIN 2429.\n"
                   "Geschrieben von make_services.py aus svc_common/hs_valves1*.py.",
    },
    {
        "folder": "piping_valves2",
        "stencil": "Pipes and Valves - Valves 2",
        "names": T("Rohre und Ventile – Ventile 2", "Pipes and Valves – Valves 2", "Tuberías y válvulas – Válvulas 2",
                   "Tubi e valvole – Valvole 2", "Tuyaux et robinets – Robinets 2"),
        "modules": ["hs_valves2"],
        "quick": 4,
        "comment": "Rohre und Ventile – Ventile 2 (SH-204, JD44): Ventile mit ihren Antrieben (ISO 10628, ISA 5.1).\n"
                   "Geschrieben von make_services.py aus svc_common/hs_valves2*.py.",
    },
    {
        "folder": "sanitary",
        "stencil": "Plumbing",
        "names": T("Sanitär und Heizung", "Plumbing and Heating", "Fontanería y calefacción", "Sanitari e riscaldamento",
                   "Sanitaire et chauffage"),
        "modules": ["hs_sanitary"],
        "quick": 4,
        "comment": "Sanitär und Heizung (SH-205, JD44; Visio: Sanitär): Sanitärobjekte und Heizkörper in echten Maßen\n"
                   "(Seite 1:50, DIN 1356), Speicher und Geräte.  Geschrieben von make_services.py aus\n"
                   "svc_common/hs_sanitary*.py.",
    },
    {
        "folder": "hvac_diffusers",
        "stencil": "Registers Grills and Diffusers",
        "names": T("Luftdurchlässe und Gitter", "Air Terminals and Grilles", "Difusores y rejillas", "Diffusori e griglie",
                   "Diffuseurs et grilles"),
        "modules": ["hs_diffusers"],
        "quick": 4,
        "comment": "Luftdurchlässe und Gitter (SH-206, JD44; Visio: Schieber, Gitter und Diffusoren): Zu- und\n"
                   "Abluftdurchlässe in echten Maßen (Seite 1:50) mit Luftart und Volumenstrom.\n"
                   "Geschrieben von make_services.py aus svc_common/hs_diffusers*.py.",
    },
]


def symbols_of(st):
    """the symbols of a stencil's modules in order, (mod, sym) pairs; a module that is not there is
    left out with a note, one that does not load stops the run with a message (exit 1)"""
    out = []
    ok = True
    for mod in st["modules"]:
        if not os.path.exists(os.path.join(HERE, "svc_common", mod + ".py")):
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
            f.write(s.render("make_services.py"))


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
        head += "category: services\n"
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

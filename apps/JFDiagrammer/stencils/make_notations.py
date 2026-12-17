#!/usr/bin/env python3
# make_notations.py -- (JD43) writes the masters and stencil.txt of the flowchart norms and the older
# software notations.  Deterministic; run it after a change in one of the modules and commit what it
# writes:
#
#     python apps/JFDiagrammer/stencils/make_notations.py [MODULE ...]
#
# Without arguments every stencil, else only those of the modules named (nt_idef0, nt_sdl ...).  Do not
# edit the .master files of these folders by hand.  The stencils (stencils/README.md, "Flussdiagramm-
# Normen und ältere Notationen (JD43)"):
#
#   nt_idef0     idef0           SH-017  IDEF0 (FIPS 183 / IEEE 1320.1)       flowchart
#   nt_sdl       sdl             SH-020  SDL (ITU-T Z.100)                    flowchart
#   nt_flowmisc  flowchart_misc  SH-022  ISO 5807, ANSI X3.5, generic         flowchart
#   nt_express   express_g       SH-279  EXPRESS-G (ISO 10303-11 Annex D)     software
#   nt_jackson   jackson         SH-280  JSP / JSD                            software
#   nt_orm       orm             SH-281  ORM 2 (Halpin)                       software
#   nt_room      room            SH-282  ROOM (Selic, Gullekson, Ward)        software
#
# Each module has masters(), ORDER and HEAD; shared helpers in nt_common.py (on bp_common.py).

import importlib
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import nt_common as c  # noqa: E402

GEN = "make_notations.py"
MODULES = ["nt_idef0", "nt_sdl", "nt_flowmisc", "nt_express", "nt_jackson", "nt_orm", "nt_room"]


def main(argv):
    names = argv or MODULES
    for name in names:
        if name not in MODULES:
            raise SystemExit(f"{GEN}: unbekanntes Modul {name} (bekannt: {', '.join(MODULES)})")
        here = os.path.dirname(os.path.abspath(__file__))
        if not os.path.exists(os.path.join(here, name + ".py")):
            print(f"{name}: fehlt noch")
            continue
        mod = importlib.import_module(name)
        c.write(mod.FOLDER, GEN, mod.HEAD, mod.masters(), mod.ORDER)


if __name__ == "__main__":
    main(sys.argv[1:])

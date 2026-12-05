#!/usr/bin/env python3
# make_six_sigma.py -- (JD36) writes the stencil "Six Sigma flowchart shapes" (SH-040, stencils/six_sigma_flow):
# the fourteen shapes of the basic flowchart (SH-021, stencils/flowchart, ISO 5807) as copies with the same
# NameU, gathered for Six Sigma flows (FEATURES.md 4.5: "Gleiche 14 Shapes wie SH-021").  A shape dropped
# from either stencil is the same master in the drawing.  Deterministic; run it after a change of the
# flowchart masters and commit what it writes:
#
#     python apps/JFDiagrammer/stencils/make_six_sigma.py

import bp_common as bp
from bp_common import T

FOLDER = "six_sigma_flow"
GEN = "make_six_sigma.py"
FLOWCHART = ["process", "decision", "subprocess", "start_end", "document", "data", "database", "external_data",
             "custom_1", "custom_2", "custom_3", "custom_4", "on_page_reference", "off_page_reference"]

HEAD = dict(stencil="Six Sigma Flowchart Shapes", file=FOLDER, category="business", quick=6,
            name=T("Six Sigma-Flussdiagramm-Shapes", "Six Sigma flowchart shapes", "Formas de diagrama de flujo Six Sigma",
                   "Forme per diagrammi di flusso Six Sigma", "Formes de diagramme de flux Six Sigma"),
            comment="Six Sigma-Flussdiagramm-Shapes (SH-040, JD36): die vierzehn Shapes des Standardflussdiagramms (SH-021,\n"
                    "ISO 5807) als Kopien mit gleichem NameU, für Six-Sigma-Abläufe zusammengestellt.")


def main():
    bp.write(FOLDER, GEN, HEAD, [bp.Copy("flowchart", f, "Shapes des Standardflussdiagramms (SH-021)") for f in FLOWCHART])


if __name__ == "__main__":
    main()

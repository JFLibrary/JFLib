"""(engine wave 1) The roads without paving out of the town's plan: content/stadt/citymap.jfs -> content/stadt/ungepflastert.txt, for the dust
behind what drives there (src/stadtrauch.rs).  Run it again when the plan changes:

  python apps/game2/tools/ungepflastert.py
"""
import pathlib
import re

STADT = pathlib.Path(__file__).resolve().parent.parent / "content" / "stadt"


def main():
    zeilen = ["# the roads of gravel and earth (tools/ungepflastert.py from citymap.jfs): half the width, then x z of their points"]
    for z in (STADT / "citymap.jfs").read_text(encoding="utf-8").splitlines():
        if not re.search(r'surface: "(gravel|earth)"', z) or "points: [[" not in z:
            continue
        breit = float(re.search(r"width: ([0-9.]+)", z).group(1))
        punkte = re.search(r"points: (\[\[.*?\]\])", z).group(1)
        zahlen = re.findall(r"-?[0-9]+\.?[0-9]*", punkte)
        zeilen.append(" ".join([f"{breit / 2:g}"] + [f"{float(v):g}" for v in zahlen]))
    ziel = STADT / "ungepflastert.txt"
    ziel.write_text("\n".join(zeilen) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(zeilen) - 1} Wege in {ziel}, {ziel.stat().st_size} Bytes")


if __name__ == "__main__":
    main()

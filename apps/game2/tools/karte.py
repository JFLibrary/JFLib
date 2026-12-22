#!/usr/bin/env python3
"""karte.py -- the town's plan as the player has it in the pocket (key M, src/stadtplan.rs) and the names of the streets the player is
in, derived from the plan of the town (content/stadt/citymap.jfs, GameCAD's export, never edited here):

  content/spiel/stadtplan.jfs    the streets and lanes with their names, widths and middles, the squares, the blocks of houses, the
                                 water, the greens, the wall, the tram's line, the railway, the buildings that stand there already

  python apps/game2/tools/karte.py             write it
  python apps/game2/tools/karte.py --pruefen   compare it with what the plan gives now (exit 1 when it differs)

Ground coordinates [x, z] in metres, x east, z south; rounded to half a metre (a line of the map is wider).  Only the standard library."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from netz import CONTENT, lesen  # noqa: E402

ZIEL = CONTENT / "spiel" / "stadtplan.jfs"
# (the plan has more than the town: ../stadt/stadt_planen.jfs says what is not built yet)
GEBAUT = ["Stadtkirche St. Martin", "Rathaus", "Bahnhof", "Kalmemühle", "Uhrmacherei Haberland"]
# the part of the world the map shows [x0, z0, x1, z1]
RAHMEN = [-960.0, -560.0, 860.0, 900.0]


def duenn(p, eps, ring=False):
    """a line with as few points as stay within eps of it (Douglas and Peucker)"""
    if len(p) < 3:
        return p
    if ring:
        m = max(range(len(p)), key=lambda i: (p[i][0] - p[0][0]) ** 2 + (p[i][1] - p[0][1]) ** 2)
        return duenn(p[:m + 1], eps)[:-1] + duenn(p[m:] + p[:1], eps)[:-1]
    a, b = p[0], p[-1]
    dx, dz = b[0] - a[0], b[1] - a[1]
    l = (dx * dx + dz * dz) ** 0.5

    def weit(q):
        return abs((q[0] - a[0]) * dz - (q[1] - a[1]) * dx) / l if l > 0 else ((q[0] - a[0]) ** 2 + (q[1] - a[1]) ** 2) ** 0.5
    i = max(range(1, len(p) - 1), key=lambda k: weit(p[k]))
    if weit(p[i]) <= eps:
        return [a, b]
    return duenn(p[:i + 1], eps)[:-1] + duenn(p[i:], eps)


def z(v):
    v = round(v * 2) / 2
    return str(int(v)) if v == int(v) else f"{v:.1f}"


def pts(p):
    return "[" + ", ".join(f"[{z(a)}, {z(b)}]" for a, b in p) + "]"


def drin(p):
    return any(RAHMEN[0] <= a <= RAHMEN[2] and RAHMEN[1] <= b <= RAHMEN[3] for a, b in p)


def text(plan):
    out = ["// Der Stadtplan des Spielers und die Namen der Straßen, aus dem Plan (../stadt/citymap.jfs) abgeleitet von",
           "// apps/game2/tools/karte.py: nicht von Hand ändern.", "let version = 1", f"let rahmen = [{', '.join(z(v) for v in RAHMEN)}]"]

    def liste(name, was, zeilen):
        out.append(f"// {was}")
        out.append(f"let {name} = [")
        out.extend(f"  {x}," for x in zeilen)
        out.append("]")
    strassen = []
    for s, gasse in [(s, False) for s in plan["streets"]] + [(s, True) for s in plan["lanes"]] + [(s, True) for s in plan["paths"]]:
        if drin(s["points"]):
            strassen.append(f'{{name: "{s["name"]}", breite: {z(s.get("full_width", s["width"]))}, gasse: {"true" if gasse else "false"}, punkte: {pts(duenn(s["points"], 0.4))}}}')
    liste("strassen", "Straßen, Gassen und Wege: die Mitte, die Breite mit den Gehwegen", strassen)
    liste("plaetze", "Plätze", [f'{{name: "{s["name"]}", ring: {pts(duenn(s["ring"], 0.5, True))}}}' for s in plan["squares"] if drin(s["ring"])])
    liste("bloecke", "Häuserblöcke", [f'{{ring: {pts(duenn(s["ring"], 0.7, True))}}}' for s in plan["blocks"] if drin(s["ring"])])
    liste("bauten", "die Bauten mit Namen, die schon stehen", [f'{{name: "{s["name"]}", ring: {pts(s["ring"])}}}' for s in plan["specials"] if s["name"] in GEBAUT])
    liste("gruen", "Gärten, Wiesen, Äcker und Wald", [f'{{name: "{s["name"]}", art: "{s["kind"]}", ring: {pts(duenn(s["ring"], 1.0, True))}}}' for s in plan["greens"] if drin(s["ring"])])
    liste("wasser", "der Mühlgraben und der Teich", [f'{{name: "{s["name"]}", ring: {pts(duenn(s["ring"], 0.7, True))}}}' for s in plan["waters"] if drin(s["ring"])])
    f = plan["rivers"][0]
    out.append("// der Fluss: seine Mitte und seine Breite an jedem Punkt")
    out.append(f'let fluss = {{name: "{f["name"]}", punkte: {pts(f["points"])}, breiten: [{", ".join(z(b) for b in f["widths"])}]}}')
    liste("bruecken", "Brücken", [f'{{name: "{s["name"]}", breite: {z(s["width"])}, punkte: {pts([s["a"], s["b"]])}}}' for s in plan["bridges"]])
    liste("mauern", "die Stadtmauer", [f'{{punkte: {pts(duenn(s["points"], 0.5))}}}' for s in plan["walls"] if s["kind"] == "town_wall"])
    out.append("// die Straßenbahn, die Eisenbahn")
    out.append(f'let bahn = {pts(duenn(plan["trams"][0]["points"], 0.4))}')
    out.append(f'let eisenbahn = {pts(plan["railways"][0]["points"])}')
    return "\n".join(out) + "\n"


def main():
    neu = text(lesen(CONTENT / "stadt" / "citymap.jfs"))
    if "--pruefen" in sys.argv[1:]:
        alt = ZIEL.read_text(encoding="utf-8") if ZIEL.exists() else ""
        if alt != neu:
            print(f"{ZIEL.name}: anders als der Plan; python apps/game2/tools/karte.py")
            return 1
        print(f"{ZIEL.name}: wie der Plan")
        return 0
    ZIEL.write_text(neu, encoding="utf-8", newline="\n")
    print(f"{ZIEL}: {len(neu.encode('utf-8'))} Bytes")
    return 0


if __name__ == "__main__":
    sys.exit(main())

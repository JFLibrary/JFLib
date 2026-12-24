#!/usr/bin/env python3
"""landschaft.py -- what the town's cells leave to the valley, from the plan (the terrain wave): content/landschaft/land.bin.

    python apps/game2/tools/landschaft.py [--pruefen]

The valley's ground (game2_core/tal.rs) is drawn through the town's cells wherever the plan has nothing but land there: meadows,
fields and orchards round the last houses.  This tool reads the ground's areas of every cell (content/stadt/citymap.jfs: ground)
and writes for each whole metre what lies there:

    0  built: pavements, yards, lanes, paths, squares, gardens, graveyards (at the ground's height)
    1  land: meadow, orchard
    2  a roadway or a square that is one (15 cm lower)
    3  the river
    4  a field
    5  the railway's bed
    6  a park's lawn: the town's, but the valley's grass grows through it
    7  a roadway, less than half a metre from land
    8  land, less than a quarter of a metre from a roadway of the town: under its kerb
    9  the castle, its forecourt and its ramp: cut into the hill, metres below the ground's height
   10  land, less than a quarter of a metre from the river: behind the face of a quay wall

land.bin: per block (the town, the hamlets) x0, z0, nx, nz as i32, then row by row runs (u16: length * 16 + class) that fill the
rows; the number of blocks (i32) first.  --pruefen: nothing written, exit 1 when the file is not what the plan gives.
"""
import math
import os
import re
import struct
import sys

HIER = os.path.dirname(os.path.abspath(__file__))
PLAN = os.path.join(HIER, '..', 'content', 'stadt', 'citymap.jfs')
ZIEL = os.path.join(HIER, '..', 'content', 'landschaft', 'land.bin')
WIESEN = ('meadow', 'orchard', 'forest')
# what the castle has as its own ground, along the middles of its walls (content/stadt/schloss_masse.jfs: umriss and gehweg, about ORT)
ORT = (410.0, -345.0)
SCHLOSS = [(ORT[0] + x, ORT[1] + z) for x, z in [(41.1, 22.0)]
           + [(15.5 + 8.475 * math.cos(math.radians(a)), 30.65 + 8.475 * math.sin(math.radians(a))) for a in (-78, -65, -50, -35, -20, -5, 10, 25, 40, 55, 70, 80, 90)]
           + [(10.25, 39.125), (10.25, 42.5), (-50.0, 42.5), (-50.0, 39.8), (-44.25, 39.8), (-44.25, 31.0), (-39.75, 31.0), (-37.75, -42.75), (44.75, -39.75)]]


def klasse(kind, surface):
    if kind == 'land':
        return 1
    if kind == 'green' and surface in WIESEN:
        return 1
    if kind == 'green' and surface == 'field':
        return 4
    if kind == 'green' and surface == 'park':
        return 6
    if kind in ('road', 'plaza'):
        return 2
    if kind == 'water':
        return 3
    if kind == 'rail':
        return 5
    return 0


def im_ring(ring, x, z):
    drin = False
    for a, b in zip(ring, ring[1:] + ring[:1]):
        if (a[1] > z) != (b[1] > z) and x < a[0] + (z - a[1]) * (b[0] - a[0]) / (b[1] - a[1]):
            drin = not drin
    return drin


def bauen():
    text = open(PLAN, encoding='utf-8').read()
    town = re.search(r'^let town = (.*)$', text, re.M).group(1)
    cell = int(float(re.search(r'cell: ([\d.]+)', town).group(1)))
    bloecke = [tuple(int(v) for v in m) for m in re.findall(r'i0: (-?\d+), k0: (-?\d+), i1: (-?\d+), k1: (-?\d+)', town)]
    i = text.index('\nlet ground = [')
    ground = text[i:text.index('\n]', i)]
    flaechen = {}
    for m in re.finditer(r'\{cell: \[(-?\d+), (-?\d+)\], kind: "(\w+)", surface: "(\w+)", area: [\d.]+, rings: (\[.*\])\}', ground):
        c = klasse(m.group(3), m.group(4))
        if c:
            ringe = [[tuple(float(v) for v in p) for p in re.findall(r'\[(-?[\d.]+), (-?[\d.]+)\]', r)] for r in re.findall(r'\[((?:\[[^\[\]]*\](?:, )?)+)\]', m.group(5))]
            flaechen.setdefault((int(m.group(1)), int(m.group(2))), []).append((c, ringe))
    out = [struct.pack('<i', len(bloecke))]
    for nr, (i0, k0, i1, k1) in enumerate(bloecke):
        x0, z0 = i0 * cell, k0 * cell
        nx, nz = (i1 + 1 - i0) * cell + 1, (k1 + 1 - k0) * cell + 1

        def raster(fein):
            # what lies at every 1/fein metre
            bx, bz = (nx - 1) * fein + 1, (nz - 1) * fein + 1
            netz = [bytearray(bx) for _ in range(bz)]
            for (ci, ck), f in flaechen.items():
                if not (i0 <= ci <= i1 and k0 <= ck <= k1):
                    continue
                # (a place on the border of two cells: of the cell to its east, its south; the last ones of the cell before)
                za = ck * cell
                ze = (za + cell) * fein + (1 if ck == k1 else 0)
                xa = ci * cell
                xe = (xa + cell) * fein + (1 if ci == i1 else 0)
                for z in range(za * fein, ze):
                    zz = min(max(z / fein + 1e-3, za + 1e-3), za + cell - 1e-3)
                    for c, ringe in f:
                        schnitte = []
                        for r in ringe:
                            for a, b in zip(r, r[1:] + r[:1]):
                                if (a[1] > zz) != (b[1] > zz):
                                    schnitte.append(a[0] + (zz - a[1]) * (b[0] - a[0]) / (b[1] - a[1]))
                        schnitte.sort()
                        for u, v in zip(schnitte[::2], schnitte[1::2]):
                            # the places in u <= x < v (the cell's last: up to its border)
                            von = max(int(-(-u * fein // 1)), xa * fein)
                            bis = min(int(-(-v * fein // 1)) - 1, xe - 1)
                            if ci == i1 and v >= xa + cell - 1e-6:
                                bis = xe - 1
                            if bis >= von:
                                netz[z - z0 * fein][von - x0 * fein:bis + 1 - x0 * fein] = bytes([c]) * (bis + 1 - von)
            return netz

        netz = raster(1)
        # ---- where land and a roadway meet, to the quarter of a metre
        fein = raster(4)
        LAND, WEG, FLUSS = (1, 4), 2, 3
        rund = [(a, b) for a in range(-2, 3) for b in range(-2, 3) if a * a + b * b <= 4]
        neu = [bytearray(r) for r in netz]
        for z in range(1, nz - 1):
            r = netz[z]
            for x in range(1, nx - 1):
                c = r[x]
                if c == WEG:
                    if (r[x - 1] in LAND or r[x + 1] in LAND or netz[z - 1][x] in LAND or netz[z + 1][x] in LAND) and any(fein[4 * z + a][4 * x + b] in LAND for a, b in rund):
                        neu[z][x] = 7
                elif c in LAND and nr == 0:
                    rundum = (r[x - 1], r[x + 1], netz[z - 1][x], netz[z + 1][x])
                    for was, art in ((WEG, 8), (FLUSS, 10)):
                        if was in rundum and any(fein[4 * z + a][4 * x + b] == was for a, b in ((-1, 0), (1, 0), (0, -1), (0, 1))):
                            neu[z][x] = art
                if 355 < x0 + x < 460 and -390 < z0 + z < -300 and im_ring(SCHLOSS, x0 + x, z0 + z):
                    neu[z][x] = 9
        netz = neu
        out.append(struct.pack('<4i', x0, z0, nx, nz))
        for r in netz:
            a = 0
            while a < nx:
                b = a
                while b < nx and r[b] == r[a]:
                    b += 1
                out.append(struct.pack('<H', (b - a) * 16 + r[a]))
                a = b
        anteil = [sum(r.count(c) for r in netz) / (nx * nz) for c in range(11)]
        print(f'  {nx - 1} x {nz - 1} m: ' + ', '.join(f'{n} {100 * a:.2f} %' for n, a in zip(('gebaut', 'Land', 'Fahrbahn', 'Fluss', 'Feld', 'Bahn', 'Rasen', 'Fahrbahn am Land', 'Land am Bordstein', 'Schloss', 'Land an der Ufermauer'), anteil)))
    return b''.join(out)


def main():
    neu = bauen()
    if '--pruefen' in sys.argv[1:]:
        alt = open(ZIEL, 'rb').read() if os.path.exists(ZIEL) else b''
        print('land.bin: ' + ('wie der Plan' if alt == neu else 'ANDERS als der Plan (tools/landschaft.py laufen lassen)'))
        return 0 if alt == neu else 1
    with open(ZIEL, 'wb') as f:
        f.write(neu)
    print(f'{os.path.normpath(ZIEL)}: {len(neu)} Bytes')
    return 0


if __name__ == '__main__':
    sys.exit(main())

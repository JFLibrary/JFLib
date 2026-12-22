#!/usr/bin/env python3
"""landschaft.py -- what the town's cells leave to the valley, from the plan (the terrain wave): content/landschaft/land.bin.

    python apps/game2/tools/landschaft.py [--pruefen]

The valley's ground (game2_core/tal.rs) is drawn through the town's cells wherever the plan has nothing but land there: meadows,
fields and orchards round the last houses.  This tool reads the ground's areas of every cell (content/stadt/citymap.jfs: ground)
and writes for each whole metre what lies there:

    0  built: pavements, yards, lanes, paths, squares, gardens, parks, graveyards (at the ground's height)
    1  land: meadow, orchard
    2  a roadway or a square that is one (15 cm lower)
    3  the river
    4  a field
    5  the railway's bed

land.bin: per block (the town, the hamlets) x0, z0, nx, nz as i32, then row by row runs (u16: length * 8 + class) that fill the
rows; the number of blocks (i32) first.  --pruefen: nothing written, exit 1 when the file is not what the plan gives.
"""
import os
import re
import struct
import sys

HIER = os.path.dirname(os.path.abspath(__file__))
PLAN = os.path.join(HIER, '..', 'content', 'stadt', 'citymap.jfs')
ZIEL = os.path.join(HIER, '..', 'content', 'landschaft', 'land.bin')
WIESEN = ('meadow', 'orchard', 'forest')


def klasse(kind, surface):
    if kind == 'land':
        return 1
    if kind == 'green' and surface in WIESEN:
        return 1
    if kind == 'green' and surface == 'field':
        return 4
    if kind in ('road', 'plaza'):
        return 2
    if kind == 'water':
        return 3
    if kind == 'rail':
        return 5
    return 0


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
    for i0, k0, i1, k1 in bloecke:
        x0, z0 = i0 * cell, k0 * cell
        nx, nz = (i1 + 1 - i0) * cell + 1, (k1 + 1 - k0) * cell + 1
        netz = [bytearray(nx) for _ in range(nz)]
        for (ci, ck), f in flaechen.items():
            if not (i0 <= ci <= i1 and k0 <= ck <= k1):
                continue
            # (a place on the border of two cells: of the cell to its east, its south; the last ones of the cell before)
            za = ck * cell
            ze = za + cell + (1 if ck == k1 else 0)
            xa = ci * cell
            xe = xa + cell + (1 if ci == i1 else 0)
            for z in range(za, ze):
                zz = min(max(z + 1e-3, za + 1e-3), za + cell - 1e-3)
                for c, ringe in f:
                    schnitte = []
                    for r in ringe:
                        for a, b in zip(r, r[1:] + r[:1]):
                            if (a[1] > zz) != (b[1] > zz):
                                schnitte.append(a[0] + (zz - a[1]) * (b[0] - a[0]) / (b[1] - a[1]))
                    schnitte.sort()
                    for u, v in zip(schnitte[::2], schnitte[1::2]):
                        # the whole metres in u <= x < v (the cell's last: up to its border)
                        von = max(int(-(-u // 1)), xa)
                        bis = min(int(-(-v // 1)) - 1, xe - 1)
                        if ci == i1 and v >= xa + cell - 1e-6:
                            bis = xe - 1
                        for x in range(von, bis + 1):
                            netz[z - z0][x - x0] = c
        out.append(struct.pack('<4i', x0, z0, nx, nz))
        for r in netz:
            a = 0
            while a < nx:
                b = a
                while b < nx and r[b] == r[a]:
                    b += 1
                out.append(struct.pack('<H', (b - a) * 8 + r[a]))
                a = b
        anteil = [sum(r.count(c) for r in netz) / (nx * nz) for c in range(6)]
        print(f'  {nx - 1} x {nz - 1} m: ' + ', '.join(f'{n} {100 * a:.1f} %' for n, a in zip(('gebaut', 'Land', 'Fahrbahn', 'Fluss', 'Feld', 'Bahn'), anteil)))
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

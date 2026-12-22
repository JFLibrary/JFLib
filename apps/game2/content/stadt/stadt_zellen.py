#!/usr/bin/env python3
"""stadt_zellen.py MODELTOOL OUT [--zellen I,K;I,K ...] [--rand M] [--neben N] -- the whole town of game 2, one cell per run.

Every cell of the town, of its hamlets (citymap.jfs: town.cells, town.hamlets) and the estate's (stadtplan.jfs: GUT) is built by stadt.jfs in a run of its
own (the whole town is more triangles than one run of modeltool may make), with the fit check (stadt.jfs asks for it:
model.expect_fit) and the check for bare walls (modeltool --waende, the rules of waende.txt), the houses of a margin of
M metres around the cell as their surroundings (stadt.jfs --param rand=M, default 25; their findings belong to their own
cells).  One run after the other, or N beside each other (about 2 GB each).  Writes OUT/zelle_I_K/ (waende.txt, pruefung.txt and a log per cell) and OUT/zellen.txt:
per cell the houses, the triangles and instances of the cell itself, the findings of the fit check and of the wall check,
the time and (before wave 5) the triangles of all meshes the run made, intermediate ones included (modeltool's limit of a
run, 24 million); the sums at the end.  Exit code 0 when every cell built without a finding, 1 otherwise.

    python apps/game2/content/stadt/stadt_zellen.py build/release/win/modeltool.exe build/stadt_zellen
"""
import os
import re
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
CELL = 128


def blocks():
    text = open(os.path.join(HERE, 'citymap.jfs'), encoding='utf-8').read()
    m = re.search(r'^let town = \{cell: [\d.]+, cells: \{i0: (-?\d+), k0: (-?\d+), i1: (-?\d+), k1: (-?\d+)\}(?:, hamlets: \[(.*?)\])?', text, re.M)
    out = [('Stadt', tuple(int(x) for x in m.groups()[:4]))]
    for h in re.finditer(r'\{i0: (-?\d+), k0: (-?\d+), i1: (-?\d+), k1: (-?\d+)\}', m.group(5) or ''):
        out.append(('Weiler', tuple(int(x) for x in h.groups())))
    # (the estate Lindenhof: a cell of its own outside the town)
    text = open(os.path.join(HERE, 'stadtplan.jfs'), encoding='utf-8').read()
    m = re.search(r'^let GUT = \{i0: (-?\d+), k0: (-?\d+), i1: (-?\d+), k1: (-?\d+)\}', text, re.M)
    out.append(('Gut', tuple(int(x) for x in m.groups())))
    return out


def main():
    args = sys.argv[1:]
    if len(args) < 2:
        print(__doc__)
        return 2
    tool, out = os.path.abspath(args[0]), args[1]
    rand = 25
    only = None
    neben = 1
    i = 2
    while i < len(args):
        if args[i] == '--rand':
            rand = float(args[i + 1])
            i += 2
        elif args[i] == '--neben':
            neben = int(args[i + 1])
            i += 2
        elif args[i] == '--zellen':
            only = [tuple(int(x) for x in z.split(',')) for z in args[i + 1].split(';') if z]
            i += 2
        else:
            print(f'unbekannt: {args[i]}')
            return 2
    os.makedirs(out, exist_ok=True)
    cells = []
    for name, (i0, k0, i1, k1) in blocks():
        for k in range(k0, k1 + 1):
            for i in range(i0, i1 + 1):
                if only is None or (i, k) in only:
                    cells.append((name, i, k))
    repo = os.path.abspath(os.path.join(HERE, '..', '..', '..', '..'))
    script = os.path.relpath(os.path.join(HERE, 'stadt.jfs'), repo).replace('\\', '/')
    t_all = time.time()

    def zelle(c):
        name, i, k = c
        d = os.path.join(out, f'zelle_{i}_{k}')
        x0, z0 = i * CELL, k * CELL
        cmd = [tool, script, '--param', f'i0={i}', '--param', f'k0={k}', '--param', f'rand={rand:g}', '--waende',
               '--waende-bereich', f'{x0},{z0},{x0 + CELL},{z0 + CELL}', '--out', os.path.abspath(d)]
        t0 = time.time()
        p = subprocess.run(cmd, cwd=repo, capture_output=True, text=True, encoding='utf-8', errors='replace')
        dt = time.time() - t0
        log = p.stdout + p.stderr
        os.makedirs(d, exist_ok=True)
        open(os.path.join(d, 'lauf.txt'), 'w', encoding='utf-8').write(log)
        zl = re.search(rf'^\s*Zelle {i},{k}: (\d+) Instanzen (\{{.*?\}}), (\d+) Dreiecke$', log, re.M)
        ja = re.search(r'^\s*Dreiecke je Art: (\{.*\})$', log[zl.end():] if zl else '', re.M)
        hof_i = re.search(r'\bhof: (\d+)', zl.group(2)) if zl else None
        hof_d = re.search(r'\bhof: (\d+)', ja.group(1)) if ja else None
        hs = re.search(r'Stadt: Zellen .*?: (\d+) Häuser', log)
        fit = re.search(r'Passung: .*?; (\d+) Befunde', log)
        wa = re.search(r'Kahle Wände .*?; (\d+) Befunde', log)
        ar = re.search(r'Dreiecke mit Zwischenständen: (\d+)', log)
        row = {
            'name': name, 'i': i, 'k': k, 'exit': p.returncode, 'haeuser': int(hs.group(1)) if hs else 0,
            'instanzen': int(zl.group(1)) if zl else 0, 'arten': zl.group(2) if zl else '', 'dreiecke': int(zl.group(3)) if zl else 0,
            'passung': int(fit.group(1)) if fit else -1, 'waende': int(wa.group(1)) if wa else -1, 's': dt,
            'hoefe': int(hof_i.group(1)) if hof_i else 0, 'hof_dreiecke': int(hof_d.group(1)) if hof_d else 0,
            'je_art': ja.group(1) if ja else '',
            'arena': int(ar.group(1)) if ar else 0,
        }
        if p.returncode == 1:
            err = [l for l in log.splitlines() if 'Fehler' in l][:1]
            row['fehler'] = err[0] if err else 'Fehler'
        print(f"{name} {i},{k}: exit {row['exit']}, {row['haeuser']} Häuser, {row['dreiecke']} Dreiecke, {row['instanzen']} Instanzen, "
              f"Passung {row['passung']}, Wände {row['waende']}, Zwischenstände {row['arena']}, {dt:.0f} s{(' ' + row['fehler']) if 'fehler' in row else ''}", flush=True)
        return row

    with ThreadPoolExecutor(neben) as pool:
        rows = list(pool.map(zelle, cells))
    lines = ['Zelle\tExit\tHäuser\tDreiecke\tInstanzen\tHöfe\tDreiecke der Höfe\tPassung\tWände\tSekunden\tZwischenstände\tInstanzen je Art\tDreiecke je Art']
    for r in rows:
        lines.append(f"{r['name']} {r['i']},{r['k']}\t{r['exit']}\t{r['haeuser']}\t{r['dreiecke']}\t{r['instanzen']}\t{r['hoefe']}\t{r['hof_dreiecke']}\t{r['passung']}\t{r['waende']}\t{r['s']:.0f}\t{r['arena']}\t{r['arten']}\t{r['je_art']}")
    tri = sum(r['dreiecke'] for r in rows)
    ins = sum(r['instanzen'] for r in rows)
    bad = [r for r in rows if r['exit'] != 0 or r['passung'] != 0 or r['waende'] != 0]
    dense = max(rows, key=lambda r: r['dreiecke']) if rows else None
    most = max(rows, key=lambda r: r['instanzen']) if rows else None
    near = max(rows, key=lambda r: r['arena']) if rows else None
    lines.append(f"Summe: {len(rows)} Zellen, {sum(r['haeuser'] for r in rows)} Häuser, {tri} Dreiecke, {ins} Instanzen, "
                 f"{sum(r['hoefe'] for r in rows)} Höfe mit {sum(r['hof_dreiecke'] for r in rows)} Dreiecken; "
                 f"am dichtesten {dense['i']},{dense['k']} ({dense['dreiecke']} Dreiecke), die meisten Instanzen {most['i']},{most['k']} ({most['instanzen']}), "
                 f"die meisten Zwischenstände {near['i']},{near['k']} ({near['arena']} Dreiecke); "
                 f"{len(bad)} Zellen mit Befund oder Fehler; {time.time() - t_all:.0f} s")
    open(os.path.join(out, 'zellen.txt'), 'w', encoding='utf-8').write('\n'.join(lines) + '\n')
    print(lines[-1])
    return 0 if not bad else 1


if __name__ == '__main__':
    sys.exit(main())

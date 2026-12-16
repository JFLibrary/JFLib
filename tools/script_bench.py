#!/usr/bin/env python3
"""script_bench.py -- JFScript's speed targets, repeatable (G6 of JFScript's docs/RICHTUNG.md, stage S5;
the results in docs/S5_MEASUREMENTS.md)

    python -u tools/script_bench.py [--runs 5] [--bin DIR] [--only jfs,vm,event,model] [--json OUT]

Runs on Windows and Linux with Python 3 alone, so the same file measures a second machine (a copy of it
with the binaries in one folder, see docs/S5_MEASUREMENTS.md):

- jfs: the loops of RICHTUNG's G2 table (empty, three int operations, three float operations, math.sin
  with two operations), timed inside the script with now(), each run a fresh process; the process's wall
  time as well;
- vm: `scripttest --bench vm` (ns per unit of fuel of JFScript's own programs, what host objects cost);
- event: `script_event_bench` (tools/script_event_bench: a selection_changed handler through Vm::emit in
  a minimal host, three handlers, 1, 10, 1000 and 10 000 selected objects);
- model: `modeltool --bench siedlung.jfs` (the script part of a model with about 1000 parts).

Each benchmark runs --runs times (modeltool: --runs runs inside one process after a warm-up); the tables
give the median with the smallest and largest value.  Binaries come from --bin DIR (jfs, scripttest,
script_event_bench, modeltool, with .exe on Windows) or the single options; modeltool's model from
--model (default apps/modeltool/examples/siedlung.jfs, which imports haus_teile.jfs next to it).  The
machine's load goes in front of the tables (Linux: the load average, the power supply; Windows: the CPU's
load).

JFScript's own benchmarks (the jfs loops, the event handler) belong in JFScript's repository; they live
here until it has a place for them (scripttest --bench).
"""
import argparse
import json
import os
import platform
import re
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EXE = ".exe" if os.name == "nt" else ""

# the loops of G2: (key, label, rounds, body); s and x are set before the loop
LOOPS = [
    ("empty", "leer (s = i)", 3_000_000, "s = i"),
    ("int3", "drei Ganzzahl-Rechnungen (s = (i * 3 + 7) % 1000)", 3_000_000, "s = (i * 3 + 7) % 1000"),
    ("float3", "drei Gleitkomma-Rechnungen (s = x * 1.5 + 0.25 - x)", 3_000_000, "s = x * 1.5 + 0.25 - x"),
    ("sin", "math.sin und zwei Rechnungen (s = math.sin(i * 0.001) + 0.5)", 300_000, "s = math.sin(i * 0.001) + 0.5"),
]


def loop_source(rounds, body):
    return (f"let s = 0\nlet x = 0.75\nlet t0 = now()\nfor i in 0..{rounds} {{ {body} }}\n"
            f"let t1 = now()\nprint(\"ms\", t1 - t0, s)\n")


def med(values):
    """(median, smallest, largest)"""
    return (statistics.median(values), min(values), max(values)) if values else (0.0, 0.0, 0.0)


def fmt(t, digits=1):
    m, lo, hi = t
    return f"{m:.{digits}f} ({lo:.{digits}f} – {hi:.{digits}f})"


def load_note():
    """the machine and its load, one line each"""
    lines = [f"{platform.node()}: {platform.system()} {platform.release()}, {platform.machine()}, "
             f"{os.cpu_count()} logische Prozessoren, {time.strftime('%Y-%m-%d %H:%M')}"]
    if os.name == "nt":
        try:
            ps = ["powershell", "-NoProfile", "-Command",
                  "(Get-CimInstance Win32_Processor | Select-Object -First 1 Name, LoadPercentage | "
                  "ForEach-Object { $_.Name.Trim() + ', Last ' + $_.LoadPercentage + ' %' })"]
            lines.append(subprocess.run(ps, capture_output=True, text=True, timeout=30).stdout.strip())
        except (OSError, subprocess.SubprocessError):
            pass
    else:
        try:
            lines.append(Path("/proc/loadavg").read_text().strip() + " (loadavg)")
            cpu = next((ln.split(":", 1)[1].strip() for ln in Path("/proc/cpuinfo").read_text().splitlines()
                        if ln.startswith("model name")), "")
            lines.append(cpu)
            for p in sorted(Path("/sys/class/power_supply").glob("*")):
                kind = (p / "type").read_text().strip() if (p / "type").exists() else ""
                if kind in ("Mains", "Battery"):
                    key = "online" if kind == "Mains" else "status"
                    val = (p / key).read_text().strip() if (p / key).exists() else "?"
                    lines.append(f"{p.name} ({kind}): {key} {val}")
            prof = Path("/sys/firmware/acpi/platform_profile")
            if prof.exists():
                lines.append("platform_profile " + prof.read_text().strip())
        except OSError:
            pass
    return lines


def run(cmd, cwd=None, timeout=900):
    t0 = time.perf_counter()
    p = subprocess.run([str(c) for c in cmd], capture_output=True, text=True, encoding="utf-8", errors="replace",
                       cwd=cwd, timeout=timeout, stdin=subprocess.DEVNULL)
    return p, (time.perf_counter() - t0) * 1000.0


def bench_jfs(jfs, runs):
    out = {}
    print(f"\n## jfs: die Schleifen von G2 ({runs} Läufe je Schleife, je ein Prozess; ns je Runde, Median (kleinster – größter))\n")
    print("| Schleife | Runden | Zeit in der Schleife (ms) | je Runde (ns) | Prozess (ms) |")
    print("| --- | ---: | ---: | ---: | ---: |")
    with tempfile.TemporaryDirectory() as tmp:
        for key, label, rounds, body in LOOPS:
            f = Path(tmp) / f"{key}.jfs"
            f.write_text(loop_source(rounds, body), encoding="utf-8")
            loop_ms, wall = [], []
            for _ in range(runs):
                p, ms = run([jfs, "--fuel", "0", f])
                m = re.search(r"^ms ([0-9.]+)", p.stdout, re.M)
                if p.returncode != 0 or not m:
                    print(f"FEHLER {key}: exit {p.returncode}: {p.stdout.strip()} {p.stderr.strip()}")
                    break
                loop_ms.append(float(m.group(1)))
                wall.append(ms)
            if not loop_ms:
                continue
            per = [v * 1e6 / rounds for v in loop_ms]
            out[key] = {"rounds": rounds, "loop_ms": loop_ms, "wall_ms": wall, "ns_per_round": statistics.median(per)}
            print(f"| {label} | {rounds:,} | {fmt(med(loop_ms))} | {fmt(med(per))} | {fmt(med(wall), 0)} |".replace(",", " "))
    return out


def bench_vm(scripttest, runs):
    print(f"\n## scripttest --bench vm ({runs} Läufe; jeder Lauf nimmt intern das Beste aus fünf; Median (kleinster – größter))\n")
    vm, host = {}, {}
    for _ in range(runs):
        p, _ = run([scripttest, "--bench", "vm"])
        for m in re.finditer(r"^vm (\S+)\s+(\d+) fuel\s+(\d+) us\s+([0-9.]+) ns/op", p.stdout, re.M):
            vm.setdefault(m.group(1), []).append(float(m.group(4)))
        for m in re.finditer(r"^host (.+?)\s+(\d+) us per 100 000 rounds", p.stdout, re.M):
            host.setdefault(m.group(1).strip(), []).append(float(m.group(2)) / 100.0)
    print("| Programm | ns je Brennstoff-Einheit |")
    print("| --- | ---: |")
    for k, v in vm.items():
        print(f"| {k} | {fmt(med(v), 2)} |")
    print("\n| Host-Objekte (scripthostt) | ns je Runde |")
    print("| --- | ---: |")
    for k, v in host.items():
        print(f"| {k} | {fmt(med(v), 0)} |")
    return {"vm_ns_per_fuel": {k: statistics.median(v) for k, v in vm.items()},
            "host_ns_per_round": {k: statistics.median(v) for k, v in host.items()}, "raw": {"vm": vm, "host": host}}


def bench_model(modeltool, model, runs):
    print(f"\n## modeltool --bench {Path(model).name} (--runs {runs} in einem Prozess, nach einem Lauf zum Aufwärmen)\n")
    p, _ = run([modeltool, "--bench", Path(model).name, "--runs", runs], cwd=str(Path(model).parent), timeout=1800)
    text = p.stdout
    print("```text")
    print("\n".join(ln for ln in text.splitlines() if not ln.startswith("bench {")))
    print("```")
    m = re.search(r"^bench (\{.*\})$", text, re.M)
    if p.returncode != 0 or not m:
        print(f"FEHLER: exit {p.returncode}: {p.stderr.strip()}")
        return {}
    return json.loads(m.group(1))


def bench_event(exe, runs):
    print(f"\n## script_event_bench ({runs} Läufe, je ein Prozess mit 2000 Ereignissen je Fall, 200 bei 10 000 markierten; µs je Ereignis, Median der Läufe (kleinster – größter))\n")
    rows, order = {}, []
    for _ in range(runs):
        p, _ = run([exe, "--rounds", "2000"])
        if p.returncode != 0:
            print(f"FEHLER: exit {p.returncode}: {p.stdout[-400:]} {p.stderr[-400:]}")
        for m in re.finditer(r"^event (\S+) (\d+) ([0-9.]+) (\d+) (\d+) (\d+) (\d+)$", p.stdout, re.M):
            k = (m.group(1), int(m.group(2)))
            if k not in rows:
                order.append(k)
                rows[k] = {"mean": [], "p99": [], "max": [], "fuel": int(m.group(6)), "gc": []}
            rows[k]["mean"].append(float(m.group(3)))
            rows[k]["p99"].append(float(m.group(4)))
            rows[k]["max"].append(float(m.group(5)))
            rows[k]["gc"].append(int(m.group(7)))
    names = {"empty": "leerer Handler", "count": "über die Auswahl zählen (wie S6)", "status": "Statuszeile (x lesen, Text bauen)"}
    print("| Handler | markiert | Mittel (µs) | 99 % (µs) | höchstens (µs) | Brennstoff | Sammlungen |")
    print("| --- | ---: | ---: | ---: | ---: | ---: | ---: |")
    for k in order:
        r = rows[k]
        print(f"| {names.get(k[0], k[0])} | {k[1]} | {fmt(med(r['mean']), 2)} | {fmt(med(r['p99']), 0)} | {fmt(med(r['max']), 0)} | {r['fuel']} | {int(statistics.median(r['gc']))} |")
    return {f"{k[0]}/{k[1]}": rows[k] for k in order}


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--runs", type=int, default=5)
    ap.add_argument("--bin", help="folder with jfs, scripttest, script_event_bench, modeltool")
    ap.add_argument("--jfs")
    ap.add_argument("--scripttest")
    ap.add_argument("--modeltool")
    ap.add_argument("--event")
    ap.add_argument("--model", default=str(ROOT / "apps" / "modeltool" / "examples" / "siedlung.jfs"))
    ap.add_argument("--only", default="jfs,vm,event,model")
    ap.add_argument("--json", help="write every value to this file")
    a = ap.parse_args()
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")

    def exe(opt, name):
        if opt:
            return Path(opt)
        return Path(a.bin) / (name + EXE) if a.bin else None

    only = set(a.only.split(","))
    print("# script_bench.py\n")
    for ln in load_note():
        print(f"- {ln}")
    result = {"machine": load_note(), "runs": a.runs}
    plan = [("jfs", exe(a.jfs, "jfs"), lambda p: bench_jfs(p, a.runs)),
            ("vm", exe(a.scripttest, "scripttest"), lambda p: bench_vm(p, a.runs)),
            ("event", exe(a.event, "script_event_bench"), lambda p: bench_event(p, a.runs)),
            ("model", exe(a.modeltool, "modeltool"), lambda p: bench_model(p, a.model, a.runs))]
    for key, path, fn in plan:
        if key not in only:
            continue
        if path is None or not path.exists():
            print(f"\n({key}: kein Programm, --bin oder --{key} fehlt: {path})")
            continue
        result[key] = fn(path.resolve())
    for ln in load_note()[1:2]:
        print(f"\n- danach: {ln}")
    if a.json:
        Path(a.json).write_text(json.dumps(result, indent=1, ensure_ascii=False), encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())

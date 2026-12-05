#!/usr/bin/env python3
"""check_status.py -- STATUS.md against FEATURES.md (JD15)

    python apps/JFDiagrammer/check_status.py           check: every P1 and P2 row of FEATURES.md
                                                       (the stencils of 4.2 one row each) is in
                                                       STATUS.md once, with its priority, a state
                                                       of fertig / teilweise / fehlt, a Beleg for
                                                       fertig and teilweise, what is missing for
                                                       teilweise; the scripts it names exist; the
                                                       summary is up to date
    python apps/JFDiagrammer/check_status.py --write   the same, and the summary between the
                                                       markers written anew (counts per section,
                                                       the P2 rows that are done)
    python apps/JFDiagrammer/check_status.py --selftest   the rules on small made-up files

(P3) P3 rows of FEATURES.md may stand in STATUS.md, they need not: the same rules hold for them. A row
that is dropped ("entfällt") has the state fehlt and "entfällt: <why>" in Fehlt (like SH-096). The
summary counts P3 only from the rows STATUS.md has: without any, it is as it was (no P3 columns).

Exit code 0: all well, 1: findings (one line each), 2: a file is missing.
"""

import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
FEATURES = HERE / "FEATURES.md"
STATUS = HERE / "STATUS.md"
STATES = ("fertig", "teilweise", "fehlt")
BEGIN = "<!-- summary:begin (check_status.py --write) -->"
END = "<!-- summary:end -->"
ID = re.compile(r"^[A-Z][A-Z0-9]?-[A-Z0-9]+$")
# the column that names a row, by the tables of FEATURES.md
# the headings of the sections of FEATURES.md by number ("3.12" -> "3.12 Zeichenfenster")
TITLES = {}
NAME_COLUMNS = ("Feature", "Schablone", "Befehl", "Abschnitt", "Assistent", "Vorlage", "Bereich", "Kategorie", "Register")


def table_rows(text):
    """(line, heading, cells) of every table row whose first cell is an ID, under a header row
    that starts with "ID" """
    heading, header = "", None
    for n, line in enumerate(text.splitlines(), 1):
        m = re.match(r"^#{2,4} (.*)", line)
        if m:
            heading, header = m.group(1).strip(), None
            continue
        if not line.startswith("|"):
            header = None if not line.strip() else header
            continue
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if cells and cells[0] == "ID":
            header = cells
            continue
        if header and cells and ID.match(cells[0]):
            yield n, heading, dict(zip(header, cells))


def section_of(heading):
    """"3.12 Zeichenfenster" -> "3.12" ("" when the heading has no number)"""
    m = re.match(r"^(\d+(?:\.\d+)?)\b", heading)
    return m.group(1) if m else ""


def wanted(text):
    """the P1, P2 and (P3) P3 rows of FEATURES.md: {id: (prio, section, name)} in file order"""
    out = {}
    for _, heading, row in table_rows(text):
        sec = section_of(heading)
        TITLES.setdefault(sec, heading)
        prio = row.get("Prio", "")[:2]
        if prio not in ("P1", "P2", "P3") or sec.startswith("6") or sec.startswith("8"):
            continue
        name = next((row[k] for k in NAME_COLUMNS if row.get(k)), "")
        out[row["ID"]] = (prio, sec, name)
    return out


def summary(rows, want):
    """the summary block: counts per FEATURES section and the P2 rows that are done; (P3) P3 only
    from the rows STATUS.md has, and its columns only when there is one"""
    present = {rid: v for rid, v in want.items() if v[0] != "P3" or rid in rows}
    prios = ("P1", "P2") + (("P3",) if any(v[0] == "P3" for v in present.values()) else ())
    secs = []
    for _, (_, sec, _) in present.items():
        if sec not in secs:
            secs.append(sec)
    count = {}
    for rid, row in rows.items():
        if rid not in present:
            continue
        prio, sec, _ = present[rid]
        key = (sec, prio, row["Stand"])
        count[key] = count.get(key, 0) + 1
    head = "| Abschnitt | " + " | ".join(f"{p} {st}" for p in prios for st in STATES) + " |"
    lines = [head, "|---|" + "---:|" * (3 * len(prios))]
    total = {}
    for sec in secs:
        cells = []
        for prio in prios:
            for st in STATES:
                c = count.get((sec, prio, st), 0)
                total[(prio, st)] = total.get((prio, st), 0) + c
                cells.append(str(c))
        lines.append(f"| {TITLES.get(sec, sec)} | " + " | ".join(cells) + " |")
    lines.append("| **zusammen** | " + " | ".join(f"**{total.get((p, s), 0)}**" for p in prios for s in STATES) + " |")
    done = [rid for rid in present if present[rid][0] == "P2" and rows.get(rid, {}).get("Stand") == "fertig"]
    lines += ["", f"P2-Zeilen, die schon fertig sind ({len(done)}): " + (", ".join(done) if done else "keine") + "."]
    if "P3" in prios:
        done3 = [rid for rid in present if present[rid][0] == "P3" and rows.get(rid, {}).get("Stand") == "fertig"]
        lines += ["", f"P3-Zeilen, die schon fertig sind ({len(done3)}): " + (", ".join(done3) if done3 else "keine") + "."]
    return "\n".join(lines)


# a script named in a Beleg, after the name of another app or alone
SCRIPT = re.compile(r"(?:\b([a-z0-9_]+) )?\b([A-Za-z0-9_]+\.uis)\b")


def check(features_text, text, script_exists):
    """the findings and the summary block of STATUS.md `text` against FEATURES.md
    `features_text`; script_exists(app, name) says whether tests/<name> exists, or with an app
    apps/<app>/tests/<name>"""
    want = wanted(features_text)
    rows, found = {}, []
    for n, _, row in table_rows(text):
        if "Stand" not in row:
            continue
        rid = row["ID"]
        if rid in rows:
            found.append(f"STATUS.md:{n}: {rid} steht doppelt")
            continue
        rows[rid] = row
        if rid not in want:
            found.append(f"STATUS.md:{n}: {rid} ist in FEATURES.md keine P1-, P2- oder P3-Zeile")
            continue
        if row.get("Prio", "")[:2] != want[rid][0]:
            found.append(f"STATUS.md:{n}: {rid} hat in FEATURES.md {want[rid][0]}, hier {row.get('Prio')}")
        st = row.get("Stand", "")
        if st not in STATES:
            found.append(f"STATUS.md:{n}: {rid}: Stand „{st}“ ist keiner von {', '.join(STATES)}")
        if st in ("fertig", "teilweise") and not row.get("Beleg", "").strip(" –-"):
            found.append(f"STATUS.md:{n}: {rid}: {st} ohne Beleg")
        if st == "teilweise" and not row.get("Fehlt", "").strip(" –-"):
            found.append(f"STATUS.md:{n}: {rid}: teilweise, aber Fehlt ist leer")
        # the scripts a Beleg names: the app's own (tests/<name>) or another app's as „<app> <name>“
        # (spelltest rich.uis); a short form as lang_en/fr.uis counts its last name alone
        for app, script in SCRIPT.findall(row.get("Beleg", "")):
            if not script_exists(app, script):
                found.append(f"STATUS.md:{n}: {rid}: tests/{script} gibt es nicht" + (f" (auch nicht apps/{app}/tests/)" if app else ""))
    for rid, (prio, sec, name) in want.items():
        if rid not in rows and prio != "P3":
            found.append(f"STATUS.md: {rid} ({prio}, {sec} {name}) fehlt")
    return found, summary(rows, want), want


def selftest():
    """the rules on small made-up files -> 0 when all hold"""
    feats = ("### 4.2 Schablonen\n\n| ID | Schablone | Prio |\n|---|---|---|\n"
             "| SH-001 | Eins | P2 |\n| SH-002 | Zwei | P3 |\n| SH-003 | Drei | P3 |\n")
    head = "| ID | Schablone | Prio | Stand | Beleg | Fehlt |\n|---|---|---|---|---|---|\n"
    p2 = "| SH-001 | Eins | P2 | fertig | dio x | – |\n"
    old_summary = ("| Abschnitt | P1 fertig | P1 teilweise | P1 fehlt | P2 fertig | P2 teilweise | P2 fehlt |\n"
                   "|---|---:|---:|---:|---:|---:|---:|\n"
                   "| 4.2 Schablonen | 0 | 0 | 0 | 1 | 0 | 0 |\n"
                   "| **zusammen** | **0** | **0** | **0** | **1** | **0** | **0** |\n\n"
                   "P2-Zeilen, die schon fertig sind (1): SH-001.")
    cases = [
        # (STATUS rows, expected number of findings, test on the summary)
        ("ohne P3-Zeilen: wie bisher", head + p2, 0, lambda s: s == old_summary),
        ("P3 entfällt (fehlt + „entfällt: …“)", head + p2 + "| SH-002 | Zwei | P3 | fehlt | – | entfällt: doppelt |\n", 0,
         lambda s: "P3 fehlt" in s.splitlines()[0] and "| 4.2 Schablonen | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 1 |" in s),
        ("P3 fertig ohne Beleg", head + p2 + "| SH-003 | Drei | P3 | fertig | – | – |\n", 1, lambda s: "P3-Zeilen, die schon fertig sind (1): SH-003." in s),
        ("Stand „entfällt“ ist kein Stand", head + p2 + "| SH-002 | Zwei | P3 | entfällt | – | – |\n", 1, lambda s: True),
        ("P3 mit falscher Prio", head + p2 + "| SH-002 | Zwei | P2 | fehlt | – | – |\n", 1, lambda s: True),
        ("P2 fehlt in STATUS", head, 1, lambda s: True),
        ("unbekannte Zeile", head + p2 + "| SH-009 | Neun | P3 | fehlt | – | – |\n", 1, lambda s: True),
        ("Skript gibt es nicht", head + "| SH-001 | Eins | P2 | fertig | weg.uis | – |\n", 1, lambda s: True),
        ("Skript einer anderen App", head + "| SH-001 | Eins | P2 | fertig | da.uis; spelltest rich.uis | – |\n", 0, lambda s: True),
        ("Kurzform zählt den letzten Namen", head + "| SH-001 | Eins | P2 | fertig | da/fr.uis | – |\n", 1, lambda s: True),
    ]
    bad = 0
    for name, status, n, test in cases:
        TITLES.clear()
        found, block, _ = check(feats, status, lambda app, s: (app, s) in {("", "da.uis"), ("spelltest", "rich.uis")})
        ok = len(found) == n and test(block)
        bad += not ok
        print(f"{'ok  ' if ok else 'FEHL'} {name}" + ("" if ok else f": {found} / {block!r}"))
    print(f"selftest: {len(cases) - bad} von {len(cases)} ok")
    return 1 if bad else 0


def main():
    if "--selftest" in sys.argv[1:]:
        return selftest()
    write = "--write" in sys.argv[1:]
    for f in (FEATURES, STATUS):
        if not f.exists():
            print(f"{f.name} fehlt")
            return 2
    text = STATUS.read_text(encoding="utf-8")
    found, block, want = check(FEATURES.read_text(encoding="utf-8"), text, 
                               lambda app, s: (HERE / "tests" / s).exists()
                               or bool(app) and (HERE.parent / app / "tests" / s).exists())
    if BEGIN not in text or END not in text:
        found.append("STATUS.md: die Marken der Zusammenfassung fehlen")
    else:
        a, rest = text.split(BEGIN, 1)
        old, b = rest.split(END, 1)
        if old.strip() != block.strip():
            if write:
                STATUS.write_text(a + BEGIN + "\n" + block + "\n" + END + b, encoding="utf-8", newline="\n")
                print("STATUS.md: Zusammenfassung neu geschrieben")
            else:
                found.append("STATUS.md: die Zusammenfassung ist nicht aktuell (check_status.py --write)")
    for f in found:
        print(f)
    required = sum(1 for v in want.values() if v[0] != "P3")
    print(f"check_status: {required} Zeilen, {len(found)} Befunde")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())

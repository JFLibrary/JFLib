#!/usr/bin/env python3
"""ci_summary.py -- the last run of the suite as a page of GitHub Actions (.github/workflows/suite.yml).

    python tools/ci_summary.py TITLE [--report build/test-report.json]
    python tools/ci_summary.py --times REPORT...

Reads what `build_rs.py test` leaves in build/test-report.json (section "test-jobs") and writes the counts, every failed
script with the end of its output, what the passed ones left out (SKIP), and the slowest scripts as Markdown to $GITHUB_STEP_SUMMARY, else to the
terminal.  The checks beside the scripts (suite_checks) are not in the report: they stand in the log of the suite.
Always exits with 0: whether the run is green says the suite itself.

--times: the seconds each script took in these reports (test-report.json of a run's artifacts, one per part) into
tools/suite_times.json, which balances the parts of `build_rs.py test --shard` (section "shard").  The targets the
reports name are written anew, scripts under TIMES_FROM_S are left out, other targets stay."""
import argparse
import json
import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUTPUT_LINES = 40
TIMES = ROOT / "tools" / "suite_times.json"
TIMES_FROM_S = 4


def fence(text):
    """text as a code block that its own backticks cannot end"""
    ticks = "```"
    while ticks in text:
        ticks += "`"
    return f"{ticks}text\n{text}\n{ticks}"


def summary(title, rows):
    """the rows of test-report.json -> Markdown"""
    failed = [r for r in rows if r["status"] == "failed"]
    out = [f"## {title}", "", f"{len(rows) - len(failed)} of {len(rows)} scripts passed"]
    for r in failed:
        tail = "\n".join(r.get("output", "").strip().splitlines()[-OUTPUT_LINES:])
        out += ["", f"<details><summary>FAIL {r['app']}/{r['script']} (exit {r['exit_code']}, {r['end'] - r['start']:.0f} s)</summary>", "",
                fence(tail or "(no output)"), "", "</details>"]
    skipped = [r for r in rows if r["status"] == "passed" and r.get("skips")]
    if skipped:
        out += ["", f"<details><summary>{len(skipped)} of the passed scripts left something out (SKIP)</summary>", "",
                "| script | what it says |", "| --- | --- |"]
        out += [f"| {r['app']}/{r['script']} | {'; '.join(r['skips']).replace('|', chr(92) + '|')} |" for r in skipped]
        out += ["", "</details>"]
    slow = sorted(rows, key=lambda r: r["start"] - r["end"])[:10]
    if slow:
        out += ["", "| slowest scripts | s |", "| --- | ---: |"]
        out += [f"| {r['app']}/{r['script']} | {r['end'] - r['start']:.1f} |" for r in slow]
    return "\n".join(out) + "\n"


def times(rows, old):
    """the rows of a run's reports and the times so far -> {target: {app/script: seconds}} (a script in several
    reports: the longest)"""
    new = {t: v for t, v in old.items() if t not in {r["target"] for r in rows}}
    for r in rows:
        sec, per = round(r["end"] - r["start"]), new.setdefault(r["target"], {})
        key = f"{r['app']}/{r['script']}"
        if sec >= TIMES_FROM_S:
            per[key] = max(sec, per.get(key, 0))
    return {t: dict(sorted(v.items())) for t, v in sorted(new.items())}


def main():
    ap = argparse.ArgumentParser(description="the suite's last run as Markdown")
    ap.add_argument("title", nargs="?")
    ap.add_argument("--times", nargs="+", metavar="REPORT")
    ap.add_argument("--report", default=str(ROOT / "build" / "test-report.json"))
    a = ap.parse_args()
    if a.times:
        rows = [r for f in a.times for r in json.loads(Path(f).read_text(encoding="utf-8"))]
        old = json.loads(TIMES.read_text(encoding="utf-8")) if TIMES.exists() else {}
        TIMES.write_text(json.dumps(times(rows, old), indent=1) + "\n", encoding="utf-8", newline="\n")
        print(f"{TIMES.relative_to(ROOT)}: {len(rows)} scripts read")
        return 0
    if not a.title:
        ap.error("TITLE or --times REPORT...")
    try:
        text = summary(a.title, json.loads(Path(a.report).read_text(encoding="utf-8")))
    except (OSError, ValueError) as e:
        text = f"## {a.title}\n\nno report: the suite did not get to its scripts ({type(e).__name__})\n"
    page = os.environ.get("GITHUB_STEP_SUMMARY")
    if page:
        with open(page, "a", encoding="utf-8") as f:
            f.write(text)
    else:
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
        print(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())

"""Before jfWord's scripts (build_rs.py, section "test-prepare"): the two documents that rich_fields.uis and
rich_field_remove.uis open, build/jfword-complex-fields.docx and build/jfword-fields-before.docx.  They are made of the
program's own sample document; check.py writes the same ones and tests far more with them.
Run: python apps/jfWord/tests/prepare.py --target win|linux|mac --exe PROGRAM"""
import argparse
import subprocess
import sys

import check
import fields


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--target', required=True)
    ap.add_argument('--exe', required=True)
    args = ap.parse_args()
    out = check.ROOT/'build/jfword-prepare'
    out.mkdir(parents=True, exist_ok=True)
    sample = out/'sample.docx'
    try:
        r = check.build_rs.run_exe(args.target, args.exe, ['--self-test', '--fixture', sample.relative_to(check.ROOT).as_posix()], timeout=60)
    except subprocess.TimeoutExpired as e:
        print(f'jfWord --self-test --fixture: not done after {e.timeout:.0f} s')
        return 1
    if r.returncode or 'FAIL' in r.stdout or 'UIWARN' in r.stdout:
        print(f'jfWord --self-test --fixture: exit {r.returncode}\n{r.stdout}\n{r.stderr}')
        return 1
    fields.write_fixtures(check.inspect(sample), check.zip_parts, check.ROOT)
    return 0


if __name__ == '__main__':
    sys.exit(main())

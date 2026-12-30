"""ziv_masse.py MODELTOOL [--check] [NAME..]: what the table of a civil vehicle that somebody drives says about it, written beside its script

Runs content/fahrzeuge/ziv_NAME.jfs with masse=1 and writes what it prints as ziv_NAME_masse.jfs (axles, joints, seats, the driver's eye, the steering wheel, the
gauges, the lamps, where one gets out, the bodies) and ziv_NAME_panzerung.jfs (its sheet metal), the two files the game reads of every vehicle.  --check: writes
nothing, fails when a file is not what its table says.
"""
import pathlib
import subprocess
import sys
import tempfile

NAMEN = ["kleinwagen", "kompakt", "limousine", "kombi", "gelaende", "van", "pickup", "lieferwagen", "kastenwagen", "pritsche", "sportwagen", "oldtimer", "taxi", "streifenwagen", "hochdach",
         "stadtbus", "reisebus", "koffer", "kuehlwagen", "kipper", "tankwagen", "mischer", "muellwagen", "feuerwehr", "sattelzug", "autokran", "rettungswagen", "wohnmobil",
         "stapler", "bagger", "radbagger", "radlader", "raupe", "walze", "traktor", "maehdrescher", "motorrad", "lok",
         "ruderboot", "motorboot", "segelboot", "kajuetboot", "ausflugsschiff", "fischkutter", "hausboot", "frachtkahn", "faehre"]
ORT = pathlib.Path(__file__).resolve().parent.parent / "content" / "fahrzeuge"


def main():
    a = [x for x in sys.argv[1:] if not x.startswith("--")]
    if not a:
        raise SystemExit(__doc__)
    pruefen = "--check" in sys.argv
    schlecht = 0
    for n in a[1:] or NAMEN:
        with tempfile.TemporaryDirectory() as t:
            r = subprocess.run([str(pathlib.Path(a[0]).resolve()), str(ORT / f"ziv_{n}.jfs"), "--out", t, "--no-images", "--tex", "64", "--force", "--param", "masse=1"], capture_output=True, text=True, encoding="utf-8")
        z = [x.strip("\r\n")[4:] for x in r.stdout.splitlines() if x[4:6] in ("M|", "P|")]
        if r.returncode or not z:
            print(f"{n}: FAILED\n{r.stdout}{r.stderr}")
            schlecht += 1
            continue
        for k, was in (("M|", "masse"), ("P|", "panzerung")):
            d = ORT / f"ziv_{n}_{was}.jfs"
            neu = "\n".join(x[2:] for x in z if x.startswith(k)) + "\n"
            alt = d.read_text(encoding="utf-8").replace("\r\n", "\n") if d.exists() else None
            if alt == neu:
                continue
            if pruefen:
                print(f"{d.name}: not what the table says")
                schlecht += 1
            else:
                d.write_text(neu, encoding="utf-8", newline="\n")
                print(d.name)
    raise SystemExit(schlecht > 0)


main()

"""packages from PyPI in a folder of their own under build/ (pip install --target), kept for later
runs (h2_check.py, quic_check.py)

An install goes into a folder of the run's own beside the kept one and takes its name only once it
is whole (a rename): runs at the same time each see a complete install, and one that fails or runs
out of time removes its own files, never another's.  Where the name is taken by other versions, the
install is kept under a name with its own (py-aioquic-aioquic-1.9.2-pylsqpack-1.1.3): the other one
stays for a run that may use it, and later runs find this one.
"""
import atexit
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path


def ensure(dest, packages, args, timeout):
    """`packages` (a folder of each) in `dest`, in the versions `args` ask for ("name==1.2"), installed
    with pip's `args` if one is not there -> (the folder to import from, "") or (None, why), within
    `timeout` seconds"""
    dest = Path(dest)
    # (a wheel's metadata says its version: NAME-VERSION.dist-info)
    versions = [a.replace("==", "-", 1).lower() for a in args if "==" in a]
    # the kept folder, and where its name is taken by something else the one with the versions
    kept = [dest, dest.parent / re.sub(r"[^A-Za-z0-9._-]", "_", "-".join([dest.name] + (versions or packages)))]

    def whole_in(d):
        try:
            there = {p.name.lower() for p in d.iterdir()}
        except OSError:
            return False
        return all((d / p).is_dir() for p in packages) and all(v + ".dist-info" in there for v in versions)

    for d in kept:
        if whole_in(d):
            return d, ""
    print(f"  ({', '.join(packages)}: installing from PyPI under {dest.parent.name}/{dest.name})")
    try:
        dest.parent.mkdir(parents=True, exist_ok=True)
        own = Path(tempfile.mkdtemp(prefix=dest.name + "-", dir=dest.parent))
    except OSError as e:
        return None, f"no folder for the packages: {e}"
    whole = False
    try:
        r = subprocess.run([sys.executable, "-m", "pip", "install", "--quiet", "--target", str(own)] + args, capture_output=True, text=True, timeout=timeout)
        if r.returncode != 0 or not whole_in(own):
            return None, f"pip's status {r.returncode}: {r.stderr[-300:]}"
        whole = True
    except subprocess.TimeoutExpired:
        return None, f"pip still running after {timeout} s"
    except OSError as e:
        return None, f"pip did not start: {e}"
    finally:
        if not whole:
            shutil.rmtree(own, ignore_errors=True)
    for d in kept:
        try:
            os.rename(own, d)
            return d, ""
        except OSError:
            # another run's install is there (as good), or something else (left alone)
            if whole_in(d):
                shutil.rmtree(own, ignore_errors=True)
                return d, ""
    atexit.register(shutil.rmtree, own, ignore_errors=True)
    return own, ""

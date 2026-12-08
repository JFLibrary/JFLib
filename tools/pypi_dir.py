"""packages from PyPI in a folder of their own under build/ (pip install --target), kept for later
runs (h2_check.py, quic_check.py)

An install goes into a folder of the run's own beside the kept one and takes its name only once it
is whole (a rename): runs at the same time each see a complete install, and one that fails or runs
out of time removes its own files, never another's.
"""
import atexit
import os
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
    wanted = [a.replace("==", "-", 1).lower() + ".dist-info" for a in args if "==" in a]

    def whole_in(d):
        try:
            there = {p.name.lower() for p in d.iterdir()}
        except OSError:
            return False
        return all((d / p).is_dir() for p in packages) and all(w in there for w in wanted)

    if whole_in(dest):
        return dest, ""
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
    finally:
        if not whole:
            shutil.rmtree(own, ignore_errors=True)
    try:
        os.rename(own, dest)
        return dest, ""
    except OSError:
        # another run's install is there, or something that is none, lacks one of them or has another
        # version (left alone: this run takes its own, for itself)
        if whole_in(dest):
            shutil.rmtree(own, ignore_errors=True)
            return dest, ""
        atexit.register(shutil.rmtree, own, ignore_errors=True)
        return own, ""

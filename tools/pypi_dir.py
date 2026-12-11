"""packages from PyPI in a folder of their own under build/ (pip install --target), kept for later
runs (h2_check.py, quic_check.py)

The kept folder's name says what is in it and what can import it: the versions asked for, the
platform and the Python's ABI (py-aioquic-aioquic-1.9.2-pylsqpack-1.1.3-linux-x86_64-cpython-314-
x86_64-linux-gnu), since wheels hold compiled modules.  Another Python, another system on the same
tree or other versions have a folder of their own, and each run finds its own again.

An install goes into a folder of the run's own beside the kept one and takes its name only once it
is whole (a rename): runs at the same time each see a complete install, and one that fails or runs
out of time removes its own files, never another's.
"""
import atexit
import os
import re
import shutil
import subprocess
import sys
import sysconfig
import tempfile
from pathlib import Path


def ensure(dest, packages, args, timeout):
    """`packages` (a folder of each) in a folder whose name starts with `dest`, in the versions `args`
    ask for ("name==1.2"), for this Python, installed with pip's `args` if one is not there -> (the
    folder to import from, "") or (None, why), within `timeout` seconds"""
    dest = Path(dest)
    # (a wheel's metadata says its version: NAME-VERSION.dist-info)
    versions = [a.replace("==", "-", 1).lower() for a in args if "==" in a]
    # (SOABI names the Python and its C library, on some systems not the processor: get_platform)
    abi = [sysconfig.get_platform(), sysconfig.get_config_var("SOABI") or sys.implementation.cache_tag]
    kept = dest.parent / re.sub(r"[^A-Za-z0-9._-]", "_", "-".join([dest.name] + (versions or packages) + abi))

    def whole_in(d):
        try:
            there = {p.name.lower() for p in d.iterdir()}
        except OSError:
            return False
        return all((d / p).is_dir() for p in packages) and all(v + ".dist-info" in there for v in versions)

    if whole_in(kept):
        return kept, ""
    print(f"  ({', '.join(packages)}: installing from PyPI into {kept.parent.name}/{kept.name})")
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
    try:
        os.rename(own, kept)
        return kept, ""
    except OSError:
        # another run's install is there (as good), or something else (left alone: this run's own
        # goes with it)
        if whole_in(kept):
            shutil.rmtree(own, ignore_errors=True)
            return kept, ""
    atexit.register(shutil.rmtree, own, ignore_errors=True)
    return own, ""

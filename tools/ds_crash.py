"""ds_crash.py -- lib/datastore survives being killed at any moment.

    python tools/ds_crash.py [--rounds N] [--target linux|win] [--key] [--seed S] [--snap BYTES]

A coretest child (coretest --ds-crash-child, apps/coretest/src/dstool.rs) commits deterministic
transactions as fast as it can -- with checkpoints, vacuums, an index dropped and built again,
and with --key also rekeys -- and prints the number of every transaction that returned (kept in
the store itself: index changes take seqs of their own).  It is killed (SIGKILL /
TerminateProcess) at a random moment, N times, on one store; a child that ended by itself (its
exit status is not the kill's) fails the run.  After every kill
coretest --ds-crash-verify opens the store and checks that no confirmed transaction is lost, that
the records and every index equal the model recomputed from the seed, that every page checks out
and that the store writes on.  --target win runs build/win/coretest.exe (under Wine on Linux).
A small --snap (the checkpoint threshold) puts more kills into checkpoints."""
import argparse
import os
import random
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def command(target):
    if target == "win":
        exe = str(ROOT / "build" / "win" / "coretest.exe")
        return [exe] if os.name == "nt" else ["wine", exe]
    return [str(ROOT / "build" / "linux" / "coretest")]


# the time one verification may take (a store of a few MiB: seconds; Wine adds its start)
VERIFY_S = 300

# the exit code the kill gives the child on Windows (TerminateProcess), none the child uses
KILL_CODE = 0xD5C


# how long a child may take to end after its kill
WAIT_S = 30


def kill(child):
    """kill the child -> whether the kill went out (False on Windows when TerminateProcess
    failed: a child that ended by itself already is no failure of it, its status tells)"""
    if os.name == "nt":
        import ctypes
        from ctypes import wintypes
        k32 = ctypes.WinDLL("kernel32", use_last_error=True)
        k32.TerminateProcess.argtypes = [wintypes.HANDLE, wintypes.UINT]
        k32.TerminateProcess.restype = wintypes.BOOL
        return bool(k32.TerminateProcess(wintypes.HANDLE(int(child._handle)), KILL_CODE))
    child.kill()
    return True


def end(child):
    """kill the child and wait for it, bounded -> its exit status, None when it did not end"""
    if not kill(child) and child.poll() is None:
        return None
    try:
        return child.wait(timeout=WAIT_S)
    except subprocess.TimeoutExpired:
        return None


def killed(rc):
    """whether an exit status is the kill's (SIGKILL on POSIX, for wine too), not the child's"""
    return rc == (KILL_CODE if os.name == "nt" else -signal.SIGKILL)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--rounds", type=int, default=30)
    ap.add_argument("--target", choices=["linux", "win"], default="win" if os.name == "nt" else "linux")
    ap.add_argument("--key", action="store_true", help="an encrypted store")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--snap", type=int, default=64 << 10, help="checkpoint threshold in bytes")
    ap.add_argument("--keep", action="store_true", help="keep the store's folder (db, and db-killed: the store as the last kill left it)")
    a = ap.parse_args()
    cmd = command(a.target)
    tmp = Path(tempfile.mkdtemp(prefix="ds-crash-"))
    rnd = random.Random(a.seed)
    extra = (["--key"] if a.key else [])
    # Wine needs a while to start a program (and says things on stderr when it is killed)
    slow = 3.0 if a.target == "win" and os.name != "nt" else 0.0
    ok, last = True, 0
    env = dict(os.environ, WINEDEBUG="-all")
    # the child of the round, its reader and its stderr file: ended in finally too (the driver
    # stopped with Ctrl+C, say)
    cur = {"child": None, "reader": None, "ef": None}
    try:
        for r in range(a.rounds):
            # the child's stderr goes to a file: shown when it ends by itself (a panic), not
            # read otherwise (Wine writes there when it is killed)
            err = tmp / "child.err"
            ef = cur["ef"] = open(err, "wb")
            child = cur["child"] = subprocess.Popen(cmd + ["--ds-crash-child", "db", str(a.seed)] + extra + ["--snap", str(a.snap)], cwd=tmp, stdout=subprocess.PIPE, stderr=ef, env=env)
            seen = {"last": last, "error": None}

            def read():
                # (a line that cannot be read or parsed fails the round: the confirmations after
                # it would be missing; the end of the output after the kill is no error)
                try:
                    for line in child.stdout:
                        t = line.decode(errors="replace").strip()
                        if t.startswith("ok "):
                            k = int(t[3:])
                            # confirmations only rise: one at or below the boundary means the
                            # child started from a store that lost confirmed transactions
                            if k <= seen["last"]:
                                seen["error"] = seen["error"] or f"confirmed {k} after {seen['last']}: a confirmed transaction is gone"
                            else:
                                seen["last"] = k
                        elif t.startswith("error"):
                            seen["error"] = t
                except (OSError, ValueError) as e:
                    seen["error"] = seen["error"] or f"reading the child: {e}"

            reader = cur["reader"] = threading.Thread(target=read, daemon=True)
            reader.start()
            time.sleep(slow + rnd.uniform(0.05, 1.5))
            # it runs until it is killed: one that ended before -- also between a look and the
            # kill, so its final status decides -- is a failure, not a kill
            rc = end(child)
            if rc is None:
                print(f"round {r + 1}: the child could not be killed (or did not end within {WAIT_S} s)")
                ok = False
                break
            if a.keep:
                # the store as the child left it, right after its end -- before anything that can
                # fail the round, and before the verifier's open (its recovery steps and probe
                # writes change it): kept beside as db-killed (none yet after a kill before the
                # child made it)
                shutil.rmtree(tmp / "db-killed", ignore_errors=True)
                if (tmp / "db").exists():
                    shutil.copytree(tmp / "db", tmp / "db-killed")
                else:
                    print(f"round {r + 1}: no store yet (killed before it was made)")
            reader.join(timeout=WAIT_S)
            if reader.is_alive():
                # it may still take a confirmation in: the boundary is not known
                print(f"round {r + 1}: the child's output was not read to its end within {WAIT_S} s")
                ok = False
                break
            ef.close()
            cur.update(child=None, reader=None, ef=None)
            if not killed(rc) and not seen["error"]:
                tail = err.read_bytes().decode(errors="replace").strip().splitlines()[-5:]
                seen["error"] = f"it ended by itself with {rc} before the kill: " + (" / ".join(tail) or "nothing on stderr")
            if seen["error"]:
                print(f"round {r + 1}: the child failed: {seen['error']}")
                ok = False
                break
            last = seen["last"]
            # (bounded: an open or check that hangs is a failed round, not a run that never ends;
            # run kills the verifier when the time is up)
            try:
                v = subprocess.run(cmd + ["--ds-crash-verify", "db", str(a.seed), str(last)] + extra, cwd=tmp, capture_output=True, env=env, timeout=VERIFY_S + slow)
            except subprocess.TimeoutExpired:
                print(f"round {r + 1}: confirmed {last}: the verifier did not end within {VERIFY_S + slow:.0f} s")
                ok = False
                break
            out = (v.stdout + v.stderr).decode(errors="replace").strip()
            print(f"round {r + 1}: confirmed {last}: {out}")
            if v.returncode != 0:
                ok = False
                break
            # the verify's open may have taken the transaction in flight: the next child goes on
            # from the store's seq, which the next confirmation counts from
            if "verified seq " in out:
                last = int(out.split("verified seq ")[1].split()[0])
    finally:
        try:
            if cur["child"] is not None and cur["child"].poll() is None and end(cur["child"]) is None:
                print("the last child could not be killed: it may still run")
            # (a thread that never started cannot be joined)
            if cur["reader"] is not None and cur["reader"].ident is not None:
                cur["reader"].join(timeout=10)
        finally:
            if cur["ef"] is not None:
                cur["ef"].close()
            if a.keep:
                print("store kept in", tmp)
            else:
                shutil.rmtree(tmp, ignore_errors=True)
    # a run in which no transaction landed checked no recovery at all (every child killed before
    # its first commit, or --rounds 0): no result
    if ok and last == 0:
        print(f"FAILED: {a.rounds} kills, and no transaction was confirmed or found: nothing was checked")
        return 1
    print(f"{'ok' if ok else 'FAILED'}: {a.rounds} kills, the last confirmed seq {last}")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())

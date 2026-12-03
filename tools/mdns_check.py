"""mdns_check.py -- netio::mdns against Avahi (and the devices of the link).

    python tools/mdns_check.py [--target linux]

Needs build/<target>/coretest (python build_rs.py app coretest --target linux), avahi-daemon
running and nss-mdns (getent resolves .local through Avahi).  avahi-utils (avahi-browse,
avahi-publish) adds the checks marked [avahi-utils]; without it they are skipped.

  host        coretest --mdns-tool resolve HOSTNAME.local against getent ahostsv4 (Avahi
              answers for this host): the same IPv4 addresses
  responder   coretest --mdns-tool publish (a Responder of its own) seen by Avahi: getent
              resolves its host name to this computer's address; [avahi-utils] avahi-browse
              resolves the service with its port and TXT
  goodbye     the Responder ends cleanly (exit 0, BYE), then Avahi no longer resolves its name
  services    [avahi-utils] the service types coretest finds against avahi-browse -a (types
              both of Avahi's lists have, one before and one after coretest's; dig and ping
              tell a host that does not answer now from one coretest missed)
  browse      [avahi-utils] per type: the instances both find, with their ports
  conflict    [avahi-utils] avahi-publish holds a service name: coretest's Responder takes
              "NAME (2)"
"""
import queue
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import uuid
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class Tally:
    def __init__(self):
        self.ok, self.bad, self.skipped, self.known = 0, [], [], []

    def check(self, label, cond, detail=""):
        if cond:
            self.ok += 1
            print(f"  ok   {label}")
        else:
            self.bad.append(label)
            print(f"  FAIL {label}" + (f": {detail}" if detail else ""))

    def known_diff(self, label, why):
        self.known.append(label)
        print(f"  KNOWN {label}: {why}")

    def skip(self, label, why):
        self.skipped.append(label)
        print(f"  --   {label}: {why}")


def tool(exe, *args, timeout=30):
    """coretest --mdns-tool -> (exit status, its lines, its stderr)"""
    r = subprocess.run([str(exe), "--mdns-tool", *args], capture_output=True, text=True, timeout=timeout)
    return r.returncode, r.stdout.strip().splitlines(), r.stderr.strip()


def getent_v4(name):
    r = subprocess.run(["getent", "ahostsv4", name], capture_output=True, text=True, timeout=15)
    return {ln.split()[0] for ln in r.stdout.splitlines() if ln.split()}


def avahi_browse(service=None):
    """avahi-browse -r -t -p (resolved, terminate, parsable) -> ([(instance, type, host, address,
    port, txt)], None) or (None, why) when it failed (an empty list is a browse that found nothing)"""
    # -k: the types as they are on the wire, not avahi's descriptions of them
    args = ["avahi-browse", "-r", "-t", "-p", "-k"] + (["-a"] if service is None else [service])
    r = subprocess.run(args, capture_output=True, text=True, timeout=30)
    if r.returncode != 0:
        return None, f"avahi-browse exit {r.returncode}: {r.stderr.strip()}"
    out = []
    for ln in r.stdout.splitlines():
        f = ln.split(";")
        # =;iface;proto;name;type;domain;host;address;port;txt
        if len(f) >= 10 and f[0] == "=":
            out.append((unescape(f[3]), f[4], f[6], f[7], int(f[8]), f[9]))
    return out, None


def unescape(s):
    """avahi-browse -p escapes a name's bytes as \\DDD"""
    out, i = bytearray(), 0
    b = s.encode()
    while i < len(b):
        if b[i] == 0x5C and i + 3 < len(b) + 1 and b[i + 1:i + 4].isdigit():
            out.append(int(b[i + 1:i + 4]))
            i += 4
        else:
            out.append(b[i])
            i += 1
    return out.decode("utf-8", "replace")


def publish(exe, host, inst, ty, port, txt, ms, wait=15):
    """coretest's Responder in the background -> (process, its first line: READY NAME\\tHOST); no
    line within wait seconds: the process ended, the line empty"""
    p = subprocess.Popen([str(exe), "--mdns-tool", "publish", host, inst, ty, str(port), *txt, "--ms", str(ms)],
                         stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    try:
        # the whole line within wait (a thread reads it: a part of a line would keep readline
        # waiting); none in time: the process stopped, which ends the reader with EOF
        lines = queue.Queue()
        threading.Thread(target=lambda: lines.put(p.stdout.readline()), daemon=True).start()
        try:
            line = lines.get(timeout=wait)
        except queue.Empty:
            stop(p)
            return p, ""
        return p, line.strip()
    except BaseException:
        stop(p)
        raise


def stop(p):
    """end a process and reap it"""
    if p.poll() is None:
        p.terminate()
        try:
            p.wait(timeout=10)
        except subprocess.TimeoutExpired:
            p.kill()
            p.wait(timeout=10)


def finish(p, timeout=30):
    """wait for a publisher to end -> (exit status, what it printed after READY, stderr)"""
    try:
        out, err = p.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        stop(p)
        out, err = p.communicate()
        return None, out or "", (err or "") + " (timed out)"
    return p.returncode, out or "", err or ""


def main():
    target = sys.argv[sys.argv.index("--target") + 1] if "--target" in sys.argv else "linux"
    exe = ROOT / "build" / target / ("coretest.exe" if target == "win" else "coretest")
    if not exe.exists():
        print(f"{exe} is missing: python build_rs.py app coretest --target {target}")
        return 2
    if not shutil.which("getent"):
        print("getent is missing")
        return 2
    utils = bool(shutil.which("avahi-browse") and shutil.which("avahi-publish"))
    t = Tally()
    tag = uuid.uuid4().hex[:6]

    print("host: coretest against Avahi (getent, nss-mdns)")
    me = socket.gethostname().split(".")[0] + ".local"
    code, ours, err = tool(exe, "resolve", me)
    want = getent_v4(me)
    got = {a for a in ours if "." in a and ":" not in a}
    t.check(f"{me}: the IPv4 addresses Avahi gives ({sorted(want)})", code == 0 and bool(want) and got == want,
            f"coretest exit {code} {sorted(got)} {err}")

    print("responder: coretest's Responder seen by Avahi")
    host = f"jfcheck{tag}"
    inst = f"JF Check {tag}"
    p, line = publish(exe, host, inst, "_jftest._tcp", 4321, ["k=v", "flag"], 8000)
    try:
        t.check("published (READY)", line.startswith("READY "), line or "no line in time")
        resolved = getent_v4(f"{host}.local")
        t.check(f"getent resolves {host}.local to this computer ({sorted(resolved)})", bool(resolved) and resolved <= getent_v4(me))
        if utils:
            found, why = avahi_browse("_jftest._tcp")
            seen = [x for x in found or [] if x[0] == inst]
            t.check("avahi-browse resolves the service", bool(seen), why or str(seen))
            t.check("avahi-browse: its port and TXT", any(x[4] == 4321 and '"k=v"' in x[5] and '"flag"' in x[5] for x in seen), str(seen))
            t.check("avahi-browse: its host", any(x[2] == f"{host}.local" for x in seen), str(seen))
        else:
            t.skip("avahi-browse of the service", "avahi-utils not installed (sudo apt install avahi-utils)")

        print("goodbye")
        code, rest, err = finish(p)
        t.check("the Responder ended cleanly (exit 0, BYE)", code == 0 and "BYE" in rest.split(), f"exit {code}, {rest.strip()!r} {err.strip()}")
        time.sleep(1.5)
        t.check(f"{host}.local gone after the goodbye", not getent_v4(f"{host}.local"))
    finally:
        stop(p)

    probes = [x for x in ("dig", "ping") if not shutil.which(x)]
    if not utils:
        for what in ("services", "browse", "conflict"):
            t.skip(what, "avahi-utils not installed (sudo apt install avahi-utils)")
    else:
        # Avahi answers from its cache too: what a device announced before it went to sleep (an
        # iPhone, a Mac) stays there for the records' TTL, while a query sees only who answers
        # now.  Whether a host answers now is asked of others than coretest: dig's legacy query
        # (RFC 6762 6.7) and ping, at the address Avahi has for it
        def alive(host, addr):
            d = subprocess.run(["dig", "+short", "+time=2", "+tries=1", "-p", "5353", "@224.0.0.251", host, "A"],
                               capture_output=True, text=True, timeout=15).stdout.strip()
            if d and not d.startswith(";"):
                return True
            p = subprocess.run(["ping", "-c", "2", "-W", "1", addr], capture_output=True, text=True, timeout=15)
            return p.returncode == 0

        def asleep(entries):
            return all(not alive(x[2], x[3]) for x in entries)

        if probes:
            # whether a host answers now is asked of dig and ping (above): without them a type
            # only Avahi's cache has could not be told from one coretest missed
            for what in ("services", "browse"):
                t.skip(what, f"{' and '.join(probes)} missing (sudo apt install dnsutils iputils-ping)")
        else:
            print("services: coretest against avahi-browse -a")
            everything, why = avahi_browse()
            code, ours, err = tool(exe, "services", "--ms", "3000")
            # a type Avahi had before coretest asked and has no more after it (a service that left
            # meanwhile) is not counted
            after, why2 = avahi_browse()
            if everything is None or after is None or code != 0:
                t.check("the service types", False, why or why2 or f"coretest exit {code}: {err}")
            else:
                theirs = sorted({x[1] + ".local" for x in everything} & {x[1] + ".local" for x in after})
                missing = sorted(set(theirs) - set(ours))
                sleepers = [ty for ty in missing if asleep([x for x in everything if x[1] + ".local" == ty])]
                t.check(f"the service types ({len(theirs)} of Avahi)", set(missing) <= set(sleepers), f"only Avahi: {missing}")
                for ty in sleepers:
                    t.known_diff(ty, "in Avahi's cache only: its hosts do not answer now (asleep)")
                print("browse: the instances of each type")
                for ty in theirs[:12]:
                    found, why = avahi_browse(ty.removesuffix(".local"))
                    code, lines, err = tool(exe, "browse", ty, "--ms", "2500")
                    if found is None or code != 0:
                        t.check(f"{ty}: the instances", False, why or f"coretest exit {code}: {err}")
                        continue
                    a = {(x[0], x[4]) for x in found}
                    b = {(ln.split("\t")[0], int(ln.split("\t")[1])) for ln in lines if ln.count("\t") >= 4}
                    only = a - b
                    gone = {(n, p) for (n, p) in only if asleep([x for x in found if x[0] == n])}
                    t.check(f"{ty}: {len(a)} instances", only <= gone, f"only Avahi: {sorted(only - gone)}")
                    for n, _ in sorted(gone):
                        t.known_diff(f"{ty}: {n}", "in Avahi's cache only: its host does not answer now (asleep)")
        print("conflict: a name avahi-publish holds")
        held = subprocess.Popen(["avahi-publish", "-s", f"JF Conflict {tag}", "_jftest._tcp", "1111"],
                                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        p = None
        try:
            time.sleep(2.5)
            p, line = publish(exe, f"jfconf{tag}", f"JF Conflict {tag}", "_jftest._tcp", 2222, [], 1000)
            t.check("coretest's Responder takes NAME (2)", line.startswith(f"READY JF Conflict {tag} (2)."), line or "no line in time")
            finish(p)
        finally:
            if p is not None:
                stop(p)
            stop(held)

    total = t.ok + len(t.bad)
    print(f"mdns_check: {t.ok} of {total} the same" + (f", {len(t.known)} known" if t.known else "")
          + (f", {len(t.skipped)} skipped" if t.skipped else "")
          + (f"; different: {', '.join(t.bad)}" if t.bad else ""))
    return 1 if t.bad else 0


if __name__ == "__main__":
    sys.exit(main())

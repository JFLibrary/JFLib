"""dnssec_check.py -- netio's DNSSEC validation and DANE against BIND's delv and OpenSSL.

    python tools/dnssec_check.py [--target linux] [--server 127.0.0.53] [--no-internet] [--no-signzone]

  public    names in signed, unsigned and broken zones of the internet: what
            `coretest --dns-tool NAME TYPE --dnssec` says (secure, insecure, NODATA, NXDOMAIN,
            bogus) against delv (BIND 9) over the same resolver (systemd-resolved passes the
            signatures through: the queries carry DO and CD).  The broken ones are
            extended-dns-errors.com's test names and dnssec-failed.org.  RSA/SHA-1 zones twice:
            by default (RFC 9905: unsupported, so insecure; delv still validates them) and with
            --sha1 (as delv)
  dane      DANE hosts of the internet on port 443: `coretest --dane-tool HOST` against
            `openssl s_client -dane_tlsa_domain` with the TLSA records dig finds
  signzone  zones signed by BIND's dnssec-signzone (bind9-utils) and by ldns-signzone
            (ldnsutils), each that is installed: algorithms 8, 10, 13, 14, 15 and 16; NSEC,
            NSEC3, NSEC3 with opt-out; wildcards, empty non-terminals, CNAMEs; broken copies
            (expired, a changed signature).  Served by a local Unbound as authoritative zones on
            port 55354 (its own configuration, as in dns_check.py); coretest with the zone's DS as
            its anchor against delv with the same anchor and against a second, validating
            Unbound on port 55355 with the zones' DS as its trust anchors
"""
import collections
import os
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

SECURE = [("ietf.org", "A"), ("isc.org", "AAAA"), (".", "DNSKEY"), ("example.com", "A"), ("cloudflare.com", "HTTPS"),
          ("_25._tcp.mail.ietf.org", "TLSA"), ("nlnetlabs.nl", "A"), ("org", "DS"),
          ("valid.extended-dns-errors.com", "A"), ("ed25519.extended-dns-errors.com", "A"),
          ("ed448.extended-dns-errors.com", "A"), ("rsasha512.extended-dns-errors.com", "A"),
          ("nsec3-iter-1.extended-dns-errors.com", "A")]
# www.freebsd.org: its CNAME is secure, the target below an unsigned delegation (geo.freebsd.org)
INSECURE = [("github.com", "A"), ("www.github.com", "A"), ("amazon.com", "A"), ("www.freebsd.org", "AAAA")]
NEGATIVE = [("nonexistent-jf.ietf.org", "A"), ("example.com", "SSHFP"), ("nonexistent-jf.isc.org", "A"),
            ("nx-jf.nlnetlabs.nl", "A"), ("isc.org", "SSHFP"), ("nonexistent-jf.github.com", "A")]
BOGUS = ["dnssec-failed.org", "rrsig-exp-all.extended-dns-errors.com", "rrsig-not-yet-all.extended-dns-errors.com",
         "rrsig-exp-a.extended-dns-errors.com", "no-dnskey-256.extended-dns-errors.com",
         "no-dnskey-257.extended-dns-errors.com", "ds-bad-tag.extended-dns-errors.com",
         "bad-zsk.extended-dns-errors.com", "bad-ksk.extended-dns-errors.com"]
# (netio, delv) that differ on purpose
KNOWN = {("nonexistent-jf.ietf.org", "A"): ("nxdomain", "nodata secure", "RFC 9824: NXNAME in the NSEC of a compact answer means no such name; delv shows the server's NOERROR")}
# RFC 9905: by default these differ from delv on purpose
SHA1 = ["rsasha1.extended-dns-errors.com", "ds-bad-key-algo.extended-dns-errors.com"]
DANE_HOSTS = ["nlnetlabs.nl", "torproject.org", "www.torproject.org", "www.freebsd.org", "www.huque.com",
              "good.dane.huque.com", "badhash.dane.huque.com", "badparam.dane.huque.com", "github.com"]


def ours(exe, name, rtype, server, extra=()):
    """what coretest's DNS tool says: secure / insecure / nodata secure / nxdomain / bogus / error"""
    out = subprocess.run([str(exe), "--dns-tool", name, rtype, "--server", server, "--dnssec", *extra],
                         capture_output=True, text=True, timeout=120).stdout.strip().splitlines()
    if not out:
        return "error"
    first, last = out[0], out[-1]
    if first == "NXDOMAIN":
        return "nxdomain"
    if first == "ERROR bogus":
        return "bogus"
    if first.startswith("ERROR"):
        return "error " + first.split()[1].lower()
    level = last[2:] if last.startswith("; ") else "unchecked"
    return ("nodata " + level) if first == "NODATA" else level


def delv(name, rtype, server, port=53, extra=()):
    """delv's verdict in the same words"""
    r = subprocess.run(["delv", f"@{server}", "-p", str(port), name, rtype, *extra], capture_output=True, text=True, timeout=120)
    out = r.stdout + r.stderr
    # a chain of several parts (a CNAME validated, its target unsigned): the weakest counts
    if "; unsigned answer" in out and "negative response" not in out:
        return "insecure"
    if "; fully validated" in out and "negative response" not in out:
        return "secure"
    if "negative response" in out:
        if "NXDOMAIN" in out:
            return "nxdomain"
        return "nodata secure" if "fully validated" in out else "nodata insecure"
    if "ncache nxdomain" in out:
        return "nxdomain"
    if "ncache nxrrset" in out:
        return "nodata insecure"
    if "resolution failed" in out or "validating" in out:
        return "bogus"
    return "error"


class Tally:
    def __init__(self):
        self.ok, self.bad, self.known = 0, [], []

    def same(self, label, a, b, known=None, who="delv"):
        if a == b:
            self.ok += 1
            print(f"  ok   {label}: {a}")
        elif known:
            self.known.append(label)
            print(f"  KNOWN {label}: netio {a}, {who} {b} ({known})")
        else:
            self.bad.append(label)
            print(f"  FAIL {label}: netio {a}, {who} {b}")


def public(t, exe, server):
    print(f"DNSSEC against delv over {server}")
    cases = [(n, ty) for n, ty in SECURE + INSECURE + NEGATIVE] + [(n, "A") for n in BOGUS]
    for n, ty in cases:
        a, b = ours(exe, n, ty, server), delv(n, ty, server)
        if a != b:
            # a CDN or a slow first answer: once more
            time.sleep(1)
            a, b = ours(exe, n, ty, server), delv(n, ty, server)
        k = KNOWN.get((n, ty))
        t.same(f"{n} {ty}", a, b, known=k[2] if k and (a, b) == k[:2] else None)
    for n in SHA1:
        b = delv(n, "A", server)
        t.same(f"{n} A with --sha1", ours(exe, n, "A", server, ("--sha1",)), b)
        t.same(f"{n} A", ours(exe, n, "A", server), b, known="RFC 9905: RSA/SHA-1 unsupported by default, so insecure; delv validates it")


def openssl_dane(host, server, port=443):
    """OpenSSL's verdict: with the TLSA records of the host when delv finds them secure and one
    of them is usable (as netio takes them), else without (PKIX alone) -> dane ok / dane refused
    / pkix ok / pkix refused / notls"""
    name = f"_{port}._tcp.{host}"
    recs = []
    if delv(name, "TLSA", server) == "secure":
        tlsa = subprocess.run(["dig", "+short", f"@{server}", name, "TLSA"], capture_output=True, text=True, timeout=30).stdout
        for line in tlsa.splitlines():
            f = line.split()
            if len(f) >= 4 and all(x.isdigit() for x in f[:3]):
                recs.append(f"{f[0]} {f[1]} {f[2]} {''.join(f[3:])}")
    usable = [r for r in recs if re.match(r"^[0-3] [01] [0-2] ", r)]
    args = ["openssl", "s_client", "-connect", f"{host}:{port}", "-servername", host, "-verify_return_error"]
    if usable:
        args += ["-dane_tlsa_domain", host]
        for r in usable:
            args += ["-dane_tlsa_rrdata", r]
    try:
        out = subprocess.run(args, input="", capture_output=True, text=True, timeout=30).stdout
    except subprocess.TimeoutExpired:
        return "notls"
    if "CONNECTED" not in out or "BEGIN CERTIFICATE" not in out and "Server certificate" not in out:
        return "notls"
    return f"{'dane' if usable else 'pkix'} {'ok' if 'Verification: OK' in out else 'refused'}"


def dane(t, exe, server):
    print("DANE against openssl s_client (port 443)")
    for h in DANE_HOSTS:
        out = subprocess.run([str(exe), "--dane-tool", h, "443", "--server", server], capture_output=True, text=True, timeout=120).stdout.strip()
        f = out.split()
        if out in ("OK dane", "OK pkix"):
            a = f"{f[1]} ok"
        elif len(f) >= 2 and f[0] == "REFUSED":
            a = f"{f[1]} refused"
        else:
            a = out.lower()
        b = openssl_dane(h, server)
        if a == "notls" and b == "notls":
            print(f"  --   {h}: no TLS on port 443 (not counted)")
            continue
        t.same(h, a, b)


def run_quiet(cmd, cwd):
    r = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True)
    if r.returncode != 0:
        raise RuntimeError(f"{Path(cmd[0]).name} failed ({r.returncode}): {r.stderr.strip()[-400:]}")
    return r.stdout


SIGN_ALGS = [("RSASHA256", 8), ("RSASHA512", 10), ("ECDSAP256SHA256", 13), ("ECDSAP384SHA384", 14), ("ED25519", 15), ("ED448", 16)]
ZONE = """$ORIGIN {zone}.
$TTL 300
@        SOA   ns admin 1 3600 600 86400 300
@        NS    ns
ns       A     127.0.0.1
host     A     192.0.2.1
host     TXT   "signed in the test"
www      CNAME host
*.wild   A     192.0.2.2
a.ent    A     192.0.2.3
mail     MX    10 host
"""
# (name below the zone, type, what all must say in a zone of NSEC, of NSEC3, of NSEC3 with
# opt-out).  NSEC and a wildcard: Unbound 1.24's auth-zone sends the wildcard's NSEC expanded
# to the name asked ("x.wild NSEC", signed as "*.wild"), which proves nothing of that name (RFC
# 4035 5.4): every validator must refuse it.  Opt-out and a wildcard: the next closer name lies
# in an opt-out span, where an unsigned delegation could be: insecure
SIGN_CASES = [("host", "A", ("secure",) * 3), ("host", "TXT", ("secure",) * 3), ("www", "A", ("secure",) * 3),
              ("x.wild", "A", ("bogus", "secure", "insecure")),
              ("x.wild", "MX", ("bogus", "nodata secure", "nodata insecure")),
              ("ent", "A", ("nodata secure",) * 3), ("host", "MX", ("nodata secure",) * 3),
              ("nx", "A", ("nxdomain",) * 3), ("", "DNSKEY", ("secure",) * 3), ("", "SOA", ("secure",) * 3)]
DENIALS = ("nsec", "nsec3", "optout")
# (validator, denial, name below the zone, type): netio and it differ on purpose
EXPANDED_NSEC = ("RFC 4592 4.7: an NSEC synthesized from a wildcard is never used for a negative response; netio and "
                 "delv refuse it, Unbound's validator takes it back to its owner *.wild and uses that")
SIGN_KNOWN = {("delv", "optout", "x.wild", "MX"): "RFC 5155 8.7 says nothing of opt-out; the next closer name lies in an "
                                                  "opt-out span, where an unsigned delegation could be: netio and Unbound "
                                                  "insecure, delv secure",
              ("unbound", "nsec", "x.wild", "A"): EXPANDED_NSEC, ("unbound", "nsec", "x.wild", "MX"): EXPANDED_NSEC}
UB_PORT = 55354


def sign_bind(d, zone, alg, denial, kind, now):
    """dnssec-signzone (BIND 9) -> the KSK's DS (SHA-256) as (tag, alg, digest type, digest)"""
    ksk = run_quiet(["dnssec-keygen", "-q", "-a", alg, "-f", "KSK", "-K", str(d), zone], d).strip()
    run_quiet(["dnssec-keygen", "-q", "-a", alg, "-K", str(d), zone], d)
    # -O full: one record per line, fully qualified
    args = ["dnssec-signzone", "-q", "-S", "-O", "full", "-K", str(d), "-o", zone, "-f", f"{zone}.signed"]
    if denial != "nsec":
        args += ["-3", "-", "-H", "0"] + (["-A"] if denial == "optout" else [])
    if kind == "expired":
        # -P: dnssec-signzone's own check of the signed zone would refuse it
        args += ["-P", "-s", str(now - 30 * 86400), "-e", str(now - 10 * 86400)]
    run_quiet(args + [f"{zone}.zone"], d)
    return ds_fields(run_quiet(["dnssec-dsfromkey", "-2", str(d / f"{ksk}.key")], d))


def sign_ldns(d, zone, alg, denial, kind, now):
    """ldns-signzone (NLnet Labs' ldns) -> the KSK's DS as for sign_bind"""
    bits = ["-b", "2048"] if alg.startswith("RSA") else []
    ksk = run_quiet(["ldns-keygen", "-a", alg, *bits, "-k", zone], d).strip()
    zsk = run_quiet(["ldns-keygen", "-a", alg, *bits, zone], d).strip()
    args = ["ldns-signzone", "-o", zone, "-f", f"{zone}.signed"]
    if denial != "nsec":
        args += ["-n", "-t", "0"] + (["-p"] if denial == "optout" else [])
    if kind == "expired":
        args += ["-i", str(now - 30 * 86400), "-e", str(now - 10 * 86400)]
    run_quiet(args + [f"{zone}.zone", ksk, zsk], d)
    return ds_fields(run_quiet(["ldns-key2ds", "-n", "-2", f"{ksk}.key"], d))


def ds_fields(text):
    f = text.split()
    i = f.index("DS")
    return f[i + 1], f[i + 2], f[i + 3], "".join(f[i + 4:])


def spoil(path, zone):
    """host's A signature with one base64 letter changed"""
    text = path.read_text().splitlines()
    for i, line in enumerate(text):
        f = line.split()
        if len(f) > 12 and f[0] == f"host.{zone}." and f[3] == "RRSIG" and f[4] == "A" and len(f[12]) > 5:
            f[12] = ("B" if f[12][4] != "B" else "C").join([f[12][:4], f[12][5:]])
            text[i] = " ".join(f)
            break
    else:
        raise RuntimeError(f"no RRSIG of host.{zone} A")
    path.write_text("\n".join(text) + "\n")


def unbound_says(name, rtype, port):
    """a validating Unbound's verdict in the words of ours(): AD set or not, SERVFAIL bogus"""
    out = subprocess.run(["dig", "+dnssec", "+time=5", "+tries=1", f"-p{port}", "@127.0.0.1", name, rtype],
                         capture_output=True, text=True, timeout=30).stdout
    m, fl = re.search(r"status: (\w+)", out), re.search(r"flags: ([a-z ]*);", out)
    if not m or not fl:
        return "error"
    status, level = m.group(1), "secure" if "ad" in fl.group(1).split() else "insecure"
    if status == "SERVFAIL":
        return "bogus"
    if status == "NXDOMAIN":
        return "nxdomain"
    if status != "NOERROR":
        return "error " + status.lower()
    found = any(len(f) > 3 and f[3] == rtype for f in (ln.split() for ln in out.splitlines() if ln and not ln.startswith(";")))
    return level if found else "nodata " + level


def signzone(t, exe):
    have = {n: shutil.which(n) for n in ("dnssec-keygen", "dnssec-signzone", "dnssec-dsfromkey", "ldns-keygen", "ldns-signzone", "ldns-key2ds")}
    ub = shutil.which("unbound") or ("/usr/sbin/unbound" if Path("/usr/sbin/unbound").exists() else None)
    signers = []
    if have["dnssec-keygen"] and have["dnssec-signzone"] and have["dnssec-dsfromkey"]:
        signers.append(("bind", sign_bind))
    if have["ldns-keygen"] and have["ldns-signzone"] and have["ldns-key2ds"]:
        signers.append(("ldns", sign_ldns))
    if not signers or not ub:
        print("signzone: neither bind9-utils (dnssec-signzone) nor ldnsutils (ldns-signzone), or no unbound: skipped")
        return
    sys.path.insert(0, str(ROOT / "tools"))
    import dns_check  # noqa: E402  (its Unbound handling: AppArmor, the stop)
    import socket
    taken = []
    for port in (UB_PORT, UB_PORT + 1, UB_PORT + 600, UB_PORT + 601):
        with socket.socket() as s:
            if s.connect_ex(("127.0.0.1", port)) == 0:
                taken.append(port)
    if taken:
        print(f"signzone: port(s) {', '.join(map(str, taken))} on 127.0.0.1 in use (an Unbound of an earlier run?)")
        t.bad.append("signzone ports")
        return
    # in /tmp/jf-unbound-*: the AppArmor rule of dns_check.py lets Unbound read there
    d = Path(tempfile.mkdtemp(prefix="jf-unbound-", dir="/tmp"))
    try:
        now = int(time.time())
        zones = []  # (zone, (tag, alg, digest type, digest), denial, kind)
        for sname, sign in signers:
            for alg, num in SIGN_ALGS:
                for denial in DENIALS:
                    for kind in ("good", "expired", "badsig"):
                        zone = f"{kind}-{num}-{denial}-{sname}.jfsig.test"
                        (d / f"{zone}.zone").write_text(ZONE.replace("{zone}", zone))
                        ds = sign(d, zone, alg, denial, kind, now)
                        if kind == "badsig":
                            spoil(d / f"{zone}.signed", zone)
                        zones.append((zone, ds, denial, kind))
        common = ["  access-control: 127.0.0.0/8 allow", "  do-daemonize: no", '  username: ""', '  chroot: ""',
                  f'  directory: "{d}"', '  pidfile: ""', "  use-syslog: no", '  logfile: ""', "  verbosity: 1",
                  # test. is one of RFC 6761's names, which Unbound answers itself (NXDOMAIN)
                  '  local-zone: "test." nodefault']
        control = ["remote-control:", "  control-enable: yes", "  control-interface: 127.0.0.1", "  control-use-cert: no"]
        # the zones' server: Unbound's auth-zone
        conf = ["server:", f"  interface: 127.0.0.1@{UB_PORT}", *common, '  module-config: "iterator"', *control,
                f"  control-port: {UB_PORT + 600}"]
        for zone, *_ in zones:
            conf += ["auth-zone:", f'  name: "{zone}."', f'  zonefile: "{d / (zone + ".signed")}"', "  for-downstream: yes",
                     "  for-upstream: no", "  fallback-enabled: no"]
        # a validating Unbound in front of it, each zone's DS its anchor: a second validator
        val = ["server:", f"  interface: 127.0.0.1@{UB_PORT + 1}", *common, '  module-config: "validator iterator"',
               "  do-not-query-localhost: no"]
        val += [f'  trust-anchor: "{zone}. DS {" ".join(ds)}"' for zone, ds, *_ in zones]
        val += [*control, f"  control-port: {UB_PORT + 601}", "stub-zone:", '  name: "jfsig.test."', f"  stub-addr: 127.0.0.1@{UB_PORT}"]
        (d / "auth.conf").write_text("\n".join(conf) + "\n")
        (d / "val.conf").write_text("\n".join(val) + "\n")
        procs = []
        try:
            for c in ("auth.conf", "val.conf"):
                p = subprocess.Popen([ub, "-c", str(d / c)], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
                # its log read as it comes: Unbound stops in a write to a full pipe nobody reads
                # (no answers, no stop through unbound-control)
                tail = collections.deque(maxlen=20)
                threading.Thread(target=lambda f=p.stderr, q=tail: q.extend(f), daemon=True).start()
                procs.append((p, d / c, tail))
            for _ in range(50):
                if any(p.poll() is not None for p, *_ in procs) or all(dns_check.dig(zones[0][0], "SOA", "127.0.0.1", port)[0] == "NOERROR" for port in (UB_PORT, UB_PORT + 1)):
                    break
                time.sleep(0.2)
            for p, c, tail in procs:
                if p.poll() is not None:
                    time.sleep(0.2)
                    print(f"signzone: unbound ({c.name}) did not start:", "".join(tail).strip()[-400:])
                    t.bad.append("signzone unbound start")
                    return
            print(f"zones of {' and '.join(n for n, _ in signers)} ({len(zones)}: algorithms {', '.join(str(n) for _, n in SIGN_ALGS)}; "
                  "NSEC, NSEC3, NSEC3 with opt-out; good, expired, a changed signature) over Unbound's auth-zone: "
                  "netio against delv and a validating Unbound")
            for zone, (tag, alg, dt, digest), denial, kind in zones:
                anchor = d / f"{zone}.anchor"
                anchor.write_text(f'trust-anchors {{ "{zone}." static-ds {tag} {alg} {dt} "{digest}"; }};\n')
                cases = [(s, ty, w[DENIALS.index(denial)]) for s, ty, w in SIGN_CASES] if kind == "good" else [("host", "A", "bogus")]
                for sub, ty, want in cases:
                    name = f"{sub}.{zone}" if sub else zone
                    label = f"{name} {ty}"
                    # ours() adds --dnssec, which brings the root's anchors too: harmless, the zone's is deeper
                    a = ours(exe, name, ty, f"127.0.0.1:{UB_PORT}", ("--anchor", zone, tag, alg, dt, digest))
                    for who, b in (("delv", delv(name, ty, "127.0.0.1", UB_PORT, ("-a", str(anchor), f"+root={zone}"))),
                                   ("unbound", unbound_says(name, ty, UB_PORT + 1))):
                        if a == b and a != want:
                            # all agree, but the zone does not show what it was made for
                            t.bad.append(f"{label} ({who})")
                            print(f"  FAIL {label}: netio and {who} {a}, the zone is made for {want}")
                        else:
                            known = SIGN_KNOWN.get((who, denial, sub, ty)) if a == want else None
                            t.same(f"{label} ({who})", a, b, known=known, who=who)
        finally:
            for p, c, _ in procs:
                dns_check.stop_unbound(p, ub, c)
    finally:
        shutil.rmtree(d, ignore_errors=True)


def main():
    target = "linux"
    if "--target" in sys.argv:
        target = sys.argv[sys.argv.index("--target") + 1]
    server = sys.argv[sys.argv.index("--server") + 1] if "--server" in sys.argv else "127.0.0.53"
    exe = ROOT / "build" / target / ("coretest.exe" if target == "win" else "coretest")
    if not exe.exists():
        print(f"{exe} is missing: python build_rs.py app coretest --target {target}")
        return 2
    for tool in ("delv", "dig", "openssl"):
        if not shutil.which(tool):
            print(f"{tool} is missing")
            return 2
    t = Tally()
    if "--no-internet" not in sys.argv:
        public(t, exe, server)
        dane(t, exe, server)
    if "--no-signzone" not in sys.argv:
        signzone(t, exe)
    total = t.ok + len(t.bad)
    print(f"dnssec_check: {t.ok} of {total} the same" + (f", {len(t.known)} known" if t.known else "")
          + (f"; different: {', '.join(t.bad)}" if t.bad else ""))
    return 1 if t.bad else 0


if __name__ == "__main__":
    sys.exit(main())

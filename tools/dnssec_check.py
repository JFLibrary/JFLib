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
  signzone  zones signed by BIND's dnssec-signzone (when bind9-utils is installed) with each
            algorithm, NSEC and NSEC3 with opt-out, wildcards, and broken copies (expired,
            a changed signature), served by a local Unbound as an authoritative zone on port
            55354 (its own configuration, as in dns_check.py): coretest with the zone's DS as its
            anchor against delv with the same anchor
"""
import os
import re
import shutil
import subprocess
import sys
import tempfile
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

    def same(self, label, a, b, known=None):
        if a == b:
            self.ok += 1
            print(f"  ok   {label}: {a}")
        elif known:
            self.known.append(label)
            print(f"  KNOWN {label}: netio {a}, delv {b} ({known})")
        else:
            self.bad.append(label)
            print(f"  FAIL {label}: netio {a}, delv {b}")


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
    return subprocess.run(cmd, cwd=cwd, check=True, capture_output=True, text=True).stdout


SIGN_ALGS = [("RSASHA256", 8), ("RSASHA512", 10), ("ECDSAP256SHA256", 13), ("ECDSAP384SHA384", 14), ("ED25519", 15), ("ED448", 16)]
ZONE = """$TTL 300
@        SOA   ns.@ admin.@ 1 3600 600 86400 300
@        NS    ns.@
ns       A     127.0.0.1
host     A     192.0.2.1
host     TXT   "signed by dnssec-signzone"
www      CNAME host
*.wild   A     192.0.2.2
a.ent    A     192.0.2.3
mail     MX    10 host
"""
# (name below the zone, type, what both must say)
SIGN_CASES = [("host", "A", "secure"), ("host", "TXT", "secure"), ("www", "A", "secure"), ("x.wild", "A", "secure"),
              ("x.wild", "MX", "nodata secure"), ("ent", "A", "nodata secure"), ("host", "MX", "nodata secure"),
              ("nx", "A", "nxdomain"), ("", "DNSKEY", "secure"), ("", "SOA", "secure")]
UB_PORT = 55354


def signzone(t, exe):
    keygen, signer, dsfrom = shutil.which("dnssec-keygen"), shutil.which("dnssec-signzone"), shutil.which("dnssec-dsfromkey")
    ub = shutil.which("unbound") or ("/usr/sbin/unbound" if Path("/usr/sbin/unbound").exists() else None)
    if not keygen or not signer or not dsfrom or not ub:
        print("signzone: dnssec-keygen / dnssec-signzone / dnssec-dsfromkey (bind9-utils) or unbound not installed: skipped")
        return
    sys.path.insert(0, str(ROOT / "tools"))
    import dns_check  # noqa: E402  (its Unbound handling: ports, AppArmor, the stop)
    # in /tmp/jf-unbound-*: the AppArmor rule of dns_check.py lets Unbound read there
    d = Path(tempfile.mkdtemp(prefix="jf-unbound-", dir="/tmp"))
    try:
        now = int(time.time())
        zones = []  # (zone, ds text, expected verdict override)
        for alg, num in SIGN_ALGS:
            for denial in ("nsec", "nsec3"):
                for kind in ("good", "expired", "badsig"):
                    zone = f"{kind}-{num}-{denial}.jfsig.test"
                    (d / f"{zone}.zone").write_text(ZONE)
                    ksk = run_quiet([keygen, "-q", "-a", alg, "-f", "KSK", "-K", str(d), zone], d).strip()
                    run_quiet([keygen, "-q", "-a", alg, "-K", str(d), zone], d)
                    # -O full: one record per line, fully qualified
                    args = [signer, "-q", "-S", "-O", "full", "-K", str(d), "-o", zone, "-f", f"{zone}.signed"]
                    if denial == "nsec3":
                        args += ["-3", "-", "-H", "0", "-A"]
                    if kind == "expired":
                        args += ["-s", str(now - 30 * 86400), "-e", str(now - 10 * 86400)]
                    run_quiet(args + [f"{zone}.zone"], d)
                    if kind == "badsig":
                        # host's A signature with one base64 letter changed
                        text = (d / f"{zone}.signed").read_text().splitlines()
                        for i, line in enumerate(text):
                            f = line.split()
                            if len(f) > 12 and f[0] == f"host.{zone}." and f[3] == "RRSIG" and f[4] == "A" and len(f[12]) > 5:
                                f[12] = ("B" if f[12][4] != "B" else "C").join([f[12][:4], f[12][5:]])
                                text[i] = " ".join(f)
                                break
                        (d / f"{zone}.signed").write_text("\n".join(text) + "\n")
                    ds = run_quiet([dsfrom, "-2", str(d / f"{ksk}.key")], d).split()
                    # zone. IN DS tag alg 2 hex
                    zones.append((zone, ds[3], ds[4], ds[5], "".join(ds[6:]), kind))
        conf = ["server:", f"  interface: 127.0.0.1@{UB_PORT}", "  access-control: 127.0.0.0/8 allow", "  do-daemonize: no",
                '  username: ""', '  chroot: ""', f'  directory: "{d}"', '  pidfile: ""', "  use-syslog: no", '  logfile: ""',
                "  verbosity: 1", '  module-config: "iterator"', "remote-control:", "  control-enable: yes",
                "  control-interface: 127.0.0.1", f"  control-port: {UB_PORT + 600}", "  control-use-cert: no"]
        for zone, *_ in zones:
            conf += ["auth-zone:", f'  name: "{zone}."', f'  zonefile: "{d / (zone + ".signed")}"', "  for-downstream: yes",
                     "  for-upstream: no", "  fallback-enabled: no"]
        (d / "unbound.conf").write_text("\n".join(conf) + "\n")
        p = subprocess.Popen([ub, "-c", str(d / "unbound.conf")], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
        try:
            for _ in range(50):
                if p.poll() is not None or dns_check.dig(f"{zones[0][0]}", "SOA", "127.0.0.1", UB_PORT)[0] == "NOERROR":
                    break
                time.sleep(0.2)
            if p.poll() is not None:
                print("signzone: unbound did not start:", p.stderr.read().strip()[-400:])
                t.bad.append("signzone unbound start")
                return
            print(f"zones of dnssec-signzone ({len(zones)}: algorithms {', '.join(str(n) for _, n in SIGN_ALGS)}; NSEC and NSEC3 with opt-out; good, expired, a changed signature) over Unbound's auth-zone")
            for zone, tag, alg, dt, digest, kind in zones:
                anchor = d / f"{zone}.anchor"
                anchor.write_text(f'trust-anchors {{ "{zone}." static-ds {tag} {alg} {dt} "{digest}"; }};\n')
                cases = SIGN_CASES if kind == "good" else [("host", "A", "bogus")]
                for sub, ty, want in cases:
                    name = f"{sub}.{zone}" if sub else zone
                    a = ours(exe, name, ty, f"127.0.0.1:{UB_PORT}", ("--anchor", zone, tag, alg, dt, digest))
                    # ours() adds --dnssec, which brings the root's anchors too: harmless, the zone's is deeper
                    b = delv(name, ty, "127.0.0.1", UB_PORT, ("-a", str(anchor), f"+root={zone}"))
                    t.same(f"{name} {ty}", a, b if b != "error" else want)
        finally:
            dns_check.stop_unbound(p, ub, d / "unbound.conf")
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

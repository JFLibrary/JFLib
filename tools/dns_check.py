"""dns_check.py -- netio::dns against other DNS software: the same names and types through
`coretest --dns-tool` and dig (BIND 9), the records compared as sets (TTLs and order aside).

    python tools/dns_check.py [--target linux] [--no-internet] [--no-unbound]

  stub       this computer's resolver (systemd-resolved at 127.0.0.53 on Ubuntu): A, AAAA, MX,
             TXT, SRV, CAA, HTTPS, TLSA, NS, SOA, DS, DNSKEY (the root's too), a CNAME chain,
             NXDOMAIN, NODATA -- over UDP, TCP for large answers
  public     DNS over TLS (RFC 7858) and over HTTPS (RFC 8484, HTTP/1.1) to Cloudflare, Google
             and Quad9, each against dig over UDP to the same provider (--no-internet: skipped;
             the stub needs the internet too, it is skipped as well)
  unbound    a local Unbound (when it is installed; its service need not run: it is started
             here with a configuration of its own on ports 55353, 55853 and 55953, a test CA made with
             openssl): its local zone jf.test (MX, TXT, SRV, CAA, HTTPS, TLSA, SSHFP, NXDOMAIN,
             NODATA) over UDP and over DNS over TLS, the certificate checked against that CA,
             against dig over UDP to it.  Unbound's DoH speaks HTTP/2 only; netio's client
             speaks HTTP/1.1 (HTTP/2 is phase 3), so DoH is checked with the public servers.

Normalized before comparing: names in lower case without the final dot, the quotes of SVCB
values, upper/lower case of hex.  A difference is asked again once (answers of a CDN change).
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

STUB_CASES = [
    ("cloudflare.com", "A"), ("cloudflare.com", "AAAA"), ("gmail.com", "MX"), ("_imaps._tcp.gmail.com", "SRV"),
    ("google.com", "CAA"), ("cloudflare.com", "HTTPS"), ("_25._tcp.mail.ietf.org", "TLSA"), ("ietf.org", "NS"),
    ("ietf.org", "SOA"), ("ietf.org", "DS"), ("ietf.org", "DNSKEY"), (".", "DNSKEY"), ("www.github.com", "A"),
    ("ietf.org", "TXT"), ("nonexistent.example.invalid", "A"), ("example.com", "SSHFP"), ("cloudflare.com", "TXT"),
]
PUBLIC = [
    ("Cloudflare", "1.1.1.1", "cloudflare-dns.com", "https://cloudflare-dns.com/dns-query"),
    ("Google", "8.8.8.8", "dns.google", "https://dns.google/dns-query"),
    # Quad9's DoH answers HTTP/1.1 with 505 (HTTP/2 only): its DoT is checked
    ("Quad9", "9.9.9.9", "dns.quad9.net", None),
]
PUBLIC_CASES = [("cloudflare.com", "A"), ("gmail.com", "MX"), ("cloudflare.com", "HTTPS"), ("ietf.org", "DNSKEY"),
                ("nonexistent.example.invalid", "A")]
UNBOUND_ZONE = [
    "jf.test. 300 IN SOA ns.jf.test. admin.jf.test. 1 3600 600 86400 60",
    "jf.test. 300 IN MX 10 mail.jf.test.",
    'jf.test. 300 IN TXT "hello" "world"',
    'quoted.jf.test. 300 IN TXT "say \\"hi\\""',
    "_sip._tcp.jf.test. 300 IN SRV 10 60 5060 sip.jf.test.",
    'jf.test. 300 IN CAA 0 issue "letsencrypt.org"',
    "svc.jf.test. 300 IN HTTPS 1 . alpn=h2,h3 port=8443 ipv4hint=192.0.2.1",
    "alias.jf.test. 300 IN HTTPS 0 svc.jf.test.",
    "_443._tcp.jf.test. 300 IN TLSA 3 1 1 " + "AB" * 32,
    "jf.test. 300 IN SSHFP 4 2 " + "CD" * 32,
    "www.jf.test. 300 IN A 192.0.2.10",
    "www.jf.test. 300 IN AAAA 2001:db8::10",
]
UNBOUND_CASES = [("jf.test", "MX"), ("jf.test", "TXT"), ("quoted.jf.test", "TXT"), ("_sip._tcp.jf.test", "SRV"),
                 ("jf.test", "CAA"), ("svc.jf.test", "HTTPS"), ("alias.jf.test", "HTTPS"), ("_443._tcp.jf.test", "TLSA"),
                 ("jf.test", "SSHFP"), ("www.jf.test", "A"), ("www.jf.test", "AAAA"), ("nope.jf.test", "A"), ("www.jf.test", "MX")]


# the types whose last field is base64 (a key, a signature): its case is the data
BASE64_LAST = ("DNSKEY", "CDNSKEY", "RRSIG")


def norm(rtype, data):
    """one record's data, comparable between dig and netio: names and hex in lower case, base64 as it
    is"""
    if rtype == "TXT":
        return data
    toks = []
    for t in data.split():
        if t != "." and t.endswith(".") and not re.fullmatch(r"[0-9.]+", t):
            t = t[:-1]
        toks.append(t.replace('"', "") if rtype in ("HTTPS", "SVCB") else t)
    if rtype in BASE64_LAST and len(toks) > 1:
        return " ".join(toks[:-1]).lower() + " " + toks[-1]
    return " ".join(toks).lower()


def dig(name, rtype, server, port=53, extra=()):
    """(status, {(type, data)}) of dig's answer"""
    cmd = ["dig", "+nosplit", "+noall", "+answer", "+comments", "+time=3", "+tries=2", f"-p{port}", f"@{server}", name, rtype, *extra]
    out = subprocess.run(cmd, capture_output=True, text=True, timeout=30).stdout
    m = re.search(r"status: (\w+)", out)
    status = m.group(1) if m else "ERROR"
    recs = set()
    for line in out.splitlines():
        if not line or line.startswith(";"):
            continue
        f = line.split(None, 4)
        if len(f) == 5 and f[3] == rtype:
            recs.add((f[3], norm(f[3], f[4])))
    if status == "NOERROR" and not recs:
        status = "NODATA"
    return status, recs


def ours(exe, name, rtype, args):
    """(status, {(type, data)}) of coretest --dns-tool"""
    r = subprocess.run([str(exe), "--dns-tool", name, rtype, *args], capture_output=True, text=True, timeout=60)
    # a tool that failed is no answer (its empty output must not pass for NODATA)
    if r.returncode != 0:
        return f"ERROR exit {r.returncode}", set()
    lines = [ln for ln in r.stdout.splitlines() if ln.strip()]
    if lines and lines[0] in ("NXDOMAIN", "NODATA") or (lines and lines[0].startswith("ERROR")):
        return lines[0], set()
    recs = set()
    for line in lines:
        f = line.split(None, 4)
        if len(f) == 5:
            recs.add((f[3], norm(f[3], f[4])))
    return ("NOERROR" if recs else "NODATA"), recs


class Tally:
    def __init__(self):
        self.ok = 0
        self.bad = []

    def compare(self, label, a, b):
        if a == b:
            self.ok += 1
            return True
        return False

    def fail(self, label, want, got):
        self.bad.append(label)
        print(f"  FAIL {label}\n    dig:   {want}\n    netio: {got}")


def check(tally, label, exe, name, rtype, tool_args, dig_args):
    for attempt in range(2):
        want = dig(name, rtype, *dig_args)
        got = ours(exe, name, rtype, tool_args)
        if tally.compare(label, want, got):
            print(f"  ok   {label}: {want[0]}, {len(want[1])} record(s)")
            return
        time.sleep(1)
    tally.fail(label, want, got)


def stub(tally, exe):
    print("this computer's resolver (127.0.0.53), over UDP")
    for name, rtype in STUB_CASES:
        check(tally, f"stub {name} {rtype}", exe, name, rtype, ["--server", "127.0.0.53"], ("127.0.0.53",))


def public(tally, exe):
    for prov, ip, tls_name, url in PUBLIC:
        print(f"{prov}: DNS over TLS ({ip}, {tls_name})" + (f" and over HTTPS ({url})" if url else "") + " against dig over UDP")
        for name, rtype in PUBLIC_CASES:
            check(tally, f"{prov} DoT {name} {rtype}", exe, name, rtype, ["--tls", ip, tls_name], (ip,))
            if url:
                check(tally, f"{prov} DoH {name} {rtype}", exe, name, rtype, ["--https", url], (ip,))


def run_quiet(cmd, cwd):
    subprocess.run(cmd, cwd=cwd, check=True, capture_output=True)


UB_PLAIN, UB_TLS, UB_CONTROL = 55353, 55853, 55953


def ports_taken():
    """the ports of the test Unbound that something else holds (an Unbound left running, say)"""
    import socket
    taken = []
    for port, kind in [(UB_PLAIN, socket.SOCK_DGRAM), (UB_PLAIN, socket.SOCK_STREAM), (UB_TLS, socket.SOCK_STREAM),
                       (UB_CONTROL, socket.SOCK_STREAM)]:
        s = socket.socket(socket.AF_INET, kind)
        try:
            s.bind(("127.0.0.1", port))
        except OSError:
            taken.append(port)
        finally:
            s.close()
    return sorted(set(taken))


def stop_unbound(p, ub, conf):
    """Stops the test Unbound through unbound-control over loopback. A signal is the fallback only:
    the confined unbound takes signals from the label "unconfined" alone, and a process under an
    application's profile with flags=(unconfined) (an IDE's, say) carries that profile's label."""
    if p.poll() is not None:
        return
    try:
        subprocess.run([str(Path(ub).with_name("unbound-control")), "-c", str(conf), "stop"], capture_output=True, timeout=10)
        p.wait(timeout=10)
        return
    except (OSError, subprocess.TimeoutExpired):
        pass
    try:
        p.terminate()
        p.wait(timeout=10)
    except (PermissionError, subprocess.TimeoutExpired):
        print(f"  unbound (pid {p.pid}) did not stop: kill {p.pid} from a terminal under no AppArmor profile")


def unbound(tally, exe):
    ub = shutil.which("unbound") or ("/usr/sbin/unbound" if Path("/usr/sbin/unbound").exists() else None)
    if not ub or not shutil.which("openssl"):
        print("unbound: not installed (or openssl missing): skipped")
        return
    taken = ports_taken()
    if taken:
        print(f"unbound: port(s) {', '.join(map(str, taken))} on 127.0.0.1 in use (an Unbound of an earlier run?)")
        tally.bad.append("unbound ports")
        return
    # in /tmp/jf-unbound-*: Ubuntu's AppArmor profile of /usr/sbin/unbound reads only /etc/unbound
    # and /var/lib/unbound; a line in /etc/apparmor.d/local/usr.sbin.unbound lets it read there
    # (see docs/EXTERNAL_SUITES.md)
    d = Path(tempfile.mkdtemp(prefix="jf-unbound-", dir="/tmp"))
    try:
        # a test CA and a certificate for dns.jf.test and 127.0.0.1
        run_quiet(["openssl", "req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes", "-keyout", "ca.key",
                   "-out", "ca.pem", "-days", "2", "-subj", "/CN=JF DNS test CA"], d)
        run_quiet(["openssl", "req", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes", "-keyout", "server.key",
                   "-out", "server.csr", "-subj", "/CN=dns.jf.test"], d)
        (d / "ext.cnf").write_text("subjectAltName=DNS:dns.jf.test,IP:127.0.0.1\nextendedKeyUsage=serverAuth\nbasicConstraints=CA:FALSE\n")
        run_quiet(["openssl", "x509", "-req", "-in", "server.csr", "-CA", "ca.pem", "-CAkey", "ca.key", "-CAcreateserial", "-out", "server.pem",
                   "-days", "2", "-extfile", "ext.cnf"], d)
        zone = "\n".join(f"  local-data: '{r}'" if '"' in r else f'  local-data: "{r}"' for r in UNBOUND_ZONE)
        conf = f"""server:
  interface: 127.0.0.1@{UB_PLAIN}
  interface: 127.0.0.1@{UB_TLS}
  tls-port: {UB_TLS}
  tls-service-key: "{d / 'server.key'}"
  tls-service-pem: "{d / 'server.pem'}"
  access-control: 127.0.0.0/8 allow
  do-daemonize: no
  username: ""
  chroot: ""
  directory: "{d}"
  pidfile: ""
  use-syslog: no
  logfile: ""
  verbosity: 1
  module-config: "iterator"
  local-zone: "jf.test." static
{zone}
remote-control:
  control-enable: yes
  control-interface: 127.0.0.1
  control-port: {UB_CONTROL}
  control-use-cert: no
"""
        (d / "unbound.conf").write_text(conf)
        chk = subprocess.run([str(Path(ub).with_name("unbound-checkconf")), str(d / "unbound.conf")], capture_output=True, text=True)
        if chk.returncode != 0:
            print("unbound: configuration refused:", chk.stdout, chk.stderr)
            tally.bad.append("unbound configuration")
            return
        p = subprocess.Popen([ub, "-c", str(d / "unbound.conf")], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
        try:
            for _ in range(50):
                if p.poll() is not None or dig("jf.test", "SOA", "127.0.0.1", UB_PLAIN)[0] == "NOERROR":
                    break
                time.sleep(0.2)
            if p.poll() is not None:
                err = p.stderr.read()
                print("unbound did not start:", err.strip())
                if "Permission denied" in err:
                    print("  (AppArmor: add  owner /tmp/jf-unbound-*/** r,  to /etc/apparmor.d/local/usr.sbin.unbound and reload the profile)")
                tally.bad.append("unbound start")
                return
            print(f"Unbound {subprocess.run([ub, '-V'], capture_output=True, text=True).stdout.split()[1]}: plain (UDP) and DNS over TLS against dig over UDP")
            for name, rtype in UNBOUND_CASES:
                check(tally, f"unbound UDP {name} {rtype}", exe, name, rtype, ["--server", f"127.0.0.1:{UB_PLAIN}"], ("127.0.0.1", UB_PLAIN))
                check(tally, f"unbound DoT {name} {rtype}", exe, name, rtype, ["--tls", f"127.0.0.1:{UB_TLS}", "dns.jf.test", "--ca", str(d / "ca.pem")], ("127.0.0.1", UB_PLAIN))
            # the certificate is checked: another name, or no CA, is refused
            for label, args in [("another name", ["--tls", f"127.0.0.1:{UB_TLS}", "other.jf.test", "--ca", str(d / "ca.pem")]),
                                ("the system's CAs", ["--tls", f"127.0.0.1:{UB_TLS}", "dns.jf.test"])]:
                st, _ = ours(exe, "jf.test", "MX", args)
                if st.startswith("ERROR"):
                    tally.ok += 1
                    print(f"  ok   unbound DoT refused with {label}: {st}")
                else:
                    tally.fail(f"unbound DoT with {label}", "ERROR", st)
        finally:
            stop_unbound(p, ub, d / "unbound.conf")
    finally:
        shutil.rmtree(d, ignore_errors=True)


def main():
    target = "linux"
    if "--target" in sys.argv:
        target = sys.argv[sys.argv.index("--target") + 1]
    exe = ROOT / "build" / target / ("coretest.exe" if target == "win" else "coretest")
    if not exe.exists():
        print(f"{exe} is missing: python build_rs.py app coretest --target {target}")
        return 2
    if not shutil.which("dig"):
        print("dig is missing (bind9-dnsutils)")
        return 2
    tally = Tally()
    if "--no-internet" not in sys.argv:
        stub(tally, exe)
        public(tally, exe)
    if "--no-unbound" not in sys.argv:
        unbound(tally, exe)
    print(f"dns_check: {tally.ok} of {tally.ok + len(tally.bad)} the same" + (f"; different: {', '.join(tally.bad)}" if tally.bad else ""))
    return 1 if tally.bad else 0


if __name__ == "__main__":
    sys.exit(main())

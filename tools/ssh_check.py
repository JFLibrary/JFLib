"""ssh_check.py -- netpkt::ssh and netio::ssh against OpenSSH (Linux).

    python tools/ssh_check.py [--quick] [--no-audit]

Needs build/linux/coretest (python build_rs.py app coretest --target linux), OpenSSH's ssh,
sshd and ssh-keygen of OpenSSH 9.9 or newer (mlkem768x25519-sha256; checked before the start;
tested with 10.2).  Nothing is installed and no system setting changes: sshd runs as this user
on a free port of 127.0.0.1 with its own configuration and host keys in a temporary folder.

  client   netio::ssh's client (coretest --ssh-client) against sshd: every key exchange
           (mlkem768x25519-sha256, curve25519-sha256 and its @libssh.org name) with every cipher
           (chacha20-poly1305, aes256-gcm, aes128-gcm, aes256-ctr, aes128-ctr) and host key
           algorithm (ssh-ed25519, ecdsa-sha2-nistp256 / 384, rsa-sha2-512 / 256); the host keys
           checked against a known_hosts file ssh-keygen -H hashed; logins with user keys of
           every type made by ssh-keygen, two of them encrypted with a passphrase (bcrypt);
           exec, a terminal, a login shell, a signal, direct-tcpip to an echo server, a new key
           exchange
  server   OpenSSH's ssh against the core as a server (coretest --ssh-core-serve): the same
           matrix through a sha256 of 200 kB of stdin, logins with user keys of every type
           (RSA signs with rsa-sha2-512, named in the server's server-sig-algs), the strict key
           exchange in use, ssh's view of the host key's fingerprint
  audit    ssh-audit against the core server: no algorithm it fails.  ssh-audit comes from PyPI
           into build/ssh-audit (pip install --target, on the first run)

--quick: only mlkem768x25519-sha256 with each cipher and host key (15 instead of 75 a side).
"""
import argparse
import hashlib
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CORETEST = ROOT / "build" / "linux" / "coretest"
KEX = ["mlkem768x25519-sha256", "curve25519-sha256", "curve25519-sha256@libssh.org"]
CIPHERS = ["chacha20-poly1305@openssh.com", "aes256-gcm@openssh.com", "aes128-gcm@openssh.com", "aes256-ctr", "aes128-ctr"]
HOSTKEYS = ["ssh-ed25519", "ecdsa-sha2-nistp256", "ecdsa-sha2-nistp384", "rsa-sha2-512", "rsa-sha2-256"]
MACS = ["hmac-sha2-256-etm@openssh.com", "hmac-sha2-512-etm@openssh.com", "hmac-sha2-256", "hmac-sha2-512"]


class Tally:
    def __init__(self):
        self.ok, self.bad = 0, []

    def check(self, cond, what, detail=""):
        if cond:
            self.ok += 1
        else:
            self.bad.append(what)
            print(f"  FAIL {what}" + (f": {detail}" if detail else ""))
        return cond


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def keygen(path, kind, bits=None, passphrase=""):
    args = ["ssh-keygen", "-q", "-t", kind, "-N", passphrase, "-C", "", "-f", str(path)]
    if bits:
        args[2:2] = ["-b", str(bits)]
    subprocess.run(args, check=True, stdin=subprocess.DEVNULL)


def wait_listening(proc, log, port, secs=10):
    """sshd says it listens on the port (not another program that took it after free_port), or
    it ended"""
    end = time.time() + secs
    while time.time() < end and proc.poll() is None:
        if f"Server listening on 127.0.0.1 port {port}." in log.read_text(errors="replace"):
            return True
        time.sleep(0.1)
    return False


def core_server(extra, stderr=subprocess.PIPE):
    """the core as a server (coretest --ssh-core-serve) on a free port; another port when that one
    was taken meanwhile (it says "ready" once it listens) -> (process, port) or (None, None)"""
    for _ in range(3):
        port = free_port()
        p = subprocess.Popen([str(CORETEST), "--ssh-core-serve", str(port)] + extra, stdout=subprocess.PIPE, stderr=stderr, text=True)
        if p.stdout.readline().strip() == "ready":
            return p, port
        p.kill()
        p.wait()
    return None, None


def ssh_args(known, port):
    """ssh's options for the core server on this port with this known_hosts file"""
    return ["ssh", "-n", "-F", "none", "-o", "BatchMode=yes", "-o", "StrictHostKeyChecking=yes", "-o", "IdentityAgent=none",
            "-o", f"UserKnownHostsFile={known}", "-p", str(port)]


def echo_server():
    """a TCP echo server on a free port of 127.0.0.1 (a thread per connection) -> its port"""
    srv = socket.socket()
    srv.bind(("127.0.0.1", 0))
    srv.listen(16)

    def one(c):
        with c:
            while True:
                d = c.recv(65536)
                if not d:
                    return
                c.sendall(d)

    def loop():
        while True:
            c, _ = srv.accept()
            threading.Thread(target=one, args=(c,), daemon=True).start()

    threading.Thread(target=loop, daemon=True).start()
    return srv.getsockname()[1]


def client_side(t, tmp, combos):
    """netio's client against OpenSSH's sshd"""
    print("client: netio::ssh against OpenSSH's sshd")
    hosts = {"ed25519": None, "ecdsa256": ("ecdsa", 256), "ecdsa384": ("ecdsa", 384), "rsa": ("rsa", 3072)}
    for name, kb in hosts.items():
        keygen(tmp / f"host_{name}", kb[0] if kb else "ed25519", kb[1] if kb else None)
    users = [("ed25519", "ed25519", None, "geheim eins"), ("ecdsa", "ecdsa", 384, ""), ("rsa", "rsa", 3072, "geheim zwei")]
    for name, kind, bits, pw in users:
        keygen(tmp / f"user_{name}", kind, bits, pw)
    (tmp / "authorized_keys").write_text("".join((tmp / f"user_{n}.pub").read_text() for n, *_ in users))
    cfg = tmp / "sshd_config"
    # a free port; another one when a program took it before sshd could
    for _ in range(3):
        port = free_port()
        cfg.write_text("\n".join([f"Port {port}", "ListenAddress 127.0.0.1"] + [f"HostKey {tmp / f'host_{n}'}" for n in hosts] + [
            f"AuthorizedKeysFile {tmp / 'authorized_keys'}", "PasswordAuthentication no", "KbdInteractiveAuthentication no",
            "UsePAM no", "StrictModes no", f"PidFile {tmp / 'sshd.pid'}", "AllowTcpForwarding yes", "PermitTTY yes",
            # every algorithm the matrix asks for (OpenSSH 10 offers them all by default but rsa-sha2-256 last)
            "KexAlgorithms " + ",".join(KEX), "Ciphers " + ",".join(CIPHERS),
            "HostKeyAlgorithms " + ",".join(HOSTKEYS), "MACs " + ",".join(MACS), "LogLevel VERBOSE", ""]))
        log = open(tmp / "sshd.log", "w")
        sshd = subprocess.Popen([shutil.which("sshd") or "/usr/sbin/sshd", "-D", "-e", "-f", str(cfg)], stdout=log, stderr=log)
        up = wait_listening(sshd, tmp / "sshd.log", port)
        if up or "Bind to port" not in (tmp / "sshd.log").read_text(errors="replace"):
            break
        sshd.kill()
        sshd.wait()
        log.close()
    try:
        if not t.check(up, "sshd up", (tmp / "sshd.log").read_text()[-400:]):
            return
        # known_hosts with every host key, hashed by ssh-keygen -H
        known = tmp / "known_hosts"
        known.write_text("".join(f"[127.0.0.1]:{port} " + " ".join((tmp / f"host_{n}.pub").read_text().split()[:2]) + "\n" for n in hosts))
        subprocess.run(["ssh-keygen", "-q", "-H", "-f", str(known)], check=True, stdin=subprocess.DEVNULL, capture_output=True)
        t.check(known.read_text().startswith("|1|"), "known_hosts hashed by ssh-keygen -H")
        echo = echo_server()
        user = os.environ.get("USER") or os.getlogin()

        def run(extra, key="ed25519", pw="geheim eins", forward=False):
            args = [str(CORETEST), "--ssh-client", str(port), "--user", user, "--key", str(tmp / f"user_{key}"), "--known", str(known)] + extra
            if pw:
                args += ["--pass", pw]
            if forward:
                args += ["--forward", str(echo)]
            r = subprocess.run(args, capture_output=True, text=True, timeout=120)
            return r.returncode, r.stdout

        for kex, cipher, hk in combos:
            code, out = run(["--kex", kex, "--cipher", cipher, "--hostkey", hk])
            t.check(code == 0, f"client {kex} {cipher} {hk}", out.strip()[-600:])
        for mac in MACS:
            for cipher in ("aes256-ctr", "aes128-ctr"):
                code, out = run(["--cipher", cipher, "--mac", mac])
                t.check(code == 0, f"client {cipher} {mac}", out.strip()[-600:])
        for name, kind, bits, pw in users:
            code, out = run([], key=name, pw=pw, forward=True)
            first = out.splitlines()[0] if out else ""
            t.check(code == 0, f"client: a {name} user key{' (encrypted)' if pw else ''}, direct-tcpip", out.strip()[-600:])
            if name == "ed25519":
                print(f"  {first[5:]}")
        code, out = run([], pw="falsch")
        t.check(code != 0 and "key file" in out, "client: a wrong passphrase is refused", out.strip())
    finally:
        sshd.terminate()
        sshd.wait(timeout=10)
        log.close()


def server_side(t, tmp, combos, audit):
    """OpenSSH's ssh against the core server"""
    print("server: OpenSSH's ssh against netpkt::ssh's core")
    keygen(tmp / "id", "ed25519")
    srv, port = core_server(["--authorized", str(tmp / "id.pub"), "--hostkey-out", str(tmp / "host.pub")])
    if not t.check(srv is not None, "core server up"):
        return
    try:
        lines = (tmp / "host.pub").read_text().splitlines()
        (tmp / "known").write_text("".join(f"[127.0.0.1]:{port} " + " ".join(l.split()[:2]) + "\n" for l in lines))
        base = ssh_args(tmp / "known", port)
        data = os.urandom(200_000)
        want = f"{hashlib.sha256(data).hexdigest()} {len(data)}\n".encode()
        for kex, cipher, hk in combos:
            args = [a for a in base if a != "-n"] + ["-o", f"KexAlgorithms={kex}", "-o", f"Ciphers={cipher}", "-o", "MACs=hmac-sha2-256",
                                                     "-o", f"HostKeyAlgorithms={hk}", "-i", str(tmp / "id"), "bc@127.0.0.1", "sha256"]
            r = subprocess.run(args, input=data, capture_output=True, timeout=60)
            t.check(r.returncode == 0 and r.stdout == want, f"server {kex} {cipher} {hk}", r.stderr.decode(errors="replace")[-300:])
        for mac in MACS:
            for cipher in ("aes256-ctr", "aes128-ctr"):
                args = [a for a in base if a != "-n"] + ["-o", f"Ciphers={cipher}", "-o", f"MACs={mac}", "-i", str(tmp / "id"), "bc@127.0.0.1", "sha256"]
                r = subprocess.run(args, input=data, capture_output=True, timeout=60)
                t.check(r.returncode == 0 and r.stdout == want, f"server {cipher} {mac}", r.stderr.decode(errors="replace")[-300:])
        r = subprocess.run(base + ["-vvv", "-i", str(tmp / "id"), "bc@127.0.0.1", "echo x"], capture_output=True, text=True, timeout=60)
        fp = subprocess.run(["ssh-keygen", "-lf", str(tmp / "host.pub")], capture_output=True, text=True).stdout.split()[1]
        t.check(fp in r.stderr, f"server: ssh sees the fingerprint the library shows ({fp})")
        t.check("will use strict KEX ordering" in r.stderr, "server: the strict key exchange in use (Terrapin)")
        t.check("post-quantum" not in r.stderr.lower() or "not using" not in r.stderr.lower(), "server: no post-quantum warning from ssh")
        t.check("server-sig-algs=<ssh-ed25519,ecdsa-sha2-nistp256,ecdsa-sha2-nistp384,rsa-sha2-512,rsa-sha2-256>" in r.stderr, "server: server-sig-algs (RFC 8308)")
        for kind, bits in (("rsa", 3072), ("ecdsa", 256), ("ecdsa", 384)):
            u = tmp / f"u_{kind}{bits}"
            keygen(u, kind, bits)
            s2, port2 = core_server(["--authorized", f"{u}.pub", "--hostkey-out", str(tmp / "h2.pub")], stderr=subprocess.DEVNULL)
            if not t.check(s2 is not None, f"server: a {kind}-{bits} user key: core server up"):
                continue
            try:
                k2 = tmp / "known2"
                k2.write_text("".join(f"[127.0.0.1]:{port2} " + " ".join(l.split()[:2]) + "\n" for l in (tmp / "h2.pub").read_text().splitlines()))
                r = subprocess.run(ssh_args(k2, port2) + ["-i", str(u), "bc@127.0.0.1", "echo user key"], capture_output=True, text=True, timeout=60)
                t.check(r.returncode == 0 and r.stdout == "user key\n", f"server: a {kind}-{bits} user key", r.stderr[-300:])
            finally:
                s2.kill()
                s2.wait()
        if audit:
            audit_side(t, port)
    finally:
        srv.kill()
        srv.wait()


def audit_side(t, port):
    """ssh-audit against the core server (from PyPI into build/ssh-audit, once: pure Python, no
    virtual environment needed)"""
    target = ROOT / "build" / "ssh-audit"
    if not (target / "ssh_audit").exists():
        print("  (ssh-audit: installing from PyPI into build/ssh-audit)")
        subprocess.run([sys.executable, "-m", "pip", "install", "-q", "--target", str(target), "ssh-audit"], check=True)
    env = dict(os.environ, PYTHONPATH=str(target))
    r = subprocess.run([sys.executable, "-m", "ssh_audit", "-n", "-p", str(port), "127.0.0.1"], capture_output=True, text=True, timeout=120, env=env)
    out = r.stdout
    # a scan that did not run is no pass: ssh-audit's exit code for a connection error or another
    # error (read from its module: 3.9.0 has 1 and -1, failures 3, warnings 2), or no report (an
    # error on stderr)
    codes = subprocess.run([sys.executable, "-c", "from ssh_audit import exitcodes as e; print(e.CONNECTION_ERROR, e.UNKNOWN_ERROR)"],
                           capture_output=True, text=True, env=env).stdout.split()
    broken = {int(c) % 256 for c in codes}
    if not t.check(len(codes) == 2 and r.returncode % 256 not in broken and "# key exchange algorithms" in out and "# host-key algorithms" in out,
                   "audit: ssh-audit scanned the server",
                   f"exit {r.returncode}: {(r.stderr or out).strip()[-400:]}"):
        return
    fails = [l.strip() for l in out.splitlines() if "[fail]" in l]
    warns = [l.strip() for l in out.splitlines() if "[warn]" in l]
    # ssh-audit fails the NIST curves on principle ("suspected as being backdoored"); OpenSSH ships
    # them, the test server offers them because it has a key of every type
    known = [f for f in fails if f.startswith("(key) ecdsa-sha2-nistp")]
    print(f"  ssh-audit: {len(fails)} fail ({len(known)} of them its rule against the NIST curves), {len(warns)} warn")
    for w in known + warns:
        print(f"    {w}")
    t.check(len(fails) == len(known), "audit: ssh-audit fails no algorithm (but the NIST curves)", "; ".join(f for f in fails if f not in known) + (f" | stderr: {r.stderr.strip()[-300:]}" if r.stderr.strip() else ""))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--quick", action="store_true")
    ap.add_argument("--no-audit", action="store_true")
    a = ap.parse_args()
    if not CORETEST.exists():
        print(f"{CORETEST} is missing: python build_rs.py app coretest --target linux")
        return 2
    for tool in ("ssh", "sshd", "ssh-keygen"):
        if not (shutil.which(tool) or Path("/usr/sbin/" + tool).exists()):
            print(f"{tool} is missing (OpenSSH)")
            return 2
    print(subprocess.run(["ssh", "-V"], capture_output=True, text=True).stderr.strip())
    # every key exchange of the matrix (mlkem768x25519-sha256 came with OpenSSH 9.9; sshd is of the
    # same OpenSSH, and fails to start on a name it does not know)
    have = subprocess.run(["ssh", "-Q", "kex"], capture_output=True, text=True).stdout.split()
    missing = [k for k in KEX if k not in have]
    if missing:
        print(f"this OpenSSH lacks {', '.join(missing)} (OpenSSH 9.9 or newer)")
        return 2
    kexes = KEX[:1] if a.quick else KEX
    combos = [(k, c, h) for k in kexes for c in CIPHERS for h in HOSTKEYS]
    t = Tally()
    tmp = Path(tempfile.mkdtemp(prefix="ssh-check-"))
    try:
        client_side(t, tmp, combos)
        server_side(t, tmp, combos, not a.no_audit)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    total = t.ok + len(t.bad)
    print(f"ssh_check: {t.ok} of {total} the same" + (f"; different: {', '.join(t.bad)}" if t.bad else ""))
    return 1 if t.bad else 0


if __name__ == "__main__":
    sys.exit(main())

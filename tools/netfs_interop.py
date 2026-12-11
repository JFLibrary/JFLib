"""netfs_interop.py -- lib/netfs and cas's stores on servers (S3, WebDAV, SFTP) against other programs (Linux).

    python tools/netfs_interop.py [--rclone FILE] [--minio FILE] [--only curl|rclone-s3|rclone-dav|openssh-sftp|minio]

Needs build/linux/coretest (python build_rs.py app coretest --target linux) and curl 7.75 or newer
(--aws-sigv4).  Nothing is installed and no setting changes: each server runs as this user on a
free port of 127.0.0.1 with its data in a temporary folder.  A server that is not there (no
--rclone / --minio, nothing of that name on the PATH) is reported as SKIPPED, never as passed.

  curl       curl --aws-sigv4 against coretest's own S3 server (coretest --s3-serve): PUT, GET, a
             range, HEAD, a listing with a query, DELETE, a key with a space and letters beyond
             ASCII.  The server checks every signature with netfs::sigv4: curl and netfs sign
             alike.  A wrong secret is refused (403).
  rclone-s3  rclone serve s3 (1.65 or newer; --auth-key, so SigV4 is checked): coretest
             --netfs-against s3 -- objects, ranges, HEAD, DELETE, listings in pages of 2 and with a
             delimiter, a wrong secret refused, a repository's whole life in an S3Store, the lock
             (a second holder kept out, a lock object removed behind the holder's back)
  rclone-dav rclone serve webdav (Basic authentication; class 1 and 2, its locks in memory):
             coretest --netfs-against dav -- files of any name, ranges, PROPFIND, MOVE with and
             without overwriting, DELETE, a wrong password refused, locks; a repository's whole
             life in a DavStore with the server's lock and with lock objects; a lock object
             removed behind the holder's back
  openssh-sftp  OpenSSH's sshd (as this user, a free port, its own host and user keys, as
             tools/ssh_check.py runs it) with sftp-server, which netio::ssh starts per session:
             coretest --netfs-against sftp -- extensions, files in pieces in flight (synced),
             ranges, stat, listings, rename with and without replacing, remove, a repository's
             whole life in an SftpStore, the lock.  Other clients alongside: OpenSSH's sftp writes
             a file netfs reads, curl's sftp:// (libssh2) reads the one netfs wrote
  minio      the same against MinIO (`minio server`); MinIO no longer publishes binaries of its
             community edition, so it runs only where one is at hand

Tested with curl 8.18 and rclone 1.76.0.
"""
import argparse
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CORETEST = ROOT / "build" / "linux" / "coretest"
# coretest's S3 server (apps/coretest/src/s3srv.rs)
SRV_ACCESS, SRV_SECRET, SRV_BUCKET = "AKIDCORETEST", "coretest/secret+key", "test"
# the key pair the other servers are started with
ACCESS, SECRET = "AKIDNETFSINTEROP", "netfs/interop+secret"


class Tally:
    def __init__(self):
        self.ok, self.bad, self.skipped = 0, [], []

    def check(self, cond, what, detail=""):
        if cond:
            self.ok += 1
        else:
            self.bad.append(what)
            print(f"  FAIL {what}" + (f": {detail}" if detail else ""))
        return cond

    def skip(self, what, why):
        self.skipped.append(what)
        print(f"  SKIPPED {what}: {why}")


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def wait_port(proc, port, secs=15):
    """the process listens on the port (or it ended)"""
    end = time.time() + secs
    while time.time() < end and proc.poll() is None:
        with socket.socket() as s:
            s.settimeout(0.2)
            if s.connect_ex(("127.0.0.1", port)) == 0:
                return True
        time.sleep(0.1)
    return False


def curl(*args, data=None):
    """curl with its status -> (HTTP status, body); status 0 when the transfer failed (curl's
    exit code not 0: an answer cut short still printed the status it began with)"""
    r = subprocess.run(["curl", "-sS", "-o", "-", "-w", "\n%{http_code}", *args], input=data, capture_output=True, timeout=60)
    if r.returncode != 0:
        return 0, r.stderr
    out = r.stdout
    i = out.rfind(b"\n")
    try:
        return int(out[i + 1:]), out[:i]
    except ValueError:
        return 0, r.stderr


def check_curl(t):
    print("curl: curl --aws-sigv4 against coretest's S3 server")
    p = subprocess.Popen([str(CORETEST), "--s3-serve", "0"], stdout=subprocess.PIPE, text=True)
    try:
        line = p.stdout.readline().split()
        if not t.check(len(line) == 2 and line[0] == "port", "coretest --s3-serve starts", str(line)):
            return
        base = f"http://127.0.0.1:{line[1]}/{SRV_BUCKET}"
        sig = ["--aws-sigv4", "aws:amz:us-east-1:s3", "--user", f"{SRV_ACCESS}:{SRV_SECRET}"]
        body = bytes(range(256)) * 40
        st, _ = curl(*sig, "-X", "PUT", "--data-binary", "@-", f"{base}/c/one.bin", data=body)
        t.check(st == 200, "curl: PUT signed by curl, checked by netfs::sigv4", st)
        st, got = curl(*sig, f"{base}/c/one.bin")
        t.check(st == 200 and got == body, "curl: GET", st)
        st, got = curl(*sig, "-H", "Range: bytes=10-19", f"{base}/c/one.bin")
        t.check(st == 206 and got == body[10:20], "curl: GET with a range (Range signed)", st)
        st, _ = curl(*sig, "-I", f"{base}/c/one.bin")
        t.check(st == 200, "curl: HEAD", st)
        st, _ = curl(*sig, "-X", "PUT", "--data-binary", "@-", f"{base}/c/a%20b%C3%BC.txt", data=b"odd")
        t.check(st == 200, "curl: a key with a space and a letter beyond ASCII", st)
        st, got = curl(*sig, f"{base}?list-type=2&prefix=c/&max-keys=10")
        t.check(st == 200 and b"<Key>c/one.bin</Key>" in got and "<Key>c/a bü.txt</Key>".encode() in got, "curl: a listing (the query signed sorted and encoded)", got[:300])
        st, _ = curl(*sig, "-X", "DELETE", f"{base}/c/one.bin")
        t.check(st == 204, "curl: DELETE", st)
        bad = ["--aws-sigv4", "aws:amz:us-east-1:s3", "--user", f"{SRV_ACCESS}:wrong"]
        st, got = curl(*bad, f"{base}/c/a%20b%C3%BC.txt")
        t.check(st == 403 and b"SignatureDoesNotMatch" in got, "curl: a wrong secret is refused", st)
    finally:
        p.kill()
        p.wait()


def against(t, name, endpoint, bucket):
    r = subprocess.run([str(CORETEST), "--netfs-against", "s3", "--endpoint", endpoint, "--bucket", bucket, "--access-key", ACCESS,
                        "--secret-key", SECRET], capture_output=True, text=True, timeout=900)
    for line in r.stdout.splitlines():
        if line.startswith("FAIL") or line.startswith("interop"):
            print("  " + line)
    t.check(r.returncode == 0, f"{name}: coretest --netfs-against s3", r.stdout[-400:] + r.stderr[-400:])


def find(given, name):
    return given or shutil.which(name)


def check_rclone(t, exe):
    print("rclone-s3: rclone serve s3 against netfs and cas")
    if not exe:
        return t.skip("rclone-s3", "no rclone (--rclone FILE)")
    ver = subprocess.run([exe, "version"], capture_output=True, text=True).stdout.split("\n")[0]
    print(f"  {ver}")
    with tempfile.TemporaryDirectory() as d:
        (Path(d) / "bkt").mkdir()
        port = free_port()
        log = open(Path(d) / "rclone.log", "w")
        p = subprocess.Popen([exe, "serve", "s3", "--auth-key", f"{ACCESS},{SECRET}", "--addr", f"127.0.0.1:{port}", "--config", os.devnull, d],
                             stdout=log, stderr=log)
        try:
            if t.check(wait_port(p, port), "rclone-s3: rclone serve s3 up", (Path(d) / "rclone.log").read_text()[-400:]):
                against(t, "rclone-s3", f"http://127.0.0.1:{port}/", "bkt")
        finally:
            p.terminate()
            p.wait()
            log.close()


def check_rclone_dav(t, exe):
    print("rclone-dav: rclone serve webdav against netfs and cas")
    if not exe:
        return t.skip("rclone-dav", "no rclone (--rclone FILE)")
    with tempfile.TemporaryDirectory() as d:
        port = free_port()
        log = open(Path(d) / "rclone.log", "w")
        (Path(d) / "files").mkdir()
        p = subprocess.Popen([exe, "serve", "webdav", "--user", ACCESS, "--pass", SECRET, "--addr", f"127.0.0.1:{port}", "--config", os.devnull,
                              str(Path(d) / "files")], stdout=log, stderr=log)
        try:
            if t.check(wait_port(p, port), "rclone-dav: rclone serve webdav up", (Path(d) / "rclone.log").read_text()[-400:]):
                r = subprocess.run([str(CORETEST), "--netfs-against", "dav", "--url", f"http://127.0.0.1:{port}/", "--user", ACCESS,
                                    "--password", SECRET], capture_output=True, text=True, timeout=900)
                for line in r.stdout.splitlines():
                    if line.startswith("FAIL") or line.startswith("interop"):
                        print("  " + line)
                t.check(r.returncode == 0, "rclone-dav: coretest --netfs-against dav", r.stdout[-400:] + r.stderr[-400:])
        finally:
            p.terminate()
            p.wait()
            log.close()


def rng_bytes(seed, n):
    """coretest's Rng (xorshift64): the same bytes on both sides"""
    x, m, out = seed, (1 << 64) - 1, bytearray(n)
    for i in range(n):
        x ^= (x << 13) & m
        x ^= x >> 7
        x ^= (x << 17) & m
        out[i] = x & 0xFF
    return bytes(out)


def wait_sshd(proc, log, port, secs=10):
    end = time.time() + secs
    while time.time() < end and proc.poll() is None:
        if f"Server listening on 127.0.0.1 port {port}." in log.read_text(errors="replace"):
            return True
        time.sleep(0.1)
    return False


def check_openssh_sftp(t):
    print("openssh-sftp: OpenSSH's sshd and sftp-server against netfs and cas")
    sshd = shutil.which("sshd") or ("/usr/sbin/sshd" if Path("/usr/sbin/sshd").exists() else None)
    server = next((p for p in ("/usr/lib/openssh/sftp-server", "/usr/libexec/openssh/sftp-server", "/usr/lib/ssh/sftp-server") if Path(p).exists()), None)
    if not sshd or not server or not shutil.which("ssh-keygen"):
        return t.skip("openssh-sftp", "no sshd, sftp-server or ssh-keygen")
    with tempfile.TemporaryDirectory() as d:
        d = Path(d)
        for name in ("host", "user"):
            subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-C", "", "-f", str(d / name)], check=True, stdin=subprocess.DEVNULL)
        (d / "authorized_keys").write_text((d / "user.pub").read_text())
        data = d / "data"
        (data / "interop").mkdir(parents=True)
        port = free_port()
        cfg = d / "sshd_config"
        cfg.write_text("\n".join([f"Port {port}", "ListenAddress 127.0.0.1", f"HostKey {d / 'host'}", f"AuthorizedKeysFile {d / 'authorized_keys'}",
                                 "PasswordAuthentication no", "KbdInteractiveAuthentication no", "PubkeyAuthentication yes", "UsePAM no", "StrictModes no",
                                 f"PidFile {d / 'sshd.pid'}", f"Subsystem sftp {server}", ""]))
        log = d / "sshd.log"
        out = open(log, "w")
        p = subprocess.Popen([sshd, "-D", "-e", "-f", str(cfg)], stdout=out, stderr=out)
        try:
            if not t.check(wait_sshd(p, log, port), "openssh-sftp: sshd up", log.read_text()[-400:]):
                return
            fp = subprocess.run(["ssh-keygen", "-lf", str(d / "host.pub")], capture_output=True, text=True).stdout.split()[1]
            user = os.environ.get("USER") or subprocess.run(["id", "-un"], capture_output=True, text=True).stdout.strip()
            known = d / "known_hosts"
            known.write_text(f"[127.0.0.1]:{port} " + (d / "host.pub").read_text())
            # OpenSSH's sftp writes a file for netfs to read
            (d / "from-openssh.bin").write_bytes(rng_bytes(80, 200_000))
            (d / "batch").write_text(f"put {d / 'from-openssh.bin'} {data / 'interop' / 'from-openssh.bin'}\n")
            r = subprocess.run(["sftp", "-q", "-b", str(d / "batch"), "-i", str(d / "user"), "-P", str(port), "-o", f"UserKnownHostsFile={known}",
                                "-o", "StrictHostKeyChecking=yes", "-o", "IdentityAgent=none", "-F", "none", f"{user}@127.0.0.1"],
                               capture_output=True, text=True, timeout=60)
            t.check(r.returncode == 0, "openssh-sftp: OpenSSH's sftp writes a file", r.stderr[-300:])
            r = subprocess.run([str(CORETEST), "--netfs-against", "sftp", "--host", "127.0.0.1", "--port", str(port), "--user", user,
                                "--key", str(d / "user"), "--fingerprint", fp, "--command", server, "--dir", str(data)],
                               capture_output=True, text=True, timeout=900)
            for line in r.stdout.splitlines():
                if line.startswith(("FAIL", "interop", "SKIP")):
                    print("  " + line)
            t.check(r.returncode == 0, "openssh-sftp: coretest --netfs-against sftp", r.stdout[-400:] + r.stderr[-400:])
            # curl's sftp:// (libssh2) reads the file netfs wrote
            want = rng_bytes(79, 300_000)
            host_sha = fp.split(":", 1)[1]
            r = subprocess.run(["curl", "-sS", "--key", str(d / "user"), "--pubkey", str(d / "user.pub"), "--hostpubsha256", host_sha, "-u", f"{user}:",
                                f"sftp://127.0.0.1:{port}{data / 'interop' / 'from-netfs.bin'}"], capture_output=True, timeout=60)
            t.check(r.returncode == 0 and r.stdout == want, "openssh-sftp: curl sftp:// reads what netfs wrote", r.stderr[-300:])
            t.check((data / "interop" / "from-netfs.bin").read_bytes() == want, "openssh-sftp: ... and it is on the disk as written")
        finally:
            p.terminate()
            p.wait()
            out.close()


def check_minio(t, exe):
    print("minio: MinIO against netfs and cas")
    if not exe:
        return t.skip("minio", "no minio (--minio FILE)")
    with tempfile.TemporaryDirectory() as d:
        (Path(d) / "bkt").mkdir()          # (a folder at the top is a bucket)
        port, console = free_port(), free_port()
        env = dict(os.environ, MINIO_ROOT_USER=ACCESS, MINIO_ROOT_PASSWORD=SECRET, MINIO_BROWSER="off")
        log = open(Path(d) / "minio.log", "w")
        p = subprocess.Popen([exe, "server", "--address", f"127.0.0.1:{port}", "--console-address", f"127.0.0.1:{console}", d],
                             stdout=log, stderr=log, env=env)
        try:
            if t.check(wait_port(p, port, 30), "minio: minio server up", (Path(d) / "minio.log").read_text()[-400:]):
                against(t, "minio", f"http://127.0.0.1:{port}/", "bkt")
        finally:
            p.terminate()
            p.wait()
            log.close()


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--rclone", help="the rclone program (else rclone on the PATH)")
    ap.add_argument("--minio", help="the minio program (else minio on the PATH)")
    ap.add_argument("--only", choices=["curl", "rclone-s3", "rclone-dav", "openssh-sftp", "minio"])
    a = ap.parse_args()
    if not CORETEST.exists():
        sys.exit(f"{CORETEST} is missing: python build_rs.py app coretest --target linux")
    t = Tally()
    if a.only in (None, "curl"):
        check_curl(t)
    if a.only in (None, "rclone-s3"):
        check_rclone(t, find(a.rclone, "rclone"))
    if a.only in (None, "rclone-dav"):
        check_rclone_dav(t, find(a.rclone, "rclone"))
    if a.only in (None, "openssh-sftp"):
        check_openssh_sftp(t)
    if a.only in (None, "minio"):
        check_minio(t, find(a.minio, "minio"))
    skipped = f", skipped: {', '.join(t.skipped)}" if t.skipped else ""
    print(f"netfs_interop: {t.ok} ok, {len(t.bad)} failed{skipped}")
    sys.exit(1 if t.bad else 0)


if __name__ == "__main__":
    main()

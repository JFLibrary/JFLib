"""Expire a real console session while a recovery-key response is in flight.

The loopback proxy revokes the test administrator after the server has generated the key,
before returning that response to the console. A later viewer login must show no old dialog.
"""
import argparse
import http.server
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import threading
import urllib.error
import urllib.request

from http_smoke import Api, free_port
from notify_smoke import _up, wait_for


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--bin", required=True)
    args = ap.parse_args()
    binaries = Path(args.bin).resolve()
    ext = ".exe" if os.name == "nt" else ""
    tmp = Path(tempfile.mkdtemp(prefix="bc-session-"))
    port = free_port()
    log = open(tmp / "server.log", "w+")
    server = subprocess.Popen([str(binaries / ("bc-server" + ext)), "--data", str(tmp / "data"),
                               "--listen", f"127.0.0.1:{port}"], stdout=log, stderr=log)
    api = Api(f"http://127.0.0.1:{port}")
    proxy = None
    revoked = threading.Event()
    requests = []
    try:
        assert wait_for(lambda: _up(api), 15), "server start"
        password = "disposable session test password"
        api.ok("POST", "/api/setup", {"token": (tmp / "data" / "setup.token").read_text().strip(),
                                      "username": "admin", "password": password}, 201)
        api.token = api.ok("POST", "/api/auth/login", {"username": "admin", "password": password})["token"]
        staff = api.ok("POST", "/api/users", {"username": "staff", "password": password, "role": "admin"}, 201)
        api.ok("POST", "/api/users", {"username": "viewer", "password": password, "role": "viewer"}, 201)

        class Proxy(http.server.BaseHTTPRequestHandler):
            def forward(self):
                body = self.rfile.read(int(self.headers.get("Content-Length", "0")))
                headers = {"Content-Type": "application/json"}
                if self.headers.get("Authorization"):
                    headers["Authorization"] = self.headers["Authorization"]
                request = urllib.request.Request(api.url + self.path, data=body if self.command != "GET" else None,
                                                 headers=headers, method=self.command)
                try:
                    response = urllib.request.urlopen(request, timeout=20)
                except urllib.error.HTTPError as error:
                    response = error
                payload = response.read()
                requests.append((self.command, self.path, response.status))
                if self.path == "/api/recovery/kit" and response.status == 201:
                    assert json.loads(payload)["private_key"].startswith("BCRK1-")
                    api.ok("PUT", "/api/users/" + staff["id"], {"role": "admin", "disabled": True})
                    revoked.set()
                self.send_response(response.status)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(payload)))
                self.end_headers()
                self.wfile.write(payload)

            do_GET = do_POST = do_PUT = forward

            def log_message(self, *_):
                pass

        proxy = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Proxy)
        threading.Thread(target=proxy.serve_forever, daemon=True).start()
        script = tmp / "expiry.uis"
        script.write_text(f'''size 1440 900
wait 50
focus #0xE00003
type "staff"
focus #0xE00004
type "{password}"
click "Sign in"
wait 1000
sync 20000
wait 1000
sync 20000
wait 100
click "Settings"
click "Security"
wait 1000
sync 20000
wait 100
click "Generate new recovery kit…"
click "Generate"
wait 1000
sync 20000
wait 35000
sync 20000
expect "Your sign-in has expired. Please sign in again." exists
expect #0xD00902 missing
expect #0xE00004 text ""
focus #0xE00003
key ctrl+a
type "viewer"
focus #0xE00004
type "{password}"
click "Sign in"
wait 1000
sync 20000
wait 1000
sync 20000
wait 100
expect #0x100006 text "viewer"
expect #0xD00902 missing
expect "Only visible now" missing
''', encoding="utf-8")
        result = subprocess.run([str(binaries / ("BackupCraft" + ext)), "--server", f"http://127.0.0.1:{proxy.server_port}",
                                 "--user", "staff", "--lang", "en", "--script", str(script)],
                                capture_output=True, encoding="utf-8", errors="replace", timeout=180)
        assert result.returncode == 0, result.stdout + result.stderr + repr(requests[-25:])
        assert revoked.is_set(), "recovery response was generated and the old session revoked"
        print("session_expiry_smoke: in-flight recovery response, expiry, cleared dialogs, and viewer reauthentication passed")
    finally:
        if proxy:
            proxy.shutdown()
            proxy.server_close()
        server.terminate()
        server.wait(10)
        log.close()
        shutil.rmtree(tmp)


if __name__ == "__main__":
    main()

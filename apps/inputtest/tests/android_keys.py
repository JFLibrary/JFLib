"""Android: a hardware keyboard (android/GalleryKeys.java, lib/plat/android_keys.rs) on a device or emulator.

    python apps/inputtest/tests/android_keys.py [--serial SERIAL] [--apk PATH] [--quiet]

Starts inputtest and plugs in a keyboard of its own: a uinput device (Android's `uinput` command, no
root), so the keys come the whole way a real keyboard's do, with their scan codes, through the
system's layout and repeat.  Positions and texts are read from `uiautomator dump`:
- connecting it does not start the app anew (configChanges: keyboard, navigation);
- keys by their place, down and up one by one, several held at once (WASD); a key held longer repeats;
- F keys, Page Up / Down, Insert, Pause, the arrows, the number block with its own places, Ctrl with
  a digit and with a letter, the modifiers themselves (left and right);
- what the layout prints on the keys (Android 13 and newer);
- text: letters, capitals, digits; the right Alt's characters and dead keys (Alt+E, then E: é; the
  same twice, a space after it, a letter it does not go with), Ctrl types nothing, Backspace held;
- Back stays the system's: it leaves the app.
Removes the keyboard and stops the app at the end; changes nothing else on the device.  The phone must
be unlocked and its keyboard layout for a new keyboard the default one (English US).  Without --apk it
installs build/android/inputtest-<ro.product.cpu.abi>-debug.apk when that exists.  Exit code 0 and a
last line PASS when everything passes.  adb comes from ANDROID_SDK_ROOT / ANDROID_HOME /
%LOCALAPPDATA%\\Android\\Sdk.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import time
import xml.etree.ElementTree as ET
from pathlib import Path

PKG = "org.jflib.inputtest"
ACTIVITY = f"{PKG}/org.jflib.gallery.GalleryActivity"
DUMP = "/data/local/tmp/jfgui_keys_ui.xml"
NAME = "JFLib test keyboard"
ROOT = Path(__file__).resolve().parents[3]

# Linux's evdev codes (linux/input-event-codes.h), what a keyboard's driver reports
KEYS = {"esc": 1, "1": 2, "2": 3, "3": 4, "4": 5, "5": 6, "6": 7, "7": 8, "8": 9, "9": 10, "0": 11, "backspace": 14, "tab": 15,
        "q": 16, "w": 17, "e": 18, "r": 19, "t": 20, "y": 21, "u": 22, "i": 23, "o": 24, "p": 25, "enter": 28, "ctrl": 29,
        "a": 30, "s": 31, "d": 32, "f": 33, "g": 34, "h": 35, "j": 36, "k": 37, "l": 38, "shift": 42, "z": 44, "x": 45, "c": 46,
        "v": 47, "b": 48, "n": 49, "m": 50, "alt": 56, "space": 57, "f1": 59, "f5": 63, "f10": 68, "kp7": 71, "kp-": 74,
        "f12": 88, "kpenter": 96, "rctrl": 97, "altgr": 100, "home": 102, "up": 103, "pageup": 104, "left": 105, "right": 106,
        "end": 107, "down": 108, "pagedown": 109, "insert": 110, "delete": 111, "pause": 119, "back": 158}


def adb_path():
    for root in (os.environ.get("ANDROID_SDK_ROOT"), os.environ.get("ANDROID_HOME"),
                 os.path.join(os.environ.get("LOCALAPPDATA", ""), "Android", "Sdk"),
                 os.path.join(Path.home(), "Android", "Sdk")):
        if root:
            p = Path(root) / "platform-tools" / ("adb.exe" if os.name == "nt" else "adb")
            if p.is_file():
                return str(p)
    return shutil.which("adb") or "adb"


class Device:
    def __init__(self, serial):
        self.adb = [adb_path()] + (["-s", serial] if serial else [])

    def run(self, *args, check=True, timeout=120):
        r = subprocess.run(self.adb + list(args), capture_output=True, timeout=timeout, stdin=subprocess.DEVNULL)
        if check and r.returncode != 0:
            raise RuntimeError(f"adb {' '.join(args)}: {r.stdout!r}{r.stderr!r}")
        return r.stdout.decode("utf-8", "replace")

    def sh(self, *args, timeout=120):
        return self.run("shell", *args, check=False, timeout=timeout)


class Keyboard:
    """a USB keyboard of the kernel's uinput; it is there as long as the command runs"""

    def __init__(self, d):
        self.p = subprocess.Popen(d.adb + ["shell", "uinput", "-"], stdin=subprocess.PIPE, stdout=subprocess.DEVNULL,
                                  stderr=subprocess.DEVNULL)
        # UI_SET_EVBIT 100: EV_KEY 1, UI_SET_KEYBIT 101: every key of a keyboard (Android takes a device
        # for an alphabetic keyboard when it has Q); numbers, which every version of the command takes
        self.send({"id": 1, "command": "register", "name": NAME, "vid": 0x18D1, "pid": 0x4A46, "bus": "usb",
                   "configuration": [{"type": 100, "data": [1]}, {"type": 101, "data": [*range(1, 128), 158]}]})

    def send(self, command):
        self.p.stdin.write(json.dumps(command).encode() + b"\n")
        self.p.stdin.flush()

    def events(self, *keys):
        """keys: "a" down and up, "+a" down, "-a" up, a number: wait that many ms"""
        for k in keys:
            if isinstance(k, int):
                self.send({"id": 1, "command": "delay", "duration": k})
                continue
            moves = [(k[1:], 1 if k[0] == "+" else 0)] if k[0] in "+-" and len(k) > 1 else [(k, 1), (k, 0)]
            for name, value in moves:
                self.send({"id": 1, "command": "inject", "events": [1, KEYS[name], value, 0, 0, 0]})

    def close(self):
        try:
            self.p.stdin.close()
            self.p.wait(10)
        except (OSError, subprocess.TimeoutExpired):
            self.p.kill()


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--serial", help="adb device (default: the only one)")
    ap.add_argument("--apk", help="install this APK first")
    ap.add_argument("--quiet", action="store_true", help="only what failed, and the last line")
    ap.add_argument("--slow", type=float, default=1, help="times longer waits (an emulator without KVM)")
    a = ap.parse_args()
    d = Device(a.serial)
    abi = d.sh("getprop", "ro.product.cpu.abi").strip()
    if not abi:
        print("SKIP android_keys: no device")
        return 0
    sdk = int(d.sh("getprop", "ro.build.version.sdk").strip() or 0)
    print(f"device: {d.sh('getprop', 'ro.product.model').strip()} ({abi}, API {sdk})", flush=True)
    apk = Path(a.apk) if a.apk else ROOT / "build" / "android" / f"inputtest-{abi}-debug.apk"
    if a.apk or apk.is_file():
        print(d.run("install", "-r", str(apk), timeout=600).strip().splitlines()[-1], flush=True)

    failures, checks = [], 0

    def ok(cond, what):
        nonlocal checks
        if not cond or not a.quiet:
            print(f"  {'ok  ' if cond else 'FAIL'} {what}", flush=True)
        if cond:
            checks += 1
        else:
            failures.append(what)
        return cond

    def nodes():
        d.sh("rm", "-f", DUMP)
        d.sh("uiautomator", "dump", DUMP, timeout=120)
        xml = d.run("exec-out", "cat", DUMP, check=False)
        start = xml.find("<?xml")
        if start < 0:
            return []
        try:
            return list(ET.fromstring(xml[start:xml.rfind(">") + 1]).iter("node"))
        except ET.ParseError:
            return []

    def text_of(n):
        return n.get("text") or n.get("content-desc") or ""

    def center(n):
        x1, y1, x2, y2 = map(int, re.findall(r"-?\d+", n.get("bounds", "[0,0][0,0]")))
        return (x1 + x2) // 2, (y1 + y2) // 2

    def find(match, timeout=20.0):
        end = time.time() + timeout * a.slow
        while True:
            all_ = nodes()
            hit = next((n for n in all_ if match(n)), None)
            if hit is not None or time.time() >= end:
                return hit
            time.sleep(0.3)

    def line(prefix, all_=None):
        """the text of the line that starts with this, without it"""
        n = next((n for n in (nodes() if all_ is None else all_) if text_of(n).startswith(prefix)), None)
        return text_of(n)[len(prefix):].strip() if n is not None else ""

    def wait_line(prefix, want, timeout=8.0):
        """waits until the line says this; -> what it says at last"""
        end = time.time() + timeout * a.slow
        while True:
            got = line(prefix)
            if (want(got) if callable(want) else got == want) or time.time() >= end:
                return got
            time.sleep(0.3)

    def tap(match):
        n = find(match)
        if n is None:
            raise RuntimeError("nothing on the screen to tap")
        d.sh("input", "tap", *map(str, center(n)))
        time.sleep(0.3 * a.slow)

    def field(n):
        return text_of(n) == "Feld"

    def button(name):
        return lambda n: text_of(n) == name

    def box(n):
        return n.get("class", "").endswith("EditText")

    def says(prefix, want, what, timeout=8.0):
        got = wait_line(prefix, want, timeout)
        good = want(got) if callable(want) else got == want
        return ok(good, what if good else f"{what}: {prefix}{got}" + ("" if callable(want) else f" (not: {want})"))

    def anew(keys, focus):
        """an empty list and box, the focus where the keys go; then the keys"""
        tap(button("Liste leeren"))
        tap(focus)
        kb.events(*keys)

    kb = None
    try:
        d.sh("input", "keyevent", "KEYCODE_WAKEUP")
        d.sh("wm", "dismiss-keyguard")
        d.sh("am", "force-stop", PKG)
        d.sh("am", "start", "-W", "-n", ACTIVITY, "--es", "jfgui_LANG", "de", timeout=120)
        if not ok(find(field, 60) is not None, "inputtest is up"):
            raise RuntimeError("the app did not start")
        pid = d.sh("pidof", PKG).strip()

        # ------------------------------------------------------------ the keyboard comes
        # a state the app would lose: the box's text
        tap(box)
        d.sh("input", "text", "da")
        kb = Keyboard(d)
        end = time.time() + 30 * a.slow
        while NAME not in d.sh("dumpsys", "input") and time.time() < end:
            time.sleep(0.5)
        if not ok(NAME in d.sh("dumpsys", "input"), "the keyboard is there"):
            raise RuntimeError("no uinput keyboard")
        time.sleep(1.5 * a.slow)
        n = find(box)
        created = d.sh("logcat", "-d", "-s", "ActivityTaskManager").count("Config changes")
        ok(n is not None and text_of(n) == "da" and d.sh("pidof", PKG).strip() == pid,
           f"connecting it leaves the app as it is ({text_of(n) if n is not None else 'no box'!r}, {created})")

        # ------------------------------------------------------------ places, down and up
        anew(["+w", "+a", "+d"], field)
        says("WASD gehalten:", "WAD", "three keys held at once")
        kb.events("-a")
        says("WASD gehalten:", "WD", "one let go")
        kb.events("-w", "-d")
        says("WASD gehalten:", "–", "all let go")
        # (they were held long enough to repeat)
        keys = line("Tasten:").split()
        ok(keys[-3:] == ["-KeyA", "-KeyW", "-KeyD"], f"each key goes up by itself: {keys}")
        anew(["+w", 1500, "-w"], field)
        got = wait_line("Tasten:", lambda s: s.endswith("-KeyW"))
        ok(got.count("+KeyW") > 3 and got.count("-KeyW") == 1, f"a held key repeats and goes up once: {got}")
        anew(["+w"], field)
        says("Letzte Taste:", lambda s: s.endswith("gehalten"), "and says that it is held")
        kb.events("-w")

        # ------------------------------------------------------------ the keys that were missing
        for name, code, vk in (("f1", "F1", 0x70), ("f5", "F5", 0x74), ("f10", "F10", 0x79), ("f12", "F12", 0x7B),
                               ("pageup", "PageUp", 0x21), ("pagedown", "PageDown", 0x22), ("insert", "Insert", 0x2D),
                               ("pause", "Pause", 0x13), ("home", "Home", 0x24), ("end", "End", 0x23), ("up", "ArrowUp", 0x26),
                               ("delete", "Delete", 0x2E), ("kp-", "NumpadSubtract", 0x6D), ("kpenter", "NumpadEnter", 0x0D),
                               ("esc", "Escape", 0x1B), ("shift", "ShiftLeft", 0x10), ("rctrl", "ControlRight", 0x11)):
            anew([name], field)
            ok(wait_line("Tasten:", f"+{code} -{code}") == f"+{code} -{code}"
               and line("Letzte Taste:").startswith(f"{code} · VK 0x{vk:02X} · ") and f"Scancode {KEYS[name]} " in line("Letzte Taste:"),
               f"{code}: {line('Tasten:')} · {line('Letzte Taste:')}")
        anew(["+ctrl", "7", "-ctrl"], field)
        says("Tasten:", "+ControlLeft +Digit7 -Digit7 -ControlLeft", "Ctrl with a digit")
        anew(["+ctrl", "z"], field)
        says("Letzte Taste:", lambda s: s.startswith("KeyZ · VK 0x5A · ") and "Zeichen z " in s, "Ctrl with a letter: its character")
        kb.events("-ctrl")
        if sdk >= 33:
            says("Beschriftung der Lagen:", "W=W A=A S=S D=D", "what the layout prints on the keys")

        # ------------------------------------------------------------ text
        def types(keys, want, what):
            anew(keys, box)
            end = time.time() + 8 * a.slow
            while True:
                n = next((n for n in nodes() if box(n)), None)
                # (an empty box shows its placeholder)
                got = text_of(n) if n is not None else None
                if got == want or (want == "" and got is not None and got.startswith("Text:")) or time.time() >= end:
                    break
                time.sleep(0.3)
            ok(got == want or (want == "" and (got or "").startswith("Text:")), f"{what}: {got!r}" + ("" if got == want else f" (not {want!r})"))

        types(["a", "+shift", "b", "-shift", "7", "space", "y"], "aB7 y", "letters, a capital, a digit")
        types(["a", "+ctrl", "7", "-ctrl", "+alt", "7", "-alt", "b"], "ab", "Ctrl and the left Alt type nothing")
        types(["a", "b", "c", "+backspace", 1500, "-backspace", "d"], "d", "Backspace held empties the box")
        types(["a", "b", "left", "c", "home", "d", "delete", "end", "e"], "dcbe", "the caret's keys")
        types(["+altgr", "c", "-altgr"], "ç", "the right Alt's characters")
        types(["+altgr", "e", "-altgr", "e", "+altgr", "u", "-altgr", "+shift", "o", "-shift"], "éÖ", "dead keys, a capital after one")
        types(["+altgr", "e", "e", "-altgr", "+altgr", "i", "-altgr", "space", "+altgr", "n", "-altgr", "x"], "´^~x", "a dead key twice, with a space, with another letter")
        types(["+altgr", "e", "-altgr", "left", "e"], "e", "a key without a character drops it")

        # ------------------------------------------------------------ the system's keys
        kb.events("back")
        end = time.time() + 10 * a.slow
        while PKG in d.sh("dumpsys", "activity", "activities").split("topResumedActivity", 1)[-1][:200] and time.time() < end:
            time.sleep(0.5)
        ok(PKG not in d.sh("dumpsys", "activity", "activities").split("topResumedActivity", 1)[-1][:200], "Back leaves the app")
    except RuntimeError as e:
        failures.append(str(e))
        print(f"  FAIL {e}", flush=True)
    finally:
        if kb is not None:
            kb.close()
        d.sh("am", "force-stop", PKG)
        d.sh("rm", "-f", DUMP)
    if failures:
        print(f"FAIL android_keys: {checks} passed, {len(failures)} failed: " + "; ".join(failures))
        return 1
    print(f"PASS android_keys: {checks} checks")
    return 0


if __name__ == "__main__":
    sys.exit(main())

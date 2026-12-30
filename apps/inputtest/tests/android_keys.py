"""Android: a hardware keyboard (android/GalleryKeys.java, lib/plat/android_keys.rs) on a device or emulator.

    python apps/inputtest/tests/android_keys.py [--serial SERIAL] [--apk PATH] [--layout de] [--quiet]

Starts inputtest and plugs in a keyboard of its own: a uinput device (Android's `uinput` command, no
root), so the keys come the whole way a real keyboard's do, with their scan codes, through the
system's layout and repeat.  Positions and texts are read from `uiautomator dump`:
- connecting it does not start the app anew (configChanges: keyboard, navigation; an emulator with a
  keyboard of its own shows nothing there);
- keys by their place, down and up one by one, several held at once (WASD); a key held longer repeats;
- F keys, Page Up / Down, Insert, Pause, the arrows, the number block with its own places, Ctrl with
  a digit and with a letter, the modifiers themselves (left and right);
- what the layout prints on the keys (Android 13 and newer);
- text: letters, capitals, digits, the caret's keys, Backspace held; Ctrl and Alt type nothing;
- Back stays the system's: it leaves the app.
--layout de: the keys of a German keyboard instead: Z and Y, ä ö ü ß, AltGr, ^ and ´ as dead keys (held,
twice, before a space or a letter they do not go with).
Android (14 and newer) gives a new keyboard the layout of the on-screen keyboard's language: on an
emulator the test sets that to German and back, a phone must have it.
Removes the keyboard and stops the app at the end; changes nothing else on the device.  The phone must
be unlocked, its on-screen keyboard in English for the run without --layout.  Without --apk it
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
KEYS = {"esc": 1, "1": 2, "2": 3, "3": 4, "4": 5, "5": 6, "6": 7, "7": 8, "8": 9, "9": 10, "0": 11, "minus": 12, "equal": 13, "backspace": 14, "tab": 15,
        "q": 16, "w": 17, "e": 18, "r": 19, "t": 20, "y": 21, "u": 22, "i": 23, "o": 24, "p": 25, "[": 26, "enter": 28, "ctrl": 29,
        "a": 30, "s": 31, "d": 32, "f": 33, "g": 34, "h": 35, "j": 36, "k": 37, "l": 38, ";": 39, "'": 40, "`": 41, "shift": 42, "z": 44, "capslock": 58, "x": 45, "c": 46,
        "v": 47, "b": 48, "n": 49, "m": 50, "alt": 56, "space": 57, "f1": 59, "f5": 63, "f10": 68, "kp7": 71, "kp-": 74,
        "<>": 86, "f12": 88, "kpenter": 96, "rctrl": 97, "altgr": 100, "home": 102, "up": 103, "pageup": 104, "left": 105, "right": 106,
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
            if isinstance(k, int): # (here: the command's own `delay` does not hold the next one back)
                time.sleep(k / 1000)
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


AOSP_IME = "com.android.inputmethod.latin/.LatinIME"


def ime_german(d, old):
    """the on-screen keyboard of an emulator (AOSP's) in German: Android gives a hardware keyboard the
    layout of its language; nothing with another one; old: gets the settings as they were, first"""
    if d.sh("settings", "get", "secure", "default_input_method").strip() != AOSP_IME:
        return
    m = re.search(r"mSubtypeId=(-?\d+) mSubtypeLocale=de ", d.sh("dumpsys", "input_method"))
    if m is None:
        return
    for key in ("enabled_input_methods", "selected_input_method_subtype"):
        old[key] = d.sh("settings", "get", "secure", key).strip()
    put(d, "enabled_input_methods", f"{AOSP_IME};{m.group(1)}")
    put(d, "selected_input_method_subtype", m.group(1))


def put(d, key, value):
    d.sh(f"settings put secure {key} '{value}'" if value not in ("", "null") else f"settings delete secure {key}")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--serial", help="adb device (default: the only one)")
    ap.add_argument("--apk", help="install this APK first")
    ap.add_argument("--quiet", action="store_true", help="only what failed, and the last line")
    ap.add_argument("--layout", choices=("us", "de"), default="us", help="the layout a new keyboard gets on this device")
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

    # what the app shows, by one look at the screen: its lines by their beginning, the box's text, and
    # where to tap
    LINES = ("Tasten:", "Letzte Taste:", "WASD gehalten:", "Beschriftung der Lagen:")
    places = {}

    def look():
        seen = {}
        for n in nodes():
            s = text_of(n)
            for p in LINES:
                if s.startswith(p):
                    seen[p] = s[len(p):].strip()
            if n.get("class", "").endswith("EditText"):
                seen["Text"] = "" if s.startswith("Text:") else s # (empty: its placeholder)
                places["Text"] = center(n)
            elif s in ("Feld", "Liste leeren"):
                places[s] = center(n)
        return seen

    def wait(want, timeout=8.0):
        """looks until want says yes; -> what it saw at last"""
        end = time.time() + timeout * a.slow
        while True:
            seen = look()
            if want(seen) or time.time() >= end:
                return seen
            time.sleep(0.2)

    def says(line, want, what, timeout=8.0):
        """the line (or the box, "Text") says this"""
        right = want if callable(want) else lambda s: s == want
        got = wait(lambda seen: line in seen and right(seen[line]), timeout).get(line, "(not on the screen)")
        good = right(got)
        return ok(good, f"{what}: {got}" + ("" if good or callable(want) else f" (not: {want})"))

    def tap(name):
        d.sh("input", "tap", *map(str, places[name]))
        time.sleep(0.4 * a.slow)

    def relaunches():
        """how often the system made this app's activity anew (its log of events)"""
        return sum("relaunch" in s and PKG in s for s in d.sh("logcat", "-b", "events", "-d").splitlines())

    def anew(keys, focus):
        """an empty list and box, the focus where the keys go; then the keys"""
        tap("Liste leeren")
        tap(focus)
        kb.events(*keys)

    def types(keys, want, what):
        anew(keys, "Text")
        # (nothing at all: the tap came to no focus, on a machine so slow that it was a long press)
        if a.slow > 1 and wait(lambda seen: seen.get("Text") == want).get("Text") == "":
            anew(keys, "Text")
        says("Text", want, what)

    kb = None
    ime = {}
    try:
        if a.layout == "de":
            ime_german(d, ime)
        d.sh("input", "keyevent", "KEYCODE_WAKEUP")
        d.sh("wm", "dismiss-keyguard")
        d.sh("am", "force-stop", PKG)
        d.sh("am", "start", "-W", "-n", ACTIVITY, "--es", "jfgui_LANG", "de", timeout=120)
        wait(lambda seen: len(places) == 3, 60)
        if not ok(len(places) == 3, "inputtest is up"):
            raise RuntimeError("the app did not start")
        time.sleep(2 * a.slow)
        look() # (the system's bars moved it)
        pid = d.sh("pidof", PKG).strip()

        # ------------------------------------------------------------ the keyboard comes
        # the box's text, before and after (a slow emulator's first tap may count as a long press: again)
        for tries in range(1, 4):
            tap("Text")
            d.sh("input", "text", "da")
            if wait(lambda seen: seen.get("Text") == "da", 3).get("Text") == "da":
                break
        ok(tries == 1 or a.slow > 1, f"a tap and text without a scan code: tap {tries}")
        before = relaunches()
        kb = Keyboard(d)
        end = time.time() + 30 * a.slow
        while NAME not in d.sh("dumpsys", "input") and time.time() < end:
            time.sleep(0.5)
        if not ok(NAME in d.sh("dumpsys", "input"), "the keyboard is there"):
            raise RuntimeError("no uinput keyboard")
        time.sleep(1.5 * a.slow)
        got = wait(lambda seen: seen.get("Text") == "da").get("Text")
        anew_ = relaunches() - before
        ok(got == "da" and d.sh("pidof", PKG).strip() == pid and anew_ == 0,
           f"connecting it leaves the app as it is ({got!r}, the activity made anew {anew_} times)")

        # ------------------------------------------------------------ places, down and up
        anew(["+w", "+a", "+d"], "Feld")
        says("WASD gehalten:", "WAD", "three keys held at once")
        kb.events("-a")
        says("WASD gehalten:", "WD", "one let go")
        kb.events("-w", "-d")
        says("WASD gehalten:", "–", "all let go")
        says("Tasten:", lambda s: s.split()[-3:] == ["-KeyA", "-KeyW", "-KeyD"], "each key goes up by itself")
        anew(["+w", 1500, "-w"], "Feld")
        says("Tasten:", lambda s: s.endswith("-KeyW") and s.count("+KeyW") > 3 and s.count("-KeyW") == 1, "a held key repeats and goes up once")
        anew(["+w"], "Feld")
        says("Letzte Taste:", lambda s: s.endswith("gehalten"), "and says that it is held")
        kb.events("-w")

        if a.layout == "us":
            # ------------------------------------------------------------ the keys that were missing
            for name, code, vk in (("f1", "F1", 0x70), ("f5", "F5", 0x74), ("f10", "F10", 0x79), ("f12", "F12", 0x7B),
                                   ("pageup", "PageUp", 0x21), ("pagedown", "PageDown", 0x22), ("insert", "Insert", 0x2D),
                                   ("pause", "Pause", 0x13), ("home", "Home", 0x24), ("end", "End", 0x23), ("up", "ArrowUp", 0x26),
                                   ("delete", "Delete", 0x2E), ("kp-", "NumpadSubtract", 0x6D), ("kpenter", "NumpadEnter", 0x0D),
                                   ("esc", "Escape", 0x1B), ("shift", "ShiftLeft", 0x10), ("rctrl", "ControlRight", 0x11)):
                anew([name], "Feld")
                right = lambda seen: (seen.get("Tasten:") == f"+{code} -{code}" and f"Scancode {KEYS[name]} " in seen.get("Letzte Taste:", "")
                                      and seen["Letzte Taste:"].startswith(f"{code} · VK 0x{vk:02X} · "))
                seen = wait(right)
                ok(right(seen), f"{code}: {seen.get('Tasten:')} · {seen.get('Letzte Taste:')}")
            anew(["+ctrl", "7", "-ctrl"], "Feld")
            says("Tasten:", "+ControlLeft +Digit7 -Digit7 -ControlLeft", "Ctrl with a digit")
            anew(["+ctrl", "z"], "Feld")
            says("Letzte Taste:", lambda s: s.startswith("KeyZ · VK 0x5A · ") and "Zeichen z " in s, "Ctrl with a letter: its character")
            kb.events("-ctrl")
            if sdk >= 33:
                says("Beschriftung der Lagen:", "W=W A=A S=S D=D", "what the layout prints on the keys")

            # ------------------------------------------------------------ text
            types(["a", "+shift", "b", "-shift", "7", "space", "y"], "aB7 y", "letters, a capital, a digit")
            types(["a", "+ctrl", "7", "-ctrl", "+alt", "7", "-alt", "b"], "ab", "Ctrl and the left Alt type nothing")
            types(["a", "b", "c", "+backspace", 1500, "-backspace", "d"], "d", "Backspace held empties the box")
            types(["a", "b", "left", "c", "home", "d", "delete", "end", "e"], "dcbe", "the caret's keys")
            types(["a", "+altgr", "c", "-altgr", "b"], "ab", "the right Alt is Alt: this layout has no characters on it")
        else:
            # ------------------------------------------------------------ a German keyboard
            # (scan code of the key, its place, its virtual key, its character, what is printed on it)
            for name, code, vk, ch, printed in (("y", "KeyY", 0x5A, "z", "Z"), ("z", "KeyZ", 0x59, "y", "Y"),
                                                ("minus", "Minus", 0xBD, "ß", "ß"), ("[", "BracketLeft", 0xDB, "ü", "Ü"),
                                                ("equal", "Equal", 0xBB, "´ (tot)", "´"), ("`", "Backquote", 0xC0, "^ (tot)", "^"),
                                                ("<>", "IntlBackslash", 0xE2, "<", None)):
                anew([name], "Feld")
                says("Letzte Taste:", lambda s: s.startswith(f"{code} · VK 0x{vk:02X} · ") and f"Zeichen {ch} " in s
                     and (sdk < 33 or printed is None or f"Beschriftung {printed}" in s), f"the key {ch}")
            anew(["+ctrl", "y"], "Feld")
            says("Letzte Taste:", lambda s: s.startswith("KeyY · VK 0x5A · ") and "Zeichen z " in s, "Ctrl+Z is the key marked Z")
            kb.events("-ctrl")
            types([";", "'", "[", "minus", "+shift", ";", "'", "[", "-shift", "y", "z"], "öäüßÖÄÜzy", "umlauts, z and y")
            types(["+altgr", "q", "e", "7", "0", "<>", "-altgr"], "@€{}|", "AltGr")
            types(["`", "a", "equal", "e", "+shift", "equal", "a", "-shift"], "âéÀ", "dead keys")
            types(["`", "space", "equal", "equal", "`", "x"], "^´^x", "a dead key with a space, twice, with another letter")
            types(["+`", 1500, "-`", "o"], "ô", "a held dead key waits, too")
            types(["`", "left", "e"], "e", "a key without a character drops it")
            types(["`", "capslock", "a", "capslock", "`", "a"], "Ââ", "Caps Lock after a dead key keeps it")
            types(["+altgr", "f", "-altgr", "+ctrl", "p", "-ctrl", "s"], "s", "AltGr without a character types nothing")

        # ------------------------------------------------------------ the system's keys
        def here():
            return PKG in d.sh("dumpsys", "activity", "activities").split("topResumedActivity", 1)[-1][:200]

        tap("Feld") # (no on-screen keyboard, which Back would close first)
        ok(here(), "the app is in front")
        kb.events("back")
        end = time.time() + 10 * a.slow
        while here() and time.time() < end:
            time.sleep(0.5)
        ok(not here(), "Back leaves the app")
    except RuntimeError as e:
        failures.append(str(e))
        print(f"  FAIL {e}", flush=True)
    finally:
        if kb is not None:
            kb.close()
        d.sh("am", "force-stop", PKG)
        d.sh("rm", "-f", DUMP)
        for key, value in ime.items():
            put(d, key, value)
    if failures:
        print(f"FAIL android_keys: {checks} passed, {len(failures)} failed: " + "; ".join(failures))
        return 1
    print(f"PASS android_keys: {checks} checks")
    return 0


if __name__ == "__main__":
    sys.exit(main())

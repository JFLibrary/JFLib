"""Android: the keys of a hardware keyboard (docs/ANDROID.md, AND2; android/GalleryKeys.java, lib/plat/android_keys.rs).

    python apps/inputtest/tests/android_keys.py [--serial SERIAL] [--apk PATH] [--only GROUP,...]

Starts inputtest (a debug build: jfgui_SELFTEST=keys writes what its field got to data://keys-state.txt)
and plugs a keyboard into the device: Android's own `uinput` tool makes a USB keyboard of the kernel, so
every key goes the way of a real one (evdev, the key layout, the character map, the dispatcher).
- us: every key of a 104-key keyboard down and up: its place, virtual key, character and side, as Linux and
  the browser give them (the list below), the number block with and without Num Lock;
- mods: Ctrl with letters, digits and signs, Shift, Alt, Caps Lock: the bits, the character stays, no text;
- held: a held key goes down once, repeats, comes up once; two at a time; what is held when the app goes to
  the background is not held afterwards;
- text: writing, Shift, Backspace, Home, Shift+End, Ctrl+A, a held letter in a text field, `input text` between
  (a key while the on-screen keyboard composes a word: the gallery's GalleryOwnImeInstrumentation);
- german: the German layout (Android 14+, by the language of the AOSP keyboard; skipped with another one):
  Z and Y, ä ö ü ß, AltGr (@ € { }), dead keys (´ e, ^ a, ´ and space, ´ twice, ´ x), the keys' labels;
- replug: the keyboard goes and comes while the app runs: the same process, the text is still there.
Everything it changes is put back at the end.  Exit code 0 when everything passes.
"""
import argparse
import json
import re
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "apps" / "androidGallery" / "tests"))
from android_sensors import Device  # noqa: E402

PKG = "org.jflib.inputtest"
STATE = "files/fs/data/inputtest/keys-state.txt"
LATIN = "com.android.inputmethod.latin/.LatinIME"
SHIFT, CTRL, ALT, SUPER, ALTGR, CAPS, NUM = 1, 2, 4, 8, 16, 32, 64
LEFT, RIGHT, PAD = 1, 2, 3
# evdev code, the browser's name of the place, the virtual key, the US character
KEYS = [(1, "Escape", 0x1B, ""), (14, "Backspace", 0x08, ""), (15, "Tab", 0x09, ""), (28, "Enter", 0x0D, ""), (57, "Space", 0x20, " ")]
KEYS += [(2 + i, f"Digit{c}", ord(c), c) for i, c in enumerate("1234567890")]
KEYS += [(first + i, f"Key{c}", ord(c), c.lower()) for first, row in ((16, "QWERTYUIOP"), (30, "ASDFGHJKL"), (44, "ZXCVBNM")) for i, c in enumerate(row)]
KEYS += [(12, "Minus", 0xBD, "-"), (13, "Equal", 0xBB, "="), (26, "BracketLeft", 0xDB, "["), (27, "BracketRight", 0xDD, "]"),
         (39, "Semicolon", 0xBA, ";"), (40, "Quote", 0xDE, "'"), (41, "Backquote", 0xC0, "`"), (43, "Backslash", 0xDC, "\\"),
         (51, "Comma", 0xBC, ","), (52, "Period", 0xBE, "."), (53, "Slash", 0xBF, "/"), (86, "IntlBackslash", 0xE2, "\\")]
KEYS += [(59 + i, f"F{i + 1}", 0x70 + i, "") for i in range(10)] + [(87, "F11", 0x7A, ""), (88, "F12", 0x7B, "")]
KEYS += [(70, "ScrollLock", 0x91, ""), (119, "Pause", 0x13, ""), (110, "Insert", 0x2D, ""), (102, "Home", 0x24, ""), (104, "PageUp", 0x21, ""),
         (111, "Delete", 0x2E, ""), (107, "End", 0x23, ""), (109, "PageDown", 0x22, ""), (106, "ArrowRight", 0x27, ""),
         (105, "ArrowLeft", 0x25, ""), (108, "ArrowDown", 0x28, ""), (103, "ArrowUp", 0x26, ""), (127, "ContextMenu", 0x5D, "")]
SIDES = [(42, "ShiftLeft", 0x10, LEFT, SHIFT), (54, "ShiftRight", 0x10, RIGHT, SHIFT), (29, "ControlLeft", 0x11, LEFT, CTRL),
         (97, "ControlRight", 0x11, RIGHT, CTRL), (56, "AltLeft", 0x12, LEFT, ALT)]
# the number block: evdev, name, with Num Lock (virtual key, character), without
BLOCK = [(71, "Numpad7", 0x67, "7", 0x24), (72, "Numpad8", 0x68, "8", 0x26), (73, "Numpad9", 0x69, "9", 0x21), (75, "Numpad4", 0x64, "4", 0x25),
         (76, "Numpad5", 0x65, "5", 0x0C), (77, "Numpad6", 0x66, "6", 0x27), (79, "Numpad1", 0x61, "1", 0x23), (80, "Numpad2", 0x62, "2", 0x28),
         (81, "Numpad3", 0x63, "3", 0x22), (82, "Numpad0", 0x60, "0", 0x2D), (83, "NumpadDecimal", 0x6E, ".", 0x2E)]
SIGNS = [(98, "NumpadDivide", 0x6F, "/"), (55, "NumpadMultiply", 0x6A, "*"), (74, "NumpadSubtract", 0x6D, "-"), (78, "NumpadAdd", 0x6B, "+"),
         (96, "NumpadEnter", 0x0D, "")]


class Uinput:
    """an input device the kernel makes for us (`uinput`), plugged in while this object is open"""
    def __init__(self, d, name, configuration, **more):
        self.d = d
        self.p = subprocess.Popen(d.adb + ["shell", "uinput", "-"], stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.send(**dict(dict(command="register", name=name, vid=0x1209, pid=0x4A46, bus="usb", configuration=[dict(type=t, data=v) for t, v in configuration]), **more))
        end = time.time() + 15
        while name not in d.sh("dumpsys", "input") and time.time() < end:
            time.sleep(0.3)
        time.sleep(1.0)     # (the app hears of it, a keyboard's layout is chosen)

    def send(self, **o):
        self.p.stdin.write((json.dumps(dict(id=1, **o)) + "\n").encode())
        self.p.stdin.flush()

    def close(self):
        try:
            self.p.stdin.close()
            self.p.wait(10)
        except (OSError, subprocess.TimeoutExpired):
            self.p.kill()


class Keyboard(Uinput):
    """a USB keyboard"""
    def __init__(self, d):
        # (EVBIT 100: EV_KEY; KEYBIT 101: the keys without power, volume and media)
        super().__init__(d, "jfgui test keyboard", [(100, [1]), (101, [k for k in range(1, 195) if k not in (113, 114, 115, 116)])])

    def events(self, *keys):
        """(evdev code, 1 down / 0 up) one after the other, a few at a time: the kernel keeps 64 entries (32 of
        these with their SYN) for a reader and drops all of them when more come before it reads"""
        for i in range(0, len(keys), 12):
            if i:
                time.sleep(0.05)
            self.send(command="inject", events=[x for k, v in keys[i:i + 12] for x in (1, k, v, 0, 0, 0)])

    def tap(self, *codes, held=()):
        """the keys one after the other, with `held` down around them"""
        self.events(*[(h, 1) for h in held], *[e for c in codes for e in ((c, 1), (c, 0))], *[(h, 0) for h in reversed(held)])


class Test:
    def __init__(self, d):
        self.d = d
        self.sdk = int(d.prop("ro.build.version.sdk") or "0")
        self.checks, self.failures, self.skips = 0, [], []

    def ok(self, cond, what):
        print(f"  {'ok  ' if cond else 'FAIL'} {what}", flush=True)
        if cond:
            self.checks += 1
        else:
            self.failures.append(what)
        return cond

    def skip(self, what):
        print(f"  skip {what}", flush=True)
        self.skips.append(what)

    # ------------------------------------------------------------ the app as seen from outside
    def state(self):
        text = self.d.run("shell", "run-as", PKG, "cat", STATE, check=False).replace("\r\n", "\n")
        s, keys = {}, []
        for line in text.split("\n"):
            k, _, v = line.partition("=")
            if k == "key":
                name, *rest = v.split(" ")
                e = dict(x.split("=") for x in rest)
                keys.append(dict(down=name[0] == "+", name=name[1:], vk=int(e["vk"], 16), sc=int(e["sc"]), ch=chr(int(e["ch"], 16)) if e["ch"] != "0" else "",
                                 dead=e["dead"] == "1", rep=e["rep"] == "1", loc=int(e["loc"]), mods=int(e["mods"])))
            elif k:
                s[k] = v
        return s, keys

    def until(self, pred, timeout=6.0):
        """the state once `pred` holds of it, else the last one"""
        end = time.time() + timeout
        while True:
            s = self.state()
            if pred(*s) or time.time() > end:
                return s
            time.sleep(0.2)

    def label(self, text):
        """the middle of the widget with this label, "Text": the text field (the accessibility tree)"""
        dump = "/data/local/tmp/jfgui_keys_ui.xml"
        for _ in range(4):
            self.d.sh("uiautomator", "dump", dump)
            xml = self.d.sh("cat", dump)
            for node in re.findall(r"<node [^>]*>", xml):
                if f'text="{text}"' in node or f'content-desc="{text}"' in node or (text == "Text" and "EditText" in node):
                    x0, y0, x1, y1 = map(int, re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', node).groups())
                    return (x0 + x1) // 2, (y0 + y1) // 2
            time.sleep(0.5)
        raise RuntimeError(f"no widget {text!r}")

    def start(self):
        self.d.sh("am", "force-stop", PKG)
        self.d.sh("run-as", PKG, "rm", "-f", STATE)
        self.d.sh("am", "start", "-W", "-n", f"{PKG}/org.jflib.gallery.GalleryActivity", "--es", "jfgui_SELFTEST", "keys")
        self.until(lambda s, k: "text" in s, 15)
        self.places = {n: self.label(n) for n in ("Feld", "Liste leeren", "Text")}

    def tap(self, name):
        self.d.sh("input", "tap", *map(str, self.places[name]))
        time.sleep(0.4)

    def field(self):
        """an empty list, the field has the keyboard"""
        self.tap("Liste leeren")
        self.tap("Feld")
        self.until(lambda s, k: s.get("focus") == "1" and not k)

    def box(self):
        """an empty text field that has the keyboard"""
        self.tap("Liste leeren")
        self.tap("Text")
        self.until(lambda s, k: s.get("focus") == "0" and s.get("text") == "")

    def wrote(self, want, what):
        s, _ = self.until(lambda s, k: s.get("text") == want, 4)
        self.ok(s.get("text") == want, f"{what}: {s.get('text')!r}" + ("" if s.get("text") == want else f", not {want!r}"))

    # ------------------------------------------------------------ what is checked
    def pressed(self, kb, keys, what):
        """each key (evdev, name, vk, character, side) down and up -> the events are exactly these"""
        bad = []
        for i in range(0, len(keys), 24):
            part = keys[i:i + 24]
            self.field()
            kb.tap(*[k[0] for k in part])
            _, got = self.until(lambda s, k: len(k) >= 2 * len(part), 5)
            for n, (sc, name, vk, ch, loc) in enumerate(part):
                for down in (True, False):
                    j = 2 * n + (not down)
                    e = got[j] if j < len(got) else None
                    if e is None or (e["down"], e["name"], e["vk"], e["sc"], e["ch"], e["loc"], e["rep"], e["dead"]) != (down, name, vk, sc, ch, loc, False, False):
                        bad.append((name, "down" if down else "up", e))
            if len(got) > 2 * len(part):
                bad.append(("too many", got[2 * len(part):]))
        self.ok(not bad, f"{what}: {len(keys)} keys down and up" + (f" {bad[:4]}" if bad else ""))

    def us(self, kb):
        self.pressed(kb, [(*k, 0) for k in KEYS], "the main block, F1 to F12, the arrows")
        self.pressed(kb, [(*k, PAD) for k in SIGNS], "the number block's signs and Enter")
        on = self.num_lock(kb)
        for _ in range(2):
            if on:
                self.pressed(kb, [(sc, n, vk, ch, PAD) for sc, n, vk, ch, _ in BLOCK], "the number block with Num Lock")
            else:
                self.pressed(kb, [(sc, n, off, "", PAD) for sc, n, _, _, off in BLOCK], "the number block without Num Lock")
            kb.tap(69)
            on = not on
        bad = []
        for sc, name, vk, loc, bit in SIDES:
            self.field()
            kb.tap(sc)
            _, k = self.until(lambda s, k: len(k) >= 2, 3)
            if [(e["down"], e["name"], e["vk"], e["loc"], e["mods"] & (SHIFT | CTRL | ALT)) for e in k] != [(True, name, vk, loc, bit), (False, name, vk, loc, 0)]:
                bad.append((name, k))
        self.ok(not bad, f"Shift, Ctrl and Alt: their side, their own bit from the press to the release {bad or ''}")

    def num_lock(self, kb):
        self.field()
        kb.tap(57)
        _, k = self.until(lambda s, k: len(k) >= 2, 3)
        return bool(k and k[0]["mods"] & NUM)

    def mods(self, kb):
        def one(sc, held):
            self.field()
            kb.tap(sc, held=held)
            _, k = self.until(lambda s, k: len(k) >= 2 + 2 * len(held), 3)
            return next(((e["vk"], e["ch"], e["mods"] & 63) for e in k if e["down"] and e["sc"] == sc), None)
        for sc, held, want, what in ((3, [29], (0x32, "2", CTRL), "Ctrl+2"), (44, [29], (0x5A, "z", CTRL), "Ctrl+Z"), (13, [29], (0xBB, "=", CTRL), "Ctrl+="),
                                     (44, [29, 42], (0x5A, "Z", CTRL | SHIFT), "Ctrl+Shift+Z"), (3, [54], (0x32, "@", SHIFT), "Shift+2"),
                                     (62, [56], (0x73, "", ALT), "Alt+F4"), (33, [56], (0x46, "f", ALT), "Alt+F"), (104, [97], (0x21, "", CTRL), "Ctrl+Page Up")):
            got = one(sc, held)
            self.ok(got == want, f"{what}: virtual key, character, modifiers {got}" + ("" if got == want else f", not {want}"))
        kb.tap(58)
        got = one(30, [])
        kb.tap(58)
        self.ok(got == (0x41, "A", CAPS), f"Caps Lock, A: {got}")
        self.box()
        kb.tap(2, 30, held=[29])    # Ctrl+1, Ctrl+A
        kb.tap(48, held=[56])       # Alt+B
        kb.tap(45)
        self.wrote("x", "Ctrl and Alt write nothing, x does")

    def held(self, kb):
        self.field()
        kb.events((17, 1))
        s, k = self.until(lambda s, k: sum(e["rep"] for e in k) >= 3)
        self.ok(s.get("held") == "W" and [e["rep"] for e in k[:2]] == [False, True] and all(e["down"] and e["name"] == "KeyW" for e in k),
                f"W held: one press, then repeats ({sum(e['rep'] for e in k)}), held {s.get('held')!r}")
        kb.events((30, 1))
        s, _ = self.until(lambda s, k: s.get("held") == "WA")
        self.ok(s.get("held") == "WA", f"A beside it: held {s.get('held')!r}")
        kb.events((17, 0))
        s, _ = self.until(lambda s, k: s.get("held") == "A")
        self.ok(s.get("held") == "A", f"W up: held {s.get('held')!r}")
        kb.events((30, 0))
        s, k = self.until(lambda s, k: s.get("held") == "")
        self.ok(s.get("held") == "" and [e["name"] for e in k if not e["down"]] == ["KeyW", "KeyA"], "A up: nothing held, one release each")
        # held while the app leaves the screen: the system lets the key go for the app
        self.field()
        kb.events((17, 1))
        self.until(lambda s, k: s.get("held") == "W")
        self.d.sh("input", "keyevent", "KEYCODE_HOME")
        time.sleep(1.5)
        kb.events((17, 0))
        self.d.sh("am", "start", "-W", "-n", f"{PKG}/org.jflib.gallery.GalleryActivity")
        s, _ = self.until(lambda s, k: s.get("held") == "", 4)
        self.ok(s.get("held") == "", f"held into the background: not held afterwards ({s.get('held')!r})")

    def text(self, kb):
        self.box()
        kb.tap(35, held=[42])
        kb.tap(18, 38, 38, 24, 57)
        kb.tap(2, held=[42])
        self.wrote("Hello !", "written")
        kb.tap(14, 14)
        self.wrote("Hello", "Backspace twice")
        kb.tap(102)
        kb.tap(45)
        self.wrote("xHello", "Home, x")
        kb.tap(107, held=[42])
        kb.tap(21)
        self.wrote("xy", "Shift+End, y over the selection")
        kb.tap(30, held=[29])
        kb.tap(44)
        self.wrote("z", "Ctrl+A, z over everything")
        kb.events((45, 1))
        time.sleep(1.2)
        kb.events((45, 0))
        s, _ = self.until(lambda s, k: len(s.get("text", "")) >= 5, 3)
        self.ok(re.fullmatch("zx{4,}", s.get("text", "")), f"a held x repeats: {s.get('text')!r}")
        self.box()
        self.d.sh("input", "text", "abc")
        kb.tap(32)
        self.d.sh("input", "text", "e")
        self.wrote("abcde", "`input text` (a keyboard without places) and the keyboard in turn")

    def german(self):
        ime = self.d.sh("settings", "get", "secure", "default_input_method").strip()
        subs = {}
        for i, loc in re.findall(r"mSubtypeId=(-?\d+) mSubtypeLocale=(\w+)", self.d.sh("dumpsys", "input_method")):
            subs.setdefault(loc, i)
        if self.sdk < 34 or ime != LATIN or "de" not in subs:
            return self.skip(f"the German layout (API {self.sdk}, {ime}): needs Android 14 and the AOSP keyboard")
        names = "enabled_input_methods", "selected_input_method_subtype"
        old = [self.d.sh("settings", "get", "secure", n).strip() for n in names]
        kb = None
        try:
            self.d.sh("settings", "put", "secure", names[0], f"'{LATIN};{subs['de']}'")
            self.d.sh("settings", "put", "secure", names[1], subs["de"])
            time.sleep(1)
            kb = Keyboard(self.d)
            self.pressed(kb, [(44, "KeyZ", 0x59, "y", 0), (21, "KeyY", 0x5A, "z", 0), (26, "BracketLeft", 0xDB, "ü", 0), (39, "Semicolon", 0xBA, "ö", 0),
                              (40, "Quote", 0xDE, "ä", 0), (12, "Minus", 0xBD, "ß", 0), (27, "BracketRight", 0xBB, "+", 0), (43, "Backslash", 0xDC, "#", 0),
                              (53, "Slash", 0xBD, "-", 0), (86, "IntlBackslash", 0xE2, "<", 0)], "German: the keys by their place, the letters by the layout")
            s, _ = self.until(lambda s, k: "W=W" in s.get("labels", ""), 2)
            self.ok("W=W A=A S=S D=D" in s.get("labels", ""), f"German: the labels {s.get('labels')!r}")
            self.field()
            kb.tap(16, held=[100])
            _, k = self.until(lambda s, k: len(k) >= 4, 3)
            got = [(e["name"], e["ch"], e["mods"] & 63) for e in k]
            want = [("AltRight", "", ALTGR), ("KeyQ", "@", ALTGR), ("KeyQ", "@", ALTGR), ("AltRight", "", 0)]
            self.ok(got == want, f"German: AltGr+Q is @, AltGr no Alt {got if got != want else ''}")
            self.field()
            kb.tap(13)
            _, k = self.until(lambda s, k: len(k) >= 2, 3)
            self.ok([(e["name"], e["vk"], e["ch"], e["dead"]) for e in k] == [("Equal", 0xBB, "´", True)] * 2, "German: ´ is a dead key" + ("" if len(k) == 2 else f" {k}"))
            kb.tap(105)     # (a key without text drops it: it would wait for the text field's first letter)
            for keys, want, what in (([([], 44), ([], 21), ([], 26), ([], 39), ([], 40), ([], 12), ([42], 26)], "yzüöäßÜ", "letters"),
                                     ([([100], 16), ([100], 18), ([100], 8), ([100], 11), ([100], 12)], "@€{}\\", "AltGr"),
                                     ([([], 13), ([], 18), ([], 41), ([], 30), ([42], 13), ([], 18), ([], 13), ([42], 18)], "éâèÉ", "´ e, ^ a, ` e, ´ E"),
                                     ([([], 13), ([], 57), ([], 13), ([], 13), ([], 41), ([], 57)], "´´^", "´ space, ´ ´, ^ space"),
                                     ([([], 13), ([], 45), ([], 30)], "´xa", "´ x: both, then a"),
                                     ([([], 13), ([], 105), ([], 30)], "a", "´, an arrow, a: the dead key is gone")):
                self.box()
                for held, code in keys:
                    kb.tap(code, held=held)
                self.wrote(want, f"German: {what}")
        finally:
            if kb:
                kb.close()
            for n, v in zip(names, old):
                self.d.sh("settings", "put" if v != "null" else "delete", "secure", n, *([f"'{v}'"] if v != "null" else []))

    def replug(self, kb):
        self.box()
        kb.tap(30, 48)
        self.wrote("ab", "written before")
        pid = self.d.sh("pidof", PKG).strip()
        starts = self.d.sh("dumpsys", "activity", "activities").count("ActivityRecord")
        kb.close()
        time.sleep(1.5)
        kb = Keyboard(self.d)
        kb.tap(46)
        self.wrote("abc", "the keyboard went and came: the text field still has it")
        self.ok(self.d.sh("pidof", PKG).strip() == pid and self.d.sh("dumpsys", "activity", "activities").count("ActivityRecord") == starts, "the same process")
        return kb


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--serial", help="adb device (default: the only one)")
    ap.add_argument("--apk", help="install this APK first (default: build/android/inputtest-<abi>-debug.apk if it exists)")
    ap.add_argument("--only", help="groups: us,mods,held,text,german,replug")
    a = ap.parse_args()
    d = Device(a.serial)
    t = Test(d)
    abi = d.prop("ro.product.cpu.abi")
    print(f"device: {d.prop('ro.product.model')} (API {t.sdk}, {abi})", flush=True)
    apk = Path(a.apk) if a.apk else ROOT / "build" / "android" / f"inputtest-{abi}-debug.apk"
    if a.apk or apk.is_file():
        if not apk.is_file():
            sys.exit(f"no APK {apk} (build it: python build_rs.py app inputtest --target android --android-abi {abi})")
        print(d.run("install", "-r", str(apk), timeout=300).strip().splitlines()[-1], flush=True)
    only = set(a.only.split(",")) if a.only else {"us", "mods", "held", "text", "german", "replug"}
    d.sh("input", "keyevent", "KEYCODE_WAKEUP")
    kb = Keyboard(d)
    try:
        t.start()
        for name in ("us", "mods", "held", "text"):
            if name in only:
                print(name, flush=True)
                getattr(t, name)(kb)
        if "replug" in only:
            print("replug", flush=True)
            kb = t.replug(kb)
        kb.close()
        kb = None
        if "german" in only:
            print("german", flush=True)
            t.german()
    finally:
        if kb:
            kb.close()
        d.sh("am", "force-stop", PKG)
        d.sh("rm", "-f", "/data/local/tmp/jfgui_keys_ui.xml")
    print(f"android_keys: {t.checks} checks passed, {len(t.failures)} failed" + (f", {len(t.skips)} skipped" if t.skips else ""), flush=True)
    for f in t.failures:
        print(f"  FAIL {f}", flush=True)
    return 1 if t.failures else 0


if __name__ == "__main__":
    sys.exit(main())

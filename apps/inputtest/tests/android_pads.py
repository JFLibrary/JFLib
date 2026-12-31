"""Android: game pads (docs/ANDROID.md, AND4; android/GalleryPads.java, lib/plat/android_pad.rs).

    python apps/inputtest/tests/android_pads.py [--serial SERIAL] [--apk PATH] [--only GROUP,...]

Starts inputtest (a debug build: jfgui_SELFTEST=pads writes the pads and every change of theirs to
data://pads-state.txt) and plugs pads into the kernel with Android's own `uinput` tool, with the ids and
codes of real ones, so Android chooses the key layout file it has for them.
- nomouse: without a mouse the pointer cannot be captured, the app hears so (android_pointer.py has the rest);
- xbox: an Xbox 360 pad: every button, the directional pad, sticks and triggers with their values, a tap shorter
  than a frame; B is no Back, the directional pad no arrow key;
- switch: a Switch Pro pad: the buttons by their places, ZL and ZR without values between;
- unknown: a pad Android has no file for: its right stick and triggers come under other names;
- joystick: numbered buttons, a layout of its own;
- two: a second pad beside the first;
- focus: what is held when the app goes to the background is let go, and not held when it comes back;
- replug: the pad goes and comes.
Exit code 0 when everything passes.
"""
import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from android_keys import PKG, ROOT, Device, Test  # noqa: E402
from android_pointer import ABS, KEY, Device_, axis  # noqa: E402

STATE = "files/fs/data/inputtest/pads-state.txt"
GROUPS = ("nomouse", "xbox", "switch", "unknown", "joystick", "two", "focus", "replug")
SOUTH, EAST, NORTH, WEST, TL, TR, TL2, TR2, SELECT, START, MODE, THUMBL, THUMBR = 0x130, 0x131, 0x133, 0x134, *range(0x136, 0x13F)
X, Y, Z, RX, RY, RZ, HAT_X, HAT_Y = 0, 1, 2, 3, 4, 5, 16, 17
STICK = (-32768, 32767)


class GamePad(Device_):
    def __init__(self, d, name, vid, pid, keys, axes):
        super().__init__(d, name, [(100, [KEY, ABS]), (101, keys), (103, list(axes))], vid=vid, pid=pid, abs_info=[axis(c, *r) for c, r in axes.items()])

    @staticmethod
    def xbox(d, name="jfgui Xbox pad", vid=0x045E, pid=0x028E):
        """as the kernel's xpad driver has them"""
        return GamePad(d, name, vid, pid, [SOUTH, EAST, NORTH, WEST, TL, TR, SELECT, START, MODE, THUMBL, THUMBR],
                       {X: STICK, Y: STICK, RX: STICK, RY: STICK, Z: (0, 255), RZ: (0, 255), HAT_X: (-1, 1), HAT_Y: (-1, 1)})

    def key(self, code, down):
        self.events((KEY, code, int(down)))

    def tap(self, code):
        self.key(code, True)
        time.sleep(0.12)
        self.key(code, False)
        time.sleep(0.12)

    def abs(self, **v):
        self.events(*[(ABS, globals()[k], x) for k, x in v.items()])
        time.sleep(0.12)


class PadTest(Test):
    def state(self):
        text = self.d.run("shell", "run-as", PKG, "cat", STATE, check=False).replace("\r\n", "\n")
        s, lines = {"pads": []}, []
        for line in text.split("\n"):
            k, _, v = line.partition("=")
            if k == "pad":
                s["pads"].append(v.split("|"))
            elif k == "p":
                i, *rest = v.split(" ")
                e = dict(x.split("=") for x in rest)
                lines.append(dict(i=int(i), down=e["down"], up=e["up"], held=e["held"], axes=tuple(map(float, e["axes"].split(","))),
                                  values={n: float(x) for n, x in (y.split(":") for y in e["values"].split("+") if y)}))
            elif k:
                s[k] = v
        return s, lines

    def start(self):
        self.d.sh("am", "force-stop", PKG)
        self.d.sh("run-as", PKG, "rm", "-f", STATE)
        self.d.sh("input", "tap", "540", "8")     # (as after a start by a finger: the app's view must take the focus itself)
        self.d.sh("am", "start", "-W", "-n", f"{PKG}/org.jflib.gallery.GalleryActivity", "--es", "jfgui_SELFTEST", "pads")
        return self.until(lambda s, k: "watching" in s, 15)[0]

    def there(self, *names):
        """the pads with these names are listed, no other"""
        return [p[3] for p in self.until(lambda s, k: sorted(p[3] for p in s["pads"]) == sorted(names))[0]["pads"]]

    def since(self, n, pred, timeout=4.0):
        return self.until(lambda s, k: pred(k[n:]), timeout)[1][n:]

    def count(self):
        n = -1
        while True:
            m = len(self.state()[1])
            if m == n:
                return n
            n = m
            time.sleep(0.15)

    def buttons(self, p, codes, what):
        """every button on its own: down with its value, held, up"""
        n = self.count()
        for c in codes:
            p.tap(c)
        want = list(codes.values())
        k = self.since(n, lambda k: sum(bool(e["up"]) for e in k) >= len(want))
        down, up = [e["down"] for e in k if e["down"]], [e["up"] for e in k if e["up"]]
        self.ok(down == want and up == want, f"{what}: each down and up once {' '.join(down)}" + ("" if up == want else f" / {' '.join(up)}"))
        self.ok(all(e["held"] == e["down"] and e["values"] == {e["down"]: 1.0} for e in k if e["down"]) and k[-1]["held"] == "", f"{what}: held meanwhile, nothing afterwards")

    def sticks(self, p, values, want, trigger, what):
        n = self.count()
        p.abs(**values)
        k = self.since(n, lambda k: k and all(abs(a - b) < 0.02 for a, b in zip(k[-1]["axes"], want)))
        self.ok(bool(k) and all(abs(a - b) < 0.01 for a, b in zip(k[-1]["axes"], want)), f"{what}: the sticks {k and k[-1]['axes']}")
        self.ok(bool(k) and all(abs(k[-1]["values"].get(t, 0) - v) < 0.01 for t, v in trigger.items()), f"{what}: the triggers {k and k[-1]['values']}")

    # ------------------------------------------------------------------ the groups

    def nomouse(self):
        lock = self.label("Zeiger fangen")
        self.d.sh("input", "tap", *map(str, lock))
        time.sleep(0.5)
        try:
            self.label("Zeiger: nicht möglich")
            self.ok(True, "without a mouse: the pointer cannot be captured")
        except RuntimeError:
            self.ok(False, "without a mouse: the pointer cannot be captured")

    def xbox(self):
        self.ok(self.start()["watching"] == "1", "pads are watched")
        self.d.sh("input", "tap", *map(str, self.label("Feld")))     # (the field shows the keys it gets)
        p = GamePad.xbox(self.d)
        try:
            self.there("jfgui Xbox pad")
            s = self.state()[0]
            self.ok(s["pads"] == [["0", "Xbox", "1", "jfgui Xbox pad"]] and s["events"] == "+0", f"it comes: {s['pads']} {s['events']}")
            self.buttons(p, {SOUTH: "A", EAST: "B", NORTH: "X", WEST: "Y", TL: "LB", TR: "RB", SELECT: "Back", START: "Start", MODE: "Home", THUMBL: "LS", THUMBR: "RS"}, "the buttons")
            n = self.count()
            for v in (dict(HAT_Y=-1), dict(HAT_Y=0), dict(HAT_Y=1), dict(HAT_Y=0), dict(HAT_X=-1), dict(HAT_X=0), dict(HAT_X=1), dict(HAT_X=0)):
                p.abs(**v)
            k = self.since(n, lambda k: sum(bool(e["up"]) for e in k) >= 4)
            self.ok([e["down"] for e in k if e["down"]] == ["Up", "Down", "Left", "Right"] and k[-1]["held"] == "", f"the directional pad {[e['down'] for e in k if e['down']]}")
            self.sticks(p, dict(X=16384, Y=-16384, RX=-32768, RY=32767, Z=128, RZ=20), (0.5, -0.5, -1.0, 1.0), dict(LT=128 / 255, RT=20 / 255), "moved")
            self.ok(self.state()[1][-1]["held"] == "LT", "a trigger counts from its threshold")
            self.sticks(p, dict(X=0, Y=0, RX=0, RY=0, Z=0, RZ=0), (0, 0, 0, 0), dict(LT=0, RT=0), "let go")
            n = self.count()
            p.events((KEY, SOUTH, 1))
            p.events((KEY, SOUTH, 0))
            p.events((ABS, HAT_X, 1))
            p.events((ABS, HAT_X, 0))
            k = self.since(n, lambda k: "Right" in "".join(e["up"] for e in k))
            seen = [set("+".join(e[w] for e in k if e[w]).split("+")) for w in ("down", "up")]
            self.ok(seen == [{"A", "Right"}] * 2 and k[-1]["held"] == "", f"taps shorter than a frame are not lost {seen}")
            self.ok(self.state()[0]["keys"] == "", f"no key of the app among all that ({self.state()[0]['keys'] or 'none'})")
            self.ok(PKG in self.d.sh("dumpsys", "window").split("mCurrentFocus")[1][:160], "B is no Back: the app is still there")
        finally:
            p.close()

    def switch(self):
        self.start()
        p = GamePad(self.d, "jfgui Switch pad", 0x057E, 0x2009, [SOUTH, EAST, NORTH, WEST, TL, TR, TL2, TR2, SELECT, START, MODE, THUMBL, THUMBR],
                    {X: STICK, Y: STICK, RX: STICK, RY: STICK, HAT_X: (-1, 1), HAT_Y: (-1, 1)})
        try:
            self.there("jfgui Switch pad")
            self.ok([q[1:3] for q in self.state()[0]["pads"]] == [["Nintendo", "1"]], "it is Nintendo's")
            # (the kernel's north and west are the places here)
            self.buttons(p, {SOUTH: "A", EAST: "B", NORTH: "Y", WEST: "X", TL2: "LT", TR2: "RT", SELECT: "Back", START: "Start"}, "the buttons by their places")
            self.sticks(p, dict(X=32767, Y=0, RX=0, RY=-16384), (1, 0, 0, -0.5), {}, "moved")
        finally:
            p.close()

    def unknown(self):
        self.start()
        p = GamePad.xbox(self.d, "jfgui nameless pad", 0x1209, 0x4A47)
        try:
            self.there("jfgui nameless pad")
            self.ok([q[1:3] for q in self.state()[0]["pads"]] == [["andere", "1"]], "its labels are not known, its layout is")
            self.sticks(p, dict(X=-16384, Y=0, RX=16384, RY=-32768, Z=255, RZ=51), (-0.5, 0, 0.5, -1), dict(LT=1, RT=0.2), "moved")
            self.sticks(p, dict(X=0, Y=0, RX=0, RY=0, Z=0, RZ=0), (0, 0, 0, 0), dict(LT=0, RT=0), "let go")
        finally:
            p.close()

    def joystick(self):
        self.start()
        p = GamePad(self.d, "jfgui joystick", 0x1209, 0x4A48, list(range(0x120, 0x128)), {X: (0, 255), Y: (0, 255)})
        try:
            self.there("jfgui joystick")
            self.ok([q[1:3] for q in self.state()[0]["pads"]] == [["andere", "0"]], "a layout of its own")
            self.buttons(p, {0x120: "A", 0x121: "B", 0x127: "RT"}, "numbered buttons, the first, second and eighth")
        finally:
            p.close()

    def two(self):
        self.start()
        a, b = GamePad.xbox(self.d, "jfgui pad one"), None
        try:
            self.there("jfgui pad one")
            b = GamePad.xbox(self.d, "jfgui pad two", 0x1209, 0x4A47)
            self.there("jfgui pad one", "jfgui pad two")
            self.ok([q[0] for q in self.state()[0]["pads"]] == ["0", "1"], "two pads, 0 and 1")
            n = self.count()
            a.key(SOUTH, True)
            b.key(EAST, True)
            time.sleep(0.2)
            a.key(SOUTH, False)
            b.key(EAST, False)
            k = self.since(n, lambda k: sum(bool(e["up"]) for e in k) >= 2)
            # (two devices: which of them the system reports first is open)
            self.ok(all(sorted((e["i"], e[w]) for e in k if e[w]) == [(0, "A"), (1, "B")] for w in ("down", "up")), "each has its own buttons")
            a.close()
            self.there("jfgui pad two")
            self.ok(self.state()[0]["events"] == "+0,+1,-0" and self.state()[0]["pads"][0][0] == "1", f"the first goes, the second keeps its place {self.state()[0]['events']}")
        finally:
            for p in (a, b):
                if p:
                    p.close()

    def focus(self):
        self.start()
        p = GamePad.xbox(self.d)
        try:
            self.there("jfgui Xbox pad")
            p.key(TR, True)
            p.abs(X=32767, Z=255)
            k = self.since(0, lambda k: k and k[-1]["held"] == "RB+LT" and k[-1]["axes"][0] == 1)
            self.ok(k[-1]["held"] == "RB+LT" and k[-1]["axes"][0] == 1, f"held: {k[-1]['held']}, the stick to the right")
            self.d.sh("input", "keyevent", "KEYCODE_HOME")
            time.sleep(1.0)
            p.key(TR, False)
            self.d.sh("am", "start", "-W", "-n", f"{PKG}/org.jflib.gallery.GalleryActivity")
            k = self.since(0, lambda k: k and k[-1]["held"] == "" and k[-1]["axes"][0] == 0)
            self.ok(k[-1]["held"] == "" and k[-1]["axes"] == (0, 0, 0, 0) and self.state()[0]["events"] == "+0", "back from the home screen: nothing held, the pad still there")
            p.abs(X=0, Z=0)
            self.buttons(p, {TR: "RB", SOUTH: "A"}, "it goes on")
        finally:
            p.close()

    def replug(self):
        self.start()
        p = GamePad.xbox(self.d)
        self.there("jfgui Xbox pad")
        p.close()
        self.ok(self.there() == [] and self.state()[0]["events"] == "+0,-0", f"it goes {self.state()[0]['events']}")
        p = GamePad.xbox(self.d)
        try:
            self.there("jfgui Xbox pad")
            self.ok(self.state()[0]["events"] == "+0,-0,+0", "it comes again in the same place")
            self.buttons(p, {SOUTH: "A"}, "and works")
        finally:
            p.close()


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--serial", help="adb device (default: the only one)")
    ap.add_argument("--apk", help="install this APK first (default: build/android/inputtest-<abi>-debug.apk if it exists)")
    ap.add_argument("--only", help="groups: " + ",".join(GROUPS))
    a = ap.parse_args()
    d = Device(a.serial)
    t = PadTest(d)
    abi = d.prop("ro.product.cpu.abi")
    print(f"device: {d.prop('ro.product.model')} (API {t.sdk}, {abi})", flush=True)
    apk = Path(a.apk) if a.apk else ROOT / "build" / "android" / f"inputtest-{abi}-debug.apk"
    if a.apk or apk.is_file():
        if not apk.is_file():
            sys.exit(f"no APK {apk} (build it: python build_rs.py app inputtest --target android --android-abi {abi})")
        print(d.run("install", "-r", str(apk), timeout=300).strip().splitlines()[-1], flush=True)
    only = set(a.only.split(",")) if a.only else set(GROUPS)
    d.sh("input", "keyevent", "KEYCODE_WAKEUP")
    try:
        t.start()
        for name in GROUPS:
            if name in only:
                print(name, flush=True)
                getattr(t, name)()
    finally:
        d.sh("am", "force-stop", PKG)
        d.sh("rm", "-f", "/data/local/tmp/jfgui_keys_ui.xml")
    print(f"android_pads: {t.checks} checks passed, {len(t.failures)} failed" + (f", {len(t.skips)} skipped" if t.skips else ""), flush=True)
    for f in t.failures:
        print(f"  FAIL {f}", flush=True)
    return 1 if t.failures else 0


if __name__ == "__main__":
    sys.exit(main())

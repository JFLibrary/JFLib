"""Android: mouse, pen and touchpad (docs/ANDROID.md, AND3, AND4; android/GalleryPointer.java, lib/plat/android_pointer.rs).

    python apps/inputtest/tests/android_pointer.py [--serial SERIAL] [--apk PATH] [--only GROUP,...]

Starts inputtest (a debug build: jfgui_SELFTEST=pointer writes what its drawing area got, pass by pass, to
data://pointer-state.txt) and plugs the devices into the kernel with Android's own `uinput` tool, so every
event goes the way of a real one.
- mouse: hovering, every button on its own, two at a time, a drag, Ctrl held, the pointer leaves the window;
  the side buttons (the back one is Android's Back too: the app goes, the test starts it again);
- wheel: up and down, sideways, with Ctrl;
- shape: the system shows the cross over the drawing area and the bar over the text field;
- pen: hovering, pressure and tilt, both barrel buttons, the eraser end, a stroke while a text field has the
  keyboard (Android's handwriting must not take it), the pen goes away;
- pad: a touchpad (Android 14 and later): its button, two fingers scroll by pixels in both directions and
  fling, a pinch is Ctrl and the wheel;
- finger: a finger beside all that is still one;
- lock: the captured mouse (plat::win_pointer_lock): its motion in counts, exactly; buttons and wheel where the
  pointer stays; Esc and the loss of the focus let it go, and it is not taken back; a touchpad's finger moves too.
Exit code 0 when everything passes.
"""
import argparse
import struct
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from android_keys import CTRL, PKG, ROOT, Device, Keyboard, Test, Uinput  # noqa: E402

STATE = "files/fs/data/inputtest/pointer-state.txt"
L, R, M, X1, X2 = 2, 4, 8, 16, 32       # 1 << BTN_*
KEY, REL, ABS = 1, 2, 3
BUTTONS = {L: 272, R: 273, M: 274, X1: 275, X2: 276}
GROUPS = ("mouse", "wheel", "shape", "pen", "pad", "finger", "lock", "side")


class Device_(Uinput):
    def events(self, *events):
        """(type, code, value) of one report"""
        self.send(command="inject", events=[x for e in (*events, (0, 0, 0)) for x in e])


class Mouse(Device_):
    def __init__(self, d):
        super().__init__(d, "jfgui test mouse", [(100, [KEY, REL]), (101, list(range(272, 279))), (102, [0, 1, 6, 8])])

    def move(self, dx, dy):
        self.events((REL, 0, dx), (REL, 1, dy))

    def button(self, b, down):
        self.events((KEY, BUTTONS[b], int(down)))

    def wheel(self, dy=0, dx=0):
        self.events(*[(REL, c, v) for c, v in ((8, dy), (6, dx)) if v])


def axis(code, low, high, resolution=0):
    return dict(code=code, info=dict(value=0, minimum=low, maximum=high, fuzz=0, flat=0, resolution=resolution))


class Pen(Device_):
    """a pen on the screen: its axes are the screen's px, pressure 0..1000, tilt in degrees"""
    TIP, RUBBER, TOUCH, BARREL, BARREL2 = 320, 321, 330, 331, 332

    def __init__(self, d, size):
        super().__init__(d, "jfgui test pen", [(100, [KEY, ABS]), (101, [320, 321, 330, 331, 332]), (103, [0, 1, 24, 25, 26, 27]), (110, [1])],
                         abs_info=[axis(0, 0, size[0] - 1), axis(1, 0, size[1] - 1), axis(24, 0, 1000), axis(25, 0, 100), axis(26, -90, 90), axis(27, -90, 90)])

    def at(self, x, y, press=0, tilt=(0, 0), tool=TIP, keys=()):
        """the pen at (x, y): it touches when it presses, else it hovers"""
        self.events((KEY, tool, 1), *keys, (KEY, self.TOUCH, int(press > 0)), (ABS, 0, x), (ABS, 1, y), (ABS, 24, press),
                    (ABS, 25, 0 if press else 20), (ABS, 26, tilt[0]), (ABS, 27, tilt[1]))
        time.sleep(0.03)

    def away(self, tool=TIP):
        self.events((KEY, self.TOUCH, 0), (KEY, self.BARREL, 0), (KEY, self.BARREL2, 0), (ABS, 24, 0), (KEY, tool, 0))


class Pad(Device_):
    """a touchpad of 100 x 60 mm"""
    def __init__(self, d):
        super().__init__(d, "jfgui test touchpad", [(100, [KEY, ABS]), (101, [272, 325, 330, 333, 334]), (103, [0, 1, 47, 48, 53, 54, 57, 58]), (110, [0, 2])],
                         abs_info=[axis(0, 0, 3200, 32), axis(1, 0, 1920, 32), axis(47, 0, 4), axis(48, 0, 255), axis(53, 0, 3200, 32), axis(54, 0, 1920, 32),
                                   axis(57, 0, 65535), axis(58, 0, 255)])
        self.id = 0

    def fingers(self, path, step=0.012):
        """path: per step the places (x, y) in mm of every finger; the first puts them down, after the last
        they lift; step: the time after each, or a list of them"""
        n = len(path[0])
        for k, places in enumerate(path):
            ev = []
            for slot, (x, y) in enumerate(places):
                ev.append((ABS, 47, slot))
                if k == 0:
                    self.id += 1
                    ev += [(ABS, 57, self.id), (ABS, 48, 60), (ABS, 58, 60)]
                ev += [(ABS, 53, int(x * 32)), (ABS, 54, int(y * 32))]
            if k == 0:
                ev += [(KEY, 330, 1), (KEY, 325 if n == 1 else 333, 1)]
            ev += [(ABS, 0, int(places[0][0] * 32)), (ABS, 1, int(places[0][1] * 32))]
            self.events(*ev)
            time.sleep(step[k] if isinstance(step, list) else step)
        self.events(*[e for slot in range(n) for e in ((ABS, 47, slot), (ABS, 57, -1))], (KEY, 330, 0), (KEY, 325 if n == 1 else 333, 0))


class PointerTest(Test):
    def state(self):
        text = self.d.run("shell", "run-as", PKG, "cat", STATE, check=False).replace("\r\n", "\n")
        s, lines = {}, []
        for line in text.split("\n"):
            kind, _, rest = line.partition(" ")
            if rest:
                e = {k: (tuple(map(int, v.split(","))) if "," in v else int(v)) for k, v in (x.split("=") for x in rest.split(" "))}
                lines.append(dict(e, kind=kind))
            elif kind:
                k, _, v = kind.partition("=")
                s[k] = v
        return s, lines

    def start(self):
        self.d.sh("am", "force-stop", PKG)
        self.d.sh("run-as", PKG, "rm", "-f", STATE)
        self.d.sh("am", "start", "-W", "-n", f"{PKG}/org.jflib.gallery.GalleryActivity", "--es", "jfgui_SELFTEST", "pointer")
        s, _ = self.until(lambda s, k: "rect" in s, 15)
        self.rect = tuple(map(int, s["rect"].split(",")))
        self.places = {n: self.label(n) for n in ("Zeichenfläche", "Liste leeren", "Text", "Zeiger fangen")}
        self.size = tuple(map(int, self.d.sh("wm", "size").split()[-1].split("x")))
        # (the drawing area's middle in its own px, and in the screen's)
        self.mid = self.rect[2] // 2, self.rect[3] // 2
        self.scale = self.places["Zeichenfläche"][0] / (self.rect[0] + self.mid[0])
        self.top = self.places["Zeichenfläche"][1] - (self.rect[1] + self.mid[1]) * self.scale     # (the status bar)
        self.gone = -1 - self.rect[0], -1 - self.rect[1]     # (E_LEAVE)

    def since(self, n, pred, timeout=4.0):
        """what came after the first n lines, once `pred` holds of it"""
        return self.until(lambda s, k: pred(k[n:]), timeout)[1][n:]

    def count(self):
        """the lines so far, once nothing more comes"""
        n = -1
        while True:
            m = len(self.state()[1])
            if m == n:
                return n
            n = m
            time.sleep(0.15)

    def go(self, m, x, y):
        """the mouse to (x, y) of the drawing area (the system speeds it up: a few tries)"""
        for _ in range(25):
            _, k = self.state()
            at = (k[-1]["x"], k[-1]["y"]) if k and k[-1]["kind"] == "mouse" else self.gone
            if at == self.gone:     # (the app does not know: from the corner at the top, never on into the other one)
                m.move(-4000, -4000)
                time.sleep(0.05)
            dx, dy = x - at[0], y - at[1]
            if abs(dx) <= 12 and abs(dy) <= 12 and k and k[-1]["kind"] == "mouse":
                return True
            n = max(1, min(8, int(max(abs(dx), abs(dy)) / 40)))
            for _ in range(n):
                m.move(max(-25, min(25, round(dx * self.scale / n * 0.6) or (dx > 0) - (dx < 0))), max(-25, min(25, round(dy * self.scale / n * 0.6) or (dy > 0) - (dy < 0))))
                time.sleep(0.012)
            time.sleep(0.12)
        return False

    @staticmethod
    def edges(lines):
        """(pressed, released, held) of the lines that have one"""
        return [(e["down"], e["up"], e["btn"]) for e in lines if e["down"] or e["up"]]

    def mouse(self, m):
        self.ok(self.go(m, *self.mid), "the mouse hovers over the drawing area")
        n = self.count()
        for b in (L, R, M):
            m.button(b, True)
            time.sleep(0.15)
            m.button(b, False)
            time.sleep(0.15)
        k = self.since(n, lambda k: len(self.edges(k)) >= 6)
        self.ok(self.edges(k) == [(L, 0, L), (0, L, 0), (R, 0, R), (0, R, 0), (M, 0, M), (0, M, 0)], f"left, right, middle: each down and up once {self.edges(k)}")
        self.ok(all(e["kind"] == "mouse" and (e["x"], e["y"]) != self.gone and e["press"] == 0 for e in k), "the pointer stays there while it presses, no pen, no finger")
        n = self.count()
        for b, down in ((L, True), (R, True), (L, False), (R, False)):
            m.button(b, down)
            time.sleep(0.15)
        k = self.since(n, lambda k: len(self.edges(k)) >= 4)
        self.ok(self.edges(k) == [(L, 0, L), (R, 0, L | R), (0, L, R), (0, R, 0)], f"the right button beside the left one {self.edges(k)}")
        n = self.count()
        m.button(L, True)
        for _ in range(20):
            m.move(6, 0)
            time.sleep(0.01)
        m.button(L, False)
        k = self.since(n, lambda k: len(self.edges(k)) >= 2)
        held = [e["x"] for e in k if e["btn"] == L]
        self.ok(self.edges(k) == [(L, 0, L), (0, L, 0)] and held == sorted(held) and len(set(held)) >= 4 and held[-1] - held[0] > 60, f"a drag to the right with the left button held {held}")
        kb = Keyboard(self.d)
        try:
            self.go(m, *self.mid)
            n = self.count()
            kb.events((29, 1))
            time.sleep(0.2)
            m.button(L, True)
            time.sleep(0.15)
            m.wheel(1)
            time.sleep(0.15)
            m.button(L, False)
            time.sleep(0.15)
            kb.events((29, 0))
            time.sleep(0.2)
            m.move(4, 0)
            k = self.since(n, lambda k: k and k[-1]["mods"] == 0 and len(self.edges(k)) >= 2)
            self.ok([e["mods"] & CTRL for e in k if e["down"] or e["up"] or e["wheel"] != (0, 0)] == [CTRL] * 3 and k[-1]["mods"] & CTRL == 0, "Ctrl held: the click and the wheel have it, the next move has not")
        finally:
            kb.close()
        self.go(m, *self.mid)
        n = self.count()
        m.move(0, -4000)        # (at once: a pointer that is over nothing gives the app no pass when it goes)
        k = self.since(n, lambda k: k and (k[-1]["x"], k[-1]["y"]) == self.gone)
        self.ok(bool(k) and (k[-1]["x"], k[-1]["y"]) == self.gone and k[-1]["hot"] == 0, "the pointer on the status bar left the window")

    def wheel(self, m):
        self.go(m, *self.mid)
        n = self.count()
        for dy, dx in ((1, 0), (-2, 0), (0, 1), (0, -1)):
            m.wheel(dy, dx)
            time.sleep(0.2)
        k = self.since(n, lambda k: sum(e["wheel"] != (0, 0) for e in k) >= 4)
        got = [(e["wheel"], e["fine"]) for e in k if e["wheel"] != (0, 0)]
        sums = tuple(sum(w[0][i] for w in got if w[0][i] * s > 0) for i, s in ((1, 1), (1, -1), (0, 1), (0, -1)))
        self.ok(sums == (120, -240, 120, -120) and not any(f for _, f in got), f"up 1, down 2, right 1, left 1: 120 a notch {got}")

    def look(self):
        """how wide and high what the pointer draws is (px of the screen; a screenshot has it)"""
        _, k = self.state()
        cx, cy = round((self.rect[0] + k[-1]["x"]) * self.scale), round((self.rect[1] + k[-1]["y"]) * self.scale + self.top)
        raw = subprocess.run(self.d.adb + ["exec-out", "screencap"], capture_output=True).stdout
        w, h = struct.unpack("<II", raw[:8])
        px = raw[len(raw) - w * h * 4:]
        at = lambda x, y: px[(y * w + x) * 4:(y * w + x) * 4 + 3]  # noqa: E731
        paper = at(cx - 60, cy)
        ink = [(x, y) for y in range(cy - 22, cy + 23) for x in range(cx - 50, cx + 51) if sum(abs(a - b) for a, b in zip(at(x, y), paper)) > 300]
        return (max(x for x, _ in ink) - min(x for x, _ in ink) + 1, max(y for _, y in ink) - min(y for _, y in ink) + 1) if ink else (0, 0)

    def shape(self, m):
        self.go(m, *self.mid)
        time.sleep(0.4)
        cross = self.look()
        self.ok(cross[0] > 20 and abs(cross[0] - cross[1]) < 8, f"a cross over the drawing area: {cross} px")
        self.go(m, self.mid[0], self.mid[1] + round((self.places["Text"][1] - self.places["Zeichenfläche"][1]) / self.scale))
        time.sleep(0.4)
        bar = self.look()
        self.ok(bar[1] > 20 and bar[0] * 2 < bar[1], f"a bar over the text field: {bar} px")

    def pen(self, _):
        x, y = self.places["Zeichenfläche"]
        p = Pen(self.d, self.size)
        try:
            n = self.count()
            for k in range(6):
                p.at(x + 4 * k, y)
            k = self.since(n, lambda k: k and k[-1]["kind"] == "pen" and k[-1]["x"] > self.mid[0] + 8)
            self.ok(bool(k) and all(e["kind"] == "pen" and e["btn"] == 0 and e["down"] == 0 for e in k if e["hot"]) and k[-1]["hot"] == 1, "a pen above the screen hovers, no button")
            n = self.count()
            p.at(x, y, 500, (20, -30))
            time.sleep(0.15)
            for press in (600, 700, 800, 900, 1000):
                p.at(x + press // 10, y, press, (20, -30))
                time.sleep(0.05)
            p.at(x + 100, y)
            k = self.since(n, lambda k: len(self.edges(k)) >= 2)
            down = next((e for e in k if e["down"]), None)
            # (Android 15 gives an app the angle, but no direction: 0, upwards; the system itself has it)
            want = (0, 36) if self.sdk == 35 and down and down["tilt"][0] == 0 else (20, -30)
            self.ok(self.edges(k) == [(L, 0, L), (0, L, 0)], f"the tip touches and lifts: the left button {self.edges(k)}")
            self.ok(down is not None and abs(down["press"] - 32768) < 1500 and all(abs(a - b) <= 2 for a, b in zip(down["tilt"], want)),
                    f"half the pressure, tilted 20 right and 30 away: {down and (down['press'], down['tilt'])}" + (", without the direction (Android 15)" if want[0] == 0 else ""))
            press = [e["press"] for e in k if e["btn"] == L]
            self.ok(press == sorted(press) and press[-1:] == [65535], f"the pressure grows to the full one {press}")
            for button, want, what in ((p.BARREL, R, "the barrel button: the right button"), (p.BARREL2, M, "the second barrel button: the middle one")):
                n = self.count()
                p.at(x, y, 0, keys=[(KEY, button, 1)])
                time.sleep(0.15)
                hover = self.since(n, lambda k: True, 0.5)
                p.at(x, y, 400)
                time.sleep(0.1)
                p.at(x, y, 0, keys=[(KEY, button, 0)])
                k = self.since(n, lambda k: len(self.edges(k)) >= 2)
                self.ok(self.edges(hover) == [] and self.edges(k) == [(want, 0, want), (0, want, 0)], f"{what} {self.edges(k)}")
            p.away()
            k = self.since(n, lambda k: k and k[-1]["hot"] == 0)
            self.ok(k[-1]["hot"] == 0 and (k[-1]["x"], k[-1]["y"]) == self.gone, "the pen went away: nothing hovers")
            n = self.count()
            p.at(x, y, 0, tool=p.RUBBER)
            p.at(x, y, 300, tool=p.RUBBER)
            time.sleep(0.1)
            p.at(x, y, 0, tool=p.RUBBER)
            k = self.since(n, lambda k: len(self.edges(k)) >= 2)
            p.away(p.RUBBER)
            self.ok(self.edges(k) == [(L, 0, L), (0, L, 0)] and all(e["kind"] == "eraser" for e in k if e["hot"]), f"the eraser end {[e['kind'] for e in k]}")
            # (the system's handwriting would take a stroke of this length after its first px)
            time.sleep(0.7)     # (a finger beside a pen is a palm)
            self.tap("Text")
            time.sleep(0.8)
            n = self.count()
            for k in range(30):
                p.at(x - 200 + 12 * k, y, 500)
            p.at(x + 148, y)
            k = self.since(n, lambda k: len(self.edges(k)) >= 2)
            xs = [e["x"] for e in k if e["btn"] == L]
            self.ok(self.edges(k) == [(L, 0, L), (0, L, 0)] and xs[-1] - xs[0] > 200 / self.scale and k[-1]["kind"] == "pen", f"a stroke while the text field has the keyboard goes to its end {xs[:1] + xs[-1:]}")
        finally:
            p.away()
            p.close()
            self.d.sh("input", "keyevent", "KEYCODE_ESCAPE")
        time.sleep(0.7)

    def pad(self, m):
        if self.sdk < 34:
            return self.skip("the touchpad: Android 14 says what its fingers do")
        self.go(m, *self.mid)
        p = Pad(self.d)
        try:
            # (one finger first: two as a new touchpad's very first gesture crash Android 15's own input
            # dispatcher, findTouchedWindowTargetsLocked, and the system server with it)
            n = self.count()
            p.fingers([[(35 + k * 0.8, 30)] for k in range(40)])
            k = self.since(n, lambda k: k, 3)
            self.ok(bool(k) and all(e["kind"] == "mouse" and e["btn"] == 0 for e in k), f"one finger moves the mouse ({len(k)} passes)")
            for name, way, i, sign in (("up", (0, -1), 1, -1), ("down", (0, 1), 1, 1), ("left", (-1, 0), 0, 1), ("right", (1, 0), 0, -1)):
                self.go(m, *self.mid)
                n = self.count()
                p.fingers([[(40 + way[0] * k * 0.8, 30 + way[1] * k * 0.8), (60 + way[0] * k * 0.8, 30 + way[1] * k * 0.8)] for k in range(16)])
                lifted = len(self.since(n, lambda k: any(e["px"] != (0, 0) for e in k), 2))
                end = self.count()
                k = self.state()[1][n:end]
                px = [e["px"][i] for e in k if e["px"] != (0, 0)]
                # (fingers down: the content follows them, the wheel turns up)
                self.ok(len(px) >= 4 and all(v * sign >= 0 for v in px) and abs(sum(px)) > 40, f"two fingers {name}: {sum(px)} px in {len(px)} steps, {len(k) - lifted} after they lifted" + ("" if all(v * sign >= 0 for v in px) else f" {px}"))
                self.ok(all(e["kind"] == "mouse" and not e["down"] and e["fine"] for e in k if e["px"] != (0, 0)), f"two fingers {name}: a wheel by pixels, no press")
            # reports in bunches (a busy system, a radio link): what goes on after the fingers never points back or away
            for what, step in (("the end late", [0.012] * 8 + [0.09] + [0] * 7), ("late twice", [0.012] * 4 + [0.07] + [0] * 4 + [0.07] + [0] * 6)):
                self.go(m, *self.mid)
                n = self.count()
                p.fingers([[(40, 30 - k * 0.8), (60, 30 - k * 0.8)] for k in range(16)], step)
                self.since(n, lambda k: any(e["px"] != (0, 0) for e in k), 2)
                end = self.count()
                px = [e["px"][1] for e in self.state()[1][n:end] if e["px"] != (0, 0)]
                self.ok(bool(px) and max(px) <= 0 and -600 < sum(px) < -40, f"two fingers, {what}: {sum(px)} px in {len(px)} steps")
            self.go(m, *self.mid)
            n = self.count()
            p.fingers([[(45 - k * 0.7, 30), (55 + k * 0.7, 30)] for k in range(25)])
            k = self.since(n, lambda k: sum(e["wheel"][1] for e in k) > 60)
            self.ok(sum(e["wheel"][1] for e in k) > 60 and all(e["mods"] & CTRL for e in k if e["wheel"] != (0, 0)), f"two fingers apart: Ctrl and the wheel up, {sum(e['wheel'][1] for e in k)}")
            self.go(m, *self.mid)
            n = self.count()
            p.events((ABS, 47, 0), (ABS, 57, 900), (ABS, 48, 60), (ABS, 58, 60), (ABS, 53, 1600), (ABS, 54, 960), (KEY, 330, 1), (KEY, 325, 1))
            time.sleep(0.2)
            p.events((KEY, 272, 1))
            time.sleep(0.2)
            p.events((KEY, 272, 0))
            time.sleep(0.2)
            p.events((ABS, 57, -1), (KEY, 330, 0), (KEY, 325, 0))
            k = self.since(n, lambda k: len(self.edges(k)) >= 2)
            self.ok(self.edges(k) == [(L, 0, L), (0, L, 0)] and all(e["kind"] == "mouse" for e in k), f"the pad's button is the left one {self.edges(k)}")
        finally:
            p.close()

    def finger(self, _):
        x, y = self.places["Zeichenfläche"]
        n = self.count()
        self.d.sh("input", "swipe", *map(str, (x - 100, y, x + 100, y, 300)))
        k = self.since(n, lambda k: len(self.edges(k)) >= 2)
        self.ok(self.edges(k) == [(L, 0, L), (0, L, 0)] and all(e["kind"] == "finger" for e in k if e["btn"]), f"a finger is one {self.edges(k)}")

    def lock(self, m):
        kb = Keyboard(self.d)
        locked = lambda on: self.until(lambda s, k: s.get("lock") == ("gefangen" if on else "aus"))[0]  # noqa: E731
        total = lambda s: tuple(map(float, s["sum"].split(",")))  # noqa: E731
        try:
            self.go(m, *self.mid)
            self.tap("Zeiger fangen")
            self.ok(locked(True)["lock"] == "gefangen", "the app has the mouse")
            _, k = self.state()
            at = k[-1]["x"], k[-1]["y"]
            for _ in range(20):
                m.move(7, -3)
                time.sleep(0.008)
            s, _ = self.until(lambda s, k: total(s) == (140, -60), 3)
            self.ok(total(s) == (140, -60), f"20 times 7 to the right and 3 up: {total(s)} counts")
            n = self.count()
            for b, down in ((L, True), (R, True), (L, False), (R, False)):
                m.button(b, down)
                time.sleep(0.15)
            m.wheel(1)
            k = self.since(n, lambda k: any(e["wheel"] != (0, 0) for e in k))
            self.ok(self.edges(k) == [(L, 0, L), (R, 0, L | R), (0, L, R), (0, R, 0)], f"two buttons at a time {self.edges(k)}")
            self.ok([e["wheel"] for e in k if e["wheel"] != (0, 0)] == [(0, 120)], "the wheel")
            self.ok(total(self.state()[0]) == (140, -60), "a button is no motion")
            kb.events((1, 1))
            kb.events((1, 0))
            s = locked(False)
            self.ok(s["lock"] == "aus" and "Escape" not in s["keys"], f"Esc lets it go and is no key of the app ({s['lock']})")
            n = self.count()
            self.ok(self.go(m, self.mid[0] + 60, self.mid[1]) and total(self.state()[0]) == (140, -60), "the pointer moves again")
            self.tap("Zeiger fangen")
            self.ok(locked(True)["lock"] == "gefangen", "taken again")
            self.d.sh("input", "keyevent", "KEYCODE_HOME")
            time.sleep(1.0)
            self.d.sh("am", "start", "-W", "-n", f"{PKG}/org.jflib.gallery.GalleryActivity")
            time.sleep(1.0)
            self.ok(locked(False)["lock"] == "aus", "the home screen took it: it is not taken back by itself")
            p = Pad(self.d)
            try:
                self.tap("Zeiger fangen")
                locked(True)
                p.fingers([[(30 + k, 30)] for k in range(21)])
                time.sleep(0.4)
                x, y = total(self.state()[0])
                self.ok(560 < x < 700 and abs(y) < 8, f"20 mm to the right on a touchpad: {x:.0f} {y:.0f} counts")
                kb.events((1, 1))
                kb.events((1, 0))
                locked(False)
            finally:
                p.close()
        finally:
            kb.close()

    def side(self, m):
        self.go(m, *self.mid)
        n = self.count()
        m.button(X2, True)
        time.sleep(0.15)
        m.button(X2, False)
        k = self.since(n, lambda k: len(self.edges(k)) >= 2)
        self.ok(self.edges(k) == [(X2, 0, X2), (0, X2, 0)], f"the forward button {self.edges(k)}")
        n = self.count()
        m.button(X1, True)
        k = self.since(n, lambda k: len(self.edges(k)) >= 1)
        m.button(X1, False)
        time.sleep(1.0)
        self.ok(self.edges(k)[:1] == [(X1, 0, X1)], f"the back button goes down {self.edges(k)}")
        self.start()
        self.go(m, *self.mid)
        _, k = self.state()
        self.ok(bool(k) and k[-1]["btn"] == 0, "after Android's Back the app starts again, no button held")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--serial", help="adb device (default: the only one)")
    ap.add_argument("--apk", help="install this APK first (default: build/android/inputtest-<abi>-debug.apk if it exists)")
    ap.add_argument("--only", help="groups: " + ",".join(GROUPS))
    a = ap.parse_args()
    d = Device(a.serial)
    t = PointerTest(d)
    abi = d.prop("ro.product.cpu.abi")
    print(f"device: {d.prop('ro.product.model')} (API {t.sdk}, {abi})", flush=True)
    apk = Path(a.apk) if a.apk else ROOT / "build" / "android" / f"inputtest-{abi}-debug.apk"
    if a.apk or apk.is_file():
        if not apk.is_file():
            sys.exit(f"no APK {apk} (build it: python build_rs.py app inputtest --target android --android-abi {abi})")
        print(d.run("install", "-r", str(apk), timeout=300).strip().splitlines()[-1], flush=True)
    only = set(a.only.split(",")) if a.only else set(GROUPS)
    d.sh("input", "keyevent", "KEYCODE_WAKEUP")
    m = Mouse(d)
    try:
        for name in GROUPS:
            if name in only:
                print(name, flush=True)
                t.start()       # (each group on its own; the list of passes is not endless)
                getattr(t, name)(m)
    finally:
        m.close()
        d.sh("am", "force-stop", PKG)
        d.sh("rm", "-f", "/data/local/tmp/jfgui_keys_ui.xml")
    print(f"android_pointer: {t.checks} checks passed, {len(t.failures)} failed" + (f", {len(t.skips)} skipped" if t.skips else ""), flush=True)
    for f in t.failures:
        print(f"  FAIL {f}", flush=True)
    return 1 if t.failures else 0


if __name__ == "__main__":
    sys.exit(main())

"""Android: Back and the free size of a window (targetSdk 36; android/GallerySystem.java, BackCallback).

    python apps/androidGallery/tests/android_back.py [--serial SERIAL] [--apk PATH] [--package ID] [--no-resize]

Starts the gallery (a debug build: jfgui_* extras and run-as) with jfgui_SELFTEST=sensors, which writes
the page to data://sensors-state.txt, and works Back as a user would:
- on a page the app takes Back (plat::back_trap): API 33+ through an OnBackInvokedCallback (the
  system's log: the window's callback has priority 0), before through onBackPressed; the start page comes, the
  app stays, and the callback is the system's own again; Back on the start page leaves the app;
- the back gesture from the edge does the same; on the start page the system shows its preview of what
  lies behind while the finger is down (API 35+: pictures compared), and a gesture taken back leaves the
  app where it is;
- the open keyboard closes first, the page stays; then the field gives up the focus (Esc), then the page goes;
- an activity made anew ("don't keep activities") has its callback again.
The free size (skipped with --no-resize): tablets of 800 and 600 dp upright and on their side, a narrow
strip as in a split screen: the window fills the display, the page and the process stay.  API 36+: a
wish for a fixed orientation (jfgui_TEST_LANDSCAPE) means nothing from 600 dp on.
Everything it changes is put back at the end: navigation mode, size, density, rotation, settings.
Exit code 0 when everything passes.
"""
import argparse
import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ET
from pathlib import Path

from android_sensors import Device, ROOT

GESTURAL = "com.android.internal.systemui.navbar.gestural"
DUMP = "/data/local/tmp/jfgui_back_ui.xml"
STATE = "files/fs/data/androidGallery/sensors-state.txt"


class Test:
    def __init__(self, d, pkg):
        self.d, self.pkg = d, pkg
        self.sdk = int(d.prop("ro.build.version.sdk") or "0")
        self.checks, self.failures = 0, []

    def ok(self, cond, what):
        print(f"  {'ok  ' if cond else 'FAIL'} {what}", flush=True)
        if cond:
            self.checks += 1
        else:
            self.failures.append(what)
        return cond

    # ------------------------------------------------------------ the app and the system, as seen from outside
    def page(self):
        m = re.search(r"^page=(\w+)", self.d.run("shell", "run-as", self.pkg, "cat", STATE, check=False), re.M)
        return m.group(1).lower() if m else ""

    def until(self, pred, timeout=10.0):
        end = time.time() + timeout
        while True:
            if pred():
                return True
            if time.time() > end:
                return False
            time.sleep(0.2)

    def foreground(self):
        return any("mCurrentFocus" in line and f"{self.pkg}/" in line for line in self.d.sh("dumpsys", "window").splitlines())

    def pid(self):
        return self.d.sh("pidof", self.pkg).strip()

    def callback(self):
        """the priority of the back callback of the app's window: 0 the app's, -1 the system's; None: the log
        (CoreBackPreview; `dumpsys` does not say it) has no line"""
        log = self.d.run("logcat", "-d", "-s", "CoreBackPreview:D", check=False)
        found = re.findall(re.escape(self.pkg) + r"/\S+}: Setting back callback .*?mPriority=(-?\d+)", log)
        return int(found[-1]) if found else None

    def back(self):
        self.d.sh("input", "keyevent", "KEYCODE_BACK")

    def start(self, page, *extra):
        self.d.sh("input", "keyevent", "KEYCODE_WAKEUP")
        self.d.sh("wm", "dismiss-keyguard")
        self.d.sh("am", "force-stop", self.pkg)
        self.d.run("logcat", "-c", check=False)
        self.d.run("shell", "run-as", self.pkg, "rm", "-f", STATE, check=False)
        self.launch("--es", "jfgui_LANG", "de", "--es", "jfgui_SELFTEST", "sensors", "--es", "jfgui_PAGE", page, *extra)
        if not self.until(lambda: self.page() == (page or "home") and self.foreground(), 40):
            raise RuntimeError(f"the gallery did not open the page {page or 'home'} (a debug APK?): {self.page()!r}")

    def launch(self, *extra):
        self.d.sh("am", "start", "-W", "-a", "android.intent.action.MAIN", "-c", "android.intent.category.LAUNCHER",
                  "-n", f"{self.pkg}/org.jflib.gallery.GalleryActivity", *extra, timeout=60)

    def nodes(self):
        self.d.sh("uiautomator", "dump", DUMP, timeout=60)
        xml = self.d.run("exec-out", "cat", DUMP, check=False)
        try:
            return list(ET.fromstring(xml[xml.find("<?xml"):xml.rfind(">") + 1]).iter("node"))
        except ET.ParseError:
            return []

    def bounds(self, node):
        return tuple(map(int, re.findall(r"-?\d+", node.get("bounds", "[0,0][0,0]"))))

    def display(self):
        """(width, height) of the display as the apps see it now"""
        m = re.search(r"\bcur=(\d+)x(\d+)", self.d.sh("dumpsys", "window", "displays"))
        return int(m.group(1)), int(m.group(2))

    def shot(self):
        """the screen as (width, height, RGBA bytes)"""
        raw = subprocess.run(self.d.adb + ["exec-out", "screencap"], capture_output=True, timeout=60).stdout
        w, h = int.from_bytes(raw[0:4], "little"), int.from_bytes(raw[4:8], "little")
        return w, h, raw[len(raw) - w * h * 4:]

    # ------------------------------------------------------------ Back
    def back_key(self):
        print("the back key", flush=True)
        self.start("level")
        if self.sdk >= 33:
            self.ok(self.callback() == 0, f"on a page the window's callback is the app's (priority {self.callback()})")
        self.back()
        self.ok(self.until(lambda: self.page() == "home") and self.foreground(), "Back on a page: the start page, the app stays")
        if self.sdk >= 33:
            self.ok(self.until(lambda: self.callback() == -1, 3), f"there the callback is the system's (priority {self.callback()})")
        self.back()
        self.ok(self.until(lambda: not self.foreground()), "Back on the start page leaves the app")
        self.launch()
        self.ok(self.until(self.foreground), "started again, the app is there")

    def keyboard(self):
        print("the keyboard", flush=True)
        self.d.sh("settings", "put", "secure", "show_ime_with_hard_keyboard", "1")
        self.start("texts")
        shown = lambda: "mInputShown=true" in self.d.sh("dumpsys", "input_method")
        fields = [n for n in self.nodes() if n.get("class") == "android.widget.EditText"]
        if not self.ok(bool(fields), "the page has a text field"):
            return
        x0, y0, x1, y1 = self.bounds(fields[0])
        self.d.sh("input", "tap", str((x0 + x1) // 2), str((y0 + y1) // 2))
        if not self.ok(self.until(shown), "a tap in it opens the keyboard"):
            return
        self.back()
        self.ok(self.until(lambda: not shown()), "Back closes the keyboard")
        time.sleep(0.5)
        self.ok(self.page() == "texts" and self.foreground(), "the page stays")
        # (Esc: the field gives up the focus first)
        self.back()
        if not self.until(lambda: self.page() == "home", 1.5):
            self.back()
        self.ok(self.until(lambda: self.page() == "home") and self.foreground(), "then Back leads to the start page")

    def gesture(self):
        print("the back gesture", flush=True)
        if self.sdk < 29:
            return
        self.d.sh("cmd", "overlay", "enable-exclusive", "--category", GESTURAL)
        if not self.ok(self.until(lambda: self.d.sh("settings", "get", "secure", "navigation_mode").strip() == "2"), "gestures instead of buttons"):
            return
        time.sleep(1.5)
        self.start("level")
        w, h = self.display()
        y = str(h // 2)
        self.d.sh("input", "swipe", "2", y, str(w // 2), y, "250")
        self.ok(self.until(lambda: self.page() == "home") and self.foreground(), "the gesture on a page: the start page, the app stays")
        time.sleep(1)
        # the finger stays down: the system's preview, then taken back
        before = self.shot()
        move = lambda kind, x: self.d.sh("input", "motionevent", kind, str(x), y)
        move("DOWN", 2)
        for i in range(1, 9):
            move("MOVE", 2 + i * w // 16)
        time.sleep(0.8)
        held = self.shot()
        for i in range(8, -1, -1):
            move("MOVE", 2 + i * w // 16)
        move("UP", 2)
        time.sleep(1)
        after = self.shot()
        if self.sdk >= 35:
            part = differing(before, held)
            self.ok(part > 0.05, f"the held gesture on the start page shows the system's preview ({part:.0%} of the screen changed)")
        self.ok(self.foreground() and self.page() == "home", "taken back: the app stays")
        self.ok(differing(before, after) < 0.02, f"and looks as before ({differing(before, after):.1%} differ)")
        self.d.sh("input", "swipe", "2", y, str(w // 2), y, "250")
        self.ok(self.until(lambda: not self.foreground()), "the whole gesture leaves the app")

    def made_anew(self):
        print("an activity made anew", flush=True)
        self.d.sh("settings", "put", "global", "always_finish_activities", "1")
        self.start("level")
        pid = self.pid()
        self.d.sh("input", "keyevent", "KEYCODE_HOME")
        self.until(lambda: not self.foreground())
        time.sleep(1.5)
        self.launch()
        self.ok(self.until(self.foreground) and self.pid() == pid, "away and back in the same process")
        time.sleep(0.5)
        page = self.page()
        self.ok(page == "level", f"the page is still open ({page})")
        if self.sdk >= 33:
            self.ok(self.until(lambda: self.callback() == 0, 3), f"its callback is there again (priority {self.callback()})")
        self.back()
        self.ok(self.until(lambda: self.page() == "home") and self.foreground(), "Back: the start page, the app stays")

    # ------------------------------------------------------------ a free size
    def fills(self, what):
        def view():
            for n in self.nodes():
                if n.get("package") == self.pkg:
                    return self.bounds(n)
            return (0, 0, 0, 0)
        got = [None, None]

        def full():
            got[0], got[1] = view(), self.display()
            return got[0] == (0, 0) + got[1]
        good = self.until(full, 12)
        self.ok(good, f"{what}: the window fills the display ({got[0]} of {got[1]})")

    def resize(self):
        print("a free size", flush=True)
        self.start("level")
        pid = self.pid()
        self.d.sh("settings", "put", "system", "accelerometer_rotation", "0")
        for name, size, density in (("a tablet, 800 dp", "1600x2560", 320), ("a small tablet, 600 dp", "1200x1920", 320),
                                    ("a narrow strip, 320 dp", "640x1920", 320)):
            self.d.sh("wm", "size", size)
            self.d.sh("wm", "density", str(density))
            for turn in ("0", "1"):
                self.d.sh("settings", "put", "system", "user_rotation", turn)
                self.until(lambda: (self.display()[0] > self.display()[1]) == (turn == "1"), 8)
                self.fills(f"{name}{', on its side' if turn == '1' else ''}")
        self.ok(self.pid() == pid and self.page() == "level", "the process and the page stayed")
        self.back()
        self.ok(self.until(lambda: self.page() == "home") and self.foreground(), "Back works after it")
        # a wish for a fixed orientation: kept on a phone, from 600 dp on only before API 36
        self.d.sh("settings", "put", "system", "user_rotation", "0")
        self.d.sh("wm", "size", "1600x2560")
        self.start("level", "--es", "jfgui_TEST_LANDSCAPE", "1")
        time.sleep(1.5)
        w, h = self.display()
        if self.sdk >= 36:
            self.ok(w < h, f"API {self.sdk}: the wish for landscape means nothing at 800 dp ({w}x{h})")
        else:
            self.ok(w > h, f"API {self.sdk}: the wish for landscape is still kept at 800 dp ({w}x{h})")
        self.fills("with the wish")


def differing(a, b):
    """the part of the screen that differs clearly (a grid of points, without the bars at the top and the bottom)"""
    if a[:2] != b[:2]:
        return 1.0
    w, h = a[:2]
    n = bad = 0
    for y in range(h // 12, h - h // 12, 8):
        for x in range(4, w, 8):
            i = (y * w + x) * 4
            n += 1
            bad += max(abs(a[2][i + k] - b[2][i + k]) for k in range(3)) > 16
    return bad / n


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--serial", help="adb device (default: the only one)")
    ap.add_argument("--apk", help="install this APK first (default: build/android/androidGallery-<abi>-debug.apk if it exists)")
    ap.add_argument("--package", default="org.jflib.gallery", help="the app's id (a build with jfgui_ANDROID_PACKAGE)")
    ap.add_argument("--only", help="these groups alone: key,keyboard,gesture,anew,resize")
    ap.add_argument("--no-resize", action="store_true", help="leave the display's size alone")
    a = ap.parse_args()
    d = Device(a.serial)
    t = Test(d, a.package)
    abi = d.prop("ro.product.cpu.abi")
    print(f"device: {d.prop('ro.product.model')} (API {t.sdk}, {abi})", flush=True)
    apk = Path(a.apk) if a.apk else ROOT / "build" / "android" / f"androidGallery-{abi}-debug.apk"
    if a.apk or apk.is_file():
        print(d.run("install", "-r", str(apk), timeout=300).strip().splitlines()[-1], flush=True)
    keys = [("secure", "show_ime_with_hard_keyboard"), ("global", "always_finish_activities"),
            ("system", "accelerometer_rotation"), ("system", "user_rotation")]
    saved = {k: d.sh("settings", "get", *k).strip() for k in keys}
    mode = d.sh("settings", "get", "secure", "navigation_mode").strip()
    size = re.search(r"Override size: (\S+)", d.sh("wm", "size"))
    density = re.search(r"Override density: (\S+)", d.sh("wm", "density"))
    groups = {"key": t.back_key, "keyboard": t.keyboard, "gesture": t.gesture, "anew": t.made_anew, "resize": t.resize}
    names = a.only.split(",") if a.only else [g for g in groups if not (a.no_resize and g == "resize")]
    try:
        m = re.search(r"targetSdk=(\d+)", d.sh("dumpsys", "package", a.package))
        t.ok(m is not None and int(m.group(1)) >= 36, f"the installed app targets API {m.group(1) if m else '?'}")
        for name in names:
            try:
                groups[name]()
            except RuntimeError as e:
                t.ok(False, f"{name}: {e}")
            finally:
                d.sh("settings", "put", "global", "always_finish_activities", "0")
    except KeyboardInterrupt:
        t.failures.append("interrupted")
    finally:
        d.sh("am", "force-stop", a.package)
        for (space, key), was in saved.items():
            d.sh("settings", *(("delete", space, key) if was == "null" else ("put", space, key, was)))
        if d.sh("settings", "get", "secure", "navigation_mode").strip() != mode:
            d.sh("cmd", "overlay", "disable", GESTURAL)
            d.sh("cmd", "overlay", "enable-exclusive", "--category", "com.android.internal.systemui.navbar." + {"0": "threebutton", "1": "twobutton"}.get(mode, "gestural"))
        if "resize" in names:
            d.sh("wm", "size", size.group(1) if size else "reset")
            d.sh("wm", "density", density.group(1) if density else "reset")
        d.sh("rm", "-f", DUMP)
    print(f"android_back: {t.checks} checks passed, {len(t.failures)} failed")
    for f in t.failures:
        print(f"  FAILED: {f}")
    return 1 if t.failures else 0


if __name__ == "__main__":
    sys.exit(main())

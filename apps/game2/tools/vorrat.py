#!/usr/bin/env python3
"""vorrat.py -- the cache and the processes of the bake (welt.py, before wave 5, S33): no command of its own.

  Vorrat    results of runs, each under what it depends on: the stage's mark in the program (modeltool --stufen-kennung), the
            parameters, the data it was given, and every file it read with its content.  Which files a run reads is known only
            after it ran: the run says so itself (modeltool --gelesen), the entry keeps the list, and a later run takes the
            entry when every file of the list still has the content it had.  (That is enough: a script that reads the same gives
            the same, so it would open the same files again.)  Several results of one run live side by side, so a change and
            its undoing both find theirs.
  Laeufe    processes side by side at a low priority, the most urgent one first, no more than the memory holds; one that fails,
            or Ctrl+C, ends all of them, and none outlives this program
"""
import ctypes
import hashlib
import os
import re
import shutil
import subprocess
import sys
import threading
import time
from pathlib import Path


def umbenennen(von, nach):
    """os.replace that waits a moment for who still has the file open: on Windows a virus scanner or the indexer looks into a file
    the instant it is written, and renaming it fails until it is done (up to ten seconds here, then the error)"""
    for k in range(40):
        try:
            return os.replace(von, nach)
        except PermissionError:
            if sys.platform != "win32" or k == 39:
                raise
            time.sleep(min(0.05 * (k + 1), 0.3))

WIN = sys.platform == "win32"


class Abbruch(Exception):
    """a run failed or the bake was stopped: what to say"""


# ---------------------------------------------------------------- the cache

def sha(b):
    return hashlib.sha256(b).hexdigest()


def kurz(*teile):
    """a name of 32 hex digits for values in their order"""
    h = hashlib.blake2b(digest_size=16)
    for t in teile:
        b = str(t).encode("utf-8")
        h.update(len(b).to_bytes(8, "little") + b)
    return h.hexdigest()


class Vorrat:
    """a folder of results: STUFE/LAUF/FASSUNG.txt (what the run read, what it gave) with FASSUNG.* beside it.  LAUF: the run
    (its mark, script, parameters, data), FASSUNG: the files it read with their content"""

    def __init__(self, ordner, wurzel):
        self.ordner = Path(ordner)
        self.wurzel = Path(wurzel)
        self._texte = {}
        self._schloss = None
        self._sperre = threading.Lock()
        self.benutzt = set()

    # ---- one bake at a time in a cache
    def oeffnen(self):
        self.ordner.mkdir(parents=True, exist_ok=True)
        f = open(self.ordner / "schloss", "a+")
        try:
            if WIN:
                import msvcrt
                f.seek(0)
                msvcrt.locking(f.fileno(), msvcrt.LK_NBLCK, 1)
            else:
                import fcntl
                fcntl.flock(f.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError:
            raise SystemExit(f"{self.ordner}: hier backt schon ein anderer Lauf von welt.py (ein zweiter nimmt mit --vorrat ORDNER einen eigenen Vorrat)")
        self._schloss = f
        # (what an interrupted bake left half done)
        shutil.rmtree(self.ordner / "arbeit", ignore_errors=True)
        (self.ordner / "arbeit").mkdir(exist_ok=True)

    def schliessen(self):
        if self._schloss:
            self._schloss.close()
            self._schloss = None

    def arbeit(self):
        """a new empty folder for a run's files, on the cache's drive (a finished result is renamed into place)"""
        with self._sperre:
            self._n = getattr(self, "_n", 0) + 1
            d = self.ordner / "arbeit" / str(self._n)
        d.mkdir(parents=True)
        return d

    # ---- the files of the content
    def text_sha(self, pfad):
        """the SHA-256 of a text with its line ends as LF (as modeltool --gelesen names it); "-" when there is none"""
        p = Path(pfad)
        if not p.is_absolute():
            p = self.wurzel / p
        k = str(p)
        with self._sperre:
            if k in self._texte:
                return self._texte[k]
        try:
            s = sha(p.read_bytes().replace(b"\r\n", b"\n"))
        except OSError:
            s = "-"
        with self._sperre:
            self._texte[k] = s
        return s

    def rel(self, pfad):
        """a path as the entries name it: relative to the repository, with /"""
        p = str(pfad).replace("\\", "/")
        w = str(self.wurzel).replace("\\", "/").rstrip("/") + "/"
        return p[len(w):] if p.lower().startswith(w.lower()) else p

    # ---- results
    def finden(self, stufe, lauf):
        """the result of a run whose files are all as they were: its lines {name: [values]} and its path without an ending; None"""
        d = self.ordner / stufe / lauf
        if not d.is_dir():
            return None
        for f in sorted(d.glob("*.txt"), key=lambda p: -p.stat().st_mtime_ns):
            z = zeilen(f.read_text(encoding="utf-8"))
            if all(self.text_sha(p) == s for p, s in (m.rsplit(" ", 1) for m in z.get("modul", []))):
                ort = f.with_suffix("")
                with self._sperre:
                    self.benutzt.add(str(ort))
                os.utime(f)
                return z, ort
        return None

    def ablegen(self, stufe, lauf, text, dateien):
        """a finished result: text its lines (the files it read as "modul PFAD SHA"), dateien {ending: path}; the .txt last, so an
        entry that has one is whole"""
        z = zeilen(text)
        fassung = kurz(*z.get("modul", []))
        d = self.ordner / stufe / lauf
        d.mkdir(parents=True, exist_ok=True)
        ort = d / fassung
        for endung, p in dateien.items():
            ziel = d / (fassung + endung)
            if ziel.is_dir():
                shutil.rmtree(ziel)
            umbenennen(p, ziel)
        neu = d / (fassung + ".neu")
        neu.write_text(text, encoding="utf-8", newline="\n")
        umbenennen(neu, d / (fassung + ".txt"))
        with self._sperre:
            self.benutzt.add(str(ort))
        return z, ort

    def groesse(self):
        return sum(p.stat().st_size for p in self.ordner.rglob("*") if p.is_file())

    def aufraeumen(self, grenze):
        """the cache at most `grenze` bytes: the results no run of this bake used go, the ones not used for longest first -> bytes
        freed"""
        faelle = []
        summe = 0
        for t in self.ordner.glob("*/*/*.txt"):
            ort = t.with_suffix("")
            teile = [p for p in t.parent.glob(ort.name + ".*")]
            n = sum(sum(q.stat().st_size for q in p.rglob("*") if q.is_file()) if p.is_dir() else p.stat().st_size for p in teile)
            summe += n
            faelle.append((t.stat().st_mtime_ns, str(ort), teile, n))
        frei = 0
        for _, ort, teile, n in sorted(faelle):
            if summe - frei <= grenze:
                break
            if ort in self.benutzt:
                continue
            # (the .txt first: what is left without one is no entry)
            for p in sorted(teile, key=lambda p: p.suffix != ".txt"):
                shutil.rmtree(p) if p.is_dir() else p.unlink()
            frei += n
        return frei


def zeilen(text):
    """"name rest" lines -> {name: [rest, ..]}"""
    z = {}
    for l in text.splitlines():
        n, _, r = l.partition(" ")
        if n:
            z.setdefault(n, []).append(r)
    return z


# ---------------------------------------------------------------- the machine

def speicher():
    """(free, all) bytes of memory"""
    if WIN:
        class S(ctypes.Structure):
            _fields_ = [("n", ctypes.c_ulong), ("last", ctypes.c_ulong)] + [(x, ctypes.c_ulonglong) for x in ("alles", "frei", "p1", "p2", "v1", "v2", "e")]
        s = S()
        s.n = ctypes.sizeof(S)
        ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(s))
        return s.frei, s.alles
    z = {l.split(":")[0]: int(l.split()[1]) * 1024 for l in open("/proc/meminfo") if ":" in l}
    return z.get("MemAvailable", z.get("MemFree", 0)), z.get("MemTotal", 0)


def kerne():
    """(cores, threads): where the cores are not known, half the threads"""
    n = os.cpu_count() or 4
    return max(1, n // 2), n


class _Tod:
    """the processes of this bake die with it: a job object that ends them when its last handle closes (Windows); elsewhere the
    kernel's signal at the parent's death, set in the child (Laeufe.lauf)"""

    def __init__(self):
        self.job = None
        if not WIN:
            return
        k = ctypes.windll.kernel32
        k.CreateJobObjectW.restype = ctypes.c_void_p
        k.SetInformationJobObject.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_void_p, ctypes.c_ulong]
        k.AssignProcessToJobObject.argtypes = [ctypes.c_void_p, ctypes.c_void_p]

        class Basis(ctypes.Structure):
            _fields_ = [("a", ctypes.c_int64), ("b", ctypes.c_int64), ("flags", ctypes.c_uint32), ("c", ctypes.c_size_t), ("d", ctypes.c_size_t), ("e", ctypes.c_uint32),
                        ("f", ctypes.c_size_t), ("g", ctypes.c_uint32), ("h", ctypes.c_uint32)]

        class Mehr(ctypes.Structure):
            _fields_ = [("basis", Basis), ("io", ctypes.c_uint64 * 6), ("m", ctypes.c_size_t * 4)]
        job = k.CreateJobObjectW(None, None)
        m = Mehr()
        m.basis.flags = 0x2000  # JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        if job and k.SetInformationJobObject(job, 9, ctypes.byref(m), ctypes.sizeof(m)):
            self.job = job

    def dazu(self, p):
        if self.job:
            ctypes.windll.kernel32.AssignProcessToJobObject(self.job, int(p._handle))


def _bedarf(p):
    """(CPU seconds, the most memory) of a finished process, where the system says"""
    if WIN:
        class M(ctypes.Structure):
            _fields_ = [("n", ctypes.c_ulong), ("f", ctypes.c_ulong)] + [(x, ctypes.c_size_t) for x in ("pws", "ws", "a", "b", "c", "d", "pf", "ppf")]
        m = M()
        m.n = ctypes.sizeof(M)
        h = ctypes.c_void_p(int(p._handle))
        psapi = ctypes.windll.psapi
        psapi.GetProcessMemoryInfo.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_ulong]
        ok = psapi.GetProcessMemoryInfo(h, ctypes.byref(m), m.n)
        t = [ctypes.c_uint64() for _ in range(4)]
        k = ctypes.windll.kernel32
        k.GetProcessTimes.argtypes = [ctypes.c_void_p] + [ctypes.c_void_p] * 4
        k.GetProcessTimes(h, *[ctypes.byref(x) for x in t])
        return (t[2].value + t[3].value) / 1e7, (m.ppf if ok else 0)
    return 0.0, 0


class Laeufe:
    """runs of a program side by side.  Every thread that wants one calls lauf(): it waits for its turn (the highest rang first)
    and for the memory, runs, and gives the output; a run that fails raises Abbruch there and stops the others"""

    def __init__(self, zugleich, cwd):
        self.zugleich = zugleich
        self.cwd = cwd
        # every run's command, output, time and memory
        self.protokoll = []
        self.cv = threading.Condition()
        self.warten = []
        self.leben = {}
        self.belegt = 0
        self.halt = None
        self.n = 0
        # at a low priority: whoever works at the machine does not notice (welt.py --zuegig: as any other program, where others keep
        # all its cores busy)
        self.leise = True
        self.tod = _Tod()
        # the memory the runs may take together: what is free now, less what the rest of the machine may want
        frei, alles = speicher()
        self.platz = max(2 << 30, int(frei - min(3 << 30, alles // 8)))
        self.cpu = 0.0
        self.hoch = {}

    def stopp(self, grund):
        """no new runs, the living ones ended"""
        with self.cv:
            if self.halt is None:
                self.halt = grund
            for p in list(self.leben):
                try:
                    p.kill()
                except OSError:
                    pass
            self.cv.notify_all()

    def lauf(self, args, rang=0.0, braucht=1 << 30, art="", noch=3):
        args = [str(a) for a in args]
        with self.cv:
            self.n += 1
            ich = (-rang, self.n)
            self.warten.append(ich)
            while True:
                if self.halt is not None:
                    self.warten.remove(ich)
                    raise Abbruch(self.halt)
                # (the first in the order goes; alone it goes whatever it needs)
                if min(self.warten) == ich and (not self.leben or (len(self.leben) < self.zugleich and self.belegt + braucht <= self.platz)):
                    break
                self.cv.wait()
            self.warten.remove(ich)
            self.belegt += braucht
            t0 = time.time()
            extra = {}
            if WIN:
                extra["creationflags"] = 0x00004000 if self.leise else 0  # BELOW_NORMAL_PRIORITY_CLASS
            else:
                def unten():
                    os.nice(10 if self.leise else 0)
                    try:
                        ctypes.CDLL(None).prctl(1, 9)  # PR_SET_PDEATHSIG, SIGKILL
                    except (OSError, AttributeError):
                        pass
                extra["preexec_fn"] = unten
            try:
                p = subprocess.Popen(args, cwd=self.cwd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, **extra)
            except OSError as e:
                self.belegt -= braucht
                self.cv.notify_all()
                raise Abbruch(f"{args[0]}: {e}")
            self.leben[p] = braucht
            self.tod.dazu(p)
            self.cv.notify_all()
        out = p.stdout.read().decode("utf-8", errors="replace")
        p.wait()
        cpu, hoch = _bedarf(p)
        with self.cv:
            del self.leben[p]
            self.belegt -= braucht
            self.cpu += cpu
            if art:
                self.hoch[art] = max(self.hoch.get(art, 0), hoch)
            self.protokoll.append(f"$ {' '.join(args)}\n{out}  ({time.time() - t0:.1f} s, CPU {cpu:.1f} s, Speicher {hoch / 1e9:.2f} GB)\n")
            self.cv.notify_all()
            halt = self.halt
        if halt is not None:
            raise Abbruch(halt)
        # (as with umbenennen: what another run wrote a moment ago is open in a virus scanner, and modeltool cannot read it; once more)
        if p.returncode != 0 and WIN and noch > 0 and " nicht lesen" in out:
            time.sleep(0.7)
            return self.lauf(args, rang, braucht, art, noch - 1)
        if p.returncode != 0:
            g = f"fehlgeschlagen ({p.returncode}): {' '.join(args)}\n{out.rstrip()}"
            self.stopp(g)
            raise Abbruch(g)
        return out, time.time() - t0, cpu, hoch


def nebeneinander(laeufe, aufgaben):
    """the functions, each in a thread of its own (they wait for their turn in Laeufe.lauf), until all are done -> their results in
    their order; the first error, or Ctrl+C, ends every run and is raised here"""
    ergebnis = [None] * len(aufgaben)
    fehler = []

    def arbeit(k, f):
        try:
            ergebnis[k] = f()
        except Abbruch as e:
            fehler.append(str(e))
            laeufe.stopp(str(e))
        except BaseException as e:  # (a fault of this program: said, not swallowed)
            import traceback
            fehler.append(traceback.format_exc())
            laeufe.stopp(repr(e))

    faeden = [threading.Thread(target=arbeit, args=(k, f), daemon=True) for k, f in enumerate(aufgaben)]
    try:
        for t in faeden:
            t.start()
        for t in faeden:
            while t.is_alive():
                t.join(0.2)
    except KeyboardInterrupt:
        laeufe.stopp("abgebrochen (Strg+C)")
        for t in faeden:
            t.join(10)
        raise Abbruch("abgebrochen (Strg+C): was fertig war, liegt im Vorrat, der nächste Lauf macht dort weiter")
    if fehler:
        raise Abbruch(fehler[0])
    return ergebnis


def zahlen(muster, text):
    """the whole numbers of the first match's groups, or None"""
    m = re.search(muster, text)
    return [int(g) for g in m.groups()] if m else None

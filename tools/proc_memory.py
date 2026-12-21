"""What a Windows process holds in memory, sampled from outside while it runs (docs/ENGINE_LEISTUNG.md, "Im Speicher").

    python -u tools/proc_memory.py [--every S] [--csv FILE] [--quiet] -- PROGRAM ARGS ...
    python -u tools/proc_memory.py --pid PID [--every S] [--csv FILE]

Starts PROGRAM (or watches PID) and samples every S seconds (default 0.5):

  ws         working set (bytes in RAM)
  private    private bytes: the process's commit charge (what Task Manager calls "commit size")
  va_rw      private committed pages in the address space that are plain read/write (the program's heap, the driver's own
             heap, stacks)
  va_wc      private committed pages that are write-combined (GPU memory mapped into the process: staging, upload rings)
  va_other   the other private committed pages (read-only, guard, uncached)
  mapped     committed pages of mapped sections (shared memory, files), image = pages of loaded DLLs and the exe
  unmapped   private minus all private committed pages of the address space: commit the process is charged for without a
             page of it being mapped -- on Windows the backing store the video memory manager reserves for the process's GPU
             allocations (so that it can page them out)
  gpu_ded    GPU memory of the process in dedicated (VRAM) memory, from the counters "GPU Process Memory" (all adapters)
  gpu_shared GPU memory of the process in shared (system) memory
  gpu_commit GPU memory the process has committed (the video memory manager's count)

Every line PROGRAM prints is echoed with the time and the last sample, so the phases a program prints line up with its memory;
at the end the largest value of each column.  Only processes this tool started or a PID one names; nothing is changed in them
(read access: PROCESS_QUERY_INFORMATION | PROCESS_VM_READ).  Windows only.
"""

import argparse
import ctypes
import ctypes.wintypes as wt
import subprocess
import sys
import threading
import time

k32 = ctypes.WinDLL("kernel32", use_last_error=True)
psapi = ctypes.WinDLL("psapi", use_last_error=True)
pdh = ctypes.WinDLL("pdh")

PROCESS_QUERY_INFORMATION = 0x0400
PROCESS_VM_READ = 0x0010
MEM_COMMIT = 0x1000
MEM_PRIVATE = 0x20000
MEM_MAPPED = 0x40000
MEM_IMAGE = 0x1000000
PAGE_WRITECOMBINE = 0x400
PAGE_READWRITE = 0x04
PAGE_NOACCESS = 0x01


class MEMORY_BASIC_INFORMATION(ctypes.Structure):
    _fields_ = [("BaseAddress", ctypes.c_void_p), ("AllocationBase", ctypes.c_void_p), ("AllocationProtect", wt.DWORD),
                ("PartitionId", wt.WORD), ("RegionSize", ctypes.c_size_t), ("State", wt.DWORD), ("Protect", wt.DWORD),
                ("Type", wt.DWORD)]


class PROCESS_MEMORY_COUNTERS_EX(ctypes.Structure):
    _fields_ = [("cb", wt.DWORD), ("PageFaultCount", wt.DWORD), ("PeakWorkingSetSize", ctypes.c_size_t),
                ("WorkingSetSize", ctypes.c_size_t), ("QuotaPeakPagedPoolUsage", ctypes.c_size_t),
                ("QuotaPagedPoolUsage", ctypes.c_size_t), ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t),
                ("QuotaNonPagedPoolUsage", ctypes.c_size_t), ("PagefileUsage", ctypes.c_size_t),
                ("PeakPagefileUsage", ctypes.c_size_t), ("PrivateUsage", ctypes.c_size_t)]


k32.OpenProcess.restype = wt.HANDLE
k32.OpenProcess.argtypes = [wt.DWORD, wt.BOOL, wt.DWORD]
k32.VirtualQueryEx.restype = ctypes.c_size_t
k32.VirtualQueryEx.argtypes = [wt.HANDLE, ctypes.c_void_p, ctypes.POINTER(MEMORY_BASIC_INFORMATION), ctypes.c_size_t]
psapi.GetProcessMemoryInfo.argtypes = [wt.HANDLE, ctypes.POINTER(PROCESS_MEMORY_COUNTERS_EX), wt.DWORD]

COLS = ["ws", "private", "va_rw", "va_wc", "va_other", "mapped", "image", "unmapped", "gpu_ded", "gpu_shared", "gpu_commit"]


def address_space(h):
    """committed bytes of the address space by kind"""
    out = {"va_rw": 0, "va_wc": 0, "va_other": 0, "mapped": 0, "image": 0}
    mbi = MEMORY_BASIC_INFORMATION()
    addr = 0
    top = 1 << 47
    while addr < top:
        if k32.VirtualQueryEx(h, ctypes.c_void_p(addr), ctypes.byref(mbi), ctypes.sizeof(mbi)) == 0:
            break
        size = mbi.RegionSize
        if mbi.State == MEM_COMMIT:
            if mbi.Type == MEM_PRIVATE:
                if mbi.Protect & PAGE_WRITECOMBINE:
                    out["va_wc"] += size
                elif mbi.Protect & 0xff == PAGE_READWRITE:
                    out["va_rw"] += size
                else:
                    out["va_other"] += size
            elif mbi.Type == MEM_MAPPED:
                out["mapped"] += size
            elif mbi.Type == MEM_IMAGE:
                out["image"] += size
        addr = (mbi.BaseAddress or 0) + size
    return out


class GpuCounters:
    """the counters "GPU Process Memory" of one process (instances pid_<pid>_luid_..., one per adapter and kind)"""

    NAMES = {"gpu_ded": "Dedicated Usage", "gpu_shared": "Shared Usage", "gpu_commit": "Total Committed"}

    def __init__(self, pid):
        self.pid = pid
        self.q = wt.HANDLE()
        self.counters = []
        if pdh.PdhOpenQueryW(None, 0, ctypes.byref(self.q)) != 0:
            self.q = None
            return
        for col, name in self.NAMES.items():
            for path in self.expand(f"\\GPU Process Memory(pid_{pid}_*)\\{name}"):
                c = wt.HANDLE()
                if pdh.PdhAddEnglishCounterW(self.q, path, 0, ctypes.byref(c)) == 0:
                    self.counters.append((col, c))

    @staticmethod
    def expand(wild):
        n = wt.DWORD(0)
        pdh.PdhExpandWildCardPathW(None, wild, None, ctypes.byref(n), 0)
        if n.value == 0:
            return []
        buf = ctypes.create_unicode_buffer(n.value)
        if pdh.PdhExpandWildCardPathW(None, wild, buf, ctypes.byref(n), 0) != 0:
            return []
        return [p for p in ctypes.wstring_at(ctypes.addressof(buf), n.value).split("\0") if p]

    def read(self):
        out = {k: 0 for k in self.NAMES}
        if not self.q or not self.counters:
            return out
        pdh.PdhCollectQueryData(self.q)

        class FMT(ctypes.Structure):
            _fields_ = [("CStatus", wt.DWORD), ("pad", wt.DWORD), ("largeValue", ctypes.c_longlong)]

        for col, c in self.counters:
            v = FMT()
            if pdh.PdhGetFormattedCounterValue(c, 0x400, None, ctypes.byref(v)) == 0:  # PDH_FMT_LARGE
                out[col] += v.largeValue
        return out


class Probe:
    def __init__(self, pid):
        self.pid = pid
        self.h = k32.OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, False, pid)
        if not self.h:
            raise SystemExit(f"proc_memory: cannot open process {pid} ({ctypes.get_last_error()})")
        self.gpu = None
        self.gpu_tries = 0

    def sample(self):
        pmc = PROCESS_MEMORY_COUNTERS_EX()
        pmc.cb = ctypes.sizeof(pmc)
        if not psapi.GetProcessMemoryInfo(self.h, ctypes.byref(pmc), pmc.cb):
            return None
        s = {"ws": pmc.WorkingSetSize, "private": pmc.PrivateUsage}
        s.update(address_space(self.h))
        s["unmapped"] = s["private"] - s["va_rw"] - s["va_wc"] - s["va_other"]
        # (the GPU counters' instances appear once the process has a device: look again until they are there)
        if (self.gpu is None or not self.gpu.counters) and self.gpu_tries < 400:
            self.gpu_tries += 1
            self.gpu = GpuCounters(self.pid)
        s.update(self.gpu.read() if self.gpu else {k: 0 for k in GpuCounters.NAMES})
        return s


def mb(x):
    return f"{x / 1e6:7.0f}"


def line(s):
    return " ".join(f"{c}={mb(s[c]).strip()}" for c in COLS)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--pid", type=int)
    ap.add_argument("--every", type=float, default=0.5)
    ap.add_argument("--csv")
    ap.add_argument("--quiet", action="store_true", help="echo only the program's lines that start with two spaces or '#'")
    ap.add_argument("cmd", nargs=argparse.REMAINDER)
    a = ap.parse_args()
    cmd = a.cmd[1:] if a.cmd and a.cmd[0] == "--" else a.cmd
    proc = None
    if a.pid:
        pid = a.pid
    elif cmd:
        proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, bufsize=1, text=True,
                                encoding="utf-8", errors="replace")
        pid = proc.pid
    else:
        ap.error("a PID or a program")
    probe = Probe(pid)
    t0 = time.time()
    rows = []
    last = {"s": None}
    lock = threading.Lock()
    done = threading.Event()

    def sampler():
        while not done.is_set():
            s = probe.sample()
            if s is None:
                break
            with lock:
                last["s"] = s
                rows.append((time.time() - t0, s))
            done.wait(a.every)

    th = threading.Thread(target=sampler, daemon=True)
    th.start()
    if proc:
        for ln in proc.stdout:
            ln = ln.rstrip("\n")
            # (a fresh sample at each line: the phase it ends)
            s = probe.sample()
            if s is not None:
                with lock:
                    last["s"] = s
                    rows.append((time.time() - t0, s))
            if a.quiet and not (ln.startswith("  ") or ln.startswith("#")):
                continue
            print(f"[{time.time() - t0:7.1f}s] {ln}")
            if s is not None:
                print(f"           {line(s)}")
        proc.wait()
    else:
        try:
            while probe.sample() is not None:
                time.sleep(a.every)
        except KeyboardInterrupt:
            pass
    done.set()
    th.join(timeout=5)
    if a.csv and rows:
        with open(a.csv, "w", encoding="utf-8") as f:
            f.write("t," + ",".join(COLS) + "\n")
            for t, s in rows:
                f.write(f"{t:.2f}," + ",".join(str(s[c]) for c in COLS) + "\n")
    if rows:
        peak = {c: max(s[c] for _, s in rows) for c in COLS}
        print("peak (MB): " + line(peak))
    if proc:
        sys.exit(proc.returncode)


if __name__ == "__main__":
    main()

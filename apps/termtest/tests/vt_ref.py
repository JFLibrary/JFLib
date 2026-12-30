#!/usr/bin/env python3
"""The terminal screen (ui/vt.rs) against tmux, which is a terminal emulator of its own.

    python apps/termtest/tests/vt_ref.py [--seeds N] [--keep DIR]

Two kinds of input, each written to both: what real programs draw (vim, less, top, nano, git, ls,
bash; those installed) on terminals of two sizes, and random sequences of the controls both know.  Then the
screens must have the same characters, colours and attributes and the cursor the same place.  Each
input also goes in small pieces through ours, which must change nothing.  Not part of the suite:
it needs tmux (Linux, macOS) and build/<os>/termtest."""
import argparse, concurrent.futures, fcntl, os, pathlib, pty, random, select, shutil, struct, subprocess, sys, tempfile, termios, time

ROOT = pathlib.Path(__file__).resolve().parents[3]
# random inputs where tmux does something else than xterm (looked at by hand): 60 and 192, the
# cursor behind a full line (tmux keeps it beyond the last column: moving left is one less, a line
# feed wraps once more); 285, repeating a wide character
KNOWN = {60, 192, 285}
EXE = ROOT / "build" / ("mac" if sys.platform == "darwin" else "linux") / "termtest"


def record(argv, cols, rows, keys, cwd):
    """a program on a terminal, keys typed one after the other -> what it wrote before the last pause"""
    pid, fd = pty.fork()
    if pid == 0:
        os.chdir(cwd)
        env = dict(os.environ, TERM="xterm-256color", COLORTERM="truecolor", LC_ALL="C.UTF-8", PS1="$ ", HOME=cwd, PAGER="less", LESS="-R")
        for k in ("TMUX", "TMUX_PANE"):
            env.pop(k, None)
        os.execvpe(argv[0], argv, env)
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("4H", rows, cols, 0, 0))
    out = b""

    def read(quiet):
        nonlocal out
        end = time.time() + 5
        while time.time() < end and select.select([fd], [], [], quiet)[0]:
            try:
                b = os.read(fd, 65536)
            except OSError:
                return
            if not b:
                return
            out += b

    read(0.6)
    for k in keys:
        os.write(fd, k)
        read(0.35)
    os.kill(pid, 9)
    os.waitpid(pid, 0)
    os.close(fd)
    return out


def lines(rnd, rows):
    """lines inserted or deleted inside new margins, then the first column"""
    a = rnd.randint(1, rows - 1)
    b = rnd.randint(a + 1, rows)
    return "\x1b[?6l\x1b[%d;%dr\x1b[%d;3H\x1b[%d%s\r" % (a, b, rnd.randint(a, b), rnd.randint(1, 5), rnd.choice("LM"))


def fuzz(rnd, cols, rows):
    """random controls that tmux and xterm agree on.  They do not on: lines inserted or deleted
    outside the margins (xterm: nothing) and the column after it (xterm: the first), the cursor
    after new margins in origin mode, inserting beyond the last column, the background of a line
    that wrapping scrolled in (xterm: the current one), Backspace in the first column (tmux goes to
    the line before), repeating a character beyond the edge"""
    r = rnd.randint
    n = lambda m: "" if rnd.random() < 0.15 else str(r(1, m))
    words = ["abc", "Hallo Welt", "x" * 7, "grün", "日本", "→", "é", "─┼─", "0123456789" * 3, " ", "e\u0301"]
    # (half a wide character that was erased or overwritten: tmux leaves a gap out of its text)
    wide = rnd.random() < 0.4
    if not wide:
        words.remove("日本")
    out = []
    # tmux fills erased cells with the background like xterm: colours stay on during erasing
    sgr = ["0", "1", "2", "3", "4", "7", "9", "22", "23", "24", "27", "29", "31", "42", "97", "104", "39", "49", "38;5;%d" % r(0, 255), "48;5;%d" % r(16, 255), "38;2;%d;%d;%d" % (r(0, 255), r(0, 255), r(0, 255)), "48;2;1;2;3"]
    nowrap = "\x1b[?7l" if rnd.random() < 0.6 else ""  # with backgrounds, or wrapping
    if nowrap:
        words.remove("e\u0301")  # (tmux puts the mark on the character before the last column)
    else:
        sgr = [x for x in sgr if not (x.startswith(("48", "42", "104", "7")))]
    for _ in range(r(40, 160)):
        out.append(rnd.choice([
            lambda: rnd.choice(words),
            lambda: rnd.choice(words) * r(1, 4),
            lambda: rnd.choice(["\r", "\n", "\r\n", "ab\b", "\t", "\r\n"]),
            lambda: "\x1b[%s;%sH" % (n(rows + 2), n(cols + 2)),
            lambda: "\x1b[%s%s" % (n(9), rnd.choice("ABCDEFGd")),
            lambda: "\x1b[%s%s" % (rnd.choice(["", "0", "1", "2"]), rnd.choice("JKK")),
            lambda: "\x1b[%s%s" % (n(5), rnd.choice("ST" if wide else "P@XST")),
            lambda: lines(rnd, rows),
            lambda: "\x1b[%sm" % ";".join(rnd.choice(sgr) for _ in range(r(1, 3))),
            lambda: "\x1b[%sm" % rnd.choice(sgr),
            lambda: rnd.choice(["\x1bM", "\x1bD", "\x1bE", "\x1b7", "\x1b8"]),
            lambda: "\x1b[?6l\x1b[%d;%dr" % (r(1, rows // 2), r(rows // 2 + 1, rows)),
            lambda: rnd.choice(["\x1b[?6l\x1b[r", "\x1b[?6h", "\x1b[?6l", "\x1b[?7l", nowrap or "\x1b[?7h", nowrap or "\x1b[?7h", "\x1b[1G\x1b[4hneu\x1b[4l"]),
            lambda: rnd.choice(["\x1b(0lqqk\x1b(B", "\x1b)0\x0ex\x0f", "\r\x1b[5Ca\x1b[%db" % r(1, 9)]),
        ])())
    return ("\x1b7" + nowrap + "".join(out)).encode()


def ours(data, cols, rows, tmp, piece=None):
    f = tmp / ("in%d" % threadless())
    f.write_bytes(data)
    a = [str(EXE), "--vt-dump", str(f), str(cols), str(rows)] + ([str(piece)] if piece else [])
    out = subprocess.run(a, capture_output=True, timeout=30, cwd=ROOT).stdout.decode()
    f.unlink()
    cur, answers, screen = out.split("\n", 2)
    return cur, answers, screen


COUNT = [0]


def threadless():
    COUNT[0] += 1
    return COUNT[0] * 100000 + os.getpid() % 100000


def tmux(data, cols, rows, tmp):
    k = threadless()
    f, sock = tmp / ("t%d" % k), tmp / ("s%d" % k)
    f.write_bytes(data)
    t = lambda *a: subprocess.run(["tmux", "-u", "-S", str(sock), "-f", "/dev/null", *a], capture_output=True, timeout=30, env=dict(os.environ, LC_ALL="C.UTF-8", TERM="xterm-256color"))
    done = tmp / ("d%d" % k)
    try:
        # (raw: no line discipline between the bytes and the screen; no answers typed back into it)
        t("new-session", "-d", "-x", str(cols), "-y", str(rows), "stty raw -echo; cat '%s'; touch '%s'; exec sleep 60" % (f, done), ";", "set", "-g", "status", "off")
        end = time.time() + 10
        while not done.exists() and time.time() < end:
            time.sleep(0.01)
        time.sleep(0.12)
        size = t("display-message", "-p", "#{window_width} #{window_height}").stdout.decode().strip()
        if size != "%d %d" % (cols, rows):
            raise RuntimeError("tmux made a window of " + size)
        cur = t("display-message", "-p", "#{cursor_x} #{cursor_y}").stdout.decode().strip()
        cap = t("capture-pane", "-p", "-e", "-N").stdout
    finally:
        t("kill-server")
        f.unlink()
        done.unlink(missing_ok=True)
    return cur, cap


def check(job):
    name, data, cols, rows, tmp, keep = job
    cur, _, screen = ours(data, cols, rows, tmp)
    bad = []
    if (cur, screen) != ours(data, cols, rows, tmp, 3)[::2]:
        bad.append("in pieces of 3 bytes the screen differs")
    tcur, cap = tmux(data, cols, rows, tmp)
    # tmux's rows through our own parser: the same attributes in the same words (they go on from
    # row to row, line drawing characters stand between SO and SI)
    again = b"\r\n".join(cap.rstrip(b"\n").split(b"\n")[:rows]) if cap.strip(b"\n") else b""
    want = ours(b"\x1b[?7l\x1b)0" + again, cols, rows, tmp)[2]
    c, w = screen.split("\n"), want.split("\n")
    # (behind the last column tmux keeps the cursor beyond the edge, xterm on it)
    tx, ty = map(int, tcur.split())
    if cur != "%d %d" % (min(tx, cols - 1), ty):
        bad.append("cursor %s, tmux %s" % (cur, tcur))
    for i, (a, b) in enumerate(zip(c, w)):
        if a != b:
            bad.append("row %d\n    ours %r\n    tmux %r" % (i, a, b))
    if bad and keep:
        (keep / (name.replace(" ", "_").replace("/", "_") + ".bin")).write_bytes(data)
    return name, bad


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--seeds", type=int, default=300)
    ap.add_argument("--first", type=int, default=1)
    ap.add_argument("--keep", type=pathlib.Path)
    o = ap.parse_args()
    if o.keep:
        o.keep.mkdir(parents=True, exist_ok=True)
    tmp = pathlib.Path(tempfile.mkdtemp(prefix="vtref"))
    # (a copy: the editors are killed and leave their swap and lock files beside it)
    src = shutil.copy(ROOT / "lib/ui/term.rs", tmp)
    progs = [
        ("vim", ["vim", "-n", "-u", "NONE", "-c", "syntax on", "-c", "set nu ls=2 bg=dark", src], [b"\x06", b"\x06", b"5j", b"ofoo gr\xc3\xbcn\x1b", b"dd", b":vsp\r", b"\x05\x05"]),
        ("less", ["less", src], [b" ", b" ", b"b", b"/fn \r", b"n"]),
        ("top", ["top", "-d", "9"], [b"1"]),
        ("nano", ["nano", src], [b"\x16", b"\x16", b"hallo\r", b"\x19"]),
        ("git log", ["git", "-C", str(ROOT), "--no-pager", "log", "--graph", "--color", "--stat", "-6"], []),
        ("ls", ["ls", "--color=always", "-la", str(ROOT / "lib")], []),
        ("bash", ["bash", "--norc", "--noprofile"], [b"ls --color / | head -5\r", b"echo " + b"lang " * 30, b"\x01", b"\x05\r", b"printf '\\033[5;10Hda\\n'\r"]),
        ("python", ["python3", "-q"], [b"for i in range(30): print(i, 'x' * i)\r\r", b"\x1b[A"]),
        ("tmux", ["tmux", "-S", str(tmp / "inner"), "-f", "/dev/null", "new", "bash --norc"], [b"echo hi\r", b"\x02%", b"ls --color /\r", b"\x02\""]),
    ]
    jobs = []
    with concurrent.futures.ThreadPoolExecutor(4) as ex:
        rec = []
        for name, argv, keys in progs:
            if not shutil.which(argv[0]):
                print("skipped: %s is not installed" % argv[0])
                continue
            for cols, rows in ((80, 24), (133, 41)):
                rec.append((f"{name} {cols}x{rows}", cols, rows, ex.submit(record, argv, cols, rows, keys, str(tmp))))
        for name, cols, rows, f in rec:
            jobs.append((name, f.result(), cols, rows, tmp, o.keep))
    subprocess.run(["tmux", "-S", str(tmp / "inner"), "kill-server"], capture_output=True)
    for s in (s for s in range(o.first, o.first + o.seeds) if s not in KNOWN):
        rnd = random.Random(s)
        cols, rows = rnd.choice([(80, 24), (20, 6), (41, 13)])
        jobs.append((f"seed {s}", fuzz(rnd, cols, rows), cols, rows, tmp, o.keep))
    fails = 0
    with concurrent.futures.ThreadPoolExecutor(6) as ex:
        for name, bad in ex.map(check, jobs):
            if bad:
                fails += 1
                if fails <= 12:
                    print("FAIL", name + ":", "\n  ".join(bad[:3]))
    print("%d of %d the same as tmux" % (len(jobs) - fails, len(jobs)))
    shutil.rmtree(tmp, ignore_errors=True)
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())

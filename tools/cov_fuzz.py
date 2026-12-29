"""cov_fuzz.py -- coverage-guided fuzzing (libFuzzer through cargo-fuzz) of the parsers of untrusted bytes.
    python tools/cov_fuzz.py [--seconds N] [--only T,..] [--jobs J] [--shard K/N] [--minimize]
The targets are of two kinds. tools/net_fuzz/files.rs: the readers of files -- ZIP, CFB, OPC, XLSX, CSV, INI, RTF, HTML,
DOCX and bibliographies, every picture format with EXIF and ICC, SVG, fonts, fontconf, PDF read and drawn, VSDX, VDX,
DXF, glTF, spelling and hyphenation dictionaries; their first corpus is written by the test apps that mutate the same
files in every run of the suite (FILE_SEEDS; built on Linux when a corpus is missing).
tools/net_fuzz/targets.rs, the same as tools/net_fuzz.py's: zstd, LZ4, DEFLATE,
zlib, gzip, Brotli, JSON, XML, the charsets, X.509 (with netio's verify_chain and netpkt's
check_chain), both DNS and HTTP parsers, the cores of SSH, HTTP/2, QUIC and HTTP/3 with HPACK and
QPACK, netio's TLS server and clients, IPv4 / IPv6 reassembly,
netpkt's dissector and application-layer parsers, netchan's packets, handshake cores and sealing,
plat's decoders of other programs' data (clipboard, drops; on Linux D-Bus and Wayland), the JPEG 2000
and JBIG2 decoders (img_jp2, img_jbig2).
Writes a cargo-fuzz project into build/cov_fuzz (one program that holds every target, which one
runs by COV_FUZZ_TARGET: a program for each took eleven minutes and 6 GB to build), starts every target's
corpus from the seeds of net_fuzz (build/cov_fuzz/corpus/NAME, kept between runs so coverage adds up) and
runs J targets at a time for N seconds each (default 300) with debug assertions and overflow checks.
--shard K/N: the K-th of N parts of the targets.  --minimize: afterwards each corpus keeps only the inputs
that add coverage (libFuzzer's merge), as .github/workflows/fuzz.yml does every night before it stores them.
--private: a finding is named by its target alone, for a log anybody can read (SECURITY.md).
A crash, a timeout (10 s per input) or a memory blow-up (2 GiB) is a finding; libFuzzer leaves the
input in build/cov_fuzz/artifacts/NAME.  Needs the nightly toolchain and cargo-fuzz
(rustup toolchain install nightly; cargo install cargo-fuzz) and a C++ compiler; Linux or macOS.
Exit code 1 on any finding."""
import argparse
import concurrent.futures
import hashlib
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGETS_RS = ROOT / "tools" / "net_fuzz" / "targets.rs"
OUT = ROOT / "build" / "cov_fuzz"
BIN = "cov"
sys.path.insert(0, str(ROOT / "tools"))
import net_fuzz  # noqa: E402

NAMES = ["zstd", "lz4", "deflate", "zlib", "gzip", "brotli", "stream_deflate", "stream_zlib", "stream_gzip",
         "stream_brotli", "stream_zstd", "stream_lz4", "roundtrip", "json", "xml", "charsets", "x509", "x509_netpkt",
         "ocsp", "csr", "dns", "dns_netpkt", "dns_reply", "dnssec", "mdns", "ssh_server", "ssh_client", "ssh_files",
         "hpack", "h2_server", "h2_client", "quic_frames", "quic_params", "quic_endpoint", "qpack", "quic_conn",
         "h3_server", "http_netio", "http_client", "url", "cookie", "http_netpkt", "tls_server", "tls_server_psk",
         "tls_client", "tls_webclient", "ipv4_reassembly", "ipv6_reassembly", "netpkt_decode", "netpkt_app",
         "netchan_packet", "netchan_server", "netchan_client", "netchan_open", "plat_clipboard", "img_jp2",
         "img_jbig2"] + (
    ["plat_dbus", "plat_wayland"] if sys.platform.startswith("linux") else [])


# the targets of files.rs, by the app whose checks write their seeds (with JFLIB_FUZZ_DUMP) and its arguments; what
# has no such app starts from files of the repository
FILE_SEEDS = [
    ("codectest", ["--archive", "--only", "fuzz"], ["zip", "cfb", "opc"]),
    ("codectest", ["--sheet", "--only", "xlsx_fuzz"], ["xlsx"]),
    ("codectest", ["--sheet", "--only", "csv_fuzz"], ["csv"]),
    ("codectest", ["--fuzz"], ["png", "jpeg", "bmp", "gif", "tiff", "tga", "dds", "webp", "avif", "heif", "jxl", "jxr", "pdn",
                              "psd", "exif", "icc"]),
    ("coretest", ["--only", "ini"], ["ini"]),
    ("jfWord", ["--self-test-fuzz"], ["rtf", "html", "docx", "bib", "fragment", "library"]),
    ("fonttest", ["--selftest"], ["font", "fontconf"]),
    ("svgtest", ["--test", "fuzz"], ["svg"]),
    ("pdftest", ["--check", "--only", "read_fuzz"], ["pdf_read", "pdf_render"]),
    ("diagramiotest", ["--check", "--only", "fuzz"], ["vsdx", "vdx"]),
    ("spelltest", ["--test", "fuzz"], ["spell", "hyphen"]),
]
DUMPED_AS = {"pdf_read": "read_fuzz", "pdf_render": "read_fuzz"}
FILE_GLOBS = {"dxf": "apps/render2dtest/dxf/*.dxf", "gltf": "apps/gamedemo/assets/*.gl*"}
FILE_CRATES = ["archive", "base", "diagram_core", "diagram_io", "doc_core", "doc_io", "dxf", "gfx", "gltf", "img_all", "img_avif",
               "img_bmp", "img_dds", "img_gif", "img_heif", "img_jpeg", "img_jxl", "img_jxr", "img_pdn", "img_png", "img_svg",
               "img_tga", "img_tiff", "img_webp", "pdf", "sheet_io", "spell", "text"]
FILES = [t for _, _, ts in FILE_SEEDS for t in ts] + list(FILE_GLOBS)


def file_seeds(names, dump):
    """the first corpus of the targets of files.rs in `names` -> into dump/NAME; one empty input where there is none"""
    for app in dict.fromkeys(a for a, _, ts in FILE_SEEDS if set(ts) & set(names)):
        print(f"cov_fuzz: {app} writes seeds", flush=True)
        p = subprocess.run([sys.executable, str(ROOT / "build_rs.py"), "app", app, "--target", "linux"], cwd=ROOT, capture_output=True, text=True)
        if p.returncode:
            sys.stderr.write(p.stdout[-2000:] + p.stderr[-2000:])
            sys.exit(f"cov_fuzz: {app} did not build")
        exe = ROOT / "build" / "linux" / app
        for a, args, ts in FILE_SEEDS:
            if a == app and set(ts) & set(names):
                # (what its checks say is the suite's business)
                subprocess.run([str(exe), *args], cwd=ROOT, env=dict(os.environ, JFLIB_FUZZ_DUMP=str(dump)), capture_output=True)
    for n in names:
        to = dump / n
        if n in DUMPED_AS and (dump / DUMPED_AS[n]).is_dir():
            shutil.copytree(dump / DUMPED_AS[n], to, dirs_exist_ok=True)
        to.mkdir(parents=True, exist_ok=True)
        for f in sorted(ROOT.glob(FILE_GLOBS[n])) if n in FILE_GLOBS else []:
            shutil.copyfile(f, to / f.name)
        for f in list(to.iterdir()):
            if f.stat().st_size > 1 << 20:      # (libFuzzer's inputs are at most 1 MiB; a large seed only slows it)
                f.unlink()
        if not any(to.iterdir()):
            print(f"cov_fuzz: no seed for {n}")
            (to / "empty").write_bytes(b"")


def project():
    lib = ROOT / "lib"
    dep = lambda name, crate, feats="": f'{name} = {{ package = "{crate}", path = "{(lib / name).as_posix()}"{feats} }}'  # noqa: E731
    (OUT / "Cargo.toml").write_text("\n".join([
        "# written by tools/cov_fuzz.py",
        "[package]", 'name = "cov-fuzz"', 'version = "0.0.0"', 'edition = "2024"', "publish = false", "",
        "[package.metadata]", "cargo-fuzz = true", "",
        "[workspace]", "",
        "[dependencies]",
        'libfuzzer-sys = "0.4"',
        dep("rt", "jflib-rt", ', features = ["std"]'),
        dep("plat", "jflib-plat", ', features = ["std"]'),
        dep("crypto", "jflib-crypto"),
        dep("compress", "jflib-compress"),
        dep("netpkt", "jflib-netpkt"),
        dep("netio", "jflib-netio"),
        dep("formats", "jflib-formats"),
        dep("netchan", "jflib-netchan"),
        dep("img_core", "jflib-img-core"),
        dep("img_jp2", "jflib-img-jp2"),
        dep("img_jbig2", "jflib-img-jbig2"),
        *[dep(n, "jflib-" + n.replace("_", "-")) for n in FILE_CRATES], "",
        f'[[bin]]\nname = "{BIN}"\npath = "fuzz_targets/{BIN}.rs"\ntest = false\ndoc = false\nbench = false\n',
    ]), encoding="utf-8")
    shutil.rmtree(OUT / "fuzz_targets", ignore_errors=True)
    (OUT / "fuzz_targets").mkdir(parents=True)
    (OUT / "fuzz_targets" / f"{BIN}.rs").write_text(
        "// written by tools/cov_fuzz.py\n#![no_main]\n"
        f'#[path = "{TARGETS_RS.as_posix()}"]\nmod targets;\n'
        f'#[path = "{TARGETS_RS.with_name("files.rs").as_posix()}"]\nmod files;\n'
        "static TARGET: std::sync::LazyLock<&targets::Fun> = std::sync::LazyLock::new(|| {\n"
        '    let name = std::env::var("COV_FUZZ_TARGET").expect("COV_FUZZ_TARGET names the target");\n'
        "    files::get(&name).unwrap_or_else(|| targets::get(&name))\n"
        "});\n"
        "libfuzzer_sys::fuzz_target!(|d: &[u8]| (TARGET)(d));\n", encoding="utf-8")


def program():
    """the built program (cargo fuzz build puts it below the host's triple)"""
    found = [p for p in (OUT / "target").glob(f"*/release/{BIN}") if p.is_file()]
    if not found:
        sys.exit("cov_fuzz: the program is not where cargo fuzz builds it")
    return max(found, key=lambda p: p.stat().st_mtime)


def environment(name, seeds_dir):
    # (as cargo fuzz run: no report of a global that several crates hold)
    asan = ":".join(x for x in (os.environ.get("ASAN_OPTIONS"), "detect_odr_violation=0") if x)
    return dict(os.environ, NET_FUZZ_SEEDS=str(seeds_dir), COV_FUZZ_TARGET=name, ASAN_OPTIONS=asan)


def run_one(name, seconds, seeds_dir):
    corpus = OUT / "corpus" / name
    art = OUT / "artifacts" / name
    art.mkdir(parents=True, exist_ok=True)
    cmd = [str(program()), str(corpus), f"-max_total_time={seconds}", "-timeout=10", "-rss_limit_mb=2048",
           f"-artifact_prefix={art}/", "-print_final_stats=1"]
    p = subprocess.run(cmd, capture_output=True, text=True, errors="replace", env=environment(name, seeds_dir), cwd=ROOT)
    text = p.stdout + p.stderr
    cov = re.findall(r"cov: (\d+) ft: (\d+) corp: (\d+)", text)
    execs = re.findall(r"stat::number_of_executed_units:\s*(\d+)", text)
    return name, p.returncode, cov[-1] if cov else None, int(execs[-1]) if execs else 0, findings(name), text[-3000:]


def has_corpus(name):
    corpus = OUT / "corpus" / name
    return corpus.is_dir() and any(corpus.iterdir())


def findings(name):
    """the inputs libFuzzer left for a target; one that was in its corpus (code that changed since) leaves it: the
    corpus is stored where others may read it"""
    art = OUT / "artifacts" / name
    found = sorted(f.name for f in art.iterdir() if f.name.startswith(("crash-", "timeout-", "oom-", "leak-", "slow-unit-")))
    sums = {f.rsplit("-", 1)[1] for f in found}         # (KIND-SHA1 of the input)
    if sums:
        for f in (OUT / "corpus" / name).iterdir():
            if hashlib.sha1(f.read_bytes()).hexdigest() in sums:
                f.unlink()
    return found


def minimize(name, seeds_dir):
    """the corpus without the inputs that add no coverage -> (files before, files after)"""
    corpus, small = OUT / "corpus" / name, OUT / "corpus" / f".{name}.small"
    before = len(list(corpus.iterdir()))
    shutil.rmtree(small, ignore_errors=True)
    small.mkdir()
    p = subprocess.run([str(program()), "-merge=1", "-timeout=10", "-rss_limit_mb=2048", f"-artifact_prefix={OUT / 'artifacts' / name}/",
                        str(small), str(corpus)], capture_output=True, text=True, errors="replace", env=environment(name, seeds_dir), cwd=ROOT)
    if p.returncode or not any(small.iterdir()):        # (the corpus stays as it was)
        shutil.rmtree(small)
        return before, before
    shutil.rmtree(corpus)
    small.rename(corpus)
    return before, len(list(corpus.iterdir()))


def main():
    ap = argparse.ArgumentParser(description="coverage-guided fuzzing with cargo-fuzz")
    ap.add_argument("--seconds", type=int, default=300, help="per target")
    ap.add_argument("--only", default="", help="targets, comma-separated: " + ", ".join(NAMES + FILES))
    ap.add_argument("--jobs", type=int, default=max(1, (os.cpu_count() or 2) - 1), help="targets at a time")
    ap.add_argument("--shard", default="1/1", metavar="K/N", help="the K-th of N parts of the targets")
    ap.add_argument("--minimize", action="store_true", help="each corpus keeps only what adds coverage")
    ap.add_argument("--private", action="store_true", help="name a finding by its target alone")
    a = ap.parse_args()
    names = [n for n in a.only.split(",") if n] or NAMES + FILES
    for n in names:
        if n not in NAMES + FILES:
            sys.exit(f"cov_fuzz: unknown target {n}")
    part = re.fullmatch(r"(\d+)/(\d+)", a.shard)
    if not part or not 1 <= int(part[1]) <= int(part[2]):
        sys.exit("cov_fuzz: --shard K/N with 1 <= K <= N")
    names = names[int(part[1]) - 1::int(part[2])]
    if not sys.platform.startswith("linux"):
        # (the test apps that write the first corpus are built for Linux)
        out = [n for n in names if n in FILES and n not in FILE_GLOBS and not has_corpus(n)]
        if out:
            print("cov_fuzz: left out, their first corpus is written on Linux (copy build/cov_fuzz/corpus from there): " + ", ".join(out))
            names = [n for n in names if n not in out]
    if shutil.which("cargo-fuzz") is None or subprocess.run(["cargo", "+nightly", "--version"], capture_output=True).returncode:
        sys.exit("cov_fuzz: needs the nightly toolchain and cargo-fuzz (rustup toolchain install nightly; cargo install cargo-fuzz)")
    OUT.mkdir(parents=True, exist_ok=True)
    project()
    # the seeds of net_fuzz as the first corpus (only for a target whose corpus is still empty)
    (net_fuzz.OUT).mkdir(parents=True, exist_ok=True)
    exe = net_fuzz.build()
    seeds_dir = net_fuzz.seeds()
    dump = OUT / "seeds"
    shutil.rmtree(dump, ignore_errors=True)
    subprocess.run([str(exe), "--dump-seeds", str(seeds_dir), str(dump)], check=True)
    empty = [n for n in names if not has_corpus(n)]
    file_seeds([n for n in empty if n in FILES], dump)
    for n in empty:
        shutil.copytree(dump / n, OUT / "corpus" / n, dirs_exist_ok=True)
    p = subprocess.run(["cargo", "+nightly", "fuzz", "build", "--fuzz-dir", str(OUT), "--debug-assertions", BIN], cwd=ROOT,
                       capture_output=True, text=True)
    if p.returncode:
        sys.stderr.write(p.stdout[-4000:] + p.stderr[-4000:])
        sys.exit("cov_fuzz: the fuzz targets did not build")
    bad = {}
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
        for name, rc, cov, execs, found, tail in pool.map(lambda n: run_one(n, a.seconds, seeds_dir), names):
            files = len(list((OUT / "corpus" / name).iterdir()))
            line = f"  {name:<16} {execs:>12,} runs  corpus {files:>5}  " + (f"cov {cov[0]} ft {cov[1]}" if cov else "no coverage line")
            if found or rc not in (0,):
                bad[name] = found
                line += "  FINDING" + ("" if a.private else ": " + (", ".join(found) if found else f"exit {rc}"))
                if not found and not a.private:
                    sys.stderr.write(tail)
            print(line, flush=True)
        if a.minimize:
            sizes = list(pool.map(lambda n: minimize(n, seeds_dir), names))
            for n in names:             # (the merge runs every input once more)
                new = [f for f in findings(n) if f not in bad.get(n, [])]
                if new:
                    bad[n] = bad.get(n, []) + new
                    print(f"  {n:<16} FINDING while minimizing" + ("" if a.private else ": " + ", ".join(new)))
            print(f"  the corpora minimized: {sum(b for b, _ in sizes):,} files -> {sum(e for _, e in sizes):,}")
    print("cov_fuzz: " + ("no finding" if not bad else f"{len(bad)} target(s) with findings, inputs in {(OUT / 'artifacts').relative_to(ROOT)}"))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())

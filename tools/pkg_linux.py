"""pkg_linux.py -- AppImage, RPM and Flatpak of an app (python tools/package.py APP --formats
appimage,rpm,flatpak; docs/PACKAGING.md "AppImage", "RPM", "Flatpak").  The Linux tools run in
Linux or WSL (tools/linux_task.py); a missing tool skips that step and says what is missing.

  make_appimage(job, style)    <dist>/<App>-<version>-<style>-x86_64.AppImage (ARM64, job.arch
                               aarch64: -aarch64.AppImage, the runtime built for it): the AppDir
                               (AppRun, .desktop, icon, metainfo, the program with its modules,
                               further programs and notices) as SquashFS (mksquashfs -comp zstd)
                               behind the runtime apps/appimagert (or another runtime file:
                               --appimage-runtime / jfgui_APPIMAGE_RUNTIME); appimagetool in
                               PATH makes the image instead (with the same runtime); signed
                               (sign_appimage) when jfgui_GPG_KEY is set
  make_rpm(job)                <dist>/rpm/<pkg>.spec + SOURCES/<pkg>-<version>-root.tar.gz, and
                               the .rpm by rpmbuild when it is installed (ARM64: <dist>/rpm-aarch64/,
                               ExclusiveArch aarch64, rpmbuild --target aarch64)
  make_flatpak(job)            <dist>/flatpak/<app id>.json + files/: the manifest, finish-args
                               from apps/NAME/PERMISSIONS; <dist>/<app id>.flatpak (a bundle)
                               by flatpak-builder when it and the runtime are installed, exported
                               into the repository <dist>/flatpak/repo (each run adds a commit);
                               with jfgui_GPG_KEY the repository and the bundle are GPG-signed
                               and the bundle carries the key (and PACKAGE flatpak_repo_url=:
                               the remote its installation updates from); ARM64: the manifest in
                               <dist>/flatpak-aarch64/, flatpak-builder --arch=aarch64 (the
                               runtime for aarch64, and on an x86-64 machine QEMU's binfmt with
                               flag F), the same repository, <dist>/<app id>-aarch64.flatpak
  finish_args(perms, extra)    the sandbox holes of a PERMISSIONS manifest -> (args, notes)
  runtime_image(elf, info)     a runtime file made an AppImage runtime: the magic "AI\\x02" at
                               byte 8, the sections .upd_info (1024 bytes) with info,
                               .sha256_sig (1024) and .sig_key (8192) for the signature
  appimage_digest(data)        appimagetool's digest of an AppImage: SHA-256 with .sha256_sig and
                               .sig_key read as zeros, 64 lower-case hex digits (what is signed)
  appimage_embed(data, sig, key)   the armored signature and public key into those sections
  sign_appimage(path, sign)    digest, sign(text) -> (signature, key), embed (appimagetool --sign)
  elf_end(b)                   where an ELF file's data ends (an AppImage's image starts there)
  probe()                      which Linux tools are there (one call into Linux / WSL)
"""
import hashlib
import io
import json
import os
import re
import shlex
import shutil
import struct
import subprocess
import sys
import tarfile
import time
from pathlib import Path

import pkgmeta
from pkgmeta import app_id, desktop_entry, filetypes, icon, lf, metainfo, mime_package

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
from tools.host_exec import linux_path, run_linux  # noqa: E402

FLATPAK_RUNTIME = "org.freedesktop.Platform"
FLATPAK_SDK = "org.freedesktop.Sdk"
FLATPAK_VERSION = "26.08"
# the Flatpak that knows --device=input (the manifest's gamepad: 1.15.6 added it; older ones refuse to build with it)
FLATPAK_INPUT = (1, 15, 6)
UPD_INFO_SIZE = 1024
# the sections of a type-2 runtime: name, size (the runtime of AppImage/type2-runtime has them)
RUNTIME_SECTIONS = ((".upd_info", UPD_INFO_SIZE), (".sha256_sig", 1024), (".sig_key", 8192))
SIGNATURE_SECTIONS = (".sha256_sig", ".sig_key")

_probe = None


def probe():
    """{tool: path or ""} for the Linux tools of the formats, "flatpak_refs": the installed
    runtimes (application/branch) -- asked once per run"""
    global _probe
    if _probe is None:
        try:
            r = run_linux(["python3", linux_path(ROOT / "tools" / "linux_task.py"), "probe"])
        except (OSError, subprocess.SubprocessError) as e:   # no wsl.exe (a Windows runner)
            _probe = {"error": f"Linux / WSL nicht erreichbar ({e})"}
            return _probe
        try:
            _probe = json.loads(r.stdout) if r.returncode == 0 else {}
        except ValueError:
            _probe = {}
        if r.returncode:
            _probe["error"] = (r.stdout + r.stderr).strip() or "Linux / WSL nicht erreichbar"
    return _probe


def linux_task(*args, timeout=1800, arch="x86_64"):
    """tools/linux_task.py ACTION ARGS in Linux / WSL; arch: the packages' processor (only another than x86_64
    is passed on, as --arch)"""
    head = ["--arch", arch] if arch != "x86_64" else []
    r = run_linux(["python3", linux_path(ROOT / "tools" / "linux_task.py"), *head, *map(str, args)], timeout=timeout)
    if r.returncode:
        raise RuntimeError((r.stdout + r.stderr).strip())
    return r.stdout


# ---------------------------------------------------------------- the files of a package

def program_files(job, style, prefix):
    """{path in the package: (bytes or source Path, mode)}: the program of style as
    prefix/lib/<pkg>/<pkg>, its modules and further programs (BINS) next to it, the other
    system's agents (cross_bins), the notices in prefix/share/doc/<pkg>/"""
    pkg = job.pkg
    lib = f"{prefix}/lib/{pkg}"
    out = {f"{lib}/{pkg}": (job.exe[style]["linux"], 0o755)}
    for name, src in job.extra["linux"]:
        out[f"{lib}/{name}"] = (src, 0o755)
    for name, data in job.cross.get("linux", []):
        out[f"{lib}/{name}"] = (data, 0o755 if not name.endswith(".dll") else 0o644)
    for rel, src in job.notices.items():
        out[f"{prefix}/share/doc/{pkg}/{Path(rel).as_posix()}"] = (src, 0o644)
    return out


def desktop_files(job, prefix, aid, icon_name, wm_class):
    """the .desktop file, the hicolor icons, the metainfo and the own MIME types below prefix/share"""
    meta, app = job.meta, job.app
    out = {f"{prefix}/share/applications/{aid}.desktop":
           (lf(desktop_entry(meta, app, job.pkg, icon_name, wm_class)), 0o644)}
    for size in pkgmeta.ICON_SIZES:
        out[f"{prefix}/share/icons/hicolor/{size}x{size}/apps/{icon_name}.png"] = (icon(app, size), 0o644)
    own = [t for t in filetypes(meta) if t[3]]
    if own:
        out[f"{prefix}/share/mime/packages/{aid}.xml"] = (lf(mime_package(own)), 0o644)
    return out


def write_tree(files, root):
    """files ({path: (bytes | Path, mode)}) below root (a fresh folder)"""
    if root.exists():
        shutil.rmtree(root)
    for path, (src, _) in files.items():
        dest = root / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(src, (bytes, bytearray)):
            dest.write_bytes(src)
        else:
            shutil.copyfile(src, dest)


# ---------------------------------------------------------------- AppImage

def elf_end(b):
    """the end of an ELF64 file's data: the section header table, sections and segments"""
    if b[:4] != b"\x7fELF" or b[4] != 2 or b[5] != 1:
        raise ValueError("no ELF64 little-endian file")
    phoff, shoff = struct.unpack_from("<QQ", b, 0x20)
    phsize, phnum, shsize, shnum = struct.unpack_from("<HHHH", b, 0x36)
    end = shoff + shsize * shnum
    for i in range(phnum):
        ph = phoff + i * phsize                         # Elf64_Phdr: p_offset at 8, p_filesz at 32
        end = max(end, struct.unpack_from("<Q", b, ph + 8)[0] + struct.unpack_from("<Q", b, ph + 32)[0])
    for i in range(shnum):
        typ = struct.unpack_from("<I", b, shoff + i * shsize + 4)[0]
        off, size = struct.unpack_from("<QQ", b, shoff + i * shsize + 24)
        if typ != 8:                                    # SHT_NOBITS takes no room
            end = max(end, off + size)
    return end


def elf_sections(b):
    """{name: (file offset, size)} of an ELF64 file"""
    shoff = struct.unpack_from("<Q", b, 0x28)[0]
    shsize, shnum, shstrndx = struct.unpack_from("<HHH", b, 0x3A)
    heads = [struct.unpack_from("<IIQQQQ", b, shoff + i * shsize) for i in range(shnum)]
    names = b[heads[shstrndx][4]:heads[shstrndx][4] + heads[shstrndx][5]]
    out = {}
    for name, _, _, _, off, size in heads:
        out[names[name:names.index(b"\0", name)].decode("ascii", "replace")] = (off, size)
    return out


def add_sections(b, new):
    """an ELF64 file with the sections new ([(name, size)], zero-filled, not loaded) added at
    the end, before a new section table (the old one must end the file)"""
    shoff = struct.unpack_from("<Q", b, 0x28)[0]
    shsize, shnum, shstrndx = struct.unpack_from("<HHH", b, 0x3A)
    if shoff + shsize * shnum != len(b):
        raise SystemExit("AppImage-Runtime: die Abschnittstabelle steht nicht am Dateiende")
    heads = [bytearray(b[shoff + i * shsize:shoff + (i + 1) * shsize]) for i in range(shnum)]
    noff, nsize = struct.unpack_from("<QQ", heads[shstrndx], 24)
    names = bytearray(b[noff:noff + nsize])
    out = bytearray(b[:shoff])
    added = []
    for name, size in new:
        out += b"\0" * (-len(out) % 8)
        added.append((len(names), len(out), size))
        names += name.encode("ascii") + b"\0"
        out += bytes(size)
    names_at = len(out)
    out += names
    out += b"\0" * (-len(out) % 8)
    struct.pack_into("<QQ", heads[shstrndx], 24, names_at, len(names))
    new_shoff = len(out)
    for h in heads:
        out += h
    for name_at, at, size in added:
        # Elf64_Shdr: name, SHT_PROGBITS, no flags (not loaded), addr 0, offset, size, link, info, align 1
        out += struct.pack("<IIQQQQIIQQ", name_at, 1, 0, 0, at, size, 0, 0, 1, 0).ljust(shsize, b"\0")
    struct.pack_into("<Q", out, 0x28, new_shoff)
    struct.pack_into("<H", out, 0x3C, shnum + len(added))
    return out


def runtime_image(elf, info=""):
    """the runtime as an AppImage runtime: "AI\\x02" at byte 8 (e_ident padding, ignored by the
    kernel), the section .upd_info of 1024 bytes with the update information, and .sha256_sig
    (1024) and .sig_key (8192) for the signature, zero until sign_appimage fills them (missing
    sections are added at the end: the image still starts at elf_end)"""
    data = info.encode("utf-8")
    if len(data) >= UPD_INFO_SIZE:
        raise SystemExit(f"appimage_update: longer than {UPD_INFO_SIZE - 1} bytes")
    b = bytearray(elf)
    if elf_end(b) != len(b):
        raise SystemExit("AppImage-Runtime: Daten hinter dem ELF-Ende (das Abbild würde falsch gefunden)")
    b[8:11] = b"AI\x02"
    sec = elf_sections(b)
    missing = [(n, size) for n, size in RUNTIME_SECTIONS if n not in sec]
    if missing:
        b = add_sections(b, missing)
        sec = elf_sections(b)
    off, size = sec[".upd_info"]
    b[off:off + size] = data.ljust(size, b"\0")[:size]
    for n in SIGNATURE_SECTIONS:
        off, size = sec[n]
        b[off:off + size] = bytes(size)
    return bytes(b)


def appimage_digest(data):
    """appimagetool's digest of an AppImage (what --sign signs and AppImageUpdate's validate
    checks): SHA-256 of the file with the bytes of .sha256_sig and .sig_key read as zeros, as
    64 lower-case hex digits"""
    sec = elf_sections(data)
    b = bytearray(data)
    for n in SIGNATURE_SECTIONS:
        if n not in sec:
            raise SystemExit(f"AppImage: der Abschnitt {n} fehlt (eine Runtime ohne Signaturplatz)")
        off, size = sec[n]
        b[off:off + size] = bytes(size)
    return hashlib.sha256(b).hexdigest()


def appimage_embed(data, sig, key):
    """the ASCII-armored detached signature and public key into .sha256_sig / .sig_key
    (NUL-padded, as appimagetool writes them)"""
    sec = elf_sections(data)
    b = bytearray(data)
    for n, text in zip(SIGNATURE_SECTIONS, (sig, key)):
        off, size = sec[n]
        raw = text.encode("ascii")
        if len(raw) >= size:
            raise SystemExit(f"AppImage: {n} fasst {size - 1} Bytes, die Signatur / der Schlüssel hat {len(raw)}")
        b[off:off + size] = raw.ljust(size, b"\0")
    return bytes(b)


def sign_appimage(path, sign):
    """sign the AppImage at path as appimagetool --sign does: sign(digest text) -> (armored
    signature, armored public key), both embedded"""
    data = Path(path).read_bytes()
    sig, key = sign(appimage_digest(data).encode("ascii"))
    Path(path).write_bytes(appimage_embed(data, sig, key))


def metainfo_note(job, fmt):
    """AppStream (appstreamcli validate) and Flathub want a homepage"""
    if not job.meta.get("homepage") and not getattr(job, "_homepage_said", False):
        job._homepage_said = True
        job.note(fmt, "PACKAGE homepage= fehlt: appstreamcli validate warnt (url-homepage-missing), Flathub verlangt sie")


def appdir_files(job, style):
    """the AppDir: AppRun (a link to the program), <app id>.desktop and .png at the top,
    .DirIcon, usr/bin/<pkg>, usr/lib/<pkg>/, usr/share/... -> (files, links)"""
    metainfo_note(job, "appimage")
    aid, pkg = app_id(job.meta, job.app), job.pkg
    files = program_files(job, style, "usr")
    files.update(desktop_files(job, "usr", aid, aid, pkg))
    files[f"{aid}.desktop"] = files[f"usr/share/applications/{aid}.desktop"]
    files[f"{aid}.png"] = (icon(job.app, 256), 0o644)
    files[f"usr/share/metainfo/{aid}.appdata.xml"] = (lf(metainfo(job.meta, job.app, aid, pkg)), 0o644)
    links = {"AppRun": f"usr/lib/{pkg}/{pkg}", f"usr/bin/{pkg}": f"../lib/{pkg}/{pkg}", ".DirIcon": f"{aid}.png"}
    return files, links


def appimage_runtime(job):
    """the runtime file: --appimage-runtime / jfgui_APPIMAGE_RUNTIME, else apps/appimagert as
    built (job.runtime)"""
    given = job.appimage_runtime or os.environ.get("jfgui_APPIMAGE_RUNTIME")
    src = Path(given) if given else job.runtime
    if src is None or not src.is_file():
        raise RuntimeError(f"AppImage-Runtime fehlt: {src}")
    return src


def make_appimage(job, style):
    """one AppImage of style -> its path, or None when a tool is missing (job.skip says which)"""
    files, links = appdir_files(job, style)
    work = job.work / "appimage" / style
    write_tree(files, work / "AppDir")
    where = f"nur {(work / 'AppDir').relative_to(job.root).as_posix()} geschrieben (Links: {', '.join(links)})"
    p = probe()
    if p.get("error"):
        return job.skip("appimage", f"Linux / WSL nicht erreichbar ({p['error'][:200]}); {where}")
    if not p.get("appimagetool") and not p.get("mksquashfs"):
        return job.skip("appimage", f"mksquashfs fehlt (Paket squashfs-tools) und kein appimagetool; {where}")
    rt = work / "runtime"
    rt.write_bytes(runtime_image(appimage_runtime(job).read_bytes(), job.meta.get("appimage_update", "")))
    out = job.dist / f"{job.app}-{job.version}-{style}-{pkgmeta.arch_name(job.arch, 'appimage')}.AppImage"
    print(f"[linux] AppImage {style}")
    linux_task("appimage", linux_path(work / "AppDir"), linux_path(rt), linux_path(out),
               *[f"{k}={v}" for k, v in links.items()], arch=job.arch)
    appimage_signature(job, out)
    job.made("appimage", out)
    return out


def appimage_signature(job, out):
    """the AppImage's GPG signature (.sha256_sig, .sig_key: appimagetool --sign) with
    jfgui_GPG_KEY in Linux / WSL; without the key a note (signing: job.sign_skip)"""
    import codesign
    key = os.environ.get("jfgui_GPG_KEY", "")
    if not key:
        return job.sign_skip(f"AppImage {out.name}: unsigniert (jfgui_GPG_KEY setzen: GPG-Signatur in .sha256_sig / .sig_key)")
    sign_appimage(out, codesign.gpg_detach_sign)
    job.sign_done(f"AppImage (GPG {key[-16:]}): {out.name}")


# ---------------------------------------------------------------- RPM

def rpm_version(v):
    """an RPM Version: no '-' (pre-releases: '~')"""
    v = v.replace("-", "~")
    if not re.fullmatch(r"[A-Za-z0-9._+~^]+", v):
        raise SystemExit(f"PACKAGE version {v!r} is no RPM version")
    return v


def rpm_tree(job):
    """{path: (bytes | Path, mode)} below / : every style as /usr/lib/<pkg>/<App>-<style> (as
    the .deb), modules, further programs, agents, notices, systemd units (/usr/lib/systemd:
    /lib is a link on RPM systems), .desktop, icons, MIME types"""
    pkg, app = job.pkg, job.app
    out = {}
    for s in job.styles:
        out[f"usr/lib/{pkg}/{app}-{s}"] = (job.exe[s]["linux"], 0o755)
    first = program_files(job, job.styles[0], "usr")
    out.update({k: v for k, v in first.items() if k != f"usr/lib/{pkg}/{pkg}"})
    for name, text in job.units:
        out[f"usr/lib/systemd/system/{name}.service"] = (lf(text), 0o644)
    out.update(desktop_files(job, "usr", pkg, pkg, None))
    return out


def tar_gz(files, mtime):
    """a .tar.gz of files ({path: (bytes | Path, mode)}) with root as owner and the folders"""
    buf = io.BytesIO()
    dirs = {p.as_posix() for f in files for p in Path(f).parents} - {".", ""}
    with tarfile.open(fileobj=buf, mode="w:gz", format=tarfile.GNU_FORMAT) as t:
        for d in sorted(dirs):
            ti = tarfile.TarInfo("./" + d)
            ti.type, ti.mode, ti.mtime, ti.uname, ti.gname = tarfile.DIRTYPE, 0o755, mtime, "root", "root"
            t.addfile(ti)
        for path, (src, mode) in sorted(files.items()):
            data = bytes(src) if isinstance(src, (bytes, bytearray)) else Path(src).read_bytes()
            ti = tarfile.TarInfo("./" + path)
            ti.size, ti.mode, ti.mtime, ti.uname, ti.gname = len(data), mode, mtime, "root", "root"
            t.addfile(ti, io.BytesIO(data))
    return buf.getvalue()


def rpm_quote(path):
    return '"/' + path.replace("%", "%%") + '"'


def rpm_text(s):
    """free text in a .spec: % starts a macro"""
    return s.replace("%", "%%")


def rpm_spec(job, tarball, files):
    """the .spec: a binary package from the prebuilt tree (Source0), the styles as alternatives
    (the default style first), BINS linked into /usr/bin, units known to systemd"""
    meta, pkg, app = job.meta, job.pkg, job.app
    default = meta.get("default_linux", job.styles[0])
    default = default if default in job.styles else job.styles[0]
    bins = [n for n in job.bins.get("linux", [])]
    units = [n for n, _ in job.units]
    alt = "%{_sbindir}/update-alternatives"
    install = "\n".join(f"{alt} --install %{{_bindir}}/{pkg} {pkg} /usr/lib/{pkg}/{app}-{s} {50 if s == default else 10}"
                        for s in job.styles)
    remove = "\n".join(f"  {alt} --remove {pkg} /usr/lib/{pkg}/{app}-{s} || :" for s in job.styles)
    own = (f"usr/lib/{pkg}", f"usr/share/doc/{pkg}")      # the folders the package owns
    dirs = sorted({p.as_posix() for f in files for p in Path(f).parents
                   if any(p.as_posix() == o or p.as_posix().startswith(o + "/") for o in own)})
    labels = ", ".join(job.styles)
    when = time.strftime("%a %b %d %Y", time.gmtime(int(os.environ.get("SOURCE_DATE_EPOCH", time.time()))))
    homepage = meta.get("homepage", "")
    desc = rpm_text(meta.get("description", meta.get("summary", app)))
    return (
        f"# {pkg}.spec -- written by tools/package.py from apps/{app}/PACKAGE (docs/PACKAGING.md \"RPM\"); do not edit\n"
        "# rpmbuild -bb --define \"_topdir $PWD\" SPECS/" + pkg + ".spec   (SOURCES/" + tarball + ")\n"
        "%global debug_package %{nil}\n"
        "%global __os_install_post %{nil}\n"
        "%global _build_id_links none\n"
        "%global _missing_build_ids_terminate_build 0\n\n"
        f"Name:           {pkg}\n"
        f"Version:        {rpm_version(meta.get('version', '0.1.0'))}\n"
        "Release:        1\n"
        f"Summary:        {rpm_text(meta.get('summary', app))}\n"
        f"License:        {meta.get('license', 'LicenseRef-proprietary')}\n"
        + (f"URL:            {homepage}\n" if homepage else "")
        + f"Source0:        {tarball}\n"
        f"ExclusiveArch:  {pkgmeta.arch_name(job.arch, 'rpm')}\n"
        "AutoReqProv:    no\n"
        + ("Requires:       glibc\nRecommends:     vulkan-loader, mesa-vulkan-drivers\n" if job.glibc else "") +
        f"Requires(post): {alt}\n"
        f"Requires(preun): {alt}\n\n"
        f"%description\n{desc}\n\n"
        f"Enthält das Programm in {len(job.styles)} Stil(en) ({labels}); voreingestellt ist {default},\n"
        f"ändern mit „sudo update-alternatives --config {pkg}“.\n\n"
        "%prep\n%setup -q -c -T\n\n"
        "%build\n\n"
        "%install\nmkdir -p %{buildroot}\ntar -xzf %{SOURCE0} -C %{buildroot}\n\n"
        f"%post\n{install}\n"
        + "".join(f"ln -sf /usr/lib/{pkg}/{b} %{{_bindir}}/{b}\n" for b in bins)
        + ("if [ -d /run/systemd/system ]; then systemctl daemon-reload || :; fi\n" if units else "")
        + "\n%preun\nif [ $1 -eq 0 ]; then\n" + remove + "\n"
        + "".join(f"  rm -f %{{_bindir}}/{b}\n" for b in bins)
        + "".join(f"  if [ -d /run/systemd/system ]; then systemctl disable --now {u} >/dev/null 2>&1 || :; fi\n" for u in units)
        + "fi\n\n"
        "%files\n"
        + "".join(f"%dir {rpm_quote(d)}\n" for d in dirs)
        + "".join(f"{rpm_quote(f)}\n" for f in sorted(files))
        + "\n%changelog\n"
        f"* {when} {rpm_text(meta.get('publisher', 'JFLib'))} <packages@localhost> - {rpm_version(meta.get('version', '0.1.0'))}-1\n"
        f"- Paket aus apps/{app}/PACKAGE gebaut\n")


def rpm_top(job):
    """the folder of the .spec and its tarball: <dist>/rpm, for ARM64 <dist>/rpm-aarch64 (the tarball holds
    the programs of one processor)"""
    return job.dist / ("rpm" if job.arch == "x86_64" else f"rpm-{pkgmeta.arch_name(job.arch, 'rpm')}")


def make_rpm(job):
    """the .spec and its source tarball; the .rpm when rpmbuild is installed -> its path or None"""
    files = rpm_tree(job)
    ver = rpm_version(job.version)
    tarball = f"{job.pkg}-{ver}-root.tar.gz"
    top = rpm_top(job)
    (top / "SPECS").mkdir(parents=True, exist_ok=True)
    (top / "SOURCES").mkdir(parents=True, exist_ok=True)
    mtime = int(os.environ.get("SOURCE_DATE_EPOCH", time.time()))
    (top / "SOURCES" / tarball).write_bytes(tar_gz(files, mtime))
    spec = top / "SPECS" / f"{job.pkg}.spec"
    spec.write_bytes(lf(rpm_spec(job, tarball, files)))
    print(f"[linux] rpm: {spec.relative_to(job.root)}")
    p = probe()
    if p.get("error") or not p.get("rpmbuild"):
        why = "Linux / WSL nicht erreichbar" if p.get("error") else "rpmbuild fehlt (Paket rpm-build bzw. rpm)"
        return job.skip("rpm", f"{why}; nur {spec.relative_to(job.root).as_posix()} und SOURCES/{tarball} geschrieben")
    out = linux_task("rpm", linux_path(spec), linux_path(top / "SOURCES" / tarball), linux_path(job.dist), arch=job.arch).strip()
    rpm = job.dist / Path(out.splitlines()[-1]).name if out else None
    if rpm is None or not rpm.exists():
        raise RuntimeError(f"rpmbuild: kein Paket ({out})")
    job.made("rpm", rpm)
    return rpm


# ---------------------------------------------------------------- Flatpak

# the user's folders: the variable of PERMISSIONS -> the Flatpak filesystem name
FS_XDG = {"$HOME": "home", "$DESKTOP": "xdg-desktop", "$DOCUMENTS": "xdg-documents", "$DOWNLOADS": "xdg-download",
          "$PICTURES": "xdg-pictures", "$MUSIC": "xdg-music", "$VIDEOS": "xdg-videos"}
# folders that lie inside the sandbox (or are private there): no hole needed
FS_INSIDE = {"$CONFIG": "config_dir() ist im Sandkasten ~/.var/app/ID/config",
             "$APPIMAGE": "kein AppImage im Flatpak",
             "$APPCONFIG": "config:// liegt in ~/.var/app/ID", "$APPDATA": "data:// liegt in ~/.var/app/ID",
             "$APPCACHE": "cache:// liegt in ~/.var/app/ID", "$APPLOG": "logs:// liegt in ~/.var/app/ID",
             "$TEMP": "/tmp ist im Sandkasten privat", "$EXE": "/app ist lesbar",
             "$FONTS": "die Schriften des Systems sind im Sandkasten sichtbar"}


def fs_location(pattern):
    """a PERMISSIONS path pattern -> (Flatpak filesystem location or None, note or None)"""
    if re.match(r"^[A-Za-z]:/|^//", pattern):
        return None, None                                   # a Windows path: not for Linux
    head, _, rest = pattern.partition("/")
    lit = []
    for seg in rest.split("/") if rest else []:
        if not seg or any(c in seg for c in "*?"):
            break
        lit.append(seg)
    sub = "/".join(lit)
    if pattern == "**":
        return "host", "** (jeder Pfad): --filesystem=host"
    if head in FS_INSIDE:
        return None, f"{pattern}: kein Loch nötig ({FS_INSIDE[head]})"
    if head in FS_XDG:
        base = FS_XDG[head]
        if base == "home":
            return ("~/" + sub if sub else "home"), None
        return (base + "/" + sub if sub else base), None
    if pattern.startswith("/"):
        path = "/" + sub if sub else None
        if path is None or path == "/":
            return "host", f"{pattern}: das ganze Dateisystem (--filesystem=host)"
        return path, None
    return None, f"{pattern}: unbekanntes Muster, übergangen"


def finish_args(perms, extra=()):
    """the finish-args of a PERMISSIONS manifest (None: no manifest, the app may do everything)
    -> (args, notes).  Always: Wayland with X11 as fallback, IPC (X11 shared memory).  The
    file dialog, open_url, open_folder, printing and autostart go through portals and need
    nothing; fs.* rules become --filesystem (fs.read :ro), secrets the Secret Service on the
    session bus, net.* the network, audio.output and audio.input the sound server (--socket=pulseaudio:
    one socket for playing and recording, only apps with one of the two get it), recent the host's list of recent
    files (--filesystem=xdg-data/recently-used.xbel: plat::recent_add reaches the desktop's
    list; the file lists every program's recent files), gamepad /dev/input (--device=input: every
    input device, keyboards and mice too; Flatpak 1.15.6 and newer, FLATPAK_INPUT; older ones
    refuse to build with it and run an installed app without /dev/input)"""
    args = ["--share=ipc", "--socket=wayland", "--socket=fallback-x11"]
    notes = []
    if perms is None:
        args += ["--share=network", "--filesystem=host", "--talk-name=org.freedesktop.secrets", "--socket=pulseaudio"]
        notes.append("kein PERMISSIONS: weite Rechte (Netz, alle Dateien, Secret Service, Soundserver); "
                     "apps/NAME/PERMISSIONS macht sie enger (docs/PERMISSIONS.md)")
        return args + list(extra), notes
    fs = {}                                                 # location -> writable
    for key, words in perms:
        if key in ("fs.read", "fs.write", "plugins"):
            for w in words:
                loc, note = fs_location(w)
                if note:
                    notes.append(note)
                if loc:
                    fs[loc] = fs.get(loc, False) or key == "fs.write"
        elif key in ("net.connect", "net.listen", "net.mdns"):
            if "--share=network" not in args:
                args.append("--share=network")
        elif key == "secrets":
            if "--talk-name=org.freedesktop.secrets" not in args:
                args.append("--talk-name=org.freedesktop.secrets")
        elif key in ("audio.output", "audio.input"):
            if "--socket=pulseaudio" not in args:
                args.append("--socket=pulseaudio")
                notes.append(f"{key}: --socket=pulseaudio (der Socket spielt ab und nimmt auf; "
                             "plat nimmt nur mit audio.input auf)")
        elif key == "process":
            outside = [w for w in words if not w.startswith("$EXE")]
            if outside:
                notes.append("process " + " ".join(outside) + ": Programme außerhalb des Sandkastens sind nicht "
                             "erreichbar (flatpak-spawn --host bräuchte --talk-name=org.freedesktop.Flatpak; nicht vergeben)")
        elif key == "fs.user":
            notes.append("fs.user: Dateien über die Portale (Dateidialog, Dokument-Portal für „Öffnen mit“)")
        elif key in ("url", "print", "autostart", "input.global", "screen.capture"):
            notes.append(f"{key}: über das Portal, kein Loch nötig")
        elif key == "location":
            notes.append("location: unter Linux noch nicht gebaut (später das Location-Portal, kein Loch nötig)")
        elif key == "sensors":
            notes.append("sensors: unter Linux noch nicht gebaut (später iio-sensor-proxy über "
                         "--system-talk-name=net.hadess.SensorProxy)")
        elif key == "gamepad":
            if "--device=input" not in args:
                args.append("--device=input")
                notes.append("gamepad: --device=input (alle Eingabegeräte in /dev/input, auch Tastaturen; ab Flatpak "
                             "1.15.6, ältere bauen es nicht und starten die App ohne /dev/input: keine Pads)")
        elif key == "recent":
            if "--filesystem=xdg-data/recently-used.xbel" not in args:
                args.append("--filesystem=xdg-data/recently-used.xbel")
                notes.append("recent: --filesystem=xdg-data/recently-used.xbel (die Liste des Hosts mit den "
                             "zuletzt verwendeten Dateien aller Programme)")
        elif key == "sandbox":
            notes.append("sandbox: zusätzlich zur Flatpak der In-Process-Sandkasten "
                         "(Landlock + seccomp) im Prozess (docs/PERMISSIONS.md „OS sandbox“)")
    for loc in sorted(fs):
        args.append(f"--filesystem={loc}" + ("" if fs[loc] else ":ro"))
    return args + list(extra), notes


def flatpak_files(job):
    """{path below /app: (bytes | Path, mode)}"""
    metainfo_note(job, "flatpak")
    aid, pkg = app_id(job.meta, job.app), job.pkg
    style = job.default_style("linux")
    files = program_files(job, style, "")
    files = {k.lstrip("/"): v for k, v in files.items()}
    files.update({k.lstrip("/"): v for k, v in desktop_files(job, "", aid, aid, pkg).items()})
    files[f"share/metainfo/{aid}.metainfo.xml"] = (lf(metainfo(job.meta, job.app, aid, pkg)), 0o644)
    return files


def flatpak_manifest(job, files):
    """the flatpak-builder manifest (JSON): the prebuilt files as a dir source, installed with
    their modes, /app/bin/<pkg> a link to the program"""
    meta, pkg = job.meta, job.pkg
    aid = app_id(meta, job.app)
    extra = meta.get("flatpak_args", "").split()
    if job.glibc and "--device=dri" not in extra and "--device=all" not in extra:
        extra.append("--device=dri")   # the windows go through the GPU (docs/GPU.md "Ausgabe unter Linux")
    args, notes = finish_args(job.perms, extra)
    cmds = []
    for path, (_, mode) in sorted(files.items()):
        if not path.startswith("share/"):
            cmds.append(f"install -Dm{mode:o} {shlex.quote('files/' + path)} {shlex.quote('/app/' + path)}")
    cmds += ["mkdir -p /app/bin", f"ln -s ../lib/{pkg}/{pkg} /app/bin/{pkg}",
             "cp -r --no-preserve=mode,ownership files/share /app/"]
    runtime = meta.get("flatpak_runtime", f"{FLATPAK_RUNTIME}//{FLATPAK_VERSION}")
    name, _, branch = runtime.partition("//")
    sdk = name.replace(".Platform", ".Sdk") if name.endswith(".Platform") else FLATPAK_SDK
    man = {
        "id": aid,
        "runtime": name,
        "runtime-version": branch or FLATPAK_VERSION,
        "sdk": sdk,
        "command": pkg,
        "finish-args": args,
        "modules": [{
            "name": pkg,
            "buildsystem": "simple",
            "build-commands": cmds,
            "sources": [{"type": "dir", "path": "files", "dest": "files"}],
        }],
    }
    return man, notes


def flatpak_dir(job):
    """the folder of the manifest and its files/: <dist>/flatpak, for ARM64 <dist>/flatpak-aarch64 (the
    repository stays <dist>/flatpak/repo: one remote for every processor)"""
    return job.dist / ("flatpak" if job.arch == "x86_64" else f"flatpak-{pkgmeta.arch_name(job.arch, 'flatpak')}")


def flatpak_bundle_name(job, aid):
    """<app id>.flatpak, for ARM64 <app id>-aarch64.flatpak"""
    return f"{aid}.flatpak" if job.arch == "x86_64" else f"{aid}-{pkgmeta.arch_name(job.arch, 'flatpak')}.flatpak"


def flatpak_foreign(p, arch):
    """why flatpak-builder cannot run the build commands of another processor's SDK here, or "" (an x86-64
    machine needs QEMU's binfmt handler with flag F: the sandbox does not see the host's interpreter)"""
    if arch == p.get("machine", "x86_64"):
        return ""
    flags = p.get("binfmt_" + arch)
    if flags is None:
        return f"QEMU für {arch} fehlt (binfmt_misc, Paket qemu-user-static)"
    if "F" not in flags:
        return f"QEMUs binfmt-Eintrag für {arch} hat kein Flag F (Paket qemu-user-static statt qemu-user-binfmt)"
    return ""


def make_flatpak(job):
    """the manifest + files/; the .flatpak bundle when flatpak-builder and the runtime are
    there -> its path or None"""
    aid = app_id(job.meta, job.app)
    d = flatpak_dir(job)
    files = flatpak_files(job)
    write_tree(files, d / "files")
    man, notes = flatpak_manifest(job, files)
    mf = d / f"{aid}.json"
    mf.write_bytes(lf(json.dumps(man, indent=2, ensure_ascii=False) + "\n"))
    print(f"[linux] flatpak: {mf.relative_to(job.root)}")
    for n in notes:
        print(f"  [flatpak] {n}")
    job.flatpak_notes = notes
    p = probe()
    if p.get("error") or not p.get("flatpak-builder"):
        why = "Linux / WSL nicht erreichbar" if p.get("error") else "flatpak-builder fehlt"
        return job.skip("flatpak", f"{why}; nur das Manifest {mf.relative_to(job.root).as_posix()} geschrieben")
    need = [f"{man['runtime']}/{man['runtime-version']}", f"{man['sdk']}/{man['runtime-version']}"]
    if job.arch == "x86_64":
        missing = [r for r in need if r not in p.get("flatpak_refs", [])]
        if missing:
            return job.skip("flatpak", "Runtime fehlt: " + ", ".join(missing).replace("/", "//")
                            + f" (flatpak install --user flathub …: Download); nur das Manifest geschrieben")
    else:                               # "name/arch/branch" (linux_task.py probe)
        fa = pkgmeta.arch_name(job.arch, "flatpak")
        have = p.get("flatpak_refs_arch", [])
        missing = [r for r in need if "/".join([r.split("/")[0], fa, r.split("/")[1]]) not in have]
        if missing:
            return job.skip("flatpak", f"Runtime für {fa} fehlt: " + ", ".join(missing).replace("/", "//")
                            + f" (flatpak install --user --arch={fa} flathub …: Download); nur das Manifest "
                            f"{mf.relative_to(job.root).as_posix()} geschrieben")
    have = tuple(int(x) for x in re.findall(r"\d+", p.get("flatpak_version", ""))[:3])
    if "--device=input" in man["finish-args"] and have and have < FLATPAK_INPUT:
        return job.skip("flatpak", f"Flatpak {'.'.join(map(str, have))} kennt --device=input nicht (gamepad; ab "
                        f"{'.'.join(map(str, FLATPAK_INPUT))}); nur das Manifest {mf.relative_to(job.root).as_posix()} geschrieben")
    foreign = flatpak_foreign(p, pkgmeta.arch_name(job.arch, "flatpak"))
    if foreign:
        return job.skip("flatpak", f"{foreign}; nur das Manifest {mf.relative_to(job.root).as_posix()} geschrieben")
    out = job.dist / flatpak_bundle_name(job, aid)
    repo = job.dist / "flatpak" / "repo"
    key = os.environ.get("jfgui_GPG_KEY", "")
    url = job.meta.get("flatpak_repo_url", "")
    import codesign
    # "-" for an empty value: wsl.exe would drop an empty argument
    arch = [] if job.arch == "x86_64" else ["--arch", pkgmeta.arch_name(job.arch, "flatpak")]
    r = codesign.run_gpg_task([*arch, "flatpak", linux_path(d), aid, linux_path(out), linux_path(repo), key or "-", url or "-"])
    if r.returncode:
        raise RuntimeError(f"flatpak: {(r.stdout + r.stderr).strip()[-3000:]}")
    if key:
        job.sign_done(f"Flatpak (GPG {key[-16:]}): Repository {repo.relative_to(job.root).as_posix()} und {out.name}"
                      + ("" if url else " (ohne flatpak_repo_url: der Installation fehlt die Quelle für Updates)"))
    else:
        job.sign_skip(f"Flatpak {out.name}: unsigniert (jfgui_GPG_KEY setzen: signiertes Repository und Bundle)")
    if not url:
        job.note("flatpak", "PACKAGE flatpak_repo_url= fehlt: das Bundle nennt kein Repository, eine Installation "
                            "daraus bekommt keine Updates (flatpak remote-add, lib/update meldet Flatpak)")
    job.made("flatpak", out)
    return out

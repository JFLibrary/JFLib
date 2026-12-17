"""(experiment) bakes the vehicles, their wrecks and the things of the Munster map into a world that is already there:
    python apps/game2/tools/panzer.py [NAME ..] [--welt build/game2-stadt] [--tex 1024] [--modeltool build/release/win/modeltool.exe]
    [--spiel build/release/win/game2.exe] [--neu] [--nur-kleiner]

welt.py would bake them with everything else (content/modelle.txt lists them); a copy of the baked town needs only these models: each
one's glTF (modeltool) and its pictures as textures that go onto the GPU as they are, in WELT/modelle/NAME.  NAME: the beginning of the
names in modelle.txt (none: every vehicle that has wrecks, every munster_ model; --neu: those that are not baked yet).

A vehicle is then made small and quick to read: the game works its groups and their levels out once (game2 --modell-fertig -> fertig.bin), of
the glTF only the materials stay, and the textures lose the sizes the game does not take (--nur-kleiner: only this, for models that are
there).  A tree of the heath gets its far pictures worked out (fern.bin).
"""
import json
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
# a picture of one texel: the glTF's pictures lie beside it as textures
LEER = bytes.fromhex("89504e470d0a1a0a0000000d4948445200000001000000010802000000907753de0000000c49444154789c63606060000000040001f61738550000000049454e44ae426082")


def arg(name, default):
    return sys.argv[sys.argv.index(name) + 1] if name in sys.argv else default


def glb(p):
    b = p.read_bytes()
    n = struct.unpack("<I", b[12:16])[0]
    return json.loads(b[20:20 + n])


def halbieren(p):
    """a KTX2 file without its largest level (the levels lie from the smallest to the largest)"""
    b = bytearray(p.read_bytes())
    w, h, _, _, _, n = struct.unpack("<6I", b[20:44])
    if n < 2:
        return
    stufen = [struct.unpack("<3Q", b[80 + 24 * i:104 + 24 * i]) for i in range(n)]
    ende = stufen[0][0]
    assert ende == max(s[0] for s in stufen), p
    struct.pack_into("<2I", b, 20, w // 2, max(h // 2, 1))
    struct.pack_into("<I", b, 40, n - 1)
    for i, s in enumerate(stufen[1:]):
        struct.pack_into("<3Q", b, 80 + 24 * i, *s)
    b[80 + 24 * (n - 1):80 + 24 * n] = bytes(24)
    p.write_bytes(b[:ende])


def kleiner(ziel):
    """of a vehicle's model what the game reads"""
    j = glb(ziel / "model.glb")
    if "meshes" not in j or not (ziel / "fertig.bin").exists():
        return
    # (the game takes 1024 texels for a camouflage or a coat of paint, 512 for the rest: fuhrpark.rs)
    gross = set()
    for m in j["materials"]:
        if m["name"].endswith(("_tarn", "_lack")):
            q = m.get("pbrMetallicRoughness", {})
            for t in (q.get("baseColorTexture"), q.get("metallicRoughnessTexture"), m.get("normalTexture")):
                if t:
                    gross.add(j["textures"][t["index"]]["source"])
    for p in (ziel / "bilder").glob("*.ktx2"):
        w = struct.unpack("<I", p.read_bytes()[20:24])[0]
        while w > (1024 if int(p.name.split("_")[0]) in gross else 512):
            halbieren(p)
            w //= 2
    neu = {k: j[k] for k in ("asset", "materials", "textures", "samplers", "extensionsUsed") if k in j}
    neu["images"] = [{"bufferView": 0, "mimeType": "image/png", "name": i.get("name", "")} for i in j["images"]]
    neu["bufferViews"] = [{"buffer": 0, "byteOffset": 0, "byteLength": len(LEER)}]
    neu["buffers"] = [{"byteLength": len(LEER)}]
    t = json.dumps(neu, separators=(",", ":")).encode()
    t += b" " * (-len(t) % 4)
    b = LEER + bytes(-len(LEER) % 4)
    (ziel / "model.glb").write_bytes(struct.pack("<4sII", b"glTF", 2, 28 + len(t) + len(b)) + struct.pack("<I4s", len(t), b"JSON") + t + struct.pack("<I4s", len(b), b"BIN\0") + b)
    if (ziel / "tex").exists():
        shutil.rmtree(ziel / "tex")


def main():
    welt = ROOT / arg("--welt", "build/game2-stadt")
    tex = arg("--tex", "1024")
    exe = ROOT / arg("--modeltool", "build/release/win/modeltool.exe")
    spiel = ROOT / arg("--spiel", "build/release/win/game2.exe")
    if not (welt / "welt.txt").exists():
        raise SystemExit(f"{welt}: keine gebackene Welt")
    zeilen = (ROOT / "apps/game2/content/modelle.txt").read_text(encoding="utf-8").splitlines()
    namen = {z.split()[0] for z in zeilen if len(z.split()) > 1}
    nur = [a for k, a in enumerate(sys.argv[1:]) if not a.startswith("--") and not (sys.argv[k].startswith("--") and sys.argv[k] not in ("--neu", "--nur-kleiner"))]
    for zeile in zeilen:
        w = zeile.split()
        if len(w) < 2 or w[0].startswith("#"):
            continue
        fahrzeug = f"{w[0].removesuffix('_wrack1').removesuffix('_wrack2')}_wrack1" in namen
        if not fahrzeug and not w[0].startswith("munster_") or nur and not w[0].startswith(tuple(nur)):
            continue
        name, script, parameter = w[0], ROOT / "apps/game2/content" / w[1], [x for p in w[2:] for x in ("--param", p)]
        ziel = welt / "modelle" / name
        if "--neu" in sys.argv and (ziel / "model.glb").exists():
            continue
        if "--nur-kleiner" not in sys.argv:
            with tempfile.TemporaryDirectory(dir=ROOT / "build") as t:
                d = Path(t) / name
                subprocess.run([exe, script, "--out", d, "--no-images", "--force", "--tex", tex, *parameter], check=True, stdout=subprocess.DEVNULL)
                subprocess.run([exe, "--glb-bilder", d / "bilder", "--glb", d / "model.glb", "--bc7", "normal"], check=True, stdout=subprocess.DEVNULL)
                if ziel.exists():
                    shutil.rmtree(ziel)
                shutil.copytree(d, ziel)
        if fahrzeug and "meshes" in glb(ziel / "model.glb"):
            subprocess.run([spiel, "--modell-fertig", name, "--welt", welt], check=True, stdout=subprocess.DEVNULL)
            kleiner(ziel)
        if name.startswith(("munster_kiefer", "munster_birke", "munster_wacholder")):
            subprocess.run([spiel, "--modell-fertig", name, "--welt", welt], check=True, stdout=subprocess.DEVNULL)
        # (the pictures lie in the glTF and as textures besides)
        if (ziel / "tex").exists():
            shutil.rmtree(ziel / "tex")
        print(f"{name}: {sum(p.stat().st_size for p in ziel.rglob('*') if p.is_file()) / 1e6:.1f} MB", flush=True)


main()

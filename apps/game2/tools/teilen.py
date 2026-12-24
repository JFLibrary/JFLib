"""(L2 platte, P1 and P4; docs/ENGINE_LEISTUNG.md "Umsetzung L2: Platte, Teil 1") what munster.py and welt.py do last with a bake: every
texture once by its content in WELT/texturen, only with the levels the game reads, packed with Zstandard (modeltool --bilder-teilen),
and the pictures the glTF files carry besides out of them (the game reads the textures; a model.glb keeps its meshes and materials).

    python apps/game2/tools/teilen.py WELT [--munster] [--zstd 19] [--modeltool build/release/win/modeltool.exe]

(alone: an existing bake made so; --munster: with the sizes the training area's game takes.)
"""
import json
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
# a picture of one texel: what stands in a model.glb for a picture that lies beside it as a texture
LEER = bytes.fromhex("89504e470d0a1a0a0000000d4948445200000001000000010802000000907753de0000000c49444154789c63606060000000040001f61738550000000049454e44ae426082")
# the level of Zstandard the bakes take (the game unpacks every level at the same speed; 19 packs a few per cent better than 9)
ZSTD = "19"


def glb_lesen(p):
    """a .glb -> (its JSON, its binary chunk)"""
    b = p.read_bytes()
    n = struct.unpack("<I", b[12:16])[0]
    j = json.loads(b[20:20 + n])
    rest = b[20 + n:]
    binaer = rest[8:8 + struct.unpack("<I", rest[:4])[0]] if len(rest) >= 8 else b""
    return j, binaer


def glb_schreiben(p, j, binaer):
    t = json.dumps(j, separators=(",", ":")).encode()
    t += b" " * (-len(t) % 4)
    b = binaer + bytes(-len(binaer) % 4)
    p.write_bytes(struct.pack("<4sII", b"glTF", 2, 28 + len(t) + len(b)) + struct.pack("<I4s", len(t), b"JSON") + t + struct.pack("<I4s", len(b), b"BIN\0") + b)


def ohne_bilder(p):
    """the pictures of a model.glb replaced by one texel each (its meshes, materials and everything else stay) -> bytes saved"""
    j, binaer = glb_lesen(p)
    bilder = {i["bufferView"] for i in j.get("images", []) if "bufferView" in i}
    if not bilder or all(j["bufferViews"][v]["byteLength"] == len(LEER) for v in bilder):
        return 0
    neu = bytearray()
    for k, v in enumerate(j["bufferViews"]):
        if k in bilder:
            continue
        alt = v.get("byteOffset", 0)
        neu += bytes(-len(neu) % 16)
        stueck = binaer[alt:alt + v["byteLength"]]
        v["byteOffset"] = len(neu)
        neu += stueck
    neu += bytes(-len(neu) % 16)
    leer = len(neu)
    neu += LEER
    for k in bilder:
        j["bufferViews"][k] = {"buffer": 0, "byteOffset": leer, "byteLength": len(LEER)}
    for i in j["images"]:
        if "bufferView" in i:
            i["mimeType"] = "image/png"
    j["buffers"] = [{"byteLength": len(neu)}]
    vorher = p.stat().st_size
    glb_schreiben(p, j, bytes(neu))
    return vorher - p.stat().st_size


def bilder_weg(welt):
    """every model.glb of a world with textures beside it without its pictures, and the PNGs a bake left in its tex/ (the game
    reads neither) -> (files, bytes saved)"""
    n, gespart = 0, 0
    for liste in sorted(welt.glob("*/bilder/liste.txt")) + sorted(welt.glob("*/*/bilder/liste.txt")):
        g = liste.parent.parent / "model.glb"
        if g.exists():
            s = ohne_bilder(g)
            n += bool(s)
            gespart += s
        t = liste.parent.parent / "tex"
        if t.is_dir() and all(x.suffix == ".png" for x in t.iterdir()):
            gespart += sum(x.stat().st_size for x in t.iterdir())
            shutil.rmtree(t)
    return n, gespart


# ---- the sizes the training area's game takes (apps/game2/src/fuhrpark.rs Vorrat::texturen, bild_munster.rs Teile::neu: keep in step)
TEXEL, TEXEL_KLEIN = 512, 256
PFLANZEN, TEXEL_PFLANZE = ("kiefer_", "birke_", "wacholder_", "heide_", "gras_", "pflanze_"), 2048
VORLAGE, TEXEL_VORLAGE = "vorlage_", 1024
GROSS = ("bahn_rot", "bahn_hell", "eiche_hell", "lack_farbe", "fell", "wagenholz", "wagenbrett", "eiche")


def arten():
    """the files of game2_core's kinds (Art::datei, crates/game2_core/arten.rs)"""
    t = (ROOT / "apps/game2/crates/game2_core/arten.rs").read_text(encoding="utf-8")
    block = t[t.index("arten! {"):]
    return re.findall(r"^\s+[A-Z]\w* \"([a-z0-9_]+)\"", block[:block.index("\n}")], re.M)


def kappen_munster(aus, datei):
    """per texture of the training area's models the largest size the game takes of it, into `datei` -> how many"""
    dateien = arten()
    ist_panzer = lambda n: any(n == a or n.startswith(a + "_") for a in dateien)
    zeilen = {}
    for o in sorted(p for p in aus.iterdir() if (p / "bilder/liste.txt").exists() and (p / "model.glb").exists()):
        waffe = o.name.startswith("munster_waffe")
        if waffe:
            # (the weapons after J4FF's models: their own pictures; the others' whole)
            mindestens = 0
        elif o.name.startswith("munster_"):
            # (bild_munster.rs: the ground at 1024 texels at least, the rest of the map at 512)
            mindestens = 1024 if o.name == "munster_boden" else 512
        elif ist_panzer(o.name):
            mindestens = 0
        else:
            # (a model no part of the game reads as such: all its levels)
            continue
        j, _ = glb_lesen(o / "model.glb")
        quelle = lambda t: j["textures"][t["index"]].get("source") if t else None
        for m in j.get("materials", []):
            name = m.get("name", "")
            if waffe and not name.startswith(VORLAGE):
                continue
            n = TEXEL if name in GROSS else TEXEL_KLEIN
            if name.startswith("panzer_"):
                n = TEXEL
            elif ist_panzer(name) or ist_panzer(o.name):
                n = 2 * TEXEL if name.endswith(("_tarn", "_lack")) else TEXEL
            n = TEXEL_PFLANZE if name.startswith(PFLANZEN) else TEXEL_VORLAGE if name.startswith(VORLAGE) else max(n, mindestens)
            q = m.get("pbrMetallicRoughness", {})
            for t, art, k in ((q.get("baseColorTexture"), "farbe", n), (m.get("normalTexture"), "daten", n), (q.get("metallicRoughnessTexture"), "daten", n // 2)):
                i = quelle(t)
                if i is not None:
                    rel = f"{o.name}/bilder/{i}_{art}.ktx2"
                    zeilen[rel] = max(zeilen.get(rel, 0), k)
    datei.write_text("".join(f"{k}\t{v}\n" for k, v in sorted(zeilen.items())), encoding="utf-8", newline="\n")
    return len(zeilen)


def teilen(welt, exe, munster=False, zstd=ZSTD):
    """the textures of a world's models into WELT/texturen once each (modeltool --bilder-teilen), the pictures out of the glTF files"""
    n, gespart = bilder_weg(welt)
    if gespart:
        print(f"  {n} model.glb ohne ihre Bilder (und PNG-Reste weg): {gespart / 1e6:.1f} MB weniger", flush=True)
    with tempfile.TemporaryDirectory() as t:
        extra = []
        if munster:
            k = Path(t) / "kappen.txt"
            kappen_munster(welt, k)
            extra = ["--kappen", k]
        r = subprocess.run([exe, "--bilder-teilen", welt, *extra, *(["--zstd", zstd] if zstd else [])], capture_output=True, text=True, encoding="utf-8", errors="replace")
    print("  " + (r.stdout + r.stderr).strip(), flush=True)
    if r.returncode:
        raise SystemExit(f"modeltool --bilder-teilen {welt}: {r.returncode}")


def main():
    a = sys.argv[1:]
    arg = lambda n, d: a[a.index(n) + 1] if n in a else d
    welt = Path(a[0])
    teilen(welt, ROOT / arg("--modeltool", "build/release/win/modeltool.exe"), "--munster" in a, None if arg("--zstd", ZSTD) == "0" else arg("--zstd", ZSTD))


if __name__ == "__main__":
    main()

"""Compares two runs of `game2 --speicher --uebungsplatz --fahrt DIR` frame by frame (L1, docs/ENGINE_LEISTUNG.md "Im Speicher").

    python -u apps/game2/tools/mipvergleich.py REF_DIR TEST_DIR [--png OUT_DIR] [--worst N]

REF_DIR: a run with every texture at its full size; TEST_DIR: the same path with streamed textures (--mip-strom).  Per frame the
share of pixels whose largest channel differs by more than 8 and by more than 24 of 255, and the PSNR (RGB); per path (gehen,
fahren, sprung) the median, the 95th percentile and the largest.  --png: per path a sheet of the N frames that differ most (the
reference above, the streamed one in the middle, the difference four times brighter below), and one of the frames right after
the jump.  Needs numpy; writes PNGs itself (zlib).
"""

import argparse
import os
import struct
import zlib

import numpy as np


def read(path, w, h):
    # (the frames are BGRA, as the GPU view)
    return np.fromfile(path, dtype=np.uint8).reshape(h, w, 4)[:, :, [2, 1, 0]]


def png(path, img):
    h, w, _ = img.shape
    raw = b"".join(b"\x00" + img[y].tobytes() for y in range(h))

    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xffffffff)

    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
                + chunk(b"IDAT", zlib.compress(raw, 6)) + chunk(b"IEND", b""))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("ref")
    ap.add_argument("test")
    ap.add_argument("--png")
    ap.add_argument("--worst", type=int, default=4)
    a = ap.parse_args()
    w, h = map(int, open(os.path.join(a.ref, "groesse.txt")).read().split())
    names = sorted(n for n in os.listdir(a.ref) if n.endswith(".rgba") and os.path.exists(os.path.join(a.test, n)))
    rows = {}
    for n in names:
        r, t = read(os.path.join(a.ref, n), w, h).astype(np.int16), read(os.path.join(a.test, n), w, h).astype(np.int16)
        d = np.abs(r - t).max(axis=2)
        mse = float(((r - t).astype(np.float64) ** 2).mean())
        psnr = 99.0 if mse == 0 else 10 * np.log10(255 * 255 / mse)
        part = n.split("_")[0]
        rows.setdefault(part, []).append((n, float((d > 8).mean() * 100), float((d > 24).mean() * 100), psnr))
    for part, v in rows.items():
        p8 = np.array([x[1] for x in v])
        p24 = np.array([x[2] for x in v])
        ps = np.array([x[3] for x in v])
        worst = max(v, key=lambda x: x[1])
        print(f"{part}: {len(v)} frames; pixels > 8: median {np.median(p8):.3f} %, 95th {np.percentile(p8, 95):.3f} %, max {p8.max():.3f} % "
              f"({worst[0]}); > 24: median {np.median(p24):.3f} %, max {p24.max():.3f} %; PSNR median {np.median(ps):.1f} dB, min {ps.min():.1f} dB")
        if part == "sprung":
            print("  after the jump: " + ", ".join(f"{x[0].split('_')[1][:4]}: {x[1]:.2f}%" for x in v))
        if a.png:
            os.makedirs(a.png, exist_ok=True)
            pick = sorted(v, key=lambda x: -x[1])[:a.worst] if part != "sprung" else v[1:1 + 2 * a.worst:2]
            cols = []
            for n, *_ in sorted(pick):
                r, t = read(os.path.join(a.ref, n), w, h), read(os.path.join(a.test, n), w, h)
                d = np.clip(np.abs(r.astype(np.int16) - t.astype(np.int16)) * 4, 0, 255).astype(np.uint8)
                cols.append(np.concatenate([r, t, d], axis=0))
            if cols:
                sheet = np.concatenate(cols, axis=1)
                png(os.path.join(a.png, f"mip_{part}.png"), sheet)
                print(f"  {os.path.join(a.png, f'mip_{part}.png')}: " + ", ".join(sorted(x[0] for x in pick)))


if __name__ == "__main__":
    main()

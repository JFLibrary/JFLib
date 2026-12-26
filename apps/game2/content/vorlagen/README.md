# J4FF's models and pictures

Author: J4FF. What is in this folder comes from J4FF's game DAY ZERO and is in this public repository with J4FF's permission, which the
repository's owner passed on on 2026-12-23:

- `pflanzen/`: fern and herbs of the wood, the files as they are
- `kacheln/`: made of J4FF's pictures by `tools/vorlagen.py --sammeln`: seamless tiles of the uniforms' cloth, twigs, and the quarter of a
  sheet of plants that a model uses
- `soldaten/`: made of J4FF's soldiers by `tools/soldat_vorlagen.py`: heads, hands, clothes and gear with about half of their triangles, bent
  halfway onto our own figure's measures, with the weights of their bones (`.cell`, `.haut`), and the pictures of all that is not cloth, without
  flags and badges, as JPEG XL
- `waffen/`: made of J4FF's weapons by `tools/waffen_vorlagen.py`: the meshes with their moving parts, packed (`.cell`), and their pictures at
  half the size, as JPEG XL (74 MB for all 58)

These files are J4FF's. The licences of this repository (MIT, Apache-2.0) do not cover them.

Only what the game uses is here. The files name no other author (looked through on 2026-12-23: the models' metadata, the pictures' text
blocks, the pictures themselves for logos and lettering). From the weapons' pictures makers' names, logos and army marks are painted over
(`putzen` in `../vorlagen_waffen.txt`).

Which model takes what: `../vorlagen_munster.txt`, `../vorlagen_stoffe.txt`, `../vorlagen_waffen.txt`. Without this folder the training area bakes from its own
scripts, but for the 58 hand-held weapons and the soldiers: they need it.

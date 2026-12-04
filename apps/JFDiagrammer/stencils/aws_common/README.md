# AWS Architecture Icons in JFDiagrammer

The SVG files in `stencils/aws_*/` are the **AWS Architecture Icons** of Amazon Web Services,
from the official "Icon package" of <https://aws.amazon.com/architecture/icons/> (release
2026-07-31, file `Icon-package_07312026.zip`).

- © Amazon Web Services, Inc. or its affiliates.
- Licensed under the **Creative Commons Attribution-NoDerivs 2.0 Generic** licence
  (CC BY-ND 2.0): <https://creativecommons.org/licenses/by-nd/2.0/>, the text in the repository's
  `licenses/CC-BY-ND-2.0.txt`. The package itself names no
  licence; AWS publishes the same icons under CC BY-ND 2.0 in its repository
  <https://github.com/awslabs/aws-icons-for-plantuml> (README "License Summary" and `LICENSE`).
- AWS and the AWS icons are trademarks of Amazon.com, Inc. or its affiliates. JFDiagrammer is not
  made, endorsed or sponsored by AWS.

**Unchanged.** The files are copied byte for byte (`manifest.txt` lists each with its SHA-256 and
its path in the package; a name with a space or `&` is spelt without). JFDiagrammer converts the
drawing into shape geometry when it builds the stencils (a change of format, which CC BY-ND 2.0
allows); colours, shapes and proportions stay as AWS drew them. The icons are not recoloured by
designs, can only be scaled evenly (LockAspect) and are never combined into new icons; a group
frame places the unchanged group icon at its top left. diagramiotest `stencils/aws/same` draws
every icon in JFDiagrammer and compares it with the SVG file drawn by `lib/img_svg`.

**Not part of JFLib's own licence.** These files stay under CC BY-ND 2.0 and are not covered by the
MIT / Apache-2.0 licence of the rest of the repository. The attribution travels with every built
stencil (document property "Kommentare" / `dc:description`) and is shown under Datei › Info.

**Updates.** A new release of the package goes in with
`python -I apps/JFDiagrammer/stencils/make_aws.py PATH/TO/Icon-package_MMDDYYYY.zip`: the
script writes every `aws_*` folder anew (this README stays); `git diff --stat` shows what AWS
changed. The generated `.master`, `stencil.txt`, `icon.inc`, `frame.inc` and `manifest.txt` are not
edited by hand.

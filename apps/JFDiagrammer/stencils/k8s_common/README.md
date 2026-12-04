# Kubernetes icons in JFDiagrammer

The SVG files in `stencils/kubernetes/` are the **Kubernetes icons** of the Kubernetes project,
from <https://github.com/kubernetes/community/tree/master/icons> at commit
`a620d469b204a55912856084eae1f92a299b4852` (2026-11-18).

- © The Kubernetes Authors.
- The icon set is licensed under a choice of **Apache-2.0** or **CC BY 4.0** (its README, section
  "License"). JFDiagrammer uses it under **Apache License 2.0**; the text is
  `LICENSE-Apache-2.0.txt` beside this file (the repository's `LICENSE`, unchanged).
- Kubernetes is a registered trademark of The Linux Foundation; Helm is a trademark of The Linux
  Foundation. The Kubernetes logo itself is not part of the icon set and not used here.
  JFDiagrammer is not made, endorsed or sponsored by the Kubernetes project or The Linux
  Foundation.

**Unchanged.** The icons of the resources (`icons/svg/resources/unlabeled/`) and of the
infrastructure (`icons/svg/infrastructure_components/unlabeled/`) are copied byte for byte;
`manifest.txt` lists every file with its SHA-256 and its path in the repository. JFDiagrammer
converts the drawing into shape geometry when it builds the stencil (a change of format); colours,
shapes and proportions stay as drawn. The icons are not recoloured by designs and can only be
scaled evenly (LockAspect).

**Modified (Apache-2.0 section 4 b).** The six components of the control plane and the nodes
(`api`, `c-c-m`, `c-m`, `sched`, `kubelet`, `k-proxy`) exist only labeled, with the short name
as SVG text inside the icon. `<name>-nolabel.svg` is that file with its text element removed;
the drawing is otherwise unchanged and a comment at the top of each file says so. The masters
show the component's full name under the icon instead.

**Own drawing.** `helm-chart.svg` (source in this folder, copied into the stencil folder) is the
heptagon and white ring of `pod.svg` (Apache-2.0, see above) with a new sign: an open package
with a sheet, the chart's templates. It is not the Helm logo.

**Not part of JFLib's own licence terms.** The icon files stay under Apache-2.0 with the notices
above; JFLib's MIT / Apache-2.0 licence covers the rest of the repository. The attribution travels
with every built stencil (`notice:` in `stencil.txt`: the document property "Kommentare") and is
shown under Datei › Info. The frames (Cluster, Namespace, Knoten) and everything in the `.master`
files are JFDiagrammer's own.

**Updates.** A newer commit goes in with
`python -I apps/JFDiagrammer/stencils/make_kubernetes.py ICONS` (the folder layout is in the
script's head): it writes `stencils/kubernetes/` and the generated files here anew (this README and
`helm-chart.svg` stay); `git diff --stat` shows what changed. The generated `.master`,
`stencil.txt`, `icon.inc`, `frame.inc`, `manifest.txt` and `LICENSE-Apache-2.0.txt` are not
edited by hand.

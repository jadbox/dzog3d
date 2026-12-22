#!/usr/bin/env python3
"""Phase 9.2a/b: portal-graph spectral analysis for the demo3d room.

Nodes are the complex's 16 m pages over ROOM_MIN..ROOM_MAX plus the two
exterior regions reachable through authored apertures (side door on the
+x wall, outdoor portal on the back wall). Edge weights are aperture area
fractions of the shared page face (interior adjacencies are open plan,
weight 1). We decompose the graph Laplacian and report, per mode, the
inverse participation ratio (IPR = sum(v^4) for unit-norm v; ~1/N means
delocalized, ~1 means localized on one node).

Question (plan doc §2 global stratum): do room modes localize per room at
page granularity strongly enough that spectral transport earns its keep
over the existing GI cascade? Doors open vs closed is the control.
"""

import numpy as np

# Pages: keys (x, z) with page_size 16 over x[-8,8], z[-2,24], y=0 slice.
PAGES = [(-1, -1), (-1, 0), (-1, 1), (0, -1), (0, 0), (0, 1)]
NAMES = [f"page{x},{z}" for x, z in PAGES] + ["east-out", "terrace"]
IDX = {name: i for i, name in enumerate(NAMES)}


def laplacian(doors_open: bool) -> np.ndarray:
    n = len(NAMES)
    w = np.zeros((n, n))

    def edge(a, b, weight):
        i, j = IDX[a], IDX[b]
        w[i, j] += weight
        w[j, i] += weight

    for x, z in PAGES:
        here = f"page{x},{z}"
        if x == -1:
            edge(here, f"page{x + 1},{z}", 1.0)  # open interior (no wall at x=0)
        if (x, z + 1) in PAGES:
            edge(here, f"page{x},{z + 1}", 1.0)  # open interior
    # Side door (x=8 wall, z 14..17, h 2.6) splits across pages z=0 (2 m)
    # and z=1 (1 m); outdoor portal (z=24 wall, x 5..7) from page (0,1).
    door = 1.0 if doors_open else 0.02
    edge("page0,0", "east-out", door * (2.0 * 2.6) / (16.0 * 5.0))
    edge("page0,1", "east-out", door * (1.0 * 2.6) / (16.0 * 5.0))
    edge("page0,1", "terrace", door * (2.0 * 2.6) / (16.0 * 5.0))
    return np.diag(w.sum(axis=1)) - w


def report(label: str, doors_open: bool) -> None:
    values, vectors = np.linalg.eigh(laplacian(doors_open))
    print(f"--- doors {'open' if doors_open else 'closed'} ---")
    for k in range(1, 4):  # skip the constant zero mode
        v = vectors[:, k]
        ipr = float(np.sum(v**4))
        top = int(np.argmax(np.abs(v)))
        print(
            f"mode {k}: lambda={values[k]:.4f} IPR={ipr:.3f} "
            f"(1/N={1.0 / len(NAMES):.3f}) peak={NAMES[top]} |v|={abs(v[top]):.2f}"
        )


if __name__ == "__main__":
    for open_ in (True, False):
        report("", open_)

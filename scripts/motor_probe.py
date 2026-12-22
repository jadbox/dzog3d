#!/usr/bin/env python3
"""Native two-view motor: our own corners + patches -> essential motor.

COLMAP is the oracle, not the instrument. Features are Harris corners with
normalized-cross-correlation patches (no SIFT, no database); the relative
motor is the essential relation solved by the normalized 8-point algorithm
with RANSAC, decomposed into R and a baseline direction. The oracle supplies
its own relative pose from the evidence, so the error is measured, not
assumed.

usage: motor_probe.py <workdir> [pairA] [pairB] [more pairs...]
  e.g. motor_probe.py /mnt/storage/opencode/filmrun_sfm 0001 0003 0001 0006
"""
import json, sys
from pathlib import Path
import numpy as np
from PIL import Image

WORK = Path(sys.argv[1])
PAIRS = sys.argv[2:] or ["0001", "0003"]
SCALE = 0.5          # frames are 1920x1080; work at 960x540
PATCH = 9            # odd patch side
SEARCH = 44          # +/- pixels in the second frame
CORNER_MIN_DIST = 7
MAX_CORNERS = 900
RANSAC_ITERS = 600
THRESHOLD_PX = 1.6

ev = json.load(open(WORK / "evidence.json"))
K3 = ev["intrinsics"]
fx, fy, cx, cy = (float(K3["fx"]) * SCALE, float(K3["fy"]) * SCALE,
                  float(K3["cx"]) * SCALE, float(K3["cy"]) * SCALE)
K = np.array([[fx, 0, cx], [0, fy, cy], [0, 0, 1.0]])
Kinv = np.linalg.inv(K)
cams = {c["name"].rsplit(".", 1)[0]: c for c in ev["cameras"]}
print(f"workdir {WORK.name}: {len(cams)} cameras, intrinsics f {fx:.1f} c ({cx:.1f},{cy:.1f})")


def load_gray(stem):
    img = Image.open(WORK / "frames" / f"{stem}.jpg").convert("L")
    img = img.resize((int(img.width * SCALE), int(img.height * SCALE)), Image.BILINEAR)
    return np.asarray(img, float) / 255.0


def harris(gray):
    gy, gx = np.gradient(gray)
    sxx = gx * gx
    syy = gy * gy
    sxy = gx * gy
    k = np.ones(5) / 5.0
    def blur(a):
        return np.apply_along_axis(lambda v: np.convolve(v, k, "same"), 1,
                                   np.apply_along_axis(lambda v: np.convolve(v, k, "same"), 0, a))
    sxx, syy, sxy = blur(sxx), blur(syy), blur(sxy)
    det = sxx * syy - sxy * sxy
    trace = sxx + syy
    response = det - 0.06 * trace * trace
    h, w = response.shape
    pad = CORNER_MIN_DIST
    best = []
    for y in range(pad, h - pad, 3):
        for x in range(pad, w - pad, 3):
            r = response[y, x]
            if r <= 0:
                continue
            local = response[y - pad:y + pad + 1, x - pad:x + pad + 1]
            if r >= local.max():
                best.append((r, x, y))
    best.sort(reverse=True)
    picked = []
    for r, x, y in best:
        if all((x - px) ** 2 + (y - py) ** 2 >= CORNER_MIN_DIST ** 2 for _, px, py in picked):
            picked.append((r, x, y))
        if len(picked) >= MAX_CORNERS:
            break
    return np.array([(x, y) for _, x, y in picked], float)


def norms(a):
    a = a - a.mean()
    n = np.sqrt((a * a).sum())
    return a / n if n > 1e-9 else a


def match(a, b, corners):
    pa = PATCH // 2
    h, w = a.shape
    # Search window patches of b at every pixel (valid region only).
    out = []
    for x, y in corners.astype(int):
        if x < pa or y < pa or x >= w - pa or y >= h - pa:
            continue
        patch = norms(a[y - pa:y + pa + 1, x - pa:x + pa + 1])
        x0, x1 = max(pa, x - SEARCH), min(w - pa, x + SEARCH + 1)
        y0, y1 = max(pa, y - SEARCH), min(h - pa, y + SEARCH + 1)
        if x1 - x0 < 3 or y1 - y0 < 3:
            continue
        # Correlate by sliding dot products via stride tricks (numpy only).
        win = np.lib.stride_tricks.sliding_window_view(b, (PATCH, PATCH))[y0 - pa:y1 - pa, x0 - pa:x1 - pa]
        win = win - win.mean(axis=(2, 3), keepdims=True)
        den = np.sqrt((win * win).sum(axis=(2, 3), keepdims=True))
        score = (win * patch[None, None]).sum(axis=(2, 3)) / np.maximum(den[:, :, 0, 0], 1e-9)
        iy, ix = np.unravel_index(np.argmax(score), score.shape)
        best = float(score[iy, ix])
        if best < 0.62:
            continue
        out.append((x, y, x0 + ix, y0 + iy, best))
    return np.array(out, float)


def skew(t):
    return np.array([[0, -t[2], t[1]], [t[2], 0, -t[0]], [-t[1], t[0], 0]])


def eight_point(pa, pb):
    # Hartley normalization: the condition number is the solve's fate.
    def normalize(p):
        c = p.mean(axis=0)
        d = np.sqrt(((p - c) ** 2).sum(axis=1)).mean()
        s = np.sqrt(2) / max(d, 1e-9)
        T = np.array([[s, 0, -s * c[0]], [0, s, -s * c[1]], [0, 0, 1.0]])
        q = (T @ np.c_[p, np.ones(len(p))].T).T
        return q[:, :3], T
    qa, Ta = normalize(pa)
    qb, Tb = normalize(pb)
    A = np.array([[xb * xa, xb * ya, xb, yb * xa, yb * ya, yb, xa, ya, 1.0]
                  for (xa, ya, _), (xb, yb, _) in zip(qa, qb)])
    _, _, Vt = np.linalg.svd(A)
    F = Vt[-1].reshape(3, 3)
    U, S, Vt = np.linalg.svd(F)
    S[2] = 0
    F = U @ np.diag(S) @ Vt
    E = Tb.T @ F @ Ta
    U, S, Vt = np.linalg.svd(E)
    S[2] = 0
    E = U @ np.diag(S) @ Vt
    return E



def pair_motor(a_stem, b_stem):
    """One relative motor from our own correspondences."""
    a_img, b_img = load_gray(a_stem), load_gray(b_stem)
    corners = harris(a_img)
    m = match(a_img, b_img, corners)
    if len(m) < 12:
        return None
    pa = (Kinv @ np.c_[m[:, 0], m[:, 1], np.ones(len(m))].T).T[:, :2]
    pb = (Kinv @ np.c_[m[:, 2], m[:, 3], np.ones(len(m))].T).T[:, :2]
    best = None
    rng = np.random.default_rng(7)
    for _ in range(RANSAC_ITERS):
        pick = rng.choice(len(pa), 8, replace=False)
        try:
            E = eight_point(pa[pick], pb[pick])
        except np.linalg.LinAlgError:
            continue
        pa_h = np.c_[pa, np.ones(len(pa))]
        pb_h = np.c_[pb, np.ones(len(pb))]
        d = np.abs(np.einsum("ij,ij->i", pb_h, (E @ pa_h.T).T))
        inliers = d < THRESHOLD_PX / fx
        if best is None or inliers.sum() > best[0]:
            best = (int(inliers.sum()), E, inliers)
    count, E, inliers = best
    # Local optimisation: refit the essential on the inliers and rescore; a
    # degenerate eight-point draw is common on foliage, and one refit removes
    # most of them.
    for _ in range(2):
        if inliers.sum() < 8:
            break
        E = eight_point(pa[inliers], pb[inliers])
        pa_h = np.c_[pa, np.ones(len(pa))]
        pb_h = np.c_[pb, np.ones(len(pb))]
        d = np.abs(np.einsum("ij,ij->i", pb_h, (E @ pa_h.T).T))
        new = d < THRESHOLD_PX / fx
        if new.sum() <= inliers.sum():
            break
        inliers = new
    count = int(inliers.sum())
    R, t = decompose(E, pa[inliers], pb[inliers])
    return R, t, len(corners), len(m), count



def decompose(E, pa, pb):
    U, _, Vt = np.linalg.svd(E)
    if np.linalg.det(U) < 0:
        U = -U
    if np.linalg.det(Vt) < 0:
        Vt = -Vt
    W = np.array([[0, -1, 0], [1, 0, 0], [0, 0, 1.0]])
    best = None
    for R in (U @ W @ Vt, U @ W.T @ Vt):
        for t in (U[:, 2], -U[:, 2]):
            # Cheirality: triangulate and count points in front of both cameras.
            P1 = np.c_[np.eye(3), np.zeros(3)]
            P2 = np.c_[R, t]
            good = 0
            for A, B in zip(pa, pb):
                M = np.array([A[0] * P1[2] - P1[0], A[1] * P1[2] - P1[1],
                              B[0] * P2[2] - P2[0], B[1] * P2[2] - P2[1]])
                _, _, Vt2 = np.linalg.svd(M)
                X = Vt2[-1]
                if X[3] == 0:
                    continue
                X = X[:3] / X[3]
                X2 = R @ X + t
                if X[2] > 0 and X2[2] > 0:
                    good += 1
            if best is None or good > best[0]:
                best = (good, R, t)
    return best[1], best[2] / max(np.linalg.norm(best[2]), 1e-9)


def rotation(q):
    w, x, y, z = q
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ])


def angle(a, b):
    a = a / max(np.linalg.norm(a), 1e-12)
    b = b / max(np.linalg.norm(b), 1e-12)
    return float(np.degrees(np.arccos(np.clip(abs(float(a @ b)), -1.0, 1.0))))



# Self-test of the algebra: a known motor, random corpuscles, no oracle.
if "--self-test" in sys.argv:
    rng = np.random.default_rng(3)
    ax = np.array([0.3, -0.8, 0.5]); ax /= np.linalg.norm(ax)
    ang = np.radians(4.0)
    Kk = np.array([[0, -ax[2], ax[1]], [ax[2], 0, -ax[0]], [-ax[1], ax[0], 0]])
    R_true = np.eye(3) + np.sin(ang) * Kk + (1 - np.cos(ang)) * (Kk @ Kk)
    t_true = np.array([0.9, 0.05, -0.1]); t_true /= np.linalg.norm(t_true)
    X = rng.uniform([-2, -1, 4], [2, 1, 9], size=(300, 3))
    pa = (R_true.T @ (X - t_true).T).T  # camera A = world; camera B motor (R,t)
    pb = (X - t_true) @ R_true.T * 0 + (X @ R_true.T) - t_true @ R_true.T
    pa = X
    pb = X @ R_true.T + t_true
    pa = (pa / pa[:, 2:3])[:, :2]
    pb = (pb / pb[:, 2:3])[:, :2]
    E = eight_point(pa, pb)
    R_est, t_est = decompose(E, pa, pb)
    rot = float(np.degrees(np.arccos(np.clip((np.trace(R_est.T @ R_true) - 1) / 2, -1, 1))))
    base = angle(t_est, t_true)
    print(f"self-test: rotation err {rot:.4f} deg, baseline dir err {base:.4f} deg")

# Chain mode: compose consecutive pair motors and score the cumulative
# rotation against the oracle. Translation is scale-free in a monocular
# chain, so the gate is rotation drift (the motor's rotor part).
if "--chain" in sys.argv:
    count = int(sys.argv[sys.argv.index("--chain") + 1]) if len(sys.argv) > sys.argv.index("--chain") + 1 else 15
    names = sorted(cams)[:count]
    # A motor is admitted only if its support is broad: few inliers on many
    # matches means the model found foliage, not the world. A rejected pair
    # starts a new segment (the principled form of a dropped frame).
    MIN_INLIERS = 24
    MIN_RATIO = 0.22
    segments = []
    segment = {"start": names[0], "views": 1, "best_cum": 0.0}
    R_est_cum = np.eye(3)
    R_or_cum = np.eye(3)
    print(f"chain {len(names)} views, gate inliers>={MIN_INLIERS} ratio>={MIN_RATIO}")
    for a_stem, b_stem in zip(names, names[1:]):
        out = pair_motor(a_stem.rsplit(".", 1)[0], b_stem.rsplit(".", 1)[0])
        Ra, Rb = rotation(cams[a_stem]["quaternion"]), rotation(cams[b_stem]["quaternion"])
        R_or_cum = Rb @ Ra.T @ R_or_cum
        if out is None or out[4] < MIN_INLIERS or out[4] / max(out[3], 1) < MIN_RATIO:
            segments.append(segment)
            segment = {"start": b_stem, "views": 1, "best_cum": 0.0}
            R_est_cum = np.eye(3)
            R_or_cum = np.eye(3)
            note = "no motor" if out is None else f"rejected ({out[4]}/{out[3]} inliers)"
            print(f"  {a_stem}->{b_stem}: {note} -> new segment at {b_stem}")
            continue
        R_rel, t_rel, n_corner, n_match, n_in = out
        R_est_cum = R_rel @ R_est_cum
        step = float(np.degrees(np.arccos(np.clip((np.trace(R_rel.T @ (Rb @ Ra.T)) - 1) / 2, -1, 1))))
        cum = float(np.degrees(np.arccos(np.clip((np.trace(R_est_cum.T @ R_or_cum) - 1) / 2, -1, 1))))
        segment["views"] += 1
        segment["best_cum"] = cum
        print(f"  {a_stem}->{b_stem}: corners {n_corner}, matches {n_match}, inliers {n_in}, "
              f"step err {step:.2f} deg, cumulative err {cum:.2f} deg")
    segments.append(segment)
    print("segments:", [(seg["start"], seg["views"], round(seg["best_cum"], 2)) for seg in segments])
    sys.exit(0)

pairs = [(PAIRS[i], PAIRS[i + 1]) for i in range(0, len(PAIRS) - 1, 2)] if len(PAIRS) > 2 else [
    ("0001", "0003")]
for a_stem, b_stem in pairs:
    if a_stem not in cams or b_stem not in cams:
        print(f"pair {a_stem}/{b_stem}: not in evidence")
        continue
    a_img, b_img = load_gray(a_stem), load_gray(b_stem)
    corners = harris(a_img)
    m = match(a_img, b_img, corners)
    if len(m) < 12:
        print(f"pair {a_stem}/{b_stem}: {len(corners)} corners, {len(m)} matches (too few)")
        continue
    pa = (Kinv @ np.c_[m[:, 0], m[:, 1], np.ones(len(m))].T).T[:, :2]
    pb = (Kinv @ np.c_[m[:, 2], m[:, 3], np.ones(len(m))].T).T[:, :2]
    best = None
    rng = np.random.default_rng(7)
    for _ in range(RANSAC_ITERS):
        pick = rng.choice(len(pa), 8, replace=False)
        try:
            E = eight_point(pa[pick], pb[pick])
        except np.linalg.LinAlgError:
            continue
        pa_h = np.c_[pa, np.ones(len(pa))]
        pb_h = np.c_[pb, np.ones(len(pb))]
        d = np.abs(np.einsum("ij,ij->i", pb_h, (E @ pa_h.T).T))
        # Sampson weighting is unnecessary at this tolerance; first-order is fine.
        inliers = d < THRESHOLD_PX / fx
        if best is None or inliers.sum() > best[0]:
            best = (int(inliers.sum()), E, inliers)
    count, E, inliers = best
    R, t = decompose(E, pa[inliers], pb[inliers])
    ca, cb = cams[a_stem], cams[b_stem]
    Ra, Rb = rotation(ca["quaternion"]), rotation(cb["quaternion"])
    Ca, Cb = np.array(ca["center"]), np.array(cb["center"])
    R_oracle = Rb @ Ra.T
    t_oracle = Rb @ (Ca - Cb)
    rot_err = float(np.degrees(np.arccos(np.clip((np.trace(R.T @ R_oracle) - 1) / 2, -1, 1))))
    base_err = angle(t, t_oracle)
    print(f"pair {a_stem}/{b_stem}: corners {len(corners)}, matches {len(m)}, inliers {count} "
          f"({100.0*count/len(m):.0f}%), rotation err {rot_err:.2f} deg, baseline err {base_err:.2f} deg, "
          f"oracle baseline {np.linalg.norm(Cb-Ca):.2f} units")

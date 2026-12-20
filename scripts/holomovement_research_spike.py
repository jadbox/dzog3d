#!/usr/bin/env python3
"""HV2 research-lane spike: which mathematical extensions are worth carrying?

This is a small, deterministic numerical probe of the five candidate refinements
proposed for Holomovement v2. It does not implement the engine core; it tests
basic algebraic/numerical viability so tasks.md can rank what enters HM2-HM6.

Run:
  python3 scripts/holomovement_research_spike.py [--out FILE]
"""
from __future__ import annotations

import argparse
import json
import time
from pathlib import Path

import numpy as np


def rel(a, b):
    denom = max(float(np.linalg.norm(a)), float(np.linalg.norm(b)), 1e-30)
    return float(np.linalg.norm(a - b) / denom)


def dirac_gamma():
    sx = np.array([[0, 1], [1, 0]], dtype=complex)
    sy = np.array([[0, -1j], [1j, 0]], dtype=complex)
    sz = np.array([[1, 0], [0, -1]], dtype=complex)
    eye = np.eye(2, dtype=complex)
    zero = np.zeros((2, 2), dtype=complex)
    ax = np.block([[zero, sx], [sx, zero]])
    ay = np.block([[zero, sy], [sy, zero]])
    az = np.block([[zero, sz], [sz, zero]])
    beta = np.block([[eye, zero], [zero, -eye]])
    return ax, ay, az, beta


def spike_r1():
    """Discrete Clifford-Dirac complex on a gauge-connected 3D lattice."""
    n = 4
    cells = n**3
    dim = cells * 4
    ax, ay, az, beta = dirac_gamma()
    alphas = [ax, ay, az]
    mass = 0.35
    flux = 0.23  # uniform magnetic flux per x-y plaquette

    def idx(x, y, z):
        return ((x % n) * n + (y % n)) * n + (z % n)

    # Links U_j(x): a uniform vector potential A_x = -B y in the x-y plane.
    def link(axis, x, y, z):
        if axis == 0:
            return np.exp(1j * flux * y)
        return 1.0 + 0.0j

    # Dense Hermitian graph Dirac: D = m beta + sum_j alpha_j (i/2)(T_j - T_j^+)
    D = np.zeros((dim, dim), dtype=complex)
    for c in range(cells):
        x = c // (n * n)
        y = (c // n) % n
        z = c % n
        base = c * 4
        D[base : base + 4, base : base + 4] += mass * beta
        for axis, alpha in enumerate(alphas):
            nb = [x, y, z]
            nb[axis] = (nb[axis] + 1) % n
            c_fwd = idx(*nb)
            u = link(axis, x, y, z)
            # (i/2)(T - T^+): T_{c, c_fwd} = u
            block = (0.5j * u) * alpha
            D[base : base + 4, c_fwd * 4 : c_fwd * 4 + 4] += block
            D[c_fwd * 4 : c_fwd * 4 + 4, base : base + 4] += np.conj(block).T
    herm_err = float(np.linalg.norm(D - D.conj().T) / max(np.linalg.norm(D), 1e-30))

    # Cayley step is exactly unitary for Hermitian D.
    dt = 0.1
    lhs = np.eye(dim, dtype=complex) + 0.5j * dt * D
    rhs = np.eye(dim, dtype=complex) - 0.5j * dt * D
    U = np.linalg.solve(lhs, rhs)
    unitary_err = float(np.linalg.norm(U.conj().T @ U - np.eye(dim)))

    # Spectrum: lowest |eigenvalue| and gap.
    ev = np.linalg.eigvalsh(D)
    abs_ev = np.sort(np.abs(ev))
    lowest = float(abs_ev[0])
    positive = np.sort(np.abs(ev[ev > 0.0]))
    gap = float(positive[1] - positive[0]) if len(positive) > 1 else 0.0

    # Plaquette holonomy for flux=0.23 vs zero-flux control: product of the
    # four gauge links around one x-y plaquette (forward x, forward y,
    # backward x, backward y).
    def hole(x, y, z, b):
        p = np.exp(1j * b * y)            # x link at (x, y)
        p *= 1.0                          # y link at (x+1, y)
        p *= np.exp(-1j * b * (y + 1))    # backward x link at (x+1, y+1)
        p *= 1.0                          # backward y link at (x, y+1)
        return float(np.angle(p))

    h0 = abs(hole(0, 0, 0, 0.0))
    hb = abs(hole(0, 0, 0, flux))

    nnz = int(np.count_nonzero(D))
    nnz_per_row = float(nnz / dim)
    sparse_bytes_64cube = int((64**3) * 4 * nnz_per_row * (8 + 4))

    # p-set / region dual pairing invariant under e' = alpha e M, r' = alpha^-T r M^-T.
    rng = np.random.default_rng(7)
    p_dim, i_dim = 4, 6
    alpha = rng.normal(size=(p_dim, p_dim)) + 1j * rng.normal(size=(p_dim, p_dim))
    M = rng.normal(size=(i_dim, i_dim)) + 1j * rng.normal(size=(i_dim, i_dim))
    # keep well-conditioned
    alpha = alpha / np.linalg.norm(alpha) + np.eye(p_dim)
    M = M / np.linalg.norm(M) + np.eye(i_dim)
    e = rng.normal(size=(p_dim, i_dim)) + 1j * rng.normal(size=(p_dim, i_dim))
    r = rng.normal(size=(i_dim, p_dim)) + 1j * rng.normal(size=(i_dim, p_dim))
    invariant = np.trace(r @ e)
    e2 = alpha @ e @ M
    r2 = np.linalg.inv(M) @ r @ np.linalg.inv(alpha)
    invariant2 = np.trace(r2 @ e2)
    dual_err = float(abs(invariant - invariant2) / max(abs(invariant), 1e-30))

    return {
        "dim": dim,
        "cells": cells,
        "spinor_sector": 4,
        "nnz": nnz,
        "nnz_per_row": nnz_per_row,
        "hermitian_error": herm_err,
        "cayley_unitary_error": unitary_err,
        "lowest_abs_eigenvalue": lowest,
        "positive_gap": gap,
        "holonomy_zero_flux": h0,
        "holonomy_flux": hb,
        "dual_pairing_error": dual_err,
        "sparse_bytes_64cube_complex64": sparse_bytes_64cube,
        "elapsed_s": None,
    }


def spike_r2():
    """Projective/gauge-invariant active information."""
    n = 32
    x = np.linspace(-1.0, 1.0, n)
    X, Y = np.meshgrid(x, x, indexing="ij")
    # smooth nonvanishing complex field
    psi = (1.0 + 0.25 * np.sin(np.pi * X)) + 1j * (0.2 * np.cos(np.pi * Y))
    eta = 0.12  # form parameter
    psi_form = np.exp(-0.5 * (X**2 + Y**2) / eta**2) + 0.1j * np.exp(
        -0.5 * ((X - 0.3) ** 2 + (Y + 0.2) ** 2) / (eta * 1.3) ** 2
    )

    def Q_and_current(z):
        R = np.abs(z)
        # interior mask avoids boundary
        lap = np.zeros_like(R)
        lap[1:-1, 1:-1] = (
            R[2:, 1:-1] + R[:-2, 1:-1] + R[1:-1, 2:] + R[1:-1, :-2] - 4 * R[1:-1, 1:-1]
        )
        Q = -0.5 * lap / np.maximum(R, 1e-12)
        # current j = Im(conj(z) grad z) / |z|^2
        gx = np.zeros_like(z)
        gy = np.zeros_like(z)
        gx[1:-1, :] = (z[2:, :] - z[:-2, :]) / (2 * (x[1] - x[0]))
        gy[:, 1:-1] = (z[:, 2:] - z[:, :-2]) / (2 * (x[1] - x[0]))
        jx = np.imag(np.conj(z) * gx) / np.maximum(np.abs(z) ** 2, 1e-12)
        jy = np.imag(np.conj(z) * gy) / np.maximum(np.abs(z) ** 2, 1e-12)
        return Q, jx, jy

    Q0, jx0, jy0 = Q_and_current(psi)
    scale = 4.7
    phase = 1.9
    Q1, jx1, jy1 = Q_and_current(scale * np.exp(1j * phase) * psi)
    Qscale_err = rel(Q0, Q1)
    jscale_err = rel(np.stack([jx0, jy0]), np.stack([jx1, jy1]))
    Qf, jxf, jyf = Q_and_current(psi_form)
    Qform_delta = rel(Q0, Qf)
    jform_delta = rel(np.stack([jx0, jy0]), np.stack([jxf, jyf]))
    return {
        "q_scale_phase_error": Qscale_err,
        "current_scale_phase_error": jscale_err,
        "q_form_delta": Qform_delta,
        "current_form_delta": jform_delta,
    }


def spike_r3():
    """Certified hierarchical whole algebra / truncation cost."""
    N = 8
    dim = 1 << N
    rng = np.random.default_rng(3)

    def bipartition_singular(vec):
        half = N // 2
        return np.linalg.svd(vec.reshape(1 << half, 1 << half), compute_uv=False)

    ghz = np.zeros(dim, dtype=complex)
    ghz[0] = 1 / np.sqrt(2)
    ghz[-1] = 1 / np.sqrt(2)
    prod = np.zeros(dim, dtype=complex)
    prod[0] = 1.0
    rand = rng.normal(size=dim) + 1j * rng.normal(size=dim)
    rand /= np.linalg.norm(rand)

    def errors(s):
        total = s @ s
        out = {}
        for rank in (1, 2, 4, 8):
            if rank > len(s):
                continue
            kept = np.sum(s[:rank] ** 2)
            out[str(rank)] = float(np.sqrt(max(0.0, 1.0 - kept / total)))
        out["rank"] = int(np.sum(s > 1e-12))
        return out

    return {
        "n_qubits": N,
        "dense_complex64_bytes_n8": int(dim * 8),
        "dense_complex64_bytes_n16": int((1 << 16) * 8),
        "mps_bond4_complex64_bytes_n16_estimate": int(16 * 4 * 4 * 2 * 8),
        "product_errors": errors(bipartition_singular(prod)),
        "ghz_errors": errors(bipartition_singular(ghz)),
        "random_errors": errors(bipartition_singular(rand)),
        "random_singular_ratio_8_over_1": float(
            bipartition_singular(rand)[7] / bipartition_singular(rand)[0]
        ),
    }


def spike_r4():
    """Causal unfold vs adjoint re-enfold; no-signalling marginal."""
    rng = np.random.default_rng(11)
    d = 64
    A = rng.normal(size=(d, d)) + 1j * rng.normal(size=(d, d))
    H = 0.5 * (A + A.conj().T)
    E, V = np.linalg.eigh(H)
    dt = 0.07
    T = V @ np.diag(np.exp(-1j * E * dt)) @ V.conj().T
    unit_err = rel(T.conj().T @ T, np.eye(d))
    psi = rng.normal(size=d) + 1j * rng.normal(size=d)
    psi /= np.linalg.norm(psi)
    y = rng.normal(size=d) + 1j * rng.normal(size=d)
    y /= np.linalg.norm(y)
    loss = lambda z: float(np.linalg.norm(T @ z - y) ** 2)
    # Wirtinger gradient wrt conj psi is T^dagger (T psi - y); check one coordinate
    r = T @ psi - y
    grad = T.conj().T @ r
    eps = 1e-6
    coordinate = 3
    pert = np.zeros(d, dtype=complex)
    pert[coordinate] = 1.0
    fd = (loss(psi + eps * pert) - loss(psi - eps * pert)) / (2 * eps)
    analytic = 2 * np.real(np.conj(grad[coordinate]))
    grad_err = float(abs(fd - analytic) / max(abs(fd), abs(analytic), 1e-12))

    # no-signalling: local unitary on A does not change reduced B marginal
    sx = np.array([[0, 1], [1, 0]], dtype=complex)
    I = np.eye(2, dtype=complex)
    h = np.array([[1, 1], [1, -1]], dtype=complex) / np.sqrt(2)
    bell = np.zeros(4, dtype=complex)
    bell[0] = bell[3] = 1 / np.sqrt(2)
    theta = 0.65
    LA = np.cos(theta) * I - 1j * np.sin(theta) * sx
    Uloc = np.kron(LA, I)
    bell2 = Uloc @ bell
    def reduced_B(v):
        m = v.reshape(2, 2)
        return m.T @ m.conj()
    margin_err = float(np.linalg.norm(reduced_B(bell) - reduced_B(bell2)))
    return {
        "unitary_error": unit_err,
        "adjoint_gradient_error": grad_err,
        "local_marginal_error": margin_err,
    }


def spike_r5():
    """Channel dilation provenance: explicit record/environment channels."""
    I = np.eye(2, dtype=complex)
    sx = np.array([[0, 1], [1, 0]], dtype=complex)
    # (S, A, E) |+ 0 0> -> CNOT S->A -> CNOT A->E
    zero = np.array([1.0, 0.0], dtype=complex)
    plus = np.array([1.0, 1.0], dtype=complex) / np.sqrt(2)
    state = np.kron(np.kron(plus, zero), zero)
    def cnot(control, target, n=3):
        U = np.eye(1 << n, dtype=complex)
        # swap |control=1,target=0> and |control=1,target=1> indices
        for i in range(1 << n):
            if (i >> (n - 1 - control)) & 1 and not ((i >> (n - 1 - target)) & 1):
                j = i | (1 << (n - 1 - target))
                U[i, i] = 0
                U[j, j] = 0
                U[i, j] = 1
                U[j, i] = 1
        return U
    state = cnot(0, 1) @ state
    state = cnot(1, 2) @ state
    # branch states for environment E=0/1
    branches = []
    for e in (0, 1):
        mask = np.zeros((1 << 3, 1 << 2), dtype=complex)
        # select E basis and project S,A
        for sa in range(4):
            idx = (sa << 1) | e
            mask[idx, sa] = 1.0
        vec = mask.conj().T @ state
        branches.append(vec)
    overlap = float(abs(np.vdot(branches[0], branches[1])))
    norm = float(np.linalg.norm(state))
    return {
        "state_norm": norm,
        "branch_overlap": overlap,
        "branch_probabilities": [float(np.linalg.norm(b) ** 2) for b in branches],
        "record_channels": 2,
        "observed_only_from_channel": True,
    }


def spike_r6():
    """Super-implicate coherent field: Q/E decay with occupation."""
    # ħ=m=ω=1 coherent state centered at x0=sqrt(2)*alpha with fixed width σ=1/√2.
    xs = np.linspace(-30, 30, 60001)
    out = {}
    for alpha in (1.0, 2.0, 4.0, 8.0, 16.0):
        x0 = np.sqrt(2.0) * alpha
        R = np.exp(-0.5 * (xs - x0) ** 2) * np.pi ** (-0.25)
        lap = np.gradient(np.gradient(R, xs), xs)
        Q = -0.5 * lap / np.maximum(R, 1e-300)
        weight = R**2
        mean_Q = float(np.sum(Q * weight) / np.sum(weight))
        energy = alpha**2 + 0.5
        # max |Q| within the 3σ support around the packet center
        support = np.abs(xs - x0) <= 3 / np.sqrt(2)
        q_max = float(np.max(np.abs(Q[support])))
        out[str(int(alpha))] = {
            "mean_Q": mean_Q,
            "max_Q_in_3sigma": q_max,
            "energy": energy,
            "mean_Q_over_E": abs(mean_Q) / energy,
            "max_Q_over_E": q_max / energy,
        }
    return out


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--out", default="")
    args = p.parse_args()
    out = {"schema": "rheo-holomovement-research-spike/1", "candidates": {}}
    t0 = time.perf_counter()
    for name, fn in [
        ("R1_clifford_dirac_complex", spike_r1),
        ("R2_projective_active_information", spike_r2),
        ("R3_hierarchical_whole_algebra", spike_r3),
        ("R4_two_sided_unfold_reenfold", spike_r4),
        ("R5_channel_dilation_provenance", spike_r5),
        ("R6_super_implicate_coherent_modes", spike_r6),
    ]:
        t = time.perf_counter()
        res = fn()
        res["elapsed_s"] = round(time.perf_counter() - t, 4)
        out["candidates"][name] = res
    out["elapsed_s"] = round(time.perf_counter() - t0, 4)
    if args.out:
        Path(args.out).parent.mkdir(parents=True, exist_ok=True)
        Path(args.out).write_text(json.dumps(out, indent=2) + "\n")
    print(json.dumps(out, indent=2))


if __name__ == "__main__":
    main()

//! T0.9 math-library bake-off. Run with:
//!
//! ```bash
//! cargo bench -p rheo-algebra --features reference,small-dense,dense,sparse,topology,offline
//! ```
//!
//! Prints ns/operation and a correctness check per pair. No competitor is
//! selected here; the ledger records the numbers and the decision.

use std::hint::black_box;
use std::time::Instant;

fn per_iter_ns<F: FnMut()>(iters: u32, mut f: F) -> f64 {
    for _ in 0..3 {
        f();
    }
    let start = Instant::now();
    for _ in 0..iters {
        f();
    }
    start.elapsed().as_secs_f64() * 1.0e9 / f64::from(iters)
}

fn main() {
    dense_eigen();
    sparse_matvec();
    graph_bfs();
    ga_motor();
}

fn dense_eigen() {
    const N: usize = 64;
    let value = |i: usize, j: usize| -> f64 {
        if i == j {
            2.0
        } else if i.abs_diff(j) == 1 {
            -1.0
        } else {
            0.0
        }
    };

    let nalgebra_mat = nalgebra::DMatrix::from_fn(N, N, value);
    let mut nalgebra_vals: Vec<f64> = {
        let eig = nalgebra::linalg::SymmetricEigen::new(nalgebra_mat.clone());
        eig.eigenvalues.as_slice().to_vec()
    };
    nalgebra_vals.sort_by(f64::total_cmp);

    let faer_mat = faer::Mat::<f64>::from_fn(N, N, value);
    let mut faer_vals = faer_mat
        .self_adjoint_eigenvalues(faer::Side::Lower)
        .unwrap();
    faer_vals.sort_by(f64::total_cmp);
    let max_diff = nalgebra_vals
        .iter()
        .zip(&faer_vals)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f64, f64::max);

    let nalgebra_ns = per_iter_ns(50, || {
        black_box(nalgebra::linalg::SymmetricEigen::new(black_box(
            nalgebra_mat.clone(),
        )));
    });
    let faer_ns = per_iter_ns(50, || {
        black_box(
            black_box(&faer_mat)
                .self_adjoint_eigenvalues(faer::Side::Lower)
                .unwrap(),
        );
    });
    println!(
        "dense eigen {N}x{N}: nalgebra {nalgebra_ns:.0} ns, faer {faer_ns:.0} ns, max |Δλ| {max_diff:.2e}"
    );
}

fn grid_triplets(n: usize) -> Vec<(usize, usize, f64)> {
    let mut triplets = Vec::with_capacity(n * n * 5);
    for y in 0..n {
        for x in 0..n {
            let i = y * n + x;
            triplets.push((i, i, 4.0));
            if x + 1 < n {
                triplets.push((i, i + 1, -1.0));
                triplets.push((i + 1, i, -1.0));
            }
            if y + 1 < n {
                triplets.push((i, i + n, -1.0));
                triplets.push((i + n, i, -1.0));
            }
        }
    }
    triplets
}

fn sparse_matvec() {
    const SIDE: usize = 64;
    const N: usize = SIDE * SIDE;

    let sprs_triplets = grid_triplets(SIDE);
    let mut sprs_mat = sprs::TriMat::<f64>::new((N, N));
    for &(row, col, value) in &sprs_triplets {
        sprs_mat.add_triplet(row, col, value);
    }
    let sprs_csr = sprs_mat.to_csr::<usize>();
    sprs_csr
        .check_compressed_structure()
        .expect("sprs structure");
    // Duplicate triplets are summed, not dropped.
    let mut duplicate = sprs::TriMat::<f64>::new((2, 2));
    duplicate.add_triplet(0, 1, 1.0);
    duplicate.add_triplet(0, 1, 2.0);
    let duplicate_csr = duplicate.to_csr::<usize>();
    assert_eq!(duplicate_csr.nnz(), 1);
    assert_eq!(duplicate_csr.get(0, 1), Some(&3.0));

    let faer_triplets: Vec<faer::sparse::Triplet<usize, usize, f64>> = sprs_triplets
        .iter()
        .map(|&(row, col, value)| faer::sparse::Triplet::new(row, col, value))
        .collect();
    let faer_mat =
        faer::sparse::SparseColMat::<usize, f64>::try_new_from_triplets(N, N, &faer_triplets)
            .expect("faer triplets");

    let input: Vec<f64> = (0..N).map(|i| ((i % 7) as f64) - 3.0).collect();
    let sprs_input: ndarray::Array1<f64> = ndarray::Array1::from(input.clone());
    let sprs_out = &sprs_csr * &sprs_input;
    let mut faer_out = faer::Mat::<f64>::zeros(N, 1);
    let faer_input = faer::Mat::<f64>::from_fn(N, 1, |i, _| input[i]);
    faer::sparse::linalg::matmul::sparse_dense_matmul(
        faer_out.as_mut(),
        faer::Accum::Replace,
        faer_mat.as_ref(),
        faer_input.as_ref(),
        1.0,
        faer::Par::Seq,
    );
    let max_diff = (0..N)
        .map(|i| (sprs_out[i] - faer_out[(i, 0)]).abs())
        .fold(0.0f64, f64::max);
    assert!(max_diff < 1.0e-10, "sparse matvec disagreement {max_diff}");

    let sprs_ns = per_iter_ns(200, || {
        black_box(black_box(&sprs_csr) * black_box(&sprs_input));
    });
    let faer_ns = per_iter_ns(200, || {
        faer::sparse::linalg::matmul::sparse_dense_matmul(
            faer_out.as_mut(),
            faer::Accum::Replace,
            black_box(faer_mat.as_ref()),
            faer_input.as_ref(),
            1.0,
            faer::Par::Seq,
        );
        black_box(faer_out.as_ptr());
    });
    println!(
        "sparse matvec {N} nodes ({} nnz): sprs {sprs_ns:.0} ns, faer {faer_ns:.0} ns, max |Δ| {max_diff:.1e}",
        sprs_csr.nnz()
    );
}

fn graph_bfs() {
    const SIDE: usize = 64;
    const N: usize = SIDE * SIDE;
    let mut adjacency = rheo_algebra::Adjacency::new(N);
    let mut petgraph = petgraph::Graph::<(), ()>::new();
    let nodes: Vec<_> = (0..N).map(|_| petgraph.add_node(())).collect();
    for y in 0..SIDE {
        for x in 0..SIDE {
            let i = y * SIDE + x;
            if x + 1 < SIDE {
                adjacency.add_edge(i, i + 1).unwrap();
                petgraph.add_edge(nodes[i], nodes[i + 1], ());
            }
            if y + 1 < SIDE {
                adjacency.add_edge(i, i + SIDE).unwrap();
                petgraph.add_edge(nodes[i], nodes[i + SIDE], ());
            }
        }
    }
    let adjacency_order = adjacency.bfs(0).unwrap();
    let petgraph_order = {
        let mut bfs = petgraph::visit::Bfs::new(&petgraph, nodes[0]);
        let mut order = Vec::new();
        while let Some(node) = bfs.next(&petgraph) {
            order.push(node);
        }
        order
    };
    assert_eq!(adjacency_order.len(), N);
    assert_eq!(petgraph_order.len(), N);

    let adjacency_ns = per_iter_ns(200, || {
        black_box(black_box(&adjacency).bfs(0).unwrap());
    });
    let petgraph_ns = per_iter_ns(200, || {
        let mut bfs = petgraph::visit::Bfs::new(black_box(&petgraph), nodes[0]);
        let mut count = 0usize;
        while bfs.next(black_box(&petgraph)).is_some() {
            count += 1;
        }
        black_box(count);
    });
    println!("graph BFS {N} nodes: adjacency {adjacency_ns:.0} ns, petgraph {petgraph_ns:.0} ns");
}

fn ga_motor() {
    const ITERS: u32 = 200_000;

    let rotor = rheo_algebra::Pga3::rotor([0.0, 0.0, 1.0], std::f32::consts::FRAC_PI_2).unwrap();
    let translator = rheo_algebra::Pga3::translator([1.0, 2.0, 3.0]).unwrap();
    // Rotate first, then translate.
    let motor = translator.geo_mul(&rotor);
    let line = rheo_algebra::Line3::through([1.0, 0.0, 0.0], [2.0, 0.0, 0.0]).unwrap();
    let moved = motor.transform_line(&line).unwrap();
    assert!(
        moved.distance_to_point([1.0, 3.0, 3.0]) < 1.0e-4,
        "in-house motor missed the expected point"
    );
    assert!((moved.unit_direction()[1] - 1.0).abs() < 1.0e-4);

    use clifford::prelude::Transform;
    use clifford::specialized::projective::dim3::{Motor, Point};
    let clifford_motor = Motor::<f64>::from_translation(1.0, 2.0, 3.0)
        * Motor::<f64>::from_rotation_z(std::f64::consts::FRAC_PI_2);
    let point = Point::<f64>::from_cartesian(1.0, 0.0, 0.0);
    let moved_point = clifford_motor.transform(&point).to_cartesian().unwrap();
    assert!((moved_point.0 - 1.0).abs() < 1.0e-9);
    assert!((moved_point.1 - 3.0).abs() < 1.0e-9);
    assert!((moved_point.2 - 3.0).abs() < 1.0e-9);

    let inhouse_ns = per_iter_ns(ITERS, || {
        black_box(black_box(&translator).geo_mul(black_box(&rotor)));
    });
    let clifford_ns = per_iter_ns(ITERS, || {
        black_box(black_box(clifford_motor) * black_box(clifford_motor));
    });
    println!(
        "GA motor compose: in-house Pga3 {inhouse_ns:.1} ns, clifford Motor<f64> {clifford_ns:.1} ns"
    );
}

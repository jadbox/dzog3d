//! T0.9 topology bake-off: dexterior simplicial Betti vs the cubical
//! `ChainComplex`. Run with:
//!
//! ```bash
//! cargo run -p rheo-algebra --features topology --example topology_compare
//! ```

use dex::{Operator, Primal, SimplicialMesh};
use dexterior as dex;
use rheo_algebra::hodge::ChainComplex;
use rheo_algebra::sparse::CsrMatrix;

/// A triangulated square annulus: outer loop 4x4, inner loop 1x1..2x2.
fn dexterior_annulus() -> SimplicialMesh<2> {
    let vertices = vec![
        dex::na::SVector::<f64, 2>::new(0.0, 0.0),
        dex::na::SVector::<f64, 2>::new(4.0, 0.0),
        dex::na::SVector::<f64, 2>::new(4.0, 4.0),
        dex::na::SVector::<f64, 2>::new(0.0, 4.0),
        dex::na::SVector::<f64, 2>::new(1.0, 1.0),
        dex::na::SVector::<f64, 2>::new(2.0, 1.0),
        dex::na::SVector::<f64, 2>::new(2.0, 2.0),
        dex::na::SVector::<f64, 2>::new(1.0, 2.0),
    ];
    let indices = vec![
        0, 1, 5, 0, 5, 4, // bottom
        1, 2, 6, 1, 6, 5, // right
        2, 3, 7, 2, 7, 6, // top
        3, 0, 4, 3, 4, 7, // left
    ];
    SimplicialMesh::<2>::new(vertices, indices)
}

/// Rank by Gauss-Jordan elimination with partial pivoting.
fn rank(mut rows: Vec<Vec<f64>>) -> usize {
    let nrows = rows.len();
    let ncols = rows.first().map_or(0, Vec::len);
    let mut rank = 0;
    for col in 0..ncols {
        let Some(pivot) = (rank..nrows).find(|&r| rows[r][col].abs() > 1.0e-9) else {
            continue;
        };
        rows.swap(rank, pivot);
        let p = rows[rank][col];
        for value in &mut rows[rank][col..] {
            *value /= p;
        }
        for r in 0..nrows {
            if r != rank && rows[r][col].abs() > 0.0 {
                let factor = rows[r][col];
                for c in col..ncols {
                    rows[r][c] -= factor * rows[rank][c];
                }
            }
        }
        rank += 1;
        if rank == nrows {
            break;
        }
    }
    rank
}

/// Extract the dense matrix of `d0` by basis probing.
fn derivative0_matrix(mesh: &SimplicialMesh<2>, rows: usize, cols: usize) -> Vec<Vec<f64>> {
    let op = mesh.d::<0, Primal>();
    let mut matrix = vec![vec![0.0; cols]; rows];
    for col in 0..cols {
        let mut input = mesh.new_zero_cochain::<0, Primal>();
        input.values[col] = 1.0;
        let output = op.apply(&input);
        for (row, value) in output.values.iter().enumerate() {
            matrix[row][col] = *value;
        }
    }
    matrix
}

/// Extract the dense matrix of `d1` by basis probing.
fn derivative1_matrix(mesh: &SimplicialMesh<2>, rows: usize, cols: usize) -> Vec<Vec<f64>> {
    let op = mesh.d::<1, Primal>();
    let mut matrix = vec![vec![0.0; cols]; rows];
    for col in 0..cols {
        let mut input = mesh.new_zero_cochain::<1, Primal>();
        input.values[col] = 1.0;
        let output = op.apply(&input);
        for (row, value) in output.values.iter().enumerate() {
            matrix[row][col] = *value;
        }
    }
    matrix
}

fn dexterior_betti() -> (usize, usize, usize, Vec<usize>) {
    let mesh = dexterior_annulus();
    let v = mesh.simplex_count::<0>();
    let e = mesh.simplex_count::<1>();
    let f = mesh.simplex_count::<2>();
    let d0 = derivative0_matrix(&mesh, e, v);
    let d1 = derivative1_matrix(&mesh, f, e);
    let r0 = rank(d0);
    let r1 = rank(d1);
    let betti = vec![v - r0, e - r0 - r1, f - r1];
    (v, e, f, betti)
}

/// A 3x3 grid of squares with the center cell removed: 16 vertices, 24 edges,
/// 8 faces, one hole.
fn cubical_annulus() -> ChainComplex {
    const SIDE: usize = 3;
    const VERTICES: usize = 4;
    let vid = |x: usize, y: usize| y * VERTICES + x;
    let mut edges: Vec<(usize, usize)> = Vec::new();
    let mut horizontal = vec![vec![0usize; SIDE]; VERTICES];
    for (y, row) in horizontal.iter_mut().enumerate() {
        for (x, slot) in row.iter_mut().enumerate() {
            *slot = edges.len();
            edges.push((vid(x, y), vid(x + 1, y)));
        }
    }
    let mut vertical = vec![vec![0usize; SIDE]; VERTICES];
    for (x, column) in vertical.iter_mut().enumerate() {
        for (y, slot) in column.iter_mut().enumerate() {
            *slot = edges.len();
            edges.push((vid(x, y), vid(x, y + 1)));
        }
    }

    let mut boundary1 = Vec::new();
    for (edge, &(a, b)) in edges.iter().enumerate() {
        boundary1.push((edge, a, -1.0));
        boundary1.push((edge, b, 1.0));
    }
    let boundary1 = CsrMatrix::from_triplets(edges.len(), VERTICES * VERTICES, &boundary1).unwrap();

    let mut boundary2 = Vec::new();
    let mut face = 0;
    for y in 0..SIDE {
        for x in 0..SIDE {
            if x == 1 && y == 1 {
                continue;
            }
            for (edge, sign) in [
                (horizontal[y][x], 1.0),
                (vertical[x + 1][y], 1.0),
                (horizontal[y + 1][x], -1.0),
                (vertical[x][y], -1.0),
            ] {
                boundary2.push((face, edge, sign));
            }
            face += 1;
        }
    }
    let boundary2 = CsrMatrix::from_triplets(face, edges.len(), &boundary2).unwrap();

    ChainComplex::new(
        vec![VERTICES * VERTICES, edges.len(), face],
        vec![
            CsrMatrix::zeros(0, VERTICES * VERTICES),
            boundary1,
            boundary2,
        ],
    )
    .unwrap()
}

fn main() {
    let (v, e, f, dex_betti) = dexterior_betti();
    let cubical = cubical_annulus();
    cubical.validate().expect("cubical d^2 = 0");
    let cub_betti = cubical.betti_numbers();
    println!("dexterior annulus: V={v} E={e} F={f} betti={dex_betti:?}");
    println!(
        "cubical annulus: dims={:?} betti={cub_betti:?} euler={}",
        cubical.dimensions(),
        cubical.euler_characteristic()
    );
    assert_eq!(dex_betti, vec![1, 1, 0], "dexterior Betti mismatch");
    assert_eq!(cub_betti, vec![1, 1, 0], "cubical Betti mismatch");
    println!("agreement: true");
}

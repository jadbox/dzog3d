//! Pre-space p-set/contact complex (§15.10).
//!
//! Regions are extended (positive measure, boundary incidence); no Cartesian
//! point, cell or triangle is primitive here. Field/region duality is the
//! combined transform `e' = alpha e M`; contact locality is an explicit
//! property of `C_ij`, and derived explicate charts refuse irreducible cases.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::complex::{Complex, ComplexMatrix};
use crate::order::OrderHierarchy;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RegionId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Provenance {
    Observed,
    Inferred,
    Hypothesized,
    Unknown,
    Stale,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoundaryLink {
    pub neighbor: RegionId,
    pub orientation: i8,
    pub measure: f64,
}

/// One extended region of the pre-space complex. Its chart embedding (if any)
/// is derived by `local_chart`, never stored here as a Cartesian container.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RegionChart {
    pub id: RegionId,
    pub scale: u8,
    pub rank: u8,
    pub measure: f64,
    pub boundary: Vec<BoundaryLink>,
    pub provenance: Provenance,
    pub uncertainty: f64,
}

impl RegionChart {
    pub fn validate(&self) -> Result<(), String> {
        if self.rank > 8 {
            return Err("region rank exceeds supported pre-space rank".into());
        }
        if !self.measure.is_finite() || self.measure <= 0.0 {
            return Err("region must be extended with positive finite measure".into());
        }
        if !self.uncertainty.is_finite() || !(0.0..=1.0).contains(&self.uncertainty) {
            return Err("region uncertainty is outside [0, 1]".into());
        }
        for link in &self.boundary {
            if link.neighbor == self.id {
                return Err("region boundary cannot link to itself".into());
            }
            if !matches!(link.orientation, -1 | 1) {
                return Err("boundary orientation must be ±1".into());
            }
            if !link.measure.is_finite() || link.measure <= 0.0 {
                return Err("boundary link must have positive measure".into());
            }
        }
        Ok(())
    }
}

/// Field p-sets `e_i^p = ∫_{R_i} φ^p dμ`: one complex vector per region.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PSet {
    pub channels: usize,
    pub values: BTreeMap<RegionId, Vec<Complex>>,
}

impl PSet {
    pub fn new(channels: usize) -> Result<Self, String> {
        if channels == 0 {
            return Err("p-set needs at least one field channel".into());
        }
        Ok(Self {
            channels,
            values: BTreeMap::new(),
        })
    }

    pub fn set(&mut self, region: RegionId, values: Vec<Complex>) -> Result<(), String> {
        if values.len() != self.channels {
            return Err(format!(
                "p-set region {region:?} has {} channels, expected {}",
                values.len(),
                self.channels
            ));
        }
        if values.iter().any(|value| !value.is_finite()) {
            return Err("p-set contains a non-finite value".into());
        }
        self.values.insert(region, values);
        Ok(())
    }

    pub fn values(&self, region: RegionId) -> Option<&[Complex]> {
        self.values.get(&region).map(Vec::as_slice)
    }

    pub fn validate_against(&self, regions: &BTreeSet<RegionId>) -> Result<(), String> {
        if self.channels == 0 {
            return Err("p-set has no channels".into());
        }
        if self.values.len() != regions.len() || !regions.iter().all(|id| self.values.contains_key(id)) {
            return Err("p-set entries must match the region set exactly".into());
        }
        for (region, values) in &self.values {
            if !regions.contains(region) {
                return Err("p-set references an unknown region".into());
            }
            if values.len() != self.channels {
                return Err("p-set channel count disagrees with region record".into());
            }
            if values.iter().any(|value| !value.is_finite()) {
                return Err("p-set contains a non-finite value".into());
            }
        }
        Ok(())
    }

    pub fn matrix(&self, ordered: &[RegionId]) -> Result<ComplexMatrix, String> {
        let mut rows = vec![vec![Complex::ZERO; ordered.len()]; self.channels];
        for (col, region) in ordered.iter().enumerate() {
            let values = self
                .values
                .get(region)
                .ok_or_else(|| format!("p-set missing region {region:?}"))?;
            if values.len() != self.channels {
                return Err("p-set channel count mismatch".into());
            }
            for (row, value) in values.iter().enumerate() {
                rows[row][col] = *value;
            }
        }
        ComplexMatrix::from_rows(&rows)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContactEntry {
    pub from: RegionId,
    pub to: RegionId,
    pub weight: Complex,
}

/// Sparse contact matrix `C_ij` in a chosen representation. A dense complex
/// matrix can represent the same order after an enfoldment transform; the
/// chart/locality gate must respect the representation.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ContactMatrix {
    entries: Vec<ContactEntry>,
}

impl ContactMatrix {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_entries(mut entries: Vec<ContactEntry>) -> Result<Self, String> {
        for entry in &entries {
            if !entry.weight.is_finite() {
                return Err("contact weight is not finite".into());
            }
        }
        entries.sort_by_key(|entry| (entry.from, entry.to));
        if entries.windows(2).any(|pair| pair[0].from == pair[1].from && pair[0].to == pair[1].to) {
            return Err("duplicate contact entry".into());
        }
        Ok(Self { entries })
    }

    pub fn set(&mut self, from: RegionId, to: RegionId, weight: Complex) -> Result<(), String> {
        if !weight.is_finite() {
            return Err("contact weight is not finite".into());
        }
        self.entries.retain(|entry| !(entry.from == from && entry.to == to));
        if weight.norm() > 1.0e-15 {
            self.entries.push(ContactEntry { from, to, weight });
            self.entries.sort_by_key(|entry| (entry.from, entry.to));
        }
        Ok(())
    }

    pub fn get(&self, from: RegionId, to: RegionId) -> Complex {
        self.entries
            .iter()
            .find(|entry| entry.from == from && entry.to == to)
            .map_or(Complex::ZERO, |entry| entry.weight)
    }

    pub fn entries(&self) -> &[ContactEntry] {
        &self.entries
    }

    pub fn validate_against(&self, regions: &BTreeSet<RegionId>) -> Result<(), String> {
        for entry in &self.entries {
            if !regions.contains(&entry.from) || !regions.contains(&entry.to) {
                return Err("contact references an unknown region".into());
            }
            if !entry.weight.is_finite() {
                return Err("contact weight is not finite".into());
            }
        }
        Ok(())
    }

    pub fn neighbors(&self, region: RegionId) -> BTreeSet<RegionId> {
        let mut out = BTreeSet::new();
        for entry in &self.entries {
            if entry.weight.norm() <= 1.0e-15 || entry.from == entry.to {
                continue;
            }
            if entry.from == region {
                out.insert(entry.to);
            }
            if entry.to == region {
                out.insert(entry.from);
            }
        }
        out
    }

    pub fn max_degree(&self) -> usize {
        let mut regions = BTreeSet::new();
        for entry in &self.entries {
            regions.insert(entry.from);
            regions.insert(entry.to);
        }
        regions
            .into_iter()
            .map(|region| self.neighbors(region).len())
            .max()
            .unwrap_or(0)
    }

    pub fn is_symmetric(&self, tolerance: f64) -> bool {
        for entry in &self.entries {
            let reverse = self.get(entry.to, entry.from);
            if (entry.weight - reverse).norm() > tolerance {
                return false;
            }
        }
        true
    }

    pub fn locally_connected(&self, max_neighbors: usize) -> bool {
        max_neighbors > 0
            && self.entries.iter().any(|entry| entry.from != entry.to)
            && self.max_degree() <= max_neighbors
    }

    pub fn locality_residual(&self, max_neighbors: usize) -> f64 {
        if max_neighbors == 0 {
            return 1.0;
        }
        let max_degree = self.max_degree();
        if max_degree <= max_neighbors {
            0.0
        } else {
            (max_degree - max_neighbors) as f64 / max_degree as f64
        }
    }
}

/// Dual field/region transform pair `(alpha^p_q, M^j_i)`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DualTransform {
    pub alpha: ComplexMatrix,
    pub region: ComplexMatrix,
}

impl DualTransform {
    pub fn new(alpha: ComplexMatrix, region: ComplexMatrix) -> Result<Self, String> {
        if region.rows() != region.cols() {
            return Err("region transform must be square".into());
        }
        Ok(Self { alpha, region })
    }

    pub fn inverse(&self) -> Result<Self, String> {
        Ok(Self {
            alpha: self.alpha.inverse()?,
            region: self.region.inverse()?,
        })
    }

    pub fn apply_to_pset(&self, pset: &PSet, ordered: &[RegionId]) -> Result<PSet, String> {
        if self.alpha.cols() != pset.channels {
            return Err("field transform channel count mismatches p-set".into());
        }
        if self.region.rows() != ordered.len() || self.region.cols() != ordered.len() {
            return Err("region transform dimension mismatches ordered regions".into());
        }
        let e = pset.matrix(ordered)?;
        let transformed = self.alpha.matmul(&e)?.matmul(&self.region)?;
        let mut out = PSet::new(transformed.rows())?;
        for (col, region) in ordered.iter().enumerate() {
            let values = (0..transformed.rows())
                .map(|row| transformed.get(row, col))
                .collect();
            out.set(*region, values)?;
        }
        Ok(out)
    }

    /// Transform the contact matrix contravariantly with the region basis:
    /// `C' = M^{-1} C M^{-T}`. A locally connected explicate matrix becomes
    /// dense/complex under an enfoldment transform; the inverse transform
    /// restores the same local contact order (15.25 dual invariance).
    pub fn apply_to_contact(
        &self,
        contact: &ContactMatrix,
        ordered: &[RegionId],
    ) -> Result<ContactMatrix, String> {
        if self.region.rows() != ordered.len() || self.region.cols() != ordered.len() {
            return Err("region transform dimension mismatches ordered regions".into());
        }
        let n = ordered.len();
        let mut index = BTreeMap::new();
        for (slot, region) in ordered.iter().enumerate() {
            index.insert(*region, slot);
        }
        let mut dense = ComplexMatrix::zeros(n, n)?;
        for entry in contact.entries() {
            let Some(&from) = index.get(&entry.from) else {
                return Err("contact entry region outside ordered set".into());
            };
            let Some(&to) = index.get(&entry.to) else {
                return Err("contact entry region outside ordered set".into());
            };
            dense.set(from, to, entry.weight)?;
        }
        let inverse = self.region.inverse()?;
        let transformed = inverse.matmul(&dense)?.matmul(&inverse.transpose())?;
        let mut entries = Vec::new();
        for row in 0..n {
            for col in 0..n {
                let weight = transformed.get(row, col);
                if weight.norm() > 1.0e-12 {
                    entries.push(ContactEntry {
                        from: ordered[row],
                        to: ordered[col],
                        weight,
                    });
                }
            }
        }
        ContactMatrix::from_entries(entries)
    }
}

/// `tr(r e)` dual pairing between region coefficients `r` and p-sets `e`.
pub fn dual_pairing(r: &ComplexMatrix, e: &ComplexMatrix) -> Result<Complex, String> {
    if r.rows() != e.cols() || r.cols() != e.rows() {
        return Err("dual pairing shape mismatch".into());
    }
    let product = r.matmul(e)?;
    let mut trace = Complex::ZERO;
    for index in 0..product.rows() {
        trace += product.get(index, index);
    }
    Ok(trace)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContactChart {
    pub dimension: u8,
    pub coordinates: Vec<[f64; 3]>,
    pub neighbor_distance_cv: f64,
    pub max_neighbors: usize,
}

/// Klein-style explicate hierarchy extracted from a locally-connected contact
/// chart: projective embedding rank -> affine dimension -> metric Gram form.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChartGeometry {
    pub dimension: u8,
    pub projective_rank: u8,
    pub affine_dimension: u8,
    pub metric: [[f64; 3]; 3],
    pub metric_positive_definite: bool,
    pub neighbor_distance_cv: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContactChartError {
    EmptyRegions,
    NotLocallyConnected { max_degree: usize, limit: usize },
    Disconnected,
    DegenerateSpectrum,
    UnsupportedDimension(u8),
}

/// Extract a derived explicate chart from a locally-connected contact matrix.
/// The coordinates are spectral (Laplacian eigenvector) chart projections, not
/// primitive Cartesian data. An irreducible/over-connected matrix refuses.
pub fn local_chart(
    contact: &ContactMatrix,
    ordered: &[RegionId],
    max_neighbors: usize,
) -> Result<ContactChart, ContactChartError> {
    let n = ordered.len();
    if n == 0 {
        return Err(ContactChartError::EmptyRegions);
    }
    let max_degree = contact.max_degree();
    if !contact.locally_connected(max_neighbors) {
        return Err(ContactChartError::NotLocallyConnected {
            max_degree,
            limit: max_neighbors,
        });
    }

    let mut index = BTreeMap::new();
    for (slot, region) in ordered.iter().enumerate() {
        index.insert(*region, slot);
    }
    let mut weights = vec![vec![0.0f64; n]; n];
    for entry in contact.entries() {
        if entry.from == entry.to {
            continue;
        }
        if let (Some(&from), Some(&to)) = (index.get(&entry.from), index.get(&entry.to)) {
            let weight = entry.weight.norm();
            weights[from][to] = weights[from][to].max(weight);
            weights[to][from] = weights[to][from].max(weight);
        }
    }
    // Connectedness check.
    let mut visited = vec![false; n];
    let mut queue = VecDeque::from([0usize]);
    visited[0] = true;
    while let Some(node) = queue.pop_front() {
        for next in 0..n {
            if weights[node][next] > 0.0 && !visited[next] {
                visited[next] = true;
                queue.push_back(next);
            }
        }
    }
    if !visited.into_iter().all(|seen| seen) {
        return Err(ContactChartError::Disconnected);
    }

    // Graph Laplacian L = D - A (unit edge weights scaled by contact norm).
    let mut laplacian = vec![vec![0.0f64; n]; n];
    for row in 0..n {
        let degree: f64 = weights[row].iter().sum();
        laplacian[row][row] = degree;
        for col in 0..n {
            if row != col {
                laplacian[row][col] = -weights[row][col];
            }
        }
    }
    let (eigenvalues, eigenvectors) = symmetric_eigen(&laplacian).map_err(|_| ContactChartError::DegenerateSpectrum)?;
    let max_eigen = eigenvalues.iter().copied().fold(0.0f64, f64::max).max(1.0);
    let threshold = 1.0e-8 * max_eigen;
    let first = eigenvalues
        .iter()
        .position(|value| *value > threshold)
        .ok_or(ContactChartError::DegenerateSpectrum)?;
    let base = eigenvalues[first];
    let cluster_tol = 1.0e-6 * max_eigen.max(base.abs());
    let mut cluster = Vec::new();
    for index in first..n {
        if (eigenvalues[index] - base).abs() <= cluster_tol {
            cluster.push(index);
        } else {
            break;
        }
    }
    let dimension = cluster.len() as u8;
    if dimension == 0 || dimension > 3 {
        return Err(ContactChartError::UnsupportedDimension(dimension));
    }
    let mut coordinates = vec![[0.0f64; 3]; n];
    for (axis, &column) in cluster.iter().enumerate() {
        for row in 0..n {
            coordinates[row][axis] = eigenvectors[row][column];
        }
    }
    let mut neighbor_distances = Vec::new();
    for entry in contact.entries() {
        if entry.from == entry.to {
            continue;
        }
        if let (Some(&from), Some(&to)) = (index.get(&entry.from), index.get(&entry.to)) {
            let a = coordinates[from];
            let b = coordinates[to];
            let distance = ((a[0] - b[0]).powi(2)
                + (a[1] - b[1]).powi(2)
                + (a[2] - b[2]).powi(2))
            .sqrt();
            neighbor_distances.push(distance);
        }
    }
    let mean = neighbor_distances.iter().sum::<f64>() / neighbor_distances.len().max(1) as f64;
    let variance = neighbor_distances
        .iter()
        .map(|value| (value - mean).powi(2))
        .sum::<f64>()
        / neighbor_distances.len().max(1) as f64;
    let cv = if mean > 1.0e-15 {
        variance.sqrt() / mean
    } else {
        f64::INFINITY
    };
    Ok(ContactChart {
        dimension,
        coordinates,
        neighbor_distance_cv: cv,
        max_neighbors,
    })
}

/// Extract projective -> affine -> metric structure from a local contact
/// chart. Projectivization uses homogeneous coordinates `[x,y,z,1]`; affine
/// dimension is the rank of centered finite coordinates; the metric is the
/// positive-definite Gram form of those centered coordinates.
pub fn chart_geometry(
    contact: &ContactMatrix,
    ordered: &[RegionId],
    max_neighbors: usize,
) -> Result<ChartGeometry, ContactChartError> {
    let chart = local_chart(contact, ordered, max_neighbors)?;
    let n = chart.coordinates.len();
    let dim = chart.dimension as usize;
    let mut centroid = [0.0f64; 3];
    for coordinate in &chart.coordinates {
        for axis in 0..3 {
            centroid[axis] += coordinate[axis] / n as f64;
        }
    }
    let centered: Vec<[f64; 3]> = chart
        .coordinates
        .iter()
        .map(|coordinate| {
            [
                coordinate[0] - centroid[0],
                coordinate[1] - centroid[1],
                coordinate[2] - centroid[2],
            ]
        })
        .collect();
    let mut homogeneous = vec![vec![0.0f64; dim + 1]; n];
    for (row, coordinate) in chart.coordinates.iter().enumerate() {
        for axis in 0..dim {
            homogeneous[row][axis] = coordinate[axis];
        }
        homogeneous[row][dim] = 1.0;
    }
    let mut centered_matrix = vec![vec![0.0f64; dim]; n];
    for (row, coordinate) in centered.iter().enumerate() {
        for axis in 0..dim {
            centered_matrix[row][axis] = coordinate[axis];
        }
    }
    let projective_rank = matrix_rank(&homogeneous);
    let affine_dimension = matrix_rank(&centered_matrix);
    let mut metric = [[0.0f64; 3]; 3];
    for row in 0..dim {
        for col in 0..dim {
            metric[row][col] = centered
                .iter()
                .map(|coordinate| coordinate[row] * coordinate[col])
                .sum::<f64>()
                / n as f64;
        }
    }
    let mut positive_definite = true;
    for size in 1..=dim {
        let determinant = determinant_prefix(&metric, size);
        if !determinant.is_finite() || determinant <= 1.0e-18 {
            positive_definite = false;
        }
    }
    Ok(ChartGeometry {
        dimension: chart.dimension,
        projective_rank: projective_rank.min(u8::MAX as usize) as u8,
        affine_dimension: affine_dimension.min(u8::MAX as usize) as u8,
        metric,
        metric_positive_definite: positive_definite,
        neighbor_distance_cv: chart.neighbor_distance_cv,
    })
}

fn matrix_rank(rows: &[Vec<f64>]) -> usize {
    if rows.is_empty() || rows[0].is_empty() {
        return 0;
    }
    let mut a = rows.to_vec();
    let row_count = a.len();
    let col_count = a[0].len();
    let mut rank = 0usize;
    for col in 0..col_count {
        let mut pivot = rank;
        let mut best = a[pivot][col].abs();
        for row in rank + 1..row_count {
            if a[row][col].abs() > best {
                best = a[row][col].abs();
                pivot = row;
            }
        }
        if best <= 1.0e-10 {
            continue;
        }
        a.swap(rank, pivot);
        let pivot_value = a[rank][col];
        for value in &mut a[rank] {
            *value /= pivot_value;
        }
        for row in 0..row_count {
            if row == rank {
                continue;
            }
            let factor = a[row][col];
            if factor.abs() <= 1.0e-14 {
                continue;
            }
            for index in 0..col_count {
                let subtract = factor * a[rank][index];
                a[row][index] -= subtract;
            }
        }
        rank += 1;
        if rank == row_count {
            break;
        }
    }
    rank
}

fn determinant_prefix(metric: &[[f64; 3]; 3], size: usize) -> f64 {
    match size {
        1 => metric[0][0],
        2 => metric[0][0] * metric[1][1] - metric[0][1] * metric[1][0],
        3 => {
            metric[0][0] * (metric[1][1] * metric[2][2] - metric[1][2] * metric[2][1])
                - metric[0][1] * (metric[1][0] * metric[2][2] - metric[1][2] * metric[2][0])
                + metric[0][2] * (metric[1][0] * metric[2][1] - metric[1][1] * metric[2][0])
        }
        _ => 0.0,
    }
}

/// Cyclic Jacobi eigendecomposition for a real symmetric matrix. Returns
/// eigenvalues ascending and `vectors`, where `vectors[row][col]` is the
/// component of eigenvector `col` at region `row`.
fn symmetric_eigen(matrix: &[Vec<f64>]) -> Result<(Vec<f64>, Vec<Vec<f64>>), String> {
    let n = matrix.len();
    if n == 0 || matrix.iter().any(|row| row.len() != n) {
        return Err("symmetric_eigen needs a non-empty square matrix".into());
    }
    let mut a = matrix.to_vec();
    let mut v = vec![vec![0.0f64; n]; n];
    for (index, row) in v.iter_mut().enumerate() {
        row[index] = 1.0;
    }
    for _sweep in 0..100 {
        let mut off = 0.0f64;
        for p in 0..n {
            for q in (p + 1)..n {
                off += a[p][q] * a[p][q];
            }
        }
        if off.sqrt() <= 1.0e-14 {
            break;
        }
        for p in 0..n {
            for q in (p + 1)..n {
                let apq = a[p][q];
                if apq.abs() <= 1.0e-18 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * apq);
                let t = if theta >= 0.0 {
                    1.0 / (theta + (theta * theta + 1.0).sqrt())
                } else {
                    -1.0 / (-theta + (theta * theta + 1.0).sqrt())
                };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                let tau = s / (1.0 + c);
                let h = t * apq;
                a[p][p] -= h;
                a[q][q] += h;
                a[p][q] = 0.0;
                a[q][p] = 0.0;
                for j in 0..n {
                    if j != p && j != q {
                        let g = a[j][p];
                        let h = a[j][q];
                        let new_p = g - s * (h + g * tau);
                        let new_q = h + s * (g - h * tau);
                        a[j][p] = new_p;
                        a[p][j] = new_p;
                        a[j][q] = new_q;
                        a[q][j] = new_q;
                    }
                }
                for j in 0..n {
                    let g = v[j][p];
                    let h = v[j][q];
                    v[j][p] = g - s * (h + g * tau);
                    v[j][q] = h + s * (g - h * tau);
                }
            }
        }
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&left, &right| {
        a[left][left]
            .partial_cmp(&a[right][right])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let eigenvalues = order.iter().map(|&index| a[index][index]).collect();
    let mut vectors = vec![vec![0.0f64; n]; n];
    for (new_col, &old_col) in order.iter().enumerate() {
        for row in 0..n {
            vectors[row][new_col] = v[row][old_col];
        }
    }
    Ok((eigenvalues, vectors))
}

/// One undivided pre-space complex: regions, p-sets, contact and order record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PreSpaceComplex {
    pub regions: BTreeMap<RegionId, RegionChart>,
    pub p_sets: PSet,
    pub contact: ContactMatrix,
    pub orders: Vec<OrderHierarchy>,
}

impl PreSpaceComplex {
    pub fn new(
        regions: Vec<RegionChart>,
        p_sets: PSet,
        contact: ContactMatrix,
        orders: Vec<OrderHierarchy>,
    ) -> Result<Self, String> {
        let mut map = BTreeMap::new();
        for region in regions {
            region.validate()?;
            if map.insert(region.id, region).is_some() {
                return Err("duplicate region id in pre-space complex".into());
            }
        }
        for region in map.values() {
            for link in &region.boundary {
                if !map.contains_key(&link.neighbor) {
                    return Err("boundary link references an unknown region".into());
                }
            }
        }
        for order in &orders {
            order.validate()?;
        }
        let complex = Self {
            regions: map,
            p_sets,
            contact,
            orders,
        };
        complex.validate()?;
        Ok(complex)
    }

    pub fn region_ids(&self) -> Vec<RegionId> {
        self.regions.keys().copied().collect()
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.regions.is_empty() {
            return Err("pre-space complex has no regions".into());
        }
        for region in self.regions.values() {
            region.validate()?;
            for link in &region.boundary {
                if !self.regions.contains_key(&link.neighbor) {
                    return Err("boundary link references an unknown region".into());
                }
            }
        }
        let ids: BTreeSet<RegionId> = self.regions.keys().copied().collect();
        self.p_sets.validate_against(&ids)?;
        self.contact.validate_against(&ids)?;
        for order in &self.orders {
            order.validate()?;
        }
        Ok(())
    }

    pub fn apply_transform(&self, transform: &DualTransform) -> Result<Self, String> {
        let ordered = self.region_ids();
        let p_sets = transform.apply_to_pset(&self.p_sets, &ordered)?;
        let mut out = self.clone();
        out.p_sets = p_sets;
        out.validate()?;
        Ok(out)
    }

    pub fn digest(&self) -> Result<String, String> {
        self.validate()?;
        let bytes = serde_json::to_vec(self).map_err(|error| error.to_string())?;
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        Ok(format!("{:x}", hasher.finalize()))
    }

    /// Deterministic canonical JSON codec for the exact core record.
    pub fn encode_json(&self) -> Result<String, String> {
        self.validate()?;
        serde_json::to_string(self).map_err(|error| error.to_string())
    }

    pub fn decode_json(text: &str) -> Result<Self, String> {
        let complex: Self = serde_json::from_str(text).map_err(|error| error.to_string())?;
        complex.validate()?;
        Ok(complex)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid_regions(width: usize, height: usize) -> Vec<RegionChart> {
        let mut regions = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let id = RegionId((y * width + x) as u64);
                let mut boundary = Vec::new();
                if x + 1 < width {
                    boundary.push(BoundaryLink {
                        neighbor: RegionId((y * width + x + 1) as u64),
                        orientation: 1,
                        measure: 1.0,
                    });
                }
                if y + 1 < height {
                    boundary.push(BoundaryLink {
                        neighbor: RegionId(((y + 1) * width + x) as u64),
                        orientation: 1,
                        measure: 1.0,
                    });
                }
                regions.push(RegionChart {
                    id,
                    scale: 0,
                    rank: 2,
                    measure: 1.0,
                    boundary,
                    provenance: Provenance::Observed,
                    uncertainty: 0.0,
                });
            }
        }
        regions
    }

    fn grid_contact(width: usize, height: usize) -> ContactMatrix {
        let mut contact = ContactMatrix::new();
        for y in 0..height {
            for x in 0..width {
                let id = RegionId((y * width + x) as u64);
                if x + 1 < width {
                    let right = RegionId((y * width + x + 1) as u64);
                    contact.set(id, right, Complex::ONE).unwrap();
                    contact.set(right, id, Complex::ONE).unwrap();
                }
                if y + 1 < height {
                    let down = RegionId(((y + 1) * width + x) as u64);
                    contact.set(id, down, Complex::ONE).unwrap();
                    contact.set(down, id, Complex::ONE).unwrap();
                }
            }
        }
        contact
    }

    fn grid_complex() -> PreSpaceComplex {
        let width = 4;
        let height = 4;
        let regions = grid_regions(width, height);
        let mut pset = PSet::new(2).unwrap();
        for index in 0..(width * height) {
            pset.set(
                RegionId(index as u64),
                vec![
                    Complex::new(index as f64 + 1.0, 0.25),
                    Complex::new(-0.5, index as f64 * 0.1),
                ],
            )
            .unwrap();
        }
        let orders = vec![OrderHierarchy::from_samples(
            &[0.0, 1.0, 2.0, 3.0],
            3,
        )
        .unwrap()];
        PreSpaceComplex::new(regions, pset, grid_contact(width, height), orders).unwrap()
    }

    #[test]
    fn dual_pairing_is_invariant_under_combined_transform() {
        let width = 4;
        let height = 4;
        let regions = grid_regions(width, height);
        let ids: Vec<RegionId> = regions.iter().map(|region| region.id).collect();
        let mut pset = PSet::new(2).unwrap();
        for index in 0..ids.len() {
            pset.set(
                ids[index],
                vec![
                    Complex::new(index as f64 + 0.5, 0.1),
                    Complex::new(0.2, -(index as f64) * 0.2),
                ],
            )
            .unwrap();
        }
        let alpha = ComplexMatrix::from_rows(&[
            vec![Complex::new(1.2, 0.2), Complex::new(-0.3, 0.1)],
            vec![Complex::new(0.1, -0.4), Complex::new(0.9, 0.3)],
        ])
        .unwrap();
        let mut matrix_data = vec![Complex::ZERO; ids.len() * ids.len()];
        for row in 0..ids.len() {
            for col in 0..ids.len() {
                matrix_data[row * ids.len() + col] = if row == col {
                    Complex::new(1.0 + row as f64 * 0.02, 0.01)
                } else {
                    Complex::new(0.01 * ((row + col) % 3) as f64, -0.005)
                };
            }
        }
        let region = ComplexMatrix::new(ids.len(), ids.len(), matrix_data).unwrap();
        let transform = DualTransform::new(alpha.clone(), region.clone()).unwrap();
        let e = pset.matrix(&ids).unwrap();
        let mut r_rows = vec![vec![Complex::ZERO; 2]; ids.len()];
        for row in 0..ids.len() {
            for col in 0..2 {
                r_rows[row][col] = Complex::new(0.3 * (row + 1) as f64, -0.1 * (col + 1) as f64);
            }
        }
        let r = ComplexMatrix::from_rows(&r_rows).unwrap();
        let before = dual_pairing(&r, &e).unwrap();
        let e2 = transform.alpha.matmul(&e).unwrap().matmul(&region).unwrap();
        let r2 = region
            .inverse()
            .unwrap()
            .matmul(&r)
            .unwrap()
            .matmul(&alpha.inverse().unwrap())
            .unwrap();
        let after = dual_pairing(&r2, &e2).unwrap();
        assert!((before - after).norm() < 1.0e-10);
        let transformed = transform.apply_to_pset(&pset, &ids).unwrap();
        assert_eq!(transformed.channels, 2);
        assert_eq!(transformed.values.len(), ids.len());
    }

    #[test]
    fn local_grid_contact_recovers_chart_and_dense_contact_refuses() {
        let width = 4;
        let height = 4;
        let regions = grid_regions(width, height);
        let ids: Vec<RegionId> = regions.iter().map(|region| region.id).collect();
        let contact = grid_contact(width, height);
        assert!(contact.locally_connected(4));
        assert_eq!(contact.locality_residual(4), 0.0);
        let chart = local_chart(&contact, &ids, 4).unwrap();
        assert_eq!(chart.dimension, 2);
        assert_eq!(chart.coordinates.len(), ids.len());
        assert!(chart.neighbor_distance_cv.is_finite());

        let mut dense = ContactMatrix::new();
        for from in &ids {
            for to in &ids {
                if from != to {
                    dense.set(*from, *to, Complex::new(1.0, 0.2)).unwrap();
                }
            }
        }
        assert!(!dense.locally_connected(4));
        assert!(matches!(
            local_chart(&dense, &ids, 4),
            Err(ContactChartError::NotLocallyConnected { .. })
        ));
        assert!(dense.locality_residual(4) > 0.0);
    }

    #[test]
    fn digest_is_deterministic_and_contact_sensitive() {
        let mut complex = grid_complex();
        let first = complex.digest().unwrap();
        let second = complex.digest().unwrap();
        assert_eq!(first, second);
        complex
            .contact
            .set(RegionId(0), RegionId(5), Complex::new(0.25, 0.0))
            .unwrap();
        let changed = complex.digest().unwrap();
        assert_ne!(first, changed);
    }

    #[test]
    fn canonical_codec_round_trips_the_same_digest() {
        let complex = grid_complex();
        let text = complex.encode_json().unwrap();
        let restored = PreSpaceComplex::decode_json(&text).unwrap();
        assert_eq!(complex, restored);
        assert_eq!(complex.digest().unwrap(), restored.digest().unwrap());
    }

    #[test]
    fn chart_hierarchy_extracts_projective_affine_and_metric_layers() {
        let width = 4;
        let height = 4;
        let regions = grid_regions(width, height);
        let ids: Vec<RegionId> = regions.iter().map(|region| region.id).collect();
        let contact = grid_contact(width, height);
        let geometry = chart_geometry(&contact, &ids, 4).unwrap();
        assert_eq!(geometry.dimension, 2);
        assert_eq!(geometry.projective_rank, 3);
        assert_eq!(geometry.affine_dimension, 2);
        assert!(geometry.metric_positive_definite);
        assert!(geometry.metric[0][0] > 0.0);
        assert!(geometry.neighbor_distance_cv.is_finite());
    }

    #[test]
    fn dual_region_transform_makes_local_contact_dense_and_inverse_restores_it() {
        let width = 3;
        let height = 3;
        let regions = grid_regions(width, height);
        let ids: Vec<RegionId> = regions.iter().map(|region| region.id).collect();
        let contact = grid_contact(width, height);
        // Generic well-conditioned mixing transform; contact becomes dense.
        let n = ids.len();
        let mut rows = vec![vec![Complex::ZERO; n]; n];
        for row in 0..n {
            for col in 0..n {
                rows[row][col] = if row == col {
                    Complex::new(1.8, 0.2)
                } else {
                    Complex::new(0.03 * ((row + col) % 3) as f64, 0.01)
                };
            }
        }
        let region = ComplexMatrix::from_rows(&rows).unwrap();
        let alpha = ComplexMatrix::identity(1).unwrap();
        let transform = DualTransform::new(alpha, region).unwrap();
        let dense = transform.apply_to_contact(&contact, &ids).unwrap();
        assert!(dense.entries().len() > contact.entries().len());
        let restored = transform.inverse().unwrap().apply_to_contact(&dense, &ids).unwrap();
        for entry in contact.entries() {
            let got = restored.get(entry.from, entry.to);
            assert!((got - entry.weight).norm() < 1.0e-9);
        }
        assert!(restored.locally_connected(4));
    }

    #[test]
    fn invalid_region_and_pset_shapes_are_rejected() {
        let region = RegionChart {
            id: RegionId(0),
            scale: 0,
            rank: 2,
            measure: 0.0,
            boundary: Vec::new(),
            provenance: Provenance::Observed,
            uncertainty: 0.0,
        };
        assert!(region.validate().is_err());
        let mut pset = PSet::new(1).unwrap();
        assert!(pset.set(RegionId(0), vec![Complex::ONE, Complex::ZERO]).is_err());
        assert!(pset.set(RegionId(0), vec![Complex::new(f64::NAN, 0.0)]).is_err());
    }
}

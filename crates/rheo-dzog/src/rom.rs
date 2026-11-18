//! Isolated POD/ROM layer and certificate (T3.5/T3.6).
//!
//! Snapshot POD uses the Gram matrix and `rheo-algebra::spectral` power
//! iteration/deflation. The certificate records the topology hash, ROM hash,
//! rank, validation error bound, coefficient domain, fallback, and load hash.
//! No engine or bundle code is involved.

use rheo_algebra::spectral::{DenseOperator, power_iteration};
use serde::{Deserialize, Serialize};

use crate::topology::TopologySignature;

/// Rational Krylov ROM for a SISO LTI system.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RationalKrylovRom {
    pub a: Vec<Vec<f64>>,
    pub b: Vec<f64>,
    pub c: Vec<f64>,
    pub shifts: Vec<f64>,
    pub basis: Vec<Vec<f64>>,
    pub frequency_domain: [f64; 2],
    pub error_bound: f64,
    pub fallback: RomFallback,
}

impl RationalKrylovRom {
    pub fn fit(
        a: Vec<Vec<f64>>,
        b: Vec<f64>,
        c: Vec<f64>,
        shifts: Vec<f64>,
        frequency_domain: [f64; 2],
        fallback: RomFallback,
    ) -> Result<Self, String> {
        let n = a.len();
        if n == 0
            || a.iter().any(|row| row.len() != n)
            || b.len() != n
            || c.len() != n
            || shifts.is_empty()
            || a.iter()
                .chain(std::iter::once(&b))
                .chain(std::iter::once(&c))
                .flat_map(|row| row.iter())
                .any(|value| !value.is_finite())
            || shifts.iter().any(|value| !value.is_finite())
            || !(frequency_domain[0].is_finite()
                && frequency_domain[1].is_finite()
                && frequency_domain[0] > 0.0
                && frequency_domain[0] < frequency_domain[1])
        {
            return Err("rational Krylov inputs are invalid".into());
        }
        let mut basis: Vec<Vec<f64>> = Vec::new();
        for &shift in &shifts {
            let mut matrix = a.clone();
            for (index, row) in matrix.iter_mut().enumerate() {
                row[index] -= shift;
            }
            let mut vector = solve_dense(&matrix, &b)?;
            for previous in &basis {
                let dot: f64 = vector.iter().zip(previous).map(|(x, y)| x * y).sum();
                for (value, basis) in vector.iter_mut().zip(previous) {
                    *value -= dot * basis;
                }
            }
            let norm = vector.iter().map(|value| value * value).sum::<f64>().sqrt();
            if norm <= 1.0e-12 {
                continue;
            }
            for value in &mut vector {
                *value /= norm;
            }
            basis.push(vector);
        }
        if basis.is_empty() {
            return Err("rational Krylov found no independent direction".into());
        }
        let rank = basis.len();
        let mut av = vec![vec![0.0f64; n]; rank];
        for (column, direction) in basis.iter().enumerate() {
            for row in 0..n {
                av[column][row] = (0..n).map(|k| a[row][k] * direction[k]).sum();
            }
        }
        let mut reduced_a = vec![vec![0.0f64; rank]; rank];
        for i in 0..rank {
            for j in 0..rank {
                reduced_a[i][j] = dot(&basis[i], &av[j]);
            }
        }
        let reduced_b: Vec<f64> = basis.iter().map(|direction| dot(direction, &b)).collect();
        let reduced_c: Vec<f64> = basis.iter().map(|direction| dot(&c, direction)).collect();
        let mut error_bound = 0.0f64;
        for &s in &[0.01, 0.05, 0.1, 0.2, 0.5, 1.0, 2.0] {
            let full = transfer(&a, &b, &c, s)?;
            let reduced = transfer(&reduced_a, &reduced_b, &reduced_c, s)?;
            let scale = full.abs().max(1.0e-12);
            error_bound = error_bound.max((full - reduced).abs() / scale);
        }
        Ok(Self {
            a: reduced_a,
            b: reduced_b,
            c: reduced_c,
            shifts,
            basis,
            frequency_domain,
            error_bound,
            fallback,
        })
    }

    pub fn rank(&self) -> usize {
        self.a.len()
    }

    pub fn in_domain(&self, frequency: f64) -> bool {
        frequency.is_finite()
            && frequency >= self.frequency_domain[0]
            && frequency <= self.frequency_domain[1]
    }

    pub fn transfer(&self, frequency: f64) -> Result<f64, String> {
        transfer(&self.a, &self.b, &self.c, frequency)
    }

    pub fn relative_error(
        &self,
        full_a: &[Vec<f64>],
        full_b: &[f64],
        full_c: &[f64],
        frequency: f64,
    ) -> Result<f64, String> {
        let full = transfer(full_a, full_b, full_c, frequency)?;
        let reduced = self.transfer(frequency)?;
        Ok((full - reduced).abs() / full.abs().max(1.0e-12))
    }

    pub fn hash(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        let mut eat = |value: f64| {
            for byte in value.to_bits().to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x100_0000_01b3);
            }
        };
        for row in &self.a {
            for value in row {
                eat(*value);
            }
        }
        for value in self.b.iter().chain(&self.c).chain(&self.shifts) {
            eat(*value);
        }
        for direction in &self.basis {
            for value in direction {
                eat(*value);
            }
        }
        eat(self.error_bound);
        hash
    }
}

/// Packed rational Krylov reduced system.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RationalKrylovPack {
    pub a: Vec<Vec<f64>>,
    pub b: Vec<f64>,
    pub c: Vec<f64>,
    pub shifts: Vec<f64>,
    pub basis: Vec<Vec<f64>>,
    pub frequency_domain: [f64; 2],
    pub error_bound: f64,
    pub fallback: RomFallback,
    pub hash: u64,
}

impl RationalKrylovPack {
    pub fn from_rom(rom: &RationalKrylovRom) -> Self {
        Self {
            a: rom.a.clone(),
            b: rom.b.clone(),
            c: rom.c.clone(),
            shifts: rom.shifts.clone(),
            basis: rom.basis.clone(),
            frequency_domain: rom.frequency_domain,
            error_bound: rom.error_bound,
            fallback: rom.fallback,
            hash: rom.hash(),
        }
    }

    pub fn to_rom(&self) -> Result<RationalKrylovRom, String> {
        let rank = self.a.len();
        if rank == 0
            || self.b.len() != rank
            || self.c.len() != rank
            || self.a.iter().any(|row| row.len() != rank)
            || self
                .basis
                .iter()
                .any(|direction| direction.len() != self.basis.first().map_or(0, Vec::len))
            || self.basis.is_empty()
            || !self.error_bound.is_finite()
            || self.error_bound < 0.0
        {
            return Err("packed rational Krylov ROM is malformed".into());
        }
        let rom = RationalKrylovRom {
            a: self.a.clone(),
            b: self.b.clone(),
            c: self.c.clone(),
            shifts: self.shifts.clone(),
            basis: self.basis.clone(),
            frequency_domain: self.frequency_domain,
            error_bound: self.error_bound,
            fallback: self.fallback,
        };
        if rom.hash() != self.hash {
            return Err("packed rational Krylov hash mismatch".into());
        }
        Ok(rom)
    }

    pub fn approx_bytes(&self) -> usize {
        self.a.iter().map(|row| row.len() * 8).sum::<usize>()
            + (self.b.len() + self.c.len()) * 8
            + self.basis.iter().map(|row| row.len() * 8).sum::<usize>()
            + 64
    }
}

/// Training inputs to regenerate a rational Krylov ROM.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RationalKrylovTraining {
    pub a: Vec<Vec<f64>>,
    pub b: Vec<f64>,
    pub c: Vec<f64>,
    pub shifts: Vec<f64>,
    pub frequency_domain: [f64; 2],
    pub fallback: RomFallback,
}

impl RationalKrylovTraining {
    pub fn fit(&self) -> Result<RationalKrylovRom, String> {
        RationalKrylovRom::fit(
            self.a.clone(),
            self.b.clone(),
            self.c.clone(),
            self.shifts.clone(),
            self.frequency_domain,
            self.fallback,
        )
    }

    pub fn approx_bytes(&self) -> usize {
        self.a.iter().map(|row| row.len() * 8).sum::<usize>()
            + (self.b.len() + self.c.len() + self.shifts.len()) * 8
            + 64
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum RationalKrylovMode {
    Packed(RationalKrylovPack),
    Regenerate(RationalKrylovTraining),
}

impl RationalKrylovMode {
    pub fn materialize(&self) -> Result<RationalKrylovRom, String> {
        match self {
            Self::Packed(pack) => pack.to_rom(),
            Self::Regenerate(training) => training.fit(),
        }
    }

    pub fn approx_bytes(&self) -> usize {
        match self {
            Self::Packed(pack) => pack.approx_bytes(),
            Self::Regenerate(training) => training.approx_bytes(),
        }
    }
}

fn fnv_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x100_0000_01b3);
    }
}

fn fnv_f64(hash: &mut u64, value: f64) {
    fnv_u64(hash, value.to_bits());
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn transfer(a: &[Vec<f64>], b: &[f64], c: &[f64], frequency: f64) -> Result<f64, String> {
    let mut matrix = a.to_vec();
    for (index, row) in matrix.iter_mut().enumerate() {
        row[index] -= frequency;
    }
    let x = solve_dense(&matrix, b)?;
    Ok(dot(c, &x))
}

fn solve_dense(matrix: &[Vec<f64>], rhs: &[f64]) -> Result<Vec<f64>, String> {
    let n = matrix.len();
    let mut a = matrix.to_vec();
    let mut b = rhs.to_vec();
    for column in 0..n {
        let pivot = (column..n)
            .max_by(|&i, &j| a[i][column].abs().total_cmp(&a[j][column].abs()))
            .ok_or_else(|| "empty solve".to_string())?;
        if a[pivot][column].abs() < 1.0e-12 {
            return Err("singular rational Krylov solve".into());
        }
        a.swap(column, pivot);
        b.swap(column, pivot);
        let diagonal = a[column][column];
        for value in &mut a[column][column..] {
            *value /= diagonal;
        }
        b[column] /= diagonal;
        for row in 0..n {
            if row != column {
                let factor = a[row][column];
                if factor != 0.0 {
                    for index in column..n {
                        a[row][index] -= factor * a[column][index];
                    }
                    b[row] -= factor * b[column];
                }
            }
        }
    }
    Ok(b)
}

/// Balanced-truncation ROM from controllability/observability Gramians.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BalancedRom {
    pub a: Vec<Vec<f64>>,
    pub b: Vec<f64>,
    pub c: Vec<f64>,
    pub basis: Vec<Vec<f64>>,
    pub dual: Vec<Vec<f64>>,
    pub hankel: Vec<f64>,
    pub frequency_domain: [f64; 2],
    pub error_bound: f64,
    pub fallback: RomFallback,
}

impl BalancedRom {
    pub fn fit(
        a: Vec<Vec<f64>>,
        b: Vec<f64>,
        c: Vec<f64>,
        rank: usize,
        frequency_domain: [f64; 2],
        fallback: RomFallback,
    ) -> Result<Self, String> {
        let n = a.len();
        if n == 0
            || rank == 0
            || a.iter().any(|row| row.len() != n)
            || b.len() != n
            || c.len() != n
            || a.iter()
                .chain(std::iter::once(&b))
                .chain(std::iter::once(&c))
                .flat_map(|row| row.iter())
                .any(|value| !value.is_finite())
            || !(frequency_domain[0].is_finite()
                && frequency_domain[1].is_finite()
                && frequency_domain[0] > 0.0
                && frequency_domain[0] < frequency_domain[1])
        {
            return Err("balanced ROM inputs are invalid".into());
        }
        let p = lyapunov(&a, &b, false)?;
        let q = lyapunov(&a, &c, true)?;
        let l = cholesky(&p)?;
        let mut m = vec![vec![0.0f64; n]; n];
        for (i, row) in m.iter_mut().enumerate() {
            for (j, value) in row.iter_mut().enumerate() {
                *value = (0..n)
                    .flat_map(|k| (0..n).map(move |l| (k, l)))
                    .map(|(row_k, row_l)| {
                        l_matrix(&l, row_k, i) * q[row_k][row_l] * l_matrix(&l, row_l, j)
                    })
                    .sum();
            }
        }
        let limit = rank.min(n);
        let mut basis = Vec::with_capacity(limit);
        let mut dual = Vec::with_capacity(limit);
        let mut hankel = Vec::with_capacity(limit);
        let mut eigenvectors: Vec<Vec<f64>> = Vec::with_capacity(limit);
        let mut deflated = m.clone();
        for k in 0..limit {
            let operator = DenseOperator::new(deflated.clone())?;
            let mut seed = vec![0.1f64; n];
            seed[k % n] = 1.0;
            let (lambda, mut vector) = match power_iteration(&operator, &seed, 512) {
                Ok(value) => value,
                Err(_) => break,
            };
            if lambda <= 1.0e-12 {
                break;
            }
            for previous in &eigenvectors {
                let dot: f64 = vector.iter().zip(previous).map(|(a, b)| a * b).sum();
                for (value, prev) in vector.iter_mut().zip(previous) {
                    *value -= dot * prev;
                }
            }
            let norm = vector.iter().map(|value| value * value).sum::<f64>().sqrt();
            if norm <= 1.0e-12 {
                break;
            }
            for value in &mut vector {
                *value /= norm;
            }
            let sigma = lambda.sqrt();
            let mut v = vec![0.0f64; n];
            let mut w = vec![0.0f64; n];
            for row in 0..n {
                v[row] = (0..n).map(|col| l[row][col] * vector[col]).sum::<f64>() / sigma;
            }
            let solved = solve_lower_transpose(&l, &vector)?;
            for row in 0..n {
                w[row] = solved[row] * sigma;
            }
            hankel.push(sigma);
            basis.push(v);
            dual.push(w);
            eigenvectors.push(vector);
            for i in 0..n {
                let factor = lambda * eigenvectors[k][i];
                for j in 0..n {
                    deflated[i][j] -= factor * eigenvectors[k][j];
                }
            }
        }
        if basis.is_empty() {
            return Err("balanced truncation found no Hankel mode".into());
        }
        let reduced_rank = basis.len();
        let mut reduced_a = vec![vec![0.0f64; reduced_rank]; reduced_rank];
        let mut av = vec![vec![0.0f64; n]; reduced_rank];
        for (column, direction) in basis.iter().enumerate() {
            for row in 0..n {
                av[column][row] = (0..n).map(|k| a[row][k] * direction[k]).sum();
            }
        }
        for i in 0..reduced_rank {
            for j in 0..reduced_rank {
                reduced_a[i][j] = dot(&dual[i], &av[j]);
            }
        }
        let reduced_b: Vec<f64> = dual.iter().map(|w| dot(w, &b)).collect();
        let reduced_c: Vec<f64> = basis.iter().map(|v| dot(&c, v)).collect();
        let tail: f64 = hankel.iter().skip(reduced_rank).sum();
        let mut error_bound = 2.0 * tail;
        for &s in &[0.01, 0.05, 0.1, 0.2, 0.5, 1.0, 2.0] {
            let full = transfer(&a, &b, &c, s)?;
            let reduced = transfer(&reduced_a, &reduced_b, &reduced_c, s)?;
            error_bound = error_bound.max((full - reduced).abs() / full.abs().max(1.0e-12));
        }
        Ok(Self {
            a: reduced_a,
            b: reduced_b,
            c: reduced_c,
            basis,
            dual,
            hankel,
            frequency_domain,
            error_bound,
            fallback,
        })
    }

    pub fn rank(&self) -> usize {
        self.a.len()
    }

    pub fn in_domain(&self, frequency: f64) -> bool {
        frequency.is_finite()
            && frequency >= self.frequency_domain[0]
            && frequency <= self.frequency_domain[1]
    }

    pub fn transfer(&self, frequency: f64) -> Result<f64, String> {
        transfer(&self.a, &self.b, &self.c, frequency)
    }

    pub fn relative_error(
        &self,
        full_a: &[Vec<f64>],
        full_b: &[f64],
        full_c: &[f64],
        frequency: f64,
    ) -> Result<f64, String> {
        let full = transfer(full_a, full_b, full_c, frequency)?;
        let reduced = self.transfer(frequency)?;
        Ok((full - reduced).abs() / full.abs().max(1.0e-12))
    }

    pub fn hash(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        let mut eat = |value: f64| {
            for byte in value.to_bits().to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x100_0000_01b3);
            }
        };
        for row in &self.a {
            for value in row {
                eat(*value);
            }
        }
        for value in self.b.iter().chain(&self.c).chain(&self.hankel) {
            eat(*value);
        }
        for direction in self.basis.iter().chain(&self.dual) {
            for value in direction {
                eat(*value);
            }
        }
        eat(self.error_bound);
        hash
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BalancedPack {
    pub a: Vec<Vec<f64>>,
    pub b: Vec<f64>,
    pub c: Vec<f64>,
    pub basis: Vec<Vec<f64>>,
    pub dual: Vec<Vec<f64>>,
    pub hankel: Vec<f64>,
    pub frequency_domain: [f64; 2],
    pub error_bound: f64,
    pub fallback: RomFallback,
    pub hash: u64,
}

impl BalancedPack {
    pub fn from_rom(rom: &BalancedRom) -> Self {
        Self {
            a: rom.a.clone(),
            b: rom.b.clone(),
            c: rom.c.clone(),
            basis: rom.basis.clone(),
            dual: rom.dual.clone(),
            hankel: rom.hankel.clone(),
            frequency_domain: rom.frequency_domain,
            error_bound: rom.error_bound,
            fallback: rom.fallback,
            hash: rom.hash(),
        }
    }

    pub fn to_rom(&self) -> Result<BalancedRom, String> {
        let rank = self.a.len();
        if rank == 0
            || self.b.len() != rank
            || self.c.len() != rank
            || self.a.iter().any(|row| row.len() != rank)
            || self.basis.len() != rank
            || self.dual.len() != rank
            || self.hankel.len() != rank
            || !self.error_bound.is_finite()
            || self.error_bound < 0.0
        {
            return Err("packed balanced ROM is malformed".into());
        }
        let rom = BalancedRom {
            a: self.a.clone(),
            b: self.b.clone(),
            c: self.c.clone(),
            basis: self.basis.clone(),
            dual: self.dual.clone(),
            hankel: self.hankel.clone(),
            frequency_domain: self.frequency_domain,
            error_bound: self.error_bound,
            fallback: self.fallback,
        };
        if rom.hash() != self.hash {
            return Err("packed balanced ROM hash mismatch".into());
        }
        Ok(rom)
    }

    pub fn approx_bytes(&self) -> usize {
        self.a.iter().map(|row| row.len() * 8).sum::<usize>()
            + (self.b.len() + self.c.len()) * 8
            + (self.basis.len() + self.dual.len()) * self.basis.first().map_or(0, Vec::len) * 8
            + 64
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BalancedTraining {
    pub a: Vec<Vec<f64>>,
    pub b: Vec<f64>,
    pub c: Vec<f64>,
    pub rank: usize,
    pub frequency_domain: [f64; 2],
    pub fallback: RomFallback,
}

impl BalancedTraining {
    pub fn fit(&self) -> Result<BalancedRom, String> {
        BalancedRom::fit(
            self.a.clone(),
            self.b.clone(),
            self.c.clone(),
            self.rank,
            self.frequency_domain,
            self.fallback,
        )
    }

    pub fn approx_bytes(&self) -> usize {
        self.a.iter().map(|row| row.len() * 8).sum::<usize>()
            + (self.b.len() + self.c.len()) * 8
            + 64
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum BalancedMode {
    Packed(BalancedPack),
    Regenerate(BalancedTraining),
}

impl BalancedMode {
    pub fn materialize(&self) -> Result<BalancedRom, String> {
        match self {
            Self::Packed(pack) => pack.to_rom(),
            Self::Regenerate(training) => training.fit(),
        }
    }

    pub fn approx_bytes(&self) -> usize {
        match self {
            Self::Packed(pack) => pack.approx_bytes(),
            Self::Regenerate(training) => training.approx_bytes(),
        }
    }
}

fn l_matrix(l: &[Vec<f64>], row: usize, col: usize) -> f64 {
    l[row][col]
}

fn lyapunov(a: &[Vec<f64>], b: &[f64], transposed: bool) -> Result<Vec<Vec<f64>>, String> {
    let n = a.len();
    let size = n * n;
    let mut matrix = vec![vec![0.0f64; size]; size];
    let mut rhs = vec![0.0f64; size];
    for i in 0..n {
        for j in 0..n {
            let row = i * n + j;
            rhs[row] = -(b[i] * b[j]);
            for k in 0..n {
                if transposed {
                    matrix[row][k * n + j] += a[k][i];
                    matrix[row][i * n + k] += a[k][j];
                } else {
                    matrix[row][k * n + j] += a[i][k];
                    matrix[row][i * n + k] += a[j][k];
                }
            }
        }
    }
    let solution = solve_dense(&matrix, &rhs)?;
    let mut gram = vec![vec![0.0f64; n]; n];
    for i in 0..n {
        for j in 0..n {
            gram[i][j] = solution[i * n + j];
        }
    }
    for (i, row) in gram.iter_mut().enumerate() {
        row[i] = row[i].max(1.0e-12);
    }
    Ok(gram)
}

fn cholesky(a: &[Vec<f64>]) -> Result<Vec<Vec<f64>>, String> {
    let n = a.len();
    let mut l = vec![vec![0.0f64; n]; n];
    for i in 0..n {
        for j in 0..=i {
            let mut sum = a[i][j];
            for k in 0..j {
                sum -= l[i][k] * l[j][k];
            }
            if i == j {
                if sum <= 1.0e-12 {
                    return Err("Gramian is not positive definite".into());
                }
                l[i][j] = sum.sqrt();
            } else {
                l[i][j] = sum / l[j][j];
            }
        }
    }
    Ok(l)
}

fn solve_lower_transpose(l: &[Vec<f64>], rhs: &[f64]) -> Result<Vec<f64>, String> {
    let n = l.len();
    let mut out = vec![0.0f64; n];
    for i in (0..n).rev() {
        let mut sum = rhs[i];
        for j in (i + 1)..n {
            sum -= l[j][i] * out[j];
        }
        if l[i][i].abs() < 1.0e-12 {
            return Err("singular Cholesky factor".into());
        }
        out[i] = sum / l[i][i];
    }
    Ok(out)
}

/// One modal contribution to a room impulse response.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResponseMode {
    pub room: u32,
    pub frequency: f64,
    pub damping: f64,
    pub amplitude: f64,
}

/// Assembled IR plus its mode list and deterministic hashes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResponseAssembly {
    pub topology_hash: u64,
    pub sample_rate: f64,
    pub modes: Vec<ResponseMode>,
    pub ir: Vec<f64>,
    pub hash: u64,
}

impl ResponseAssembly {
    pub fn assemble(
        topology: &TopologySignature,
        modes: &[ResponseMode],
        sample_rate: f64,
        seconds: f64,
    ) -> Result<Self, String> {
        if !sample_rate.is_finite() || sample_rate <= 0.0 || !seconds.is_finite() || seconds <= 0.0
        {
            return Err("assembly sample rate/seconds are invalid".into());
        }
        if modes.is_empty() {
            return Err("assembly needs at least one mode".into());
        }
        for mode in modes {
            if !mode.frequency.is_finite()
                || mode.frequency < 0.0
                || !mode.damping.is_finite()
                || mode.damping < 0.0
                || !mode.amplitude.is_finite()
            {
                return Err("response mode is invalid".into());
            }
        }
        let length = (sample_rate * seconds).ceil() as usize;
        if !(2..=10_000_000).contains(&length) {
            return Err(format!(
                "assembly length {length} is outside 2..=10,000,000"
            ));
        }
        let mut ir = Vec::with_capacity(length);
        for index in 0..length {
            let t = index as f64 / sample_rate;
            let mut value = 0.0;
            for mode in modes {
                value += mode.amplitude
                    * (-mode.damping * t).exp()
                    * (std::f64::consts::TAU * mode.frequency * t).cos();
            }
            ir.push(value);
        }
        let mut assembly = Self {
            topology_hash: topology.hash,
            sample_rate,
            modes: modes.to_vec(),
            ir,
            hash: 0,
        };
        assembly.hash = assembly.compute_hash();
        Ok(assembly)
    }

    /// Patch the mode list while requiring the same topology hash.
    pub fn patch(
        &self,
        topology: &TopologySignature,
        modes: &[ResponseMode],
    ) -> Result<Self, String> {
        if topology.hash != self.topology_hash {
            return Err("topology changed; assembly must be rebuilt".into());
        }
        let seconds = self.ir.len() as f64 / self.sample_rate;
        Self::assemble(topology, modes, self.sample_rate, seconds)
    }

    pub fn frequency_response(&self, frequency: f64) -> f64 {
        self.modes
            .iter()
            .map(|mode| {
                let width = mode.damping.max(1.0e-9);
                let delta = frequency - mode.frequency;
                mode.amplitude * width / (delta * delta + width * width)
            })
            .sum()
    }

    pub fn approx_bytes(&self) -> usize {
        self.ir.len() * 8 + self.modes.len() * 32 + 32
    }

    fn compute_hash(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        fnv_u64(&mut hash, self.topology_hash);
        fnv_f64(&mut hash, self.sample_rate);
        for mode in &self.modes {
            fnv_u64(&mut hash, u64::from(mode.room));
            fnv_f64(&mut hash, mode.frequency);
            fnv_f64(&mut hash, mode.damping);
            fnv_f64(&mut hash, mode.amplitude);
        }
        for value in &self.ir {
            fnv_f64(&mut hash, *value);
        }
        hash
    }
}

/// Certificate for an assembled IR/mode response.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AssemblyCertificate {
    pub topology_hash: u64,
    pub assembly_hash: u64,
    pub load_hash: u64,
}

impl AssemblyCertificate {
    pub fn new(assembly: &ResponseAssembly) -> Self {
        let mut load_hash = 0xcbf2_9ce4_8422_2325u64;
        for value in [assembly.topology_hash, assembly.hash] {
            for byte in value.to_le_bytes() {
                load_hash ^= u64::from(byte);
                load_hash = load_hash.wrapping_mul(0x100_0000_01b3);
            }
        }
        Self {
            topology_hash: assembly.topology_hash,
            assembly_hash: assembly.hash,
            load_hash,
        }
    }

    pub fn verify_topology(&self, topology: &TopologySignature) -> Result<(), String> {
        if self.topology_hash != topology.hash {
            return Err("topology changed".into());
        }
        Ok(())
    }

    pub fn verify_assembly(&self, assembly: &ResponseAssembly) -> Result<(), String> {
        if self.assembly_hash != assembly.hash {
            return Err("assembly hash changed".into());
        }
        Ok(())
    }

    pub fn verify_load(&self, load_hash: u64) -> Result<(), String> {
        if self.load_hash != load_hash {
            return Err("assembly load hash changed".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RomFallback {
    #[default]
    None,
    PackedIr,
    Regenerate,
}

/// Per-coefficient domain observed in the training snapshots.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CoefficientDomain {
    pub min: Vec<f64>,
    pub max: Vec<f64>,
}

impl CoefficientDomain {
    pub fn contains(&self, coefficients: &[f64]) -> bool {
        coefficients.len() == self.min.len()
            && coefficients
                .iter()
                .zip(&self.min)
                .zip(&self.max)
                .all(|((value, min), max)| value.is_finite() && value >= min && value <= max)
    }
}

/// Pod basis, mean, validation error bound, domain, and fallback.
#[derive(Clone, Debug, PartialEq)]
pub struct PodRom {
    pub mean: Vec<f64>,
    pub modes: Vec<Vec<f64>>,
    pub singular_values: Vec<f64>,
    pub rank: usize,
    pub error_bound: f64,
    pub domain: CoefficientDomain,
    pub fallback: RomFallback,
}

impl PodRom {
    /// Fit a POD basis from training snapshots, using validation for the bound.
    pub fn fit(
        training: &[Vec<f64>],
        validation: &[Vec<f64>],
        rank: usize,
        fallback: RomFallback,
    ) -> Result<Self, String> {
        if training.is_empty() {
            return Err("POD needs at least one training snapshot".into());
        }
        if rank == 0 {
            return Err("POD rank must be non-zero".into());
        }
        let dimension = training[0].len();
        if dimension == 0
            || training
                .iter()
                .chain(validation)
                .any(|snapshot| snapshot.len() != dimension)
        {
            return Err("snapshot dimensions disagree or are empty".into());
        }
        if training
            .iter()
            .chain(validation)
            .flat_map(|snapshot| snapshot.iter())
            .any(|value| !value.is_finite())
        {
            return Err("snapshots contain a non-finite value".into());
        }

        let count = training.len();
        let mut mean = vec![0.0f64; dimension];
        for snapshot in training {
            for (mean, value) in mean.iter_mut().zip(snapshot) {
                *mean += value;
            }
        }
        for value in &mut mean {
            *value /= count as f64;
        }
        let centered: Vec<Vec<f64>> = training
            .iter()
            .map(|snapshot| {
                snapshot
                    .iter()
                    .zip(&mean)
                    .map(|(value, mean)| value - mean)
                    .collect()
            })
            .collect();

        let mut gram = vec![vec![0.0f64; count]; count];
        for i in 0..count {
            for j in 0..=i {
                let value: f64 = centered[i]
                    .iter()
                    .zip(&centered[j])
                    .map(|(a, b)| a * b)
                    .sum();
                gram[i][j] = value;
                gram[j][i] = value;
            }
        }
        let trace: f64 = (0..count).map(|i| gram[i][i]).sum();
        if trace <= 1.0e-20 {
            return Err("training snapshots have no variance".into());
        }

        let limit = rank.min(count).min(dimension);
        let mut modes = Vec::with_capacity(limit);
        let mut singular_values = Vec::with_capacity(limit);
        let mut eigenvectors: Vec<Vec<f64>> = Vec::with_capacity(limit);
        let mut captured = 0.0;
        for k in 0..limit {
            let operator = DenseOperator::new(gram.clone())?;
            let mut seed = vec![0.1f64; count];
            seed[k % count] = 1.0;
            let (lambda, mut vector) = match power_iteration(&operator, &seed, 512) {
                Ok(value) => value,
                Err(_) => break,
            };
            if lambda <= 1.0e-12 {
                break;
            }
            for previous in &eigenvectors {
                let dot: f64 = vector.iter().zip(previous).map(|(a, b)| a * b).sum();
                for (value, prev) in vector.iter_mut().zip(previous) {
                    *value -= dot * prev;
                }
            }
            let norm = vector.iter().map(|value| value * value).sum::<f64>().sqrt();
            if norm <= 1.0e-12 {
                break;
            }
            for value in &mut vector {
                *value /= norm;
            }
            let mut mode = vec![0.0f64; dimension];
            for (row, coefficient) in centered.iter().zip(&vector) {
                for (out, value) in mode.iter_mut().zip(row) {
                    *out += coefficient * value;
                }
            }
            let scale = lambda.sqrt();
            for value in &mut mode {
                *value /= scale;
            }
            captured += lambda;
            singular_values.push(scale);
            modes.push(mode);
            eigenvectors.push(vector);
            for i in 0..count {
                let factor = lambda * eigenvectors[k][i];
                for j in 0..count {
                    gram[i][j] -= factor * eigenvectors[k][j];
                }
            }
        }
        if modes.is_empty() {
            return Err("POD found no usable mode".into());
        }

        let mut domain_min = vec![f64::INFINITY; modes.len()];
        let mut domain_max = vec![f64::NEG_INFINITY; modes.len()];
        for snapshot in training {
            let centered: Vec<f64> = snapshot
                .iter()
                .zip(&mean)
                .map(|(value, mean)| value - mean)
                .collect();
            for (index, mode) in modes.iter().enumerate() {
                let coefficient: f64 = centered.iter().zip(mode).map(|(a, b)| a * b).sum();
                domain_min[index] = domain_min[index].min(coefficient);
                domain_max[index] = domain_max[index].max(coefficient);
            }
        }

        let mut rom = Self {
            mean,
            modes,
            singular_values,
            rank: 0,
            error_bound: 0.0,
            domain: CoefficientDomain {
                min: domain_min,
                max: domain_max,
            },
            fallback,
        };
        rom.rank = rom.modes.len();
        let held_out = if validation.is_empty() {
            training
        } else {
            validation
        };
        rom.error_bound = rom.relative_error_set(held_out);
        if !rom.error_bound.is_finite() {
            return Err("POD validation error is not finite".into());
        }
        let _ = (captured, trace);
        Ok(rom)
    }

    pub fn project(&self, snapshot: &[f64]) -> Vec<f64> {
        let centered: Vec<f64> = snapshot
            .iter()
            .zip(&self.mean)
            .map(|(value, mean)| value - mean)
            .collect();
        self.modes
            .iter()
            .map(|mode| centered.iter().zip(mode).map(|(a, b)| a * b).sum())
            .collect()
    }

    pub fn reconstruct(&self, coefficients: &[f64]) -> Vec<f64> {
        let mut out = self.mean.clone();
        for (mode, coefficient) in self.modes.iter().zip(coefficients) {
            for (value, basis) in out.iter_mut().zip(mode) {
                *value += coefficient * basis;
            }
        }
        out
    }

    pub fn reconstruct_snapshot(&self, snapshot: &[f64]) -> Vec<f64> {
        self.reconstruct(&self.project(snapshot))
    }

    pub fn relative_error(&self, snapshot: &[f64]) -> f64 {
        let reconstruction = self.reconstruct_snapshot(snapshot);
        let residual: f64 = snapshot
            .iter()
            .zip(&reconstruction)
            .map(|(a, b)| (a - b) * (a - b))
            .sum();
        let norm: f64 = snapshot.iter().map(|value| value * value).sum();
        (residual / norm.max(1.0e-30)).sqrt()
    }

    pub fn in_domain(&self, snapshot: &[f64]) -> bool {
        self.domain.contains(&self.project(snapshot))
    }

    /// Deterministic hash of the ROM coefficients, domain, and bound.
    pub fn hash(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        let mut eat = |value: f64| {
            for byte in value.to_bits().to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x100_0000_01b3);
            }
        };
        eat(self.rank as f64);
        eat(self.error_bound);
        for value in &self.mean {
            eat(*value);
        }
        for mode in &self.modes {
            for value in mode {
                eat(*value);
            }
        }
        for value in &self.singular_values {
            eat(*value);
        }
        for value in self.domain.min.iter().chain(&self.domain.max) {
            eat(*value);
        }
        hash
    }

    fn relative_error_set(&self, snapshots: &[Vec<f64>]) -> f64 {
        let mut residual = 0.0f64;
        let mut norm = 0.0f64;
        for snapshot in snapshots {
            let reconstruction = self.reconstruct_snapshot(snapshot);
            residual += snapshot
                .iter()
                .zip(&reconstruction)
                .map(|(a, b)| (a - b) * (a - b))
                .sum::<f64>();
            norm += snapshot.iter().map(|value| value * value).sum::<f64>();
        }
        (residual / norm.max(1.0e-30)).sqrt()
    }
}

/// Serialized POD coefficients/modes for bundle packing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RomPack {
    pub mean: Vec<f64>,
    pub modes: Vec<Vec<f64>>,
    pub singular_values: Vec<f64>,
    pub rank: usize,
    pub error_bound: f64,
    pub domain: CoefficientDomain,
    pub fallback: RomFallback,
    pub hash: u64,
}

impl RomPack {
    pub fn from_rom(rom: &PodRom) -> Self {
        Self {
            mean: rom.mean.clone(),
            modes: rom.modes.clone(),
            singular_values: rom.singular_values.clone(),
            rank: rom.rank,
            error_bound: rom.error_bound,
            domain: rom.domain.clone(),
            fallback: rom.fallback,
            hash: rom.hash(),
        }
    }

    pub fn to_rom(&self) -> Result<PodRom, String> {
        if self.rank == 0
            || self.rank != self.modes.len()
            || self.rank != self.singular_values.len()
        {
            return Err("packed ROM rank/channel lengths disagree".into());
        }
        let dimension = self.mean.len();
        if dimension == 0
            || self.modes.iter().any(|mode| mode.len() != dimension)
            || self.domain.min.len() != self.rank
            || self.domain.max.len() != self.rank
            || !self.error_bound.is_finite()
            || self.error_bound < 0.0
            || self
                .mean
                .iter()
                .chain(self.modes.iter().flatten())
                .chain(&self.singular_values)
                .chain(&self.domain.min)
                .chain(&self.domain.max)
                .any(|value| !value.is_finite())
        {
            return Err("packed ROM is malformed".into());
        }
        let rom = PodRom {
            mean: self.mean.clone(),
            modes: self.modes.clone(),
            singular_values: self.singular_values.clone(),
            rank: self.rank,
            error_bound: self.error_bound,
            domain: self.domain.clone(),
            fallback: self.fallback,
        };
        if rom.hash() != self.hash {
            return Err("packed ROM hash mismatch".into());
        }
        Ok(rom)
    }

    /// Approximate packed payload in bytes (coefficients + modes + domain).
    pub fn approx_bytes(&self) -> usize {
        self.mean.len() * 8
            + self.modes.iter().map(|mode| mode.len() * 8).sum::<usize>()
            + self.singular_values.len() * 8
            + (self.domain.min.len() + self.domain.max.len()) * 8
            + 64
    }
}

/// Training data for regenerating a ROM instead of packing modes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RomTraining {
    pub training: Vec<Vec<f64>>,
    pub validation: Vec<Vec<f64>>,
    pub rank: usize,
    pub fallback: RomFallback,
}

impl RomTraining {
    pub fn fit(&self) -> Result<PodRom, String> {
        PodRom::fit(&self.training, &self.validation, self.rank, self.fallback)
    }

    pub fn approx_bytes(&self) -> usize {
        (self.training.len() + self.validation.len())
            * self.training.first().map_or(0, Vec::len)
            * 8
            + 32
    }
}

/// A bundle either packs the ROM coefficients or regenerates them from training.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum RomMode {
    Packed(RomPack),
    Regenerate(RomTraining),
}

impl RomMode {
    pub fn materialize(&self) -> Result<PodRom, String> {
        match self {
            Self::Packed(pack) => pack.to_rom(),
            Self::Regenerate(training) => training.fit(),
        }
    }

    pub fn source_hash(&self) -> u64 {
        match self {
            Self::Packed(pack) => pack.hash,
            Self::Regenerate(training) => {
                let mut hash = 0xcbf2_9ce4_8422_2325u64;
                let mut eat = |value: f64| {
                    for byte in value.to_bits().to_le_bytes() {
                        hash ^= u64::from(byte);
                        hash = hash.wrapping_mul(0x100_0000_01b3);
                    }
                };
                for snapshot in training.training.iter().chain(&training.validation) {
                    for value in snapshot {
                        eat(*value);
                    }
                }
                eat(training.rank as f64);
                hash
            }
        }
    }

    pub fn approx_bytes(&self) -> usize {
        match self {
            Self::Packed(pack) => pack.approx_bytes(),
            Self::Regenerate(training) => training.approx_bytes(),
        }
    }
}

/// Serialized POD coefficients/modes for bundle packing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RomStatus {
    Ok,
    Fallback,
    OutOfDomain,
    ErrorBoundExceeded,
    InvalidatedTopology,
    InvalidatedRom,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RomOutcome {
    pub status: RomStatus,
    pub reconstruction: Option<Vec<f64>>,
    pub relative_error: f64,
    pub used_fallback: bool,
}

/// T3.6 certificate: topology hash, ROM hash, domain, bound, fallback, load hash.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RomCertificate {
    pub topology_hash: u64,
    pub rom_hash: u64,
    pub rank: usize,
    pub error_bound: f64,
    pub domain: CoefficientDomain,
    pub fallback: RomFallback,
    pub load_hash: u64,
}

impl RomCertificate {
    pub fn new(rom: &PodRom, topology: &TopologySignature) -> Self {
        let rom_hash = rom.hash();
        let mut load_hash = 0xcbf2_9ce4_8422_2325u64;
        for value in [
            rom_hash,
            topology.hash,
            rom.rank as u64,
            rom.error_bound.to_bits(),
            match rom.fallback {
                RomFallback::None => 0,
                RomFallback::PackedIr => 1,
                RomFallback::Regenerate => 2,
            },
        ] {
            for byte in value.to_le_bytes() {
                load_hash ^= u64::from(byte);
                load_hash = load_hash.wrapping_mul(0x100_0000_01b3);
            }
        }
        Self {
            topology_hash: topology.hash,
            rom_hash,
            rank: rom.rank,
            error_bound: rom.error_bound,
            domain: rom.domain.clone(),
            fallback: rom.fallback,
            load_hash,
        }
    }

    pub fn verify_topology(&self, topology: &TopologySignature) -> Result<(), String> {
        if self.topology_hash != topology.hash {
            return Err("topology hash changed".into());
        }
        Ok(())
    }

    pub fn verify_rom(&self, rom: &PodRom) -> Result<(), String> {
        if self.rom_hash != rom.hash() {
            return Err("ROM hash changed".into());
        }
        if self.rank != rom.rank || self.error_bound != rom.error_bound {
            return Err("ROM rank/error bound disagrees with the certificate".into());
        }
        Ok(())
    }

    pub fn verify_load(&self, load_hash: u64) -> Result<(), String> {
        if self.load_hash != load_hash {
            return Err("bundle load hash changed".into());
        }
        Ok(())
    }

    pub fn evaluate(
        &self,
        rom: &PodRom,
        topology: &TopologySignature,
        snapshot: &[f64],
    ) -> Result<RomOutcome, String> {
        if self.topology_hash != topology.hash {
            return Ok(RomOutcome {
                status: RomStatus::InvalidatedTopology,
                reconstruction: None,
                relative_error: 0.0,
                used_fallback: false,
            });
        }
        if self.verify_rom(rom).is_err() {
            return Ok(RomOutcome {
                status: RomStatus::InvalidatedRom,
                reconstruction: None,
                relative_error: 0.0,
                used_fallback: false,
            });
        }
        if !rom.in_domain(snapshot) {
            return Ok(self.fallback_or(RomStatus::OutOfDomain, 0.0));
        }
        let reconstruction = rom.reconstruct_snapshot(snapshot);
        let error = rom.relative_error(snapshot);
        if error > self.error_bound + 1.0e-12 {
            return Ok(self.fallback_or(RomStatus::ErrorBoundExceeded, error));
        }
        Ok(RomOutcome {
            status: RomStatus::Ok,
            reconstruction: Some(reconstruction),
            relative_error: error,
            used_fallback: false,
        })
    }

    fn fallback_or(&self, status: RomStatus, error: f64) -> RomOutcome {
        if self.fallback == RomFallback::None {
            RomOutcome {
                status,
                reconstruction: None,
                relative_error: error,
                used_fallback: false,
            }
        } else {
            RomOutcome {
                status: RomStatus::Fallback,
                reconstruction: None,
                relative_error: error,
                used_fallback: true,
            }
        }
    }
}

/// Declared bundle load budget in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleBudget {
    pub max_bytes: usize,
}

impl BundleBudget {
    pub fn new(max_bytes: usize) -> Result<Self, String> {
        if max_bytes == 0 {
            return Err("bundle budget must be non-zero".into());
        }
        Ok(Self { max_bytes })
    }

    /// Measure the ROM payload and optional assembled IR against the budget.
    pub fn check(&self, rom_bytes: usize, assembly_bytes: usize) -> Result<BundleLoad, String> {
        let total_bytes = rom_bytes
            .checked_add(assembly_bytes)
            .ok_or_else(|| "bundle load size overflow".to_string())?;
        if total_bytes > self.max_bytes {
            return Err(format!(
                "bundle load {total_bytes} bytes exceeds budget {} bytes",
                self.max_bytes
            ));
        }
        Ok(BundleLoad {
            budget_bytes: self.max_bytes,
            rom_bytes,
            assembly_bytes,
            total_bytes,
        })
    }
}

/// Measured bundle load against the declared budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleLoad {
    pub budget_bytes: usize,
    pub rom_bytes: usize,
    pub assembly_bytes: usize,
    pub total_bytes: usize,
}

impl BundleLoad {
    pub fn within_budget(&self) -> bool {
        self.total_bytes <= self.budget_bytes
    }

    pub fn headroom_bytes(&self) -> usize {
        self.budget_bytes - self.total_bytes
    }
}

impl RomMode {
    pub fn check_budget(
        &self,
        assembly: Option<&ResponseAssembly>,
        budget: BundleBudget,
    ) -> Result<BundleLoad, String> {
        budget.check(
            self.approx_bytes(),
            assembly.map_or(0, ResponseAssembly::approx_bytes),
        )
    }
}

impl RationalKrylovMode {
    pub fn check_budget(
        &self,
        assembly: Option<&ResponseAssembly>,
        budget: BundleBudget,
    ) -> Result<BundleLoad, String> {
        budget.check(
            self.approx_bytes(),
            assembly.map_or(0, ResponseAssembly::approx_bytes),
        )
    }
}

impl BalancedMode {
    pub fn check_budget(
        &self,
        assembly: Option<&ResponseAssembly>,
        budget: BundleBudget,
    ) -> Result<BundleLoad, String> {
        budget.check(
            self.approx_bytes(),
            assembly.map_or(0, ResponseAssembly::approx_bytes),
        )
    }
}

/// Outcome of a frequency-domain ROM evaluation.
#[derive(Clone, Debug, PartialEq)]
pub struct FrequencyOutcome {
    pub status: RomStatus,
    pub response: Option<f64>,
    pub relative_error: f64,
    pub used_fallback: bool,
}

fn certificate_load_hash(
    rom_hash: u64,
    topology_hash: u64,
    rank: usize,
    error_bound: f64,
    fallback: RomFallback,
) -> u64 {
    let mut load_hash = 0xcbf2_9ce4_8422_2325u64;
    for value in [
        rom_hash,
        topology_hash,
        rank as u64,
        error_bound.to_bits(),
        match fallback {
            RomFallback::None => 0,
            RomFallback::PackedIr => 1,
            RomFallback::Regenerate => 2,
        },
    ] {
        for byte in value.to_le_bytes() {
            load_hash ^= u64::from(byte);
            load_hash = load_hash.wrapping_mul(0x100_0000_01b3);
        }
    }
    load_hash
}

/// T3.6 certificate for a rational Krylov reduced transfer function.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RationalCertificate {
    pub topology_hash: u64,
    pub rom_hash: u64,
    pub rank: usize,
    pub error_bound: f64,
    pub frequency_domain: [f64; 2],
    pub fallback: RomFallback,
    pub load_hash: u64,
}

impl RationalCertificate {
    pub fn new(rom: &RationalKrylovRom, topology: &TopologySignature) -> Self {
        let rom_hash = rom.hash();
        Self {
            topology_hash: topology.hash,
            rom_hash,
            rank: rom.rank(),
            error_bound: rom.error_bound,
            frequency_domain: rom.frequency_domain,
            fallback: rom.fallback,
            load_hash: certificate_load_hash(
                rom_hash,
                topology.hash,
                rom.rank(),
                rom.error_bound,
                rom.fallback,
            ),
        }
    }

    pub fn verify_topology(&self, topology: &TopologySignature) -> Result<(), String> {
        if self.topology_hash != topology.hash {
            return Err("topology hash changed".into());
        }
        Ok(())
    }

    pub fn verify_rom(&self, rom: &RationalKrylovRom) -> Result<(), String> {
        if self.rom_hash != rom.hash() {
            return Err("rational ROM hash changed".into());
        }
        if self.rank != rom.rank()
            || self.error_bound != rom.error_bound
            || self.frequency_domain != rom.frequency_domain
        {
            return Err("rational ROM rank/bound/domain disagrees with the certificate".into());
        }
        Ok(())
    }

    pub fn verify_load(&self, load_hash: u64) -> Result<(), String> {
        if self.load_hash != load_hash {
            return Err("bundle load hash changed".into());
        }
        Ok(())
    }

    pub fn evaluate(
        &self,
        rom: &RationalKrylovRom,
        topology: &TopologySignature,
        frequency: f64,
    ) -> Result<FrequencyOutcome, String> {
        if let Some(outcome) = self.invalidated(rom, topology) {
            return Ok(outcome);
        }
        if !rom.in_domain(frequency) {
            return Ok(self.fallback_or(RomStatus::OutOfDomain, 0.0));
        }
        Ok(FrequencyOutcome {
            status: RomStatus::Ok,
            response: Some(rom.transfer(frequency)?),
            relative_error: 0.0,
            used_fallback: false,
        })
    }

    /// Evaluate with the observed error against a full reference model.
    pub fn evaluate_against(
        &self,
        rom: &RationalKrylovRom,
        topology: &TopologySignature,
        full_a: &[Vec<f64>],
        full_b: &[f64],
        full_c: &[f64],
        frequency: f64,
    ) -> Result<FrequencyOutcome, String> {
        if let Some(outcome) = self.invalidated(rom, topology) {
            return Ok(outcome);
        }
        if !rom.in_domain(frequency) {
            return Ok(self.fallback_or(RomStatus::OutOfDomain, 0.0));
        }
        let error = rom.relative_error(full_a, full_b, full_c, frequency)?;
        if error > self.error_bound + 1.0e-12 {
            return Ok(self.fallback_or(RomStatus::ErrorBoundExceeded, error));
        }
        Ok(FrequencyOutcome {
            status: RomStatus::Ok,
            response: Some(rom.transfer(frequency)?),
            relative_error: error,
            used_fallback: false,
        })
    }

    fn invalidated(
        &self,
        rom: &RationalKrylovRom,
        topology: &TopologySignature,
    ) -> Option<FrequencyOutcome> {
        if self.topology_hash != topology.hash {
            return Some(FrequencyOutcome {
                status: RomStatus::InvalidatedTopology,
                response: None,
                relative_error: 0.0,
                used_fallback: false,
            });
        }
        if self.verify_rom(rom).is_err() {
            return Some(FrequencyOutcome {
                status: RomStatus::InvalidatedRom,
                response: None,
                relative_error: 0.0,
                used_fallback: false,
            });
        }
        None
    }

    fn fallback_or(&self, status: RomStatus, error: f64) -> FrequencyOutcome {
        if self.fallback == RomFallback::None {
            FrequencyOutcome {
                status,
                response: None,
                relative_error: error,
                used_fallback: false,
            }
        } else {
            FrequencyOutcome {
                status: RomStatus::Fallback,
                response: None,
                relative_error: error,
                used_fallback: true,
            }
        }
    }
}

/// T3.6 certificate for a balanced-truncation reduced transfer function.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BalancedCertificate {
    pub topology_hash: u64,
    pub rom_hash: u64,
    pub rank: usize,
    pub error_bound: f64,
    pub frequency_domain: [f64; 2],
    pub fallback: RomFallback,
    pub load_hash: u64,
}

impl BalancedCertificate {
    pub fn new(rom: &BalancedRom, topology: &TopologySignature) -> Self {
        let rom_hash = rom.hash();
        Self {
            topology_hash: topology.hash,
            rom_hash,
            rank: rom.rank(),
            error_bound: rom.error_bound,
            frequency_domain: rom.frequency_domain,
            fallback: rom.fallback,
            load_hash: certificate_load_hash(
                rom_hash,
                topology.hash,
                rom.rank(),
                rom.error_bound,
                rom.fallback,
            ),
        }
    }

    pub fn verify_topology(&self, topology: &TopologySignature) -> Result<(), String> {
        if self.topology_hash != topology.hash {
            return Err("topology hash changed".into());
        }
        Ok(())
    }

    pub fn verify_rom(&self, rom: &BalancedRom) -> Result<(), String> {
        if self.rom_hash != rom.hash() {
            return Err("balanced ROM hash changed".into());
        }
        if self.rank != rom.rank()
            || self.error_bound != rom.error_bound
            || self.frequency_domain != rom.frequency_domain
        {
            return Err("balanced ROM rank/bound/domain disagrees with the certificate".into());
        }
        Ok(())
    }

    pub fn verify_load(&self, load_hash: u64) -> Result<(), String> {
        if self.load_hash != load_hash {
            return Err("bundle load hash changed".into());
        }
        Ok(())
    }

    pub fn evaluate(
        &self,
        rom: &BalancedRom,
        topology: &TopologySignature,
        frequency: f64,
    ) -> Result<FrequencyOutcome, String> {
        if let Some(outcome) = self.invalidated(rom, topology) {
            return Ok(outcome);
        }
        if !rom.in_domain(frequency) {
            return Ok(self.fallback_or(RomStatus::OutOfDomain, 0.0));
        }
        Ok(FrequencyOutcome {
            status: RomStatus::Ok,
            response: Some(rom.transfer(frequency)?),
            relative_error: 0.0,
            used_fallback: false,
        })
    }

    pub fn evaluate_against(
        &self,
        rom: &BalancedRom,
        topology: &TopologySignature,
        full_a: &[Vec<f64>],
        full_b: &[f64],
        full_c: &[f64],
        frequency: f64,
    ) -> Result<FrequencyOutcome, String> {
        if let Some(outcome) = self.invalidated(rom, topology) {
            return Ok(outcome);
        }
        if !rom.in_domain(frequency) {
            return Ok(self.fallback_or(RomStatus::OutOfDomain, 0.0));
        }
        let error = rom.relative_error(full_a, full_b, full_c, frequency)?;
        if error > self.error_bound + 1.0e-12 {
            return Ok(self.fallback_or(RomStatus::ErrorBoundExceeded, error));
        }
        Ok(FrequencyOutcome {
            status: RomStatus::Ok,
            response: Some(rom.transfer(frequency)?),
            relative_error: error,
            used_fallback: false,
        })
    }

    fn invalidated(
        &self,
        rom: &BalancedRom,
        topology: &TopologySignature,
    ) -> Option<FrequencyOutcome> {
        if self.topology_hash != topology.hash {
            return Some(FrequencyOutcome {
                status: RomStatus::InvalidatedTopology,
                response: None,
                relative_error: 0.0,
                used_fallback: false,
            });
        }
        if self.verify_rom(rom).is_err() {
            return Some(FrequencyOutcome {
                status: RomStatus::InvalidatedRom,
                response: None,
                relative_error: 0.0,
                used_fallback: false,
            });
        }
        None
    }

    fn fallback_or(&self, status: RomStatus, error: f64) -> FrequencyOutcome {
        if self.fallback == RomFallback::None {
            FrequencyOutcome {
                status,
                response: None,
                relative_error: error,
                used_fallback: false,
            }
        } else {
            FrequencyOutcome {
                status: RomStatus::Fallback,
                response: None,
                relative_error: error,
                used_fallback: true,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::topology::{Portal, Room, RoomPortalComplex};

    fn manifold(mu: f64) -> Vec<f64> {
        let base = [0.5, -0.2, 0.3, 0.1, -0.4, 0.2];
        let a = [1.0, 0.5, -0.5, 0.2, 0.8, -0.3];
        let b = [0.2, -0.4, 0.6, 0.3, -0.2, 0.7];
        (0..6)
            .map(|index| base[index] + mu * a[index] + mu * mu * b[index])
            .collect()
    }

    fn snapshots(values: &[f64]) -> Vec<Vec<f64>> {
        values.iter().map(|mu| manifold(*mu)).collect()
    }

    fn topology() -> RoomPortalComplex {
        RoomPortalComplex::new(
            vec![
                Room {
                    id: 0,
                    volume: 100.0,
                    provenance: crate::provenance::Origin::Observed,
                },
                Room {
                    id: 1,
                    volume: 120.0,
                    provenance: crate::provenance::Origin::Observed,
                },
            ],
            vec![Portal {
                id: 10,
                a: 0,
                b: 1,
                aperture: 2.0,
                traversable: true,
                provenance: crate::provenance::Origin::Observed,
            }],
            0.1,
        )
        .unwrap()
    }

    #[test]
    fn pod_reconstructs_the_synthetic_manifold() {
        let training = snapshots(&[-1.0, -0.8, -0.6, -0.4, -0.2, 0.0, 0.2, 0.4, 0.6]);
        let validation = snapshots(&[-0.9, -0.3, 0.1, 0.5, 0.7]);
        let rom = PodRom::fit(&training, &validation, 2, RomFallback::None).unwrap();
        assert_eq!(rom.rank, 2);
        assert!(rom.error_bound < 1.0e-6, "{}", rom.error_bound);
        let sample = manifold(0.35);
        let reconstruction = rom.reconstruct_snapshot(&sample);
        let error = rom.relative_error(&sample);
        assert!(error < rom.error_bound + 1.0e-9);
        assert!((reconstruction[0] - sample[0]).abs() < 1.0e-5);
    }

    #[test]
    fn rank_two_beats_rank_one() {
        let training = snapshots(&[-1.0, -0.7, -0.4, -0.1, 0.2, 0.5, 0.8]);
        let one = PodRom::fit(&training, &training, 1, RomFallback::None).unwrap();
        let two = PodRom::fit(&training, &training, 2, RomFallback::None).unwrap();
        assert!(one.error_bound > two.error_bound);
    }

    #[test]
    fn domain_and_fallback_control() {
        let training = snapshots(&[-1.0, -0.5, 0.0, 0.5, 1.0]);
        let topology = topology().signature().unwrap();
        let rom = PodRom::fit(&training, &training, 2, RomFallback::PackedIr).unwrap();
        let certificate = RomCertificate::new(&rom, &topology);
        let inside = certificate
            .evaluate(&rom, &topology, &manifold(0.3))
            .unwrap();
        assert_eq!(inside.status, RomStatus::Ok);
        assert!(inside.reconstruction.is_some());
        let outside = certificate
            .evaluate(&rom, &topology, &manifold(3.0))
            .unwrap();
        assert_eq!(outside.status, RomStatus::Fallback);
        assert!(outside.used_fallback);
        assert!(outside.reconstruction.is_none());
    }

    #[test]
    fn topology_or_rom_change_invalidates() {
        let training = snapshots(&[-1.0, -0.5, 0.0, 0.5, 1.0]);
        let topology = topology().signature().unwrap();
        let rom = PodRom::fit(&training, &training, 2, RomFallback::None).unwrap();
        let certificate = RomCertificate::new(&rom, &topology);

        let mut changed = topology.clone();
        changed.hash ^= 1;
        let outcome = certificate
            .evaluate(&rom, &changed, &manifold(0.0))
            .unwrap();
        assert_eq!(outcome.status, RomStatus::InvalidatedTopology);

        let weaker = PodRom::fit(&training, &training, 1, RomFallback::None).unwrap();
        let outcome = certificate
            .evaluate(&weaker, &topology, &manifold(0.0))
            .unwrap();
        assert_eq!(outcome.status, RomStatus::InvalidatedRom);
    }

    #[test]
    fn pack_roundtrip_preserves_hash_and_reconstruction() {
        let training = snapshots(&[-1.0, -0.5, 0.0, 0.5, 1.0]);
        let rom = PodRom::fit(&training, &training, 2, RomFallback::PackedIr).unwrap();
        let pack = RomPack::from_rom(&rom);
        let back = pack.to_rom().unwrap();
        assert_eq!(back.hash(), rom.hash());
        assert_eq!(
            back.reconstruct_snapshot(&manifold(0.3)),
            rom.reconstruct_snapshot(&manifold(0.3))
        );
        assert!(pack.approx_bytes() > 0);
    }

    #[test]
    fn regenerate_matches_packed() {
        let training = snapshots(&[-1.0, -0.4, 0.2, 0.7]);
        let rom = PodRom::fit(&training, &training, 2, RomFallback::Regenerate).unwrap();
        let packed = RomMode::Packed(RomPack::from_rom(&rom));
        let regenerated = RomMode::Regenerate(RomTraining {
            training: training.clone(),
            validation: training.clone(),
            rank: 2,
            fallback: RomFallback::Regenerate,
        });
        assert_eq!(
            packed.materialize().unwrap().hash(),
            regenerated.materialize().unwrap().hash()
        );
        assert!(packed.source_hash() != 0);
        assert!(regenerated.source_hash() != 0);
    }

    #[test]
    fn tampered_pack_is_refused() {
        let training = snapshots(&[-1.0, 0.0, 1.0]);
        let rom = PodRom::fit(&training, &training, 2, RomFallback::None).unwrap();
        let mut pack = RomPack::from_rom(&rom);
        pack.modes[0][0] += 1.0;
        assert!(pack.to_rom().is_err());
        let mut pack = RomPack::from_rom(&rom);
        pack.hash ^= 1;
        assert!(pack.to_rom().is_err());
        let mut pack = RomPack::from_rom(&rom);
        pack.rank = 1;
        assert!(pack.to_rom().is_err());
    }

    #[test]
    fn pack_roundtrips_through_json() {
        let training = snapshots(&[-1.0, 0.0, 1.0]);
        let rom = PodRom::fit(&training, &training, 2, RomFallback::None).unwrap();
        let pack = RomPack::from_rom(&rom);
        let json = serde_json::to_string(&pack).unwrap();
        let back: RomPack = serde_json::from_str(&json).unwrap();
        assert_eq!(back, pack);
        assert_eq!(back.to_rom().unwrap().hash(), rom.hash());
    }

    fn lti_system() -> (Vec<Vec<f64>>, Vec<f64>, Vec<f64>) {
        let a = vec![vec![-0.1, 0.0], vec![0.0, -0.2]];
        let b = vec![1.0, 1.0];
        let c = vec![1.0, -1.0];
        (a, b, c)
    }

    fn lti_four_mode() -> (Vec<Vec<f64>>, Vec<f64>, Vec<f64>) {
        let a = vec![vec![-0.1, 0.0], vec![0.0, -0.2]];
        let b = vec![1.0, 0.5];
        let c = vec![1.0, -0.5];
        (a, b, c)
    }

    fn response_modes(amplitude: f64) -> Vec<ResponseMode> {
        vec![
            ResponseMode {
                room: 0,
                frequency: 80.0,
                damping: 3.0,
                amplitude,
            },
            ResponseMode {
                room: 1,
                frequency: 160.0,
                damping: 5.0,
                amplitude: 0.5 * amplitude,
            },
        ]
    }

    #[test]
    fn assembly_ir_is_deterministic_and_has_a_hash() {
        let topology = topology().signature().unwrap();
        let a = ResponseAssembly::assemble(&topology, &response_modes(1.0), 1000.0, 0.05).unwrap();
        let b = ResponseAssembly::assemble(&topology, &response_modes(1.0), 1000.0, 0.05).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.ir.len(), 50);
        assert!(a.hash != 0);
        assert!(a.frequency_response(80.0) > a.frequency_response(40.0));
        assert!(a.approx_bytes() > 0);
    }

    #[test]
    fn same_topology_patch_changes_ir_but_not_topology_hash() {
        let topology = topology().signature().unwrap();
        let base =
            ResponseAssembly::assemble(&topology, &response_modes(1.0), 1000.0, 0.05).unwrap();
        let patched = base.patch(&topology, &response_modes(1.5)).unwrap();
        assert_eq!(patched.topology_hash, base.topology_hash);
        assert_ne!(patched.hash, base.hash);
        assert_ne!(patched.ir, base.ir);

        let mut changed = topology.clone();
        changed.hash ^= 1;
        assert!(base.patch(&changed, &response_modes(1.5)).is_err());
    }

    #[test]
    fn assembly_certificate_tracks_topology_and_load() {
        let topology = topology().signature().unwrap();
        let base =
            ResponseAssembly::assemble(&topology, &response_modes(1.0), 1000.0, 0.05).unwrap();
        let certificate = AssemblyCertificate::new(&base);
        certificate.verify_topology(&topology).unwrap();
        certificate.verify_assembly(&base).unwrap();
        certificate.verify_load(certificate.load_hash).unwrap();
        let patched = base.patch(&topology, &response_modes(1.5)).unwrap();
        assert!(certificate.verify_assembly(&patched).is_err());
        certificate.verify_topology(&topology).unwrap();
    }

    #[test]
    fn invalid_assembly_inputs_are_refused() {
        let topology = topology().signature().unwrap();
        assert!(ResponseAssembly::assemble(&topology, &[], 1000.0, 0.1).is_err());
        assert!(
            ResponseAssembly::assemble(
                &topology,
                &[ResponseMode {
                    room: 0,
                    frequency: 80.0,
                    damping: -1.0,
                    amplitude: 1.0,
                }],
                1000.0,
                0.1
            )
            .is_err()
        );
        assert!(ResponseAssembly::assemble(&topology, &response_modes(1.0), 0.0, 0.1).is_err());
        assert!(ResponseAssembly::assemble(&topology, &response_modes(1.0), 1000.0, 0.0).is_err());
    }

    #[test]
    fn balanced_truncation_two_mode_fixture() {
        let (a, b, c) = lti_four_mode();
        let two = BalancedRom::fit(
            a.clone(),
            b.clone(),
            c.clone(),
            2,
            [0.01, 2.0],
            RomFallback::None,
        )
        .unwrap();
        assert_eq!(two.rank(), 2);
        assert!(two.error_bound < 0.1, "{}", two.error_bound);
        for frequency in [0.05, 0.1, 0.5, 1.0] {
            assert!(two.in_domain(frequency));
            let full = transfer(&a, &b, &c, frequency).unwrap();
            let reduced = two.transfer(frequency).unwrap();
            assert!((full - reduced).abs() / full.abs().max(1.0e-12) < 0.1);
        }
        let one = BalancedRom::fit(a, b, c, 1, [0.01, 2.0], RomFallback::None).unwrap();
        assert!(one.error_bound > two.error_bound);
    }

    #[test]
    fn balanced_pack_and_regenerate_agree() {
        let (a, b, c) = lti_four_mode();
        let rom = BalancedRom::fit(
            a.clone(),
            b.clone(),
            c.clone(),
            2,
            [0.01, 2.0],
            RomFallback::Regenerate,
        )
        .unwrap();
        let packed = BalancedMode::Packed(BalancedPack::from_rom(&rom));
        let regenerated = BalancedMode::Regenerate(BalancedTraining {
            a,
            b,
            c,
            rank: 2,
            frequency_domain: [0.01, 2.0],
            fallback: RomFallback::Regenerate,
        });
        assert_eq!(
            packed.materialize().unwrap().hash(),
            regenerated.materialize().unwrap().hash()
        );
        assert!(BalancedPack::from_rom(&rom).approx_bytes() > 0);
    }

    #[test]
    fn balanced_tamper_or_invalid_input_is_refused() {
        let (a, b, c) = lti_four_mode();
        let rom = BalancedRom::fit(
            a.clone(),
            b.clone(),
            c.clone(),
            2,
            [0.01, 2.0],
            RomFallback::None,
        )
        .unwrap();
        let mut pack = BalancedPack::from_rom(&rom);
        pack.hash ^= 1;
        assert!(pack.to_rom().is_err());
        let mut pack = BalancedPack::from_rom(&rom);
        pack.b[0] += 1.0;
        assert!(pack.to_rom().is_err());
        assert!(BalancedRom::fit(a, b, c, 0, [0.01, 2.0], RomFallback::None).is_err());
    }

    #[test]
    fn rational_krylov_two_mode_fixture() {
        let (a, b, c) = lti_system();
        let rom = RationalKrylovRom::fit(
            a.clone(),
            b.clone(),
            c.clone(),
            vec![0.1, 0.2],
            [0.01, 2.0],
            RomFallback::None,
        )
        .unwrap();
        assert_eq!(rom.rank(), 2);
        assert!(rom.error_bound < 1.0e-2, "{}", rom.error_bound);
        for frequency in [0.05, 0.1, 0.5, 1.0] {
            let error = rom.relative_error(&a, &b, &c, frequency).unwrap();
            assert!(error < 1.0e-2, "{frequency}: {error}");
            assert!(rom.in_domain(frequency));
        }
    }

    #[test]
    fn rational_rank_two_beats_rank_one() {
        let (a, b, c) = lti_system();
        let one = RationalKrylovRom::fit(
            a.clone(),
            b.clone(),
            c.clone(),
            vec![0.1],
            [0.01, 2.0],
            RomFallback::None,
        )
        .unwrap();
        let two = RationalKrylovRom::fit(
            a.clone(),
            b.clone(),
            c.clone(),
            vec![0.1, 0.2],
            [0.01, 2.0],
            RomFallback::None,
        )
        .unwrap();
        assert!(one.error_bound > two.error_bound);
    }

    #[test]
    fn rational_pack_and_regenerate_agree() {
        let (a, b, c) = lti_system();
        let rom = RationalKrylovRom::fit(
            a.clone(),
            b.clone(),
            c.clone(),
            vec![0.1, 0.2],
            [0.01, 2.0],
            RomFallback::Regenerate,
        )
        .unwrap();
        let packed = RationalKrylovMode::Packed(RationalKrylovPack::from_rom(&rom));
        let regenerated = RationalKrylovMode::Regenerate(RationalKrylovTraining {
            a,
            b,
            c,
            shifts: vec![0.1, 0.2],
            frequency_domain: [0.01, 2.0],
            fallback: RomFallback::Regenerate,
        });
        assert_eq!(
            packed.materialize().unwrap().hash(),
            regenerated.materialize().unwrap().hash()
        );
        assert!(RationalKrylovPack::from_rom(&rom).approx_bytes() > 0);
    }

    #[test]
    fn rational_tamper_or_singular_shift_is_refused() {
        let (a, b, c) = lti_system();
        let rom = RationalKrylovRom::fit(
            a.clone(),
            b.clone(),
            c.clone(),
            vec![0.1, 0.2],
            [0.01, 2.0],
            RomFallback::None,
        )
        .unwrap();
        let mut pack = RationalKrylovPack::from_rom(&rom);
        pack.hash ^= 1;
        assert!(pack.to_rom().is_err());
        let mut pack = RationalKrylovPack::from_rom(&rom);
        pack.b[0] += 1.0;
        assert!(pack.to_rom().is_err());
        assert!(
            RationalKrylovRom::fit(a, b, c, vec![-0.1], [0.01, 2.0], RomFallback::None).is_err()
        );
    }

    #[test]
    fn bundle_budget_measures_packed_and_regenerated_pod() {
        let training = snapshots(&[-1.0, -0.5, 0.0, 0.5, 1.0]);
        let topology = topology().signature().unwrap();
        let rom = PodRom::fit(&training, &training, 2, RomFallback::None).unwrap();
        let pack = RomPack::from_rom(&rom);
        let packed = RomMode::Packed(pack.clone());
        let regenerated = RomMode::Regenerate(RomTraining {
            training: training.clone(),
            validation: training.clone(),
            rank: 2,
            fallback: RomFallback::None,
        });
        let assembly =
            ResponseAssembly::assemble(&topology, &response_modes(1.0), 1000.0, 0.05).unwrap();
        let budget =
            BundleBudget::new(pack.approx_bytes() + assembly.approx_bytes() + 128).unwrap();
        let load = packed.check_budget(Some(&assembly), budget).unwrap();
        assert_eq!(load.rom_bytes, pack.approx_bytes());
        assert_eq!(load.assembly_bytes, assembly.approx_bytes());
        assert_eq!(
            load.total_bytes,
            pack.approx_bytes() + assembly.approx_bytes()
        );
        assert!(load.within_budget());
        assert_eq!(load.headroom_bytes(), 128);

        let regenerated_load = regenerated.check_budget(None, budget).unwrap();
        assert_eq!(regenerated_load.rom_bytes, regenerated.approx_bytes());
        assert_eq!(regenerated_load.assembly_bytes, 0);
        assert!(regenerated_load.rom_bytes > 0);
    }

    #[test]
    fn bundle_budget_rejects_an_oversized_payload() {
        let training = snapshots(&[-1.0, 0.0, 1.0]);
        let rom = PodRom::fit(&training, &training, 2, RomFallback::None).unwrap();
        let packed = RomMode::Packed(RomPack::from_rom(&rom));
        let bytes = packed.approx_bytes();
        let budget = BundleBudget::new(bytes - 1).unwrap();
        let error = packed.check_budget(None, budget).unwrap_err();
        assert!(error.contains("exceeds budget"), "{error}");
        let budget = BundleBudget::new(bytes).unwrap();
        let load = packed.check_budget(None, budget).unwrap();
        assert_eq!(load.headroom_bytes(), 0);
        assert!(load.within_budget());
        assert!(BundleBudget::new(0).is_err());
    }

    #[test]
    fn bundle_budget_covers_rational_and_balanced_modes() {
        let (a, b, c) = lti_system();
        let rational_training = RationalKrylovTraining {
            a: a.clone(),
            b: b.clone(),
            c: c.clone(),
            shifts: vec![0.1, 0.2],
            frequency_domain: [0.01, 2.0],
            fallback: RomFallback::None,
        };
        let rational = rational_training.fit().unwrap();
        let rational_packed = RationalKrylovMode::Packed(RationalKrylovPack::from_rom(&rational));
        let rational_regenerated = RationalKrylovMode::Regenerate(rational_training.clone());
        assert!(rational_packed.approx_bytes() > 0);
        assert!(rational_regenerated.approx_bytes() > 0);
        for mode in [&rational_packed, &rational_regenerated] {
            let budget = BundleBudget::new(mode.approx_bytes()).unwrap();
            let load = mode.check_budget(None, budget).unwrap();
            assert_eq!(load.total_bytes, mode.approx_bytes());
        }

        let (a, b, c) = lti_four_mode();
        let balanced_training = BalancedTraining {
            a: a.clone(),
            b: b.clone(),
            c: c.clone(),
            rank: 2,
            frequency_domain: [0.01, 2.0],
            fallback: RomFallback::None,
        };
        let balanced = balanced_training.fit().unwrap();
        let balanced_packed = BalancedMode::Packed(BalancedPack::from_rom(&balanced));
        let balanced_regenerated = BalancedMode::Regenerate(balanced_training);
        assert!(balanced_packed.approx_bytes() > 0);
        assert!(balanced_regenerated.approx_bytes() > 0);
        for mode in [&balanced_packed, &balanced_regenerated] {
            let budget = BundleBudget::new(mode.approx_bytes()).unwrap();
            let load = mode.check_budget(None, budget).unwrap();
            assert_eq!(load.total_bytes, mode.approx_bytes());
        }
    }

    #[test]
    fn bundle_load_roundtrips_through_json() {
        let budget = BundleBudget::new(4096).unwrap();
        let load = budget.check(1024, 2048).unwrap();
        assert_eq!(load.total_bytes, 3072);
        assert_eq!(load.headroom_bytes(), 1024);
        let json = serde_json::to_string(&load).unwrap();
        let back: BundleLoad = serde_json::from_str(&json).unwrap();
        assert_eq!(back, load);
    }

    #[test]
    fn rational_certificate_covers_topology_domain_and_load() {
        let (a, b, c) = lti_system();
        let topology = topology().signature().unwrap();
        let rom = RationalKrylovRom::fit(
            a.clone(),
            b.clone(),
            c.clone(),
            vec![0.1, 0.2],
            [0.01, 2.0],
            RomFallback::Regenerate,
        )
        .unwrap();
        let certificate = RationalCertificate::new(&rom, &topology);
        certificate.verify_topology(&topology).unwrap();
        certificate.verify_rom(&rom).unwrap();
        certificate.verify_load(certificate.load_hash).unwrap();
        assert!(certificate.verify_load(certificate.load_hash ^ 1).is_err());

        let inside = certificate.evaluate(&rom, &topology, 0.2).unwrap();
        assert_eq!(inside.status, RomStatus::Ok);
        assert!(inside.response.unwrap().is_finite());
        let outside = certificate.evaluate(&rom, &topology, 50.0).unwrap();
        assert_eq!(outside.status, RomStatus::Fallback);
        assert!(outside.used_fallback);

        let mut changed = topology.clone();
        changed.hash ^= 1;
        let invalid = certificate.evaluate(&rom, &changed, 0.2).unwrap();
        assert_eq!(invalid.status, RomStatus::InvalidatedTopology);

        let one =
            RationalKrylovRom::fit(a, b, c, vec![0.1], [0.01, 2.0], RomFallback::None).unwrap();
        let tampered = certificate.evaluate(&one, &topology, 0.2).unwrap();
        assert_eq!(tampered.status, RomStatus::InvalidatedRom);
    }

    #[test]
    fn rational_certificate_pack_and_regenerate_agree() {
        let (a, b, c) = lti_system();
        let topology = topology().signature().unwrap();
        let training = RationalKrylovTraining {
            a: a.clone(),
            b: b.clone(),
            c: c.clone(),
            shifts: vec![0.1, 0.2],
            frequency_domain: [0.01, 2.0],
            fallback: RomFallback::PackedIr,
        };
        let fresh = training.fit().unwrap();
        let packed = RationalKrylovMode::Packed(RationalKrylovPack::from_rom(&fresh))
            .materialize()
            .unwrap();
        assert_eq!(
            RationalCertificate::new(&fresh, &topology),
            RationalCertificate::new(&packed, &topology)
        );
        let certificate = RationalCertificate::new(&packed, &topology);
        assert_eq!(
            certificate
                .evaluate_against(&packed, &topology, &a, &b, &c, 0.2)
                .unwrap()
                .status,
            RomStatus::Ok
        );
    }

    #[test]
    fn rational_certificate_rejects_error_above_bound() {
        let (a, b, c) = lti_system();
        let topology = topology().signature().unwrap();
        let rom = RationalKrylovRom::fit(
            a.clone(),
            b.clone(),
            c.clone(),
            vec![0.1, 0.2],
            [0.01, 2.0],
            RomFallback::None,
        )
        .unwrap();
        let certificate = RationalCertificate::new(&rom, &topology);
        let mut perturbed = a.clone();
        perturbed[0][0] -= 1.0;
        let outcome = certificate
            .evaluate_against(&rom, &topology, &perturbed, &b, &c, 0.2)
            .unwrap();
        assert_eq!(outcome.status, RomStatus::ErrorBoundExceeded);
        assert!(outcome.relative_error > certificate.error_bound);
        assert!(outcome.response.is_none());
        assert!(!outcome.used_fallback);
    }

    #[test]
    fn balanced_certificate_covers_topology_domain_and_load() {
        let (a, b, c) = lti_four_mode();
        let topology = topology().signature().unwrap();
        let rom = BalancedRom::fit(
            a.clone(),
            b.clone(),
            c.clone(),
            2,
            [0.01, 2.0],
            RomFallback::Regenerate,
        )
        .unwrap();
        let certificate = BalancedCertificate::new(&rom, &topology);
        certificate.verify_topology(&topology).unwrap();
        certificate.verify_rom(&rom).unwrap();
        certificate.verify_load(certificate.load_hash).unwrap();
        let inside = certificate
            .evaluate_against(&rom, &topology, &a, &b, &c, 0.2)
            .unwrap();
        assert_eq!(inside.status, RomStatus::Ok);
        assert!(inside.relative_error <= certificate.error_bound + 1.0e-12);
        let outside = certificate.evaluate(&rom, &topology, 50.0).unwrap();
        assert_eq!(outside.status, RomStatus::Fallback);

        let weaker = BalancedRom::fit(a, b, c, 1, [0.01, 2.0], RomFallback::None).unwrap();
        assert_eq!(
            certificate
                .evaluate(&weaker, &topology, 0.2)
                .unwrap()
                .status,
            RomStatus::InvalidatedRom
        );
        let mut changed = topology.clone();
        changed.hash ^= 1;
        assert_eq!(
            certificate.evaluate(&rom, &changed, 0.2).unwrap().status,
            RomStatus::InvalidatedTopology
        );
    }

    #[test]
    fn balanced_certificate_pack_and_regenerate_agree() {
        let (a, b, c) = lti_four_mode();
        let topology = topology().signature().unwrap();
        let training = BalancedTraining {
            a: a.clone(),
            b: b.clone(),
            c: c.clone(),
            rank: 2,
            frequency_domain: [0.01, 2.0],
            fallback: RomFallback::Regenerate,
        };
        let fresh = training.fit().unwrap();
        let packed = BalancedMode::Packed(BalancedPack::from_rom(&fresh))
            .materialize()
            .unwrap();
        assert_eq!(
            BalancedCertificate::new(&fresh, &topology),
            BalancedCertificate::new(&packed, &topology)
        );
    }

    #[test]
    fn balanced_certificate_rejects_error_above_bound() {
        let (a, b, c) = lti_four_mode();
        let topology = topology().signature().unwrap();
        let rom = BalancedRom::fit(
            a.clone(),
            b.clone(),
            c.clone(),
            2,
            [0.01, 2.0],
            RomFallback::PackedIr,
        )
        .unwrap();
        let certificate = BalancedCertificate::new(&rom, &topology);
        let mut perturbed = a.clone();
        perturbed[0][0] -= 1.0;
        let outcome = certificate
            .evaluate_against(&rom, &topology, &perturbed, &b, &c, 0.2)
            .unwrap();
        assert_eq!(outcome.status, RomStatus::Fallback);
        assert!(outcome.relative_error > certificate.error_bound);
        assert!(outcome.used_fallback);
        assert!(outcome.response.is_none());
    }

    #[test]
    fn certificate_load_hash_is_stable() {
        let training = snapshots(&[-1.0, 0.0, 1.0]);
        let topology = topology().signature().unwrap();
        let rom = PodRom::fit(&training, &training, 2, RomFallback::Regenerate).unwrap();
        let first = RomCertificate::new(&rom, &topology);
        let second = RomCertificate::new(&rom, &topology);
        assert_eq!(first, second);
        first.verify_load(second.load_hash).unwrap();
        assert!(first.verify_load(second.load_hash ^ 1).is_err());
        assert_eq!(first.fallback, RomFallback::Regenerate);
    }
}

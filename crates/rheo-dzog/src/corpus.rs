//! Isolated offline corpus-verdict aggregation (T5.4).
//!
//! `rheo diagnose --batch` produces one row per bundle and field mode. This
//! module is the engine-free half: it applies the three-axis verdict plus the
//! form-gain/null margin to each row and reports whether the corpus passes.
//!
//! Rows carry an opaque numeric bundle id and no game token. An unsupported
//! class cannot win, a field-off row cannot win, and an all-field-off corpus
//! always fails. At least one supported field-on form_gain win is required.

use serde::{Deserialize, Serialize};

pub const CORPUS_SCHEMA: &str = "rheo.corpus/1";

/// One bundle/mode verdict as emitted by the diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BundleVerdict {
    /// Opaque bundle id; no game name or per-game token.
    pub bundle: u64,
    pub field_on: bool,
    /// The class declares a form observable.
    pub supported: bool,
    pub rail_parity: bool,
    pub response_gain: f32,
    pub counterfactual_coherence: bool,
    /// `mean cos(field) - mean cos(null)`.
    pub form_gain: f32,
    /// Permutation-null p95 for `form_gain`.
    pub null_p95: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CorpusPolicy {
    pub min_form_gain: f32,
    pub min_response_gain: f32,
}

impl Default for CorpusPolicy {
    fn default() -> Self {
        Self {
            min_form_gain: 0.05,
            min_response_gain: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerdictReason {
    FieldOff,
    Unsupported,
    RailParityFailed,
    ResponseGainFailed,
    CounterfactualFailed,
    FormGainFailed,
    Win,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BundleDecision {
    pub bundle: u64,
    pub reason: VerdictReason,
    pub win: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CorpusReport {
    pub schema: String,
    pub bundles: usize,
    pub supported: usize,
    pub field_on: usize,
    pub field_off: usize,
    pub wins: usize,
    pub decisions: Vec<BundleDecision>,
    pub passed: bool,
    pub hash: u64,
}

impl CorpusReport {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != CORPUS_SCHEMA {
            return Err(format!("schema {:?} is not {CORPUS_SCHEMA}", self.schema));
        }
        if self.bundles != self.decisions.len() {
            return Err("bundle count disagrees with decisions".into());
        }
        if self.field_on + self.field_off != self.bundles {
            return Err("field on/off counts disagree".into());
        }
        if self.wins
            != self
                .decisions
                .iter()
                .filter(|decision| decision.win)
                .count()
        {
            return Err("win count disagrees with decisions".into());
        }
        if self.passed != (self.wins >= 1) {
            return Err("pass must require at least one win".into());
        }
        if self
            .decisions
            .iter()
            .any(|decision| decision.win && decision.reason != VerdictReason::Win)
        {
            return Err("a winning decision must carry the Win reason".into());
        }
        Ok(())
    }
}

fn fnv_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x100_0000_01b3);
    }
}

fn reason_index(reason: VerdictReason) -> u64 {
    match reason {
        VerdictReason::FieldOff => 0,
        VerdictReason::Unsupported => 1,
        VerdictReason::RailParityFailed => 2,
        VerdictReason::ResponseGainFailed => 3,
        VerdictReason::CounterfactualFailed => 4,
        VerdictReason::FormGainFailed => 5,
        VerdictReason::Win => 6,
    }
}

pub fn aggregate_corpus(
    rows: &[BundleVerdict],
    policy: CorpusPolicy,
) -> Result<CorpusReport, String> {
    if rows.is_empty() {
        return Err("corpus needs at least one bundle verdict".into());
    }
    if !policy.min_form_gain.is_finite() || policy.min_form_gain < 0.0 {
        return Err("min_form_gain must be finite and non-negative".into());
    }
    if !policy.min_response_gain.is_finite() || policy.min_response_gain < 0.0 {
        return Err("min_response_gain must be finite and non-negative".into());
    }
    let mut decisions = Vec::with_capacity(rows.len());
    let mut supported = 0;
    let mut field_on = 0;
    let mut field_off = 0;
    let mut wins = 0;
    for (index, row) in rows.iter().enumerate() {
        if !row.response_gain.is_finite() || !row.form_gain.is_finite() || !row.null_p95.is_finite()
        {
            return Err(format!("bundle {} has a non-finite verdict", row.bundle));
        }
        if rows[..index].iter().any(|other| other.bundle == row.bundle) {
            return Err(format!("duplicate bundle id {}", row.bundle));
        }
        if row.supported {
            supported += 1;
        }
        if row.field_on {
            field_on += 1;
        } else {
            field_off += 1;
        }
        let reason = if !row.field_on {
            VerdictReason::FieldOff
        } else if !row.supported {
            VerdictReason::Unsupported
        } else if !row.rail_parity {
            VerdictReason::RailParityFailed
        } else if row.response_gain <= policy.min_response_gain {
            VerdictReason::ResponseGainFailed
        } else if !row.counterfactual_coherence {
            VerdictReason::CounterfactualFailed
        } else if row.form_gain < row.null_p95 + policy.min_form_gain {
            VerdictReason::FormGainFailed
        } else {
            VerdictReason::Win
        };
        let win = reason == VerdictReason::Win;
        if win {
            wins += 1;
        }
        decisions.push(BundleDecision {
            bundle: row.bundle,
            reason,
            win,
        });
    }
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for decision in &decisions {
        fnv_u64(&mut hash, decision.bundle);
        fnv_u64(&mut hash, reason_index(decision.reason));
        fnv_u64(&mut hash, u64::from(decision.win));
    }
    let report = CorpusReport {
        schema: CORPUS_SCHEMA.into(),
        bundles: rows.len(),
        supported,
        field_on,
        field_off,
        wins,
        decisions,
        passed: wins >= 1,
        hash,
    };
    report.validate()?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn good(bundle: u64) -> BundleVerdict {
        BundleVerdict {
            bundle,
            field_on: true,
            supported: true,
            rail_parity: true,
            response_gain: 0.2,
            counterfactual_coherence: true,
            form_gain: 0.2,
            null_p95: 0.1,
        }
    }

    #[test]
    fn mixed_corpus_passes_with_one_supported_win() {
        let rows = [
            good(1),
            BundleVerdict {
                bundle: 2,
                field_on: false,
                ..good(2)
            },
            BundleVerdict {
                bundle: 3,
                supported: false,
                form_gain: 1.0,
                ..good(3)
            },
        ];
        let report = aggregate_corpus(&rows, CorpusPolicy::default()).unwrap();
        assert_eq!(report.bundles, 3);
        assert_eq!(report.supported, 2);
        assert_eq!(report.field_on, 2);
        assert_eq!(report.field_off, 1);
        assert_eq!(report.wins, 1);
        assert!(report.passed);
        assert_eq!(report.decisions[0].reason, VerdictReason::Win);
        assert_eq!(report.decisions[1].reason, VerdictReason::FieldOff);
        assert_eq!(report.decisions[2].reason, VerdictReason::Unsupported);
        report.validate().unwrap();
    }

    #[test]
    fn all_field_off_corpus_fails() {
        let rows = [
            BundleVerdict {
                bundle: 1,
                field_on: false,
                ..good(1)
            },
            BundleVerdict {
                bundle: 2,
                field_on: false,
                ..good(2)
            },
        ];
        let report = aggregate_corpus(&rows, CorpusPolicy::default()).unwrap();
        assert_eq!(report.wins, 0);
        assert!(!report.passed);
        assert!(
            report
                .decisions
                .iter()
                .all(|decision| decision.reason == VerdictReason::FieldOff)
        );
    }

    #[test]
    fn each_axis_and_the_null_margin_blocks_a_win() {
        let cases = [
            (
                BundleVerdict {
                    rail_parity: false,
                    ..good(1)
                },
                VerdictReason::RailParityFailed,
            ),
            (
                BundleVerdict {
                    response_gain: 0.0,
                    ..good(1)
                },
                VerdictReason::ResponseGainFailed,
            ),
            (
                BundleVerdict {
                    counterfactual_coherence: false,
                    ..good(1)
                },
                VerdictReason::CounterfactualFailed,
            ),
            (
                BundleVerdict {
                    form_gain: 0.12,
                    null_p95: 0.1,
                    ..good(1)
                },
                VerdictReason::FormGainFailed,
            ),
        ];
        for (row, reason) in cases {
            let report = aggregate_corpus(&[row], CorpusPolicy::default()).unwrap();
            assert_eq!(report.decisions[0].reason, reason);
            assert!(!report.passed);
        }
    }

    #[test]
    fn unsupported_high_form_gain_never_wins() {
        let row = BundleVerdict {
            supported: false,
            form_gain: 10.0,
            null_p95: 0.0,
            ..good(1)
        };
        let report = aggregate_corpus(&[row], CorpusPolicy::default()).unwrap();
        assert_eq!(report.wins, 0);
        assert!(!report.passed);
        assert_eq!(report.decisions[0].reason, VerdictReason::Unsupported);
    }

    #[test]
    fn no_per_game_flag_in_the_aggregator() {
        let first = aggregate_corpus(&[good(1)], CorpusPolicy::default()).unwrap();
        let second = aggregate_corpus(&[good(999)], CorpusPolicy::default()).unwrap();
        assert_eq!(first.wins, second.wins);
        assert_eq!(first.passed, second.passed);
        let json = serde_json::to_string(&first).unwrap();
        for token in [
            "game", "pacman", "mario", "raptor", "zelda", "quake", "doom",
        ] {
            assert!(!json.to_lowercase().contains(token), "token {token} leaked");
        }
    }

    #[test]
    fn invalid_corpora_are_refused() {
        assert!(aggregate_corpus(&[], CorpusPolicy::default()).is_err());
        let rows = [good(1), good(1)];
        assert!(aggregate_corpus(&rows, CorpusPolicy::default()).is_err());
        let policy = CorpusPolicy {
            min_form_gain: -1.0,
            ..CorpusPolicy::default()
        };
        assert!(aggregate_corpus(&[good(1)], policy).is_err());
        let mut bad = good(1);
        bad.form_gain = f32::NAN;
        assert!(aggregate_corpus(&[bad], CorpusPolicy::default()).is_err());
    }
}

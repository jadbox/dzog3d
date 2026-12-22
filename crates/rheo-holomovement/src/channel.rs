//! Channel-dilation provenance interface (R5).
//!
//! Observation is not a tag attached to a pixel. A state couples to explicit
//! apparatus/environment channels; orthogonal records yield `Observed`
//! provenance, unoccupied channels remain `Potentiality`, and inferred
//! projections stay `Inferred`. HM2/HM3 will populate these records from the
//! actual state dilation; this module fixes the schema and validation law.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChannelKind {
    /// A measured record channel that acquired evidence.
    Observed,
    /// A projection of the state not directly recorded.
    Inferred,
    /// An unoccupied channel retained as inactive potentiality.
    Potentiality,
    /// An effectively decohered channel that can no longer overlap.
    Inert,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChannelRecord {
    pub id: u64,
    pub probability: f64,
    pub kind: ChannelKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChannelDilation {
    pub records: Vec<ChannelRecord>,
}

impl ChannelDilation {
    pub fn new(mut records: Vec<ChannelRecord>) -> Result<Self, String> {
        if records.is_empty() {
            return Err("channel dilation needs at least one channel".into());
        }
        records.sort_by_key(|record| record.id);
        if records.windows(2).any(|pair| pair[0].id == pair[1].id) {
            return Err("duplicate channel id".into());
        }
        let mut total = 0.0f64;
        for record in &records {
            if !record.probability.is_finite()
                || record.probability < 0.0
                || record.probability > 1.0 + 1.0e-12
            {
                return Err("channel probability is outside [0, 1]".into());
            }
            total += record.probability;
        }
        if (total - 1.0).abs() > 1.0e-9 {
            return Err(format!("channel probabilities sum to {total}, expected 1"));
        }
        Ok(Self { records })
    }

    pub fn observed_count(&self) -> usize {
        self.records
            .iter()
            .filter(|record| record.kind == ChannelKind::Observed)
            .count()
    }

    pub fn potentiality_count(&self) -> usize {
        self.records
            .iter()
            .filter(|record| record.kind == ChannelKind::Potentiality)
            .count()
    }

    pub fn observed_probability(&self) -> f64 {
        self.records
            .iter()
            .filter(|record| record.kind == ChannelKind::Observed)
            .map(|record| record.probability)
            .sum()
    }

    pub fn record(&self, id: u64) -> Option<&ChannelRecord> {
        self.records.iter().find(|record| record.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orthogonal_dilation_separates_observed_and_potentiality() {
        let dilation = ChannelDilation::new(vec![
            ChannelRecord {
                id: 0,
                probability: 0.5,
                kind: ChannelKind::Observed,
            },
            ChannelRecord {
                id: 1,
                probability: 0.5,
                kind: ChannelKind::Potentiality,
            },
        ])
        .unwrap();
        assert_eq!(dilation.observed_count(), 1);
        assert_eq!(dilation.potentiality_count(), 1);
        assert!((dilation.observed_probability() - 0.5).abs() < 1.0e-12);
        assert_eq!(dilation.record(1).unwrap().kind, ChannelKind::Potentiality);
    }

    #[test]
    fn probabilities_and_ids_are_validated() {
        assert!(ChannelDilation::new(vec![ChannelRecord {
            id: 0,
            probability: 0.7,
            kind: ChannelKind::Observed,
        }])
        .is_err());
        assert!(ChannelDilation::new(vec![
            ChannelRecord {
                id: 0,
                probability: 0.5,
                kind: ChannelKind::Observed,
            },
            ChannelRecord {
                id: 1,
                probability: 0.5,
                kind: ChannelKind::Inferred,
            },
            ChannelRecord {
                id: 1,
                probability: 0.0,
                kind: ChannelKind::Inert,
            },
        ])
        .is_err());
    }
}

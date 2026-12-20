//! The stage ledger: every ingest stage records what it cost.
//!
//! An operator asked "why six minutes" should not have to watch a terminal.
//! Each stage appends one JSON line to the file named by `RHEO_STAGE_LOG`:
//! stage, wall seconds, the work's size, and the stage's own stats. The same
//! rule as a gate: the instrument that produces a number writes it down.
//!
//! The log is opt-in and environment-driven, so no signature grows and a run
//! that does not want it pays nothing.

use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// Environment variable naming the ledger file. Absent: no record.
pub const STAGE_LOG: &str = "RHEO_STAGE_LOG";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StageRecord {
    pub stage: String,
    pub seconds: f64,
    /// Inputs the stage consumed: frames, images, voxel resolution, iterations.
    pub detail: serde_json::Value,
}

/// Append one record. A ledger failure must never fail the stage it measures:
/// the work matters more than the note about the work.
pub fn record(stage: &str, seconds: f64, detail: serde_json::Value) {
    let Ok(path) = rheo_env::var(STAGE_LOG) else {
        return;
    };
    if path.is_empty() {
        return;
    }
    let record = StageRecord {
        stage: stage.to_string(),
        seconds,
        detail,
    };
    let Ok(mut line) = serde_json::to_string(&record) else {
        return;
    };
    line.push('\n');
    if let Some(parent) = Path::new(&path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = file.write_all(line.as_bytes());
    }
}

/// Read a ledger and total each stage. Returned as `(stage, count, seconds)`.
pub fn totals(path: &Path) -> Result<Vec<(String, usize, f64)>, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut order: Vec<String> = Vec::new();
    let mut counts: std::collections::HashMap<String, (usize, f64)> =
        std::collections::HashMap::new();
    for line in text.lines() {
        let Ok(record) = serde_json::from_str::<StageRecord>(line) else {
            continue;
        };
        let entry = counts.entry(record.stage.clone()).or_insert((0, 0.0));
        if entry.0 == 0 {
            order.push(record.stage.clone());
        }
        entry.0 += 1;
        entry.1 += record.seconds;
    }
    Ok(order
        .into_iter()
        .map(|stage| {
            let (count, seconds) = counts[&stage];
            (stage, count, seconds)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ledger_totals_by_stage_in_first_seen_order() {
        let path = std::env::temp_dir().join("rheo_stage_ledger_test.jsonl");
        std::fs::write(
            &path,
            concat!(
                "{\"stage\":\"sfm\",\"seconds\":1.5,\"detail\":{}}\n",
                "{\"stage\":\"dense\",\"seconds\":4.0,\"detail\":{}}\n",
                "{\"stage\":\"sfm\",\"seconds\":0.5,\"detail\":{}}\n"
            ),
        )
        .unwrap();
        let totals = totals(&path).unwrap();
        assert_eq!(totals[0].0, "sfm");
        assert_eq!(totals[0].1, 2);
        assert!((totals[0].2 - 2.0).abs() < 1.0e-9);
        assert_eq!(totals[1].0, "dense");
        let _ = std::fs::remove_file(&path);
    }
}

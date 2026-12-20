//! One environment transport for compatibility switches and diagnostics.
//!
//! Every production read of the process environment passes through this crate.
//! A direct `std::env::var` / `var_os` read elsewhere is a second transport and
//! fails `scripts/ontology_sweep_gate.py`.

use std::ffi::OsString;

/// The single operating-system environment read.
pub fn var_os(name: &str) -> Option<OsString> {
    std::env::var_os(name)
}

/// Typed UTF-8 view with the standard library's error semantics.
pub fn var(name: &str) -> Result<String, std::env::VarError> {
    match var_os(name) {
        Some(value) => value
            .into_string()
            .map_err(std::env::VarError::NotUnicode),
        None => Err(std::env::VarError::NotPresent),
    }
}

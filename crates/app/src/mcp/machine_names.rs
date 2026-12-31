//! Built-in machine library names and missing-folder refusal wording for MCP
//! `load_machine` (#2380, #6132).
//!
//! Provenance: our own MCP helper over `posting::machine_scan`.

use crate::posting::{FolderScan, MACHINES};

/// The library names that have a file in the machine folder now (#2380),
/// the same scan the Machine page lists.
pub(super) fn names() -> Vec<&'static str> {
    names_from(&crate::posting::machine_scan())
}

fn names_from(scan: &FolderScan) -> Vec<&'static str> {
    MACHINES
        .iter()
        .map(|(n, _)| *n)
        .filter(|n| scan.present.contains(n))
        .collect()
}

/// Refusal when `builtin` is not in the shipped machine registry: surfaces
/// the folder scan cause when the machines folder is missing or empty (#6132).
pub(super) fn unknown_refusal(builtin: &str) -> String {
    let scan = crate::posting::machine_scan();
    if let Some(problem) = scan.problem {
        return format!("no built-in machine named '{builtin}' - machines folder unavailable: {problem}");
    }
    let available = names_from(&scan);
    if available.is_empty() {
        return format!("no built-in machine named '{builtin}' - no shipped machine files were found in the machines folder");
    }
    format!("no built-in machine named '{builtin}' - names: {}", available.join(", "))
}

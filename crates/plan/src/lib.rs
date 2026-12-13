//! Offline options for fixed-axis operations. Provenance: fork process-plan graph, proof step zero.
//! Reachability is conditional on the supplied facts. No list is machine clearance.
pub mod axial;
pub mod floor;
mod compare;
pub mod coverage;
mod fit;
pub mod holding;
pub mod load;
pub use compare::Observation;
use holding::{Evidence, Grip, Holder, Vise};
pub mod recess;
pub mod recognition;
pub use fit::HoleRules;
mod graph;
mod list;
pub mod moves;
pub mod remaining;
pub mod stock_compare;
pub mod next;
pub mod operations;
pub mod profiles;
mod table;
#[cfg(test)]
mod tests;
pub mod verify;
pub use graph::{Graph, Pick, State};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Job {
    pub source: String,
    pub sides: Vec<Side>,
    pub features: Vec<Feature>,
    pub tools: Vec<Assembly>,
    #[serde(default)]
    pub quotes: Vec<Quote>,
    #[serde(default)]
    pub trace: Vec<Pick>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Side {
    pub label: String,
    pub axis: [f64; 3],
    #[serde(default)]
    pub uses: u64,
    pub grip: Option<Evidence<Grip>>,
    #[serde(default)]
    pub jaws: Vec<usize>,
    #[serde(default)]
    pub loses_grip_after: Vec<usize>,
    #[serde(default)]
    pub needs: Vec<usize>,
    pub setup_minutes: Option<f64>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Feature {
    pub requires: Option<String>,
    pub leaves: Option<String>,
    pub pass: Option<String>,
    /// Distinct donor programs by tool for this piece. Omit for kind-only ranks.
    pub programs_by_tool: Option<Vec<u64>>,
    pub label: String,
    pub kind: String,
    pub axis: [f64; 3],
    #[serde(default)]
    pub needs: Vec<usize>,
    pub center_mm: Option<[f64; 3]>,
    pub nominal_mm: Option<f64>,
    pub limits_mm: Option<[f64; 2]>,
    pub general_mm: Option<f64>,
    pub pilot_mm: Option<[f64; 2]>,
    pub slot_height_mm: Option<f64>,
    pub neck_space_mm: Option<f64>,
    #[serde(default)]
    pub other_axes: Vec<[f64; 3]>,
    #[serde(default)]
    pub uses: u64,
    pub depth_mm: Option<f64>,
    #[serde(default)]
    pub no_inside_corner: bool,
    #[serde(default)]
    pub blind: bool,
    pub corner_mm: Option<f64>,
    pub max_diameter_mm: Option<f64>,
    pub through_clearance_mm: Option<f64>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Assembly {
    pub label: String,
    pub family: String,
    pub holder: Option<Evidence<Holder>>,
    pub diameter_mm: f64,
    pub flute_mm: Option<f64>,
    pub stickout_mm: Option<f64>,
    pub thickness_mm: Option<f64>,
    pub neck_diameter_mm: Option<f64>,
    pub neck_mm: Option<f64>,
    pub shoulder_mm: Option<f64>,
    pub unit_mm: Option<f64>,
    pub source: Option<String>,
    #[serde(default)]
    pub uses: BTreeMap<String, u64>,
    pub available: Option<bool>,
    pub buyable: Option<bool>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quote {
    pub side: usize,
    pub feature: usize,
    pub tool: usize,
    pub minutes: Option<f64>,
    pub load_pct: Option<f64>,
    pub clearance_mm: Option<f64>,
    pub source: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub order_checks: Vec<moves::OrderCheck>,
    pub vise: Vise,
    pub rules: BTreeMap<String, Rule>,
    pub roles: BTreeMap<String, Vec<String>>,
    pub shared: Option<HoleRules>,
    pub holes: Vec<String>,
    pub corner_roles: Vec<String>,
    pub pilots: Vec<String>,
    pub pilot_kinds: Vec<String>,
    pub max_setups: usize,
    pub max_states: usize,
    pub max_ms: u64,
    pub change_minutes: Option<f64>,
    pub cost_source: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub name: String,
    pub blocks: String,
    pub why: String,
    pub limit: Option<Limit>,
    pub source: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Limit {
    pub comparison: Comparison,
    pub margin_mm: f64,
}
#[derive(Deserialize, Serialize)]
pub enum Comparison {
    #[serde(rename = "<")]
    Below,
    #[serde(rename = "<=")]
    Touch,
    #[serde(rename = ">")]
    Above,
}

pub mod sink;

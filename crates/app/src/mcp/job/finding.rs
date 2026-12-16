//! One verifier warning as MCP data (#3324, #6030).
//! Provenance: our own names for the verify findings, read as JSON.

use crate::verify::Warning;
use serde_json::{json, Value};

/// One verifier warning as data. Exhaustive on purpose: a new warning
/// kind fails to compile here until it says what it is called.
pub(in crate::mcp) fn finding(op: &str, w: &Warning) -> Value {
    let (kind, at) = match w {
        Warning::Crossing { moves } => ("crossing", moves[0]),
        Warning::Gouge { at } | Warning::StockChamferGouge { at } | Warning::StockDeburrGouge { at } => ("gouge", *at),
        Warning::ShankHit { at, .. } => ("shank_hit", *at),
        Warning::ShankEnclosure { at, .. } => ("shank_enclosure", *at),
        Warning::HolderHit { at, .. } => ("holder_hit", *at),
        Warning::SweepHit { at, .. } => ("sweep_hit", *at),
        Warning::RapidInStock { at } => ("rapid_in_stock", *at),
        Warning::RapidNotJudged { at } => ("rapid_not_judged", *at),
        Warning::CenterCutPlunge { at } => ("center_cut_plunge", *at),
        Warning::RapidInPart { at } => ("rapid_in_part", *at),
        Warning::FirstTraverseLow { at, .. } => ("first_traverse_low", *at),
        Warning::FirstTraverseUnderTable { at, .. } => ("first_traverse_under_table", *at),
        Warning::FixtureHit { at, .. } => ("fixture_hit", *at),
        Warning::AvoidHit { at, .. } => ("avoid_hit", *at),
        Warning::NonFinite { at } => ("non_finite", *at),
        Warning::Envelope { at, .. } => ("envelope", *at),
        Warning::RestUnjudged { at, .. } => ("rest_unjudged", *at),
        Warning::EnvelopeUnjudged { at, .. } => ("envelope_unjudged", *at),
        Warning::RestUnformed { at, .. } => ("rest_unformed", *at),
        Warning::Scallop { at, .. } => ("scallop", *at),
        Warning::ProbeSearch { at, .. } => ("probe_search", *at),
        Warning::SinkerFinishOrder { at, .. } => ("sinker_finish_order", *at),
        Warning::DrillUndersize { at, .. } => ("drill_undersize", *at),
        Warning::UndercutLift { at } => ("undercut_lift", *at),
        Warning::StrategyFallback { at, .. } => ("strategy_fallback", *at),
        Warning::FluteShort { at, .. } => ("flute_short", *at),
        Warning::PlungeTooDeep { at, .. } => ("plunge_too_deep", *at),
        Warning::EntryNotRecommended { at, .. } => ("entry_not_recommended", *at),
        Warning::EntryStandIn { at, .. } => ("entry_stand_in", *at),
        Warning::PlungeIntoStock { at } => ("plunge_into_stock", *at),
        Warning::StandInDive { at, .. } => ("stand_in_dive", *at),
        Warning::EngagementExceeded { at, .. } => ("engagement_exceeded", *at),
        Warning::RestMaterialLeft { at, .. } => ("rest_material_left", *at),
    };
    json!({
        "op": op,
        "move": at,
        "kind": kind,
        "message": w.to_string(),
        "blocks_post": w.blocks_post(),
    })
}


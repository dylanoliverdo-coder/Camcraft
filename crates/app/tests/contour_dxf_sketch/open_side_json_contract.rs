//! Runtime JSON compatibility for open-chain side spellings (#4717).
//! Gate map: covers app::operation (types), app::project (params, json).
//! Provenance: the existing parameter DTO and synthetic chain identity.

use camcraft_app::operation::{self, OpType};
use camcraft_app::project;
use serde_json::json;

fn decode_side(side: &str) {
    let params = operation::seed_params(OpType::Contour.ordinal());
    let mut stored = project::params_to_json(&params);
    stored["contour"]["chain_overrides"] = json!([{
        "entity": "profile",
        "chain": "00000000000000000000000000000001",
        "side": side,
        "reverse": false,
    }]);
    let decoded = project::params_from_json(&stored)
        .unwrap_or_else(|error| panic!("per-chain side '{side}' must decode through the project DTO: {error}"));
    let round_trip = project::params_to_json(&decoded);
    assert_eq!(round_trip["contour"]["chain_overrides"][0]["entity"], json!("profile"));
    assert_eq!(round_trip["contour"]["chain_overrides"][0]["chain"],
        json!("00000000000000000000000000000001"));
    assert_eq!(round_trip["contour"]["chain_overrides"][0]["side"], json!(side));
}

#[test]
fn contour_left_side_decodes_after_legacy_material_side_controls() {
    decode_side("inside");
    decode_side("outside");
    decode_side("left");
}

#[test]
fn contour_right_side_decodes_after_legacy_material_side_controls() {
    decode_side("inside");
    decode_side("outside");
    decode_side("right");
}

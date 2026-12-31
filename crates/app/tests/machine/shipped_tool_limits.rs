//! #5749: which shipped machine files state `tooling.max_tool_number`.
//! Gate map: covers camcraft_app::posting (shipped machine library).
//! Provenance: the limits are those that the controls' makers publish -
//! Tormach's "PathPilot Post Processor Guidelines" (mills 1000, lathes 99)
//! and the iTNC 530 tool table (254); see docs/decisions/5749-shipped-tool-limits.md.

use serde_json::Value;

/// The limit that a shipped machine states, by its post. A limit with no
/// public source stays out of this table, and the file leaves it unstated.
fn expected(name: &str, post: Option<&str>) -> Option<u64> {
    if name.starts_with("Fehlmann Picomax 55") {
        return Some(254);
    }
    match post {
        Some("Tormach PathPilot") => Some(1000),
        Some("Tormach PathPilot Lathe") => Some(99),
        _ => None,
    }
}

#[test]
fn shipped_machines_state_a_tool_number_limit_only_where_a_public_source_gives_one() {
    let mut stated = 0;
    for (name, text) in camcraft_app::posting::shipped_machines().expect("the shipped machines read") {
        let file: Value = serde_json::from_str(text).unwrap_or_else(|e| panic!("{name} is not JSON: {e}"));
        let post = file["controller"]["post"].as_str();
        let got = file["tooling"]["max_tool_number"].as_u64();
        assert_eq!(got, expected(name, post), "{name} (post {post:?}) states the wrong tool number limit");
        stated += usize::from(got.is_some());
    }
    // Picomax 55, the PathPilot mills (#5666 added the right-side microARC 4)
    // and the PathPilot lathes.
    assert_eq!(stated, 18, "the library states 18 limits: Picomax, 14 mills, 3 lathes");
}

#[test]
fn a_stated_limit_is_a_whole_number_the_post_engine_reads() {
    for (name, text) in camcraft_app::posting::shipped_machines().expect("the shipped machines read") {
        let file: Value = serde_json::from_str(text).expect("JSON");
        if let Some(limit) = file["tooling"].get("max_tool_number") {
            assert!(limit.as_u64().is_some_and(|n| n >= 1), "{name}: max_tool_number {limit} is not a whole number of 1 or more");
        }
    }
}

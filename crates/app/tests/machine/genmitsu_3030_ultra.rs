//! The SainSmart Genmitsu 3030-PROVer Ultra: a 300 x 300 x 78 mm desktop
//! router with a 710 W, 6,000 to 30,000 rpm spindle on Grbl 1.1h, at
//! 2,000 mm/min on each axis. The file states only these figures, names
//! the Grbl 1.1 post, and a two-tool program posts through it: mm, an M0
//! stop for each tool change, the Z lift in the work offset (no
//! `safe_retract`), and a spindle speed outside the stated range refused.
//! Provenance: our own tests over our own machine file and post. The
//! figures are from SainSmart's public product page and user manual for
//! the 3030-PROVer Ultra (read 2026-11-28). See
//! docs/decisions/4750-genmitsu-3030-prover-ultra.md.

use camcraft_app::machine::{Machine, parse_mch};
use camcraft_app::post::{engine, machine};
use serde_json::Value;
use std::path::Path;

const NAME: &str = "SainSmart Genmitsu 3030-PROVer Ultra";

/// Two tools, a cut and a plunge, both inside the 2,000 mm/min ceiling
/// (the stream's feed is in thousandths of a mm/min).
const STREAM: &str = "PARAM ClearancePlane 15\nPARAM StockZTop 0\nPARAM SpindleSpeed 18000\nTOOL 3 EM6\nSECTION\nRapid X 0 Y 0 Z 5000\nFeed X 10000 Y 0 Z -1000 F 1500000\nENDSECTION\n\
                      PARAM ClearancePlane 15\nPARAM SpindleSpeed 12000\nTOOL 4 DRILL5\nSECTION\nRapid X 20000 Y 5000 Z 2000\nFeed X 20000 Y 5000 Z -3000 F 300000\nRapid X 20000 Y 5000 Z 2000\nENDSECTION\n";

fn shipped() -> Machine {
    let text = camcraft_app::posting::builtin_machine_text(NAME)
        .unwrap_or_else(|why| panic!("{NAME} is not a shipped machine: {why}"));
    parse_mch(text).unwrap_or_else(|e| panic!("{NAME}: {e}"))
}

fn post(m: &Value, stream: &str) -> engine::PostOutput {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts/grbl.cps");
    let script =
        std::fs::read_to_string(&script).unwrap_or_else(|e| panic!("{}: {e}", script.display()));
    engine::run(&script, m, stream).unwrap_or_else(|e| panic!("posts: {e}"))
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn the_3030_ultra_states_only_its_published_figures() {
    let m = shipped();
    assert_eq!(m.model, NAME);
    assert_eq!(m.units, None, "mm (the parser records only inch)");
    assert_eq!(m.axes.len(), 3, "X, Y, Z");
    for (a, want) in m.axes.iter().zip([300.0, 300.0, 78.0]) {
        let (lo, hi) = a.travel.unwrap_or_else(|| panic!("{} travel", a.name));
        assert!(
            close(hi, want) && close(lo, -want),
            "{}: {lo}..{hi}",
            a.name
        );
        assert_eq!(
            (a.feed, a.rapid),
            (Some(2000.0), Some(2000.0)),
            "{}: 2,000 mm/min",
            a.name
        );
    }
    assert_eq!(
        (m.spindle_min, m.spindle_max, m.spindle_power),
        (Some(6000.0), Some(30000.0), Some(0.71))
    );
    assert_eq!(
        m.safe_retract_z, None,
        "no maker figure states where machine Z0 sits"
    );
    assert!(m.coolants.is_empty(), "no coolant is stated");
}

#[test]
fn the_3030_ultra_tool_change_is_a_stop_after_a_lift_in_the_work_offset() {
    let out = post(&machine::mirror(&shipped()), STREAM);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let nc = out.program;
    let lines: Vec<&str> = nc.lines().collect();
    assert_eq!(
        lines.first().copied(),
        Some(format!("({NAME})").as_str()),
        "{nc}"
    );
    assert!(nc.lines().any(|l| l.starts_with("G21 ")), "mm\n{nc}");
    let stop = lines
        .iter()
        .position(|l| *l == "M0")
        .unwrap_or_else(|| panic!("no M0 stop\n{nc}"));
    assert!(lines[..stop].contains(&"G0 Z15"), "Z goes up first\n{nc}");
    assert_eq!(
        nc.matches("\nM0\n").count(),
        1,
        "one change between two tools\n{nc}"
    );
    for w in nc.split_whitespace() {
        assert!(
            !["M6", "G53", "G28", "G30"].contains(&w),
            "{w} is not written\n{nc}"
        );
    }
}

/// The machine check refuses a feed above the ceiling of the axes that a
/// move drives (`posting_default_machine`). Each axis states 2,000 mm/min,
/// so a move on one axis or on all three tops out there.
#[test]
fn the_3030_ultra_feed_ceiling_is_2000_mm_per_min_on_each_move() {
    let m = shipped();
    for d in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0], [3.0, 4.0, -1.0]] {
        assert_eq!(m.feed_ceiling(d), Some(2000.0), "{d:?}");
    }
}

#[test]
fn the_3030_ultra_refuses_a_spindle_speed_past_30000_rpm() {
    let m = machine::mirror(&shipped());
    let stream = STREAM.replacen("PARAM SpindleSpeed 18000", "PARAM SpindleSpeed 32000", 1);
    let out = post(&m, &stream);
    assert!(
        out.warnings
            .iter()
            .any(|w| w.contains("spindle rpm over machine maximum")),
        "{:?}",
        out.warnings
    );
}

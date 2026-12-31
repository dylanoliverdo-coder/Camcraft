//! Issue #1051: the planning budget's verdict does not turn on
//! nanometres. The rotary suite's r7 bar and its window, developed and
//! planned with every ring's opening eroded a few nanometres deeper than
//! it dilates back (`rings::OPEN_INSET`, #982's perturbation): every twin
//! decides each level as the unperturbed fixture does - HSM-planned, never
//! refused past the budget - and each margin attempt stays a stated
//! margin under both budget laws.
//! Gate map: covers motion::machining2d::adaptive (budget, grow) through
//! motion::multiaxis (rotary_offset). Heavy lane: release --ignored.
//! Provenance: our own regressions on `tests/rotary_adaptive_fixture`;
//! no vendor material consulted.

#[allow(dead_code)]
#[path = "../../../tests/rotary_adaptive_fixture/mod.rs"]
mod rotary;

use super::super::rings::OPEN_INSET;
use super::{GEOM_MAX, PEAK, PEAK_LEN, WORK_MAX};
use crate::machining2d::PocketStrategy;
use crate::machining3d::Pocket3DParams;
use crate::multiaxis::rotary_offset_developed;
use rotary::{LevelRead, R, bar, params, planner_overloads, read_levels_on, stock};

/// Every margin attempt of every twin stays this far under the length
/// budget (measured: at most 24.7 k of 30 k tool radii, 1.21x) ...
const LEN_MARGIN: f64 = 1.15;

/// ... and this far under the geometry budget (at most 400 k of 600 k
/// vertices, 1.50x).
const GEOM_MARGIN: f64 = 1.4;

/// One twin's reading: its levels, its notes, and the most any margin
/// attempt in it spent (vertices, tool radii of revolution).
struct Twin {
    nm: f64,
    reads: Vec<LevelRead>,
    notes: Vec<String>,
    verts: u64,
    len_r: f64,
}

/// The fixture developed with the openings `nm` deeper, on this thread
/// (the hook and the peaks are thread-local).
fn twin(nm: f64, p: &Pocket3DParams) -> Twin {
    OPEN_INSET.with(|c| c.set(nm * 1e-6));
    PEAK.with(|c| c.set(0));
    PEAK_LEN.with(|c| c.set(0.0));
    let (f, st) = (bar(), stock(7.0, -16.0, 16.0));
    let dev = match rotary_offset_developed(&f, Some(&st), p) {
        Ok(t) => t,
        Err(e) => panic!("the developed ladder, openings {nm} nm deeper: {e}"),
    };
    OPEN_INSET.with(|c| c.set(0.0));
    // #4620: the wrap's 0.5 radial leave shifts the lattice to 7.5 - k *
    // stepdown; the measuring stock stays the r7 skin.
    let reads = read_levels_on(&dev, 7.0, 7.5, 0.0, p.stepdown);
    Twin { nm, reads, notes: dev.notes, verts: PEAK.with(|c| c.get()), len_r: PEAK_LEN.with(|c| c.get()) / R }
}

/// The verdict every twin shares: no level refused past the planning
/// budget, every level under the skin HSM-planned (its proved arcs
/// posted, no note naming it ring-cut), no planner overload, the load
/// held; and the budget margins stated above.
fn assert_same_verdict(what: &str, t: &Twin, levels: &[f64]) {
    let nm = t.nm;
    println!("{what}, openings {nm} nm deeper: peak attempt {} vertices, {:.0} r", t.verts, t.len_r);
    for r in &t.reads {
        println!(
            "  radius {:.3}: {} planar moves ({} arcs), load {:.1}% D, breaks>5 {}, rings {}",
            r.rho, r.moves, r.arcs, r.load * 100.0, r.breaks, r.ringed(7.0)
        );
    }
    assert!(!t.notes.iter().any(|n| n.contains("planning budget")), "{what} at {nm} nm: refused past the budget: {:?}", t.notes);
    assert!(planner_overloads(&t.notes).is_empty(), "{what} at {nm} nm: {:?}", t.notes);
    for &rho in levels {
        let Some(r) = t.reads.iter().find(|r| (r.rho - rho).abs() < 1e-6) else { panic!("{what} at {nm} nm: radius {rho} is not cut: {:?}", t.notes) };
        assert!(r.arcs > 0 && !r.ringed(7.0) && !r.named, "{what} at {nm} nm: radius {rho} is HSM-planned: {:?}", t.notes);
        assert!(r.load <= crate::load::DEFAULT_OPTIMAL_LOAD * 1.35, "{what} at {nm} nm: radius {rho}: load {:.1}% D", r.load * 100.0);
        assert_eq!(r.breaks, 0, "{what} at {nm} nm: radius {rho}: in-cut breaks past 5 deg");
    }
    assert!(t.verts > 0 && t.verts as f64 * GEOM_MARGIN <= GEOM_MAX as f64, "{what} at {nm} nm: {} vertices in one attempt", t.verts);
    assert!(t.len_r * LEN_MARGIN <= WORK_MAX, "{what} at {nm} nm: {:.0} r in one attempt", t.len_r);
}

fn check_r7_bar_twin(nm: f64) {
    let t = twin(nm, &params(PocketStrategy::Adaptive));
    // Issue #1050: level 5.0 posts no in-cut break past 5 degrees from
    // either margin (planned inside the first it posted up to 5, the
    // closing laps' fillet kinks, before `adaptive::conform`).
    // #4620: the 0.5 radial leave keeps the r5 neck's skin, so the 5.0
    // level is gone; 5.5 is the deepest level.
    assert_same_verdict("the r7 bar", &t, &[6.5, 6.0, 5.5]);
}

fn check_window_twin(nm: f64) {
    let p = Pocket3DParams { top_z: 16.0, bottom_z: 4.0, stepdown: 1.0, ..params(PocketStrategy::Adaptive) };
    assert_same_verdict("the window", &twin(nm, &p), &[6.5, 5.5]);
}

/// The r7 bar (`rotary_adaptive`'s whole bar): levels 6.5, 6.0, 5.5 are
/// HSM-planned in every twin (split per #3430 from the 5-thread pool).
#[test]
#[ignore = "heavy lane: release --ignored (the developed r7 bar, 0 nm twin)"]
fn the_r7_bar_decides_the_same_at_0_nm() { check_r7_bar_twin(0.0); }

#[test]
#[ignore = "heavy lane: release --ignored (the developed r7 bar, 8 nm twin)"]
fn the_r7_bar_decides_the_same_at_8_nm() { check_r7_bar_twin(8.0); }

#[test]
#[ignore = "heavy lane: release --ignored (the developed r7 bar, 16 nm twin)"]
fn the_r7_bar_decides_the_same_at_16_nm() { check_r7_bar_twin(16.0); }

#[test]
#[ignore = "heavy lane: release --ignored (the developed r7 bar, 62 nm twin)"]
fn the_r7_bar_decides_the_same_at_62_nm() { check_r7_bar_twin(62.0); }

#[test]
#[ignore = "heavy lane: release --ignored (the developed r7 bar, 250 nm twin)"]
fn the_r7_bar_decides_the_same_at_250_nm() { check_r7_bar_twin(250.0); }

/// The window (`rotary_adaptive`'s 12 long window, 1 mm stepdown): levels
/// 6.5 and 5.5 are HSM-planned in every twin, no break past 5 degrees
/// (split per #3430 from the 5-thread pool).
#[test]
#[ignore = "heavy lane: release --ignored (the developed window, 0 nm twin)"]
fn the_window_decides_the_same_at_0_nm() { check_window_twin(0.0); }

#[test]
#[ignore = "heavy lane: release --ignored (the developed window, 8 nm twin)"]
fn the_window_decides_the_same_at_8_nm() { check_window_twin(8.0); }

#[test]
#[ignore = "heavy lane: release --ignored (the developed window, 16 nm twin)"]
fn the_window_decides_the_same_at_16_nm() { check_window_twin(16.0); }

#[test]
#[ignore = "heavy lane: release --ignored (the developed window, 62 nm twin)"]
fn the_window_decides_the_same_at_62_nm() { check_window_twin(62.0); }

#[test]
#[ignore = "heavy lane: release --ignored (the developed window, 250 nm twin)"]
fn the_window_decides_the_same_at_250_nm() { check_window_twin(250.0); }

//! Issue #7113: a 2D Adaptive pocket that falls back to Offset rings
//! does not post the op's chip-thinned feed on the rings. The feed of an
//! Adaptive op holds chip thinning for its optimal load (radial chip
//! thinning, machining handbooks); the rings cut up to the full tool
//! width in a narrow channel, so they run at the feed without it.
//!
//! Gate map: covers camcraft_motion::machining2d (pocket_emit,
//! pocket_avoid, ring_feed, pocket_hsm).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{PocketParams, PocketStrategy, pocket, rings_fallbacks};
use camcraft_tools::cutting::thinning_factor;

/// The op feed `apply_cutting_data` gives at load 0.15 (issue steps).
const THINNED: f64 = 1713.0;
const LOAD: f64 = 0.15;

fn arc_pts(cx: f64, cy: f64, r: f64, a0: f64, n: usize) -> Vec<Point2> {
    (0..=n)
        .map(|k| {
            let a = a0 + k as f64 * std::f64::consts::FRAC_PI_2 / n as f64;
            Point2::new(cx + r * a.cos(), cy + r * a.sin())
        })
        .collect()
}

/// The issue's pocket: 22.86 x 20.32 mm, corner R 3.81, a round island
/// dia 6.35 at its centre - a 6.985 mm (0.275 in) channel in Y for a
/// 6.35 mm tool.
fn island_pocket() -> Region {
    let (hx, hy, r) = (11.43, 10.16, 3.81);
    let mut outer = arc_pts(hx - r, hy - r, r, 0.0, 16);
    outer.extend(arc_pts(-hx + r, hy - r, r, std::f64::consts::FRAC_PI_2, 16));
    outer.extend(arc_pts(-hx + r, -hy + r, r, std::f64::consts::PI, 16));
    outer.extend(arc_pts(hx - r, -hy + r, r, 1.5 * std::f64::consts::PI, 16));
    let island: Vec<Point2> = (0..128)
        .map(|k| {
            let a = k as f64 * std::f64::consts::TAU / 128.0;
            Point2::new(3.175 * a.cos(), 3.175 * a.sin())
        })
        .collect();
    let (Ok(o), Ok(i)) = (Loop::new(outer), Loop::new(island)) else { panic!("fixture loops") };
    let Ok(reg) = Region::new(vec![o, i]) else { panic!("fixture region") };
    reg
}

fn params(strategy: PocketStrategy) -> PocketParams {
    PocketParams {
        blend_radius: None,
        tool_diameter: 6.35,
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        retract_z: Some(2.0),
        top_z: 0.0,
        bottom_z: -3.81,
        stepdown: 3.81,
        feed: THINNED,
        plunge_feed: 300.0,
        climb: true,
        strategy,
        entry: Entry3D::Helix,
        helix_radius: 1.0,
        optimal_load: LOAD,
        blend_turns: false,
        links: camcraft_motion::links::Links::PLANAR,
    }
}

fn feeds(path: &Toolpath) -> Vec<f64> {
    path.moves.iter().filter(|m| m.kind == MoveKind::Feed).filter_map(|m| m.feed).collect()
}

#[test]
fn adaptive_fallback_rings_cut_at_the_unthinned_feed() {
    let Ok(path) = pocket(&island_pocket(), &params(PocketStrategy::Adaptive)) else { panic!("the pocket plans") };
    assert_eq!(rings_fallbacks(&path.notes), 1, "the HSM plan falls back to the rings here: {:?}", path.notes);
    let full = THINNED * thinning_factor(LOAD);
    assert!((full - 1223.0).abs() < 1.0, "the table's full-width feed, {full}");
    let fs = feeds(&path);
    assert!(!fs.is_empty(), "the rings cut");
    let top = fs.iter().copied().fold(0.0_f64, f64::max);
    assert!((top - full).abs() < 1e-6, "the rings post the unthinned feed {full:.1}, not {top:.1}");
    let said = path.notes.iter().any(|n| n.contains("chip thinning") && n.contains(&format!("{full:.0} mm/min")));
    assert!(said, "the note names the ring feed: {:?}", path.notes);
}

#[test]
fn offset_rings_op_keeps_its_own_feed() {
    // An Offset-rings op's feed holds no chip thinning: it is posted as set.
    let Ok(path) = pocket(&island_pocket(), &params(PocketStrategy::OffsetRings)) else { panic!("the pocket plans") };
    let top = feeds(&path).iter().copied().fold(0.0_f64, f64::max);
    assert!((top - THINNED).abs() < 1e-6, "the op feed {top}");
    assert!(!path.notes.iter().any(|n| n.contains("chip thinning")), "{:?}", path.notes);
}

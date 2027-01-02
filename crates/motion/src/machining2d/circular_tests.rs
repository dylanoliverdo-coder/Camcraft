//! Tests of the Circular kernel's private ring helpers (`circular.rs`),
//! moved out of that file by #3109 to keep it under the 400-line law.
//! Provenance: our own fixtures; no vendor material.

use super::*;
use super::circular_levels::{levels_from, ring_levels, under_top};
use crate::cl::MoveKind;
use crate::entry::Entry3D;
use crate::links::Links;
use super::super::arcs::Seg;
use super::super::levels::cut_levels;

#[path = "vault_blend_pin.rs"]
mod vault_blend_pin;

/// #2004: the rim ring and a flat disk start a stepdown under Top Z;
/// an inner vault ring keeps the previous ring's floor as its first
/// level (its new strip opens there), the same ladder as before.
#[test]
fn an_inner_vault_ring_keeps_its_opening_plane() {
    assert_eq!(levels_from(8.0, 0.0, 5.0).ok(), Some(vec![8.0, 3.0, 0.0]));
    assert_eq!(levels_from(8.0, 0.0, 50.0).ok(), Some(vec![8.0, 0.0]));
    assert_eq!(levels_from(2.0, 2.0, 5.0).ok(), Some(vec![2.0]));
    assert!(levels_from(8.0, 0.0, 0.0).is_err());
    assert_eq!(cut_levels(8.0, 0.0, 5.0).ok(), Some(vec![3.0, 0.0]));
    // The rim ring's floor at Top Z and an opening plane at Top Z go.
    assert_eq!(under_top(vec![13.0], 13.0), Vec::<f64>::new());
    assert_eq!(under_top(vec![13.0, 8.32], 13.0), vec![8.32]);
    assert_eq!(under_top(vec![8.0, 3.0], 13.0), vec![8.0, 3.0]);
}

/// #1558: the polygon's chord count comes from the tolerance, not a
/// fixed 512 - its sagitta stays within it, and it is the fewest
/// power of two that does (capped at the cutter-center disk's 512).
#[test]
fn ring_chords_are_sized_by_the_tolerance() {
    for rho in [0.05, 0.5, 1.0, 3.0, 25.0, 100.0] {
        let n = ring_chords(rho, ARC_FIT_TOL);
        let sag = |n: usize| rho * (1.0 - (PI / n as f64).cos());
        assert!(sag(n) <= ARC_FIT_TOL, "rho {rho}: {n} chords sag {}", sag(n));
        assert!(n == 8 || sag(n / 2) > ARC_FIT_TOL, "rho {rho}: {n} is not the fewest");
        assert!(n.is_power_of_two() && RING_MAX_CHORDS.is_multiple_of(n));
        let ring = ring_loop(Point2::new(0.0, 0.0), rho, true, 0, ARC_FIT_TOL);
        assert_eq!(ring.len(), n + 1, "closed");
    }
    assert_eq!(ring_chords(1.0, ARC_FIT_TOL), 32, "R1 (the issue's ring): 32, not 512");
    assert_eq!(ring_chords(f64::NAN, ARC_FIT_TOL), RING_MAX_CHORDS);
}

/// #3109: a phase turns the polygon's start to vertex `phase` and keeps
/// every vertex of the unturned polygon - the same ring, a new seam.
#[test]
fn a_phase_turns_the_ring_start_only() {
    let c = Point2::new(1.0, 2.0);
    let base = ring_loop(c, 3.0, false, 0, ARC_FIT_TOL);
    let n = base.len() - 1;
    let turned = ring_loop(c, 3.0, false, n / 4, ARC_FIT_TOL);
    assert_eq!(turned.len(), n + 1);
    assert_eq!(turned.first(), turned.last(), "closed");
    let same = |a: Point2, b: Point2| (a.x - b.x).hypot(a.y - b.y) < 1e-9;
    assert!(same(turned[0], base[n / 4]), "starts at vertex n/4");
    assert!(turned.iter().all(|&q| base.iter().any(|&p| same(p, q))), "the same vertices");
}

/// #1558 review: ring ramps are the circular kernel's opt-in; every
/// other ladder starts without it (and `push_zig_ring` re-proves
/// the ring itself, so a wrong opt-in still posts chords).
#[test]
fn ring_ramps_are_opt_in() {
    assert!(!Motion::new(5.0, None, 100.0, 50.0).ring_zig);
    assert!(Motion::new(5.0, None, 100.0, 50.0).with_ring_zig().ring_zig);
}

/// #1558 review: a ring narrower than MIN_ARC_CHORD walks its
/// polygon, never two half-turn arcs a post could round into full
/// circles; a wider one walks the arcs.
#[test]
fn a_sub_resolution_ring_walks_its_polygon() {
    let c = Point2::new(1.0, 2.0);
    for (rho, arcs) in [(0.004, false), (0.0005, false), (0.006, true), (1.0, true)] {
        let walk = ring_walk(c, &ring_loop(c, rho, true, 0, ARC_FIT_TOL), true);
        assert_eq!(walk.iter().all(|s| matches!(s, Seg::Arc { .. })), arcs, "rho {rho}");
    }
}

/// Tallest bite one Auto-vault level takes from the stock earlier rings
/// left, read 0.05 mm inside the tool radius. A horizontal pass at the
/// outer neighbor's floor still cuts the core that neighbor did not reach.
fn vault_auto_opening_bite(p: &CircularParams) -> f64 {
    let r = p.tool_diameter * 0.5;
    let rc = p.radius - (r + p.stock_to_leave);
    let last = (rc / p.stepover).floor() as usize;
    let n = 2001_usize;
    let mut height = vec![p.top_z; n];
    let mut deepest = 0.0_f64;
    let at = |i: usize| p.radius * i as f64 / (n - 1) as f64;
    for k in 0..=last {
        let rho = rc - p.stepover * k as f64;
        if rho <= 0.0 {
            continue;
        }
        let zs = ring_levels(p, k, rho).expect("levels");
        let inner = (rho - r + 0.05).max(0.0);
        let outer = (rho + r - 0.05).min(p.radius);
        for z in zs {
            for (i, h) in height.iter().enumerate() {
                let rad = at(i);
                if rad + 1e-9 < inner || rad > outer + 1e-9 {
                    continue;
                }
                deepest = deepest.max(*h - z);
            }
            for (i, h) in height.iter_mut().enumerate() {
                let rad = at(i);
                if rad + 1e-9 < inner || rad > outer + 1e-9 {
                    continue;
                }
                if *h > z {
                    *h = z;
                }
            }
        }
    }
    deepest
}

/// Engagement of a posted path, read 0.05 mm inside the tool radius the
/// way the issue's height grid does. A feed through air a ring already
/// cleared adds nothing: only stock that still stands counts.
fn posted_opening_bite(p: &CircularParams, moves: &[crate::cl::Move]) -> (f64, String) {
    let r = p.tool_diameter * 0.5;
    let n = 2001_usize;
    let mut height = vec![p.top_z; n];
    let mut deepest = 0.0_f64;
    let mut where_ = String::new();
    let at = |i: usize| p.radius * i as f64 / (n - 1) as f64;
    for m in moves {
        if m.kind == MoveKind::Rapid {
            continue;
        }
        for (x, y, z) in move_samples(m) {
            let rad = x.hypot(y);
            let cut = z.min(p.top_z);
            let inner = (rad - r + 0.05).max(0.0);
            let outer = (rad + r - 0.05).min(p.radius);
            for (i, h) in height.iter_mut().enumerate() {
                let s = at(i);
                if s + 1e-9 < inner || s > outer + 1e-9 {
                    continue;
                }
                let prior = *h;
                let bite = prior - cut;
                if bite > deepest {
                    deepest = bite;
                    where_ = format!("r {s:.3} tool {rad:.3} z {z:.3} prior {prior:.3}");
                }
                if prior > z {
                    *h = z;
                }
            }
        }
    }
    (deepest, where_)
}

/// Straight moves at their ends. An XY helix at sixteen stations, Z
/// riding with the sweep, so one turn is not one sample.
fn move_samples(m: &crate::cl::Move) -> Vec<(f64, f64, f64)> {
    let Some(arc) = m.arc.filter(|a| a.plane == crate::cl::ArcPlane::Xy) else {
        return vec![(m.from.x, m.from.y, m.from.z), (m.to.x, m.to.y, m.to.z)];
    };
    let (cx, cy) = (arc.center.x, arc.center.y);
    let radius = (m.from.x - cx).hypot(m.from.y - cy);
    let a0 = (m.from.y - cy).atan2(m.from.x - cx);
    let a1 = (m.to.y - cy).atan2(m.to.x - cx);
    let mut sweep = a1 - a0;
    if arc.ccw {
        if sweep <= 1e-12 {
            sweep += std::f64::consts::TAU;
        }
    } else if sweep >= -1e-12 {
        sweep -= std::f64::consts::TAU;
    }
    const N: usize = 16;
    (0..=N)
        .map(|i| {
            let t = i as f64 / N as f64;
            let a = a0 + sweep * t;
            (cx + radius * a.cos(), cy + radius * a.sin(), m.from.z + (m.to.z - m.from.z) * t)
        })
        .collect()
}

/// #9237: a vault with Pass start Auto must not cut deeper than one
/// stepdown. The inner ring still meets stock the outer ring left at
/// Top Z, so that first cut is stepped. Plunge, Ramp and Helix are
/// read on the posted path; a named refusal is allowed.
#[test]
fn vault_auto_feed_stays_within_one_stepdown() {
    let mut links = Links::PLANAR;
    links.approach.plunge_height = 5.0;
    let base = CircularParams {
        center: Point2::new(0.0, 0.0),
        radius: 20.0,
        bottom_z: 8.0,
        top_z: 20.0,
        tool_diameter: 10.0,
        stock_to_leave: 0.0,
        stepover: 4.0,
        stepdown: 2.0,
        clearance_z: 30.0,
        retract_z: None,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        vault: true,
        pass_start: PassStart::Auto,
        entry: Entry3D::Helix,
        helix_radius: 1.0,
        links,
    };
    for stepdown in [2.0_f64, 3.0, 4.0] {
        let p = CircularParams { stepdown, ..base };
        let bite = vault_auto_opening_bite(&p);
        assert!(bite <= stepdown + 1e-4, "stepdown {stepdown}: opening bite {bite:.3} mm");
    }
    for (entry, helix) in [(Entry3D::Helix, 1.0), (Entry3D::Helix, 4.0), (Entry3D::Plunge, 1.0), (Entry3D::Ramp, 1.0)] {
        let p = CircularParams { entry, helix_radius: helix, ..base };
        let path = match circular(&Region::empty(), &p) {
            Ok(path) => path,
            Err(e) => {
                assert!(!e.to_string().is_empty(), "{entry:?} helix {helix}: a refusal names itself");
                continue;
            }
        };
        let (bite, where_) = posted_opening_bite(&p, &path.moves);
        assert!(
            bite <= p.stepdown + 1e-4,
            "{entry:?} helix {helix}: posted bite {bite:.3} mm at {where_}, stepdown {}",
            p.stepdown
        );
    }
}

/// #9237: a helix wider than the stepover is fed straight down only for a
/// tool that cuts at its centre. A tool that does not is refused by name
/// and posts no path. The smallest stepover that still holds the helix is
/// its diameter: that entry keeps a descending arc, the wide-helix plunge
/// is not named, and the posted bite stays within one stepdown.
#[test]
fn a_wide_helix_refuses_a_tool_that_does_not_cut_at_its_centre() {
    let mut links = Links::PLANAR;
    links.approach.center_cutting = false;
    links.approach.plunge_height = 5.0;
    let wide = CircularParams {
        center: Point2::new(0.0, 0.0),
        radius: 20.0,
        bottom_z: 8.0,
        top_z: 20.0,
        tool_diameter: 10.0,
        stock_to_leave: 0.0,
        stepover: 3.9,
        stepdown: 2.0,
        clearance_z: 30.0,
        retract_z: None,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        vault: true,
        pass_start: PassStart::Auto,
        entry: Entry3D::Helix,
        helix_radius: 2.0,
        links,
    };
    let why = circular(&Region::empty(), &wide).expect_err("wide helix").to_string();
    assert!(why.contains("not centre-cutting"), "the refusal names the tool: {why}");
    assert!(why.contains("wider than the stepover"), "the refusal names the helix: {why}");

    let fit = CircularParams { stepover: 4.0, ..wide };
    let path = circular(&Region::empty(), &fit).expect("a helix as wide as the stepover still fits");
    assert!(
        path.moves.iter().any(|m| m.arc.is_some() && (m.to.z - m.from.z).abs() > 1e-6),
        "the fitting entry is a helix"
    );
    assert!(
        !path.notes.iter().any(|n| n.contains("wider than the stepover")),
        "a helix as wide as the stepover is not the wide plunge: {:?}",
        path.notes
    );
    let (bite, where_) = posted_opening_bite(&fit, &path.moves);
    assert!(
        bite <= fit.stepdown + 1e-4,
        "posted bite {bite:.3} mm at {where_}, stepdown {}",
        fit.stepdown
    );
}

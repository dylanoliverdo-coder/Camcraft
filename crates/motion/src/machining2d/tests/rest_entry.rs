//! Cleared-space rest entry (#2032). Each guard is removed alone; the
//! pin holds with every guard on and fails without that guard.

use crate::cl::{MoveKind, Toolpath};
use crate::entry::Entry3D;
use crate::geo2d::{Loop, Point2, Region};
use crate::machining2d::pocket::{PocketParams, PocketStrategy};

use super::super::corner_relief::CornerRelief;
use super::super::pocket::pocket;
use super::super::pocket_avoid_level::emit_rest_avoid_guarded;
use super::super::rest2d::{
    RestEntry, RestParams, RestPlan, RestSource, rest_plan, rest_pocket, rest_pocket_guarded,
};
use super::{Guards, seat_passes};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    Region::new(vec![
        Loop::new(vec![
            Point2::new(x0, y0),
            Point2::new(x1, y0),
            Point2::new(x1, y1),
            Point2::new(x0, y1),
        ])
        .unwrap(),
    ])
    .unwrap()
}

/// 60 x 40 pocket, 3 mm corners, centered on the origin (PR #1817).
fn fixture() -> Region {
    let (hx, hy, rad, segs) = (30.0, 20.0, 3.0, 8usize);
    let mut pts = Vec::new();
    for k in 0..4 {
        let (cx, cy, a0) = match k {
            0 => (hx - rad, hy - rad, 0.0),
            1 => (-hx + rad, hy - rad, std::f64::consts::FRAC_PI_2),
            2 => (-hx + rad, -hy + rad, std::f64::consts::PI),
            _ => (hx - rad, -hy + rad, 3.0 * std::f64::consts::FRAC_PI_2),
        };
        for i in 0..=segs {
            let a = a0 + std::f64::consts::FRAC_PI_2 * (i as f64 / segs as f64);
            pts.push(Point2::new(cx + rad * a.cos(), cy + rad * a.sin()));
        }
    }
    Region::new(vec![Loop::new(pts).unwrap()]).unwrap()
}

fn params() -> PocketParams {
    PocketParams {
        blend_radius: None,
        links: crate::links::Links::PLANAR,
        tool_diameter: 4.0,
        stepover: 1.5,
        stock_to_leave: 0.0,
        clearance_z: 30.0,
        retract_z: Some(22.0),
        top_z: 20.0,
        bottom_z: 16.0,
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 150.0,
        climb: true,
        strategy: PocketStrategy::Waterline,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
    }
}

fn prev(corner: f64) -> RestParams {
    RestParams {
        source: RestSource::EnteredTool,
        previous_tool_diameter: 12.0,
        previous_corner_radius: corner,
        previous_stock_to_leave: 0.0,
        allowance: 0.0,
    }
}

fn plunges(path: &Toolpath) -> Vec<Point2> {
    path.moves
        .iter()
        .filter(|m| m.kind == MoveKind::Plunge)
        .map(|m| Point2::new(m.to.x, m.to.y))
        .collect()
}

fn hits(material: &Region, p: Point2, r: f64) -> bool {
    material.offset(r).is_ok_and(|grown| grown.contains(p))
}

fn material(region: &Region, corner: f64) -> Region {
    rest_plan(region, 4.0, 0.0, &prev(corner))
        .unwrap()
        .entry
        .occupied[0]
        .clone()
}

#[test]
fn the_fixture_plunges_clear_and_the_lateral_feed_meets_the_rest() {
    let region = fixture();
    let path = rest_pocket(&region, &params(), &prev(0.0)).unwrap();
    let mat = material(&region, 0.0);
    let dives = plunges(&path);
    assert!(!dives.is_empty(), "the rest pass plunges");
    assert!(
        dives.iter().all(|q| !hits(&mat, *q, 2.0)),
        "a plunge disc meets rest material: {dives:?}"
    );
    let mut after = false;
    let mut cut = false;
    for m in &path.moves {
        if m.kind == MoveKind::Plunge {
            after = true;
        } else if after && m.kind == MoveKind::Feed && hits(&mat, Point2::new(m.to.x, m.to.y), 2.0)
        {
            cut = true;
        }
    }
    assert!(cut, "the lateral feed never meets the rest");
}

#[test]
fn without_the_footprint_guard_a_plunge_lands_on_rest() {
    let region = fixture();
    let mat = material(&region, 0.0);
    let pin = |g| {
        plunges(&rest_pocket_guarded(&region, &params(), &prev(0.0), g).expect("the fixture plans"))
            .iter()
            .all(|q| !hits(&mat, *q, 2.0))
    };
    assert!(pin(Guards::ALL), "a guarded plunge meets rest");
    assert!(
        !pin(Guards {
            footprint: false,
            ..Guards::ALL
        }),
        "the footprint guard is not what keeps the disc off the rest"
    );
}

#[test]
fn without_the_depth_guard_a_shallow_floor_is_entered_below_its_proof() {
    let region = fixture();
    let mut plan = rest_plan(&region, 4.0, 0.0, &prev(0.0)).unwrap();
    let deep = plan.entry.scope.clone();
    plan.entry.unsupported = Some((-4.0, -2.0));
    plan.entry.occupied.push(deep.clone());
    plan.entry.known.push(deep.clone());
    let emit = |g| {
        emit_rest_avoid_guarded(
            &region,
            &params(),
            &plan,
            Vec::new(),
            &CornerRelief::default(),
            None,
            g,
        )
    };
    let why = emit(Guards::ALL).unwrap_err().to_string();
    assert!(
        why.contains("not proved at Z-4.000") && why.contains("proved down to Z-2.000"),
        "{why}"
    );
    let mutant = emit(Guards {
        depth: false,
        ..Guards::ALL
    })
    .expect("without the depth guard the shallow floor is trusted");
    assert!(
        plunges(&mutant).iter().any(|q| hits(&deep, *q, 2.0)),
        "the depth guard is not what keeps the plunge above the unproved floor"
    );
}

#[test]
fn without_the_stock_guard_a_plunge_lands_in_missing_or_stale_stock() {
    let region = fixture();
    let base = rest_plan(&region, 4.0, 0.0, &prev(0.0)).unwrap();
    let emit = |missing: bool, g| {
        let mut plan = base.clone();
        plan.previous_fits = false;
        plan.rest = region.clone();
        plan.center = plan.own_center.clone();
        plan.entry.scope = region.clone();
        plan.entry.missing = missing;
        plan.entry.stale = !missing;
        emit_rest_avoid_guarded(
            &region,
            &params(),
            &plan,
            Vec::new(),
            &CornerRelief::default(),
            None,
            g,
        )
    };
    for missing in [true, false] {
        let why = emit(missing, Guards::ALL).unwrap_err().to_string();
        let word = if missing { "missing" } else { "stale" };
        assert!(
            why.contains(word) && why.contains("unknown stock stays occupied"),
            "{why}"
        );
        let mutant = emit(
            missing,
            Guards {
                stock: false,
                ..Guards::ALL
            },
        )
        .expect("the guard is off");
        assert!(
            plunges(&mutant).iter().any(|q| hits(&region, *q, 2.0)),
            "{word}: the stock guard is not what keeps the plunge out of unknown stock"
        );
    }
}

#[test]
fn an_entry_room_smaller_than_the_cutter_is_refused_by_name() {
    let scope = rect(0.0, 0.0, 6.0, 6.0);
    let own = scope.offset(-0.2).unwrap();
    let entry = RestEntry {
        scope: scope.clone(),
        occupied: vec![Region::empty()],
        known: vec![Region::empty()],
        missing: false,
        stale: false,
        unsupported: None,
    };
    let plan = RestPlan {
        rest: scope,
        center: own.clone(),
        own_center: own,
        previous_fits: true,
        entry,
    };
    let mut passes = vec![vec![Point2::new(3.0, 3.0), Point2::new(4.0, 3.0)]];
    let why = seat_passes(&mut passes, &plan, 4.0, Guards::ALL)
        .unwrap_err()
        .to_string();
    assert!(
        why.contains("no proved cleared-space entry") && why.contains("no entry hole is assumed"),
        "{why}"
    );
}

#[test]
fn a_nearer_clear_region_behind_a_wall_is_not_the_entry() {
    // A wall splits the pocket. The left clear region is closer to the
    // pass, and the chord to it crosses the wall. The entry stays on
    // the right, in the clear region the pass can reach.
    let outer = Loop::new(vec![
        Point2::new(0.0, 0.0),
        Point2::new(100.0, 0.0),
        Point2::new(100.0, 40.0),
        Point2::new(0.0, 40.0),
    ])
    .unwrap();
    // Strictly inside the outer loop, so it stays a hole. A wall that
    // touches the boundary is not nested and the union fills it in.
    let wall = Loop::new(vec![
        Point2::new(40.0, 1.0),
        Point2::new(40.0, 39.0),
        Point2::new(60.0, 39.0),
        Point2::new(60.0, 1.0),
    ])
    .unwrap();
    let own = Region::new(vec![outer, wall]).unwrap();
    let scope = rect(0.0, 0.0, 100.0, 40.0);
    let occupied = rect(60.0, 0.0, 90.0, 40.0);
    let entry = RestEntry {
        scope,
        occupied: vec![occupied.clone()],
        known: vec![occupied],
        missing: false,
        stale: false,
        unsupported: None,
    };
    let plan = RestPlan {
        rest: rect(60.0, 0.0, 70.0, 40.0),
        center: own.clone(),
        own_center: own,
        previous_fits: true,
        entry,
    };
    let mut passes = vec![vec![Point2::new(61.0, 20.0), Point2::new(65.0, 20.0)]];
    seat_passes(&mut passes, &plan, 2.0, Guards::ALL).unwrap();
    let at = passes[0][0];
    assert!(
        at.x > 60.0,
        "the entry came through the wall from the nearer region: {at:?}"
    );
}

#[path = "rest_entry_pairs.rs"]
mod pairs;

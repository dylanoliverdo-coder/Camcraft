//! #8556 pins: the depth ladder's level walk and its floor search reach a
//! cancel point at each plane they try, so a cancel set during a long floor
//! search on a dense mesh ends the contour with `GenError::Cancelled`; a
//! clear flag leaves the levels and the notes as they were. The floor
//! search's Top Z arm and its stop at the first illegal candidate are pinned
//! here too.
//! Provenance: a synthetic block with a blind square pocket whose walls are
//! cut into many horizontal bands; no vendor material consulted.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use super::budget_tests::params;
use super::planes::{CANCEL_ON_READ, CANCEL_SET_AT, FRESH_READS, SHADOW_FAULT};
use super::{Ladder, ladder, ladder_picked};
use crate::cancel::{Scope, inner_points_reached, points_reached};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::{
    GenError, Side, contour_on_part, contour_on_picked, contour_on_picked_avoid, contour_whole_bodies, contour_whole_bodies_with_avoid,
};
use crate::verify::{AvoidItem, AvoidSpec, Cutter};

/// Block `[0,40]^2 x [0,10]` with a blind pocket `[10,30]^2` down to Z 4.
/// The pocket walls are cut into `bands` strips: `bands + 1` vertex heights
/// between the floor and the top, each one a floor candidate of the search.
fn pocket_block(bands: usize) -> Vec<Triangle> {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let outer = [(0.0, 0.0), (40.0, 0.0), (40.0, 40.0), (0.0, 40.0)];
    let inner = [(10.0, 10.0), (30.0, 10.0), (30.0, 30.0), (10.0, 30.0)];
    let (floor, top) = (4.0, 10.0);
    let mut f = Vec::new();
    let quad = |f: &mut Vec<Triangle>, a: Point3, b: Point3, c: Point3, d: Point3| {
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    };
    for k in 0..4 {
        let ((x0, y0), (x1, y1)) = (outer[k], outer[(k + 1) % 4]);
        quad(&mut f, p(x0, y0, 0.0), p(x1, y1, 0.0), p(x1, y1, top), p(x0, y0, top));
        let ((i0x, i0y), (i1x, i1y)) = (inner[k], inner[(k + 1) % 4]);
        quad(&mut f, p(x0, y0, top), p(x1, y1, top), p(i1x, i1y, top), p(i0x, i0y, top));
        // Pocket walls face into the pocket: walk the inner square clockwise.
        let zs: Vec<f64> = (0..=bands).map(|i| floor + (top - floor) * i as f64 / bands as f64).collect();
        for w in zs.windows(2) {
            quad(&mut f, p(i1x, i1y, w[0]), p(i0x, i0y, w[0]), p(i0x, i0y, w[1]), p(i1x, i1y, w[1]));
        }
    }
    let c = |k: usize, z: f64| p(outer[k].0, outer[k].1, z);
    quad(&mut f, c(0, 0.0), c(3, 0.0), c(2, 0.0), c(1, 0.0));
    let i = |k: usize| p(inner[k].0, inner[k].1, floor);
    quad(&mut f, i(0), i(1), i(2), i(3));
    f
}

/// The center ring of a 6 mm cutter inside the pocket.
fn pocket_ring() -> Vec<Point2> {
    [(13.0, 13.0), (27.0, 13.0), (27.0, 27.0), (13.0, 27.0), (13.0, 13.0)].iter().map(|&(x, y)| Point2::new(x, y)).collect()
}

const BANDS: usize = 120;
/// Levels 9 and 7 are walked; level 2 meets the floor and starts the search.
const ZS: [f64; 3] = [9.0, 7.0, 2.0];

fn run(picked: bool, notes: &mut Vec<String>) -> Result<Ladder, GenError> {
    let facets = pocket_block(BANDS);
    let rings = [pocket_ring()];
    if picked {
        ladder_picked(&rings, &facets, &[], &ZS, 10.0, 3.0, 0.0, notes)
    } else {
        ladder(&rings, &facets, &[], &ZS, 10.0, 3.0, 0.0, notes)
    }
}

#[test]
fn the_floor_search_reaches_a_cancel_point_at_each_candidate_plane() {
    for picked in [false, true] {
        let mut notes = Vec::new();
        let n0 = inner_points_reached();
        let lad = run(picked, &mut notes).expect("no cancel without a scope");
        let reached = inner_points_reached().wrapping_sub(n0);
        assert_eq!(lad.per_ring[0].last().copied(), Some(4.0), "the fixture searches down to the pocket floor: {lad:?}");
        // Candidates between level 7 and the floor at Z 4: BANDS / 2 wall heights.
        assert!(reached as usize > BANDS / 2, "picked {picked}: {reached} cancel points for {} floor candidates", BANDS / 2);
    }
}

#[test]
fn the_level_walk_reaches_a_cancel_point_at_each_level() {
    // A ring that never stops: no floor search, one cancel point per level.
    let facets = pocket_block(4);
    let zs: Vec<f64> = (1..=9).rev().map(f64::from).collect();
    let ring = vec![Point2::new(-10.0, -10.0), Point2::new(50.0, -10.0), Point2::new(50.0, 50.0), Point2::new(-10.0, 50.0)];
    let mut notes = Vec::new();
    let n0 = inner_points_reached();
    let lad = ladder(&[ring], &facets, &[], &zs, 10.0, 3.0, 0.0, &mut notes).expect("no cancel without a scope");
    let reached = inner_points_reached().wrapping_sub(n0);
    assert_eq!(lad.per_ring[0], zs, "every level is walked");
    assert!(reached as usize >= zs.len(), "{reached} cancel points for {} levels", zs.len());
}

#[test]
fn a_set_flag_cancels_the_ladder_and_a_clear_flag_changes_nothing() {
    for picked in [false, true] {
        let mut plain_notes = Vec::new();
        let plain = run(picked, &mut plain_notes).expect("no cancel without a scope");
        {
            let _clear = Scope::install(Arc::new(AtomicBool::new(false)));
            let mut notes = Vec::new();
            let lad = run(picked, &mut notes).expect("a clear flag does not cancel");
            assert_eq!(format!("{lad:?}"), format!("{plain:?}"), "picked {picked}: a clear flag keeps the levels");
            assert_eq!(notes, plain_notes, "picked {picked}: a clear flag keeps the notes");
        }
        let _set = Scope::install(Arc::new(AtomicBool::new(true)));
        let mut notes = Vec::new();
        let n0 = inner_points_reached();
        assert_eq!(run(picked, &mut notes).map(|l| l.per_ring), Err(GenError::Cancelled), "picked {picked}: a set flag cancels");
        assert_eq!(inner_points_reached().wrapping_sub(n0), 1, "picked {picked}: it stops at the first cancel point");
    }
}

#[test]
fn a_cancel_set_during_the_floor_search_stops_it_at_the_next_candidate() {
    for picked in [false, true] {
        let flag = Arc::new(AtomicBool::new(false));
        let _scope = Scope::install(Arc::clone(&flag));
        // Levels 9 and 7 and the stop at 2 read no plane in (3, 6.99); the first floor
        // candidate (Z 6.95) does, and the user's cancel lands during that read.
        CANCEL_ON_READ.with(|c| c.set(Some((3.0, 6.99))));
        let mut notes = Vec::new();
        let n0 = inner_points_reached();
        let got = run(picked, &mut notes);
        let reached = inner_points_reached().wrapping_sub(n0);
        CANCEL_ON_READ.with(|c| c.set(None));
        assert!(flag.load(std::sync::atomic::Ordering::Relaxed), "picked {picked}: the flag was set inside the search");
        assert_eq!(got.map(|l| l.per_ring), Err(GenError::Cancelled), "picked {picked}: the search ends as a cancel");
        assert!(notes.iter().all(|n| !n.contains("cannot be sectioned")), "picked {picked}: not an unread plane: {notes:?}");
        // Three levels, the first candidate, then the check in front of the second one.
        assert_eq!(reached, 5, "picked {picked}: it stops at the next candidate");
    }
}

/// Run `f` with a cancel scope whose flag the read of a plane in `window` sets.
fn cancel_during<T>(window: (f64, f64), f: impl FnOnce() -> T) -> (T, bool) {
    let flag = Arc::new(AtomicBool::new(false));
    let _scope = Scope::install(Arc::clone(&flag));
    CANCEL_ON_READ.with(|c| c.set(Some(window)));
    let got = f();
    CANCEL_ON_READ.with(|c| c.set(None));
    (got, flag.load(std::sync::atomic::Ordering::Relaxed))
}

/// One public contour entry, run to its result.
type Entry<'a> = dyn Fn() -> Result<(), GenError> + 'a;

#[test]
fn a_cancel_inside_the_ladder_ends_the_public_contour_as_cancelled() {
    let facets = pocket_block(BANDS);
    let square = |a: f64, b: f64| {
        let pts = vec![Point2::new(a, a), Point2::new(b, a), Point2::new(b, b), Point2::new(a, b)];
        Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
    };
    let (pocket, outline) = (square(10.0, 30.0), square(0.0, 40.0));
    let (inside, outside) = (params(Side::Inside, 10.0, 2.0), params(Side::Outside, 10.0, 2.0));
    // No caller may turn the ladder's cancel into a uniform ladder or a refusal. An Inside
    // whole-model contour is the region one, so the whole-model ladder runs Outside.
    let on_part = || contour_on_part(&pocket, &facets, &inside).map(|_| ());
    let picked = || contour_on_picked(&pocket, &facets, &[], &inside).map(|_| ());
    let whole = || contour_whole_bodies(&outline, &facets, &[], &outside).map(|_| ());
    // The two "Do not touch" callers (follow-up to #8867): a clamp far from the cut, so
    // each one builds its own ladder and cuts the same rings.
    let geom = crate::tools::ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 20.0,
        shank_radius: 3.0,
        shank_len: 20.0,
        holder_radius: 12.0,
        holder_len: 20.0,
    };
    let p3 = |x: f64, y: f64| Point3::new(x, y, 5.0);
    let clamp = AvoidItem { label: "clamp".into(), tris: vec![Triangle::new(p3(200.0, 200.0), p3(210.0, 200.0), p3(200.0, 210.0))], edges: vec![] };
    let avoid = AvoidSpec { items: vec![clamp], cutter: Cutter::flat(&geom), clearance: 1.0 };
    let picked_avoid = || contour_on_picked_avoid(&pocket, &facets, &[], &inside, &avoid).map(|_| ());
    let whole_avoid = || contour_whole_bodies_with_avoid(&outline, &facets, &[], &outside, &avoid, &mut Ok).map(|_| ());
    let runs: [(&str, &Entry); 5] =
        [("on_part", &on_part), ("picked", &picked), ("whole", &whole), ("picked_avoid", &picked_avoid), ("whole_avoid", &whole_avoid)];
    for (name, run) in runs {
        assert_eq!(run(), Ok(()), "{name}: the fixture contours without a cancel");
        CANCEL_SET_AT.with(|c| c.set(None));
        let (got, fired) = cancel_during((3.0, 6.99), run);
        let after = points_reached().wrapping_add(inner_points_reached());
        assert!(fired, "{name}: the cancel lands at a plane read");
        assert_eq!(got, Err(GenError::Cancelled), "{name}: the contour ends as a cancel");
        // A swallowed cancel would still end as one at a later cancel point of the generator.
        let set_at = CANCEL_SET_AT.with(std::cell::Cell::get).expect("the hook set the flag");
        assert_eq!(after.wrapping_sub(set_at), 1, "{name}: the first cancel point after the read ends the contour");
    }
}

#[test]
fn a_cancel_during_the_last_plane_read_still_cancels_the_ladder() {
    for picked in [false, true] {
        // The floor at Z 4 is the last candidate (the one above it is Z 4.05): its read
        // is followed by no loop check.
        let (got, fired) = cancel_during((3.99, 4.01), || run(picked, &mut Vec::new()));
        assert!(fired, "picked {picked}: the cancel lands at the floor read");
        assert_eq!(got.map(|l| l.per_ring), Err(GenError::Cancelled), "picked {picked}: a late cancel is a cancel");
    }
}

#[test]
fn a_cancel_set_during_the_level_read_stops_before_the_top_z_read() {
    for picked in [false, true] {
        // The ring walks no level: its first one (Z 2) is under the pocket floor, so the
        // floor search starts with a read at Top Z. The cancel lands during the level read.
        let facets = pocket_block(4);
        let rings = [pocket_ring()];
        let mut notes = Vec::new();
        FRESH_READS.with(|c| c.set(0));
        let (got, fired) = cancel_during((1.99, 2.01), || {
            if picked {
                ladder_picked(&rings, &facets, &[], &[2.0], 10.0, 3.0, 0.0, &mut notes)
            } else {
                ladder(&rings, &facets, &[], &[2.0], 10.0, 3.0, 0.0, &mut notes)
            }
        });
        let reads = FRESH_READS.with(std::cell::Cell::get);
        assert!(fired, "picked {picked}: the cancel lands at the level read");
        assert_eq!(got.map(|l| l.per_ring), Err(GenError::Cancelled), "picked {picked}: the ladder ends as a cancel");
        assert_eq!(reads, 1, "picked {picked}: no plane is read after the cancel, Top Z included");
    }
}

#[test]
fn an_unreadable_top_z_in_the_floor_search_names_the_plane() {
    // The ring walks no level (its first one is under the floor), so the search tries Top Z.
    let facets = pocket_block(4);
    SHADOW_FAULT.with(|f| f.set(Some(10.0)));
    let mut notes = Vec::new();
    let got = ladder(&[pocket_ring()], &facets, &[], &[2.0], 10.0, 3.0, 0.0, &mut notes);
    SHADOW_FAULT.with(|f| f.set(None));
    let lad = got.expect("not cancelled");
    let why = lad.unread[0].as_deref().expect("an unreadable Top Z must refuse by name");
    assert!(why.contains("injected shadow failure"), "{why}");
    assert!(lad.per_ring[0].is_empty(), "{lad:?}");
    assert!(notes.iter().all(|n| !n.contains("not walked")), "{notes:?}");
}

/// Block `[0,40]^2 x [0,10]` with a pocket `[10,30]^2` down to a ledge at Z 6 and a
/// pocket `[14,26]^2` below it to Z 4, whose walls are cut into `bands` strips.
fn ledge_block(bands: usize) -> Vec<Triangle> {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let sq = |a: f64, b: f64| [(a, a), (b, a), (b, b), (a, b)];
    let (outer, big, small) = (sq(0.0, 40.0), sq(10.0, 30.0), sq(14.0, 26.0));
    let mut f = Vec::new();
    let quad = |f: &mut Vec<Triangle>, a: Point3, b: Point3, c: Point3, d: Point3| {
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    };
    let low: Vec<f64> = (0..=bands).map(|i| 4.0 + 2.0 * i as f64 / bands as f64).collect();
    for k in 0..4 {
        let n = (k + 1) % 4;
        let at = |s: &[(f64, f64); 4], i: usize, z: f64| p(s[i].0, s[i].1, z);
        quad(&mut f, at(&outer, k, 0.0), at(&outer, n, 0.0), at(&outer, n, 10.0), at(&outer, k, 10.0));
        quad(&mut f, at(&outer, k, 10.0), at(&outer, n, 10.0), at(&big, n, 10.0), at(&big, k, 10.0));
        quad(&mut f, at(&big, n, 6.0), at(&big, k, 6.0), at(&big, k, 10.0), at(&big, n, 10.0));
        quad(&mut f, at(&big, k, 6.0), at(&big, n, 6.0), at(&small, n, 6.0), at(&small, k, 6.0));
        for w in low.windows(2) {
            quad(&mut f, at(&small, n, w[0]), at(&small, k, w[0]), at(&small, k, w[1]), at(&small, n, w[1]));
        }
    }
    let c = |s: &[(f64, f64); 4], k: usize, z: f64| p(s[k].0, s[k].1, z);
    quad(&mut f, c(&outer, 0, 0.0), c(&outer, 3, 0.0), c(&outer, 2, 0.0), c(&outer, 1, 0.0));
    quad(&mut f, c(&small, 0, 4.0), c(&small, 1, 4.0), c(&small, 2, 4.0), c(&small, 3, 4.0));
    f
}

#[test]
fn the_floor_search_stops_at_the_first_illegal_candidate() {
    // The ring fits the upper pocket only: every candidate under the ledge is illegal,
    // so the search ends at the first of them instead of trying all of them.
    let mut notes = Vec::new();
    let n0 = inner_points_reached();
    let lad = ladder(&[pocket_ring()], &ledge_block(BANDS), &[], &[9.0, 2.0], 10.0, 3.0, 0.0, &mut notes).expect("not cancelled");
    let reached = inner_points_reached().wrapping_sub(n0);
    assert_eq!(lad.per_ring[0].last().copied(), Some(6.0), "the ring ends on the ledge: {lad:?} {notes:?}");
    assert!((reached as usize) < 10, "{reached} cancel points for {BANDS} candidates under the ledge");
}

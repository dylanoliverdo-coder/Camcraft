//! Issue #9318: a rapid at the floor back through a slot that the tool cut
//! before is clean at each length, direction and number of feeds. A rib across
//! the slot, or a rim of the rapid in its wall, is held. The other sideways
//! rapids are in `sideways_rapids`, which has the shared fixtures.
//!
//! Provenance: our own fixtures, specced from the Prime Directive; no vendor
//! material.
//!
//! Gate map (#9318): covers camcraft_sim::verify (rapids, rapids_capsule).

use super::sideways_rapids::{FLOOR, R, at, judge_in, judge_part, rect};
use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle, cube};
use camcraft_sim::verify::{Cutter, Mode, ToolGeom, VerifyContext, Warning, verify};

/// A slot in the direction `deg` from `-half` to `half`, cut in `feeds` equal
/// feeds, and the rapid back through it at the floor, from 10 mm before one end to
/// 10 mm before the other. `side` moves the rapid out of the middle of the slot.
/// `rib` leaves that much stock across the slot.
fn back_through_the_slot(half: f64, deg: f64, feeds: usize, side: f64, rib: Option<f64>) -> (Vec<Move>, usize) {
    let (sin, cos) = deg.to_radians().sin_cos();
    let on = |s: f64, off: f64, z: f64| (s * cos - off * sin, s * sin + off * cos, z);
    let runs = match rib {
        None => vec![(-half, half)],
        Some(w) => vec![(-half, 0.7 - w / 2.0 - R), (0.7 + w / 2.0 + R, half)],
    };
    let mut moves = Vec::new();
    for (from, to) in runs {
        let step = (to - from) / feeds as f64;
        moves.push(at(MoveKind::Plunge, on(from, 0.0, 26.0), on(from, 0.0, FLOOR)));
        for k in 0..feeds {
            let s = from + step * k as f64;
            moves.push(at(MoveKind::Feed, on(s, 0.0, FLOOR), on(s + step, 0.0, FLOOR)));
        }
        moves.push(at(MoveKind::Rapid, on(to, 0.0, FLOOR), on(to, 0.0, 35.0)));
    }
    let link = moves.len();
    moves.push(at(MoveKind::Rapid, on(half - 10.0, side, FLOOR), on(10.0 - half, side, FLOOR)));
    (moves, link)
}

#[test]
fn a_long_rapid_back_through_its_own_slot_is_clean_and_a_rib_in_it_is_not() {
    // #9338 review: the rim of the rapid is as wide as the slot, so its squares
    // went down to the smallest one along the whole length. At 500 mm the read
    // had no squares left, and held the rapid.
    let held = |half: f64, (moves, link): (Vec<Move>, usize)| judge_in(half + 20.0, moves).contains(&Warning::RapidInStock { at: link });
    for half in [150.0, 250.0, 300.0, 1000.0, 5000.0] {
        for deg in [0.0, 5.0, 45.0] {
            for feeds in [1, 7, 200] {
                let clean = back_through_the_slot(half, deg, feeds, 0.0, None);
                assert!(!held(half, clean), "half {half}, {deg} degrees, {feeds} feeds");
            }
            let rib = back_through_the_slot(half, deg, 1, 0.0, Some(0.1));
            assert!(held(half, rib), "half {half}, {deg} degrees: a rib of 0.1 mm across the slot");
            let side = back_through_the_slot(half, deg, 1, 0.1, None);
            assert!(held(half, side), "half {half}, {deg} degrees: the rim is 0.1 mm in the wall of the slot");
        }
        // Here the wall is between two samples of the march: only the squares read it.
        for (side, stock) in [(0.01, false), (0.06, true)] {
            assert_eq!(held(half, back_through_the_slot(half, 11.25, 1, side, None)), stock, "half {half}: {side} mm beside the middle");
        }
    }
}

#[test]
fn a_slot_that_moves_off_the_rapid_half_way_is_held_in_both_directions() {
    // One cut runs along the first half of the rapid only. The second half of the
    // slot is `off` to the side, and the rim there is between two samples of the
    // march (11.25 degrees). A cut near one end of the rapid proves nothing.
    let (sin, cos) = 11.25_f64.to_radians().sin_cos();
    let on = |s: f64, off: f64, z: f64| (s * cos - off * sin, s * sin + off * cos, z);
    for (off, stock) in [(0.01, false), (0.06, true)] {
        for way in [1.0, -1.0] {
            let slot = [(-100.0, 0.0), (0.0, 0.0), (0.0, off), (100.0, off)];
            let mut moves = vec![at(MoveKind::Plunge, on(-100.0, 0.0, 26.0), on(-100.0, 0.0, FLOOR))];
            for w in slot.windows(2) {
                moves.push(at(MoveKind::Feed, on(w[0].0, w[0].1, FLOOR), on(w[1].0, w[1].1, FLOOR)));
            }
            let link = moves.len();
            moves.push(at(MoveKind::Rapid, on(-90.0 * way, 0.0, FLOOR), on(90.0 * way, 0.0, FLOOR)));
            let w = judge_in(120.0, moves);
            assert_eq!(w.contains(&Warning::RapidInStock { at: link }), stock, "{off} mm to the side, direction {way}: {w:?}");
        }
    }
}

#[test]
fn a_long_rapid_between_the_walls_of_a_modeled_slot_is_clean() {
    // The walls of the part stand at the rim for the whole length: the squares
    // stay small there, and the limit grows with the rapid.
    for half in [100.0, 300.0, 600.0] {
        let far = half + 20.0;
        let walls = [
            cube(Point3::new(-far, R, 0.0), Point3::new(far, far, 25.0)),
            cube(Point3::new(-far, -far, 0.0), Point3::new(far, -R, 25.0)),
        ];
        let part: Vec<Triangle> = walls.iter().flat_map(|w| w.facets.iter().copied()).collect();
        let (moves, link) = back_through_the_slot(half, 0.0, 1, 0.0, None);
        let w = judge_part(&rect(far), Some(&part), moves);
        assert!(!w.contains(&Warning::RapidInStock { at: link }), "half {half}: {w:?}");
    }
}

#[test]
fn a_sub_march_peak_between_two_bull_nose_passes_is_caught_in_capsule() {
    // #9658: two passes at X = +-3.05 at Z 7.0 with R = 5, corner_r = 5 leave a peak
    // at X = 0 up to Z 7 + 5 - sqrt(25 - 3.05^2) = Z 8.038, while at |X| >= 0.2 the
    // cut stands below Z 7.892. A rapid at Z 7.95 steps past X = 0 between march
    // stations, so only `rapids_capsule` catches the sub-step peak.
    let stock = rect(30.0);
    let mut moves = Vec::new();
    for x in [-3.05, 3.05] {
        moves.push(at(MoveKind::Rapid, (x, -20.0, 20.0), (x, -20.0, 11.0)));
        moves.push(at(MoveKind::Plunge, (x, -20.0, 11.0), (x, -20.0, 7.0)));
        moves.push(at(MoveKind::Feed, (x, -20.0, 7.0), (x, 20.0, 7.0)));
        moves.push(at(MoveKind::Rapid, (x, 20.0, 7.0), (x, 20.0, 20.0)));
    }
    moves.push(at(MoveKind::Rapid, (-3.0, 0.0, 20.0), (-3.0, 0.0, 7.95)));
    let link = moves.len();
    moves.push(at(MoveKind::Rapid, (-3.0, 0.0, 7.95), (3.02, 0.0, 7.95)));
    moves.push(at(MoveKind::Rapid, (3.02, 0.0, 7.95), (3.02, 0.0, 20.0)));

    let tool = ToolGeom {
        radius: 5.0,
        nose_radius: 0.0,
        flute_len: 30.0,
        shank_radius: 5.0,
        shank_len: 20.0,
        holder_radius: 5.0,
        holder_len: 1.0,
    };
    let check = |corner: Option<f64>, z_rapid: f64| {
        let mut m = moves.clone();
        m[link - 1].to.z = z_rapid;
        m[link].from.z = z_rapid;
        m[link].to.z = z_rapid;
        m[link + 1].from.z = z_rapid;
        let cutter = corner.map(|c| Cutter { corner_r: c, ..Cutter::flat(&tool) });
        let cx = VerifyContext {
            region: &stock,
            stock: Some(&stock),
            model: None,
            tool: &tool,
            cutter,
            mode: Mode::Area,
            stock_top_z: 10.0,
            clearance_z: 20.0,
            stock_to_leave: 0.0,
            gouge_tol: 0.01,
            z_tol: 1e-3,
            finish_tol: None,
            fixtures: &[],
            spindle: None,
            ..Default::default()
        };
        verify(&Toolpath { moves: m, ..Toolpath::default() }, &cx)
    };
    assert!(check(Some(5.0), 7.95).contains(&Warning::RapidInStock { at: link }), "full-radius bull at Z7.95");
    assert!(check(Some(1.0), 7.95).is_empty(), "corner_r 1.0 at Z7.95");
    assert!(check(Some(0.0), 7.95).is_empty(), "flat at Z7.95");
    assert!(check(Some(5.0), 8.10).is_empty(), "full-radius bull at Z8.10 over peak");
}

/// #9658: a pass of a ball along the edge of a box, with its rim alone over the stock.
/// The rapid back over it is clear; the same rapid with no pass before it, or under the
/// pass, goes through the edge.
#[test]
fn a_rapid_back_along_the_edge_of_the_stock_posts_and_an_uncut_edge_is_held() {
    let stock = rect(30.0);
    let tool = ToolGeom { radius: 5.0, nose_radius: 0.0, flute_len: 30.0, shank_radius: 5.0, shank_len: 20.0, holder_radius: 5.0, holder_len: 1.0 };
    // The edge of the stock is 4.6 mm from the axis, between the last two rings of the march.
    let y = 34.6;
    let run = |corner: f64, cut: bool, z: f64| {
        let mut moves = Vec::new();
        if cut {
            moves.push(at(MoveKind::Feed, (-36.0, y, 5.0), (36.0, y, 5.0)));
        }
        let link = moves.len();
        moves.push(at(MoveKind::Rapid, (20.0, y, z), (-20.0, y, z)));
        let cx = VerifyContext {
            region: &stock,
            stock: Some(&stock),
            tool: &tool,
            cutter: Some(Cutter { corner_r: corner, ..Cutter::flat(&tool) }),
            mode: Mode::Area,
            stock_top_z: 10.0,
            clearance_z: 20.0,
            gouge_tol: 0.01,
            z_tol: 1e-3,
            ..Default::default()
        };
        verify(&Toolpath { moves, ..Toolpath::default() }, &cx).contains(&Warning::RapidInStock { at: link })
    };
    for (name, corner) in [("ball", 5.0), ("bull nose", 1.0), ("flat", 0.0)] {
        for up in [0.0, 0.2, 1.0] {
            assert!(!run(corner, true, 5.0 + up), "{name}: {up} mm over its own pass");
        }
        assert!(run(corner, true, 4.9), "{name}: 0.1 mm under its own pass");
        assert!(run(corner, false, 5.0), "{name}: an edge that no pass cut");
    }
}

/// #9658: a ball of radius 5 goes down at rapid beside the stock, whose edge is 4.5 mm from its
/// axis. It stands 5 - sqrt(25 - 4.5^2) = 2.82 mm over its tip there. No sample is on that point.
#[test]
fn a_ball_that_dives_into_an_edge_between_the_samples_is_held() {
    let tool = ToolGeom { radius: 5.0, nose_radius: 0.0, flute_len: 30.0, shank_radius: 5.0, shank_len: 20.0, holder_radius: 5.0, holder_len: 1.0 };
    // The stock is the half plane past the edge, seen from the axis at X0 Y0 at `deg` degrees.
    let run = |deg: f64, top: f64, passes: &[Move]| {
        let (s, c) = deg.to_radians().sin_cos();
        let p = |along: f64, side: f64| Point2::new(along * c - side * s, along * s + side * c);
        let stock = Region::new(vec![Loop::new(vec![p(4.5, -20.0), p(40.0, -20.0), p(40.0, 20.0), p(4.5, 20.0)]).expect("a loop")]).expect("a region");
        let mut moves = passes.to_vec();
        let dive = moves.len();
        moves.push(at(MoveKind::Rapid, (0.0, 0.0, 20.0), (0.0, 0.0, 0.0)));
        let cx = VerifyContext {
            region: &stock,
            stock: Some(&stock),
            tool: &tool,
            cutter: Some(Cutter { corner_r: 5.0, ..Cutter::flat(&tool) }),
            mode: Mode::Area,
            stock_top_z: top,
            clearance_z: 20.0,
            gouge_tol: 0.01,
            z_tol: 1e-3,
            ..Default::default()
        };
        verify(&Toolpath { moves, ..Toolpath::default() }, &cx).contains(&Warning::RapidInStock { at: dive })
    };
    // A pass at 7.99 mm lowered the stock at the sample alone; its edge still stands 3.05 mm high.
    let pass = at(MoveKind::Feed, (7.99, -30.0, 1.7), (7.99, 30.0, 1.7));
    assert!(run(0.0, 3.05, &[pass]), "the edge that the pass left");
    // One at 4.5 mm took the edge down to 0.2 mm.
    let deep = at(MoveKind::Feed, (4.5, -30.0, 0.2), (4.5, 30.0, 0.2));
    assert!(!run(0.0, 3.05, &[deep]), "an edge that a pass took");
}

//! Issue #140: law (d) judges a lateral rapid under the clearance plane
//! along its whole length - a link at floor depth between two pockets
//! whose start, midpoint and end all stand in cut air still drives
//! through the uncut wall between them, and is a rapid in stock; a long
//! link over fully cut floor stays clean.
//!
//! Provenance: our own fixtures, specced from the Prime Directive and the
//! shop rule "never traverse through uncut stock"; no vendor material.
//!
//! Gate map (#140): covers camcraft_sim::verify (rapids, rest).

use camcraft_sim::cl::{ArcMove, ArcPlane, Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle, cube};
use camcraft_sim::verify::{Mode, ToolGeom, VerifyContext, Warning, verify};

/// Tool radius, mm: a slot chord along x = 0 clears |x| <= R.
pub(super) const R: f64 = 3.0;
/// The pockets' floor, under the Z 25 stock top.
pub(super) const FLOOR: f64 = 15.0;

pub(super) fn rect(half: f64) -> Region {
    let l = Loop::new(vec![
        Point2::new(-half, -half),
        Point2::new(half, -half),
        Point2::new(half, half),
        Point2::new(-half, half),
    ]);
    match l.and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("rect: {e:?}"),
    }
}

pub(super) fn at(kind: MoveKind, a: (f64, f64, f64), b: (f64, f64, f64)) -> Move {
    Move {
        rotary: None,
        kind,
        from: Point3::new(a.0, a.1, a.2),
        to: Point3::new(b.0, b.1, b.2),
        feed: if kind == MoveKind::Rapid { None } else { Some(80.0) },
        arc: None,
        axis: None,
    }
}

/// A slot pocket along x = 0 whose tool centre runs y0 -> y1 at the
/// floor: it clears y in [y0 - R, y1 + R]. Enters from above the stock
/// top by a plunge, leaves by a retract to clearance.
fn slot(y0: f64, y1: f64) -> Vec<Move> {
    vec![
        at(MoveKind::Rapid, (0.0, y0, 35.0), (0.0, y0, 26.0)),
        at(MoveKind::Plunge, (0.0, y0, 26.0), (0.0, y0, FLOOR)),
        at(MoveKind::Feed, (0.0, y0, FLOOR), (0.0, y1, FLOOR)),
    ]
}

/// `pockets` (each a slot), then a feed back to (0, y_a) at the floor
/// and the link rapid (0, y_a) -> (0, y_b) at the floor - the judged
/// move, whose index is returned - and a retract.
fn link_after(pockets: &[(f64, f64)], y_a: f64, y_b: f64) -> (Vec<Warning>, usize) {
    let mut moves = Vec::new();
    for &(y0, y1) in pockets {
        moves.extend(slot(y0, y1));
        moves.push(at(MoveKind::Rapid, (0.0, y1, FLOOR), (0.0, y1, 35.0)));
    }
    let end = pockets.last().map_or(y_a, |p| p.1);
    moves.pop(); // the last pocket's retract: the link starts at its floor
    moves.push(at(MoveKind::Feed, (0.0, end, FLOOR), (0.0, y_a, FLOOR)));
    let link = moves.len();
    moves.push(at(MoveKind::Rapid, (0.0, y_a, FLOOR), (0.0, y_b, FLOOR)));
    moves.push(at(MoveKind::Rapid, (0.0, y_b, FLOOR), (0.0, y_b, 35.0)));
    (judge(moves), link)
}

fn judge(moves: Vec<Move>) -> Vec<Warning> {
    judge_in(40.0, moves)
}

/// The verdict in a square block of half side `half`.
pub(super) fn judge_in(half: f64, moves: Vec<Move>) -> Vec<Warning> {
    judge_on(&rect(half), moves)
}

/// The verdict in a stock with the outline `region`.
fn judge_on(region: &Region, moves: Vec<Move>) -> Vec<Warning> {
    judge_part(region, None, moves)
}

/// The same with the facets of a modeled part.
pub(super) fn judge_part(region: &Region, model: Option<&[Triangle]>, moves: Vec<Move>) -> Vec<Warning> {
    let p = Toolpath { moves, cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() };
    let tool = ToolGeom {
        radius: R,
        nose_radius: 0.0,
        flute_len: 30.0,
        shank_radius: R,
        shank_len: 20.0,
        holder_radius: R,
        holder_len: 1.0,
    };
    let cx = VerifyContext {
        region,
        stock: Some(region),
        model,
        tool: &tool,
        cutter: None,
        mode: Mode::Area,
        stock_top_z: 25.0,
        clearance_z: 35.0,
        stock_to_leave: 0.0,
        gouge_tol: 0.01,
        z_tol: 1e-3,
        finish_tol: None,
        fixtures: &[],
        spindle: None,
        ..Default::default()
    };
    verify(&p, &cx)
}

#[test]
fn a_floor_link_through_a_4mm_wall_between_two_pockets_is_a_rapid_in_stock() {
    // The issue's scenario: pockets cut over y in [-8, 30] then
    // [-30, -12] leave the wall y in [-12, -8]; the link (0, -20) ->
    // (0, 20) has its start, mid and end all in cut air.
    let (w, link) = link_after(&[(-5.0, 27.0), (-27.0, -15.0)], -20.0, 20.0);
    assert!(w.contains(&Warning::RapidInStock { at: link }), "{w:?}");
}

#[test]
fn a_floor_link_through_a_1mm_wall_is_a_rapid_in_stock() {
    // The wall y in [-12, -11], thinner than the tool radius and well
    // under the gap three samples leave.
    let (w, link) = link_after(&[(-8.0, 27.0), (-27.0, -15.0)], -20.0, 20.0);
    assert!(w.contains(&Warning::RapidInStock { at: link }), "{w:?}");
}

#[test]
fn a_long_floor_link_over_a_fully_cut_slot_is_clean() {
    // One slot clears y in [-40, 40]; the link runs 68 mm over its floor.
    let (w, link) = link_after(&[(-37.0, 37.0)], -34.0, 34.0);
    assert!(!w.contains(&Warning::RapidInStock { at: link }), "{w:?}");
    assert!(w.is_empty(), "{w:?}");
}

#[test]
fn a_floor_link_through_a_sub_ring_0_15mm_wall_is_a_rapid_in_stock() {
    // #9318: wall y in [-11.15, -11.00] is thinner than d / RINGS (~0.374 mm)
    // and would slip between footprint ring samples without capsule refinement.
    let (w, link) = link_after(&[(-8.0, 27.0), (-27.0, -14.15)], -20.0, 20.0);
    assert!(w.contains(&Warning::RapidInStock { at: link }), "{w:?}");
}

#[test]
fn an_off_centerline_uncut_core_inside_capsule_is_a_rapid_in_stock() {
    // #9318: pockets on either side leave a 0.2 mm uncut strip centered at x = 1.5,
    // y in [-11.2, -11.0] off the rapid's centerline x = 0, still inside R = 3.0.
    let mut moves = Vec::new();
    moves.extend(slot(-8.0, 27.0)); // clears y >= -11.0
    moves.push(at(MoveKind::Rapid, (0.0, 27.0, FLOOR), (0.0, 27.0, 35.0)));
    moves.extend(slot(-27.0, -14.2)); // clears y <= -11.2
    moves.push(at(MoveKind::Rapid, (0.0, -14.2, FLOOR), (0.0, -14.2, 35.0)));
    // Strip y in [-11.2, -11.0] cleared up to x = 1.4 by a pass at x = -1.6,
    // then return to clearance and drop in at (0, -20) without crossing y = -11.1.
    moves.push(at(MoveKind::Rapid, (-1.6, -20.0, 35.0), (-1.6, -20.0, 26.0)));
    moves.push(at(MoveKind::Plunge, (-1.6, -20.0, 26.0), (-1.6, -20.0, FLOOR)));
    moves.push(at(MoveKind::Feed, (-1.6, -20.0, FLOOR), (-1.6, 20.0, FLOOR)));
    moves.push(at(MoveKind::Rapid, (-1.6, 20.0, FLOOR), (-1.6, 20.0, 35.0)));
    moves.push(at(MoveKind::Rapid, (-1.6, 20.0, 35.0), (0.0, -20.0, 35.0)));
    moves.push(at(MoveKind::Rapid, (0.0, -20.0, 35.0), (0.0, -20.0, 26.0)));
    moves.push(at(MoveKind::Plunge, (0.0, -20.0, 26.0), (0.0, -20.0, FLOOR)));
    let link = moves.len();
    moves.push(at(MoveKind::Rapid, (0.0, -20.0, FLOOR), (0.0, 20.0, FLOOR)));
    moves.push(at(MoveKind::Rapid, (0.0, 20.0, FLOOR), (0.0, 20.0, 35.0)));
    let w = judge(moves);
    assert!(w.contains(&Warning::RapidInStock { at: link }), "{w:?}");
}

/// Passes along Y at each X of `xs`, then a link rapid at the floor from the
/// middle of the first to the middle of the last, over each seam between.
fn link_over_passes(half: f64, xs: &[f64]) -> (Vec<Warning>, usize) {
    let len = half - 5.0;
    let (first, last) = (xs[0], xs[xs.len() - 1]);
    let mut moves = Vec::new();
    for &x in xs {
        moves.push(at(MoveKind::Rapid, (x, -len, 35.0), (x, -len, 26.0)));
        moves.push(at(MoveKind::Plunge, (x, -len, 26.0), (x, -len, FLOOR)));
        moves.push(at(MoveKind::Feed, (x, -len, FLOOR), (x, len, FLOOR)));
        moves.push(at(MoveKind::Rapid, (x, len, FLOOR), (x, len, 35.0)));
    }
    moves.push(at(MoveKind::Rapid, (first, 0.0, 35.0), (first, 0.0, 26.0)));
    moves.push(at(MoveKind::Plunge, (first, 0.0, 26.0), (first, 0.0, FLOOR)));
    let link = moves.len();
    moves.push(at(MoveKind::Rapid, (first, 0.0, FLOOR), (last, 0.0, FLOOR)));
    moves.push(at(MoveKind::Rapid, (last, 0.0, FLOOR), (last, 0.0, 35.0)));
    (judge_in(half, moves), link)
}

#[test]
fn a_floor_link_over_passes_that_touch_is_clean() {
    // #9318 review: a stepover of the full tool diameter leaves nothing, and
    // the rounding of a post leaves a hair. Neither is stock.
    for step in [2.0 * R - 1.0, 2.0 * R - 0.001, 2.0 * R, 2.0 * R + 0.002, 2.0 * R + 0.015] {
        let (w, _) = link_over_passes(40.0, &[-step, 0.0, step]);
        assert!(w.is_empty(), "stepover {step}: {w:?}");
    }
    for rib in [0.06, 0.1, 0.2] {
        let step = 2.0 * R + rib;
        let (w, link) = link_over_passes(40.0, &[-step, 0.0, step]);
        assert!(w.contains(&Warning::RapidInStock { at: link }), "a rib of {rib}: {w:?}");
    }
}

/// Full circles about (0, 0) at each radius, each one two half turns.
fn rings(radii: &[f64]) -> Vec<Move> {
    let arc = Some(ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: ArcPlane::Xy });
    let mut moves = Vec::new();
    for &q in radii {
        moves.push(at(MoveKind::Rapid, (q, 0.0, 35.0), (q, 0.0, 26.0)));
        moves.push(at(MoveKind::Plunge, (q, 0.0, 26.0), (q, 0.0, FLOOR)));
        moves.push(Move { arc, ..at(MoveKind::Feed, (q, 0.0, FLOOR), (-q, 0.0, FLOOR)) });
        moves.push(Move { arc, ..at(MoveKind::Feed, (-q, 0.0, FLOOR), (q, 0.0, FLOOR)) });
        moves.push(at(MoveKind::Rapid, (q, 0.0, FLOOR), (q, 0.0, 35.0)));
    }
    moves
}

#[test]
fn a_floor_link_over_rings_that_touch_is_clean_and_a_core_is_not() {
    // The laws read an arc as chords up to 0.01 mm inside it, so rings one tool
    // diameter apart, or a ring of the tool's own radius, show a hair there.
    for (radii, clean) in [(vec![R - 0.5, 3.0 * R - 1.0], true), (vec![R, 3.0 * R], true), (vec![R + 0.1, 3.0 * R], false), (vec![R, 3.0 * R + 0.1], false)] {
        let mut moves = rings(&radii);
        let (a, b) = (-radii[1], radii[1]);
        moves.push(at(MoveKind::Rapid, (a, 0.0, 35.0), (a, 0.0, 26.0)));
        moves.push(at(MoveKind::Plunge, (a, 0.0, 26.0), (a, 0.0, FLOOR)));
        let link = moves.len();
        moves.push(at(MoveKind::Rapid, (a, 0.0, FLOOR), (b, 0.0, FLOOR)));
        moves.push(at(MoveKind::Rapid, (b, 0.0, FLOOR), (b, 0.0, 35.0)));
        let w = judge(moves);
        assert_eq!(!w.contains(&Warning::RapidInStock { at: link }), clean, "rings {radii:?}: {w:?}");
        assert!(!clean || w.is_empty(), "rings {radii:?}: {w:?}");
    }
}

/// Two passes along Y that just touch, and a rapid beside the seam: no station
/// of the march is on it. Each square on the seam goes down to the smallest one.
fn link_along_a_seam(half: f64) -> (Vec<Warning>, usize) {
    let (len, seam, x) = (half - 5.0, 0.17, R + 0.0099);
    let mut moves = Vec::new();
    for x in [seam - x, seam + x] {
        moves.push(at(MoveKind::Rapid, (x, -len, 35.0), (x, -len, 26.0)));
        moves.push(at(MoveKind::Plunge, (x, -len, 26.0), (x, -len, FLOOR)));
        moves.push(at(MoveKind::Feed, (x, -len, FLOOR), (x, len, FLOOR)));
        moves.push(at(MoveKind::Rapid, (x, len, FLOOR), (x, len, 35.0)));
    }
    let link = moves.len();
    // Clear of the cusp between the round ends of the passes.
    moves.push(at(MoveKind::Rapid, (0.0, 5.0 - len, FLOOR), (0.0, len - 5.0, FLOOR)));
    (judge_in(half, moves), link)
}

#[test]
fn a_link_with_too_many_squares_is_refused_and_a_short_one_is_read() {
    // A seam needs small squares along its whole length: the limit grows with it.
    for half in [100.0, 500.0, 1000.0] {
        let (w, link) = link_along_a_seam(half);
        assert!(!w.contains(&Warning::RapidInStock { at: link }), "half {half}: {w:?}");
    }
    let start = std::time::Instant::now();
    let (w, link) = link_along_a_seam(12_000.0);
    assert!(w.contains(&Warning::RapidInStock { at: link }), "over the cap: {w:?}");
    assert!(start.elapsed().as_secs() < 30, "the cap bounds the time: {:?}", start.elapsed());
}

/// A closed loop of radius `r` about (0, 0), 256 chords.
fn round(r: f64) -> Loop {
    let pts = (0..256).map(|k| std::f64::consts::TAU * f64::from(k) / 256.0).map(|t| Point2::new(r * t.cos(), r * t.sin()));
    Loop::new(pts.collect()).expect("round")
}

fn region(loops: Vec<Loop>) -> Region {
    Region::new(loops).expect("region")
}

/// One rapid at the floor in a stock that nothing has cut.
fn held_on(stock: &Region, a: (f64, f64), b: (f64, f64)) -> bool {
    let w = judge_on(stock, vec![at(MoveKind::Rapid, (a.0, a.1, FLOOR), (b.0, b.1, FLOOR))]);
    w.contains(&Warning::RapidInStock { at: 0 })
}

#[test]
fn a_low_rapid_in_open_air_inside_the_box_of_the_stock_is_clean() {
    // #9338 pre-read: the read divided the air beside a stock that is no box
    // until it had no squares left, and held the rapid.
    let bar = region(vec![round(50.0)]);
    let ring = region(vec![round(50.0), round(30.0)]);
    let l = |x: f64, y: f64| Point2::new(x, y);
    let bay = region(vec![Loop::new(vec![l(-50.0, -50.0), l(50.0, -50.0), l(50.0, 0.0), l(0.0, 0.0), l(0.0, 50.0), l(-50.0, 50.0)]).expect("L")]);
    let long = region(vec![Loop::new(vec![l(-2000.0, -50.0), l(2000.0, -50.0), l(2000.0, 50.0), l(1900.0, 50.0), l(1900.0, 0.0), l(-1900.0, 0.0), l(-1900.0, 50.0), l(-2000.0, 50.0)]).expect("U")]);
    let air = [
        ("bar", &bar, (42.0, 42.0), (49.0, 35.0)),
        ("ring", &ring, (-15.0, 0.0), (15.0, 0.0)),
        ("L", &bay, (10.0, 10.0), (22.0, 10.0)),
        ("L, the rim on the wall", &bay, (R, 10.0), (R, 40.0)),
        ("U, the rim on the wall for 3.7 m", &long, (-1850.0, R), (1850.0, R)),
    ];
    for (name, stock, a, b) in air {
        assert!(!held_on(stock, a, b), "{name}: open air");
    }
    // Out of a cut in the wall and on through the air of the bay.
    for (x, held) in [(-1.0, false), (-1.0 - 0.2, true)] {
        let mut moves = vec![
            at(MoveKind::Plunge, (-1.0, 10.0, 26.0), (-1.0, 10.0, FLOOR)),
            at(MoveKind::Feed, (-1.0, 10.0, FLOOR), (-1.0, 40.0, FLOOR)),
        ];
        moves.push(at(MoveKind::Rapid, (x, 25.0, FLOOR), (22.0, 25.0, FLOOR)));
        let w = judge_on(&bay, moves);
        assert_eq!(w.contains(&Warning::RapidInStock { at: 2 }), held, "out of the wall from X {x}: {w:?}");
    }
    // A pin of 0.06 mm between the samples of the march: only the squares find it.
    let pin = |x: f64, y: f64| Loop::new(vec![l(x, y), l(x + 0.06, y), l(x + 0.06, y + 0.06), l(x, y + 0.06)]).expect("pin");
    let pins = region(vec![round(50.0), round(30.0), pin(0.57, 1.23)]);
    let solid = [
        ("ring with a thin pin in the bore", &pins, (-15.0, 0.0), (15.0, 0.0)),
        ("bar, 0.1 mm in the rim", &bar, (52.9, -10.0), (52.9, 10.0)),
        ("ring, into the bore wall", &ring, (-15.0, 0.0), (27.2, 0.0)),
        ("L, 0.1 mm in the wall", &bay, (R - 0.1, 10.0), (R - 0.1, 40.0)),
        ("L, from the two walls at the corner", &bay, (R - 0.5, R - 0.5), (22.0, 22.0)),
    ];
    for (name, stock, a, b) in solid {
        assert!(held_on(stock, a, b), "{name}: stock");
    }
}

#[test]
fn a_thin_part_of_the_model_that_the_passes_go_round_is_held() {
    // #9338 review: a pass within reach of a part island does not clear it. The
    // pin of 0.06 mm stands between the samples of the march.
    let block = rect(40.0);
    let mut moves = Vec::new();
    for x in [-5.0, 0.0, 5.0] {
        moves.push(at(MoveKind::Plunge, (x, -30.0, 26.0), (x, -30.0, FLOOR)));
        moves.push(at(MoveKind::Feed, (x, -30.0, FLOOR), (x, 30.0, FLOOR)));
        moves.push(at(MoveKind::Rapid, (x, 30.0, FLOOR), (x, 30.0, 35.0)));
    }
    let link = moves.len();
    moves.push(at(MoveKind::Rapid, (-5.0, 0.0, FLOOR), (5.0, 0.0, FLOOR)));
    for (top, held) in [(25.0, true), (FLOOR - 1.0, false)] {
        let pin = cube(Point3::new(0.57, 1.23, 0.0), Point3::new(0.63, 1.29, top));
        let w = judge_part(&block, Some(&pin.facets), moves.clone());
        assert_eq!(w.contains(&Warning::RapidInStock { at: link }), held, "a pin to Z{top}: {w:?}");
    }
}

#[test]
fn a_set_stop_flag_ends_the_read_and_marks_it_not_complete() {
    use std::sync::{Arc, atomic::AtomicBool};
    let scope = camcraft_sim::stop::Scope::install(Arc::new(AtomicBool::new(true)));
    let (_, _) = link_over_passes(40.0, &[-5.0, 0.0, 5.0]);
    assert!(camcraft_sim::stop::cut_short(), "the caller sees that this is no verdict");
    drop(scope);
    let (w, _) = link_over_passes(40.0, &[-5.0, 0.0, 5.0]);
    assert!(w.is_empty() && !camcraft_sim::stop::cut_short(), "{w:?}");
}

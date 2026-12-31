//! #10002: a rapid after a leaning cut. The metal that the cut left on the side
//! it leaned away from is named, and a rapid through the air of the cuts is clear. Our own
//! synthetic slots; no vendor material consulted.

use super::*;
use crate::cl::{Move, angles_to_axis};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::{Mesh, Point3, cube};
use crate::tools::ToolGeom;

pub(super) const TOP: f64 = 50.0;

pub(super) fn tool(radius: f64) -> ToolGeom {
    ToolGeom { radius, nose_radius: 0.0, flute_len: 60.0, shank_radius: radius, shank_len: 20.0, holder_radius: radius, holder_len: 20.0 }
}

/// The lean toward +Y, in degrees.
pub(super) fn lean(deg: f64) -> [f64; 3] {
    angles_to_axis([-deg, 0.0, 0.0]).expect("axis")
}

pub(super) fn go(kind: MoveKind, from: (f64, f64, f64), to: (f64, f64, f64), axis: Option<[f64; 3]>) -> Move {
    let p = |(x, y, z): (f64, f64, f64)| Point3::new(x, y, z);
    Move { rotary: None, kind, from: p(from), to: p(to), feed: None, arc: None, axis }
}

pub(super) fn block() -> (Mesh, Region) {
    let ring = [(-40.0, -40.0), (40.0, -40.0), (40.0, 40.0), (-40.0, 40.0)].map(|(x, y)| Point2::new(x, y));
    (cube(Point3::new(-40.0, -40.0, 0.0), Point3::new(40.0, 40.0, TOP)), Region::new(vec![Loop::new(ring.to_vec()).expect("loop")]).expect("region"))
}

/// The rapids that the law names, for a cutter of `radius` with the corner `corner_r`.
pub(super) fn named_by(moves: Vec<Move>, t: &ToolGeom, cutter: Option<Cutter>) -> Vec<usize> {
    named_in(moves, t, cutter, block())
}

/// The same in the raw stock `solid` with its outline.
pub(super) fn named_in(moves: Vec<Move>, t: &ToolGeom, cutter: Option<Cutter>, (solid, outline): (Mesh, Region)) -> Vec<usize> {
    let path = Toolpath::new(moves);
    let cx = VerifyContext { stock: Some(&outline), region: &outline, tool: t, cutter, mode: Mode::Boundary, stock_top_z: TOP, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
    let stock = StandingStock { solid: Some(&solid.facets), outline: Some(&outline), facets: Some(&solid.facets), prior: None };
    let mut w = Vec::new();
    leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
    w.iter().map(|w| if let Warning::RapidInStock { at } | Warning::ShankHit { at, .. } = *w { at } else { panic!("{w:?}") }).collect()
}

/// The rapids in stock that the laws of `verify` name in the block, law (d) among them.
pub(super) fn named_by_law_d(moves: Vec<Move>, t: &ToolGeom, cutter: Option<Cutter>) -> Vec<usize> {
    let (path, (_, outline)) = (Toolpath::new(moves), block());
    let cx = VerifyContext { stock: Some(&outline), region: &outline, tool: t, cutter, mode: Mode::Boundary, stock_top_z: TOP, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
    super::super::verify(&path, &cx).into_iter().filter_map(|w| if let Warning::RapidInStock { at } = w { Some(at) } else { None }).collect()
}

fn named(moves: Vec<Move>, corner_r: f64) -> Vec<usize> {
    let t = tool(3.0);
    named_by(moves, &t, Some(Cutter { corner_r, ..Cutter::flat(&t) }))
}

pub(super) fn cut(z: f64, deg: f64) -> Move {
    go(MoveKind::Feed, (-20.0, 0.0, z), (20.0, 0.0, z), Some(lean(deg)))
}

fn rapid(z: f64, deg: f64) -> Move {
    go(MoveKind::Rapid, (20.0, 0.0, z), (-20.0, 0.0, z), Some(lean(deg)))
}

/// The case of the issue: a cut that leans 45 degrees to +Y, then a rapid that leans 45
/// degrees to -Y. For a square end, a bull nose and a ball.
#[test]
fn a_rapid_that_leans_the_other_way_goes_through_what_the_cut_left() {
    for corner_r in [0.0, 1.0, 3.0] {
        let turn = go(MoveKind::Rapid, (20.0, 0.0, 47.0), (20.0, 0.0, 100.0), Some(lean(45.0)));
        let over = go(MoveKind::Rapid, (20.0, 0.0, 100.0), (20.0, 0.0, 100.0), Some(lean(-45.0)));
        let down = go(MoveKind::Rapid, (20.0, 0.0, 100.0), (45.0, 0.0, 48.0), Some(lean(-45.0)));
        let back = go(MoveKind::Rapid, (45.0, 0.0, 48.0), (-20.0, 0.0, 48.0), Some(lean(-45.0)));
        assert_eq!(named(vec![cut(47.0, 45.0), turn, over, down, back], corner_r).last(), Some(&4), "corner {corner_r}");
    }
}

/// The same for an upright rapid in the slot of a deep leaning cut: the metal over the slot
/// is on its way, and law (d) reads it as gone.
#[test]
fn an_upright_rapid_through_the_metal_over_a_leaning_slot_is_named() {
    let up = [0.0, 0.0, 1.0];
    let back = go(MoveKind::Rapid, (20.0, 0.0, 31.0), (-20.0, 0.0, 31.0), Some(up));
    assert_eq!(named(vec![cut(30.0, 60.0), back], 0.0), vec![1]);
}

/// A correct program posts: the cutter goes back through its own cut, a little up its axis,
/// and out along it. At each lean, with each tip.
#[test]
fn a_rapid_back_through_its_own_leaning_cut_is_clear() {
    for deg in [5.0, 20.0, 45.0, 70.0, 90.0] {
        for corner_r in [0.0, 1.0, 3.0] {
            let a = lean(deg);
            let out = |s: f64| (-20.0, s * a[1], 40.0 + s * a[2]);
            let moves = vec![
                cut(40.0, deg),
                rapid(40.0, deg),
                go(MoveKind::Rapid, (-20.0, 0.0, 40.0), out(5.0), Some(a)),
                go(MoveKind::Rapid, out(5.0), out(60.0), Some(a)),
                go(MoveKind::Rapid, out(60.0), (-20.0, 0.0, 40.0), Some(a)),
            ];
            assert_eq!(named(moves, corner_r), Vec::<usize>::new(), "{deg} degrees, corner {corner_r}");
        }
    }
}

/// The same after a turning cut for a square end and a ball, and in a leaning hole for a cone
/// point.
#[test]
fn a_rapid_back_through_a_turning_cut_or_a_leaning_hole_is_clear() {
    let start = go(MoveKind::Feed, (-20.0, 0.0, 40.0), (-20.0, 0.0, 40.0), Some(lean(20.0)));
    let turn = go(MoveKind::Feed, (-20.0, 0.0, 40.0), (20.0, 0.0, 40.0), Some(lean(50.0)));
    let back = go(MoveKind::Rapid, (20.0, 0.0, 40.0), (-20.0, 0.0, 40.0), Some(lean(20.0)));
    for corner_r in [0.0, 3.0] {
        assert_eq!(named(vec![start, turn, back], corner_r), Vec::<usize>::new(), "corner {corner_r}");
    }
    let (t, a) = (tool(3.0), lean(30.0));
    let at = |s: f64| (0.0, s * a[1], 30.0 + s * a[2]);
    let hole = vec![go(MoveKind::Feed, at(40.0), at(0.0), Some(a)), go(MoveKind::Rapid, at(0.0), at(40.0), Some(a)), go(MoveKind::Rapid, at(40.0), at(1.0), Some(a))];
    assert_eq!(named_by(hole, &t, Some(Cutter { tip_angle: 118.0, ..Cutter::flat(&t) })), Vec::<usize>::new());
}

/// An upright rapid with no leaning cut before it is not read: laws (d) and (d6) have it. So is
/// the metal beside each cut, which those laws read right.
#[test]
fn an_upright_rapid_is_read_for_the_metal_over_a_leaning_cut_alone() {
    let up = Some([0.0, 0.0, 1.0]);
    let back = |y: f64| go(MoveKind::Rapid, (20.0, y, 31.0), (-20.0, y, 31.0), up);
    let over = go(MoveKind::Rapid, (0.0, 0.0, 200.0), (0.0, 0.0, 200.0), up);
    assert_eq!(named(vec![over, back(0.0), cut(30.0, 60.0)], 0.0), Vec::<usize>::new(), "the cut comes later");
    assert_eq!(named(vec![cut(30.0, 0.0), back(0.0)], 0.0), Vec::<usize>::new(), "an upright cut");
    assert_eq!(named(vec![cut(30.0, 60.0), over, back(20.0)], 0.0), Vec::<usize>::new(), "far from the cut");
    let wide = ToolGeom { flute_len: 5.0, shank_radius: 6.0, holder_radius: 6.0, ..tool(3.0) };
    assert_eq!(named_by(vec![cut(30.0, 60.0), over, back(20.0)], &wide, Some(Cutter::flat(&wide))), Vec::<usize>::new(), "law (d6) has its shank");
}

/// The length of an upright rapid is no reason to name it: 1400 mm over a slot that upright cuts
/// opened, on a lattice that would be too large in one part.
#[test]
fn a_long_upright_rapid_in_air_is_clear() {
    let up = Some([0.0, 0.0, 1.0]);
    let line = |kind: MoveKind, z: f64| go(kind, (-500.0, -500.0, z), (500.0, 500.0, z), up);
    let lift = go(MoveKind::Rapid, (500.0, 500.0, 30.0), (-20.0, 0.0, 200.0), up);
    let moves = vec![line(MoveKind::Feed, 30.0), lift, cut(40.0, 45.0), lift, line(MoveKind::Rapid, 31.0)];
    assert_eq!(named(moves, 0.0), Vec::<usize>::new());
}

/// The shank and the holder of an upright rapid have the same metal over a leaning cut: law (d6)
/// reads that cut as an upright disc too. The holder is as wide as the cutter, and only it is
/// under the stock top on the way.
#[test]
fn the_holder_of_an_upright_rapid_in_the_metal_over_a_leaning_cut_is_named() {
    let t = ToolGeom { flute_len: 6.0, shank_len: 2.0, holder_len: 40.0, ..tool(3.0) };
    let up = Some([0.0, 0.0, 1.0]);
    let slots = [25.0, 28.0, 31.0, 34.0].map(|z| go(MoveKind::Feed, (-20.0, 0.0, z), (20.0, 0.0, z), Some(lean(80.0))));
    let mut moves = slots.to_vec();
    moves.push(go(MoveKind::Rapid, (20.0, 0.0, 200.0), (30.0, 0.0, 200.0), up));
    moves.push(go(MoveKind::Rapid, (50.0, 0.0, 26.0), (-10.0, 0.0, 26.0), up));
    assert_eq!(named_by(moves, &t, Some(Cutter::flat(&t))), vec![5]);
}

/// An upright cut after the leaning one clears its column as before.
#[test]
fn an_upright_cut_takes_the_metal_over_the_leaning_one() {
    let up = [0.0, 0.0, 1.0];
    let wide = [-4.0, 0.0, 4.0].map(|y| go(MoveKind::Feed, (-30.0, y, 30.0), (30.0, y, 30.0), Some(up)));
    let back = go(MoveKind::Rapid, (20.0, 0.0, 31.0), (-20.0, 0.0, 31.0), Some(up));
    let mut moves = vec![cut(30.0, 60.0)];
    moves.extend(wide);
    moves.push(back);
    assert_eq!(named(moves, 0.0), Vec::<usize>::new());
}

/// How far (mm) the point `p` is inside the cutter with its tip at `t` along `a`: negative
/// outside. It reads no code of the laws.
pub(super) fn inside(p: [f64; 3], t: [f64; 3], a: [f64; 3], ball: bool) -> f64 {
    let d = [p[0] - t[0], p[1] - t[1], p[2] - t[2]];
    let s = d[0] * a[0] + d[1] * a[1] + d[2] * a[2];
    let out = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2] - s * s).max(0.0).sqrt();
    if ball && s < 3.0 {
        return 3.0 - out.hypot(3.0 - s);
    }
    (3.0 - out).min(s).min(60.0 - s)
}

/// 180 random jobs: four slots with random leans, then one rapid, in each third job an upright
/// one. The metal in the rapid is read point by point: for an upright rapid the metal over the
/// tip of a cut alone, because law (d) reads the other. Each strike that is 0.4 mm deep is named,
/// and each named rapid has metal in it.
#[test]
fn a_named_rapid_has_metal_in_it_and_a_deep_strike_is_named() {
    let mut seed = 0x1_0002u64;
    let mut next = move |lo: f64, hi: f64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        lo + (hi - lo) * ((seed >> 11) as f64) / ((1u64 << 53) as f64)
    };
    let (mut hits, mut clear) = ([0, 0], [0, 0]);
    for job in 0..180 {
        let ball = job % 2 == 0;
        let mut line = |kind: MoveKind, z: (f64, f64)| {
            let (y, z) = (next(-6.0, 6.0), next(z.0, z.1));
            go(kind, (-12.0, y, z), (12.0, y + next(-2.0, 2.0), z), Some(lean(next(-60.0, 60.0))))
        };
        let mut moves: Vec<Move> = (0..4).map(|_| line(MoveKind::Feed, (40.0, 47.0))).collect();
        let upright = job % 3 == 2;
        moves.push(line(MoveKind::Rapid, if upright { (42.0, 49.0) } else { (44.0, 54.0) }));
        if upright {
            moves[4].axis = Some([0.0, 0.0, 1.0]);
        }
        let place = |m: &Move, k: i32, n: i32| {
            let t = f64::from(k) / f64::from(n);
            [m.from.x + t * (m.to.x - m.from.x), m.from.y + t * (m.to.y - m.from.y), m.from.z]
        };
        let depth = |m: &Move, p: [f64; 3], n: i32| (0..=n).map(|k| inside(p, place(m, k, n), m.axis.expect("axis"), ball)).fold(f64::NEG_INFINITY, f64::max);
        // The metal at `p` in the rapid: how deep it is, negative with none.
        let metal = |p: [f64; 3], n: i32| {
            let disc = |m: &Move| (0..=n).map(|k| place(m, k, n)).map(|t| (3.0 - (p[0] - t[0]).hypot(p[1] - t[1])).min(p[2] - t[2])).fold(f64::NEG_INFINITY, f64::max);
            let mut here = depth(&moves[4], p, n).min(TOP - p[2]);
            if upright && here > 0.0 {
                here = here.min(moves[..4].iter().map(disc).fold(f64::NEG_INFINITY, f64::max));
            }
            if here <= 0.0 { here } else { moves[..4].iter().map(|m| -depth(m, p, n)).fold(here, f64::min) }
        };
        // The deepest at the section `x`, from points `step` mm apart round `c`.
        let deepest = |x: f64, c: [f64; 2], half: i32, step: f64, n: i32| {
            let at = |iy: i32, iz: i32| [x, c[0] + f64::from(iy) * step, c[1] + f64::from(iz) * step];
            (-half..=half).flat_map(|iy| (-half..=half).map(move |iz| (iy, iz))).map(|(iy, iz)| (metal(at(iy, iz), n), at(iy, iz))).max_by(|a, b| a.0.total_cmp(&b.0)).expect("points")
        };
        let mut worst = [-11.0, 0.0, 11.0].map(|x| deepest(x, [0.013, 46.07], 45, 0.3, 48).0).into_iter().fold(f64::NEG_INFINITY, f64::max);
        // The pose is modal: the tool turns far over the stock, so that each line holds its lean.
        let turned = moves.iter().flat_map(|m| [go(MoveKind::Rapid, (0.0, 0.0, 300.0), (0.0, 0.0, 300.0), m.axis), *m]).collect();
        let named = !named(turned, if ball { 3.0 } else { 0.0 }).is_empty();
        if named && worst <= 0.0 {
            // A thin rest between two slots: look closer, along the whole rapid.
            // The round ends of the slots, past X 12, are read each 0.1 mm.
            for x in (-12..=12).map(f64::from).chain((-150..=150).filter(|x: &i32| x.abs() > 120).map(|x| f64::from(x) * 0.1)) {
                let (_, p) = deepest(x, [0.013, 46.07], 75, 0.15, 48);
                worst = worst.max(deepest(x, [p[1], p[2]], 10, 0.02, 480).0);
            }
        }
        assert!(named || worst < 0.4, "job {job}: {worst:.3} mm deep in metal and not named");
        assert!(!named || worst > 0.0, "job {job}: named, and the nearest metal is {:.3} mm away", -worst);
        if named { hits[usize::from(upright)] += 1 } else { clear[usize::from(upright)] += 1 }
    }
    assert!(hits[0] > 40 && clear[0] > 20 && hits[1] > 15 && clear[1] > 3, "leaning and upright: {hits:?} named, {clear:?} clear");
}

#[path = "rapid_stack_lean_round_tests.rs"]
mod round_tests;

#[path = "rapid_stack_lean_excess_tests.rs"]
mod excess_tests;

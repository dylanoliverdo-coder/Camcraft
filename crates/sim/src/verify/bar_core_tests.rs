//! A thin core that earlier cuts leave in a bar that lies, and a rapid through it
//! (#9421). The march of law (d) has a step of one eighth of the tool, so a core
//! thinner than that can stand between its samples. The second read has to find it
//! also where only the true round of the bar has metal: over the mesh, and beside
//! the outline.
//!
//! Provenance: our own synthetic bars and cuts; no vendor material.

use super::*;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::{Loop, Region};
use crate::verify::{Cutter, ToolGeom, VerifyContext, Warning, verify};

/// The tool's radius.
const R: f64 = 3.0;

/// The bar has its axis along +X at Z0, from X0 to X120, with a radius of 50. Its
/// mesh has a side on top and one at the widest line, so it stops at this height
/// and at this Y.
const MESH: f64 = 49.759;

fn bar() -> RoundBar {
    RoundBar { start: Point3::ZERO, axis: Point3::new(1.0, 0.0, 0.0), length: 120.0, radius: 50.0, sides: 32 }
}

/// Whether the rapid after `cuts` is held in `bar`, with the outline of its mesh
/// and the top of its mesh beside it.
fn held(bar: RoundBar, cuts: &[(Point3, Point3)], rapid: (Point3, Point3)) -> bool {
    held_as(bar, cuts, rapid, None, Turn::Before)
}

/// Where the tool goes from upright to its lean.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Turn {
    /// Over the bar, so the rapid has one pose.
    Before,
    /// Along the rapid itself.
    Along,
}

/// [`held`] with the tool leaning along `lean` in the rapid. A part in the bar, far
/// under each rapid, lets the posed re-read clear a finding.
fn held_as(bar: RoundBar, cuts: &[(Point3, Point3)], rapid: (Point3, Point3), lean: Option<[f64; 3]>, turn: Turn) -> bool {
    let mut moves: Vec<Move> = cuts.iter().map(|&(a, b)| Move::new(MoveKind::Feed, a, b, Some(500.0))).collect();
    if turn == Turn::Before {
        let over = |x: f64| Point3::new(x, rapid.0.y, 90.0);
        moves.push(Move { axis: lean, ..Move::new(MoveKind::Rapid, over(rapid.0.x - 1.0), over(rapid.0.x), None) });
    }
    let at = moves.len();
    moves.push(Move { axis: lean, ..Move::new(MoveKind::Rapid, rapid.0, rapid.1, None) });
    held_at(bar, moves, at, lean.is_some())
}

/// Whether the rapid `at` of the program is held. `modelled`: with the part of [`held_as`].
fn held_at(bar: RoundBar, moves: Vec<Move>, at: usize, modelled: bool) -> bool {
    held_with(bar, moves, at, modelled, None)
}

/// [`held_at`] with a cutter that is not the plain one of the tool.
fn held_with(bar: RoundBar, moves: Vec<Move>, at: usize, modelled: bool, shape: Option<fn(&ToolGeom) -> Cutter>) -> bool {
    held_by(bar, moves, at, modelled, 400.0, shape)
}

/// [`held_with`] with a tool whose cutting part is `flute_len` long.
fn held_by(bar: RoundBar, moves: Vec<Move>, at: usize, modelled: bool, flute_len: f64, shape: Option<fn(&ToolGeom) -> Cutter>) -> bool {
    let part = crate::geometry::cube(Point3::new(55.0, -2.0, -10.0), Point3::new(65.0, 2.0, 0.0));
    let pts = [(0.0, -MESH), (120.0, -MESH), (120.0, MESH), (0.0, MESH)].map(|(x, y)| Point2::new(x, y));
    let outline = Region::new(vec![Loop::new(pts.to_vec()).expect("loop")]).expect("region");
    let tool = ToolGeom { radius: R, nose_radius: 0.0, flute_len, shank_radius: R, shank_len: 30.0, holder_radius: R, holder_len: 30.0 };
    let cx = VerifyContext {
        model: modelled.then_some(&part.facets[..]),
        region: &outline,
        stock: Some(&outline),
        analytic_stock: true,
        tool: &tool,
        stock_top_z: MESH,
        clearance_z: 80.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        round_bar: Some(bar),
        cutter: shape.map(|f| f(&tool)),
        ..VerifyContext::default()
    };
    verify(&Toolpath { moves, ..Toolpath::default() }, &cx).contains(&Warning::RapidInStock { at })
}

/// Four slots at Z47 around a square core of side `w` on the top line at X60, and
/// wider ones about them, so that only the core stands near the rapid.
fn core_on_top(w: f64) -> Vec<(Point3, Point3)> {
    let mut cuts = Vec::new();
    for k in 0..3 {
        let off = R + w / 2.0 + f64::from(k) * 5.0;
        for s in [-1.0, 1.0] {
            cuts.push((Point3::new(40.0, s * off, 47.0), Point3::new(80.0, s * off, 47.0)));
            cuts.push((Point3::new(60.0 + s * off, -20.0, 47.0), Point3::new(60.0 + s * off, 20.0, 47.0)));
        }
    }
    cuts
}

/// The core stands to Z50, the mesh to Z49.759. The rapids go over the mesh.
#[test]
fn a_thin_core_over_the_mesh_is_held_at_each_place_of_the_rapid() {
    let mut missed = Vec::new();
    for w in [0.08, 0.12, 0.2, 0.3] {
        let cuts = core_on_top(w);
        for k in 0..40 {
            let off = -2.6 + f64::from(k) * 0.131;
            for z in [49.77, 49.9, 49.98] {
                if !held(bar(), &cuts, (Point3::new(52.3, off, z), Point3::new(67.9, off + 0.21, z))) {
                    missed.push((w, off, z));
                }
            }
            assert!(!held(bar(), &cuts, (Point3::new(52.3, off, 50.001), Point3::new(67.9, off + 0.21, 50.001))), "over the bar: {w} mm, {off}");
        }
    }
    assert!(missed.is_empty(), "{} of 480 rapids through a core pass, first {:?}", missed.len(), missed.first());
}

/// The core stands in the metal beside the outline, at the widest line.
#[test]
fn a_thin_core_beside_the_outline_is_held() {
    let mut missed = Vec::new();
    for w in [0.08, 0.12, 0.2] {
        // Slots along Y, from the outside to Y40, that leave a web at X60.
        let cuts: Vec<_> = (0..4)
            .flat_map(|k| [-1.0, 1.0].map(|s| 60.0 + s * (R + w / 2.0 + f64::from(k) * 5.0)))
            .map(|x| (Point3::new(x, 60.0, -8.0), Point3::new(x, 40.0, -8.0)))
            .collect();
        for k in 0..40 {
            // Along the bar, 0.1 mm in it, and never in the outline.
            let from = 45.0 + f64::from(k) * 0.017;
            let way = |y: f64| (Point3::new(from, y, -5.0), Point3::new(75.0, y, -5.0));
            if !held(bar(), &cuts, way(50.0 + R - 0.1)) {
                missed.push((w, from));
            }
            assert!(!held(bar(), &cuts, way(50.0 + R + 0.02)), "beside the bar: {w} mm, from {from}");
        }
    }
    assert!(missed.is_empty(), "{} of 120 rapids through a web pass, first {:?}", missed.len(), missed.first());
}

/// Slots across the top of the bar at Z47 that leave a web of `w` at X60.
fn web_on_top(w: f64) -> Vec<(Point3, Point3)> {
    (0..3)
        .flat_map(|k| [-1.0, 1.0].map(|side| 60.0 + side * (R + w / 2.0 + f64::from(k) * 5.0)))
        .map(|x| (Point3::new(x, -20.0, 47.0), Point3::new(x, 20.0, 47.0)))
        .collect()
}

/// A tool axis that leans by `deg` to the side `yaw`, seen from +Z.
fn lean(deg: f64, yaw: f64) -> Option<[f64; 3]> {
    let ((s, c), (sy, cy)) = (deg.to_radians().sin_cos(), yaw.to_radians().sin_cos());
    Some([s * cy, s * sy, c])
}

/// The posed re-read knows the mesh of the bar only, so it cleared this rapid
/// (review 6529902945 of the PR for #9421).
#[test]
fn a_posed_rapid_keeps_the_finding_of_the_true_bar() {
    let way = (Point3::new(52.3, -2.6, 49.77), Point3::new(67.9, -2.39, 49.77));
    let cuts = web_on_top(0.08);
    assert!(held(bar(), &cuts, way), "upright control");
    for turn in [Turn::Along, Turn::Before] {
        assert!(held_as(bar(), &cuts, way, lean(30.0, 90.0), turn), "the posed rapid, turned {turn:?}");
    }
}

/// The tip goes through the web at each lean, so each rapid is held.
#[test]
fn a_thin_web_is_held_at_each_lean_of_the_tool() {
    let mut missed = Vec::new();
    for w in [0.08, 0.2] {
        let cuts = web_on_top(w);
        for deg in [5.0, 30.0, 60.0] {
            for yaw in [0.0, 90.0, 200.0, 270.0] {
                for k in 0..4 {
                    let off = -2.6 + f64::from(k) * 1.31;
                    let way = (Point3::new(52.3, off, 49.77), Point3::new(67.9, off + 0.21, 49.77));
                    for turn in [Turn::Along, Turn::Before] {
                        if !held_as(bar(), &cuts, way, lean(deg, yaw), turn) {
                            missed.push((w, deg, yaw, off, turn));
                        }
                    }
                }
            }
        }
    }
    assert!(missed.is_empty(), "{} of 192 posed rapids through a web pass, first {:?}", missed.len(), missed.first());
}

/// The upright reading holds each of these ways. The tool that leans off the metal
/// is in air, and the one that leans over it is not.
#[test]
fn a_posed_rapid_is_held_only_where_the_tool_meets_the_bar() {
    let slot: Vec<_> = [-5.0, 0.0, 5.0].map(|y| (Point3::new(-10.0, y, 47.0), Point3::new(130.0, y, 47.0))).to_vec();
    let along = |y: f64, z: f64| (Point3::new(-10.0, y, z), Point3::new(130.0, y, z));
    // Name, cuts, way, the side that is off the metal, the held control.
    let rows = [
        ("beside the widest line", &[][..], along(52.9, -5.0), 90.0, 270.0),
        // The low side of the tip is 1.5 under its centre, so it stays over the floor at Z47.
        ("at the wall of a slot in the top", &slot[..], along(5.2, 48.8), 270.0, 90.0),
    ];
    for (name, cuts, way, off, over) in rows {
        assert!(held(bar(), cuts, way), "{name}: upright");
        assert!(!held_as(bar(), cuts, way, lean(30.0, off), Turn::Before), "{name}: the tool leans off the metal");
        assert!(held_as(bar(), cuts, way, lean(30.0, over), Turn::Before), "{name}: the tool leans over it");
    }
    let under = along(51.0, -20.0);
    assert!(held(bar(), &[], under), "under the widest line: upright");
    assert!(!held_as(bar(), &[], under, lean(30.0, 90.0), Turn::Before), "the air under the side of the bar is air");
    // A tool that turns along the way is still upright at the end of the bar. The first move of a path has
    // no pose before it, so an upright one in the air comes first.
    let air = [(Point3::new(-20.0, 200.0, 90.0), Point3::new(-10.0, 200.0, 90.0))];
    assert!(held_as(bar(), &air, under, lean(30.0, 90.0), Turn::Along), "the turn along the rapid");
}

/// The flank of a leaning tool cuts along X on the side of the bar, 0.3 mm deep, and
/// the rapid leaves along the tool. So its tip goes in over what an upright tool would leave:
/// only the flank took that. `deeper` moves the start of the rapid into the
/// bar, and `past` moves it along the bar from the end of the cut.
fn leaves_a_flank_cut(cut: bool, deeper: f64, past: f64) -> bool {
    // Three degrees off the upright: the axis stays out of the outline up to its top. In the
    // corner between the outline and the round, the older read of the axis holds the rapid.
    let (s, c) = 87.0_f64.to_radians().sin_cos();
    let lean = Some([0.0, -c, s]);
    // The tip, 5 mm down the axis from the contact, with the axis `out` from that of the bar.
    let tip = |x: f64, out: f64| Point3::new(x, out * s + 5.0 * c, out * c - 5.0 * s);
    let out = 50.0 - 0.3 + R;
    let kind = if cut { MoveKind::Feed } else { MoveKind::Rapid };
    let far = 20.0;
    let mut moves = vec![Move { axis: lean, ..Move::new(MoveKind::Rapid, tip(29.0, out + far), tip(30.0, out + far), None) }];
    // With no cut the tool goes along the bar in the air.
    let off = if cut { 0.0 } else { far };
    moves.push(Move { axis: lean, ..Move::new(kind, tip(30.0, out + off), tip(80.0, out + off), cut.then_some(500.0)) });
    let start = tip(80.0 + past, out - deeper);
    let end = Point3::new(start.x, start.y - far * c, start.z + far * s);
    moves.push(Move { axis: lean, ..Move::new(MoveKind::Rapid, start, end, None) });
    held_at(bar(), moves, 2, true)
}

/// The rest model has the cuts of an upright tool, so what the flank took stands in it.
#[test]
fn a_rapid_that_leaves_the_cut_of_a_leaning_tool_is_clean() {
    assert!(!leaves_a_flank_cut(true, 0.0, 0.0), "the metal is gone");
    assert!(!leaves_a_flank_cut(true, 0.0, -20.0), "from the middle of the cut");
    assert!(leaves_a_flank_cut(false, 0.0, 0.0), "no cut took it");
    assert!(leaves_a_flank_cut(true, 0.1, 0.0), "deeper than the cut");
    assert!(leaves_a_flank_cut(true, 0.0, 20.0), "past the end of the cut");
}

/// The second read holds no rapid over cut ground, and it ends within its limit of
/// squares: along the bar, past its ends, on a bar that leans, and at the seams.
#[test]
fn a_clean_rapid_stays_clean() {
    let floor: Vec<_> = (-4..=4).map(|k| (Point3::new(-10.0, f64::from(k) * 5.0, 47.0), Point3::new(130.0, f64::from(k) * 5.0, 47.0))).collect();
    for (y, z) in [(0.0, 49.9), (3.7, 49.0), (12.4, 47.5), (-12.4, 49.77)] {
        assert!(!held(bar(), &floor, (Point3::new(-10.0, y, z), Point3::new(130.0, y, z))), "over the cut floor at Y{y} Z{z}");
    }
    let touch = [((-20.0, 53.0, -5.0), (140.0, 53.0, -5.0)), ((60.0, -80.0, 50.0), (60.0, 80.0, 50.0)), ((-3.0, -90.0, 0.0), (-3.0, 90.0, 0.0)), ((123.0, -90.0, 0.0), (123.0, 90.0, 0.0))];
    let p = |(x, y, z)| Point3::new(x, y, z);
    for (a, b) in touch {
        assert!(!held(bar(), &[], (p(a), p(b))), "it touches the bar only: {a:?}");
    }
    // The bar goes up by 30 degrees. A rapid past its low end and over it is in air.
    let up = RoundBar { start: Point3::new(300.0, 0.0, 0.0), axis: Point3::new(0.75_f64.sqrt(), 0.0, 0.5), ..bar() };
    let low = 300.0 - 25.0 - R - 0.02;
    assert!(!held(up, &[], (Point3::new(low, -90.0, -20.0), Point3::new(low, 90.0, -20.0))), "past the low end");
    assert!(held(up, &[], (Point3::new(low + 1.0, -90.0, -20.0), Point3::new(low + 1.0, 90.0, -20.0))), "in the low end");
}

/// The bound that drops a square is never under the metal in it, on each bar.
#[test]
fn the_bound_of_a_square_holds_the_metal_in_it() {
    let mut seen = 0;
    for lean in [0.0_f64, 0.3, 20.0, 60.0, 89.0] {
        for yaw in [0.0_f64, 33.0, 250.0] {
            let (up, flat) = lean.to_radians().sin_cos();
            let (s, c) = yaw.to_radians().sin_cos();
            let bar = RoundBar { start: Point3::new(5.0, -3.0, 40.0), axis: Point3::new(flat * c, flat * s, up), length: 120.0, radius: 50.0, sides: 32 };
            let (lo, hi) = bar.shadow();
            for k in 0..1600 {
                let q = Point2::new(5.0 + f64::from(k % 40) * 9.3 - 186.0, -3.0 + f64::from(k / 40) * 9.7 - 194.0);
                let Some(top) = bar.top_at(q) else { continue };
                assert!((lo.x..=hi.x).contains(&q.x) && (lo.y..=hi.y).contains(&q.y), "{bar:?}: {q:?} is out of the shadow");
                for (r, turn) in [(0.02, 0.4_f64), (3.0, 2.1), (3.0, 5.0), (40.0, 3.3)] {
                    let near = Point2::new(q.x + r * turn.cos(), q.y + r * turn.sin());
                    let bound = bar.top_near(near, r + 1e-9);
                    assert!(bound.is_some_and(|b| b >= top - 1e-9), "{bar:?}: {bound:?} about {near:?}, {top} at {q:?}");
                    seen += 1;
                }
            }
        }
    }
    assert!(seen > 5000, "{seen} squares");
}

/// The low side of a leaning tip is under its centre: at 60 degrees by 2.6 mm. The rapid goes along a floor in the
/// top of the bar at Z49.8, and metal stands to the bar's top on the other side of it, so the upright tool is
/// held. The leaning one is clear of that metal, but not of each floor.
#[test]
fn the_low_side_of_a_leaning_tip_is_read_over_a_cut_floor() {
    for (floor, hit) in [(49.7, true), (49.5, true), (48.0, true), (47.3, true), (47.1, false), (46.0, false)] {
        // From Y-1.5 on.
        let cuts: Vec<_> = (0..4).map(|k| 1.5 + 5.0 * f64::from(k)).map(|y| (Point3::new(-10.0, y, floor), Point3::new(130.0, y, floor))).collect();
        let way = (Point3::new(50.0, 0.0, 49.8), Point3::new(70.0, 0.0, 49.8));
        assert!(held(bar(), &cuts, way), "floor {floor}: upright");
        assert_eq!(held_as(bar(), &cuts, way, lean(60.0, 90.0), Turn::Before), hit, "floor {floor}: the low side is at Z47.2");
    }
}

/// A leaning tool cuts 110 mm along the top of the bar, over its mesh and with a small slope, and goes back the same
/// way. A way that is 0.05 mm deeper, or that goes on past the start of the cut, is not in it.
#[test]
fn a_long_rapid_back_along_its_own_leaning_cut_is_clean() {
    let axis = lean(10.0, 90.0);
    for (z0, z1) in [(49.77, 49.9), (49.9, 49.77), (49.85, 49.85)] {
        let p = |x: f64, down: f64| Point3::new(x, 0.0, z0 + (z1 - z0) * (x - 5.0) / 110.0 - down);
        for (down, end, hit) in [(0.0, 5.0, false), (0.0, 30.0, false), (0.05, 5.0, true), (0.0, 2.0, true)] {
            let moves = vec![
                Move { axis, ..Move::new(MoveKind::Rapid, Point3::new(4.0, 0.0, 90.0), Point3::new(5.0, 0.0, 90.0), None) },
                Move { axis, ..Move::new(MoveKind::Feed, p(5.0, 0.0), p(115.0, 0.0), Some(500.0)) },
                Move { axis, ..Move::new(MoveKind::Rapid, p(115.0, down), p(end, down), None) },
            ];
            for ball in [None, Some((|t| Cutter { corner_r: R, ..Cutter::flat(t) }) as fn(&ToolGeom) -> Cutter)] {
                let is = held_with(bar(), moves.clone(), 2, true, ball);
                assert_eq!(is, hit, "Z{z0} to Z{z1}, back {down} mm deeper to X{end}, ball {}", ball.is_some());
            }
        }
    }
}

/// The shank took nothing on the way there, and a cut at a different lean did not take what the low side of this one
/// meets. So neither gives the way back.
#[test]
fn a_rapid_back_along_its_cut_is_held_for_its_shank_and_for_a_new_lean() {
    let p = |x: f64| Point3::new(x, 0.0, 49.77 + 0.13 * (x - 5.0) / 110.0);
    let over = |x: f64| Point3::new(x, 0.0, 90.0);
    let back = |cut: Option<[f64; 3]>, rapid: Option<[f64; 3]>, flute_len: f64| {
        let moves = vec![
            Move { axis: cut, ..Move::new(MoveKind::Rapid, over(4.0), over(5.0), None) },
            Move { axis: cut, ..Move::new(MoveKind::Feed, p(5.0), p(115.0), Some(500.0)) },
            Move { axis: cut, ..Move::new(MoveKind::Rapid, p(115.0), over(115.0), None) },
            Move { axis: rapid, ..Move::new(MoveKind::Rapid, over(115.0), over(116.0), None) },
            Move { axis: rapid, ..Move::new(MoveKind::Rapid, over(116.0), over(115.0), None) },
            Move { axis: rapid, ..Move::new(MoveKind::Feed, over(115.0), p(115.0), Some(500.0)) },
            Move { axis: rapid, ..Move::new(MoveKind::Rapid, p(115.0), p(5.0), None) },
        ];
        held_by(bar(), moves, 6, true, flute_len, None)
    };
    let (small, large) = (lean(10.0, 90.0), lean(30.0, 90.0));
    assert!(!back(small, small, 400.0), "the same way at the same lean");
    assert!(back(small, small, 0.05), "a flute of 0.05 mm");
    assert!(back(small, large, 400.0), "a cut at 10 degrees, back at 30");
}

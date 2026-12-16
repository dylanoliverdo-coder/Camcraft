//! #5181: an open U notch a little wider than the tool. The notch is
//! 3.5 mm wide with an R1.75 round end, reaches 2.7 mm into a 30 x 20 x
//! 10 block from its +Y edge, and has its floor at Z 3.5. A 3 mm end
//! mill fits with 0.25 mm on each side, so 2D Pocket and 3D Pocket on
//! the recognised floor cut it: the tool enters past the open edge and
//! the floor is cleared up to the round end, with no gouge. The centre
//! passes the open edge by half a radius at most (#5185's open-edge law,
//! for 3D on its picked faces too). A notch narrower than the tool is
//! refused by name.
//!
//! Provenance: our own fixture (`pocket_support::open_notch_block`); no
//! vendor material consulted.

use super::*;
use camcraft_app::operation::{self, retype_params};
use camcraft_app::schema::{Location, Operation};

const TOOL: &str = "EM-0300-2FL";
const FLOOR: f64 = 3.5;

/// The notch block in a stock box of its own size, the 3 mm tool, and
/// the one recognised feature.
fn notch_world(w: f64) -> (World, Pocket) {
    notch_world_at(w, 2.7)
}

/// The same, with the notch reaching `reach` mm into the block.
fn notch_world_at(w: f64, reach: f64) -> (World, Pocket) {
    let (world, mut h) = world_with(pocket_support::open_notch_block(w, reach, FLOOR, 10.0, 16));
    let loc = Location { pos: Point3::new(0.0, 0.0, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 30.0, dy: 20.0, dz: 10.0 }, loc).expect("stock"));
    let t = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, t).expect("tool"));
    let p = only(&world);
    (world, p)
}

/// The op `detect_pockets {create}` makes for `p`, as `kind`.
fn notch_op(world: &World, p: &Pocket, kind: OpType) -> Operation {
    let plan = recognize::plan_operation(world, p, TOOL, None).expect("a plan");
    let params = if kind == OpType::Pocket { plan.params } else { retype_params(&plan.params, kind as usize) };
    Operation {
        tool: TOOL.into(),
        src: plan.src,
        params,
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    }
}

/// The moves, the warnings and the notes of the path (#5181: a result
/// the user sees keeps every diagnostic), or the refusal.
type Cut = (Vec<camcraft_app::cl::Move>, Vec<Warning>, Vec<String>);

fn cut(world: &World, o: &Operation) -> Result<Cut, String> {
    operation::generate(world, o, "").map(|(t, w)| (t.moves, w, t.notes)).map_err(|e| e.to_string())
}

#[test]
fn the_notch_reads_as_one_open_pocket_with_one_open_span() {
    let (_w, p) = notch_world(3.5);
    assert_eq!(p.kind, PocketKind::Open, "{p:?}");
    assert_eq!(p.open_spans.len(), 1, "{p:?}");
    assert_eq!(p.islands, 0);
    let r = p.min_corner_radius.expect("the round end");
    assert!((r - 1.75).abs() < 0.05, "{r}");
    assert!((p.floor_z - FLOOR).abs() < EPS, "{p:?}");
}

#[test]
fn an_open_notch_wider_than_the_tool_is_cut_by_2d_and_3d_pocket() {
    let (world, p) = notch_world(3.5);
    for kind in [OpType::Pocket, OpType::Pocket3D] {
        let o = notch_op(&world, &p, kind);
        let (moves, warnings, _notes) = cut(&world, &o).unwrap_or_else(|e| panic!("{kind:?}: the 3 mm tool fits the 3.5 mm notch: {e}"));
        let bad: Vec<_> = warnings
            .iter()
            .filter(|w| matches!(w, Warning::Gouge { .. } | Warning::ShankHit { part: true, .. } | Warning::SweepHit { part: true, .. } | Warning::RapidInPart { .. }))
            .collect();
        assert!(bad.is_empty(), "{kind:?}: {bad:?}");
        let feeds: Vec<_> = moves.iter().filter(|m| m.kind != MoveKind::Rapid).collect();
        let floor: Vec<_> = feeds.iter().filter(|m| (m.to.z - FLOOR).abs() < 1e-6).collect();
        assert!(!floor.is_empty(), "{kind:?}: a pass on the floor");
        // The centre keeps 0.25 mm off each side wall inside the notch.
        // Past the mouth (Y 10) the nearest material is the end of a side
        // wall, (+-1.75, 10): the centre keeps the radius off it, and it
        // passes the mouth by half the radius at most (the #5185 open-edge
        // law of 2D Pocket).
        for m in feeds.iter().filter(|m| m.to.z < 10.0 - 1e-6) {
            let ok = if m.to.y <= 10.0 { m.to.x.abs() <= 0.25 + 1e-3 } else { (1.75 - m.to.x.abs()).max(0.0).hypot(m.to.y - 10.0) >= 1.5 - 1e-3 && m.to.y <= 10.75 + 1e-2 };
            assert!(ok, "{kind:?}: off the side walls: {m:?}");
        }
        // ... and off the round end (centre Y 9.05, radius 1.75 - 1.5).
        let end = |m: &&&camcraft_app::cl::Move| m.to.x.hypot(m.to.y - 9.05);
        assert!(floor.iter().all(|m| m.to.y >= 9.05 || end(m) <= 0.25 + 1e-3), "{kind:?}: off the round end");
        // The floor is cleared from the round end out to the open edge.
        let lo = floor.iter().map(|m| m.to.y).fold(f64::INFINITY, f64::min);
        let hi = floor.iter().map(|m| m.to.y).fold(f64::NEG_INFINITY, f64::max);
        // The centre's deepest point is Y 8.8 (9.05 - 0.25), a little
        // short of it on the arc's chords.
        assert!(lo <= 8.85, "{kind:?}: reaches the round end: {lo}");
        // 3D stops `OPEN_SLACK` (0.01 mm) inside an open edge (#1749).
        assert!(hi >= 10.0 - 0.011, "{kind:?}: reaches the open edge: {hi}");
        // 2D: the centre passes the open edge (#5185).
        assert!(kind != OpType::Pocket || hi >= 10.0, "{kind:?}: passes the open edge: {hi}");
    }
}

/// A 2.8 mm notch: the 3 mm tool cannot enter it. Past the mouth the
/// open-edge law (#5185) leaves the centre a little room in the air, so
/// without a rule the op would cut the mouth from outside and leave the
/// rest of the notch with no word. Both 2D and 3D Pocket refuse it by
/// name instead: no path, and the refusal gives the notch's width and
/// the tool's diameter (#5181 "Done means", the maintainer's decision on
/// PR #5293).
#[test]
fn an_open_notch_narrower_than_the_tool_is_refused_by_name() {
    let (world, p) = notch_world(2.8);
    for kind in [OpType::Pocket, OpType::Pocket3D] {
        match cut(&world, &notch_op(&world, &p, kind)) {
            Ok((moves, warnings, notes)) => {
                panic!("{kind:?}: a notch the tool cannot enter is refused, not cut from its mouth: {} moves, warnings {warnings:?}, notes {notes:?}", moves.len())
            }
            Err(e) => {
                assert!(e.contains("open notch"), "{kind:?}: the refusal names the notch: {e}");
                assert!(e.contains("narrower than the 3.000 mm tool"), "{kind:?}: and the tool: {e}");
                // The notch's width, read back by bisection on the
                // chorded offsets: 2.8 mm, said to 0.1 mm (2.7 here).
                let w = e.split(" mm wide").next().and_then(|s| s.rsplit(' ').next()).and_then(|s| s.parse::<f64>().ok());
                assert!(w.is_some_and(|w| (2.6..=2.8).contains(&w)), "{kind:?}: the notch width: {e}");
            }
        }
    }
}

/// A 2.8 mm notch only 1.6 or 1.45 mm deep (the audit of PR #5293 on
/// head abebc2a23): from the mouth the 3 mm tool reaches Y 9.06, so
/// 0.66 or 0.51 mm of the notch's floor stays uncut on its centre line.
/// That rest is shallower than the depth law of the long notch, and the
/// op cut it with no word. Both 2D and 3D Pocket refuse it by name too
/// (the maintainer's line: rest in a notch narrower than the tool is
/// never silent).
#[test]
fn a_short_open_notch_narrower_than_the_tool_is_refused_by_name() {
    for (w, reach) in [(2.8, 1.6), (2.8, 1.45), (2.9, 1.6), (2.7, 1.6)] {
        let (world, p) = notch_world_at(w, reach);
        for kind in [OpType::Pocket, OpType::Pocket3D] {
            match cut(&world, &notch_op(&world, &p, kind)) {
                Ok((moves, warnings, notes)) => {
                    panic!("{kind:?} {w} x {reach}: the rest of a notch the tool cannot enter is never left silently: {} moves, warnings {warnings:?}, notes {notes:?}", moves.len())
                }
                Err(e) => {
                    assert!(e.contains("open notch"), "{kind:?} {w} x {reach}: the refusal names the notch: {e}");
                    assert!(e.contains("narrower than the 3.000 mm tool"), "{kind:?} {w} x {reach}: and the tool: {e}");
                    // The width said is the notch's own, to 0.1 mm or
                    // so (the review of PR #5293 on head 552a108e6).
                    let said = e.split(" mm wide").next().and_then(|s| s.rsplit(' ').next()).and_then(|s| s.parse::<f64>().ok());
                    assert!(said.is_some_and(|s| (w - 0.2..=w + 0.05).contains(&s)), "{kind:?} {w} x {reach}: the notch width: {e}");
                }
            }
        }
    }
}

/// Short notches a little wider than the 3 mm tool (the review of PR
/// #5293 on head 552a108e6): the tool enters, so 2D and 3D Pocket cut
/// them with no refusal, no error and no warning. The tool's cusps at
/// the mouth corners and the chords of the round end are not the end of
/// a notch the tool cannot enter, and a rest piece that touches itself
/// (3.3 x 2.0) is no error.
#[test]
fn a_short_open_notch_a_little_wider_than_the_tool_is_cut() {
    for (w, reach) in [(3.1, 1.6), (3.1, 1.7), (3.5, 1.8), (3.5, 1.9), (3.3, 2.0), (3.3, 1.7), (3.3, 1.8), (3.5, 2.0), (3.5, 2.7)] {
        let (world, p) = notch_world_at(w, reach);
        for kind in [OpType::Pocket, OpType::Pocket3D] {
            let (moves, warnings, _notes) = cut(&world, &notch_op(&world, &p, kind)).unwrap_or_else(|e| panic!("{kind:?} {w} x {reach}: the 3 mm tool fits: {e}"));
            if kind == OpType::Pocket {
                // 2D Pocket plunges at the mouth, where about a third of
                // the tool's width meets uncut notch stock (#6196, #5730,
                // #6255). The advisory dive warning is correct: exactly
                // one, move 2, one dive, and no other warning.
                assert_eq!(warnings.len(), 1, "{kind:?} {w} x {reach}: {warnings:?}");
                assert!(matches!(warnings[0], Warning::StandInDive { at: 2, dives: 1 }), "{kind:?} {w} x {reach}: {warnings:?}");
            } else {
                assert!(warnings.is_empty(), "{kind:?} {w} x {reach}: {warnings:?}");
            }
            assert!(moves.iter().any(|m| m.kind != MoveKind::Rapid && (m.to.z - FLOOR).abs() < 1e-6), "{kind:?} {w} x {reach}: a pass on the floor");
        }
    }
}

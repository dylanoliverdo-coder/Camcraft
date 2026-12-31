//! #4895 step a1, law `helix_entry`: the exact helix of the entry stage and
//! its flat circle on the controls 1, 2 and 4 of the K0 revision 3 design
//! (`docs/design/path-kernel-k0-rev3.md` 4.4 and 6), with the start and end
//! angles that the maintainer measured on his reference programs
//! (`docs/decisions/4895-a1-exact-helix.md`), and the refusals by name.
//!
//! Units: the plan depth 0 is the floor of the level; the stock top is 4
//! above it (depth 4), so the setup Z is `depth - 4`.

use super::common::{curve, square_region, tool};
use camcraft_pathkernel::entry::{
    ArcChoice, BAD_MATERIAL_CHOICE, Entry, EntryArc, EntryChoice, EntryKind, EntryPlanner, EntryStage, ExactHelix,
    HELIX_CORE, HELIX_GEOMETRY, HELIX_NO_ROOM, HELIX_SLOPE, HELIX_TOO_LONG, Heights, MaterialChoice, Proof,
};
use camcraft_pathkernel::guide::{Curve, Family};
use camcraft_pathkernel::plan::Cut;
use camcraft_pathkernel::{Bounds, KernelRegion, PlanePoint, MaterialSide, Point2, Region, Selection, ToolShape, Verdict, WorkPlane, region};
use std::f64::consts::PI;

/// The depth of the controls: the floor is 4 below the stock top.
const DEPTH: f64 = 4.0;
/// The clearance above the stock top of the controls.
const CLEAR: f64 = 0.3;
/// The tolerance of the helix angle (degrees, design 4.4).
const ANGLE_TOL: f64 = 0.01;
/// The fit tolerance of the design (4.6).
const FIT: f64 = 0.005;

fn p(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn circle(c: Point2, r: f64) -> Vec<Point2> {
    (0..720).map(|i| f64::from(i) * PI / 360.0).map(|a| p(c.x + r * a.cos(), c.y + r * a.sin())).collect()
}

/// The pocket `outer` with the islands `holes`: tool D8, leave 0.2.
fn pocket(outer: Vec<Point2>, holes: Vec<Vec<Point2>>) -> KernelRegion {
    pocket_with(outer, holes, Region::empty(), tool(4.0, false))
}

/// [`pocket`] with the keep-out `keep` and the tool `t`.
fn pocket_with(outer: Vec<Point2>, holes: Vec<Vec<Point2>>, keep: Region, t: ToolShape) -> KernelRegion {
    let bounds = Bounds::new(Some(square_region(-60.0, -60.0, 120.0)), keep, 0.0, -10.0).unwrap();
    let sel = Selection::face(outer, holes).unwrap();
    region(&sel, MaterialSide::Inside, &bounds, WorkPlane::setup_xy(-DEPTH).unwrap(), t, 0.2).unwrap()
}

fn control1() -> KernelRegion {
    pocket(circle(p(0.0, 0.0), 25.0), vec![])
}

fn control2() -> KernelRegion {
    let t = [(-15.0, -50.0), (15.0, -50.0), (15.0, 20.0), (50.0, 20.0), (50.0, 50.0), (-50.0, 50.0), (-50.0, 20.0), (-15.0, 20.0)];
    pocket(t.iter().map(|&(x, y)| p(x, y)).collect(), vec![])
}

fn control4() -> KernelRegion {
    pocket(circle(p(0.0, 0.0), 50.0), vec![circle(p(0.0, 5.0), 15.0)])
}

/// The stage of the controls: stock top at depth 4, clearance 0.3, chords
/// within the fit tolerance.
fn stage() -> EntryStage {
    EntryStage::new(Heights::new(DEPTH, CLEAR, 10.0).unwrap(), ArcChoice::new(5.0, 90.0).unwrap(), FIT).unwrap()
}

/// The typed helix: D6 at 3.0 degrees.
fn helix_d6() -> EntryChoice {
    EntryChoice::new(EntryKind::Helix, 1.0, vec![]).unwrap().with_material(MaterialChoice::new(3.0, Some(3.0)).unwrap())
}

/// The first cut: from `at` along `dir`, on the floor (the spiral start of
/// the control leaves it with this tangent).
fn first_cut(at: Point2, dir: (f64, f64)) -> Cut {
    Cut::new(curve(&[(at.x, at.y), (at.x + 5.0 * dir.0, at.y + 5.0 * dir.1)], false, 0, Family::Row), None).unwrap()
}

fn plan(r: &KernelRegion, cut: &Cut, e: &EntryChoice) -> Result<Entry, &'static str> {
    let s: &dyn EntryPlanner = &stage();
    match s.entry(cut, r, &Region::empty(), e).map_err(|e| e.reason())? {
        Verdict::Done { out, fallbacks, .. } => {
            assert!(fallbacks.is_empty(), "the asked helix is flown, with no fallback: {fallbacks:?}");
            Ok(out)
        }
        other => panic!("the entry stage gives only done verdicts: {other:?}"),
    }
}

/// The angle in degrees, in [0, 360).
fn deg(a: f64) -> f64 {
    a.to_degrees().rem_euclid(360.0)
}

fn near(a: Point2, b: Point2, tol: f64) -> bool {
    (a.x - b.x).hypot(a.y - b.y) <= tol
}

/// The pitch of D6 at 3 degrees (decision `4895-helix-half-turns`).
fn pitch() -> f64 {
    PI * 6.0 * 3.0_f64.to_radians().tan()
}

/// The checks of each control: 9 half-turns of G3 at exactly 3 degrees,
/// from Z+0.4454 to exactly the floor, then a flat circle of two whole half
/// arcs S, S + 180, S (no shorter last half-turn), arcs only, fit within
/// 0.005. `centre` and the angles are the measured values.
fn check_control(e: &Entry, centre: Point2, start_deg: f64, end_deg: f64) {
    assert_eq!(e.kind(), EntryKind::Helix);
    assert!(matches!(e.proof(), Proof::IntoMaterial { angle_or_pitch, .. } if angle_or_pitch.get() == 3.0), "the proof carries the typed angle");
    let arcs = e.arcs();
    assert_eq!(arcs.len(), 9 + 2, "9 helical half arcs, then the flat circle of two half arcs");
    let (helix, flat) = arcs.split_at(9);
    for a in arcs {
        assert!(near(a.centre(), centre, 1e-9) && (a.radius() - 3.0).abs() < 1e-12, "one centre and radius 3: {a:?}");
        assert_eq!(a.sweep(), PI, "a whole counter-clockwise half arc (G3): {a:?}");
    }
    // The angle is exact: never rounded to fit.
    for a in helix {
        assert!((a.descent_angle() - 3.0).abs() < 1e-9, "angle {}", a.descent_angle());
        assert!((a.start_depth() - a.end_depth() - pitch() / 2.0).abs() < 1e-12, "uniform half pitch");
    }
    // The start: n * p / 2 above the floor, Z+0.4454 in the setup.
    let z_start = 9.0 * pitch() / 2.0;
    assert!((helix[0].start_depth() - z_start).abs() < 1e-12);
    assert!((helix[0].start_depth() - DEPTH - 0.4454).abs() < 5e-5, "start Z+0.4454: {}", helix[0].start_depth() - DEPTH);
    assert!(helix[0].start_depth() >= DEPTH + CLEAR && helix[0].start_depth() < DEPTH + CLEAR + pitch() / 2.0);
    assert!((deg(helix[0].start_angle()) - start_deg).abs() < 1e-9, "start angle {}", deg(helix[0].start_angle()));
    // The end: exactly the floor, at the measured end angle S.
    assert_eq!(helix[8].end_depth(), 0.0, "the helix ends exactly at the floor");
    assert!((deg(helix[8].start_angle() + helix[8].sweep()) - end_deg).abs() < 1e-9);
    // The flat circle: S -> S + 180 -> S, on the floor, closed.
    assert!(flat.iter().all(|a| a.start_depth() == 0.0 && a.end_depth() == 0.0));
    assert!((deg(flat[0].start_angle()) - end_deg).abs() < 1e-9 && (deg(flat[1].start_angle()) - (end_deg + 180.0) % 360.0).abs() < 1e-9);
    assert!(near(flat[1].point(1.0).0, flat[0].point(0.0).0, 1e-9), "the flat circle closes");
    // The moves: the approach above the helix start, the descent ends on the
    // cut start at the floor, the lead (the flat circle) ends there too.
    let at = |a: &EntryArc, t: f64| a.point(t).0;
    assert!(near(e.approach()[0].at(), at(&helix[0], 0.0), 1e-9) && (e.approach()[0].depth() - z_start).abs() < 1e-12);
    let end = e.descent().last().unwrap();
    assert!(near(end.at(), at(&helix[8], 1.0), 1e-9) && end.depth() == 0.0);
    let lead = e.lead().unwrap().pts();
    assert!(lead.first().unwrap().near(end) && lead.last().unwrap().near(end) && lead.iter().all(|q| q.depth() == 0.0));
    // Fit: each sampled move is within 0.005 of the arcs (vertex on the
    // circle, chord sag at most the fit tolerance).
    let moves: Vec<_> = e.approach().iter().chain(e.descent()).chain(lead).collect();
    for w in moves.windows(2) {
        for q in [w[0].at(), w[1].at()] {
            assert!(((q.x - centre.x).hypot(q.y - centre.y) - 3.0).abs() < 1e-9, "a vertex off the circle: {q:?}");
        }
        let m = p(0.5 * (w[0].at().x + w[1].at().x), 0.5 * (w[0].at().y + w[1].at().y));
        assert!(3.0 - (m.x - centre.x).hypot(m.y - centre.y) <= FIT + 1e-12, "a chord off the arc by more than {FIT}");
    }
}

#[test]
fn helix_entry_control_1_round_pocket() {
    // Measured: centre (0, 0), start 180 deg at (-3, 0), end 0 deg at (3, 0).
    let e = plan(&control1(), &first_cut(p(3.0, 0.0), (0.0, 1.0)), &helix_d6()).unwrap();
    check_control(&e, p(0.0, 0.0), 180.0, 0.0);
    assert!(near(e.approach()[0].at(), p(-3.0, 0.0), 1e-9));
}

#[test]
fn helix_entry_control_2_t_pocket() {
    // Measured: centre (0, 28), start 270 deg at (0, 25), end 90 deg at (0, 31).
    let e = plan(&control2(), &first_cut(p(0.0, 31.0), (-1.0, 0.0)), &helix_d6()).unwrap();
    check_control(&e, p(0.0, 28.0), 270.0, 90.0);
    assert!(near(e.approach()[0].at(), p(0.0, 25.0), 1e-9));
}

#[test]
fn helix_entry_control_4_round_pocket_with_island() {
    // S of the design (6.4) is where the helix ends and the first cut
    // starts. The angle of S about the helix centre is a pick that the
    // measured table does not give for control 4: 0 degrees here (the cut
    // leaves S along +Y), so the centre is 3 to the -X side of S. The pins
    // that do not depend on it: 9 half-turns, 3 degrees, Z+0.4454 to the
    // floor, the flat circle of two half arcs back to S.
    let s = p(29.1395, -11.8237);
    let e = plan(&control4(), &first_cut(s, (0.0, 1.0)), &helix_d6()).unwrap();
    check_control(&e, p(s.x - 3.0, s.y), 180.0, 0.0);
    assert!(near(e.descent().last().unwrap().at(), s, 1e-12), "the helix ends at S");
    let lead = e.lead().unwrap().pts();
    assert!(near(lead[0].at(), s, 1e-12) && near(lead.last().unwrap().at(), s, 1e-12), "the flat circle starts and ends at S");
}

#[test]
fn a_helix_that_does_not_fit_is_refused_by_name_never_a_smaller_one_or_a_ramp() {
    // A 6.4 wide slot for a D6 tool: the helix disc has no room.
    let bounds = Bounds::new(Some(square_region(-10.0, -10.0, 80.0)), Region::empty(), 0.0, -5.0).unwrap();
    let sel = Selection::face(vec![p(0.0, 0.0), p(40.0, 0.0), p(40.0, 6.4), p(0.0, 6.4)], vec![]).unwrap();
    for plunges in [false, true] {
        let r = region(&sel, MaterialSide::Inside, &bounds, WorkPlane::setup_xy(0.0).unwrap(), tool(3.0, plunges), 0.0).unwrap();
        let cut = first_cut(p(5.0, 3.2), (1.0, 0.0));
        for angle in [3.0, 0.01] {
            let asked = EntryChoice::new(EntryKind::Helix, 1.0, vec![]).unwrap().with_material(MaterialChoice::new(angle, None).unwrap());
            assert_eq!(plan(&r, &cut, &asked).unwrap_err(), HELIX_NO_ROOM, "plunges {plunges}, angle {angle}");
        }
    }
    // A helix wider than the tool would leave a core: refused by name.
    let wide = EntryChoice::new(EntryKind::Helix, 1.0, vec![]).unwrap().with_material(MaterialChoice::new(3.0, Some(4.5)).unwrap());
    assert_eq!(plan(&control1(), &first_cut(p(4.5, 0.0), (0.0, 1.0)), &wide).unwrap_err(), HELIX_CORE);
}

#[test]
fn degenerate_helix_inputs_are_refused_by_name() {
    for a in [0.0, -3.0, 90.0, f64::NAN, f64::INFINITY] {
        assert_eq!(MaterialChoice::new(a, None).unwrap_err().reason(), BAD_MATERIAL_CHOICE, "angle {a}");
    }
    for r in [0.0, -1.0, f64::NAN] {
        assert_eq!(MaterialChoice::new(3.0, Some(r)).unwrap_err().reason(), BAD_MATERIAL_CHOICE, "radius {r}");
    }
    let c = p(0.0, 0.0);
    let bad = [
        ExactHelix::new(c, 0.0, 3.0, 0.0, 4.3, 0.0, true),
        ExactHelix::new(c, f64::NAN, 3.0, 0.0, 4.3, 0.0, true),
        ExactHelix::new(c, 3.0, 0.0, 0.0, 4.3, 0.0, true),
        ExactHelix::new(c, 3.0, -3.0, 0.0, 4.3, 0.0, true),
        ExactHelix::new(c, 3.0, f64::NAN, 0.0, 4.3, 0.0, true),
        ExactHelix::new(c, 3.0, 3.0, f64::NAN, 4.3, 0.0, true),
        ExactHelix::new(c, 3.0, 3.0, 0.0, 0.0, 0.0, true),
        ExactHelix::new(p(f64::NAN, 0.0), 3.0, 3.0, 0.0, 4.3, 0.0, true),
    ];
    for (i, h) in bad.into_iter().enumerate() {
        assert_eq!(h.unwrap_err().reason(), HELIX_GEOMETRY, "case {i}");
    }
    assert_eq!(ExactHelix::new(c, 3.0, 1e-4, 0.0, 1000.0, 0.0, true).unwrap_err().reason(), HELIX_TOO_LONG);
}

#[test]
fn the_helix_rule_holds_for_an_even_count_and_the_clockwise_hand() {
    // Two half-turns (start 0.9 above the floor): by the formula the helix
    // starts at its end angle less two half-turns, so at the end angle.
    let h = ExactHelix::new(p(0.0, 0.0), 3.0, 3.0, 0.5, 0.9, 0.0, true).unwrap();
    assert_eq!(h.half_turns(), 2);
    assert!((h.arcs()[0].start_angle() - (0.5 - 2.0 * PI)).abs() < 1e-12);
    assert_eq!(h.helix()[1].end_depth(), 0.0);
    // The clockwise hand (G2): each arc sweeps -180 degrees.
    let h = ExactHelix::new(p(0.0, 0.0), 3.0, 3.0, 0.5, 4.3, 0.0, false).unwrap();
    assert_eq!(h.half_turns(), 9);
    assert!(h.arcs().iter().all(|a| a.sweep() == -PI));
    assert!((h.arcs()[0].start_angle() - (0.5 + 9.0 * PI)).abs() < 1e-12);
    assert_eq!(h.flat().len(), 2);
}

/// A fixture block 4 wide and 3 deep beyond the helix of control 1: its
/// near face is at `dist` from the origin, square to the angle `phi`.
fn fixture_block(phi: f64, dist: f64) -> Vec<Point2> {
    let (d, t) = ((phi.cos(), phi.sin()), (-phi.sin(), phi.cos()));
    let at = |u: f64, v: f64| p(u * d.0 + v * t.0, u * d.1 + v * t.1);
    vec![at(dist, -2.0), at(dist + 3.0, -2.0), at(dist + 3.0, 2.0), at(dist, 2.0)]
}

/// The distance from `c` to the edges of the closed polygon `poly`.
fn gap(c: Point2, poly: &[Point2]) -> f64 {
    let seg = |a: Point2, b: Point2| {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let t = (((c.x - a.x) * dx + (c.y - a.y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        (a.x + t * dx - c.x).hypot(a.y + t * dy - c.y)
    };
    (0..poly.len()).map(|i| seg(poly[i], poly[(i + 1) % poly.len()])).fold(f64::INFINITY, f64::min)
}

#[test]
fn a_helix_keeps_the_full_tool_radius_from_a_fixture_on_its_exact_arc() {
    // #7437 review, BLOCKER 1. The helix of control 1 (centre (0, 0), r 3,
    // tool r 4) reaches 7 from the origin on its exact arc. A fixture face
    // at 6.997 is 0.003 inside that reach; between two sample points the
    // chords stay outside it. For each place of the face round the top of
    // the helix, the helix that the stage flies keeps the full tool radius
    // from the fixture on its exact arcs (here the other hand, about (6, 0)).
    let cut = first_cut(p(3.0, 0.0), (0.0, 1.0));
    let mut flown = 0;
    for i in 0..=40 {
        let phi = (70.0 + f64::from(i)).to_radians();
        let block = fixture_block(phi, 6.997);
        let keep = Region::new(vec![camcraft_pathkernel::Loop::new(block.clone()).unwrap()]).unwrap();
        let r = pocket_with(circle(p(0.0, 0.0), 25.0), vec![], keep, tool(4.0, false));
        // Where the block also stands in the way of the other hand, the
        // helix is refused by name; else the flown one keeps clear.
        match plan(&r, &cut, &helix_d6()) {
            Err(why) => assert_eq!(why, HELIX_NO_ROOM, "face at {} deg", 70 + i),
            Ok(e) => {
                flown += 1;
                for a in e.arcs() {
                    assert!(gap(a.centre(), &block) >= a.radius() + 4.0, "face at {} deg: the exact arc about {:?} reaches the fixture", 70 + i, a.centre());
                }
            }
        }
    }
    assert!(flown >= 20, "the law flies a helix at most places of the face: {flown}");
    // With the fixture over both hands, the helix is refused by name.
    let keep = Region::new(vec![camcraft_pathkernel::Loop::new(vec![p(-2.0, 6.997), p(8.0, 6.997), p(8.0, 9.0), p(-2.0, 9.0)]).unwrap()]).unwrap();
    let r = pocket_with(circle(p(0.0, 0.0), 25.0), vec![], keep, tool(4.0, false));
    assert_eq!(plan(&r, &cut, &helix_d6()).unwrap_err(), HELIX_NO_ROOM);
}

#[test]
fn a_sampled_helix_move_is_never_steeper_than_the_typed_angle() {
    // #7437 review, BLOCKER 2: a 0.25 radius helix at chords of 0.005 gave
    // a chord of 3.019 degrees for a 3 degree entry. Each sampled move stays
    // within the angle tolerance of the design (0.01 degrees).
    let small = EntryChoice::new(EntryKind::Helix, 1.0, vec![]).unwrap().with_material(MaterialChoice::new(3.0, Some(0.25)).unwrap());
    let e = plan(&control1(), &first_cut(p(0.25, 0.0), (0.0, 1.0)), &small).unwrap();
    let moves: Vec<_> = e.approach().iter().chain(e.descent()).collect();
    for w in moves.windows(2) {
        let run = (w[1].at().x - w[0].at().x).hypot(w[1].at().y - w[0].at().y);
        let deg = (w[0].depth() - w[1].depth()).atan2(run).to_degrees();
        assert!(deg <= 3.0 + ANGLE_TOL, "a sampled move at {deg} degrees for a 3 degree helix");
    }
}

#[test]
fn a_large_end_angle_never_collapses_a_half_turn() {
    // #7437 review, BLOCKER 3: at 1e20 radians the half-turns rounded to
    // one angle. Such an angle is refused by name; a large angle in range
    // is reduced to one turn first, so each half arc spans the diameter.
    let c = p(0.0, 0.0);
    for end in [1e20, -1e20, 1.0e6 + 1.0] {
        assert_eq!(ExactHelix::new(c, 3.0, 3.0, end, 4.3, 0.0, true).unwrap_err().reason(), HELIX_GEOMETRY, "end {end}");
    }
    let h = ExactHelix::new(c, 3.0, 3.0, 1.0e5, 4.3, 0.0, true).unwrap();
    for a in h.arcs() {
        let (a0, a1) = (a.point(0.0).0, a.point(1.0).0);
        assert!(((a1.x - a0.x).hypot(a1.y - a0.y) - 6.0).abs() < 1e-9, "a half arc spans the diameter: {a:?}");
    }
    let end = h.helix().last().unwrap().point(1.0).0;
    let want = 1.0e5_f64.rem_euclid(std::f64::consts::TAU);
    assert!(near(end, p(3.0 * want.cos(), 3.0 * want.sin()), 1e-9));
}

#[test]
fn a_helix_beyond_the_flat_bottom_of_a_rounded_cutter_is_refused_by_name() {
    // #7437 review, SHOULD-FIX: the flat bottom of an R4 tool with corner
    // radius rc reaches 4 - rc. An R3 helix with rc 2 leaves the centre
    // 0.267949 above the floor, with a ball (rc 4) 1.354249.
    let cut = first_cut(p(3.0, 0.0), (0.0, 1.0));
    for rc in [2.0, 4.0] {
        let t = ToolShape::disc(4.0, rc, false, 20.0).unwrap();
        let r = pocket_with(circle(p(0.0, 0.0), 25.0), vec![], Region::empty(), t);
        assert_eq!(plan(&r, &cut, &helix_d6()).unwrap_err(), HELIX_CORE, "corner radius {rc}");
    }
    // rc 1: the flat bottom reaches 3, the helix radius: flown.
    let t = ToolShape::disc(4.0, 1.0, false, 20.0).unwrap();
    let r = pocket_with(circle(p(0.0, 0.0), 25.0), vec![], Region::empty(), t);
    assert_eq!(plan(&r, &cut, &helix_d6()).unwrap().kind(), EntryKind::Helix);
}

#[test]
fn a_sampled_helix_move_steeper_than_the_typed_angle_is_refused_by_name() {
    // #7437 review (uma-mkinney, SHOULD-FIX): HELIX_SLOPE was not pinned.
    // The sampling keeps each chord within half the angle tolerance, so the
    // shared check fires only where the rounding of the numbers moves a
    // sample: on a level 1e13 deep the depths are spaced 0.00195 apart, a
    // chord of D6 at 3 degrees drops 0.0176 (about 9 spacings), and a chord
    // of 10 spacings is 3.3 degrees. The helix is refused by name, at a
    // place; it is never flown steeper than the typed angle.
    let far = 1.0e13;
    let at = |x: f64, y: f64| PlanePoint::new(p(x, y), far).unwrap();
    let cut = Cut::new(Curve::new(vec![at(3.0, 0.0), at(3.0, 5.0)], None, false, 0, Family::Row).unwrap(), None).unwrap();
    let deep = EntryStage::new(Heights::new(far + DEPTH, CLEAR, far + 10.0).unwrap(), ArcChoice::new(5.0, 90.0).unwrap(), FIT).unwrap();
    let s: &dyn EntryPlanner = &deep;
    let why = s.entry(&cut, &control1(), &Region::empty(), &helix_d6()).unwrap_err();
    assert_eq!(why.reason(), HELIX_SLOPE);
    assert!(why.place().is_some(), "the refusal names a place");
    // The same helix on the level of the controls is flown (control 1).
    assert!(plan(&control1(), &first_cut(p(3.0, 0.0), (0.0, 1.0)), &helix_d6()).is_ok());
}

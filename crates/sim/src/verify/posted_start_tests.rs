//! Tests of the first rapid as the post sends it (#10187); our own fixtures.

use super::*;
use crate::cl::{ArcMove, Move};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::{Mesh, Point3, cube};
use crate::tools::ToolGeom;
use crate::verify::{Mode, StandingStock, VerifyContext, Warning, leaning_stack_hits, leaning_stack_suspects, verify};

/// The clearance height and the stock top of the issue.
const CLEARANCE: f64 = 60.0;
const STOCK_TOP: f64 = 44.0;
const UP: Option<[f64; 3]> = None;
const LEANS: Option<[f64; 3]> = Some([0.0, std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2]);

fn block() -> (Mesh, Region) {
    let ring = Loop::new(vec![Point2::new(-20.0, -20.0), Point2::new(20.0, -20.0), Point2::new(20.0, 20.0), Point2::new(-20.0, 20.0)]).expect("loop");
    (cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, STOCK_TOP)), Region::new(vec![ring]).expect("region"))
}

fn rapid(from: Point3, to: Point3, axis: Option<[f64; 3]>) -> Move {
    Move { rotary: None, kind: MoveKind::Rapid, from, to, feed: None, arc: None, axis }
}

/// A path that opens with a rapid of no length at (`x`, 5, `z`).
fn standing(x: f64, z: f64, axis: Option<[f64; 3]>) -> Toolpath {
    let at = Point3::new(x, 5.0, z);
    Toolpath::new(vec![rapid(at, at, axis)])
}

/// The rapids of `path` that the plain law and the law of the leaning tool name, and each move that is not finite.
fn named(path: &Toolpath) -> Vec<Warning> {
    let (solid, outline) = block();
    let tool = ToolGeom { radius: 3.0, nose_radius: 3.0, flute_len: 15.0, shank_radius: 3.0, shank_len: 40.0, holder_radius: 0.0, holder_len: 0.0 };
    let cx = VerifyContext { stock: Some(&outline), region: &outline, tool: &tool, mode: Mode::Boundary, stock_top_z: STOCK_TOP, clearance_z: CLEARANCE, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
    let stock = StandingStock { solid: Some(&solid.facets), outline: Some(&outline), facets: Some(&solid.facets), prior: None };
    let mut w = verify(path, &cx);
    w.retain(|w| matches!(w, Warning::RapidInStock { .. } | Warning::ShankHit { .. } | Warning::NonFinite { .. }));
    leave_to_the_leaning_law(path, cx.mode, &mut w);
    leaning_stack_hits(path, &cx, &[], &leaning_stack_suspects(path, &cx), &stock, &mut w);
    w
}

/// The findings on the way that the post sends.
fn posted(path: &Toolpath) -> Vec<Warning> {
    named(posted_start(path, CLEARANCE).as_ref().unwrap_or(path))
}

#[test]
fn a_first_rapid_of_no_length_in_the_stock_is_named_from_the_clearance_height() {
    for axis in [UP, LEANS] {
        let path = standing(0.0, 42.0, axis);
        assert_eq!(named(&path), vec![], "the path alone states no way down: {axis:?}");
        assert_eq!(posted(&path), vec![Warning::RapidInStock { at: 0 }], "{axis:?}");
    }
}

#[test]
fn a_first_rapid_that_ends_over_the_stock_or_beside_it_is_clear() {
    for axis in [UP, LEANS] {
        assert_eq!(posted(&standing(0.0, 47.0, axis)), vec![], "over the block: {axis:?}");
        assert_eq!(posted(&standing(30.0, 42.0, axis)), vec![], "beside the block: {axis:?}");
    }
}

/// A rapid up at the start is no way out of a cut: the post comes down to its end.
#[test]
fn a_first_rapid_up_is_read_down_to_its_end() {
    let path = Toolpath::new(vec![rapid(Point3::new(0.0, 5.0, 40.0), Point3::new(0.0, 5.0, 42.0), UP)]);
    assert_eq!(named(&path), vec![]);
    assert_eq!(posted(&path), vec![Warning::RapidInStock { at: 0 }]);
}

/// The leaning first rapid is left to the law of the leaning tool, and nothing else is.
#[test]
fn only_the_finding_on_a_leaning_first_rapid_is_left_to_the_other_law() {
    let all = vec![Warning::RapidInStock { at: 0 }, Warning::ShankHit { at: 0, part: false, point: None, short_mm: 0.0 }, Warning::RapidInStock { at: 1 }];
    let left = |axis, mode| {
        let mut w = all.clone();
        leave_to_the_leaning_law(&standing(0.0, 42.0, axis), mode, &mut w);
        w
    };
    assert_eq!(left(LEANS, Mode::Envelope), all[1..]);
    for (axis, mode) in [(UP, Mode::Envelope), (Some([0.0, 0.0, 1.0]), Mode::Envelope), (Some([0.0; 3]), Mode::Envelope), (LEANS, Mode::Undercut), (LEANS, Mode::Radial), (LEANS, Mode::Rotary), (LEANS, Mode::Revolve)] {
        assert_eq!(left(axis, mode), all, "{axis:?} {mode:?}");
    }
}

#[test]
fn only_the_start_of_the_first_move_changes() {
    let mut path = standing(1.0, 42.0, LEANS);
    let at = path.moves[0].to;
    path.moves.push(rapid(at, Point3::new(1.0, 5.0, 50.0), LEANS));
    path.notes.push("a note".into());
    let got = posted_start(&path, CLEARANCE).expect("a way down");
    assert_eq!(got.moves[0].from, Point3::new(1.0, 5.0, CLEARANCE));
    let mut back = got;
    back.moves[0].from = at;
    assert_eq!(back, path);
}

#[test]
fn a_path_that_states_what_the_post_sends_is_left_alone() {
    let p = |x: f64, z: f64| Point3::new(x, 5.0, z);
    let one = |m: Move| posted_start(&Toolpath::new(vec![m]), CLEARANCE);
    assert_eq!(posted_start(&Toolpath::new(vec![]), CLEARANCE), None);
    assert_eq!(one(rapid(p(0.0, 60.0), p(0.0, 42.0), UP)), None, "from the clearance height");
    assert_eq!(one(rapid(p(0.0, 62.0), p(0.0, 42.0), UP)), None, "from over it");
    assert_eq!(one(rapid(p(0.0, 42.0), p(0.0, 61.0), UP)), None, "to over it");
    assert_eq!(one(rapid(p(0.0, 42.0), p(9.0, 42.0), UP)), None, "across: read at its lowest height");
    assert_eq!(one(Move { kind: MoveKind::Feed, ..rapid(p(0.0, 42.0), p(0.0, 42.0), UP) }), None, "no rapid");
    let arc = ArcMove { center: Point2::new(1.0, 5.0), ccw: true, plane: Default::default() };
    assert_eq!(one(Move { arc: Some(arc), ..rapid(p(0.0, 42.0), p(0.0, 42.0), UP) }), None, "an arc");
    let still = Toolpath::new(vec![rapid(p(0.0, 42.0), p(0.0, 42.0), UP)]);
    assert_eq!(posted_start(&still, f64::NAN), None);
    assert_eq!(posted_start(&still, f64::INFINITY), None);
}

type Set = fn(&mut Move, f64);

/// Each place of a coordinate of the first rapid, the start and the end alone and together.
const COORDINATES: [(&str, Set); 10] = [
    ("from.x", |m, v| m.from.x = v),
    ("from.y", |m, v| m.from.y = v),
    ("from.z", |m, v| m.from.z = v),
    ("to.x", |m, v| m.to.x = v),
    ("to.y", |m, v| m.to.y = v),
    ("to.z", |m, v| m.to.z = v),
    ("both x", |m, v| (m.from.x, m.to.x) = (v, v)),
    ("both y", |m, v| (m.from.y, m.to.y) = (v, v)),
    ("both z", |m, v| (m.from.z, m.to.z) = (v, v)),
    ("from.z, the end over the stock", |m, v| (m.from.z, m.to.z) = (v, 47.0)),
];

/// Each part of the tool axis.
const AXIS: [(&str, Set); 3] = [("axis i", |m, v| m.axis = Some([v, 0.0, 1.0])), ("axis j", |m, v| m.axis = Some([0.0, v, 1.0])), ("axis k", |m, v| m.axis = Some([0.0, 1.0, v]))];

/// The standing first rapid in the stock, upright and leaning, with NaN and the two infinities in each of `places`.
fn not_finite(places: &[(&str, Set)]) -> Vec<(String, Toolpath)> {
    let mut out = Vec::new();
    for (name, set) in places {
        for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            for axis in [UP, LEANS] {
                let mut path = standing(0.0, 42.0, axis);
                set(&mut path.moves[0], v);
                out.push((format!("{name} = {v}, leans: {}", axis.is_some()), path));
            }
        }
    }
    out
}

/// A number that is not finite stays in the path that is judged, so the finding on it stays.
#[test]
fn a_first_rapid_that_is_not_finite_keeps_its_finding() {
    let all = [not_finite(&COORDINATES), not_finite(&AXIS)].concat();
    let without = |judge: &dyn Fn(&Toolpath) -> Vec<Warning>| -> Vec<&str> { all.iter().filter(|(_, p)| !judge(p).contains(&Warning::NonFinite { at: 0 })).map(|(n, _)| n.as_str()).collect() };
    assert_eq!(without(&named), Vec::<&str>::new(), "no finding on the path as stated");
    assert_eq!(without(&posted), Vec::<&str>::new(), "the finding is lost on the way that the post sends");
}

/// No way down is made from or to a place that is no number.
#[test]
fn a_first_rapid_from_or_to_no_place_is_left_alone() {
    let changed: Vec<String> = not_finite(&COORDINATES).into_iter().filter(|(_, p)| posted_start(p, CLEARANCE).is_some()).map(|(n, _)| n).collect();
    assert_eq!(changed, Vec::<String>::new());
}

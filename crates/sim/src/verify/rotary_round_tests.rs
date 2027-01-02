//! Pins of the rotary law on a declared round stock (#9852): the bar is read at
//! its true radius, and not at the flat sides of its mesh. A side of the mesh is
//! on top in each job, so the mesh is at its lowest under the tool. Our own
//! fixtures: a round part in a round bar along X.

use super::*;
use crate::cl::Move;

/// The mesh of a declared bar of radius `r` along world X, X -8 to 8, in 32
/// sides. The middle of a side is on +Z.
fn bar(r: f64) -> Vec<Triangle> {
    let at = |p: Point3| {
        let (s, c) = (std::f64::consts::PI / 32.0).sin_cos();
        Point3::new(p.z - 8.0, p.x * c - p.y * s, p.x * s + p.y * c)
    };
    crate::geometry::cylinder(2.0 * r, 16.0, 32).facets.iter().map(|t| Triangle::new(at(t.a), at(t.b), at(t.c))).collect()
}

/// A 6 mm ball with a flute of `flute` mm and a shank as wide as the cut.
fn cutter(flute: f64) -> Cutter {
    Cutter { radius: 3.0, corner_r: 3.0, tip_angle: 0.0, flute_len: flute, shank_radius: 3.0, shank_len: 60.0, holder_radius: 8.0, holder_len: 20.0, body: None, neck: None, undercut: None, pilot: None, outline: None }
}

/// The findings of one feed along the crown, `depth` under the skin of a bar of
/// radius `r`, with the bar read as its mesh or as the round that it is.
fn hits(r: f64, depth: f64, flute: f64, round: bool) -> Vec<Warning> {
    let z = r - depth;
    let m = Move { rotary: None, kind: MoveKind::Feed, from: Point3::new(-1.0, 0.0, z), to: Point3::new(1.0, 0.0, z), feed: Some(300.0), arc: None, axis: Some([0.0, 0.0, 1.0]) };
    let path = Toolpath { moves: vec![m], cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() };
    let ax = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    let law = RotaryLaw { cell: 0.25, step: 0.25, allow: 0.01, rapid_allow: 0.1 };
    let stock = bar(r);
    let bar_of = if round { Some(RoundBar::of(&stock).expect("a round bar")) } else { None };
    rotary_hits_in(&path, &ax, (Some(&stock), bar_of), &bar(z - 0.5), &cutter(flute), &law)
}

/// The sagitta of a side of the mesh: how far the bar is over it.
fn sagitta(r: f64) -> f64 {
    r * (1.0 - (std::f64::consts::PI / 32.0).cos())
}

#[test]
fn a_shank_in_the_sliver_over_a_side_of_the_mesh_is_a_hit() {
    for (r, depth) in [(10.0, 8.0), (94.0, 20.0)] {
        // The shank is in the bar by 0.8 of the sliver: clear of the mesh.
        let missing = 0.8 * sagitta(r);
        assert_eq!(hits(r, depth, depth - missing, false), vec![], "R {r}: the mesh hides it");
        let w = hits(r, depth, depth - missing, true);
        let [Warning::ShankHit { at: 0, part: false, short_mm, .. }] = w.as_slice() else { panic!("R {r}: {w:?}") };
        assert!((short_mm - missing).abs() < 0.002, "R {r}: {short_mm} is not the {missing} mm of flute that is missing");
    }
}

#[test]
fn a_flute_that_reaches_the_skin_of_the_round_is_no_hit() {
    // The true radius and not a wider bar: no right job is held for it.
    for (r, depth) in [(10.0, 8.0), (94.0, 20.0)] {
        for spare in [0.0, 0.3] {
            assert_eq!(hits(r, depth, depth + spare, true), vec![], "R {r}, {spare} mm to spare");
        }
    }
}

#[test]
fn a_round_is_read_at_its_radius_in_each_direction() {
    let ax = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    let part = bar(2.0);
    for r in [10.0, 94.0] {
        let stock = bar(r);
        let f = Field::build(&ax, Some(&stock), RoundBar::of(&stock), &part, 0.25).expect("a field");
        let (lo, hi) = f.standing();
        assert!((lo - r).abs() < 1e-9 && (hi - r).abs() < 1e-9, "R {r}: {lo}..{hi}");
        let mesh = Field::build(&ax, Some(&stock), None, &part, 0.25).expect("a field").standing();
        assert!((mesh.0 - (r - sagitta(r))).abs() < 1e-3 * sagitta(r).max(1.0), "R {r}: the mesh is lower: {mesh:?}");
    }
}

/// A bar that stands across the axis of the turn is wider than its mesh along
/// that axis too: the field goes out to its true end.
#[test]
fn the_field_goes_to_the_end_of_a_round_that_stands_across_the_axis() {
    let up: Vec<Triangle> = bar(10.0).iter().map(|t| Triangle::new(turned(t.a), turned(t.b), turned(t.c))).collect();
    let ax = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    let part = bar(2.0);
    let ends = |round| Field::build(&ax, Some(&up), round, &part, 0.25).expect("a field").ends();
    let (lo, hi) = ends(RoundBar::of(&up));
    assert!((lo + 10.0).abs() < 1e-9 && (hi - 10.0).abs() < 1e-9, "{lo}..{hi}");
    let mesh = ends(None);
    assert!(mesh.0 > -9.96 && mesh.1 < 9.96, "a side of the mesh is at each end: {mesh:?}");
}

/// The bar of [`bar`] put up along +Z, with a side of its mesh on +X.
fn turned(p: Point3) -> Point3 {
    Point3::new(p.z, p.y, p.x)
}

/// #9989 point 2: a rapid along the crown of an R 94 bar, 0.3 mm under the skin
/// (inside the sliver between the 32-sided mesh and the true round, sagitta 0.453 mm),
/// must report `RapidInStock` when `cast_round` reads the declared round.
#[test]
fn a_rapid_between_the_mesh_and_the_true_round_is_rapid_in_stock() {
    let r = 94.0;
    let z = r - 0.3;
    let m = Move { rotary: None, kind: MoveKind::Rapid, from: Point3::new(-1.0, 0.0, z), to: Point3::new(1.0, 0.0, z), feed: None, arc: None, axis: Some([0.0, 0.0, 1.0]) };
    let path = Toolpath { moves: vec![m], cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() };
    let ax = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    let law = RotaryLaw { cell: 0.25, step: 0.25, allow: 0.01, rapid_allow: 0.1 };
    let stock = bar(r);
    let mesh_only = rotary_hits_in(&path, &ax, (Some(&stock), None), &bar(z - 1.0), &cutter(10.0), &law);
    assert!(mesh_only.is_empty(), "mesh alone hides the 0.3 mm sliver: {mesh_only:?}");
    let with_round = rotary_hits_in(&path, &ax, (Some(&stock), RoundBar::of(&stock)), &bar(z - 1.0), &cutter(10.0), &law);
    assert_eq!(with_round, vec![Warning::RapidInStock { at: 0 }], "cast_round must catch the rapid in the sliver");
}

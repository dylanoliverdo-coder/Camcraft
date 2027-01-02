//! Unit pins of `rotary_law`'s flute read (#7575): through `rotary_into` and `flute_into`, the flute laid on the obround of #7565 is judged against the part on a rotary feed - past the operation's finish budget a blocking `Gouge`, in tangent contact or inside the budget silent, and the budget shrinks by a coarse model's excess like the band and rapid allowances. Kept apart from `rotary_law_tests` so the two files take their pins without touching each other. Our own fixtures; no vendor material.

use super::*;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::Point3;

/// A model 0.007 mm coarser than its import promise.
const EXCESS: f64 = 0.007;

/// The obround of #7565 (two R19 halves, 50 mm flats) grown by `g`,
/// extruded along X from -5 to 5: arcs of 72 chords, open ends.
fn obround(g: f64) -> Vec<Triangle> {
    let mut s = Vec::new();
    for (cy, a0) in [(25.0, -90.0f64), (-25.0, 90.0)] {
        for k in 0..=72 {
            let a = (a0 + 180.0 * f64::from(k) / 72.0).to_radians();
            s.push((cy + (19.0 + g) * a.cos(), (19.0 + g) * a.sin()));
        }
    }
    let mut f = Vec::new();
    for i in 0..s.len() {
        let ((ya, za), (yb, zb)) = (s[i], s[(i + 1) % s.len()]);
        let (a, b) = (Point3::new(-5.0, ya, za), Point3::new(-5.0, yb, zb));
        let (c, d) = (Point3::new(5.0, yb, zb), Point3::new(5.0, ya, za));
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    }
    f
}

/// #7575 probe: a 1/4 in ball laid flute-first on the obround's top
/// flat (tool axis +Y, tip at Y 10, the flute's underside on Z 19 from
/// Y 10 to Y 32), one 4 mm feed along X, moved `push` mm into the
/// flat. Read by the rotary kinds' verdict at the operation's
/// `tolerance` on a model `excess` mm coarser than promised, under
/// 0.3 mm of finish stock. The shank (Y 32 to 48) and the holder (from
/// Y 48) stand clear of the R19 arc at every push here.
fn flute_pass(push: f64, tolerance: f64, excess: f64) -> Vec<Warning> {
    let r = 3.175;
    let z = 19.0 + r - push;
    let m = Move { rotary: None, kind: MoveKind::Feed, from: Point3::new(-2.0, 10.0, z), to: Point3::new(2.0, 10.0, z), feed: Some(300.0), arc: None, axis: Some([0.0, 1.0, 0.0]) };
    let path = Toolpath { moves: vec![m], cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() };
    let cut = verify::Cutter { radius: r, corner_r: r, tip_angle: 0.0, flute_len: 22.0, shank_radius: r, shank_len: 16.0, holder_radius: 16.0, holder_len: 20.0, body: None, neck: None, undercut: None, pilot: None, outline: None };
    let ax = verify::RotaryAxis { origin: Point3::new(0.0, 0.0, 0.0), dir: [1.0, 0.0, 0.0] };
    let mut warns = Vec::new();
    let (part, stock) = (obround(0.0), obround(0.3));
    rotary_into(&mut warns, &path, &part, (Some(&stock), None), &cut, (tolerance, excess), Some(&ax));
    flute_into(&mut warns, &path, (&part, Some(&stock)), &cut, (tolerance, excess), (Some(&ax), &verify::RotaryTurns::Letters));
    warns
}

/// [`flute_pass`] at a 0.01 mm budget on a model as fine as promised.
fn flute_pass_verdict(push: f64) -> Vec<Warning> {
    flute_pass(push, 0.01, 0.0)
}

/// #7575 pin: the flute is judged against the part on a rotary feed.
/// 0.05 mm and 0.5 mm into the flat are a gouge that holds the post;
/// before #7575 both were silent (only the shank meeting the arc, at
/// 2 mm, was ever read). 0.02 mm is the budget plus a cell's sag.
#[test]
fn a_flute_in_the_part_is_a_gouge_that_blocks_the_post() {
    for push in [0.02, 0.05, 0.5] {
        let w = flute_pass_verdict(push);
        assert_eq!(w, vec![Warning::Gouge { at: 0 }], "{push} mm into the flat: {w:?}");
        assert!(w.iter().all(Warning::blocks_post), "{push} mm: the gouge holds the post");
    }
    // Deep enough for the shank to meet the arc: the band's named
    // finding is kept, as before.
    let w = flute_pass_verdict(2.0);
    assert!(matches!(w.as_slice(), [Warning::ShankHit { at: 0, part: true, .. }]), "2 mm: {w:?}");
    assert!(w.iter().all(Warning::blocks_post), "2 mm: the band hit holds the post");
}

/// #7575 pin: the flute in tangent contact with the flat, and inside
/// the budget, is the cut itself - silent. Clear of it, silent too.
#[test]
fn a_flute_in_tangent_contact_is_silent() {
    for push in [0.0, 0.005, 0.009, -0.5] {
        let w = flute_pass_verdict(push);
        assert!(w.is_empty(), "{push} mm into the flat: {w:?}");
    }
}

/// #7575 pin: the flute's budget is the operation's finish budget -
/// its tolerance, never under the gouge tolerance - and it gives a
/// coarse model's excess back like the band and rapid allowances.
#[test]
fn the_flute_budget_is_the_finish_budget_less_a_coarse_models_excess() {
    let silent = |push: f64, tolerance: f64, excess: f64| flute_pass(push, tolerance, excess).is_empty();
    // A 0.1 mm tolerance excuses 0.1 mm, and no more than a cell's sag
    // under the flute's round (0.0025 mm) past it.
    assert!(silent(0.097, 0.1, 0.0) && !silent(0.104, 0.1, 0.0));
    // On a model 0.007 mm coarser than promised the budget is 0.093 mm.
    assert!(silent(0.09, 0.1, EXCESS) && !silent(0.097, 0.1, EXCESS));
    // A tolerance under the gouge tolerance still excuses that much.
    assert!(silent(0.009, 0.001, 0.0) && !silent(0.014, 0.001, 0.0));
}

//! The flute and end laws of Rotary Guided (#6461): a guide matched
//! to a helical flute keeps each pass at one ball-centre radius; a
//! mismatched guide is refused at the flight before any pass feeds
//! down a wall; a tapered root is followed, and its held ends are
//! entered at plunge feed; an air gap inside the part splits every
//! pass with a Lift link.
//!
//! Provenance: our own fixtures (helical strips, a cone, parted bars);
//! nothing of vendor binaries.

use camcraft_motion::cl::MoveKind;

use super::parts::*;

const PITCH: f64 = 24.0;

/// One flight per pitch: land at radius 10, 45-degree flanks, root at 8.
fn sloped() -> Vec<(f64, f64)> {
    vec![(0.0, 10.0), (8.0, 10.0), (10.0, 8.0), (20.0, 8.0), (22.0, 10.0), (24.0, 10.0)]
}

#[test]
fn a_guide_matched_to_a_helical_flute_keeps_each_pass_at_one_radius() {
    let facets = screw(&sloped(), PITCH, 3, 120);
    let tool = ball(2.0);
    let mut p = params(&tool, Some(1.0));
    p.window = Some((PITCH + 2.0, 3.0 * PITCH - 2.0));
    let guide = helix(9.0, PITCH, PITCH, 3.0 * PITCH);
    let path = plan(&[guide], &facets, &p).expect("the matched flute plans");
    no_swept_gouge(&path, &facets, 1.0);
    assert!(says(&path, "window clips the area"), "{:?}", path.notes);
    for run in runs(&path, 1.0) {
        let (lo, hi) = run.iter().fold((f64::INFINITY, 0.0f64), |(a, b), &q| {
            let r = cyl(q).1;
            (a.min(r), b.max(r))
        });
        assert!(hi - lo < 0.02, "a pass rides from radius {lo} to {hi}");
    }
}

#[test]
fn a_mismatched_guide_is_refused_at_the_flight() {
    // Radial walls three ball radii high: the land at 10, the root at 7.
    let walls = [(0.0, 10.0), (8.0, 10.0), (8.0, 7.0), (20.0, 7.0), (20.0, 10.0), (24.0, 10.0)];
    let facets = screw(&walls, PITCH, 3, 120);
    let tool = ball(2.0);
    let mut p = params(&tool, Some(1.0));
    p.window = Some((PITCH + 2.0, 3.0 * PITCH - 2.0));
    let guide = helix(9.0, 3.0 * PITCH, PITCH, 3.0 * PITCH);
    let err = plan(&[guide], &facets, &p).expect_err("the mismatched guide is refused");
    let e = err.to_string();
    assert!(e.contains("Rotary Guided: pass 1 jumps"), "{e}");
    assert!(e.contains("in radius between neighbouring stations"), "{e}");
    assert!(e.contains("crosses a flight or drops into a flute"), "{e}");
    // The refusal stands at a flight wall: its profile station (along
    // the axis, less the helix's own advance at its azimuth) within a
    // ball radius plus one grid step (1.5 mm) of a wall at 8 or 20.
    let at = err.location().expect("the refusal names its station");
    let s = (at.z - PITCH * cyl(at).0 / TAU).rem_euclid(PITCH);
    let off = [8.0, 20.0].iter().map(|w| (s - w).abs()).fold(f64::INFINITY, f64::min);
    assert!(off <= 1.5, "the refusal stands {off} mm from a flight wall (profile station {s})");
}

#[test]
fn a_tapered_root_is_followed_and_its_held_ends_are_entered_at_plunge_feed() {
    // The transition zone of an injection screw: the root rises from
    // radius 6 to 8 over the part.
    let facets = body(|v, _| 6.0 + 2.0 * v / 40.0, 0.0, 40.0, 10, 64);
    // The bar goes on 10 mm past both ends: both ends are held.
    let stock = body(|_, _| 9.0, -10.0, 50.0, 2, 48);
    let tool = ball(4.0);
    let mut p = params(&tool, Some(1.5));
    p.stock = Some(&stock);
    let guide = helix(8.0, 30.0, 0.0, 40.0);
    let path = plan(&[guide], &facets, &p).expect("the tapered root plans");
    no_swept_gouge(&path, &facets, 2.0);
    assert!(says(&path, "past the model's end at axial station 0.000 mm (a held end)"), "{:?}", path.notes);
    assert!(says(&path, "past the model's end at axial station 40.000 mm (a held end)"), "{:?}", path.notes);
    // Every pass follows the root: its ball keeps the radius plus the
    // push-out's margin off the cone, and runs end plane to end plane.
    for run in runs(&path, 2.0) {
        for &c in &run {
            let d = seg_dist(c, c, &facets);
            assert!((2.0 - 1e-6..=2.0 + 0.03).contains(&d), "the ball stands {d} off the root at {c:?}");
        }
        let (lo, hi) = run.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| (a.min(q.z), b.max(q.z)));
        assert!(lo.abs() < 1e-6 && (hi - 40.0).abs() < 1e-6, "a pass spans {lo}..{hi}");
    }
    let plunges: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Plunge).collect();
    assert!(!plunges.is_empty());
    for m in plunges {
        assert_eq!(m.feed, Some(100.0), "a plunge at {:?}", m.to);
        assert!(m.to.z.abs() < 1e-6 || (m.to.z - 40.0).abs() < 1e-6, "a plunge off the end planes at {:?}", m.to);
    }
}

#[test]
fn an_air_gap_inside_the_part_splits_every_pass_with_a_lift_link() {
    // Two bars of radius 10 with a 9 mm gap between them (stations
    // 15.5 to 24.5): the grid stations 18 to 22 meet no facet within
    // the ball radius.
    let mut facets = body(|_, _| 10.0, 0.0, 15.5, 5, 64);
    facets.extend(body(|_, _| 10.0, 24.5, 40.0, 5, 64));
    let tool = ball(4.0);
    let p = params(&tool, Some(1.5));
    let path = plan(&[helix(12.0, 80.0, 0.0, 40.0)], &facets, &p).expect("the parted bar plans");
    no_swept_gouge(&path, &facets, 2.0);
    let rs = runs(&path, 2.0);
    let n = path.notes.iter().find_map(|l| l.split("steer ").nth(1)?.split(' ').next()?.parse::<usize>().ok());
    let n = n.expect("the notes state the pass count");
    assert!(says(&path, &format!("{n} air gap(s) split passes - each gap takes a Lift link")), "{:?}", path.notes);
    // Two runs per pass, each wholly on one bar.
    assert_eq!(rs.len(), 2 * n, "{} runs for {n} passes", rs.len());
    for run in &rs {
        let below = run.iter().all(|q| q.z < 18.0);
        let above = run.iter().all(|q| q.z > 22.0);
        assert!(below || above, "a run crosses the gap: {:?} .. {:?}", run.first(), run.last());
    }
    // No move at feed crosses the gap: each pass leaves one bar on its
    // radial and is linked to the other over the retract cylinder.
    let mut from = path.moves.first().map(|m| m.to);
    for m in &path.moves {
        if let (Some(a), MoveKind::Feed | MoveKind::Plunge) = (from, m.kind) {
            let crosses = (a.z < 18.0 && m.to.z > 22.0) || (a.z > 22.0 && m.to.z < 18.0);
            assert!(!crosses, "a {:?} move crosses the gap from {a:?} to {:?}", m.kind, m.to);
        }
        from = Some(m.to);
    }
}

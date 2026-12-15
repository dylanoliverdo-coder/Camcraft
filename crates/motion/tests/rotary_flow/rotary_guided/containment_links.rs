//! The containment bands (#6466) under the link options (#6464): no
//! feed move of any option leaves a radial band except the radial
//! retract, read along every chord; a Spiral end link that would ride
//! the land between two root stretches takes the Lift hop by name; no
//! centre of any option leaves an angular band; and the band's note
//! counts a pass split by air once.
//!
//! Provenance: our own fixtures (the injection-screw section and the
//! two-lobe rotor of `containment`, a tapered parted bar built here).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::Point3;
use camcraft_motion::multiaxis::RotaryGuidedLinks;

use super::containment::{LEAD, PITCH, ROOT, offset, rotor, screw_section};
use super::parts::*;

const OPTIONS: [RotaryGuidedLinks; 3] = [RotaryGuidedLinks::OneWay, RotaryGuidedLinks::BothWays, RotaryGuidedLinks::Spiral];

/// The point at `s` along the chord from `a` to `b`.
fn at(a: Point3, b: Point3, s: f64) -> Point3 {
    Point3::new(a.x + (b.x - a.x) * s, a.y + (b.y - a.y) * s, a.z + (b.z - a.z) * s)
}

/// The farthest any ball centre of a feed move strays outside the
/// radial band `(lo, hi)`, each chord read at 8 points. A feed move
/// along its own radial (the retract out of the cut) is not read: it
/// is the one way out of the band.
fn worst_outside(path: &Toolpath, r: f64, (lo, hi): (f64, f64)) -> f64 {
    let mut prev: Option<(MoveKind, Option<Point3>)> = None;
    let mut worst = 0.0f64;
    for m in &path.moves {
        let c = center_of(m, r);
        if let (Some((MoveKind::Feed | MoveKind::Plunge, Some(a))), MoveKind::Feed, Some(b)) = (prev, m.kind, c) {
            let radial = (cyl(a).0 - cyl(b).0).abs() < 1e-9 && (a.z - b.z).abs() < 1e-9;
            if !radial {
                for k in 0..=8 {
                    let rho = cyl(at(a, b, k as f64 / 8.0)).1;
                    worst = worst.max(lo - rho).max(rho - hi);
                }
            }
        }
        prev = Some((m.kind, c));
    }
    worst
}

/// The screw section's root band under `links`, on a guide of `lead`
/// (one pitch: the passes stay on the root; three: they cross the
/// flights).
fn root(links: RotaryGuidedLinks, lead: f64) -> Toolpath {
    let (facets, tool) = (screw_section(), ball(2.0));
    let mut p = params(&tool, Some(1.0));
    p.window = Some((PITCH + 2.0, 3.0 * PITCH - 2.0));
    p.radial_band = Some(ROOT);
    p.links = links;
    let path = plan(&[helix(9.0, lead, PITCH, 3.0 * PITCH)], &facets, &p).expect("the root plans");
    no_swept_gouge(&path, &facets, 1.0);
    path
}

#[test]
fn every_link_option_keeps_every_feed_centre_inside_the_radial_band() {
    for lead in [PITCH, 3.0 * PITCH] {
        for links in OPTIONS {
            let path = root(links, lead);
            let out = worst_outside(&path, 1.0, ROOT);
            assert!(out <= 1e-6, "{links:?} on lead {lead}: a feed centre stands {out:.6} mm outside the band");
        }
    }
    // On the matched guide every pass stays at the root, so every end
    // link stays in the cut.
    let matched = root(RotaryGuidedLinks::Spiral, PITCH);
    assert!(!says(&matched, "the link leaves the radial band"), "{:?}", matched.notes);
}

#[test]
fn a_spiral_end_link_that_would_ride_the_land_hops_by_name() {
    // The crossing guide: pass k + 1's first root stretch starts at a
    // band edge mid-part, and the blend from the end of pass k rides
    // over the flank and the land (ball centre radius 11.01, 1.91 mm
    // outside the band) unless the band is read along the link.
    let path = root(RotaryGuidedLinks::Spiral, 3.0 * PITCH);
    let hops = path.notes.iter().filter(|n| n.contains("cannot stay in the cut (the link leaves the radial band 8.900 to 9.100 mm) - it takes the Lift hop")).count();
    // 35 of the 64 end links cross a land and hop; the 29 that join
    // two root stretches stay in the cut (the 1.91 mm link is among the
    // hops: without the band's read all 64 ride).
    assert_eq!(hops, 35, "{:?}", path.notes);
    assert!(says(&path, "spiral links - 29 of 64 end links stay in the cut"), "{:?}", path.notes);
    assert!(worst_outside(&path, 1.0, ROOT) <= 1e-6);
}

#[test]
fn every_link_option_keeps_every_centre_inside_the_angular_band() {
    let (facets, tool) = (rotor(), ball(3.0));
    let guide = curve(13.0, |v| TAU * v / LEAD, 0.0, 30.0, 120);
    for links in [RotaryGuidedLinks::BothWays, RotaryGuidedLinks::Spiral] {
        let mut p = params(&tool, Some(1.5));
        p.angular_band = Some((10.0, 80.0));
        p.links = links;
        let path = plan(std::slice::from_ref(&guide), &facets, &p).expect("the banded rotor plans");
        no_swept_gouge(&path, &facets, 1.5);
        // Every feed and plunge centre, and every feed chord at 8
        // points: the links blend between two passes inside the band,
        // and the last pass is never linked back to the first.
        let mut prev: Option<Point3> = None;
        for m in &path.moves {
            let c = center_of(m, 1.5).filter(|_| m.kind != MoveKind::Rapid);
            if let Some(b) = c {
                for k in 0..=8 {
                    let q = prev.filter(|_| m.kind == MoveKind::Feed).map_or(b, |a| at(a, b, k as f64 / 8.0));
                    let o = offset(q);
                    assert!((10.0 - 0.05..=80.0 + 0.05).contains(&o), "{links:?}: a centre stands {o} degrees off the guide at {q:?}");
                }
            }
            prev = c;
        }
    }
}

#[test]
fn the_band_note_counts_a_pass_split_by_air_once() {
    // A tapered bar parted at stations 15.5 to 24.5: every pass splits
    // at the gap, and the band keeps a stretch on each side of it.
    let taper = |v: f64, _: f64| 10.0 + 0.05 * v;
    let mut facets = body(taper, 0.0, 15.5, 5, 64);
    facets.extend(body(taper, 24.5, 40.0, 5, 64));
    let tool = ball(4.0);
    let mut p = params(&tool, Some(2.0));
    p.radial_band = Some((12.5, 13.5));
    let path = plan(&[helix(12.0, 80.0, 0.0, 40.0)], &facets, &p).expect("the parted bar plans");
    assert!(says(&path, "air gap(s) split passes"), "{:?}", path.notes);
    let n = path.notes.iter().find_map(|l| l.split("steer ").nth(1)?.split(' ').next()?.parse::<usize>().ok());
    let n = n.expect("the notes state the pass count");
    assert!(says(&path, &format!("cutting {n} of the {n} passes")), "{n} passes: {:?}", path.notes);
}

//! Containment for Rotary Guided (#6466): an angular band relative to
//! the guide keeps one flank of a two-lobe rotor and no pass leaves
//! it; a radial band keeps only the root of an injection-screw section
//! and leaves the lands and flanks uncut, said in the notes; a pass
//! that leaves the radial band ends and re-enters after a Lift link; a
//! band that holds every pass changes no move; every pass a band takes
//! is guarded as it is taken; an empty band and a band that leaves no
//! pass are refused by name; an angular band on the #6461 steep screw
//! keeps the cusp on the saddle it holds (the kernel's ridge spacing
//! runs inside the band).
//!
//! Provenance: our own fixtures (a radial height-field rotor and
//! helical strips, built in `parts`; the twisted bar of `screw`);
//! nothing of vendor binaries.

use camcraft_motion::cl::MoveKind;
use camcraft_motion::geometry::{Point3, Triangle};

use super::parts::*;

/// The two-lobe rotor of the spacing suite: lobe tips at radius 11 on
/// the guide (offset 0 and 180 degrees), valleys at 5 (90 and 270),
/// one flank between each tip and valley, wound once in `LEAD`.
pub(super) const LEAD: f64 = 120.0;

pub(super) fn rotor() -> Vec<Triangle> {
    body(
        |v, th| {
            let x = 2.0 * (th - TAU * v / LEAD);
            8.0 + 3.0 * (3.0 * x.cos()).tanh() / 3.0f64.tanh()
        },
        0.0,
        30.0,
        10,
        120,
    )
}

/// A centre's azimuth from the rotor's guide, degrees in (-180, 180].
pub(super) fn offset(q: Point3) -> f64 {
    let d = (cyl(q).0 - TAU * q.z / LEAD).rem_euclid(TAU);
    (if d > TAU / 2.0 { d - TAU } else { d }).to_degrees()
}

#[test]
fn an_angular_band_keeps_one_flank_of_a_two_lobe_rotor_and_no_pass_leaves_it() {
    let facets = rotor();
    let tool = ball(3.0);
    let step = 1.5;
    let mut p = params(&tool, Some(step));
    // The flank from the tip at 0 degrees down to the valley at 90.
    p.angular_band = Some((10.0, 80.0));
    let guide = curve(13.0, |v| TAU * v / LEAD, 0.0, 30.0, 120);
    let path = plan(&[guide], &facets, &p).expect("the banded rotor plans and is proved");
    no_swept_gouge(&path, &facets, 1.5);
    assert!(says(&path, "the angular band keeps the pass offsets 10.000 to 80.000 degrees"), "{:?}", path.notes);
    assert!(says(&path, "the other 290.000 degrees of the turn are left uncut"), "{:?}", path.notes);
    let rs = runs(&path, 1.5);
    assert!(rs.len() >= 3, "{} passes", rs.len());
    // No centre of any pass leaves the band, at any station.
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for q in rs.iter().flatten() {
        let o = offset(*q);
        assert!((10.0 - 0.05..=80.0 + 0.05).contains(&o), "a centre stands {o} degrees off the guide at {q:?}");
        (lo, hi) = (lo.min(o), hi.max(o));
    }
    // Both ends of the band are cut, and each pass runs end to end.
    assert!((lo - 10.0).abs() < 0.05 && (hi - 80.0).abs() < 0.05, "the passes span {lo}..{hi} degrees");
    for run in &rs {
        let (a, b) = run.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| (a.min(q.z), b.max(q.z)));
        assert!(a.abs() < 1e-6 && (b - 30.0).abs() < 1e-6, "a pass spans {a}..{b}");
    }
    // The stepover holds between neighbours across the band (it does
    // not wrap: the last pass has no neighbour after it).
    for k in 0..rs.len() - 1 {
        let w = rs[k].iter().filter(|c| (1.5..=28.5).contains(&c.z)).map(|&c| nearest(c, &rs[k + 1])).fold(0.0, f64::max);
        assert!(w <= step + 0.025, "passes {k} and {} stand {w} apart", k + 1);
    }
}

/// One flight per pitch of an injection-screw section: the land at 10,
/// 45-degree flanks, the root at 8 (ball-centre radius 9 for a 1 mm
/// ball radius).
pub(super) const PITCH: f64 = 24.0;

pub(super) fn screw_section() -> Vec<Triangle> {
    let knots = [(0.0, 10.0), (8.0, 10.0), (10.0, 8.0), (20.0, 8.0), (22.0, 10.0), (24.0, 10.0)];
    screw(&knots, PITCH, 3, 120)
}

/// The root's band of ball-centre radii.
pub(super) const ROOT: (f64, f64) = (8.9, 9.1);

pub(super) fn in_root(q: Point3) -> bool {
    let r = cyl(q).1;
    (ROOT.0 - 1e-6..=ROOT.1 + 1e-6).contains(&r)
}

#[test]
fn a_radial_band_keeps_only_the_root_of_a_screw_and_says_the_lands_and_flanks_are_uncut() {
    let facets = screw_section();
    let tool = ball(2.0);
    let mut p = params(&tool, Some(1.0));
    p.window = Some((PITCH + 2.0, 3.0 * PITCH - 2.0));
    p.radial_band = Some(ROOT);
    let guide = helix(9.0, PITCH, PITCH, 3.0 * PITCH);
    let path = plan(&[guide], &facets, &p).expect("the root plans");
    no_swept_gouge(&path, &facets, 1.0);
    let rs = runs(&path, 1.0);
    assert!(!rs.is_empty());
    // Every cut centre rides the root: none stands over a flank or a land.
    for q in rs.iter().flatten() {
        assert!(in_root(*q), "a cut centre at radius {} over {q:?}", cyl(*q).1);
    }
    let left = path.notes.iter().find(|n| n.contains("the radial band keeps")).expect("the notes state the band");
    assert!(left.contains("ball-centre radii 8.900 to 9.100 mm"), "{left}");
    assert!(left.contains("above it") && left.contains("are left uncut"), "{left}");
    // The passes over the lands and the flanks are dropped whole: the
    // matched guide keeps each pass at one radius.
    assert!(!says(&path, "re-enter the radial band"), "{:?}", path.notes);
}

#[test]
fn a_pass_that_leaves_the_radial_band_ends_and_re_enters_after_a_lift_link() {
    // A guide three pitches long per turn crosses the flights: every
    // pass rides root, flank and land in turn.
    let facets = screw_section();
    let tool = ball(2.0);
    let mut p = params(&tool, Some(1.0));
    p.window = Some((PITCH + 2.0, 3.0 * PITCH - 2.0));
    p.radial_band = Some(ROOT);
    let guide = helix(9.0, 3.0 * PITCH, PITCH, 3.0 * PITCH);
    let path = plan(&[guide], &facets, &p).expect("the crossing passes plan");
    no_swept_gouge(&path, &facets, 1.0);
    assert!(says(&path, "re-enter the radial band"), "{:?}", path.notes);
    assert!(says(&path, "each re-entry takes a Lift link"), "{:?}", path.notes);
    let n = path.notes.iter().find_map(|l| l.split("steer ").nth(1)?.split(' ').next()?.parse::<usize>().ok());
    let n = n.expect("the notes state the pass count");
    let rs = runs(&path, 1.0);
    assert!(rs.len() > n, "{} stretches for {n} passes", rs.len());
    for q in rs.iter().flatten() {
        assert!(in_root(*q), "a cut centre at radius {} over {q:?}", cyl(*q).1);
    }
    // The band holds along every chord too, not only at its ends: the
    // centre radius sags between two ends, never below the band.
    for run in &rs {
        for w in run.windows(2) {
            for k in 1..8 {
                let s = k as f64 / 8.0;
                let q = Point3::new(w[0].x + (w[1].x - w[0].x) * s, w[0].y + (w[1].y - w[0].y) * s, w[0].z + (w[1].z - w[0].z) * s);
                assert!(in_root(q), "a chord sags to radius {} at {q:?}", cyl(q).1);
            }
        }
    }
    // No feed move leaves the band: every move at feed between two cut
    // centres stays at the root, and each stretch is entered by a
    // plunge after a rapid link.
    let mut prev: Option<(MoveKind, Option<Point3>)> = None;
    for m in &path.moves {
        let c = center_of(m, 1.0);
        if m.kind == MoveKind::Plunge {
            let before = prev.map(|(k, _)| k);
            assert!(matches!(before, None | Some(MoveKind::Rapid)), "a plunge after {before:?} at {:?}", m.to);
        }
        if let (Some((MoveKind::Feed | MoveKind::Plunge, Some(a))), MoveKind::Feed, Some(b)) = (prev, m.kind, c)
            && in_root(a)
            && !in_root(b)
        {
            // Leaving the band at feed is only the retract on the radial.
            let (ta, tb) = (cyl(a).0, cyl(b).0);
            assert!((ta - tb).abs() < 1e-6 && (a.z - b.z).abs() < 1e-6 && cyl(b).1 > cyl(a).1, "a feed leaves the band from {a:?} to {b:?}");
        }
        prev = Some((m.kind, c));
    }
}

#[test]
fn a_radial_band_that_holds_every_pass_changes_no_move() {
    let facets = body(|v, _| 8.0 + 0.05 * v, 0.0, 40.0, 10, 64);
    let tool = ball(4.0);
    let guide = helix(12.0, 50.0, 0.0, 40.0);
    let plain = plan(std::slice::from_ref(&guide), &facets, &params(&tool, Some(1.2))).expect("plain");
    let mut p = params(&tool, Some(1.2));
    p.radial_band = Some((0.5, 50.0));
    let banded = plan(&[guide], &facets, &p).expect("banded");
    assert_eq!(format!("{:?}", plain.moves), format!("{:?}", banded.moves));
    assert!(says(&banded, "the radial band 0.500 to 50.000 mm holds every pass whole"), "{:?}", banded.notes);
}

#[test]
fn an_empty_band_is_refused_by_name() {
    let tool = ball(4.0);
    let g = [helix(12.0, 60.0, 0.0, 40.0)];
    for (a, b) in [(30.0, 30.0), (40.0, 10.0), (f64::NAN, 10.0)] {
        let mut p = params(&tool, None);
        p.angular_band = Some((a, b));
        let e = refusal(&g, &cylinder(), &p);
        assert!(e.contains("Rotary Guided: the angular band from") && e.contains("degrees is empty"), "{e}");
    }
    let mut p = params(&tool, None);
    p.angular_band = Some((-10.0, 350.0));
    let e = refusal(&g, &cylinder(), &p);
    assert!(e.contains("covers a whole turn or more - leave the band unset"), "{e}");
    for (lo, hi) in [(12.0, 12.0), (14.0, 11.0), (-3.0, 0.0), (-3.0, 5.0), (1.0, f64::INFINITY)] {
        let mut p = params(&tool, None);
        p.radial_band = Some((lo, hi));
        let e = refusal(&g, &cylinder(), &p);
        assert!(e.contains("Rotary Guided: the radial band from") && e.contains("mm is empty"), "{e}");
    }
}

#[test]
fn a_band_that_leaves_no_pass_is_refused_by_name() {
    let tool = ball(4.0);
    let g = [helix(12.0, 60.0, 0.0, 40.0)];
    // Above every centre the part can hold: refused before any pass.
    let mut p = params(&tool, None);
    p.radial_band = Some((13.0, 20.0));
    let e = refusal(&g, &cylinder(), &p);
    assert!(e.contains("the radial band from 13.000 to 20.000 mm leaves no pass - no ball centre stands farther out than R 12.000 mm"), "{e}");
    // Below every centre (they stand at 12 over the radius-10 bar):
    // refused after the walk, naming the radii the passes met.
    let mut p = params(&tool, Some(1.5));
    p.radial_band = Some((3.0, 11.0));
    let e = refusal(&g, &cylinder(), &p);
    assert!(e.contains("the radial band from 3.000 to 11.000 mm leaves no pass - the passes' ball centres stand at radii 11.9"), "{e}");
    assert!(e.contains("state a band that meets them"), "{e}");
    // An angular band over the side of the part that holds only air:
    // the part is a quarter of the bar's skin (azimuths 0 to 90
    // degrees), the band stands clear of it (its radials, both ways
    // through the axis, stay more than 20 degrees off the skin).
    let n = 24;
    let quarter: Vec<_> = (0..n)
        .flat_map(|k| {
            let (a, b) = (TAU / 4.0 * k as f64 / n as f64, TAU / 4.0 * (k + 1) as f64 / n as f64);
            let (p, q, r, s) = (gp(10.0, a, 0.0), gp(10.0, b, 0.0), gp(10.0, b, 40.0), gp(10.0, a, 40.0));
            [Triangle::new(p, q, r), Triangle::new(p, r, s)]
        })
        .collect();
    let mut p = params(&tool, Some(1.5));
    p.angular_band = Some((110.0, 160.0));
    let straight = [vec![gp(12.0, 0.0, 2.0), gp(12.0, 0.0, 38.0)]];
    let e = refusal(&straight, &quarter, &p);
    assert!(e.contains("the angular band from 110.000 to 160.000 degrees leaves no pass - every pass in it stands in air"), "{e}");
}

/// A bar of radius 10 with a pocket `depth` deep from station 20 to
/// 30, flat between 160 and 200 degrees, its sides ramping out over 10
/// degrees: a ball dropping off the pocket's end wall jumps in radius,
/// and climbs out again at its far wall (a pocket the pass comes back
/// from: a step it never comes back from is an end, #7176).
fn pocketed(depth: f64) -> Vec<Triangle> {
    body(
        move |v, th| {
            let a = (th - TAU / 2.0).abs().to_degrees();
            let u = ((30.0 - a) / 10.0).clamp(0.0, 1.0);
            10.0 - depth * u * ((v - 20.0) / 0.25).clamp(0.0, 1.0).min(((30.0 - v) / 0.25).clamp(0.0, 1.0))
        },
        0.0,
        40.0,
        160,
        360,
    )
}

#[test]
fn every_pass_a_band_takes_is_guarded_as_it_is_taken() {
    // The band's passes reach into the pocket: the first that drops off
    // its end wall is refused by the jump guard when the family takes
    // it, at the grid station past the wall (the walk would read the
    // jump, or a contact, only later and between the grid stations).
    let tool = ball(4.0);
    let mut p = params(&tool, Some(3.0));
    p.angular_band = Some((120.0, 180.0));
    let g = vec![gp(12.0, 0.0, 2.0), gp(12.0, 0.0, 38.0)];
    let err = plan(&[g], &pocketed(6.0), &p).expect_err("the pocket's wall is refused");
    let e = err.to_string();
    assert!(e.contains("Rotary Guided: pass 5 jumps") && e.contains("at axial station 23.000 mm"), "{e}");
    let at = err.location().expect("the refusal names its station");
    assert!((at.z - 23.0).abs() < 1e-9, "the refusal stands at {at:?}, off the grid");
}

/// The ball-centre radius at `s` along the chord from `a` to `b`.
fn sag(a: Point3, b: Point3, s: f64) -> f64 {
    cyl(Point3::new(a.x + (b.x - a.x) * s, a.y + (b.y - a.y) * s, a.z + (b.z - a.z) * s)).1
}

#[test]
fn a_chord_that_sags_below_the_radial_band_is_cut_where_it_leaves() {
    // A helix over a finely faceted bar: every chord of a pass turns
    // about the axis, so it sags inside the circle its ends stand on.
    let facets = body(|_, _| 10.0, 0.0, 40.0, 4, 360);
    let tool = ball(4.0);
    let g = [helix(12.0, 30.0, 0.0, 40.0)];
    let plain = plan(&g, &facets, &params(&tool, Some(1.5))).expect("plain");
    let rs = runs(&plain, 2.0);
    let ends = rs.iter().flatten().map(|&q| cyl(q).1).fold(f64::INFINITY, f64::min);
    let deep = rs.iter().flat_map(|r| r.windows(2).map(|w| ends - sag(w[0], w[1], 0.5))).fold(0.0, f64::max);
    // The band's inner edge a third of the deepest sag under the ends:
    // the deeper chords dip below it, their ends do not.
    let lo = ends - deep / 3.0;
    let dips = rs.iter().any(|r| r.windows(2).any(|w| sag(w[0], w[1], 0.5) < lo - 1e-6));
    assert!(dips, "no chord of the plain program sags below {lo}");
    let mut p = params(&tool, Some(1.5));
    p.radial_band = Some((lo, 20.0));
    let path = plan(&g, &facets, &p).expect("banded");
    assert!(says(&path, "re-enter the radial band"), "{:?}", path.notes);
    for run in runs(&path, 2.0) {
        for w in run.windows(2) {
            for k in 0..=8 {
                let r = sag(w[0], w[1], k as f64 / 8.0);
                assert!(r >= lo - 1e-9, "a kept chord sags to {r}, below the band's {lo}");
            }
        }
    }
}

#[test]
fn an_angular_band_on_the_steep_screw_keeps_the_cusp_on_its_saddle() {
    use super::screw::{CORNER, HALF, K, skin, twisted_hex};
    // One flat of the #6461 steep screw, corner to corner: its saddle
    // folds concavely across the passes, so the band's passes close up
    // by the kernel's ridge read (#6461) as the whole turn's do.
    let facets = twisted_hex();
    let (tool, r, tol) = (ball(4.0), 2.0, 0.05);
    let mut p = params(&tool, None);
    p.angular_band = Some((0.0, 60.0));
    let guide = curve(CORNER, |v| K * v, -HALF, HALF, 200);
    let path = plan(&[guide], &facets, &p).expect("the banded screw plans");
    no_swept_gouge(&path, &facets, r);
    let (lo, hi) = (-1.5, 1.5);
    let near: Vec<Vec<Point3>> = runs(&path, r)
        .iter()
        .map(|run| run.iter().copied().filter(|c| c.z > lo - 2.0 * r && c.z < hi + 2.0 * r).collect())
        .collect();
    // The flat's points away from its corners (the band's end passes
    // ride the corners): azimuth 5 to 55 degrees past the guide.
    let on_flat = |q: &Point3| {
        let d = (q.y.atan2(q.x) - K * q.z).rem_euclid(TAU).to_degrees();
        (5.0..=55.0).contains(&d)
    };
    let pts: Vec<Point3> = skin(&facets, lo, hi).into_iter().filter(on_flat).collect();
    assert!(pts.len() > 400, "the pin read only {} points", pts.len());
    let (mut worst, mut at) = (0.0f64, Point3::ZERO);
    for &q in &pts {
        let d = near.iter().filter(|run| run.len() > 1).map(|run| nearest(q, run)).fold(f64::INFINITY, f64::min) - r;
        if d > worst {
            (worst, at) = (d, q);
        }
    }
    // Read 0.066 mm over 8 passes; with the ridge read off the band
    // takes 7 evenly spaced passes and leaves 0.091 (the cut end pass
    // keeps it nearer the cusp than the whole turn's 0.250).
    assert!(says(&path, "steer 8 passes"), "{:?}", path.notes);
    assert!(worst <= 1.5 * tol, "the saddle stands {worst:.3} mm outside every ball at {at:?} ({} passes)", near.len());
}

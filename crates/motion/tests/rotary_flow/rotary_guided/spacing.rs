//! The spacing laws of Rotary Guided (#6461): the stepover is held
//! between neighbouring pushed-out ball centres at every station. On
//! a body of revolution that is the uniform division of the turn; on
//! a lobed rotor's flanks the offsets close up, and the swept-ball
//! proof holds over every move. The lateral shift is carried through
//! the station frame as Rotary Flow carries it.
//!
//! Provenance: our own fixtures (radial height fields built here) and
//! plane geometry; nothing of vendor binaries.

use camcraft_motion::cl::MoveKind;
use camcraft_motion::geometry::{Point3, Triangle};

use super::parts::*;

/// A two-lobe rotor about world Z: lobe tips at radius 11, valleys at
/// 5, steep flanks between, the lobes wound one turn in `LEAD`.
const LEAD: f64 = 120.0;

fn lobe(v: f64, th: f64) -> f64 {
    let x = 2.0 * (th - TAU * v / LEAD);
    8.0 + 3.0 * (3.0 * x.cos()).tanh() / 3.0f64.tanh()
}

fn rotor() -> Vec<Triangle> {
    body(lobe, 0.0, 30.0, 10, 120)
}

#[test]
fn a_body_of_revolution_spaces_its_passes_uniformly() {
    let facets = body(|v, _| 8.0 + 0.05 * v, 0.0, 40.0, 10, 64);
    let tool = ball(4.0);
    let guide = helix(12.0, 50.0, 0.0, 40.0);
    let path = plan(&[guide], &facets, &params(&tool, Some(1.2))).expect("a revolution plans");
    assert!(says(&path, "evenly"), "{:?}", path.notes);
    let rs = runs(&path, 2.0);
    let n = rs.len();
    // Every neighbouring pair stands the same turn apart: 2 pi / n,
    // read at three stations (within the chord tolerance at R 10).
    for v in [2.0, 20.0, 38.0] {
        let th: Vec<f64> = rs.iter().map(|r| theta_at(r, v).expect("every pass reads the station")).collect();
        for k in 0..n {
            let d = (th[(k + 1) % n] - th[k]).rem_euclid(TAU);
            assert!((d - TAU / n as f64).abs() * 10.0 < 0.02, "gap {k} at station {v}: {d} vs {}", TAU / n as f64);
        }
    }
    // Read on the interior stations: at a pass's end the nearest point
    // of its neighbour is the neighbour's own end, not its normal foot.
    assert!(widest(&rs, 1.5, 38.5) <= 1.2 + 0.01);
}

#[test]
fn a_lobed_rotor_is_proved_and_holds_the_stepover_on_its_flanks() {
    let facets = rotor();
    let tool = ball(3.0);
    let step = 1.5;
    // The matched guide rides a lobe tip, off the model.
    let guide = curve(13.0, |v| TAU * v / LEAD, 0.0, 30.0, 120);
    let path = plan(&[guide], &facets, &params(&tool, Some(step))).expect("the rotor plans and is proved");
    no_gouge(&path, &facets, 1.5);
    no_swept_gouge(&path, &facets, 1.5);
    assert!(says(&path, "unevenly"), "{:?}", path.notes);
    let rs = runs(&path, 1.5);
    let n = rs.len();
    // The stepover holds between every neighbouring pair, flanks
    // included (the plain distance, not the kernel's): exact at the
    // kernel's stations, within the two passes' chord budgets (0.01
    // each) between them.
    let w = widest(&rs, 1.5, 28.5);
    assert!(w <= step + 0.025, "the passes stand {w} apart");
    // The developed step at the largest ball-centre radius (11 + r)
    // would spread on the flanks: there the kernel's offsets are
    // tighter than it, yet the passes stand nearly a stepover apart.
    let developed = step / 12.5;
    let th: Vec<f64> = rs.iter().map(|r| theta_at(r, 15.0).expect("station 15")).collect();
    let mut flank = false;
    for k in 0..n {
        let d = (th[(k + 1) % n] - th[k]).rem_euclid(TAU);
        let at = rs[k].iter().copied().find(|q| (q.z - 15.0).abs() < 0.5);
        let apart = at.map_or(0.0, |q| nearest(q, &rs[(k + 1) % n]));
        if d * 1.1 < developed && apart > 0.9 * step {
            flank = true;
        }
    }
    assert!(flank, "no flank closed the offsets below the developed step");
}

#[test]
fn a_lateral_shift_is_carried_as_rotary_flow_carries_it_and_zero_is_bit_for_bit() {
    // #6037's law: the tool axis stays parallel to the station radial,
    // the centre stands `d` beside it along axis x radial, and the ball
    // rests on the part (within the push-out's chord margin).
    let facets = cylinder();
    let tool = ball(4.0);
    let guide = helix(12.0, 60.0, 0.0, 40.0);
    let d = 1.5;
    let mut p = params(&tool, Some(1.5));
    p.lateral_shift = d;
    let path = plan(std::slice::from_ref(&guide), &facets, &p).expect("the shifted program plans");
    no_swept_gouge(&path, &facets, 2.0);
    assert!(says(&path, "Rotary Guided: the ball stands 1.500 mm beside the axis"), "{:?}", path.notes);
    let mut cuts = 0;
    for m in path.moves.iter().filter(|m| m.kind == MoveKind::Feed) {
        let (Some(c), Some(a)) = (center_of(m, 2.0), m.axis) else { continue };
        if cyl(c).1 > 14.5 {
            continue; // a retract toward the link cylinder
        }
        assert!(a[2].abs() < 1e-9, "the pose leans off the radial plane: {a:?}");
        let lateral = c.x * -a[1] + c.y * a[0];
        assert!((lateral - d).abs() < 1e-6, "the centre stands {lateral} beside the axis, not {d}");
        let gap = seg_dist(c, c, &facets);
        assert!((2.0 - 1e-6..=2.0 + 0.02).contains(&gap), "the ball stands {gap} off the part at {c:?}");
        cuts += 1;
    }
    assert!(cuts > 100, "the pin judged only {cuts} cut stations");
    // A shift of 0 is the unshifted frame, expression for expression.
    let mut q = params(&tool, Some(1.5));
    let a = plan(std::slice::from_ref(&guide), &facets, &q).expect("plans");
    q.lateral_shift = -0.0;
    let b = plan(std::slice::from_ref(&guide), &facets, &q).expect("plans");
    assert_eq!(a.moves.len(), b.moves.len());
    for (x, y) in a.moves.iter().zip(&b.moves) {
        assert_eq!([x.to.x, x.to.y, x.to.z].map(f64::to_bits), [y.to.x, y.to.y, y.to.z].map(f64::to_bits));
    }
    assert_eq!(a.notes, b.notes);
}

/// A bar of radius 10 with an axial groove about the +x radial, from
/// station 0 to 30: its floor at x = `f`, `b` either side, its flat
/// walls rising to the rim `a` either side.
fn grooved(a: f64, b: f64, f: f64) -> Vec<Triangle> {
    let xa = (100.0 - a * a).sqrt();
    let a0 = a.atan2(xa);
    let mut section = vec![p3(f, -b, 0.0), p3(f, b, 0.0)];
    let n = 360;
    for k in 0..=n {
        section.push(gp(10.0, a0 + (TAU - 2.0 * a0) * k as f64 / n as f64, 0.0));
    }
    section.push(p3(f, -b, 0.0));
    let up = |q: Point3| p3(q.x, q.y, 30.0);
    let mut t = Vec::new();
    for w in section.windows(2) {
        t.push(Triangle::new(w[0], w[1], up(w[1])));
        t.push(Triangle::new(w[0], up(w[1]), up(w[0])));
    }
    t
}

/// The ball centre over the radial at azimuth `th`, station `v`: the
/// largest radius whose ball touches the mesh, read by a plain march
/// in from radius 20 and a bisection (never the kernel's drop).
fn dropped(facets: &[Triangle], th: f64, v: f64, r: f64) -> Point3 {
    let mut t = 20.0;
    loop {
        let d = seg_dist(gp(t, th, v), gp(t, th, v), facets);
        if d <= r || t <= 0.0 {
            break;
        }
        t -= (d - r).max(1e-3);
    }
    let (mut lo, mut hi) = (t, t + 1e-3);
    for _ in 0..30 {
        let m = 0.5 * (lo + hi);
        if seg_dist(gp(m, th, v), gp(m, th, v), facets) <= r {
            lo = m;
        } else {
            hi = m;
        }
    }
    gp(lo, th, v)
}

#[test]
fn a_groove_between_two_passes_is_visited_not_stepped_over() {
    // A groove 6 mm wide at the rim, 7 mm deep, its flat walls wedging
    // the 2 mm ball 3.4 mm under the rim. The guide puts pass 1 on the
    // groove's near wall: one stepover of arc on, the far wall stands
    // within the stepover of pass 1, while the groove's bottom between
    // stands 3.4 mm from it - a search that tried that offset first
    // and grew from it stepped over the bottom. Read on the true
    // ball-centre surface (a plain drop, not the kernel's), every
    // centre across the groove stands within the stepover (plus the
    // chord margin) of a pass.
    let facets = grooved(3.0, 1.0, 3.0);
    let tool = ball(4.0);
    let step = 3.0;
    let across: Vec<Point3> = (-30..=30).map(|k| dropped(&facets, 0.01 * k as f64, 15.0, 2.0)).collect();
    let guide = vec![gp(12.0, -0.1, 2.0), gp(12.0, -0.1, 28.0)];
    let path = plan(&[guide], &facets, &params(&tool, Some(step))).expect("the grooved bar plans");
    no_swept_gouge(&path, &facets, 2.0);
    let rs = runs(&path, 2.0);
    for &c in &across {
        let d = rs.iter().map(|r| nearest(c, r)).fold(f64::INFINITY, f64::min);
        assert!(d <= step + 0.02, "the centre {c:?} stands {d} from every pass");
    }
}

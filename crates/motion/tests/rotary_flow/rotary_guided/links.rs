//! The link options of Rotary Guided (#6464): both ways (zigzag) and
//! the in-cut spiral end link, each off by default. Both ways runs
//! every pass end to end, alternating along the axis, with a short
//! Lift at the part's end, and each pass cuts the sense the notes
//! state for it (the #6288 reading, `det[a, c, t]`). The spiral link
//! stays in the cut at each end, every link proved; an end the ramp
//! cannot prove takes the Lift hop, said in the notes.
//!
//! Provenance: our own fixtures (a cylinder, an obliquely cut bar);
//! nothing of vendor binaries.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::RotaryGuidedLinks;

use super::parts::*;

/// The hand-change twist of `guides` (left below 20, right above).
fn hand_change(v: f64) -> f64 {
    0.004 * (v - 20.0) * (v - 20.0)
}

/// The #6288 reading of one chord: climb is `det[a, c, t] > 0`, with
/// `a` the radial out, `c` the passes' advance (+theta), `t` the
/// travel. `None` for a chord with no sense.
fn climb_of(a: Point3, b: Point3) -> Option<bool> {
    let (th, _) = cyl(a);
    let det = p3(th.cos(), th.sin(), 0.0).dot(p3(-th.sin(), th.cos(), 0.0).cross(b - a));
    (det.abs() > 1e-9).then_some(det > 0.0)
}

/// The cut moves' ball centres, split into passes where the axial
/// travel turns (a run's own end, or a spiral link's turn at an end).
fn passes(path: &Toolpath, r: f64) -> Vec<Vec<Point3>> {
    let mut out: Vec<Vec<Point3>> = Vec::new();
    for run in runs(path, r) {
        let mut cur: Vec<Point3> = Vec::new();
        let mut dir = 0.0f64;
        for q in run {
            if let Some(&p) = cur.last() {
                let d = (q.z - p.z).signum();
                if q.z != p.z && dir != 0.0 && d != dir {
                    // The turn's own station opens the next pass too.
                    out.push(std::mem::replace(&mut cur, vec![p]));
                }
                if q.z != p.z {
                    dir = d;
                }
            }
            cur.push(q);
        }
        out.push(cur);
    }
    out
}

/// The axial span of a pass.
fn span(pass: &[Point3]) -> (f64, f64) {
    pass.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| (a.min(q.z), b.max(q.z)))
}

fn count(path: &Toolpath, kind: MoveKind) -> usize {
    path.moves.iter().filter(|m| m.kind == kind).count()
}

#[test]
fn both_ways_alternates_every_pass_end_to_end_at_the_stated_sense() {
    let facets = cylinder();
    let tool = ball(4.0);
    let guide = curve(12.0, hand_change, 0.0, 40.0, 400);
    for climb in [true, false] {
        let mut p = params(&tool, Some(2.0));
        (p.climb, p.links) = (climb, RotaryGuidedLinks::BothWays);
        let path = plan(std::slice::from_ref(&guide), &facets, &p).expect("both ways plans and is proved");
        no_swept_gouge(&path, &facets, 2.0);
        let (first, second) = if climb { ("climb", "conventional") } else { ("conventional", "climb") };
        let said = format!("odd passes cut {first}, even passes {second} - the axial travel changes sign each pass");
        assert!(says(&path, &said), "{:?}", path.notes);
        assert!(says(&path, "both ways - each pass is linked to the next by a short Lift at the part's end"));
        let rs = runs(&path, 2.0);
        assert!(says(&path, &format!("steer {} passes", rs.len())), "{} runs: {:?}", rs.len(), path.notes);
        for (k, run) in rs.iter().enumerate() {
            // End to end, and the other way from the pass before.
            let (lo, hi) = span(run);
            assert!(lo.abs() < 1e-6 && (hi - 40.0).abs() < 1e-6, "pass {} spans {lo}..{hi}", k + 1);
            let up = |r: &[Point3]| r[r.len() - 1].z > r[0].z;
            assert_eq!(up(run), up(&rs[0]) == (k % 2 == 0), "pass {} runs the way of the pass before", k + 1);
            // The stated sense on every chord: odd passes (k even here)
            // the stated one, even passes the other.
            let want = climb == (k % 2 == 0);
            for w in run.windows(2) {
                assert_eq!(climb_of(w[0], w[1]), Some(want), "pass {} at {:?}", k + 1, w[0]);
            }
        }
        // The link is short: every rapid after the opening indexes on
        // the hop cylinder at one end of the part.
        for m in path.moves.iter().filter(|m| m.kind == MoveKind::Rapid).skip(1) {
            let c = center_of(m, 2.0).expect("a posed rapid");
            assert!(c.z.abs() < 1e-6 || (c.z - 40.0).abs() < 1e-6, "a link rapid leaves the end at {c:?}");
        }
    }
}

#[test]
fn spiral_links_stay_in_the_cut_at_every_end() {
    let facets = cylinder();
    let tool = ball(4.0);
    let mut p = params(&tool, Some(2.0));
    p.links = RotaryGuidedLinks::Spiral;
    let path = plan(&[helix(12.0, 60.0, 0.0, 40.0)], &facets, &p).expect("the spiral plans and is proved");
    no_swept_gouge(&path, &facets, 2.0);
    // One plunge and one rapid: the opening. The tool never leaves the
    // cut until the exit.
    assert_eq!((count(&path, MoveKind::Rapid), count(&path, MoveKind::Plunge)), (1, 1), "{:?}", path.notes);
    let ps = passes(&path, 2.0);
    let n = ps.len();
    assert!(says(&path, &format!("steer {n} passes")), "{n} passes: {:?}", path.notes);
    assert!(says(&path, &format!("{} of {} end links stay in the cut", n - 1, n - 1)), "{:?}", path.notes);
    for (k, pass) in ps.iter().enumerate() {
        let (lo, hi) = span(pass);
        assert!(lo.abs() < 1e-6 && (hi - 40.0).abs() < 1e-6, "pass {} spans {lo}..{hi}", k + 1);
        // Odd passes climb (the stated sense), even passes conventional;
        // the link's own chords run around the end and state none.
        for w in pass.windows(2).filter(|w| (w[1].z - w[0].z).abs() > 1e-9) {
            assert_eq!(climb_of(w[0], w[1]), Some(k % 2 == 0), "pass {} at {:?}", k + 1, w[0]);
        }
    }
    // Every centre rides the ground: the ball radius plus the margin
    // off the cylinder, links included.
    for &q in ps.iter().flatten() {
        let d = seg_dist(q, q, &facets);
        assert!((2.0 - 1e-6..=2.0 + 0.03).contains(&d), "the ball stands {d} off the part at {q:?}");
    }
}

/// A bar of radius 10 from station 0 to 40 whose far end is a fork
/// (a clevis): a slot 6 mm wide across the whole bar, between the
/// planes `y = -3` and `y = 3`, from station 33.7 to the end. The two
/// prongs are the bar's segments past `|y| = 3`.
fn clevis() -> Vec<Triangle> {
    const FLOOR: f64 = 33.7;
    let mut t = body(|_, _| 10.0, 0.0, FLOOR, 17, 96);
    let (w, n) = (3.0f64, 48);
    let half = (w / 10.0).asin();
    for side in [1.0f64, -1.0] {
        // The prong's arc from azimuth `half` to `pi - half` (mirrored
        // for the lower prong), its flat wall at `y = side * w`, and
        // its end cap at station 40.
        let th = |j: usize| half + (std::f64::consts::PI - 2.0 * half) * j as f64 / n as f64;
        let at = |j: usize, v: f64| {
            let q = gp(10.0, th(j), v);
            p3(q.x, side * q.y, v)
        };
        let mid = p3(0.0, side * 6.5, 40.0);
        for j in 0..n {
            let (a, b, c, d) = (at(j, FLOOR), at(j + 1, FLOOR), at(j + 1, 40.0), at(j, 40.0));
            t.push(Triangle::new(a, b, c));
            t.push(Triangle::new(a, c, d));
            t.push(Triangle::new(mid, at(j, 40.0), at(j + 1, 40.0)));
        }
        let x = 10.0 * half.cos();
        let (a, b, c, d) = (p3(x, side * w, FLOOR), p3(-x, side * w, FLOOR), p3(-x, side * w, 40.0), p3(x, side * w, 40.0));
        t.push(Triangle::new(a, b, c));
        t.push(Triangle::new(a, c, d));
        t.push(Triangle::new(mid, p3(x, side * w, 40.0), p3(-x, side * w, 40.0)));
    }
    t
}

#[test]
fn a_blocked_end_takes_the_lift_hop_and_says_so() {
    // The passes in the fork's slot end where the slot floor leaves the
    // ball's reach (station 35); their neighbours on the prongs run to
    // 40. A link between the two would cross the slot's air, so it
    // cannot ride the end ground: it hops.
    let facets = clevis();
    let tool = ball(4.0);
    let mut p = params(&tool, Some(2.0));
    p.links = RotaryGuidedLinks::Spiral;
    let path = plan(&[helix(12.0, 1.0e4, 0.0, 38.0)], &facets, &p).expect("the clevis plans and is proved");
    no_swept_gouge(&path, &facets, 2.0);
    let hops: Vec<&String> = path.notes.iter().filter(|n| n.contains("it takes the Lift hop")).collect();
    assert!(!hops.is_empty(), "no end link hopped: {:?}", path.notes);
    for h in &hops {
        assert!(h.contains("the end ground holds air at axial station"), "{h}");
    }
    let n = path.notes.iter().find_map(|l| l.split("steer ").nth(1)?.split(' ').next()?.parse::<usize>().ok());
    let n = n.expect("the notes state the pass count");
    let kept = n - 1 - hops.len();
    assert!(kept > 0 && says(&path, &format!("{kept} of {} end links stay in the cut", n - 1)), "{:?}", path.notes);
    // One plunge to open, and one for each hop: every other link stays
    // in the cut.
    assert_eq!(count(&path, MoveKind::Plunge), 1 + hops.len(), "{:?}", path.notes);
    hops_leave_the_cut_at_feed(&path, 2.0);
}

/// Every hop leaves the cut by a feed retract along its radial to the
/// hop cylinder (radius 16 here) before any rapid: no rapid starts in
/// the cut.
fn hops_leave_the_cut_at_feed(path: &Toolpath, r: f64) {
    let opening = path.moves.iter().position(|m| m.kind == MoveKind::Plunge).expect("the opening plunge");
    for (i, w) in path.moves.windows(2).enumerate().skip(opening) {
        if w[1].kind == MoveKind::Rapid && w[0].kind != MoveKind::Rapid {
            let c = center_of(&w[0], r).expect("a posed move");
            assert_eq!(w[0].kind, MoveKind::Feed, "move {} before a rapid is not a feed", i + 1);
            assert!((cyl(c).1 - 16.0).abs() < 1e-6, "a rapid starts at radius {} (move {}), in the cut", cyl(c).1, i + 2);
        }
    }
}

#[test]
fn spiral_links_ride_a_lobed_rotors_flanks_and_are_proved() {
    // `spacing`'s two-lobe rotor (tips 11, valleys 5, steep flanks),
    // with a stepover near the ball's diameter: the end links cross
    // the flanks between neighbouring passes, every one proved.
    const LEAD: f64 = 120.0;
    let lobe = |v: f64, th: f64| {
        let x = 2.0 * (th - TAU * v / LEAD);
        8.0 + 3.0 * (3.0 * x.cos()).tanh() / 3.0f64.tanh()
    };
    let facets = body(lobe, 0.0, 30.0, 10, 120);
    let tool = ball(3.0);
    let mut p = params(&tool, Some(2.5));
    p.links = RotaryGuidedLinks::Spiral;
    let guide = curve(13.0, |v| TAU * v / LEAD, 0.0, 30.0, 120);
    let path = plan(&[guide], &facets, &p).expect("the rotor's spiral plans and is proved");
    no_swept_gouge(&path, &facets, 1.5);
    assert_eq!(count(&path, MoveKind::Plunge), 1, "{:?}", path.notes);
    let n = passes(&path, 1.5).len();
    assert!(says(&path, &format!("steer {n} passes")), "{n} passes: {:?}", path.notes);
    assert!(says(&path, &format!("{} of {} end links stay in the cut", n - 1, n - 1)), "{:?}", path.notes);
}

#[test]
fn an_air_split_inside_a_spiral_pass_keeps_its_lift_link() {
    // The parted bar: every pass splits at the gap. Under Spiral only
    // the links between passes ride the ends; each split keeps a Lift.
    let mut facets = body(|_, _| 10.0, 0.0, 15.5, 5, 64);
    facets.extend(body(|_, _| 10.0, 24.5, 40.0, 5, 64));
    let tool = ball(4.0);
    let mut p = params(&tool, Some(2.0));
    p.links = RotaryGuidedLinks::Spiral;
    let path = plan(&[helix(12.0, 80.0, 0.0, 40.0)], &facets, &p).expect("the parted bar plans");
    no_swept_gouge(&path, &facets, 2.0);
    let n = path.notes.iter().find_map(|l| l.split("steer ").nth(1)?.split(' ').next()?.parse::<usize>().ok());
    let n = n.expect("the notes state the pass count");
    assert!(says(&path, &format!("{n} air gap(s) split passes - each gap takes a Lift link")), "{:?}", path.notes);
    assert!(says(&path, &format!("{} of {} end links stay in the cut", n - 1, n - 1)), "{:?}", path.notes);
    // One plunge to open, one after each gap's Lift.
    assert_eq!(count(&path, MoveKind::Plunge), 1 + n, "{:?}", path.notes);
    hops_leave_the_cut_at_feed(&path, 2.0);
}

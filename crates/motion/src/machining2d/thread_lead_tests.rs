//! Pins for the flank-clearance law of the lead arcs beside a boss (#987): each accepted ride keeps its teeth inside the thread form of its own lead, both forms and every start count, and a lead past the law is refused by name.
//!
//! Provenance: the law is the V-form geometry [`super::thread_lead_law`]
//! states; the measure here is our own, taken off the posted moves.

use crate::cl::{ThreadHand, Toolpath};

use super::thread_mill::{thread_mill, ThreadForm, ThreadParams, ThreadPasses, MAX_THREAD_STARTS};
use super::thread_tests::params;

/// The review's probe (#987): a right-hand climb boss thread at pitch 3
/// on a 2.75 mm radius boss with a 6 mm mill, `starts` starts.
fn boss(form: ThreadForm, starts: u8) -> ThreadParams {
    let mut p = params(1, true, ThreadHand::Right, true);
    p.form = form;
    p.pitch = 3.0;
    p.tool_diameter = 6.0;
    p.holes[0].radius = 2.75;
    p.passes = ThreadPasses { starts, ..ThreadPasses::default() };
    p.infeed = 0.3;
    p.clearance_z = 100.0;
    p
}

/// The worst shortfall, mm, of a lead arc's radial back-out against the
/// back-out its axial error off the finished helix needs while the tooth
/// crest is still inside the boss: `min(off / tan(half the form angle),
/// pass depth) - backed out`. Not above zero when each tooth stays inside
/// the form on each lead arc.
fn shortfall(p: &ThreadParams, path: &Toolpath) -> f64 {
    let c = p.holes[0].xy;
    let (major, r) = (p.holes[0].radius, p.tool_diameter * 0.5);
    let rho = |x: f64, y: f64| (x - c.x).hypot(y - c.y);
    let k = 1.0 / p.form.half_angle_deg().to_radians().tan();
    let sense = if p.rising() { 1.0 } else { -1.0 } * if p.ccw() { 1.0 } else { -1.0 };
    let rate = p.lead() / std::f64::consts::TAU * sense;
    let mut worst = f64::NEG_INFINITY;
    for (i, m) in path.moves.iter().enumerate() {
        let Some(arc) = m.arc else { continue };
        if (arc.center.x - c.x).hypot(arc.center.y - c.y) < 1e-9 {
            continue; // the helix itself, or the transfer round the axis
        }
        if (m.to.z - m.from.z).abs() < 1e-12 {
            continue; // a flat arc is no lead
        }
        let on_helix = |n: Option<&crate::cl::Move>| n.is_some_and(|n| n.arc.is_some_and(|a| (a.center.x - c.x).hypot(a.center.y - c.y) < 1e-9));
        let on_circle = if on_helix(path.moves.get(i + 1)) { m.to } else { m.from };
        let big = rho(on_circle.x, on_circle.y);
        // Beside a boss the crests stand `depth` inside its major circle;
        // in a hole the lead never leaves the helix, so no cap applies.
        let depth = if p.external { major + r - big } else { f64::INFINITY };
        let th0 = (on_circle.y - c.y).atan2(on_circle.x - c.x);
        for j in 1..200 {
            let Some(q) = arc.point_at(m.from, m.to, f64::from(j) / 200.0) else { continue };
            let mut dth = (q.y - c.y).atan2(q.x - c.x) - th0;
            dth -= (dth / std::f64::consts::TAU).round() * std::f64::consts::TAU;
            let off = (q.z - (on_circle.z + rate * dth)).abs();
            worst = worst.max((k * off).min(depth) - (rho(q.x, q.y) - big).abs());
        }
    }
    worst
}

/// The posted path stands on the micron lattice; the law is exact.
const SLACK: f64 = 1e-5;

/// The review's probe, red before the law: 8 starts of a Whitworth boss
/// thread put the lead arcs short of the form (0.074 mm at the midpoint
/// of a final-pass lead), and the generator posted them. The ISO form of
/// the same thread at 7 starts clears.
#[test]
fn a_whitworth_lead_past_the_flank_law_is_refused_by_name() {
    let w = boss(ThreadForm::Whitworth55, 8);
    match thread_mill(&w) {
        Ok(path) => panic!("posted a lead {} mm short of the Whitworth form", shortfall(&w, &path)),
        Err(e) => {
            let m = format!("{e:?}");
            assert!(m.contains("24 mm lead") && m.contains("55-degree Whitworth flank") && m.contains("fewer starts"), "{m}");
        }
    }
    let iso = boss(ThreadForm::Iso60, 7);
    let path = thread_mill(&iso).expect("the ISO control clears its form");
    assert!(shortfall(&iso, &path) <= SLACK, "{}", shortfall(&iso, &path));
}

/// Both forms, every allowed start count, climb and conventional, both
/// hands: a ride is posted only when its lead arcs keep the form, and
/// each refusal is the flank law's. The boundary is pinned: on this boss
/// the ISO form takes 7 starts and refuses 8, the Whitworth form takes 6
/// and refuses 7 and 8. Measured on the posted path before the law, the
/// ISO 8-start lead was 0.077 mm short and the Whitworth 7-start lead
/// 0.096 mm short, so neither refusal is a margin of the law's own.
#[test]
fn every_posted_boss_lead_keeps_its_form_and_the_boundary_is_pinned() {
    for form in ThreadForm::ALL {
        let mut posted = Vec::new();
        for starts in 1..=MAX_THREAD_STARTS {
            for hand in ThreadHand::ALL {
                for climb in [true, false] {
                    let p = ThreadParams { hand, climb, ..boss(form, starts) };
                    match thread_mill(&p) {
                        Ok(path) => {
                            let s = shortfall(&p, &path);
                            assert!(s <= SLACK, "{form:?} {starts} {hand:?} {climb}: {s} mm short");
                            posted.push(starts);
                        }
                        Err(e) => assert!(format!("{e:?}").contains("lead arc"), "{form:?} {starts}: {e:?}"),
                    }
                }
            }
        }
        posted.dedup();
        let last: u8 = match form {
            ThreadForm::Iso60 => 7,
            ThreadForm::Whitworth55 => 6,
        };
        assert_eq!(posted, (1..=last).collect::<Vec<u8>>(), "{form:?}");
    }
}

/// A hole's lead-in leaves the axis on the helix itself, so no lead in a
/// hole meets the law: 8 starts of either form are posted.
#[test]
fn a_hole_lead_is_on_the_helix_at_every_start_count() {
    for form in ThreadForm::ALL {
        let mut p = boss(form, MAX_THREAD_STARTS);
        p.external = false;
        p.holes[0].radius = 5.0;
        // #9122: deeper than the quarter of the 24 mm lead that the lead-in climbs.
        p.holes[0].floor_z = -12.0;
        let path = thread_mill(&p).expect("a hole thread of 8 starts");
        assert!(shortfall(&p, &path) <= SLACK, "{form:?}");
    }
}

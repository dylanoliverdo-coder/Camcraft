//! The swept-ball and approach proofs (review of PR #3630): safe
//! stations do not prove a safe cut. Every emitted move - the flow
//! chords, the plunges, the retracts, the links and the exit - is
//! judged as a swept ball, and a move that no proof clears refuses
//! the program by name.

use camcraft_motion::cl::MoveKind;
use camcraft_motion::geometry::Triangle;
use camcraft_motion::multiaxis::{rotary_flow, AxisControl};

use crate::fixture::*;

#[test]
fn every_move_of_the_rotor_sweeps_the_ball_clear_of_the_part() {
    // The review's own fixture: the 72-station, three-turn rotor. Each
    // endpoint passed the station pin before, yet the chord between
    // two pushed-out stations dipped 0.0065 mm into the floor.
    let facets = groove(N_CIRC, TURNS, 0.0);
    let chains = root_pair(N_CIRC, TURNS, 0.0);
    let tool = ball(2.0);
    let path = rotary_flow(
        &chains,
        &facets,
        &stated_axis(),
        &params(&tool, Some(0.9)),
        &AxisControl::default(),
    )
    .unwrap();
    no_swept_gouge(&path, &facets, 1.0);
    // The pin reaches the cut: the swept moves include the flow
    // chords, not only the links.
    let feeds = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).count();
    assert!(feeds > 1000, "the pin judged only {feeds} feed moves");
}

#[test]
fn a_radial_plunge_through_an_overhang_is_refused_by_name() {
    // The review's reproduction: a facet hangs over the first flow
    // station, between it and the 16 mm clearance cylinder. The radial
    // plunge from (16, 0, 0) toward (11, 0, 0) ran through it. Since
    // #6600 no station stands below the radial drop's touch, so the
    // first station rides over the facet and the plunge clears it; the
    // chord down to the next station under the facet's edge is then
    // refused, by name, under the facet's edge (docs/decisions/6600-*).
    let mut facets = groove(N_CIRC, TURNS, 0.0);
    facets.push(Triangle::new(
        p3(13.5, -0.5, -0.5),
        p3(13.5, 0.5, -0.5),
        p3(13.5, 0.0, 0.5),
    ));
    let chains = root_pair(N_CIRC, TURNS, 0.0);
    let tool = ball(2.0);
    let mut q = params(&tool, Some(0.9));
    q.clearance = 16.0;
    // The overhang stands over the as-picked entry: the conventional
    // walk of this band (#6288), so the program opens under it.
    q.climb = false;
    let got = rotary_flow(&chains, &facets, &stated_axis(), &q, &AxisControl::default());
    let e = match got {
        Ok(path) => panic!(
            "the kernel posted a path through the overhang: {} moves",
            path.moves.len()
        ),
        Err(e) => e,
    };
    let msg = format!("{e}");
    assert!(
        msg.contains("sweeps the ball") && msg.contains("material stands over the flow line"),
        "the refusal does not name the overhang: {msg}"
    );
    assert!(!msg.contains("smaller ball"), "a smaller ball does not reach under it: {msg}");
    // Under the facet: below its plane, and within one ball radius
    // (1 mm) of its 0.5 mm half-width - the jump's low station stands
    // at the edge of the facet's shadow, not on the plunge's own line.
    let at = e.location().expect("the refusal names its spot");
    assert!(
        at.x > 8.0 && at.x < 13.5 && at.y.abs() < 0.5 + 1.0,
        "the refusal stands at {at:?}, not under the overhang"
    );
}

#[test]
fn a_mid_pass_overhang_is_refused_not_posted_under_the_shank() {
    // The same floating facet, turned half a turn about the axis and
    // raised by the groove's own lead, so it hangs over the flow line
    // INSIDE the pass, not over its first station. On main 035dd9b73
    // the stations under it were accepted (the ball clears the facet)
    // and the program was POSTED with the radial shank above those
    // balls running through the facet (#6600). Since the floor no
    // station stands under it: the band is refused by name, nothing
    // posted.
    let mut facets = groove(N_CIRC, TURNS, 0.0);
    let th = std::f64::consts::PI;
    let at = |dy: f64, dz: f64| {
        let p = gp(13.5, th, law(th) + dz);
        p3(p.x - dy * th.sin(), p.y + dy * th.cos(), p.z)
    };
    let overhang = Triangle::new(at(-0.5, -0.5), at(0.5, -0.5), at(0.0, 0.5));
    facets.push(overhang);
    let chains = root_pair(N_CIRC, TURNS, 0.0);
    let tool = ball(2.0);
    let mut q = params(&tool, Some(0.9));
    q.clearance = 16.0;
    let e = match rotary_flow(&chains, &facets, &stated_axis(), &q, &AxisControl::default()) {
        Ok(path) => {
            // What main posted: the shank (12 mm up the move's own
            // axis from the ball centre) of how many cut moves passes
            // within a ball radius of the overhang.
            let hits = path
                .moves
                .iter()
                .filter(|m| m.kind != MoveKind::Rapid)
                .filter(|m| {
                    let (c, ax) = (center_of(m, 1.0).unwrap(), m.axis.unwrap());
                    let top = p3(c.x + 12.0 * ax[0], c.y + 12.0 * ax[1], c.z + 12.0 * ax[2]);
                    seg_dist(c, top, &[overhang]) < 1.0
                })
                .count();
            panic!(
                "the kernel posted {} moves; the radial shank of {hits} runs through the overhang",
                path.moves.len()
            )
        }
        Err(e) => e,
    };
    let msg = format!("{e}");
    assert!(msg.contains("material stands over the flow line"), "the refusal does not name the overhang: {msg}");
    // At the facet: on its side of the axis, within its half-width
    // plus one ball radius (the jump's ends stand at its shadow edge).
    let at = e.location().expect("the refusal names its spot");
    assert!(at.x < -8.0 && at.y.abs() < 0.5 + 1.0, "the refusal stands at {at:?}");
}

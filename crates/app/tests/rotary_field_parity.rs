//! Rotary field parity on the app's own fixtures (M13.1, the rotary
//! lift): each rotary kind's cached program - Contour and Offset on
//! the standing d12.4 bar, Parallel and Flow on the laid one, the
//! ball a BN-0600 (`common::rotary_bar`) - chorded through
//! `Stock::simulate_rotary` about the axis `fixture::rotary_axis_of`
//! fits, against the radial law written independently here: the
//! union of the balls and flutes the controller's lerp places (tip on
//! its chord, the letters each on their own line), sampled densely.
//! Column tops are read from the law the way the field reads them -
//! MARCHED DOWN FROM THE UNCUT SKIN to the first steel (a standing
//! bar's rings bore tunnels under its cap; the sweep's lowest reach
//! over a column is a tunnel floor, not the column's top - measured
//! 2026-11-06 on the Offset ladder at (-1.75, -5.25): reach 3.31
//! under 2 mm of standing steel and the cap). Sphere-cut floors must
//! agree within the pre-pass's centre sag plus `FIELD_VERDICT_EPS`
//! plus the law's own sampling sag; a column the sweep never reaches
//! from above must stand at its uncut top; the steel/air sign at every
//! probed cell centre must agree off the swept skin by more than the
//! flute's chord-class displacement band; both consumers must route
//! (the eye cuts the lifted kinds and refuses the rest by name, the
//! column verdict refuses every kind by name). Provenance: our own
//! fixtures and engines; nothing from vendor binaries.
//!
//! Gate map (M4.4): covers app::stock_sim, sim::stock_sim (plan_program's rotary
//! clause, stock_sim::rotary), app::stock_view, app::fixture, sim::fixture, and
//! app::operation's RotaryFlow arm (the Flow fixture's generate) and
//! its RotaryGuided arm (#6462, the Guided fixture's generate).

mod common;
#[path = "rotary_field_parity/radial_law.rs"]
mod radial_law;

use camcraft_app::cl::Move;
use camcraft_app::geometry::Point3;
use flecs_ecs::prelude::World;
use camcraft_app::stock_sim::{
    rotary_kind_lift, rotary_pose_tol, simulate_document, simulate_rotary_slice, SimOp, FIELD_VERDICT_EPS,
    ROTARY_VERDICT_REFUSAL,
};
use camcraft_app::stock_view::field_view;
use common::rotary_bar::{field_stock, params, program, run, world_for, world_for_stated, Kind, BAR_R, CELL, HALF_L, R};
use radial_law::{law_floor, Floor, RadialLaw, H};

/// The verdict-class chord sag at the tool's farthest point.
const POSE_TOL: f64 = 1e-4;

/// The uncut stock's top over (x, y), `None` outside its footprint.
fn uncut_top(lying: bool, x: f64, y: f64) -> Option<f64> {
    if lying {
        (x.abs() < HALF_L - 1.0 && y.abs() < BAR_R - 2.0 * CELL).then(|| (BAR_R * BAR_R - y * y).sqrt())
    } else {
        // The flat end cap is exact over every column inside the
        // stock polygon; the ring's sphere leaves its floor under the
        // cap only in the annulus just inside the skin.
        (x.hypot(y) < BAR_R - 0.3).then_some(HALF_L)
    }
}

/// Whether a probe sits inside the uncut bar, off its tessellated skin.
fn in_bar(lying: bool, p: Point3) -> bool {
    let (ax, rho) = if lying { (p.x, p.y.hypot(p.z)) } else { (p.z, p.x.hypot(p.y)) };
    ax.abs() < HALF_L - CELL && rho < BAR_R - CELL && rho > BAR_R - 2.5
}

fn parity(kind: Kind) {
    let world = world_for(kind);
    parity_on(&world, kind.lying(), &format!("{kind:?}"));
}

/// The same parity about a world the caller built (#2772 parts 1-2:
/// the STATED axis of a mounted machine, judged against the same
/// facets, carried by the same consumers).
fn parity_on(world: &World, lying: bool, label: &str) {
    let (moves, _) = program(world);
    let (f, stats, wall) = run(world, CELL, POSE_TOL);
    let uncut = field_stock(world, CELL);
    let law_sag = H * H / (8.0 * R);
    let bound = stats.center_sag + FIELD_VERDICT_EPS + law_sag;
    let band = (R + BAR_R) * stats.half_angle + law_sag + FIELD_VERDICT_EPS;
    let per = wall.as_secs_f64() * 1e3 / stats.sub_chords.max(1) as f64;
    println!(
        "{label}: {} moves, {} turning -> {} sub-chords, half-angle {:.3e}, centre sag {:.3e}, wall {:.2?} ({per:.3} ms/sub-chord)",
        moves.len(), stats.turning_moves, stats.sub_chords, stats.half_angle, stats.center_sag, wall
    );
    assert!(stats.center_sag <= POSE_TOL);
    let oracle = RadialLaw::new(&moves);
    let n = (BAR_R / CELL) as i32 + 1;
    let (x_lo, x_hi) = if lying { (-(HALF_L / CELL) as i32, (HALF_L / CELL) as i32) } else { (-n, n) };
    let (mut worst, mut tops, mut flutes, mut standing, mut grazing, mut slivers) = (0.0f64, 0usize, 0usize, 0usize, 0usize, 0usize);
    for j in -n..=n {
        for i in x_lo..=x_hi {
            let (x, y) = ((i as f64 + 0.5) * CELL, (j as f64 + 0.5) * CELL);
            if uncut_top(lying, x, y).is_none() {
                continue;
            }
            // The march starts on the stock the field cuts - its own
            // uncut top (the cap on its cell plane, the laid bar's
            // tessellated crown), never an analytic circle above it.
            let skin = uncut.top(x, y);
            let got = f.top(x, y);
            assert!(got.is_finite() && skin.is_finite(), "{label}: no top at ({x}, {y})");
            match law_floor(&oracle, x, y, skin) {
                // Untouched from above by more than the flute's chord
                // band: the field must leave the column's own top.
                Floor::Standing(clear) if clear > band => {
                    let e = (got - skin).abs();
                    assert!(e <= bound, "{label}: standing top at ({x}, {y}): field {got:.7} vs uncut {skin:.7}, |delta| {e:.3e} > {bound:.3e}");
                    standing += 1;
                }
                Floor::Standing(_) => {}
                Floor::Unreadable => grazing += 1,
                Floor::Sliver => slivers += 1,
                Floor::Cut(want, sphere) => {
                    // Steep flanks are no column verdict's to read either.
                    let d = 1e-3;
                    let steep = [(x + d, y), (x - d, y), (x, y + d), (x, y - d)].iter().any(|&(u, v)| {
                        !matches!(law_floor(&oracle, u, v, skin), Floor::Cut(t, _) if (t - want).abs() <= 2.0 * d)
                    });
                    if steep || !sphere {
                        flutes += usize::from(!sphere);
                        continue;
                    }
                    let e = (got - want).abs();
                    worst = worst.max(e);
                    tops += 1;
                    assert!(e <= bound, "{label}: floor top at ({x}, {y}): field {got:.7} vs law {want:.7}, |delta| {e:.3e} > {bound:.3e}");
                }
            }
        }
    }
    println!(
        "{label} height parity: {tops} sphere-cut tops, worst |delta| {worst:.3e} (bound {bound:.3e}); {standing} standing tops exact; {flutes} flute-cut, {grazing} grazing, {slivers} sliver columns skipped"
    );
    // A laid bar's crown is read whole from above. A standing bar's
    // rings cut its flanks and bore under its cap, and a column
    // marched from above reads the cap or the top ring's floor in the
    // neck's annulus; the sign scan judges the tunnels.
    if lying {
        assert!(tops > 50, "{label}: the sphere-cut floor must be read, got {tops}");
    } else {
        assert!(tops + standing > 50, "{label}: the cap and the top ring's floor must be read, got {tops} + {standing}");
    }

    let (mut checked, mut misses, mut worst_sign) = (0usize, 0usize, 0.0f64);
    let m = (HALF_L / CELL) as i32;
    for k in (-m..=m).step_by(2) {
        for j in -n..=n {
            for i in -n..=n {
                let (u, v, w) = ((i as f64 + 0.5) * CELL, (j as f64 + 0.5) * CELL, (k as f64 + 0.5) * CELL);
                let p = if lying { Point3::new(w, u, v) } else { Point3::new(u, v, w) };
                if !in_bar(lying, p) {
                    continue;
                }
                let (law, _) = oracle.cut(p);
                if law.abs() <= band {
                    continue;
                }
                let d = f.distance(p);
                checked += 1;
                if (d > 0.0) != (law < 0.0) {
                    misses += 1;
                    worst_sign = worst_sign.max(law.abs());
                }
            }
        }
    }
    println!("{label} sign parity: {checked} cell centres, {misses} misses, worst {worst_sign:.3e} (band {band:.3e})");
    assert_eq!(misses, 0, "{label}: sign misses off the band");
    assert!(checked > 500, "{label}: the scan must cover the skin, got {checked}");
}

/// The eye's chord-class cost of a kind's program at the verdict
/// lattice, the number the lift is gated on.
fn eye_cost(kind: Kind) {
    let world = world_for(kind);
    let eye_tol = rotary_pose_tol(CELL);
    let (_, stats, wall) = run(&world, CELL, eye_tol);
    let per = wall.as_secs_f64() * 1e3 / stats.sub_chords.max(1) as f64;
    println!(
        "{kind:?} at the eye's chord class ({eye_tol:.3e}): {} sub-chords, wall {wall:.2?} ({per:.3} ms/sub-chord)",
        stats.sub_chords
    );
}

// #1715: the three kinds' parity and the three eye costs were one test
// (768 s in release, v0.20.0 cut). Each is independent work on its own
// world, so each is its own test now and libtest runs them in parallel.

#[test]
#[ignore = "heavy lane (M13.1 rotary parity): Parallel's program at the verdict class, the law marched per column - run at milestone close with --release -- --ignored"]
fn the_parallel_kind_reads_the_radial_law() {
    parity(Kind::Parallel);
}

#[test]
#[ignore = "heavy lane (M13.1 rotary parity): Contour's program at the verdict class (92,727 sub-chords), the law marched per column - run at milestone close with --release -- --ignored"]
fn the_contour_kind_reads_the_radial_law() {
    parity(Kind::Contour);
}

#[test]
#[ignore = "heavy lane (M13.1 rotary parity): Offset's program at the verdict class (89,685 sub-chords), the law marched per column - run at milestone close with --release -- --ignored"]
fn the_offset_kind_reads_the_radial_law() {
    parity(Kind::Offset);
}

/// #2828: the flow band's parity - the laid bar's shoulder band, its
/// passes picked between the two edge rings, machined by the flow
/// kernel and chorded through the same pre-pass the laid Parallel
/// proved.
#[test]
#[ignore = "heavy lane (M13.1 rotary parity, #2828): Flow's band at the verdict class, the law marched per column - run at milestone close with --release -- --ignored"]
fn the_flow_kind_reads_the_radial_law() {
    parity(Kind::Flow);
}

/// #6462: the guided passes' parity - end to end over the laid bar,
/// steered by its axial seam, the same radial pose stream the flow
/// band emits, chorded through the same pre-pass.
#[test]
#[ignore = "heavy lane (M13.1 rotary parity, #6462): Rotary Guided's passes at the verdict class, the law marched per column - run at milestone close with --release -- --ignored"]
fn the_guided_kind_reads_the_radial_law() {
    parity(Kind::Guided);
}

/// #2772 parts 1-2: the same Parallel parity about the microARC 4's
/// STATED A line ([1, 0, 0] through the work offset origin), judged
/// against the same facets and chorded by the same consumers
/// (`rotary_axis_of` reads the stated axis first). The path is the
/// fitted one bit for bit - the quick suite pins that - so this lane
/// proves the STATED axis flows the whole sim pipeline at the verdict
/// class.
#[test]
#[ignore = "heavy lane (M13.1 rotary parity, #2772 stated axis): Parallel's program on the stated A line, the law marched per column - run at milestone close with --release -- --ignored"]
fn the_stated_axis_parallel_reads_the_radial_law() {
    let world = world_for_stated(Kind::Parallel);
    parity_on(&world, true, "Parallel (stated A)");
}

#[test]
#[ignore = "heavy lane (M13.1 rotary parity): Parallel's eye chord-class cost, measured - run at milestone close with --release -- --ignored"]
fn the_parallel_kinds_eye_cost_is_measured() {
    eye_cost(Kind::Parallel);
}

#[test]
#[ignore = "heavy lane (M13.1 rotary parity): Contour's eye chord-class cost, measured - run at milestone close with --release -- --ignored"]
fn the_contour_kinds_eye_cost_is_measured() {
    eye_cost(Kind::Contour);
}

#[test]
#[ignore = "heavy lane (M13.1 rotary parity): Offset's eye chord-class cost, measured - run at milestone close with --release -- --ignored"]
fn the_offset_kinds_eye_cost_is_measured() {
    eye_cost(Kind::Offset);
}

#[test]
#[ignore = "heavy lane (M13.1 rotary parity, #2828): Flow's eye chord-class cost, measured - run at milestone close with --release -- --ignored"]
fn the_flow_kinds_eye_cost_is_measured() {
    eye_cost(Kind::Flow);
}

#[test]
#[ignore = "heavy lane (M13.1 rotary parity, #6462): Rotary Guided's eye chord-class cost, measured - run at milestone close with --release -- --ignored"]
fn the_guided_kinds_eye_cost_is_measured() {
    eye_cost(Kind::Guided);
}

/// The column verdict never judges a rotary program (M13.1): a lifted
/// kind refuses with the verdict's own words, an unmeasured kind with
/// the plan's - by name either way, never an un-chorded posed cut. The
/// eye draws only the lifted kinds; an unmeasured kind's document
/// refuses the picture with the same words, never a silent chord.
#[test]
fn the_column_verdict_refuses_every_rotary_kind_by_name() {
    for kind in [Kind::Parallel, Kind::Contour, Kind::Offset, Kind::Flow, Kind::Guided] {
        let world = world_for(kind);
        let err = simulate_document(&world).expect_err("the column verdict does not judge a rotary program");
        let lift = rotary_kind_lift(&params(kind)).unwrap_or_else(|| panic!("{kind:?} is rotary"));
        let want = match lift {
            Ok(()) => ROTARY_VERDICT_REFUSAL,
            Err(why) => why,
        };
        assert!(err.contains(want), "{kind:?}: {err}");
        if let Err(why) = lift {
            let eye = field_view(&world).expect_err("the eye does not draw an unmeasured rotary kind");
            assert!(eye.contains(why), "{kind:?}: {eye}");
        }
    }
}

/// #2828: the eye draws the lifted Flow kind - the chorded field cuts
/// its band on the laid bar, the refusal the unmeasured lift answered
/// before is gone, and the column verdict still refuses it by name.
#[test]
fn the_eye_draws_the_flow_kinds_band() {
    let world = world_for(Kind::Flow);
    field_view(&world).expect("the eye cuts the flow band");
}

/// #6462: the eye draws the lifted Guided kind the same way.
#[test]
fn the_eye_draws_the_guided_kinds_passes() {
    let world = world_for(Kind::Guided);
    field_view(&world).expect("the eye cuts the guided passes");
}

/// The eye draws the laid bar from its placed stock mesh (#2758).
#[test]
fn the_eye_draws_the_laid_bars_rotated_stock() {
    let world = world_for(Kind::Parallel);
    field_view(&world).expect("the laid cylinder is supported");
}

/// A playback slice turns from where the head stood (M13.1): cutting
/// the program in two slices through `simulate_rotary_slice` leaves
/// the same steel, cell for cell, as cutting it whole.
#[test]
fn a_playback_slice_turns_from_where_the_head_stood() {
    let world = world_for(Kind::Parallel);
    let (moves, ax) = program(&world);
    let cell = 1.0;
    let tol = rotary_pose_tol(cell);
    fn op(m: &[Move]) -> SimOp<'_> {
        SimOp { moves: m, radius: R, ball: true, cone: None, corner: None }
    }
    let mut whole = field_stock(&world, cell);
    simulate_rotary_slice(&mut whole, &op(&moves), &moves, 0, &ax, tol).expect("whole");
    // Split where the pose changes, past the middle: the second
    // slice's first move turns, and must turn from the held pose.
    let k = (moves.len() / 2..moves.len())
        .find(|&k| moves[k].axis.is_some() && moves[k].axis != moves[k - 1].axis)
        .expect("a turn past the middle");
    let mut sliced = field_stock(&world, cell);
    simulate_rotary_slice(&mut sliced, &op(&moves[..k]), &moves, 0, &ax, tol).expect("first slice");
    simulate_rotary_slice(&mut sliced, &op(&moves[k..]), &moves, k, &ax, tol).expect("second slice");
    let n = (BAR_R / cell) as i32 + 1;
    let (mut checked, mut cut) = (0usize, 0usize);
    for i in -(HALF_L / cell) as i32..(HALF_L / cell) as i32 {
        for j in -n..=n {
            for k in -n..=n {
                let p = Point3::new((i as f64 + 0.5) * cell, (j as f64 + 0.5) * cell, (k as f64 + 0.5) * cell);
                if !in_bar(true, p) {
                    continue;
                }
                let (a, b) = (whole.distance(p), sliced.distance(p));
                assert_eq!(a > 0.0, b > 0.0, "at {p:?}: whole {a:.6}, sliced {b:.6}");
                checked += 1;
                cut += usize::from(a > 0.0);
            }
        }
    }
    assert!(checked > 500 && cut > 20, "fixture: {checked} centres, {cut} cut");
}

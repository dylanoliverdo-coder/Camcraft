//! #9658: rapids that end in line with an edge, a crest, a wall or a rim, against the judge of
//! [`super::edge_judge`]. There the height of the part was "not known", no cut counted, and right
//! programs of 3D Finish did not post. [`super::rapid_field`] has its rapids at random places and a
//! part with upright walls, so it does not meet this.
//!
//! The sets: `part` a closed part with slopes, `open` the same with no floor facets, `two` two bodies,
//! `plate` a flat face with its diagonals, `bar` a lying bar, `round` an upright round, `wedge` a stock
//! with a sloped top. A seed gives the whole job.
//!
//! `EDGE_FIELD=<set>:<first>:<count>:<file>` writes one line for each job of a larger set to the file.
//!
//! Provenance: our own fixtures, from the sweep in the review of #9739; no vendor material.
//!
//! Gate map (#9658): covers camcraft_sim::verify (rapids, rapids_capsule, peak, island_threshold).

use super::edge_judge::{End, HALF, Job, P3, Rng, TOL, TOP, depth};
use super::sideways_rapids::at;
use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::verify::{Cutter, Mode, RoundBar, ToolGeom, VerifyContext, Warning, verify};

const SETS: [&str; 7] = ["part", "open", "two", "plate", "bar", "round", "wedge"];
/// Metal less deep than this is no hit, and air less than this is not "clear", mm.
const HIT: f64 = 0.05;

/// What one job gives.
struct Answer {
    tool: &'static str,
    held: bool,
    /// Metal over the rapid; below 0 the least air.
    deep: f64,
    rapid: (P3, P3),
}

fn answer(set: &'static str, seed: u64, cell: f64) -> Answer {
    let mut g = Rng(seed.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ set.bytes().fold(9739, |h, b| h * 31 + u64::from(b)));
    let (tool, e) = g.pick(&[("ball6", End { r: 3.0, c: 3.0 }), ("ball1/4", End { r: 3.175, c: 3.175 }), ("bull6r1", End { r: 3.0, c: 1.0 }), ("flat6", End { r: 3.0, c: 0.0 })]);
    let mut job = Job::new(set, &mut g, &e);
    let ends = |m: &Move| ((m.from.x, m.from.y, m.from.z), (m.to.x, m.to.y, m.to.z));
    let cuts: Vec<(P3, P3)> = job.moves.iter().map(ends).collect();
    // Each end of the rapid is free, or in line with a mark of the job, itself or by its rim.
    let place = |g: &mut Rng, marks: &[f64]| {
        if g.unit() < 0.35 { g.within(-HALF - 2.0, HALF + 2.0) } else { g.pick(marks) + g.pick(&[0.0, 0.0, e.r - TOL, TOL - e.r]) }
    };
    let a = (place(&mut g, &job.marks.0), place(&mut g, &job.marks.1));
    let shape = g.unit();
    let b = if shape < 0.25 {
        a
    } else if shape < 0.5 {
        (a.0, place(&mut g, &job.marks.1))
    } else if shape < 0.75 {
        (place(&mut g, &job.marks.0), a.1)
    } else {
        (place(&mut g, &job.marks.0), place(&mut g, &job.marks.1))
    };
    let down = (a.0 - b.0).hypot(a.1 - b.1) < 0.2;
    let b = if down { a } else { b };
    // The height at which it just touches, then a little under or over it.
    let touch = depth(&e, &cuts, ((a.0, a.1, 0.0), (b.0, b.1, 0.0)), &job, 0.25);
    let touch = if touch.is_finite() { touch } else { 5.0 };
    let z = (touch + if g.unit() < 0.4 { g.within(-1.0, 0.0) } else { g.within(0.0, 1.6) }).clamp(0.3, TOP - 0.02);
    let rapid = ((a.0, a.1, if down { 20.0 } else { z }), (b.0, b.1, z));
    job.moves.push(at(MoveKind::Rapid, rapid.0, rapid.1));
    let deep = depth(&e, &cuts, ((a.0, a.1, z), rapid.1), &job, cell);
    Answer { tool, held: held(set, &job, &e), deep, rapid }
}

fn held(set: &str, job: &Job, e: &End) -> bool {
    let tool = ToolGeom { radius: e.r, nose_radius: 0.0, flute_len: 20.0, shank_radius: e.r, shank_len: 20.0, holder_radius: e.r, holder_len: 1.0 };
    let cx = VerifyContext {
        region: &job.stock,
        stock: Some(&job.stock),
        model: (!job.model.is_empty()).then_some(&job.model[..]),
        tool: &tool,
        cutter: Some(Cutter { corner_r: e.c, ..Cutter::flat(&tool) }),
        mode: if job.model.is_empty() { Mode::Area } else { Mode::Envelope },
        stock_top_z: TOP,
        clearance_z: 20.0,
        gouge_tol: TOL,
        z_tol: 1e-6,
        analytic_stock: matches!(set, "bar" | "round"),
        round_bar: (set == "bar").then(|| RoundBar::of(&job.facets).expect("a bar")),
        stock_facets: (!job.facets.is_empty()).then_some(&job.facets[..]),
        ..Default::default()
    };
    let at = job.moves.len() - 1;
    verify(&Toolpath { moves: job.moves.clone(), ..Toolpath::default() }, &cx).contains(&Warning::RapidInStock { at })
}

/// Clear rapids that `main` passed and the first repair of #9658 held.
#[test]
fn a_clear_rapid_in_line_with_an_edge_is_not_held() {
    let mut wrong = Vec::new();
    for (set, seed, kind) in [
        ("part", 8, "a slope at an end wall"),
        ("part", 1201, "a flat end at a corner of the stock"),
        ("open", 1298, "an open mesh"),
        ("two", 1034, "a dive between two bodies"),
        ("two", 1266, "two bodies, sideways"),
        ("two", 1252, "two bodies, a flat end"),
        ("bar", 1252, "a lying bar, across its axis"),
        ("bar", 5, "a lying bar, the rim at its widest line"),
        ("wedge", 1130, "a stock with a sloped top"),
    ] {
        let a = answer(set, seed, 0.06);
        assert!(a.deep < -HIT, "{set} {seed}, {kind}: {} mm of metal", a.deep);
        if a.held {
            wrong.push(format!("{set} {seed} {}, {kind}: held with {:.2} mm of air: {:?}", a.tool, -a.deep, a.rapid));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// No rapid of a round end goes through metal without a finding. A flat end leaves no peak, and a
/// stock with a sloped top is not read: both are as they were.
#[test]
fn no_rapid_in_line_with_an_edge_goes_through_metal_without_a_finding() {
    let (mut hits, mut clear) = (0, 0);
    for set in SETS.into_iter().filter(|s| *s != "wedge") {
        for seed in 2000..2016 {
            let a = answer(set, seed, 0.12);
            if a.tool == "flat6" {
                continue;
            }
            assert!(a.held || a.deep <= HIT, "{set} {seed} {}: {} mm deep: {:?}", a.tool, a.deep, a.rapid);
            hits += usize::from(a.deep > HIT);
            clear += usize::from(a.deep < -HIT);
        }
    }
    assert!(hits > 15 && clear > 25, "both kinds are met: {hits} hits, {clear} clear");
}

/// One line for each job: set, seed, tool, held or not, depth, the rapid.
#[test]
fn a_larger_set_is_written_when_asked() {
    use std::io::Write;
    let Ok(ask) = std::env::var("EDGE_FIELD") else { return };
    let ask: Vec<&str> = ask.splitn(4, ':').collect();
    let set = SETS.into_iter().find(|s| *s == ask[0]).expect("a set");
    let (first, count): (u64, u64) = (ask[1].parse().expect("the first seed"), ask[2].parse().expect("a count"));
    let mut out = std::fs::File::create(ask[3]).expect("the file");
    for seed in first..first + count {
        let a = answer(set, seed, 0.06);
        writeln!(out, "{set} {seed} {} {} {:.4} {:?}", a.tool, u8::from(a.held), a.deep, a.rapid).expect("a line");
    }
}

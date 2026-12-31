//! #9556: the faults of a drawing's outlines - what is open and what is lost, with the place.
//! Provenance: hand-built sketches of our own.

use super::common::*;
use camcraft_geometry::drawing::LayeredEntity as LayeredPrimitive;
use camcraft_geometry::sketch_chains::{
    ChainError, ChainOptions, LeftOut, OutlineFault, SketchChains, chain, outline_faults, smallest_gap,
};

/// The default join tolerance, in millimetres.
const TOL: f64 = 0.01;

fn read(input: &[LayeredPrimitive]) -> (SketchChains, Vec<OutlineFault>) {
    let chains = chain(input, ChainOptions::default()).unwrap();
    let faults = outline_faults(input, &chains, TOL).unwrap();
    (chains, faults)
}

/// Lines through `pts`, one after the other.
fn path(pts: &[(f64, f64)]) -> Vec<LayeredPrimitive> {
    pts.windows(2)
        .map(|w| line("cut", w[0].0, w[0].1, w[1].0, w[1].1))
        .collect()
}

#[test]
fn a_whole_drawing_has_no_fault() {
    let mut input = rect("cut", 0.0, 0.0, 100.0, 80.0);
    input.push(circle("cut", 50.0, 40.0, 10.0));
    assert_eq!(read(&input).1, []);
    // A side that is drawn twice is a repeat: the loop has it.
    input.push(line("cut", 0.0, 0.0, 100.0, 0.0));
    let (chains, faults) = read(&input);
    assert_eq!(chains.rejected.len(), 1);
    assert_eq!(faults, []);
}

#[test]
fn a_gap_is_an_open_chain_with_its_two_ends() {
    let input = path(&[(0.0, 0.0), (100.0, 0.0), (100.0, 80.0), (0.0, 80.0), (0.0, 0.05)]);
    let (chains, faults) = read(&input);
    let [OutlineFault::Open { chain, layer, left_out: None }] = faults.as_slice() else {
        panic!("{faults:?}")
    };
    assert_eq!((*chain, layer.as_str()), (chains.open[0].id, "cut"));
    assert_eq!(chains.gap_of(*chain), Some((p(0.0, 0.0), p(0.0, 0.05))));
}

/// #9675: `smallest_gap` reads the ends in order of X. It gives the least gap that `gap_of` gives
/// for any open chain, which this test finds by a look at each pair.
#[test]
fn the_smallest_gap_is_the_least_of_all_open_chains() {
    let mut seed = 9675_u64;
    let mut next = || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 40) as f64 / (1_u64 << 24) as f64 * 100.0
    };
    for round in 0..200 {
        let input: Vec<_> = (0..2 + round % 12)
            .map(|i| line(["cut", "marks"][i % 2], next(), next(), next(), if round % 3 == 0 { 50.0 } else { next() }))
            .collect();
        let (chains, faults) = read(&input);
        let gap = |id| chains.gap_of(id).map(|(a, b)| (a.x - b.x).hypot(a.y - b.y)).unwrap();
        let least = chains.open.iter().map(|c| gap(c.id)).fold(f64::INFINITY, f64::min);
        match smallest_gap(&faults, &chains) {
            Some(OutlineFault::Open { chain, .. }) => assert_eq!(gap(*chain), least, "round {round}"),
            other => assert!(chains.open.is_empty(), "round {round}: {other:?}"),
        }
    }
    // Pieces that import left out are a gap too, and the smallest here.
    let short = path(&[(0.0, 0.0), (99.99, 0.0), (99.9975, 0.0025), (100.0, 0.01), (100.0, 80.0), (0.0, 80.0), (0.0, 0.0)]);
    let (chains, faults) = read(&[path(&[(0.0, 200.0), (0.0, 201.0)]), short].concat());
    let Some(OutlineFault::Open { left_out: Some(l), .. }) = smallest_gap(&faults, &chains) else { panic!("{faults:?}") };
    assert_eq!(l.pieces, 2);
}

/// Review comment 5103135424 of #9707: many lines that start at one X, or at one Y. A look at each pair
/// of ends takes minutes here. The one small gap is in the middle.
#[test]
fn many_lines_that_start_at_one_x_or_one_y_are_read_in_a_short_time() {
    let n = 60_000;
    for upright in [false, true] {
        let turn = |x: f64, y: f64, u: f64, v: f64| if upright { line("cut", y, x, v, u) } else { line("cut", x, y, u, v) };
        let mut input: Vec<_> = (0..n).map(|i| f64::from(i) * 2.0).map(|y| turn(0.0, y, 100.0, y)).collect();
        input.push(turn(0.0, f64::from(n) + 0.5, 50.0, f64::from(n) + 0.5));
        let chains = chain(&input, ChainOptions::default()).unwrap();
        let faults: Vec<_> =
            chains.open.iter().map(|c| OutlineFault::Open { chain: c.id, layer: c.layer.clone(), left_out: None }).collect();
        let start = std::time::Instant::now();
        let Some(OutlineFault::Open { chain, .. }) = smallest_gap(&faults, &chains) else { panic!("no gap") };
        let took = start.elapsed();
        let (a, b) = chains.gap_of(*chain).unwrap();
        assert!(((a.x - b.x).hypot(a.y - b.y) - 0.5).abs() < 1e-9, "{a:?} {b:?}");
        assert!(took.as_secs() < 5, "the ends of {n} lines took {took:?}");
    }
}

#[test]
fn a_side_within_the_tolerance_is_no_fault_when_its_loop_is_kept() {
    // #5610: the loop closes over the side of 0.002.
    let input = path(&[(0.0, 0.0), (100.0, 0.0), (100.0, 0.002), (100.0, 80.0), (0.0, 80.0), (0.0, 0.0)]);
    let (chains, faults) = read(&input);
    assert_eq!((chains.closed.len(), chains.rejected.len()), (1, 1));
    assert_eq!(faults, []);
    // A dot by itself holds nothing open.
    let mut dot = rect("cut", 0.0, 0.0, 100.0, 80.0);
    dot.push(line("cut", 50.0, 40.0, 50.005, 40.0));
    assert_eq!(read(&dot).1, []);
}

#[test]
fn short_pieces_that_hold_an_outline_open_are_counted_at_its_ends() {
    let input = path(&[
        (0.0, 0.0), (99.99, 0.0), (99.9975, 0.0025), (100.0, 0.01), (100.0, 80.0), (0.0, 80.0), (0.0, 0.0),
    ]);
    let (chains, faults) = read(&input);
    assert_eq!((chains.open.len(), chains.rejected.len()), (1, 2));
    assert_eq!(left_out(&faults), [Some(between((99.99, 0.0), (100.0, 0.01), 2))]);
}

/// What each open chain lost at its ends.
fn left_out(faults: &[OutlineFault]) -> Vec<Option<LeftOut>> {
    let of = |f: &OutlineFault| match f {
        OutlineFault::Open { left_out, .. } => *left_out,
        lost => panic!("{lost:?}"),
    };
    faults.iter().map(of).collect()
}

fn between(from: (f64, f64), to: (f64, f64), pieces: usize) -> LeftOut {
    LeftOut { from: p(from.0, from.1), to: p(to.0, to.1), pieces, between: true }
}

#[test]
fn an_outline_with_two_gaps_names_a_gap_and_not_its_own_far_ends() {
    // Open at (0, 0) by 0.05 and at (100, 80) by 0.03: two chains, each about 128 from end to end.
    let mut input = path(&[(0.0, 0.0), (100.0, 0.0), (100.0, 79.97)]);
    input.extend(path(&[(100.0, 80.0), (0.0, 80.0), (0.0, 0.05)]));
    // A line on a different layer is no other end.
    input.push(line("marks", 100.0, 79.98, 120.0, 79.98));
    let (chains, faults) = read(&input);
    assert_eq!(left_out(&faults), [None, None, None]);
    for chain in chains.open.iter().filter(|c| c.layer == "cut") {
        let (from, to) = chains.gap_of(chain.id).unwrap();
        let mut ends = [from, to];
        ends.sort_by(|a, b| a.y.total_cmp(&b.y));
        assert_eq!(ends, [p(100.0, 79.97), p(100.0, 80.0)]);
    }
}

#[test]
fn short_pieces_at_two_corners_are_counted_for_their_own_corner() {
    let first = [(99.99, 0.0), (99.9975, 0.0025), (100.0, 0.01)];
    let second = [(100.0, 79.985), (99.9985, 79.993), (99.993, 79.9985), (99.985, 80.0)];
    let mut pts = vec![(0.0, 0.0)];
    pts.extend(first);
    pts.extend(second);
    pts.extend([(0.0, 80.0), (0.0, 0.0)]);
    let (chains, faults) = read(&path(&pts));
    assert_eq!((chains.open.len(), chains.rejected.len()), (2, 5));
    for lost in left_out(&faults) {
        let lost = lost.expect("each chain ends at a run");
        let joins = |a: (f64, f64), b: (f64, f64)| {
            [(lost.from, lost.to), (lost.to, lost.from)].contains(&(p(a.0, a.1), p(b.0, b.1)))
        };
        let of_corner = match lost.pieces {
            2 => joins(first[0], first[2]),
            3 => joins(second[0], second[3]),
            _ => false,
        };
        assert!(of_corner && lost.between, "{lost:?}");
    }
}

#[test]
fn a_run_at_one_end_is_a_lost_part_only_when_it_goes_far() {
    // Two pieces of 0.008 go 0.016 from the end: a lost detail.
    let mut input = path(&[(-0.016, 0.0), (-0.008, 0.0), (0.0, 0.0), (50.0, 0.0)]);
    assert_eq!(left_out(&read(&input).1), [None]);
    // Three go 0.024.
    input.push(line("cut", -0.024, 0.0, -0.016, 0.0));
    let tail = LeftOut { from: p(0.0, 0.0), to: p(-0.024, 0.0), pieces: 3, between: false };
    assert_eq!(left_out(&read(&input).1), [Some(tail)]);
}

/// One open run has a lost tail at one end, and short pieces to the next run at its other end.
/// The fault names the pieces that hold the outline open, whatever is drawn first.
#[test]
fn a_run_between_two_ends_says_more_than_a_lost_tail() {
    let tail = path(&[(0.0, 0.0), (-0.009, 0.0), (-0.018, 0.0), (-0.027, 0.0)]);
    let bridge = path(&[(50.0, 0.0), (50.0075, 0.0025), (50.01, 0.01)]);
    let long = vec![line("cut", 0.0, 0.0, 50.0, 0.0), line("cut", 50.01, 0.01, 50.01, 40.0)];
    for shorts in [[tail.clone(), bridge.clone()].concat(), [bridge, tail].concat()] {
        let (chains, faults) = read(&[shorts, long.clone()].concat());
        let first = chains.open.iter().position(|c| c.start.x.min(c.end.x) == 0.0).unwrap();
        let of_first = left_out(&faults)[first];
        assert_eq!(of_first, Some(between((50.0, 0.0), (50.01, 0.01), 2)));
    }
}

#[test]
fn a_small_run_at_a_joint_of_a_kept_loop_is_no_fault() {
    // A bump of three pieces at the corner (100, 0): the loop closes over it.
    let mut pts = vec![(0.0, 0.0), (100.0, 0.0), (100.0095, 0.0), (100.0095, 0.0085), (100.0, 0.0085)];
    pts.extend([(100.0, 80.0), (0.0, 80.0), (0.0, 0.0)]);
    let (chains, faults) = read(&path(&pts));
    assert_eq!((chains.closed.len(), chains.rejected.len()), (1, 3));
    assert_eq!(faults, []);
    // A line of short pieces that goes 0.04 from the corner is lost.
    let mut input = rect("cut", 0.0, 0.0, 100.0, 80.0);
    input.extend(path(&[(100.0, 0.0), (100.008, 0.0), (100.016, 0.0), (100.024, 0.0), (100.032, 0.0), (100.04, 0.0)]));
    let (chains, faults) = read(&input);
    assert_eq!(chains.closed.len(), 1);
    assert!(matches!(faults.as_slice(), [OutlineFault::Lost { error: ChainError::DegenerateSegment { .. }, .. }]), "{faults:?}");
}

#[test]
fn a_shape_of_short_pieces_only_is_lost() {
    // A hole of 0.5 mm radius in 400 sides of 0.0079 mm: each side is within the tolerance.
    let ring: Vec<(f64, f64)> = (0..=400)
        .map(|i| f64::from(i % 400) * std::f64::consts::TAU / 400.0)
        .map(|a| (50.0 + 0.5 * a.cos(), 40.0 + 0.5 * a.sin()))
        .collect();
    let mut input = rect("cut", 0.0, 0.0, 100.0, 80.0);
    input.extend(path(&ring));
    let (chains, faults) = read(&input);
    assert_eq!((chains.closed.len(), chains.open.len()), (1, 0));
    let [OutlineFault::Lost { at, error: ChainError::DegenerateSegment { .. }, .. }] = faults.as_slice() else {
        panic!("{faults:?}")
    };
    assert_eq!(*at, p(50.5, 40.0));
}

#[test]
fn lost_geometry_comes_first_with_its_place() {
    // A plate with a line that leaves its corner, and a bow tie on a different layer.
    let mut input = path(&[(0.0, 0.0), (100.0, 0.0), (100.0, 80.0), (0.0, 80.0), (0.0, 0.0)]);
    input.push(line("cut", 100.0, 80.0, 120.0, 80.0));
    input.extend([
        line("tie", 200.0, 0.0, 210.0, 10.0),
        line("tie", 210.0, 10.0, 210.0, 0.0),
        line("tie", 210.0, 0.0, 200.0, 10.0),
        line("tie", 200.0, 10.0, 200.0, 0.0),
        line("open", 0.0, 100.0, 50.0, 100.0),
    ]);
    let (_, faults) = read(&input);
    let [
        OutlineFault::Lost { layer: a, at: corner, error: ChainError::Branch { degree: 3, .. } },
        OutlineFault::Lost { layer: b, at: cross, error: ChainError::SelfCrossing { .. } },
        OutlineFault::Open { layer: c, left_out: None, .. },
    ] = faults.as_slice()
    else {
        panic!("{faults:?}")
    };
    assert_eq!([a.as_str(), b.as_str(), c.as_str()], ["cut", "tie", "open"]);
    assert_eq!(*corner, p(100.0, 80.0));
    near(cross.x, 205.0);
    near(cross.y, 5.0);
}

//! Internal refusal and convexity pins for exact side-on stock carry.
//! Provenance: direct interval and sphere fixtures, independent of toolpath generation.

use super::super::carry::Body;
use super::super::carry_side::SideTurn;
use super::*;
use crate::cl::Move;

fn side_frame() -> Frame {
    let turn = SideTurn::from_matrix(
        [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]],
        [0.0; 3],
    )
    .expect("turn");
    let body = Body::on_floor(
        Dexel::block(0.0, 0.0, 1.0, 1.0, 1.0, 1.0).expect("block"),
        0.0,
    )
    .carry_side(&turn)
    .expect("carry");
    body.dex.history.expect("retained history").frame
}

fn ball_cut(radius: f64) -> Cut {
    let origin = Point3::new(0.0, 0.0, 0.0);
    let motion = Move::new(MoveKind::Feed, origin, origin, Some(300.0));
    let op = SimOp {
        moves: &[],
        radius: 1.0,
        ball: true,
        cone: None,
        corner: None,
    };
    Cut {
        frame: side_frame(),
        shape: Shape::Sweep(Arc::new(Sweep::Ball {
            c0: origin,
            c1: origin,
            r: radius,
        })),
        profile: Arc::new(Profile::new(&op, motion, 0.01)),
    }
}

#[test]
fn an_unbounded_exact_ray_is_refused_by_name() {
    let history = History::block(0.0, 0.0, 1.0, 1.0, 1.0, 1.0);
    assert_eq!(
        history.spans(0.5, 0.5).err().as_deref(),
        Some("exact side-on carry cannot read an unbounded stock ray")
    );
}

#[test]
fn too_many_clip_reads_refuse_the_ray_by_name() {
    let mut history = History::block(0.0, 0.0, 1.0, 1.0, 1.0, 1.0);
    history.lo.z = 0.0;
    let grid = Dexel::block(0.0, 0.0, 1.0, 1.0, 2.0, 1.0).expect("clip above stock");
    history.clips = vec![
        Clip {
            frame: Frame::IDENTITY,
            grid
        };
        RAY_BUDGET + 1
    ];
    assert_eq!(
        history.spans(0.5, 0.5).err().as_deref(),
        Some("exact side-on carry exhausted its ray budget")
    );
}

#[test]
fn exhausted_subdivision_budget_refuses_the_ray_by_name() {
    assert_eq!(
        ball_cut(1.0)
            .keep(0.0, 0.0, (-1.0, 1.0), &mut 0, &mut Vec::new())
            .err()
            .as_deref(),
        Some("exact side-on carry exhausted its ray budget")
    );
}

#[test]
fn a_non_finite_tool_distance_is_refused_by_name() {
    assert_eq!(
        ball_cut(f64::NAN)
            .keep(0.0, 0.0, (-1.0, 1.0), &mut 100, &mut Vec::new())
            .err()
            .as_deref(),
        Some("exact side-on carry read a non-finite tool distance")
    );
}

#[test]
fn a_non_finite_original_axis_tool_floor_is_refused_by_name() {
    let motion = Move::new(
        MoveKind::Feed,
        Point3::new(-1.0, 0.0, f64::MAX),
        Point3::new(1.0, 0.0, -f64::MAX),
        Some(300.0),
    );
    let op = SimOp {
        moves: &[],
        radius: 1.0,
        ball: false,
        cone: None,
        corner: None,
    };
    let mut cut = ball_cut(1.0);
    cut.frame = Frame::IDENTITY;
    cut.profile = Arc::new(Profile::new(&op, motion, 0.01));
    assert_eq!(
        cut.keep(0.0, 0.0, (0.0, 1.0), &mut 100, &mut Vec::new())
            .err()
            .as_deref(),
        Some("exact side-on carry read a non-finite tool floor")
    );
}

#[test]
fn a_convex_sweep_removes_the_segment_between_surface_endpoints() {
    let mut kept = Vec::new();
    ball_cut(1.0)
        .keep(0.0, 0.0, (-1.0, 1.0), &mut 1000, &mut kept)
        .expect("bounded read");
    assert!(
        kept.is_empty(),
        "the sphere contains its diameter, including both surface endpoints: {kept:?}"
    );
}

#[test]
fn indexed_rays_follow_the_cut_frame_and_new_passes() {
    let mut h = History::block(-5., -5., 5., 5., 2., 0.1);
    h.lo.z = -4.;
    let verify = |h: &History| {
        for x in [-4., -2., 0., 1.5, 3., 4.] {
            for y in [-3., -1., 0., 1., 2.] {
                assert_eq!(h.local_spans(x, y), h.spans(x, y));
            }
        }
        let boxes = h.region_bounds();
        assert_eq!(boxes.len(), h.cuts.len());
        for (c, b) in h.cuts.iter().zip(boxes) {
            assert_eq!(*b, super::super::carry_boundary_prune::cut_current_bounds(c));
        }
    };
    verify(&h);
    for x in [-2., 3.] {
        let m = Move::new(MoveKind::Feed, Point3::new(x, -3., -1.), Point3::new(x, 3., -1.), Some(20.));
        h.add_ops(&[SimOp { moves: &[m], radius: 1., ball: false, cone: None, corner: None }]).unwrap();
        verify(&h);
        verify(&h.turned(side_frame()));
        verify(&h);
    }
}

#[test]
fn the_cut_index_lists_every_box_a_query_meets_in_cut_order() {
    // A seeded walk: helix-like small boxes, a few wide ones, unreadable ones.
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut boxes = Vec::new();
    for i in 0..3000 {
        let (x, y) = (next() * 100.0 - 50.0, next() * 60.0 - 30.0);
        let w = if i % 97 == 0 { 80.0 } else { next() * 2.0 };
        boxes.push(if i % 401 == 0 { [f64::NEG_INFINITY, f64::INFINITY, y, y + w] } else { [x, x + w, y, y + w * 0.5] });
    }
    let index = CutIndex::new(&boxes);
    for k in 0..2000 {
        let (x, y) = (next() * 120.0 - 60.0, next() * 80.0 - 40.0);
        let (w, h) = if k % 2 == 0 { (0.0, 0.0) } else { (next() * 5.0, next() * 5.0) };
        let got = index.among(x, x + w, y, y + h);
        assert!(got.windows(2).all(|p| p[0] < p[1]), "in cut order, each once");
        for (i, b) in boxes.iter().enumerate() {
            let meets = !(b[1] < x || b[0] > x + w || b[3] < y || b[2] > y + h);
            assert!(!meets || got.contains(&i), "box {i} {b:?} meets the query ({x}, {y}, {w}, {h}) but was not listed");
        }
    }
    assert_eq!(index.among(f64::NAN, 0.0, 0.0, 0.0).len(), boxes.len());
    assert_eq!(CutIndex::new(&[]).among(0.0, 1.0, 0.0, 1.0), Vec::<usize>::new());
}

#[test]
fn indexed_rays_read_the_full_scan_over_many_small_passes() {
    // A thread-mill-like history: hundreds of short moves round a small
    // circle, then a wide face pass; every column reads as the full scan.
    let mut h = History::block(-10., -10., 10., 10., 2., 0.05);
    h.lo.z = -6.;
    let mut moves = Vec::new();
    for k in 0..400 {
        let (a, b) = (k as f64 * 0.1, (k + 1) as f64 * 0.1);
        let z = |t: f64| -5.0 + t * 0.02;
        moves.push(Move::new(MoveKind::Feed, Point3::new(3.0 + 1.5 * a.cos(), 2.0 + 1.5 * a.sin(), z(a)),
                             Point3::new(3.0 + 1.5 * b.cos(), 2.0 + 1.5 * b.sin(), z(b)), Some(50.)));
    }
    h.add_ops(&[SimOp { moves: &moves, radius: 0.6, ball: false, cone: None, corner: None }]).unwrap();
    let face = Move::new(MoveKind::Feed, Point3::new(-9., -8., 1.5), Point3::new(9., -8., 1.5), Some(200.));
    h.add_ops(&[SimOp { moves: &[face], radius: 5., ball: false, cone: None, corner: None }]).unwrap();
    for i in 0..41 {
        for j in 0..41 {
            let (x, y) = (-10. + i as f64 * 0.5, -10. + j as f64 * 0.5);
            assert_eq!(h.local_spans(x, y), h.spans(x, y), "column ({x}, {y})");
        }
    }
    for (x, y) in [(3.0, 2.0), (4.5, 2.0), (3.0, 3.5), (1.9, 1.1)] {
        assert_eq!(h.local_spans(x, y), h.spans(x, y), "column ({x}, {y})");
    }
}

#[test]
fn the_bisection_look_ahead_reads_every_side_on_ray_as_the_plain_bisection() {
    // Ball, drill-point, flat and many short helix moves, carried
    // side-on: every ray (and its exact spans) is the same with the
    // look-ahead as without it, and the look-ahead skips most pieces.
    let mut h = History::block(-10., -10., 10., 10., 2., 0.05);
    h.lo.z = -8.;
    let mut helix = Vec::new();
    for k in 0..300 {
        let (a, b) = (k as f64 * 0.13, (k + 1) as f64 * 0.13);
        let z = |t: f64| -6.0 + t * 0.02;
        helix.push(Move::new(MoveKind::Feed, Point3::new(3.0 + 1.1 * a.cos(), 2.0 + 1.1 * a.sin(), z(a)),
                             Point3::new(3.0 + 1.1 * b.cos(), 2.0 + 1.1 * b.sin(), z(b)), Some(50.)));
    }
    let drill = [Move::new(MoveKind::Feed, Point3::new(-4., 3., 2.5), Point3::new(-4., 3., -5.), Some(80.))];
    let ball = [Move::new(MoveKind::Feed, Point3::new(-8., -6., -1.), Point3::new(6., -5., -2.5), Some(200.))];
    let slant = [Move::new(MoveKind::Feed, Point3::new(-7., 7., 1.0), Point3::new(7., 6., -3.0), Some(200.))];
    h.add_ops(&[SimOp { moves: &helix, radius: 0.6, ball: false, cone: None, corner: None }]).unwrap();
    h.add_ops(&[SimOp { moves: &drill, radius: 1.2, ball: false, cone: Some(0.6), corner: None }]).unwrap();
    h.add_ops(&[SimOp { moves: &ball, radius: 2.0, ball: true, cone: None, corner: None }]).unwrap();
    h.add_ops(&[SimOp { moves: &slant, radius: 1.5, ball: false, cone: None, corner: Some(0.5) }]).unwrap();
    for h in [h.clone(), h.turned(side_frame())] {
        let (lo, hi) = h.bounds();
        let mut changed = 0;
        for i in 0..=48 {
            for j in 0..=48 {
                let x = lo.x + (hi.x - lo.x) * (i as f64 + 0.37) / 49.0;
                let y = lo.y + (hi.y - lo.y) * (j as f64 + 0.61) / 49.0;
                super::NO_AHEAD.with(|f| f.set(true));
                let plain = h.spans(x, y);
                super::NO_AHEAD.with(|f| f.set(false));
                let ahead = h.spans(x, y);
                assert_eq!(ahead, plain, "ray ({x}, {y})");
                changed += usize::from(plain.as_ref().is_ok_and(|s| *s != vec![(lo.z, hi.z)]));
            }
        }
        assert!(changed > 50, "the cuts reach the rays read ({changed})");
    }
}

#[test]
fn the_ball_trim_reads_every_side_on_ray_as_the_plain_bisection_within_its_step() {
    // The same history as above, with a second helix pass the rays meet
    // at a slant: the ball trim settles the piece a distance read proves
    // and leaves the same material, edge for edge within one ray step
    // (each reading keeps only what it cannot prove cut), in far fewer
    // reads.
    let mut h = History::block(-10., -10., 10., 10., 2., 0.05);
    h.lo.z = -8.;
    let mut helix = Vec::new();
    for k in 0..300 {
        let (a, b) = (k as f64 * 0.13, (k + 1) as f64 * 0.13);
        let z = |t: f64| -6.0 + t * 0.02;
        helix.push(Move::new(MoveKind::Feed, Point3::new(3.0 + 1.1 * a.cos(), 2.0 + 1.1 * a.sin(), z(a)),
                             Point3::new(3.0 + 1.1 * b.cos(), 2.0 + 1.1 * b.sin(), z(b)), Some(50.)));
    }
    let drill = [Move::new(MoveKind::Feed, Point3::new(-4., 3., 2.5), Point3::new(-4., 3., -5.), Some(80.))];
    let ball = [Move::new(MoveKind::Feed, Point3::new(-8., -6., -1.), Point3::new(6., -5., -2.5), Some(200.))];
    let slant = [Move::new(MoveKind::Feed, Point3::new(-7., 7., 1.0), Point3::new(7., 6., -3.0), Some(200.))];
    h.add_ops(&[SimOp { moves: &helix, radius: 0.6, ball: false, cone: None, corner: None }]).unwrap();
    h.add_ops(&[SimOp { moves: &drill, radius: 1.2, ball: false, cone: Some(0.6), corner: None }]).unwrap();
    h.add_ops(&[SimOp { moves: &ball, radius: 2.0, ball: true, cone: None, corner: None }]).unwrap();
    h.add_ops(&[SimOp { moves: &slant, radius: 1.5, ball: false, cone: None, corner: Some(0.5) }]).unwrap();
    let length = |s: &[Span]| s.iter().map(|(a, b)| b - a).sum::<f64>();
    let apart = |a: &[Span], b: &[Span]| {
        // Length of the symmetric difference of two sorted, joined span lists.
        let mut cuts: Vec<f64> = a.iter().chain(b).flat_map(|&(p, q)| [p, q]).collect();
        cuts.sort_by(f64::total_cmp);
        let inside = |s: &[Span], t: f64| s.iter().any(|&(p, q)| p <= t && t <= q);
        cuts.windows(2).filter(|w| inside(a, (w[0] + w[1]) * 0.5) != inside(b, (w[0] + w[1]) * 0.5))
            .map(|w| w[1] - w[0]).sum::<f64>()
    };
    let (mut plain_reads, mut trim_reads) = (0, 0);
    for h in [h.clone(), h.turned(side_frame())] {
        let (lo, hi) = h.bounds();
        let mut changed = 0;
        for i in 0..=48 {
            for j in 0..=48 {
                let x = lo.x + (hi.x - lo.x) * (i as f64 + 0.37) / 49.0;
                let y = lo.y + (hi.y - lo.y) * (j as f64 + 0.61) / 49.0;
                super::NO_TRIM.with(|f| f.set(true));
                super::READS.with(|r| r.set(0));
                let plain = h.spans(x, y).expect("plain");
                plain_reads += super::READS.with(std::cell::Cell::get);
                super::NO_TRIM.with(|f| f.set(false));
                super::READS.with(|r| r.set(0));
                let trimmed = h.spans(x, y).expect("trimmed");
                trim_reads += super::READS.with(std::cell::Cell::get);
                // Every edge is read to one ray step; a ray crosses the
                // tools' surfaces a few times at most.
                let gap = apart(&plain, &trimmed);
                assert!(gap <= 8.0 * RAY_EPS, "ray ({x}, {y}): {plain:?} vs {trimmed:?} apart {gap}");
                assert!((length(&plain) - length(&trimmed)).abs() <= 8.0 * RAY_EPS, "ray ({x}, {y})");
                changed += usize::from(plain != vec![(lo.z, hi.z)]);
            }
        }
        assert!(changed > 50, "the cuts reach the rays read ({changed})");
    }
    assert!(trim_reads * 2 < plain_reads, "the trim reads less: {trim_reads} vs {plain_reads}");
}

#[test]
fn a_window_read_is_the_whole_column_inside_the_window() {
    // A fixture's proof reads only its own height: on a side-on history
    // of drill, ball, flat and helix cuts, the window's material is the
    // whole column's clipped to it, edge for edge within the ray step.
    let mut h = History::block(-10., -10., 10., 10., 2., 0.05);
    h.lo.z = -8.;
    let mut helix = Vec::new();
    for k in 0..300 {
        let (a, b) = (k as f64 * 0.13, (k + 1) as f64 * 0.13);
        let z = |t: f64| -6.0 + t * 0.02;
        helix.push(Move::new(MoveKind::Feed, Point3::new(3.0 + 1.1 * a.cos(), 2.0 + 1.1 * a.sin(), z(a)),
                             Point3::new(3.0 + 1.1 * b.cos(), 2.0 + 1.1 * b.sin(), z(b)), Some(50.)));
    }
    let drill = [Move::new(MoveKind::Feed, Point3::new(-4., 3., 2.5), Point3::new(-4., 3., -5.), Some(80.))];
    let ball = [Move::new(MoveKind::Feed, Point3::new(-8., -6., -1.), Point3::new(6., -5., -2.5), Some(200.))];
    let slant = [Move::new(MoveKind::Feed, Point3::new(-7., 7., 1.0), Point3::new(7., 6., -3.0), Some(200.))];
    h.add_ops(&[SimOp { moves: &helix, radius: 0.6, ball: false, cone: None, corner: None }]).unwrap();
    h.add_ops(&[SimOp { moves: &drill, radius: 1.2, ball: false, cone: Some(0.6), corner: None }]).unwrap();
    h.add_ops(&[SimOp { moves: &ball, radius: 2.0, ball: true, cone: None, corner: None }]).unwrap();
    h.add_ops(&[SimOp { moves: &slant, radius: 1.5, ball: false, cone: None, corner: Some(0.5) }]).unwrap();
    for h in [h.clone(), h.turned(side_frame())] {
        let (lo, hi) = h.bounds();
        let mut cut_in_window = 0;
        for w in [(lo.z - 1.0, lo.z + 2.5), (lo.z + 3.0, lo.z + 4.2), (hi.z - 3.0, hi.z + 1.0)] {
            for i in 0..=36 {
                for j in 0..=36 {
                    let x = lo.x + (hi.x - lo.x) * (i as f64 + 0.37) / 37.0;
                    let y = lo.y + (hi.y - lo.y) * (j as f64 + 0.61) / 37.0;
                    let whole = clipped(h.local_spans(x, y).expect("whole"), w);
                    let window = h.local_spans_within(x, y, w).expect("window");
                    assert_eq!(window.len(), whole.len(), "ray ({x}, {y}) window {w:?}: {window:?} vs {whole:?}");
                    for (a, b) in window.iter().zip(&whole) {
                        assert!((a.0 - b.0).abs() <= 2.0 * RAY_EPS && (a.1 - b.1).abs() <= 2.0 * RAY_EPS,
                                "ray ({x}, {y}) window {w:?}: {window:?} vs {whole:?}");
                    }
                    cut_in_window += usize::from(whole != vec![(lo.z.max(w.0), hi.z.min(w.1))]);
                }
            }
        }
        assert!(cut_in_window > 50, "the cuts reach the windows read ({cut_in_window})");
    }
}

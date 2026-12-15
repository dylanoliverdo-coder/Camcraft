use super::*;
use super::super::edge_trace_geom::{MAX_EDGE_FOOT_TESTS, MAX_EDGE_SAMPLES, MAX_RUN, SAMPLE};
use crate::cl::MoveKind;

/// A square edge loop of half-width `h`, counter-clockwise, its height
/// `z(x, y)`, sampled every 10 mm along each side.
fn square(h: f64, z: impl Fn(f64, f64) -> f64) -> Vec<Point3> {
    let corners = [(-h, -h), (h, -h), (h, h), (-h, h), (-h, -h)];
    let mut out = Vec::new();
    for w in corners.windows(2) {
        let n = ((2.0 * h) / 10.0).ceil() as usize;
        for j in 0..n {
            let t = j as f64 / n as f64;
            let (x, y) = (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t);
            out.push(Point3::new(x, y, z(x, y)));
        }
    }
    out.push(out[0]);
    out
}

fn params() -> EdgeTraceParams {
    EdgeTraceParams {
        clearance_z: 50.0,
        retract_z: None,
        top_z: 20.0,
        plunge_height: 2.0,
        floor_z: 0.0,
        radial: 5.0,
        depth: 2.0,
        side: EdgeSide::Outside,
        stepdown: 10.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
    }
}

fn feeds(t: &Toolpath) -> Vec<Point3> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to).collect()
}

/// Plan distance from `q` to the square of half-width `h`.
fn dist_to_square(q: Point3, h: f64) -> f64 {
    let dx = (q.x.abs() - h).max(0.0);
    let dy = (q.y.abs() - h).max(0.0);
    if dx > 0.0 || dy > 0.0 { dx.hypot(dy) } else { -(h - q.x.abs()).min(h - q.y.abs()) }
}

#[test]
fn outside_offset_rides_at_the_radius_and_under_the_edge() {
    let path = edge_trace(&[square(50.0, |_, _| 10.0)], None, &params()).unwrap();
    let f = feeds(&path);
    assert!(f.len() > 8, "round the loop: {}", f.len());
    for q in &f {
        assert!((dist_to_square(*q, 50.0) - 5.0).abs() < 0.01, "axis {q:?} is not 5 mm outside");
        assert!((q.z - 8.0).abs() < 1e-9, "tip {q:?} is not 2 mm under the edge");
    }
}

#[test]
fn the_tip_follows_a_sloped_edge() {
    let z = |x: f64, _y: f64| 10.0 + 0.05 * x;
    let path = edge_trace(&[square(50.0, z)], None, &params()).unwrap();
    for q in feeds(&path) {
        // On the straight sides the nearest foot is square to the side.
        if q.x.abs() <= 50.0 {
            let fx = q.x;
            assert!((q.z - (z(fx, 0.0) - 2.0)).abs() < 1e-6, "tip {q:?} does not follow the edge height");
        }
    }
}

#[test]
fn climb_outside_runs_clockwise_and_conventional_reverses() {
    let turn = |t: &Toolpath| {
        let f = feeds(t);
        f.windows(2).map(|w| w[0].x * w[1].y - w[1].x * w[0].y).sum::<f64>()
    };
    let climb = edge_trace(&[square(50.0, |_, _| 10.0)], None, &params()).unwrap();
    assert!(turn(&climb) < 0.0, "climb outside must run clockwise");
    let conv = edge_trace(&[square(50.0, |_, _| 10.0)], None, &EdgeTraceParams { climb: false, ..params() }).unwrap();
    assert!(turn(&conv) > 0.0, "conventional outside must run counter-clockwise");
    // The sense never moves the side: each stays 5 mm out, or 5 mm in.
    for p in feeds(&conv) {
        assert!((dist_to_square(p, 50.0) - 5.0).abs() < 1e-3, "conventional outside stays 5 mm out: {p:?}");
    }
    let inside = edge_trace(&[square(50.0, |_, _| 10.0)], None, &EdgeTraceParams { side: EdgeSide::Inside, ..params() }).unwrap();
    assert!(turn(&inside) > 0.0, "climb inside must run counter-clockwise");
    for p in feeds(&inside) {
        assert!((dist_to_square(p, 50.0) + 5.0).abs() < 1e-3, "climb inside rides 5 mm in: {p:?}");
    }
}

#[test]
fn depth_is_reached_in_stepdowns() {
    let p = EdgeTraceParams { depth: 5.0, stepdown: 2.0, ..params() };
    assert_eq!(p.depths().unwrap(), vec![2.0, 4.0, 5.0]);
    let path = edge_trace(&[square(50.0, |_, _| 10.0)], None, &p).unwrap();
    let plunges: Vec<f64> = path.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| m.to.z).collect();
    assert_eq!(plunges, vec![8.0, 6.0, 5.0]);
    assert_eq!(EdgeTraceParams { depth: -1.0, ..params() }.depths().unwrap(), vec![-1.0]);
}

/// #6509 review: a tiny stepdown is refused by name before the ladder or
/// the path is built (it once returned 39.5 million moves).
#[test]
fn a_tiny_stepdown_is_refused_by_name() {
    let p = EdgeTraceParams { depth: 5.0, stepdown: 1e-5, ..params() };
    let err = edge_trace(&[square(5.0, |_, _| 10.0)], None, &p).unwrap_err().to_string();
    assert!(err.contains("passes") && err.contains("stepdown"), "{err}");
}

/// Passes under the pass bound that would still lay more than
/// `MAX_EDGE_MOVES` moves over a finely sampled edge are refused by name.
#[test]
fn a_path_over_the_move_bound_is_refused_by_name() {
    let ring: Vec<Point3> = (0..=720)
        .map(|i| {
            let a = i as f64 * std::f64::consts::TAU / 720.0;
            Point3::new(50.0 * a.cos(), 50.0 * a.sin(), 10.0)
        })
        .collect();
    let p = EdgeTraceParams { depth: 5.0, stepdown: 1e-4, ..params() };
    let err = edge_trace(&[ring], None, &p).unwrap_err().to_string();
    assert!(err.contains("moves") && err.contains(&MAX_EDGE_MOVES.to_string()), "{err}");
}

/// #6509 review: an edge too long to sample is refused by name before
/// any sample is stored, not after its samples fill memory.
#[test]
fn an_edge_too_long_to_sample_is_refused_by_name() {
    let line = vec![Point3::new(0.0, 0.0, 10.0), Point3::new(1e12, 0.0, 10.0)];
    let p = EdgeTraceParams { side: EdgeSide::On, ..params() };
    let err = edge_trace(&[line], None, &p).unwrap_err().to_string();
    assert!(err.contains("height samples") && err.contains(&MAX_EDGE_SAMPLES.to_string()), "{err}");
}

/// #6509 review: the sample bound holds over all picked edges together,
/// not over each edge alone.
#[test]
fn the_sample_bound_holds_over_all_picked_edges() {
    // Each line needs 600 000 samples: under the bound alone, over it
    // together.
    let line = |y: f64| vec![Point3::new(0.0, y, 10.0), Point3::new(3.0e5, y, 10.0)];
    let p = EdgeTraceParams { side: EdgeSide::On, ..params() };
    let err = edge_trace(&[line(0.0), line(10.0)], None, &p).unwrap_err().to_string();
    assert!(err.contains("height samples"), "{err}");
}

/// #6509 review: a long edge of many points is refused by name before
/// the foot tests (each sample against each segment) run for hours.
#[test]
fn an_edge_of_too_many_foot_tests_is_refused_by_name() {
    // 100 000 points round a 10 m ring: about 125 000 samples, each
    // tested against every segment - far over the bound.
    let n = 100_000;
    let ring: Vec<Point3> = (0..=n)
        .map(|i| {
            let a = i as f64 * std::f64::consts::TAU / n as f64;
            Point3::new(10_000.0 * a.cos(), 10_000.0 * a.sin(), 10.0)
        })
        .collect();
    let p = EdgeTraceParams { side: EdgeSide::On, ..params() };
    let err = edge_trace(&[ring], None, &p).unwrap_err().to_string();
    assert!(err.contains(&MAX_EDGE_FOOT_TESTS.to_string()), "{err}");
}

/// #6509 review: a long straight run merges into capped moves on its
/// line, so merging costs no more than the run cap times its length.
#[test]
fn a_long_straight_run_posts_in_capped_moves_on_its_line() {
    let line = vec![Point3::new(0.0, 0.0, 10.0), Point3::new(2000.0, 0.0, 10.0)];
    let p = EdgeTraceParams { side: EdgeSide::On, ..params() };
    let path = edge_trace(&[line], None, &p).unwrap();
    let f: Vec<Point3> = feeds(&path).into_iter().filter(|q| (q.z - 8.0).abs() < 1e-9).collect();
    assert!(f.len() >= 4 && f.len() < 10, "{} feed points on the line", f.len());
    let cap = MAX_RUN as f64 * SAMPLE + 1e-6;
    for w in f.windows(2) {
        assert!(w[0].y.abs() < 1e-9 && (w[1].x - w[0].x).abs() <= cap, "{w:?}");
    }
}

/// #6509 review: a kept run of a closed loop keeps its side for each
/// side and each travel sense (outside and inside, climb and conventional).
#[test]
fn a_kept_run_keeps_its_side_in_both_senses() {
    // Mid-side ends: the run turns two corners in either travel sense.
    let keep = EdgeKeep { from: Point2 { x: 50.0, y: 0.0 }, to: Point2 { x: -50.0, y: 0.0 } };
    for side in [EdgeSide::Outside, EdgeSide::Inside] {
        for climb in [true, false] {
            let p = EdgeTraceParams { side, climb, ..params() };
            let path = edge_trace(&[square(50.0, |_, _| 10.0)], Some(keep), &p).unwrap();
            let want = if side == EdgeSide::Outside { 5.0 } else { -5.0 };
            let f = feeds(&path);
            assert!(!f.is_empty());
            for q in &f {
                let got = dist_to_square(*q, 50.0);
                assert!((got - want).abs() < 0.01, "{side:?} climb={climb}: axis {q:?} is {got} from the edge, not {want}");
            }
        }
    }
}

#[test]
fn a_kept_run_leaves_the_rest_of_the_loop_uncut() {
    // Clockwise from the top-right corner round to the top-left one:
    // right side, bottom, left side - the top side stays uncut.
    let keep = EdgeKeep { from: Point2 { x: 50.0, y: 50.0 }, to: Point2 { x: -50.0, y: 50.0 } };
    let path = edge_trace(&[square(50.0, |_, _| 10.0)], Some(keep), &params()).unwrap();
    let f = feeds(&path);
    assert!(f.iter().any(|q| q.y < -54.0), "the bottom side is cut");
    assert!(!f.iter().any(|q| q.y > 54.0 && q.x.abs() < 40.0), "the top side must stay uncut");
    for q in &f {
        assert!((dist_to_square(*q, 50.0) - 5.0).abs() < 0.01, "axis {q:?} is not 5 mm outside");
    }
}

#[test]
fn an_open_chain_takes_left_and_right() {
    let line: Vec<Point3> = (0..=10).map(|i| Point3::new(i as f64 * 10.0, 0.0, 5.0)).collect();
    let left = edge_trace(std::slice::from_ref(&line), None, &EdgeTraceParams { side: EdgeSide::Left, ..params() }).unwrap();
    let l = feeds(&left);
    assert!(l.iter().all(|q| (q.y - 5.0).abs() < 1e-6 && (q.z - 3.0).abs() < 1e-9));
    // A straight edge at one height posts as one move, not a move for each sample.
    assert_eq!(l.len(), 1, "one straight feed: {l:?}");
    let right = edge_trace(std::slice::from_ref(&line), None, &EdgeTraceParams { side: EdgeSide::Right, ..params() }).unwrap();
    let r = feeds(&right);
    assert!(r.iter().all(|q| (q.y + 5.0).abs() < 1e-6));
    let start = right.moves.iter().find(|m| m.kind == MoveKind::Plunge).map(|m| m.to).unwrap();
    assert!(start.x > r.last().unwrap().x, "climb on the right travels back");
    let err = edge_trace(&[line], None, &params()).unwrap_err().to_string();
    assert!(err.contains("open chain"), "{err}");
}

#[test]
fn refusals_are_named() {
    let flat = square(50.0, |_, _| 10.0);
    let deep = edge_trace(std::slice::from_ref(&flat), None, &EdgeTraceParams { depth: 12.0, ..params() }).unwrap_err().to_string();
    assert!(deep.contains("under Bottom Z"), "{deep}");
    let low = edge_trace(std::slice::from_ref(&flat), None, &EdgeTraceParams { retract_z: Some(5.0), ..params() }).unwrap_err().to_string();
    assert!(low.contains("retract plane"), "{low}");
    let wide = edge_trace(std::slice::from_ref(&flat), None, &EdgeTraceParams { side: EdgeSide::Inside, radial: 60.0, ..params() }).unwrap_err().to_string();
    assert!(wide.contains("wider than the loop"), "{wide}");
    let side = edge_trace(&[flat], None, &EdgeTraceParams { side: EdgeSide::Left, ..params() }).unwrap_err().to_string();
    assert!(side.contains("closed loop"), "{side}");
    let up = vec![Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 0.0, 0.0), Point3::new(10.0, 0.0, 5.0), Point3::new(20.0, 0.0, 5.0)];
    let vert = edge_trace(&[up], None, &EdgeTraceParams { side: EdgeSide::Left, ..params() }).unwrap_err().to_string();
    assert!(vert.contains("straight up or down"), "{vert}");
}

#[test]
fn radius_zero_rides_the_edge_itself() {
    let path = edge_trace(&[square(50.0, |_, _| 10.0)], None, &EdgeTraceParams { radial: 0.0, ..params() }).unwrap();
    for q in feeds(&path) {
        assert!(dist_to_square(q, 50.0).abs() < 1e-9, "{q:?} is off the edge");
    }
}

//! #8881: a 3D Pocket ring arc at stock to leave 0 stays out of the finish
//! surface. The issue's 16-sided oval boss held Offset rings (moves 95
//! and 111) and Waterline at stepover 1.2 (moves 72 and 87): two short
//! arcs (r 0.953) at Z 0.5 bowed 0.009 mm out of the cutter-centre area,
//! on top of the offset's round join chords, and `verify` held the post.
//! Only those arcs go: the wall ring of a round pocket at leave 0 verifies
//! clean as arcs and keeps them, and a shell level, which posts no arc, is
//! not told of one.
//!
//! Gate map: covers camcraft_motion::machining3d (ladder, level_side,
//! ring_arc_hold)
//! Provenance: the issue's clean-room frustum boss (4 x 2 mm at Z 0,
//! 2.5 x 0.5 mm at Z 1, 16 sides) in a 12 x 8 x 2 stock.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::PocketStrategy;
use camcraft_motion::machining3d::{Entry3D, Pocket3DParams, open_sides, pocket3d, pocket3d_offset, stock_band};
use camcraft_motion::verify::{Mode, ToolGeom, VerifyContext, Warning, verify};

const TOOL_D: f64 = 3.175;

fn ring(z: f64, rx: f64, ry: f64) -> Vec<Point3> {
    (0..16)
        .map(|k| {
            let t = std::f64::consts::TAU * k as f64 / 16.0;
            let r = |v: f64| (v * 1e3).round() / 1e3;
            Point3::new(r(10.0 + rx * t.cos()), r(10.0 + ry * t.sin()), z)
        })
        .collect()
}

fn boss() -> Vec<Triangle> {
    let (a, b) = (ring(0.0, 4.0, 2.0), ring(1.0, 2.5, 0.5));
    let mut t = Vec::new();
    for k in 0..16 {
        let m = (k + 1) % 16;
        t.push(Triangle::new(a[k], a[m], b[m]));
        t.push(Triangle::new(a[k], b[m], b[k]));
    }
    for k in 1..15 {
        t.push(Triangle::new(a[0], a[k + 1], a[k]));
        t.push(Triangle::new(b[0], b[k], b[k + 1]));
    }
    t
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    Region::new(vec![Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).unwrap()]).unwrap()
}

fn params(strategy: PocketStrategy, stepover: f64, leave: f64) -> Pocket3DParams {
    let mut links = Links::ROUGH3D;
    links.approach.stock_top = Some(2.0);
    links.approach.tool_flute = 12.0; // the app states the judged tool
    Pocket3DParams {
        pass_start: Default::default(),
        links,
        tool_diameter: TOOL_D,
        stepover,
        stock_to_leave: leave,
        clearance_z: 10.0,
        top_z: 2.0,
        bottom_z: 0.0,
        stepdown: 1.5,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        strategy,
        retract_z: None,
        entry: Entry3D::Plunge,
        helix_radius: 1.2,
        optimal_load: 0.3,
    }
}

fn check(facets: &[Triangle], region: &Region, path: &Toolpath, leave: f64) -> Vec<Warning> {
    let r = TOOL_D * 0.5;
    let tool = ToolGeom { radius: r, nose_radius: 0.0, flute_len: 12.0, shank_radius: r, shank_len: 15.0, holder_radius: 10.0, holder_len: 25.0 };
    verify(
        path,
        &VerifyContext {
            region,
            stock: None,
            model: Some(facets),
            tool: &tool,
            cutter: None,
            mode: Mode::Area,
            stock_top_z: 2.0,
            clearance_z: 10.0,
            stock_to_leave: leave,
            gouge_tol: 0.01,
            z_tol: 1e-6,
            finish_tol: None,
            fixtures: &[],
            spindle: None,
            ..Default::default()
        },
    )
}

fn arcs(path: &Toolpath) -> usize {
    path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.arc.is_some()).count()
}

/// How many fitted arcs the levels' arc notes count as not proved.
fn held(path: &Toolpath) -> usize {
    let count = |n: &String| n.split(" fitted arcs, ").nth(1)?.split(" could not be proved inside").next()?.parse::<usize>().ok();
    path.notes.iter().filter_map(count).sum()
}

/// The issue's two jobs at stock to leave 0 and at 0.3: each verifies
/// clean and keeps its other arcs; at 0.3 no arc changes (the leave is
/// room the arc may spend).
#[test]
fn ring_arcs_at_stock_to_leave_zero_stay_off_the_finish_surface() {
    let facets = boss();
    let sil = camcraft_motion::geometry::slice::project(&facets, 64).expect("silhouette");
    let stock = rect(4.0, 6.0, 16.0, 14.0);
    let region = open_sides(&sil, TOOL_D * 0.5, &Region::empty(), Some(&stock), stock_band(TOOL_D * 0.5, false)).expect("footprint");
    for (strategy, stepover, want_arcs) in [(PocketStrategy::OffsetRings, 1.27, 10), (PocketStrategy::Waterline, 1.2, 10)] {
        for leave in [0.0, 0.3] {
            let path = pocket3d(&facets, &region, &params(strategy, stepover, leave)).expect("pocket");
            assert_eq!(check(&facets, &region, &path, leave), Vec::new(), "{strategy:?} leave {leave}");
            let n = arcs(&path);
            assert!(n >= want_arcs, "{strategy:?} leave {leave}: only {n} arcs left");
            // Only the issue's two arcs go back to lines, and none at a leave.
            assert_eq!(held(&path), if leave > 0.0 { 0 } else { 2 }, "{strategy:?} leave {leave}: {:?}", path.notes);
        }
    }
}

/// The same boss cut by offset shells walks its passes' points and posts
/// no ring arc, so no note says that an arc of it stayed chords.
#[test]
fn a_shell_pocket_is_not_told_of_an_arc_it_never_posts() {
    let facets = boss();
    let sil = camcraft_motion::geometry::slice::project(&facets, 64).expect("silhouette");
    let region = open_sides(&sil, TOOL_D * 0.5, &Region::empty(), Some(&rect(4.0, 6.0, 16.0, 14.0)), stock_band(TOOL_D * 0.5, false)).expect("footprint");
    for (strategy, stepover) in [(PocketStrategy::OffsetRings, 1.27), (PocketStrategy::Waterline, 1.2)] {
        let path = pocket3d_offset(&facets, &region, &params(strategy, stepover, 0.0)).expect("shell pocket");
        assert_eq!((arcs(&path), held(&path)), (0, 0), "{strategy:?}: {:?}", path.notes);
    }
}

/// A round pocket at stock to leave 0: an arc through the wall ring's
/// vertices always bows past the mesh's chords, by less than the
/// verifier's allowance. The ring stays arcs, and the path verifies clean.
#[test]
fn the_wall_ring_of_a_round_pocket_keeps_its_arcs_at_leave_zero() {
    for (wall, n) in [(10.0, 128), (20.0, 140), (20.0, 360)] {
        let at = |r: f64, k: usize| {
            let t = std::f64::consts::TAU * (k % n) as f64 / n as f64;
            Point2::new(10.0 + r * t.cos(), 10.0 + r * t.sin())
        };
        // A block with the pocket through its top: floor at Z 0, top at Z 2.
        let p3 = |q: Point2, z: f64| Point3::new(q.x, q.y, z);
        let out = wall + 5.0;
        let mut facets = Vec::new();
        for k in 0..n {
            for (r0, z0, r1, z1) in [(0.0, -1.0, out, -1.0), (out, -1.0, out, 2.0), (out, 2.0, wall, 2.0), (wall, 2.0, wall, 0.0), (wall, 0.0, 0.0, 0.0)] {
                let (a, b, c, d) = (p3(at(r0, k), z0), p3(at(r0, k + 1), z0), p3(at(r1, k + 1), z1), p3(at(r1, k), z1));
                if r0 > 0.0 {
                    facets.push(Triangle::new(a, b, c));
                }
                if r1 > 0.0 {
                    facets.push(Triangle::new(a, c, d));
                }
            }
        }
        let region = Region::new(vec![Loop::new((0..n).map(|k| at(wall, k)).collect()).unwrap()]).unwrap();
        for strategy in [PocketStrategy::OffsetRings, PocketStrategy::Waterline] {
            let path = pocket3d(&facets, &region, &params(strategy, 1.2, 0.0)).expect("pocket");
            assert_eq!(check(&facets, &region, &path, 0.0), Vec::new(), "r {wall} n {n} {strategy:?}");
            assert_eq!(held(&path), 0, "r {wall} n {n} {strategy:?}: {:?}", path.notes);
            let ring = wall - TOOL_D * 0.5;
            let on_wall = |m: &&camcraft_motion::cl::Move| m.kind == MoveKind::Feed && [m.from, m.to].iter().all(|q| ((q.x - 10.0).hypot(q.y - 10.0) - ring).abs() < 0.02);
            let (rides, lines): (Vec<&camcraft_motion::cl::Move>, Vec<_>) = path.moves.iter().filter(on_wall).partition(|m| m.arc.is_some());
            assert!(rides.len() >= 2 && lines.len() < 8, "r {wall} n {n} {strategy:?}: {} arcs and {} lines on the wall", rides.len(), lines.len());
        }
    }
}

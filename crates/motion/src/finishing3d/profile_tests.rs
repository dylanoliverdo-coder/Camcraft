//! #2743: a stage profile of Parallel 3D finishing on a height field -
//! our own probe, timing the generator's pub(super) stages one by one.
//! Run in release: `cargo test --release -p camcraft-motion --lib
//! profile_tests -- --ignored --nocapture --test-threads 1`. No timing
//! is asserted; the one law is that the staged run IS the generator
//! (same moves as `parallel_with_angle`, so the table times real work).

use std::time::{Duration, Instant};

use crate::cl::{MoveKind, PathBuilder};
use crate::geometry::{Point3, Triangle};

use super::finish_seam::parallel_direction;
use super::ladder::levels;
use super::params::{dirs, validate, Finish3DParams, FinishPattern, GapLink};
use super::raster::{parallel_with_angle, raster_pass};
use super::ring_holes::outer_loops;
use super::rings::emit_rings_with_trim;
use super::scan::{facet_polygon, level_region};
use super::support::build_sups;

const R: f64 = 3.0; // the issue's tool diameter 6
const TOL: f64 = 0.01; // the issue's tolerance

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// A height field over `n` x `n` square cells of side `cell`, two
/// triangles per cell (2*n*n facets): ridges and hollows with flanks
/// both shallow and past 45 degrees, so the raster and the rings work.
fn field(n: usize, cell: f64) -> Vec<Triangle> {
    let z = |x: f64, y: f64| (x * 0.21).sin() * 4.0 + (y * 0.15).cos() * 3.0 + 0.05 * x + 8.0;
    let at = |i: usize, j: usize| {
        let (x, y) = (i as f64 * cell, j as f64 * cell);
        p(x, y, z(x, y))
    };
    let mut out = Vec::with_capacity(2 * n * n);
    for i in 0..n {
        for j in 0..n {
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            out.push(Triangle::new(a, b, c));
            out.push(Triangle::new(a, c, d));
        }
    }
    out
}

fn params(facets: &[Triangle]) -> Finish3DParams {
    let zs = facets.iter().flat_map(|f| [f.a.z, f.b.z, f.c.z]);
    let (lo, hi) = zs.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), z| (l.min(z), h.max(z)));
    Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Parallel,
        stepover: None,
        tool_diameter: 2.0 * R,
        tolerance: TOL,
        chord_tolerance: None,
        clearance_z: hi + 25.0,
        retract_z: None,
        top_z: hi,
        bottom_z: lo,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    }
}

/// The seconds of each stage, and the move count of the staged path.
struct Stages {
    sups: Duration,
    raster: Duration,
    levels: Duration,
    rings: Duration,
    moves: usize,
}

/// `parallel_with_angle(facets, p, 0.0)` for the Parallel pattern,
/// stage by stage (raster.rs: `parallel_with_angle`, then
/// `rings_and_tail_with_trim` with the trim on).
fn staged(facets: &[Triangle], p: &Finish3DParams) -> Stages {
    validate(p, facets).expect("valid probe params");
    let r = p.tool_diameter * 0.5;
    let t = Instant::now();
    let sups = build_sups(facets, r);
    let t_sups = t.elapsed();
    let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, p.clearance_z));
    let (ux, uy) = parallel_direction(0.0);
    let t = Instant::now();
    raster_pass(&mut b, p, r, &sups, ux, uy, false).expect("raster");
    let t_raster = t.elapsed();
    let t = Instant::now();
    let zs = levels(p, r, facets).expect("levels");
    let t_levels = t.elapsed();
    let ds = dirs(r, p.tolerance);
    let mut last = Some(p.clearance_z);
    let t = Instant::now();
    emit_rings_with_trim(&mut b, p, facets, &zs, &ds, &mut last, true).expect("rings");
    let t_rings = t.elapsed();
    let cur = b.at();
    b.push(MoveKind::Rapid, Point3::new(cur.x, cur.y, p.clearance_z), None);
    let moves = b.finish().moves.len();
    Stages { sups: t_sups, raster: t_raster, levels: t_levels, rings: t_rings, moves }
}

fn row(label: &str, n: usize, cell: f64) -> (Duration, Stages) {
    let facets = field(n, cell);
    let p = params(&facets);
    let t = Instant::now();
    let full = parallel_with_angle(&facets, &p, 0.0).expect("parallel");
    let t_full = t.elapsed();
    let s = staged(&facets, &p);
    assert_eq!(s.moves, full.moves.len(), "the staged run left the generator's path");
    println!(
        "{label} facets {:5}  full {:8.3}s  build_sups {:8.3}s  raster_pass {:8.3}s  levels {:8.3}s  emit_rings {:8.3}s  moves {}",
        facets.len(),
        t_full.as_secs_f64(),
        s.sups.as_secs_f64(),
        s.raster.as_secs_f64(),
        s.levels.as_secs_f64(),
        s.rings.as_secs_f64(),
        s.moves
    );
    (t_full, s)
}

fn growth(a: Duration, b: Duration) -> f64 {
    (b.as_secs_f64() / a.as_secs_f64().max(1e-9)).ln() / 4f64.ln()
}

fn profile(label: &str, small: (usize, f64), big: (usize, f64)) {
    let (fa, sa) = row(label, small.0, small.1);
    let (fb, sb) = row(label, big.0, big.1);
    println!(
        "{label} growth exponent (t7200/t1800, log base 4): full {:.2}  build_sups {:.2}  raster_pass {:.2}  levels {:.2}  emit_rings {:.2}",
        growth(fa, fb),
        growth(sa.sups, sb.sups),
        growth(sa.raster, sb.raster),
        growth(sa.levels, sb.levels),
        growth(sa.rings, sb.rings)
    );
}

/// The same 60 x 60 mm surface, refined: 4x facets, same area.
#[test]
#[ignore = "probe #2743: minutes in release; run with --release -- --ignored --nocapture"]
fn profile_parallel_refined_field() {
    profile("refined", (30, 2.0), (60, 1.0));
}

/// Unit cells, the field grown: 4x facets, 4x area.
#[test]
#[ignore = "probe #2743: minutes in release; run with --release -- --ignored --nocapture"]
fn profile_parallel_grown_field() {
    profile("grown", (30, 1.0), (60, 1.0));
}

/// One level deeper in the hot stage (`emit_rings_seamed`, rings.rs):
/// per level, the facet hulls (`facet_polygon`), the whole forbidden
/// region (`level_region`: the hulls plus their Clipper union) and the
/// outer loops (`ring_holes::outer_loops`), summed over every level.
fn ring_levels(label: &str, n: usize, cell: f64) -> [Duration; 3] {
    let facets = field(n, cell);
    let p = params(&facets);
    let r = p.tool_diameter * 0.5;
    let sups = build_sups(&facets, r);
    let zs = levels(&p, r, &facets).expect("levels");
    let ds = dirs(r, p.tolerance);
    let (mut hulls, mut region, mut outer, mut pts) = (Duration::ZERO, Duration::ZERO, Duration::ZERO, 0usize);
    for &z in &zs {
        let t = Instant::now();
        for f in &facets {
            std::hint::black_box(facet_polygon(f, r, z + r, &ds));
        }
        hulls += t.elapsed();
        let t = Instant::now();
        // The same call as `emit_rings_seamed` (rings.rs): center plane z + r, the same `ds`.
        let reg = level_region(&facets, r, z + r, &ds).expect("region");
        region += t.elapsed();
        let t = Instant::now();
        let loops = outer_loops(&reg, &p, &sups, z, None).expect("loops");
        outer += t.elapsed();
        pts += loops.iter().map(|l| l.points().len()).sum::<usize>();
    }
    println!(
        "{label} facets {:5}  levels {}  ring points {pts}  facet_polygon {:8.3}s  level_region (hulls + union) {:8.3}s  outer_loops {:8.3}s",
        facets.len(),
        zs.len(),
        hulls.as_secs_f64(),
        region.as_secs_f64(),
        outer.as_secs_f64()
    );
    [hulls, region, outer]
}

/// The ring stage split at both sizes of the refined field.
#[test]
#[ignore = "probe #2743: minutes in release; run with --release -- --ignored --nocapture"]
fn profile_ring_levels_refined_field() {
    let a = ring_levels("rings", 30, 2.0);
    let b = ring_levels("rings", 60, 1.0);
    println!(
        "rings growth exponent: facet_polygon {:.2}  level_region {:.2}  outer_loops {:.2}",
        growth(a[0], b[0]),
        growth(a[1], b[1]),
        growth(a[2], b[2])
    );
}

//! Work counts and all-edge oracle for the private sketch-Chamfer index.
//! Provenance: synthetic circles, polygons and fixed-seed integer cases.

use super::*;
use crate::geo2d::{Loop, Region};

fn region(points: Vec<Point2>) -> Region {
    Region::new(vec![Loop::new(points).expect("finite ring")]).expect("simple region")
}

fn circles(points: usize) -> [u64; 9] {
    COUNTS.with(|counts| *counts.borrow_mut() = [0; 9]);
    let start = std::time::Instant::now();
    let regions = (120..144).map(|radius| region((0..points).map(|i| {
        let angle = std::f64::consts::TAU * i as f64 / points as f64;
        Point2::new(radius as f64 * angle.cos(), radius as f64 * angle.sin())
    }).collect())).collect::<Vec<_>>();
    let prepared = regions.iter().map(|r| Prepared::new(r).expect("valid circle"))
        .collect::<Vec<_>>();
    for (i, a) in prepared.iter().enumerate() {
        for b in &prepared[..i] {
            // Actual sagitta at this count, both circle radii bounded by 143.
            let error = 286.0 * (1.0 - (std::f64::consts::PI / points as f64).cos()) + 16e-6;
            assert_eq!(boundary_conflict(a, b, error), Ok(false), "nested circles must not conflict");
        }
    }
    let counts = COUNTS.with(|counts| *counts.borrow());
    eprintln!("closed_chamfer_index_work points={points} Build={} Box={} Capsule={} Recheck={} Exact={} Pip={} Walk={} Sort={} Join={} total={} elapsed={:?}",
        counts[0], counts[1], counts[2], counts[3], counts[4], counts[5], counts[6],counts[7],counts[8],
        counts.iter().sum::<u64>(), start.elapsed());
    counts
}

#[test]
fn closed_chamfer_index_work_is_bounded_for_24_concentric_capped_circles() {
    let half = circles(512).iter().sum::<u64>();
    let full = circles(1024).iter().sum::<u64>();
    assert!(full < 20_000_000, "all counted work must stay below the brief's fixed limit: {full}");
    assert!(full < 3 * half, "doubling edges must not quadruple work: {half} -> {full}");
}

fn crowded_boundary(segments: usize) -> [u64; 9] {
    COUNTS.with(|counts| *counts.borrow_mut() = [0; 9]);
    // Every zigzag bottom edge is 2..4 grid units above the long tested
    // edge at y=0, inside E=16 grid units. Alternating heights survive
    // normalization; unlike collinear subdivisions they are real edges.
    let mut bottom = (0..=segments).map(|i| Point2::new(i as f64,
        if i%2==0 { 2e-6 } else { 4e-6 })).collect::<Vec<_>>();
    bottom.extend([Point2::new(segments as f64,1.0),Point2::new(0.0,1.0)]);
    let boundary = Prepared::new(&region(bottom)).expect("crowded simple boundary");
    assert_eq!(boundary.edges().len(),segments+3,"the zigzag must not normalize away");
    let query = Prepared::new(&rectangle(0.0,-10.0,segments as f64,10.0)).expect("outside query ring");
    // Exercise the interval work directly: an outside ring has no deep
    // witness, so no early true return can skip its crowded long edge.
    assert_eq!(deep_inside(&query.rings()[0],&boundary,16e-6),Ok(false));
    let counts=COUNTS.with(|counts|*counts.borrow());
    assert!(counts[Kind::Sort as usize]>segments as u64,"interval sorting must actually be exercised");
    assert!(counts[Kind::Join as usize]>=3*segments as u64,"covered intervals must still be counted");
    eprintln!("closed_chamfer_crowded_work segments={segments} Build={} Box={} Capsule={} Recheck={} Exact={} Pip={} Walk={} Sort={} Join={} total={}",
        counts[0],counts[1],counts[2],counts[3],counts[4],counts[5],counts[6],counts[7],counts[8],counts.iter().sum::<u64>());
    counts
}

#[test]
fn closed_chamfer_crowded_near_boundary_counts_sort_and_join_growth() {
    let half=crowded_boundary(512);
    let full=crowded_boundary(1024);
    let (half_total,full_total)=(half.iter().sum::<u64>(),full.iter().sum::<u64>());
    assert!(full[Kind::Sort as usize]>half[Kind::Sort as usize]);
    assert!(full[Kind::Join as usize]>half[Kind::Join as usize]);
    assert!(full_total<20_000_000,"unchanged boundary-work cap: {full_total}");
    assert!(full_total<3*half_total,"doubling crowded edges must not quadruple work: {half_total} -> {full_total}");
}

fn compare(a: &Region, b: &Region, e: f64, tag: &str) {
    let (mut a_all, mut b_all) = (Prepared::new(a).expect("a"), Prepared::new(b).expect("b"));
    let indexed = boundary_conflict(&a_all, &b_all, e);
    a_all.use_brute_queries();
    b_all.use_brute_queries();
    let brute = boundary_conflict(&a_all, &b_all, e);
    assert_eq!(indexed, brute, "indexed/all-edges disagreement {tag} E={e}: {a:?} / {b:?}");
}

fn rectangle(x: f64, y: f64, width: f64, height: f64) -> Region {
    region(vec![Point2::new(x, y), Point2::new(x + width, y),
        Point2::new(x + width, y + height), Point2::new(x, y + height)])
}

#[test]
fn closed_chamfer_index_matches_all_edges_on_slivers_long_edges_and_near_allowance_gaps() {
    let mut seed = 0x5012_0007_u64;
    let mut next = || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed };
    for case in 0..384 {
        let at = [0.0, 2968.0, 9_999_999.0][case % 3];
        let e = [16e-6, 0.0005, 0.01][case % 3];
        let x = (next() % 200) as f64 / 10.0 - 10.0;
        let y = (next() % 200) as f64 / 10.0 - 10.0;
        let (a, b) = match case % 4 {
            0 => (rectangle(at, at, 1000.0, 1.0),
                rectangle(at + x, at + y, 1.0, 1000.0)),
            1 => (rectangle(at, at, 10.0, 10.0),
                region(vec![Point2::new(at + 5.0, at - 2.0),
                    Point2::new(at + 5.000012, at - 2.0), Point2::new(at + 5.0, at + 4.0)])),
            2 => (rectangle(at, at, 10.0, 10.0),
                rectangle(at + 10.0 + e * [0.9, 1.1][case / 4 % 2], at + 2.0, 3.0, 4.0)),
            _ => (rectangle(at, at, 10.0, 10.0), rectangle(at + x, at + y, 7.0, 8.0)),
        };
        compare(&a, &b, e, &format!("fixed-seed-{case}"));
    }
}

#[test]
fn closed_chamfer_index_boxes_never_drop_an_edge_within_allowance() {
    let b = rectangle(9_999_999.0, -3.0, 1000.0, 10.0);
    let prepared = Prepared::new(&b).expect("far region");
    for e in [0.0, 16e-6, 0.0005, 0.01] {
        for offset in [0.0, e * 0.999, e * 1.001] {
            let a = exact::grid(Point2::new(9_999_999.0 + offset, -20.0)).expect("a");
            let z = exact::grid(Point2::new(9_999_999.0 + offset, 20.0)).expect("z");
            let mut ids = Vec::new();
            prepared.near(a, z, e, &mut ids).expect("finite box");
            for (id, edge) in prepared.edges().iter().enumerate() {
                let (u, v) = (Prepared::point(edge.a), Prepared::point(edge.b));
                // This test's long vertical query crosses each horizontal
                // edge when its x-span contains the query; vertical edges
                // use their perpendicular distance. Both are exact here.
                let x = Prepared::point(a).x;
                let distance = if u.x == v.x { (u.x - x).abs() }
                    else if (u.x.min(v.x)..=u.x.max(v.x)).contains(&x) { 0.0 }
                    else { (x - u.x).abs().min((x - v.x).abs()) };
                if distance <= e { assert!(ids.contains(&id), "dropped edge {id} E={e}"); }
            }
        }
    }
}
